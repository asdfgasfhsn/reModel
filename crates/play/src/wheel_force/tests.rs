//! The spec's tests that need no device (1-7, 14-18), and a few more.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION};
use super::cli::{ask, Seat};
use super::device::classify_on;
use super::engine::*;
use super::feel::{shaped, slew};
use super::output::{Failed, Output};
use super::push_test::{PushTest, Side, Step};
use super::sender::Sender;
use super::sim::{Hands, Wheel, STEP};
use super::*;
use crate::joy::devices::DeviceFile;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);
const TICK_MS: u64 = 4;
/// The rig's wheel: 900 degrees, 270 of them the game's.
const HALF_TURN: f32 = 450.0;
const STEPS: f32 = 112.0 * 900.0 / 270.0;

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
    fn new() -> Recorder {
        let caps = Caps { constant: true, autocentre: true, effects: 4, own_pull: false };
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
    /// What the game told its board, sent as a frame every 17 ms while
    /// `frames`.
    board: Commands,
    /// What a game asks, in place of that.
    asks: Option<games::Asks>,
    /// Degrees.
    wheel: Option<f32>,
    driven: bool,
    present: bool,
    frames: bool,
    last: Command,
}

impl Rig {
    fn new(tune: Tune, driver: Driver) -> Rig {
        let recorder = Recorder::new();
        Rig {
            engine: Engine::new(tune),
            now: recorder.now,
            sender: Sender::new(recorder, driver),
            ms: 0,
            board: told(&[0x73]),
            asks: None,
            wheel: Some(0.0),
            driven: true,
            present: true,
            frames: true,
            last: Command::default(),
        }
    }

    /// Turned, driven and ramped in, the game's last byte being `byte`.
    fn on(tune: Tune, byte: u8) -> Rig {
        let mut r = Rig::new(tune, Driver::Logitech);
        r.run(20);
        r.wheel = Some(10.0);
        r.board.command(byte);
        r.run(1500);
        r
    }

    fn step(&mut self) {
        self.ms += 1;
        self.now += MS;
        if self.frames && self.ms.is_multiple_of(17) {
            let f = Frame {
                at: self.now,
                asks: self.asks.unwrap_or(self.board.into()),
                wheel: self.wheel,
                steps: STEPS,
                driven: self.driven,
                present: self.present,
            };
            self.engine.frame(f);
        }
        if self.ms.is_multiple_of(TICK_MS) {
            self.last = self.engine.tick(self.now, self.wheel.map(|w| w / HALF_TURN));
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

pub(crate) fn told(bytes: &[u8]) -> Commands {
    let mut c = Commands::default();
    bytes.iter().for_each(|&b| c.command(b));
    c
}

/// A push of the motor's `power` (of 63) at `strength` percent, no floor, as
/// a level.
fn level_of(power: f32, strength: u8) -> i16 {
    (shaped(power / 63.0, 0.0, f32::from(strength) / 100.0) * 32767.0).round() as i16
}

fn steering(saved: Saved) -> Steering {
    Steering {
        id: 1,
        name: "Test wheel".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        lock: 270,
        saved,
        calibrated: true,
        position: Some(0.0),
        // (As a wheel that is set up has it: the first, all Windows takes.)
        axis: Some(Axis { code: 0, min: -1.0, max: 1.0, centre: 0.0, inverted: false }),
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

/// Finding 9: the last step before the device holds the cap by itself.
#[test]
fn the_sender_keeps_the_cap_and_sends_no_nonsense() {
    let cap = 32767;
    let sent = |push: f32| {
        let mut s = Sender::new(Recorder::new(), Driver::Logitech);
        s.apply(&Command { state: State::On, on: true, push }, Instant::now()).unwrap();
        s.backend.calls.iter().rev().find_map(|c| level(c.1)).unwrap()
    };
    assert_eq!([0.3, 0.7, 5.0, -5.0].map(sent), [-9830, -22937, -cap, cap]);
    assert_eq!([f32::NAN, f32::INFINITY, f32::NEG_INFINITY].map(sent), [0, 0, 0]);
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for v in odd {
        assert_eq!((slew(0.1, v, 0.1), slew(v, 0.1, 0.1)), (0.0, 0.0), "{v}");
    }
}

/// Finding 9: a script or a recording has no wheel, whoever's settings say so.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn played_back_inputs_open_no_wheel() {
    let (mut f, opens) = counted(None);
    f.scripted();
    f.focus(true);
    f.start(crate::wheel_force::games::find("indy500").unwrap());
    let end = Instant::now() + 500 * MS;
    for n in 0.. {
        f.frame(n, told(&[0x54]), (true, true), Some(&steering(READY)));
        std::thread::sleep(5 * MS);
        if f.status().failed.is_some() || Instant::now() > end {
            break;
        }
    }
    assert!(f.status().failed.as_ref().is_some_and(|e| e.contains("played back")), "{:?}", f.status().failed);
    assert_eq!(opens.load(Ordering::SeqCst), 0);
}

/// Finding 8: only the axis that is read is steered by.
#[test]
fn windows_reads_the_first_axis_only() {
    let on = |code| Steering {
        axis: Some(Axis { code, min: -1.0, max: 1.0, centre: 0.0, inverted: false }),
        ..steering(READY)
    };
    assert!(on(1).not_x(true) && !on(0).not_x(true) && !on(1).not_x(false));
    // (Which one is not known.)
    assert!(Steering { axis: None, ..steering(READY) }.not_x(true));
}

/// Finding 9: ticks so slow that the guard's times are wrong: no force until a
/// pause. (Without the force they may be quick again: it must not come and go.)
#[test]
fn slow_ticks_give_no_force_until_a_pause() {
    let (mut now, mut e) = (Instant::now(), Engine::new(Tune::default()));
    let mut run = |ms: u32, times: u32, paused: bool| {
        let mut last = Command::default();
        for i in 0..times {
            now += ms * MS;
            let wheel = Some(if i == 0 { 0.0 } else { 40.0 });
            let board = told(&[0x35]);
            e.frame(Frame { at: now, asks: board.into(), wheel, steps: STEPS, driven: true, present: true });
            e.paused = paused;
            last = e.tick(now, Some(0.1));
        }
        last
    };
    assert!(run(4, 500, false).push < -0.05);
    assert!(run(8, 250, false).push < -0.05);
    // (Writes of 16 ms.)
    assert!(run(20, 500, false).push < -0.05);
    let slow = run(40, 150, false);
    assert_eq!(slow, Command { state: State::Stopped(Cause::Slow), ..Command::default() });
    assert!(!run(4, 800, false).on);
    run(4, 10, true);
    assert!(run(4, 500, false).push < -0.05);
}

/// The same on the output's own thread: each write takes 16 ms.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn slow_writes_do_not_switch_the_force_off() {
    let mut g = Game::new();
    g.device.write.store(16, Ordering::SeqCst);
    g.force.focus(true);
    g.play(0x35, 0.0, 100);
    let from = Instant::now();
    while from.elapsed() < 4000 * MS {
        // (Never the same pull twice.)
        g.wheel.position = Some(0.05 + 0.03 * (from.elapsed().as_secs_f32() * 3.0).sin());
        g.frame(0x35);
        std::thread::sleep(5 * MS);
    }
    assert_eq!(g.force.status().state, State::On);
    assert_ne!(g.device.level(), 0);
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
    reversed: None,
    invert: false,
    known: false,
    strength: None,
    strength_auto: None,
    min: 0,
    stop: Stop::F10,
    previews: games::NONE,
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
        f.start(crate::wheel_force::games::find("indy500").unwrap());
        for n in 0..3 {
            f.frame(n, told(&[0x54]), (true, true), s.as_ref());
        }
        assert_eq!((opens.load(Ordering::SeqCst), f.live()), (0, false), "case {i}");
    }
    let (mut f, opens) = counted(None);
    f.frame(0, told(&[0x54]), (true, true), Some(&base));
    assert_eq!(opens.load(Ordering::SeqCst), 0, "no game started");
    f.start(crate::wheel_force::games::find("indy500").unwrap());
    f.frame(0, told(&[0x54]), (true, true), Some(&base));
    assert_eq!(opens.load(Ordering::SeqCst), usize::from(supported()));
}

fn pushes(invert: bool) -> Vec<i16> {
    let mut r = Rig::on(Tune { invert, ..Tune::default() }, 0x10);
    [0x54u8, 0x64]
        .iter()
        .map(|&b| {
            r.board.command(b);
            r.run(100);
            r.playing()
        })
        .collect()
}

#[test]
fn t02_kicks_go_the_right_way() {
    let v = pushes(false);
    assert!(v[0] > 0 && v[1] == -v[0], "{v:?}");
    assert_eq!(v[0], level_of(22.0, STRENGTH_DEFAULT));
    let r = Rig::on(Tune::default(), 0x54);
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
fn the_push_test_learns_the_floor() {
    let run = |answers: &[(f32, Option<Side>)]| {
        let mut t = PushTest::default();
        answers.iter().for_each(|&(moved, saw)| t.answer(moved, saw));
        t.floor()
    };
    use Side::{Left, Right};
    // Still at 15, moved at 25; still at 25 too, moved at 35 (15 at most).
    assert_eq!(run(&[(0.0, None), (-70.0, Some(Left)), (70.0, Some(Right))]), 15);
    assert_eq!(run(&[(0.0, None), (1.0, None), (-9.0, Some(Left))]), 15);
    // Moved at the first push, or never read: none.
    assert_eq!(run(&[(-9.0, Some(Left)), (9.0, Some(Right))]), 0);
    assert_eq!(run(&[(0.0, None), (0.0, Some(Left)), (0.0, Some(Right))]), 0);
    // One way at 15, the other only at 25: they disagree, none.
    assert_eq!(run(&[(-9.0, Some(Left)), (0.0, None), (9.0, Some(Right))]), 0);
}

/// Which way a wheel goes is known once its axis was seen to go as the player
/// saw it, and from a pass of before that was kept by its floor.
#[test]
fn the_push_test_knows_a_wheel_it_measured() {
    use Side::{Left, Right};
    let run = |answers: &[(f32, Option<Side>)]| {
        let mut t = PushTest::default();
        answers.iter().for_each(|&(moved, saw)| t.answer(moved, saw));
        t.known()
    };
    assert!(run(&[(0.0, None), (-70.0, Some(Left)), (70.0, Some(Right))]));
    assert!(!run(&[(0.0, Some(Left)), (0.0, Some(Right))]), "never read");
    let passed = Saved { tested: true, ..Saved::default() };
    assert!(!passed.tune().known);
    assert!(Saved { min: 15, ..passed }.tune().known && Saved { known: true, ..passed }.tune().known);
    assert!(!Saved { tested: false, known: true, min: 15, ..passed }.tune().known);
    let mut read = Saved::default();
    for line in (Saved { known: true, ..passed }).text().lines() {
        let (k, v) = line.split_once(" = ").unwrap();
        assert!(read.parse(k, v));
    }
    assert!(read.known);
}

#[test]
fn a_chosen_strength_is_told_from_our_own() {
    assert_eq!(Saved::default().tune().strength, 50);
    // The player's own, and not a release's unmarked default on Windows.
    let saved = |strength, auto: bool| Saved { strength, strength_auto: auto.then_some(true), ..Saved::default() };
    let own = Saved { strength_auto: Some(false), ..saved(Some(30), false) };
    assert_eq!(own.chosen_strength(true), Some(30));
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
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -7.0, 450.0, -450.0];
    for strength in [0, 30, 60, 100, 101, 200, 255] {
        let mut r = Rig::new(Tune { strength, min: 255, invert: false, known: false }, Driver::Logitech);
        r.run(20);
        r.wheel = Some(10.0);
        r.run(1200);
        for b in 0..=255u8 {
            r.board.command(b);
            r.wheel = Some(f32::from(b) * 3.0 - 380.0);
            r.run(17);
        }
        r.board = told(&[0x7f, 0x67, 0xa7, 0xb7]);
        for v in odd {
            r.wheel = Some(v);
            r.run(1200);
        }
        let limit = (f32::from(strength.min(100)) / 100.0 * 32767.0).round() as i16;
        let levels: Vec<i16> = r.calls().iter().filter_map(|c| level(c.1)).collect();
        assert!(levels.iter().all(|l| l.abs() <= limit), "{strength}");
        assert!(strength == 0 || levels.iter().any(|l| l.abs() > limit / 2), "{strength}");
        assert!(r.calls().iter().all(|c| !matches!(c.1, Call::Auto(v) if v != 0)));
    }
}

#[test]
fn t05_random_targets_keep_the_slew_and_the_rates() {
    for (driver, most) in [(Driver::Logitech, 251), (Driver::HidPp, 60)] {
        let mut r = Rig::new(Tune { strength: STRENGTH_MAX, ..Tune::default() }, driver);
        r.run(20);
        r.wheel = Some(10.0);
        let mut seed = 0x2545_f491u32;
        let mut before = 0.0f32;
        for ms in 0..60_000u64 {
            if ms.is_multiple_of(17) {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                r.board.command((seed % 256) as u8);
            }
            r.step();
            if ms.is_multiple_of(TICK_MS) {
                let v = r.last.push;
                assert_eq!(v, slew(before, v, SLEW * 0.004 + 1e-4), "{before} to {v}");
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
    let ways: [Way; 5] = [
        ("pause", |r| (r.frames, r.engine.paused) = (false, true), Some(|r| r.frames = true)),
        ("focus", |r| r.engine.unfocused = true, Some(|r| r.engine.unfocused = false)),
        ("not driven", |r| r.driven = false, Some(|r| r.driven = true)),
        ("key", |r| r.engine.held = Some(Cause::Key), None),
        ("error", |r| r.engine.held = Some(Cause::Error), None),
    ];
    for (name, stop, resume) in ways {
        let mut r = Rig::on(Tune::default(), 0x67);
        let full = r.playing();
        assert!(full != 0, "{name}");
        let (mark, at) = (r.calls().len(), r.now);
        stop(&mut r);
        r.run(50);
        let after = &r.calls()[mark..];
        let zero = after.iter().position(|c| level(c.1) == Some(0)).unwrap_or_else(|| panic!("{name}: no zero"));
        assert!(after[zero].0 - at <= 50 * MS, "{name}");
        let stopped = after.iter().position(|c| c.1 == Call::Stop(Effect::Constant));
        assert!(stopped.is_some_and(|s| s > zero), "{name}");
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

/// F76: a state loaded or a reset: nothing at once, then faded in, from a
/// board whose movement starts anew.
#[test]
fn t11_a_loaded_state_fades_in_again() {
    let mut r = Rig::on(Tune::default(), 0x35);
    let full = r.playing();
    assert!(full != 0);
    r.engine.restart();
    r.run(8);
    assert!(r.playing().abs() < full.abs() / 20, "{}", r.playing());
    r.run(500);
    assert!(r.playing().abs() < full.abs() * 2 / 3);
    r.run(700);
    assert_eq!(r.playing(), full);
}

/// F89: nobody there: out over a second, and back over one.
#[test]
fn nobody_at_the_pedals_fades_the_force_out() {
    let mut r = Rig::on(Tune::default(), 0x57);
    let full = r.playing();
    r.present = false;
    r.run(500);
    assert!(r.playing() > full / 3 && r.playing() < full * 2 / 3, "{}", r.playing());
    // (Back before it is gone: from there.)
    r.present = true;
    r.run(600);
    assert_eq!(r.playing(), full);
    r.present = false;
    r.run(1100);
    assert_eq!((r.playing(), r.last.state), (0, State::Stopped(Cause::Away)));
    r.present = true;
    r.run(200);
    assert!(r.playing() > 0 && r.playing() < full / 2);
    r.run(1000);
    assert_eq!(r.playing(), full);
}

#[test]
fn a_minute_without_pedals_or_buttons_is_nobody() {
    let mut p = Presence::default();
    let idle = |p: &mut Presence, frames: u32, at: u8| {
        (0..frames).all(|i| p.frame([(at + i as u8 % 2, 0)].into_iter(), [0xff; 4]))
    };
    assert!(idle(&mut p, 3400, 0));
    // A trembling pedal is nobody; a held or moved one, or a button, is.
    assert!(!idle(&mut p, 100, 0));
    assert!(p.frame([(8, 0)].into_iter(), [0xff; 4]));
    assert!(idle(&mut p, 3400, 8) && !idle(&mut p, 100, 8));
    assert!(p.frame([(8, 0)].into_iter(), [0xff, 0xfe, 0xff, 0xff]));
    assert!(idle(&mut p, 10_000, 200), "held");
}

/// F69: a pass is for the steering as it was tested.
#[test]
fn a_pass_is_for_one_way_round() {
    let passed = |reversed| Saved { reversed, ..READY };
    assert!(passed(None).turned(Some(false)).tested && passed(Some(true)).turned(None).tested);
    // (A pass of before the way round was kept.)
    assert!(!passed(None).turned(Some(true)).tested);
    assert!(passed(Some(true)).turned(Some(true)).tested);
    assert!(!passed(Some(true)).turned(Some(false)).tested && !passed(Some(false)).turned(Some(true)).tested);
}

/// A runaway holds the force off until the player turns it on again or the next
/// game starts. The push test's pass stays.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn after_a_runaway_the_player_or_the_next_game_has_it_back() {
    let (mut f, opens) = counted(None);
    f.focus(true);
    let mut n = 0;
    let mut opened = |f: &mut Force| {
        n += 1;
        let before = opens.load(Ordering::SeqCst);
        f.frame(n, told(&[0x54]), (true, true), Some(&steering(READY)));
        opens.load(Ordering::SeqCst) > before
    };
    for again in [Force::resume as fn(&mut Force), Force::next_game] {
        f.start(crate::wheel_force::games::find("indy500").unwrap());
        f.held = Some(Cause::Runaway);
        assert!(!opened(&mut f) && f.stopped() && !f.held_off());
        // (As when the rumble setting changes.)
        f.leave();
        f.start(crate::wheel_force::games::find("indy500").unwrap());
        assert!(!opened(&mut f) && f.stopped());
        again(&mut f);
        assert!(opened(&mut f) && !f.stopped() && f.status().held.is_none());
    }
}

#[test]
fn t07_no_frames_stops_it() {
    let mut r = Rig::on(Tune::default(), 0x53);
    // T3: told once, then 1,400 frames without a word.
    assert_eq!(r.playing(), level_of(18.0, STRENGTH_DEFAULT));
    let mark = r.calls().len();
    r.run(24_000);
    assert!(r.calls()[mark..].iter().all(|c| level(c.1).is_none_or(|l| l == level_of(18.0, STRENGTH_DEFAULT))));
    r.frames = false;
    let (mark, at) = (r.calls().len(), r.now);
    r.run(400);
    let zero = r.calls()[mark..].iter().find(|c| level(c.1) == Some(0)).expect("stopped");
    assert!(zero.0 - at <= 210 * MS, "{:?}", zero.0 - at);
    assert_eq!(r.last.state, State::Stopped(Cause::Silence));
    r.frames = true;
    r.run(500);
    assert!(r.playing() > 0 && r.playing() < level_of(18.0, STRENGTH_DEFAULT) * 2 / 3);
    r.run(700);
    assert_eq!(r.playing(), level_of(18.0, STRENGTH_DEFAULT));
}

#[test]
fn the_lease_is_renewed_by_upload_and_play() {
    let r = Rig::on(Tune::default(), 0x54);
    let times = |want: &dyn Fn(Call) -> bool| r.calls().iter().filter(|c| want(c.1)).map(|c| c.0).collect::<Vec<_>>();
    for t in [times(&|c| c == Call::Play(Effect::Constant)), times(&|c| level(c).is_some())] {
        assert!(t.len() > 10);
        assert!(t.windows(2).all(|w| w[1] - w[0] <= 110 * MS));
    }
}

#[test]
fn no_force_before_the_wheel_is_turned_and_the_game_driven() {
    let mut r = Rig::new(Tune::default(), Driver::Logitech);
    r.board.command(0x67);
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
fn a_pulse_is_small_and_ends() {
    let mut r = Rig::new(Tune::default(), Driver::Logitech);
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
    f.start(crate::wheel_force::games::find("indy500").unwrap());
    f.stop_key();
    f.frame(0, told(&[0x54]), (true, true), Some(&steering(READY)));
    assert!(!f.live());
    assert_eq!(f.status().held, Some(Cause::Key));
    f.leave();
    f.start(crate::wheel_force::games::find("indy500").unwrap());
    f.frame(0, told(&[0x54]), (true, true), Some(&steering(READY)));
    assert!(!f.live(), "held over games");
    f.resume();
    assert_eq!(f.status().held, None);
}

#[test]
fn settings_are_kept_in_devices_txt() {
    let text = "os = linux\n\n[046d:c24f]\nname = G29\nwheel_force = on\nwheel_tested = yes\nwheel_tested_reversed = no\nwheel_invert = yes\nwheel_strength = 40\nwheel_min = 20\nwheel_centring = 80\n";
    let f = DeviceFile::parse(text, "linux");
    let k = f.models.values().next().unwrap();
    let want = Saved {
        on: true,
        tested: true,
        reversed: Some(false),
        invert: true,
        known: false,
        strength: Some(40),
        strength_auto: None,
        // (20 in an older release's file.)
        min: 15,
        stop: Stop::F10,
        previews: games::NONE,
    };
    assert_eq!(k.wheel, want);
    // (The centring setting of older releases is read over, and not kept.)
    assert!(!f.text("linux").contains("wheel_centring") && !f.text("linux").contains("80"));
    assert_eq!(DeviceFile::parse(&f.text("linux"), "linux"), f);
    let bad = DeviceFile::parse(
        "os = linux\n[046d:c24f]\nwheel_strength = 101\nwheel_min = 50\nwheel_force = yes\n",
        "linux",
    );
    let k = bad.models.values().next().unwrap();
    assert_eq!((k.wheel, k.wheel.tune()), (Saved::default(), Tune::default()));
}

/// The files of every version there has been load, and are written again with
/// nothing lost but the centring that is no setting any more. Who chose the
/// strength is as the file says, and where it does not say, that stays so.
#[test]
fn the_wheel_settings_of_every_version_load() {
    let base = "wheel_force = on\nwheel_tested = yes\nwheel_invert = yes\nwheel_strength = 40\nwheel_stop = none\n";
    let load = |more: &str| {
        let f = DeviceFile::parse(&format!("os = linux\n\n[046d:c24f]\nname = G29\n{base}{more}"), "linux");
        assert_eq!(DeviceFile::parse(&f.text("linux"), "linux"), f, "{more}");
        let k = f.models.values().next().unwrap().clone();
        assert!(k.wheel.on && k.wheel.tested && k.wheel.invert && k.wheel.strength == Some(40), "{more}");
        ((k.rotation, k.measured, k.wheel.reversed, k.wheel.min), k.wheel.strength_auto)
    };
    let tested = |more: &str| load(more).0;
    // The last release; the range measured; the pass' way round; both.
    assert_eq!(tested("rotation = 900\nwheel_centring = 80\nwheel_min = 20\n"), (Some(900), false, None, 15));
    assert_eq!(tested("rotation = 900\nrotation_measured = yes\nwheel_centring = 80\n"), (Some(900), true, None, 0));
    assert_eq!(tested("rotation = 900\nwheel_tested_reversed = yes\n"), (Some(900), false, Some(true), 0));
    let both = "wheel_tested_reversed = no\nrotation_measured = yes\nrotation = 900\nwheel_min = 15\n";
    assert_eq!(tested(both), (Some(900), true, Some(false), 15));
    // Who chose the strength: 0.30.0-rc1 (reModel, or it says nothing), the
    // set-up's branch, the force's, and all lines there are.
    for (more, says) in [
        ("rotation = 900\nwheel_strength_auto = yes\nwheel_min = 5\nwheel_centring = 30\n", Some(true)),
        ("rotation = 900\nwheel_min = 5\n", None),
        (
            "rotation = 900\nrotation_measured = yes\nwheel_tested_reversed = no\nwheel_strength_auto = yes\n",
            Some(true),
        ),
        ("rotation = 900\nwheel_tested_reversed = no\nwheel_strength_auto = no\n", Some(false)),
        (
            "rotation = 900\nrotation_measured = yes\nwheel_tested_reversed = yes\nwheel_strength_auto = no\n\
             wheel_min = 15\n",
            Some(false),
        ),
    ] {
        assert_eq!(load(more).1, says, "{more}");
    }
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

/// Being in the table of known wheels allows nothing: exactly these get force.
#[test]
fn the_table_allows_no_force() {
    let allowed = |windows: bool| {
        let table = crate::joy::wheels::TABLE.iter().map(|k| k.usb);
        let mut v: Vec<u16> = table.filter(|u| classify_on(Some(*u), windows).is_ok()).map(|u| u.1).collect();
        v.sort();
        v
    };
    assert_eq!(allowed(false), [0xc24f, 0xc298, 0xc299, 0xc29a, 0xc29b]);
    assert_eq!(allowed(true), [0xc24f, 0xc260, 0xc298, 0xc299, 0xc29a, 0xc29b]);
}

/// A wheel its driver has not woken could be any model: none, and it says so.
#[test]
fn start_up_ids_get_no_force() {
    for (v, p) in
        [(0x046d, 0xc294), (0x046d, 0xc261), (0x046d, 0xc26d), (0x044f, 0xb65d), (0x044f, 0xb664), (0x044f, 0xb691)]
    {
        for windows in [false, true] {
            assert_eq!(classify_on(Some((v, p)), windows), Err(Refusal::StartingUp), "{v:04x}:{p:04x}");
        }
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
    /// Opening it takes this long, and each write, milliseconds.
    delay: AtomicUsize,
    write: AtomicUsize,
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
            std::thread::sleep(Duration::from_millis(self.device.write.load(Ordering::SeqCst) as u64));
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
        Caps { constant, autocentre: true, effects: 4, own_pull: self.device.pull.load(Ordering::SeqCst) }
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
    board: Commands,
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
        force.start(crate::wheel_force::games::find("indy500").unwrap());
        Game { force, device, wheel: steering(READY), number: 0, board: told(&[0x73]) }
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
        self.board.command(byte);
        self.force.frame(self.number, self.board, (true, true), Some(&self.wheel));
    }

    /// Turned and ramped in.
    fn on(&mut self) {
        self.play(0x57, 0.0, 100);
        self.play(0x57, 0.1, 400);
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
        place: None,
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
    assert_eq!(second.name, "Logitech G29", "by the table of known wheels");
    joy.event(
        crate::joy::source::SrcEvent::Connected(crate::joy::source::Seen {
            id: 1,
            name: "Test wheel".into(),
            usb: Some((0x046d, 0xc24f)),
            place: None,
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
fn an_unset_rotation_is_the_game_s_lock_and_counts_wide_for_the_test() {
    let mut s = steering(READY);
    assert!((s.steps() - STEPS).abs() < 1e-3);
    (s.rotation, s.position) = (None, Some(0.1));
    assert_eq!((s.degrees(), s.wide_degrees(), s.steps()), (Some(13.5), Some(45.0), 112.0));
    // A wheel that turns less than the game's lock reaches it at its end.
    (s.rotation, s.lock) = (Some(200), 270);
    assert_eq!(s.steps(), 112.0);
    // Within a tenth of the cabinets' the steering is not scaled, nor is this.
    (s.rotation, s.lock) = (Some(290), 270);
    assert_eq!(s.steps(), 112.0);
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn no_force_until_the_turning_range_is_known() {
    // Passed and on, as from before the range was asked for.
    let mut game = Game::new();
    game.wheel.rotation = None;
    game.force.focus(true);
    game.play(0x54, 0.0, 100);
    game.play(0x57, 0.1, 1100);
    assert!(!game.device.pushed());
    assert_eq!(game.force.status().refusal.as_deref(), Some(RANGE_TEXT));
    // Measured: force, with no new test.
    game.wheel.rotation = Some(900);
    game.on();
    assert!(game.device.pushed());
    // No longer sure, in the middle of a game: what plays ends.
    game.wheel.rotation = None;
    game.play(0x57, 0.1, 500);
    game.device.forget();
    game.play(0x57, 0.1, 500);
    assert!(!game.device.pushed());
    assert_ne!(game.force.status().state, State::On);
    assert_eq!(game.force.status().refusal.as_deref(), Some(RANGE_TEXT));
}

/// The terminal's test asks what the pages ask before it opens the wheel.
#[test]
fn the_terminal_s_test_waits_for_the_turning_range() {
    use super::cli::ready;
    let wheel = steering(Saved { strength: Some(20), strength_auto: Some(false), ..Saved::default() });
    assert_eq!(ready(&wheel), Ok(Driver::Logitech));
    let unknown = Steering { rotation: None, ..wheel.clone() };
    assert_eq!(ready(&unknown), Err(RANGE_TEXT.to_string()));
    // (Passed before, and on: no less.)
    let saved = Saved { on: true, tested: true, ..Saved::default() };
    assert_eq!(ready(&Steering { saved, ..unknown }), Err(RANGE_TEXT.to_string()));
    assert!(ready(&Steering { calibrated: false, ..wheel.clone() }).is_err());
    assert!(ready(&Steering { twins: true, ..wheel }).is_err());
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
            asks: told(&[0x67]).into(),
            wheel: Some(turned),
            steps: STEPS,
            driven: true,
            present: true,
        };
        out.tell(|i| (i.frame, i.steer) = (Some(f), Some(turned / HALF_TURN)));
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
fn turning_the_direction_over_under_force_does_not_step_across() {
    let mut r = Rig::on(Tune { strength: 60, ..Tune::default() }, 0x67);
    let before = r.last.push;
    assert!(before > 0.3);
    r.engine.tune.invert = true;
    r.run(TICK_MS);
    let most = SLEW * TICK_MS as f32 / 1000.0;
    assert!(r.last.push <= 0.0 && r.last.push >= -most, "{}", r.last.push);
    r.run(500);
    assert_eq!(r.last.push, -before);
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

#[test]
fn t17_a_wrong_sign_is_caught_and_would_run_away() {
    // A stand-in for a game whose force follows the wheel back to the centre.
    let servo = |angle: f32| Command { state: State::On, on: true, push: (-angle / 90.0).clamp(-0.3, 0.3) };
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
            let angles = swing(&mut wheel, 0.8, Hands::Light(0.0), |_| Command { state: State::On, on: true, push });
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
    for push in [0x57, 0x67] {
        for delay in [10, 50] {
            let mut r = Rig::on(Tune { strength: STRENGTH_MAX, ..Tune::default() }, 0x35);
            let mut wheel = Wheel::new(false, delay);
            let mut frames = Vec::new();
            for ms in 0..3000u64 {
                r.board.command(if ms > 200 { push } else { 0x35 });
                r.wheel = Some(10.0 + wheel.angle);
                r.step();
                wheel.step(r.last, Hands::Light(0.0));
                if ms.is_multiple_of(17) {
                    frames.push(wheel.angle);
                }
            }
            assert!(frames.last().unwrap().abs() > 5.0, "it does turn");
            let most = frames.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
            assert!(most < 5.0, "{push:02x} {delay}: {most} degrees in a frame");
        }
    }
}

/// A `--ff-log` of `indy500` through the board model, the engine and the made-up wheel:
/// `REMODEL_WHEEL_REPLAY=FILE`. Logs from before the wheel fields work too.
#[test]
#[ignore = "give it a log: REMODEL_WHEEL_REPLAY=FILE"]
fn replay_a_log() {
    let path = std::env::var("REMODEL_WHEEL_REPLAY").expect("REMODEL_WHEEL_REPLAY");
    let text = std::fs::read_to_string(&path).expect("the log");
    let mut r = Rig::new(Tune::default(), Driver::Logitech);
    r.run(20);
    let mut wheel = Wheel::new(false, 20);
    let (mut lines, mut most, mut furthest) = (0, 0.0f32, 0.0f32);
    for line in text.lines() {
        let field = |name: &str| line.split(' ').find_map(|f| f.strip_prefix(name));
        let Some(raw) = field("raw=") else { continue };
        raw.split(',').filter_map(|b| u8::from_str_radix(b, 16).ok()).for_each(|b| r.board.command(b));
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

/// A Model 3 game's race (`crate::m3::rumble`'s traces) through what it asks
/// of the wheel, the engine and a made-up wheel, `REMODEL_M3_TRACE=SET:FROM:FILE`:
/// with a light hand on it, and held to either side.
#[test]
#[ignore = "give it a trace: make m3-wheel-trace SET=..."]
fn replay_a_model_3_trace() {
    let (set, frames) = crate::m3::rumble::tests::trace(&std::env::var("REMODEL_M3_TRACE").expect("REMODEL_M3_TRACE"));
    let game = games::find(&set).expect("a game with wheel force");
    let proto = romset::games::m3_force_feedback(&set).unwrap();
    for (how, held) in [("a light hand", None), ("held left", Some(-25.0f32)), ("held right", Some(25.0))] {
        let (mut r, mut listener) = (Rig::new(Tune::default(), Driver::Logitech), games::Listener::default());
        r.asks = Some(games::Asks::default());
        r.run(20);
        let mut wheel = Wheel::new(false, 20);
        let (mut driven, mut ticks, mut on, mut over, mut most, mut sum, mut size) = (0, 0, 0, 0, 0.0f32, 0.0, 0.0);
        let (mut turned, mut outside) = (0.0f32, 0);
        for f in &frames {
            r.asks = Some(listener.frame(game, proto, &f.bytes, None));
            r.driven = games::Game::driven(&set, |at, n| f.peek(at, n));
            driven += u32::from(r.driven);
            for _ in 0..17 {
                r.wheel = Some(held.unwrap_or(10.0 * f32::from(u8::from(driven > 0)) + wheel.angle));
                r.step();
                wheel.step(r.last, Hands::Light(0.0));
                let p = r.last.push;
                (ticks, on) = (ticks + 1, on + u32::from(p != 0.0));
                outside += u32::from(!r.driven && p != 0.0);
                over += u32::from(p.abs() > 0.15);
                (most, sum, size) = (most.max(p.abs()), sum + f64::from(p), size + f64::from(p.abs()));
                turned = turned.max(wheel.angle.abs());
            }
        }
        let pc = |n: u32| 100.0 * f64::from(n) / f64::from(ticks);
        let n = f64::from(on.max(1));
        println!(
            "{set}, {how}: {} frames, {driven} driven; a force {:.0}% of the time (after the race {outside} ms), over \
             15% {:.1}%; most {most:.2}, mean size {:.3}, mean {:+.3}; cuts {:?}, {:?}{}",
            frames.len(),
            pc(on),
            pc(over),
            size / n,
            sum / n,
            r.engine.guard.cuts,
            r.last.state,
            if held.is_none() { format!("; the wheel at most {turned:.0} degrees out") } else { String::new() }
        );
        assert!(most <= 0.6);
    }
}

// With the game itself (`make wheel-rom-test`).

/// Run `id` for `frames` with `script`, each frame's bytes, what they ask for
/// and whether it is driven given to `each` when `tapped`; returns the state hash. None
/// (with a line) without the ROM.
fn play(
    id: &str,
    script: &str,
    frames: u64,
    tapped: bool,
    mut each: impl FnMut(u64, &[u8], games::Asks, bool),
) -> Option<u64> {
    let game = romset::games::find(id).unwrap();
    let (wheel, proto, mut listener) =
        (games::find(id).unwrap(), game.force_feedback.unwrap(), games::Listener::default());
    let rom = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom"));
    let roms = match romset::RomSet::load(game, rom, false) {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: no {id} ROM ({e})");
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
            let cmds = proto.commands(cmds, m.bus.lamp_latch(), |at| m.bus.peek(at, 1));
            let driven = games::Game::driven(id, |at, n| m.bus.peek(at, n));
            let asks = listener.frame(wheel, proto, &cmds, m.bus.drive.as_ref().and_then(|d| d.wheel()));
            each(last, &cmds, asks, driven);
        }
        script.apply(last, &mut m.bus);
    }
    Some(m.bus.state_hash())
}

/// The game's frames through the engine, the wheel turned at the start and
/// held 10 degrees off, so that only the game decides.
fn through(id: &str, script: &str, frames: u64, mut each: impl FnMut(u64, &[u8], &Command)) -> Option<u64> {
    let mut engine = Engine::new(Tune { strength: STRENGTH_MAX, ..Tune::default() });
    let start = Instant::now();
    let mut ms = 0;
    play(id, script, frames, true, |n, cmds, asks, driven| {
        for _ in 0..4 {
            ms += TICK_MS;
            let now = start + Duration::from_millis(ms);
            let wheel = Some(if n < 10 { 0.0 } else { 10.0 });
            engine.frame(Frame { at: now, asks, wheel, steps: STEPS, driven, present: true });
            each(n, cmds, &engine.tick(now, wheel.map(|w| w / HALF_TURN)));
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
    let done = through(GAME, &script, 45_000, |n, _, c| {
        assert!(!c.on && c.push == 0.0, "frame {n}: {c:?}");
        frames = n;
    });
    assert!(done.is_none() || frames >= 44_999);
}

#[test]
#[ignore = "needs the ROM: make wheel-rom-test"]
fn t14_indy500_the_game_itself() {
    let script = "coin-start,gas=0xff@2300-9000,wheel=0x20@3600-3900";
    let (mut walls, mut centred, mut dips) = (0, 0, 0);
    let (mut left, mut right, mut road) = (false, false, 0);
    let done = through(GAME, script, 9000, |n, cmds, c| {
        for &b in cmds {
            match b >> 4 {
                // (The push of the frame, once ramped in.)
                5 if b & 7 > 0 && n > 2600 => (walls, left) = (walls + 1, left || c.push < 0.0),
                6 if b & 7 > 0 && n > 2600 => (walls, right) = (walls + 1, right || c.push > 0.0),
                _ => {}
            }
            // On the road the centring stands whatever comes between.
            road = if matches!(b, 0xb0 | 0xa0 | 0x35) { road + 1 } else { 0 };
        }
        // (A whole round after a kick: the spring is back with its first byte.)
        if road > 16 && n > 3000 && c.state == State::On {
            (centred, dips) = (centred + 1, dips + u32::from(c.push > -0.10));
        }
    });
    if done.is_some() {
        println!("kick frames {walls}, centred ticks {centred}, dips {dips}; left {left}, right {right}");
        assert!(walls > 0 && centred > 1000 && dips == 0 && (left || right));
    }
}

#[test]
#[ignore = "needs the ROM: make wheel-rom-test"]
fn t19_the_machine_is_the_same_with_and_without() {
    let script = "coin-start,gas=0xff@2300-9000,wheel=0x20@3600-3900";
    let mut forces = 0;
    let with = through(GAME, script, 5000, |_, _, c| forces += u32::from(c.on));
    let without = play(GAME, script, 5000, false, |_, _, _, _| {});
    assert_eq!(with, without);
    if with.is_some() {
        assert!(forces > 100, "it did play");
    }
}

/// The previews themselves: driven in a race, and with the wheel held to a side
/// no push further that way on the whole, never more than half the motor and
/// what the smallest force adds.
#[test]
#[ignore = "needs the ROMs: make wheel-rom-test"]
fn t16_the_previews_never_push_the_wheel_out() {
    let script = "coin-start,gas=0xff@2300-9000,wheel=0x50@3300-3420,wheel=0xb0@3600-3720";
    std::thread::scope(|s| {
        for g in games::PREVIEWS.iter().filter(|g| romset::games::find(g.id).is_ok()) {
            s.spawn(move || {
                let (mut sides, mut most, mut driven) = ([0.0f32; 2], 0.0f32, 0);
                let done = through(g.id, script, 5000, |n, _, c| {
                    (most, driven) = (most.max(c.push.abs()), driven + u32::from(c.on));
                    match n {
                        3320..=3419 => sides[0] += c.push / 400.0,
                        3620..=3719 => sides[1] += c.push / 400.0,
                        _ => {}
                    }
                });
                if done.is_some() {
                    println!("{}: {driven} ticks, left {:+.3}, right {:+.3}, most {most:.2}", g.id, sides[0], sides[1]);
                    assert!(driven > 2000 && most > 0.05 && most <= 0.6, "{}", g.id);
                    assert!(sides[0] > -0.05 && sides[1] < 0.05, "{}: {sides:?}", g.id);
                }
            });
        }
    });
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
            game.force.frame(n, told(&[byte]), (driven, true), Some(&game.wheel));
            std::thread::sleep(17 * MS);
        }
    };
    until(
        &mut game,
        0x57,
        0.0,
        false,
        "game: force is on, strength 50%: waits for the wheel to be turned and the race to run",
    );
    until(&mut game, 0x57, 0.1, false, "waits for the race to run");
    until(&mut game, 0x57, 0.1, true, "game: first force sent: the board has Left(7), offset 2");
    until(&mut game, 0x57, 0.1, true, ": ready");
    game.wheel.saved.on = false;
    until(&mut game, 0x57, 0.1, true, "game: force is off: turned off in the settings");
}

/// A Model 3 race as its session hands it on, the wheel held right: off as a
/// preview, then the pull back; none while the race is not on, in a pause, on
/// the stop key and once it is left; it fades in anew after a loaded state.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_model_3_race_has_force_only_while_it_is_driven() {
    let mut g = Game::new();
    g.force.focus(true);
    g.force.start(games::find("scuda").unwrap());
    let mut number = 0;
    // The last force sent of some frames, each with the race clock at `clock`.
    let mut play = |g: &mut Game, frames: u32, clock: u32, at: f32| {
        let mut sent = 0.0;
        for i in 0..frames {
            number += 1;
            g.wheel.position = Some(at);
            let f = GameFrame {
                set: "scuda",
                number,
                proto: romset::games::m3_force_feedback("scuda").unwrap(),
                sent: if i == 0 { &[0x17] } else { &[] },
                machine: None,
                pedals: &[(0xff, 0)],
                buttons: [0; 4],
            };
            let peek = |at, _| (at == 0x10_4010).then_some(clock);
            let said = g.force.game_frame(&f, peek, Some(&g.wheel)).unwrap_or_default();
            let of = |name: &str| said.split(' ').find_map(|w| w.strip_prefix(name)?.parse::<f32>().ok());
            sent = of("sent=").unwrap_or(0.0);
            std::thread::sleep(17 * MS);
        }
        sent
    };
    play(&mut g, 20, 3000, 0.0);
    play(&mut g, 60, 3000, 0.2);
    assert!(!g.force.live(), "off until its preview is on");
    g.wheel.saved.previews.set("scud", true);
    play(&mut g, 20, 3000, 0.0);
    let full = play(&mut g, 120, 3000, 0.2);
    assert!(full < -0.1, "{full}");
    // A state loaded.
    g.force.restarted();
    let anew = play(&mut g, 6, 3000, 0.2);
    assert!(anew.abs() < full.abs() / 2.0, "{anew} of {full}");
    play(&mut g, 120, 3000, 0.2);
    g.force.pause();
    std::thread::sleep(60 * MS);
    let held = |g: &Game| g.force.playing.as_ref().unwrap().out.as_ref().unwrap().1.report().sent;
    assert_eq!(held(&g), 0.0, "paused");
    assert!(play(&mut g, 120, 3000, 0.2) < -0.1);
    assert_eq!(play(&mut g, 60, 0, 0.2), 0.0, "the race is over");
    assert!(play(&mut g, 120, 3000, 0.2) < -0.1);
    g.force.stop_key();
    std::thread::sleep(60 * MS);
    assert_eq!(play(&mut g, 20, 3000, 0.2), 0.0, "F10");
    g.force.leave();
    assert!(!g.force.live() && !g.force.active());
}
