//! Which of several units of one model is which.
//!
//! Units of a model are numbered in the order they connect
//! (`joy:VID:PID#2`), and that order can differ after a restart or a replug.
//! So a game that binds them differently (a stick for each of Virtual-On's
//! levers) asks the first time: "press a button on the left stick". Until it
//! is answered they give the game nothing. The answer holds for every game
//! and is kept (`units` in `devices.txt`), with where each unit is plugged in
//! ([`super::place`]): at the next start each has its number again, whatever
//! order they come in. Units that nothing tells apart are
//! taken in the order they came last time, with no question; the Swap row
//! puts a wrong guess right.

use super::place::{Place, Unit};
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
    /// It is a gamepad that is one of two arcade sticks, a lever each.
    pub sticks: bool,
}

impl WhoAsk {
    /// In words, while no page words it.
    pub fn text(&self) -> String {
        if self.wrong {
            return format!("That button belongs to the other one. Press another on the one for: {}", self.does);
        }
        if self.sticks {
            let side = if self.does == LEFT { "left" } else { "right" };
            return format!("Which stick is which? Press a button on the {side} one.");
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
    /// The gamepads' model that was pressed for it.
    pressed: Option<Model>,
    /// Something to say once of the two sticks.
    note: Option<String>,
    /// Models whose units were somewhere else than last time and were taken
    /// by their order: to be said in a game that tells them apart.
    guessed: BTreeSet<Model>,
    /// Models of which one came since [`Joy::settle`].
    unmatched: BTreeSet<Model>,
    /// The model last answered for, until its answers are kept.
    answered: Option<Model>,
    /// Which of the two sticks were there when last looked.
    sticks_were: Option<[bool; 2]>,
}

/// What a device that has only one lever's things is to the player.
const LEFT: &str = "Left stick";
const RIGHT: &str = "Right stick";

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

    #[cfg(test)]
    pub fn key_of(&self, id: Id) -> Option<DeviceKey> {
        self.devs.iter().find(|d| d.id == id).map(|d| d.key)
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
        let key = DeviceKey { model, unit: open[i] };
        let name = self.name_of(key);
        let pad = self.dev(key).is_some_and(|d| self.class(d) == Class::Pad);
        let sticks = pad && [LEFT, RIGHT].contains(&does.as_str());
        Some(Ask { who: WhoAsk { model, name, unit: open[i], does, wrong: false, sticks }, others: others(&uses, i) })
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
        let who = WhoAsk { model, name, unit: open[i], does, wrong: false, sticks: false };
        Some(Ask { who, others: others(&uses, i) })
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
        if b.is_some() {
            self.settle();
        }
        let open = |m: &Model| b.is_some_and(|b| self.who_of(*m, b).is_some());
        self.which.unsettled = self.models().into_iter().filter(open).collect();
        // Nothing more to ask: kept as they are now, those too that needed no question.
        if let Some(m) = self.which.answered.filter(|m| b.is_some() && !self.which.unsettled.contains(m)) {
            self.which.answered = None;
            self.keep_units(m);
        }
        // (A capture's own question is `which_first`'s.)
        if self.which.waiting.is_none() {
            let asks = b.filter(|_| ask && !self.busy());
            let of = |b: &Bindings| self.models().into_iter().find_map(|m| self.who_of(m, b));
            let asking = asks.and_then(of);
            self.ask(asking);
        }
        if let Some((m, name)) = b.filter(|_| ask && !self.which.guessed.is_empty()).and_then(|b| self.swappable(b)) {
            if self.which.guessed.remove(&m) {
                self.which.note = Some(format!(
                    "{name}: which is which is taken as last time. Wrong way round? Swap them in Settings, Controls."
                ));
            }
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
    pub fn order_open(&self, model: Model, b: &Bindings) -> Result<(), JoyError> {
        match self.who_bound(model, b) {
            Some(a) => Err(JoyError(format!("It is not known yet which {} is which", a.who.name))),
            None => Ok(()),
        }
    }

    /// The question in words, when it is time to say it (again). (Not a
    /// capture's: its page has it.)
    pub fn who_said(&mut self, now: Instant) -> Option<String> {
        if let Some(note) = self.which.note.take() {
            return Some(note);
        }
        let text = self.asked().filter(|_| self.which.waiting.is_none())?.text();
        let due = self.which.said.is_none_or(|t| now.saturating_duration_since(t) >= AGAIN);
        due.then(|| {
            self.which.said = Some(now);
            text
        })
    }

    /// What a capture has to ask first. Of gamepads only once one of them is
    /// pressed ([`pad_first`](Self::pad_first)): a wheel is bound without.
    fn capture_ask(&self, b: &Bindings) -> Option<Ask> {
        let pad = |m: Model| self.devs.iter().any(|d| d.key.model == m && self.class(d) == Class::Pad);
        let models = self.models().into_iter().filter(|m| !pad(*m) || self.which.pressed == Some(*m));
        models.into_iter().find_map(|m| self.who_bound(m, b))
    }

    /// A gamepad of `model` was pressed for `target`: true if it has to be
    /// asked about first. The capture waits.
    pub fn pad_first(&mut self, model: Model, target: Target, b: &Bindings) -> bool {
        self.settle();
        if self.who_bound(model, b).is_none() {
            return false;
        }
        self.which.pressed = Some(model);
        self.ask_before(target, b)
    }

    /// A capture for `target` has to wait for an answer first.
    pub(super) fn ask_before(&mut self, target: Target, b: &Bindings) -> bool {
        self.settle();
        let ask = self.capture_ask(b);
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
        let ask = self.capture_ask(b);
        self.ask(ask);
        if let Some(a) = self.asked() {
            return Some(CaptureState::Which(a));
        }
        if self.which.quiet.is_some() {
            return Some(CaptureState::Waiting { moving: None, let_go: true, again: false });
        }
        (self.which.waiting, self.which.pressed) = (None, None);
        self.capture_begin(target, b, now);
        None
    }

    /// The capture that waited is given up.
    pub(super) fn which_dropped(&mut self) {
        self.which.pressed = None;
        if self.which.waiting.take().is_some() {
            self.which.asking = None;
        }
    }

    /// As at the next start of the program.
    #[cfg(test)]
    pub fn forget_session(&mut self) {
        self.which = Which::default();
    }

    /// Every connected unit of a model is the one its bindings mean.
    fn all_known(&mut self, model: Model) {
        let units = self.units(model).into_iter().collect();
        self.which.known.insert(model, units);
        self.which.missing.remove(&model);
        self.keep_units(model);
    }

    /// Where device `d` is, unless another of its model says the same (two
    /// sticks on one board): that tells nothing.
    fn place(&self, d: &Dev) -> Option<Place> {
        let same = |o: &&Dev| o.key.model == d.key.model && o.place == d.place;
        d.place.filter(|_| self.devs.iter().filter(same).count() == 1)
    }

    /// Keep which unit is which for the next start, at once.
    fn keep_units(&mut self, model: Model) {
        let mut here: Vec<&Dev> = self.devs.iter().filter(|d| d.key.model == model).collect();
        here.sort_by_key(|d| d.id);
        let mut units: Vec<Unit> = here.iter().map(|d| (d.key.unit, self.place(d))).collect();
        let Some(key) = here.first().map(|d| d.key) else { return };
        let was = self.file.models.get(&model).map(|k| k.units.clone()).unwrap_or_default();
        // One that is away is still known by its place.
        let away = |w: &&Unit| w.1.is_some() && !units.iter().any(|u| u.0 == w.0 || u.1 == w.1);
        let away: Vec<_> = was.iter().filter(away).copied().collect();
        units.extend(away);
        if units == was || units.len() < 2 {
            return;
        }
        self.known(key).units = units;
        if let Err(e) = self.save_file(DEVICES) {
            println!("controller    {e}");
        }
    }

    /// The units not known yet, in the order they came, and what is
    /// remembered of those that are not here as far as is known.
    fn unmatched(&self, model: Model) -> (Vec<(Id, Option<Place>)>, Vec<Unit>) {
        let known = |u: u8| self.which.known.get(&model).is_some_and(|k| k.contains(&u));
        let was = self.file.models.get(&model).map(|k| k.units.clone()).filter(|u| u.len() > 1).unwrap_or_default();
        let mut open: Vec<_> = self
            .devs
            .iter()
            .filter(|d| d.key.model == model && !known(d.key.unit))
            .map(|d| (d.id, self.place(d)))
            .collect();
        open.sort();
        (open, was.into_iter().filter(|w| !known(w.0)).collect())
    }

    /// Device `id` is unit `unit`.
    fn is_unit(&mut self, model: Model, id: Id, unit: u8) {
        let Some(now) = self.devs.iter().find(|d| d.id == id).map(|d| d.key.unit) else { return };
        if now != unit {
            self.exchange(model, now, unit);
        }
        self.which.known.entry(model).or_default().insert(unit);
        if let Some(m) = self.which.missing.get_mut(&model) {
            m.remove(&unit);
        }
        self.which.missing.retain(|_, m| !m.is_empty());
    }

    /// A unit of `model` came: each that is where one was last time is that
    /// one. (The others wait for [`settle`](Self::settle): more may come.)
    pub(super) fn recall(&mut self, model: Model) {
        let (open, was) = self.unmatched(model);
        for (id, place) in open {
            if let Some(w) = was.iter().find(|w| place.is_some() && w.1 == place) {
                self.is_unit(model, id, w.0);
            }
        }
        self.which.unmatched.insert(model);
    }

    /// The units that no place tells are needed now: the last one left is
    /// the last one, and several are taken in the order they came last time.
    pub(super) fn settle(&mut self) {
        for model in std::mem::take(&mut self.which.unmatched) {
            let (open, was) = self.unmatched(model);
            // (Of several unplugged in this run, which comes first says nothing.)
            let order = open.len() == 1 || !self.which.missing.contains_key(&model);
            if open.is_empty() || open.len() != was.len() || !order {
                continue;
            }
            // Their places told them apart, and they are elsewhere now.
            if open.len() > 1 && was.iter().any(|w| w.1.is_some()) {
                self.which.guessed.insert(model);
            }
            for (o, w) in open.iter().zip(&was) {
                self.is_unit(model, o.0, w.0);
            }
            self.keep_units(model);
        }
    }

    /// Forget which unit is which: it is asked again. (Swapping is enough
    /// for two.)
    pub fn ask_again(&mut self, model: Model) {
        self.which.known.remove(&model);
        self.which.missing.remove(&model);
        self.which.guessed.remove(&model);
    }

    /// Whether the units of the model that [`swappable`](Self::swappable)
    /// names are more than two.
    pub fn several(&self, model: Model) -> bool {
        self.units(model).len() > 2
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
        if a.who.sticks {
            let side = &a.who.does;
            self.which.note =
                Some(format!("{side}: the one you pressed. Wrong way round? Swap the two in Settings, Controls."));
        }
        self.which.quiet = Some((id, by));
        self.which.answered = Some(model);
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
        self.saw(id, ev);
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

/// The two levers' own roles, left beside right.
fn lever_roles() -> impl Iterator<Item = [RoleKind; 2]> {
    use romset::controls::Dir::{Down, Left, Right, Up};
    let levers = [Up, Down, Left, Right].map(|d| [RoleKind::LeftLever(d), RoleKind::RightLever(d)]);
    levers.into_iter().chain([1, 2].map(|n| [RoleKind::LeftButton(n), RoleKind::RightButton(n)]))
}

/// Two arcade sticks that are gamepads, one for each lever of a twin stick
/// cabinet.
impl Joy {
    /// What a standard pad holds now, kept from every event of it.
    fn saw(&mut self, id: Id, ev: crate::pad::Event) {
        use crate::pad::Event;
        use gilrs::Axis as G;
        let Some(d) = self.devs.iter_mut().find(|d| d.id == id) else { return };
        let of = |b| PadButton::ALL.into_iter().find(|p| crate::controls::button(*p) == b);
        match ev {
            Event::Pressed(b) => d.held.extend(of(b).filter(|p| !d.held.contains(p))),
            Event::Released(b) => d.held.retain(|p| Some(*p) != of(b)),
            Event::Axis(a, v) => {
                let (axis, v) = match a {
                    G::LeftStickX => (PadAxis::LeftStickX, v),
                    G::LeftStickY => (PadAxis::LeftStickY, -v),
                    G::RightStickX => (PadAxis::RightStickX, v),
                    G::RightStickY => (PadAxis::RightStickY, -v),
                    _ => return,
                };
                let way = |negative| PadButton::stick_dir(axis, negative);
                d.held.retain(|p| Some(*p) != way(true) && Some(*p) != way(false));
                d.held.extend(way(v < 0.0).filter(|_| v.abs() > 0.6));
            }
        }
    }

    pub fn pad_held(&self, key: DeviceKey) -> &[PadButton] {
        self.dev(key).map_or(&[], |d| &d.held)
    }

    /// The gamepads that are connected and not set aside.
    pub fn gamepads(&self) -> Vec<DeviceKey> {
        let pads = self.devs.iter().filter(|d| self.class(d) == Class::Pad && !self.ignored(d.key.model));
        let mut v: Vec<DeviceKey> = pads.map(|d| d.key).collect();
        v.sort();
        v
    }

    /// A gamepad's name, numbered where there is another of its model.
    pub fn pad_name(&self, key: DeviceKey) -> String {
        let other = |k: DeviceKey| k.model == key.model && k.unit != key.unit;
        let bound = self.profiles.iter().flat_map(Profile::slots).flat_map(|s| s.1.joy.iter().flatten());
        let two = key.unit > 1 || self.devs.iter().any(|d| other(d.key)) || bound.map(|t| t.device).any(other);
        // (One that is away is called as the other of its model is.)
        let same = self.devs.iter().find(|d| d.key.model == key.model);
        let name = same.map_or_else(|| self.name_of(key), |d| d.name.clone());
        if two {
            format!("{name} ({})", key.unit)
        } else {
            name
        }
    }

    /// The gamepad bound by name to each lever of the twin stick game of
    /// `b`, left and right.
    pub fn stick_sides(&self, b: &Bindings) -> [Option<DeviceKey>; 2] {
        if b.kind() != Some(Cabinet::TwinStick) {
            return [None; 2];
        }
        [0, 1].map(|side| {
            let slots = lever_roles().filter_map(|r| Joy::slot(b, RoleRef::Role(r[side])));
            slots.flat_map(|s| b.joy_for(s)).find(|t| t.element.is_pad()).map(|t| t.device)
        })
    }

    /// The tokens a role has here: the game's own, else the kind's.
    fn line(&self, role: RoleKind, b: &Bindings) -> Option<Vec<JoyToken>> {
        let role = RoleRef::Role(role);
        let own = Joy::slot(b, role).and_then(|s| b.joy(s));
        let kind = || self.role_in(b, role).and_then(|r| self.under(b)?.get(r)?.joy.as_deref());
        own.or_else(kind).map(<[_]>::to_vec)
    }

    /// Set a role's tokens for every game of `b`'s kind, and drop what the
    /// game says of it for itself. For the game alone: its own line, and none
    /// is unbound there.
    fn put(&mut self, scope: Scope, role: RoleKind, tokens: Option<Vec<JoyToken>>, b: &mut Bindings) {
        let role = RoleRef::Role(role);
        if scope == Scope::Game {
            if let Some(s) = Joy::slot(b, role) {
                b.set_joy(s, Some(tokens.unwrap_or_default()));
                self.changed(Scope::Game, b);
            }
            return;
        }
        if let Some(s) = Joy::slot(b, role) {
            b.set_joy(s, None);
        }
        if let Some(r) = self.role_in(b, role) {
            self.entry(b, r, |e| e.joy = tokens);
            self.changed(Scope::Kind, b);
        }
    }

    /// Exchange two units, in what `b` and its kind have bound too.
    fn renumber(&mut self, model: Model, units: [u8; 2], b: &mut Bindings, list: &mut [(RoleKind, Vec<JoyToken>)]) {
        let [x, y] = units;
        self.exchange(model, x, y);
        let turn = |t: &mut JoyToken| {
            if t.device.model == model {
                t.device.unit = match t.device.unit {
                    u if u == x => y,
                    u if u == y => x,
                    u => u,
                };
            }
        };
        list.iter_mut().flat_map(|l| &mut l.1).for_each(turn);
        for slot in b.slots().iter().map(|s| s.0).collect::<Vec<_>>() {
            if let Some(mut v) = b.joy(slot).map(<[_]>::to_vec) {
                v.iter_mut().for_each(turn);
                b.set_joy(slot, Some(v));
            }
        }
        if let Some(p) = self.under_mut(b) {
            let all = p.slots().iter().filter_map(|(s, e)| Some((*s, e.joy.clone()?))).collect::<Vec<_>>();
            for (s, mut v) in all {
                v.iter_mut().for_each(turn);
                p.set_joy(s, Some(v));
            }
        }
        self.changed(Scope::Kind, b);
    }

    /// [`set_sticks`](Self::set_sticks), for the kind or for `b`'s game alone.
    pub fn set_sticks_at(&mut self, scope: Scope, list: &[(RoleKind, Vec<JoyToken>)], b: &mut Bindings) {
        let mut list = list.to_vec();
        let now = self.stick_sides(b);
        // Each side's stick: the one in `list`, else the one there already.
        let sides = [0, 1].map(|side| {
            let lever = |r: &RoleKind| lever_roles().any(|p| p[side] == *r);
            let said = list.iter().filter(|l| lever(&l.0)).find_map(|l| l.1.first()).map(|t| t.device);
            let key = said.or(now[side])?;
            self.dev(key).map(|d| (d.id, key.model))
        });
        let mut first = None;
        for (id, model) in sides.into_iter().flatten() {
            let want = if first == Some(model) { 2 } else { 1 };
            first = Some(model);
            let unit = self.devs.iter().find(|d| d.id == id).map_or(want, |d| d.key.unit);
            if unit != want {
                self.renumber(model, [unit, want], b, &mut list);
            }
        }
        for (role, tokens) in &list {
            self.put(scope, *role, (!tokens.is_empty()).then(|| tokens.clone()), b);
        }
        for (id, model) in sides.into_iter().flatten() {
            self.all_known(model);
            // (Its name is kept: it is shown when it is away.)
            if let Some(key) = self.devs.iter().find(|d| d.id == id).map(|d| d.key) {
                self.known(key);
            }
        }
    }

    /// The left stick becomes the right one, and the right the left.
    pub fn swap_sticks(&mut self, b: &mut Bindings) -> Result<(), JoyError> {
        self.swap_sticks_at(Scope::Kind, b)
    }

    /// [`swap_sticks`](Self::swap_sticks), for the kind or for `b`'s game alone.
    pub fn swap_sticks_at(&mut self, scope: Scope, b: &mut Bindings) -> Result<(), JoyError> {
        let [Some(l), Some(r)] = self.stick_sides(b) else { return Err(JoyError("There are no two sticks".into())) };
        if l.model == r.model && (self.dev(l).is_none() || self.dev(r).is_none()) {
            return Err(JoyError("Connect both sticks".into()));
        }
        // (The numbers are every game's: one game alone exchanges its lines.)
        if l.model == r.model && scope == Scope::Kind {
            // They go by their numbers: exchange those.
            self.exchange(l.model, l.unit, r.unit);
            self.who_cancel(l.model);
            return Ok(());
        }
        let other = |d: DeviceKey| {
            if d == l {
                r
            } else if d == r {
                l
            } else {
                d
            }
        };
        // A lever's whole line goes across; Coin and Start stay, and only
        // the sticks' tokens in them change hands.
        let pairs = lever_roles().flat_map(|p| [(p[0], p[1]), (p[1], p[0])]);
        let mut now: Vec<_> = pairs.map(|(to, from)| (to, self.line(from, b))).collect();
        for role in [RoleKind::Coin, RoleKind::Start] {
            let Some(line) = self.line(role, b).filter(|v| v.iter().any(|t| [l, r].contains(&t.device))) else {
                continue;
            };
            now.push((role, Some(line.into_iter().map(|t| JoyToken { device: other(t.device), ..t }).collect())));
        }
        // (All read before any is changed.)
        for (role, tokens) in now {
            self.put(scope, role, tokens, b);
        }
        for model in [l.model, r.model] {
            self.all_known(model);
        }
        Ok(())
    }

    /// Once a frame while the game of `b` plays: note what to say of a stick
    /// that is not there ([`who_said`](Self::who_said) says it).
    pub fn watch_sticks(&mut self, b: &Bindings) {
        let [Some(l), Some(r)] = self.stick_sides(b) else { return };
        let here = [l, r].map(|k| self.dev(k).is_some());
        let was = self.which.sticks_were.replace(here);
        let known = |k: DeviceKey| self.which.known.get(&k.model).is_some_and(|u| u.contains(&k.unit));
        let note = match (was, here) {
            (None, [true, false]) if l.model == r.model && !known(l) => {
                "One of the two sticks is connected. It plays the left lever. Connect the other one too."
            }
            (None, [true, false]) if l.model == r.model => {
                "Only the left stick is connected. Connect the other one too."
            }
            (None, [false, true]) if l.model == r.model => {
                "Only the right stick is connected. Connect the other one too."
            }
            (Some([true, true]), [false, true]) => {
                "Left stick unplugged. The right one plays on. Plug it back in: \
                it is known again, with no question."
            }
            (Some([true, true]), [true, false]) => {
                "Right stick unplugged. The left one plays on. Plug it back in: \
                it is known again, with no question."
            }
            _ => return,
        };
        self.which.note = Some(note.into());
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
