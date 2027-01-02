//! A game's operator settings in its own stored record: what its test menu
//! keeps (difficulty, lives, race length, country, ...), read and changed
//! without the test menu (`docs/play.md`, "Cabinet settings"). The bytes of
//! each game are data ([`crate::games::opsettings`]); this is the one reader
//! and writer.
//!
//! A record is only ever read, changed and written back: it must be there
//! (the game has saved it once), be this game's and version's, and pass the
//! game's own checksum. Only a setting's bytes, the checksums and the
//! record's second copy change.
//!
//! A record is an image of `file_size` bytes. Model 2's stores are their
//! files, whole. A Model 3 cabinet's ([`SettingsStore::Model3Kept`]) is its
//! kept file (`SET.kept`, `crate::m3kept`): the record is that file's
//! `eeprom` section, the settings EEPROM's 128 bytes in the file's own
//! order, which is the order the game's own second copy in the backup
//! memory holds them (`scud`'s): its 16-bit words, each low byte first. A
//! table's offsets and masks are into those bytes as the file has them, so
//! a diff of two kept files gives them straight; a 16-bit value is low byte
//! first, and a checksum the game computes over its words is
//! [`Sum::CcittWords`]. Writing one back replaces that section (and the
//! backup memory's copy, [`Record::mirror`]) and leaves every other byte of
//! the file as it was. A game that keeps its settings in the backup memory
//! instead (`vf3a`) has [`SettingsStore::Model3Backup`]: the record is the
//! same file's `backup` section, offsets into it as the file holds it.

use crate::kept::{Kept, IO_BYTES, SRAM_BYTES};
use crate::{m3kept, RecordCrc, SettingsStore, SumKind, EEPROM_BYTES};

/// The file a store is kept in, in the set's data folder.
pub fn file(store: SettingsStore) -> &'static str {
    match store {
        SettingsStore::Eeprom => "eeprom.bin",
        SettingsStore::IoBoard => Kept::IoBoard.file(),
        SettingsStore::BackupRam => Kept::BackupRam.file(),
        // The set's kept file, `SET.kept` ([`file_of`]).
        SettingsStore::Model3Kept | SettingsStore::Model3Backup => ".kept",
    }
}

/// The name of the file `store` is kept in for set `set`, in the set's
/// folder (Model 2's `SET/`, Model 3's `model3/SET/`).
pub fn file_of(store: SettingsStore, set: &str) -> String {
    match store {
        SettingsStore::Model3Kept | SettingsStore::Model3Backup => format!("{set}{}", file(store)),
        _ => file(store).to_string(),
    }
}

fn file_size(store: SettingsStore) -> usize {
    match store {
        SettingsStore::Eeprom => EEPROM_BYTES,
        SettingsStore::IoBoard => IO_BYTES,
        SettingsStore::BackupRam => SRAM_BYTES,
        // The settings EEPROM, out of the kept file.
        SettingsStore::Model3Kept => EEPROM_BYTES,
        // The backup memory, out of the kept file.
        SettingsStore::Model3Backup => m3kept::BACKUP_BYTES,
    }
}

/// The record's image in a file of `store`: the file, or a Model 3 kept
/// file's EEPROM or backup memory section (none from a file that does not read, or of an
/// older format: the next run that keeps it writes it again).
fn image_of(store: SettingsStore, file: &[u8]) -> Option<Vec<u8>> {
    let section = match store {
        SettingsStore::Model3Kept => m3kept::EEPROM,
        SettingsStore::Model3Backup => m3kept::BACKUP,
        _ => return Some(file.to_vec()),
    };
    let p = m3kept::parts(file, None).ok().filter(|p| p.format == m3kept::FORMAT)?;
    p.get(section).filter(|s| s.len() == file_size(store)).map(<[u8]>::to_vec)
}

/// `file` with record `r`'s `image` in it.
fn put(r: &Record, file: &[u8], image: &[u8]) -> Vec<u8> {
    match r.store {
        SettingsStore::Model3Kept => {
            let mut out = m3kept::replace(file, m3kept::EEPROM, image).expect("a file `image_of` read");
            if let Some((at, every)) = r.mirror {
                let p = m3kept::parts(&out, None).expect("just written");
                let mut backup = p.get(m3kept::BACKUP).unwrap_or_default().to_vec();
                for (i, word) in image.chunks(2).enumerate() {
                    if let Some(to) = backup.get_mut(at + every * i..at + every * i + word.len()) {
                        to.copy_from_slice(word);
                    }
                }
                if let Ok(again) = m3kept::replace(&out, m3kept::BACKUP, &backup) {
                    out = again;
                }
            }
            out
        }
        SettingsStore::Model3Backup => m3kept::replace(file, m3kept::BACKUP, image).expect("a file `image_of` read"),
        _ => image.to_vec(),
    }
}

/// How a checksum is computed.
#[derive(Clone, Copy, Debug)]
pub enum Sum {
    /// [`SumKind::Ccitt`].
    Ccitt { init: u16, complement: bool },
    /// [`SumKind::S32a`] from this start value.
    S32a(u32),
    /// [`SumKind::Table`] from this start value.
    Table(u32),
    /// The low 16 bits of the sum of the bytes ([`SumKind::ByteSum`]).
    Bytes,
    /// The low 16 bits of the sum of the little-endian 16-bit words (`bel`).
    Words,
    /// [`SumKind::Ccitt`] of the bytes taken in swapped pairs: a Model 3
    /// game's CRC of its settings EEPROM's 16-bit words, each high byte
    /// first, over a record whose words the file keeps low byte first
    /// (`scud`'s CRC-16/XMODEM, `srally2`'s CRC-16/GENIBUS).
    CcittWords { init: u16, complement: bool },
}

/// A checksum over `from..to` (and `pad` zero bytes after it), kept at
/// `at`, low byte first.
#[derive(Clone, Copy, Debug)]
pub struct Check {
    pub sum: Sum,
    pub at: usize,
    pub from: usize,
    pub to: usize,
    pub pad: usize,
}

impl Check {
    fn compute(&self, image: &[u8]) -> u16 {
        let mut data = image[self.from..self.to].to_vec();
        data.resize(data.len() + self.pad, 0);
        let (kind, init, complement) = match self.sum {
            Sum::Ccitt { init, complement } => (SumKind::Ccitt, init as u32, complement),
            Sum::CcittWords { init, complement } => {
                for pair in data.as_chunks_mut::<2>().0 {
                    pair.swap(0, 1);
                }
                (SumKind::Ccitt, init as u32, complement)
            }
            Sum::S32a(init) => (SumKind::S32a, init, false),
            Sum::Table(init) => (SumKind::Table, init, false),
            Sum::Bytes => (SumKind::ByteSum, 0, false),
            Sum::Words => {
                return data.as_chunks::<2>().0.iter().fold(0, |a: u16, w| a.wrapping_add(u16::from_le_bytes(*w)))
            }
        };
        let crc = RecordCrc { kind, init, complement, to: data.len(), at: 0, from: 0, copy: None, copy_clear: None };
        crc.compute(&data)
    }
}

/// One stored record of a game's settings.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub store: SettingsStore,
    /// Bytes that say the record is this game's and version's: `(offset, bytes)`.
    pub head: &'static [(usize, &'static [u8])],
    pub checks: &'static [Check],
    /// The record's second copy: `(from, length, to)`, written after the
    /// checksums.
    pub copy: Option<(usize, usize, usize)>,
    /// Added to a setting's offsets for this record (`von` keeps the same
    /// settings twice, six bytes apart).
    pub shift: usize,
    /// A Model 3 record's whole image again in the kept file's backup
    /// memory: `(from, every)`, each 16-bit word from `from`, `every` bytes
    /// apart, as the file has it (the `scud` library's copy, which the game
    /// takes when the EEPROM fails its check). Written, never read.
    pub mirror: Option<(usize, usize)>,
}

impl Record {
    /// Whether `image` is this record as the game would keep it.
    pub fn accepts(&self, image: &[u8]) -> Result<(), String> {
        let size = file_size(self.store);
        if image.len() != size {
            return Err(format!("{} bytes, not {size}", image.len()));
        }
        for &(at, bytes) in self.head {
            if image[at..at + bytes.len()] != *bytes {
                return Err("not this game's record".into());
            }
        }
        for c in self.checks {
            let stored = u16::from_le_bytes([image[c.at], image[c.at + 1]]);
            let got = c.compute(image);
            if stored != got {
                return Err(format!("checksum at {:#x}: stored {stored:#06x}, computed {got:#06x}", c.at));
            }
        }
        Ok(())
    }

    /// Write the checksums, then the second copy.
    pub fn seal(&self, image: &mut [u8]) {
        for c in self.checks {
            let [lo, hi] = c.compute(image).to_le_bytes();
            image[c.at] = lo;
            image[c.at + 1] = hi;
        }
        if let Some((from, len, to)) = self.copy {
            image.copy_within(from..from + len, to);
        }
    }
}

/// Some bits of one byte at a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W {
    pub at: usize,
    pub mask: u8,
    pub v: u8,
}

/// The values a setting takes.
#[derive(Clone, Copy, Debug)]
pub enum Values {
    /// One stored byte, written the same at every offset: `(stored, label)`.
    Byte(&'static [usize], &'static [(u8, &'static str)]),
    /// Each choice writes its own bytes or bits.
    Writes(&'static [(&'static str, &'static [W])]),
    /// A numbered range: the stored bytes `stored.0..=stored.1` are shown as
    /// `first`, `first + step`, ...
    Steps { at: &'static [usize], stored: (u8, u8), first: u16, step: u16 },
    /// A 16-bit number at `at`, low byte first, shown as it is: `from`,
    /// `from + step`, ... `to` (`vf3a`'s energy).
    Word { at: usize, from: u16, to: u16, step: u16 },
    /// As [`Values::Writes`], but a choice is read by its first `read`
    /// writes alone; the rest are bytes the test menu sets from them, which
    /// a new cabinet may hold otherwise (`oceanhun`'s COIN/CREDIT SETTING
    /// number, with the counts of the MANUAL SETTING page the menu fills in
    /// from it).
    Keyed { read: usize, choices: &'static [(&'static str, &'static [W])] },
}

/// One setting of a game's record.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    /// Its row's id in the player's menu (`cab-...`).
    pub id: &'static str,
    pub name: &'static str,
    /// What more to say about it, or `""`.
    pub help: &'static str,
    pub values: Values,
    /// `false`: known, but not offered yet.
    pub ready: bool,
}

impl Setting {
    /// Its choices, in menu order: the label and the bytes it writes.
    pub fn choices(&self) -> Vec<(String, Vec<W>)> {
        let whole = |at: &[usize], v: u8| at.iter().map(|&at| W { at, mask: 0xff, v }).collect();
        match self.values {
            Values::Byte(at, values) => values.iter().map(|&(v, l)| (l.to_string(), whole(at, v))).collect(),
            Values::Steps { at, stored, first, step } => (stored.0..=stored.1)
                .enumerate()
                .map(|(i, v)| ((first + step * i as u16).to_string(), whole(at, v)))
                .collect(),
            Values::Word { at, from, to, step } => (from..=to)
                .step_by(step as usize)
                .map(|v| {
                    let [lo, hi] = v.to_le_bytes();
                    (v.to_string(), vec![W { at, mask: 0xff, v: lo }, W { at: at + 1, mask: 0xff, v: hi }])
                })
                .collect(),
            Values::Writes(choices) | Values::Keyed { choices, .. } => {
                choices.iter().map(|&(l, w)| (l.to_string(), w.to_vec())).collect()
            }
        }
    }

    /// How many of a choice's writes say it is the one held: all, but a
    /// [`Values::Keyed`]'s first ones.
    fn read_by(&self) -> usize {
        match self.values {
            Values::Keyed { read, .. } => read,
            _ => usize::MAX,
        }
    }
}

/// A game's settings: its records (the first is the one the game believes,
/// read from) and what is in them, at offsets into each record's file.
#[derive(Debug)]
pub struct Table {
    /// The set: a version of a title has its own layout or none.
    pub id: &'static str,
    pub records: &'static [Record],
    pub settings: &'static [Setting],
}

/// The table of set `id`, if its record has been measured.
pub fn table(id: &str) -> Option<&'static Table> {
    crate::games::opsettings::TABLES.iter().copied().find(|t| t.id == id)
}

impl Table {
    /// The settings offered.
    pub fn offered(&self) -> impl Iterator<Item = &'static Setting> {
        self.settings.iter().filter(|s| s.ready)
    }

    /// Read the records with `read` (by file name, [`file_of`]): `None` if
    /// the one the game believes is missing or not one it would take.
    pub fn load(&'static self, read: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Loaded> {
        Loaded::read(self.records, self.id, read)
    }
}

/// A game's records as read, with the changes made to them.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The record, its file's name, its image, whether it changed.
    images: Vec<(&'static Record, String, Vec<u8>, bool)>,
    /// Each file read, as it was: where a changed image goes back.
    files: Vec<(String, Vec<u8>)>,
}

impl Loaded {
    /// Read `records` of set `set` with `read` (by file name): `None` if
    /// the first, the one the game believes, is missing or not one it would
    /// take; a later one that is, is left out. A table's records
    /// ([`Table::load`]), or a record link play sets a cabinet's role in.
    pub fn read(records: &'static [Record], set: &str, read: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Loaded> {
        let mut out = Loaded { images: vec![], files: vec![] };
        for (i, r) in records.iter().enumerate() {
            let name = file_of(r.store, set);
            let file = out.files.iter().find(|f| f.0 == name).map(|f| f.1.clone()).or_else(|| read(&name));
            match file.and_then(|f| Some((image_of(r.store, &f)?, f))).filter(|(image, _)| r.accepts(image).is_ok()) {
                Some((image, file)) => {
                    if !out.files.iter().any(|f| f.0 == name) {
                        out.files.push((name.clone(), file));
                    }
                    out.images.push((r, name, image, false));
                }
                None if i == 0 => return None,
                None => {}
            }
        }
        Some(out)
    }

    /// Which of the setting's choices the record holds, if any.
    pub fn get(&self, setting: &Setting) -> Option<usize> {
        let (r, _, image, _) = self.images.first()?;
        let read = setting.read_by();
        setting.choices().iter().position(|(_, w)| w.iter().take(read).all(|w| image[w.at + r.shift] & w.mask == w.v))
    }

    /// The bits `writes` would write, as the record holds them now: what puts
    /// them back ([`Loaded::write`]).
    pub fn held(&self, writes: &[W]) -> Vec<W> {
        let Some((r, _, image, _)) = self.images.first() else { return vec![] };
        writes.iter().map(|w| W { v: image[w.at + r.shift] & w.mask, ..*w }).collect()
    }

    /// Put choice `n` of the setting into every record.
    pub fn set(&mut self, setting: &Setting, n: usize) {
        if let Some((_, writes)) = setting.choices().into_iter().nth(n) {
            self.write(&writes);
        }
    }

    /// Put `writes` into every record, and seal each that changed.
    pub fn write(&mut self, writes: &[W]) {
        for (r, _, image, changed) in &mut self.images {
            let before = image.clone();
            for w in writes {
                let at = w.at + r.shift;
                image[at] = (image[at] & !w.mask) | w.v;
            }
            if *image != before {
                r.seal(image);
                *changed = true;
            }
        }
    }

    /// The files to write: name and bytes of each that holds a record that
    /// changed (a Model 3 kept file with its other sections as they were).
    pub fn changed(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        for (name, was) in &self.files {
            let mine = self.images.iter().filter(|i| i.1 == *name);
            if !mine.clone().any(|i| i.3) {
                continue;
            }
            let file = mine.fold(was.clone(), |file, (r, _, image, _)| put(r, &file, image));
            out.push((name.clone(), file));
        }
        out
    }

    /// Every record read: its file's name and its image (a test's).
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.images.iter().map(|(_, name, image, _)| (name.as_str(), image.as_slice()))
    }
}

#[cfg(test)]
#[path = "opsettings_tests.rs"]
mod tests;
