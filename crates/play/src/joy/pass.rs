//! Whether wheel force's push test still holds: decided here and nowhere else.
//!
//! The test ties the way the motor pushes to the way the steering reads.
//! Turned round, or read from another axis, what it found no longer holds:
//! the wheel's model has to pass again before it gets force. Everything that
//! binds or clears ends in `Joy::changed`, which looks here, so no road
//! (reversing, measuring again, binding by hand, back to the defaults) is
//! left out.
//!
//! What is changed outside the player (a file edited by hand or copied) no
//! change here can see. For that the pass is kept with the way round it was
//! made for (`wheel_tested_reversed`), and [`Joy::wheel_pass`], which is what
//! the force, its pages and the set-up read, compares the two. A pass from
//! before that was kept has none and counts for steering that is not reversed.
//!
//! What the force does in a game never cancels a pass: a wheel that ran away
//! stops the force (`wheel_force`), and what it passed stands.

use super::{Joy, Side, DEVICES};
use crate::wheel_force::Saved;
use romset::bindings::joy::{Element, JoyToken, Model, Part};
use romset::bindings::{Bindings, Slot};
use romset::controls::RoleKind;
use std::collections::{BTreeMap, HashSet};

/// What steers, by any binding there is: of every kind of cabinet, and in
/// each game's own file.
#[derive(Default)]
pub struct Steering {
    now: HashSet<(Model, Element, Part)>,
    games: BTreeMap<usize, Vec<JoyToken>>,
}

impl Joy {
    /// A game's own bindings are `b`'s: take what steers by them.
    pub(super) fn note_steering(&mut self, b: &Bindings) {
        let own = Joy::slot(b, super::RoleRef::Role(RoleKind::Steer)).filter(|s| matches!(s, Slot::Axis(_)));
        let own = own.and_then(|s| b.joy(s)).map(<[JoyToken]>::to_vec).unwrap_or_default();
        self.steering.games.insert(std::ptr::from_ref(b.controls()) as usize, own);
        self.look_at_steering();
    }

    pub(super) fn look_at_steering(&mut self) {
        let kinds = self.profiles.iter().flat_map(|p| p.slots());
        let kinds = kinds.filter(|(s, _)| s.role == RoleKind::Steer && s.side == Side::Axis);
        let kinds = kinds.flat_map(|(_, e)| e.joy.iter().flatten());
        let all = kinds.chain(self.steering.games.values().flatten());
        self.steering.now = all.map(|t| (t.device.model, t.element, t.part)).collect();
    }

    /// What steers now is not what did (`was`): a wheel it concerns has to
    /// pass its push test again.
    pub(super) fn untest(&mut self, was: &HashSet<(Model, Element, Part)>) {
        let turned: Vec<Model> = was.symmetric_difference(&self.steering.now).map(|s| s.0).collect();
        for model in turned {
            self.cancel(model);
        }
    }

    /// This model has to pass again.
    fn cancel(&mut self, model: Model) {
        if let Some(k) = self.file.models.get_mut(&model).filter(|k| k.wheel.tested) {
            (k.wheel.tested, k.wheel.reversed) = (false, None);
            self.dirty[DEVICES] = true;
        }
    }

    /// The force settings of the wheel that steers by `t`, passed only if the
    /// pass is for steering this way round.
    pub fn wheel_pass(&self, t: &JoyToken) -> Saved {
        self.wheel_saved(t.device).turned(Some(t.part == Part::Inverted))
    }

    pub(super) fn steering_now(&self) -> HashSet<(Model, Element, Part)> {
        self.steering.now.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::super::*;
    use super::*;

    const WHEEL: Id = 1;
    const STEER: RoleRef = RoleRef::Role(RoleKind::Steer);

    fn at(role: RoleRef, scope: Scope) -> Target {
        Target { role, scope }
    }

    /// A wheel that steers and has passed its test.
    fn passed() -> (Rig, DeviceKey) {
        let mut r = Rig::new();
        let key = r.plug_usb(WHEEL, (0x046d, 0xc24f), "G29", &[(Element::axis(0), 0.0), (Element::axis(1), -1.0)]);
        bind(&mut r, key, STEER, Scope::Kind, 0, Part::Whole);
        r.j.set_wheel(key, Saved { on: true, tested: true, ..Saved::default() }).unwrap();
        (r, key)
    }

    fn bind(r: &mut Rig, key: DeviceKey, role: RoleRef, scope: Scope, axis: u16, part: Part) {
        let token = Token::Joy(JoyToken { device: key, element: Element::axis(axis), part });
        r.j.bind(&at(role, scope), token, How { take: true, add: false }, &mut r.b).unwrap();
    }

    #[test]
    fn reversing_the_steering_cancels_the_pass() {
        for scope in [Scope::Kind, Scope::Game] {
            let (mut r, key) = passed();
            r.j.flip(&at(STEER, scope), ClassSel::Named, &mut r.b);
            assert!(!r.j.wheel_saved(key).tested, "{scope:?}");
            // Reversed back it is not passed again by itself.
            r.j.flip(&at(STEER, scope), ClassSel::Named, &mut r.b);
            assert!(!r.j.wheel_saved(key).tested, "{scope:?}");
        }
    }

    #[test]
    fn so_does_another_axis_another_direction_found_and_the_defaults() {
        let (mut r, key) = passed();
        bind(&mut r, key, STEER, Scope::Kind, 2, Part::Whole);
        assert!(!r.j.wheel_saved(key).tested);
        let (mut r, key) = passed();
        r.j.reset_class(ClassSel::Named, &mut r.b);
        assert!(!r.j.wheel_saved(key).tested);
        // Measured again: only if it reads the other way now.
        for (part, kept) in [(Part::Whole, true), (Part::Inverted, false)] {
            let (mut r, key) = passed();
            let found = vec![(cal::Found::Role(RoleKind::Steer), Element::axis(0), part)];
            let s = cal::Summary { found, ..Default::default() };
            r.j.bind_found(key, &s, &mut r.b).unwrap();
            assert_eq!(r.j.wheel_saved(key).tested, kept);
        }
    }

    /// Turned round where the player could not see it (a file edited by hand):
    /// the pass is not for that. A pass from before that was kept is of a time
    /// when nothing turned the steering round.
    #[test]
    fn a_pass_is_not_for_steering_turned_round_in_the_files() {
        for (kept, is, stands) in [
            (Some(false), Part::Whole, true),
            (Some(false), Part::Inverted, false),
            (Some(true), Part::Inverted, true),
            (Some(true), Part::Whole, false),
            (None, Part::Whole, true),
            (None, Part::Inverted, false),
        ] {
            let (mut r, key) = passed();
            bind(&mut r, key, STEER, Scope::Kind, 0, is);
            r.j.set_wheel(key, Saved { on: true, tested: true, reversed: kept, ..Saved::default() }).unwrap();
            let t = JoyToken { device: key, element: Element::axis(0), part: is };
            assert_eq!(r.j.wheel_of(&t).unwrap().1.saved.tested, stands, "{kept:?} {is:?}");
            // And one change in the player cancels it for good, its way round too.
            r.j.flip(&at(STEER, Scope::Kind), ClassSel::Named, &mut r.b);
            assert_eq!(r.j.wheel_saved(key), Saved { on: true, ..Saved::default() });
        }
    }

    #[test]
    fn a_pedal_and_another_wheel_leave_the_pass() {
        let (mut r, key) = passed();
        bind(&mut r, key, RoleRef::Role(RoleKind::Gas), Scope::Kind, 1, Part::Whole);
        r.j.flip(&at(STEER, Scope::Kind), ClassSel::Pad, &mut r.b);
        assert!(r.j.wheel_saved(key).tested);
        // The strength and the rest are kept when it is cancelled.
        r.j.flip(&at(STEER, Scope::Kind), ClassSel::Named, &mut r.b);
        assert_eq!(r.j.wheel_saved(key), Saved { on: true, ..Saved::default() });
    }
}
