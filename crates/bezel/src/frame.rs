//! Frame files: a PNG or WebP with a see-through window, found by name in the bezels folder
//! (docs/bezels-reference.md, "Which frame is used" and "Frame files").

use std::path::{Path, PathBuf};

use crate::sidecar::{ExtendLine, Sidecar};

/// Frames larger than this on a side are scaled down once, on load.
pub const MAX_SIDE: usize = 4096;

/// Wings and the marquee are scaled down once to this many pixels on a side.
pub const EXTRA_SIDE: usize = 2048;

/// The longest side an `image` of a sidecar keeps: a bigger one is scaled
/// down once on loading.
pub const IMAGE_SIDE: usize = 1024;

/// The shapes (width over height, lowest to highest) a wing and a marquee may have.
pub const WING_SHAPE: [f32; 2] = [1.0 / 8.0, 1.0];
pub const MARQUEE_SHAPE: [f32; 2] = [1.0, 12.0];

/// A window with a side under this is given no frame (the slices of a tiny
/// window are degenerate).
pub const MIN_SIDE: u32 = 32;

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
    pub fn aspect(&self) -> f32 {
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
    /// The sidecar's `extend` lines and `extend_max`, in these pixels.
    pub extend: Vec<ExtendLine>,
    pub extend_max: Option<f32>,
    /// The sidecar's `trim`, in these pixels: what each side may lose in a tall window.
    pub trim: f32,
}

impl Art {
    /// The art pixels each side may lose: `trim`, never past the picture's window.
    pub fn trim_room(&self) -> f32 {
        self.trim.min(self.win.x0).min(self.size[0] as f32 - self.win.x1).max(0.0)
    }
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

/// A sidecar `image` file, decoded (PNG, WebP or JPEG; its alpha kept) and
/// scaled down once so no side is over `IMAGE_SIDE`.
pub fn load_image(path: &Path) -> Result<crate::art::Picture, String> {
    load_image_bytes(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// [`load_image`] of a picture already in memory.
pub fn load_image_bytes(bytes: &[u8]) -> Result<crate::art::Picture, String> {
    let pic = crate::art::decode_file(bytes)?;
    if pic.size[0] == 0 || pic.size[1] == 0 || pic.size[0] * pic.size[1] * 4 != pic.rgba.len() {
        return Err("the picture has no pixels".into());
    }
    let k = (IMAGE_SIDE as f32 / pic.size[0].max(pic.size[1]) as f32).min(1.0);
    if k >= 1.0 {
        return Ok(pic);
    }
    let to = [(pic.size[0] as f32 * k).round().max(1.0) as usize, (pic.size[1] as f32 * k).round().max(1.0) as usize];
    Ok(crate::art::Picture { size: to, rgba: resample(&pic.rgba, pic.size, to) })
}

/// A wing or marquee picture from `dir`, refused unless its shape (width over height) is
/// within `shape`, scaled down once so no side is over `EXTRA_SIDE`. With the size it was
/// decoded at. The player and `remodel bezel check --placement` both load them here.
pub fn load_extra(dir: &Path, name: &str, shape: [f32; 2]) -> Result<(crate::art::Picture, [u32; 2]), String> {
    let bytes = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
    load_extra_bytes(name, &bytes, shape)
}

/// [`load_extra`] of a picture already in memory, `name` for what is said of it.
pub fn load_extra_bytes(name: &str, bytes: &[u8], shape: [f32; 2]) -> Result<(crate::art::Picture, [u32; 2]), String> {
    let pic = crate::art::decode_file(bytes).map_err(|e| format!("{name}: {e}"))?;
    let ar = pic.size[0] as f32 / pic.size[1].max(1) as f32;
    if !(shape[0]..=shape[1]).contains(&ar) {
        return Err(format!(
            "{name}: {}x{} is not a shape for this use (width over height {:.2} to {:.2})",
            pic.size[0], pic.size[1], shape[0], shape[1]
        ));
    }
    let decoded = [pic.size[0] as u32, pic.size[1] as u32];
    let k = (EXTRA_SIDE as f32 / pic.size[0].max(pic.size[1]) as f32).min(1.0);
    if k >= 1.0 {
        return Ok((pic, decoded));
    }
    let to = [(pic.size[0] as f32 * k).round().max(1.0) as usize, (pic.size[1] as f32 * k).round().max(1.0) as usize];
    Ok((crate::art::Picture { size: to, rgba: resample(&pic.rgba, pic.size, to) }, decoded))
}

/// Why a file in the bezels folder is not used as a frame, or the frame.
/// The sidecar's notes (lines that did not read) are logged as `bezel:` lines.
pub fn load_art(path: &Path) -> Result<(Art, Sidecar), String> {
    let (art, sidecar, notes) = load_art_notes(path)?;
    let side = path.with_extension("txt");
    for n in notes {
        eprintln!("bezel: {}: {n}", side.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned()));
    }
    Ok((art, sidecar))
}

/// [`load_art`] without logging: the frame, its sidecar, and the sidecar's
/// notes (the lines that did not read), for a caller that reports them
/// itself (`remodel bezel check`).
pub fn load_art_notes(path: &Path) -> Result<(Art, Sidecar, Vec<String>), String> {
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    let text = std::fs::read_to_string(path.with_extension("txt")).ok();
    load_art_bytes(&name, &bytes, text.as_deref())
}

/// [`load_art_notes`] from the file's bytes and its sidecar's text (None: no sidecar), for
/// a frame that is not a file on disk (the player's built-in ones).
pub fn load_art_bytes(
    name: &str,
    bytes: &[u8],
    sidecar_text: Option<&str>,
) -> Result<(Art, Sidecar, Vec<String>), String> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return Err(format!(
            "{name}: a JPEG has no transparency, so it has no window to show the game in (use PNG or WebP for a frame)"
        ));
    }
    let pic = crate::art::decode_file(bytes).map_err(|e| format!("{name}: {e}"))?;
    let (mut sidecar, notes) = match sidecar_text {
        Some(t) => Sidecar::parse(t),
        None => (Sidecar::default(), Vec::new()),
    };
    let decoded_w = pic.size[0].max(1) as f32;
    let mut art = from_pixels(name, pic.size, pic.rgba, sidecar.window)?;
    let k = art.size[0] as f32 / decoded_w;
    art.extend = sidecar
        .extend
        .iter()
        .map(|l| ExtendLine {
            band: match l.band {
                crate::sidecar::ExtendBand::Rows(a, b) => crate::sidecar::ExtendBand::Rows(a * k, b * k),
                b => b,
            },
            spans: l.spans.iter().map(|s| s.map(|v| v * k)).collect(),
            tile: l.tile,
        })
        .collect();
    art.extend_max = sidecar.extend_max;
    art.trim = sidecar.trim.unwrap_or(0.0) * k;
    // The lamps and images are in the art's pixels as decoded, like `window` and `keep`.
    if k != 1.0 {
        let spec = std::sync::Arc::make_mut(&mut sidecar.spec);
        // (A box `on left|right` is in a wing's pixels: not the art's, not scaled with it.)
        spec.lamps.iter_mut().filter(|l| l.wing.is_none()).for_each(|l| l.rect = l.rect.map(|v| v * k));
        spec.images.iter_mut().filter(|i| i.wing.is_none()).for_each(|i| i.rect = i.rect.map(|v| v * k));
    }
    if art.win.aspect() < 0.2 || art.win.aspect() > 8.0 {
        return Err(format!("{name}: the window's shape is not a picture's"));
    }
    art.avg = art.avg.map(|c| c.clamp(0.0, 255.0));
    Ok((art, sidecar, notes))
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
    Ok(Art { size, rgba, win, avg, extend: Vec::new(), extend_max: None, trim: 0.0 })
}

/// The names a game's frame may have, best first, without extension: the
/// game's scope chain (`romset::scopes`: its set, `kind-<cabinet>`, its
/// board revision, its board family, `default`), with the game's parent set
/// (and a variant's title) tried straight after the game itself.
pub fn stems(game: &romset::scopes::GameKey) -> Vec<String> {
    let mut v = game.chain_names();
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
pub fn files(dir: &Path, game: &romset::scopes::GameKey) -> Vec<PathBuf> {
    stems(game)
        .iter()
        .flat_map(|stem| ["png", "webp", "jpg", "jpeg"].into_iter().map(move |e| dir.join(format!("{stem}.{e}"))))
        .filter(|p| p.is_file())
        .collect()
}
