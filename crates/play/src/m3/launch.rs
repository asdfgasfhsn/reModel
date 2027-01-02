//! A Model 3 set as the launcher lists it and starts it: whether it is
//! there to list ([`listed`]), and what it plays with: the set and the
//! sets it borrows chips from ([`names`]: the catalogue's `borrows`, as
//! `make m3-play`'s `PARENTS`), and its home in the data
//! folder's `model3/` (`model3/SET/`, `library::home`: `out/model3/SET/` in
//! a source tree, as `make m3-play` keeps it; the platform's data folder for
//! an installed player) for its kept file (`SET.kept`), its save states and
//! its still, beside its settings. The rest is the player's one command line
//! (`crate::args::model3`), so a set started from the launcher, by `--game`
//! and by `remodel-play --model3` play alike.

use romset::catalogue::Entry;
use std::path::{Path, PathBuf};

/// Whether the launcher lists `entry` from the ROM folder `rom` (or its
/// `model3/`): when its chips are all there, in its own zip or in those of
/// its title's other sets (a merged zip, or one named for another version).
/// A zip of its own whose chips aren't is listed too, for the Model 3
/// player's check to say what is missing (`model3::rom::Set::open`), unless
/// another version of the title can be played: one `scud.zip` holds
/// `scuda`, and a `scud` beside it would only fail to start. Only the zips'
/// lists are read.
pub fn listed(entry: &Entry, rom: &Path) -> bool {
    if whole(entry, rom) {
        return true;
    }
    let title = entry.parent.unwrap_or(entry.id);
    let mut versions = romset::games::model3::SETS.iter().filter(|e| e.parent.unwrap_or(e.id) == title);
    model3::rom::find(rom, entry.id).is_some() && !versions.any(|e| whole(e, rom))
}

/// Whether every chip of `entry`'s list is there.
fn whole(entry: &Entry, rom: &Path) -> bool {
    let Some(files) = romset::games::model3::files(entry.id) else { return false };
    let borrows: Vec<String> = entry.borrows.iter().map(|b| b.to_string()).collect();
    model3::rom::Set::open_with(rom, entry.id, &borrows, Some(files)).is_ok()
}

/// The set, then the sets it borrows chips from (as `make m3-play`'s
/// `SET PARENTS`).
pub fn names(entry: &Entry) -> Vec<String> {
    std::iter::once(entry.id).chain(entry.borrows.iter().copied()).map(String::from).collect()
}

/// The file the set's cabinet keeps with the power off, in its folder in
/// the data folder `data` (`out/model3/SET/SET.kept` in a source tree, as
/// `make m3-play` keeps it). Until 2026-12-20 it was `model3/SET.kept`,
/// loose in `model3/`: the player moves one there into the set's folder
/// the first time the set is played (`super::move_old_kept`).
pub fn kept_file(data: &Path, set: &str) -> PathBuf {
    data.join("model3").join(set).join(format!("{set}.kept"))
}

/// The set's home in `data`: the folder of its saves and its still
/// (`library::home`, `model3/SET`).
pub fn home_dir(data: &Path, entry: &Entry) -> PathBuf {
    data.join(crate::library::home(entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The launcher lists a set whose archive is a 7z, in either folder, as it does a zip
    /// (`model3::rom::find`, the search a Model 2 set's goes through).
    #[test]
    fn a_set_in_a_7z_is_listed() {
        let e = romset::catalogue::model3("vf3a").unwrap();
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-listed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("model3")).unwrap();
        assert!(!listed(e, &dir));
        std::fs::write(dir.join("model3/vf3a.7z"), b"").unwrap();
        assert!(listed(e, &dir));
        std::fs::remove_file(dir.join("model3/vf3a.7z")).unwrap();
        std::fs::write(dir.join("vf3a.7z"), b"").unwrap();
        assert!(listed(e, &dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_set_starts_as_make_m3_play_starts_it() {
        let e = romset::catalogue::find("von2a").unwrap();
        let kept = kept_file(Path::new("out"), "von2a");
        assert_eq!(kept, Path::new("out/model3/von2a/von2a.kept"));
        let home = home_dir(Path::new("out"), &e);
        assert_eq!(home, Path::new("out/model3/von2a"));
        assert_eq!(names(&e), ["von2a", "von2"]);
        assert_eq!(names(romset::catalogue::model3("vf3a").unwrap()), ["vf3a"]);
    }

    /// What the launcher gives a set and what `remodel-play --model3` reads
    /// are one command line: the launcher's set with the player's options.
    #[test]
    fn the_launchers_command_line_is_the_players() {
        let e = romset::catalogue::find("scudj").unwrap();
        let (kept, home) = (kept_file(Path::new("d"), e.id), home_dir(Path::new("d"), &e));
        let resume = Path::new("d/model3/scudj/saves/resume.save");
        let mut s = crate::settings::Settings::default();
        let o =
            crate::options(&mut s, ["--rom", "r", "--frames", "600", "--no-jit"].map(String::from).to_vec()).unwrap();
        let launch = crate::args::Launch {
            names: names(&e),
            kept: Some(kept.clone()),
            home: Some(home.clone()),
            load: Some(resume.into()),
            from_launcher: true,
            cli_set: true,
        };
        let a = crate::args::model3(&o, &s, launch);
        assert_eq!(a.names, ["scudj"]);
        assert_eq!((a.rom.as_path(), a.kept.as_deref()), (Path::new("r"), Some(kept.as_path())));
        assert_eq!((a.home.as_deref(), a.load.as_deref()), (Some(home.as_path()), Some(resume)));
        assert!(a.from_launcher && a.frames == Some(600) && !a.jit);
    }

    /// A set is listed when its zip is there, else not (with no zips to
    /// hold its chips); with `rom/`, every title with a zip is.
    #[test]
    fn a_set_is_listed_as_a_model2_set_is() {
        let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/m3-listed-none");
        assert!(romset::games::model3::SETS.iter().all(|e| !listed(e, &none)));
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        if model3::rom::find(&rom, "vf3a").is_none() {
            return;
        }
        // Whatever versions the zips hold, each title with one is listed.
        for e in romset::games::model3::SETS.iter().filter(|e| model3::rom::find(&rom, e.id).is_some()) {
            let title = e.parent.unwrap_or(e.id);
            let mut versions = romset::games::model3::SETS.iter().filter(|v| v.parent.unwrap_or(v.id) == title);
            assert!(versions.any(|v| listed(v, &rom)), "{}", e.id);
        }
    }

    /// Whether a set has a music board, by its zips' lists alone (the
    /// launcher's Sound page), is what loading its music board finds, for
    /// a set of each kind of board: none (`vf3a`), `scud`'s, `srally2`'s
    /// and `daytona2`'s (where the ROM folder has them).
    #[test]
    fn a_music_board_is_told_by_the_zips_lists() {
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        for set in ["vf3a", "vf3tb", "scud", "scuda", "srally2", "daytona2"] {
            let e = romset::catalogue::find(set).unwrap();
            // (A zip can hold another version's program: `listed`.)
            let absent = |s: &str| model3::rom::find(&rom, s).is_none();
            if absent(e.id) || e.borrows.iter().any(|s| absent(s)) || !listed(&e, &rom) {
                continue;
            }
            let borrows: Vec<String> = e.borrows.iter().map(|b| b.to_string()).collect();
            let chips = model3::rom::Set::open(&rom, set, &borrows).unwrap();
            let loaded = model3::rom::music(&chips).unwrap().is_some();
            assert_eq!(model3::rom::has_music(&chips), loaded, "{set}");
            assert_eq!(loaded, !set.starts_with("vf3"), "{set}");
        }
    }

    /// Every set of the table opens with the sets it borrows from, and
    /// between them they have the program, data and model ROMs' sockets,
    /// where the ROM folder has them (`rom/`, else skipped). (By the zips'
    /// lists, not their contents: inflating every set takes minutes in a
    /// test build. `remodel m3-boot SET BORROWS` loads one in full.)
    #[test]
    fn every_model3_set_opens_with_its_borrows() {
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        let mut opened = 0;
        for e in romset::games::model3::SETS {
            // (A zip can hold another version's program: `listed`.)
            let absent = |s: &str| model3::rom::find(&rom, s).is_none();
            if absent(e.id) || e.borrows.iter().any(|s| absent(s)) || !listed(e, &rom) {
                continue;
            }
            let borrows: Vec<String> = e.borrows.iter().map(|b| b.to_string()).collect();
            let set = model3::rom::Set::open(&rom, e.id, &borrows).unwrap_or_else(|err| panic!("{}: {err}", e.id));
            let mut sockets: Vec<u32> = set.chips().iter().map(|c| c.0).collect();
            for b in e.borrows {
                // (Unchecked: its zip may hold another version's program.)
                let set = model3::rom::Set::open_with(&rom, b, &[], None).unwrap_or_else(|err| panic!("{b}: {err}"));
                sockets.extend(set.chips().iter().map(|c| c.0));
            }
            let has = |s: &u32| sockets.contains(s);
            assert!(model3::rom::PROGRAM_SOCKETS.iter().all(has), "{}: a program chip missing", e.id);
            assert!(model3::rom::DATA_SOCKETS.iter().flatten().any(has), "{}: no data ROM", e.id);
            assert!(model3::rom::MODEL_SOCKETS.iter().all(has), "{}: a model ROM chip missing", e.id);
            opened += 1;
        }
        eprintln!("{opened} of {} Model 3 sets opened", romset::games::model3::SETS.len());
    }
}
