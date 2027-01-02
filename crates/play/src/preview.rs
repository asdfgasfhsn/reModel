//! The launcher's live attract mode previews: getting a game ready to show,
//! either board's, by the same rules.
//!
//! A preview starts from a save state at the game's `attract_frame` (from
//! its manifest, the catalogue's `Entry`: a frame of the attract mode that
//! shows it well), so it's live almost at once. The state is made the first
//! time a game is previewed, by running it headless from power-on to that
//! frame (with its sound boards, so the preview has its sound), and kept in
//! the set's folder of the data dir ([`cache_path`]; the save state format
//! of F5 and the slots), made again if it no longer loads or is of another
//! frame. A fresh EEPROM (a Model 3 set: a new cabinet, `m3::preview`) is
//! used, never the player's.
//!
//! Each job runs on a thread of its own: loading the chips and the state
//! (or making the state), then building the preview's machine and its sound
//! boards and loading the state into them, so the main thread only takes
//! over a finished machine (`Ready`) and opens the sound device. Building
//! and loading take 100 to 200 ms; on the main thread they froze the
//! launcher. Only one built machine waits or is being built at a time
//! (`Slot`). One state is made at a time: making another stops it. A job
//! that only loads is dropped once its card isn't selected any more; one
//! making a state finishes it, so the next visit is quick.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How a preview's machine is set up: as the settings were when it was asked
/// for.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    /// Model 2's geometrizer (a Model 3 set has one board model).
    pub geo: model2::geo::GeoMode,
    /// The i960 interpreted (Model 3: the PowerPC without its JIT).
    pub interp: bool,
    /// With its sound boards.
    pub sound: bool,
}

/// What a job previews: a Model 2 game, or a Model 3 set as its session is
/// set up (`m3::Args`, `Args::preview`).
pub enum Job {
    Model2(&'static romset::Game),
    Model3(Box<crate::m3::Args>),
}

/// The chips a preview was built from: a start of its game need not load
/// them again.
pub enum Chips {
    Model2(romset::RomSet),
    Model3(model3::rom::Roms),
}

/// A preview's machine at the attract frame, and its sound boards there too.
pub enum Built {
    /// Without its JIT, which is enabled where it runs; the geometrizer it
    /// was set up for.
    Model2 {
        game: &'static romset::Game,
        machine: model2::Built,
        /// (Boxed: with a second sound board's state in it, it would
        /// make every preview the size of a Model 2 one.)
        live: Option<Box<model2::audio::Live>>,
        geo: model2::geo::GeoMode,
    },
    /// Its session made ready (`m3::Prepared`): the main thread starts it.
    Model3(Box<crate::m3::Prepared>),
}

/// A game ready to preview.
pub struct Ready {
    pub set: &'static str,
    pub chips: Chips,
    /// Where they were read from, and its files as they were then.
    pub rom: PathBuf,
    pub stamp: Files,
    pub built: Built,
    /// The state was made just now (else read from the cache).
    pub made: bool,
    /// Since the job started.
    pub took: Duration,
    /// How much of `took` was building the machine, and loading the state.
    pub building: Duration,
    pub loaded: Duration,
    /// Held until the machine is taken over or dropped.
    _slot: Taken,
}

pub enum Event {
    Ready(Box<Ready>),
    /// The state was made and kept, for a game no longer wanted.
    Made(&'static str, Duration),
    /// The game can't be previewed (missing chips, say).
    Failed(String, String),
}

/// Room for one built machine that isn't a session's yet.
#[derive(Clone, Default)]
struct Slot(Arc<AtomicBool>);

struct Taken(Arc<AtomicBool>);

impl Slot {
    /// Wait for the room, unless `gone` says it isn't wanted any more.
    fn take(&self, gone: impl Fn() -> bool) -> Option<Taken> {
        loop {
            if gone() {
                return None;
            }
            if !self.0.swap(true, Ordering::Acquire) {
                return Some(Taken(self.0.clone()));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Clone, Default)]
struct Flags {
    /// Stop: nothing of this job is wanted.
    cancel: Arc<AtomicBool>,
    /// Another game is selected: a state being made is still finished, but
    /// no machine is built from it.
    unwanted: Arc<AtomicBool>,
}

impl Flags {
    fn gone(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.unwanted.load(Ordering::Relaxed)
    }
}

struct Running {
    set: String,
    flags: Flags,
    /// Making the state: frames run so far, of `total`.
    making: bool,
    frames: Arc<AtomicU64>,
    total: u64,
}

struct Message {
    flags: Flags,
    event: Option<Event>,
}

/// The preview's cached state for `entry`, in its folder of the data dir
/// (`library::home`): a Model 2 game's for the geometrizer `geo`
/// (`preview-chip.save`, `preview-native.save`), a Model 3 set's
/// `preview.save` (one board model, nothing to choose).
pub fn cache_path(entry: &romset::catalogue::Entry, geo: model2::geo::GeoMode) -> PathBuf {
    let name = match (entry.system, geo) {
        (romset::catalogue::System::Model3, _) => "preview.save",
        (_, model2::geo::GeoMode::Chip) => "preview-chip.save",
        _ => "preview-native.save",
    };
    crate::settings::data_dir().join(crate::library::home(entry)).join(name)
}

pub struct Previews {
    jobs: Vec<Running>,
    tx: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    /// Results waiting for the next `poll`.
    held: Vec<Message>,
    /// Held while a job looks at its flags and sends, and while they are set
    /// and the queue emptied, so that nothing cancelled is left in it.
    gate: Arc<Mutex<()>>,
    slot: Slot,
}

impl Default for Previews {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Previews { jobs: Vec::new(), tx, rx, held: Vec::new(), gate: Default::default(), slot: Default::default() }
    }
}

impl Previews {
    /// Get `entry` ready to preview (from ROM folder `rom`, as `job` says,
    /// set up as `setup`), unless it's on the way. Jobs only loading for
    /// other games are dropped; one making another game's state is too if
    /// this one needs making.
    pub fn request(&mut self, entry: &romset::catalogue::Entry, job: Job, rom: &Path, setup: Setup) {
        if self.jobs.iter().any(|j| j.set == entry.id) {
            return;
        }
        let path = cache_path(entry, setup.geo);
        let make = !path.is_file();
        self.drop_jobs(|j| !j.making || make);
        let attract = entry.attract_frame;
        let running = Running {
            set: entry.id.to_string(),
            flags: Flags::default(),
            making: make,
            frames: Arc::new(AtomicU64::new(0)),
            total: attract,
        };
        let (flags, frames, tx, rom) =
            (running.flags.clone(), running.frames.clone(), self.tx.clone(), rom.to_path_buf());
        let (gate, slot, set) = (self.gate.clone(), self.slot.clone(), entry.id);
        let spawned = std::thread::Builder::new().name(format!("preview {set}")).spawn(move || {
            give_back();
            let event = match job {
                Job::Model2(game) => run(game, &rom, setup, &path, &flags, &frames, &slot),
                Job::Model3(args) => run_model3(set, *args, attract, &rom, &path, &flags, &frames, &slot),
            };
            let _sending = gate.lock().unwrap_or_else(PoisonError::into_inner);
            // (A state that was made is reported even so: it is kept.)
            if !flags.cancel.load(Ordering::Relaxed) || matches!(event, Some(Event::Made(..))) {
                let _ = tx.send(Message { flags: flags.clone(), event });
            }
        });
        if spawned.is_ok() {
            self.jobs.push(running);
        }
    }

    /// Cancel the jobs `which` picks, and drop what they already sent.
    fn drop_jobs(&mut self, which: impl Fn(&Running) -> bool) {
        let gate = self.gate.clone();
        let _emptying = gate.lock().unwrap_or_else(PoisonError::into_inner);
        for j in self.jobs.iter().filter(|j| which(j)) {
            j.flags.cancel.store(true, Ordering::Relaxed);
        }
        self.jobs.retain(|j| !j.flags.cancel.load(Ordering::Relaxed));
        self.held.extend(self.rx.try_iter());
        self.held.retain(|m| !m.flags.cancel.load(Ordering::Relaxed));
    }

    /// The selection is now `wanted`: drop the jobs that only load, and let
    /// those making another game's state build nothing.
    pub fn select(&mut self, wanted: Option<&str>) {
        for j in &self.jobs {
            j.flags.unwanted.store(wanted != Some(&j.set), Ordering::Relaxed);
        }
        self.drop_jobs(|j| !j.making);
    }

    /// Stop everything (the launcher closed).
    pub fn cancel_all(&mut self) {
        self.drop_jobs(|_| true);
        self.held.clear();
    }

    /// How far making `set`'s state has got (0..1), if it's being made.
    pub fn progress(&self, set: &str) -> Option<f32> {
        let j = self.jobs.iter().find(|j| j.set == set && j.making)?;
        Some(j.frames.load(Ordering::Relaxed) as f32 / j.total.max(1) as f32)
    }

    /// Whether anything is on the way for `set`.
    pub fn pending(&self, set: &str) -> bool {
        self.jobs.iter().any(|j| j.set == set)
    }

    /// Jobs finished since the last call.
    pub fn poll(&mut self) -> Vec<Event> {
        self.held.extend(self.rx.try_iter());
        let mut out = Vec::new();
        for m in std::mem::take(&mut self.held) {
            self.jobs.retain(|j| !Arc::ptr_eq(&j.flags.cancel, &m.flags.cancel));
            out.extend(m.event);
        }
        out
    }
}

/// One job, on its own thread: the chips and the state, then the machine.
/// Each step is left out once it isn't wanted.
fn run(
    game: &'static romset::Game,
    rom: &Path,
    setup: Setup,
    path: &Path,
    flags: &Flags,
    frames: &AtomicU64,
    slot: &Slot,
) -> Option<Event> {
    let start = Instant::now();
    // (Before the read: a file replaced while it runs is not the one read.)
    let stamp = files(rom, game.id);
    let (roms, state, made) = match prepare(game, rom, setup.geo, setup.interp, path, &flags.cancel, frames) {
        Ok(prepared) => prepared,
        Err(e) => return Some(Event::Failed(game.id.to_string(), e)),
    };
    let unbuilt = || made.then(|| Event::Made(game.id, start.elapsed()));
    let Some(taken) = slot.take(|| flags.gone()) else { return unbuilt() };
    let t = Instant::now();
    let mut machine = model2::Machine::new(&roms);
    if setup.interp {
        machine.disable_native();
    }
    machine.bus.geo.set_mode(setup.geo);
    // Previews are kept light (the launcher's menus stay quick): no smooth
    // motion, run-ahead or picture enhancements.
    machine.bus.geo.set_smooth(false);
    machine.bus.geo.set_keep_last(true);
    let built = t.elapsed();
    if flags.gone() {
        return unbuilt();
    }
    let sound = match model2::load_session_parts(&mut machine, &state) {
        Ok(sound) => sound,
        Err(e) => {
            // Made by another version, say: make it again.
            let _ = std::fs::remove_file(path);
            return made.then(|| Event::Failed(game.id.to_string(), e));
        }
    };
    // Made when the game's attract frame was another one: make it again.
    if !made && machine.frames != game.attract_frame {
        let _ = std::fs::remove_file(path);
        return None;
    }
    let live = setup.sound.then(|| {
        let mut live = model2::audio::Live::new(&roms);
        model2::audio::load_state(&mut live, &sound).ok().map(|()| live)
    });
    let loaded = t.elapsed() - built;
    // (Never `None`: no JIT was enabled.)
    let machine = model2::Built::new(machine)?;
    Some(Event::Ready(Box::new(Ready {
        set: game.id,
        chips: Chips::Model2(roms),
        rom: rom.to_path_buf(),
        stamp,
        built: Built::Model2 { game, machine, live: live.flatten().map(Box::new), geo: setup.geo },
        made,
        took: start.elapsed(),
        building: built,
        loaded,
        _slot: taken,
    })))
}

/// [`run`] for a Model 3 set (`m3::preview`), by the same steps: the chips
/// and the state, the slot, then its session made ready.
#[allow(clippy::too_many_arguments)]
fn run_model3(
    set: &'static str,
    args: crate::m3::Args,
    attract: u64,
    rom: &Path,
    path: &Path,
    flags: &Flags,
    frames: &AtomicU64,
    slot: &Slot,
) -> Option<Event> {
    let start = Instant::now();
    let stamp = files(rom, set);
    let (roms, state, made) = match crate::m3::preview::prepare(&args, path, attract, &flags.cancel, frames) {
        Ok(prepared) => prepared,
        Err(e) => return Some(Event::Failed(set.to_string(), e)),
    };
    let unbuilt = || made.then(|| Event::Made(set, start.elapsed()));
    let Some(taken) = slot.take(|| flags.gone()) else { return unbuilt() };
    if flags.gone() {
        return unbuilt();
    }
    let (p, building, loaded) = match crate::m3::preview::build(args, roms.clone(), &state) {
        Ok(built) => built,
        Err(e) => {
            // Made by another version, say: make it again.
            let _ = std::fs::remove_file(path);
            return made.then(|| Event::Failed(set.to_string(), e));
        }
    };
    Some(Event::Ready(Box::new(Ready {
        set,
        chips: Chips::Model3(roms),
        rom: rom.to_path_buf(),
        stamp,
        built: Built::Model3(Box::new(p)),
        made,
        took: start.elapsed(),
        building,
        loaded,
        _slot: taken,
    })))
}

/// Make the allocator give a preview's memory back when it is dropped. A
/// preview takes and frees hundreds of megabytes, and glibc keeps much of
/// it: once a big block has been freed it raises the size it maps on its own,
/// and browsing the launcher grew without end. Fixed, blocks this big (chip
/// data) are mapped and returned whole, while smaller ones, such as a frame's,
/// stay in the heap. Call once, at start, before other threads.
pub fn keep_memory_down() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: sets two of the allocator's sizes; no memory is touched.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 8 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 16 << 20);
    }
}

/// Hand the allocator's free pages back to the system, before the next
/// preview is loaded (the last one has been dropped by then): what
/// [`keep_memory_down`] leaves in the heap. A few milliseconds, off the main
/// thread.
fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: no arguments but the slack to keep; it frees nothing in use.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Load the chips, and the cached state or make it. Returns them and
/// whether the state was made.
fn prepare(
    game: &'static romset::Game,
    rom: &Path,
    geo: model2::geo::GeoMode,
    interp: bool,
    path: &Path,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<(romset::RomSet, Vec<u8>, bool), String> {
    let roms = romset::RomSet::load(game, rom, false).map_err(|e| e.to_string())?;
    if let Ok(state) = std::fs::read(path) {
        return Ok((roms, state, false));
    }
    let state = make_state(&roms, geo, interp, cancel, frames)?;
    // Written whole (`saves::write_whole`): a half-written cache never loads.
    if let Err(e) = crate::saves::write_whole(path, &state) {
        eprintln!("preview: can't keep {}: {e}", path.display());
    }
    Ok((roms, state, true))
}

/// Run the game from power-on to its attract frame, with its sound boards
/// (on a thread of their own, as in play), and save it.
fn make_state(
    roms: &romset::RomSet,
    geo: model2::geo::GeoMode,
    interp: bool,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<Vec<u8>, String> {
    let mut m = model2::Machine::new(roms);
    if interp {
        m.disable_native();
    }
    m.bus.geo.set_mode(geo);
    let (link, boards) = mpsc::channel::<(Vec<(u64, bool, u8)>, u64)>();
    let mut live = model2::audio::Live::new(roms);
    let sound = std::thread::Builder::new()
        .name("preview sound".into())
        .spawn(move || {
            let mut pcm = Vec::new();
            while let Ok((bytes, until)) = boards.recv() {
                pcm.clear();
                live.feed(&bytes, until, &mut pcm);
            }
            state::to_bytes(&live)
        })
        .map_err(|e| e.to_string())?;
    let target = roms.game.attract_frame;
    while m.frames < target {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        m.run_slice(u64::MAX).map_err(|e| format!("stopped at frame {}: {e:?}", m.frames))?;
        let _ = link.send((std::mem::take(&mut m.bus.uart_log), m.bus.now));
        frames.store(m.frames, Ordering::Relaxed);
    }
    drop(link);
    let live = sound.join().map_err(|_| "the sound boards stopped".to_string())?;
    Ok(model2::save_session_parts(&mut m, Some(live)))
}
/// The games whose preview failed: why, and their files as they were then,
/// so that one that has been repaired is tried again.
#[derive(Default)]
pub struct Failed(std::collections::HashMap<String, (String, Files, Instant)>);

/// How often a failed game's files are looked at again (it is asked about at
/// every redraw).
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// The size and time of each file `set` may be loaded from: its own, its
/// title's and (a Model 3 set's) those it borrows chips from, as archives or
/// a folder, in the ROM folder or its `model3/`.
pub type Files = Vec<Option<(u64, std::time::SystemTime)>>;

pub fn files(rom: &std::path::Path, set: &str) -> Files {
    let borrows = romset::catalogue::model3(set).map_or(&[][..], |e| e.borrows);
    let ids = [set, romset::catalogue::title_of(set)].into_iter().chain(borrows.iter().copied());
    let folders = [rom.to_path_buf(), rom.join("model3")];
    ids.flat_map(|id| [format!("{id}.zip"), format!("{id}.7z"), id.to_string()])
        .flat_map(|name| folders.iter().map(move |f| f.join(&name)))
        .map(|file| std::fs::metadata(file).ok().and_then(|m| Some((m.len(), m.modified().ok()?))))
        .collect()
}

impl Failed {
    pub fn insert(&mut self, set: &str, why: String, rom: &std::path::Path) {
        self.0.insert(set.to_string(), (why, files(rom, set), Instant::now()));
    }

    pub fn why(&self, set: &str) -> Option<&str> {
        self.0.get(set).map(|f| f.0.as_str())
    }

    /// Whether `set` still can't be previewed: forgotten once its files in
    /// `rom` are not what they were.
    pub fn still(&mut self, set: &str, rom: &std::path::Path) -> bool {
        self.still_at(set, rom, Instant::now())
    }

    fn still_at(&mut self, set: &str, rom: &std::path::Path, now: Instant) -> bool {
        let Some(f) = self.0.get_mut(set) else { return false };
        if now.saturating_duration_since(f.2) < LOOK_AGAIN {
            return true;
        }
        f.2 = now;
        if f.1 != files(rom, set) {
            self.0.remove(set);
        }
        self.0.contains_key(set)
    }

    pub fn remove(&mut self, set: &str) {
        self.0.remove(set);
    }

    /// (A rescan: everything gets another try.)
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod failed_tests {
    use super::*;

    #[test]
    fn a_repaired_file_gets_another_try() {
        let rom = std::env::temp_dir().join(format!("remodel-failed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&rom);
        std::fs::create_dir_all(&rom).unwrap();
        std::fs::write(rom.join("stcc.zip"), b"junk").unwrap();
        let mut failed = Failed::default();
        failed.insert("stcc", "not a zip archive".into(), &rom);
        let later = Instant::now() + 2 * LOOK_AGAIN;
        assert!(failed.still_at("stcc", &rom, later));
        std::fs::write(rom.join("stcc.zip"), b"another file").unwrap();
        // Asked again at once, the files are not read.
        assert!(failed.still_at("stcc", &rom, later));
        let later = later + 2 * LOOK_AGAIN;
        assert!(!failed.still_at("stcc", &rom, later) && failed.why("stcc").is_none());
        // A variant's title's file counts too.
        failed.insert("stcca", "chips missing".into(), &rom);
        std::fs::remove_file(rom.join("stcc.zip")).unwrap();
        assert!(!failed.still_at("stcca", &rom, later + 2 * LOOK_AGAIN));
        failed.insert("stcc", "why".into(), &rom);
        failed.clear();
        assert!(!failed.still("stcc", &rom));
        std::fs::remove_dir_all(&rom).unwrap();
    }
}

#[cfg(test)]
mod job_tests {
    use super::*;

    #[test]
    fn one_built_machine_at_a_time_and_a_waiter_gives_up() {
        let slot = Slot::default();
        let first = slot.take(|| false).unwrap();
        let waiting = std::sync::atomic::AtomicU32::new(0);
        assert!(slot.take(|| waiting.fetch_add(1, Ordering::Relaxed) == 3).is_none(), "taken");
        drop(first);
        assert!(slot.take(|| false).is_some(), "free again");
    }

    #[test]
    fn what_was_cancelled_never_arrives() {
        let mut p = Previews::default();
        let job = |set: &str, making| Running {
            set: set.to_string(),
            flags: Flags::default(),
            making,
            frames: Default::default(),
            total: 1,
        };
        p.jobs = vec![job("a", false), job("b", true)];
        for j in &p.jobs {
            let event = Some(Event::Failed(j.set.clone(), "x".into()));
            p.tx.send(Message { flags: j.flags.clone(), event }).unwrap();
        }
        // Moving on: the loading job's result goes, the maker is kept.
        p.select(Some("c"));
        assert!(!p.pending("a") && p.pending("b"));
        assert!(p.jobs[0].flags.gone() && !p.jobs[0].flags.cancel.load(Ordering::Relaxed));
        p.select(Some("b"));
        assert!(!p.jobs[0].flags.gone(), "wanted again");
        assert!(matches!(&p.poll()[..], [Event::Failed(set, _)] if set == "b"));
        p.jobs = vec![job("a", true)];
        p.tx.send(Message { flags: p.jobs[0].flags.clone(), event: None }).unwrap();
        p.cancel_all();
        assert!(p.poll().is_empty() && !p.pending("a"));
    }

    /// A real game, if its ROM is here: the machine arrives built and at its
    /// attract frame, and Play pressed on the way leaves nothing behind.
    #[test]
    fn a_job_hands_over_a_machine_at_the_attract_frame() {
        let rom = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom"));
        let game = romset::games::find("daytona").unwrap();
        if !rom.join("daytona.zip").is_file() {
            return eprintln!("no rom/daytona.zip: skipped");
        }
        let dir = std::env::temp_dir().join(format!("remodel-preview-{}", std::process::id()));
        let path = dir.join("state.save");
        let setup = Setup { geo: model2::geo::GeoMode::Native, interp: false, sound: true };
        let slot = Slot::default();
        // (A short way in, so that the test is quick.)
        let roms = romset::RomSet::load(game, rom, false).unwrap();
        let mut machine = model2::Machine::new(&roms);
        for _ in 0..3 {
            machine.run_slice(u64::MAX).unwrap();
        }
        let frames = machine.frames;
        let live = model2::audio::Live::new(&roms);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, model2::save_session_parts(&mut machine, Some(state::to_bytes(&live)))).unwrap();
        let counted = AtomicU64::new(0);
        // One of another frame than the game's is not shown, and goes.
        let kept = std::fs::read(&path).unwrap();
        assert!(run(game, rom, setup, &path, &Flags::default(), &counted, &slot).is_none() && !path.exists());
        std::fs::write(&path, kept).unwrap();
        let game: &'static romset::Game = Box::leak(Box::new(romset::Game { attract_frame: frames, ..game.clone() }));
        let event = run(game, rom, setup, &path, &Flags::default(), &counted, &slot);
        let Some(Event::Ready(r)) = event else { panic!("no machine") };
        let Built::Model2 { machine, live, .. } = r.built else { panic!("a Model 2 machine") };
        assert_eq!((live.is_some(), r.made, r.set), (true, false, "daytona"));
        assert!(matches!(r.chips, Chips::Model2(_)));
        assert!(slot.take(|| true).is_none() && slot.0.load(Ordering::Relaxed), "held with the machine");
        assert_eq!(machine.take().frames, frames);
        drop(r._slot);
        assert!(!slot.0.load(Ordering::Relaxed));
        // Cancelled: nothing is built.
        let gone = Flags::default();
        gone.cancel.store(true, Ordering::Relaxed);
        assert!(run(game, rom, setup, &path, &gone, &counted, &slot).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The same for a Model 3 set, by the same steps: its session made
    /// ready at the attract state, held in the slot, with its chips; Play
    /// pressed on the way leaves nothing behind; a state that will not load
    /// is dropped from the cache so the next visit makes it again.
    #[test]
    fn a_model3_job_hands_over_a_session_at_the_attract_frame() {
        let rom = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom"));
        let set = "vf3a";
        if model3::rom::find(rom, set).is_none() {
            return eprintln!("no {set} in rom/: skipped");
        }
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-preview-{}", std::process::id()));
        let path = dir.join("preview.save");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let args = || {
            let mut a = crate::args::model3_line(vec![set.into(), "--rom".into(), rom.display().to_string()]).unwrap();
            (a.kept, a.home, a.preview, a.sound) = (None, Some(dir.clone()), true, false);
            a
        };
        // (A short way in: a few frames, made by the job itself.)
        let (slot, counted) = (Slot::default(), AtomicU64::new(0));
        let event = run_model3(set, args(), 3, rom, &path, &Flags::default(), &counted, &slot);
        let Some(Event::Ready(r)) = event else { panic!("no session") };
        assert!(r.made && path.is_file(), "made and kept");
        assert_eq!(counted.load(Ordering::Relaxed), 3);
        let Built::Model3(p) = &r.built else { panic!("a Model 3 session") };
        assert_eq!(p.set(), set);
        assert!(matches!(r.chips, Chips::Model3(_)));
        assert!(slot.take(|| true).is_none(), "held with the session");
        drop(r);
        // From the cache now, at its frame.
        let Some(Event::Ready(r)) = run_model3(set, args(), 3, rom, &path, &Flags::default(), &counted, &slot) else {
            panic!("no session from the cache")
        };
        assert!(!r.made);
        let Built::Model3(p) = r.built else { panic!("a Model 3 session") };
        assert_eq!(p.frames(), 3);
        drop((p, r._slot));
        // Cancelled: nothing is built.
        let gone = Flags::default();
        gone.cancel.store(true, Ordering::Relaxed);
        assert!(run_model3(set, args(), 3, rom, &path, &gone, &counted, &slot).is_none());
        // A cache that will not load goes, and is made again next time.
        std::fs::write(&path, b"not a state").unwrap();
        assert!(run_model3(set, args(), 3, rom, &path, &Flags::default(), &counted, &slot).is_none());
        assert!(!path.exists(), "dropped");
        // Nothing of the player's was written: only the preview's state.
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(files.is_empty(), "{files:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Each board's state is kept in the set's own folder of the data dir:
    /// a Model 2 game's by geometrizer, a Model 3 set's once.
    #[test]
    fn each_boards_cache_is_in_the_sets_folder() {
        let data = crate::settings::data_dir();
        let daytona = romset::catalogue::find("daytona").unwrap();
        assert_eq!(cache_path(&daytona, model2::geo::GeoMode::Chip), data.join("daytona/preview-chip.save"));
        assert_eq!(cache_path(&daytona, model2::geo::GeoMode::Native), data.join("daytona/preview-native.save"));
        let scud = romset::catalogue::find("scudplus").unwrap();
        let path = cache_path(&scud, model2::geo::GeoMode::Chip);
        assert_eq!(path, data.join(crate::library::home(&scud)).join("preview.save"));
        assert_eq!(path, cache_path(&scud, model2::geo::GeoMode::Native));
    }

    /// A Model 3 set's files are looked at where its zips are (`model3/`),
    /// and those of the sets it borrows from too: replacing one is a change.
    #[test]
    fn a_model3_sets_files_are_its_own_and_its_borrows() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("model3")).unwrap();
        std::fs::write(dir.join("model3/scudplus.zip"), "one").unwrap();
        let before = files(&dir, "scudplus");
        std::fs::write(dir.join("model3/scud.zip"), "the borrowed chips").unwrap();
        assert_ne!(files(&dir, "scudplus"), before);
        let before = files(&dir, "scudplus");
        std::fs::write(dir.join("model3/scudplus.zip"), "another").unwrap();
        assert_ne!(files(&dir, "scudplus"), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
