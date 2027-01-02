//! Start the game over (Game settings, Cabinet) on a Model 2 game: the board powered off and on in place,
//! as a Model 3 set's is (`m3::switches::power_cycle`; docs/play.md,
//! "Start the game over"). A cabinet's reset is its power switch, and what outlives
//! it is what the board keeps unpowered: the EEPROM, the settings a game
//! keeps outside it (`romset::Kept`) and the backup SRAM's records. So
//! between two frames those are written as leaving the game writes them,
//! the machine is put back to the state a machine just made from the same
//! ROMs is in, what the cabinet kept is put back into it, and the sound
//! boards go back to their state at power-on through the shared sound
//! thread's Reset (`sound::Sound::reset`). RAM, CPU and the rest start
//! afresh; the window, the sound device, run-ahead (which sees the load,
//! `model2::Machine::loads`), photo mode's history, the catalogue and the
//! rumble's pad stay, as they do over a load.
//!
//! Until 2026-12-20 Start the game over started a new session of the game instead
//! (the window's game left and started again, the sound device opened
//! again). What that did that still has to happen happens here: the
//! cabinet's files are written first, the cheats are off (a game starts
//! with none, on both boards), the rumble stops and forgets what the game
//! asked, and the menu says "Game reset". Link play (several machines in
//! one window, each with its own files, and the hub) still starts again
//! that way (`Play::reset_game`), and a network game still refuses.

use crate::{clock_fps, saves, Play};
use std::time::{Duration, Instant};

impl Play {
    /// Power the board of the single game being played off and on
    /// (`Play::reset_game`, the menu's Start the game over, confirmed). If the
    /// power-on state can't be made the game goes on as it was and the
    /// menu says why; if it can't be loaded (the machine half loaded) the
    /// game starts again from power-on as a new session, as a failed load
    /// does.
    pub(crate) fn power_cycle(&mut self) {
        self.cabinet.steer = Default::default();
        let rom = self.settings.rom.clone();
        let Some(s) = self.session.as_mut().filter(|s| !s.preview && s.link.is_none() && s.net.is_none()) else {
            return;
        };
        // The state a machine of the same ROMs and geometrizer is in at power-on.
        let power_on = romset::RomSet::load(s.game, &rom, false).map_err(|e| e.to_string()).map(|roms| {
            let mut fresh = model2::Machine::new(&roms);
            fresh.bus.geo.configure_like(&mut s.machine.bus.geo);
            fresh.save_state()
        });
        let power_on = match power_on {
            Ok(state) => state,
            Err(e) => {
                eprintln!("reset         {}: {e}", s.game.id);
                return self.menu.error(format!("Can't reset the game: {e}"));
            }
        };
        // What the cabinet keeps with the power off: written as leaving
        // the game writes it, and put back below.
        s.save_eeprom();
        let was = s.machine.frames;
        let mut eeprom = s.machine.bus.eeprom.save();
        let mut kept = s.kept.as_ref().map(|(k, _)| (*k, s.machine.bus.settings_dump(k.store(), k.size())));
        let mut backup = s.backup.as_ref().map(|_| s.machine.bus.backup_ram().to_vec());
        // The cabinet settings chosen while the game ran (Restart the game
        // now): into the files, and into what the board keeps as it starts
        // again, as a Model 3 set's (`m3::switches::power_cycle`).
        if let Some(p) = self.menu.pages.cabinet.take() {
            if let Err(e) = p.write() {
                self.menu.error(format!("Cabinet settings: {e}"));
            }
            let sram = romset::Kept::BackupRam.file();
            let held = |name: &str| match name {
                "eeprom.bin" => Some(eeprom.clone()),
                _ if kept.as_ref().is_some_and(|(k, _)| k.file() == name) => kept.as_ref().map(|k| k.1.clone()),
                _ if name == sram => backup.clone(),
                _ => None,
            };
            for (name, bytes) in p.apply_to(held) {
                if name == "eeprom.bin" {
                    eeprom = bytes.clone();
                }
                if let Some((_, image)) = kept.as_mut().filter(|(k, _)| k.file() == name) {
                    *image = bytes.clone();
                }
                if let Some(image) = backup.as_mut().filter(|_| name == sram) {
                    *image = bytes;
                }
            }
        }
        if let Err(e) = s.machine.load_state(&power_on) {
            let (set, from) = (s.game.id.to_string(), crate::library::Start::New);
            eprintln!("reset         {set}: the power-on state did not load ({e}); starting the game again");
            self.session = None;
            self.start_game_n(&set, from, 0);
            return self.menu.notify(saves::GAME_RESET);
        }
        let bus = &mut s.machine.bus;
        bus.eeprom.load(&eeprom);
        if let Some((k, image)) = kept {
            bus.settings_load(k.store(), &image);
            s.kept = Some((k, image));
        }
        if let Some(image) = backup {
            bus.settings_load(romset::SettingsStore::BackupRam, &image);
            s.backup = Some(image);
        }
        // Bytes for the sound and drive boards of the machine before.
        bus.uart_log.clear();
        if let Some(tap) = &mut bus.ff_tap {
            tap.clear();
        }
        // Cheats are off each time a game starts (Model 3's reset too).
        s.set_cheats(&[]);
        if let Some(snd) = &s.sound {
            snd.reset();
        }
        println!(
            "reset         at frame {was}: powered off and on, keeping the cabinet's EEPROM{}{}",
            if s.kept.is_some() { ", settings" } else { "" },
            if s.backup.is_some() { " and backup SRAM" } else { "" }
        );
        if let Some(f) = &mut self.ff {
            f.stop();
        }
        // Time and the picture start again, as after a load.
        self.epoch = Instant::now() - Duration::from_secs_f64(s.machine.frames as f64 / clock_fps());
        if let Some(g) = &mut self.gpu {
            let core = g.drawer.core();
            core.renderer.reset_history();
            core.frame.forget();
            core.views.iter_mut().for_each(|v| v.frame.forget());
        }
        self.menu.notify(saves::GAME_RESET);
    }
}
