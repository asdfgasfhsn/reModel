//! The spec's tests that need no device (1-7, 14-18), and a few more.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION};
use super::engine::*;
use super::mapping::Indy500;
use super::push_test::{PushTest, Side, Step};
use super::sender::Sender;
use super::sim::{Hands, Wheel, STEP};
use super::*;
use crate::joy::devices::DeviceFile;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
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
        let caps = Caps { constant: true, spring, autocentre, effects: 4 };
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
        name: "Test wheel".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        saved,
        calibrated: true,
        position: Some(0.0),
        path: Some("/nowhere".into()),
    }
}

/// A `Force` whose opens are counted and fail.
fn counted(cli: Option<bool>) -> (Force, Arc<AtomicUsize>) {
    let opens = Arc::new(AtomicUsize::new(0));
    let o = opens.clone();
    let force = Force {
        cli,
        open: Box::new(move |_| {
            o.fetch_add(1, Ordering::SeqCst);
            Box::new(|| Err("test".into()))
        }),
        ..Force::default()
    };
    (force, opens)
}

const READY: Saved = Saved { on: true, tested: true, invert: false, strength: None, min: 0, centring: None };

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
        (None, Some(Steering { usb: Some((0x046d, 0xc260)), ..base.clone() })),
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
    assert_eq!(opens.load(Ordering::SeqCst), usize::from(cfg!(target_os = "linux")));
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
        ("swing", |r| r.engine.held = Some(Cause::Swing), None),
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
    assert_eq!(r.engine.held, Some(Cause::Swing));
    assert_eq!(r.playing(), 0);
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
    let want = Saved { on: true, tested: true, invert: true, strength: Some(40), min: 5, centring: Some(80) };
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
    assert_eq!(classify(Some((0x046d, 0xc262))), Ok(Driver::HidPp));
    assert!(classify(Some((0x046d, 0xc260))).unwrap_err().contains("PS3"));
    for other in [(0x346e, 4), (0x0eb7, 4), (0x044f, 0xb66e), (0x046d, 0xc268), (0x1209, 1)] {
        assert!(classify(Some(other)).is_err(), "{other:?}");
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

/// Past those limits the strong wheel does swing hands off: the detector,
/// which sees only the wheel, halves the force, and it comes to rest.
#[test]
fn t16_the_detector_halves_a_swing() {
    let mut r = Rig::on(Tune { strength: STRENGTH_MAX, ..Tune::default() }, 0.0, 1.0);
    let mut wheel = Wheel::new(true, 40);
    wheel.angle = 30.0;
    for _ in 0..6000 {
        r.wheel = Some(10.0 + wheel.angle);
        r.step();
        wheel.step(r.last, Hands::Off);
    }
    assert_eq!(r.last.centring, CENTRING_MAX / 2.0);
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
            test.answer(angles.last().copied().unwrap(), None);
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
    assert!(matches!(run(&[(9.0, None), (9.0, None)]), Step::Failed(w) if w.contains("same way")));
    assert!(matches!(run(&[(9.0, Some(Left))]), Step::Failed(w) if w.contains("disagree")));
    assert!(matches!(run(&[(1.0, None); 3]), Step::Failed(w) if w.contains("not move")));
    assert_eq!(run(&[(0.0, None)]), Step::Pulse { side: Left, level: 0.15 });
    assert_eq!(run(&[(0.0, None), (-3.0, None)]), Step::Pulse { side: Right, level: 0.15 });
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
            engine.frame(Frame { at: now, push, centring, wheel, driven });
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
