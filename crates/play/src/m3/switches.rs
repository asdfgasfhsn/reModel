//! A Model 3 set's Reset game and Operator menu, as the Model 2 player's
//! (docs/play.md, "The Model 3 player's menu").
//!
//! **Reset game** is a power cycle, as the Model 2 player's is (its Reset
//! game starts the game again from power-on with the EEPROM kept): a
//! cabinet's reset is its power switch, and what survives it is what the
//! board keeps with the power off (`Bus::kept`: the settings EEPROM, the
//! backup memory, the clock). So between two frames the board model's
//! thread ([`power_cycle`]) writes that to the `--kept` (and `--eeprom`)
//! file as the end of a run does, makes a machine at reset from the same
//! ROMs, puts it back as a run starting from that file does
//! (`super::prepare`, `power_on`), and sends the sound boards back to
//! their state at the start: a run reset at frame N goes on as a run
//! started from the file the reset wrote. The RAM, the CPU, the 3D and 2D
//! devices and anything the game had not saved start afresh. (A soft reset
//! of the CPU alone would keep the RAM and the devices as they were,
//! which is no switch a cabinet has.)
//!
//! **Operator menu** is the Model 2 player's operator mode
//! (`crate::operator`), from the menu's row (selected twice) or the pad's
//! Select+X (pressed twice): the menu closes, Test is held for the first
//! frames (`operator::OPEN_FRAMES`, on the board model's thread, a frame
//! each: [`tap_test`]), which opens the game's test menu, and then the
//! pad's d-pad down and A are Service and Test, kept from the game, until
//! B (or Esc, the Esc menu, a reset). The keyboard's F1 and F2 are Service
//! and Test all the time. A game in its test menu draws it on the 2D
//! layers alone and asks for no picture (`vf3a`: none in the 600 frames
//! after Test, by `--stats`): the window has the layers alone then, over
//! the last picture (`super::STILL`).

use super::{controls, kept, Game, Machine, Session, Shared, Sound};
use crate::operator;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// On the board model's thread, before a frame runs: the test switch held
/// for the frames the operator mode's start asked for (`Shared::test_tap`).
pub(super) fn tap_test(shared: &Shared, controls: &[controls::Control], inputs: &mut model3::inputs::Inputs) {
    let left = shared.test_tap.load(Ordering::Relaxed);
    if left == 0 {
        return;
    }
    shared.test_tap.store(left - 1, Ordering::Relaxed);
    if let Some(test) = controls.iter().find(|c| c.name == "test") {
        controls::set(inputs, test, 1.0);
    }
}

/// Reset game, on the board model's thread between frames: the board
/// powered off and on, keeping what the cabinet keeps. If the new machine
/// can't be made, the run is to stop: the files hold what the board kept,
/// and the machine left in `g` is not the game's, so the end of the run
/// is not to write them again (`g.kept` and `g.eeprom` are let go).
///
/// `factory` (the menu's Factory settings, as the Model 2 player's): the
/// cabinet's files and the resume state are deleted instead
/// (`crate::factory::model3_files`, and `--eeprom`'s), and the board
/// starts as a new cabinet would (`super::power_on`: a linked racer set
/// to stand alone again).
///
/// `cabinet`: the cabinet settings chosen while the game ran (the menu's
/// Restart the game now, as the Model 2 player's `power::power_cycle`):
/// written into the kept file once it is written (`cabset::Pending::write`)
/// and into what the new machine is given, so it starts with them. What
/// went wrong writing them, if anything, comes back for the menu to say.
pub(super) fn power_cycle(
    g: &mut Game,
    ra: Option<&mut model3::runahead::RunAhead>,
    sound: Option<&Sound>,
    factory: bool,
    cabinet: Option<crate::cabset::Pending>,
) -> Result<Option<String>, String> {
    let was = g.machine.frames;
    let mut bytes = g.machine.bus.kept(&g.set);
    let mut said = None;
    if factory {
        // The set's link play copies too, as a Model 2 game's Factory
        // settings deletes them.
        let files = crate::factory::model3_files(g.kept.as_deref(), &g.saves)
            .into_iter()
            .chain(crate::factory::model3_link_files(&g.home))
            .chain(g.eeprom.clone());
        for f in crate::factory::delete(files.collect())? {
            println!("factory       {}: deleted {}", g.set, f.display());
        }
    } else {
        if let Some(file) = &g.kept {
            crate::saves::write_whole(file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Some(file) = &g.eeprom {
            crate::saves::write_whole(file, &g.machine.bus.eeprom.save())
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Some(p) = cabinet.filter(|_| g.kept.is_some()) {
            if let Err(e) = p.write() {
                eprintln!("cabinet       {}: {e}", g.set);
                said = Some(format!("Cabinet settings: {e}"));
            }
            let name = romset::opsettings::file_of(romset::SettingsStore::Model3Kept, &g.set);
            for (_, changed) in p.apply_to(|n| (n == name).then(|| bytes.clone())) {
                bytes = changed;
            }
        }
    }
    let jit = g.machine.jit.is_some();
    // The session's hot-block list goes on with the new machine.
    let list = g.machine.jit_list().cloned();
    let roms = std::mem::replace(&mut g.machine.bus.roms, model3::rom::Roms::program_only(Vec::new()));
    // A new linked racer's stand-alone run needs the chips again.
    let spare = (factory && kept::alone(&g.set).is_some()).then(|| roms.clone());
    // The old machine and its translated code go before the new one is
    // made: run-ahead's shadow shares that code, and takes a JIT beside
    // the new machine's at its next run.
    g.machine = Machine::new(model3::rom::Roms::program_only(vec![0; 8]));
    if let Some(ra) = ra {
        ra.forget_jit();
    }
    let mut m = Machine::new(roms);
    if let Some(l) = list {
        m.set_jit_list(l);
    }
    let put_back = m.set_jit(jit, true).and_then(|()| match (factory, &g.kept) {
        (false, _) => m.bus.remember(&bytes, &g.set),
        (true, Some(file)) => {
            let chips = || spare.clone().ok_or_else(|| "no chips".to_string());
            super::power_on(file, &g.set, &chips, jit, &mut m)
        }
        (true, None) => Ok(()),
    });
    if let Err(e) = put_back {
        (g.kept, g.eeprom) = (None, None);
        return Err(e);
    }
    controls::at_rest(&mut m.bus.inputs, &g.controls);
    m.bus.pci13.latch = true;
    m.bus.serial.log = Some(Vec::new());
    g.machine = m;
    if let Some(snd) = sound {
        snd.reset();
    }
    println!(
        "reset         at frame {was}: powered off and on, {} the cabinet's settings, backup memory and clock{}",
        if factory { "as new: factory settings for" } else { "keeping" },
        g.kept.as_ref().map_or(String::new(), |f| format!(" ({})", f.display()))
    );
    Ok(said)
}

/// Reset game in link play on one screen, as the Model 2 player's
/// (`Play::reset_game`: the link session started again from power-on,
/// its machines, their files and the hub with it, the cabinets' files kept
/// but not the resume state), on the board model's thread between frames:
/// what each cabinet keeps is written to its file (as the end of a session
/// writes them, `super::write_cabinet`), and every cabinet is made again as
/// a session's start makes them (`linked::cabinets`, `linked::machine`),
/// with a new hub and the sound boards at their start: `reopened`, the
/// boards the window made again for the slots the link audio mode wants
/// that had stopped (`Session::reopen_link_sounds`), go in, so every board
/// the mode wants runs again, as Model 2's new session has them. The
/// machines' JITs keep the session's hot-block list. `factory`: the set's
/// files go first instead (the player's own cabinet, its resume state and
/// the link play copies, `crate::factory::model3_link_files`), as Model 2's
/// Factory settings in link play, and the cabinets start as new ones. If
/// the new machines can't be made the run is to stop, as for
/// [`power_cycle`], with nothing written over the files.
pub(super) fn restart_link(
    g: &mut Game,
    sound: Option<&Sound>,
    factory: bool,
    reopened: Vec<(usize, Sound)>,
) -> Result<(), String> {
    use super::linked;
    let was = g.machine.frames;
    let n = g.link.set.as_ref().map_or(0, crate::link::LinkSet::n);
    let play = linked::play_for(&g.set).ok_or_else(|| format!("{} has no link play", g.set))?;
    if factory {
        let files = crate::factory::model3_files(g.link.own.as_deref(), &g.home.join("saves"))
            .into_iter()
            .chain(crate::factory::model3_link_files(&g.home));
        for f in crate::factory::delete(files.collect())? {
            println!("factory       {}: deleted {}", g.set, f.display());
        }
    } else {
        super::write_cabinet(g);
    }
    let jit = g.machine.jit.is_some();
    // The session's hot-block list goes on with the new machines.
    let list = g.machine.jit_list().cloned();
    let roms = std::mem::replace(&mut g.machine.bus.roms, model3::rom::Roms::program_only(Vec::new()));
    // The old machines go before the new ones are made.
    g.machine = Machine::new(model3::rom::Roms::program_only(vec![0; 8]));
    let l = g.link.set.as_mut().expect("link play on one screen");
    l.machines.clear();
    let dir = l.dir.clone();
    let free = g.link.free;
    let made = (|| {
        let own = g.link.own.as_ref().and_then(|f| std::fs::read(f).ok());
        let all: Vec<usize> = (0..n).collect();
        let kepts = linked::cabinets(&g.set, n, &all, &dir, own.as_deref(), free, &|| Ok(roms.clone()), jit)?;
        kepts
            .iter()
            .map(|k| linked::machine(roms.clone(), k, &g.set, jit, list.as_ref()))
            .collect::<Result<Vec<_>, String>>()
    })();
    let mut ms = match made {
        Ok(ms) => ms,
        Err(e) => {
            (g.kept, g.eeprom) = (None, None);
            g.link.kept.clear();
            return Err(e);
        }
    };
    for m in &mut ms {
        m.bus.serial.log = Some(Vec::new());
    }
    // (Each at rest already: `linked::machine`.)
    g.machine = ms.remove(0);
    l.machines = ms;
    l.hub = model2::link::LinkHub::for_game(n, 1, play);
    linked::fit_hub(&mut l.hub);
    // The boards the link audio mode wants that had stopped, made again by
    // the window (`Session::reopen_link_sounds`), as a new session's start
    // makes them on Model 2.
    l.put_back(reopened, sound);
    for snd in sound.into_iter().chain(l.sounds.iter().flatten()) {
        snd.reset();
    }
    println!(
        "reset         at frame {was}: link play's {n} cabinets from power-on, {} ({})",
        if factory { "as new: factory settings" } else { "keeping each cabinet's settings, backup memory and clock" },
        dir.display()
    );
    Ok(())
}

impl Session {
    /// The menu's Reset game (confirmed): the board model powers the board
    /// off and on between frames, and says so.
    pub(super) fn reset_game(&mut self) {
        self.reopen_link_sounds();
        // What the Cabinet page chose while the game ran: the power cycle's
        // to write (`power_cycle`).
        *self.shared.cabinet.lock().unwrap() = self.menu.pages.cabinet.take();
        self.shared.reset.store(true, Ordering::Release);
        self.set_menu(false);
    }

    /// The menu's Factory settings (confirmed, on More): the board model
    /// deletes the cabinet's files and the resume state and powers the
    /// board on as a new cabinet between frames
    /// (`power_cycle`), and says so, as the Model 2 player's.
    pub(super) fn factory_settings(&mut self) {
        self.reopen_link_sounds();
        // Nothing chosen on the Cabinet page waits any more.
        self.menu.pages.cabinet.forget();
        self.forget_played = true;
        // (Release: the board model sees `factory`, and the boards made
        // again, once it sees `reset`.)
        self.shared.factory.store(true, Ordering::Relaxed);
        self.shared.reset.store(true, Ordering::Release);
        self.set_menu(false);
    }

    /// The menu's Operator menu (confirmed): start operator mode.
    pub(super) fn operator_menu(&mut self) {
        if let Err(why) = self.operator_allowed() {
            return self.menu.warn(format!("Operator menu: {why}"));
        }
        let pad_used = self.menu.pad_used;
        self.start_operator(pad_used);
    }

    /// Why the operator menu can't be started now, if it can't: the Model 2
    /// player's rule (`operator::allowed`): not in a network game or link
    /// play.
    fn operator_allowed(&self) -> Result<(), &'static str> {
        operator::allowed(operator::Playing { game: true, network: self.net, link: !self.views.is_empty() })
    }

    /// Operator mode's pad remap, as it is now, on every gate
    /// (`operator::set_gates`): the player's and each of the hub's pads', as
    /// the Model 2 player's.
    pub(super) fn operator_gates(&mut self) {
        let gates = std::iter::once(&mut self.gate).chain(self.hub.gates_mut());
        operator::set_gates(self.operator.as_ref(), gates);
    }

    /// Select+X: the operator menu, when pressed a second time within
    /// `operator::CONFIRM`.
    pub(super) fn operator_hotkey(&mut self, now: Instant) {
        if let Err(why) = self.operator_allowed() {
            return self.menu.warn(format!("Operator menu: {why}"));
        }
        if operator::waiting(self.operator_armed, now) {
            self.operator_armed = None;
            self.start_operator(true);
        } else {
            self.operator_armed = Some(now);
            self.menu.warn(operator::again(crate::controls::pad_in_use()));
        }
    }

    /// Start operator mode: the menu closes, the game runs on with Test
    /// tapped (which opens its test menu), and the pad's d-pad down and A
    /// are Service and Test until B, Esc, the Esc menu or a reset.
    fn start_operator(&mut self, pad_used: bool) {
        self.set_menu(false);
        let mut mode = operator::Mode::new(&self.args.names[0], pad_used);
        // The board model taps Test, a frame each.
        self.shared.test_tap.store(std::mem::take(&mut mode.open), Ordering::Relaxed);
        self.operator = Some(mode);
        self.operator_gates();
        self.menu.notify("Operator menu");
        self.hold();
    }

    /// Operator mode is over: the game has its buttons back, and Test is
    /// no longer to be tapped (a mode ended in its first frames would
    /// otherwise open the game's test menu all the same).
    pub(super) fn end_operator(&mut self) {
        if self.operator.take().is_some() {
            self.shared.test_tap.store(0, Ordering::Relaxed);
            self.hold();
        }
        self.operator_armed = None;
        self.operator_gates();
    }

    /// A pad event in operator mode (through its gate): d-pad down and A
    /// held as Service and Test, B ends the mode. True if B did.
    pub(super) fn operator_pad(&mut self, ev: crate::pad::Event) -> bool {
        let Some(op) = &mut self.operator else { return false };
        if op.pad_event(ev) {
            self.gate.keep(gilrs::Button::East);
            self.end_operator();
            return true;
        }
        self.hold();
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Operator mode's start holds Test for its first frames on the board
    /// model's thread, a frame each, then lets it be (the keyboard's F2
    /// and the pad's A are the game's controls then).
    #[test]
    fn operator_mode_taps_test_for_its_first_frames() {
        let shared = Shared::default();
        let controls = controls::of("vf3a");
        let test = controls.iter().find(|c| c.name == "test").unwrap();
        let mut held = model3::inputs::Inputs::default();
        controls::set(&mut held, test, 1.0);
        let bits = held.cabinet | held.board;
        shared.test_tap.store(operator::OPEN_FRAMES, Ordering::Relaxed);
        let frames: Vec<bool> = (0..8)
            .map(|_| {
                let mut inputs = model3::inputs::Inputs::default();
                tap_test(&shared, &controls, &mut inputs);
                (inputs.cabinet | inputs.board) & bits != 0
            })
            .collect();
        assert_eq!(frames.iter().filter(|t| **t).count(), operator::OPEN_FRAMES as usize);
        assert!(frames[..5].iter().all(|t| *t) && !frames[5..].iter().any(|t| *t), "{frames:?}");
    }

    /// Reset game is a power cycle: the machine is at reset again (frame 0,
    /// the RAM cleared, the program's ROMs the same), and what the cabinet
    /// keeps (here the backup memory) is kept, and written to the kept file
    /// as the end of a run writes it, so a run started from that file is
    /// the same machine.
    #[test]
    fn reset_game_powers_the_board_off_and_on_keeping_what_the_cabinet_keeps() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/m3-reset-test");
        let file = dir.join(format!("x-{}.kept", std::process::id()));
        let program: Vec<u8> = (0..1u32 << 20).map(|i| i as u8).collect();
        let mut machine = Machine::new(model3::rom::Roms::program_only(program.clone()));
        machine.frames = 77;
        machine.bus.ram[0x100] = 0x5a;
        machine.bus.ram2[..4].copy_from_slice(b"KEPT");
        let mut g = Game {
            machine,
            controls: controls::of("vf3a"),
            script: Vec::new(),
            eeprom: None,
            kept: Some(file.clone()),
            set: "vf3a".into(),
            home: dir.clone(),
            saves: dir.join("saves"),
            quick_at: (None, None),
            reset_at: None,
            load_first: None,
            fresh: false,
            resume: false,
            cheat_defs: romset::pokes::m3_cheats("srally2"),
            link: Default::default(),
            scout: false,
            tape: Default::default(),
        };
        // A cheat on before the reset is off after it (as each time a game
        // starts, on Model 2 too).
        g.machine.bus.holds = romset::pokes::holds(&g.cheat_defs, &["hold-clock".to_string()]);
        assert_eq!(g.machine.bus.holds.len(), 1);
        // The session's JIT hot-block list goes on with the new machine.
        let list = std::sync::Arc::new(model2::jit::HotList::new());
        g.machine.set_jit_list(list.clone());
        power_cycle(&mut g, None, None, false, None).unwrap();
        let m = &g.machine;
        assert!(m.jit_list().is_some_and(|l| std::sync::Arc::ptr_eq(l, &list)), "the hot-block list kept");
        assert!(m.bus.holds.is_empty(), "cheats are off after a reset");
        assert_eq!((m.frames, m.bus.ram[0x100]), (0, 0));
        assert_eq!(&m.bus.ram2[..4], b"KEPT");
        assert_eq!(*m.bus.roms.program, program);
        // The file is what the machine keeps now, and starts the same machine.
        let written = std::fs::read(&file).unwrap();
        assert_eq!(written, m.bus.kept("vf3a"));
        let mut fresh = Machine::new(model3::rom::Roms::program_only(program));
        fresh.bus.remember(&written, "vf3a").unwrap();
        controls::at_rest(&mut fresh.bus.inputs, &g.controls);
        assert_eq!(fresh.hash(), m.hash());
        let _ = std::fs::remove_file(file);
    }

    /// Factory settings is a power cycle as a new cabinet: the kept file
    /// and the resume state are deleted (the save slots are not), and
    /// nothing the cabinet kept is kept.
    #[test]
    fn factory_settings_powers_the_board_on_as_a_new_cabinet() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("m3-factory-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (file, saves) = (dir.join("vf3a.kept"), dir.join("saves"));
        let program: Vec<u8> = (0..1u32 << 20).map(|i| i as u8).collect();
        let mut machine = Machine::new(model3::rom::Roms::program_only(program.clone()));
        machine.bus.ram2[..4].copy_from_slice(b"KEPT");
        std::fs::create_dir_all(&saves).unwrap();
        for f in [file.clone(), saves.join("resume.save"), saves.join("quick.save")] {
            std::fs::write(f, b"x").unwrap();
        }
        let mut g = Game {
            machine,
            controls: controls::of("vf3a"),
            script: Vec::new(),
            eeprom: None,
            kept: Some(file.clone()),
            set: "vf3a".into(),
            home: saves.parent().unwrap().to_path_buf(),
            saves: saves.clone(),
            quick_at: (None, None),
            reset_at: None,
            load_first: None,
            fresh: false,
            resume: false,
            cheat_defs: Vec::new(),
            link: Default::default(),
            scout: false,
            tape: Default::default(),
        };
        power_cycle(&mut g, None, None, true, None).unwrap();
        assert!(!file.exists() && !saves.join("resume.save").exists());
        assert!(saves.join("quick.save").is_file(), "the save slots are kept");
        let fresh = Machine::new(model3::rom::Roms::program_only(program));
        assert_eq!(g.machine.bus.ram2[..4], fresh.bus.ram2[..4], "nothing kept");
        assert_eq!(g.kept.as_deref(), Some(file.as_path()), "the end of the run keeps the new cabinet");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A reset that fails (here the kept file it wrote does not read back:
    /// its set's name is longer than a file's line) stops the run: the
    /// end of the run then leaves the kept and EEPROM files as the reset
    /// wrote them, not written over with a machine that is not the game's.
    #[test]
    fn a_failed_reset_leaves_the_cabinets_files_as_it_wrote_them() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/m3-reset-test");
        let (file, eeprom) = (
            dir.join(format!("failed-{}.kept", std::process::id())),
            dir.join(format!("failed-{}.eeprom", std::process::id())),
        );
        let mut machine = Machine::new(model3::rom::Roms::program_only(vec![0; 1 << 20]));
        machine.bus.ram2[..4].copy_from_slice(b"KEPT");
        let set = "x".repeat(300);
        let (kept, saved) = (machine.bus.kept(&set), machine.bus.eeprom.save());
        let mut g = Game {
            machine,
            controls: controls::of("vf3a"),
            script: Vec::new(),
            eeprom: Some(eeprom.clone()),
            kept: Some(file.clone()),
            set,
            home: dir.clone(),
            saves: dir.join("saves"),
            quick_at: (None, None),
            reset_at: None,
            load_first: None,
            fresh: false,
            resume: false,
            cheat_defs: romset::pokes::m3_cheats("srally2"),
            link: Default::default(),
            scout: false,
            tape: Default::default(),
        };
        assert!(power_cycle(&mut g, None, None, false, None).is_err());
        super::super::write_cabinet(&g);
        let (now, eeprom_now) = (std::fs::read(&file).unwrap(), std::fs::read(&eeprom).unwrap());
        let _ = (std::fs::remove_file(file), std::fs::remove_file(eeprom));
        assert!(now == kept, "the kept file written over");
        assert!(eeprom_now == saved, "the EEPROM's file written over");
    }
}
