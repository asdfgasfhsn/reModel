//! Whole devices, from a dump or made up, through [`Joy`] to a game's inputs.

use super::cal::Step;
use super::source::{Fake, JoySource, Replay, Seen};
use super::*;
use std::time::Duration;

const R5: &str = include_str!("fixtures/moza-r5-rest.txt");
const WINDOWS: &str = include_str!("fixtures/synthetic-windows.txt");
const LINUX: &str = include_str!("fixtures/synthetic-linux.txt");
/// A replay's first device.
const D: Id = super::source::REPLAY_ID;
const A: fn(u16) -> Element = Element::axis;
const B: fn(u16) -> Element = Element::button;
const GAS: RoleRef = RoleRef::Role(RoleKind::Gas);
const BRAKE: RoleRef = RoleRef::Role(RoleKind::Brake);
const STEER: RoleRef = RoleRef::Role(RoleKind::Steer);
const UP: RoleRef = RoleRef::Role(RoleKind::ShiftUp);

fn all(role: RoleRef) -> Target {
    Target { role, scope: Scope::Kind }
}

fn game(role: RoleRef) -> Target {
    Target { role, scope: Scope::Game }
}

/// A `Joy` and its clock, with Daytona's bindings.
pub(crate) struct Rig {
    pub(crate) j: Joy,
    pub(crate) b: Bindings,
    start: Instant,
    pub(crate) now: Instant,
    src: Box<dyn JoySource>,
    replay: Option<Replay>,
}

impl Rig {
    pub(crate) fn new() -> Rig {
        let (b, now) = (Bindings::defaults(&romset::games::DAYTONA.controls), Instant::now());
        Rig { j: Joy::empty(), b, start: now, now, src: Box::new(Fake::default()), replay: None }
    }

    pub(crate) fn dump(text: &str) -> Rig {
        let mut r = Rig { replay: Some(Replay::parse(text).unwrap()), ..Rig::new() };
        r.until(0.0);
        r
    }

    /// Run to `secs` from the start, in steps of 10 ms.
    pub(crate) fn until(&mut self, secs: f64) {
        loop {
            if let Some(p) = &mut self.replay {
                p.at = (self.now - self.start).as_secs_f64();
                p.events().into_iter().for_each(|e| self.j.event(e, self.now));
            }
            self.src.events().into_iter().for_each(|e| self.j.event(e, self.now));
            if (self.now - self.start).as_secs_f64() >= secs {
                return;
            }
            self.now += Duration::from_millis(10);
        }
    }

    pub(crate) fn wait(&mut self, ms: u64) {
        self.now += Duration::from_millis(ms);
    }

    pub(crate) fn plug(&mut self, id: Id, pid: u16, name: &str, auto: Class, values: &[(Element, f32)]) -> DeviceKey {
        let s = Seen {
            id,
            name: name.into(),
            usb: Some((0x1209, pid)),
            place: None,
            auto,
            values: values.to_vec(),
            has: Vec::new(),
        };
        self.j.event(SrcEvent::Connected(s), self.now);
        self.j.devs.last().unwrap().key
    }

    /// A named device with these USB ids.
    pub(crate) fn plug_usb(&mut self, id: Id, usb: (u16, u16), name: &str, values: &[(Element, f32)]) -> DeviceKey {
        let auto = Class::Named;
        let s =
            Seen { id, name: name.into(), usb: Some(usb), place: None, auto, values: values.to_vec(), has: Vec::new() };
        self.j.event(SrcEvent::Connected(s), self.now);
        self.j.devs.last().unwrap().key
    }

    /// A standard pad with these USB ids.
    pub(crate) fn pad(&mut self, id: Id, usb: (u16, u16), name: &str) -> DeviceKey {
        let s = Seen {
            id,
            name: name.into(),
            usb: Some(usb),
            place: None,
            auto: Class::Pad,
            values: Vec::new(),
            has: Vec::new(),
        };
        self.j.event(SrcEvent::Connected(s), self.now);
        self.j.devs.last().unwrap().key
    }

    /// A standard pad with these USB ids, plugged in at a place.
    pub(crate) fn pad_at(&mut self, id: Id, usb: (u16, u16), name: &str, place: Option<u64>) -> DeviceKey {
        let s = Seen { id, name: name.into(), usb: Some(usb), place, auto: Class::Pad, values: vec![], has: vec![] };
        self.j.event(SrcEvent::Connected(s), self.now);
        self.j.devs.last().unwrap().key
    }

    pub(crate) fn unplug(&mut self, id: Id) {
        self.j.event(SrcEvent::Disconnected(id), self.now);
    }

    pub(crate) fn set(&mut self, id: Id, e: Element, v: f32) {
        self.j.event(SrcEvent::Value(id, e, v), self.now);
    }

    fn start_capture(&mut self, t: Target) {
        self.j.capture_start(t, &self.b, self.now);
    }

    fn poll(&mut self) -> CaptureState {
        self.j.capture_poll(&mut self.b, self.now)
    }

    /// Capture `t` by moving one element, and put it back.
    fn capture(&mut self, t: Target, id: Id, e: Element, from: f32, to: f32) -> CaptureState {
        self.start_capture(t);
        self.set(id, e, to);
        self.wait(400);
        let first = self.poll();
        self.set(id, e, from);
        self.wait(800);
        if matches!(first, CaptureState::Waiting { let_go: true, .. }) {
            return self.poll();
        }
        first
    }

    fn slot(&self, name: &str) -> Slot {
        self.b.slot_named(name).unwrap()
    }

    /// What the game reads of an analog's named devices.
    fn read(&self, name: &str) -> f32 {
        let slot = self.slot(name);
        let steer = name.starts_with("wheel");
        let of = |t: &JoyToken| {
            self.j.axis(
                t,
                if steer { AxisUse::Steering } else { AxisUse::OneWay },
                WheelTuning::default(),
                Tuning::default(),
            )
        };
        self.b.joy_for(slot).iter().map(of).fold(0.0, |a, v| if v.abs() > f32::abs(a) { v } else { a })
    }

    fn held(&self, name: &str) -> bool {
        self.b.joy_for(self.slot(name)).iter().any(|t| self.j.button(t))
    }
}

fn bound(s: CaptureState) -> JoyToken {
    match s {
        CaptureState::Bound { token, .. } => token,
        s => panic!("{s:?}"),
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

/// The R5 as reported: resting values only, so the presses are made up.
#[test]
fn the_reported_r5_is_a_named_device_whose_resting_pedals_do_nothing() {
    let mut r = Rig::dump(R5);
    let d = &r.j.devices(None)[0];
    let key = d.key;
    assert_eq!(
        (d.key, d.class, d.calibrated),
        (DeviceKey { model: Model::Usb(0x346e, 4), unit: 1 }, Class::Named, false)
    );
    let live = r.j.live(key);
    assert_eq!(live.len(), 15);
    let at = |e| live.iter().find(|l| l.element == e).unwrap().raw;
    assert_eq!((at(A(0)), at(A(2)), at(A(5))), (Some(0.0), Some(-0.99), Some(-0.999)));
    assert!(r.b.slots().iter().all(|s| r.b.joy_for(s.0).is_empty()), "nothing until bound");
    // Two pedals at an end are not two presses.
    r.start_capture(all(BRAKE));
    r.wait(2000);
    assert_eq!(r.poll(), CaptureState::Waiting { moving: None, let_go: false, again: false });
    r.set(D, A(5), 0.9);
    r.wait(400);
    assert!(matches!(r.poll(), CaptureState::Waiting { let_go: true, .. }), "not while it is held");
    r.set(D, A(5), -0.999);
    r.wait(800);
    assert_eq!(bound(r.poll()).to_string(), "joy:346e:0004/a5");
    r.set(D, A(5), 0.9);
    assert!(r.read("brake.axis") > 0.9);
    // The brake lets go again, all the way.
    r.set(D, A(5), -0.999);
    assert_eq!(r.read("brake.axis"), 0.0);
    assert_eq!(r.read("gas.axis"), 0.0);
}

/// A calibration, answered by the dump, then the whole set bound for every game.
#[test]
fn a_wheel_with_its_pedals_on_the_base_calibrates_and_drives() {
    let mut r = Rig::dump(WINDOWS);
    let key = r.j.devices(None)[0].key;
    r.until(0.2);
    r.j.calibrate_start(key, &[], r.now).unwrap();
    let mut done = None;
    while done.is_none() {
        r.until((r.now - r.start).as_secs_f64() + 0.01);
        let step = r.j.calibrate_poll(r.now).expect("running");
        match step.step {
            // The dump holds no lever and no gears.
            Step::Lever | Step::Gear(_) => r.j.calibrate_skip(r.now),
            Step::Done(s) => done = Some(s),
            Step::Failed(e) => panic!("{e}"),
            _ => assert!((r.now - r.start).as_secs() < 60, "stuck at {:?}", step.step),
        }
    }
    let s = done.unwrap();
    assert!(!s.shared_pedals);
    assert_eq!(s.skipped.first(), Some(&CalPart::Lever));
    assert!(!s.skipped.contains(&CalPart::Wheel) && !s.skipped.iter().any(|p| matches!(p, CalPart::Pedal(_))));
    assert_eq!(r.j.calibrate_poll(r.now), None, "said once");
    r.j.bind_found(key, &s, &mut r.b).unwrap();
    assert!(r.j.devices(None)[0].calibrated);
    // (The dump lets the wheel go 1% off centre.)
    r.until(12.0);
    assert!(near(r.read("wheel.axis"), 0.0));
    assert_eq!((r.read("gas.axis"), r.read("brake.axis")), (0.0, 0.0));
    r.set(D, A(0), -0.98);
    r.set(D, A(2), 0.97);
    r.set(D, A(5), 0.02);
    assert!(near(r.read("wheel.axis"), -1.0) && near(r.read("gas.axis"), 1.0) && near(r.read("brake.axis"), 0.5));
}

#[test]
fn pedals_resting_at_either_end_of_one_device() {
    let mut r = Rig::new();
    r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0), (A(1), -1.0), (A(2), 1.0)]);
    assert_eq!(bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0)).part, Part::Whole);
    assert_eq!(bound(r.capture(all(BRAKE), 0, A(2), 1.0, -1.0)).part, Part::Whole);
    assert_eq!((r.read("gas.axis"), r.read("brake.axis")), (0.0, 0.0));
    r.set(0, A(1), 0.0);
    r.set(0, A(2), -1.0);
    assert!(near(r.read("gas.axis"), 0.5) && near(r.read("brake.axis"), 1.0));
}

#[test]
fn four_devices_each_drive_their_own_part() {
    let mut r = Rig::dump(LINUX);
    let names: Vec<String> = r.j.devices(None).iter().map(|d| d.name.clone()).collect();
    assert_eq!(names, ["Synthetic Base", "Synthetic Pedals", "Synthetic Shifter", "Synthetic Handbrake"]);
    for (role, from, until, want) in [
        (STEER, 0.9, 2.5, "joy:1209:0010/a0"),
        (GAS, 2.9, 4.95, "joy:1209:0011/a2"),
        (BRAKE, 4.96, 6.95, "joy:1209:0011/a5"),
        (UP, 6.96, 7.3, "joy:1209:0012/b288"),
    ] {
        r.until(from);
        r.start_capture(all(role));
        let mut got = None;
        let mut t = from;
        while t < until {
            t += 0.05;
            r.until(t);
            if let CaptureState::Bound { token, .. } = r.poll() {
                got = Some(token.to_string());
            }
        }
        assert_eq!(got.as_deref(), Some(want));
    }
    assert!(r.held("shiftup"));
    r.until(8.0);
    assert!(!r.held("shiftup"));
    // Unplugged in the middle of a capture on it: said by name, nothing bound.
    r.until(11.0);
    let was = r.b.clone();
    r.start_capture(game(GAS));
    r.set(D + 1, A(2), 0.2);
    r.until(12.1);
    assert_eq!(r.poll(), CaptureState::Lost("Synthetic Pedals".into()));
    assert_eq!(r.poll(), CaptureState::Idle);
    assert_eq!(r.b.overrides(), was.overrides());
    assert_eq!(r.read("gas.axis"), 0.0, "gone: at rest");
    let row = |r: &Rig| r.j.bindings(&r.b).into_iter().find(|x| x.role == GAS).unwrap();
    assert!(!row(&r).named.connected && row(&r).named.text.contains("Synthetic Pedals"));
    r.until(13.1);
    assert!(row(&r).named.connected, "back under the same name");
}

/// A pedal set beside a pad: the pad stays a pad, with all it had.
#[test]
fn pedals_beside_a_standard_pad_leave_it_alone() {
    let mut r = Rig::new();
    let pad = r.plug(0, 1, "Pad", Class::Pad, &[(A(0), 0.0)]);
    r.plug(1, 2, "Pedals", Class::Named, &[(A(0), -1.0), (A(1), -1.0)]);
    assert!(!r.j.is_named(0) && r.j.is_named(1));
    let before: Vec<_> = r.b.slots().to_vec();
    // The pad moves first and further: not a capture of a named device.
    r.start_capture(all(GAS));
    r.set(0, A(0), 1.0);
    r.wait(400);
    assert_eq!(r.poll(), CaptureState::Waiting { moving: None, let_go: false, again: false });
    r.set(1, A(0), 0.8);
    r.wait(400);
    r.poll();
    r.set(1, A(0), -1.0);
    r.wait(800);
    assert_eq!(bound(r.poll()).to_string(), "joy:1209:0002/a0");
    assert_eq!(r.b.slots(), before, "sticks, triggers and keys as they were");
    let t = JoyToken { device: pad, element: A(0), part: Part::Whole };
    assert_eq!(
        r.j.axis(&t, AxisUse::Steering, WheelTuning::default(), Tuning::default()),
        0.0,
        "a pad is not read here"
    );
}

#[test]
fn an_element_drives_one_analog_role_unless_moved() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    let t = Token::Joy(JoyToken { device: key, element: A(1), part: Part::Whole });
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    let CaptureState::Conflict { held_by, text, .. } = r.capture(all(BRAKE), 0, A(1), -1.0, 1.0) else { panic!() };
    assert_eq!((held_by, text.as_str()), (GAS, "Axis 1 is Gas"));
    assert!(matches!(r.poll(), CaptureState::Conflict { .. }), "it waits for an answer");
    assert_eq!(r.j.capture_answer(false, &mut r.b), CaptureState::Idle);
    assert!(r.b.joy_for(r.slot("brake.axis")).is_empty() && !r.j.busy());
    r.capture(all(BRAKE), 0, A(1), -1.0, 1.0);
    bound(r.j.capture_answer(true, &mut r.b));
    assert!(r.b.joy_for(r.slot("gas.axis")).is_empty() && r.b.joy_for(r.slot("brake.axis")).len() == 1);
    // Outside a capture, and for one game: the other role is none there, on purpose.
    let refused = r.j.bind(&game(GAS), t.clone(), How::default(), &mut r.b);
    assert!(matches!(refused, Err(Refused::Conflict { held_by: BRAKE, .. })));
    r.j.bind(&game(GAS), t, How { take: true, add: false }, &mut r.b).unwrap();
    assert_eq!(r.b.joy(r.slot("brake.axis")), Some(&[][..]));
    assert_eq!(
        r.j.profile(Cabinet::Driving).slots().iter().filter(|s| s.1.joy.is_some()).count(),
        1,
        "the profile is as it was"
    );
    r.j.inherit(&game(BRAKE), ClassSel::Named, &mut r.b);
    r.j.inherit(&game(GAS), ClassSel::Named, &mut r.b);
    assert_eq!(r.b.joy_source(r.slot("brake.axis")), Source::Profile);
}

#[test]
fn a_cancelled_or_unplugged_step_keeps_nothing() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    r.start_capture(all(GAS));
    r.set(0, A(1), 1.0);
    r.wait(400);
    r.j.capture_cancel();
    assert_eq!(r.poll(), CaptureState::Idle);
    r.j.calibrate_start(key, &[], r.now).unwrap();
    r.wait(100);
    r.j.calibrate_poll(r.now);
    r.j.event(SrcEvent::Disconnected(0), r.now);
    assert!(matches!(r.j.calibrate_poll(r.now).unwrap().step, Step::Failed(_)));
    assert_eq!((r.j.calibrate_poll(r.now), r.j.busy()), (None, false));
    assert_eq!((r.j.file.clone(), r.j.dirty), (DeviceFile::default(), [false; FILES]));
    assert!(r.j.calibrate_start(key, &[], r.now).is_err(), "not connected");
    // Polls with nothing running do nothing.
    assert_eq!(r.j.capture_answer(true, &mut r.b), CaptureState::Idle);
    r.j.calibrate_skip(r.now);
}

#[test]
fn a_guess_does_not_replace_a_measured_calibration() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -0.9)]);
    let c = AxisCal { range: Range::Pedal { rest: -0.9, full: 0.5 }, noise: 0.01, provisional: false };
    r.j.known(key).axes.insert(A(1), c);
    bound(r.capture(all(GAS), 0, A(1), -0.9, 0.5));
    assert_eq!(r.j.live(key)[0].cal, Some(c));
    // By hand: fully pressed is here.
    r.set(0, A(1), 0.8);
    r.j.set_full(key, A(1), &r.b).unwrap();
    assert!(near(r.read("gas.axis"), 1.0));
    assert!(r.j.set_rest(key, A(1), &r.b).is_err(), "rest and full at one place");
    assert!(r.j.set_rest(key, A(7), &r.b).unwrap_err().0.contains("sent nothing"));
}

/// The player starts with a foot on the gas, and lets go: no line, no gas.
#[test]
fn a_pedal_without_a_calibration_gives_nothing() {
    for held in [1.0, 0.02, -1.0] {
        let mut r = Rig::new();
        let key = r.plug(0, 1, "Pedals", Class::Named, &[(A(1), held)]);
        let t = |part| JoyToken { device: key, element: A(1), part };
        r.j.bind(&all(GAS), Token::Joy(t(Part::Whole)), How::default(), &mut r.b).unwrap();
        // (Both at once is only to be had by hand, in the file.)
        assert!(r.b.set_joy(r.slot("shiftup"), Some(vec![t(Part::Upper)])));
        for v in [held, 0.0, -1.0, 1.0] {
            r.set(0, A(1), v);
            assert_eq!((r.read("gas.axis"), r.held("shiftup")), (0.0, false), "held at {held}, now {v}");
        }
        // Its full alone does not say where it rests; the two do.
        r.j.set_full(key, A(1), &r.b).unwrap();
        assert_eq!(r.read("gas.axis"), 0.0);
        r.set(0, A(1), -0.9);
        r.j.set_rest(key, A(1), &r.b).unwrap();
        assert_eq!(r.j.live(key)[0].cal.unwrap().text(), "pedal rest=-0.900 full=1.000 noise=0.0100");
        assert_eq!(r.read("gas.axis"), 0.0);
        r.set(0, A(1), 1.0);
        assert_eq!(r.read("gas.axis"), 1.0);
    }
}

#[test]
fn a_wheel_set_by_hand_is_a_wheel() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.1)]);
    assert!(r.j.set_rest(key, A(0), &r.b).unwrap_err().0.contains("Bind"), "what it is for is not known");
    let t = JoyToken { device: key, element: A(0), part: Part::Whole };
    r.j.bind(&all(STEER), Token::Joy(t), How::default(), &mut r.b).unwrap();
    r.j.set_rest(key, A(0), &r.b).unwrap();
    for v in [-0.8, 0.9] {
        assert!(r.j.live(key)[0].cal.unwrap().provisional);
        r.set(0, A(0), v);
        r.j.set_full(key, A(0), &r.b).unwrap();
    }
    let c = r.j.live(key)[0].cal.unwrap();
    assert_eq!(c.text(), "steer min=-0.800 max=0.900 centre=0.100 noise=0.0100");
    assert!(r.j.devices(None)[0].calibrated);
}

#[test]
fn a_value_that_is_no_number_is_no_value() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0), (A(2), f32::NAN)]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.start_capture(all(BRAKE));
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        r.set(0, A(1), v);
        r.set(0, A(2), v);
    }
    r.wait(400);
    assert_eq!(r.poll(), CaptureState::Waiting { moving: None, let_go: false, again: false });
    r.j.capture_cancel();
    assert_eq!(r.read("gas.axis"), 0.0);
    assert_eq!(r.j.live(key).len(), 1);
}

/// A page that closed without a word does not leave the wheel dead.
#[test]
fn a_button_leaves_the_wheel_and_its_measurement_alone() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0)]);
    let measured = AxisCal::parse("steer min=-0.900 max=0.900 centre=0.010 noise=0.0040").unwrap();
    r.j.known(key).axes.insert(A(0), measured);
    let whole = Token::Joy(JoyToken { device: key, element: A(0), part: Part::Whole });
    r.j.bind(&all(STEER), whole.clone(), How::default(), &mut r.b).unwrap();
    // Turned and let centre while the paddle is asked for.
    r.start_capture(all(UP));
    for v in [0.8, 0.0, -0.8, 0.0] {
        r.set(0, A(0), v);
        r.wait(800);
        assert_eq!(r.poll(), CaptureState::Waiting { moving: None, let_go: false, again: false });
    }
    r.set(0, B(4), 1.0);
    assert_eq!(bound(r.poll()).element, B(4));
    let no = r.j.bind(&game(UP), whole, How { take: true, add: true }, &mut r.b);
    assert_eq!(no, Err(Refused::No(JoyError("Axis 1 is Steering".into()))));
    // Moved to a pedal on purpose, the measurement stands, and a pedal it is not.
    r.start_capture(all(GAS));
    r.set(0, A(0), 0.9);
    r.set(0, A(0), -0.9);
    r.j.capture_cancel();
    r.j.clear(&all(STEER), ClassSel::Named, &mut r.b);
    let as_gas = Token::Joy(JoyToken { device: key, element: A(0), part: Part::Whole });
    r.j.bind(&all(GAS), as_gas, How::default(), &mut r.b).unwrap();
    r.set(0, A(0), 0.9);
    assert_eq!(r.read("gas.axis"), 0.0);
    assert_eq!(r.j.devices(Some(&r.b))[0].setup, Setup::Partly(vec!["Gas".into()]));
    r.set(0, A(0), 0.0);
    r.j.clear(&all(GAS), ClassSel::Named, &mut r.b);
    bound(r.capture(all(GAS), 0, A(0), 0.0, 0.9));
    assert_eq!(r.j.cal(key, A(0)), Some(&measured));
}

#[test]
fn what_a_game_binds_is_what_it_binds_now() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    let t = |n| Token::Joy(JoyToken { device: key, element: B(n), part: Part::Whole });
    // From the launcher, with no game chosen.
    let of = |r: &Rig| r.j.devices(None)[0].setup.clone();
    let none = Target { role: RoleRef::Input("no such input"), scope: Scope::Game };
    assert!(r.j.bind(&none, t(1), How::default(), &mut r.b).is_err());
    assert_eq!(of(&r), Setup::NotSetUp, "refused");
    for by in [Joy::clear as fn(&mut Joy, &Target, ClassSel, &mut Bindings), Joy::inherit] {
        r.j.bind(&game(UP), t(1), How::default(), &mut r.b).unwrap();
        r.j.bind(&game(UP), t(2), How::default(), &mut r.b).unwrap();
        assert_eq!(of(&r), Setup::Ready);
        by(&mut r.j, &game(UP), ClassSel::Named, &mut r.b);
        assert_eq!(of(&r), Setup::NotSetUp);
    }
}

#[test]
fn a_run_that_keeps_nothing_writes_nothing() {
    let d = folder("no-write");
    for no_write in [true, false] {
        let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
        r.j.no_write = no_write;
        let key = r.plug_usb(0, (0x046d, 0xc24f), "Wheel", &[(A(0), 0.0)]);
        assert!(r.j.notice(None).is_some());
        r.j.set_rotation(key, Some(900)).unwrap();
        r.j.save().unwrap();
        assert_eq!(d.join("devices.txt").exists(), !no_write);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_question_waits_and_a_new_measurement_forgets_the_old_ends() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.j.set_rest(key, A(1), &r.b).unwrap();
    assert!(matches!(r.capture(all(BRAKE), 0, A(1), -1.0, 1.0), CaptureState::Conflict { .. }));
    for _ in 0..1000 {
        r.wait(16);
        r.j.tick(r.now);
        assert!(matches!(r.poll(), CaptureState::Conflict { .. }), "as long as the page is there");
    }
    // The page went away without an answer: the devices play again.
    let mut gone = Rig::new();
    gone.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    bound(gone.capture(all(GAS), 0, A(1), -1.0, 1.0));
    assert!(matches!(gone.capture(all(BRAKE), 0, A(1), -1.0, 1.0), CaptureState::Conflict { .. }));
    for _ in 0..350 {
        gone.wait(16);
        gone.j.tick(gone.now);
    }
    assert!(!gone.j.busy());
    gone.set(0, A(1), 1.0);
    assert!(gone.read("gas.axis") > 0.9 && gone.read("brake.axis") == 0.0, "nothing was moved");
    bound(r.j.capture_answer(true, &mut r.b));
    // The rest set before is not taken for half of a measurement.
    r.set(0, A(1), 1.0);
    r.j.set_full(key, A(1), &r.b).unwrap();
    assert!(r.j.cal(key, A(1)).unwrap().provisional);
}

#[test]
fn a_capture_nobody_polls_ends() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    for capture in [true, false] {
        if capture {
            r.start_capture(all(GAS));
        } else {
            r.j.calibrate_start(key, &[], r.now).unwrap();
        }
        // The player stood still a while (a stall): not the page's doing.
        r.wait(6_000);
        r.j.tick(r.now);
        assert!(r.j.busy());
        r.poll();
        for _ in 0..200 {
            r.wait(16);
            r.j.tick(r.now);
        }
        assert!(r.j.busy(), "3 s");
        for _ in 0..200 {
            r.wait(16);
            r.j.tick(r.now);
        }
        assert!(!r.j.busy());
    }
}

#[test]
fn a_listed_device_waiting_to_be_set_up_is_said_once() {
    let d = folder("notice");
    let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
    let plug = |r: &mut Rig| {
        r.plug(2, 2, "Pad", Class::Pad, &[]);
        r.plug(3, 3, "Nothing on it", Class::Named, &[]);
        r.set(2, B(0x121), 1.0);
        r.set(3, B(0x121), 1.0);
    };
    let wheels = |r: &mut Rig| {
        for id in 0..2 {
            r.plug_usb(id, (0x046d, 0xc24f), "Wheel", &[(A(1), -1.0)]);
        }
    };
    plug(&mut r);
    assert_eq!(r.j.notice(None), None, "used, but on no list");
    wheels(&mut r);
    let list = r.j.devices(None);
    assert_eq!(list.len(), 4, "one with nothing on it is listed too");
    assert!(list.iter().all(|d| d.new));
    let of = |r: &Rig, i: usize| r.j.devices(None)[i].setup.clone();
    assert_eq!((of(&r, 2), of(&r, 0)), (Setup::NotSetUp, Setup::Ready));
    let n = r.j.notice(None).unwrap();
    assert_eq!((n.setup.clone(), n.name.as_str()), (Setup::NotSetUp, "Logitech G29"));
    assert!(n.text(1).contains("Logitech G29 is not set up yet"));
    assert_eq!(r.j.notice(None), None);
    assert!(r.j.devices(None)[2].new, "new for all of this run");
    // At the next start it is not new, and not said again.
    let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
    wheels(&mut r);
    assert_eq!((r.j.devices(None)[0].new, r.j.notice(None)), (false, None));
    assert_eq!(of(&r, 0), Setup::NotSetUp);
    // One said by a version with no page to set it up on is said once more.
    let file = d.join("devices.txt");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("seen = yes\n"));
    std::fs::write(&file, text.replace("seen = yes\n", "seen = early\n")).unwrap();
    for said in [true, false] {
        let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
        wheels(&mut r);
        assert_eq!(r.j.notice(None).is_some(), said);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn what_a_device_still_needs() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0), (A(1), -1.0)]);
    bound(r.capture(all(UP), 0, B(4), 0.0, 1.0));
    let of = |r: &Rig| r.j.devices(Some(&r.b))[0].setup.clone();
    assert_eq!(of(&r), Setup::Ready, "buttons need no calibration");
    bound(r.capture(all(STEER), 0, A(0), 0.0, 1.0));
    bound(r.capture(game(BRAKE), 0, A(1), -1.0, 1.0));
    assert_eq!(of(&r), Setup::Partly(vec!["Steering".into(), "Brake".into()]));
    assert_eq!(
        r.j.devices(None)[0].setup,
        Setup::Partly(vec!["Steering".into(), "Axis 2".into()]),
        "from the launcher"
    );
    for c in r.j.known(key).axes.values_mut() {
        c.provisional = false;
    }
    assert_eq!(of(&r), Setup::Ready);
}

/// A pedal that gives the game less than all of it shows in a report.
#[test]
fn a_report_has_how_far_a_pedal_went() {
    let mut r = Rig::new();
    r.plug(0, 1, "G29", Class::Named, &[(A(1), -1.0)]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    let said = r.j.axes_report().join("\n");
    assert!(
        said.contains("G29 a1: sent -1.000 to 1.000, set up as pedal") && said.contains("got 0.00 to 1.00"),
        "{said}"
    );
}

#[test]
fn an_ignored_device_is_left_alone() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Mouse", Class::Named, &[(A(1), -1.0)]);
    let pad = r.plug(1, 2, "Pad", Class::Pad, &[]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.set(0, A(1), 1.0);
    assert!(r.read("gas.axis") > 0.9);
    r.start_capture(all(BRAKE));
    r.set(0, A(1), 0.0);
    r.j.set_ignored(key, true).unwrap();
    assert_eq!(r.poll(), CaptureState::Lost("Mouse".into()));
    r.set(0, A(1), 1.0);
    assert_eq!((r.read("gas.axis"), r.j.notice(None)), (0.0, None));
    assert_eq!(r.j.devices(None)[0].setup, Setup::Ignored);
    assert!(r.j.is_named(0), "still no pad: no seat, no menus");
    assert!(r.j.calibrate_start(key, &[], r.now).is_err());
    let s = r.capture(all(BRAKE), 0, A(1), -1.0, 1.0);
    assert_eq!(s, CaptureState::Waiting { moving: None, let_go: false, again: false });
    r.j.capture_cancel();
    r.set(0, A(1), 1.0);
    r.j.set_ignored(key, false).unwrap();
    assert!(r.read("gas.axis") > 0.9, "as it was");
    assert!(r.j.set_ignored(pad, true).is_err(), "a gamepad plays");
}

#[test]
fn the_class_can_be_set_both_ways() {
    let mut r = Rig::new();
    let wheel = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    let pad = r.plug(1, 2, "Wheel seen as a pad", Class::Pad, &[]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.start_capture(all(BRAKE));
    r.set(0, A(1), 0.5);
    r.j.set_class(wheel, Some(Class::Pad)).unwrap();
    assert_eq!(r.poll(), CaptureState::Lost("Wheel".into()));
    assert_eq!((r.j.is_named(0), r.read("gas.axis")), (false, 0.0));
    r.j.set_class(pad, Some(Class::Named)).unwrap();
    assert!(r.j.is_named(1));
    r.j.set_class(wheel, None).unwrap();
    assert!(r.j.is_named(0) && r.read("gas.axis") > 0.5, "as it was, its values still known");
}

#[test]
fn the_wheels_turn_is_scaled_to_the_games_lock() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0)]);
    bound(r.capture(all(STEER), 0, A(0), 0.0, 1.0));
    r.set(0, A(0), 0.25);
    assert!(near(r.read("wheel.axis"), 0.25), "turn not known: all of it");
    r.j.set_rotation(key, Some(540)).unwrap();
    assert!(near(r.read("wheel.axis"), 0.5), "540 degrees, lock at 270");
    r.set(0, A(0), -0.9);
    assert_eq!(r.read("wheel.axis"), -1.0);
    r.j.set_rotation(key, Some(180)).unwrap();
    assert!(near(r.read("wheel.axis"), -0.9), "never less than the wheel's own turn");
    assert!(r.j.set_rotation(key, Some(20)).is_err());
}

#[test]
fn buttons_hats_and_taps() {
    let mut r = Rig::new();
    let hat = Element::new(ElementKind::HatY, 0);
    r.plug(0, 1, "Wheel", Class::Named, &[(A(3), -1.0)]);
    assert_eq!(bound(r.capture(all(UP), 0, hat, 0.0, -1.0)).to_string(), "joy:1209:0001/h0u");
    r.set(0, hat, 1.0);
    assert!(!r.held("shiftup"), "down is not up");
    r.set(0, hat, -1.0);
    assert!(r.held("shiftup"));
    // A press and release between two reads still counts, once.
    bound(r.capture(all(UP), 0, B(4), 0.0, 1.0));
    r.set(0, B(4), 1.0);
    r.set(0, B(4), 0.0);
    assert!(r.held("shiftup"));
    r.j.end_read();
    assert!(!r.held("shiftup"));
    // An axis as a button: past half, and it does not flutter there.
    bound(r.capture(all(UP), 0, A(3), -1.0, 1.0));
    for (v, on) in [(-0.1, false), (0.2, true), (-0.05, true), (-0.4, false), (-0.05, false)] {
        r.set(0, A(3), v);
        assert_eq!(r.held("shiftup"), on, "at {v}");
    }
}

#[test]
fn twins_are_told_apart_by_the_order_they_came() {
    let mut r = Rig::new();
    let a = r.plug(0, 1, "Pedals", Class::Named, &[]);
    let b = r.plug(1, 1, "Pedals", Class::Named, &[]);
    assert_eq!((a.unit, b.unit), (1, 2));
    assert!(r.j.devices(None).iter().all(|d| d.twins));
    r.j.event(SrcEvent::Disconnected(0), r.now);
    assert_eq!(r.plug(2, 1, "Pedals", Class::Named, &[]).unit, 1);
}

#[test]
fn keys_and_pads_bind_in_their_own_class() {
    let mut r = Rig::new();
    let key = |k: &str| Token::Input(Input::Key(k.into()));
    r.j.bind(&all(UP), key("KeyP"), How::default(), &mut r.b).unwrap();
    let row = |r: &Rig| r.j.bindings(&r.b).into_iter().find(|x| x.role == UP).unwrap();
    assert_eq!((row(&r).keyboard.tokens, row(&r).keyboard.from), (vec!["KeyP".to_string()], Source::Profile));
    assert!(!row(&r).pad.tokens.is_empty(), "the pad's stay");
    assert!(r.j.bind(&all(GAS), key("KeyP"), How::default(), &mut r.b).is_err(), "a pedal is no key");
    r.j.clear(&all(UP), ClassSel::Pad, &mut r.b);
    assert!(row(&r).pad.tokens.is_empty() && !row(&r).keyboard.tokens.is_empty());
    r.j.inherit(&all(UP), ClassSel::Pad, &mut r.b);
    r.j.inherit(&all(UP), ClassSel::Keyboard, &mut r.b);
    assert_eq!(r.b.slots(), Bindings::defaults(&romset::games::DAYTONA.controls).slots());
    let rows = r.j.bindings(&r.b);
    assert!(rows.iter().any(|x| x.role == STEER && x.in_game && x.analog && !x.pad.text.is_empty()));
}

/// A pad that is really here, beside a replayed wheel: each its own.
#[test]
fn a_replay_does_not_touch_the_devices_that_are_here() {
    let mut r = Rig { replay: Some(Replay::parse(WINDOWS).unwrap()), ..Rig::new() };
    r.plug(0, 9, "Pad", Class::Pad, &[]);
    r.until(0.2);
    r.set(0, A(0), 0.7);
    assert_eq!(r.j.devices(None).len(), 2);
    assert!(!r.j.is_named(0) && r.j.is_named(D));
    let wheel = r.j.devices(None)[1].key;
    assert_eq!(r.j.live(wheel).iter().find(|l| l.element == A(0)).unwrap().raw, Some(0.0));
}

/// One pedal bound for every game, when this game's own line has it.
#[test]
fn a_games_own_line_is_a_conflict_too() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(2), -1.0)]);
    let t = Token::Joy(JoyToken { device: key, element: A(2), part: Part::Whole });
    r.j.bind(&game(BRAKE), t.clone(), How::default(), &mut r.b).unwrap();
    let refused = r.j.bind(&all(GAS), t.clone(), How::default(), &mut r.b);
    assert!(matches!(refused, Err(Refused::Conflict { held_by: BRAKE, .. })));
    r.j.bind(&all(GAS), t, How { take: true, add: false }, &mut r.b).unwrap();
    assert!(r.b.joy_for(r.slot("brake.axis")).is_empty() && r.b.joy_for(r.slot("gas.axis")).len() == 1);
}

/// An axis that is a button already: turning the wheel would shift too.
#[test]
fn an_axis_that_is_a_button_is_asked_about() {
    let mut r = Rig::new();
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0)]);
    let t = |part| Token::Joy(JoyToken { device: key, element: A(0), part });
    for at in [all, game] {
        r.j.bind(&at(UP), t(Part::Upper), How::default(), &mut r.b).unwrap();
        let refused = r.j.bind(&at(STEER), t(Part::Whole), How::default(), &mut r.b);
        assert!(matches!(refused, Err(Refused::Conflict { held_by: UP, .. })), "{refused:?}");
        r.j.bind(&at(STEER), t(Part::Whole), How { take: true, add: false }, &mut r.b).unwrap();
        assert!(r.b.joy_for(r.slot("shiftup")).is_empty() && r.b.joy_for(r.slot("wheel.axis")).len() == 1);
        r.j.clear(&at(STEER), ClassSel::Named, &mut r.b);
        // The other way round it is refused, as before.
        r.j.bind(&at(STEER), t(Part::Whole), How::default(), &mut r.b).unwrap();
        assert!(matches!(r.j.bind(&at(UP), t(Part::Upper), How::default(), &mut r.b), Err(Refused::No(_))));
        r.j.clear(&at(STEER), ClassSel::Named, &mut r.b);
    }
}

/// From the device to the values a game reads, by the player's own reader.
#[test]
fn a_wheel_reaches_what_the_game_reads() {
    use crate::controls::Devices;
    use model2::input::PlayerInput;
    let mut r = Rig::new();
    r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0), (B(2), 0.0)]);
    bound(r.capture(all(STEER), 0, A(0), 0.0, 1.0));
    bound(r.capture(all(UP), 0, B(2), 0.0, 1.0));
    r.j.end_read();
    r.set(0, A(0), -1.0);
    r.set(0, B(2), 1.0);
    let keys = Default::default();
    for on in [true, false] {
        let d = Devices {
            keys: &keys,
            axes: None,
            buttons: Default::default(),
            tuning: Tuning::default(),
            dirs: Default::default(),
            steer: [0.0; 8],
            // None: the menu is open.
            joy: on.then_some(&r.j),
            mine: None,
            wheel: WheelTuning::default(),
        };
        let (steer, up) = (r.b.joy_for(r.slot("wheel.axis"))[0], r.b.joy_for(r.slot("shiftup"))[0]);
        assert_eq!(d.joy_axis(&steer, AxisUse::Steering), if on { -1.0 } else { 0.0 });
        assert_eq!(d.joy_button(&up), on);
    }
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("remodel-joy-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn what_is_saved_is_read_again() {
    let d = folder("save");
    let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
    r.j.save().unwrap();
    assert!(!d.join(DEVICES_FILE).exists(), "nothing changed, nothing written");
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.j.set_rotation(key, Some(900)).unwrap();
    r.j.save().unwrap();
    let again = Joy::load(d.clone());
    assert_eq!((&again.file, &again.profiles), (&r.j.file, &r.j.profiles));
    assert!(again.files().iter().all(|f| f.1 == FileState::Ok));
    assert_eq!(again.devices(None)[0].name, "Wheel");
    assert!(!again.devices(None)[0].connected);
    let left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(left.len(), 2, "no part files: {left:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn another_systems_files_are_said_and_kept() {
    let d = folder("os");
    let other = if cfg!(windows) { "linux" } else { "windows" };
    let devices = format!("os = {other}\n\n[1209:0001]\nname = Wheel\nclass = pad\n");
    std::fs::write(d.join(DEVICES_FILE), &devices).unwrap();
    std::fs::create_dir_all(d.join("controls")).unwrap();
    std::fs::write(d.join("controls/kind-driving.txt"), format!("os = {other}\ngas.axis = joy:1209:0001/a1\n"))
        .unwrap();
    let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
    assert!(r.j.files().iter().take(2).all(|f| f.1 == FileState::OtherSystem(other.into())));
    r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0)]);
    assert!(r.j.is_named(0), "its class line is not used");
    bound(r.capture(all(BRAKE), 0, A(1), -1.0, 1.0));
    r.j.save().unwrap();
    assert!(r.j.files().iter().all(|f| f.1 == FileState::Ok));
    let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap();
    assert!(read(DEVICES_FILE).contains(devices.trim()), "{}", read(DEVICES_FILE));
    assert!(read("controls/kind-driving.txt").ends_with(&format!("os = {other}\ngas.axis = joy:1209:0001/a1\n")));
    assert!(read("controls/kind-driving.txt").contains("brake.axis"));
    std::fs::remove_dir_all(d).unwrap();
}

/// Edited by hand, or by a second player, while this one runs.
#[test]
fn someone_elses_change_is_not_undone() {
    let d = folder("merge");
    let mut r = Rig { j: Joy::load(d.clone()), ..Rig::new() };
    let key = r.plug(0, 1, "Wheel", Class::Named, &[(A(1), -1.0), (A(2), -1.0)]);
    bound(r.capture(all(GAS), 0, A(1), -1.0, 1.0));
    r.j.save().unwrap();
    let os = romset::bindings::joy::this_os();
    let edit = |f: &str, from: &str, to: &str| {
        let t = std::fs::read_to_string(d.join(f)).unwrap();
        assert!(t.contains(from), "{t}");
        std::fs::write(d.join(f), t.replace(from, to)).unwrap();
    };
    edit(
        "controls/kind-driving.txt",
        &format!("os = {os}\n"),
        &format!("shiftup = KeyP\nos = {os}\nsteer.axis = joy:1209:0001/a0\n"),
    );
    edit(DEVICES_FILE, "name = Wheel\n", "name = Wheel\nrotation = 540\n");
    // Not saved yet, and already in the next game's bindings: one copy.
    bound(r.capture(all(BRAKE), 0, A(2), -1.0, 1.0));
    let next = Bindings::with_profile(r.b.controls(), r.j.profile(Cabinet::Driving), "", &[]);
    assert_eq!(next.joy_for(r.slot("brake.axis")).len(), 1);
    r.j.save().unwrap();
    let again = Joy::load(d.clone());
    let b = Bindings::with_profile(r.b.controls(), again.profile(Cabinet::Driving), "", &[]);
    for role in ["wheel.axis", "gas.axis", "brake.axis"] {
        assert_eq!(b.joy_for(r.slot(role)).len(), 1, "{role}");
    }
    assert_eq!(b.source(r.slot("shiftup")), Source::Profile);
    let k = &again.file.models[&key.model];
    assert_eq!((k.rotation, k.axes.len()), (Some(540), 2));
    std::fs::remove_dir_all(d).unwrap();
}

/// Each kind of cabinet has its own profile, in a file of its own.
#[test]
fn a_kind_of_cabinet_keeps_its_own_profile() {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/joy-kinds");
    let _ = std::fs::remove_dir_all(&d);
    let mut r = Rig::new();
    r.j.dir = Some(d.clone());
    let of = |id: &str| Bindings::defaults(&romset::games::find(id).unwrap().controls);
    let stick = r.plug(1, 0x10, "Example Stick", Class::Named, &[(A(0), 0.0), (A(1), 0.0)]);
    let joy = |element, part| Token::Joy(JoyToken { device: stick, element, part });
    let mut doa = of("doa");
    let hold = r.j.bindings(&doa).into_iter().find(|x| x.role == RoleRef::Role(RoleKind::Button(1))).unwrap();
    assert_eq!((hold.label.as_str(), hold.game_label.as_deref()), ("Button 1", Some("Hold")));
    r.j.bind(&all(RoleRef::P2(RoleKind::Button(1))), joy(B(1), Part::Whole), How::default(), &mut doa).unwrap();
    // The other games of the kind have it (hold is guard there), player 2's;
    // no other kind does.
    let mut vf2 = of("vf2");
    vf2.set_profile(r.j.profile(Cabinet::StickAndButtons), &[]);
    let at = |b: &Bindings, n: &str| b.joy_for(b.slot_named(n).unwrap()).len();
    assert_eq!((at(&vf2, "guard2"), at(&vf2, "guard"), at(&doa, "hold2")), (1, 0, 1));
    assert!(r.j.profile(Cabinet::Driving).slots().is_empty());
    // A flight stick goes both ways from its middle, set up or not.
    let mut sky = of("skytargt");
    r.j.bind(&all(RoleRef::Role(RoleKind::StickX)), joy(A(0), Part::Whole), How::default(), &mut sky).unwrap();
    let token = sky.joy_for(sky.slot_named("stickx.axis").unwrap())[0];
    for v in [-1.0, 0.0, 0.5] {
        r.set(1, A(0), v);
        let got = r.j.axis(&token, AxisUse::TwoWay, WheelTuning::default(), Tuning::default());
        assert!((got - v).abs() < 0.02, "{v}: {got}");
        assert_eq!(r.j.axis(&token, AxisUse::OneWay, WheelTuning::default(), Tuning::default()), 0.0, "no pedal");
    }
    // What the kind does not share is the game's own.
    let mut seg = of("segawski");
    let slide = Target { role: RoleRef::Role(RoleKind::Axis(1)), scope: Scope::Kind };
    assert!(matches!(r.j.bind(&slide, joy(A(1), Part::Whole), How::default(), &mut seg), Err(Refused::No(_))));
    r.j.bind(&game(RoleRef::Input("slide")), joy(A(1), Part::Whole), How::default(), &mut seg).unwrap();
    r.j.save().unwrap();
    let mut files: Vec<_> =
        std::fs::read_dir(d.join("controls")).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, ["kind-flight-stick.txt", "kind-stick-and-buttons.txt"]);
    assert_eq!(Joy::load(d.clone()).profiles, r.j.profiles);
    std::fs::remove_dir_all(d).unwrap();
}

/// The player's pads as `App` wires them: the hub (gates, taps, claims) and
/// the device layer, for one game's bindings.
struct Pads {
    r: Rig,
    hub: crate::padhub::PadHub<Id>,
    axes: BTreeMap<Id, [f32; 8]>,
    pad: Option<Id>,
    loose: StickDirs,
    playing: bool,
}

impl Pads {
    /// `game`, and as many pads of one model as `n`, with ids from 0.
    fn new(game: &str, n: usize) -> Pads {
        let mut r = Rig { b: Bindings::defaults(&romset::games::find(game).unwrap().controls), ..Rig::new() };
        for id in 0..n {
            r.plug(id, 0x28e, "Example Arcade Stick", Class::Pad, &[]);
        }
        let axes = (0..n).map(|id| (id, [0.0; 8])).collect();
        Pads { r, hub: Default::default(), axes, pad: None, loose: StickDirs::default(), playing: true }
    }

    fn name(&mut self, id: Id, role: RoleKind, c: Pressed) {
        let t = self.r.j.pad_token(id, &c, false).unwrap();
        self.r.j.bind(&all(RoleRef::Role(role)), Token::Joy(t), How::default(), &mut self.r.b).unwrap();
        self.hub.claim(self.r.j.claims(&self.r.b));
    }

    fn event(&mut self, id: Id, ev: crate::pad::Event) {
        let r = if self.hub.is_claimed(id) {
            self.hub.claimed_event(id, ev, self.pad, self.playing)
        } else {
            self.hub.event(id, ev, self.pad)
        };
        if r.took_over {
            self.pad = Some(id);
        }
        match r.forward {
            Some(crate::pad::Event::Pressed(b)) if self.playing => self.hub.tap(id, b),
            Some(crate::pad::Event::Released(b)) => self.hub.gate_mut(id).release(b, self.r.now),
            _ => {}
        }
    }

    fn press(&mut self, id: Id, b: PadButton) {
        self.event(id, crate::pad::Event::Pressed(crate::controls::button(b)));
    }

    fn release(&mut self, id: Id, b: PadButton) {
        self.event(id, crate::pad::Event::Released(crate::controls::button(b)));
    }

    fn push(&mut self, id: Id, a: PadAxis, v: f32) {
        self.axes.get_mut(&id).unwrap()[PadAxis::ALL.iter().position(|x| *x == a).unwrap()] = v;
        self.event(id, crate::pad::Event::Axis(gilrs::Axis::LeftStickX, v));
    }

    /// The buttons the game sees in one frame.
    fn frame(&mut self) -> Vec<&'static str> {
        for &id in self.hub.claimed() {
            let held = |b| self.hub.pad_button(id, crate::controls::button(b));
            self.r.j.feed_pad(id, self.axes[&id], held, 0.15);
        }
        // The pad in use, unless it is claimed, has the ordinary sticks.
        let free = self.pad.filter(|&p| !self.hub.is_claimed(p)).map_or([0.0; 8], |p| self.axes[&p]);
        let at = |a| free[PadAxis::ALL.iter().position(|x| *x == a).unwrap()];
        let (l, r) =
            ((at(PadAxis::LeftStickX), at(PadAxis::LeftStickY)), (at(PadAxis::RightStickX), at(PadAxis::RightStickY)));
        let dirs = self.loose.update(l, r, 0.15);
        let ordinary = |i: &Input| match i {
            Input::Pad(b) if b.is_stick_dir() => dirs.held(*b),
            Input::Pad(b) => self.hub.button(crate::controls::button(*b)),
            Input::Key(_) => false,
        };
        let b = &self.r.b;
        let on = |i: &usize| {
            b.button(*i).iter().any(ordinary) || b.joy_for(Slot::Button(*i)).iter().any(|t| self.r.j.button(t))
        };
        let v = (0..b.controls().buttons.len()).filter(on).map(|i| b.controls().buttons[i].name).collect();
        self.hub.end_read();
        v
    }
}

/// The button of a game that has a role.
fn button_of(b: &Bindings, role: RoleKind) -> &'static str {
    match Joy::slot(b, RoleRef::Role(role)) {
        Some(Slot::Button(i)) => b.controls().buttons[i].name,
        s => panic!("{role:?}: {s:?}"),
    }
}

/// Two arcade sticks of one model, one for each of Virtual-On's levers
/// (whichever way the sticks send their lever): neither reaches the other's.
#[test]
fn two_identical_pads_play_one_lever_each() {
    use romset::controls::Dir;
    let dirs = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
    let dpad = [PadButton::DPadUp, PadButton::DPadDown, PadButton::DPadLeft, PadButton::DPadRight];
    let (x, y) = (PadAxis::LeftStickX, PadAxis::LeftStickY);
    let stick = [(y, -1.0), (y, 1.0), (x, -1.0), (x, 1.0)];
    for by_stick in [false, true] {
        let mut p = Pads::new("von", 3);
        for i in 0..4 {
            let c = if by_stick { Pressed::Axis(stick[i].0, stick[i].1 < 0.0) } else { Pressed::Button(dpad[i]) };
            p.name(0, RoleKind::LeftLever(dirs[i]), c.clone());
            p.name(1, RoleKind::RightLever(dirs[i]), c);
        }
        for (pad, button) in [(0, RoleKind::LeftButton(1)), (1, RoleKind::RightButton(1))] {
            p.name(pad, button, Pressed::Button(PadButton::South));
        }
        assert_eq!(p.hub.claimed(), [0, 1]);
        for pad in [0, 1] {
            let lever = |d| if pad == 0 { RoleKind::LeftLever(d) } else { RoleKind::RightLever(d) };
            for i in 0..4 {
                let want = vec![button_of(&p.r.b, lever(dirs[i]))];
                if by_stick {
                    p.push(pad, stick[i].0, stick[i].1);
                    assert_eq!(p.frame(), want, "pad {pad}");
                    p.push(pad, stick[i].0, 0.0);
                } else {
                    p.press(pad, dpad[i]);
                    assert_eq!(p.frame(), want, "pad {pad}");
                    p.release(pad, dpad[i]);
                }
                assert!(p.frame().is_empty());
            }
            // A press over before the game reads lasts one frame.
            p.press(pad, PadButton::South);
            p.release(pad, PadButton::South);
            let fire = if pad == 0 { RoleKind::LeftButton(1) } else { RoleKind::RightButton(1) };
            assert_eq!(p.frame(), [button_of(&p.r.b, fire)]);
            // What else is on it does nothing here: its ordinary layout is off.
            for b in PadButton::ALL.into_iter().filter(|b| *b != PadButton::South && (by_stick || !dpad.contains(b))) {
                p.press(pad, b);
                assert!(p.frame().is_empty(), "pad {pad} {b:?}");
                p.release(pad, b);
            }
            p.push(pad, PadAxis::RightStickY, -1.0);
            assert!(p.frame().is_empty());
            p.push(pad, PadAxis::RightStickY, 0.0);
        }
        // A third pad plays as ever, and keeps its sticks while the others are used.
        p.push(2, y, -1.0);
        let third = p.frame();
        assert!(!third.is_empty() && p.pad == Some(2));
        p.press(0, PadButton::South);
        p.release(0, PadButton::South);
        assert_eq!((p.pad, p.frame().len()), (Some(2), third.len() + 1));
        assert_eq!(p.frame(), third);
        // In the menu a claimed pad is a pad like any other.
        p.playing = false;
        p.press(1, PadButton::South);
        assert_eq!(p.pad, Some(1));
    }
}

/// One ordinary gamepad plays Virtual-On as ever.
#[test]
fn one_gamepad_keeps_its_ordinary_layout() {
    let mut p = Pads::new("von", 1);
    assert!(p.r.j.claims(&p.r.b).is_empty());
    assert_eq!(p.r.j.stick_sides(&p.r.b), [None, None]);
    p.press(0, PadButton::South);
    assert!(!p.frame().is_empty());
}

#[test]
fn a_pad_is_claimed_only_where_its_name_is_bound() {
    let mut p = Pads::new("von", 2);
    p.name(1, RoleKind::LeftButton(1), Pressed::Button(PadButton::South));
    assert_eq!(p.r.j.claims(&p.r.b), [1]);
    assert!(p.r.j.claims(&Bindings::defaults(&romset::games::DAYTONA.controls)).is_empty(), "another kind of game");
    assert!(p.r.j.file.models[&p.r.j.devs[1].key.model].axes.is_empty(), "no calibration to keep");
    assert_eq!(p.r.j.devices(Some(&p.r.b))[1].setup, Setup::Ready);
    // Read as a named device it is no pad: its names give nothing.
    let key = p.r.j.devs[1].key;
    p.r.j.set_class(key, Some(Class::Named)).unwrap();
    assert!(p.r.j.claims(&p.r.b).is_empty() && p.r.j.pad_token(1, &Pressed::Button(PadButton::South), false).is_none());
    p.r.j.set_class(key, None).unwrap();
    // Unplugged, it is nobody's; back, it is this one again.
    p.r.j.event(SrcEvent::Disconnected(1), p.r.now);
    assert!(p.r.j.claims(&p.r.b).is_empty());
    assert!(!p.r.j.bindings(&p.r.b).iter().any(|r| !r.named.tokens.is_empty() && r.named.connected));
}

/// A pad's axes as a wheel, pedals and a flight stick, past the pads' own tuning.
#[test]
fn a_named_pads_axes_are_tuned_as_a_pads() {
    let mut p = Pads::new("daytona", 1);
    let token = |p: &Pads, a, neg| p.r.j.pad_token(0, &Pressed::Axis(a, neg), true).unwrap();
    let (steer, gas) = (token(&p, PadAxis::LeftStickX, false), token(&p, PadAxis::RightTrigger, false));
    p.r.j.bind(&all(STEER), Token::Joy(steer), How::default(), &mut p.r.b).unwrap();
    p.r.j.bind(&all(GAS), Token::Joy(gas), How::default(), &mut p.r.b).unwrap();
    // Its stick to one side is a button's; that it steers is asked about, or refused.
    let left = p.r.j.pad_token(0, &Pressed::Axis(PadAxis::LeftStickX, true), false).unwrap();
    assert!(matches!(p.r.j.bind(&all(UP), Token::Joy(left), How::default(), &mut p.r.b), Err(Refused::No(_))));
    assert!(matches!(p.r.j.bind(&all(UP), Token::Joy(steer), How::default(), &mut p.r.b), Err(Refused::No(_))));
    let mut axes = [0.0; 8];
    axes[1] = -0.5;
    axes[6] = 0.75;
    p.r.j.feed_pad(0, axes, |_| false, 0.15);
    let t = Tuning::default();
    let read = |x: &JoyToken, how| p.r.j.axis(x, how, WheelTuning { lock: 270, ..Default::default() }, t);
    assert_eq!(read(&steer, AxisUse::Steering), t.steer.apply(-0.5));
    assert_eq!(read(&steer, AxisUse::TwoWay), t.stick.apply(-0.5));
    let back = JoyToken { part: Part::Inverted, ..steer };
    assert_eq!(read(&back, AxisUse::Steering), t.steer.apply(0.5));
    assert_eq!((read(&steer, AxisUse::OneWay), read(&gas, AxisUse::OneWay)), (0.0, 0.75), "a pedal never goes below");
}

/// Virtual-On with a stick bound to each lever, at the next start: which of
/// the two is which is not known.
fn next_start() -> Pads {
    let mut p = Pads::new("von", 2);
    p.name(0, RoleKind::LeftButton(1), Pressed::Button(PadButton::South));
    p.name(1, RoleKind::RightButton(1), Pressed::Button(PadButton::South));
    p.name(0, RoleKind::Start, Pressed::Button(PadButton::Start));
    assert_eq!(p.r.j.who(&p.r.b), None, "bound just now: known");
    p.r.j.which = Default::default();
    p
}

impl Pads {
    /// A pad is pressed while a capture runs: it is asked about first.
    fn press_first(&mut self, b: &Bindings) {
        let model = self.r.j.devs[0].key.model;
        assert!(self.r.j.pad_first(model, all(UP), b));
    }

    /// `App`'s poll: the claims, and the question if `ask`.
    fn poll(&mut self, ask: bool) {
        let ids = self.r.j.playing(Some(&self.r.b), ask);
        self.hub.claim(ids);
    }

    /// A pad's event as `App` takes it: the question's first.
    fn told(&mut self, id: Id, on: bool, b: PadButton) -> bool {
        let g = crate::controls::button(b);
        let ev = if on { crate::pad::Event::Pressed(g) } else { crate::pad::Event::Released(g) };
        let kept = self.r.j.who_pad(id, ev);
        if !kept {
            self.event(id, ev);
        }
        kept
    }

    /// A button of pad `id` as gilrs tells it: the raw element and the pad's event, in either order.
    fn button(&mut self, id: Id, on: bool, raw_first: bool) {
        for raw in [raw_first, !raw_first] {
            if raw {
                self.r.set(id, B(0), on as u8 as f32);
            } else {
                self.told(id, on, PadButton::South);
            }
        }
    }
}

#[test]
fn which_of_two_is_which_is_asked_before_they_play() {
    for raw_first in [true, false] {
        for answer in [0, 1] {
            let mut p = next_start();
            p.poll(true);
            let w = p.r.j.who(&p.r.b).unwrap();
            assert_eq!((w.unit, w.does.as_str()), (1, "Left stick"));
            assert!(p.r.j.who_said(p.r.now).unwrap().contains("the left one"));
            assert_eq!(p.r.j.who_said(p.r.now), None, "said once, then again in a while");
            assert_eq!(p.hub.claimed(), [0, 1]);
            // The press answers, and is not the game's however long it is held.
            p.button(answer, true, raw_first);
            assert!(p.frame().is_empty());
            p.poll(true);
            assert_eq!(p.r.j.who(&p.r.b), None, "the other one is the other");
            assert!(p.frame().is_empty(), "still held");
            p.button(answer, false, raw_first);
            p.poll(true);
            assert!(p.frame().is_empty());
            // Now each plays its own.
            for (id, role) in [(answer, RoleKind::LeftButton(1)), (1 - answer, RoleKind::RightButton(1))] {
                p.button(id, true, raw_first);
                assert_eq!(p.frame(), [button_of(&p.r.b, role)], "answered by {answer}, pressed {id}");
                p.button(id, false, raw_first);
                assert!(p.frame().is_empty());
            }
        }
    }
}

#[test]
fn until_it_is_answered_they_give_nothing_and_the_menu_has_them() {
    let mut p = next_start();
    // The menu is open: no press answers, and none is kept from it.
    p.poll(false);
    p.playing = false;
    p.button(1, true, true);
    p.button(1, false, true);
    assert_eq!(p.pad, Some(1));
    assert!(p.r.j.who(&p.r.b).is_some() && !p.r.j.is_kept(1));
    assert!(!p.r.j.button(&JoyToken::parse("joy:1209:028e#2/South").unwrap()));
    // Cancelled: the order they came in, and swapped.
    p.playing = true;
    let model = p.r.j.devs[0].key.model;
    p.r.j.who_cancel(model);
    p.poll(true);
    let left = button_of(&p.r.b, RoleKind::LeftButton(1));
    let right = button_of(&p.r.b, RoleKind::RightButton(1));
    p.button(0, true, true);
    assert_eq!(p.frame(), [left]);
    p.r.j.swap(model).unwrap();
    p.poll(true);
    assert_eq!(p.frame(), [right], "held, and the other's now");
    p.button(0, false, true);
    // One unplugged, and back: the other stayed, so it is that one.
    p.r.j.event(SrcEvent::Disconnected(0), p.r.now);
    p.poll(true);
    assert_eq!(p.r.j.who(&p.r.b), None, "there is one");
    assert!(p.r.j.swap(model).is_err());
    p.r.plug(0, 0x28e, "Example Arcade Stick", Class::Pad, &[]);
    p.poll(true);
    assert_eq!(p.r.j.who(&p.r.b), None);
    p.button(0, true, true);
    assert_eq!(p.frame(), [right], "still the right one");
    p.button(0, false, true);
    p.frame();
    // Both unplugged: which comes back first says nothing.
    for id in [0, 1] {
        p.r.j.event(SrcEvent::Disconnected(id), p.r.now);
    }
    for id in [1, 0] {
        p.r.plug(id, 0x28e, "Example Arcade Stick", Class::Pad, &[]);
    }
    p.poll(true);
    assert!(p.r.j.who(&p.r.b).is_some());
    assert!(p.frame().is_empty());
}

#[test]
fn only_a_game_that_tells_them_apart_asks() {
    let mut p = next_start();
    let of = |id: &str| Bindings::defaults(&romset::games::find(id).unwrap().controls);
    assert!(p.r.j.who(&of("daytona")).is_none());
    // One is bound and the other not: the wrong one could be the one that plays.
    let mut one = of("vf2");
    let t = p.r.j.pad_token(0, &Pressed::Button(PadButton::South), false).unwrap();
    // (As its file has it: `bind` waits for the answer.)
    let slot = Joy::slot(&one, RoleRef::P2(RoleKind::Button(1))).unwrap();
    assert!(one.set_joy(slot, Some(vec![t])));
    assert_eq!(p.r.j.who(&one).unwrap().does, "Player 2");
    assert_eq!(p.r.j.playing(Some(&one), true), [0, 1], "neither has its ordinary layout");
    // Both for the same: nothing to tell apart.
    let both = JoyToken { device: DeviceKey { unit: 2, ..t.device }, ..t };
    assert!(one.set_joy(slot, Some(vec![t, both])));
    assert_eq!(p.r.j.who(&one), None);
}

/// Three, and devices with no buttons: one question for each but the last.
#[test]
fn pedals_answer_by_being_pressed_and_three_take_two_questions() {
    let mut r = Rig::new();
    for id in 0..3 {
        r.plug(id, 9, "Pedal", Class::Named, &[(A(1), -1.0)]);
    }
    let pedal = AxisCal { range: Range::Pedal { rest: -1.0, full: 1.0 }, noise: 0.01, provisional: false };
    r.j.known(r.j.devs[0].key).axes.insert(A(1), pedal);
    for (unit, role) in [(1, "gas.axis"), (2, "brake.axis"), (3, "view1")] {
        let t = JoyToken { device: DeviceKey { unit, ..r.j.devs[0].key }, element: A(1), part: Part::Whole };
        assert!(r.b.set_joy(r.slot(role), Some(vec![t])));
    }
    let asked = |r: &Rig| r.j.who(&r.b).map(|w| w.unit);
    r.j.playing(Some(&r.b), true);
    assert_eq!(asked(&r), Some(1));
    r.set(2, A(1), -0.4);
    assert_eq!(asked(&r), Some(1), "a foot on it is no answer");
    r.set(2, A(1), 1.0);
    r.j.playing(Some(&r.b), true);
    assert_eq!((asked(&r), r.read("gas.axis")), (Some(2), 0.0));
    r.set(2, A(1), -1.0);
    // The one that is known pressed again answers nothing.
    r.set(2, A(1), 1.0);
    r.set(2, A(1), -1.0);
    r.j.playing(Some(&r.b), true);
    assert_eq!((asked(&r), r.j.devs[2].key.unit), (Some(2), 1));
    r.set(0, A(1), 1.0);
    r.j.playing(Some(&r.b), true);
    assert_eq!((asked(&r), r.read("brake.axis")), (None, 0.0), "held since it answered");
    r.set(0, A(1), -1.0);
    for (id, role) in [(2, "gas.axis"), (0, "brake.axis")] {
        r.set(id, A(1), 1.0);
        assert_eq!(r.read(role), 1.0);
        r.set(id, A(1), -1.0);
    }
}

/// A foot is on the pedal as the question comes (a replug in a race): letting
/// go is no answer, and the pedal is not left dead.
#[test]
fn letting_go_is_no_answer() {
    for calibrated in [true, false] {
        let mut r = Rig::new();
        for id in 0..2 {
            r.plug(id, 9, "Pedal", Class::Named, &[(A(1), 1.0), (B(1), 0.0)]);
        }
        let key = r.j.devs[0].key;
        if calibrated {
            let c = AxisCal { range: Range::Pedal { rest: -1.0, full: 1.0 }, noise: 0.01, provisional: false };
            r.j.known(key).axes.insert(A(1), c);
        }
        let t = |unit| JoyToken { device: DeviceKey { unit, ..key }, element: A(1), part: Part::Whole };
        assert!(
            r.b.set_joy(r.slot("gas.axis"), Some(vec![t(1)])) && r.b.set_joy(r.slot("brake.axis"), Some(vec![t(2)]))
        );
        r.j.playing(Some(&r.b), true);
        r.set(1, A(1), -1.0);
        r.j.playing(Some(&r.b), true);
        assert_eq!(r.j.who(&r.b).map(|w| w.unit), Some(1), "calibrated {calibrated}");
        // Pressed, it is one; without a calibration only a button is.
        r.set(1, if calibrated { A(1) } else { B(1) }, 1.0);
        r.j.playing(Some(&r.b), true);
        assert_eq!((r.j.who(&r.b), r.j.devs[1].key.unit), (None, 1));
        r.set(1, if calibrated { A(1) } else { B(1) }, 0.0);
        r.set(1, A(1), -1.0);
        r.set(1, A(1), 1.0);
        assert_eq!(r.read("gas.axis"), if calibrated { 1.0 } else { 0.0 });
    }
}

/// Bindings that mean nothing of the devices as they are read ask nothing.
#[test]
fn numbers_bound_to_two_pads_are_no_question() {
    let mut p = Pads::new("von", 2);
    let key = p.r.j.devs[0].key;
    let slot = Joy::slot(&p.r.b, RoleRef::Role(RoleKind::LeftButton(1))).unwrap();
    assert!(p.r.b.set_joy(slot, Some(vec![JoyToken { device: key, element: B(8), part: Part::Whole }])));
    assert!(p.r.j.who(&p.r.b).is_none() && p.r.j.playing(Some(&p.r.b), true).is_empty());
    p.r.j.set_class(key, Some(Class::Named)).unwrap();
    assert!(p.r.j.who(&p.r.b).is_some(), "as named devices they are told apart");
}

/// A gun's trigger on a named device fires beside what aims it.
#[test]
fn a_guns_trigger_can_be_a_named_devices() {
    let mut r = Rig { b: Bindings::defaults(&romset::games::find("vcop").unwrap().controls), ..Rig::new() };
    let key = r.plug(0, 7, "Example Pedal", Class::Named, &[(B(1), 0.0)]);
    let t = Token::Joy(JoyToken { device: key, element: B(1), part: Part::Whole });
    r.j.bind(&all(RoleRef::Role(RoleKind::Trigger)), t, How::default(), &mut r.b).unwrap();
    r.set(0, B(1), 1.0);
    let trigger = r.b.controls().guns[0].trigger;
    assert!(r.held(trigger));
}

/// Two sticks whose triggers are axes: a pull answers, and is held until let go.
#[test]
fn a_pads_trigger_answers_and_start_and_select_do_not() {
    let mut p = next_start();
    p.r.j.who_cancel(p.r.j.devs[0].key.model);
    p.name(1, RoleKind::RightButton(2), Pressed::Axis(PadAxis::LeftTrigger, false));
    p.name(0, RoleKind::LeftButton(2), Pressed::Axis(PadAxis::LeftTrigger, false));
    p.r.j.which = Default::default();
    p.poll(true);
    for b in [PadButton::Start, PadButton::Select] {
        assert!(!p.told(1, true, b), "the menu's");
        p.told(1, false, b);
    }
    assert!(p.r.j.who(&p.r.b).is_some());
    let trigger = PadButton::LeftTrigger;
    // The raw axis, resting at -1 with nothing to say so, then the pad's press.
    p.r.set(1, A(2), -1.0);
    p.r.set(1, A(2), 0.9);
    assert!(p.r.j.who(&p.r.b).is_some());
    assert!(p.told(1, true, trigger));
    p.poll(true);
    assert_eq!((p.r.j.who(&p.r.b), p.r.j.devs[1].key.unit), (None, 1));
    assert!(p.frame().is_empty(), "held since it answered");
    p.r.set(1, A(2), -1.0);
    p.told(1, false, trigger);
    p.told(1, true, trigger);
    assert_eq!(p.frame(), [button_of(&p.r.b, RoleKind::LeftButton(2))]);
}

/// What only the other one has bound may be a wrong button on this one.
#[test]
fn a_button_that_only_the_other_has_answers_nothing() {
    let mut p = next_start();
    p.r.j.who_cancel(p.r.j.devs[0].key.model);
    p.name(1, RoleKind::RightButton(2), Pressed::Button(PadButton::East));
    p.r.j.which = Default::default();
    p.poll(true);
    assert!(p.told(0, true, PadButton::East));
    p.told(0, false, PadButton::East);
    p.poll(true);
    assert_eq!(p.r.j.who(&p.r.b).unwrap().does, "Left stick");
    let said = p.r.j.who_said(p.r.now).unwrap();
    assert_eq!(said, "That button belongs to the other one. Press another on the one for: Left stick");
    assert_eq!(p.r.j.who_said(p.r.now), None, "once");
    // One that neither has is as good as any.
    assert!(p.told(0, true, PadButton::North));
    p.poll(true);
    assert_eq!((p.r.j.who(&p.r.b), p.r.j.devs[0].key.unit), (None, 1));
}

/// One wheel that shows as two devices of one id: nothing to ask, and a
/// natural move is not taken for an answer.
#[test]
fn one_wheel_as_two_devices_is_not_asked_about() {
    let mut r = Rig::new();
    let wheel = r.plug(0, 1, "Wheel", Class::Named, &[(A(0), 0.0)]);
    let rim = r.plug(1, 1, "Wheel", Class::Named, &[(B(3), 0.0)]);
    let t = |device, element| Some(vec![JoyToken { device, element, part: Part::Whole }]);
    assert!(r.b.set_joy(r.slot("wheel.axis"), t(wheel, A(0))) && r.b.set_joy(r.slot("shiftup"), t(rim, B(3))));
    r.j.playing(Some(&r.b), true);
    assert_eq!(r.j.who(&r.b), None);
    r.set(1, B(3), 1.0);
    assert!(r.held("shiftup"));
    // They can be exchanged all the same: they may have come the other way round.
    let (model, _) = r.j.swappable(&r.b).unwrap();
    r.j.swap(model).unwrap();
    assert!(!r.held("shiftup"));
    assert_eq!(r.j.swappable(&Bindings::defaults(&romset::games::find("von").unwrap().controls)), None);
}

/// Before something new is bound beside bindings that may be the other's.
#[test]
fn which_is_which_comes_before_a_capture() {
    let mut p = next_start();
    // Set up for another kind of game: this one has none of it.
    let mut b = Bindings::defaults(&romset::games::DAYTONA.controls);
    assert_eq!(p.r.j.who(&b), None);
    p.r.j.capture_start(all(UP), &b, p.r.now);
    p.press_first(&b);
    let CaptureState::Which(w) = p.r.j.capture_poll(&mut b, p.r.now) else { panic!() };
    assert_eq!((w.unit, w.does.as_str()), (1, "Left stick"));
    assert!(p.r.j.busy() && p.r.j.who_said(p.r.now).is_none(), "the page has it");
    p.r.j.playing(None, false);
    // Bound without a capture it is refused, and nothing changes.
    let kept = b.clone();
    let t =
        JoyToken { device: p.r.j.devs[1].key, element: Element::of_pad_button(PadButton::South), part: Part::Whole };
    let no = p.r.j.bind(&all(UP), Token::Joy(t), How { take: true, add: false }, &mut b);
    assert!(matches!(no, Err(Refused::No(_))) && b.slots() == kept.slots());
    assert!(p.r.j.bind_found(t.device, &cal::Summary::default(), &mut b).is_err());
    assert!(p.told(1, true, PadButton::South));
    assert!(matches!(p.r.j.capture_poll(&mut b, p.r.now), CaptureState::Waiting { let_go: true, .. }));
    p.told(1, false, PadButton::South);
    let s = p.r.j.capture_poll(&mut b, p.r.now);
    assert_eq!(s, CaptureState::Waiting { moving: None, let_go: false, again: false }, "now it captures");
    assert_eq!(p.r.j.devs[1].key.unit, 1);
    p.r.j.capture_cancel();
    // Known now, so not asked again; and given up, nothing is left of it.
    p.r.j.capture_start(all(UP), &b, p.r.now);
    assert!(matches!(p.r.j.capture_poll(&mut b, p.r.now), CaptureState::Waiting { .. }));
    p.r.j.which = Default::default();
    p.r.j.capture_start(all(UP), &b, p.r.now);
    p.press_first(&b);
    assert!(p.r.j.is_kept(0));
    p.r.j.capture_cancel();
    assert!(!p.r.j.busy() && !p.r.j.is_kept(0));
}

/// A calibration started while a capture waits for an answer ends the question.
#[test]
fn a_calibration_ends_a_waiting_question() {
    let mut p = next_start();
    let pedals = p.r.plug(7, 9, "Pedals", Class::Named, &[(A(0), -1.0)]);
    let b = Bindings::defaults(&romset::games::DAYTONA.controls);
    p.r.j.capture_start(all(UP), &b, p.r.now);
    p.press_first(&b);
    assert!(p.r.j.is_kept(0));
    p.r.j.calibrate_start(pedals, &[], p.r.now).unwrap();
    assert!(p.r.j.which.waiting.is_none() && !p.r.j.is_kept(0));
}

/// Twins bound alike raise no question, and the first new line that tells
/// them apart does not stop the rest of the set.
#[test]
fn a_set_for_one_of_two_bound_alike_is_bound_whole() {
    let twins = |elements: [Element; 2]| {
        let mut r = Rig::new();
        for id in 0..2 {
            r.plug(id, 1, "Wheel", Class::Named, &[(A(0), 0.0), (A(1), -1.0), (A(2), -1.0), (B(3), 0.0), (B(4), 0.0)]);
        }
        let (one, two) = (r.j.devs[0].key, r.j.devs[1].key);
        let t = |device, element| JoyToken { device, element, part: Part::Whole };
        // As a file of an earlier session has it.
        assert!(r.b.set_joy(r.slot("view1"), Some(vec![t(one, elements[0]), t(two, elements[1])])));
        (r, one, two)
    };
    let role = |r: RoleRef| if let RoleRef::Role(k) = r { cal::Found::Role(k) } else { unreachable!() };
    let whole = Part::Whole;
    let found = vec![(role(STEER), A(0), whole), (role(GAS), A(1), whole), (role(BRAKE), A(2), whole)];
    let set = cal::Summary { found, ..Default::default() };
    let bound_to = |r: &Rig, key: DeviceKey| {
        let has = |s: &&str| r.b.joy_for(r.slot(s)).iter().any(|t| t.device == key);
        ["wheel.axis", "gas.axis", "brake.axis"].iter().filter(|s| has(s)).count()
    };
    // Alike; and each with an element of its own, which raises none either.
    for elements in [[B(3), B(3)], [B(3), B(4)]] {
        let (mut r, one, _) = twins(elements);
        assert_eq!(r.j.who(&r.b), None);
        r.j.bind_found(one, &set, &mut r.b).unwrap();
        assert_eq!(bound_to(&r, one), 3, "{elements:?}");
    }
    // One at a time too.
    let (mut r, _, two) = twins([B(3), B(3)]);
    for (role, element) in [(STEER, A(0)), (GAS, A(1)), (BRAKE, A(2))] {
        let t = Token::Joy(JoyToken { device: two, element, part: whole });
        r.j.bind(&all(role), t, How::default(), &mut r.b).unwrap();
    }
    assert_eq!((bound_to(&r, two), r.j.who(&r.b)), (3, None));
}

/// Pulled out and plugged in again, a device that was used is still known for
/// a controller, before it moves again.
#[test]
fn a_device_plugged_in_again_is_still_listed() {
    let mut r = Rig::dump(LINUX);
    let likely = |r: &Rig| r.j.devices(None).iter().filter(|d| d.connected && d.likely).count();
    r.until(11.0);
    assert_eq!(likely(&r), 4);
    r.until(12.5);
    assert_eq!(likely(&r), 3);
    r.until(13.5);
    assert_eq!(likely(&r), 4);
}

/// Typing on a keyboard is no use of a controller.
#[test]
fn an_ordinary_key_is_no_use() {
    use super::source::counts_as_use;
    // KEY_A, a media key (KEY_OK), BTN_TRIGGER, BTN_SOUTH, BTN_TRIGGER_HAPPY1.
    for (n, linux) in [(30, false), (0x160, false), (0x120, true), (0x130, true), (0x2c0, true)] {
        assert_eq!(counts_as_use(B(n), "linux"), linux, "{n:#x}");
        assert!(counts_as_use(B(n), "windows"));
    }
    assert!(counts_as_use(A(0), "linux"));
}

/// The sticks are asked about for a wheel's binding only if one is pressed.
#[test]
fn a_wheel_is_bound_without_asking_about_the_sticks() {
    let mut p = next_start();
    let wheel_game = Bindings::defaults(&romset::games::DAYTONA.controls);
    let mut b = wheel_game;
    p.r.j.capture_start(all(GAS), &b, p.r.now);
    let state = p.r.j.capture_poll(&mut b, p.r.now);
    assert!(!matches!(state, CaptureState::Which(_)), "{state:?}");
    p.press_first(&b);
    let state = p.r.j.capture_poll(&mut b, p.r.now);
    assert!(matches!(state, CaptureState::Which(_)), "{state:?}");
}

#[test]
fn a_button_is_shown_by_its_number_not_its_evdev_code() {
    use super::button_number as n;
    assert_eq!([288, 295, 303, 704, 711].map(|c| n(c, "linux")), [1, 8, 16, 17, 24]);
    assert_eq!((n(304, "linux"), n(0, "windows"), n(1, "macos")), (304, 1, 1));
    let mut r = Rig::new();
    let key = r.plug(1, 1, "Wheel", Class::Named, &[(B(0x123), 0.0)]);
    let shown = r.j.live(key)[0].label.clone();
    assert_eq!(shown, if cfg!(target_os = "linux") { "Button 4" } else { &shown });
}

/// Twins with their places, a start of the program at a time: the files are
/// read again each time.
struct Starts {
    dir: PathBuf,
    r: Rig,
}

const STICK: (u16, u16) = (0x045e, 0x028e);

impl Starts {
    /// Virtual-On with a lever on each of the first two and Start on
    /// `third`'s button; set up by hand, so that nothing is known yet.
    fn new(name: &str, third: Option<&str>) -> Starts {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("controls")).unwrap();
        let third = third.map_or(String::new(), |b| format!("start = joy:045e:028e#3/{b}\n"));
        let os = romset::bindings::joy::this_os();
        let text =
            format!("os = {os}\nleft.button1 = joy:045e:028e/South\nright.button1 = joy:045e:028e#2/South\n{third}");
        std::fs::write(dir.join("controls/kind-twin-stick.txt"), text).unwrap();
        let r = Rig { b: Bindings::defaults(&romset::games::find("von").unwrap().controls), ..Rig::new() };
        Starts { dir, r }
    }

    /// Start again with these connected, in this order: what is asked in the game.
    fn start(&mut self, places: &[Option<u64>]) -> Option<String> {
        self.r.j = Joy::load(self.dir.clone());
        self.r.b = Bindings::defaults(&romset::games::find("von").unwrap().controls);
        self.r.b.set_profile(self.r.j.profile(Cabinet::TwinStick), romset::bindings::RESERVED_KEYS);
        for (id, at) in places.iter().enumerate() {
            self.r.pad_at(id, STICK, "Example Stick", *at);
        }
        self.ask()
    }

    fn ask(&mut self) -> Option<String> {
        self.r.j.playing(Some(&self.r.b), true);
        self.r.j.who(&self.r.b).map(|w| w.does)
    }

    /// Pressed, and let go: the answer.
    fn press(&mut self, id: Id) -> Option<String> {
        for e in [crate::pad::Event::Pressed(gilrs::Button::North), crate::pad::Event::Released(gilrs::Button::North)] {
            self.r.j.who_pad(id, e);
        }
        self.ask()
    }

    /// The number each device has, by its id.
    fn units(&self) -> Vec<u8> {
        let mut v: Vec<_> = self.r.j.devs.iter().map(|d| (d.id, d.key.unit)).collect();
        v.sort();
        v.into_iter().map(|d| d.1).collect()
    }

    fn note(&mut self) -> Option<String> {
        self.r.j.who_said(self.r.now)
    }
}

impl Drop for Starts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const P: [Option<u64>; 5] = [Some(11), Some(12), Some(13), Some(14), Some(15)];

#[test]
fn twins_are_known_at_the_next_start_whatever_order_they_come_in() {
    let mut s = Starts::new("twins-places", None);
    assert_eq!(s.start(&[P[0], P[1]]).as_deref(), Some("Left stick"));
    assert_eq!(s.press(1), None);
    assert_eq!(s.units(), [2, 1]);
    for _ in 0..2 {
        assert_eq!((s.start(&[P[0], P[1]]), s.units()), (None, vec![2, 1]));
        assert_eq!((s.start(&[P[1], P[0]]), s.units()), (None, vec![1, 2]));
        assert_eq!(s.note(), None);
    }
    // One alone is itself, and the other when it comes.
    assert_eq!((s.start(&[P[0]]), s.units()), (None, vec![2]));
    s.r.pad_at(1, STICK, "Example Stick", P[1]);
    assert_eq!((s.ask(), s.units()), (None, vec![2, 1]));
    // Both unplugged in a game, and back the other way round.
    s.r.unplug(0);
    s.r.unplug(1);
    s.r.pad_at(0, STICK, "Example Stick", P[1]);
    s.r.pad_at(1, STICK, "Example Stick", P[0]);
    assert_eq!((s.ask(), s.units()), (None, vec![1, 2]));
    // A swap is kept too.
    let model = s.r.j.devs[0].key.model;
    s.r.j.swap(model).unwrap();
    assert_eq!((s.start(&[P[0], P[1]]), s.units()), (None, vec![1, 2]));
}

#[test]
fn a_pad_of_the_same_model_does_not_take_a_sticks_part() {
    let mut s = Starts::new("twins-stranger", None);
    s.start(&[P[0], P[1]]);
    s.press(0);
    for order in [[P[2], P[1], P[0]], [P[1], P[2], P[0]], [P[1], P[0], P[2]]] {
        assert_eq!(s.start(&order), None);
        let want: Vec<u8> = order.iter().map(|p| [1, 2, 3][p.unwrap() as usize - 11]).collect();
        assert_eq!(s.units(), want, "{order:?}");
    }
}

#[test]
fn twins_that_nothing_tells_apart_are_as_last_time_and_not_asked_about() {
    let mut s = Starts::new("twins-order", None);
    // No place at all, and one that both have.
    for same in [None, P[0]] {
        let _ = std::fs::remove_file(s.dir.join("devices.txt"));
        assert!(s.start(&[same, same]).is_some());
        s.press(1);
        assert_eq!((s.start(&[same, same]), s.units()), (None, vec![2, 1]));
        assert_eq!(s.note(), None, "it was never told by a place");
    }
}

/// A place that changes with every start must not ask with every start.
#[test]
fn twins_in_other_places_are_as_last_time_and_it_is_said() {
    let mut s = Starts::new("twins-moved", None);
    s.start(&[P[0], P[1]]);
    s.press(1);
    assert_eq!((s.start(&[P[2], P[3]]), s.units()), (None, vec![2, 1]));
    assert!(s.note().unwrap().contains("Wrong way round? Swap them in Settings"));
    assert_eq!(s.note(), None, "once");
    // Those places are kept now.
    assert_eq!((s.start(&[P[3], P[2]]), s.units(), s.note()), (None, vec![1, 2], None));
    // One moved: it is the one that is left.
    assert_eq!((s.start(&[P[4], P[3]]), s.units(), s.note()), (None, vec![2, 1], None));
    assert_eq!((s.start(&[P[3], P[4]]), s.units()), (None, vec![1, 2]));
}

#[test]
fn three_of_a_model_are_remembered_and_can_be_asked_again() {
    let mut s = Starts::new("twins-three", Some("South"));
    assert_eq!(s.start(&[P[0], P[1], P[2]]).as_deref(), Some("Left stick"));
    assert_eq!(s.press(2).as_deref(), Some("Right stick"));
    assert_eq!(s.press(0), None);
    assert_eq!(s.units(), [2, 3, 1]);
    assert_eq!((s.start(&[P[1], P[2], P[0]]), s.units()), (None, vec![3, 1, 2]));
    let (model, _) = s.r.j.swappable(&s.r.b).unwrap();
    assert!(s.r.j.several(model));
    s.r.j.ask_again(model);
    assert_eq!(s.ask().as_deref(), Some("Left stick"));
    s.press(0);
    assert_eq!(s.press(1), None);
    assert_eq!((s.start(&[P[0], P[1], P[2]]), s.units()), (None, vec![3, 1, 2]));
}

/// A third that has a button of its own needs no question, and is kept with
/// the two that did.
#[test]
fn one_that_needs_no_question_is_kept_with_those_that_do() {
    let mut s = Starts::new("twins-board", Some("Start"));
    assert_eq!(s.start(&[P[0], P[1], P[2]]).as_deref(), Some("Left stick"));
    assert_eq!(s.press(1), None);
    let units = s.units();
    assert_eq!((s.start(&[P[2], P[1], P[0]]), s.units()), (None, units.into_iter().rev().collect()));
}

#[test]
fn what_is_kept_of_the_units_reads_back() {
    let f =
        DeviceFile::parse("os = linux\n[045e:028e]\nname = Pad\nunits = 2:000000000000000b 1:- 0:1 x 2:c\n", "linux");
    let units = &f.models.values().next().unwrap().units;
    assert_eq!(*units, [(2, Some(11)), (1, None)]);
    assert!(f.text("linux").contains("\nunits = 2:000000000000000b 1:-\n"));
    assert_eq!(DeviceFile::parse(&f.text("linux"), "linux"), f);
}
