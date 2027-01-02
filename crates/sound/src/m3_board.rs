//! The Model 3 sound board, as far as its program shows it: Model 2's
//! (`board.rs`: a 68000, an SCSP with its RAM at 0, a latch at 0x400001,
//! the program at 0x600000, samples from 0x800000) with a second SCSP,
//! its RAM at 0x200000 and its registers at 0x300000, and the latch's
//! bit 4 choosing between two banks of samples. Where the program does
//! not show it (docs/hw/model3.md, "The sound board"), the 68000's clock, which SCSP
//! hears the main board and how the two are mixed are taken from Model 2
//! or guessed, and marked so there.

use crate::board::{CPU_HZ, SAMPLE_RATE};
use crate::scsp::{Scsp, RAM_SIZE};
use m68k::Cpu;
use std::collections::{BTreeMap, VecDeque};

const CYCLES_PER_SAMPLE: i32 = (CPU_HZ / SAMPLE_RATE) as i32;
/// One 10-bit frame at 31.25 kbaud, in thousandths of a sample.
const BYTE_TIME: u32 = SAMPLE_RATE * 10 * 1000 / 31_250;

/// Where the 68000 has each SCSP's RAM and registers.
pub const RAM_BASE: [u32; 2] = [0, 0x20_0000];
pub const REG_BASE: [u32; 2] = [0x10_0000, 0x30_0000];
const REG_SIZE: u32 = 0x1_0000;
const LATCH: u32 = 0x40_0000;
pub const ROM_BASE: u32 = 0x60_0000;
pub const SAMPLE_BASE: u32 = 0x80_0000;
/// Where in the samples the second bank starts (sockets 23 and 25, where
/// the first is 22 and 24), and the latch's bit that chooses it: the
/// programs set it from the top byte of the address of what they copy
/// (docs/hw/model3.md, "The sound board").
pub const BANK: u32 = 0x80_0000;
pub const BANK_BIT: u8 = 0x10;

/// What a part of the 68000's map is.
enum Place {
    Ram(usize, usize),
    Reg(usize, u32),
    Latch,
    Rom(usize),
    Samples(usize),
    Nothing,
}

/// What the 68000 sees.
pub struct Bus {
    pub scsp: [Scsp; 2],
    pub rom: Vec<u8>,
    pub samples: Vec<u8>,
    /// The byte last written to the latch, and how many were.
    pub latch: u8,
    pub latch_writes: u64,
    /// Reset in progress: the vectors are read from the program.
    boot: bool,
    pc: u32,
    /// Accesses to nothing known, by 64 KB page and kind (true: a
    /// write): how many, and the first's address and instruction.
    pub unknown: BTreeMap<(u32, bool), (u64, u32, u32)>,
    pub sample_reads: u64,
    /// When kept: each latch write's instruction and byte and the first
    /// read of the samples after it (0 if none yet), and the reads of the
    /// samples by the latch's byte and 64 KB page.
    pub latch_log: Option<Vec<(u32, u8, u32)>>,
    pub sample_pages: Option<BTreeMap<(u8, u32), u64>>,
}

impl Bus {
    fn place(&self, addr: u32) -> Place {
        let addr = addr & 0xff_ffff;
        if self.boot && addr < 8 {
            return Place::Rom(addr as usize);
        }
        for n in 0..2 {
            if let Some(o) = addr.checked_sub(RAM_BASE[n]).filter(|&o| (o as usize) < RAM_SIZE) {
                return Place::Ram(n, o as usize);
            }
            if let Some(o) = addr.checked_sub(REG_BASE[n]).filter(|&o| o < REG_SIZE) {
                return Place::Reg(n, o);
            }
        }
        match addr {
            LATCH..=0x40_0001 => Place::Latch,
            ROM_BASE..SAMPLE_BASE if ((addr - ROM_BASE) as usize) < self.rom.len() => {
                Place::Rom((addr - ROM_BASE) as usize)
            }
            SAMPLE_BASE.. => {
                let o = (addr - SAMPLE_BASE + if self.latch & BANK_BIT != 0 { BANK } else { 0 }) as usize;
                if o < self.samples.len() {
                    Place::Samples(o)
                } else {
                    Place::Nothing
                }
            }
            _ => Place::Nothing,
        }
    }

    fn note(&mut self, addr: u32, write: bool) {
        let e = self.unknown.entry((addr >> 16, write)).or_insert((0, addr, self.pc));
        e.0 += 1;
    }
}

impl m68k::Bus for Bus {
    fn read8(&mut self, addr: u32) -> u8 {
        match self.place(addr) {
            Place::Ram(n, o) => self.scsp[n].ram[o],
            Place::Reg(n, o) => {
                let w = self.scsp[n].read_reg(o & 0xfff, o & 1 != 0);
                if o & 1 != 0 {
                    w as u8
                } else {
                    (w >> 8) as u8
                }
            }
            Place::Latch => self.latch,
            Place::Rom(o) => self.rom[o],
            Place::Samples(o) => {
                self.sample_reads += 1;
                if let Some(p) = &mut self.sample_pages {
                    *p.entry((self.latch, addr & 0xff_0000)).or_insert(0) += 1;
                }
                if let Some(e) = self.latch_log.as_mut().and_then(|l| l.last_mut()).filter(|e| e.2 == 0) {
                    e.2 = addr & 0xff_ffff;
                }
                self.samples[o]
            }
            Place::Nothing => {
                self.note(addr, false);
                0xff
            }
        }
    }

    fn read16(&mut self, addr: u32) -> u16 {
        // The RAM's and the program's two bytes at once, where both are
        // there (what two `read8`s give).
        let pair = |m: &[u8], o: usize| m.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
        match self.place(addr) {
            Place::Reg(n, o) => self.scsp[n].read_reg(o & 0xfff, true),
            Place::Ram(n, o) if addr & 1 == 0 => match pair(&self.scsp[n].ram, o) {
                Some(w) => w,
                None => (self.read8(addr) as u16) << 8 | self.read8(addr + 1) as u16,
            },
            Place::Rom(o) if !self.boot && addr & 1 == 0 => match pair(&self.rom, o) {
                Some(w) => w,
                None => (self.read8(addr) as u16) << 8 | self.read8(addr + 1) as u16,
            },
            _ => (self.read8(addr) as u16) << 8 | self.read8(addr + 1) as u16,
        }
    }

    fn write8(&mut self, addr: u32, v: u8) {
        match self.place(addr) {
            Place::Ram(n, o) => self.scsp[n].ram[o] = v,
            Place::Reg(n, o) => {
                let (w, mask) = if o & 1 != 0 { (v as u16, 0x00ff) } else { ((v as u16) << 8, 0xff00) };
                self.scsp[n].write_reg(o & 0xfff, w, mask);
            }
            Place::Latch => {
                (self.latch, self.latch_writes) = (v, self.latch_writes + 1);
                if let Some(log) = &mut self.latch_log {
                    log.push((self.pc, v, 0));
                }
            }
            Place::Rom(_) | Place::Samples(_) | Place::Nothing => self.note(addr, true),
        }
    }

    fn write16(&mut self, addr: u32, v: u16) {
        match self.place(addr) {
            Place::Reg(n, o) => self.scsp[n].write_reg(o & 0xfff, v, 0xffff),
            Place::Latch => self.write8(addr | 1, v as u8),
            _ => {
                self.write8(addr, (v >> 8) as u8);
                self.write8(addr + 1, v as u8);
            }
        }
    }
}

pub struct Board {
    pub cpu: Cpu,
    pub bus: Bus,
    /// The main board's bytes not yet through the serial link.
    link: VecDeque<u8>,
    link_time: u32,
    cycles: i32,
    pub instructions: u64,
}

impl Board {
    /// The board with its program and samples as the 68000 reads them,
    /// reset.
    pub fn new(rom: Vec<u8>, samples: Vec<u8>) -> Board {
        let mut bus = Bus {
            scsp: [Scsp::new(), Scsp::new()],
            rom,
            samples,
            latch: 0,
            latch_writes: 0,
            boot: true,
            pc: 0,
            unknown: BTreeMap::new(),
            sample_reads: 0,
            latch_log: None,
            sample_pages: None,
        };
        let mut cpu = Cpu::new();
        cpu.reset(&mut bus);
        bus.boot = false;
        Board { cpu, bus, link: VecDeque::new(), link_time: BYTE_TIME, cycles: 0, instructions: 0 }
    }

    /// A byte from the main board, which reaches the first SCSP's
    /// MIDI-in at the link's rate.
    pub fn midi_in(&mut self, byte: u8) {
        self.link.push_back(byte);
    }

    pub fn link_pending(&self) -> usize {
        self.link.len()
    }

    /// Make `samples` stereo samples at 44.1 kHz, appended to `out` left
    /// and right in turn: the two SCSPs' outputs added.
    pub fn run(&mut self, samples: usize, out: &mut Vec<i16>) {
        out.reserve(samples * 2);
        for _ in 0..samples {
            self.link_time = (self.link_time + 1000).min(BYTE_TIME);
            if self.link_time >= BYTE_TIME {
                if let Some(b) = self.link.pop_front() {
                    self.bus.scsp[0].midi_in(b);
                    self.link_time -= BYTE_TIME;
                }
            }
            self.cycles += CYCLES_PER_SAMPLE;
            while self.cycles > 0 {
                self.cpu.set_irq(self.bus.scsp[0].irq().max(self.bus.scsp[1].irq()));
                self.bus.pc = self.cpu.pc;
                self.cycles -= self.cpu.step(&mut self.bus) as i32;
                self.instructions += 1;
            }
            let (a, b) = (self.bus.scsp[0].sample(), self.bus.scsp[1].sample());
            out.push(a.0.saturating_add(b.0));
            out.push(a.1.saturating_add(b.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use m68k::Bus as _;

    /// A program of nothing but its reset vectors and a branch to itself.
    fn board() -> Board {
        let mut rom = vec![0; 0x200];
        rom[..8].copy_from_slice(&[0, 0, 0x20, 0, 0, 0x60, 0x01, 0x00]);
        rom[0x100..0x102].copy_from_slice(&[0x60, 0xfe]);
        Board::new(rom, vec![0x12, 0x34])
    }

    #[test]
    fn the_68000_has_two_scsps_each_with_its_ram_and_registers() {
        let mut b = board();
        assert_eq!((b.cpu.a[7], b.cpu.pc), (0x2000, 0x60_0100), "the vectors come from the program");
        let bus = &mut b.bus;
        bus.write16(0x1234, 0xa1b2);
        bus.write16(0x20_1234, 0xc3d4);
        assert_eq!(
            (&bus.scsp[0].ram[0x1234..0x1236], &bus.scsp[1].ram[0x1234..0x1236]),
            (&[0xa1, 0xb2][..], &[0xc3, 0xd4][..])
        );
        assert_eq!((bus.read16(0x1234), bus.read16(0x20_1234)), (0xa1b2, 0xc3d4));
        // The master volume is the low four bits of each chip's 0x400.
        bus.write16(0x10_0400, 0x000f);
        bus.write8(0x30_0401, 0x07);
        assert_eq!((bus.scsp[0].common_reg(0x400) & 15, bus.scsp[1].common_reg(0x400) & 15), (15, 7));
        bus.write8(0x40_0001, 0x2d);
        assert_eq!((bus.latch, bus.latch_writes), (0x2d, 1));
        assert_eq!((bus.read16(0x60_0100), bus.read16(0x80_0000), bus.sample_reads), (0x60fe, 0x1234, 2));
        assert!(bus.unknown.is_empty());
        // Past the samples, and between the devices, is nothing.
        bus.read8(0x80_0002);
        bus.write8(0x50_0000, 1);
        assert_eq!(bus.unknown.len(), 2);
        assert_eq!(bus.unknown[&(0x50, true)], (1, 0x50_0000, 0));
    }

    /// The latch's bit 4 turns the window at 0x800000 to the second bank,
    /// and a saved board copies on from the bank it was in.
    #[test]
    fn the_latch_chooses_the_bank_and_a_state_keeps_it() {
        let mut rom = vec![0; 0x200];
        rom[..8].copy_from_slice(&[0, 0, 0x20, 0, 0, 0x60, 0x01, 0x00]);
        // move.b #$10,$400001; lea $800000,a0; lea $1000.w,a1;
        // loop: move.w (a0)+,(a1)+; bra.s loop
        let code = [0x13fc, 0x0010, 0x0040, 0x0001, 0x41f9, 0x0080, 0x0000, 0x43f8, 0x1000, 0x32d8, 0x60fc];
        for (i, w) in code.iter().enumerate() {
            rom[0x100 + 2 * i..0x102 + 2 * i].copy_from_slice(&u16::to_be_bytes(*w));
        }
        let mut samples = vec![0u8; BANK as usize + 0x1000];
        for (i, b) in samples[BANK as usize..].iter_mut().enumerate() {
            *b = (i * 7 % 251) as u8 + 1;
        }
        let board = || Board::new(rom.clone(), samples.clone());
        let mut a = board();
        let mut out = Vec::new();
        a.run(60, &mut out);
        assert_eq!(a.bus.latch, BANK_BIT);
        let saved = state::to_bytes(&a);
        let mut b = board();
        state::State::load(&mut b, &mut state::Reader::new(&saved)).unwrap();
        a.run(150, &mut out);
        b.run(150, &mut out);
        let copied = &samples[BANK as usize..];
        assert_eq!(&a.bus.scsp[0].ram[0x1000..0x2000], copied, "the second bank, not the first");
        assert_eq!(&b.bus.scsp[0].ram[0x1000..0x2000], copied, "the loaded board goes on in the second bank");
        // Past the end of the samples is nothing.
        let bus = &mut b.bus;
        bus.read8(0x80_1000);
        assert!(bus.unknown.contains_key(&(0x80, false)));
        bus.latch = 0;
        assert_eq!(bus.read8(0x80_1000), 0);
    }

    #[test]
    fn a_byte_from_the_main_board_reaches_the_first_scsp() {
        let mut b = board();
        b.midi_in(0xa0);
        let mut out = Vec::new();
        b.run(64, &mut out);
        assert_eq!((out.len(), b.link_pending()), (128, 0));
        assert_eq!((b.bus.scsp[0].stats.midi_in, b.bus.scsp[1].stats.midi_in), (1, 0));
        assert!(b.instructions > 0 && b.cpu.pc == 0x60_0100);
    }
}

// Save states: the 68000, the two SCSPs and the link; the program, the
// samples and the records of accesses stay as they are.
state::fields!(Board { cpu, bus, link, link_time, cycles, instructions });
state::fields!(Bus { scsp, latch, latch_writes, boot, pc });
