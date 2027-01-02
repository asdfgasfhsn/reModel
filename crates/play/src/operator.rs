//! Operator mode: walking a game's operator (test) menu with the pad.
//! `docs/play.md`, "Operator (test) menu".
//!
//! The test menu is a cabinet's own, moved with its service and test
//! buttons. From the Esc menu's "Operator menu" row, or Select+X, the
//! player taps `test` (which opens it), then, while the mode is on, the
//! pad's d-pad down is `service` (next) and A is `test` (choose), neither
//! reaching the game's usual bindings; B ends the mode. The keyboard has
//! F1 and F2 all the time. The rest of the pad is the game's.

use crate::look::pal;
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, FontFamily, FontId, Order};
use romset::operator::{Operator, OperatorNav};

use crate::pad::Event;
use crate::theme::{self, Chip};

/// The second Select+X, or a second press of the menu row, must come
/// within this long of the first.
pub const CONFIRM: Duration = Duration::from_secs(3);

/// The frames `test` is held when the mode starts (it opens the test menu).
pub const OPEN_FRAMES: u32 = 5;

/// What the first Select+X says, by the names on the pad in use, on both
/// boards.
pub fn again(pad: crate::controls::PadStyle) -> String {
    use crate::controls::PadStyle;
    let keys = match pad {
        PadStyle::Offset => "Select+X",
        PadStyle::SideBySide => "Share+Square",
    };
    format!("{keys} again: operator menu (ends the game in progress)")
}

/// The operator mode, while it is on.
#[derive(Clone, Debug)]
pub struct Mode {
    /// How the game's test menu is moved.
    pub how: Operator,
    /// Frames `test` is still to be held, to open the menu.
    pub open: u32,
    /// The pad's d-pad down is held: `service`.
    pub service: bool,
    /// The pad's A is held: `test`.
    pub test: bool,
    /// The last input was from the pad (the hint shows its buttons), else
    /// the keyboard's.
    pub pad_used: bool,
}

impl Mode {
    pub fn new(set: &str, pad_used: bool) -> Mode {
        Mode { how: romset::operator::of(set), open: OPEN_FRAMES, service: false, test: false, pad_used }
    }

    /// Whether the pad's d-pad down and A are service and test (not the
    /// game's); false for a game that is moved with its own controls.
    pub fn remaps_pad(&self) -> bool {
        self.how.nav == OperatorNav::ServiceTest
    }

    /// A pad event while the mode is on: d-pad down and A are held as
    /// service and test (the gate keeps them from the game while it is
    /// `Gate::operator`); true if it was B, which ends the mode.
    pub fn pad_event(&mut self, ev: Event) -> bool {
        use gilrs::Button::{DPadDown, East, South};
        self.pad_used = true;
        match ev {
            Event::Pressed(East) => return true,
            Event::Pressed(DPadDown) if self.remaps_pad() => self.service = true,
            Event::Released(DPadDown) => self.service = false,
            Event::Pressed(South) if self.remaps_pad() => self.test = true,
            Event::Released(South) => self.test = false,
            _ => {}
        }
        false
    }

    /// What the switches read for this frame: (service, test). Test is also
    /// held for the first few frames, which opens the game's test menu. Add
    /// to what the keyboard's F1 and F2 read, never take away.
    pub fn switches(&mut self) -> (bool, bool) {
        let open = self.open > 0;
        self.open = self.open.saturating_sub(1);
        (self.service, self.test || open)
    }
}

/// The lines of the hint bar: its first line's words, and chips, and the
/// second line, if any. Which chips by what the player used last.
pub fn hint(how: Operator, pad: bool) -> (Vec<(Chip<'static>, &'static str)>, Option<&'static str>, String) {
    let done = if pad { (Chip::B, "Done") } else { (Chip::Key("Esc"), "Done") };
    let (chips, lead) = match how.nav {
        OperatorNav::ServiceTest if pad => {
            (vec![(Chip::Key("Down"), "Next (Service)"), (Chip::A, "Choose (Test)"), done], None)
        }
        OperatorNav::ServiceTest => {
            (vec![(Chip::Key("F1"), "Next (Service)"), (Chip::Key("F2"), "Choose (Test)"), done], None)
        }
        OperatorNav::Controls => (vec![done], Some("Move with the stick, choose with fire")),
    };
    let mut second = String::new();
    if how.nav == OperatorNav::ServiceTest {
        // (The games write their settings on the way out, not as they change.)
        second.push_str("Choose EXIT to save your changes. ");
    }
    second.push_str("Avoid gun calibration, link and cabinet settings");
    if let Some(note) = how.note {
        second.push_str(". ");
        second.push_str(note);
    }
    (chips, lead, second)
}

/// The hint bar along the bottom of the game's picture (`picture`: x, y,
/// width, height in pixels, if the game has one on show).
pub fn paint(ctx: &egui::Context, mode: &Mode, picture: Option<[f32; 4]>) {
    let s = theme::scale(ctx);
    let ppp = ctx.pixels_per_point();
    let screen = ctx.content_rect();
    let pic = picture.map_or(screen, |[x, y, w, h]| {
        egui::Rect::from_min_size(pos2(x / ppp, y / ppp), vec2(w / ppp, h / ppp)).intersect(screen)
    });
    let (chips, lead, second) = hint(mode.how, mode.pad_used);
    egui::Area::new(egui::Id::unique("remodel-operator-bar"))
        .order(Order::Foreground)
        .interactable(false)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(pic.center().x, pic.bottom() - 18.0 * s))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(pal().ground_at(246))
                .corner_radius(14.0 * s)
                .inner_margin(egui::Margin::symmetric((18.0 * s) as i8, (10.0 * s) as i8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0 * s, 4.0 * s);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("OPERATOR MENU")
                                    .font(FontId::new(15.0 * s, theme::bold()))
                                    .color(pal().yellow),
                            );
                            if let Some(lead) = lead {
                                ui.label(
                                    egui::RichText::new(lead)
                                        .font(FontId::new(16.0 * s, FontFamily::Proportional))
                                        .color(pal().text_2),
                                );
                            }
                            theme::chips(ui, &chips);
                        });
                        ui.label(
                            egui::RichText::new(second)
                                .font(FontId::new(13.0 * s, FontFamily::Proportional))
                                .color(pal().text_dim),
                        );
                    });
                });
        });
}

/// When a first press waits for its second.
pub fn waiting(first: Option<Instant>, now: Instant) -> bool {
    first.is_some_and(|t| now.saturating_duration_since(t) <= CONFIRM)
}

/// Where a board's player is when the operator menu is asked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Playing {
    /// A game runs (not the launcher's preview).
    pub game: bool,
    pub network: bool,
    pub link: bool,
}

/// Why the operator menu can't be started now, if it can't: both boards'
/// rule. A network game or link play has no switch of its own to give the
/// player: one cabinet in its test menu would stall the others. Players
/// set are no reason: a cabinet has one test and service panel whoever
/// plays, and [`set_gates`] remaps every pad, whoever's it is.
pub fn allowed(p: Playing) -> Result<(), &'static str> {
    if !p.game {
        return Err("no game is running");
    }
    if p.network {
        return Err("not in a network game");
    }
    if p.link {
        return Err("not in link play");
    }
    Ok(())
}

/// Operator mode's pad remap on (`mode` remaps the pad) or off on every
/// gate a board has: the player's and each of the hub's pads', so a pad
/// that comes during the mode is no different.
pub fn set_gates<'a>(mode: Option<&Mode>, gates: impl IntoIterator<Item = &'a mut crate::pad::Gate>) {
    let on = mode.is_some_and(Mode::remaps_pad);
    gates.into_iter().for_each(|g| g.operator = on);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second press is asked for by the names on the pad in use.
    #[test]
    fn select_x_is_asked_for_again_by_the_pads_own_names() {
        use crate::controls::PadStyle;
        assert!(again(PadStyle::Offset).starts_with("Select+X again"));
        assert!(again(PadStyle::SideBySide).starts_with("Share+Square again"));
    }

    /// One rule on both boards: not without a game, in a network game, in
    /// link play; players set do not matter.
    #[test]
    fn the_operator_menu_is_refused_only_without_a_game_or_linked() {
        let game = Playing { game: true, ..Default::default() };
        assert_eq!(allowed(game), Ok(()));
        assert!(allowed(Playing { link: true, ..game }).is_err());
        assert!(allowed(Playing { network: true, ..game }).is_err());
        assert!(allowed(Playing::default()).is_err());
    }

    /// Every gate is set and cleared, the player's with the hub's.
    #[test]
    fn operator_mode_takes_every_gate() {
        let mut gates: [crate::pad::Gate; 4] = Default::default();
        let mode = Mode::new("vf3a", true);
        assert!(mode.remaps_pad());
        set_gates(Some(&mode), &mut gates);
        assert!(gates.iter().all(|g| g.operator));
        set_gates(None, &mut gates);
        assert!(gates.iter().all(|g| !g.operator));
    }

    #[test]
    fn the_pad_hint_names_the_pads_buttons_and_the_keyboards_its_keys() {
        let (pad, lead, second) = hint(romset::operator::of("topskatr"), true);
        assert_eq!(lead, None);
        assert_eq!(pad, [(Chip::Key("Down"), "Next (Service)"), (Chip::A, "Choose (Test)"), (Chip::B, "Done")]);
        assert_eq!(second, "Choose EXIT to save your changes. Avoid gun calibration, link and cabinet settings");
        let (keys, _, _) = hint(romset::operator::of("topskatr"), false);
        assert_eq!(
            keys,
            [(Chip::Key("F1"), "Next (Service)"), (Chip::Key("F2"), "Choose (Test)"), (Chip::Key("Esc"), "Done")]
        );
    }

    #[test]
    fn psikyo_games_move_with_the_stick_and_bel_adds_its_note() {
        let (chips, lead, second) = hint(romset::operator::of("zerogun"), true);
        assert!(!second.contains("EXIT"), "{second}");
        assert_eq!(lead, Some("Move with the stick, choose with fire"));
        assert_eq!(chips, [(Chip::B, "Done")]);
        assert!(!Mode::new("zerogun", true).remaps_pad());
        assert!(Mode::new("daytona", true).remaps_pad());
        let (_, _, second) = hint(romset::operator::of("bel"), true);
        assert!(second.ends_with("If nothing happens, try again from the title screen"), "{second}");
    }

    use gilrs::Button;

    /// The frames of a run: the pad's presses, then what service and test read.
    fn frames(mode: &mut Mode, gate: &mut crate::pad::Gate, script: &[Event]) -> Vec<(bool, bool)> {
        script
            .iter()
            .map(|ev| {
                assert!(!mode.pad_event(*ev), "{ev:?}");
                gate.operator = mode.remaps_pad();
                mode.switches()
            })
            .collect()
    }

    #[test]
    fn opening_taps_test_for_five_frames() {
        let mut m = Mode::new("topskatr", true);
        let read: Vec<(bool, bool)> = (0..8).map(|_| m.switches()).collect();
        assert_eq!(read.iter().filter(|r| r.1).count(), OPEN_FRAMES as usize);
        assert!(read[..5].iter().all(|r| r.1) && read[5..].iter().all(|r| !r.1), "{read:?}");
        assert!(read.iter().all(|r| !r.0));
    }

    #[test]
    fn down_is_service_and_a_is_test_and_the_rest_is_the_games() {
        let mut m = Mode::new("topskatr", true);
        m.open = 0;
        let mut g = crate::pad::Gate::default();
        let seen = frames(
            &mut m,
            &mut g,
            &[
                Event::Pressed(Button::DPadDown),
                Event::Released(Button::DPadDown),
                Event::Pressed(Button::South),
                Event::Released(Button::South),
                Event::Pressed(Button::DPadUp),
            ],
        );
        assert_eq!(seen, [(true, false), (false, false), (false, true), (false, false), (false, false)]);
        // Down and A are the switches', not the game's; the rest of the pad is.
        assert!(!g.passes(Button::DPadDown, true) && !g.passes(Button::South, true));
        for b in [Button::DPadUp, Button::DPadLeft, Button::East, Button::West, Button::North, Button::LeftTrigger] {
            assert!(g.passes(b, true), "{b:?}");
        }
        // Held, they stay held; let go, they are gone.
        frames(&mut m, &mut g, &[Event::Pressed(Button::DPadDown)]);
        assert_eq!(m.switches(), (true, false));
        assert_eq!(m.switches(), (true, false));
        frames(&mut m, &mut g, &[Event::Released(Button::DPadDown)]);
        assert_eq!(m.switches(), (false, false));
    }

    #[test]
    fn b_ends_the_mode_and_other_buttons_do_not() {
        let mut m = Mode::new("daytona", true);
        for b in [Button::South, Button::DPadDown, Button::Start, Button::North, Button::West, Button::Select] {
            assert!(!m.pad_event(Event::Pressed(b)), "{b:?}");
        }
        assert!(m.pad_event(Event::Pressed(Button::East)));
    }

    #[test]
    fn a_psikyo_game_keeps_its_pad_for_itself() {
        for id in ["zerogun", "pltkids"] {
            let mut m = Mode::new(id, true);
            m.open = 0;
            let mut g = crate::pad::Gate::default();
            let seen = frames(
                &mut m,
                &mut g,
                &[Event::Pressed(Button::DPadDown), Event::Pressed(Button::South), Event::Released(Button::South)],
            );
            assert!(seen.iter().all(|s| *s == (false, false)), "{id}: {seen:?}");
            assert!(g.passes(Button::DPadDown, true) && g.passes(Button::South, true), "{id}");
            // B still ends it.
            assert!(m.pad_event(Event::Pressed(Button::East)), "{id}");
        }
        // They still tap Test to open the menu.
        let mut m = Mode::new("zerogun", false);
        assert_eq!(m.switches(), (false, true));
    }

    #[test]
    fn a_first_press_waits_three_seconds() {
        let t = Instant::now();
        assert!(!waiting(None, t));
        assert!(waiting(Some(t), t + Duration::from_secs(2)));
        assert!(!waiting(Some(t), t + Duration::from_secs(4)));
    }
}
