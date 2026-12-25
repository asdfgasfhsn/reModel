//! Factory settings: put a game's own settings (what its test menu keeps)
//! back to how it left the factory, by deleting the files that hold them.
//! `docs/play.md`, "Factory settings".
//!
//! The files are the game's `eeprom.bin`, the settings it keeps outside the
//! EEPROM (`romset::Kept`: `io-settings.bin` or `sram.bin`; every game's
//! `sram.bin` is its backup SRAM, with its high scores), its resume
//! state (Continue), and, for link play, the linked sets' own copies
//! (`SET-linkN/eeprom-I.bin` and their resume states). Save slots, the
//! game's controls and reModel's settings are not touched.

use std::path::{Path, PathBuf};

/// Every file in `data` that holds `set`'s settings or its resume state
/// (the ones that exist or not: callers delete what is there).
pub fn files(data: &Path, set: &str) -> Vec<PathBuf> {
    let own = data.join(set);
    let mut out = vec![own.join("eeprom.bin")];
    out.extend([romset::kept::Kept::IoBoard, romset::kept::Kept::BackupRam].map(|k| own.join(k.file())));
    let states = ["resume.save", "resume.played", "before.save", "before.played"];
    out.extend(states.map(|f| own.join("saves").join(f)));
    // Linked sets: `SET-link2`, `SET-link3`, ...: one EEPROM for each machine, and a resume state.
    let linked = format!("{set}-link");
    if let Ok(entries) = std::fs::read_dir(data) {
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name();
                let name = name.to_string_lossy();
                name.strip_prefix(&linked).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            })
            .map(|e| e.path())
            .collect();
        dirs.sort();
        for dir in dirs {
            if let Ok(inner) = std::fs::read_dir(&dir) {
                let mut eeproms: Vec<PathBuf> = inner
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                            n.strip_prefix("eeprom-")
                                .and_then(|r| r.strip_suffix(".bin"))
                                .is_some_and(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
                        })
                    })
                    .collect();
                eeproms.sort();
                out.extend(eeproms);
            }
            out.extend(states.map(|f| dir.join("saves").join(f)));
        }
    }
    out
}

/// Delete `set`'s settings and resume state under `data`: the files that
/// were there, or the first error.
pub fn restore(data: &Path, set: &str) -> Result<Vec<PathBuf>, String> {
    let mut gone = Vec::new();
    for path in files(data, set) {
        match std::fs::remove_file(&path) {
            Ok(()) => gone.push(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: PathBuf) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn it_deletes_the_settings_and_the_resume_state_and_nothing_else() {
        let data = scratch("factory-test");
        let keep = [
            "daytona/saves/quick.save",
            "daytona/saves/slot1.save",
            "daytona/bindings.txt",
            "play-settings.txt",
            "daytona-net/saves/resume.save",
            "daytona-linkage/eeprom-0.bin",
            "hotd/eeprom.bin",
            "hotd-link2/eeprom-0.bin",
            "hotd/saves/resume.save",
        ];
        let gone = [
            "daytona/eeprom.bin",
            "daytona/io-settings.bin",
            "daytona/sram.bin",
            "daytona/saves/resume.save",
            "daytona/saves/before.save",
            "daytona/saves/before.played",
            "daytona-link2/eeprom-0.bin",
            "daytona-link2/eeprom-1.bin",
            "daytona-link2/saves/resume.save",
            "daytona-link3/eeprom-2.bin",
        ];
        for f in keep.iter().chain(&gone) {
            touch(data.join(f));
        }
        let mut removed = restore(&data, "daytona").unwrap();
        removed.sort();
        let mut want: Vec<PathBuf> = gone.iter().map(|f| data.join(f)).collect();
        want.sort();
        assert_eq!(removed, want);
        for f in keep {
            assert!(data.join(f).is_file(), "{f} was kept");
        }
        for f in gone {
            assert!(!data.join(f).exists(), "{f} is gone");
        }
        // Nothing there: nothing to do, and no error.
        assert_eq!(restore(&data, "daytona").unwrap(), Vec::<PathBuf>::new());
        assert_eq!(restore(&data.join("nowhere"), "daytona").unwrap(), Vec::<PathBuf>::new());
        let _ = std::fs::remove_dir_all(&data);
    }
}
