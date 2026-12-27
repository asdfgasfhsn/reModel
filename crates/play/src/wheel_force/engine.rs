//! The limits, and what may be sent at a moment: arming, ramp-in, slew, the
//! silence watchdog and the stops, with the swing guard ([`super::swing`]) and
//! the runaway stop ([`super::runaway`]). The force itself is
//! [`super::feel`]'s. Pure: time is passed in. Numbers are our own, to be
//! tuned (docs/force-feedback.md, sections 8 and 9).

use super::feel::{floor, slew, Feel, Way, DAMPING};
use super::runaway::{Play, Runaway};
use super::swing::{self, Guard, HALVED};
use model2::wheel_board::Commands;
use std::time::{Duration, Instant};

/// How much may be sent, by system (the same on both at present).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Every force together at most, of full.
    pub total: f32,
    /// The strength setting, percent of the wheel's full force: the most and
    /// the default.
    pub strength: u8,
    pub default: u8,
}

/// The one place the cap is set, for every system.
const HERE: Limits = Limits { total: 0.60, strength: 60, default: 50 };

impl Default for Limits {
    fn default() -> Self {
        HERE
    }
}

pub const STRENGTH_DEFAULT: u8 = HERE.default;
pub const STRENGTH_MAX: u8 = HERE.strength;

/// The "smallest force" setting at most, percent: where the push test can put
/// a wheel's friction ([`super::push_test::PushTest::floor`]).
pub const MIN_MAX: u8 = 15;
/// How fast a force may rise, in full forces a second.
pub const SLEW: f32 = 8.0;
/// The longest one tick counts for.
const TICK_MOST: Duration = Duration::from_millis(10);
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

/// The player's settings of one wheel, as the engine uses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    pub strength: u8,
    pub min: u8,
    pub invert: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Tune { strength: STRENGTH_DEFAULT, min: 0, invert: false }
    }
}

/// What the game asks for after one of its frames.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: Instant,
    /// What the game has told its steering board.
    pub board: Commands,
    /// The wheel from its centre, degrees, right positive; None: not read yet.
    pub wheel: Option<f32>,
    /// The game's steps from the centre to the axis' end.
    pub steps: f32,
    pub driven: bool,
    /// Someone is at the pedals or buttons ([`super::Presence`]).
    pub present: bool,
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
    /// Nobody at the pedals or buttons for a minute: until someone is.
    Away,
    /// The centring drove the wheel to its end: held until the push test has
    /// been passed again.
    Runaway,
}

impl Cause {
    pub fn text(self) -> &'static str {
        match self {
            Cause::Paused => "paused",
            Cause::Focus => "window not focused",
            Cause::Silence => "no game frames",
            Cause::Key => "stop key",
            Cause::Error => "the wheel refused a command",
            Cause::Away => "nobody is driving",
            Cause::Runaway => "the centring drove the wheel to one side",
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
    /// How far the force has faded as nobody is there, 0 to 1.
    away: f32,
    feel: Feel,
    /// Less than [`DAMPING`], to make a wheel swing.
    #[cfg(test)]
    pub damping: Option<f32>,
    pub guard: Guard,
    pub runaway: Runaway,
    pulse: Option<(Instant, f32)>,
    /// A steady push: when the screen last asked for it, and how much.
    pub hold: Option<(Instant, f32)>,
    holding: Option<Instant>,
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
    /// in again, the board's movement from its start.
    pub fn restart(&mut self) {
        (self.since, self.out) = (None, 0.0);
        self.feel = Feel::default();
        self.guard.forget();
        self.runaway.forget();
    }

    /// The push test's pulse: `push` signed, of full. It plays while the game
    /// is paused, not past the stop key or a lost focus.
    pub fn pulse(&mut self, push: f32, now: Instant) {
        let push = if push.is_finite() { push.clamp(-PULSE_MAX, PULSE_MAX) } else { 0.0 };
        self.pulse = Some((now, push));
        self.out = 0.0;
    }

    /// `rim`: where the wheel is now, -1 to 1 of its turn.
    pub fn tick(&mut self, now: Instant, rim: Option<f32>) -> Command {
        let dt = match self.ticked.replace(now) {
            Some(t) => {
                let gap = now.saturating_duration_since(t);
                if gap > SILENCE {
                    self.restart();
                }
                gap.min(TICK_MOST)
            }
            None => TICK_MOST,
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
            self.out = slew(self.out, push.clamp(-PULSE_MAX, PULSE_MAX) * up, SLEW * dt.as_secs_f32());
            return Command { state: State::On, on: true, push: self.out };
        }
        if self.holding.take().is_some() {
            return self.stop(State::Off);
        }
        if let Some((at, push)) = self.pulse {
            let t = now.saturating_duration_since(at);
            if t < PULSE_RAMP * 2 + PULSE_HOLD {
                let up = t.as_secs_f32() / PULSE_RAMP.as_secs_f32();
                let down = (PULSE_RAMP * 2 + PULSE_HOLD - t).as_secs_f32() / PULSE_RAMP.as_secs_f32();
                self.out = slew(self.out, push * up.min(down).min(1.0), SLEW * dt.as_secs_f32());
                return Command { state: State::On, on: true, push: self.out };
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
        // (Out over as long as it comes in. All the way out it comes back as
        // after any stop.)
        let faded = dt.as_secs_f32() / RAMP_IN.as_secs_f32();
        if !f.present {
            self.away = (self.away + faded).min(1.0);
            if self.away == 1.0 {
                return self.stop(State::Stopped(Cause::Away));
            }
        } else {
            self.away = if self.away == 1.0 { 0.0 } else { (self.away - faded).max(0.0) };
        }
        let since = *self.since.get_or_insert(now);
        let ramp =
            (now.saturating_duration_since(since).as_secs_f32() / RAMP_IN.as_secs_f32()).min(1.0) * (1.0 - self.away);

        // (A force that follows the rim needs to know where it is.)
        let Some(at) = rim.map(|r| r * f.steps).filter(|at| at.is_finite()) else { return self.stop(State::Waiting) };
        let dt = dt.as_secs_f32();
        self.feel.follow(at, dt);
        let speed = self.feel.speed();
        let strength = f32::from(self.tune.strength.min(self.limits.strength)) / 100.0;
        // (Only the centring can swing the wheel or run away with it: what
        // else these games play does not follow the rim.)
        let centres = f.board.only_centres() && strength > 0.0;
        // (As the wheel turns under it, not as it is written.)
        let sent = if self.tune.invert { -self.out } else { self.out };
        let play = if centres {
            self.runaway.step(dt, at, speed, sent, f.steps, ramp == 1.0)
        } else if self.runaway.rests() {
            Play::Nothing
        } else {
            self.runaway.forget();
            Play::Centring
        };
        match play {
            Play::Stop => {
                self.held = Some(Cause::Runaway);
                return self.stop(State::Stopped(Cause::Runaway));
            }
            Play::Again => return self.stop(State::Waiting),
            _ => {}
        }
        let guarded = centres && ramp == 1.0 && play == Play::Centring;
        if guarded {
            self.guard.step(dt, at, speed, sent);
        } else {
            self.guard.forget();
        }
        let acts = self.guard.state() == swing::State::Acting;
        let measured = f32::from(self.tune.min.min(MIN_MAX)) / 100.0;
        let damping = DAMPING;
        #[cfg(test)]
        let damping = self.damping.unwrap_or(damping);
        let way = Way {
            strength,
            floor: if self.guard.swings() { 0.0 } else { floor(measured, strength) },
            damping,
            share: match play {
                Play::Ask => -1.0,
                _ if acts => HALVED,
                _ => 1.0,
            },
        };
        let mut push = self.feel.force(&f.board, dt, way);
        if guarded {
            // (Near the middle the board's spring gains so much each step.)
            let slope = f.board.slope() * strength * way.share.abs();
            push += self.guard.brake(speed, strength, slope);
        }
        if play == Play::Nothing {
            push = 0.0;
        }
        // (The cap, after every sum and curve.)
        let most = strength.min(self.limits.total);
        let push = push.clamp(-most, most) * ramp;
        // (Reversed before the rise limit: turned over under force, it drops
        // to nothing and rises again.)
        self.out = slew(self.out, if self.tune.invert { -push } else { push }, SLEW * dt);
        let state = if ramp < 1.0 { State::Ramping } else { State::On };
        Command { state, on: true, push: self.out }
    }

    fn stop(&mut self, state: State) -> Command {
        self.restart();
        Command { state, ..Command::default() }
    }
}
