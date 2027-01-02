//! What the menu shows of a save slot besides the state itself: when it was
//! saved and by which reModel, and its thumbnail, a small PNG kept beside
//! the state (`quick.save` has `quick.png`, `slot1.save` `slot1.png`). The
//! state file's format and hash don't change; a state without a thumbnail
//! (saved by an older reModel) just shows a placeholder.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// `set`'s save state folder.
pub fn dir(set: &str) -> PathBuf {
    crate::settings::data_dir().join(set).join("saves")
}

/// Where a game's resume state goes: written on leaving it, offered by the
/// launcher as Continue.
pub fn resume_file(set: &str) -> PathBuf {
    resume_in(&dir(set))
}

/// Where the state a fresh run's end replaced is kept, one deep.
pub fn before_file(set: &str) -> PathBuf {
    before_in(&dir(set))
}

/// The state before in the save state folder `saves`, either board's.
pub fn before_in(saves: &Path) -> PathBuf {
    saves.join("before.save")
}

/// A place under this many frames of game (about five minutes) is a short
/// one.
const SHORT: u64 = 5 * 60 * 575 / 10;

/// Beside a resume state: how many frames of game it had got to. The backup
/// stays one state; this is its note, as the picture is.
fn played_path(save: &Path) -> PathBuf {
    save.with_extension("played")
}

/// Whether `save` is known to be a short place (one with no note is not).
fn short(save: &Path) -> bool {
    let frames = std::fs::read_to_string(played_path(save)).ok().and_then(|s| s.trim().parse::<u64>().ok());
    frames.is_some_and(|f| f < SHORT)
}

/// Write `data` to the resume state `resume`, `frames` of game in. With
/// `keep` (the run started from power-on), the state that was there is kept
/// beside it as `before.save`, so a new run doesn't lose the place an earlier
/// one had got to; but a short place never takes a longer one's.
pub fn replace_resume(resume: &Path, data: &[u8], keep: bool, frames: u64) -> std::io::Result<()> {
    let before = resume.with_file_name("before.save");
    // The new state is on the disk before anything is moved: a full disk
    // costs neither place.
    let part = resume.with_extension("part");
    if let Err(e) = std::fs::write(&part, data) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if keep && resume.exists() && !(short(resume) && before.exists() && !short(&before)) {
        std::fs::rename(resume, &before)?;
        // (Its picture and note go with it; an older one's don't stay.)
        for beside in [thumb_path, played_path] {
            let _ = std::fs::remove_file(beside(&before));
            let _ = std::fs::rename(beside(resume), beside(&before));
        }
    }
    if let Err(e) = std::fs::rename(&part, resume) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // (Without the note it counts as a long one: kept rather than lost.)
    let note = played_path(resume);
    if std::fs::write(&note, frames.to_string()).is_err() {
        let _ = std::fs::remove_file(&note);
    }
    Ok(())
}

/// The state of save slot `slot` (0 is the quick save).
pub fn slot_file(set: &str, slot: u8) -> PathBuf {
    slot_in(&dir(set), slot)
}

/// The resume state in the save state folder `saves`: both boards' name
/// for it (a Model 3 set's folder is its home's `saves/`, `m3::home_of`).
pub fn resume_in(saves: &Path) -> PathBuf {
    saves.join("resume.save")
}

/// Save slot `slot`'s state (0 is the quick save) in the save state
/// folder `saves`, on both boards: `quick.save`, `slot1.save`, ...
pub fn slot_in(saves: &Path, slot: u8) -> PathBuf {
    saves.join(if slot == 0 { "quick.save".to_string() } else { format!("slot{slot}.save") })
}

/// Write `bytes` to `path` whole or not at all, its folder made if need
/// be: to `PATH.part` beside it first, then renamed over it, so a crash or
/// a full disk never leaves half a file and a reader never sees one. Every
/// file the player keeps goes through this, on both boards: save states,
/// resume states, thumbnails, what the cabinet keeps (EEPROM, settings,
/// backup memory, a Model 3 set's `.kept`) and the settings files.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// What a slot is called in the corner's notices, on both boards: "Saved:
/// quick save", "Saved: slot 2", "Loaded: quick save", "Loaded: slot 2".
pub fn slot_said(slot: u8, saved: bool) -> String {
    match (slot, saved) {
        (0, true) => "Saved: quick save".into(),
        (0, false) => "Loaded: quick save".into(),
        (n, true) => format!("Saved: slot {n}"),
        (n, false) => format!("Loaded: slot {n}"),
    }
}

/// What a load says in the corner: `done`, and that cheats are on if the
/// state was made with some on.
pub fn loaded_said(done: impl Into<String>, marked: bool) -> String {
    let done = done.into();
    if marked {
        format!("{done}, cheats on")
    } else {
        done
    }
}

/// A load of slot `slot` that has no state.
pub fn empty_said(slot: u8) -> &'static str {
    if slot == 0 {
        "No quick save yet"
    } else {
        "That slot is empty"
    }
}

/// Reset game done.
pub const GAME_RESET: &str = "Game reset";

/// Factory settings done (More), on both boards.
pub const FACTORY_RESTORED: &str = "Factory settings restored";

/// A save whose file can't be read or loaded (its reason is in the log), and
/// a game that stopped by itself, on both boards.
pub const UNREADABLE: &str = "That save can't be read. The log has the details.";
pub const GAME_STOPPED: &str = "The game stopped and can't go on. The log has the details.";

/// What a network game refuses, on both boards: a save or a load (the
/// others' machines would not follow), Reset game and Factory settings
/// (one machine can't restart the session).
pub const NET_SAVES: &str = "Save states are off in a network game";
pub const NET_RESET: &str = "A network game can't be reset from one machine";
pub const NET_FACTORY: &str = "Factory settings aren't available in a network game";

/// A link session's combined state hash, as both boards' players say it
/// at a save, a load and the end of a run: `remodel link-run`'s.
pub fn link_hash_line(hash: u64, frame: u64, what: &str) -> String {
    format!("link          combined state hash {hash:016x} at frame {frame} ({what})")
}

/// A thumbnail's size in pixels: the game's 4:3 frame, twice the size the
/// slots page shows it at.
pub const THUMB_SIZE: (u32, u32) = (224, 168);

/// A slot that has been saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotInfo {
    /// When the state file was written.
    pub time: SystemTime,
    /// The reModel that wrote it, if the file says.
    pub made_by: Option<String>,
    /// This build can load it (the file's format isn't newer than its own).
    pub loads: bool,
    /// Its thumbnail, if there is one, and when that was written.
    pub thumb: Option<(PathBuf, SystemTime)>,
    /// The cheats that were on when it was saved, by their labels (the
    /// poke table's name where the table has no such cheat any more).
    pub cheats: Vec<String>,
}

/// Where the thumbnail of the state at `save` is.
pub fn thumb_path(save: &Path) -> PathBuf {
    save.with_extension("png")
}

/// The slot at `save`, if it's saved: its file's time and header (the first
/// bytes only; the state isn't read). Either board's: a Model 3 state's
/// header says who made it and whether this build loads it too
/// (`model3::save::info`), and the cheats it was made with, by the set's
/// Model 3 poke table (`romset::pokes::m3_cheats`).
pub fn read_info(save: &Path) -> Option<SlotInfo> {
    let time = std::fs::metadata(save).and_then(|m| m.modified()).ok()?;
    let mut head = Vec::new();
    std::fs::File::open(save).ok()?.take(512).read_to_end(&mut head).ok()?;
    let thumb = thumb_path(save);
    let thumb = std::fs::metadata(&thumb).and_then(|m| m.modified()).ok().map(|t| (thumb, t));
    if let Some(m3) = model3::save::info(&head) {
        let table = m3.set.as_deref().map(romset::pokes::m3_cheats).unwrap_or_default();
        let cheats = labels(m3.cheats, &table);
        return Some(SlotInfo { time, made_by: m3.made_by, loads: m3.loads, thumb, cheats });
    }
    let info = model2::save_info(&head);
    Some(SlotInfo {
        time,
        made_by: info.as_ref().and_then(|i| i.made_by.clone()),
        loads: info.as_ref().is_some_and(|i| i.loads),
        thumb,
        cheats: info.map_or_else(Vec::new, |i| {
            let game = i.game.as_deref().and_then(|g| romset::games::find(g).ok());
            let table = game.map(romset::pokes::cheats).unwrap_or_default();
            labels(i.cheats, &table)
        }),
    })
}

/// Cheats by the poke table's names, as their labels (the name where the
/// table has no such cheat any more).
fn labels(names: Vec<String>, table: &[romset::pokes::Poke]) -> Vec<String> {
    names.into_iter().map(|n| table.iter().find(|p| p.name == n).and_then(|p| p.cheat.clone()).unwrap_or(n)).collect()
}

/// Write the thumbnail `rgba` (`w` x `h`, alpha ignored) to `path` on its
/// own thread: encoding it isn't the game's business. Written whole
/// ([`write_whole`]).
pub fn write_thumb(path: PathBuf, w: u32, h: u32, rgba: Vec<u8>) {
    let spawned =
        std::thread::Builder::new().name("thumbnail".into()).spawn(move || write_thumb_now(&path, w, h, &rgba));
    if let Err(e) = spawned {
        eprintln!("can't start the thumbnail thread: {e}");
    }
}

/// [`write_thumb`] on this thread: for the one written as the player quits.
pub fn write_thumb_now(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let png = png::encode_rgb(w as usize, h as usize, &rgb);
    if let Err(e) = write_whole(path, &png) {
        eprintln!("{}: can't keep the thumbnail: {e}", path.display());
    }
}

/// A thumbnail's PNG as `[w, h]` and RGBA, if it reads.
pub fn read_thumb(path: &Path) -> Option<([usize; 2], Vec<u8>)> {
    let img = png::decode(&std::fs::read(path).ok()?).ok()?;
    (img.width > 0 && img.height > 0 && img.rgba.len() == img.width * img.height * 4)
        .then_some(([img.width, img.height], img.rgba))
}

/// A date and time as the local clock shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Days since 1970-01-01 of the local date.
    pub days: i64,
    pub minute: u32,
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
#[cfg(any(unix, test))]
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) as i64 + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date (year, month 1 to 12, day) of `days` since 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The local clock at `t` (UTC where the platform's zone isn't known).
pub fn local(t: SystemTime) -> Clock {
    let secs = match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    #[cfg(unix)]
    {
        // SAFETY: localtime_r fills the `tm` it is given from a valid time_t.
        let tm = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            let t: libc::time_t = secs as libc::time_t;
            if !libc::localtime_r(&t, &mut tm).is_null() {
                Some(tm)
            } else {
                None
            }
        };
        if let Some(tm) = tm {
            let days = days_from_civil(i64::from(tm.tm_year) + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32);
            return Clock { days, minute: (tm.tm_hour * 60 + tm.tm_min) as u32 };
        }
    }
    Clock { days: secs.div_euclid(86_400), minute: (secs.rem_euclid(86_400) / 60) as u32 }
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "Today 14:32", "Yesterday 21:08", "3 Nov 19:44" (with the year when it
/// isn't this one's).
pub fn describe(at: Clock, now: Clock) -> String {
    let time = format!("{:02}:{:02}", at.minute / 60, at.minute % 60);
    match now.days - at.days {
        0 => format!("Today {time}"),
        1 => format!("Yesterday {time}"),
        _ => {
            let (y, m, d) = civil_from_days(at.days);
            let year = civil_from_days(now.days).0;
            let y = if y == year { String::new() } else { format!(" {y}") };
            format!("{d} {}{y} {time}", MONTHS[m as usize - 1])
        }
    }
}

/// How long ago, roughly.
pub fn age(since: Duration) -> String {
    let s = since.as_secs();
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}

/// The day and time alone, where the age is said beside it.
pub fn day_and_time(t: SystemTime) -> String {
    describe(local(t), local(SystemTime::now()))
}

/// The slot's "when" line: the date and the age.
pub fn when(t: SystemTime) -> String {
    format!("{} · {}", describe(local(t), local(SystemTime::now())), age(t.elapsed().unwrap_or_default()))
}

/// The slot's "when" line with the cheats its state was made with on:
/// "Today 08:42 · Time never runs out".
pub fn when_line(info: &SlotInfo) -> String {
    let when = when(info.time);
    if info.cheats.is_empty() {
        when
    } else {
        format!("{when} · {}", info.cheats.join(", "))
    }
}

/// The slot's meta line: who saved it, and whether this build loads it.
/// Why the save can't be loaded, if it can't, in a line of its own.
pub fn cannot_load(info: &SlotInfo) -> Option<&'static str> {
    (!info.loads).then_some(match info.made_by {
        Some(_) => "Can't load: needs a newer reModel.",
        None => "Can't load: not a save it can read.",
    })
}

/// Why the save at `path` would not load, if it was asked for.
pub fn cannot_load_at(path: &Path) -> Option<&'static str> {
    match read_info(path) {
        _ if !path.exists() => Some("That save is no longer there."),
        Some(info) => cannot_load(&info),
        None => Some("That save can't be read."),
    }
}

/// The file in `dir` that `from` loads.
pub fn place_file(dir: &Path, from: crate::library::Start) -> PathBuf {
    use crate::library::Start;
    dir.join(match from {
        Start::Slot(0) => "quick.save".to_string(),
        Start::Slot(n) => format!("slot{n}.save"),
        _ => "resume.save".to_string(),
    })
}

/// The latest state saved in `dir`, the one Continue goes back to.
pub fn place(dir: &Path) -> Option<crate::library::Place> {
    let (from, at) = crate::library::latest(&crate::library::saved_in(dir))?;
    let why_not = read_info(&place_file(dir, from)).as_ref().and_then(cannot_load);
    Some(crate::library::Place { from, at, why_not })
}

pub fn meta(info: &SlotInfo) -> String {
    // (A file that says nothing of itself is no save, not an old one.)
    if !info.loads && info.made_by.is_none() {
        return "Not a reModel save".into();
    }
    let by = info
        .made_by
        .as_deref()
        .map_or("an older reModel".to_string(), |v| format!("reModel {}", v.trim_start_matches('v')));
    format!("{by} · {}", if info.loads { "loads in this version" } else { "needs a newer reModel" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both boards' players say the same of a save or a load.
    #[test]
    fn the_notices_name_the_slot() {
        assert_eq!(slot_said(0, true), "Saved: quick save");
        assert_eq!(slot_said(0, false), "Loaded: quick save");
        assert_eq!(slot_said(3, true), "Saved: slot 3");
        assert_eq!(loaded_said(slot_said(2, false), true), "Loaded: slot 2, cheats on");
        assert_eq!(loaded_said("Continued", false), "Continued");
    }

    #[test]
    fn a_save_that_is_gone_or_broken_is_not_started_from() {
        let dir = std::env::temp_dir().join(format!("remodel-gone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("resume.save");
        assert_eq!(cannot_load_at(&path), Some("That save is no longer there."));
        std::fs::write(&path, b"state").unwrap();
        assert!(cannot_load_at(&path).is_some_and(|why| why.starts_with("Can't load")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_state_that_cannot_be_written_moves_neither_place() {
        let dir = std::env::temp_dir().join(format!("remodel-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("resume.part")).unwrap();
        let (resume, before) = (dir.join("resume.save"), dir.join("before.save"));
        std::fs::write(&resume, "newer place").unwrap();
        std::fs::write(&before, "older place").unwrap();
        assert!(replace_resume(&resume, b"new", true, SHORT).is_err());
        assert_eq!(std::fs::read(&resume).unwrap(), b"newer place");
        assert_eq!(std::fs::read(&before).unwrap(), b"older place");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fresh_run_s_end_keeps_the_state_it_replaces_once() {
        let dir = std::env::temp_dir().join(format!("remodel-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (resume, before) = (dir.join("resume.save"), dir.join("before.save"));
        let read = |p: &Path| std::fs::read(p).ok();
        // Nothing there yet: nothing to keep.
        replace_resume(&resume, b"long run", true, SHORT).unwrap();
        assert_eq!((read(&resume), read(&before)), (Some(b"long run".to_vec()), None));
        std::fs::write(thumb_path(&resume), b"picture").unwrap();
        replace_resume(&resume, b"short run", true, 100).unwrap();
        assert_eq!((read(&resume), read(&before)), (Some(b"short run".to_vec()), Some(b"long run".to_vec())));
        assert_eq!(read(&thumb_path(&before)), Some(b"picture".to_vec()));
        // Another short run: the long one stays.
        replace_resume(&resume, b"short again", true, 100).unwrap();
        assert_eq!((read(&resume), read(&before)), (Some(b"short again".to_vec()), Some(b"long run".to_vec())));
        // A run that went on from a save leaves the backup alone.
        replace_resume(&resume, b"went on", false, SHORT).unwrap();
        assert_eq!((read(&resume), read(&before)), (Some(b"went on".to_vec()), Some(b"long run".to_vec())));
        // A later long place takes the backup's when it is replaced.
        replace_resume(&resume, b"new", true, 100).unwrap();
        assert_eq!((read(&resume), read(&before)), (Some(b"new".to_vec()), Some(b"went on".to_vec())));
        // A state with no note (an older reModel's) is not taken for short.
        std::fs::remove_file(played_path(&before)).unwrap();
        replace_resume(&resume, b"newer", true, 100).unwrap();
        assert_eq!(read(&before), Some(b"went on".to_vec()));
        // Between short places the latest is kept.
        std::fs::write(played_path(&before), "100").unwrap();
        replace_resume(&resume, b"newest", true, 100).unwrap();
        assert_eq!(read(&before), Some(b"newer".to_vec()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn civil_dates_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        let d = days_from_civil(2026, 11, 3);
        assert_eq!(civil_from_days(d), (2026, 11, 3));
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(days_from_civil(2000, 3, 1) - days_from_civil(2000, 2, 28), 2, "2000 was a leap year");
    }

    #[test]
    fn dates_read_by_how_far_back() {
        let now = Clock { days: days_from_civil(2026, 11, 16), minute: 15 * 60 };
        let at = |days_back: i64, minute: u32| Clock { days: now.days - days_back, minute };
        assert_eq!(describe(at(0, 14 * 60 + 32), now), "Today 14:32");
        assert_eq!(describe(at(1, 21 * 60 + 8), now), "Yesterday 21:08");
        assert_eq!(describe(at(13, 19 * 60 + 44), now), "3 Nov 19:44");
        assert_eq!(describe(at(400, 9), now), "12 Oct 2025 00:09");
    }

    #[test]
    fn ages_and_meta_lines() {
        assert_eq!(age(Duration::from_secs(30)), "just now");
        assert_eq!(age(Duration::from_secs(12 * 60)), "12 min ago");
        assert_eq!(age(Duration::from_secs(5 * 3600)), "5 h ago");
        assert_eq!(age(Duration::from_secs(3 * 86400)), "3 days ago");
        let mut info = SlotInfo {
            time: SystemTime::now(),
            made_by: Some("v0.9.0".into()),
            loads: true,
            thumb: None,
            cheats: Vec::new(),
        };
        assert_eq!(meta(&info), "reModel 0.9.0 · loads in this version");
        assert_eq!(when_line(&info), when(info.time));
        info.cheats = vec!["Time never runs out".into(), "Free continues".into()];
        assert!(when_line(&info).ends_with(" · Time never runs out, Free continues"));
        info.loads = false;
        info.made_by = None;
        assert_eq!(meta(&info), "Not a reModel save");
    }

    /// A Model 3 state's slot reads as a Model 2 one's: when, by whom, and
    /// whether this build loads it (the committed golden state, and one
    /// of a machine format no build has).
    #[test]
    fn a_model3_states_slot_reads_too() {
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../model3/golden")
            .join(format!("state-{}.save", model3::save::MACHINE));
        let info = read_info(&golden).expect("the golden state reads");
        assert!(info.loads && info.cheats.is_empty() && info.made_by.is_some(), "{info:?}");
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("saves-m3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let newer = dir.join("slot1.save");
        let head = format!(
            "REMODEL-M3-STATE-2\nmade-by v99\nset vf3a\nboard first\nprogram 0\nmachine {}\n",
            model3::save::MACHINE + 1
        );
        std::fs::write(&newer, head).unwrap();
        let info = read_info(&newer).unwrap();
        assert!(!info.loads && info.made_by.as_deref() == Some("v99"), "{info:?}");
        assert_eq!(meta(&info), "reModel 99 · needs a newer reModel");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file is written whole: the new bytes or the old, never a `.part`
    /// left behind, its folder made; a write that fails leaves the old file.
    #[test]
    fn files_are_written_whole() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("saves-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("deep/quick.save");
        write_whole(&file, b"one").unwrap();
        write_whole(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        assert!(!dir.join("deep/quick.save.part").exists());
        // A folder where the file would go: the write fails, nothing is left over.
        std::fs::create_dir_all(dir.join("deep/slot1.save")).unwrap();
        assert!(write_whole(&dir.join("deep/slot1.save"), b"x").is_err());
        assert!(!dir.join("deep/slot1.save.part").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// One set of names for both boards' slots.
    #[test]
    fn slots_have_one_set_of_names() {
        let saves = Path::new("d/model3/vf3a/saves");
        assert_eq!(slot_in(saves, 0), saves.join("quick.save"));
        assert_eq!(slot_in(saves, 3), saves.join("slot3.save"));
        assert_eq!(resume_in(saves), saves.join("resume.save"));
        assert_eq!(slot_file("vf2", 2), dir("vf2").join("slot2.save"));
        assert_eq!(resume_file("vf2"), dir("vf2").join("resume.save"));
    }

    #[test]
    fn thumbnails_sit_beside_their_state() {
        assert_eq!(thumb_path(Path::new("a/saves/quick.save")), Path::new("a/saves/quick.png"));
        assert_eq!(thumb_path(Path::new("a/saves/slot3.save")), Path::new("a/saves/slot3.png"));
    }
}

#[cfg(test)]
mod replace_tests {
    /// A failed write leaves the earlier file (`write_whole`).
    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(format!("remodel-replace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("resume.save");
        super::write_whole(&path, b"one").unwrap();
        super::write_whole(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        // The side file can't be written: a folder has its name.
        std::fs::create_dir(dir.join("resume.save.part")).unwrap();
        assert!(super::write_whole(&path, b"three").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
