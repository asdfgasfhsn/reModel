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
//! recording does not depend on the player's slot files. Not yet recorded:
//! player events, link play and run-ahead (both refused when the game starts).

use model2::recording::{self, End, Recording};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Frames between state hashes, unless `--hash-every` says.
pub const HASH_EVERY: u64 = 600;

/// Where a recording and its sidecars go: the folder and the name (no
/// extension). `name` is a plain name (in `<dir>/recordings/`) or a path.
pub fn target(name: Option<&str>, game: &str, data: &Path) -> (PathBuf, String) {
    let strip = |n: &str| n.strip_suffix(".rmrec").unwrap_or(n).to_string();
    match name {
        Some(n) if n.contains('/') || n.contains(std::path::MAIN_SEPARATOR) => {
            let p = Path::new(n);
            let file = p.file_name().map_or(String::new(), |f| strip(&f.to_string_lossy()));
            (p.parent().map_or(PathBuf::new(), Path::to_path_buf), file)
        }
        Some(n) => (data.join(game).join("recordings"), strip(n)),
        None => (data.join(game).join("recordings"), crate::perf::utc_name(game, std::time::SystemTime::now())),
    }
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
    last: Option<([u8; 4], [u8; 8])>,
    changes: u64,
    loads: u32,
    began: Instant,
}

impl Run {
    /// Change the first line's `1` to `2` in place (same length).
    fn set_version_2(&mut self) -> std::io::Result<()> {
        use std::io::{Seek, SeekFrom};
        self.out.flush()?;
        let f = self.out.get_mut();
        f.seek(SeekFrom::Start("remodel-recording ".len() as u64))?;
        f.write_all(b"2")?;
        f.seek(SeekFrom::End(0))?;
        Ok(())
    }
}

impl Rec {
    pub fn new(dir: PathBuf, name: String, every: u64, settings: String) -> Rec {
        Rec { dir, name, every: every.max(1), settings, state: State::Waiting, loaded: false }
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

    /// Called before each game frame, with its inputs applied: note them.
    pub fn before_frame(&mut self, s: &mut crate::Session) {
        match &self.state {
            State::Over => return,
            State::Waiting => {
                if let Err(e) = self.start(s) {
                    eprintln!("--record: {e}; nothing recorded");
                    self.state = State::Over;
                    return;
                }
            }
            State::Running(_) => {}
        }
        let State::Running(run) = &mut self.state else { return };
        let frame = s.machine.frames;
        if !s.machine.bus.holds.is_empty() {
            self.finish(Some(s), Some("a cheat is on".to_string()));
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
                    if run.loads == 1 {
                        // The header said version 1 (readable by 0.19.0); loads are version 2.
                        let _ = run.set_version_2();
                    }
                    let _ = writeln!(run.out, "{}", recording::load_line(run.next, &file, frame, hash));
                    println!("recording     a state loaded as frame {} was to run: {file}, at frame {frame}", run.next);
                    run.next = frame;
                    run.last = None;
                }
                Err(e) => {
                    self.finish(None, Some(format!("can't keep the loaded state: {e}")));
                    return;
                }
            }
        }
        let bytes = (s.machine.bus.inputs, s.machine.bus.analog);
        let mut lines = String::new();
        if run.last != Some(bytes) {
            lines += &recording::input_line(frame, &bytes.0, &bytes.1);
            lines.push('\n');
            run.last = Some(bytes);
            run.changes += 1;
        }
        if frame.is_multiple_of(self.every) {
            lines += &recording::hash_line(frame, s.machine.bus.state_hash());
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
    fn start(&mut self, s: &mut crate::Session) -> Result<(), String> {
        if s.run_ahead.is_some() {
            return Err("run-ahead is on, which a replay does not reproduce (--run-ahead 0)".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let mut r = Recording::new(s.game.id, &format!("remodel {} set {}", remodel_version::VERSION, s.game.id));
        let eeprom = s.machine.bus.eeprom.save();
        if eeprom == s.eeprom_factory {
            r.set("eeprom", "factory");
        } else {
            let file = format!("{}.eeprom", self.name);
            std::fs::write(self.dir.join(&file), &eeprom).map_err(|e| format!("{file}: {e}"))?;
            r.set("eeprom", &format!("file {file}"));
        }
        let from = if s.machine.frames != 0 {
            // Continue, a slot, a scene: the state the first frame runs from.
            if !s.machine.bus.holds.is_empty() {
                return Err("a cheat is on in the state it starts from, which a recording does not hold".into());
            }
            let file = format!("{}.start.save", self.name);
            let hash = snapshot(&self.dir.join(&file), s)?;
            r.set("start", &recording::start_state_value(&file, s.machine.frames, hash));
            format!("from a saved state at frame {}", s.machine.frames)
        } else {
            "from power-on".to_string()
        };
        r.set("settings", &self.settings);
        r.set("epoch", &crate::perf::utc_iso(std::time::SystemTime::now()));
        let path = self.path();
        let mut out =
            std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        out.write_all(r.text().as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("recording     {} ({from}, a state hash every {} frames)", path.display(), self.every);
        if s.kept.is_some() {
            eprintln!(
                "--record: this game keeps settings outside the EEPROM; they are not stored, so a replay may differ"
            );
        }
        // (A state loaded before the first frame is the start, not a load.)
        self.loaded = false;
        self.state = State::Running(Run {
            out,
            path,
            next: s.machine.frames,
            last: None,
            changes: 0,
            loads: 0,
            began: Instant::now(),
        });
        Ok(())
    }

    /// End the recording: the last frame and its state hash if the
    /// machine is still at it (`s`; `why`: it ended before the game did).
    pub fn finish(&mut self, s: Option<&mut crate::Session>, why: Option<String>) {
        let State::Running(mut run) = std::mem::replace(&mut self.state, State::Over) else { return };
        let hash = s.filter(|s| s.machine.frames == run.next && why.is_none()).map(|s| s.machine.bus.state_hash());
        let end = End { frame: Some(run.next), hash, steps: None, wall: Some(run.began.elapsed().as_secs_f64()) };
        let _ = writeln!(run.out, "{}", recording::end_line(&end));
        let _ = run.out.flush();
        if let Some(w) = why {
            eprintln!("--record: ended at frame {}: {w}", run.next);
        }
        let loads = if run.loads > 0 { format!(", {} loads", run.loads) } else { String::new() };
        println!(
            "recording     {} (ends at frame {}, {} input changes{loads})",
            run.path.display(),
            run.next,
            run.changes
        );
    }
}

/// Write the machine's state to `path` as a save file (no sound boards:
/// a replay has none) and give its state hash, taken after the save so it
/// is the loaded state's (saving settles the geometrizer's pending work).
fn snapshot(path: &Path, s: &mut crate::Session) -> Result<u64, String> {
    let data = model2::save_session(&mut s.machine, None);
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(s.machine.bus.state_hash())
}
