//! Model 3 link play in the player (docs/model3-link.md, step 6): the
//! same link play as a Model 2 game's, through the same code. A Model 3
//! machine is a [`Board`] (its frames, its network board as the hub's
//! `LinkPort`, its state, its sound boards), so two or more of them run on
//! one screen in a `link::LinkSet` and one runs over a network in a
//! `netplay::NetPlay`, as Model 2 machines do; the set's entry is its
//! `romset::LinkPlay` (`romset::games::model3_link`).
//!
//! What is the Model 3 board's own: the order of the received blocks
//! (the network board's, `model3::netboard::layout_of`, set on the hub as it
//! is made: [`fit_hub`]) and each cabinet's role and car number, which are
//! the game's own settings in what the cabinet keeps (`model3::kept`):
//! a linked session's cabinets are kept apart from the player's own, in
//! the set's `link/` folder, one kept file a node ([`cabinets`]), so a
//! single game's settings are never touched.

use super::{kept, keys, Machine};
use crate::link::Board;
use model2::link::LinkHub;
use model3::netboard::{self, NetBoard};
use romset::games::model3_link::{has_free_play, has_roles, set_free_play, set_role};
use romset::link_port::LinkPort;
use std::path::{Path, PathBuf};

/// The Model 3 board's frame rate (Hz), the link's pacing included.
pub const FPS: f64 = super::FPS;

// SAFETY: a Model 3 machine is `Send` (the player's board model already
// runs on a thread of its own, its JIT's translations with it), so handing
// one to another thread for a frame and back is as safe as running it
// there.
unsafe impl Board for Machine {
    const FPS: f64 = FPS;
    type Stop = model3::Stop;
    type Sound = super::Sound;
    type Script = keys::Keys;

    fn frames(&self) -> u64 {
        self.frames
    }

    fn loads(&self) -> u64 {
        self.loads
    }

    fn run_frame(&mut self) -> Result<(), Self::Stop> {
        Machine::run_frame(self)
    }

    fn link_port(&mut self) -> &mut dyn LinkPort {
        self.bus.net.get_or_insert_with(|| NetBoard::default().join())
    }

    /// The board's work RAM, lamps port and controls (`model3::signals`).
    fn signal_port(&self) -> &dyn romset::signal_port::SignalPort {
        &self.bus
    }

    /// A Model 3 cabinet's settings are its kept file, whole: `image` is
    /// one (its set named in it), and none leaves the machine's own.
    fn join_link(&mut self, store: romset::SettingsStore, image: &[u8]) {
        if store == romset::SettingsStore::Model3Kept {
            if let Some(set) = kept_set(image) {
                if let Err(e) = self.bus.remember(image, &set) {
                    eprintln!("link play     the cabinet's settings would not load ({e}); it starts as it is");
                }
            }
        }
        self.bus.net = Some(NetBoard::default().join());
    }

    fn save_state(&mut self) -> Vec<u8> {
        Machine::save_state(self)
    }

    fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        Machine::load_state(self, data)
    }

    fn state_hash(&mut self) -> u64 {
        self.hash()
    }

    fn send_sound(&mut self, sound: Option<&mut Self::Sound>) {
        let sent: Vec<u8> =
            self.bus.serial.log.as_mut().map(std::mem::take).unwrap_or_default().iter().map(|s| s.1).collect();
        if let Some(snd) = sound {
            let asked = snd.asked() + super::A_FRAME as u64;
            snd.feed(sent, asked);
        }
    }

    fn save_sound(sound: &Self::Sound) -> Vec<u8> {
        sound.save()
    }

    fn load_sound(&self, sound: &mut Self::Sound, saved: Vec<u8>) -> Result<(), String> {
        sound.restore(saved)
    }

    fn set_gain(sound: &Self::Sound, left: f32, right: f32) {
        sound.set_gain(left, right)
    }

    fn set_mix(sound: &Self::Sound, sfx_db: f32, music_db: f32) {
        sound.set_mix(sfx_db, music_db)
    }
}

/// The set a kept file is of (its `set NAME` line), if it says.
fn kept_set(image: &[u8]) -> Option<String> {
    romset::m3kept::set_of(image).map(str::to_string)
}

/// The hub of a Model 3 link session (made from the set's entry: its
/// geometry and leaver): the network board's order of the received blocks,
/// by where the entry puts them (`netboard::layout_of`, as `remodel
/// m3-link-run`'s hub). This is the one thing a Model 3 hub has that a
/// Model 2 one does not: the order is the board's (its two programs'), and
/// a Model 2 link board's is the hub's default.
pub fn fit_hub(hub: &mut LinkHub) {
    hub.layout = netboard::layout_of(hub.tx, hub.rx);
}

/// The link play entry of Model 3 set `id`, when the player can set up its
/// cabinets (`roles`).
pub fn play_for(id: &str) -> Option<&'static romset::LinkPlay> {
    romset::catalogue::model3(id)?;
    let play = romset::games::link_play(id)?;
    (most(id) >= 2).then_some(play)
}

/// The most cabinets of `id` the player links: the entry's, as far as the
/// cabinets' roles are known how to set.
pub fn most(id: &str) -> usize {
    let Some(play) = romset::games::link_play(id) else { return 0 };
    if has_roles(id) {
        return play.max_nodes;
    }
    play.max_nodes.min((0..play.max_nodes).take_while(|&n| role(id, n).is_some()).count())
}

/// The keys of a test menu as docs/model3-link.md writes them, from frame
/// `from`: `t` a press of the test switch (held 4 frames) and the next 90
/// frames on, `tN` N of those, `sN` N presses of the service switch 30
/// frames apart.
fn menu(from: u64, steps: &str) -> (String, u64) {
    let mut at = from;
    let mut out = Vec::new();
    for step in steps.split_whitespace() {
        let (key, gap) = match &step[..1] {
            "t" => ("test", 90),
            _ => ("service", 30),
        };
        let times: u64 = step[1..].parse().unwrap_or(1);
        for _ in 0..times {
            out.push(format!("{at}:{key}*4"));
            at += gap;
        }
    }
    (out.join(","), at + 120)
}

/// `count` presses of `name` from `from`, `every` frames apart, each held
/// `held` frames (as `kept::alone` writes them).
fn presses(name: &str, from: u64, every: u64, count: u64, held: u32) -> String {
    (0..count).map(|k| format!("{}:{name}*{held}", from + k * every)).collect::<Vec<_>>().join(",")
}

/// The test menu's keys that make a new cabinet of `set` node `node` of a
/// link session (node 0 the master, the others slaves, each with its own
/// car or cabinet number), and the frame they are done by; None where it
/// is not known how. From docs/model3-link.md's "Step 3" table (each run
/// on two machines there).
pub fn role(set: &str, node: usize) -> Option<(String, u64)> {
    Some(match (set, node) {
        // A new cabinet is MASTER, CAR NUMBER 1.
        ("scud", 0) => (String::new(), 400),
        // LINK ID to SLAVE and CAR NUMBER 2 (`tools/m3-link-test.sh`).
        ("scud", 1) => {
            let script = [
                "300:test*4".to_string(),
                presses("service", 400, 20, 8, 3),
                "560:test*3,620:service*3,640:test*3,680:service*3,705:test*3".into(),
                presses("service", 730, 20, 7, 3),
                "880:test*3".into(),
                presses("service", 940, 20, 4, 3),
                "1030:test*3".into(),
            ];
            (script.join(","), 1300)
        }
        // The clock's page (TIME ADJUST) a new cabinet asks for first.
        ("daytona2", 0) => (format!("{},700:test*5", presses("service", 400, 40, 6, 5)), 1000),
        // The clock, then the test menu's GAME ASSIGNMENTS: LINK ID once
        // (SLAVE) and CAR NUMBER 2.
        ("daytona2", 1) => {
            let script = [
                presses("service", 400, 40, 6, 5),
                "700:test*5,1400:test*5".into(),
                presses("service", 1500, 30, 8, 5),
                "1800:test*5,1900:service*5,1990:test*5,2080:service*5,2170:test*5".into(),
                presses("service", 2260, 30, 3, 5),
                "2530:test*5".into(),
                presses("service", 2620, 30, 5, 5),
                "2800:test*5".into(),
            ];
            (script.join(","), 3000)
        }
        // LINK TYPE: STAND ALONE, then MASTER (CAR 1), SLAVE (CAR 2), (CAR 3), (CAR 4).
        ("srally2", n @ 0..=1) => menu(900, &format!("t s9 t s9 t{} s t s3 t", n + 1)),
        ("harley", 0) => menu(900, "t s9 t s t s3 t s5 t"),
        ("harley", 1) => menu(900, "t s9 t s t s t s2 t s5 t"),
        ("spikeout", 0) => menu(1000, "t s8 t s3 t s2 t s5 t"),
        ("spikeout", 1) => menu(1000, "t s8 t s3 t2 s2 t s5 t"),
        _ => return None,
    })
}

/// Where a linked session's cabinets of `set` are kept: `link/` in the
/// set's folder (beside its own kept file `kept`, or in `home`).
pub fn link_dir(home: &Path) -> PathBuf {
    home.join("link")
}

/// The save states' folder of a link session of `n` cabinets on one
/// screen, in the set's home: its own, never the single game's, as a Model
/// 2 game's `SET-linkN/saves/` (a save holds every machine, so one of two
/// machines is not one of three).
pub fn saves_dir(home: &Path, n: usize) -> PathBuf {
    link_dir(home).join(format!("saves-{n}"))
}

/// Node `i`'s kept file in `dir`.
pub fn node_file(dir: &Path, i: usize) -> PathBuf {
    dir.join(format!("node{i}.kept"))
}

/// What each of `nodes` linked cabinets of `set` keeps (`need`: the nodes
/// wanted, a network session's own one, or all on one screen), each with
/// its role and car number set: from its file in `dir` (the session's
/// cabinets keep their rankings from one session to the next), else, the
/// first time, from the player's own cabinet (`own`, its settings and
/// rankings) or a new one's. The role is set in the cabinet's settings
/// ([`set_role`]) every time, so whatever its test menu was set to between
/// sessions, node 0 is the master and node N car N + 1; a set whose
/// settings are not decoded has its test menu's keys run instead
/// ([`by_menu`]). With `free` they are on the game's own FREE PLAY coin
/// setting, without it on the player's own again if a session before left
/// them on free play ([`set_free_play`]).
#[allow(clippy::too_many_arguments)]
pub fn cabinets(
    set: &str,
    nodes: usize,
    need: &[usize],
    dir: &Path,
    own: Option<&[u8]>,
    free: bool,
    chips: &dyn Fn() -> Result<model3::rom::Roms, String>,
    jit: bool,
) -> Result<Vec<Vec<u8>>, String> {
    let read = |i: usize| std::fs::read(node_file(dir, i)).ok().filter(|b| kept_set(b).as_deref() == Some(set));
    if !has_roles(set) {
        if let Some(all) = need.iter().map(|&i| read(i)).collect::<Option<Vec<_>>>() {
            return Ok(all);
        }
        return by_menu(set, nodes, need, dir, chips, jit);
    }
    let mut base: Option<Vec<u8>> = own.filter(|b| kept_set(b).as_deref() == Some(set)).map(<[u8]>::to_vec);
    let mut out = Vec::new();
    for &i in need {
        let mut m = Machine::new(chips()?);
        // (A file that does not read is set aside, as in a game alone
        // (`power_on`), and the player's own cabinet, or a new one, used.)
        let own_file = read(i).is_some_and(|b| match m.bus.remember(&b, set) {
            Ok(()) => true,
            Err(e) => {
                let file = node_file(dir, i);
                let aside = kept::set_aside(&file);
                eprintln!("kept          {} does not load ({e}); set aside: {aside:?}", file.display());
                false
            }
        });
        if !own_file && base.as_ref().is_some_and(|b| m.bus.remember(b, set).is_err()) {
            base = None;
        }
        if !patch(&mut m, set, i) {
            // A new cabinet: its game writes its settings first.
            let fresh = new_cabinet(set, chips()?, jit)?;
            m.bus.remember(&fresh, set).map_err(|e| format!("{set}'s new cabinet: {e}"))?;
            base.get_or_insert(fresh);
            if !patch(&mut m, set, i) {
                return Err(format!("{set}'s settings are not where its link role is known to be"));
            }
        }
        let role = if i == 0 { "master" } else { "slave" };
        let mut cabinet = m.bus.kept(set);
        if has_free_play(set) {
            let coins = match set_free_play(set, &cabinet, free, base.as_deref()) {
                Some(c) => Some(c),
                // Off free play with no cabinet of the player's to take the
                // coin setting from: a new one's.
                None => {
                    let fresh = new_cabinet(set, chips()?, jit)?;
                    let coins = set_free_play(set, &cabinet, free, Some(&fresh));
                    base = Some(fresh);
                    coins
                }
            };
            cabinet = coins.ok_or_else(|| format!("{set}'s coin setting is not where it is known to be"))?;
        }
        println!("link play     {set} cabinet {} of {nodes}: {role}{}", i + 1, if free { ", free play" } else { "" });
        out.push(cabinet);
    }
    Ok(out)
}

/// Set machine `m`'s cabinet as node `node` (`set_role`), if its settings
/// are the set's: by way of what it keeps, as a cabinet's file is set.
fn patch(m: &mut Machine, set: &str, node: usize) -> bool {
    let Some(kept) = set_role(set, &m.bus.kept(set), node) else { return false };
    m.bus.remember(&kept, set).is_ok()
}

/// What a new cabinet of `set` keeps once its game has started and written
/// its settings (a lone network board fitted, as a master's game wants),
/// with what a new master cabinet is asked first answered ([`role`] 0:
/// `daytona2`'s TIME ADJUST).
fn new_cabinet(set: &str, chips: model3::rom::Roms, jit: bool) -> Result<Vec<u8>, String> {
    let mut m = Machine::new(chips);
    m.set_jit(jit, false)?;
    m.set_net_board(true);
    model3::controls::at_rest(&mut m.bus.inputs, &model3::controls::of(set));
    let (script, until) = role(set, 0).unwrap_or_default();
    let keys = if script.is_empty() { keys::Keys::new() } else { keys::parse(&script)? };
    m.work(&keys, until.max(600)).map_err(|stop| format!("starting a new cabinet: {stop:?}"))?;
    Ok(m.bus.kept(set))
}

/// The cabinets made by their test menus' keys ([`role`]), each on a
/// machine of its own joined by a hub as in a session (changing a role
/// with the link up makes the games start again in turn, so the roles go
/// into the kept files before a session), and kept in `dir`.
fn by_menu(
    set: &str,
    nodes: usize,
    need: &[usize],
    dir: &Path,
    chips: &dyn Fn() -> Result<model3::rom::Roms, String>,
    jit: bool,
) -> Result<Vec<Vec<u8>>, String> {
    let play = romset::games::link_play(set).ok_or_else(|| format!("{set} has no link play entry"))?;
    let scripts = (0..nodes)
        .map(|i| role(set, i).ok_or_else(|| format!("how to set {set}'s cabinet {} up is not known", i + 1)))
        .collect::<Result<Vec<_>, _>>()?;
    let until = scripts.iter().map(|s| s.1).max().unwrap_or(0);
    println!(
        "link play     setting up {nodes} new cabinets of {set} in their test menus (once; kept in {})",
        dir.display()
    );
    let mut ms = Vec::new();
    for (script, _) in &scripts {
        let mut m = Machine::new(chips()?);
        m.set_jit(jit, false)?;
        m.bus.net = Some(NetBoard::default().join());
        model3::controls::at_rest(&mut m.bus.inputs, &model3::controls::of(set));
        let keys = if script.is_empty() { keys::Keys::new() } else { keys::parse(script)? };
        ms.push((m, keys));
    }
    let idle: Vec<_> = ms.iter().map(|(m, _)| m.bus.inputs.clone()).collect();
    let mut hub = LinkHub::for_game(nodes, 1, play);
    fit_hub(&mut hub);
    while ms[0].0.frames < until {
        for ((m, k), idle) in ms.iter_mut().zip(&idle) {
            keys::apply(m, idle, k);
            m.run_frame().map_err(|stop| format!("setting the cabinets up: {stop:?}"))?;
        }
        let frame = ms[0].0.frames;
        let mut ports: Vec<&mut NetBoard> = ms.iter_mut().map(|(m, _)| m.bus.net.as_mut().expect("a board")).collect();
        hub.exchange(frame, &mut ports);
    }
    let mut out = Vec::new();
    for (i, (m, _)) in ms.iter().enumerate() {
        let bytes = m.bus.kept(set);
        kept::write_file(&node_file(dir, i), &bytes).map_err(|e| format!("{}: {e}", node_file(dir, i).display()))?;
        if need.contains(&i) {
            out.push(bytes);
        }
    }
    Ok(out)
}

/// A hash of the chips a Model 3 set runs (its program, its data groups and
/// its model ROM), which the machines of a network session must agree on:
/// `linknet::parts_hash`, as `remodel m3-link-net`'s.
pub fn rom_hash(set: &str, roms: &model3::rom::Roms) -> u64 {
    let names: Vec<String> = (0..roms.data.len()).map(|g| format!("data{g}")).collect();
    let models: Vec<u8> = roms.models.iter().flat_map(|m| m.iter().flat_map(|w| w.to_le_bytes())).collect();
    let mut parts: Vec<(&str, &[u8])> = vec![("program", &roms.program[..])];
    for (name, data) in names.iter().zip(&roms.data) {
        parts.push((name, data.as_deref().map_or(&[][..], |d| &d[..])));
    }
    parts.push(("models", &models));
    linknet::parts_hash(set, &parts)
}

/// Why `set`, which links on one screen, can't over a network, if it can't:
/// `skichamp`'s cabinets stay on their role page ("THIS MACHINE IS MASTER
/// CONTROLLER") whenever the others' blocks are more than a frame old
/// (docs/games/skichamp.md, "Link play"), and a network's are.
fn one_screen_only(set: &str) -> Option<String> {
    let title = romset::catalogue::model3(set).filter(|_| set == "skichamp")?.title;
    Some(format!("{title} links on one screen only: its cabinets don't start over a network yet"))
}

/// A network session's configuration for Model 3 set `set` from the ROM
/// folder `rom` (`netplay::config_for`, the Model 2 games' with the board's
/// frame rate): what a host and a joiner must agree on.
pub fn config(set: &str, borrows: &[&str], rom: &Path, name: String) -> Result<linknet::Config, String> {
    let play = play_for(set).ok_or_else(|| format!("{set} can't link over a network"))?;
    if let Some(why) = one_screen_only(set) {
        return Err(why);
    }
    let parents: Vec<String> = borrows.iter().map(|b| b.to_string()).collect();
    let roms = model3::rom::Roms::load(&model3::rom::Set::open(rom, set, &parents)?)?;
    Ok(crate::netplay::config_for::<Machine>(set, rom_hash(set, &roms), play, name))
}

/// Seat `s`'s controls (from 0) in a link session of `n` machines: each
/// seat plays its own cabinet's player 1 controls, numbered as player
/// `s + 1`'s, so the pads, the keyboard and the Players screen seat them as
/// they seat a two-player set's; and for each control, the machine it
/// works and the control as that machine has it.
pub fn seat_controls(
    base: &[model3::controls::Control],
    n: usize,
) -> (Vec<model3::controls::Control>, Vec<(usize, model3::controls::Control)>) {
    let own: Vec<_> = base.iter().filter(|c| c.player == 1).copied().collect();
    let mut all = Vec::new();
    let mut to = Vec::new();
    for s in 0..n {
        for c in &own {
            all.push(model3::controls::Control { player: s as u8 + 1, ..*c });
            to.push((s, *c));
        }
    }
    (all, to)
}

/// The machine of a link session other than the session's own: made from
/// the set's chips, its JIT as the session's, joined to the link with what
/// its cabinet keeps. `list`: the session's JIT hot-block list (the set's
/// one, `crate::jitlist`), which every machine of the session shares, as
/// a Model 2 link session's machines share theirs.
pub fn machine(
    chips: model3::rom::Roms,
    kept: &[u8],
    set: &str,
    jit: bool,
    list: Option<&std::sync::Arc<model2::jit::HotList>>,
) -> Result<Machine, String> {
    let mut m = Machine::new(chips);
    m.set_jit(jit, true)?;
    if let Some(l) = list {
        m.set_jit_list(l.clone());
    }
    m.bus.remember(kept, set)?;
    m.bus.net = Some(NetBoard::default().join());
    model3::controls::at_rest(&mut m.bus.inputs, &model3::controls::of(set));
    m.bus.pci13.latch = true;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_keys_are_tests_90_frames_apart_and_services_30() {
        let (keys, until) = menu(900, "t s2 t2");
        assert_eq!(keys, "900:test*4,990:service*4,1020:service*4,1050:test*4,1140:test*4");
        assert_eq!(until, 1230 + 120);
        assert!(keys::parse(&keys).is_ok());
    }

    #[test]
    fn the_linked_racers_set_every_cabinet_up_and_others_none() {
        for set in ["lemans24", "dirtdvls", "dirtdvlsa"] {
            assert_eq!(most(set), 4, "{set}");
            assert!(play_for(set).is_some() && role(set, 0).is_none(), "{set}: its roles are set, no keys");
            let mut hub = LinkHub::for_game(2, 1, play_for(set).unwrap());
            fit_hub(&mut hub);
            assert_eq!((hub.tx, hub.rx, hub.layout), (0x100, 0x100, 0), "{set}: version C's slots");
        }
        for set in ["scud", "daytona2", "srally2", "harley", "spikeout"] {
            // Each cabinet's role is set in its settings, so all the board's
            // nodes; the menus' keys (for a set not decoded) set up two.
            assert_eq!(most(set), romset::games::link_play(set).unwrap().max_nodes, "{set}");
            assert!(play_for(set).is_some(), "{set}");
            for n in 0..2 {
                let (script, until) = role(set, n).unwrap();
                assert!(script.is_empty() || keys::parse(&script).is_ok(), "{set} {n}");
                assert!(until > 0);
            }
        }
        assert!(play_for("vf3a").is_none() && play_for("von2").is_none());
        assert!(play_for("daytona").is_none(), "a Model 2 game is link.rs's");
    }

    /// `srally2x` shares `srally2`'s record but not its link play: no LINK
    /// TYPE in its test menu, and two of it linked each race alone. It is
    /// not offered (Together does not list it), and no role is written into
    /// its cabinet.
    #[test]
    fn srally2x_is_not_offered_for_link_play() {
        assert!(play_for("srally2").is_some());
        assert!(play_for("srally2x").is_none() && crate::link::play_for("srally2x").is_none());
        assert!(!crate::link::title_links("srally2x") && crate::link::title_machines("srally2x").is_none());
        assert_eq!(most("srally2x"), 0);
        assert!(!has_roles("srally2x") && role("srally2x", 0).is_none());
        let mut e = vec![0u8; 128];
        e[..6].copy_from_slice(b"3MESAG");
        e[6..10].copy_from_slice(b"RS2C");
        let file = kept_with("srally2x", romset::games::opsettings::RALLY2_LIBRARY, e);
        assert!(set_role("srally2x", &file, 0).is_none());
        assert!(set_role("srally2", &file, 0).is_some());
    }

    #[test]
    fn ski_champ_links_on_one_screen_alone() {
        assert!(play_for("skichamp").is_some());
        let none = config("skichamp", &[], Path::new("no-such-folder"), String::new());
        assert!(none.is_err_and(|e| e.contains("one screen only")));
        assert!(one_screen_only("scud").is_none() && one_screen_only("harley").is_none());
    }

    #[test]
    fn each_seat_plays_its_own_machine_as_player_1() {
        let base = model3::controls::of("scud");
        let (all, to) = seat_controls(&base, 3);
        let own = base.iter().filter(|c| c.player == 1).count();
        assert_eq!(all.len(), own * 3);
        assert!(all[own..2 * own].iter().all(|c| c.player == 2));
        assert!(to.iter().all(|(_, c)| c.player == 1));
        assert_eq!(to[2 * own].0, 2);
    }

    /// A kept file of `set` whose EEPROM is `e` (sealed as `records`'
    /// first says) and whose backup memory is blank.
    fn kept_with(set: &str, records: &'static [romset::opsettings::Record], mut e: Vec<u8>) -> Vec<u8> {
        records[0].seal(&mut e);
        let backup = vec![0u8; 0x20000];
        let sections: [(&str, &[u8]); 2] = [("eeprom", &e), ("backup", &backup)];
        romset::m3kept::write("v9.9.9-test", set, &sections)
    }

    #[test]
    fn a_kept_file_names_its_set() {
        assert_eq!(kept_set(b"REMODEL-M3-KEPT-2\nmade-by v1\nset scud\neeprom 0\n").as_deref(), Some("scud"));
        assert_eq!(kept_set(b"nothing"), None);
    }
}
