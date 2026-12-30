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
        let all_of: Vec<Source> = sources.iter().map(|(seat, b, d)| (*seat, b, d as &dyn PlayerInput)).collect();
        let all: Vec<(&Bindings, &dyn PlayerInput)> = all_of.iter().map(|&(_, b, d)| (b, d)).collect();
        apply_player(bus, &all);
        let held: Vec<_> = (0..f.players).map(held_by).collect();
        let pointer = Pointer { mouse: f.mouse, in_menu: f.in_menu, point: f.point };
        aim_guns(&mut self.sticks, bus, base, &held, &all_of, f.loose_stick, pointer);
    }

    /// Draw no seat's crosshair until its pad is used again.
    pub fn hide_sights(&mut self) {
        self.sticks.iter_mut().for_each(StickCursor::hide);
    }

    /// Pointing, whether seat `seat`'s gun is aimed with the right stick.
    pub fn points_right(&self, seat: usize) -> bool {
        self.sticks.get(seat).is_some_and(StickCursor::points_right)
    }

    /// Where the sticks aim the guns, for their crosshairs, each with its
    /// player (0 for the first): the seated pads' guns, and player 1's when
    /// the loose pad (`loose`, its cursor) aims it. Only those whose pad has
    /// been used to aim ([`StickCursor::shown`]).
    pub fn sights<I: Copy + PartialEq>(
        &self,
        controls: &romset::Controls,
        held_by: &[Option<Who<I>>],
        loose: Option<&StickCursor>,
        mouse: Mouse,
    ) -> Vec<((f32, f32), usize)> {
        let kb = held_by.iter().position(|w| *w == Some(Who::Keyboard));
        let pointer = Pointer { mouse, in_menu: false, point: false };
        let guns = controls.guns.len().min(held_by.len());
        let at = |(g, &who): (usize, &Option<Who<I>>)| {
            if controls.gun_has_stick(g) {
                return None;
            }
            match who {
                Some(Who::Pad(_)) => Some(&self.sticks[g]).filter(|c| c.shown()).map(|c| (c.at, g)),
                who if g == 0 && !mouse_aims(who, kb, &pointer) => loose.filter(|c| c.shown()).map(|c| (c.at, g)),
                _ => None,
            }
        };
        held_by.iter().enumerate().take(guns).filter_map(at).collect()
    }
}

/// The guns, after the other controls: each seat's pad aims its own seat's
/// gun (`held`: who plays each seat), the mouse the keyboard's, and with no
/// mouse the loose pad's stick player 1's. `sources`: the devices by the
/// seat they play for (None: the loose ones), each with its bindings.
fn aim_guns<I: Copy + PartialEq>(
    sticks: &mut [StickCursor; seats::MAX],
    bus: &mut model2::bus::Model2Bus,
    base: &Bindings,
    held_by: &[Option<Who<I>>],
    sources: &[Source<'_>],
    loose_stick: &mut StickCursor,
    pointer: Pointer,
) {
    let kb = held_by.iter().position(|w| *w == Some(Who::Keyboard));
    let guns = bus.controls.guns.len().min(held_by.len());
    let source = |seat: Option<usize>| sources.iter().find(|s| s.0 == seat);
    for (g, &who) in held_by.iter().enumerate().take(guns) {
        match who {
            // A pad aims its own gun with the sticks.
            Some(Who::Pad(_)) => {
                // (A gun that is a stick, `rchase2`'s, is aimed by the pad's sticks directly.)
                if bus.controls.gun_has_stick(g) {
                    continue;
                }
                let Some(&(_, b, d)) = source(Some(g)) else { continue };
                let mut state = sticks[g].update(d, base, pointer.point);
                state.reload |= held(d, b.reload(g));
                apply_gun(bus, g, state);
            }
            // The keyboard's seat is the mouse's; with the keyboard out, the first.
            who if who == Some(Who::Keyboard) || (who.is_none() && g == 0) => {
                let Some(&(_, b, d)) = source(if who.is_some() { Some(g) } else { None }).or_else(|| source(None))
                else {
                    continue;
                };
                let reload = held(d, b.reload(g));
                if mouse_aims(who, kb, &pointer) {
                    let [trigger, r] = pointer.mouse.buttons;
                    apply_gun(bus, g, GunState { at: pointer.mouse.aim, trigger, reload: r || reload });
                } else if g == 0 && !bus.controls.gun_has_stick(g) {
                    // No mouse: the loose pad's sticks aim, as in a single player's game.
                    let mut state = loose_stick.update(d, base, pointer.point);
                    state.reload |= reload;
                    apply_gun(bus, g, state);
                }
            }
            _ => {}
        }
    }
}

/// One source of [`aim_guns`]: the seat, its bindings, its devices.
type Source<'a> = (Option<usize>, &'a Bindings, &'a dyn PlayerInput);

/// How the guns are pointed this frame.
#[derive(Clone, Copy)]
struct Pointer {
    mouse: Mouse,
    in_menu: bool,
    /// The sticks point (`stick_aim = point`).
    point: bool,
}

/// Whether the mouse aims the gun of a seat `who` holds (`kb`: the keyboard's seat).
fn mouse_aims<I: PartialEq>(who: Option<Who<I>>, kb: Option<usize>, p: &Pointer) -> bool {
    p.mouse.used && !p.in_menu && (who == Some(Who::Keyboard) || kb.is_none())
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

    /// A pad as `aim_guns` reads it: a stick and a button.
    struct Gun {
        stick: (f32, f32),
        fire: bool,
    }

    impl PlayerInput for Gun {
        fn key(&self, _: &str) -> bool {
            false
        }
        fn pad_button(&self, b: romset::PadButton) -> bool {
            self.fire && b == romset::PadButton::South
        }
        fn pad_axis(&self, a: romset::PadAxis) -> f32 {
            match a {
                romset::PadAxis::LeftStickX => self.stick.0,
                romset::PadAxis::LeftStickY => self.stick.1,
                _ => 0.0,
            }
        }
    }

    /// Two pads of one model, seated: each points its own gun and fires its
    /// own trigger, whichever order they were connected in, and each has its
    /// own crosshair.
    #[test]
    fn two_seated_pads_of_one_model_aim_their_own_guns() {
        for ids in [[1u32, 2], [2, 1]] {
            let mut s = Seats::<u32>::default();
            let key = || PadKey { name: "DualSense".into(), uuid: "same".into(), place: None };
            ids.iter().for_each(|&id| {
                s.sight(id, key(), String::new());
            });
            s.set_keyboard(false);
            ids.iter().for_each(|&id| {
                s.join_pad(id, 2);
            });
            // Pad 1 points up and left and fires; pad 2 down and right.
            let pads = [Gun { stick: (-1.0, -1.0), fire: true }, Gun { stick: (1.0, 1.0), fire: false }];
            let held: Vec<_> = (0..2).map(|seat| holder(&s, seat, &[])).collect();
            let of = |seat: usize| match held[seat] {
                Some(Who::Pad(id)) => &pads[id as usize - 1],
                who => panic!("{who:?}"),
            };
            let game = &romset::games::BEL;
            let chips = vec![Vec::new(); game.files.len()];
            let roms = romset::RomSet { game, program: vec![0; 0x1000], chips, sources: Vec::new() };
            let mut bus = model2::bus::Model2Bus::new(&roms);
            let base = Bindings::defaults(bus.controls);
            let second = seats::player_bindings(&base, 1);
            let sources: [Source; 2] = [(Some(0), &base, of(0)), (Some(1), &second, of(1))];
            let (mut cab, mut loose) = (Cabinet::default(), StickCursor::default());
            let pointer = Pointer { mouse: Mouse::default(), in_menu: false, point: true };
            // At rest first: no crosshair, until each pad's own stick moves.
            let still = [Gun { stick: (0.0, 0.0), fire: false }, Gun { stick: (0.0, 0.0), fire: false }];
            let rest: [Source; 2] = [(Some(0), &base, &still[0]), (Some(1), &second, &still[1])];
            aim_guns(&mut cab.sticks, &mut bus, &base, &held, &rest, &mut loose, pointer);
            assert!(cab.sights(bus.controls, &held, None, Mouse::default()).is_empty());
            let one: [Source; 2] = [(Some(0), &base, &still[0]), sources[1]];
            aim_guns(&mut cab.sticks, &mut bus, &base, &held, &one, &mut loose, pointer);
            let seen: Vec<_> = cab.sights(bus.controls, &held, None, Mouse::default()).iter().map(|s| s.1).collect();
            assert_eq!(seen, [1]);
            aim_guns(&mut cab.sticks, &mut bus, &base, &held, &sources, &mut loose, pointer);
            let guns = bus.controls.guns;
            for seat in 0..2 {
                let Some(Who::Pad(id)) = held[seat] else { panic!() };
                let at = if id == 1 { (0.0, 0.0) } else { (1.0, 1.0) };
                let romset::GunSource::Analog { x, y } = guns[seat].source else { panic!() };
                let (rx, ry) = guns[seat].raw(at.0, at.1);
                assert_eq!((bus.analog[x as usize], bus.analog[y as usize]), (rx.min(255) as u8, ry.min(255) as u8));
                let fire = bus.controls.button(guns[seat].trigger).unwrap();
                assert_eq!(bus.inputs[fire.port as usize] & fire.bit == 0, id == 1, "seat {seat}");
                assert_eq!(cab.sights(bus.controls, &held, None, Mouse::default())[seat], (at, seat));
            }
        }
    }

    /// The loose pad's crosshair is player 1's, and only while no seated pad
    /// or mouse aims that gun.
    #[test]
    fn the_loose_pads_sight_is_player_ones() {
        let c = &romset::games::HOTD.controls;
        let mut cab = Cabinet::default();
        let mut loose = StickCursor::default();
        let held_two = [Some(Who::Keyboard), Some(Who::Pad(1))];
        assert!(cab.sights(c, &held_two, Some(&loose), Mouse::default()).is_empty(), "no pad used yet");
        // Every pad's stick pushed once.
        let base = Bindings::defaults(c);
        let pushed = Gun { stick: (1.0, 0.0), fire: false };
        cab.sticks.iter_mut().chain([&mut loose]).for_each(|s| {
            s.update(&pushed, &base, false);
        });
        let mouse = |used| Mouse { used, ..Mouse::default() };
        let of = |held: [Option<Who<u32>>; 2], used| {
            let sights = cab.sights(c, &held, Some(&loose), mouse(used));
            sights.iter().map(|s| s.1).collect::<Vec<_>>()
        };
        let (kb, pad) = (Some(Who::Keyboard), Some(Who::Pad(1)));
        assert_eq!(of([kb, pad], false), [0, 1]);
        assert_eq!(of([kb, pad], true), [1]);
        assert_eq!(of([pad, kb], true), [0]);
        assert_eq!(of([None, pad], true), [1]);
        assert!(cab.sights(&romset::games::RCHASE2.controls, &[pad, pad], None, mouse(false)).is_empty());
        cab.hide_sights();
        assert!(cab.sights(c, &[pad, pad], None, mouse(false)).is_empty());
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
