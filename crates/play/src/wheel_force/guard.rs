//! The guard: when the force is cut, for a wheel that takes left for right.
//! It goes by the rim's movement and the force, with no guess at who holds the
//! wheel: **a wheel that runs away outwards against the pull, or lies still far
//! out where a push may be holding it, loses its force.** It is faded out,
//! never turned round, and nothing is tried out. It comes back by itself once
//! the wheel is calm and back from there.
//!
//! A wheel whose push test measured which way it goes is not one that takes left
//! for right, so there a quick turn is the driver's, and so is a hand that holds
//! it still beyond the game's lock: it loses its force only where it runs to the
//! end of its axis, or lies there, and never for good.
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
/// So many runs, each within so many seconds of force of the one before: no
/// force until it is turned on again. (A wheel the wrong way round runs as soon
/// as it is let go; a driver's quick turn in a crash is now and then.)
const RUNS_MOST: u32 = 2;
const RUNS_WITHIN: f32 = 20.0;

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
    /// The push test measured which way this wheel goes.
    pub known: bool,
}

#[derive(Default)]
pub struct Guard {
    pub cut: Option<Cut>,
    /// How often it cut for each, for the log.
    pub cuts: [u32; 2],
    /// Runs in a row, and the time played since the last.
    runs_in_a_row: u32,
    since_run: f32,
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
            runs_in_a_row: self.runs_in_a_row,
            since_run: self.since_run,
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
        self.since_run += t.dt;
        let at_end = t.at.abs() >= t.end * END;
        let found =
            if self.runs(&t) && (!t.known || at_end) { Some(Cut::Runs) } else { self.lies(&t).then_some(Cut::Still) };
        if let Some(why) = found.filter(|_| self.cut.is_none()) {
            (self.cut, self.calm) = (Some(why), 0.0);
            self.cuts[why as usize] += 1;
            if why == Cut::Runs {
                self.runs_in_a_row = if self.since_run <= RUNS_WITHIN { self.runs_in_a_row + 1 } else { 1 };
                self.since_run = 0.0;
                if self.runs_in_a_row >= RUNS_MOST && !t.known {
                    return Err(why);
                }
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
            at if at > LOCK_STEPS + SPARE && !t.known => BEYOND,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Turned outwards against the pull, ever quicker, then back and calm.
    fn run(g: &mut Guard) -> Result<(), Cut> {
        let (mut at, mut speed) = (1.0, 60.0);
        while at < 100.0 {
            speed *= 1.02;
            at += speed * 0.004;
            drive(g, at, speed)?;
        }
        (0..500).try_for_each(|_| drive(g, 5.0, 0.0))
    }

    fn drive(g: &mut Guard, at: f32, speed: f32) -> Result<(), Cut> {
        let t = Tick { dt: 0.004, at, middle: 0.0, speed, end: 373.0, sent: -0.2, centres: true, known: false };
        g.step(t).map(|_| ())
    }

    #[test]
    fn only_runs_close_together_end_the_force_for_good() {
        let wait = |g: &mut Guard, s: f32| (0..(s * 250.0) as u32).for_each(|_| drive(g, 5.0, 0.0).unwrap());
        let mut g = Guard::default();
        for n in 1..=4 {
            assert_eq!((run(&mut g), g.cuts[0], g.cut), (Ok(()), n, None), "now and then");
            wait(&mut g, RUNS_WITHIN);
            // (A pause or a loaded state counts as no time at all.)
            g.forget();
        }
        assert_eq!(run(&mut g), Ok(()));
        g.forget();
        wait(&mut g, RUNS_WITHIN / 2.0);
        assert_eq!(run(&mut g), Err(Cut::Runs));
    }

    /// A quick turn, or a hand held beyond the lock, on a wheel known to be the
    /// right way round: nothing. At the end of its axis it is cut all the same.
    #[test]
    fn a_known_wheel_is_cut_only_at_its_end() {
        let tick = |at: f32, speed: f32| Tick {
            dt: 0.004,
            at,
            middle: 0.0,
            speed,
            end: 373.0,
            sent: -0.2,
            centres: true,
            known: true,
        };
        let mut g = Guard::default();
        for _ in 0..5 {
            let (mut at, mut speed) = (1.0, 60.0);
            while at < 200.0 {
                speed *= 1.02;
                at += speed * 0.004;
                g.step(tick(at, speed)).unwrap();
            }
            (0..1250).for_each(|_| assert!(g.step(tick(200.0, 0.0)).is_ok()));
            g.step(tick(0.0, 0.0)).unwrap();
        }
        assert_eq!((g.cut, g.cuts), (None, [0, 0]));
        (0..1600).for_each(|_| assert!(g.step(tick(372.0, 0.0)).is_ok()));
        assert_eq!(g.cut, Some(Cut::Still));
    }
}
