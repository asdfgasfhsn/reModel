//! The file a Model 3 cabinet keeps with the power off (`model3::kept`,
//! docs/hw/model3.md, "What a cabinet keeps"), as a container of named
//! sections: read, written, and one section replaced with every other byte
//! of the file as it was.
//!
//! It is here, not in `model3`, because the board model is not the only
//! reader: the cabinet settings (`crate::opsettings`, the store
//! `SettingsStore::Model3Kept`) read the settings EEPROM out of a kept file
//! and write it back, and `model3` depends on this crate (so this crate
//! cannot depend on it). The board model fills the sections and takes them
//! back (`model3::kept`); what each section's bytes mean is its business.
//!
//! Format 2 is lines saying what it is (`REMODEL-M3-KEPT-2`), who wrote it
//! (`made-by vX`) and the set (`set NAME`), then sections, each a line
//! `NAME SIZE` and that many bytes, then a line `end HASH`, an FNV-1a hash
//! of what came before it. A reader takes the sections it knows and passes
//! over the others. Format 1 (`reM3kpt1`, before 2026-12-14) is read as it
//! was: its three parts come back as the sections of the same names.

/// How a format 1 file starts: what it is and its version.
pub const HEAD_1: &[u8; 8] = b"reM3kpt1";

/// How a file of a later format starts, its format after it.
pub const PREFIX: &str = "REMODEL-M3-KEPT-";

/// The format this build writes; it reads it and every one before it.
pub const FORMAT: u32 = 2;

/// The sections of format 2: the settings EEPROM (its 16-bit words, low
/// byte first), the clock's registers and the backup memory.
pub const EEPROM: &str = "eeprom";
pub const CLOCK: &str = "clock";
pub const BACKUP: &str = "backup";

/// The backup memory's size: the `backup` section's.
pub const BACKUP_BYTES: usize = 128 << 10;

/// Format 1's clock: its registers, one byte each.
pub const CLOCK_1: usize = 16;

/// FNV-1a: what closes a file, to tell it was cut short or damaged.
pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// What a kept file holds.
#[derive(Debug, Default)]
pub struct Parts<'a> {
    /// Its format (1 or [`FORMAT`]).
    pub format: u32,
    /// Format 2: the lines before the first section, as they are.
    pub head: &'a [u8],
    /// The sections in the file's order.
    pub sections: Vec<(&'a str, &'a [u8])>,
}

impl<'a> Parts<'a> {
    /// The section `name` (the last, if there were two).
    pub fn get(&self, name: &str) -> Option<&'a [u8]> {
        self.sections.iter().rev().find(|s| s.0 == name).map(|s| s.1)
    }
}

/// Split a line off `rest` (at most `most` bytes before its end).
fn line<'a>(rest: &mut &'a [u8], most: usize) -> Option<&'a str> {
    let end = rest.iter().take(most + 1).position(|&b| b == b'\n')?;
    let text = std::str::from_utf8(&rest[..end]).ok()?;
    *rest = &rest[end + 1..];
    Some(text)
}

/// The parts of a kept file (of `set`, if given: another set's is
/// refused), or why it does not read.
pub fn parts<'a>(file: &'a [u8], set: Option<&str>) -> Result<Parts<'a>, String> {
    let damaged = |why: &str| format!("the kept file is damaged ({why})");
    if let Some(rest) = file.strip_prefix(HEAD_1) {
        // Format 1: the EEPROM's size and bytes, the clock, the backup memory.
        let one = || {
            let (size, rest) = rest.split_first_chunk::<4>()?;
            let (eeprom, rest) = rest.split_at_checked(u32::from_be_bytes(*size) as usize)?;
            let (clock, backup) = rest.split_at_checked(CLOCK_1)?;
            Some(Parts { format: 1, head: &[], sections: vec![(EEPROM, eeprom), (CLOCK, clock), (BACKUP, backup)] })
        };
        return one().ok_or_else(|| damaged("cut short"));
    }
    let mut rest = file.strip_prefix(PREFIX.as_bytes()).ok_or("not what a Model 3 cabinet keeps")?;
    let format = line(&mut rest, 10).and_then(|f| f.parse::<u32>().ok()).ok_or_else(|| damaged("its format"))?;
    let made_by = line(&mut rest, 200).and_then(|l| l.strip_prefix("made-by ")).ok_or_else(|| damaged("no made-by"))?;
    if format > FORMAT {
        return Err(format!(
            "this kept file was made by reModel {} with format {format}; this build reads format {FORMAT} and \
             older: update reModel",
            made_by.trim_start_matches('v')
        ));
    }
    let name = line(&mut rest, 200).and_then(|l| l.strip_prefix("set ")).ok_or_else(|| damaged("no set"))?;
    if let Some(set) = set.filter(|&s| s != name) {
        return Err(format!("what a cabinet of {name} keeps, not of {set}"));
    }
    let mut out = Parts { format, head: &file[..file.len() - rest.len()], sections: Vec::new() };
    loop {
        let at = file.len() - rest.len();
        let head = line(&mut rest, 200).ok_or_else(|| damaged("cut short"))?;
        if let Some(hash) = head.strip_prefix("end ") {
            if u64::from_str_radix(hash, 16).ok() != Some(fnv(&file[..at])) {
                return Err(damaged("its hash"));
            }
            return Ok(out);
        }
        let (name, size) = head.split_once(' ').ok_or_else(|| damaged("a section's line"))?;
        let size = size.parse::<usize>().map_err(|_| damaged("a section's size"))?;
        let (bytes, after) = rest.split_at_checked(size).ok_or_else(|| damaged("cut short"))?;
        rest = after;
        out.sections.push((name, bytes));
    }
}

/// The set a kept file is of (its `set NAME` line), if it says.
pub fn set_of(file: &[u8]) -> Option<&str> {
    let mut rest = file.strip_prefix(PREFIX.as_bytes())?;
    line(&mut rest, 10)?;
    line(&mut rest, 200)?;
    line(&mut rest, 200)?.strip_prefix("set ")
}

/// Sections after `head`, then the end line.
fn close(mut out: Vec<u8>, sections: &[(&str, &[u8])]) -> Vec<u8> {
    for (name, bytes) in sections {
        out.extend(format!("{name} {}\n", bytes.len()).into_bytes());
        out.extend(*bytes);
    }
    let hash = fnv(&out);
    out.extend(format!("end {hash:016x}\n").into_bytes());
    out
}

/// A kept file of this format: of `set`, written by `made_by` (`v0.30.0`).
pub fn write(made_by: &str, set: &str, sections: &[(&str, &[u8])]) -> Vec<u8> {
    close(format!("{PREFIX}{FORMAT}\nmade-by {made_by}\nset {set}\n").into_bytes(), sections)
}

/// `file` with the section `name` holding `bytes` (its size line with
/// them): its lines and every other section as they were, the hash made
/// again. Only a file of this format is changed (an older one is written in
/// this format by the next run that keeps it), and only a section it has.
pub fn replace(file: &[u8], name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let p = parts(file, None)?;
    if p.format != FORMAT {
        return Err(format!("a kept file of format {}, not {FORMAT}", p.format));
    }
    if p.get(name).is_none() {
        return Err(format!("the kept file has no {name}"));
    }
    let sections: Vec<(&str, &[u8])> =
        p.sections.iter().map(|&(n, b)| (n, if n == name { bytes } else { b })).collect();
    Ok(close(p.head.to_vec(), &sections))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Vec<u8> {
        write(
            "v9.9.9-test",
            "scud",
            &[(EEPROM, &[1, 2, 3, 4]), (CLOCK, &[0; 16]), ("lights", b"abc"), (BACKUP, &[9; 8])],
        )
    }

    #[test]
    fn a_section_replaced_leaves_every_other_byte_as_it_was() {
        let f = file();
        let new = replace(&f, EEPROM, &[5, 6, 7, 8, 9]).unwrap();
        let p = parts(&new, Some("scud")).unwrap();
        assert_eq!(p.get(EEPROM), Some(&[5, 6, 7, 8, 9][..]));
        assert_eq!(p.get("lights"), Some(&b"abc"[..]), "a later reModel's section is kept");
        assert_eq!(p.get(BACKUP), Some(&[9; 8][..]));
        // The same bytes again: the same file.
        assert_eq!(replace(&new, EEPROM, &[1, 2, 3, 4]).unwrap(), f);
        assert!(replace(&f, "nothing", &[]).is_err());
        assert_eq!(set_of(&f), Some("scud"));
        assert!(parts(&f, Some("vf3a")).unwrap_err().contains("a cabinet of scud keeps, not of vf3a"));
        let mut bad = f.clone();
        bad[60] ^= 1;
        assert!(parts(&bad, None).unwrap_err().contains("damaged"));
    }

    #[test]
    fn a_format_1_file_reads_and_is_not_changed() {
        let mut one = HEAD_1.to_vec();
        one.extend(4u32.to_be_bytes());
        one.extend([1, 2, 3, 4]);
        one.extend([0; CLOCK_1]);
        one.extend([7; 8]);
        let p = parts(&one, Some("any")).unwrap();
        assert_eq!((p.format, p.get(EEPROM), p.get(BACKUP)), (1, Some(&[1, 2, 3, 4][..]), Some(&[7; 8][..])));
        assert!(replace(&one, EEPROM, &[0; 4]).is_err());
    }
}
