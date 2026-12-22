//! Setting a device up step by step, on Joy's calibration: hands off, then
//! each part asked for by what moves.

use super::{devices, save, toast, Controls, Outcome, View};
use crate::joy::cal::{CalPart, CalStep, Found, Step, Summary};
use crate::joy::{ClassSel, RoleRef, Scope, Target};
use crate::kit::spec::{Entry, Group, Meters, Row, StepBack, StepBlock, Steps};
use romset::bindings::joy::{DeviceKey, Element, ElementKind};
use romset::controls::RoleKind as K;
use romset::Cabinet;
use std::collections::BTreeMap;

/// What is measured, by the game's kind of cabinet. (Other kinds have nothing
/// but buttons: those are set row by row.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// A wheel or handlebar, its pedals and its gears.
    Wheel,
    /// A stick: one way, then the other.
    Stick,
}

pub fn steers(kind: Option<Cabinet>) -> bool {
    Task::of(kind) == Some(Task::Wheel)
}

impl Task {
    pub fn of(kind: Option<Cabinet>) -> Option<Task> {
        match kind? {
            Cabinet::Driving | Cabinet::Handlebar => Some(Task::Wheel),
            Cabinet::FlightStick => Some(Task::Stick),
            _ => None,
        }
    }
}

/// How it ended.
enum End {
    Kept,
    /// Measured, and not bound: it is not known which of two this is.
    Which(Summary, String),
    Failed(String),
}

pub struct Setup {
    pub key: DeviceKey,
    name: String,
    task: Task,
    parts: Vec<CalPart>,
    /// The stick's second way.
    second: bool,
    /// The axis of the stick's first way.
    first: Option<Element>,
    step: Option<CalStep>,
    /// Where the axes were at rest.
    rest: BTreeMap<Element, f32>,
    /// Passed over by the player, not because nothing moved.
    by_hand: Vec<CalPart>,
    end: Option<End>,
}

/// The parts of `b`'s game to ask a device for. `again`: all of them, though
/// some are done.
fn wanted(key: DeviceKey, again: bool, v: &View) -> Vec<CalPart> {
    let rows: Vec<_> = v.joy.bindings(v.b).into_iter().filter(|r| r.in_game).collect();
    let live = v.joy.live(key);
    let measured = |t: &String| {
        let t = romset::bindings::joy::JoyToken::parse(t)?;
        let l = live.iter().find(|l| t.device == key && l.element == t.element)?;
        Some(l.cal.is_some_and(|c| !c.provisional))
    };
    // Done: by this device and measured, or another device's.
    let done = |k: K| {
        let row = rows.iter().find(|r| r.role == RoleRef::Role(k));
        row.is_some_and(|r| !r.named.tokens.is_empty() && r.named.tokens.iter().all(|t| measured(t) != Some(false)))
    };
    let has = |k: K| rows.iter().any(|r| r.role == RoleRef::Role(k));
    let buttons = live.iter().any(|l| l.element.kind == ElementKind::Button);
    let part = |p: &CalPart| match p {
        CalPart::Wheel => Some(K::Steer),
        CalPart::Pedal(k) => Some(*k),
        CalPart::Gear(n) => buttons.then_some(K::Gear(*n)),
        // No game has one.
        CalPart::Lever => None,
    };
    let all = CalPart::ALL.into_iter().filter(|p| part(p).is_some_and(has));
    let open: Vec<CalPart> = all.clone().filter(|p| part(p).is_some_and(|k| !done(k))).collect();
    if again || open.is_empty() {
        return all.collect();
    }
    // One pedal is asked for with the other: they may share an axis.
    let pedal = |p: &CalPart| matches!(p, CalPart::Pedal(_));
    let pedals = open.iter().any(pedal);
    all.filter(|p| open.contains(p) || pedals && pedal(p)).collect()
}

fn words(parts: &[CalPart]) -> String {
    let names: Vec<String> = parts.iter().map(|p| p.label()).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

impl Controls {
    pub(super) fn start_setup(&mut self, key: DeviceKey, again: bool, v: &mut View) -> Vec<Outcome> {
        self.quiet(v.joy);
        let Some(task) = Task::of(v.b.kind()) else {
            let row = Controls::first_row(v).map(Outcome::Focus);
            let say = toast("device", "Set each row", "select it, then press what should do it");
            return row.into_iter().chain([say]).collect();
        };
        let parts = match task {
            Task::Wheel => wanted(key, again, v),
            Task::Stick => vec![CalPart::Wheel],
        };
        self.begin(key, task, parts, v)
    }

    fn begin(&mut self, key: DeviceKey, task: Task, parts: Vec<CalPart>, v: &mut View) -> Vec<Outcome> {
        let name = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == key).map(|d| d.name).unwrap_or_default();
        if let Err(e) = v.joy.calibrate_start(key, &parts, v.now) {
            return vec![toast("device", "Failed:", e.to_string())];
        }
        self.setup = Some(Setup {
            key,
            name,
            task,
            parts,
            second: false,
            first: None,
            step: None,
            rest: BTreeMap::new(),
            by_hand: Vec::new(),
            end: None,
        });
        Vec::new()
    }

    pub(super) fn poll_setup(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(s) = self.setup.as_mut().filter(|s| s.end.is_none()) else { return Vec::new() };
        let Some(step) = v.joy.calibrate_poll(v.now) else {
            s.end = Some(End::Failed("It was stopped. Nothing more was changed.".into()));
            return Vec::new();
        };
        if step.step == Step::HandsOff && !step.closing {
            s.rest = v.joy.live(s.key).into_iter().filter_map(|l| Some((l.element, l.raw?))).collect();
        }
        let now = step.step.clone();
        // (Where it failed is the step it was at.)
        if !matches!(now, Step::Failed(_)) {
            s.step = Some(step);
        }
        match now {
            Step::Failed(why) => {
                s.end = Some(End::Failed(why));
                Vec::new()
            }
            Step::Done(found) => s.done(found, v),
            _ => Vec::new(),
        }
    }

    /// The step's buttons, as [`Setup::buttons`] names them.
    pub(super) fn setup_button(&mut self, i: usize, v: &mut View) -> Vec<Outcome> {
        let Some(s) = &mut self.setup else { return Vec::new() };
        let key = s.key;
        match (s.buttons().get(i).copied(), s.end.take()) {
            (Some("Skip this"), _) => {
                if let Some(p) = s.asked() {
                    // (The gears end with the one passed over.)
                    s.by_hand.push(p);
                }
                v.joy.calibrate_skip(v.now);
                Vec::new()
            }
            (Some("Keep this order"), Some(End::Which(found, _))) => {
                v.joy.who_cancel(key.model);
                s.done(found, v)
            }
            (Some("Start again"), _) => {
                let (task, parts) = (s.task, s.parts.clone());
                self.setup = None;
                v.joy.calibrate_cancel();
                self.begin(key, task, parts, v)
            }
            (Some("Stop here"), end) => {
                s.end = end;
                self.leave_setup(v)
            }
            _ => {
                self.setup = None;
                vec![Outcome::Focus(self.back_to(key, v))]
            }
        }
    }

    /// Where focus goes after a set-up: the device's card if it still has
    /// one in the list, else its Calibrate row.
    fn back_to(&self, key: DeviceKey, v: &View) -> String {
        let id = devices::id(key);
        let cards = devices::cards(v.joy, v.b);
        let listed = cards.iter().any(|c| c.key == key && !c.info.state.buttons().is_empty());
        if listed {
            id
        } else {
            format!("calibrate-{id}")
        }
    }

    /// Back: what was found is kept, and the rest can be done another time.
    pub(super) fn leave_setup(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(mut s) = self.setup.take() else { return Vec::new() };
        let mut out = Vec::new();
        if s.end.is_none() {
            if let Some((_, found)) = v.joy.calibrate_leave() {
                let parts: Vec<CalPart> = found.found.iter().filter_map(|f| part_of(f.0)).collect();
                out = s.done(found, v);
                match &s.end {
                    Some(End::Kept) => {
                        let what = if s.task == Task::Stick { "Left and right".into() } else { words(&parts) };
                        out.push(toast("setup", "Kept", format!("{what}. Set up the rest any time")));
                    }
                    Some(End::Which(_, why) | End::Failed(why)) => {
                        out.push(toast("setup", "Failed:", why.clone()));
                    }
                    None => v.joy.calibrate_cancel(),
                }
            }
        }
        out.push(Outcome::Focus(self.back_to(s.key, v)));
        out
    }
}

fn part_of(f: Found) -> Option<CalPart> {
    Some(match f {
        Found::Role(K::Steer | K::StickX | K::StickY) => CalPart::Wheel,
        Found::Role(K::Gear(n)) => CalPart::Gear(n),
        Found::Role(k) => CalPart::Pedal(k),
        Found::Lever => CalPart::Lever,
    })
}

impl Setup {
    /// The part asked for now.
    fn asked(&self) -> Option<CalPart> {
        match self.step.as_ref()?.step {
            Step::WheelLeft | Step::WheelRight => Some(CalPart::Wheel),
            Step::Pedal(k) => Some(CalPart::Pedal(k)),
            Step::Lever => Some(CalPart::Lever),
            Step::Gear(n) => Some(CalPart::Gear(n)),
            Step::HandsOff | Step::Done(_) | Step::Failed(_) => None,
        }
    }

    /// Everything asked for was measured: set it for every game of the kind.
    fn done(&mut self, mut found: Summary, v: &mut View) -> Vec<Outcome> {
        if self.task == Task::Stick {
            let axis = found.found.first().map(|f| f.1);
            if self.second && axis == self.first {
                self.end = Some(End::Failed("Both ways moved the same axis. Only left and right is set.".into()));
                return Vec::new();
            }
            // The calibration knows a wheel; a stick's two ways are one each.
            for f in &mut found.found {
                f.0 = Found::Role(if self.second { K::StickY } else { K::StickX });
            }
        }
        if let Err(e) = v.joy.bind_found(self.key, &found, v.b) {
            self.end = Some(match v.joy.order_open(self.key.model, v.b) {
                Err(_) => End::Which(found, e.to_string()),
                Ok(()) => End::Failed(e.to_string()),
            });
            return save(v);
        }
        // A part passed over on purpose is not missed from now on.
        for (k, _) in devices::missing(v.joy, v.b) {
            let part = if k == K::Steer { CalPart::Wheel } else { CalPart::Pedal(k) };
            if self.by_hand.contains(&part) {
                v.joy.clear(&Target { role: RoleRef::Role(k), scope: Scope::Kind }, ClassSel::Named, v.b);
            }
        }
        self.end = Some(End::Kept);
        if self.task == Task::Stick && !self.second {
            (self.second, self.first) = (true, found.found.first().map(|f| f.1));
            self.end = v.joy.calibrate_start(self.key, &self.parts, v.now).err().map(|e| End::Failed(e.to_string()));
        }
        save(v)
    }

    fn buttons(&self) -> Vec<&'static str> {
        match &self.end {
            Some(End::Which(..)) => vec!["Keep this order", "Start again", "Close"],
            Some(_) => vec!["Done", "Start again"],
            None if self.asked().is_some() => vec!["Skip this", "Start again", "Stop here"],
            None => vec!["Stop here"],
        }
    }

    /// The names of the steps, and which it is at.
    fn place(&self) -> (Vec<&'static str>, usize) {
        let step = self.step.as_ref();
        let closing = step.is_some_and(|s| s.closing) || matches!(self.end, Some(End::Kept | End::Which(..)));
        if self.task == Task::Stick {
            let at = match (self.asked().is_some() || self.end.is_some(), self.second) {
                (_, true) => 2,
                (true, false) => 1,
                (false, false) => 0,
            };
            return (vec!["Hands off", "Left and right", "Up and down"], at);
        }
        let mut names = vec!["Hands off"];
        let mut at = 0;
        let mut add = |name, has: fn(&CalPart) -> bool| {
            if self.parts.iter().any(has) {
                names.push(name);
                if self.asked().as_ref().is_some_and(has) {
                    at = names.len() - 1;
                }
            }
        };
        add("Wheel", |p| *p == CalPart::Wheel);
        add("Pedals", |p| matches!(p, CalPart::Pedal(_)));
        add("Gears", |p| matches!(p, CalPart::Gear(_)));
        names.push("Hands off");
        if closing {
            at = names.len() - 1;
        }
        (names, at)
    }

    /// What to do now, and a line on it.
    fn prompt(&self) -> (String, String) {
        match &self.end {
            Some(End::Kept) => {
                let skipped = self.step.as_ref().map(|s| s.skipped.clone()).unwrap_or_default();
                let lead = if skipped.is_empty() {
                    "It works in every game of this kind.".into()
                } else {
                    format!("It works in every game of this kind. Not set: {}.", words(&skipped))
                };
                return ("All set".into(), lead);
            }
            Some(End::Which(_, why)) => {
                let lead = format!("{why}. Keep the order they came in, or set one up with the other unplugged.");
                return ("Measured, but not set yet".into(), lead);
            }
            Some(End::Failed(why)) => return ("That did not work".into(), why.clone()),
            None => {}
        }
        let step = self.step.as_ref().map_or(&Step::HandsOff, |s| &s.step);
        let closing = self.step.as_ref().is_some_and(|s| s.closing);
        let stick = self.task == Task::Stick;
        let (what, lead) = match step {
            Step::HandsOff if stick => ("Let go of the stick", "This finds where it rests."),
            Step::HandsOff if closing => {
                ("Hands and feet off once more", "This checks that each pedal comes back to its rest.")
            }
            Step::HandsOff => {
                ("Hands off the wheel and feet off the pedals", "This finds where each part rests. It takes a second.")
            }
            Step::WheelLeft if stick && self.second => ("Push the stick fully up and hold it", "Up is away from you."),
            Step::WheelRight if stick && self.second => {
                ("Pull the stick fully down and hold it", "Down is towards you.")
            }
            Step::WheelLeft if stick => ("Push the stick fully left and hold it", "Then the same to the right."),
            Step::WheelRight if stick => ("Push the stick fully right and hold it", "As far as it goes."),
            Step::WheelLeft => ("Turn the wheel fully left and hold it", "Then the same to the right."),
            Step::WheelRight => ("Turn the wheel fully right and hold it", "As far as it goes."),
            Step::Pedal(K::Gas) => {
                ("Press the gas to the floor, then let go", "Each pedal is found by which one moves.")
            }
            Step::Pedal(_) => ("Press the brake to the floor, then let go", "Each pedal is found by which one moves."),
            Step::Lever => ("Pull the handbrake, then let go", "It is found by what moves."),
            Step::Gear(n) => {
                let lead = "If your lever has no such gear, skip this.";
                return (format!("Put the lever in gear {n}"), lead.into());
            }
            Step::Done(_) | Step::Failed(_) => ("", ""),
        };
        (what.into(), lead.into())
    }

    /// Each part, and how far it is.
    fn found(&self) -> Vec<Entry> {
        let row = |id: &str, name: &str, value: &str| Entry::Row(Row::info(id, name, value));
        let step = self.step.as_ref();
        if self.task == Task::Stick {
            let ended = matches!(self.end, Some(End::Kept));
            let of = |done, now| {
                if done {
                    "found"
                } else if now {
                    "waiting"
                } else {
                    ""
                }
            };
            return vec![
                row("found-x", "Left and right", of(self.second, !self.second)),
                row("found-y", "Up and down", of(ended && self.second, self.second)),
            ];
        }
        let state = |p: &CalPart| match step {
            Some(s) if s.found.contains(p) => "found",
            Some(s) if s.skipped.contains(p) => "skipped",
            _ if self.asked() == Some(*p) && self.end.is_none() => "waiting",
            _ => "",
        };
        let parts = self.parts.iter().filter(|p| !matches!(p, CalPart::Gear(_)));
        let mut out: Vec<Entry> = parts.map(|p| row(&format!("found-{}", p.label()), &p.label(), state(p))).collect();
        let gears: Vec<&CalPart> = self.parts.iter().filter(|p| matches!(p, CalPart::Gear(_))).collect();
        if !gears.is_empty() {
            let n = gears.iter().filter(|p| state(p) == "found").count();
            let value = match n {
                0 if gears.iter().all(|p| state(p) == "skipped") => "skipped".into(),
                0 if gears.iter().any(|p| state(p) == "waiting") => "waiting".into(),
                0 => String::new(),
                n => format!("{n} found"),
            };
            out.push(row("found-gears", "Gears", &value));
        }
        out
    }

    pub fn steps(&self, v: &View) -> Steps {
        let (names, at) = self.place();
        let (prompt, lead) = self.prompt();
        let asking = self.asked().is_some() && self.end.is_none();
        let moved = |l: &crate::joy::Live| {
            let rest = self.rest.get(&l.element);
            asking && l.raw.zip(rest).is_some_and(|(r, rest)| (r - rest).abs() > 0.25)
        };
        let meters =
            Meters { title: "What the device sends now".into(), meters: devices::raw_axes(v.joy, self.key, moved) };
        let left_column = if meters.meters.is_empty() { Vec::new() } else { vec![StepBlock::Meters(meters)] };
        let left = self.step.as_ref().and_then(|s| s.time_left).filter(|_| asking);
        let note = match (&self.end, left) {
            (Some(_), _) => String::new(),
            (None, Some(t)) if t.as_secs() < 10 => {
                format!("Nothing moved yet: this step is skipped in {} s.", t.as_secs() + 1)
            }
            (None, Some(_)) => "Each step moves on by itself. Leaving now keeps what was found.".into(),
            (None, None) => "This step moves on by itself.".into(),
        };
        Steps {
            // What was found is kept (`leave_setup`).
            back: StepBack::Leave,
            heading: "Set up".into(),
            steps: names.into_iter().map(String::from).collect(),
            at,
            who: self.name.clone(),
            prompt,
            lead,
            columns: [left_column, vec![StepBlock::Rows(Group::new("Found so far", self.found()))]]
                .into_iter()
                .filter(|c| !c.is_empty())
                .collect(),
            buttons: self.buttons().into_iter().map(String::from).collect(),
            note,
        }
    }
}
