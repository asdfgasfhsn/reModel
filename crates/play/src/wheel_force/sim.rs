//! A made-up wheel for the tests: inertia, friction, damping, end stops, a
//! delay and a player's hands. Its numbers are guesses; it shows whether a
//! loop can run away or swing, not how a wheel feels.

use super::engine::Command;
use std::collections::VecDeque;

/// Each step, seconds.
pub const STEP: f32 = 0.001;
/// The end stops, degrees from the centre.
const END: f32 = 450.0;
/// The centring reaches what is asked this far out, degrees (stiffer than a
/// spring of the same number, so harder to keep still).
const CENTRING_FULL_AT: f32 = 45.0;

#[derive(Clone, Copy)]
pub enum Hands {
    Off,
    /// A spring towards an angle, degrees.
    Light(f32),
}

pub struct Wheel {
    /// kg m2, Nm at full force, Nm, Nm s/rad.
    inertia: f32,
    full: f32,
    friction: f32,
    damping: f32,
    /// Degrees and degrees a second, right positive.
    pub angle: f32,
    speed: f32,
    delay: usize,
    queue: VecDeque<Command>,
    /// The motor turns the other way than told.
    pub reversed: bool,
}

impl Wheel {
    /// The gear wheel (2.3 Nm) or the strong one (9 Nm), `delay` in ms.
    pub fn new(strong: bool, delay: usize) -> Wheel {
        let (full, friction) = if strong { (9.0, 0.05) } else { (2.3, 0.17) };
        Wheel {
            inertia: 0.04,
            full,
            friction,
            damping: 0.02,
            angle: 0.0,
            speed: 0.0,
            delay,
            queue: VecDeque::new(),
            reversed: false,
        }
    }

    /// One [`STEP`] under `command`.
    pub fn step(&mut self, command: Command, hands: Hands) {
        self.queue.push_back(command);
        let c =
            if self.queue.len() > self.delay { self.queue.pop_front().unwrap_or_default() } else { Command::default() };
        let mut motor = 0.0;
        if c.on {
            let push = if self.reversed { -c.push } else { c.push };
            motor = (push - c.centring * (self.angle / CENTRING_FULL_AT).clamp(-1.0, 1.0)) * self.full;
        }
        let rad = |d: f32| d.to_radians();
        let mut torque = motor - self.damping * rad(self.speed);
        if let Hands::Light(target) = hands {
            torque += 2.0 * rad(target - self.angle) - 0.1 * rad(self.speed);
        }
        if self.speed.abs() < 1.0 && torque.abs() <= self.friction {
            self.speed = 0.0;
        } else {
            let against = if self.speed != 0.0 { self.speed.signum() } else { torque.signum() };
            torque -= self.friction * against;
            self.speed += (torque / self.inertia).to_degrees() * STEP;
        }
        self.angle += self.speed * STEP;
        if self.angle.abs() >= END {
            (self.angle, self.speed) = (END.copysign(self.angle), 0.0);
        }
    }
}
