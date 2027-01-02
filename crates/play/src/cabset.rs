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
//!
//! Either board's set, the same way: a Model 2 game's records are files in
//! its folder (`SET/`), a Model 3 set's its cabinet's kept file in its own
//! (`model3/SET/SET.kept`, [`Home`]). What is chosen while the game runs
//! waits for its restart: the menu's Restart the game now hands it over
//! ([`Cabinet::take`], [`Pending`]) to the power cycle, which writes it into
//! the files and into the records the board keeps as it starts again;
//! leaving the game writes it ([`Cabinet::write`]).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use romset::catalogue::Entry;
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

/// Where a set's records are: its folder, and a Model 3 cabinet's kept
/// file (`--kept`), which a session may keep elsewhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// The set's folder: its records, and its saves in `saves/`.
    pub dir: PathBuf,
    /// A Model 3 cabinet's kept file (None: `SET.kept` in `dir`).
    pub kept: Option<PathBuf>,
}

impl Home {
    /// The set's home in the data folder `data`, either board's
    /// (`library::home`: `SET/`, `model3/SET/`).
    pub fn of(data: &Path, entry: &Entry) -> Home {
        Home { dir: data.join(crate::library::home(entry)), kept: None }
    }

    /// The file `name` of the set's records ([`opsettings::file_of`]).
    fn path(&self, name: &str) -> PathBuf {
        match &self.kept {
            Some(kept) if name.ends_with(opsettings::file(romset::SettingsStore::Model3Kept)) => kept.clone(),
            _ => self.dir.join(name),
        }
    }

    /// The resume states: Continue's, and the one kept from before it.
    fn places(&self) -> impl Iterator<Item = PathBuf> {
        let saves = self.dir.join("saves");
        ["resume.save", "resume.played", "before.save", "before.played"].into_iter().map(move |f| saves.join(f))
    }
}

/// The record file `name` of `id` as the game would start from it.
fn current(home: &Home, id: &str, name: &str) -> std::io::Result<Vec<u8>> {
    match std::fs::read(home.path(name)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => seed(id, name).ok_or(e),
        read => read,
    }
}

fn load(home: &Home, table: &'static Table) -> Option<Loaded> {
    table.load(|name| current(home, table.id, name).ok())
}

/// The choices that wait for a game to start again, handed to what
/// restarts it ([`Cabinet::take`]): the board's thread, for a Model 3 set.
#[derive(Clone, Debug)]
pub struct Pending {
    table: &'static Table,
    choices: Vec<(&'static str, usize)>,
    /// Where the set's records are.
    pub home: Home,
}

impl Pending {
    /// The choices put into `records`.
    fn apply(&self, records: &mut Loaded) {
        for &(id, n) in &self.choices {
            if let Some(s) = self.table.offered().find(|s| s.id == id) {
                records.set(s, n);
            }
        }
    }

    /// Write the choices into the files, as they are now: each file copied
    /// beside itself before its first change, then replaced whole, and the
    /// resume states dropped. False if nothing changed.
    pub fn write(&self) -> Result<bool, String> {
        let (home, id) = (&self.home, self.table.id);
        let Some(mut records) = load(home, self.table) else {
            return Err("the game's settings record is not there".into());
        };
        self.apply(&mut records);
        let files = records.changed();
        if files.is_empty() {
            return Ok(false);
        }
        // (Every copy before any write: a game with two records keeps both.)
        for (name, _) in &files {
            let path = home.path(name);
            current(home, id, name)
                .and_then(|was| {
                    if let Some(folder) = path.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    keep_original(&path, &was)
                })
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        for (name, bytes) in files {
            let path = home.path(&name);
            replace(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("cabinet       {id}: {name} written");
        }
        for place in home.places() {
            let _ = std::fs::remove_file(place);
        }
        Ok(true)
    }

    /// The same choices put into the records a board holds as it restarts
    /// in place (`power::power_cycle`, `m3::switches::power_cycle`): `read`
    /// gives a file of the set's by name ([`opsettings::file_of`]) as the
    /// board has it; the files changed, by name.
    pub fn apply_to(&self, read: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<(String, Vec<u8>)> {
        let Some(mut records) = self.table.load(read) else { return Vec::new() };
        self.apply(&mut records);
        records.changed()
    }
}

/// One game's cabinet settings.
#[derive(Default)]
pub struct Cabinet {
    table: Option<&'static Table>,
    /// Where its records are.
    home: Home,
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

    /// Read the set's record, if it has a table: when the menu opens on
    /// it, the set's home in the data folder `data`.
    pub fn open(&mut self, data: &Path, entry: &Entry) {
        self.open_at(Home::of(data, entry), entry.id);
    }

    /// The same, for a set whose records are at `home` (a Model 3 session's
    /// own `--kept` file).
    pub fn open_at(&mut self, home: Home, set: &str) {
        if self.looked(set) {
            return;
        }
        self.looked = Some(set.to_string());
        let table = opsettings::table(set);
        if self.table.map(|t| t.id) != table.map(|t| t.id) || self.home != home {
            self.pending.clear();
            self.agreed = false;
        }
        self.table = table;
        self.records = table.and_then(|t| load(&home, t));
        self.place = home.places().any(|p| p.exists());
        self.home = home;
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
    pub fn set_now(&mut self, id: &'static str, n: usize) -> Result<(), String> {
        self.pending.retain(|p| p.0 != id);
        self.pending.push((id, n));
        self.write()
    }

    /// What waits, for the game's restart in place: it is the restart's to
    /// write now (`Pending::write`, `Pending::apply_to`), and nothing waits
    /// here any more.
    pub fn take(&mut self) -> Option<Pending> {
        let table = self.table.filter(|_| !self.pending.is_empty())?;
        let choices = std::mem::take(&mut self.pending);
        // (Read again when the menu next opens: the files will have changed.)
        self.records = None;
        self.looked = None;
        Some(Pending { table, choices, home: self.home.clone() })
    }

    /// Write what waits, into the record as the game left it, and drop the
    /// resume state. Call it only with the game not running.
    pub fn write(&mut self) -> Result<(), String> {
        let Some(pending) = self.take() else { return Ok(()) };
        let wrote = pending.write();
        if matches!(wrote, Ok(true)) {
            self.place = false;
        }
        self.records = load(&self.home, pending.table);
        self.looked = Some(pending.table.id.to_string());
        wrote.map(|_| ())
    }
}

#[cfg(test)]
#[path = "cabset_tests.rs"]
mod tests;
