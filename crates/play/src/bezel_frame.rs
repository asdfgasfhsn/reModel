//! The player's own bezel artwork (docs/bezels-reference.md, "Which frame is used" and "Frame files"): a PNG or WebP
//! frame with a see-through window, found in `<data>/bezels/` by set, kind,
//! board or as the default, and drawn round the game picture at any picture
//! shape. The window is found from the art's alpha (or a sidecar's `window`).
//!
//! It is drawn by the surround pass (`surround_gpu`, after the game's picture
//! and before the menu) from the art's own pictures, uploaded once as they were
//! loaded (premultiplied): this module lays the frame out for the
//! window's size (`Frame::draw`: the slice edges, the picture, the fills, the
//! wings and marquee) and the shader (`surround_frame.wgsl`) finds each pixel's
//! texel from that. Nothing is composed or waited for: a resized window's next
//! frame is laid out for its new size, and a still (`--shot`) is drawn the same
//! way. Emulation, the HUD and the light guns see only the picture rectangle
//! `picture` gives the player; the frame is off the screen.

use std::path::{Path, PathBuf};

/// Frames larger than this on a side are scaled down once, on load.
pub const MAX_SIDE: usize = 4096;

/// A window with a side under this is given no frame (the slices of a tiny
/// window are degenerate).
pub const MIN_SIDE: u32 = 32;

/// Spans a sidecar's `keep` may name for each band.
pub const MAX_KEEP: usize = 16;

/// How the frame meets a picture whose shape differs from its window's
/// (the "Wide picture" row; `bezel_wide` in the settings files).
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
            Wide::Stretch => "Stretch frame",
            Wide::Frame => "Plain frame",
            Wide::Hide => "No frame",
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
    /// The fills the "Side fill" row offers besides Auto, in its order.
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
            Fill::Spill => "Glow",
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

/// How strongly the frame is lit by the game's picture (docs/bezels-reference.md,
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

/// The source rectangle `r` (x0, y0, x1, y1) of `src` (`sw` wide) scaled to
/// `to` pixels, handing each output row (premultiplied floats) to `emit`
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
        eprintln!("bezel: {}: {n}", side.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned()));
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

/// The names a game's frame may have, best first, without extension: the
/// game's scope chain (`romset::scopes`: its set, `kind-<cabinet>`, its
/// board revision, its board family, `default`), with the game's parent set
/// (and a variant's title) tried straight after the game itself.
pub fn stems(game: &'static romset::Game) -> Vec<String> {
    let mut v = romset::scopes::chain_names(game);
    let mut at = 1;
    for p in [game.parent, Some(romset::variants::title_of(game.id))].into_iter().flatten() {
        if !v.iter().any(|s| s == p) {
            v.insert(at, p.to_string());
            at += 1;
        }
    }
    v
}

/// The frame files in `dir` that apply to `game`, in lookup order: for
/// each name in `stems`, each of `.png`, `.webp`, `.jpg`, `.jpeg` that
/// exists, in that order (so a name whose first file cannot be used falls to
/// its next before the lookup goes on to the next name).
pub fn files(dir: &Path, game: &'static romset::Game) -> Vec<PathBuf> {
    stems(game)
        .iter()
        .flat_map(|stem| ["png", "webp", "jpg", "jpeg"].into_iter().map(move |e| dir.join(format!("{stem}.{e}"))))
        .filter(|p| p.is_file())
        .collect()
}

/// Wakes the window's event loop (a redraw), from the thread that finished
/// a lookup.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// A frame in use.
pub struct Frame {
    /// The file's name, as the menu lists it (tests read it).
    #[allow(dead_code)]
    pub name: String,
    /// The art's layout facts (its pixels live in `sources`, as the GPU reads them).
    pub art: std::sync::Arc<Art>,
    pub sidecar: Sidecar,
    /// The art, gloss mask, wings and marquee, uploaded once by the surround pass.
    sources: std::sync::Arc<Sources>,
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

/// The side panels and the marquee, loaded beside the frame.
#[derive(Default)]
struct Extras {
    /// Left, right, with the file's edge that meets the frame.
    wings: [Option<(Tex, bool)>; 2],
    marquee: Option<Tex>,
}

/// Wings and the marquee are scaled down once to this on a side.
const EXTRA_SIDE: usize = 2048;

/// The picture shapes (width over height) a wing and a marquee may have: a
/// side panel is at most as wide as tall, a sign at most 12 times as wide as
/// tall. Anything else is refused, so a sliver cannot ask for a huge image.
const WING_SHAPE: [f32; 2] = [1.0 / 8.0, 1.0];
const MARQUEE_SHAPE: [f32; 2] = [1.0, 12.0];

fn load_pic(dir: &Path, name: &str, shape: [f32; 2]) -> Option<Tex> {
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
        return Some(Tex::from_rgba(pic.size, &pic.rgba));
    }
    let to = [(pic.size[0] as f32 * k).round().max(1.0) as usize, (pic.size[1] as f32 * k).round().max(1.0) as usize];
    Some(Tex::from_rgba(to, &resample(&pic.rgba, pic.size, to)))
}

impl Extras {
    /// Whatever the sidecar's `wing` and `marquee` lines name, whatever its
    /// `wide` says (the player's Side fill may ask for Wings; `wide` only sets
    /// the Auto default). Each is scaled down once to a small size. A wing or
    /// marquee that cannot be read is logged and left out.
    fn load(dir: &Path, side: &Sidecar) -> Extras {
        let wings = [0, 1]
            .map(|i| side.wings[i].as_ref().and_then(|w| Some((load_pic(dir, &w.file, WING_SHAPE)?, w.inner_left))));
        Extras { wings, marquee: side.marquee.as_deref().and_then(|m| load_pic(dir, m, MARQUEE_SHAPE)) }
    }
}

/// A picture made elsewhere (the built-in strips): premultiplied RGBA, and a
/// number that changes whenever the pixels do (the surround pass uploads on change).
#[derive(Clone)]
pub struct Image {
    pub id: u64,
    pub pixels: std::sync::Arc<egui::ColorImage>,
}

impl Image {
    /// An image of pixels, with its own id.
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

/// One source picture for the GPU: premultiplied, at the size it was loaded
/// (the shader averages what it needs from it: `surround_frame.wgsl`).
pub struct Tex {
    pub size: [u32; 2],
    pub format: TexFormat,
    pub levels: Vec<Vec<u8>>,
}

impl Tex {
    /// `rgba` (straight, `size` pixels) premultiplied.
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
    pub fn from_gloss(size: [usize; 2], mask: &[u8]) -> Tex {
        let mut l0 = Vec::with_capacity(mask.len() / 2);
        for p in mask.as_chunks::<4>().0 {
            l0.extend_from_slice(&[((p[0] as u32 * p[3] as u32 + 127) / 255) as u8, p[3]]);
        }
        Tex::chain(size, TexFormat::Rg, l0)
    }

    pub fn chain(size: [usize; 2], format: TexFormat, l0: Vec<u8>) -> Tex {
        Tex { size: [size[0].max(1) as u32, size[1].max(1) as u32], format, levels: vec![l0] }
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
    fn new(art: &Art, extras: Extras, gloss: Option<Tex>) -> Sources {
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
            gloss,
            wings: extras.wings,
            marquee: extras.marquee,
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
    /// Each side's space in pixels when the fill beside the frame is dark (the
    /// wall the screen lights), else 0.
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

/// The files `lookup` tries, in order: the pick, then the chain's, with a file
/// that is both only once (so a skipped one is logged once).
fn try_order(dir: &Path, game: &'static romset::Game, pick: &str) -> Vec<PathBuf> {
    let mut order: Vec<PathBuf> = Vec::new();
    if !pick.is_empty() && plain_name(pick) {
        let p = dir.join(pick);
        if p.is_file() {
            order.push(p);
        } else {
            eprintln!("bezel: {pick} is not in {}; using the automatic choice", dir.display());
        }
    }
    let rest: Vec<_> = files(dir, game).into_iter().filter(|p| !order.contains(p)).collect();
    order.extend(rest);
    order
}

/// The frame for `game`: the player's pick (a file name in `dir`, "" for
/// none), else the first usable file `files` finds. Files that cannot be
/// frames are logged and skipped.
pub fn lookup(dir: &Path, game: &'static romset::Game, pick: &str) -> Option<Frame> {
    for p in try_order(dir, game, pick) {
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
    /// A frame from its art, sidecar and the pictures beside it; the art's pixels
    /// are made into the textures the GPU reads and not kept.
    fn new(name: String, mut art: Art, sidecar: Sidecar, extras: Extras, gloss: Option<Tex>) -> Frame {
        let sources = Sources::new(&art, extras, gloss).into();
        art.rgba = Vec::new();
        Frame { name, art: art.into(), sidecar, sources }
    }
}

/// The sidecar's gloss mask beside the frame at `frame`, as the texture the
/// shader reads (the mask's luma times the art's alpha, and that alpha), the
/// art's size so it follows the art's placement. Problems are logged and the
/// mask is dropped.
fn load_gloss(frame: &Path, side: &Sidecar, art: &Art) -> Option<Tex> {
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
    Some(Tex::from_gloss(art.size, &out))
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
pub fn listed(dir: &Path, game: &'static romset::Game) -> Vec<String> {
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

/// The picture rectangle in whole pixels (x, y, width, height).
fn picture_top(art: &Art, fit: Fit, w: u32, h: u32, pa: f32, top: f32) -> [u32; 4] {
    let l = layout_top(art, fit, w as f32, h as f32, pa, top);
    let ph = l.pic[3].round().max(1.0) as u32;
    let pw = (ph as f32 * pa).round() as u32;
    let cx = l.pic[0] + l.pic[2] / 2.0;
    let x = (cx - pw as f32 / 2.0).round().max(0.0) as u32;
    [x, l.pic[1].round() as u32, pw, ph]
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

    /// `plan` with the player's "Side fill" choice (`bezel_fill`; None is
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

    /// A wing is loaded (the "Side fill" row offers Wings only then).
    pub fn has_wings(&self) -> bool {
        self.sources.wings.iter().any(|w| w.is_some())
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
        let Some(m) = self.sources.marquee.as_ref().filter(|_| self.fill_in(plan, w, h) == Fill::Wings) else {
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
        Some(Draw { sources: self.sources.clone(), params: std::sync::Arc::new(p), middle, side, gloss })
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
/// made here, never a real frame.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;

    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    /// Signed distance to a rounded rectangle (centre c, half size hs, radius r).
    fn sd_round(px: f32, py: f32, c: (f32, f32), hs: (f32, f32), r: f32) -> f32 {
        let (qx, qy) = ((px - c.0).abs() - hs.0 + r, (py - c.1).abs() - hs.1 + r);
        (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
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
    fn pic(w: usize, h: usize) -> Tex {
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
        Tex::from_rgba([w, h], &rgba)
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
                let l = (x * 255 / art.size[0]) as u8 / 2 + if (y / 40) % 2 == 0 { 120 } else { 0 };
                rgba.extend_from_slice(&[l, l, l, a[3]]);
            }
            Tex::from_gloss(art.size, &rgba)
        });
        Frame::new("synthetic.png".into(), art, sidecar, extras, gloss)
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
        let pic = |w: usize, h: usize| Tex::from_rgba([w, h], &vec![200; w * h * 4]);
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let extras = Extras {
            wings: [0, 1].map(|i| sidecar.wings[i].as_ref().map(|w| (pic(40, 100), w.inner_left))),
            marquee: sidecar.marquee.as_ref().map(|_| pic(120, 20)),
        };
        // A frame with a 4:3 window (1200 x 900 inside 1600 x 1100).
        Frame::new("f.png".into(), art(1600, 1100, (200, 100, 1400, 1000)), sidecar, extras, None)
    }

    /// The player's Side fill beats the sidecar's `wide`; Auto (None) leaves
    /// it; Wings with no wing loaded counts as Auto; the plan, and so the
    /// layout, follows it.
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
        // The layout changes with the choice.
        let (pw, ph) = (3840, 1080);
        let key = |c| f.draw(plan(&f, c), pw, ph, true).unwrap().params.to_vec();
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

    // Composition off the main thread, settling, stills and guards.

    fn plan_of(f: &Frame, w: u32, h: u32) -> Plan {
        f.plan(Wide::Stretch, w as f32 / h as f32, Mode::Both).unwrap()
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

    // The layout the shader draws from: fills, wings, the marquee, the middle
    // check and the guards.

    /// A frame with a gloss mask (the art's size) and a lamp.
    fn glossy(sidecar: &str) -> Frame {
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let a = art(1600, 900, (200, 100, 1400, 800));
        let mask = Tex::from_gloss(a.size, &a.rgba);
        Frame::new("g.png".into(), a, sidecar, Extras::default(), Some(mask))
    }

    #[test]
    fn the_fill_defaults_follow_the_surround() {
        let f = wide_frame("");
        assert_eq!(
            (f.fill(Mode::Art), f.fill(Mode::Spill), f.fill(Mode::Both)),
            (Fill::Dark, Fill::Spill, Fill::Spill)
        );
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
        let d = f.draw(plan, w, h, true).unwrap();
        let p = &d.params;
        // Both wings are drawn, in the room beside the frame, and the marquee is a sign
        // in the band above it, inside the window and over no part of the picture.
        assert_eq!(p[2], 3.0, "wings on both sides");
        assert!(p[53] > 0.0 && p[53] <= l.fr[0].round() + 1.0 && p[54] > 0.0, "{:?}", &p[52..56]);
        assert!(p[3] as u32 & 2 != 0, "a marquee");
        let sign = &p[60..64];
        assert!(
            sign[0] >= 0.0 && sign[0] + sign[2] <= w as f32 && sign[1] == 0.0 && sign[3] == top.round(),
            "{sign:?}"
        );
        assert!(sign[3] <= pic[1]);
        assert_eq!(&p[4..8], &pic, "the picture is the picture's");
        // Without wings loaded the fill falls back.
        let g = wide_frame("wide = wings\n");
        assert_eq!(g.fill(Mode::Art), Fill::Dark);
        assert_eq!(g.fill(Mode::Both), Fill::Spill);
        assert_eq!(g.top(g.plan(Wide::Stretch, 21.0 / 9.0, Mode::Art).unwrap(), w, h), 0.0);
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
        // A panel 8 times as tall as wide on a window with 30 pixels beside the frame draws those
        // 30 columns (its scaled width is far more), and only on the side that has one.
        let wing = Tex::from_rgba([10, 80], &vec![200; 10 * 80 * 4]);
        let ex = Extras { wings: [None, Some((wing, true))], marquee: None };
        let f = Frame::new("f.png".into(), art(1600, 1100, (200, 100, 1400, 1000)), Sidecar::default(), ex, None);
        // A plain frame 60 pixels narrower than the window: 30 pixels a side.
        let plan = Plan { fit: Fit::Procedural, aspect: 1.0624, fill: Fill::Wings, base: Fill::Dark, capped: true };
        let draw = f.draw(plan, 1200, 1080, true).unwrap();
        assert_eq!(draw.params[2], 2.0, "the right wing only");
        assert!((draw.params[8] - 30.0).abs() < 1.0, "{:?}", &draw.params[8..12]);
        assert_eq!((draw.params[53], draw.params[54]), (0.0, 30.0), "{:?}", &draw.params[52..56]);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The layout is the same at a size whatever was drawn before it, and the
    /// sources are the same ones (uploaded once): a resize is right on its
    /// next frame.
    #[test]
    fn a_resize_is_right_on_the_next_frame_with_the_same_sources() {
        let f = glossy("");
        let sizes = [(640u32, 360u32), (800, 450), (641, 360), (1920, 1080), (640, 360)];
        let mut seen = Vec::new();
        for (w, h) in sizes {
            let d = f.draw(plan_of(&f, w, h), w, h, false).unwrap();
            let fresh = glossy("").draw(plan_of(&f, w, h), w, h, false).unwrap();
            assert_eq!(d.params[..], fresh.params[..], "{w}x{h}");
            seen.push(d);
        }
        assert!(seen.iter().all(|d| std::sync::Arc::ptr_eq(&d.sources, &seen[0].sources)));
        assert_eq!(seen[0].params[..], seen[4].params[..], "back to a size is the same layout");
        assert_ne!(seen[0].params[..], seen[1].params[..]);
        assert!(seen[0].gloss, "the gloss is laid out with the frame");
    }

    #[test]
    fn a_draw_carries_the_middle_check_the_fill_and_the_side_width() {
        let f = glossy("");
        let plan = plan_of(&f, 640, 360);
        let d = f.draw(plan, 640, 360, false).unwrap();
        assert!(!d.middle, "a frame has a hole for the picture");
        let fill = f.fill_in(plan, 640, 360);
        assert_eq!(d.side, if matches!(fill, Fill::Dark | Fill::Wings) { f.side_space(plan, 640, 360) } else { 0.0 });
        // Art over the window's middle makes the whole window drawn; art only at its edge does not.
        let mut deep = art(1600, 900, (200, 100, 1400, 800));
        let mut shallow = art(1600, 900, (200, 100, 1400, 800));
        deep.rgba[(450 * 1600 + 800) * 4 + 3] = 255;
        shallow.rgba[(102 * 1600 + 202) * 4 + 3] = 255;
        for (a, middle) in [(deep, true), (shallow, false)] {
            let f = Frame::new("a.png".into(), a, Sidecar::default(), Extras::default(), None);
            let plan = plan_of(&f, 640, 360);
            assert_eq!(f.draw(plan, 640, 360, false).unwrap().middle, middle);
        }
        let plain = f.plan(Wide::Frame, 21.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(plain.fit, Fit::Procedural);
        assert!(!f.draw(plain, 640, 360, true).unwrap().middle, "a plain frame has no art over the picture");
    }

    /// Windows too small for a frame get none, and nothing the layout can be
    /// given (a tiny window, a hostile `keep`, a window that is not a number)
    /// makes it panic or hand the shader a value that is not finite.
    #[test]
    fn a_tiny_window_draws_nothing_and_nothing_hostile_reaches_the_shader() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let f = Frame::new("a.png".into(), a, Sidecar::default(), Extras::default(), None);
        for wide in [Wide::Stretch, Wide::Frame] {
            let plan = f.plan(wide, 21.0 / 9.0, Mode::Art).unwrap();
            for (w, h) in [(0u32, 0u32), (1, 1), (10, 10), (15, 400), (400, 15), (31, 31), (32, 32), (33, 40), (40, 33)]
            {
                for backdrop_too in [false, true] {
                    let d = f.draw(plan, w, h, backdrop_too);
                    assert_eq!(d.is_none(), w < MIN_SIDE || h < MIN_SIDE, "{w}x{h}");
                    assert!(d.is_none_or(|d| d.params.iter().all(|v| v.is_finite())), "{w}x{h}");
                }
            }
        }
        // A hostile sidecar: spans past the art, in a huge number, overlapping, backwards-ish.
        let (side, _) = Sidecar::parse(
            "keep = top 0-1e30, 5-6, 5-1e30\nkeep = bottom 1e9-1e30, 0-0.5, 10-20, 15-1600, 3-4, 100-110, 120-130, 140-150, 160-170, 180-190, 200-210, 220-230, 240-250, 260-270, 280-290, 300-310, 320-330, 340-350\n",
        );
        let mut a = art(1600, 900, (200, 100, 1400, 800));
        a.keep = side.keep.clone();
        let f = Frame::new("a.png".into(), a, side, Extras::default(), None);
        for (w, h) in [(640u32, 360u32), (2560, 1080), (3840, 1080), (100, 3000)] {
            let plan = f.plan(Wide::Stretch, w as f32 / h as f32, Mode::Both).unwrap();
            let d = f.draw(plan, w, h, false);
            assert!(d.is_none_or(|d| d.params.iter().all(|v| v.is_finite() && v.abs() < 1e8)), "{w}x{h}");
        }
        // A window that is not a number (a sidecar's `window` cannot say it, but nothing may assume).
        let mut a = art(1600, 900, (200, 100, 1400, 800));
        a.win.x0 = f32::NAN;
        let f = Frame::new("n.png".into(), a, Sidecar::default(), Extras::default(), None);
        let plan = Plan { fit: Fit::Stretch, aspect: 16.0 / 9.0, fill: Fill::Dark, base: Fill::Dark, capped: false };
        assert!(f.draw(plan, 1920, 1080, false).is_none());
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
        assert_eq!(stems, ["daytona", "kind-driving", "board-model2-original", "board-model2", "default"]);

        let d = dir("order");
        assert!(lookup(&d, game, "").is_none());
        put(&d, "default.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "default.png");
        put(&d, "board-model2.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2.png");
        // The family's file serves a game on any revision; a revision's file only its own.
        let hotd = romset::games::find("hotd").unwrap();
        assert_eq!(lookup(&d, hotd, "").unwrap().name, "board-model2.png");
        put(&d, "board-model2c.png", true);
        assert_eq!(lookup(&d, hotd, "").unwrap().name, "board-model2c.png");
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2.png");
        put(&d, "board-model2-original.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2-original.png");
        put(&d, "kind-driving.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-driving.png");
        // A fighting game does not take the driving frame, but takes the default.
        let vf = romset::games::find("fvipers").unwrap();
        assert_ne!(lookup(&d, vf, "").unwrap().name, "kind-driving.png");
        put(&d, "daytona.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "daytona.png");
        // The player's pick wins; a pick that is not there falls back to the lookup.
        assert_eq!(lookup(&d, game, "default.png").unwrap().name, "default.png");
        for bad in ["../default.png", "/etc/passwd", "C:x.png", "a/b.png", "..", ".", "a\\b.png"] {
            assert!(!plain_name(bad), "{bad}");
            assert_eq!(lookup(&d, game, bad).unwrap().name, "daytona.png", "{bad}");
        }
        assert!(plain_name("kind-driving.png"));
        assert_eq!(lookup(&d, game, "missing.png").unwrap().name, "daytona.png");
        assert_eq!(listed(&d, game).first().map(String::as_str), Some("daytona.png"));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A name whose first file cannot be used falls to its other extensions
    /// before the lookup goes on to the next name.
    /// A picked file that is also in the chain is tried once.
    #[test]
    fn a_picked_file_in_the_chain_is_tried_once() {
        let game = romset::games::find("daytona").unwrap();
        let d = dir("pick-once");
        put(&d, "default.png", true);
        std::fs::write(d.join("daytona.png"), b"not an image").unwrap();
        let order = try_order(&d, game, "daytona.png");
        assert_eq!(order, [d.join("daytona.png"), d.join("default.png")]);
        assert_eq!(lookup(&d, game, "daytona.png").unwrap().name, "default.png");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_name_tries_its_other_extensions_before_the_next_name() {
        let game = romset::games::find("daytona").unwrap();
        let d = dir("extensions");
        put(&d, "default.png", true);
        // daytona.png is not an image; daytona.webp is the same frame as a PNG's bytes
        // under another name is not decodable either, so use a real second file: a PNG
        // saved with the .webp extension is read by what it starts with.
        std::fs::write(d.join("daytona.png"), b"not an image").unwrap();
        let px = frame(200, 120, (30, 20, 170, 100));
        std::fs::write(d.join("daytona.webp"), png::encode_rgba(200, 120, &px)).unwrap();
        assert_eq!(lookup(&d, game, "").unwrap().name, "daytona.webp");
        std::fs::remove_file(d.join("daytona.webp")).unwrap();
        assert_eq!(lookup(&d, game, "").unwrap().name, "default.png");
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
        put(&d, "kind-driving.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-driving.png");
        assert_eq!(listed(&d, game), ["kind-driving.png"]);
        // Without another frame the JPEG gives none, with a reason.
        std::fs::remove_file(d.join("kind-driving.png")).unwrap();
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
