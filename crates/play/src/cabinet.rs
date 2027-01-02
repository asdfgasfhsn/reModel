//! The devices onto a game's controls (docs/play.md, "Players"). Which player
//! a device plays is [`Players::plays`]'s to say; here each player's devices
//! become one source of the game's inputs: their buttons together, the sticks,
//! pedals and aim of the one in charge, read with the player's bindings (the
//! game's one layout: player 2's takes the keys and pad buttons of player 1's
//! counterparts, [`player_bindings`]).

use crate::controls::{self, Devices, Tuning};
use crate::padhub::PadHub;
use crate::players::{self, Ctx, Players, Who};
use crate::steer::SteerFilter;
use gilrs::Button;
use model2::input::{apply_gun, apply_player, held, GunState, PlayerInput, StickCursor};
use romset::bindings::{Bindings, Slot, Value};
use romset::{Controls, PadAxis, PadButton, StickDirs};
use std::collections::HashSet;
use std::hash::Hash;
use winit::keyboard::KeyCode;

/// What each player's controls keep between frames (player N's, by index).
pub struct Cabinet<I> {
    dirs: [StickDirs; players::MAX],
    pub steer: [SteerFilter; players::MAX],
    sticks: [StickCursor; players::MAX],
    holds: [Hold<I>; players::MAX],
}

impl<I: Copy + PartialEq> Default for Cabinet<I> {
    fn default() -> Self {
        Cabinet {
            dirs: Default::default(),
            steer: Default::default(),
            sticks: Default::default(),
            holds: std::array::from_fn(|_| Hold::default()),
        }
    }
}

/// An axis the last controller still holds is let go below this: under the
/// threshold it was taken at, so that easing off is not letting go.
const LET_GO: f32 = 0.2;

/// Which axes a controller still holds after another took over from it.
struct Hold<I> {
    from: Option<I>,
    kept: [Option<I>; 8],
}

impl<I: Copy + PartialEq> Default for Hold<I> {
    fn default() -> Self {
        Hold { from: None, kept: [None; 8] }
    }
}

impl<I: Copy + PartialEq> Hold<I> {
    /// The sticks and triggers of `charge`, except the axes an earlier
    /// controller held past the threshold when it lost the charge: those are
    /// its own until it lets go, or `charge` moves the same axis that far.
    fn blend(
        &mut self,
        charge: Option<I>,
        axes: &dyn Fn(I) -> Option<[f32; 8]>,
        holds: impl Fn(PadAxis) -> bool,
    ) -> Option<[f32; 8]> {
        let Some(now) = charge else {
            *self = Hold::default();
            return None;
        };
        let mut out = axes(now)?;
        if let Some(old) = self.from.replace(now).filter(|&o| o != now) {
            if let Some(held) = axes(old) {
                for ((kept, v), a) in self.kept.iter_mut().zip(held).zip(PadAxis::ALL) {
                    if v.abs() >= players::AXIS && holds(a) {
                        kept.get_or_insert(old);
                    }
                }
            }
        }
        for (i, kept) in self.kept.iter_mut().enumerate() {
            let Some(of) = *kept else { continue };
            match axes(of) {
                Some(v) if of != now && v[i].abs() >= LET_GO && out[i].abs() < players::AXIS => out[i] = v[i],
                _ => *kept = None,
            }
        }
        Some(out)
    }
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
pub struct Frame<'a, I> {
    /// The keys held, and those pressed since the game last read.
    pub keys: &'a HashSet<KeyCode>,
    /// The gamepads' buttons, each through its own gate.
    pub hub: &'a PadHub<I>,
    /// A controller's sticks and triggers now ([`controls::raw_axes`]).
    pub axes: &'a dyn Fn(I) -> Option<[f32; 8]>,
    pub players: &'a Players<I>,
    pub ctx: Ctx<'a, I>,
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

impl<I: Copy + Eq + Hash + Into<usize>> Cabinet<I> {
    /// Set one cabinet's controls from every player's devices. Returns what
    /// player 1's pad read, and what steering made of it (`--stick-log`).
    pub fn apply(
        &mut self,
        bus: &mut model2::bus::Model2Bus,
        base: &Bindings,
        f: &Frame<I>,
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
        Some((first.axes?, first.steer))
    }

    /// Player `p`'s machine of a split screen: its own cabinet's player 1.
    pub fn apply_machine(&mut self, p: usize, bus: &mut model2::bus::Model2Bus, base: &Bindings, f: &Frame<I>) {
        let devices = self.devices(p, base, f);
        let cabinet = cabinet_keys(base, f).filter(|_| p == 0);
        let mut all: Vec<(&Bindings, &dyn PlayerInput)> = vec![(base, &devices)];
        if let Some((b, d)) = &cabinet {
            all.push((b, d));
        }
        apply_player(bus, &all);
    }

    /// Player `p`'s devices as they read this frame.
    pub fn devices<'a>(&mut self, p: usize, base: &Bindings, f: &Frame<'a, I>) -> Devices<'a> {
        let charge = match f.players.in_charge(p, &f.ctx) {
            Some(Who::Pad(id)) if !f.in_menu => Some(id),
            _ => None,
        };
        let mine = f.players.pads_of(p, &f.ctx);
        // Only a controller that is here and still this player's holds anything:
        // one that has gone still reads as it was last.
        let here = |id| mine.contains(&id).then(|| (f.axes)(id)).flatten();
        // (And a stick that aims a gun holds nothing: it would fight the aim.)
        let aims = !base.controls().guns.is_empty();
        let axes = self.holds[p].blend(charge, &here, |a| !(aims && controls::is_stick(a)));
        let dirs = controls::read_sticks(&mut self.dirs[p], axes.as_ref(), f.tuning);
        let steer = self.steer[p].step(axes.as_ref(), f.tuning);
        let keys = !f.in_menu && f.players.plays(Who::Desk, &f.ctx) == Some(p);
        // A named device plays for the player it is; with nothing set, for the
        // machine the usual path drives.
        let joy_ids = (f.players.is_set(&f.ctx) || p > 0).then(|| mine.iter().map(|&id| id.into()).collect());
        let mut buttons = HashSet::new();
        for &id in mine.iter().filter(|_| !f.in_menu) {
            let only = pad_only(f, base, id);
            let down = PadButton::ALL.into_iter().map(controls::button).filter(|&b| f.hub.pad_button(id, b));
            buttons.extend(down.filter(|&b| match only {
                None => true,
                Some([start, select]) => start && b == Button::Start || select && b == Button::Select,
            }));
        }
        Devices {
            keys: if keys { f.keys } else { &NO_KEYS },
            axes,
            buttons,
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
    pub fn sights<J>(&self, controls: &Controls, aims: &[Option<Who<J>>]) -> Vec<((f32, f32), usize)> {
        let guns = controls.guns.len().min(aims.len());
        let by_pad = |&g: &usize| matches!(aims[g], Some(Who::Pad(_))) && !controls.gun_has_stick(g);
        let shown = (0..guns).filter(by_pad).map(|g| (g, &self.sticks[g])).filter(|c| c.1.shown());
        shown.map(|(g, c)| (c.at, g)).collect()
    }
}

/// Which of pad `id`'s buttons are its own: all, or for one the game's
/// controls name, its Start and Select (the player's Start and Coin) unless
/// those are bound too.
fn pad_only<I: Copy + PartialEq + Into<usize>>(f: &Frame<I>, base: &Bindings, id: I) -> Option<[bool; 2]> {
    f.ctx.claimed.contains(&id).then(|| {
        let free = |b| !f.joy.is_some_and(|j| j.claims_button(base, id.into(), b));
        [free(PadButton::Start), free(PadButton::Select)]
    })
}

/// The keyboard's Coin, Service and Test are the cabinet's: they work whoever
/// plays. A source for those its player does not have already.
fn cabinet_keys<'a, I: Copy + PartialEq>(base: &Bindings, f: &Frame<'a, I>) -> Option<(Bindings, Devices<'a>)> {
    let at = f.players.plays(Who::Desk, &f.ctx);
    if !f.players.is_set(&f.ctx) || !f.players.desk_on() || f.in_menu || at == Some(0) {
        return None;
    }
    let names: &[&str] = if at.is_none() { &["coin1", "service", "test"] } else { &["service", "test"] };
    let devices = Devices {
        keys: f.keys,
        axes: None,
        buttons: HashSet::new(),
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
/// keyboard's line on a seat: those of player 1's buttons that player 2 has too.
pub fn keys_summary(base: &Bindings) -> String {
    let c = base.controls();
    keys_of(base, |name| counterpart(c, name).is_some() && !matches!(name, "coin1" | "start"))
}

/// The keys of the buttons `named` picks of `base`'s, in a few words: the arrows as one,
/// then up to four others ("Arrows, X V Z"). A Model 3 set's names its own
/// (`m3::binds::keys_summary`).
pub fn keys_of(base: &Bindings, named: impl Fn(&str) -> bool) -> String {
    let c = base.controls();
    let mut arrows = false;
    let mut keys: Vec<String> = Vec::new();
    for (i, b) in c.buttons.iter().enumerate() {
        if !named(b.name) {
            continue;
        }
        for input in base.button(i) {
            let romset::bindings::Input::Key(k) = input else { continue };
            if k.starts_with("Arrow") {
                arrows = true;
            } else {
                let short = k.strip_prefix("Key").or_else(|| k.strip_prefix("Digit")).unwrap_or(k).to_string();
                if !keys.contains(&short) {
                    keys.push(short);
                }
            }
        }
    }
    // An analog's keys (a racer's wheel and pedals) count as its arrows.
    for (i, a) in c.analogs.iter().enumerate() {
        if named(a.name) {
            let mut each = base.neg(i).iter().chain(base.pos(i));
            arrows |= each.any(|k| matches!(k, romset::bindings::Input::Key(k) if k.starts_with("Arrow")));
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
pub(super) mod tests {
    use super::*;
    use crate::players::wiring::{self, PadEv};
    use crate::players::PadKey;
    use std::time::Instant;

    /// The keyboard's line on a seat: player 1's keys that player 2 has too.
    #[test]
    fn the_keys_of_a_seat_in_a_few_words() {
        let vf = &romset::games::find("vf2").unwrap().controls;
        assert_eq!(keys_summary(&Bindings::defaults(vf)), "Arrows, X V Z");
    }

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
        let mut cab = Cabinet::<usize>::default();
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
        set: impl Fn(&mut Players<usize>, &Ctx<usize>),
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
            axes: &|_| None,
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
        Cabinet::<usize>::default().apply(&mut bus, &base, &f);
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
            p.join(Who::Desk, SPACE, c, Instant::now());
            p.swap(0, 1, c);
        });
        assert_eq!(on(&second), [n, y, n, y, n, y, y, y]);
        // Nobody's: a gamepad plays alone.
        // (A kept player whose controller is not here.)
        let out = frame(vf, &keys, |p, _| *p = Players::from_text("[every]\n1 has pad u - - a\n"));
        assert_eq!(on(&out), [n, n, y, n, n, n, y, y]);
    }

    // A player at one cabinet with the mouse, the keyboard and two pads,
    // frame by frame.

    /// Where axis `a` is in what a pad reads.
    fn at(a: PadAxis) -> usize {
        PadAxis::ALL.iter().position(|x| *x == a).unwrap()
    }

    /// What the game reads: its digital ports and its analog channels.
    pub(super) type Read = (Vec<u8>, Vec<u8>);

    fn read(bus: &model2::bus::Model2Bus) -> Read {
        (bus.inputs.to_vec(), bus.analog.to_vec())
    }

    pub(super) struct Table {
        cab: Cabinet<usize>,
        who: Players<usize>,
        hub: PadHub<usize>,
        pads: [[f32; 8]; 2],
        keys: HashSet<KeyCode>,
        mouse: Mouse,
        bus: model2::bus::Model2Bus,
        base: Bindings,
        game: &'static romset::Game,
        now: Instant,
        /// False: a network game.
        applies: bool,
    }

    impl Table {
        pub(super) fn new(id: &str) -> Table {
            let game = romset::games::find(id).unwrap();
            let bus = bus_of(game);
            let base = Bindings::defaults(bus.controls);
            let mut t = Table {
                cab: Default::default(),
                who: Default::default(),
                hub: Default::default(),
                pads: [[0.0; 8]; 2],
                keys: HashSet::new(),
                mouse: Mouse::default(),
                bus,
                base,
                game,
                now: Instant::now(),
                applies: true,
            };
            for pad in 0..2 {
                t.say(pad, PadEv::Here);
            }
            t
        }

        fn ctx(&self) -> Ctx<'static, usize> {
            Ctx {
                kind: self.game.cabinet,
                players: cabinet_players(&self.game.controls),
                rigs: &[],
                claimed: &[],
                applies: self.applies,
            }
        }

        pub(super) fn say(&mut self, pad: usize, ev: PadEv) {
            let key = || {
                let name = format!("pad{pad}");
                (PadKey { name, uuid: "u".into(), serial: None, place: None }, String::new())
            };
            let ctx = self.ctx();
            wiring::seen(&mut self.who, pad, ev, false, key, &ctx, self.now);
        }

        pub(super) fn button(&mut self, pad: usize, b: Button, down: bool) {
            let (ev, said) = match down {
                true => (crate::pad::Event::Pressed(b), PadEv::Down(b)),
                false => (crate::pad::Event::Released(b), PadEv::Up(b)),
            };
            self.hub.event(pad, ev, None);
            self.say(pad, said);
        }

        pub(super) fn stick(&mut self, pad: usize, a: PadAxis, v: f32) {
            self.pads[pad][at(a)] = v;
            self.say(pad, PadEv::Axis(at(a) as u32, v));
        }

        fn key(&mut self, k: KeyCode, down: bool) {
            if down {
                self.keys.insert(k);
                self.who.press(Who::Desk, self.now);
            } else {
                self.keys.remove(&k);
            }
        }

        /// The pointer moved far enough to take over.
        fn mouse(&mut self, to: (f32, f32)) {
            (self.mouse.there, self.mouse.aim) = (true, Some(to));
            for x in [0.0, 50.0, 100.0] {
                self.now += players::MOUSE_HOLD;
                self.who.mouse_moved((x, f64::from(to.0) * 100.0), self.now);
            }
        }

        /// A game frame, time enough having passed for a push to count.
        pub(super) fn frame(&mut self) -> Read {
            self.now += players::AXIS_HOLD * 2;
            let ctx = self.ctx();
            self.who.tick(self.now);
            let pads = self.pads;
            let axes = move |id: usize| Some(pads[id]);
            let f = Frame {
                keys: &self.keys,
                hub: &self.hub,
                axes: &axes,
                players: &self.who,
                ctx,
                joy: None,
                wheel: Default::default(),
                tuning: Tuning::default(),
                point: false,
                in_menu: false,
                mouse: self.mouse,
            };
            self.cab.apply(&mut self.bus, &self.base, &f);
            self.hub.end_read();
            read(&self.bus)
        }

        /// The key bound to nothing in the game.
        const IDLE: KeyCode = KeyCode::F12;
    }

    /// Steering and gas held on one pad stay through a key, the mouse and the
    /// other pad's press; that pad takes an axis only by moving it.
    #[test]
    fn a_driving_game_keeps_what_is_held() {
        let mut t = Table::new("daytona");
        let rest = t.frame();
        t.stick(0, PadAxis::LeftStickX, 0.9);
        t.stick(0, PadAxis::RightTrigger, 1.0);
        let held = (0..30).map(|_| t.frame()).last().unwrap();
        assert_ne!(held.1, rest.1);
        t.key(Table::IDLE, true);
        assert_eq!(t.frame(), held, "a key");
        t.mouse((0.5, 0.5));
        assert_eq!(t.frame(), held, "the mouse");
        t.button(1, Button::Mode, true);
        t.button(1, Button::C, true);
        assert_eq!(t.frame(), held, "the other pad's press");
        // The other pad steers: the steering is its own, the gas stays.
        t.stick(1, PadAxis::LeftStickX, -0.9);
        let turned = (0..60).map(|_| t.frame()).last().unwrap();
        let changed: Vec<usize> = (0..held.1.len()).filter(|&i| held.1[i] != turned.1[i]).collect();
        assert_eq!(changed.len(), 1, "steering alone: {changed:?}");
        // The first lets its gas go.
        t.stick(0, PadAxis::RightTrigger, 0.0);
        t.stick(0, PadAxis::LeftStickX, 0.0);
        let off = (0..30).map(|_| t.frame()).last().unwrap();
        assert_ne!(off.1, turned.1);
        t.stick(1, PadAxis::LeftStickX, 0.0);
        assert_eq!((0..60).map(|_| t.frame()).last().unwrap().1, rest.1);
    }

    /// A key does not freeze the pad's aim; the mouse takes the aim by moving,
    /// and the pad takes it back.
    #[test]
    fn a_gun_game_is_aimed_by_what_aimed_last() {
        let mut t = Table::new("bel");
        t.button(0, Button::C, true);
        t.stick(0, PadAxis::LeftStickX, 0.9);
        let first = t.frame();
        t.key(Table::IDLE, true);
        let after = (0..10).map(|_| t.frame()).last().unwrap();
        assert_ne!(after.1, first.1, "still aiming");
        t.stick(0, PadAxis::LeftStickX, 0.0);
        let rest = t.frame();
        t.mouse((0.1, 0.1));
        let mouse = t.frame();
        assert_ne!(mouse.1, rest.1);
        t.key(Table::IDLE, false);
        t.key(Table::IDLE, true);
        assert_eq!(t.frame(), mouse);
        t.button(1, Button::C, true);
        assert_eq!(t.frame().1, rest.1, "the second pad is player 1 too");
    }

    /// Buttons of every device together; the lever from the pad in charge,
    /// which keeps it while held.
    #[test]
    fn a_fighting_game_takes_every_button_and_keeps_the_lever() {
        let mut t = Table::new("vf2");
        t.stick(0, PadAxis::LeftStickX, -1.0);
        t.frame();
        let held = t.frame();
        assert!(down(&t.bus, "left"));
        let punch = held_by(&t.base, "punch");
        let key = punch.iter().find_map(|i| match i {
            romset::bindings::Input::Key(k) => controls::key_code(k),
            _ => None,
        });
        t.key(key.unwrap(), true);
        t.button(1, Button::East, true);
        t.frame();
        assert!(down(&t.bus, "left") && down(&t.bus, "punch") && !down(&t.bus, "punch2"));
        t.key(key.unwrap(), false);
        t.button(1, Button::East, false);
        assert_eq!(t.frame(), held);
        // The other pad moves the lever: it has it.
        t.stick(1, PadAxis::LeftStickX, 1.0);
        t.frame();
        t.frame();
        assert!(down(&t.bus, "right") && !down(&t.bus, "left"));
    }

    #[test]
    fn twin_sticks_stay_held() {
        let mut t = Table::new("von");
        let rest = t.frame();
        t.stick(0, PadAxis::LeftStickY, -1.0);
        t.stick(0, PadAxis::RightStickY, -1.0);
        t.frame();
        let forward = t.frame();
        assert_ne!(forward, rest);
        t.key(Table::IDLE, true);
        t.mouse((0.5, 0.5));
        t.button(1, Button::C, true);
        assert_eq!(t.frame(), forward);
        t.stick(0, PadAxis::LeftStickY, 0.0);
        t.stick(0, PadAxis::RightStickY, 0.0);
        t.frame();
        assert_eq!(t.frame(), rest);
    }

    /// The usual path of 93a04098, before there were players, written out: the
    /// keyboard and every pad's buttons, the sticks of the pad in use, the
    /// mouse on gun 0 once it had been over the window.
    fn as_before(t: &mut Table, old: &mut Old, pad: usize) -> Read {
        let tuning = Tuning::default();
        let axes = Some(t.pads[pad]);
        let buttons = PadButton::ALL.into_iter().map(controls::button);
        let devices = Devices {
            keys: &t.keys,
            axes,
            buttons: buttons.filter(|&b| (0..2).any(|p| t.hub.pad_button(p, b))).collect(),
            tuning,
            dirs: controls::read_sticks(&mut old.dirs, axes.as_ref(), tuning),
            steer: old.steer.step(axes.as_ref(), tuning),
            joy: None,
            mine: None,
            wheel: Default::default(),
        };
        apply_player(&mut old.bus, &[(&t.base, &devices)]);
        if !old.bus.controls.guns.is_empty() {
            let reload = held(&devices, t.base.reload(0));
            let mut stick = old.stick.update(&devices, &t.base, false);
            if t.mouse.there {
                let [trigger, r] = t.mouse.buttons;
                apply_gun(&mut old.bus, 0, GunState { at: t.mouse.aim, trigger, reload: r || reload });
            } else {
                stick.reload |= reload;
                apply_gun(&mut old.bus, 0, stick);
            }
        }
        read(&old.bus)
    }

    struct Old {
        bus: model2::bus::Model2Bus,
        dirs: StickDirs,
        steer: SteerFilter,
        stick: StickCursor,
    }

    /// What a recording samples and a network game sends is the game's inputs
    /// after this: as before for one person, whichever pad they have in hand.
    #[test]
    fn a_recording_and_a_network_game_read_as_before() {
        for (id, applies) in [("daytona", true), ("daytona", false), ("vf2", false), ("von", true), ("bel", false)] {
            let mut t = Table::new(id);
            t.applies = applies;
            let mut old = Old {
                bus: bus_of(t.game),
                dirs: Default::default(),
                steer: Default::default(),
                stick: Default::default(),
            };
            let (mut pad, mut in_use) = (0, 0);
            t.button(0, Button::C, true);
            for n in 0..240 {
                // Each pad in turn, its own sticks and buttons, then the keys.
                if n % 60 == 0 {
                    t.pads = [[0.0; 8]; 2];
                    t.button(1 - pad, Button::East, false);
                    pad = n / 60 % 2;
                    in_use = pad;
                    t.button(pad, Button::C, false);
                    t.button(pad, Button::C, true);
                }
                // (The last moments at rest: the other pad's press takes the
                // charge only then. With a stick held it would not now,
                // which is the point of the tests above.)
                let rest = n % 60 >= 50;
                let v = if rest { 0.0 } else { (n % 60) as f32 / 25.0 - 1.0 };
                for a in [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickY] {
                    t.stick(pad, a, v);
                }
                t.stick(pad, PadAxis::RightTrigger, v.abs());
                t.button(pad, Button::South, n % 7 < 3);
                t.button(1 - pad, Button::East, rest && n % 4 < 2);
                if rest && n % 4 < 2 {
                    in_use = 1 - pad;
                } else if n % 7 < 3 {
                    in_use = pad;
                }
                t.key(KeyCode::ArrowLeft, n % 13 < 5);
                t.key(KeyCode::KeyX, n % 17 < 6);
                let before = as_before(&mut t, &mut old, in_use);
                assert_eq!(t.frame(), before, "{id} frame {n}");
            }
        }
    }

    /// And the mouse aims gun 0 as before. (Gun 1 is left alone now: the mouse
    /// no longer hands the pad's stick to a second player.)
    #[test]
    fn the_mouse_aims_the_first_gun_as_before() {
        let mut t = Table::new("bel");
        t.applies = false;
        t.mouse((0.25, 0.75));
        t.mouse.buttons = [true, false];
        t.frame();
        let mut old =
            Old { bus: bus_of(t.game), dirs: Default::default(), steer: Default::default(), stick: Default::default() };
        let (inputs, analog) = as_before(&mut t, &mut old, 0);
        assert_eq!(t.bus.inputs.to_vec(), inputs);
        let romset::GunSource::Analog { x, y } = t.bus.controls.guns[0].source else { panic!("an analog gun") };
        assert_eq!([x, y].map(|c| t.bus.analog[c as usize]), [x, y].map(|c| analog[c as usize]));
    }
}
#[cfg(test)]
mod after_review {
    use super::tests::Table;
    use crate::players::wiring::PadEv;
    use romset::PadAxis;

    /// gilrs keeps the last state of a pad that has gone.
    #[test]
    fn r2_an_unplugged_pads_gas_does_not_stick() {
        let mut t = Table::new("daytona");
        let rest = t.frame();
        t.stick(0, PadAxis::RightTrigger, 1.0);
        t.frame();
        assert_ne!(t.frame().1, rest.1);
        t.say(0, PadEv::Gone);
        t.button(1, gilrs::Button::C, true);
        assert_eq!(t.frame().1, rest.1);
    }

    #[test]
    fn r2_a_stick_that_aims_a_gun_never_holds() {
        let mut t = Table::new("bel");
        t.button(0, gilrs::Button::C, true);
        t.stick(0, PadAxis::LeftStickX, 0.9);
        t.frame();
        t.button(1, gilrs::Button::C, true);
        t.frame();
        let at = t.frame();
        assert_eq!(t.frame(), at, "the first pad's stick aims no more");
    }
}
