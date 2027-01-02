//! The Model 3 player's performance overlay: the Model 2 player's own
//! (`crate::overlay`, docs/play.md, "Performance overlay"), its state
//! (`overlay::State`) and its setting, sampling and showing the same code,
//! fed from this player's threads (what differs is only where the numbers
//! come from: the board model runs on a thread of its own here). A sample is a redraw after which the board model had
//! run frames: the frames run since the last and the board model's time
//! on them (its thread's counters, read, never changed), the redraw
//! before's host time drawing, and the GPU's time for its latest frame
//! measured (`crate::gputime`, while the overlay is up). Full adds the
//! lister's time a picture. `--perf-log` (`crate::perf`, the Model 2
//! player's too) reads the same counters.

use super::{Session, FPS};
use crate::overlay::{self, Mode};
use crate::perf::{Counts, PerfLog};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The overlay's state (both players' `overlay::State`), and what this
/// player reads its samples from.
#[derive(Default)]
pub(super) struct Perf {
    pub overlay: overlay::State,
    /// The board model's counters at the last redraw.
    marks: Marks,
    /// `Shared::quiet` at the last reading.
    quiet: u64,
    /// The game frames a refresh the last redraw paced by (None: the clock).
    pub per_refresh: Option<f64>,
    lister: Lister,
    /// What `--perf-log` prints, and a report's late redraws (none in a
    /// launcher's preview).
    pub log: Option<PerfLog>,
    status: Status,
}

/// The `status` line's counts at the last one.
#[derive(Default)]
struct Status {
    at: Option<Instant>,
    frames: u64,
    shown: crate::pacing::Shown,
    listed: (u64, u64),
}

/// The board model's frames run and its time on them (microseconds), as
/// last read.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Marks {
    frames: u64,
    busy: u64,
}

impl Marks {
    /// The frames run and the board model's time since the last reading.
    fn since(&mut self, frames: u64, busy: u64) -> (u32, Duration) {
        let ran = frames.saturating_sub(self.frames);
        let took = busy.saturating_sub(self.busy);
        *self = Marks { frames, busy };
        (ran.min(u64::from(u32::MAX)) as u32, Duration::from_micros(took))
    }
}

/// The lister's time a picture over about the last second.
#[derive(Default, Clone, Copy, Debug)]
struct Lister {
    /// When the window began, the pictures listed and the time (µs) then.
    from: Option<(Instant, u64, u64)>,
    /// The mean of the last whole window, ms (None: nothing listed).
    ms: Option<f64>,
}

impl Lister {
    fn note(&mut self, now: Instant, listed: u64, listing: u64) {
        match self.from {
            Some((at, n, t)) if now.saturating_duration_since(at) >= Duration::from_secs(1) => {
                let n = listed.saturating_sub(n);
                self.ms = (n > 0).then(|| listing.saturating_sub(t) as f64 / 1000.0 / n as f64);
                self.from = Some((now, listed, listing));
            }
            Some(_) => {}
            None => self.from = Some((now, listed, listing)),
        }
    }
}

impl Perf {
    /// Showing `set` (the overlay's setting as the run starts).
    pub fn new(set: overlay::Setting) -> Perf {
        Perf { overlay: overlay::State::new(set), ..Default::default() }
    }

    pub fn logging(self, log: Option<PerfLog>) -> Perf {
        Perf { log, ..self }
    }

    /// Redraws that aren't the game's: the next one starts timing again.
    pub fn pause(&mut self) {
        if let Some(l) = &mut self.log {
            l.pause();
        }
        self.status.at = None;
    }
}

impl Session {
    /// Whether the GPU's frame time is wanted now: the overlay is on (the
    /// timestamp feature can be on without it).
    pub(super) fn want_gpu_time(&self) -> bool {
        self.perf.overlay.on() || self.perf.log.as_ref().is_some_and(PerfLog::logs)
    }

    /// A redraw was presented, for the log: `steady`, one is due every
    /// refresh; else one for each of the board's frames, which the window waits for.
    pub(super) fn presented(&mut self, refresh: Option<f64>, steady: bool) {
        if self.menu.open {
            return self.perf.pause();
        }
        let s = &self.shared;
        let frames = s.frames.load(Ordering::Relaxed);
        let Some(log) = &mut self.perf.log else { return };
        let mut doing = vec![if frames < 400 { "just started" } else { "playing" }];
        if s.run_ahead.load(Ordering::Relaxed) > 0 && !s.run_ahead_dropped.load(Ordering::Relaxed) {
            doing.push("run-ahead on");
        }
        if !self.views.is_empty() {
            doing.push("link play");
        }
        let frame = Duration::from_secs_f64(1.0 / FPS);
        let refresh = refresh.map_or(frame, |hz| Duration::from_secs_f64(1.0 / hz));
        log.submitted(Counts::frames(frames), refresh, frame, !steady, true, &doing.join(", "));
        if !steady {
            crate::perf::spans::mark(crate::perf::spans::Kind::FrameWait);
        }
        if log.logs() {
            self.log_status();
        }
    }

    /// `--perf-log`'s `status` line, every five seconds of play.
    fn log_status(&mut self) {
        let (now, s, was) = (Instant::now(), &self.shared, &mut self.perf.status);
        let read = Status {
            at: Some(now),
            frames: s.frames.load(Ordering::Relaxed),
            shown: self.presents.total,
            listed: (s.listed.load(Ordering::Relaxed), s.listing.load(Ordering::Relaxed)),
        };
        let Some(at) = was.at else {
            *was = read;
            return;
        };
        let secs = now.saturating_duration_since(at).as_secs_f64();
        if secs < 5.0 {
            return;
        }
        let (frames, shown) = (read.frames.saturating_sub(was.frames), read.shown - was.shown);
        let listed = read.listed.0.saturating_sub(was.listed.0);
        let listing = read.listed.1.saturating_sub(was.listed.1) as f64 / 1000.0 / listed.max(1) as f64;
        let sound = self.sound.as_ref().map_or(String::new(), |h| {
            let a = h.overlay_facts();
            format!("; audio {:.0} ms queued, {} underruns in all", a.queued * 1000.0, a.underruns)
        });
        *was = read;
        crate::perf::emit(&format!(
            "{}status        {:.0}% speed; {:.0} presents a second, {} repeated, {} dropped; {listed} pictures listed, \
             {listing:.1} ms each{sound}",
            crate::perf::stamp(),
            frames as f64 / secs / FPS * 100.0,
            shown.presents as f64 / secs,
            shown.repeats,
            shown.drops,
        ));
    }

    /// F7: the performance overlay Off, Compact, Full, Off; kept (it is
    /// the Display page's setting too, and the player-wide one the Model 2
    /// player keeps).
    pub(super) fn cycle_overlay(&mut self) {
        let note = self.perf.overlay.cycle(&mut self.settings, !self.views.is_empty());
        self.menu.notify(note);
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
    }

    /// The overlay's setting as the menu or F7 left it (`overlay::State::change`).
    pub(super) fn set_overlay(&mut self, o: overlay::Setting) {
        self.perf.overlay.change(o, &mut self.settings);
    }

    /// A redraw's sample (only while the overlay is on; with the menu open
    /// the collector pauses, so the pause is in neither the speed nor the
    /// frames dropped).
    pub(super) fn overlay_sample(&mut self) {
        let s = &self.shared;
        // (The first sample is the frames before this session's, a state's.)
        let first = self.perf.marks == Marks::default();
        let (ran, emulate) = self.perf.marks.since(s.frames.load(Ordering::Relaxed), s.busy.load(Ordering::Relaxed));
        // Frames the game drew nothing in are not pictures that came late.
        let quiet = s.quiet.load(Ordering::Relaxed);
        let undrawn = quiet.saturating_sub(std::mem::replace(&mut self.perf.quiet, quiet));
        if !first {
            self.perf.overlay.data.quiet += undrawn.min(1 << 16) as u32;
        }
        let now = Instant::now();
        self.perf.lister.note(now, s.listed.load(Ordering::Relaxed), s.listing.load(Ordering::Relaxed));
        let pacing = self.overlay_pacing();
        let sound = self.sound.as_ref();
        if self.net {
            let mut n = s.net.lock().unwrap();
            n.audio = sound.map(|h| h.overlay_facts());
            n.logging = self.perf.log.as_ref().is_some_and(PerfLog::logs);
        }
        if let Some(l) = self.perf.log.as_mut().filter(|_| !self.menu.open && !first) {
            let board = Counts::frames(s.frames.load(Ordering::Relaxed));
            l.redraw(board, ran, emulate, sound.map(|h| h.overlay_facts().queued));
        }
        self.perf.overlay.redraw_begins();
        self.perf.overlay.sample(!self.menu.open, ran, emulate, pacing, || sound.map(|h| h.overlay_facts()));
    }

    /// How the board model is paced (`overlay::pacing`): the display-locked
    /// rate when it follows the display, else the board's clock.
    fn overlay_pacing(&self) -> overlay::Pacing {
        overlay::pacing(self.perf.per_refresh, self.gpu.as_ref().and_then(|g| g.refresh), FPS)
    }

    /// What the overlay shows besides its samples: None when it is not up
    /// (off, the menu open, or link play on one screen, which draws a
    /// picture a machine).
    pub(super) fn overlay_facts(&self) -> Option<overlay::Facts> {
        if !self.views.is_empty() || !self.perf.overlay.shown(self.menu.open) {
            return None;
        }
        let g = self.gpu.as_ref()?;
        let behind = self.shared.behind.load(Ordering::Relaxed);
        // Run-ahead as the board model runs it (none once it was switched off).
        let run_ahead = match self.shared.run_ahead_dropped.load(Ordering::Relaxed) {
            true => 0,
            false => self.shared.run_ahead.load(Ordering::Relaxed).min(crate::settings::MAX_RUN_AHEAD),
        };
        let mode = overlay::mode_text(run_ahead, self.perf.per_refresh.is_some(), self.args.fast, behind);
        let present = overlay::present_text(g.config.present_mode, g.refresh);
        let mut f = self.perf.overlay.facts(FPS, self.overlay_pacing(), mode, present, self.vrr, g.gpu_timer.is_some());
        // The lister's time a picture: this board's renderer lists a scene
        // on a thread of its own.
        f.extra = vec![
            ("Lister".into(), self.perf.lister.ms.map_or("--".into(), |ms| format!("{ms:.1} ms a picture"))),
            ("Not drawn by game".into(), self.perf.overlay.data.quiet_all.to_string()),
        ];
        f.net = self.net_panel();
        Some(f)
    }

    /// A network session's panel, for the overlay's Network section and the
    /// badge (`crate::netverdict`; the session is the board model's thread's).
    pub(super) fn net_panel(&self) -> Option<std::sync::Arc<crate::netverdict::Panel>> {
        self.shared.net.lock().unwrap().panel.clone()
    }

    /// `--shot` writes the window as it shows, the overlay over the
    /// picture: `--overlay` asked for it on the command line (a saved
    /// overlay leaves `--shot` the picture alone, as the Model 2
    /// player's).
    pub(super) fn shot_overlay(&self) -> bool {
        self.args.overlay.is_some_and(|m| m != Mode::Off) && self.perf.overlay.on()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each reading is the frames run and the board model's time since
    /// the one before.
    #[test]
    fn a_sample_is_what_the_board_model_ran_since_the_last() {
        let mut m = Marks::default();
        assert_eq!(m.since(3, 12_000), (3, Duration::from_millis(12)));
        assert_eq!(m.since(3, 12_000), (0, Duration::ZERO));
        assert_eq!(m.since(5, 20_500), (2, Duration::from_micros(8_500)));
        // A counter that went back (never, but): nothing.
        assert_eq!(m.since(1, 0), (0, Duration::ZERO));
    }

    #[test]
    fn the_lister_s_time_is_a_mean_over_about_a_second() {
        let t0 = Instant::now();
        let mut l = Lister::default();
        l.note(t0, 10, 5_000);
        assert_eq!(l.ms, None);
        l.note(t0 + Duration::from_millis(500), 40, 50_000);
        assert_eq!(l.ms, None);
        l.note(t0 + Duration::from_millis(1000), 70, 125_000);
        assert_eq!(l.ms, Some(2.0));
        // A second with nothing listed: no reading.
        l.note(t0 + Duration::from_millis(2000), 70, 125_000);
        assert_eq!(l.ms, None);
    }
}
