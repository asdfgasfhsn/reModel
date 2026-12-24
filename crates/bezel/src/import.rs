//! `remodel bezel import`: a RetroArch overlay the user already has, turned
//! into a reModel bezel frame (a PNG with a see-through window and a
//! sidecar with a `window =` line).
//!
//! The overlay format was learnt from RetroArch's public documentation and
//! from the files themselves, nothing else:
//! - <https://docs.libretro.com/development/retroarch/input/overlay/>
//!   (`overlays`, `overlayN_overlay`, `overlayN_name`, `overlayN_full_screen`,
//!   `overlayN_rect`, `overlayN_normalized`; image paths relative to the cfg,
//!   absolute paths as given, `~/` for the home folder)
//! - <https://docs.libretro.com/guides/libretro-overlays/> (a game's own
//!   config naming its overlay with `input_overlay`)
//!
//! The documentation pages reachable did not describe the custom viewport
//! keys (`custom_viewport_x`, `_y`, `_width`, `_height`, in pixels of the
//! screen, from its top left), the screen size (`video_fullscreen_x`, `_y`)
//! or `aspect_ratio_index` and `video_aspect_ratio`; they are read as they
//! stand in config files, and said in the docs as unconfirmed. The descriptors (buttons, hit boxes) are not read: the overlay's
//! image and where the game's picture goes are all a bezel needs.
//!
//! The converter reads the user's files and writes only the output folder.

use std::path::{Path, PathBuf};

use crate::{art, check, frame, names, sidecar};

/// The most of a cfg that is read (a cfg is a few kilobytes).
const MAX_CFG_BYTES: u64 = 1 << 20;
/// The most overlays of one cfg that are looked at.
const MAX_OVERLAYS: usize = 64;
/// The share of its box a see-through area must fill to be taken as a window.
const CLEAN_RECT: f64 = 0.95;
/// A window covering this share of the image is not a window in a frame.
const WHOLE_IMAGE: f32 = 0.97;

/// What to do.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// A set name: the output is named after the game's id.
    pub game: Option<String>,
    /// The output's name (without extension).
    pub name: Option<String>,
    /// The output folder.
    pub out: PathBuf,
    pub force: bool,
    pub dry_run: bool,
    /// Snap a window that is not about 4:3 to the largest 4:3 inside it.
    pub fit_4x3: bool,
    /// The screen the cfg's viewport is in, pixels (else the cfg's
    /// `video_fullscreen_x/y`, else the image's size).
    pub screen: Option<[usize; 2]>,
    /// The viewport as `x, y, width, height` in screen pixels, over the cfg's.
    pub viewport: Option<[f64; 4]>,
}

/// What was done (or, on a dry run, would be).
#[derive(Debug)]
pub struct Outcome {
    /// What was found and decided, in order, one line each.
    pub notes: Vec<String>,
    pub png: PathBuf,
    pub txt: PathBuf,
    /// The window in the written image's pixels: x, y, width, height.
    pub window: [usize; 4],
    pub size: [usize; 2],
    /// The check of the written files (None on a dry run).
    pub report: Option<check::Report>,
}

/// The first value of the set name or the file stem as the output's name.
fn output_name(src: &Path, o: &Options) -> Result<String, String> {
    if o.game.is_some() && o.name.is_some() {
        return Err("--game and --name both name the output: give one".into());
    }
    let name = if let Some(g) = &o.game {
        romset::games::find(g).map_err(|e| e.to_string())?.id.to_string()
    } else if let Some(n) = &o.name {
        n.clone()
    } else {
        src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    };
    let bad = name.is_empty()
        || name.starts_with('.')
        || name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        || name.chars().any(|c| c.is_control())
        || name.ends_with(['.', ' '])
        || name.len() > 100;
    if bad {
        return Err(format!("{name:?} cannot be a file name (no < > : \" / \\ | ? * or control characters, no leading dot or trailing dot or space): give one with --name or --game"));
    }
    Ok(name)
}

/// `key = value` lines of an overlay or game cfg: keys lower-cased, a quoted
/// value without its quotes, `#` comments dropped.
pub fn parse_cfg(text: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, val)) = line.split_once('=') else { continue };
        let val = val.trim();
        let val = if let Some(rest) = val.strip_prefix('"') {
            rest.split('"').next().unwrap_or("").to_string()
        } else {
            val.split(" #").next().unwrap_or("").trim().to_string()
        };
        v.push((k.trim().to_ascii_lowercase(), val));
    }
    v
}

fn get<'a>(cfg: &'a [(String, String)], key: &str) -> Option<&'a str> {
    cfg.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn truthy(v: &str) -> bool {
    matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}

/// An image path from a cfg, resolved against the cfg's folder as the
/// documentation says. Windows separators are read as separators; `..` is
/// followed (the files are the user's own; the converter says where the path
/// ended up). A drive letter (but on Windows), a UNC path and `~` cannot be resolved here and
/// are refused (copy the image next to the cfg); an absolute path is used as
/// written.
pub fn resolve_path(base: &Path, raw: &str) -> Result<PathBuf, String> {
    let p = raw.trim().replace('\\', "/");
    if p.is_empty() {
        return Err("an empty image path".into());
    }
    if p.contains('\0') || p.chars().any(|c| c.is_control()) {
        return Err(format!("the image path {raw:?} has control characters"));
    }
    let drive = p.as_bytes().get(1) == Some(&b':') && !(cfg!(windows) && Path::new(&p).is_absolute());
    if p.starts_with("//") || drive {
        return Err(format!("the image path {raw} is a Windows drive or network path; copy the image next to the cfg"));
    }
    if p.starts_with('~') {
        return Err(format!(
            "the image path {raw} starts with ~, which is not expanded here; use a path next to the cfg"
        ));
    }
    let p = PathBuf::from(p);
    Ok(if p.is_absolute() { p } else { base.join(p) })
}

fn is_image_name(p: &Path) -> bool {
    p.extension().is_some_and(|e| names::EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// `path` is a regular file (not a pipe, a device or a folder, which could
/// block or never end when opened and read).
fn regular_file(path: &Path) -> Result<(), String> {
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => Ok(()),
        Ok(_) => Err(format!("{}: not a regular file", path.display())),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn read_cfg(path: &Path) -> Result<Vec<(String, String)>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{}: not a file", path.display()));
    }
    if meta.len() > MAX_CFG_BYTES {
        return Err(format!("{}: {} bytes is too large for a cfg", path.display(), meta.len()));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.contains(&0) {
        return Err(format!("{}: neither an image nor a text cfg", path.display()));
    }
    Ok(parse_cfg(&String::from_utf8_lossy(&bytes)))
}

/// The overlay cfg's chosen image and what it said about it.
struct Chosen {
    image: PathBuf,
    full_screen: Option<bool>,
}

fn choose_overlay(cfg_path: &Path, cfg: &[(String, String)], notes: &mut Vec<String>) -> Result<Chosen, String> {
    let base = cfg_path.parent().unwrap_or(Path::new("."));
    let count = get(cfg, "overlays").and_then(|v| v.parse::<usize>().ok());
    let limit = count.unwrap_or(MAX_OVERLAYS).clamp(1, MAX_OVERLAYS);
    let mut found: Vec<(usize, String)> = Vec::new();
    for i in 0..limit {
        if let Some(v) = get(cfg, &format!("overlay{i}_overlay")) {
            found.push((i, v.to_string()));
        }
    }
    if found.is_empty() {
        return Err(format!(
            "{}: no overlayN_overlay line, so no overlay image (is this an overlay cfg? a game's own config names one with input_overlay)",
            cfg_path.display()
        ));
    }
    if found.len() > 1 {
        notes.push(format!("the cfg has {} overlays; taking the first landscape one", found.len()));
    }
    let mut first_err: Option<String> = None;
    let mut portrait: Option<(usize, PathBuf)> = None;
    for (i, raw) in &found {
        let named_portrait = get(cfg, &format!("overlay{i}_name")).is_some_and(|n| {
            n.to_ascii_lowercase().contains("portrait") || n.to_ascii_lowercase().contains("vertical")
        });
        let path = match resolve_path(base, raw) {
            Ok(p) => p,
            Err(e) => {
                first_err.get_or_insert(format!("overlay {i}: {e}"));
                continue;
            }
        };
        if !is_image_name(&path) {
            first_err.get_or_insert(format!("overlay {i}: {} is not a png, webp, jpg or jpeg file", path.display()));
            continue;
        }
        if let Err(e) = regular_file(&path) {
            first_err.get_or_insert(format!("overlay {i}: {e}"));
            continue;
        }
        let head = std::fs::File::open(&path).and_then(|mut f| {
            use std::io::Read;
            let mut b = vec![0u8; 64 * 1024];
            let n = f.read(&mut b)?;
            b.truncate(n);
            Ok(b)
        });
        let size = match head {
            Ok(b) => art::header_size(&b),
            Err(e) => {
                first_err.get_or_insert(format!("overlay {i}: {}: {e}", path.display()));
                continue;
            }
        };
        let tall = size.is_some_and(|[w, h]| h > w);
        if named_portrait || tall {
            portrait.get_or_insert((*i, path));
            continue;
        }
        if found.len() > 1 {
            notes.push(format!("using overlay {i}"));
        }
        let fs = get(cfg, &format!("overlay{i}_full_screen")).map(truthy);
        if let Some(r) = get(cfg, &format!("overlay{i}_rect")) {
            let nums: Vec<f64> = r.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if nums != [0.0, 0.0, 1.0, 1.0] {
                notes.push(format!("overlay{i}_rect = {r} is not read (the image is used whole)"));
            }
        }
        return Ok(Chosen { image: path, full_screen: fs });
    }
    if let Some((i, path)) = portrait {
        notes.push(format!("only a portrait overlay was found (overlay {i}); using it"));
        let fs = get(cfg, &format!("overlay{i}_full_screen")).map(truthy);
        return Ok(Chosen { image: path, full_screen: fs });
    }
    Err(first_err.unwrap_or_else(|| "no usable overlay image".into()))
}

fn viewport_of(cfg: &[(String, String)]) -> Option<[f64; 4]> {
    let n = |k: &str| get(cfg, k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
    let (x, y, w, h) =
        (n("custom_viewport_x")?, n("custom_viewport_y")?, n("custom_viewport_width")?, n("custom_viewport_height")?);
    (w > 0.0 && h > 0.0).then_some([x, y, w, h])
}

/// Write `bytes` to a file that is new: `create_new` refuses what exists
/// (and a symbolic link, dangling or not). With `force` an existing plain
/// file is removed first; a symbolic link never is written through.
fn write_new(path: &Path, bytes: &[u8], force: bool) -> Result<(), String> {
    use std::io::Write;
    if force {
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{} is a symbolic link; not writing through it", path.display()));
            }
            Ok(m) if m.is_file() => std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?,
            Ok(_) => return Err(format!("{} exists and is not a plain file", path.display())),
            Err(_) => {}
        }
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} exists; nothing written (--force overwrites)", path.display())
        } else {
            format!("{}: {e}", path.display())
        }
    })?;
    f.write_all(bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The see-through window of an image, `[x0, y0, x1, y1]` in its pixels
/// (alpha under 50% is see-through), or None when there is none. The player's
/// own search (`frame::find_window`, at half size) finds the area; here its
/// box is refined at full size, and when the area does not fill its box (a
/// thin see-through line out to the edge, a decoration inside the hole) the
/// largest rectangle of see-through pixels in the box is taken instead.
fn alpha_window(w: usize, h: usize, rgba: &[u8], notes: &mut Vec<String>) -> Option<[usize; 4]> {
    let found = frame::find_window(w, h, rgba)?;
    let clear = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3] < 128;
    let (mut x0, mut y0) = ((found.x0 as usize).min(w - 1), (found.y0 as usize).min(h - 1));
    let (mut x1, mut y1) = ((found.x1 as usize).clamp(x0 + 1, w), (found.y1 as usize).clamp(y0 + 1, h));
    let in_box = (x0..x1).map(|x| (y0..y1).filter(|&y| clear(x, y)).count()).sum::<usize>();
    let ratio = in_box as f64 / ((x1 - x0) * (y1 - y0)) as f64;
    if ratio < CLEAN_RECT {
        // Largest all-clear rectangle in the box: rows of histograms.
        let bw = x1 - x0;
        let mut height = vec![0usize; bw];
        let mut best = (0usize, [x0, y0, x0, y0]);
        for y in y0..y1 {
            for (i, hgt) in height.iter_mut().enumerate() {
                *hgt = if clear(x0 + i, y) { *hgt + 1 } else { 0 };
            }
            // Stack of (start, height) for the largest rectangle under this row's histogram.
            let mut stack: Vec<(usize, usize)> = Vec::new();
            for (i, cur) in height.iter().copied().chain(std::iter::once(0)).enumerate() {
                let mut start = i;
                while let Some(&(s, hh)) = stack.last() {
                    if hh <= cur {
                        break;
                    }
                    stack.pop();
                    let area = hh * (i - s);
                    if area > best.0 {
                        best = (area, [x0 + s, y + 1 - hh, x0 + i, y + 1]);
                    }
                    start = s;
                }
                if stack.last().is_none_or(|&(_, hh)| hh < cur) {
                    stack.push((start, cur));
                }
            }
        }
        if best.0 == 0 {
            return None;
        }
        notes.push(format!(
            "window: the see-through area fills {:.0}% of its box, so it is not a clean rectangle; the largest clear rectangle in it is used (check it, or give --viewport)",
            ratio * 100.0
        ));
        return Some(best.1);
    }
    // Refine the half-size box at full size: an edge line belongs to the
    // window when at least half of it is see-through.
    let row = |y: usize, xa: usize, xb: usize| (xa..xb).filter(|&x| clear(x, y)).count() * 2 >= xb - xa;
    let col = |x: usize, ya: usize, yb: usize| (ya..yb).filter(|&y| clear(x, y)).count() * 2 >= yb - ya;
    for _ in 0..3 {
        if y0 > 0 && row(y0 - 1, x0, x1) {
            y0 -= 1;
        }
        if y1 < h && row(y1, x0, x1) {
            y1 += 1;
        }
        if x0 > 0 && col(x0 - 1, y0, y1) {
            x0 -= 1;
        }
        if x1 < w && col(x1, y0, y1) {
            x1 += 1;
        }
    }
    for _ in 0..4 {
        if y1 - y0 > 2 && !row(y0, x0, x1) {
            y0 += 1;
        }
        if y1 - y0 > 2 && !row(y1 - 1, x0, x1) {
            y1 -= 1;
        }
        if x1 - x0 > 2 && !col(x0, y0, y1) {
            x0 += 1;
        }
        if x1 - x0 > 2 && !col(x1 - 1, y0, y1) {
            x1 -= 1;
        }
    }
    notes.push("window: the largest see-through (alpha under 50%) area in the image".into());
    Some([x0, y0, x1, y1])
}

/// Import the overlay (or game cfg, or PNG) at `src`.
pub fn import(src: &Path, o: &Options) -> Result<Outcome, String> {
    let mut notes: Vec<String> = Vec::new();
    let name = output_name(src, o)?;
    regular_file(src)?;
    let head = {
        use std::io::Read;
        let mut f = std::fs::File::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
        let mut b = vec![0u8; 16];
        let n = f.read(&mut b).map_err(|e| format!("{}: {e}", src.display()))?;
        b.truncate(n);
        b
    };
    let is_image = head.starts_with(b"\x89PNG")
        || head.starts_with(&[0xFF, 0xD8])
        || (head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP");

    let mut viewport = o.viewport;
    let mut screen = o.screen;
    let image_path;
    if is_image {
        image_path = src.to_path_buf();
        notes.push(format!("source: image {}", src.display()));
    } else {
        let cfg = read_cfg(src)?;
        let (overlay_cfg_path, overlay_cfg, game_cfg) =
            if get(&cfg, "overlay0_overlay").is_some() || get(&cfg, "overlays").is_some() {
                (src.to_path_buf(), cfg, None)
            } else if let Some(io) = get(&cfg, "input_overlay") {
                let p = resolve_path(src.parent().unwrap_or(Path::new(".")), io)?;
                notes.push(format!("game config: its overlay is {}", p.display()));
                if !is_image_name(&p) {
                    let c = read_cfg(&p)?;
                    (p, c, Some(cfg))
                } else {
                    return Err(format!("{}: input_overlay names an image, not an overlay cfg", src.display()));
                }
            } else {
                return Err(format!(
                    "{}: no overlay in it: it has neither overlayN_overlay lines nor an input_overlay line",
                    src.display()
                ));
            };
        notes.push(format!(
            "source: {} {}",
            if game_cfg.is_some() { "game config" } else { "overlay cfg" },
            src.display()
        ));
        let chosen = choose_overlay(&overlay_cfg_path, &overlay_cfg, &mut notes)?;
        image_path = chosen.image;
        let full_screen = chosen.full_screen;
        // The viewport and screen come from the game's config, else the overlay's.
        for c in game_cfg.iter().chain(std::iter::once(&overlay_cfg)) {
            if viewport.is_none() {
                viewport = viewport_of(c);
                if viewport.is_some() {
                    notes.push("custom viewport read from the cfg".into());
                }
            }
            if screen.is_none() {
                let n = |k: &str| get(c, k).and_then(|v| v.parse::<usize>().ok()).filter(|&v| v > 0);
                screen = n("video_fullscreen_x").zip(n("video_fullscreen_y")).map(|(a, b)| [a, b]);
            }
            for k in ["aspect_ratio_index", "video_aspect_ratio"] {
                if let Some(v) = get(c, k) {
                    notes.push(format!("{k} = {v} (reported, not applied)"));
                }
            }
        }
        if o.viewport.is_none() && viewport.is_some() && full_screen != Some(true) {
            notes.push(
                "the overlay is not full_screen, so it is drawn over the game's viewport and the viewport's position says nothing about the image; the see-through area is used instead"
                    .into(),
            );
            viewport = None;
        }
    }

    // The image.
    if !is_image_name(&image_path) && is_image {
        return Err(format!("{}: not a png, webp, jpg or jpeg file name", image_path.display()));
    }
    let meta = std::fs::metadata(&image_path).map_err(|e| format!("image {}: {e}", image_path.display()))?;
    if !meta.is_file() {
        return Err(format!("image {}: not a file", image_path.display()));
    }
    if meta.len() > 256 << 20 {
        return Err(format!("image {}: {} bytes is too large", image_path.display(), meta.len()));
    }
    let bytes = std::fs::read(&image_path).map_err(|e| format!("image {}: {e}", image_path.display()))?;
    let pic = art::decode_file(&bytes).map_err(|e| format!("image {}: {e}", image_path.display()))?;
    drop(bytes);
    let [iw, ih] = pic.size;
    if iw < 64 || ih < 64 {
        return Err(format!("image {}: {iw}x{ih} is too small for a frame", image_path.display()));
    }
    notes.push(format!("image: {} ({iw}x{ih})", image_path.display()));

    // The window.
    let mut win: [f64; 4] = if let Some([vx, vy, vw, vh]) = viewport {
        let [sw, sh] = screen.unwrap_or_else(|| {
            notes.push(
                "no screen size (--screen WxH or video_fullscreen_x/y): taking the image's size as the screen's".into(),
            );
            [iw, ih]
        });
        const FAR: f64 = 1e6;
        if [vx, vy, vw, vh].iter().any(|v| v.abs() > FAR) || sw > FAR as usize || sh > FAR as usize {
            return Err("the viewport or screen size has values far outside any screen (over a million pixels)".into());
        }
        let (kx, ky) = (iw as f64 / sw as f64, ih as f64 / sh as f64);
        notes.push(format!("window: the viewport {vx},{vy} {vw}x{vh} on a {sw}x{sh} screen, scaled to the image"));
        [vx * kx, vy * ky, vw * kx, vh * ky]
    } else {
        match alpha_window(iw, ih, &pic.rgba, &mut notes) {
            Some([x0, y0, x1, y1]) => [x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64],
            None => {
                return Err(format!(
                    "image {}: no see-through window found (it is opaque), and no custom viewport given; give the screen area with --viewport X,Y,W,H --screen WxH, or use an overlay that has a transparent hole",
                    image_path.display()
                ));
            }
        }
    };
    // Into the image, whole pixels.
    let (x0, y0) = (win[0].max(0.0).round(), win[1].max(0.0).round());
    let (x1, y1) = ((win[0] + win[2]).min(iw as f64).round(), (win[1] + win[3]).min(ih as f64).round());
    if x1 <= x0 || y1 <= y0 {
        return Err("the window is outside the image".into());
    }
    win = [x0, y0, x1 - x0, y1 - y0];
    if win[2] * win[3] >= WHOLE_IMAGE as f64 * (iw * ih) as f64 {
        return Err(format!(
            "image {}: the window covers almost the whole image (it is see-through almost everywhere, or the viewport is the whole screen), so there is no frame around it; check the image or give --viewport X,Y,W,H --screen WxH",
            image_path.display()
        ));
    }
    if win[2] < frame::MIN_SIDE as f64 || win[3] < frame::MIN_SIDE as f64 {
        return Err(format!(
            "the window is {}x{} pixels, under {} a side: too small for a frame",
            win[2],
            win[3],
            frame::MIN_SIDE
        ));
    }
    let shape = win[2] / win[3];
    if (shape - 4.0 / 3.0).abs() > 0.05 {
        if o.fit_4x3 {
            let (mut w, mut h) = (win[2], win[3]);
            if shape > 4.0 / 3.0 {
                w = (h * 4.0 / 3.0).round();
            } else {
                h = (w * 3.0 / 4.0).round();
            }
            win = [(win[0] + (win[2] - w) / 2.0).round(), (win[1] + (win[3] - h) / 2.0).round(), w, h];
            notes.push(format!("window: shape {shape:.2} snapped to 4:3 inside it ({}x{})", win[2], win[3]));
        } else {
            notes.push(format!(
                "window: shape {shape:.2} is not 4:3; kept (a 4:3 picture is stretched or boxed in it; --fit-4x3 snaps the window to 4:3)"
            ));
        }
    }

    // Scaled down once to the player's limit; the window with it.
    let (mut rgba, mut size) = (pic.rgba, [iw, ih]);
    if iw.max(ih) > frame::MAX_SIDE {
        let k = frame::MAX_SIDE as f64 / iw.max(ih) as f64;
        size = [(iw as f64 * k).round() as usize, (ih as f64 * k).round() as usize];
        rgba = frame::resample(&rgba, [iw, ih], size);
        win = win.map(|v| (v * k).round());
        win[0] = win[0].min(size[0] as f64 - 1.0);
        win[1] = win[1].min(size[1] as f64 - 1.0);
        win[2] = win[2].min(size[0] as f64 - win[0]);
        win[3] = win[3].min(size[1] as f64 - win[1]);
        notes.push(format!(
            "image: {iw}x{ih} scaled down to {}x{} (the player's limit is {} a side)",
            size[0],
            size[1],
            frame::MAX_SIDE
        ));
    }
    let window = [win[0] as usize, win[1] as usize, win[2] as usize, win[3] as usize];

    // The files.
    let png_path = o.out.join(format!("{name}.png"));
    let txt_path = o.out.join(format!("{name}.txt"));
    let kind = names::classify(&name);
    if o.dry_run {
        match kind {
            names::NameKind::Unknown | names::NameKind::BadKind(_) | names::NameKind::BadBoard(_) => {
                notes.push(format!("warning: the name {name} is not one the player looks up (a set name, kind-<cabinet>, board-<revision> or default)"));
            }
            _ => {}
        }
    }
    for p in [&png_path, &txt_path] {
        match std::fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{} is a symbolic link; not writing through it", p.display()));
            }
            Ok(_) if !o.force => {
                return Err(format!("{} exists; nothing written (--force overwrites)", p.display()));
            }
            _ => {}
        }
    }
    let src_name: String =
        src.file_name().map(|n| n.to_string_lossy().chars().filter(|c| !c.is_control()).collect()).unwrap_or_default();
    let side = format!(
        "# Made by `remodel bezel import` from {src_name}.\n# Overlays have no lamps, so the lighting is off.\nwindow = {},{},{},{}\nlighting = off\n",
        window[0], window[1], window[2], window[3]
    );
    debug_assert!(sidecar::Sidecar::parse(&side).1.is_empty());
    if o.dry_run {
        notes.push(format!("dry run: would write {} and {}", png_path.display(), txt_path.display()));
        return Ok(Outcome { notes, png: png_path, txt: txt_path, window, size, report: None });
    }
    std::fs::create_dir_all(&o.out).map_err(|e| format!("{}: {e}", o.out.display()))?;
    // The sidecar first: if the picture then fails, the sidecar is removed
    // again, so no half of a pair is left.
    write_new(&txt_path, side.as_bytes(), o.force)?;
    if let Err(e) = write_new(&png_path, &png::encode_rgba(size[0], size[1], &rgba), o.force) {
        let _ = std::fs::remove_file(&txt_path);
        return Err(e);
    }
    notes.push(format!("wrote {} and {}", png_path.display(), txt_path.display()));
    let report = check::check(&png_path, o.game.as_deref());
    Ok(Outcome { notes, png: png_path, txt: txt_path, window, size, report: Some(report) })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dir(name: &str) -> Dir {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezel-import").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// An opaque picture with a fully transparent hole (x0, y0, x1, y1).
    fn overlay_png(w: usize, h: usize, hole: Option<[usize; 4]>) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        for p in px.as_chunks_mut::<4>().0 {
            *p = [90, 60, 40, 255];
        }
        if let Some(hole) = hole {
            for y in hole[1]..hole[3] {
                for x in hole[0]..hole[2] {
                    px[(y * w + x) * 4 + 3] = 0;
                }
            }
        }
        png::encode_rgba(w, h, &px)
    }

    fn opts(out: &Path) -> Options {
        Options { out: out.to_path_buf(), name: Some("topskatr".into()), ..Default::default() }
    }

    /// 640x480 image, 4:3 hole 80,60..560,420 is 480x360.
    fn good(d: &Path) -> PathBuf {
        let p = d.join("shot.png");
        std::fs::write(&p, overlay_png(640, 480, Some([80, 60, 560, 420]))).unwrap();
        p
    }

    fn side(o: &Outcome) -> String {
        std::fs::read_to_string(&o.txt).unwrap()
    }

    #[test]
    fn a_png_with_a_4x3_hole_imports_and_checks_clean() {
        let d = dir("png");
        let src = good(&d.0);
        let o = import(&src, &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.window, [80, 60, 480, 360]);
        assert!(side(&o).contains("window = 80,60,480,360"));
        assert!(side(&o).contains("lighting = off"));
        assert!(side(&o).contains("from shot.png"));
        let r = o.report.unwrap();
        assert_eq!(r.errors(), 0, "{}", r.render());
        assert!(r.mentions("lighting: off"));
        assert!(png::decode(&std::fs::read(&o.png).unwrap()).is_ok());
    }

    #[test]
    fn an_overlay_cfg_with_relative_absolute_and_windows_paths() {
        let d = dir("cfg");
        good(&d.0);
        std::fs::create_dir_all(d.0.join("img")).unwrap();
        std::fs::copy(d.0.join("shot.png"), d.0.join("img/shot.png")).unwrap();
        let abs = d.0.join("shot.png");
        for (i, line) in [
            "overlay0_overlay = shot.png".to_string(),
            "overlay0_overlay = \"img\\shot.png\"".to_string(),
            format!("overlay0_overlay = \"{}\"", abs.display()),
        ]
        .iter()
        .enumerate()
        {
            let cfg = d.0.join(format!("ov{i}.cfg"));
            std::fs::write(&cfg, format!("overlays = 1\n{line}\noverlay0_full_screen = true\noverlay0_descs = 0\n"))
                .unwrap();
            let o = import(&cfg, &Options { name: None, ..opts(&d.0.join(format!("out{i}"))) }).unwrap();
            assert_eq!(o.window, [80, 60, 480, 360], "{line}");
            assert_eq!(o.png.file_name().unwrap().to_string_lossy(), "ov".to_string() + &i.to_string() + ".png");
        }
    }

    #[test]
    fn paths_that_cannot_be_resolved_are_refused_and_dotdot_is_followed() {
        let base = Path::new("/x/y");
        assert_eq!(resolve_path(base, "../a.png").unwrap(), Path::new("/x/y/../a.png"));
        assert_eq!(resolve_path(base, "a\\..\\b.png").unwrap(), Path::new("/x/y/a/../b.png"));
        assert_eq!(resolve_path(base, "C:\\Users\\a.png").is_ok(), cfg!(windows));
        assert!(resolve_path(base, "C:a.png").is_err());
        assert!(resolve_path(base, "~/a.png").is_err());
        assert!(resolve_path(base, "\\\\host\\share\\a.png").is_err());
        assert_eq!(resolve_path(base, "sub\\a.png").unwrap(), Path::new("/x/y/sub/a.png"));
    }

    #[test]
    fn a_game_cfg_with_a_viewport_scales_it_to_the_image() {
        let d = dir("viewport");
        // Opaque 1000x500 art; the screen is 2000x1000, the viewport 400,100 1200x800 -> 4:3? no: 3:2
        std::fs::write(d.0.join("art.png"), overlay_png(1000, 500, None)).unwrap();
        std::fs::write(d.0.join("art.cfg"), "overlays = 1\noverlay0_overlay = art.png\noverlay0_full_screen = true\n")
            .unwrap();
        std::fs::write(
            d.0.join("game.cfg"),
            "input_overlay = \"art.cfg\"\ncustom_viewport_x = \"400\"\ncustom_viewport_y = \"100\"\ncustom_viewport_width = \"1200\"\n\
             custom_viewport_height = \"900\"\nvideo_fullscreen_x = \"2000\"\nvideo_fullscreen_y = \"1000\"\naspect_ratio_index = \"23\"\n",
        )
        .unwrap();
        let o = import(&d.0.join("game.cfg"), &opts(&d.0.join("out"))).unwrap();
        // x 200, y 50, w 600, h 450 (4:3).
        assert_eq!(o.window, [200, 50, 600, 450]);
        assert!(o.notes.iter().any(|n| n.contains("aspect_ratio_index = 23")));
        let r = o.report.unwrap();
        assert_eq!(r.errors(), 0, "{}", r.render());
        // And a screen given on the command line.
        let o2 = import(
            &d.0.join("art.cfg"),
            &Options {
                viewport: Some([400.0, 100.0, 1200.0, 900.0]),
                screen: Some([2000, 1000]),
                ..opts(&d.0.join("out2"))
            },
        )
        .unwrap();
        assert_eq!(o2.window, [200, 50, 600, 450]);
    }

    #[test]
    fn an_off_shape_hole_is_kept_or_snapped_to_4x3() {
        let d = dir("shape");
        let src = d.0.join("wide.png");
        std::fs::write(&src, overlay_png(800, 400, Some([100, 50, 700, 350]))).unwrap(); // 600x300 = 2:1
        let kept = import(&src, &opts(&d.0.join("a"))).unwrap();
        assert_eq!(kept.window, [100, 50, 600, 300]);
        assert!(kept.notes.iter().any(|n| n.contains("is not 4:3")));
        let snapped = import(&src, &Options { fit_4x3: true, ..opts(&d.0.join("b")) }).unwrap();
        assert_eq!(snapped.window, [200, 50, 400, 300]);
        assert!(snapped.report.unwrap().errors() == 0);
    }

    #[test]
    fn no_hole_and_no_viewport_is_an_error_and_so_is_alpha_everywhere() {
        let d = dir("nohole");
        let src = d.0.join("solid.png");
        std::fs::write(&src, overlay_png(640, 480, None)).unwrap();
        let e = import(&src, &opts(&d.0.join("out"))).unwrap_err();
        assert!(e.contains("no see-through window"), "{e}");
        assert!(!d.0.join("out").exists());
        let clear = d.0.join("clear.png");
        std::fs::write(&clear, overlay_png(640, 480, Some([0, 0, 640, 480]))).unwrap();
        let e = import(&clear, &opts(&d.0.join("out"))).unwrap_err();
        assert!(e.contains("almost the whole image"), "{e}");
    }

    #[test]
    fn the_first_landscape_overlay_is_taken_and_said() {
        let d = dir("multi");
        std::fs::write(d.0.join("tall.png"), overlay_png(480, 640, Some([40, 100, 440, 400]))).unwrap();
        std::fs::write(d.0.join("wide.png"), overlay_png(640, 480, Some([80, 60, 560, 420]))).unwrap();
        std::fs::write(
            d.0.join("m.cfg"),
            "overlays = 3\noverlay0_overlay = tall.png\noverlay0_name = portrait\noverlay1_overlay = wide.png\noverlay2_overlay = tall.png\n",
        )
        .unwrap();
        let o = import(&d.0.join("m.cfg"), &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.size, [640, 480]);
        assert!(o.notes.iter().any(|n| n.contains("3 overlays") && n.contains("first landscape")));
        assert!(o.notes.iter().any(|n| n.contains("using overlay 1")));
    }

    #[test]
    fn an_oversized_image_is_scaled_and_the_window_with_it() {
        let d = dir("big");
        let src = d.0.join("big.png");
        std::fs::write(&src, overlay_png(8192, 700, Some([3896, 200, 4296, 500]))).unwrap();
        let o = import(&src, &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.size, [4096, 350]);
        assert_eq!(o.window, [1948, 100, 200, 150]);
        assert!(o.notes.iter().any(|n| n.contains("scaled down")));
        let r = o.report.unwrap();
        assert_eq!(r.errors(), 0, "{}", r.render());
        // Over the decoder's cap: refused, not decoded.
        let huge = d.0.join("huge.png");
        let mut b = overlay_png(64, 64, None);
        b[16..20].copy_from_slice(&20000u32.to_be_bytes());
        std::fs::write(&huge, b).unwrap();
        assert!(import(&huge, &opts(&d.0.join("out3"))).is_err());
    }

    #[test]
    fn an_existing_output_is_refused_without_force() {
        let d = dir("force");
        let src = good(&d.0);
        let out = d.0.join("out");
        import(&src, &opts(&out)).unwrap();
        let before = std::fs::read(out.join("topskatr.png")).unwrap();
        std::fs::write(out.join("topskatr.txt"), "# mine\n").unwrap();
        let e = import(&src, &opts(&out)).unwrap_err();
        assert!(e.contains("exists") && e.contains("--force"), "{e}");
        assert_eq!(std::fs::read_to_string(out.join("topskatr.txt")).unwrap(), "# mine\n");
        assert_eq!(std::fs::read(out.join("topskatr.png")).unwrap(), before);
        import(&src, &Options { force: true, ..opts(&out) }).unwrap();
        assert!(std::fs::read_to_string(out.join("topskatr.txt")).unwrap().contains("window ="));
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let d = dir("dry");
        let src = good(&d.0);
        let out = d.0.join("out");
        let o = import(&src, &Options { dry_run: true, name: Some("my-frame".into()), ..opts(&out) }).unwrap();
        assert!(!out.exists());
        assert!(o.report.is_none());
        assert!(o.notes.iter().any(|n| n.contains("dry run")));
        assert!(o.notes.iter().any(|n| n.contains("not one the player looks up")));
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        let d = dir("bad");
        let o = opts(&d.0.join("out"));
        assert!(import(&d.0.join("missing.cfg"), &o).is_err());
        std::fs::write(d.0.join("no.cfg"), "input_overlay_enable = true\n").unwrap();
        assert!(import(&d.0.join("no.cfg"), &o).unwrap_err().contains("no overlay"));
        std::fs::write(d.0.join("noimg.cfg"), "overlays = 1\noverlay0_overlay = gone.png\n").unwrap();
        assert!(import(&d.0.join("noimg.cfg"), &o).is_err());
        std::fs::write(d.0.join("fake.png"), b"\x89PNG\r\n\x1a\nnot really").unwrap();
        assert!(import(&d.0.join("fake.png"), &o).is_err());
        std::fs::write(d.0.join("bin.cfg"), [0u8, 1, 2, 3]).unwrap();
        assert!(import(&d.0.join("bin.cfg"), &o).is_err());
        std::fs::write(d.0.join("notimg.cfg"), "overlays = 1\noverlay0_overlay = a.cfg\n").unwrap();
        assert!(import(&d.0.join("notimg.cfg"), &o).is_err());
        assert!(import(
            &d.0.join("fake.png"),
            &Options { game: Some("topskatr".into()), name: Some("x".into()), ..o.clone() }
        )
        .is_err());
        assert!(!d.0.join("out").exists());
    }

    #[test]
    fn game_names_the_output_after_the_set() {
        let d = dir("game");
        let src = good(&d.0);
        let o = import(&src, &Options { name: None, game: Some("topskatr".into()), ..opts(&d.0.join("out")) }).unwrap();
        assert!(o.png.ends_with("topskatr.png"));
        assert!(
            import(&src, &Options { name: None, game: Some("nosuchgame".into()), ..opts(&d.0.join("o2")) }).is_err()
        );
    }

    /// A 4:3 hole, 480x360 at 80,60, in 640x480 plus a see-through line from
    /// the hole to the image's edge.
    #[test]
    fn a_hole_with_a_line_to_the_edge_is_cut_to_the_clean_rectangle() {
        let d = dir("line");
        let (w, h) = (640usize, 480usize);
        let mut px = vec![255u8; w * h * 4];
        let mut clear = |x0: usize, y0: usize, x1: usize, y1: usize| {
            for y in y0..y1 {
                for x in x0..x1 {
                    px[(y * w + x) * 4 + 3] = 0;
                }
            }
        };
        clear(80, 60, 560, 420);
        clear(560, 200, 640, 204);
        let src = d.0.join("line.png");
        std::fs::write(&src, png::encode_rgba(w, h, &px)).unwrap();
        let o = import(&src, &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.window, [80, 60, 480, 360]);
        assert!(o.notes.iter().any(|n| n.contains("not a clean rectangle")));
    }

    /// A bigger see-through area away from the middle does not win over the
    /// hole in the middle.
    #[test]
    fn a_bigger_decoration_does_not_replace_the_hole() {
        let d = dir("deco");
        let (w, h) = (800usize, 600usize);
        let mut px = vec![255u8; w * h * 4];
        for (x0, y0, x1, y1) in [(250, 200, 550, 425), (10, 10, 120, 590)] {
            for y in y0..y1 {
                for x in x0..x1 {
                    px[(y * w + x) * 4 + 3] = 0;
                }
            }
        }
        let src = d.0.join("deco.png");
        std::fs::write(&src, png::encode_rgba(w, h, &px)).unwrap();
        let o = import(&src, &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.window, [250, 200, 300, 225]);
    }

    #[test]
    fn a_odd_edge_is_found_at_full_size_and_a_tiny_window_is_said() {
        let d = dir("odd");
        let src = d.0.join("odd.png");
        std::fs::write(&src, overlay_png(641, 481, Some([81, 61, 561, 421]))).unwrap();
        let o = import(&src, &opts(&d.0.join("out"))).unwrap();
        assert_eq!(o.window, [81, 61, 480, 360]);
        let tiny = d.0.join("tiny.png");
        std::fs::write(&tiny, overlay_png(640, 480, Some([100, 100, 120, 115]))).unwrap();
        let e = import(&tiny, &opts(&d.0.join("out2"))).unwrap_err();
        assert!(e.contains("too small"), "{e}");
    }

    #[test]
    fn a_viewport_over_the_whole_image_or_far_off_is_an_error() {
        let d = dir("vp");
        let src = d.0.join("opaque.png");
        std::fs::write(&src, overlay_png(640, 480, None)).unwrap();
        let whole =
            Options { viewport: Some([0.0, 0.0, 1920.0, 1080.0]), screen: Some([1920, 1080]), ..opts(&d.0.join("a")) };
        assert!(import(&src, &whole).unwrap_err().contains("almost the whole image"));
        let far =
            Options { viewport: Some([1e30, 0.0, 1e30, 100.0]), screen: Some([1920, 1080]), ..opts(&d.0.join("b")) };
        let e = import(&src, &far).unwrap_err();
        assert!(e.contains("far outside") && e.len() < 200, "{e}");
        let off = Options {
            viewport: Some([5000.0, 5000.0, 400.0, 300.0]),
            screen: Some([1920, 1080]),
            ..opts(&d.0.join("c"))
        };
        assert!(import(&src, &off).unwrap_err().contains("outside the image"));
    }

    #[test]
    fn names_with_characters_windows_refuses_are_refused() {
        let d = dir("names");
        let src = good(&d.0);
        for bad in ["a:b", "a<b", "a|b", "a?b", "a*b", "a\"b", "a.", "con\tent"] {
            let o = Options { name: Some(bad.into()), ..opts(&d.0.join("out")) };
            assert!(import(&src, &o).is_err(), "{bad}");
        }
        assert!(!d.0.join("out").exists());
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_never_written_through() {
        let d = dir("symlink");
        let src = good(&d.0);
        let out = d.0.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let victim = d.0.join("victim.txt");
        // A dangling link, without and with --force.
        std::os::unix::fs::symlink(&victim, out.join("topskatr.txt")).unwrap();
        let e = import(&src, &opts(&out)).unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        let e = import(&src, &Options { force: true, ..opts(&out) }).unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        assert!(!victim.exists());
        assert!(!out.join("topskatr.png").exists());
        // A link to a real file, with --force.
        std::fs::remove_file(out.join("topskatr.txt")).unwrap();
        std::fs::write(&victim, "keep").unwrap();
        std::os::unix::fs::symlink(&victim, out.join("topskatr.png")).unwrap();
        let e = import(&src, &Options { force: true, ..opts(&out) }).unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        assert!(!out.join("topskatr.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_is_refused_not_opened() {
        let d = dir("fifo");
        let fifo = d.0.join("pipe.png");
        let ok = std::process::Command::new("mkfifo").arg(&fifo).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return;
        }
        let e = import(&fifo, &opts(&d.0.join("out"))).unwrap_err();
        assert!(e.contains("not a regular file"), "{e}");
        std::fs::write(d.0.join("f.cfg"), "overlays = 1\noverlay0_overlay = pipe.png\n").unwrap();
        assert!(import(&d.0.join("f.cfg"), &opts(&d.0.join("out"))).is_err());
        let fifo_cfg = d.0.join("pipe.cfg");
        std::process::Command::new("mkfifo").arg(&fifo_cfg).status().unwrap();
        assert!(import(&fifo_cfg, &opts(&d.0.join("out"))).is_err());
    }
}
