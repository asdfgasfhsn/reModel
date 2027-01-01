//! The push test: a small push each way, to learn whether the wheel turns the
//! way it is told. No force from a game until it has passed.

use super::engine::{MIN_MAX, PULSE_FIRST, PULSE_MAX};

/// A step is taken when the last moved nothing the player or the axis saw.
const LEVELS: [f32; 3] = [PULSE_FIRST, 0.25, PULSE_MAX];
/// How the test fails when nothing was felt or seen at any strength.
pub const NOT_MOVED: &str = "the wheel did not move";
/// A push that moved the wheel less than this did not beat the wheel's own
/// friction, or only took up the play in a hand's grip: nobody can be asked
/// which way it went. (A G29 at 15% of full moved 0 to 2.7 degrees; at 25%, 68
/// to 94.)
pub const STEP_DEGREES: f32 = 5.0;
/// The axis itself answers past this.
pub const MOVED_DEGREES: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Push `side` at `level` of full, then [`PushTest::answer`].
    Pulse {
        side: Side,
        level: f32,
    },
    /// Passed: whether forces need reversing on this wheel.
    Passed {
        invert: bool,
    },
    Failed(&'static str),
}

pub struct PushTest {
    step: Step,
    level: usize,
    /// Times this push moved the axis and the player felt nothing.
    unfelt: u8,
    /// Which way the wheel went when pushed left.
    first: Option<Side>,
    /// The strongest level that did not move the wheel, and the weakest that
    /// did.
    quiet: Option<usize>,
    stirred: Option<usize>,
    /// A push moved the axis and the player saw it go the same way.
    agreed: bool,
}

impl Default for PushTest {
    fn default() -> Self {
        PushTest {
            step: Step::Pulse { side: Side::Left, level: LEVELS[0] },
            level: 0,
            unfelt: 0,
            first: None,
            quiet: None,
            stirred: None,
            agreed: false,
        }
    }
}

impl PushTest {
    pub fn step(&self) -> Step {
        self.step
    }

    /// The strength of full the last push had.
    pub fn level(&self) -> f32 {
        LEVELS[self.level.min(LEVELS.len() - 1)]
    }

    /// Which way the first push went, once it was answered.
    pub fn first(&self) -> Option<Side> {
        self.first
    }

    /// The same push, one strength up; false: there is none.
    pub fn stronger(&mut self) -> bool {
        let Step::Pulse { side, .. } = self.step else { return false };
        let Some(&level) = LEVELS.get(self.level + 1) else { return false };
        // (Only a wheel that did not move gets here.)
        self.quiet = self.quiet.max(Some(self.level));
        self.level += 1;
        self.step = Step::Pulse { side, level };
        true
    }

    /// Where a game's weak kicks start on this wheel, percent of full: the
    /// strongest push that left it still, if a stronger one moved it, for
    /// [`Tune::min`](super::engine::Tune). 0 (none) when either is missing
    /// (it moved at the first push, or was never read) or they disagree. Not
    /// higher than what was seen: too high a floor may make a wheel chatter.
    pub fn floor(&self) -> u8 {
        match (self.quiet, self.stirred) {
            (Some(q), Some(s)) if q < s => ((LEVELS[q] * 100.0).round() as u8).min(MIN_MAX),
            _ => 0,
        }
    }

    /// The axis itself showed which way this wheel's forces go, and the player
    /// saw the same: for [`Tune::known`](super::engine::Tune).
    pub fn known(&self) -> bool {
        self.agreed
    }

    /// After a pulse: how far the axis moved (degrees, right positive) and
    /// what the player saw (None: nothing).
    pub fn answer(&mut self, moved: f32, saw: Option<Side>) {
        let Step::Pulse { .. } = self.step else { return };
        if moved.abs() >= STEP_DEGREES {
            self.stirred = Some(self.stirred.map_or(self.level, |s| s.min(self.level)));
        }
        let axis = (moved.abs() > MOVED_DEGREES).then_some(if moved > 0.0 { Side::Right } else { Side::Left });
        if axis.zip(saw).is_some_and(|(a, b)| a != b) {
            self.step = Step::Failed("the wheel's axis and your answer disagree");
            return;
        }
        self.agreed |= saw.is_some() && moved.abs() >= STEP_DEGREES;
        // (The axis alone never passes: push again.)
        if saw.is_none() && moved.abs() >= STEP_DEGREES {
            self.unfelt += 1;
            if self.unfelt > 2 {
                self.step = Step::Failed("the wheel's axis moved and you felt nothing");
            }
            return;
        }
        let Some(went) = saw else {
            if !self.stronger() {
                self.step = Step::Failed(NOT_MOVED);
            }
            return;
        };
        self.step = match self.first {
            None => {
                self.first = Some(went);
                Step::Pulse { side: Side::Right, level: LEVELS[self.level] }
            }
            Some(first) if first == went => Step::Failed("both pushes went the same way"),
            Some(first) => Step::Passed { invert: first != Side::Left },
        };
    }
}
