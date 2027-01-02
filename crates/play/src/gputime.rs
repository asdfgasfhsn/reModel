//! `--perf-log`: how long the GPU took on each frame's submissions, from
//! timestamp queries (docs/play.md, "The renderer's time and memory").
//!
//! A frame's draw writes one timestamp in a tiny submission before its
//! first pass and one in another after its last, resolves the pair into a
//! buffer and asks for it to be mapped. Nothing waits for the result: a
//! few frames later, when the map has completed, [`GpuTimer::collect`]
//! reads it. The time is from the GPU reaching the first mark to reaching
//! the last, so it includes any idle between the frame's submissions, but
//! not the wait for the surface's texture or the present. A slot still in
//! flight when its turn comes round again skips that frame.

use gpu::stamps::Stamps;
use std::sync::Mutex;
use std::time::Instant;

/// Slots in the ring: frames that can be waiting for their result.
const SLOTS: usize = 6;

pub use gpu::stamps::features;

/// [`features`] if `adapter` has them, else none.
pub fn available(adapter: &wgpu::Adapter) -> wgpu::Features {
    let want = features();
    if adapter.features().contains(want) {
        want
    } else {
        wgpu::Features::empty()
    }
}

/// The GPU's time for the latest frame measured, as the performance
/// overlay shows it: the newest result, dropped a second after results
/// stop (timing turned off), so the last is not shown as current.
#[derive(Clone, Copy, Debug)]
pub struct Latest {
    ms: Option<f32>,
    at: Instant,
}

impl Default for Latest {
    fn default() -> Self {
        Latest { ms: None, at: Instant::now() }
    }
}

impl Latest {
    /// A redraw's results (`GpuTimer::finish`), at `now`.
    pub fn note(&mut self, results: &[f32], now: Instant) {
        if let Some(&ms) = results.last() {
            self.ms = Some(ms);
            self.at = now;
        } else if self.ms.is_some() && now.saturating_duration_since(self.at) > std::time::Duration::from_secs(1) {
            self.ms = None;
        }
    }

    pub fn ms(&self) -> Option<f32> {
        self.ms
    }
}

pub struct GpuTimer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    stamps: Stamps,
    /// When the frame in each slot began.
    at: [Instant; SLOTS],
    /// The slot a frame has begun in (`begin`), until `end`.
    open: Option<usize>,
    /// Frames skipped because every slot was in flight.
    pub skipped: u64,
}

/// The last results (when the frame began, GPU milliseconds), for the
/// `gap` line, which is printed on another thread.
static RECENT: Mutex<Vec<(Instant, f32)>> = Mutex::new(Vec::new());

/// The GPU time of a frame that began at or after `from`, the longest of
/// them; else the longest of the last three measured (earlier frames: the
/// results of the frames in the gap come a few frames later), flagged.
pub fn near(from: Instant) -> Option<(f32, bool)> {
    let r = RECENT.lock().unwrap();
    let within = r
        .iter()
        .filter(|(t, _)| *t >= from)
        .map(|(_, ms)| *ms)
        .fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.max(v))));
    match within {
        Some(ms) => Some((ms, true)),
        None => r.iter().rev().take(3).map(|(_, ms)| *ms).reduce(f32::max).map(|ms| (ms, false)),
    }
}

impl GpuTimer {
    /// None where the device has no timestamps.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        Some(GpuTimer {
            device: device.clone(),
            queue: queue.clone(),
            stamps: Stamps::new(device, queue, SLOTS)?,
            at: [Instant::now(); SLOTS],
            open: None,
            skipped: 0,
        })
    }

    /// Read the results that are ready (GPU milliseconds, in order), and
    /// let the device run the map callbacks.
    pub fn collect(&mut self) -> Vec<f32> {
        let read = self.stamps.read(&self.device);
        let mut done: Vec<(Instant, f32)> = read.into_iter().map(|(i, ms)| (self.at[i], ms)).collect();
        done.sort_by_key(|d| d.0);
        let mut r = RECENT.lock().unwrap();
        r.extend(done.iter().copied());
        let over = r.len().saturating_sub(32);
        r.drain(..over);
        done.into_iter().map(|d| d.1).collect()
    }

    /// After a frame's last pass: its mark and the results that are ready
    /// when it was `timed` (begun with [`Self::begin`]), else
    /// [`Self::collect_idle`] (which still reads the frames in flight).
    pub fn finish(&mut self, timed: bool) -> Vec<f32> {
        if timed {
            self.end();
            self.collect()
        } else {
            self.collect_idle()
        }
    }

    /// Timing is off for this frame: no submissions, no map, and no poll
    /// unless a frame is still in flight; results that are ready are read.
    pub fn collect_idle(&mut self) -> Vec<f32> {
        self.open = None;
        if self.stamps.busy() {
            self.collect()
        } else {
            Vec::new()
        }
    }

    fn encoder(&self) -> wgpu::CommandEncoder {
        self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gpu time") })
    }

    /// The first mark, before the frame's first pass.
    pub fn begin(&mut self) {
        self.open = self.stamps.free();
        let Some(i) = self.open else {
            self.skipped += 1;
            return;
        };
        let mut enc = self.encoder();
        self.stamps.begin(&mut enc, i);
        self.queue.submit([enc.finish()]);
        self.at[i] = Instant::now();
    }

    /// The last mark, after the frame's last pass; asks for the result.
    pub fn end(&mut self) {
        let Some(i) = self.open.take() else { return };
        let mut enc = self.encoder();
        self.stamps.end(&mut enc, i);
        self.queue.submit([enc.finish()]);
        self.stamps.ask();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The newest result is shown, and dropped a second after results stop.
    #[test]
    fn the_latest_gpu_time_goes_a_second_after_results_stop() {
        let t0 = Instant::now();
        let mut l = Latest::default();
        assert_eq!(l.ms(), None);
        l.note(&[2.0, 3.5], t0);
        assert_eq!(l.ms(), Some(3.5));
        l.note(&[], t0 + Duration::from_millis(900));
        assert_eq!(l.ms(), Some(3.5));
        l.note(&[], t0 + Duration::from_millis(1100));
        assert_eq!(l.ms(), None);
        l.note(&[1.25], t0 + Duration::from_millis(1200));
        assert_eq!(l.ms(), Some(1.25));
    }
}
