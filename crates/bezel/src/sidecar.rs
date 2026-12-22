//! A frame's notes file (docs/bezels-reference.md, "Sidecar reference"): the
//! `key = value` lines, read the same by the player and by `remodel bezel check`.

use std::path::Path;

/// Spans a sidecar's `keep` may name for each band.
pub const MAX_KEEP: usize = 16;

/// Spans a sidecar's `extend` may name for each band (the rows it applies to).
pub const MAX_EXTEND: usize = 16;

/// The rows an `extend` line applies to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ExtendBand {
    /// The rows above the window (down to the top of its corners).
    Top,
    /// The rows below the window (from the bottom of its corners).
    Bottom,
    /// A band of its own: art rows `y0` to `y1`.
    Rows(f32, f32),
}

/// One `extend` line: spans (art pixels across) of plain border that may be repeated
/// to widen the window, and whether each is a whole period to tile (else it is folded).
#[derive(Clone, PartialEq, Debug)]
pub struct ExtendLine {
    pub band: ExtendBand,
    pub spans: Vec<[f32; 2]>,
    pub tile: bool,
}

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

    /// The fill in effect: the player's `choice` (None is Auto; Wings with no wing loaded is
    /// ignored) beats the sidecar's `wide`; Wings with none loaded counts as unset; unset is
    /// Spill where the surround draws a spill (`spill`), else Dark.
    pub fn resolve(choice: Option<Fill>, wide: Option<Fill>, has_wings: bool, spill: bool) -> Fill {
        let wanted = choice.filter(|c| *c != Fill::Wings || has_wings).or(wide);
        match wanted {
            Some(Fill::Wings) if has_wings => Fill::Wings,
            Some(f) if f != Fill::Wings => f,
            _ if spill => Fill::Spill,
            _ => Fill::Dark,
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
    /// `seamless`: the picture continues the frame's art (outpainted from it), so it
    /// is drawn at the frame's scale and rows, with no join shadow.
    pub seamless: bool,
}

/// `left|right|both FILE [mirror]`. The file is drawn as it is on the right
/// of the frame (its left edge against it) and flipped on the left, so
/// `both` is symmetric; `mirror` flips what is drawn, for a file made the
/// other way round; `seamless` says the picture continues the frame's art
/// (no join shadow, the frame's scale and rows). Result: left, right.
fn parse_wing(raw: &str) -> Option<[Option<WingSpec>; 2]> {
    let (side, rest) = raw.split_once(char::is_whitespace)?;
    let mut rest = rest.trim();
    let (mut flip, mut seamless) = (false, false);
    while let Some((f, m)) = rest.rsplit_once(char::is_whitespace) {
        if m.eq_ignore_ascii_case("mirror") {
            flip = true;
        } else if m.eq_ignore_ascii_case("seamless") {
            seamless = true;
        } else {
            break;
        }
        rest = f.trim();
    }
    let file = rest;
    if !plain_name(file) {
        return None;
    }
    let spec = |inner_left: bool| Some(WingSpec { file: file.to_string(), inner_left: inner_left != flip, seamless });
    match side.to_ascii_lowercase().as_str() {
        "left" => Some([spec(false), None]),
        "right" => Some([None, spec(true)]),
        "both" => Some([spec(true), spec(true)]),
        _ => None,
    }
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
    /// `extend = top|bottom|Y0-Y1 SPANS [tile]` (repeatable): plain spans of the borders
    /// that supply the extra width when the window follows a wider picture.
    pub extend: Vec<ExtendLine>,
    /// `extend_max = SHAPE`: the widest picture shape the frame follows (width over height);
    /// None: the fold limit of each band.
    pub extend_max: Option<f32>,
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
    /// (`layer`, `lamp`, `image`, `bind`; `crate::surround`).
    pub spec: std::sync::Arc<crate::spec::Spec>,
}

impl Default for Sidecar {
    fn default() -> Self {
        Sidecar {
            stretch: true,
            window: None,
            lighting: None,
            keep: Default::default(),
            extend: Vec::new(),
            extend_max: None,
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
                "extend" => match parse_extend(&v) {
                    Some(line) => {
                        let used: usize = s.extend.iter().filter(|l| l.band == line.band).map(|l| l.spans.len()).sum();
                        let room = MAX_EXTEND.saturating_sub(used);
                        over += line.spans.len().saturating_sub(room);
                        let spans = line.spans.iter().copied().take(room).collect::<Vec<_>>();
                        if !spans.is_empty() {
                            s.extend.push(ExtendLine { spans, ..line });
                        }
                        true
                    }
                    None => false,
                },
                "extend_max" => parse_shape(&v).map(|a| s.extend_max = Some(a)).is_some(),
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
                // An image's file name keeps its case: it is read from `raw`.
                "image" => match std::sync::Arc::make_mut(&mut s.spec).add("image", raw) {
                    Ok(()) => true,
                    Err(e) if crate::spec::is_limit(&e) => {
                        over += 1;
                        continue;
                    }
                    Err(e) => {
                        bad.push(e);
                        continue;
                    }
                },
                "layer" | "lamp" | "bind" => match std::sync::Arc::make_mut(&mut s.spec).add(&k, &v) {
                    Ok(()) => true,
                    Err(e) if crate::spec::is_limit(&e) => {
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
            bad.push(format!("bind: {t} is not streaks, spill, a lamp or an image of this file"));
        }
        if over > 0 {
            bad.push(format!(
                "{over} entries over the limits ({} layers, {} lamps, {} images, {} binds, {MAX_KEEP} kept and {MAX_EXTEND} extend spans a band) were ignored",
                crate::spec::MAX_LAYERS,
                crate::spec::MAX_LAMPS,
                crate::spec::MAX_IMAGES,
                crate::spec::MAX_BINDS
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

/// `top 492-552, 1110-1158 tile`, `bottom 405-525`, `725-772 725-876`: the rows, the spans (commas
/// or spaces between), and `tile` (each span a whole period) or `fold` (the default).
fn parse_extend(v: &str) -> Option<ExtendLine> {
    let mut it = v.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty());
    let range = |t: &str| -> Option<[f32; 2]> {
        let (a, b) = t.split_once('-')?;
        let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        (a.is_finite() && b.is_finite() && a >= 0.0 && b > a).then_some([a, b])
    };
    let band = match it.next()? {
        "top" => ExtendBand::Top,
        "bottom" => ExtendBand::Bottom,
        t => range(t).map(|r| ExtendBand::Rows(r[0], r[1]))?,
    };
    let mut tile = false;
    let mut spans = Vec::new();
    for t in it {
        match t {
            "tile" => tile = true,
            "fold" => tile = false,
            t => spans.push(range(t)?),
        }
    }
    (!spans.is_empty()).then_some(ExtendLine { band, spans, tile })
}

/// A shape, `16:9` or `2.35` (width over height).
pub fn parse_shape(v: &str) -> Option<f32> {
    let a = match v.trim().split_once(':') {
        Some((w, h)) => w.trim().parse::<f32>().ok()? / h.trim().parse::<f32>().ok()?,
        None => v.trim().parse::<f32>().ok()?,
    };
    (a.is_finite() && (1.0..=20.0).contains(&a)).then_some(a)
}

fn yes_no(v: &str) -> Option<bool> {
    match v {
        "yes" | "true" | "on" => Some(true),
        "no" | "false" | "off" => Some(false),
        _ => None,
    }
}

/// Whether `name` is one plain file name: a single normal path component,
/// no separators, drive prefix, `..` or root.
pub fn plain_name(name: &str) -> bool {
    let mut c = Path::new(name).components();
    matches!((c.next(), c.next()), (Some(std::path::Component::Normal(n)), None) if n == name)
        && !name.contains(['/', '\\', ':'])
}
