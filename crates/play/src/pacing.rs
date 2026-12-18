//! A cheap running record of how a session paced, for Report a problem
//! (`pacing.txt`) when `--perf-log` was not on: two fixed-size histograms
//! (the time between redraws, and the host's emulation time per game
//! frame), a few counters, and how long the session has run. Nothing here
//! grows with the session; the percentiles are read off the buckets, so
//! they are right to a bucket's width (a quarter of a millisecond).

use std::time::{Duration, Instant};

/// Bucket width in milliseconds, and the buckets: up to 64 ms; anything
/// longer counts in the last bucket and in `worst`.
const STEP_MS: f64 = 0.25;
const BUCKETS: usize = 256;

#[derive(Clone)]
pub struct Hist {
    n: [u32; BUCKETS],
    count: u64,
    worst: f64,
}

impl Default for Hist {
    fn default() -> Self {
        Hist { n: [0; BUCKETS], count: 0, worst: 0.0 }
    }
}

impl Hist {
    pub fn add(&mut self, ms: f64) {
        let i = ((ms / STEP_MS) as usize).min(BUCKETS - 1);
        self.n[i] = self.n[i].saturating_add(1);
        self.count += 1;
        self.worst = self.worst.max(ms);
    }

    /// The `p`th percentile (0 to 1), in milliseconds: the middle of the
    /// bucket it falls in; None for an empty histogram.
    pub fn percentile(&self, p: f64) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        let want = ((self.count as f64 * p).ceil() as u64).clamp(1, self.count);
        let mut seen = 0u64;
        for (i, &c) in self.n.iter().enumerate() {
            seen += c as u64;
            if seen >= want {
                // The last bucket is open-ended: say the worst there.
                return Some(if i == BUCKETS - 1 { self.worst } else { (i as f64 + 0.5) * STEP_MS });
            }
        }
        Some(self.worst)
    }

    fn line(&self, name: &str) -> String {
        match (self.percentile(0.5), self.percentile(0.95), self.percentile(0.99)) {
            (Some(m), Some(a), Some(b)) => format!(
                "{name:<13}median {m:.2}, p95 {a:.2}, p99 {b:.2}, worst {:.1} (ms, over {} samples)",
                self.worst, self.count
            ),
            _ => format!("{name:<13}no samples yet"),
        }
    }
}

/// One game session's pacing.
pub struct Pacing {
    started: Instant,
    last: Option<Instant>,
    paused_since: Option<Instant>,
    paused: Duration,
    /// Time between one redraw and the next (not across a pause).
    pub interval: Hist,
    /// Emulation time per game frame, a redraw's time shared among its frames.
    pub emulate: Hist,
    frames: u64,
    /// Frames emulated in more than the game's frame period.
    slow: u64,
    /// Redraws that came more than 25 and more than 50 ms after the last.
    over_25: u64,
    over_50: u64,
}

impl Pacing {
    pub fn new(now: Instant) -> Pacing {
        Pacing {
            started: now,
            last: None,
            paused_since: None,
            paused: Duration::ZERO,
            interval: Hist::default(),
            emulate: Hist::default(),
            frames: 0,
            slow: 0,
            over_25: 0,
            over_50: 0,
        }
    }

    /// The game is paused (a menu, photo mode, the launcher): the gap to
    /// the next redraw is not a stall.
    pub fn pause(&mut self, now: Instant) {
        self.last = None;
        self.paused_since.get_or_insert(now);
    }

    /// A redraw that ran `ran` frames, `emulate` of host time in all;
    /// `period_ms` is the game's frame period (the budget).
    pub fn redraw(&mut self, now: Instant, ran: u32, emulate: Duration, period_ms: f64) {
        if let Some(p) = self.paused_since.take() {
            self.paused += now.saturating_duration_since(p);
        }
        // Every redraw counts for the interval, one that ran no frame too: a
        // display faster than the game (60 Hz against 57.5) has such redraws
        // by design, and timing only those that ran frames would count each
        // as a 33 ms stall.
        if let Some(l) = self.last {
            let ms = now.saturating_duration_since(l).as_secs_f64() * 1000.0;
            self.interval.add(ms);
            self.over_25 += (ms > 25.0) as u64;
            self.over_50 += (ms > 50.0) as u64;
        }
        self.last = Some(now);
        if ran == 0 {
            return;
        }
        let per = emulate.as_secs_f64() * 1000.0 / ran as f64;
        for _ in 0..ran {
            self.emulate.add(per);
        }
        self.frames += ran as u64;
        if per > period_ms {
            self.slow += ran as u64;
        }
    }

    /// The summary, the text of `pacing.txt`. `underruns`: the audio's.
    pub fn text(&self, now: Instant, underruns: Option<u64>) -> String {
        let mut paused = self.paused;
        if let Some(p) = self.paused_since {
            paused += now.saturating_duration_since(p);
        }
        let total = now.saturating_duration_since(self.started);
        let mut s = String::new();
        s.push_str(&format!(
            "Session      {} since the game started, {} of it paused (menus, photo mode)\n",
            clock(total),
            clock(paused)
        ));
        s.push_str(&format!("Frames       {} emulated\n", self.frames));
        s.push_str(&format!("{}\n", self.interval.line("Redraws")));
        s.push_str(&format!("{}\n", self.emulate.line("Emulation")));
        s.push_str(&format!("Slow frames  {} emulated slower than the game's frame period\n", self.slow));
        s.push_str(&format!("Late redraws {} over 25 ms after the last, {} over 50 ms\n", self.over_25, self.over_50));
        s.push_str(&match underruns {
            Some(n) => format!("Audio        {n} underruns (the audio ran dry)\n"),
            None => "Audio        no sound in this session\n".to_string(),
        });
        s.push_str(
            "\nA running record kept without --perf-log: Redraws is the time between redraws, Emulation the\n\
             host's time per game frame. Percentiles are read from quarter-millisecond buckets.\n",
        );
        s
    }
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{} h {:02} min {:02} s", s / 3600, s % 3600 / 60, s % 60)
    } else if s >= 60 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{s} s")
    }
}

/// Variable refresh: how a game follows the display, and when its next
/// frame is due. Pure, so the decisions are tested without a window.
///
/// Game frames per display refresh when the game follows the display
/// (`refresh_divisor`'s answer), or None to follow the clock. Variable
/// refresh always follows the clock: the display follows the player. So
/// does a network game (`net`): machines each following their own display
/// would run at different speeds (60 Hz against 57.52), and the faster
/// would wait on the slower for every frame.
pub fn follow(vrr: bool, net: bool, exact: bool, behind: bool, divisor: Option<f64>) -> Option<f64> {
    if vrr || net || exact || behind {
        None
    } else {
        divisor
    }
}

/// A network game's schedule against the other machines': two machines on the same exact
/// clock keep a fixed offset between their frame times. A machine that is early by less than
/// the delay's slack waits for the others' records for much the same time at every boundary
/// (a steady offset, not jitter), forever, since a short wait is caught up and its own
/// schedule stays as it was. `Slip` watches the waits of `Slip::WINDOW` boundaries and, when
/// 15% of them waited, says by how much to move the schedule later (once per window, again while waits persist): the median of
/// them (the waits spread: a machine that falls a little behind re-anchors its clock now
/// and then, which absorbs part of the offset), so the rest is jitter, and the next window
/// moves it again if need be. No frame is dropped or repeated and
/// the records are untouched, only when the machine runs a frame. A wait of a frame or more is
/// not an offset (the network is slower than D allows: the delay rule's business), and is left.
#[derive(Default)]
pub struct Slip {
    boundaries: u32,
    waits: Vec<Duration>,
    /// Boundaries seen in all, and the slips of the last `CAP_BOUNDARIES` of them.
    seen: u64,
    recent: std::collections::VecDeque<(u64, Duration)>,
    /// Everything slipped so far.
    pub total: Duration,
}

impl Slip {
    pub const WINDOW: u32 = 60;
    /// Waits shorter than this are timing noise (the held frame is tried every half
    /// millisecond), not a wait: not counted as held, nor as a wait here.
    pub const MIN_WAIT: Duration = Duration::from_millis(1);
    /// Waited at this many of the window's boundaries (of `WINDOW`) to be an offset: a machine
    /// that is early by a steady amount waits, runs the late frame, catches the next up with
    /// no wait, and so waits at a fraction of them, not at all.
    const MOST: usize = 9;
    /// The least median wait worth moving the schedule for: smaller ones are what jitter leaves.
    pub const LEAST: Duration = Duration::from_millis(2);

    /// The slips in any `CAP_BOUNDARIES` (about 10 s) add up to at most one frame: two machines
    /// whose waits are made by each other's slips cannot chase each other into a slow clock.
    pub const CAP_BOUNDARIES: u64 = 575;

    /// A window is filling with waits that look like a steady offset: a slip is due soon.
    pub fn pending(&self) -> bool {
        self.waits.len() >= Self::MOST
    }

    /// What the schedule was slipped by within the last `CAP_BOUNDARIES` boundaries (the correction in progress).
    pub fn recent_total(&self) -> Duration {
        self.recent.iter().map(|(_, d)| *d).sum()
    }

    /// The schedule was slipped within the last `CAP_BOUNDARIES` boundaries.
    pub fn recently(&self) -> bool {
        !self.recent.is_empty()
    }

    /// A boundary passed after waiting `wait` (zero: it did not); the shift to apply, if any.
    /// `peer_holds`: another machine reports holds, so a wait here is not a steady offset:
    /// the window is dropped and no slip is made.
    pub fn note(&mut self, wait: Duration, fps: f64, peer_holds: bool) -> Option<Duration> {
        self.boundaries += 1;
        self.seen += 1;
        while self.recent.front().is_some_and(|(at, _)| self.seen - at > Self::CAP_BOUNDARIES) {
            self.recent.pop_front();
        }
        if wait >= Self::MIN_WAIT {
            self.waits.push(wait);
        }
        if self.boundaries < Self::WINDOW {
            return None;
        }
        self.waits.sort();
        let median = (self.waits.len() >= Self::MOST && !peer_holds).then(|| self.waits[self.waits.len() / 2]);
        self.boundaries = 0;
        self.waits.clear();
        let frame = Duration::from_secs_f64(1.0 / fps);
        let median = median.filter(|m| *m >= Self::LEAST && *m < frame)?;
        let used: Duration = self.recent.iter().map(|(_, d)| *d).sum();
        let d = median.min(frame.saturating_sub(used));
        (d >= Self::LEAST).then(|| {
            self.recent.push_back((self.seen, d));
            self.total += d;
            d
        })
    }
}

/// Smooth motion's in-betweens: only on a display faster than the game
/// (`hz` over `fps` by a fifth), and never with variable refresh, which
/// presents the game's own frames and nothing between them.
pub fn in_betweens(vrr: bool, smooth: bool, hz: Option<f64>, fps: f64) -> bool {
    smooth && !vrr && hz.is_none_or(|hz| hz > fps * 1.2)
}

/// With variable refresh: when to wake for the next game frame, None if it
/// is due now. `frames` have run on the clock that started at `epoch` and
/// ticks `fps` a second; the frame after them is due `(frames + 1) / fps`
/// in. A redraw before then would present a repeat.
pub fn next_frame_at(now: Instant, epoch: Instant, frames: u64, fps: f64) -> Option<Instant> {
    let at = epoch + Duration::from_secs_f64((frames + 1) as f64 / fps);
    (now < at).then_some(at)
}

/// Presents in the last second, for the overlay's present rate.
#[derive(Default)]
pub struct PresentRate {
    at: std::collections::VecDeque<Instant>,
}

impl PresentRate {
    pub fn note(&mut self, now: Instant) {
        self.at.push_back(now);
        while self.at.front().is_some_and(|t| now.saturating_duration_since(*t) > Duration::from_secs(1)) {
            self.at.pop_front();
        }
    }

    /// Presents a second over the last second, once a few have been seen
    /// (None when the last present is over a second ago).
    pub fn rate(&self, now: Instant) -> Option<f64> {
        let last = self.at.back()?;
        if now.saturating_duration_since(*last) > Duration::from_secs(1) || self.at.len() < 4 {
            return None;
        }
        let span = last.saturating_duration_since(*self.at.front()?).as_secs_f64();
        (span > 0.0).then(|| (self.at.len() - 1) as f64 / span)
    }

    pub fn clear(&mut self) {
        self.at.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_refresh_never_follows_the_display_or_fills_in_between() {
        const FPS: f64 = 57.524;
        for hz in [60.0, 75.0, 120.0, 144.0, 240.0] {
            let divisor = [1.0, 0.5].into_iter().find(|k| (0.95..=1.1).contains(&(hz * k / FPS)));
            assert_eq!(follow(true, false, false, false, divisor), None, "{hz} Hz");
            assert!(!in_betweens(true, true, Some(hz), FPS), "{hz} Hz");
        }
        // Off, as before: 60 and 120 Hz follow the display, 144 Hz gets in-betweens.
        assert_eq!(follow(false, false, false, false, Some(1.0)), Some(1.0));
        // A network game paces on the arcade clock whatever the display.
        for k in [1.0, 0.5] {
            assert_eq!(follow(false, true, false, false, Some(k)), None);
        }
        assert!(in_betweens(false, true, Some(144.0), FPS) && !in_betweens(false, true, Some(60.0), FPS));
    }

    #[test]
    fn a_steady_wait_is_slipped_once_and_jitter_is_not() {
        const FPS: f64 = 57.524;
        let ms = Duration::from_millis;
        let mut slip = Slip::default();
        // 8.7 ms at every boundary, a few ms more now and then: the median, after a window.
        let mut shifts = Vec::new();
        for i in 0..Slip::WINDOW * 2 {
            let w = if i % 7 == 0 { ms(12) } else { Duration::from_micros(8_700) };
            shifts.extend(slip.note(w, FPS, false));
        }
        // (The second is cut to what is left of the frame's worth in the cap's span.)
        assert_eq!(shifts[0], Duration::from_micros(8_700));
        assert_eq!(shifts.len(), 2);
        assert!(shifts[0] + shifts[1] <= Duration::from_secs_f64(1.0 / FPS));
        assert_eq!(slip.total, shifts[0] + shifts[1]);
        // The same wait at a third of the boundaries (the others caught up): still an offset.
        let mut slip = Slip::default();
        let n = (0..Slip::WINDOW)
            .filter_map(|i| slip.note(if i % 3 == 0 { ms(5) } else { Duration::ZERO }, FPS, false))
            .count();
        assert_eq!(n, 1);
        // Motoraid on loopback held a sixth to a fifth of its boundaries for minutes: waits at 10 of 60
        // are an offset too, and are slipped (15%; a quarter was the old threshold).
        let mut slip = Slip::default();
        let n = (0..Slip::WINDOW)
            .filter_map(|i| slip.note(if i % 6 == 0 { ms(5) } else { Duration::ZERO }, FPS, false))
            .count();
        assert_eq!(n, 1, "a sixth of the boundaries waiting 5 ms is a steady offset");
        // Jitter (a wait at one boundary in five of a millisecond or two, or rarer) is left alone.
        let mut slip = Slip::default();
        for i in 0..Slip::WINDOW * 3 {
            let w = if i % 5 == 0 { Duration::from_micros(1_500) } else { Duration::from_micros(300) };
            assert_eq!(slip.note(w, FPS, false), None);
        }
        let mut slip = Slip::default();
        for i in 0..Slip::WINDOW * 3 {
            assert_eq!(slip.note(if i % 10 == 0 { ms(9) } else { Duration::ZERO }, FPS, false), None);
        }
        // A wait of a frame or more is the network's, not an offset.
        let mut slip = Slip::default();
        for _ in 0..Slip::WINDOW * 2 {
            assert_eq!(slip.note(ms(20), FPS, false), None);
        }
    }

    #[test]
    fn slips_are_capped_at_a_frame_per_span_and_stop_while_the_peer_holds() {
        const FPS: f64 = 57.524;
        let frame = Duration::from_secs_f64(1.0 / FPS);
        // A wait that never goes away (the machines chase each other): one frame in the span, no more.
        let mut slip = Slip::default();
        let mut in_span = Vec::new();
        for i in 0..Slip::CAP_BOUNDARIES * 3 {
            if let Some(d) = slip.note(Duration::from_millis(9), FPS, false) {
                in_span.push((i, d));
            }
        }
        for (i, _) in &in_span {
            let sum: Duration =
                in_span.iter().filter(|(j, _)| *j <= *i && i - j < Slip::CAP_BOUNDARIES).map(|(_, d)| *d).sum();
            assert!(sum <= frame, "{sum:?} within a span");
        }
        assert!(slip.total >= frame && slip.total < frame * 4);
        // While a peer reports holds: nothing.
        let mut slip = Slip::default();
        for _ in 0..Slip::WINDOW * 3 {
            assert_eq!(slip.note(Duration::from_millis(9), FPS, true), None);
        }
        assert_eq!(slip.total, Duration::ZERO);
    }

    #[test]
    fn variable_refresh_wakes_for_each_frame_and_never_repeats() {
        const FPS: f64 = 57.524;
        let t0 = Instant::now();
        // Redraws offered at any rate: each either runs the next frame or is told
        // to wait until it is due, so presents are frames and the rate is the game's.
        for step_us in [16_667u64, 8_333, 6_944, 100] {
            let (mut frames, mut presents) = (0u64, 0u64);
            let mut now = t0;
            while now < t0 + Duration::from_secs(10) {
                match next_frame_at(now, t0, frames, FPS) {
                    Some(at) => {
                        assert!(at > now);
                        now += Duration::from_micros(step_us);
                    }
                    None => {
                        frames += 1;
                        presents += 1;
                        now += Duration::from_micros(step_us);
                    }
                }
            }
            assert_eq!(presents, frames, "{step_us} us: one present a frame");
            assert!((frames as f64 / 10.0 - FPS).abs() < 0.2, "{step_us} us: {frames} frames in 10 s");
        }
    }

    #[test]
    fn the_present_rate_is_presents_in_the_last_second() {
        let t0 = Instant::now();
        let mut r = PresentRate::default();
        assert_eq!(r.rate(t0), None);
        let step = Duration::from_secs_f64(1.0 / 57.5);
        let mut now = t0;
        for _ in 0..120 {
            now += step;
            r.note(now);
        }
        assert!((r.rate(now).unwrap() - 57.5).abs() < 0.5);
        // Nothing for a while: the rate is gone, not stuck at its last value.
        assert_eq!(r.rate(now + Duration::from_secs(3)), None);
    }

    #[test]
    fn percentiles_come_off_the_buckets() {
        let mut h = Hist::default();
        assert_eq!(h.percentile(0.5), None);
        for _ in 0..98 {
            h.add(16.6);
        }
        h.add(40.0);
        h.add(300.0);
        let m = h.percentile(0.5).unwrap();
        assert!((m - 16.6).abs() < 0.25, "{m}");
        assert!((h.percentile(0.99).unwrap() - 40.1).abs() < 0.3);
        // The longest is the exact worst, not a bucket.
        assert_eq!(h.percentile(1.0), Some(300.0));
        assert_eq!(h.count, 100);
    }

    #[test]
    fn a_session_is_summarised_and_a_pause_is_not_a_stall() {
        let t0 = Instant::now();
        let mut p = Pacing::new(t0);
        let ms = Duration::from_millis;
        p.redraw(t0 + ms(10), 1, ms(5), 17.4);
        p.redraw(t0 + ms(27), 1, ms(5), 17.4);
        p.redraw(t0 + ms(44), 2, ms(40), 17.4);
        // A pause of ten seconds, then the first redraw after it.
        p.pause(t0 + ms(50));
        p.redraw(t0 + ms(10_050), 1, ms(5), 17.4);
        p.redraw(t0 + ms(10_067), 1, ms(5), 17.4);
        assert_eq!(p.interval.count, 3, "no interval across the pause, nor for the first redraw");
        assert_eq!(p.over_50, 0);
        let t = p.text(t0 + ms(10_100), Some(2));
        assert!(t.contains("Frames       6 emulated"), "{t}");
        assert!(t.contains("Slow frames  2 "), "{t}");
        assert!(t.contains("10 s of it paused"), "{t}");
        assert!(t.contains("Audio        2 underruns"), "{t}");
        assert!(t.contains("median 17.1"), "{t}");
        assert!(p.text(t0, None).contains("no sound"));
    }

    #[test]
    fn a_redraw_that_runs_no_frame_is_not_a_stall() {
        // A 60 Hz display under a 57.5 Hz game: now and then a redraw runs nothing.
        let t0 = Instant::now();
        let mut p = Pacing::new(t0);
        let ms = Duration::from_micros;
        for i in 0..48u64 {
            p.redraw(t0 + ms(i * 16_667), if i % 24 == 23 { 0 } else { 1 }, ms(4_000), 17.4);
        }
        assert_eq!((p.interval.count, p.over_25, p.frames), (47, 0, 46));
    }
}
