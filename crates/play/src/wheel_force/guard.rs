//! The guard: when the force is cut. One rule, judged from the rim's movement
//! and the force alone, with no guess at who holds the wheel: **a wheel that
//! keeps swinging from side to side, runs away outwards against the pull, or
//! lies still where a push may be holding it out, loses its force.** It is
//! faded out, never turned round, and nothing is tried out. It comes back by
//! itself once the wheel is calm; after repeated cuts it does not.
//!
//! Hard weaving looks the same as a wheel that swings, and is cut too.
//!
//! Pure: it is stepped once a tick, and time is passed in. The rim is in the
//! game's steps, forces in parts of the wheel's full force, right positive.
//! Numbers are our own (docs/force-feedback.md, section 9.3).

use super::feel::LOCK_STEPS;

/// It swings: it turned back on one side of the middle and then the other,
/// this far out, no more than so long apart; so often, for so long.
const SIDE: f32 = 4.0;
const APART: f32 = 3.0;
const TURNS: u32 = 3;
const SWINGS: f32 = 2.5;
/// A swing of which a turn was no further out than this needs so long: small
/// corrections look like it.
const SMALL: f32 = 7.0;
const SMALL_FOR: f32 = 5.0;
/// A turn is seen once the rim has come back by so much.
const BACK: f32 = 1.0;
/// It runs away: outwards against the pull over so many stretches of so many
/// steps, each so many times quicker than the one before. (A force does that;
/// a turn of the hands to the game's lock is at its fastest half way.)
const STRETCH: f32 = 17.0;
const STRETCHES: u32 = 4;
const FASTER: f32 = 1.12;
/// It lies still, within so many steps and for so long, under so much force:
/// further out than any steering needs, near the end of the axis, and
/// elsewhere (there only a reading that does not change at all).
const BEYOND: (f32, f32) = (2.0, 1.0);
const NEAR_END: (f32, f32) = (2.0, 6.0);
const SAME: (f32, f32) = (0.0, 5.0);
const UNDER: f32 = 0.05;
/// Beyond the game's lock by so much; this part of the axis.
const SPARE: f32 = 8.0;
const END: f32 = 0.9;
/// The force fades out over so long, and back in over so long once the rim has
/// been slower than this, steps a second, for so long.
const OUT_IN: f32 = 0.15;
const OUT_AT_ONCE: f32 = 0.03;
const IN_IN: f32 = 1.0;
const CALM: f32 = 40.0;
const CALM_FOR: f32 = 1.0;
/// So many swings, each within so long of the one before, or so many runs: no
/// force until the player turns it on, or passes the push test, again.
const SWINGS_MOST: u32 = 3;
const SWINGS_WITHIN: f32 = 60.0;
const RUNS_MOST: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Swings,
    Runs,
    Still,
}

impl Cut {
    pub fn text(self) -> &'static str {
        match self {
            Cut::Swings => "the wheel kept swinging",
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
    cut_at: f32,
    /// How often it cut for each, for the log.
    pub cuts: [u32; 3],
    /// The part of the force that is out, and how long the rim has been calm.
    out: f32,
    calm: f32,
    /// Swings close together, and the time since the last.
    swings: u32,
    swing_ago: f32,
    /// The way the rim goes, its furthest that way, the side it last turned
    /// back on, the time since, and how many turns over what time.
    way: f32,
    furthest: f32,
    side: f32,
    turn_ago: f32,
    turns: u32,
    swinging: f32,
    least: f32,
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
            cut_at: self.cut_at,
            cuts: self.cuts,
            out: if self.cut.is_some() { 1.0 } else { 0.0 },
            swings: self.swings,
            swing_ago: self.swing_ago,
            ..Guard::default()
        };
    }

    /// The part of the force to play; an error: none any more.
    pub fn step(&mut self, t: Tick) -> Result<f32, Cut> {
        self.swing_ago += t.dt;
        // (The middle moved, not the rim.)
        if std::mem::replace(&mut self.middle, t.middle) != t.middle {
            (self.turns, self.way, self.furthest) = (0, 0.0, t.at);
            (self.began, self.took, self.stretches) = (t.at, 0.0, 0);
        }
        let far = t.at.abs() > LOCK_STEPS + SPARE || t.at.abs() >= t.end * END;
        let found = if self.swings(&t) {
            Some(Cut::Swings)
        } else if self.runs(&t) {
            Some(Cut::Runs)
        } else {
            self.lies(&t).then_some(Cut::Still)
        };
        if let Some(why) = found.filter(|_| self.cut.is_none()) {
            (self.cut, self.cut_at, self.calm) = (Some(why), t.at, 0.0);
            self.cuts[why as usize] += 1;
            if why == Cut::Swings {
                self.swings = if self.swing_ago > SWINGS_WITHIN { 1 } else { self.swings + 1 };
                self.swing_ago = 0.0;
            }
            if self.swings >= SWINGS_MOST || self.cuts[Cut::Runs as usize] >= RUNS_MOST {
                return Err(why);
            }
        }
        if let Some(why) = self.cut {
            self.calm = if t.speed.abs() < CALM { self.calm + t.dt } else { 0.0 };
            // (Out there or unmoved it is as it was.)
            let same = why != Cut::Swings && (far || t.at == self.cut_at);
            if self.calm >= CALM_FOR && !same {
                self.forget();
                (self.cut, self.out) = (None, 1.0);
            }
        }
        let over = match self.cut {
            Some(Cut::Swings) => t.dt / OUT_IN,
            Some(_) => t.dt / OUT_AT_ONCE,
            None => -t.dt / IN_IN,
        };
        self.out = (self.out + over).clamp(0.0, 1.0);
        Ok(1.0 - self.out)
    }

    fn swings(&mut self, t: &Tick) -> bool {
        self.turn_ago += t.dt;
        self.swinging += t.dt;
        if self.turn_ago > APART {
            self.turns = 0;
        }
        if (t.at - self.furthest) * self.way >= 0.0 {
            self.furthest = t.at;
            self.way = if self.way == 0.0 { 1.0 } else { self.way };
        } else if (t.at - self.furthest).abs() >= BACK {
            let turned = self.furthest;
            (self.furthest, self.way) = (t.at, -self.way);
            if turned * self.way < 0.0 && turned.abs() >= SIDE && (self.turns == 0 || turned * self.side < 0.0) {
                if self.turns == 0 {
                    (self.swinging, self.least) = (0.0, f32::MAX);
                }
                self.least = self.least.min(turned.abs());
                let long = if self.least < SMALL { SMALL_FOR } else { SWINGS };
                (self.side, self.turn_ago, self.turns) = (turned, 0.0, self.turns + 1);
                // (Only then is the middle the board's to turn back to.)
                return t.centres && self.turns >= TURNS && self.swinging >= long;
            }
        }
        false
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
            _ => SAME,
        };
        if (t.at - self.lies_at).abs() > within {
            (self.lies_at, self.lies) = (t.at, 0.0);
        } else if t.sent.abs() >= UNDER {
            self.lies += t.dt;
        }
        self.lies >= long
    }
}
