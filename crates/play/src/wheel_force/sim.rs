//! A made-up wheel for the tests: inertia, friction, damping, end stops, a
//! delay and a player's hands. Its numbers are guesses; it shows whether a
//! loop can run away or swing, not how a wheel feels.

use super::engine::Command;
use std::collections::VecDeque;

/// Each step, seconds.
pub const STEP: f32 = 0.001;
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
    pub inertia: f32,
    full: f32,
    pub friction: f32,
    pub damping: f32,
    /// How far out the centring reaches what is asked, degrees.
    pub full_at: f32,
    /// The spring sees where the wheel was this many steps ago (a driver
    /// that works it out on the computer).
    pub late: usize,
    past: VecDeque<f32>,
    /// Degrees and degrees a second, right positive.
    pub angle: f32,
    speed: f32,
    delay: usize,
    queue: VecDeque<Command>,
    /// The end stops, degrees from the centre, and the part of the speed the
    /// wheel comes back from them with.
    pub end: f32,
    pub bounce: f32,
    /// A spring of its own, always on, of full.
    pub own: f32,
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
            full_at: CENTRING_FULL_AT,
            late: 0,
            past: VecDeque::new(),
            angle: 0.0,
            speed: 0.0,
            delay,
            queue: VecDeque::new(),
            end: 450.0,
            bounce: 0.0,
            own: 0.0,
            reversed: false,
        }
    }

    /// One [`STEP`] under `command`.
    pub fn step(&mut self, command: Command, hands: Hands) {
        self.queue.push_back(command);
        let c =
            if self.queue.len() > self.delay { self.queue.pop_front().unwrap_or_default() } else { Command::default() };
        self.past.push_back(self.angle);
        let seen = if self.past.len() > self.late {
            self.past.pop_front().unwrap_or_default()
        } else {
            self.past.front().copied().unwrap_or_default()
        };
        let mut motor = 0.0;
        if c.on {
            let push = if self.reversed { -c.push } else { c.push };
            motor = (push - c.centring * (seen / self.full_at).clamp(-1.0, 1.0)) * self.full;
        }
        motor -= self.own * (self.angle / 20.0).clamp(-1.0, 1.0) * self.full;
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
            (self.angle, self.speed) = (self.end.copysign(self.angle), -self.speed * self.bounce);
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
}

const G29: f32 = 2.2;

impl Rim {
    pub fn new(inertia: f32, friction: f32, late: usize, at: f32) -> Rim {
        Rim { inertia, friction, late, queue: VecDeque::new(), at, speed: 0.0, end: 373.0, reversed: false }
    }

    /// A millisecond under `force`, of full, right positive.
    pub fn step(&mut self, force: f32) {
        self.queue.push_back(if self.reversed { -force } else { force });
        let force = if self.queue.len() > self.late { self.queue.pop_front().unwrap_or(0.0) } else { 0.0 };
        // Steps a second, each second, for all of its force.
        let pull = G29 / self.inertia / super::feel::STEP_DEGREES.to_radians();
        const PARTS: usize = 4;
        let dt = STEP / PARTS as f32;
        for _ in 0..PARTS {
            if self.speed == 0.0 && force.abs() <= self.friction {
                continue;
            }
            let way = if self.speed != 0.0 { self.speed.signum() } else { force.signum() };
            let next = self.speed + (force - self.friction * way) * pull * dt;
            // (Friction stops a rim; it never turns one back.)
            self.speed = if next * way < 0.0 && force.abs() <= self.friction { 0.0 } else { next };
            self.at += self.speed * dt;
            if self.at.abs() >= self.end {
                (self.at, self.speed) = (self.end.copysign(self.at), 0.0);
            }
        }
    }
}
