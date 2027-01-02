//! `remodel bezel check`: a frame image and its sidecar read by the player's
//! own code (`frame::load_art_notes`, `Sidecar::parse`), and what is wrong
//! or odd about them said in one report (docs/bezel-art.md, "Check it").

use std::path::Path;

use crate::names::{self, NameKind};
use crate::sidecar::Sidecar;
use crate::{art, frame, spec};

/// How serious a line of the report is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// What was read.
    Info,
    /// Works, but probably not what was meant.
    Warning,
    /// The player would skip or refuse it; the exit status is non-zero.
    Error,
}

/// One line of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub level: Level,
    pub text: String,
}

/// What `check` found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub lines: Vec<Line>,
}

impl Report {
    fn info(&mut self, text: impl Into<String>) {
        self.lines.push(Line { level: Level::Info, text: text.into() });
    }

    fn warn(&mut self, text: impl Into<String>) {
        self.lines.push(Line { level: Level::Warning, text: text.into() });
    }

    fn error(&mut self, text: impl Into<String>) {
        self.lines.push(Line { level: Level::Error, text: text.into() });
    }

    pub fn errors(&self) -> usize {
        self.lines.iter().filter(|l| l.level == Level::Error).count()
    }

    pub fn warnings(&self) -> usize {
        self.lines.iter().filter(|l| l.level == Level::Warning).count()
    }

    /// The report as text: information indented, problems prefixed.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for l in &self.lines {
            match l.level {
                Level::Info => out.push_str(&format!("  {}\n", l.text)),
                Level::Warning => out.push_str(&format!("  warning: {}\n", l.text)),
                Level::Error => out.push_str(&format!("  error: {}\n", l.text)),
            }
        }
        out.push_str(&format!("{} errors, {} warnings\n", self.errors(), self.warnings()));
        out
    }

    /// Whether any line contains `needle` (tests).
    pub fn mentions(&self, needle: &str) -> bool {
        self.lines.iter().any(|l| l.text.contains(needle))
    }
}

/// The type of an image file, from its first bytes.
fn format_of(b: &[u8]) -> &'static str {
    if b.starts_with(b"\x89PNG") {
        "PNG"
    } else if b.starts_with(&[0xFF, 0xD8]) {
        "JPEG"
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        "WebP"
    } else {
        "unknown"
    }
}

/// Check the frame at `path` (and `<path without extension>.txt` beside it).
/// `game` is a set name whose signal table the binds are checked against;
/// without it the file's own name is used when it is a set name, else the
/// games of the name's scope are asked.
pub fn check(path: &Path, game: Option<&str>) -> Report {
    let mut r = Report::default();
    // Given the sidecar (`topskatr.txt`), check the image beside it.
    let beside;
    let path = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        match names::EXTENSIONS.iter().map(|e| path.with_extension(e)).find(|p| p.is_file()) {
            Some(p) => {
                beside = p;
                r.info(format!("a sidecar was given: checking the image beside it, {}", beside.display()));
                &beside
            }
            None => {
                r.error(format!("{}: no png, webp, jpg or jpeg with this name beside it", path.display()));
                return r;
            }
        }
    } else {
        path
    };
    let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let ext = path.extension().map_or_else(String::new, |n| n.to_string_lossy().to_ascii_lowercase());

    // The name.
    let kind = names::classify(&stem);
    match &kind {
        NameKind::Set(id) => r.info(format!(
            "name: {stem} is a set name; looked up for {id} and, after a file of their own, for the clones and versions that have {id} as their parent or title"
        )),
        NameKind::Kind(c) => r.info(format!("name: {stem}: looked up for every {} cabinet", c.slug())),
        NameKind::Board(s) => r.info(format!("name: {stem}: looked up for the {s} board scope")),
        NameKind::Default => r.info("name: default: looked up for every game".to_string()),
        NameKind::BadKind(s) => r.error(format!(
            "name: {stem}: {s} is not a cabinet kind, so it is not looked up (kinds: {})",
            names::cabinet_slugs().join(", ")
        )),
        NameKind::BadBoard(s) => r.error(format!(
            "name: {stem}: {s} is not a board name, so it is not looked up (boards: {})",
            names::board_slugs().join(", ")
        )),
        NameKind::Unknown => r.warn(format!(
            "name: {stem} is not a set name, kind-<cabinet>, board-<revision> or default, so it is not looked up; \
             it can still be picked in the Frame row (docs/bezels-reference.md, \"Which frame is used\")"
        )),
    }
    if !names::EXTENSIONS.contains(&ext.as_str()) {
        r.error(format!("name: .{ext} is not png, webp, jpg or jpeg, so it is not looked up"));
    } else if ext != path.extension().map_or_else(String::new, |n| n.to_string_lossy().into_owned()) {
        r.warn(format!("name: the extension {file} is not lower case; the lookup tries .{ext} only in lower case"));
    }

    // The image.
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            r.error(format!("{file}: {e}"));
            return r;
        }
    };
    let mut decoded = None;
    match art::header_size(&bytes) {
        Some([w, h]) => {
            r.info(format!("image: {w}x{h} {}", format_of(&bytes)));
            decoded = Some([w, h]);
            if w.max(h) > art::MAX_FILE_SIDE {
                r.error(format!("image: {w}x{h} is over the {} a side the player decodes", art::MAX_FILE_SIDE));
            } else if w * h > art::MAX_FILE_PIXELS {
                r.error(format!(
                    "image: {w}x{h} is over the {} million pixels the player decodes",
                    art::MAX_FILE_PIXELS / 1_000_000
                ));
            } else if w.max(h) > frame::MAX_SIDE {
                r.warn(format!(
                    "image: over {} a side: the player scales it down once on loading (sidecar coordinates scale with it)",
                    frame::MAX_SIDE
                ));
            }
        }
        None => r.error("image: not a PNG, WebP or JPEG image, or its size cannot be read from its header".to_string()),
    }
    if format_of(&bytes) == "JPEG" {
        r.error("image: a JPEG has no transparency, so it cannot be a frame (use PNG or WebP)".to_string());
    }

    // The sidecar and the window, through the player's loader.
    let side_path = path.with_extension("txt");
    let side_text = std::fs::read_to_string(&side_path).ok();
    let side_name = side_path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let blocked = r.errors() > 0
        && decoded.is_none_or(|[w, h]| w.max(h) > art::MAX_FILE_SIDE || w * h > art::MAX_FILE_PIXELS)
        || format_of(&bytes) == "JPEG";
    let loaded = if blocked { None } else { Some(frame::load_art_notes(path)) };
    // A sidecar that does not exist is not an error.
    let (sidecar, notes) = match &side_text {
        Some(t) => Sidecar::parse(t),
        None => (Sidecar::default(), Vec::new()),
    };
    let mut art_loaded = None;
    match loaded {
        Some(Ok((a, _, _))) => art_loaded = Some(a),
        Some(Err(e)) => r.error(format!("frame: {e}")),
        None => {}
    }
    let k = match (&art_loaded, decoded) {
        (Some(a), Some([w, _])) => a.size[0] as f32 / w.max(1) as f32,
        _ => 1.0,
    };
    if let Some(a) = &art_loaded {
        let un = |v: f32| (v / k).round();
        let win = a.win;
        let (x0, y0, x1, y1) = (un(win.x0), un(win.y0), un(win.x1), un(win.y1));
        let source = if sidecar.window.is_some() {
            format!("from the window line of {side_name}, square corners")
        } else {
            format!("from the alpha, corner radius {}", un(win.r))
        };
        let shape = (x1 - x0) / (y1 - y0).max(1.0);
        r.info(format!("window: x {x0}..{x1}, y {y0}..{y1} ({}x{}), shape {shape:.2}, {source}", x1 - x0, y1 - y0));
        if let Some([w, h]) = decoded {
            let (cx, cy) = ((x0 + x1) / 2.0 / w as f32, (y0 + y1) / 2.0 / h as f32);
            r.info(format!(
                "window: {:.0}% of the width, {:.0}% of the height, centre at {:.0}%,{:.0}%",
                (x1 - x0) / w as f32 * 100.0,
                (y1 - y0) / h as f32 * 100.0,
                cx * 100.0,
                cy * 100.0
            ));
            if (y1 - y0) / (h as f32) < 0.5 {
                r.warn("window: under half the frame's height; the picture is kept at 72% of the window's height by shrinking the borders only to half".to_string());
            }
        }
        let wide = shape;
        if !(0.2..=8.0).contains(&wide) {
            r.error("window: its shape is not a picture's (width over height must be 0.2 to 8)".to_string());
        } else if (wide - 4.0 / 3.0).abs() > 0.05 {
            r.info(format!(
                "window: shape {wide:.2} is not 4:3; a 4:3 picture in it is stretched or boxed (\"Picture shapes\")"
            ));
        }
    }

    // Sidecar.
    if side_text.is_some() {
        r.info(format!("sidecar: {side_name}"));
    } else {
        r.info(format!("sidecar: none ({side_name} not found); the window comes from the alpha"));
    }
    for n in &notes {
        // `bind: unknown signal X (known: ...)`: shorten, the list is in the docs.
        let short = match n.split_once(" (known: ") {
            Some((head, _)) => {
                format!("{head} (the signals are listed in docs/bezels-reference.md, \"Surround layers\")")
            }
            None => n.clone(),
        };
        r.error(format!("{side_name}: {short}"));
    }
    if let Some(l) = sidecar.lighting {
        r.info(format!("lighting: {}", l.name()));
    }
    for (band, name) in [(0, "top"), (1, "bottom")] {
        if !sidecar.keep[band].is_empty() {
            let spans: Vec<String> = sidecar.keep[band].iter().map(|s| format!("{}-{}", s[0], s[1])).collect();
            r.info(format!("keep: {name} {}", spans.join(", ")));
            if let Some([w, _]) = decoded {
                if sidecar.keep[band].iter().any(|s| s[1] > w as f32) {
                    r.warn(format!("keep: a {name} span ends past the image's width ({w})"));
                }
            }
        }
    }
    if let Some(a) = &art_loaded {
        extend_report(&mut r, a, &sidecar, k);
        trim_report(&mut r, a, &sidecar, k);
    }
    if sidecar.wide.is_some() || sidecar.wings.iter().any(|w| w.is_some()) || sidecar.marquee.is_some() {
        extras(&mut r, path, &sidecar);
    }
    if let Some(g) = &sidecar.light_mask {
        if !crate::sidecar::plain_name(g) || !path.with_file_name(g).is_file() {
            r.error(format!("light_mask: {g} is not a file beside the frame"));
        } else {
            r.info(format!("light_mask: {g}"));
        }
    }

    let wings = Wings {
        has: [0, 1].map(|i| sidecar.wings[i].is_some()),
        wide_wings: sidecar.wide == Some(crate::sidecar::Fill::Wings),
        size: [0, 1].map(|i| {
            let w = sidecar.wings[i].as_ref()?;
            art::header_size(&std::fs::read(path.with_file_name(&w.file)).ok()?)
        }),
    };
    images_report(&mut r, path, &sidecar.spec, decoded, art_loaded.as_ref().map(|a| (a.win, k)), &wings);
    spec_report(&mut r, &sidecar.spec, &wings, decoded, art_loaded.as_ref().map(|a| (a.win, k)), &stem, &kind, game);
    r
}

/// The `extend` lines: what they are, and what is wrong with them (`follow::lint`). `k` is the
/// art's scale to the pixels the sidecar is written in.
fn extend_report(r: &mut Report, art: &frame::Art, sidecar: &Sidecar, k: f32) {
    use crate::sidecar::ExtendBand;
    for l in &sidecar.extend {
        let band = match l.band {
            ExtendBand::Top => "top".to_string(),
            ExtendBand::Bottom => "bottom".to_string(),
            ExtendBand::Rows(a, b) => format!("{a}-{b}"),
        };
        let spans: Vec<String> = l.spans.iter().map(|s| format!("{}-{}", s[0], s[1])).collect();
        r.info(format!("extend: {band} {}{}", spans.join(", "), if l.tile { " (tile)" } else { " (fold)" }));
    }
    // (Lines that name the same band are one band: a fold span in any of them takes the rest.)
    let cut = sidecar.extend.iter().enumerate().any(|(i, l)| {
        let band = || sidecar.extend.iter().filter(|o| o.band == l.band);
        sidecar.extend[..i].iter().all(|o| o.band != l.band)
            && band().all(|o| o.tile)
            && band().map(|o| o.spans.len()).sum::<usize>() > 2
    });
    if cut {
        r.warn(
            "extend: a band with three or more tile spans and no fold span cuts tiles beside the parts between \
             them; with two tile spans the cuts are only at the band's ends",
        );
    }
    if let Some(m) = sidecar.extend_max {
        r.info(format!("extend_max: shape {m:.2}"));
    }
    let boxes: Vec<(String, [f32; 4])> = sidecar
        .spec
        .lamps
        .iter()
        .filter(|l| l.wing.is_none())
        .map(|l| (format!("lamp {}", l.name), l.rect.map(|v| v * k)))
        .chain(
            sidecar
                .spec
                .images
                .iter()
                .filter(|i| i.wing.is_none())
                .map(|i| (format!("image {}", i.name), i.rect.map(|v| v * k))),
        )
        .collect();
    for i in crate::follow::lint(art, &boxes) {
        if i.error {
            r.error(i.text);
        } else {
            r.warn(i.text);
        }
    }
    if !sidecar.extend.is_empty() && crate::follow::can_follow(art) {
        let (ww, wh) = (art.win.x1 - art.win.x0, (art.win.y1 - art.win.y0).max(1.0));
        let e = crate::follow::max_extension(art, 32.0 / 9.0 * wh - ww);
        r.info(format!("extend: the window widens to {:.2}:1 at most (the window is {:.2}:1)", (ww + e) / wh, ww / wh));
    }
}

/// The `trim` line: it must stop short of the picture's window, and no lamp or image on the
/// art may be in what it cuts off. `k` is the art's scale, as for `extend_report`.
fn trim_report(r: &mut Report, art: &frame::Art, sidecar: &Sidecar, k: f32) {
    let Some(trim) = sidecar.trim.filter(|t| *t > 0.0) else {
        return;
    };
    r.info(format!("trim: up to {trim} art pixels a side, in windows taller than 16:9"));
    // (In the pixels the sidecar is written in.)
    let width = art.size[0] as f32 / k;
    let left = art.win.x0 / k;
    let right = width - art.win.x1 / k;
    if trim >= left.min(right) {
        r.error(format!(
            "trim: {trim} reaches the picture's window (the borders are {:.0} art pixels on the left and {:.0} on the right)",
            left, right
        ));
    }
    let spec = &sidecar.spec;
    let lamps = spec.lamps.iter().filter(|l| l.wing.is_none()).map(|l| ("lamp", &l.name, l.rect));
    let images = spec.images.iter().filter(|i| i.wing.is_none()).map(|i| ("image", &i.name, i.rect));
    for (what, name, [x, _, w, _]) in lamps.chain(images) {
        if x < trim || x + w > width - trim {
            r.error(format!("{what} {name}: inside the {trim} art pixels a side that `trim` may cut off"));
        }
    }
}

/// The wings a sidecar names: whether each side has a `wing` line, and the size of its picture.
struct Wings {
    has: [bool; 2],
    /// The sidecar says `wide = wings` (else only the player's Side fill can ask for them).
    wide_wings: bool,
    size: [Option<[usize; 2]>; 2],
}

/// A lamp's or image's box `on left|right`: an error when that side has no wing line, a
/// warning when the box leaves the wing's picture. Returns whether the box is on a wing.
fn on_wing(r: &mut Report, what: &str, name: &str, wing: Option<usize>, rect: [f32; 4], wings: &Wings) -> bool {
    let Some(side) = wing else { return false };
    let words = ["left", "right"][side];
    if !wings.has[side] {
        r.error(format!("{what} {name}: on {words}, but the sidecar has no `wing` line for the {words} side"));
    } else {
        if !wings.wide_wings {
            r.warn(format!(
                "{what} {name}: on {words}, which is only drawn when Side fill is Wings (the sidecar has no `wide = wings`)"
            ));
        }
        if let Some([ww, wh]) = wings.size[side] {
            let [x, y, w, h] = rect;
            if x < 0.0 || y < 0.0 || x + w > ww as f32 + 0.5 || y + h > wh as f32 + 0.5 {
                r.warn(format!("{what} {name}: its box leaves the {words} wing's picture ({ww}x{wh})"));
            }
        }
    }
    true
}

/// The sidecar's `image` lines: each file is there and readable, each box is in
/// the art. (Name clashes and the limit of 16 are reported with the sidecar's
/// other lines that did not read.)
fn images_report(
    r: &mut Report,
    path: &Path,
    sp: &spec::Spec,
    decoded: Option<[usize; 2]>,
    window: Option<(frame::Window, f32)>,
    wings: &Wings,
) {
    if sp.images.is_empty() {
        return;
    }
    r.info(format!("images ({} of {}):", sp.images.len(), spec::MAX_IMAGES));
    let win = window.map(|(w, k)| [w.x0 / k, w.y0 / k, w.x1 / k, w.y1 / k]);
    for im in &sp.images {
        let [x, y, w, h] = im.rect;
        // (The sidecar's boxes are in the art's pixels as decoded, as `Sidecar::parse` reads them.)
        let mut line = format!("  {:<10} {} {x},{y},{w},{h}", im.name, im.file);
        match frame::load_image(&path.with_file_name(&im.file)) {
            Err(e) => r.error(format!("image {}: {}: {e}", im.name, im.file)),
            Ok(p) => line.push_str(&format!("  ({}x{})", p.size[0], p.size[1])),
        }
        if !sp.binds.iter().any(|b| b.target == im.name) {
            line.push_str("  (no bind: always shown)");
        }
        if let Some(side) = im.wing {
            line.push_str(&format!("  on {}", ["left", "right"][side]));
        }
        r.info(line);
        // A box on a wing is in the wing's pixels: not judged against the art or its window.
        if on_wing(r, "image", &im.name, im.wing, im.rect, wings) {
            continue;
        }
        if let Some([iw, ih]) = decoded {
            if x < 0.0 || y < 0.0 || x + w > iw as f32 + 0.5 || y + h > ih as f32 + 0.5 {
                r.warn(format!("image {}: its box leaves the art ({iw}x{ih})", im.name));
            }
        }
        if let Some([wx0, wy0, wx1, wy1]) = win {
            if x < wx1 && x + w > wx0 && y < wy1 && y + h > wy0 {
                r.warn(format!(
                    "image {} overlaps the window, where the game is drawn; the part inside the window is never drawn",
                    im.name
                ));
            }
        }
    }
}

/// Wings and the marquee: the files exist and have a shape the player takes.
fn extras(r: &mut Report, path: &Path, side: &Sidecar) {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut files: Vec<(&str, &str, [f32; 2])> = Vec::new();
    for w in side.wings.iter().flatten() {
        if !files.iter().any(|f| f.1 == w.file) {
            files.push(("wing", &w.file, frame::WING_SHAPE));
        }
    }
    if let Some(m) = &side.marquee {
        files.push(("marquee", m, frame::MARQUEE_SHAPE));
    }
    for (what, name, shape) in files {
        let pic = std::fs::read(dir.join(name)).map_err(|e| e.to_string()).and_then(|b| art::decode_file(&b));
        match pic {
            Err(e) => r.error(format!("{what}: {name}: {e}")),
            Ok(p) => {
                let ar = p.size[0] as f32 / p.size[1].max(1) as f32;
                if !(shape[0]..=shape[1]).contains(&ar) {
                    r.error(format!(
                        "{what}: {name}: {}x{} is not a shape for this use (width over height {:.2} to {:.2})",
                        p.size[0], p.size[1], shape[0], shape[1]
                    ));
                } else {
                    r.info(format!("{what}: {name} {}x{}", p.size[0], p.size[1]));
                }
            }
        }
    }
    if side.marquee.is_some() {
        r.info(
            "marquee: drawn only with wings, and when the picture is held short of its shape or the frame leaves 20% \
             of the width free each side; at Fill the screen, or with under 5% free each side, only in height the \
             frame leaves free",
        );
    }
    if let Some(w) = side.wide {
        r.info(format!("wide: {}", w.name()));
    }
}

/// The games a scope's name covers, for asking which have a signal.
fn scope_games(kind: &NameKind) -> Vec<&'static romset::Game> {
    let all = romset::games::ALL.iter().copied();
    match kind {
        NameKind::Kind(c) => all.filter(|g| g.cabinet == *c).collect(),
        NameKind::Board(s) => all.filter(|g| s == "model2" || g.board.slug() == Some(s.as_str())).collect(),
        NameKind::Default => all.collect(),
        _ => Vec::new(),
    }
}

fn provided_by(game: &romset::Game) -> Vec<&'static str> {
    romset::games::signals::parse(romset::games::signals_text(&romset::scopes::GameKey::of(game)))
        .unwrap_or_default()
        .provided()
}

/// Layers, lamps and binds.
#[allow(clippy::too_many_arguments)]
fn spec_report(
    r: &mut Report,
    sp: &spec::Spec,
    wings: &Wings,
    decoded: Option<[usize; 2]>,
    window: Option<(frame::Window, f32)>,
    stem: &str,
    kind: &NameKind,
    game: Option<&str>,
) {
    // Layers.
    let layers: Vec<&str> = sp
        .layers
        .iter()
        .map(|l| match l {
            spec::Layer::Spill(spec::SpillStyle::Rows) => "spill rows",
            spec::Layer::Spill(spec::SpillStyle::Ambient) => "spill ambient",
            spec::Layer::Streaks => "streaks",
        })
        .collect();
    if layers.is_empty() {
        r.info("layers: none".to_string());
    } else {
        r.info(format!("layers ({} of {}): {}", layers.len(), spec::MAX_LAYERS, layers.join(", ")));
    }

    // Lamps, in the art's pixels as decoded.
    if !sp.lamps.is_empty() {
        r.info(format!("lamps ({} of {}):", sp.lamps.len(), spec::MAX_LAMPS));
    }
    let win = window.map(|(w, k)| [w.x0 / k, w.y0 / k, w.x1 / k, w.y1 / k]);
    for l in &sp.lamps {
        let [x, y, w, h] = l.rect;
        let c = l.color.map(|v| (v * 255.0).round() as u8);
        let mut line = format!("  {:<10} {x},{y},{w},{h}  #{:02x}{:02x}{:02x}", l.name, c[0], c[1], c[2]);
        if !sp.binds.iter().any(|b| b.target == l.name) {
            r.warn(format!("lamp {} has no bind, so it stays off", l.name));
            line.push_str("  (no bind)");
        }
        if let Some(side) = l.wing {
            line.push_str(&format!("  on {}", ["left", "right"][side]));
        }
        r.info(line);
        if on_wing(r, "lamp", &l.name, l.wing, l.rect, wings) {
            continue;
        }
        if let Some([iw, ih]) = decoded {
            if x < 0.0 || y < 0.0 || x + w > iw as f32 + 0.5 || y + h > ih as f32 + 0.5 {
                r.warn(format!("lamp {}: its rectangle leaves the image ({iw}x{ih})", l.name));
            }
        }
        if let Some([wx0, wy0, wx1, wy1]) = win {
            let inside = x >= wx0 && y >= wy0 && x + w <= wx1 && y + h <= wy1;
            let overlap = x < wx1 && x + w > wx0 && y < wy1 && y + h > wy0;
            if inside {
                r.warn(format!(
                    "lamp {} is wholly inside the window, where the game is drawn, so it is put out",
                    l.name
                ));
            } else if overlap {
                r.warn(format!("lamp {} overlaps the window; only its part outside the window is lit", l.name));
            }
        }
    }

    // The game whose table the signals are checked against.
    let named = game.map(|g| g.to_string()).or_else(|| matches!(kind, NameKind::Set(_)).then(|| stem.to_string()));
    let table_game = named.as_deref().map(romset::games::find);
    // A Model 3 set: its own table (`games::m3_signals_text`); its controls are the board model's, not
    // checked here.
    let m3 = named
        .as_deref()
        .and_then(romset::scopes::GameKey::of_set)
        .filter(|k| k.board_family == romset::BoardFamily::Model3.slug());
    let (provided, who): (Option<Vec<&'static str>>, String) = match (table_game.as_ref(), m3) {
        (Some(Ok(g)), _) => (Some(provided_by(g)), g.id.to_string()),
        (Some(Err(_)), Some(k)) => (
            Some(romset::games::signals::parse(romset::games::signals_text(&k)).unwrap_or_default().provided()),
            k.id.to_string(),
        ),
        (Some(Err(_)), None) => {
            r.error(format!("--game {}: not a game set", named.clone().unwrap_or_default()));
            (None, String::new())
        }
        (None, _) => (None, String::new()),
    };
    let control_inputs: Option<Vec<&'static str>> = match table_game {
        Some(Ok(g)) => Some(romset::signal_port::control_signals_of(&g.controls)),
        _ => None,
    };
    let scope = scope_games(kind);
    let scope_tables: Vec<Vec<&'static str>> = scope.iter().map(|g| provided_by(g)).collect();
    let scope_controls: Vec<Vec<&'static str>> =
        scope.iter().map(|g| romset::signal_port::control_signals_of(&g.controls)).collect();
    if provided.is_some() {
        let how = if game.is_some() { "named by --game" } else { "from the file name" };
        r.info(format!("signals checked against {who}'s table ({how})"));
    } else if !scope.is_empty() && !sp.binds.is_empty() {
        r.info(format!("signals checked against the {} games of {stem}", scope.len()));
    } else if !sp.binds.is_empty() {
        r.info(
            "signals not checked against a game's table: the file name is not a set, so pass --game SET".to_string(),
        );
    }

    // Binds.
    if !sp.binds.is_empty() {
        r.info(format!("binds ({} of {}):", sp.binds.len(), spec::MAX_BINDS));
    }
    // Per target: does any candidate (not add or sub) bind have its signal in the game?
    let mut works: Vec<(String, bool)> = Vec::new();
    // A skipped candidate bind is a warning only where its target has no other line that works: the next
    // line of a fallback chain (`lamp.view1`, then `input.view1`) is how a frame serves games with and
    // without the signal, so it is said once in the bind's own line, not as a warning for each.
    let mut pending: Vec<(String, Vec<String>)> = Vec::new();
    for b in &sp.binds {
        let sig = b.signal.as_str();
        let [il, ih, ol, oh] = b.remap;
        let mut later: Vec<String> = Vec::new();
        // A bind no game in scope can serve is a warning at once, whatever else the target has.
        let mut never: Option<String> = None;
        let mut line = format!("  {} <- {sig}  {il}..{ih} -> {ol}..{oh}", b.target);
        if b.smooth_ms > 0.0 {
            line.push_str(&format!(" smooth {}", b.smooth_ms));
        }
        if let Some(ms) = b.attack_ms {
            line.push_str(&format!(" attack {ms}"));
        }
        if let Some(ms) = b.release_ms {
            line.push_str(&format!(" release {ms}"));
        }
        if b.smooth_ms > 0.0 && (b.attack_ms.is_some() || b.release_ms.is_some()) {
            line.push_str(match (b.attack_ms.is_some(), b.release_ms.is_some()) {
                (true, true) => " (smooth is overridden both ways)",
                (true, false) => " (smooth applies only to the way down)",
                _ => " (smooth applies only to the way up)",
            });
        }
        if b.decay_ms > 0.0 {
            line.push_str(&format!(" decay {}", b.decay_ms));
        }
        if b.pulse_hz > 0.0 {
            line.push_str(&format!(" pulse {}", b.pulse_hz));
        }
        if let Some(f) = b.flicker {
            line.push_str(&format!(" flicker {}", f.name()));
        }
        if b.after_ms > 0.0 {
            line.push_str(&format!(" after {}", b.after_ms));
        }
        if b.add {
            line.push_str(" add");
        }
        if b.sub {
            line.push_str(" sub");
        }
        let extra_input = spec::INPUTS[spec::BASE_INPUTS..].contains(&sig);
        let available = if extra_input && table_game.as_ref().is_some_and(|g| g.is_ok()) {
            // The player-specific controls exist only in games that have those buttons.
            let has = control_inputs.as_ref().is_some_and(|c| c.contains(&sig));
            if has {
                line.push_str("  [controls]");
            } else {
                line.push_str(&format!("  [not in {who}'s controls: skipped]"));
                later.push(format!("{} <- {sig}: {who} has no such control, so the bind is skipped there", b.target));
            }
            has
        } else if extra_input && provided.is_none() && !scope.is_empty() {
            let n = scope_controls.iter().filter(|c| c.contains(&sig)).count();
            line.push_str(&format!("  [{n} of {} games]", scope.len()));
            if n == 0 {
                never = Some(format!(
                    "{} <- {sig}: none of the {} games of {stem} has that control, so the bind never does anything",
                    b.target,
                    scope.len()
                ));
            }
            n > 0
        } else if sig.starts_with("input.") {
            line.push_str("  [controls]");
            true
        } else if let Some(p) = &provided {
            let has = p.contains(&sig);
            if !has {
                line.push_str(&format!("  [not in {who}'s table: skipped]"));
                later.push(format!(
                    "{} <- {sig}: {who}'s table does not provide {sig}, so the bind is skipped there",
                    b.target
                ));
            } else {
                line.push_str("  [in the table]");
            }
            has
        } else if !scope.is_empty() {
            let n = scope_tables.iter().filter(|t| t.contains(&sig)).count();
            line.push_str(&format!("  [{n} of {} games]", scope.len()));
            if n == 0 {
                never = Some(format!(
                    "{} <- {sig}: none of the {} games of {stem} provides {sig}, so the bind never does anything",
                    b.target,
                    scope.len()
                ));
            }
            n > 0
        } else {
            true
        };
        if (ol - oh).abs() < f32::EPSILON {
            line.push_str("  (a steady value: out_lo = out_hi)");
        }
        r.info(line);
        if let Some(w) = never {
            r.warn(w);
        }
        if b.is_modifier() {
            for w in later {
                r.warn(w);
            }
        } else if !later.is_empty() {
            pending.push((b.target.clone(), later));
        }
        if !b.is_modifier() {
            match works.iter_mut().find(|w| w.0 == b.target) {
                Some(w) => w.1 |= available,
                None => works.push((b.target.clone(), available)),
            }
        }
    }
    for (t, ws) in pending {
        if !works.iter().any(|w| w.0 == t && w.1) {
            for w in ws {
                r.warn(w);
            }
        }
    }
    for (t, ok) in &works {
        if !ok {
            r.warn(format!(
                "target {t}: none of its binds has a signal the checked game provides; it keeps its default there"
            ));
        }
    }
    if sp.binds.iter().any(|b| b.target == "streaks") && !sp.streaks() {
        r.warn("a bind names streaks but there is no `layer = streaks` line, so no streaks are drawn".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory in out/scratch, not /tmp (which is RAM here).
    /// A scratch directory that is removed again when the test is done.
    struct Dir(std::path::PathBuf);

    impl std::ops::Deref for Dir {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dir(name: &str) -> Dir {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezel-check").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// An opaque frame with a see-through hole, as a PNG.
    fn frame_png(w: usize, h: usize, hole: [usize; 4]) -> Vec<u8> {
        let mut px = vec![200u8; w * h * 4];
        for y in hole[1]..hole[3] {
            for x in hole[0]..hole[2] {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        for p in px.as_chunks_mut::<4>().0 {
            if p[3] != 0 {
                p[3] = 255;
            }
        }
        png::encode_rgba(w, h, &px)
    }

    fn put(d: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = d.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn a_good_frame_reports_its_window_lamps_and_binds_with_no_errors() {
        let d = dir("good");
        let p = put(&d, "daytona.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "daytona.txt",
            b"layer = streaks\nlamp = view1 10,260,30,30 #ff4a4a\n\
              bind = streaks game.speed 0.1 0.9 0.1 1 smooth 250\nbind = streaks input.gas 0 1 0.1 1\n\
              bind = view1 lamp.view1\nlighting = cabinet\n",
        );
        let r = check(&p, None);
        assert_eq!(r.errors(), 0, "{}", r.render());
        assert_eq!(r.warnings(), 0, "{}", r.render());
        assert!(r.mentions("400x300 PNG"), "{}", r.render());
        assert!(r.mentions("window: x 60..340, y 30..240 (280x210), shape 1.33, from the alpha"), "{}", r.render());
        assert!(r.mentions("daytona is a set name"));
        assert!(r.mentions("streaks <- game.speed"));
        assert!(r.mentions("[in the table]"));
        assert!(r.mentions("lamps (1 of 32)"));
    }

    /// The new bind words are read, shown in the report, and checked against the game's table
    /// (an event the game lacks is a skipped bind).
    #[test]
    fn a_trim_stops_short_of_the_window_and_of_every_lamp_and_image() {
        let d = dir("trim");
        let p = put(&d, "daytona.png", &frame_png(400, 300, [60, 30, 280, 240]));
        put(
            &d,
            "daytona.txt",
            b"trim = 40\nlamp = a 40,260,20,20 #fff\nlamp = b 340,260,20,20 #fff\nbind = a lamp.view1\n",
        );
        let r = check(&p, None);
        assert!(r.mentions("trim: up to 40 art pixels a side"));
        assert!(!r.mentions("`trim` may cut off") && !r.mentions("reaches the picture"), "{}", r.render());
        put(&d, "daytona.txt", b"trim = 41\nlamp = a 40,260,20,20 #fff\nlamp = b 340,260,20,20 #fff\n");
        let r = check(&p, None);
        assert!(r.mentions("lamp a: inside the 41") && r.mentions("lamp b: inside the 41"), "{}", r.render());
        assert!(r.errors() >= 2);
        put(&d, "daytona.txt", b"trim = 60\n");
        let r = check(&p, None);
        assert!(r.mentions("trim: 60 reaches the picture's window"), "{}", r.render());
        assert_eq!(r.errors(), 1);
        put(&d, "daytona.txt", b"trim = -4\n");
        assert!(check(&p, None).mentions("trim: cannot read"));
    }

    #[test]
    fn attack_release_sub_pulse_lists_and_events_are_reported_and_checked() {
        let d = dir("mods");
        let p = put(&d, "topskatr.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "topskatr.txt",
            b"lamp = a 1,260,20,20 #fff\nlamp = b 30,260,20,20 #fff\n\
              bind = a,b game.wipeout 0 1 0.4 0 attack 1800 release 60\n\
              bind = a,b event.wipeout 0 1 0 0.5 sub decay 900\n\
              bind = a,b game.time_low 0 1 0 1 pulse 1.5 add\n",
        );
        let r = check(&p, None);
        assert_eq!(r.errors(), 0, "{}", r.render());
        assert_eq!(r.warnings(), 0, "{}", r.render());
        for want in [
            "attack 1800",
            "release 60",
            "sub",
            "pulse 1.5",
            "binds (6 of 128)",
            "a <- event.wipeout",
            "b <- game.time_low",
        ] {
            assert!(r.mentions(want), "{want}: {}", r.render());
        }
        // `smooth` with only one of them says which way it still smooths, and with both that it does nothing.
        put(
            &d,
            "topskatr.txt",
            b"lamp = a 1,260,20,20 #fff\nbind = a game.speed smooth 100 attack 10\nbind = a game.speed smooth 100 attack 10 release 20\n",
        );
        let r2 = check(&p, None);
        assert!(r2.mentions("smooth applies only to the way down"), "{}", r2.render());
        assert!(r2.mentions("smooth is overridden both ways"), "{}", r2.render());
        // An event the game has no line for is skipped there, as any other signal.
        put(&d, "topskatr.txt", b"lamp = a 1,260,20,20 #fff\nbind = a event.overtake\n");
        let r = check(&p, None);
        assert!(r.mentions("topskatr's table does not provide event.overtake"), "{}", r.render());
        // Mistakes in the new words are errors.
        put(
            &d,
            "topskatr.txt",
            b"lamp = a 1,260,20,20 #fff\nbind = a game.speed pulse 9\nbind = a game.speed add sub\nbind = a,a game.speed\n",
        );
        let r = check(&p, None);
        assert_eq!(r.errors(), 3, "{}", r.render());
    }

    #[test]
    fn a_bad_sidecar_line_is_an_error_and_the_rest_is_still_read() {
        let d = dir("bad");
        let p = put(&d, "daytona.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "daytona.txt",
            b"lighting = bright\nstretch = maybe\nfrobnicate = 1\nlamp = a 1,2,3 #fff\nlayer = streaks\n",
        );
        let r = check(&p, None);
        assert_eq!(r.errors(), 4, "{}", r.render());
        assert!(r.mentions("unknown key frobnicate"));
        assert!(r.mentions("layers (1 of 16): streaks"));
    }

    #[test]
    fn an_unknown_signal_is_an_error_and_a_signal_the_game_lacks_is_a_warning() {
        let d = dir("signal");
        let p = put(&d, "daytona.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "daytona.txt",
            b"layer = streaks\nbind = streaks game.speeed\nbind = streaks game.rpm 0 1 0 1\nbind = streaks input.gas\n",
        );
        let r = check(&p, None);
        assert!(r.errors() >= 1 && r.mentions("unknown signal game.speeed"), "{}", r.render());
        assert!(!r.mentions("known: "), "the list of signals is not repeated");
        assert!(r.mentions("[not in daytona's table: skipped]"), "{}", r.render());
        assert!(
            !r.mentions("daytona's table does not provide game.rpm"),
            "input.gas serves the target: {}",
            r.render()
        );
        // --game checks the same file against another game's table.
        let r = check(&p, Some("hotd"));
        assert!(r.mentions("[not in hotd's table: skipped]"));
        let r = check(&p, Some("nosuchgame"));
        assert!(r.mentions("not a game set"));
    }

    #[test]
    fn a_fallback_chain_that_the_game_can_serve_is_not_a_warning() {
        let d = dir("chain");
        let p = put(&d, "daytona.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(&d, "daytona.txt", b"lamp = a 1,260,20,20 #fff\nbind = a lamp.view1\nbind = a input.view1 0 1 0.12 1\n");
        assert!(!check(&p, None).mentions("does not provide"), "daytona has lamp.view1");
        let r = check(&p, Some("srallyc"));
        assert!(r.mentions("[not in srallyc's table: skipped]") && !r.mentions("does not provide"), "{}", r.render());
        // With no line that works, each skipped bind is a warning and the target is too.
        put(&d, "daytona.txt", b"lamp = a 1,260,20,20 #fff\nbind = a lamp.view1\nbind = a lamp.leader\n");
        let r = check(&p, Some("srallyc"));
        assert!(r.mentions("a <- lamp.view1: srallyc's table does not provide lamp.view1"), "{}", r.render());
        assert!(r.mentions("target a: none of its binds has a signal"));
    }

    #[test]
    fn the_player_buttons_exist_only_in_games_that_have_them() {
        let d = dir("buttons");
        let p = put(&d, "hotd.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "hotd.txt",
            b"lamp = a 1,260,20,20 #fff\nlamp = b 30,260,20,20 #fff\nbind = a input.fire1 decay 200\nbind = b input.p1.btn1\n",
        );
        let r = check(&p, None);

        assert!(
            !r.mentions("a <- input.fire1: hotd has no such control"),
            "a light-gun game has a trigger: {}",
            r.render()
        );
        assert!(r.mentions("b <- input.p1.btn1: hotd has no such control"), "{}", r.render());
        let r = check(&p, Some("daytona"));
        assert!(r.mentions("a <- input.fire1: daytona has no such control"), "{}", r.render());
        let r = check(&p, Some("vf2"));
        assert!(!r.mentions("b <- input.p1.btn1: vf2 has no such control"), "{}", r.render());
    }

    #[test]
    fn a_bind_no_game_in_scope_can_serve_is_a_warning_even_with_a_working_line() {
        let d = dir("scope-never");
        let png = frame_png(400, 300, [60, 30, 340, 240]);
        put(
            &d,
            "kind-gun.txt",
            b"lamp = a 1,260,20,20 #fff\nlamp = b 30,260,20,20 #fff\nbind = a input.p1.btn3\nbind = a input.start\n\
              bind = b game.rpm\nbind = b input.start\nbind = b input.fire1 add\n",
        );
        let r = check(&put(&d, "kind-gun.png", &png), None);
        // The player buttons are a count over the scope, like the table's signals, not a blanket "controls".
        assert!(r.mentions("a <- input.p1.btn3") && r.mentions("[0 of "), "{}", r.render());
        assert!(r.mentions("a <- input.p1.btn3: none of the "), "said at once: {}", r.render());
        assert!(r.mentions("b <- game.rpm: none of the "), "said at once: {}", r.render());
        assert!(!r.mentions("b <- input.fire1: none of"), "guns have triggers: {}", r.render());
    }

    #[test]
    fn three_tile_spans_with_nothing_to_fold_are_a_warning() {
        let d = dir("tile-cuts");
        let png = frame_png(400, 300, [60, 30, 340, 240]);
        let says = |name: &str, extend: &str| {
            put(&d, &format!("{name}.txt"), extend.as_bytes());
            check(&put(&d, &format!("{name}.png"), &png), None).mentions("three or more tile spans")
        };
        let bottom = "extend = bottom 100-200\n";
        assert!(says("three", &format!("extend = top 80-100, 180-200, 280-300 tile\n{bottom}")));
        assert!(says("lines", &format!("extend = top 80-100, 180-200 tile\nextend = top 280-300 tile\n{bottom}")));
        assert!(!says("two", &format!("extend = top 80-100, 280-300 tile\n{bottom}")));
        assert!(!says("fold", &format!("extend = top 80-100, 180-200, 280-300 tile\nextend = top 220-260\n{bottom}")));
    }

    #[test]
    fn a_marquee_says_when_it_is_drawn() {
        let d = dir("marquee-when");
        let png = frame_png(400, 300, [60, 30, 340, 240]);
        put(&d, "m.txt", b"marquee = Sign.png\n");
        let r = check(&put(&d, "m.png", &png), None);
        assert!(r.mentions("marquee: drawn only with wings") && r.mentions("Fill the screen"), "{}", r.render());
        let r = check(&put(&d, "none.png", &png), None);
        assert!(!r.mentions("marquee"), "{}", r.render());
    }

    #[test]
    fn the_player_buttons_of_a_scope_are_counted_over_its_games() {
        let d = dir("scope-count");
        let png = frame_png(400, 300, [60, 30, 340, 240]);
        put(&d, "kind-stick-and-buttons.txt", b"lamp = a 1,260,20,20 #fff\nbind = a input.p1.btn3\n");
        let r = check(&put(&d, "kind-stick-and-buttons.png", &png), None);
        let n = romset::games::ALL.iter().filter(|g| g.cabinet == romset::Cabinet::StickAndButtons).count();
        let have = romset::games::ALL
            .iter()
            .filter(|g| g.cabinet == romset::Cabinet::StickAndButtons)
            .filter(|g| romset::signal_port::control_signals_of(&g.controls).contains(&"input.p1.btn3"))
            .count();
        assert!(have > 0 && have < n, "fighters have it, shoot-'em-ups with two buttons not: {have} of {n}");
        assert!(r.mentions(&format!("[{have} of {n} games]")), "{}", r.render());
        assert_eq!(r.warnings(), 0, "{}", r.render());
    }

    #[test]
    fn every_extra_control_signal_a_game_returns_is_a_known_input() {
        for g in romset::games::ALL {
            for n in romset::signal_port::control_signals_of(&g.controls) {
                assert!(spec::INPUTS[spec::BASE_INPUTS..].contains(&n), "{}: {n}", g.id);
            }
        }
    }

    #[test]
    fn images_are_checked_for_files_boxes_names_and_limits() {
        let d = dir("images");
        let p = put(&d, "hotd.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(&d, "ok.png", &png::encode_rgba(2, 2, &[255u8; 16]));
        put(&d, "junk.png", b"not a picture");
        let mut side = String::from(
            "image = fine ok.png 1,260,20,20\nimage = gone nofile.png 30,260,20,20\n\
             image = junk junk.png 60,260,20,20\nimage = out ok.png 390,290,40,40\n\
             image = inwin ok.png 100,100,20,20\nlamp = l 1,260,20,20 #fff\nimage = l ok.png 1,1,2,2\n\
             image = streaks ok.png 1,1,2,2\nbind = fine input.start\nbind = ghost input.start\n",
        );
        for i in 0..20 {
            side += &format!("image = x{i} ok.png 1,1,2,2\n");
        }
        put(&d, "hotd.txt", side.as_bytes());
        let r = check(&p, None);
        let text = r.render();
        assert!(r.mentions("images (16 of 16)"), "{text}");
        assert!(r.mentions("image gone: nofile.png"), "a missing file is an error: {text}");
        assert!(r.mentions("image junk: junk.png"), "an unreadable file is an error: {text}");
        assert!(r.mentions("image out: its box leaves the art (400x300)"), "{text}");
        assert!(
            r.mentions(
                "image inwin overlaps the window, where the game is drawn; the part inside the window is never drawn"
            ),
            "{text}"
        );
        assert!(r.mentions("image: l is already there"), "a clash with a lamp: {text}");
        assert!(r.mentions("'streaks' is not a usable name"), "{text}");
        assert!(r.mentions("ghost is not streaks, spill, a lamp or an image"), "{text}");
        assert!(r.mentions("entries over the limits"), "{text}");
        assert!(r.errors() >= 6, "{text}");
        // A good one: no error, no warning (an unbound image is simply shown).
        put(
            &d,
            "hotd.txt",
            b"image = fine ok.png 1,260,20,20\nimage = lit ok.png 30,260,20,20\nbind = lit input.start\n",
        );
        let r = check(&p, None);
        assert_eq!((r.errors(), r.warnings()), (0, 0), "{}", r.render());
        assert!(r.mentions("images (2 of 16)") && r.mentions("(2x2)"), "{}", r.render());
    }

    /// A frame over the size the player scales down on loading (k < 1): the
    /// boxes are in the pixels of the file, and are reported and judged so.
    #[test]
    fn image_boxes_of_a_frame_scaled_down_on_loading_are_in_the_files_pixels() {
        let d = dir("imagesbig");
        let p = put(&d, "hotd.png", &frame_png(4600, 1000, [300, 100, 4300, 900]));
        put(&d, "ok.png", &png::encode_rgba(2, 2, &[255u8; 16]));
        put(&d, "hotd.txt", b"image = low ok.png 100,950,100,40\nimage = right ok.png 4500,950,100,40\n");
        let r = check(&p, None);
        assert!(r.mentions("low        ok.png 100,950,100,40"), "{}", r.render());
        // The one warning is the frame's own size; none is about the boxes.
        assert_eq!((r.errors(), r.warnings()), (0, 1), "{}", r.render());
        assert!(!r.mentions("leaves the art"), "{}", r.render());
        put(&d, "hotd.txt", b"image = out ok.png 4550,950,100,40\n");
        let r = check(&p, None);
        assert!(r.mentions("image out: its box leaves the art (4600x1000)"), "{}", r.render());
    }

    #[test]
    fn boxes_on_a_wing_need_that_wing_and_are_judged_in_its_pixels() {
        let d = dir("onwing");
        let p = put(&d, "hotd.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(&d, "wing.png", &png::encode_rgba(40, 100, &vec![255u8; 40 * 100 * 4]));
        put(&d, "ok.png", &png::encode_rgba(2, 2, &[255u8; 16]));
        put(
            &d,
            "hotd.txt",
            b"wide = wings\nwing = left wing.png\nimage = fine ok.png 5,5,20,50 on left\nimage = big ok.png 30,5,20,50 on left\n\
              image = nowing ok.png 5,5,20,50 on right\nlamp = lamp1 5,5,10,10 #fff on left\nlamp = lamp2 5,5,10,10 #fff on right\n\
              bind = fine input.start\nbind = lamp1 input.start\n",
        );
        let r = check(&p, None);
        let t = r.render();
        assert!(r.mentions("image nowing: on right, but the sidecar has no `wing` line for the right side"), "{t}");
        assert!(r.mentions("lamp lamp2: on right, but the sidecar has no `wing` line for the right side"), "{t}");
        assert!(r.mentions("image big: its box leaves the left wing's picture (40x100)"), "{t}");
        assert!(!r.mentions("image fine: its box"), "{t}");
        assert!(!r.mentions("leaves the art"), "wing boxes are not judged against the art: {t}");
        assert!(r.mentions("fine       ok.png 5,5,20,50  (2x2)  on left"), "{t}");
        assert_eq!(r.errors(), 2, "{t}");
        assert!(!r.mentions("only drawn when Side fill is Wings"), "{t}");
        // With no `wide = wings` only the player's Side fill can show them.
        put(&d, "hotd.txt", b"wing = left wing.png\nimage = fine ok.png 5,5,20,50 on left\nbind = fine input.start\n");
        let r = check(&p, None);
        assert!(r.mentions("image fine: on left, which is only drawn when Side fill is Wings"), "{}", r.render());
        assert_eq!((r.errors(), r.warnings()), (0, 1), "{}", r.render());
    }

    #[test]
    fn a_target_whose_binds_the_game_lacks_is_said_and_a_lamp_without_a_bind_stays_off() {
        let d = dir("target");
        let p = put(&d, "hotd.png", &frame_png(400, 300, [60, 30, 340, 240]));
        put(
            &d,
            "hotd.txt",
            b"lamp = a 1,260,20,20 #fff\nlamp = b 30,260,20,20 #fff\nbind = a game.speed\nbind = streaks input.gas\n",
        );
        let r = check(&p, None);
        assert!(r.mentions("target a: none of its binds has a signal"), "{}", r.render());
        assert!(r.mentions("lamp b has no bind"));
        assert!(r.mentions("a bind names streaks but there is no `layer = streaks`"));
    }

    #[test]
    fn names_are_checked_as_the_lookup_reads_them() {
        let d = dir("names");
        let png = frame_png(400, 300, [60, 30, 340, 240]);
        for (name, ok) in [
            ("kind-driving.png", true),
            ("board-model2c.png", true),
            ("default.png", true),
            ("kind-boat.png", false),
            ("board-nosuch.png", false),
        ] {
            let r = check(&put(&d, name, &png), None);
            assert_eq!(r.errors() == 0, ok, "{name}: {}", r.render());
        }
        let r = check(&put(&d, "frame-deck.png", &png), None);
        assert_eq!((r.errors(), r.warnings()), (0, 1), "{}", r.render());
        assert!(r.mentions("is not looked up"));
        put(&d, "kind-driving.txt", b"bind = streaks game.speed\n");
        let r = check(&put(&d, "kind-driving.png", &png), None);
        assert!(r.mentions("games of kind-driving"), "{}", r.render());
    }

    #[test]
    fn size_limits_are_said_from_the_header() {
        let d = dir("size");
        // A header that claims 20000 x 10: refused before anything is decoded.
        let mut big = png::encode_rgba(32, 48, &vec![255; 32 * 48 * 4]);
        big[16..20].copy_from_slice(&20000u32.to_be_bytes());
        let r = check(&put(&d, "default.png", &big), None);
        assert!(r.errors() > 0 && r.mentions("over the 16384 a side"), "{}", r.render());
        // 4100 x 1000 is over 4096: scaled down on load, a warning.
        let wide = frame_png(4100, 1000, [100, 100, 4000, 900]);
        let r = check(&put(&d, "default.png", &wide), None);
        assert_eq!(r.errors(), 0, "{}", r.render());
        assert!(r.mentions("scales it down once"), "{}", r.render());
        // The window is reported in the image's own pixels, not the scaled ones.
        assert!(r.mentions("x 100..4000, y 100.."), "{}", r.render());
        // No window at all, a JPEG, and a file that is no image.
        let r = check(&put(&d, "default.png", &png::encode_rgba(8, 8, &[255; 8 * 8 * 4])), None);
        assert!(r.mentions("no see-through window"), "{}", r.render());
        let r = check(
            &put(
                &d,
                "default.jpg",
                &[0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0, 10, 0, 10, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1],
            ),
            None,
        );
        assert!(r.mentions("JPEG has no transparency"), "{}", r.render());
        let r = check(&put(&d, "default.png", b"hello"), None);
        assert!(r.errors() > 0, "{}", r.render());
        assert!(check(&d.join("missing.png"), None).errors() > 0);
    }

    #[test]
    fn a_sidecar_path_checks_the_image_beside_it() {
        let d = dir("sidecar-path");
        put(&d, "daytona.webp", &[]);
        let r = check(&d.join("daytona.txt"), None);
        assert!(r.mentions("checking the image beside it"), "{}", r.render());
        let r = check(&d.join("nothing.txt"), None);
        assert!(r.mentions("no png, webp, jpg or jpeg"), "{}", r.render());
    }

    /// The Rust half of the art tool's round trip: `tools/bezel-art/sidecar.py` wrote
    /// `tests/fixtures/round-trip.txt` from a recipe (its test keeps it current), and the
    /// player's own reader and checker take it with daytona's real signal table.
    #[test]
    fn a_sidecar_the_art_tool_wrote_checks_clean() {
        let d = dir("round-trip");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/round-trip.txt");
        std::fs::copy(&fixture, d.join("daytona.txt")).unwrap();
        std::fs::write(d.join("daytona.png"), frame_png(400, 300, [60, 30, 340, 240])).unwrap();
        let r = check(&d.join("daytona.png"), Some("daytona"));
        let text = r.render();
        assert_eq!((r.errors(), r.warnings()), (0, 0), "{text}");
        for want in ["game.speed", "lamp.view1", "input.start"] {
            assert!(text.contains(want), "{want} in {text}");
        }
    }

    #[test]
    fn a_window_line_replaces_the_alpha_and_lamps_over_the_picture_are_said() {
        let d = dir("window");
        let p = put(&d, "default.png", &vec_png_opaque());
        put(&d, "default.txt", b"window = 60,30,280,210\nlamp = in 100,100,20,20 #fff\nlamp = edge 330,100,40,20 #fff\nlamp = off 390,290,40,40 #fff\nbind = in input.start\nbind = edge input.start\nbind = off input.start\n");
        let r = check(&p, None);
        assert_eq!(r.errors(), 0, "{}", r.render());
        assert!(r.mentions("from the window line of default.txt"), "{}", r.render());
        assert!(r.mentions("lamp in is wholly inside the window"));
        assert!(r.mentions("lamp edge overlaps the window"));
        assert!(r.mentions("lamp off: its rectangle leaves the image"));
    }

    fn vec_png_opaque() -> Vec<u8> {
        png::encode_rgba(400, 300, &vec![255u8; 400 * 300 * 4])
    }
}
