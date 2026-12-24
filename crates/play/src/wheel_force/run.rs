//! The first run from the screens: the push test, the stop input and the
//! strength, as a state machine polled once a frame. The pages only show it
//! and pass on what the player does. The only forces are its own pushes, each
//! announced [`WARNING`] ahead.

use super::engine::{HOLD_MAX, PULSE_MAX};
use super::output::{Failed, Output};
use super::push_test::{PushTest, Side, Step};
use super::Caps;
use super::{Saved, Stop};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The rest between telling the player and a push.
pub const WARNING: Duration = Duration::from_secs(3);
/// The longest a pulse is watched: its ramps and hold, and a little.
pub const WATCH: Duration = Duration::from_millis(1200);
/// The stop step's push ends by itself after this: nobody may be there.
pub const HOLD_LONGEST: Duration = Duration::from_secs(30);
/// An answer by turning the wheel: this far, held this long. (Degrees as the
/// swing detector counts them: an unset rotation counts wide.)
pub const TURN_DEGREES: f32 = 45.0;
pub const TURN_HELD: Duration = Duration::from_millis(700);
/// Where the wheel is taken to have settled after a push: still within this
/// for this long. A turn is measured from there.
const SETTLED_DEGREES: f32 = 2.0;
const SETTLED_FOR: Duration = Duration::from_millis(400);

/// The step, as the header names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Before,
    Direction,
    StopKey,
    Strength,
    /// The test failed, or the wheel would not take a command.
    Failed(String),
}

/// Where the current push is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Push {
    None,
    /// "Hands back on the wheel": it comes at this time.
    Warning(Instant),
    Pushing {
        until: Instant,
        from: Option<f32>,
        moved: f32,
    },
    /// Direction: waiting to be told which way it went.
    Asking {
        moved: f32,
        /// Where the wheel was, and a turn away from it being held.
        from: Option<f32>,
        turned: Option<(Side, Instant)>,
    },
    /// Stop step: the steady push, since then.
    Holding(Instant),
    /// Stop step: it went on too long and was ended.
    Rested,
}

pub struct FirstRun {
    pub usb: (u16, u16),
    pub path: PathBuf,
    pub name: String,
    /// The wheel's settings as the run leaves them.
    pub saved: Saved,
    out: Output,
    pub stage: Stage,
    pub push: Push,
    test: PushTest,
    pulses: u32,
    /// Strength's try: its second push.
    pub second: bool,
    /// An answer by turning counts only once the wheel is still (Windows).
    pub settle: bool,
    /// Where it has been still, and since when.
    resting: Option<(f32, Instant)>,
}

/// Where the wheel is, degrees: for the axis' answer and for the player's.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    pub degrees: Option<f32>,
    pub wide: Option<f32>,
    /// -1 to 1 of its whole turn.
    pub position: Option<f32>,
}

impl FirstRun {
    pub fn new(out: Output, usb: (u16, u16), path: PathBuf, name: String, saved: Saved) -> FirstRun {
        out.tell(|i| i.keep = true);
        FirstRun {
            usb,
            path,
            name,
            saved,
            out,
            stage: Stage::Before,
            push: Push::None,
            test: PushTest::default(),
            pulses: 0,
            second: false,
            settle: false,
            resting: None,
        }
    }

    /// What the wheel offers, once open.
    pub fn caps(&self) -> Option<Caps> {
        self.out.report().caps
    }

    /// Where the wheel came to rest, once it has.
    fn rested(&mut self, at: Option<f32>, now: Instant) -> Option<f32> {
        let at = at?;
        match self.resting {
            Some((was, since)) if (at - was).abs() <= SETTLED_DEGREES => {
                (now.duration_since(since) >= SETTLED_FOR).then_some(at)
            }
            _ => {
                self.resting = Some((at, now));
                None
            }
        }
    }

    pub fn test(&self) -> &PushTest {
        &self.test
    }

    /// The step's number, from 0.
    pub fn at(&self) -> usize {
        match self.stage {
            Stage::Before => 0,
            Stage::Direction | Stage::Failed(_) => 1,
            Stage::StopKey => 2,
            Stage::Strength => 3,
        }
    }

    /// The side and strength (of full) of the push now warned of or playing.
    pub fn pushing(&self) -> Option<(Side, f32)> {
        match (&self.stage, self.push) {
            (_, Push::None | Push::Rested) => None,
            (Stage::Direction, _) => match self.test.step() {
                Step::Pulse { side, level } => Some((side, level)),
                _ => None,
            },
            (Stage::StopKey, _) => Some((Side::Left, self.hold_level())),
            (Stage::Strength, _) => Some((if self.second { Side::Right } else { Side::Left }, self.try_level())),
            _ => None,
        }
    }

    fn hold_level(&self) -> f32 {
        match self.test.step() {
            Step::Passed { .. } => self.test.level().min(HOLD_MAX),
            _ => 0.0,
        }
    }

    /// Strength's try: the chosen strength, but no harder than a test push.
    pub fn try_level(&self) -> f32 {
        (f32::from(self.saved.tune().strength) / 100.0).min(PULSE_MAX)
    }

    /// `side` as a game's force would go to this wheel.
    fn corrected(&self, side: Side, level: f32) -> f32 {
        let push = if side == Side::Left { -level } else { level };
        if self.saved.invert {
            -push
        } else {
            push
        }
    }

    fn pulse(&mut self, push: f32) {
        self.pulses += 1;
        let number = self.pulses;
        self.out.tell(|i| i.pulse = (number, push));
    }

    /// Every push of ours ends now.
    pub fn hush(&mut self) {
        self.out.tell(|i| i.hold = None);
        self.pulse(0.0);
        self.push = Push::None;
    }

    fn warn(&mut self, now: Instant) {
        self.push = Push::Warning(now + WARNING);
    }

    /// "Go on".
    pub fn go_on(&mut self, now: Instant) {
        if self.stage == Stage::Before {
            self.stage = Stage::Direction;
            self.warn(now);
        }
    }

    /// The player saw the wheel go there; None: felt nothing.
    pub fn answer(&mut self, saw: Option<Side>, now: Instant) {
        let Push::Asking { moved, .. } = self.push else { return };
        self.test.answer(moved, saw);
        match self.test.step() {
            Step::Pulse { .. } => self.warn(now),
            Step::Passed { invert } => {
                self.saved.invert = invert;
                self.stage = Stage::StopKey;
                self.warn(now);
            }
            Step::Failed(why) => {
                self.stage = Stage::Failed(format!("The test failed: {why}."));
                self.hush();
            }
        }
    }

    /// The steady push ends while the player is asked something.
    pub fn rest(&mut self) {
        if self.stage == Stage::StopKey {
            self.hush();
            self.push = Push::Rested;
        }
    }

    /// The same push once more.
    pub fn again(&mut self, now: Instant) {
        let asked = matches!(self.push, Push::Asking { .. } | Push::Rested);
        if asked && matches!(self.stage, Stage::Direction | Stage::StopKey) {
            self.warn(now);
        }
    }

    /// The stop input was chosen.
    pub fn chose(&mut self, stop: Stop) {
        if self.stage == Stage::StopKey {
            self.saved.stop = stop;
            self.hush();
            self.stage = Stage::Strength;
        }
    }

    /// Strength's "Try it": a push left, then one right.
    pub fn try_it(&mut self, now: Instant) {
        if self.stage == Stage::Strength && self.push == Push::None {
            self.second = false;
            self.warn(now);
        }
    }

    pub fn set_strength(&mut self, percent: u8) {
        if self.stage == Stage::Strength {
            self.saved.strength = Some(percent.min(super::engine::STRENGTH_MAX));
        }
    }

    /// "Turn wheel force on": what to keep.
    pub fn finish(mut self) -> Option<Saved> {
        (self.stage == Stage::Strength).then(|| {
            self.hush();
            (self.saved.on, self.saved.tested) = (true, true);
            self.saved
        })
    }

    /// Time passing. `Err`: the run is over, and why.
    pub fn poll(&mut self, now: Instant, at: At, focused: bool) -> Result<(), Failed> {
        self.out.tell(|i| (i.unfocused, i.steer) = (!focused, at.position));
        if let Some(failed) = self.out.report().failed {
            self.hush();
            return Err(failed);
        }
        // (Out of focus nothing plays: the wait starts again once back.)
        if !focused {
            if matches!(self.push, Push::Warning(_) | Push::Pushing { .. } | Push::Holding(_)) {
                self.out.tell(|i| i.hold = None);
                self.warn(now);
            }
            return Ok(());
        }
        match self.push {
            Push::Warning(when) if now >= when => {
                if self.stage == Stage::StopKey {
                    self.push = Push::Holding(now);
                    self.hold();
                } else if let Some((side, level)) = self.pushing() {
                    let push = match self.stage {
                        Stage::Direction if side == Side::Left => -level,
                        Stage::Direction => level,
                        _ => self.corrected(side, level),
                    };
                    self.pulse(push);
                    self.push = Push::Pushing { until: now + WATCH, from: at.degrees, moved: 0.0 };
                }
            }
            Push::Pushing { until, from, moved } => {
                // (An axis not yet heard from starts where it is first heard.)
                let from = from.or(at.degrees);
                let here = at.degrees.zip(from).map_or(0.0, |(a, b)| a - b);
                let moved = if here.abs() > moved.abs() { here } else { moved };
                if now < until {
                    self.push = Push::Pushing { until, from, moved };
                } else if self.stage == Stage::Direction {
                    self.resting = None;
                    let from = at.wide.filter(|_| !self.settle);
                    self.push = Push::Asking { moved, from, turned: None };
                } else if std::mem::replace(&mut self.second, true) {
                    (self.push, self.second) = (Push::None, false);
                } else {
                    self.warn(now);
                }
            }
            Push::Asking { moved, from, turned } => {
                let from = match from {
                    None if self.settle => self.rested(at.wide, now),
                    from => from.or(at.wide),
                };
                let turn = at.wide.zip(from).map_or(0.0, |(a, b)| a - b);
                let side = (turn.abs() >= TURN_DEGREES).then_some(if turn > 0.0 { Side::Right } else { Side::Left });
                let turned = side.map(|s| match turned {
                    Some((was, since)) if was == s => (s, since),
                    _ => (s, now),
                });
                self.push = Push::Asking { moved, from, turned };
                if let Some((side, since)) = turned {
                    if now.duration_since(since) >= TURN_HELD {
                        self.answer(Some(side), now);
                    }
                }
            }
            Push::Holding(since) if now.duration_since(since) >= HOLD_LONGEST => {
                self.hush();
                self.push = Push::Rested;
            }
            Push::Holding(_) => self.hold(),
            _ => {}
        }
        Ok(())
    }

    /// Ask for the steady push once more (it ends if we stop asking).
    fn hold(&mut self) {
        let push = self.corrected(Side::Left, self.hold_level());
        self.out.tell(|i| i.hold = Some((Instant::now(), push)));
    }
}
