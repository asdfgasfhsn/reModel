//! The cabinet's own settings as the menu has them (`docs/play.md`, "Cabinet
//! settings"): what the game's record says, what was chosen while the game
//! runs and waits for its restart, and the writing of it. The record itself
//! is `romset::opsettings`.
//!
//! A game reads its settings when it starts, so a file is only written while
//! the game is not running; and a resume state would bring the old settings
//! back, so writing drops it (a save slot keeps its own, and is left alone).
//! Before a file's first change it is copied beside itself
//! ([`BEFORE`]), and every write is a new file renamed into place.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use romset::opsettings::{self, Loaded, Setting, Table};

/// What the copy of a file from before its first change is called, after the
/// file's own name. It is made once and never written again.
pub const BEFORE: &str = ".before-cabinet";

/// `path` with `more` after its name.
fn beside(path: &Path, more: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(more);
    path.with_file_name(name)
}

/// Put `bytes` at `path` whole or not at all.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = beside(path, ".new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&new, path)
}

/// Keep the file as it was, if no copy is there yet.
fn keep_original(path: &Path, was: &[u8]) -> std::io::Result<()> {
    let copy = beside(path, BEFORE);
    if copy.exists() {
        return Ok(());
    }
    replace(&copy, was)
}

/// The record a game starts from while it has no file, where the manifest
/// gives one for the I/O board (`Game::backup_ram`: `daytona`). The game never
/// writes it itself before its test menu saves, so the file may never appear.
/// (`desert` has none: it writes its defaults at boot, and the player keeps
/// them.)
fn seed(id: &str, name: &str) -> Option<Vec<u8>> {
    let game = romset::games::find(id).ok()?;
    if game.board != romset::Board::Model2 || game.backup_ram.is_empty() || name != romset::Kept::IoBoard.file() {
        return None;
    }
    let mut record = vec![0; romset::kept::IO_BYTES];
    for &(at, bytes) in game.backup_ram {
        record.get_mut(at..at + bytes.len())?.copy_from_slice(bytes);
    }
    Some(record)
}

/// The record file `name` of `id` as the game would start from it.
fn current(data: &Path, id: &str, name: &str) -> std::io::Result<Vec<u8>> {
    match std::fs::read(data.join(id).join(name)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => seed(id, name).ok_or(e),
        read => read,
    }
}

/// The resume states of `set` under `data`: Continue's, and the one kept
/// from before it.
fn places(data: &Path, set: &str) -> impl Iterator<Item = PathBuf> {
    let saves = data.join(set).join("saves");
    ["resume.save", "resume.played", "before.save", "before.played"].into_iter().map(move |f| saves.join(f))
}

fn load(data: &Path, table: &'static Table) -> Option<Loaded> {
    table.load(|name| current(data, table.id, name).ok())
}

/// One game's cabinet settings.
#[derive(Default)]
pub struct Cabinet {
    table: Option<&'static Table>,
    records: Option<Loaded>,
    /// The set looked at since the menu opened: the files are read once.
    looked: Option<String>,
    /// The game has a place to Continue from.
    pub place: bool,
    /// Chosen while the game runs, for its next start: (row id, choice).
    pending: Vec<(&'static str, usize)>,
    /// The player has said yes to a change since the menu was opened.
    pub agreed: bool,
}

impl Cabinet {
    /// `set` has been read since the menu opened.
    pub fn looked(&self, set: &str) -> bool {
        self.looked.as_deref() == Some(set)
    }

    /// Read `set`'s record, if it has a table: when the menu opens on it.
    pub fn open(&mut self, data: &Path, set: &str) {
        if self.looked(set) {
            return;
        }
        self.looked = Some(set.to_string());
        let table = opsettings::table(set);
        if self.table.map(|t| t.id) != table.map(|t| t.id) {
            self.pending.clear();
            self.agreed = false;
        }
        self.table = table;
        self.records = table.and_then(|t| load(data, t));
        self.place = places(data, set).any(|p| p.exists());
    }

    /// The menu closed: the next one reads the record and asks again.
    pub fn close(&mut self) {
        self.records = None;
        self.looked = None;
        self.agreed = false;
    }

    /// The set whose table this is.
    pub fn set(&self) -> Option<&'static str> {
        self.table.map(|t| t.id)
    }

    /// The settings to show, each with its choice (chosen but not yet
    /// written, else the record's). None: the game has no table. Empty: it
    /// has not saved a record yet.
    pub fn rows(&self) -> Option<Vec<(&'static Setting, usize)>> {
        let table = self.table?;
        let Some(records) = &self.records else { return Some(Vec::new()) };
        let chosen = |s: &Setting| self.pending.iter().find(|p| p.0 == s.id).map(|p| p.1).or_else(|| records.get(s));
        Some(table.offered().filter_map(|s| Some((s, chosen(s)?))).collect())
    }

    /// Something waits for the game to start again.
    pub fn waits(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Keep choice `n` of the row `id` for the game's next start.
    pub fn keep(&mut self, id: &'static str, n: usize) {
        let Some(setting) = self.table.and_then(|t| t.offered().find(|s| s.id == id)) else { return };
        self.pending.retain(|p| p.0 != id);
        if self.records.as_ref().and_then(|r| r.get(setting)) != Some(n) {
            self.pending.push((id, n));
        }
    }

    /// Nothing waits any more (Factory settings).
    pub fn forget(&mut self) {
        self.pending.clear();
        self.records = None;
        self.looked = None;
    }

    /// Write choice `n` of the row `id` now (the game is not running).
    pub fn set_now(&mut self, data: &Path, id: &'static str, n: usize) -> Result<(), String> {
        self.pending.retain(|p| p.0 != id);
        self.pending.push((id, n));
        self.write(data)
    }

    /// Write what waits, into the record as the game left it, and drop the
    /// resume state. Call it only with the game not running.
    pub fn write(&mut self, data: &Path) -> Result<(), String> {
        let (Some(table), false) = (self.table, self.pending.is_empty()) else { return Ok(()) };
        let pending = std::mem::take(&mut self.pending);
        let Some(mut records) = load(data, table) else {
            return Err("the game's settings record is not there".into());
        };
        for (id, n) in pending {
            if let Some(s) = table.offered().find(|s| s.id == id) {
                records.set(s, n);
            }
        }
        let files: Vec<_> = records.changed().collect();
        if !files.is_empty() {
            // (Every copy before any write: a game with two records keeps both.)
            for (name, _) in &files {
                let path = data.join(table.id).join(name);
                current(data, table.id, name)
                    .and_then(|was| {
                        std::fs::create_dir_all(data.join(table.id))?;
                        keep_original(&path, &was)
                    })
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            for (name, bytes) in files {
                let path = data.join(table.id).join(name);
                replace(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                println!("cabinet       {}: {name} written", table.id);
            }
            for place in places(data, table.id) {
                let _ = std::fs::remove_file(place);
            }
            self.place = false;
        }
        self.records = load(data, table);
        Ok(())
    }
}

#[cfg(test)]
#[path = "cabset_tests.rs"]
mod tests;
