//! What the set-up says while it runs on the wheel steps
//! ([`crate::joy::wheel_steps`]): the words, the buttons and the check at the
//! end. [`super::setup`] runs it.

use super::setup::Setup;
use super::{devices, Outcome, View};
use crate::joy::cal::{CalPart, CalStep, Step, Summary};
use crate::joy::range::{near_cabinet, From, CABINET};
use crate::joy::RoleRef;
use crate::kit::spec::{Entry, Group, Meter, Meters, Row, StepBlock};
use romset::bindings::joy::DeviceKey;
use romset::bindings::Slot;
use romset::controls::RoleKind as K;
use romset::Cabinet;

/// The choices for a wheel that turns further than the cabinets', and the way
/// back to the range from the check.
pub const MIDDLE: &str = "Use the middle 270";
pub const SET_IT: &str = "Set to 270, measure again";
pub const MEASURE: &str = "Measure again";

/// The row that measures the range alone.
pub const RANGE_ROW: &str = "measure-range";

/// "900°, measured".
pub fn range_text(v: &View, key: DeviceKey) -> String {
    match v.joy.range_of(key) {
        None => "Not measured".into(),
        Some((t, From::Driver)) => format!("{t}°, from its driver"),
        Some((t, From::Measured)) => format!("{t}°, measured"),
        Some((t, From::Typed)) => format!("{t}°, not measured"),
    }
}

/// The link to the range's own step.
pub fn range_link(v: &View, key: DeviceKey) -> Row {
    let sure = v.joy.range_of(key).is_some_and(|r| r.1 != From::Typed);
    let name = if sure { "Feels wrong? Measure again" } else { "Measure the turning range" };
    Row::link(RANGE_ROW, name, &range_text(v, key)).help(
        "How far the wheel turns: one quarter turn shows it. Do it again after changing it in the wheel's software. \
         Past the car's full lock the wheel turns on: nothing stops it there.",
    )
}

/// The same on the check page, whose rows can't be chosen: its button
/// ([`MEASURE`]) does.
pub fn range_rows(v: &View, key: DeviceKey) -> Option<StepBlock> {
    super::tune::steering_on(v, key)?;
    let lock = v.settings.wheel.lock;
    let past = v.joy.range_of(key).is_some_and(|r| r.0 > lock && !near_cabinet(r.0));
    let on = if past { format!(" · turns on past {lock}°") } else { String::new() };
    let row = Row::info("range", "Turning range", &(range_text(v, key) + &on));
    Some(StepBlock::Rows(Group::new("The wheel", vec![Entry::Row(row)])))
}

/// "Use the middle 270": the car's full lock is there, if it was set
/// elsewhere.
pub fn cabinet_lock(v: &mut View) -> Vec<Outcome> {
    if v.settings.wheel.lock == CABINET {
        return Vec::new();
    }
    v.settings.wheel.lock = CABINET;
    vec![Outcome::Keep(vec!["steer_lock"])]
}

/// The steps are for a car's wheel and pedals. (A handlebar leans and has
/// levers; gears alone have nothing to measure.)
pub fn guides(kind: Option<Cabinet>, parts: &[CalPart]) -> bool {
    kind == Some(Cabinet::Driving) && parts.iter().any(|p| matches!(p, CalPart::Wheel | CalPart::Pedal(_)))
}

/// The buttons asked for after the pedals, where the game has them and
/// nothing on a wheel does them yet.
pub fn buttons(v: &View) -> Vec<CalPart> {
    let rows = v.joy.bindings(v.b);
    let unset = |k: &K| rows.iter().any(|r| r.in_game && r.role == RoleRef::Role(*k) && r.named.tokens.is_empty());
    [K::Start, K::Coin, K::NextView, K::ShiftUp, K::ShiftDown].into_iter().filter(unset).map(CalPart::Button).collect()
}

/// What the check at the end still waits to see.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tried {
    left: bool,
    right: bool,
    gas: Press,
    brake: Press,
}

/// A pedal is tried once it was seen both let go and pressed: one measured
/// the wrong way round is pressed while nobody touches it.
#[derive(Clone, Copy, Debug, Default)]
struct Press {
    up: bool,
    down: bool,
}

impl Press {
    fn look(&mut self, v: f32) {
        (self.up, self.down) = (self.up || v < 0.1, self.down || v > SEEN);
    }
    fn tried(self) -> bool {
        self.up && self.down
    }
}

/// How far to turn or press for the check to have seen it.
const SEEN: f32 = 0.5;

/// What the game gets of the device's wheel and pedals.
fn gets(v: &View, key: DeviceKey) -> Vec<(K, String, f32)> {
    let one = |(token, role, label): (_, RoleRef, String)| {
        let k = role.role().map(|r| r.1).filter(|k| matches!(k, K::Steer | K::Gas | K::Brake))?;
        let Some(Slot::Axis(i)) = crate::joy::Joy::slot(v.b, role) else { return None };
        let how = v.b.controls().axis_use(i);
        Some((k, label, v.joy.axis(&token, how, v.settings.wheel, v.settings.tuning)))
    };
    devices::uses(v.joy, v.b).into_iter().filter(|u| u.0.device == key).filter_map(one).collect()
}

/// The meters of the check, beside the raw ones.
pub fn game_meters(v: &View, key: DeviceKey) -> StepBlock {
    let meter = |(k, label, value): (K, String, f32)| {
        let centred = k == K::Steer;
        let n = value * 100.0;
        let reading = if centred { format!("{n:+.0}%") } else { format!("{n:.0}%") };
        Meter { label, value, centred, reading, watched: false }
    };
    let meters = gets(v, key).into_iter().map(meter).collect();
    StepBlock::Meters(Meters { title: "What the game gets".into(), meters })
}

impl Tried {
    pub fn look(&mut self, v: &View, key: DeviceKey) {
        for (k, _, value) in gets(v, key) {
            match k {
                K::Steer => (self.left, self.right) = (self.left || value < -SEEN, self.right || value > SEEN),
                K::Gas => self.gas.look(value),
                _ => self.brake.look(value),
            }
        }
    }

    /// "Still to try: right, brake."
    pub fn note(&self, v: &View, key: DeviceKey) -> String {
        let has = |k: K| gets(v, key).iter().any(|g| g.0 == k);
        let (steers, gas, brake) = (has(K::Steer), has(K::Gas), has(K::Brake));
        let left = [
            ("left", steers && !self.left),
            ("right", steers && !self.right),
            ("gas", gas && !self.gas.tried()),
            ("brake", brake && !self.brake.tried()),
        ];
        let left: Vec<&str> = left.into_iter().filter(|l| l.1).map(|l| l.0).collect();
        let held = gets(v, key).into_iter().find(|g| g.0 != K::Steer && g.2 > SEEN);
        if let Some((_, label, _)) = held.filter(|_| !left.is_empty()) {
            return format!("{label} reads pressed. If your foot is off it, choose Change something.");
        }
        if left.is_empty() {
            "All of it arrives. If a bar moves the wrong way, choose Change something.".into()
        } else {
            format!("Still to try: {}.", left.join(", "))
        }
    }
}

/// The names of the steps, and which it is at.
pub fn place(s: &Setup) -> (Vec<&'static str>, usize) {
    let step = s.step.as_ref().map(|s| &s.step);
    if s.parts.is_empty() {
        return (vec!["Range"], 0);
    }
    let wheel = s.parts.contains(&CalPart::Wheel);
    let mut names = Vec::new();
    let mut at = 0;
    let mut add = |name, on: bool, now: bool| {
        if on {
            names.push(name);
            if now {
                at = names.len() - 1;
            }
        }
    };
    let ends = |s: &Step| matches!(s, Step::WheelLeft | Step::WheelRight | Step::Middle);
    let press = |p: &CalPart| matches!(p, CalPart::Gear(_) | CalPart::Button(_));
    add("Straight", wheel, matches!(step, Some(Step::Straight)));
    add("Both ends", wheel, step.is_some_and(ends));
    add("Range", wheel && !s.quick, matches!(step, Some(Step::Quarter | Step::Range)));
    let pedals = s.parts.iter().any(|p| matches!(p, CalPart::Pedal(_)));
    add("Pedals", pedals, matches!(step, Some(Step::Pedal(_))));
    add("Buttons", s.parts.iter().any(press), matches!(step, Some(Step::Gear(_) | Step::Press(_))));
    if s.checking() {
        at = names.len().saturating_sub(1);
    }
    (names, at)
}

/// The step's buttons. Where Next ends the step there is no room for "Stop
/// here": Back goes a step back, and out at the first.
pub fn step_buttons(step: Option<&CalStep>) -> Vec<&'static str> {
    match step.map(|s| (&s.step, s.next)) {
        None | Some((Step::Straight, _)) => vec!["Next", "Stop here"],
        Some((Step::Range, _)) => vec![MIDDLE, SET_IT],
        Some((_, true)) => vec!["Next", "Skip this", "Start again"],
        Some(_) => vec!["Skip this", "Start again", "Stop here"],
    }
}

/// What to do now, and a line on it.
pub fn prompt(s: &Setup, label: impl Fn(&CalPart) -> String) -> (String, String) {
    let (what, lead) = match s.step.as_ref().map_or(&Step::Straight, |s| &s.step) {
        Step::Straight if s.listed => (
            "Hold the wheel straight, feet off the pedals".into(),
            "Then Next, by key, mouse or gamepad: the wheel's own buttons don't press it.",
        ),
        Step::Straight => (
            "Hold the wheel straight, feet off the pedals".into(),
            "Then Next, by key, mouse or gamepad: reModel learns the wheel from what you do.",
        ),
        Step::WheelLeft => {
            ("Turn the wheel all the way left".into(), "Then all the way right, and back to the middle.")
        }
        Step::WheelRight => ("Now all the way right".into(), "Then back to the middle."),
        Step::Middle => ("Back to the middle, then Next".into(), "Straight, as on a straight road."),
        Step::Range => {
            let turn = s.step.as_ref().and_then(|s| s.turn).unwrap_or_default();
            return (
                format!("Your wheel turns about {turn} degrees"),
                "Use the middle 270: past the car's limit the wheel turns on. Or set it to 270 in its own software \
                 (Linux: Oversteer) and measure again. The cabinets turned about 270, we think."
                    .into(),
            );
        }
        Step::Quarter if s.step.as_ref().is_some_and(|s| s.back) && s.set_it => (
            "Set the wheel to 270, a quarter turn left, Next".into(),
            "Set it in the wheel's software, or Oversteer on Linux. Then turn it 90 degrees left and hold it.",
        ),
        Step::Quarter => (
            "Turn it a quarter turn left, hold it, then Next".into(),
            "90 degrees: what was at the top points left. It measures how far your wheel turns.",
        ),
        Step::Pedal(k) => {
            let what = label(&CalPart::Pedal(*k)).to_lowercase();
            let lead = if s.steers() && !s.again {
                "One press. Pedals with their own plug are set up after this: skip this."
            } else {
                "One press. It is found by what moves."
            };
            (format!("Press the {what} all the way, let go, then Next"), lead)
        }
        Step::Gear(n) => (format!("Put the lever in gear {n}"), "If your lever has no such gear, skip this."),
        Step::Press(k) => {
            let what = label(&CalPart::Button(*k));
            (format!("Press the button for: {what}"), "Any button or paddle of the wheel. Skip what you don't want.")
        }
        _ => (String::new(), ""),
    };
    (what, lead.into())
}

/// The rows of what was found: the range too.
pub fn range_row(s: &Setup) -> Option<Entry> {
    if s.quick || !(s.steers() || s.parts.is_empty()) {
        return None;
    }
    let step = s.step.as_ref()?;
    let value = match (step.turn, &step.step) {
        (Some(t), Step::Quarter) => format!("{t}° if this is a quarter"),
        (Some(t), _) => format!("about {t}°"),
        (None, Step::Quarter) => "waiting".into(),
        _ => String::new(),
    };
    Some(Entry::Row(Row::info("found-range", "Turning range", &value)))
}

/// This wheel can have force on this system.
fn has_force(usb: Option<(u16, u16)>) -> bool {
    crate::wheel_force::supported() && crate::wheel_force::classify(usb).is_ok()
}

/// What the last screen says of what was set.
pub fn ended(s: &Setup, found: &Summary, v: &View) -> Vec<String> {
    let mut lead = Vec::new();
    if found.shared_pedals {
        lead.push(
            "Your two pedals arrive as one control. It works, but pressing both cancels out: look for \"combined \
             pedals\" in your wheel's software."
                .to_string(),
        );
    }
    // (Only where there is a force to speak of.)
    let steers = found.found.iter().any(|f| f.0 == crate::joy::cal::Found::Role(K::Steer));
    let device = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == s.key);
    if steers && device.is_some_and(|d| has_force(d.usb)) {
        let sure = v.joy.range_of(s.key).is_some_and(|r| r.1 != From::Typed);
        let why = match (sure, super::tune::steering_on(v, s.key).is_some_and(|t| v.joy.wheel_pass(&t).tested)) {
            (true, true) => None,
            (true, false) => Some("it passes its own test"),
            (false, false) => Some("the turning range is measured (Set up fully) and it passes its test"),
            (false, true) => Some("the turning range is measured (Set up fully). Its test is kept"),
        };
        lead.extend(why.map(|w| format!("Wheel force stays off until {w}.")));
    }
    lead
}

#[cfg(test)]
mod tests;
