//! The surround (docs/bezels-reference.md, "What is drawn", "Surround layers"): what is drawn round the game's picture, in a wgpu pass
//! after the picture is composed (`surround_gpu`). This file is the part with
//! no GPU in it: the frame and glow switch (`Mode`), the layers, lamps and
//! bindings a frame's sidecar declares, the bound signals and their remap and
//! smoothing, and the flash limit on the small copy of the picture the spill
//! is made from.
//!
//! Everything here is render only: nothing reads back into the game, so the
//! emulated state cannot change with the surround on or off.

/// What is drawn round the picture, from the Frame row (`bezel`) and the
/// Edge glow row (`edge_glow`): the render path's one switch.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// The frame's art alone: Edge glow off.
    #[default]
    Art,
    /// The game's own picture carried outwards, no art: Frame off.
    Spill,
    /// The frame's art over the glow.
    Both,
    /// Nothing round the picture.
    Off,
}

/// The Edge glow row (`edge_glow`): whether the picture is carried outwards.
/// Auto (the default) draws what the player's frame itself declares
/// (`layer = ...` lines in its sidecar) and nothing for a frame without any.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Glow {
    #[default]
    Auto,
    On,
    Off,
}

impl Glow {
    pub const ALL: [Glow; 3] = [Glow::Auto, Glow::On, Glow::Off];

    /// `auto`, `on` or `off`.
    pub fn parse(s: &str) -> Option<Glow> {
        match s.trim() {
            "auto" => Some(Glow::Auto),
            "on" => Some(Glow::On),
            "off" => Some(Glow::Off),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Glow::Auto => "auto",
            Glow::On => "on",
            Glow::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Glow::Auto => "Auto",
            Glow::On => "On",
            Glow::Off => "Off",
        }
    }

    /// Whether the glow layers are drawn, given whether the frame in use
    /// declares surround layers.
    pub fn on(self, frame_layers: bool) -> bool {
        match self {
            Glow::Auto => frame_layers,
            Glow::On => true,
            Glow::Off => false,
        }
    }
}

/// `mode` as far as the spill goes: Both only where a spill is really drawn
/// (Edge glow On, or Auto and the frame has a `layer = spill` line). A frame
/// that asks only for streaks draws no spill to fill the sides with: its fill
/// default, its backdrop and the `wide = spill` boost are those of Art.
pub fn plan_mode(mode: Mode, glow: Glow, spill_layer: bool) -> Mode {
    match mode {
        Mode::Both if glow == Glow::Auto && !spill_layer => Mode::Art,
        m => m,
    }
}

impl Mode {
    /// The mode for a Frame that is drawn (or not) and Edge glow on or off.
    pub fn of(frame: bool, glow: bool) -> Mode {
        match (frame, glow) {
            (true, false) => Mode::Art,
            (false, true) => Mode::Spill,
            (true, true) => Mode::Both,
            (false, false) => Mode::Off,
        }
    }

    /// The frame's art is drawn.
    pub fn art(self) -> bool {
        matches!(self, Mode::Art | Mode::Both)
    }

    /// The picture is carried outwards.
    pub fn spill(self) -> bool {
        matches!(self, Mode::Spill | Mode::Both)
    }
}

pub use bezel::spec::*;

pub mod session;

/// The signals this redraw, one slot per name of [`signal_names`]: the
/// player's controls as the game sees them (a script's or a pad's presses
/// count the same), then what the game's own table reads of it. None is a
/// signal the game does not have (a bind falls to its next line).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Signals {
    v: [Option<f32>; N_SIGNALS],
    /// Bit `i`: the game has event `EVENTS[i]`.
    events: u32,
    /// The words the levels were scaled from (what the events compare).
    raw: [Option<f32>; romset::games::signals::LEVELS.len()],
    /// How many states have been loaded into the machine, and the frames it
    /// has run: a load or a jump in the frames is not a moment of the game.
    epoch: (u64, u64),
}

impl Default for Signals {
    /// The buttons up, no accelerator, nothing from the game.
    fn default() -> Self {
        let mut v = [None; N_SIGNALS];
        v[..5].fill(Some(0.0));
        Signals { v, events: 0, raw: [None; romset::games::signals::LEVELS.len()], epoch: (0, 0) }
    }
}

impl Signals {
    /// The signals the machine's controls and `table` give, read through `port`.
    pub fn read(port: &dyn romset::signal_port::SignalPort, table: &romset::games::signals::Table) -> Signals {
        let c = port.signal_controls();
        let g = table.read(port);
        let mut s = Signals::default();
        s.v[0] = Some(c.start);
        for (i, w) in c.view.iter().enumerate() {
            s.v[1 + i] = Some(*w);
        }
        s.v[5] = c.gas;
        s.v[6] = c.start2;
        s.v[7] = c.fire[0];
        s.v[8] = c.fire[1];
        for (p, row) in c.btn.iter().enumerate() {
            s.v[9 + 3 * p..12 + 3 * p].copy_from_slice(row);
        }
        s.v[15] = c.sel[0];
        s.v[16] = c.sel[1];
        s.v[17] = c.coin;
        s.v[FIRST_LEVEL..FIRST_PLAYING].copy_from_slice(&g.levels);
        s.v[FIRST_PLAYING..FIRST_OUTPUT].copy_from_slice(&g.playing);
        s.v[FIRST_OUTPUT..FIRST_EVENT].copy_from_slice(&g.outputs);
        s.events = g.events;
        s.raw = g.raw;
        s
    }

    /// These signals as read from a machine that has had `loads` states
    /// loaded and run `frames` frames (the binder's events and holds start
    /// afresh when either jumps).
    pub fn at_epoch(mut self, loads: u64, frames: u64) -> Signals {
        self.epoch = (loads, frames);
        self
    }

    /// The game's levels as `romset` reads them (what the events compare).
    fn levels(&self) -> [Option<f32>; romset::games::signals::LEVELS.len()] {
        let mut l = [None; romset::games::signals::LEVELS.len()];
        l.copy_from_slice(&self.v[FIRST_LEVEL..FIRST_PLAYING]);
        l
    }

    /// The signal `signal_names()[i]`.
    pub fn at(&self, i: usize) -> Option<f32> {
        self.v.get(i).copied().flatten()
    }

    #[cfg(test)]
    pub fn get(&self, name: &str) -> Option<f32> {
        self.at(signal_index(name)?)
    }

    /// This signal set to `value` (tests, and the stand-ins a still takes).
    #[cfg(test)]
    pub fn with(mut self, name: &str, value: Option<f32>) -> Signals {
        self.v[signal_index(name).expect("a signal name")] = value;
        self
    }

    /// This signal set with every event the game's levels allow, as a table
    /// that confirms them all (tests).
    #[cfg(test)]
    pub fn all_events(mut self) -> Signals {
        self.events = u32::MAX;
        self
    }
}

/// The game's signal table (speed word, lamp bits), parsed once and kept for
/// the game last asked about. A table that does not parse is an empty one.
pub fn game_table(game: &romset::scopes::GameKey) -> std::sync::Arc<romset::games::signals::Table> {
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
/// An image's opacity range (a target's range: 0 to 1).
pub const IMAGE_MAX: f32 = 1.0;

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
    /// Each image's opacity, in the spec's order (1 while unbound).
    pub images: [f32; MAX_IMAGES],
}

impl Default for Outputs {
    fn default() -> Self {
        Outputs { rate: 0.0, spill: 1.0, lamps: [0.0; MAX_LAMPS], images: [1.0; MAX_IMAGES] }
    }
}

/// The bindings' state: each target's smoothed value, and each bind's held
/// peak (`decay`) and, for an `add` bind, its own smoothed value.
pub struct Binder {
    out: Outputs,
    started: bool,
    held: [f32; MAX_BINDS],
    soft: [f32; MAX_BINDS],
    /// Each pulse bind's phase, 0 to 1 and wrapped: it stands still while
    /// the game does, and starts at 0 with a new game or sidecar.
    phase: [f64; MAX_BINDS],
    /// Each flicker bind's seconds since its signal came up (None: it is down).
    /// It stands still while the game does, as a pulse's phase.
    since: [Option<f64>; MAX_BINDS],
    /// The machine's loads and frames at the last step (None: no step yet).
    epoch: Option<(u64, u64)>,
    /// The last samples of the game's levels, for the events.
    events: romset::games::signals::EventState,
}

impl Default for Binder {
    fn default() -> Self {
        Binder {
            out: Outputs::default(),
            started: false,
            held: [0.0; MAX_BINDS],
            soft: [0.0; MAX_BINDS],
            phase: [0.0; MAX_BINDS],
            since: [None; MAX_BINDS],
            epoch: None,
            events: Default::default(),
        }
    }
}

/// A pulse's wave at `phase` (0 to 1, a cycle): 0 to 1, 0 at the start.
pub fn pulse_wave(phase: f64) -> f32 {
    (0.5 - 0.5 * (phase.fract() * std::f64::consts::TAU).cos()) as f32
}

/// The most frames the game may run between two steps before they are not
/// one run of the game (a hitch of a fifth of a second is): past it the
/// events start afresh, as after a load.
pub const MAX_FRAME_GAP: u64 = 12;

/// What a streaks layer runs at with nothing bound to it: a slow crawl.
pub const STREAKS_IDLE: f32 = 0.25;

/// One step's facts: whether it is the first (values are taken at once), and its seconds.
#[derive(Clone, Copy)]
struct Tick {
    first: bool,
    dt: f32,
}

impl Binder {
    /// Forget the values: the next step takes them at once (a new game,
    /// mode or sidecar must not ease in from the last one's).
    pub fn reset(&mut self) {
        *self = Binder::default();
    }

    /// Bind `i`'s mapped value, held at its peak for its decay: None if its
    /// signal is absent (its state is then at rest).
    fn bound(&mut self, spec: &Spec, signals: &Signals, i: usize, range: f32, st: Tick) -> Option<f32> {
        let Tick { first, dt } = st;
        let b = &spec.binds[i];
        let Some(v_in) = signals.at(b.sig) else {
            self.held[i] = 0.0;
            self.since[i] = None;
            return None;
        };
        let to = remap(v_in, b.remap).clamp(0.0, range);
        self.held[i] = if b.decay_ms <= 0.0 {
            0.0
        } else if first {
            to
        } else {
            // Peak-hold: the value falls from its peak over the decay, not at once.
            to.max(self.held[i] - range * dt / (b.decay_ms / 1000.0))
        };
        let v = if b.decay_ms <= 0.0 { to } else { self.held[i] };
        if let Some(kind) = b.flicker {
            // Up is the upper half of the bind's own range, whichever way round it is written.
            self.since[i] = if remap(v_in, [b.remap[0], b.remap[1], 0.0, 1.0]) <= 0.5 {
                None
            } else if let Some(t) = self.since[i] {
                Some(t + f64::from(dt))
            } else if first && kind.starts() {
                // Lit already when first seen: there is no start to show.
                Some(f64::from(b.after_ms) / 1000.0 + 60.0)
            } else {
                Some(0.0)
            };
            // The pattern works between the bind's two ends, so a dropped tube is as dim as an unlit one.
            let rest = b.remap[2].clamp(0.0, range);
            let part = self.since[i].map_or(0.0, |t| kind.at(t - f64::from(b.after_ms) / 1000.0));
            return Some(rest + (v - rest) * part);
        }
        // A pulse multiplies the (held) value by a wave: it oscillates while the value is above 0, and the
        // amplitude is the value. The held peak itself is the value, not the wave.
        let late = f64::from(b.after_ms) / 1000.0 * f64::from(b.pulse_hz);
        Some(if b.pulse_hz > 0.0 { v * pulse_wave((self.phase[i] - late).rem_euclid(1.0)) } else { v })
    }

    /// One target's value this step: the first bind (not `add` or `sub`) whose
    /// signal the game has, or `default`, plus every `add` bind whose signal it
    /// has and less every `sub` bind's, kept to `range`; and the smoothing of
    /// the bind that decided it (its time constant rising, and falling).
    fn target(
        &mut self,
        spec: &Spec,
        signals: &Signals,
        slot: Slot,
        default: f32,
        range: f32,
        st: Tick,
    ) -> (f32, [f32; 2]) {
        let Tick { first, dt } = st;
        let mut base: Option<(f32, [f32; 2])> = None;
        let mut sum = 0.0;
        for i in 0..spec.binds.len() {
            if spec.binds[i].slot != Some(slot) {
                continue;
            }
            if spec.binds[i].is_modifier() {
                match self.bound(spec, signals, i, range, st) {
                    Some(v) => {
                        // A modifier's own smoothing softens only its part (no slew: the target's limit follows).
                        let b = &spec.binds[i];
                        let ms = b.smooth_for(v > self.soft[i]);
                        let a = if ms <= 0.0 { 1.0 } else { 1.0 - (-dt / (ms / 1000.0)).exp() };
                        self.soft[i] = if first { v } else { self.soft[i] + (v - self.soft[i]) * a };
                        sum += if b.sub { -self.soft[i] } else { self.soft[i] };
                    }
                    None => self.soft[i] = 0.0,
                }
            } else if base.is_none() {
                let b = &spec.binds[i];
                base = self.bound(spec, signals, i, range, st).map(|v| (v, [b.smooth_for(true), b.smooth_for(false)]));
            } else {
                // A later candidate that is not in use is at rest.
                self.held[i] = 0.0;
            }
        }
        let (to, ms) = base.unwrap_or((default, [0.0; 2]));
        ((to + sum).clamp(0.0, range), ms)
    }

    /// Step the values `dt` seconds. The first step takes the value at once.
    pub fn step(&mut self, spec: &Spec, signals: &Signals, dt: f32) -> &Outputs {
        let first = !self.started;
        self.started = true;
        let dt = dt.clamp(0.0, 0.25);
        // Each pulse's phase moves on (wrapped, so it never jumps), all of them whether or not
        // their bind is in use now.
        for (i, b) in spec.binds.iter().enumerate() {
            if b.pulse_hz > 0.0 {
                self.phase[i] = (self.phase[i] + f64::from(dt) * f64::from(b.pulse_hz)).fract();
            }
        }
        // A state loaded, or frames that were not seen (the surround off for a while, a long hitch,
        // the frame count going back): what was sampled does not lead up to this, so no event comes
        // of the difference, and no peak held from before stays.
        let (loads, frames) = signals.epoch;
        if let Some((l0, f0)) = self.epoch {
            if loads != l0 || frames < f0 || frames - f0 > MAX_FRAME_GAP {
                self.events.reset();
                self.held = [0.0; MAX_BINDS];
            }
        }
        self.epoch = Some((loads, frames));
        // The events come from this sample of the levels against the last.
        let mut signals = *signals;
        let ev = self.events.step(&signals.levels(), &signals.raw);
        for (i, e) in ev.iter().enumerate() {
            signals.v[FIRST_EVENT + i] = e.filter(|_| signals.events >> i & 1 == 1);
        }
        let signals = &signals;
        let go = |this: &mut Binder, slot: Slot, default: f32, range: f32| -> f32 {
            let (to, [up, down]) = this.target(spec, signals, slot, default, range, Tick { first, dt });
            let cur = match slot {
                Slot::Streaks => this.out.rate,
                Slot::Spill => this.out.spill,
                Slot::Lamp(i) => this.out.lamps[i],
                Slot::Image(i) => this.out.images[i],
            };
            if first {
                to
            } else {
                smooth_step(cur, to, dt, if to > cur { up } else { down }, range)
            }
        };
        self.out.rate = go(self, Slot::Streaks, STREAKS_IDLE, RATE_MAX);
        self.out.spill = go(self, Slot::Spill, 1.0, SPILL_MAX);
        for i in 0..spec.lamps.len().min(MAX_LAMPS) {
            self.out.lamps[i] = go(self, Slot::Lamp(i), 0.0, LAMP_MAX);
        }
        for i in 0..spec.images.len().min(MAX_IMAGES) {
            self.out.images[i] = go(self, Slot::Image(i), 1.0, IMAGE_MAX);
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
            let sig = Signals::default().with("input.start", Some(on));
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
        let on = Signals::default().with("input.start", Some(1.0));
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

    /// A tube stutters as its signal comes up and then stays lit; one already lit when first seen
    /// has no start to show; and the pattern runs between the bind's two ends.
    #[test]
    fn a_tube_flickers_once_as_it_starts() {
        let (s, bad) = spec(&[("lamp", "go 1,2,3,4 #fff"), ("bind", "go game.playing 0 1 0.1 0.9 flicker tube")]);
        assert!(bad.is_empty(), "{bad:?}");
        let at = |v| Signals::default().with("game.playing", Some(v));
        let run = |b: &mut Binder, v: f32, n: usize| -> Vec<f32> {
            (0..n).map(|_| b.step(&s, &at(v), 0.016).lamps[0]).collect()
        };
        let mut b = Binder::default();
        assert!(run(&mut b, 0.0, 60).iter().all(|v| (v - 0.1).abs() < 1e-5));
        let start = run(&mut b, 1.0, 160);
        let falls = start.windows(2).filter(|w| w[1] < w[0] - 1e-4).count();
        assert!(falls > 10, "it drops out on the way up");
        assert!(start.iter().all(|v| (0.0999..=0.9001).contains(v)));
        assert!(start.windows(2).all(|w| (w[1] - w[0]).abs() <= MAX_SLEW * 0.016 + 1e-5));
        assert!(run(&mut b, 1.0, 600).iter().all(|v| (v - 0.9).abs() < 1e-4), "then it stays lit");
        run(&mut b, 0.0, 60);
        assert!(run(&mut b, 1.0, 160).windows(2).any(|w| w[1] < w[0] - 1e-4), "and again for the next game");
        let mut lit = Binder::default();
        assert!(run(&mut lit, 1.0, 160).iter().all(|v| (v - 0.9).abs() < 1e-4), "lit when first seen");
    }

    /// A fault comes now and then while its signal is up, never when it is down or missing,
    /// stands still with the game, and is the same in every run.
    #[test]
    fn a_fault_comes_now_and_then_while_its_signal_is_up() {
        let (s, bad) = spec(&[("lamp", "go 1,2,3,4 #fff"), ("bind", "go game.playing 1 0 0 1 flicker fault")]);
        assert!(bad.is_empty(), "{bad:?}");
        let run = |v: Option<f32>, dt: f32| -> Vec<f32> {
            let mut b = Binder::default();
            let sig = Signals::default().with("game.playing", v);
            (0..20_000).map(|_| b.step(&s, &sig, dt).lamps[0]).collect()
        };
        let idle = run(Some(0.0), 0.016);
        let lit = idle.iter().filter(|v| **v > 0.0).count();
        assert!((200..1200).contains(&lit), "{lit} of 20000 steps");
        assert_eq!(idle, run(Some(0.0), 0.016));
        assert!(run(Some(1.0), 0.016).iter().chain(&run(None, 0.016)).chain(&run(Some(0.0), 0.0)).all(|v| *v == 0.0));
    }

    /// An image's opacity is 1 until bound, then follows its bind like any
    /// target (remap, smoothing, add) and is held to 0..1.
    #[test]
    fn an_images_opacity_is_one_until_bound_and_follows_its_bind() {
        let (s, bad) = spec(&[("image", "lit f.png 1,2,3,4"), ("image", "plain f.png 1,2,3,4")]);
        assert!(bad.is_empty());
        let mut b = Binder::default();
        let o = b.step(&s, &Signals::default(), 0.016).clone();
        assert_eq!((o.images[0], o.images[1]), (1.0, 1.0), "unbound: opaque");
        let (s, bad) = spec(&[
            ("image", "lit f.png 1,2,3,4"),
            ("image", "plain f.png 1,2,3,4"),
            ("bind", "lit input.start 0 1 0 3"),
            ("bind", "plain input.start 0 1 0 0.5 add"),
        ]);
        assert!(bad.is_empty());
        let mut b = Binder::default();
        let off = b.step(&s, &Signals::default().with("input.start", Some(0.0)), 0.016).clone();
        assert_eq!((off.images[0], off.images[1]), (0.0, 1.0 - 0.0), "bound: follows it; add on top of the default 1");
        let on = b.step(&s, &Signals::default().with("input.start", Some(1.0)), 0.016).clone();
        assert!(on.images.iter().all(|v| (0.0..=IMAGE_MAX).contains(v)), "{:?}", on.images);
        // It cannot flash faster than the slew limit lets a target move.
        assert!(on.images[0] <= MAX_SLEW * 0.016 + 1e-6, "{:?}", on.images);
        let mut v = on.images[0];
        for _ in 0..100 {
            v = b.step(&s, &Signals::default().with("input.start", Some(1.0)), 0.016).images[0];
        }
        assert_eq!(v, 1.0);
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
        assert_eq!(signal_names()[s.binds[0].sig], "game.speed");
    }

    #[test]
    fn a_reset_binder_takes_values_at_once() {
        let (s, _) = spec(&[("lamp", "go 1,2,3,4 #fff"), ("bind", "go input.start")]);
        let mut b = Binder::default();
        b.step(&s, &Signals::default(), 0.016);
        b.reset();
        assert_eq!(b.step(&s, &Signals::default().with("input.start", Some(1.0)), 0.016).lamps[0], 1.0);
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
        let own = Signals::default()
            .with("input.gas", Some(1.0))
            .with("game.speed", Some(0.5))
            .with("lamp.start", Some(0.0))
            .with("lamp.view4", Some(0.0))
            .with("input.start", Some(1.0));
        let o = b.step(&s, &own, 0.016).clone();
        assert_eq!((o.rate, o.lamps[0]), (0.5, 0.0));
        let mut b = Binder::default();
        let stand_in = Signals::default().with("input.gas", Some(1.0)).with("input.start", Some(1.0));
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
            let sig = Signals::default().with("lamp.view1", Some(on));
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
        let off = Signals::default().with("lamp.view1", Some(0.0));
        let mut v = 1.0;
        for _ in 0..60 {
            v = b.step(&s, &off, dt).lamps[0];
        }
        assert_eq!(v, 0.0);
    }

    /// The Frame row and Edge glow make the mode: art alone, glow alone,
    /// the art over the glow, or nothing.
    #[test]
    fn the_mode_is_made_of_frame_and_glow() {
        assert_eq!(Mode::default(), Mode::of(true, false));
        assert_eq!(Mode::of(true, false), Mode::Art);
        assert_eq!(Mode::of(false, true), Mode::Spill);
        assert_eq!(Mode::of(true, true), Mode::Both);
        assert_eq!(Mode::of(false, false), Mode::Off);
        assert!(Mode::Art.art() && !Mode::Art.spill() && Mode::Both.art() && Mode::Both.spill());
        assert!(!Mode::Off.art() && !Mode::Off.spill() && Mode::Spill.spill() && !Mode::Spill.art());
    }

    /// Edge glow Auto follows the frame's own layers; On and Off do not.
    #[test]
    fn glow_auto_follows_the_frames_layers() {
        assert_eq!(Glow::default(), Glow::Auto);
        assert!(Glow::Auto.on(true) && !Glow::Auto.on(false));
        assert!(Glow::On.on(false) && !Glow::Off.on(true));
        for (s, g) in [("auto", Glow::Auto), ("on", Glow::On), ("off", Glow::Off)] {
            assert_eq!(Glow::parse(s), Some(g), "{s}");
        }
        assert_eq!(Glow::parse("spill"), None);
        assert_eq!(Glow::parse("true"), None);
        for g in Glow::ALL {
            assert_eq!(Glow::parse(g.name()), Some(g));
        }
    }

    /// Auto with a streaks-only frame keeps the plan's mode Art (no spill to
    /// fill the sides, so a dark wall, and the `wide = spill` boost stays on);
    /// a spill layer or On is Both.
    #[test]
    fn a_streaks_only_frame_plans_as_art() {
        let both = Mode::of(true, Glow::Auto.on(true));
        assert_eq!(plan_mode(both, Glow::Auto, false), Mode::Art);
        assert_eq!(plan_mode(both, Glow::Auto, true), Mode::Both);
        assert_eq!(plan_mode(Mode::of(true, true), Glow::On, false), Mode::Both);
        assert_eq!(plan_mode(Mode::Art, Glow::Off, true), Mode::Art);
        assert_eq!(plan_mode(Mode::Spill, Glow::On, false), Mode::Spill);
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
            Lamp {
                name: "start".into(),
                rect: [1100.0, 780.0, 160.0, 160.0],
                color: [1.0, 238.0 / 255.0, 0.8],
                wing: None
            }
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
        let gas = |g| Signals::default().with("input.gas", Some(g));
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
        let pressed = Signals::default().with("input.start", Some(1.0));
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

    #[test]
    fn decay_and_add_parse_in_any_order_once_each() {
        let (s, bad) = spec(&[
            ("lamp", "go 0,0,10,10 #fff"),
            ("bind", "go game.speed 0 1 0 1 smooth 50 decay 300 add"),
            ("bind", "go game.speed add decay 0"),
            ("bind", "go lamp.view1"),
            ("bind", "go lamp.view2 decay 0"),
            ("bind", "go game.health"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!((s.binds[0].smooth_ms, s.binds[0].decay_ms, s.binds[0].add), (50.0, 300.0, true));
        assert_eq!((s.binds[1].smooth_ms, s.binds[1].decay_ms, s.binds[1].add), (0.0, 0.0, true));
        assert_eq!((s.binds[2].decay_ms, s.binds[2].add), (LAMP_DECAY_MS, false), "a lamp bind decays by default");
        assert_eq!(s.binds[3].decay_ms, 0.0, "and can say it does not");
        assert_eq!(s.binds[4].signal, "game.health.p1", "a name without the player is player 1");
        let (s, bad) = spec(&[
            ("bind", "go game.speed decay"),
            ("bind", "go game.speed decay 9999"),
            ("bind", "go game.speed decay 5 decay 5"),
            ("bind", "go game.speed add add"),
            ("bind", "go game.speed 0 1 decay 5"),
            ("bind", "go game.speed event.hit"),
            ("bind", "go event.nothing"),
        ]);
        assert_eq!(bad.len(), 7, "{bad:?}");
        assert!(s.binds.is_empty());
    }

    /// `decay` holds the peak of any signal and lets it fall over the time given.
    #[test]
    fn a_decay_holds_the_peak() {
        let (s, bad) = spec(&[("bind", "streaks game.speed 0 1 0 1 decay 800"), ("bind", "streaks input.gas")]);
        assert!(bad.is_empty());
        let dt = 1.0 / 60.0;
        let mut b = Binder::default();
        let at = |v| Signals::default().with("game.speed", Some(v));
        assert_eq!(b.step(&s, &at(1.0), dt).rate, 1.0);
        let mut frames = 0;
        while b.step(&s, &at(0.0), dt).rate > 0.0 {
            frames += 1;
            assert!(frames < 120);
        }
        // 0.8 s from the peak to rest (the slew limit alone would take 0.4 s).
        assert!((46..=50).contains(&frames), "{frames} frames");
        // A rise is followed at once (within the slew limit), not delayed.
        let v = b.step(&s, &at(0.5), dt).rate;
        assert!(v > 0.0 && v <= MAX_SLEW * dt + 1e-6);
        // A game without the signal: the held peak is dropped for the fallback.
        let mut b = Binder::default();
        b.step(&s, &at(1.0), dt);
        let gas = Signals::default().with("input.gas", Some(0.3));
        let mut v = 1.0;
        for _ in 0..30 {
            v = b.step(&s, &gas, dt).rate;
        }
        assert!((v - 0.3).abs() < 1e-6, "{v}");
    }

    /// An `add` bind is summed onto the target's value and kept to its range;
    /// without its signal it adds nothing.
    #[test]
    fn an_add_bind_sits_on_top_of_the_level() {
        let (s, bad) = spec(&[
            ("bind", "streaks game.speed 0 1 0 0.5"),
            ("bind", "streaks game.time_low 0 1 0 0.3 add"),
            ("bind", "streaks input.gas 0 1 0 0.9"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let run = |sig: &Signals| {
            let mut b = Binder::default();
            b.step(&s, sig, 0.016).rate
        };
        let base = Signals::default().with("game.speed", Some(1.0)).with("input.gas", Some(1.0));
        assert_eq!(run(&base), 0.5, "no add signal: the level alone");
        assert!((run(&base.with("game.time_low", Some(1.0))) - 0.8).abs() < 1e-6);
        assert!((run(&base.with("game.time_low", Some(0.5))) - 0.65).abs() < 1e-6);
        // The first of the other binds still decides the level, and the sum is kept to the range.
        let (s2, _) =
            spec(&[("bind", "streaks game.speed 0 1 0.9 0.9"), ("bind", "streaks game.time_low 0 1 0.4 0.4 add")]);
        let mut b = Binder::default();
        assert_eq!(b.step(&s2, &base.with("game.time_low", Some(0.0)), 0.016).rate, 1.0);
        // With no level bind, an add bind rides on the target's default.
        let (s3, _) = spec(&[("bind", "streaks game.time_low 0 1 0 0.5 add")]);
        let mut b = Binder::default();
        assert_eq!(b.step(&s3, &base.with("game.time_low", Some(1.0)), 0.016).rate, STREAKS_IDLE + 0.5);
        let mut b = Binder::default();
        assert_eq!(b.step(&s3, &base, 0.016).rate, STREAKS_IDLE);
    }

    /// Whatever is bound, the cap on how fast a value moves stands.
    #[test]
    fn add_and_decay_stay_within_the_flash_limit() {
        let (s, _) = spec(&[
            ("lamp", "go 0,0,10,10 #fff"),
            ("bind", "go game.speed 0 1 0 0.5"),
            ("bind", "go game.time_low 0 1 0 1 add decay 0"),
        ]);
        let dt = 1.0 / 60.0;
        let mut b = Binder::default();
        let mut prev: Option<f32> = None;
        for f in 0..300u32 {
            let on = ((f / 2) % 2) as f32;
            let sig = Signals::default().with("game.speed", Some(1.0)).with("game.time_low", Some(on));
            let v = b.step(&s, &sig, dt).lamps[0];
            if let Some(p) = prev {
                assert!((v - p).abs() <= MAX_SLEW * dt + 1e-5, "frame {f}: {p} to {v}");
            }
            prev = Some(v);
        }
    }

    fn lamp_value(s: &Spec, b: &mut Binder, sig: &Signals, dt: f32) -> f32 {
        b.step(s, sig, dt).lamps[0]
    }

    /// `attack` and `release` smooth the way up and the way down by their own constants.
    #[test]
    fn attack_and_release_smooth_each_way_alone() {
        let (s, bad) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go game.speed 0 1 0 1 attack 40 release 1500")]);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(
            (s.binds[0].attack_ms, s.binds[0].release_ms, s.binds[0].smooth_ms),
            (Some(40.0), Some(1500.0), 0.0)
        );
        let dt = 1.0 / 60.0;
        let at = |v| Signals::default().with("game.speed", Some(v));
        let mut b = Binder::default();
        lamp_value(&s, &mut b, &at(0.0), dt);
        // Up: the 40 ms constant is faster than the slew cap lets it, so it is the cap that rises.
        let up = (1..=60).find(|_| lamp_value(&s, &mut b, &at(1.0), dt) >= 0.99).unwrap_or(99);
        assert!(up <= 30, "rises in {up} frames");
        // Down: the 1.5 s constant takes more than a second to fall half-way.
        let mut frames = 0;
        while lamp_value(&s, &mut b, &at(0.0), dt) > 0.5 {
            frames += 1;
            assert!(frames < 300);
        }
        assert!(frames > 60, "falls in {frames} frames");
        // `smooth` is both ways, and `attack` alone overrides only the way up.
        let (s, _) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go game.speed smooth 700 attack 0")]);
        assert_eq!(s.binds[0].smooth_for(true), 0.0);
        assert_eq!(s.binds[0].smooth_for(false), 700.0);
        let mut b = Binder::default();
        lamp_value(&s, &mut b, &at(0.0), dt);
        assert!(lamp_value(&s, &mut b, &at(1.0), dt) > 0.04, "an attack of 0 follows at the slew cap");
        // An add part has them too.
        let (s, _) =
            spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go game.speed 0 1 0 0.5 add attack 0 release 2000")]);
        let mut b = Binder::default();
        b.step(&s, &at(1.0), dt);
        let mut v = 0.5;
        for _ in 0..10 {
            v = lamp_value(&s, &mut b, &at(0.0), dt);
        }
        assert!(v > 0.45, "an add's release is slow: {v}");
    }

    /// `sub` takes from the level, kept to the range, and its signal missing is at rest.
    #[test]
    fn a_sub_bind_dims_and_is_clamped() {
        let (s, bad) = spec(&[
            ("lamp", "go 0,0,9,9 #fff"),
            ("bind", "go game.speed 0 1 0 0.8"),
            ("bind", "go game.wipeout 0 1 0 0.5 sub"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let base = Signals::default().with("game.speed", Some(1.0));
        let v = |sig: &Signals| lamp_value(&s, &mut Binder::default(), sig, 0.016);
        assert!((v(&base) - 0.8).abs() < 1e-6, "no wipe-out signal: the level alone");
        assert!((v(&base.with("game.wipeout", Some(1.0))) - 0.3).abs() < 1e-6);
        assert!((v(&base.with("game.wipeout", Some(0.5))) - 0.55).abs() < 1e-6);
        // More taken than there is: clamped at 0, and on a target with no level at its default (streaks 0.25).
        let (s2, _) = spec(&[
            ("lamp", "go 0,0,9,9 #fff"),
            ("bind", "go game.speed 0 1 0 0.2"),
            ("bind", "go game.wipeout 0 1 0 5 sub"),
        ]);
        assert_eq!(lamp_value(&s2, &mut Binder::default(), &base.with("game.wipeout", Some(1.0)), 0.016), 0.0);
        let (s3, _) = spec(&[("bind", "streaks game.wipeout 0 1 0 0.2 sub")]);
        let mut b = Binder::default();
        let r = b.step(&s3, &base.with("game.wipeout", Some(1.0)), 0.016).rate;
        assert!((r - (STREAKS_IDLE - 0.2)).abs() < 1e-6, "{r}");
        // add and sub are one or the other, once.
        let (s4, bad) = spec(&[
            ("bind", "streaks game.speed add sub"),
            ("bind", "streaks game.speed sub add"),
            ("bind", "streaks game.speed sub sub"),
        ]);
        assert_eq!((bad.len(), s4.binds.len()), (3, 0));
    }

    /// `pulse HZ` follows the clock, with the value as its height.
    #[test]
    fn a_pulse_oscillates_with_the_value_and_the_clock() {
        let (s, bad) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go game.time_low 0 1 0 1 pulse 1.5")]);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.binds[0].pulse_hz, 1.5);
        let dt = 1.0 / 60.0;
        let run = |level: f32, frames: u32| {
            let sig = Signals::default().with("game.time_low", Some(level));
            let mut b = Binder::default();
            (0..frames).map(|_| lamp_value(&s, &mut b, &sig, dt)).collect::<Vec<f32>>()
        };
        let full = run(1.0, 180);
        let (lo, hi) = full[60..].iter().fold((9.0f32, -9.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(lo < 0.3 && hi > 0.7, "swings {lo}..{hi}");
        // Deterministic: the same frames, the same values.
        assert_eq!(full, run(1.0, 180));
        // Half the value, half the height; no value, no light.
        let half = run(0.5, 180);
        let hh = half[60..].iter().fold(0.0f32, |h, v| h.max(*v));
        assert!(hh < 0.52 && hh > 0.35, "{hh}");
        assert!(run(0.0, 180).iter().all(|v| *v == 0.0));
        // The wave is 0 to 1, starts at 0 and has the period asked.
        assert_eq!(pulse_wave(0.0), 0.0);
        assert!((pulse_wave(0.5) - 1.0).abs() < 1e-6);
        assert!((pulse_wave(1.0)).abs() < 1e-6);
        // It stands still with the game paused, and still obeys the swing limit at its fastest.
        let (s3, _) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go game.time_low pulse 3")]);
        let sig = Signals::default().with("game.time_low", Some(1.0));
        let mut b = Binder::default();
        let mut prev = lamp_value(&s3, &mut b, &sig, dt);
        for _ in 0..240 {
            let v = lamp_value(&s3, &mut b, &sig, dt);
            assert!((v - prev).abs() <= MAX_SLEW * dt + 1e-5);
            prev = v;
        }
        let at = lamp_value(&s3, &mut b, &sig, 0.0);
        assert_eq!(lamp_value(&s3, &mut b, &sig, 0.0), at);
        // `after` moves the wave: half a period later is the other way up.
        let (s5, bad) = spec(&[
            ("lamp", "go 0,0,9,9 #fff"),
            ("lamp", "late 20,0,9,9 #fff"),
            ("bind", "go game.time_low pulse 0.5"),
            ("bind", "late game.time_low pulse 0.5 after 1000"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let mut b = Binder::default();
        for i in 0..240 {
            let o = b.step(&s5, &sig, dt);
            assert!(i < 60 || (o.lamps[0] + o.lamps[1] - 1.0).abs() < 0.02, "{i}: {:?}", &o.lamps[..2]);
        }
        // Bad pulses: none, zero, too fast, twice.
        let (s4, bad) = spec(&[
            ("bind", "streaks game.speed pulse"),
            ("bind", "streaks game.speed pulse 0"),
            ("bind", "streaks game.speed pulse 3.5"),
            ("bind", "streaks game.speed pulse 1 pulse 1"),
            ("bind", "streaks game.speed pulse fast"),
        ]);
        assert_eq!((bad.len(), s4.binds.len()), (5, 0), "{bad:?}");
    }

    /// A list of targets is one bind each, as written; the cap counts them each.
    #[test]
    fn a_list_of_targets_is_a_bind_for_each() {
        let (s, bad) = spec(&[
            ("lamp", "a 0,0,9,9 #fff"),
            ("lamp", "b 0,0,9,9 #fff"),
            ("lamp", "c 0,0,9,9 #fff"),
            ("bind", "a,b,c game.speed 0 1 0 0.5 smooth 40"),
            ("bind", "streaks,spill input.gas"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        let ts: Vec<&str> = s.binds.iter().map(|b| b.target.as_str()).collect();
        assert_eq!(ts, ["a", "b", "c", "streaks", "spill"]);
        assert!(s.binds[..3].iter().all(|b| b.smooth_ms == 40.0 && b.remap == [0.0, 1.0, 0.0, 0.5]));
        assert!(s.binds.iter().all(|b| b.slot.is_some()));
        let mut b = Binder::default();
        let o = b.step(&s, &Signals::default().with("game.speed", Some(1.0)), 0.016).clone();
        assert_eq!((o.lamps[0], o.lamps[1], o.lamps[2]), (0.5, 0.5, 0.5));
        let (s2, bad) = spec(&[
            ("bind", "a,,b game.speed"),
            ("bind", "a, game.speed"),
            ("bind", ",a game.speed"),
            ("bind", "a,a game.speed"),
            ("bind", "a,b! game.speed"),
        ]);
        assert_eq!((bad.len(), s2.binds.len()), (5, 0), "{bad:?}");
        // A list that does not fit the limit is refused whole.
        let mut s3 = Spec::default();
        for _ in 0..MAX_BINDS - 2 {
            s3.add("bind", "streaks game.speed").unwrap();
        }
        assert!(s3.add("bind", "streaks,spill,x game.speed").unwrap_err().contains("at most"));
        assert_eq!(s3.binds.len(), MAX_BINDS - 2);
        s3.add("bind", "streaks,spill game.speed").unwrap();
        assert_eq!(s3.binds.len(), MAX_BINDS);
    }

    /// The most binds a frame may have cost the pass little: this is a measure, not a limit
    /// (the cap is `MAX_BINDS`); it fails only if a step takes a tenth of a frame, even in a debug build.
    #[test]
    fn a_full_set_of_binds_costs_microseconds() {
        let mut s = Spec::default();
        for i in 0..MAX_LAMPS {
            s.add("lamp", &format!("l{i} 0,0,9,9 #fff")).unwrap();
        }
        for i in 0..MAX_BINDS {
            let t = if i % 9 == 0 { "streaks".to_string() } else { format!("l{}", i % MAX_LAMPS) };
            let mods = ["", "add", "sub smooth 100", "pulse 2 attack 20 release 800"][i % 4];
            s.add("bind", &format!("{t} game.speed 0 1 0 1 {mods}")).unwrap();
        }
        assert_eq!(s.binds.len(), MAX_BINDS);
        let sig = Signals::default().with("game.speed", Some(0.6));
        let mut b = Binder::default();
        let t = std::time::Instant::now();
        let n = 2000;
        for _ in 0..n {
            b.step(&s, &sig, 1.0 / 60.0);
        }
        let per = t.elapsed().as_secs_f64() / n as f64;
        eprintln!("{} binds: {:.1} us a step", MAX_BINDS, per * 1e6);
        assert!(per < 1.0 / 60.0 / 10.0, "{per} s a step");
    }

    /// An event fires on the sample its rule says and falls over its decay.
    #[test]
    fn an_event_is_a_spike_a_decay_shapes() {
        let (s, bad) = spec(&[
            ("lamp", "go 0,0,9,9 #fff"),
            ("bind", "go event.wipeout 0 1 0 1 decay 1000"),
            ("bind", "streaks event.checkpoint"),
        ]);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.binds[1].decay_ms, EVENT_DECAY_MS, "an event bind decays by default");
        let dt = 1.0 / 60.0;
        let lv =
            |w: f32| Signals::default().all_events().with("game.wipeout", Some(w)).with("game.time_left", Some(0.5));
        let mut b = Binder::default();
        // Riding: nothing; the first sample with a level is never an event, even with the fall already on.
        assert_eq!(b.step(&s, &lv(1.0), dt).lamps[0], 0.0);
        assert_eq!(b.step(&s, &lv(0.0), dt).lamps[0], 0.0);
        let mut peak = 0.0f32;
        let mut falling = 0;
        peak = peak.max(b.step(&s, &lv(1.0), dt).lamps[0]);
        for _ in 0..90 {
            let v = b.step(&s, &lv(1.0), dt).lamps[0];
            peak = peak.max(v);
            falling += (v > 0.0) as u32;
        }
        assert!(peak > 0.4, "the event shows: {peak}");
        assert!(falling > 40, "and lasts: {falling} frames");
        // A game that lacks the level has no event, and the bind is at rest.
        let mut b = Binder::default();
        let none = Signals::default();
        assert_eq!(b.step(&s, &none, dt).lamps[0], 0.0);
        assert_eq!(b.step(&s, &none, dt).lamps[0], 0.0);
        // The gate closing (the level absent) and opening again is not an event.
        let mut b = Binder::default();
        b.step(&s, &lv(0.0), dt);
        b.step(&s, &none, dt);
        assert_eq!(b.step(&s, &lv(1.0), dt).lamps[0], 0.0);
        // Events are redraw-rate independent: a long step with the fall in it still fires.
        let mut b = Binder::default();
        b.step(&s, &lv(0.0), dt);
        assert!(b.step(&s, &lv(1.0), 0.1).lamps[0] > 0.0);
    }

    /// A level alone gives no event: the game's table has to say it was seen (`Signals::events`).
    #[test]
    fn an_event_the_table_does_not_confirm_is_absent() {
        let (s, _) =
            spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go event.wipeout"), ("bind", "go input.start 0 1 0.2 0.2")]);
        let dt = 1.0 / 60.0;
        let sig = |w: f32| Signals::default().with("game.wipeout", Some(w));
        let mut b = Binder::default();
        b.step(&s, &sig(0.0), dt);
        // Not confirmed: the bind is skipped and the next line decides.
        for _ in 0..30 {
            let v = b.step(&s, &sig(1.0), dt).lamps[0];
            assert!(v <= 0.2 + 1e-6, "{v}");
        }
        let mut b = Binder::default();
        b.step(&s, &sig(0.0).all_events(), dt);
        let peak = (0..30).map(|_| b.step(&s, &sig(1.0).all_events(), dt).lamps[0]).fold(0.0f32, f32::max);
        assert!(peak > 0.3, "{peak}");
    }

    /// A state loaded, frames the surround did not see (it was off, or a long hitch) and the frame
    /// count going back are not moments of the game: they fire no event, and hold no peak.
    #[test]
    fn a_load_or_a_jump_in_the_frames_fires_no_event() {
        let (s, bad) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go event.wipeout 0 1 0 1 decay 1000")]);
        assert!(bad.is_empty(), "{bad:?}");
        let dt = 1.0 / 60.0;
        let at = |w: f32, loads: u64, frames: u64| {
            Signals::default().all_events().with("game.wipeout", Some(w)).at_epoch(loads, frames)
        };
        let peak =
            |b: &mut Binder, sigs: &[Signals]| sigs.iter().map(|g| b.step(&s, g, dt).lamps[0]).fold(0.0f32, f32::max);
        let run = |from: u64, n: u64, w: f32, loads: u64| (from..from + n).map(|f| at(w, loads, f)).collect::<Vec<_>>();
        // The plain case: riding, then down on the next frame, fires.
        let mut b = Binder::default();
        peak(&mut b, &run(100, 5, 0.0, 0));
        assert!(peak(&mut b, &run(105, 12, 1.0, 0)) > 0.3);
        // A state loaded where the rider is down: the count of loads changes, no event.
        let mut b = Binder::default();
        peak(&mut b, &run(100, 5, 0.0, 0));
        assert_eq!(peak(&mut b, &run(105, 30, 1.0, 1)), 0.0, "a load");
        // A load back to a frame before: no event either (and the frames going back alone is the same).
        let mut b = Binder::default();
        peak(&mut b, &run(500, 5, 0.0, 0));
        assert_eq!(peak(&mut b, &run(100, 30, 1.0, 0)), 0.0, "frames going back");
        // The surround off for a while (the frames jump) and on again with the rider down.
        let mut b = Binder::default();
        peak(&mut b, &run(100, 5, 0.0, 0));
        assert_eq!(peak(&mut b, &run(100 + 5 + MAX_FRAME_GAP + 1, 30, 1.0, 0)), 0.0, "a jump in the frames");
        // A small gap (a slow redraw or two) is still one run: the fall counts.
        let mut b = Binder::default();
        peak(&mut b, &run(100, 5, 0.0, 0));
        assert!(peak(&mut b, &run(104 + MAX_FRAME_GAP, 12, 1.0, 0)) > 0.3);
        // A peak held before a load does not carry past it.
        let mut b = Binder::default();
        peak(&mut b, &run(100, 5, 0.0, 0));
        peak(&mut b, &run(105, 10, 1.0, 0));
        assert!(b.step(&s, &at(1.0, 0, 115), dt).lamps[0] > 0.1);
        let held = b.step(&s, &at(1.0, 1, 116), dt).lamps[0];
        let later = (0..60).map(|k| b.step(&s, &at(1.0, 1, 117 + k), dt).lamps[0]).fold(1.0f32, f32::min);
        assert!(later < held && later < 0.05, "{held} then {later}");
    }

    /// A pulse's phase is wrapped on its own: a long run does not make it jump.
    #[test]
    fn a_pulse_phase_does_not_jump_over_a_long_run() {
        let (s, _) = spec(&[("lamp", "go 0,0,9,9 #fff"), ("bind", "go input.start pulse 0.7")]);
        let dt = 1.0 / 60.0;
        let on = Signals::default().with("input.start", Some(1.0));
        let mut b = Binder::default();
        let mut prev = b.step(&s, &on, dt).lamps[0];
        for f in 0..(60 * 60 * 3) {
            let v = b.step(&s, &on, dt).lamps[0];
            assert!((v - prev).abs() <= MAX_SLEW * dt + 1e-4, "frame {f}: {prev} to {v}");
            prev = v;
        }
    }
}
