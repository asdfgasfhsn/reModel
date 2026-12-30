//! Made-up devices through the steps, to what the game gets (T10, T12).

use super::super::tests::Rig;
use super::super::*;
use super::*;
use crate::joy::range::From;
use crate::joy::source::{Seen, SrcEvent};

const D: Id = 3;
const G29: (u16, u16) = (0x046d, 0xc24f);
const UNKNOWN: (u16, u16) = (0x1209, 0x0042);
const ALL: [CalPart; 3] = [CalPart::Wheel, CalPart::Pedal(RoleKind::Gas), CalPart::Pedal(RoleKind::Brake)];
const PEDALS: [CalPart; 2] = [CalPart::Pedal(RoleKind::Gas), CalPart::Pedal(RoleKind::Brake)];

fn a(n: u16) -> Element {
    Element::axis(n)
}
fn b(n: u16) -> Element {
    Element::button(0x120 + n)
}

/// A device under the steps. It sends what its axes are at once, when told.
struct Bench {
    r: Rig,
    key: DeviceKey,
    at: BTreeMap<u16, f32>,
    last: Option<CalStep>,
}

impl Bench {
    /// `values`: what the system says of it before it has sent anything.
    fn new(usb: (u16, u16), values: &[(u16, f32)]) -> Bench {
        let mut r = Rig::new();
        let v: Vec<_> = values.iter().map(|&(n, v)| (a(n), v)).collect();
        let key = r.plug_usb(D, usb, "Made up", &v);
        Bench { r, key, at: values.iter().copied().collect(), last: None }
    }
    /// Its first report: what the axes truly are.
    fn hears(mut self, values: &[(u16, f32)]) -> Bench {
        values.iter().for_each(|&(n, v)| self.set(n, v));
        self
    }
    fn start(&mut self, parts: &[CalPart], quick: bool) {
        self.r.j.steps_start(self.key, parts, quick, self.r.now).unwrap();
        self.run(20);
    }
    fn set(&mut self, n: u16, v: f32) {
        self.at.insert(n, v);
        self.r.set(D, a(n), v);
    }
    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 10 {
            self.r.wait(10);
            if let Some(s) = self.r.j.calibrate_poll(self.r.now) {
                if let Step::Done(found) = &s.step {
                    self.r.j.bind_found(self.key, found, &mut self.r.b).unwrap();
                }
                self.last = Some(s);
            }
        }
    }
    /// Move an axis there, a step every 10 ms.
    fn go(&mut self, n: u16, to: f32) {
        let from = self.at[&n];
        for i in 1..=20 {
            self.set(n, from + (to - from) * i as f32 / 20.0);
            self.run(10);
        }
    }
    fn next(&mut self) {
        self.r.j.steps_next(self.r.now);
        self.run(10);
    }
    fn step(&self) -> Step {
        self.last.as_ref().unwrap().step.clone()
    }
    fn say(&self) -> Option<&'static str> {
        self.last.as_ref().unwrap().say
    }
    /// Straight, left, right and back. `left`: the raw end that is left.
    fn ends(&mut self, n: u16, left: f32) {
        assert_eq!(self.step(), Step::Straight);
        self.next();
        assert_eq!(self.step(), Step::WheelLeft);
        self.go(n, left);
        self.run(800);
        assert_eq!(self.step(), Step::WheelRight);
        self.go(n, -left);
        self.run(800);
        assert_eq!(self.step(), Step::Middle);
        self.go(n, 0.0);
        self.next();
    }
    /// A quarter turn left of a wheel that turns `degrees`; then the middle
    /// 270 of one that turns further.
    fn quarter(&mut self, n: u16, left: f32, degrees: f32) {
        assert_eq!(self.step(), Step::Quarter);
        self.go(n, left.signum() * 180.0 / degrees);
        self.run(400);
        self.next();
        self.go(n, 0.0);
        if self.step() == Step::Range {
            self.next();
        }
    }
    /// One press of a pedal, and Next.
    fn press(&mut self, n: u16, full: f32, rest: f32) {
        self.go(n, full);
        self.go(n, rest);
        self.next();
    }
    /// What the game gets of the steering, gas and brake.
    fn gets(&self) -> [f32; 3] {
        let one = |name: &str, how: AxisUse| {
            let slot = self.r.b.slot_named(name).unwrap();
            let of = |t: &JoyToken| self.r.j.axis(t, how, WheelTuning::default(), Tuning::default());
            self.r.b.joy_for(slot).first().map_or(0.0, of)
        };
        [one("wheel.axis", AxisUse::Steering), one("gas.axis", AxisUse::OneWay), one("brake.axis", AxisUse::OneWay)]
    }
    /// Each pedal gives nothing at rest and all when pressed, on its own.
    fn check_pedals(&mut self, gas: (u16, f32, f32), brake: (u16, f32, f32)) {
        assert!(matches!(self.step(), Step::Done(_)), "{:?}", self.step());
        assert_eq!(self.gets()[1..], [0.0, 0.0], "at rest");
        self.set(gas.0, gas.1);
        assert_eq!(self.gets()[1..], [1.0, 0.0], "gas");
        self.set(gas.0, gas.2);
        self.set(brake.0, brake.1);
        assert_eq!(self.gets()[1..], [0.0, 1.0], "brake");
        self.set(brake.0, brake.2);
        assert_eq!(self.gets()[1..], [0.0, 0.0], "let go");
    }
}

#[test]
fn a_wheel_of_900_degrees_with_high_and_low_pedals() {
    let start = [(0, 0.0), (1, 1.0), (2, -1.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&ALL, false);
    t.ends(0, -1.0);
    t.quarter(0, -1.0, 900.0);
    assert_eq!(t.last.as_ref().unwrap().turn, Some(900));
    t.press(1, -1.0, 1.0);
    t.press(2, 1.0, -1.0);
    t.check_pedals((1, -1.0, 1.0), (2, 1.0, -1.0));
    assert_eq!(t.r.j.devices(None)[0].rotation, Some(900));
    // 270 of the 900 degrees are full lock: 135 each side.
    t.set(0, -135.0 / 450.0);
    assert!(t.gets()[0] < -0.999);
    t.set(0, 67.5 / 450.0);
    assert!((t.gets()[0] - 0.5).abs() < 0.01);
}

#[test]
fn a_reversed_wheel_and_other_ranges() {
    // (By eye: a few degrees out.)
    for (degrees, by_eye, want) in
        [(270.0, 262.0, 270), (900.0, 940.0, 900), (540.0, 540.0, 540), (240.0, 250.0, 270), (2700.0, 2700.0, 2520)]
    {
        let start = [(0, 0.0), (1, 1.0), (2, 1.0)];
        let usb = if degrees == 900.0 { G29 } else { UNKNOWN };
        let mut t = Bench::new(usb, &start).hears(&start);
        t.start(&[CalPart::Wheel], false);
        t.ends(0, 1.0);
        t.quarter(0, 1.0, by_eye);
        assert!(matches!(t.step(), Step::Done(_)), "{degrees}: {:?} {:?}", t.step(), t.say());
        assert_eq!(t.r.j.devices(None)[0].rotation, Some(want), "{degrees}");
        t.set(0, 1.0);
        assert_eq!(t.gets()[0], -1.0, "left is left");
    }
}

#[test]
fn a_quarter_turn_is_held_to_the_left_and_is_one() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&[CalPart::Wheel], false);
    t.ends(0, -1.0);
    t.next();
    assert_eq!((t.step(), t.say()), (Step::Quarter, Some(TOO_LITTLE)));
    t.go(0, 0.2);
    t.run(400);
    t.next();
    assert_eq!(t.say(), Some(WRONG_WAY));
    t.go(0, -0.2);
    t.next();
    assert_eq!(t.say(), Some(NOT_STILL));
    // An eighth: 1800 degrees, which a G29 does not have. Said once.
    t.go(0, -0.1);
    t.run(400);
    t.next();
    assert_eq!(t.say(), Some(TOO_LITTLE));
    // Live, before Next.
    t.go(0, -0.2);
    assert_eq!(t.last.as_ref().unwrap().turn, Some(900));
    t.run(400);
    t.next();
    assert_eq!((t.step(), t.last.as_ref().unwrap().turn), (Step::Range, Some(900)));
    t.next();
    assert!(matches!(t.step(), Step::Done(_)));
}

/// A wheel set to 270 on being asked, and measured once more.
#[test]
fn the_wheel_is_set_to_270_and_measured_again() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&[CalPart::Wheel], false);
    t.ends(0, -1.0);
    t.go(0, -0.2);
    t.run(400);
    t.next();
    assert_eq!(t.step(), Step::Range);
    t.r.j.range_again(t.r.now);
    t.run(10);
    assert_eq!(t.step(), Step::Quarter);
    t.go(0, 0.0);
    // Near 270 there is nothing to ask.
    t.quarter(0, -1.0, 280.0);
    assert!(matches!(t.step(), Step::Done(_)));
    assert_eq!(t.r.j.range_of(t.key), Some((270, From::Measured)));
    t.set(0, -1.0);
    assert_eq!(t.gets()[0], -1.0);
}

/// "Measure again" is the quarter turn alone: the steering, its ends and a
/// passed test stay.
#[test]
fn only_the_range_is_measured_again() {
    for left in [-1.0, 1.0] {
        let start = [(0, 0.0)];
        let mut t = Bench::new(G29, &start).hears(&start);
        let token = JoyToken { device: t.key, element: a(0), part: Part::Whole };
        assert!(t.r.j.range_start(&token, t.r.now).is_err(), "never set up");
        t.start(&[CalPart::Wheel], true);
        t.ends(0, left);
        assert_eq!(t.r.j.range_of(t.key), None);
        let saved = crate::wheel_force::Saved { on: true, tested: true, ..Default::default() };
        t.r.j.set_wheel(t.key, saved).unwrap();
        let before = t.r.j.file.models[&t.key.model].axes.clone();
        let slot = t.r.b.slot_named("wheel.axis").unwrap();
        let token = t.r.b.joy_for(slot)[0];
        t.r.j.range_start(&token, t.r.now).unwrap();
        t.run(10);
        assert!(t.step() == Step::Quarter && !t.last.as_ref().unwrap().back);
        t.quarter(0, left, 900.0);
        assert!(matches!(t.step(), Step::Done(_)), "{:?}", t.step());
        assert_eq!(t.r.j.range_of(t.key), Some((900, From::Measured)));
        assert_eq!((t.r.j.wheel_saved(t.key), &t.r.j.file.models[&t.key.model].axes), (saved, &before));
        t.set(0, left);
        assert_eq!(t.gets()[0], -1.0, "left is left");
        // Off to set it to 270, and left there: 900 is no longer sure.
        t.set(0, 0.0);
        t.r.j.range_start(&token, t.r.now).unwrap();
        t.go(0, left * 0.2);
        t.run(400);
        t.next();
        t.r.j.range_again(t.r.now);
        assert!(t.r.j.calibrate_leave().is_none());
        assert_eq!(t.r.j.range_of(t.key), Some((900, From::Typed)));
    }
}

/// Where the driver says the range, no quarter turn is asked for.
#[test]
fn a_range_the_driver_says_is_not_measured() {
    let root = std::env::temp_dir().join(format!("remodel-steps-range-{}", std::process::id()));
    let dir = root.join("sys/class/input/event2/device");
    let put = |f: &str, t: &str| {
        std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
        std::fs::write(dir.join(f), t).unwrap();
    };
    put("id/vendor", "046d\n");
    put("id/product", "c24f\n");
    put("device/range", "900\n");
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.r.j.ranges.root = Some(root.clone());
    t.start(&[CalPart::Wheel], false);
    t.ends(0, -1.0);
    assert_eq!((t.step(), t.last.as_ref().unwrap().turn), (Step::Range, Some(900)));
    // Set to 270 in its software, but not yet.
    t.r.j.range_again(t.r.now);
    t.next();
    assert_eq!((t.step(), t.say()), (Step::Quarter, Some(NOT_270)));
    put("device/range", "270\n");
    t.next();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(matches!(t.step(), Step::Done(_)));
    assert_eq!(t.r.j.range_of(t.key), Some((270, From::Driver)));
    // Not kept as measured: once the driver says nothing, nothing is known.
    t.r.j.read_ranges();
    assert_eq!(t.r.j.range_of(t.key), None);
}

/// The system says 0 for all until the first report, which comes with the
/// first turn: the pedals jump to their rest and are no movement.
#[test]
fn a_first_report_is_no_movement() {
    let mut t = Bench::new(UNKNOWN, &[(0, 0.0), (1, 0.0), (2, 0.0)]);
    t.start(&ALL, true);
    t.next();
    t.set(1, -1.0);
    t.set(2, 1.0);
    t.run(1_000);
    assert_eq!(t.step(), Step::WheelLeft, "nothing was turned");
    t.go(0, -1.0);
    t.run(800);
    t.go(0, 1.0);
    t.run(800);
    t.go(0, 0.0);
    t.next();
    t.press(1, 1.0, -1.0);
    t.press(2, -1.0, 1.0);
    t.check_pedals((1, 1.0, -1.0), (2, -1.0, 1.0));
}

#[test]
fn pedals_that_say_half_way_until_pressed() {
    let mut t = Bench::new(UNKNOWN, &[]).hears(&[(1, 0.0), (2, 0.0)]);
    t.start(&PEDALS, false);
    t.press(1, 1.0, -1.0);
    assert_eq!((t.step(), t.say()), (Step::Pedal(RoleKind::Gas), Some(AGAIN)), "one more press to be sure");
    t.press(1, 1.0, -1.0);
    assert_eq!(t.step(), Step::Pedal(RoleKind::Brake));
    // Next without a second press: the first will do.
    t.press(2, 1.0, -1.0);
    t.next();
    t.check_pedals((1, 1.0, -1.0), (2, 1.0, -1.0));
}

#[test]
fn a_pedal_held_down_as_it_starts() {
    let start = [(1, 1.0), (2, -1.0)];
    let mut t = Bench::new(UNKNOWN, &start).hears(&start);
    t.start(&PEDALS, false);
    t.go(1, -1.0);
    t.press(1, 1.0, -1.0);
    // It lies at the other end from where it began: asked once.
    assert_eq!((t.step(), t.say()), (Step::Pedal(RoleKind::Gas), Some(HELD)));
    t.next();
    t.press(2, 1.0, -1.0);
    t.check_pedals((1, 1.0, -1.0), (2, 1.0, -1.0));
}

/// Next with the foot still on it would take rest for full.
#[test]
fn a_pedal_still_held_at_next_is_not_taken_the_wrong_way_round() {
    for (rest, full) in [(1.0, -1.0), (-1.0, 1.0)] {
        let start = [(1, rest), (2, rest)];
        let mut t = Bench::new(UNKNOWN, &start).hears(&start);
        t.start(&PEDALS, false);
        t.go(1, full);
        t.next();
        assert_eq!((t.step(), t.say()), (Step::Pedal(RoleKind::Gas), Some(HELD)));
        t.go(1, rest);
        t.next();
        t.press(2, full, rest);
        t.check_pedals((1, full, rest), (2, full, rest));
    }
}

/// Back with the wheel at its left end, and the steps done once more.
#[test]
fn back_from_an_end_does_not_turn_the_steering_round() {
    let start = [(0, 0.0)];
    for skip in [false, true] {
        let mut t = Bench::new(G29, &start).hears(&start);
        t.start(&[CalPart::Wheel, CalPart::Pedal(RoleKind::Gas)], true);
        t.next();
        t.go(0, -1.0);
        t.run(800);
        assert_eq!(t.step(), Step::WheelRight);
        if skip {
            t.r.j.calibrate_skip(t.r.now);
            t.run(10);
        }
        assert!(t.r.j.steps_back(t.r.now));
        t.run(10);
        if skip {
            assert_eq!(t.step(), Step::WheelRight);
            assert!(t.r.j.steps_back(t.r.now));
            t.run(10);
        }
        // Straight again, from which all is found anew.
        t.go(0, 0.0);
        t.ends(0, -1.0);
        t.r.j.calibrate_skip(t.r.now);
        t.run(10);
        assert!(matches!(t.step(), Step::Done(_)));
        t.set(0, -1.0);
        assert_eq!(t.gets()[0], -1.0);
    }
    // Skipped at the left end before it was taken, then Back.
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&[CalPart::Wheel, CalPart::Pedal(RoleKind::Gas)], true);
    t.next();
    t.go(0, -1.0);
    t.r.j.calibrate_skip(t.r.now);
    t.r.j.steps_back(t.r.now);
    t.run(800);
    assert_eq!(t.step(), Step::WheelRight, "it is left already");
}

#[test]
fn a_trembling_axis_and_a_clutch_in_front_are_not_chosen() {
    let start = [(0, -1.0), (1, 1.0), (2, 1.0), (7, 0.3)];
    let mut t = Bench::new(UNKNOWN, &start).hears(&start);
    t.start(&PEDALS, false);
    for i in 0..40 {
        t.set(7, 0.3 + if i % 2 == 0 { 0.08 } else { -0.08 });
        t.run(10);
    }
    t.next();
    assert_eq!(t.say(), Some(NOTHING));
    t.press(1, -1.0, 1.0);
    t.press(2, -1.0, 1.0);
    t.check_pedals((1, -1.0, 1.0), (2, -1.0, 1.0));
    // The axis taken for the gas can't be the brake too.
    let mut t = Bench::new(UNKNOWN, &start).hears(&start);
    t.start(&PEDALS, false);
    t.press(1, -1.0, 1.0);
    t.press(1, -1.0, 1.0);
    assert_eq!((t.step(), t.say()), (Step::Pedal(RoleKind::Brake), Some(NOTHING)));
}

#[test]
fn two_pedals_on_one_axis() {
    let mut t = Bench::new(UNKNOWN, &[]).hears(&[(1, 0.0)]);
    t.start(&PEDALS, false);
    for full in [1.0, -1.0] {
        t.press(1, full, 0.0);
        assert_eq!(t.say(), Some(AGAIN));
        t.press(1, full, 0.0);
    }
    let Step::Done(found) = t.step() else { panic!("{:?}", t.step()) };
    assert!(found.shared_pedals);
    t.check_pedals((1, 1.0, 0.0), (1, -1.0, 0.0));
}

#[test]
fn a_pedal_that_is_a_button_is_said_to_be_one() {
    let mut t = Bench::new(UNKNOWN, &[]).hears(&[(2, 1.0)]);
    t.start(&PEDALS, false);
    t.r.set(D, b(4), 1.0);
    t.run(50);
    t.r.set(D, b(4), 0.0);
    t.next();
    assert_eq!((t.step(), t.say()), (Step::Pedal(RoleKind::Gas), Some(ON_OFF)));
    t.next();
    t.press(2, -1.0, 1.0);
    assert!(matches!(t.step(), Step::Done(_)));
    t.r.set(D, b(4), 1.0);
    assert_eq!(t.gets()[1..], [1.0, 0.0]);
}

#[test]
fn one_axis_and_no_button() {
    let mut t = Bench::new(UNKNOWN, &[]).hears(&[(0, -1.0)]);
    t.start(&PEDALS, false);
    t.press(0, 1.0, -1.0);
    t.r.j.calibrate_skip(t.r.now);
    t.run(10);
    let Step::Done(found) = t.step() else { panic!("{:?}", t.step()) };
    assert_eq!(found.skipped, [CalPart::Pedal(RoleKind::Brake)]);
    t.set(0, 1.0);
    assert_eq!(t.gets()[1..], [1.0, 0.0], "what was skipped is not set");
}

/// A wheel, its pedals and a handbrake on three plugs; each remembers its own.
#[test]
fn three_devices() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    let v = |id: Id, usb, n: u16| {
        let values = vec![(a(n), -1.0)];
        SrcEvent::Connected(Seen {
            id,
            name: "P".into(),
            usb: Some(usb),
            place: None,
            auto: Class::Named,
            values,
            has: Vec::new(),
        })
    };
    t.r.j.event(v(8, (0x0eb7, 0x6204), 0), t.r.now);
    t.r.j.event(v(9, (0x0eb7, 0x1a93), 0), t.r.now);
    t.start(&[CalPart::Wheel], true);
    t.ends(0, -1.0);
    assert!(matches!(t.step(), Step::Done(_)));
    let pedals = t.r.j.devices(None)[1].key;
    t.r.set(8, a(0), -1.0);
    t.r.j.steps_start(pedals, &PEDALS[..1], false, t.r.now).unwrap();
    // The handbrake moves too: not the device asked.
    t.r.set(9, a(0), 1.0);
    t.r.set(8, a(0), 1.0);
    t.r.set(8, a(0), -1.0);
    t.r.j.steps_next(t.r.now);
    let Some(CalStep { step: Step::Done(found), .. }) = t.r.j.calibrate_poll(t.r.now) else { panic!() };
    t.r.j.bind_found(pedals, &found, &mut t.r.b).unwrap();
    t.r.set(8, a(0), 1.0);
    t.set(0, 1.0);
    assert_eq!(t.gets(), [1.0, 1.0, 0.0]);
}

/// The first axis as Windows numbers it, set up: force takes it there. By
/// any other it does not.
#[test]
fn a_wheel_set_up_on_windows_first_axis_may_have_force() {
    for (code, refused) in [(0x10000, false), (0x10001, true)] {
        let e = source::element(code, "windows").unwrap();
        let start = [(e.n, 0.0)];
        let mut t = Bench::new(G29, &start).hears(&start);
        t.start(&[CalPart::Wheel], true);
        t.ends(e.n, -1.0);
        let token = JoyToken { device: t.key, element: e, part: Part::Whole };
        let (_, wheel) = t.r.j.wheel_of(&token).unwrap();
        assert!(wheel.calibrated);
        assert_eq!(wheel.not_x(true), refused, "{code:#x}");
    }
}

/// Two wheels alike: the one asked is measured, and neither gets force.
#[test]
fn identical_twins() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    let first = t.key;
    t.r.plug_usb(D + 1, G29, "Made up", &[(a(0), 0.0)]);
    t.start(&[CalPart::Wheel], true);
    t.r.set(D + 1, a(0), 1.0);
    t.ends(0, -1.0);
    let token = JoyToken { device: first, element: a(0), part: Part::Whole };
    let (_, wheel) = t.r.j.wheel_of(&token).unwrap();
    assert!(wheel.calibrated && wheel.twins, "wheel force refuses twins");
}

/// A base that is two devices, the motor on the other: the one that turned
/// is the steering, and the other is not mixed up with it.
#[test]
fn a_base_that_is_two_devices() {
    let start = [(0, 0.0)];
    let mut t = Bench::new((0x3670, 0x0500), &start).hears(&start);
    t.r.plug_usb(D + 1, (0x3670, 0x0501), "Motor", &[]);
    t.start(&[CalPart::Wheel], true);
    t.ends(0, -1.0);
    t.set(0, 1.0);
    assert_eq!(t.gets()[0], 1.0);
    assert_eq!(t.r.j.devices(Some(&t.r.b))[1].setup, Setup::NotSetUp);
}

#[test]
fn back_goes_a_step_back_and_skip_leaves_not_set() {
    let start = [(0, 0.0), (1, 1.0), (2, 1.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&ALL, false);
    assert!(!t.r.j.steps_back(t.r.now), "the first");
    t.ends(0, -1.0);
    // The range alone is passed over: the ends stay.
    t.r.j.calibrate_skip(t.r.now);
    t.run(10);
    t.press(1, -1.0, 1.0);
    assert_eq!(t.step(), Step::Pedal(RoleKind::Brake));
    // The wrong pedal: back, and once more.
    assert!(t.r.j.steps_back(t.r.now));
    t.run(10);
    assert_eq!((t.step(), t.last.as_ref().unwrap().found.clone()), (Step::Pedal(RoleKind::Gas), vec![CalPart::Wheel]));
    t.press(2, -1.0, 1.0);
    t.press(1, -1.0, 1.0);
    t.check_pedals((2, -1.0, 1.0), (1, -1.0, 1.0));
    assert_eq!(t.r.j.devices(None)[0].rotation, None);
    // All skipped: nothing is changed, and nothing presses itself.
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&ALL, true);
    t.next();
    for _ in 0..3 {
        t.r.j.calibrate_skip(t.r.now);
        t.run(10);
    }
    assert!(matches!(t.step(), Step::Failed(_)));
    t.set(1, -1.0);
    assert_eq!(t.gets(), [0.0; 3]);
}

#[test]
fn buttons_after_the_pedals_and_no_lever() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    let parts = [
        CalPart::Button(RoleKind::Start),
        CalPart::Button(RoleKind::Coin),
        CalPart::Gear(1),
        CalPart::Gear(2),
        CalPart::Button(RoleKind::ShiftUp),
    ];
    t.start(&[&[CalPart::Wheel][..], &parts].concat(), true);
    t.ends(0, -1.0);
    assert_eq!(t.step(), Step::Press(RoleKind::Start));
    let tap = |t: &mut Bench, n| {
        t.r.set(D, b(n), 1.0);
        t.run(20);
        t.r.set(D, b(n), 0.0);
        t.run(20);
    };
    tap(&mut t, 9);
    // A button does one thing.
    tap(&mut t, 9);
    assert_eq!(t.step(), Step::Press(RoleKind::Coin));
    tap(&mut t, 8);
    // No gear stick: no gear at all is asked for.
    t.r.j.calibrate_skip(t.r.now);
    t.run(10);
    assert_eq!(t.step(), Step::Press(RoleKind::ShiftUp));
    tap(&mut t, 5);
    let Step::Done(found) = t.step() else { panic!("{:?}", t.step()) };
    assert_eq!(found.skipped, [CalPart::Gear(1), CalPart::Gear(2)]);
    let start = t.r.b.slot_named("start").unwrap();
    assert_eq!(t.r.b.joy_for(start)[0].element, b(9));
}

#[test]
fn unplugged_it_keeps_what_it_has_and_a_waking_wheel_nothing() {
    for (usb, kept) in [(G29, true), ((0x046d, 0xc294), false)] {
        let start = [(0, 0.0), (1, 1.0)];
        let mut t = Bench::new(usb, &start).hears(&start);
        t.start(&ALL, true);
        t.ends(0, -1.0);
        t.r.unplug(D);
        match t.r.j.calibrate_poll(t.r.now).unwrap().step {
            Step::Done(s) => assert!(kept && s.unplugged && s.found.len() == 1),
            Step::Failed(why) => assert!(!kept && !why.contains("unplugged"), "{why}"),
            s => panic!("{s:?}"),
        }
    }
}

/// T12: the smallest change of a 16-bit axis reaches the game's input,
/// wherever the wheel is.
#[test]
fn one_count_of_16_bits_reaches_the_game() {
    let start = [(0, 0.0)];
    let mut t = Bench::new(G29, &start).hears(&start);
    t.start(&[CalPart::Wheel], false);
    t.ends(0, -1.0);
    t.quarter(0, -1.0, 900.0);
    let count = |n: i32| n as f32 / 32767.0;
    for n in [-6000, -1, 0, 1, 700, 6000] {
        t.set(0, count(n));
        let was = t.gets()[0];
        t.set(0, count(n + 1));
        assert!(t.gets()[0] > was, "{n}: {was}");
    }
}
