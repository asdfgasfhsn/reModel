//! The specification's T13 (a weaving hand), T14 (a wheel that swings by
//! itself) and T15 (a wheel that runs away), through the engine: the arming,
//! the fade-in, the curve, the damping, the guard and the rise limit.

use super::engine::{Cause, Command, Engine, Frame, State, Tune};
use super::feel::{floor, slew, Feel, Way, DAMPING, STEP_DEGREES};
use super::sim::Rim;
use super::swing;
use super::tests::told;
use model2::wheel_board::Commands;
use std::time::{Duration, Instant};

/// A 900 degree wheel's end, steps; a 270 degree one's.
const FAR: f32 = 112.0 * 900.0 / 270.0;
const NEAR: f32 = 112.0;
/// The centrings Indy 500 plays: on the road and on grass.
const SPRINGS: [u8; 2] = [0x35, 0x30];
/// Five degrees, in steps.
const FIVE: f32 = 5.0 / STEP_DEGREES;

/// The engine at its 4 ms, fed a game frame every 17.
struct Loop {
    engine: Engine,
    board: Commands,
    start: Instant,
    ms: u64,
    end: f32,
    last: Command,
    /// The wheel's own reading: how often, ms, and in what steps.
    reads: (u64, f32),
    read: f32,
}

/// A good wheel's readings; an old one's (125 a second, 10 bits).
const READS: [(u64, f32); 2] = [(1, 0.005), (8, 0.2)];

impl Loop {
    fn new(byte: u8, strength: u8, min: u8, end: f32, reads: (u64, f32)) -> Loop {
        let engine = Engine::new(Tune { strength, min, invert: false });
        let board = told(&[0x73, byte]);
        Loop { engine, board, start: Instant::now(), ms: 0, end, last: Command::default(), reads, read: 0.0 }
    }

    /// A millisecond, the rim at `at` steps: the force playing.
    fn step(&mut self, at: f32) -> f32 {
        let now = self.start + Duration::from_millis(self.ms);
        if self.ms.is_multiple_of(self.reads.0) {
            self.read = (at / self.reads.1).round() * self.reads.1;
        }
        let at = self.read;
        if self.ms.is_multiple_of(17) {
            let wheel = Some(at * STEP_DEGREES);
            self.engine.frame(Frame {
                at: now,
                board: self.board,
                wheel,
                steps: self.end,
                driven: true,
                present: true,
            });
        }
        if self.ms.is_multiple_of(4) {
            self.last = self.engine.tick(now, Some(at / self.end));
        }
        self.ms += 1;
        self.last.push
    }

    /// Armed and faded in by a hand that ends holding the rim at `at`.
    fn armed(mut self, at: f32) -> Loop {
        for i in 0..1500 {
            // (Out and back 12 steps on the way: turned, it is armed.)
            let part = (i as f32 / 200.0).min(1.0);
            self.step(at * part + 12.0 * (part * std::f32::consts::PI).sin());
        }
        assert_eq!(self.last.state, State::On);
        self
    }

    fn acting(&self) -> bool {
        self.engine.guard.state() == swing::State::Acting
    }
}

/// T13: thirty seconds each. The guard halves nothing and the runaway stop
/// stays out; how often the test's brake was on is printed.
#[test]
fn t13_a_weaving_hand_keeps_the_force() {
    let (mut runs, mut tested, mut tests, mut longest, mut strongest) = (0, 0, 0, 0, 0.0f32);
    for byte in SPRINGS {
        for strength in [30, 50, 60] {
            for min in [0, 8, 15] {
                for degrees in [10.0f32, 45.0, 90.0] {
                    for hz in [0.5f32, 1.0, 2.0, 3.0] {
                        for (end, reads) in [(FAR, READS[0]), (NEAR, READS[0]), (FAR, READS[1])] {
                            let mut l = Loop::new(byte, strength, min, end, reads).armed(0.0);
                            let (mut on, wide) = (0, degrees / STEP_DEGREES);
                            for ms in 0..30_000 {
                                let turn = (ms as f32 / 1000.0 * hz * std::f32::consts::TAU).sin();
                                l.step(turn * wide);
                                let what = format!("{byte:02x} {strength} {min} {degrees} {hz} {end}: {ms}");
                                assert_eq!((l.engine.guard.acted, l.last.state), (0, State::On), "{what}");
                                on += u32::from(l.engine.guard.state() == swing::State::Testing);
                                strongest = strongest.max(l.engine.guard.braking().abs() / f32::from(strength) * 100.0);
                            }
                            runs += 1;
                            tests += l.engine.guard.tested;
                            tested += u32::from(l.engine.guard.tested > 0);
                            longest = longest.max(on);
                        }
                    }
                }
            }
        }
    }
    println!(
        "T13: {runs} weaves of 30 s, no action; {tests} tests in {tested} of them, at most {longest} ms of one, \
         brake to {strongest:.2} of the strength"
    );
}

/// The same with a hand that gives way: a spring to where it means to go, from
/// a finger's worth to a firm grip.
#[test]
fn t13_a_soft_hand_is_not_taken_for_none() {
    println!("T13, a hand that gives way: Nm for each radian, weaves of 30 s, tests, actions, time at half force");
    for stiff in [2.0f32, 5.0, 10.0, 20.0, 40.0] {
        let (mut runs, mut tests, mut acts, mut acting) = (0usize, 0, 0, 0u32);
        for byte in SPRINGS {
            for (inertia, friction) in [(0.02, 0.02), (0.04, 0.05), (0.04, 0.12)] {
                for degrees in [10.0f32, 45.0, 90.0] {
                    for hz in [0.5f32, 1.0, 2.0, 3.0] {
                        let mut l = Loop::new(byte, 50, 8, FAR, READS[runs % 2]).armed(0.0);
                        let mut rim = Rim::new(inertia, friction, 30, 0.0);
                        // Of the motor's 2.2 Nm, for each step; its damping with it.
                        let k = stiff * STEP_DEGREES.to_radians() / 2.2;
                        let d = 2.0 * (stiff * inertia).sqrt() * STEP_DEGREES.to_radians() / 2.2;
                        for ms in 0..30_000 {
                            let (turn, way) = (ms as f32 / 1000.0 * hz * std::f32::consts::TAU).sin_cos();
                            let wide = degrees / STEP_DEGREES;
                            let speed = way * wide * hz * std::f32::consts::TAU;
                            rim.hand = k * (turn * wide - rim.at) + d * (speed - rim.speed);
                            rim.step(l.step(rim.at));
                            acting += u32::from(l.acting());
                        }
                        (runs, tests, acts) = (runs + 1, tests + l.engine.guard.tested, acts + l.engine.guard.acted);
                    }
                }
            }
        }
        let part = f64::from(acting) / (runs as f64 * 30_000.0) * 100.0;
        println!("  {stiff:>4} Nm/rad: {runs} weaves, {tests} tests, {acts} actions, {part:.2}% of the time");
        assert_eq!(acts, 0, "{stiff}");
    }
}

/// Hands that wander: turns of 10 to 100 steps, each 0.2 to 1.2 s, some with a
/// hold. Printed. The guard may be wrong once in ten minutes, for a moment;
/// that the wheel swings by itself it seldom goes on believing.
#[test]
fn t13_a_wandering_hand_is_seldom_taken_for_none() {
    let (mut acting, mut tests, mut acts, mut lasting, mut minutes) = (0u32, 0, 0, 0, 0.0f32);
    for seed in 1..=240u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut any = |from: f32, to: f32| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            from + (to - from) * ((x >> 40) as f32 / (1u64 << 24) as f32)
        };
        let i = seed as usize;
        let mut l = Loop::new(SPRINGS[i / 2 % 2], 50, [8, 15][i % 2], FAR, READS[i / 4 % 2]).armed(0.0);
        let (mut at, mut side, mut ms) = (0.0f32, 1.0f32, 0);
        while ms < 60_000 {
            let (to, half) = (side * any(10.0, 100.0), any(200.0, 1200.0) as u32);
            let hold = if any(0.0, 1.0) < 0.15 { any(200.0, 3000.0) as u32 } else { 0 };
            for i in 0..half + hold {
                let part = (i as f32 / half as f32).min(1.0);
                l.step(at + (to - at) * (1.0 - (part * std::f32::consts::PI).cos()) / 2.0);
                acting += u32::from(l.acting());
            }
            (at, side, ms) = (to, -side, ms + half + hold);
        }
        minutes += ms as f32 / 60_000.0;
        (tests, acts) = (tests + l.engine.guard.tested, acts + l.engine.guard.acted);
        lasting += u32::from(l.engine.guard.swings());
    }
    println!(
        "T13, wandering: {minutes:.0} minutes, {tests} tests, {acts} actions, {acting} ms at half force, {lasting} lasting"
    );
    assert!(acts as f32 <= minutes / 10.0 && lasting as f32 <= minutes / 60.0, "{acts}, {lasting}");
}

/// T13's other half: a hand that takes the wheel to its end, however fast,
/// and holds it there.
#[test]
fn t13_a_hand_at_full_lock_is_not_a_runaway() {
    for byte in SPRINGS {
        for strength in [25, 50, 60] {
            for end in [FAR, NEAR] {
                for (ms, slows) in [(150, false), (400, false), (1000, false), (400, true), (1000, true)] {
                    let mut l = Loop::new(byte, strength, 15, end, READS[0]).armed(0.0);
                    for lap in 0..4 {
                        let side = if lap % 2 == 0 { end } else { -end };
                        for i in 0..ms + 5000 {
                            let part = (i as f32 / ms as f32).min(1.0);
                            let part = if slows { (part * std::f32::consts::FRAC_PI_2).sin() } else { part };
                            l.step(side * part);
                            assert_eq!(l.last.state, State::On, "{byte:02x} {strength} {end} {ms} {slows}");
                        }
                        for i in 0..500 {
                            l.step(side * (1.0 - i as f32 / 500.0));
                        }
                    }
                    assert_eq!(l.engine.guard.acted, 0);
                }
            }
        }
    }
}

/// Nor a hand that wobbles there while it holds.
#[test]
fn t13_a_wobbling_hand_at_full_lock_is_not_a_runaway() {
    for byte in SPRINGS {
        for end in [FAR, NEAR] {
            for wide in [0.3f32, 0.6, 1.0, 2.0] {
                for hz in [0.5f32, 1.0, 2.0, 3.0, 5.0] {
                    let mut l = Loop::new(byte, 50, 15, end, READS[0]).armed(0.0);
                    for ms in 0..20_000 {
                        let wobble = wide * (1.0 + (ms as f32 / 1000.0 * hz * std::f32::consts::TAU).sin());
                        l.step(end * (ms as f32 / 400.0).min(1.0) - wobble);
                        assert_eq!(l.last.state, State::On, "{byte:02x} {end} {wide} {hz}: {ms}");
                    }
                }
            }
        }
    }
}

/// Nor a hand that holds still there, eases off a little and takes it up again,
/// whenever that falls.
#[test]
fn t13_a_hand_easing_off_full_lock_is_not_a_runaway() {
    let (mut runs, mut rests, mut wrong) = (0, 0, Vec::new());
    for end in [NEAR, FAR] {
        for still in (700..1700).step_by(20) {
            for depth in [1.0f32, 1.5, 2.0, 3.0, 5.0, 10.0] {
                for ms in [60, 100, 200, 300] {
                    for stay in [0, 100, 300] {
                        let mut l = Loop::new(0x35, 50, 15, end, READS[0]).armed(0.0);
                        let mut rested = false;
                        for t in 0..300 + still + 2 * ms + stay + 1500 {
                            let eased = t - 300 - still;
                            let at = match eased {
                                e if e < 0 => end * (t as f32 / 300.0).min(1.0),
                                e if e < ms => end - depth * e as f32 / ms as f32,
                                e if e < ms + stay => end - depth,
                                e => (end - depth + depth * (e - ms - stay) as f32 / ms as f32).min(end),
                            };
                            l.step(at);
                            rested |= l.engine.runaway.rests();
                        }
                        runs += 1;
                        if l.last.state == State::Stopped(Cause::Runaway) {
                            wrong.push((end, still, depth, ms, stay));
                        }
                        rests += u32::from(rested);
                    }
                }
            }
        }
    }
    println!("T13, easing off full lock: {runs} runs, {} taken for a runaway, {rests} rests", wrong.len());
    assert!(wrong.is_empty(), "{:?}", &wrong[..wrong.len().min(20)]);
}

/// Whether the wheel would swing on for good without the guard: 45 degrees
/// off, over 5 still after four seconds.
fn hunts(byte: u8, strength: u8, min: u8, rim: &mut Rim) -> bool {
    let (c, strength) = (told(&[0x73, byte]), f32::from(strength) / 100.0);
    let way = Way { strength, floor: floor(f32::from(min) / 100.0, strength), damping: DAMPING / 2.0, share: 1.0 };
    let (mut feel, mut sent, mut most) = (Feel::default(), 0.0, (0.0f32, 0.0f32));
    for ms in 0..6000 {
        if ms % 4 == 0 {
            feel.follow(rim.at, 0.004);
            sent = slew(sent, feel.force(&c, 0.004, way), 0.032);
        }
        rim.step(sent);
        if ms >= 4000 {
            most = (most.0.min(rim.at), most.1.max(rim.at));
        }
    }
    // (From one side to the other: one that rests off the centre does not.)
    most.0 < -FIVE && most.1 > FIVE
}

/// T14: with half our damping, a rim that swings on for good is ended: the
/// guard acts within 2.5 s of the first swing, and 1.5 s later no swing
/// reaches 5 degrees. Or the test's brake has ended it already. (At 30%, less
/// than the specification asks for, the heaviest rim is still slowly on its
/// way in: 7 degrees there.)
#[test]
fn t14_a_wheel_that_swings_by_itself_is_stilled() {
    let (mut rims, mut swinging, mut braked, mut latest, mut missed) = (0, 0, 0, 0, Vec::new());
    for byte in SPRINGS {
        for strength in [30, 50, 60] {
            for min in [0, 8, 15] {
                for inertia in [0.02, 0.04, 0.08] {
                    for friction in [0.0, 0.02, 0.05] {
                        for (late, reads) in [10, 30, 60].into_iter().flat_map(|l| READS.map(|r| (l, r))) {
                            rims += 1;
                            let off = 45.0 / STEP_DEGREES;
                            let rim = || Rim::new(inertia, friction, late, off);
                            if !hunts(byte, strength, min, &mut rim()) {
                                continue;
                            }
                            swinging += 1;
                            let mut l = Loop::new(byte, strength, min, FAR, reads);
                            l.engine.damping = Some(DAMPING / 2.0);
                            let (mut l, mut rim) = (l.armed(off), rim());
                            let (mut path, mut first, mut acted) = (Vec::new(), None, None);
                            for ms in 0..8000usize {
                                rim.step(l.step(rim.at));
                                path.push(rim.at);
                                if first.is_none() && rim.at < -FIVE && rim.speed > 0.0 {
                                    first = Some(ms);
                                }
                                if acted.is_none() && l.acting() {
                                    acted = Some(ms);
                                }
                            }
                            // (A turn: the rim's furthest out on a side.)
                            let turns = |from: usize| {
                                let p = &path[from..];
                                let turn = |i: &usize| (p[*i] - p[i - 10]) * (p[i + 10] - p[*i]) < 0.0;
                                (10..p.len() - 10).filter(turn).map(|i| p[i].abs()).fold(0.0, f32::max)
                            };
                            let from = acted.or(first).expect("it swings");
                            let after = turns((from + 1500).min(7900));
                            let took = acted.zip(first).map(|(a, f)| a.saturating_sub(f));
                            latest = latest.max(took.unwrap_or(0));
                            braked += u32::from(took.is_none());
                            let most = if strength < 50 { 7.0 / STEP_DEGREES } else { FIVE };
                            if took.is_some_and(|t| t > 2500) || after >= most {
                                missed.push(format!(
                                    "{byte:02x} strength {strength} floor {min} J {inertia} friction {friction} \
                                     late {late} reads {reads:?}: acted after {took:?} ms, then {after:?} steps"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "T14: {rims} rims, {swinging} swing on alone, {braked} ended by the test's brake, {} missed, latest {latest} ms",
        missed.len()
    );
    missed.iter().for_each(|m| println!("  {m}"));
    assert!(missed.is_empty());
}

/// T15: the motor turns the wrong way though the test was passed: nothing
/// within 2 s of the rim reaching its end, and nothing after.
#[test]
fn t15_a_wheel_that_runs_away_is_stopped() {
    let (mut runs, mut rested, mut latest, mut missed) = (0, 0, 0, Vec::new());
    for byte in SPRINGS {
        for strength in [25, 30, 50, 60] {
            for min in [0, 8, 15] {
                for inertia in [0.02, 0.04, 0.08] {
                    for friction in [0.0, 0.05, 0.10, 0.15] {
                        for late in [10, 60] {
                            for (end, reads) in [(FAR, READS[0]), (NEAR, READS[0]), (FAR, READS[1])] {
                                let mut l = Loop::new(byte, strength, min, end, reads).armed(15.0);
                                let mut rim = Rim::new(inertia, friction, late, 15.0);
                                (rim.reversed, rim.end) = (true, end);
                                let (mut there, mut off, mut again) = (None, None, false);
                                for ms in 0..12_000 {
                                    let force = l.step(rim.at);
                                    rim.step(force);
                                    if there.is_none() && rim.at.abs() >= end {
                                        there = Some(ms);
                                    }
                                    // (Off for good, or resting until a hand comes.)
                                    let stopped = l.last.state == State::Stopped(Cause::Runaway);
                                    if off.is_none() && (stopped || l.engine.runaway.rests()) {
                                        off = Some(ms);
                                        rested += u32::from(!stopped);
                                    }
                                    again |= off.is_some_and(|o| o + 5 < ms) && force != 0.0;
                                }
                                // (Friction can hold it short of the end.)
                                let Some(there) = there else { continue };
                                runs += 1;
                                let took = off.map(|o: usize| o - there);
                                latest = latest.max(took.unwrap_or(0));
                                if again || took.is_none_or(|t| t > 2000) {
                                    missed.push(format!(
                                        "{byte:02x} strength {strength} floor {min} J {inertia} friction {friction} \
                                         late {late} end {end} reads {reads:?}: {took:?}"
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("T15: {runs} runs to an end, {} missed, latest {latest} ms; {rested} only rest", missed.len());
    missed.iter().for_each(|m| println!("  {m}"));
    assert!(missed.is_empty());
}

/// The same from the start: let go as soon as it is armed, so that it runs
/// while the force fades in; and with a push that takes it to its end.
#[test]
fn t15_a_runaway_while_fading_in_or_after_a_push_is_stopped() {
    let (mut runs, mut latest) = (0, 0);
    for byte in SPRINGS {
        for strength in [25, 50, 60] {
            for (inertia, friction) in [(0.02, 0.0), (0.04, 0.0), (0.04, 0.05), (0.08, 0.0)] {
                for end in [NEAR, FAR] {
                    for pushed in [false, true] {
                        let mut l = Loop::new(byte, strength, 8, end, READS[0]);
                        let mut rim = Rim::new(inertia, friction, 30, 0.0);
                        (rim.reversed, rim.end) = (true, end);
                        let (mut there, mut off) = (None, None);
                        for ms in 0..15_000 {
                            if ms < 200 {
                                rim.at = ms as f32 / 20.0;
                            }
                            if pushed && ms == 1500 {
                                l.board.command(0x57);
                            }
                            if pushed && ms == 3000 {
                                l.board.command(byte);
                            }
                            rim.step(l.step(rim.at));
                            // (Its end under the centring, once that plays.)
                            if there.is_none() && rim.at.abs() >= end && !(pushed && ms < 3000) {
                                there = Some(ms);
                            }
                            let stopped = l.last.state == State::Stopped(Cause::Runaway);
                            if off.is_none() && (stopped || l.engine.runaway.rests()) {
                                off = Some(ms);
                            }
                        }
                        let (Some(there), Some(off)) = (there, off) else {
                            assert!(there.is_none(), "{byte:02x} {strength} {inertia} {friction} {end} {pushed}");
                            continue;
                        };
                        runs += 1;
                        latest = latest.max(off - there.min(off));
                        assert_eq!(l.last.push, 0.0);
                    }
                }
            }
        }
    }
    println!("T15, fading in or pushed there: {runs} runs, latest {latest} ms");
    assert!(runs > 40 && latest <= 2000, "{latest}");
}

/// The same wheels the right way round: never stopped.
#[test]
fn t15_the_right_way_round_it_never_stops() {
    for byte in SPRINGS {
        for strength in [25, 60] {
            for (inertia, friction) in [(0.02, 0.0), (0.08, 0.0), (0.04, 0.05), (0.04, 0.15)] {
                for (from, end) in [(100.0, NEAR), (110.0, FAR), (370.0, FAR), (-370.0, FAR)] {
                    let mut l = Loop::new(byte, strength, 15, end, READS[0]).armed(from);
                    let mut rim = Rim::new(inertia, friction, 30, from);
                    rim.end = end;
                    for _ in 0..12_000 {
                        rim.step(l.step(rim.at));
                        assert_eq!(l.last.state, State::On);
                    }
                }
            }
        }
    }
}
