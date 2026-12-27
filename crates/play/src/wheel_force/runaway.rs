//! The runaway stop: our own centring drives the wheel to its end, because
//! the wheel turns the other way than the push test said. A hand at the end
//! of the axis looks the same, so there too the wheel is asked: a push
//! further out moves a hand's wheel nowhere, and brings a wheel that turns
//! the wrong way back in; the centring then takes it out again.
//!
//! A hand can ease off and come back just then. So the answer has to be what
//! a free rim of some weight would do under that force. If it is not quite,
//! the force only rests until the wheel is moved, which without any force
//! only a hand can do.
//!
//! Pure: stepped once a tick. The rim is in the game's steps.

use super::swing::Track;

/// Out from this part of the axis' travel on is its end.
const END: f32 = 0.98;
/// The rim came there on its own if it was still at this part of its highest
/// speed of the way out, close before. (Or if its way there was not seen: a
/// push may have taken it there.)
const CLOSE: f32 = 0.95;
const UNSLOWED: f32 = 0.85;
/// There for this long, seconds: asked. So long each way, and what counts as
/// an answer, steps.
const THERE: f32 = 0.8;
const ASK: f32 = 0.7;
const ANSWER: f32 = 1.0;
/// All that time it lies still, as only a stop holds a wheel: within so much.
/// (More than an old wheel's readings jump.)
const STILL: f32 = 0.3;
/// The free rim: its friction at most, of full force, and how well it explains
/// the answer, from the first movement (steps) and in means over so many ticks.
const FRICTION: f64 = 0.25;
const FITS: f32 = 0.98;
const MOVES: f32 = 0.05;
const OVER: usize = 8;
/// Moved in by so much at rest, it is in a hand.
const HAND: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum At {
    #[default]
    Underway,
    /// At the end for so long.
    End(f32),
    /// Pushed further out for so long.
    Asking(f32),
    /// It came in that far; the centring plays again, for so long.
    Answered(f32, f32),
    /// Asked, and a hand's: nothing more until it leaves the end.
    Held,
    /// It may run away: no force until it is moved.
    Resting,
    Runaway,
}

/// What is to be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Centring,
    /// The centring the other way round, to ask.
    Ask,
    Nothing,
    /// The wheel is in a hand again: fade in.
    Again,
    /// It runs away.
    Stop,
}

#[derive(Default)]
pub struct Runaway {
    at: At,
    /// Its highest speed on this way out, and its last short of the end.
    most: f32,
    last: f32,
    /// Where it lies.
    lies: f32,
    track: Track,
    /// Ticks since it first moved, asked.
    moved: usize,
}

impl Runaway {
    /// Something else than the centring plays, or nothing.
    pub fn forget(&mut self) {
        *self = Runaway::default();
    }

    /// Nothing plays until the wheel is moved.
    pub fn rests(&self) -> bool {
        self.at == At::Resting
    }

    /// The rim is `at`, going at `speed`, of an axis that ends at `end`; `sent`
    /// was the force; `whole`: it is not fading in.
    pub fn step(&mut self, dt: f32, at: f32, speed: f32, sent: f32, end: f32, whole: bool) -> Play {
        let (out, outward) = (at.abs(), speed * at.signum());
        // (Turned the wrong way, it goes against what is sent.)
        self.track.add(dt, -sent, speed);
        // (Until it first moves, its stop held it.)
        let moves = match self.at {
            At::Asking(_) => (at - self.lies).abs() > MOVES,
            At::Answered(..) => true,
            _ => false,
        };
        self.moved = if moves { self.moved + 1 } else { 0 };
        self.at = match self.at {
            At::Underway if out >= end * END => {
                if self.last >= self.most * UNSLOWED {
                    At::End(0.0)
                } else {
                    At::Held
                }
            }
            At::Underway => {
                if outward <= 0.0 {
                    self.most = 0.0;
                } else {
                    self.most = self.most.max(outward);
                    if out <= end * CLOSE {
                        self.last = outward;
                    }
                }
                At::Underway
            }
            At::End(_) | At::Held if out < end * END => {
                (self.most, self.last) = (0.0, 0.0);
                At::Underway
            }
            At::End(_) if (at - self.lies).abs() > STILL => {
                self.lies = at;
                At::End(0.0)
            }
            // (Half a force may not move a wheel: no answer then.)
            At::End(t) if t >= THERE && whole => At::Asking(0.0),
            At::End(t) => At::End(t + dt),
            At::Asking(_) if out <= end - ANSWER => At::Answered(out, 0.0),
            At::Asking(t) if t >= ASK => At::Held,
            At::Asking(t) => At::Asking(t + dt),
            // (It rolls on inwards a little first.)
            At::Answered(furthest, _) if out >= furthest + ANSWER / 2.0 => {
                let rim = self.track.fit(self.moved, FRICTION, OVER);
                self.lies = at;
                if rim.fits >= FITS && rim.likely() {
                    At::Runaway
                } else {
                    At::Resting
                }
            }
            At::Answered(_, t) if t >= ASK => At::Underway,
            At::Answered(furthest, t) => At::Answered(furthest.min(out), t + dt),
            // (It may roll on out to its stop.)
            At::Resting if out > self.lies.abs() => {
                self.lies = at;
                At::Resting
            }
            At::Resting if (at - self.lies).abs() > HAND => {
                (self.most, self.last) = (0.0, 0.0);
                self.at = At::Underway;
                return Play::Again;
            }
            still => still,
        };
        match self.at {
            At::Asking(_) => Play::Ask,
            At::Resting => Play::Nothing,
            At::Runaway => Play::Stop,
            _ => Play::Centring,
        }
    }
}
