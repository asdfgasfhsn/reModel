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

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Slots in the ring: frames that can be waiting for their result.
const SLOTS: usize = 6;

/// The features the timer needs.
pub fn features() -> wgpu::Features {
    wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
}

struct Slot {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    /// A map is asked for and not yet read: when it began, and whether the
    /// map has completed.
    pending: Option<(Instant, Arc<AtomicBool>)>,
}

pub struct GpuTimer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    period: f32,
    slots: Vec<Slot>,
    next: usize,
    /// The slot a frame has begun in (`begin`), until `end`.
    open: Option<(usize, Instant)>,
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
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let slots = (0..SLOTS)
            .map(|_| Slot {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("gpu time"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu time resolve"),
                    size: 16,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                read: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu time read"),
                    size: 16,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                pending: None,
            })
            .collect();
        GpuTimer {
            device: device.clone(),
            queue: queue.clone(),
            period: queue.get_timestamp_period(),
            slots,
            next: 0,
            open: None,
            skipped: 0,
        }
    }

    /// Read the results that are ready (GPU milliseconds, in order), and
    /// let the device run the map callbacks.
    pub fn collect(&mut self) -> Vec<f32> {
        let _ = self.device.poll(wgpu::PollType::Poll);
        let mut done: Vec<(Instant, f32)> = Vec::new();
        for s in &mut self.slots {
            let Some((at, flag)) = &s.pending else { continue };
            if !flag.load(Ordering::Acquire) {
                continue;
            }
            let at = *at;
            let ticks = {
                let view = s.read.slice(..).get_mapped_range();
                match view {
                    Ok(v) => {
                        let t0 = u64::from_le_bytes(v[0..8].try_into().unwrap());
                        let t1 = u64::from_le_bytes(v[8..16].try_into().unwrap());
                        Some(t1.saturating_sub(t0))
                    }
                    Err(_) => None,
                }
            };
            s.read.unmap();
            s.pending = None;
            if let Some(t) = ticks {
                done.push((at, (t as f64 * self.period as f64 / 1e6) as f32));
            }
        }
        done.sort_by_key(|d| d.0);
        let mut r = RECENT.lock().unwrap();
        r.extend(done.iter().copied());
        let over = r.len().saturating_sub(32);
        r.drain(..over);
        done.into_iter().map(|d| d.1).collect()
    }

    /// Timing is off for this frame: no submissions, no map, and no poll
    /// unless a frame is still in flight; results that are ready are read.
    pub fn collect_idle(&mut self) -> Vec<f32> {
        self.open = None;
        if self.slots.iter().any(|s| s.pending.is_some()) {
            self.collect()
        } else {
            Vec::new()
        }
    }

    /// The first mark, before the frame's first pass.
    pub fn begin(&mut self) {
        self.open = None;
        let i = self.next;
        if self.slots[i].pending.is_some() {
            self.skipped += 1;
            return;
        }
        self.next = (i + 1) % SLOTS;
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gpu time") });
        enc.write_timestamp(&self.slots[i].queries, 0);
        self.queue.submit([enc.finish()]);
        self.open = Some((i, Instant::now()));
    }

    /// The last mark, after the frame's last pass; asks for the result.
    pub fn end(&mut self) {
        let Some((i, at)) = self.open.take() else { return };
        let s = &mut self.slots[i];
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gpu time") });
        enc.write_timestamp(&s.queries, 1);
        enc.resolve_query_set(&s.queries, 0..2, &s.resolve, 0);
        enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, 16);
        self.queue.submit([enc.finish()]);
        let flag = Arc::new(AtomicBool::new(false));
        let f = flag.clone();
        s.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            if r.is_ok() {
                f.store(true, Ordering::Release);
            }
        });
        s.pending = Some((at, flag));
    }
}
