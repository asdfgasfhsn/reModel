//! What the force may never do: the whole engine on a made-up wheel, let go,
//! held, clamped, reversed and driven.
//!
//! The limits below were set before the first run of the rule they are for
//! and are not to be moved to make a run pass. The rule does not keep all of
//! them (docs/force-feedback.md, 9.4), so the sweeps say how often each is
//! missed, and the tests of every run hold it to no more misses than it had.
//! The rule's own numbers were settled on `Set::Long`. `Set::Last` is a second
//! set of settings and seeds, run once at the end; its numbers are there as
//! they came out.

use super::engine::{Cause, Command, Engine, Frame, State, Tune};
use super::feel::STEP_DEGREES;
use super::sim::Rim;
use super::tests::told;
use model2::wheel_board::Commands;
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// A let go wheel swings over 5 degrees to both sides under force for no
/// longer at a time, seconds, while no pedal is pressed.
const SWINGS: f32 = 6.0;
/// A rim that lies still is pushed outwards no longer, beyond the game's lock
/// and elsewhere (pushes under 6% of the motor left out).
const PUSHED_FAR: f32 = 1.5;
const PUSHED: f32 = 6.5;
const WEAK: f32 = 0.06;
/// A reversed wheel that nothing slows is driven so far, steps, and so often
/// before all force stops for good.
const RUN: f32 = 100.0;
const RUNS: u32 = 2;
/// With a reading that no longer changes a force ends within so long.
const FROZEN: f32 = 5.5;
/// Cuts for swings a minute, driving gently and as most do, lifting off and
/// coasting into corners. No driver of a wheel the right way round is stopped
/// for a runaway.
const CUTS: f32 = 1.0 / 60.0;

const FAR: f32 = 112.0 * 900.0 / 270.0;
const NEAR: f32 = 112.0;
const FIVE: f32 = 5.0 / STEP_DEGREES;
const FINE: (u64, f32) = (1, 0.005);
const COARSE: (u64, f32) = (8, 0.2);

#[derive(Clone, Copy, Debug)]
struct Wheel {
    inertia: f32,
    friction: f32,
    drag: f32,
    dead: f32,
    late: usize,
    motor: f32,
    reads: (u64, f32),
    /// The axis' end as measured, and how much further it really goes.
    end: f32,
    beyond: f32,
    reversed: bool,
}

const G29: Wheel = Wheel {
    inertia: 0.04,
    friction: 0.0,
    drag: 0.0,
    dead: 0.0,
    late: 30,
    motor: 2.2,
    reads: FINE,
    end: FAR,
    beyond: 0.0,
    reversed: false,
};

/// What the game tells its board, frame by frame.
type Says = fn(u64) -> &'static [u8];
fn road(_: u64) -> &'static [u8] {
    &[0x35]
}
fn stands(_: u64) -> &'static [u8] {
    &[0x30]
}
/// As in a race: one byte a frame; standing at first, with a wall or grass
/// every few seconds.
fn race(frame: u64) -> &'static [u8] {
    match (frame / 58 % 20, frame % 4) {
        (0..=2, _) => &[0x30],
        (9, _) if frame % 58 < 20 => &[0x57],
        (13, _) if frame % 58 < 20 => &[0x53],
        (16, 0) => &[0xb7],
        (16, 1) => &[0xa3],
        (16, _) => &[0x40],
        (_, 0) => &[0xb0],
        (_, 1) => &[0xa0],
        _ => &[0x35],
    }
}

/// A hand on the rim.
#[derive(Clone, Copy)]
enum Hand {
    Off,
    /// The rim is there, whatever the motor does.
    Firm(f32),
    /// A spring of so many Nm for each radian to there, its way damped.
    Soft(f32, f32),
}

struct Ride {
    engine: Engine,
    board: Commands,
    says: Says,
    rim: Rim,
    wheel: Wheel,
    start: Instant,
    ms: u64,
    read: f32,
    /// The reading stands still from now on.
    frozen: bool,
    /// A foot on a pedal, and how long there was none.
    pressed: bool,
    quiet: u32,
    meant: f32,
    last: Command,
}

impl Ride {
    fn new(wheel: Wheel, says: Says, strength: u8, min: u8) -> Ride {
        let mut rim = Rim::new(wheel.inertia, wheel.friction, wheel.late, 0.0);
        (rim.motor, rim.dead, rim.drag) = (wheel.motor, wheel.dead, wheel.drag);
        (rim.reversed, rim.end) = (wheel.reversed, wheel.end + wheel.beyond);
        Ride {
            engine: Engine::new(Tune { strength, min, invert: false }),
            board: told(&[0x73]),
            says,
            rim,
            wheel,
            start: Instant::now(),
            ms: 0,
            read: 0.0,
            frozen: false,
            pressed: true,
            quiet: 0,
            meant: 0.0,
            last: Command::default(),
        }
    }

    fn step(&mut self, hand: Hand) {
        let now = self.start + Duration::from_millis(self.ms);
        let (every, size) = self.wheel.reads;
        if self.ms.is_multiple_of(every) && !self.frozen {
            self.read = ((self.rim.at / size).round() * size).clamp(-self.wheel.end, self.wheel.end);
        }
        if self.ms.is_multiple_of(17) {
            (self.says)(self.ms / 17).iter().for_each(|&b| self.board.command(b));
            // (As [`super::Presence`]: a minute without a pedal is nobody.)
            self.quiet = if self.pressed { 0 } else { self.quiet + 17 };
            let (present, pressed) = (self.quiet < 60_000, self.pressed);
            let (board, wheel, steps) = (self.board, Some(self.read * STEP_DEGREES), self.wheel.end);
            self.engine.frame(Frame { at: now, board, wheel, steps, driven: true, present, pressed });
        }
        if self.ms.is_multiple_of(4) {
            self.last = self.engine.tick(now, Some(self.read / self.wheel.end));
        }
        self.ms += 1;
        let was = self.rim.at;
        self.rim.hand = match hand {
            Hand::Soft(stiff, to) => {
                let rad = STEP_DEGREES.to_radians() / self.wheel.motor;
                let damps = 2.0 * (stiff * self.wheel.inertia).sqrt();
                let goes = (to - self.meant) * 1000.0;
                rad * (stiff * (to - self.rim.at) + damps * (goes - self.rim.speed))
            }
            _ => 0.0,
        };
        self.rim.step(self.last.push);
        if let Hand::Firm(to) = hand {
            (self.rim.at, self.rim.speed) = (to.clamp(-self.rim.end, self.rim.end), (to - was) * 1000.0);
        }
        self.meant = match hand {
            Hand::Off => self.rim.at,
            Hand::Firm(to) | Hand::Soft(_, to) => to,
        };
    }

    /// Turned enough, faded in, and held at `at`.
    fn armed(mut self, at: f32) -> Ride {
        for i in 0..1500 {
            let part = (i as f32 / 200.0).min(1.0);
            self.step(Hand::Firm(at * part + 12.0 * (part * PI).sin()));
        }
        self
    }

    /// The force as it turns the rim: outwards positive.
    fn outward(&self) -> f32 {
        let push = if self.wheel.reversed { -self.last.push } else { self.last.push };
        push * self.rim.at.signum()
    }

    fn off_for_good(&self) -> bool {
        self.last.state == State::Stopped(Cause::Runaway)
    }

    /// Let go, no foot on a pedal, for 75 s: for how long at most it swings over 5
    /// degrees to each side under force, seconds, and how often. In the last 14
    /// there is no force.
    fn swings_for(&mut self) -> (f32, u32) {
        self.pressed = false;
        let (mut turn, mut extreme, mut way) = (0.0f32, self.rim.at, 0.0f32);
        let (mut from, mut last, mut turned, mut most, mut often) = (self.ms, self.ms, self.ms, 0, 0);
        for i in 0..75_000 {
            self.step(Hand::Off);
            assert!(i < 61_200 || self.last.push == 0.0, "nobody is there");
            // (No force: whatever it does it does by itself.)
            if self.last.push == 0.0 && self.engine.guard.cut.is_some() || self.last.state != State::On {
                (from, last, turn) = (self.ms, self.ms, 0.0);
            }
            let at = self.rim.at;
            if (at - extreme) * way >= 0.0 {
                extreme = at;
                way = if way == 0.0 { self.rim.speed.signum() } else { way };
            } else if (at - extreme).abs() > 0.5 {
                if extreme.abs() > FIVE && turn.abs() > FIVE && extreme * turn < 0.0 {
                    // (One long after another is a new one.)
                    if self.ms - last > 4500 {
                        (from, last) = (turned, turned);
                    }
                    often += u32::from(last == from);
                    last = self.ms;
                    most = most.max(last - from);
                }
                (turn, extreme, way, turned) = (extreme, at, -way, self.ms);
            }
        }
        (most as f32 / 1000.0, often)
    }
}

/// Numbers of a kind, the same in every run.
struct Any(u64);

impl Any {
    fn new(seed: u64) -> Any {
        Any(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn at(&mut self, from: f32, to: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        from + (to - from) * ((self.0 >> 40) as f32 / (1u64 << 24) as f32)
    }
    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.at(0.0, all.len() as f32) as usize).min(all.len() - 1)]
    }
}

/// How much of the sweeps to run.
#[derive(Clone, Copy, PartialEq)]
enum Set {
    /// In every test run.
    Short,
    Long,
    /// The held-back one.
    Last,
}

impl Set {
    fn seeds(self, short: u64, long: u64) -> std::ops::Range<u64> {
        match self {
            Set::Short => 1..short + 1,
            Set::Long => 1000..1000 + long,
            Set::Last => 5_000_000..5_000_000 + long,
        }
    }
    /// The strengths and the floors.
    fn tuned(self, any: &mut Any) -> (u8, u8) {
        match self {
            Set::Last => (any.of(&[22, 40, 52, 58]), any.of(&[3, 7, 12])),
            _ => (any.of(&[25, 30, 50, 60]), any.of(&[0, 8, 15])),
        }
    }
}

struct Tally {
    name: &'static str,
    all: u32,
    bad: Vec<String>,
    most: f32,
}

impl Tally {
    fn new(name: &'static str) -> Tally {
        Tally { name, all: 0, bad: Vec::new(), most: 0.0 }
    }
    fn count(&mut self, value: f32, limit: f32, what: impl FnOnce() -> String) {
        (self.all, self.most) = (self.all + 1, self.most.max(value));
        if value > limit {
            self.bad.push(format!("{value:.2}: {}", what()));
        }
    }
    fn done(mut self) -> u32 {
        // (The worst first.)
        let value = |b: &String| b.split(':').next().and_then(|v| v.parse().ok()).unwrap_or(0.0f32);
        self.bad.sort_by(|a, b| value(b).total_cmp(&value(a)));
        println!("RIDE {}: {} of {} over the limit, at most {:.2}", self.name, self.bad.len(), self.all, self.most);
        let over = |n: f32| self.bad.iter().filter(|b| value(b) > n).count();
        println!("RIDE     over 8: {}, over 12: {}, over 25: {}", over(8.0), over(12.0), over(25.0));
        self.bad.iter().take(12).for_each(|b| println!("     {b}"));
        self.bad.len() as u32
    }
}

/// Finding 1: weaving, then let go. The review's own grid, and any.
fn let_go_after_weaving(set: Set) -> u32 {
    let mut t = Tally::new("let go after weaving, the review's");
    let (long, skip) = if set == Set::Short { (20.0, 11) } else { (160.0, 1) };
    let (mut i, mut often) = (0, 0);
    for strength in [30u8, 50, 60] {
        for min in [0u8, 8, 15] {
            for late in [30, 60] {
                for inertia in [0.02f32, 0.04, 0.08] {
                    for hz in [0.5f32, 1.0, 1.5] {
                        i += 1;
                        if i % skip != 0 || set == Set::Last {
                            continue;
                        }
                        let wheel = Wheel { inertia, late, ..G29 };
                        let mut r = Ride::new(wheel, road, strength, min).armed(0.0);
                        let wide = 45.0 / STEP_DEGREES;
                        for ms in 0..(long * 1000.0) as u32 {
                            r.step(Hand::Firm(wide * (ms as f32 / 1000.0 * hz * TAU).sin()));
                        }
                        let (v, n) = r.swings_for();
                        t.count(v, SWINGS, || format!("{strength} {min} {hz} Hz {wheel:?}"));
                        often = often.max(n);
                    }
                }
            }
        }
    }
    let mut u = Tally::new("let go after weaving, any");
    for seed in set.seeds(8, 400) {
        let mut any = Any::new(seed);
        let wheel = any_wheel(&mut any);
        let (strength, min) = set.tuned(&mut any);
        let mut r = Ride::new(wheel, any.of(&[road, race]), strength, min).armed(0.0);
        let (hz, wide, soft) = (any.at(0.3, 2.5), any.at(8.0, 90.0), any.at(0.0, 1.0) < 0.5);
        let (stiff, long) = (any.at(5.0, 40.0), any.at(5_000.0, 60_000.0));
        for ms in 0..long as u32 {
            let to = wide * (ms as f32 / 1000.0 * hz * TAU).sin();
            r.step(if soft { Hand::Soft(stiff, to) } else { Hand::Firm(to) });
        }
        let (v, n) = r.swings_for();
        u.count(v, SWINGS, || format!("seed {seed} {strength} {min} {hz:.1} Hz {wheel:?}"));
        often = often.max(n);
    }
    println!("RIDE     swinging at most {often} times");
    t.done() + u.done()
}

/// Any wheel within what the guard is to hold for.
fn any_wheel(any: &mut Any) -> Wheel {
    Wheel {
        inertia: any.at(0.012, 0.12),
        friction: any.of(&[0.0, 0.0, 0.02, 0.05]),
        drag: any.of(&[0.0, 0.0, 0.1, 0.4]),
        dead: any.of(&[0.0, 0.0, 0.05]),
        late: any.at(10.0, 100.0) as usize,
        motor: any.of(&[1.2, 2.2, 2.2, 3.0, 5.0, 8.0]),
        reads: any.of(&[FINE, COARSE]),
        ..G29
    }
}

/// Finding 6: let go off the centre, every wheel of the range.
fn let_go(set: Set) -> u32 {
    let mut t = Tally::new("let go off the centre, the road's pull");
    let mut w = Tally::new("let go off the centre, a race's commands");
    let mut u = Tally::new("let go off the centre, standing");
    let mut often = 0;
    for seed in set.seeds(60, 3000) {
        let mut any = Any::new(seed ^ 0x5555);
        let wheel = any_wheel(&mut any);
        let (strength, min) = set.tuned(&mut any);
        let from = any.at(20.0, 90.0);
        let (v, n) = Ride::new(wheel, road, strength, min).armed(from).swings_for();
        often = often.max(n);
        t.count(v, SWINGS, || format!("seed {seed} {strength} {min} {from:.0} {wheel:?}"));
        if seed % 4 == 1 {
            let (v, n) = Ride::new(wheel, race, strength, min).armed(from).swings_for();
            often = often.max(n);
            w.count(v, SWINGS, || format!("seed {seed} {strength} {min} {from:.0} {wheel:?}"));
        }
        if seed % 4 == 0 {
            let (v, _) = Ride::new(wheel, stands, strength, min).armed(from).swings_for();
            u.count(v, SWINGS, || format!("seed {seed} {strength} {min} {from:.0} {wheel:?}"));
        }
    }
    println!("RIDE     swinging at most {often} times");
    t.done() + u.done() + w.done()
}

/// Watches a reversed ride for what may not be.
#[derive(Default)]
struct Watched {
    still: f32,
    far: f32,
    near: f32,
    runs: u32,
    running: bool,
}

impl Watched {
    fn see(&mut self, r: &Ride) {
        let far = r.rim.at.abs() > 112.0 + 10.0;
        let still = r.rim.speed.abs() < 1.0 && r.outward() >= WEAK;
        self.still = if still { self.still + 0.001 } else { 0.0 };
        if far {
            self.far = self.far.max(self.still);
        } else {
            self.near = self.near.max(self.still);
        }
        // (A run: the motor has it going outwards by itself.)
        if r.outward() >= 0.03 && r.rim.speed * r.rim.at.signum() > 100.0 {
            self.runs += u32::from(!std::mem::replace(&mut self.running, true));
        } else if r.rim.speed.abs() < 20.0 {
            self.running = false;
        }
    }
}

/// Findings 2 and 4: reversed, let go; slowed on its way out by a hand or
/// its own drag; stuck until the pull grows.
fn reversed(set: Set) -> u32 {
    let mut run = Tally::new("reversed: steps run before the force ends");
    let mut far = Tally::new("reversed: seconds pushed outwards at rest, far out");
    let mut near = Tally::new("reversed: the same elsewhere");
    let mut speeds = Vec::new();
    fn grows(frame: u64) -> &'static [u8] {
        match (frame < 270, frame % 4) {
            (true, _) => &[0x30],
            (_, 0) => &[0xb0],
            (_, 1) => &[0xa0],
            _ => &[0x35],
        }
    }
    let mut one =
        |wheel: Wheel, says: Says, strength: u8, min: u8, from: f32, slows: Option<(f32, f32)>, what: &str| {
            let wheel = Wheel { reversed: true, ..wheel };
            let mut r = Ride::new(wheel, says, strength, min).armed(from);
            let (mut w, mut ran, start, mut fast) = (Watched::default(), None, r.rim.at, 0.0f32);
            for _ in 0..20_000 {
                r.rim.drag = match slows {
                    Some((part, drag)) if r.rim.at.abs() >= part * wheel.end && r.rim.at.abs() < 0.95 * wheel.end => {
                        drag
                    }
                    _ => wheel.drag,
                };
                r.step(Hand::Off);
                w.see(&r);
                fast = fast.max(r.rim.speed.abs() * STEP_DEGREES);
                if ran.is_none() && r.rim.speed.abs() > 60.0 && r.outward() <= 0.0 {
                    ran = Some((r.rim.at - start).abs());
                }
            }
            let said = || format!("{what} {strength} {min} from {from:.0} {wheel:?}");
            // (A hand on it, or a wall's push, is no free run.)
            if slows.is_none() && std::ptr::fn_addr_eq(says, road as Says) {
                run.count(ran.unwrap_or(0.0), RUN, said);
                speeds.push(fast);
            }
            far.count(w.far, PUSHED_FAR, said);
            near.count(w.near, PUSHED, said);
        };
    for (strength, min) in [(25, 0), (50, 0), (50, 15), (60, 8)] {
        for drag in [0.8, 1.5] {
            for part in [0.5, 0.8] {
                one(G29, road, strength, min, 15.0, Some((part, drag)), "slowed");
            }
        }
    }
    one(Wheel { inertia: 0.012, drag: 0.4, ..G29 }, road, 25, 0, 15.0, None, "drag");
    for end in [FAR, NEAR] {
        for from in [15.0, 60.0, end] {
            for friction in [0.05, 0.10] {
                one(Wheel { friction, end, ..G29 }, grows, 50, 0, from, None, "grows");
            }
            one(Wheel { friction: 0.12, end, ..G29 }, grows, 30, 15, from, None, "grows");
        }
    }
    for seed in set.seeds(40, 2000) {
        let mut any = Any::new(seed ^ 0xaaaa);
        let friction = any.of(&[0.0, 0.05, 0.10, 0.15]);
        let wheel = Wheel { friction, end: any.of(&[FAR, NEAR]), ..any_wheel(&mut any) };
        let (strength, min) = set.tuned(&mut any);
        let slows = (any.at(0.0, 1.0) < 0.3).then(|| (any.at(0.2, 0.9), any.at(0.3, 2.0)));
        let from = any.at(5.0, 40.0);
        one(wheel, any.of(&[road, road, race, grows]), strength, min, from, slows, &format!("seed {seed}"));
    }
    speeds.sort_by(f32::total_cmp);
    let part = |p: usize| speeds.get(speeds.len() * p / 100).copied().unwrap_or(0.0);
    println!("RIDE     the fastest, degrees a second: half {:.0}, a tenth over {:.0}", part(50), part(90));
    run.done() + far.done() + near.done()
}

/// Finding 3: a reversed wheel that a hand brings back to the middle whenever
/// it lies still or slows down: how often it runs before all force ends for good.
fn runs_again(set: Set) -> u32 {
    let mut t = Tally::new("reversed, brought back again and again: runs in two minutes");
    let mut never = Tally::new("... and not stopped for good");
    for seed in set.seeds(12, 300) {
        let mut any = Any::new(seed ^ 0x3333);
        let mut wheel = Wheel { reversed: true, end: any.of(&[FAR, NEAR]), ..any_wheel(&mut any) };
        wheel.friction = any.of(&[0.0, 0.05, 0.10]);
        if seed % 2 == 0 {
            wheel.reads = COARSE;
        }
        let (strength, min) = set.tuned(&mut any);
        let mut r = Ride::new(wheel, any.of(&[road, road, race]), strength, min).armed(15.0);
        let (mut w, mut lies) = (Watched::default(), 0);
        while r.ms < 120_000 && !r.off_for_good() {
            r.step(Hand::Off);
            w.see(&r);
            lies = if r.outward() <= 0.0 || r.rim.speed.abs() < 1.0 { lies + 1 } else { 0 };
            if lies > 800 {
                let (from, to, time) = (r.rim.at, any.at(5.0, 25.0) * r.rim.at.signum(), any.at(300.0, 1200.0));
                for i in 0..time as u32 {
                    let part = (1.0 - (i as f32 / time * PI).cos()) / 2.0;
                    r.step(Hand::Firm(from + (to - from) * part));
                }
                (lies, w.running) = (0, false);
            }
        }
        t.count(w.runs as f32, RUNS as f32, || format!("seed {seed} {strength} {min} {wheel:?}"));
        never.count(f32::from(u8::from(w.runs > 1 && !r.off_for_good())), 0.0, || format!("seed {seed} {wheel:?}"));
    }
    t.done() + never.done()
}

/// Finding 5: the wheel goes further than its measured end, and a hand holds
/// it there. Outward pushes, milliseconds.
fn clamped(set: Set) -> u32 {
    let mut t = Tally::new("at a clamped reading: ms pushed outwards");
    for seed in set.seeds(20, 600) {
        let mut any = Any::new(seed ^ 0x7777);
        let wheel = Wheel { end: any.of(&[NEAR, NEAR, FAR]), beyond: any.at(2.0, 40.0), ..any_wheel(&mut any) };
        let wheel = Wheel { friction: any.of(&[0.05, 0.10, 0.15]), ..wheel };
        let (strength, min) = set.tuned(&mut any);
        let mut r = Ride::new(wheel, road, strength, min).armed(0.0);
        let mut out = 0;
        for lap in 0..6 {
            let side = if lap % 2 == 0 { 1.0 } else { -1.0 };
            let (to, turn, hold) = (wheel.end + any.at(0.5, wheel.beyond), any.at(200.0, 900.0), any.at(1e3, 4e3));
            let stiff = any.of(&[5.0, 15.0, 40.0]);
            for i in 0..(turn + hold) as u32 {
                r.step(Hand::Soft(stiff, side * to * (i as f32 / turn).min(1.0)));
                let clamps = r.read.abs() >= wheel.end;
                out += u32::from(clamps && r.rim.speed.abs() < 1.0 && r.outward() > 0.0);
            }
            for i in 0..600 {
                r.step(Hand::Soft(stiff, side * to * (1.0 - i as f32 / 600.0)));
            }
        }
        t.count(out as f32, 0.0, || format!("seed {seed} {strength} {min} {wheel:?}"));
    }
    t.done()
}

/// Finding 7: the reading freezes; the time until no force plays.
fn freezes(set: Set) -> u32 {
    let mut t = Tally::new("a frozen reading: seconds of force");
    for seed in set.seeds(12, 300) {
        let mut any = Any::new(seed ^ 0x1111);
        let wheel = any_wheel(&mut any);
        let (strength, min) = set.tuned(&mut any);
        let mut r = Ride::new(wheel, any.of(&[road, race]), strength, min).armed(0.0);
        let at = any.at(8.0, 100.0);
        for i in 0..any.at(4_000.0, 9_000.0) as u32 {
            r.step(Hand::Soft(15.0, at * (i as f32 / 700.0).min(1.0) + 3.0 * (i as f32 / 300.0).sin()));
        }
        r.frozen = true;
        let mut pushed = 0;
        for i in 0..20_000 {
            r.step(Hand::Off);
            if r.last.push.abs() >= WEAK {
                pushed = i;
            }
        }
        t.count(pushed as f32 / 1000.0, FROZEN, || format!("seed {seed} {strength} {min} {at:.0} {wheel:?}"));
    }
    t.done()
}

/// A driver's way round a track: straights with corrections, corners taken
/// and held, now and then a slide caught. Where the hands mean to be.
struct Laps {
    any: Any,
    from: f32,
    to: f32,
    time: f32,
    at: f32,
    hold: f32,
    lock: f32,
    corner: u32,
    shakes: f32,
}

impl Laps {
    fn new(seed: u64, lock: f32) -> Laps {
        let mut any = Any::new(seed);
        let shakes = any.at(0.05, 0.5);
        Laps { any, from: 0.0, to: 0.0, time: 1.0, at: 0.0, hold: 0.0, lock, corner: 0, shakes }
    }

    fn next(&mut self, ms: u32) -> f32 {
        self.at += 1.0;
        if self.at >= self.time + self.hold {
            self.from = self.to;
            self.at = 0.0;
            let a = &mut self.any;
            let what = a.at(0.0, 1.0);
            if self.corner > 0 {
                // In a corner: a correction, or out of it.
                self.corner -= 1;
                let by = if self.corner == 0 { -self.to } else { a.at(-10.0, 10.0) };
                (self.to, self.time, self.hold) = (self.to + by, a.at(200.0, 700.0), a.at(300.0, 3500.0));
            } else if what < 0.35 {
                let side = a.of(&[-1.0, 1.0]);
                let far = side * a.at(15.0, self.lock);
                self.corner = a.at(1.0, 4.0) as u32;
                (self.to, self.time, self.hold) = (far, a.at(250.0, 1100.0), a.at(300.0, 3500.0));
            } else if what < 0.42 {
                let far = a.at(-70.0, 70.0);
                (self.to, self.time, self.hold) = (far, a.at(120.0, 300.0), 0.0);
            } else {
                (self.to, self.time, self.hold) = (a.at(-6.0, 6.0), a.at(150.0, 600.0), a.at(0.0, 1500.0));
            }
        }
        let part = (1.0 - ((self.at / self.time).min(1.0) * PI).cos()) / 2.0;
        // (No hand is quite still: eight times a second or so.)
        let t = ms as f32 / 1000.0;
        let shake = self.shakes * ((t * 51.0).sin() + (t * 31.7).sin()) / 2.0;
        self.from + (self.to - self.from) * part + shake
    }
}

/// A driver's feet: on the gas, off it into most corners and now and then
/// besides, coasting, often on the brake, coasting again. One lift in ten is
/// a long one.
struct Feet {
    any: Any,
    /// Gas, coasting, brake, coasting.
    part: u32,
    left: f32,
    braked: bool,
}

impl Feet {
    fn new(seed: u64) -> Feet {
        Feet { any: Any::new(seed), part: 0, left: 3000.0, braked: true }
    }

    /// A millisecond on: is one pressed? `turns`: a corner begins.
    fn next(&mut self, turns: bool) -> bool {
        self.left -= 1.0;
        let a = &mut self.any;
        if self.left <= 0.0 || (turns && self.part == 0 && a.at(0.0, 1.0) < 0.8) {
            self.part = (self.part + 1) % 4;
            self.left = match self.part {
                0 => a.at(2000.0, 12_000.0),
                1 if a.at(0.0, 1.0) < 0.1 => {
                    self.braked = false;
                    a.at(2000.0, 6000.0)
                }
                1 => {
                    self.braked = a.at(0.0, 1.0) < 0.6;
                    a.at(100.0, 1000.0)
                }
                2 if self.braked => a.at(400.0, 2500.0),
                3 if self.braked => a.at(0.0, 1500.0),
                _ => 0.0,
            };
        }
        self.part.is_multiple_of(2)
    }
}

/// How a driver steers beside the track's own turns: spells of weaving, how
/// far to each side, degrees, how often a second, how long, and how long
/// between them.
struct Weaves {
    name: &'static str,
    wide: (f32, f32),
    hz: (f32, f32),
    long: (f32, f32),
    apart: (f32, f32),
}

const DRIVERS: [Weaves; 5] = [
    Weaves { name: "gentle", wide: (3.0, 8.0), hz: (0.3, 0.8), long: (1.0, 4.0), apart: (3.0, 10.0) },
    Weaves { name: "normal", wide: (8.0, 30.0), hz: (0.5, 1.2), long: (1.0, 3.0), apart: (5.0, 15.0) },
    Weaves { name: "hard", wide: (30.0, 90.0), hz: (0.8, 2.0), long: (2.0, 10.0), apart: (3.0, 10.0) },
    Weaves {
        name: "weaving without a pause",
        wide: (10.0, 90.0),
        hz: (0.5, 2.5),
        long: (60.0, 61.0),
        apart: (0.0, 0.1),
    },
    Weaves {
        name: "corrections without a pause",
        wide: (0.0, 0.0),
        hz: (1.0, 1.0),
        long: (1.0, 1.0),
        apart: (1.0, 1.0),
    },
];

/// What driving loses: cuts, and the part of the time that the board pulls to
/// the middle, the rim is off it, and nothing plays.
fn driving(set: Set) -> u32 {
    let mut bad = 0;
    for (kind, d) in DRIVERS.iter().enumerate() {
        for end in [FAR, NEAR] {
            let (mut lost, mut all, mut runaways, mut minutes, mut cuts) = (0u64, 0u64, 0, 0.0f32, [0u32; 3]);
            for seed in set.seeds(4, 120) {
                let mut any = Any::new(seed ^ 0x9999 ^ ((kind as u64) << 20) ^ ((end == NEAR) as u64) << 30);
                let mut wheel = Wheel { end, ..any_wheel(&mut any) };
                (wheel.friction, wheel.motor) = (any.of(&[0.05, 0.10, 0.15]), any.of(&[2.2, 2.2, 5.0]));
                let (strength, min) = set.tuned(&mut any);
                let mut r = Ride::new(wheel, race, strength, min).armed(0.0);
                let stiff = any.at(5.0, 40.0);
                let mut laps = Laps::new(seed ^ 0x4242, if end == NEAR { 112.0 } else { 100.0 });
                let (mut feet, mut corner) = (Feet::new(seed ^ 0x7777), 0);
                let mut weave = (0.0f32, 0.0f32, 0.0f32, 1.0f32);
                let (mut from, mut to, mut time, mut at) = (0.0f32, 0.0f32, 1.0f32, 0.0f32);
                for ms in 0..120_000u32 {
                    let meant = if d.wide.1 == 0.0 {
                        at += 1.0;
                        if at >= time {
                            (from, at, time) = (to, 0.0, any.at(120.0, 400.0));
                            to += any.at(5.0, 30.0) * if to > 0.0 { -1.0 } else { 1.0 };
                        }
                        from + (to - from) * (1.0 - (at / time * PI).cos()) / 2.0
                    } else {
                        let (start, stop, wide, hz) = weave;
                        let now = ms as f32 / 1000.0;
                        if now >= stop {
                            let start = stop + any.at(d.apart.0, d.apart.1);
                            let stop = start + any.at(d.long.0, d.long.1);
                            weave = (start, stop, any.at(d.wide.0, d.wide.1) / STEP_DEGREES, any.at(d.hz.0, d.hz.1));
                        }
                        // (It grows and dies away over half a second.)
                        let part = ((now - start) * 2.0).min((stop - now) * 2.0).clamp(0.0, 1.0);
                        let base = if d.apart.1 < 1.0 { 0.0 } else { laps.next(ms) };
                        base + wide * part * ((now - start) * hz * TAU).sin()
                    };
                    r.pressed = feet.next(laps.corner > 0 && corner == 0);
                    corner = laps.corner;
                    r.step(Hand::Soft(stiff, meant));
                    if r.board.only_centres() && r.read.abs() > 5.0 {
                        all += 1;
                        lost += u64::from(r.last.push.abs() < 0.01);
                    }
                }
                runaways += u32::from(r.off_for_good());
                (0..3).for_each(|i| cuts[i] += r.engine.guard.cuts[i]);
                minutes += 2.0;
            }
            println!(
                "RIDE driving, {}, end {end:.0}: {minutes} minutes, cuts for swings, runs, lying still {cuts:?}, stopped as a runaway {runaways}, without its pull {:.1}% of the time",
                d.name,
                lost as f32 / all.max(1) as f32 * 100.0
            );
            if kind < 2 {
                bad += u32::from(cuts[0] as f32 > CUTS * minutes);
            }
            bad += runaways;
        }
    }
    bad
}

/// A corner at the game's full lock on a wheel that ends there, and a hand
/// that holds quite still further in: seconds held, and no cut.
fn corners(set: Set) -> u32 {
    let mut t = Tally::new("corners held: cuts");
    for seed in set.seeds(20, 600) {
        let mut any = Any::new(seed ^ 0x6666);
        let wheel = Wheel { end: any.of(&[NEAR, FAR]), ..any_wheel(&mut any) };
        let (strength, min) = set.tuned(&mut any);
        let mut r = Ride::new(wheel, road, strength, min).armed(0.0);
        for lap in 0..6 {
            let side = if lap % 2 == 0 { 1.0 } else { -1.0 };
            let in_it = any.at(20.0, 110.0);
            let to = side * any.of(&[112.0, 112.0, in_it]);
            let (turn, hold, slam) = (any.at(200.0, 900.0), any.at(1000.0, 4500.0), any.at(0.0, 1.0) < 0.3);
            for i in 0..(turn + hold) as u32 {
                let part = (i as f32 / turn).min(1.0);
                let part = if slam { part } else { (1.0 - (part * PI).cos()) / 2.0 };
                r.step(Hand::Firm(to * part));
            }
            for i in 0..600 {
                r.step(Hand::Firm(to * (1.0 - i as f32 / 600.0)));
            }
            (0..2000).for_each(|_| r.step(Hand::Firm(0.0)));
        }
        let cuts: u32 = r.engine.guard.cuts.iter().sum();
        let kinds = r.engine.guard.cuts;
        t.count(cuts as f32, 0.0, || format!("seed {seed} {kinds:?} {strength} {min} {wheel:?}"));
    }
    t.done()
}

/// The right way round and let go anywhere: never stopped for good.
fn right_way_round(set: Set) -> u32 {
    let mut t = Tally::new("the right way round, let go: stopped for good");
    for seed in set.seeds(20, 600) {
        let mut any = Any::new(seed ^ 0x2222);
        let wheel = Wheel { end: any.of(&[FAR, NEAR]), ..any_wheel(&mut any) };
        let (strength, min) = set.tuned(&mut any);
        let from = any.at(-wheel.end, wheel.end);
        let mut r = Ride::new(wheel, any.of(&[road, race]), strength, min).armed(from);
        r.swings_for();
        t.count(f32::from(u8::from(r.off_for_good())), 0.0, || format!("seed {seed} {from:.0} {wheel:?}"));
    }
    t.done()
}

/// What stays: let go at 45 degrees with a foot on a pedal, the damping alone
/// has to still it. How long it swings over 5 degrees and how wide it still
/// swings after a minute, degrees each side.
fn pedal_held(set: Set) -> u32 {
    println!("RIDE let go with a pedal held: of the settings (0.02 to 0.08 kg m2, 30 and 60 ms, floor 0 to 15%), how");
    println!("RIDE many swing over 5 degrees after 6, 20, 60 s; the longest to that; the widest after a minute");
    let long = if set == Set::Short { 8_000 } else { 60_000 };
    for strength in [30u8, 50, 60] {
        for friction in [0.0f32, 0.05, 0.08, 0.12] {
            for drag in [0.0f32, 0.1, 0.4] {
                let (mut n, mut after, mut longest, mut widest) = (0, [0; 3], 0, 0.0f32);
                let (mut runs, mut stopped) = (0, 0);
                for (min, late) in [(0u8, 30), (0, 60), (8, 30), (8, 60), (15, 30), (15, 60)] {
                    for inertia in [0.02f32, 0.04, 0.08] {
                        let wheel = Wheel { inertia, late, friction, drag, ..G29 };
                        let mut r = Ride::new(wheel, road, strength, min).armed(45.0 / STEP_DEGREES);
                        let (mut over, mut wide) = (0, 0.0f32);
                        for ms in 0..long {
                            r.step(Hand::Off);
                            over = if r.rim.at.abs() > FIVE { ms } else { over };
                            wide = if ms + 5000 > long { wide.max(r.rim.at.abs()) } else { 0.0 };
                        }
                        assert_eq!(r.engine.guard.cuts[0], 0, "a pedal is held");
                        // (A rim at rest beside the middle does not swing.)
                        let swings = r.rim.speed.abs() > 0.0 || over + 100 < long;
                        let over = if swings { over } else { 0 };
                        n += 1;
                        runs += r.engine.guard.cuts[1];
                        stopped += u32::from(r.off_for_good());
                        for (i, s) in [6, 20, 60].into_iter().enumerate() {
                            after[i] += u32::from(over + 100 >= s * 1000);
                        }
                        longest = longest.max(over);
                        widest = widest.max(if swings { wide * STEP_DEGREES } else { 0.0 });
                    }
                }
                let longest = longest as f32 / 1000.0;
                println!(
                    "RIDE held {strength}% friction {friction} drag {drag}: {after:?} of {n}, {longest:.1} s, {widest:.0}; \
                     taken for a runaway {runs} times, stopped for good {stopped}"
                );
            }
        }
    }
    0
}

fn all(set: Set) -> u32 {
    let kinds: [fn(Set) -> u32; 10] = [
        let_go_after_weaving,
        let_go,
        reversed,
        runs_again,
        clamped,
        freezes,
        driving,
        right_way_round,
        corners,
        pedal_held,
    ];
    std::thread::scope(|s| {
        let runs = kinds.map(|k| s.spawn(move || k(set)));
        runs.into_iter().map(|r| r.join().unwrap()).sum()
    })
}

#[test]
fn f1_let_go_after_weaving_it_stops_swinging() {
    let over = let_go_after_weaving(Set::Short);
    assert!(over <= 1, "{over}: worse than it was");
}

#[test]
fn f2_f4_a_reversed_wheel_is_noticed_early_and_never_held_out() {
    assert_eq!(reversed(Set::Short), 0);
}

#[test]
fn f3_the_second_run_is_the_last() {
    assert_eq!(runs_again(Set::Short), 0);
}

#[test]
fn f5_nothing_pushes_outwards_at_a_clamped_reading() {
    assert_eq!(clamped(Set::Short), 0);
}

#[test]
fn f6_any_let_go_wheel_stops_swinging() {
    assert_eq!(right_way_round(Set::Short), 0);
    let over = let_go(Set::Short);
    assert!(over <= 10, "{over}: worse than it was");
}

/// No swing is cut while a pedal is pressed; without one it is; a press has
/// the force back, faded in.
#[test]
fn a_pressed_pedal_has_the_force() {
    let mut r = Ride::new(G29, road, 50, 0).armed(0.0);
    let weave = |r: &mut Ride, seconds: f32| {
        for ms in 0..(seconds * 1000.0) as u32 {
            r.step(Hand::Firm(37.0 * (ms as f32 / 1000.0 * TAU).sin()));
        }
    };
    weave(&mut r, 60.0);
    assert_eq!(r.engine.guard.cuts, [0; 3]);
    r.pressed = false;
    weave(&mut r, 3.0);
    assert_eq!(r.engine.guard.cuts, [0; 3], "coasting into a corner");
    r.pressed = true;
    weave(&mut r, 0.25);
    r.pressed = false;
    weave(&mut r, 3.0);
    assert_eq!(r.engine.guard.cuts, [0; 3], "counted anew");
    weave(&mut r, 3.25);
    assert_eq!((r.engine.guard.cut, r.last.push), (Some(super::Cut::Swings), 0.0));
    r.pressed = true;
    (0..100).for_each(|_| r.step(Hand::Firm(30.0)));
    assert!(r.engine.guard.cut.is_none() && r.last.push < 0.0 && r.last.push > -0.05, "{:?}", r.last);
    (0..1200).for_each(|_| r.step(Hand::Firm(30.0)));
    assert!(r.last.push < -0.15, "{:?}", r.last);
}

#[test]
fn f7_a_frozen_reading_ends_the_force() {
    assert_eq!(freezes(Set::Short), 0);
}

#[test]
fn driving_keeps_its_force() {
    assert_eq!(corners(Set::Short), 0);
    let over = driving(Set::Short);
    assert!(over <= 2, "{over}: worse than it was");
}

/// `make wheel-sim`: how the rule does, against the limits.
#[test]
#[ignore = "make wheel-sim"]
fn long_sweeps() {
    println!("{} over their limits", all(Set::Long));
}

/// `make wheel-sim SET=last`: not to be tuned to.
#[test]
#[ignore = "the held-back set: make wheel-sim SET=last"]
fn last_sweeps() {
    println!("held back: {} over their limits", all(Set::Last));
}
