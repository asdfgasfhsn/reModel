//! The swing guard: it ends a swing that our own force keeps going, and
//! leaves a driver who weaves alone.
//!
//! From the outside the two can look exactly alike: a hand that weaves evenly
//! against the centring moves the rim just as a free rim of some weight would
//! swing on it, and the rim's weight is not known (the push test is done with
//! hands on it). So nothing is concluded from watching. Where the last half
//! swing could be a free rim's, a brake is added for part of the next one: a
//! free rim slows by just what the brake takes, a hand goes on as before. A
//! weaving driver loses no force to this; for a moment the wheel is heavier.
//!
//! Pure: it is stepped once a tick, and time is passed in. The rim is in the
//! game's steps, forces in parts of the wheel's full force, right positive.
//! Numbers are our own.

use std::collections::VecDeque;

/// A turn back counts from this far out, once the rim has come back by so
/// much.
const WIDE: f32 = 5.0;
const BACK: f32 = 1.0;
/// What a free rim may be: the speed a second of full force gives it, steps a
/// second (0.15 to 0.012 kg m2 under a G29's 2.2 Nm), its friction, of full
/// force, and how many ticks late it follows.
const PULL: std::ops::RangeInclusive<f32> = 700.0..=9000.0;
const FRICTION: f64 = 0.12;
const LATE: usize = 20;
/// How well that must explain the half swing (1: wholly).
const FITS: f32 = 0.93;
/// Ticks kept: a bit more than a slow half swing.
const KEEP: usize = 320;
/// The test: a hand is found once the brake should have taken this part of
/// the swing's speed and the rim is off its course by more than so much of
/// what was taken; a free rim once it should have taken all, or after so
/// long, with the rim still on course.
const TAKEN: f32 = 0.3;
const OFF_COURSE: f32 = 0.25;
/// And by more than an old wheel's coarse readings make, steps a second.
const COARSE: f32 = 12.0;
const TEST_FOR: f32 = 1.0;
/// The test's brake at most, of the strength.
const TEST_MOST: f32 = 0.6;
/// The guard acts this long, and this long after each wide turn.
const ACT: f32 = 1.5;
const ACT_ON: f32 = 0.5;
/// After a hand was found, seconds without a test: twice as long each time.
const TRUST: (f32, f32) = (10.0, 80.0);
/// That is forgotten after this long without a wide turn.
const CALM: f32 = 10.0;
/// While it acts, a hand shows by the rim gaining this much speed, steps a
/// second, in so many ticks with nothing of ours that way (for so many ticks
/// before as well).
const GAIN: f32 = 40.0;
const GAIN_OVER: usize = 18;
const GAIN_BEFORE: usize = 8;
/// The brake takes this part of the speed in the rim's own delay; while it is
/// not a test, no more than brings the rim to rest without swinging over.
const BRAKE: f32 = 0.5;
const DAMPED: f32 = 1.4;
/// Once the wheel was found to swing by itself: the brake that stays, at
/// most, of the strength for each 100 steps a second.
const STAYS: f32 = 0.25;

/// The part of the board's force that is played while the guard acts.
pub const HALVED: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Watching,
    /// The brake is on to find out.
    Testing,
    /// The wheel swings by itself: the force is halved and braked.
    Acting,
}

/// A free rim that would move as the wheel did.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rim {
    pull: f32,
    /// What friction takes, steps a second, each second.
    drag: f32,
    /// Ticks.
    late: usize,
    pub fits: f32,
}

impl Rim {
    /// It is of a weight that wheels have.
    pub fn likely(&self) -> bool {
        PULL.contains(&self.pull)
    }
}

/// What was sent and how the rim went, tick by tick: a tick's length, the
/// force, the speed.
#[derive(Clone, Debug, Default)]
pub struct Track {
    times: VecDeque<f32>,
    sent: VecDeque<f32>,
    speeds: VecDeque<f32>,
}

/// A test under way.
#[derive(Clone, Copy, Debug, Default)]
struct Test {
    time: f32,
    /// The speed such a rim would have now; what of it the brake took.
    speed: f32,
    taken: f32,
    /// The half swing's highest.
    most: f32,
}

#[derive(Default)]
pub struct Guard {
    state: State,
    /// Times it tested and acted, for the log.
    pub tested: u32,
    pub acted: u32,
    /// The wheel was found to swing by itself.
    swings: bool,
    /// The way the rim goes, its furthest point, how far out it turned
    /// before, and ticks since; the half swing before that.
    way: f32,
    extreme: f32,
    reach: f32,
    since: usize,
    half: usize,
    rim: Rim,
    test: Test,
    left: f32,
    trust: f32,
    trusted: f32,
    calm: f32,
    track: Track,
    /// The brake in what was sent.
    braked: VecDeque<f32>,
}

fn keep(q: &mut VecDeque<f32>, v: f32) {
    if q.len() == KEEP {
        q.pop_front();
    }
    q.push_back(v);
}

/// The value `ago` ticks before the last.
fn back(q: &VecDeque<f32>, ago: usize) -> f32 {
    q.len().checked_sub(1 + ago).map_or(0.0, |i| q[i])
}

impl Track {
    pub fn clear(&mut self) {
        self.times.clear();
        self.sent.clear();
        self.speeds.clear();
    }

    pub fn add(&mut self, dt: f32, sent: f32, speed: f32) {
        keep(&mut self.times, dt);
        keep(&mut self.sent, sent);
        keep(&mut self.speeds, speed);
    }

    /// The free rim that explains the last `n` ticks best: its speed is a
    /// start, plus its pull times what was sent (some ticks earlier), less
    /// its friction. Least squares, for each delay.
    pub fn fit(&self, n: usize, friction: f64, over: usize) -> Rim {
        let mut best = Rim::default();
        let end = self.speeds.len();
        let n = n.min(end.saturating_sub(LATE + 4));
        if n < 12 {
            return best;
        }
        for late in 1..=LATE {
            // Sums over the ticks of: pushed, rubbed, speed, their products.
            let (mut pushed, mut rubbed) = (0.0f64, 0.0f64);
            let mut recent = VecDeque::with_capacity(over + 1);
            let (mut p, mut r, mut v) = (0.0, 0.0, 0.0);
            let (mut pp, mut rr, mut pr, mut pv, mut rv, mut vv) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            for i in end - n..end {
                pushed += f64::from(self.sent[i - late] * self.times[i]);
                rubbed -= f64::from(self.speeds[i].signum() * self.times[i]);
                // (Means over the last few ticks: a coarse reading jumps.)
                recent.push_back([pushed, rubbed, f64::from(self.speeds[i])]);
                if recent.len() > over {
                    recent.pop_front();
                }
                let [pushed, rubbed, speed] =
                    [0, 1, 2].map(|k| recent.iter().map(|r| r[k]).sum::<f64>() / recent.len() as f64);
                (p, r, v) = (p + pushed, r + rubbed, v + speed);
                (pp, rr, pr) = (pp + pushed * pushed, rr + rubbed * rubbed, pr + pushed * rubbed);
                (pv, rv, vv) = (pv + pushed * speed, rv + rubbed * speed, vv + speed * speed);
            }
            let n = n as f64;
            (pp, rr, pr) = (pp - p * p / n, rr - r * r / n, pr - p * r / n);
            (pv, rv, vv) = (pv - p * v / n, rv - r * v / n, vv - v * v / n);
            if pp <= 1e-9 || vv <= 0.0 {
                continue;
            }
            let det = pp * rr - pr * pr;
            let (mut pull, mut drag) = (pv / pp, 0.0);
            if det > 1e-9 * pp * rr {
                (pull, drag) = ((pv * rr - rv * pr) / det, (rv * pp - pv * pr) / det);
            }
            // (Friction neither drives a rim nor is it any amount.)
            if drag < 0.0 {
                (pull, drag) = (pv / pp, 0.0);
            } else if drag > friction * pull {
                let k = friction;
                pull = (pv + k * rv) / (pp + 2.0 * k * pr + k * k * rr);
                drag = k * pull;
            }
            let left =
                vv - 2.0 * (pull * pv + drag * rv) + pull * pull * pp + drag * drag * rr + 2.0 * pull * drag * pr;
            let fits = (1.0 - left / vv) as f32;
            if fits > best.fits {
                best = Rim { pull: pull as f32, drag: drag as f32, late, fits };
            }
        }
        best
    }
}

impl Guard {
    pub fn state(&self) -> State {
        self.state
    }

    /// The wheel was found to swing by itself in this game, and no hand has
    /// shown since: its floor, a
    /// stand-in for friction it has not got, stays out.
    pub fn swings(&self) -> bool {
        self.swings
    }

    /// Something else than the centring played, or time jumped: the swing
    /// seen so far is old.
    pub fn forget(&mut self) {
        (self.way, self.since, self.half) = (0.0, 0, 0);
        self.track.clear();
        self.braked.clear();
        self.state = State::Watching;
    }

    /// Once a tick, `dt` seconds after the last: the rim, and all that was
    /// sent to the wheel since.
    pub fn step(&mut self, dt: f32, at: f32, speed: f32, sent: f32) {
        self.track.add(dt, sent, speed);
        self.trusted = (self.trusted - dt).max(0.0);
        self.calm += dt;
        if self.calm > CALM {
            self.trust = 0.0;
        }
        let turned = self.turned(at, speed);
        // (From one side to the other, both ends wide.)
        let whole = turned.is_some_and(|reach| std::mem::replace(&mut self.reach, reach) >= WIDE && reach >= WIDE);
        if turned.is_some_and(|reach| reach >= WIDE) {
            self.calm = 0.0;
        }
        match self.state {
            State::Watching if whole && self.trusted == 0.0 => {
                let rim = self.track.fit(self.half, FRICTION, 1);
                if rim.fits >= FITS && rim.likely() {
                    let half = self.track.speeds.iter().rev().take(self.half);
                    let most = half.fold(0.0f32, |m, v| m.max(v.abs()));
                    (self.rim, self.state) = (rim, State::Testing);
                    self.test = Test { speed, most, ..Test::default() };
                    self.tested += 1;
                }
            }
            State::Watching => {}
            State::Testing => self.judge(dt, speed),
            State::Acting => {
                self.left -= dt;
                if turned.is_some_and(|reach| reach >= WIDE) {
                    self.left = self.left.max(ACT_ON);
                }
                if self.a_hand_turns_it() {
                    self.found_a_hand();
                } else if self.left <= 0.0 {
                    self.state = State::Watching;
                }
            }
        }
    }

    /// The guard's own force against the rim's `speed`: the centring gains
    /// `slope` of full force for each step near its middle. Once each tick,
    /// after [`Guard::step`].
    pub fn brake(&mut self, speed: f32, strength: f32, slope: f32) -> f32 {
        // (Speed taken in a second; a tick or two for our own part.)
        let late = (self.rim.late as f32 * back(&self.track.times, 0) + 0.010).clamp(0.030, 0.080);
        let most = BRAKE / late;
        let needed = (DAMPED * (self.rim.pull * slope).sqrt()).min(most);
        let (rate, limit) = match self.state {
            State::Testing => (most, TEST_MOST * strength),
            State::Acting => (needed, strength),
            State::Watching if self.swings => (needed, STAYS * strength * speed.abs() / 100.0),
            State::Watching => (0.0, 0.0),
        };
        let brake = if limit > 0.0 { -(speed * rate / self.rim.pull).clamp(-limit, limit) } else { 0.0 };
        keep(&mut self.braked, brake);
        brake
    }

    /// The brake just played.
    #[cfg(test)]
    pub fn braking(&self) -> f32 {
        back(&self.braked, 0)
    }

    /// Follow the rim: where it turned back, how far past the centre.
    fn turned(&mut self, at: f32, speed: f32) -> Option<f32> {
        self.since += 1;
        if self.way == 0.0 {
            self.way = if speed < 0.0 { -1.0 } else { 1.0 };
            (self.extreme, self.reach) = (at, -at * self.way);
        }
        if (at - self.extreme) * self.way > 0.0 {
            self.extreme = at;
        } else if (self.extreme - at) * self.way > BACK {
            let reach = self.extreme * self.way;
            (self.way, self.extreme) = (-self.way, at);
            (self.half, self.since) = (self.since, 0);
            return Some(reach);
        }
        None
    }

    /// A tick of the test: is the rim where the free one would be?
    fn judge(&mut self, dt: f32, speed: f32) {
        let (rim, t) = (self.rim, &mut self.test);
        t.time += dt;
        t.speed += (rim.pull * back(&self.track.sent, rim.late) - rim.drag * speed.signum()) * dt;
        t.taken += rim.pull * back(&self.braked, rim.late) * dt;
        let part = t.taken.abs() / t.most.max(1.0);
        let over = t.time >= TEST_FOR;
        if part < TAKEN && !over {
            return;
        }
        // (As much as the brake took: as if there had been none.)
        let off = (speed - t.speed).abs();
        if off.is_nan() || off > OFF_COURSE * t.taken.abs() + COARSE {
            self.found_a_hand();
        } else if part >= 1.0 || over {
            (self.state, self.swings, self.left) = (State::Acting, true, ACT);
            self.trust = 0.0;
            self.acted += 1;
        }
    }

    fn a_hand_turns_it(&self) -> bool {
        if self.track.speeds.len() <= GAIN_OVER + GAIN_BEFORE {
            return false;
        }
        let (was, now) = (back(&self.track.speeds, GAIN_OVER), back(&self.track.speeds, 0));
        let way = now.signum();
        now.abs() - (was * way).max(0.0) >= GAIN
            && !self.track.sent.iter().rev().take(GAIN_OVER + GAIN_BEFORE + 1).any(|f| f * way > 0.0)
    }

    fn found_a_hand(&mut self) {
        // (It was no free rim after all, or is none now.)
        self.swings = false;
        self.state = State::Watching;
        self.trust = (self.trust * 2.0).clamp(TRUST.0, TRUST.1);
        self.trusted = self.trust;
    }
}
