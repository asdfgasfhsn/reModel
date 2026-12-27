//! The spec's tests that need no device (1-7, 14-18), and a few more.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION};
use super::cli::{ask, Seat};
use super::device::classify_on;
use super::engine::*;
use super::mapping::Indy500;
use super::output::{Failed, Output};
use super::push_test::{PushTest, Side, Step};
use super::sender::Sender;
use super::sim::{Hands, Wheel, STEP};
use super::swing::{Guard, Level};
use super::*;
use crate::joy::devices::DeviceFile;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);
const TICK_MS: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Upload(Params),
    Play(Effect),
    Stop(Effect),
    Auto(u16),
}

/// The recorder backend: every call with its time, which the test sets.
struct Recorder {
    caps: Caps,
    now: Instant,
    calls: Vec<(Instant, Call)>,
}

impl Recorder {
    fn new(spring: bool, autocentre: bool) -> Recorder {
        let caps = Caps { constant: true, spring, autocentre, effects: 4, own_pull: false };
        Recorder { caps, now: Instant::now(), calls: Vec::new() }
    }
    fn note(&mut self, c: Call) -> std::io::Result<()> {
        self.calls.push((self.now, c));
        Ok(())
    }
}

impl Backend for Recorder {
    fn caps(&self) -> Caps {
        self.caps
    }
    fn upload(&mut self, p: Params) -> std::io::Result<()> {
        self.note(Call::Upload(p))
    }
    fn play(&mut self, e: Effect) -> std::io::Result<()> {
        self.note(Call::Play(e))
    }
    fn stop(&mut self, e: Effect) -> std::io::Result<()> {
        self.note(Call::Stop(e))
    }
    fn autocentre(&mut self, v: u16) -> std::io::Result<()> {
        self.note(Call::Auto(v))
    }
}

fn level(c: Call) -> Option<i16> {
    match c {
        Call::Upload(Params::Constant { level, .. }) => Some(level),
        _ => None,
    }
}

/// An engine and a sender on a made-up clock.
struct Rig {
    engine: Engine,
    sender: Sender<Recorder>,
    now: Instant,
    ms: u64,
    /// What the game asks, sent as a frame every 17 ms while `frames`.
    push: f32,
    centring: f32,
    wheel: Option<f32>,
    driven: bool,
    frames: bool,
    last: Command,
    /// The axis' end, degrees.
    end: f32,
}

impl Rig {
    fn new(tune: Tune, spring: bool, driver: Driver) -> Rig {
        let recorder = Recorder::new(spring, true);
        Rig {
            engine: Engine::new(tune),
            now: recorder.now,
            sender: Sender::new(recorder, driver),
            ms: 0,
            push: 0.0,
            centring: 0.0,
            wheel: Some(0.0),
            driven: true,
            frames: true,
            last: Command::default(),
            end: 450.0,
        }
    }

    /// Turned, driven and ramped in, pushing `push`.
    fn on(tune: Tune, push: f32, centring: f32) -> Rig {
        let mut r = Rig::new(tune, false, Driver::Logitech);
        r.run(20);
        r.wheel = Some(10.0);
        (r.push, r.centring) = (push, centring);
        r.run(1500);
        r
    }

    fn step(&mut self) {
        self.ms += 1;
        self.now += MS;
        if self.frames && self.ms.is_multiple_of(17) {
            let f = Frame {
                at: self.now,
                push: self.push,
                centring: self.centring,
                wheel: self.wheel,
                swing: self.wheel,
                end: self.end,
                driven: self.driven,
            };
            self.engine.frame(f);
        }
        if self.ms.is_multiple_of(TICK_MS) {
            self.last = self.engine.tick(self.now);
            self.sender.backend.now = self.now;
            self.sender.apply(&self.last, self.now).unwrap();
        }
    }

    fn run(&mut self, ms: u64) {
        (0..ms).for_each(|_| self.step());
    }

    fn calls(&self) -> &[(Instant, Call)] {
        &self.sender.backend.calls
    }

    /// The level the device has now (0: none, or stopped).
    fn playing(&self) -> i16 {
        let mut v = 0;
        for &(_, c) in self.calls() {
            v = level(c).unwrap_or(if c == Call::Stop(Effect::Constant) { 0 } else { v });
        }
        v
    }
}

fn steering(saved: Saved) -> Steering {
    Steering {
        id: 1,
        name: "Test wheel".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        saved,
        calibrated: true,
        position: Some(0.0),
        axis: None,
        path: Some("/nowhere".into()),
        twins: false,
    }
}

/// The axis read by the player and by the output thread is the same to a
/// count, but for the player's band of noise around the centre.
#[test]
fn the_device_s_own_reading_is_the_player_s_without_its_noise() {
    use super::backend::of_range;
    use crate::joy::cal::{AxisCal, Range};
    use romset::bindings::joy::Part;
    assert_eq!([0, 127, 255].map(|v| of_range(v, 0, 255)), [-0.9921875, 0.0, 1.0]);
    assert_eq!(of_range(-1, -32768, 32767), 0.0);
    assert_eq!([0, 512, 1024].map(|v| of_range(v, 0, 1024)), [-1.0, 0.0, 1.0]);
    let (min, max, centre) = (-0.98, 0.9, 0.05);
    let player = AxisCal::new(Range::Steer { min, max, centre }, 0.002);
    for (inverted, part) in [(false, Part::Whole), (true, Part::Inverted)] {
        let axis = Axis { code: 0, min, max, centre, inverted };
        let mut last = f32::NAN;
        for count in (0..65536).step_by(7) {
            let raw = of_range(count, 0, 65535);
            let own = axis.read(raw);
            assert!((own - player.read(part, raw)).abs() < 0.004, "{raw}");
            last = own;
        }
        assert_eq!(last, if inverted { -1.0 } else { 1.0 });
        // One count off the centre is seen.
        let near = |n: i32| axis.read(of_range(34405 + n, 0, 65535));
        assert!(near(1) != near(0) && near(-1) != near(0) && near(1).abs() < 1e-3);
    }
}

#[test]
fn the_rim_is_the_device_s_reading_while_it_agrees_with_the_player_s() {
    let (from, mut r) = (Instant::now(), output::Rim::default());
    let mut at = |p, d, ms: u32| r.at(p, d, from + ms * MS);
    assert_eq!(at(Some(0.1), None, 0), Some(0.1));
    assert_eq!(at(None, Some(0.5), 0), None, "nothing until the player reads it too");
    // A quick turn: a frame behind for a moment.
    assert_eq!(at(Some(0.1), Some(0.3), 10), Some(0.3));
    assert_eq!(at(Some(0.3), Some(0.31), 30), Some(0.31));
    // Another axis: the player's from then on.
    assert_eq!(at(Some(0.3), Some(-1.0), 40), Some(-1.0));
    assert_eq!(at(Some(0.3), Some(-1.0), 1050), Some(0.3));
    assert_eq!(at(Some(0.4), Some(0.4), 1060), Some(0.4));
    assert_eq!(at(Some(0.4), Some(0.41), 1070), Some(0.4));
}

/// A `Force` whose opens are counted and fail.
fn counted(cli: Option<bool>) -> (Force, Arc<AtomicUsize>) {
    let opens = Arc::new(AtomicUsize::new(0));
    let o = opens.clone();
    let force = Force {
        cli,
        open: Box::new(move |_, _| {
            o.fetch_add(1, Ordering::SeqCst);
            Box::new(|| Err("test".into()))
        }),
        ..Force::default()
    };
    (force, opens)
}

const READY: Saved = Saved {
    on: true,
    tested: true,
    invert: false,
    strength: None,
    strength_auto: false,
    min: 0,
    centring: None,
    stop: Stop::F10,
};

#[test]
fn t01_nothing_is_opened_until_everything_says_so() {
    let base = steering(READY);
    let cases: Vec<(Option<bool>, Option<Steering>)> = vec![
        (None, Some(steering(Saved { on: false, ..READY }))),
        (Some(false), Some(base.clone())),
        (Some(true), Some(steering(Saved { tested: false, ..READY }))),
        (Some(true), None),
        (None, Some(Steering { calibrated: false, ..base.clone() })),
        (None, Some(Steering { path: None, ..base.clone() })),
        (None, Some(Steering { usb: None, ..base.clone() })),
        (None, Some(Steering { usb: Some((0x346e, 4)), ..base.clone() })),
        (None, Some(Steering { usb: Some((0x046d, 0xc268)), ..base.clone() })),
        // (On Windows a G29 at PS4 is allowed.)
        (None, Some(Steering { usb: Some((0x046d, if cfg!(windows) { 0xc262 } else { 0xc260 })), ..base.clone() })),
    ];
    for (i, (cli, s)) in cases.into_iter().enumerate() {
        let (mut f, opens) = counted(cli);
        f.start();
        for n in 0..3 {
            f.frame(n, &[0x54], true, s.as_ref());
        }
        assert_eq!((opens.load(Ordering::SeqCst), f.live()), (0, false), "case {i}");
    }
    let (mut f, opens) = counted(None);
    f.frame(0, &[0x54], true, Some(&base));
    assert_eq!(opens.load(Ordering::SeqCst), 0, "no game started");
    f.start();
    f.frame(0, &[0x54], true, Some(&base));
    assert_eq!(opens.load(Ordering::SeqCst), usize::from(supported()));
}

fn pushes(invert: bool) -> Vec<i16> {
    let tune = Tune { invert, ..Tune::default() };
    let mut game = Indy500::default();
    let mut r = Rig::on(tune, 0.0, 0.0);
    [0x54u8, 0x64]
        .iter()
        .map(|&b| {
            (r.push, r.centring) = game.frame(&[b]);
            r.run(100);
            r.playing()
        })
        .collect()
}

#[test]
fn t02_kicks_go_the_right_way() {
    let v = pushes(false);
    assert!(v[0] > 0 && v[1] == -v[0], "{v:?}");
    assert_eq!(v[0], (4.0f32 / 7.0 * 0.3 * 32767.0).round() as i16);
    let r = Rig::on(Tune::default(), 0.5, 0.0);
    let directions = r.calls().iter().filter_map(|c| match c.1 {
        Call::Upload(Params::Constant { direction, .. }) => Some(direction),
        _ => None,
    });
    assert!(directions.clone().count() > 0 && directions.clone().all(|d| d == DIRECTION && d == 0x4000));
}

#[test]
fn t03_reversed_is_the_exact_negative() {
    let (a, b) = (pushes(false), pushes(true));
    assert_eq!(b, a.iter().map(|v| -v).collect::<Vec<_>>());
}

#[test]
fn weak_kicks_start_where_the_wheel_moves() {
    let sent = |strength: u8, min: u8, push: f32| {
        let r = Rig::on(Tune { strength, min, ..Tune::default() }, push, 0.0);
        r.last.push
    };
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-4, "{a} is not {b}");
    // The stiff wheel: still at 15, at Strength 30.
    near(sent(30, 15, 1.0), 0.30);
    near(sent(30, 15, 0.5), 0.225);
    near(sent(30, 15, -0.5), -0.225);
    near(sent(30, 15, 1.0 / 7.0), 0.15 + 0.15 / 7.0);
    near(sent(30, 0, 0.5), 0.15);
    // From nothing, with no step.
    near(sent(30, 15, 0.0), 0.0);
    near(sent(30, 15, 0.001), 0.15 * 0.02 + 0.00015);
    // Nothing to chatter on: what a kick's end or a stray value near nothing
    // sends is near nothing, either way, and a change of side passes through it.
    for push in [-0.002, -0.001, 0.001, 0.002] {
        assert!(sent(30, 20, push).abs() < 0.01, "{push}");
    }
    // Never over Strength.
    for push in [0.01, 0.5, 1.0, 7.0] {
        assert!(sent(15, 20, push) <= 0.15 + 1e-4);
    }
    near(sent(0, 20, 1.0), 0.0);
}

#[test]
fn the_push_test_learns_the_floor() {
    let run = |answers: &[(f32, Option<Side>)]| {
        let mut t = PushTest::default();
        answers.iter().for_each(|&(moved, saw)| t.answer(moved, saw));
        t.floor()
    };
    use Side::{Left, Right};
    // Still at 15, moved at 25; still at 25 too, moved at 35 (20 at most).
    assert_eq!(run(&[(0.0, None), (-70.0, Some(Left)), (70.0, Some(Right))]), 15);
    assert_eq!(run(&[(0.0, None), (1.0, None), (-9.0, Some(Left))]), 20);
    // Moved at the first push, or never read: none.
    assert_eq!(run(&[(-9.0, Some(Left)), (9.0, Some(Right))]), 0);
    assert_eq!(run(&[(0.0, None), (0.0, Some(Left)), (0.0, Some(Right))]), 0);
    // One way at 15, the other only at 25: they disagree, none.
    assert_eq!(run(&[(-9.0, Some(Left)), (0.0, None), (9.0, Some(Right))]), 0);
}

#[test]
fn the_starting_strength_follows_the_push_that_moved_the_wheel() {
    let run = |answers: &[(f32, Option<Side>)]| {
        let mut t = PushTest::default();
        answers.iter().for_each(|&(moved, saw)| t.answer(moved, saw));
        t.start_strength()
    };
    use Side::{Left, Right};
    assert_eq!(run(&[(-9.0, Some(Left)), (9.0, Some(Right))]), 30);
    assert_eq!(run(&[(0.0, None), (-70.0, Some(Left)), (70.0, Some(Right))]), 40);
    assert_eq!(run(&[(0.0, None), (1.0, None), (-9.0, Some(Left))]), 50);
    // The player's own, and not a release's unmarked default on Windows.
    let saved = |strength, strength_auto| Saved { strength, strength_auto, ..Saved::default() };
    assert_eq!(saved(Some(20), false).chosen_strength(true), Some(20));
    assert_eq!(saved(Some(30), false).chosen_strength(false), Some(30));
    assert_eq!(saved(Some(30), false).chosen_strength(true), None);
    assert_eq!(saved(Some(5), false).chosen_strength(true), None);
    assert_eq!(saved(Some(40), true).chosen_strength(false), None);
    let mut kept = Saved::default();
    for line in saved(Some(40), true).text().lines() {
        let (key, value) = line.split_once(" = ").unwrap();
        assert!(kept.parse(key, value));
    }
    assert_eq!(kept, saved(Some(40), true));
}

#[test]
fn t04_nothing_passes_the_cap() {
    let cap = (0.6f32 * 32767.0).round() as i16;
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -7.0, 1.0, -1.0];
    for strength in [0, 30, 60, 61, 200, 255] {
        for spring in [false, true] {
            let tune = Tune { strength, min: 255, centring: 255, invert: false };
            let mut r = Rig::new(tune, spring, Driver::Logitech);
            r.run(20);
            r.wheel = Some(10.0);
            let mut game = Indy500::default();
            for b in 0..=255u8 {
                (r.push, r.centring) = game.frame(&[b]);
                r.run(17);
            }
            for v in odd {
                (r.push, r.centring, r.wheel) = (v, v, Some(v));
                r.run(1200);
            }
            let limit = if strength < 60 { (f32::from(strength) / 100.0 * 32767.0).round() as i16 } else { cap };
            for &(_, c) in r.calls() {
                match c {
                    Call::Upload(Params::Constant { level, .. }) => {
                        assert!(level.abs() <= limit, "{strength}: {level}")
                    }
                    Call::Upload(Params::Spring { coefficient, saturation }) => {
                        assert!((0..=8192).contains(&coefficient), "{coefficient}");
                        assert!(saturation <= 16384);
                    }
                    Call::Auto(v) => assert!(v <= 16384, "{v}"),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn t05_random_targets_keep_the_slew_and_the_rates() {
    for (driver, most) in [(Driver::Logitech, 125), (Driver::HidPp, 58)] {
        let tune = Tune { strength: 60, ..Tune::default() };
        let mut r = Rig::new(tune, false, driver);
        r.run(20);
        r.wheel = Some(10.0);
        let mut seed = 0x2545_f491u32;
        let mut before = 0.0f32;
        for ms in 0..60_000u64 {
            if ms.is_multiple_of(17) {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                r.push = (seed % 2001) as f32 / 1000.0 - 1.0;
            }
            r.step();
            if ms.is_multiple_of(TICK_MS) {
                let v = r.last.push;
                // (A change of side starts from nothing.)
                let from = if v * before < 0.0 { 0.0 } else { before.abs() };
                assert!(v.abs() - from <= SLEW * 0.008 + 1e-4, "{before} to {v}");
                before = v;
            }
        }
        let uploads: Vec<Instant> = r.calls().iter().filter(|c| level(c.1).is_some()).map(|c| c.0).collect();
        assert!(uploads.len() > 1000);
        let mut first = 0;
        for i in 0..uploads.len() {
            while uploads[i] - uploads[first] >= Duration::from_secs(1) {
                first += 1;
            }
            assert!(i - first < most, "{driver:?}: {} a second", i - first + 1);
        }
    }
}

#[test]
fn t06_every_stop_is_quick_and_resuming_ramps() {
    type Way = (&'static str, fn(&mut Rig), Option<fn(&mut Rig)>);
    let ways: [Way; 6] = [
        ("pause", |r| (r.frames, r.engine.paused) = (false, true), Some(|r| r.frames = true)),
        ("focus", |r| r.engine.unfocused = true, Some(|r| r.engine.unfocused = false)),
        ("not driven", |r| r.driven = false, Some(|r| r.driven = true)),
        ("key", |r| r.engine.held = Some(Cause::Key), None),
        ("error", |r| r.engine.held = Some(Cause::Error), None),
        ("swing", |r| r.engine.guard.carry(Level::Stopped), None),
    ];
    for (name, stop, resume) in ways {
        let mut r = Rig::on(Tune::default(), 1.0, 1.0);
        let full = r.playing();
        assert!(full != 0 && r.calls().iter().any(|c| matches!(c.1, Call::Auto(v) if v > 0)), "{name}");
        let (mark, at) = (r.calls().len(), r.now);
        stop(&mut r);
        r.run(50);
        let after = &r.calls()[mark..];
        let zero = after.iter().position(|c| level(c.1) == Some(0)).unwrap_or_else(|| panic!("{name}: no zero"));
        assert!(after[zero].0 - at <= 50 * MS, "{name}");
        let stopped = after.iter().position(|c| c.1 == Call::Stop(Effect::Constant));
        assert!(stopped.is_some_and(|s| s > zero), "{name}");
        assert_eq!(after.iter().rfind(|c| matches!(c.1, Call::Auto(_))).map(|c| c.1), Some(Call::Auto(0)), "{name}");
        r.run(500);
        assert_eq!(r.playing(), 0, "{name}: it stays stopped");
        let Some(resume) = resume else { continue };
        resume(&mut r);
        r.run(100);
        assert!(r.playing().abs() <= full.abs() / 7, "{name}: {} of {full}", r.playing());
        r.run(500);
        assert!(r.playing().abs() < full.abs() * 2 / 3, "{name}");
        r.run(600);
        assert_eq!(r.playing(), full, "{name}");
    }
}

#[test]
fn t07_no_frames_stops_it() {
    let mut r = Rig::on(Tune::default(), 1.0, 1.0);
    assert!(r.playing() != 0);
    r.frames = false;
    let (mark, at) = (r.calls().len(), r.now);
    r.run(400);
    let zero = r.calls()[mark..].iter().find(|c| level(c.1) == Some(0)).expect("stopped");
    assert!(zero.0 - at <= 210 * MS, "{:?}", zero.0 - at);
    assert_eq!(r.last.state, State::Stopped(Cause::Silence));
}

#[test]
fn the_lease_is_renewed_by_upload_and_play() {
    let r = Rig::on(Tune::default(), 0.5, 0.0);
    let times = |want: &dyn Fn(Call) -> bool| r.calls().iter().filter(|c| want(c.1)).map(|c| c.0).collect::<Vec<_>>();
    for t in [times(&|c| c == Call::Play(Effect::Constant)), times(&|c| level(c).is_some())] {
        assert!(t.len() > 10);
        assert!(t.windows(2).all(|w| w[1] - w[0] <= 110 * MS));
    }
}

#[test]
fn no_force_before_the_wheel_is_turned_and_the_game_driven() {
    let mut r = Rig::new(Tune::default(), false, Driver::Logitech);
    (r.push, r.centring) = (1.0, 1.0);
    for (wheel, driven) in [(None, true), (Some(100.0), false), (Some(104.0), true)] {
        (r.wheel, r.driven) = (wheel, driven);
        r.run(2000);
        assert!(r.calls().is_empty(), "{wheel:?} {driven}");
    }
    r.wheel = Some(105.0);
    r.run(2000);
    assert!(r.playing() != 0);
}

#[test]
fn a_swinging_wheel_is_halved_then_stopped() {
    let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0.0, 0.0);
    let mut halved = false;
    for i in 0..200 {
        // Back and forth by 40 degrees every 0.2 s, pushed along.
        let way = if (i / 4) % 2 == 0 { 1.0 } else { -1.0 };
        let phase = (i % 4) as f32;
        (r.wheel, r.push) = (Some(way * (phase * 14.0 - 20.0)), -way);
        r.run(50);
        halved |= r.last.on && r.last.push.abs() <= 0.31 && r.last.push != 0.0 && i > 30;
        if r.last.state == State::Stopped(Cause::Swing) {
            break;
        }
    }
    assert!(halved);
    assert_eq!(r.engine.guard.level(), Level::Stopped);
    assert_eq!(r.playing(), 0);
}

/// A driver weaving down a straight, the road's centring on: whatever the
/// swing, no force is lost, but for the centring let go now and then to see
/// who turns the wheel. A kick in the middle of it plays whole.
#[test]
fn weaving_by_hand_keeps_the_force() {
    for (degrees, period) in [(15.0f32, 500u64), (15.0, 700), (30.0, 700), (30.0, 1000), (60.0, 1000), (90.0, 1400)] {
        let name = format!("+-{degrees} every {period} ms");
        let mut r = Rig::on(Tune { strength: 60, centring: 75, ..Tune::default() }, 0.0, 5.0 / 7.0);
        let before = r.last.centring;
        let (mut without, mut kick) = (0, 0.0f32);
        for ms in 0..20_000u64 {
            r.wheel = Some(degrees * (ms as f32 / period as f32 * std::f32::consts::TAU).sin());
            // (A wall now and then, as the game sends it.)
            r.push = if ms % 5000 > 4800 { 4.0 / 7.0 } else { 0.0 };
            r.step();
            assert_eq!(r.engine.guard.level(), Level::Free, "{name}, {ms} ms");
            without += u64::from(r.last.centring < before);
            kick = kick.max(r.last.push);
        }
        println!("{name}: under full centring {without} ms of 20000");
        assert!((kick - 0.6 * 4.0 / 7.0).abs() < 1e-3, "{name}: {kick}");
        assert!(without <= 4000, "{name}: {without}");
    }
}

/// A driver who weaves, stops, and weaves again, with the stop at any moment.
#[test]
fn weaving_in_bursts_keeps_the_force() {
    for burst in (1000..3000u64).step_by(50) {
        let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0.0, 5.0 / 7.0);
        for ms in 0..30_000u64 {
            let t = ms % (burst + 2500);
            r.wheel = Some(if t < burst { 30.0 * (t as f32 / 700.0 * std::f32::consts::TAU).sin() } else { 0.0 });
            r.step();
            assert_eq!(r.engine.guard.level(), Level::Free, "{burst}, {ms} ms");
        }
    }
}

/// Someone who throws the wheel about, never twice the same: near and far,
/// quick and slow, with holds, for many made-up drivers.
#[test]
fn weaving_at_random_keeps_the_force() {
    let (mut tripped, mut lost) = (Vec::new(), 0);
    for (turns, seeds) in [(900.0f32, 0..150u64), (270.0, 150..300)] {
        for seed in seeds {
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut random = |from: f32, to: f32| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                from + (to - from) * ((x >> 40) as f32 / (1u64 << 24) as f32)
            };
            let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0.0, 5.0 / 7.0);
            r.end = turns / 2.0;
            let (mut at, mut side, mut ms, mut was) = (0.0f32, 1.0f32, 0, Level::Free);
            while ms < 60_000 {
                let to = side * random(15.0, 120.0);
                let half = random(250.0, 1200.0) as u64;
                let hold = if random(0.0, 1.0) < 0.15 { random(200.0, 3000.0) as u64 } else { 0 };
                for t in 0..half + hold {
                    let part = (t as f32 / half as f32).min(1.0);
                    r.wheel = Some(at + (to - at) * (1.0 - (part * std::f32::consts::PI).cos()) / 2.0);
                    r.step();
                    lost += u64::from(r.engine.guard.level() != Level::Free);
                    if r.engine.guard.level() != was {
                        was = r.engine.guard.level();
                        tripped.extend((was != Level::Free).then_some((seed, ms + t, was)));
                    }
                }
                (at, side, ms) = (to, -side, ms + half + hold);
            }
        }
    }
    println!("random seed trips: {} in 300 minutes, {lost} ms under full force: {tripped:?}", tripped.len());
    // (Someone who holds still just as the centring is let go, again and again,
    // is taken for nobody. Rare, halved only, and back after some seconds.)
    assert!(tripped.len() <= 3 && tripped.iter().all(|t| t.2 == Level::Halved));
}

/// The steep spring of Windows, on a wheel with next to no friction and late:
/// with nobody holding it swings by itself, and the guard ends that for good,
/// whether it bounces at its ends or has a spring of its own beside ours.
#[test]
fn a_wheel_driving_itself_is_caught_and_stays_caught() {
    let (mut caught, mut missed) = (0, Vec::new());
    for (bounce, own) in [(0.0f32, 0.0f32), (0.5, 0.0), (0.0, 0.08)] {
        for turns in [270.0f32, 900.0] {
            for late in [50, 80, 100] {
                for damping in [0.02, 0.005] {
                    for level in [0.6f32, 1.0] {
                        let name = format!(
                            "{turns} deg, {late} ms, damping {damping}, centring {level}, bounce {bounce}, own {own}"
                        );
                        let run = |guarded: bool| {
                            let tune = Tune { centring: (level * 100.0) as u8, ..Tune::default() };
                            let mut r = Rig::on(tune, 0.0, 5.0 / 7.0);
                            let mut w = Wheel::new(false, 10);
                            (w.friction, w.damping, w.inertia, w.late) = (0.02, damping, 0.015, late);
                            (w.full_at, w.angle) = (CENTRING_MAX * level * 5.0 / 7.0 * turns / 2.0, 60.0);
                            (w.end, w.bounce, w.own, r.end) = (turns / 2.0, bounce, own, turns / 2.0);
                            let (mut tripped, mut widest, mut end) = (None, 0.0f32, 0.0f32);
                            for ms in 0..60_000u64 {
                                if !guarded {
                                    r.engine.guard = Guard::default();
                                }
                                r.engine.guard.own_pull = own > 0.0;
                                r.wheel = Some(w.angle);
                                r.step();
                                w.step(r.last, Hands::Off);
                                assert!(!r.engine.guard.saw_a_hand(), "{name}, {ms} ms: no hand is on it");
                                if r.engine.guard.level() != Level::Free && tripped.is_none() {
                                    tripped = Some(ms);
                                }
                                widest = widest.max(w.angle.abs());
                                if ms >= 55_000 {
                                    end = end.max(w.angle.abs());
                                }
                            }
                            (tripped, widest, end, r.engine.guard.level())
                        };
                        let (alone, guarded) = (run(false), run(true));
                        println!(
                            "{name}: unguarded +-{:.0} at the end; guarded: tripped {:?}, widest {:.0}, end {:.1}, {:?}",
                            alone.2, guarded.0, guarded.1, guarded.2, guarded.3
                        );
                        caught += u32::from(alone.2 > 10.0);
                        let ended = guarded.3 == Level::Stopped || guarded.2 < 5.0;
                        missed.extend((alone.2 > 10.0 && !ended).then_some((name, guarded)));
                    }
                }
            }
        }
    }
    assert!(caught >= 12 && missed.is_empty(), "{caught}, missed {missed:#?}");
}

/// Kicks that change sides with the wheel: halved, then stopped, for as long
/// as nobody moves it; a hand has the force back at once.
#[test]
fn after_a_swing_the_force_comes_back_to_a_hand() {
    let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0.0, 0.0);
    for _ in 0..2 {
        for i in 0.. {
            let way = if (i / 4) % 2 == 0 { 1.0 } else { -1.0 };
            (r.wheel, r.push) = (Some(way * ((i % 4) as f32 * 14.0 - 20.0)), -way);
            r.run(50);
            if r.engine.guard.level() == Level::Stopped {
                break;
            }
            assert!(i < 200);
        }
        (r.wheel, r.push) = (Some(0.0), 1.0);
        r.run(30_000);
        assert_eq!((r.engine.guard.level(), r.last.push), (Level::Stopped, 0.0), "nobody there");
        r.wheel = Some(4.0);
        r.run(1500);
        assert_eq!((r.engine.guard.level(), r.last.push), (Level::Free, 0.6));
    }
}

/// Halved, then calm: whole again. The next trip stops it.
#[test]
fn a_halved_force_is_whole_again_once() {
    let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0.0, 0.0);
    let trip = |r: &mut Rig| {
        for i in 0..200 {
            let way = if (i / 4) % 2 == 0 { 1.0 } else { -1.0 };
            (r.wheel, r.push) = (Some(way * ((i % 4) as f32 * 14.0 - 20.0)), -way);
            r.run(50);
            if r.engine.guard.level() != Level::Free {
                break;
            }
        }
        r.wheel = Some(0.0);
        r.engine.guard.level()
    };
    assert_eq!(trip(&mut r), Level::Halved);
    r.run(4000);
    assert_eq!(r.engine.guard.level(), Level::Free);
    assert_eq!(trip(&mut r), Level::Stopped);
}

#[test]
fn a_pulse_is_small_and_ends() {
    let mut r = Rig::new(Tune::default(), false, Driver::Logitech);
    (r.frames, r.engine.paused) = (false, true);
    r.engine.pulse(5.0, r.now);
    r.run(550);
    assert_eq!(r.playing(), -((PULSE_MAX * 32767.0).round() as i16));
    r.run(700);
    assert_eq!((r.playing(), r.last.on), (0, false));
}

#[test]
fn the_stop_key_holds_until_resumed() {
    let (mut f, _) = counted(None);
    f.start();
    f.stop_key();
    f.frame(0, &[0x54], true, Some(&steering(READY)));
    assert!(!f.live());
    assert_eq!(f.status().held, Some(Cause::Key));
    f.leave();
    f.start();
    f.frame(0, &[0x54], true, Some(&steering(READY)));
    assert!(!f.live(), "held over games");
    f.resume();
    assert_eq!(f.status().held, None);
}

#[test]
fn settings_are_kept_in_devices_txt() {
    let text = "os = linux\n\n[046d:c24f]\nname = G29\nwheel_force = on\nwheel_tested = yes\nwheel_invert = yes\nwheel_strength = 40\nwheel_min = 5\nwheel_centring = 80\n";
    let f = DeviceFile::parse(text, "linux");
    let k = f.models.values().next().unwrap();
    let want = Saved {
        on: true,
        tested: true,
        invert: true,
        strength: Some(40),
        strength_auto: false,
        min: 5,
        centring: Some(80),
        stop: Stop::F10,
    };
    assert_eq!(k.wheel, want);
    assert_eq!(DeviceFile::parse(&f.text("linux"), "linux"), f);
    let bad =
        DeviceFile::parse("os = linux\n[046d:c24f]\nwheel_strength = 90\nwheel_min = 50\nwheel_force = yes\n", "linux");
    let k = bad.models.values().next().unwrap();
    assert_eq!((k.wheel, k.wheel.tune()), (Saved::default(), Tune::default()));
}

#[test]
fn only_listed_wheels_get_force() {
    assert_eq!(classify(Some((0x046d, 0xc24f))), Ok(Driver::Logitech));
    assert_eq!(classify(Some((0x046d, 0xc29b))), Ok(Driver::Logitech));
    // (A G29 at PS4: Windows' position, no driver on Linux.)
    assert_eq!(classify_on(Some((0x046d, 0xc260)), true), Ok(Driver::Logitech));
    assert!(classify_on(Some((0x046d, 0xc260)), false).unwrap_err().to_string().contains("PS3"));
    for other in [(0x346e, 4), (0x0eb7, 4), (0x044f, 0xb66e), (0x046d, 0xc268), (0x1209, 1)] {
        assert!(classify_on(Some(other), true).is_err() && classify_on(Some(other), false).is_err(), "{other:?}");
    }
}

#[test]
fn a_marker_is_restored_once() {
    let dir = std::env::temp_dir().join(format!("remodel-wheel-marker-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MARKER), "046d:c24f").unwrap();
    let (mut f, opens) = counted(None);
    f.keep_in(dir.clone());
    f.restore(|_| None);
    assert_eq!(opens.load(Ordering::SeqCst), 0, "not there yet");
    for _ in 0..2 {
        f.restore(|usb| (usb == (0x046d, 0xc24f)).then(|| "/nowhere".into()));
    }
    assert_eq!(opens.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// The safety review's findings, each with what shows it.

/// What a made-up device was told and what goes wrong with it, shared by
/// every opening of it.
#[derive(Default)]
pub(crate) struct Device {
    calls: Mutex<Vec<Call>>,
    /// Which plugging in this is: an earlier opening's writes fail.
    plug: AtomicUsize,
    away: AtomicBool,
    fail: AtomicBool,
    panic: AtomicBool,
    /// It lists no constant force.
    mute: AtomicBool,
    /// Its own centring cannot be turned off.
    pull: AtomicBool,
    /// Opening it hangs.
    slow: AtomicBool,
    /// Opening it takes this long, milliseconds.
    delay: AtomicUsize,
}

struct Fake {
    device: Arc<Device>,
    plug: usize,
}

impl Fake {
    fn open(device: &Arc<Device>) -> Result<Box<dyn Backend>, String> {
        if device.slow.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_secs(10));
        }
        std::thread::sleep(Duration::from_millis(device.delay.load(Ordering::SeqCst) as u64));
        if device.away.load(Ordering::SeqCst) {
            return Err("no such device".into());
        }
        Ok(Box::new(Fake { device: device.clone(), plug: device.plug.load(Ordering::SeqCst) }))
    }

    fn write(&self, c: Call) -> std::io::Result<()> {
        if self.device.away.load(Ordering::SeqCst) || self.plug != self.device.plug.load(Ordering::SeqCst) {
            // (As `output`'s `gone` reads an unplugged device.)
            #[cfg(unix)]
            return Err(std::io::Error::from_raw_os_error(libc::ENODEV));
            #[cfg(not(unix))]
            return Err(std::io::ErrorKind::NotFound.into());
        }
        if matches!(c, Call::Upload(_)) {
            assert!(!self.device.panic.swap(false, Ordering::SeqCst), "a panic mid-force, on purpose");
            if self.device.fail.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("refused"));
            }
        }
        self.device.calls.lock().unwrap().push(c);
        Ok(())
    }
}

impl Backend for Fake {
    fn caps(&self) -> Caps {
        let constant = !self.device.mute.load(Ordering::SeqCst);
        Caps {
            constant,
            spring: false,
            autocentre: true,
            effects: 4,
            own_pull: self.device.pull.load(Ordering::SeqCst),
        }
    }
    fn upload(&mut self, p: Params) -> std::io::Result<()> {
        self.write(Call::Upload(p))
    }
    fn play(&mut self, e: Effect) -> std::io::Result<()> {
        self.write(Call::Play(e))
    }
    fn stop(&mut self, e: Effect) -> std::io::Result<()> {
        self.write(Call::Stop(e))
    }
    fn autocentre(&mut self, v: u16) -> std::io::Result<()> {
        self.write(Call::Auto(v))
    }
}

impl Device {
    /// Offer no force; or be gone to the system.
    pub(crate) fn set_slow(&self) {
        self.slow.store(true, Ordering::SeqCst);
    }

    pub(crate) fn is_slow(&self) -> bool {
        self.slow.load(Ordering::SeqCst)
    }

    pub(crate) fn set_delay(&self, ms: usize) {
        self.delay.store(ms, Ordering::SeqCst);
    }

    pub(crate) fn set_pull(&self) {
        self.pull.store(true, Ordering::SeqCst);
    }

    pub(crate) fn set_mute(&self) {
        self.mute.store(true, Ordering::SeqCst);
    }
    pub(crate) fn set_away(&self) {
        self.away.store(true, Ordering::SeqCst);
    }
    pub(crate) fn set_back(&self) {
        self.away.store(false, Ordering::SeqCst);
    }

    /// The last constant level told, 0 if none.
    pub(crate) fn level(&self) -> i16 {
        self.calls.lock().unwrap().iter().rev().find_map(|&c| level(c)).unwrap_or(0)
    }
    pub(crate) fn forget(&self) {
        self.calls.lock().unwrap().clear();
    }
    /// The strongest constant level told, either way.
    pub(crate) fn strongest(&self) -> i16 {
        self.calls.lock().unwrap().iter().filter_map(|&c| level(c)).map(i16::saturating_abs).max().unwrap_or(0)
    }
    pub(crate) fn pushed(&self) -> bool {
        self.calls.lock().unwrap().iter().any(|&c| level(c).is_some_and(|l| l != 0))
    }
}

/// A `Force` on a made-up device, the window focused: for the screens' tests.
pub(crate) fn made_up() -> (Force, Arc<Device>) {
    let device = Arc::new(Device::default());
    let d = device.clone();
    let open = move |_: &std::path::Path, _| -> Open {
        let d = d.clone();
        Box::new(move || Fake::open(&d))
    };
    let mut force = Force { open: Box::new(open), ..Force::default() };
    force.focus(true);
    (force, device)
}

/// Wait until the device's thread has opened the wheel, or given up on it.
fn opened(out: &Output) {
    let from = Instant::now();
    while out.report().caps.is_none() && out.report().failed.is_none() {
        assert!(from.elapsed() < Duration::from_secs(60), "the wheel did not open in a minute");
        std::thread::sleep(2 * MS);
    }
}

/// A `Force` on a made-up device, a game started.
struct Game {
    force: Force,
    device: Arc<Device>,
    wheel: Steering,
    number: u64,
}

impl Game {
    fn new() -> Game {
        let device = Arc::new(Device::default());
        let d = device.clone();
        let mut force = Force {
            cli: None,
            open: Box::new(move |_, _| {
                let d = d.clone();
                Box::new(move || Fake::open(&d))
            }),
            ..Force::default()
        };
        force.start();
        Game { force, device, wheel: steering(READY), number: 0 }
    }

    /// Game frames for `ms`, the kick byte and the wheel at `at`.
    fn play(&mut self, byte: u8, at: f32, ms: u64) {
        self.wheel.position = Some(at);
        // (The first frame opens a wheel; `ms` count from it being open.)
        self.frame(byte);
        if let Some((_, out)) = self.force.playing.as_ref().and_then(|p| p.out.as_ref()) {
            opened(out);
        }
        let end = Instant::now() + ms as u32 * MS;
        while Instant::now() < end {
            self.frame(byte);
            std::thread::sleep(17 * MS);
        }
    }

    fn frame(&mut self, byte: u8) {
        self.number += 1;
        self.force.frame(self.number, &[byte], true, Some(&self.wheel));
    }

    /// Turned and ramped in.
    fn on(&mut self) {
        self.play(0x57, 0.0, 100);
        self.play(0x57, 0.1, 400);
    }

    fn swing(&mut self, ms: u64) {
        for i in 0..ms / 100 {
            // (Kicks that change sides with it.)
            let (byte, at) = if i % 2 == 0 { (0x57, 0.03) } else { (0x67, -0.03) };
            self.play(byte, at, 100);
            // (With the force off a wheel does not swing on by itself.)
            if self.force.status().state == State::Stopped(Cause::Swing) {
                break;
            }
        }
    }
}

fn driving(line: &str) -> (Joy, romset::Bindings) {
    use crate::joy::source::{Seen, SrcEvent};
    let line = &format!("os = {}\n{line}", romset::bindings::joy::this_os());
    let mut joy = Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
    joy.no_write = true;
    let seen = |id| Seen {
        id,
        name: "Test wheel".into(),
        usb: Some((0x046d, 0xc24f)),
        auto: crate::joy::Class::Named,
        values: Vec::new(),
        has: Vec::new(),
    };
    joy.event(SrcEvent::Connected(seen(0)), Instant::now());
    let reserved = romset::bindings::RESERVED_KEYS;
    let profile = romset::bindings::profile::Profile::parse(line, reserved);
    let game = romset::games::find(GAME).unwrap();
    (joy, romset::Bindings::with_profile(&game.controls, &profile, "", reserved))
}

const KIND: &str = "steer.axis = joy:046d:c24f/a0\n";

#[test]
fn a_wheel_set_up_for_its_kind_of_cabinet_is_found() {
    let (joy, b) = driving(KIND);
    let found = bound(&joy, &b).expect("from the kind's lines");
    assert!(!found.2.twins);
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn two_wheels_alike_do_not_arm() {
    let (mut joy, b) = driving(KIND);
    let mut second = bound(&joy, &b).unwrap().2;
    assert_eq!(second.name, "Test wheel");
    joy.event(
        crate::joy::source::SrcEvent::Connected(crate::joy::source::Seen {
            id: 1,
            name: "Test wheel".into(),
            usb: Some((0x046d, 0xc24f)),
            auto: crate::joy::Class::Named,
            values: Vec::new(),
            has: Vec::new(),
        }),
        Instant::now(),
    );
    second = bound(&joy, &b).unwrap().2;
    assert!(second.twins);
    let mut game = Game::new();
    game.wheel.twins = true;
    game.on();
    assert!(!game.force.live() && !game.device.pushed());
    assert!(game.force.status().refusal.as_ref().is_some_and(|r| r.contains("unplug one")));
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn nothing_until_the_window_has_the_focus() {
    let mut game = Game::new();
    game.on();
    assert!(game.force.live() && !game.device.pushed(), "no word of the focus yet");
    game.force.focus(true);
    game.play(0x57, 0.1, 400);
    assert!(game.device.pushed());
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_replug_while_paused_recovers() {
    let mut game = Game::new();
    game.force.focus(true);
    game.on();
    assert!(game.device.pushed());
    game.force.pause();
    std::thread::sleep(100 * MS);
    // Out and in again under the same name, no frames between.
    game.device.plug.fetch_add(1, Ordering::SeqCst);
    game.play(0x57, 0.1, 200);
    game.device.forget();
    game.play(0x57, 0.1, 200);
    assert!(game.force.live(), "opened anew");
    assert!(!game.device.pushed(), "arming anew");
    game.play(0x57, 0.2, 200);
    let ramping = game.device.level().unsigned_abs();
    assert!(ramping > 0 && ramping < 5000, "fading in: {ramping}");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_replug_does_not_lift_a_swing_stop() {
    let mut game = Game::new();
    game.force.focus(true);
    game.play(0x35, 0.0, 100);
    game.play(0x35, 0.1, 1100);
    game.swing(4000);
    assert_eq!(game.force.status().state, State::Stopped(Cause::Swing));
    assert!(game.force.take_notice().is_some_and(|n| n.contains("swinging")));
    assert_eq!(game.force.take_notice(), None, "said once");
    // Plugged in again as another node: a new output.
    game.device.plug.fetch_add(1, Ordering::SeqCst);
    game.wheel.path = Some("/elsewhere".into());
    game.play(0x57, 0.0, 200);
    game.play(0x57, 0.1, 200);
    game.device.forget();
    game.play(0x57, 0.2, 500);
    assert!(!game.device.pushed());
    assert_eq!(game.force.status().state, State::Stopped(Cause::Swing));
    // Leaving the game lifts it.
    game.force.leave();
    game.force.start();
    game.on();
    assert!(game.device.pushed());
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn an_unset_rotation_counts_wider_for_swings() {
    let mut s = steering(READY);
    (s.rotation, s.position) = (None, Some(0.1));
    assert_eq!((s.degrees(), s.swing_degrees()), (Some(13.5), Some(45.0)));
    // 4 degrees each way at 270, 13 at 900.
    let mut game = Game::new();
    game.wheel.rotation = None;
    game.force.focus(true);
    game.play(0x35, 0.0, 100);
    game.play(0x35, 0.1, 1100);
    game.swing(4000);
    assert_eq!(game.force.status().state, State::Stopped(Cause::Swing));
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn an_error_is_told_on_screen() {
    let mut game = Game::new();
    game.force.focus(true);
    game.device.fail.store(true, Ordering::SeqCst);
    game.on();
    assert!(game.force.take_notice().is_some_and(|n| n.contains("refused")));
    assert_eq!(game.force.status().held, Some(Cause::Error));
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_panic_in_the_output_thread_restores_and_is_not_on() {
    let device = Arc::new(Device::default());
    let d = device.clone();
    let out = Output::start(move || Fake::open(&d), Driver::Pid, Tune::default(), None);
    let frame = |turned| {
        let f = Frame {
            at: Instant::now(),
            push: 1.0,
            centring: 0.0,
            wheel: Some(turned),
            swing: None,
            end: 450.0,
            driven: true,
        };
        out.tell(|i| i.frame = Some(f));
        std::thread::sleep(15 * MS);
    };
    opened(&out);
    frame(0.0);
    (0..20).for_each(|_| frame(10.0));
    assert_eq!(out.report().state, State::Ramping);
    device.panic.store(true, Ordering::SeqCst);
    (0..100).for_each(|_| frame(10.0));
    let r = out.report();
    assert_eq!(r.failed, Some(Failed::Panic));
    assert_eq!((r.state, r.sent), (State::Off, 0.0));
    let last = device.calls.lock().unwrap().iter().rev().find(|c| matches!(c, Call::Auto(_))).copied();
    assert_eq!(last, Some(Call::Auto(u16::MAX)), "autocentre put back");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn after_an_internal_error_nothing_is_turned_on_again() {
    let mut game = Game::new();
    game.force.focus(true);
    game.on();
    game.device.panic.store(true, Ordering::SeqCst);
    game.play(0x55, 0.1, 400);
    assert!(game.force.take_notice().is_some_and(|n| n.contains("Restart reModel")));
    assert!(game.force.broken() && !game.force.stopped());
    game.force.stop_key();
    assert!(game.force.take_notice().is_some_and(|n| n.contains("until reModel is restarted")));
    assert!(!game.force.stopped(), "no row to turn it on again");
    game.force.resume();
    game.device.forget();
    game.on();
    assert!(!game.device.pushed());
    assert_eq!(game.force.offer(), Offer::Not(Why::Broken));
    game.force.begin();
    assert!(game.force.run().is_none(), "no test either");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_wheel_that_will_not_open_is_said_once_and_tried_again_after_a_pause() {
    let mut game = Game::new();
    game.force.focus(true);
    game.device.set_away();
    game.on();
    assert_eq!(game.force.status().failed.as_deref(), Some("no such device"));
    assert_eq!(
        game.force.take_notice().as_deref(),
        Some("Wheel force is off: no such device. See Settings > Controls.")
    );
    game.device.away.store(false, Ordering::SeqCst);
    game.on();
    assert!(!game.device.pushed(), "not by itself");
    game.force.pause();
    game.play(0x57, 0.1, 100);
    assert!(!game.device.pushed(), "arming anew");
    game.play(0x57, 0.2, 300);
    let ramping = game.device.level().unsigned_abs();
    assert!(ramping > 0 && ramping < 8000, "fading in: {ramping}");
    assert_eq!(game.force.status().failed, None);
    assert_eq!(game.force.take_notice(), None);
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_halved_force_is_said_once() {
    let mut game = Game::new();
    game.force.focus(true);
    game.play(0x35, 0.0, 100);
    game.play(0x35, 0.1, 1100);
    let mut said = Vec::new();
    let mut side = 1.0;
    // Swinging, and no longer: halved, not yet stopped.
    for _ in 0..40 {
        side = -side;
        game.play(if side > 0.0 { 0x57 } else { 0x67 }, 0.1 * side, 130);
        said.extend(game.force.take_notice());
        if game.force.status().halved {
            break;
        }
    }
    game.play(0x35, 0.0, 1500);
    said.extend(game.force.take_notice());
    assert!(game.force.status().halved);
    assert_eq!(said.iter().filter(|n| n.contains("halved")).count(), 1, "{said:?}");
    // Still for long enough: back, and that is said too.
    game.play(0x35, 0.0, 2500);
    said.extend(game.force.take_notice());
    assert!(!game.force.status().halved);
    assert!(said.len() == 2 && said[1].contains("back"), "{said:?}");
}

#[test]
fn turning_the_direction_over_under_force_does_not_step_across() {
    let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 1.0, 0.0);
    let before = r.last.push;
    assert!(before > 0.5);
    r.engine.tune.invert = true;
    r.run(TICK_MS);
    let most = SLEW * TICK_MS as f32 / 1000.0;
    assert!(r.last.push <= 0.0 && r.last.push >= -most, "{}", r.last.push);
    r.run(500);
    assert_eq!(r.last.push, -before);
}

#[test]
fn all_forces_together_stay_under_the_cap() {
    for spring in [false, true] {
        let mut r = Rig::new(Tune { strength: 60, ..Tune::default() }, spring, Driver::Logitech);
        r.run(20);
        r.wheel = Some(10.0);
        r.centring = 1.0;
        for push in [0.0, 1.0, 0.0, 0.7, -1.0, 0.3, 1.0] {
            r.push = push;
            r.run(1500);
        }
        let (mut constant, mut other, mut most) = (0.0_f32, 0.0_f32, 0.0_f32);
        for &(_, c) in r.calls() {
            match c {
                Call::Upload(Params::Constant { level, .. }) => constant = f32::from(level).abs() / 32767.0,
                Call::Upload(Params::Spring { saturation, .. }) => other = f32::from(saturation) / 65535.0,
                Call::Stop(Effect::Spring) => other = 0.0,
                Call::Auto(v) => other = f32::from(v) / 65535.0,
                _ => {}
            }
            most = most.max(constant + other);
        }
        assert!(most > 0.59 && most <= 0.601, "spring {spring}: {most}");
    }
}

#[test]
fn the_g920_and_g923_get_no_force_yet() {
    for p in [0xc262, 0xc266, 0xc267, 0xc26e] {
        assert!(classify(Some((0x046d, p))).unwrap_err().to_string().contains("rumble"), "{p:04x}");
    }
}

#[test]
fn a_wheel_with_force_gets_no_rumble() {
    let mut f = Force::default();
    let g29 = (0x046d, 0xc24f);
    assert!(f.has_wheel(g29, true) && !f.has_wheel(g29, false) && !f.has_wheel((0x054c, 0x09cc), true));
    f.cli = Some(true);
    assert!(f.has_wheel(g29, false));
    f.cli = Some(false);
    assert!(!f.has_wheel(g29, true));
}

#[test]
fn the_stop_key_is_no_game_s_key() {
    assert!(romset::bindings::RESERVED_KEYS.contains(&format!("{STOP_KEY:?}").as_str()));
}

#[test]
fn a_wheel_the_player_does_not_feel_never_passes() {
    let mut t = PushTest::default();
    let first = t.step();
    t.answer(-9.0, None);
    assert_eq!(t.step(), first, "pushed again");
    for moved in [-9.0, -9.0] {
        t.answer(moved, None);
    }
    assert!(matches!(t.step(), Step::Failed(_)), "{:?}", t.step());
}

/// A seat that records what was kept and waited.
#[derive(Default)]
struct Sat {
    kept: Vec<Saved>,
    waits: Vec<Duration>,
}

impl Seat for Sat {
    fn degrees(&mut self) -> Option<f32> {
        Some(0.0)
    }
    fn wait(&mut self, time: Duration) {
        self.waits.push(time);
    }
    fn keep(&mut self, saved: Saved) -> Result<(), String> {
        self.kept.push(saved);
        Ok(())
    }
}

#[test]
fn a_retest_clears_the_pass_and_warns_before_every_push() {
    let device = Arc::new(Device::default());
    let out = Output::start(move || Fake::open(&device), Driver::Logitech, Tune::default(), None);
    let (mut seat, mut said) = (Sat::default(), Vec::new());
    // Abandoned after the first answer.
    assert!(ask(&out, READY, &mut seat, &mut "yes\nl\n".as_bytes(), &mut said).is_err());
    assert_eq!(seat.kept, [Saved { tested: false, ..READY }]);
    let said = String::from_utf8(said).unwrap();
    assert_eq!(said.matches("Hands back on the wheel").count(), 2);
    assert!(seat.waits.len() == 2 && seat.waits.iter().all(|w| *w >= Duration::from_secs(3)));
    let at = |what: &str| said.find(what).unwrap();
    assert!(at("Hands back") < at("Pushing left"));
    // Not started: nothing is touched.
    let mut seat = Sat::default();
    assert!(ask(&out, READY, &mut seat, &mut "no\n".as_bytes(), &mut Vec::new()).is_err());
    assert!(seat.kept.is_empty());
}

// `indy500` as its bytes have it (docs/force-feedback.md, section 7.3).

const ROAD: [u8; 4] = [0xb0, 0xa0, 0x35, 0x35];
const GRASS: [u8; 4] = [0xb7, 0xa3, 0x40, 0x40];

fn hit(side: u8) -> Vec<u8> {
    [4, 3, 3, 2, 2, 1, 1, 0].iter().map(|n| side | n).collect()
}

#[test]
fn t14_indy500_a_hit_a_scrape_and_a_lap() {
    let mut game = Indy500::default();
    let lap: Vec<(f32, f32)> = (0..400).map(|i| game.frame(&[ROAD[i % 4]])).collect();
    assert!(lap.iter().skip(2).all(|&v| v == (0.0, 5.0 / 7.0)), "centring never flickers");
    let shape: Vec<f32> = hit(0x50).iter().map(|&b| game.frame(&[b]).0).collect();
    let sevenths = |s: f32| [4.0, 3.0, 3.0, 2.0, 2.0, 1.0, 1.0, 0.0].map(|n| s * n / 7.0);
    assert_eq!(shape, sevenths(-1.0), "a wall on the right pushes left");
    let shape: Vec<f32> = hit(0x60).iter().map(|&b| game.frame(&[b]).0).collect();
    assert_eq!(shape, sevenths(1.0));
    // Kicks don't count against the centring.
    assert_eq!(game.frame(&[0x35]).1, 5.0 / 7.0);
    let grass: Vec<f32> = (0..24).map(|i| game.frame(&[GRASS[i % 4]]).1).collect();
    assert!(grass[..6].iter().all(|&c| c > 0.0) && grass[8..].iter().all(|&c| c == 0.0), "{grass:?}");
    assert_eq!(game.frame(&[0x30]), (0.0, 0.0));
    (0..30).for_each(|i| {
        game.frame(&[ROAD[i % 4]]);
    });
    // A scrape: 24 kicks of every 28.
    let scrape: Vec<f32> = (0..280).map(|i| game.frame(&[if i % 28 < 24 { 0x54 } else { ROAD[i % 4] }]).0).collect();
    assert_eq!(scrape[0], -4.0 / 7.0);
    let late: Vec<f32> = scrape[112..].iter().copied().filter(|&p| p != 0.0).collect();
    assert!(late.iter().all(|&p| p == -4.0 / 7.0 * 0.6), "{late:?}");
    // One missed byte keeps the push; two do not.
    game.frame(&[0x64]);
    assert!(game.frame(&[]).0 > 0.0);
    assert_eq!(game.frame(&[]).0, 0.0);
}

/// Run the wheel under `force` for `seconds`, `force` given the wheel's angle
/// every game frame; returns the angles each millisecond.
fn swing(wheel: &mut Wheel, seconds: f32, hands: Hands, mut force: impl FnMut(f32) -> Command) -> Vec<f32> {
    let mut command = Command::default();
    (0..(seconds / STEP) as u32)
        .map(|ms| {
            if ms.is_multiple_of(17) {
                command = force(wheel.angle);
            }
            wheel.step(command, hands);
            wheel.angle
        })
        .collect()
}

/// The Windows starting centring, a steep spring up to its level: nobody
/// holding, it does not go on swinging on a wheel with a gear's friction, and
/// comes back from no nearer than friction holds it.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn windows_centring_comes_to_rest() {
    let most = f32::from(Limits::of(true).centring) / 100.0 * CENTRING_MAX;
    assert!((most - 0.15).abs() < 1e-6);
    let on = |centring| move |_| Command { state: State::On, on: true, push: 0.0, centring };
    // Turned over its range, degrees; the road asks 5/7 of the most.
    for (turns, centring) in [(270.0, most), (900.0, most), (270.0, most * 5.0 / 7.0), (900.0, most * 5.0 / 7.0)] {
        // (The whole of the force at the end of travel, the steepest.)
        let full_at = centring * turns / 2.0;
        let wheel = |late: usize, friction: f32, damping: f32, from: f32| {
            let mut w = Wheel::new(false, late);
            (w.friction, w.damping, w.full_at, w.late, w.angle) = (friction, damping, full_at, late, from);
            if friction < 0.1 {
                w.inertia = 0.015;
            }
            w
        };
        for late in [10, 50, 100] {
            for (friction, damping) in [(0.17, 0.02), (0.02, 0.02), (0.02, 0.005)] {
                let mut w = wheel(late, friction, damping, 90.0);
                let angles = swing(&mut w, 20.0, Hands::Off, on(centring));
                let rest = angles[18_000..].iter().fold((f32::MAX, f32::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
                println!(
                    "{turns} deg, centring {centring:.3} (full at {full_at:.0}), late {late} ms, friction {friction}, \
                     damping {damping}: last 2 s {:.1} to {:.1}",
                    rest.0, rest.1
                );
                if friction > 0.1 {
                    assert!(rest.1 - rest.0 < 2.0 && rest.1.abs() < 45.0, "{turns}: swinging or out: {rest:?}");
                }
            }
        }
        let starts = (1..90).find(|&d| {
            let mut w = wheel(10, 0.17, 0.02, d as f32);
            let angles = swing(&mut w, 1.0, Hands::Off, on(centring));
            angles.last().is_some_and(|&a| a < d as f32 - 0.5)
        });
        println!("{turns} deg, centring {centring:.3}: comes back from {starts:?} degrees out");
    }
}

#[test]
fn t16_hands_off_it_comes_to_rest() {
    for strong in [false, true] {
        for delay in [10, 30, 50] {
            // `indy500` at its most: full centring, and after a kick. (The
            // strong wheel is a direct drive's numbers, so at its limits.)
            let (most, centring) = if strong { (0.15, 0.05) } else { (STRENGTH_MAX as f32 / 100.0, CENTRING_MAX) };
            for push in [0.0, most] {
                let mut wheel = Wheel::new(strong, delay);
                wheel.angle = 20.0;
                let mut frames = 0;
                let angles = swing(&mut wheel, 4.0, Hands::Off, |_| {
                    frames += 1;
                    let push = if frames < 8 { push } else { 0.0 };
                    Command { state: State::On, on: true, push, centring }
                });
                let rest = &angles[3000..];
                let (lo, hi) = rest.iter().fold((f32::MAX, f32::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
                assert!(hi - lo < 2.0, "strong {strong}, delay {delay}, push {push}: {lo} to {hi}");
            }
        }
    }
}

/// Past those limits the strong wheel swings for some seconds, hands off, and
/// comes to rest: a swing that dies down is left to, not stretched.
#[test]
fn t16_a_dying_swing_is_left_alone() {
    let mut r = Rig::on(Tune { strength: STRENGTH_MAX, ..Tune::default() }, 0.0, 1.0);
    let mut wheel = Wheel::new(true, 40);
    wheel.angle = 30.0;
    for _ in 0..6000 {
        r.wheel = Some(10.0 + wheel.angle);
        r.step();
        assert_eq!(r.last.centring, CENTRING_MAX);
        wheel.step(r.last, Hands::Off);
    }
    assert!(wheel.angle.abs() < 2.0, "{}", wheel.angle);
}

#[test]
fn t17_a_wrong_sign_is_caught_and_would_run_away() {
    // A stand-in for a game whose force follows the wheel back to the centre.
    let servo =
        |angle: f32| Command { state: State::On, on: true, push: (-angle / 90.0).clamp(-0.3, 0.3), centring: 0.0 };
    for reversed in [false, true] {
        let mut wheel = Wheel::new(false, 10);
        (wheel.angle, wheel.reversed) = (20.0, reversed);
        let angles = swing(&mut wheel, 6.0, Hands::Off, servo);
        assert_eq!(angles.iter().any(|a| a.abs() >= 450.0), reversed);
    }
    // The push test on the same wheel says to reverse it.
    for reversed in [false, true] {
        let mut test = PushTest::default();
        while let Step::Pulse { side, level } = test.step() {
            let mut wheel = Wheel::new(false, 10);
            wheel.reversed = reversed;
            let push = if side == Side::Left { -level } else { level };
            let angles = swing(&mut wheel, 0.8, Hands::Light(0.0), |_| Command {
                state: State::On,
                on: true,
                push,
                centring: 0.0,
            });
            let moved = angles.last().copied().unwrap();
            test.answer(moved, (moved.abs() > 2.0).then_some(if moved > 0.0 { Side::Right } else { Side::Left }));
        }
        assert_eq!(test.step(), Step::Passed { invert: reversed });
    }
}

#[test]
fn the_push_test_refuses() {
    let run = |answers: &[(f32, Option<Side>)]| {
        let mut t = PushTest::default();
        answers.iter().for_each(|&(moved, saw)| t.answer(moved, saw));
        t.step()
    };
    use Side::{Left, Right};
    assert_eq!(run(&[(-9.0, Some(Left)), (9.0, Some(Right))]), Step::Passed { invert: false });
    assert_eq!(run(&[(0.0, Some(Right)), (0.0, Some(Left))]), Step::Passed { invert: true });
    assert!(matches!(run(&[(9.0, Some(Right)), (9.0, Some(Right))]), Step::Failed(w) if w.contains("same way")));
    assert!(matches!(run(&[(9.0, Some(Left))]), Step::Failed(w) if w.contains("disagree")));
    assert!(matches!(run(&[(1.0, None); 3]), Step::Failed(w) if w.contains("not move")));
    assert_eq!(run(&[(0.0, None)]), Step::Pulse { side: Left, level: 0.25 });
    assert_eq!(run(&[(0.0, None), (-3.0, Some(Left))]), Step::Pulse { side: Right, level: 0.25 });
}

#[test]
fn t18_light_hands_in_a_corner() {
    for push in [1.0, -1.0] {
        for delay in [10, 50] {
            let mut r = Rig::on(Tune { strength: STRENGTH_MAX, ..Tune::default() }, 0.0, 1.0);
            let mut wheel = Wheel::new(false, delay);
            let mut frames = Vec::new();
            for ms in 0..3000u64 {
                r.push = if ms > 200 { push } else { 0.0 };
                r.wheel = Some(10.0 + wheel.angle);
                r.step();
                wheel.step(r.last, Hands::Light(0.0));
                if ms.is_multiple_of(17) {
                    frames.push(wheel.angle);
                }
            }
            assert!(frames.last().unwrap().abs() > 5.0, "it does turn");
            let most = frames.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
            assert!(most < 5.0, "{push} {delay}: {most} degrees in a frame");
        }
    }
}

/// A `--ff-log` of `indy500` through the mapping and the made-up wheel:
/// `REMODEL_WHEEL_REPLAY=FILE`. Logs from before the wheel fields work too.
#[test]
#[ignore = "give it a log: REMODEL_WHEEL_REPLAY=FILE"]
fn replay_a_log() {
    let path = std::env::var("REMODEL_WHEEL_REPLAY").expect("REMODEL_WHEEL_REPLAY");
    let text = std::fs::read_to_string(&path).expect("the log");
    let mut game = Indy500::default();
    let mut r = Rig::new(Tune::default(), false, Driver::Logitech);
    r.run(20);
    let mut wheel = Wheel::new(false, 20);
    let (mut lines, mut most, mut furthest) = (0, 0.0f32, 0.0f32);
    for line in text.lines() {
        let field = |name: &str| line.split(' ').find_map(|f| f.strip_prefix(name));
        let Some(raw) = field("raw=") else { continue };
        let cmds: Vec<u8> = raw.split(',').filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
        (r.push, r.centring) = game.frame(&cmds);
        r.driven = field("driven=") != Some("no");
        for _ in 0..17 {
            r.wheel = Some(10.0 + wheel.angle);
            r.step();
            wheel.step(r.last, Hands::Light(0.0));
        }
        (lines, most, furthest) = (lines + 1, most.max(r.last.push.abs()), furthest.max(wheel.angle.abs()));
    }
    println!("{lines} frames: most force {most:.2} of full, the wheel at most {furthest:.1} degrees out");
}

// With the game itself (`make wheel-rom-test`).

/// Run `indy500` for `frames` with `script`, each frame's bytes and whether
/// it is driven given to `each` when `tapped`; returns the state hash. None
/// (with a line) without the ROM.
fn play(script: &str, frames: u64, tapped: bool, mut each: impl FnMut(u64, &[u8], bool)) -> Option<u64> {
    let game = romset::games::find(GAME).unwrap();
    let rom = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom"));
    let roms = match romset::RomSet::load(game, rom, false) {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: no {GAME} ROM ({e})");
            return None;
        }
    };
    let script = model2::input::InputScript::parse(script, &game.controls).unwrap();
    let mut m = model2::Machine::new(&roms);
    m.enable_jit_with(model2::jit::Config::default(), None).expect("the JIT");
    m.bus.geo.set_mode(model2::geo::GeoMode::Native);
    if tapped {
        m.bus.ff_tap = Some(Vec::new());
    }
    let mut last = m.frames;
    script.apply(last, &mut m.bus);
    while m.frames < frames {
        m.run_slice(u64::MAX / 2).expect("the machine");
        if m.frames == last {
            continue;
        }
        last = m.frames;
        if tapped {
            let cmds = m.bus.ff_tap.as_mut().map(std::mem::take).unwrap_or_default();
            let driven = driven(|at, n| m.bus.peek(at, n));
            each(last, &cmds, driven);
        }
        script.apply(last, &mut m.bus);
    }
    Some(m.bus.state_hash())
}

/// The game's frames through the mapping and the engine, the wheel turned at
/// the start so that only the game decides.
fn through(script: &str, frames: u64, mut each: impl FnMut(u64, &[u8], &Command)) -> Option<u64> {
    let mut game = Indy500::default();
    let mut engine = Engine::new(Tune { strength: STRENGTH_MAX, ..Tune::default() });
    let start = Instant::now();
    let mut ms = 0;
    play(script, frames, true, |n, cmds, driven| {
        let (push, centring) = game.frame(cmds);
        for _ in 0..2 {
            ms += 8;
            let now = start + Duration::from_millis(ms);
            let wheel = Some(if n < 10 { 0.0 } else { 10.0 });
            engine.frame(Frame { at: now, push, centring, wheel, swing: wheel, end: 450.0, driven });
            each(n, cmds, &engine.tick(now));
        }
    })
}

#[test]
#[ignore = "needs the ROM: make wheel-rom-test"]
fn t15_attract_and_the_test_menu_say_nothing() {
    // 30,000 frames of attract, then the test menu: down its items, into one
    // and out again.
    let mut script = String::from("test@30000-30030");
    for i in 0..40 {
        let at = 30500 + i * 300;
        script += &format!(",service@{at}-{},test@{}-{}", at + 10, at + 100, at + 110);
    }
    let mut frames = 0;
    let done = through(&script, 45_000, |n, _, c| {
        assert!(!c.on && c.push == 0.0 && c.centring == 0.0, "frame {n}: {c:?}");
        frames = n;
    });
    assert!(done.is_none() || frames >= 44_999);
}

/// A race: a clean stretch, then into the walls. The bytes and the forces.
#[test]
#[ignore = "needs the ROM: make wheel-rom-test"]
fn t14_indy500_the_game_itself() {
    let script = "coin-start,gas=0xff@2300-9000,wheel=0x20@3600-3900";
    let (mut walls, mut centred, mut flicker, mut last) = (0, 0, 0, 0.0);
    let (mut left, mut right) = (false, false);
    let done = through(script, 9000, |n, cmds, c| {
        for &b in cmds {
            match b >> 4 {
                // (The push of the frame, once ramped in.)
                5 if b & 7 > 0 && n > 2600 => (walls, left) = (walls + 1, left || c.push < 0.0),
                6 if b & 7 > 0 && n > 2600 => (walls, right) = (walls + 1, right || c.push > 0.0),
                _ => {}
            }
        }
        centred += u32::from(c.centring > 0.0);
        flicker += u32::from(c.centring > 0.0 && last == 0.0 && n > 3000);
        last = c.centring;
    });
    if done.is_some() {
        println!("kick frames {walls}, centred ticks {centred}, centring came back {flicker} times; left {left}, right {right}");
        assert!(walls > 0 && centred > 1000 && (left || right) && flicker < 20);
    }
}

#[test]
#[ignore = "needs the ROM: make wheel-rom-test"]
fn t19_the_machine_is_the_same_with_and_without() {
    let script = "coin-start,gas=0xff@2300-9000,wheel=0x20@3600-3900";
    let mut forces = 0;
    let with = through(script, 5000, |_, _, c| forces += u32::from(c.on));
    let without = play(script, 5000, false, |_, _, _| {});
    assert_eq!(with, without);
    if with.is_some() {
        assert!(forces > 100, "it did play");
    }
}

#[test]
fn a_failed_open_s_notice_is_the_reason_s_first_sentence() {
    let why = "No permission to write to the wheel. Log in at the computer itself (/dev/input/event5)";
    assert_eq!(open_notice(why), "Wheel force is off: no permission to write to the wheel. See Settings > Controls.");
}

#[test]
fn a_menu_key_from_a_file_is_not_the_stop_key() {
    let keys =
        ["Enter", "Space", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown"];
    for key in keys {
        let mut s = Saved::default();
        assert!(s.parse("wheel_stop", &format!("key:{key}")), "{key}");
        assert_eq!(s.stop, Stop::F10, "{key}");
    }
    let mut s = Saved::default();
    assert!(s.parse("wheel_stop", "key:KeyK"));
    assert_eq!(s.stop, Stop::Key(winit::keyboard::KeyCode::KeyK));
}

#[cfg(target_os = "linux")]
#[test]
fn a_hand_written_stop_button_keeps_its_code_and_is_named_by_number() {
    for (code, name) in [(288, "Button 1"), (303, "Button 16"), (704, "Button 17"), (310, "Button 310")] {
        let mut s = Saved::default();
        assert!(s.parse("wheel_stop", &format!("button:{code}:0")));
        assert_eq!(s.stop.name(), name);
        assert!(s.text().contains(&format!("wheel_stop = button:{code}:0")), "{}", s.text());
    }
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_race_s_log_says_what_force_waits_for_and_when_it_is_first_sent() {
    use super::run::LOGGED;
    let mut game = Game::new();
    game.device.set_delay(300);
    game.force.focus(true);
    LOGGED.with_borrow_mut(Vec::clear);
    let mut n = 0;
    let mut until = |game: &mut Game, byte: u8, at: f32, driven: bool, line: &str| {
        let from = Instant::now();
        while !LOGGED.with_borrow(|l| l.iter().any(|l| l.contains(line))) {
            assert!(from.elapsed() < Duration::from_secs(60), "{line:?} not in {:?}", LOGGED.with_borrow(Clone::clone));
            n += 1;
            game.wheel.position = Some(at);
            game.force.frame(n, &[byte], driven, Some(&game.wheel));
            std::thread::sleep(17 * MS);
        }
    };
    until(
        &mut game,
        0x57,
        0.0,
        false,
        "game: force is on, strength 30%, centring 100%: waits for the wheel to be turned and the race to run",
    );
    until(&mut game, 0x57, 0.1, false, "waits for the race to run");
    until(&mut game, 0x57, 0.1, true, "game: first force sent: the game asks push -100%");
    until(&mut game, 0x57, 0.1, true, ": ready");
    game.wheel.saved.on = false;
    until(&mut game, 0x57, 0.1, true, "game: force is off: turned off in the settings");
}
