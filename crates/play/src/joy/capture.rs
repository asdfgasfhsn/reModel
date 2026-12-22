//! Which element of which named device the player moved, to bind it.
//!
//! An axis is judged by how far it moved from where it was when the capture
//! began, not by where it is: a pedal that rests at an end is not a press.
//! The one that moved furthest wins, a moment after the first has moved
//! enough. A pedal is done only when it has been pressed, let go and left
//! alone: where it then lies is its rest. One that was held down when the
//! capture began looks reversed until then, and a pedal bound the wrong way
//! round would drive the car by itself. Nothing is stored here: a capture that is dropped leaves no trace,
//! and the calibration it guesses ([`Got::cal`]) is its owner's to keep.

use super::cal::{doubtful, AxisCal, Range};
use romset::bindings::joy::{DeviceKey, Element, ElementKind, JoyToken, Part};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// What the binding is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// A steering input: the player turns right.
    Steer,
    /// A pedal: the player presses it.
    Pedal,
    /// A button; a lever or pedal will do, pressed past half way.
    Button,
}

/// A capture's result.
#[derive(Clone, Debug, PartialEq)]
pub struct Got {
    pub token: JoyToken,
    /// For an axis: what its values are taken to mean until it is calibrated.
    pub cal: Option<AxisCal>,
    /// Other axes that moved with it (some devices repeat a pedal on a
    /// second axis).
    pub moves_with: Vec<(DeviceKey, Element)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting {
        /// The axis that has moved furthest, and how far of its whole range.
        moving: Option<(DeviceKey, Element, f32)>,
        /// It has moved enough: the player should let go of it now.
        let_go: bool,
        /// It may have been held at the start: press it and let go once more.
        again: bool,
    },
    Got(Got),
    /// The device being used went away: its name.
    Lost(String),
    TimedOut,
}

/// How long a capture waits with nothing new moving, and at the most.
pub const TIMEOUT: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_secs(60);
/// The movement that counts: a quarter of an axis' whole range (-1 to 1).
const ENOUGH: f32 = 0.5;
/// How long the others have to overtake the first that moved enough.
const DECIDE: Duration = Duration::from_millis(300);
/// An axis that rests within this of the middle has two pedals on it.
const MIDDLE: f32 = 0.5;
/// How long a pedal that was let go lies still, and what still is.
const SETTLE: Duration = Duration::from_millis(700);
const STILL: f32 = 0.05;
/// Shorter than this it was on its way, not held.
const HOLD: Duration = Duration::from_millis(200);

#[derive(Clone, Debug)]
struct Track {
    /// Where it was at the start; `known` if it had a value then, else it is
    /// the first one that came.
    start: f32,
    known: bool,
    /// The furthest value from the start.
    far: f32,
    lo: f32,
    hi: f32,
    /// Where it lies (within [`STILL`]) and since when.
    place: f32,
    since: Instant,
    /// Going up or down, and the furthest it got that way.
    up: Option<bool>,
    ext: f32,
    /// Where it last turned back from.
    peak: Option<f32>,
    /// How long it lay where, once it had left the start.
    lay: Vec<(f32, Duration)>,
}

impl Track {
    fn new(v: f32, known: bool, now: Instant) -> Track {
        let (far, lo, hi, place, ext) = (v, v, v, v, v);
        Track { start: v, known, far, lo, hi, place, since: now, up: None, ext, peak: None, lay: Vec::new() }
    }

    fn moved(&self) -> f32 {
        (self.far - self.start).abs()
    }

    /// Take a value; whether it is somewhere new.
    fn go(&mut self, v: f32, now: Instant) -> bool {
        if (v - self.start).abs() > self.moved() {
            self.far = v;
        }
        (self.lo, self.hi) = (self.lo.min(v), self.hi.max(v));
        match self.up {
            None if (v - self.start).abs() >= ENOUGH / 2.0 => (self.up, self.ext) = (Some(v > self.start), v),
            None => {}
            Some(up) => {
                let on = if up { v - self.ext } else { self.ext - v };
                if on > 0.0 {
                    self.ext = v;
                } else if on <= -ENOUGH {
                    (self.peak, self.up, self.ext) = (Some(self.ext), Some(!up), v);
                }
            }
        }
        let new = (v - self.place).abs() > STILL;
        if new {
            let lay = now.saturating_duration_since(self.since);
            if self.up.is_some() && lay >= HOLD {
                self.lay.push((self.place, lay));
            }
            (self.place, self.since) = (v, now);
        }
        new
    }

    /// Where it rests, once that is known: it was pressed, came back, and has
    /// lain still, for longer than it was held anywhere else. (Held down at
    /// the start and pressed once more, it came back to being held.)
    fn rest(&self, now: Instant) -> Option<f32> {
        let here = now.saturating_duration_since(self.since);
        let p = self.place;
        let away = |x: f32| (x - p).abs() >= ENOUGH;
        if here < SETTLE || !self.peak.is_some_and(away) {
            return None;
        }
        let total = |far: bool| -> Duration { self.lay.iter().filter(|l| away(l.0) == far).map(|l| l.1).sum() };
        if here + total(false) < total(true) {
            return None;
        }
        // Eased off half way is not let go: it is at an end, or where it began.
        let end = |x: f32| (x - p).abs() <= ENOUGH / 2.0;
        (!self.known || end(self.start) || end(self.lo) || end(self.hi)).then_some(p)
    }
}

pub struct Capture {
    want: Want,
    start: Instant,
    /// When something last went somewhere new.
    active: Instant,
    axes: BTreeMap<(DeviceKey, Element), Track>,
    /// Buttons held since before the capture: not presses until let go.
    held: Vec<(DeviceKey, Element)>,
    /// When an axis first moved enough.
    enough: Option<Instant>,
    /// What each axis sent first since it was plugged in, and whether the
    /// player was asked to press once more because of it.
    firsts: BTreeMap<(DeviceKey, Element), f32>,
    again: bool,
    /// Axes not looked at.
    leave: Vec<(DeviceKey, Element)>,
    state: State,
}

impl Capture {
    /// Start, with every named device's values as they are now.
    pub fn new(want: Want, now: Instant, values: impl IntoIterator<Item = (DeviceKey, Element, f32)>) -> Capture {
        let (mut axes, mut held, mut firsts) = (BTreeMap::new(), Vec::new(), BTreeMap::new());
        for (d, e, v) in values {
            if e.kind == ElementKind::Axis {
                firsts.insert((d, e), v);
                axes.insert((d, e), Track::new(v, true, now));
            } else if v.abs() > 0.5 {
                held.push((d, e));
            }
        }
        Capture {
            want,
            start: now,
            active: now,
            axes,
            held,
            enough: None,
            firsts,
            again: false,
            leave: Vec::new(),
            state: State::Waiting { moving: None, let_go: false, again: false },
        }
    }

    /// With what the axes sent first ([`doubtful`]), and without the axes in `leave`.
    pub fn knowing(mut self, firsts: BTreeMap<(DeviceKey, Element), f32>, leave: Vec<(DeviceKey, Element)>) -> Capture {
        self.axes.retain(|k, _| !leave.contains(k));
        self.firsts.extend(firsts);
        self.leave = leave;
        self
    }

    fn waiting(&self) -> bool {
        matches!(self.state, State::Waiting { .. })
    }

    pub fn event(&mut self, d: DeviceKey, e: Element, v: f32, now: Instant) {
        if !self.waiting() || self.leave.contains(&(d, e)) {
            return;
        }
        if e.kind == ElementKind::Axis {
            self.firsts.entry((d, e)).or_insert(v);
            let t = self.axes.entry((d, e)).or_insert_with(|| Track::new(v, false, now));
            if t.go(v, now) && t.moved() >= ENOUGH / 2.0 {
                self.active = now;
            }
            if t.moved() >= ENOUGH {
                self.enough.get_or_insert(now);
            }
            return;
        }
        if v.abs() <= 0.5 {
            self.held.retain(|h| *h != (d, e));
        } else if self.want == Want::Button && !self.held.contains(&(d, e)) {
            let part = match e.kind {
                ElementKind::Button => Part::Whole,
                _ if v > 0.0 => Part::Upper,
                _ => Part::Lower,
            };
            let token = JoyToken { device: d, element: e, part };
            self.state = State::Got(Got { token, cal: None, moves_with: Vec::new() });
        }
    }

    /// Device `d`, called `name`, went away; `others`: some named device is
    /// still there.
    pub fn unplugged(&mut self, d: DeviceKey, name: &str, others: bool) {
        if !self.waiting() {
            return;
        }
        let used = self.axes.iter().any(|(k, t)| k.0 == d && t.moved() >= ENOUGH / 2.0);
        self.axes.retain(|k, _| k.0 != d);
        self.held.retain(|k| k.0 != d);
        if !self.axes.values().any(|t| t.moved() >= ENOUGH) {
            self.enough = None;
        }
        if used || !others {
            self.state = State::Lost(name.to_string());
        }
    }

    /// The axis that moved furthest, of those `of` takes.
    fn furthest(&self, of: impl Fn(&Track) -> bool) -> Option<(DeviceKey, Element, &Track)> {
        let axes = self.axes.iter().filter(|a| of(a.1));
        axes.max_by(|a, b| a.1.moved().total_cmp(&b.1.moved())).map(|(k, t)| (k.0, k.1, t))
    }

    /// The pedal pressed furthest that is at rest, and where that is.
    fn rested(&self, now: Instant) -> Option<(DeviceKey, Element, &Track, f32)> {
        self.furthest(|t| t.peak.is_some()).and_then(|(d, e, t)| Some((d, e, t, t.rest(now)?)))
    }

    /// Start over, once, if the pedal that would be taken may have been held.
    fn doubt(&mut self, now: Instant) {
        if self.want == Want::Steer || self.again {
            return;
        }
        let Some((d, e, _, rest)) = self.rested(now) else { return };
        if self.firsts.get(&(d, e)).is_some_and(|f| doubtful(*f, rest)) {
            self.axes.values_mut().for_each(|t| *t = Track::new(t.place, true, now));
            (self.again, self.enough, self.active) = (true, None, now);
        }
    }

    /// The time passing; the state now.
    pub fn poll(&mut self, now: Instant) -> State {
        if self.waiting() {
            self.doubt(now);
            let since = |t: Instant| now.saturating_duration_since(t);
            let decided = self.enough.is_some_and(|at| since(at) >= DECIDE);
            // A wheel is taken where it is; a pedal once it is back at rest.
            let first = self.furthest(|_| true);
            let done = match self.want {
                Want::Steer => first.map(|(d, e, t)| (d, e, t, t.start)),
                _ => self.rested(now),
            };
            self.state = match done.filter(|_| decided) {
                Some((d, e, t, rest)) => {
                    let (part, range) = self.shape(t, rest);
                    let others = self.axes.iter().filter(|(k, o)| **k != (d, e) && o.moved() >= ENOUGH);
                    let moves_with = others.map(|(k, _)| *k).collect();
                    let token = JoyToken { device: d, element: e, part };
                    State::Got(Got { token, cal: Some(AxisCal { range, noise: 0.01, provisional: true }), moves_with })
                }
                None if since(self.active) >= TIMEOUT || since(self.start) >= LONGEST => State::TimedOut,
                None => State::Waiting {
                    moving: first.filter(|f| f.2.moved() > 0.05).map(|(d, e, t)| (d, e, t.moved() / 2.0)),
                    let_go: self.want != Want::Steer && self.enough.is_some(),
                    again: self.again,
                },
            };
        }
        self.state.clone()
    }

    /// Which part of the axis was used, and what its values are taken to mean.
    fn shape(&self, t: &Track, rest: f32) -> (Part, Range) {
        if self.want == Want::Steer {
            let centre = if t.known && t.start.abs() < 0.1 { t.start } else { 0.0 };
            let part = if t.far > t.start { Part::Whole } else { Part::Inverted };
            return (part, Range::Steer { min: -1.0, max: 1.0, centre });
        }
        let up = t.peak.is_some_and(|p| p > rest);
        if rest.abs() < MIDDLE {
            return (if up { Part::Upper } else { Part::Lower }, Range::Shared { low: -1.0, high: 1.0, rest });
        }
        (Part::Whole, Range::Pedal { rest, full: if up { 1.0 } else { -1.0 } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use romset::bindings::joy::Model;

    const WHEEL: DeviceKey = DeviceKey { model: Model::Usb(0x346e, 4), unit: 1 };
    const PEDALS: DeviceKey = DeviceKey { model: Model::Usb(0x0eb7, 0x6204), unit: 1 };

    struct Rig {
        c: Capture,
        now: Instant,
    }

    impl Rig {
        fn new(want: Want, values: &[(DeviceKey, Element, f32)]) -> Rig {
            let now = Instant::now();
            Rig { c: Capture::new(want, now, values.iter().copied()), now }
        }
        fn at(&mut self, ms: u64, d: DeviceKey, e: Element, v: f32) -> State {
            self.now += Duration::from_millis(ms);
            self.c.event(d, e, v, self.now);
            self.c.poll(self.now)
        }
        fn wait(&mut self, ms: u64) -> State {
            self.now += Duration::from_millis(ms);
            self.c.poll(self.now)
        }
        /// Move an axis in steps, as a foot does.
        fn go(&mut self, d: DeviceKey, n: u16, from: f32, to: f32) {
            for i in 1..=10 {
                self.at(10, d, A(n), from + (to - from) * i as f32 / 10.0);
            }
        }
        fn waits(&mut self, ms: u64) {
            let s = self.wait(ms);
            assert!(matches!(s, State::Waiting { .. }), "{s:?}");
        }
        fn let_go(&mut self) -> Got {
            self.waits(600);
            self.got()
        }
        fn got(&mut self) -> Got {
            match self.wait(300) {
                State::Got(g) => g,
                s => panic!("{s:?}"),
            }
        }
    }

    const A: fn(u16) -> Element = Element::axis;

    /// The arrangement of #55: a pedal resting at an end jitters while the
    /// wheel is turned, and is not what gets bound.
    #[test]
    fn a_resting_pedal_is_not_a_movement() {
        for rest in [-1.0, 1.0] {
            let mut r = Rig::new(Want::Steer, &[(WHEEL, A(0), 0.0), (PEDALS, A(0), rest)]);
            for i in 0..50 {
                let s = r.at(10, PEDALS, A(0), rest * (1.0 - 0.02 * (i % 2) as f32));
                assert!(matches!(s, State::Waiting { moving: None, .. }), "{s:?}");
            }
            r.at(10, WHEEL, A(0), 0.7);
            let g = r.got();
            assert_eq!(g.token.to_string(), "joy:346e:0004/a0");
            assert!(g.moves_with.is_empty());
        }
    }

    #[test]
    fn the_furthest_mover_wins_and_the_rest_are_named() {
        let mut r = Rig::new(Want::Pedal, &[(PEDALS, A(1), -1.0), (PEDALS, A(4), 0.0), (WHEEL, A(0), 0.0)]);
        // A second axis repeats the pedal at half its travel and gets there first.
        r.at(10, PEDALS, A(4), 0.55);
        r.at(10, WHEEL, A(0), 0.2);
        r.at(50, PEDALS, A(1), 0.6);
        assert!(matches!(r.wait(10), State::Waiting { let_go: true, .. }));
        r.at(50, PEDALS, A(4), 0.0);
        r.at(10, PEDALS, A(1), -1.0);
        let g = r.let_go();
        assert_eq!((g.token.element, g.token.part), (A(1), Part::Whole));
        assert_eq!(g.moves_with, [(PEDALS, A(4))]);
        let c = g.cal.unwrap();
        assert!(c.provisional);
        assert_eq!((c.read(Part::Whole, -1.0), c.read(Part::Whole, 1.0)), (0.0, 1.0), "it works at once");
    }

    #[test]
    fn a_pedal_that_rests_high_works_once_bound() {
        let mut r = Rig::new(Want::Pedal, &[(WHEEL, A(5), 0.999)]);
        r.at(10, WHEEL, A(5), -0.4);
        r.at(10, WHEEL, A(5), 0.999);
        let g = r.let_go();
        assert_eq!(g.token.part, Part::Whole);
        let c = g.cal.unwrap();
        assert_eq!((c.read(Part::Whole, 0.999), c.read(Part::Whole, -1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_pedal_sharing_an_axis_binds_its_half() {
        for (to, part) in [(0.9, Part::Upper), (-0.9, Part::Lower)] {
            let mut r = Rig::new(Want::Pedal, &[(WHEEL, A(1), 0.02)]);
            r.at(10, WHEEL, A(1), to);
            r.at(10, WHEEL, A(1), 0.02);
            let g = r.let_go();
            assert_eq!(g.token.part, part);
            assert_eq!(g.cal.unwrap().read(part, 0.02), 0.0);
        }
    }

    /// An axis the system had no value for: where it comes to lie is its
    /// rest, an end or the middle.
    #[test]
    fn an_axis_with_no_value_yet_is_known_once_it_is_let_go() {
        for (rest, part) in [(-1.0, Part::Whole), (0.0, Part::Upper), (0.04, Part::Upper)] {
            let mut r = Rig::new(Want::Pedal, &[]);
            r.go(PEDALS, 1, rest + 0.3, 0.9);
            r.waits(500);
            r.go(PEDALS, 1, 0.9, rest);
            let g = r.let_go();
            assert_eq!(g.token.part, part, "resting at {rest}");
            assert_eq!(g.cal.unwrap().read(part, rest), 0.0);
            assert!(g.cal.unwrap().read(part, 0.9) > 0.8);
        }
    }

    /// Held down when the capture began, a pedal reads as pressed when it is
    /// let go. It is not bound until it has been pressed and let go.
    #[test]
    fn a_pedal_held_at_the_start_is_not_bound_the_wrong_way_round() {
        for (values, first) in [(vec![(PEDALS, A(1), 1.0)], 1.0), (vec![], 0.95)] {
            let mut r = Rig::new(Want::Pedal, &values);
            r.go(PEDALS, 1, first, -1.0);
            r.waits(2000);
            r.go(PEDALS, 1, -1.0, 1.0);
            // Held a while: longer than it takes to settle, not longer than it lay let go.
            r.waits(1500);
            r.go(PEDALS, 1, 1.0, -1.0);
            // At first it was at the other end: once more, to be sure.
            assert!(matches!(r.wait(900), State::Waiting { let_go: false, again: true, .. }));
            r.go(PEDALS, 1, -1.0, 1.0);
            r.go(PEDALS, 1, 1.0, -1.0);
            let g = r.let_go();
            let c = g.cal.unwrap();
            assert_eq!((c.read(Part::Whole, -1.0), c.read(Part::Whole, 1.0)), (0.0, 1.0));
        }
        // Only let go, and nothing after: nothing is bound.
        let mut r = Rig::new(Want::Pedal, &[(PEDALS, A(1), 1.0)]);
        r.go(PEDALS, 1, 1.0, -1.0);
        r.waits(9_000);
        assert_eq!(r.wait(1_100), State::TimedOut);
    }

    /// Held at the start, let go for a moment, held again for longer: it looks
    /// just like a pedal that rests where it was held, but it was elsewhere
    /// when it was plugged in.
    #[test]
    fn a_pedal_held_twice_is_asked_for_once_more() {
        let mut r = Rig::new(Want::Pedal, &[(PEDALS, A(1), 1.0)]);
        r.c = r.c.knowing([((PEDALS, A(1)), -1.0)].into(), Vec::new());
        r.go(PEDALS, 1, 1.0, -1.0);
        r.go(PEDALS, 1, -1.0, 1.0);
        assert!(matches!(r.wait(1_500), State::Waiting { again: true, .. }));
        r.go(PEDALS, 1, 1.0, -1.0);
        r.waits(500);
        r.go(PEDALS, 1, -1.0, 1.0);
        r.go(PEDALS, 1, 1.0, -1.0);
        let c = r.let_go().cal.unwrap();
        assert_eq!((c.read(Part::Whole, -1.0), c.read(Part::Whole, 1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_pedal_eased_off_half_way_is_not_let_go() {
        let mut r = Rig::new(Want::Pedal, &[(PEDALS, A(1), -1.0)]);
        r.go(PEDALS, 1, -1.0, 1.0);
        r.go(PEDALS, 1, 1.0, 0.2);
        r.waits(3000);
        r.go(PEDALS, 1, 0.2, -1.0);
        r.waits(600);
        r.waits(1000);
        let State::Got(g) = r.wait(2500) else { panic!() };
        assert_eq!(g.token.part, Part::Whole);
    }

    #[test]
    fn turning_right_downwards_binds_inverted() {
        let mut r = Rig::new(Want::Steer, &[(WHEEL, A(0), 0.0)]);
        r.at(10, WHEEL, A(0), -0.8);
        assert_eq!(r.got().token.to_string(), "joy:346e:0004/-a0");
    }

    #[test]
    fn buttons_hats_and_levers_bind_as_buttons() {
        let b = Element::button(35);
        let mut r = Rig::new(Want::Button, &[(WHEEL, b, 1.0)]);
        assert!(matches!(r.at(10, WHEEL, b, 1.0), State::Waiting { .. }), "held since before");
        r.at(10, WHEEL, b, 0.0);
        let State::Got(g) = r.at(10, WHEEL, b, 1.0) else { panic!() };
        assert_eq!(g.token.to_string(), "joy:346e:0004/b35");
        let mut r = Rig::new(Want::Button, &[]);
        let State::Got(g) = r.at(10, WHEEL, Element::new(ElementKind::HatY, 0), -1.0) else { panic!() };
        assert_eq!(g.token.to_string(), "joy:346e:0004/h0u");
        let mut r = Rig::new(Want::Button, &[(PEDALS, A(2), 1.0)]);
        r.at(10, PEDALS, A(2), -0.5);
        r.at(10, PEDALS, A(2), 1.0);
        assert_eq!(r.let_go().token.to_string(), "joy:0eb7:6204/a2");
        // A button is no pedal.
        let mut r = Rig::new(Want::Pedal, &[]);
        assert!(matches!(r.at(10, WHEEL, b, 1.0), State::Waiting { .. }));
    }

    #[test]
    fn unplugging_the_device_in_use_ends_it_by_name() {
        let vals = [(WHEEL, A(0), 0.0), (PEDALS, A(1), -1.0)];
        let mut r = Rig::new(Want::Pedal, &vals);
        r.at(10, PEDALS, A(1), 0.5);
        r.c.unplugged(PEDALS, "Test Pedals", true);
        assert_eq!(r.wait(400), State::Lost("Test Pedals".into()));
        // Another device going leaves it waiting; the last one going ends it.
        let mut r = Rig::new(Want::Pedal, &vals);
        r.c.unplugged(WHEEL, "Test Wheel", true);
        assert!(matches!(r.wait(10), State::Waiting { .. }));
        r.c.unplugged(PEDALS, "Test Pedals", false);
        assert_eq!(r.wait(10), State::Lost("Test Pedals".into()));
    }

    #[test]
    fn it_gives_up() {
        let mut r = Rig::new(Want::Pedal, &[(WHEEL, A(0), 0.0)]);
        assert!(matches!(r.wait(9_900), State::Waiting { .. }));
        assert_eq!(r.wait(200), State::TimedOut);
        assert_eq!(r.at(10, WHEEL, A(0), 1.0), State::TimedOut, "and stays so");
    }
}
