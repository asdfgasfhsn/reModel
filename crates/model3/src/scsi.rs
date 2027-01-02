//! The SCSI controller the games copy memory with.
//!
//! The games ask PCI device 14 for its ID and go on only if it is
//! 0x0001_1000: vendor 0x1000, device 1, which is Symbios Logic's 53C810
//! SCSI controller. They never touch a SCSI bus. They use the chip's
//! script processor: they write a short script to RAM (a memory move, or
//! several, and an interrupt instruction), point the chip at it and start
//! it one instruction at a time, taking an interrupt after each.
//!
//! What is here is what the games' code uses, and no more
//! (docs/hw/model3.md). The register names and bits are the chip's data
//! manual's, from memory of it and not checked against it; each one used
//! here also shows in the games' own code. `Bus` runs the scripts, since
//! they move the board's memory.

/// The device number the games ask, and the ID they want.
pub const PCI_DEVICE: u32 = 14;
pub const PCI_ID: u32 = 0x0001_1000;
/// The configuration register the games set the chip's address with.
pub const PCI_BASE: u32 = 0x14;
/// How much address space the registers take.
pub const SIZE: u32 = 0x100;

/// DMA status: why the script stopped. Reading it clears it and the
/// chip's interrupt.
pub const DSTAT: usize = 0x0c;
/// A step finished in single-step mode.
pub const DSTAT_SSI: u8 = 0x08;
/// The script ran an interrupt instruction.
pub const DSTAT_SIR: u8 = 0x04;
/// The script held an instruction the chip (here: this model) does not
/// know.
pub const DSTAT_IID: u8 = 0x01;
/// Interrupt status; bit 0 says DSTAT has something.
pub const ISTAT: usize = 0x14;
pub const ISTAT_DIP: u8 = 0x01;
/// The script pointer, a little-endian word: the next instruction.
pub const DSP: usize = 0x2c;
/// The word after an interrupt instruction, when one ran.
pub const DSPS: usize = 0x30;
/// DMA mode. The games write 0xC1: bit 0 is manual start, so that
/// writing DSP does not start the script.
pub const DMODE: usize = 0x38;
pub const DMODE_MAN: u8 = 0x01;
/// Which DSTAT bits interrupt. The games set bit 3.
pub const DIEN: usize = 0x39;
/// DMA control: the games set single-step and start together (0x14).
pub const DCNTL: usize = 0x3b;
pub const DCNTL_SSM: u8 = 0x10;
pub const DCNTL_STD: u8 = 0x04;

/// A script instruction, from its first word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruction {
    /// Copy so many bytes; the next two words are the source and the
    /// destination.
    Move {
        bytes: u32,
    },
    /// Stop and interrupt; the next word is kept in DSPS.
    Interrupt,
    Unknown,
}

/// The interrupt instruction as the games write it (unconditional).
pub const INTERRUPT: u32 = 0x9808_0000;

impl Instruction {
    pub fn of(word: u32) -> Instruction {
        match word {
            INTERRUPT => Instruction::Interrupt,
            w if w >> 29 == 6 => Instruction::Move { bytes: w & 0x00ff_ffff },
            _ => Instruction::Unknown,
        }
    }
}

/// A memory move the chip made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// The count of instructions the processor had run.
    pub at: u64,
    pub source: u32,
    pub dest: u32,
    pub bytes: u32,
    /// The first eight bytes moved, as two little-endian words (zero for
    /// what a shorter move lacks).
    pub head: [u32; 2],
}

pub struct Chip {
    regs: [u8; SIZE as usize],
    /// The PCI configuration registers the games write, by number.
    config: [u32; 16],
    /// Memory moves run, the bytes they moved, and the first of them
    /// (source, destination, bytes).
    pub moves: u64,
    pub bytes: u64,
    pub first_moves: Vec<(u32, u32, u32)>,
    /// The last `keep` moves.
    pub last_moves: std::collections::VecDeque<Move>,
    pub keep: usize,
    /// The first instruction met that the model does not know: where,
    /// and its first word.
    pub unknown: Option<(u32, u32)>,
}

impl Default for Chip {
    fn default() -> Chip {
        Chip {
            regs: [0; SIZE as usize],
            config: [0; 16],
            moves: 0,
            bytes: 0,
            first_moves: Vec::new(),
            last_moves: std::collections::VecDeque::new(),
            keep: 0,
            unknown: None,
        }
    }
}

impl Chip {
    /// Count a memory move.
    pub fn moved(&mut self, m: Move) {
        let Move { source, dest, bytes, .. } = m;
        self.moves += 1;
        self.bytes += u64::from(bytes);
        if self.first_moves.len() < 16 {
            self.first_moves.push((source, dest, bytes));
        }
        if self.keep > 0 {
            if self.last_moves.len() == self.keep {
                self.last_moves.pop_front();
            }
            self.last_moves.push_back(m);
        }
    }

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

    /// Where the games have put the registers, once they have.
    pub fn base(&self) -> Option<u32> {
        Some(self.config[PCI_BASE as usize / 4] & !(SIZE - 1)).filter(|&b| b != 0)
    }

    /// Whether the chip asks for an interrupt.
    pub fn irq(&self) -> bool {
        self.regs[DSTAT] & self.regs[DIEN] != 0
    }

    pub fn read(&mut self, reg: usize) -> u8 {
        match reg {
            DSTAT => std::mem::take(&mut self.regs[DSTAT]),
            ISTAT => self.regs[ISTAT] & !ISTAT_DIP | if self.regs[DSTAT] != 0 { ISTAT_DIP } else { 0 },
            r => self.regs[r],
        }
    }

    /// Write a register; true if that starts the script.
    pub fn write(&mut self, reg: usize, value: u8) -> bool {
        match reg {
            DSTAT => false,
            DCNTL => {
                self.regs[DCNTL] = value & !DCNTL_STD;
                value & DCNTL_STD != 0
            }
            r => {
                self.regs[r] = value;
                // The last byte of the script's pointer starts the
                // script, unless the chip is set to start by hand
                // (`lostwsga` leaves it so, and waits for the script's
                // end after writing the pointer alone).
                r == DSP + 3 && self.regs[DMODE] & DMODE_MAN == 0
            }
        }
    }

    pub fn word(&self, reg: usize) -> u32 {
        u32::from_le_bytes([self.regs[reg], self.regs[reg + 1], self.regs[reg + 2], self.regs[reg + 3]])
    }

    pub fn set_word(&mut self, reg: usize, value: u32) {
        self.regs[reg..reg + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Whether the script stops after each instruction.
    pub fn single_step(&self) -> bool {
        self.regs[DCNTL] & DCNTL_SSM != 0
    }

    /// Stop the script for a reason in DSTAT.
    pub fn stop(&mut self, why: u8) {
        self.regs[DSTAT] |= why;
    }
}

// Save states: the registers and the counts the machine's hash covers;
// the lists of moves and what was not known stay as they are.
state::fields!(Chip { regs, config, moves, bytes });
