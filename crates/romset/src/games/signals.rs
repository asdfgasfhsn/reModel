//! A game's surround signals (docs/play.md, "Surround layers"): which work-RAM
//! word is the speed and which output register bits drive the lamps, read
//! while the game runs to light a bezel. Per-game text in
//! `crates/romset/src/games/signals/`, lines of
//!
//! ```text
//! game.speed|ADDR:WIDTH[:signed|:float]|MAX|what it is, how it was found
//! lamp.NAME|REG|MASK|which lamp, how it was found
//! ```
//!
//! `ADDR` is a work-RAM address (as in the named-value table,
//! `games/values/`), `MAX` the value that reads as 1.0, `REG` the output
//! register (the original Model 2's I/O register N at `0x1C00000 + 2N`, or the
//! 315-5649's port N) and `MASK` the bit or bits of it. `#` starts a comment.
//! Display only: nothing here is read back into the game.

/// How a speed word's bytes read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Unsigned,
    Signed,
    /// An IEEE single (width 4).
    Float,
}

/// `game.speed`: a work-RAM word and what reads as full speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeedDef {
    pub addr: u32,
    pub width: usize,
    pub kind: Kind,
    pub max: f32,
}

/// `lamp.NAME`: output register bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LampDef {
    /// `start`, `view1` to `view4`, `leader`.
    pub name: String,
    pub reg: usize,
    pub mask: u8,
}

/// What a game offers the surround.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub speed: Option<SpeedDef>,
    pub lamps: Vec<LampDef>,
}

/// The lamp names the surround knows.
pub const LAMPS: [&str; 6] = ["start", "view1", "view2", "view3", "view4", "leader"];

fn number(s: &str) -> Option<u32> {
    let s = s.trim();
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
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
        let p: Vec<&str> = line.splitn(4, '|').map(str::trim).collect();
        let [name, a, b, note] = p.as_slice() else { return Err(bad("want NAME|A|B|NOTE")) };
        if note.is_empty() {
            return Err(bad("the note says how it was found"));
        }
        if *name == "game.speed" {
            if t.speed.is_some() {
                return Err(bad("game.speed twice"));
            }
            let parts: Vec<&str> = a.split(':').collect();
            let (addr, width) = match parts.as_slice() {
                [ad, w, ..] => (number(ad), ["b", "w", "l"].iter().position(|x| x == w).map(|i| 1usize << i)),
                _ => (None, None),
            };
            let (Some(addr), Some(width)) = (addr, width) else { return Err(bad("want ADDR:b|w|l[:signed|:float]")) };
            let kind = match parts.get(2).copied() {
                None => Kind::Unsigned,
                Some("signed") => Kind::Signed,
                Some("float") if width == 4 => Kind::Float,
                _ => return Err(bad("the kind is signed, or float with width l")),
            };
            let max: f32 = b.parse().map_err(|_| bad("MAX is a number"))?;
            if parts.len() > 3 {
                return Err(bad("extra ':' fields after the kind (want ADDR:WIDTH[:signed|:float])"));
            }
            if !(max.is_finite() && max > 0.0) {
                return Err(bad("MAX is above 0"));
            }
            t.speed = Some(SpeedDef { addr, width, kind, max });
        } else if let Some(l) = name.strip_prefix("lamp.") {
            if !LAMPS.contains(&l) {
                return Err(bad(&format!("unknown lamp {l} (known: {})", LAMPS.join(", "))));
            }
            if t.lamps.iter().any(|d| d.name == l) {
                return Err(bad(&format!("lamp.{l} twice")));
            }
            let (Some(reg), Some(mask)) = (number(a), number(b)) else { return Err(bad("want REG and MASK numbers")) };
            if reg >= 64 || mask == 0 || mask > 0xff {
                return Err(bad("REG below 64, MASK one to 0xff"));
            }
            t.lamps.push(LampDef { name: l.into(), reg: reg as usize, mask: mask as u8 });
        } else {
            return Err(bad("a name is game.speed or lamp.NAME"));
        }
    }
    Ok(t)
}

impl Table {
    /// The speed word's value from `ram` (a work RAM from `base`), 0 to 1;
    /// None if the word is outside it or not a number.
    pub fn speed_of(&self, ram: &[(u32, &[u8])]) -> Option<f32> {
        let d = self.speed?;
        let (base, bytes) = ram.iter().find(|(b, r)| d.addr >= *b && (d.addr - *b) as usize + d.width <= r.len())?;
        let o = (d.addr - base) as usize;
        let b = &bytes[o..o + d.width];
        let v = match (d.width, d.kind) {
            (4, Kind::Float) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (1, Kind::Signed) => b[0] as i8 as f32,
            (2, Kind::Signed) => i16::from_le_bytes([b[0], b[1]]) as f32,
            (4, Kind::Signed) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
            (1, _) => b[0] as f32,
            (2, _) => u16::from_le_bytes([b[0], b[1]]) as f32,
            _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
        };
        v.is_finite().then(|| (v / d.max).clamp(0.0, 1.0))
    }

    /// Lamp `name` from the output registers `regs`: 1 if any of its bits
    /// is set, 0 if none; None if the game has no such lamp (or `regs` is
    /// too short).
    pub fn lamp_of(&self, name: &str, regs: &[u8]) -> Option<f32> {
        let d = self.lamps.iter().find(|d| d.name == name)?;
        Some((regs.get(d.reg)? & d.mask != 0) as u8 as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_parse_and_reject() {
        let t =
            parse("# c\ngame.speed|0x500010:w|330|km/h\nlamp.start|15|0x04|test\nlamp.view1|15|0X08|test\n").unwrap();
        assert_eq!(t.speed, Some(SpeedDef { addr: 0x500010, width: 2, kind: Kind::Unsigned, max: 330.0 }));
        assert_eq!(
            t.lamps,
            vec![
                LampDef { name: "start".into(), reg: 15, mask: 4 },
                LampDef { name: "view1".into(), reg: 15, mask: 8 }
            ]
        );
        for bad in [
            "game.speed|0x10:q|1|n",
            "game.speed|0x10:w:float|1|n",
            "game.speed|0x10:w:signed:x|1|n",
            "game.speed|0x10:w|0|n",
            "game.speed|0x10:w|1|",
            "game.speed|0x10:w|1|n\ngame.speed|0x10:w|1|n",
            "lamp.nothing|15|1|n",
            "lamp.start|99|1|n",
            "lamp.start|15|0|n",
            "lamp.start|15|1|n\nlamp.start|15|2|n",
            "speed|0x10:w|1|n",
            "lamp.start|15",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// Every game's shipped table parses; Daytona's has its speed and six
    /// lamps, and its speed word is the one its value table names.
    #[test]
    fn shipped_tables_parse() {
        for g in crate::games::ALL {
            parse(crate::games::signals_text(g)).unwrap_or_else(|e| panic!("{}: {e}", g.id));
        }
        let d = crate::games::find("daytona").unwrap();
        let t = parse(crate::games::signals_text(d)).unwrap();
        assert_eq!(t.lamps.len(), 5);
        let addr = t.speed.unwrap().addr;
        assert!(crate::games::values(d).contains(&format!("speed|{addr:#x}:w|")));
    }

    #[test]
    fn speed_normalises_and_clamps() {
        let t = parse("game.speed|0x500002:w|200|n\nlamp.start|1|0x80|n\n").unwrap();
        let mut ram = vec![0u8; 16];
        let at = |ram: &[u8]| t.speed_of(&[(0x500000, ram)]);
        ram[2..4].copy_from_slice(&100u16.to_le_bytes());
        assert_eq!(at(&ram), Some(0.5));
        ram[2..4].copy_from_slice(&900u16.to_le_bytes());
        assert_eq!(at(&ram), Some(1.0));
        // Outside the RAM, or another RAM's range: no value.
        assert_eq!(t.speed_of(&[(0x200000, &ram[..])]), None);
        assert_eq!(t.speed_of(&[(0x500000, &ram[..3])]), None);
        let f = parse("game.speed|0x500000:l:float|4|n").unwrap();
        ram[0..4].copy_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(f.speed_of(&[(0x500000, &ram[..])]), Some(0.25));
        ram[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(f.speed_of(&[(0x500000, &ram[..])]), None);
        ram[0..4].copy_from_slice(&(-3.0f32).to_le_bytes());
        assert_eq!(f.speed_of(&[(0x500000, &ram[..])]), Some(0.0));
    }

    #[test]
    fn lamps_read_their_bits_and_fall_back_to_none() {
        let t = parse("lamp.start|1|0x80|n\n").unwrap();
        assert_eq!(t.lamp_of("start", &[0, 0x80]), Some(1.0));
        assert_eq!(t.lamp_of("start", &[0, 0x7f]), Some(0.0));
        assert_eq!(t.lamp_of("start", &[0]), None);
        assert_eq!(t.lamp_of("view1", &[0, 0xff]), None);
        assert_eq!(Table::default().speed_of(&[(0, &[0u8; 8][..])]), None);
    }
}
