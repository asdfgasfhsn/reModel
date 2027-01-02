//! Recordings: a played (or scripted) session as a text file, `.rmrec`
//! (docs/replay.md). The game's machine follows from its start state and
//! the bytes it ran each frame with, so a recording holds those bytes and
//! the state hashes to check a replay against, nothing of the game itself.
//!
//! ```text
//! remodel-recording 1
//! game topskatr
//! build remodel 0.18.7 set topskatr
//! start power-on                          # or: start state NAME.start.save frame 18234 hash 7f02...
//! eeprom factory
//! ---
//! i 0 ff ff ff ff 80 80 80 80 80 80 80 80   # frame, bus.inputs[4], bus.analog[8]; on change only
//! h 600 7f0275251269648e                    # state hash as frame 600 starts
//! e 12.4 f 701 menu open                    # wall seconds, game frame, event
//! l 900 NAME.load1.save frame 400 hash 7f02...   # a state loaded as frame 900 was to run
//! x 3000 7f0275251269648e wall 3.1          # end: frame, hash (steps N: stopped mid-frame)
//! ```
//!
//! Header lines are `key value` up to `---`. A `#` after a space starts a
//! comment. Version 2 adds a start from a saved state and `l` (load) lines;
//! version 3 adds `cheat` events, the one player event that changes the
//! machine (the others are carried and ignored by an exact replay: see
//! [`PlayerEvent`]). A recording is written as the lowest version that can
//! hold it, so 0.19.0 reads a plain one and an older build refuses a newer.
//! A recording a crash cut short has no `x` line and is accepted
//! (its end is the last hash); a line cut in two is an error, never a panic.
//! Not read here: gzip (no gzip crate in the workspace's own dependencies).

use crate::input::{idle_bytes, InputScript, Recorder};
use romset::Controls;
use std::fmt::Write as _;

/// The newest version the first line may name (2: a start state, `l` lines;
/// 3: `cheat` events; 4: a Model 3 set's, its header's `board model3`).
pub const VERSION: u32 = 4;

/// The frames' rate of a game, for lengths in seconds (the board's 57.5 Hz).
const FPS: f64 = 57.5;
/// A Model 3 set's.
const MODEL3_FPS: f64 = 60.0;

/// A line that did not read: 1-based, with what was wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub msg: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.msg)
        } else {
            write!(f, "line {}: {}", self.line, self.msg)
        }
    }
}

impl std::error::Error for Error {}

/// The bytes the machine runs from `frame` on, until the next entry:
/// `bus.inputs` and `bus.analog`; of a Model 3 set its four bytes of
/// switches and its eight dials, and the DIP switches in `dips` (0 for a
/// Model 2 game, whose lines have no such byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputAt {
    pub frame: u64,
    pub inputs: [u8; 4],
    pub dips: u8,
    pub analog: [u8; 8],
}

impl InputAt {
    /// The bytes as an `i` line has them, a Model 3 set's or not.
    fn line(&self, model3: bool) -> String {
        match model3 {
            true => model3_input_line(self.frame, &self.inputs, self.dips, &self.analog),
            false => input_line(self.frame, &self.inputs, &self.analog),
        }
    }
}

/// A player event: seconds of wall time since the first redraw, the game
/// frame, and what happened (`menu open`, `set exact=true`, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub wall: f64,
    pub frame: u64,
    pub text: String,
}

impl Event {
    /// The event as the player's vocabulary reads it.
    pub fn parsed(&self) -> Result<PlayerEvent, String> {
        PlayerEvent::parse(&self.text)
    }
}

/// What a player did outside the game's inputs (an `e` line's text).
///
/// Only [`PlayerEvent::Cheat`] changes the machine: an exact replay applies
/// it at its frame (the cheat's value is written into RAM before each frame,
/// after the frame's hash). Everything else is carried, listed by `recording
/// info`, and ignored by an exact replay: the menu pauses the game (frames
/// are keyed by the game's frame, so a pause leaves no mark), settings that
/// reach the machine through the controls act before `bus.inputs` and are in
/// the bytes already, saves and loads are covered by `l` lines (the state
/// itself), and the rest is the picture or the window. A live replay (stage
/// 7) applies the host ones through `stress::Action`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    /// The Esc menu opened (true) or closed.
    Menu(bool),
    /// A setting changed to this value (the player's setting names).
    Set {
        key: String,
        value: String,
    },
    Fullscreen(bool),
    /// The window's surface size in pixels.
    Window(u32, u32),
    /// Saved to slot N (0 is the quick save).
    Save(u8),
    /// A state loaded (from slot N if it was one).
    Load(Option<u8>),
    /// The game was started again from power-on.
    Reset,
    /// A cheat of the game's poke table, by its name, on or off.
    Cheat {
        name: String,
        on: bool,
    },
    /// A kind this build does not know: carried, never applied.
    Other(String),
}

/// A value safe in an `e` line: whitespace, `#`, `%` and control characters
/// as `%XX` (so ` #` never starts a comment inside it).
pub fn escape_value(v: &str) -> String {
    let mut s = String::new();
    for c in v.chars() {
        if c.is_whitespace() || c.is_control() || c == '#' || c == '%' {
            let mut buf = [0; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                let _ = write!(s, "%{b:02X}");
            }
        } else {
            s.push(c);
        }
    }
    s
}

/// The inverse of [`escape_value`]; Err for a `%` not followed by two hex digits.
pub fn unescape_value(v: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = v.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
            let Some(h) = h else { return Err(format!("{v:?}: a % is followed by two hex digits")) };
            bytes.push(u8::from_str_radix(h, 16).unwrap_or(0));
            i += 3;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(bytes).map_err(|_| format!("{v:?}: not text"))
}

fn plain_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl PlayerEvent {
    /// Read an `e` line's text. A kind this build does not know is `Other`; a
    /// known one that is malformed is an error.
    pub fn parse(text: &str) -> Result<PlayerEvent, String> {
        let f: Vec<&str> = text.split_whitespace().collect();
        let bad = |what: &str| Err(format!("`{text}`: expected {what}"));
        let slot = |s: &str| s.strip_prefix("slot=").and_then(|n| n.parse::<u8>().ok());
        Ok(match f.as_slice() {
            ["menu", "open"] => PlayerEvent::Menu(true),
            ["menu", "close"] => PlayerEvent::Menu(false),
            ["menu", ..] => return bad("`menu open` or `menu close`"),
            ["set", kv] => match kv.split_once('=') {
                Some((k, v))
                    if !k.is_empty()
                        && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') =>
                {
                    PlayerEvent::Set { key: k.to_string(), value: unescape_value(v)? }
                }
                _ => return bad("`set KEY=VALUE`"),
            },
            ["set", ..] => return bad("`set KEY=VALUE`"),
            ["fullscreen", "on"] => PlayerEvent::Fullscreen(true),
            ["fullscreen", "off"] => PlayerEvent::Fullscreen(false),
            ["fullscreen", ..] => return bad("`fullscreen on` or `fullscreen off`"),
            ["window", wh] => match wh.split_once('x').map(|(w, h)| (w.parse::<u32>(), h.parse::<u32>())) {
                Some((Ok(w), Ok(h))) => PlayerEvent::Window(w, h),
                _ => return bad("`window WxH`"),
            },
            ["window", ..] => return bad("`window WxH`"),
            ["save", s] => match slot(s) {
                Some(n) => PlayerEvent::Save(n),
                None => return bad("`save slot=N`"),
            },
            ["save", ..] => return bad("`save slot=N`"),
            ["load"] => PlayerEvent::Load(None),
            ["load", s] => match slot(s) {
                Some(n) => PlayerEvent::Load(Some(n)),
                None => return bad("`load` or `load slot=N`"),
            },
            ["load", ..] => return bad("`load` or `load slot=N`"),
            ["reset"] => PlayerEvent::Reset,
            ["reset", ..] => return bad("`reset`"),
            ["cheat", nv] => match nv.rsplit_once('=') {
                Some((n, "on")) if plain_name(n) => PlayerEvent::Cheat { name: n.to_string(), on: true },
                Some((n, "off")) if plain_name(n) => PlayerEvent::Cheat { name: n.to_string(), on: false },
                _ => return bad("`cheat NAME=on` or `cheat NAME=off`"),
            },
            ["cheat", ..] => return bad("`cheat NAME=on` or `cheat NAME=off`"),
            _ => PlayerEvent::Other(f.join(" ")),
        })
    }

    /// The line's text.
    pub fn text(&self) -> String {
        match self {
            PlayerEvent::Menu(o) => format!("menu {}", if *o { "open" } else { "close" }),
            PlayerEvent::Set { key, value } => format!("set {key}={}", escape_value(value)),
            PlayerEvent::Fullscreen(o) => format!("fullscreen {}", if *o { "on" } else { "off" }),
            PlayerEvent::Window(w, h) => format!("window {w}x{h}"),
            PlayerEvent::Save(n) => format!("save slot={n}"),
            PlayerEvent::Load(None) => "load".into(),
            PlayerEvent::Load(Some(n)) => format!("load slot={n}"),
            PlayerEvent::Reset => "reset".into(),
            PlayerEvent::Cheat { name, on } => format!("cheat {name}={}", if *on { "on" } else { "off" }),
            PlayerEvent::Other(t) => t.clone(),
        }
    }

    /// Whether an exact replay must apply it (it changes the machine).
    pub fn changes_machine(&self) -> bool {
        matches!(self, PlayerEvent::Cheat { .. })
    }
}

/// The holds a set of cheats (by the poke table's names) makes, in the
/// table's order; a name the table does not have is ignored.
pub fn cheat_holds(defs: &[romset::pokes::Poke], names: &[String]) -> std::sync::Arc<[crate::bus::Hold]> {
    romset::pokes::holds(defs, names)
}

/// How the recording ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct End {
    /// The frame the machine was about to run (None: not given, with `steps`).
    pub frame: Option<u64>,
    /// The state hash then; None where it is not known.
    pub hash: Option<u64>,
    /// The run ended after this many i960 instructions, mid-frame (the
    /// benchmark's way): the frame count is then where it got to.
    pub steps: Option<u64>,
    /// Wall seconds the session took.
    pub wall: Option<f64>,
}

/// A saved state the recording starts from: `start state FILE frame F hash H`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartState {
    /// The save file beside the recording.
    pub file: String,
    /// The game frame the machine is at in it.
    pub frame: u64,
    /// `Bus::state_hash` just after loading it.
    pub hash: u64,
}

/// A state loaded mid-session: `l AT FILE frame F hash H`. The frame
/// numbers of the lines after it are the loaded game's own (they may be
/// lower than before), so each load begins a new run of `i`, `h` and `e`
/// lines; the `*_from` fields say where in the recording's lists it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Load {
    /// The frame the machine was about to run when the load happened.
    pub at: u64,
    /// The save file beside the recording.
    pub file: String,
    /// The game frame the machine is at after it.
    pub frame: u64,
    /// `Bus::state_hash` just after loading it.
    pub hash: u64,
    pub inputs_from: usize,
    pub hashes_from: usize,
    pub events_from: usize,
}

/// A stretch of the recording between the start (or a load) and the next
/// load (or the end): what a replay runs through before loading again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    /// The load that begins it (an index into `Recording::loads`); None for
    /// the first, which begins at the start.
    pub load: Option<usize>,
    /// The game frame it begins at.
    pub frame: u64,
    /// The frame it ends at: the machine runs until it is about to run this
    /// one (the next load's `at`, or the end).
    pub until: u64,
    pub inputs: std::ops::Range<usize>,
    pub hashes: std::ops::Range<usize>,
    pub events: std::ops::Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub game: String,
    /// The other header lines, in order: `build`, `start`, `eeprom`, ...
    pub header: Vec<(String, String)>,
    pub inputs: Vec<InputAt>,
    pub events: Vec<Event>,
    /// (frame, state hash as that frame starts), by frame.
    pub hashes: Vec<(u64, u64)>,
    /// States loaded mid-session, in order.
    pub loads: Vec<Load>,
    pub end: Option<End>,
}

/// What a `start` header value says: None for power-on, else the state.
fn parse_start(v: &str) -> Result<Option<StartState>, String> {
    let f: Vec<&str> = v.split_whitespace().collect();
    match f.as_slice() {
        [] | ["power-on"] => Ok(None),
        ["state", file, "frame", frame, "hash", h] => Ok(Some(StartState {
            file: plain_file(file)?,
            frame: frame.parse().map_err(|_| format!("{frame:?}: a frame is a whole number"))?,
            hash: hash_str(h)?,
        })),
        _ => Err(format!("`start {v}`: expected `power-on` or `state FILE frame N hash H`")),
    }
}

/// A sidecar's name: a file beside the recording, never a path.
fn plain_file(name: &str) -> Result<String, String> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        return Err(format!("{name:?}: a state file is a plain file name beside the recording"));
    }
    Ok(name.to_string())
}

fn hash_str(s: &str) -> Result<u64, String> {
    if s.len() != 16 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{s:?}: a state hash is 16 hex digits"));
    }
    Ok(u64::from_str_radix(s, 16).unwrap_or(0))
}

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, Error> {
    Err(Error { line, msg: msg.into() })
}

/// `line` without a trailing ` # comment`.
fn strip(line: &str) -> &str {
    let line = line.trim();
    if line.starts_with('#') {
        return "";
    }
    match line.find(" #") {
        Some(i) => line[..i].trim_end(),
        None => line,
    }
}

fn hash(s: &str, line: usize) -> Result<u64, Error> {
    if s.len() != 16 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return err(line, format!("{s:?}: a state hash is 16 hex digits"));
    }
    Ok(u64::from_str_radix(s, 16).unwrap_or(0))
}

fn number(s: &str, line: usize, what: &str) -> Result<u64, Error> {
    s.parse().or_else(|_| err(line, format!("{s:?}: {what} is a whole number")))
}

fn seconds(s: &str, line: usize) -> Result<f64, Error> {
    match s.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
        _ => err(line, format!("{s:?}: seconds are a number")),
    }
}

/// The revision of `game`'s timing, for boards where it has changed: the
/// `timing` line of a recording's header (Model 2A: 1 since the i960 is
/// charged as docs/hw/i960-timing-design.md says; without the line, three
/// clocks an instruction).
fn timing_of(game: &str) -> Option<&'static str> {
    let board = romset::games::find(game).ok()?.board;
    (crate::bus::costs_of(board).flat == 0).then_some("1")
}

impl Recording {
    /// A recording of `game` from power-on with the factory EEPROM, nothing
    /// in it yet.
    pub fn new(game: &str, build: &str) -> Recording {
        let mut header = vec![
            ("build".into(), build.to_string()),
            ("start".into(), "power-on".into()),
            ("eeprom".into(), "factory".into()),
        ];
        if let Some(t) = timing_of(game) {
            header.push(("timing".into(), t.into()));
        }
        Recording { game: game.to_string(), header, ..Recording::default() }
    }

    /// A recording of Model 3 set `set`, nothing in it yet. It always starts
    /// from a state (`start`), one made at power-on too: the state holds
    /// what the cabinet keeps.
    pub fn model3(set: &str, build: &str, start: &str) -> Recording {
        let header = vec![
            ("build".into(), build.to_string()),
            ("board".into(), "model3".into()),
            ("start".into(), start.into()),
        ];
        Recording { game: set.to_string(), header, ..Recording::default() }
    }

    /// Whether it is of a Model 3 set.
    pub fn is_model3(&self) -> bool {
        self.get("board") == Some("model3")
    }

    /// Its board's frames a second.
    pub fn fps(&self) -> f64 {
        if self.is_model3() {
            MODEL3_FPS
        } else {
            FPS
        }
    }

    /// Whether this build runs the game with the timing it was recorded
    /// with; if not, it would play out differently.
    pub fn check_timing(&self) -> Result<(), String> {
        match (self.get("timing"), timing_of(&self.game)) {
            (a, b) if a == b => Ok(()),
            (None, Some(_)) => Err("this recording was made by an older reModel, before this game's timing was \
                 corrected: the game would play out differently, so it can't be replayed"
                .into()),
            _ => Err("this recording was made with another timing of the game than this build's, so it can't be \
                 replayed"
                .into()),
        }
    }

    /// Read a recording's text.
    pub fn parse(text: &str) -> Result<Recording, Error> {
        let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
        let Some((_, first)) = lines.next() else { return err(0, "empty file: not a recording") };
        let mut it = strip(first).split_whitespace();
        if it.next() != Some("remodel-recording") {
            return err(1, "not a recording: the first line should be `remodel-recording 1`");
        }
        let version = match it.next().map(|v| v.parse::<u32>()) {
            Some(Ok(v @ 1..=VERSION)) if it.next().is_none() => v,
            Some(Ok(v)) => {
                return err(
                    1,
                    format!(
                        "recording version {v}: this build reads versions 1 to {VERSION} (a newer reModel made it)"
                    ),
                )
            }
            _ => return err(1, "the first line should be `remodel-recording 1` (or 2, 3, 4)"),
        };
        let mut r = Recording::default();
        let mut have_game = false;
        let mut body = false;
        for (n, raw) in lines.by_ref() {
            let l = strip(raw);
            if l.is_empty() {
                continue;
            }
            if l == "---" {
                body = true;
                break;
            }
            let (key, value) = l.split_once(char::is_whitespace).map_or((l, ""), |(k, v)| (k, v.trim()));
            if key == "game" {
                if value.is_empty() || value.contains(char::is_whitespace) {
                    return err(n, "`game` wants one game id");
                }
                r.game = value.to_string();
                have_game = true;
            } else {
                r.header.push((key.to_string(), value.to_string()));
            }
        }
        if !body {
            return err(0, "cut short before the `---` line that ends the header");
        }
        if !have_game {
            return err(0, "the header has no `game` line");
        }
        match r.get("board") {
            None if version >= 4 => return err(0, "a version 4 recording's header says its board (`board model3`)"),
            None => {}
            Some("model3") if version >= 4 => {}
            Some("model3") => return err(0, "`board model3` is in version 4 recordings"),
            Some(b) => return err(0, format!("`board {b}`: this build knows no such board")),
        }
        match parse_start(r.get("start").unwrap_or("power-on")) {
            Ok(Some(_)) if version < 2 => {
                return err(0, "a version 1 recording starts from power-on (`start state` is version 2)")
            }
            Ok(_) => {}
            Err(e) => return err(0, e),
        }
        let ends_clean = text.ends_with('\n');
        let mut last_line = 0;
        for (n, raw) in lines {
            last_line = n;
            let l = strip(raw);
            if l.is_empty() {
                continue;
            }
            if r.end.is_some() {
                return err(n, "lines after the `x` line");
            }
            let f: Vec<&str> = l.split_whitespace().collect();
            let result = r.body_line(&f, n, version);
            if let Err(e) = result {
                // Say so when it is the last line and was probably cut.
                if !ends_clean && n == text.lines().count() {
                    return err(n, format!("cut short? {}", e.msg));
                }
                return Err(e);
            }
        }
        let _ = last_line;
        Ok(r)
    }

    fn body_line(&mut self, f: &[&str], n: usize, version: u32) -> Result<(), Error> {
        // Where the current run of lines (since the start or the last load)
        // begins: the frame the machine is at, and the lists' first entries.
        let (seg_frame, in_from, h_from, ev_from) = match self.loads.last() {
            Some(l) => (l.frame, l.inputs_from, l.hashes_from, l.events_from),
            None => (self.start_state().map_or(0, |s| s.frame), 0, 0, 0),
        };
        match f[0] {
            "i" => {
                let model3 = self.is_model3();
                if model3 && f.len() != 15 {
                    return err(n, "`i FRAME` wants 13 bytes: 4 of switches, the DIP switches and 8 dials, in hex");
                }
                if !model3 && f.len() != 14 {
                    return err(n, "`i FRAME` wants 12 bytes: 4 inputs and 8 analog channels, in hex");
                }
                let frame = number(f[1], n, "a frame")?;
                if frame < seg_frame {
                    return err(n, format!("`i` frame {frame} is before the frame {seg_frame} this part starts at"));
                }
                if self.inputs.len() > in_from && self.inputs.last().is_some_and(|l| frame <= l.frame) {
                    return err(
                        n,
                        format!(
                            "`i` frames must increase (frame {frame} after {})",
                            self.inputs.last().map_or(0, |l| l.frame)
                        ),
                    );
                }
                let mut b = [0u8; 13];
                for (slot, s) in b.iter_mut().zip(&f[2..]) {
                    if s.len() != 2 {
                        return err(n, format!("{s:?}: a byte is two hex digits"));
                    }
                    *slot =
                        u8::from_str_radix(s, 16).or_else(|_| err(n, format!("{s:?}: a byte is two hex digits")))?;
                }
                let mut inputs = [0; 4];
                let mut analog = [0; 8];
                inputs.copy_from_slice(&b[..4]);
                let (dips, dials) = if model3 { (b[4], 5) } else { (0, 4) };
                analog.copy_from_slice(&b[dials..dials + 8]);
                self.inputs.push(InputAt { frame, inputs, dips, analog });
            }
            "h" => {
                if f.len() != 3 {
                    return err(n, "`h FRAME HASH`");
                }
                let frame = number(f[1], n, "a frame")?;
                if frame < seg_frame {
                    return err(n, format!("`h` frame {frame} is before the frame {seg_frame} this part starts at"));
                }
                if self.hashes.len() > h_from && self.hashes.last().is_some_and(|l| frame <= l.0) {
                    return err(n, "`h` frames must increase");
                }
                self.hashes.push((frame, hash(f[2], n)?));
            }
            "e" => {
                if f.len() < 5 || f[2] != "f" {
                    return err(n, "`e WALL f FRAME TEXT`");
                }
                let frame = number(f[3], n, "a frame")?;
                if frame < seg_frame {
                    return err(n, format!("`e` frame {frame} is before the frame {seg_frame} this part starts at"));
                }
                if self.events.len() > ev_from && self.events.last().is_some_and(|l| frame < l.frame) {
                    return err(n, "`e` frames must not go back");
                }
                let text = f[4..].join(" ");
                match PlayerEvent::parse(&text) {
                    Ok(PlayerEvent::Cheat { .. }) if version < 3 => {
                        return err(n, "`cheat` events are in version 3 recordings, not version 2");
                    }
                    Ok(_) => {}
                    Err(m) => return err(n, m),
                }
                self.events.push(Event { wall: seconds(f[1], n)?, frame, text });
            }
            "x" => {
                if f.len() < 3 {
                    return err(n, "`x FRAME HASH [steps N] [wall S]`");
                }
                let mut end = End {
                    frame: if f[1] == "-" { None } else { Some(number(f[1], n, "a frame")?) },
                    hash: if f[2] == "-" { None } else { Some(hash(f[2], n)?) },
                    ..End::default()
                };
                let mut rest = f[3..].chunks(2);
                for kv in &mut rest {
                    match kv {
                        ["steps", v] => end.steps = Some(number(v, n, "steps")?),
                        ["wall", v] => end.wall = Some(seconds(v, n)?),
                        _ => return err(n, format!("`x`: {:?} is not `steps N` or `wall S`", kv.join(" "))),
                    }
                }
                if end.frame.is_none() && end.steps.is_none() {
                    return err(n, "`x -` needs `steps N`");
                }
                self.end = Some(end);
            }
            "l" => {
                if version < 2 {
                    return err(n, "`l` (a state loaded) is in version 2 recordings, not version 1");
                }
                if f.len() != 7 || f[3] != "frame" || f[5] != "hash" {
                    return err(n, "`l AT FILE frame F hash H`");
                }
                let at = number(f[1], n, "a frame")?;
                let mut reach = seg_frame;
                if self.events.len() > ev_from {
                    reach = reach.max(self.events.last().map_or(0, |e| e.frame));
                }
                if self.inputs.len() > in_from {
                    reach = reach.max(self.inputs.last().map_or(0, |i| i.frame));
                }
                if self.hashes.len() > h_from {
                    reach = reach.max(self.hashes.last().map_or(0, |h| h.0));
                }
                if at < reach {
                    return err(n, format!("`l` at frame {at}, but the lines before it reach frame {reach}"));
                }
                let load = Load {
                    at,
                    file: plain_file(f[2]).or_else(|m| err(n, m))?,
                    frame: number(f[4], n, "a frame")?,
                    hash: hash_str(f[6]).or_else(|m| err(n, m))?,
                    inputs_from: self.inputs.len(),
                    hashes_from: self.hashes.len(),
                    events_from: self.events.len(),
                };
                self.loads.push(load);
            }
            other => return err(n, format!("unknown line {other:?} (i, h, e, l or x)")),
        }
        Ok(())
    }

    /// The header value of `key`, if there is one.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.header.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: &str) {
        match self.header.iter_mut().find(|(k, _)| k == key) {
            Some(h) => h.1 = value.to_string(),
            None => self.header.push((key.to_string(), value.to_string())),
        }
    }

    /// Whether it runs from power-on and never loads a state (what a tour is).
    pub fn from_power_on(&self) -> bool {
        self.start_state().is_none() && self.loads.is_empty()
    }

    /// The saved state it starts from, if it does not start at power-on.
    pub fn start_state(&self) -> Option<StartState> {
        parse_start(self.get("start")?).ok().flatten()
    }

    /// The runs of frames between the start and the loads, in order.
    pub fn segments(&self) -> Vec<Segment> {
        let end = self.frames();
        let mut v = Vec::new();
        let mut begin = (None, self.start_state().map_or(0, |s| s.frame), 0, 0, 0);
        for (k, l) in self.loads.iter().enumerate() {
            v.push(Segment {
                load: begin.0,
                frame: begin.1,
                until: l.at,
                inputs: begin.2..l.inputs_from,
                hashes: begin.3..l.hashes_from,
                events: begin.4..l.events_from,
            });
            begin = (Some(k), l.frame, l.inputs_from, l.hashes_from, l.events_from);
        }
        v.push(Segment {
            load: begin.0,
            frame: begin.1,
            until: end.max(begin.1),
            inputs: begin.2..self.inputs.len(),
            hashes: begin.3..self.hashes.len(),
            events: begin.4..self.events.len(),
        });
        v
    }

    /// Frames the machine runs in all, the loads' jumps left out.
    pub fn frames_run(&self) -> u64 {
        self.segments().iter().map(|s| s.until.saturating_sub(s.frame)).sum()
    }

    /// The EEPROM file's name if the recording keeps one (`eeprom file NAME`).
    pub fn eeprom_file(&self) -> Option<&str> {
        self.get("eeprom")?.strip_prefix("file ").map(str::trim)
    }

    /// Frames the recording covers: the `x` line's, else the last hash's
    /// (a crash cut it), else past the last input.
    pub fn frames(&self) -> u64 {
        // Only the last run's lines count (a load starts a new one).
        let (in_from, h_from) = self.loads.last().map_or((0, 0), |l| (l.inputs_from, l.hashes_from));
        self.end
            .as_ref()
            .and_then(|e| e.frame)
            .or_else(|| self.hashes.get(h_from..)?.last().map(|h| h.0))
            .or_else(|| self.inputs.get(in_from..)?.last().map(|i| i.frame + 1))
            .or_else(|| self.loads.last().map(|l| l.frame))
            .or_else(|| self.start_state().map(|s| s.frame))
            .unwrap_or(0)
    }

    /// The last state hash it holds: the end's, else the last `h`'s.
    pub fn final_hash(&self) -> Option<(u64, u64)> {
        match &self.end {
            Some(End { frame: Some(f), hash: Some(h), .. }) => Some((*f, *h)),
            _ => self.hashes.last().copied(),
        }
    }

    /// The lowest version that can hold it: 1 for a power-on recording that
    /// loads no state, 2 with a start state or a load, 3 with a `cheat` event,
    /// 4 of a Model 3 set.
    pub fn version(&self) -> u32 {
        if self.is_model3() {
            4
        } else if self.events.iter().any(|e| matches!(e.parsed(), Ok(PlayerEvent::Cheat { .. }))) {
            3
        } else if self.loads.is_empty() && self.start_state().is_none() {
            1
        } else {
            2
        }
    }

    /// The text of the recording.
    pub fn text(&self) -> String {
        let version = self.version();
        let mut s = format!("remodel-recording {version}\ngame {}\n", self.game);
        for (k, v) in &self.header {
            let _ = writeln!(s, "{k} {v}");
        }
        s.push_str("---\n");
        // Each run of lines (after the start or a load): inputs, hashes and
        // events in frame order, as played.
        for seg in self.segments() {
            if let Some(l) = seg.load.map(|k| &self.loads[k]) {
                let _ = writeln!(s, "{}", load_line(l.at, &l.file, l.frame, l.hash));
            }
            let (inputs, hashes, events) =
                (&self.inputs[seg.inputs], &self.hashes[seg.hashes], &self.events[seg.events]);
            let (mut ii, mut hi, mut ei) = (0, 0, 0);
            loop {
                let i = inputs.get(ii).map(|x| x.frame);
                let h = hashes.get(hi).map(|x| x.0);
                let e = events.get(ei).map(|x| x.frame);
                let Some(next) = [i, h, e].into_iter().flatten().min() else { break };
                if e == Some(next) {
                    let ev = &events[ei];
                    let _ = writeln!(s, "e {:.3} f {} {}", ev.wall, ev.frame, ev.text);
                    ei += 1;
                } else if h == Some(next) {
                    let _ = writeln!(s, "{}", hash_line(next, hashes[hi].1));
                    hi += 1;
                } else {
                    s.push_str(&inputs[ii].line(self.is_model3()));
                    s.push('\n');
                    ii += 1;
                }
            }
        }
        if let Some(e) = &self.end {
            s.push_str(&end_line(e));
            s.push('\n');
        }
        s
    }

    /// A recording of `script` from power-on: its bytes for each frame of
    /// `length`. Err for a script a recording cannot hold (a poke, a gun
    /// read through counters).
    pub fn from_script(
        game: &str,
        build: &str,
        controls: &Controls,
        script: &InputScript,
        length: Length,
    ) -> Result<Recording, String> {
        let mut r = Recording::new(game, build);
        let frames = match length {
            Length::Frames(n) => n,
            // Held to the script's last frame, then back at rest.
            Length::Steps(_) => script.last_frame() + 2,
        };
        let mut last = None;
        for frame in 0..frames {
            let (inputs, analog) = script.frame_bytes(frame, controls)?;
            if last != Some((inputs, analog)) {
                r.inputs.push(InputAt { frame, inputs, dips: 0, analog });
                last = Some((inputs, analog));
            }
        }
        r.end = Some(match length {
            Length::Frames(n) => End { frame: Some(n), ..End::default() },
            Length::Steps(n) => End { steps: Some(n), ..End::default() },
        });
        Ok(r)
    }

    /// The tour line (`LABEL|LENGTH|INPUT`) a recording from power-on with the
    /// factory EEPROM is; the flag says whether the game has a gun whose aim
    /// the line does not hold.
    pub fn to_tour(&self, label: &str, controls: &Controls) -> Result<(String, bool), String> {
        if !self.from_power_on() {
            return Err("only a recording from power-on that loads no state is a tour (this one starts from a saved state or loads one)".into());
        }
        if self.get("eeprom").is_some_and(|e| e != "factory") {
            return Err("a tour runs with the EEPROM as the board is made; this recording keeps another".into());
        }
        let end = self.end.clone().unwrap_or_default();
        let frames = match (end.frame, end.steps) {
            (Some(f), _) => f,
            (None, _) => self.inputs.last().map_or(0, |i| i.frame) + 1,
        };
        let mut rec = Recorder::default();
        let mut at = idle_bytes(controls);
        let mut next = 0;
        for frame in 0..frames {
            while self.inputs.get(next).is_some_and(|i| i.frame <= frame) {
                at = (self.inputs[next].inputs, self.inputs[next].analog);
                next += 1;
            }
            rec.sample(frame, controls, &at.0, &at.1);
        }
        let length = match end.steps {
            Some(n) => n.to_string(),
            None => format!("{}f", frames.max(1)),
        };
        Ok((format!("{label}|{length}|{}", rec.terms().join(",")), !controls.guns.is_empty()))
    }

    /// The bytes for `frame`, advancing `cursor` (start it at 0 and ask for
    /// frames in order): what the last `i` line at or before it set.
    pub fn inputs_at(&self, cursor: &mut usize, frame: u64, controls: &Controls) -> ([u8; 4], [u8; 8]) {
        inputs_in(&self.inputs, cursor, frame, controls)
    }

    /// The events, a line each (`  frame F  menu open  [host]`), the ones an
    /// exact replay applies marked `machine`; the first 40 and a count of the rest.
    fn event_listing(&self) -> String {
        let mut s = String::new();
        let mut ignored_kinds = 0;
        for (k, e) in self.events.iter().enumerate() {
            let (kind, name) = match e.parsed() {
                Ok(p) if p.changes_machine() => ("machine", p.text()),
                Ok(PlayerEvent::Other(t)) => {
                    ignored_kinds += 1;
                    ("unknown, ignored", t)
                }
                Ok(p) => ("host", p.text()),
                Err(_) => ("unreadable", e.text.clone()),
            };
            if k < 40 {
                let _ = writeln!(s, "  f {:<7} {:>8.3}s  {name}  [{kind}]", e.frame, e.wall);
            }
        }
        if self.events.len() > 40 {
            let _ = writeln!(s, "  ... {} more", self.events.len() - 40);
        }
        if ignored_kinds > 0 {
            let _ = writeln!(s, "  ({ignored_kinds} events of kinds this build does not know)");
        }
        s
    }

    /// A few lines about it, for `recording info`.
    pub fn info(&self) -> String {
        let mut s = format!("game          {}\n", self.game);
        for (k, v) in &self.header {
            let _ = writeln!(s, "{k:<13} {v}");
        }
        let frames = self.frames();
        let run = self.frames_run();
        let _ = writeln!(
            s,
            "frames        {run} run ({:.1} s of game time), ending at game frame {frames}",
            run as f64 / self.fps()
        );
        if let Some(st) = self.start_state() {
            let _ = writeln!(s, "starts from   {} at frame {}", st.file, st.frame);
        }
        for l in &self.loads {
            let _ =
                writeln!(s, "load          {} as frame {} was to run, at frame {} afterwards", l.file, l.at, l.frame);
        }
        let _ = writeln!(s, "input changes {}", self.inputs.len());
        let _ = writeln!(s, "events        {}", self.events.len());
        s.push_str(&self.event_listing());
        let _ = writeln!(s, "hashes        {}", self.hashes.len());
        match &self.end {
            Some(e) => {
                let _ = writeln!(
                    s,
                    "end           frame {}, hash {}{}{}",
                    e.frame.map_or("-".to_string(), |f| f.to_string()),
                    e.hash.map_or("none".to_string(), |h| format!("{h:016x}")),
                    e.steps.map_or(String::new(), |n| format!(", after {n} instructions")),
                    e.wall.map_or(String::new(), |w| format!(", {w:.1} s of wall time")),
                );
            }
            None => s.push_str("end           none (cut short, perhaps a crash: the last hash is its end)\n"),
        }
        s
    }
}

/// [`Recording::inputs_at`] over one run of `i` lines (`Segment::inputs`).
pub fn inputs_in(inputs: &[InputAt], cursor: &mut usize, frame: u64, controls: &Controls) -> ([u8; 4], [u8; 8]) {
    while inputs.get(*cursor + 1).is_some_and(|i| i.frame <= frame) {
        *cursor += 1;
    }
    match inputs.get(*cursor) {
        Some(i) if i.frame <= frame => (i.inputs, i.analog),
        _ => idle_bytes(controls),
    }
}

/// A Model 3 set's bytes for `frame` over one run of `i` lines, as
/// [`inputs_in`]: None before the first (a recorder writes one where each
/// run begins).
pub fn model3_inputs_in(inputs: &[InputAt], cursor: &mut usize, frame: u64) -> Option<InputAt> {
    while inputs.get(*cursor + 1).is_some_and(|i| i.frame <= frame) {
        *cursor += 1;
    }
    inputs.get(*cursor).filter(|i| i.frame <= frame).copied()
}

/// The `l` line for a state loaded as frame `at` was to run.
pub fn load_line(at: u64, file: &str, frame: u64, hash: u64) -> String {
    format!("l {at} {file} frame {frame} hash {hash:016x}")
}

/// The `start` header value for a saved state.
pub fn start_state_value(file: &str, frame: u64, hash: u64) -> String {
    format!("state {file} frame {frame} hash {hash:016x}")
}

/// The `i` line for `frame`'s bytes.
pub fn input_line(frame: u64, inputs: &[u8; 4], analog: &[u8; 8]) -> String {
    let mut s = format!("i {frame}");
    for b in inputs.iter().chain(analog) {
        let _ = write!(s, " {b:02x}");
    }
    s
}

/// The `i` line for `frame`'s bytes of a Model 3 set.
pub fn model3_input_line(frame: u64, switches: &[u8; 4], dips: u8, dials: &[u8; 8]) -> String {
    let mut s = format!("i {frame}");
    for b in switches.iter().chain([&dips]).chain(dials) {
        let _ = write!(s, " {b:02x}");
    }
    s
}

/// The `h` line for the state hash as `frame` starts.
pub fn hash_line(frame: u64, hash: u64) -> String {
    format!("h {frame} {hash:016x}")
}

/// The `x` line.
pub fn end_line(e: &End) -> String {
    let mut s = format!(
        "x {} {}",
        e.frame.map_or("-".to_string(), |f| f.to_string()),
        e.hash.map_or("-".to_string(), |h| format!("{h:016x}"))
    );
    if let Some(n) = e.steps {
        let _ = write!(s, " steps {n}");
    }
    if let Some(w) = e.wall {
        let _ = write!(s, " wall {w:.1}");
    }
    s
}

/// How long a recording made from a script runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Frames(u64),
    /// i960 instructions, as `remodel run`'s (the benchmark's way).
    Steps(u64),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Model 3 set's recording: version 4, its board in the header, 13
    /// bytes a line, and the text read back is the same.
    #[test]
    fn a_model_3_recording_reads_back() {
        let start = start_state_value("a.start.save", 0, 7);
        let mut r = Recording::model3("scuda", "remodel test", &start);
        let at = InputAt { frame: 0, inputs: [1, 2, 3, 4], dips: 5, analog: [6, 7, 8, 9, 10, 11, 12, 13] };
        r.inputs = vec![at, InputAt { frame: 9, dips: 0, ..at }];
        r.hashes = vec![(0, 7)];
        r.end = Some(End { frame: Some(120), hash: Some(8), ..End::default() });
        let text = r.text();
        assert!(text.starts_with("remodel-recording 4\ngame scuda\n"), "{text}");
        assert!(text.contains("\ni 0 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d\n"), "{text}");
        let back = Recording::parse(&text).unwrap();
        assert_eq!(back, r);
        assert!(back.is_model3() && back.check_timing().is_ok() && back.info().contains("120 run (2.0 s"));
        let mut cursor = 0;
        assert_eq!(model3_inputs_in(&back.inputs, &mut cursor, 8), Some(at));
        assert_eq!(model3_inputs_in(&back.inputs, &mut cursor, 50).unwrap().frame, 9);
        // A Model 2 line in it, its board in an older version, a board not known.
        assert!(Recording::parse(&text.replace(" 0d\n", "\n")).is_err());
        assert!(Recording::parse(&text.replace("recording 4", "recording 3")).is_err());
        assert!(Recording::parse(&text.replace("board model3", "board model9")).is_err());
    }

    fn game() -> &'static romset::Game {
        romset::games::find("topskatr").unwrap()
    }

    fn sample() -> Recording {
        let g = game();
        let script = InputScript::parse("coin-start,curving=0x60@1400-1410", &g.controls).unwrap();
        let mut r = Recording::from_script(g.id, "remodel test", &g.controls, &script, Length::Frames(1500)).unwrap();
        r.hashes = vec![(0, 1), (600, 0x7f02_7525_1269_648e), (1200, 3)];
        r.events.push(Event { wall: 1.5, frame: 700, text: "menu open".into() });
        r.end.as_mut().unwrap().hash = Some(0xabc);
        r.end.as_mut().unwrap().wall = Some(2.5);
        r
    }

    #[test]
    fn text_round_trips() {
        let r = sample();
        let back = Recording::parse(&r.text()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.text(), r.text());
    }

    #[test]
    fn a_tour_survives_a_recording() {
        let g = game();
        // In the form `--record-tour` writes: terms in order of their first frame.
        let tour = "t|1500f|coin1@1100-1104,start@1250-1254,curving=0x60@1400-1410";
        let items = tour.splitn(3, '|').nth(2).unwrap();
        let script = InputScript::parse(items, &g.controls).unwrap();
        let r = Recording::from_script(g.id, "b", &g.controls, &script, Length::Frames(1500)).unwrap();
        let (back, _) = Recording::parse(&r.text()).unwrap().to_tour("t", &g.controls).unwrap();
        assert_eq!(back, tour);
        // And again.
        let again = tour.splitn(3, '|').nth(2).unwrap();
        assert_eq!(back.splitn(3, '|').nth(2).unwrap(), again);
    }

    #[test]
    fn a_recording_cut_short_is_read_to_its_last_hash() {
        let text = sample().text();
        let cut: String = text.lines().filter(|l| !l.starts_with("x ")).collect::<Vec<_>>().join("\n") + "\n";
        let r = Recording::parse(&cut).unwrap();
        assert!(r.end.is_none());
        assert_eq!(r.frames(), 1200);
        assert_eq!(r.final_hash(), Some((1200, 3)));
    }

    #[test]
    fn malformed_files_are_errors() {
        let ok = sample().text();
        let bad = [
            String::new(),
            "hello\n".into(),
            "remodel-recording 4\ngame x\n---\n".into(),
            "remodel-recording 5\ngame x\n---\n".into(),
            "remodel-recording 1\n---\n".into(),
            "remodel-recording 1\ngame topskatr\n".into(),
            ok.replace("i 1100", "i zz"),
            ok.replace("h 600 7f0275251269648e", "h 600 7f02"),
            ok.replace("h 600", "h 1500"),
            ok.replacen("i 0 ff", "i 0 f", 1),
            ok.replace("x 1500", "q 1500"),
            format!("{ok}i 2000 ff ff ff ff 80 80 80 80 80 80 80 80\n"),
            ok.replace("e 1.500 f 700 menu open", "e 1.5 700 menu open"),
            ok.replace("wall 2.5", "wall soon"),
        ];
        for (n, b) in bad.iter().enumerate() {
            assert!(Recording::parse(b).is_err(), "bad file {n} was accepted:\n{b}");
        }
    }

    #[test]
    fn every_prefix_of_a_recording_reads_or_errors_but_never_panics() {
        let text = sample().text();
        for n in 0..=text.len() {
            if text.is_char_boundary(n) {
                let _ = Recording::parse(&text[..n]);
            }
        }
        // A last line cut mid-way is an error, not a short hash or byte list.
        for cut in ["h 1800 7f02", "i 1600 ff ff ff", "i 16"] {
            let t = format!("{}{cut}", text.replace("x 1500 0000000000000abc wall 2.5\n", ""));
            assert!(Recording::parse(&t).is_err(), "{cut}");
        }
    }

    #[test]
    fn guns_read_through_counters_and_pokes_are_refused() {
        let g = game();
        let script = InputScript::parse("poke=0x100:1@5-6", &g.controls).unwrap();
        assert!(Recording::from_script(g.id, "b", &g.controls, &script, Length::Frames(10)).is_err());
    }

    #[test]
    fn a_steps_recording_keeps_its_length() {
        let g = game();
        let script = InputScript::parse("coin-start", &g.controls).unwrap();
        let r = Recording::from_script(g.id, "b", &g.controls, &script, Length::Steps(600_000_000)).unwrap();
        let back = Recording::parse(&r.text()).unwrap();
        assert_eq!(back.end.as_ref().unwrap().steps, Some(600_000_000));
        let (tour, _) = back.to_tour("bench", &g.controls).unwrap();
        assert_eq!(tour, "bench|600000000|coin1@1100-1104,start@1250-1254");
    }

    /// A recording that starts from a state and loads two: the second load
    /// goes back in game frames.
    fn with_loads() -> Recording {
        let g = game();
        let mut r = sample();
        r.set("start", &start_state_value("n.start.save", 500, 0x11));
        r.inputs.clear();
        r.hashes.clear();
        r.events.clear();
        let idle = idle_bytes(&g.controls);
        let at = |frame| InputAt { frame, inputs: idle.0, dips: 0, analog: idle.1 };
        r.inputs.push(at(500));
        r.hashes.push((600, 7));
        r.loads.push(Load {
            at: 900,
            file: "n.load1.save".into(),
            frame: 400,
            hash: 0x22,
            inputs_from: 1,
            hashes_from: 1,
            events_from: 0,
        });
        r.inputs.push(at(400));
        r.hashes.push((600, 8));
        r.events.push(Event { wall: 2.0, frame: 450, text: "menu open".into() });
        r.loads.push(Load {
            at: 700,
            file: "n.load2.save".into(),
            frame: 400,
            hash: 0x33,
            inputs_from: 2,
            hashes_from: 2,
            events_from: 1,
        });
        r.inputs.push(at(400));
        r.end = Some(End { frame: Some(650), hash: Some(9), steps: None, wall: None });
        r
    }

    #[test]
    fn a_start_state_and_loads_round_trip() {
        let r = with_loads();
        let text = r.text();
        assert!(text.starts_with("remodel-recording 2\n"));
        assert!(text.contains("start state n.start.save frame 500 hash 0000000000000011\n"));
        assert!(text.contains("l 900 n.load1.save frame 400 hash 0000000000000022\n"));
        let back = Recording::parse(&text).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.text(), text);
        assert!(!back.from_power_on());
        let s = back.segments();
        assert_eq!(s.len(), 3);
        assert_eq!(
            (s[0].frame, s[0].until, s[1].frame, s[1].until, s[2].frame, s[2].until),
            (500, 900, 400, 700, 400, 650)
        );
        assert_eq!(back.frames_run(), 400 + 300 + 250);
        assert_eq!(back.start_state().unwrap().frame, 500);
        assert!(back.info().contains("load          n.load1.save"));
        assert!(back.to_tour("t", &game().controls).is_err());
    }

    #[test]
    fn a_recording_without_either_is_still_version_1() {
        let text = sample().text();
        assert!(text.starts_with("remodel-recording 1\n"));
        // A start state or a load in a version 1 file is an error, not ignored.
        let v1 = with_loads().text().replacen("remodel-recording 2", "remodel-recording 1", 1);
        assert!(Recording::parse(&v1).is_err());
        let v1 = v1.replacen("start state n.start.save frame 500 hash 0000000000000011", "start power-on", 1);
        let e = Recording::parse(&v1).unwrap_err();
        assert!(e.msg.contains("version 2"), "{e}");
    }

    #[test]
    fn malformed_starts_and_loads_are_errors() {
        let ok = with_loads().text();
        let bad = [
            ok.replace("start state n.start.save frame 500", "start state n.start.save frame x"),
            ok.replace("n.start.save", "../n.start.save"),
            ok.replace("n.load1.save", "a/b.save"),
            ok.replace("start state n.start.save frame 500 hash 0000000000000011", "start state n.start.save"),
            ok.replace("hash 0000000000000022", "hash 22"),
            ok.replace("l 900 n.load1.save frame 400", "l 900 n.load1.save"),
            ok.replace("l 900", "l 100"),
            ok.replace("l 700", "l 399"),
            // A frame before where the part starts.
            ok.replace("h 600 0000000000000007", "h 100 0000000000000007"),
            // Frames still increase within a part.
            ok.replacen("i 400 ", "i 400 ff ff ff ff 80 80 80 80 80 80 80 80\ni 400 ", 1),
        ];
        for (n, b) in bad.iter().enumerate() {
            assert!(Recording::parse(b).is_err(), "bad file {n} was accepted:\n{b}");
        }
    }

    #[test]
    fn every_prefix_of_a_recording_with_loads_reads_or_errors() {
        let text = with_loads().text();
        for n in 0..=text.len() {
            if text.is_char_boundary(n) {
                let _ = Recording::parse(&text[..n]);
            }
        }
        // Cut inside an `l` line: an error, not a short hash.
        let cut = text.find("l 700").unwrap();
        for extra in [8, 20, 40, 49] {
            assert!(Recording::parse(&text[..cut + extra]).is_err(), "{extra}");
        }
    }

    /// A recording with every kind of player event, one cheat among them.
    fn with_events() -> Recording {
        let mut r = sample();
        let ev = |wall: f64, frame: u64, text: &str| Event { wall, frame, text: text.into() };
        r.events = vec![
            ev(1.0, 100, "menu open"),
            ev(1.1, 100, "set exact=true"),
            ev(1.2, 100, "set look_tuning=a%20b%23c%25"),
            ev(1.3, 100, "menu close"),
            ev(2.0, 300, "fullscreen on"),
            ev(2.5, 300, "window 1280x720"),
            ev(3.0, 700, "save slot=3"),
            ev(3.5, 800, "load slot=3"),
            ev(4.0, 900, "load"),
            ev(5.0, 1000, "cheat free-play=on"),
            ev(6.0, 1300, "cheat free-play=off"),
            ev(7.0, 1400, "reset"),
            ev(7.5, 1400, "somethingnew a b"),
        ];
        r
    }

    #[test]
    fn events_round_trip_and_a_cheat_makes_version_3() {
        let r = with_events();
        let text = r.text();
        assert!(text.starts_with("remodel-recording 3\n"), "{text}");
        let back = Recording::parse(&text).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.text(), text);
        let kinds: Vec<_> = back.events.iter().map(|e| e.parsed().unwrap()).collect();
        assert_eq!(kinds[0], PlayerEvent::Menu(true));
        assert_eq!(kinds[2], PlayerEvent::Set { key: "look_tuning".into(), value: "a b#c%".into() });
        assert_eq!(kinds[9], PlayerEvent::Cheat { name: "free-play".into(), on: true });
        assert_eq!(kinds[12], PlayerEvent::Other("somethingnew a b".into()));
        assert_eq!(kinds.iter().filter(|k| k.changes_machine()).count(), 2);
        for k in &kinds {
            assert_eq!(&PlayerEvent::parse(&k.text()).unwrap(), k);
        }
        let info = back.info();
        assert!(info.contains("cheat free-play=on  [machine]") && info.contains("menu open  [host]"), "{info}");
        assert!(info.contains("1 events of kinds this build does not know"), "{info}");
        // Without the cheats it is version 1, as 0.19.0 wrote and reads it.
        let mut plain = r.clone();
        plain.events.retain(|e| !e.text.starts_with("cheat"));
        assert!(plain.text().starts_with("remodel-recording 1\n"));
        // A cheat in a version 2 file is an error naming the version.
        let v2 = text.replacen("remodel-recording 3", "remodel-recording 2", 1);
        assert!(Recording::parse(&v2).unwrap_err().msg.contains("version 3"));
        // Newer versions are refused with a clear message.
        let v5 = text.replacen("remodel-recording 3", "remodel-recording 5", 1);
        assert!(Recording::parse(&v5).unwrap_err().msg.contains("versions 1 to 4"));
    }

    #[test]
    fn event_text_never_starts_a_comment() {
        for v in ["a #b", "x # y", "#", "50%", "tab\there", "line\nbreak", "ünï cöde #"] {
            let e = PlayerEvent::Set { key: "k".into(), value: v.into() };
            let t = e.text();
            assert!(!t.contains('#') && !t.contains('\n') && !t.contains('\t'), "{t}");
            let rec = Recording {
                game: "g".into(),
                events: vec![Event { wall: 0.0, frame: 0, text: t }],
                ..Default::default()
            };
            let back = Recording::parse(&rec.text()).unwrap();
            assert_eq!(back.events[0].parsed().unwrap(), e);
        }
        assert!(unescape_value("%4").is_err() && unescape_value("%zz").is_err());
    }

    #[test]
    fn malformed_events_are_errors() {
        let ok = with_events().text();
        let bad = [
            ok.replace("menu open", "menu sideways"),
            ok.replace("set exact=true", "set exact"),
            ok.replace("set exact=true", "set =true"),
            ok.replace("set exact=true", "set Exact=true"),
            ok.replace("a%20b", "a%2"),
            ok.replace("fullscreen on", "fullscreen"),
            ok.replace("window 1280x720", "window 1280"),
            ok.replace("window 1280x720", "window axb"),
            ok.replace("save slot=3", "save"),
            ok.replace("save slot=3", "save slot=x"),
            ok.replace("load slot=3", "load 3"),
            ok.replace("cheat free-play=on", "cheat free-play"),
            ok.replace("cheat free-play=on", "cheat free-play=maybe"),
            ok.replace("cheat free-play=on", "cheat =on"),
            ok.replace("cheat free-play=on", "cheat a/b=on"),
            ok.replace("reset\n", "reset now\n"),
            // Frames go back within a part.
            ok.replace("e 2.000 f 300 fullscreen", "e 2.000 f 50 fullscreen"),
            ok.replace("e 3.000 f 700 save", "e 3.000 f 99 save"),
            ok.replace("e 1.000 f 100 menu open", "e 1.000 menu open"),
        ];
        for (n, b) in bad.iter().enumerate() {
            assert!(Recording::parse(b).is_err(), "bad file {n} was accepted:\n{b}");
        }
    }

    #[test]
    fn every_prefix_of_a_recording_with_events_reads_or_errors() {
        let text = with_events().text();
        for n in 0..=text.len() {
            if text.is_char_boundary(n) {
                let _ = Recording::parse(&text[..n]);
            }
        }
        // Cut inside `cheat NAME=on`: an error, never a half event.
        let cut = text.find("cheat free-play=on").unwrap();
        for extra in ["cheat free-play=o".len(), "cheat free-play".len(), "cheat ".len()] {
            assert!(Recording::parse(&text[..cut + extra]).is_err(), "{extra}");
        }
    }

    #[test]
    fn events_across_loads_belong_to_their_part() {
        let mut r = with_loads();
        // Part 1 (frames 500 to 900): an event at 600. Part 2 (from 400): a cheat at 400, and an event at 450.
        let first = Event { wall: 1.0, frame: 600, text: "menu open".into() };
        let cheat = Event { wall: 2.0, frame: 400, text: "cheat free-play=on".into() };
        r.events.insert(0, first);
        r.events.insert(1, cheat);
        r.loads[0].events_from = 1;
        r.loads[1].events_from = 3;
        let text = r.text();
        let back = Recording::parse(&text).unwrap();
        assert_eq!(back, r);
        let s = back.segments();
        assert_eq!((s[0].events.clone(), s[1].events.clone(), s[2].events.clone()), (0..1, 1..3, 3..3));
        // An event of the earlier part past the load's frame, or one before its own part's start.
        assert!(Recording::parse(&text.replace("e 1.000 f 600", "e 1.000 f 950")).is_err());
        assert!(Recording::parse(&text.replace("e 2.000 f 400", "e 2.000 f 399")).is_err());
    }

    #[test]
    fn inputs_at_follows_the_last_change() {
        let g = game();
        let r = sample();
        let mut c = 0;
        assert_eq!(r.inputs_at(&mut c, 0, &g.controls), idle_bytes(&g.controls));
        let at1100 = r.inputs_at(&mut c, 1100, &g.controls);
        assert_ne!(at1100, idle_bytes(&g.controls));
        assert_eq!(r.inputs_at(&mut c, 1103, &g.controls), at1100);
        assert_eq!(r.inputs_at(&mut c, 1105, &g.controls), idle_bytes(&g.controls));
    }

    /// Model 2A's timing changed: its recordings say which they were made
    /// with, and older ones are refused.
    #[test]
    fn a_recording_from_before_a_games_timing_changed_is_refused() {
        let new = Recording::new("srallyc", "reModel test");
        assert_eq!(new.get("timing"), Some("1"));
        assert_eq!(Recording::parse(&new.text()).unwrap().check_timing(), Ok(()));
        let old = Recording::parse(&new.text().replace("timing 1\n", "")).unwrap();
        assert!(old.check_timing().unwrap_err().contains("older reModel"));
        let other = Recording::new("topskatr", "reModel test");
        assert_eq!((other.get("timing"), other.check_timing()), (None, Ok(())));
    }
}
