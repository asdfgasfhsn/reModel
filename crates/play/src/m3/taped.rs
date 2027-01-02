//! Record and replay of a Model 3 set (docs/replay.md, "Model 3 sets"):
//! the recorder (`crate::rec`) and the live replay (`crate::live`) are the
//! Model 2 player's; what is here is the board's own. They run on the board
//! model's thread, between frames, where the controls are put in and saved
//! states are loaded.
//!
//! A recording always starts from a state file, one made at power-on too:
//! the state holds what the cabinet keeps (its EEPROM, backup memory and
//! clock), which a Model 2 recording keeps in files of its own. The menu's,
//! the settings' and the window's events are not in it: this player's are on
//! the window's thread, and none of them changes the machine.

use super::{Game, Sound};
use crate::live::{Live, Timing};
use crate::rec::{self, Subject};
use model2::recording::{self, Recording};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What `--record` and `--replay` ask of a session.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tape {
    /// The recording's folder, its name and the frames between its hashes.
    Record {
        dir: PathBuf,
        name: String,
        every: u64,
    },
    Replay(PathBuf),
}

/// The same as it runs, on the board model's thread.
#[derive(Default)]
pub(super) enum Running {
    #[default]
    Off,
    Record(Box<rec::Rec>),
    Replay(Box<Live>),
}

impl Running {
    /// For a session of `set`, whose settings are in words in `settings`;
    /// `linked` and `ahead` (run-ahead is on) are refused, as on Model 2.
    pub(super) fn open(
        tape: Option<&Tape>,
        set: &str,
        linked: bool,
        ahead: bool,
        settings: String,
    ) -> Result<Running, String> {
        let Some(tape) = tape else { return Ok(Running::Off) };
        let what = match tape {
            Tape::Record { .. } => "--record",
            Tape::Replay(_) => "--replay",
        };
        if linked {
            return Err(format!("{what}: not in link play yet"));
        }
        if ahead {
            return Err(format!(
                "{what}: run-ahead is on, and a replay does not reproduce it (turn it off: --run-ahead 0)"
            ));
        }
        Ok(match tape {
            Tape::Record { dir, name, every } => {
                Running::Record(Box::new(rec::Rec::new(dir.clone(), name.clone(), *every, settings)))
            }
            Tape::Replay(file) => {
                let live = Live::open(file, Timing::Frame)?;
                if live.game() != set {
                    return Err(format!("--replay {}: a recording of {}, not of {set}", file.display(), live.game()));
                }
                Running::Replay(Box::new(live))
            }
        })
    }

    pub(super) fn is_replay(&self) -> bool {
        matches!(self, Running::Replay(_))
    }

    /// The state a replay has to load before it goes on: where a part of the
    /// recording begins (its start is [`Running::start_state`]'s).
    pub(super) fn state_due(&mut self, frames: u64) -> Option<PathBuf> {
        let Running::Replay(l) = self else { return None };
        if l.done || !l.at_load(frames) {
            return None;
        }
        l.next_part();
        l.state_to_load().map(|s| s.0)
    }

    /// The state a replay starts from.
    pub(super) fn start_state(&self) -> Option<PathBuf> {
        match self {
            Running::Replay(l) => l.state_to_load().map(|s| s.0),
            _ => None,
        }
    }

    /// A state was loaded into `g`: the recorder keeps it, a replay checks it
    /// is the recording's and has only the cheats the new part turns on.
    pub(super) fn loaded(&mut self, g: &mut Game) -> Result<(), String> {
        match self {
            Running::Off => {}
            Running::Record(r) => r.note_load(),
            Running::Replay(l) => {
                let (path, frame, hash) = l.state_to_load().ok_or("the recording loads no state here")?;
                l.loaded(g.machine.frames, g.machine.hash(), frame, hash)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                g.machine.bus.holds = romset::pokes::holds(&g.cheat_defs, &[]);
            }
        }
        Ok(())
    }

    /// The machine is about to run a frame with the controls as they are:
    /// the recorder notes them; a replay checks the recording's hash and puts
    /// its controls and cheats in. True when the cheats changed.
    pub(super) fn before_frame(
        &mut self,
        g: &mut Game,
        sound: Option<&Sound>,
        idle: &model3::inputs::Inputs,
        ahead: bool,
        wall: f64,
    ) -> bool {
        match self {
            Running::Off => false,
            Running::Record(r) => {
                r.before_frame(&mut Taped { g, sound, ahead }, wall);
                false
            }
            Running::Replay(l) => {
                l.start_clock(Instant::now());
                let frame = g.machine.frames;
                if let Some(m) = l.check(frame, || g.machine.hash()) {
                    eprintln!("replay        diverged: {m}");
                    crate::perf::emit(&format!("{}replay        diverged: {m}", crate::perf::stamp()));
                }
                let (cheats, _) = l.due_frame(frame);
                let i = &mut g.machine.bus.inputs;
                match l.model3_inputs(frame) {
                    Some(at) => {
                        [i.cabinet, i.board, i.first, i.second] = at.inputs;
                        (i.dips, i.dials) = (at.dips, at.analog);
                    }
                    None => {
                        [i.cabinet, i.board, i.first, i.second] = [idle.cabinet, idle.board, idle.first, idle.second];
                        (i.dips, i.dials) = (idle.dips, idle.dials);
                    }
                }
                if let Some(names) = &cheats {
                    g.machine.bus.holds = romset::pokes::holds(&g.cheat_defs, names);
                }
                cheats.is_some()
            }
        }
    }

    /// The menu turned cheats on or off (`names` are on now, `before` were).
    pub(super) fn cheats(&mut self, frame: u64, wall: f64, before: &[String], names: &[String]) {
        let Running::Record(r) = self else { return };
        let changed = |from: &[String], to: &[String], on: &str| -> Vec<String> {
            to.iter().filter(|n| !from.contains(n)).map(|n| format!("cheat {n}={on}")).collect()
        };
        for text in changed(names, before, "off").into_iter().chain(changed(before, names, "on")) {
            r.event(wall, frame, text);
        }
    }

    /// The replay has run the recording's last frame (or can't go on).
    pub(super) fn over(&self, frames: u64) -> bool {
        matches!(self, Running::Replay(l) if l.failed || l.over(frames))
    }

    /// The session ends, `stopped` if its machine did: the recording's last
    /// line, or the replay's report and the exit code it gives the player.
    pub(super) fn finish(&mut self, g: &mut Game, sound: Option<&Sound>, stopped: bool) -> Option<i32> {
        match std::mem::take(self) {
            Running::Off => None,
            Running::Record(mut r) => {
                let why = stopped.then(|| "the game stopped".to_string());
                r.finish(Some(&mut Taped { g, sound, ahead: false }), why);
                None
            }
            Running::Replay(mut l) => {
                let frames = g.machine.frames;
                if !l.failed && !l.over(frames) {
                    println!("replay        ended at frame {frames}, before the recording's end");
                    return Some(i32::from(l.diverged.is_some() || stopped));
                }
                let (lines, ok) = l.finish(frames, g.machine.hash(), Instant::now());
                for line in lines {
                    crate::perf::emit(&format!("{}{line}", crate::perf::stamp()));
                }
                Some(i32::from(!ok))
            }
        }
    }

    /// A replay's state would not load: it can't go on.
    pub(super) fn failed(&mut self, why: &str) {
        if let Running::Replay(l) = self {
            eprintln!("replay        failed: {why}");
            l.failed = true;
        }
    }
}

/// The game as the recorder sees it.
struct Taped<'a> {
    g: &'a mut Game,
    sound: Option<&'a Sound>,
    ahead: bool,
}

impl Subject for Taped<'_> {
    fn frames(&self) -> u64 {
        self.g.machine.frames
    }

    fn hash(&mut self) -> u64 {
        self.g.machine.hash()
    }

    /// As a quick save, its sound boards with it: a live replay sounds as
    /// the game did.
    fn snapshot(&mut self) -> Vec<u8> {
        let id = model3::save::Identity::of(&self.g.set, &self.g.machine);
        let sound = self.sound.and_then(Sound::state);
        let cheats = self.cheats();
        let names: Vec<&str> = cheats.iter().map(String::as_str).collect();
        model3::save::encode(&id, &self.g.machine.save_state(), sound.as_deref(), &names)
    }

    fn input_line(&self, frame: u64) -> String {
        let i = &self.g.machine.bus.inputs;
        recording::model3_input_line(frame, &[i.cabinet, i.board, i.first, i.second], i.dips, &i.dials)
    }

    fn cheats(&self) -> Vec<String> {
        self.g.machine.bus.holds.iter().map(|h| h.name.clone()).collect()
    }

    fn run_ahead(&self) -> bool {
        self.ahead
    }

    fn header(&mut self, dir: &Path, name: &str) -> Result<(Recording, String), String> {
        let frame = self.g.machine.frames;
        let (file, hash) = rec::start_state(self, dir, name)?;
        let build = format!("remodel {} set {}", remodel_version::VERSION, self.g.set);
        let r = Recording::model3(&self.g.set, &build, &recording::start_state_value(&file, frame, hash));
        let from = match frame {
            0 => "from power-on".to_string(),
            n => format!("from a saved state at frame {n}"),
        };
        Ok((r, from))
    }
}
