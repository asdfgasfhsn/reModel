//! Which of several units of one model is which.
//!
//! Units of a model are told apart only by the order they connected
//! (`joy:VID:PID#2`), and that order can differ after a restart or a replug.
//! So a game that binds them differently (a stick for each of Virtual-On's
//! levers) asks once a session: "press a button on the left stick". Until it
//! is answered they give the game nothing, and nothing is guessed. The answer
//! holds for every game; one that is unplugged alone is known when it is back.

use super::*;
use std::collections::BTreeSet;

/// Which unit is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhoAsk {
    pub model: Model,
    /// The devices' name.
    pub name: String,
    /// The unit of the bindings that is looked for.
    pub unit: u8,
    /// What it does in the game: "Player 1", "Left stick", or its controls.
    pub does: String,
    /// The last press was on something that only the other one has bound:
    /// no answer.
    pub wrong: bool,
}

impl WhoAsk {
    /// In words, while no page words it.
    pub fn text(&self) -> String {
        if self.wrong {
            return format!("That button belongs to the other one. Press another on the one for: {}", self.does);
        }
        format!("Which {} is which? Press a button on the one for: {}", self.name, self.does)
    }
}

/// What answered: an element, or a standard pad's button (its raw numbers
/// say nothing of where a trigger rests).
#[derive(Clone, Copy, PartialEq)]
enum By {
    Raw(Element),
    Pad(gilrs::Button),
}

#[derive(Default)]
pub(super) struct Which {
    /// The units that are known to be the ones their bindings mean.
    known: BTreeMap<Model, BTreeSet<u8>>,
    /// Known ones that were unplugged since. One alone is known when it is
    /// back: the others stayed.
    missing: BTreeMap<Model, BTreeSet<u8>>,
    /// Models the running game can't have until it is answered.
    unsettled: BTreeSet<Model>,
    /// The question that a press answers now.
    asking: Option<Ask>,
    /// The device that answered, and with what: that press is not the game's.
    quiet: Option<(Id, By)>,
    /// The last press answered nothing ([`WhoAsk::wrong`]).
    wrong: bool,
    /// When the question was last put in words.
    said: Option<Instant>,
    /// A capture that begins once it is answered.
    pub(super) waiting: Option<Target>,
}

#[derive(Clone, PartialEq)]
struct Ask {
    who: WhoAsk,
    /// What only another unit has bound. Pressed, it is the other unit or a
    /// wrong button on this one: no answer.
    others: Vec<Element>,
}

/// How often the question is said again while it waits.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(5);

/// What is bound to one unit: where (a slot, or a file's), and which element.
type Uses<P> = Vec<(P, Element, Part)>;

/// Whether one movement can be both.
fn share(a: Element, b: Element) -> bool {
    let device = DeviceKey { model: Model::Name(0), unit: 1 };
    let t = |element| JoyToken { device, element, part: Part::Whole };
    t(a).overlaps(&t(b))
}

/// Which of the units with these uses to ask for; None if they need not be
/// told apart: all bound alike, or each has elements of its own (one wheel
/// that shows as two devices, its axes on one and its buttons on the other).
fn pick<P: PartialEq>(uses: &[Uses<P>]) -> Option<usize> {
    if uses.windows(2).all(|w| w[0] == w[1]) {
        return None;
    }
    let meet = |a: &Uses<P>, b: &Uses<P>| a.iter().any(|x| b.iter().any(|y| share(x.1, y.1)));
    let pairs = || uses.iter().enumerate().flat_map(|(i, a)| uses[i + 1..].iter().map(move |b| (a, b)));
    if uses.iter().all(|u| !u.is_empty()) && !pairs().any(|(a, b)| meet(a, b)) {
        return None;
    }
    uses.iter().position(|u| !u.is_empty())
}

/// The elements that units but `i` have and `i` has not.
fn others<P>(uses: &[Uses<P>], i: usize) -> Vec<Element> {
    let rest = uses.iter().enumerate().filter(|u| u.0 != i).flat_map(|u| u.1);
    rest.map(|u| u.1).filter(|e| !uses[i].iter().any(|u| share(u.1, *e))).collect()
}

impl Joy {
    /// The question that the game of `b` needs answered before its devices
    /// play, if there is one.
    pub fn who(&self, b: &Bindings) -> Option<WhoAsk> {
        self.models().into_iter().find_map(|m| self.who_of(m, b)).map(|a| a.who)
    }

    /// The connected models that are not set aside.
    fn models(&self) -> BTreeSet<Model> {
        self.devs.iter().map(|d| d.key.model).filter(|m| !self.ignored(*m)).collect()
    }

    /// The connected units of a model.
    fn units(&self, m: Model) -> Vec<u8> {
        let mut v: Vec<u8> = self.devs.iter().filter(|d| d.key.model == m).map(|d| d.key.unit).collect();
        v.sort();
        v
    }

    /// Those not known to be the ones their bindings mean.
    fn open(&self, m: Model) -> Vec<u8> {
        let known = self.which.known.get(&m);
        self.units(m).into_iter().filter(|u| !known.is_some_and(|k| k.contains(u))).collect()
    }

    /// Whether `t` is unit `unit`'s and means something of it.
    fn is_of(&self, t: &JoyToken, model: Model, unit: u8) -> bool {
        let key = DeviceKey { model, unit };
        t.device == key && self.dev(key).is_some_and(|d| self.has(d, t))
    }

    /// What is bound to a unit in the game of `b`.
    fn uses(&self, model: Model, unit: u8, b: &Bindings) -> Uses<Slot> {
        let of =
            |s: Slot| b.joy_for(s).iter().filter(|t| self.is_of(t, model, unit)).map(move |t| (s, t.element, t.part));
        b.slots().iter().flat_map(|s| of(s.0)).collect()
    }

    fn who_of(&self, model: Model, b: &Bindings) -> Option<Ask> {
        let open = self.open(model);
        let uses: Vec<_> = open.iter().map(|u| self.uses(model, *u, b)).collect();
        let i = pick(&uses)?;
        let roles = uses[i].iter().map(|u| Joy::role_of(b, u.0)).collect();
        let does = does(roles, b.kind(), |r| Joy::role_label(b, r));
        let name = self.name_of(DeviceKey { model, unit: open[i] });
        Some(Ask { who: WhoAsk { model, name, unit: open[i], does, wrong: false }, others: others(&uses, i) })
    }

    /// The question before something new is bound: a unit's bindings in any
    /// game may be the other's, and what is bound now would go beside them.
    fn who_bound(&self, model: Model, b: &Bindings) -> Option<Ask> {
        let open = self.open(model);
        if open.len() < 2 {
            return None;
        }
        let (uses, say): (Vec<_>, Vec<_>) = self.uses_anywhere(model, &open, b).into_iter().unzip();
        let i = pick(&uses)?;
        let name = self.name_of(DeviceKey { model, unit: open[i] });
        let does = say[i].first().cloned().unwrap_or_default();
        Some(Ask { who: WhoAsk { model, name, unit: open[i], does, wrong: false }, others: others(&uses, i) })
    }

    /// What is bound to each of `units` in any game, and it in words, the
    /// game of `b` first.
    fn uses_anywhere(&self, model: Model, units: &[u8], b: &Bindings) -> Vec<(Uses<String>, Vec<String>)> {
        // Each unit's uses everywhere, and what they are where it says most.
        let of = |unit: u8| {
            let mine = |t: &JoyToken| self.is_of(t, model, unit);
            let here = self.uses(model, unit, b);
            let mut say = Vec::new();
            if !here.is_empty() {
                say.push(does(here.iter().map(|u| Joy::role_of(b, u.0)).collect(), b.kind(), |r| {
                    Joy::role_label(b, r)
                }));
            }
            let mut all: Uses<String> = here.into_iter().map(|(s, e, p)| (format!("{s:?}"), e, p)).collect();
            for (kind, p) in Cabinet::ALL.into_iter().zip(&self.profiles) {
                let slots = p.slots().iter().flat_map(|(s, e)| e.joy.iter().flatten().map(move |t| (s, t)));
                let slots: Vec<_> = slots.filter(|x| mine(x.1)).collect();
                if !slots.is_empty() {
                    let roles = slots.iter().map(|(s, _)| RoleRef::of(s.player, s.role)).collect();
                    let label = |r: RoleRef| r.role().and_then(|r| profile::role_label(r.1)).unwrap_or_default();
                    say.push(does(roles, Some(kind), label));
                }
                all.extend(slots.iter().map(|(s, t)| (format!("{} {}", kind.slug(), s.name()), t.element, t.part)));
            }
            for (game, v) in &self.in_games {
                let v: Vec<_> = v.iter().filter(|x| mine(&x.0)).collect();
                if !v.is_empty() {
                    say.push(few(v.iter().map(|x| x.1.clone())));
                }
                all.extend(v.iter().map(|(t, label)| (format!("{game} {label}"), t.element, t.part)));
            }
            (all, say)
        };
        units.iter().map(|u| of(*u)).collect()
    }

    /// Put a question, or none.
    fn ask(&mut self, ask: Option<Ask>) {
        if ask != self.which.asking {
            (self.which.said, self.which.wrong) = (None, false);
            self.which.asking = ask;
        }
    }

    /// Once a frame, with the bindings of the game that is running: which
    /// models it can't have yet, and the pads that are its bindings' alone
    /// ([`claims`](Self::claims)). `ask`: a press answers the question now
    /// (not while a menu needs those pads).
    pub fn playing(&mut self, b: Option<&Bindings>, ask: bool) -> Vec<Id> {
        let open = |m: &Model| b.is_some_and(|b| self.who_of(*m, b).is_some());
        self.which.unsettled = self.models().into_iter().filter(open).collect();
        // (A capture's own question is `which_first`'s.)
        if self.which.waiting.is_none() {
            let asks = b.filter(|_| ask && !self.busy());
            let of = |b: &Bindings| self.models().into_iter().find_map(|m| self.who_of(m, b));
            let asking = asks.and_then(of);
            self.ask(asking);
        }
        let mut v = b.map(|b| self.claims(b)).unwrap_or_default();
        // The other one of a pair may be the one that is meant.
        let pads = self.devs.iter().filter(|d| self.class(d) == Class::Pad);
        v.extend(pads.filter(|d| self.which.unsettled.contains(&d.key.model)).map(|d| d.id));
        v.sort();
        v.dedup();
        v
    }

    /// The question as it stands.
    fn asked(&self) -> Option<WhoAsk> {
        self.which.asking.as_ref().map(|a| WhoAsk { wrong: self.which.wrong, ..a.who.clone() })
    }

    /// Whether binding something of `model` has to wait for the question.
    pub(super) fn order_open(&self, model: Model, b: &Bindings) -> Result<(), JoyError> {
        match self.who_bound(model, b) {
            Some(a) => Err(JoyError(format!("It is not known yet which {} is which", a.who.name))),
            None => Ok(()),
        }
    }

    /// The question in words, when it is time to say it (again). (Not a
    /// capture's: its page has it.)
    pub fn who_said(&mut self, now: Instant) -> Option<String> {
        let text = self.asked().filter(|_| self.which.waiting.is_none())?.text();
        let due = self.which.said.is_none_or(|t| now.saturating_duration_since(t) >= AGAIN);
        due.then(|| {
            self.which.said = Some(now);
            text
        })
    }

    /// A capture for `target` has to wait for an answer first.
    pub(super) fn ask_before(&mut self, target: Target, b: &Bindings) -> bool {
        let ask = self.models().into_iter().find_map(|m| self.who_bound(m, b));
        let wait = ask.is_some();
        if wait {
            (self.capture, self.cal) = (None, None);
            self.which.waiting = Some(target);
            self.ask(ask);
        }
        wait
    }

    /// Where a capture that waits for an answer is; None once it runs.
    pub(super) fn which_first(&mut self, b: &Bindings, now: Instant) -> Option<CaptureState> {
        let target = self.which.waiting?;
        let ask = self.models().into_iter().find_map(|m| self.who_bound(m, b));
        self.ask(ask);
        if let Some(a) = self.asked() {
            return Some(CaptureState::Which(a));
        }
        if self.which.quiet.is_some() {
            return Some(CaptureState::Waiting { moving: None, let_go: true, again: false });
        }
        self.which.waiting = None;
        self.capture_start(target, b, now);
        None
    }

    /// The capture that waited is given up.
    pub(super) fn which_dropped(&mut self) {
        if self.which.waiting.take().is_some() {
            self.which.asking = None;
        }
    }

    /// Every connected unit of a model is the one its bindings mean.
    fn all_known(&mut self, model: Model) {
        let units = self.units(model).into_iter().collect();
        self.which.known.insert(model, units);
        self.which.missing.remove(&model);
    }

    /// Not answered: the order they came in stands.
    pub fn who_cancel(&mut self, model: Model) {
        self.all_known(model);
        self.which.unsettled.remove(&model);
        self.which.asking = None;
    }

    /// The model of which the game of `b` uses two units for different
    /// things, with its name: [`swap`](Self::swap) exchanges them.
    pub fn swappable(&self, b: &Bindings) -> Option<(Model, String)> {
        self.models().into_iter().find_map(|model| {
            let units = self.units(model);
            let differ = units.windows(2).any(|w| self.uses(model, w[0], b) != self.uses(model, w[1], b));
            differ.then(|| (model, self.name_of(DeviceKey { model, unit: units[0] })))
        })
    }

    /// Exchange the two units of a model (the first two of more): each has
    /// the other's bindings from now on. An answer too.
    pub fn swap(&mut self, model: Model) -> Result<(), JoyError> {
        let units = self.units(model);
        let &[a, b, ..] = &units[..] else { return Err(JoyError("Only one of these is connected".into())) };
        self.exchange(model, a, b);
        self.who_cancel(model);
        Ok(())
    }

    fn exchange(&mut self, model: Model, a: u8, b: u8) {
        for d in self.devs.iter_mut().filter(|d| d.key.model == model) {
            d.key.unit = match d.key.unit {
                u if u == a => b,
                u if u == b => a,
                u => u,
            };
        }
        // What was kept by unit is the other's now.
        self.taps.retain(|t| t.0.model != model);
        self.down.borrow_mut().retain(|t| t.device.model != model);
        (self.capture, self.cal) = (None, None);
    }

    /// The order is known without a question: these are bound just now, to
    /// the units as they are, and nothing told them apart before (none was
    /// bound, or all alike).
    pub(super) fn first_bound(&mut self, model: Model, b: &Bindings) {
        let named = |v: &[JoyToken]| v.iter().any(|t| t.device.model == model);
        let before = b.slots().iter().any(|s| named(b.joy_for(s.0)))
            || self.in_games.values().flatten().any(|t| t.0.device.model == model)
            || self.profiles.iter().flat_map(Profile::slots).any(|s| s.1.joy.as_deref().is_some_and(named));
        let open = self.open(model);
        let alike = || open.len() > 1 && self.uses_anywhere(model, &open, b).windows(2).all(|w| w[0].0 == w[1].0);
        if !before || alike() {
            self.all_known(model);
        }
    }

    /// Device `id` was unplugged.
    pub(super) fn who_left(&mut self, id: Id, key: DeviceKey) {
        if self.which.known.get_mut(&key.model).is_some_and(|k| k.remove(&key.unit)) {
            self.which.missing.entry(key.model).or_default().insert(key.unit);
        }
        if self.which.quiet.is_some_and(|q| q.0 == id) {
            self.which.quiet = None;
        }
    }

    /// A device came, and has the number that was free. If one known unit was
    /// missing and the others stayed, it is that one; of two that left, which
    /// came first says nothing.
    pub(super) fn who_came(&mut self, key: DeviceKey) {
        let one = self.which.missing.get(&key.model).is_some_and(|m| m.len() == 1 && m.contains(&key.unit));
        if one {
            self.which.missing.remove(&key.model);
            self.which.known.entry(key.model).or_default().insert(key.unit);
        }
    }

    /// Whether the game and its menu get nothing from device `id` now: it is
    /// asked about, or its answer is still held.
    pub fn is_kept(&self, id: Id) -> bool {
        let asked = |m: Model| self.which.asking.as_ref().is_some_and(|a| a.who.model == m);
        self.which.quiet.is_some_and(|q| q.0 == id) || self.devs.iter().any(|d| d.id == id && asked(d.key.model))
    }

    /// Whether the game may read device `d`.
    pub(super) fn settled(&self, d: &Dev) -> bool {
        !self.which.unsettled.contains(&d.key.model) && self.which.quiet.is_none_or(|q| q.0 != d.id)
    }

    /// Whether `v` is element `e` of `d` pressed: past half, for an axis of
    /// its calibrated way. (One without a calibration can rest anywhere:
    /// what it does says nothing.)
    fn is_down(&self, d: &Dev, e: Element, v: f32) -> bool {
        match e.kind {
            ElementKind::Axis => self.cal(d.key, e).is_some_and(|c| c.read(Part::Whole, v).abs() > 0.5),
            _ => v.abs() > 0.5,
        }
    }

    /// Element `e` of device `id` was pressed while its model is asked about.
    fn answer(&mut self, id: Id, e: Element, by: By) {
        let Some(a) = self.which.asking.clone() else { return };
        let Some(here) = self.devs.iter().find(|d| d.id == id).map(|d| d.key.unit) else { return };
        let model = a.who.model;
        if !self.open(model).contains(&here) {
            return;
        }
        // A button that only the other has bound: said at once, and asked on.
        if a.others.iter().any(|o| share(*o, e)) {
            (self.which.wrong, self.which.said) = (true, None);
            return;
        }
        self.exchange(model, here, a.who.unit);
        self.which.known.entry(model).or_default().insert(a.who.unit);
        // The last one left is the last one.
        if self.open(model).len() == 1 {
            self.all_known(model);
        }
        self.which.quiet = Some((id, by));
        // (`playing` asks for the next, if there is one.)
        self.which.asking = None;
    }

    /// A value of device `id`, which was `was`: true if it was the
    /// question's, not the game's. A press answers it, a pedal's too (a set
    /// of pedals has no buttons); letting go does not. A standard pad's
    /// answers are [`who_pad`](Self::who_pad)'s.
    pub(super) fn who_event(&mut self, id: Id, e: Element, v: f32, was: Option<f32>) -> bool {
        let Some(d) = self.devs.iter().find(|d| d.id == id) else { return false };
        if !self.is_kept(id) || self.class(d) == Class::Pad {
            return self.is_kept(id);
        }
        let down = self.is_down(d, e, v);
        // (A pedal's first value may be a foot that was there already.)
        let was_up = was.map_or(e.kind != ElementKind::Axis, |w| !self.is_down(d, e, w));
        if let Some(q) = self.which.quiet.filter(|q| q.0 == id) {
            if q.1 == By::Raw(e) && !down {
                self.which.quiet = None;
            }
        } else if down && was_up {
            self.answer(id, e, By::Raw(e));
        }
        true
    }

    /// What a standard pad did, triggers as the buttons they are: true if it
    /// was the question's, and neither the game's nor the menu's. Start and
    /// Select (and the guide button) open the menu and answer nothing.
    pub fn who_pad(&mut self, id: Id, ev: crate::pad::Event) -> bool {
        use crate::pad::Event;
        use gilrs::Button::{Mode, Select, Start};
        if !self.is_kept(id) {
            return false;
        }
        let held = self.which.quiet.is_some_and(|q| q.0 == id);
        match ev {
            Event::Released(b) => {
                if self.which.quiet == Some((id, By::Pad(b))) {
                    self.which.quiet = None;
                }
                false
            }
            Event::Pressed(Start | Select | Mode) if !held => false,
            Event::Pressed(b) if !held => {
                if let Some(p) = PadButton::ALL.into_iter().find(|p| crate::controls::button(*p) == b) {
                    self.answer(id, Element::of_pad_button(p), By::Pad(b));
                }
                true
            }
            _ => true,
        }
    }
}

/// The first few names, once each.
fn few(all: impl Iterator<Item = String>) -> String {
    let mut names: Vec<String> = Vec::new();
    for n in all {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let more = if names.len() > 3 { ", ..." } else { "" };
    format!("{}{more}", names[..names.len().min(3)].join(", "))
}

/// What a device with these roles is to the player.
fn does(all: Vec<RoleRef>, kind: Option<Cabinet>, label: impl Fn(RoleRef) -> String) -> String {
    // (Coin and start say little, unless there is nothing else.)
    let small = |r: &RoleRef| {
        matches!(r.role(), Some((_, RoleKind::Coin | RoleKind::Start | RoleKind::Service | RoleKind::Test)))
    };
    let own: Vec<RoleRef> = all.iter().filter(|r| !small(r)).copied().collect();
    let roles = if own.is_empty() { all } else { own };
    let left = |r: &RoleRef| matches!(r, RoleRef::Role(RoleKind::LeftLever(_) | RoleKind::LeftButton(_)));
    let right = |r: &RoleRef| matches!(r, RoleRef::Role(RoleKind::RightLever(_) | RoleKind::RightButton(_)));
    if roles.iter().all(left) {
        return "Left stick".into();
    }
    if roles.iter().all(right) {
        return "Right stick".into();
    }
    // A cabinet for two: whose they are.
    let two = kind.is_some_and(|k| profile::roles(k).any(|(p, r)| p == 2 && !small(&RoleRef::of(p, r))));
    let player = |r: &RoleRef| r.role().map(|r| r.0);
    if let Some(p) = roles.first().and_then(player).filter(|p| two && roles.iter().all(|r| player(r) == Some(*p))) {
        return format!("Player {p}");
    }
    few(roles.into_iter().map(label))
}
