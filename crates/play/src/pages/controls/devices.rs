//! The devices: a card for each that waits for the player, the others beside
//! the rows, and what they send now.

use super::{setup, sticks, toast, Controls, Outcome, Sub, View};
use crate::joy::{Class, ClassSel, Joy, Live, RoleRef, Setup, WheelTuning};
use crate::kit::spec::{Device, DeviceInfo, DeviceState, Entry, Group, Meter, Meters, Page, Row};
use romset::bindings::joy::{DeviceKey, ElementKind, JoyToken};
use romset::bindings::profile::Source;
use romset::bindings::Slot;
use romset::controls::RoleKind as K;
use romset::Bindings;

/// Cards on the page itself; more are behind a row.
const CARDS: usize = 2;

/// The rows that lead to every device: here, and on the pad's tab.
pub const EVERY: &str = "every-device";
pub const THIS: &str = "this-is-a-wheel";
/// Such a device's row, before its id.
const ANY: &str = "any-";

/// Meters shown at once.
const METERS: usize = 6;

pub struct Card {
    pub key: DeviceKey,
    pub info: DeviceInfo,
}

/// A device's id: its card's.
pub fn id(key: DeviceKey) -> String {
    format!("{}#{}", key.model, key.unit)
}

pub fn find(joy: &Joy, b: &Bindings, wanted: &str) -> Option<DeviceKey> {
    joy.devices(Some(b)).into_iter().map(|d| d.key).find(|k| id(*k) == wanted)
}

/// What each device has in the game: the roles, with the tokens.
pub(super) fn uses(joy: &Joy, b: &Bindings) -> Vec<(JoyToken, RoleRef, String)> {
    let rows = joy.bindings(b).into_iter().filter(|r| r.in_game);
    let of = |r: crate::joy::RoleRow| {
        let label = r.game_label.unwrap_or(r.label);
        let tokens = r.named.tokens.iter().filter_map(|t| JoyToken::parse(t)).collect::<Vec<_>>();
        tokens.into_iter().map(move |t| (t, r.role, label.clone()))
    };
    rows.flat_map(of).collect()
}

/// The game has something on the device.
pub fn in_use(joy: &Joy, b: &Bindings, key: DeviceKey) -> bool {
    uses(joy, b).iter().any(|u| u.0.device == key)
}

pub fn any_ignored(v: &View) -> bool {
    !ignored_cards(v).is_empty()
}

pub fn connected(v: &View, key: DeviceKey) -> bool {
    v.joy.devices(Some(v.b)).iter().any(|d| d.key == key && d.connected)
}

pub fn first_waiting(v: &View) -> Option<DeviceKey> {
    listed(v).0.first().map(|c| c.key)
}

/// The wheel's and pedals' roles of the game that nothing was said of yet.
pub fn missing(joy: &Joy, b: &Bindings) -> Vec<(K, String)> {
    let part = |r: RoleRef| match r {
        RoleRef::Role(k @ (K::Steer | K::Gas | K::Brake)) => Some(k),
        _ => None,
    };
    let none = |r: &crate::joy::RoleRow| r.in_game && r.named.tokens.is_empty() && r.named.from == Source::Manifest;
    let rows = joy.bindings(b).into_iter().filter(none);
    rows.filter_map(|r| Some((part(r.role)?, r.game_label.unwrap_or(r.label)))).collect()
}

/// "3 axes, 12 buttons": those it has shown so far.
fn parts(live: &[Live]) -> String {
    let count = |k: ElementKind| live.iter().filter(|l| l.element.kind == k).count();
    let word = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    };
    let all = [word(count(ElementKind::Axis), "axis", "axes"), word(count(ElementKind::Button), "button", "buttons")];
    all.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Every named device worth a word, the connected ones first.
pub fn cards(joy: &Joy, b: &Bindings) -> Vec<Card> {
    let (all, uses) = (joy.devices(Some(b)), uses(joy, b));
    let named: Vec<_> = all.into_iter().filter(|d| d.class == Class::Named || d.poses).collect();
    let fresh = named.iter().any(|d| d.connected && d.likely && d.setup == Setup::NotSetUp);
    let all_missing = missing(joy, b);
    let mut out = Vec::new();
    for d in named {
        let mine: Vec<_> = uses.iter().filter(|u| u.0.device == d.key).collect();
        let has = |f: fn(&K) -> bool| mine.iter().any(|u| u.1.role().is_some_and(|r| f(&r.1)));
        let wheel = has(|k| *k == K::Steer);
        let pedals = has(|k| matches!(k, K::Gas | K::Brake));
        // (Pedals have no use for the wheel that is missing.)
        let missing = all_missing.iter().filter(|m| wheel || m.0 != K::Steer);
        let missing: Vec<&str> = missing.map(|m| m.1.as_str()).collect();
        let state = match &d.setup {
            Setup::Ignored => DeviceState::Ignored,
            // (One that plays as a gamepad for now.)
            _ if d.poses && !d.waking => DeviceState::NotSetUp,
            // (Its driver may be about to change what it is.)
            Setup::NotSetUp if d.waking => continue,
            _ if d.poses => continue,
            // (One that never did anything and is gone is nobody's concern.)
            Setup::NotSetUp if !d.connected => continue,
            // (A keyboard's side interface; the controller check has it.)
            Setup::NotSetUp if !d.likely => continue,
            _ if !d.connected => DeviceState::NotConnected,
            Setup::NotSetUp => DeviceState::NotSetUp,
            _ if mine.is_empty() => DeviceState::OtherGame(String::new()),
            Setup::Partly(p) => DeviceState::Partly(format!("Not measured yet: {}", p.join(", "))),
            // Another device that waits may be the pedals.
            Setup::Ready if (wheel || pedals) && !missing.is_empty() && !fresh => {
                DeviceState::Partly(format!("{}: not found yet", missing.join(", ")))
            }
            Setup::Ready => DeviceState::Ready(match d.rotation.filter(|_| wheel) {
                Some(turn) => format!("Ready · turns {turn}°"),
                None => "Ready".into(),
            }),
        };
        let what = if wheel {
            "Wheel"
        } else if pedals {
            "Pedals"
        } else if has(|k| matches!(k, K::StickX | K::StickY | K::Lever(_) | K::LeftLever(_) | K::RightLever(_))) {
            "Stick"
        } else {
            d.listed.map_or("Unknown controller", |k| k.kind_text())
        };
        let parts = parts(&joy.live(d.key));
        let kind = [what, &parts].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let mut does: Vec<&str> = Vec::new();
        for u in &mine {
            if !does.contains(&u.2.as_str()) {
                does.push(&u.2);
            }
        }
        let used_for = match does.len() {
            0 if d.poses => "Plays as a gamepad for now".into(),
            0 => String::new(),
            1..=4 => does.join(", "),
            n => format!("{} and {} more", does[..3].join(", "), n - 3),
        };
        let name = if d.twins { format!("{} ({})", d.name, d.key.unit) } else { d.name };
        out.push(Card { key: d.key, info: DeviceInfo { name, kind, used_for, state } });
    }
    out
}

/// A signed or plain reading.
fn meter(label: &str, value: f32, centred: bool, watched: bool) -> Meter {
    let reading = if centred { format!("{:+.0}%", value * 100.0) } else { format!("{:.0}%", value * 100.0) };
    Meter { label: label.into(), value, centred, reading, watched }
}

/// What a device's axes send, as they come.
pub fn raw_axes(joy: &Joy, key: DeviceKey, watched: impl Fn(&Live) -> bool) -> Vec<Meter> {
    let axes = joy.live(key).into_iter().filter(|l| l.element.kind == ElementKind::Axis);
    let one = |l: Live| {
        let raw = l.raw.unwrap_or(0.0);
        let watched = watched(&l);
        Meter { value: raw, centred: true, reading: format!("{raw:+.2}"), watched, label: l.label }
    };
    axes.take(METERS).map(one).collect()
}

/// Every other axis of `keys`, and every button held, that no input has
/// (as far as the meters' room goes).
pub fn add_unbound(v: &View, keys: &[DeviceKey], out: &mut Vec<Meter>) {
    let used: Vec<_> = uses(v.joy, v.b).into_iter().map(|u| (u.0.device, u.0.element)).collect();
    for key in keys {
        for l in v.joy.live(*key).into_iter().filter(|l| !used.contains(&(*key, l.element))) {
            let raw = l.raw.unwrap_or(0.0);
            let axis = l.element.kind == ElementKind::Axis;
            if axis || raw.abs() > 0.5 {
                let reading = if axis { format!("{raw:+.2}") } else { "Pressed".into() };
                out.push(Meter { label: l.label, value: raw, centred: axis, reading, watched: false });
            }
        }
    }
    // (What a `Meters` takes.)
    out.truncate(8);
}

/// What the devices send, and what the game gets of it. None with no device.
pub fn meters(v: &View) -> Option<Meters> {
    let on: Vec<_> = v.joy.devices(Some(v.b)).into_iter().filter(|d| d.connected && d.class == Class::Named).collect();
    let on: Vec<_> = on.into_iter().filter(|d| d.likely && d.setup != Setup::Ignored).collect();
    if on.is_empty() && !sticks::set(v) {
        return None;
    }
    let wheel: WheelTuning = v.settings.wheel;
    let mut out: Vec<Meter> = Vec::new();
    // What the game gets is said of one input, the one with focus or the
    // first: the list's room at 4:3 is what the meters leave.
    let mut gets: Option<(usize, Meter)> = None;
    for (token, role, label) in uses(v.joy, v.b) {
        let Some(Slot::Axis(i)) = Joy::slot(v.b, role) else { continue };
        let how = v.b.controls().axis_use(i);
        let two = how.two_way();
        let Some(sent) = v.joy.live(token.device).into_iter().find(|l| l.element == token.element) else { continue };
        let Some(raw) = sent.raw else { continue };
        let focused = v.focused.and_then(|f| f.strip_prefix("device.")) == Some(&v.b.slot_name(Slot::Axis(i)));
        // Measured, it is empty at rest; else as it comes.
        let mut m = match sent.cal {
            Some(c) => meter(&label, c.read(token.part, raw), two, focused),
            None => Meter { label, value: raw, centred: true, reading: format!("{raw:+.2}"), watched: focused },
        };
        m.reading = format!("{} {}", sent.label, m.reading);
        out.push(m);
        if gets.is_none() || focused {
            gets =
                Some((out.len(), meter("Game gets", v.joy.axis(&token, how, wheel, v.settings.tuning), two, focused)));
        }
    }
    if let Some((at, m)) = gets {
        out.insert(at, m);
    }
    out.truncate(METERS);
    if out.is_empty() {
        out = on.first().map(|d| raw_axes(v.joy, d.key, |_| false)).unwrap_or_default();
    }
    let held = |d: &crate::joy::DeviceInfo| {
        let down = |l: &Live| l.element.kind != ElementKind::Axis && l.raw.is_some_and(|r| r.abs() > 0.5);
        v.joy.live(d.key).into_iter().filter(down).map(|l| l.label).collect::<Vec<_>>()
    };
    let mut held: Vec<String> = on.iter().flat_map(held).collect();
    held.extend(sticks::held_names(v));
    let reading = match held.len() {
        0 => "none held".into(),
        1 => held[0].clone(),
        n => format!("{n} held"),
    };
    let pressed = if held.is_empty() { 0.0 } else { 1.0 };
    out.push(Meter { label: "Buttons".into(), value: pressed, centred: false, reading, watched: false });
    Some(Meters { title: "What the devices send now".into(), meters: out })
}

fn card(c: Card) -> Entry {
    Entry::Device(Device { id: id(c.key), info: c.info })
}

/// The devices that wait for the player, and those that are done.
fn listed(v: &View) -> (Vec<Card>, Vec<Card>) {
    let all = cards(v.joy, v.b).into_iter().filter(|c| c.info.state != DeviceState::Ignored);
    let (waiting, mut done): (Vec<Card>, Vec<Card>) = all.partition(|c| c.info.state.waits());
    // (The two sticks first: they are gamepads, and no other list has them.)
    done.splice(0..0, sticks::cards(v));
    (waiting, done)
}

fn ignored_cards(v: &View) -> Vec<Card> {
    cards(v.joy, v.b).into_iter().filter(|c| c.info.state == DeviceState::Ignored).collect()
}

impl Controls {
    /// The cards that wait, two at most, and those that are done beside the
    /// rows.
    pub(super) fn waiting_group(&self, v: &View, p: &mut Page) {
        let (list, beside) = listed(v);
        p.devices = beside.into_iter().map(|c| c.info).collect();
        let more = list.len().saturating_sub(CARDS);
        let mut entries: Vec<Entry> = list.into_iter().take(CARDS).map(card).collect();
        if more > 0 {
            let name = format!("{more} more {} to set up", if more == 1 { "device" } else { "devices" });
            entries.push(Entry::Row(Row::link("more-devices", &name, "").help("Set them up, or ignore them.")));
        }
        if !entries.is_empty() {
            p.groups.push(Group::new("", entries));
        }
    }

    /// The page of the devices that wait, or of those ignored.
    pub(super) fn cards_page(&self, ignored: bool, v: &View, p: &mut Page) {
        let list = if ignored { ignored_cards(v) } else { listed(v).0 };
        p.groups = vec![Group::new("", list.into_iter().map(card).collect())];
    }

    /// Every device that is connected, to say of any that it is a wheel or
    /// pedals.
    pub(super) fn every_page(&self, v: &View, p: &mut Page) {
        let on = v.joy.devices(Some(v.b)).into_iter().filter(|d| d.connected);
        let row = |d: crate::joy::DeviceInfo| {
            let name = if d.twins { format!("{} ({})", d.name, d.key.unit) } else { d.name };
            let name: String = name.chars().take(crate::kit::limits::NAME).collect();
            let value = match (d.class, d.listed) {
                (_, Some(k)) => k.kind_text(),
                (Class::Pad, _) => "Gamepad",
                _ => "Unknown controller",
            };
            Row::link(&format!("{ANY}{}", id(d.key)), &name, value).help("Set it up as a wheel, pedals or a shifter.")
        };
        // (The page's room, less the last row.)
        let mut rows: Vec<Row> = on.take(crate::kit::limits::PAGE_ROWS - 1).map(row).collect();
        let missing = Row::info("not-listed", "Not listed?", "Press a button on it");
        rows.push(missing.help(
            "Some devices only show up once they are used. Still not there: the guide to wheels says what to check \
             and how to send us what it is.",
        ));
        let groups = rows.chunks(crate::kit::limits::GROUP_ROWS);
        p.groups = groups.map(|g| Group::new("", g.iter().cloned().map(Entry::Row).collect())).collect();
    }

    /// One of those was chosen: ask what it is, whatever it does now.
    pub(super) fn set_up_any(&mut self, row: &str, v: &mut View) -> Option<Vec<Outcome>> {
        let key = find(v.joy, v.b, row.strip_prefix(ANY)?)?;
        v.joy.mark_seen(key);
        let _ = v.joy.set_ignored(key, false);
        Some(self.ask_what(key, v))
    }

    /// What is seldom needed: the tuning, measuring again, the check.
    pub(super) fn device_groups(&self, v: &View, p: &mut Page) {
        let (list, beside) = listed(v);
        let done: Vec<&Card> = beside.iter().filter(|c| matches!(c.info.state, DeviceState::Ready(_))).collect();
        let mut rows = Vec::new();
        let force = super::force::row(v);
        // (Nothing to tune without a wheel.)
        if setup::steers(v.b.kind()) && list.len() + beside.len() > 0 {
            let turn = super::tune::steering(v).and_then(|t| v.joy.range_of(t.device));
            let lock = v.settings.wheel.lock;
            let lock = turn.map_or(format!("Full lock {lock}°"), |t| format!("Turns {}°, full lock {lock}°", t.0));
            rows.push(Row::link("tuning", "Wheel tuning", &lock).help(
                "How far the wheel turns the car, how finely it steers near the middle, and what the gear lever is.",
            ));
        }
        // (Beside the tuning: both are the wheel's.)
        rows.extend(force);
        let mut again = Vec::new();
        let task = setup::Task::of(v.b.kind());
        for c in done.iter().filter(|c| task.is_some_and(|t| setup::drives(c.key, t, v))) {
            let value = if done.len() > 1 { c.info.name.as_str() } else { "Calibrated" };
            again.push(
                Row::link(&format!("calibrate-{}", id(c.key)), "Calibrate", value)
                    .help("Measure it again, step by step: where it rests and how far it goes."),
            );
        }
        if again.len() == 1 {
            rows.append(&mut again);
        }
        rows.extend(sticks::foot_rows(v));
        let two_sticks = rows.iter().any(|r| r.id == "swap");
        if let Some((_, name)) = v.joy.swappable(v.b).filter(|_| !two_sticks) {
            rows.push(Row::action("swap", "Swap the two", &name, false).help(
                "Two controllers of one model can come up in either order. If each does what the other should, swap them.",
            ));
        }
        if let Some((_, name)) = v.joy.swappable(v.b).filter(|s| v.joy.several(s.0)) {
            rows.push(
                Row::action("which-again", "Which is which", &name, false)
                    .help("If one does what another should: the game asks again, with a press on each."),
            );
        }
        rows.push(Row::link("check", "Controller check", "").help("Every button and axis of a controller, live."));
        let ignored = ignored_cards(v).len();
        if ignored > 0 {
            rows.push(Row::link("ignored-devices", "Ignored devices", &ignored.to_string()).help("Take one back."));
        }
        rows.push(if v.b.kind() == Some(romset::Cabinet::Driving) {
            Row::link(EVERY, "Set up a wheel or pedals", "")
                .help("Every device connected, one reModel does not know too. Not there? Press a button on it.")
        } else {
            Row::info("not-listed", "Not listed?", "Press a button on it")
                .help("Some controllers only show up once they are used.")
        });
        let title = if !sticks::set(v) && done.len() + list.len() == 1 { "This device" } else { "Devices" };
        let group = |title: &str, rows: &[Row]| Group::new(title, rows.iter().cloned().map(Entry::Row).collect());
        p.groups.push(group(title, &rows));
        // Several devices have a group of their own for it.
        for (i, part) in again.chunks(crate::kit::limits::GROUP_ROWS).enumerate() {
            p.groups.push(group(if i == 0 { "Measure again" } else { "" }, part));
        }
    }

    /// Turn to where a device's card is, and say its id; None: it has none
    /// with buttons.
    pub(super) fn show_card(&mut self, key: DeviceKey, v: &View) -> Option<String> {
        self.sub = None;
        if let Some(i) = listed(v).0.iter().position(|c| c.key == key) {
            self.sub = (i >= CARDS).then_some(Sub::Waiting);
        } else if ignored_cards(v).iter().any(|c| c.key == key) {
            self.sub = Some(Sub::Ignored);
        } else {
            return None;
        }
        Some(id(key))
    }

    /// A card's button.
    pub(super) fn device_button(&mut self, card: &str, i: usize, v: &mut View) -> Vec<Outcome> {
        self.quiet(v.joy);
        let Some(c) = cards(v.joy, v.b).into_iter().find(|c| id(c.key) == card) else { return Vec::new() };
        let ignored = c.info.state == DeviceState::Ignored;
        match i {
            0 if !ignored => {
                v.joy.mark_seen(c.key);
                self.start_setup(c.key, false, v)
            }
            _ => {
                let poses = v.joy.devices(None).iter().any(|d| d.key == c.key && d.poses);
                let done = if poses {
                    // It is a gamepad then, and stays one.
                    v.joy.set_class(c.key, Some(Class::Pad))
                } else {
                    v.joy.set_ignored(c.key, !ignored)
                };
                if let Err(e) = done {
                    return vec![toast("device", "Failed:", e.to_string())];
                }
                let mut out = super::save(v);
                if !ignored {
                    out.push(toast("device", "Ignored", c.info.name));
                    // (Its card is gone from here.)
                    self.sub = self.sub.filter(|_| !listed(v).0.is_empty());
                    out.push(Outcome::Focus(if poses { EVERY } else { "ignored-devices" }.into()));
                } else if let Some(id) = self.show_card(c.key, v) {
                    out.push(Outcome::Focus(id));
                }
                out
            }
        }
    }

    /// The first input a device can be set to by hand.
    pub(super) fn first_button(v: &View) -> Option<String> {
        super::binds::rows(v, ClassSel::Named).into_iter().find(|r| !r.analog).map(|r| r.id)
    }
}
