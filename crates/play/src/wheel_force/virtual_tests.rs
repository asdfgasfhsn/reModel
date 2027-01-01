//! The spec's tests on a virtual wheel made through uinput (8-13, 20). Ignored
//! by default (`make virtual-wheel-test`): they make an input device on this
//! machine. Each makes its own, named as a test, and force feedback is opened
//! on that node only; only axis events are ever sent from it.

use super::cli::Seat;
use super::engine::{Frame, Tune, STRENGTH_DEFAULT};
use super::evdev::Evdev;
use super::output::{Failed, Output};
use super::tests::told;
use super::*;
use ::evdev::uinput::VirtualDevice;
use ::evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventSummary, FFEffectCode, FFEffectKind, InputEvent, InputId,
    KeyCode, UInputCode, UinputAbsSetup,
};
use std::io::BufRead;
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAME: &str = "reModel TEST virtual wheel";

use FFEffectCode as F;
const G29: &[F] = &[F::FF_CONSTANT, F::FF_AUTOCENTER, F::FF_GAIN];
const G920: &[F] = &[
    F::FF_CONSTANT,
    F::FF_PERIODIC,
    F::FF_SINE,
    F::FF_SPRING,
    F::FF_DAMPER,
    F::FF_FRICTION,
    F::FF_AUTOCENTER,
    F::FF_GAIN,
];
const CONSTANT_ONLY: &[F] = &[F::FF_CONSTANT];
const NO_CONSTANT: &[F] = &[F::FF_SPRING, F::FF_AUTOCENTER];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Got {
    Upload { id: i16, kind: FFEffectKind, direction: u16, length: u16 },
    Play { id: u16, on: bool },
    Erase { id: u32 },
    Auto(i32),
    Gain(i32),
}

struct Shared {
    got: Mutex<Vec<(Instant, Got)>>,
    /// Answer nothing: uploads hang.
    mute: AtomicBool,
    quit: AtomicBool,
    /// An axis value to send.
    steer: Mutex<Vec<i32>>,
    /// The axis goes the way the force pushes.
    follows: AtomicBool,
}

struct Wheel {
    node: PathBuf,
    shared: Arc<Shared>,
    server: Option<std::thread::JoinHandle<()>>,
}

/// The name the system gives the node, to be sure it is ours.
fn name_of(node: &Path) -> String {
    let event = node.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::read_to_string(format!("/sys/class/input/{event}/device/name")).unwrap_or_default()
}

impl Wheel {
    /// None, with a printed line, where no virtual device can be made.
    fn new(ff: &[F]) -> Option<Wheel> {
        Wheel::as_ids(ff, 0x1209, 0x0001)
    }

    /// A G29's ids, for what goes by them: still a test device by its name,
    /// and no driver binds a virtual one.
    fn g29(ff: &[F]) -> Option<Wheel> {
        Wheel::as_ids(ff, 0x046d, 0xc24f)
    }

    fn as_ids(ff: &[F], vendor: u16, product: u16) -> Option<Wheel> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let name = format!("{NAME} {}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst));
        let build = || -> std::io::Result<VirtualDevice> {
            let axis = |c| UinputAbsSetup::new(c, AbsInfo::new(0, -32768, 32767, 0, 0, 1));
            VirtualDevice::builder()?
                .name(&name)
                .input_id(InputId::new(BusType::BUS_VIRTUAL, vendor, product, 1))
                .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_X))?
                .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_Y))?
                // (So it counts as a joystick; never pressed.)
                .with_keys(&AttributeSet::from_iter([KeyCode::BTN_TRIGGER, KeyCode::BTN_THUMB]))?
                .with_ff(&AttributeSet::from_iter(ff.iter().copied()))?
                .with_ff_effects_max(8)
                .build()
        };
        let mut device = match build() {
            Ok(d) => d,
            Err(e) => {
                println!("SKIPPED: no virtual device can be made here ({e})");
                return None;
            }
        };
        // SAFETY: a flag set on a descriptor we own.
        unsafe { libc::fcntl(device.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
        let shared = Arc::new(Shared {
            got: Mutex::default(),
            mute: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            steer: Mutex::default(),
            follows: AtomicBool::new(false),
        });
        let node = device.enumerate_dev_nodes_blocking().unwrap().flatten().next().expect("a node");
        let s = shared.clone();
        let server = std::thread::spawn(move || serve(device, &s));
        let wheel = Wheel { node, shared, server: Some(server) };
        let openable = wait(Duration::from_secs(5), || {
            std::fs::OpenOptions::new().read(true).write(true).open(&wheel.node).is_ok()
        });
        if !openable {
            println!("SKIPPED: {} cannot be opened here", wheel.node.display());
            return None;
        }
        assert_eq!(name_of(&wheel.node).trim(), name);
        Some(wheel)
    }

    fn got(&self) -> Vec<(Instant, Got)> {
        self.shared.got.lock().unwrap().clone()
    }

    /// Constant levels uploaded, in turn.
    fn levels(&self) -> Vec<(Instant, i16)> {
        let level = |(t, g)| match g {
            Got::Upload { kind: FFEffectKind::Constant { level, .. }, .. } => Some((t, level)),
            _ => None,
        };
        self.got().into_iter().filter_map(level).collect()
    }

    fn pushing(&self) -> bool {
        wait(Duration::from_secs(5), || self.levels().iter().any(|l| l.1.abs() > 3000))
    }

    fn effects(&self) -> Vec<i16> {
        let mut ids: Vec<i16> = self
            .got()
            .iter()
            .filter_map(|g| match g.1 {
                Got::Upload { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// Effects still playing at `at`, going by their lengths: `renews` says
    /// whether an upload renews one (else only play does).
    fn playing(&self, at: Instant, renews: bool) -> Vec<i16> {
        self.effects()
            .into_iter()
            .filter(|&id| {
                let (mut until, mut length) = (None, Duration::ZERO);
                for (t, g) in self.got().into_iter().filter(|g| g.0 <= at) {
                    match g {
                        Got::Upload { id: i, length: l, .. } if i == id => {
                            length = Duration::from_millis(l.into());
                            if renews && until.is_some() {
                                until = Some(t + length);
                            }
                        }
                        Got::Play { id: i, on } if i == id as u16 => until = on.then(|| t + length),
                        Got::Erase { id: i } if i == id as u32 => until = None,
                        _ => {}
                    }
                }
                until.is_some_and(|u| at < u)
            })
            .collect()
    }
}

impl Drop for Wheel {
    fn drop(&mut self) {
        self.shared.mute.store(false, Ordering::SeqCst);
        self.shared.quit.store(true, Ordering::SeqCst);
        if let Some(s) = self.server.take() {
            let _ = s.join();
        }
    }
}

fn serve(mut device: VirtualDevice, s: &Shared) {
    while !s.quit.load(Ordering::SeqCst) {
        for v in s.steer.lock().unwrap().drain(..) {
            let ev = InputEvent::new(::evdev::EventType::ABSOLUTE.0, AbsoluteAxisCode::ABS_X.0, v);
            let _ = device.emit(&[ev]);
        }
        if s.mute.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        let events: Vec<InputEvent> = device.fetch_events().map(|e| e.collect()).unwrap_or_default();
        let now = Instant::now();
        let note = |g| s.got.lock().unwrap().push((now, g));
        for event in events {
            match event.destructure() {
                EventSummary::UInput(e, UInputCode::UI_FF_UPLOAD, _) => {
                    let Ok(mut up) = device.process_ff_upload(e) else { continue };
                    up.set_retval(0);
                    let e = up.effect();
                    if let FFEffectKind::Constant { level, .. } = e.kind {
                        if s.follows.load(Ordering::SeqCst) {
                            // (A positive level pushes left.)
                            s.steer.lock().unwrap().push(-i32::from(level));
                        }
                    }
                    note(Got::Upload {
                        id: up.effect_id(),
                        kind: e.kind,
                        direction: e.direction,
                        length: e.replay.length,
                    });
                }
                EventSummary::UInput(e, UInputCode::UI_FF_ERASE, _) => {
                    let Ok(mut er) = device.process_ff_erase(e) else { continue };
                    er.set_retval(0);
                    note(Got::Erase { id: er.effect_id() });
                }
                EventSummary::ForceFeedback(_, code, value) => note(match code {
                    F::FF_GAIN => Got::Gain(value),
                    F::FF_AUTOCENTER => Got::Auto(value),
                    id => Got::Play { id: id.0, on: value != 0 },
                }),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
}

fn wait(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    while !done() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

/// What [`frame`]'s push settles at, as a level (a push right is negative): the
/// board's power for `67` with the offset 2 of its power-up, 2 * (2 * 7 + 2) of
/// the motor's 63, of the usual Strength. (No smallest force is set, so the
/// curve is a straight line, and a push is not damped.)
fn settled() -> i16 {
    let power = 32.0 / model2::wheel_board::FULL;
    -(power * f32::from(STRENGTH_DEFAULT) / 100.0 * 32767.0).round() as i16
}

/// The board's strongest push right, the wheel at `turned` degrees: the frames
/// of a driven game.
fn frame(out: &Output, turned: f32) {
    let wheel = Some(turned);
    let f = Frame { at: Instant::now(), asks: told(&[0x67]).into(), wheel, steps: 373.0, driven: true, present: true };
    out.tell(|i| (i.frame, i.steer, i.paused) = (Some(f), wheel.map(|w| w / 450.0), false));
}

/// Frames until `done`, turning the wheel after the first.
fn drive(out: &Output, limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let mut turned = 0.0;
    wait(limit, || {
        frame(out, turned);
        std::thread::sleep(Duration::from_millis(15));
        turned = 10.0;
        done()
    })
}

fn output(node: &Path, driver: Driver, marker: Option<(PathBuf, String)>) -> Output {
    let node = node.to_path_buf();
    Output::start(move || Evdev::open(&node), driver, Tune::default(), marker)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("remodel-wheel-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v00_opened_close_on_exec() {
    let Some(w) = Wheel::new(G29) else { return };
    let dev = Evdev::open(&w.node).unwrap();
    // SAFETY: reads a descriptor's flags.
    let flags = unsafe { libc::fcntl(dev.as_raw_fd(), libc::F_GETFD) };
    assert_eq!(flags & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v12_profiles_and_their_fallbacks() {
    for (name, ff, auto) in [("G29", G29, true), ("G920", G920, true), ("constant only", CONSTANT_ONLY, false)] {
        let Some(w) = Wheel::new(ff) else { return };
        let marker = scratch("v12").join(MARKER);
        let out = output(&w.node, Driver::Logitech, Some((marker.clone(), "046d:c24f".into())));
        let full = settled();
        assert!(drive(&out, Duration::from_secs(4), || w.levels().iter().any(|l| l.1 == full)), "{name}");
        // On past the ramp: it stays there. Then stop.
        drive(&out, Duration::from_millis(300), || false);
        assert_eq!(w.levels().iter().map(|l| l.1).min(), Some(full), "{name}: no further");
        assert_eq!(w.levels().last().map(|l| l.1), Some(full), "{name}");
        let got = w.got();
        // Constant force is all it is ever sent, its own centring only off.
        assert!(got.iter().all(|g| match g.1 {
            Got::Upload { kind, .. } => matches!(kind, FFEffectKind::Constant { .. }),
            Got::Auto(v) => v == 0,
            Got::Gain(_) => false,
            _ => true,
        }));
        assert_eq!(marker.exists(), auto, "{name}");
        // The kick's effect as the device sees it: direction fixed, 300 ms.
        assert!(got.iter().all(|g| !matches!(g.1, Got::Upload { kind: FFEffectKind::Constant { .. }, direction, length, .. } if direction != 0x4000 || length != 300)));
        drop(out);
        assert!(
            wait(Duration::from_secs(1), || w
                .effects()
                .iter()
                .all(|&id| w.got().iter().any(|g| g.1 == Got::Erase { id: id as u32 }))),
            "{name}"
        );
        assert_eq!(w.playing(Instant::now(), true), Vec::<i16>::new(), "{name}");
        let last = w.got().iter().rev().find_map(|g| match g.1 {
            Got::Auto(v) => Some(v),
            _ => None,
        });
        assert_eq!(last, auto.then_some(0), "{name}");
        assert!(!marker.exists(), "{name}: the marker goes with a clean close");
    }
    let Some(w) = Wheel::new(NO_CONSTANT) else { return };
    let out = output(&w.node, Driver::Logitech, None);
    assert!(wait(Duration::from_secs(2), || out.report().failed.is_some()));
    assert_eq!(out.report().failed, Some(Failed::Open("this wheel offers no constant force".into())));
    drive(&out, Duration::from_millis(100), || false);
    assert!(w.got().is_empty(), "{:?}", w.got());
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v13_a_strong_autocentre_is_off_while_playing_and_comes_back() {
    let Some(w) = Wheel::new(G920) else { return };
    let out = output(&w.node, Driver::Pid, None);
    let autos = || -> Vec<i32> {
        w.got()
            .iter()
            .filter_map(|g| match g.1 {
                Got::Auto(v) => Some(v),
                _ => None,
            })
            .collect()
    };
    assert!(drive(&out, Duration::from_secs(4), || w.levels().iter().any(|l| l.1 == settled())));
    assert_eq!(autos(), [0]);
    let started = Instant::now();
    drop(out);
    assert!(wait(Duration::from_secs(1), || autos().last() == Some(&0xffff)), "{:?}", autos());
    let back = autos()[1..].to_vec();
    assert!(back.windows(2).all(|w| w[1] > w[0]) && back.len() == 10, "{back:?}");
    assert!(started.elapsed() > Duration::from_millis(400));
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v10_unplugged_and_plugged_in_again() {
    let Some(w) = Wheel::g29(G29) else { return };
    let ready = Saved { on: true, tested: true, ..Saved::default() };
    let steering = |node: &Path, at: f32| Steering {
        id: 1,
        name: "test".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        lock: 270,
        saved: ready,
        calibrated: true,
        position: Some(at),
        axis: None,
        path: Some(node.to_path_buf()),
        twins: false,
    };
    let mut force = Force::default();
    force.focus(true);
    force.start(super::games::find("indy500").unwrap());
    let mut n = 0;
    let mut run = |f: &mut Force, s: Option<&Steering>, ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            n += 1;
            f.frame(n, told(&[0x57]), (true, true), s);
            std::thread::sleep(Duration::from_millis(17));
        }
    };
    run(&mut force, Some(&steering(&w.node, 0.0)), 100);
    run(&mut force, Some(&steering(&w.node, 0.1)), 1500);
    assert!(w.pushing());
    let old = w.node.clone();
    drop(w);
    // Still listed for a moment: the writes fail.
    run(&mut force, Some(&steering(&old, 0.1)), 500);
    assert!(!force.live(), "dropped, not retried");
    run(&mut force, None, 200);
    let Some(w) = Wheel::g29(G29) else { return };
    run(&mut force, Some(&steering(&w.node, 0.1)), 500);
    assert!(force.live());
    assert!(w.levels().iter().all(|l| l.1 == 0) && w.got().is_empty(), "arming anew: {:?}", w.got());
    run(&mut force, Some(&steering(&w.node, 0.2)), 1500);
    assert!(w.pushing());
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v11_a_device_that_stops_answering_holds_up_nothing() {
    let Some(w) = Wheel::g29(G29) else { return };
    let ready = Saved { on: true, tested: true, ..Saved::default() };
    let mut s = Steering {
        id: 1,
        name: "test".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        lock: 270,
        saved: ready,
        calibrated: true,
        position: Some(0.0),
        axis: None,
        path: Some(w.node.clone()),
        twins: false,
    };
    let mut force = Force::default();
    force.focus(true);
    force.start(super::games::find("indy500").unwrap());
    let mut worst = Duration::ZERO;
    for n in 0..150u64 {
        s.position = Some(if n < 3 { 0.0 } else { 0.1 });
        if n == 90 {
            assert!(w.pushing());
            w.shared.mute.store(true, Ordering::SeqCst);
        }
        let t = Instant::now();
        force.frame(n, told(&[0x57]), (true, true), Some(&s));
        worst = worst.max(t.elapsed());
        std::thread::sleep(Duration::from_millis(17));
    }
    assert!(worst < Duration::from_millis(25), "{worst:?}");
    let t = Instant::now();
    force.leave();
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
}

/// The player for v08 and v09: run by those as a process of its own.
#[test]
#[ignore = "a part of v08 and v09"]
#[allow(clippy::zombie_processes)]
fn child() {
    // (The grandchild is left to the test that started this process to end.)
    let (Ok(node), Ok(mode)) = (std::env::var("REMODEL_WHEEL_NODE"), std::env::var("REMODEL_WHEEL_MODE")) else {
        return;
    };
    let node = PathBuf::from(node);
    assert!(name_of(&node).starts_with(NAME), "not a test device");
    let panicked = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        stop_all();
        panicked(i);
    }));
    let marker = std::env::var_os("REMODEL_WHEEL_MARKER").map(|p| (PathBuf::from(p), "046d:c24f".to_string()));
    let out = output(&node, Driver::Logitech, marker);
    let started = Instant::now();
    let mut grandchild = false;
    let mut frozen = false;
    drive(&out, Duration::from_secs(20), || {
        let late = started.elapsed() > Duration::from_millis(1500);
        if mode == "grandchild" && !grandchild {
            // Started while the device is open: it must not get it.
            let c = Command::new("sleep").arg("20").stdout(Stdio::null()).spawn().unwrap();
            println!("\ngrandchild {}", c.id());
            grandchild = true;
        }
        if mode == "freeze" && late && !frozen {
            out.tell(|i| i.freeze = true);
            frozen = true;
        }
        assert!(!(mode == "panic" && late), "a panic mid-force, on purpose");
        false
    });
}

struct Child {
    process: std::process::Child,
    grandchild: Option<i32>,
}

fn signal(pid: i32, what: i32) {
    // SAFETY: a signal to a process this test started.
    unsafe { libc::kill(pid, what) };
}

impl Child {
    fn start(w: &Wheel, mode: &str, marker: &Path) -> Child {
        let mut process = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "wheel_force::virtual_tests::child", "--ignored", "--nocapture"])
            .env("REMODEL_WHEEL_NODE", &w.node)
            .env("REMODEL_WHEEL_MODE", mode)
            .env("REMODEL_WHEEL_MARKER", marker)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut grandchild = None;
        if mode == "grandchild" {
            let out = std::io::BufReader::new(process.stdout.take().unwrap());
            grandchild = out.lines().map_while(Result::ok).find_map(|l| l.strip_prefix("grandchild ")?.parse().ok());
            assert!(grandchild.is_some());
        }
        Child { process, grandchild }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if let Some(pid) = self.grandchild {
            signal(pid, libc::SIGKILL);
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v09_a_killed_player_leaves_no_force() {
    for (mode, sig) in [("run", libc::SIGKILL), ("run", libc::SIGTERM), ("panic", 0), ("grandchild", libc::SIGKILL)] {
        let Some(w) = Wheel::new(G920) else { return };
        let marker = scratch("v09").join(MARKER);
        let mut child = Child::start(&w, mode, &marker);
        assert!(w.pushing(), "{mode}");
        std::thread::sleep(Duration::from_millis(100));
        let before = w.got().len();
        let at = Instant::now();
        if sig != 0 {
            signal(child.process.id() as i32, sig);
        }
        let erased = |w: &Wheel| {
            let ids = w.effects();
            ids.iter().all(|&id| w.got().iter().any(|g| g.1 == Got::Erase { id: id as u32 }))
        };
        assert!(wait(Duration::from_secs(5), || erased(&w)), "{mode} {sig}: {:?}", &w.got()[before..]);
        let done = w.got().iter().rev().find(|g| matches!(g.1, Got::Erase { .. })).unwrap().0;
        if sig != 0 {
            assert!(done - at < Duration::from_millis(100), "{mode} {sig}: {:?}", done - at);
        }
        if let Some(pid) = child.grandchild {
            // SAFETY: signal 0 only asks whether it is still there.
            assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the grandchild outlived the erase");
        }
        let status = child.process.wait().unwrap();
        assert!(!status.success(), "{mode}");
        assert_eq!(w.playing(Instant::now(), true), Vec::<i16>::new());
        println!("{mode}, signal {sig}: every effect erased");
    }
}

/// Autocentre outlives a killed process; the marker it leaves has the next
/// start put it back to the driver's default, off for every wheel allowed yet.
#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v09_autocentre_is_restored_at_the_next_start() {
    let Some(w) = Wheel::g29(G29) else { return };
    let dir = scratch("v09a");
    let child = Child::start(&w, "run", &dir.join(MARKER));
    let marker = dir.join(MARKER);
    let autos = || -> Vec<i32> {
        w.got()
            .iter()
            .filter_map(|g| match g.1 {
                Got::Auto(v) => Some(v),
                _ => None,
            })
            .collect()
    };
    assert!(w.pushing());
    assert_eq!((autos(), marker.exists()), (vec![0], true), "marked, and off while it plays");
    drop(child);
    assert_eq!((autos(), marker.exists()), (vec![0], true), "a killed player puts nothing back");
    // (On again, as a release that centred with it would have left it: a wheel
    // that is off already would not show that it is written.)
    Evdev::open(&w.node).unwrap().autocentre(0x4000).unwrap();
    assert!(wait(Duration::from_secs(1), || autos() == [0, 0x4000]), "{:?}", autos());
    let mut next = Force::default();
    next.keep_in(dir.clone());
    let node = w.node.clone();
    next.restore(|usb| (usb == (0x046d, 0xc24f)).then_some(node));
    let default = i32::from(Driver::Logitech.autocentre_default());
    let back = wait(Duration::from_secs(2), || autos() == [0, 0x4000, default] && !marker.exists());
    assert!(back, "{:?}, marker there: {}", autos(), marker.exists());
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v08_a_hung_player_leaves_the_wheel_free() {
    for mode in ["freeze", "run"] {
        let Some(w) = Wheel::new(G920) else { return };
        let child = Child::start(&w, mode, &scratch("v08").join(MARKER));
        let pid = child.process.id() as i32;
        assert!(w.pushing(), "{mode}");
        if mode == "run" {
            std::thread::sleep(Duration::from_millis(200));
            signal(pid, libc::SIGSTOP);
        } else {
            std::thread::sleep(Duration::from_millis(2500));
        }
        std::thread::sleep(Duration::from_millis(600));
        let last = w.got().iter().rev().find(|g| matches!(g.1, Got::Upload { .. } | Got::Play { .. })).unwrap().0;
        assert!(last.elapsed() > Duration::from_millis(300), "{mode}: nothing more was sent");
        for renews in [true, false] {
            assert!(!w.playing(last, renews).is_empty(), "{mode}: it was playing");
            let over = w.playing(last + Duration::from_millis(300), renews);
            assert_eq!(over, Vec::<i16>::new(), "{mode}, upload renews {renews}");
        }
        if mode == "run" {
            signal(pid, libc::SIGCONT);
        }
        drop(child);
    }
}

/// The child of v20: `gilrs` as the player builds it, seeing only the test
/// device, beside our output.
#[test]
#[ignore = "a part of v20"]
fn beside_gilrs_child() {
    let Ok(node) = std::env::var("REMODEL_WHEEL_GILRS") else { return };
    // Nothing else may be in sight: gilrs opens what it finds.
    let seen: Vec<_> = std::fs::read_dir("/dev/input").unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(seen, [PathBuf::from(&node)], "not alone");
    assert!(name_of(Path::new(&node)).starts_with(NAME));
    let mut gilrs = gilrs::GilrsBuilder::new().with_force_feedback(true).with_default_filters(false).build().unwrap();
    let pads: Vec<String> = gilrs.gamepads().map(|g| g.1.os_name().to_string()).collect();
    assert!(pads.len() == 1 && pads[0].starts_with(NAME), "{pads:?}");
    let out = output(Path::new(&node), Driver::HidPp, None);
    println!("\nready");
    let mut values = Vec::new();
    drive(&out, Duration::from_secs(4), || {
        while let Some(e) = gilrs.next_event() {
            if let gilrs::EventType::AxisChanged(_, _, code) = e.event {
                let raw = gilrs.gamepad(e.id).state().axis_data(code).map(|d| d.value());
                values.extend(raw);
            }
        }
        false
    });
    println!("values {}", values.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(" "));
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v20_gilrs_beside_us_reads_as_before() {
    let Some(w) = Wheel::new(G920) else { return };
    let node = w.node.to_string_lossy().into_owned();
    let exe = std::env::current_exe().unwrap();
    let child = Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--tmpfs", "/dev", "--dev-bind", "/dev/null", "/dev/null"])
        .args(["--dev-bind", &node, &node, "--die-with-parent", "--"])
        .arg(exe)
        .args(["--exact", "wheel_force::virtual_tests::beside_gilrs_child", "--ignored", "--nocapture"])
        .env("REMODEL_WHEEL_GILRS", &node)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else {
        println!("SKIPPED: no bwrap to hide the machine's real devices from gilrs");
        return;
    };
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
    if !lines.any(|l| l == "ready") {
        let out = child.wait_with_output().unwrap();
        panic!("{}", String::from_utf8_lossy(&out.stderr));
    }
    let sent = [-32768, -16384, 0, 8192, 32767];
    for v in sent {
        std::thread::sleep(Duration::from_millis(300));
        w.shared.steer.lock().unwrap().push(v);
    }
    let values = lines.find_map(|l| l.strip_prefix("values ").map(str::to_string)).expect("values");
    child.wait().unwrap();
    let values: Vec<f32> = values.split(' ').filter_map(|v| v.parse().ok()).collect();
    let want: Vec<f32> = sent.iter().map(|&v| v as f32 / 32768.0).collect();
    assert_eq!(values.len(), want.len(), "{values:?}");
    assert!(values.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.01), "{values:?} for {want:?}");
    assert!(w.levels().iter().any(|l| l.1 != 0), "our force played beside it");
    let rumbles =
        w.got().iter().filter(|g| matches!(g.1, Got::Upload { kind: FFEffectKind::Rumble { .. }, .. })).count();
    println!("rumble uploads from gilrs' thread beside us: {rumbles}");
}

/// The terminal push test on the device: the answers scripted, the axis still.
#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v21_the_push_test_from_a_terminal() {
    struct Still;
    impl Seat for Still {
        fn degrees(&mut self) -> Option<f32> {
            Some(0.0)
        }
        fn wait(&mut self, _: Duration) {}
        fn keep(&mut self, _: Saved) -> Result<(), String> {
            Ok(())
        }
    }
    let Some(w) = Wheel::new(G29) else { return };
    let out = output(&w.node, Driver::Logitech, None);
    let ask =
        |answers: &str| super::cli::ask(&out, Saved::default(), &mut Still, &mut answers.as_bytes(), &mut Vec::new());
    assert!(ask("no\n").is_err() && ask("").is_err());
    assert!(w.got().is_empty(), "nothing moves unasked: {:?}", w.got());
    let saved = ask("yes\nl\nr\ny\n").unwrap();
    // (Never stepped up: no smallest force. The player chose no Strength: the
    // usual one.)
    let strength = Some(STRENGTH_DEFAULT);
    let passed = Saved { on: true, tested: true, strength, strength_auto: Some(true), ..Saved::default() };
    assert_eq!(saved, passed);
    let levels = w.levels();
    // 15% each way, left first (a positive level), and nothing left on.
    assert_eq!(levels.iter().map(|l| l.1).max(), Some(4915));
    assert_eq!(levels.iter().map(|l| l.1).min(), Some(-4915));
    assert!(levels.iter().position(|l| l.1 > 0) < levels.iter().position(|l| l.1 < 0));
    assert!(wait(Duration::from_secs(1), || w.playing(Instant::now(), true).is_empty()));
    assert!(ask("yes\nl\nl\n").is_err(), "both ways the same");
}

/// The thread's own reading of the axis: to a count, and an axis it has not.
#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v24_the_axis_is_read_to_a_count() {
    use super::backend::{of_range, Backend};
    let Some(w) = Wheel::g29(G29) else { return };
    let mut e = Evdev::open(&w.node).unwrap();
    for v in [0, 1, -1, 12345, -32768, 32767] {
        w.shared.steer.lock().unwrap().push(v);
        let want = of_range(v, -32768, 32767);
        assert!(wait(Duration::from_secs(1), || e.position(Some(0)).unwrap().unwrap() == want), "{v}");
    }
    assert!(e.position(Some(5)).is_none() && e.position(None).is_none());
}

#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v23_another_device_at_the_path_is_refused() {
    // Said to be a G29, but the node is another's.
    let Some(w) = Wheel::new(G29) else { return };
    let mut force = Force::default();
    force.focus(true);
    force.start(super::games::find("indy500").unwrap());
    let mut s = Steering {
        id: 1,
        name: "test".into(),
        usb: Some((0x046d, 0xc24f)),
        rotation: Some(900),
        lock: 270,
        saved: Saved { on: true, tested: true, ..Saved::default() },
        calibrated: true,
        position: Some(0.0),
        axis: None,
        path: Some(w.node.clone()),
        twins: false,
    };
    for n in 0..60u64 {
        s.position = Some(if n < 3 { 0.0 } else { 0.1 });
        force.frame(n, told(&[0x57]), (true, true), Some(&s));
        std::thread::sleep(Duration::from_millis(17));
    }
    assert!(!force.live() && w.got().is_empty(), "{:?}", w.got());
}

/// The player of v22: the command itself, on the data folder it is given.
#[test]
#[ignore = "a part of v22"]
fn push_test_child() {
    if std::env::var_os("REMODEL_WHEEL_CLI").is_some() {
        assert_eq!(super::cli::run_cli(), 0);
    }
}

/// `--wheel-force-test` whole, with `gilrs` seeing only the test device: a
/// wheel set up for driving games, there before the command starts. With its
/// turning range only typed in, not measured, it is refused and not pushed.
/// `REMODEL_WHEEL_MAKE=1` runs `make wheel-test` instead of the test binary.
#[test]
#[ignore = "makes a virtual input device: make virtual-wheel-test"]
fn v22_the_command_finds_a_wheel_already_there_and_tests_it() {
    let Some(w) = Wheel::g29(G29) else { return };
    w.shared.follows.store(true, Ordering::SeqCst);
    let data = scratch("v22");
    std::fs::create_dir_all(data.join("controls")).unwrap();
    let name = name_of(&w.node).trim().to_string();
    let kind = "os = linux\nsteer.axis = joy:046d:c24f/a0\n";
    std::fs::write(data.join("controls/kind-driving.txt"), kind).unwrap();
    let node = w.node.to_string_lossy().into_owned();
    // The command with `range` as what is known of the wheel's turn; None: no
    // bwrap here.
    let run = |range: &str| {
        let devices = format!(
            "os = linux\n\n[046d:c24f]\nname = {name}\nclass = named\n{range}a0 = steer min=-1 max=1 centre=0\n"
        );
        std::fs::write(data.join("devices.txt"), devices).unwrap();
        let mut command = Command::new("bwrap");
        command
            .args(["--bind", "/", "/", "--dev", "/dev", "--dev-bind", &node, &node, "--die-with-parent", "--"])
            .env("RECOMPLAUNCHER_DATA", &data)
            .env("REMODEL_TEST_DATA", &data)
            .env("REMODEL_WHEEL_CLI", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if std::env::var_os("REMODEL_WHEEL_MAKE").is_some() {
            command.args(["make", "-C", concat!(env!("CARGO_MANIFEST_DIR"), "/../.."), "wheel-test"]);
        } else {
            command.arg(std::env::current_exe().unwrap());
            command.args(["--exact", "wheel_force::virtual_tests::push_test_child", "--ignored", "--nocapture"]);
        }
        let mut child = command.spawn().ok()?;
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), b"yes\nl\nr\ny\n").unwrap();
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        println!("{said}");
        let kept = std::fs::read_to_string(data.join("devices.txt")).unwrap();
        Some((out.status.success(), said, kept))
    };
    // (A real wheel's driver, of the same ids, would say the range itself.)
    let mut inputs = std::fs::read_dir("/sys/class/input").unwrap().flatten();
    if inputs.any(|e| e.path().join("device/device/range").exists()) {
        println!("SKIPPED in part: a real wheel is connected, so the refusal of a typed range is not tried");
    } else if let Some((passed, said, kept)) = run("rotation = 900\n") {
        assert!(!passed && said.contains(RANGE_TEXT), "a range that was only typed in");
        assert!(!kept.contains("wheel_tested") && w.levels().is_empty(), "{kept}");
    }
    let Some((passed, said, kept)) = run("rotation = 900\nrotation_measured = yes\n") else {
        println!("SKIPPED: no bwrap to hide the machine's real devices from gilrs");
        return;
    };
    assert!(passed && said.contains("Passed."));
    // (15% each way: more was not needed, as the wheel followed.)
    let levels = w.levels();
    assert_eq!(levels.iter().map(|l| l.1).max(), Some(4915));
    assert_eq!(levels.iter().map(|l| l.1).min(), Some(-4915));
    assert!(kept.contains("wheel_tested = yes") && kept.contains("wheel_force = on"), "{kept}");
}
