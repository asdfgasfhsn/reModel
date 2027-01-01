//! From what the board is told to one force on the wheel: the board's own
//! movement, the curve from its motor's power to the wheel's, its brake and
//! the damping. The limits, the fading and the stops come after it
//! ([`super::engine`]). Pure: time is passed in. Forces are parts of the
//! wheel's full force, right positive; the rim is counted in the game's own
//! steps (docs/force-feedback.md, section 9).

use super::games::Asks;
use model2::wheel_board::{Motion, Power, FULL, RATE};

/// The steering reading goes this many steps each way (0x10 to 0xF0), over
/// the 135 degrees that are the game's full lock.
pub const LOCK_STEPS: f32 = 112.0;
pub const STEP_DEGREES: f32 = 135.0 / LOCK_STEPS;

/// The smallest force fades in between these parts of the motor's power, so
/// that a pull next to nothing stays that.
const EASE: (f32, f32) = (0.02, 0.10);
/// The smallest force at most, of full and of the strength.
const FLOOR_MOST: f32 = super::engine::MIN_MAX as f32 / 100.0;
const FLOOR_SHARE: f32 = 1.0 / 3.0;
/// Our damping while the board pulls to its centre, of the strength for each
/// 100 steps a second, the board's own included. (The least with which a let
/// go wheel with a tenth of its force in friction is at rest within 2 s,
/// 30 ms late: `t09_...`.)
pub const DAMPING: f32 = 0.10;
/// As much more of it while the game's own force steers: that follows the
/// wheel of two frames ago, and a let go wheel swings on it. (More than this
/// settles hardly more wheels; docs/force-feedback.md, section 10.)
const LATE_DAMPS: f32 = 3.0;
/// What the board damps by itself, the same way.
const BOARD_DAMPS: f32 = 0.036 * 100.0 / FULL;
/// The brake holds with a third of the motor at half a turn a second.
const BRAKE: f32 = 0.33 / 180.0;
/// The rim's speed is smoothed over this long, seconds.
const SMOOTH: f32 = 0.010;
/// A reading that has not changed for less than this is an old one, not a rim
/// at rest: some wheels report every 8 ms only.
const REPORTS: f32 = 0.010;

/// Motor power (-1 to 1) as a force: from nothing over `floor`, what the
/// wheel's friction lets be felt, to `strength` at the motor's most.
pub fn shaped(power: f32, floor: f32, strength: f32) -> f32 {
    let size = power.abs();
    let ease = ((size - EASE.0) / (EASE.1 - EASE.0)).clamp(0.0, 1.0);
    (floor * ease + (strength - floor) * size).copysign(power)
}

/// The floor that may be used of a measured one.
pub fn floor(measured: f32, strength: f32) -> f32 {
    measured.min(FLOOR_MOST).min(strength * FLOOR_SHARE).max(0.0)
}

/// How a force is to be made at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub strength: f32,
    pub floor: f32,
    /// [`DAMPING`], or another.
    pub damping: f32,
}

/// The rim's speed and the board's movement, afresh for each stretch of
/// force.
#[derive(Clone, Debug, Default)]
pub struct Feel {
    motion: Motion,
    /// The board's steps owed.
    owed: f32,
    at: Option<f32>,
    /// Seconds since the reading last changed.
    unchanged: f32,
    /// Steps a second.
    speed: f32,
}

impl Feel {
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// `dt` seconds later the rim is at `at` steps.
    pub fn follow(&mut self, at: f32, dt: f32) {
        let was = self.at.replace(at).unwrap_or(at);
        self.unchanged += dt;
        let over = if at != was { std::mem::take(&mut self.unchanged) } else { dt };
        if over > 0.0 && (at != was || self.unchanged > REPORTS) {
            self.speed += ((at - was) / over - self.speed) * (1.0 - (-over / SMOOTH).exp());
        }
    }

    /// The force there, not over the strength.
    pub fn force(&mut self, asks: &Asks, dt: f32, way: Way) -> f32 {
        let damping = |more: f32, speed: f32| more * way.strength * speed / 100.0;
        if let Some(push) = asks.push {
            let force =
                shaped(push.clamp(-1.0, 1.0), way.floor, way.strength) - damping(way.damping * LATE_DAMPS, self.speed);
            return force.clamp(-way.strength, way.strength);
        }
        let c = &asks.board;
        let at = self.at.unwrap_or(0.0);
        self.owed += dt * RATE as f32;
        let mut power = Power::default();
        // (One step at least: there is always a force to say.)
        let steps = (self.owed as u32).max(1);
        for _ in 0..steps {
            // (The cabinet's wheel ends at its lock; a home wheel goes on.)
            power = self.motion.step(c, at.clamp(-LOCK_STEPS, LOCK_STEPS));
        }
        self.owed = (self.owed - steps as f32).max(0.0);

        let mut force = shaped(power.force / FULL, way.floor, way.strength);
        let braked = (self.speed.abs() * STEP_DEGREES * BRAKE).min(power.brake / FULL);
        force -= (braked * way.strength).copysign(self.speed);
        if c.damps() {
            force += power.damping / FULL * way.strength;
            force -= damping((way.damping - BOARD_DAMPS).max(0.0), self.speed);
        } else if asks.steers {
            // (Its pushes are its pull to the middle: the board damps only one of
            // its own.)
            force -= damping(way.damping * LATE_DAMPS, self.speed);
        }
        force.clamp(-way.strength, way.strength)
    }
}

/// Down at once, up by `most` at the most; a change of side passes through
/// nothing. What is no number is nothing.
pub fn slew(from: f32, to: f32, most: f32) -> f32 {
    if !from.is_finite() || !to.is_finite() {
        return 0.0;
    }
    let from = if from * to < 0.0 { 0.0 } else { from.abs() };
    let v = to.abs().min(from + most);
    if v == 0.0 {
        0.0
    } else {
        v.copysign(to)
    }
}

#[cfg(test)]
mod tests {
    use super::super::sim::Rim;
    use super::*;
    use model2::wheel_board::Commands;

    const TICK: f32 = 0.004;

    /// T6: continuous, never falling, the same both ways, nothing at nothing.
    #[test]
    fn t06_the_curve_is_smooth_and_the_same_both_ways() {
        for strength in [0.05, 0.3, 0.5, 0.6, 1.0] {
            for measured in [0.0, 0.08, 0.15, 0.2] {
                let floor = floor(measured, strength);
                assert_eq!(shaped(0.0, floor, strength), 0.0);
                let mut last = 0.0;
                for i in 0..=10_000 {
                    let p = i as f32 / 10_000.0;
                    let f = shaped(p, floor, strength);
                    assert!(f >= last && f - last < 3e-4, "{strength} {measured} {p}: {last} to {f}");
                    assert_eq!(shaped(-p, floor, strength), -f);
                    last = f;
                }
                assert!((last - strength).abs() < 1e-6);
            }
        }
        // The specification's own figures, of full: 50 %, floors 8 and 15.
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} is not {b}");
        for (motor, at8, at15) in [(6.0, 0.12, 0.17), (26.0, 0.25, 0.29), (22.0, 0.23, 0.27), (14.0, 0.17, 0.23)] {
            near(shaped(motor / FULL, 0.08, 0.5), at8);
            near(shaped(motor / FULL, 0.15, 0.5), at15);
        }
        // Next to nothing stays that: 1.6 % of the motor.
        near(shaped(0.016, 0.15, 0.5), 0.006);
        // At low strengths the floor stays under a third of them.
        near(floor(0.15, 0.3), 0.1);
    }

    #[test]
    fn a_force_rises_no_faster_and_falls_at_once() {
        assert_eq!((slew(0.0, 1.0, 0.1), slew(0.5, 0.2, 0.1), slew(0.5, -0.4, 0.1)), (0.1, 0.2, -0.1));
        assert_eq!((slew(0.5, 0.0, 0.1), slew(-0.5, -0.55, 0.1)), (0.0, -0.55));
    }

    fn step(f: &mut Feel, c: &Commands, at: f32, way: Way) -> f32 {
        f.follow(at, TICK);
        f.force(&(*c).into(), TICK, way)
    }

    fn told(bytes: &[u8]) -> Commands {
        let mut c = Commands::default();
        [&[0x73], bytes].concat().iter().for_each(|&b| c.command(b));
        c
    }

    /// A push is itself whatever the rim does; a brake only holds; a spring
    /// is damped.
    #[test]
    fn only_a_spring_is_damped() {
        let way = Way { strength: 0.5, floor: 0.0, damping: DAMPING };
        let moving = |byte: u8, speed: f32| {
            let (c, mut f) = (told(&[byte]), Feel::default());
            (0..50).map(|i| step(&mut f, &c, (i - 49) as f32 * speed * TICK, way)).last().unwrap()
        };
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.004, "{a} is not {b}");
        for speed in [-200.0, 0.0, 200.0] {
            near(moving(0x54, speed), -0.5 * 22.0 / 63.0);
        }
        near(moving(0x35, 0.0), 0.0);
        // (At the centre: the damping alone.)
        assert!((moving(0x35, 100.0) + 0.05).abs() < 0.012, "{}", moving(0x35, 100.0));
        near(moving(0x27, 0.0), 0.0);
        near(moving(0x27, 75.0), -0.5 * 0.165);
        near(moving(0x27, -300.0), 0.5 * 17.0 / 63.0);
    }

    struct Let {
        inertia: f32,
        friction: f32,
        /// Milliseconds from the rim to the reading to the motor.
        late: usize,
    }

    /// Let go 45 degrees off: when it has come to rest, seconds. None: not
    /// within 5 s.
    fn at_rest(byte: u8, l: Let, way: Way, rise: f32) -> Option<f32> {
        let (c, mut feel) = (told(&[byte]), Feel::default());
        let mut rim = Rim::new(l.inertia, l.friction, l.late, 45.0 / STEP_DEGREES);
        let (mut sent, mut last_moving) = (0.0, 0);
        let mut path = Vec::new();
        for ms in 0..5000 {
            if ms % 4 == 0 {
                sent = slew(sent, step(&mut feel, &c, rim.at, way), rise * TICK);
            }
            rim.step(sent);
            path.push(rim.at);
        }
        let end = rim.at;
        for (ms, at) in path.iter().enumerate() {
            if (at - end).abs() > 1.0 {
                last_moving = ms + 1;
            }
        }
        (last_moving < 4500).then_some(last_moving as f32 / 1000.0)
    }

    /// T9: the damping from which a let go wheel is at rest within 2 s, for
    /// every inertia: printed for all, and what we ship is asserted.
    #[test]
    fn t09_a_let_go_wheel_comes_to_rest() {
        const FRICTION: [f32; 6] = [0.0, 0.02, 0.05, 0.10, 0.15, 0.20];
        let rests = |byte, friction, late, strength: f32, floor, damping, rise| {
            [0.02, 0.04, 0.08].into_iter().all(|inertia| {
                let way = Way { strength, floor, damping };
                at_rest(byte, Let { inertia, friction, late }, way, rise).is_some_and(|t| t <= 2.0)
            })
        };
        println!("smallest damping (%) at rest within 2 s; friction 0, 2, 5, 10, 15, 20 % of 2.2 Nm; -: none to 25");
        for byte in [0x35u8, 0x30] {
            for strength in [0.5f32, 0.6, 1.0] {
                // (The last: a sixth of the strength.)
                for measured in [0.0, 0.08, 0.15, strength / 6.0] {
                    let floor = floor(measured, strength);
                    for late in [10, 30, 60] {
                        let row = FRICTION.map(|friction| {
                            (0..=5)
                                .map(|d| d as f32 * 0.05)
                                .find(|&d| rests(byte, friction, late, strength, floor, d, 8.0))
                                .map_or("-".into(), |d| format!("{:.0}", d * 100.0))
                        });
                        println!(
                            "{byte:02x} strength {:.0} floor {:4.1} late {late}: {}",
                            strength * 100.0,
                            floor * 100.0,
                            row.join(" ")
                        );
                    }
                }
            }
        }
        // As shipped, 30 ms late: a floor is only ever what the wheel's
        // friction was measured to hold.
        for strength in [0.5, 0.6] {
            for byte in [0x35, 0x30] {
                assert!(rests(byte, 0.15, 30, strength, 0.15, DAMPING, 8.0), "{byte:02x} {strength}");
            }
            assert!(rests(0x35, 0.10, 30, strength, 0.08, DAMPING, 8.0), "{strength}");
            assert!(rests(0x35, 0.10, 30, strength, 0.0, DAMPING, 8.0), "{strength}");
            // A faster rise, the whole strength in 30 ms, changes nothing.
            assert!(rests(0x35, 0.10, 30, strength, 0.08, DAMPING, strength / 0.03), "{strength}");
        }
    }
}
