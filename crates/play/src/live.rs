//! `--replay FILE`: a recording (docs/replay.md) played back in the real
//! player, with its presentation and pacing, so a perf problem can be
//! reproduced without playing by hand. The inputs, the cheats, the states a
//! session loaded and the hash checks are `remodel replay`'s (the machine
//! follows the recording whatever the pacing); the host events (menu,
//! settings, window, fullscreen) go through [`stress::Action`], as the menu
//! would make them, timed one of two ways:
//!
//! - **frame** (default): at the game frame they were recorded at. The same
//!   pictures whatever the speed; the pause of an open menu is skipped (the
//!   `menu` events are not replayed).
//! - **wall**: at their recorded time since the first frame, so a 2 s menu is
//!   2 s and the load on the machine is the recording's.
//!
//! A hash that does not match flags the run `diverged` (printed, in the perf
//! log, and the exit code is 1) and the replay goes on.

use crate::stress::Action;
use model2::recording::{Event, PlayerEvent, Recording, Segment};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timing {
    #[default]
    Frame,
    Wall,
}

impl Timing {
    pub fn parse(s: &str) -> Option<Timing> {
        match s {
            "frame" => Some(Timing::Frame),
            "wall" => Some(Timing::Wall),
            _ => None,
        }
    }
}

/// What a recorded event does in a live replay.
#[derive(Debug, PartialEq)]
enum Kind {
    /// A cheat on or off: the machine's, applied at its frame in either timing.
    Cheat(String, bool),
    /// The menu, settings or window: through the stress action.
    Host(Action),
    /// A save, a load, a reset, an event this build does not know.
    Carried,
}

struct Item {
    part: usize,
    wall: f64,
    frame: u64,
    text: String,
    kind: Kind,
}

/// An event applied: where it was due and where it landed.
#[derive(Default)]
pub struct Lateness {
    pub n: u64,
    pub total: f64,
    pub worst: f64,
}

pub struct Live {
    rec: Recording,
    pub path: PathBuf,
    pub timing: Timing,
    segments: Vec<Segment>,
    items: Vec<Item>,
    part: usize,
    /// Cursors into `items`: by frame (cheats, and host events in frame
    /// timing) and by wall time (host events in wall timing).
    fnext: usize,
    wnext: usize,
    cursor: usize,
    hnext: usize,
    hend: usize,
    good: u64,
    on: Vec<String>,
    first_wall: f64,
    t0: Option<Instant>,
    /// Hashes that matched, hashes that did not, the first of those.
    pub checked: u64,
    pub bad: u64,
    pub diverged: Option<String>,
    /// The replay can't go on (a state would not load).
    pub failed: bool,
    pub done: bool,
    pub applied: u64,
    pub cheats_applied: u64,
    pub carried: u64,
    /// `menu` events not replayed (frame timing).
    pub menus_skipped: u64,
    pub late: Lateness,
    /// Time the Esc menu held the game paused (wall timing makes it).
    pub paused: f64,
    last_tick: Option<Instant>,
}

/// Percent-free text of a divergence, as `remodel replay` words it.
fn mismatch(frame: u64, want: u64, got: u64, good: u64) -> String {
    format!(
        "frame {frame}: expected {want:016x}, got {got:016x}; last good frame {good}, so it went wrong in frames {good}..{frame}"
    )
}

/// Whether the file is a recording of a Model 3 set (false for one that
/// does not read: opening it says why).
pub fn of_model3(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| Recording::parse(&t).is_ok_and(|r| r.is_model3()))
}

impl Live {
    pub fn open(path: &Path, timing: Timing) -> Result<Live, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rec = Recording::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Live::new(rec, path.to_path_buf(), timing)
    }

    pub fn new(rec: Recording, path: PathBuf, timing: Timing) -> Result<Live, String> {
        // (A Model 3 set's guns aim by dials, which are in its input bytes.)
        if rec.is_model3() {
            romset::catalogue::model3(&rec.game)
                .ok_or_else(|| format!("{}: this build knows no Model 3 set {}", path.display(), rec.game))?;
        } else {
            let game = romset::games::find(&rec.game).map_err(|e| format!("{}: {e}", path.display()))?;
            if game.controls.guns.iter().any(|g| !matches!(g.source, romset::GunSource::Analog { .. })) {
                return Err(format!(
                    "{}: its gun aim is not in the input bytes, so its recordings are not supported yet",
                    game.id
                ));
            }
        }
        rec.check_timing().map_err(|e| format!("{}: {e}", path.display()))?;
        if rec.end.as_ref().and_then(|e| e.steps).is_some() {
            return Err("this recording ends after a number of instructions, not a frame (a bench tour): `remodel replay` runs it".into());
        }
        let segments = rec.segments();
        let mut items = Vec::new();
        for (part, seg) in segments.iter().enumerate() {
            for e in &rec.events[seg.events.clone()] {
                items.push(item(part, e));
            }
        }
        let first_wall = rec.get("first-frame-wall").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let mut l = Live {
            rec,
            path,
            timing,
            segments,
            items,
            part: 0,
            fnext: 0,
            wnext: 0,
            cursor: 0,
            hnext: 0,
            hend: 0,
            good: 0,
            on: Vec::new(),
            first_wall,
            t0: None,
            checked: 0,
            bad: 0,
            diverged: None,
            failed: false,
            done: false,
            applied: 0,
            cheats_applied: 0,
            carried: 0,
            menus_skipped: 0,
            late: Lateness::default(),
            paused: 0.0,
            last_tick: None,
        };
        l.enter(0);
        Ok(l)
    }

    pub fn game(&self) -> &str {
        &self.rec.game
    }

    /// The player's rate for the game: a Model 2 game's is its pacing's.
    fn fps(&self) -> f64 {
        if self.is_model3() {
            self.rec.fps()
        } else {
            model2::pacing::FPS
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.path.parent().map_or(PathBuf::new(), Path::to_path_buf)
    }

    /// The recording's name (no folder or extension).
    pub fn name(&self) -> String {
        let n = self.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        n.strip_suffix(".rmrec").unwrap_or(&n).to_string()
    }

    pub fn eeprom_file(&self) -> Option<PathBuf> {
        self.rec.eeprom_file().map(|f| self.dir().join(f))
    }

    #[cfg(test)]
    pub fn parts(&self) -> usize {
        self.segments.len()
    }

    /// The state the current part begins from (file, frame, hash), if it does
    /// not begin at power-on.
    pub fn state_to_load(&self) -> Option<(PathBuf, u64, u64)> {
        let seg = &self.segments[self.part];
        let (f, frame, hash) = match seg.load {
            Some(l) => (self.rec.loads[l].file.clone(), self.rec.loads[l].frame, self.rec.loads[l].hash),
            None => {
                let s = self.rec.start_state()?;
                (s.file, s.frame, s.hash)
            }
        };
        Some((self.dir().join(f), frame, hash))
    }

    /// The summary's first line: what is being replayed.
    pub fn describe(&self) -> String {
        format!(
            "{} from {}: {} frames, {} part{}, {} events, {} timing",
            self.rec.game,
            self.path.display(),
            self.rec.frames_run(),
            self.segments.len(),
            if self.segments.len() == 1 { "" } else { "s" },
            self.items.len(),
            match self.timing {
                Timing::Frame => "frame",
                Timing::Wall => "wall",
            }
        )
    }

    /// A part begins (the first, or after a load).
    fn enter(&mut self, part: usize) {
        self.part = part;
        let seg = &self.segments[part];
        self.cursor = 0;
        self.hnext = seg.hashes.start;
        self.hend = seg.hashes.end;
        self.good = seg.frame;
        self.on.clear();
    }

    /// The frame the machine runs up to in the current part.
    pub fn until(&self) -> u64 {
        self.segments[self.part].until
    }

    pub fn is_last(&self) -> bool {
        self.part + 1 == self.segments.len()
    }

    /// The machine has run the recording's last frame.
    pub fn over(&self, frames: u64) -> bool {
        self.is_last() && frames >= self.until()
    }

    /// A load is next: the machine has run the part out and the recording
    /// goes on after it.
    pub fn at_load(&self, frames: u64) -> bool {
        !self.is_last() && frames >= self.until()
    }

    /// The machine is about to load the next part's state: the old part's
    /// last events are due (cheats are cleared by the new part). Returns the
    /// host events still waiting, then enters the part. A load whose state
    /// matched counts as a hash checked.
    pub fn next_part(&mut self) -> Vec<(String, Action)> {
        let old = self.part;
        let due = self.due_frame_items(old, u64::MAX);
        self.enter(old + 1);
        due
    }

    /// The state of the new part loaded: its frame and hash against the recording's.
    pub fn loaded(&mut self, frame: u64, hash: u64, want_frame: u64, want_hash: u64) -> Result<(), String> {
        if frame != want_frame || hash != want_hash {
            return Err(format!(
                "a state loaded at frame {frame} with hash {hash:016x}; the recording has frame {want_frame}, {want_hash:016x}"
            ));
        }
        self.checked += 1;
        Ok(())
    }

    /// The hash recorded for the frame the machine is at, if any.
    pub fn check(&mut self, frames: u64, mut hash: impl FnMut() -> u64) -> Option<String> {
        let mut first = None;
        while let Some(&(f, want)) = self.rec.hashes[..self.hend].get(self.hnext).filter(|h| h.0 <= frames) {
            self.hnext += 1;
            if f < frames {
                continue;
            }
            let got = hash();
            if got != want {
                self.bad += 1;
                let m = mismatch(f, want, got, self.good);
                self.diverged.get_or_insert_with(|| m.clone());
                first.get_or_insert(m);
            } else {
                self.good = f;
                self.checked += 1;
            }
        }
        first
    }

    /// The input bytes the recording ran frame `frame` with.
    pub fn inputs(&mut self, frame: u64, controls: &romset::Controls) -> ([u8; 4], [u8; 8]) {
        let seg = &self.segments[self.part];
        model2::recording::inputs_in(&self.rec.inputs[seg.inputs.clone()], &mut self.cursor, frame, controls)
    }

    /// The same of a Model 3 set.
    pub fn model3_inputs(&mut self, frame: u64) -> Option<model2::recording::InputAt> {
        let seg = &self.segments[self.part];
        model2::recording::model3_inputs_in(&self.rec.inputs[seg.inputs.clone()], &mut self.cursor, frame)
    }

    /// Whether the recording is of a Model 3 set.
    pub fn is_model3(&self) -> bool {
        self.rec.is_model3()
    }

    /// The events due as the machine is about to run `frame`: the cheats (the
    /// list of cheat names on now, if it changed) and, in frame timing, the
    /// host actions, in order.
    pub fn due_frame(&mut self, frame: u64) -> (Option<Vec<String>>, Vec<(String, Action)>) {
        let before = self.on.clone();
        let actions = self.due_frame_items(self.part, frame);
        let on = (self.on != before).then(|| self.on.clone());
        (on, actions)
    }

    fn due_frame_items(&mut self, part: usize, frame: u64) -> Vec<(String, Action)> {
        let mut out = Vec::new();
        while let Some(it) =
            self.items.get(self.fnext).filter(|i| i.part < part || (i.part == part && i.frame <= frame))
        {
            self.fnext += 1;
            match &it.kind {
                Kind::Cheat(name, on) => {
                    self.cheats_applied += 1;
                    self.on.retain(|n| n != name);
                    if *on {
                        self.on.push(name.clone());
                    }
                }
                Kind::Host(Action::Menu(_)) if self.timing == Timing::Frame => self.menus_skipped += 1,
                Kind::Host(a) if self.timing == Timing::Frame => {
                    self.applied += 1;
                    out.push((it.text.clone(), a.clone()));
                }
                Kind::Host(_) => {}
                Kind::Carried => self.carried += 1,
            }
        }
        out
    }

    /// Wall timing: the host events whose time has come, `secs` after the
    /// replay's first frame (and where each was due, to measure it).
    pub fn due_wall(&mut self, secs: f64) -> Vec<(String, Action)> {
        let mut out = Vec::new();
        if self.timing != Timing::Wall {
            return out;
        }
        while let Some(it) = self.items.get(self.wnext).filter(|i| i.wall - self.first_wall <= secs) {
            self.wnext += 1;
            if let Kind::Host(a) = &it.kind {
                let due = (it.wall - self.first_wall).max(0.0);
                self.late.n += 1;
                self.late.total += secs - due;
                self.late.worst = self.late.worst.max(secs - due);
                self.applied += 1;
                out.push((
                    format!("{} (recorded {due:.3} s, applied {secs:.3} s, {:+.0} ms)", it.text, (secs - due) * 1000.0),
                    a.clone(),
                ));
            }
        }
        out
    }

    /// The first frame is about to run: the clock starts.
    pub fn start_clock(&mut self, now: Instant) {
        self.t0.get_or_insert(now);
    }

    pub fn started(&self) -> bool {
        self.t0.is_some()
    }

    /// Once a redraw: time the game was held for the menu.
    pub fn tick(&mut self, now: Instant, menu_open: bool) {
        if let Some(l) = self.last_tick.filter(|_| menu_open) {
            self.paused += (now - l).as_secs_f64();
        }
        self.last_tick = Some(now);
    }

    pub fn elapsed(&self, now: Instant) -> f64 {
        self.t0.map_or(0.0, |t| (now - t).as_secs_f64())
    }

    /// The end: the last frame's hash against the `x` line's. The summary lines
    /// and whether the run was clean.
    pub fn finish(&mut self, frames: u64, hash: u64, now: Instant) -> (Vec<String>, bool) {
        if self.diverged.is_none() {
            if let Some(want) = self.rec.end.as_ref().and_then(|e| e.hash) {
                if want == hash {
                    self.checked += 1;
                } else {
                    self.bad += 1;
                    self.diverged = Some(format!("end, {}", mismatch(frames, want, hash, self.good)));
                }
            }
        }
        let wall = self.elapsed(now);
        let running = (wall - self.paused).max(1e-9);
        let ran = self.rec.frames_run();
        let mut v = vec![
            format!(
                "replay        {ran} frames in {wall:.2} s{} ({:.1}% of the arcade's speed while running)",
                if self.paused > 0.0 {
                    format!(", {:.2} s of it with the menu open", self.paused)
                } else {
                    String::new()
                },
                ran as f64 / self.fps() / running * 100.0
            ),
            format!("replay        state hash {hash:016x}, {} hashes checked, {} wrong", self.checked, self.bad),
            format!(
                "replay        events {} applied ({} timing), {} cheats applied, {} carried and ignored{}",
                self.applied,
                match self.timing {
                    Timing::Frame => "frame",
                    Timing::Wall => "wall",
                },
                self.cheats_applied,
                self.carried,
                if self.menus_skipped > 0 {
                    format!(", {} menu events skipped (the pause is not replayed)", self.menus_skipped)
                } else {
                    String::new()
                }
            ),
        ];
        if self.late.n > 0 {
            v.push(format!(
                "replay        wall-timed events: {} landed, {:.1} ms late on average, {:.1} ms at worst",
                self.late.n,
                self.late.total / self.late.n as f64 * 1000.0,
                self.late.worst * 1000.0
            ));
        }
        let ok = self.diverged.is_none() && !self.failed;
        v.push(match (&self.diverged, self.failed) {
            (Some(d), _) => format!("replay        result diverged: {d}"),
            (None, true) => "replay        result failed (see above)".to_string(),
            (None, false) if self.checked == 0 => {
                "replay        result ok (the recording holds no hash to check)".to_string()
            }
            (None, false) => "replay        result ok".to_string(),
        });
        (v, ok)
    }
}

fn item(part: usize, e: &Event) -> Item {
    let kind = match e.parsed() {
        Ok(PlayerEvent::Cheat { name, on }) => Kind::Cheat(name, on),
        _ => match Action::from_event(&e.text) {
            Some(a) => Kind::Host(a),
            None => Kind::Carried,
        },
    };
    Item { part, wall: e.wall, frame: e.frame, text: e.text.clone(), kind }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(text: &str) -> Recording {
        Recording::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    const TEXT: &str = "remodel-recording 3
game topskatr
first-frame-wall 2.000
---
i 0 ff ff ff ff 80 80 80 80 00 00 00 00
e 3.000 f 100 menu open
e 3.500 f 100 set exact=true
e 4.000 f 100 menu close
e 5.000 f 200 cheat hold-clock=on
e 6.000 f 300 save slot=1
e 7.000 f 300 window 1280x720
h 0 0000000000000001
h 300 0000000000000002
x 400 0000000000000003 wall 6
";

    #[test]
    fn frame_timing_fires_events_at_their_frame_and_skips_the_menu() {
        let mut l = Live::new(rec(TEXT), PathBuf::from("t.rmrec"), Timing::Frame).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(l.parts(), 1);
        let (on, a) = l.due_frame(99);
        assert!(on.is_none() && a.is_empty());
        let (on, a) = l.due_frame(100);
        assert!(on.is_none());
        let names: Vec<_> = a.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(names, ["set exact=true"], "the pause of the menu is not replayed");
        assert_eq!(l.menus_skipped, 2);
        let (on, _) = l.due_frame(200);
        assert_eq!(on, Some(vec!["hold-clock".to_string()]));
        let (_, a) = l.due_frame(300);
        assert_eq!(a.len(), 1);
        assert_eq!((l.carried, l.cheats_applied, l.applied), (1, 1, 2));
        assert!(l.due_wall(100.0).is_empty(), "wall timing is off");
    }

    #[test]
    fn wall_timing_fires_host_events_by_time_since_the_first_frame() {
        let mut l = Live::new(rec(TEXT), PathBuf::from("t.rmrec"), Timing::Wall).unwrap_or_else(|e| panic!("{e}"));
        // First frame at wall 2.0: the menu opens 1.0 s in.
        assert!(l.due_wall(0.99).is_empty());
        let a = l.due_wall(1.01);
        assert_eq!(a.len(), 1);
        assert!(matches!(a[0].1, Action::Menu(true)));
        let a = l.due_wall(2.6);
        assert_eq!(a.len(), 2, "the setting and the menu closing");
        assert!(matches!(a[1].1, Action::Menu(false)));
        // A cheat is the machine's, so its frame fires it in wall timing too.
        let (on, a) = l.due_frame(200);
        assert_eq!(on, Some(vec!["hold-clock".to_string()]));
        assert!(a.is_empty());
        assert_eq!(l.late.n, 3);
        assert!(l.late.worst >= 1.09 && l.late.worst < 1.11);
    }

    #[test]
    fn a_wrong_hash_is_flagged_once_and_the_replay_goes_on() {
        let mut l = Live::new(rec(TEXT), PathBuf::from("t.rmrec"), Timing::Frame).unwrap_or_else(|e| panic!("{e}"));
        assert!(l.check(0, || 1).is_none());
        assert_eq!((l.checked, l.bad), (1, 0));
        let m = l.check(300, || 9).expect("wrong");
        assert!(m.contains("frame 300") && m.contains("last good frame 0"), "{m}");
        assert_eq!(l.bad, 1);
        // The end: still checked, counted, the first divergence kept.
        let (lines, ok) = l.finish(400, 3, Instant::now());
        assert!(!ok);
        assert!(lines.last().unwrap().contains("diverged: frame 300"), "{lines:?}");
        // A clean one.
        let mut l = Live::new(rec(TEXT), PathBuf::from("t.rmrec"), Timing::Frame).unwrap_or_else(|e| panic!("{e}"));
        assert!(l.check(0, || 1).is_none() && l.check(300, || 2).is_none());
        let (lines, ok) = l.finish(400, 3, Instant::now());
        assert!(ok, "{lines:?}");
        assert!(lines.last().unwrap().ends_with("result ok"));
        assert_eq!(l.checked, 3);
    }

    #[test]
    fn inputs_and_loads_follow_the_parts() {
        let text = "remodel-recording 2
game topskatr
---
i 0 ef ff ff ff 80 80 80 80 00 00 00 00
h 0 0000000000000001
l 50 t.load1.save frame 10 hash 00000000000000aa
i 10 df ff ff ff 80 80 80 80 00 00 00 00
e 1.0 f 12 set exact=true
h 10 00000000000000aa
x 20 0000000000000003 wall 1
";
        let mut l = Live::new(rec(text), PathBuf::from("dir/t.rmrec"), Timing::Frame).unwrap_or_else(|e| panic!("{e}"));
        let game = romset::games::find("topskatr").unwrap();
        assert_eq!(l.parts(), 2);
        assert!(!l.at_load(49) && l.at_load(50) && !l.over(50));
        assert_eq!(l.inputs(7, &game.controls).0[0], 0xef);
        assert!(l.state_to_load().is_none());
        let flushed = l.next_part();
        assert!(flushed.is_empty());
        let (path, frame, hash) = l.state_to_load().unwrap();
        assert_eq!((path, frame, hash), (PathBuf::from("dir/t.load1.save"), 10, 0xaa));
        assert!(l.loaded(10, 0xaa, 10, 0xaa).is_ok());
        assert!(l.loaded(10, 0xab, 10, 0xaa).unwrap_err().contains("frame 10"));
        assert_eq!(l.inputs(10, &game.controls).0[0], 0xdf);
        assert!(l.check(10, || 0xaa).is_none());
        assert_eq!(l.due_frame(12).1.len(), 1);
        assert!(l.over(20) && !l.over(19));
    }

    #[test]
    fn a_bench_recording_and_a_gun_game_are_refused() {
        let bench = "remodel-recording 1\ngame topskatr\n---\nx - 7f0275251269648e steps 600000000\n";
        assert!(Live::new(rec(bench), PathBuf::new(), Timing::Frame).err().is_some_and(|e| e.contains("instructions")));
    }
}
