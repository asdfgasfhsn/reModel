//! Factory settings: put a game's own settings (what its test menu keeps)
//! back to how it left the factory, by deleting the files that hold them.
//! `docs/play.md`, "Factory settings".
//!
//! The files are the game's `eeprom.bin`, the settings it keeps outside the
//! EEPROM (`romset::Kept`: `io-settings.bin` or `sram.bin`; every game's
//! `sram.bin` is its backup SRAM, with its high scores), its resume
//! state (Continue), and, for link play, the linked sets' own copies
//! (`SET-linkN/eeprom-I.bin` and their resume states). A Model 3 set's
//! are its `.kept` file (the EEPROM, the backup memory and the clock: what
//! its cabinet keeps) and its resume state ([`model3_files`]), and its
//! link play copies likewise ([`model3_link_files`]). Save slots,
//! the game's controls and reModel's settings are not touched, on either
//! board.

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

/// A Model 3 set's files that Factory settings deletes: the cabinet's
/// kept file `kept` and the resume state in the save folder `saves` (the
/// running session's, or the data folder's: [`model3_in`]).
pub fn model3_files(kept: Option<&Path>, saves: &Path) -> Vec<PathBuf> {
    kept.map(Path::to_path_buf).into_iter().chain([crate::saves::resume_in(saves)]).collect()
}

/// A Model 3 set's link play copies in its home `home`, as a Model 2
/// game's `SET-linkN` ones ([`files`]): each linked cabinet's kept file
/// (`link/nodeN.kept`) and each link session's resume state
/// (`link/saves-N/resume.save`, `m3::linked::saves_dir`).
pub fn model3_link_files(home: &Path) -> Vec<PathBuf> {
    let dir = crate::m3::linked::link_dir(home);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let digits = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
            if name.strip_prefix("node").and_then(|n| n.strip_suffix(".kept")).is_some_and(digits) {
                Some(e.path())
            } else if name.strip_prefix("saves-").is_some_and(digits) {
                Some(crate::saves::resume_in(&e.path()))
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out
}

/// [`model3_files`] of Model 3 set `set` in the data folder `data`, as the
/// launcher plays it (`m3::launch`), with an older player's kept file
/// (`model3/SET.kept`) not yet moved into the set's folder, and its link
/// play copies ([`model3_link_files`]).
pub fn model3_in(data: &Path, set: &str) -> Vec<PathBuf> {
    let kept = crate::m3::launch::kept_file(data, set);
    let home = kept.parent().unwrap_or(data);
    let mut out = model3_files(Some(&kept), &home.join("saves"));
    out.push(data.join("model3").join(format!("{set}.kept")));
    out.extend(model3_link_files(home));
    out
}

/// Delete `set`'s settings and resume state under `data` (a Model 3 set's,
/// [`model3_in`], for one that is no Model 2 game): the files that were
/// there, or the first error.
pub fn restore(data: &Path, set: &str) -> Result<Vec<PathBuf>, String> {
    let model3 = romset::games::find(set).is_err() && romset::catalogue::model3(set).is_some();
    delete(if model3 { model3_in(data, set) } else { files(data, set) })
}

/// Delete `files`: those that were there, or the first error.
pub fn delete(files: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let mut gone = Vec::new();
    for path in files {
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

    /// A Model 3 set's: its kept file (and an older player's not yet moved)
    /// and its resume state, not its saves, controls or settings.
    #[test]
    fn a_model3_sets_are_its_kept_file_and_resume_state() {
        let data = scratch("factory-test-m3");
        let keep = ["model3/vf3a/saves/quick.save", "model3/vf3a/settings.txt", "model3/scud/scud.kept"];
        let gone = ["model3/vf3a/vf3a.kept", "model3/vf3a.kept", "model3/vf3a/saves/resume.save"];
        for f in keep.iter().chain(&gone) {
            touch(data.join(f));
        }
        let mut removed = restore(&data, "vf3a").unwrap();
        removed.sort();
        let mut want: Vec<PathBuf> = gone.iter().map(|f| data.join(f)).collect();
        want.sort();
        assert_eq!(removed, want);
        for f in keep {
            assert!(data.join(f).is_file(), "{f} was kept");
        }
        // A session's own files, wherever they are.
        let kept = data.join("elsewhere/vf3a.kept");
        assert_eq!(model3_files(Some(&kept), &data.join("h/saves")), [kept.clone(), data.join("h/saves/resume.save")]);
        // A Model 3 set's link play copies, as a Model 2 game's.
        let link = data.join("model3/scud/link");
        for f in ["node0.kept", "node1.kept", "saves-2/resume.save", "saves-2/quick.save", "notes.txt"] {
            touch(link.join(f));
        }
        let gone = restore(&data, "scud").unwrap();
        for f in ["node0.kept", "node1.kept", "saves-2/resume.save"] {
            assert!(gone.contains(&link.join(f)), "{f} deleted");
        }
        assert!(link.join("saves-2/quick.save").is_file() && link.join("notes.txt").is_file());
        let _ = std::fs::remove_dir_all(&data);
    }
}
