//! What a cabinet keeps with the power off, as one file for a window or
//! a run to start from: the settings EEPROM, the backup memory (the
//! second copy of the settings, credits, rankings) and the clock's
//! registers (docs/hw/model3.md, "What a cabinet keeps").
//!
//! A kept file must load in every later reModel: a cabinet's settings and
//! rankings are not to be lost to an upgrade. Format 2 (`kept`) is lines
//! saying what it is, who wrote it and the set, then sections, each a line
//! `NAME SIZE` and that many bytes, then a line `end` and a hash of what
//! came before it. A reader takes the sections it knows and passes over
//! the others, and one that is missing leaves that part as a new cabinet
//! has it; so a later reModel adds a section without a new format, and
//! changes what a section means only with a new format that it converts
//! from. Format 1 (`reM3kpt1`, before 2026-12-14) is read as it was.
//! The files in `golden/` hold this to account.

use crate::bus::{Bus, RAM2_SIZE};
use crate::{clock, keys, Machine, Stop};
use romset::m3kept::{self, BACKUP, CLOCK, EEPROM};
use std::path::{Path, PathBuf};

/// The format this build writes (`romset::m3kept`, the container); it reads
/// it and every one before it.
pub const FORMAT: u32 = m3kept::FORMAT;

// Format 1's clock is the board's registers.
const _: () = assert!(m3kept::CLOCK_1 == clock::REGISTERS);
// The cabinet settings of a game kept in the backup memory (`SettingsStore::Model3Backup`) are
// read as a section of this size.
const _: () = assert!(m3kept::BACKUP_BYTES == RAM2_SIZE);

/// What a kept file holds, read whole before anything is put back.
#[derive(Debug, Default)]
struct Parts<'a> {
    eeprom: Option<&'a [u8]>,
    clock: Option<&'a [u8; clock::REGISTERS]>,
    backup: Option<&'a [u8]>,
}

/// The parts of a kept file of `set`, or why it does not read.
fn parts<'a>(file: &'a [u8], set: &str) -> Result<Parts<'a>, String> {
    let p = m3kept::parts(file, Some(set))?;
    let clock = match p.get(CLOCK) {
        Some(c) => Some(c.try_into().map_err(|_| "the kept file is damaged (the clock's size)".to_string())?),
        None => None,
    };
    // (A later reModel's sections are passed over.)
    Ok(Parts { eeprom: p.get(EEPROM), clock, backup: p.get(BACKUP) })
}

impl Bus {
    /// What is kept, as a file of `set`'s cabinet.
    pub fn kept(&self, set: &str) -> Vec<u8> {
        let eeprom = self.eeprom.save();
        let clock = self.clock.kept(self.now / self.second);
        let sections: [(&str, &[u8]); 3] = [(EEPROM, &eeprom), (CLOCK, &clock), (BACKUP, &self.ram2)];
        m3kept::write(&crate::save::made_by(), set, &sections)
    }

    /// Put back what `kept` gave for `set`'s cabinet (or a format 1 file,
    /// which does not say its set). The clock goes on from the time it
    /// had: it does not run while nothing does. A file that does not read
    /// changes nothing.
    pub fn remember(&mut self, file: &[u8], set: &str) -> Result<(), String> {
        let parts = parts(file, set)?;
        if let Some(backup) = parts.backup.filter(|b| b.len() != RAM2_SIZE) {
            return Err(format!("the kept backup memory is {} bytes, and the board's {RAM2_SIZE}", backup.len()));
        }
        if let Some(eeprom) = parts.eeprom {
            self.eeprom.load(eeprom);
        }
        if let Some(regs) = parts.clock {
            self.clock = clock::Clock::from_kept(regs);
        }
        if let Some(backup) = parts.backup {
            self.ram2.copy_from_slice(backup);
        }
        Ok(())
    }
}

/// Write a kept file whole or not at all: by way of a file beside it,
/// renamed over it once written.
pub fn write_file(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let mut part = file.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, file)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// Move a kept file that does not read out of the way, so that the
/// cabinet's new one does not replace it: `FILE.unread`, or
/// `FILE.unread2` and on if there is one. Where it went.
pub fn set_aside(file: &Path) -> std::io::Result<PathBuf> {
    let named = |n: u32| {
        let mut p = file.as_os_str().to_owned();
        p.push(if n == 1 { ".unread".to_string() } else { format!(".unread{n}") });
        PathBuf::from(p)
    };
    let to = (1..).map(named).find(|p| !p.exists()).expect("a free name");
    std::fs::rename(file, &to)?;
    Ok(to)
}

/// The switches that set a new cabinet of `set` to stand alone, and the
/// frame it is done by: the games that come set as one of a row of linked
/// cabinets start again for ever without the network board. Each is its
/// own test menu's `LINK ID`, moved to `SINGLE` as an operator would
/// (docs/games/scud.md, daytona2.md).
pub fn alone(set: &str) -> Option<(keys::Keys, u64)> {
    let presses = |name: &str, from: u32, every: u32, times: u32, held: u32| {
        (0..times).map(|k| format!("{}:{name}*{held}", from + k * every)).collect::<Vec<_>>().join(",")
    };
    let (script, frames) = match set {
        "scud" | "scuda" | "scudplus" | "scudplusa" => {
            // `scud`'s page has a line fewer than the others'.
            let (more, by) = if set == "scud" { (8, 0) } else { (9, 20) };
            let script = [
                "300:test*4".into(),
                presses("service", 400, 20, 8, 3),
                "560:test*3,620:service*3,640:test*3,660:test*3".into(),
                presses("service", 680, 20, more, 3),
                format!("{}:test*3", 840 + by),
                presses("service", 900 + by, 20, 4, 3),
                format!("{}:test*3", 990 + by),
            ];
            (script.join(","), 1100)
        }
        "daytona2" | "dayto2pe" => {
            // The clock's page first, then the menu: `dayto2pe`'s comes
            // up by itself, and its page has more lines.
            let pe = set == "dayto2pe";
            let script = [
                presses("service", 400, 40, 6, 5),
                if pe { "700:test*5".into() } else { "700:test*5,1400:test*5".into() },
                presses("service", 1500, 30, 8, 5),
                "1800:test*5,1900:service*5,1990:test*5,2080:test*5,2170:test*5".into(),
                presses("service", 2260, 30, if pe { 11 } else { 8 }, 5),
                if pe { "2650:test*5".into() } else { "2530:test*5".into() },
                presses("service", if pe { 2750 } else { 2620 }, 30, 5, 5),
                if pe { "2950:test*5".into() } else { "2800:test*5".into() },
            ];
            (script.join(","), if pe { 3400 } else { 3000 })
        }
        "lemans24" => {
            // TEST MENU to GAME ASSIGNMENTS, COMMUNICATION MODE from
            // SLAVE to NO LINK, down its longer page to EXIT, and out by
            // the menu's EXIT (docs/games/lemans24.md).
            let script = [
                "300:test*4".into(),
                presses("service", 500, 30, 7, 4),
                "740:test*4".into(),
                presses("service", 800, 30, 2, 4),
                "900:test*4".into(),
                presses("service", 1000, 30, 7, 4),
                "1250:test*4".into(),
                presses("service", 1350, 30, 4, 4),
                "1500:test*4".into(),
            ];
            (script.join(","), 1600)
        }
        _ => return None,
    };
    Some((keys::parse(&script).expect("a script of its own"), frames))
}

impl Machine {
    /// Run the frames to `until` with the switches of `script`.
    pub fn work(&mut self, script: &keys::Keys, until: u64) -> Result<(), Stop> {
        let idle = self.bus.inputs.clone();
        while self.frames < until {
            keys::apply(self, &idle, script);
            self.run_frame()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new() -> Bus {
        Bus::new(crate::rom::Roms::program_only(vec![0; 2 << 20]))
    }

    /// A cabinet with something in each part: its EEPROM, both ends of
    /// its backup memory, and its clock at 23:59:58 at second 0, three
    /// seconds before the power goes off.
    fn used() -> Bus {
        let mut bus = new();
        bus.ram2[0] = 0x12;
        bus.ram2[RAM2_SIZE - 1] = 0x34;
        for (reg, digit) in [8, 5, 9, 5, 3, 2].into_iter().enumerate() {
            bus.clock.write(reg, digit, 0);
        }
        bus.clock.write(clock::DAY, 7, 0);
        let mut eeprom = vec![0u8; 128];
        eeprom[..6].copy_from_slice(b"M3SEGA");
        eeprom[127] = 0x5a;
        bus.eeprom.load(&eeprom);
        bus.now = 3 * bus.second;
        bus
    }

    /// What `used` keeps, put back.
    fn is_used(again: &mut Bus) {
        assert_eq!((again.ram2[0], again.ram2[RAM2_SIZE - 1]), (0x12, 0x34));
        assert_eq!(again.clock.read(clock::SECONDS, 0), 1);
        assert_eq!((again.clock.read(clock::HOURS, 0), again.clock.read(clock::DAY, 0)), (0, 7));
        let eeprom = again.eeprom.save();
        assert_eq!((&eeprom[..6], eeprom[127]), (&b"M3SEGA"[..], 0x5a));
    }

    #[test]
    fn a_cabinet_starts_with_what_it_kept() {
        crate::save::set_made_by(crate::save::TEST_VERSION);
        let file = used().kept("vf3a");
        assert!(file.starts_with(b"REMODEL-M3-KEPT-2\nmade-by v9.9.9-test\nset vf3a\neeprom 128\n"));
        let mut again = new();
        again.remember(&file, "vf3a").unwrap();
        is_used(&mut again);
        assert_eq!(again.kept("vf3a"), file);
        // Cut short anywhere, damaged, another set's, or not one at all,
        // it is refused and changes nothing.
        for n in 0..file.len() {
            assert!(again.remember(&file[..n], "vf3a").is_err(), "{n}");
        }
        let mut bad = file.clone();
        bad[200] ^= 1;
        assert!(again.remember(&bad, "vf3a").unwrap_err().contains("damaged"));
        assert!(again.remember(&file, "scud").unwrap_err().contains("a cabinet of vf3a keeps, not of scud"));
        assert!(again.remember(b"", "vf3a").is_err() && again.remember(b"hello", "vf3a").is_err());
        assert_eq!(again.kept("vf3a"), file);
    }

    #[test]
    fn a_later_files_sections_are_passed_over_and_missing_ones_are_new() {
        crate::save::set_made_by(crate::save::TEST_VERSION);
        let file = used().kept("vf3a");
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let at = |what: &str| text(&file).find(what).unwrap();
        // A section this build does not know, before the end: passed over.
        let body = [&file[..at("end ")], b"lights 3\nabc"].concat();
        let more = [&body[..], format!("end {:016x}\n", m3kept::fnv(&body)).as_bytes()].concat();
        let mut b = new();
        b.remember(&more, "vf3a").unwrap();
        is_used(&mut b);
        // A section missing: that part as a new cabinet has it.
        let body = [&file[..at("clock 16")], &file[at("backup ")..at("end ")]].concat();
        let less = [&body[..], format!("end {:016x}\n", m3kept::fnv(&body)).as_bytes()].concat();
        let mut c = new();
        c.remember(&less, "vf3a").unwrap();
        assert_eq!((c.ram2[0], c.clock.read(clock::DAY, 0)), (0x12, 0));
        // A newer format is refused, saying so.
        let newer = text(&file).replacen("KEPT-2", "KEPT-3", 1);
        let e = c.remember(newer.as_bytes(), "vf3a").unwrap_err();
        assert!(e.contains("reModel 9.9.9-test with format 3") && e.contains("update reModel"), "{e}");
    }

    /// The committed kept files (`golden/`, made from `used`, nothing of a
    /// game's in them) load as they did, format 1 and this build's: a
    /// change that stops one loading fails here. `REMODEL_BLESS=1` writes
    /// this format's again, only for a deliberate change.
    #[test]
    fn the_golden_kept_files_still_load() {
        crate::save::set_made_by(crate::save::TEST_VERSION);
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("golden");
        let now = dir.join(format!("kept-{FORMAT}.kept"));
        if std::env::var_os("REMODEL_BLESS").is_some() {
            write_file(&now, &used().kept("golden")).unwrap();
        }
        for format in 1..=FORMAT {
            let path = dir.join(format!("kept-{format}.kept"));
            let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let mut b = new();
            b.remember(&file, "golden").unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            is_used(&mut b);
        }
        assert_eq!(std::fs::read(&now).unwrap(), used().kept("golden"), "this build writes its format as it did");
    }

    #[test]
    fn a_file_that_does_not_read_is_set_aside_and_one_is_written_whole() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("m3-kept-test-{}", std::process::id()));
        let file = dir.join("vf3a.kept");
        write_file(&file, b"one").unwrap();
        assert!(!dir.join("vf3a.kept.part").exists());
        assert_eq!(set_aside(&file).unwrap(), dir.join("vf3a.kept.unread"));
        write_file(&file, b"two").unwrap();
        assert_eq!(set_aside(&file).unwrap(), dir.join("vf3a.kept.unread2"));
        assert_eq!(std::fs::read(dir.join("vf3a.kept.unread")).unwrap(), b"one");
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_linked_games_have_a_script_to_stand_alone() {
        for set in ["scud", "scuda", "scudplus", "scudplusa", "daytona2", "dayto2pe", "lemans24"] {
            let (script, frames) = alone(set).unwrap();
            // Its last switch let go with time left to save the settings.
            let last = script.iter().map(|k| k.1).max().unwrap();
            assert!((last + 60..last + 600).contains(&frames), "{set}: {last}, {frames}");
        }
        assert!(alone("scudj").is_none() && alone("srally2").is_none());
    }
}
