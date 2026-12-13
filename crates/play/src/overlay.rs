//! The performance overlay: an optional readout over the game (Off,
//! Compact, Full; docs/play.md, "Performance overlay").
//!
//! [`Collector`] keeps the samples (one per redraw that showed new game
//! frames) in small ring buffers, only while the overlay is on; the
//! functions beside it are pure (rate, percentile, histogram, status) and
//! tested. [`paint`] draws the facts with egui's painter, in the theme's
//! colours: a couple of hundred rectangles and two lines at most.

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
/// A frame interval over this many frame times is a stall: the status goes
/// red for a while.
pub const STALL: f64 = 2.5;
/// A frame interval over this many frame times is late.
pub const LATE: f64 = 1.5;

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

/// Game frames that fell due in an `interval` (ms) and were never run: the
/// frames the interval holds, less those this redraw ran.
pub fn frames_missed(interval: f64, ran: u32, frame_ms: f64) -> u32 {
    ((interval / frame_ms).round().max(0.0) as u32).saturating_sub(ran)
}

/// The status dot's colour class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Good,
    /// The speed is off 100%.
    Off,
    /// Recent stalls or audio underruns, or well under speed.
    Bad,
}

pub fn status(speed_percent: f64, trouble: bool) -> Status {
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
            Status::Good => theme::GREEN,
            Status::Off => theme::YELLOW,
            Status::Bad => theme::RED,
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
    pub late: u32,
    pub dropped: u32,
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
    /// interval starts afresh.
    pub fn pause(&mut self) {
        self.last = None;
    }

    /// A redraw that ran `ran` new frames (`frame_ms`: one game frame).
    pub fn record(
        &mut self,
        now: Instant,
        ran: u32,
        emulate: Duration,
        draw: Duration,
        gpu: Option<f32>,
        frame_ms: f64,
    ) {
        if ran == 0 {
            return;
        }
        let last = self.last.replace(now);
        let Some(last) = last else { return };
        let at = now.duration_since(self.start).as_secs_f64();
        let interval = now.duration_since(last).as_secs_f64() * 1000.0;
        let s = Sample {
            at,
            interval: interval as f32,
            ran,
            emulate: emulate.as_secs_f64() as f32 * 1000.0,
            draw: draw.as_secs_f64() as f32 * 1000.0,
            gpu,
        };
        if interval > frame_ms * LATE {
            self.late += 1;
        }
        let missed = frames_missed(interval, ran, frame_ms);
        self.dropped += missed;
        if interval > frame_ms * STALL {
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
        let now = self.start.elapsed().as_secs_f64();
        let v: Vec<(f64, u32)> =
            self.recent.iter().filter(|s| now - s.at <= SPEED_SECS).map(|s| (s.at, s.ran)).collect();
        rate(&v)
    }

    pub fn trouble(&self) -> bool {
        self.trouble_until.is_some_and(|t| self.start.elapsed().as_secs_f64() < t)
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
    /// "Exact", "Smooth" or "Run-ahead N".
    pub mode: String,
    /// "Fifo 120 Hz".
    pub present: String,
    pub audio: Option<Audio>,
    /// Whether the GPU's time is being measured.
    pub gpu_measured: bool,
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

/// Draw the overlay in `corner` of the window (over everything but the menu).
pub fn paint(ctx: &egui::Context, setting: Setting, c: &Collector, f: &Facts) {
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
    let st = status(speed.unwrap_or(100.0), c.trouble());
    let fps_text = fps.map_or("--".to_string(), |r| format!("{r:.1}"));
    let speed_text = speed.map_or("--".to_string(), |s| format!("{s:.0}%"));
    let speed_colour = match st {
        Status::Good => theme::TEXT,
        Status::Off => theme::YELLOW,
        Status::Bad => {
            if speed.is_some_and(|s| s < SPEED_RED) {
                theme::RED
            } else {
                theme::TEXT
            }
        }
    };
    match setting.mode {
        Mode::Compact => {
            let pad = vec2(0.9 * em, 0.45 * em);
            let font = mono(1.15 * em);
            // The pieces, laid out left to right, then the panel behind them.
            let parts: [(String, Color32); 7] = [
                (fps_text, theme::TEXT),
                (format!(" / {:.2} fps", f.target_fps), theme::TEXT_2),
                (" · ".into(), theme::TEXT_DIM),
                (speed_text.clone(), speed_colour),
                (" · ".into(), theme::TEXT_DIM),
                (f.mode.clone(), theme::TEXT_2),
                (format!(" · {}", f.present), theme::TEXT_2),
            ];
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
                theme::PANEL_FILL.gamma_multiply(0.86),
                Stroke::new(1.0, theme::PANEL_EDGE),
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
    let height = pad
        + 1.6 * em        // title
        + 0.7 * em + 3.0 * em   // big fps
        + 0.7 * em + 3.0 * 1.25 * em // kv: Mode, Display, Late/dropped
        + 0.7 * em + sec_h + graph_h + 0.5 * em + 1.1 * em // graph, legend
        + 0.7 * em + sec_h + hist_h
        + if audio.is_some() { 0.7 * em + sec_h + 0.9 * em + 0.7 * em + 3.0 * 1.25 * em } else { 0.0 }
        + pad;
    let rect = placed(screen, corner, vec2(width, height), 1.2 * em);
    p.rect(
        rect,
        0.8 * em,
        theme::PANEL_FILL.gamma_multiply(0.86),
        Stroke::new(1.0, theme::PANEL_EDGE),
        egui::StrokeKind::Inside,
    );
    let (left, right) = (rect.left() + pad, rect.right() - pad);
    let mut y = rect.top() + pad;

    // Title.
    p.text(pos2(left, y), Align2::LEFT_TOP, "Performance", FontId::new(1.35 * em, theme::display()), theme::TEXT);
    p.text(
        pos2(right, y + 0.3 * em),
        Align2::RIGHT_TOP,
        "F7 cycles",
        FontId::new(0.62 * em * 1.3, theme::semibold()),
        theme::TEXT_DIM,
    );
    y += 1.6 * em + 0.7 * em;

    // The big reading.
    let big = p.text(pos2(left, y), Align2::LEFT_TOP, fps_text, mono(2.6 * em), theme::TEXT);
    p.circle_filled(pos2(big.right() + 0.8 * em, y + 1.2 * em), 0.33 * em, st.colour());
    let after = big.right() + 1.6 * em;
    p.text(
        pos2(after, y + 1.5 * em),
        Align2::LEFT_CENTER,
        format!("/ {:.2} fps", f.target_fps),
        mono(1.05 * em),
        theme::TEXT_DIM,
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
        p.text(pos2(left, y), Align2::LEFT_TOP, k, FontId::new(em, theme::semibold()), theme::TEXT_DIM);
        p.text(pos2(right, y), Align2::RIGHT_TOP, v, mono(em), col);
    };
    kv(y, "Mode", f.mode.clone(), theme::TEXT);
    kv(y + 1.25 * em, "Display", f.present.clone(), theme::TEXT);
    let both = if c.dropped > 0 {
        theme::RED
    } else if c.late > 0 {
        theme::YELLOW
    } else {
        theme::TEXT
    };
    kv(y + 2.5 * em, "Late / dropped", format!("{} / {}", c.late, c.dropped), both);
    y += 3.75 * em + 0.7 * em;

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
        (theme::CYAN, "emulate"),
        (theme::BLUE, "draw"),
        (theme::YELLOW, if f.gpu_measured { "GPU" } else { "GPU (n/a)" }),
        (theme::TEXT, "frame"),
    ];
    for (col, name) in legend {
        p.rect_filled(Rect::from_min_size(pos2(x, y + 0.15 * em), vec2(0.8 * em, 0.8 * em)), 0.15 * em, col);
        let r = p.text(
            pos2(x + 1.15 * em, y),
            Align2::LEFT_TOP,
            name,
            FontId::new(0.9 * em, theme::semibold()),
            theme::TEXT_DIM,
        );
        x = r.right() + 0.9 * em;
    }
    y += 1.1 * em + 0.7 * em;

    // Histogram.
    let intervals = c.intervals();
    let p99 = percentile(&intervals, 0.99);
    section(p, em, left, right, y, "Histogram, last 10 s", &p99.map_or("--".into(), |v| format!("99%: {v:.1} ms")));
    y += sec_h + 0.35 * em;
    let h = Rect::from_min_size(pos2(left, y), vec2(inner, hist_h));
    hist(p, em, h, &intervals, 1000.0 / f.target_fps);
    y += hist_h;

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
        p.rect_filled(fill, 0.35 * em, if low { theme::RED } else { theme::CYAN });
        let aim_x = bar.left() + bar.width() * 0.5;
        p.line_segment(
            [pos2(aim_x, bar.top() - 0.2 * em), pos2(aim_x, bar.bottom() + 0.2 * em)],
            Stroke::new(2.0, theme::TEXT),
        );
        y += 0.9 * em + 0.7 * em;
        kv(
            y,
            "Buffer",
            format!("{:.0} ms (aim {:.0})", a.queued * 1000.0, a.aim * 1000.0),
            if low { theme::RED } else { theme::TEXT },
        );
        kv(y + 1.25 * em, "Underruns", a.underruns.to_string(), if a.underruns > 0 { theme::RED } else { theme::TEXT });
        kv(y + 2.5 * em, "Pitch", format!("{:.4}", a.ratio), theme::TEXT);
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
    p.text(
        pos2(left, y),
        Align2::LEFT_TOP,
        title.to_uppercase(),
        FontId::new(0.8 * em, theme::bold()),
        theme::TEXT_DIM,
    );
    p.text(pos2(right, y), Align2::RIGHT_TOP, value, FontId::new(0.8 * em, theme::semibold()), theme::TEXT_DIM);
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
        p.rect_filled(Rect::from_min_max(pos2(x, e), pos2(x + bw.max(1.0), r.bottom())), 0.0, theme::CYAN);
        p.rect_filled(Rect::from_min_max(pos2(x, y(s.emulate + s.draw)), pos2(x + bw.max(1.0), e)), 0.0, theme::BLUE);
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
    line(gpu, theme::YELLOW);
    line(interval, theme::TEXT);
    for (ms, col, label) in [
        (frame, alpha(theme::TEXT, 0.35), format!("{frame:.1} ms")),
        (frame * 2.0, alpha(theme::RED, 0.45), "2 frames".to_string()),
    ] {
        let pts = [pos2(r.left(), y(ms)), pos2(r.right(), y(ms))];
        p.extend(Shape::dashed_line(&pts, Stroke::new(1.0, col), 4.0, 4.0));
        p.text(pos2(r.left() + 3.0, y(ms) - 1.0), Align2::LEFT_BOTTOM, label, mono(0.75 * em), alpha(col, 1.0));
    }
}

/// 1 ms bins, logarithmic height; red from 1.5 frame times up.
fn hist(p: &Painter, em: f32, r: Rect, intervals: &[f32], frame_ms: f64) {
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
        let col = if ms + 1.0 >= frame_ms * LATE {
            theme::RED
        } else if (ms + 0.5 - frame_ms).abs() < 1.2 {
            theme::CYAN
        } else {
            theme::YELLOW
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
            alpha(theme::TEXT, 0.55),
        );
    }
    p.text(
        pos2(r.right() - 1.0, r.bottom() - 1.0),
        Align2::RIGHT_BOTTOM,
        "50+ ms",
        mono(0.7 * em),
        alpha(theme::TEXT, 0.55),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn missed_frames_are_the_due_ones_not_run() {
        let f = 1000.0 / 57.524;
        assert_eq!(frames_missed(f, 1, f), 0);
        assert_eq!(frames_missed(f * 1.4, 1, f), 0);
        // A 3-frame gap that ran 1: two were dropped; catching up (ran 3) drops none.
        assert_eq!(frames_missed(f * 3.0, 1, f), 2);
        assert_eq!(frames_missed(f * 3.0, 3, f), 0);
        assert_eq!(frames_missed(5.0, 2, f), 0);
    }

    #[test]
    fn the_status_colour() {
        assert_eq!(status(100.0, false), Status::Good);
        assert_eq!(status(101.4, false), Status::Good);
        assert_eq!(status(98.6, false), Status::Good);
        assert_eq!(status(101.6, false), Status::Off);
        assert_eq!(status(104.3, false), Status::Off);
        assert_eq!(status(98.0, false), Status::Off);
        assert_eq!(status(89.0, false), Status::Bad);
        assert_eq!(status(100.0, true), Status::Bad);
    }

    #[test]
    fn the_collector_counts_late_and_dropped_frames() {
        let mut c = Collector::default();
        let f = 1000.0 / 57.524;
        let t0 = Instant::now();
        let ms = |n: f64| Duration::from_secs_f64(n / 1000.0);
        let d = ms(5.0);
        c.record(t0, 1, d, d, None, f);
        // The first redraw only starts the clock.
        assert_eq!(c.frames().len(), 0);
        let mut t = t0;
        for _ in 0..10 {
            t += ms(f);
            c.record(t, 1, d, d, Some(3.0), f);
        }
        assert_eq!((c.late, c.dropped), (0, 0));
        assert!(!c.trouble());
        // A stall of three frames that ran one.
        t += ms(f * 3.0);
        c.record(t, 1, d, d, None, f);
        assert_eq!((c.late, c.dropped), (1, 2));
        assert!(c.trouble());
        // (A single repeated frame, two frame times, is late and dropped but not a stall.)
        let mut one = Collector::default();
        one.record(t0, 1, d, d, None, f);
        one.record(t0 + ms(f * 2.0), 1, d, d, None, f);
        assert_eq!((one.late, one.dropped, one.trouble()), (1, 1, false));
        assert_eq!(c.frames().len(), 11);
        // No new frames, nothing recorded; a pause forgets the interval.
        c.record(t + ms(100.0), 0, d, d, None, f);
        assert_eq!(c.frames().len(), 11);
        c.pause();
        c.record(t + ms(5000.0), 1, d, d, None, f);
        assert_eq!(c.frames().len(), 11);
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
    fn sample_rates_read_as_khz() {
        assert_eq!(khz(44100), "44.1");
        assert_eq!(khz(48000), "48");
        assert_eq!(khz(96000), "96");
    }
}
