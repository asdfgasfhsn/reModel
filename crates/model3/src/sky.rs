//! The painting behind a stage, whole, for wider pictures
//! (docs/hw/model3.md, "Wider pictures").
//!
//! `vf3`'s skies are paintings wider than the 2D device's map (the beach's
//! is 992 points round). As the camera turns, the game writes the part it
//! looks at into layer 3's map again (`vf3d`'s code at `0x5D12C`), so the
//! map has next to nothing beyond the screen. The whole painting is in the
//! data ROM: this finds the game's own routine by its instructions, reads
//! from them where the table of paintings and the number of the one in use
//! are, and gives the painting as the map's entries, for
//! `tiles::Device::widened` to go on from the part on the screen.
//!
//! Reads only: nothing of the machine or its state changes.

use crate::tiles::{MAPS, MAP_BYTES, MAP_SIDE};
use crate::Machine;
use std::sync::Arc;

/// The layer the paintings are on.
pub const LAYER: usize = 3;
/// The rows of the map the game writes: the screen's and one more.
const ROWS: usize = 49;
/// Of the map's entries compared with the painting, how many may differ
/// (one in so many) where it is taken to be the part shown.
const MAY_DIFFER: usize = 20;
/// The biggest painting taken for one, in tiles each way.
const MOST: usize = 1024;

/// The routine's instructions that name its tables, and the bits of each
/// that are the same wherever they are: the banks' table into r26, the
/// paintings' into r27, the painting's size and its first entry.
const CODE: [(u32, u32); 11] = [
    (0x3f40_0000, 0xffff_0000), // lis r26, banks
    (0x3b5a_0000, 0xffff_0000), // addi r26, r26, banks
    (0x3f60_0000, 0xffff_0000), // lis r27, paintings
    (0x3b7b_0000, 0xffff_0000), // addi r27, r27, paintings
    (0x5682_103a, !0),          // slwi r2, r20, 2
    (0x7f7b_102e, !0),          // lwzx r27, r27, r2
    (0xa39b_0004, !0),          // lhz r28, 4(r27): across
    (0xa3bb_0006, !0),          // lhz r29, 6(r27): down
    (0xacfb_0008, !0),          // lhau r7, 8(r27): the first entry
    (0x54e5_d63c, !0),          // rlwinm r5, r7, 26, 24, 30: its bank
    (0x7ca5_d2ae, !0),          // lhax r5, r5, r26
];
/// Before it, the painting's number read: `addi r3, r13, N`, `lha r25,
/// 0(r3)`, `cmpwi r25, -1` (none).
const NUMBER: [(u32, u32); 3] = [(0x386d_0000, 0xffff_0000), (0xab23_0000, !0), (0x2c19_ffff, !0)];
/// What of the device's tiles each picture has, a slot of [`SLOT`] tiles
/// after another: eight bytes each, the picture's number and which of its
/// parts. They are this far before the banks' table, which the game makes
/// from them for one picture at a time (`vf3d`'s code at `0x330D0`), so that
/// it is another picture's by the end of a frame.
const SLOTS_BEFORE: u32 = 0x3d0;
const SLOTS: u32 = SLOTS_BEFORE / 8;
const SLOT: u16 = 0x80;
/// How far before, in bytes.
const BEFORE: u32 = 0x400;
/// Where the program is looked through.
const PROGRAM: std::ops::Range<u32> = 0..0x10_0000;

/// A painting: its map entries as the 2D device has them, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painting {
    pub across: usize,
    pub down: usize,
    pub entries: Vec<u16>,
}

impl Painting {
    /// The entry at column `x`, row `y`: round across; above and below it
    /// the game draws the first column's of the nearest row.
    pub fn entry(&self, x: i32, y: i32) -> u16 {
        let at = match usize::try_from(y) {
            Err(_) => 0,
            Ok(y) if y >= self.down => (self.down - 1) * self.across,
            Ok(y) => y * self.across + x.rem_euclid(self.across as i32) as usize,
        };
        self.entries[at]
    }

    /// Which column and row of it is the first of `map` (an entry by its
    /// column and row), if the map holds a part of it.
    pub fn locate(&self, map: impl Fn(usize, usize) -> u16) -> Option<(i32, i32)> {
        // Places all over the map, one after another far apart.
        let n = MAP_SIDE * ROWS;
        let shown: Vec<(i32, i32, u16)> = (0..n)
            .map(|i| i * 1009 % n)
            .map(|i| (i % MAP_SIDE, i / MAP_SIDE))
            .map(|(x, y)| (x as i32, y as i32, map(x, y)))
            .collect();
        let mut best = (n / MAY_DIFFER + 1, None);
        for row in -(ROWS as i32)..self.down as i32 {
            for column in 0..self.across as i32 {
                let mut differ = 0;
                for (i, &(x, y, e)) in shown.iter().enumerate() {
                    differ += usize::from(self.entry(column + x, row + y) != e);
                    // (Half of the first ones wrong: not here.)
                    if differ >= best.0 || (i < 32 && differ >= 16) {
                        differ = usize::MAX;
                        break;
                    }
                }
                if differ < best.0 {
                    best = (differ, Some((column, row)));
                }
            }
        }
        best.1
    }
}

/// Where the game's tables are, by its own instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tables {
    /// The table of where each part of a picture's tiles are.
    banks: u32,
    /// The paintings' addresses, by number.
    paintings: u32,
    /// The number's place from r13.
    number: u32,
}

impl Tables {
    fn find(word: impl Fn(u32) -> Option<u32>) -> Option<Tables> {
        let is = |at: u32, code: &[(u32, u32)]| {
            code.iter().zip((at..).step_by(4)).all(|(&(w, same), at)| word(at).is_some_and(|v| v & same == w))
        };
        let at = PROGRAM.step_by(4).find(|&at| is(at, &CODE))?;
        let number = (at.saturating_sub(BEFORE)..at).step_by(4).rev().find(|&at| is(at, &NUMBER))?;
        let low = |at: u32| word(at).unwrap_or(0) as u16 as i16 as u32;
        let address = |at: u32| (low(at) << 16).wrapping_add(low(at + 4));
        Some(Tables { banks: address(at), paintings: address(at + 8), number: low(number) })
    }
}

/// The paintings of a running game, read as they are wanted.
#[derive(Default)]
pub struct Source {
    tables: Option<Tables>,
    /// When the program is next looked through (frames), for one not found
    /// yet: it is loaded as the game starts.
    look: u64,
    /// The last painting, with its address and where its parts' tiles were.
    last: Option<(u32, Vec<u16>, Option<Arc<Painting>>)>,
}

impl Source {
    /// The painting `m`'s game has behind its stage now, if it is one of
    /// those (`vf3`'s) and has one.
    pub fn read(&mut self, m: &Machine) -> Option<Arc<Painting>> {
        if !m.bus.roms.set.starts_with("vf3") {
            return None;
        }
        let word = |at: u32| m.bus.peek32(at);
        let half = |at: u32| word(at & !3).map(|w| if at & 2 == 0 { (w >> 16) as u16 } else { w as u16 });
        if self.tables.is_none() {
            if m.frames < self.look && self.look - m.frames <= 60 {
                return None;
            }
            self.look = m.frames + 60;
            self.tables = Tables::find(word);
        }
        let t = self.tables?;
        let number = half(m.cpu.gpr[13].wrapping_add(t.number))?;
        // (From 0x4000 on they are of another table.)
        if number >= 0x4000 {
            return None;
        }
        let at = word(t.paintings.wrapping_add(4 * u32::from(number)))?;
        let slots = t.banks.wrapping_sub(SLOTS_BEFORE);
        // The first tile of each of its parts.
        let mut banks = vec![u16::MAX; 128];
        for n in 0..SLOTS {
            if half(slots + 8 * n) == Some(number) {
                if let Some(b) = half(slots + 8 * n + 2).and_then(|part| banks.get_mut(usize::from(part))) {
                    *b = n as u16 * SLOT;
                }
            }
        }
        if let Some((a, b, p)) = &self.last {
            if *a == at && *b == banks {
                return p.clone();
            }
        }
        let made = || {
            let (across, down) = (usize::from(half(at + 4)?), usize::from(half(at + 6)?));
            if !(MAP_SIDE..=MOST).contains(&across) || !(1..=MOST).contains(&down) {
                return None;
            }
            let entries = (0..(across * down) as u32)
                .map(|n| {
                    let v = half(at + 8 + 2 * n)?;
                    let bank = banks.get(usize::from(v >> 7)).filter(|&&b| b != u16::MAX)?;
                    let e = (v & 0x7f) + bank;
                    // As the game's copy to the device has it.
                    Some(e & 0x3fff | (e & 0x80) << 7)
                })
                .collect::<Option<Vec<u16>>>()?;
            Some(Arc::new(Painting { across, down, entries }))
        };
        let p = made();
        self.last = Some((at, banks, p.clone()));
        p
    }
}

/// The map entries of layer [`LAYER`] in the 2D device's memory, by column
/// and row: `word` reads a word of it at a byte.
pub(crate) fn shown(word: impl Fn(usize) -> u32) -> impl Fn(usize, usize) -> u16 {
    move |x, y| {
        let pair = word(MAPS + LAYER * MAP_BYTES + 4 * (y * MAP_SIDE / 2 + x / 2));
        (if x % 2 == 0 { pair >> 16 } else { pair }) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painting() -> Painting {
        let (across, down) = (124, 43);
        let entries = (0..across * down).map(|n| (n * 7 % 5003) as u16).collect();
        Painting { across, down, entries }
    }

    #[test]
    fn a_painting_goes_round_across_and_stops_up_and_down() {
        let p = painting();
        assert_eq!(p.entry(-1, 2), p.entry(123, 2));
        assert_eq!(p.entry(130, 2), p.entry(6, 2));
        assert_eq!((p.entry(9, -1), p.entry(9, 43)), (p.entries[0], p.entries[42 * 124]));
    }

    #[test]
    fn the_part_in_the_map_is_found_across_the_join_and_past_the_ends() {
        let p = painting();
        for at in [(0, 0), (100, 5), (60, -12), (3, 20)] {
            let map = |x: usize, y: usize| p.entry(at.0 + x as i32, at.1 + y as i32);
            assert_eq!(p.locate(map), Some(at));
            // A few written over (a frame half done) do not lose it; another
            // picture is not found at all.
            let some = |x: usize, y: usize| if y == 7 { 0x3fff } else { map(x, y) };
            assert_eq!(p.locate(some), Some(at));
        }
        assert_eq!(p.locate(|x, y| (6000 + x * y) as u16), None);
    }

    #[test]
    fn the_tables_are_read_from_the_routine_s_own_instructions() {
        let mut code = vec![0u32; 0x400];
        code[0x100..0x103].copy_from_slice(&[0x386d_e1f4, 0xab23_0000, 0x2c19_ffff]);
        for (to, (w, _)) in code[0x15a..].iter_mut().zip(CODE) {
            *to = w;
        }
        (code[0x15a], code[0x15b]) = (0x3f40_0016, 0x3b5a_9614);
        (code[0x15c], code[0x15d]) = (0x3f60_ffb3, 0x3b7b_0004);
        let find = |code: &[u32]| Tables::find(|at| code.get(at as usize / 4).copied());
        let want = Tables { banks: 0x0015_9614, paintings: 0xffb3_0004, number: 0xffff_e1f4 };
        assert_eq!(find(&code), Some(want));
        code[0x101] = 0;
        assert_eq!(find(&code), None, "no number read before it");
    }
}
