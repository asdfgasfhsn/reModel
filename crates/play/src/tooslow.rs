//! The too-slow rule of the screen filters (docs/play.md, "Screen filter"):
//! a filter that takes over a quarter of a refresh on the GPU (and never
//! under 4 ms) while frames are late, two windows running, is turned off for
//! the run, where that would help: the whole picture takes over a refresh
//! with it and would take under one without. The setting is
//! kept; choosing the filter again tries it again.

use std::time::{Duration, Instant};

/// Frames to a window.
const WINDOW: usize = 60;
/// Late redraws in a window that make frames "late": one hitch is not it.
const LATE: u32 = 3;
/// Windows running that turn a filter off.
const STRIKES: u8 = 2;
/// A filter always has this long, however fast the display.
const LEAST_MS: f32 = 4.0;
/// A redraw this many refreshes after the one before is not a late frame:
/// the window was hidden (one redraw a second) or something else stopped.
const AWAY: u32 = 4;

/// A filter turned off for being too slow: the GPU milliseconds it took a
/// frame and what it had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slow {
    pub filter: gpu::Filter,
    pub ms: f32,
    pub limit: f32,
}

impl Slow {
    /// What the player is told, on both boards.
    pub fn said(&self) -> String {
        format!("{} made frames late ({:.1} ms a frame). It is off.", self.filter.label(), self.ms)
    }
}

#[derive(Debug, Default)]
pub struct Watch {
    filter: gpu::Filter,
    samples: Vec<f32>,
    /// The GPU's time for the whole picture of those frames (`gputime`).
    wholes: Vec<f32>,
    late: u32,
    strikes: u8,
    /// The times that came in and the redraw before, between calls of
    /// [`Watch::drawn`].
    times: Vec<f32>,
    whole_times: Vec<f32>,
    before: Option<Instant>,
}

impl Watch {
    /// The filter's GPU times a draw reported.
    pub fn times(&mut self, ms: &[f32]) {
        self.times.extend_from_slice(ms);
    }

    /// The whole picture's GPU times a draw reported, the filter in them.
    pub fn whole(&mut self, ms: &[f32]) {
        self.whole_times.extend_from_slice(ms);
    }

    /// A redraw was handed to drawing with `filter`: `running`, of the game
    /// running (not behind a menu, a preview, or just started). It is late
    /// if it came over `late_after` after the one before, and under [`AWAY`]
    /// refreshes.
    pub fn drawn(
        &mut self,
        running: bool,
        filter: gpu::Filter,
        refresh: Duration,
        late_after: Duration,
        now: Instant,
    ) -> Option<Slow> {
        let (times, wholes) = (std::mem::take(&mut self.times), std::mem::take(&mut self.whole_times));
        let before = std::mem::replace(&mut self.before, running.then_some(now));
        let before = before.filter(|_| running)?;
        let gap = now - before;
        let late = gap > late_after && gap < refresh * AWAY;
        self.redraw(filter, refresh.as_secs_f32() * 1000.0, &times, &wholes, late)
    }

    /// A redraw of the running game: the filter it drew with, the display's
    /// refresh in milliseconds, the filter's and the whole picture's GPU
    /// times that came in (of frames a little before), and whether this
    /// redraw came late. The filter to turn off, once.
    pub fn redraw(
        &mut self,
        filter: gpu::Filter,
        refresh_ms: f32,
        gpu_ms: &[f32],
        whole_ms: &[f32],
        late: bool,
    ) -> Option<Slow> {
        if filter != self.filter || filter == gpu::Filter::Off {
            (self.filter, self.late, self.strikes) = (filter, 0, 0);
            self.samples.clear();
            self.wholes.clear();
            return None;
        }
        self.late += u32::from(late);
        self.samples.extend_from_slice(gpu_ms);
        self.wholes.extend_from_slice(whole_ms);
        if self.samples.len() < WINDOW {
            return None;
        }
        let ms = median(&mut self.samples);
        // Without the whole picture's time nothing says it would help.
        let whole = median(&mut self.wholes);
        let limit = (refresh_ms / 4.0).max(LEAST_MS);
        let helps = whole > refresh_ms && whole - ms < refresh_ms;
        self.strikes = if ms > limit && helps && self.late >= LATE { self.strikes + 1 } else { 0 };
        self.samples.clear();
        self.wholes.clear();
        self.late = 0;
        (self.strikes >= STRIKES).then(|| {
            self.strikes = 0;
            Slow { filter, ms, limit }
        })
    }
}

/// The median of `v`, 0 for none.
fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpu::Filter::{ArcadeCrt, Lines, Off};

    /// `n` redraws, one in `every` late (0: none), each with a time of `ms`
    /// in a picture that takes 14 ms without it.
    fn run(w: &mut Watch, filter: gpu::Filter, n: usize, ms: f32, every: usize) -> Vec<Slow> {
        let late = |i: usize| every > 0 && i.is_multiple_of(every);
        (0..n).filter_map(|i| w.redraw(filter, 16.0, &[ms], &[14.0 + ms], late(i))).collect()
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
    fn a_fast_display_still_gives_four_milliseconds() {
        let mut w = Watch::default();
        assert_eq!((0..600).filter_map(|i| w.redraw(Lines, 4.2, &[3.0], &[6.0], i % 2 == 0)).count(), 0);
    }

    /// Redraws `gap` ms apart on a 60 Hz display, late from 25 ms.
    fn apart(gap: u64) -> usize {
        let (mut w, start) = (Watch::default(), Instant::now());
        let ms = Duration::from_millis;
        let trips = (0..300u64).filter_map(|i| {
            w.times(&[6.0]);
            w.whole(&[20.0]);
            w.drawn(true, ArcadeCrt, ms(16), ms(25), start + ms(i * gap))
        });
        trips.count()
    }

    #[test]
    fn a_hidden_windows_redraws_are_not_late_frames() {
        assert!(apart(33) > 0);
        assert_eq!((apart(16), apart(1000)), (0, 0));
    }

    /// Times measured on an integrated GPU at 7680x4320: Arcade CRT over
    /// the limit, and the game as late without it.
    #[test]
    fn a_picture_slow_without_the_filter_keeps_it() {
        let trips = |filter: f32, whole: &[f32]| {
            let mut w = Watch::default();
            (0..600).filter_map(|_| w.redraw(ArcadeCrt, 16.7, &[filter], whole, true)).count()
        };
        assert_eq!(trips(4.6, &[43.0]), 0);
        // Under a refresh with it: the lateness is something else's.
        assert_eq!(trips(4.6, &[12.0]), 0);
        // Over with it, under without.
        assert!(trips(4.6, &[19.0]) > 0);
        assert_eq!(trips(4.6, &[]), 0);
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
