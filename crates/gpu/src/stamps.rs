//! Timestamp pairs around GPU work, in a ring, read a few frames later
//! without waiting: the screen filters' own time (`screen.rs`) and the
//! player's time for a whole frame (`play/src/gputime.rs`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The features the ring needs.
pub fn features() -> wgpu::Features {
    wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
}

struct Slot {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: State,
}

enum State {
    Free,
    /// Both marks are in commands not yet asked for.
    Recorded,
    Mapping(Arc<AtomicBool>),
}

pub struct Stamps {
    slots: Vec<Slot>,
    /// Nanoseconds a tick.
    period: f32,
}

impl Stamps {
    /// A ring of `n` pairs; None where the device has no timestamps inside
    /// encoders.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, n: usize) -> Option<Stamps> {
        if !device.features().contains(features()) {
            return None;
        }
        let buffer = |usage| {
            let d = wgpu::BufferDescriptor { label: Some("gpu time"), size: 16, usage, mapped_at_creation: false };
            device.create_buffer(&d)
        };
        let slots = (0..n)
            .map(|_| Slot {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("gpu time"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                state: State::Free,
            })
            .collect();
        Some(Stamps { slots, period: queue.get_timestamp_period() })
    }

    /// A slot with nothing in flight.
    pub fn free(&self) -> Option<usize> {
        self.slots.iter().position(|s| matches!(s.state, State::Free))
    }

    /// Whether any result is still to come.
    pub fn busy(&self) -> bool {
        self.slots.iter().any(|s| !matches!(s.state, State::Free))
    }

    /// The first mark of slot `i`.
    pub fn begin(&self, enc: &mut wgpu::CommandEncoder, i: usize) {
        enc.write_timestamp(&self.slots[i].queries, 0);
    }

    /// The last mark of slot `i`. [`Stamps::ask`] for it once `enc` has been
    /// submitted.
    pub fn end(&mut self, enc: &mut wgpu::CommandEncoder, i: usize) {
        let s = &mut self.slots[i];
        enc.write_timestamp(&s.queries, 1);
        enc.resolve_query_set(&s.queries, 0..2, &s.resolve, 0);
        enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, 16);
        s.state = State::Recorded;
    }

    /// Ask for the results of the slots ended (and submitted) since.
    pub fn ask(&mut self) {
        for s in &mut self.slots {
            if matches!(s.state, State::Recorded) {
                let ready = Arc::new(AtomicBool::new(false));
                let flag = ready.clone();
                s.read.slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(r.is_ok(), Ordering::Release));
                s.state = State::Mapping(ready);
            }
        }
    }

    /// The results that are ready: slot and milliseconds. Lets the device
    /// run the map callbacks.
    pub fn read(&mut self, device: &wgpu::Device) -> Vec<(usize, f32)> {
        let _ = device.poll(wgpu::PollType::Poll);
        let ms = self.period as f64 / 1e6;
        let mut done = Vec::new();
        for (i, s) in self.slots.iter_mut().enumerate() {
            if !matches!(&s.state, State::Mapping(ready) if ready.load(Ordering::Acquire)) {
                continue;
            }
            if let Ok(v) = s.read.slice(..).get_mapped_range() {
                let at = |i: usize| u64::from_le_bytes(v[i * 8..i * 8 + 8].try_into().expect("eight bytes"));
                done.push((i, (at(1).saturating_sub(at(0)) as f64 * ms) as f32));
            }
            s.read.unmap();
            s.state = State::Free;
        }
        done
    }
}
