//! Reference interpreter for the PowerPC 603e.
//!
//! Correctness over speed, as the i960's: this is the oracle a recompiler
//! will be checked against and the tracer that says which code runs. Every
//! instruction is decoded as it is fetched; nothing is cached yet.
//!
//! What software can see is modelled from the manuals: the user and
//! supervisor registers, exceptions (entry, `rfi`, the vectors and their
//! prefix), the decrementer and time base, address translation (the BATs,
//! then the segment registers and the 603e's two software-loaded TLBs,
//! with their miss exceptions, `tlbld`, `tlbli` and the temporary
//! registers), and the doze, nap and sleep states. Left out, each stopping
//! the run or counted in [`Diag`] so that a game needing it is noticed
//! (the list and what is unconfirmed: docs/hw/ppc603e.md):
//! - Direct-store segments, little-endian mode, and the external control
//!   instructions.
//! - Alignment, machine check, trace and breakpoint exceptions.
//! - Floating point: enabled exceptions, the OX, UX, XX, FR and FI bits,
//!   and directed rounding in arithmetic (`frsp` and `fctiw` honour it).
//! - An instruction word that is not a 603e instruction stops with
//!   [`Stop::Illegal`] unless [`Cpu::illegal_traps`] asks for the chip's
//!   program exception.

use crate::field;
use crate::{decode_op, fp, Op};
use std::collections::BTreeSet;

/// Memory and I/O as the CPU sees them, at physical addresses. Values are
/// the CPU's: `read32` returns the word whose most significant byte is at
/// `addr`.
pub trait Bus {
    fn read8(&mut self, addr: u32) -> u8;
    fn read16(&mut self, addr: u32) -> u16;
    fn read32(&mut self, addr: u32) -> u32;
    fn write8(&mut self, addr: u32, v: u8);
    fn write16(&mut self, addr: u32, v: u16);
    fn write32(&mut self, addr: u32, v: u32);
    fn read64(&mut self, addr: u32) -> u64 {
        let hi = u64::from(self.read32(addr));
        (hi << 32) | u64::from(self.read32(addr.wrapping_add(4)))
    }
    fn write64(&mut self, addr: u32, v: u64) {
        self.write32(addr, (v >> 32) as u32);
        self.write32(addr.wrapping_add(4), v as u32);
    }
    /// Side-effect-free instruction fetch. `None` for unmapped/non-code.
    fn fetch(&self, addr: u32) -> Option<u32>;
}

// Machine state register.
pub const MSR_POW: u32 = 1 << 18;
pub const MSR_TGPR: u32 = 1 << 17;
pub const MSR_ILE: u32 = 1 << 16;
pub const MSR_EE: u32 = 1 << 15;
pub const MSR_PR: u32 = 1 << 14;
pub const MSR_FP: u32 = 1 << 13;
pub const MSR_ME: u32 = 1 << 12;
pub const MSR_FE0: u32 = 1 << 11;
pub const MSR_SE: u32 = 1 << 10;
pub const MSR_BE: u32 = 1 << 9;
pub const MSR_FE1: u32 = 1 << 8;
pub const MSR_IP: u32 = 1 << 6;
pub const MSR_IR: u32 = 1 << 5;
pub const MSR_DR: u32 = 1 << 4;
pub const MSR_RI: u32 = 1 << 1;
pub const MSR_LE: u32 = 1;
/// The bits the 603e's MSR has.
const MSR_BITS: u32 = 0x0007_ff73;
/// What `rfi` restores from SRR1.
const MSR_RFI: u32 = 0x0000_ff73;
/// What an exception keeps of the MSR.
const MSR_KEPT: u32 = MSR_ILE | MSR_ME | MSR_IP;
/// What an exception saves of the MSR in SRR1 (the other bits say why).
const SRR1_MSR: u32 = 0x87c0_ffff;

// XER.
pub const XER_SO: u32 = 1 << 31;
pub const XER_OV: u32 = 1 << 30;
pub const XER_CA: u32 = 1 << 29;
/// The bits of XER there are.
pub const XER_BITS: u32 = 0xe000_007f;

/// HID0's DOZE, NAP and SLEEP: with one set, MSR[POW] stops the processor
/// until an interrupt.
const HID0_POWER_MODES: u32 = 0x00e0_0000;

// SRR1 bits of a program exception.
const PROGRAM_ILLEGAL: u32 = 1 << 19;
const PROGRAM_PRIVILEGED: u32 = 1 << 18;
const PROGRAM_TRAP: u32 = 1 << 17;
// DSISR and ISI SRR1 bits.
const FAULT_PROTECTION: u32 = 1 << 27;
const DSISR_STORE: u32 = 1 << 25;
const ISI_NO_EXECUTE: u32 = 1 << 28;
// SRR1 bits of a TLB miss (its top four bits are CR0).
const MISS_KEY: u32 = 1 << 19;
const MISS_INSTRUCTION: u32 = 1 << 18;
const MISS_WAY: u32 = 1 << 17;
const MISS_STORE: u32 = 1 << 16;
// Segment register bits.
const SR_DIRECT_STORE: u32 = 1 << 31;
const SR_KS: u32 = 1 << 30;
const SR_KP: u32 = 1 << 29;
const SR_NO_EXECUTE: u32 = 1 << 28;
const SR_VSID: u32 = 0x00ff_ffff;
/// The changed bit of a page table entry's second word.
const PTE_CHANGED: u32 = 0x80;
// Indices into `Cpu::tlb_regs`.
const DMISS: usize = 0;
const DCMP: usize = 1;
const HASH1: usize = 2;
const HASH2: usize = 3;
const IMISS: usize = 4;
const ICMP: usize = 5;
const RPA: usize = 6;

/// Exception vectors (offsets from 0, or from `0xFFF0_0000` with MSR[IP]).
pub mod vector {
    pub const RESET: u32 = 0x100;
    pub const DSI: u32 = 0x300;
    pub const ISI: u32 = 0x400;
    pub const EXTERNAL: u32 = 0x500;
    pub const PROGRAM: u32 = 0x700;
    pub const FP_UNAVAILABLE: u32 = 0x800;
    pub const DECREMENTER: u32 = 0x900;
    pub const SYSTEM_CALL: u32 = 0xc00;
    /// The 603e's own: a translation neither a BAT nor a TLB holds.
    pub const ITLB_MISS: u32 = 0x1000;
    pub const DTLB_LOAD_MISS: u32 = 0x1100;
    /// Also a store to a page whose TLB entry has the changed bit clear.
    pub const DTLB_STORE_MISS: u32 = 0x1200;
}

/// Why the interpreter stopped: something it does not model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Not a 603e instruction (a program exception on the chip).
    Illegal {
        pc: u32,
        word: u32,
    },
    /// No memory at the instruction's address.
    Fetch {
        pc: u32,
    },
    Unimplemented {
        pc: u32,
        what: &'static str,
    },
}

/// What ends an instruction early.
enum Exc {
    Stop(&'static str),
    Illegal,
    Program(u32),
    FpUnavailable,
    Dsi {
        ea: u32,
        dsisr: u32,
    },
    Isi(u32),
    /// `way`: the TLB entry `tlbld` or `tlbli` should replace.
    TlbMiss {
        ea: u32,
        access: Access,
        way: u32,
    },
    SystemCall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Fetch,
    Load,
    Store,
}

/// One entry of a TLB: a page of a virtual segment and the second word of
/// its page table entry (RPN, R, C, WIMG, PP).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TlbEntry {
    pub valid: bool,
    pub vsid: u32,
    /// The page's index in its segment: bits 4-19 of the address.
    pub page: u32,
    pub pte: u32,
}
state::fields!(TlbEntry { valid, vsid, page, pte });

/// One of the 603e's TLBs: 32 sets of two entries, chosen by the low five
/// bits of the page index, loaded by software (`tlbld`, `tlbli`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tlb {
    pub sets: [[TlbEntry; 2]; 32],
    /// A bit a set: the entry used less recently, the one to replace.
    replace: u32,
}
state::fields!(Tlb { sets, replace });

impl Tlb {
    fn set(ea: u32) -> usize {
        (ea >> 12) as usize & 31
    }

    fn page(ea: u32) -> u32 {
        (ea >> 12) & 0xffff
    }

    /// The entry for `ea` in segment `vsid` and which of the two it is.
    fn find(&mut self, vsid: u32, ea: u32) -> Option<(TlbEntry, u32)> {
        let set = Self::set(ea);
        let way = (0..2).find(|&way| {
            let e = &self.sets[set][way];
            e.valid && e.vsid == vsid && e.page == Self::page(ea)
        })?;
        self.used(set, way);
        Some((self.sets[set][way], way as u32))
    }

    fn used(&mut self, set: usize, way: usize) {
        self.replace = (self.replace & !(1 << set)) | (((way ^ 1) as u32) << set);
    }

    /// The entry of `ea`'s set to replace next.
    fn victim(&self, ea: u32) -> u32 {
        (self.replace >> Self::set(ea)) & 1
    }

    /// Load an entry, as `tlbld` and `tlbli` do.
    pub fn load(&mut self, ea: u32, way: u32, vsid: u32, pte: u32) {
        let (set, way) = (Self::set(ea), way as usize & 1);
        self.sets[set][way] = TlbEntry { valid: true, vsid, page: Self::page(ea), pte };
        self.used(set, way);
    }

    /// Drop both entries of `ea`'s set, as `tlbie` does.
    pub fn invalidate(&mut self, ea: u32) {
        self.sets[Self::set(ea)] = Default::default();
    }
}

/// What a page allows, from its PP bits and the segment's key: (read,
/// write).
fn page_access(pte: u32, key: bool) -> (bool, bool) {
    match (key, pte & 3) {
        (true, 0) => (false, false),
        (true, 1) | (_, 3) => (true, false),
        _ => (true, true),
    }
}

/// Counts of what ran that the model only approximates, and registers it
/// does not know. Not machine state: never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diag {
    /// `fres` and `frsqrte` executed (the chip's estimates come from
    /// tables; these are the rounded true values).
    pub estimates: u64,
    /// Arithmetic executed with a rounding mode other than to nearest
    /// (computed to nearest all the same).
    pub directed_rounding: u64,
    /// Exception bits raised while their enable bit was set (the chip
    /// would withhold the result and may take a program exception).
    pub fp_enabled_exceptions: u64,
    /// Special-purpose register numbers read or written that the 603e does
    /// not have (read as zero, writes dropped).
    pub unknown_spr: BTreeSet<u32>,
    /// Times the program read the decrementer or the time base: what it
    /// read depends on when it read it.
    pub clock_reads: u64,
}

#[derive(Clone)]
pub struct Cpu {
    pub gpr: [u32; 32],
    /// The floating-point registers, as bit patterns (doubles).
    pub fpr: [u64; 32],
    pub pc: u32,
    /// The condition register: CR0 is the top four bits.
    pub cr: u32,
    pub xer: u32,
    pub lr: u32,
    pub ctr: u32,
    pub msr: u32,
    /// The FPSCR without its two summary bits (FEX, VX): [`Cpu::fpscr`]
    /// gives the register as software reads it.
    pub fpscr: u32,
    pub srr0: u32,
    pub srr1: u32,
    pub dsisr: u32,
    pub dar: u32,
    pub sdr1: u32,
    pub ear: u32,
    pub sprg: [u32; 4],
    pub sr: [u32; 16],
    /// The instruction BATs, each upper then lower.
    pub ibat: [[u32; 2]; 4],
    pub dbat: [[u32; 2]; 4],
    pub hid0: u32,
    pub hid1: u32,
    pub iabr: u32,
    /// DMISS, DCMP, HASH1, HASH2, IMISS, ICMP, RPA: the software table
    /// search registers. A TLB miss fills the first six; `tlbld` and
    /// `tlbli` load an entry from the compare register and RPA.
    pub tlb_regs: [u32; 7],
    pub itlb: Tlb,
    pub dtlb: Tlb,
    /// How many times a segment register or a TLB entry has been
    /// written: for what keeps answers of [`Cpu::data_tlb`]. Not the
    /// processor's state (no comparison and no saved state has it).
    pub translations: u64,
    /// How many times a segment register or an instruction TLB entry
    /// has been written (not by `tlbld`): what an instruction fetch
    /// finds through the TLB holds while this and [`Cpu::code_key`] do.
    /// Not the processor's state either.
    pub code_translations: u64,
    /// What each of the last [`TLB_LOG`] of those writes was, by
    /// `translations` modulo its length: a data TLB set's entry
    /// (written or invalidated: the set), an instruction TLB entry
    /// only ([`WROTE_ITLB`]) or a segment register ([`WROTE_ALL`]). Not
    /// the processor's state either.
    pub tlb_log: [u8; TLB_LOG],
    /// The registers that stand in for r0-r3 while MSR[TGPR] is set (in a
    /// TLB miss handler), or r0-r3 themselves while it is: the four not in
    /// `gpr`.
    tgpr: [u32; 4],
    /// The processor version register: the board sets it.
    pub pvr: u32,
    /// Instructions executed (those spent stopped in a power-saving state
    /// count too: this is the model's clock).
    pub icount: u64,
    /// Take the program exception for an illegal instruction, as the chip
    /// does, instead of stopping.
    pub illegal_traps: bool,
    /// Stopped in doze, nap or sleep, until an interrupt is taken.
    pub waiting: bool,
    /// `lwarx` made a reservation.
    reserved: bool,
    /// The external interrupt line.
    irq: bool,
    /// A decrementer exception waits for MSR[EE].
    dec_pending: bool,
    /// Instructions per tick of the time base and decrementer.
    tb_period: u64,
    /// The time base is this plus the ticks so far.
    tb_offset: u64,
    /// The decrementer is this minus the ticks so far.
    dec_offset: u32,
    /// The `icount` at which the decrementer next passes zero.
    dec_deadline: u64,
    pub diag: Diag,
}

/// The writes [`Cpu::tlb_log`] keeps, and what it says of one that
/// was not of a data TLB set's entry.
pub const TLB_LOG: usize = 8;
pub const WROTE_ITLB: u8 = 32;
pub const WROTE_ALL: u8 = 255;

/// The MPC603e's version number in the PVR's upper half (the lower half is
/// the revision; which the boards carry is unconfirmed).
pub const PVR_603E: u32 = 0x0006_0100;

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether two sets of BAT registers are the same, without a branch
/// for each (asked at every entry to translated code).
fn same(a: &[[u32; 2]; 4], b: &[[u32; 2]; 4]) -> bool {
    a.iter().zip(b).fold(0, |d, (x, y)| d | (x[0] ^ y[0]) | (x[1] ^ y[1])) == 0
}

/// What a translation of addresses depends on, short of the page
/// tables ([`Cpu::code_key`], [`Cpu::data_key`]): the bits of the MSR
/// that matter and the BAT registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub msr: u32,
    pub bat: [[u32; 2]; 4],
}

impl Cpu {
    /// A processor after a hard reset.
    pub fn new() -> Self {
        let mut cpu = Cpu {
            gpr: [0; 32],
            fpr: [0; 32],
            pc: 0,
            cr: 0,
            xer: 0,
            lr: 0,
            ctr: 0,
            msr: 0,
            fpscr: 0,
            srr0: 0,
            srr1: 0,
            dsisr: 0,
            dar: 0,
            sdr1: 0,
            ear: 0,
            sprg: [0; 4],
            sr: [0; 16],
            ibat: [[0; 2]; 4],
            dbat: [[0; 2]; 4],
            hid0: 0,
            hid1: 0,
            iabr: 0,
            tlb_regs: [0; 7],
            itlb: Tlb::default(),
            dtlb: Tlb::default(),
            translations: 0,
            code_translations: 0,
            tlb_log: [0; TLB_LOG],
            tgpr: [0; 4],
            pvr: PVR_603E,
            icount: 0,
            illegal_traps: false,
            waiting: false,
            reserved: false,
            irq: false,
            dec_pending: false,
            tb_period: 1,
            tb_offset: 0,
            dec_offset: 0,
            dec_deadline: u64::MAX,
            diag: Diag::default(),
        };
        cpu.reset();
        cpu
    }

    /// Hard reset: exceptions vector to `0xFFFn_nnnn`, translation and
    /// interrupts are off, and execution starts at `0xFFF0_0100`. The
    /// architecture leaves most other registers undefined; they keep their
    /// values here (the TLBs too), and the BATs are made invalid.
    pub fn reset(&mut self) {
        self.set_msr(MSR_IP);
        self.pc = 0xfff0_0000 | vector::RESET;
        self.hid0 = 0;
        self.waiting = false;
        self.reserved = false;
        self.dec_pending = false;
        for bat in self.ibat.iter_mut().chain(&mut self.dbat) {
            bat[0] &= !3;
        }
        self.set_dec(0xffff_ffff);
        self.dec_pending = false;
    }

    // --- Interrupt lines and the clock.

    /// Drive the external interrupt line (level-sensitive).
    pub fn set_irq(&mut self, level: bool) {
        self.irq = level;
    }

    pub fn irq(&self) -> bool {
        self.irq
    }

    fn ticks(&self) -> u64 {
        self.icount / self.tb_period
    }

    /// How many instructions make one tick of the time base and the
    /// decrementer (on the chip, four bus clocks). Their values carry over.
    pub fn set_timebase_period(&mut self, instructions: u64) {
        let (tb, dec) = (self.timebase(), self.dec());
        self.tb_period = instructions.max(1);
        self.tb_offset = tb.wrapping_sub(self.ticks());
        self.dec_offset = dec.wrapping_add(self.ticks() as u32);
        self.schedule_dec();
    }

    /// The 64-bit time base (TBU and TBL).
    pub fn timebase(&self) -> u64 {
        self.tb_offset.wrapping_add(self.ticks())
    }

    pub fn set_timebase(&mut self, v: u64) {
        self.tb_offset = v.wrapping_sub(self.ticks());
    }

    /// The decrementer.
    pub fn dec(&self) -> u32 {
        self.dec_offset.wrapping_sub(self.ticks() as u32)
    }

    /// Write the decrementer. Its exception is raised when its top bit
    /// goes from 0 to 1: by counting down past zero, or by this write.
    pub fn set_dec(&mut self, v: u32) {
        if self.dec() & 0x8000_0000 == 0 && v & 0x8000_0000 != 0 {
            self.dec_pending = true;
        }
        self.dec_offset = v.wrapping_add(self.ticks() as u32);
        self.schedule_dec();
    }

    /// The `icount` up to which instructions only pass time for the
    /// decrementer: one that starts at this count or later may raise its
    /// exception.
    pub fn dec_quiet_until(&self) -> u64 {
        self.dec_deadline.saturating_sub(1)
    }

    /// The `icount` up to which instructions read a decrementer of the
    /// sign it has now (negative, zero or above): one that starts at
    /// this count or later may read another.
    pub fn dec_sign_until(&self) -> u64 {
        let dec = self.dec();
        // The ticks it keeps its sign for after this one.
        let more = match dec {
            0 => 0,
            1..=0x7fff_ffff => dec - 1,
            _ => dec - 0x8000_0000,
        };
        (self.ticks() + u64::from(more) + 1).saturating_mul(self.tb_period).saturating_sub(1)
    }

    /// The `icount` up to which instructions read a time base whose lower
    /// word is on the same side of `other` (below, equal or above) as
    /// `read` is: one that starts at this count or later may read a word
    /// on another side. No later than now if the next instruction may.
    pub fn tbl_side_until(&self, read: u32, other: u32) -> u64 {
        // An instruction that starts at count S reads the time base of
        // S + 1 (the count goes up first).
        let ticks = (self.icount + 1) / self.tb_period;
        let now = self.tb_offset.wrapping_add(ticks);
        let side = read.cmp(&other);
        if (now as u32).cmp(&other) != side {
            return self.icount;
        }
        // How many more ticks the lower word stays on that side.
        let more = match side {
            std::cmp::Ordering::Less => u64::from(other - now as u32),
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Greater => (1 << 32) - u64::from(now as u32),
        };
        // S + 1 < (ticks + more) * period, with one to spare.
        (ticks + more).saturating_mul(self.tb_period).saturating_sub(2)
    }

    /// The instruction TLB's bits of which entry of each set to replace
    /// next: a fetch through an entry sets its set's bit to the other.
    #[inline]
    pub fn code_tlb_replace(&self) -> u32 {
        self.itlb.replace
    }

    /// A fetch through an entry known to hold the page: those bits
    /// and-ed with `keep` and or-ed with `set` (as a fetch of the
    /// entry left them before).
    #[inline]
    pub fn code_tlb_used(&mut self, keep: u32, set: u32) {
        self.itlb.replace = self.itlb.replace & keep | set;
    }

    /// Where the instruction at `pc` is fetched from, as the processor
    /// is now; `None` where fetching it would take an exception.
    pub fn code_addr(&mut self, pc: u32) -> Option<u32> {
        self.insn_addr(pc).ok()
    }

    /// Whether this processor is `other` but for the instruction count:
    /// every register, the TLBs, what is pending and the diagnostics
    /// (which count reads of the clock, so a program that read it in
    /// between is not the same). For a machine that skips a wait loop:
    /// a pass that leaves the processor so does it again.
    pub fn same_but_icount(&self, other: &Cpu) -> bool {
        let Cpu {
            gpr,
            fpr,
            pc,
            cr,
            xer,
            lr,
            ctr,
            msr,
            fpscr,
            srr0,
            srr1,
            dsisr,
            dar,
            sdr1,
            ear,
            sprg,
            sr,
            ibat,
            dbat,
            hid0,
            hid1,
            iabr,
            tlb_regs,
            itlb,
            dtlb,
            translations: _,
            code_translations: _,
            tlb_log: _,
            tgpr,
            pvr,
            icount: _,
            illegal_traps,
            waiting,
            reserved,
            irq,
            dec_pending,
            tb_period,
            tb_offset,
            dec_offset,
            dec_deadline,
            diag,
        } = self;
        *gpr == other.gpr
            && *fpr == other.fpr
            && *pc == other.pc
            && *cr == other.cr
            && *xer == other.xer
            && *lr == other.lr
            && *ctr == other.ctr
            && *msr == other.msr
            && *fpscr == other.fpscr
            && *srr0 == other.srr0
            && *srr1 == other.srr1
            && *dsisr == other.dsisr
            && *dar == other.dar
            && *sdr1 == other.sdr1
            && *ear == other.ear
            && *sprg == other.sprg
            && *sr == other.sr
            && *ibat == other.ibat
            && *dbat == other.dbat
            && *hid0 == other.hid0
            && *hid1 == other.hid1
            && *iabr == other.iabr
            && *tlb_regs == other.tlb_regs
            && *itlb == other.itlb
            && *dtlb == other.dtlb
            && *tgpr == other.tgpr
            && *pvr == other.pvr
            && *illegal_traps == other.illegal_traps
            && *waiting == other.waiting
            && *reserved == other.reserved
            && *irq == other.irq
            && *dec_pending == other.dec_pending
            && *tb_period == other.tb_period
            && *tb_offset == other.tb_offset
            && *dec_offset == other.dec_offset
            && *dec_deadline == other.dec_deadline
            && *diag == other.diag
    }

    fn schedule_dec(&mut self) {
        // From v it reaches zero in v ticks and passes it on the next.
        let at = self.ticks().saturating_add(u64::from(self.dec()) + 1);
        self.dec_deadline = at.saturating_mul(self.tb_period);
    }

    // --- Registers with structure.

    /// The FPSCR as software reads it, with FEX and VX worked out.
    pub fn fpscr(&self) -> u32 {
        let mut v = self.fpscr;
        if v & fp::VX_ALL != 0 {
            v |= fp::VX;
        }
        // The enables, VE OE UE ZE XE, are bits 24-28: 0x80 down to 0x08.
        let raised = [(fp::VX, 0x80), (fp::OX, 0x40), (fp::UX, 0x20), (fp::ZX, 0x10), (fp::XX, 0x08)];
        if raised.iter().any(|&(x, e)| v & x != 0 && v & e != 0) {
            v |= fp::FEX;
        }
        v
    }

    /// Write the FPSCR (FEX and VX are not stored: they follow the rest).
    pub fn set_fpscr(&mut self, v: u32) {
        self.fpscr = v & !(fp::FEX | fp::VX | 0x800);
    }

    #[inline]
    fn cr_bit(&self, i: usize) -> bool {
        (self.cr >> (31 - i)) & 1 != 0
    }

    #[inline]
    fn set_cr_bit(&mut self, i: usize, v: bool) {
        let bit = 1 << (31 - i);
        self.cr = if v { self.cr | bit } else { self.cr & !bit };
    }

    /// Write CR field `n` (0 is CR0).
    #[inline]
    fn set_crf(&mut self, n: u32, nibble: u32) {
        let shift = 28 - 4 * n;
        self.cr = (self.cr & !(0xf << shift)) | ((nibble & 0xf) << shift);
    }

    /// CR0 from a result: its sign against zero, and XER[SO].
    #[inline]
    fn set_cr0(&mut self, r: u32) {
        let nibble = if (r as i32) < 0 {
            8
        } else if r != 0 {
            4
        } else {
            2
        };
        self.set_crf(0, nibble | (self.xer >> 31));
    }

    /// CR1 from the FPSCR's top four bits (a floating-point Rc).
    fn set_cr1(&mut self) {
        self.set_crf(1, self.fpscr() >> 28);
    }

    #[inline]
    fn set_ca(&mut self, carry: bool) {
        self.xer = if carry { self.xer | XER_CA } else { self.xer & !XER_CA };
    }

    #[inline]
    fn set_ov(&mut self, overflow: bool) {
        self.xer = if overflow { self.xer | XER_OV | XER_SO } else { self.xer & !XER_OV };
    }

    #[inline]
    fn ca(&self) -> u32 {
        (self.xer >> 29) & 1
    }

    // --- Exceptions.

    /// Write the MSR. Changing TGPR exchanges r0-r3 with the temporary
    /// registers.
    fn set_msr(&mut self, v: u32) {
        if (self.msr ^ v) & MSR_TGPR != 0 {
            for (r, t) in self.gpr.iter_mut().zip(&mut self.tgpr) {
                std::mem::swap(r, t);
            }
        }
        self.msr = v;
    }

    fn exception(&mut self, vector: u32, srr0: u32, srr1_bits: u32) {
        self.srr0 = srr0;
        self.srr1 = (self.msr & SRR1_MSR) | srr1_bits;
        let mut msr = self.msr & MSR_KEPT;
        if msr & MSR_ILE != 0 {
            msr |= MSR_LE;
        }
        self.set_msr(msr);
        self.waiting = false;
        self.pc = vector | if self.msr & MSR_IP != 0 { 0xfff0_0000 } else { 0 };
    }

    /// A translation that is in no BAT and no TLB: the 603e hands it to
    /// software, with what a table search needs in the miss, compare and
    /// hash registers, CR0 and the miss's kind in SRR1, and r0-r3 replaced
    /// by the temporary registers.
    fn tlb_miss(&mut self, pc: u32, ea: u32, access: Access, way: u32) {
        let sr = self.sr[(ea >> 28) as usize];
        let vsid = sr & SR_VSID;
        let compare = 0x8000_0000 | (vsid << 7) | ((ea >> 22) & 0x3f);
        // The page table group addresses of the architecture's hash, from
        // SDR1 (HTABORG in its top 16 bits, HTABMASK in its low 9).
        let hash = (vsid & 0x7_ffff) ^ Tlb::page(ea);
        let group = |hash: u32| {
            let upper = (self.sdr1 & 0x01ff_0000) | (((hash >> 10) & self.sdr1 & 0x1ff) << 16);
            (self.sdr1 & 0xfe00_0000) | upper | ((hash & 0x3ff) << 6)
        };
        let (hash1, hash2) = (group(hash), group(!hash & 0x7_ffff));
        let (miss, cmp, vector) = match access {
            Access::Fetch => (IMISS, ICMP, vector::ITLB_MISS),
            Access::Load => (DMISS, DCMP, vector::DTLB_LOAD_MISS),
            Access::Store => (DMISS, DCMP, vector::DTLB_STORE_MISS),
        };
        self.tlb_regs[miss] = ea;
        self.tlb_regs[cmp] = compare;
        self.tlb_regs[HASH1] = hash1;
        self.tlb_regs[HASH2] = hash2;
        let mut why = self.cr & 0xf000_0000;
        if self.key(sr) {
            why |= MISS_KEY;
        }
        if way != 0 {
            why |= MISS_WAY;
        }
        why |= match access {
            Access::Fetch => MISS_INSTRUCTION,
            Access::Load => 0,
            Access::Store => MISS_STORE,
        };
        self.exception(vector, pc, why);
        self.set_msr(self.msr | MSR_TGPR);
    }

    /// The protection key of a segment for the current privilege.
    fn key(&self, sr: u32) -> bool {
        let bit = if self.msr & MSR_PR != 0 { SR_KP } else { SR_KS };
        sr & bit != 0
    }

    fn supervisor(&self) -> Result<(), Exc> {
        if self.msr & MSR_PR != 0 {
            Err(Exc::Program(PROGRAM_PRIVILEGED))
        } else {
            Ok(())
        }
    }

    fn fp_available(&self) -> Result<(), Exc> {
        if self.msr & MSR_FP == 0 {
            Err(Exc::FpUnavailable)
        } else {
            Ok(())
        }
    }

    // --- Address translation.

    /// The block a BAT array maps `ea` into: the physical address and the
    /// block's PP bits.
    fn bat(&self, bats: &[[u32; 2]; 4], ea: u32) -> Option<(u32, u32)> {
        let valid = if self.msr & MSR_PR != 0 { 1 } else { 2 };
        bats.iter().find_map(|&[upper, lower]| {
            // BL: ones for the address bits inside the block, above the
            // 128 KB minimum.
            let block = (upper & 0x1ffc) << 15;
            let hit = upper & valid != 0 && (ea ^ upper) & 0xfffe_0000 & !block == 0;
            hit.then(|| {
                let inside = block | 0x1_ffff;
                ((lower & 0xfffe_0000 & !block) | (ea & inside), lower & 3)
            })
        })
    }

    fn insn_addr(&mut self, pc: u32) -> Result<u32, Exc> {
        if self.msr & MSR_IR == 0 {
            return Ok(pc);
        }
        match self.bat(&self.ibat, pc) {
            Some((_, 0)) => return Err(Exc::Isi(FAULT_PROTECTION)),
            Some((addr, _)) => return Ok(addr),
            None => {}
        }
        let sr = self.sr[(pc >> 28) as usize];
        if sr & SR_DIRECT_STORE != 0 {
            return Err(Exc::Stop("direct-store segment"));
        }
        if sr & SR_NO_EXECUTE != 0 {
            return Err(Exc::Isi(ISI_NO_EXECUTE));
        }
        let Some((entry, _)) = self.itlb.find(sr & SR_VSID, pc) else {
            let way = self.itlb.victim(pc);
            return Err(Exc::TlbMiss { ea: pc, access: Access::Fetch, way });
        };
        if !page_access(entry.pte, self.key(sr)).0 {
            return Err(Exc::Isi(FAULT_PROTECTION));
        }
        Ok((entry.pte & 0xffff_f000) | (pc & 0xfff))
    }

    #[inline]
    fn data_addr(&mut self, ea: u32, store: bool) -> Result<u32, Exc> {
        if self.msr & MSR_DR == 0 {
            return Ok(ea);
        }
        let dsisr = FAULT_PROTECTION | if store { DSISR_STORE } else { 0 };
        match self.bat(&self.dbat, ea) {
            // PP: 00 no access, x1 read only, 10 read and write.
            Some((_, 0)) => return Err(Exc::Dsi { ea, dsisr }),
            Some((_, pp)) if store && pp & 1 != 0 => return Err(Exc::Dsi { ea, dsisr }),
            Some((addr, _)) => return Ok(addr),
            None => {}
        }
        let sr = self.sr[(ea >> 28) as usize];
        if sr & SR_DIRECT_STORE != 0 {
            return Err(Exc::Stop("direct-store segment"));
        }
        let access = if store { Access::Store } else { Access::Load };
        let Some((entry, way)) = self.dtlb.find(sr & SR_VSID, ea) else {
            return Err(Exc::TlbMiss { ea, access, way: self.dtlb.victim(ea) });
        };
        let (read, write) = page_access(entry.pte, self.key(sr));
        if !read || (store && !write) {
            return Err(Exc::Dsi { ea, dsisr });
        }
        // The first store to a page goes to software, to record the change
        // in its page table and load the entry again: over this one.
        if store && entry.pte & PTE_CHANGED == 0 {
            return Err(Exc::TlbMiss { ea, access, way });
        }
        Ok((entry.pte & 0xffff_f000) | (ea & 0xfff))
    }

    fn ld8<B: Bus>(&mut self, bus: &mut B, ea: u32) -> Result<u8, Exc> {
        Ok(bus.read8(self.data_addr(ea, false)?))
    }
    fn ld16<B: Bus>(&mut self, bus: &mut B, ea: u32) -> Result<u16, Exc> {
        Ok(bus.read16(self.data_addr(ea, false)?))
    }
    fn ld32<B: Bus>(&mut self, bus: &mut B, ea: u32) -> Result<u32, Exc> {
        Ok(bus.read32(self.data_addr(ea, false)?))
    }
    fn ld64<B: Bus>(&mut self, bus: &mut B, ea: u32) -> Result<u64, Exc> {
        Ok(bus.read64(self.data_addr(ea, false)?))
    }
    fn st8<B: Bus>(&mut self, bus: &mut B, ea: u32, v: u8) -> Result<(), Exc> {
        bus.write8(self.data_addr(ea, true)?, v);
        Ok(())
    }
    fn st16<B: Bus>(&mut self, bus: &mut B, ea: u32, v: u16) -> Result<(), Exc> {
        bus.write16(self.data_addr(ea, true)?, v);
        Ok(())
    }
    fn st32<B: Bus>(&mut self, bus: &mut B, ea: u32, v: u32) -> Result<(), Exc> {
        bus.write32(self.data_addr(ea, true)?, v);
        Ok(())
    }
    fn st64<B: Bus>(&mut self, bus: &mut B, ea: u32, v: u64) -> Result<(), Exc> {
        bus.write64(self.data_addr(ea, true)?, v);
        Ok(())
    }

    /// rA, or zero when the field is 0.
    #[inline]
    fn base(&self, w: u32) -> u32 {
        match field::a(w) {
            0 => 0,
            a => self.gpr[a],
        }
    }

    /// A load or store's effective address: `d(rA|0)` for the D forms,
    /// `(rA|0) + rB` for the indexed ones (opcode 31).
    #[inline]
    fn ea(&self, w: u32) -> u32 {
        let offset = if w >> 26 == 31 { self.gpr[field::b(w)] } else { field::simm(w) };
        self.base(w).wrapping_add(offset)
    }

    /// The update forms leave the effective address in rA: the odd primary
    /// opcodes, and the indexed ones with bit 5 of the extended opcode.
    #[inline]
    fn update(&mut self, w: u32, ea: u32) {
        let update = if w >> 26 == 31 { w & 0x40 != 0 } else { (w >> 26) & 1 != 0 };
        if update {
            self.gpr[field::a(w)] = ea;
        }
    }

    // --- Special-purpose registers.

    fn spr_read(&mut self, n: u32) -> u32 {
        match n {
            1 => self.xer,
            8 => self.lr,
            9 => self.ctr,
            18 => self.dsisr,
            19 => self.dar,
            22 => self.read_dec(),
            25 => self.sdr1,
            26 => self.srr0,
            27 => self.srr1,
            272..=275 => self.sprg[(n - 272) as usize],
            282 => self.ear,
            287 => self.pvr,
            528..=535 => self.ibat[(n - 528) as usize / 2][(n & 1) as usize],
            536..=543 => self.dbat[(n - 536) as usize / 2][(n & 1) as usize],
            976..=982 => self.tlb_regs[(n - 976) as usize],
            1008 => self.hid0,
            1009 => self.hid1,
            1010 => self.iabr,
            _ => {
                self.diag.unknown_spr.insert(n);
                0
            }
        }
    }

    fn spr_write(&mut self, n: u32, v: u32) {
        match n {
            1 => self.xer = v & XER_BITS,
            8 => self.lr = v,
            9 => self.ctr = v,
            18 => self.dsisr = v,
            19 => self.dar = v,
            22 => self.set_dec(v),
            25 => self.sdr1 = v,
            26 => self.srr0 = v,
            27 => self.srr1 = v,
            272..=275 => self.sprg[(n - 272) as usize] = v,
            282 => self.ear = v,
            284 => self.set_timebase((self.timebase() & !0xffff_ffff) | u64::from(v)),
            285 => self.set_timebase((self.timebase() & 0xffff_ffff) | (u64::from(v) << 32)),
            // PVR and HID1 are read-only.
            287 | 1009 => {}
            528..=535 => self.ibat[(n - 528) as usize / 2][(n & 1) as usize] = v,
            536..=543 => self.dbat[(n - 536) as usize / 2][(n & 1) as usize] = v,
            976..=982 => self.tlb_regs[(n - 976) as usize] = v,
            1008 => self.hid0 = v,
            1010 => self.iabr = v,
            _ => {
                self.diag.unknown_spr.insert(n);
            }
        }
    }

    // --- Floating point.

    /// Raise FPSCR exception bits (FX with any that was clear).
    fn fp_raise(&mut self, flags: u32) {
        if flags == 0 {
            return;
        }
        if flags & !self.fpscr != 0 {
            self.fpscr |= fp::FX;
        }
        self.fpscr |= flags;
        let enables = self.fpscr;
        if (flags & fp::VX_ALL != 0 && enables & 0x80 != 0) || (flags & fp::ZX != 0 && enables & 0x10 != 0) {
            self.diag.fp_enabled_exceptions += 1;
        }
    }

    /// Finish an arithmetic instruction: flags, frD, the result class, CR1.
    fn fp_result(&mut self, w: u32, (bits, flags): (u64, u32), single: bool) {
        self.fp_raise(flags);
        self.fpr[field::d(w)] = bits;
        self.fpscr = (self.fpscr & !fp::FPRF) | (fp::class(bits, single) << 12);
        if field::rc(w) {
            self.set_cr1();
        }
    }

    // --- Execution.

    /// Run `steps` instructions, or until something is not modelled.
    pub fn run<B: Bus>(&mut self, bus: &mut B, steps: u64) -> Result<(), Stop> {
        for _ in 0..steps {
            self.step(bus)?;
        }
        Ok(())
    }

    /// Take a pending interrupt if they are enabled, then execute one
    /// instruction (none while stopped in a power-saving state).
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> Result<(), Stop> {
        self.icount += 1;
        if self.icount >= self.dec_deadline {
            self.dec_pending = true;
            self.dec_deadline = self.dec_deadline.saturating_add(self.tb_period << 32);
        }
        if self.msr & MSR_EE != 0 {
            if self.irq {
                self.exception(vector::EXTERNAL, self.pc, 0);
            } else if self.dec_pending {
                self.dec_pending = false;
                self.exception(vector::DECREMENTER, self.pc, 0);
            }
        }
        if self.waiting {
            return Ok(());
        }
        let pc = self.pc;
        match self.insn_addr(pc) {
            Err(e) => self.finish(pc, 0, Err(e)),
            Ok(addr) => match bus.fetch(addr) {
                Some(word) => self.exec_one(bus, pc, word),
                None => Err(Stop::Fetch { pc }),
            },
        }
    }

    /// Where the instruction `word` at `pc` leaves the processor: at the
    /// next instruction it gave, or in the exception it ended with.
    fn finish(&mut self, pc: u32, word: u32, outcome: Result<u32, Exc>) -> Result<(), Stop> {
        match outcome {
            Ok(next) => self.pc = next,
            Err(Exc::Stop(what)) => return Err(Stop::Unimplemented { pc, what }),
            Err(Exc::Illegal) if !self.illegal_traps => return Err(Stop::Illegal { pc, word }),
            Err(Exc::Illegal) => self.exception(vector::PROGRAM, pc, PROGRAM_ILLEGAL),
            Err(Exc::Program(why)) => self.exception(vector::PROGRAM, pc, why),
            Err(Exc::FpUnavailable) => self.exception(vector::FP_UNAVAILABLE, pc, 0),
            Err(Exc::Dsi { ea, dsisr }) => {
                self.dar = ea;
                self.dsisr = dsisr;
                self.exception(vector::DSI, pc, 0);
            }
            Err(Exc::Isi(why)) => self.exception(vector::ISI, pc, why),
            Err(Exc::TlbMiss { ea, access, way }) => self.tlb_miss(pc, ea, access, way),
            Err(Exc::SystemCall) => self.exception(vector::SYSTEM_CALL, pc.wrapping_add(4), 0),
        }
        Ok(())
    }

    // --- For translated code (`crates/jit`, docs/jit.md, "The PowerPC"):
    // the parts of a step, for a block that has counted its instruction
    // and found no interrupt to take.

    /// Whether `step` would take an interrupt before its instruction.
    pub fn interrupt_ready(&self) -> bool {
        self.msr & MSR_EE != 0 && (self.irq || self.dec_pending)
    }

    /// Execute `word`, the instruction at `pc`, as `step` does once it
    /// has fetched it: on to the next instruction or into an exception.
    pub fn exec_one<B: Bus>(&mut self, bus: &mut B, pc: u32, word: u32) -> Result<(), Stop> {
        let outcome = self.exec(bus, pc, word);
        self.finish(pc, word, outcome)
    }

    /// Where the data at `ea` is and whether it may be stored to, when
    /// that is settled by MSR[DR] and the data BATs alone (the answer
    /// then of every load and store until [`Cpu::data_key`] changes);
    /// `None` when it is the segments' and the TLB's to say, or no
    /// access.
    pub fn plain_data(&self, ea: u32) -> Option<(u32, bool)> {
        if self.msr & MSR_DR == 0 {
            return Some((ea, true));
        }
        match self.bat(&self.dbat, ea) {
            Some((_, 0)) | None => None,
            Some((addr, pp)) => Some((addr, pp & 1 == 0)),
        }
    }

    /// Where the data at `ea` is when the segments and the data TLB say
    /// (MSR[DR] set and no BAT has it) and the TLB has its page to
    /// read: the page's address, whether a store there goes through
    /// (allowed, and the page already marked changed), and the entry's
    /// set and way. Looking is not a use of the entry. The answer holds
    /// while [`Cpu::data_key`] and [`Cpu::translations`] do.
    pub fn data_tlb(&self, ea: u32) -> Option<(u32, bool, usize, u32)> {
        if self.msr & MSR_DR == 0 || self.bat(&self.dbat, ea).is_some() {
            return None;
        }
        let sr = self.sr[(ea >> 28) as usize];
        if sr & SR_DIRECT_STORE != 0 {
            return None;
        }
        let set = Tlb::set(ea);
        let (way, entry) = (0..2u32)
            .map(|way| (way, &self.dtlb.sets[set][way as usize]))
            .find(|(_, e)| e.valid && e.vsid == sr & SR_VSID && e.page == Tlb::page(ea))?;
        let (read, write) = page_access(entry.pte, self.key(sr));
        read.then_some((entry.pte & 0xffff_f000, write && entry.pte & PTE_CHANGED != 0, set, way))
    }

    /// The segments and the TLBs may all be others than they were, as
    /// when another processor's state was put in this one (run-ahead's
    /// copy): whatever keeps answers of the data TLB or of instruction
    /// fetches through the TLB (`translations`, `code_translations`) is
    /// to look again.
    pub fn retranslated(&mut self) {
        self.translated(WROTE_ALL);
        self.code_translations += 1;
    }

    /// A segment register or a TLB entry was written (`what`, as
    /// [`Cpu::tlb_log`] has it).
    fn translated(&mut self, what: u8) {
        self.tlb_log[self.translations as usize % TLB_LOG] = what;
        self.translations += 1;
    }

    /// The data TLB's bits of which entry of each set to replace next:
    /// every load and store through an entry sets its set's bit to the
    /// other entry.
    pub fn data_tlb_replace(&self) -> u32 {
        self.dtlb.replace
    }

    /// Where the code at `pc` is, when that is settled by MSR[IR] and
    /// the instruction BATs alone (the answer then until
    /// [`Cpu::code_key`] changes).
    pub fn plain_code(&self, pc: u32) -> Option<u32> {
        if self.msr & MSR_IR == 0 {
            return Some(pc);
        }
        match self.bat(&self.ibat, pc) {
            Some((_, 0)) | None => None,
            Some((addr, _)) => Some(addr),
        }
    }

    /// What [`Cpu::plain_code`] depends on.
    pub fn code_key(&self) -> Key {
        Key { msr: self.msr & (MSR_IR | MSR_PR), bat: self.ibat }
    }

    /// Whether [`Cpu::code_key`] is `key`, without making one (the
    /// dispatcher asks at every entry).
    pub fn code_key_is(&self, key: &Key) -> bool {
        self.msr & (MSR_IR | MSR_PR) == key.msr && same(&self.ibat, &key.bat)
    }

    /// What [`Cpu::plain_data`] depends on.
    pub fn data_key(&self) -> Key {
        Key { msr: self.msr & (MSR_DR | MSR_PR), bat: self.dbat }
    }

    /// Whether [`Cpu::data_key`] is `key`.
    pub fn data_key_is(&self, key: &Key) -> bool {
        self.msr & (MSR_DR | MSR_PR) == key.msr && same(&self.dbat, &key.bat)
    }

    /// The arithmetic instruction `w` (`op`: `fadd` to `fnmsubs`), with
    /// floating point available.
    pub fn fp_arith(&mut self, op: Op, w: u32) {
        use Op::*;
        if self.fpscr & fp::RN != 0 {
            self.diag.directed_rounding += 1;
        }
        // The single-precision forms are opcode 59.
        let single = w >> 26 == 59;
        let (x, y, z) = (self.fpr[field::a(w)], self.fpr[field::b(w)], self.fpr[field::c(w)]);
        let r = match op {
            Fadd | Fadds => fp::add(x, y, false, single),
            Fsub | Fsubs => fp::add(x, y, true, single),
            Fmul | Fmuls => fp::mul(x, z, single),
            Fdiv | Fdivs => fp::div(x, y, single),
            Fmadd | Fmadds => fp::madd(x, z, y, false, false, single),
            Fmsub | Fmsubs => fp::madd(x, z, y, true, false, single),
            Fnmadd | Fnmadds => fp::madd(x, z, y, false, true, single),
            _ => fp::madd(x, z, y, true, true, single),
        };
        self.fp_result(w, r, single);
    }

    /// `fctiw` or (`zero`) `fctiwz`, with floating point available.
    pub fn fp_to_int(&mut self, w: u32, zero: bool) {
        let rn = if zero { 1 } else { self.fpscr & fp::RN };
        let (int, flags) = fp::to_int(self.fpr[field::b(w)], rn);
        self.fp_raise(flags);
        // The upper half is undefined; 0xFFF8_0000 is a choice,
        // unconfirmed on a 603e.
        self.fpr[field::d(w)] = 0xfff8_0000_0000_0000 | u64::from(int);
        if field::rc(w) {
            self.set_cr1();
        }
    }

    /// The instruction `w` (`op`: `fres`, `frsqrte`, `frsp`, `fsel` or
    /// `mcrfs`), with floating point available.
    pub fn fp_other(&mut self, op: Op, w: u32) {
        let (d, a, b) = (field::d(w), field::a(w), field::b(w));
        match op {
            Op::Fres => {
                self.diag.estimates += 1;
                self.fp_result(w, fp::reciprocal_estimate(self.fpr[b]), true);
            }
            Op::Frsqrte => {
                self.diag.estimates += 1;
                self.fp_result(w, fp::rsqrt_estimate(self.fpr[b]), false);
            }
            Op::Frsp => {
                let r = fp::round_to_single(self.fpr[b], self.fpscr);
                self.fp_result(w, r, true);
            }
            Op::Fsel => {
                // frA >= 0 (minus zero is; a NaN is not).
                let x = self.fpr[a];
                let ge = !fp::is_nan(x) && (x >> 63 == 0 || x << 1 == 0);
                self.fpr[d] = if ge { self.fpr[field::c(w)] } else { self.fpr[b] };
                if field::rc(w) {
                    self.set_cr1();
                }
            }
            Op::Mcrfs => {
                let shift = 28 - 4 * field::crfs(w);
                self.set_crf(field::crfd(w), self.fpscr() >> shift);
                // The exception bits copied are cleared.
                self.fpscr &= !((fp::FX | fp::EXCEPTIONS) & (0xf << shift));
            }
            _ => unreachable!("not one of these"),
        }
    }

    /// The decrementer as `mfspr` reads it now (a read of the clock:
    /// counted).
    pub fn read_dec(&mut self) -> u32 {
        self.diag.clock_reads += 1;
        self.dec()
    }

    /// `fcmpu` or (`ordered`) `fcmpo`, with floating point available.
    pub fn fp_compare(&mut self, w: u32, ordered: bool) {
        let invalid_enabled = self.fpscr & 0x80 != 0;
        let (nibble, flags) = fp::compare(self.fpr[field::a(w)], self.fpr[field::b(w)], ordered, invalid_enabled);
        self.fp_raise(flags);
        // The result is also FPSCR[FPCC], the low four FPRF bits.
        self.fpscr = (self.fpscr & !0xf000) | (nibble << 12);
        self.set_crf(field::crfd(w), nibble);
    }

    /// A half of the time base as `mftb` reads it now (a read of the
    /// clock: counted).
    pub fn read_timebase(&mut self, upper: bool) -> u32 {
        self.diag.clock_reads += 1;
        if upper {
            (self.timebase() >> 32) as u32
        } else {
            self.timebase() as u32
        }
    }

    /// The load of a floating-point register at `ea` by the instruction
    /// at `pc` (a single, made a double, unless `double`); `None` once
    /// the exception it met has been taken.
    pub fn load_fp<B: Bus>(&mut self, bus: &mut B, pc: u32, ea: u32, double: bool) -> Result<Option<u64>, Stop> {
        match self.data_addr(ea, false) {
            Ok(addr) if double => Ok(Some(bus.read64(addr))),
            Ok(addr) => Ok(Some(fp::single_to_double(bus.read32(addr)))),
            Err(e) => self.finish(pc, 0, Err(e)).map(|()| None),
        }
    }

    /// The store of the floating-point value `bits` at `ea` (as a
    /// single unless `double`); false once the exception it met has
    /// been taken.
    pub fn store_fp<B: Bus>(&mut self, bus: &mut B, pc: u32, ea: u32, double: bool, bits: u64) -> Result<bool, Stop> {
        match self.data_addr(ea, true) {
            Ok(addr) => {
                if double {
                    bus.write64(addr, bits);
                } else {
                    bus.write32(addr, fp::double_to_single(bits));
                }
                Ok(true)
            }
            Err(e) => self.finish(pc, 0, Err(e)).map(|()| false),
        }
    }

    /// The load of `size` bytes (1, 2 or 4) at `ea` by the instruction
    /// at `pc`; `None` once the exception it met has been taken.
    pub fn load<B: Bus>(&mut self, bus: &mut B, pc: u32, ea: u32, size: u8) -> Result<Option<u32>, Stop> {
        match self.data_addr(ea, false) {
            Ok(addr) => Ok(Some(match size {
                1 => bus.read8(addr).into(),
                2 => bus.read16(addr).into(),
                _ => bus.read32(addr),
            })),
            Err(e) => self.finish(pc, 0, Err(e)).map(|()| None),
        }
    }

    /// The store of the low `size` bytes of `v` at `ea` by the
    /// instruction at `pc`; false once the exception it met has been
    /// taken.
    pub fn store<B: Bus>(&mut self, bus: &mut B, pc: u32, ea: u32, size: u8, v: u32) -> Result<bool, Stop> {
        match self.data_addr(ea, true) {
            Ok(addr) => {
                match size {
                    1 => bus.write8(addr, v as u8),
                    2 => bus.write16(addr, v as u16),
                    _ => bus.write32(addr, v),
                }
                Ok(true)
            }
            Err(e) => self.finish(pc, 0, Err(e)).map(|()| false),
        }
    }

    /// `x + y + carry_in` into rD, with the carry, overflow and CR0 the
    /// instruction asks for.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn add_to(&mut self, d: usize, x: u32, y: u32, carry_in: u32, ca: bool, oe: bool, rc: bool) {
        let sum = u64::from(x) + u64::from(y) + u64::from(carry_in);
        let r = sum as u32;
        if ca {
            self.set_ca(sum >> 32 != 0);
        }
        if oe {
            self.set_ov((x ^ r) & (y ^ r) & 0x8000_0000 != 0);
        }
        self.gpr[d] = r;
        if rc {
            self.set_cr0(r);
        }
    }

    /// Execute `w`, the instruction at `pc`; returns the next instruction's
    /// address.
    fn exec<B: Bus>(&mut self, bus: &mut B, pc: u32, w: u32) -> Result<u32, Exc> {
        use Op::*;
        let op = decode_op(w);
        let (d, a, b) = (field::d(w), field::a(w), field::b(w));
        let (rc, oe) = (field::rc(w), field::oe(w));
        let next = pc.wrapping_add(4);
        // rS under its other name, and the logical instructions' result
        // register.
        let s = d;
        macro_rules! logic {
            ($v:expr) => {{
                let r: u32 = $v;
                self.gpr[a] = r;
                if rc {
                    self.set_cr0(r);
                }
            }};
        }
        match op {
            Invalid => return Err(Exc::Illegal),

            // --- Integer arithmetic.
            Addi => self.gpr[d] = self.base(w).wrapping_add(field::simm(w)),
            Addis => self.gpr[d] = self.base(w).wrapping_add(field::uimm(w) << 16),
            Addic => self.add_to(d, self.gpr[a], field::simm(w), 0, true, false, false),
            AddicRc => self.add_to(d, self.gpr[a], field::simm(w), 0, true, false, true),
            Subfic => self.add_to(d, !self.gpr[a], field::simm(w), 1, true, false, false),
            Mulli => self.gpr[d] = self.gpr[a].wrapping_mul(field::simm(w)),
            Add => self.add_to(d, self.gpr[a], self.gpr[b], 0, false, oe, rc),
            Addc => self.add_to(d, self.gpr[a], self.gpr[b], 0, true, oe, rc),
            Adde => self.add_to(d, self.gpr[a], self.gpr[b], self.ca(), true, oe, rc),
            Addme => self.add_to(d, self.gpr[a], !0, self.ca(), true, oe, rc),
            Addze => self.add_to(d, self.gpr[a], 0, self.ca(), true, oe, rc),
            Subf => self.add_to(d, !self.gpr[a], self.gpr[b], 1, false, oe, rc),
            Subfc => self.add_to(d, !self.gpr[a], self.gpr[b], 1, true, oe, rc),
            Subfe => self.add_to(d, !self.gpr[a], self.gpr[b], self.ca(), true, oe, rc),
            Subfme => self.add_to(d, !self.gpr[a], !0, self.ca(), true, oe, rc),
            Subfze => self.add_to(d, !self.gpr[a], 0, self.ca(), true, oe, rc),
            Neg => self.add_to(d, !self.gpr[a], 0, 1, false, oe, rc),
            Mullw => {
                let p = i64::from(self.gpr[a] as i32) * i64::from(self.gpr[b] as i32);
                if oe {
                    self.set_ov(p != i64::from(p as i32));
                }
                self.gpr[d] = p as u32;
                if rc {
                    self.set_cr0(p as u32);
                }
            }
            Mulhw => {
                let p = i64::from(self.gpr[a] as i32) * i64::from(self.gpr[b] as i32);
                self.gpr[d] = (p >> 32) as u32;
                if rc {
                    self.set_cr0((p >> 32) as u32);
                }
            }
            Mulhwu => {
                let p = u64::from(self.gpr[a]) * u64::from(self.gpr[b]);
                self.gpr[d] = (p >> 32) as u32;
                if rc {
                    self.set_cr0((p >> 32) as u32);
                }
            }
            Divw | Divwu => {
                let (x, y) = (self.gpr[a], self.gpr[b]);
                // The architecture leaves the quotient undefined when it
                // cannot be had (and CR0 with it). These are choices, not
                // confirmed on a 603e: the dividend's sign in every bit
                // for divw, zero for divwu.
                let (q, undefined) = if op == Divwu {
                    (x.checked_div(y).unwrap_or(0), y == 0)
                } else {
                    match (x as i32).checked_div(y as i32) {
                        Some(q) => (q as u32, false),
                        None => (((x as i32) >> 31) as u32, true),
                    }
                };
                if oe {
                    self.set_ov(undefined);
                }
                self.gpr[d] = q;
                if rc {
                    self.set_cr0(q);
                }
            }

            // --- Compares.
            Cmp | Cmpi => {
                let x = self.gpr[a] as i32;
                let y = if op == Cmp { self.gpr[b] } else { field::simm(w) } as i32;
                let nibble = if x < y {
                    8
                } else if x > y {
                    4
                } else {
                    2
                };
                self.set_crf(field::crfd(w), nibble | (self.xer >> 31));
            }
            Cmpl | Cmpli => {
                let x = self.gpr[a];
                let y = if op == Cmpl { self.gpr[b] } else { field::uimm(w) };
                let nibble = if x < y {
                    8
                } else if x > y {
                    4
                } else {
                    2
                };
                self.set_crf(field::crfd(w), nibble | (self.xer >> 31));
            }

            // --- Logic.
            And => logic!(self.gpr[s] & self.gpr[b]),
            Andc => logic!(self.gpr[s] & !self.gpr[b]),
            Or => logic!(self.gpr[s] | self.gpr[b]),
            Orc => logic!(self.gpr[s] | !self.gpr[b]),
            Xor => logic!(self.gpr[s] ^ self.gpr[b]),
            Nand => logic!(!(self.gpr[s] & self.gpr[b])),
            Nor => logic!(!(self.gpr[s] | self.gpr[b])),
            Eqv => logic!(!(self.gpr[s] ^ self.gpr[b])),
            Andi => {
                let r = self.gpr[s] & field::uimm(w);
                self.gpr[a] = r;
                self.set_cr0(r);
            }
            Andis => {
                let r = self.gpr[s] & (field::uimm(w) << 16);
                self.gpr[a] = r;
                self.set_cr0(r);
            }
            Ori => self.gpr[a] = self.gpr[s] | field::uimm(w),
            Oris => self.gpr[a] = self.gpr[s] | (field::uimm(w) << 16),
            Xori => self.gpr[a] = self.gpr[s] ^ field::uimm(w),
            Xoris => self.gpr[a] = self.gpr[s] ^ (field::uimm(w) << 16),
            Extsb => logic!(self.gpr[s] as i8 as u32),
            Extsh => logic!(self.gpr[s] as i16 as u32),
            Cntlzw => logic!(self.gpr[s].leading_zeros()),

            // --- Shifts and rotates.
            Slw => {
                let n = self.gpr[b] & 0x3f;
                logic!(if n > 31 { 0 } else { self.gpr[s] << n })
            }
            Srw => {
                let n = self.gpr[b] & 0x3f;
                logic!(if n > 31 { 0 } else { self.gpr[s] >> n })
            }
            Sraw | Srawi => {
                let n = if op == Sraw { self.gpr[b] & 0x3f } else { b as u32 };
                let x = self.gpr[s] as i32;
                // The carry: a negative value lost one bits.
                let (r, lost) = if n > 31 { (x >> 31, x as u32) } else { (x >> n, x as u32 & !(0xffff_ffffu32 << n)) };
                self.set_ca(x < 0 && lost != 0);
                logic!(r as u32)
            }
            Rlwinm => {
                let mask = field::mask(field::c(w) as u32, field::me(w));
                logic!(self.gpr[s].rotate_left(b as u32) & mask)
            }
            Rlwnm => {
                let mask = field::mask(field::c(w) as u32, field::me(w));
                logic!(self.gpr[s].rotate_left(self.gpr[b] & 31) & mask)
            }
            Rlwimi => {
                let mask = field::mask(field::c(w) as u32, field::me(w));
                logic!((self.gpr[s].rotate_left(b as u32) & mask) | (self.gpr[a] & !mask))
            }

            // --- Flow control.
            B => {
                if rc {
                    self.lr = next;
                }
                let disp = field::li(w);
                return Ok(if field::aa(w) { disp } else { pc.wrapping_add(disp) });
            }
            Bc | Bclr | Bcctr => {
                let (bo, bi) = (d, a);
                // bcctr cannot count: that form is invalid, and CTR is
                // left alone here.
                let counts = bo & 4 == 0 && op != Bcctr;
                if counts {
                    self.ctr = self.ctr.wrapping_sub(1);
                }
                let ctr_ok = !counts || ((self.ctr != 0) != (bo & 2 != 0));
                let cond_ok = bo & 0x10 != 0 || self.cr_bit(bi) == (bo & 8 != 0);
                let target = match op {
                    Bc if field::aa(w) => field::bd(w),
                    Bc => pc.wrapping_add(field::bd(w)),
                    Bclr => self.lr & !3,
                    _ => self.ctr & !3,
                };
                if rc {
                    self.lr = next;
                }
                if ctr_ok && cond_ok {
                    return Ok(target);
                }
            }
            Sc => return Err(Exc::SystemCall),
            Rfi => {
                self.supervisor()?;
                // TGPR clears (SRR1 has a TLB miss's WAY in its place), so a
                // miss handler returns to the program's r0-r3.
                self.set_msr((self.msr & !(MSR_RFI | MSR_TGPR)) | (self.srr1 & MSR_RFI));
                if self.msr & MSR_LE != 0 {
                    return Err(Exc::Stop("little-endian mode"));
                }
                return Ok(self.srr0 & !3);
            }
            Tw | Twi => {
                let x = self.gpr[a];
                let y = if op == Tw { self.gpr[b] } else { field::simm(w) };
                let (sx, sy) = (x as i32, y as i32);
                let to = d;
                if (to & 16 != 0 && sx < sy)
                    || (to & 8 != 0 && sx > sy)
                    || (to & 4 != 0 && x == y)
                    || (to & 2 != 0 && x < y)
                    || (to & 1 != 0 && x > y)
                {
                    return Err(Exc::Program(PROGRAM_TRAP));
                }
            }

            // --- Condition register.
            Crand => self.set_cr_bit(d, self.cr_bit(a) & self.cr_bit(b)),
            Crandc => self.set_cr_bit(d, self.cr_bit(a) & !self.cr_bit(b)),
            Creqv => self.set_cr_bit(d, self.cr_bit(a) == self.cr_bit(b)),
            Crnand => self.set_cr_bit(d, !(self.cr_bit(a) & self.cr_bit(b))),
            Crnor => self.set_cr_bit(d, !(self.cr_bit(a) | self.cr_bit(b))),
            Cror => self.set_cr_bit(d, self.cr_bit(a) | self.cr_bit(b)),
            Crorc => self.set_cr_bit(d, self.cr_bit(a) | !self.cr_bit(b)),
            Crxor => self.set_cr_bit(d, self.cr_bit(a) != self.cr_bit(b)),
            Mcrf => {
                let v = self.cr >> (28 - 4 * field::crfs(w));
                self.set_crf(field::crfd(w), v);
            }
            Mcrxr => {
                self.set_crf(field::crfd(w), self.xer >> 28);
                self.xer &= 0x0fff_ffff;
            }
            Mfcr => self.gpr[d] = self.cr,
            Mtcrf => {
                let fields = (w >> 12) & 0xff;
                let mask = (0..8).filter(|i| fields & (0x80 >> i) != 0).fold(0, |m, i| m | (0xf000_0000u32 >> (4 * i)));
                self.cr = (self.cr & !mask) | (self.gpr[s] & mask);
            }

            // --- Integer loads and stores.
            Lbz | Lbzu | Lbzx | Lbzux => {
                let ea = self.ea(w);
                self.gpr[d] = self.ld8(bus, ea)?.into();
                self.update(w, ea);
            }
            Lhz | Lhzu | Lhzx | Lhzux => {
                let ea = self.ea(w);
                self.gpr[d] = self.ld16(bus, ea)?.into();
                self.update(w, ea);
            }
            Lha | Lhau | Lhax | Lhaux => {
                let ea = self.ea(w);
                self.gpr[d] = self.ld16(bus, ea)? as i16 as u32;
                self.update(w, ea);
            }
            Lwz | Lwzu | Lwzx | Lwzux => {
                let ea = self.ea(w);
                self.gpr[d] = self.ld32(bus, ea)?;
                self.update(w, ea);
            }
            Stb | Stbu | Stbx | Stbux => {
                let ea = self.ea(w);
                self.st8(bus, ea, self.gpr[s] as u8)?;
                self.update(w, ea);
            }
            Sth | Sthu | Sthx | Sthux => {
                let ea = self.ea(w);
                self.st16(bus, ea, self.gpr[s] as u16)?;
                self.update(w, ea);
            }
            Stw | Stwu | Stwx | Stwux => {
                let ea = self.ea(w);
                self.st32(bus, ea, self.gpr[s])?;
                self.update(w, ea);
            }
            Lhbrx => self.gpr[d] = self.ld16(bus, self.ea(w))?.swap_bytes().into(),
            Lwbrx => self.gpr[d] = self.ld32(bus, self.ea(w))?.swap_bytes(),
            Sthbrx => self.st16(bus, self.ea(w), (self.gpr[s] as u16).swap_bytes())?,
            Stwbrx => self.st32(bus, self.ea(w), self.gpr[s].swap_bytes())?,
            Lmw => {
                let mut ea = self.ea(w);
                for r in d..32 {
                    self.gpr[r] = self.ld32(bus, ea)?;
                    ea = ea.wrapping_add(4);
                }
            }
            Stmw => {
                let mut ea = self.ea(w);
                for r in s..32 {
                    self.st32(bus, ea, self.gpr[r])?;
                    ea = ea.wrapping_add(4);
                }
            }
            Lswi | Lswx => {
                // Bytes fill registers from the top byte down, from rD on
                // and round from r31 to r0; a part-filled register's other
                // bytes are zero.
                let (mut ea, count) = if op == Lswi {
                    (self.base(w), if b == 0 { 32 } else { b as u32 })
                } else {
                    (self.ea(w), self.xer & 0x7f)
                };
                let mut r = d;
                for i in 0..count {
                    let byte = u32::from(self.ld8(bus, ea)?);
                    let shift = 24 - 8 * (i & 3);
                    let rest = if i & 3 == 0 { 0 } else { self.gpr[r] };
                    self.gpr[r] = rest | byte << shift;
                    if i & 3 == 3 {
                        r = (r + 1) & 31;
                    }
                    ea = ea.wrapping_add(1);
                }
            }
            Stswi | Stswx => {
                let (mut ea, count) = if op == Stswi {
                    (self.base(w), if b == 0 { 32 } else { b as u32 })
                } else {
                    (self.ea(w), self.xer & 0x7f)
                };
                let mut r = s;
                for i in 0..count {
                    self.st8(bus, ea, (self.gpr[r] >> (24 - 8 * (i & 3))) as u8)?;
                    if i & 3 == 3 {
                        r = (r + 1) & 31;
                    }
                    ea = ea.wrapping_add(1);
                }
            }
            Lwarx => {
                self.gpr[d] = self.ld32(bus, self.ea(w))?;
                self.reserved = true;
            }
            Stwcx => {
                // The store happens if a reservation is held (the chip may
                // also compare the address; undefined when it differs).
                let stored = self.reserved;
                if stored {
                    self.st32(bus, self.ea(w), self.gpr[s])?;
                }
                self.reserved = false;
                self.set_crf(0, (u32::from(stored) << 1) | (self.xer >> 31));
            }

            // --- Floating-point loads and stores.
            Lfs | Lfsu | Lfsx | Lfsux => {
                self.fp_available()?;
                let ea = self.ea(w);
                self.fpr[d] = fp::single_to_double(self.ld32(bus, ea)?);
                self.update(w, ea);
            }
            Lfd | Lfdu | Lfdx | Lfdux => {
                self.fp_available()?;
                let ea = self.ea(w);
                self.fpr[d] = self.ld64(bus, ea)?;
                self.update(w, ea);
            }
            Stfs | Stfsu | Stfsx | Stfsux => {
                self.fp_available()?;
                let ea = self.ea(w);
                self.st32(bus, ea, fp::double_to_single(self.fpr[s]))?;
                self.update(w, ea);
            }
            Stfd | Stfdu | Stfdx | Stfdux => {
                self.fp_available()?;
                let ea = self.ea(w);
                self.st64(bus, ea, self.fpr[s])?;
                self.update(w, ea);
            }
            Stfiwx => {
                self.fp_available()?;
                self.st32(bus, self.ea(w), self.fpr[s] as u32)?;
            }

            // --- Floating-point arithmetic.
            Fadd | Fadds | Fsub | Fsubs | Fmul | Fmuls | Fdiv | Fdivs | Fmadd | Fmadds | Fmsub | Fmsubs | Fnmadd
            | Fnmadds | Fnmsub | Fnmsubs => {
                self.fp_available()?;
                self.fp_arith(op, w);
            }
            Fres | Frsqrte | Frsp | Fsel | Mcrfs => {
                self.fp_available()?;
                self.fp_other(op, w);
            }
            Fmr | Fneg | Fabs | Fnabs => {
                self.fp_available()?;
                let x = self.fpr[b];
                self.fpr[d] = match op {
                    Fmr => x,
                    Fneg => x ^ (1 << 63),
                    Fabs => x & !(1 << 63),
                    _ => x | (1 << 63),
                };
                if rc {
                    self.set_cr1();
                }
            }
            Fctiw | Fctiwz => {
                self.fp_available()?;
                self.fp_to_int(w, op == Fctiwz);
            }
            Fcmpu | Fcmpo => {
                self.fp_available()?;
                self.fp_compare(w, op == Fcmpo);
            }

            // --- The FPSCR.
            Mffs => {
                self.fp_available()?;
                // The upper half is undefined (as fctiw's).
                self.fpr[d] = 0xfff8_0000_0000_0000 | u64::from(self.fpscr());
                if rc {
                    self.set_cr1();
                }
            }
            Mtfsf => {
                self.fp_available()?;
                let fields = (w >> 17) & 0xff;
                let mask = (0..8).filter(|i| fields & (0x80 >> i) != 0).fold(0, |m, i| m | (0xf000_0000u32 >> (4 * i)));
                self.set_fpscr((self.fpscr & !mask) | (self.fpr[b] as u32 & mask));
                if rc {
                    self.set_cr1();
                }
            }
            Mtfsfi => {
                self.fp_available()?;
                let shift = 28 - 4 * field::crfd(w);
                self.set_fpscr((self.fpscr & !(0xf << shift)) | (((w >> 12) & 0xf) << shift));
                if rc {
                    self.set_cr1();
                }
            }
            Mtfsb0 | Mtfsb1 => {
                self.fp_available()?;
                let bit = 0x8000_0000u32 >> d;
                if op == Mtfsb0 {
                    self.set_fpscr(self.fpscr & !bit);
                } else if bit & fp::EXCEPTIONS != 0 {
                    // Setting an exception bit sets FX as an instruction
                    // raising it would.
                    self.fp_raise(bit);
                } else {
                    self.set_fpscr(self.fpscr | bit);
                }
                if rc {
                    self.set_cr1();
                }
            }

            // --- Processor control.
            Mfmsr => {
                self.supervisor()?;
                self.gpr[d] = self.msr;
            }
            Mtmsr => {
                self.supervisor()?;
                let v = self.gpr[s] & MSR_BITS;
                if v & MSR_LE != 0 {
                    return Err(Exc::Stop("little-endian mode"));
                }
                self.set_msr(v);
                if v & MSR_POW != 0 && self.hid0 & HID0_POWER_MODES != 0 {
                    self.waiting = true;
                }
            }
            Mfspr | Mtspr => {
                let n = field::spr(w);
                // Numbers with this bit are the supervisor's.
                if n & 0x10 != 0 {
                    self.supervisor()?;
                }
                if op == Mfspr {
                    self.gpr[d] = if n == 22 { self.read_dec() } else { self.spr_read(n) };
                } else {
                    self.spr_write(n, self.gpr[s]);
                }
            }
            Mftb => {
                self.gpr[d] = match field::spr(w) {
                    268 => self.read_timebase(false),
                    269 => self.read_timebase(true),
                    _ => {
                        self.diag.clock_reads += 1;
                        return Err(Exc::Illegal);
                    }
                }
            }
            Mfsr => {
                self.supervisor()?;
                self.gpr[d] = self.sr[a & 15];
            }
            Mtsr => {
                self.supervisor()?;
                self.sr[a & 15] = self.gpr[s];
                self.translated(WROTE_ALL);
                self.code_translations += 1;
            }
            Mfsrin => {
                self.supervisor()?;
                self.gpr[d] = self.sr[(self.gpr[b] >> 28) as usize];
            }
            Mtsrin => {
                self.supervisor()?;
                self.sr[(self.gpr[b] >> 28) as usize] = self.gpr[s];
                self.translated(WROTE_ALL);
                self.code_translations += 1;
            }
            Tlbie => {
                self.supervisor()?;
                self.itlb.invalidate(self.gpr[b]);
                self.dtlb.invalidate(self.gpr[b]);
                self.translated(Tlb::set(self.gpr[b]) as u8);
                self.code_translations += 1;
            }
            Tlbsync => self.supervisor()?,
            Tlbld | Tlbli => {
                // The entry for the address in rB, from the compare
                // register's segment and RPA, into the way the miss chose.
                self.supervisor()?;
                let (ea, way, pte) = (self.gpr[b], (self.srr1 >> 17) & 1, self.tlb_regs[RPA]);
                self.translated(if op == Tlbld { Tlb::set(ea) as u8 } else { WROTE_ITLB });
                if op == Tlbld {
                    self.dtlb.load(ea, way, (self.tlb_regs[DCMP] >> 7) & SR_VSID, pte);
                } else {
                    self.itlb.load(ea, way, (self.tlb_regs[ICMP] >> 7) & SR_VSID, pte);
                    self.code_translations += 1;
                }
            }

            // --- Caches and synchronisation. No cache is modelled: only
            // dcbz does anything, clearing its 32-byte block.
            Dcbz => {
                let ea = self.ea(w) & !31;
                for i in 0..8 {
                    self.st32(bus, ea.wrapping_add(4 * i), 0)?;
                }
            }
            Dcbi => self.supervisor()?,
            Dcbf | Dcbst | Dcbt | Dcbtst | Icbi | Sync | Isync | Eieio => {}
            Eciwx | Ecowx => return Err(Exc::Stop("external control (eciwx, ecowx)")),
        }
        Ok(next)
    }
}

// Save states: everything but the diagnostics and `illegal_traps`, which
// is configuration.
state::fields!(Cpu {
    gpr,
    fpr,
    pc,
    cr,
    xer,
    lr,
    ctr,
    msr,
    fpscr,
    srr0,
    srr1,
    dsisr,
    dar,
    sdr1,
    ear,
    sprg,
    sr,
    ibat,
    dbat,
    hid0,
    hid1,
    iabr,
    tlb_regs,
    itlb,
    dtlb,
    tgpr,
    pvr,
    icount,
    waiting,
    reserved,
    irq,
    dec_pending,
    tb_period,
    tb_offset,
    dec_offset,
    dec_deadline,
});

#[cfg(test)]
mod tests;
