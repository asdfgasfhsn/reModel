//! The too-slow rule of the screen filters (docs/play.md, "Screen filter"):
//! a filter that takes over a quarter of a refresh on the GPU while frames
//! are late, two windows running, is turned off for the run. The setting is
//! kept; choosing the filter again tries it again.

use std::time::{Duration, Instant};

/// Frames to a window.
const WINDOW: usize = 60;
/// Late redraws in a window that make frames "late": one hitch is not it.
const LATE: u32 = 3;
/// Windows running that turn a filter off.
const STRIKES: u8 = 2;

/// A filter turned off for being too slow: the GPU milliseconds it took a
/// frame and what it had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slow {
    pub filter: gpu::Filter,
    pub ms: f32,
    pub limit: f32,
}

#[derive(Debug, Default)]
pub struct Watch {
    filter: gpu::Filter,
    samples: Vec<f32>,
    late: u32,
    strikes: u8,
    /// The times that came in and the redraw before, between calls of
    /// [`Watch::drawn`].
    times: Vec<f32>,
    before: Option<Instant>,
}

impl Watch {
    /// The filter's GPU times a draw reported.
    pub fn times(&mut self, ms: &[f32]) {
        self.times.extend_from_slice(ms);
    }

    /// A redraw was handed to drawing with `filter`: `running`, of the game
    /// running (not behind a menu, a preview, or just started). It is late
    /// if it came over `late_after` after the one before.
    pub fn drawn(
        &mut self,
        running: bool,
        filter: gpu::Filter,
        refresh: Duration,
        late_after: Duration,
        now: Instant,
    ) -> Option<Slow> {
        let times = std::mem::take(&mut self.times);
        let before = std::mem::replace(&mut self.before, running.then_some(now));
        let Some(before) = before.filter(|_| running) else { return None };
        self.redraw(filter, refresh.as_secs_f32() * 1000.0, &times, now - before > late_after)
    }

    /// A redraw of the running game: the filter it drew with, the display's
    /// refresh in milliseconds, the filter's GPU times that came in (of
    /// frames a little before), and whether this redraw came late. The
    /// filter to turn off, once.
    pub fn redraw(&mut self, filter: gpu::Filter, refresh_ms: f32, gpu_ms: &[f32], late: bool) -> Option<Slow> {
        if filter != self.filter || filter == gpu::Filter::Off {
            (self.filter, self.late, self.strikes) = (filter, 0, 0);
            self.samples.clear();
            return None;
        }
        self.late += u32::from(late);
        self.samples.extend_from_slice(gpu_ms);
        if self.samples.len() < WINDOW {
            return None;
        }
        self.samples.sort_by(f32::total_cmp);
        let ms = self.samples[self.samples.len() / 2];
        let limit = refresh_ms / 4.0;
        self.strikes = if ms > limit && self.late >= LATE { self.strikes + 1 } else { 0 };
        (self.samples, self.late) = (Vec::new(), 0);
        (self.strikes >= STRIKES).then(|| {
            self.strikes = 0;
            Slow { filter, ms, limit }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpu::Filter::{ArcadeCrt, Lines, Off};

    /// `n` redraws, one in `every` late (0: none), each with a time of `ms`.
    fn run(w: &mut Watch, filter: gpu::Filter, n: usize, ms: f32, every: usize) -> Vec<Slow> {
        let late = |i: usize| every > 0 && i.is_multiple_of(every);
        (0..n).filter_map(|i| w.redraw(filter, 16.0, &[ms], late(i))).collect()
    }

    #[test]
    fn slow_and_late_twice_running_turns_it_off() {
        let mut w = Watch::default();
        assert_eq!(run(&mut w, ArcadeCrt, 61, 6.0, 10), []);
        assert_eq!(run(&mut w, ArcadeCrt, 60, 6.0, 10), [Slow { filter: ArcadeCrt, ms: 6.0, limit: 4.0 }]);
    }

    #[test]
    fn slow_but_on_time_or_late_but_quick_stays() {
        let mut w = Watch::default();
        assert_eq!(run(&mut w, ArcadeCrt, 600, 6.0, 0), []);
        assert_eq!(run(&mut w, ArcadeCrt, 600, 3.9, 2), []);
        // One late frame a window is a hitch.
        assert_eq!(run(&mut w, ArcadeCrt, 600, 6.0, 60), []);
    }

    #[test]
    fn a_good_window_or_another_filter_starts_over() {
        let mut w = Watch::default();
        run(&mut w, ArcadeCrt, 61, 6.0, 10);
        run(&mut w, ArcadeCrt, 60, 1.0, 10);
        assert_eq!(run(&mut w, ArcadeCrt, 60, 6.0, 10), []);
        assert_eq!(run(&mut w, Lines, 61, 6.0, 10), []);
        assert_eq!(run(&mut w, Off, 600, 6.0, 1), []);
    }
}
