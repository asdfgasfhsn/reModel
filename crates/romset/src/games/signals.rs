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
//! lamp.NAME|REG|MASK|note                                      an output bit
//! out.NAME|REG|MASK|note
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
//! - `raw`: the number itself (a gear, a lap).
//! - `field N` or `field ADDR:WIDTH` (`game.position` only): the word is a
//!   place from 1 in a field of that many; 1 reads 1.0 and last 0.0.
//!
//! `gate` says the game is being played, not attracting or finished: while
//! the gate lines are present and none holds, no `game.*` level exists (a
//! frame falls back to the controls and the lamps), and `game.playing` is 0.
//! Lines `gate.p1` and `gate.p2` are the two players' own (`game.playing.p1`
//! and `.p2`); any line holding is `game.playing`. Lamps and outputs are
//! never gated: a cabinet's lamps blink in attract.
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
        let v = match (self.width, self.kind) {
            (4, Kind::Float) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            (1, Kind::Signed) => b[0] as i8 as f64,
            (2, Kind::Signed) => i16::from_le_bytes([b[0], b[1]]) as f64,
            (4, Kind::Signed) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            (1, _) => b[0] as f64,
            (2, _) => u16::from_le_bytes([b[0], b[1]]) as f64,
            _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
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
    /// `field ADDR:WIDTH`: the place, and the size of the field in a word.
    FieldWord(Word),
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

/// A gate line: a word and what it must be.
#[derive(Clone, Debug, PartialEq)]
pub struct GateDef {
    /// 0: `gate` (any player), 1: `gate.p1`, 2: `gate.p2`.
    pub who: usize,
    pub word: Word,
    pub cond: Cond,
}

/// What a game offers the surround.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub levels: [Option<LevelDef>; LEVELS.len()],
    pub gates: Vec<GateDef>,
    pub lamps: Vec<LampDef>,
}

/// A table read once: every signal the game has right now (None: it has
/// none, or it is not valid or the game is not being played).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values {
    pub levels: [Option<f32>; LEVELS.len()],
    pub playing: [Option<f32>; PLAYING.len()],
    pub outputs: [Option<f32>; OUTPUTS.len()],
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
        if let Some(who) = match name {
            "gate" => Some(0),
            "gate.p1" => Some(1),
            "gate.p2" => Some(2),
            _ => None,
        } {
            let w: Vec<&str> = b.split_whitespace().collect();
            let word = word(a, &bad)?;
            let cond = Cond::parse(&w).ok_or_else(|| bad("a gate wants OP N [OP N], OP one of eq ne gt ge lt le"))?;
            if valid.is_some() {
                return Err(bad("a gate has no valid range"));
            }
            t.gates.push(GateDef { who, word, cond });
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
                ops => Scale::Test(Cond::parse(ops).ok_or_else(|| bad("the scale is LO HI, MAX, OP N, raw or field"))?),
            };
            if canon == "game.position" && !matches!(scale, Scale::Field(_) | Scale::FieldWord(_) | Scale::Raw) {
                return Err(bad("game.position wants field N, field ADDR:WIDTH or raw"));
            }
            if matches!(scale, Scale::Field(_) | Scale::FieldWord(_)) && canon != "game.position" {
                return Err(bad("field is for game.position"));
            }
            t.levels[i] = Some(LevelDef { word, scale, valid });
        }
    }
    Ok(t)
}

impl LevelDef {
    fn value(&self, port: &dyn SignalPort) -> Option<f32> {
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
            Scale::FieldWord(w) => field(v, w.read(port)?)?,
        };
        Some(x as f32)
    }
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
                    *slot = Some(mine.any(|g| g.word.read(port).is_some_and(|v| g.cond.holds(v))) as u8 as f32);
                }
            }
            out.playing[0] == Some(1.0)
        };
        if open {
            for (slot, def) in out.levels.iter_mut().zip(&self.levels) {
                *slot = def.as_ref().and_then(|d| d.value(port));
            }
        }
        let regs = port.signal_outputs();
        for d in &self.lamps {
            out.outputs[d.which] = regs.get(d.reg).map(|r| (r & d.mask != 0) as u8 as f32);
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
        fn signal_outputs(&self) -> &[u8] {
            &self.regs
        }
        fn signal_controls(&self) -> crate::signal_port::ControlSignals {
            Default::default()
        }
    }

    fn fake() -> Fake {
        Fake { ram: vec![0; 64], regs: vec![0; 16] }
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

    /// Every game's shipped table parses and says where it was found.
    #[test]
    fn shipped_tables_parse() {
        let in_work_ram = |w: &Word| {
            let end = w.addr as usize + w.width;
            (0x20_0000..=0x24_0000).contains(&(w.addr as usize)) && end <= 0x24_0000
                || (0x50_0000..=0x60_0000).contains(&(w.addr as usize)) && end <= 0x60_0000
        };
        for g in crate::games::ALL {
            let t = parse(crate::games::signals_text(g)).unwrap_or_else(|e| panic!("{}: {e}", g.id));
            // Every word a table reads is in the two work RAMs a game keeps its variables in.
            let words = t.levels.iter().flatten().map(|l| l.word).chain(t.gates.iter().map(|g| g.word));
            for w in words {
                assert!(in_work_ram(&w), "{}: {:#x} is not in work RAM", g.id, w.addr);
            }
        }
        let d = crate::games::find("daytona").unwrap();
        let t = parse(crate::games::signals_text(d)).unwrap();
        assert_eq!(t.lamps.len(), 5);
        assert_eq!(t.gates.len(), 1);
        let speed = t.levels[0].clone().unwrap();
        assert!(crate::games::values(d).contains(&format!("speed|{:#x}:w|", speed.word.addr)));
    }

    #[test]
    fn the_names_are_one_list_without_repeats() {
        let mut all: Vec<&str> = [&LEVELS[..], &PLAYING[..], &OUTPUTS[..]].concat();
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
        let t = parse(crate::games::signals_text(g)).unwrap();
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
        // A field read from the game.
        let w = parse("game.position|0x500004:b|field 0x500008:b|n\n").unwrap();
        f.ram[4] = 2;
        f.ram[8] = 3;
        assert_eq!(level(&w, &f, "game.position"), Some(0.5));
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
            let t = parse(crate::games::signals_text(g)).unwrap();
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
}
