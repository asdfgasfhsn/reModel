//! Photo mode's side of a Model 3 set (docs/photo-mode.md, "Model 3"):
//! the scenes of the last seconds, kept so that any of them can be listed
//! again from another eye ([`History`]), and the scene's scale, which the
//! free camera moves by ([`scale`]).
//!
//! What a picture is drawn from is the 3D device's scene and models as
//! they were latched at the trigger, the 2D device and the texture
//! sheets. The history keeps the first two of every picture the lister
//! takes, packed on a thread of its own (a whole scene every `KEY_EVERY`,
//! the others as the bytes that differ from that one's, LZ4), and
//! of the sheets the parts each picture changed, so a scene of the past is
//! listed with the textures it had. The game's machine is never read: the
//! scenes are those the board model already hands the lister.

use crate::pci13::{self, SheetsSent};
use crate::scene::{self, Layout, Placing};
use crate::tiles;
use state::State;
use std::collections::VecDeque;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// A whole scene every this many; those between are the bytes that
/// differ from the last whole one's (a scene's changes from one picture
/// to the next are mostly in the same places, its matrices: the
/// difference grows little with the distance). Restoring one unpacks two.
pub const KEY_EVERY: usize = 60;

/// The scene's scale: the middle distance from the eye of the models the
/// views that see place (0 with none), in the eye's units. The free
/// camera moves by it, as Model 2's moves by `model2::photo::scene_scale`.
pub fn scale(d: &pci13::Device, layout: Layout) -> f32 {
    let views = scene::views(d);
    let mut far: Vec<f32> = Vec::new();
    scene::each_model(d, layout, &mut |view, _, placing: &Placing| {
        if views.get(view as usize).is_some_and(|v| v.sees()) && far.len() < 1 << 16 {
            let t = placing.t;
            let d = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            if d.is_finite() && d > 0.0 {
                far.push(d);
            }
        }
    });
    if far.is_empty() {
        return 0.0;
    }
    far.sort_by(f32::total_cmp);
    far[far.len() / 2]
}

/// A scene of the past, as the lister takes it.
pub struct Recalled {
    pub frame: u64,
    pub device: pci13::Device,
    pub tiles: tiles::Device,
}

/// What the history holds, how much, and what it has cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub frames: usize,
    pub first: u64,
    pub last: u64,
    /// Bytes held: packed scenes, the sheets' parts and the sheets of the
    /// oldest, and the last whole scene unpacked (the next ones' reference).
    pub bytes: usize,
    /// Of them, the whole scenes': how many and their bytes.
    pub keys: usize,
    pub key_bytes: usize,
    /// A scene unpacked, and the pictures taken in all, packed and passed
    /// by (the worker busy).
    pub raw: usize,
    pub taken: u64,
    pub skipped: u64,
    /// The worker's time packing, in all.
    pub packing: std::time::Duration,
}

struct Entry {
    frame: u64,
    key: bool,
    packed: Vec<u8>,
    /// The sheets' changes that came with this picture (from the one
    /// before it).
    sheets: Option<SheetsSent>,
    /// The painting behind the stage, whole (`sky`).
    painting: Option<Arc<crate::sky::Painting>>,
}

impl Entry {
    fn bytes(&self) -> usize {
        self.packed.len()
            + match &self.sheets {
                None => 0,
                Some(SheetsSent::Whole(w)) => 2 * w.len(),
                Some(SheetsSent::Parts(p)) => p.iter().map(|p| 2 * p.points.len() + 64).sum(),
            }
    }
}

struct Inner {
    /// Pictures of at most this many frames back from the newest, at most
    /// this many of them, and this many bytes.
    span: u64,
    most: usize,
    most_bytes: usize,
    entries: VecDeque<Entry>,
    /// The sheets as they were at the oldest entry (its own changes in).
    base: Vec<u16>,
    /// The last whole scene, unpacked: the next ones are packed against
    /// it.
    key_raw: Vec<u8>,
    since_key: usize,
    bytes: usize,
    stats: Stats,
    /// The clears so far: a picture handed to the worker before the last
    /// is of the run before, and goes unpacked.
    epoch: u64,
}

/// Where a scene goes once the history is done with it (the board model's
/// spare, to latch into again).
pub type GiveBack = Box<dyn Fn(pci13::Device, tiles::Device) + Send + Sync>;

struct Job {
    epoch: u64,
    frame: u64,
    device: pci13::Device,
    tiles: tiles::Device,
    sheets: Option<SheetsSent>,
}

/// The last seconds of a set's pictures, for photo mode's time scrub and
/// free camera. Fed by the lister ([`History::push`]), read by the window
/// ([`History::recall`]).
pub struct History {
    inner: Arc<Mutex<Inner>>,
    to_worker: Mutex<Option<mpsc::SyncSender<Job>>>,
    /// Sheets' changes of pictures passed by, for the next one kept.
    pending: Mutex<Option<SheetsSent>>,
    give_back: Arc<GiveBack>,
    /// Pictures handed to the worker.
    sent: std::sync::atomic::AtomicU64,
    /// The worker, joined as the history goes.
    worker: Option<std::thread::JoinHandle<()>>,
}

/// `newer` after `older`, as one.
fn then(older: Option<SheetsSent>, newer: Option<SheetsSent>) -> Option<SheetsSent> {
    match (older, newer) {
        (Some(o), Some(n)) => Some(o.then(n)),
        (o, n) => n.or(o),
    }
}

/// `sent` put in `sheets`, all of the sheets.
fn put(sheets: &mut Vec<u16>, sent: &SheetsSent) {
    match sent {
        SheetsSent::Whole(w) => sheets.clone_from(w),
        SheetsSent::Parts(parts) => {
            sheets.resize(pci13::level_from(pci13::LEVELS), 0);
            parts.iter().for_each(|p| p.put_in(sheets));
        }
    }
}

/// `raw` against `before`: their bytes XORed where both have them, the
/// rest `raw`'s. The same undoes it.
fn xor(before: &[u8], raw: &[u8]) -> Vec<u8> {
    let mut out = raw.to_vec();
    for (o, b) in out.iter_mut().zip(before) {
        *o ^= b;
    }
    out
}

impl History {
    /// About `seconds` of pictures at the board's 60 a second, in at most
    /// `most_bytes`; scenes done with go to `give_back`.
    pub fn new(seconds: f64, most_bytes: usize, give_back: GiveBack) -> History {
        let most = ((seconds * 60.0).ceil() as usize).max(1);
        let inner = Arc::new(Mutex::new(Inner {
            span: most as u64,
            most: most + KEY_EVERY,
            most_bytes,
            entries: VecDeque::new(),
            base: Vec::new(),
            key_raw: Vec::new(),
            since_key: 0,
            bytes: 0,
            stats: Stats::default(),
            epoch: 0,
        }));
        let give_back = Arc::new(give_back);
        let (tx, rx) = mpsc::sync_channel::<Job>(4);
        let (worker_inner, back) = (inner.clone(), give_back.clone());
        let started = std::thread::Builder::new().name("m3 photo history".into()).spawn(move || {
            let mut w = state::Writer::default();
            while let Ok(job) = rx.recv() {
                let t = std::time::Instant::now();
                w.buf.clear();
                job.device.save(&mut w);
                job.tiles.save(&mut w);
                let painting = job.tiles.painting.clone();
                back(job.device, job.tiles);
                let mut i = worker_inner.lock().unwrap();
                if job.epoch != i.epoch {
                    i.stats.taken += 1;
                    continue;
                }
                let key = i.entries.is_empty() || i.since_key + 1 >= KEY_EVERY;
                let packed = if key {
                    lz4_flex::block::compress_prepend_size(&w.buf)
                } else {
                    lz4_flex::block::compress_prepend_size(&xor(&i.key_raw, &w.buf))
                };
                i.since_key = if key { 0 } else { i.since_key + 1 };
                i.stats.raw = w.buf.len();
                if key {
                    std::mem::swap(&mut i.key_raw, &mut w.buf);
                }
                let entry = Entry { frame: job.frame, key, packed, sheets: job.sheets, painting };
                if i.entries.is_empty() {
                    // The oldest's sheets are the base.
                    if let Some(s) = &entry.sheets {
                        let mut base = std::mem::take(&mut i.base);
                        put(&mut base, s);
                        i.base = base;
                    }
                }
                i.bytes += entry.bytes();
                i.entries.push_back(entry);
                i.drop_old();
                i.stats.taken += 1;
                i.stats.packing += t.elapsed();
            }
        });
        let (to_worker, worker) = match started {
            Ok(worker) => (Some(tx), Some(worker)),
            Err(_) => (None, None),
        };
        History {
            inner,
            to_worker: Mutex::new(to_worker),
            pending: Mutex::new(None),
            give_back,
            sent: Default::default(),
            worker,
        }
    }

    /// The scene of picture `frame` (as the lister had it, the sheets'
    /// changes that came with it): kept, packed on the worker, unless it
    /// is busy with the one before (then passed by, its sheets kept for the
    /// next). The device and the 2D device go to the give-back once copied.
    pub fn push(&self, frame: u64, device: pci13::Device, tiles: tiles::Device, sheets: Option<SheetsSent>) {
        let sheets = then(self.pending.lock().unwrap().take(), sheets);
        let epoch = self.inner.lock().unwrap().epoch;
        let job = Job { epoch, frame, device, tiles, sheets };
        let sent = match self.to_worker.lock().unwrap().as_ref() {
            Some(tx) => tx.try_send(job),
            None => Err(mpsc::TrySendError::Disconnected(job)),
        };
        if sent.is_ok() {
            self.sent.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if let Err(mpsc::TrySendError::Full(job) | mpsc::TrySendError::Disconnected(job)) = sent {
            *self.pending.lock().unwrap() = job.sheets;
            self.inner.lock().unwrap().stats.skipped += 1;
            (self.give_back)(job.device, job.tiles);
        }
    }

    /// Wait (a second at most) for the worker to have packed every
    /// picture it was handed.
    pub fn settle(&self) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(1);
        let sent = self.sent.load(std::sync::atomic::Ordering::Relaxed);
        while self.inner.lock().unwrap().stats.taken < sent && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Start afresh (a state loaded, a reset: what came before is another
    /// run's), the pictures already on their way to the worker and the
    /// sheets of those passed by with it.
    pub fn clear(&self) {
        self.pending.lock().unwrap().take();
        let mut i = self.inner.lock().unwrap();
        i.epoch += 1;
        i.entries.clear();
        i.base.clear();
        i.bytes = 0;
        i.since_key = 0;
    }

    /// The first and the last picture held.
    pub fn range(&self) -> Option<(u64, u64)> {
        let i = self.inner.lock().unwrap();
        Some((i.entries.front()?.frame, i.entries.back()?.frame))
    }

    /// The pictures held, oldest first.
    pub fn frames(&self) -> Vec<u64> {
        self.inner.lock().unwrap().entries.iter().map(|e| e.frame).collect()
    }

    pub fn stats(&self) -> Stats {
        let i = self.inner.lock().unwrap();
        Stats {
            frames: i.entries.len(),
            first: i.entries.front().map_or(0, |e| e.frame),
            last: i.entries.back().map_or(0, |e| e.frame),
            bytes: i.bytes + 2 * i.base.len() + i.key_raw.len(),
            keys: i.entries.iter().filter(|e| e.key).count(),
            key_bytes: i.entries.iter().filter(|e| e.key).map(|e| e.packed.len()).sum(),
            ..i.stats
        }
    }

    /// The newest scene held at or before `frame`, unpacked, with the
    /// sheets as they were then and whether they have changed since.
    pub fn recall(&self, frame: u64) -> Result<(Recalled, Vec<u16>, bool), String> {
        let i = self.inner.lock().unwrap();
        let at = i.entries.iter().rposition(|e| e.frame <= frame).ok_or("no picture held that far back")?;
        let key = i.entries.range(..=at).rposition(|e| e.key).ok_or("history: no whole scene")?;
        let unpack = |d: &[u8]| lz4_flex::block::decompress_size_prepended(d).map_err(|e| format!("history: {e}"));
        let mut raw = unpack(&i.entries[key].packed)?;
        if at != key {
            raw = xor(&raw, &unpack(&i.entries[at].packed)?);
        }
        let mut r = state::Reader::new(&raw);
        let mut device = pci13::Device::default();
        let mut tiles = tiles::Device::default();
        device.load(&mut r).map_err(|e| format!("history: {e}"))?;
        tiles.load(&mut r).map_err(|e| format!("history: {e}"))?;
        tiles.painting = i.entries[at].painting.clone();
        let mut sheets = i.base.clone();
        for e in i.entries.range(1..=at) {
            if let Some(s) = &e.sheets {
                put(&mut sheets, s);
            }
        }
        let changed = i.entries.range(at + 1..).any(|e| e.sheets.is_some());
        Ok((Recalled { frame: i.entries[at].frame, device, tiles }, sheets, changed))
    }
}

impl Inner {
    /// Past the bounds, the oldest go: a whole scene and those packed
    /// against it, once the next whole one is itself as old as the span
    /// (so between the span and a group more are held), or too many or
    /// too large are; the oldest left is whole. Their sheets' changes go
    /// into the base.
    fn drop_old(&mut self) {
        loop {
            let newest = self.entries.back().map_or(0, |e| e.frame);
            let Some(next) = self.entries.iter().skip(1).position(|e| e.key).map(|n| n + 1) else { return };
            let old = self.entries[next].frame + self.span <= newest;
            if !(old || self.entries.len() > self.most || self.bytes > self.most_bytes) {
                return;
            }
            // The base has the first's changes; the rest's, and the new
            // first's, go into it.
            let mut base = std::mem::take(&mut self.base);
            for k in 0..next {
                let Some(gone) = self.entries.pop_front() else { break };
                self.bytes -= gone.bytes();
                if let Some(s) = gone.sheets.as_ref().filter(|_| k > 0) {
                    put(&mut base, s);
                }
            }
            if let Some(s) = self.entries.front().and_then(|e| e.sheets.as_ref()) {
                put(&mut base, s);
            }
            self.base = base;
        }
    }
}

impl Drop for History {
    fn drop(&mut self) {
        // The worker ends with its channel; it is waited for, so what it
        // held (the history's last packed pictures, its buffers) is freed
        // by the time the history is gone, and a player trimming its memory
        // after a game finds it free. Not when the worker itself drops the
        // history (its give-back held the last of what owns it).
        self.to_worker.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(w) = self.worker.take().filter(|w| w.thread().id() != std::thread::current().id()) {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device whose scene memory says `n` in its first bytes.
    fn device(n: u8) -> pci13::Device {
        let mut d = pci13::Device::default();
        d.memories[0] = vec![n; 4096];
        d.memories[1] = vec![7; 100 + n as usize];
        d
    }

    /// A part of the sheets: one point at `x` of the first row, `v`.
    fn point(x: usize, v: u16) -> SheetsSent {
        SheetsSent::Parts(vec![pci13::SheetPart { level: 0, x, y: 0, width: 1, height: 1, points: vec![v] }])
    }

    #[test]
    fn a_scene_comes_back_as_it_was_with_its_sheets_and_the_oldest_go_whole() {
        let h = History::new(0.5, usize::MAX, Box::new(|_, _| {}));
        let whole = vec![0u16; pci13::level_from(pci13::LEVELS)];
        for n in 0..200u32 {
            let sheets = match n {
                0 => Some(SheetsSent::Whole(whole.clone())),
                n if n % 7 == 0 => Some(point(n as usize % 50, n as u16)),
                _ => None,
            };
            h.push(1000 + n as u64, device(n as u8), tiles::Device::default(), sheets);
            // One at a time: the worker never passes one by.
            h.settle();
        }
        let (first, last) = h.range().unwrap();
        assert_eq!(last, 1199);
        // The span (30 frames) and a group of KEY_EVERY more at most; the
        // oldest whole.
        assert!(last - first < (30 + KEY_EVERY) as u64 && last - first >= 30, "{first}");
        for f in [first, first + 3, last - 1, last] {
            let (r, sheets, changed) = h.recall(f).unwrap();
            assert_eq!(r.frame, f);
            let n = (f - 1000) as u32;
            assert_eq!(r.device.memories[0], vec![n as u8; 4096]);
            assert_eq!(r.device.memories[1].len(), 100 + n as u8 as usize);
            // Each point as the last part placed there by then left it.
            for (x, got) in sheets.iter().take(50).enumerate() {
                let set = (0..=n).rev().find(|k| k % 7 == 0 && *k > 0 && *k as usize % 50 == x);
                assert_eq!(*got, set.map_or(0, |k| k as u16), "frame {f}, point {x}");
            }
            assert_eq!(changed, (n + 1..200).any(|k| k % 7 == 0), "frame {f}");
        }
        assert!(h.recall(first - 1).is_err());
    }

    /// A clear drops what came before it, the pictures already handed to
    /// the worker and the sheets of those passed by included: they are of
    /// the run before (a load, a reset).
    #[test]
    fn a_clear_drops_the_pictures_on_their_way_too() {
        // The worker waits in the give-back of the first picture until let go.
        let (hold, wait) = (Arc::new(Mutex::new(())), mpsc::channel::<()>());
        let (held, started) = (hold.lock().unwrap(), Mutex::new(wait.0));
        let h = {
            let hold = hold.clone();
            History::new(
                1.0,
                usize::MAX,
                Box::new(move |_, _| {
                    let _ = started.lock().unwrap().send(());
                    drop(hold.lock().unwrap());
                }),
            )
        };
        h.push(1, device(1), tiles::Device::default(), Some(point(1, 1)));
        wait.1.recv().unwrap();
        h.push(2, device(2), tiles::Device::default(), Some(point(2, 2)));
        h.clear();
        drop(held);
        h.settle();
        assert_eq!(h.range(), None);
        // The next picture starts the history, with none of the old sheets.
        h.push(10, device(10), tiles::Device::default(), Some(point(3, 3)));
        h.settle();
        assert_eq!(h.range(), Some((10, 10)));
        let (r, sheets, _) = h.recall(10).unwrap();
        assert_eq!(r.frame, 10);
        assert_eq!(&sheets[..4], &[0, 0, 0, 3]);
    }
}
