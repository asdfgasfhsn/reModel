//! Which element of which named device the player moved, to bind it.
//!
//! An axis is judged by how far it moved from where it was when the capture
//! began, not by where it is: a pedal that rests at an end is not a press.
//! The one that moved furthest wins, a moment after the first has moved
//! enough. Nothing is stored here: a capture that is dropped leaves no trace,
//! and the calibration it guesses ([`Got::cal`]) is its owner's to keep.

use super::cal::{AxisCal, Range};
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
    },
    Got(Got),
    /// The device being used went away: its name.
    Lost(String),
    TimedOut,
}

/// How long a capture waits.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The movement that counts: a quarter of an axis' whole range (-1 to 1).
const ENOUGH: f32 = 0.5;
/// How long the others have to overtake the first that moved enough.
const DECIDE: Duration = Duration::from_millis(300);
/// An axis that starts within this of the middle rests there.
const MIDDLE: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
struct Track {
    /// Where it was at the start; `known` if it had a value then, else it is
    /// the first one that came.
    start: f32,
    known: bool,
    /// The furthest value from the start.
    far: f32,
}

impl Track {
    fn moved(&self) -> f32 {
        (self.far - self.start).abs()
    }
}

pub struct Capture {
    want: Want,
    start: Instant,
    axes: BTreeMap<(DeviceKey, Element), Track>,
    /// Buttons held since before the capture: not presses until let go.
    held: Vec<(DeviceKey, Element)>,
    /// When an axis first moved enough.
    enough: Option<Instant>,
    state: State,
}

impl Capture {
    /// Start, with every named device's values as they are now.
    pub fn new(want: Want, now: Instant, values: impl IntoIterator<Item = (DeviceKey, Element, f32)>) -> Capture {
        let (mut axes, mut held) = (BTreeMap::new(), Vec::new());
        for (d, e, v) in values {
            if e.kind == ElementKind::Axis {
                axes.insert((d, e), Track { start: v, known: true, far: v });
            } else if v.abs() > 0.5 {
                held.push((d, e));
            }
        }
        Capture { want, start: now, axes, held, enough: None, state: State::Waiting { moving: None } }
    }

    fn waiting(&self) -> bool {
        matches!(self.state, State::Waiting { .. })
    }

    pub fn event(&mut self, d: DeviceKey, e: Element, v: f32, now: Instant) {
        if !self.waiting() {
            return;
        }
        if e.kind == ElementKind::Axis {
            let t = self.axes.entry((d, e)).or_insert(Track { start: v, known: false, far: v });
            if (v - t.start).abs() > t.moved() {
                t.far = v;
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

    fn furthest(&self) -> Option<(DeviceKey, Element, Track)> {
        self.axes.iter().max_by(|a, b| a.1.moved().total_cmp(&b.1.moved())).map(|(k, t)| (k.0, k.1, *t))
    }

    /// The time passing; the state now.
    pub fn poll(&mut self, now: Instant) -> State {
        if self.waiting() {
            let first = self.furthest();
            self.state = match first {
                Some((d, e, t)) if self.enough.is_some_and(|at| now.saturating_duration_since(at) >= DECIDE) => {
                    let (part, range) = self.shape(&t);
                    let moves_with = self
                        .axes
                        .iter()
                        .filter(|(k, o)| **k != (d, e) && o.moved() >= ENOUGH)
                        .map(|(k, _)| *k)
                        .collect();
                    let token = JoyToken { device: d, element: e, part };
                    State::Got(Got { token, cal: Some(AxisCal { range, noise: 0.01, provisional: true }), moves_with })
                }
                _ if now.saturating_duration_since(self.start) >= TIMEOUT => State::TimedOut,
                first => State::Waiting {
                    moving: first.filter(|f| f.2.moved() > 0.05).map(|(d, e, t)| (d, e, t.moved() / 2.0)),
                },
            };
        }
        self.state.clone()
    }

    /// Which part of the axis was used, and what its values are taken to mean.
    fn shape(&self, t: &Track) -> (Part, Range) {
        let up = t.far > t.start;
        let end = if up { 1.0 } else { -1.0 };
        if self.want == Want::Steer {
            let centre = if t.known && t.start.abs() < 0.1 { t.start } else { 0.0 };
            return (if up { Part::Whole } else { Part::Inverted }, Range::Steer { min: -1.0, max: 1.0, centre });
        }
        let mid = t.start.abs() < MIDDLE;
        if mid && t.known {
            let part = if up { Part::Upper } else { Part::Lower };
            return (part, Range::Shared { low: -1.0, high: 1.0, rest: t.start });
        }
        // First seen on its way (nothing was known of it): it came from the other end.
        let rest = if mid { -end } else { t.start };
        (Part::Whole, Range::Pedal { rest, full: end })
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
                assert!(matches!(s, State::Waiting { moving: None }), "{s:?}");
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
        let g = r.got();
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
        let g = r.got();
        assert_eq!(g.token.part, Part::Whole);
        let c = g.cal.unwrap();
        assert_eq!((c.read(Part::Whole, 0.999), c.read(Part::Whole, -1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_pedal_sharing_an_axis_binds_its_half() {
        for (to, part) in [(0.9, Part::Upper), (-0.9, Part::Lower)] {
            let mut r = Rig::new(Want::Pedal, &[(WHEEL, A(1), 0.02)]);
            r.at(10, WHEEL, A(1), to);
            let g = r.got();
            assert_eq!(g.token.part, part);
            assert_eq!(g.cal.unwrap().read(part, 0.02), 0.0);
        }
    }

    /// An axis the system had no value for: its first one is where it was
    /// going, not a rest in the middle.
    #[test]
    fn an_axis_with_no_value_yet_is_a_whole_pedal() {
        let mut r = Rig::new(Want::Pedal, &[]);
        r.at(10, PEDALS, A(1), -0.3);
        r.at(10, PEDALS, A(1), 0.9);
        let g = r.got();
        assert_eq!(g.token.part, Part::Whole);
        assert_eq!(g.cal.unwrap().read(Part::Whole, -1.0), 0.0);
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
        assert_eq!(r.got().token.to_string(), "joy:0eb7:6204/a2");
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
