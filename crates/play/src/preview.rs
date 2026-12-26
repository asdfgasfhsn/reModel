//! The launcher's live attract mode previews: getting a game ready to show.
//!
//! A preview starts from a save state at the game's `attract_frame` (from
//! its manifest: a frame of the attract mode that shows it well), so it's
//! live almost at once. The state is made the first time a game is
//! previewed, by running it headless from power-on to that frame (with its
//! sound boards, so the preview has its sound), and kept in
//! `<data dir>/<set>/preview-<geometrizer>.save` (the save state format of
//! F5 and the slots), made again if it no longer loads. A fresh EEPROM is
//! used, never the player's.
//!
//! Each job runs on a thread of its own: loading the chips (and the state,
//! if there is one), or making the state. The board model can't move
//! between threads, so the main thread builds the preview's machine from
//! what a job hands back (`Ready`). One state is made at a time: making
//! another stops it. A job that only loads is dropped once its card isn't
//! selected any more; one making a state finishes it, so the next visit is
//! quick.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// A game ready to preview: its chips and the state to start from.
pub struct Ready {
    pub game: &'static romset::Game,
    pub roms: romset::RomSet,
    pub state: Vec<u8>,
    /// The state was made just now (else read from the cache).
    pub made: bool,
    /// Since the job started.
    pub took: Duration,
}

pub enum Event {
    Ready(Box<Ready>),
    /// The game can't be previewed (missing chips, say).
    Failed(String, String),
}

struct Job {
    set: String,
    cancel: Arc<AtomicBool>,
    /// Making the state: frames run so far, of `total`.
    making: bool,
    frames: Arc<AtomicU64>,
    total: u64,
}

/// The preview's cached state for `set` with the geometrizer `geo`.
pub fn cache_path(set: &str, geo: model2::geo::GeoMode) -> PathBuf {
    let geo = if geo == model2::geo::GeoMode::Chip { "chip" } else { "native" };
    crate::settings::data_dir().join(set).join(format!("preview-{geo}.save"))
}

pub struct Previews {
    jobs: Vec<Job>,
    tx: mpsc::Sender<(String, Result<Ready, String>)>,
    rx: mpsc::Receiver<(String, Result<Ready, String>)>,
}

impl Default for Previews {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Previews { jobs: Vec::new(), tx, rx }
    }
}

impl Previews {
    /// Get `game` ready to preview (from ROM folder `rom`, the geometrizer
    /// `geo`, the i960 interpreted if `interp`), unless it's on the way.
    /// Jobs only loading for other games are dropped; one making another
    /// game's state is too if this one needs making.
    pub fn request(&mut self, game: &'static romset::Game, rom: &Path, geo: model2::geo::GeoMode, interp: bool) {
        if self.jobs.iter().any(|j| j.set == game.id) {
            return;
        }
        let path = cache_path(game.id, geo);
        let make = !path.is_file();
        for j in &self.jobs {
            if !j.making || make {
                j.cancel.store(true, Ordering::Relaxed);
            }
        }
        self.jobs.retain(|j| !j.cancel.load(Ordering::Relaxed));
        let job = Job {
            set: game.id.to_string(),
            cancel: Arc::new(AtomicBool::new(false)),
            making: make,
            frames: Arc::new(AtomicU64::new(0)),
            total: game.attract_frame,
        };
        let (cancel, frames, tx, rom) = (job.cancel.clone(), job.frames.clone(), self.tx.clone(), rom.to_path_buf());
        let spawned =
            std::thread::Builder::new().name(format!("preview {}", game.id)).spawn(move || {
                give_back();
                let start = Instant::now();
                let result = prepare(game, &rom, geo, interp, &path, &cancel, &frames)
                    .map(|(roms, state, made)| Ready { game, roms, state, made, took: start.elapsed() });
                if !cancel.load(Ordering::Relaxed) || result.as_ref().is_ok_and(|r| r.made) {
                    let _ = tx.send((game.id.to_string(), result));
                }
            });
        if spawned.is_ok() {
            self.jobs.push(job);
        }
    }

    /// Drop the jobs that only load (nothing is selected that needs them).
    pub fn cancel_loads(&mut self) {
        for j in self.jobs.iter().filter(|j| !j.making) {
            j.cancel.store(true, Ordering::Relaxed);
        }
        self.jobs.retain(|j| j.making);
    }

    /// Stop everything (the launcher closed).
    pub fn cancel_all(&mut self) {
        for j in &self.jobs {
            j.cancel.store(true, Ordering::Relaxed);
        }
        self.jobs.clear();
    }

    /// How far making `set`'s state has got (0..1), if it's being made.
    pub fn progress(&self, set: &str) -> Option<f32> {
        let j = self.jobs.iter().find(|j| j.set == set && j.making)?;
        Some(j.frames.load(Ordering::Relaxed) as f32 / j.total.max(1) as f32)
    }

    /// Whether anything is on the way for `set`.
    pub fn pending(&self, set: &str) -> bool {
        self.jobs.iter().any(|j| j.set == set)
    }

    /// Jobs finished since the last call. A finished state-making job
    /// whose game isn't wanted any more has still cached it; it's reported
    /// all the same and the caller drops what it doesn't want.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok((set, result)) = self.rx.try_recv() {
            self.jobs.retain(|j| j.set != set);
            out.push(match result {
                Ok(r) => Event::Ready(Box::new(r)),
                Err(e) => Event::Failed(set, e),
            });
        }
        out
    }
}

/// Make the allocator give a preview's memory back when it is dropped. A
/// preview takes and frees hundreds of megabytes, and glibc keeps much of
/// it: once a big block has been freed it raises the size it maps on its own,
/// and browsing the launcher grew without end. Fixed, blocks this big (chip
/// data) are mapped and returned whole, while smaller ones, such as a frame's,
/// stay in the heap. Call once, at start, before other threads.
pub fn keep_memory_down() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: sets two of the allocator's sizes; no memory is touched.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 8 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 16 << 20);
    }
}

/// Hand the allocator's free pages back to the system, before the next
/// preview is loaded (the last one has been dropped by then): what
/// [`keep_memory_down`] leaves in the heap. A few milliseconds, off the main
/// thread.
fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: no arguments but the slack to keep; it frees nothing in use.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Load the chips, and the cached state or make it. Returns them and
/// whether the state was made.
fn prepare(
    game: &'static romset::Game,
    rom: &Path,
    geo: model2::geo::GeoMode,
    interp: bool,
    path: &Path,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<(romset::RomSet, Vec<u8>, bool), String> {
    let roms = romset::RomSet::load(game, rom, false).map_err(|e| e.to_string())?;
    if let Ok(state) = std::fs::read(path) {
        return Ok((roms, state, false));
    }
    let state = make_state(&roms, geo, interp, cancel, frames)?;
    // Written whole, then renamed: a half-written cache never loads.
    let tmp = path.with_extension("save.part");
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&tmp, &state))
        .and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = written {
        eprintln!("preview: can't keep {}: {e}", path.display());
    }
    Ok((roms, state, true))
}

/// Run the game from power-on to its attract frame, with its sound boards
/// (on a thread of their own, as in play), and save it.
fn make_state(
    roms: &romset::RomSet,
    geo: model2::geo::GeoMode,
    interp: bool,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<Vec<u8>, String> {
    let mut m = model2::Machine::new(roms);
    if interp {
        m.disable_native();
    }
    m.bus.geo.set_mode(geo);
    let (link, boards) = mpsc::channel::<(Vec<(u64, bool, u8)>, u64)>();
    let mut live = model2::audio::Live::new(roms);
    let sound = std::thread::Builder::new()
        .name("preview sound".into())
        .spawn(move || {
            let mut pcm = Vec::new();
            while let Ok((bytes, until)) = boards.recv() {
                pcm.clear();
                live.feed(&bytes, until, &mut pcm);
            }
            state::to_bytes(&live)
        })
        .map_err(|e| e.to_string())?;
    let target = roms.game.attract_frame;
    while m.frames < target {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        m.run_slice(u64::MAX).map_err(|e| format!("stopped at frame {}: {e:?}", m.frames))?;
        let _ = link.send((std::mem::take(&mut m.bus.uart_log), m.bus.now));
        frames.store(m.frames, Ordering::Relaxed);
    }
    drop(link);
    let live = sound.join().map_err(|_| "the sound boards stopped".to_string())?;
    Ok(model2::save_session_parts(&mut m, Some(live)))
}
/// The games whose preview failed: why, and their files as they were then,
/// so that one that has been repaired is tried again.
#[derive(Default)]
pub struct Failed(std::collections::HashMap<String, (String, Files, Instant)>);

/// How often a failed game's files are looked at again (it is asked about at
/// every redraw).
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// The size and time of each file `set` may be loaded from: its own and its
/// title's, as archives or a folder.
type Files = Vec<Option<(u64, std::time::SystemTime)>>;

fn files(rom: &std::path::Path, set: &str) -> Files {
    [set, romset::variants::title_of(set)]
        .iter()
        .flat_map(|id| [format!("{id}.zip"), format!("{id}.7z"), id.to_string()])
        .map(|name| std::fs::metadata(rom.join(name)).ok().and_then(|m| Some((m.len(), m.modified().ok()?))))
        .collect()
}

impl Failed {
    pub fn insert(&mut self, set: &str, why: String, rom: &std::path::Path) {
        self.0.insert(set.to_string(), (why, files(rom, set), Instant::now()));
    }

    pub fn why(&self, set: &str) -> Option<&str> {
        self.0.get(set).map(|f| f.0.as_str())
    }

    /// Whether `set` still can't be previewed: forgotten once its files in
    /// `rom` are not what they were.
    pub fn still(&mut self, set: &str, rom: &std::path::Path) -> bool {
        self.still_at(set, rom, Instant::now())
    }

    fn still_at(&mut self, set: &str, rom: &std::path::Path, now: Instant) -> bool {
        let Some(f) = self.0.get_mut(set) else { return false };
        if now.saturating_duration_since(f.2) < LOOK_AGAIN {
            return true;
        }
        f.2 = now;
        if f.1 != files(rom, set) {
            self.0.remove(set);
        }
        self.0.contains_key(set)
    }

    pub fn remove(&mut self, set: &str) {
        self.0.remove(set);
    }

    /// (A rescan: everything gets another try.)
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod failed_tests {
    use super::*;

    #[test]
    fn a_repaired_file_gets_another_try() {
        let rom = std::env::temp_dir().join(format!("remodel-failed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&rom);
        std::fs::create_dir_all(&rom).unwrap();
        std::fs::write(rom.join("stcc.zip"), b"junk").unwrap();
        let mut failed = Failed::default();
        failed.insert("stcc", "not a zip archive".into(), &rom);
        let later = Instant::now() + 2 * LOOK_AGAIN;
        assert!(failed.still_at("stcc", &rom, later));
        std::fs::write(rom.join("stcc.zip"), b"another file").unwrap();
        // Asked again at once, the files are not read.
        assert!(failed.still_at("stcc", &rom, later));
        let later = later + 2 * LOOK_AGAIN;
        assert!(!failed.still_at("stcc", &rom, later) && failed.why("stcc").is_none());
        // A variant's title's file counts too.
        failed.insert("stcca", "chips missing".into(), &rom);
        std::fs::remove_file(rom.join("stcc.zip")).unwrap();
        assert!(!failed.still_at("stcca", &rom, later + 2 * LOOK_AGAIN));
        failed.insert("stcc", "why".into(), &rom);
        failed.clear();
        assert!(!failed.still("stcc", &rom));
        std::fs::remove_dir_all(&rom).unwrap();
    }
}
