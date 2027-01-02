//! A game's surround signals (docs/bezels-reference.md, "Surround layers"): which
//! words of the game's memory are its speed, clock and the like, when it is
//! being played, and which output bits drive its lamps, read while the game
//! runs to light a bezel. Per-game text in `crates/romset/src/games/signals/`,
//! one line each:
//!
//! ```text
//! NAME|ADDR:WIDTH[:signed|:float]|SCALE|note                   a level
//! NAME|ADDR:WIDTH[:signed|:float]|SCALE|valid A B|note         a level, absent outside A..B
//! gate[.p1|.p2]|ADDR:WIDTH|OP N [OP N]|note                    the game is being played
//! gate[.p1|.p2]|ADDR:WIDTH|OP N [OP N] & ADDR:WIDTH OP N [OP N]|note   ... while every word holds (up to 4)
//! lamp.NAME|REG|MASK|note                                      an output bit
//! out.NAME|REG|MASK|note
//! event.NAME|derived|-|note                                    an event confirmed for this game
//! ```
//!
//! `NAME` is one of [`LEVELS`] or, for a lamp or output, [`OUTPUTS`].
//! `ADDR` is an address in the game's memory (as in the named-value table,
//! `games/values/`), `WIDTH` is `b`, `w` or `l`. `SCALE` turns the raw word
//! into the signal's 0 to 1:
//!
//! - `LO HI`: `(v - LO) / (HI - LO)` clamped to 0..1, and `HI LO` runs it
//!   downwards (a damage counter that rises, as health). One number `MAX` is
//!   `0 MAX`.
//! - `OP N` (or two of them): 1 where every comparison holds, else 0
//!   (`le 300` for a clock under 5 seconds). `OP` is `eq`, `ne`, `gt`, `ge`,
//!   `lt`, `le`.
//! - `over ADDR:WIDTH`: `v / max`, clamped to 0..1, where `max` is a second
//!   word the game keeps (a health whose full value differs by character or
//!   opponent); absent while `max` is 0. `valid` still tests `v`.
//! - `raw`: the number itself (a gear, a lap).
//! - `field N` or `field ADDR:WIDTH` (`game.position` only): the word is a
//!   place from 1 in a field of that many; 1 reads 1.0 and last 0.0.
//!   `field N from0`: the word counts from 0 (the cars ahead: 0 is first,
//!   N-1 last), for a game that keeps it so.
//!
//! `gate` says the game is being played, not attracting or finished: while
//! the gate lines are present and none holds, no `game.*` level exists (a
//! frame falls back to the controls and the lamps), and `game.playing` is 0.
//! Lines `gate.p1` and `gate.p2` are the two players' own (`game.playing.p1`
//! and `.p2`); any line holding is `game.playing`. Lamps and outputs are
//! never gated: a cabinet's lamps blink in attract. One gate line may test
//! up to [`GATE_TERMS`] words, its terms joined by ` & `
//! (Virtua Striker's is `gate|0x5144b0:l|eq 7 & 0x513c80:l eq 3 & 0x513c84:l ne 0|note`,
//! three terms): the line holds while every term holds, for a game whose play
//! is one word's state and another's together. Separate lines still OR. A level named for a player
//! (`.p1`, `.p2`) is also absent while that player's own gate line (if the table has
//! one) does not hold.
//!
//! An `event.NAME` line (one of [`EVENTS`]) says the game was run and the event
//! seen to fire where its rule says; the event needs its source level in the
//! same table (`event.wipeout` needs `game.wipeout`), and is derived from it
//! by [`EventState`] at each redraw: there is no word of its own. Without the
//! line the game has no such event, whatever its levels.
//!
//! `REG` is the output register (the original Model 2's I/O register N at
//! `0x1C00000 + 2N`, or the 315-5649's port N) and `MASK` the bit or bits of
//! it. `#` starts a comment. Display only: nothing here is read back into
//! the game, and every read is through [`SignalPort`].

use crate::signal_port::SignalPort;

/// The game's levels a bind may name, each 0 to 1 unless its table line says
/// `raw`. A name without the player suffix (`game.health`) is `.p1`.
pub const LEVELS: [&str; 18] = [
    "game.speed",
    "game.rpm",
    "game.gear",
    "game.time_left",
    "game.time_low",
    "game.position",
    "game.lap",
    "game.health.p1",
    "game.health.p2",
    "game.lives.p1",
    "game.lives.p2",
    "game.last_life.p1",
    "game.last_life.p2",
    "game.ammo.p1",
    "game.ammo.p2",
    "game.wins.p1",
    "game.wins.p2",
    "game.wipeout",
];

/// The signals that say a credit is in play: any player, then each.
pub const PLAYING: [&str; 3] = ["game.playing", "game.playing.p1", "game.playing.p2"];

/// The cabinet's lamps and outputs, 0 or 1, as the output register holds them.
pub const OUTPUTS: [&str; 14] = [
    "lamp.start",
    "lamp.start2",
    "lamp.view1",
    "lamp.view2",
    "lamp.view3",
    "lamp.view4",
    "lamp.leader",
    "lamp.danger",
    "lamp.brake",
    "lamp.winner1",
    "lamp.winner2",
    "out.motor1",
    "out.motor2",
    "out.fire",
];

/// The events the surround derives from two samples of a level
/// (docs/bezels-reference.md, "Events"): 0 most of the time, a strength from
/// 0 to 1 for the sample where it fires, which a bind's `decay` makes a
/// shape. An event is derived from a level, and a game has it only when its
/// table says so (an `event.NAME` line, once it was seen to fire in a run).
pub const EVENTS: [&str; 13] = [
    "event.wipeout",
    "event.checkpoint",
    "event.overtaken",
    "event.overtake",
    "event.hit.p1",
    "event.hit.p2",
    "event.life_lost.p1",
    "event.life_lost.p2",
    "event.shot.p1",
    "event.shot.p2",
    "event.lap",
    "event.round_win.p1",
    "event.round_win.p2",
];

/// The level (an index of [`LEVELS`]) each of [`EVENTS`] is derived from.
fn event_source(i: usize) -> usize {
    let at = |n: &str| LEVELS.iter().position(|l| *l == n).unwrap_or(0);
    at(match EVENTS[i] {
        "event.wipeout" => "game.wipeout",
        "event.checkpoint" => "game.time_left",
        "event.overtaken" | "event.overtake" => "game.position",
        // A hit is a fall of health, or where the game has no health bar, of lives (`event_needs`).
        "event.hit.p1" => "game.health.p1",
        "event.hit.p2" => "game.health.p2",
        "event.life_lost.p1" => "game.lives.p1",
        "event.life_lost.p2" => "game.lives.p2",
        "event.shot.p1" => "game.ammo.p1",
        "event.shot.p2" => "game.ammo.p2",
        "event.lap" => "game.lap",
        "event.round_win.p1" => "game.wins.p1",
        _ => "game.wins.p2",
    })
}

/// Whether `t` has what event `i` is derived from: its level, and for a hit
/// the health or the lives.
fn event_has_source(t: &Table, i: usize) -> bool {
    let own = |n: &str| LEVELS.iter().position(|l| *l == n).is_some_and(|l| t.levels[l].is_some());
    match EVENTS[i] {
        "event.hit.p1" => own("game.health.p1") || own("game.lives.p1"),
        "event.hit.p2" => own("game.health.p2") || own("game.lives.p2"),
        _ => t.levels[event_source(i)].is_some(),
    }
}

/// A level must move at least this (of its 0 to 1) to be an event: float noise is not a hit.
const EVENT_EPS: f32 = 0.001;
/// The clock must rise at least this (of its starting value) to be a checkpoint: it falls by 1 a frame.
const CHECKPOINT_MIN: f32 = 0.004;
/// The smallest strength of a hit (the design's floor: a sliver of health still shows).
const HIT_FLOOR: f32 = 0.3;

/// The last sample of each level, for the events' rules. Display only, like
/// everything here: the events are derived on the render side from the levels
/// the table reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventState {
    prev: [Option<f32>; LEVELS.len()],
    prev_raw: [Option<f32>; LEVELS.len()],
    /// Each event's source level and, for a hit, the player's lives level (an index of `LEVELS`), found once.
    src: [usize; EVENTS.len()],
    lives: [usize; EVENTS.len()],
}

impl Default for EventState {
    fn default() -> Self {
        let at = |n: &str| LEVELS.iter().position(|l| *l == n).unwrap_or(0);
        let mut src = [0; EVENTS.len()];
        let mut lives = [0; EVENTS.len()];
        for i in 0..EVENTS.len() {
            src[i] = event_source(i);
            lives[i] = at(if EVENTS[i].ends_with("p1") { "game.lives.p1" } else { "game.lives.p2" });
        }
        EventState { prev: [None; LEVELS.len()], prev_raw: [None; LEVELS.len()], src, lives }
    }
}

/// Whether an event compares the level's word as it is (lives, ammo, laps, wins: whole numbers a
/// table's range could clamp, so that a game set to more lives than the range misses no hit) or as
/// scaled to 0 to 1.
fn event_uses_raw(name: &str) -> bool {
    name.starts_with("event.life_lost")
        || name.starts_with("event.shot")
        || name == "event.lap"
        || name.starts_with("event.round_win")
}

/// A word must move at least this to be an event (they are whole numbers or floats).
const RAW_EPS: f32 = 0.01;

impl EventState {
    /// Forget the last samples (a new game, a state loaded, frames that were
    /// not seen): the next sample fires nothing.
    pub fn reset(&mut self) {
        self.prev = [None; LEVELS.len()];
        self.prev_raw = [None; LEVELS.len()];
    }

    /// The events these levels fire against the last ones, and remember them.
    /// `levels` are as scaled to 0 to 1, `raw` the words they came from. An
    /// event is None where its level is, and 0 on the first sample the level
    /// has (a round starting is not an event). Levels are absent while the
    /// play gate (or the player's own) is closed, so a gate opening is not an
    /// event either.
    pub fn step(
        &mut self,
        levels: &[Option<f32>; LEVELS.len()],
        raw: &[Option<f32>; LEVELS.len()],
    ) -> [Option<f32>; EVENTS.len()] {
        let mut out = [None; EVENTS.len()];
        for (i, slot) in out.iter_mut().enumerate() {
            let hit = EVENTS[i].starts_with("event.hit.");
            let (src, lives) = (self.src[i], self.lives[i]);
            // A hit with no health level reads the lives (a game with no health bar); else the health.
            let src = match (levels[src], hit && levels[lives].is_some()) {
                (Some(_), _) => src,
                (None, true) => lives,
                (None, false) => continue,
            };
            let use_raw = event_uses_raw(EVENTS[i]);
            let (now_s, was_s) = (levels[src], self.prev[src]);
            let (now_r, was_r) = (raw[src], self.prev_raw[src]);
            let strength = match (was_s, now_s) {
                (Some(was), Some(now)) => match EVENTS[i] {
                    "event.wipeout" => (was < 0.5 && now >= 0.5) as u8 as f32,
                    "event.checkpoint" => (was > 0.0 && now - was >= CHECKPOINT_MIN) as u8 as f32,
                    "event.overtaken" => (was - now > EVENT_EPS) as u8 as f32,
                    "event.overtake" => (now - was > EVENT_EPS) as u8 as f32,
                    "event.hit.p1" | "event.hit.p2" => {
                        // A fall of lives is a hit of 1; a fall of health by the share of the bar it was (at least the floor).
                        let life = matches!((self.prev_raw[lives], raw[lives]), (Some(a), Some(b)) if a - b > RAW_EPS);
                        if life {
                            1.0
                        } else if src != lives && was - now > EVENT_EPS {
                            (was - now).clamp(HIT_FLOOR, 1.0)
                        } else {
                            0.0
                        }
                    }
                    _ => {
                        let (was, now) = match (use_raw, was_r, now_r) {
                            (true, Some(w), Some(n)) => (w, n),
                            _ => (was, now),
                        };
                        let eps = if use_raw { RAW_EPS } else { EVENT_EPS };
                        let fell = was - now > eps;
                        let rose = now - was > eps;
                        (match EVENTS[i] {
                            "event.life_lost.p1" | "event.life_lost.p2" | "event.shot.p1" | "event.shot.p2" => fell,
                            _ => rose,
                        }) as u8 as f32
                    }
                },
                _ => 0.0,
            };
            *slot = Some(strength);
        }
        self.prev = *levels;
        self.prev_raw = *raw;
        out
    }
}

/// The name a table or a bind may write `name` as: the one in [`LEVELS`]
/// (`game.health` is `game.health.p1`), if it is one.
pub fn canonical(name: &str) -> &str {
    match name {
        "game.health" => "game.health.p1",
        "game.lives" => "game.lives.p1",
        "game.last_life" => "game.last_life.p1",
        "game.ammo" => "game.ammo.p1",
        "game.wins" => "game.wins.p1",
        n => n,
    }
}

/// How a word's bytes read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Unsigned,
    Signed,
    /// An IEEE single (width 4).
    Float,
}

/// A word of the game's memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    pub addr: u32,
    pub width: usize,
    pub kind: Kind,
}

impl Word {
    /// Its value now, None if outside the game's memory or not a number.
    pub fn read(&self, port: &dyn SignalPort) -> Option<f64> {
        let b = port.signal_ram(self.addr, self.width)?;
        // The word's bytes least significant first, whichever way the board keeps them.
        let mut le = [0u8; 4];
        le[..self.width].copy_from_slice(b.get(..self.width)?);
        if port.big_endian() {
            le[..self.width].reverse();
        }
        let v = match (self.width, self.kind) {
            (4, Kind::Float) => f32::from_le_bytes(le) as f64,
            (1, Kind::Signed) => le[0] as i8 as f64,
            (2, Kind::Signed) => i16::from_le_bytes([le[0], le[1]]) as f64,
            (4, Kind::Signed) => i32::from_le_bytes(le) as f64,
            (1, _) => le[0] as f64,
            (2, _) => u16::from_le_bytes([le[0], le[1]]) as f64,
            _ => u32::from_le_bytes(le) as f64,
        };
        v.is_finite().then_some(v)
    }
}

/// A comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

impl Op {
    fn parse(s: &str) -> Option<Op> {
        Some(match s {
            "eq" => Op::Eq,
            "ne" => Op::Ne,
            "gt" => Op::Gt,
            "ge" => Op::Ge,
            "lt" => Op::Lt,
            "le" => Op::Le,
            _ => return None,
        })
    }

    fn holds(self, v: f64, n: f64) -> bool {
        match self {
            Op::Eq => v == n,
            Op::Ne => v != n,
            Op::Gt => v > n,
            Op::Ge => v >= n,
            Op::Lt => v < n,
            Op::Le => v <= n,
        }
    }
}

/// One or two comparisons that must all hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond(pub Vec<(Op, f64)>);

impl Cond {
    fn parse(words: &[&str]) -> Option<Cond> {
        if words.is_empty() || words.len() > 4 || !words.len().is_multiple_of(2) {
            return None;
        }
        let mut v = Vec::new();
        for p in words.chunks(2) {
            v.push((Op::parse(p[0])?, number(p[1])?));
        }
        Some(Cond(v))
    }

    fn holds(&self, v: f64) -> bool {
        self.0.iter().all(|(op, n)| op.holds(v, *n))
    }
}

/// How a level's word becomes its signal.
#[derive(Clone, Debug, PartialEq)]
pub enum Scale {
    /// `LO HI`: mapped and clamped to 0..1.
    Range(f64, f64),
    /// `OP N`: 0 or 1.
    Test(Cond),
    /// `raw`.
    Raw,
    /// `field N`: a place from 1.
    Field(f64),
    /// `field N from0`: a place counted from 0.
    Field0(f64),
    /// `field ADDR:WIDTH`: the place, and the size of the field in a word.
    FieldWord(Word),
    /// `over ADDR:WIDTH`: the word over a maximum the game keeps in another.
    Over(Word),
}

/// A level: its word, its scale, and the raw values it is valid for.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelDef {
    pub word: Word,
    pub scale: Scale,
    pub valid: Option<(f64, f64)>,
}

/// `lamp.NAME` or `out.NAME`: output register bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampDef {
    /// Its index in [`OUTPUTS`].
    pub which: usize,
    pub reg: usize,
    pub mask: u8,
}

/// The most words one gate line tests (its terms joined by ` & `).
pub const GATE_TERMS: usize = 4;

/// A gate line: words and what each must be, all at once.
#[derive(Clone, Debug, PartialEq)]
pub struct GateDef {
    /// 0: `gate` (any player), 1: `gate.p1`, 2: `gate.p2`.
    pub who: usize,
    /// Each word and its test; the line holds while every one does.
    pub terms: Vec<(Word, Cond)>,
}

impl GateDef {
    /// Whether every term holds now (a word that cannot be read does not).
    fn holds(&self, port: &dyn SignalPort) -> bool {
        self.terms.iter().all(|(w, c)| w.read(port).is_some_and(|v| c.holds(v)))
    }
}

/// What a game offers the surround.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub levels: [Option<LevelDef>; LEVELS.len()],
    pub gates: Vec<GateDef>,
    pub lamps: Vec<LampDef>,
    /// The events the game has: indices of [`EVENTS`].
    pub events: Vec<usize>,
}

/// A table read once: every signal the game has right now (None: it has
/// none, or it is not valid or the game is not being played).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values {
    pub levels: [Option<f32>; LEVELS.len()],
    /// The words the levels were scaled from (the events compare these where a range could clamp them).
    pub raw: [Option<f32>; LEVELS.len()],
    pub playing: [Option<f32>; PLAYING.len()],
    pub outputs: [Option<f32>; OUTPUTS.len()],
    /// Bit `i`: the game has event `EVENTS[i]` (the table says so).
    pub events: u32,
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok().map(f64::from),
        None => s.parse().ok(),
    };
    v.filter(|x: &f64| x.is_finite())
}

/// `ADDR:WIDTH[:signed|:float]`.
fn word(a: &str, bad: &dyn Fn(&str) -> String) -> Result<Word, String> {
    let parts: Vec<&str> = a.split(':').collect();
    let (addr, width) = match parts.as_slice() {
        [ad, w, ..] => (number(ad), ["b", "w", "l"].iter().position(|x| x == w).map(|i| 1usize << i)),
        _ => (None, None),
    };
    let (Some(addr), Some(width)) = (addr, width) else { return Err(bad("want ADDR:b|w|l[:signed|:float]")) };
    if addr.fract() != 0.0 || addr < 0.0 || addr > f64::from(u32::MAX) {
        return Err(bad("ADDR is an address"));
    }
    let kind = match parts.get(2).copied() {
        None => Kind::Unsigned,
        Some("signed") => Kind::Signed,
        Some("float") if width == 4 => Kind::Float,
        _ => return Err(bad("the kind is signed, or float with width l")),
    };
    if parts.len() > 3 {
        return Err(bad("extra ':' fields after the kind (want ADDR:WIDTH[:signed|:float])"));
    }
    Ok(Word { addr: addr as u32, width, kind })
}

/// Parse a game's signal text.
pub fn parse(text: &str) -> Result<Table, String> {
    let mut t = Table::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |why: &str| format!("signals:{}: {why}", n + 1);
        let p: Vec<&str> = line.split('|').map(str::trim).collect();
        if p.len() < 4 {
            return Err(bad("want NAME|A|B|NOTE"));
        }
        let (name, a, b) = (p[0], p[1], p[2]);
        // `valid A B` may sit between the scale and the note.
        let (valid, note) = match p.get(3) {
            Some(v) if v.starts_with("valid ") && p.len() >= 5 => {
                let w: Vec<&str> = v.split_whitespace().collect();
                let (Some(lo), Some(hi)) = (w.get(1).and_then(|s| number(s)), w.get(2).and_then(|s| number(s))) else {
                    return Err(bad("want valid A B"));
                };
                if w.len() != 3 || lo > hi {
                    return Err(bad("want valid A B, A at most B"));
                }
                (Some((lo, hi)), p[4..].join("|"))
            }
            _ => (None, p[3..].join("|")),
        };
        if note.is_empty() {
            return Err(bad("the note says how it was found"));
        }
        if name.starts_with("event.") {
            let Some(i) = EVENTS.iter().position(|e| *e == name) else {
                return Err(bad(&format!("unknown event {name} (known: {})", EVENTS.join(", "))));
            };
            if a != "derived" || b != "-" || valid.is_some() {
                return Err(bad("an event line is event.NAME|derived|-|note"));
            }
            if t.events.contains(&i) {
                return Err(bad(&format!("{name} twice")));
            }
            t.events.push(i);
            continue;
        }
        if let Some(who) = match name {
            "gate" => Some(0),
            "gate.p1" => Some(1),
            "gate.p2" => Some(2),
            _ => None,
        } {
            if valid.is_some() {
                return Err(bad("a gate has no valid range"));
            }
            let want = "a gate wants OP N [OP N] (OP one of eq ne gt ge lt le), more words as & ADDR:WIDTH OP N [OP N]";
            let mut parts = b.split('&');
            let first: Vec<&str> = parts.next().unwrap_or("").split_whitespace().collect();
            let mut terms = vec![(word(a, &bad)?, Cond::parse(&first).ok_or_else(|| bad(want))?)];
            for p in parts {
                let w: Vec<&str> = p.split_whitespace().collect();
                let [addr, test @ ..] = w.as_slice() else {
                    return Err(bad(want));
                };
                terms.push((word(addr, &bad)?, Cond::parse(test).ok_or_else(|| bad(want))?));
            }
            if terms.len() > GATE_TERMS {
                return Err(bad(&format!("a gate line tests at most {GATE_TERMS} words")));
            }
            t.gates.push(GateDef { who, terms });
        } else if name.starts_with("lamp.") || name.starts_with("out.") {
            let Some(which) = OUTPUTS.iter().position(|o| *o == name) else {
                return Err(bad(&format!("unknown {name} (known: {})", OUTPUTS.join(", "))));
            };
            if t.lamps.iter().any(|d| d.which == which) {
                return Err(bad(&format!("{name} twice")));
            }
            let (Some(reg), Some(mask)) = (number(a), number(b)) else { return Err(bad("want REG and MASK numbers")) };
            if reg >= 64.0 || mask == 0.0 || mask > 255.0 || reg.fract() != 0.0 || mask.fract() != 0.0 {
                return Err(bad("REG below 64, MASK one to 0xff"));
            }
            if valid.is_some() {
                return Err(bad("a lamp has no valid range"));
            }
            t.lamps.push(LampDef { which, reg: reg as usize, mask: mask as u8 });
        } else {
            let canon = canonical(name);
            let Some(i) = LEVELS.iter().position(|l| *l == canon) else {
                return Err(bad(&format!(
                    "unknown signal {name} (levels: {}; gate; lamps: {})",
                    LEVELS.join(", "),
                    OUTPUTS.join(", ")
                )));
            };
            if t.levels[i].is_some() {
                return Err(bad(&format!("{canon} twice")));
            }
            let word = word(a, &bad)?;
            let w: Vec<&str> = b.split_whitespace().collect();
            let scale = match w.as_slice() {
                [] => return Err(bad("a scale is wanted")),
                ["raw"] => Scale::Raw,
                ["over", m] => Scale::Over(self::word(m, &bad)?),
                ["over", ..] => return Err(bad("want over ADDR:WIDTH")),
                ["field", f, "from0"] => {
                    if canon != "game.position" {
                        return Err(bad("field is for game.position"));
                    }
                    match number(f) {
                        Some(n) if n >= 2.0 => Scale::Field0(n),
                        _ => return Err(bad("field N from0 wants a number of at least 2")),
                    }
                }
                ["field", f] => {
                    if canon != "game.position" {
                        return Err(bad("field is for game.position"));
                    }
                    match number(f) {
                        Some(n) if n >= 2.0 => Scale::Field(n),
                        Some(_) => return Err(bad("a field has at least 2")),
                        None => Scale::FieldWord(self::word(f, &bad)?),
                    }
                }
                [max] if number(max).is_some() => {
                    let max = number(max).unwrap_or(0.0);
                    if max <= 0.0 {
                        return Err(bad("MAX is above 0"));
                    }
                    Scale::Range(0.0, max)
                }
                [lo, hi] if number(lo).is_some() && number(hi).is_some() => {
                    let (lo, hi) = (number(lo).unwrap_or(0.0), number(hi).unwrap_or(0.0));
                    if lo == hi {
                        return Err(bad("LO and HI differ"));
                    }
                    Scale::Range(lo, hi)
                }
                ops => Scale::Test(
                    Cond::parse(ops)
                        .ok_or_else(|| bad("the scale is LO HI, MAX, OP N, over ADDR:WIDTH, raw or field"))?,
                ),
            };
            if canon == "game.position"
                && !matches!(scale, Scale::Field(_) | Scale::Field0(_) | Scale::FieldWord(_) | Scale::Raw)
            {
                return Err(bad("game.position wants field N, field ADDR:WIDTH or raw"));
            }
            if matches!(scale, Scale::Field(_) | Scale::Field0(_) | Scale::FieldWord(_)) && canon != "game.position" {
                return Err(bad("field is for game.position"));
            }
            t.levels[i] = Some(LevelDef { word, scale, valid });
        }
    }
    for &i in &t.events {
        if !event_has_source(&t, i) {
            return Err(format!(
                "signals: {} needs {} (or for a hit, the lives) in the same table",
                EVENTS[i],
                LEVELS[event_source(i)]
            ));
        }
    }
    Ok(t)
}

impl LevelDef {
    /// The level, and the word it was made from.
    fn value(&self, port: &dyn SignalPort) -> Option<(f32, f32)> {
        let v = self.word.read(port)?;
        if let Some((lo, hi)) = self.valid {
            if v < lo || v > hi {
                return None;
            }
        }
        let x = match &self.scale {
            Scale::Range(lo, hi) => ((v - lo) / (hi - lo)).clamp(0.0, 1.0),
            Scale::Test(c) => c.holds(v) as u8 as f64,
            Scale::Raw => v,
            Scale::Field(n) => field(v, *n)?,
            Scale::Field0(n) => field(v + 1.0, *n)?,
            Scale::FieldWord(w) => field(v, w.read(port)?)?,
            Scale::Over(w) => over(v, w.read(port)?)?,
        };
        Some((x as f32, v as f32))
    }
}

/// `v` over a maximum the game keeps, clamped to 0..1; none while the maximum is 0.
fn over(v: f64, max: f64) -> Option<f64> {
    (max != 0.0).then(|| (v / max).clamp(0.0, 1.0))
}

/// A place `pos` (from 1) in a field of `n`: 1 for first, 0 for last.
fn field(pos: f64, n: f64) -> Option<f64> {
    (n >= 2.0 && pos >= 1.0 && pos <= n).then(|| (n - pos) / (n - 1.0))
}

impl Table {
    /// The names of the signals this table provides (the controls' `input.*`
    /// are not in a table): its levels, `game.playing` and the players' own
    /// when a gate line is there, and its lamps and outputs.
    pub fn provided(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> =
            LEVELS.iter().zip(&self.levels).filter(|(_, d)| d.is_some()).map(|(n, _)| *n).collect();
        if !self.gates.is_empty() {
            names.push(PLAYING[0]);
            for (who, n) in PLAYING.iter().enumerate().skip(1) {
                if self.gates.iter().any(|g| g.who == who) {
                    names.push(n);
                }
            }
        }
        names.extend(self.lamps.iter().map(|l| OUTPUTS[l.which]));
        // The events the table confirms (the rule is in `EventState`).
        names.extend(self.events.iter().map(|i| EVENTS[*i]));
        names
    }

    /// Every signal the game has now, read through `port`. With a gate in
    /// the table that does not hold, no level is present.
    pub fn read(&self, port: &dyn SignalPort) -> Values {
        let mut out = Values::default();
        let open = if self.gates.is_empty() {
            true
        } else {
            for (who, slot) in out.playing.iter_mut().enumerate() {
                // `gate` lines are every player's; `game.playing.pN` is its own gate's.
                let mut mine = self.gates.iter().filter(|g| who == 0 || g.who == who).peekable();
                if mine.peek().is_some() {
                    *slot = Some(mine.any(|g| g.holds(port)) as u8 as f32);
                }
            }
            out.playing[0] == Some(1.0)
        };
        if open {
            for (i, def) in self.levels.iter().enumerate() {
                let v = def.as_ref().and_then(|d| d.value(port));
                // A player's own level is there only while that player's own gate (if the table has one) holds.
                let who = if LEVELS[i].ends_with(".p1") {
                    1
                } else if LEVELS[i].ends_with(".p2") {
                    2
                } else {
                    0
                };
                let own_closed = who > 0 && out.playing[who] == Some(0.0);
                (out.levels[i], out.raw[i]) = match v {
                    Some((s, r)) if !own_closed => (Some(s), Some(r)),
                    _ => (None, None),
                };
            }
        }
        out.events = self.events.iter().fold(0, |m, i| m | 1 << i);
        for d in &self.lamps {
            out.outputs[d.which] = port.signal_output(d.reg).map(|r| (r & d.mask != 0) as u8 as f32);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine of a few bytes of memory at 0x500000 and some output registers.
    struct Fake {
        ram: Vec<u8>,
        regs: Vec<u8>,
    }

    impl SignalPort for Fake {
        fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
            let o = addr.checked_sub(0x500000)? as usize;
            self.ram.get(o..o + len)
        }
        fn signal_output(&self, reg: usize) -> Option<u8> {
            self.regs.get(reg).copied()
        }
        fn signal_controls(&self) -> crate::signal_port::ControlSignals {
            Default::default()
        }
    }

    fn fake() -> Fake {
        Fake { ram: vec![0; 64], regs: vec![0; 16] }
    }

    /// The same machine on a board whose memory is big-endian.
    struct BigEndian(Fake);

    impl SignalPort for BigEndian {
        fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
            self.0.signal_ram(addr, len)
        }
        fn signal_output(&self, reg: usize) -> Option<u8> {
            self.0.signal_output(reg)
        }
        fn signal_controls(&self) -> crate::signal_port::ControlSignals {
            Default::default()
        }
        fn big_endian(&self) -> bool {
            true
        }
    }

    /// A port says little-endian unless it says otherwise; a big-endian
    /// port's words read most significant byte first, at every width and kind.
    #[test]
    fn a_big_endian_port_reads_its_words_most_significant_byte_first() {
        let mut f = fake();
        f.ram[0..2].copy_from_slice(&0x0109u16.to_be_bytes());
        f.ram[4..8].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        f.ram[8..12].copy_from_slice(&25.5f32.to_be_bytes());
        f.ram[12..14].copy_from_slice(&(-2i16).to_be_bytes());
        f.ram[16] = 0xfe;
        let w = |addr: u32, width, kind| Word { addr: 0x500000 + addr, width, kind };
        assert!(!f.big_endian());
        // Little-endian, as the fake is: the bytes the other way round.
        assert_eq!(w(0, 2, Kind::Unsigned).read(&f), Some(0x0901 as f64));
        assert_eq!(w(4, 4, Kind::Unsigned).read(&f), Some(0x7856_3412u32 as f64));
        let b = BigEndian(f);
        assert_eq!(w(0, 2, Kind::Unsigned).read(&b), Some(0x0109 as f64));
        assert_eq!(w(4, 4, Kind::Unsigned).read(&b), Some(0x1234_5678u32 as f64));
        assert_eq!(w(4, 4, Kind::Signed).read(&b), Some(0x1234_5678 as f64));
        assert_eq!(w(8, 4, Kind::Float).read(&b), Some(25.5));
        assert_eq!(w(12, 2, Kind::Signed).read(&b), Some(-2.0));
        // A byte reads the same either way.
        assert_eq!(w(16, 1, Kind::Unsigned).read(&b), Some(254.0));
        assert_eq!(w(16, 1, Kind::Signed).read(&b), Some(-2.0));
        // A table reads through the port: 265 km/h on the big-endian board,
        // 0x0901 (past the top, clamped) when the same bytes read little-endian.
        let t = parse("game.speed|0x500000:w|330|km/h\n").unwrap();
        let speed = t.read(&b).levels[LEVELS.iter().position(|l| *l == "game.speed").unwrap()];
        assert_eq!(speed, Some(265.0 / 330.0));
        assert_eq!(level(&t, &b.0, "game.speed"), Some(1.0));
    }

    fn set16(f: &mut Fake, at: usize, v: u16) {
        f.ram[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn level(t: &Table, f: &Fake, name: &str) -> Option<f32> {
        t.read(f).levels[LEVELS.iter().position(|l| *l == name).unwrap()]
    }

    #[test]
    fn tables_parse_and_reject() {
        let t = parse(
            "# c\ngame.speed|0x500010:w|330|km/h\nlamp.start|15|0x04|test\nlamp.view1|15|0X08|test\ngate|0x500000:b|eq 1|n\n",
        )
        .unwrap();
        let speed = t.levels[0].clone().unwrap();
        assert_eq!(speed.word, Word { addr: 0x500010, width: 2, kind: Kind::Unsigned });
        assert_eq!(speed.scale, Scale::Range(0.0, 330.0));
        assert_eq!(t.lamps.len(), 2);
        assert_eq!(t.gates.len(), 1);
        for bad in [
            "game.speed|0x10:q|1|n",
            "game.speed|4294967296:w|1|n",
            "game.speed|99999999999999:w|1|n",
            "game.speed|0x1FFFFFFFF:w|1|n",
            "game.speed|0x10:w:float|1|n",
            "game.speed|0x10:w:signed:x|1|n",
            "game.speed|0x10:w|0|n",
            "game.speed|0x10:w|1|",
            "game.speed|0x10:w|1|n\ngame.speed|0x10:w|1|n",
            "game.speed|0x10:w|1 1|n",
            "game.speed|0x10:w|1|valid 5 1|n",
            "game.speed|0x10:w|1|valid 1 5 x|n",
            "game.speed|0x10:w|field 4|n",
            "game.position|0x10:w|1 2|n",
            "game.nothing|0x10:w|1|n",
            "lamp.nothing|15|1|n",
            "lamp.start|99|1|n",
            "lamp.start|15|0|n",
            "lamp.start|15|1|n\nlamp.start|15|2|n",
            "speed|0x10:w|1|n",
            "lamp.start|15",
            "gate|0x10:w|1|n",
            "gate|0x10:w|gt|n",
            "gate|0x10:w|gt 1 le|n",
            "gate|0x10:w|gt 0|valid 0 1|n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// Every word a table reads: a level's, its `over` maximum or `field` word, a gate's.
    fn table_words(t: &Table) -> Vec<Word> {
        let extra = |l: &LevelDef| match l.scale {
            Scale::Over(w) | Scale::FieldWord(w) => Some(w),
            _ => None,
        };
        t.levels
            .iter()
            .flatten()
            .flat_map(|l| [Some(l.word), extra(l)].into_iter().flatten())
            .chain(t.gates.iter().flat_map(|g| g.terms.iter().map(|(w, _)| *w)))
            .collect()
    }

    /// The versions whose own addresses are still to be found: their bezels
    /// follow the controls (docs/bezels-reference.md, "Versions of a game").
    const NO_TABLE: [&str; 5] = ["daytonagtx", "daytonam", "dyndek2b", "dynmcopb", "dynmcopc"];

    /// A version either has a table or is known to lack one, so that a bezel
    /// never stops reacting to the game unnoticed.
    #[test]
    fn every_version_has_a_table_or_is_listed_without_one() {
        for v in crate::variants::all() {
            let g = crate::games::find(v.id).unwrap();
            let text = crate::games::signals_text(&crate::scopes::GameKey::of(g));
            assert_eq!(text.is_empty(), NO_TABLE.contains(&v.id), "{}", v.id);
            assert_eq!(parse(text).unwrap().provided().is_empty(), text.is_empty(), "{}", v.id);
        }
    }

    /// Every game's shipped table parses and says where it was found.
    #[test]
    fn shipped_tables_parse() {
        let in_work_ram = |w: &Word| {
            let end = w.addr as usize + w.width;
            (0x20_0000..=0x24_0000).contains(&(w.addr as usize)) && end <= 0x24_0000
                || (0x50_0000..=0x60_0000).contains(&(w.addr as usize)) && end <= 0x60_0000
        };
        let versions = crate::variants::all().iter().map(|v| crate::games::find(v.id).unwrap());
        for g in crate::games::ALL.iter().copied().chain(versions) {
            let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(g)))
                .unwrap_or_else(|e| panic!("{}: {e}", g.id));
            // Every word a table reads is in the two work RAMs a game keeps its variables in.
            for w in table_words(&t) {
                assert!(in_work_ram(&w), "{}: {:#x} is not in work RAM", g.id, w.addr);
            }
        }
        // A Model 3 set's: every word in the board's 8 MB of work RAM (at 0, as its PowerPC sees
        // it), every lamp on its one lamps port (0x14 from the control latch).
        let mut tables = 0;
        for e in crate::games::model3::SETS {
            let key = crate::scopes::GameKey::of_set(e.id).unwrap();
            let t = parse(crate::games::signals_text(&key)).unwrap_or_else(|e| panic!("{}: {e}", key.id));
            tables += usize::from(!t.provided().is_empty());
            for w in table_words(&t) {
                assert!(w.addr as usize + w.width <= 0x80_0000, "{}: {:#x} is not in work RAM", e.id, w.addr);
            }
            for l in &t.lamps {
                assert_eq!(l.reg, 0x14, "{}: {} is not on the lamps port", e.id, OUTPUTS[l.which]);
            }
        }
        assert_eq!(
            tables, 44,
            "scud, scuda, scudj, scudplus, scudplusa, daytona2, dayto2pe, srally2, srally2x, vf3a, vf3, vf3c, vf3d, \
             fvipers2, fvipers2o, lemans24, harley, harleya, harleyb, lostwsga, lostwsgo, spikeout, spikeofe, dirtdvls (4 sets), eca (4 sets), \
             oceanhun, oceanhuna, lamachin, magtruck, skichamp, bass, getbass, bassdx, swtrilgy, swtrilgya, swtrilgyp, vs2, vs299a"
        );
        let d = crate::games::find("daytona").unwrap();
        let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(d))).unwrap();
        assert_eq!(t.lamps.len(), 5);
        assert_eq!(t.gates.len(), 1);
        let speed = t.levels[0].clone().unwrap();
        assert!(crate::games::values(d).contains(&format!("speed|{:#x}:w|", speed.word.addr)));
    }

    /// A Model 3 board as its signal port gives it: the PowerPC's RAM from 0,
    /// big-endian, and the one lamps port at 0x14 from the control latch.
    struct M3Fake {
        ram: Vec<u8>,
        lamps: u8,
    }

    impl SignalPort for M3Fake {
        fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
            self.ram.get(addr as usize..addr as usize + len)
        }
        fn signal_output(&self, reg: usize) -> Option<u8> {
            (reg == 0x14).then_some(self.lamps)
        }
        fn signal_controls(&self) -> crate::signal_port::ControlSignals {
            Default::default()
        }
        fn big_endian(&self) -> bool {
            true
        }
    }

    fn m3_table(set: &str) -> Table {
        parse(crate::games::signals_text(&crate::scopes::GameKey::of_set(set).unwrap())).unwrap()
    }

    fn m3_level(t: &Table, f: &M3Fake, name: &str) -> Option<f32> {
        t.read(f).levels[LEVELS.iter().position(|l| *l == name).unwrap()]
    }

    /// Scud Race's table on a big-endian board: the clock (a long) opens the
    /// gate, the speed (a halfword) and the laps (a byte) read most
    /// significant byte first, and the view lamps are the lamps port's bits.
    #[test]
    fn a_big_endian_board_reads_its_words_most_significant_byte_first() {
        let t = m3_table("scud");
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
        // Attract: the clock 0, the gate shut, no levels.
        f.ram[0x18111a..0x18111c].copy_from_slice(&265u16.to_be_bytes());
        assert_eq!(t.read(&f).playing[0], Some(0.0));
        assert_eq!(m3_level(&t, &f, "game.speed"), None);
        // In the race: 3420 frames on the clock, 265 km/h, lap 2 (1 finished).
        f.ram[0x104010..0x104014].copy_from_slice(&3420u32.to_be_bytes());
        f.ram[0x181198] = 1;
        assert_eq!(t.read(&f).playing[0], Some(1.0));
        assert_eq!(m3_level(&t, &f, "game.speed"), Some(265.0 / 310.0));
        assert_eq!(m3_level(&t, &f, "game.time_left"), Some(1.0));
        assert_eq!(t.read(&f).raw[LEVELS.iter().position(|l| *l == "game.lap").unwrap()], Some(1.0));
        // Read little-endian, 265 (0x0109) would be 0x0901, past the top.
        assert!(u16::from_le_bytes(265u16.to_be_bytes()) > 310);
        // The time up (0xFFFFFFFF) shuts the gate again.
        f.ram[0x104010..0x104014].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(t.read(&f).playing[0], Some(0.0));
        // Lamps: VIEW3 (bit 5) and LEADER (bit 7) lit, never gated.
        f.lamps = 0xa0;
        let o = t.read(&f).outputs;
        let at = |n: &str| o[OUTPUTS.iter().position(|x| *x == n).unwrap()];
        assert_eq!(
            [at("lamp.view1"), at("lamp.view2"), at("lamp.view3"), at("lamp.view4"), at("lamp.leader")],
            [Some(0.0), Some(0.0), Some(1.0), Some(0.0), Some(1.0)]
        );
        assert_eq!(at("lamp.start"), None, "scud's table leaves START out");
    }

    /// Sega Rally 2's speed and revs are IEEE singles, big-endian; its place
    /// counts from 0 in a field of 16.
    #[test]
    fn a_big_endian_board_reads_its_floats_and_a_place_from_0() {
        let t = m3_table("srally2");
        let mut f = M3Fake { ram: vec![0; 0x30_0000], lamps: 0 };
        f.ram[0x22cf88..0x22cf8c].copy_from_slice(&3000u32.to_be_bytes());
        f.ram[0x22f3a8..0x22f3ac].copy_from_slice(&25.64f32.to_be_bytes());
        f.ram[0x22f368..0x22f36c].copy_from_slice(&4500.0f32.to_be_bytes());
        f.ram[0x22d018..0x22d01c].copy_from_slice(&15u32.to_be_bytes());
        let speed = m3_level(&t, &f, "game.speed").unwrap();
        assert!((speed - 25.64 / 56.0).abs() < 1e-4, "{speed}");
        assert_eq!(m3_level(&t, &f, "game.rpm"), Some(0.5));
        assert_eq!(m3_level(&t, &f, "game.position"), Some(0.0), "16th of 16");
        f.ram[0x22d018..0x22d01c].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(m3_level(&t, &f, "game.position"), Some(1.0), "first");
        // VIEW CHANGE lit, START not: 0x28 less START is 0x28 & !0x04.
        f.lamps = 0x28;
        let o = t.read(&f).outputs;
        assert_eq!(o[OUTPUTS.iter().position(|x| *x == "lamp.view1").unwrap()], Some(1.0));
        assert_eq!(o[OUTPUTS.iter().position(|x| *x == "lamp.start").unwrap()], Some(0.0));
    }

    /// The bit `Values::events` has for `name`.
    fn has_event(v: &Values, name: &str) -> bool {
        v.events & (1 << EVENTS.iter().position(|e| *e == name).unwrap()) != 0
    }

    /// The racers' places count the cars ahead (0 first, 39 last of 40), and
    /// Scud Race's versions keep their words in other places: Plus's car slot
    /// 0x100 on with `scud`'s clock, which starts at 80 seconds; the Japanese
    /// set's clock 0x2000 lower.
    #[test]
    fn the_racers_places_and_the_scud_versions_own_words() {
        for (set, clock, start, speed, lap, place) in [
            ("scud", 0x104010, 3420u32, 0x18111a, 0x181198, 0x1811d4),
            ("scudj", 0x102010, 3420, 0x180e1a, 0x180eaa, 0x180ea8),
            ("scudplus", 0x104010, 4560, 0x18121a, 0x181298, 0x1812d4),
            ("scudplusa", 0x104010, 4560, 0x18121a, 0x181298, 0x1812d4),
        ] {
            let t = m3_table(set);
            let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
            f.ram[speed..speed + 2].copy_from_slice(&101u16.to_be_bytes());
            assert_eq!(t.read(&f).playing[0], Some(0.0), "{set}: attract");
            f.ram[clock..clock + 4].copy_from_slice(&start.to_be_bytes());
            f.ram[lap] = 2;
            f.ram[place] = 39;
            assert_eq!(m3_level(&t, &f, "game.time_left"), Some(1.0), "{set}");
            assert_eq!(m3_level(&t, &f, "game.speed"), Some(101.0 / 310.0), "{set}");
            assert_eq!(m3_level(&t, &f, "game.position"), Some(0.0), "{set}: 40th of 40");
            f.ram[place] = 0;
            assert_eq!(m3_level(&t, &f, "game.position"), Some(1.0), "{set}: first");
            assert_eq!(t.read(&f).raw[LEVELS.iter().position(|l| *l == "game.lap").unwrap()], Some(2.0));
            let v = t.read(&f);
            assert!(has_event(&v, "event.overtake") && has_event(&v, "event.overtaken"), "{set}");
        }
        // Plus's laps add time: a checkpoint; the first version's clock never rises.
        assert!(has_event(&m3_table("scudplus").read(&M3Fake { ram: vec![], lamps: 0 }), "event.checkpoint"));
        assert!(!has_event(&m3_table("scud").read(&M3Fake { ram: vec![], lamps: 0 }), "event.checkpoint"));
        // Daytona USA 2 and its Power Edition: one table, the place a byte of cars ahead.
        let t = m3_table("dayto2pe");
        let mut f = M3Fake { ram: vec![0; 0x60_0000], lamps: 0 };
        f.ram[0x105010..0x105014].copy_from_slice(&0xb71u32.to_be_bytes());
        f.ram[0x501149] = 37;
        assert!((m3_level(&t, &f, "game.position").unwrap() - 2.0 / 39.0).abs() < 1e-6, "38th of 40");
    }

    /// The Lost World: each player's gate is their lives, the ammo five
    /// rounds, the start lamps the two PLAYER lamps of its OUTPUT TEST.
    #[test]
    fn the_lost_world_reads_each_players_lives_and_rounds() {
        let t = m3_table("lostwsga");
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
        let put = |f: &mut M3Fake, at: usize, v: u32| f.ram[at..at + 4].copy_from_slice(&v.to_be_bytes());
        // Attract: the guns read 5, no one plays.
        put(&mut f, 0x1a3680, 5);
        put(&mut f, 0x1a3684, 5);
        let v = t.read(&f);
        assert_eq!((v.playing[1], v.playing[2]), (Some(0.0), Some(0.0)));
        assert_eq!(m3_level(&t, &f, "game.ammo.p1"), None);
        // Player 1 alone, two lives and three rounds.
        put(&mut f, 0x1a3720, 2);
        put(&mut f, 0x1a3680, 3);
        let v = t.read(&f);
        assert_eq!((v.playing[0], v.playing[1], v.playing[2]), (Some(1.0), Some(1.0), Some(0.0)));
        assert!((m3_level(&t, &f, "game.lives.p1").unwrap() - 2.0 / 3.0).abs() < 1e-6);
        assert!((m3_level(&t, &f, "game.ammo.p1").unwrap() - 0.6).abs() < 1e-6);
        assert_eq!(m3_level(&t, &f, "game.ammo.p2"), None, "player 2 not in");
        // Player 2 joins with three.
        put(&mut f, 0x1a377c, 3);
        assert_eq!(m3_level(&t, &f, "game.lives.p2"), Some(1.0));
        assert_eq!(m3_level(&t, &f, "game.ammo.p2"), Some(1.0));
        // PLAYER 2's lamp lit, MARS LIGHT (bit 5) not a named lamp.
        f.lamps = 0x28;
        let o = t.read(&f).outputs;
        let at = |n: &str| o[OUTPUTS.iter().position(|x| *x == n).unwrap()];
        assert_eq!((at("lamp.start"), at("lamp.start2")), (Some(0.0), Some(1.0)));
        let v = t.read(&f);
        for e in ["event.shot.p1", "event.shot.p2", "event.life_lost.p1", "event.hit.p2"] {
            assert!(has_event(&v, e), "{e}");
        }
    }

    /// Virtua Striker 2: the match clock falling opens the gate; whole (in
    /// attract and before the kick-off) and -1 (TIME UP) leave it shut. Each
    /// version has its own word, and one not looked at has no table.
    #[test]
    fn virtua_striker_2_plays_while_its_clock_falls() {
        for (set, at) in [("vs2", 0xff4e0), ("vs299a", 0xfa798)] {
            let t = m3_table(set);
            let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
            for (clock, playing) in [(0u32, 0.0), (0x1c20, 0.0), (0x1c1f, 1.0), (0xe10, 1.0), (u32::MAX, 0.0)] {
                f.ram[at..at + 4].copy_from_slice(&clock.to_be_bytes());
                assert_eq!(t.read(&f).playing[0], Some(playing), "{set} {clock:#x}");
            }
            f.ram[at..at + 4].copy_from_slice(&0xe10u32.to_be_bytes());
            assert_eq!(m3_level(&t, &f, "game.time_left"), Some(0.5), "{set}");
        }
        assert!(m3_table("vs299b").provided().is_empty());
    }

    /// SpikeOut: the clock in 64ths of a second opens the gate, Spike's health
    /// reads against the full health the game keeps beside it, and no lamps.
    #[test]
    fn spikeout_reads_its_clock_and_health_against_the_full_health() {
        let t = m3_table("spikeout");
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0xff };
        // Attract: the demo's fighter at 10000 of 10000, the clock 0.
        f.ram[0x1a3f02..0x1a3f06].copy_from_slice(&[0x27, 0x10, 0x27, 0x10]);
        assert_eq!(t.read(&f).playing[0], Some(0.0));
        assert_eq!(m3_level(&t, &f, "game.health.p1"), None);
        // TIME 94 (0x17A2 64ths), Spike at 0x1E8 of 0x258.
        f.ram[0x140628..0x14062a].copy_from_slice(&0x17a2u16.to_be_bytes());
        f.ram[0x1a3f02..0x1a3f06].copy_from_slice(&[0x01, 0xe8, 0x02, 0x58]);
        assert_eq!(t.read(&f).playing[0], Some(1.0));
        assert!((m3_level(&t, &f, "game.health.p1").unwrap() - 488.0 / 600.0).abs() < 1e-6);
        assert!((m3_level(&t, &f, "game.time_left").unwrap() - 6050.0 / 6336.0).abs() < 1e-6);
        assert!(t.read(&f).outputs.iter().all(Option::is_none), "no lamps");
    }

    /// Scud Race's rev counter and gear: the revs to the limiter, the manual's
    /// gear 1 to 4 and neutral (0) absent. SpikeOut Final Edition's gate shuts
    /// when Spike is down though the clock holds. The lamps-only tables read
    /// their lamps with no gate.
    #[test]
    fn model3_revs_gears_and_lamps_only_tables_read() {
        let t = m3_table("scud");
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
        f.ram[0x104010..0x104014].copy_from_slice(&3000u32.to_be_bytes());
        f.ram[0x18124a..0x18124c].copy_from_slice(&3600u16.to_be_bytes());
        f.ram[0x18123f] = 3;
        assert_eq!(m3_level(&t, &f, "game.rpm"), Some(0.5));
        assert_eq!(m3_level(&t, &f, "game.gear"), Some(3.0));
        f.ram[0x18123f] = 0;
        assert_eq!(m3_level(&t, &f, "game.gear"), None, "neutral");

        let t = m3_table("spikeofe");
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
        f.ram[0x140628..0x14062a].copy_from_slice(&0x912u16.to_be_bytes());
        f.ram[0x1a3f04..0x1a3f06].copy_from_slice(&500u16.to_be_bytes());
        assert_eq!(t.read(&f).playing[0], Some(0.0), "GAME OVER: the clock held, Spike down");
        f.ram[0x1a3f02..0x1a3f04].copy_from_slice(&250u16.to_be_bytes());
        assert_eq!(t.read(&f).playing[0], Some(1.0));
        assert_eq!(m3_level(&t, &f, "game.health.p1"), Some(0.5));

        let at = |n: &str| OUTPUTS.iter().position(|o| *o == n).unwrap();
        let t = m3_table("eca");
        let f = M3Fake { ram: vec![], lamps: 0x84 };
        let v = t.read(&f);
        assert_eq!((v.outputs[at("lamp.start")], v.outputs[at("lamp.view1")]), (Some(1.0), Some(0.0)));
        let t = m3_table("oceanhun");
        let v = t.read(&M3Fake { ram: vec![], lamps: 0x50 });
        assert_eq!((v.outputs[at("out.motor1")], v.outputs[at("out.motor2")]), (Some(1.0), Some(0.0)));
        // Its players' gates and their life, a float of 30.
        let mut f = M3Fake { ram: vec![0; 0x20_0000], lamps: 0 };
        assert_eq!(t.read(&f).playing[1], Some(0.0), "attract");
        f.ram[0x1fc986..0x1fc988].copy_from_slice(&1u16.to_be_bytes());
        f.ram[0x1fc9d0..0x1fc9d4].copy_from_slice(&20.0f32.to_be_bytes());
        f.ram[0x1fc9d4..0x1fc9d8].copy_from_slice(&30.0f32.to_be_bytes());
        assert_eq!((t.read(&f).playing[1], t.read(&f).playing[2]), (Some(1.0), Some(0.0)));
        let h = m3_level(&t, &f, "game.health.p1").unwrap();
        assert!((h - 2.0 / 3.0).abs() < 1e-4, "{h}");
        assert_eq!(m3_level(&t, &f, "game.health.p2"), None, "player 2 not in the game");
    }

    /// `skichamp`'s run: its gate, the clock in frames and the speed a
    /// float of km/h / 216.
    #[test]
    fn skichamp_reads_its_run() {
        let t = m3_table("skichamp");
        let mut f = M3Fake { ram: vec![0; 0x62_0000], lamps: 0 };
        f.ram[0x61399c..0x6139a0].copy_from_slice(&3300u32.to_be_bytes());
        assert_eq!(m3_level(&t, &f, "game.time_left"), None, "the select screens: the gate shut");
        f.ram[0x1c31c6..0x1c31c8].copy_from_slice(&0x803fu16.to_be_bytes());
        f.ram[0x61399c..0x6139a0].copy_from_slice(&1650u32.to_be_bytes());
        f.ram[0x20150c..0x201510].copy_from_slice(&0.35f32.to_be_bytes());
        assert_eq!(m3_level(&t, &f, "game.time_left"), Some(0.5));
        let v = m3_level(&t, &f, "game.speed").unwrap();
        assert!((v - 0.5).abs() < 1e-4, "{v}");
        let v = t.read(&M3Fake { ram: vec![], lamps: 0x40 });
        assert_eq!(v.outputs[OUTPUTS.iter().position(|o| *o == "lamp.start").unwrap()], Some(1.0));
    }

    /// The versions share a table where it was checked on their program, and
    /// the others have none.
    #[test]
    fn a_model3_version_shares_its_titles_table_only_where_checked() {
        let text = |id| crate::games::signals_text(&crate::scopes::GameKey::of_set(id).unwrap());
        for (version, title) in [
            ("scuda", "scud"),
            ("vf3", "vf3a"),
            ("vf3c", "vf3a"),
            ("vf3d", "vf3a"),
            ("dayto2pe", "daytona2"),
            ("harleya", "harley"),
            ("fvipers2o", "fvipers2"),
            ("swtrilgya", "swtrilgy"),
            ("oceanhuna", "oceanhun"),
        ] {
            assert_eq!(text(version), text(title), "{version}");
        }
        // Their words moved: a table of their own.
        for (version, title) in [
            ("scudj", "scud"),
            ("harleyb", "harley"),
            ("scudplus", "scud"),
            ("srally2x", "srally2"),
            ("lostwsgo", "lostwsga"),
            ("spikeofe", "spikeout"),
            ("swtrilgyp", "swtrilgy"),
            ("ecap", "eca"),
            ("vs299a", "vs2"),
        ] {
            assert!(!text(version).is_empty() && text(version) != text(title), "{version}");
        }
        assert_eq!(text("scudplusa"), text("scudplus"));
        for (version, title) in [("dirtdvlsj", "dirtdvls"), ("ecau", "eca"), ("ecaj", "eca")] {
            assert_eq!(text(version), text(title), "{version}");
        }
        for other in ["srally2p", "srally2pa", "vs299b", "vs215", "vf3tb"] {
            assert_eq!(text(other), "", "{other}");
        }
        // A Model 2 game of the same name as a Model 3 table is its own.
        assert_ne!(text("daytona"), text("daytona2"));
    }

    #[test]
    fn the_names_are_one_list_without_repeats() {
        let mut all: Vec<&str> = [&LEVELS[..], &PLAYING[..], &OUTPUTS[..], &EVENTS[..]].concat();
        all.sort();
        let n = all.len();
        all.dedup();
        assert_eq!(all.len(), n);
        assert_eq!(canonical("game.health"), "game.health.p1");
        assert_eq!(canonical("game.speed"), "game.speed");
    }

    #[test]
    fn a_level_normalises_and_clamps() {
        let t = parse("game.speed|0x500002:w|200|n\n").unwrap();
        let mut f = fake();
        set16(&mut f, 2, 100);
        assert_eq!(level(&t, &f, "game.speed"), Some(0.5));
        set16(&mut f, 2, 900);
        assert_eq!(level(&t, &f, "game.speed"), Some(1.0));
        // Outside the game's memory: no value.
        let far = parse("game.speed|0x200000:w|200|n\n").unwrap();
        assert_eq!(level(&far, &f, "game.speed"), None);
        let flt = parse("game.speed|0x500000:l:float|4|n").unwrap();
        f.ram[0..4].copy_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(level(&flt, &f, "game.speed"), Some(0.25));
        f.ram[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(level(&flt, &f, "game.speed"), None);
        f.ram[0..4].copy_from_slice(&(-3.0f32).to_le_bytes());
        assert_eq!(level(&flt, &f, "game.speed"), Some(0.0));
        assert_eq!(Table::default().read(&f), Values::default());
    }

    #[test]
    fn a_state_word_reads_as_a_level_with_its_down_state_at_one() {
        // Top Skater's wipe-out word: 0 riding, 1 a stumble, 10 down.
        let t = parse("game.wipeout|0x500008:l|0 10|n\n").unwrap();
        let mut f = fake();
        for (word, want) in [(0u32, 0.0), (1, 0.1), (10, 1.0), (11, 1.0)] {
            f.ram[8..12].copy_from_slice(&word.to_le_bytes());
            assert_eq!(level(&t, &f, "game.wipeout"), Some(want), "{word}");
        }
        // The shipped table has it, with the clock's gate.
        let g = crate::games::find("topskatr").unwrap();
        let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(g))).unwrap();
        let names = t.provided();
        for n in ["game.speed", "game.time_left", "game.wipeout", "game.playing"] {
            assert!(names.contains(&n), "{n}");
        }
    }

    #[test]
    fn scales_run_downwards_compare_take_a_field_and_stay_raw() {
        let t = parse(
            "game.health|0x500000:w|100 0|damage rises\n\
             game.time_low|0x500002:w|le 300|n\n\
             game.position|0x500004:b|field 15|n\n\
             game.gear|0x500005:b|raw|n\n\
             game.lap|0x500006:w|0 7|valid 0 7|n\n",
        )
        .unwrap();
        let mut f = fake();
        set16(&mut f, 0, 25);
        assert_eq!(level(&t, &f, "game.health.p1"), Some(0.75));
        set16(&mut f, 2, 300);
        assert_eq!(level(&t, &f, "game.time_low"), Some(1.0));
        set16(&mut f, 2, 301);
        assert_eq!(level(&t, &f, "game.time_low"), Some(0.0));
        f.ram[4] = 1;
        assert_eq!(level(&t, &f, "game.position"), Some(1.0));
        f.ram[4] = 15;
        assert_eq!(level(&t, &f, "game.position"), Some(0.0));
        f.ram[4] = 0;
        assert_eq!(level(&t, &f, "game.position"), None, "no place 0 in a field");
        f.ram[4] = 16;
        assert_eq!(level(&t, &f, "game.position"), None);
        f.ram[5] = 4;
        assert_eq!(level(&t, &f, "game.gear"), Some(4.0));
        // A value outside `valid` is no signal (a word that holds 0xFFFF after the game).
        set16(&mut f, 6, 3);
        assert_eq!(level(&t, &f, "game.lap"), Some(3.0 / 7.0));
        set16(&mut f, 6, 0xFFFF);
        assert_eq!(level(&t, &f, "game.lap"), None);
        // A field counted from 0 (cars ahead): 0 is first, N-1 last.
        let z = parse("game.position|0x500004:b|field 15 from0|n\n").unwrap();
        f.ram[4] = 0;
        assert_eq!(level(&z, &f, "game.position"), Some(1.0));
        f.ram[4] = 14;
        assert_eq!(level(&z, &f, "game.position"), Some(0.0));
        f.ram[4] = 15;
        assert_eq!(level(&z, &f, "game.position"), None);
        // A field read from the game.
        let w = parse("game.position|0x500004:b|field 0x500008:b|n\n").unwrap();
        f.ram[4] = 2;
        f.ram[8] = 3;
        assert_eq!(level(&w, &f, "game.position"), Some(0.5));
    }

    /// `over ADDR:WIDTH`: the word over a maximum in another word, clamped,
    /// absent while the maximum is 0; `valid` still tests the word itself.
    #[test]
    fn a_level_over_a_maximum_word_divides_clamps_and_is_absent_at_zero() {
        let t = parse(
            "game.health.p1|0x500000:w|over 0x500002:w|n\n             game.health.p2|0x500010:w|over 0x500012:w|valid 0 2000|n\n",
        )
        .unwrap();
        assert_eq!(
            t.levels[LEVELS.iter().position(|n| *n == "game.health.p1").unwrap()].as_ref().unwrap().scale,
            Scale::Over(Word { addr: 0x500002, width: 2, kind: Kind::Unsigned })
        );
        let mut f = fake();
        set16(&mut f, 0, 524);
        set16(&mut f, 2, 1000);
        assert_eq!(level(&t, &f, "game.health.p1"), Some(0.524));
        set16(&mut f, 2, 830);
        set16(&mut f, 0, 830);
        assert_eq!(level(&t, &f, "game.health.p1"), Some(1.0));
        set16(&mut f, 0, 900);
        assert_eq!(level(&t, &f, "game.health.p1"), Some(1.0), "clamped at full");
        set16(&mut f, 2, 0);
        assert_eq!(level(&t, &f, "game.health.p1"), None, "no maximum, no level");
        set16(&mut f, 0x10, 366);
        set16(&mut f, 0x12, 520);
        assert_eq!(level(&t, &f, "game.health.p2"), Some((366.0f64 / 520.0) as f32));
        set16(&mut f, 0x10, 0xFFFF);
        assert_eq!(level(&t, &f, "game.health.p2"), None, "valid tests the word, not the ratio");
        for bad in [
            "game.health.p1|0x500000:w|over|n",
            "game.health.p1|0x500000:w|over 0x500002:w 7|n",
            "game.health.p1|0x500000:w|over 0x500002:q|n",
            "game.health.p1|0x500000:w|over nothing|n",
            "game.position|0x500000:b|over 0x500002:b|n",
        ] {
            assert!(parse(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn the_gate_hides_the_levels_and_not_the_lamps() {
        let t = parse(
            "game.speed|0x500002:w|100|n\ngate.p1|0x500000:b|eq 1|n\ngate.p2|0x500001:b|eq 1|n\nlamp.start|1|0x80|n\n",
        )
        .unwrap();
        let mut f = fake();
        set16(&mut f, 2, 50);
        f.regs[1] = 0x80;
        let v = t.read(&f);
        assert_eq!(v.playing, [Some(0.0), Some(0.0), Some(0.0)]);
        assert_eq!(v.levels[0], None, "attract: no level");
        assert_eq!(v.outputs[0], Some(1.0), "a lamp blinks in attract");
        f.ram[1] = 1;
        let v = t.read(&f);
        assert_eq!(v.playing, [Some(1.0), Some(0.0), Some(1.0)]);
        assert_eq!(v.levels[0], Some(0.5));
        // Without a gate there is no `game.playing` and nothing is hidden.
        let g = parse("game.speed|0x500002:w|100|n\n").unwrap();
        assert_eq!(g.read(&f).playing, [None; 3]);
        assert_eq!(g.read(&f).levels[0], Some(0.5));
        // A range gate (a clock that reads 0 before and 0xFFFF after the race).
        let r = parse("game.speed|0x500002:w|100|n\ngate|0x500004:w|ge 1 le 0xFFFE|n\n").unwrap();
        for (clock, open) in [(0u16, false), (1, true), (0xFFFE, true), (0xFFFF, false)] {
            set16(&mut f, 4, clock);
            assert_eq!(r.read(&f).playing[0], Some(open as u8 as f32), "{clock}");
        }
    }

    fn lv(pairs: &[(&str, f32)]) -> [Option<f32>; LEVELS.len()] {
        let mut l = [None; LEVELS.len()];
        for (n, v) in pairs {
            l[LEVELS.iter().position(|x| x == n).unwrap()] = Some(*v);
        }
        l
    }

    /// A step whose words are the levels (no range to clamp them).
    fn stp(st: &mut EventState, l: [Option<f32>; LEVELS.len()]) -> [Option<f32>; EVENTS.len()] {
        st.step(&l, &l)
    }

    fn event(e: &[Option<f32>; EVENTS.len()], name: &str) -> Option<f32> {
        e[EVENTS.iter().position(|x| *x == name).unwrap()]
    }

    #[test]
    fn events_fire_on_the_sample_their_rule_says() {
        let mut st = EventState::default();
        // First sample: events exist where their level does, and none fires.
        let e = stp(&mut st, lv(&[("game.wipeout", 1.0), ("game.time_left", 0.5), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.wipeout"), Some(0.0), "a state already on is not a fall");
        assert_eq!(event(&e, "event.checkpoint"), Some(0.0));
        assert_eq!(event(&e, "event.hit.p1"), None, "no health level: no hit event");
        // The wipe-out: 0 -> 0.1 (a stumble) is not one, 0.1 -> 1 is, staying down is not again.
        let e = stp(&mut st, lv(&[("game.wipeout", 0.0), ("game.time_left", 0.49), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.wipeout"), Some(0.0));
        let e = stp(&mut st, lv(&[("game.wipeout", 0.1), ("game.time_left", 0.489), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.wipeout"), Some(0.0), "a stumble");
        let e = stp(&mut st, lv(&[("game.wipeout", 1.0), ("game.time_left", 0.488), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.wipeout"), Some(1.0));
        let e = stp(&mut st, lv(&[("game.wipeout", 1.0), ("game.time_left", 0.487), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.wipeout"), Some(0.0));
        // The clock: falling is nothing, a rise of a few seconds is a checkpoint, a rise from 0 is not.
        let e = stp(&mut st, lv(&[("game.wipeout", 0.0), ("game.time_left", 0.54), ("game.position", 0.5)]));
        assert_eq!(event(&e, "event.checkpoint"), Some(1.0));
        stp(&mut st, lv(&[("game.time_left", 0.0)]));
        let e = stp(&mut st, lv(&[("game.time_left", 0.9)]));
        assert_eq!(event(&e, "event.checkpoint"), Some(0.0), "from 0 is a new clock");
        // Position: lower is worse (overtaken), higher is better (overtake).
        stp(&mut st, lv(&[("game.position", 0.5)]));
        let e = stp(&mut st, lv(&[("game.position", 0.4)]));
        assert_eq!((event(&e, "event.overtaken"), event(&e, "event.overtake")), (Some(1.0), Some(0.0)));
        let e = stp(&mut st, lv(&[("game.position", 0.5)]));
        assert_eq!((event(&e, "event.overtaken"), event(&e, "event.overtake")), (Some(0.0), Some(1.0)));
        let e = stp(&mut st, lv(&[("game.position", 0.5)]));
        assert_eq!((event(&e, "event.overtaken"), event(&e, "event.overtake")), (Some(0.0), Some(0.0)));
        // Hits: a fall of health by its share (at least 0.3), of lives 1; a rise is nothing.
        stp(&mut st, lv(&[("game.health.p1", 1.0), ("game.lives.p1", 0.5), ("game.health.p2", 1.0)]));
        let e = stp(&mut st, lv(&[("game.health.p1", 0.9), ("game.lives.p1", 0.5), ("game.health.p2", 1.0)]));
        assert!((event(&e, "event.hit.p1").unwrap() - 0.3).abs() < 1e-6);
        assert_eq!(event(&e, "event.hit.p2"), Some(0.0));
        let e = stp(&mut st, lv(&[("game.health.p1", 0.4), ("game.lives.p1", 0.5), ("game.health.p2", 1.0)]));
        assert!((event(&e, "event.hit.p1").unwrap() - 0.5).abs() < 1e-6);
        let e = stp(&mut st, lv(&[("game.health.p1", 1.0), ("game.lives.p1", 0.5), ("game.health.p2", 1.0)]));
        assert_eq!(event(&e, "event.hit.p1"), Some(0.0), "health back to full");
        let e = stp(&mut st, lv(&[("game.health.p1", 1.0), ("game.lives.p1", 0.25), ("game.health.p2", 1.0)]));
        assert_eq!((event(&e, "event.hit.p1"), event(&e, "event.life_lost.p1")), (Some(1.0), Some(1.0)));
        assert_eq!(event(&e, "event.life_lost.p2"), None);
        // Shots, laps, round wins.
        stp(&mut st, lv(&[("game.ammo.p1", 1.0), ("game.lap", 1.0), ("game.wins.p2", 0.0)]));
        let e = stp(&mut st, lv(&[("game.ammo.p1", 0.8), ("game.lap", 2.0), ("game.wins.p2", 0.5)]));
        assert_eq!(event(&e, "event.shot.p1"), Some(1.0));
        assert_eq!(event(&e, "event.lap"), Some(1.0));
        assert_eq!(event(&e, "event.round_win.p2"), Some(1.0));
        assert_eq!(event(&e, "event.round_win.p1"), None);
        // Levels gone (the gate closed): no events, and the next sample is a first.
        let e = stp(&mut st, lv(&[]));
        assert!(e.iter().all(Option::is_none));
        let e = stp(&mut st, lv(&[("game.ammo.p1", 0.1)]));
        assert_eq!(event(&e, "event.shot.p1"), Some(0.0));
        st.reset();
        assert_eq!(st, EventState::default());
    }

    /// A table range that clamps the lives (a LIFE setting above it) does not hide the first hits:
    /// the events compare the words.
    #[test]
    fn lives_events_compare_the_words_not_the_clamped_levels() {
        let t = parse(
            "game.lives.p1|0x500000:b|0 3|n\nevent.life_lost.p1|derived|-|n\nevent.hit.p1|derived|-|n\n\
             game.ammo.p1|0x500001:b|0 6|n\nevent.shot.p1|derived|-|n\n",
        )
        .unwrap();
        let mut f = fake();
        let mut st = EventState::default();
        let run = |f: &Fake, st: &mut EventState| {
            let v = t.read(f);
            st.step(&v.levels, &v.raw)
        };
        f.ram[0] = 5; // five lives, a range of 3: the level reads 1 either way
        f.ram[1] = 9;
        run(&f, &mut st);
        for (lives, ammo, lost, shot) in
            [(5u8, 9u8, 0.0, 0.0), (4, 9, 1.0, 0.0), (4, 8, 0.0, 1.0), (3, 8, 1.0, 0.0), (2, 8, 1.0, 0.0)]
        {
            f.ram[0] = lives;
            f.ram[1] = ammo;
            let e = run(&f, &mut st);
            assert_eq!(event(&e, "event.life_lost.p1"), Some(lost), "{lives}");
            assert_eq!(event(&e, "event.hit.p1"), Some(lost), "{lives}");
            assert_eq!(event(&e, "event.shot.p1"), Some(shot), "{ammo}");
        }
    }

    /// A gate line of several words (` & `) holds while every one does; lines still OR.
    #[test]
    fn a_gate_of_several_words_holds_while_all_do_and_lines_still_or() {
        let t = parse(
            "game.speed|0x500002:w|100|n\n\
             gate|0x500000:b|eq 7 & 0x500001:b eq 3|n\n\
             gate|0x500004:b|eq 1|n\n",
        )
        .unwrap();
        assert_eq!(t.gates.len(), 2);
        assert_eq!(t.gates[0].terms.len(), 2);
        let mut f = fake();
        set16(&mut f, 2, 50);
        let playing = |f: &Fake| t.read(f).playing[0];
        assert_eq!(playing(&f), Some(0.0));
        f.ram[0] = 7;
        assert_eq!(playing(&f), Some(0.0), "one word of two is not enough");
        assert_eq!(level(&t, &f, "game.speed"), None);
        f.ram[1] = 3;
        assert_eq!(playing(&f), Some(1.0));
        assert_eq!(level(&t, &f, "game.speed"), Some(0.5));
        f.ram[0] = 2;
        assert_eq!(playing(&f), Some(0.0));
        f.ram[4] = 1;
        assert_eq!(playing(&f), Some(1.0), "another line still opens it");
        // Two-sided tests in a term, up to four words, and the players' own lines.
        let p = parse(
            "gate.p1|0x500000:b|ge 1 le 2 & 0x500001:b ne 0 & 0x500002:b eq 1 & 0x500003:b eq 1|n\n\
             gate.p2|0x500004:b|eq 1 & 0x500005:b eq 1|n\n",
        )
        .unwrap();
        let mut f = fake();
        f.ram[..6].copy_from_slice(&[2, 9, 1, 1, 1, 0]);
        let r = p.read(&f);
        assert_eq!((r.playing[0], r.playing[1], r.playing[2]), (Some(1.0), Some(1.0), Some(0.0)));
        f.ram[0] = 3;
        f.ram[5] = 1;
        let r = p.read(&f);
        assert_eq!((r.playing[0], r.playing[1], r.playing[2]), (Some(1.0), Some(0.0), Some(1.0)));
        for bad in [
            "gate|0x500000:b|eq 7 &|n",
            "gate|0x500000:b|eq 7 & eq 3|n",
            "gate|0x500000:b|eq 7 & 0x500001:b|n",
            "gate|0x500000:b|eq 7 & 0x500001:q eq 3|n",
            "gate|0x500000:b|eq 7 & 0x500001:b eq|n",
            "gate|0x500000:b|& 0x500001:b eq 3|n",
            "gate|0x500000:b|eq 7 && 0x500001:b eq 3|n",
            "gate|0x500000:b|eq 1 & 0x500001:b eq 1 & 0x500002:b eq 1 & 0x500003:b eq 1 & 0x500004:b eq 1|n",
            "gate|0x500000:b|eq 7 & 0x500001:b eq 3|valid 0 1|n",
        ] {
            assert!(parse(bad).is_err(), "{bad} should be refused");
        }
    }

    /// A player's levels (and so events) wait for that player's own gate where the table has one.
    /// A byte that is 1 in a first game may count the games: the gate has to
    /// stay open after a continue (read by running each game with continues),
    /// and in a mission in which the player does nothing.
    #[test]
    fn gates_stay_open_for_a_whole_game() {
        /// Bytes of work RAM, and whether the gate is open with them.
        type State = (&'static [(usize, u8)], bool);
        let cases: [(&str, usize, &[State]); 5] = [
            // The mode, which stays 0 until the player moves, and the clock.
            (
                "desert",
                0,
                &[
                    (&[(0x2_1288, 0), (0x2_1041, 10)], true),
                    (&[(0x2_1288, 1), (0x2_1041, 10)], true),
                    (&[(0x2_1288, 3), (0x2_1041, 10)], false),
                    (&[(0x2_1288, 0)], false),
                ],
            ),
            (
                "rchase2",
                1,
                &[
                    (&[(0x1d84, 9), (0x1f38, 0)], false),
                    (&[(0x1d84, 9), (0x1f38, 1)], true),
                    (&[(0x1d84, 9), (0x1f38, 4)], true),
                    (&[(0x1d84, 8), (0x1f38, 2)], false),
                ],
            ),
            (
                "rchase2",
                2,
                &[
                    (&[(0x1d84, 9), (0x1f3c, 0)], false),
                    (&[(0x1d84, 9), (0x1f3c, 1)], true),
                    (&[(0x1d84, 9), (0x1f3c, 3)], true),
                    (&[(0x1d84, 8), (0x1f3c, 2)], false),
                ],
            ),
            ("gunblade", 1, &[(&[(0x32d6c, 0)], false), (&[(0x32d6c, 1)], true), (&[(0x32d6c, 11)], true)]),
            // The third byte is the credit's, 17 after a continue and in the demos.
            (
                "zerogun",
                0,
                &[
                    (&[(0xd4, 4), (0x24f4, 1), (0x23c5, 1)], true),
                    (&[(0xd4, 4), (0x24f4, 1), (0x23c5, 17)], true),
                    (&[(0xd4, 8), (0x24f4, 1), (0x23c5, 17)], false),
                    (&[(0xd4, 4), (0x24f4, 0), (0x23c5, 1)], false),
                ],
            ),
        ];
        for (game, player, states) in cases {
            let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(crate::games::find(game).unwrap())))
                .unwrap();
            for (bytes, open) in states {
                let mut f = Fake { ram: vec![0; 0x10_0000], regs: vec![0; 16] };
                bytes.iter().for_each(|&(at, v)| f.ram[at] = v);
                assert_eq!(t.read(&f).playing[player], Some(*open as u8 as f32), "{game} {bytes:?}");
            }
        }
    }

    #[test]
    fn a_players_levels_follow_that_players_gate() {
        let t = parse(
            "game.lives.p1|0x500002:b|0 6|n\ngame.lives.p2|0x500003:b|0 6|n\ngate.p1|0x500000:b|eq 1|n\ngate.p2|0x500001:b|eq 1|n\n\
             event.life_lost.p1|derived|-|n\nevent.life_lost.p2|derived|-|n\n",
        )
        .unwrap();
        let mut f = fake();
        let mut st = EventState::default();
        let run = |f: &Fake, st: &mut EventState| {
            let v = t.read(f);
            (v, st.step(&v.levels, &v.raw))
        };
        f.ram[0] = 1; // player 1 in, player 2 out, whose word still moves
        f.ram[2] = 6;
        f.ram[3] = 6;
        let (v, _) = run(&f, &mut st);
        assert_eq!(v.levels[LEVELS.iter().position(|l| *l == "game.lives.p1").unwrap()], Some(1.0));
        assert_eq!(v.levels[LEVELS.iter().position(|l| *l == "game.lives.p2").unwrap()], None, "player 2 is not in");
        f.ram[3] = 5;
        let (_, e) = run(&f, &mut st);
        assert_eq!(event(&e, "event.life_lost.p2"), None);
        // Player 2 joins: the first sample of its level fires nothing, the next fall does.
        f.ram[1] = 1;
        let (_, e) = run(&f, &mut st);
        assert_eq!((event(&e, "event.life_lost.p1"), event(&e, "event.life_lost.p2")), (Some(0.0), Some(0.0)));
        f.ram[3] = 4;
        let (_, e) = run(&f, &mut st);
        assert_eq!(event(&e, "event.life_lost.p2"), Some(1.0));
        // Without a gate line of its own a player's levels are there as before.
        let t2 = parse("game.lives.p2|0x500003:b|0 6|n\ngate.p1|0x500000:b|eq 1|n\n").unwrap();
        assert!(t2.read(&f).levels[LEVELS.iter().position(|l| *l == "game.lives.p2").unwrap()].is_some());
    }

    #[test]
    fn a_table_provides_the_events_of_its_levels() {
        let t = parse(
            "game.wipeout|0x500008:l|0 10|n\ngame.position|0x500004:b|field 15|n\nevent.wipeout|derived|-|seen\nevent.overtake|derived|-|seen\n",
        )
        .unwrap();
        let n = t.provided();
        assert!(n.contains(&"event.wipeout") && n.contains(&"event.overtake"));
        assert!(!n.contains(&"event.overtaken"), "a level alone gives no event");
        assert_eq!(t.read(&fake()).events, 1 | 1 << 3);
        for bad in [
            "event.wipeout|derived|-|n",
            "game.wipeout|0x500008:l|0 10|n\nevent.wipeout|derived|-|n\nevent.wipeout|derived|-|n",
            "game.wipeout|0x500008:l|0 10|n\nevent.wipeout|word|-|n",
            "game.wipeout|0x500008:l|0 10|n\nevent.nothing|derived|-|n",
            "game.wipeout|0x500008:l|0 10|n\nevent.wipeout|derived|-|",
            "game.wipeout|0x500008:l|0 10|n\nevent.wipeout|derived|-|valid 0 1|n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lamps_read_their_bits_and_fall_back_to_none() {
        let t = parse("lamp.start|1|0x80|n\nout.motor1|3|0x10|n\n").unwrap();
        let mut f = fake();
        f.regs[1] = 0x80;
        let v = t.read(&f);
        assert_eq!(v.outputs[0], Some(1.0));
        assert_eq!(v.outputs[11], Some(0.0));
        f.regs[1] = 0x7f;
        assert_eq!(t.read(&f).outputs[0], Some(0.0));
        f.regs.truncate(1);
        assert_eq!(t.read(&f).outputs[0], None, "too few registers");
        assert_eq!(t.read(&f).outputs[2], None, "no such lamp");
    }

    /// The signals-by-game table of docs/bezels-reference.md, from the shipped
    /// tables: one row a game that has a table, its signals by name.
    fn signals_table() -> String {
        let mut out = String::from("| Game | Signals its table provides |\n|---|---|\n");
        for g in crate::games::ALL {
            let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(g))).unwrap();
            let names: Vec<String> = t.provided().into_iter().map(|n| format!("`{n}`")).collect();
            if !names.is_empty() {
                out.push_str(&format!("| [{}](games/{}.md) | {} |\n", g.title, g.id, names.join(", ")));
            }
        }
        out
    }

    /// The doc's table is the shipped tables', so the page cannot say a game
    /// has a signal it does not (or leave one out). To regenerate it, copy
    /// the table this test prints between the markers.
    #[test]
    fn the_signals_by_game_table_in_the_docs_is_the_shipped_tables() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/bezels-reference.md");
        let doc = std::fs::read_to_string(&path).expect("docs/bezels-reference.md");
        let (a, b) = ("<!-- signals-table:start -->\n", "<!-- signals-table:end -->");
        let start = doc.find(a).expect("start marker") + a.len();
        let end = doc.find(b).expect("end marker");
        let want = signals_table();
        assert_eq!(doc[start..end].trim(), want.trim(), "regenerate the table:\n{want}");
    }

    /// The Model 3 signals-by-set table of docs/bezels-reference.md: a row a
    /// table (a title's, or a version's own where its words moved), the sets
    /// that read it, its signals by name.
    fn m3_signals_table() -> String {
        let mut out = String::from("| Game | Sets | Signals its table provides |\n|---|---|---|\n");
        let text = |id| crate::games::signals_text(&crate::scopes::GameKey::of_set(id).unwrap());
        let sets = crate::games::model3::SETS;
        for (k, e) in sets.iter().enumerate() {
            let title = e.parent.unwrap_or(e.id);
            // A version reading its title's table, or an earlier version's, is in that row.
            if sets[..k].iter().any(|v| (v.id == title || v.parent == Some(title)) && text(v.id) == text(e.id)) {
                continue;
            }
            let t = parse(text(e.id)).unwrap();
            let names: Vec<String> = t.provided().into_iter().map(|n| format!("`{n}`")).collect();
            if names.is_empty() {
                continue;
            }
            // The row's sets: its own, then the versions after it that read the same table.
            let readers: Vec<&str> = std::iter::once(e.id)
                .chain(
                    sets.iter()
                        .filter(|v| v.parent == Some(title) && v.id != e.id && text(v.id) == text(e.id))
                        .map(|v| v.id),
                )
                .collect();
            out.push_str(&format!(
                "| [{}](games/{}.md) | {} | {} |\n",
                e.title,
                title,
                readers.join(", "),
                names.join(", ")
            ));
        }
        out
    }

    /// The Model 3 table in the docs is the shipped tables', as the Model 2 one.
    #[test]
    fn the_model3_signals_table_in_the_docs_is_the_shipped_tables() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/bezels-reference.md");
        let doc = std::fs::read_to_string(&path).expect("docs/bezels-reference.md");
        let (a, b) = ("<!-- m3-signals-table:start -->\n", "<!-- m3-signals-table:end -->");
        let start = doc.find(a).expect("start marker") + a.len();
        let end = doc.find(b).expect("end marker");
        let want = m3_signals_table();
        assert_eq!(doc[start..end].trim(), want.trim(), "regenerate the table:\n{want}");
    }

    /// Daytona USA's table, on its real words: the place word (cars ahead,
    /// 39 last of 40) gives the place and the pass events; the speed's top
    /// (320) stays under the 0.9 end of the frames' streaks bind.
    #[test]
    fn daytona_reads_its_place_and_fires_the_pass_events() {
        struct Ram(Vec<u8>);
        impl SignalPort for Ram {
            fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
                let o = addr.checked_sub(0x500000)? as usize;
                self.0.get(o..o + len)
            }
            fn signal_output(&self, _reg: usize) -> Option<u8> {
                None
            }
            fn signal_controls(&self) -> crate::signal_port::ControlSignals {
                Default::default()
            }
        }
        let t = parse(crate::games::signals_text(&crate::scopes::GameKey::of(
            crate::games::ALL.iter().find(|g| g.id == "daytona").unwrap(),
        )))
        .unwrap();
        let put = |ram: &mut Ram, addr: usize, v: u16| {
            ram.0[addr - 0x500000..addr - 0x500000 + 2].copy_from_slice(&v.to_le_bytes())
        };
        let mut ram = Ram(vec![0; 0x8000]);
        let mut st = EventState::default();
        let mut step = |ram: &Ram| {
            let v = t.read(ram);
            (v.levels, st.step(&v.levels, &v.raw))
        };
        let at = |n: &str| LEVELS.iter().position(|l| *l == n).unwrap();
        // Attract: the clock 0, the gate shut, no level.
        assert_eq!(step(&ram).0[at("game.position")], None);
        // The race: the clock running, last of 40 (39 cars ahead): no event on the first sample.
        put(&mut ram, 0x5010D0, 0xC80);
        put(&mut ram, 0x5051EC, 39);
        let (l, e) = step(&ram);
        assert_eq!(l[at("game.position")], Some(0.0));
        assert_eq!((event(&e, "event.overtake"), event(&e, "event.overtaken")), (Some(0.0), Some(0.0)));
        // Passing a car (39 to 38, the digits 40/40 to 39/40).
        put(&mut ram, 0x5051EC, 38);
        let (l, e) = step(&ram);
        assert!((l[at("game.position")].unwrap() - 1.0 / 39.0).abs() < 1e-6);
        assert_eq!((event(&e, "event.overtake"), event(&e, "event.overtaken")), (Some(1.0), Some(0.0)));
        // Passed back.
        put(&mut ram, 0x5051EC, 39);
        let (_, e) = step(&ram);
        assert_eq!((event(&e, "event.overtake"), event(&e, "event.overtaken")), (Some(0.0), Some(1.0)));
        // The top speed seen, 320 km/h, is under the end of the streaks bind (0.9 of the range).
        put(&mut ram, 0x505198, 320);
        let sp = step(&ram).0[at("game.speed")].unwrap();
        assert!(sp < 0.9 && sp > 0.85, "{sp}");
    }
}
