//! The performance overlay: an optional readout over the game (Off,
//! Compact, Full; docs/play.md, "Performance overlay").
//!
//! [`Collector`] keeps the samples (one per redraw that showed new game
//! frames) in small ring buffers, only while the overlay is on; the
//! functions beside it are pure (rate, percentile, histogram, status) and
//! tested. [`paint`] draws the facts with egui's painter, in the theme's
//! colours: a couple of hundred rectangles and two lines at most.

use crate::look::pal;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How much the overlay shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Compact,
    Full,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Compact, Mode::Full];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Compact => "compact",
            Mode::Full => "full",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Compact => "Compact",
            Mode::Full => "Full",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(s.trim()))
    }

    /// The hotkey's order: Off, Compact, Full, Off.
    pub fn next(self) -> Mode {
        match self {
            Mode::Off => Mode::Compact,
            Mode::Compact => Mode::Full,
            Mode::Full => Mode::Off,
        }
    }
}

/// Which top corner it sits in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    #[default]
    Left,
    Right,
}

impl Corner {
    pub const ALL: [Corner; 2] = [Corner::Left, Corner::Right];

    pub fn name(self) -> &'static str {
        match self {
            Corner::Left => "left",
            Corner::Right => "right",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Corner::Left => "Top left",
            Corner::Right => "Top right",
        }
    }

    pub fn parse(s: &str) -> Option<Corner> {
        Corner::ALL.into_iter().find(|c| c.name().eq_ignore_ascii_case(s.trim()))
    }
}

/// The player-wide setting (`play-settings.txt`: `overlay`, `overlay_corner`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Setting {
    pub mode: Mode,
    pub corner: Corner,
}

/// Samples kept for the graph.
pub const GRAPH_FRAMES: usize = 240;
/// Seconds the histogram and the speed reading look back.
pub const HISTOGRAM_SECS: f64 = 10.0;
const SPEED_SECS: f64 = 2.0;
/// Seconds a stall or an underrun keeps the status red.
const TROUBLE_SECS: f64 = 5.0;
/// Bins of the histogram: 1 ms each, the last one taking everything over.
pub const BINS: usize = 50;
/// The speed (percent) the status goes yellow past, either way, and red
/// below.
pub const SPEED_TOLERANCE: f64 = 1.5;
const SPEED_RED: f64 = 90.0;
/// A frame interval over this many frame times is a stall (at least: see
/// [`Pacing::stall_ms`]): the status goes red for a while.
pub const STALL: f64 = 2.5;
/// Slack on the longest gap healthy pacing produces before a gap is late.
pub const LATE_MARGIN: f64 = 1.25;

/// How the game is being paced, which says what a healthy run looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pacing {
    /// Game frames a second on the game's clock: the exact rate, or the
    /// display-locked rate Smooth follows (the display's refresh over the
    /// frames it shows each).
    pub rate: f64,
    /// The display's refresh rate, Hz, if known.
    pub refresh: Option<f64>,
}

impl Pacing {
    /// One game frame on the game's clock, ms.
    pub fn frame_ms(&self) -> f64 {
        1000.0 / self.rate
    }

    /// The longest gap between pictures with new game frames that healthy
    /// pacing produces: a game frame plus one display refresh (a redraw that
    /// ran nothing in between waits for the next), times a margin; without
    /// the refresh rate, one and a half frames.
    pub fn late_ms(&self) -> f64 {
        let f = self.frame_ms();
        let longest = match self.refresh {
            Some(hz) if hz > 0.0 => f + 1000.0 / hz,
            _ => f * 1.5,
        };
        longest * LATE_MARGIN
    }

    /// A gap that turns the status red: well past late, and at least
    /// `STALL` frame times.
    pub fn stall_ms(&self) -> f64 {
        (self.frame_ms() * STALL).max(self.late_ms() * 1.5)
    }
}

/// A fixed-size buffer that keeps the newest values.
#[derive(Clone, Debug)]
pub struct Ring<T> {
    items: VecDeque<T>,
    cap: usize,
}

impl<T> Ring<T> {
    pub fn new(cap: usize) -> Self {
        Ring { items: VecDeque::with_capacity(cap), cap: cap.max(1) }
    }

    pub fn push(&mut self, v: T) {
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back(v);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Oldest first.
    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, T> {
        self.items.iter()
    }
}

/// One redraw that showed new game frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Seconds since the collector started.
    pub at: f64,
    /// Since the last such redraw, ms.
    pub interval: f32,
    /// New game frames it ran (more than one when catching up).
    pub ran: u32,
    /// Host time emulating, and (of the draw before it) drawing, ms.
    pub emulate: f32,
    pub draw: f32,
    /// The GPU's time for the latest frame measured, ms (None: not measured).
    pub gpu: Option<f32>,
}

/// The percentile `p` (0 to 1) of `values`, nearest rank; None when empty.
pub fn percentile(values: &[f32], p: f64) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let rank = ((v.len() as f64 * p.clamp(0.0, 1.0)).ceil() as usize).clamp(1, v.len());
    Some(v[rank - 1])
}

/// Counts of `values` (ms) in `BINS` bins of 1 ms from 0, the last
/// including everything over.
pub fn histogram(values: &[f32]) -> [u32; BINS] {
    let mut bins = [0u32; BINS];
    for v in values {
        bins[(v.max(0.0) as usize).min(BINS - 1)] += 1;
    }
    bins
}

/// Game frames a second over samples `(at seconds, frames run)`: the frames
/// after the first, over the time from the first to the last. None for
/// fewer than two samples.
pub fn rate(samples: &[(f64, u32)]) -> Option<f64> {
    let (first, last) = (samples.first()?, samples.last()?);
    let span = last.0 - first.0;
    if samples.len() < 2 || span <= 0.0 {
        return None;
    }
    let frames: u32 = samples[1..].iter().map(|s| s.1).sum();
    Some(frames as f64 / span)
}

/// The status dot's colour class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Good,
    /// The speed is off 100%.
    Off,
    /// Recent stalls or audio underruns, or well under speed.
    Bad,
    /// No speed reading yet.
    Unknown,
}

/// The status with no speed reading yet (just started, or just back from a
/// pause) neutral, unless there is trouble.
pub fn status_of(speed_percent: Option<f64>, trouble: bool) -> Status {
    let Some(speed_percent) = speed_percent else {
        return if trouble { Status::Bad } else { Status::Unknown };
    };
    if trouble || speed_percent < SPEED_RED {
        Status::Bad
    } else if (speed_percent - 100.0).abs() > SPEED_TOLERANCE {
        Status::Off
    } else {
        Status::Good
    }
}

impl Status {
    fn colour(self) -> Color32 {
        match self {
            Status::Good => pal().green,
            Status::Off => pal().yellow,
            Status::Bad => pal().red,
            Status::Unknown => pal().text_dim,
        }
    }
}

/// What the overlay keeps while it is on.
pub struct Collector {
    start: Instant,
    last: Option<Instant>,
    frames: Ring<Sample>,
    /// The last `HISTOGRAM_SECS` of samples (capped).
    recent: VecDeque<Sample>,
    /// Pictures that came later than healthy pacing makes them
    /// ([`Pacing::late_ms`]).
    pub late: u32,
    /// Game frames that fell due on the game's clock and never ran.
    pub dropped: u32,
    /// Game frames since the last sample for which the game drew no picture
    /// of its own accord (the caller's to say, before a sample): a gap
    /// that long is the game's, not late. And how many there were in all.
    pub quiet: u32,
    pub quiet_all: u64,
    /// Frames due less frames run since the clock started (or last
    /// paused), less those counted dropped: the carried fraction.
    owed: f64,
    /// The speed reading only looks at samples from here (seconds).
    speed_from: f64,
    trouble_until: Option<f64>,
    underruns_seen: Option<u64>,
}

impl Default for Collector {
    fn default() -> Self {
        Collector {
            start: Instant::now(),
            last: None,
            frames: Ring::new(GRAPH_FRAMES),
            recent: VecDeque::new(),
            late: 0,
            dropped: 0,
            quiet: 0,
            quiet_all: 0,
            owed: 0.0,
            speed_from: 0.0,
            trouble_until: None,
            underruns_seen: None,
        }
    }
}

impl Collector {
    /// Forget it all (the overlay was off, or a new game started).
    pub fn reset(&mut self) {
        *self = Collector::default();
    }

    /// The game was not running a while (menu, photo mode): the next
    /// interval starts afresh, and the speed reading and the dropped-frame
    /// clock begin again from the next redraw, so the pause is in neither.
    pub fn pause(&mut self) {
        self.last = None;
        self.quiet = 0;
        self.owed = 0.0;
        self.speed_from = f64::INFINITY;
    }

    /// A redraw that ran `ran` new frames, under `pacing`. The first one
    /// after a start or a pause only starts the clocks.
    pub fn record(
        &mut self,
        now: Instant,
        ran: u32,
        emulate: Duration,
        draw: Duration,
        gpu: Option<f32>,
        pacing: Pacing,
    ) {
        if ran == 0 {
            return;
        }
        let at = now.saturating_duration_since(self.start).as_secs_f64();
        let Some(last) = self.last.replace(now) else {
            self.owed = 0.0;
            self.speed_from = at;
            return;
        };
        let secs = now.saturating_duration_since(last).as_secs_f64();
        let interval = secs * 1000.0;
        // Dropped: whole frames due on the game's clock beyond those run,
        // the fraction carried to the next redraw. (Ahead of the clock, by
        // a catch-up, is a small credit, not a debt.)
        self.owed += secs * pacing.rate - ran as f64;
        let missed = self.owed.floor().max(0.0);
        self.dropped += missed as u32;
        self.owed = (self.owed - missed).max(-1.0);
        let s = Sample {
            at,
            interval: interval as f32,
            ran,
            emulate: emulate.as_secs_f64() as f32 * 1000.0,
            draw: draw.as_secs_f64() as f32 * 1000.0,
            gpu,
        };
        let quiet = std::mem::take(&mut self.quiet).min(ran);
        self.quiet_all += u64::from(quiet);
        let waited = interval - f64::from(quiet) * pacing.frame_ms();
        if waited > pacing.late_ms() {
            self.late += 1;
        }
        if waited > pacing.stall_ms() {
            self.trouble_until = Some(at + TROUBLE_SECS);
        }
        self.frames.push(s);
        self.recent.push_back(s);
        while self.recent.front().is_some_and(|f| at - f.at > HISTOGRAM_SECS) || self.recent.len() > 2048 {
            self.recent.pop_front();
        }
    }

    /// The audio's underrun count (since the device started): a rise is
    /// trouble.
    pub fn underruns(&mut self, n: u64) {
        let now = self.start.elapsed().as_secs_f64();
        if self.underruns_seen.is_some_and(|seen| n > seen) {
            self.trouble_until = Some(now + TROUBLE_SECS);
        }
        self.underruns_seen = Some(n);
    }

    pub fn frames(&self) -> &Ring<Sample> {
        &self.frames
    }

    /// Frame intervals of the last `HISTOGRAM_SECS`, ms.
    pub fn intervals(&self) -> Vec<f32> {
        self.recent.iter().map(|s| s.interval).collect()
    }

    /// Game frames a second now.
    pub fn fps(&self) -> Option<f64> {
        self.fps_at(Instant::now())
    }

    /// [`Self::fps`] as of `now`: only samples since the last resume count.
    pub fn fps_at(&self, now: Instant) -> Option<f64> {
        let now = now.saturating_duration_since(self.start).as_secs_f64();
        let v: Vec<(f64, u32)> = self
            .recent
            .iter()
            .filter(|s| now - s.at <= SPEED_SECS && s.at >= self.speed_from)
            .map(|s| (s.at, s.ran))
            .collect();
        rate(&v)
    }

    pub fn trouble(&self) -> bool {
        self.trouble_at(Instant::now())
    }

    pub fn trouble_at(&self, now: Instant) -> bool {
        self.trouble_until.is_some_and(|t| now.saturating_duration_since(self.start).as_secs_f64() < t)
    }
}

impl Setting {
    /// As it is drawn now: off while it is not `up` (the menu over the game).
    pub fn drawn(self, up: bool) -> Setting {
        Setting { mode: if up { self.mode } else { Mode::Off }, ..self }
    }
}

/// The audio's side of the facts.
#[derive(Clone, Copy, Debug)]
pub struct Audio {
    /// Seconds queued, and the queue's aim.
    pub queued: f64,
    pub aim: f64,
    pub underruns: u64,
    /// The resampler's step over the game's own pitch (1: as it is).
    pub ratio: f64,
    /// The game's sample rate and the device's, Hz.
    pub from: u32,
    pub to: u32,
}

/// Everything [`paint`] shows besides the collector's samples.
pub struct Facts {
    pub target_fps: f64,
    /// The longest healthy gap between pictures, ms ([`Pacing::late_ms`]).
    pub late_ms: f64,
    /// What paces the game ([`mode_text`]).
    pub mode: String,
    /// "Fifo 120 Hz".
    pub present: String,
    /// Variable refresh is on: the rate presents are made at (a second), if known.
    pub vrr: Option<Option<f64>>,
    pub audio: Option<Audio>,
    /// Whether the GPU's time is being measured.
    pub gpu_measured: bool,
    /// More facts for Full, as rows under Late / dropped (the Model 3
    /// player's lister time); none in the Model 2 player.
    pub extra: Vec<(String, String)>,
    /// A network game's panel (the Network section, and D and the held share in Compact).
    pub net: Option<std::sync::Arc<crate::netverdict::Panel>>,
}

/// The performance overlay as a player keeps it, the Model 2 player's and
/// the Model 3 player's alike (one type, so F7, the menu's setting, what is
/// saved, when it samples and when it shows are the same on both boards):
/// what is shown now (`--overlay` over the saved setting until F7 or the
/// menu changes it), what it has collected, and the measurements of the
/// redraws before that it shows.
#[derive(Default)]
pub struct State {
    pub set: Setting,
    pub data: Collector,
    /// The audio's state as of the last sample.
    pub audio: Option<Audio>,
    /// Presents in the last second (the overlay's present rate; the Model 2
    /// player's `--perf-log` reads it too).
    pub presents: crate::pacing::PresentRate,
    /// The last redraw's host time drawing.
    pub last_draw: Duration,
    /// The GPU's time for the latest frame measured (`gputime`).
    pub gpu: crate::gputime::Latest,
    /// The last redraw took a sample; if not (the launcher, photo mode, a
    /// preview drew it instead), the next resumes rather than counting
    /// the gap.
    fed: bool,
}

impl State {
    /// Showing `set` (the overlay's setting as the run starts).
    pub fn new(set: Setting) -> State {
        State { set, ..Default::default() }
    }

    /// On (whether shown now or not).
    pub fn on(&self) -> bool {
        self.set.mode != Mode::Off
    }

    /// Whether it is drawn now: on, and the menu not open over the game
    /// (its notices go over the overlay, which stays up beneath them).
    pub fn shown(&self, menu_open: bool) -> bool {
        self.on() && !menu_open
    }

    /// The setting as the menu or F7 left it: it replaces `--overlay`, and
    /// only the part that changed is saved in the player-wide setting (a
    /// corner changed in a `--overlay full` run must not save Full, which
    /// was never chosen).
    pub fn change(&mut self, o: Setting, settings: &mut crate::settings::Settings) {
        if o == self.set {
            return;
        }
        if o.mode == Mode::Off || self.set.mode == Mode::Off {
            self.data.reset();
        }
        if o.mode != self.set.mode {
            settings.overlay.mode = o.mode;
        }
        if o.corner != self.set.corner {
            settings.overlay.corner = o.corner;
        }
        self.set = o;
        settings.save();
    }

    /// F7: Off, Compact, Full, Off, kept as [`State::change`] keeps it;
    /// the notice that says so (`linked`: link play, which shows none).
    pub fn cycle(&mut self, settings: &mut crate::settings::Settings, linked: bool) -> String {
        let mut o = self.set;
        o.mode = o.mode.next();
        self.change(o, settings);
        let note = if linked && o.mode != Mode::Off { " (not shown in link play)" } else { "" };
        format!("Performance overlay: {}{note}", o.mode.label())
    }

    /// A redraw starts: if the one before took no sample, the collector
    /// resumes from this one.
    pub fn redraw_begins(&mut self) {
        if !std::mem::take(&mut self.fed) {
            self.data.pause();
        }
    }

    /// A redraw that shows something else (the launcher, photo mode) and
    /// returns before [`State::redraw_begins`]: the next game redraw resumes.
    pub fn skipped(&mut self) {
        self.fed = false;
    }

    /// One redraw's sample (only while the overlay is on): `ran` frames
    /// run since the last in `emulate`, under `pacing`. `live` is false
    /// while the game is not what the window shows (the menu open, a
    /// preview, link play): the collector then pauses, so the pause is in
    /// neither the speed nor the frames dropped. `audio` is read only when
    /// a sample is taken.
    pub fn sample(
        &mut self,
        live: bool,
        ran: u32,
        emulate: Duration,
        pacing: Pacing,
        audio: impl FnOnce() -> Option<Audio>,
    ) {
        if !self.on() {
            return;
        }
        if !live {
            self.data.pause();
            self.fed = false;
            return;
        }
        self.fed = true;
        self.audio = audio();
        if let Some(a) = &self.audio {
            self.data.underruns(a.underruns);
        }
        self.data.record(Instant::now(), ran, emulate, self.last_draw, self.gpu.ms(), pacing);
    }

    /// What it shows besides its samples, the same rows on both boards:
    /// the pacing and its mode, the present mode, the present rate with
    /// variable refresh on, the audio as last sampled. `extra` and `net`
    /// are left for the caller.
    pub fn facts(
        &self,
        fps: f64,
        pacing: Pacing,
        mode: String,
        present: String,
        vrr: bool,
        gpu_measured: bool,
    ) -> Facts {
        Facts {
            target_fps: fps,
            late_ms: pacing.late_ms(),
            mode,
            present,
            vrr: vrr.then(|| self.presents.rate(Instant::now())),
            audio: self.audio,
            gpu_measured,
            extra: Vec::new(),
            net: None,
        }
    }
}

/// How the game is paced now, on either board: the display-locked rate
/// Smooth follows (the refresh times the game frames a refresh,
/// `per_refresh`), else the board's own rate `fps`.
pub fn pacing(per_refresh: Option<f64>, refresh: Option<f64>, fps: f64) -> Pacing {
    let rate = match (per_refresh, refresh) {
        (Some(k), Some(hz)) => hz * k,
        _ => fps,
    };
    Pacing { rate, refresh }
}

/// What paces the game now, the Mode row (both boards' players): Fast with
/// `--fast`; Run-ahead N while run-ahead runs `run_ahead` frames ahead;
/// Smooth when the game follows the display (`per_refresh`, from
/// `pacing::follow`); else Exact (the board's clock), said so when it is
/// only because the board model is slower than a refresh (`behind`).
pub fn mode_text(run_ahead: u32, per_refresh: bool, fast: bool, behind: bool) -> String {
    match () {
        _ if fast => "Fast".into(),
        _ if run_ahead > 0 => format!("Run-ahead {run_ahead}"),
        _ if per_refresh => "Smooth".into(),
        _ if behind => "Exact (board slow)".into(),
        _ => "Exact".into(),
    }
}

/// The present mode and the refresh rate, "Fifo 120 Hz" (the automatic
/// modes are what the driver picks: "Vsync", "No vsync").
pub fn present_text(mode: wgpu::PresentMode, refresh: Option<f64>) -> String {
    let pm = match mode {
        wgpu::PresentMode::AutoVsync => "Vsync".to_string(),
        wgpu::PresentMode::AutoNoVsync => "No vsync".to_string(),
        m => format!("{m:?}"),
    };
    match refresh {
        Some(hz) => format!("{pm} {hz:.0} Hz"),
        None => pm,
    }
}

/// With variable refresh on: "VRR 57.5 Hz", the rate the player presents at
/// (the display follows it), or "VRR" until it is known.
fn vrr_text(rate: Option<f64>) -> String {
    rate.map_or("VRR".to_string(), |r| format!("VRR {r:.1} Hz"))
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

/// Draw the overlay in `corner` of the window (over everything but the menu).
pub fn paint(ctx: &egui::Context, setting: Setting, c: &Collector, f: &Facts) {
    let _plain = crate::look::plain();
    if setting.mode == Mode::Off {
        return;
    }
    let painter =
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("performance overlay")));
    // 1 em, in points: the mock's 1% of the window's width at 1280 wide.
    let em = 12.8 * theme::scale(ctx);
    let screen = ctx.content_rect();
    let fps = c.fps();
    let speed = fps.map(|r| r / f.target_fps * 100.0);
    let st = status_of(speed, c.trouble());
    // A network game with something wrong is not "good", whatever its speed.
    let st = if st == Status::Good && f.net.as_ref().is_some_and(|n| n.verdict.wrong()) { Status::Off } else { st };
    let fps_text = fps.map_or("--".to_string(), |r| format!("{r:.1}"));
    let speed_text = speed.map_or("--".to_string(), |s| format!("{s:.0}%"));
    let speed_colour = match st {
        Status::Good | Status::Unknown => pal().text,
        Status::Off => pal().yellow,
        Status::Bad => {
            if speed.is_some_and(|s| s < SPEED_RED) {
                pal().red
            } else {
                pal().text
            }
        }
    };
    match setting.mode {
        Mode::Compact => {
            let pad = vec2(0.9 * em, 0.45 * em);
            let font = mono(1.15 * em);
            // The pieces, laid out left to right, then the panel behind them.
            let mut parts: Vec<(String, Color32)> = vec![
                (fps_text, pal().text),
                (format!(" / {:.2} fps", f.target_fps), pal().text_2),
                (" · ".into(), pal().text_dim),
                (speed_text.clone(), speed_colour),
                (" · ".into(), pal().text_dim),
                (f.mode.clone(), pal().text_2),
                (format!(" · {}", f.present), pal().text_2),
            ];
            if let Some(r) = f.vrr {
                parts.push((format!(" · {}", vrr_text(r)), pal().text_2));
            }
            if let Some(n) = &f.net {
                parts.push((" · ".into(), pal().text_dim));
                parts.push((format!("D {}", n.delay), if n.delay >= 6 { pal().yellow } else { pal().text_2 }));
                parts.push((" · ".into(), pal().text_dim));
                parts.push((format!("held {:.0}%", n.held_pct), held_colour(n.held_pct)));
            }
            let galleys: Vec<_> =
                parts.iter().map(|(t, col)| painter.layout_no_wrap(t.clone(), font.clone(), *col)).collect();
            let dot = 0.65 * em;
            let gap = 0.7 * em;
            let text_w: f32 = galleys.iter().map(|g| g.size().x).sum();
            let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
            let size = vec2(pad.x * 2.0 + dot + gap + text_w, pad.y * 2.0 + h);
            let rect = placed(screen, setting.corner, size, 1.2 * em);
            painter.rect(
                rect,
                size.y / 2.0,
                pal().panel.gamma_multiply(0.86),
                Stroke::new(1.0, pal().panel_edge),
                egui::StrokeKind::Inside,
            );
            let mid = rect.center().y;
            painter.circle_filled(pos2(rect.left() + pad.x + dot / 2.0, mid), dot / 2.0, st.colour());
            let mut x = rect.left() + pad.x + dot + gap;
            for (g, (_, col)) in galleys.into_iter().zip(parts.iter()) {
                let w = g.size().x;
                painter.galley(pos2(x, mid - g.size().y / 2.0), g, *col);
                x += w;
            }
        }
        Mode::Full => paint_full(
            &painter,
            em,
            screen,
            setting.corner,
            c,
            f,
            st,
            &fps_text,
            speed.map(|_| speed_text.clone()),
            speed_colour,
        ),
        Mode::Off => {}
    }
}

fn held_colour(pct: f64) -> Color32 {
    if pct > crate::netverdict::HELD_RED {
        pal().red
    } else if pct > crate::netverdict::HELD_NOTE {
        pal().yellow
    } else {
        pal().text_2
    }
}

/// `size` in a top corner, `margin` in.
fn placed(screen: Rect, corner: Corner, size: Vec2, margin: f32) -> Rect {
    let x = match corner {
        Corner::Left => screen.left() + margin,
        Corner::Right => screen.right() - margin - size.x,
    };
    Rect::from_min_size(pos2(x, screen.top() + margin), size)
}

#[allow(clippy::too_many_arguments)]
fn paint_full(
    p: &Painter,
    em: f32,
    screen: Rect,
    corner: Corner,
    c: &Collector,
    f: &Facts,
    st: Status,
    fps_text: &str,
    speed_text: Option<String>,
    speed_colour: Color32,
) {
    let width = 25.0 * em;
    let pad = 1.1 * em;
    let inner = width - 2.0 * pad;
    let sec_h = 1.0 * em;
    let graph_h = inner * 0.38;
    let hist_h = inner * 0.25;
    let audio = f.audio;
    let net = f.net.as_ref();
    let verdict_font = FontId::new(0.95 * em, theme::semibold());
    let verdict = net.map(|n| p.layout(n.verdict.line.clone(), verdict_font.clone(), pal().text_2, inner - 1.3 * em));
    // The Network block: section, the verdict's lines, Delay, Held and its strip, Round trip, the machine row.
    let net_h = verdict.as_ref().map_or(0.0, |g| (0.7 + 1.0 + 0.35 + 0.5 + 2.5 + 1.5 + 2.5) * em + g.size().y.max(em));
    let hist_block = 0.7 * em + sec_h + hist_h;
    let height_full = pad
        + 1.6 * em        // title
        + 0.7 * em + 3.0 * em   // big fps
        + 0.7 * em + (3 + f.extra.len()) as f32 * 1.25 * em // kv: Mode, Display, Late/dropped, extra
        + 0.7 * em + sec_h + graph_h + 0.5 * em + 1.1 * em // graph, legend
        + hist_block
        + if audio.is_some() { 0.7 * em + sec_h + 0.9 * em + 0.7 * em + 3.0 * 1.25 * em } else { 0.0 }
        + net_h
        + pad;
    // In a network game the histogram goes when the panel would pass the window's bottom.
    let with_hist = net.is_none() || height_full + 2.4 * em <= screen.height();
    let height = if with_hist { height_full } else { height_full - hist_block };
    let rect = placed(screen, corner, vec2(width, height), 1.2 * em);
    p.rect(
        rect,
        0.8 * em,
        pal().panel.gamma_multiply(0.86),
        Stroke::new(1.0, pal().panel_edge),
        egui::StrokeKind::Inside,
    );
    let (left, right) = (rect.left() + pad, rect.right() - pad);
    let mut y = rect.top() + pad;

    // Title.
    p.text(pos2(left, y), Align2::LEFT_TOP, "Performance", FontId::new(1.35 * em, theme::bold()), pal().text);
    p.text(
        pos2(right, y + 0.3 * em),
        Align2::RIGHT_TOP,
        "F7 cycles",
        FontId::new(0.62 * em * 1.3, theme::semibold()),
        pal().text_dim,
    );
    y += 1.6 * em + 0.7 * em;

    // The big reading.
    let big = p.text(pos2(left, y), Align2::LEFT_TOP, fps_text, mono(2.6 * em), pal().text);
    p.circle_filled(pos2(big.right() + 0.8 * em, y + 1.2 * em), 0.33 * em, st.colour());
    let after = big.right() + 1.6 * em;
    p.text(
        pos2(after, y + 1.5 * em),
        Align2::LEFT_CENTER,
        format!("/ {:.2} fps", f.target_fps),
        mono(1.05 * em),
        pal().text_dim,
    );
    p.text(
        pos2(right, y + 1.5 * em),
        Align2::RIGHT_CENTER,
        speed_text.unwrap_or_else(|| "--".into()),
        mono(1.05 * em),
        speed_colour,
    );
    y += 3.0 * em + 0.7 * em;

    // Facts.
    let kv = |y: f32, k: &str, v: String, col: Color32| {
        p.text(pos2(left, y), Align2::LEFT_TOP, k, FontId::new(em, theme::semibold()), pal().text_dim);
        p.text(pos2(right, y), Align2::RIGHT_TOP, v, mono(em), col);
    };
    kv(y, "Mode", f.mode.clone(), pal().text);
    let display = match f.vrr {
        Some(r) => format!("{} · {}", f.present, vrr_text(r)),
        None => f.present.clone(),
    };
    kv(y + 1.25 * em, "Display", display, pal().text);
    let both = if c.dropped > 0 {
        pal().red
    } else if c.late > 0 {
        pal().yellow
    } else {
        pal().text
    };
    kv(y + 2.5 * em, "Late / dropped", format!("{} / {}", c.late, c.dropped), both);
    y += 3.75 * em;
    for (k, v) in &f.extra {
        kv(y, k, v.clone(), pal().text);
        y += 1.25 * em;
    }
    y += 0.7 * em;

    // Frame-time graph.
    let mean = {
        let v: Vec<f32> = c.frames().iter().rev().take(60).map(|s| s.interval).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
    };
    section(p, em, left, right, y, "Frame time", &mean.map_or("--".into(), |m| format!("{m:.1} ms mean")));
    y += sec_h + 0.35 * em;
    let g = Rect::from_min_size(pos2(left, y), vec2(inner, graph_h));
    graph(p, em, g, c, f.target_fps);
    y += graph_h + 0.5 * em;
    let mut x = left;
    let legend = [
        (pal().accent, "emulate"),
        (pal().primary, "draw"),
        (pal().yellow, if f.gpu_measured { "GPU" } else { "GPU (n/a)" }),
        (pal().text, "frame"),
    ];
    for (col, name) in legend {
        p.rect_filled(Rect::from_min_size(pos2(x, y + 0.15 * em), vec2(0.8 * em, 0.8 * em)), 0.15 * em, col);
        let r = p.text(
            pos2(x + 1.15 * em, y),
            Align2::LEFT_TOP,
            name,
            FontId::new(0.9 * em, theme::semibold()),
            pal().text_dim,
        );
        x = r.right() + 0.9 * em;
    }
    y += 1.1 * em + 0.7 * em;

    // Histogram.
    if with_hist {
        let intervals = c.intervals();
        let p99 = percentile(&intervals, 0.99);
        section(p, em, left, right, y, "Histogram, last 10 s", &p99.map_or("--".into(), |v| format!("99%: {v:.1} ms")));
        y += sec_h + 0.35 * em;
        let h = Rect::from_min_size(pos2(left, y), vec2(inner, hist_h));
        hist(p, em, h, &intervals, 1000.0 / f.target_fps, f.late_ms);
        y += hist_h;
    } else {
        // (Not in the picture: the graph above shows the same gaps.)
        y -= 0.7 * em;
    }

    // Audio.
    if let Some(a) = audio {
        y += 0.7 * em;
        section(p, em, left, right, y, "Audio", &format!("{} → {} kHz", khz(a.from), khz(a.to)));
        y += sec_h + 0.35 * em;
        let bar = Rect::from_min_size(pos2(left, y), vec2(inner, 0.7 * em));
        p.rect_filled(bar, 0.35 * em, Color32::from_white_alpha(20));
        let full = (a.aim * 2.0).max(0.001);
        let frac = (a.queued / full).clamp(0.0, 1.0) as f32;
        let low = a.queued < a.aim * 0.33;
        let fill = Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height()));
        p.rect_filled(fill, 0.35 * em, if low { pal().red } else { pal().accent });
        let aim_x = bar.left() + bar.width() * 0.5;
        p.line_segment(
            [pos2(aim_x, bar.top() - 0.2 * em), pos2(aim_x, bar.bottom() + 0.2 * em)],
            Stroke::new(2.0, pal().text),
        );
        y += 0.9 * em + 0.7 * em;
        kv(
            y,
            "Buffer",
            format!("{:.0} ms (aim {:.0})", a.queued * 1000.0, a.aim * 1000.0),
            if low { pal().red } else { pal().text },
        );
        kv(y + 1.25 * em, "Underruns", a.underruns.to_string(), if a.underruns > 0 { pal().red } else { pal().text });
        // In a network game the pitch is shown as measured, against the arcade clock.
        let (k, v) = if net.is_some() {
            ("Pitch vs arcade clock", format!("{:.4}  {:+.1}%", a.ratio, (a.ratio - 1.0) * 100.0))
        } else {
            ("Pitch", format!("{:.4}", a.ratio))
        };
        let col = if net.is_some() && (a.ratio - 1.0).abs() > 0.01 { pal().yellow } else { pal().text };
        kv(y + 2.5 * em, k, v, col);
        y += 3.75 * em;
    }

    // Network.
    if let (Some(n), Some(vg)) = (net, verdict) {
        y += 0.7 * em;
        section(p, em, left, right, y, "Network", &format!("{} players", n.players));
        y += sec_h + 0.35 * em;
        let vh = vg.size().y.max(em);
        let dot = if n.verdict.wrong() { pal().red } else { pal().green };
        p.circle_filled(pos2(left + 0.4 * em, y + 0.5 * em), 0.3 * em, dot);
        p.galley(pos2(left + 1.3 * em, y), vg, pal().text_2);
        y += vh + 0.5 * em;
        let ms = n.delay as f64 * 1000.0 / f.target_fps;
        kv(
            y,
            &if n.auto { format!("Delay (auto, {})", n.profile.name()) } else { "Delay (fixed)".to_string() },
            format!("{}{} · {ms:.0} ms", n.delay, if n.at_limit { " (limit)" } else { "" }),
            if n.delay >= 6 { pal().yellow } else { pal().text },
        );
        kv(
            y + 1.25 * em,
            "Held, 10 s",
            format!("{} of {} · {:.0}%", n.held_count, n.strip.len().max(1), n.held_pct),
            if n.held_pct > crate::netverdict::HELD_RED {
                pal().red
            } else if n.held_pct > crate::netverdict::HELD_NOTE {
                pal().yellow
            } else {
                pal().text
            },
        );
        y += 2.5 * em;
        strip(p, em, Rect::from_min_size(pos2(left, y), vec2(inner, 1.2 * em)), &n.strip);
        y += 1.5 * em;
        let rtt = match (n.rtt_ms, n.p95_ms) {
            (Some(r), Some(p95)) => format!("{r:.0} ms · p95 {p95:.1}"),
            (Some(r), None) => format!("{r:.0} ms"),
            _ => "-".to_string(),
        };
        kv(y, "Round trip", rtt, pal().text);
        kv(
            y + 1.25 * em,
            n.verdict.label,
            n.verdict.row.clone(),
            if n.verdict.wrong() { pal().red } else { pal().text },
        );
    }
}

/// The last ten seconds' boundaries as columns, tall by the hold's length (0 to 4 ms; a longer
/// one is clipped, and red past a frame). Boundaries are binned to the width, a column shows
/// its longest hold.
fn strip(p: &Painter, em: f32, r: Rect, holds: &[u16]) {
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, Color32::from_white_alpha(30)));
    if holds.is_empty() {
        return;
    }
    let cols = ((r.width() / (0.2 * em)).floor() as usize).clamp(1, holds.len());
    let w = r.width() / cols as f32;
    for k in 0..cols {
        let (a, b) = (k * holds.len() / cols, ((k + 1) * holds.len() / cols).max(k * holds.len() / cols + 1));
        let v = holds[a..b.min(holds.len())].iter().copied().max().unwrap_or(0);
        if v == 0 {
            continue;
        }
        let h = (v as f32 / 40.0).min(1.0) * r.height();
        let h = h.max(0.15 * em);
        let col = if v > 174 { pal().red } else { pal().yellow };
        p.rect_filled(
            Rect::from_min_max(
                pos2(r.left() + k as f32 * w, r.bottom() - h),
                pos2(r.left() + (k as f32 + 1.0) * w, r.bottom()),
            ),
            0.0,
            col,
        );
    }
}

/// What the badge says is the matter: a wait in progress ("Waiting for P1 · 7 s", yellow) over
/// everything, "No records for N s" included (it would show for a quarter second and then hide
/// the named machine and the seconds waited), else the verdict's cause when something is wrong.
fn badge_cause(verdict: &crate::netverdict::Verdict, waiting: Option<&str>) -> Option<(String, Color32)> {
    match waiting {
        Some(w) => Some((w.to_string(), pal().yellow)),
        None if verdict.wrong() => Some((verdict.cause.clone(), pal().red)),
        None => None,
    }
}

/// A network game's badge (docs/play.md, "The network badge and panel"). With the overlay off
/// it is the whole link line, centred at the top, with "F7 for detail" when something is wrong.
/// With the overlay up it is only the cause: with Full in the top corner the overlay is not in,
/// with Compact under the Compact line; and absent while the link is fine.
pub fn paint_badge(ctx: &egui::Context, overlay: Setting, n: &crate::netverdict::Panel) {
    let _plain = crate::look::plain();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("net badge")));
    let em = 12.8 * theme::scale(ctx);
    let screen = ctx.content_rect();
    let wrong = n.verdict.wrong();
    let cause = badge_cause(&n.verdict, n.waiting.as_deref());
    let font = mono(1.15 * em);
    let bold = FontId::new(1.15 * em, theme::bold());
    let mut parts: Vec<(String, FontId, Color32)> = Vec::new();
    let sep = |parts: &mut Vec<(String, FontId, Color32)>| parts.push((" · ".into(), font.clone(), pal().text_dim));
    let up = overlay.mode != Mode::Off;
    if up {
        let Some((c, col)) = &cause else { return };
        parts.push((c.clone(), bold.clone(), *col));
    } else {
        let dim = if wrong { pal().text } else { pal().text_dim };
        let players = if n.players == 1 { "1 player".to_string() } else { format!("{} players", n.players) };
        parts.push((format!("Link · {players}"), font.clone(), dim));
        sep(&mut parts);
        parts.push((format!("Delay {}", n.delay), font.clone(), if n.delay >= 6 { pal().yellow } else { dim }));
        sep(&mut parts);
        parts.push((n.rtt_ms.map_or("- ms".to_string(), |r| format!("{r:.0} ms")), font.clone(), dim));
        if let Some((c, col)) = &cause {
            sep(&mut parts);
            parts.push((c.clone(), bold.clone(), *col));
            if wrong {
                parts.push(("  F7 for detail".into(), font.clone(), pal().text_dim));
            }
        }
    }
    let galleys: Vec<_> = parts.iter().map(|(t, f, col)| painter.layout_no_wrap(t.clone(), f.clone(), *col)).collect();
    let pad = vec2(0.9 * em, 0.45 * em);
    let (dot, gap) = (0.65 * em, 0.7 * em);
    let text_w: f32 = galleys.iter().map(|g| g.size().x).sum();
    let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let size = vec2(pad.x * 2.0 + dot + gap + text_w, pad.y * 2.0 + h);
    let margin = 1.2 * em;
    let rect = if !up {
        Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, screen.top() + 0.7 * em), size)
    } else if overlay.mode == Mode::Compact {
        // Under the Compact line, in its corner.
        let line_h = painter.layout_no_wrap("0".into(), mono(1.15 * em), Color32::WHITE).size().y + pad.y * 2.0;
        let mut r = placed(screen, overlay.corner, size, margin);
        r = r.translate(vec2(0.0, line_h + 0.5 * em));
        r
    } else {
        // Full: the corner the overlay is not in.
        let other = match overlay.corner {
            Corner::Left => Corner::Right,
            Corner::Right => Corner::Left,
        };
        placed(screen, other, size, margin)
    };
    painter.rect(
        rect,
        size.y / 2.0,
        pal().panel.gamma_multiply(0.86),
        Stroke::new(1.0, if wrong { alpha(pal().red, 0.6) } else { pal().panel_edge }),
        egui::StrokeKind::Inside,
    );
    let mid = rect.center().y;
    let dot_col = if wrong {
        pal().red
    } else if cause.is_some() {
        pal().yellow
    } else {
        pal().green
    };
    painter.circle_filled(pos2(rect.left() + pad.x + dot / 2.0, mid), dot / 2.0, dot_col);
    let mut x = rect.left() + pad.x + dot + gap;
    for g in galleys {
        let w = g.size().x;
        painter.galley(pos2(x, mid - g.size().y / 2.0), g, Color32::WHITE);
        x += w;
    }
}

fn khz(hz: u32) -> String {
    let k = hz as f64 / 1000.0;
    if (k - k.round()).abs() < 0.005 {
        format!("{k:.0}")
    } else {
        format!("{k:.1}")
    }
}

fn section(p: &Painter, em: f32, left: f32, right: f32, y: f32, title: &str, value: &str) {
    p.text(pos2(left, y), Align2::LEFT_TOP, title.to_uppercase(), FontId::new(0.8 * em, theme::bold()), pal().text_dim);
    p.text(pos2(right, y), Align2::RIGHT_TOP, value, FontId::new(0.8 * em, theme::semibold()), pal().text_dim);
}

/// Emulate and draw stacked per frame, GPU and the interval as lines, dashed
/// lines at one and two frame times.
fn graph(p: &Painter, em: f32, r: Rect, c: &Collector, target_fps: f64) {
    p.rect_filled(r, 0.35 * em, Color32::from_white_alpha(9));
    let max = 45.0f32;
    let y = |ms: f32| r.bottom() - ms.min(max) / max * r.height();
    let frame = (1000.0 / target_fps) as f32;
    let bw = r.width() / GRAPH_FRAMES as f32;
    let n = c.frames().len();
    let mut interval = Vec::with_capacity(n);
    let mut gpu = Vec::with_capacity(n);
    for (i, s) in c.frames().iter().enumerate() {
        let x = r.left() + (GRAPH_FRAMES - n + i) as f32 * bw;
        let e = y(s.emulate);
        p.rect_filled(Rect::from_min_max(pos2(x, e), pos2(x + bw.max(1.0), r.bottom())), 0.0, pal().accent);
        p.rect_filled(Rect::from_min_max(pos2(x, y(s.emulate + s.draw)), pos2(x + bw.max(1.0), e)), 0.0, pal().primary);
        let cx = x + bw / 2.0;
        interval.push(pos2(cx, y(s.interval)));
        if let Some(g) = s.gpu {
            gpu.push(pos2(cx, y(g)));
        }
    }
    let line = |pts: Vec<Pos2>, col: Color32| {
        if pts.len() > 1 {
            p.add(Shape::line(pts, Stroke::new(1.2, col)));
        }
    };
    line(gpu, pal().yellow);
    line(interval, pal().text);
    for (ms, col, label) in [
        (frame, alpha(pal().text, 0.35), format!("{frame:.1} ms")),
        (frame * 2.0, alpha(pal().red, 0.45), "2 frames".to_string()),
    ] {
        let pts = [pos2(r.left(), y(ms)), pos2(r.right(), y(ms))];
        p.extend(Shape::dashed_line(&pts, Stroke::new(1.0, col), 4.0, 4.0));
        p.text(pos2(r.left() + 3.0, y(ms) - 1.0), Align2::LEFT_BOTTOM, label, mono(0.75 * em), alpha(col, 1.0));
    }
}

/// 1 ms bins, logarithmic height; red from the late limit up.
fn hist(p: &Painter, em: f32, r: Rect, intervals: &[f32], frame_ms: f64, late_ms: f64) {
    p.rect_filled(r, 0.35 * em, Color32::from_white_alpha(9));
    let bins = histogram(intervals);
    let top = (*bins.iter().max().unwrap_or(&1)).max(1) as f32;
    let top = (top + 1.0).log10();
    let label_h = 0.9 * em;
    let bw = r.width() / BINS as f32;
    for (i, &n) in bins.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let h = ((n as f32 + 1.0).log10() / top) * (r.height() - label_h - 2.0);
        let ms = i as f64;
        let col = if ms + 1.0 >= late_ms {
            pal().red
        } else if (ms + 0.5 - frame_ms).abs() < 1.2 {
            pal().accent
        } else {
            pal().yellow
        };
        let x = r.left() + i as f32 * bw;
        let bottom = r.bottom() - label_h;
        p.rect_filled(Rect::from_min_max(pos2(x + 0.5, bottom - h), pos2(x + bw - 0.5, bottom)), 0.0, col);
    }
    for ms in [0usize, 10, 20, 30, 40] {
        p.text(
            pos2(r.left() + ms as f32 * bw + 1.0, r.bottom() - 1.0),
            Align2::LEFT_BOTTOM,
            ms.to_string(),
            mono(0.7 * em),
            alpha(pal().text, 0.55),
        );
    }
    p.text(
        pos2(r.right() - 1.0, r.bottom() - 1.0),
        Align2::RIGHT_BOTTOM,
        "50+ ms",
        mono(0.7 * em),
        alpha(pal().text, 0.55),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both players' state: shown only with the menu closed; a redraw that
    /// took no sample (or a skipped one) makes the next a resume, so the
    /// gap is neither late nor dropped frames.
    #[test]
    fn the_shared_state_samples_and_shows_alike_on_both_boards() {
        let mut s = State::new(Setting { mode: Mode::Compact, corner: Corner::default() });
        assert!(s.shown(false) && !s.shown(true));
        let p = pacing(None, Some(60.0), 60.0);
        s.redraw_begins();
        s.sample(true, 1, Duration::ZERO, p, || None);
        s.redraw_begins();
        s.sample(true, 1, Duration::ZERO, p, || None);
        assert_eq!(s.data.frames().len(), 1, "the first only starts the clock");
        // The menu open: no sample, and the next redraw resumes.
        s.redraw_begins();
        s.sample(false, 1, Duration::ZERO, p, || panic!("no audio read while paused"));
        s.redraw_begins();
        s.sample(true, 1, Duration::ZERO, p, || None);
        assert_eq!(s.data.frames().len(), 1);
        // The launcher drew one: the same.
        s.skipped();
        s.redraw_begins();
        s.sample(true, 1, Duration::ZERO, p, || None);
        assert_eq!(s.data.frames().len(), 1);
        let off = State::default();
        assert!(!off.on() && !off.shown(false));
    }

    /// Smooth's rate is the refresh times the frames a refresh; else the
    /// board's own.
    #[test]
    fn pacing_follows_the_display_only_when_smooth_does() {
        assert_eq!(pacing(Some(0.5), Some(120.0), 57.5).rate, 60.0);
        assert_eq!(pacing(None, Some(120.0), 57.5).rate, 57.5);
        assert_eq!(pacing(Some(0.5), None, 57.5).rate, 57.5);
    }

    /// Both boards' Mode row: a Model 3 set's (Smooth, Exact, the board
    /// model too slow, `--fast`) and a Model 2 game's run-ahead (either
    /// board's, which shows over what paces it).
    #[test]
    fn the_mode_says_what_paces_the_board_model() {
        assert_eq!(mode_text(0, true, false, false), "Smooth");
        assert_eq!(mode_text(0, false, false, false), "Exact");
        assert_eq!(mode_text(0, false, false, true), "Exact (board slow)");
        assert_eq!(mode_text(0, true, true, false), "Fast");
        // A Model 2 game with run-ahead, following the display or not.
        assert_eq!(mode_text(2, true, false, false), "Run-ahead 2");
        assert_eq!(mode_text(1, false, false, true), "Run-ahead 1");
    }

    #[test]
    fn the_ring_keeps_the_newest() {
        let mut r = Ring::new(3);
        for i in 0..5 {
            r.push(i);
        }
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), [2, 3, 4]);
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn the_badge_shows_the_wait_for_the_whole_wait() {
        use crate::netverdict::{decide, waiting_text, Input, Kind, Machine};
        let peer = Machine {
            host: 1,
            name: "P1".into(),
            held_pct: 0.0,
            made_pct: Some(100.0),
            lead_ms: None,
            stopped_s: None,
        };
        let peers = [peer];
        let base = Input {
            speed: Some(100.0),
            emulate_ms: None,
            redraws: None,
            host: 0,
            held_pct: 0.0,
            made_pct: Some(100.0),
            lead_ms: None,
            stopped_s: None,
            waiting_s: None,
            delay: 2,
            need: None,
            spike: None,
            peers: &peers,
            frame_ms: 17.4,
            slip_ms: 0.0,
        };
        // At 0.3 s, 2.5 s and 9 s of waiting the verdict is "No records" (a wrong one), and the
        // badge still reads "Waiting for P1" with the seconds from 2 s on.
        for (secs, text) in [(0.3, "Waiting for P1"), (2.5, "Waiting for P1 · 2 s"), (9.0, "Waiting for P1 · 9 s")] {
            let v = decide(&Input { waiting_s: Some(secs), ..base.clone() });
            assert_eq!(v.kind, Kind::Network, "setup: no records at {secs} s");
            let w = waiting_text(&["P1"], secs);
            let (shown, col) = badge_cause(&v, Some(&w)).unwrap();
            assert_eq!((shown.as_str(), col), (text, pal().yellow));
        }
        // Not waiting: the verdict's cause when wrong, nothing when fine.
        let fine = decide(&base);
        assert_eq!(badge_cause(&fine, None), None);
        let wrong = decide(&Input { stopped_s: Some(0.2), ..base.clone() });
        assert_eq!(badge_cause(&wrong, None), Some(("This machine paused for 0.2 s".to_string(), pal().red)));
    }

    #[test]
    fn mode_cycles_and_parses() {
        assert_eq!(Mode::Off.next(), Mode::Compact);
        assert_eq!(Mode::Compact.next(), Mode::Full);
        assert_eq!(Mode::Full.next(), Mode::Off);
        assert_eq!(Mode::parse("Full"), Some(Mode::Full));
        assert_eq!(Mode::parse(" compact "), Some(Mode::Compact));
        assert_eq!(Mode::parse("on"), None);
        assert_eq!(Corner::parse("RIGHT"), Some(Corner::Right));
        assert_eq!(Setting::default(), Setting { mode: Mode::Off, corner: Corner::Left });
    }

    #[test]
    fn percentiles_by_nearest_rank() {
        assert_eq!(percentile(&[], 0.99), None);
        assert_eq!(percentile(&[5.0], 0.99), Some(5.0));
        let v: Vec<f32> = (1..=100).map(|i| i as f32).collect();
        assert_eq!(percentile(&v, 0.99), Some(99.0));
        assert_eq!(percentile(&v, 1.0), Some(100.0));
        assert_eq!(percentile(&v, 0.5), Some(50.0));
        // Unsorted input, and one outlier among a hundred is not the 99th.
        let mut w = vec![17.4f32; 99];
        w.insert(7, 60.0);
        assert_eq!(percentile(&w, 0.99), Some(17.4));
        assert_eq!(percentile(&w, 1.0), Some(60.0));
    }

    #[test]
    fn the_histogram_has_one_ms_bins_and_an_overflow() {
        let h = histogram(&[0.2, 1.0, 1.9, 17.3, 17.9, 49.9, 50.0, 400.0, -3.0]);
        assert_eq!(h[0], 2);
        assert_eq!(h[1], 2);
        assert_eq!(h[17], 2);
        assert_eq!(h[49], 3);
        assert_eq!(h.iter().sum::<u32>(), 9);
    }

    #[test]
    fn the_rate_counts_frames_over_the_span() {
        // 58 frames in one second.
        let s: Vec<(f64, u32)> = (0..=58).map(|i| (i as f64 / 58.0, 1)).collect();
        assert!((rate(&s).unwrap() - 58.0).abs() < 1e-9);
        // Catching up counts both frames.
        assert!((rate(&[(0.0, 1), (0.5, 1), (1.0, 2)]).unwrap() - 3.0).abs() < 1e-9);
        assert_eq!(rate(&[(0.0, 1)]), None);
        assert_eq!(rate(&[]), None);
        assert_eq!(rate(&[(1.0, 1), (1.0, 1)]), None);
    }

    #[test]
    fn the_status_colour() {
        assert_eq!(status_of(Some(100.0), false), Status::Good);
        assert_eq!(status_of(Some(101.4), false), Status::Good);
        assert_eq!(status_of(Some(98.6), false), Status::Good);
        assert_eq!(status_of(Some(101.6), false), Status::Off);
        assert_eq!(status_of(Some(104.3), false), Status::Off);
        assert_eq!(status_of(Some(98.0), false), Status::Off);
        assert_eq!(status_of(Some(89.0), false), Status::Bad);
        assert_eq!(status_of(Some(100.0), true), Status::Bad);
    }

    const EXACT: f64 = 57.524;

    fn ms(n: f64) -> Duration {
        Duration::from_secs_f64(n / 1000.0)
    }

    /// Redraws at `hz` for `secs`, each running the game frames due on a
    /// clock of `rate` frames a second (as the player's `run_due` does).
    /// With `hold` = (from, length) seconds the display hangs: no redraw
    /// in that time, and the one after it runs a single frame, the frames it
    /// missed dropped. Returns the collector and the time the run ended.
    fn run(rate: f64, hz: f64, secs: f64, hold: Option<(f64, f64)>) -> (Collector, Instant) {
        let t0 = Instant::now();
        let pacing = Pacing { rate, refresh: Some(hz) };
        let mut c = Collector::default();
        let d = ms(2.0);
        let (mut done, mut i) = (0u64, 0u64);
        let mut now = t0;
        let mut after_hold = false;
        loop {
            let mut t = i as f64 / hz;
            if let Some((from, len)) = hold {
                if t > from && t < from + len {
                    i = ((from + len) * hz).ceil() as u64;
                    t = i as f64 / hz;
                    after_hold = true;
                }
            }
            if t > secs {
                break;
            }
            now = t0 + Duration::from_secs_f64(t);
            let due = (t * rate).floor() as u64;
            let mut ran = due.saturating_sub(done);
            if after_hold {
                ran = ran.min(1);
                after_hold = false;
                // The frames missed are not made up: the clock moves on.
                done = due - ran;
            }
            done += ran;
            c.record(now, ran as u32, d, d, None, pacing);
            i += 1;
        }
        (c, now)
    }

    #[test]
    fn healthy_pacing_is_not_late_or_dropped() {
        // Exact on 60, 120 and 144 Hz displays (redraws that ran nothing
        // between), Smooth on 60 and 120 (the display-locked clock).
        for (rate, hz) in [(EXACT, 60.0), (EXACT, 120.0), (EXACT, 144.0), (60.0, 60.0), (60.0, 120.0)] {
            let (c, end) = run(rate, hz, 20.0, None);
            assert_eq!(c.frames().len(), GRAPH_FRAMES);
            assert_eq!((c.late, c.dropped, c.trouble_at(end)), (0, 0, false), "{rate} on {hz} Hz");
        }
    }

    #[test]
    fn a_real_stall_is_late_and_drops_the_frames_it_cost() {
        for (rate, hz) in [(EXACT, 60.0), (EXACT, 120.0), (60.0, 60.0), (60.0, 120.0)] {
            let (c, _) = run(rate, hz, 10.0, Some((5.0, 0.050)));
            assert_eq!(c.late, 1, "{rate} on {hz} Hz");
            assert!((1..=3).contains(&c.dropped), "{rate} on {hz} Hz: {}", c.dropped);
        }
    }

    #[test]
    fn late_is_a_gap_past_what_healthy_pacing_makes() {
        let exact60 = Pacing { rate: EXACT, refresh: Some(60.0) };
        // A frame and a refresh, with a margin: 42.6 ms.
        assert!((exact60.late_ms() - 42.57).abs() < 0.1);
        assert!(exact60.late_ms() > 33.4);
        assert!(exact60.stall_ms() > exact60.late_ms());
        // Unknown refresh: a frame and a half.
        let unknown = Pacing { rate: EXACT, refresh: None };
        assert!((unknown.late_ms() - 1000.0 / EXACT * 1.5 * LATE_MARGIN).abs() < 1e-9);
    }

    #[test]
    fn the_first_redraw_only_starts_the_clock_and_a_pause_forgets_the_gap() {
        let mut c = Collector::default();
        let p = Pacing { rate: EXACT, refresh: Some(60.0) };
        let (t0, d) = (Instant::now(), ms(1.0));
        c.record(t0, 1, d, d, None, p);
        assert_eq!(c.frames().len(), 0);
        c.record(t0 + ms(17.4), 1, d, d, None, p);
        assert_eq!(c.frames().len(), 1);
        // No new frames, nothing recorded.
        c.record(t0 + ms(100.0), 0, d, d, None, p);
        assert_eq!(c.frames().len(), 1);
        c.pause();
        c.record(t0 + ms(5000.0), 1, d, d, None, p);
        assert_eq!((c.frames().len(), c.late, c.dropped), (1, 0, 0));
    }

    /// A game that draws every second frame is not late, and one picture
    /// that is late beyond that is.
    #[test]
    fn a_picture_the_game_did_not_draw_is_not_late() {
        let mut c = Collector::default();
        let p = Pacing { rate: 60.0, refresh: Some(120.0) };
        let (mut t, d) = (Instant::now(), ms(1.0));
        c.record(t, 1, d, d, None, p);
        for _ in 0..10 {
            t += ms(33.3);
            c.quiet = 1;
            c.record(t, 2, d, d, None, p);
        }
        assert_eq!((c.late, c.dropped, c.quiet_all), (0, 0, 10));
        c.record(t + ms(33.3), 2, d, d, None, p);
        assert_eq!((c.late, c.quiet_all), (1, 10), "drawn, and late");
        c.quiet = 1;
        c.record(t + ms(100.0), 4, d, d, None, p);
        assert_eq!(c.late, 2, "later than the one it did not draw");
    }

    #[test]
    fn the_speed_after_a_pause_uses_only_what_came_after() {
        let mut c = Collector::default();
        let p = Pacing { rate: 60.0, refresh: Some(60.0) };
        let (t0, d) = (Instant::now(), ms(1.0));
        let mut t = t0;
        for _ in 0..90 {
            c.record(t, 1, d, d, None, p);
            t += ms(1000.0 / 60.0);
        }
        assert!((c.fps_at(t).unwrap() - 60.0).abs() < 1.0);
        // A short visit to a menu: 0.5 s with nothing recorded.
        c.pause();
        t += ms(500.0);
        // Just resumed: no reading, and so a neutral status.
        c.record(t, 1, d, d, None, p);
        assert_eq!(c.fps_at(t), None);
        assert_eq!(status_of(c.fps_at(t), c.trouble_at(t)), Status::Unknown);
        for _ in 0..30 {
            t += ms(1000.0 / 60.0);
            c.record(t, 1, d, d, None, p);
        }
        let fps = c.fps_at(t).unwrap();
        assert!((fps - 60.0).abs() < 1.0, "{fps}");
        assert_eq!(status_of(Some(fps / 60.0 * 100.0), c.trouble_at(t)), Status::Good);
        assert_eq!((c.late, c.dropped), (0, 0));
    }

    #[test]
    fn an_underrun_is_trouble() {
        let mut c = Collector::default();
        c.underruns(2);
        assert!(!c.trouble());
        c.underruns(2);
        assert!(!c.trouble());
        c.underruns(3);
        assert!(c.trouble());
    }

    #[test]
    fn the_present_mode_reads_as_the_driver_picks_it() {
        assert_eq!(present_text(wgpu::PresentMode::AutoVsync, Some(59.951)), "Vsync 60 Hz");
        assert_eq!(present_text(wgpu::PresentMode::AutoNoVsync, None), "No vsync");
        assert_eq!(present_text(wgpu::PresentMode::Fifo, Some(120.0)), "Fifo 120 Hz");
    }

    #[test]
    fn sample_rates_read_as_khz() {
        assert_eq!(khz(44100), "44.1");
        assert_eq!(khz(48000), "48");
        assert_eq!(khz(96000), "96");
    }
}
