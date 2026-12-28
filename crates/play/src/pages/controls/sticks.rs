//! Two arcade sticks that are gamepads, one for each lever of a twin stick
//! cabinet: the steps that ask which is which, and what the page shows of
//! them after. It writes what a binding by the pads' names in
//! `controls/kind-twin-stick.txt` says (docs/play.md, "One particular
//! gamepad").

use super::devices::Card;
use super::{save, toast, Controls, Outcome, View};
use crate::joy::{source::Id, Scope};
use crate::joy::{Joy, RoleRef};
use crate::kit::spec::{DeviceInfo, DeviceState, Entry, Group, Meter, Meters, Page, Row, StepBack, StepBlock, Steps};
use romset::bindings::joy::{DeviceKey, Element, JoyToken, Part};
use romset::bindings::Capture as Pressed;
use romset::controls::{Dir, RoleKind as K};
use romset::{Cabinet, PadButton};

/// The row that starts the steps.
pub const ROW: &str = "sticks";

const HELP: &str = "For a cabinet with one arcade stick for each lever, where each stick shows up as a gamepad. \
    You push each stick up and press its two buttons. The other directions, Coin and Start are filled in.";
const SCOPE: &str = "Set here, it is for all twin stick games.";
const ONE_PAD: &str = "Connect the second stick and press a button on it: this row opens then. One gamepad alone \
    plays both levers, on the Pad tab.";
pub const RESET_HELP: &str = "Unbinds the sticks and every other device bound by name, for all twin stick games. \
    The sticks are ordinary gamepads again. Pad and keyboard bindings stay.";

const SIDE: [&str; 2] = ["Left", "Right"];
const STEP_BUTTONS: [&str; 3] = ["Skip this", "Start again", "Stop here"];

/// The last step's: there is nothing to swap with one stick.
fn done_buttons(v: &View) -> Vec<&'static str> {
    let two = matches!(v.joy.stick_sides(v.b), [Some(_), Some(_)]);
    ["Done", "Swap the two", "Start again"].into_iter().filter(|b| two || *b != "Swap the two").collect()
}

/// What one stick has answered.
#[derive(Clone, Copy, Default)]
struct Stick {
    key: Option<DeviceKey>,
    /// The lever's up, then the trigger and the top button.
    said: [Option<PadButton>; 3],
}

pub struct Sticks {
    /// 0 the left stick, 1 the right, 2 done.
    at: usize,
    /// The lever, the trigger or the top button.
    ask: usize,
    got: [Stick; 2],
    wrong: Option<String>,
    /// Where it was saved, once it is.
    scope: Option<Scope>,
}

/// A direction of a lever, whichever way the pad sends it: the four of the
/// family `up` is of, up first.
fn family(up: PadButton) -> Option<[PadButton; 4]> {
    use PadButton::*;
    [
        [DPadUp, DPadDown, DPadLeft, DPadRight],
        [LeftStickUp, LeftStickDown, LeftStickLeft, LeftStickRight],
        [RightStickUp, RightStickDown, RightStickLeft, RightStickRight],
    ]
    .into_iter()
    .find(|f| f[0] == up)
}

/// "D-pad", "L stick": a lever's family in words.
fn lever_name(up: PadButton) -> &'static str {
    up.label().trim_end_matches(" ↑")
}

fn is_direction(b: PadButton) -> bool {
    use PadButton::*;
    b.is_stick_dir() || matches!(b, DPadUp | DPadDown | DPadLeft | DPadRight)
}

fn roles(side: usize) -> ([K; 4], [K; 2]) {
    let dirs = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
    if side == 0 {
        (dirs.map(K::LeftLever), [1, 2].map(K::LeftButton))
    } else {
        (dirs.map(K::RightLever), [1, 2].map(K::RightButton))
    }
}

/// The role's binding to a gamepad, if it has one.
fn bound(v: &View, role: K) -> Option<JoyToken> {
    let slot = Joy::slot(v.b, RoleRef::Role(role))?;
    v.b.joy_for(slot).iter().copied().find(|t| t.element.is_pad())
}

/// What the game calls an input.
fn called(v: &View, role: K) -> String {
    let rows = v.joy.bindings(v.b);
    let row = rows.into_iter().find(|r| r.role == RoleRef::Role(role));
    let own = row.and_then(|r| r.game_label.filter(|_| v.game.is_some()).or(Some(r.label)));
    own.unwrap_or_default()
}

/// The gamepad is bound to a lever.
pub fn set(v: &View) -> bool {
    v.joy.stick_sides(v.b).iter().any(Option::is_some)
}

fn twin(v: &View) -> bool {
    v.b.kind() == Some(Cabinet::TwinStick)
}

/// The row that starts the steps: greyed without two gamepads.
fn row(v: &View) -> Row {
    let n = v.joy.gamepads().len();
    let value = match (set(v), n) {
        (true, _) => "Set up".to_string(),
        _ => format!("{n} gamepads connected"),
    };
    let mut row = Row::link(ROW, "Set up two sticks", &value).help(HELP);
    // (The first set-up is for the kind wherever it is made.)
    let has = roles(0).0.iter().chain(&roles(1).0).any(|r| v.joy.kind_drives(*r, v.b));
    let scope = if v.game.is_some() && has { "Only for this game." } else { SCOPE };
    row.scope_line = Some(if n < 2 { ONE_PAD } else { scope }.into());
    if n < 2 {
        row = row.unavailable(&format!("Needs two gamepads: {n} connected"));
    }
    row
}

/// The tab's first row, while no stick is set up: with the devices that
/// wait, which have no heading either.
pub fn add_top(v: &View, p: &mut Page) {
    if !twin(v) || set(v) {
        return;
    }
    match p.groups.first_mut() {
        Some(g) if g.title.is_none() => g.entries.insert(0, Entry::Row(row(v))),
        _ => p.groups.insert(0, Group::new("", vec![Entry::Row(row(v))])),
    }
}

/// The rows at the tab's foot, once one is: again, and swap.
pub fn foot_rows(v: &View) -> Vec<Row> {
    if !set(v) {
        return Vec::new();
    }
    let mut out = vec![row(v)];
    if let [Some(l), Some(r)] = v.joy.stick_sides(v.b) {
        let name = if l.model == r.model { pad_model(v, l) } else { String::new() };
        let mut swap = Row::action("swap", "Swap the two", &name, false)
            .help("The left stick becomes the right one, and the right one the left.");
        if l.model == r.model && v.joy.gamepads().iter().filter(|k| **k == l || **k == r).count() < 2 {
            swap = swap.unavailable("Connect both sticks");
        }
        out.push(swap);
    }
    out
}

/// A pad's name with no number.
fn pad_model(v: &View, key: DeviceKey) -> String {
    let name = v.joy.pad_name(key);
    name.strip_suffix(&format!(" ({})", key.unit)).map_or(name.clone(), String::from)
}

/// A card for each stick, the left one first.
pub fn cards(v: &View) -> Vec<Card> {
    let sides = v.joy.stick_sides(v.b);
    let on = v.joy.gamepads();
    let card = |(side, key): (usize, DeviceKey)| {
        let cabinet = [(K::Start, "Start"), (K::Coin, "Coin")];
        let cabinet = cabinet.into_iter().filter(|c| bound(v, c.0).is_some_and(|t| t.device == key)).map(|c| c.1);
        let mut used = vec![format!("{} stick", SIDE[side])];
        used.extend(cabinet.map(String::from));
        let state = if on.contains(&key) { DeviceState::Ready("Ready".into()) } else { DeviceState::NotConnected };
        let info =
            DeviceInfo { name: v.joy.pad_name(key), kind: "Stick · gamepad".into(), used_for: used.join(", "), state };
        Card { key, info }
    };
    sides.into_iter().enumerate().filter_map(|(side, k)| Some((side, k?))).map(card).collect()
}

/// What a pad holds, in words.
fn held(v: &View, key: DeviceKey) -> String {
    match v.joy.pad_held(key) {
        [] => "none held".into(),
        [one] => v.pad.style.name(*one).into(),
        more => format!("{} held", more.len()),
    }
}

/// The buttons the sticks hold, added to `out`'s count of held ones.
pub fn held_names(v: &View) -> Vec<String> {
    let sides = v.joy.stick_sides(v.b).into_iter().flatten();
    sides.flat_map(|k| v.joy.pad_held(k)).map(|b| v.pad.style.name(*b).to_string()).collect()
}

impl Controls {
    /// The steps wait for a press on any gamepad: no pad moves the page, and
    /// keys and the mouse still work it.
    pub fn asks_pads(&self) -> bool {
        self.sticks.as_ref().is_some_and(|s| s.at < 2)
    }

    pub(super) fn start_sticks(&mut self, v: &mut View) -> Vec<Outcome> {
        if v.joy.gamepads().len() >= 2 {
            self.sticks = Some(Sticks { at: 0, ask: 0, got: Default::default(), wrong: None, scope: None });
        }
        Vec::new()
    }

    /// A pad's press or push, while the steps wait.
    pub(super) fn stick_pressed(&mut self, id: Option<Id>, c: &Pressed, v: &mut View) -> Vec<Outcome> {
        let Some(token) = id.and_then(|id| v.joy.pad_token(id, c, false)) else { return Vec::new() };
        let Some(b) = token.element.pad_button() else { return Vec::new() };
        let Some(s) = self.sticks.as_mut().filter(|s| s.at < 2) else { return Vec::new() };
        let (side, ask) = (s.at, s.ask);
        let answer = match ask {
            0 => family(b).is_some(),
            _ => !is_direction(b) && !matches!(b, PadButton::Start | PadButton::Select),
        };
        if !answer {
            return Vec::new();
        }
        let key = token.device;
        let lefts = side == 1 && s.got[0].key == Some(key);
        // The left one was skipped: it is still the one it was.
        let still = side == 1 && s.got[0].key.is_none() && v.joy.stick_sides(v.b)[0] == Some(key);
        let wrong = if still {
            Some("That one is the left stick already. Push the other one.".into())
        } else if lefts && ask == 0 {
            Some("That was the left stick again. Push the other one.".into())
        } else if lefts || s.got[side].key.is_some_and(|k| k != key) {
            Some(format!("That was the other stick. Use the {} one.", SIDE[side].to_lowercase()))
        } else {
            (ask == 2 && s.got[side].said[1] == Some(b))
                .then(|| "That is the trigger again. Press the top button.".into())
        };
        s.wrong = wrong;
        if s.wrong.is_some() {
            return Vec::new();
        }
        s.got[side].key = Some(key);
        s.got[side].said[ask] = Some(b);
        self.next_ask(v)
    }

    fn next_ask(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(s) = &mut self.sticks else { return Vec::new() };
        s.wrong = None;
        s.ask += 1;
        if s.ask < 3 {
            return Vec::new();
        }
        (s.at, s.ask) = (s.at + 1, 0);
        if s.at < 2 {
            return Vec::new();
        }
        self.write_sticks(v)
    }

    /// Both were asked: bind what was said, and what follows from it.
    fn write_sticks(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(s) = &self.sticks else { return Vec::new() };
        if s.got.iter().all(|g| g.key.is_none()) {
            return Vec::new();
        }
        let was = v.joy.stick_sides(v.b);
        let line = |v: &View, role: K| {
            let slot = Joy::slot(v.b, RoleRef::Role(role));
            slot.map_or(Vec::new(), |s| v.b.joy_for(s).to_vec())
        };
        let mut list: Vec<(K, Vec<JoyToken>)> = Vec::new();
        for (side, got) in s.got.iter().enumerate() {
            let (lever, buttons) = roles(side);
            let Some(device) = got.key else {
                // Left as it was, but not on the stick that is now the other.
                let other = s.got[1 - side].key;
                for role in lever.into_iter().chain(buttons) {
                    let old = line(v, role);
                    if old.iter().any(|t| Some(t.device) == other) {
                        list.push((role, old.into_iter().filter(|t| Some(t.device) != other).collect()));
                    }
                }
                continue;
            };
            let token = |b| JoyToken { device, element: Element::of_pad_button(b), part: Part::Whole };
            // What was skipped of an answered one is unbound.
            let ways = got.said[0].and_then(family);
            list.extend(
                lever.into_iter().enumerate().map(|(i, r)| (r, ways.map(|w| token(w[i])).into_iter().collect())),
            );
            list.extend(buttons.into_iter().zip(&got.said[1..]).map(|(r, b)| (r, b.map(token).into_iter().collect())));
            if side == 0 {
                let sticks = [Some(device), s.got[1].key, was[0], was[1]];
                for (role, b) in [(K::Coin, PadButton::Select), (K::Start, PadButton::Start)] {
                    // (What another device has bound stays beside it.)
                    let mut all = vec![token(b)];
                    all.extend(line(v, role).into_iter().filter(|t| !sticks.contains(&Some(t.device))));
                    list.push((role, all));
                }
            }
        }
        // Sticks are part of this machine: a kind that has none of them yet
        // gets them, wherever they were set up.
        let asked = s.got.iter().enumerate().filter_map(|(side, got)| Some((side, got.key?)));
        let first = asked.clone().all(|(_, key)| !v.joy.kind_uses(key, v.b))
            || asked.clone().all(|(side, _)| roles(side).0.iter().all(|r| !v.joy.kind_drives(*r, v.b)));
        let scope = if first { Scope::Kind } else { super::writes(v.game) };
        v.joy.set_sticks_at(scope, &list, v.b);
        if let Some(s) = &mut self.sticks {
            s.scope = Some(scope);
        }
        save(v)
    }

    /// One of the step's buttons.
    pub(super) fn stick_button(&mut self, i: usize, v: &mut View) -> Vec<Outcome> {
        let Some(s) = &mut self.sticks else { return Vec::new() };
        let buttons = if s.at < 2 { STEP_BUTTONS.to_vec() } else { done_buttons(v) };
        match buttons.get(i).copied() {
            Some("Skip this") => self.next_ask(v),
            Some("Start again") if v.joy.gamepads().len() < 2 => {
                vec![toast("sticks", "Connect the second stick:", "press a button on it, then start again")]
            }
            Some("Start again") => self.start_sticks(v),
            Some("Swap the two") => self.swap_sticks(v),
            Some(_) => self.leave_sticks(v),
            None => Vec::new(),
        }
    }

    /// Exchange the two, from the page or the last step.
    pub(super) fn swap_sticks(&mut self, v: &mut View) -> Vec<Outcome> {
        // On the last step, where the two were just saved.
        let just = self.sticks.as_ref().and_then(|s| s.scope);
        match v.joy.swap_sticks_at(just.unwrap_or_else(|| super::writes(v.game)), v.b) {
            Ok(()) => {
                // (The last step lists what was pressed by side.)
                if let Some(s) = &mut self.sticks {
                    s.got.swap(0, 1);
                }
                let mut out = save(v);
                out.push(toast("which", "Swapped", "the two sticks"));
                out
            }
            Err(e) => vec![toast("which", "Failed:", e.to_string())],
        }
    }

    /// Out of the steps. Before the end nothing was changed.
    pub(super) fn leave_sticks(&mut self, v: &View) -> Vec<Outcome> {
        let done = self.sticks.take().is_some_and(|s| s.at == 2);
        // What was set is shown from the left lever on.
        let up = Joy::slot(v.b, RoleRef::Role(roles(0).0[0])).filter(|_| done && set(v));
        vec![Outcome::Focus(up.map_or(ROW.into(), |s| format!("device.{}", v.b.slot_name(s))))]
    }

    /// A stick that had answered is gone: end, with nothing changed.
    pub(super) fn poll_sticks(&mut self, v: &View) -> Vec<Outcome> {
        let Some(s) = self.sticks.as_ref().filter(|s| s.at < 2) else { return Vec::new() };
        let on = v.joy.gamepads();
        if s.got.iter().filter_map(|g| g.key).all(|k| on.contains(&k)) && on.len() >= 2 {
            return Vec::new();
        }
        let mut out = self.leave_sticks(v);
        out.push(toast("sticks", "Stopped:", "a stick was unplugged. Nothing was changed"));
        out
    }

    /// The step shown now.
    pub(super) fn stick_steps(&self, s: &Sticks, v: &View) -> Steps {
        let names = |side: usize| {
            let (lever, buttons) = roles(side);
            (lever.map(|r| called(v, r)), buttons.map(|r| called(v, r)))
        };
        let info = |name: &str, value: &str| Entry::Row(Row::info(&format!("found-{name}"), name, value));
        let mut steps = Steps {
            back: StepBack::Leave,
            heading: "Set up".into(),
            steps: ["Left stick", "Right stick", "Done"].map(String::from).to_vec(),
            at: s.at,
            who: "Twin sticks".into(),
            ..Steps::default()
        };
        if s.at == 2 {
            self.done_step(s, v, &mut steps, names, info);
            return steps;
        }
        let side = SIDE[s.at].to_lowercase();
        let (_, [shot, dash]) = names(s.at);
        let (prompt, lead) = match s.ask {
            0 => (
                format!("Push the {side} stick up"),
                if s.at == 0 {
                    "The stick you push becomes the left one. Down, left and right are taken from the same lever."
                        .into()
                } else {
                    "Down, left and right are taken from the same lever.".into()
                },
            ),
            1 => (
                format!("Press the {side} stick's trigger"),
                format!("The game calls it {shot}. Next is the button on top, {dash}."),
            ),
            _ => (
                format!("Press the {side} stick's top button"),
                if s.at == 0 {
                    format!("The game calls it {dash}. Next is the right stick.")
                } else {
                    format!("The game calls it {dash}. It is the last one.")
                },
            ),
        };
        steps.prompt = prompt;
        steps.warn = s.wrong.is_some();
        steps.lead = s.wrong.clone().unwrap_or(lead);
        let meter = |key: DeviceKey| {
            let holds = !v.joy.pad_held(key).is_empty();
            Meter {
                label: v.joy.pad_name(key),
                value: if holds { 1.0 } else { 0.0 },
                centred: false,
                reading: held(v, key),
                watched: holds && s.wrong.is_some(),
            }
        };
        let mut meters: Vec<Meter> = v.joy.gamepads().into_iter().map(meter).collect();
        meters.truncate(crate::kit::limits::GROUP_ROWS);
        let meters = Meters { title: "What the gamepads send now".into(), meters };
        let mut found = Vec::new();
        for (i, got) in s.got.iter().enumerate() {
            let (_, buttons) = names(i);
            let all = [format!("{} lever", SIDE[i]), buttons[0].clone(), buttons[1].clone()];
            for (ask, name) in all.into_iter().enumerate() {
                let value = match (got.said[ask], got.key) {
                    (Some(b), Some(key)) if ask == 0 => format!("{} · {}", lever_name(b), v.joy.pad_name(key)),
                    (Some(b), _) => v.pad.style.name(b).into(),
                    _ if (i, ask) == (s.at, s.ask) => "waiting".into(),
                    _ if (i, ask) < (s.at, s.ask) => "skipped".into(),
                    _ => String::new(),
                };
                found.push(info(&name, &value));
            }
        }
        steps.columns = vec![vec![StepBlock::Meters(meters)], vec![StepBlock::Rows(Group::new("Found so far", found))]];
        steps.buttons = STEP_BUTTONS.map(String::from).to_vec();
        steps.note = "Each step moves on by itself. Gamepads answer here and do not move this page: the keyboard \
            or mouse works the buttons."
            .into();
        steps.answers = true;
        steps
    }

    /// The last step, read from the bindings as they are.
    fn done_step(
        &self,
        s: &Sticks,
        v: &View,
        steps: &mut Steps,
        names: impl Fn(usize) -> ([String; 4], [String; 2]),
        info: impl Fn(&str, &str) -> Entry,
    ) {
        let text = |role: K, named: bool| {
            let Some(t) = bound(v, role) else { return "Not set".to_string() };
            let b = t.element.pad_button().map_or("Set", |b| v.pad.style.name(b));
            if named {
                format!("{b} · {}", v.joy.pad_name(t.device))
            } else {
                b.to_string()
            }
        };
        let (mut presses, mut filled) = (Vec::new(), Vec::new());
        for side in 0..2 {
            let ((lever, buttons), (ways, two)) = (names(side), roles(side));
            // (Only what was pressed: a skipped one is not listed.)
            let said = s.got[side].said.map(|b| b.is_some());
            if said[0] {
                presses.push(info(&lever[0], &text(ways[0], true)));
            }
            let pressed = buttons.iter().zip(two).zip(&said[1..]).filter(|x| *x.1);
            presses.extend(pressed.map(|((n, r), _)| info(n, &text(r, false))));
            if !said[0] {
                continue;
            }
            let rest = bound(v, ways[0]).and_then(|t| t.element.pad_button()).and_then(family);
            let value = rest.map_or("Not set".to_string(), |f| format!("{} ↓ ← →, the same lever", lever_name(f[0])));
            // "Left down, left, right": the first by name, the others by their way.
            let way = |n: &str| n.rsplit(' ').next().unwrap_or_default().to_string();
            filled.push(info(&format!("{}, {}, {}", lever[1], way(&lever[2]), way(&lever[3])), &value));
        }
        for (role, name) in [(K::Start, "Start"), (K::Coin, "Coin")] {
            let value = bound(v, role).map_or("Not set".to_string(), |t| {
                let b = t.element.pad_button().map_or("Set", |b| v.pad.style.name(b));
                let side = v.joy.stick_sides(v.b).iter().position(|k| *k == Some(t.device));
                side.map_or(b.to_string(), |s| format!("{b} on the {} stick", SIDE[s].to_lowercase()))
            });
            filled.push(info(name, &value));
        }
        if presses.is_empty() {
            presses.push(info("Nothing", "skipped"));
        }
        let sides = v.joy.stick_sides(v.b);
        steps.prompt = match sides {
            [Some(_), Some(_)] => "Both sticks are set",
            [None, None] => "Nothing was set",
            _ => "One stick is set",
        }
        .into();
        steps.lead = match (s.scope, v.game) {
            (Some(Scope::Game), Some(game)) => format!("Saved for {game}. Other games stay as they were."),
            (Some(_), _) => "Saved for every twin stick game. In other games they stay ordinary gamepads.".into(),
            (None, _) => "For every twin stick game. In other games they stay ordinary gamepads.".into(),
        };
        steps.columns = vec![
            vec![StepBlock::Rows(Group::new("From your presses", presses))],
            vec![StepBlock::Rows(Group::new("Filled in", filled))],
        ];
        steps.buttons = done_buttons(v).into_iter().map(String::from).collect();
        if matches!(sides, [Some(l), Some(r)] if l.model == r.model) {
            steps.note = "The two sticks are the same model, so they can't be told apart after a restart. Once a \
                session the game asks: press a button on the left one."
                .into();
        }
    }
}
