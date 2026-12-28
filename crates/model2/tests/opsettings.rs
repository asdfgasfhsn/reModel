//! The cabinet settings tables against records the games save themselves:
//! each game is booted with a blank cabinet until it has written its
//! settings, and the table must read every row from them and write the same
//! bytes back (`make operator-settings-test`; needs the ROMs; a few minutes).
//! Nothing a game writes is kept: the records are read out of the emulated
//! machine into memory and changed there. No data folder is opened and no
//! file is written.

use std::path::Path;

use romset::opsettings::file;
use romset::SettingsStore;

/// Frames from power-on by which every game has saved its record.
const FRAMES: u64 = 1200;

#[test]
#[ignore = "boots every game: make operator-settings-test"]
fn every_table_reads_the_record_its_game_saves_and_writes_it_back_the_same() {
    std::env::set_var("REMODEL_ROM_CACHE", "off");
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let mut failed = vec![];
    for t in romset::games::opsettings::TABLES {
        let game = romset::games::find(t.id).expect("the manifest");
        let Ok(roms) = romset::RomSet::load(game, &rom, false) else {
            eprintln!("skipped: no {} in rom/", t.id);
            continue;
        };
        let mut machine = model2::Machine::new(&roms);
        machine.enable_jit(model2::jit::Config::default()).expect("the JIT");
        while machine.frames < FRAMES {
            machine.run_slice(u64::MAX).expect("the game runs");
        }
        let dump = |name: &str| {
            let bus = &machine.bus;
            if name == file(SettingsStore::Eeprom) {
                Some(bus.eeprom.save())
            } else if name == file(SettingsStore::IoBoard) {
                Some(bus.settings_dump(SettingsStore::IoBoard, romset::kept::IO_BYTES))
            } else {
                Some(bus.backup_ram().to_vec())
            }
        };
        let Some(records) = t.load(dump) else {
            let why: Vec<String> =
                t.records.iter().map(|r| format!("{:?}", r.accepts(&dump(file(r.store)).unwrap()))).collect();
            failed.push(format!("{}: {}", t.id, why.join(", ")));
            continue;
        };
        for s in t.settings {
            if records.get(s).is_none() {
                failed.push(format!("{}: {} holds none of its choices", t.id, s.id));
            }
            for n in 0..s.choices().len() {
                let mut changed = records.clone();
                changed.set(s, n);
                if changed.get(s) != Some(n)
                    || t.records.iter().zip(changed.files()).any(|(r, f)| r.accepts(f.1).is_err())
                {
                    failed.push(format!("{}: {} choice {n} does not write a record the game takes", t.id, s.id));
                }
            }
        }
        for (r, (name, image)) in t.records.iter().zip(records.files()) {
            let mut sealed = image.to_vec();
            r.seal(&mut sealed);
            if sealed != image {
                failed.push(format!("{}: {name} sealed again is not the game's", t.id));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
