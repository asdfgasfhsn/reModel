//! What a frame's sidecar declares for the surround (docs/bezels-reference.md, "Surround
//! layers"): layers, lamps and binds, and the names of the signals a bind may
//! use. No GPU and no player in it: `remodel bezel check` reads them too.

/// Limits of a frame's sidecar: layers, lamps and binds.
pub const MAX_LAYERS: usize = 16;
pub const MAX_LAMPS: usize = 16;
pub const MAX_BINDS: usize = 32;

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
}

/// What a bind's target is, resolved when the sidecar is read (not by name
/// each frame).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Streaks,
    Spill,
    /// A lamp, by its index in the spec.
    Lamp(usize),
}

/// A binding (`bind = TARGET SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [decay MS] [add]`).
#[derive(Clone, PartialEq, Debug)]
pub struct Bind {
    /// `streaks` (its rate), `spill` (its brightness) or a lamp's name.
    pub target: String,
    pub signal: String,
    /// The target resolved (None: it names nothing, see `unknown_targets`).
    pub slot: Option<Slot>,
    /// The signal's index in `signal_names()`.
    pub sig: usize,
    /// The signal's range and the range it maps to.
    pub remap: [f32; 4],
    /// The smoothing time constant, milliseconds.
    pub smooth_ms: f32,
    /// How long the bound value takes to fall from its peak back to rest,
    /// milliseconds: it follows the signal upwards at once and falls no
    /// faster than that. A `lamp.*` signal's bind has `LAMP_DECAY_MS` unless
    /// it says otherwise, any other 0 (no hold).
    pub decay_ms: f32,
    /// The bind is added to the target's value, not a candidate for it.
    pub add: bool,
}

/// What a sidecar declares for the surround: version 1.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spec {
    pub layers: Vec<Layer>,
    pub lamps: Vec<Lamp>,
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
    use romset::games::signals::{LEVELS, OUTPUTS, PLAYING};
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| INPUTS.iter().chain(&LEVELS).chain(&PLAYING).chain(&OUTPUTS).copied().collect())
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
pub const N_SIGNALS: usize = FIRST_OUTPUT + romset::games::signals::OUTPUTS.len();

/// A bind fed by a game's lamp output (`lamp.*`) falls from its peak over
/// this long by default (milliseconds): about two periods of the cabinet's
/// 8-frames on, 8 off view-lamp blink (0.27 s at 57.5 Hz). A blinking lamp
/// then reads as lit with a small ripple instead of 0 and 1 at 3.59 Hz
/// (57.5 / 16), which is more flashes a second than the general limit of
/// three allows; the fall (1 / 0.55 = 1.8 ranges a second) and the rise stay
/// under the slew limit.
pub const LAMP_DECAY_MS: f32 = 550.0;

impl Spec {
    /// Resolve every bind's target against the lamps (a lamp may be declared
    /// after the binds that name it).
    fn resolve(&mut self) {
        for b in &mut self.binds {
            b.slot = match b.target.as_str() {
                "streaks" => Some(Slot::Streaks),
                "spill" => Some(Slot::Spill),
                t => self.lamps.iter().position(|l| l.name == t).map(Slot::Lamp),
            };
        }
    }

    /// Targets of binds that name nothing: not `streaks`, `spill` or a lamp.
    pub fn unknown_targets(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        for b in &self.binds {
            let t = b.target.as_str();
            if !matches!(t, "streaks" | "spill") && !self.lamps.iter().any(|l| l.name == t) && !v.contains(&t) {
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

    /// Read one `layer`, `lamp` or `bind` line's value into the spec; Err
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
                if self.lamps.iter().any(|o| o.name == l.name) {
                    return Err(format!("lamp: {} is already there", l.name));
                }
                self.lamps.push(l);
                self.resolve();
            }
            "bind" => {
                let b = parse_bind(v)?;
                if self.binds.len() >= MAX_BINDS {
                    return Err(format!("bind: at most {MAX_BINDS}"));
                }
                self.binds.push(b);
                self.resolve();
            }
            _ => return Err(format!("unknown key {key}")),
        }
        Ok(())
    }
}

fn parse_lamp(v: &str) -> Result<Lamp, String> {
    let bad = || format!("lamp: cannot read '{v}' (NAME x,y,w,h #rrggbb)");
    let p: Vec<&str> = v.split_whitespace().collect();
    if p.len() != 3 {
        return Err(bad());
    }
    let name = p[0];
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') || matches!(name, "streaks" | "spill") {
        return Err(format!("lamp: '{name}' is not a usable name"));
    }
    let n: Vec<f32> = p[1].split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let sane = n.len() == 4 && n.iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD) && n[2] > 0.0 && n[3] > 0.0;
    if !sane || p[1].split(',').count() != 4 {
        return Err(bad());
    }
    let color = parse_color(p[2]).ok_or_else(|| format!("lamp: colour '{}' is not #rrggbb", p[2]))?;
    Ok(Lamp { name: name.into(), rect: [n[0], n[1], n[2], n[3]], color })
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

const BIND_USAGE: &str = "TARGET SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [decay MS] [add]";

fn parse_bind(v: &str) -> Result<Bind, String> {
    let bad = |why: &str| format!("bind: {why} in '{v}' ({BIND_USAGE})");
    let mut p = v.split_whitespace();
    let (Some(target), Some(signal)) = (p.next(), p.next()) else { return Err(bad("target and signal wanted")) };
    let Some(sig) = signal_index(signal) else {
        return Err(format!("bind: unknown signal {signal} (known: {})", signal_names().join(", ")));
    };
    let mut remap = [0.0, 1.0, 0.0, 1.0];
    let (mut smooth_ms, mut decay_ms, mut add) = (None, None, false);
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
    // `smooth MS`, `decay MS` and `add`, each once, in any order.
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
            "decay" if decay_ms.is_none() => {
                decay_ms = Some(ms("decay")?);
                i += 2;
            }
            "add" if !add => {
                add = true;
                i += 1;
            }
            _ => return Err(bad("something left over")),
        }
    }
    let decay_ms = decay_ms.unwrap_or(if signal.starts_with("lamp.") { LAMP_DECAY_MS } else { 0.0 });
    Ok(Bind {
        target: target.into(),
        signal: signal_names()[sig].into(),
        slot: None,
        sig,
        remap,
        smooth_ms: smooth_ms.unwrap_or(0.0),
        decay_ms,
        add,
    })
}
