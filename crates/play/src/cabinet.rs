//! One cabinet, several players (docs/play.md, "Players"): the seats of
//! `seats::Seats` read onto the game's controls. Seat N's device reads the
//! game's bindings for player N (`seats::player_bindings`: the pad and keys
//! of player 1's layout on player 2's buttons), and a gamepad has its own
//! gate, sticks and steering filter, as in link play. A game with a single
//! player's controls, or seats left as they start (the keyboard in P1, no
//! pad seated), takes the player's usual path (`App::apply_inputs`) and
//! nothing here.

use crate::controls::{self, Devices, Tuning};
use crate::pad::Gate;
use crate::seats::{self, Seats, Who};
use crate::steer::SteerFilter;
use gilrs::{GamepadId, Gilrs};
use model2::input::{apply_gun, apply_player, held, GunState, PlayerInput, StickCursor};
use romset::{Bindings, StickDirs};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

/// What a seated gamepad keeps between frames (seat N's, by index).
#[derive(Default)]
pub struct Cabinet {
    /// Between each seat's pad and the game: the menu's buttons.
    pub gates: [Gate; seats::MAX],
    dirs: [StickDirs; seats::MAX],
    steer: [SteerFilter; seats::MAX],
    sticks: [StickCursor; seats::MAX],
}

/// The mouse, for the gun games: where it aims in the view, its buttons, and whether it
/// has been moved over the window.
#[derive(Clone, Copy, Default)]
pub struct Mouse {
    pub aim: Option<(f32, f32)>,
    pub buttons: [bool; 2],
    pub used: bool,
}

/// What the player's usual path keeps for the devices no seat holds, and what this frame
/// reads.
pub struct Frame<'a> {
    pub keys: &'a HashSet<KeyCode>,
    /// Presses since the game last read (`controls::Taps`).
    pub taps: &'a controls::Taps,
    pub gilrs: Option<&'a Gilrs>,
    pub seats: &'a Seats<GamepadId>,
    /// The pads the game's bindings name ([`holder`]).
    pub claimed: &'a [GamepadId],
    /// How many players the game seats.
    pub players: usize,
    /// The pad last used that holds no seat: it plays with the keyboard's P1 layout.
    pub loose_pad: Option<GamepadId>,
    pub loose_gate: &'a Gate,
    /// The loose pad's presses since the game last read (`padhub::PadHub::taps`).
    pub loose_taps: &'a std::collections::HashSet<gilrs::Button>,
    pub loose_dirs: &'a mut StickDirs,
    pub loose_steer: &'a mut SteerFilter,
    pub loose_stick: &'a mut StickCursor,
    /// The crosshair goes where a stick points (`stick_aim = point`).
    pub point: bool,
    pub tuning: Tuning,
    /// The named devices, which play for player 1 (None: the menu is open).
    pub joy: Option<&'a crate::joy::Joy>,
    pub wheel: crate::joy::WheelTuning,
    /// The menu is open over the game: the controls are the menu's.
    pub in_menu: bool,
    pub mouse: Mouse,
}

/// Who plays seat `seat` in a game whose bindings name the pads `claimed`: those hold no seat
/// there (they keep it for other games). P1's seat is then the keyboard's, if it has no other.
pub fn holder<I: Copy + PartialEq>(seats: &Seats<I>, seat: usize, claimed: &[I]) -> Option<Who<I>> {
    match seats.held(seat) {
        Some(Who::Pad(id)) if claimed.contains(&id) => {
            (seat == 0 && seats.keyboard_on() && seats.keyboard_seat().is_none()).then_some(Who::Keyboard)
        }
        who => who,
    }
}

/// Whether the seats ask for more than the player's usual path gives: anything but the
/// keyboard in P1 and the other seats empty.
pub fn active<I: Copy + PartialEq>(seats: &Seats<I>, players: usize, claimed: &[I]) -> bool {
    let usual = |s| if s == 0 { Some(Who::Keyboard) } else { None };
    players >= 2 && (0..players).any(|s| holder(seats, s, claimed) != usual(s))
}

impl Cabinet {
    /// Set the game's controls from every device: the keyboard in the seat it holds,
    /// the loose pad in P1, and each seated
    /// pad in its seat.
    pub fn apply(&mut self, bus: &mut model2::bus::Model2Bus, base: &Bindings, f: Frame) {
        let none = HashSet::new();
        let held_by = |seat| holder(f.seats, seat, f.claimed);
        let kb = (0..f.players).find(|&s| held_by(s) == Some(Who::Keyboard));
        let gil = f.gilrs;
        let pad_of = |id: GamepadId| gil.map(|g| g.gamepad(id));
        let tuning = f.tuning;
        // Each source: the seat it plays for (None: the loose devices, player 1's layout).
        let mut sources: Vec<(Option<usize>, Bindings, Devices)> = Vec::new();
        {
            let pad = if f.in_menu { None } else { f.loose_pad.and_then(pad_of) };
            let dirs = controls::read_sticks(f.loose_dirs, pad.as_ref(), tuning);
            let raw = pad.as_ref().map(controls::raw_axes);
            let steer = f.loose_steer.step(raw.as_ref(), tuning);
            let keys = if f.in_menu || kb != Some(0) { &none } else { f.keys };
            sources.push((
                None,
                base.clone(),
                Devices {
                    keys,
                    pad,
                    taps: f.loose_taps,
                    pads: None,
                    gate: f.loose_gate,
                    tuning,
                    dirs,
                    steer,
                    joy: f.joy,
                    wheel: f.wheel,
                },
            ));
        }
        for seat in 0..f.players {
            let (keys, pad, id) = match held_by(seat) {
                Some(Who::Pad(id)) if !f.in_menu => (&none, pad_of(id), Some(id)),
                Some(Who::Keyboard) if seat > 0 && !f.in_menu => (f.keys, None, None),
                _ => continue,
            };
            let dirs = controls::read_sticks(&mut self.dirs[seat], pad.as_ref(), tuning);
            let raw = pad.as_ref().map(controls::raw_axes);
            let steer = self.steer[seat].step(raw.as_ref(), tuning);
            let devices = Devices {
                keys,
                pad,
                taps: f.taps.pad(id),
                pads: None,
                gate: &self.gates[seat],
                tuning,
                dirs,
                steer,
                joy: None,
                wheel: f.wheel,
            };
            sources.push((Some(seat), seats::player_bindings(base, seat), devices));
        }
        let all: Vec<(&Bindings, &dyn PlayerInput)> =
            sources.iter().map(|(_, b, d)| (b, d as &dyn PlayerInput)).collect();
        apply_player(bus, &all);
        let guns = bus.controls.guns.len().min(f.players);
        if guns == 0 {
            return;
        }
        let source = |seat: Option<usize>| sources.iter().find(|s| s.0 == seat);
        for g in 0..guns {
            match held_by(g) {
                // A pad aims its own gun with the sticks.
                Some(Who::Pad(_)) => {
                    // (A gun that is a stick, `rchase2`'s, is aimed by the pad's sticks directly.)
                    if bus.controls.gun_has_stick(g) {
                        continue;
                    }
                    let Some((_, b, d)) = source(Some(g)) else { continue };
                    let mut state = self.sticks[g].update(d, base, f.point);
                    state.reload |= held(d, b.reload(g));
                    apply_gun(bus, g, state);
                }
                // The keyboard's seat is the mouse's; with the keyboard out, the first.
                who if who == Some(Who::Keyboard) || (who.is_none() && g == 0) => {
                    let Some((_, b, d)) = source(if who.is_some() { Some(g) } else { None }).or_else(|| source(None))
                    else {
                        continue;
                    };
                    let reload = held(d, b.reload(g));
                    if f.mouse.used && !f.in_menu && (who == Some(Who::Keyboard) || kb.is_none()) {
                        let [trigger, r] = f.mouse.buttons;
                        apply_gun(bus, g, GunState { at: f.mouse.aim, trigger, reload: r || reload });
                    } else if g == 0 && !bus.controls.gun_has_stick(g) {
                        // No mouse: the loose pad's sticks aim, as in a single player's game.
                        let mut state = f.loose_stick.update(d, base, f.point);
                        state.reload |= reload;
                        apply_gun(bus, g, state);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seats::PadKey;

    fn pad(seats: &mut Seats<u32>, id: u32) {
        seats.sight(id, PadKey { name: format!("pad {id}"), uuid: format!("u{id}"), place: None }, String::new());
    }

    /// The usual path serves the usual seats: the keyboard in P1, nobody else.
    #[test]
    fn seats_as_they_start_take_the_usual_path() {
        let mut s = Seats::<u32>::default();
        assert!(!super::active(&s, 2, &[]));
        pad(&mut s, 1);
        assert!(!super::active(&s, 2, &[]));
        s.join_pad(1, 2);
        assert!(super::active(&s, 2, &[]), "a pad in P2");
        assert!(!super::active(&s, 1, &[]), "a game of one player");
        s.leave(1);
        s.leave(0);
        assert!(super::active(&s, 2, &[]), "the keyboard left");
    }

    /// Two pads of one model (two light guns through one driver) take a seat
    /// each, and each seat keeps its own pad.
    #[test]
    fn two_pads_of_one_model_have_their_own_seats() {
        let mut s = Seats::<u32>::default();
        let key = || PadKey { name: "DualSense".into(), uuid: "same".into(), place: None };
        s.sight(1, key(), String::new());
        s.sight(2, key(), String::new());
        // (The keyboard gives up P1.)
        s.set_keyboard(false);
        s.join_pad(1, 2);
        s.join_pad(2, 2);
        let held = [holder(&s, 0, &[]), holder(&s, 1, &[])];
        assert!(held == [Some(Who::Pad(1)), Some(Who::Pad(2))] || held == [Some(Who::Pad(2)), Some(Who::Pad(1))]);
    }

    /// Pads the game's bindings name hold no seat in it, and have theirs again in the next.
    #[test]
    fn a_pad_the_bindings_name_holds_no_seat() {
        let mut s = Seats::<u32>::default();
        pad(&mut s, 1);
        pad(&mut s, 2);
        s.join_pad(1, 2);
        assert_eq!((holder(&s, 1, &[]), holder(&s, 1, &[1])), (Some(Who::Pad(1)), None));
        assert!(super::active(&s, 2, &[]) && !super::active(&s, 2, &[1]), "the keyboard's usual path");
        assert!(super::active(&s, 2, &[2]), "another's claim takes no seat away");
        // Both seats held by such pads: the keyboard, which holds none, has the coin and start.
        s.leave(0);
        s.join_pad(2, 2);
        assert_eq!(holder(&s, 0, &[1, 2]), Some(Who::Keyboard));
        assert!(!super::active(&s, 2, &[1, 2]));
        assert_eq!((s.held(0), s.held(1)), (Some(Who::Pad(2)), Some(Who::Pad(1))), "kept");
        s.set_keyboard(false);
        assert_eq!(holder(&s, 0, &[1, 2]), None, "the keyboard was told to stay out");
    }
}
