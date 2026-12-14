//! The surround (docs/play.md, "Bezels", "Surround layers (version 1,
//! experimental)"): what is drawn round the game's picture, in a wgpu pass
//! after the picture is composed (`surround_gpu`). This file is the part with
//! no GPU in it: the Picture page's Surround setting, the layers, lamps and
//! bindings a frame's sidecar declares, the bound signals and their remap and
//! smoothing, and the flash limit on the small copy of the picture the spill
//! is made from.
//!
//! Everything here is render only: nothing reads back into the game, so the
//! emulated state cannot change with the surround on or off.

/// The Picture page's Surround row (`surround` in the settings files).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// The frame art as it was before the surround existed (the default).
    #[default]
    Art,
    /// The game's own picture carried outwards, no art.
    Spill,
    /// The frame art over the spill.
    Both,
    /// Nothing round the picture.
    Off,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Art, Mode::Spill, Mode::Both, Mode::Off];

    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s.trim() {
            "art" => Mode::Art,
            "spill" => Mode::Spill,
            "both" => Mode::Both,
            "off" => Mode::Off,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Art => "art",
            Mode::Spill => "spill",
            Mode::Both => "both",
            Mode::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Art => "Art",
            Mode::Spill => "Spill",
            Mode::Both => "Both",
            Mode::Off => "Off",
        }
    }

    /// The frame's art (and the built-in strips) is drawn.
    pub fn art(self) -> bool {
        matches!(self, Mode::Art | Mode::Both)
    }

    /// The picture is carried outwards.
    pub fn spill(self) -> bool {
        matches!(self, Mode::Spill | Mode::Both)
    }
}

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

/// A binding (`bind = TARGET SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS]`).
#[derive(Clone, PartialEq, Debug)]
pub struct Bind {
    /// `streaks` (its rate), `spill` (its brightness) or a lamp's name.
    pub target: String,
    pub signal: String,
    /// The target resolved (None: it names nothing, see `unknown_targets`).
    pub slot: Option<Slot>,
    /// The signal's index in `SIGNALS`.
    pub sig: usize,
    /// The signal's range and the range it maps to.
    pub remap: [f32; 4],
    /// The smoothing time constant, milliseconds.
    pub smooth_ms: f32,
}

/// What a sidecar declares for the surround: version 1.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spec {
    pub layers: Vec<Layer>,
    pub lamps: Vec<Lamp>,
    pub binds: Vec<Bind>,
}

/// The signals tier 0 offers a binding (docs/play.md).
pub const SIGNALS: [&str; 13] = [
    "input.start",
    "input.view1",
    "input.view2",
    "input.view3",
    "input.view4",
    "input.gas",
    "game.speed",
    "lamp.start",
    "lamp.view1",
    "lamp.view2",
    "lamp.view3",
    "lamp.view4",
    "lamp.leader",
];

/// The first of `SIGNALS` the game's lamps drive (they hold their peak).
const FIRST_LAMP_SIGNAL: usize = 7;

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

fn parse_bind(v: &str) -> Result<Bind, String> {
    let bad = |why: &str| format!("bind: {why} in '{v}' (TARGET SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS])");
    let mut p = v.split_whitespace().peekable();
    let (Some(target), Some(signal)) = (p.next(), p.next()) else { return Err(bad("target and signal wanted")) };
    if !SIGNALS.contains(&signal) {
        return Err(format!("bind: unknown signal {signal} (known: {})", SIGNALS.join(", ")));
    }
    let mut remap = [0.0, 1.0, 0.0, 1.0];
    let mut smooth_ms = 0.0;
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
    if rest.get(i) == Some(&"smooth") {
        smooth_ms = rest
            .get(i + 1)
            .and_then(|s| num(s))
            .filter(|m| (0.0..=5000.0).contains(m))
            .ok_or_else(|| bad("smooth wants milliseconds, 0 to 5000"))?;
        i += 2;
    }
    if i != rest.len() {
        return Err(bad("something left over"));
    }
    let sig = SIGNALS.iter().position(|s| *s == signal).expect("checked above");
    Ok(Bind { target: target.into(), signal: signal.into(), slot: None, sig, remap, smooth_ms })
}

/// The tier 0 input signals this redraw (0 to 1 each; `gas` is None where the
/// game has no accelerator). They are the player's own controls as the game
/// sees them, so a script's or a pad's presses count the same.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Signals {
    pub start: f32,
    pub view: [f32; 4],
    pub gas: Option<f32>,
    /// The game's own speed, 0 to 1 of the manifest's maximum (None where
    /// the game has no speed word found).
    pub speed: Option<f32>,
    /// The lamps the game drives (start, view 1 to 4, leader), 0 or 1 each;
    /// None where the game's lamp bits are not known.
    pub lamp: [Option<f32>; 6],
}

impl Signals {
    /// The signal `SIGNALS[i]`.
    pub fn at(&self, i: usize) -> Option<f32> {
        self.get(SIGNALS[i])
    }

    pub fn get(&self, name: &str) -> Option<f32> {
        match name {
            "game.speed" => self.speed,
            "lamp.start" => self.lamp[0],
            "lamp.view1" => self.lamp[1],
            "lamp.view2" => self.lamp[2],
            "lamp.view3" => self.lamp[3],
            "lamp.view4" => self.lamp[4],
            "lamp.leader" => self.lamp[5],
            "input.start" => Some(self.start),
            "input.view1" => Some(self.view[0]),
            "input.view2" => Some(self.view[1]),
            "input.view3" => Some(self.view[2]),
            "input.view4" => Some(self.view[3]),
            "input.gas" => self.gas,
            _ => None,
        }
    }
}

/// The game's signal table (speed word, lamp bits), parsed once and kept for
/// the game last asked about. A table that does not parse is an empty one.
pub fn game_table(game: &romset::Game) -> std::sync::Arc<romset::games::signals::Table> {
    use std::sync::{Arc, Mutex};
    static LAST: Mutex<Option<(&'static str, Arc<romset::games::signals::Table>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((id, t)) = last.as_ref() {
        if *id == game.id {
            return t.clone();
        }
    }
    let t = Arc::new(romset::games::signals::parse(romset::games::signals_text(game)).unwrap_or_default());
    *last = Some((game.id, t.clone()));
    t
}

/// `v` mapped from the range `r[0]..r[1]` to `r[2]..r[3]`, clamped to it. An
/// empty input range is a step at its end.
pub fn remap(v: f32, r: [f32; 4]) -> f32 {
    let t = if (r[1] - r[0]).abs() < 1e-6 {
        (v >= r[1]) as u8 as f32
    } else {
        ((v - r[0]) / (r[1] - r[0])).clamp(0.0, 1.0)
    };
    r[2] + t * (r[3] - r[2])
}

/// A bound value changes by at most this many full ranges a second,
/// whatever the binding asks: the same swing limit as the small copy
/// (`MAX_SWING`), so a lamp driven by a mashed button, or a spill
/// brightness bound to one, cannot strobe.
pub const MAX_SLEW: f32 = MAX_SWING;

/// The ranges bound values are held to: streaks' rate, the spill's
/// brightness, a lamp.
pub const RATE_MAX: f32 = 1.0;
pub const SPILL_MAX: f32 = 1.5;
pub const LAMP_MAX: f32 = 1.0;

/// One step of a smoothed value `from` towards `to` over `dt` seconds with
/// the time constant `smooth_ms`, slew limited to `MAX_SLEW` times `range`
/// a second and kept within `0..=range`.
pub fn smooth_step(from: f32, to: f32, dt: f32, smooth_ms: f32, range: f32) -> f32 {
    let a = if smooth_ms <= 0.0 { 1.0 } else { 1.0 - (-dt / (smooth_ms / 1000.0)).exp() };
    let cap = MAX_SLEW * range * dt;
    (from + ((to - from) * a).clamp(-cap, cap)).clamp(0.0, range)
}

/// What the bindings come to: the values the shader reads.
#[derive(Clone, PartialEq, Debug)]
pub struct Outputs {
    /// Streaks' rate, 0 to 1.
    pub rate: f32,
    /// The spill's brightness.
    pub spill: f32,
    /// Each lamp's value, in the spec's order.
    pub lamps: [f32; MAX_LAMPS],
}

impl Default for Outputs {
    fn default() -> Self {
        Outputs { rate: 0.0, spill: 1.0, lamps: [0.0; MAX_LAMPS] }
    }
}

/// The bindings' state: each target's smoothed value.
#[derive(Default)]
pub struct Binder {
    out: Outputs,
    started: bool,
    /// Each lamp's held peak (see `LAMP_HOLD`).
    held: [f32; MAX_LAMPS],
}

/// A lamp fed by a game's lamp output (`lamp.*`) holds its peak and lets it
/// fall over this many seconds, about two periods of the cabinet's 8-frames
/// on, 8 off view-lamp blink (0.27 s at 57.5 Hz). A blinking lamp then reads
/// as lit with a small ripple instead of 0 and 1 at 3.59 Hz (57.5 / 16), which is more
/// flashes a second than the general limit of three allows; the fall
/// (1 / 0.55 = 1.8 ranges a second) and the rise stay under `MAX_SLEW`.
pub const LAMP_HOLD: f32 = 0.55;

/// What a streaks layer runs at with nothing bound to it: a slow crawl.
pub const STREAKS_IDLE: f32 = 0.25;

impl Binder {
    /// Forget the values: the next step takes them at once (a new game,
    /// mode or sidecar must not ease in from the last one's).
    pub fn reset(&mut self) {
        *self = Binder::default();
    }

    /// The first bind for `target` whose signal the game provides, mapped:
    /// None if there is none (the target keeps its default).
    fn wanted(spec: &Spec, signals: &Signals, slot: Slot) -> Option<(f32, f32, bool)> {
        spec.binds.iter().filter(|b| b.slot == Some(slot)).find_map(|b| {
            let v = signals.at(b.sig)?;
            Some((remap(v, b.remap), b.smooth_ms, b.sig >= FIRST_LAMP_SIGNAL))
        })
    }

    /// Step the values `dt` seconds. The first step takes the value at once.
    pub fn step(&mut self, spec: &Spec, signals: &Signals, dt: f32) -> &Outputs {
        let first = !self.started;
        self.started = true;
        let dt = dt.clamp(0.0, 0.25);
        let go = |cur: &mut f32, held: &mut f32, slot: Slot, default: f32, range: f32| {
            let (mut to, ms, from_lamp) = Self::wanted(spec, signals, slot).unwrap_or((default, 0.0, false));
            to = to.clamp(0.0, range);
            if from_lamp {
                // Peak-hold: the value falls from its peak over LAMP_HOLD, not at once.
                *held = if first { to } else { to.max(*held - range * dt / LAMP_HOLD) };
                to = *held;
            } else {
                *held = 0.0;
            }
            *cur = if first { to } else { smooth_step(*cur, to, dt, ms, range) };
        };
        let mut none = 0.0;
        go(&mut self.out.rate, &mut none, Slot::Streaks, STREAKS_IDLE, RATE_MAX);
        go(&mut self.out.spill, &mut none, Slot::Spill, 1.0, SPILL_MAX);
        for i in 0..spec.lamps.len().min(MAX_LAMPS) {
            go(&mut self.out.lamps[i], &mut self.held[i], Slot::Lamp(i), 0.0, LAMP_MAX);
        }
        &self.out
    }
}

/// The seconds the streaks' clock and the bindings move by in a draw that
/// took `dt`: none while the game is paused (the menu open, photo mode, no
/// game), so the streaks hold still instead of running under the menu.
pub fn anim_dt(dt: f32, paused: bool) -> f32 {
    if paused {
        0.0
    } else {
        dt
    }
}

/// The small copy of the picture the spill is made from eases towards the
/// picture with this time constant, seconds.
pub const EASE_TAU: f32 = 0.12;

/// The most the copy's brightness may swing a second, in full ranges: 2.5
/// takes 0.4 s from black to white, so a picture flashing at any rate costs
/// the surround at most about one full swing in 0.8 s (a flash a second
/// and a bit; the general limit is three).
pub const MAX_SWING: f32 = 2.5;

/// The easing and cap `dt` seconds gives: a share of the way to the picture,
/// and the largest change of a channel (the shader applies them).
pub fn ease_params(dt: f32) -> (f32, f32) {
    let dt = dt.clamp(0.0, 0.25);
    (1.0 - (-dt / EASE_TAU).exp(), MAX_SWING * dt)
}

/// One channel of the small copy a frame later (the shader's rule, which
/// takes `ease_params` as its uniforms).
#[cfg(test)]
pub fn ease_step(prev: f32, target: f32, dt: f32) -> f32 {
    let (a, cap) = ease_params(dt);
    prev + ((target - prev) * a).clamp(-cap, cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(lines: &[(&str, &str)]) -> (Spec, Vec<String>) {
        let mut s = Spec::default();
        let bad = lines.iter().filter_map(|(k, v)| s.add(k, v).err()).collect();
        (s, bad)
    }

    /// A 4 Hz square wave on a bound input (a mashed button) swings no
    /// target a full range, whatever its remap asks for.
    #[test]
    fn bound_values_are_swing_limited_and_in_range() {
        let (s, bad) = spec(&[
            ("lamp", "go 1,2,3,4 #fff"),
            ("bind", "go input.start 0 1 0 40"),
            ("bind", "spill input.start 0 1 -3 9"),
            ("bind", "streaks input.start 0 1 0 5"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let dt = 1.0 / 60.0;
        let mut b = Binder::default();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for f in 0..240u32 {
            let on = ((f * 8 / 60) % 2) as f32;
            let sig = Signals { start: on, ..Default::default() };
            let o = b.step(&s, &sig, dt).clone();
            assert!((0.0..=LAMP_MAX).contains(&o.lamps[0]) && (0.0..=SPILL_MAX).contains(&o.spill));
            assert!((0.0..=RATE_MAX).contains(&o.rate));
            if f >= 60 {
                let v = [o.lamps[0] / LAMP_MAX, o.spill / SPILL_MAX, o.rate / RATE_MAX];
                for i in 0..3 {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
        }
        for i in 0..3 {
            assert!(hi[i] - lo[i] < 0.5, "target {i} swings {} of its range", hi[i] - lo[i]);
        }
    }

    /// Streaks and bound values stand still while paused, and go on after.
    #[test]
    fn streaks_pause_with_the_game() {
        assert_eq!(anim_dt(0.016, true), 0.0);
        assert_eq!(anim_dt(0.016, false), 0.016);
        let (s, _) = spec(&[("lamp", "go 1,2,3,4 #fff"), ("bind", "go input.start smooth 500")]);
        let mut b = Binder::default();
        let mut clock = 0.0f32;
        let on = Signals { start: 1.0, ..Default::default() };
        b.step(&s, &Signals::default(), 0.016);
        for _ in 0..30 {
            let dt = anim_dt(0.016, true);
            clock += dt;
            assert_eq!(b.step(&s, &on, dt).lamps[0], 0.0, "a paused binder does not move");
        }
        assert_eq!(clock, 0.0);
        for _ in 0..30 {
            clock += anim_dt(0.016, false);
            b.step(&s, &on, anim_dt(0.016, false));
        }
        assert!(clock > 0.4 && b.step(&s, &on, 0.0).lamps[0] > 0.0);
    }

    /// Targets and signals are resolved when the lines are read, whatever the order.
    #[test]
    fn binds_are_resolved_at_load() {
        let (s, bad) = spec(&[
            ("bind", "go game.speed"),
            ("bind", "streaks input.gas"),
            ("bind", "nosuch input.start"),
            ("lamp", "go 1,2,3,4 #fff"),
        ]);
        assert!(bad.is_empty());
        assert_eq!(s.binds[0].slot, Some(Slot::Lamp(0)));
        assert_eq!(s.binds[1].slot, Some(Slot::Streaks));
        assert_eq!(s.binds[2].slot, None);
        assert_eq!(SIGNALS[s.binds[0].sig], "game.speed");
        assert_eq!(SIGNALS[FIRST_LAMP_SIGNAL], "lamp.start");
    }

    #[test]
    fn a_reset_binder_takes_values_at_once() {
        let (s, _) = spec(&[("lamp", "go 1,2,3,4 #fff"), ("bind", "go input.start")]);
        let mut b = Binder::default();
        b.step(&s, &Signals::default(), 0.016);
        b.reset();
        assert_eq!(b.step(&s, &Signals { start: 1.0, ..Default::default() }, 0.016).lamps[0], 1.0);
        let (s2, _) = spec(&[("lamp", "a 1,2,3,4 #fff"), ("bind", "nosuch input.start"), ("bind", "a input.start")]);
        assert_eq!(s2.unknown_targets(), ["nosuch"]);
    }

    /// The game's own signals win where the game has them, and the input
    /// stand-ins take over where it has not.
    #[test]
    fn game_signals_fall_back_to_input() {
        let (s, bad) = spec(&[
            ("lamp", "start 0,0,10,10 #fff"),
            ("bind", "streaks game.speed 0 1 0 1"),
            ("bind", "streaks input.gas 0 1 0 0.6"),
            ("bind", "start lamp.start"),
            ("bind", "start input.start"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let mut b = Binder::default();
        let own = Signals { gas: Some(1.0), speed: Some(0.5), lamp: [Some(0.0); 6], start: 1.0, ..Default::default() };
        let o = b.step(&s, &own, 0.016).clone();
        assert_eq!((o.rate, o.lamps[0]), (0.5, 0.0));
        let mut b = Binder::default();
        let stand_in = Signals { gas: Some(1.0), start: 1.0, ..Default::default() };
        let o = b.step(&s, &stand_in, 0.016).clone();
        assert_eq!((o.rate, o.lamps[0]), (0.6, 1.0));
        assert_eq!(Signals::default().get("lamp.leader"), None);
        assert_eq!(own.get("lamp.view4"), Some(0.0));
    }

    /// A cabinet view lamp (8 frames on, 8 off at 57.5 Hz) bound to its lamp
    /// signal reads as lit, with a small ripple, and never swings faster than
    /// the slew limit.
    #[test]
    fn a_blinking_lamp_reads_as_lit_within_the_flash_limit() {
        let (s, bad) = spec(&[("lamp", "v 0,0,10,10 #fff"), ("bind", "v lamp.view1 0 1 0 1 smooth 0")]);
        assert!(bad.is_empty(), "{bad:?}");
        let dt = 1.0 / 57.5;
        let mut b = Binder::default();
        let (mut lo, mut hi, mut prev) = (f32::MAX, f32::MIN, 0.0f32);
        for f in 0..600u32 {
            let on = ((f / 8) % 2 == 0) as u8 as f32;
            let sig = Signals { lamp: [None, Some(on), None, None, None, None], ..Default::default() };
            let v = b.step(&s, &sig, dt).lamps[0];
            assert!(f == 0 || (v - prev).abs() <= MAX_SLEW * dt + 1e-5, "frame {f}: {prev} to {v}");
            prev = v;
            if f >= 120 {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        assert!(lo > 0.6 && hi > 0.95, "lit while blinking: {lo}..{hi}");
        // Off for good, it falls to 0 within the hold and a little more.
        let off = Signals { lamp: [None, Some(0.0), None, None, None, None], ..Default::default() };
        let mut v = 1.0;
        for _ in 0..60 {
            v = b.step(&s, &off, dt).lamps[0];
        }
        assert_eq!(v, 0.0);
    }

    #[test]
    fn mode_names_round_trip() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.name()), Some(m));
        }
        assert_eq!(Mode::default(), Mode::Art);
        assert!(Mode::Art.art() && !Mode::Art.spill() && Mode::Both.art() && Mode::Both.spill());
        assert!(!Mode::Off.art() && !Mode::Off.spill() && Mode::Spill.spill() && !Mode::Spill.art());
        assert_eq!(Mode::parse("rows"), None);
    }

    #[test]
    fn sidecar_v1_lines_parse() {
        let (s, bad) = spec(&[
            ("layer", "spill rows"),
            ("layer", "streaks"),
            ("lamp", "start 1100,780,160,160 #ffeecc"),
            ("lamp", "view1 300,780,140,140 f33"),
            ("bind", "streaks input.gas 0 1 0 0.6 smooth 400"),
            ("bind", "start input.start"),
            ("bind", "view1 input.view1 0 1 0.15 1 smooth 60"),
            ("bind", "view2 input.view2 smooth 100"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.layers, vec![Layer::Spill(SpillStyle::Rows), Layer::Streaks]);
        assert_eq!(s.spill(), Some(SpillStyle::Rows));
        assert!(s.streaks());
        assert_eq!(
            s.lamps[0],
            Lamp { name: "start".into(), rect: [1100.0, 780.0, 160.0, 160.0], color: [1.0, 238.0 / 255.0, 0.8] }
        );
        assert_eq!(s.lamps[1].color, [1.0, 0.2, 0.2]);
        assert_eq!(s.binds[0].remap, [0.0, 1.0, 0.0, 0.6]);
        assert_eq!(s.binds[0].smooth_ms, 400.0);
        assert_eq!(s.binds[1].remap, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(s.binds[1].smooth_ms, 0.0);
        assert_eq!(s.binds[2].remap, [0.0, 1.0, 0.15, 1.0]);
        assert_eq!(s.binds[3].remap, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(s.binds[3].smooth_ms, 100.0);
        // The last spill layer decides the style.
        let (s, _) = spec(&[("layer", "spill rows"), ("layer", "spill ambient")]);
        assert_eq!(s.spill(), Some(SpillStyle::Ambient));
    }

    #[test]
    fn sidecar_v1_mistakes_are_said_and_skipped() {
        let (s, bad) = spec(&[
            ("layer", "sparkles"),
            ("layer", "spill mirror"),
            ("lamp", "start 1,2,3 #fff"),
            ("lamp", "start 1,2,0,4 #fff"),
            ("lamp", "start 1,2,3,4 #gg0000"),
            ("lamp", "streaks 1,2,3,4 #fff"),
            ("lamp", "ok 1,2,3,4 #fff"),
            ("lamp", "ok 5,6,7,8 #fff"),
            ("bind", "start"),
            ("bind", "start input.nothing"),
            ("bind", "start input.start 0 1"),
            ("bind", "start input.start smooth"),
            ("bind", "start input.start smooth 99999"),
            ("bind", "start input.start 0 1 0 1 smooth 10 extra"),
            ("bind", "start input.start nan 1 0 1"),
        ]);
        assert_eq!(bad.len(), 14, "{bad:?}");
        assert!(s.layers.is_empty() && s.binds.is_empty());
        assert_eq!(s.lamps.len(), 1);
        // Counts are capped.
        let mut s = Spec::default();
        for i in 0..MAX_LAMPS + 1 {
            let r = s.add("lamp", &format!("l{i} 0,0,1,1 #fff"));
            assert_eq!(r.is_err(), i == MAX_LAMPS);
        }
    }

    #[test]
    fn remap_clamps_and_maps() {
        assert_eq!(remap(0.5, [0.0, 1.0, 0.0, 0.6]), 0.3);
        assert_eq!(remap(2.0, [0.0, 1.0, 0.0, 0.6]), 0.6);
        assert_eq!(remap(-1.0, [0.0, 1.0, 0.15, 1.0]), 0.15);
        // Reversed output, an offset input range.
        assert_eq!(remap(0.25, [0.0, 0.5, 1.0, 0.0]), 0.5);
        assert_eq!(remap(0.5, [0.5, 0.5, 0.0, 1.0]), 1.0);
        assert_eq!(remap(0.4, [0.5, 0.5, 0.0, 1.0]), 0.0);
    }

    #[test]
    fn binding_picks_the_first_signal_the_game_has_and_smooths() {
        let (s, _) = spec(&[
            ("lamp", "start 0,0,10,10 #fff"),
            ("bind", "streaks input.gas 0 1 0 0.6 smooth 300"),
            ("bind", "start input.start"),
        ]);
        let mut b = Binder::default();
        // A game without gas: the streaks keep their idle crawl.
        let none = Signals::default();
        assert_eq!(b.step(&s, &none, 0.016).rate, STREAKS_IDLE);
        // With gas: smoothed, and it never runs ahead of the exponential.
        let mut b = Binder::default();
        let gas = |g| Signals { gas: Some(g), ..Default::default() };
        b.step(&s, &gas(0.0), 0.016);
        let mut last = 0.0;
        for _ in 0..30 {
            let v = b.step(&s, &gas(1.0), 0.016).rate;
            assert!(v > last && v < 0.6, "{v}");
            last = v;
        }
        let mut ms = 0.0;
        while b.step(&s, &gas(1.0), 0.016).rate < 0.59 {
            ms += 16.0;
            assert!(ms < 3000.0);
        }
        assert!(ms > 400.0, "300 ms constant: 0.59 of 0.6 takes about {ms} ms");
        // The lamp follows the button, within the slew limit.
        let mut b = Binder::default();
        let pressed = Signals { start: 1.0, ..Default::default() };
        b.step(&s, &Signals::default(), 0.016);
        let v = b.step(&s, &pressed, 0.016).lamps[0];
        assert!(v > 0.0 && v <= MAX_SLEW * 0.016 + 1e-6, "{v}");
        // The first fallback wins only if its signal exists.
        let (s2, _) = spec(&[("bind", "streaks input.gas 0 1 0 1"), ("bind", "streaks input.start 0 1 0.5 0.5")]);
        let mut b = Binder::default();
        assert_eq!(b.step(&s2, &none, 0.016).rate, 0.5);
        let mut b = Binder::default();
        assert_eq!(b.step(&s2, &gas(0.75), 0.016).rate, 0.75);
    }

    /// The small copy cannot flash: a picture alternating between black and
    /// white at any rate moves it by less than the cap a frame, and at
    /// flash rates it hardly moves at all.
    #[test]
    fn the_small_copy_is_flash_limited() {
        let dt = 1.0 / 60.0;
        for period_frames in [1u32, 2, 3, 6, 12, 30] {
            let (mut v, mut lo, mut hi) = (0.0f32, 1.0f32, 0.0f32);
            for f in 0..600u32 {
                let target = ((f / period_frames) % 2) as f32;
                let n = ease_step(v, target, dt);
                assert!((n - v).abs() <= MAX_SWING * dt + 1e-6, "step {}", (n - v).abs());
                v = n;
                if f >= 120 {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            // A flash is a full swing and back: faster than 3 Hz (a half
            // period under 10 frames) the copy stays within a third of the range.
            if period_frames < 10 {
                assert!(hi - lo < 0.34, "period {period_frames}: swing {}", hi - lo);
            }
        }
        // A steady picture is reached, and a slow change is followed.
        let mut v = 0.0;
        for _ in 0..120 {
            v = ease_step(v, 0.8, dt);
        }
        assert!((v - 0.8).abs() < 0.01);
        // No time passing moves nothing; a huge gap is not a jump.
        assert_eq!(ease_step(0.2, 1.0, 0.0), 0.2);
        assert!(ease_step(0.0, 1.0, 5.0) <= MAX_SWING * 0.25 + 1e-6);
    }
}
