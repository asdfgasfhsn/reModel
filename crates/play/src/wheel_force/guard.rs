//! The guard: when the force is cut, for a wheel that takes left for right.
//! It goes by the rim's movement and the force, with no guess at who holds the
//! wheel: **a wheel that runs away outwards against the pull, or lies still far
//! out where a push may be holding it, loses its force.** It is faded out,
//! never turned round, and nothing is tried out. It comes back by itself once
//! the wheel is calm and back from there.
//!
//! A let go wheel that swings has only its damping.
//!
//! Pure: it is stepped once a tick, and time is passed in. The rim is in the
//! game's steps, forces in parts of the wheel's full force, right positive.
//! Numbers are our own (docs/force-feedback.md, section 9.3).

use super::feel::LOCK_STEPS;

/// It runs away: outwards against the pull over so many stretches of so many
/// steps, each so many times quicker than the one before. (A force does that;
/// a turn of the hands to the game's lock is at its fastest half way.)
const STRETCH: f32 = 17.0;
const STRETCHES: u32 = 4;
const FASTER: f32 = 1.12;
/// It lies still, within so many steps and for so long, under so much force:
/// further out than any steering needs, and near the end of the axis.
const BEYOND: (f32, f32) = (2.0, 1.0);
const NEAR_END: (f32, f32) = (2.0, 6.0);
const UNDER: f32 = 0.05;
/// Beyond the game's lock by so much; this part of the axis.
const SPARE: f32 = 8.0;
const END: f32 = 0.9;
/// The force fades out over so long, and back in over so long once the rim has
/// been slower than this, steps a second, for so long.
const OUT_IN: f32 = 0.03;
const IN_IN: f32 = 1.0;
const CALM: f32 = 40.0;
const CALM_FOR: f32 = 1.0;
/// So many runs: no force until it is turned on again.
const RUNS_MOST: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Runs,
    Still,
}

impl Cut {
    pub fn text(self) -> &'static str {
        match self {
            Cut::Runs => "the wheel ran out to one side",
            Cut::Still => "the wheel did not move",
        }
    }
}

/// One tick, as the guard sees it.
#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub dt: f32,
    /// The rim, from the middle the board pulls to; its speed.
    pub at: f32,
    pub middle: f32,
    pub speed: f32,
    /// The axis ends so far out.
    pub end: f32,
    /// The force sent since the last tick, as the wheel turns under it.
    pub sent: f32,
    /// The board does nothing but pull to its middle.
    pub centres: bool,
}

#[derive(Default)]
pub struct Guard {
    pub cut: Option<Cut>,
    /// How often it cut for each, for the log.
    pub cuts: [u32; 2],
    /// The part of the force that is out, and how long the rim has been calm.
    out: f32,
    calm: f32,
    /// Outwards: where this stretch began, its time and the last one's, and how
    /// many there were, each quicker.
    began: f32,
    took: f32,
    last_took: f32,
    stretches: u32,
    lies_at: f32,
    lies: f32,
    middle: f32,
}

impl Guard {
    /// The rim was not followed, or nothing played: what it did is old.
    pub fn forget(&mut self) {
        *self = Guard {
            cut: self.cut,
            cuts: self.cuts,
            out: if self.cut.is_some() { 1.0 } else { 0.0 },
            ..Guard::default()
        };
    }

    /// The part of the force to play; an error: none any more.
    pub fn step(&mut self, t: Tick) -> Result<f32, Cut> {
        // (The middle moved, not the rim.)
        if std::mem::replace(&mut self.middle, t.middle) != t.middle {
            (self.began, self.took, self.stretches) = (t.at, 0.0, 0);
        }
        let far = t.at.abs() > LOCK_STEPS + SPARE || t.at.abs() >= t.end * END;
        let found = if self.runs(&t) { Some(Cut::Runs) } else { self.lies(&t).then_some(Cut::Still) };
        if let Some(why) = found.filter(|_| self.cut.is_none()) {
            (self.cut, self.calm) = (Some(why), 0.0);
            self.cuts[why as usize] += 1;
            if self.cuts[Cut::Runs as usize] >= RUNS_MOST {
                return Err(why);
            }
        }
        if self.cut.is_some() {
            self.calm = if t.speed.abs() < CALM { self.calm + t.dt } else { 0.0 };
            // (Out there it is as it was.)
            if self.calm >= CALM_FOR && !far {
                self.forget();
                (self.cut, self.out) = (None, 1.0);
            }
        }
        let over = if self.cut.is_some() { t.dt / OUT_IN } else { -t.dt / IN_IN };
        self.out = (self.out + over).clamp(0.0, 1.0);
        Ok(1.0 - self.out)
    }

    /// (Other commands in between do not count, and wipe nothing out.)
    fn runs(&mut self, t: &Tick) -> bool {
        let gone = (t.at - self.began) * self.began.signum();
        if gone < 0.0 || t.at * self.began < 0.0 {
            (self.began, self.took, self.stretches) = (t.at, 0.0, 0);
        } else if t.centres && t.sent * t.at < 0.0 {
            self.took += t.dt;
            if gone >= STRETCH {
                // (It passed there between two ticks.)
                let over = (gone - STRETCH) / t.speed.abs().max(1.0);
                self.took -= over;
                let quicker = self.stretches > 0 && self.last_took >= self.took * FASTER;
                self.stretches = if quicker { self.stretches + 1 } else { 1 };
                self.began += STRETCH * self.began.signum();
                (self.last_took, self.took) = (self.took, over);
            }
        }
        self.stretches >= STRETCHES
    }

    fn lies(&mut self, t: &Tick) -> bool {
        let (within, long) = match t.at.abs() {
            at if at > LOCK_STEPS + SPARE => BEYOND,
            at if at >= t.end * END => NEAR_END,
            // (Elsewhere a hand may hold it as still as this.)
            _ => {
                self.lies = 0.0;
                return false;
            }
        };
        if (t.at - self.lies_at).abs() > within {
            (self.lies_at, self.lies) = (t.at, 0.0);
        } else if t.sent.abs() >= UNDER {
            self.lies += t.dt;
        }
        self.lies >= long
    }
}
