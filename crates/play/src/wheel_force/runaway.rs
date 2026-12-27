//! The runaway stop: our own centring drives the wheel to its end, because
//! the wheel turns the other way than the push test said. A hand at the end
//! of the axis looks the same, so there too the wheel is asked: a push
//! further out moves a hand's wheel nowhere, and brings a wheel that turns
//! the wrong way back in; the centring then takes it out again.
//!
//! Pure: stepped once a tick. The rim is in the game's steps.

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
/// All that time it lies still, as only a stop holds a wheel: within so much.
/// (More than an old wheel's readings jump.)
const STILL: f32 = 0.3;
const ASK: f32 = 0.7;
const ANSWER: f32 = 1.0;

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
    Runaway,
}

#[derive(Debug, Default)]
pub struct Runaway {
    at: At,
    /// Its highest speed on this way out, and its last short of the end.
    most: f32,
    last: f32,
    /// Where it lies at its end.
    lies: f32,
}

impl Runaway {
    /// Something else than the centring plays, or nothing.
    pub fn forget(&mut self) {
        *self = Runaway::default();
    }

    /// The rim is `at`, of an axis that ends at `end`; `whole`: the force is
    /// not fading in. True once it runs away.
    pub fn step(&mut self, dt: f32, at: f32, speed: f32, end: f32, whole: bool) -> bool {
        let (out, outward) = (at.abs(), speed * at.signum());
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
            At::Answered(furthest, _) if out >= furthest + ANSWER / 2.0 => At::Runaway,
            At::Answered(_, t) if t >= ASK => At::Underway,
            At::Answered(furthest, t) => At::Answered(furthest.min(out), t + dt),
            still => still,
        };
        self.at == At::Runaway
    }

    /// The centring is to be played the other way round, to ask.
    pub fn asks(&self) -> bool {
        matches!(self.at, At::Asking(_))
    }
}
