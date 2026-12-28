//! What an axis' values mean, and the calibration that finds out.
//!
//! Values are raw: -1 to 1 as the system scales them, with none of the
//! sign changes gilrs makes for a pad's sticks. A pedal may rest at either
//! end, or in the middle when two pedals share one axis.

use romset::bindings::joy::{Element, ElementKind, Part};
use romset::controls::RoleKind;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// What the values of one axis mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Range {
    /// A wheel: a centre and two ends.
    Steer {
        min: f32,
        max: f32,
        centre: f32,
    },
    /// A pedal, or a lever such as a handbrake: from rest to full, either way round.
    Pedal {
        rest: f32,
        full: f32,
    },
    Lever {
        rest: f32,
        full: f32,
    },
    /// Two pedals on one axis: it rests between them.
    Shared {
        low: f32,
        high: f32,
        rest: f32,
    },
}

/// An axis' calibration, as `devices.txt` keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisCal {
    pub range: Range,
    /// Movement from rest up to this reads as none (the sensor's own noise,
    /// not the player's dead zone).
    pub noise: f32,
    /// Guessed when the axis was bound, not measured by a calibration.
    pub provisional: bool,
}

/// A pedal reads full from this much of its travel: a sensor does not come
/// back to the very same end each time.
const FULL_AT: f32 = 0.98;
/// The least and most noise a calibration gives.
const NOISE: (f32, f32) = (0.002, 0.05);

/// How far `d` is along `span` (the same sign), none up to `noise`, 0 to 1.
fn along(d: f32, span: f32, noise: f32, full_at: f32) -> f32 {
    let (d, end) = (d * span.signum(), span.abs() * full_at);
    if end <= noise || d <= noise {
        return 0.0;
    }
    ((d - noise) / (end - noise)).min(1.0)
}

impl AxisCal {
    pub fn new(range: Range, noise: f32) -> AxisCal {
        AxisCal { range, noise, provisional: false }
    }

    /// It is a wheel's, not a pedal's or lever's.
    pub fn steers(&self) -> bool {
        matches!(self.range, Range::Steer { .. })
    }

    /// What `part` of the axis reads at `raw`: a wheel (or a shared axis
    /// read whole) -1 to 1, a pedal, a lever or a half 0 to 1.
    pub fn read(&self, part: Part, raw: f32) -> f32 {
        let two = |low: f32, high: f32, rest: f32, full_at: f32| {
            let (up, down) = (
                along(raw - rest, high - rest, self.noise, full_at),
                along(raw - rest, low - rest, self.noise, full_at),
            );
            match part {
                Part::Whole => up - down,
                Part::Inverted => down - up,
                Part::Upper => up,
                Part::Lower => down,
            }
        };
        match self.range {
            Range::Steer { min, max, centre } => two(min, max, centre, 1.0),
            Range::Shared { low, high, rest } => two(low, high, rest, FULL_AT),
            Range::Pedal { rest, full } | Range::Lever { rest, full } => {
                along(raw - rest, full - rest, self.noise, FULL_AT)
            }
        }
    }

    /// As `devices.txt` has it: `pedal rest=-1.000 full=0.960 noise=0.0060`.
    pub fn text(&self) -> String {
        let mut s = match self.range {
            Range::Steer { min, max, centre } => format!("steer min={min:.3} max={max:.3} centre={centre:.3}"),
            Range::Pedal { rest, full } => format!("pedal rest={rest:.3} full={full:.3}"),
            Range::Lever { rest, full } => format!("lever rest={rest:.3} full={full:.3}"),
            Range::Shared { low, high, rest } => format!("shared low={low:.3} high={high:.3} rest={rest:.3}"),
        };
        s += &format!(" noise={:.4}", self.noise);
        if self.provisional {
            s += " provisional";
        }
        s
    }

    /// Read [`text`](Self::text) back; None for a line that is not one or
    /// whose numbers can't be a calibration.
    pub fn parse(s: &str) -> Option<AxisCal> {
        let mut words = s.split_whitespace();
        let kind = words.next()?;
        let (mut nums, mut provisional) = (BTreeMap::new(), false);
        for w in words {
            if w == "provisional" {
                provisional = true;
                continue;
            }
            let (k, v) = w.split_once('=')?;
            nums.insert(k, v.parse::<f32>().ok().filter(|v| (-1.0..=1.0).contains(v))?);
        }
        let n = |k: &str| nums.get(k).copied();
        let range = match kind {
            "steer" => Range::Steer { min: n("min")?, max: n("max")?, centre: n("centre")? },
            "pedal" => Range::Pedal { rest: n("rest")?, full: n("full")? },
            "lever" => Range::Lever { rest: n("rest")?, full: n("full")? },
            "shared" => Range::Shared { low: n("low")?, high: n("high")?, rest: n("rest")? },
            _ => return None,
        };
        let ok = match range {
            Range::Steer { min: a, max: b, centre: m } | Range::Shared { low: a, high: b, rest: m } => a < m && m < b,
            Range::Pedal { rest, full } | Range::Lever { rest, full } => rest != full,
        };
        let noise = n("noise").unwrap_or(NOISE.0);
        (ok && noise >= 0.0).then_some(AxisCal { range, noise, provisional })
    }
}

/// What a calibration asks for now.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    HandsOff,
    WheelLeft,
    WheelRight,
    Pedal(RoleKind),
    Lever,
    Gear(u8),
    /// The wheel steps' own ([`super::wheel_steps`]), ended by Next: the
    /// wheel held straight; back in the middle after both ends; a quarter
    /// turn to the left; the range found, further than the cabinets'; a
    /// button for this.
    Straight,
    Middle,
    Quarter,
    Range,
    Press(RoleKind),
    Done(Summary),
    /// It ended with nothing to keep; the text names the device.
    Failed(String),
}

/// The step as a page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct CalStep {
    pub step: Step,
    pub prompt: String,
    /// How far the step is, 0 to 1.
    pub progress: f32,
    pub skippable: bool,
    /// Until a step nobody answers is passed over; None for one that is not.
    pub time_left: Option<Duration>,
    /// Gas and brake turned out to share one axis.
    pub shared_pedals: bool,
    /// Everything was asked for: "hands off" is the last one, not the first.
    pub closing: bool,
    /// The parts found and passed over so far.
    pub found: Vec<CalPart>,
    pub skipped: Vec<CalPart>,
    /// The wheel steps' own: Next ends the step, Back has one to go to, why
    /// Next was not taken, and the degrees the wheel turns.
    pub next: bool,
    pub back: bool,
    pub say: Option<&'static str>,
    pub turn: Option<u16>,
}

/// What a part the calibration found is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Role(RoleKind),
    /// A handbrake or other lever: no game's role.
    Lever,
}

impl Found {
    /// The step that asks for it (a pedal's or the lever's).
    fn part(self) -> CalPart {
        match self {
            Found::Role(r) => CalPart::Pedal(r),
            Found::Lever => CalPart::Lever,
        }
    }
}

/// A part of a device a calibration asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalPart {
    Wheel,
    Pedal(RoleKind),
    Lever,
    Gear(u8),
    /// A button the wheel steps ask for.
    Button(RoleKind),
}

impl CalPart {
    /// Every part, in the order asked.
    pub const ALL: [CalPart; 8] = [
        CalPart::Wheel,
        CalPart::Pedal(RoleKind::Gas),
        CalPart::Pedal(RoleKind::Brake),
        CalPart::Lever,
        CalPart::Gear(1),
        CalPart::Gear(2),
        CalPart::Gear(3),
        CalPart::Gear(4),
    ];

    pub fn label(self) -> String {
        match self {
            CalPart::Wheel => "Wheel".into(),
            CalPart::Pedal(RoleKind::Gas) => "Gas".into(),
            CalPart::Pedal(_) => "Brake".into(),
            CalPart::Lever => "Handbrake".into(),
            CalPart::Gear(n) => format!("Gear {n}"),
            CalPart::Button(r) => romset::bindings::profile::role_label(r).unwrap_or_default(),
        }
    }

    fn step(self) -> Step {
        match self {
            CalPart::Wheel => Step::WheelLeft,
            CalPart::Pedal(r) => Step::Pedal(r),
            CalPart::Lever => Step::Lever,
            CalPart::Gear(n) => Step::Gear(n),
            CalPart::Button(r) => Step::Press(r),
        }
    }
}

/// What a finished calibration found. Nothing is kept until its owner
/// stores this.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub axes: Vec<(Element, AxisCal)>,
    pub found: Vec<(Found, Element, Part)>,
    pub shared_pedals: bool,
    /// The parts passed over, by hand or because nobody answered: not
    /// calibrated, and what they had before stands.
    pub skipped: Vec<CalPart>,
    /// It ended because the device was unplugged.
    pub unplugged: bool,
    /// How far the wheel turns, if that was measured.
    pub rotation: Option<u16>,
}

const HANDS_OFF: Duration = Duration::from_secs(1);
/// Hands off is taken as it is after this long, though something still moves.
const HANDS_OFF_MOST: Duration = Duration::from_secs(10);
/// A step nothing answers is skipped: time to read it and reach the pedals.
const IDLE: Duration = Duration::from_secs(15);
/// A wheel is at its end when it has gone no further for this long.
const SETTLED: Duration = Duration::from_millis(700);
/// The least movement from rest that answers a step.
const MOVED: f32 = 0.25;
/// Movement during "hands off" that means hands are on.
const STILL: f32 = 0.1;

/// Whether an axis that is said to rest at `rest` may have been held when that
/// was found out: `first`, what it sent first since it was plugged in, is near
/// an end, and not that one. It then takes one more press to believe it.
pub fn doubtful(first: f32, rest: f32) -> bool {
    first.abs() >= 0.75 && (first - rest).abs() >= 0.5
}

/// One axis as a calibration follows it.
#[derive(Clone, Copy, Debug)]
struct Track {
    rest: f32,
    noise: f32,
    last: f32,
    /// The furthest values since "hands off" ended.
    lo: f32,
    hi: f32,
    /// The same since the step began.
    step_lo: f32,
    step_hi: f32,
}

impl Track {
    fn new(v: f32) -> Track {
        Track { rest: v, noise: NOISE.0, last: v, lo: v, hi: v, step_lo: v, step_hi: v }
    }

    /// The furthest from rest it went in this step, signed.
    fn far(&self) -> f32 {
        let (up, down) = (self.step_hi - self.rest, self.rest - self.step_lo);
        if up >= down {
            up
        } else {
            -down
        }
    }
}

/// A calibration of one device: fed its values ([`Calibration::event`]) and
/// polled each frame.
#[derive(Debug)]
pub struct Calibration {
    name: String,
    step: Step,
    begun: Instant,
    /// When the step began, and when something last went further in it.
    start: Instant,
    moved: Instant,
    axes: BTreeMap<Element, Track>,
    /// The wheel's axis, and whether turning left raised its value.
    wheel: Option<(Element, bool)>,
    wheel_done: bool,
    /// Pedals and levers found: the axis, and whether pressing raised it.
    travels: Vec<(Found, Element, bool)>,
    gears: Vec<(u8, Element)>,
    pressed: Option<Element>,
    /// The parts still to ask for, after the one asked for now.
    ahead: Vec<CalPart>,
    part: Option<CalPart>,
    skipped: Vec<CalPart>,
    /// Everything was asked for: "hands off" once more, to see the pedals at rest.
    closing: bool,
    /// What the axes sent first, and those asked for again because of it.
    firsts: BTreeMap<Element, f32>,
    again: Vec<Element>,
}

impl Calibration {
    /// Start on a device with the values it has now; an axis that has sent
    /// none yet is taken up at its first one. `parts` says what to ask for
    /// (empty: everything); asking for one pedal asks for both, since only
    /// the two together tell whether they share an axis.
    pub fn new(
        name: &str,
        now: Instant,
        values: impl IntoIterator<Item = (Element, f32)>,
        parts: &[CalPart],
    ) -> Calibration {
        let pedal = |p: &CalPart| matches!(p, CalPart::Pedal(_));
        let asked = |p: &CalPart| parts.is_empty() || parts.contains(p) || pedal(p) && parts.iter().any(pedal);
        let ahead = CalPart::ALL.into_iter().filter(asked).collect();
        let axes = values.into_iter().filter(|(e, _)| e.kind == ElementKind::Axis).map(|(e, v)| (e, Track::new(v)));
        Calibration {
            name: name.to_string(),
            step: Step::HandsOff,
            begun: now,
            start: now,
            moved: now,
            axes: axes.collect(),
            wheel: None,
            wheel_done: false,
            travels: Vec::new(),
            gears: Vec::new(),
            pressed: None,
            ahead,
            part: None,
            skipped: Vec::new(),
            closing: false,
            firsts: BTreeMap::new(),
            again: Vec::new(),
        }
    }

    /// What the device's axes sent first since it was plugged in ([`doubtful`]).
    pub fn firsts(mut self, firsts: BTreeMap<Element, f32>) -> Calibration {
        self.firsts = firsts;
        self
    }

    pub fn finished(&self) -> bool {
        matches!(self.step, Step::Done(_) | Step::Failed(_))
    }

    /// The device sent a value.
    pub fn event(&mut self, e: Element, v: f32, now: Instant) {
        match e.kind {
            ElementKind::Axis => {
                let t = self.axes.entry(e).or_insert_with(|| Track::new(v));
                let further = v > t.step_hi + 0.01 || v < t.step_lo - 0.01;
                t.last = v;
                (t.lo, t.hi) = (t.lo.min(v), t.hi.max(v));
                (t.step_lo, t.step_hi) = (t.step_lo.min(v), t.step_hi.max(v));
                if further {
                    self.moved = now;
                }
            }
            ElementKind::Button if v > 0.5 && !self.gears.iter().any(|g| g.1 == e) => self.pressed = Some(e),
            _ => {}
        }
    }

    /// The device went away: it ends here, and what is certain is kept, as
    /// when the player leaves.
    pub fn unplugged(&mut self) {
        if self.finished() {
            return;
        }
        self.stop();
        match &mut self.step {
            Step::Done(s) => s.unplugged = true,
            s => *s = Step::Failed(format!("{} was unplugged. Nothing was changed.", self.name)),
        }
    }

    /// Leave out the part asked for ("hands off" can't be).
    pub fn skip(&mut self, now: Instant) {
        match self.step {
            Step::HandsOff | Step::Done(_) | Step::Failed(_) => return,
            Step::WheelLeft | Step::WheelRight => self.wheel = None,
            // A lever with no gear 2 has no gear 3: the gears end here.
            Step::Gear(_) => {
                self.skipped.extend(self.part);
                self.skipped.append(&mut self.ahead);
                return self.close(now);
            }
            _ => {}
        }
        self.skipped.extend(self.part);
        self.advance(now);
    }

    fn enter(&mut self, step: Step, now: Instant) {
        self.step = step;
        (self.start, self.moved, self.pressed) = (now, now, None);
        for t in self.axes.values_mut() {
            (t.step_lo, t.step_hi) = (t.last, t.last);
        }
    }

    fn advance(&mut self, now: Instant) {
        if self.ahead.is_empty() {
            return self.close(now);
        }
        let part = self.ahead.remove(0);
        self.part = Some(part);
        self.enter(part.step(), now);
    }

    /// Nothing is left to ask for. Pedals are looked at once more with the
    /// feet off them.
    fn close(&mut self, now: Instant) {
        if self.travels.is_empty() {
            return self.finish();
        }
        (self.closing, self.begun, self.part) = (true, now, None);
        self.enter(Step::HandsOff, now);
    }

    /// The feet are off: done, or a pedal in doubt is asked for once more.
    fn closed(&mut self, now: Instant) {
        let doubt = |t: &(Found, Element, bool)| {
            let first = self.firsts.get(&t.1);
            !self.again.contains(&t.1) && first.is_some_and(|f| doubtful(*f, self.axes[&t.1].rest))
        };
        let (redo, kept): (Vec<_>, Vec<_>) = self.travels.iter().partition(|t| doubt(t));
        if redo.is_empty() {
            return self.finish();
        }
        self.travels = kept;
        self.again.extend(redo.iter().map(|t| t.1));
        self.ahead = redo.iter().map(|t| t.0.part()).collect();
        self.closing = false;
        self.advance(now);
    }

    /// The axis that went furthest in this step, of those that can answer it.
    fn furthest(&self) -> Option<(Element, f32)> {
        let wheel = self.wheel.map(|w| w.0);
        self.axes
            .iter()
            .map(|(e, t)| (*e, t.far()))
            .filter(|(e, d)| Some(*e) != wheel && !self.travels.iter().any(|t| t.1 == *e && t.2 == (*d > 0.0)))
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }

    /// The time passing; the step now.
    pub fn poll(&mut self, now: Instant) -> CalStep {
        let settled = now.saturating_duration_since(self.moved) >= SETTLED;
        let mut progress = 0.0;
        match self.step.clone() {
            Step::HandsOff => {
                let held = now.saturating_duration_since(self.start);
                if self.axes.values().any(|t| t.step_hi - t.step_lo > STILL)
                    && now.saturating_duration_since(self.begun) < HANDS_OFF_MOST
                {
                    self.enter(Step::HandsOff, now);
                } else if held >= HANDS_OFF && self.closing {
                    self.closed(now);
                } else if held >= HANDS_OFF {
                    for t in self.axes.values_mut() {
                        let spread = t.step_hi - t.step_lo;
                        t.rest = if spread > STILL { t.last } else { (t.step_hi + t.step_lo) / 2.0 };
                        t.noise = (spread * 2.0).clamp(NOISE.0, NOISE.1);
                        (t.lo, t.hi) = (t.last, t.last);
                    }
                    self.advance(now);
                } else {
                    progress = held.as_secs_f32() / HANDS_OFF.as_secs_f32();
                }
            }
            Step::WheelLeft => {
                if let Some((e, d)) = self.furthest() {
                    progress = d.abs();
                    if d.abs() >= MOVED && settled {
                        self.wheel = Some((e, d > 0.0));
                        self.enter(Step::WheelRight, now);
                    }
                }
            }
            Step::WheelRight => {
                if let Some((t, up)) = self.wheel.and_then(|(e, up)| Some((self.axes.get(&e)?, up))) {
                    let d = if up { t.rest - t.step_lo } else { t.step_hi - t.rest };
                    progress = d;
                    if d >= MOVED && settled {
                        self.wheel_done = true;
                        self.advance(now);
                    }
                }
            }
            Step::Pedal(_) | Step::Lever => {
                if let Some((e, d)) = self.furthest() {
                    progress = d.abs() / 2.0;
                    let t = self.axes[&e];
                    // Pressed, and let go again.
                    if d.abs() >= MOVED && (t.last - t.rest).abs() < d.abs() * 0.25 {
                        let found = if let Step::Pedal(r) = self.step { Found::Role(r) } else { Found::Lever };
                        self.travels.push((found, e, d > 0.0));
                        self.advance(now);
                    }
                }
            }
            Step::Gear(n) => {
                if let Some(b) = self.pressed.take() {
                    self.gears.push((n, b));
                    self.advance(now);
                }
            }
            Step::Done(_) | Step::Failed(_) => progress = 1.0,
            // (The wheel steps' own.)
            Step::Straight | Step::Middle | Step::Quarter | Step::Range | Step::Press(_) => {}
        }
        let answered = self.furthest().is_some_and(|f| f.1.abs() >= MOVED) && !matches!(self.step, Step::Gear(_));
        let most = if answered { IDLE * 2 } else { IDLE };
        let asking = |s: &Step| !matches!(s, Step::HandsOff | Step::Done(_) | Step::Failed(_));
        if asking(&self.step) && now.saturating_duration_since(self.moved) >= most {
            self.skip(now);
        }
        let left = most.saturating_sub(now.saturating_duration_since(self.moved));
        CalStep {
            prompt: self.prompt(),
            progress: progress.clamp(0.0, 1.0),
            skippable: asking(&self.step),
            time_left: asking(&self.step).then_some(left),
            shared_pedals: self.shared().is_some(),
            closing: self.closing,
            found: self.found(),
            skipped: self.skipped.clone(),
            step: self.step.clone(),
            next: false,
            back: false,
            say: None,
            turn: None,
        }
    }

    /// The parts found so far.
    fn found(&self) -> Vec<CalPart> {
        let wheel = self.wheel_done.then_some(CalPart::Wheel);
        let travels = self.travels.iter().map(|t| t.0.part());
        wheel.into_iter().chain(travels).chain(self.gears.iter().map(|g| CalPart::Gear(g.0))).collect()
    }

    /// End now and keep what is certain: a pedal in doubt, or not at its rest
    /// now, is not. None if nothing was found.
    pub fn leave(mut self) -> Option<Summary> {
        if !self.finished() {
            self.stop();
        }
        match self.step {
            Step::Done(s) => Some(s),
            _ => None,
        }
    }

    /// End here with what is certain.
    fn stop(&mut self) {
        let doubt = |t: &(Found, Element, bool)| {
            let first = self.firsts.get(&t.1);
            !self.again.contains(&t.1) && first.is_some_and(|f| doubtful(*f, self.axes[&t.1].rest))
        };
        let kept: Vec<_> = self.travels.iter().filter(|t| !doubt(t)).copied().collect();
        self.travels = kept;
        self.finish();
    }

    /// The axis two pedals share, if they do.
    fn shared(&self) -> Option<Element> {
        self.travels
            .iter()
            .enumerate()
            .find_map(|(i, a)| self.travels[i + 1..].iter().any(|b| b.1 == a.1 && b.2 != a.2).then_some(a.1))
    }

    fn finish(&mut self) {
        // A pedal that is not at its rest now, feet off, was held when "hands off" was
        // taken: which end is its rest is not known, so it is left out.
        // (One still easing back is nearer to its rest than to its end.)
        let astray =
            |t: &Track, up: bool| (t.last - t.rest).abs() > (if up { t.hi } else { t.lo } - t.rest).abs() / 2.0;
        let (held, kept) = self.travels.iter().partition(|t| astray(&self.axes[&t.1], t.2));
        self.travels = kept;
        let held: Vec<(Found, Element, bool)> = held;
        self.skipped.extend(held.iter().map(|t| t.0.part()));
        let mut s = Summary { skipped: self.skipped.clone(), ..Summary::default() };
        if let Some((e, left_up)) = self.wheel.filter(|_| self.wheel_done) {
            let t = self.axes[&e];
            s.axes.push((e, AxisCal::new(Range::Steer { min: t.lo, max: t.hi, centre: t.rest }, t.noise)));
            let part = if left_up { Part::Inverted } else { Part::Whole };
            s.found.push((Found::Role(RoleKind::Steer), e, part));
        }
        let shared = self.shared();
        for &(found, e, up) in &self.travels {
            let t = self.axes[&e];
            if shared == Some(e) {
                if !s.axes.iter().any(|a| a.0 == e) {
                    s.axes.push((e, AxisCal::new(Range::Shared { low: t.lo, high: t.hi, rest: t.rest }, t.noise)));
                }
                s.found.push((found, e, if up { Part::Upper } else { Part::Lower }));
            } else {
                let (rest, full) = (t.rest, if up { t.hi } else { t.lo });
                let range =
                    if found == Found::Lever { Range::Lever { rest, full } } else { Range::Pedal { rest, full } };
                s.axes.push((e, AxisCal::new(range, t.noise)));
                s.found.push((found, e, Part::Whole));
            }
        }
        s.shared_pedals = shared.is_some();
        s.found.extend(self.gears.iter().map(|&(n, b)| (Found::Role(RoleKind::Gear(n)), b, Part::Whole)));
        self.step = if s.found.is_empty() {
            Step::Failed(format!("Nothing moved on {}. Nothing was changed.", self.name))
        } else {
            Step::Done(s)
        };
    }

    fn prompt(&self) -> String {
        match &self.step {
            Step::HandsOff => format!("Take your hands and feet off {}", self.name),
            Step::WheelLeft => "Turn the wheel fully left and hold it".into(),
            Step::WheelRight => "Turn the wheel fully right and hold it".into(),
            Step::Pedal(RoleKind::Gas) => "Press the gas pedal to the floor, then let go".into(),
            Step::Pedal(_) => "Press the brake pedal to the floor, then let go".into(),
            Step::Lever => "Pull the handbrake all the way, then let go".into(),
            Step::Gear(n) => format!("Put the lever in gear {n}"),
            Step::Straight | Step::Middle | Step::Quarter | Step::Range | Step::Press(_) => String::new(),
            Step::Done(_) => format!("{} is calibrated", self.name),
            Step::Failed(why) => why.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: fn(u16) -> Element = Element::axis;
    const B: fn(u16) -> Element = Element::button;

    /// A calibration and its clock.
    struct Rig {
        c: Calibration,
        now: Instant,
    }

    impl Rig {
        fn new(values: &[(u16, f32)]) -> Rig {
            let now = Instant::now();
            Rig { c: Calibration::new("Test Wheel", now, values.iter().map(|&(n, v)| (A(n), v)), &[]), now }
        }
        /// Let `ms` pass, polled every 10 ms.
        fn wait(&mut self, ms: u64) -> CalStep {
            for _ in 0..ms / 10 {
                self.now += Duration::from_millis(10);
                self.c.poll(self.now);
            }
            self.c.poll(self.now)
        }
        /// Move an axis there over 200 ms.
        fn go(&mut self, n: u16, from: f32, to: f32) {
            for i in 1..=20 {
                self.now += Duration::from_millis(10);
                self.c.event(A(n), from + (to - from) * i as f32 / 20.0, self.now);
                self.c.poll(self.now);
            }
        }
        fn step(&mut self) -> Step {
            self.c.poll(self.now).step
        }
        fn done(&mut self) -> Summary {
            self.wait(1_100);
            match self.step() {
                Step::Done(s) => s,
                s => panic!("{s:?}"),
            }
        }
        fn wheel(&mut self, n: u16, left: f32) {
            assert_eq!(self.step(), Step::WheelLeft);
            self.go(n, 0.0, left);
            self.wait(800);
            assert_eq!(self.step(), Step::WheelRight);
            self.go(n, left, -left);
            self.wait(800);
            assert_eq!(self.step(), Step::Pedal(RoleKind::Gas));
            self.go(n, -left, 0.0);
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.011
    }

    /// A wheel with its pedals on its base, one resting at each end, and a
    /// gear lever: everything found, each pedal 0 at rest and 1 pressed.
    #[test]
    fn pedals_resting_at_either_end() {
        let mut r = Rig::new(&[(0, 0.0), (2, -0.99), (5, 0.999)]);
        r.wait(1000);
        r.wheel(0, -0.98);
        r.go(5, 0.999, -0.95);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Gas), "not until it is let go");
        r.go(5, -0.95, 0.999);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Brake));
        r.go(2, -0.99, 0.9);
        r.go(2, 0.9, -0.99);
        assert_eq!(r.step(), Step::Lever);
        r.wait(15_100);
        for g in 1..=4 {
            assert_eq!(r.step(), Step::Gear(g));
            r.c.event(B(20 + g as u16), 1.0, r.now);
            r.wait(10);
            r.c.event(B(20 + g as u16), 0.0, r.now);
        }
        let s = r.done();
        assert!(!s.shared_pedals);
        let cal = |n: u16| s.axes.iter().find(|a| a.0 == A(n)).unwrap().1;
        for (n, rest, full) in [(5, 0.999, -0.95), (2, -0.99, 0.9)] {
            assert_eq!(cal(n).read(Part::Whole, rest), 0.0);
            assert_eq!(cal(n).read(Part::Whole, full), 1.0);
            assert!((0.4..0.6).contains(&cal(n).read(Part::Whole, (rest + full) / 2.0)));
        }
        assert_eq!(s.found[0], (Found::Role(RoleKind::Steer), A(0), Part::Whole));
        assert_eq!(s.found[1], (Found::Role(RoleKind::Gas), A(5), Part::Whole));
        assert_eq!(s.found[2], (Found::Role(RoleKind::Brake), A(2), Part::Whole));
        assert_eq!(s.found[6], (Found::Role(RoleKind::Gear(4)), B(24), Part::Whole));
        assert!(s.axes.iter().all(|a| !a.1.provisional));
    }

    #[test]
    fn two_pedals_on_one_axis_are_two_halves() {
        let mut r = Rig::new(&[(0, 0.0), (1, 0.02)]);
        r.wait(1000);
        r.wheel(0, 0.97);
        r.go(1, 0.02, 1.0);
        r.go(1, 1.0, 0.02);
        r.go(1, 0.02, -0.96);
        r.go(1, -0.96, 0.02);
        assert!(r.c.poll(r.now).shared_pedals);
        r.c.skip(r.now);
        r.c.skip(r.now);
        let s = r.done();
        assert_eq!(s.found[0].2, Part::Inverted, "left raised the value: the axis runs backwards");
        assert_eq!(s.found[1], (Found::Role(RoleKind::Gas), A(1), Part::Upper));
        assert_eq!(s.found[2], (Found::Role(RoleKind::Brake), A(1), Part::Lower));
        let c = s.axes.iter().find(|a| a.0 == A(1)).unwrap().1;
        for (raw, gas, brake) in [(0.02, 0.0, 0.0), (1.0, 1.0, 0.0), (-0.96, 0.0, 1.0)] {
            assert_eq!((c.read(Part::Upper, raw), c.read(Part::Lower, raw)), (gas, brake), "{raw}");
        }
    }

    /// A pedal set with no wheel, whose axes have sent nothing yet: the wheel
    /// is passed over and the first values are the rests.
    #[test]
    fn a_pedal_set_alone_with_no_values_yet() {
        let mut r = Rig::new(&[]);
        r.wait(1000);
        r.c.skip(r.now);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Gas), "no wheel: no right turn asked for");
        r.go(1, -1.0, 0.8);
        r.go(1, 0.8, -1.0);
        r.wait(15_100);
        r.wait(15_100);
        r.wait(15_100);
        let s = r.done();
        assert_eq!(s.found, [(Found::Role(RoleKind::Gas), A(1), Part::Whole)]);
        assert!(s.axes[0].1.read(Part::Whole, 0.8) == 1.0 && s.axes[0].1.read(Part::Whole, -0.99) < 0.06);
    }

    #[test]
    fn a_step_waits_counts_down_and_what_is_skipped_is_listed() {
        let mut r = Rig::new(&[(0, 0.0), (1, -1.0)]);
        assert_eq!(r.c.poll(r.now).time_left, None, "hands off is not skipped");
        r.wait(1000);
        r.wheel(0, -0.98);
        r.go(1, -1.0, 0.9);
        r.go(1, 0.9, -1.0);
        assert_eq!(r.wait(0).step, Step::Pedal(RoleKind::Brake));
        let s = r.wait(10_000);
        assert_eq!(s.step, Step::Pedal(RoleKind::Brake), "still reading the prompt");
        assert!((4.9..=5.1).contains(&s.time_left.unwrap().as_secs_f32()), "{s:?}");
        assert_eq!(r.wait(5_100).step, Step::Lever);
        r.c.skip(r.now);
        r.c.event(B(1), 1.0, r.now);
        r.wait(10);
        assert_eq!(r.step(), Step::Gear(2));
        r.c.skip(r.now);
        let s = r.done();
        let want =
            [CalPart::Pedal(RoleKind::Brake), CalPart::Lever, CalPart::Gear(2), CalPart::Gear(3), CalPart::Gear(4)];
        assert_eq!(s.skipped, want);
        assert_eq!(s.skipped[0].label(), "Brake");
        assert_eq!(s.found.len(), 3, "the wheel, the gas and gear 1 are kept");
    }

    /// A foot on the gas through "hands off": reversed, it would be full gas
    /// with nobody on it.
    #[test]
    fn a_pedal_held_at_the_start_is_left_out() {
        let mut r = Rig::new(&[(0, 0.0), (1, 1.0), (2, -1.0)]);
        r.wait(1000);
        r.go(0, 0.0, -0.98);
        r.wait(800);
        r.go(1, 1.0, -1.0);
        r.go(0, -0.98, 0.98);
        r.wait(800);
        r.go(0, 0.98, 0.0);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Gas));
        r.go(1, -1.0, 1.0);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Brake));
        r.go(1, 1.0, -1.0);
        r.go(2, -1.0, 1.0);
        r.go(2, 1.0, -1.0);
        for _ in 0..2 {
            r.wait(10);
            r.c.skip(r.now);
        }
        let s = r.done();
        assert!(s.skipped.contains(&CalPart::Pedal(RoleKind::Gas)), "{s:?}");
        assert!(!s.axes.iter().any(|a| a.0 == A(1)));
    }

    /// The last part asked for ends the calibration, so its foot has to come
    /// off once more: held from the start, the brake would be stored reversed.
    #[test]
    fn a_last_pedal_held_from_the_start_is_left_out() {
        for let_go in [true, false] {
            let now = Instant::now();
            let c = Calibration::new("Pedals", now, [(A(1), -1.0), (A(2), 1.0)], &[CalPart::Pedal(RoleKind::Brake)]);
            let mut r = Rig { c: c.firsts([(A(1), -1.0), (A(2), -1.0)].into()), now };
            r.wait(1000);
            r.go(1, -1.0, 1.0);
            r.go(1, 1.0, -1.0);
            assert_eq!(r.step(), Step::Pedal(RoleKind::Brake));
            r.go(2, 1.0, -1.0);
            r.go(2, -1.0, 1.0);
            assert_eq!(r.step(), Step::HandsOff, "not done yet");
            if !let_go {
                // Still held: it was at the other end when plugged in, so it is asked for again.
                r.wait(1_100);
                assert_eq!(r.step(), Step::Pedal(RoleKind::Brake));
                r.go(2, 1.0, -1.0);
                r.go(2, -1.0, 1.0);
                assert_eq!(r.step(), Step::HandsOff);
            }
            r.go(2, 1.0, -1.0);
            r.wait(1_100);
            if r.step() == Step::Pedal(RoleKind::Brake) {
                r.go(2, -1.0, 1.0);
                r.go(2, 1.0, -1.0);
                r.wait(15_100);
            }
            let s = r.done();
            assert_eq!(s.skipped, [CalPart::Pedal(RoleKind::Brake)]);
            assert_eq!(s.axes.iter().map(|a| a.0).collect::<Vec<_>>(), [A(1)]);
        }
    }

    /// Asked again for the brake alone: both pedals, and nothing else.
    #[test]
    fn a_part_can_be_asked_for_again() {
        let now = Instant::now();
        let c = Calibration::new("Test Wheel", now, [(A(1), 0.0)], &[CalPart::Pedal(RoleKind::Brake)]);
        let mut r = Rig { c, now };
        r.wait(1000);
        assert_eq!(r.step(), Step::Pedal(RoleKind::Gas));
        for to in [1.0, -1.0] {
            r.go(1, 0.0, to);
            r.go(1, to, 0.0);
        }
        let s = r.done();
        assert!(s.shared_pedals && s.skipped.is_empty() && s.found.len() == 2);
    }

    #[test]
    fn noise_at_rest_is_measured_and_hands_on_starts_again() {
        let mut r = Rig::new(&[(0, 0.0), (1, -1.0)]);
        r.go(0, 0.0, 0.5);
        r.wait(700);
        assert_eq!(r.step(), Step::HandsOff, "it moved: a whole still second is wanted");
        for i in 0..60 {
            r.now += Duration::from_millis(10);
            r.c.event(A(1), if i % 2 == 0 { -1.0 } else { -0.99 }, r.now);
            r.c.poll(r.now);
        }
        r.wait(1000);
        assert_eq!(r.step(), Step::WheelLeft);
        let t = r.c.axes[&A(1)];
        assert!(close(t.noise, 0.02) && t.noise > 0.0, "{t:?}");
        assert!(close(t.rest, -0.995));
    }

    #[test]
    fn unplugging_ends_it_and_names_the_device() {
        let mut r = Rig::new(&[(0, 0.0)]);
        r.wait(1000);
        r.c.unplugged();
        let Step::Failed(why) = r.step() else { panic!() };
        assert!(why.contains("Test Wheel") && r.c.finished());
        r.go(0, 0.0, 1.0);
        r.c.skip(r.now);
        assert!(matches!(r.wait(20_000).step, Step::Failed(_)), "and it stays ended");
    }

    #[test]
    fn nothing_moved_ends_by_itself_and_keeps_nothing() {
        let mut r = Rig::new(&[(0, 0.3), (1, -1.0)]);
        assert!(matches!(r.wait(120_000).step, Step::Failed(_)));
    }

    #[test]
    fn a_wheel_reads_from_its_own_centre_and_ends() {
        let c = AxisCal::new(Range::Steer { min: -0.8, max: 1.0, centre: 0.1 }, 0.01);
        assert_eq!((c.read(Part::Whole, -0.8), c.read(Part::Whole, 1.0)), (-1.0, 1.0));
        assert_eq!((c.read(Part::Whole, 0.1), c.read(Part::Whole, 0.105)), (0.0, 0.0));
        assert_eq!(c.read(Part::Inverted, 1.0), -1.0);
        // No step at the noise's edge, and never backwards.
        let mut last = -1.0;
        for i in 0..=1800 {
            let v = c.read(Part::Whole, -0.8 + i as f32 / 1000.0);
            assert!(v >= last && v - last < 0.01, "{i}");
            last = v;
        }
    }

    #[test]
    fn calibrations_are_kept_as_text() {
        for s in [
            "steer min=-1.000 max=0.990 centre=0.010 noise=0.0040",
            "pedal rest=0.999 full=-0.950 noise=0.0060",
            "lever rest=1.000 full=-0.880 noise=0.0120 provisional",
            "shared low=-1.000 high=1.000 rest=0.020 noise=0.0020",
        ] {
            assert_eq!(AxisCal::parse(s).unwrap_or_else(|| panic!("{s}")).text(), s);
        }
        for s in [
            "",
            "steer",
            "wheel rest=0 full=1",
            "pedal rest=1 full=1",
            "pedal rest=NaN full=1",
            "pedal rest=inf full=1",
            "pedal rest=0 full=9",
            "steer min=1 max=-1 centre=0",
            "pedal rest=0 full=1 noise=-0.1",
            "pedal rest=0 full",
        ] {
            assert_eq!(AxisCal::parse(s), None, "{s}");
        }
    }
}
