//! When a networked machine runs its frames: one rule, driven by a timer, not by redraws
//! (docs/hw/link-board.md section 12.9).
//!
//! On each wake the pacer runs the frames that are due on the machine's clock (frame `n + 1`
//! is due `1/fps` after frame `n`, counted from the clock's anchor), passing each frame's
//! boundary as it goes. A frame whose boundary is held (the others' records are not in) is run
//! once and its boundary tried again on every wake until it passes; the hold's time is lost
//! (the clock starts again from the boundary that passed). Every wake pumps the session, so
//! records, acknowledgements and pings go out and come in on time whether or not frames run.
//! The pacer says when it wants the next wake: soon when held ([`POLL`]), else at the next
//! frame's due time or [`PUMP`] from now, whichever is sooner. The player wakes it from its
//! event loop (`about_to_wait`), the simulator ([`crate::sim`]) from its own; a redraw only
//! shows the newest frame.
//!
//! A pause runs nothing and keeps the session alive; it is not a hold, and when the game runs
//! again its clock starts from then. (No player action pauses a network game: photo mode is
//! refused there and the launcher leaves the game. The pause is the simulator's, and the
//! player's test hook `REMODEL_TEST_NET_PAUSE`.)

use crate::session::End;
use std::time::{Duration, Instant};

/// A held boundary is tried again this soon.
pub const POLL: Duration = Duration::from_micros(500);
/// The session is pumped at least this often (when nothing is due sooner).
pub const PUMP: Duration = Duration::from_millis(2);
/// A machine this many frames behind its clock after a wake is slow, not late: its clock
/// starts again from now (the lateness is dropped, not made up in a sprint).
pub const LAG_MAX: f64 = 8.0;

/// What a boundary did.
#[derive(Clone, Debug, PartialEq)]
pub enum Pass {
    /// Passed: the next frame may run.
    Done,
    /// The others' records are not all in: try again.
    Held,
    /// The session is over.
    End(End),
}

/// The machine as the pacer drives it.
pub trait Runner {
    type Error;
    /// The time now (the session's clock).
    fn now(&self) -> Instant;
    /// Frames run whose boundaries have passed (the machine's frame count).
    fn frames(&self) -> u64;
    /// Run the machine's next frame (its emulation, not its boundary).
    fn run_frame(&mut self) -> Result<(), Self::Error>;
    /// Pass the boundary after the frame just run.
    fn boundary(&mut self) -> Pass;
    /// Pump the session (nothing to pass).
    fn pump(&mut self);
    /// Paused: keep the session alive.
    fn keepalive(&mut self);
    /// A shift of the schedule (later) asked for after a boundary passed.
    fn take_slip(&mut self) -> Option<Duration> {
        None
    }
    /// The frame about to run starts `behind` after it was due on the clock (each frame of a
    /// wake that catches up is told; not in `fast`).
    fn late(&mut self, _behind: Duration) {}
}

/// What a wake did, and when the pacer wants the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Wake {
    pub at: Instant,
    /// Frames run and passed in this wake.
    pub ran: u32,
    /// The session ended.
    pub end: Option<End>,
}

/// A networked machine's frame pacing (see the module's notes).
#[derive(Debug)]
pub struct NetPacer {
    fps: f64,
    /// `--fast`: a frame is always due.
    pub fast: bool,
    /// No frame runs past this count (a scripted run's last frame).
    pub stop_at: Option<u64>,
    /// The clock: frame count `n` (fractional) was due at time `t`.
    anchor: Option<(Instant, f64)>,
    held: bool,
    paused: bool,
    /// Since [`NetPacer::take_ran`]: frames passed, and the time spent running them.
    ran: u32,
    emu: Duration,
    /// Wakes in all (for the tests and the log).
    pub wakes: u64,
}

impl Default for NetPacer {
    fn default() -> NetPacer {
        NetPacer::new(model2::pacing::FPS)
    }
}

impl NetPacer {
    pub fn new(fps: f64) -> NetPacer {
        NetPacer {
            fps,
            fast: false,
            stop_at: None,
            anchor: None,
            held: false,
            paused: false,
            ran: 0,
            emu: Duration::ZERO,
            wakes: 0,
        }
    }

    /// The frames a second the clock makes.
    pub fn fps(&self) -> f64 {
        self.fps
    }

    /// Change the frames a second from `now` on (what is due so far stays due).
    pub fn set_fps(&mut self, now: Instant, fps: f64) {
        if let Some((t, n)) = self.anchor {
            self.anchor = Some((now, n + now.saturating_duration_since(t).as_secs_f64() * self.fps));
        }
        self.fps = fps;
    }

    /// A frame has run and its boundary is not passed yet.
    pub fn held(&self) -> bool {
        self.held
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pause (nothing runs, the session is kept alive) or run again (the clock starts from then).
    pub fn set_paused(&mut self, paused: bool) {
        if paused {
            self.anchor = None;
        }
        self.paused = paused;
    }

    /// Move the schedule `d` later (a test's phase shift; the slip goes through [`Runner::take_slip`]).
    pub fn shift(&mut self, d: Duration) {
        if let Some((t, _)) = &mut self.anchor {
            *t += d;
        }
    }

    /// When frame `frames + 1` is (or was) due; None before the clock has started.
    pub fn due_at(&self, frames: u64) -> Option<Instant> {
        let (t, n) = self.anchor?;
        Some(t + Duration::from_secs_f64(((frames + 1) as f64 - n).max(0.0) / self.fps))
    }

    /// The time frame 0 was due on the clock as it is now (None before it has started): the
    /// player's `epoch`.
    pub fn epoch(&self) -> Option<Instant> {
        let (t, n) = self.anchor?;
        t.checked_sub(Duration::from_secs_f64(n.max(0.0) / self.fps))
    }

    /// A scripted run is over: its last frame (`stop_at`) has run and that frame's boundary is
    /// not held (`frames` as [`Runner::frames`] counts them). Never, with no `stop_at`.
    pub fn finished(&self, frames: u64) -> bool {
        self.stop_at.is_some_and(|n| frames >= n) && !self.held
    }

    /// Frames passed since the last call, and the time spent running them.
    pub fn take_ran(&mut self) -> (u32, Duration) {
        (std::mem::take(&mut self.ran), std::mem::take(&mut self.emu))
    }

    /// Frames due by `now` (fractional; the count, not the index).
    fn due(&self, now: Instant) -> Option<f64> {
        let (t, n) = self.anchor?;
        Some(n + now.saturating_duration_since(t).as_secs_f64() * self.fps)
    }

    /// The most a wake spends running frames before it gives the event loop a turn (redraws,
    /// input), when more are due: a frame period.
    fn budget(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.fps.max(1.0))
    }

    /// A boundary passed at `now` (`after_hold`: it had been held).
    fn passed<R: Runner>(&mut self, r: &mut R, now: Instant, after_hold: bool) {
        self.ran += 1;
        if after_hold {
            // The hold's time is lost: the next frame is due a period after the pass.
            self.anchor = Some((now, r.frames() as f64));
        }
        if let Some(d) = r.take_slip() {
            self.shift(d);
        }
    }

    /// A machine `LAG_MAX` frames or more behind its clock is slow, not late: the clock starts
    /// again from `now` (true if it did).
    fn let_go(&mut self, now: Instant, frames: u64) -> bool {
        let far = !self.fast && self.due(now).is_some_and(|d| d - frames as f64 >= LAG_MAX);
        if far {
            self.anchor = Some((now, frames as f64));
        }
        far
    }

    /// Run what is due (see the module's notes); when to wake next.
    pub fn wake<R: Runner>(&mut self, r: &mut R) -> Result<Wake, R::Error> {
        self.wakes += 1;
        let start = r.now();
        if self.paused {
            r.keepalive();
            return Ok(Wake { at: start + PUMP, ran: 0, end: None });
        }
        let mut ran = 0;
        let mut pumped = false;
        loop {
            let now = r.now();
            if self.held {
                pumped = true;
                match r.boundary() {
                    Pass::Done => {
                        self.held = false;
                        self.passed(r, now, true);
                        ran += 1;
                        continue;
                    }
                    Pass::Held => return Ok(Wake { at: r.now() + POLL, ran, end: None }),
                    Pass::End(e) => return Ok(Wake { at: r.now() + PUMP, ran, end: Some(e) }),
                }
            }
            let frames = r.frames() as f64;
            let due = match self.due(now) {
                Some(d) => d,
                None => {
                    // The clock starts (the session's first wake, or after a pause): the next
                    // frame is due a period from now.
                    self.anchor = Some((now, frames));
                    frames
                }
            };
            // (A microsecond's slack: the due time is worked out in floating point.)
            if !self.fast && frames + 1.0 > due + self.fps * 1e-6 || self.stop_at.is_some_and(|n| r.frames() >= n) {
                break;
            }
            if ran > 0 && now.saturating_duration_since(start) >= self.budget() {
                // More is due: the event loop's turn first, then straight back (unless the
                // machine is so far behind that its clock starts again).
                if self.let_go(now, r.frames()) {
                    let at = self.due_at(r.frames()).unwrap_or(now).max(now);
                    return Ok(Wake { at: at.min(now + PUMP), ran, end: None });
                }
                return Ok(Wake { at: now, ran, end: None });
            }
            let t0 = r.now();
            if !self.fast {
                if let Some(d) = self.due_at(r.frames()) {
                    r.late(t0.saturating_duration_since(d));
                }
            }
            r.run_frame()?;
            self.emu += r.now().saturating_duration_since(t0);
            pumped = true;
            match r.boundary() {
                Pass::Done => {
                    let now = r.now();
                    self.passed(r, now, false);
                    ran += 1;
                }
                Pass::Held => {
                    self.held = true;
                    return Ok(Wake { at: r.now() + POLL, ran, end: None });
                }
                Pass::End(e) => return Ok(Wake { at: r.now() + PUMP, ran, end: Some(e) }),
            }
        }
        if !pumped {
            r.pump();
        }
        let now = r.now();
        let frames = r.frames();
        self.let_go(now, frames);
        let stopped = self.stop_at.is_some_and(|n| frames >= n);
        let next = if stopped { now + PUMP } else { self.due_at(frames).unwrap_or(now).max(now) };
        Ok(Wake { at: next.min(now + PUMP), ran, end: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    const FRAME: f64 = 1.0 / model2::pacing::FPS;

    /// A made-up machine on a made-up clock: a frame costs `cost` s of the clock, a boundary
    /// is held `holds(frame)` times before it passes.
    struct Fake {
        base: Instant,
        t: Rc<Cell<f64>>,
        cost: f64,
        frames: u64,
        /// Frames run (the emulation), by count.
        runs: u64,
        /// Run twice before its boundary passed (must never happen).
        reran: u64,
        ran_unpassed: bool,
        holds: Box<dyn Fn(u64) -> u32>,
        held_left: Option<u32>,
        /// Times the session was pumped (a boundary, a pump or a keepalive), s.
        pumps: Vec<f64>,
        /// When each frame was run, s.
        run_at: Vec<f64>,
        keepalives: u64,
        slip: Option<(u64, Duration)>,
        /// What [`Runner::late`] said, s, a frame each.
        late: Vec<f64>,
        /// `frames()` counts the frames run, held boundary or not (as `link-net`'s machine does).
        counts_runs: bool,
    }

    impl Fake {
        fn new(cost: f64) -> Fake {
            Fake {
                base: Instant::now(),
                t: Rc::new(Cell::new(0.0)),
                cost,
                frames: 0,
                runs: 0,
                reran: 0,
                ran_unpassed: false,
                holds: Box::new(|_| 0),
                held_left: None,
                pumps: Vec::new(),
                run_at: Vec::new(),
                keepalives: 0,
                slip: None,
                late: Vec::new(),
                counts_runs: false,
            }
        }
        fn t(&self) -> f64 {
            self.t.get()
        }
        fn advance(&self, s: f64) {
            self.t.set(self.t.get() + s);
        }
        fn at(&self, i: Instant) -> f64 {
            (i - self.base).as_secs_f64()
        }
    }

    impl Runner for Fake {
        type Error = ();
        fn now(&self) -> Instant {
            self.base + Duration::from_secs_f64(self.t.get())
        }
        fn frames(&self) -> u64 {
            if self.counts_runs {
                self.runs
            } else {
                self.frames
            }
        }
        fn run_frame(&mut self) -> Result<(), ()> {
            if self.ran_unpassed {
                self.reran += 1;
            }
            self.ran_unpassed = true;
            self.runs += 1;
            self.run_at.push(self.t());
            self.advance(self.cost);
            Ok(())
        }
        fn boundary(&mut self) -> Pass {
            self.pumps.push(self.t());
            let left = self.held_left.get_or_insert_with(|| (self.holds)(self.frames + 1));
            if *left > 0 {
                *left -= 1;
                return Pass::Held;
            }
            self.held_left = None;
            self.ran_unpassed = false;
            self.frames += 1;
            Pass::Done
        }
        fn pump(&mut self) {
            self.pumps.push(self.t());
        }
        fn keepalive(&mut self) {
            self.keepalives += 1;
            self.pumps.push(self.t());
        }
        fn take_slip(&mut self) -> Option<Duration> {
            self.slip.filter(|s| s.0 == self.frames).map(|s| s.1)
        }
        fn late(&mut self, behind: Duration) {
            self.late.push(behind.as_secs_f64());
        }
    }

    /// The player's event loop, made up: the pacer woken when it asks, and a redraw every
    /// `gap` s that blocks the thread `draw` s and wakes the pacer after it. Runs to `until` s.
    fn run(p: &mut NetPacer, f: &mut Fake, gap: f64, draw: f64, until: f64) {
        let mut wake = f.t();
        let mut redraw = f.t() + gap;
        // A bound on the wakes (a broken pacer that asks for the same instant again and again
        // fails here rather than loop and fill memory): far above the 2,000 a second of polls.
        let mut left = ((until - f.t()).max(0.0) * 100_000.0) as u64 + 100_000;
        while f.t() < until {
            left = left.checked_sub(1).expect("the pacer woke without end");
            let next = wake.min(redraw);
            if next > f.t() {
                f.t.set(next);
            }
            if redraw <= wake {
                f.advance(draw);
                redraw += gap;
                if redraw < f.t() {
                    redraw = f.t() + gap;
                }
            }
            let w = p.wake(f).unwrap();
            wake = f.at(w.at);
        }
    }

    #[test]
    fn frames_keep_the_clock_whatever_the_redraw_gap_and_the_frame_cost() {
        // The grid: redraws from every refresh to one a second (a hidden window), frames that
        // cost from 1 ms to most of a period, and a 2 ms draw. The machine makes its frames
        // (99% or more), and the session is pumped no more than the pump period plus a frame's
        // cost plus the draw apart, so acknowledgements and pings never wait for a redraw.
        for gap_ms in [1000.0 / 60.0, 33.3, 50.0, 100.0, 1000.0] {
            for cost_ms in [1.0, 5.0, 8.0, 15.0] {
                let (gap, cost, draw) = (gap_ms / 1000.0, cost_ms / 1000.0, 0.002);
                let mut p = NetPacer::default();
                let mut f = Fake::new(cost);
                run(&mut p, &mut f, gap, draw, 30.0);
                let speed = f.frames as f64 / (30.0 / FRAME);
                let worst = f.pumps.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
                let case = format!("redraws {gap_ms:.0} ms apart, frames cost {cost_ms} ms");
                assert!(speed >= 0.99, "{case}: speed {:.1}%", speed * 100.0);
                assert!(worst <= 0.002 + cost + draw + 1e-6, "{case}: pumps {:.1} ms apart", worst * 1000.0);
                assert_eq!(f.reran, 0, "{case}");
            }
        }
    }

    #[test]
    fn a_held_frame_runs_once_however_often_its_boundary_is_tried() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        f.holds = Box::new(|frame| if frame % 7 == 0 { 5 } else { 0 });
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 10.0);
        assert!(f.frames > 500);
        assert_eq!(f.reran, 0, "a held frame was run again");
        assert_eq!(f.runs, f.frames + u64::from(p.held()));
    }

    #[test]
    fn a_held_boundary_is_tried_every_poll_and_its_time_is_lost() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        f.holds = Box::new(|frame| if frame == 100 { 20 } else { 0 });
        run(&mut p, &mut f, 1.0, 0.0, 3.0);
        // Tried every half millisecond: 20 holds pass in about 10 ms.
        // (`run_at[k]`: when frame k + 1 began.)
        let gap = f.run_at[100] - f.run_at[99];
        let hold = 20.0 * POLL.as_secs_f64();
        // Frame 101 runs a period after the pass, not on the old schedule (which would run it at once).
        assert!(gap >= 0.001 + hold + FRAME - 1e-6, "frame 101 {:.2} ms after frame 100", gap * 1000.0);
        assert!(gap <= 0.001 + hold + FRAME + 0.001, "frame 101 {:.2} ms after frame 100", gap * 1000.0);
    }

    #[test]
    fn a_wake_gives_the_loop_a_turn_after_a_frame_period_of_work() {
        // The thread was blocked 120 ms (7 frames due): a wake runs a frame period's worth of
        // 5 ms frames, then returns at once for the redraw and input, and the next catches up.
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.005);
        run(&mut p, &mut f, 1.0, 0.0, 1.0);
        let before = f.frames;
        f.advance(0.120);
        let w = p.wake(&mut f).unwrap();
        // (A frame period's worth: not one frame and back to the loop, not the whole lateness.)
        let per = FRAME / 0.005;
        assert!(w.ran >= per.floor() as u32 && w.ran <= per.ceil() as u32 + 1, "{} frames in one wake", w.ran);
        assert_eq!(w.at, f.now(), "more is due: wake again at once");
        run(&mut p, &mut f, 1.0, 0.0, 1.5);
        let due = (1.5 / FRAME) as u64;
        assert!(f.frames + 1 >= due, "made up: {} of {due} (before the block {before})", f.frames);
    }

    #[test]
    fn every_frame_of_a_catch_up_is_told_how_late_it_starts() {
        // On time, nothing over 4 ms; after a 120 ms block every frame run to catch up is told
        // (not only the first of the wake: `link-net`'s "late frames N of M").
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        run(&mut p, &mut f, 1.0, 0.0, 1.0);
        assert_eq!(f.late.len() as u64, f.runs, "every frame run is told");
        assert!(f.late.iter().all(|&l| l < 0.004), "on time: {:?}", f.late.iter().fold(0.0, |a: f64, &b| a.max(b)));
        let told = f.late.len();
        f.advance(0.120);
        let w = p.wake(&mut f).unwrap();
        let over: Vec<f64> = f.late[told..].iter().copied().filter(|&l| l > 0.004).collect();
        assert!(w.ran >= 6, "{} frames caught up in one wake", w.ran);
        assert!(over.len() >= 5, "late frames told in the catch-up wake: {over:?}");
        assert!(over[0] > 0.100 && over.windows(2).all(|w| w[1] < w[0]), "{over:?}");
        // `fast`: nothing is due on a clock, nothing is late.
        let mut p = NetPacer { fast: true, stop_at: Some(50), ..NetPacer::default() };
        let mut f = Fake::new(0.001);
        run(&mut p, &mut f, 1.0, 0.0, 1.0);
        assert!(f.late.is_empty());
    }

    #[test]
    fn a_scripted_run_is_finished_only_when_its_last_boundary_has_passed() {
        // `link-net`'s loop: its machine counts a frame when it has run, so the last frame's
        // count is reached while that frame's boundary may still be held; the run goes on
        // until it passes.
        let mut p = NetPacer { stop_at: Some(100), ..NetPacer::default() };
        let mut f = Fake::new(0.001);
        f.counts_runs = true;
        f.holds = Box::new(|frame| if frame == 100 { 30 } else { 0 });
        let mut wakes = 0;
        while !p.finished(f.frames()) {
            wakes += 1;
            assert!(wakes < 1_000_000, "never finished");
            let w = p.wake(&mut f).unwrap();
            if w.at > f.now() {
                f.t.set(f.at(w.at));
            }
        }
        assert_eq!((f.runs, f.frames), (100, 100), "the last boundary passed");
        assert!(!p.held());
        assert!(!NetPacer::default().finished(1_000), "no stop_at: never finished");
    }

    #[test]
    fn a_machine_far_behind_its_clock_starts_it_again() {
        // Frames that cost 1.5 periods: the clock is let go each time it is LAG_MAX behind.
        let mut p = NetPacer::default();
        let mut f = Fake::new(1.5 * FRAME);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 10.0);
        let due = p.due(f.now()).unwrap();
        assert!(due - (f.frames as f64) < LAG_MAX + 1.0, "{} behind", due - f.frames as f64);
        let made = f.frames as f64 / (10.0 / FRAME);
        // It makes what it can (two thirds), less a period's wait each time the clock starts again.
        assert!(made > 0.62 && made < 1.0 / 1.5, "{made:.3}");
    }

    #[test]
    fn a_slip_moves_the_next_frames_later() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        f.slip = Some((100, Duration::from_millis(5)));
        run(&mut p, &mut f, 1.0, 0.0, 3.0);
        let gap = f.run_at[100] - f.run_at[99];
        assert!((gap - FRAME - 0.005).abs() < 0.0006, "frame 101 {:.2} ms after frame 100", gap * 1000.0);
    }

    #[test]
    fn a_pause_runs_nothing_keeps_the_session_alive_and_starts_the_clock_again() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 2.0);
        let before = f.frames;
        p.set_paused(true);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 12.0);
        assert_eq!(f.frames, before, "nothing runs paused");
        assert!(f.keepalives >= 4000, "kept alive every pump period: {}", f.keepalives);
        p.set_paused(false);
        let resumed = f.t();
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 14.0);
        // No sprint to make up the pause: from the resume, the clock's own pace.
        assert!(f.run_at[before as usize] - resumed >= FRAME - 1e-6, "the first frame waits a period");
        let made = (f.frames - before) as f64;
        assert!((made - 2.0 / FRAME).abs() <= 2.0, "{made} frames in the 2 s after the pause");
    }

    #[test]
    fn a_pause_while_held_tries_the_boundary_again_only_after_it() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        f.holds = Box::new(|frame| if frame == 50 { 1_000_000 } else { 0 });
        run(&mut p, &mut f, 1.0, 0.0, 2.0);
        assert!(p.held());
        let tries = f.pumps.len();
        p.set_paused(true);
        run(&mut p, &mut f, 1.0, 0.0, 3.0);
        assert_eq!(f.pumps.len() - tries, f.keepalives as usize, "paused: keepalives only, no boundary");
        assert_eq!(f.runs, 50);
    }

    #[test]
    fn a_scripted_run_stops_at_its_last_frame() {
        let mut p = NetPacer { stop_at: Some(100), ..NetPacer::default() };
        let mut f = Fake::new(0.001);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 5.0);
        assert_eq!((f.frames, f.runs), (100, 100));
    }

    #[test]
    fn the_clock_runs_at_the_rate_it_is_given() {
        let mut p = NetPacer::default();
        let mut f = Fake::new(0.001);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 10.0);
        let at10 = f.frames;
        p.set_fps(f.now(), model2::pacing::FPS * 0.9);
        run(&mut p, &mut f, 1.0 / 60.0, 0.0, 20.0);
        let rate = (f.frames - at10) as f64 / (10.0 / FRAME);
        assert!((rate - 0.9).abs() < 0.005, "{rate}");
    }
}
