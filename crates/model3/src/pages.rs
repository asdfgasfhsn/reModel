//! The game's own map of memory: the tables its TLB miss handlers read.
//!
//! `vf3a` runs with address translation on and loads the 603e's TLBs from
//! tables in its data ROM, one byte for each 64 KB of a 256 MB segment,
//! found through that segment's register (docs/hw/model3.md). Reading the
//! tables as its handlers do gives every address the game counts as
//! there, with how it may be used. The bytes are given as the tables hold
//! them: for addresses 0x8000_0000 to 0xBFFF_FFFF the handlers override
//! them and allow writes. Whether other games keep this layout is
//! unconfirmed.

use crate::bus::Bus;
use ppc::cpu::Cpu;

/// The table byte's bits, as the handlers use them.
pub const VALID: u8 = 0x04;
/// The page table entry's PP bits: 2 is read and write, 3 read only, 0
/// and 1 depend on the segment's key.
pub const PP: u8 = 0x03;
/// The entry's C bit (the page may be written without a further miss).
pub const CHANGED: u8 = 0x80;
/// The entry's W, I, M and G bits.
pub const WIMG: u8 = 0x78;

/// A run of 64 KB pages with one table byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub first: u32,
    pub last: u32,
    pub attr: u8,
}

/// The valid pages of every segment, in address order; None if the
/// segment registers do not point at tables the bus can read (the game
/// has not set them yet).
pub fn map(cpu: &Cpu, bus: &Bus) -> Option<Vec<Run>> {
    let mut runs: Vec<Run> = Vec::new();
    for seg in 0..16u32 {
        let table = (cpu.sr[seg as usize] & 0x00ff_ffff) << 8;
        if table == 0 {
            return None;
        }
        for page in 0..0x1000u32 {
            let attr = bus.peek8(table + page)?;
            if attr & VALID == 0 {
                continue;
            }
            let first = (seg << 28) | (page << 16);
            match runs.last_mut() {
                Some(r) if r.attr == attr && r.last.wrapping_add(1) == first => r.last = first | 0xffff,
                _ => runs.push(Run { first, last: first | 0xffff, attr }),
            }
        }
    }
    Some(runs)
}
