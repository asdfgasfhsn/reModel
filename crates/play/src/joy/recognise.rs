//! What [`wheels`]' table is used for: a device's name, whether reModel
//! speaks of it first, and wheels that pose as gamepads.
//!
//! Only a listed device is spoken of by itself. Any other is there to be set
//! up ("Set up a wheel or pedals" lists every device), but the player says
//! that it is a wheel: a keyboard's side interface looks no different.

use super::wheels::{self, Known, PATIENCE};
use super::{Class, Dev, Joy, JoyError, Setup};
use romset::bindings::joy::{DeviceKey, Model};
use std::time::Instant;

/// Its name in the table, else what the system calls it.
pub fn name(usb: Option<(u16, u16)>, system: String) -> String {
    wheels::known(usb).map_or(system, |k| k.name.to_string())
}

/// The table's row of a model.
pub fn of(m: Model) -> Option<&'static Known> {
    wheels::known(if let Model::Usb(v, p) = m { Some((v, p)) } else { None })
}

impl Joy {
    /// A listed device that is read as a gamepad, which nobody asked for: it
    /// plays as one until the player sets it up.
    pub(super) fn poses(&self, d: &Dev) -> bool {
        let chosen = self.file.models.get(&d.key.model).is_some_and(|k| k.class.is_some());
        !chosen && self.class(d) == Class::Pad && of(d.key.model).is_some_and(Known::offered)
    }

    /// Its id is one a wheel has only until its driver wakes it, and that may
    /// still be about to happen.
    pub(super) fn waking(&self, d: &Dev) -> bool {
        let gone = self.clock.unwrap_or(d.since).saturating_duration_since(d.since);
        of(d.key.model).is_some_and(|k| k.start_up) && gone < PATIENCE
    }

    /// reModel offers to set it up by itself.
    pub(super) fn offers(&self, d: &Dev) -> bool {
        of(d.key.model).is_some_and(Known::offered) && !self.waking(d)
    }

    /// The time, for [`Joy::waking`].
    pub(super) fn time(&mut self, now: Instant) {
        self.clock = Some(self.clock.map_or(now, |c| c.max(now)));
    }

    /// The player sets a gamepad up as a wheel (or pedals): read it as one
    /// from now on. [`Joy::end_setup`] takes it back if nothing came of it.
    pub fn take_as_wheel(&mut self, key: DeviceKey) -> Result<(), JoyError> {
        if self.need(key).map(|d| self.class(d))? == Class::Pad {
            let was = self.file.models.get(&key.model).and_then(|k| k.class);
            self.set_class(key, Some(Class::Named))?;
            self.taken = Some((key, was));
        }
        Ok(())
    }

    /// The set-up ended. A gamepad that got no binding by it is one again:
    /// else it would do nothing at all.
    pub fn end_setup(&mut self) {
        let Some((key, was)) = self.taken.take() else { return };
        if self.setup(key.model, Class::Named, None) == Setup::NotSetUp {
            self.known(key).class = was;
        }
    }

    /// It stays as the player said, set up or not.
    pub fn keep_taken(&mut self) {
        self.taken = None;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::super::*;

    const D: Id = 7;
    const G29: (u16, u16) = (0x046d, 0xc24f);
    const GENERIC: (u16, u16) = (0x046d, 0xc294);

    fn listed() -> Vec<(Element, f32)> {
        vec![(Element::axis(0), 0.0), (Element::button(0x120), 0.0)]
    }

    #[test]
    fn a_listed_wheel_is_named_and_offered_as_it_is_plugged_in() {
        let mut r = Rig::new();
        r.plug_usb(D, G29, "G29 Driving Force Racing Wheel USB", &listed());
        assert_eq!(r.j.devices(None)[0].name, "Logitech G29");
        // Nothing was pressed or turned.
        let n = r.j.notice(None).expect("offered");
        assert_eq!(n.name, "Logitech G29");
        assert!(r.j.notice(None).is_none(), "once");
    }

    #[test]
    fn an_unlisted_device_is_never_spoken_of_first() {
        let mut r = Rig::new();
        let key = r.plug_usb(D, (0x1209, 0x0042), "Handmade wheel", &listed());
        r.set(D, Element::axis(0), 1.0);
        r.set(D, Element::button(0x120), 1.0);
        assert!(r.j.notice(None).is_none());
        // It is there to be set up, by the system's name.
        let d = &r.j.devices(None)[0];
        assert!(d.key == key && d.likely && d.name == "Handmade wheel" && d.setup == Setup::NotSetUp);
        // A hobby id gives a name and no more.
        r.plug_usb(D + 1, (0xf055, 0x0ffb), "FFB", &listed());
        assert!(r.j.notice(None).is_none());
        assert_eq!(r.j.devices(None)[1].name, "MMOS wheel");
    }

    #[test]
    fn a_wheel_that_is_still_waking_is_left_alone() {
        let mut r = Rig::new();
        r.plug_usb(D, GENERIC, "Driving Force", &listed());
        r.wait(4_900);
        r.j.tick(r.now);
        assert!(r.j.notice(None).is_none() && r.j.devices(None)[0].waking);
        // The driver wakes it: it goes, and comes back as itself.
        r.unplug(D);
        r.plug_usb(D + 1, G29, "G29", &listed());
        assert_eq!(r.j.notice(None).unwrap().name, "Logitech G29");
        let left: Vec<_> = r.j.devices(None).into_iter().map(|d| d.name).collect();
        assert_eq!(left, ["Logitech G29"], "nothing is kept of the first id");
        // One that keeps it (the first Driving Force) is offered after all.
        let mut r = Rig::new();
        r.plug_usb(D, GENERIC, "Driving Force", &listed());
        r.wait(5_000);
        r.j.tick(r.now);
        assert_eq!(r.j.notice(None).unwrap().name, "Logitech wheel");
    }

    #[test]
    fn a_wheel_that_poses_as_a_gamepad_is_offered_and_plays_on() {
        let mut r = Rig::new();
        let key = r.pad(D, (0x046d, 0xc262), "Xbox controller");
        let d = &r.j.devices(None)[0];
        assert!(d.poses && d.class == Class::Pad && !r.j.is_named(D));
        assert_eq!(r.j.notice(None).unwrap().name, "Logitech G920");
        // Begun and left with nothing: a gamepad as before.
        r.j.take_as_wheel(key).unwrap();
        assert!(r.j.is_named(D));
        r.j.end_setup();
        assert!(!r.j.is_named(D) && r.j.devices(None)[0].class_override.is_none());
        // With something bound it stays a wheel.
        r.j.take_as_wheel(key).unwrap();
        let token = Token::Joy(JoyToken { device: key, element: Element::axis(0), part: Part::Whole });
        let at = Target { role: RoleRef::Role(RoleKind::Steer), scope: Scope::Kind };
        r.j.bind(&at, token, How::default(), &mut r.b).unwrap();
        r.j.end_setup();
        assert!(r.j.is_named(D));
        // A true gamepad is not offered; one the player calls a pad neither.
        r.pad(D + 1, (0x045e, 0x028e), "Xbox 360 pad");
        assert!(!r.j.devices(None)[1].poses);
        let other = r.pad(D + 2, (0x046d, 0xc26e), "Xbox controller");
        r.j.set_class(other, Some(Class::Pad)).unwrap();
        assert!(!r.j.devices(None)[2].poses && r.j.notice(None).is_none());
    }

    /// Files written before the table: a device already bound is not
    /// offered again, and its stored name does not matter.
    #[test]
    fn stored_devices_and_bindings_go_on_working() {
        let mut r = Rig::new();
        r.j.file = DeviceFile::parse(
            &format!("os = {}\n[046d:c24f]\nname = Old name\na0 = steer min=-1 max=1 centre=0\n", r.j.os),
            r.j.os,
        );
        let key = r.plug_usb(D, G29, "G29 Driving Force", &listed());
        let token = Token::Joy(JoyToken { device: key, element: Element::axis(0), part: Part::Whole });
        let at = Target { role: RoleRef::Role(RoleKind::Steer), scope: Scope::Kind };
        r.j.bind(&at, token, How::default(), &mut r.b).unwrap();
        let d = &r.j.devices(Some(&r.b))[0];
        assert_eq!((d.setup.clone(), d.calibrated), (Setup::Ready, true));
        assert!(r.j.notice(Some(&r.b)).is_none());
    }
}
