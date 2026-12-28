//! Setting a wheel up step by step: straight, both ends, a quarter turn, one
//! press of each pedal, the buttons. The machine only: what the page says is
//! `pages::controls::wheel_setup`.
//!
//! It differs from [`Calibration`] (which still does handlebars, sticks and
//! levers) in who ends a step. Here the player does, with Next, so that:
//!
//! - an axis' first report is its starting value, never a movement: some
//!   pedals say "half way" until they are touched, and some systems say 0
//!   for what they have not heard yet;
//! - a pedal's rest is where it is when Next is pressed, its full the end
//!   furthest from there. Nothing waits for it to come back to where it was;
//! - how far the wheel turns is measured, not read off its name.

use super::cal::{AxisCal, CalPart, CalStep, Calibration, Found, Range, Step, Summary};
use super::range::{near_cabinet, CABINET};
use super::{devices, wheels, Class, DeviceKey, Joy, JoyError};
use romset::bindings::joy::{Element, ElementKind, JoyToken, Part};
use romset::controls::RoleKind;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The least a wheel turns from straight to say which axis it is, and to
/// count as turned that way.
const TURNED: f32 = 0.25;
/// The least a pedal moves to be one: a quarter of an axis' span.
const PRESSED: f32 = 0.5;
/// A press this short is asked for once more.
const SHORT: f32 = 0.75;
/// This near the middle is "half way", and a rest there a half axis' own.
const HALF: f32 = 0.25;
/// The wheel is at its end when it has gone no further for this long.
const SETTLED: Duration = Duration::from_millis(700);
/// The quarter turn is held when it moved no more than this for this long.
const STEADY: (f32, Duration) = (0.006, Duration::from_millis(300));
/// A pedal reads nothing up to this much of its travel.
const RELEASED: f32 = 0.03;

/// What is said when Next was pressed and can't be taken.
pub const NOTHING: &str = "Nothing moved far enough. Press it all the way, let go, then Next.";
pub const AGAIN: &str = "Once more: press it all the way, let go, then Next.";
pub const HELD: &str = "Let go of the pedal, then Next.";
pub const ON_OFF: &str = "This pedal is a switch: on or off, nothing between. Next uses it like that.";
pub const NOT_BACK: &str = "Bring the wheel back to the middle first, then Next.";
pub const NOT_STILL: &str = "Hold the wheel still at the quarter turn, then Next.";
pub const TOO_LITTLE: &str = "Turn it a quarter turn to the left from the middle, hold it, then Next.";
pub const NOT_270: &str = "Its driver still says more than 270 degrees. Set it to 270, then Next.";
pub const WRONG_WAY: &str = "That was to the right. A quarter turn to the left, then Next.";

/// One axis as it moved in this step.
#[derive(Clone, Copy, Debug)]
struct Track {
    start: f32,
    lo: f32,
    hi: f32,
    last: f32,
    /// It has sent a value; before that, `start` is only the system's word.
    heard: bool,
    /// Where it has been about still, since when.
    still: (f32, Option<Instant>),
}

impl Track {
    fn new(v: f32, heard: bool) -> Track {
        Track { start: v, lo: v, hi: v, last: v, heard, still: (v, None) }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pedal {
    role: RoleKind,
    element: Element,
    rest: f32,
    full: f32,
}

impl Pedal {
    fn up(&self) -> bool {
        self.full > self.rest
    }
    fn travel(&self) -> f32 {
        (self.full - self.rest).abs()
    }
    /// It rests in the middle of its axis, so it has only half of it.
    fn half(&self) -> bool {
        self.element.kind == ElementKind::Axis && self.rest.abs() <= HALF
    }
}

/// Where it is and what it found: all that Back takes away again.
#[derive(Clone, Debug)]
struct State {
    step: Step,
    part: Option<CalPart>,
    ahead: Vec<CalPart>,
    skipped: Vec<CalPart>,
    /// The values with the wheel straight, of the axes heard by then.
    straight: BTreeMap<Element, f32>,
    /// The steering axis, whether left raises it, and its ends.
    wheel: Option<(Element, bool)>,
    ends: (f32, f32),
    centre: f32,
    wheel_done: bool,
    rotation: Option<u16>,
    pedals: Vec<Pedal>,
    buttons: Vec<(CalPart, Element)>,
    /// A press taken, and asked for once more; the button that may be a pedal.
    pending: Option<Pedal>,
    on_off: Option<Element>,
    /// A pedal that looked held as Next was pressed: said once in a step.
    held: bool,
    /// The turn measured was more than the wheel has: said once.
    doubted: bool,
    say: Option<&'static str>,
}

/// The steps for one device: fed its values and polled each frame, as
/// [`Calibration`] is.
#[derive(Debug)]
pub struct WheelSteps {
    name: String,
    /// The most this model turns, if a source says.
    most: Option<u16>,
    /// Only what it takes to drive: no quarter turn.
    quick: bool,
    /// Its id is one that goes away when its driver wakes it.
    start_up: bool,
    /// The range its driver says it is set to: no quarter turn then.
    read: Option<u16>,
    /// Only the range is asked for; the rest is as it was measured.
    only: bool,
    at: State,
    before: Vec<State>,
    axes: BTreeMap<Element, Track>,
    /// What each axis reported first since it was plugged in.
    firsts: BTreeMap<Element, f32>,
    moved: Instant,
    pressed: Option<Element>,
}

impl WheelSteps {
    /// `values`: what the device's axes are at, and whether each was heard.
    /// `parts` in the order to ask.
    pub fn new(
        name: &str,
        now: Instant,
        values: impl IntoIterator<Item = (Element, f32, bool)>,
        firsts: BTreeMap<Element, f32>,
        parts: &[CalPart],
        most: Option<u16>,
        quick: bool,
    ) -> WheelSteps {
        let axes = values.into_iter().filter(|v| v.0.kind == ElementKind::Axis);
        let mut s = WheelSteps {
            name: name.into(),
            most,
            quick,
            start_up: false,
            read: None,
            only: false,
            at: State {
                step: Step::Straight,
                part: None,
                ahead: parts.to_vec(),
                skipped: Vec::new(),
                straight: BTreeMap::new(),
                wheel: None,
                ends: (0.0, 0.0),
                centre: 0.0,
                wheel_done: false,
                rotation: None,
                pedals: Vec::new(),
                buttons: Vec::new(),
                pending: None,
                on_off: None,
                held: false,
                doubted: false,
                say: None,
            },
            before: Vec::new(),
            axes: axes.map(|(e, v, heard)| (e, Track::new(v, heard))).collect(),
            firsts,
            moved: now,
            pressed: None,
        };
        // (Where the wheel is straight is no question for pedals alone.)
        if !parts.contains(&CalPart::Wheel) {
            s.advance(now);
        }
        s
    }

    /// The quarter turn alone, for a wheel measured before: its axis, whether
    /// left raises it, its ends and its centre.
    pub fn only_range(mut self, wheel: (Element, bool), ends: (f32, f32), centre: f32, now: Instant) -> WheelSteps {
        self.axes.entry(wheel.0).or_insert(Track::new(centre, false));
        (self.at.wheel, self.at.ends, self.at.centre) = (Some(wheel), ends, centre);
        (self.only, self.at.wheel_done) = (true, true);
        self.range(now);
        self
    }

    /// The range: as its driver has it, or by the quarter turn.
    fn range(&mut self, now: Instant) {
        self.at.rotation = self.read;
        match self.read {
            Some(turn) => self.ranged(turn, now),
            None => self.enter(Step::Quarter, now),
        }
    }

    /// The range is known. Of one further than the cabinets' the player says
    /// what to do.
    fn ranged(&mut self, turn: u16, now: Instant) {
        self.at.rotation = Some(turn);
        if turn > CABINET && !near_cabinet(turn) {
            self.enter(Step::Range, now);
        } else {
            self.advance(now);
        }
    }

    /// The player sets the wheel to the cabinets' turn, and it is measured
    /// once more.
    pub fn range_again(&mut self, now: Instant) {
        if self.at.step == Step::Range {
            self.mark();
            // (What was found is of the setting that is about to go.)
            self.at.rotation = None;
            self.enter(Step::Quarter, now);
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self.at.step, Step::Done(_) | Step::Failed(_))
    }

    pub fn event(&mut self, e: Element, v: f32, now: Instant) {
        match e.kind {
            ElementKind::Axis => {
                let t = self.axes.entry(e).or_insert(Track::new(v, false));
                if !t.heard {
                    *t = Track::new(v, true);
                    self.firsts.insert(e, v);
                }
                if v > t.hi + 0.01 || v < t.lo - 0.01 {
                    self.moved = now;
                }
                (t.lo, t.hi, t.last) = (t.lo.min(v), t.hi.max(v), v);
                if (v - t.still.0).abs() > STEADY.0 {
                    t.still = (v, Some(now));
                }
                let turning = matches!(self.at.step, Step::WheelLeft | Step::WheelRight | Step::Middle);
                if turning && self.at.wheel.is_some_and(|w| w.0 == e) {
                    self.at.ends = (self.at.ends.0.min(v), self.at.ends.1.max(v));
                }
            }
            ElementKind::Button if v > 0.5 && !self.at.buttons.iter().any(|b| b.1 == e) => self.pressed = Some(e),
            _ => {}
        }
    }

    /// The furthest an axis went from where it began in this step, signed,
    /// on the side(s) still free on it.
    fn far(&self, e: Element, t: &Track) -> f32 {
        let (mut up, mut down) = (t.hi - t.start, t.start - t.lo);
        if self.at.wheel.is_some_and(|w| w.0 == e) {
            return 0.0;
        }
        for p in self.at.pedals.iter().filter(|p| p.element == e) {
            // The other half of an axis two pedals share; else it is taken.
            if !p.half() {
                return 0.0;
            }
            if p.up() {
                up = 0.0;
            } else {
                down = 0.0;
            }
        }
        if up >= down {
            up
        } else {
            -down
        }
    }

    fn furthest(&self) -> Option<(Element, f32)> {
        let all = self.axes.iter().map(|(e, t)| (*e, self.far(*e, t)));
        all.max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }

    fn enter(&mut self, step: Step, now: Instant) {
        self.at.step = step;
        (self.at.say, self.at.pending, self.at.on_off, self.at.held) = (None, None, None, false);
        self.look_afresh(now);
    }

    fn look_afresh(&mut self, now: Instant) {
        (self.moved, self.pressed) = (now, None);
        for t in self.axes.values_mut() {
            *t = Track { still: t.still, ..Track::new(t.last, t.heard) };
        }
        // Left is left of straight, wherever the wheel is by now: the step may
        // begin with it turned (Back, Skip and Back, a hurried player).
        if self.at.step == Step::WheelLeft {
            for (e, v) in &self.at.straight {
                self.axes.entry(*e).and_modify(|t| t.start = *v);
            }
        }
    }

    /// Remember where Back goes to.
    fn mark(&mut self) {
        self.before.push(self.at.clone());
    }

    fn advance(&mut self, now: Instant) {
        if self.at.ahead.is_empty() {
            return self.finish();
        }
        let part = self.at.ahead.remove(0);
        self.at.part = Some(part);
        self.enter(
            match part {
                CalPart::Wheel => Step::WheelLeft,
                CalPart::Pedal(r) => Step::Pedal(r),
                CalPart::Lever => Step::Lever,
                CalPart::Gear(n) => Step::Gear(n),
                CalPart::Button(r) => Step::Press(r),
            },
            now,
        );
    }

    /// The player pressed Next.
    pub fn next(&mut self, now: Instant) {
        self.at.say = None;
        match self.at.step {
            Step::Straight => {
                self.mark();
                self.at.straight = self.axes.iter().filter(|a| a.1.heard).map(|(e, t)| (*e, t.last)).collect();
                self.advance(now);
            }
            Step::Middle => self.middle(now),
            Step::Quarter => match self.quarter(now) {
                Ok(turn) => {
                    self.mark();
                    self.ranged(turn, now);
                }
                Err(why) => self.at.say = Some(why),
            },
            Step::Range => {
                self.mark();
                self.advance(now);
            }
            Step::Pedal(role) => self.pedal(role, now),
            _ => {}
        }
    }

    fn middle(&mut self, now: Instant) {
        let Some((e, _)) = self.at.wheel else { return };
        let (last, (lo, hi)) = (self.axes[&e].last, self.at.ends);
        let near = |v: f32| v > lo + (hi - lo) * 0.25 && v < hi - (hi - lo) * 0.25;
        if !near(last) {
            self.at.say = Some(NOT_BACK);
            return;
        }
        self.mark();
        // (Where it was held straight, unless that was a value from before
        // the wheel was heard, or it was not held straight.)
        self.at.centre = self.at.straight.get(&e).copied().filter(|v| near(*v)).unwrap_or(last);
        self.at.wheel_done = true;
        if self.quick {
            self.advance(now);
        } else {
            self.range(now);
        }
    }

    /// How far the wheel turns if it is a quarter turn from straight now.
    fn turn(&self) -> Option<f32> {
        let (e, left_up) = self.at.wheel?;
        let d = self.axes[&e].last - self.at.centre;
        let span = self.at.ends.1 - self.at.ends.0;
        ((d > 0.0) == left_up && d.abs() >= span * 0.03).then(|| 90.0 * span / d.abs())
    }

    fn quarter(&mut self, now: Instant) -> Result<u16, &'static str> {
        // (The player went to change it: the driver knows.)
        if let Some(read) = self.read {
            let more = read > CABINET && !near_cabinet(read);
            let first = more && !std::mem::replace(&mut self.at.doubted, true);
            return if first { Err(NOT_270) } else { Ok(read) };
        }
        let (e, left_up) = self.at.wheel.ok_or(TOO_LITTLE)?;
        let t = &self.axes[&e];
        let d = t.last - self.at.centre;
        if d.abs() >= 0.03 && (d > 0.0) != left_up {
            return Err(WRONG_WAY);
        }
        let turn = self.turn().ok_or(TOO_LITTLE)?;
        if t.still.1.is_some_and(|at| now.saturating_duration_since(at) < STEADY.1) {
            return Err(NOT_STILL);
        }
        let near = |of: u16| (turn - f32::from(of)).abs() <= f32::from(of) * 0.1;
        if !self.at.doubted && self.most.is_some_and(|m| turn > f32::from(m) * 1.25) {
            // More than it can turn: that was no quarter turn.
            self.at.doubted = true;
            return Err(TOO_LITTLE);
        }
        // A quarter turn by eye is a few degrees out. What is known of the
        // wheel, and the cabinets' own turn, are what it most likely was.
        let turn = match self.most {
            Some(most) if near(most) => most,
            _ if near(CABINET) => CABINET,
            _ => ((turn / 10.0).round() * 10.0).min(9999.0) as u16,
        };
        Ok(turn.clamp(*devices::ROTATION.start(), *devices::ROTATION.end()))
    }

    fn pedal(&mut self, role: RoleKind, now: Instant) {
        let found = self.furthest().filter(|f| f.1.abs() >= PRESSED).map(|(element, _)| {
            let t = &self.axes[&element];
            // Rest is here and now; full the end furthest from it.
            let rest = t.last;
            // (On an axis another pedal has half of, the other half.)
            let taken = self.at.pedals.iter().find(|p| p.element == element).map(Pedal::up);
            let up = taken.map_or(t.hi - rest >= rest - t.lo, |up| !up);
            Pedal { role, element, rest, full: if up { t.hi } else { t.lo } }
        });
        if let Some(p) = found {
            // At the far end from where the step began, the foot may still be
            // on it: rest and full would be the wrong way round. (Or it was
            // held as the step began, and is let go now: Next again takes it.)
            let from = (p.rest - self.axes[&p.element].start).abs();
            if !self.at.held && from > p.travel() * 0.6 {
                (self.at.held, self.at.say) = (true, Some(HELD));
                return;
            }
            let half_way = self.firsts.get(&p.element).is_some_and(|f| f.abs() <= HALF);
            let longer = self.at.pending.filter(|o| o.element == p.element && o.travel() > p.travel() && !half_way);
            if self.at.pending.is_none() && (half_way || p.travel() < SHORT) {
                (self.at.pending, self.at.say) = (Some(p), Some(AGAIN));
                return self.look_afresh(now);
            }
            return self.take(longer.unwrap_or(p), now);
        }
        // Pressed Next again without another press: what there is will do.
        if let Some(p) = self.at.pending {
            return self.take(p, now);
        }
        let used = |e: Element| self.at.pedals.iter().any(|p| p.element == e);
        match (self.at.on_off, self.pressed.filter(|e| !used(*e))) {
            (Some(element), _) => self.take(Pedal { role, element, rest: 0.0, full: 1.0 }, now),
            (None, Some(e)) => (self.at.on_off, self.at.say) = (Some(e), Some(ON_OFF)),
            (None, None) => self.at.say = Some(NOTHING),
        }
    }

    fn take(&mut self, p: Pedal, now: Instant) {
        self.mark();
        self.at.pedals.push(p);
        self.advance(now);
    }

    /// Leave out what is asked for: it stays as it was, or not set.
    pub fn skip(&mut self, now: Instant) {
        match self.at.step {
            Step::Straight | Step::Done(_) | Step::Failed(_) => return,
            // The ends are known already: only the range is left out.
            Step::Quarter | Step::Range => {
                self.mark();
                return self.advance(now);
            }
            _ => self.mark(),
        }
        match self.at.step {
            Step::WheelLeft | Step::WheelRight | Step::Middle => self.at.wheel = None,
            // A lever with no gear 2 has no gear 3.
            Step::Gear(_) => {
                let (gears, rest) = self.at.ahead.iter().partition(|p| matches!(p, CalPart::Gear(_)));
                let gears: Vec<CalPart> = gears;
                self.at.ahead = rest;
                self.at.skipped.extend(self.at.part.into_iter().chain(gears));
                return self.advance(now);
            }
            _ => {}
        }
        self.at.skipped.extend(self.at.part);
        self.advance(now);
    }

    /// One step back; false at the first.
    pub fn back(&mut self, now: Instant) -> bool {
        let Some(was) = self.before.pop() else { return false };
        self.at = was;
        let step = self.at.step.clone();
        self.enter(step, now);
        true
    }

    /// The time passing; the step now.
    pub fn poll(&mut self, now: Instant) -> CalStep {
        let settled = now.saturating_duration_since(self.moved) >= SETTLED;
        match self.at.step {
            Step::WheelLeft => {
                // The first turn says which axis it is, and that is kept.
                if self.at.wheel.is_none() {
                    if let Some((e, d)) = self.furthest().filter(|f| f.1.abs() >= TURNED) {
                        self.at.wheel = Some((e, d > 0.0));
                        // (Where it was first heard, if not with it straight.)
                        self.at.centre = self.axes[&e].start;
                        self.at.ends = (self.axes[&e].lo, self.axes[&e].hi);
                    }
                }
                if self.at.wheel.is_some() && settled {
                    self.enter(Step::WheelRight, now);
                }
            }
            Step::WheelRight => {
                if let Some((e, left_up)) = self.at.wheel {
                    // From straight, not from the left end it is on now.
                    let from = self.at.straight.get(&e).copied().unwrap_or(self.at.centre);
                    let last = self.axes[&e].last;
                    let d = if left_up { from - last } else { last - from };
                    if d >= TURNED && settled {
                        self.enter(Step::Middle, now);
                    }
                }
            }
            Step::Gear(_) | Step::Press(_) => {
                if let Some((b, part)) = self.pressed.take().zip(self.at.part) {
                    self.mark();
                    self.at.buttons.push((part, b));
                    self.advance(now);
                }
            }
            _ => {}
        }
        let asking = !matches!(self.at.step, Step::Straight | Step::Done(_) | Step::Failed(_));
        CalStep {
            prompt: String::new(),
            progress: 0.0,
            skippable: asking,
            time_left: None,
            shared_pedals: self.shared(),
            closing: false,
            found: self.found(),
            skipped: self.at.skipped.clone(),
            step: self.at.step.clone(),
            next: matches!(self.at.step, Step::Straight | Step::Middle | Step::Quarter | Step::Range | Step::Pedal(_)),
            back: !self.before.is_empty() && !self.finished(),
            say: self.at.say,
            turn: match self.at.step {
                Step::Quarter if self.read.is_none() => {
                    self.turn().map(|t| ((t / 10.0).round() * 10.0).min(9999.0) as u16)
                }
                _ => self.at.rotation,
            },
        }
    }

    fn found(&self) -> Vec<CalPart> {
        let wheel = self.at.wheel_done.then_some(CalPart::Wheel);
        let pedals = self.at.pedals.iter().map(|p| CalPart::Pedal(p.role));
        wheel.into_iter().chain(pedals).chain(self.at.buttons.iter().map(|b| b.0)).collect()
    }

    fn shared(&self) -> bool {
        let p = &self.at.pedals;
        p.iter().enumerate().any(|(i, a)| p[i + 1..].iter().any(|b| b.element == a.element))
    }

    /// The device went away: what was found by then is kept.
    pub fn unplugged(&mut self) {
        if self.finished() {
            return;
        }
        if self.start_up {
            // (What was found is of an id it will not have again.)
            self.at.step = Step::Failed("The wheel has woken up and shows as itself now. Set that one up.".into());
            return;
        }
        self.finish();
        match &mut self.at.step {
            Step::Done(s) => s.unplugged = true,
            s => *s = Step::Failed(format!("{} was unplugged. Nothing was changed.", self.name)),
        }
    }

    /// End now and keep what was found; None if nothing was.
    pub fn leave(mut self) -> Option<Summary> {
        if !self.finished() {
            self.finish();
        }
        if let Step::Done(s) = self.at.step {
            Some(s)
        } else {
            None
        }
    }

    fn finish(&mut self) {
        let mut s = Summary { skipped: self.at.skipped.clone(), ..Summary::default() };
        if self.only {
            s.rotation = self.at.rotation;
        }
        if let Some((e, left_up)) = self.at.wheel.filter(|_| self.at.wheel_done && !self.only) {
            let (min, max) = self.at.ends;
            // (No noise: a wheel's smallest change is the game's to have.)
            s.axes.push((e, AxisCal::new(Range::Steer { min, max, centre: self.at.centre }, 0.0)));
            let part = if left_up { Part::Inverted } else { Part::Whole };
            s.found.push((Found::Role(RoleKind::Steer), e, part));
            s.rotation = self.at.rotation;
        }
        for p in &self.at.pedals {
            let found = Found::Role(p.role);
            if p.element.kind != ElementKind::Axis {
                s.found.push((found, p.element, Part::Whole));
                continue;
            }
            let noise = p.travel() * RELEASED;
            if !p.half() {
                s.axes.push((p.element, AxisCal::new(Range::Pedal { rest: p.rest, full: p.full }, noise)));
                s.found.push((found, p.element, Part::Whole));
                continue;
            }
            s.found.push((found, p.element, if p.up() { Part::Upper } else { Part::Lower }));
            if s.axes.iter().any(|a| a.0 == p.element) {
                continue;
            }
            // The other half: the other pedal's, or as long as this one.
            let other = self.at.pedals.iter().find(|o| o.element == p.element && o.up() != p.up());
            let other = other.map_or(p.rest - (p.full - p.rest), |o| o.full).clamp(-1.0, 1.0);
            let (low, high) = (p.full.min(other), p.full.max(other));
            s.axes.push((p.element, AxisCal::new(Range::Shared { low, high, rest: p.rest }, noise)));
        }
        let role = |p: CalPart| match p {
            CalPart::Gear(n) => Some(RoleKind::Gear(n)),
            CalPart::Button(r) => Some(r),
            _ => None,
        };
        let buttons = self.at.buttons.iter().filter_map(|(p, e)| Some((Found::Role(role(*p)?), *e, Part::Whole)));
        s.found.extend(buttons);
        s.shared_pedals = self.shared();
        self.at.step = if s.found.is_empty() && s.rotation.is_none() {
            Step::Failed(format!("Nothing was set on {}. Nothing was changed.", self.name))
        } else {
            Step::Done(s)
        };
    }
}

/// What measures a device: the steps above, or a [`Calibration`].
pub enum Measuring {
    Cal(Box<Calibration>),
    Steps(Box<WheelSteps>),
}

macro_rules! both {
    ($s:expr, $m:ident => $e:expr) => {
        match $s {
            Measuring::Cal($m) => $e,
            Measuring::Steps($m) => $e,
        }
    };
}

impl Measuring {
    pub fn event(&mut self, e: Element, v: f32, now: Instant) {
        both!(self, m => m.event(e, v, now))
    }
    pub fn poll(&mut self, now: Instant) -> CalStep {
        both!(self, m => m.poll(now))
    }
    pub fn skip(&mut self, now: Instant) {
        both!(self, m => m.skip(now))
    }
    pub fn unplugged(&mut self) {
        both!(self, m => m.unplugged())
    }
    pub fn leave(self) -> Option<Summary> {
        both!(self, m => m.leave())
    }
}

impl Joy {
    /// Set a connected wheel or pedal set up by the steps, asking for
    /// `parts` in turn. `quick`: only what it takes to drive.
    /// ([`Joy::calibrate_poll`] and the rest go on from here.)
    pub fn steps_start(
        &mut self,
        key: DeviceKey,
        parts: &[CalPart],
        quick: bool,
        now: Instant,
    ) -> Result<(), JoyError> {
        self.read_ranges();
        let d = self.need(key)?;
        if self.class(d) != Class::Named {
            return Err(JoyError(format!("{} is used as a gamepad", d.name)));
        }
        if self.ignored(key.model) {
            return Err(JoyError(format!("{} is ignored", d.name)));
        }
        let values = d.raw.iter().map(|(e, v)| (*e, *v, d.heard.contains(e)));
        let listed = wheels::known(d.usb);
        let most = listed.and_then(|k| k.turns).map(|t| t.0);
        let firsts = d.first.iter().filter(|f| d.heard.contains(f.0)).map(|(e, v)| (*e, *v)).collect();
        let mut steps = WheelSteps::new(&d.name, now, values, firsts, parts, most, quick);
        steps.start_up = listed.is_some_and(|k| k.start_up);
        self.capture_cancel();
        self.polled(now);
        steps.read = self.range_read(key.model);
        self.cal = Some((key, Measuring::Steps(Box::new(steps))));
        Ok(())
    }

    /// Only how far the wheel turns, of one that steers by `t` already.
    pub fn range_start(&mut self, t: &JoyToken, now: Instant) -> Result<(), JoyError> {
        let d = self.need(t.device)?;
        let cal = self.cal(t.device, t.element).filter(|c| !c.provisional);
        let Some(Range::Steer { min, max, centre }) = cal.map(|c| c.range) else {
            return Err(JoyError(format!("{} has not been set up yet", d.name)));
        };
        self.steps_start(t.device, &[], false, now)?;
        let Some((key, Measuring::Steps(s))) = self.cal.take() else { return Ok(()) };
        let s = s.only_range((t.element, t.part == Part::Inverted), (min, max), centre, now);
        self.cal = Some((key, Measuring::Steps(Box::new(s))));
        Ok(())
    }

    /// "Set to 270, measure again" was chosen: what was kept is no longer
    /// sure either, should the player leave now.
    pub fn range_again(&mut self, now: Instant) {
        if let Some((key, Measuring::Steps(s))) = &mut self.cal {
            s.range_again(now);
            let key = *key;
            self.known(key).measured = false;
        }
    }

    /// Next was pressed.
    pub fn steps_next(&mut self, now: Instant) {
        self.read_ranges();
        let read = self.cal.as_ref().and_then(|c| self.range_read(c.0.model));
        if let Some((_, Measuring::Steps(s))) = &mut self.cal {
            s.read = read;
            s.next(now);
        }
    }

    /// Back was; false at the first step.
    pub fn steps_back(&mut self, now: Instant) -> bool {
        let Some((_, Measuring::Steps(s))) = &mut self.cal else { return false };
        s.back(now)
    }
}

#[cfg(test)]
mod tests;
