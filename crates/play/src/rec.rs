//! `--record NAME`: the game played, from power-on or from a saved state, as a recording
//! (docs/replay.md; `model2::recording`): the input bytes each frame ran
//! with, written when they change, and the state hash every
//! `--hash-every` frames, to `<data>/GAME/recordings/NAME.rmrec` (`out/GAME/…`
//! in a source tree). The file is written as it goes and flushed every few
//! seconds, so a crash leaves a recording without its `x` line that still
//! replays up to its last hash.
//!
//! Beside it: `NAME.perf.log` (the run's `--perf-log`, turned on by
//! `--record`) and, when the EEPROM the game started with is not the
//! board's factory one, `NAME.eeprom` (the player's own coins and settings:
//! a replay loads it). A game that starts from a saved state (Continue, a
//! slot, `--scene`) keeps it as `NAME.start.save`, and each state loaded
//! mid-session as `NAME.loadN.save` with an `l` line (docs/replay.md): the
//! states are written by `save_session` from the machine itself, so the
//! recording does not depend on the player's slot files. Player events
//! (`e` lines: menu, settings, window, saves and loads, cheats) arrive through
//! [`Rec::event`]; the cheats on at the start and after each load are written as
//! `cheat NAME=on` events at that frame. Not recorded: link play (refused when
//! the game starts) and run-ahead (refused at the start; turning it on mid-way
//! ends the recording).
//!
//! Both boards' games are recorded here: what is the board's own (its state
//! file, its hash, its input bytes, the header) is its [`Subject`], a Model 2
//! game's below and a Model 3 set's in `m3::taped`.

use model2::recording::{self, End, Recording};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Frames between state hashes, unless `--hash-every` says.
pub const HASH_EVERY: u64 = 600;

/// Where a recording and its sidecars go: the folder and the name (no
/// extension). `name` is a plain name (in `<home>/recordings/`, `home` the
/// game's folder in the data folder) or a path.
pub fn target(name: Option<&str>, game: &str, home: &Path) -> (PathBuf, String) {
    let strip = |n: &str| n.strip_suffix(".rmrec").unwrap_or(n).to_string();
    match name {
        Some(n) if n.contains('/') || n.contains(std::path::MAIN_SEPARATOR) => {
            let p = Path::new(n);
            let file = p.file_name().map_or(String::new(), |f| strip(&f.to_string_lossy()));
            (p.parent().map_or(PathBuf::new(), Path::to_path_buf), file)
        }
        Some(n) => (home.join("recordings"), strip(n)),
        None => (home.join("recordings"), crate::perf::utc_name(game, std::time::SystemTime::now())),
    }
}

/// The game being recorded, between two frames with the next one's inputs
/// applied.
pub trait Subject {
    /// The frame about to run.
    fn frames(&self) -> u64;
    fn hash(&mut self) -> u64;
    /// The machine as a save file.
    fn snapshot(&mut self) -> Vec<u8>;
    /// The `i` line of `frame` with the input bytes as they are.
    fn input_line(&self, frame: u64) -> String;
    /// The names of the cheats on.
    fn cheats(&self) -> Vec<String>;
    /// Run-ahead is on, which a replay does not reproduce.
    fn run_ahead(&self) -> bool;
    /// The recording's header, with its files written beside it (`dir`,
    /// `name`) and how it starts in words.
    fn header(&mut self, dir: &Path, name: &str) -> Result<(Recording, String), String>;
}

impl Subject for crate::Session {
    fn frames(&self) -> u64 {
        self.machine.frames
    }

    fn hash(&mut self) -> u64 {
        self.machine.bus.state_hash()
    }

    /// (No sound boards: a replay has none.)
    fn snapshot(&mut self) -> Vec<u8> {
        model2::save_session(&mut self.machine, None)
    }

    fn input_line(&self, frame: u64) -> String {
        recording::input_line(frame, &self.machine.bus.inputs, &self.machine.bus.analog)
    }

    fn cheats(&self) -> Vec<String> {
        self.machine.bus.holds.iter().map(|h| h.name.clone()).collect()
    }

    fn run_ahead(&self) -> bool {
        self.run_ahead.is_some()
    }

    fn header(&mut self, dir: &Path, name: &str) -> Result<(Recording, String), String> {
        let build = format!("remodel {} set {}", remodel_version::VERSION, self.game.id);
        let mut r = Recording::new(self.game.id, &build);
        let eeprom = self.machine.bus.eeprom.save();
        if eeprom == self.eeprom_factory {
            r.set("eeprom", "factory");
        } else {
            let file = format!("{name}.eeprom");
            std::fs::write(dir.join(&file), &eeprom).map_err(|e| format!("{file}: {e}"))?;
            r.set("eeprom", &format!("file {file}"));
        }
        if self.kept.is_some() {
            eprintln!(
                "--record: this game keeps settings outside the EEPROM; they are not stored, so a replay may differ"
            );
        }
        if self.machine.frames == 0 {
            return Ok((r, "from power-on".to_string()));
        }
        // Continue, a slot, a scene: the state the first frame runs from.
        let (file, hash) = start_state(self, dir, name)?;
        r.set("start", &recording::start_state_value(&file, self.machine.frames, hash));
        Ok((r, format!("from a saved state at frame {}", self.machine.frames)))
    }
}

/// Keep the state the first frame runs from as `NAME.start.save` in `dir`:
/// its file's name and its hash.
pub fn start_state(s: &mut impl Subject, dir: &Path, name: &str) -> Result<(String, u64), String> {
    let file = format!("{name}.start.save");
    let hash = snapshot(&dir.join(&file), s)?;
    Ok((file, hash))
}

pub struct Rec {
    dir: PathBuf,
    name: String,
    every: u64,
    /// The settings line for the header, as the perf log's `machine` line has it.
    settings: String,
    state: State,
    /// A state was loaded since the last frame (`note_load`).
    loaded: bool,
    /// Events that came after a load, before the frame that writes its `l`
    /// line: they belong to the new part, so they wait for the line.
    pending: Vec<String>,
}

enum State {
    /// Waiting for the game's first frame.
    Waiting,
    Running(Run),
    /// Ended, or never could start: nothing more is written.
    Over,
}

struct Run {
    out: std::io::BufWriter<std::fs::File>,
    path: PathBuf,
    /// The frame the next sample must be (frames are sampled in order).
    next: u64,
    /// The last `i` line's bytes (its text after the frame).
    last: Option<String>,
    changes: u64,
    loads: u32,
    events: u64,
    /// The version the header says now (1, 2 or 3).
    version: u8,
    began: Instant,
}

impl Run {
    /// Raise the first line's version digit to `v` in place (same length),
    /// if it is lower: a recording says the lowest version that holds it.
    fn need_version(&mut self, v: u8) {
        use std::io::{Seek, SeekFrom};
        if self.version >= v {
            return;
        }
        let _ = (|| -> std::io::Result<()> {
            self.out.flush()?;
            let f = self.out.get_mut();
            f.seek(SeekFrom::Start("remodel-recording ".len() as u64))?;
            f.write_all(&[b'0' + v])?;
            f.seek(SeekFrom::End(0)).map(|_| ())
        })();
        self.version = v;
    }

    /// Write event lines (text only) for `frame` at `wall` seconds.
    fn write_events(&mut self, wall: f64, frame: u64, texts: &[String]) {
        for t in texts {
            if t.starts_with("cheat ") {
                self.need_version(3);
            }
            let _ = writeln!(self.out, "e {wall:.3} f {frame} {t}");
            self.events += 1;
        }
    }
}

impl Rec {
    pub fn new(dir: PathBuf, name: String, every: u64, settings: String) -> Rec {
        Rec { dir, name, every: every.max(1), settings, state: State::Waiting, loaded: false, pending: Vec::new() }
    }

    /// Where the sidecar perf log goes.
    pub fn perf_log(&self) -> PathBuf {
        self.dir.join(format!("{}.perf.log", self.name))
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(format!("{}.rmrec", self.name))
    }

    /// A state was just loaded into the game: the next frame is recorded as
    /// a load (a load to the very frame the game was at is no jump to see).
    pub fn note_load(&mut self) {
        self.loaded = true;
    }

    /// A player event (`model2::recording::PlayerEvent`'s text), at `wall`
    /// seconds into the run, with the machine about to run game frame `frame`.
    /// Before the first frame is run nothing is written (the header's
    /// settings say how it began); an event that comes after a state loaded,
    /// before the frame that notes the load, waits and is written after the
    /// `l` line, as part of the new run of frames.
    pub fn event(&mut self, wall: f64, frame: u64, text: String) {
        let State::Running(run) = &mut self.state else { return };
        if self.loaded || frame != run.next {
            self.pending.push(text);
            return;
        }
        run.write_events(wall, frame, &[text]);
    }

    /// Called before each game frame, with its inputs applied: note them.
    /// `wall`: seconds since the player started, as the events' are; the first
    /// frame's goes in the header (`first-frame-wall`) so a live replay can
    /// start its clock where the recording's first frame ran.
    pub fn before_frame(&mut self, s: &mut impl Subject, wall: f64) {
        match &self.state {
            State::Over => return,
            State::Waiting => {
                if let Err(e) = self.start(s, wall) {
                    eprintln!("--record: {e}; nothing recorded");
                    self.state = State::Over;
                    return;
                }
            }
            State::Running(_) => {}
        }
        let State::Running(run) = &mut self.state else { return };
        let frame = s.frames();
        if s.run_ahead() {
            self.finish(
                None::<&mut crate::Session>,
                Some("run-ahead was turned on, which a replay does not reproduce".to_string()),
            );
            return;
        }
        // A state loaded: the game did not run on from where it was. Keep the
        // state it is in now, and write where the next lines begin.
        let noted = std::mem::take(&mut self.loaded);
        if frame != run.next || noted {
            run.loads += 1;
            let file = format!("{}.load{}.save", self.name, run.loads);
            match snapshot(&self.dir.join(&file), s) {
                Ok(hash) => {
                    // The header said version 1 (readable by 0.19.0); loads are version 2.
                    run.need_version(2);
                    let _ = writeln!(run.out, "{}", recording::load_line(run.next, &file, frame, hash));
                    println!("recording     a state loaded as frame {} was to run: {file}, at frame {frame}", run.next);
                    run.next = frame;
                    run.last = None;
                    // The part begins with the cheats the loaded state has on,
                    // then what happened since the load.
                    let wall = run.began.elapsed().as_secs_f64();
                    let mut texts = cheat_events(s);
                    texts.append(&mut self.pending);
                    run.write_events(wall, frame, &texts);
                }
                Err(e) => {
                    self.finish(None::<&mut crate::Session>, Some(format!("can't keep the loaded state: {e}")));
                    return;
                }
            }
        }
        // Events that waited and no load came (the frame is where it was): now.
        if !self.pending.is_empty() {
            let wall = run.began.elapsed().as_secs_f64();
            let texts = std::mem::take(&mut self.pending);
            run.write_events(wall, frame, &texts);
        }
        let mut lines = String::new();
        let line = s.input_line(frame);
        let bytes = line.splitn(3, ' ').nth(2).unwrap_or_default();
        if run.last.as_deref() != Some(bytes) {
            lines += &line;
            lines.push('\n');
            run.last = Some(bytes.to_string());
            run.changes += 1;
        }
        if frame.is_multiple_of(self.every) {
            lines += &recording::hash_line(frame, s.hash());
            lines.push('\n');
        }
        let _ = run.out.write_all(lines.as_bytes());
        run.next = frame + 1;
        // About every five seconds of game time.
        if frame.is_multiple_of(300) {
            let _ = run.out.flush();
        }
    }

    /// Open the file and write the header.
    fn start(&mut self, s: &mut impl Subject, wall: f64) -> Result<(), String> {
        if s.run_ahead() {
            return Err("run-ahead is on, which a replay does not reproduce (--run-ahead 0)".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let (mut r, from) = s.header(&self.dir, &self.name)?;
        r.set("settings", &self.settings);
        r.set("epoch", &crate::perf::utc_iso(std::time::SystemTime::now()));
        r.set("first-frame-wall", &format!("{wall:.3}"));
        let path = self.path();
        let mut out =
            std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        out.write_all(r.text().as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("recording     {} ({from}, a state hash every {} frames)", path.display(), self.every);
        // (A state loaded before the first frame is the start, not a load.)
        self.loaded = false;
        self.state = State::Running(Run {
            out,
            path,
            next: s.frames(),
            last: None,
            changes: 0,
            loads: 0,
            events: 0,
            version: r.version() as u8,
            began: Instant::now(),
        });
        // Cheats already on (a state that had them, or the launcher's): events at the first frame.
        let texts = cheat_events(s);
        if let State::Running(run) = &mut self.state {
            run.write_events(0.0, s.frames(), &texts);
        }
        Ok(())
    }

    /// End the recording: the last frame and its state hash if the
    /// machine is still at it (`s`; `why`: it ended before the game did).
    pub fn finish(&mut self, s: Option<&mut impl Subject>, why: Option<String>) {
        let State::Running(mut run) = std::mem::replace(&mut self.state, State::Over) else { return };
        let hash = s.filter(|s| s.frames() == run.next && why.is_none()).map(|s| s.hash());
        let end = End { frame: Some(run.next), hash, steps: None, wall: Some(run.began.elapsed().as_secs_f64()) };
        let _ = writeln!(run.out, "{}", recording::end_line(&end));
        let _ = run.out.flush();
        if let Some(w) = why {
            eprintln!("--record: ended at frame {}: {w}", run.next);
        }
        let loads = if run.loads > 0 { format!(", {} loads", run.loads) } else { String::new() };
        let events = if run.events > 0 { format!(", {} events", run.events) } else { String::new() };
        println!(
            "recording     {} (ends at frame {}, {} input changes{loads}{events})",
            run.path.display(),
            run.next,
            run.changes
        );
    }
}

/// `cheat NAME=on` for each cheat the machine holds now.
fn cheat_events(s: &impl Subject) -> Vec<String> {
    s.cheats().iter().map(|n| format!("cheat {n}=on")).collect()
}

/// Write the machine's state to `path` as a save file and give its state
/// hash, taken after the save so it is the loaded state's (saving settles a
/// Model 2 geometrizer's pending work).
fn snapshot(path: &Path, s: &mut impl Subject) -> Result<u64, String> {
    let data = s.snapshot();
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(s.hash())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recorder with a file open, as `start` leaves it, for the event
    /// plumbing (no machine): events at the frame the recorder is at are
    /// written, others wait; a cheat raises the header's version in place.
    fn running(name: &str) -> (Rec, PathBuf) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/rec-test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut rec = Rec::new(dir.clone(), name.to_string(), 600, String::new());
        let r = Recording::new("topskatr", "remodel test");
        let path = rec.path();
        let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        out.write_all(r.text().as_bytes()).unwrap();
        rec.state = State::Running(Run {
            out,
            path: path.clone(),
            next: 100,
            last: None,
            changes: 0,
            loads: 0,
            events: 0,
            version: 1,
            began: Instant::now(),
        });
        (rec, path)
    }

    #[test]
    fn events_are_written_at_their_frame_and_a_cheat_makes_the_file_version_3() {
        let (mut rec, path) = running("events");
        rec.event(1.0, 100, "menu open".into());
        rec.event(1.5, 100, "set exact=true".into());
        // After a load, before the frame that notes it: waits.
        rec.note_load();
        rec.event(2.0, 5, "menu close".into());
        assert_eq!(rec.pending, ["menu close"]);
        rec.loaded = false;
        rec.pending.clear();
        // The machine is not where the recorder is (a jump): waits too.
        rec.event(2.5, 7, "cheat free-play=on".into());
        assert_eq!(rec.pending.len(), 1);
        rec.pending.clear();
        rec.event(3.0, 100, "cheat free-play=on".into());
        rec.finish(None::<&mut crate::Session>, None);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("remodel-recording 3\n"), "{text}");
        let r = Recording::parse(&text).unwrap();
        let texts: Vec<_> = r.events.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["menu open", "set exact=true", "cheat free-play=on"]);
        // Events before the first frame are dropped, without a file.
        let mut waiting = Rec::new(path.parent().unwrap().to_path_buf(), "none".into(), 600, String::new());
        waiting.event(1.0, 0, "menu open".into());
        assert!(waiting.pending.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
