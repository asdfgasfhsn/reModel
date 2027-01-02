//! The previews on made-up wheels. Their forces follow the wheel the game
//! read two frames ago, so a let go wheel swings more easily and a reversed
//! one is driven out by another curve than the board's. The curves are rough
//! readings of our recordings (docs/force-feedback.md, 7.3 to 7.5 and 10).

use super::*;
use crate::wheel_force::games::{self, Game, Listener};
use romset::FfProtocol;
use std::collections::VecDeque;

/// What a game sends for the wheel so many steps out, and the level it sent
/// last.
type Curve = fn(f32, &mut f32) -> u8;

/// Frames from the wheel to the force that follows it.
const LAG: usize = 2;

fn side(at: f32, left: u8, right: u8) -> u8 {
    if at < 0.0 {
        left
    } else {
        right
    }
}

fn table(at: f32, points: &[(f32, f32)]) -> f32 {
    let at = at.abs();
    let i = points.iter().position(|p| p.0 >= at).unwrap_or(points.len() - 1).max(1);
    let ((a, x), (b, y)) = (points[i - 1], points[i]);
    x + (y - x) * ((at - a) / (b - a)).clamp(0.0, 1.0)
}

fn stcc(at: f32, _: &mut f32) -> u8 {
    match (at.abs() / 4.0).min(7.0) as u8 {
        0 => 0x38,
        n => side(at, 0x60, 0x50) + n,
    }
}

fn daytona(_: f32, _: &mut f32) -> u8 {
    0x3b
}

fn srallyc(at: f32, _: &mut f32) -> u8 {
    side(at, 0x80, 0xc0) + table(at, &[(0.0, 0.0), (32.0, 12.0), (96.0, 24.0), (112.0, 30.0)]) as u8
}

/// (The level and, with the wheel left, bit 1.)
fn lamps(level: f32, at: f32) -> u8 {
    ((level.round() as u8) << 4) | side(at, 2, 0)
}

fn overrev(at: f32, _: &mut f32) -> u8 {
    lamps(table(at, &[(0.0, 0.0), (6.0, 5.0), (16.0, 6.4), (32.0, 8.2), (64.0, 13.4), (112.0, 13.4)]), at)
}

fn sgt24h(at: f32, last: &mut f32) -> u8 {
    let level = table(at, &[(0.0, 0.0), (6.0, 1.0), (16.0, 7.9), (32.0, 8.7), (64.0, 10.5), (112.0, 11.7)]);
    let want = -level * at.signum();
    *last += (want - *last).clamp(-4.0, 4.0);
    lamps(last.abs(), -*last)
}

/// The drive boards' pull to the middle at its hardest (`scud`, `daytona2`).
fn centring(_: f32, _: &mut f32) -> u8 {
    0x17
}

/// A corner's pull between the ring's other bytes, one frame in two.
fn lemans24(at: f32, last: &mut f32) -> u8 {
    *last = 1.0 - *last;
    match at.abs() {
        _ if *last == 0.0 => 0x30,
        12.0.. => side(at, 0x61, 0x51) | side(40.0 - at.abs(), 2, 0),
        _ => 0x00,
    }
}

/// (Without their road's shake: the mean over a race with a random wheel.)
fn rally2(level: f32, at: f32) -> u8 {
    side(at, 0x40, 0x00) | level as u8
}

fn srally2(at: f32, _: &mut f32) -> u8 {
    rally2(table(at, &[(0.0, 0.0), (14.0, 9.0), (26.0, 20.0), (112.0, 22.0)]), at)
}

fn eca(at: f32, _: &mut f32) -> u8 {
    rally2(table(at, &[(0.0, 0.0), (14.0, 5.0), (38.0, 14.0), (50.0, 18.0), (112.0, 20.0)]), at)
}

const CURVES: [(&str, Curve); 11] = [
    ("stcc", stcc),
    ("daytona", daytona),
    ("srallyc", srallyc),
    ("sgt24h", sgt24h),
    ("overrev", overrev),
    ("scud", centring),
    ("daytona2", centring),
    ("lemans24", lemans24),
    ("srally2", srally2),
    ("dirtdvls", centring),
    ("eca", eca),
];

pub(super) struct Heard {
    game: &'static Game,
    proto: FfProtocol,
    curve: Curve,
    last: f32,
    past: VecDeque<f32>,
    listener: Listener,
}

impl Heard {
    pub(super) fn frame(&mut self, at: f32, board: &mut Commands) -> games::Asks {
        self.past.push_back(at.clamp(-112.0, 112.0));
        let at = if self.past.len() > LAG { self.past.pop_front().unwrap() } else { 0.0 };
        let sent = (self.curve)(at, &mut self.last);
        board.command(sent);
        self.listener.frame(self.game, self.proto, &[sent], Some(board))
    }
}

fn ride(wheel: Wheel, (id, curve): (&'static str, Curve), strength: u8, min: u8) -> Ride {
    let m2 = romset::games::find(id).ok().and_then(|g| g.force_feedback);
    let (game, proto) = (games::find(id).unwrap(), m2.or(romset::games::m3_force_feedback(id)).unwrap());
    let heard = Heard { game, proto, curve, last: 0.0, past: VecDeque::new(), listener: Listener::default() };
    // (`stcc` races at offset 1, which `03` leaves.)
    let board = if id == "stcc" { told(&[0x03]) } else { told(&[0x71]) };
    Ride { heard: Some(heard), board, ..Ride::new(wheel, road, strength, min) }
}

/// Reversed, let go a little off the middle and brought back again and again.
/// How far the longest run went in steps, the runs, and whether the force
/// then ended for good.
fn reversed(game: (&'static str, Curve), seeds: u64) -> [u32; 4] {
    let (mut wild, mut many, mut most, mut never) = (0, 0, 0, 0);
    for seed in 0..seeds {
        let mut any = Any::new(seed ^ 0x3333);
        let mut wheel = Wheel { reversed: true, end: any.of(&[FAR, NEAR]), ..any_wheel(&mut any) };
        wheel.friction = any.of(&[0.0, 0.05, 0.10]);
        let (strength, min) = (any.of(&[25, 50, 75, 100]), any.of(&[0, 8, 15]));
        let mut r = ride(wheel, game, strength, min).armed(15.0);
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
        wild += u32::from(w.far > PUSHED_FAR || w.near > PUSHED);
        many += u32::from(w.runs > RUNS);
        most = most.max(w.runs);
        never += u32::from(w.runs > 1 && !r.off_for_good());
    }
    [wild, many, most, never]
}

/// Let go at 45 degrees: of the settings, how many still swing over 5 degrees
/// after 6 and 20 s, and the widest swing then, degrees each side.
fn let_go(game: (&'static str, Curve), strength: u8) -> (u32, [u32; 2], f32) {
    let (mut n, mut after, mut widest) = (0, [0; 2], 0.0f32);
    for friction in [0.05f32, 0.08, 0.12] {
        for (min, late) in [(0u8, 30), (15, 30), (15, 60)] {
            for inertia in [0.02f32, 0.04, 0.08] {
                let wheel = Wheel { inertia, late, friction, ..G29 };
                let mut r = ride(wheel, game, strength, min).armed(45.0 / STEP_DEGREES);
                let (mut over, mut wide) = (0, 0.0f32);
                for ms in 0..20_000 {
                    r.step(Hand::Off);
                    over = if r.rim.at.abs() > FIVE { ms } else { over };
                    wide = if ms > 15_000 { wide.max(r.rim.at.abs()) } else { 0.0 };
                }
                let swings = r.rim.speed.abs() > 0.0;
                n += 1;
                after[0] += u32::from(swings && over > 5_900);
                after[1] += u32::from(swings && over > 19_900);
                widest = widest.max(if swings { wide * STEP_DEGREES } else { 0.0 });
            }
        }
    }
    (n, after, widest)
}

/// Driving hard, two minutes each: runs cut, lying still cut, stopped for good.
fn driving(game: (&'static str, Curve), seeds: u64) -> [u32; 3] {
    let mut bad = [0; 3];
    for seed in 0..seeds {
        let mut any = Any::new(seed ^ 0x9999);
        let mut wheel = any_wheel(&mut any);
        (wheel.friction, wheel.motor) = (any.of(&[0.05, 0.10, 0.15]), any.of(&[2.2, 2.2, 5.0]));
        let (strength, min) = (any.of(&[25, 50, 75, 100]), any.of(&[0, 8, 15]));
        let mut r = ride(wheel, game, strength, min).armed(0.0);
        let (stiff, wide, hz) = (any.at(5.0, 40.0), any.at(30.0, 90.0) / STEP_DEGREES, any.at(0.8, 2.0));
        let mut laps = Laps::new(seed ^ 0x4242, 100.0);
        for ms in 0..120_000u32 {
            // (Ten seconds of weaving in every twenty.)
            let weaves = if ms / 10_000 % 2 == 1 { wide * (ms as f32 / 1000.0 * hz * TAU).sin() } else { 0.0 };
            let meant = laps.next(ms) + weaves;
            r.step(Hand::Soft(stiff, meant));
        }
        (0..2).for_each(|i| bad[i] += r.engine.guard.cuts[i]);
        bad[2] += u32::from(r.off_for_good());
    }
    bad
}

fn sweep(seeds: u64) -> Vec<(&'static str, [u32; 4])> {
    std::thread::scope(|s| {
        let runs = CURVES.map(|g| {
            s.spawn(move || {
                let back = reversed(g, seeds);
                println!("RIDE {} reversed, of {seeds}: held out too long, over {RUNS} runs, most runs, never stopped {back:?}", g.0);
                println!("RIDE {} driven hard, {} minutes: runs, lying still, stopped {:?}", g.0, seeds, driving(g, seeds / 2));
                for p in [25, 50, 100] {
                    let (n, after, wide) = let_go(g, p);
                    println!("RIDE {} let go at {p}%: of {n}, swinging after 6 and 20 s {after:?}, widest {wide:.0}", g.0);
                }
                (g.0, back)
            })
        });
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    })
}

#[test]
#[ignore = "make wheel-sim"]
fn long_sweeps() {
    sweep(300);
}

/// As in [`long_sweeps`], and no worse than it was (docs/force-feedback.md,
/// section 10).
#[test]
fn a_reversed_wheel_is_stopped_in_every_preview() {
    for (id, [held, over, most, never]) in sweep(24) {
        // (`eca`'s light pull runs out a third time more often: 11 of 300.)
        let few = if id == "eca" { 2 } else { 1 };
        assert!(held == 0 && over <= few && most <= 3 && never == 0, "{id}: {held} {over} {most} {never}");
    }
}
