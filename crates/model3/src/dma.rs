//! The later board's PCI device 13: the way to the 3D hardware.
//!
//! On `srally2`'s board PCI device 13 is not the 3D hardware itself but
//! a device that says it is 0x1786_11DB, which the game puts at
//! 0xC200_0000 and reaches the 3D hardware through: it copies words
//! from RAM to an address of the 3D hardware's (what the first board's
//! games use the SCSI chip's scripts for), and it reads and writes the
//! 3D hardware's configuration registers and reads its status words.
//!
//! What is here is what `srally2`'s code uses and no more
//! (docs/hw/model3.md, "The later board"). The registers are
//! little-endian. `Bus` makes the copies, since they move the board's
//! memory.

use crate::pci13;
use std::collections::BTreeMap;

/// The device number, and the ID the game wants of it.
pub const PCI_DEVICE: u32 = 13;
pub const PCI_ID: u32 = 0x1786_11db;
/// The configuration register the game sets the device's address with.
pub const PCI_BASE: u32 = 0x10;
/// How much address space the model's registers take (the game uses the
/// first 0x18 bytes; how much the device has is unknown).
pub const SIZE: u32 = 0x20;

/// A copy: where the words are, where they go, and how many. Writing
/// the count starts it.
pub const SOURCE: usize = 0x00;
pub const DEST: usize = 0x04;
pub const WORDS: usize = 0x08;
/// A byte; bit 7 is set while the device is busy. The game waits for it
/// to be clear before it starts a copy or uses `DATA`.
pub const STATUS: usize = 0x0c;
pub const STATUS_BUSY: u8 = 0x80;
/// Bit 0 of the same byte: a copy has been made. `vs2`'s handler
/// (`0x3028`) looks for it, writes the bit to `ACK` until it reads
/// clear, and sends the next piece. The device interrupts for it when
/// the bit is set in `ENABLE` too: `vs2` writes 1 there at set-up and
/// waits for the handler; `srally2` writes `0x80` and waits on
/// `STATUS_BUSY` instead. (That reading of the two bytes is by those
/// two games' code alone.)
pub const STATUS_DONE: u8 = 0x01;
pub const ACK: usize = 0x0d;
pub const ENABLE: usize = 0x0e;
/// Which word of the 3D hardware's `DATA` is: `SELECT_CONFIG` and a
/// configuration register's number, or `SELECT_STATUS` and four times a
/// status word's.
pub const SELECT: usize = 0x10;
pub const DATA: usize = 0x14;
pub const SELECT_CONFIG: u32 = 0x2000_0000;
pub const SELECT_STATUS: u32 = 0x8000_0000;
/// The part of `SELECT` that is the register's number or the word's.
pub const SELECT_WHICH: u32 = 0x3c;

/// A copy the device made, or is to make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Copy {
    /// The count of instructions the processor had run.
    pub at: u64,
    pub source: u32,
    pub dest: u32,
    /// How many 32-bit words.
    pub words: u32,
    /// The first two words copied (zero for what a shorter copy lacks).
    pub head: [u32; 2],
}

#[derive(Clone, Default)]
pub struct Device {
    regs: [u8; SIZE as usize],
    /// The PCI configuration registers the game writes, by number.
    config: [u32; 16],
    /// Copies made, the words they moved, and the first of them.
    pub copies: u64,
    pub words: u64,
    pub first_copies: Vec<Copy>,
    /// The last `keep` copies.
    pub last_copies: std::collections::VecDeque<Copy>,
    pub keep: usize,
    /// How many words the picture has in all whose first two words were
    /// the last copy to the 3D hardware's picture port.
    picture: Option<u32>,
    /// What was asked of the 3D hardware through `SELECT` and `DATA`, by
    /// the word selected and whether it was written: how many times,
    /// and the first value written or read.
    pub asked: BTreeMap<(u32, bool), (u64, u32)>,
}

impl Device {
    /// A PCI configuration register, as a little-endian value.
    pub fn config_read(&self, reg: u32) -> u32 {
        match reg {
            0 => PCI_ID,
            r => self.config.get(r as usize / 4).copied().unwrap_or(0),
        }
    }

    /// Write the low `len` bytes of one.
    pub fn config_write(&mut self, reg: u32, len: usize, value: u32) {
        if let Some(c) = self.config.get_mut(reg as usize / 4).filter(|_| reg != 0) {
            let mask = if len >= 4 { !0 } else { (1 << (8 * len)) - 1 };
            *c = *c & !mask | value & mask;
        }
    }

    /// Where the game has put the registers, once it has.
    pub fn base(&self) -> Option<u32> {
        Some(self.config[PCI_BASE as usize / 4] & !(SIZE - 1)).filter(|&b| b != 0)
    }

    /// The register `len` bytes at `addr` start at.
    pub fn reg(&self, addr: u32, len: usize) -> Option<usize> {
        let o = addr.checked_sub(self.base()?)? as usize;
        (o + len <= SIZE as usize).then_some(o)
    }

    fn word(&self, reg: usize) -> u32 {
        u32::from_le_bytes([self.regs[reg], self.regs[reg + 1], self.regs[reg + 2], self.regs[reg + 3]])
    }

    /// Count a use of `DATA`.
    fn ask(&mut self, write: bool, value: u32) {
        self.asked.entry((self.word(SELECT), write)).or_insert((0, value)).0 += 1;
    }

    /// The word of the 3D hardware's that `SELECT` names, if the model
    /// knows it: a configuration register, or the first status word.
    fn selected(&self, target: &pci13::Device) -> Option<u32> {
        let select = self.word(SELECT);
        let which = select & SELECT_WHICH;
        match select & !SELECT_WHICH {
            SELECT_CONFIG => Some(target.config_read(which)),
            SELECT_STATUS if which == 0 => Some(target.status),
            _ => None,
        }
    }

    /// Read `len` bytes at register `reg`, the first the most
    /// significant (as the CPU has them). `target` is the 3D hardware.
    pub fn read(&mut self, reg: usize, len: usize, target: &pci13::Device) -> u32 {
        if (DATA..DATA + 4).contains(&reg) {
            let value = self.selected(target).unwrap_or(0);
            self.regs[DATA..DATA + 4].copy_from_slice(&value.to_le_bytes());
            self.ask(false, value);
        }
        self.regs[reg..reg + len].iter().fold(0, |v, &b| v << 8 | u32::from(b))
    }

    /// Write `len` bytes at register `reg`, the most significant of
    /// `value` first; gives the copy to make, if that starts one.
    pub fn write(&mut self, reg: usize, len: usize, value: u32, target: &mut pci13::Device) -> Option<Copy> {
        for (k, b) in self.regs[reg..reg + len].iter_mut().enumerate() {
            *b = (value >> (8 * (len - 1 - k))) as u8;
        }
        // The device is never busy in the model: a copy is made at once.
        self.regs[STATUS] &= !STATUS_BUSY;
        let last = reg + len - 1;
        if (reg..=last).contains(&ACK) {
            self.regs[STATUS] &= !(self.regs[ACK] & !STATUS_BUSY);
        }
        if (WORDS..WORDS + 4).contains(&last) {
            self.regs[STATUS] |= STATUS_DONE;
        }
        if (DATA..DATA + 4).contains(&last) {
            let value = self.word(DATA);
            self.ask(true, value);
            let select = self.word(SELECT);
            if select & !SELECT_WHICH == SELECT_CONFIG {
                target.config_write(select & SELECT_WHICH, 4, value);
            }
        }
        (WORDS..WORDS + 4).contains(&last).then(|| Copy {
            source: self.word(SOURCE),
            dest: self.word(DEST),
            words: self.word(WORDS),
            ..Copy::default()
        })
    }

    /// Whether a copy turns each word's bytes round: bit 7 of `ENABLE`.
    /// `srally2`, whose tables in RAM are words as its CPU has them,
    /// writes `0x80` there, and `vs2`, whose tables are words low byte
    /// first (as the first board's games keep theirs for the SCSI
    /// chip to move), writes 1. A reading by those two.
    pub fn turns(&self) -> bool {
        self.regs[ENABLE] & 0x80 != 0
    }

    /// Whether the device wants its interrupt: a copy is done, not
    /// yet acknowledged, and the game asked to be told.
    pub fn irq(&self) -> bool {
        self.regs[STATUS] & self.regs[ENABLE] & STATUS_DONE != 0
    }

    /// A copy goes to the 3D hardware's picture port. The game sends a
    /// picture there in two copies, its two words and then its points,
    /// and from the ROM a word short of the length its first word
    /// gives: how far into the picture this copy starts, in bytes, and
    /// how many words it is short.
    pub fn picture_part(&mut self, c: &Copy) -> (u32, u32) {
        if c.words == 2 {
            self.picture = Some((c.head[0].saturating_add(4)) / 8);
            return (0, 0);
        }
        match self.picture.take() {
            Some(words) => (8, u32::from(words == c.words + 3)),
            None => (0, 0),
        }
    }

    /// Count a copy made.
    pub fn copied(&mut self, c: Copy) {
        self.copies += 1;
        self.words += u64::from(c.words);
        if self.first_copies.len() < 16 {
            self.first_copies.push(c);
        }
        if self.keep > 0 {
            if self.last_copies.len() == self.keep {
                self.last_copies.pop_front();
            }
            self.last_copies.push_back(c);
        }
    }
}

// Save states: the registers, the counts and the picture under way; the
// lists of copies and of what was asked stay as they are.
state::fields!(Device { regs, config, copies, words, picture });
