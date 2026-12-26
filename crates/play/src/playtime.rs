//! When each game was last played and for how long, per set (so per version),
//! in `play-times.txt` in the data folder. It stays on this machine: nothing
//! sends it, and a problem report does not take it. Time counts only while the
//! game runs: not while it is paused, and not in the launcher or its previews.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "play-times.txt";
/// Written after this much more play, so a crash loses no more.
const EVERY: f64 = 30.0;
/// The most one gap between two redraws counts: a longer one is a stall.
const GAP: Duration = Duration::from_millis(250);

/// One set's record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record {
    /// When it was last running.
    pub last: Option<SystemTime>,
    /// How long it has run, in all.
    pub seconds: f64,
}

/// How long after a write failed the next one is tried.
const RETRY: Duration = Duration::from_secs(300);

pub struct Records {
    path: PathBuf,
    /// The file as last read or written.
    games: BTreeMap<String, Record>,
    /// Played here and not yet in the file: only this is added to what the
    /// file holds then, so a second copy running keeps its own time.
    new: BTreeMap<String, Record>,
    /// Sets to drop from the file (Factory settings).
    forgotten: BTreeSet<String>,
    /// The set the clock is on, and when it last ran.
    running: Option<(String, Instant)>,
    /// Played since the file was written.
    unsaved: f64,
    /// The file could not be read: it is left as it is.
    keep_off: bool,
    /// No write before this, after one failed.
    retry_at: Option<Instant>,
    #[cfg(test)]
    tries: usize,
}

/// The records in `path`, and whether any line was not one. A file that is not
/// there holds none.
fn read(path: &Path) -> std::io::Result<(BTreeMap<String, Record>, bool)> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let (mut games, mut bad) = (BTreeMap::new(), false);
    for line in String::from_utf8_lossy(&bytes).lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        match parse(line) {
            Some((set, r)) => drop(games.insert(set, r)),
            None => bad = true,
        }
    }
    Ok((games, bad))
}

/// Two records of one set as one: the time of both, the later last play.
fn sum(a: Record, b: Record) -> Record {
    Record { last: a.last.max(b.last), seconds: a.seconds + b.seconds }
}

impl Records {
    /// The records in `data`. A file with a line that is not one is moved
    /// aside (`play-times.txt.bad`, or the next free number) and written
    /// again with the lines that are. One that cannot be read at all is left
    /// alone, and nothing is written over it.
    pub fn load(data: &Path) -> Records {
        let path = data.join(FILE);
        let mut records = Records {
            path: path.clone(),
            games: BTreeMap::new(),
            new: BTreeMap::new(),
            forgotten: BTreeSet::new(),
            running: None,
            unsaved: 0.0,
            keep_off: false,
            retry_at: None,
            #[cfg(test)]
            tries: 0,
        };
        match read(&path) {
            Ok((games, false)) => records.games = games,
            Ok((games, true)) => {
                records.games = games.clone();
                let aside = (1..)
                    .map(|n| data.join(if n == 1 { format!("{FILE}.bad") } else { format!("{FILE}.bad{n}") }))
                    .find(|p| !p.exists())
                    .unwrap_or_default();
                eprintln!("warning: {} has lines that are no record; moved to {}", path.display(), aside.display());
                match std::fs::rename(&path, &aside) {
                    Ok(()) => {
                        if let Err(e) = records.write(&games) {
                            eprintln!("warning: {}: can't keep the play times: {e}", path.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("warning: could not move it, so it is left as it is: {e}");
                        records.keep_off = true;
                    }
                }
            }
            Err(e) => {
                eprintln!("warning: {}: can't read the play times, so none are written: {e}", path.display());
                records.keep_off = true;
            }
        }
        records
    }

    /// `set`'s record, if it has ever run.
    pub fn get(&self, set: &str) -> Option<Record> {
        let kept = self.games.get(set).copied().filter(|_| !self.forgotten.contains(set));
        match (kept, self.new.get(set).copied()) {
            (Some(a), Some(b)) => Some(sum(a, b)),
            (a, b) => a.or(b),
        }
    }

    /// `set` ran a frame at `now`.
    pub fn ran(&mut self, set: &str, now: Instant) {
        let (more, first) = match &self.running {
            Some((was, at)) if was == set => (now.saturating_duration_since(*at).min(GAP).as_secs_f64(), false),
            _ => (0.0, true),
        };
        self.running = Some((set.to_string(), now));
        let record = self.new.entry(set.to_string()).or_default();
        record.seconds += more;
        record.last = Some(SystemTime::now());
        self.unsaved += more;
        // (At the start too: a game that crashes at once was still played.)
        if (first || self.unsaved >= EVERY) && self.retry_at.is_none_or(|at| now >= at) {
            self.save(now);
        }
    }

    /// The game is not running: paused, or left. Writes what is new.
    pub fn stop(&mut self) {
        if self.running.take().is_some() {
            self.save(Instant::now());
        }
    }

    /// Drop `set`'s record (Factory settings).
    pub fn forget(&mut self, set: &str) {
        self.running = None;
        if self.get(set).is_some() {
            self.new.remove(set);
            self.forgotten.insert(set.to_string());
            self.save(Instant::now());
        }
    }

    /// Add what is new here to what the file holds now, and write that.
    fn save(&mut self, now: Instant) {
        if self.keep_off {
            return;
        }
        #[cfg(test)]
        {
            self.tries += 1;
        }
        let done = read(&self.path).and_then(|(mut games, _)| {
            for set in &self.forgotten {
                games.remove(set);
            }
            for (set, r) in &self.new {
                let kept = games.entry(set.clone()).or_default();
                *kept = sum(*kept, *r);
            }
            self.write(&games)?;
            Ok(games)
        });
        match done {
            Ok(mut games) => {
                // The file holds whole seconds: the rest waits for the next.
                for (set, r) in &mut self.new {
                    r.seconds = r.seconds.fract();
                    if let Some(kept) = games.get_mut(set) {
                        kept.seconds = kept.seconds.floor();
                    }
                }
                self.games = games;
                self.forgotten.clear();
                (self.unsaved, self.retry_at) = (0.0, None);
            }
            Err(e) => {
                // (Said once, until a write works again.)
                if self.retry_at.is_none() {
                    eprintln!("warning: {}: can't keep the play times: {e}", self.path.display());
                }
                self.retry_at = Some(now + RETRY);
            }
        }
    }

    /// Written whole beside the file (a name of this process's own), then
    /// renamed over it.
    fn write(&self, games: &BTreeMap<String, Record>) -> std::io::Result<()> {
        let mut text = "# reModel: each game's last play (seconds since 1970) and seconds played\n".to_string();
        for (set, r) in games {
            let last = r.last.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            text += &format!("{set} {last} {}\n", r.seconds as u64);
        }
        let part = self.path.with_extension(format!("part{}", std::process::id()));
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&part, text)?;
        std::fs::rename(&part, &self.path)
    }
}

fn parse(line: &str) -> Option<(String, Record)> {
    let mut words = line.split_whitespace();
    let set = words.next()?;
    let last: u64 = words.next()?.parse().ok()?;
    let seconds: u64 = words.next()?.parse().ok()?;
    let last = (last > 0).then(|| UNIX_EPOCH.checked_add(Duration::from_secs(last))).flatten();
    words.next().is_none().then(|| (set.to_string(), Record { last, seconds: seconds as f64 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(format!("playtime-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// `frames` sixtieths of a second of `set` from `from`.
    fn play(r: &mut Records, set: &str, from: Instant, frames: u32) -> Instant {
        let mut now = from;
        for _ in 0..=frames {
            r.ran(set, now);
            now += Duration::from_secs(1) / 60;
        }
        now
    }

    #[test]
    fn running_time_counts_and_pauses_do_not() {
        let dir = folder("counts");
        let mut r = Records::load(&dir);
        assert_eq!(r.get("vf2"), None);
        let t = play(&mut r, "vf2", Instant::now(), 600);
        r.stop();
        // A minute paused, then a second more.
        play(&mut r, "vf2", t + Duration::from_secs(60), 60);
        r.stop();
        let got = r.get("vf2").unwrap();
        assert!((got.seconds - 11.0).abs() < 0.01, "{}", got.seconds);
        assert!(got.last.is_some());
        let again = Records::load(&dir).get("vf2").unwrap();
        assert!((again.seconds - 11.0).abs() <= 1.0 && again.last.is_some(), "{again:?}");
        // A stall counts for no more than the gap.
        let t = Instant::now();
        r.ran("hotd", t);
        r.ran("hotd", t + Duration::from_secs(30));
        assert_eq!(r.get("hotd").unwrap().seconds, 0.25);
    }

    #[test]
    fn a_crash_loses_under_half_a_minute() {
        let dir = folder("crash");
        let mut r = Records::load(&dir);
        play(&mut r, "daytona", Instant::now(), 60 * 100);
        // (Never stopped: the player died.)
        let kept = Records::load(&dir).get("daytona").unwrap().seconds;
        assert!(kept >= 100.0 - EVERY - 1.0, "{kept}");
    }

    #[test]
    fn versions_are_apart_and_factory_forgets_one() {
        let dir = folder("forget");
        let mut r = Records::load(&dir);
        play(&mut r, "daytona", Instant::now(), 120);
        play(&mut r, "daytonas", Instant::now(), 60);
        r.stop();
        r.forget("daytona");
        let r = Records::load(&dir);
        assert_eq!(r.get("daytona"), None);
        assert!(r.get("daytonas").is_some());
    }

    #[test]
    fn an_unreadable_file_is_set_aside() {
        let dir = folder("bad");
        std::fs::write(dir.join(FILE), b"vf2 100 50\n\xff\xfe nonsense\n").unwrap();
        let r = Records::load(&dir);
        assert_eq!(r.get("vf2").unwrap().seconds, 50.0);
        assert!(dir.join("play-times.txt.bad").is_file());
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_tried_again_later_not_every_frame() {
        let dir = folder("unwritable");
        // The part file's name is taken by a folder: every write fails.
        let part = dir.join(format!("play-times.part{}", std::process::id()));
        std::fs::create_dir(&part).unwrap();
        let mut r = Records::load(&dir);
        let t = play(&mut r, "vf2", Instant::now(), 60 * 120);
        assert_eq!(r.tries, 1);
        assert!((r.get("vf2").unwrap().seconds - 120.0).abs() < 0.01, "the time is still counted");
        std::fs::remove_dir(&part).unwrap();
        play(&mut r, "vf2", t + RETRY, 60);
        assert_eq!(Records::load(&dir).get("vf2").unwrap().seconds, 120.0);
    }

    #[test]
    fn two_copies_add_their_time_and_neither_wipes_the_other() {
        let dir = folder("two");
        let (mut a, mut b) = (Records::load(&dir), Records::load(&dir));
        let t = Instant::now();
        play(&mut a, "vf2", t, 600);
        play(&mut b, "vf2", t, 1200);
        play(&mut b, "hotd", t, 300);
        a.stop();
        b.stop();
        a.stop();
        let r = Records::load(&dir);
        // (Each copy holds back its own fraction of a second.)
        assert!((r.get("vf2").unwrap().seconds - 30.0).abs() <= 2.0, "{:?}", r.get("vf2"));
        assert!((r.get("hotd").unwrap().seconds - 5.0).abs() <= 1.0);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_as_it_is() {
        let dir = folder("noread");
        // (A folder of that name reads as an error.)
        std::fs::create_dir(dir.join(FILE)).unwrap();
        let mut r = Records::load(&dir);
        play(&mut r, "vf2", Instant::now(), 60 * 40);
        r.stop();
        assert!(dir.join(FILE).is_dir() && !dir.join("play-times.txt.bad").exists());
        assert_eq!(r.tries, 0);
    }

    #[test]
    fn an_earlier_file_set_aside_is_not_written_over() {
        let dir = folder("bad-again");
        std::fs::write(dir.join("play-times.txt.bad"), "the first").unwrap();
        std::fs::write(dir.join(FILE), "vf2 100 50\nnonsense\n").unwrap();
        Records::load(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("play-times.txt.bad")).unwrap(), "the first");
        assert!(dir.join("play-times.txt.bad2").is_file());
        // The good lines are in the file again.
        assert_eq!(Records::load(&dir).get("vf2").unwrap().seconds, 50.0);
    }
}
