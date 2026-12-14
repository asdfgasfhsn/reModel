//! The player's own bezel artwork (docs/play.md, "Bezels"): a PNG or WebP
//! frame with a see-through window, found in `<data>/bezels/` by set, kind,
//! board or as the default, and drawn round the game picture at any picture
//! shape. The window is found from the art's alpha (or a sidecar's `window`).
//!
//! It is drawn with egui under the menu, from one texture the size of the
//! window that this module composes on the CPU (the nine slices, each
//! resampled with a filter, so a frame much larger than the window does not
//! shimmer). Emulation, the HUD and the light guns see only the picture
//! rectangle `picture` gives the player; the frame is off the screen.

use std::path::{Path, PathBuf};

/// Frames larger than this on a side are scaled down once, on load.
pub const MAX_SIDE: usize = 4096;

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

/// The lighting a frame asks for. Kept for later: nothing draws it yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lighting {
    Off,
    Subtle,
    Cabinet,
    Showroom,
}

impl Lighting {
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
    /// Version 1 (experimental): the layers, lamps and bindings
    /// (`layer`, `lamp`, `bind`; `crate::surround`).
    pub spec: crate::surround::Spec,
}

impl Default for Sidecar {
    fn default() -> Self {
        Sidecar { stretch: true, window: None, lighting: None, spec: Default::default() }
    }
}

/// `line` without its comment: from a `#` at the start or before a space
/// (`# note`, `x = 1 # note`), but not a colour (`#ff8800` and `#f80`,
/// ending the word).
fn strip_comment(line: &str) -> &str {
    for (i, c) in line.char_indices() {
        if c != '#' {
            continue;
        }
        let word = line[i + 1..].split(char::is_whitespace).next().unwrap_or("");
        let colour = matches!(word.len(), 3 | 6) && word.chars().all(|c| c.is_ascii_hexdigit());
        if i == 0 || !colour {
            return &line[..i];
        }
    }
    line
}

impl Sidecar {
    /// Parse `key = value` lines (`#` starts a comment). Unknown keys and
    /// values that do not parse are returned as messages and ignored.
    pub fn parse(text: &str) -> (Sidecar, Vec<String>) {
        let mut s = Sidecar::default();
        let mut bad = Vec::new();
        for line in text.lines() {
            let line = strip_comment(line).trim();
            let Some((k, v)) = line.split_once('=') else {
                if !line.is_empty() {
                    bad.push(format!("not key = value: {line}"));
                }
                continue;
            };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().trim_matches('"').to_ascii_lowercase());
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
                "layer" | "lamp" | "bind" => match s.spec.add(&k, &v) {
                    Ok(()) => true,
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
        (s, bad)
    }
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
}

/// The largest see-through rectangle: the bounding box of the biggest
/// connected area with alpha under 50%, searched at half size.
pub fn find_window(w: usize, h: usize, rgba: &[u8]) -> Option<Window> {
    let (sw, sh) = (w / 2, h / 2);
    let clear = |x: usize, y: usize| rgba[((y * 2) * w + x * 2) * 4 + 3] < 128;
    let mut seen = vec![false; sw * sh];
    let mut best: Option<(usize, [usize; 4])> = None;
    let mut stack = Vec::new();
    for sy in 0..sh {
        for sx in 0..sw {
            if seen[sy * sw + sx] || !clear(sx, sy) {
                continue;
            }
            let (mut n, mut bb) = (0, [sx, sy, sx, sy]);
            seen[sy * sw + sx] = true;
            stack.push((sx, sy));
            while let Some((x, y)) = stack.pop() {
                n += 1;
                bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x), bb[3].max(y)];
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < sw && ny < sh && !seen[ny * sw + nx] && clear(nx, ny) {
                        seen[ny * sw + nx] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            if best.is_none_or(|b| n > b.0) {
                best = Some((n, bb));
            }
        }
    }
    let (_, [x0, y0, x1, y1]) = best?;
    // The corner radius: how far along the top row the window is closed.
    let mut r = 0;
    while x0 + r < x1 && !clear(x0 + r, y0 + 1) {
        r += 1;
    }
    Some(Window {
        x0: (x0 * 2) as f32,
        y0: (y0 * 2) as f32,
        x1: ((x1 + 1) * 2) as f32,
        y1: ((y1 + 1) * 2) as f32,
        r: ((r + 1) * 2) as f32,
    })
}

/// `src` (straight RGBA, `from` pixels) scaled to `to` pixels with a filter:
/// an area average going down, bilinear going up.
pub fn resample(src: &[u8], from: [usize; 2], to: [usize; 2]) -> Vec<u8> {
    let f = resample_rect(src, from[0], [0, 0, from[0], from[1]], to);
    f.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3];
            let un = |c: f32| if a > 0.0 { (c / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            [un(p[0]), un(p[1]), un(p[2]), (a * 255.0).round().clamp(0.0, 255.0) as u8]
        })
        .collect()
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
    let (dw, dh) = (to[0], to[1]);
    let (rw, rh) = (r[2] - r[0], r[3] - r[1]);
    let xt = taps(r[0], r[2], dw);
    // Horizontal pass: each source row of the rectangle to `dw` pixels.
    let mut mid = vec![0.0f32; dw * rh * 4];
    for y in 0..rh {
        let row = &src[((r[1] + y) * sw) * 4..((r[1] + y + 1) * sw) * 4];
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
            mid[(y * dw + x) * 4..(y * dw + x) * 4 + 4].copy_from_slice(&acc);
        }
    }
    let yt = taps(0, rh, dh);
    let mut out = vec![0.0f32; dw * dh * 4];
    for (y, (k0, w)) in yt.iter().enumerate() {
        for x in 0..dw {
            let mut acc = [0.0f32; 4];
            for (j, wt) in w.iter().enumerate() {
                let m = &mid[((k0 + j) * dw + x) * 4..((k0 + j) * dw + x) * 4 + 4];
                (0..4).for_each(|c| acc[c] += wt * m[c]);
            }
            out[(y * dw + x) * 4..(y * dw + x) * 4 + 4].copy_from_slice(&acc);
        }
    }
    let _ = rw;
    out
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
    let (sidecar, notes) = match std::fs::read_to_string(&side) {
        Ok(t) => Sidecar::parse(&t),
        Err(_) => (Sidecar::default(), Vec::new()),
    };
    for n in notes {
        eprintln!("bezel: {}: {n}", side.display());
    }
    let mut art = from_pixels(&name, pic.size, pic.rgba, sidecar.window)?;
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
    Ok(Art { size, rgba, win, avg })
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

/// A frame in use.
pub struct Frame {
    /// The file's name, as the menu lists it (tests read it).
    #[allow(dead_code)]
    pub name: String,
    pub art: Art,
    pub sidecar: Sidecar,
    cache: Option<(Key, Image)>,
}

#[derive(PartialEq)]
struct Key(Fit, [i32; 4], [i32; 4], [u32; 2], bool);

/// The frame composed for a window: premultiplied RGBA, and a number that
/// changes whenever the pixels do (the surround pass uploads on change).
#[derive(Clone)]
pub struct Image {
    pub id: u64,
    pub pixels: std::sync::Arc<egui::ColorImage>,
}

static IMAGE_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// How a frame is drawn in a window: the fit, and the picture's aspect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub aspect: f32,
}

/// The frame for `game`: the player's pick (a file name in `dir`, "" for
/// none), else the first usable file `files` finds. Files that cannot be
/// frames are logged and skipped.
pub fn lookup(dir: &Path, game: &romset::Game, pick: &str) -> Option<Frame> {
    let mut order: Vec<PathBuf> = Vec::new();
    if !pick.is_empty() && !pick.contains(['/', '\\']) {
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
                return Some(Frame { name, art, sidecar, cache: None });
            }
            Err(e) => eprintln!("bezel: skipped {e}"),
        }
    }
    None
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
        return Layout { pic, fr, x: [0.0; 4], y: [0.0; 4], u: flat, v: flat, rad: h * 0.016 };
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
    let r = f.r * s0;
    let (l, rt, t, b) = (f.x0 * s0, (aw - f.x1) * s0, f.y0 * s0, (ah - f.y1) * s0);
    let u = [0.0, (f.x0 + f.r) / aw, (f.x1 - f.r) / aw, 1.0];
    let v = [0.0, (f.y0 + f.r) / ah, (f.y1 - f.r) / ah, 1.0];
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
    Layout { pic, fr, x, y, u, v, rad: r }
}

/// The picture rectangle in whole pixels (x, y, width, height).
pub fn picture(art: &Art, fit: Fit, w: u32, h: u32, pa: f32) -> [u32; 4] {
    let l = layout(art, fit, w as f32, h as f32, pa);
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

/// The window's backdrop, premultiplied RGBA: dark and soft, tinted by the
/// art, the picture rectangle cut out.
fn backdrop(w: usize, h: usize, pic: [f32; 4], avg: [f32; 3]) -> Vec<u8> {
    let tint = avg.map(|c| 6.0 + c * 0.07);
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((fx - w as f32 / 2.0) / (w as f32 / 2.0), (fy - h as f32 / 2.0) / (h as f32 / 2.0));
            let k = (1.0 - 0.55 * (dx * dx * 0.6 + dy * dy * 0.9)).clamp(0.25, 1.0);
            let inside = fx > pic[0] && fx < pic[0] + pic[2] && fy > pic[1] && fy < pic[1] + pic[3];
            let c = tint.map(|t| (t * k * 1.6) as u8);
            px.extend_from_slice(&[c[0], c[1], c[2], if inside { 0 } else { 255 }]);
        }
    }
    px
}

/// `layer` (premultiplied floats, `dw` x `dh`) laid over `out` (premultiplied
/// RGBA bytes, `w` x `h`) with its top left at (`x0`, `y0`), clipped.
#[allow(clippy::too_many_arguments)]
fn over(out: &mut [u8], w: usize, h: usize, layer: &[f32], dw: usize, dh: usize, x0: isize, y0: isize) {
    for ly in 0..dh {
        let y = y0 + ly as isize;
        if y < 0 || y >= h as isize {
            continue;
        }
        for lx in 0..dw {
            let x = x0 + lx as isize;
            if x < 0 || x >= w as isize {
                continue;
            }
            let s = &layer[(ly * dw + lx) * 4..(ly * dw + lx) * 4 + 4];
            let o = &mut out[(y as usize * w + x as usize) * 4..(y as usize * w + x as usize) * 4 + 4];
            let k = 1.0 - s[3];
            for c in 0..4 {
                o[c] = (s[c] * 255.0 + o[c] as f32 * k).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The whole window's bezel as one premultiplied RGBA image: backdrop (with
/// `backdrop_too`: the surround's spill takes its place without), then the
/// frame over it (the picture's opening stays clear).
pub fn compose(art: &Art, fit: Fit, w: usize, h: usize, pa: f32, backdrop_too: bool) -> egui::ColorImage {
    let l = layout(art, fit, w as f32, h as f32, pa);
    let pic = picture(art, fit, w as u32, h as u32, pa).map(|v| v as f32);
    let mut px = if backdrop_too { backdrop(w, h, pic, art.avg) } else { vec![0; w * h * 4] };
    if fit == Fit::Procedural {
        let (fw, fh, plain) = plain_frame(l.fr, pic, l.rad, art.avg);
        let layer: Vec<f32> = plain
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let a = p[3] as f32 / 255.0;
                [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
            })
            .collect();
        over(&mut px, w, h, &layer, fw, fh, l.fr[0].round() as isize, l.fr[1].round() as isize);
    } else {
        let [aw, ah] = art.size;
        let edge = |a: &[f32; 4], n: usize| a.map(|v| ((v * n as f32).round() as usize).min(n));
        let (u, v) = (edge(&l.u, aw), edge(&l.v, ah));
        let (xs, ys) = (l.x.map(|v| v.round() as isize), l.y.map(|v| v.round() as isize));
        for j in 0..3 {
            for i in 0..3 {
                let (dw, dh) = ((xs[i + 1] - xs[i]).max(0) as usize, (ys[j + 1] - ys[j]).max(0) as usize);
                if dw == 0 || dh == 0 || u[i + 1] <= u[i] || v[j + 1] <= v[j] {
                    continue;
                }
                let layer = resample_rect(&art.rgba, aw, [u[i], v[j], u[i + 1], v[j + 1]], [dw, dh]);
                over(&mut px, w, h, &layer, dw, dh, xs[i], ys[j]);
            }
        }
    }
    egui::ColorImage::from_rgba_premultiplied([w, h], &px)
}

impl Frame {
    /// How the frame is drawn for a picture of aspect `pa`: as authored
    /// where the picture has the window's shape, else by `wide` (and the
    /// frame's own `stretch = no`). None: no frame (Hide).
    pub fn plan(&self, wide: Wide, pa: f32) -> Option<Plan> {
        let fit = if (pa / self.art.win.aspect() - 1.0).abs() < 0.04 {
            Fit::Made
        } else {
            match wide {
                Wide::Stretch if self.sidecar.stretch => Fit::Stretch,
                Wide::Stretch | Wide::Frame => Fit::Procedural,
                Wide::Hide => return None,
            }
        };
        Some(Plan { fit, aspect: pa })
    }

    pub fn picture(&self, plan: Plan, w: u32, h: u32) -> [u32; 4] {
        picture(&self.art, plan.fit, w, h, plan.aspect)
    }

    /// The bezel for a window of `w` x `h` pixels, composed once and kept
    /// until the window or picture shape changes. `backdrop_too`: with its
    /// dark backdrop (the spill replaces that in the surround's Both).
    pub fn image(&mut self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Image {
        let pic = self.picture(plan, w, h).map(|v| v as i32);
        let key = Key(plan.fit, pic, [(plan.aspect * 1000.0) as i32, 0, 0, 0], [w, h], backdrop_too);
        if self.cache.as_ref().is_none_or(|c| c.0 != key) {
            let img = compose(&self.art, plan.fit, w as usize, h as usize, plan.aspect, backdrop_too);
            let id = IMAGE_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.cache = Some((key, Image { id, pixels: std::sync::Arc::new(img) }));
        }
        self.cache.as_ref().map(|c| c.1.clone()).expect("just made")
    }

    /// Where the sidecar's lamps are in a `w` x `h` window: x, y, width,
    /// height in pixels, in the spec's order (the art's pixels carried
    /// through the same slices as the art; a plain generated frame has no
    /// art, so no lamps).
    pub fn lamp_rects(&self, plan: Plan, w: u32, h: u32) -> Vec<[f32; 4]> {
        if plan.fit == Fit::Procedural {
            return Vec::new();
        }
        let l = layout(&self.art, plan.fit, w as f32, h as f32, plan.aspect);
        let [aw, ah] = self.art.size.map(|v| v as f32);
        // Art pixel -> window pixel along an axis, through the slices.
        let map = |v: f32, size: f32, at: &[f32; 4], uv: &[f32; 4]| {
            let u = (v / size).clamp(0.0, 1.0);
            let i = (0..3).rev().find(|&i| u >= uv[i]).unwrap_or(0);
            let span = (uv[i + 1] - uv[i]).max(1e-6);
            at[i] + (u - uv[i]) / span * (at[i + 1] - at[i])
        };
        self.sidecar
            .spec
            .lamps
            .iter()
            .map(|lamp| {
                let [x, y, lw, lh] = lamp.rect;
                let (x0, x1) = (map(x, aw, &l.x, &l.u), map(x + lw, aw, &l.x, &l.u));
                let (y0, y1) = (map(y, ah, &l.y, &l.v), map(y + lh, ah, &l.y, &l.v));
                [x0, y0, x1 - x0, y1 - y0]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        Art { size: [w, h], rgba: px, win, avg: [50.0; 3] }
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
        let mk = |stretch| Frame {
            name: "f.png".into(),
            art: art(1600, 900, (200, 100, 1400, 800)),
            sidecar: Sidecar { stretch, ..Default::default() },
            cache: None,
        };
        let win = 1200.0 / 700.0;
        let f = mk(true);
        assert_eq!(f.plan(Wide::Stretch, win).unwrap().fit, Fit::Made);
        assert_eq!(f.plan(Wide::Hide, win).unwrap().fit, Fit::Made, "a picture of its shape needs no stretch");
        assert_eq!(f.plan(Wide::Stretch, 21.0 / 9.0).unwrap().fit, Fit::Stretch);
        assert_eq!(f.plan(Wide::Frame, 21.0 / 9.0).unwrap().fit, Fit::Procedural);
        assert_eq!(f.plan(Wide::Hide, 21.0 / 9.0), None);
        assert_eq!(mk(false).plan(Wide::Stretch, 21.0 / 9.0).unwrap().fit, Fit::Procedural);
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
    fn the_picture_opening_stays_clear_in_the_composite() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let (w, h) = (640usize, 360usize);
        let img = compose(&a, Fit::Stretch, w, h, 21.0 / 9.0, true);
        let pic = picture(&a, Fit::Stretch, w as u32, h as u32, 21.0 / 9.0);
        let at = |x: u32, y: u32| img.pixels[y as usize * w + x as usize];
        assert_eq!(at(pic[0] + pic[2] / 2, pic[1] + pic[3] / 2).a(), 0);
        assert_eq!(at(0, 0).a(), 255);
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
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }
}
