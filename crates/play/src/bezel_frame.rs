//! The player's own bezel artwork (docs/play.md, "Bezels"): a PNG or WebP
//! frame with a see-through window, found in `<data>/bezels/` by set, kind,
//! board or as the default, and drawn round the game picture at any picture
//! shape. The window is found from the art's alpha (or a sidecar's `window`).
//!
//! It is drawn by the surround pass (`surround_gpu`, after the game's picture
//! and before the menu) from one image the size of the window that this
//! module composes on the CPU, on a worker thread (the nine slices, each
//! resampled with a filter, so a frame much larger than the window does not
//! shimmer). A window shows no frame for the first moments of a game, and
//! the last image, scaled, while a resized window settles; a still (`--shot`)
//! composes at once. Emulation, the HUD and the light guns see only the
//! picture rectangle `picture` gives the player; the frame is off the screen.

use std::path::{Path, PathBuf};

/// Frames larger than this on a side are scaled down once, on load.
pub const MAX_SIDE: usize = 4096;

/// How long a new window size must hold before the frame is composed for it.
const RESIZE_SETTLE: std::time::Duration = std::time::Duration::from_millis(150);

/// A window with a side under this is given no frame (nothing to compose,
/// and the slices of a tiny window are degenerate).
pub const MIN_SIDE: u32 = 32;

/// Spans a sidecar's `keep` may name for each band.
pub const MAX_KEEP: usize = 16;

/// How the frame meets a picture whose shape differs from its window's
/// (the "When wide" row; `bezel_wide` in the settings files).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wide {
    /// Nine slices: corners kept, edges stretched to the picture's shape.
    #[default]
    Stretch,
    /// A plain generated frame in the art's colour.
    Frame,
    /// No frame for that picture (the built-in side strips, if any).
    Hide,
}

impl Wide {
    pub const ALL: [Wide; 3] = [Wide::Stretch, Wide::Frame, Wide::Hide];

    pub fn parse(s: &str) -> Option<Wide> {
        Some(match s.trim() {
            "stretch" => Wide::Stretch,
            "frame" | "procedural" => Wide::Frame,
            "hide" => Wide::Hide,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Wide::Stretch => "stretch",
            Wide::Frame => "frame",
            Wide::Hide => "hide",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Wide::Stretch => "Stretch",
            Wide::Frame => "Frame only",
            Wide::Hide => "Hide",
        }
    }
}

/// The frame's stretch limit: its middle slices stretch at most this much
/// (the picture is at most this much wider than the art's window); past it
/// the frame keeps its proportions and `Fill` takes the space beyond.
/// 4/3, so a 16:9 picture in a 4:3 window's frame is not held back.
pub const STRETCH_LIMIT: f32 = 4.0 / 3.0 + 0.01;

/// What fills the space beside a frame that has reached its stretch limit
/// (a display wider than the frame can be stretched to; sidecar `wide`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// The plain backdrop.
    Dark,
    /// The surround's spill, feathered into the frame's edge.
    Spill,
    /// Side panel pictures from the sidecar (`wing`), a marquee above.
    Wings,
}

impl Fill {
    /// The fills the "Wide fill" row offers besides Auto, in its order.
    pub const ALL: [Fill; 3] = [Fill::Dark, Fill::Spill, Fill::Wings];

    pub fn name(self) -> &'static str {
        match self {
            Fill::Dark => "dark",
            Fill::Spill => "spill",
            Fill::Wings => "wings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Fill::Dark => "Dark",
            Fill::Spill => "Spill",
            Fill::Wings => "Wings",
        }
    }

    pub fn parse(s: &str) -> Option<Fill> {
        Some(match s.trim() {
            "dark" => Fill::Dark,
            "spill" => Fill::Spill,
            "wings" => Fill::Wings,
            _ => return None,
        })
    }
}

/// A `wing` line's picture: a plain file name beside the frame, and which of
/// its edges is against the frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WingSpec {
    pub file: String,
    /// The file's left edge is the one next to the frame.
    pub inner_left: bool,
}

/// `left|right|both FILE [mirror]`. The file is drawn as it is on the right
/// of the frame (its left edge against it) and flipped on the left, so
/// `both` is symmetric; `mirror` flips what is drawn, for a file made the
/// other way round. Result: left, right.
fn parse_wing(raw: &str) -> Option<[Option<WingSpec>; 2]> {
    let (side, rest) = raw.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    let (file, flip) = match rest.rsplit_once(char::is_whitespace) {
        Some((f, m)) if m.eq_ignore_ascii_case("mirror") => (f.trim(), true),
        _ => (rest, false),
    };
    if !plain_name(file) {
        return None;
    }
    let spec = |inner_left: bool| Some(WingSpec { file: file.to_string(), inner_left: inner_left != flip });
    match side.to_ascii_lowercase().as_str() {
        "left" => Some([spec(false), None]),
        "right" => Some([None, spec(true)]),
        "both" => Some([spec(true), spec(true)]),
        _ => None,
    }
}

/// What a frame is drawn as for one picture shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// The art as authored, round a picture contained in its window.
    Made,
    /// Nine slices: corners at their size, edges stretched to the picture.
    Stretch,
    /// A plain generated frame.
    Procedural,
}

/// How strongly the frame is lit by the game's picture (docs/play.md,
/// "Bezel lighting"; `crate::bezel_light`). A sidecar may suggest one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lighting {
    Off,
    #[default]
    Subtle,
    Cabinet,
    Showroom,
}

impl Lighting {
    pub const ALL: [Lighting; 4] = [Lighting::Off, Lighting::Subtle, Lighting::Cabinet, Lighting::Showroom];

    pub fn name(self) -> &'static str {
        match self {
            Lighting::Off => "off",
            Lighting::Subtle => "subtle",
            Lighting::Cabinet => "cabinet",
            Lighting::Showroom => "showroom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lighting::Off => "Off",
            Lighting::Subtle => "Subtle",
            Lighting::Cabinet => "Cabinet",
            Lighting::Showroom => "Showroom",
        }
    }

    pub fn parse(s: &str) -> Option<Lighting> {
        Some(match s {
            "off" => Lighting::Off,
            "subtle" => Lighting::Subtle,
            "cabinet" => Lighting::Cabinet,
            "showroom" => Lighting::Showroom,
            _ => return None,
        })
    }
}

/// A frame's optional notes file, `<frame name>.txt` beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidecar {
    /// `stretch = no`: draw the generated frame, not stretched art, when
    /// the picture's shape differs from the window's.
    pub stretch: bool,
    /// `window = x,y,w,h` in the art's pixels, for when the alpha does not
    /// say where the window is.
    pub window: Option<[f32; 4]>,
    pub lighting: Option<Lighting>,
    /// `keep = top|bottom X0-X1, ...`: spans of the top and bottom borders,
    /// in art pixels across, that keep their size when the frame stretches
    /// (a deck, a row of buttons); the parts between them take the stretch.
    pub keep: [Vec<[f32; 2]>; 2],
    /// `wide = dark|spill|wings`: what fills the space beside a frame
    /// past its stretch limit. None: spill with the surround's Spill or
    /// Both, else dark.
    pub wide: Option<Fill>,
    /// `wing` lines: left and right side panels.
    pub wings: [Option<WingSpec>; 2],
    /// `marquee = FILE`: a picture above the frame, with wings.
    pub marquee: Option<String>,
    /// `gloss = NAME`: an image beside the frame, as large as the art, whose
    /// brightness says how glossy each part is (the reflection's mask).
    pub gloss: Option<String>,
    /// Version 1 (experimental): the layers, lamps and bindings
    /// (`layer`, `lamp`, `bind`; `crate::surround`).
    pub spec: std::sync::Arc<crate::surround::Spec>,
}

impl Default for Sidecar {
    fn default() -> Self {
        Sidecar {
            stretch: true,
            window: None,
            lighting: None,
            keep: Default::default(),
            wide: None,
            wings: [None, None],
            marquee: None,
            gloss: None,
            spec: Default::default(),
        }
    }
}

/// `line` without its comment: from the first `#`, except the colour of a
/// `lamp` line (its third field: `lamp = name x,y,w,h #ff8800`). A hex-like
/// word elsewhere (`# cafe`, `#bad`) is a comment.
fn strip_comment(line: &str) -> &str {
    let colour_at = line.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case("lamp")).and_then(|(_, v)| {
        let base = line.len() - v.len();
        let mut fields = v.split_whitespace();
        let (_, _, c) = (fields.next()?, fields.next()?, fields.next()?);
        let off = c.as_ptr() as usize - line.as_ptr() as usize;
        let hex = c.strip_prefix('#')?;
        (off >= base && matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(off)
    });
    match line.char_indices().find(|&(i, c)| c == '#' && Some(i) != colour_at) {
        Some((i, _)) => &line[..i],
        None => line,
    }
}

impl Sidecar {
    /// Parse `key = value` lines (`#` starts a comment). Unknown keys and
    /// values that do not parse are returned as messages and ignored.
    pub fn parse(text: &str) -> (Sidecar, Vec<String>) {
        let mut s = Sidecar::default();
        let mut bad = Vec::new();
        // Entries dropped for the limits (lamps, binds, layers, kept spans):
        // said once, not once each.
        let mut over = 0usize;
        for line in text.lines() {
            let line = strip_comment(line).trim();
            let Some((k, v)) = line.split_once('=') else {
                if !line.is_empty() {
                    bad.push(format!("not key = value: {line}"));
                }
                continue;
            };
            let raw = v.trim().trim_matches('"');
            let (k, v) = (k.trim().to_ascii_lowercase(), raw.to_ascii_lowercase());
            let ok = match k.as_str() {
                "stretch" => yes_no(&v).map(|b| s.stretch = b).is_some(),
                "window" => {
                    let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                    let good = n.len() == 4 && v.split(',').count() == 4 && n[2] > 0.0 && n[3] > 0.0;
                    if good {
                        s.window = Some([n[0], n[1], n[2], n[3]]);
                    }
                    good
                }
                "lighting" => Lighting::parse(&v).map(|l| s.lighting = Some(l)).is_some(),
                "keep" => parse_keep(&v)
                    .map(|(band, spans)| {
                        let room = MAX_KEEP.saturating_sub(s.keep[band].len());
                        over += spans.len().saturating_sub(room);
                        s.keep[band].extend(spans.into_iter().take(room));
                    })
                    .is_some(),
                // The mirror fill was removed: said, and the default fill used.
                "wide" if v == "mirror" => {
                    bad.push("wide = mirror was removed; using the default fill".to_string());
                    true
                }
                "wide" => Fill::parse(&v).map(|f| s.wide = Some(f)).is_some(),
                "wing" => parse_wing(raw)
                    .map(|w| {
                        for (slot, new) in s.wings.iter_mut().zip(w) {
                            *slot = new.or(slot.take());
                        }
                    })
                    .is_some(),
                "marquee" => plain_name(raw).then(|| s.marquee = Some(raw.to_string())).is_some(),
                "gloss" => {
                    // (A file name keeps its case.)
                    let ok = plain_name(raw);
                    if ok {
                        s.gloss = Some(raw.to_string());
                    }
                    ok
                }
                "layer" | "lamp" | "bind" => match std::sync::Arc::make_mut(&mut s.spec).add(&k, &v) {
                    Ok(()) => true,
                    Err(e) if crate::surround::is_limit(&e) => {
                        over += 1;
                        continue;
                    }
                    Err(e) => {
                        bad.push(e);
                        continue;
                    }
                },
                _ => {
                    bad.push(format!("unknown key {k}"));
                    continue;
                }
            };
            if !ok {
                bad.push(format!("{k}: cannot read '{v}'"));
            }
        }
        for t in s.spec.unknown_targets() {
            bad.push(format!("bind: {t} is not streaks, spill or a lamp of this file"));
        }
        if over > 0 {
            bad.push(format!(
                "{over} entries over the limits ({} layers, {} lamps, {} binds, {MAX_KEEP} kept spans a band) were ignored",
                crate::surround::MAX_LAYERS,
                crate::surround::MAX_LAMPS,
                crate::surround::MAX_BINDS
            ));
        }
        (s, bad)
    }
}

/// `top 470-1100, 1150-1230`: the band (0 top, 1 bottom) and its spans.
fn parse_keep(v: &str) -> Option<(usize, Vec<[f32; 2]>)> {
    let (band, rest) = v.split_once(char::is_whitespace)?;
    let band = match band {
        "top" => 0,
        "bottom" => 1,
        _ => return None,
    };
    let spans = rest
        .split(',')
        .map(|r| {
            let (a, b) = r.trim().split_once('-')?;
            let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            (a.is_finite() && b.is_finite() && a >= 0.0 && b > a).then_some([a, b])
        })
        .collect::<Option<Vec<_>>>()?;
    (!spans.is_empty()).then_some((band, spans))
}

fn yes_no(v: &str) -> Option<bool> {
    match v {
        "yes" | "true" | "on" => Some(true),
        "no" | "false" | "off" => Some(false),
        _ => None,
    }
}

/// The see-through window of a frame, in art pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// Corner radius.
    pub r: f32,
}

impl Window {
    fn aspect(&self) -> f32 {
        (self.x1 - self.x0) / (self.y1 - self.y0).max(1.0)
    }
}

pub struct Art {
    pub size: [usize; 2],
    /// Straight RGBA.
    pub rgba: Vec<u8>,
    pub win: Window,
    /// Average colour of the opaque pixels.
    pub avg: [f32; 3],
    /// The sidecar's `keep` spans (top, bottom), in these pixels.
    pub keep: [Vec<[f32; 2]>; 2],
}

/// The largest see-through rectangle: the bounding box of the biggest
/// connected area with alpha under 50%, searched at half size.
pub fn find_window(w: usize, h: usize, rgba: &[u8]) -> Option<Window> {
    let (sw, sh) = (w / 2, h / 2);
    let clear = |x: usize, y: usize| rgba[((y * 2) * w + x * 2) * 4 + 3] < 128;
    let mut seen = vec![false; sw * sh];
    let mut best: Option<((bool, bool, usize), [usize; 4])> = None;
    let mut stack = Vec::new();
    for sy in 0..sh {
        for sx in 0..sw {
            if seen[sy * sw + sx] || !clear(sx, sy) {
                continue;
            }
            let (mut n, mut bb, mut centre) = (0, [sx, sy, sx, sy], false);
            seen[sy * sw + sx] = true;
            stack.push((sx, sy));
            while let Some((x, y)) = stack.pop() {
                n += 1;
                centre |= x == sw / 2 && y == sh / 2;
                bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x), bb[3].max(y)];
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < sw && ny < sh && !seen[ny * sw + nx] && clear(nx, ny) {
                        seen[ny * sw + nx] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            // The area holding the image's centre first, then one clear of
            // the image border (transparent padding outside a frame is not
            // its window), then the largest.
            let inside = bb[0] > 0 && bb[1] > 0 && bb[2] + 1 < sw && bb[3] + 1 < sh;
            let rank = (
                centre || (bb[0] <= sw / 2 && sw / 2 <= bb[2] && bb[1] <= sh / 2 && sh / 2 <= bb[3] && inside),
                inside,
                n,
            );
            if best.is_none_or(|b| rank > b.0) {
                best = Some((rank, bb));
            }
        }
    }
    let (_, [x0, y0, x1, y1]) = best?;
    // The corner radius: how far along the top row the window is closed.
    let mut r = 0;
    while y0 < y1 && y0 + 1 < sh && x0 + r < x1 && !clear(x0 + r, y0 + 1) {
        r += 1;
    }
    // A corner cannot be rounder than half the window's shorter side.
    r = r.min((x1 - x0 + 1).min(y1 - y0 + 1) / 2);
    Some(Window {
        x0: (x0 * 2) as f32,
        y0: (y0 * 2) as f32,
        x1: ((x1 + 1) * 2) as f32,
        y1: ((y1 + 1) * 2) as f32,
        r: ((r + 1) * 2) as f32,
    })
}

/// `src` (straight RGBA, `from` pixels) scaled to `to` pixels with a filter:
/// an area average going down, bilinear going up. Row by row, so a big
/// source does not need a big float buffer.
pub fn resample(src: &[u8], from: [usize; 2], to: [usize; 2]) -> Vec<u8> {
    let mut out = Vec::with_capacity(to[0] * to[1] * 4);
    resample_rows(src, from[0], [0, 0, from[0], from[1]], to, |row| {
        out.extend(row.as_chunks::<4>().0.iter().flat_map(|p| {
            let a = p[3];
            let un = |c: f32| if a > 0.0 { (c / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            [un(p[0]), un(p[1]), un(p[2]), (a * 255.0).round().clamp(0.0, 255.0) as u8]
        }));
    });
    out
}

/// For each of `n` output samples over source range `lo..hi`: the first
/// source index and the weights from there.
fn taps(lo: usize, hi: usize, n: usize) -> Vec<(usize, Vec<f32>)> {
    let r = (hi - lo) as f32 / n as f32;
    (0..n)
        .map(|i| {
            if r <= 1.0 {
                // Going up: bilinear at the sample's centre.
                let c = lo as f32 + (i as f32 + 0.5) * r - 0.5;
                let i0 = c.floor();
                let t = c - i0;
                let a = (i0 as isize).clamp(lo as isize, hi as isize - 1) as usize;
                let b = (i0 as isize + 1).clamp(lo as isize, hi as isize - 1) as usize;
                if a == b {
                    (a, vec![1.0])
                } else {
                    (a, vec![1.0 - t, t])
                }
            } else {
                let (a, b) = (lo as f32 + i as f32 * r, lo as f32 + (i + 1) as f32 * r);
                let (k0, k1) = (a.floor() as usize, (b.ceil() as usize).min(hi));
                let w: Vec<f32> = (k0..k1).map(|k| ((k + 1) as f32).min(b) - (k as f32).max(a)).collect();
                let sum: f32 = w.iter().sum();
                (k0, w.into_iter().map(|x| x / sum).collect())
            }
        })
        .collect()
}

/// The source rectangle `r` (x0, y0, x1, y1) of `src` (`sw` wide), scaled to
/// `to` pixels, as premultiplied RGBA floats in 0..=1.
fn resample_rect(src: &[u8], sw: usize, r: [usize; 4], to: [usize; 2]) -> Vec<f32> {
    let mut out = Vec::with_capacity(to[0] * to[1] * 4);
    resample_rows(src, sw, r, to, |row| out.extend_from_slice(row));
    out
}

/// `resample_rect`, handing each output row (premultiplied floats) to `emit`
/// top to bottom: only the few source rows an output row needs are held,
/// each scaled across once.
fn resample_rows(src: &[u8], sw: usize, r: [usize; 4], to: [usize; 2], mut emit: impl FnMut(&[f32])) {
    let (dw, dh) = (to[0], to[1]);
    let rh = r[3] - r[1];
    let xt = taps(r[0], r[2], dw);
    let yt = taps(0, rh, dh);
    let across = |y: usize| -> Vec<f32> {
        let row = &src[((r[1] + y) * sw) * 4..((r[1] + y + 1) * sw) * 4];
        let mut mid = vec![0.0f32; dw * 4];
        for (x, (k0, w)) in xt.iter().enumerate() {
            let mut acc = [0.0f32; 4];
            for (j, wt) in w.iter().enumerate() {
                let p = &row[(k0 + j) * 4..(k0 + j) * 4 + 4];
                let a = p[3] as f32 / 255.0;
                acc[0] += wt * p[0] as f32 / 255.0 * a;
                acc[1] += wt * p[1] as f32 / 255.0 * a;
                acc[2] += wt * p[2] as f32 / 255.0 * a;
                acc[3] += wt * a;
            }
            mid[x * 4..x * 4 + 4].copy_from_slice(&acc);
        }
        mid
    };
    // Source rows already scaled across: (index, row), oldest first.
    let mut held: std::collections::VecDeque<(usize, Vec<f32>)> = std::collections::VecDeque::new();
    let mut line = vec![0.0f32; dw * 4];
    for (k0, w) in &yt {
        while held.front().is_some_and(|h| h.0 < *k0) {
            held.pop_front();
        }
        line.fill(0.0);
        for (j, wt) in w.iter().enumerate() {
            let k = k0 + j;
            if !held.iter().any(|h| h.0 == k) {
                held.push_back((k, across(k)));
            }
            let m = &held.iter().find(|h| h.0 == k).expect("held").1;
            for (o, v) in line.iter_mut().zip(m) {
                *o += wt * v;
            }
        }
        emit(&line);
    }
}

/// Why a file in the bezels folder is not used as a frame, or the frame.
pub fn load_art(path: &Path) -> Result<(Art, Sidecar), String> {
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return Err(format!(
            "{name}: a JPEG has no transparency, so it has no window to show the game in (use PNG or WebP for a frame)"
        ));
    }
    let pic = crate::art::decode_file(&bytes).map_err(|e| format!("{name}: {e}"))?;
    let side = path.with_extension("txt");
    let (mut sidecar, notes) = match std::fs::read_to_string(&side) {
        Ok(t) => Sidecar::parse(&t),
        Err(_) => (Sidecar::default(), Vec::new()),
    };
    for n in notes {
        eprintln!("bezel: {}: {n}", side.display());
    }
    let decoded_w = pic.size[0].max(1) as f32;
    let mut art = from_pixels(&name, pic.size, pic.rgba, sidecar.window)?;
    let k = art.size[0] as f32 / decoded_w;
    art.keep = sidecar.keep.clone().map(|b| b.into_iter().map(|s| s.map(|v| v * k)).collect());
    // The lamps are in the art's pixels as decoded, like `window` and `keep`.
    if k != 1.0 {
        std::sync::Arc::make_mut(&mut sidecar.spec).lamps.iter_mut().for_each(|l| l.rect = l.rect.map(|v| v * k));
    }
    if art.win.aspect() < 0.2 || art.win.aspect() > 8.0 {
        return Err(format!("{name}: the window's shape is not a picture's"));
    }
    art.avg = art.avg.map(|c| c.clamp(0.0, 255.0));
    Ok((art, sidecar))
}

/// An `Art` from decoded pixels: scaled down once if a side is over
/// `MAX_SIDE`, its window from the alpha or `window` (x, y, w, h in the
/// pixels as decoded, then cut out of the art).
pub fn from_pixels(name: &str, size: [usize; 2], mut rgba: Vec<u8>, window: Option<[f32; 4]>) -> Result<Art, String> {
    let k = (MAX_SIDE as f32 / size[0].max(size[1]) as f32).min(1.0);
    let mut size = size;
    let mut window = window;
    if k < 1.0 {
        let to = [(size[0] as f32 * k).round() as usize, (size[1] as f32 * k).round() as usize];
        rgba = resample(&rgba, size, to);
        size = to;
        window = window.map(|w| w.map(|v| v * k));
    }
    let win = match window {
        Some([x, y, w, h]) => {
            let (x0, y0) = (x.max(0.0).round(), y.max(0.0).round());
            let (x1, y1) = ((x + w).min(size[0] as f32).round(), (y + h).min(size[1] as f32).round());
            if x1 - x0 < 2.0 || y1 - y0 < 2.0 {
                return Err(format!("{name}: the window in its .txt is outside the picture"));
            }
            // The alpha may not be see-through there: cut the window out.
            for py in y0 as usize..y1 as usize {
                for px in x0 as usize..x1 as usize {
                    rgba[(py * size[0] + px) * 4 + 3] = 0;
                }
            }
            Window { x0, y0, x1, y1, r: 0.0 }
        }
        None => find_window(size[0], size[1], &rgba).ok_or_else(|| {
            format!("{name}: no see-through window (alpha under 50%) found; add a window = x,y,w,h in a .txt beside it")
        })?,
    };
    let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 200) {
        (0..3).for_each(|i| sum[i] += p[i] as f64);
        n += 1.0;
    }
    let avg = [0, 1, 2].map(|i| (sum[i] / n.max(1.0)) as f32);
    Ok(Art { size, rgba, win, avg, keep: Default::default() })
}

/// The names a game's frame may have, best first, without extension: its
/// set, its parent set, its kind, its board, `default`.
pub fn stems(game: &romset::Game) -> Vec<String> {
    let mut v: Vec<String> = vec![game.id.to_string()];
    for p in [game.parent, Some(romset::variants::title_of(game.id))].into_iter().flatten() {
        if !v.iter().any(|s| s == p) {
            v.push(p.to_string());
        }
    }
    v.push(format!("kind-{}", game.kind.label().to_ascii_lowercase()));
    match game.board {
        romset::Board::Model2 => v.push("board-model2".into()),
        romset::Board::Model2A => v.push("board-model2a".into()),
        romset::Board::Model2B => v.push("board-model2b".into()),
        romset::Board::Model2C => v.push("board-model2c".into()),
        romset::Board::Unconfirmed => {}
    }
    v.push("default".into());
    v
}

/// The frame files in `dir` that apply to `game`, in lookup order: for
/// each name in `stems`, the first of `.png`, `.webp`, `.jpg`, `.jpeg`.
pub fn files(dir: &Path, game: &romset::Game) -> Vec<PathBuf> {
    stems(game)
        .iter()
        .filter_map(|stem| {
            ["png", "webp", "jpg", "jpeg"].iter().map(|e| dir.join(format!("{stem}.{e}"))).find(|p| p.is_file())
        })
        .collect()
}

/// Wakes the window's event loop (a redraw), from the worker that finished
/// a composition.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// A frame in use.
pub struct Frame {
    /// The file's name, as the menu lists it (tests read it).
    #[allow(dead_code)]
    pub name: String,
    pub art: std::sync::Arc<Art>,
    pub sidecar: Sidecar,
    /// The pictures the sidecar's `wing` and `marquee` lines name.
    extras: std::sync::Arc<Extras>,
    /// The gloss mask as art (its luma in the colour, the art's alpha).
    gloss: Option<std::sync::Arc<Art>>,
    /// The source pictures as the GPU reads them (premultiplied, with mips).
    sources: std::sync::Arc<Sources>,
    /// The last composition the window drew (for `images`).
    cache: Option<Ready>,
    /// The composition being made on a worker, and what it is for.
    pending: Option<(Key, std::sync::mpsc::Receiver<Composed>)>,
    /// A key whose composition failed (a panic on the worker): not retried.
    failed: Option<Key>,
    /// A window size the cache is not for yet, and since when it has been asked for.
    settling: Option<([u32; 2], std::time::Instant)>,
    /// The last composition a still asked for (`still`), kept apart from the
    /// window's, so a shot at another size does not disturb it.
    still: Option<Ready>,
    /// Asked to redraw when a composition is ready.
    pub wake: Option<Wake>,
    /// Set when the frame is dropped: a composition still running for it
    /// stops (before it starts, and before the gloss mask).
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// One thread that decodes the frames the window asks for, keeping only
/// the latest request: a pick changed again before the thread gets to the
/// earlier one drops it, so decodes never pile up (one runs, one waits).
#[derive(Default)]
pub struct Lookups {
    shared: std::sync::Arc<(std::sync::Mutex<LookupSlot>, std::sync::Condvar)>,
    started: bool,
}

#[derive(Default)]
struct LookupSlot {
    next: Option<LookupRequest>,
    closed: bool,
}

struct LookupRequest {
    game: &'static romset::Game,
    pick: String,
    tx: std::sync::mpsc::Sender<Option<Frame>>,
    wake: Option<Wake>,
}

impl Lookups {
    /// Ask for `game`'s frame for `pick` in the bezel folder: the receiver
    /// gets it (or a disconnect if a later request replaced this one).
    /// Err: the thread could not be started.
    pub fn ask(
        &mut self,
        game: &'static romset::Game,
        pick: &str,
        wake: Option<Wake>,
    ) -> Result<std::sync::mpsc::Receiver<Option<Frame>>, ()> {
        let (tx, rx) = std::sync::mpsc::channel();
        if !self.started {
            let shared = self.shared.clone();
            std::thread::Builder::new()
                .name("bezel lookup".into())
                .spawn(move || Self::work(&shared))
                .map_err(|e| eprintln!("bezel: cannot start the lookup thread: {e}"))?;
            self.started = true;
        }
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).next = Some(LookupRequest { game, pick: pick.into(), tx, wake });
        cv.notify_one();
        Ok(rx)
    }

    fn work(shared: &(std::sync::Mutex<LookupSlot>, std::sync::Condvar)) {
        let (lock, cv) = shared;
        loop {
            let req = {
                let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(r) = slot.next.take() {
                        break r;
                    }
                    if slot.closed {
                        return;
                    }
                    slot = cv.wait(slot).unwrap_or_else(|e| e.into_inner());
                }
            };
            let _ = req.tx.send(lookup(&dir(), req.game, &req.pick));
            if let Some(wake) = req.wake {
                wake();
            }
        }
    }
}

impl Drop for Lookups {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        cv.notify_one();
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Key(Fit, [i32; 4], [i32; 4], [u32; 2], bool);

/// A composition kept: the bezel and its gloss mask, made together for one key.
struct Ready {
    key: Key,
    images: Images,
}

/// The frame composed for a window, with the gloss mask (when the frame has
/// one) composed with it, for the same size.
#[derive(Clone)]
pub struct Images {
    pub frame: Image,
    pub gloss: Option<Image>,
    /// The art has something in the picture's middle (beyond the glass's
    /// band), for the picture this was composed for: the surround pass then
    /// draws the whole window. Found on the worker.
    pub covers_middle: bool,
    /// The fill composed beside the frame, and the width of each side's
    /// space in pixels at the composed size (the wall the screen lights).
    pub fill: Fill,
    pub side: f32,
}

/// What a worker hands back.
struct Composed {
    frame: egui::ColorImage,
    gloss: Option<egui::ColorImage>,
    covers_middle: bool,
    fill: Fill,
    side: f32,
}

/// Whether `img` (premultiplied, for a window) has anything in the picture
/// `pic` beyond `band` pixels from its edge.
pub fn art_over_middle(img: &egui::ColorImage, pic: [u32; 4], band: u32) -> bool {
    let [w, h] = img.size;
    let (x0, y0) = ((pic[0] + band) as usize, (pic[1] + band) as usize);
    let x1 = ((pic[0] + pic[2]).saturating_sub(band) as usize).min(w);
    let y1 = ((pic[1] + pic[3]).saturating_sub(band) as usize).min(h);
    (y0..y1).any(|y| x0 < x1 && img.pixels[y * w + x0..y * w + x1].iter().any(|c| c.a() > 0))
}

/// Everything a composition reads, owned (or shared) so it can run on a thread.
struct Job {
    art: std::sync::Arc<Art>,
    gloss: Option<std::sync::Arc<Art>>,
    extras: std::sync::Arc<Extras>,
    fit: Fit,
    size: [u32; 2],
    aspect: f32,
    backdrop_too: bool,
    fill: Fill,
    top: f32,
    /// The picture in the window, and the side space (for `Images`).
    pic: [u32; 4],
    side: f32,
}

impl Job {
    fn run(&self) -> Composed {
        self.run_until(&std::sync::atomic::AtomicBool::new(false))
    }

    /// [`Job::run`], skipping the gloss mask once `stop` is set.
    fn run_until(&self, stop: &std::sync::atomic::AtomicBool) -> Composed {
        let [w, h] = self.size.map(|v| v as usize);
        let dress = Dress { fill: self.fill, extras: Some(&self.extras), top: self.top };
        let frame = compose_in(&self.art, self.fit, w, h, self.aspect, self.backdrop_too, &dress);
        // The mask is placed as the art is (a marquee moves both down); no
        // fills beside it, and no backdrop.
        let gloss = self.gloss.as_ref().filter(|_| !stop.load(std::sync::atomic::Ordering::Relaxed)).map(|m| {
            let dress = Dress { fill: Fill::Spill, extras: None, top: self.top };
            compose_in(m, self.fit, w, h, self.aspect, false, &dress)
        });
        let covers_middle = art_over_middle(&frame, self.pic, crate::surround_gpu::band(self.pic[3]));
        Composed { frame, gloss, covers_middle, fill: self.fill, side: self.side }
    }
}

/// A picture beside the frame: straight RGBA.
struct Pic {
    size: [usize; 2],
    rgba: Vec<u8>,
}

/// The side panels and the marquee, loaded beside the frame.
#[derive(Default)]
struct Extras {
    /// Left, right, with the file's edge that meets the frame.
    wings: [Option<(Pic, bool)>; 2],
    marquee: Option<Pic>,
}

/// Wings and the marquee are scaled down once to this on a side.
const EXTRA_SIDE: usize = 2048;

/// The picture shapes (width over height) a wing and a marquee may have: a
/// side panel is at most as wide as tall, a sign at most 12 times as wide as
/// tall. Anything else is refused, so a sliver cannot ask for a huge image.
const WING_SHAPE: [f32; 2] = [1.0 / 8.0, 1.0];
const MARQUEE_SHAPE: [f32; 2] = [1.0, 12.0];

fn load_pic(dir: &Path, name: &str, shape: [f32; 2]) -> Option<Pic> {
    let bytes = std::fs::read(dir.join(name)).map_err(|e| eprintln!("bezel: {name}: {e}")).ok()?;
    let pic = crate::art::decode_file(&bytes).map_err(|e| eprintln!("bezel: {name}: {e}")).ok()?;
    let ar = pic.size[0] as f32 / pic.size[1].max(1) as f32;
    if !(shape[0]..=shape[1]).contains(&ar) {
        eprintln!(
            "bezel: {name}: {}x{} is not a shape for this use (width over height {:.2} to {:.2})",
            pic.size[0], pic.size[1], shape[0], shape[1]
        );
        return None;
    }
    let k = (EXTRA_SIDE as f32 / pic.size[0].max(pic.size[1]) as f32).min(1.0);
    if k >= 1.0 {
        return Some(Pic { size: pic.size, rgba: pic.rgba });
    }
    let to = [(pic.size[0] as f32 * k).round().max(1.0) as usize, (pic.size[1] as f32 * k).round().max(1.0) as usize];
    Some(Pic { rgba: resample(&pic.rgba, pic.size, to), size: to })
}

impl Extras {
    /// Whatever the sidecar's `wing` and `marquee` lines name, whatever its
    /// `wide` says (the player's Wide fill may ask for Wings; `wide` only sets
    /// the Auto default). Each is scaled down once to a small size. A wing or
    /// marquee that cannot be read is logged and left out.
    fn load(dir: &Path, side: &Sidecar) -> Extras {
        let wings = [0, 1]
            .map(|i| side.wings[i].as_ref().and_then(|w| Some((load_pic(dir, &w.file, WING_SHAPE)?, w.inner_left))));
        Extras { wings, marquee: side.marquee.as_deref().and_then(|m| load_pic(dir, m, MARQUEE_SHAPE)) }
    }
}

/// The frame composed for a window: premultiplied RGBA, and a number that
/// changes whenever the pixels do (the surround pass uploads on change).
#[derive(Clone)]
pub struct Image {
    pub id: u64,
    pub pixels: std::sync::Arc<egui::ColorImage>,
}

impl Image {
    /// An image of pixels made elsewhere (the built-in strips), with its own id.
    pub fn fresh(pixels: std::sync::Arc<egui::ColorImage>) -> Image {
        let id = IMAGE_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Image { id, pixels }
    }
}

static IMAGE_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// How a frame is drawn in a window: the fit, and the picture's aspect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub aspect: f32,
    /// What fills the space beside the frame.
    pub fill: Fill,
    /// What does when `fill` is wings but the frame is below its limit.
    pub base: Fill,
    /// The picture was held to the stretch limit (the display is wider).
    pub capped: bool,
}

/// How a source picture's texels are laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TexFormat {
    /// Premultiplied RGBA.
    Rgba,
    /// Two channels: the gloss mask's luma times the art's alpha, and that alpha.
    Rg,
}

impl TexFormat {
    pub fn channels(self) -> usize {
        match self {
            TexFormat::Rgba => 4,
            TexFormat::Rg => 2,
        }
    }
}

/// One source picture for the GPU: premultiplied, level 0 first and each
/// level a box average of the one before (so a frame drawn much smaller than
/// its art does not shimmer).
pub struct Tex {
    pub size: [u32; 2],
    pub format: TexFormat,
    pub levels: Vec<Vec<u8>>,
}

impl Tex {
    /// `rgba` (straight, `size` pixels) premultiplied, with its mips.
    pub fn from_rgba(size: [usize; 2], rgba: &[u8]) -> Tex {
        let mut l0 = Vec::with_capacity(rgba.len());
        for p in rgba.as_chunks::<4>().0 {
            let a = p[3] as u32;
            l0.extend_from_slice(&[0, 1, 2].map(|i| ((p[i] as u32 * a + 127) / 255) as u8));
            l0.push(p[3]);
        }
        Tex::chain(size, TexFormat::Rgba, l0)
    }

    /// The gloss mask `mask` (straight RGBA the art's size: luma in the
    /// colour, the art's alpha) as luma times alpha, and alpha.
    fn from_gloss(size: [usize; 2], mask: &[u8]) -> Tex {
        let mut l0 = Vec::with_capacity(mask.len() / 2);
        for p in mask.as_chunks::<4>().0 {
            l0.extend_from_slice(&[((p[0] as u32 * p[3] as u32 + 127) / 255) as u8, p[3]]);
        }
        Tex::chain(size, TexFormat::Rg, l0)
    }

    pub fn chain(size: [usize; 2], format: TexFormat, l0: Vec<u8>) -> Tex {
        let ch = format.channels();
        let mut levels = vec![l0];
        let (mut w, mut h) = (size[0].max(1), size[1].max(1));
        while w > 1 || h > 1 {
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let src = levels.last().expect("a level");
            let mut next = Vec::with_capacity(nw * nh * ch);
            for y in 0..nh {
                let (y0, y1) = ((y * 2).min(h - 1), (y * 2 + 1).min(h - 1));
                for x in 0..nw {
                    let (x0, x1) = ((x * 2).min(w - 1), (x * 2 + 1).min(w - 1));
                    for c in 0..ch {
                        let at = |xx: usize, yy: usize| src[(yy * w + xx) * ch + c] as u32;
                        next.push(((at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1) + 2) / 4) as u8);
                    }
                }
            }
            levels.push(next);
            (w, h) = (nw, nh);
        }
        Tex { size: [size[0].max(1) as u32, size[1].max(1) as u32], format, levels }
    }
}

/// Everything a frame draws from, as the GPU reads it: uploaded once (by
/// `id`), at the sizes it was loaded at.
pub struct Sources {
    pub id: u64,
    pub art: Option<Tex>,
    pub gloss: Option<Tex>,
    /// Left, right, and whether the file's left edge is the one at the frame.
    pub wings: [Option<(Tex, bool)>; 2],
    pub marquee: Option<Tex>,
    /// How deep inside the window (art pixels from its nearest edge) the art
    /// has anything: the deepest pixel with alpha. The picture's middle is
    /// clear when this is under the glass's band.
    pub depth: f32,
}

static SOURCE_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Sources {
    fn of(art: &Art, extras: &Extras, gloss: Option<&Art>) -> Sources {
        let [aw, ah] = art.size;
        let win = art.win;
        let (x0, y0) = (win.x0.max(0.0) as usize, win.y0.max(0.0) as usize);
        let (x1, y1) = ((win.x1.max(0.0) as usize).min(aw), (win.y1.max(0.0) as usize).min(ah));
        let mut depth = 0usize;
        for y in y0..y1 {
            let dy = (y - y0).min(y1 - 1 - y);
            if dy < depth {
                continue;
            }
            for x in x0..x1 {
                if art.rgba[(y * aw + x) * 4 + 3] > 0 {
                    depth = depth.max((x - x0).min(x1 - 1 - x).min(dy) + 1);
                }
            }
        }
        Sources {
            id: SOURCE_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            art: Some(Tex::from_rgba(art.size, &art.rgba)),
            gloss: gloss.map(|g| Tex::from_gloss(g.size, &g.rgba)),
            wings: extras.wings.each_ref().map(|w| w.as_ref().map(|(p, l)| (Tex::from_rgba(p.size, &p.rgba), *l))),
            marquee: extras.marquee.as_ref().map(|m| Tex::from_rgba(m.size, &m.rgba)),
            depth: depth as f32,
        }
    }
}

/// What the surround pass needs to draw a frame in a window: the sources
/// (uploaded once) and the layout for this window's size, as the floats of
/// `FrameP` in `surround_frame.wgsl`.
#[derive(Clone)]
pub struct Draw {
    pub sources: std::sync::Arc<Sources>,
    pub params: std::sync::Arc<[f32; FRAME_F32]>,
    /// The art has something in the picture's middle beyond the glass's band:
    /// the surround pass then draws the whole window.
    pub middle: bool,
    /// The fill beside the frame, and each side's space in pixels (the wall
    /// the screen lights when the fill is dark).
    pub fill: Fill,
    pub side: f32,
    /// The gloss mask is drawn with the frame.
    pub gloss: bool,
}

impl Draw {
    /// The window columns and rows where one thing meets another (slice
    /// edges, the frame's rectangle, the side columns, the marquee), for the
    /// tests, which allow filtering differences within a pixel of them.
    #[cfg(test)]
    pub fn seams(&self) -> [Vec<f32>; 2] {
        let p = &self.params;
        let mut xs = vec![p[8], p[8] + p[10], p[12], p[13], p[14], p[15], p[60], p[60] + p[62], p[4], p[4] + p[6]];
        let mut ys = vec![p[9], p[9] + p[11], p[61] + p[63], p[5], p[5] + p[7]];
        ys.extend(&p[28..32]);
        for (j, start) in [P_TOP, P_MID, P_BOT].into_iter().enumerate() {
            xs.extend((0..p[64 + j] as usize).map(|i| p[start + i * 2]));
        }
        [xs, ys]
    }
}

/// Floats in the shader's `FrameP` block, and where its parts are.
pub const FRAME_F32: usize = 220;
/// Most columns in a row of slices' edges (the middle row has four).
pub const MAX_EDGES: usize = 36;
const P_TOP: usize = 68;
const P_MID: usize = P_TOP + MAX_EDGES * 2;
const P_BOT: usize = P_MID + 8;

/// The frame for `game`: the player's pick (a file name in `dir`, "" for
/// none), else the first usable file `files` finds. Files that cannot be
/// frames are logged and skipped.
pub fn lookup(dir: &Path, game: &romset::Game, pick: &str) -> Option<Frame> {
    let mut order: Vec<PathBuf> = Vec::new();
    if !pick.is_empty() && plain_name(pick) {
        let p = dir.join(pick);
        if p.is_file() {
            order.push(p);
        } else {
            eprintln!("bezel: {pick} is not in {}; using the automatic choice", dir.display());
        }
    }
    order.extend(files(dir, game));
    for p in order {
        match load_art(&p) {
            Ok((art, sidecar)) => {
                let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                eprintln!("bezel: {} uses {name}", game.id);
                let extras = Extras::load(p.parent().unwrap_or(Path::new(".")), &sidecar);
                let gloss = load_gloss(&p, &sidecar, &art);
                return Some(Frame::new(name, art, sidecar, extras, gloss));
            }
            Err(e) => eprintln!("bezel: skipped {e}"),
        }
    }
    None
}

impl Frame {
    fn new(name: String, art: Art, sidecar: Sidecar, extras: Extras, gloss: Option<Art>) -> Frame {
        let sources = Sources::of(&art, &extras, gloss.as_ref()).into();
        Frame {
            name,
            art: art.into(),
            sidecar,
            extras: extras.into(),
            gloss: gloss.map(Into::into),
            sources,
            cache: None,
            pending: None,
            failed: None,
            settling: None,
            still: None,
            wake: None,
            stop: Default::default(),
        }
    }
}

/// The sidecar's gloss mask beside the frame at `frame`, as an `Art` the
/// frame's size with the mask's luma in its colour and the art's alpha (so it
/// is composed like the art). Problems are logged and the mask is dropped.
fn load_gloss(frame: &Path, side: &Sidecar, art: &Art) -> Option<Art> {
    let name = side.gloss.as_ref()?;
    let path = frame.with_file_name(name);
    let bytes = std::fs::read(&path).map_err(|e| eprintln!("bezel: gloss {name}: {e}")).ok()?;
    let pic = crate::art::decode_file(&bytes).map_err(|e| eprintln!("bezel: gloss {name}: {e}")).ok()?;
    if pic.size[0] == 0 || pic.size[1] == 0 || pic.size[0] * pic.size[1] * 4 != pic.rgba.len() {
        return None;
    }
    // The art may have been scaled down once on loading: so is the mask.
    let rgba = if pic.size == art.size { pic.rgba } else { resample(&pic.rgba, pic.size, art.size) };
    let mut out = Vec::with_capacity(rgba.len());
    for (m, a) in rgba.as_chunks::<4>().0.iter().zip(art.rgba.as_chunks::<4>().0) {
        // The mask's luma where it is opaque (a see-through mask pixel is not glossy).
        let l = (0.299 * m[0] as f32 + 0.587 * m[1] as f32 + 0.114 * m[2] as f32) * (m[3] as f32 / 255.0);
        let l = l.round().clamp(0.0, 255.0) as u8;
        out.extend_from_slice(&[l, l, l, a[3]]);
    }
    Some(Art { size: art.size, rgba: out, win: art.win, avg: art.avg, keep: art.keep.clone() })
}

/// Whether `name` is one plain file name: a single normal path component,
/// no separators, drive prefix, `..` or root.
pub fn plain_name(name: &str) -> bool {
    let mut c = Path::new(name).components();
    matches!((c.next(), c.next()), (Some(std::path::Component::Normal(n)), None) if n == name)
        && !name.contains(['/', '\\', ':'])
}

/// Where the player's bezels live.
pub fn dir() -> PathBuf {
    crate::settings::data_dir().join("bezels")
}

/// The files the menu lists for `game`: those that apply and can be frames
/// by their type (a JPEG cannot).
pub fn listed(dir: &Path, game: &romset::Game) -> Vec<String> {
    files(dir, game)
        .iter()
        .filter(|p| !matches!(p.extension().and_then(|e| e.to_str()), Some("jpg" | "jpeg")))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect()
}

/// Where things go in a window of `w` x `h` pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The game picture: x, y, width, height.
    pub pic: [f32; 4],
    /// The frame's outer rectangle: x, y, width, height.
    pub fr: [f32; 4],
    /// Slice edges (art mode): x and y in the window, u and v in the art.
    pub x: [f32; 4],
    pub y: [f32; 4],
    pub u: [f32; 4],
    pub v: [f32; 4],
    /// Corner radius of the picture opening, in window pixels.
    pub rad: f32,
    /// The top and bottom bands' middle column split at the `keep` spans:
    /// inner edges (x in the window, u in the art) between x[1] and x[2].
    /// Empty: the column stretches evenly.
    pub bands: [Vec<[f32; 2]>; 2],
}

impl Layout {
    /// Row `j`'s column edges: x in the window and u in the art.
    pub fn columns(&self, j: usize) -> (Vec<f32>, Vec<f32>) {
        let inner: &[[f32; 2]] = match j {
            0 => &self.bands[0],
            2 => &self.bands[1],
            _ => &[],
        };
        let mut x = vec![self.x[0], self.x[1]];
        let mut u = vec![self.u[0], self.u[1]];
        for e in inner {
            x.push(e[0]);
            u.push(e[1]);
        }
        x.extend([self.x[2], self.x[3]]);
        u.extend([self.u[2], self.u[3]]);
        (x, u)
    }
}

/// The inner edges of a band's middle column that keep `spans` (art pixels)
/// at scale `s` and stretch the rest: the column runs from art `a` to `b`
/// and from window `x1` to `x2`. Empty when nothing to keep, or when the
/// gaps would be squeezed below a fifth of their size.
fn keep_edges(spans: &[[f32; 2]], a: f32, b: f32, x1: f32, x2: f32, s: f32, aw: f32) -> Vec<[f32; 2]> {
    let mut sp: Vec<[f32; 2]> = spans.iter().map(|p| [p[0].max(a), p[1].min(b)]).filter(|p| p[1] > p[0]).collect();
    sp.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut merged: Vec<[f32; 2]> = Vec::new();
    for p in sp {
        match merged.last_mut() {
            Some(m) if p[0] <= m[1] => m[1] = m[1].max(p[1]),
            _ => merged.push(p),
        }
    }
    let kept: f32 = merged.iter().map(|p| p[1] - p[0]).sum();
    let gaps = (b - a) - kept;
    if merged.is_empty() || gaps < 1.0 {
        return Vec::new();
    }
    let g = (x2 - x1 - kept * s) / gaps;
    if g < 0.2 * s {
        return Vec::new();
    }
    let (mut x, mut at) = (x1, a);
    let mut out = Vec::new();
    for p in merged {
        x += (p[0] - at) * g;
        out.push([x, p[0] / aw]);
        x += (p[1] - p[0]) * s;
        out.push([x, p[1] / aw]);
        at = p[1];
    }
    out
}

fn contain(a: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
    let (w, h) = (x1 - x0, y1 - y0);
    let ph = h.min(w / a);
    let pw = ph * a;
    [x0 + (w - pw) / 2.0, y0 + (h - ph) / 2.0, pw, ph]
}

/// The layout for `fit` and a picture of aspect `pa`.
pub fn layout(art: &Art, fit: Fit, w: f32, h: f32, pa: f32) -> Layout {
    let flat = [0.0, 0.0, 1.0, 1.0];
    if fit == Fit::Procedural {
        let m = (h * 0.055).max(8.0);
        let pic = contain(pa, m, m, w - m, h - m);
        let fr = [pic[0] - m, pic[1] - m, pic[2] + 2.0 * m, pic[3] + 2.0 * m];
        return Layout {
            pic,
            fr,
            x: [0.0; 4],
            y: [0.0; 4],
            u: flat,
            v: flat,
            rad: h * 0.016,
            bands: Default::default(),
        };
    }
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    let mut s0 = (w / aw).min(h / ah);
    if fit == Fit::Stretch {
        // Borders may shrink, to half at most, to keep the picture 72% of the height.
        let h_of = |s: f32| (h - (ah - f.y1 + f.y0) * s).min((w - (aw - f.x1 + f.x0) * s) / pa);
        let mut k = 1.0;
        while k > 0.5 && h_of(s0 * k) < 0.72 * h {
            k -= 0.02;
        }
        s0 *= k;
    }
    // The corner stays within half the window's shorter side, so the slices
    // keep their order.
    let fr_r = f.r.min((f.x1 - f.x0).min(f.y1 - f.y0) / 2.0);
    let r = fr_r * s0;
    let (l, rt, t, b) = (f.x0 * s0, (aw - f.x1) * s0, f.y0 * s0, (ah - f.y1) * s0);
    let u = [0.0, (f.x0 + fr_r) / aw, (f.x1 - fr_r) / aw, 1.0];
    let v = [0.0, (f.y0 + fr_r) / ah, (f.y1 - fr_r) / ah, 1.0];
    let (fr, win, pic);
    if fit == Fit::Stretch {
        let ph = (h - t - b).min((w - l - rt) / pa);
        let pw = ph * pa;
        let (ow, oh) = (pw + l + rt, ph + t + b);
        let (fx, fy) = ((w - ow) / 2.0, (h - oh) / 2.0);
        fr = [fx, fy, ow, oh];
        win = [fx + l, fy + t, fx + l + pw, fy + t + ph];
        pic = [win[0], win[1], pw, ph];
    } else {
        let (fw, fh) = (aw * s0, ah * s0);
        let (fx, fy) = ((w - fw) / 2.0, (h - fh) / 2.0);
        fr = [fx, fy, fw, fh];
        win = [fx + l, fy + t, fx + fw - rt, fy + fh - b];
        pic = contain(pa, win[0], win[1], win[2], win[3]);
    }
    let x = [fr[0], win[0] + r, win[2] - r, fr[0] + fr[2]];
    let y = [fr[1], win[1] + r, win[3] - r, fr[1] + fr[3]];
    let (a, b) = (u[1] * aw, u[2] * aw);
    let bands = art.keep.clone().map(|k| keep_edges(&k, a, b, x[1], x[2], s0, aw));
    Layout { pic, fr, x, y, u, v, rad: r, bands }
}

/// `layout` in the window below its top `top` pixels (a marquee's).
fn layout_top(art: &Art, fit: Fit, w: f32, h: f32, pa: f32, top: f32) -> Layout {
    let mut l = layout(art, fit, w, h - top, pa);
    l.pic[1] += top;
    l.fr[1] += top;
    l.y = l.y.map(|v| v + top);
    l
}

#[cfg(test)]
pub fn picture(art: &Art, fit: Fit, w: u32, h: u32, pa: f32) -> [u32; 4] {
    picture_top(art, fit, w, h, pa, 0.0)
}

/// The picture rectangle in whole pixels (x, y, width, height).
fn picture_top(art: &Art, fit: Fit, w: u32, h: u32, pa: f32, top: f32) -> [u32; 4] {
    let l = layout_top(art, fit, w as f32, h as f32, pa, top);
    let ph = l.pic[3].round().max(1.0) as u32;
    let pw = (ph as f32 * pa).round() as u32;
    let cx = l.pic[0] + l.pic[2] / 2.0;
    let x = (cx - pw as f32 / 2.0).round().max(0.0) as u32;
    [x, l.pic[1].round() as u32, pw, ph]
}

/// Signed distance to a rounded rectangle (centre c, half size hs, radius r).
fn sd_round(px: f32, py: f32, c: (f32, f32), hs: (f32, f32), r: f32) -> f32 {
    let (qx, qy) = ((px - c.0).abs() - hs.0 + r, (py - c.1).abs() - hs.1 + r);
    (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
}

fn smooth(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// A plain frame, `fr` big, its opening `pic` (both window pixels): rounded
/// border in the art's colour, a lit inner edge. Straight RGBA.
fn plain_frame(fr: [f32; 4], pic: [f32; 4], rad: f32, avg: [f32; 3]) -> (usize, usize, Vec<u8>) {
    let (w, h) = (fr[2].round() as usize, fr[3].round() as usize);
    let base = avg.map(|c| c * 0.55);
    let hole = (pic[0] - fr[0] + pic[2] / 2.0, pic[1] - fr[1] + pic[3] / 2.0);
    let outer_r = rad + (pic[0] - fr[0]) * 0.7;
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d_in = sd_round(fx, fy, hole, (pic[2] / 2.0, pic[3] / 2.0), rad);
            let d_out = sd_round(fx, fy, (w as f32 / 2.0, h as f32 / 2.0), (w as f32 / 2.0, h as f32 / 2.0), outer_r);
            let a = smooth(-d_in) * smooth(d_out);
            // A soft top-to-bottom shade, a lit line at the opening and a dark rim outside.
            let shade = 1.15 - 0.3 * (fy / h as f32);
            let lit = (1.0 - (d_in / 3.0).abs()).clamp(0.0, 1.0) * 0.5;
            let rim = (1.0 - (-d_out / 2.5).clamp(0.0, 1.0)) * 0.6;
            let c = base.map(|b| ((b * shade + 255.0 * lit * 0.35) * (1.0 - rim) + 6.0).clamp(0.0, 255.0));
            px.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8]);
        }
    }
    (w, h, px)
}

/// The window's backdrop, premultiplied RGBA, written into the columns
/// `cols` of `px` (`w` x `h`): dark and soft, tinted by the art, the
/// picture rectangle cut out.
fn backdrop_cols(px: &mut [u8], w: usize, h: usize, pic: [f32; 4], avg: [f32; 3], cols: std::ops::Range<usize>) {
    let tint = avg.map(|c| 6.0 + c * 0.07);
    for y in 0..h {
        for x in cols.clone() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((fx - w as f32 / 2.0) / (w as f32 / 2.0), (fy - h as f32 / 2.0) / (h as f32 / 2.0));
            let k = (1.0 - 0.55 * (dx * dx * 0.6 + dy * dy * 0.9)).clamp(0.25, 1.0);
            let inside = fx > pic[0] && fx < pic[0] + pic[2] && fy > pic[1] && fy < pic[1] + pic[3];
            let c = tint.map(|t| (t * k * 1.6) as u8);
            let o = (y * w + x) * 4;
            px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], if inside { 0 } else { 255 }]);
        }
    }
}

/// The whole window's backdrop (test reference for `backdrop_cols`).
#[cfg(test)]
fn backdrop(w: usize, h: usize, pic: [f32; 4], avg: [f32; 3]) -> Vec<u8> {
    let mut px = vec![0; w * h * 4];
    backdrop_cols(&mut px, w, h, pic, avg, 0..w);
    px
}

/// One row of premultiplied floats laid over `out` at (`x0`, `y`), clipped.
fn over_row(out: &mut [u8], w: usize, h: usize, row: &[f32], x0: isize, y: isize) {
    if y < 0 || y >= h as isize {
        return;
    }
    let dw = row.len() / 4;
    let (lo, hi) = ((-x0).clamp(0, dw as isize) as usize, (w as isize - x0).clamp(0, dw as isize) as usize);
    for lx in lo..hi {
        let x = (x0 + lx as isize) as usize;
        let s = &row[lx * 4..lx * 4 + 4];
        let o = &mut out[(y as usize * w + x) * 4..(y as usize * w + x) * 4 + 4];
        let k = 1.0 - s[3];
        for c in 0..4 {
            o[c] = (s[c] * 255.0 + o[c] as f32 * k).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// The source rectangle `r` of `src` (`sw` wide) scaled to `dw` x `dh` and
/// laid over `out` at (`x0`, `y0`), a row at a time: no buffer of the whole
/// slice (a slice of a 4K window is megapixels of floats).
#[allow(clippy::too_many_arguments)]
fn over_slice(
    out: &mut [u8],
    w: usize,
    h: usize,
    src: &[u8],
    sw: usize,
    r: [usize; 4],
    [dw, dh]: [usize; 2],
    x0: isize,
    y0: isize,
) {
    let mut ly = 0isize;
    resample_rows(src, sw, r, [dw, dh], |row| {
        over_row(out, w, h, row, x0, y0 + ly);
        ly += 1;
    });
}

/// `plain` (straight RGBA, `fw` x `fh`) laid over `out` at (`x0`, `y0`).
#[allow(clippy::too_many_arguments)]
fn over_plain(out: &mut [u8], w: usize, h: usize, plain: &[u8], fw: usize, x0: isize, y0: isize) {
    let mut row = vec![0.0f32; fw * 4];
    for (ly, src) in plain.chunks_exact(fw * 4).enumerate() {
        for (d, p) in row.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
            let a = p[3] as f32 / 255.0;
            d.copy_from_slice(&[p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]);
        }
        over_row(out, w, h, &row, x0, y0 + ly as isize);
    }
}

/// Whether every pixel of the rectangle `r` (x0, y0, x1, y1) is fully clear.
fn clear_rect(rgba: &[u8], w: usize, r: [usize; 4]) -> bool {
    (r[1]..r[3]).all(|y| rgba[(y * w + r[0]) * 4..(y * w + r[2]) * 4].as_chunks::<4>().0.iter().all(|p| p[3] == 0))
}

/// The whole window's bezel as one premultiplied RGBA image: backdrop (with
/// `backdrop_too`: the surround's spill takes its place without), then the
/// frame over it (the picture's opening stays clear).
#[cfg(test)]
pub fn compose(art: &Art, fit: Fit, w: usize, h: usize, pa: f32, backdrop_too: bool) -> egui::ColorImage {
    compose_in(art, fit, w, h, pa, backdrop_too, &Dress { fill: Fill::Spill, extras: None, top: 0.0 })
}

/// What goes beside the frame when it is composed.
struct Dress<'a> {
    fill: Fill,
    extras: Option<&'a Extras>,
    /// Pixels reserved above the frame for the marquee.
    top: f32,
}

/// `px` (premultiplied, `w` x `h`) at (x, y): `c` (premultiplied floats 0..=1)
/// over it.
fn put(px: &mut [u8], w: usize, x: usize, y: usize, c: [f32; 4]) {
    let o = &mut px[(y * w + x) * 4..(y * w + x) * 4 + 4];
    let k = 1.0 - c[3];
    for i in 0..4 {
        o[i] = (c[i] * 255.0 + o[i] as f32 * k).round().clamp(0.0, 255.0) as u8;
    }
}

/// Side panels: one copy of the picture scaled to the window's height, its
/// edge against the frame; a soft shadow where the frame meets it. Its outer
/// part fades into what is under it (the dark fill, laid first by the
/// caller) over `WING_FADE` of its width; beyond it the side is that dark
/// fill. A side narrower than the panel shows the inner part, unfaded.
fn paint_wings(px: &mut [u8], w: usize, h: usize, fr: [f32; 4], extras: &Extras) {
    let seam = [fr[0].round().max(0.0) as usize, (fr[0] + fr[2]).round().min(w as f32) as usize];
    let shadow = (w as f32 * 0.025).max(1.0);
    for (side, wing) in extras.wings.iter().enumerate() {
        let Some((pic, inner_left)) = wing else { continue };
        let space = if side == 0 { seam[0] } else { w - seam[1] };
        if space < 2 {
            continue;
        }
        let ww = ((pic.size[0] as f32 * h as f32 / pic.size[1] as f32).round() as usize).max(1);
        // Only the columns that are drawn: a space narrower than the panel
        // shows just its inner part.
        let need = ww.min(space);
        let take = ((need as f32 * pic.size[0] as f32 / ww as f32).ceil() as usize).clamp(1, pic.size[0]);
        let src =
            if *inner_left { [0, 0, take, pic.size[1]] } else { [pic.size[0] - take, 0, pic.size[0], pic.size[1]] };
        let scaled = resample_rect(&pic.rgba, pic.size[0], src, [need, h]);
        for y in 0..h {
            for j in 0..need {
                let col = if *inner_left { j } else { need - 1 - j };
                let t = (1.0 - j as f32 / shadow).clamp(0.0, 1.0);
                let k = 1.0 - 0.6 * t * t;
                // The fade is for a whole panel; a cropped one ends at the window.
                let f = if need < ww { 1.0 } else { wing_fade(j as f32 / ww as f32) };
                let k = k * f;
                let s = &scaled[(y * need + col) * 4..(y * need + col) * 4 + 4];
                let x = if side == 0 { seam[0] - 1 - j } else { seam[1] + j };
                // (Premultiplied: scaling all four fades it toward what is under it.)
                put(px, w, x, y, [s[0] * k, s[1] * k, s[2] * k, s[3] * f]);
            }
        }
    }
}

/// The share of a wing's width, from the frame, where it starts to fade.
const WING_FADE_FROM: f32 = 0.65;

/// How much of a wing is kept `t` (0 at the frame, 1 at its outer edge) of
/// the way out: all of it up to `WING_FADE_FROM`, then a smooth ramp to none.
fn wing_fade(t: f32) -> f32 {
    let u = ((t - WING_FADE_FROM) / (1.0 - WING_FADE_FROM)).clamp(0.0, 1.0);
    1.0 - u * u * (3.0 - 2.0 * u)
}

fn compose_in(art: &Art, fit: Fit, w: usize, h: usize, pa: f32, backdrop_too: bool, dress: &Dress) -> egui::ColorImage {
    if w < MIN_SIDE as usize || h < MIN_SIDE as usize {
        return egui::ColorImage::filled([w, h], egui::Color32::TRANSPARENT);
    }
    let l = layout_top(art, fit, w as f32, h as f32, pa, dress.top);
    let pic = picture_top(art, fit, w as u32, h as u32, pa, dress.top).map(|v| v as f32);
    let mut px = vec![0u8; w * h * 4];
    if backdrop_too {
        backdrop_cols(&mut px, w, h, pic, art.avg, 0..w);
    }
    // The frame's left and right edges, kept inside the window and in order
    // (a frame wider than a small window would otherwise cut past its ends).
    let side_l = (l.fr[0].round().max(0.0) as usize).min(w);
    let side_r = ((l.fr[0] + l.fr[2]).round().max(0.0) as usize).clamp(side_l, w);
    if dress.fill == Fill::Dark && !backdrop_too {
        // Explicitly dark beside the frame, though the spill is on: only
        // those columns are made.
        backdrop_cols(&mut px, w, h, pic, art.avg, 0..side_l);
        backdrop_cols(&mut px, w, h, pic, art.avg, side_r..w);
    }
    if let (Fill::Wings, Some(e)) = (dress.fill, dress.extras) {
        // The dark fill under each wing and beyond it (a side with no wing is left as it is).
        if !backdrop_too {
            for (side, wing) in e.wings.iter().enumerate() {
                if wing.is_some() {
                    let cols = if side == 0 { 0..side_l } else { side_r..w };
                    backdrop_cols(&mut px, w, h, pic, art.avg, cols);
                }
            }
        }
        paint_wings(&mut px, w, h, l.fr, e);
    }
    if fit == Fit::Procedural {
        let (fw, _fh, plain) = plain_frame(l.fr, pic, l.rad, art.avg);
        over_plain(&mut px, w, h, &plain, fw, l.fr[0].round() as isize, l.fr[1].round() as isize);
    } else {
        let [aw, ah] = art.size;
        let v = l.v.map(|t| ((t * ah as f32).round() as usize).min(ah));
        let ys = l.y.map(|t| t.round() as isize);
        for j in 0..3 {
            let (cx, cu) = l.columns(j);
            let u: Vec<usize> = cu.iter().map(|t| ((t * aw as f32).round() as usize).min(aw)).collect();
            let xs: Vec<isize> = cx.iter().map(|t| t.round() as isize).collect();
            for i in 0..xs.len() - 1 {
                let (dw, dh) = ((xs[i + 1] - xs[i]).max(0) as usize, (ys[j + 1] - ys[j]).max(0) as usize);
                if dw == 0 || dh == 0 || u[i + 1] <= u[i] || v[j + 1] <= v[j] {
                    continue;
                }
                let src = [u[i], v[j], u[i + 1], v[j + 1]];
                // The picture's opening is clear: nothing to scale or draw.
                if (i, j) == (1, 1) && clear_rect(&art.rgba, aw, src) {
                    continue;
                }
                over_slice(&mut px, w, h, &art.rgba, aw, src, [dw, dh], xs[i], ys[j]);
            }
        }
    }
    if !backdrop_too {
        // The spill is behind: the frame's edges fade into it. A fill that
        // covers the sides keeps them hard, and the top and bottom still fade.
        let sides = dress.fill == Fill::Spill;
        feather(&mut px, w, h, l.fr, [l.pic[0] - l.fr[0], l.pic[1] - l.fr[1]], sides);
    }
    if dress.fill == Fill::Wings {
        // The marquee sits above the frame, centred on it.
        if let Some(m) = dress.extras.and_then(|e| e.marquee.as_ref()).filter(|_| dress.top >= 1.0) {
            let mh = dress.top.round() as usize;
            let mw = ((m.size[0] as f32 * mh as f32 / m.size[1] as f32).round() as usize).max(1);
            let x0 = (l.fr[0] + l.fr[2] / 2.0 - mw as f32 / 2.0).round() as isize;
            over_slice(&mut px, w, h, &m.rgba, m.size[0], [0, 0, m.size[0], m.size[1]], [mw, mh], x0, 0);
        }
    }
    egui::ColorImage::from_rgba_premultiplied([w, h], &px)
}

/// Fade the frame's outer edges into what is behind it (the spill): over 3%
/// of the window's width, but at most 40% of the border there, on each edge
/// that lies inside the window. `px` is premultiplied, so fading scales all
/// four channels. `border`: the frame's left and top border widths. Without
/// `sides` the left and right edges are left alone (a fill covers them), and
/// the top and bottom fade only across the frame's own width.
fn feather(px: &mut [u8], w: usize, h: usize, fr: [f32; 4], border: [f32; 2], sides: bool) {
    let fw = (w as f32 * 0.03).max(1.0);
    let (bx, by) = ((border[0].max(0.0) * 0.4).min(fw), (border[1].max(0.0) * 0.4).min(fw));
    let (x0, x1, y0, y1) = (fr[0], fr[0] + fr[2], fr[1], fr[1] + fr[3]);
    let edge = |d: f32, f: f32, inside: bool| {
        if inside && f >= 1.0 {
            let t = (d / f).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        } else {
            1.0
        }
    };
    let (lx, rx) = (sides && x0 > 1.0, sides && x1 < w as f32 - 1.0);
    let (ty, by_edge) = (y0 > 1.0, y1 < h as f32 - 1.0);
    if !(lx || rx || ty || by_edge) {
        return;
    }
    // Only the bands the fades reach are visited (the rest is 1): the
    // frame's rows and columns, and in them a band along each edge. What
    // lies outside the frame is not touched (the spill's side is clear).
    let lim = |v: f32, max: usize| (v.max(0.0) as usize).min(max);
    let (xa, xb) = (lim(x0.floor(), w), lim(x1.ceil(), w));
    let (ya, yb) = (lim(y0.floor(), h), lim(y1.ceil(), h));
    let (left_end, right_start) = (lim((x0 + bx).ceil() + 1.0, w), lim((x1 - bx).floor() - 1.0, w));
    for y in ya..yb {
        let fy = edge(y as f32 + 0.5 - y0, by, ty).min(edge(y1 - y as f32 - 0.5, by, by_edge));
        let columns = |r: std::ops::Range<usize>, px: &mut [u8]| {
            for x in r {
                if !sides && (x as f32 + 0.5 < x0 || x as f32 + 0.5 > x1) {
                    continue;
                }
                let k = edge(x as f32 + 0.5 - x0, bx, lx).min(edge(x1 - x as f32 - 0.5, bx, rx)).min(fy);
                if k < 1.0 {
                    let o = (y * w + x) * 4;
                    px[o..o + 4].iter_mut().for_each(|c| *c = (*c as f32 * k).round() as u8);
                }
            }
        };
        if fy < 1.0 {
            columns(xa..xb, px);
        } else {
            columns(xa..left_end.clamp(xa, xb), px);
            columns(right_start.clamp(xa, xb).max(left_end.clamp(xa, xb))..xb, px);
        }
    }
}

impl Frame {
    /// How the frame is drawn for a picture of aspect `pa`: as authored
    /// where the picture has the window's shape, else by `wide` (and the
    /// frame's own `stretch = no`). A stretched picture is at most
    /// `STRETCH_LIMIT` times wider than the art's window; the space beyond
    /// is the fill's. None: no frame (Hide).
    #[cfg(test)]
    pub fn plan(&self, wide: Wide, pa: f32, surround: crate::surround::Mode) -> Option<Plan> {
        self.plan_fill(wide, pa, surround, None)
    }

    /// `plan` with the player's "Wide fill" choice (`bezel_fill`; None is
    /// Auto: the sidecar's `wide`, else the default).
    pub fn plan_fill(
        &self,
        wide: Wide,
        pa: f32,
        surround: crate::surround::Mode,
        choice: Option<Fill>,
    ) -> Option<Plan> {
        let fit = if (pa / self.art.win.aspect() - 1.0).abs() < 0.04 {
            Fit::Made
        } else {
            match wide {
                Wide::Stretch if self.sidecar.stretch => Fit::Stretch,
                Wide::Stretch | Wide::Frame => Fit::Procedural,
                Wide::Hide => return None,
            }
        };
        let aspect = if fit == Fit::Stretch { pa.min(self.art.win.aspect() * STRETCH_LIMIT) } else { pa };
        let base = if surround.spill() { Fill::Spill } else { Fill::Dark };
        Some(Plan { fit, aspect, fill: self.fill_for(surround, choice), base, capped: aspect < pa - 1e-3 })
    }

    /// What fills the space beside the frame: the sidecar's `wide`, else
    /// spill with the surround's Spill or Both, else dark. Wings without a
    /// loaded picture count as unset.
    #[cfg(test)]
    pub fn fill(&self, surround: crate::surround::Mode) -> Fill {
        self.fill_for(surround, None)
    }

    /// A wing is loaded (the "Wide fill" row offers Wings only then).
    pub fn has_wings(&self) -> bool {
        self.extras.wings.iter().any(|w| w.is_some())
    }

    /// `fill` under the player's choice, which beats the sidecar's `wide`;
    /// Wings with none loaded counts as Auto.
    pub fn fill_for(&self, surround: crate::surround::Mode, choice: Option<Fill>) -> Fill {
        let has_wings = self.has_wings();
        let wanted = choice.filter(|c| *c != Fill::Wings || has_wings).or(self.sidecar.wide);
        match wanted {
            Some(Fill::Wings) if has_wings => Fill::Wings,
            Some(f) if f != Fill::Wings => f,
            _ if surround.spill() => Fill::Spill,
            _ => Fill::Dark,
        }
    }

    /// The fill in effect in a `w` x `h` window: wings (and the marquee) only
    /// once the picture has been held to the stretch limit, or the frame
    /// leaves a fifth of the width on each side; else the plan's base fill.
    fn fill_in(&self, plan: Plan, w: u32, h: u32) -> Fill {
        if plan.fill != Fill::Wings {
            return plan.fill;
        }
        let room = layout(&self.art, plan.fit, w as f32, h as f32, plan.aspect).fr[0] >= w as f32 * 0.2;
        if plan.capped || room {
            Fill::Wings
        } else {
            plan.base
        }
    }

    /// Pixels reserved above the frame for the marquee: only with wings
    /// in effect, at most 12% of the height and a size that keeps the sign
    /// well inside the frame's width.
    fn top(&self, plan: Plan, w: u32, h: u32) -> f32 {
        let Some(m) = self.extras.marquee.as_ref().filter(|_| self.fill_in(plan, w, h) == Fill::Wings) else {
            return 0.0;
        };
        let l = layout(&self.art, plan.fit, w as f32, h as f32, plan.aspect);
        let ar = m.size[0] as f32 / m.size[1] as f32;
        (h as f32 * 0.12).min(l.fr[2] * 0.6 / ar).floor()
    }

    fn layout(&self, plan: Plan, w: u32, h: u32) -> Layout {
        layout_top(&self.art, plan.fit, w as f32, h as f32, plan.aspect, self.top(plan, w, h))
    }

    /// The width of the space on each side of the frame, in pixels.
    pub fn side_space(&self, plan: Plan, w: u32, h: u32) -> f32 {
        self.layout(plan, w, h).fr[0].max(0.0)
    }

    pub fn picture(&self, plan: Plan, w: u32, h: u32) -> [u32; 4] {
        picture_top(&self.art, plan.fit, w, h, plan.aspect, self.top(plan, w, h))
    }

    /// What the surround pass draws for a `w` x `h` window, from the frame's
    /// sources and this size's layout: the same picture `compose_in` makes,
    /// done by the shader. None for a window too small for a frame, or a
    /// layout that is not finite (a hostile sidecar). `backdrop_too`: with its
    /// dark backdrop all over (the spill replaces that otherwise).
    pub fn draw(&self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Option<Draw> {
        if w < MIN_SIDE || h < MIN_SIDE {
            return None;
        }
        let (wf, hf) = (w as f32, h as f32);
        let fill = self.fill_in(plan, w, h);
        let top = self.top(plan, w, h);
        let l = layout_top(&self.art, plan.fit, wf, hf, plan.aspect, top);
        let pic = picture_top(&self.art, plan.fit, w, h, plan.aspect, top).map(|v| v as f32);
        let bands = l.bands.iter().flatten().flatten();
        let all = [&l.pic, &l.fr, &l.x, &l.y, &l.u, &l.v].into_iter().flatten().chain(bands).chain([&l.rad]);
        if !all.clone().all(|v| v.is_finite() && v.abs() < 1.0e7) {
            return None;
        }
        let mut p = [0.0f32; FRAME_F32];
        let src = &self.sources;
        let art = &self.art;
        let procedural = plan.fit == Fit::Procedural;
        let gloss = !procedural && src.gloss.is_some();
        // What is under the frame: the backdrop all over, or the columns beside it.
        let side_l = (l.fr[0].round().max(0.0) as usize).min(w as usize);
        let side_r = ((l.fr[0] + l.fr[2]).round().max(0.0) as usize).clamp(side_l, w as usize);
        let seam = [l.fr[0].round().max(0.0) as usize, (l.fr[0] + l.fr[2]).round().min(wf) as usize];
        let mut back = 0u32;
        if backdrop_too {
            back = 4;
        } else if fill == Fill::Dark {
            back = 3;
        } else if fill == Fill::Wings {
            back = (src.wings[0].is_some() as u32) | (src.wings[1].is_some() as u32) << 1;
        }
        // The wings: for each side, the share of a panel drawn and how it is scaled.
        let mut wing_bits = 0u32;
        let shadow = (wf * 0.025).max(1.0);
        let (mut need, mut ww_of, mut kx) = ([0.0f32; 2], [1.0f32; 2], [1.0f32; 2]);
        if fill == Fill::Wings {
            for (side, wing) in src.wings.iter().enumerate() {
                let Some((tex, inner_left)) = wing else { continue };
                let space = if side == 0 { seam[0] } else { (w as usize).saturating_sub(seam[1]) };
                if space < 2 {
                    continue;
                }
                let (tw, th) = (tex.size[0] as f32, tex.size[1] as f32);
                let ww = ((tw * hf / th).round() as usize).max(1);
                let n = ww.min(space);
                let take = ((n as f32 * tw / ww as f32).ceil() as usize).clamp(1, tex.size[0] as usize);
                wing_bits |= 1 << side;
                need[side] = n as f32;
                ww_of[side] = ww as f32;
                kx[side] = take as f32 / n as f32;
                let at = [44, 48][side];
                p[at..at + 4].copy_from_slice(&[tw, th, kx[side], *inner_left as u8 as f32]);
            }
        }
        // The marquee above the frame, centred on it.
        let mut marquee = false;
        if let (Fill::Wings, Some(m), true) = (fill, src.marquee.as_ref(), top >= 1.0) {
            let mh = top.round();
            let mw = ((m.size[0] as f32 * mh / m.size[1] as f32).round()).max(1.0);
            p[60..64].copy_from_slice(&[(l.fr[0] + l.fr[2] / 2.0 - mw / 2.0).round(), 0.0, mw, mh]);
            marquee = true;
        }
        // The frame's feathered edges (with the spill behind, not the backdrop).
        let feathered = !backdrop_too;
        let sides = fill == Fill::Spill;
        let fw = (wf * 0.03).max(1.0);
        let border = [l.pic[0] - l.fr[0], l.pic[1] - l.fr[1]];
        let (x1, y1) = (l.fr[0] + l.fr[2], l.fr[1] + l.fr[3]);
        let flags = gloss as u32 | (marquee as u32) << 1 | (feathered as u32) << 2 | (sides as u32) << 3;
        p[0..4].copy_from_slice(&[if procedural { 2.0 } else { 1.0 }, back as f32, wing_bits as f32, flags as f32]);
        p[4..8].copy_from_slice(&pic);
        p[8..12].copy_from_slice(&l.fr);
        p[12..16].copy_from_slice(&[side_l as f32, side_r as f32, seam[0] as f32, seam[1] as f32]);
        let tint = art.avg.map(|c| 6.0 + c * 0.07);
        p[16..20].copy_from_slice(&[tint[0], tint[1], tint[2], l.rad]);
        let outer_r = l.rad + (pic[0] - l.fr[0]) * 0.7;
        let base = art.avg.map(|c| c * 0.55);
        p[20..24].copy_from_slice(&[base[0], base[1], base[2], outer_r]);
        p[24..28].copy_from_slice(&[l.fr[0].round(), l.fr[1].round(), l.fr[2].round(), l.fr[3].round()]);
        p[36..40].copy_from_slice(&[(border[0].max(0.0) * 0.4).min(fw), (border[1].max(0.0) * 0.4).min(fw), fw, 0.0]);
        let on = |b: bool| b as u8 as f32;
        p[40..44].copy_from_slice(&[
            on(sides && l.fr[0] > 1.0),
            on(sides && x1 < wf - 1.0),
            on(l.fr[1] > 1.0),
            on(y1 < hf - 1.0),
        ]);
        p[52..56].copy_from_slice(&[shadow, need[0], need[1], 0.0]);
        p[56..60].copy_from_slice(&[ww_of[0], ww_of[1], 0.0, 0.0]);
        if !procedural {
            let [aw, ah] = art.size.map(|v| v as f32);
            let at = |t: f32, size: f32| t.round().clamp(0.0, size);
            p[28..32].copy_from_slice(&l.y.map(|t| t.round()));
            p[32..36].copy_from_slice(&l.v.map(|t| at(t * ah, ah)));
            let mut n = [0usize; 3];
            for (j, start) in [P_TOP, P_MID, P_BOT].into_iter().enumerate() {
                let (cx, cu) = l.columns(j);
                if cx.len() > MAX_EDGES {
                    return None;
                }
                n[j] = cx.len();
                for (i, (x, u)) in cx.iter().zip(&cu).enumerate() {
                    p[start + i * 2] = x.round();
                    p[start + i * 2 + 1] = at(u * aw, aw);
                }
            }
            p[64..67].copy_from_slice(&n.map(|v| v as f32));
        }
        // The art over the picture's middle: its deepest alpha against the glass's band.
        let [aw, ah] = art.size.map(|v| v.max(1) as f32);
        let win = art.win;
        let scale = (l.fr[2] / aw)
            .max(l.fr[3] / ah)
            .max(pic[2] / (win.x1 - win.x0).max(1.0))
            .max(pic[3] / (win.y1 - win.y0).max(1.0));
        let middle = !procedural && src.depth * scale >= crate::surround_gpu::band(pic[3] as u32) as f32;
        let side = if matches!(fill, Fill::Dark | Fill::Wings) { l.fr[0].max(0.0) } else { 0.0 };
        Some(Draw { sources: self.sources.clone(), params: std::sync::Arc::new(p), middle, fill, side, gloss })
    }

    fn key(&self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Key {
        let pic = self.picture(plan, w, h).map(|v| v as i32);
        let top = self.top(plan, w, h);
        Key(
            plan.fit,
            pic,
            [(plan.aspect * 1000.0) as i32, self.fill_in(plan, w, h) as i32, top as i32, 0],
            [w, h],
            backdrop_too,
        )
    }

    fn job(&self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Job {
        Job {
            art: self.art.clone(),
            // (A plain generated frame has no art for the mask to follow.)
            gloss: self.gloss.clone().filter(|_| plan.fit != Fit::Procedural),
            extras: self.extras.clone(),
            fit: plan.fit,
            size: [w, h],
            aspect: plan.aspect,
            backdrop_too,
            fill: self.fill_in(plan, w, h),
            top: self.top(plan, w, h),
            pic: self.picture(plan, w, h),
            side: self.side_space(plan, w, h),
        }
    }

    fn ready(key: Key, done: Composed) -> Ready {
        let frame = Image::fresh(std::sync::Arc::new(done.frame));
        let gloss = done.gloss.map(|g| Image::fresh(std::sync::Arc::new(g)));
        let (covers_middle, fill, side) = (done.covers_middle, done.fill, done.side);
        Ready { key, images: Images { frame, gloss, covers_middle, fill, side } }
    }

    /// The bezel for a window of `w` x `h` pixels, and its gloss mask, for
    /// drawing now. They are composed on a worker thread, together, for one
    /// key (the exact picture, fit, fill and window size), and kept until
    /// that changes; until a new one is ready the last one is returned (None
    /// before the first: the first few frames of a game have no frame).
    /// While a window is being resized the last one is kept until the size
    /// has held for `RESIZE_SETTLE`. `backdrop_too`: with its dark backdrop
    /// (the spill replaces that in the surround's Both). The images carry
    /// their own size (`pixels.size`), which is the window's when they are
    /// for it and the earlier one's while a new one is made.
    pub fn images(&mut self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Option<Images> {
        if w < MIN_SIDE || h < MIN_SIDE {
            return None;
        }
        let key = self.key(plan, w, h, backdrop_too);
        // A finished composition: kept if it is the one asked for now.
        if let Some((k, rx)) = self.pending.take() {
            match rx.try_recv() {
                Ok(done) if k == key => self.cache = Some(Self::ready(k, done)),
                Ok(_) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => self.pending = Some((k, rx)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.failed = Some(k),
            }
        }
        if self.cache.as_ref().is_some_and(|c| c.key == key) {
            self.settling = None;
            return self.cache.as_ref().map(|c| c.images.clone());
        }
        let stale = self.cache.as_ref().map(|c| c.images.clone());
        if self.pending.is_some() || self.failed.as_ref() == Some(&key) {
            return stale;
        }
        if self.cache.as_ref().is_some_and(|c| c.key.3 != key.3) {
            // The window is being resized: keep the last frame (the surround
            // pass scales it to the window) until the size has held a moment.
            let now = std::time::Instant::now();
            let since = match self.settling {
                Some((s, t)) if s == key.3 => t,
                _ => {
                    self.settling = Some((key.3, now));
                    now
                }
            };
            if now.duration_since(since) < RESIZE_SETTLE {
                return stale;
            }
        }
        self.settling = None;
        let job = self.job(plan, w, h, backdrop_too);
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        let stop = self.stop.clone();
        let spawned = std::thread::Builder::new().name("bezel compose".into()).spawn(move || {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            let t = std::time::Instant::now();
            let done = job.run_until(&stop);
            eprintln!("bezel: composed {}x{} in {:.0} ms", job.size[0], job.size[1], t.elapsed().as_secs_f64() * 1e3);
            let _ = tx.send(done);
            if let Some(wake) = wake {
                wake();
            }
        });
        match spawned {
            Ok(_) => self.pending = Some((key, rx)),
            Err(e) => {
                eprintln!("bezel: cannot start the composing thread: {e}");
                self.failed = Some(key);
            }
        }
        stale
    }

    /// The bezel and its mask for a still (`--shot`, a snapshot): composed
    /// here and now for exactly this size (no settling), kept in a cache of
    /// its own so the window's is not disturbed.
    pub fn still(&mut self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Option<Images> {
        if w < MIN_SIDE || h < MIN_SIDE {
            return None;
        }
        let key = self.key(plan, w, h, backdrop_too);
        if self.still.as_ref().is_none_or(|c| c.key != key) {
            let done = self.job(plan, w, h, backdrop_too).run();
            self.still = Some(Self::ready(key, done));
        }
        self.still.as_ref().map(|c| c.images.clone())
    }

    /// Whether a composition is being made (the window will be woken).
    #[allow(dead_code)]
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Where the sidecar's lamps are in a `w` x `h` window: x, y, width,
    /// height in pixels, in the spec's order (the art's pixels carried
    /// through the same slices as the art; a plain generated frame has no
    /// art, so no lamps). A lamp over the picture is cut to its largest part
    /// outside it (or put out of the window if none), so it does not light
    /// the game's own picture.
    pub fn lamp_rects(&self, plan: Plan, w: u32, h: u32) -> Vec<[f32; 4]> {
        if plan.fit == Fit::Procedural {
            return Vec::new();
        }
        let l = self.layout(plan, w, h);
        let pic = self.picture(plan, w, h).map(|v| v as f32);
        let [aw, ah] = self.art.size.map(|v| v as f32);
        // Art pixel -> window pixel along an axis, through the slices.
        let map = |v: f32, size: f32, at: &[f32], uv: &[f32]| {
            let u = (v / size).clamp(0.0, 1.0);
            let i = (0..at.len() - 1).rev().find(|&i| u >= uv[i]).unwrap_or(0);
            let span = (uv[i + 1] - uv[i]).max(1e-6);
            at[i] + (u - uv[i]) / span * (at[i + 1] - at[i])
        };
        self.sidecar
            .spec
            .lamps
            .iter()
            .map(|lamp| {
                let [x, y, lw, lh] = lamp.rect;
                // The lamp's row: its middle against the window's top and bottom.
                let mid = (y + lh / 2.0) / ah;
                let (cx, cu) = l.columns(if mid < l.v[1] {
                    0
                } else if mid > l.v[2] {
                    2
                } else {
                    1
                });
                let (x0, x1) = (map(x, aw, &cx, &cu), map(x + lw, aw, &cx, &cu));
                let (y0, y1) = (map(y, ah, &l.y, &l.v), map(y + lh, ah, &l.y, &l.v));
                outside([x0, y0, x1 - x0, y1 - y0], pic)
            })
            .collect()
    }
}

/// Where a lamp is put when none of it is outside the picture.
const PARKED: [f32; 4] = [-1.0e6, -1.0e6, 1.0, 1.0];

/// `r` (x, y, w, h) cut to its largest rectangle outside `pic`: `r` itself
/// when they do not overlap, `PARKED` when `r` is inside `pic`.
fn outside(r: [f32; 4], pic: [f32; 4]) -> [f32; 4] {
    let (x1, y1, px1, py1) = (r[0] + r[2], r[1] + r[3], pic[0] + pic[2], pic[1] + pic[3]);
    if x1 <= pic[0] || r[0] >= px1 || y1 <= pic[1] || r[1] >= py1 {
        return r;
    }
    // The parts left, right, above and below the picture.
    let parts = [
        [r[0], r[1], pic[0] - r[0], r[3]],
        [px1, r[1], x1 - px1, r[3]],
        [r[0], r[1], r[2], pic[1] - r[1]],
        [r[0], py1, r[2], y1 - py1],
    ];
    parts
        .into_iter()
        .filter(|p| p[2] > 0.5 && p[3] > 0.5)
        .max_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])))
        .unwrap_or(PARKED)
}

/// Synthetic frames for the GPU's tests (`surround_gpu/frame_tests.rs`): art
/// made here (never a real frame), and the CPU composition the GPU is held to.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;

    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    /// Straight RGBA of a synthetic frame `w` x `h`: smooth gradients, fine
    /// stripes in the top band (a deck to keep), bolts with hard edges, a
    /// half-clear outer rim, and a rounded see-through window (anti-aliased,
    /// carrying colour at alpha 0 as a real frame's cut-out does).
    pub fn art_pixels(w: usize, h: usize) -> Vec<u8> {
        let (fw, fh) = (w as f32, h as f32);
        let win = [0.14 * fw, 0.13 * fh, 0.86 * fw, 0.86 * fh];
        let r = 0.05 * fh;
        let mut px = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut c =
                    [lerp(40.0, 220.0, fx / fw), lerp(210.0, 60.0, fy / fh), 90.0 + 50.0 * (fy / fh * 6.0).sin()];
                if fy < win[1] * 0.8 && ((x / 4 + y / 4) % 2 == 0) {
                    c = c.map(|v| v * 0.5);
                }
                for (bx, by) in [(0.05, 0.06), (0.95, 0.06), (0.05, 0.94), (0.95, 0.94), (0.5, 0.95)] {
                    if ((fx - bx * fw).powi(2) + (fy - by * fh).powi(2)).sqrt() < 0.025 * fh {
                        c = [240.0, 240.0, 200.0];
                    }
                }
                let rim = fx.min(fy).min(fw - fx).min(fh - fy);
                let mut a = (rim / 5.0).clamp(0.0, 1.0);
                let (cx, cy) = ((win[0] + win[2]) / 2.0, (win[1] + win[3]) / 2.0);
                let (hx, hy) = ((win[2] - win[0]) / 2.0, (win[3] - win[1]) / 2.0);
                let sd = sd_round(fx, fy, (cx, cy), (hx, hy), r);
                a *= (0.5 + sd).clamp(0.0, 1.0);
                if a == 0.0 {
                    c = [30.0, 200.0, 40.0];
                }
                px.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0).round() as u8]);
            }
        }
        px
    }

    pub fn art(w: usize, h: usize) -> Art {
        from_pixels("synthetic", [w, h], art_pixels(w, h), None).expect("a window")
    }

    /// A wing or marquee picture: a gradient with a bright edge at its left.
    fn pic(w: usize, h: usize) -> Pic {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
                let edge = if x < 3 { 255.0 } else { 0.0 };
                let stripe = if (y / 4) % 2 == 0 { 30.0 } else { 0.0 };
                rgba.extend_from_slice(&[
                    (edge + 200.0 * u + stripe).min(255.0) as u8,
                    (60.0 + 150.0 * v) as u8,
                    (230.0 - 150.0 * u) as u8,
                    if y < 2 { 160 } else { 255 },
                ]);
            }
        }
        Pic { size: [w, h], rgba }
    }

    /// A frame of synthetic art `size`, its `sidecar` lines, with wings and a
    /// marquee when the sidecar names them (file names are ignored; the
    /// pictures are made here) and a gloss mask when it names one.
    pub fn frame(size: [usize; 2], sidecar: &str) -> Frame {
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let mut art = art(size[0], size[1]);
        let k = art.size[0] as f32 / size[0] as f32;
        art.keep = sidecar.keep.clone().map(|b| b.into_iter().map(|s| s.map(|v| v * k)).collect());
        let extras = Extras {
            wings: [0, 1].map(|i| sidecar.wings[i].as_ref().map(|w| (pic(60, 360), w.inner_left))),
            marquee: sidecar.marquee.as_ref().map(|_| pic(600, 50)),
        };
        let gloss = sidecar.gloss.as_ref().map(|_| {
            let mut rgba = Vec::with_capacity(art.rgba.len());
            for (i, a) in art.rgba.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i % art.size[0], i / art.size[0]);
                let l = ((x * 255 / art.size[0]) as u8 / 2 + if (y / 40) % 2 == 0 { 120 } else { 0 }).min(255);
                rgba.extend_from_slice(&[l, l, l, a[3]]);
            }
            Art { size: art.size, rgba, win: art.win, avg: art.avg, keep: art.keep.clone() }
        });
        Frame::new("synthetic.png".into(), art, sidecar, extras, gloss)
    }

    /// The CPU composition: the frame, and its gloss mask.
    pub fn cpu(
        f: &Frame,
        plan: Plan,
        w: u32,
        h: u32,
        backdrop_too: bool,
    ) -> (egui::ColorImage, Option<egui::ColorImage>) {
        let done = f.job(plan, w, h, backdrop_too).run();
        let mut frame = done.frame;
        if backdrop_too {
            // The old composition left the backdrop's colour (at alpha 0) in the picture's
            // opening, under the frame's soft edge; the surround pass has always cut it to the
            // alpha (the seam fix), and the shader never has it. Take it out of the reference.
            let pic = f.picture(plan, w, h).map(|v| v as f32);
            let bd = backdrop(w as usize, h as usize, pic, f.art.avg);
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    if fx > pic[0] && fx < pic[0] + pic[2] && fy > pic[1] && fy < pic[1] + pic[3] {
                        let i = y * w as usize + x;
                        let c = frame.pixels[i];
                        let k = (255 - c.a() as u32) as f32 / 255.0;
                        let un = |v: u8, b: u8| (v as f32 - b as f32 * k).round().clamp(0.0, 255.0) as u8;
                        frame.pixels[i] = egui::Color32::from_rgba_premultiplied(
                            un(c.r(), bd[i * 4]),
                            un(c.g(), bd[i * 4 + 1]),
                            un(c.b(), bd[i * 4 + 2]),
                            c.a(),
                        );
                    }
                }
            }
        }
        (frame, done.gloss)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surround::Mode;

    fn frame(w: usize, h: usize, win: (usize, usize, usize, usize)) -> Vec<u8> {
        let mut px = vec![255u8; w * h * 4];
        for y in win.1..win.3 {
            for x in win.0..win.2 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        px
    }

    fn art(w: usize, h: usize, win: (usize, usize, usize, usize)) -> Art {
        let px = frame(w, h, win);
        let win = find_window(w, h, &px).unwrap();
        Art { size: [w, h], rgba: px, win, avg: [50.0; 3], keep: Default::default() }
    }

    #[test]
    fn finds_the_largest_window() {
        let mut px = frame(400, 200, (60, 40, 340, 160));
        // A small see-through speck elsewhere is ignored.
        for y in 10..16 {
            for x in 10..16 {
                px[(y * 400 + x) * 4 + 3] = 0;
            }
        }
        let w = find_window(400, 200, &px).unwrap();
        assert_eq!((w.x0, w.y0, w.x1, w.y1), (60.0, 40.0, 340.0, 160.0));
        assert!(find_window(8, 8, &[255; 8 * 8 * 4]).is_none());
    }

    /// The nine slices at 4:3, 16:9 and 21:9: the picture has the asked
    /// shape, the corners keep their size, nothing leaves the window.
    #[test]
    fn a_window_in_the_last_rows_does_not_panic() {
        for h in [20usize, 21] {
            let mut px = vec![255u8; 40 * h * 4];
            for y in h - 2..h {
                for x in 4..36 {
                    px[(y * 40 + x) * 4 + 3] = 0;
                }
            }
            let _ = find_window(40, h, &px);
        }
        // Only the last half-res row of an even height.
        let mut px = vec![255u8; 40 * 20 * 4];
        for x in 4..36 {
            px[(18 * 40 + x) * 4 + 3] = 0;
        }
        assert!(find_window(40, 20, &px).is_some());
    }

    #[test]
    fn a_curved_window_keeps_its_slices_in_order() {
        // A window as round as it is tall: a pill.
        let (w, h) = (400usize, 200usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 60..140usize {
            for x in 60..340usize {
                let (cx, cy) = (
                    x as f32
                        - if x < 100 {
                            100.0
                        } else if x > 300 {
                            300.0
                        } else {
                            x as f32
                        },
                    y as f32 - 100.0,
                );
                if cx * cx + cy * cy < 40.0 * 40.0 {
                    px[(y * w + x) * 4 + 3] = 0;
                }
            }
        }
        let win = find_window(w, h, &px).unwrap();
        assert!(win.r <= (win.y1 - win.y0) / 2.0, "{win:?}");
        let a = Art { size: [w, h], rgba: px, win, avg: [50.0; 3], keep: Default::default() };
        for (ww, hh, pa) in [(1920.0, 1080.0, 2.0), (1920.0, 1080.0, 21.0 / 9.0)] {
            let l = layout(&a, Fit::Stretch, ww, hh, pa);
            assert!(l.u[1] <= l.u[2] && l.v[1] <= l.v[2] && l.x[1] <= l.x[2] && l.y[1] <= l.y[2], "{l:?}");
        }
        // A radius larger than the window is held to half of it.
        let mut b = art(400, 200, (100, 50, 300, 150));
        b.win.r = 500.0;
        let l = layout(&b, Fit::Made, 800.0, 400.0, 2.0);
        assert!(l.u[1] <= l.u[2] && l.v[1] <= l.v[2] && l.x[1] <= l.x[2] && l.y[1] <= l.y[2], "{l:?}");
    }

    #[test]
    fn transparent_padding_around_a_frame_is_not_its_window() {
        // 100 px of see-through padding all round, then a frame with a smaller window.
        let (w, h) = (600usize, 400usize);
        let mut px = vec![0u8; w * h * 4];
        for y in 100..300 {
            for x in 100..500 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        for y in 150..250 {
            for x in 150..450 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        let win = find_window(w, h, &px).unwrap();
        assert_eq!((win.x0, win.y0, win.x1, win.y1), (150.0, 150.0, 450.0, 250.0));
    }

    #[test]
    fn kept_spans_hold_their_size() {
        let mut a = art(1600, 900, (200, 100, 1400, 800));
        a.keep[1] = vec![[600.0, 1000.0]];
        let s = (1920.0f32 / 1600.0).min(1080.0 / 900.0);
        for (w, h, pa) in [(1920.0, 1080.0, 16.0 / 9.0), (2560.0, 1080.0, 21.0 / 9.0)] {
            let l = layout(&a, Fit::Stretch, w, h, pa);
            let (x, u) = l.columns(2);
            assert_eq!((x.len(), u.len()), (6, 6));
            assert!(x.windows(2).all(|p| p[1] >= p[0]), "{x:?}");
            // The kept span: its art width at the borders' scale, never more than the fit's.
            let kept = x[3] - x[2];
            let border = (l.pic[1] - l.fr[1]) / 100.0;
            assert!((kept - 400.0 * border).abs() < 0.5 && border <= s + 1e-3, "{kept} {border}");
            assert_eq!((u[2], u[3]), (600.0 / 1600.0, 1000.0 / 1600.0));
            // The top band still stretches evenly.
            assert_eq!(l.columns(0).0.len(), 4);
            assert_eq!(*x.last().unwrap(), l.fr[0] + l.fr[2]);
        }
        let (sc, bad) =
            Sidecar::parse("keep = bottom 470-1100, 1150-1230\nkeep = top 5-9\nkeep = middle 1-2\nkeep = bottom 9-3\n");
        assert_eq!(sc.keep, [vec![[5.0, 9.0]], vec![[470.0, 1100.0], [1150.0, 1230.0]]]);
        assert_eq!(bad.len(), 2, "{bad:?}");
    }

    #[test]
    fn nine_slices_fit_every_shape() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let s = (1920.0f32 / 1600.0).min(1080.0 / 900.0);
        for (w, h, pa) in [(1920.0, 1080.0, 4.0 / 3.0), (1920.0, 1080.0, 16.0 / 9.0), (2560.0, 1080.0, 21.0 / 9.0)] {
            let l = layout(&a, Fit::Stretch, w, h, pa);
            assert!((l.pic[2] / l.pic[3] - pa).abs() < 0.01, "shape {pa}");
            assert!(l.fr[0] >= -0.5 && l.fr[0] + l.fr[2] <= w + 0.5 && l.fr[1] + l.fr[3] <= h + 0.5, "inside {pa}");
            // The slice edges run left to right, top to bottom, and tile the frame.
            assert!(l.x.windows(2).all(|p| p[1] >= p[0]) && l.y.windows(2).all(|p| p[1] >= p[0]), "{pa}");
            assert_eq!((l.x[0], l.x[3]), (l.fr[0], l.fr[0] + l.fr[2]));
            // The border widths are the art's, scaled by at most the fit's own scale and at least half.
            let left = l.pic[0] - l.fr[0];
            assert!(left <= 200.0 * s + 0.5 && left >= 100.0 * s - 0.5, "{pa}: left border {left}");
            // The source slices are the art's own, whatever the shape.
            assert_eq!((l.u[0], l.u[3]), (0.0, 1.0));
        }
        // 4:3 in a 16:9 window: the middle column is narrower than the art's.
        let l = layout(&a, Fit::Stretch, 1920.0, 1080.0, 4.0 / 3.0);
        assert!(l.x[2] - l.x[1] < (l.u[2] - l.u[1]) * 1600.0 * s);
        // The made fit keeps the art's shape and contains the picture in its window.
        let m = layout(&a, Fit::Made, 1920.0, 1080.0, 4.0 / 3.0);
        assert!((m.fr[2] / m.fr[3] - 1600.0 / 900.0).abs() < 0.01);
        assert!(m.pic[0] >= m.x[0] && m.pic[0] + m.pic[2] <= m.x[3]);
    }

    #[test]
    fn plan_follows_the_picture_shape_the_setting_and_the_sidecar() {
        let mk = |stretch| {
            let sidecar = Sidecar { stretch, ..Default::default() };
            Frame::new("f.png".into(), art(1600, 900, (200, 100, 1400, 800)), sidecar, Extras::default(), None)
        };
        let win = 1200.0 / 700.0;
        let f = mk(true);
        assert_eq!(f.plan(Wide::Stretch, win, Mode::Art).unwrap().fit, Fit::Made);
        assert_eq!(
            f.plan(Wide::Hide, win, Mode::Art).unwrap().fit,
            Fit::Made,
            "a picture of its shape needs no stretch"
        );
        assert_eq!(f.plan(Wide::Stretch, 21.0 / 9.0, Mode::Art).unwrap().fit, Fit::Stretch);
        assert_eq!(f.plan(Wide::Frame, 21.0 / 9.0, Mode::Art).unwrap().fit, Fit::Procedural);
        assert_eq!(f.plan(Wide::Hide, 21.0 / 9.0, Mode::Art), None);
        assert_eq!(mk(false).plan(Wide::Stretch, 21.0 / 9.0, Mode::Art).unwrap().fit, Fit::Procedural);
    }

    fn wide_frame(sidecar: &str) -> Frame {
        let pic = |w: usize, h: usize| Pic { size: [w, h], rgba: vec![200; w * h * 4] };
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let extras = Extras {
            wings: [0, 1].map(|i| sidecar.wings[i].as_ref().map(|w| (pic(40, 100), w.inner_left))),
            marquee: sidecar.marquee.as_ref().map(|_| pic(120, 20)),
        };
        // A frame with a 4:3 window (1200 x 900 inside 1600 x 1100).
        Frame::new("f.png".into(), art(1600, 1100, (200, 100, 1400, 1000)), sidecar, extras, None)
    }

    /// The player's Wide fill beats the sidecar's `wide`; Auto (None) leaves
    /// it; Wings with no wing loaded counts as Auto; the plan, and so the
    /// compose key, follows it.
    #[test]
    fn the_players_wide_fill_beats_the_sidecar_and_wings_need_a_wing() {
        let f = wide_frame("wide = spill\n");
        let win = 32.0 / 9.0;
        let plan = |f: &Frame, c| f.plan_fill(Wide::Stretch, win, Mode::Art, c).unwrap();
        assert_eq!(plan(&f, None).fill, Fill::Spill, "Auto: the frame's own");
        assert_eq!(plan(&f, Some(Fill::Dark)).fill, Fill::Dark);
        // Wings with none loaded: as Auto, here the sidecar's spill.
        assert!(!f.has_wings());
        assert_eq!(plan(&f, Some(Fill::Wings)).fill, Fill::Spill);
        assert_eq!(wide_frame("").fill_for(Mode::Both, Some(Fill::Wings)), Fill::Spill);
        assert_eq!(wide_frame("").fill_for(Mode::Art, Some(Fill::Wings)), Fill::Dark);
        // With a wing the choice is honoured, and beats a sidecar `dark`.
        let w = wide_frame("wide = dark\nwing = both Wing.png\n");
        assert!(w.has_wings());
        assert_eq!(plan(&w, None).fill, Fill::Dark);
        assert_eq!(plan(&w, Some(Fill::Wings)).fill, Fill::Wings);
        // `plan` is Auto.
        assert_eq!(f.plan(Wide::Stretch, win, Mode::Art), Some(plan(&f, None)));
        // The compose key changes with the choice.
        let (pw, ph) = (3840, 1080);
        let key = |c| f.key(plan(&f, c), pw, ph, true);
        assert_ne!(key(None), key(Some(Fill::Dark)));
        assert_ne!(key(Some(Fill::Dark)), key(Some(Fill::Spill)));
        assert_eq!(key(None), key(Some(Fill::Wings)), "Wings without a wing is Auto");
        assert_eq!(key(Some(Fill::Dark)), key(Some(Fill::Dark)));
    }

    #[test]
    fn the_stretch_limit_holds_and_the_sides_are_clear_on_every_display() {
        let f = wide_frame("");
        for (w, h) in [(1440u32, 1080u32), (1920, 1080), (2560, 1080), (3440, 1440), (3840, 1080)] {
            let pa = (w as f32 / h as f32).clamp(4.0 / 3.0, 32.0 / 9.0);
            let plan = f.plan(Wide::Stretch, pa, Mode::Art).unwrap();
            // The picture is never wider than the limit lets the window stretch.
            assert!(plan.aspect <= 4.0 / 3.0 * STRETCH_LIMIT + 1e-3 || plan.fit == Fit::Made, "{w}x{h}");
            if pa <= 16.0 / 9.0 + 1e-3 {
                assert!((plan.aspect - pa).abs() < 1e-4 || plan.fit == Fit::Made, "{w}x{h} unchanged to 16:9");
            } else {
                assert!(plan.aspect < pa, "{w}x{h} capped");
            }
            let l = f.layout(plan, w, h);
            let pic = f.picture(plan, w, h).map(|v| v as f32);
            // Inside the window, the picture inside its frame, the frame centred.
            assert!(l.fr[0] >= -0.5 && l.fr[0] + l.fr[2] <= w as f32 + 0.5, "{w}x{h}");
            assert!(pic[0] >= l.fr[0] && pic[0] + pic[2] <= l.fr[0] + l.fr[2] + 1.0, "{w}x{h}");
            assert!((l.fr[0] - (w as f32 - l.fr[0] - l.fr[2])).abs() < 1.5, "{w}x{h} centred");
            // The view the game draws has the capped shape.
            assert!((pic[2] / pic[3] - plan.aspect).abs() < 0.01, "{w}x{h}");
            assert!((f.side_space(plan, w, h) - l.fr[0]).abs() < 1e-3);
        }
        let narrow = f.plan(Wide::Stretch, 32.0 / 9.0, Mode::Art).unwrap();
        assert!(f.side_space(narrow, 3840, 1080) > 1500.0 * 0.5, "32:9 leaves wide sides");
    }

    #[test]
    fn wings_sit_beside_the_frame_and_a_marquee_above_it_without_touching_the_picture() {
        let f = wide_frame("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        let plan = f.plan(Wide::Stretch, 21.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(plan.fill, Fill::Wings);
        let (w, h) = (2560u32, 1080u32);
        let top = f.top(plan, w, h);
        assert!(top > 0.0 && top <= h as f32 * 0.12, "{top}");
        let l = f.layout(plan, w, h);
        let pic = f.picture(plan, w, h).map(|v| v as f32);
        // The frame and its picture are below the marquee's band.
        assert!(l.fr[1] >= top - 0.5 && pic[1] >= top);
        let img = f.layout(plan, w, h);
        assert_eq!(img.pic[1], l.pic[1]);
        // Wings fill the side space: pixels beside the frame are opaque, the
        // opening is clear, and the marquee covers part of the top band.
        let mut f = f;
        let image = f.still(plan, w, h, true).unwrap().frame;
        let px = &image.pixels.pixels;
        let at = |x: f32, y: f32| px[y as usize * w as usize + x as usize];
        assert_eq!(at(l.fr[0] / 2.0, h as f32 / 2.0).a(), 255, "left wing");
        assert_eq!(at(l.fr[0] + l.fr[2] + 4.0, h as f32 / 2.0).a(), 255, "right wing");
        assert_eq!(at(pic[0] + pic[2] / 2.0, pic[1] + pic[3] / 2.0).a(), 0, "picture opening");
        assert_eq!(at(w as f32 / 2.0, 2.0).a(), 255, "marquee");
        // Without wings loaded the fill falls back.
        let g = wide_frame("wide = wings\n");
        assert_eq!(g.fill(Mode::Art), Fill::Dark);
        assert_eq!(g.fill(Mode::Both), Fill::Spill);
        assert_eq!(g.top(g.plan(Wide::Stretch, 21.0 / 9.0, Mode::Art).unwrap(), w, h), 0.0);
    }

    /// At 32:9 a wing is drawn once, fading into the dark wall: the outermost
    /// columns are the dark fill exactly, and nothing repeats beyond the wing.
    #[test]
    fn a_wing_is_drawn_once_and_fades_into_the_dark_wall() {
        let mut f = wide_frame("wide = wings\nwing = both Wing.png\n");
        let plan = f.plan(Wide::Stretch, 32.0 / 9.0, Mode::Art).unwrap();
        let (w, h) = (3840usize, 1080usize);
        let l = f.layout(plan, w as u32, h as u32);
        let pic = f.picture(plan, w as u32, h as u32).map(|v| v as f32);
        let dark = backdrop(w, h, pic, f.art.avg);
        let image = f.still(plan, w as u32, h as u32, false).unwrap().frame;
        let at = |x: usize, y: usize| image.pixels.pixels[y * w + x].to_array();
        let want =
            |x: usize, y: usize| [dark[(y * w + x) * 4], dark[(y * w + x) * 4 + 1], dark[(y * w + x) * 4 + 2], 255];
        // The wing is 40:100 at the window's height.
        let ww = 432usize;
        let (left, right) = (l.fr[0].round() as usize, (l.fr[0] + l.fr[2]).round() as usize);
        assert!(left > ww * 2, "the side holds more than two wings at 32:9 ({left})");
        for y in [0, 200, h / 2, h - 1] {
            for x in [0, 1, left - ww - 1, left - 2 * ww, w - 1, right + ww + 1, right + 2 * ww] {
                assert_eq!(at(x, y), want(x, y), "dark wall at {x},{y}");
            }
        }
        // The wing is there against the frame, fades toward its outer edge,
        // and its far end is nearly the wall.
        let y = h / 2;
        assert_ne!(at(left - ww / 2, y), want(left - ww / 2, y), "wing body");
        let gap = |x: usize| at(x, y).iter().zip(want(x, y)).map(|(a, b)| (*a as i32 - b as i32).abs()).sum::<i32>();
        assert!(gap(left - 8) > gap(left - ww + 8) && gap(left - ww + 8) < gap(left - ww / 2), "it fades out");
    }

    #[test]
    fn wings_and_the_marquee_wait_for_the_limit() {
        let f = wide_frame("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        // 16:9 on a 4:3-window frame is below the limit: no wings, no marquee.
        let plan = f.plan(Wide::Stretch, 16.0 / 9.0, Mode::Art).unwrap();
        assert!(!plan.capped);
        assert_eq!(f.fill_in(plan, 1920, 1080), Fill::Dark);
        assert_eq!(f.top(plan, 1920, 1080), 0.0);
        // Past it they are in effect, and with the spill the base is spill.
        let plan = f.plan(Wide::Stretch, 32.0 / 9.0, Mode::Both).unwrap();
        assert!(plan.capped);
        assert_eq!(f.fill_in(plan, 3840, 1080), Fill::Wings);
        let low = f.plan(Wide::Stretch, 16.0 / 9.0, Mode::Both).unwrap();
        assert_eq!(f.fill_in(low, 1920, 1080), Fill::Spill);
    }

    #[test]
    fn extreme_wing_shapes_are_refused_and_narrow_space_draws_only_what_it_shows() {
        let d = dir("wings");
        let wide = png::encode_rgba(2048, 1, &vec![255u8; 2048 * 4]);
        std::fs::write(d.join("sliver.png"), wide).unwrap();
        std::fs::write(d.join("ok.png"), png::encode_rgba(20, 100, &vec![200u8; 20 * 100 * 4])).unwrap();
        assert!(load_pic(&d, "sliver.png", WING_SHAPE).is_none());
        assert!(load_pic(&d, "sliver.png", MARQUEE_SHAPE).is_none(), "wider than 12:1 is no sign");
        std::fs::write(d.join("sign.png"), png::encode_rgba(600, 100, &vec![255u8; 600 * 100 * 4])).unwrap();
        assert!(load_pic(&d, "sign.png", MARQUEE_SHAPE).is_some());
        assert!(load_pic(&d, "ok.png", WING_SHAPE).is_some());
        assert!(load_pic(&d, "ok.png", MARQUEE_SHAPE).is_none());
        // Extras are read for whatever `wing` and `marquee` lines there are, `wide` or not.
        let (with, _) = Sidecar::parse("wide = wings\nwing = both ok.png\nmarquee = sign.png\n");
        let e = Extras::load(&d, &with);
        assert!(e.wings[0].is_some() && e.wings[1].is_some() && e.marquee.is_some());
        let (without, _) = Sidecar::parse("wide = dark\nwing = both ok.png\nmarquee = sign.png\n");
        let e = Extras::load(&d, &without);
        assert!(e.wings[0].is_some() && e.wings[1].is_some() && e.marquee.is_some());
        assert_eq!(without.wide, Some(Fill::Dark), "and `wide` still only sets the Auto default");
        let (none, _) = Sidecar::parse("wide = wings\n");
        let e = Extras::load(&d, &none);
        assert!(e.wings.iter().all(|w| w.is_none()) && e.marquee.is_none());
        let (bad, _) = Sidecar::parse("wide = wings\nwing = left sliver.png\n");
        assert!(Extras::load(&d, &bad).wings.iter().all(|w| w.is_none()));
        // A panel 8 times as tall as wide, in 30 pixels of room, paints those
        // 30 columns (the scaled width is 135, the room 30).
        let pic = |w: usize, h: usize| Pic { size: [w, h], rgba: vec![200; w * h * 4] };
        let ex = Extras { wings: [None, Some((pic(10, 80), true))], marquee: None };
        let (w, h) = (330usize, 1080usize);
        let mut px = vec![0u8; w * h * 4];
        paint_wings(&mut px, w, h, [30.0, 0.0, 270.0, 1080.0], &ex);
        assert!(px[(500 * w + 310) * 4 + 3] > 0, "right wing in its room");
        assert_eq!(px[(500 * w + 10) * 4 + 3], 0, "no left wing");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_fill_that_covers_the_sides_still_fades_the_top_and_bottom() {
        let (w, h) = (100usize, 60usize);
        let mut px = vec![255u8; w * h * 4];
        feather(&mut px, w, h, [20.0, 10.0, 60.0, 40.0], [8.0, 8.0], false);
        let a = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
        assert!(a(50, 10) < 255, "the top edge fades");
        assert!(a(50, 49) < 255, "the bottom edge fades");
        assert_eq!(a(20, 30), 255, "the left edge is hard");
        assert_eq!(a(79, 30), 255, "the right edge is hard");
        assert_eq!(a(5, 5), 255, "outside the frame's width is left alone");
        let mut px = vec![255u8; w * h * 4];
        feather(&mut px, w, h, [20.0, 10.0, 60.0, 40.0], [8.0, 8.0], true);
        assert!(px[(30 * w + 20) * 4 + 3] < 255, "with sides, the left edge fades too");
    }

    #[test]
    fn the_fill_defaults_and_each_fill_leaves_the_picture_clear() {
        let f = wide_frame("");
        assert_eq!(
            (f.fill(Mode::Art), f.fill(Mode::Spill), f.fill(Mode::Both)),
            (Fill::Dark, Fill::Spill, Fill::Spill)
        );
        for fill in ["dark", "spill"] {
            let mut f = wide_frame(&format!("wide = {fill}\n"));
            let plan = f.plan(Wide::Stretch, 32.0 / 9.0, Mode::Art).unwrap();
            let (w, h) = (3840u32, 1080u32);
            let pic = f.picture(plan, w, h).map(|v| v as f32);
            let image = f.still(plan, w, h, fill == "dark").unwrap().frame;
            let c = image.pixels.pixels[(h as usize / 2) * w as usize + w as usize / 2];
            assert_eq!(c.a(), 0, "{fill}: the picture opening stays clear");
            let side = image.pixels.pixels[(h as usize / 2) * w as usize + 10];
            match fill {
                "dark" => assert!(side.a() > 0, "{fill}: side is painted"),
                _ => assert_eq!(side.a(), 0, "spill: the surround draws the side"),
            }
            assert!(pic[0] > 500.0);
        }
    }

    /// `wide = mirror` (removed) is said, and leaves the default fill.
    #[test]
    fn a_sidecar_wide_mirror_is_said_and_falls_back() {
        let (s, bad) = Sidecar::parse("wide = mirror\nstretch = no\n");
        assert_eq!((s.wide, s.stretch), (None, false), "the rest of the file still reads");
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("mirror") && bad[0].contains("removed"), "{bad:?}");
    }

    #[test]
    fn the_wide_and_wing_keys_read_and_keep_file_case() {
        let (s, bad) = Sidecar::parse("wide = Wings\nwing = both Side.PNG\nmarquee = Top Sign.webp\n");
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.wide, Some(Fill::Wings));
        let w = |i: usize| s.wings[i].clone().unwrap();
        assert_eq!((w(0).file.as_str(), w(0).inner_left, w(1).inner_left), ("Side.PNG", true, true));
        assert_eq!(s.marquee.as_deref(), Some("Top Sign.webp"));
        let (s, _) = Sidecar::parse("wing = left a.png\nwing = right b.png mirror\n");
        let w = |i: usize| s.wings[i].clone().unwrap();
        assert_eq!((w(0).file.as_str(), w(0).inner_left), ("a.png", false));
        assert_eq!((w(1).file.as_str(), w(1).inner_left), ("b.png", false));
        let (s, bad) =
            Sidecar::parse("wide = tiled\nwing = up a.png\nwing = left ../a.png\nwing = left\nmarquee = a/b.png\n");
        assert_eq!(bad.len(), 5, "{bad:?}");
        assert_eq!((s.wide, s.wings, s.marquee), (None, [None, None], None));
    }

    #[test]
    fn comments_are_not_colours_and_unknown_bind_targets_are_said() {
        let (s, bad) = Sidecar::parse(
            "lamp = go 1,2,3,4 #cafe01 # kept\nlamp = b 1,2,3,4 #f80 #bad\n#cafe01\nbind = go input.start # #bad\n",
        );
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.spec.lamps.len(), 2);
        assert_eq!(s.spec.lamps[1].color, [1.0, 136.0 / 255.0, 0.0]);
        let (_, bad) = Sidecar::parse("lamp = go 1,2,3,4 #fff\nbind = gone input.start\n");
        assert!(bad.iter().any(|m| m.contains("gone")), "{bad:?}");
        // A hex word where the colour is not: a comment, so the lamp lacks its colour.
        let (s, bad) = Sidecar::parse("lamp = go 1,2,3,4 #bad\nlamp = x 1,2,3,4 #bad1\n");
        assert_eq!(s.spec.lamps.len(), 1);
        assert_eq!(bad.len(), 1, "{bad:?}");
    }

    #[test]
    fn sidecar_reads_its_keys() {
        let (s, bad) = Sidecar::parse("# a frame\nstretch = no\nwindow = 10, 20, 300,200\nLighting = Cabinet\n");
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(
            (s.stretch, s.window, s.lighting),
            (false, Some([10.0, 20.0, 300.0, 200.0]), Some(Lighting::Cabinet))
        );
        let (d, _) = Sidecar::parse("");
        assert_eq!(d, Sidecar::default());
        assert!(d.stretch && d.window.is_none() && d.lighting.is_none());
        let (s, bad) = Sidecar::parse("stretch = maybe\nwindow = 1,2,3\nlighting = off\nsurprise = 1\njunk\n");
        assert_eq!(bad.len(), 4, "{bad:?}");
        assert_eq!((s.stretch, s.window, s.lighting), (true, None, Some(Lighting::Off)));
    }

    #[test]
    fn a_window_override_replaces_the_alpha() {
        // Opaque all over: no window by alpha, one by the override.
        let px = vec![255u8; 100 * 60 * 4];
        assert!(from_pixels("f.png", [100, 60], px.clone(), None).is_err());
        let a = from_pixels("f.png", [100, 60], px, Some([10.0, 8.0, 80.0, 44.0])).unwrap();
        assert_eq!((a.win.x0, a.win.y0, a.win.x1, a.win.y1), (10.0, 8.0, 90.0, 52.0));
        assert_eq!(a.rgba[(30 * 100 + 50) * 4 + 3], 0, "cut out");
        assert_eq!(a.rgba[3], 255);
    }

    #[test]
    fn big_frames_are_scaled_down_once() {
        let (w, h) = (MAX_SIDE * 2, 400);
        let px = frame(w, h, (1000, 80, w - 1000, 320));
        let a = from_pixels("big.png", [w, h], px, None).unwrap();
        assert_eq!(a.size[0], MAX_SIDE);
        assert!((a.win.x0 - 500.0).abs() <= 2.0, "{:?}", a.win);
    }

    #[test]
    fn resampling_averages_down_and_keeps_alpha() {
        // A 4x4 checker of black and white averages to grey; transparent stays so.
        let mut px = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                px.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let r = resample(&px, [4, 4], [2, 2]);
        assert!(r.as_chunks::<4>().0.iter().all(|p| (p[0] as i32 - 128).abs() <= 1 && p[3] == 255), "{r:?}");
        let clear = vec![0u8; 16 * 16 * 4];
        assert!(resample(&clear, [16, 16], [5, 5]).iter().all(|&b| b == 0));
        // Going up keeps the colour of a flat area.
        let flat: Vec<u8> = (0..2 * 2).flat_map(|_| [10u8, 20, 30, 255]).collect();
        assert!(resample(&flat, [2, 2], [7, 5]).as_chunks::<4>().0.iter().all(|p| *p == [10, 20, 30, 255]));
    }

    #[test]
    fn the_frames_outer_edge_fades_into_the_spill() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let (w, h) = (1280usize, 360usize);
        let with = compose(&a, Fit::Stretch, w, h, 21.0 / 9.0, true);
        let without = compose(&a, Fit::Stretch, w, h, 21.0 / 9.0, false);
        let l = layout(&a, Fit::Stretch, w as f32, h as f32, 21.0 / 9.0);
        assert!(l.fr[0] > 2.0, "the frame is narrower than the window: {:?}", l.fr);
        let y = h / 2;
        let at = |img: &egui::ColorImage, x: usize| img.pixels[y * w + x].a();
        let x0 = l.fr[0].ceil() as usize;
        assert_eq!(at(&with, x0), 255, "with its backdrop the edge is whole");
        assert!(at(&without, x0) < 40, "the edge starts clear: {}", at(&without, x0));
        assert!(at(&without, x0 + 6) > at(&without, x0));
        assert_eq!(at(&without, x0 + 60), 255, "inside, past the fade");
    }

    #[test]
    fn the_picture_opening_stays_clear_in_the_composite() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let (w, h) = (640usize, 360usize);
        let img = compose(&a, Fit::Stretch, w, h, 21.0 / 9.0, true);
        let pic = picture(&a, Fit::Stretch, w as u32, h as u32, 21.0 / 9.0);
        let at = |x: u32, y: u32| img.pixels[y as usize * w + x as usize];
        assert_eq!(at(pic[0] + pic[2] / 2, pic[1] + pic[3] / 2).a(), 0);
        assert_eq!(at(0, 0).a(), 255);
    }

    /// `cargo test -p remodel-play --release compose_timing -- --ignored --nocapture`:
    /// how long one composition takes at 1080p and 4K (the worker's time).
    #[test]
    #[ignore]
    fn compose_timing() {
        let a = art(2048, 1536, (256, 128, 1792, 1408));
        for (w, h) in [(1920usize, 1080usize), (3840, 2160)] {
            for (name, fit, backdrop) in [
                ("stretch", Fit::Stretch, false),
                ("stretch+backdrop", Fit::Stretch, true),
                ("plain", Fit::Procedural, false),
            ] {
                let t = std::time::Instant::now();
                let img = compose(&a, fit, w, h, 16.0 / 9.0, backdrop);
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                eprintln!("compose {w}x{h} {name}: {ms:.1} ms ({} px)", img.pixels.len());
            }
        }
    }

    // Composition off the main thread, settling, stills and guards.

    /// A frame with a gloss mask the art's size (so the mask follows the
    /// art's placement) and a lamp.
    fn glossy(sidecar: &str) -> Frame {
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let a = art(1600, 900, (200, 100, 1400, 800));
        let mask = Art { size: a.size, rgba: a.rgba.clone(), win: a.win, avg: a.avg, keep: Default::default() };
        Frame::new("g.png".into(), a, sidecar, Extras::default(), Some(mask))
    }

    fn plan_of(f: &Frame, w: u32, h: u32) -> Plan {
        f.plan(Wide::Stretch, w as f32 / h as f32, Mode::Both).unwrap()
    }

    /// `images` until it has the window's own size (or give up).
    fn wait_for(f: &mut Frame, w: u32, h: u32) -> Images {
        let plan = plan_of(f, w, h);
        for _ in 0..2000 {
            if let Some(i) = f.images(plan, w, h, false).filter(|i| i.frame.pixels.size == [w as usize, h as usize]) {
                return i;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no composition for {w}x{h}");
    }

    /// The pre-band `feather`, as it was: every pixel visited.
    fn feather_reference(px: &mut [u8], w: usize, h: usize, fr: [f32; 4], border: [f32; 2], sides: bool) {
        let fw = (w as f32 * 0.03).max(1.0);
        let (bx, by) = ((border[0].max(0.0) * 0.4).min(fw), (border[1].max(0.0) * 0.4).min(fw));
        let (x0, x1, y0, y1) = (fr[0], fr[0] + fr[2], fr[1], fr[1] + fr[3]);
        let edge = |d: f32, f: f32, inside: bool| {
            if inside && f >= 1.0 {
                let t = (d / f).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            } else {
                1.0
            }
        };
        let (lx, rx) = (sides && x0 > 1.0, sides && x1 < w as f32 - 1.0);
        let (ty, by_edge) = (y0 > 1.0, y1 < h as f32 - 1.0);
        for y in 0..h {
            let fy = edge(y as f32 + 0.5 - y0, by, ty).min(edge(y1 - y as f32 - 0.5, by, by_edge));
            for x in 0..w {
                if !sides && (x as f32 + 0.5 < x0 || x as f32 + 0.5 > x1) {
                    continue;
                }
                let k = edge(x as f32 + 0.5 - x0, bx, lx).min(edge(x1 - x as f32 - 0.5, bx, rx)).min(fy);
                if k < 1.0 {
                    let o = (y * w + x) * 4;
                    px[o..o + 4].iter_mut().for_each(|c| *c = (*c as f32 * k).round() as u8);
                }
            }
        }
    }

    #[test]
    fn feather_visits_only_its_bands_and_matches_the_full_scan() {
        let (w, h) = (400usize, 260usize);
        // Opaque inside the frame, clear outside (as a spill-fill composite is).
        for (fr, sides) in [
            ([60.0, 30.0, 280.0, 200.0], true),
            ([60.0, 30.0, 280.0, 200.0], false),
            ([0.0, 30.0, 400.0, 200.0], true),
            ([10.5, 0.0, 380.2, 260.0], true),
            ([100.3, 40.7, 120.0, 90.0], false),
        ] {
            let mut a = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let inside = x as f32 + 0.5 >= fr[0]
                        && x as f32 + 0.5 <= fr[0] + fr[2]
                        && y as f32 + 0.5 >= fr[1]
                        && y as f32 + 0.5 <= fr[1] + fr[3];
                    if inside {
                        a[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[200, 150, 100, 255]);
                    }
                }
            }
            let mut b = a.clone();
            feather(&mut a, w, h, fr, [40.0, 30.0], sides);
            feather_reference(&mut b, w, h, fr, [40.0, 30.0], sides);
            assert!(a == b, "{fr:?} sides {sides}");
        }
    }

    #[test]
    fn dark_fill_makes_only_the_side_columns_of_the_backdrop() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let (w, h) = (1280usize, 360usize);
        let dress = Dress { fill: Fill::Dark, extras: None, top: 0.0 };
        let img = compose_in(&a, Fit::Stretch, w, h, 21.0 / 9.0, false, &dress);
        let l = layout(&a, Fit::Stretch, w as f32, h as f32, 21.0 / 9.0);
        let pic = picture(&a, Fit::Stretch, w as u32, h as u32, 21.0 / 9.0).map(|v| v as f32);
        let bd = backdrop(w, h, pic, a.avg);
        let x_in = (l.fr[0] / 2.0) as usize;
        let at = |x: usize, y: usize| img.pixels[y * w + x].to_array();
        assert_eq!(
            at(x_in, 100),
            [bd[(100 * w + x_in) * 4], bd[(100 * w + x_in) * 4 + 1], bd[(100 * w + x_in) * 4 + 2], 255]
        );
        assert_eq!(at(w - 3, 5)[3], 255, "the right side too");
    }

    #[test]
    fn a_streamed_slice_equals_the_buffered_one() {
        let src: Vec<u8> = (0..60 * 40 * 4).map(|i| (i * 7 % 251) as u8).collect();
        for (x0, y0, to) in [(5isize, 3isize, [30usize, 20usize]), (-8, -4, [50, 70]), (40, 25, [60, 30])] {
            let (w, h) = (64usize, 48usize);
            let mut a = vec![9u8; w * h * 4];
            let mut b = a.clone();
            over_slice(&mut a, w, h, &src, 60, [2, 1, 58, 39], to, x0, y0);
            let layer = resample_rect(&src, 60, [2, 1, 58, 39], to);
            for (ly, row) in layer.chunks_exact(to[0] * 4).enumerate() {
                over_row(&mut b, w, h, row, x0, y0 + ly as isize);
            }
            assert!(a == b, "{x0},{y0}");
        }
    }

    #[test]
    fn a_tiny_window_composes_nothing_and_never_panics() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let marquee_extras = Extras::default();
        for fit in [Fit::Made, Fit::Stretch, Fit::Procedural] {
            for fill in [Fill::Spill, Fill::Dark, Fill::Wings] {
                for (w, h) in [(1usize, 1usize), (10, 10), (15, 400), (400, 15), (31, 31), (32, 32), (33, 40), (40, 33)]
                {
                    for backdrop_too in [false, true] {
                        let dress = Dress { fill, extras: Some(&marquee_extras), top: 0.0 };
                        let img = compose_in(&a, fit, w, h, 21.0 / 9.0, backdrop_too, &dress);
                        assert_eq!(img.size, [w, h]);
                        if w < MIN_SIDE as usize || h < MIN_SIDE as usize {
                            assert!(img.pixels.iter().all(|p| p.a() == 0), "{w}x{h} is blank");
                        }
                    }
                }
            }
        }
        let mut f = wide_frame("wide = dark\n");
        let plan = f.plan(Wide::Frame, 21.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(plan.fit, Fit::Procedural);
        assert!(f.images(plan, 12, 12, false).is_none());
        assert!(f.still(plan, 20, 400, false).is_none());
    }

    #[test]
    fn lamps_are_finite_sane_and_a_summary_says_what_was_dropped() {
        let ok = "lamp = a 10,20,30,40 #ff0000\n";
        assert_eq!(Sidecar::parse(ok).0.spec.lamps.len(), 1);
        for bad in [
            "lamp = a nan,0,10,10 #fff",
            "lamp = a 0,nan,10,10 #fff",
            "lamp = a 0,0,nan,10 #fff",
            "lamp = a 0,0,10,nan #fff",
            "lamp = a inf,0,10,10 #fff",
            "lamp = a 0,0,inf,10 #fff",
            "lamp = a 0,0,10,-inf #fff",
            "lamp = a 0,0,0,10 #fff",
            "lamp = a 1e30,0,10,10 #fff",
            "lamp = a 0,0,1e30,10 #fff",
        ] {
            let (s, notes) = Sidecar::parse(bad);
            assert!(s.spec.lamps.is_empty(), "{bad}");
            assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        }
        // Past the limits: one summary line, not one per entry; the limits hold.
        let mut text = String::new();
        for i in 0..40 {
            text += &format!("lamp = l{i} 1,1,5,5 #fff\n");
        }
        for _ in 0..60 {
            text += "bind = streaks lamp.start\n";
        }
        for _ in 0..30 {
            text += "layer = streaks\n";
        }
        for i in 0..40 {
            text += &format!("keep = top {}-{}\n", i * 10, i * 10 + 5);
        }
        let (s, notes) = Sidecar::parse(&text);
        assert_eq!(s.spec.lamps.len(), crate::surround::MAX_LAMPS);
        assert_eq!(s.spec.binds.len(), crate::surround::MAX_BINDS);
        assert_eq!(s.spec.layers.len(), crate::surround::MAX_LAYERS);
        assert_eq!(s.keep[0].len(), MAX_KEEP);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("over the limits"), "{notes:?}");
        // A long `keep` line is capped too.
        let line = (0..50).map(|i| format!("{}-{}", i * 10, i * 10 + 5)).collect::<Vec<_>>().join(", ");
        let (s, notes) = Sidecar::parse(&format!("keep = bottom {line}\n"));
        assert_eq!(s.keep[1].len(), MAX_KEEP);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn lamps_scale_with_a_frame_that_was_scaled_down_on_load() {
        let d = dir("lampscale");
        let (w, h) = (4600usize, 1000usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 100..900 {
            for x in 300..4300 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        std::fs::write(d.join("f.png"), png::encode_rgba(w, h, &px)).unwrap();
        std::fs::write(d.join("f.txt"), "lamp = a 2000,500,100,50 #ff0000\nwindow = 300,100,4000,800\n").unwrap();
        let (art, side) = load_art(&d.join("f.png")).unwrap();
        let k = art.size[0] as f32 / w as f32;
        assert!(k < 1.0);
        let r = side.spec.lamps[0].rect;
        for (got, want) in r.iter().zip([2000.0, 500.0, 100.0, 50.0]) {
            assert!((got - want * k).abs() < 1e-3, "{r:?}");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_lamp_over_the_picture_is_cut_to_outside_it() {
        let pic = [100.0, 100.0, 200.0, 100.0];
        // Clear of it: as it was.
        assert_eq!(outside([10.0, 10.0, 20.0, 20.0], pic), [10.0, 10.0, 20.0, 20.0]);
        // Half over its left edge: the part left of it.
        let r = outside([80.0, 120.0, 40.0, 20.0], pic);
        assert_eq!(r, [80.0, 120.0, 20.0, 20.0]);
        // Over a corner: the larger of the two parts, not touching the picture.
        let r = outside([280.0, 180.0, 60.0, 60.0], pic);
        assert!(r[0] >= 300.0 || r[1] >= 200.0, "{r:?}");
        // Inside: put out of the window.
        assert_eq!(outside([150.0, 120.0, 10.0, 10.0], pic), PARKED);
        // Whatever the rect, nothing returned overlaps the picture.
        for x in (0..400).step_by(37) {
            for y in (0..300).step_by(29) {
                let r = outside([x as f32, y as f32, 55.0, 45.0], pic);
                let over = r[0] < 300.0 && r[0] + r[2] > 100.0 && r[1] < 200.0 && r[1] + r[3] > 100.0;
                assert!(!over, "{x},{y}: {r:?}");
            }
        }
    }

    #[test]
    fn a_frame_is_composed_on_a_worker_and_the_last_one_is_drawn_meanwhile() {
        let mut f = glossy("");
        let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let w2 = woken.clone();
        f.wake = Some(std::sync::Arc::new(move || {
            w2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let plan = plan_of(&f, 640, 360);
        // The first draw has no frame yet (it is being composed).
        assert!(f.images(plan, 640, 360, false).is_none());
        assert!(f.busy());
        let first = wait_for(&mut f, 640, 360);
        assert!(woken.load(std::sync::atomic::Ordering::SeqCst) >= 1, "the window is woken when it is done");
        // The same key is not composed again.
        let again = f.images(plan, 640, 360, false).unwrap();
        assert_eq!(first.frame.id, again.frame.id);
        // The image's own size travels with it, and the pixels are contiguous bytes.
        assert_eq!(first.frame.pixels.size, [640, 360]);
        assert_eq!(first.frame.pixels.as_raw().len(), 640 * 360 * 4);
    }

    #[test]
    fn a_resize_keeps_the_old_pair_until_it_settles_and_the_gloss_stays_with_the_frame() {
        let mut f = glossy("");
        let a = wait_for(&mut f, 640, 360);
        assert_eq!(a.gloss.as_ref().unwrap().pixels.size, [640, 360]);
        let plan = plan_of(&f, 800, 450);
        // New size: the old frame AND its gloss, together, while it settles.
        let t = std::time::Instant::now();
        let during = f.images(plan, 800, 450, false).expect("the old one");
        assert_eq!(during.frame.id, a.frame.id);
        assert_eq!(during.gloss.as_ref().unwrap().id, a.gloss.as_ref().unwrap().id);
        assert!(f.settling.is_some());
        // Back to the cached size before it settles: the settle is over.
        let plan_a = plan_of(&f, 640, 360);
        let back = f.images(plan_a, 640, 360, false).unwrap();
        assert_eq!(back.frame.id, a.frame.id);
        assert!(f.settling.is_none(), "a matching key clears the settle");
        // Settled at the new size: both are made for it, and at every call
        // the frame and gloss have one size.
        f.images(plan, 800, 450, false);
        std::thread::sleep(RESIZE_SETTLE + std::time::Duration::from_millis(30));
        let mut got = None;
        for _ in 0..2000 {
            let i = f.images(plan, 800, 450, false).unwrap();
            assert_eq!(i.frame.pixels.size, i.gloss.as_ref().unwrap().pixels.size, "gloss in step with the frame");
            if i.frame.pixels.size == [800, 450] {
                got = Some(i);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let got = got.expect("composed after the settle");
        assert_ne!(got.frame.id, a.frame.id);
        assert!(f.settling.is_none());
        assert!(t.elapsed() >= RESIZE_SETTLE);
    }

    #[test]
    fn a_still_takes_its_own_size_at_once_and_leaves_the_windows_cache_alone() {
        let mut f = glossy("");
        let live = wait_for(&mut f, 640, 360);
        let plan = plan_of(&f, 1000, 562);
        let s = f.still(plan, 1000, 562, false).unwrap();
        assert_eq!(s.frame.pixels.size, [1000, 562]);
        assert_eq!(s.gloss.as_ref().unwrap().pixels.size, [1000, 562]);
        assert!(f.settling.is_none(), "a still does not settle");
        assert!(f.pending.is_none());
        // The same still again is the kept one.
        assert_eq!(f.still(plan, 1000, 562, false).unwrap().frame.id, s.frame.id);
        // The window's pair is as it was.
        let plan_live = plan_of(&f, 640, 360);
        let again = f.images(plan_live, 640, 360, false).unwrap();
        assert_eq!(again.frame.id, live.frame.id);
        assert!(f.settling.is_none());
    }

    // The lookup.

    fn dir(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezels").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(d: &Path, name: &str, with_window: bool) {
        let px = if with_window { frame(200, 120, (30, 20, 170, 100)) } else { vec![255u8; 200 * 120 * 4] };
        std::fs::write(d.join(name), png::encode_rgba(200, 120, &px)).unwrap();
    }

    #[test]
    fn lookup_goes_set_parent_kind_board_default() {
        let game = romset::games::find("daytona").unwrap();
        let stems = stems(game);
        assert_eq!(stems.first().map(String::as_str), Some("daytona"));
        assert_eq!(stems.last().map(String::as_str), Some("default"));
        assert!(stems.contains(&"kind-racing".to_string()));
        let board = format!("board-{}", game.board.name().to_ascii_lowercase().replace([' '], ""));
        assert!(stems.contains(&board), "{stems:?} {board}");
        let kind = stems.iter().position(|s| s == "kind-racing").unwrap();
        let bpos = stems.iter().position(|s| *s == board).unwrap();
        assert!(kind < bpos && bpos < stems.len() - 1);

        let d = dir("order");
        assert!(lookup(&d, game, "").is_none());
        put(&d, "default.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "default.png");
        put(&d, &format!("{board}.png"), true);
        assert_eq!(lookup(&d, game, "").unwrap().name, format!("{board}.png"));
        put(&d, "kind-racing.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-racing.png");
        // A fighting game does not take the racing frame, but takes the default.
        let vf = romset::games::find("fvipers").unwrap();
        assert_ne!(lookup(&d, vf, "").unwrap().name, "kind-racing.png");
        put(&d, "daytona.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "daytona.png");
        // The player's pick wins; a pick that is not there falls back to the lookup.
        assert_eq!(lookup(&d, game, "default.png").unwrap().name, "default.png");
        for bad in ["../default.png", "/etc/passwd", "C:x.png", "a/b.png", "..", ".", "a\\b.png"] {
            assert!(!plain_name(bad), "{bad}");
            assert_eq!(lookup(&d, game, bad).unwrap().name, "daytona.png", "{bad}");
        }
        assert!(plain_name("kind-racing.png"));
        assert_eq!(lookup(&d, game, "missing.png").unwrap().name, "daytona.png");
        assert_eq!(listed(&d, game).first().map(String::as_str), Some("daytona.png"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_clone_takes_its_parents_frame_and_jpegs_are_skipped() {
        let v = romset::variants::all().first().expect("a variant");
        let clone = romset::variants::resolve(v).expect("resolves");
        let d = dir("parent");
        put(&d, &format!("{}.png", v.parent), true);
        assert_eq!(lookup(&d, clone, "").unwrap().name, format!("{}.png", v.parent));
        // A JPEG named for the set has no alpha: skipped (and not listed), the next one used.
        let d = dir("jpeg");
        let game = romset::games::find("srallyc").unwrap();
        let jpg = [0xFFu8, 0xD8, 0xFF, 0xE0, 0, 0];
        std::fs::write(d.join("srallyc.jpg"), jpg).unwrap();
        put(&d, "kind-racing.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-racing.png");
        assert_eq!(listed(&d, game), ["kind-racing.png"]);
        // Without another frame the JPEG gives none, with a reason.
        std::fs::remove_file(d.join("kind-racing.png")).unwrap();
        assert!(lookup(&d, game, "").is_none());
        let e = load_art(&d.join("srallyc.jpg"));
        assert!(e.err().is_some_and(|m| m.contains("no transparency")));
        // A PNG with no see-through window is skipped too.
        put(&d, "default.png", false);
        assert!(lookup(&d, game, "").is_none());
        // Only this test's folders: the lookup test runs alongside in the same parent.
        for name in ["parent", "jpeg"] {
            std::fs::remove_dir_all(d.parent().unwrap().join(name)).ok();
        }
    }

    /// The worker finds out whether the art covers the picture's middle,
    /// and carries the fill and side space it composed with.
    #[test]
    fn images_carry_the_middle_check_the_fill_and_the_side_width() {
        let mut f = glossy("");
        let img = wait_for(&mut f, 640, 360);
        assert!(!img.covers_middle, "a frame has a hole for the picture");
        let plan = plan_of(&f, 640, 360);
        assert_eq!(img.fill, f.fill_in(plan, 640, 360));
        assert_eq!(img.side, f.side_space(plan, 640, 360));
        let mut solid = egui::ColorImage::filled([100, 100], egui::Color32::from_gray(9));
        assert!(art_over_middle(&solid, [10, 10, 80, 80], 4));
        solid.pixels.fill(egui::Color32::TRANSPARENT);
        solid.pixels[50 * 100 + 50] = egui::Color32::WHITE;
        assert!(art_over_middle(&solid, [10, 10, 80, 80], 4), "one pixel counts");
        solid.pixels[50 * 100 + 50] = egui::Color32::TRANSPARENT;
        solid.pixels[11 * 100 + 11] = egui::Color32::WHITE;
        assert!(!art_over_middle(&solid, [10, 10, 80, 80], 4), "the band does not count");
    }

    /// The lookup thread answers the latest request, and keeps answering.
    #[test]
    fn the_lookup_thread_answers_the_latest_request() {
        let game = romset::games::find("daytona").unwrap();
        let mut l = Lookups::default();
        let _first = l.ask(game, "", None).unwrap();
        let last = l.ask(game, "", None).unwrap();
        let got = last.recv_timeout(std::time::Duration::from_secs(30)).map(|_| ());
        assert!(got.is_ok(), "the latest request is answered: {got:?}");
        let again = l.ask(game, "", None).unwrap();
        assert!(again.recv_timeout(std::time::Duration::from_secs(30)).is_ok());
    }
}
