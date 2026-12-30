//! The devices onto a game's controls (docs/play.md, "Players"). Which player
//! a device plays is [`Players::plays`]'s to say; here each player's devices
//! become one source of the game's inputs: their buttons together, the sticks,
//! pedals and aim of the one in charge, read with the player's bindings (the
//! game's one layout: player 2's takes the keys and pad buttons of player 1's
//! counterparts, [`player_bindings`]).

use crate::controls::{self, Devices, PadButtons, Tuning};
use crate::padhub::PadHub;
use crate::players::{self, Ctx, Players, Who};
use crate::steer::SteerFilter;
use gilrs::{GamepadId, Gilrs};
use model2::input::{apply_gun, apply_player, held, GunState, PlayerInput, StickCursor};
use romset::bindings::{Bindings, Slot, Value};
use romset::{Controls, PadButton, StickDirs};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

/// What each player's controls keep between frames (player N's, by index).
#[derive(Default)]
pub struct Cabinet {
    dirs: [StickDirs; players::MAX],
    pub steer: [SteerFilter; players::MAX],
    sticks: [StickCursor; players::MAX],
}

/// The mouse, for the gun games: where it aims in the view, its buttons, and whether it
/// has been over the window.
#[derive(Clone, Copy, Default)]
pub struct Mouse {
    pub aim: Option<(f32, f32)>,
    pub buttons: [bool; 2],
    pub there: bool,
}

/// What this frame reads.
pub struct Frame<'a> {
    /// The keys held, and those pressed since the game last read.
    pub keys: &'a HashSet<KeyCode>,
    /// The gamepads' buttons, each through its own gate.
    pub hub: &'a PadHub<GamepadId>,
    pub gilrs: Option<&'a Gilrs>,
    pub players: &'a Players<GamepadId>,
    pub ctx: Ctx<'a, GamepadId>,
    /// The named devices (None: the menu is open).
    pub joy: Option<&'a crate::joy::Joy>,
    pub wheel: crate::joy::WheelTuning,
    pub tuning: Tuning,
    /// The crosshair goes where a stick points (`stick_aim = point`).
    pub point: bool,
    /// The menu is open over the game: the controls are the menu's.
    pub in_menu: bool,
    pub mouse: Mouse,
}

/// No keys.
static NO_KEYS: std::sync::LazyLock<HashSet<KeyCode>> = std::sync::LazyLock::new(HashSet::new);

impl Cabinet {
    /// Set one cabinet's controls from every player's devices. Returns what
    /// player 1's pad read, and what steering made of it (`--stick-log`).
    pub fn apply(
        &mut self,
        bus: &mut model2::bus::Model2Bus,
        base: &Bindings,
        f: &Frame,
    ) -> Option<([f32; 8], [f32; 8])> {
        let n = f.ctx.players.min(players::MAX);
        let set = f.players.is_set(&f.ctx);
        let second = set && n > 1 && f.players.describe(1, &f.ctx).is_some();
        let seats = if set { n } else { 1 };
        let mut sources: Vec<(usize, Bindings, Devices)> = Vec::new();
        for p in 0..seats {
            sources.push((p, own_bindings(base, p, set, second), self.devices(p, base, f)));
        }
        let cabinet = cabinet_keys(base, f);
        let mut all: Vec<(&Bindings, &dyn PlayerInput)> =
            sources.iter().map(|(_, b, d)| (b, d as &dyn PlayerInput)).collect();
        if let Some((b, d)) = &cabinet {
            all.push((b, d));
        }
        apply_player(bus, &all);
        let guns: Vec<Source> = sources.iter().map(|(p, b, d)| (*p, b, d as &dyn PlayerInput)).collect();
        let aims: Vec<_> = (0..n).map(|p| f.players.aim(p, &f.ctx)).collect();
        let mouse = if f.in_menu { Mouse::default() } else { f.mouse };
        aim_guns(&mut self.sticks, bus, base, &aims, &guns, mouse, f.point);
        let (_, _, first) = sources.first()?;
        Some((controls::raw_axes(first.pad.as_ref()?), first.steer))
    }

    /// Player `p`'s machine of a split screen: its own cabinet's player 1.
    pub fn apply_machine(&mut self, p: usize, bus: &mut model2::bus::Model2Bus, base: &Bindings, f: &Frame) {
        let devices = self.devices(p, base, f);
        let cabinet = cabinet_keys(base, f).filter(|_| p == 0);
        let mut all: Vec<(&Bindings, &dyn PlayerInput)> = vec![(base, &devices)];
        if let Some((b, d)) = &cabinet {
            all.push((b, d));
        }
        apply_player(bus, &all);
    }

    /// Player `p`'s devices as they read this frame.
    pub fn devices<'a>(&mut self, p: usize, base: &Bindings, f: &Frame<'a>) -> Devices<'a> {
        let pad = match f.players.in_charge(p, &f.ctx) {
            Some(Who::Pad(id)) if !f.in_menu => f.gilrs.map(|g| g.gamepad(id)),
            _ => None,
        };
        let dirs = controls::read_sticks(&mut self.dirs[p], pad.as_ref(), f.tuning);
        let raw = pad.as_ref().map(controls::raw_axes);
        let steer = self.steer[p].step(raw.as_ref(), f.tuning);
        let mine = f.players.pads_of(p, &f.ctx);
        let keys = !f.in_menu && f.players.plays(Who::Desk, &f.ctx) == Some(p);
        // A named device plays for the player it is; with nothing set, for the
        // machine the usual path drives.
        let joy_ids = (f.players.is_set(&f.ctx) || p > 0).then(|| mine.iter().map(|&id| id.into()).collect());
        let pads = mine.iter().filter(|_| !f.in_menu).map(|&id| (id, pad_only(f, base, id))).collect();
        Devices {
            keys: if keys { f.keys } else { &NO_KEYS },
            pad,
            buttons: Some(PadButtons { hub: f.hub, pads }),
            tuning: f.tuning,
            dirs,
            steer,
            joy: f.joy,
            mine: joy_ids,
            wheel: f.wheel,
        }
    }

    /// Draw no crosshair until its pad is used again.
    pub fn hide_sights(&mut self) {
        self.sticks.iter_mut().for_each(StickCursor::hide);
    }

    /// Pointing, whether player `p`'s gun is aimed with the right stick.
    pub fn points_right(&self, p: usize) -> bool {
        self.sticks.get(p).is_some_and(StickCursor::points_right)
    }

    /// Where the sticks aim the guns, for their crosshairs, each with its
    /// player (0 for the first). `aims`: what aims each player's gun. Only
    /// those whose pad has been used to aim ([`StickCursor::shown`]).
    pub fn sights<I>(&self, controls: &Controls, aims: &[Option<Who<I>>]) -> Vec<((f32, f32), usize)> {
        let guns = controls.guns.len().min(aims.len());
        let by_pad = |&g: &usize| matches!(aims[g], Some(Who::Pad(_))) && !controls.gun_has_stick(g);
        let shown = (0..guns).filter(by_pad).map(|g| (g, &self.sticks[g])).filter(|c| c.1.shown());
        shown.map(|(g, c)| (c.at, g)).collect()
    }
}

/// Which of pad `id`'s buttons are its own: all, or for one the game's
/// controls name, its Start and Select (the player's Start and Coin) unless
/// those are bound too.
fn pad_only(f: &Frame, base: &Bindings, id: GamepadId) -> Option<[bool; 2]> {
    f.ctx.claimed.contains(&id).then(|| {
        let free = |b| !f.joy.is_some_and(|j| j.claims_button(base, id.into(), b));
        [free(PadButton::Start), free(PadButton::Select)]
    })
}

/// The keyboard's Coin, Service and Test are the cabinet's: they work whoever
/// plays. A source for those its player does not have already.
fn cabinet_keys<'a>(base: &Bindings, f: &Frame<'a>) -> Option<(Bindings, Devices<'a>)> {
    let at = f.players.plays(Who::Desk, &f.ctx);
    if !f.players.is_set(&f.ctx) || !f.players.desk_on() || f.in_menu || at == Some(0) {
        return None;
    }
    let names: &[&str] = if at.is_none() { &["coin1", "service", "test"] } else { &["service", "test"] };
    let devices = Devices {
        keys: f.keys,
        pad: None,
        buttons: None,
        tuning: f.tuning,
        dirs: StickDirs::default(),
        steer: [0.0; 8],
        joy: None,
        mine: None,
        wheel: f.wheel,
    };
    Some((only(base, names), devices))
}

/// `base` with nothing bound but the buttons `names`.
fn only(base: &Bindings, names: &[&str]) -> Bindings {
    let mut b = base.clone();
    let c = base.controls();
    let none = || Value::Inputs(Vec::new());
    for (i, button) in c.buttons.iter().enumerate() {
        if !names.contains(&button.name) {
            b.set(Slot::Button(i), none());
        }
        b.set_joy(Slot::Button(i), Some(Vec::new()));
    }
    for i in 0..c.analogs.len() {
        b.set(Slot::Axis(i), Value::Axis(romset::bindings::Axis::NONE));
        b.set(Slot::Neg(i), none());
        b.set(Slot::Pos(i), none());
        b.set_joy(Slot::Axis(i), Some(Vec::new()));
    }
    b
}

/// Player `p`'s bindings on one cabinet. With players set (`set`), a named
/// device plays the player it is, whichever player its binding names; with a
/// second player set (`second`), their Start, Coin and buttons are theirs
/// alone.
fn own_bindings(base: &Bindings, p: usize, set: bool, second: bool) -> Bindings {
    let mut b = player_bindings(base, p);
    if !set {
        return b;
    }
    let c = base.controls();
    for (i, button) in c.buttons.iter().enumerate() {
        if second && p == 0 && is_second(c, button.name) {
            b.set(Slot::Button(i), Value::Inputs(Vec::new()));
        }
        let Some(two) = counterpart(c, button.name) else { continue };
        let Some(j) = c.buttons.iter().position(|x| x.name == two) else { continue };
        if p > 1 {
            continue;
        }
        let (one, two) = (Slot::Button(i), Slot::Button(j));
        let mut both = base.joy_for(one).to_vec();
        both.extend(base.joy_for(two).iter().filter(|t| !base.joy_for(one).contains(t)));
        if !both.is_empty() {
            let (to, from) = if p == 0 { (one, two) } else { (two, one) };
            b.set_joy(to, Some(both));
            b.set_joy(from, Some(Vec::new()));
        }
    }
    b
}

/// One player of [`aim_guns`]: their number, bindings and devices.
type Source<'a> = (usize, &'a Bindings, &'a dyn PlayerInput);

/// The guns, after the other controls: each player's gun is aimed by what is
/// in charge of it (`aims`), the mouse or a pad's sticks.
fn aim_guns<I: Copy>(
    sticks: &mut [StickCursor; players::MAX],
    bus: &mut model2::bus::Model2Bus,
    base: &Bindings,
    aims: &[Option<Who<I>>],
    sources: &[Source<'_>],
    mouse: Mouse,
    point: bool,
) {
    let guns = bus.controls.guns.len().min(aims.len());
    for &(g, b, d) in sources.iter().filter(|s| s.0 < guns) {
        let reload = held(d, b.reload(g));
        if matches!(aims[g], Some(Who::Desk)) && mouse.there {
            let [trigger, r] = mouse.buttons;
            apply_gun(bus, g, GunState { at: mouse.aim, trigger, reload: r || reload });
        } else if !bus.controls.gun_has_stick(g) {
            // (A gun that is a stick, `rchase2`'s, is aimed by the pad's sticks directly.)
            let mut state = sticks[g].update(d, base, point);
            state.reload |= reload;
            apply_gun(bus, g, state);
        }
    }
}

/// The keys of the game's keyboard layout in a few words ("Arrows, X V Z"), for the
/// keyboard's line on a seat.
pub fn keys_summary(base: &Bindings) -> String {
    let c = base.controls();
    let mut arrows = false;
    let mut keys: Vec<String> = Vec::new();
    for (i, b) in c.buttons.iter().enumerate() {
        if counterpart(c, b.name).is_none() && !is_second(c, b.name) || matches!(b.name, "coin1" | "start") {
            continue;
        }
        for input in base.button(i) {
            let romset::bindings::Input::Key(k) = input else { continue };
            if k.starts_with("Arrow") {
                arrows = true;
            } else {
                let short = k.strip_prefix("Key").or_else(|| k.strip_prefix("Digit")).unwrap_or(k).to_string();
                if !keys.contains(&short) && !is_second(c, b.name) {
                    keys.push(short);
                }
            }
        }
    }
    keys.truncate(4);
    match (arrows, keys.is_empty()) {
        (true, false) => format!("Arrows, {}", keys.join(" ")),
        (true, true) => "Arrows".to_string(),
        (false, _) => keys.join(" "),
    }
}

/// The button of player 2 that stands for `name`, a button of player 1's, if the game
/// has one: `punch` and `punch2`, `sw1` and `sw1_2`, `coin1` and `coin2`.
pub fn counterpart(controls: &Controls, name: &str) -> Option<&'static str> {
    let has = |n: &str| controls.buttons.iter().find(|b| b.name == n).map(|b| b.name);
    if let Some(n) = has(&format!("{name}_2")) {
        return Some(n);
    }
    if let Some(n) = has(&format!("{name}2")) {
        return Some(n);
    }
    // (Only these count down from 1: `view1` and `view2` are two views, not two players.)
    name.strip_suffix('1').filter(|stem| matches!(*stem, "coin" | "trigger")).and_then(|stem| has(&format!("{stem}2")))
}

/// Whether `name` is the player-2 half of a pair.
fn is_second(controls: &Controls, name: &str) -> bool {
    controls.buttons.iter().any(|b| counterpart(controls, b.name) == Some(name))
}

/// How many players one cabinet of the game seats: 2 if it has a second player's own
/// controls (more than a coin and a start button, or a second gun), else 1.
pub fn cabinet_players(controls: &Controls) -> usize {
    let extra = controls
        .buttons
        .iter()
        .filter_map(|b| counterpart(controls, b.name).map(|c| (b.name, c)))
        .any(|(n, _)| !matches!(n, "coin1" | "start"));
    if extra || controls.guns.len() > 1 {
        2
    } else {
        1
    }
}

/// The bindings the device in seat `player` (0-based) reads: the game's own with every
/// player-1 button's keys and pad buttons given to its player-`player+1` counterpart
/// (the player's own bindings of that counterpart, if they changed any, are kept),
/// and the player-1 buttons themselves let go. Seat 0 reads the bindings as they are.
/// Only two players are in the manifests; seats beyond them read nothing.
pub fn player_bindings(base: &Bindings, player: usize) -> Bindings {
    let mut b = base.clone();
    if player == 0 {
        return b;
    }
    let c = base.controls();
    let none = || Value::Inputs(Vec::new());
    for (i, button) in c.buttons.iter().enumerate() {
        let slot = Slot::Button(i);
        if is_second(c, button.name) {
            if player > 1 {
                b.set(slot, none());
            }
            continue;
        }
        let two = counterpart(c, button.name).filter(|_| player == 1);
        if let Some(j) = two.and_then(|t| c.buttons.iter().position(|x| x.name == t)) {
            if base.is_default(Slot::Button(j)) {
                if let Some(v) = base.get(slot).cloned() {
                    b.set(Slot::Button(j), v);
                }
            }
        }
        // (What has no player-2 half, a test or service switch, is player 1's.)
        b.set(slot, none());
        b.set_joy(slot, Some(Vec::new()));
    }
    for i in 0..c.analogs.len() {
        b.set(Slot::Axis(i), Value::Axis(romset::bindings::Axis::NONE));
        b.set(Slot::Neg(i), none());
        b.set(Slot::Pos(i), none());
        b.set_joy(Slot::Axis(i), Some(Vec::new()));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game with a second player's buttons pairs them one to one, and a pair's
    /// second is never itself the first of another.
    #[test]
    fn players_two_buttons_pair_with_players_ones() {
        for g in romset::games::ALL {
            let c = &g.controls;
            let mut seen = Vec::new();
            for b in c.buttons {
                let Some(two) = counterpart(c, b.name) else { continue };
                assert!(!seen.contains(&two), "{}: {two} is the counterpart of two buttons", g.id);
                assert!(counterpart(c, two).is_none(), "{}: {two} pairs on", g.id);
                assert!(b.port <= 3, "{}", g.id);
                seen.push(two);
            }
        }
        let vf = &romset::games::find("vf2").unwrap().controls;
        assert_eq!(counterpart(vf, "punch"), Some("punch2"));
        assert_eq!(counterpart(vf, "coin1"), Some("coin2"));
        assert_eq!(counterpart(vf, "start"), Some("start2"));
        assert_eq!(counterpart(vf, "test"), None);
        let bb = &romset::games::find("dynabb97").unwrap().controls;
        assert_eq!(counterpart(bb, "sw1"), Some("sw1_2"));
        assert_eq!(counterpart(bb, "sw2"), Some("sw2_2"));
    }

    #[test]
    fn how_many_a_cabinet_seats() {
        let n = |id: &str| cabinet_players(&romset::games::find(id).unwrap().controls);
        assert_eq!((n("vf2"), n("doa"), n("dynabb97"), n("lastbrnx"), n("vcop"), n("hotd")), (2, 2, 2, 2, 2, 2));
        assert_eq!((n("daytona"), n("topskatr")), (1, 1));
        let two: Vec<&str> =
            romset::games::ALL.iter().filter(|g| cabinet_players(&g.controls) == 2).map(|g| g.id).collect();
        let want = ["hotd", "bel", "dynabb97", "doa", "fvipers", "schamp", "vstriker", "lastbrnx", "vf2", "vcop"];
        assert!(want.iter().all(|w| two.contains(w)), "{two:?}");
    }

    fn held_by(b: &Bindings, name: &str) -> Vec<romset::bindings::Input> {
        let c = b.controls();
        let i = c.buttons.iter().position(|x| x.name == name).unwrap();
        b.button(i).to_vec()
    }

    /// Seat 2 of Virtua Fighter 2 reads the pad and keys of player 1's controls for
    /// player 2's, and nothing for player 1's.
    #[test]
    fn seat_two_drives_player_twos_controls_with_player_ones_layout() {
        use romset::bindings::Input;
        let vf = &romset::games::find("vf2").unwrap().controls;
        let base = Bindings::defaults(vf);
        let seat1 = player_bindings(&base, 1);
        assert_eq!(held_by(&seat1, "punch2"), held_by(&base, "punch"));
        assert!(held_by(&seat1, "punch2").contains(&Input::Pad(romset::PadButton::South)));
        assert_eq!(held_by(&seat1, "left2"), held_by(&base, "left"));
        assert_eq!(held_by(&seat1, "start2"), held_by(&base, "start"));
        assert_eq!(held_by(&seat1, "coin2"), held_by(&base, "coin1"));
        assert!(held_by(&seat1, "punch").is_empty() && held_by(&seat1, "start").is_empty());
        // Seat 1 is the game's bindings as they are.
        let seat0 = player_bindings(&base, 0);
        assert_eq!(held_by(&seat0, "punch"), held_by(&base, "punch"));
        assert!(held_by(&seat0, "punch2").is_empty());
        // The player's own player-2 bindings win.
        let mut own = base.clone();
        own.set(
            Slot::Button(vf.buttons.iter().position(|b| b.name == "punch2").unwrap()),
            Value::Inputs(vec![Input::Key("KeyU".into())]),
        );
        assert_eq!(held_by(&player_bindings(&own, 1), "punch2"), vec![Input::Key("KeyU".into())]);
    }

    /// A seat beyond the manifest's two players reads nothing.
    #[test]
    fn a_third_seat_in_a_cabinet_reads_nothing() {
        let vf = &romset::games::find("vf2").unwrap().controls;
        let seat2 = player_bindings(&Bindings::defaults(vf), 2);
        for (slot, v) in seat2.slots() {
            if let Slot::Button(_) = slot {
                assert!(v.inputs().is_empty());
            }
        }
    }

    #[test]
    fn dynabb97_second_player_pairs_its_split_names() {
        let bb = &romset::games::find("dynabb97").unwrap().controls;
        let base = Bindings::defaults(bb);
        let seat1 = player_bindings(&base, 1);
        assert_eq!(held_by(&seat1, "sw1_2"), held_by(&base, "sw1"));
        assert_eq!(held_by(&seat1, "sw2_2"), held_by(&base, "sw2"));
    }

    /// A device: the keys held, and the pad buttons.
    struct Held(Vec<&'static str>, Vec<romset::PadButton>);

    impl model2::input::PlayerInput for Held {
        fn key(&self, code: &str) -> bool {
            self.0.contains(&code)
        }
        fn pad_button(&self, b: romset::PadButton) -> bool {
            self.1.contains(&b)
        }
        fn pad_axis(&self, _: romset::PadAxis) -> f32 {
            0.0
        }
    }

    /// What the game reads of a seat's device: `(player 1's punch, player 2's punch)`.
    fn punches(device: &Held, seat: usize) -> (bool, bool) {
        let vf = &romset::games::find("vf2").unwrap().controls;
        let b = player_bindings(&Bindings::defaults(vf), seat);
        let at = |n: &str| model2::input::held(device, b.button(vf.buttons.iter().position(|x| x.name == n).unwrap()));
        (at("punch"), at("punch2"))
    }

    /// Seat 1's device plays player 1 and seat 2's player 2, each with the game's one layout
    /// (the keyboard's X, the pad's South), so a pad in P2 and the keyboard in P1 play a
    /// cabinet together, and swapping the seats swaps the players.
    #[test]
    fn a_seats_device_plays_its_player_with_the_games_layout() {
        use romset::PadButton::South;
        let keyboard = Held(vec!["KeyX"], vec![]);
        let pad = Held(vec![], vec![South]);
        assert_eq!(punches(&keyboard, 0), (true, false));
        assert_eq!(punches(&pad, 0), (true, false));
        assert_eq!(punches(&pad, 1), (false, true), "the pad in P2");
        assert_eq!(punches(&keyboard, 1), (false, true), "the keyboard in P2");
        // A seat past the cabinet's two plays nothing.
        assert_eq!(punches(&pad, 2), (false, false));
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

    fn bus_of(game: &'static romset::Game) -> model2::bus::Model2Bus {
        let chips = vec![Vec::new(); game.files.len()];
        let roms = romset::RomSet { game, program: vec![0; 0x1000], chips, sources: Vec::new() };
        model2::bus::Model2Bus::new(&roms)
    }

    /// Two players' pads each point their own gun and fire their own trigger,
    /// each with its own crosshair; a gun the mouse aims shows none.
    #[test]
    fn two_players_aim_their_own_guns() {
        let mut bus = bus_of(&romset::games::BEL);
        let base = Bindings::defaults(bus.controls);
        let second = player_bindings(&base, 1);
        let aims = [Some(Who::Pad(1u32)), Some(Who::Pad(2))];
        let mut cab = Cabinet::default();
        let still = [Gun { stick: (0.0, 0.0), fire: false }, Gun { stick: (0.0, 0.0), fire: false }];
        let rest: [Source; 2] = [(0, &base, &still[0]), (1, &second, &still[1])];
        aim_guns(&mut cab.sticks, &mut bus, &base, &aims, &rest, Mouse::default(), true);
        assert!(cab.sights(bus.controls, &aims).is_empty(), "no pad used yet");
        // Pad 1 points up and left and fires; pad 2 down and right.
        let pads = [Gun { stick: (-1.0, -1.0), fire: true }, Gun { stick: (1.0, 1.0), fire: false }];
        let both: [Source; 2] = [(0, &base, &pads[0]), (1, &second, &pads[1])];
        aim_guns(&mut cab.sticks, &mut bus, &base, &aims, &both, Mouse::default(), true);
        let guns = bus.controls.guns;
        for (p, at) in [(0.0, 0.0), (1.0, 1.0)].into_iter().enumerate() {
            let romset::GunSource::Analog { x, y } = guns[p].source else { panic!() };
            let (rx, ry) = guns[p].raw(at.0, at.1);
            assert_eq!((bus.analog[x as usize], bus.analog[y as usize]), (rx.min(255) as u8, ry.min(255) as u8));
            let fire = bus.controls.button(guns[p].trigger).unwrap();
            assert_eq!(bus.inputs[fire.port as usize] & fire.bit == 0, p == 0, "player {p}");
            assert_eq!(cab.sights(bus.controls, &aims)[p], (at, p));
        }
        let mouse_first = [Some(Who::Desk), Some(Who::Pad(2u32))];
        assert_eq!(cab.sights(bus.controls, &mouse_first).iter().map(|s| s.1).collect::<Vec<_>>(), [1]);
        cab.hide_sights();
        assert!(cab.sights(bus.controls, &aims).is_empty());
    }

    /// The keyboard's frame of one cabinet of `game` with `set` done to the players.
    fn frame(
        game: &'static romset::Game,
        keys: &[KeyCode],
        set: impl Fn(&mut Players<GamepadId>, &Ctx<GamepadId>),
    ) -> model2::bus::Model2Bus {
        let mut players = Players::default();
        let ctx = Ctx {
            kind: game.cabinet,
            players: cabinet_players(&game.controls),
            rigs: &[],
            claimed: &[],
            applies: true,
        };
        set(&mut players, &ctx);
        let hub = PadHub::default();
        let keys: HashSet<KeyCode> = keys.iter().copied().collect();
        let f = Frame {
            keys: &keys,
            hub: &hub,
            gilrs: None,
            players: &players,
            ctx,
            joy: None,
            wheel: Default::default(),
            tuning: Tuning::default(),
            point: false,
            in_menu: false,
            mouse: Mouse::default(),
        };
        let mut bus = bus_of(game);
        let base = Bindings::defaults(bus.controls);
        Cabinet::default().apply(&mut bus, &base, &f);
        bus
    }

    fn down(bus: &model2::bus::Model2Bus, name: &str) -> bool {
        let b = bus.controls.button(name).unwrap();
        bus.inputs[b.port as usize] & b.bit == 0
    }

    /// The keyboard plays its player, and its Service, Test and Coin work even
    /// as nobody's.
    #[test]
    fn the_keyboard_plays_its_player_and_the_cabinets_switches() {
        use crate::players::presses::SPACE;
        let vf = romset::games::find("vf2").unwrap();
        let base = Bindings::defaults(&vf.controls);
        let code = |name: &str| {
            held_by(&base, name)
                .iter()
                .find_map(|i| match i {
                    romset::bindings::Input::Key(k) => controls::key_code(k),
                    _ => None,
                })
                .unwrap()
        };
        let keys = [code("punch"), code("coin1"), code("start"), code("service"), code("test")];
        let on = |bus: &model2::bus::Model2Bus| {
            ["punch", "punch2", "coin1", "coin2", "start", "start2", "service", "test"].map(|n| down(bus, n))
        };
        let (y, n) = (true, false);
        // Just you.
        assert_eq!(on(&frame(vf, &keys, |_, _| {})), [y, n, y, n, y, n, y, y]);
        // Player 2.
        let second = frame(vf, &keys, |p, c| {
            p.join(Who::Desk, SPACE, c, std::time::Instant::now());
            p.swap(0, 1, c);
        });
        assert_eq!(on(&second), [n, y, n, y, n, y, y, y]);
        // Nobody's: a gamepad plays alone.
        // (No gilrs here: an id cannot be made, so a kept player stands in.)
        let out = frame(vf, &keys, |p, _| *p = Players::from_text("[every]\n1 has pad u - a\n"));
        assert_eq!(on(&out), [n, n, y, n, n, n, y, y]);
    }
}
