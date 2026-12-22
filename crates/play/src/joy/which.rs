//! Which of several units of one model is which.
//!
//! Units of a model are told apart only by the order they connected
//! (`joy:VID:PID#2`), and that order can differ after a restart or a replug.
//! So a game that binds them differently (a stick for each of Virtual-On's
//! levers) asks once a session: "press a button on the left stick". Until it
//! is answered they give the game nothing, and nothing is guessed. The answer
//! holds for every game until one of them is unplugged.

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
}

impl WhoAsk {
    /// In words, while no page words it.
    pub fn text(&self) -> String {
        format!("Which {} is which? Press a button on the one for: {}", self.name, self.does)
    }
}

#[derive(Default)]
pub(super) struct Which {
    /// The units that are known to be the ones their bindings mean.
    known: BTreeMap<Model, BTreeSet<u8>>,
    /// Models the running game can't have until it is answered.
    unsettled: BTreeSet<Model>,
    /// The question that a press answers now.
    asking: Option<WhoAsk>,
    /// The device that answered, and with what: that press is not the game's.
    quiet: Option<(Id, Element)>,
    /// When the question was last put in words.
    said: Option<Instant>,
}

/// How often the question is said again while it waits.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(5);

impl Joy {
    /// The question that the game of `b` needs answered before its devices
    /// play, if there is one.
    pub fn who(&self, b: &Bindings) -> Option<WhoAsk> {
        self.models().into_iter().find_map(|m| self.who_of(m, b))
    }

    /// The connected models.
    fn models(&self) -> BTreeSet<Model> {
        self.devs.iter().map(|d| d.key.model).collect()
    }

    /// The connected units of a model.
    fn units(&self, m: Model) -> Vec<u8> {
        let mut v: Vec<u8> = self.devs.iter().filter(|d| d.key.model == m).map(|d| d.key.unit).collect();
        v.sort();
        v
    }

    fn who_of(&self, model: Model, b: &Bindings) -> Option<WhoAsk> {
        if self.ignored(model) {
            return None;
        }
        // What is bound to a unit, but for the unit.
        let uses = |unit: u8| {
            let d = self.dev(DeviceKey { model, unit });
            let of = move |s: Slot| {
                b.joy_for(s).iter().filter(move |t| d.is_some_and(|d| d.key == t.device && self.has(d, t)))
            };
            let all = b.slots().iter().flat_map(|&(s, _)| of(s).map(move |t| (s, t.element, t.part)));
            all.collect::<Vec<_>>()
        };
        let known = self.which.known.get(&model);
        let mut open = self.units(model);
        open.retain(|u| !known.is_some_and(|k| k.contains(u)));
        let all: Vec<_> = open.iter().map(|u| uses(*u)).collect();
        if all.windows(2).all(|w| w[0] == w[1]) {
            return None;
        }
        let i = all.iter().position(|u| !u.is_empty())?;
        let roles = all[i].iter().map(|u| Joy::role_of(b, u.0));
        let key = DeviceKey { model, unit: open[i] };
        Some(WhoAsk { model, name: self.name_of(key), unit: open[i], does: does(b, roles.collect()) })
    }

    /// Once a frame, with the bindings of the game that is running: which
    /// models it can't have yet, and the pads that are its bindings' alone
    /// ([`claims`](Self::claims)). `ask`: a press answers the question now
    /// (not while a menu needs those pads).
    pub fn playing(&mut self, b: Option<&Bindings>, ask: bool) -> Vec<Id> {
        let open = |m: &Model| b.is_some_and(|b| self.who_of(*m, b).is_some());
        self.which.unsettled = self.models().into_iter().filter(open).collect();
        let asking = b.filter(|_| ask && !self.busy()).and_then(|b| self.who(b));
        if asking != self.which.asking {
            self.which.said = None;
            self.which.asking = asking;
        }
        let mut v = b.map(|b| self.claims(b)).unwrap_or_default();
        // The other one of a pair may be the one that is meant.
        let pads = self.devs.iter().filter(|d| self.class(d) == Class::Pad);
        v.extend(pads.filter(|d| self.which.unsettled.contains(&d.key.model)).map(|d| d.id));
        v.sort();
        v.dedup();
        v
    }

    /// The question in words, when it is time to say it (again).
    pub fn who_said(&mut self, now: Instant) -> Option<String> {
        let text = self.which.asking.as_ref()?.text();
        let due = self.which.said.is_none_or(|t| now.saturating_duration_since(t) >= AGAIN);
        due.then(|| {
            self.which.said = Some(now);
            text
        })
    }

    /// Not answered: the order they came in stands, until one is unplugged.
    pub fn who_cancel(&mut self, model: Model) {
        let units = self.units(model).into_iter().collect();
        self.which.known.insert(model, units);
        self.which.unsettled.remove(&model);
        self.which.asking = None;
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
        self.capture_cancel();
        self.calibrate_cancel();
    }

    /// The order is known without a question: these were bound just now, to
    /// the units as they are.
    pub(super) fn first_bound(&mut self, model: Model, b: &Bindings) {
        let named = |v: &[JoyToken]| v.iter().any(|t| t.device.model == model);
        let before = b.slots().iter().any(|s| named(b.joy_for(s.0)))
            || self.in_games.values().any(|v| named(v))
            || self.profiles.iter().flat_map(Profile::slots).any(|s| s.1.joy.as_deref().is_some_and(named));
        if !before {
            let units = self.units(model).into_iter().collect();
            self.which.known.insert(model, units);
        }
    }

    /// One of a model was unplugged (`id`): which is which has to be asked again.
    pub(super) fn who_left(&mut self, id: Id, model: Model) {
        self.which.known.remove(&model);
        if self.which.quiet.is_some_and(|q| q.0 == id) {
            self.which.quiet = None;
        }
    }

    /// Whether the game and its menu get nothing from device `id` now: it is
    /// asked about, or its answer is still held.
    pub fn is_kept(&self, id: Id) -> bool {
        self.which.quiet.is_some_and(|q| q.0 == id)
            || self
                .which
                .asking
                .as_ref()
                .is_some_and(|w| self.devs.iter().any(|d| d.id == id && d.key.model == w.model))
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

    /// A value of device `id`, which was `was`: true if it was the
    /// question's, not the game's. A press answers it, a pedal's too (a set
    /// of pedals has no buttons); letting go does not.
    pub(super) fn who_event(&mut self, id: Id, e: Element, v: f32, was: Option<f32>) -> bool {
        let Some(d) = self.devs.iter().find(|d| d.id == id) else { return false };
        let down = self.is_down(d, e, v);
        if let Some(q) = self.which.quiet.filter(|q| q.0 == id) {
            if q.1 == e && !down {
                self.which.quiet = None;
            }
            return true;
        }
        let Some(w) = self.which.asking.clone().filter(|w| w.model == d.key.model) else { return false };
        let here = d.key.unit;
        // (A pedal's first value may be a foot that was there already.)
        let was_up = was.map_or(e.kind != ElementKind::Axis, |w| !self.is_down(d, e, w));
        let known = self.which.known.get(&w.model).is_some_and(|k| k.contains(&here));
        if down && was_up && !known {
            self.exchange(w.model, here, w.unit);
            self.which.known.entry(w.model).or_default().insert(w.unit);
            self.which.quiet = Some((id, e));
            // (`playing` asks for the next, if there is one.)
            self.which.asking = None;
        }
        true
    }
}

/// What a device with these roles is to the player.
fn does(b: &Bindings, all: Vec<RoleRef>) -> String {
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
    let two = b
        .kind()
        .is_some_and(|k| profile::roles(k).any(|(p, r)| p == 2 && !matches!(r, RoleKind::Coin | RoleKind::Start)));
    let player = |r: &RoleRef| r.role().map(|r| r.0);
    if let Some(p) = roles.first().and_then(player).filter(|p| two && roles.iter().all(|r| player(r) == Some(*p))) {
        return format!("Player {p}");
    }
    let mut names: Vec<String> = Vec::new();
    for r in &roles {
        let n = Joy::role_label(b, *r);
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let more = if names.len() > 3 { ", ..." } else { "" };
    format!("{}{more}", names[..names.len().min(3)].join(", "))
}
