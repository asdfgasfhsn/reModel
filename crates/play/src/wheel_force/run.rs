//! The first run from the screens: the push test, the stop input and the
//! strength, as a state machine polled once a frame. The pages only show it
//! and pass on what the player does. The only forces are its own pushes, each
//! announced [`WARNING`] ahead.

use super::engine::{HOLD_MAX, PULSE_MAX};
use super::output::{Failed, Output};
use super::push_test::{PushTest, Side, Step, MOVED_DEGREES};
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
/// A turn that answers is also this far out on its side of the centre, and has
/// travelled this far since the question: a wheel left where an earlier turn
/// or a push put it, or only brought back, answers nothing.
const TURN_SIDE_DEGREES: f32 = 20.0;
const TURN_TRAVEL_DEGREES: f32 = 20.0;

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
        /// A turn being held.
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
    /// Turning the wheel answers the direction question (not on Windows:
    /// there only the keys and buttons do).
    pub turns: bool,
    /// A turn did not count, and no answer has come since: the player is told how.
    pub uncounted: bool,
    /// Where the wheel was before the push now playing or asked about.
    before: Option<f32>,
    /// The furthest left and right it has been since the question.
    since_asked: Option<(f32, f32)>,
    /// Since when the wheel has been turned without having been turned there
    /// since the question.
    held_over: Option<Instant>,
}

/// Whether the wheel at `at` is far enough `way` (1 right, -1 left) from
/// `before` the push, and of the centre, to be a turn that way.
fn turned_far(at: f32, before: f32, way: f32) -> bool {
    (at - before) * way >= TURN_DEGREES && at * way >= TURN_SIDE_DEGREES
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
            turns: true,
            uncounted: false,
            before: None,
            since_asked: None,
            held_over: None,
        }
    }

    /// What the wheel offers, once open.
    pub fn caps(&self) -> Option<Caps> {
        self.out.report().caps
    }

    /// The side a turn of the wheel, now at `at`, answers: far enough from
    /// where it was before the push, on that side of the centre, and turned
    /// that way since the question.
    fn turned_to(&mut self, at: Option<f32>) -> Option<Side> {
        let at = at?;
        let before = *self.before.get_or_insert(at);
        let (left, right) = self.since_asked.get_or_insert((at, at));
        (*left, *right) = (left.min(at), right.max(at));
        let (travelled_right, travelled_left) = (at - *left, *right - at);
        [(Side::Right, 1.0, travelled_right), (Side::Left, -1.0, travelled_left)].into_iter().find_map(
            |(side, way, travelled)| (turned_far(at, before, way) && travelled >= TURN_TRAVEL_DEGREES).then_some(side),
        )
    }

    /// Say why once the wheel has been held turned, as for an answer, without
    /// having gone there since the question.
    fn note_held_over(&mut self, at: Option<f32>, now: Instant) {
        let held =
            at.zip(self.before).is_some_and(|(at, before)| [1.0, -1.0].iter().any(|&w| turned_far(at, before, w)));
        if !held {
            self.held_over = None;
        } else if now.duration_since(*self.held_over.get_or_insert(now)) >= TURN_HELD {
            self.uncounted = true;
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
        self.uncounted = false;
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
                    self.before = at.wide;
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
                    (self.since_asked, self.held_over) = (None, None);
                    self.push = Push::Asking { moved, turned: None };
                } else if std::mem::replace(&mut self.second, true) {
                    (self.push, self.second) = (Push::None, false);
                } else {
                    self.warn(now);
                }
            }
            Push::Asking { moved, turned } if self.turns => {
                let turned = self.turned_to(at.wide).map(|s| match turned {
                    Some((was, since)) if was == s => (s, since),
                    _ => (s, now),
                });
                self.push = Push::Asking { moved, turned };
                if turned.is_none() {
                    self.note_held_over(at.wide, now);
                }
                if let Some((side, since)) = turned {
                    if now.duration_since(since) >= TURN_HELD {
                        // (Against what the axis saw during the push: the same
                        // push again, rather than an answer either way.)
                        let saw = (moved.abs() > MOVED_DEGREES).then_some(moved > 0.0);
                        if saw.is_some_and(|right| right != (side == Side::Right)) {
                            self.uncounted = true;
                            self.warn(now);
                        } else {
                            self.answer(Some(side), now);
                        }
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
