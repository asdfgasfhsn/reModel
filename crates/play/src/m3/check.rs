//! The controller check over a Model 3 set (docs/play.md, "Reporting a
//! problem"): the Model 2 player's page and counters (`crate::inputcheck`),
//! fed the same way. While the page is up, the session's pad loop gives
//! the counters every raw gamepad event and the connected pads
//! (`Session::pad`), the window's keys come here ([`Session::check_event`])
//! and never reach the game or the menu (Esc is Done), and after each the
//! game's buttons are read through its bindings
//! (`inputcheck::sample`, the code Model 2's check uses) against a Model 3
//! board's frame.

use super::Session;
use gilrs::Gilrs;
use std::time::Instant;
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

impl Session {
    /// A window event while the controller check may be up: a key is the
    /// check's (true: used up, the game and the menu don't see it), Esc
    /// ends the check as on Model 2. Anything else is the window's as ever.
    pub fn check_event(&mut self, event: &WindowEvent, gilrs: Option<&Gilrs>) -> bool {
        if !self.menu.checking() {
            self.check_keys.clear();
            return false;
        }
        let WindowEvent::KeyboardInput { event, .. } = event else { return false };
        let PhysicalKey::Code(code) = event.physical_key else { return true };
        let pressed = event.state == ElementState::Pressed;
        if pressed && !event.repeat && code == KeyCode::Escape {
            self.menu.check_back();
            self.check_keys.clear();
            if let Some(g) = &self.gpu {
                g.window.request_redraw();
            }
            return true;
        }
        if pressed {
            self.check_keys.insert(code);
        } else {
            self.check_keys.remove(&code);
        }
        let name = crate::controls::code_name(code).map_or_else(|| format!("{code:?}"), str::to_string);
        crate::inputcheck::with(|l| l.key_event(&name, pressed, event.repeat, Instant::now()));
        self.check_sample(gilrs.and_then(|g| self.pad.map(|id| g.gamepad(id))));
        true
    }

    /// What each of the game's buttons holds now, for the check's counters:
    /// the keys held and the pad in use (player 1's), through the bindings,
    /// as the Model 2 player's check reads them.
    pub(super) fn check_sample(&self, pad: Option<gilrs::Gamepad>) {
        let tuning = self.values.tuning.with_feel_bypassed(self.steer_ab);
        crate::inputcheck::sample(
            &self.bindings,
            &self.check_keys,
            pad,
            tuning,
            (None, Default::default()),
            crate::inputcheck::FRAME_M3,
        );
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    /// The check reads a Model 3 set's buttons through its bindings with the
    /// Model 2 check's code: vf3a's punch is held by X (its default key),
    /// short against a Model 3 frame when let go at once.
    #[test]
    fn the_check_reads_a_model_3_sets_buttons_through_its_bindings() {
        let controls = model3::controls::of("vf3a");
        let layout = super::super::binds::Layout::of_set("vf3a", &controls);
        let b = romset::Bindings::defaults(layout.controls);
        let punch = (0..b.controls().buttons.len()).find(|&i| b.controls().buttons[i].name == "punch").unwrap();
        let tuning = crate::controls::Tuning::default();
        let frame = crate::inputcheck::FRAME_M3;
        crate::inputcheck::with(|l| {
            l.on = true;
            l.clear();
        });
        let mut keys = std::collections::HashSet::new();
        crate::inputcheck::sample(&b, &keys, None, tuning, (None, Default::default()), frame);
        keys.insert(KeyCode::KeyX);
        crate::inputcheck::sample(&b, &keys, None, tuning, (None, Default::default()), frame);
        keys.clear();
        crate::inputcheck::sample(&b, &keys, None, tuning, (None, Default::default()), frame);
        let (act, frame_now) = crate::inputcheck::with(|l| (l.acts[punch].clone(), l.frame));
        assert_eq!(act.name, "Punch");
        assert!(act.keys.contains('X'), "{}", act.keys);
        assert_eq!((act.presses, act.short), (1, 1));
        assert_eq!(frame_now, frame);
        crate::inputcheck::with(|l| l.on = false);
    }
}
