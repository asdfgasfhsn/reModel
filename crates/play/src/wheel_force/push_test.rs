//! The push test: a small push each way, to learn whether the wheel turns the
//! way it is told. No force from a game until it has passed.

use super::engine::{PULSE_FIRST, PULSE_MAX};

/// A step is taken when the last moved nothing the player or the axis saw.
const LEVELS: [f32; 3] = [PULSE_FIRST, 0.25, PULSE_MAX];
/// How the test fails when nothing was felt or seen at any strength.
pub const NOT_MOVED: &str = "the wheel did not move";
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
}

impl Default for PushTest {
    fn default() -> Self {
        PushTest { step: Step::Pulse { side: Side::Left, level: LEVELS[0] }, level: 0, unfelt: 0, first: None }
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

    /// After a pulse: how far the axis moved (degrees, right positive) and
    /// what the player saw (None: nothing).
    pub fn answer(&mut self, moved: f32, saw: Option<Side>) {
        let Step::Pulse { side, .. } = self.step else { return };
        let axis = (moved.abs() > MOVED_DEGREES).then_some(if moved > 0.0 { Side::Right } else { Side::Left });
        if axis.zip(saw).is_some_and(|(a, b)| a != b) {
            self.step = Step::Failed("the wheel's axis and your answer disagree");
            return;
        }
        // (The axis alone never passes: push again.)
        if axis.is_some() && saw.is_none() {
            self.unfelt += 1;
            if self.unfelt > 2 {
                self.step = Step::Failed("the wheel's axis moved and you felt nothing");
            }
            return;
        }
        let Some(went) = axis.or(saw) else {
            self.level += 1;
            self.step = match LEVELS.get(self.level) {
                Some(&level) => Step::Pulse { side, level },
                None => Step::Failed(NOT_MOVED),
            };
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
