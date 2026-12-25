//! When each game was last played and for how long, per set (so per version),
//! in `play-times.txt` in the data folder. It stays on this machine: nothing
//! sends it, and a problem report does not take it. Time counts only while the
//! game runs: not while it is paused, and not in the launcher or its previews.

use std::collections::BTreeMap;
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

pub struct Records {
    path: PathBuf,
    games: BTreeMap<String, Record>,
    /// The set the clock is on, and when it last ran.
    running: Option<(String, Instant)>,
    /// Played since the file was written.
    unsaved: f64,
}

impl Records {
    /// The records in `data`. A file that cannot be read as one is moved aside
    /// (`play-times.txt.bad`), keeping the lines that could be.
    pub fn load(data: &Path) -> Records {
        let path = data.join(FILE);
        let mut games = BTreeMap::new();
        let bad = match std::fs::read(&path) {
            Ok(bytes) => {
                let mut bad = false;
                for line in String::from_utf8_lossy(&bytes).lines() {
                    if line.starts_with('#') || line.trim().is_empty() {
                        continue;
                    }
                    match parse(line) {
                        Some((set, r)) => drop(games.insert(set, r)),
                        None => bad = true,
                    }
                }
                bad
            }
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        };
        if bad {
            let aside = data.join(format!("{FILE}.bad"));
            eprintln!("warning: {} is unreadable; moved to {}", path.display(), aside.display());
            if let Err(e) = std::fs::rename(&path, &aside) {
                eprintln!("warning: could not move it: {e}");
            }
        }
        Records { path, games, running: None, unsaved: 0.0 }
    }

    /// `set`'s record, if it has ever run.
    #[cfg_attr(not(test), allow(dead_code))] // (The game page shows it.)
    pub fn get(&self, set: &str) -> Option<Record> {
        self.games.get(set).copied()
    }

    /// `set` ran a frame at `now`.
    pub fn ran(&mut self, set: &str, now: Instant) {
        let (more, first) = match &self.running {
            Some((was, at)) if was == set => (now.saturating_duration_since(*at).min(GAP).as_secs_f64(), false),
            _ => (0.0, true),
        };
        self.running = Some((set.to_string(), now));
        let record = self.games.entry(set.to_string()).or_default();
        record.seconds += more;
        record.last = Some(SystemTime::now());
        self.unsaved += more;
        // (At the start too: a game that crashes at once was still played.)
        if first || self.unsaved >= EVERY {
            self.save();
        }
    }

    /// The game is not running: paused, or left. Writes what is new.
    pub fn stop(&mut self) {
        if self.running.take().is_some() {
            self.save();
        }
    }

    /// Drop `set`'s record (Factory settings).
    pub fn forget(&mut self, set: &str) {
        self.running = None;
        if self.games.remove(set).is_some() {
            self.save();
        }
    }

    fn save(&mut self) {
        let mut text = "# reModel: each game's last play (seconds since 1970) and seconds played\n".to_string();
        for (set, r) in &self.games {
            let last = r.last.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            text += &format!("{set} {last} {}\n", r.seconds as u64);
        }
        let part = self.path.with_extension("part");
        let done = self
            .path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&part, text))
            .and_then(|()| std::fs::rename(&part, &self.path));
        match done {
            Ok(()) => self.unsaved = 0.0,
            Err(e) => eprintln!("warning: {}: can't keep the play times: {e}", self.path.display()),
        }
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
        assert!(dir.join("play-times.txt.bad").is_file() && !dir.join(FILE).exists());
    }
}
