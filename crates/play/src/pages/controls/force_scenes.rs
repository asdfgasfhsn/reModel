//! Every state of wheel force's screens, reached as a player would on a
//! made-up wheel (`force-NN` follows the mockup's numbers; a letter is a state
//! the mockup does not draw). The force tests use the same steps.

use super::scenes::{Desk, On, PageScene, WHEEL};
use crate::kit::spec::Toast;
use crate::kit::{Event, Layout, Screen, Value};
use crate::wheel_force::{Cause, State};
use romset::bindings::joy::{DeviceKey, Element};
use std::time::Duration;

const A: fn(u16) -> Element = Element::axis;
const B: fn(u16) -> Element = wheel_code;

/// The wheel's button `n` (from 0) by this system's own code, as gilrs gives
/// it: evdev's from 0x120, Windows' index from 0, macOS's HID usage from 1.
pub fn wheel_code(n: u16) -> Element {
    Element::button(match std::env::consts::OS {
        "windows" => n,
        "macos" => n + 1,
        _ => 0x120 + n,
    })
}

const NOT_ALLOWED: &str = "No permission to write to the wheel. Log in at the computer itself and plug the wheel in \
     again; if that does not help, the system's udev rules for wheels are missing (/dev/input/event5)";

pub const G29: (u16, u16) = (0x046d, 0xc24f);

impl Desk {
    /// A wheel with these USB ids, plugged in and set up.
    pub fn force_wheel(&mut self, usb: (u16, u16), name: &str) -> DeviceKey {
        let mut values = vec![(A(0), 0.0), (A(1), -1.0), (A(2), 1.0)];
        values.extend((0..12).map(|n| (B(n), 0.0)));
        let key = self.rig.plug_usb(WHEEL, usb, name, &values);
        values.into_iter().for_each(|(e, v)| self.rig.set(WHEEL, e, v));
        if self.rig.j.devices(None)[0].waking {
            self.run(5_100);
            self.rig.j.tick(self.rig.now);
        }
        self.measure(key);
        self.run(20);
        key
    }

    /// As a wheel set up before the range was asked for.
    pub fn forget_range(&mut self) {
        let key = self.rig.j.devices(None)[0].key;
        self.rig.j.set_rotation(key, None).unwrap();
        self.run(20);
    }

    /// Time passing with the wheel force thread running: on return it has
    /// caught up with the screen (a slow opening excepted).
    pub fn force_run(&mut self, ms: u64) {
        self.run(ms);
        match self.force.run() {
            Some(run) => run.keep_up(self.rig.now, !self.device.is_slow()),
            None => {
                // (The page asks the wheel what it offers on a thread of its own.)
                let from = std::time::Instant::now();
                while self.force.probing() && !self.device.is_slow() {
                    assert!(from.elapsed() < Duration::from_secs(60), "the wheel was not asked in a minute");
                    std::thread::sleep(Duration::from_millis(2));
                    self.run(0);
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    }

    /// The wheel's level once a push that should be playing is there. (On a
    /// busy machine the output thread can be late: up to a second for it.)
    pub fn pushes(&mut self) -> i16 {
        for _ in 0..25 {
            if self.device.level() != 0 {
                break;
            }
            self.force_run(10);
        }
        self.device.level()
    }

    /// The wheel's level once a push that should have ended is gone, waiting
    /// as [`Desk::pushes`] does. (The screen goes on asking meanwhile, so a
    /// push nothing ended is still there after it.)
    pub fn rests(&mut self) -> i16 {
        for _ in 0..25 {
            if self.device.level() == 0 {
                break;
            }
            self.force_run(10);
        }
        self.device.level()
    }

    /// Press and let go a button of the wheel, as the player's loop does.
    pub fn wheel_button(&mut self, n: u16) {
        let now = self.rig.now;
        self.rig.set(WHEEL, B(n), 1.0);
        self.force.input(WHEEL, B(n), 1.0, now);
        self.run(20);
        self.rig.set(WHEEL, B(n), 0.0);
        self.force.input(WHEEL, B(n), 0.0, self.rig.now);
        self.run(20);
    }

    /// Open the page and turn wheel force on: the first run's first step.
    pub fn open_force(&mut self) {
        // (The page is in Settings, which names no game.)
        self.game = None;
        self.act(Event::Activate(super::force::ROW.into()));
        self.force_run(100);
    }

    pub fn start_test(&mut self) {
        self.open_force();
        self.act(Event::Set(super::force::ROW.into(), Value::Index(1)));
        self.force_run(20);
    }

    /// Past the warning and the push, to the question.
    pub fn after_push(&mut self) {
        self.force_run(3100);
        self.force_run(1300);
    }

    /// Turn the wheel one way and hold it, then let it go back.
    pub fn turn_and_hold(&mut self, right: bool) {
        self.rig.set(WHEEL, A(0), if right { 0.3 } else { -0.3 });
        self.run(900);
        self.rig.set(WHEEL, A(0), 0.0);
        self.run(20);
    }

    /// The direction step answered both ways, by the step's buttons.
    pub fn answer_direction(&mut self) {
        self.act(Event::Button(0));
        self.force_run(20);
        self.after_push();
        self.act(Event::Button(0));
        self.after_push();
        self.act(Event::Button(1));
    }

    /// At the stop step with the push on.
    pub fn reach_stop_step(&mut self) {
        self.start_test();
        self.answer_direction();
        self.force_run(3100);
        self.force_run(400);
    }

    pub fn reach_strength_step(&mut self) {
        self.reach_stop_step();
        self.wheel_button(7);
        self.force_run(50);
    }

    fn shot(&mut self, name: &str, on: On) -> PageScene {
        self.scene(&format!("force-{name}"), on)
    }
}

fn row(id: &str) -> On {
    On::Row(id.into())
}

fn desk() -> Desk {
    let mut d = Desk::new("indy500");
    d.force_wheel(G29, "Logitech G29");
    // (Its page is in Settings, which names no game.)
    d.game = None;
    d
}

/// The game's picture with a notice over it.
fn over_game(name: &str, text: String) -> PageScene {
    let toast = Toast { id: name.into(), word: String::new(), text, button: None };
    PageScene {
        name: format!("controls-force-{name}"),
        screen: Screen { layout: Layout::Under, over: None },
        on: On::Button(9),
        options: false,
        keys: false,
        figure: None,
        toast: Some(toast),
    }
}

/// The wheel driven, then stopped with its key, then unplugged: the notices
/// as the game says them.
fn notices() -> (String, String) {
    let mut d = desk();
    d.open_force();
    let mut wheel = d.force.here().unwrap().wheel.clone().unwrap();
    (wheel.saved.on, wheel.saved.tested) = (true, true);
    d.force.start(crate::wheel_force::games::find("indy500").unwrap());
    d.force.frame(1, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
    std::thread::sleep(Duration::from_millis(60));
    d.force.frame(2, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
    d.force.stop_key();
    let stopped = d.force.take_notice().unwrap_or_default();
    d.force.frame(3, crate::wheel_force::games::Asks::default(), (true, true), None);
    (stopped, d.force.take_notice().unwrap_or_default())
}

pub fn scenes() -> Vec<PageScene> {
    let mut out = Vec::new();
    let force = super::force::ROW;

    let mut d = desk();
    out.push(d.shot("01-controls-entry", row(force)));
    d.open_force();
    out.push(d.shot("02-force-off-untested", row(force)));

    for (name, usb, wheel) in [
        ("04-g29-switch", (0x046d, 0xc260), "Logitech G29"),
        ("06-direct-drive", (0x346e, 0x0004), "Moza R9"),
        ("06b-g920", (0x046d, 0xc262), "Logitech G920"),
    ] {
        let mut d = Desk::new("indy500");
        d.force_wheel(usb, wheel);
        // (Where a G29 at PS4 has no driver.)
        d.force.on_system("linux");
        d.open_force();
        out.push(d.shot(name, row(force)));
    }
    let mut d = desk();
    d.device.set_mute();
    d.open_force();
    out.push(d.shot("03-no-force-offered", row(force)));
    let mut d = desk();
    d.force.on_system("macos");
    d.open_force();
    out.push(d.shot("05-not-on-this-system", row(force)));
    // Windows: experimental, its own cap.
    let mut d = desk();
    d.force.on_system("windows");
    d.open_force();
    out.push(d.shot("05b-windows", row(force)));
    d.start_test();
    out.push(d.shot("05c-windows-before", On::Button(0)));
    let mut d = desk();
    d.force.on_system("windows");
    d.device.set_mute();
    d.open_force();
    out.push(d.shot("05d-windows-no-force", row(force)));
    let mut d = desk();
    d.device.set_away();
    d.open_force();
    out.push(d.shot("06c-not-opened", row(force)));
    let mut d = desk();
    d.rig.plug_usb(77, G29, "Logitech G29", &[(A(0), 0.0)]);
    d.open_force();
    out.push(d.shot("06d-two-alike", row(force)));
    // Bound by hand and never measured.
    let mut d = Desk::new("indy500");
    let key = d.rig.plug_usb(WHEEL, G29, "Logitech G29", &[(A(0), 0.0), (B(0), 0.0)]);
    d.bind_steering(key);
    d.open_force();
    out.push(d.shot("06e-not-measured", row(force)));
    // Passed before the range was asked for.
    let mut d = desk();
    d.forget_range();
    d.open_force();
    out.push(d.shot("06f-no-range", row(super::wheel_setup::RANGE_ROW)));
    let mut d = Desk::new("indy500");
    d.force_wheel((0x046d, 0xc294), "Driving Force");
    d.open_force();
    out.push(d.shot("06g-unnamed-logitech", row(force)));

    let mut d = desk();
    d.start_test();
    out.push(d.shot("07-run-1-before", On::Button(0)));
    d.act(Event::Button(0));
    d.force_run(500);
    out.push(d.shot("08a-run-2-warning", On::Button(2)));
    d.force_run(2700);
    out.push(d.shot("08b-run-2-pushing", On::Button(2)));
    d.force_run(1300);
    out.push(d.shot("08-run-2-first-push", On::Button(2)));
    d.act(Event::Activate("wheel-nothing".into()));
    d.after_push();
    out.push(d.shot("08c-run-2-nothing-felt", On::Button(2)));
    // It went right though pushed left.
    d.act(Event::Button(1));
    d.after_push();
    out.push(d.shot("09-run-2-reversed", On::Button(2)));
    d.act(Event::Button(1));
    d.after_push();
    out.push(d.shot("09b-run-test-failed", On::Button(0)));

    // A wheel that takes every push and never moves.
    for (os, name) in [("linux", "09c-run-never-moved"), ("windows", "09d-run-never-moved-windows")] {
        let mut d = desk();
        d.force.on_system(os);
        d.start_test();
        d.act(Event::Button(0));
        d.after_push();
        if os == "linux" {
            out.push(d.shot("08d-run-2-no-movement", On::Button(2)));
            d.wheel_button(1);
            d.force_run(500);
            out.push(d.shot("08f-run-2-stronger-warning", On::Button(2)));
            d.force_run(2600);
            d.force_run(1300);
            out.push(d.shot("08e-run-2-no-movement-again", On::Button(2)));
        }
        // (The wheel's button has already stepped it up once.)
        for _ in 0..if os == "linux" { 2 } else { 3 } {
            d.act(Event::Button(2));
            d.after_push();
        }
        out.push(d.shot(name, On::Button(0)));
    }

    let mut d = desk();
    d.reach_stop_step();
    out.push(d.shot("10-run-3-stop-key", On::Button(0)));
    // A button the game shifts gear with.
    d.bind_button(3);
    d.wheel_button(3);
    out.push(d.shot("10b-run-3-already-in-use", On::Button(0)));
    d.act(Event::Button(0));
    d.force_run(3100);
    d.force_run(31_000);
    out.push(d.shot("10c-run-3-push-ended", On::Button(0)));

    let mut d = desk();
    d.reach_strength_step();
    out.push(d.shot("11-run-4-strength", On::Button(0)));
    d.act(Event::Button(0));
    d.force_run(500);
    out.push(d.shot("11b-run-4-trying", On::Button(0)));
    d.force_run(10_000);
    let done = d.act(Event::Button(1));
    d.open_force();
    let mut s = d.shot("12-force-on", row("wheel-status"));
    s.toast = done.into_iter().find_map(|o| match o {
        super::Outcome::Toast(t) => Some(t),
        _ => None,
    });
    out.push(s);
    d.force.stop_key();
    out.push(d.shot("12b-force-stopped-by-key", row("wheel-status")));
    d.force.set_stopped(Some(Cause::Runaway), State::Stopped(Cause::Runaway));
    out.push(d.shot("12c-force-stopped-runaway", row("wheel-status")));
    d.force.set_stopped(Some(Cause::Error), State::Off);
    out.push(d.shot("12d-force-off-error", row("wheel-status")));
    d.force.set_stopped(None, State::Off);
    d.force.set_reported(Some(NOT_ALLOWED.into()), None);
    out.push(d.shot("12e-force-not-opened", row("wheel-status")));
    d.force.set_reported(None, Some(crate::wheel_force::Cut::Runs));
    out.push(d.shot("12f-force-reduced", row("wheel-status")));
    d.force.set_reported(None, None);
    d.rig.unplug(WHEEL);
    d.run(40);
    out.push(d.shot("16-force-unplugged", row("wheel-status")));

    let (stopped, unplugged) = notices();
    out.push(over_game("13-game-stopped", stopped));
    out.push(over_game("13b-game-faded-out", crate::wheel_force::cut_notice(crate::wheel_force::Cut::Runs)));
    out.push(over_game("13c-game-stopped-runaway", crate::wheel_force::RAN_OUT.into()));
    out.push(PageScene {
        name: "controls-force-14-pause-resume-force".into(),
        screen: crate::pages::stopped_panel(),
        on: row(force),
        options: false,
        keys: false,
        figure: None,
        toast: None,
    });
    // (No force, no notice of its end: nothing is shown.)
    if !unplugged.is_empty() {
        out.push(over_game("15-game-unplugged", unplugged));
    }
    out
}

impl Desk {
    /// Wheel button `n` as the game's Gear +.
    pub fn bind_button(&mut self, n: u16) {
        use crate::joy::{How, RoleRef, Scope, Target, Token};
        use romset::bindings::joy::{JoyToken, Part};
        let device = self.force.here().unwrap().key;
        let role = RoleRef::Role(romset::controls::RoleKind::ShiftUp);
        let token = Token::Joy(JoyToken { device, element: B(n), part: Part::Whole });
        let how = How { take: true, add: false };
        self.rig.j.bind(&Target { role, scope: Scope::Kind }, token, how, &mut self.rig.b).unwrap();
    }

    /// The wheel's first axis as the steering, unmeasured.
    fn bind_steering(&mut self, device: DeviceKey) {
        use crate::joy::{Scope, Target, Token};
        use romset::bindings::joy::{JoyToken, Part};
        let rows = self.rig.j.bindings(&self.rig.b);
        let steer = |r: &&crate::joy::RoleRow| r.role == crate::joy::RoleRef::Role(romset::controls::RoleKind::Steer);
        let role = rows.iter().find(steer).unwrap().role;
        let token = Token::Joy(JoyToken { device, element: A(0), part: Part::Whole });
        self.rig.j.bind(&Target { role, scope: Scope::Kind }, token, Default::default(), &mut self.rig.b).unwrap();
    }
}
