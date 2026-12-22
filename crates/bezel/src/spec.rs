//! What a frame's sidecar declares for the surround (docs/bezels-reference.md, "Surround
//! layers"): layers, lamps, images and binds, and the names of the signals a bind may
//! use. No GPU and no player in it: `remodel bezel check` reads them too.

/// Limits of a frame's sidecar: layers, lamps and binds.
pub const MAX_LAYERS: usize = 16;
pub const MAX_LAMPS: usize = 32;
pub const MAX_IMAGES: usize = 16;
pub const MAX_BINDS: usize = 128;

/// The fastest a `pulse` may go, hertz: the general limit of three flashes a
/// second (docs/bezels-reference.md, "Flash limits").
pub const MAX_PULSE_HZ: f32 = 3.0;

/// Lamp rectangles (art pixels) stay within this, so no sum of them overflows.
const MAX_COORD: f32 = 65536.0;

/// Whether `e`, from `Spec::add`, says a limit was reached.
pub fn is_limit(e: &str) -> bool {
    e.contains(": at most ")
}

/// A spill style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpillStyle {
    /// Each edge row or column carried outwards, blurred and dimmed with
    /// distance.
    Rows,
    /// The whole picture, heavily blurred, as light.
    Ambient,
}

/// A layer a sidecar declares (`layer = ...`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Spill(SpillStyle),
    Streaks,
}

/// A lamp (`lamp = NAME x,y,w,h COLOR`): a light at a place in the frame's
/// art (art pixels, like `window`), lit by the value bound to its name.
#[derive(Clone, PartialEq, Debug)]
pub struct Lamp {
    pub name: String,
    pub rect: [f32; 4],
    pub color: [f32; 3],
    /// `on left|right`: the box is in that wing picture's pixels (0 left, 1
    /// right), not the frame art's.
    pub wing: Option<usize>,
}

/// An image (`image = NAME FILE x,y,w,h`): a picture placed at a box in the
/// frame's art (art pixels, like a lamp's), its opacity the value bound to
/// its name (1 when unbound). `file` is a plain name beside the frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Image {
    pub name: String,
    pub file: String,
    pub rect: [f32; 4],
    /// `on left|right`: the box is in that wing picture's pixels (0 left, 1
    /// right), not the frame art's.
    pub wing: Option<usize>,
}

/// What a bind's target is, resolved when the sidecar is read (not by name
/// each frame).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Streaks,
    Spill,
    /// A lamp, by its index in the spec.
    Lamp(usize),
    /// An image's opacity, by its index in the spec.
    Image(usize),
}

/// A binding (`bind = TARGET[,TARGET...] SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [attack MS] [release MS]
/// [decay MS] [pulse HZ] [add|sub]`; a list of targets is one bind each).
#[derive(Clone, PartialEq, Debug)]
pub struct Bind {
    /// `streaks` (its rate), `spill` (its brightness), a lamp's or an image's name.
    pub target: String,
    pub signal: String,
    /// The target resolved (None: it names nothing, see `unknown_targets`).
    pub slot: Option<Slot>,
    /// The signal's index in `signal_names()`.
    pub sig: usize,
    /// The signal's range and the range it maps to.
    pub remap: [f32; 4],
    /// The smoothing time constant, milliseconds (both ways unless `attack`
    /// or `release` says otherwise).
    pub smooth_ms: f32,
    /// The time constant while the value rises, when `attack` says it.
    pub attack_ms: Option<f32>,
    /// The time constant while the value falls, when `release` says it.
    pub release_ms: Option<f32>,
    /// `pulse HZ`: the value is multiplied by a wave of this rate, 0 (none)
    /// to `MAX_PULSE_HZ`, so it oscillates while the value is above 0.
    pub pulse_hz: f32,
    /// How long the bound value takes to fall from its peak back to rest,
    /// milliseconds: it follows the signal upwards at once and falls no
    /// faster than that. A `lamp.*` signal's bind has `LAMP_DECAY_MS` unless
    /// it says otherwise, any other 0 (no hold).
    pub decay_ms: f32,
    /// The bind is added to the target's value, not a candidate for it.
    pub add: bool,
    /// The bind is taken from the target's value (`sub`), not a candidate for it.
    pub sub: bool,
}

impl Bind {
    /// The smoothing time constant while the value rises (`rising`) or falls.
    pub fn smooth_for(&self, rising: bool) -> f32 {
        if rising { self.attack_ms } else { self.release_ms }.unwrap_or(self.smooth_ms)
    }

    /// The bind is added or subtracted rather than a candidate for the value.
    pub fn is_modifier(&self) -> bool {
        self.add || self.sub
    }
}

/// What a sidecar declares for the surround: version 1.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spec {
    pub layers: Vec<Layer>,
    pub lamps: Vec<Lamp>,
    pub images: Vec<Image>,
    pub binds: Vec<Bind>,
}

/// How many of [`INPUTS`] every game has (start, the four views, gas); the
/// rest only games with those controls have, and are checked per game.
pub const BASE_INPUTS: usize = 6;

/// The tier 0 signals, from the player's controls (docs/bezels-reference.md).
pub const INPUTS: [&str; 17] = [
    "input.start",
    "input.view1",
    "input.view2",
    "input.view3",
    "input.view4",
    "input.gas",
    "input.start2",
    "input.fire1",
    "input.fire2",
    "input.p1.btn1",
    "input.p1.btn2",
    "input.p1.btn3",
    "input.p2.btn1",
    "input.p2.btn2",
    "input.p2.btn3",
    "input.sel1",
    "input.sel2",
];

/// Every signal a bind may name, in the order `Signals` holds them: the
/// controls, then the game's levels, whether a credit is in play, and its
/// lamps and outputs (`romset::games::signals`).
pub fn signal_names() -> &'static [&'static str] {
    use romset::games::signals::{EVENTS, LEVELS, OUTPUTS, PLAYING};
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| INPUTS.iter().chain(&LEVELS).chain(&PLAYING).chain(&OUTPUTS).chain(&EVENTS).copied().collect())
}

/// The index of signal `name` (a bind may write `game.health` for
/// `game.health.p1`).
pub fn signal_index(name: &str) -> Option<usize> {
    let name = romset::games::signals::canonical(name);
    signal_names().iter().position(|s| *s == name)
}

pub const FIRST_LEVEL: usize = INPUTS.len();
pub const FIRST_PLAYING: usize = FIRST_LEVEL + romset::games::signals::LEVELS.len();
pub const FIRST_OUTPUT: usize = FIRST_PLAYING + romset::games::signals::PLAYING.len();
/// How many signals there are.
pub const FIRST_EVENT: usize = FIRST_OUTPUT + romset::games::signals::OUTPUTS.len();
pub const N_SIGNALS: usize = FIRST_EVENT + romset::games::signals::EVENTS.len();

/// A bind fed by a game's lamp output (`lamp.*`) falls from its peak over
/// this long by default (milliseconds): about two periods of the cabinet's
/// 8-frames on, 8 off view-lamp blink (0.27 s at 57.5 Hz). A blinking lamp
/// then reads as lit with a small ripple instead of 0 and 1 at 3.59 Hz
/// (57.5 / 16), which is more flashes a second than the general limit of
/// three allows; the fall (1 / 0.55 = 1.8 ranges a second) and the rise stay
/// under the slew limit.
pub const LAMP_DECAY_MS: f32 = 550.0;

/// A bind fed by an event (`event.*`) falls from its peak over this long by
/// default: an event is one sample, and a bind that does not say `decay`
/// would show it for a frame.
pub const EVENT_DECAY_MS: f32 = 600.0;

impl Spec {
    /// Resolve every bind's target against the lamps (a lamp may be declared
    /// after the binds that name it).
    fn resolve(&mut self) {
        for b in &mut self.binds {
            b.slot = match b.target.as_str() {
                "streaks" => Some(Slot::Streaks),
                "spill" => Some(Slot::Spill),
                t => self
                    .lamps
                    .iter()
                    .position(|l| l.name == t)
                    .map(Slot::Lamp)
                    .or_else(|| self.images.iter().position(|i| i.name == t).map(Slot::Image)),
            };
        }
    }

    /// Targets of binds that name nothing: not `streaks`, `spill`, a lamp or an image.
    pub fn unknown_targets(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        for b in &self.binds {
            let t = b.target.as_str();
            let known = self.lamps.iter().any(|l| l.name == t) || self.images.iter().any(|i| i.name == t);
            if !matches!(t, "streaks" | "spill") && !known && !v.contains(&t) {
                v.push(t);
            }
        }
        v
    }

    /// The layers that draw: with none declared, the spill the Surround
    /// setting asks for is rows.
    pub fn spill(&self) -> Option<SpillStyle> {
        self.layers.iter().rev().find_map(|l| if let Layer::Spill(s) = l { Some(*s) } else { None })
    }

    pub fn streaks(&self) -> bool {
        self.layers.contains(&Layer::Streaks)
    }

    /// Read one `layer`, `lamp`, `image` or `bind` line's value into the spec; Err
    /// says why it was not understood.
    pub fn add(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key {
            "layer" => {
                let l = match v.split_whitespace().collect::<Vec<_>>().as_slice() {
                    ["spill", "rows"] | ["spill"] => Layer::Spill(SpillStyle::Rows),
                    ["spill", "ambient"] => Layer::Spill(SpillStyle::Ambient),
                    ["streaks"] => Layer::Streaks,
                    _ => return Err(format!("layer: cannot read '{v}' (spill rows, spill ambient, streaks)")),
                };
                if self.layers.len() >= MAX_LAYERS {
                    return Err(format!("layer: at most {MAX_LAYERS}"));
                }
                self.layers.push(l);
            }
            "lamp" => {
                let l = parse_lamp(v)?;
                if self.lamps.len() >= MAX_LAMPS {
                    return Err(format!("lamp: at most {MAX_LAMPS}"));
                }
                if self.lamps.iter().any(|o| o.name == l.name) || self.images.iter().any(|o| o.name == l.name) {
                    return Err(format!("lamp: {} is already there", l.name));
                }
                self.lamps.push(l);
                self.resolve();
            }
            "image" => {
                let i = parse_image(v)?;
                if self.images.len() >= MAX_IMAGES {
                    return Err(format!("image: at most {MAX_IMAGES}"));
                }
                if self.images.iter().any(|o| o.name == i.name) || self.lamps.iter().any(|o| o.name == i.name) {
                    return Err(format!("image: {} is already there", i.name));
                }
                self.images.push(i);
                self.resolve();
            }
            "bind" => {
                // `a,b,c` as a target is one bind for each (they count against the limit each).
                let binds = parse_bind(v)?;
                if self.binds.len() + binds.len() > MAX_BINDS {
                    return Err(format!("bind: at most {MAX_BINDS}"));
                }
                self.binds.extend(binds);
                self.resolve();
            }
            _ => return Err(format!("unknown key {key}")),
        }
        Ok(())
    }
}

/// A lamp's or image's name: letters, digits, `_` and `-`, and not a name
/// bind targets already have.
fn usable_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !matches!(name, "streaks" | "spill")
}

/// `x,y,w,h` of a box in the art's pixels.
fn parse_box(s: &str) -> Option<[f32; 4]> {
    let n: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let sane = n.len() == 4 && n.iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD) && n[2] > 0.0 && n[3] > 0.0;
    (sane && s.split(',').count() == 4).then(|| [n[0], n[1], n[2], n[3]])
}

/// The optional tail of a lamp or image line: `on left` or `on right`.
fn parse_on(tail: &[&str], what: &str) -> Result<Option<usize>, String> {
    match tail {
        [] => Ok(None),
        [on, side] if on.eq_ignore_ascii_case("on") && side.eq_ignore_ascii_case("left") => Ok(Some(0)),
        [on, side] if on.eq_ignore_ascii_case("on") && side.eq_ignore_ascii_case("right") => Ok(Some(1)),
        _ => Err(format!("{what}: only `on left` or `on right` may follow the box")),
    }
}

/// `NAME FILE x,y,w,h [on left|right]`; `v` is as written (the file keeps its case, the
/// name is lower-cased as every target name is).
fn parse_image(v: &str) -> Result<Image, String> {
    let bad = || format!("image: cannot read '{v}' (NAME FILE x,y,w,h [on left|right])");
    let p: Vec<&str> = v.split_whitespace().collect();
    if p.len() < 3 {
        return Err(bad());
    }
    let name = p[0].to_ascii_lowercase();
    if !usable_name(&name) {
        return Err(format!("image: '{}' is not a usable name", p[0]));
    }
    if !crate::sidecar::plain_name(p[1]) {
        return Err(format!("image: '{}' is not a plain file name beside the frame", p[1]));
    }
    let rect = parse_box(p[2]).ok_or_else(bad)?;
    let wing = parse_on(&p[3..], "image")?;
    Ok(Image { name, file: p[1].to_string(), rect, wing })
}

fn parse_lamp(v: &str) -> Result<Lamp, String> {
    let bad = || format!("lamp: cannot read '{v}' (NAME x,y,w,h #rrggbb [on left|right])");
    let p: Vec<&str> = v.split_whitespace().collect();
    if p.len() < 3 {
        return Err(bad());
    }
    let name = p[0];
    if !usable_name(name) {
        return Err(format!("lamp: '{name}' is not a usable name"));
    }
    let rect = parse_box(p[1]).ok_or_else(bad)?;
    let color = parse_color(p[2]).ok_or_else(|| format!("lamp: colour '{}' is not #rrggbb", p[2]))?;
    let wing = parse_on(&p[3..], "lamp")?;
    Ok(Lamp { name: name.into(), rect, color, wing })
}

/// `#rrggbb` or `#rgb` (the `#` may be left out).
pub fn parse_color(s: &str) -> Option<[f32; 3]> {
    let h = s.strip_prefix('#').unwrap_or(s);
    if !h.is_ascii() || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let ch = |a: &str| u8::from_str_radix(a, 16).ok().map(|v| v as f32 / 255.0);
    match h.len() {
        6 => Some([ch(&h[0..2])?, ch(&h[2..4])?, ch(&h[4..6])?]),
        3 => {
            let d = |i: usize| ch(&format!("{0}{0}", &h[i..i + 1]));
            Some([d(0)?, d(1)?, d(2)?])
        }
        _ => None,
    }
}

const BIND_USAGE: &str =
    "TARGET[,TARGET...] SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [attack MS] [release MS] [decay MS] [pulse HZ] [add|sub]";

fn parse_bind(v: &str) -> Result<Vec<Bind>, String> {
    let bad = |why: &str| format!("bind: {why} in '{v}' ({BIND_USAGE})");
    let mut p = v.split_whitespace();
    let (Some(target), Some(signal)) = (p.next(), p.next()) else { return Err(bad("target and signal wanted")) };
    let Some(sig) = signal_index(signal) else {
        return Err(format!("bind: unknown signal {signal} (known: {})", signal_names().join(", ")));
    };
    let targets: Vec<&str> = target.split(',').collect();
    for (n, t) in targets.iter().enumerate() {
        let name_ok = !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !name_ok || targets[..n].contains(t) {
            return Err(bad(&format!("'{t}' is not a usable target (names, separated by ',', each once)")));
        }
    }
    let mut remap = [0.0, 1.0, 0.0, 1.0];
    let (mut smooth_ms, mut attack_ms, mut release_ms, mut decay_ms) = (None, None, None, None);
    let (mut pulse_hz, mut add, mut sub) = (None, false, false);
    let rest: Vec<&str> = p.collect();
    let mut i = 0;
    let num = |s: &str| s.parse::<f32>().ok().filter(|x| x.is_finite());
    if rest.get(i).is_some_and(|s| num(s).is_some()) {
        let n: Vec<f32> = rest[i..].iter().take(4).filter_map(|s| num(s)).collect();
        if n.len() != 4 {
            return Err(bad("four numbers wanted for the remap"));
        }
        remap = [n[0], n[1], n[2], n[3]];
        i += 4;
    }
    // `smooth MS`, `attack MS`, `release MS`, `decay MS`, `pulse HZ`, and `add` or `sub`, each once, in any order.
    while let Some(word) = rest.get(i) {
        let ms = |what: &str| {
            rest.get(i + 1)
                .and_then(|s| num(s))
                .filter(|m| (0.0..=5000.0).contains(m))
                .ok_or_else(|| bad(&format!("{what} wants milliseconds, 0 to 5000")))
        };
        match *word {
            "smooth" if smooth_ms.is_none() => {
                smooth_ms = Some(ms("smooth")?);
                i += 2;
            }
            "attack" if attack_ms.is_none() => {
                attack_ms = Some(ms("attack")?);
                i += 2;
            }
            "release" if release_ms.is_none() => {
                release_ms = Some(ms("release")?);
                i += 2;
            }
            "pulse" if pulse_hz.is_none() => {
                let hz = rest.get(i + 1).and_then(|s| num(s)).filter(|h| *h > 0.0 && *h <= MAX_PULSE_HZ);
                pulse_hz = Some(hz.ok_or_else(|| bad(&format!("pulse wants hertz above 0, at most {MAX_PULSE_HZ}")))?);
                i += 2;
            }
            "decay" if decay_ms.is_none() => {
                decay_ms = Some(ms("decay")?);
                i += 2;
            }
            "add" if !add && !sub => {
                add = true;
                i += 1;
            }
            "sub" if !add && !sub => {
                sub = true;
                i += 1;
            }
            _ => return Err(bad("something left over")),
        }
    }
    let decay_ms = decay_ms.unwrap_or(if signal.starts_with("lamp.") {
        LAMP_DECAY_MS
    } else if signal.starts_with("event.") {
        EVENT_DECAY_MS
    } else {
        0.0
    });
    Ok(targets
        .iter()
        .map(|t| Bind {
            target: (*t).into(),
            signal: signal_names()[sig].into(),
            slot: None,
            sig,
            remap,
            smooth_ms: smooth_ms.unwrap_or(0.0),
            attack_ms,
            release_ms,
            pulse_hz: pulse_hz.unwrap_or(0.0),
            decay_ms,
            add,
            sub,
        })
        .collect())
}
