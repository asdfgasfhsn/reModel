//! The limits, and what may be sent at a moment: arming, ramp-in, slew, the
//! silence watchdog, the stops and the swing detector. Pure: time is passed
//! in. Numbers are our own, to be tuned (docs/force-feedback.md, section 8).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How much may be sent, by system. Windows has half: its path has not met a
/// wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Every force together at most, of full: the push and the centring.
    pub total: f32,
    /// The strength setting, percent of the wheel's full force: the most and
    /// the default.
    pub strength: u8,
    pub default: u8,
    /// The centring setting's default, percent of the most.
    pub centring: u8,
}

impl Limits {
    /// The one place the cap is set.
    pub const fn of(windows: bool) -> Limits {
        if windows {
            // (The most the game can ask is then 15% of the wheel's full
            // strength: the test does not try the centring.)
            Limits { total: 0.60, strength: 60, default: 30, centring: 60 }
        } else {
            Limits { total: 0.60, strength: 60, default: 30, centring: 100 }
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        HERE
    }
}

/// This build's. (The shared tests use Linux's numbers on every system, and
/// ask for Windows' where they mean them.)
const HERE: Limits = Limits::of(cfg!(all(windows, not(test))));
pub const STRENGTH_DEFAULT: u8 = HERE.default;
pub const STRENGTH_MAX: u8 = HERE.strength;

/// The "smallest force" setting at most, percent: where the push test can put
/// a wheel's friction ([`super::push_test::PushTest::floor`]).
pub const MIN_MAX: u8 = 20;
/// A game's push under this part of its most fades from nothing up to the
/// smallest force.
const FLOOR_FROM: f32 = 0.05;
/// Spring or autocentre at most, of full.
pub const CENTRING_MAX: f32 = 0.25;
/// [`Limits::total`] of this build.
pub const TOTAL_MAX: f32 = HERE.total;
/// How fast a force may rise, in full forces a second.
pub const SLEW: f32 = 8.0;
/// The longest step one tick's slew counts for.
const SLEW_STEP: Duration = Duration::from_millis(10);
pub const RAMP_IN: Duration = Duration::from_secs(1);
/// No game frame for this long: stop.
pub const SILENCE: Duration = Duration::from_millis(150);
/// The wheel's turn before any force, degrees.
pub const ARM_DEGREES: f32 = 5.0;
/// The push test's ramps and hold, and its strongest step.
pub const PULSE_RAMP: Duration = Duration::from_millis(300);
pub const PULSE_HOLD: Duration = Duration::from_millis(500);
/// (The test's first push; the steps are in [`super::push_test`].)
pub const PULSE_FIRST: f32 = 0.15;
pub const PULSE_MAX: f32 = 0.35;
pub const HOLD_LEASE: Duration = Duration::from_millis(300);

/// A reversal counts when the wheel swung this far since the last one.
const SWING_DEGREES: f32 = 10.0;
const SWING_BACK: f32 = 2.0;
const SWING_COUNT: usize = 4;
const SWING_WINDOW: Duration = Duration::from_millis(1500);
const SWING_GRACE: Duration = Duration::from_secs(1);

/// The player's settings of one wheel, as the engine uses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    pub strength: u8,
    pub min: u8,
    pub centring: u8,
    pub invert: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Tune { strength: STRENGTH_DEFAULT, min: 0, centring: HERE.centring, invert: false }
    }
}

/// What the game asks for after one of its frames.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: Instant,
    /// -1 (left) to 1 (right), before the strength setting.
    pub push: f32,
    /// 0 to 1 of the most centring allowed.
    pub centring: f32,
    /// The wheel from its centre, degrees, right positive; None: not read yet.
    pub wheel: Option<f32>,
    /// The same for the swing detector, which takes a wheel of unknown
    /// rotation to turn further.
    pub swing: Option<f32>,
    pub driven: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Paused,
    Focus,
    Silence,
    /// The stop key: held until restart.
    Key,
    /// An upload failed: held until restart.
    Error,
    /// The wheel was swinging: held until the game is left.
    Swing,
    /// The spring drove the wheel to one side: held until the game is left.
    Drift,
}

impl Cause {
    pub fn text(self) -> &'static str {
        match self {
            Cause::Paused => "paused",
            Cause::Focus => "window not focused",
            Cause::Silence => "no game frames",
            Cause::Key => "stop key",
            Cause::Error => "the wheel refused a command",
            Cause::Swing => "the wheel was swinging",
            Cause::Drift => "the centring drove the wheel to one side",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// For the wheel to be turned, or the game to be driven.
    Waiting,
    Ramping,
    On,
    Stopped(Cause),
}

impl State {
    pub fn text(self) -> &'static str {
        match self {
            State::Off => "off",
            State::Waiting => "waiting",
            State::Ramping => "ramping",
            State::On => "on",
            State::Stopped(c) => c.text(),
        }
    }
}

/// What the wheel should be doing now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Command {
    pub state: State,
    /// Whether any force may play; false: all stopped.
    pub on: bool,
    /// The constant force, -1 to 1 of full, right positive, inverted if the
    /// wheel is.
    pub push: f32,
    /// Spring or autocentre, 0 to [`CENTRING_MAX`].
    pub centring: f32,
}

/// A game's push (-1 to 1) as a force of full: from just above nothing it
/// starts at `floor`, what the wheel's friction lets be felt, and rises to
/// `strength` at the game's most. No step at zero.
fn floored(push: f32, floor: f32, strength: f32) -> f32 {
    let size = push.abs();
    (floor * (size / FLOOR_FROM).min(1.0) + (strength - floor) * size).copysign(push)
}

#[derive(Default)]
struct Swing {
    /// The way the wheel is going, its furthest point and the one before.
    way: f32,
    extreme: f32,
    before: f32,
    /// Reversals: when, and our force's sign then.
    turns: VecDeque<(Instant, f32)>,
    since: Option<Instant>,
}

impl Swing {
    /// Note where the wheel is; true when it has swung back and forth with
    /// our force changing sides with it.
    fn swinging(&mut self, at: f32, force: f32, now: Instant) -> bool {
        if self.way == 0.0 {
            (self.way, self.extreme, self.before) = (1.0, at, at);
        }
        if (at - self.extreme) * self.way > 0.0 {
            self.extreme = at;
        } else if (self.extreme - at) * self.way > SWING_BACK {
            if (self.extreme - self.before).abs() > SWING_DEGREES {
                self.turns.push_back((now, force));
            }
            (self.before, self.extreme, self.way) = (self.extreme, at, -self.way);
        }
        while self.turns.front().is_some_and(|t| now.duration_since(t.0) > SWING_WINDOW) {
            self.turns.pop_front();
        }
        let n = self.turns.len();
        n >= SWING_COUNT
            && self.turns.iter().skip(n - SWING_COUNT).zip(self.turns.iter().skip(n - 3)).all(|(a, b)| a.1 * b.1 < 0.0)
    }
}

#[derive(Default)]
pub struct Engine {
    pub tune: Tune,
    pub limits: Limits,
    /// The stop key, or an error, of this run.
    pub held: Option<Cause>,
    pub paused: bool,
    pub unfocused: bool,
    frame: Option<Frame>,
    first: Option<f32>,
    armed: bool,
    since: Option<Instant>,
    out: f32,
    ticked: Option<Instant>,
    swing: Swing,
    /// A swing halved the force: until the game is left.
    pub halved: bool,
    pulse: Option<(Instant, f32)>,
    /// A steady push: when the screen last asked for it, and how much.
    pub hold: Option<(Instant, f32)>,
    holding: Option<Instant>,
    /// Inputs that were not numbers, for the log.
    pub bad: u32,
}

impl Engine {
    #[cfg(test)]
    pub fn new(tune: Tune) -> Engine {
        Engine { tune, ..Engine::default() }
    }

    /// The wheel was taken from us: arm and fade in again, and no test push
    /// goes on.
    pub fn disarm(&mut self) {
        (self.first, self.armed) = (None, false);
        (self.pulse, self.hold, self.holding) = (None, None, None);
        self.restart();
    }

    /// The wheel has been turned far enough for a game's force.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// A game frame ran (a frame clears the pause).
    pub fn frame(&mut self, f: Frame) {
        if let Some(at) = f.wheel.filter(|w| w.is_finite()) {
            let first = *self.first.get_or_insert(at);
            self.armed |= (at - first).abs() >= ARM_DEGREES;
        }
        self.frame = Some(f);
        self.paused = false;
    }

    /// The game jumped (a state loaded, a reset) or the output stalled: ramp
    /// in again.
    pub fn restart(&mut self) {
        (self.since, self.out) = (None, 0.0);
    }

    /// The push test's pulse: `push` signed, of full. It plays while the game
    /// is paused, not past the stop key or a lost focus.
    pub fn pulse(&mut self, push: f32, now: Instant) {
        let push = if push.is_finite() { push.clamp(-PULSE_MAX, PULSE_MAX) } else { 0.0 };
        self.pulse = Some((now, push));
        self.out = 0.0;
    }

    pub fn tick(&mut self, now: Instant) -> Command {
        let dt = match self.ticked.replace(now) {
            Some(t) => {
                let gap = now.saturating_duration_since(t);
                if gap > SILENCE {
                    self.restart();
                }
                gap.min(SLEW_STEP)
            }
            None => SLEW_STEP,
        };
        let stop = self.held.or(self.unfocused.then_some(Cause::Focus));
        if let Some(c) = stop {
            (self.pulse, self.hold, self.holding) = (None, None, None);
            return self.stop(State::Stopped(c));
        }
        // (A screen that hangs or is gone stops asking: the push ends.)
        let live = |h: &(Instant, f32)| now.saturating_duration_since(h.0) <= HOLD_LEASE && h.1.is_finite();
        if let Some((_, push)) = self.hold.filter(live) {
            // (An earlier pulse must not come back once it ends.)
            self.pulse = None;
            let since = *self.holding.get_or_insert(now);
            let up = (now.saturating_duration_since(since).as_secs_f32() / PULSE_RAMP.as_secs_f32()).min(1.0);
            self.out = self.slew(push.clamp(-PULSE_MAX, PULSE_MAX) * up, dt);
            return Command { state: State::On, on: true, push: self.out, centring: 0.0 };
        }
        if self.holding.take().is_some() {
            return self.stop(State::Off);
        }
        if let Some((at, push)) = self.pulse {
            let t = now.saturating_duration_since(at);
            if t < PULSE_RAMP * 2 + PULSE_HOLD {
                let up = t.as_secs_f32() / PULSE_RAMP.as_secs_f32();
                let down = (PULSE_RAMP * 2 + PULSE_HOLD - t).as_secs_f32() / PULSE_RAMP.as_secs_f32();
                self.out = self.slew(push * up.min(down).min(1.0), dt);
                return Command { state: State::On, on: true, push: self.out, centring: 0.0 };
            }
            self.pulse = None;
            return self.stop(State::Off);
        }
        if self.paused {
            return self.stop(State::Stopped(Cause::Paused));
        }
        let Some(f) = self.frame else { return self.stop(State::Waiting) };
        if now.saturating_duration_since(f.at) > SILENCE {
            return self.stop(State::Stopped(Cause::Silence));
        }
        if !f.driven || !self.armed {
            return self.stop(State::Waiting);
        }
        let since = *self.since.get_or_insert(now);
        let ramp = (now.saturating_duration_since(since).as_secs_f32() / RAMP_IN.as_secs_f32()).min(1.0);

        let swinging = f.swing.filter(|w| w.is_finite()).is_some_and(|w| {
            // (The push as the wheel turns under it, not as it is written.)
            let force = if self.out != 0.0 {
                self.out.signum() * if self.tune.invert { -1.0 } else { 1.0 }
            } else if f.centring > 0.0 {
                -w.signum()
            } else {
                0.0
            };
            self.swing.swinging(w, force, now)
        });
        if swinging {
            self.halved = true;
            let since = *self.swing.since.get_or_insert(now);
            if now.duration_since(since) >= SWING_GRACE {
                self.held = Some(Cause::Swing);
                return self.stop(State::Stopped(Cause::Swing));
            }
        } else if self.swing.turns.len() < SWING_COUNT {
            self.swing.since = None;
        }

        let strength = f32::from(self.tune.strength.min(self.limits.strength)) / 100.0;
        let min = f32::from(self.tune.min.min(MIN_MAX)) / 100.0;
        let mut push = floored(self.number(f.push).clamp(-1.0, 1.0), min.min(strength), strength);
        push *= ramp * if self.halved { 0.5 } else { 1.0 };
        // (The cap, after every sum and curve.)
        let push = push.clamp(-strength, strength);
        // (Reversed before the rise limit: turned over under force, it drops
        // to nothing and rises again.)
        self.out = self.slew(if self.tune.invert { -push } else { push }, dt);
        let mut centring = self.number(f.centring).clamp(0.0, 1.0) * CENTRING_MAX;
        centring *= f32::from(self.tune.centring.min(100)) / 100.0 * ramp * if self.halved { 0.5 } else { 1.0 };
        if strength == 0.0 {
            centring = 0.0;
        }
        let centring = centring.clamp(0.0, CENTRING_MAX).min((self.limits.total - self.out.abs()).max(0.0));
        let state = if ramp < 1.0 { State::Ramping } else { State::On };
        Command { state, on: true, push: self.out, centring }
    }

    fn number(&mut self, v: f32) -> f32 {
        if v.is_finite() {
            v
        } else {
            self.bad += 1;
            0.0
        }
    }

    /// Down at once, up no faster than [`SLEW`]; a change of side drops to
    /// nothing first.
    fn slew(&self, to: f32, dt: Duration) -> f32 {
        let from = if self.out * to < 0.0 { 0.0 } else { self.out.abs() };
        let v = to.abs().min(from + SLEW * dt.as_secs_f32());
        if v == 0.0 {
            0.0
        } else {
            v.copysign(to)
        }
    }

    fn stop(&mut self, state: State) -> Command {
        self.restart();
        Command { state, ..Command::default() }
    }
}
