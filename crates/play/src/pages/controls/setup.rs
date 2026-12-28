//! Setting a device up step by step, on Joy's calibration: hands off, then
//! each part asked for by what moves.

use super::Sub;
use super::{binds, devices, save, toast, wheel_setup, Controls, Outcome, View};
use crate::joy::cal::{CalPart, CalStep, Found, Step, Summary};
use crate::joy::wheels::Kind;
use crate::joy::{ClassSel, RoleRef, Scope, Target};
use crate::kit::spec::{Entry, Group, Meters, Page, Row, StepBack, StepBlock, Steps};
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

/// What a device can be, on the page that asks.
const IS: [&str; 5] = ["is-wheel", "is-pedals", "is-shifter", "is-handbrake", "is-other"];

/// The choices for a wheel we know.
const PLAY: &str = "play-now";
const FULLY: &str = "set-up-fully";
const OTHER: &str = "something-else";

/// How it ended.
enum End {
    Kept,
    /// The device was unplugged; what had been found by then is kept.
    Unplugged(String),
    /// Measured, and not bound: it is not known which of two this is.
    Which(Summary, String),
    Failed(String),
}

pub struct Setup {
    pub key: DeviceKey,
    name: String,
    task: Task,
    kind: Option<Cabinet>,
    pub(super) parts: Vec<CalPart>,
    /// It runs on the wheel steps ([`wheel_setup`]); `quick`: only what it
    /// takes to drive.
    guided: bool,
    pub(super) quick: bool,
    /// Ours to have named it.
    pub(super) listed: bool,
    /// What the check at the end has seen, and what was found.
    tried: wheel_setup::Tried,
    result: Summary,
    /// What the game calls each part.
    names: Vec<(CalPart, String)>,
    /// It was set up before, and is measured again.
    pub(super) again: bool,
    /// The player went to set the wheel to 270.
    pub(super) set_it: bool,
    /// The player is leaving: nothing more is started.
    leaving: bool,
    /// The stick's second way.
    second: bool,
    /// The axis of the stick's first way.
    first: Option<Element>,
    pub(super) step: Option<CalStep>,
    /// Where the axes were at rest.
    rest: BTreeMap<Element, f32>,
    /// Passed over by the player, not because nothing moved.
    by_hand: Vec<CalPart>,
    end: Option<End>,
    /// Where it is saved, decided as it began ([`saved_at`]).
    scope: Scope,
}

pub(super) fn role_of(p: CalPart) -> Option<K> {
    match p {
        CalPart::Wheel => Some(K::Steer),
        CalPart::Pedal(k) => Some(k),
        CalPart::Gear(n) => Some(K::Gear(n)),
        CalPart::Button(k) => Some(k),
        // No game has one.
        CalPart::Lever => None,
    }
}

/// What a device may be, by its name (an index of [`IS`]): only where focus
/// starts, the player says what it is.
fn guess(name: &str, listed: Option<Kind>, axes: usize, task: Task, gears: bool) -> usize {
    if let (Some(kind), Task::Wheel) = (listed, task) {
        return match kind {
            Kind::Wheel => 0,
            Kind::Pedals => 1,
            Kind::Shifter if gears => 2,
            Kind::Shifter => 4,
            Kind::Handbrake => 3,
        };
    }
    let name = name.to_lowercase();
    let says = |w: &[&str]| w.iter().any(|w| name.contains(w));
    match task {
        Task::Stick if axes > 0 || says(&["stick"]) => 0,
        Task::Stick => 4,
        // (A wheel sold with its pedals names both.)
        Task::Wheel if says(&["wheel"]) => 0,
        Task::Wheel if says(&["handbrake", "hand brake"]) => 3,
        Task::Wheel if says(&["pedal"]) => 1,
        Task::Wheel if gears && says(&["shifter"]) => 2,
        Task::Wheel if axes > 0 => 0,
        Task::Wheel => 4,
    }
}

fn has_gears(v: &View) -> bool {
    v.joy.bindings(v.b).iter().any(|r| r.in_game && matches!(r.role, RoleRef::Role(K::Gear(_))))
}

/// The device does something its set-up measures.
pub fn drives(key: DeviceKey, task: Task, v: &View) -> bool {
    let rows = v.joy.bindings(v.b);
    let measured = |r: &&crate::joy::RoleRow| match task {
        Task::Wheel => CalPart::ALL.iter().any(|p| role_of(*p).is_some_and(|k| r.role == RoleRef::Role(k))),
        Task::Stick => true,
    };
    let tokens = rows.iter().filter(|r| r.in_game).filter(measured).flat_map(|r| &r.named.tokens);
    let mut mine = tokens.filter_map(|t| romset::bindings::joy::JoyToken::parse(t)).filter(|t| t.device == key);
    mine.any(|t| task == Task::Wheel || t.element.kind == romset::bindings::joy::ElementKind::Axis)
}

/// The parts of `b`'s game to ask a device for. `again`: those it does
/// already, to be measured once more, and those nothing does yet.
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
    let part = |p: &CalPart| role_of(*p).filter(|_| buttons || !matches!(p, CalPart::Gear(_)));
    let mine = |k: K| {
        let row = rows.iter().find(|r| r.role == RoleRef::Role(k));
        let tokens = row.into_iter().flat_map(|r| &r.named.tokens);
        tokens.filter_map(|t| romset::bindings::joy::JoyToken::parse(t)).any(|t| t.device == key)
    };
    // Pedals on their own plug never steer.
    let pedals_only = (mine(K::Gas) || mine(K::Brake)) && !mine(K::Steer);
    let all = CalPart::ALL.into_iter().filter(|p| part(p).is_some_and(has));
    let all = all.filter(|p| !(pedals_only && *p == CalPart::Wheel));
    let open: Vec<CalPart> = if again {
        // (A shifter has no use for the wheel that is missing.)
        let axis = all.clone().any(|p| !matches!(p, CalPart::Gear(_)) && part(&p).is_some_and(mine));
        let missing = devices::missing(v.joy, v.b).into_iter().filter(|_| axis);
        let missing: Vec<K> = missing.map(|m| m.0).collect();
        // (A lever's gears go together: a gear left out may be there now.)
        let gears = all.clone().any(|p| matches!(p, CalPart::Gear(_)) && part(&p).is_some_and(mine));
        let asks = |p: &CalPart| part(p).is_some_and(|k| mine(k) || missing.contains(&k));
        all.clone().filter(|p| asks(p) || gears && matches!(p, CalPart::Gear(_))).collect()
    } else {
        all.clone().filter(|p| part(p).is_some_and(|k| !done(k))).collect()
    };
    if open.is_empty() && !again {
        return if drives(key, Task::Wheel, v) { wanted(key, true, v) } else { all.collect() };
    }
    // One pedal is asked for with the other: they may share an axis.
    let pedal = |p: &CalPart| matches!(p, CalPart::Pedal(_));
    let pedals = open.iter().any(pedal);
    all.filter(|p| open.contains(p) || pedals && pedal(p)).collect()
}

/// Where a set-up is saved. A wheel, pedals or a stick is part of this
/// machine: while the kind of cabinet has nothing for the device, or for any
/// part asked for, it is saved for the kind wherever it was started. After
/// that, one over a game is that game's own.
fn saved_at(key: DeviceKey, parts: &[CalPart], v: &View) -> Scope {
    let missing = |p: &CalPart| role_of(*p).is_none_or(|k| !v.joy.kind_drives(k, v.b));
    let first = !v.joy.kind_uses(key, v.b) || parts.iter().all(missing);
    if first {
        Scope::Kind
    } else {
        super::writes(v.game)
    }
}

/// "Wheel, Gas and Brake".
fn list(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

impl Controls {
    pub(super) fn start_setup(&mut self, key: DeviceKey, again: bool, v: &mut View) -> Vec<Outcome> {
        self.quiet(v.joy);
        let Some(task) = Task::of(v.b.kind()) else { return self.by_rows(false, v) };
        if again {
            let parts = if task == Task::Stick { vec![CalPart::Wheel] } else { wanted(key, true, v) };
            if parts.is_empty() {
                return self.by_rows(false, v);
            }
            return self.begin(key, task, parts, true, false, v);
        }
        // One that does something already is known; any other could be one of
        // several things. (An axis may not be known before it moves.)
        if drives(key, task, v) {
            let parts = if task == Task::Stick { vec![CalPart::Wheel] } else { wanted(key, false, v) };
            return self.begin(key, task, parts, false, false, v);
        }
        self.ask_what(key, v)
    }

    /// Only the turning range: of the wheel whose page this is, which steers.
    pub(super) fn measure_range(&mut self, key: Option<DeviceKey>, v: &mut View) -> Vec<Outcome> {
        let of = key.and_then(|k| super::tune::steering_on(v, k));
        let Some(t) = of.or_else(|| super::tune::steering(v)) else { return Vec::new() };
        self.quiet(v.joy);
        self.begin(t.device, Task::Wheel, Vec::new(), true, false, v)
    }

    /// Ask what a device is, or of a wheel we know how much to set up.
    pub(super) fn ask_what(&mut self, key: DeviceKey, v: &View) -> Vec<Outcome> {
        let Some(task) = Task::of(v.b.kind()) else { return self.by_rows(false, v) };
        let Some(d) = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == key) else { return Vec::new() };
        self.asked = Some(key);
        if self.knows(v) {
            self.sub = Some(Sub::Found);
            return vec![Outcome::Focus(PLAY.into())];
        }
        self.sub = Some(Sub::What);
        vec![Outcome::Focus(IS[guess(&d.name, d.listed.map(|k| k.kind), d.axes, task, has_gears(v))].into())]
    }

    /// Set it row by row: the first button's row that has nothing yet has
    /// focus (`gears`: one of the gear lever's, if there is one). Never the
    /// wheel's or a pedal's: what is pressed next would steer.
    fn by_rows(&mut self, gears: bool, v: &View) -> Vec<Outcome> {
        self.sub = None;
        let row = binds::first_unset(v, |r| gears && r.is_gear()).or_else(|| binds::first_unset(v, |r| !r.analog));
        let Some(id) = row else {
            let row = Controls::first_button(v).map(Outcome::Focus);
            let say = toast("device", "Every button is set:", "to change a row, select it");
            return row.into_iter().chain([say]).collect();
        };
        vec![Outcome::Focus(id), toast("device", "Set each row", "select it, then press what should do it")]
    }

    /// The device asked of is a wheel we know, and the game a car's.
    fn knows(&self, v: &View) -> bool {
        let d = v.joy.devices(Some(v.b)).into_iter().find(|d| Some(d.key) == self.asked);
        let wheel = d.and_then(|d| d.listed).is_some_and(|k| k.kind == Kind::Wheel);
        wheel && wheel_setup::guides(v.b.kind(), &[CalPart::Wheel])
    }

    /// A wheel we know: play now, or set it up fully.
    pub(super) fn found_page(&self, v: &View, p: &mut Page) {
        let row = |id: &str, name: &str, help: &str| Entry::Row(Row::link(id, name, "").help(help));
        p.groups = vec![Group::new(
            "Wheel found",
            vec![
                row(PLAY, "Play now", "Both ends of the wheel and one press of each pedal: all it takes to drive."),
                row(FULLY, "Set up fully", "How far it turns and its buttons too. It takes a couple of minutes."),
                row(OTHER, "It is something else", "Say what it is."),
            ],
        )];
        if let Some(key) = self.asked {
            p.devices = devices::cards(v.joy, v.b).into_iter().filter(|c| c.key == key).map(|c| c.info).collect();
        }
    }

    /// "What is it?": a device that could be several things.
    pub(super) fn what_page(&self, v: &View, p: &mut Page) {
        let bike = v.b.kind() == Some(Cabinet::Handlebar);
        let stick = Task::of(v.b.kind()) == Some(Task::Stick);
        let name = |i: usize| match i {
            0 if stick => ("Stick", "It is measured both ways."),
            0 if bike => ("Handlebar", "It steers. Its throttle and brake are asked for too."),
            0 => ("Wheel", "It steers. Pedals and gears that are plugged into it are asked for too."),
            1 if bike => ("Throttle or brake", "On their own plug."),
            1 => ("Pedals", "On their own plug: gas, brake or both."),
            2 => ("Shifter", "A gear lever: each gear is asked for."),
            3 => ("Handbrake", "No game has one of its own: you choose a row for it."),
            _ => ("Something else", "You select a row, then press or move what should do it."),
        };
        let gears = has_gears(v);
        let rows = IS.iter().enumerate().filter(|(i, _)| if stick { matches!(i, 0 | 4) } else { *i != 2 || gears });
        let row = |(i, id): (usize, &&str)| {
            let (name, help) = name(i);
            Entry::Row(Row::link(id, name, "").help(help))
        };
        p.groups = vec![Group::new("", rows.map(row).collect())];
        if let Some(key) = self.asked {
            p.devices = devices::cards(v.joy, v.b).into_iter().filter(|c| c.key == key).map(|c| c.info).collect();
            let meters = devices::raw_axes(v.joy, key, |_| false);
            p.meters = (!meters.is_empty()).then(|| Meters { title: "What the device sends now".into(), meters });
        }
    }

    /// The player said what it is.
    pub(super) fn it_is(&mut self, id: &str, v: &mut View) -> Option<Vec<Outcome>> {
        if id == OTHER {
            self.sub = Some(Sub::What);
            return Some(vec![Outcome::Focus(IS[1].into())]);
        }
        let (i, quick) = match id {
            PLAY => (0, true),
            FULLY => (0, false),
            _ => (IS.iter().position(|x| *x == id)?, false),
        };
        let Some(key) = self.asked.take() else { return Some(Vec::new()) };
        self.sub = None;
        // (A gamepad until now: from here it is what the player says.)
        if let Err(e) = v.joy.take_as_wheel(key) {
            return Some(vec![toast("device", "Failed:", e.to_string())]);
        }
        let axes = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == key).map_or(0, |d| d.axes);
        if i == 2 && axes == 0 {
            // Gears on buttons: nothing to measure.
            v.joy.keep_taken();
            return Some(self.by_rows(true, v));
        }
        if i == 0 && Task::of(v.b.kind()) == Some(Task::Stick) {
            return Some(self.begin(key, Task::Stick, vec![CalPart::Wheel], false, false, v));
        }
        let open = wanted(key, false, v);
        let has = |p: &CalPart| {
            v.joy.bindings(v.b).iter().any(|r| r.in_game && role_of(*p).is_some_and(|k| r.role == RoleRef::Role(k)))
        };
        let parts: Vec<CalPart> = CalPart::ALL
            .into_iter()
            .filter(has)
            .filter(|p| match (i, p) {
                (0, CalPart::Wheel) => true,
                (0, CalPart::Gear(_)) if quick => false,
                (0, p) => open.contains(p),
                (1, p) => matches!(p, CalPart::Pedal(_)),
                (2, p) => matches!(p, CalPart::Gear(_)),
                _ => false,
            })
            .collect();
        Some(match i {
            _ if !parts.is_empty() => {
                let ask = if i == 0 && !quick { wheel_setup::buttons(v) } else { Vec::new() };
                let gears = parts.iter().position(|p| matches!(p, CalPart::Gear(_))).unwrap_or(parts.len());
                let guided = wheel_setup::guides(v.b.kind(), &parts);
                let mut parts = parts;
                parts.splice(gears..gears, ask.into_iter().filter(|_| guided));
                self.begin(key, Task::Wheel, parts, false, quick, v)
            }
            _ => {
                v.joy.keep_taken();
                self.by_rows(false, v)
            }
        })
    }

    fn begin(
        &mut self,
        key: DeviceKey,
        task: Task,
        parts: Vec<CalPart>,
        again: bool,
        quick: bool,
        v: &mut View,
    ) -> Vec<Outcome> {
        let device = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == key);
        let listed = device.as_ref().is_some_and(|d| d.listed.is_some());
        let name = device.map(|d| d.name).unwrap_or_default();
        let rows = v.joy.bindings(v.b);
        let named = |p: &CalPart| {
            let row = rows.iter().find(|r| r.in_game && role_of(*p).is_some_and(|k| r.role == RoleRef::Role(k)))?;
            // (With no game the kind's names, as on the rows.)
            let own = row.game_label.clone().filter(|_| v.game.is_some() && !matches!(p, CalPart::Gear(_)));
            Some((*p, own.unwrap_or_else(|| p.label())))
        };
        let names = CalPart::ALL.iter().filter_map(named).collect();
        let kind = v.b.kind();
        let scope = saved_at(key, &parts, v);
        // (No parts: only how far the wheel turns.)
        let steers = if parts.is_empty() { super::tune::steering_on(v, key) } else { None };
        let guided = wheel_setup::guides(kind, &parts) || steers.is_some();
        let started = if let Some(t) = steers {
            v.joy.range_start(&t, v.now)
        } else if guided {
            v.joy.steps_start(key, &parts, quick, v.now)
        } else {
            v.joy.calibrate_start(key, &parts, v.now)
        };
        if let Err(e) = started {
            return vec![toast("device", "Failed:", e.to_string())];
        }
        self.setup = Some(Setup {
            key,
            name,
            task,
            kind,
            parts,
            guided,
            quick,
            listed,
            tried: Default::default(),
            result: Summary::default(),
            names,
            again,
            set_it: false,
            leaving: false,
            second: false,
            first: None,
            // (What it asks first is on the screen from the first frame.)
            step: v.joy.calibrate_poll(v.now),
            rest: BTreeMap::new(),
            by_hand: Vec::new(),
            end: None,
            scope,
        });
        Vec::new()
    }

    /// It goes on from one before: what that saved for the kind is put right
    /// there, and not in a game's own lines.
    fn same_scope(&mut self, scope: Scope) {
        if let Some(s) = &mut self.setup {
            s.scope = scope;
        }
    }

    pub(super) fn poll_setup(&mut self, v: &mut View) -> Vec<Outcome> {
        if let Some(s) = self.setup.as_mut().filter(|s| s.checking()) {
            s.tried.look(v, s.key);
        }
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
                // (The stick's first way is kept already.)
                let why = if s.second { why.replace("Nothing was changed", "Left and right is set") } else { why };
                s.end = Some(End::Failed(why));
                Vec::new()
            }
            Step::Done(found) => s.done(found, v),
            _ => Vec::new(),
        }
    }

    /// Back: a step back, or out at the first.
    pub(super) fn setup_back(&mut self, v: &mut View) -> Vec<Outcome> {
        if v.joy.steps_back(v.now) {
            return Vec::new();
        }
        self.leave_setup(v)
    }

    /// The step's buttons, as [`Setup::buttons`] names them.
    pub(super) fn setup_button(&mut self, i: usize, v: &mut View) -> Vec<Outcome> {
        let Some(s) = &mut self.setup else { return Vec::new() };
        let key = s.key;
        match (s.buttons().get(i).copied(), s.end.take()) {
            (Some("Next"), _) => {
                v.joy.steps_next(v.now);
                Vec::new()
            }
            (Some(wheel_setup::MIDDLE), _) => {
                v.joy.steps_next(v.now);
                wheel_setup::cabinet_lock(v)
            }
            (Some(wheel_setup::SET_IT), _) => {
                s.set_it = true;
                v.joy.range_again(v.now);
                Vec::new()
            }
            (Some(wheel_setup::MEASURE), _) => {
                let key = s.key;
                self.setup = None;
                v.joy.settle();
                self.measure_range(Some(key), v)
            }
            (Some("Change something"), _) => {
                self.setup = None;
                v.joy.settle();
                self.sub = None;
                let row = binds::rows(v, ClassSel::Named).into_iter().find(|r| r.analog).map(|r| r.id);
                row.map(Outcome::Focus).into_iter().collect()
            }
            (Some("Set up fully"), _) => {
                let scope = s.scope;
                self.setup = None;
                self.asked = Some(key);
                let out = self.it_is(FULLY, v).unwrap_or_default();
                self.same_scope(scope);
                out
            }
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
                let (task, parts, again, quick, scope) = (s.task, s.parts.clone(), s.again, s.quick, s.scope);
                self.setup = None;
                v.joy.calibrate_cancel();
                let out = self.begin(key, task, parts, again, quick, v);
                self.same_scope(scope);
                out
            }
            (Some("Stop here"), end) => {
                s.end = end;
                self.leave_setup(v)
            }
            (_, end) => {
                let fresh = matches!(end, Some(End::Kept)) && !s.again;
                self.setup = None;
                v.joy.settle();
                // What is left to set, if it is a new device's turn.
                let next = binds::first_unset(v, |r| !r.analog).filter(|_| fresh);
                let card = self.back_to(key, v);
                let to = if self.sub.is_some() { card } else { next.unwrap_or(card) };
                vec![Outcome::Focus(to)]
            }
        }
    }

    /// Where focus goes after a set-up: the device's card if it still has
    /// one in the list, else its Calibrate row.
    fn back_to(&mut self, key: DeviceKey, v: &View) -> String {
        self.show_card(key, v).unwrap_or_else(|| format!("calibrate-{}", devices::id(key)))
    }

    /// Back: what was found is kept, and the rest can be done another time.
    pub(super) fn leave_setup(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(mut s) = self.setup.take() else { return Vec::new() };
        let mut out = Vec::new();
        if s.end.is_none() {
            s.leaving = true;
            let first = s.second;
            let kept = |what: String, all: bool| {
                let rest = if all { "" } else { ". Set up the rest any time" };
                toast("setup", "Kept", format!("{what}{rest}"))
            };
            if let Some((_, found)) = v.joy.calibrate_leave() {
                let what = s.kept(&found);
                let all = if s.task == Task::Stick { s.second } else { found.found.len() >= s.parts.len() };
                out = s.done(found, v);
                match &s.end {
                    Some(End::Kept | End::Unplugged(_)) => out.push(kept(what, all)),
                    Some(End::Which(_, why) | End::Failed(why)) => {
                        out.push(toast("setup", "Failed:", why.clone()));
                    }
                    None => v.joy.calibrate_cancel(),
                }
            } else if first {
                out.push(kept("Left and right".into(), false));
            }
        }
        v.joy.settle();
        out.push(Outcome::Focus(self.back_to(s.key, v)));
        out
    }
}

fn part_of(f: Found) -> Option<CalPart> {
    Some(match f {
        Found::Role(K::Steer | K::StickX | K::StickY) => CalPart::Wheel,
        Found::Role(K::Gear(n)) => CalPart::Gear(n),
        Found::Role(k @ (K::Gas | K::Brake)) => CalPart::Pedal(k),
        Found::Role(k) => CalPart::Button(k),
        Found::Lever => CalPart::Lever,
    })
}

impl Setup {
    /// What the game calls a part.
    fn label(&self, p: &CalPart) -> String {
        self.names.iter().find(|n| n.0 == *p).map_or_else(|| p.label(), |n| n.1.clone())
    }

    fn words<'a>(&self, parts: impl IntoIterator<Item = &'a CalPart>) -> String {
        list(&parts.into_iter().map(|p| self.label(p)).collect::<Vec<_>>())
    }

    /// What a calibration found, in words.
    fn kept(&self, found: &Summary) -> String {
        match (self.task, self.second) {
            (Task::Stick, false) => "Left and right".into(),
            (Task::Stick, true) => "Left and right, up and down".into(),
            _ if found.found.is_empty() && found.rotation.is_some() => "Turning range".into(),
            _ => self.words(&found.found.iter().filter_map(|f| part_of(f.0)).collect::<Vec<_>>()),
        }
    }

    fn bike(&self) -> bool {
        self.kind == Some(Cabinet::Handlebar)
    }

    /// The device steers, by what it is asked for.
    pub(super) fn steers(&self) -> bool {
        self.parts.contains(&CalPart::Wheel)
    }

    /// The part asked for now.
    fn asked(&self) -> Option<CalPart> {
        match self.step.as_ref()?.step {
            Step::WheelLeft | Step::WheelRight | Step::Middle => Some(CalPart::Wheel),
            Step::Press(k) => Some(CalPart::Button(k)),
            Step::Pedal(k) => Some(CalPart::Pedal(k)),
            Step::Lever => Some(CalPart::Lever),
            Step::Gear(n) => Some(CalPart::Gear(n)),
            Step::HandsOff | Step::Straight | Step::Quarter | Step::Range | Step::Done(_) | Step::Failed(_) => None,
        }
    }

    /// The wheel steps are done, and it is the check now.
    pub(super) fn checking(&self) -> bool {
        self.guided && matches!(self.end, Some(End::Kept))
    }

    /// Everything asked for was measured: set it, for the game alone over one.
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
        // For the kind from over a game: the game's own lines for what was
        // found would hide it.
        if self.scope == Scope::Kind && v.game.is_some() && v.joy.order_open(self.key.model, v.b).is_ok() {
            for &(f, ..) in &found.found {
                let slot = match f {
                    Found::Role(k) => crate::joy::Joy::slot(v.b, RoleRef::Role(k)),
                    Found::Lever => None,
                };
                if let Some(s) = slot {
                    v.b.set_joy(s, None);
                }
            }
        }
        if let Err(e) = v.joy.bind_found_at(self.scope, self.key, &found, v.b) {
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
                v.joy.clear(&Target { role: RoleRef::Role(k), scope: self.scope }, ClassSel::Named, v.b);
            }
        }
        self.end = Some(End::Kept);
        self.result = found.clone();
        if found.unplugged {
            self.end = Some(End::Unplugged(self.kept(&found)));
        } else if self.task == Task::Stick && !self.second && !self.leaving {
            (self.second, self.first) = (true, found.found.first().map(|f| f.1));
            self.end = v.joy.calibrate_start(self.key, &self.parts, v.now).err().map(|e| End::Failed(e.to_string()));
        }
        save(v)
    }

    fn buttons(&self) -> Vec<&'static str> {
        match &self.end {
            Some(End::Which(..)) => vec!["Keep this order", "Start again", "Close"],
            Some(End::Unplugged(_)) => vec!["Done"],
            Some(End::Kept) if self.guided && self.quick => vec!["Done", "Change something", "Set up fully"],
            Some(End::Kept) if self.guided && (self.steers() || self.parts.is_empty()) => {
                vec!["Done", "Change something", wheel_setup::MEASURE]
            }
            Some(End::Kept) if self.guided => vec!["Done", "Change something", "Start again"],
            Some(_) => vec!["Done", "Start again"],
            None if self.guided => wheel_setup::step_buttons(self.step.as_ref()),
            None if self.asked().is_some() => vec!["Skip this", "Start again", "Stop here"],
            None => vec!["Stop here"],
        }
    }

    /// The names of the steps, and which it is at.
    fn place(&self) -> (Vec<&'static str>, usize) {
        if self.guided {
            return wheel_setup::place(self);
        }
        let step = self.step.as_ref();
        let closing = step.is_some_and(|s| s.closing) || matches!(self.end, Some(End::Kept | End::Which(..)));
        let bike = self.bike();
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
        add(if bike { "Handlebar" } else { "Wheel" }, |p| *p == CalPart::Wheel);
        add(if bike { "Levers" } else { "Pedals" }, |p| matches!(p, CalPart::Pedal(_)));
        add("Gears", |p| matches!(p, CalPart::Gear(_)));
        names.push("Hands off");
        if closing {
            at = names.len() - 1;
        }
        (names, at)
    }

    /// What to do now, and a line on it.
    fn prompt(&self, v: &View) -> (String, String) {
        match &self.end {
            Some(End::Kept) => {
                // (What was passed over may have been set before, or do its
                // work on another device.)
                let rows = v.joy.bindings(v.b);
                let unset = |p: &&CalPart| {
                    let role = role_of(**p).map(RoleRef::Role);
                    rows.iter().any(|r| Some(r.role) == role && r.in_game && r.named.tokens.is_empty())
                };
                let skipped = self.step.as_ref().map(|s| s.skipped.clone()).unwrap_or_default();
                let press = |p: &&CalPart| matches!(p, CalPart::Gear(_) | CalPart::Button(_));
                let (presses, others): (Vec<&CalPart>, Vec<&CalPart>) =
                    skipped.iter().filter(unset).partition(|p| self.guided && press(p));
                let mut skipped: Vec<String> = others.into_iter().map(|p| self.label(p)).collect();
                // (Only buttons: the line about the rows says it.)
                if !skipped.is_empty() && !presses.is_empty() {
                    skipped.push("buttons".into());
                }
                let every = binds::games(self.kind).strip_suffix('s');
                let saved = match (self.scope, v.game) {
                    // (Only the range: the wheel's own.)
                    _ if self.parts.is_empty() => "Saved for this wheel, in every game.".into(),
                    (Scope::Game, Some(game)) => format!("Saved for {game}."),
                    _ => format!("Saved for every {}.", every.unwrap_or("game like this")),
                };
                let mut lead = vec![saved];
                if self.guided {
                    lead.extend(wheel_setup::ended(self, &self.result, v));
                }
                if !skipped.is_empty() {
                    lead.push(format!("Not set: {}.", list(&skipped)));
                }
                if binds::first_unset(v, |r| !r.analog).is_some() {
                    let what = if steers(self.kind) && !self.bike() { "Paddles and buttons" } else { "Buttons" };
                    lead.push(format!("{what}: set them in the rows below."));
                }
                let what = if self.guided { "Try it: turn the wheel, press each pedal" } else { "Measured and set" };
                return (what.into(), lead.join(" "));
            }
            Some(End::Unplugged(what)) => {
                let lead = format!("{} was unplugged. Kept: {what}. Set up the rest when it is back.", self.name);
                return ("It ended early".into(), lead);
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
        let bike = self.bike();
        let replaces = self.replaces(v);
        if self.guided {
            let (what, lead) = wheel_setup::prompt(self, |p| self.label(p));
            let say = self.step.as_ref().and_then(|s| s.say).map(String::from);
            return (what, say.or(replaces).unwrap_or(lead));
        }
        let (what, lead) = match step {
            Step::HandsOff if stick || !self.steers() => {
                (if stick { "Let go of the stick" } else { "Hands and feet off it" }, "This finds where it rests.")
            }
            Step::HandsOff if bike && closing => ("Let go once more", "This checks that each lever comes back."),
            Step::HandsOff if bike => ("Let go of the handlebar and levers", "This finds where each part rests."),
            Step::WheelLeft if bike => ("Turn or lean fully left and hold it", "Then the same to the right."),
            Step::WheelRight if bike => ("Turn or lean fully right and hold it", "As far as it goes."),
            Step::Pedal(k) if bike => {
                let what = self.label(&CalPart::Pedal(*k)).to_lowercase();
                let lead = replaces.unwrap_or("It is found by what moves.".into());
                return (format!("Use the {what} fully, then let go"), lead);
            }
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
            Step::Pedal(k) => {
                let what = self.label(&CalPart::Pedal(*k)).to_lowercase();
                let lead = if self.steers() && !self.again {
                    "Pedals with their own plug are set up after this. Skip this."
                } else {
                    "Each pedal is found by which one moves."
                };
                return (format!("Press the {what} to the floor, then let go"), replaces.unwrap_or(lead.into()));
            }
            Step::Lever => ("Pull the handbrake, then let go", "It is found by what moves."),
            Step::Gear(n) => {
                let lead = "If your lever has no such gear, skip this.";
                return (format!("Put the lever in gear {n}"), replaces.unwrap_or(lead.into()));
            }
            Step::Straight
            | Step::Middle
            | Step::Quarter
            | Step::Range
            | Step::Press(_)
            | Step::Done(_)
            | Step::Failed(_) => ("", ""),
        };
        (what.into(), replaces.unwrap_or(lead.into()))
    }

    /// What does the part asked for now, if another device does.
    fn replaces(&self, v: &View) -> Option<String> {
        let role = match &self.step.as_ref()?.step {
            Step::WheelLeft | Step::WheelRight if self.task == Task::Wheel => K::Steer,
            Step::Pedal(k) => *k,
            Step::Gear(n) => K::Gear(*n),
            Step::Press(k) => *k,
            _ => return None,
        };
        let row = v.joy.bindings(v.b).into_iter().find(|r| r.role == RoleRef::Role(role) && r.in_game)?;
        let mut tokens = row.named.tokens.iter().filter_map(|t| romset::bindings::joy::JoyToken::parse(t));
        let other = row.named.connected && tokens.any(|t| t.device != self.key);
        other.then(|| format!("This replaces: {}. Skip this to keep it.", row.named.text.replace(" · ", " on ")))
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
        let press = |p: &&CalPart| matches!(p, CalPart::Gear(_) | CalPart::Button(_));
        let parts = self.parts.iter().filter(|p| !press(p));
        let mut out: Vec<Entry> =
            parts.map(|p| row(&format!("found-{}", p.label()), &self.label(p), state(p))).collect();
        if self.guided {
            out.extend(wheel_setup::range_row(self));
        }
        let gears: Vec<&CalPart> = self.parts.iter().filter(press).collect();
        if !gears.is_empty() {
            let n = gears.iter().filter(|p| state(p) == "found").count();
            let value = match n {
                0 if gears.iter().all(|p| state(p) == "skipped") => "skipped".into(),
                0 if gears.iter().any(|p| state(p) == "waiting") => "waiting".into(),
                0 => String::new(),
                n => format!("{n} found"),
            };
            out.push(row("found-gears", if self.guided { "Buttons" } else { "Gears" }, &value));
        }
        out
    }

    pub fn steps(&self, v: &View) -> Steps {
        let (names, at) = self.place();
        let (prompt, lead) = self.prompt(v);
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
        let at_step = self.step.as_ref().filter(|_| self.end.is_none());
        let note = match at_step {
            _ if self.checking() => self.tried.note(v, self.key),
            Some(s) if self.guided && s.step == Step::Range => "Either way is fine. Nothing is timed.".into(),
            Some(s) if self.guided && s.next => "Next ends the step. Nothing is timed.".into(),
            _ => note,
        };
        let right = if self.checking() {
            let meters = wheel_setup::game_meters(v, self.key);
            std::iter::once(meters).chain(wheel_setup::range_rows(v, self.key)).collect()
        } else {
            vec![StepBlock::Rows(Group::new("Found so far", self.found()))]
        };
        Steps {
            // What was found is kept (`leave_setup`).
            back: if at_step.is_some_and(|s| s.back) { StepBack::PreviousStep } else { StepBack::Leave },
            answers: false,
            warn: at_step.is_some_and(|s| s.say.is_some()),
            heading: "Set up".into(),
            steps: names.into_iter().map(String::from).collect(),
            at,
            who: self.name.clone(),
            prompt,
            lead,
            columns: [left_column, right].into_iter().filter(|c| !c.is_empty()).collect(),
            buttons: self.buttons().into_iter().map(String::from).collect(),
            note,
            ..Steps::default()
        }
    }
}
