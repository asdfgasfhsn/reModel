//! A made-up wheel for the tests: inertia, friction, damping, end stops, a
//! delay and a player's hands. Its numbers are guesses; it shows whether a
//! loop can run away or swing, not how a wheel feels.

use super::engine::Command;
use std::collections::VecDeque;

/// Each step, seconds.
pub const STEP: f32 = 0.001;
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
    /// The end stops, degrees from the centre.
    end: f32,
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
            end: 450.0,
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
            motor = if self.reversed { -c.push } else { c.push } * self.full;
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
        if self.angle.abs() >= self.end {
            (self.angle, self.speed) = (self.end.copysign(self.angle), 0.0);
        }
    }
}

/// A let go rim as the specification's tests want it: inertia (kg m2),
/// friction (a part of a G29's 2.2 Nm) and one delay, nothing else to slow
/// it. In the game's steps.
pub struct Rim {
    inertia: f32,
    friction: f32,
    late: usize,
    queue: VecDeque<f32>,
    pub at: f32,
    pub speed: f32,
    /// Its ends, steps each way.
    pub end: f32,
    /// The motor turns the other way than told.
    pub reversed: bool,
    /// What a hand on it pushes with, of the motor's full force.
    pub hand: f32,
    /// The motor's full force, Nm, and what it takes to move at all, of that.
    pub motor: f32,
    pub dead: f32,
    /// What slows it more the faster it goes, of full for 1000 steps a second.
    pub drag: f32,
}

const G29: f32 = 2.2;

impl Rim {
    pub fn new(inertia: f32, friction: f32, late: usize, at: f32) -> Rim {
        Rim {
            inertia,
            friction,
            late,
            queue: VecDeque::new(),
            at,
            speed: 0.0,
            end: 373.0,
            reversed: false,
            hand: 0.0,
            motor: G29,
            dead: 0.0,
            drag: 0.0,
        }
    }

    /// A millisecond under `force`, of full, right positive.
    pub fn step(&mut self, force: f32) {
        self.queue.push_back(if self.reversed { -force } else { force });
        let force = if self.queue.len() > self.late { self.queue.pop_front().unwrap_or(0.0) } else { 0.0 };
        let force = if force.abs() <= self.dead { 0.0 } else { force } + self.hand;
        // Steps a second, each second, for all of its force.
        let pull = self.motor / self.inertia / super::feel::STEP_DEGREES.to_radians();
        const PARTS: usize = 4;
        let dt = STEP / PARTS as f32;
        for _ in 0..PARTS {
            if self.speed == 0.0 && force.abs() <= self.friction {
                continue;
            }
            let way = if self.speed != 0.0 { self.speed.signum() } else { force.signum() };
            let next = self.speed + (force - self.friction * way - self.drag * self.speed / 1000.0) * pull * dt;
            // (Friction stops a rim; it never turns one back.)
            self.speed = if next * way < 0.0 && force.abs() <= self.friction { 0.0 } else { next };
            self.at += self.speed * dt;
            if self.at.abs() >= self.end && self.at * self.speed >= 0.0 {
                (self.at, self.speed) = (self.end.copysign(self.at), 0.0);
            }
        }
    }
}
