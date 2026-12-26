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

use crate::kept::{Kept, IO_BYTES, SRAM_BYTES};
use crate::{RecordCrc, SettingsStore, SumKind, EEPROM_BYTES};

/// The file a store is kept in, in the set's data folder.
pub fn file(store: SettingsStore) -> &'static str {
    match store {
        SettingsStore::Eeprom => "eeprom.bin",
        SettingsStore::IoBoard => Kept::IoBoard.file(),
        SettingsStore::BackupRam => Kept::BackupRam.file(),
    }
}

fn file_size(store: SettingsStore) -> usize {
    match store {
        SettingsStore::Eeprom => EEPROM_BYTES,
        SettingsStore::IoBoard => IO_BYTES,
        SettingsStore::BackupRam => SRAM_BYTES,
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
            Values::Writes(choices) => choices.iter().map(|&(l, w)| (l.to_string(), w.to_vec())).collect(),
            Values::Steps { at, stored, first, step } => (stored.0..=stored.1)
                .enumerate()
                .map(|(i, v)| ((first + step * i as u16).to_string(), whole(at, v)))
                .collect(),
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

    /// Read the records with `read` (by file name): `None` if the one the
    /// game believes is missing or not one it would take.
    pub fn load(&'static self, read: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Loaded> {
        let mut images = vec![];
        for (i, r) in self.records.iter().enumerate() {
            match read(file(r.store)).filter(|image| r.accepts(image).is_ok()) {
                Some(image) => images.push((r, image, false)),
                None if i == 0 => return None,
                None => {}
            }
        }
        Some(Loaded { images })
    }
}

/// A game's records as read, with the changes made to them.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The record, its file, whether it changed.
    images: Vec<(&'static Record, Vec<u8>, bool)>,
}

impl Loaded {
    /// Which of the setting's choices the record holds, if any.
    pub fn get(&self, setting: &Setting) -> Option<usize> {
        let (r, image, _) = self.images.first()?;
        setting.choices().iter().position(|(_, w)| w.iter().all(|w| image[w.at + r.shift] & w.mask == w.v))
    }

    /// Put choice `n` of the setting into every record.
    pub fn set(&mut self, setting: &Setting, n: usize) {
        let Some((_, writes)) = setting.choices().into_iter().nth(n) else { return };
        for (r, image, changed) in &mut self.images {
            let before = image.clone();
            for w in &writes {
                let at = w.at + r.shift;
                image[at] = (image[at] & !w.mask) | w.v;
            }
            if *image != before {
                r.seal(image);
                *changed = true;
            }
        }
    }

    /// The files to write: name and bytes of each record that changed.
    pub fn changed(&self) -> impl Iterator<Item = (&'static str, &[u8])> {
        self.images.iter().filter(|(_, _, changed)| *changed).map(|(r, image, _)| (file(r.store), image.as_slice()))
    }

    /// Every record read: name and bytes (a test's).
    pub fn files(&self) -> impl Iterator<Item = (&'static str, &[u8])> {
        self.images.iter().map(|(r, image, _)| (file(r.store), image.as_slice()))
    }
}

#[cfg(test)]
#[path = "opsettings_tests.rs"]
mod tests;
