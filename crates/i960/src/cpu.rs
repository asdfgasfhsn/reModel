//! Reference interpreter for the i960KB.
//!
//! Correctness over speed: this is the oracle the recompiler is checked
//! against, and the tracer that tells the analyzer which code really runs.
//!
//! Simplifications, chosen so observable behaviour matches what software can
//! see:
//! - The local-register cache ([`LocalCache`]) holds the three most recent
//!   callers' r0-r15 and returns restore from it, as on the KB, but a call
//!   also writes the caller's set to its frame in memory straight away (the
//!   chip only does so when the cache overflows or on `flushreg`). Software
//!   can only tell by reading a cached frame from memory, whose contents the
//!   architecture leaves undefined until `flushreg`.
//! - fp0-fp3 hold `f64` rather than 80-bit extended values.
//! - A NaN an operation gives is made here ([`Cpu::nan_result`]), not left to
//!   the host's processor or its maths library, which differ in it.
//! - One fault is delivered to the game: the arithmetic zero-divide
//!   ([`Cpu::zero_divide`]), when the game's fault table gives it a handler
//!   that returns. Every other fault stops execution with `Stop::Fault`, as
//!   does a zero-divide the game could not go on from.

use crate::cost::{Costs, Meter, LINES};
use crate::{decode, Flow, Insn, InsnRef, MemRef, Operand};
use std::rc::Rc;

/// Memory and I/O as seen by the CPU.
pub trait Bus {
    fn read8(&mut self, addr: u32) -> u8;
    fn read16(&mut self, addr: u32) -> u16;
    fn read32(&mut self, addr: u32) -> u32;
    fn write8(&mut self, addr: u32, v: u8);
    fn write16(&mut self, addr: u32, v: u16);
    fn write32(&mut self, addr: u32, v: u32);
    /// An interrupt was taken (`interrupted`: in that state already). The
    /// board charges it with the next instruction.
    fn interrupt_taken(&mut self, _interrupted: bool) {}
    /// The `ret` running returns from an interrupt, which takes longer.
    fn interrupt_returned(&mut self) {}
    /// Side-effect-free instruction fetch. `None` for unmapped/non-code.
    fn fetch(&self, addr: u32) -> Option<u32>;
    /// True if `addr` is read-only memory, so decoded instructions there
    /// can be cached.
    fn is_rom(&self, _addr: u32) -> bool {
        false
    }
}

/// The machine around the CPU, as recompiled code sees it.
pub trait Host: Bus {
    /// Called before each instruction executes, with its address.
    #[inline(always)]
    fn at(&mut self, _ip: u32) {}
    /// Called after each instruction retires (everything that happens
    /// between instructions: timers, other processors, interrupt lines).
    /// The instruction took `clocks` ([`crate::cost`]), besides what the
    /// machine itself held it up. False makes recompiled code return to its
    /// caller.
    fn retire(&mut self, cpu: &mut Cpu, clocks: u32) -> bool;
}

/// Decoded-instruction cache covers the low 2 MB (Model 2 program ROM).
const ICACHE_BYTES: u32 = 0x20_0000;

/// IAC (inter-agent communication) port: `synmovq` here messages the CPU.
pub const IAC_PORT: u32 = 0xff00_0010;
/// Interrupt control register: one vector byte per external line IRQ0-3.
pub const ICR_PORT: u32 = 0xff00_0004;
const ICR_RESET: u32 = 0xff00_0000;

// Register indices: r0-r15 are 0-15, g0-g15 are 16-31.
pub const PFP: usize = 0;
pub const SP: usize = 1;
pub const RIP: usize = 2;
pub const G14: usize = 30;
pub const FP: usize = 31;

// Process controls.
const PC_TRACE: u32 = 1 << 0;
const PC_SUPERVISOR: u32 = 1 << 1;
const PC_INTERRUPTED: u32 = 1 << 13;
const PC_PRIORITY_SHIFT: u32 = 16;
const PC_PRIORITY_MASK: u32 = 0x1f << PC_PRIORITY_SHIFT;
const PC_RESET: u32 = PC_PRIORITY_MASK | PC_INTERRUPTED | PC_SUPERVISOR;

// Arithmetic controls: condition code lives in bits 0-2.
const CC_GREATER: u32 = 0b001;
const CC_EQUAL: u32 = 0b010;
const CC_LESS: u32 = 0b100;

/// Whether the procedure at `start` can reach a `ret` of its own: a handler
/// that says what happened and then stays there, itself or in a procedure
/// it calls (`dynabb97`'s), can not. Nor can one with a loop that moves
/// nothing on ([`waits`]). `known` holds the procedures already
/// looked at (one being looked at counts as returning); calls by address
/// only are followed. A `bal` comes back to the next word or past a string
/// written after it (`vf2`'s handlers print that way: the routine returns
/// to the word after the string's NUL).
fn returns(bus: &impl Bus, start: u32, known: &mut std::collections::HashMap<u32, bool>) -> bool {
    if let Some(&r) = known.get(&start) {
        return r;
    }
    if known.len() >= 64 {
        return true;
    }
    known.insert(start, true);
    let r = reaches_ret(bus, start, known);
    known.insert(start, r);
    r
}

fn reaches_ret(bus: &impl Bus, start: u32, known: &mut std::collections::HashMap<u32, bool>) -> bool {
    let mut found = false;
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![start];
    while let Some(a) = todo.pop() {
        if seen.len() >= 1024 || !seen.insert(a) || bus.fetch(a).is_none() {
            continue;
        }
        let insn = decode(a, |x| bus.fetch(x));
        if let Flow::Jump(t) | Flow::Branch(t) = insn.flow {
            if t <= a && waits(bus, t, a) {
                return false;
            }
        }
        match insn.flow {
            Flow::Return => found = true,
            Flow::Jump(t) => todo.push(t),
            Flow::Branch(t) => todo.extend([t, insn.next()]),
            Flow::IndirectJump | Flow::Invalid => {}
            Flow::Next | Flow::CondFault | Flow::SysCall | Flow::IndirectCall => todo.push(insn.next()),
            Flow::Call(t) => {
                if returns(bus, t, known) {
                    todo.push(insn.next());
                }
            }
            Flow::Link(_) | Flow::IndirectLink => {
                todo.push(insn.next());
                todo.extend(past_string(bus, insn.next()));
            }
        }
    }
    found
}

/// Whether the loop from `top` back to the branch at `end` can not be seen
/// to end: none of its instructions moves a register on from its own value
/// (a count, a pointer), so it waits for something else to change what it
/// reads, as `srallyc`'s handler does for a word nothing counts down.
fn waits(bus: &impl Bus, top: u32, end: u32) -> bool {
    // (A body too long to look through can not be seen to end.)
    let mut a = top;
    while a <= end && end - top < 0x4000 {
        let insn = decode(a, |x| bus.fetch(x));
        if let Some((&Operand::Reg(to), from)) = insn.operands.split_last() {
            let reads = from.iter().any(|o| match *o {
                Operand::Reg(r) => r == to,
                Operand::Mem(MemRef::Base { abase, .. }) => abase == to,
                Operand::Mem(MemRef::Index { index, .. }) => index == to,
                Operand::Mem(MemRef::BaseIndex { abase, index, .. }) => abase == to || index == to,
                _ => false,
            });
            if reads {
                return false;
            }
        }
        a = insn.next();
    }
    true
}

/// The word after the text at `at`, if there is text there: printable
/// characters ending in a NUL.
fn past_string(bus: &impl Bus, at: u32) -> Option<u32> {
    for i in 0..128 {
        let a = at.wrapping_add(i);
        let c = (bus.fetch(a & !3)? >> (8 * (a & 3))) as u8;
        match c {
            0 if i > 0 => return Some((a | 3).wrapping_add(1)),
            b' '..=b'~' | b'\n' | b'\r' | b'\t' => {}
            _ => return None,
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    Operation,
    ZeroDivide,
    Constraint,
    Unimplemented(&'static str),
    /// A `fault*` instruction whose condition held.
    Conditional,
    /// `ret` with a return type this model doesn't handle.
    BadReturn(u32),
}

/// A fault the game's own handler took ([`Cpu::zero_divide`]), once it is
/// known what the handler did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handled {
    /// The faulting instruction, and the handler.
    pub ip: u32,
    pub handler: u32,
    /// The handler reinitialised the processor (the game starts over)
    /// instead of returning.
    pub restarted: bool,
}

impl Handled {
    /// The line for the logs, `set` being the game's.
    fn line(&self, set: &str) -> String {
        let did = if self.restarted { "restarted the game" } else { "returned, and the game goes on" };
        format!("fault         {set}: zero-divide at {:#x}; the game's handler at {:#x} {did}", self.ip, self.handler)
    }
}

/// Say `fault` once a site in this process: a second machine on the same
/// game (run-ahead's, a linked one) meets it too.
fn say_once(set: &'static str, fault: Handled) {
    static SAID: std::sync::Mutex<Vec<(&str, u32)>> = std::sync::Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if !said.contains(&(set, fault.ip)) {
        said.push((set, fault.ip));
        // (The player copies this into play.log.)
        eprintln!("{}", fault.line(set));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Fault { kind: FaultKind, ip: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Real {
    Single,
    Double,
}

pub struct Cpu {
    pub r: [u32; 32],
    pub fpr: [f64; 4],
    pub ip: u32,
    pub ac: u32,
    pub pc: u32,
    pub tc: u32,
    pub sat: u32,
    pub prcb: u32,
    /// The interrupt table and interrupt stack addresses, read from the
    /// PRCB (+20, +24) when the processor initialises and kept: `zerogun`
    /// clears its PRCB in RAM right after the IAC reinit that names it and
    /// still takes interrupts (docs/games/zerogun.md).
    pub int_table: u32,
    pub int_stack: u32,
    pub icr: u32,
    /// Pending interrupt vectors, one bit each.
    pending: [u32; 8],
    /// Which words of `pending` are nonzero (bit i for word i): the
    /// interrupt check before every instruction is one compare when
    /// nothing is pending. Derived (not saved): kept with `pending`.
    pending_words: u8,
    pub icount: u64,
    /// Saved local-register sets of the most recent callers.
    pub locals: LocalCache,
    /// IAC messages other than the ones handled here, for diagnostics.
    pub unhandled_iac: Vec<[u32; 4]>,
    /// The game's set id, for the lines about its faults.
    pub set: &'static str,
    /// Whether the game's fault handler may be entered at all. On for a CPU
    /// on its own; a machine turns it off for a game whose handler no run
    /// has shown to come back.
    pub enter_faults: bool,
    /// The faults its handlers took, a site once. (Neither this nor
    /// `in_fault` is saved: they are for the logs only.)
    pub faults: Vec<Handled>,
    /// The fault whose handler is running: its instruction and the handler.
    in_fault: Option<(u32, u32)>,
    icache: Vec<Option<Rc<Insn>>>,
    /// Decoded instructions in writable memory (code the game copied to
    /// RAM, as `srallyc` runs), in pages of [`RAM_PAGE_SLOTS`] slots. An
    /// entry keeps the words it was decoded from and is used only while
    /// memory still holds them.
    ram_cache: Vec<Option<Box<[RamSlot]>>>,
    /// How instructions are charged ([`Cpu::set_costs`]), what charging them
    /// keeps, and the clocks of the instruction last interpreted.
    costs: Costs,
    meter: Option<Meter>,
    pub last_cost: u32,
    /// The lines the chip's instruction cache holds, by slot (unused with
    /// flat costs). Not in [`State`](state::State), which every board's save
    /// files share: the machine saves them where they count.
    pub tags: [u32; LINES],
}

/// A decoded instruction from writable memory, with its second word.
type RamSlot = Option<(Rc<Insn>, u32)>;
const RAM_PAGE_SLOTS: usize = 1024;
/// Code in writable memory is cached below this address.
const RAM_CACHE_BYTES: u32 = 0x100_0000;

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Cpu {
            r: [0; 32],
            fpr: [0.0; 4],
            ip: 0,
            ac: 0,
            pc: PC_RESET,
            tc: 0,
            sat: 0,
            prcb: 0,
            int_table: 0,
            int_stack: 0,
            icr: ICR_RESET,
            pending: [0; 8],
            pending_words: 0,
            icount: 0,
            locals: LocalCache::default(),
            unhandled_iac: Vec::new(),
            set: "",
            enter_faults: true,
            faults: Vec::new(),
            in_fault: None,
            icache: Vec::new(),
            ram_cache: Vec::new(),
            costs: Costs::FLAT,
            meter: None,
            last_cost: Costs::FLAT.flat,
            tags: [u32::MAX; LINES],
        }
    }

    /// Charge instructions as `costs` says (from power-on: three clocks each).
    pub fn set_costs(&mut self, costs: Costs) {
        self.costs = costs;
        self.meter = (costs.flat == 0).then(|| Meter::new(costs));
        self.last_cost = costs.flat;
    }

    pub fn costs(&self) -> Costs {
        self.costs
    }

    /// For recompiled code: [`crate::cost::touch`].
    #[inline(always)]
    pub fn touch(&mut self, line: u32, miss: u32) -> u32 {
        crate::cost::touch(&mut self.tags, line, miss)
    }

    /// Hardware reset: SAT at 0, PRCB pointer at 4, first IP at 12.
    pub fn reset(&mut self, bus: &mut impl Bus) {
        let sat = 0;
        let prcb = bus.read32(4);
        let ip = bus.read32(12);
        self.in_fault = None;
        self.reinit(bus, sat, prcb, ip);
    }

    /// Initialise from a SAT/PRCB pair, as on reset or an IAC reinit.
    /// The first frame sits at the interrupt stack (PRCB+24).
    fn reinit(&mut self, bus: &mut impl Bus, sat: u32, prcb: u32, ip: u32) {
        // (A fault handler that ends here has restarted the game.)
        self.fault_done(true);
        self.sat = sat;
        self.prcb = prcb;
        self.int_table = bus.read32(prcb + 20);
        self.int_stack = bus.read32(prcb + 24);
        self.ip = ip;
        self.pc = PC_RESET;
        self.ac = 0;
        self.r[FP] = self.int_stack;
        self.r[SP] = self.r[FP] + 64;
        self.r[PFP] = 0;
        // Assumed (no source to hand): a reinit discards cached frames.
        self.locals = LocalCache::default();
    }

    pub fn priority(&self) -> u32 {
        (self.pc & PC_PRIORITY_MASK) >> PC_PRIORITY_SHIFT
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn cc(&self) -> u32 {
        self.ac & 7
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn set_cc(&mut self, cc: u32) {
        self.ac = (self.ac & !7) | cc;
    }

    /// Raise interrupt `vector` (8-255). Its priority is `vector / 8`.
    pub fn post_interrupt(&mut self, vector: u8) {
        self.pending[(vector >> 5) as usize] |= 1 << (vector & 31);
        self.pending_words |= 1 << (vector >> 5);
    }

    /// Assert external interrupt line 0-3; the ICR picks its vector.
    /// A line programmed with vector 0 is ignored.
    pub fn raise_line(&mut self, line: u32) {
        let vector = (self.icr >> (8 * (line & 3))) as u8;
        if vector >= 8 {
            self.post_interrupt(vector);
        }
    }

    /// Everything that decides what the CPU does next (all its saved state
    /// but the instruction count), to compare two moments.
    pub fn arch_state(&self) -> ArchState {
        ArchState {
            r: self.r,
            fpr: self.fpr.map(f64::to_bits),
            ctl: [self.ip, self.ac, self.pc, self.tc, self.sat, self.prcb, self.icr, self.int_table, self.int_stack],
            pending: self.pending,
            locals: self.locals.clone(),
        }
    }

    #[inline(always)]
    pub fn has_pending(&self) -> bool {
        self.pending_words != 0
    }

    #[inline(always)]
    fn highest_pending(&self) -> Option<u8> {
        let i = 7u32.checked_sub(self.pending_words.leading_zeros())?;
        Some((i * 32 + 31 - self.pending[i as usize].leading_zeros()) as u8)
    }

    /// `pending_words` from `pending` (after `pending` was loaded).
    fn sum_pending(&mut self) {
        self.pending_words = (0..8).filter(|&i| self.pending[i] != 0).fold(0, |m, i| m | 1 << i);
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn check_interrupts(&mut self, bus: &mut impl Bus) {
        let Some(v) = self.highest_pending() else { return };
        let level = (v >> 3) as u32;
        if level == 31 || level > self.priority() {
            let w = (v >> 5) as usize;
            self.pending[w] &= !(1 << (v & 31));
            if self.pending[w] == 0 {
                self.pending_words &= !(1 << w);
            }
            bus.interrupt_taken(self.pc & PC_INTERRUPTED != 0);
            self.take_interrupt(bus, v, level);
        }
    }

    fn take_interrupt(&mut self, bus: &mut impl Bus, vector: u8, level: u32) {
        let handler = bus.read32(self.int_table + 36 + (vector as u32 - 8) * 4);
        // Not already interrupted: switch to the interrupt stack.
        let sp = if self.pc & PC_INTERRUPTED == 0 { self.int_stack } else { self.r[SP] };
        // Room for the 16-byte interrupt record just below the new frame.
        let fp = ((sp + 63) & !63) + 64;
        self.push_frame(bus, self.ip, fp, 7);
        bus.write32(fp - 16, self.pc);
        bus.write32(fp - 12, self.ac);
        bus.write32(fp - 8, vector as u32);
        self.pc =
            (self.pc & !(PC_PRIORITY_MASK | PC_TRACE)) | (level << PC_PRIORITY_SHIFT) | PC_INTERRUPTED | PC_SUPERVISOR;
        self.ip = handler;
    }

    /// The divide at `at` has a zero divisor: the arithmetic zero-divide
    /// fault (80960KB Programmer's Reference Manual, 270567-001, ch. 9).
    /// The divide is not executed, so its destination is as it was, and the
    /// handler's `ret` goes on at `next`. The implicit call of a
    /// local-procedure entry: a 48-byte fault record on the current stack
    /// (process controls at +32, arithmetic controls at +36, type and
    /// subtype at +40, the divide's address at +44), then a frame above it
    /// with return status 001, from which `ret` restores the arithmetic
    /// controls.
    ///
    /// A handler that restarts the game (a reinitialise IAC) would be noted
    /// as that; no game entered has been seen to. Either way the logs get a
    /// line ([`Handled`]).
    ///
    /// An error, stopping as before, unless the game's handler is one to
    /// enter ([`Cpu::enter_faults`]) and could come back: not with no table,
    /// no entry, one of the system-procedure kind (none seen), no `ret` to
    /// reach, or a loop on the way that nothing is seen to end.
    ///
    /// The chip reads the table's address from the PRCB when it initialises
    /// and keeps it; here it is read when needed, so that save states keep
    /// their form.
    #[cold]
    fn zero_divide(&mut self, bus: &mut impl Bus, at: u32, next: u32) -> Result<(), FaultKind> {
        /// The arithmetic faults' entry: type 3, two words an entry.
        const ENTRY: u32 = 3 * 8;
        /// Type 3 (arithmetic), subtype 2 (zero-divide), no flags.
        const KIND: u32 = 0x0003_0002;
        let table = bus.read32(self.prcb.wrapping_add(40));
        let handler = if table == 0 { 0 } else { bus.read32(table.wrapping_add(ENTRY)) };
        let enter = self.enter_faults && handler != 0 && handler & 3 == 0;
        if !enter || !returns(bus, handler, &mut Default::default()) {
            return Err(FaultKind::ZeroDivide);
        }
        let fp = (self.r[SP].wrapping_add(48 + 63)) & !63;
        let (pc, ac) = (self.pc, self.ac);
        self.push_frame(bus, next, fp, 1);
        bus.write32(fp - 16, pc);
        bus.write32(fp - 12, ac);
        bus.write32(fp - 8, KIND);
        bus.write32(fp - 4, at);
        self.ip = handler;
        self.in_fault = Some((at, handler));
        Ok(())
    }

    /// The handler of the fault being handled, if any, has returned or
    /// restarted the game: note it and say so.
    #[cold]
    fn fault_done(&mut self, restarted: bool) {
        let Some((ip, handler)) = self.in_fault.take() else { return };
        if self.faults.iter().all(|f| f.ip != ip) {
            let fault = Handled { ip, handler, restarted };
            self.faults.push(fault);
            say_once(self.set, fault);
        }
    }

    /// Save the current frame's locals in the cache and open a new frame
    /// at `fp`.
    fn push_frame(&mut self, bus: &mut impl Bus, ret: u32, fp: u32, ret_type: u32) {
        self.r[RIP] = ret;
        let old = self.r[FP];
        let locals: [u32; 16] = self.r[..16].try_into().unwrap();
        self.locals.push(bus, old, locals);
        self.r[PFP] = old | ret_type;
        self.r[FP] = fp;
        self.r[SP] = fp + 64;
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn call(&mut self, bus: &mut impl Bus, target: u32, ret: u32) {
        let fp = (self.r[SP] + 63) & !63;
        self.push_frame(bus, ret, fp, 0);
        self.ip = target;
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn calls(&mut self, bus: &mut impl Bus, n: u32, ret: u32) -> Result<(), FaultKind> {
        if n > 259 {
            return Err(FaultKind::Constraint);
        }
        let table = bus.read32(self.sat + 152);
        let entry = bus.read32(table + 48 + 4 * n);
        let target = entry & !3;
        if entry & 3 == 2 && self.pc & PC_SUPERVISOR == 0 {
            let fp = (bus.read32(table + 12) + 63) & !63;
            let ret_type = 2 | (self.pc & PC_TRACE);
            self.push_frame(bus, ret, fp, ret_type);
            self.pc |= PC_SUPERVISOR;
        } else {
            let fp = (self.r[SP] + 63) & !63;
            self.push_frame(bus, ret, fp, 0);
        }
        self.ip = target;
        Ok(())
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn ret<B: Bus>(&mut self, bus: &mut B) -> Result<(), FaultKind> {
        let ret_type = self.r[PFP] & 7;
        let frame = self.r[FP];
        // The previous frame becomes current: its locals come from the
        // cache, or from its frame in memory if they were spilled.
        //
        // FP <- PFP with only bits 0-3 cleared: bits 0-2 are the return
        // status and bit 3 the prereturn-trace flag, the rest is the
        // address (80960KB Programmer's Reference Manual, 270567-001,
        // ch. 4 "Return Status and Prereturn-Trace Information" and
        // Figure 4-2; `ret` in ch. 11: "FP <- PFP"). The same manual says
        // the KB aligns each *new* frame on 64 bytes (SALIGN = 4, appendix
        // E), which `call`, `calls` and interrupts do, and that it ignores
        // FP's six low bits. Masking those off here breaks `doa`, which
        // loads FP and PFP by hand for its tasks with 16-byte-aligned
        // frames (its first is at 0x5018D0) and runs on the real chip: a
        // return there must give back the frame address it saved.
        let restore = |cpu: &mut Self, bus: &mut B| {
            cpu.r[FP] = cpu.r[PFP] & !15;
            let locals = cpu.locals.pop(bus, cpu.r[FP]);
            cpu.r[..16].copy_from_slice(&locals);
            cpu.ip = cpu.r[RIP];
        };
        match ret_type {
            0 => restore(self, bus),
            1 | 7 => {
                let pc = bus.read32(frame - 16);
                let ac = bus.read32(frame - 12);
                if ret_type == 7 {
                    bus.interrupt_returned();
                } else {
                    self.fault_done(false);
                }
                restore(self, bus);
                self.ac = ac;
                // Only supervisor code may restore the full process controls.
                if self.pc & PC_SUPERVISOR != 0 {
                    self.pc = pc;
                }
                self.check_interrupts(bus);
            }
            2 | 3 => {
                restore(self, bus);
                if self.pc & PC_SUPERVISOR != 0 {
                    self.pc = (self.pc & !(PC_SUPERVISOR | PC_TRACE)) | (ret_type & 1);
                }
            }
            t => return Err(FaultKind::BadReturn(t)),
        }
        Ok(())
    }

    fn get(&self, op: &Operand) -> u32 {
        match *op {
            Operand::Reg(r) => self.r[r as usize],
            Operand::Lit(v) => v,
            _ => 0,
        }
    }

    fn reg_index(op: &Operand) -> usize {
        match *op {
            Operand::Reg(r) => r as usize,
            _ => unreachable!("destination must be a register"),
        }
    }

    fn set(&mut self, op: &Operand, v: u32) {
        self.r[Self::reg_index(op)] = v;
    }

    fn ea(&self, m: &MemRef) -> u32 {
        let r = |i: u8| self.r[i as usize];
        match *m {
            MemRef::Abs(a) => a,
            MemRef::Base { abase, disp } => r(abase).wrapping_add(disp),
            MemRef::IpRel { target } => target,
            MemRef::Index { disp, index, scale } => disp.wrapping_add(r(index).wrapping_mul(scale as u32)),
            MemRef::BaseIndex { abase, disp, index, scale } => {
                r(abase).wrapping_add(disp).wrapping_add(r(index).wrapping_mul(scale as u32))
            }
        }
    }

    fn get_real(&self, op: &Operand, kind: Real) -> f64 {
        match *op {
            Operand::FpReg(i) => self.fpr[i as usize],
            Operand::FpLit(s) => {
                if s == "1.0" {
                    1.0
                } else {
                    0.0
                }
            }
            Operand::Reg(r) => {
                let r = r as usize;
                match kind {
                    Real::Single => single_to_f64(self.r[r]),
                    Real::Double => f64::from_bits(((self.r[(r + 1) & 31] as u64) << 32) | self.r[r] as u64),
                }
            }
            _ => 0.0,
        }
    }

    /// The NaN an operation on `ops` gives (80960KB Programmer's Reference
    /// Manual, 270567-001, "Operations on NaNs"): the operand that is one,
    /// quieted; of two, the one with the greater fraction (as they are in the
    /// registers; of two alike the first: the manual doesn't say); of none,
    /// [`NEW_NAN`].
    #[cold]
    fn nan_result(&self, ops: &[Operand], kind: Real) -> f64 {
        const FRACTION: u64 = (1 << 52) - 1;
        let mut best: Option<u64> = None;
        for op in ops {
            let v = match (op, kind) {
                (Operand::Reg(r), Real::Single) => widen_nan(self.r[*r as usize]),
                _ => self.get_real(op, kind).to_bits(),
            };
            if f64::from_bits(v).is_nan() && best.is_none_or(|b| v & FRACTION > b & FRACTION) {
                best = Some(v);
            }
        }
        f64::from_bits(best.map_or(NEW_NAN, |b| b | QUIET))
    }

    fn set_real(&mut self, op: &Operand, v: f64, kind: Real) {
        match *op {
            Operand::FpReg(i) => self.fpr[i as usize] = v,
            Operand::Reg(r) => {
                let r = r as usize;
                match kind {
                    Real::Single => self.r[r] = f64_to_single(v),
                    Real::Double => {
                        let b = v.to_bits();
                        self.r[r] = b as u32;
                        self.r[(r + 1) & 31] = (b >> 32) as u32;
                    }
                }
            }
            _ => {}
        }
    }

    #[doc(hidden)]
    #[inline(always)]
    pub fn compare<T: PartialOrd>(&mut self, a: T, b: T) {
        self.set_cc(if a < b {
            CC_LESS
        } else if a == b {
            CC_EQUAL
        } else if a > b {
            CC_GREATER
        } else {
            0
        });
    }

    /// Branch condition for the low three opcode bits (`bno` is mask 0).
    #[doc(hidden)]
    #[inline(always)]
    pub fn cond(&self, mask: u32) -> bool {
        if mask == 0 {
            self.cc() == 0
        } else {
            self.cc() & mask != 0
        }
    }

    /// Global or local register `n` (0 to 31: r0-r15, then g0-g15).
    pub fn reg(&self, n: u8) -> u32 {
        self.r[usize::from(n & 31)]
    }

    /// The address a memory operand names now.
    pub fn effective_address(&self, m: &MemRef) -> u32 {
        self.ea(m)
    }

    pub fn decode_at(&self, bus: &impl Bus) -> Insn {
        decode(self.ip, |a| bus.fetch(a))
    }

    fn fetch_insn(&mut self, bus: &impl Bus) -> Rc<Insn> {
        let ip = self.ip;
        if ip < ICACHE_BYTES && ip & 3 == 0 && bus.is_rom(ip) {
            if self.icache.is_empty() {
                self.icache = vec![None; (ICACHE_BYTES / 4) as usize];
            }
            let slot = &mut self.icache[(ip / 4) as usize];
            return slot.get_or_insert_with(|| Rc::new(decode(ip, |a| bus.fetch(a)))).clone();
        }
        if ip < RAM_CACHE_BYTES && ip & 3 == 0 {
            if let Some(insn) = self.fetch_ram_insn(bus) {
                return insn;
            }
        }
        Rc::new(self.decode_at(bus))
    }

    /// The cached decode of the instruction at `ip` in writable memory,
    /// made (and kept) if memory holds what it was decoded from.
    fn fetch_ram_insn(&mut self, bus: &impl Bus) -> Option<Rc<Insn>> {
        let ip = self.ip;
        let w0 = bus.fetch(ip)?;
        let (page, slot) = ((ip / 4) as usize / RAM_PAGE_SLOTS, (ip / 4) as usize % RAM_PAGE_SLOTS);
        if self.ram_cache.is_empty() {
            self.ram_cache.resize_with((RAM_CACHE_BYTES / 4) as usize / RAM_PAGE_SLOTS, || None);
        }
        let page = self.ram_cache[page].get_or_insert_with(|| vec![None; RAM_PAGE_SLOTS].into_boxed_slice());
        if let Some((insn, second)) = &page[slot] {
            // The second word only counts for a two-word instruction.
            if insn.word == w0 && (insn.size < 8 || bus.fetch(ip + 4).unwrap_or(0) == *second) {
                return Some(insn.clone());
            }
        }
        let insn = Rc::new(decode(ip, |a| bus.fetch(a)));
        page[slot] = Some((insn.clone(), bus.fetch(ip + 4).unwrap_or(0)));
        Some(insn)
    }

    /// True if an interrupt is pending at a priority that would be taken now.
    #[inline(always)]
    pub fn interrupt_due(&self) -> bool {
        self.has_pending()
            && self.highest_pending().is_some_and(|v| (v >> 3) as u32 == 31 || (v >> 3) as u32 > self.priority())
    }

    /// Take the highest pending interrupt if it is due (what `step` does
    /// before each instruction).
    pub fn take_interrupts(&mut self, bus: &mut impl Bus) {
        if self.has_pending() {
            self.check_interrupts(bus);
        }
    }

    /// Execute one instruction without checking for interrupts first.
    pub fn step_insn(&mut self, bus: &mut impl Bus) -> Result<(u32, Flow), Stop> {
        let insn = self.fetch_insn(bus);
        let ip = self.ip;
        if let Some(m) = &mut self.meter {
            self.last_cost = m.charge(&insn, &mut self.tags);
        }
        self.exec(bus, &insn.view()).map_err(|kind| Stop::Fault { kind, ip })?;
        self.icount += 1;
        Ok((ip, insn.flow))
    }

    /// Execute one instruction (taking any interrupt that's due first).
    /// Returns the executed instruction's address and control flow.
    pub fn step(&mut self, bus: &mut impl Bus) -> Result<(u32, Flow), Stop> {
        self.take_interrupts(bus);
        self.step_insn(bus)
    }

    /// Execute `insn` (at `self.ip`). Public for recompiled code, which
    /// calls it with constant instructions it doesn't translate itself.
    #[doc(hidden)]
    pub fn exec(&mut self, bus: &mut impl Bus, insn: &InsnRef) -> Result<(), FaultKind> {
        let next = insn.next();
        let ops = insn.operands;
        let op = insn.word >> 24;
        self.ip = next;

        if insn.flow == Flow::Invalid {
            return Err(FaultKind::Operation);
        }

        match op {
            0x00..=0x1f => match (op, insn.flow) {
                (_, Flow::Jump(t)) => self.ip = t,
                (_, Flow::Call(t)) => self.call(bus, t, next),
                (_, Flow::Link(t)) => {
                    self.r[G14] = next;
                    self.ip = t;
                }
                (_, Flow::Return) => self.ret(bus)?,
                (_, Flow::Branch(t)) => {
                    if self.cond(op & 7) {
                        self.ip = t;
                    }
                }
                (_, Flow::CondFault) => {
                    if self.cond(op & 7) {
                        return Err(FaultKind::Conditional);
                    }
                }
                _ => return Err(FaultKind::Operation),
            },
            0x20..=0x27 => {
                let v = self.cond(op & 7) as u32;
                self.set(&ops[0], v);
            }
            0x30..=0x3f => {
                let Flow::Branch(t) = insn.flow else { return Err(FaultKind::Operation) };
                let src1 = self.get(&ops[0]);
                let src2 = self.get(&ops[1]);
                let take = match op {
                    0x30 | 0x37 => {
                        let set = src2 & (1 << (src1 & 31)) != 0;
                        self.set_cc(if set { CC_EQUAL } else { 0 });
                        set == (op == 0x37)
                    }
                    0x31..=0x36 => {
                        self.compare(src1, src2);
                        self.cond(op & 7)
                    }
                    _ => {
                        self.compare(src1 as i32, src2 as i32);
                        self.cond(op & 7)
                    }
                };
                if take {
                    self.ip = t;
                }
            }
            0x58..=0x7f => self.exec_reg(bus, insn, next)?,
            0x80..=0xcf => self.exec_mem(bus, insn, next)?,
            _ => return Err(FaultKind::Operation),
        }
        Ok(())
    }

    fn exec_reg(&mut self, bus: &mut impl Bus, insn: &InsnRef, next: u32) -> Result<(), FaultKind> {
        let full = ((insn.word >> 24) << 4) | ((insn.word >> 7) & 0xf);
        let ops = insn.operands;
        let s1 = || self.get(&ops[0]);
        let s2 = || self.get(&ops[1]);
        let bit = |v: u32| 1u32 << (v & 31);
        macro_rules! dst3 {
            ($v:expr) => {{
                let v = $v;
                self.set(&ops[2], v)
            }};
        }

        match full {
            0x580 => dst3!(s2() ^ bit(s1())),
            0x581 => dst3!(s2() & s1()),
            0x582 => dst3!(s2() & !s1()),
            0x583 => dst3!(s2() | bit(s1())),
            0x584 => dst3!(!s2() & s1()),
            0x586 => dst3!(s2() ^ s1()),
            0x587 => dst3!(s2() | s1()),
            0x588 => dst3!(!(s2() | s1())),
            0x589 => dst3!(!(s2() ^ s1())),
            0x58a => {
                let v = !s1();
                self.set(&ops[1], v)
            }
            0x58b => dst3!(s2() | !s1()),
            0x58c => dst3!(s2() & !bit(s1())),
            0x58d => dst3!(!s2() | s1()),
            0x58e => dst3!(!(s2() & s1())),
            0x58f => {
                let v = if self.cc() & CC_EQUAL != 0 { s2() | bit(s1()) } else { s2() & !bit(s1()) };
                dst3!(v)
            }
            0x590 | 0x591 => dst3!(s2().wrapping_add(s1())),
            0x592 | 0x593 => dst3!(s2().wrapping_sub(s1())),
            0x598 => dst3!(if s1() >= 32 { 0 } else { s2() >> s1() }),
            0x59a => {
                // Shift right "dividing": rounds toward zero for negatives.
                let (n, v) = (s1().min(32), s2() as i32);
                let r = if n >= 32 {
                    0
                } else {
                    let q = v >> n;
                    if v < 0 && (v & ((1i64 << n) - 1) as i32) != 0 {
                        q + 1
                    } else {
                        q
                    }
                };
                dst3!(r as u32)
            }
            0x59b => dst3!(((s2() as i32) >> s1().min(31)) as u32),
            0x59c | 0x59e => dst3!(if s1() >= 32 { 0 } else { s2() << s1() }),
            0x59d => dst3!(s2().rotate_left(s1() & 31)),
            0x5a0 => self.compare(s1(), s2()),
            0x5a1 => self.compare(s1() as i32, s2() as i32),
            0x5a2 | 0x5a3 => {
                if self.cc() & CC_LESS == 0 {
                    let le = if full == 0x5a2 { s1() <= s2() } else { (s1() as i32) <= (s2() as i32) };
                    self.set_cc(if le { CC_EQUAL } else { CC_GREATER });
                }
            }
            0x5a4..=0x5a7 => {
                let (a, b) = (s1(), s2());
                if full & 1 == 0 {
                    self.compare(a, b)
                } else {
                    self.compare(a as i32, b as i32)
                }
                dst3!(if full < 0x5a6 { b.wrapping_add(1) } else { b.wrapping_sub(1) })
            }
            0x5ac => {
                let (a, b) = (s1(), s2());
                let any = (0..4).any(|i| (a >> (i * 8)) & 0xff == (b >> (i * 8)) & 0xff);
                self.set_cc(if any { CC_EQUAL } else { 0 });
            }
            0x5ae => {
                let set = s2() & bit(s1()) != 0;
                self.set_cc(if set { CC_EQUAL } else { 0 });
            }
            0x5b0 | 0x5b2 => {
                let carry_in = (self.cc() >> 1) & 1;
                let (a, b) = (s1() as u64, s2() as u64);
                let r = if full == 0x5b0 { a + b + carry_in as u64 } else { b + (!a & 0xffff_ffff) + carry_in as u64 };
                let res = r as u32;
                let (sa, sb) = if full == 0x5b0 { (a as u32, b as u32) } else { (!(a as u32), b as u32) };
                let overflow = ((sa ^ res) & (sb ^ res)) >> 31;
                self.set_cc((((r >> 32) as u32 & 1) << 1) | overflow);
                dst3!(res)
            }
            0x5cc | 0x5dc | 0x5ec | 0x5fc => {
                let n = match full {
                    0x5cc => 1,
                    0x5dc => 2,
                    0x5ec => 3,
                    _ => 4,
                };
                let d = Self::reg_index(&ops[1]);
                match ops[0] {
                    Operand::Reg(s) => {
                        let vals: [u32; 4] = std::array::from_fn(|i| self.r[(s as usize + i) & 31]);
                        for (i, &v) in vals.iter().enumerate().take(n) {
                            self.r[(d + i) & 31] = v;
                        }
                    }
                    Operand::Lit(v) => {
                        self.r[d] = v;
                        for i in 1..n {
                            self.r[(d + i) & 31] = 0;
                        }
                    }
                    _ => {}
                }
            }
            0x600..=0x602 => {
                let (dst, src) = (s1(), s2());
                let words = [1, 2, 4][(full - 0x600) as usize];
                let mut msg = [0; 4];
                for (i, w) in msg.iter_mut().enumerate().take(words as usize) {
                    *w = bus.read32(src + 4 * i as u32);
                }
                if dst == IAC_PORT && words == 4 {
                    self.iac(bus, msg);
                } else if dst == ICR_PORT && words == 1 {
                    self.icr = msg[0];
                } else {
                    for (i, &w) in msg.iter().enumerate().take(words as usize) {
                        bus.write32(dst + 4 * i as u32, w);
                    }
                }
                self.set_cc(CC_EQUAL);
            }
            0x610 | 0x612 => {
                let addr = s1() & !3;
                let old = bus.read32(addr);
                let d = Self::reg_index(&ops[2]);
                let new = if full == 0x612 { old.wrapping_add(s2()) } else { (self.r[d] & s2()) | (old & !s2()) };
                bus.write32(addr, new);
                self.r[d] = old;
            }
            0x615 => {
                let v = bus.read32(s1() & !3);
                self.set(&ops[1], v);
                self.set_cc(CC_EQUAL);
            }
            0x640 | 0x641 => {
                let v = if full == 0x641 { s1() } else { !s1() };
                if v == 0 {
                    self.set(&ops[1], u32::MAX);
                    self.set_cc(0);
                } else {
                    self.set(&ops[1], 31 - v.leading_zeros());
                    self.set_cc(CC_EQUAL);
                }
            }
            // dmovt: move, and test the low byte for an ASCII digit. The
            // instruction's page (270567-001, p. 11-56) gives 000 for a
            // digit and 010 otherwise, chapter 6's overview the reverse;
            // `vf2` reads numbers with `dmovt; bo`, leaving on a
            // non-digit, as the page has it.
            0x644 => {
                let v = s1();
                self.set(&ops[1], v);
                self.set_cc(if (v as u8).is_ascii_digit() { 0 } else { CC_EQUAL });
            }
            0x645 => {
                let (mask, src) = (s1(), s2());
                let old = self.ac;
                self.ac = (src & mask) | (old & !mask);
                dst3!(old)
            }
            0x650 => {
                let (mask, src) = (s1(), s2());
                let d = Self::reg_index(&ops[2]);
                self.r[d] = (src & mask) | (self.r[d] & !mask);
            }
            0x651 => {
                let (pos, len) = (s1() & 31, s2());
                let d = Self::reg_index(&ops[2]);
                let mask = if len >= 32 { u32::MAX } else { (1u32 << len) - 1 };
                self.r[d] = (self.r[d] >> pos) & mask;
            }
            0x654 => {
                let (mask, src) = (s1(), s2());
                let old = self.tc;
                self.tc = (src & mask) | (old & !mask);
                dst3!(old)
            }
            0x655 => {
                let mask = s2();
                let d = Self::reg_index(&ops[2]);
                let old = self.pc;
                if mask != 0 {
                    if self.pc & PC_SUPERVISOR == 0 {
                        return Err(FaultKind::Unimplemented("modpc in user mode"));
                    }
                    self.pc = (self.r[d] & mask) | (old & !mask);
                }
                self.r[d] = old;
                self.check_interrupts(bus);
            }
            0x660 => {
                let n = s1();
                self.calls(bus, n, next)?
            }
            0x66d => self.locals.flush(bus),
            0x66b | 0x66c | 0x66f => {}
            0x670 => {
                let v = s1() as u64 * s2() as u64;
                let d = Self::reg_index(&ops[2]);
                self.r[d] = v as u32;
                self.r[(d + 1) & 31] = (v >> 32) as u32;
            }
            0x671 => {
                let divisor = s1() as u64;
                if divisor == 0 {
                    return self.zero_divide(bus, insn.addr, next);
                }
                let lo = match ops[1] {
                    Operand::Reg(r) => r as usize,
                    _ => return Err(FaultKind::Operation),
                };
                let dividend = ((self.r[(lo + 1) & 31] as u64) << 32) | self.r[lo] as u64;
                let d = Self::reg_index(&ops[2]);
                self.r[d] = (dividend % divisor) as u32;
                self.r[(d + 1) & 31] = (dividend / divisor) as u32;
            }
            0x701 | 0x741 => dst3!(s2().wrapping_mul(s1())),
            0x708 | 0x70b => {
                let (a, b) = (s1(), s2());
                if a == 0 {
                    return self.zero_divide(bus, insn.addr, next);
                }
                dst3!(if full == 0x70b { b / a } else { b % a })
            }
            0x748 | 0x749 | 0x74b => {
                let (a, b) = (s1() as i32, s2() as i32);
                if a == 0 {
                    return self.zero_divide(bus, insn.addr, next);
                }
                let v = match full {
                    0x74b => b.wrapping_div(a),
                    0x748 => b.wrapping_rem(a),
                    _ => {
                        // modi: result takes the divisor's sign.
                        let r = b.wrapping_rem(a);
                        if r != 0 && ((r < 0) != (a < 0)) {
                            r + a
                        } else {
                            r
                        }
                    }
                };
                dst3!(v as u32)
            }
            0x674..=0x6e3 | 0x78b..=0x79f => self.exec_float(insn, full)?,
            _ => return Err(FaultKind::Unimplemented(insn.mnemonic)),
        }
        Ok(())
    }

    fn exec_float(&mut self, insn: &InsnRef, full: u32) -> Result<(), FaultKind> {
        use Real::*;
        let ops = insn.operands;
        // Bit 4 marks the long-real forms from 0x680 (0x69x of 0x68x);
        // below, 0x676 is scalerl and 0x677 scaler (single).
        let k = if (full >> 4) & 1 == 1 && (0x680..0x6c0).contains(&full)
            || matches!(full, 0x79b..=0x79f | 0x6d9 | 0x676)
        {
            Double
        } else {
            Single
        };
        let r1 = |c: &Self| c.get_real(&ops[0], k);
        let r2 = |c: &Self| c.get_real(&ops[1], k);
        match full {
            0x674 => {
                let v = self.get(&ops[0]) as i32 as f64;
                self.set_real(&ops[1], v, Single)
            }
            0x675 => {
                let lo = Self::reg_index(&ops[0]);
                let v = (((self.r[(lo + 1) & 31] as u64) << 32) | self.r[lo] as u64) as i64 as f64;
                self.set_real(&ops[1], v, Single)
            }
            0x676 | 0x677 => {
                let n = self.get(&ops[0]) as i32;
                let mut v = self.get_real(&ops[1], k) * 2f64.powi(n);
                if v.is_nan() {
                    v = self.nan_result(&ops[1..2], k);
                }
                self.set_real(&ops[2], v, k)
            }
            0x684 | 0x685 | 0x694 | 0x695 => {
                let (a, b) = (r1(self), r2(self));
                self.compare(a, b)
            }
            0x68f | 0x69f => return Err(FaultKind::Unimplemented(insn.mnemonic)),
            0x680..=0x69e => {
                let base = full & !0x10;
                let unary = matches!(base, 0x688..=0x68e);
                let a = r1(self);
                let mut v = if unary {
                    match base {
                        0x688 => a.sqrt(),
                        0x689 => a.exp2() - 1.0,
                        0x68a => a.abs().log2().floor(),
                        0x68b => a.round_ties_even(),
                        0x68c => a.sin(),
                        0x68d => a.cos(),
                        _ => a.tan(),
                    }
                } else {
                    let b = r2(self);
                    match base {
                        0x680 => b.atan2(a),
                        0x681 => b * (a + 1.0).log2(),
                        0x682 => b * a.log2(),
                        _ => b % a,
                    }
                };
                let dst = if unary { &ops[1] } else { &ops[2] };
                if v.is_nan() {
                    v = self.nan_result(&ops[..if unary { 1 } else { 2 }], k);
                }
                self.set_real(dst, v, k)
            }
            0x6c0..=0x6c3 => {
                let v = self.get_real(&ops[0], Single);
                let v = if full & 2 == 0 { v.round_ties_even() } else { v.trunc() };
                let d = Self::reg_index(&ops[1]);
                if full & 1 == 0 {
                    self.r[d] = v as i32 as u32;
                } else {
                    let w = v as i64 as u64;
                    self.r[d] = w as u32;
                    self.r[(d + 1) & 31] = (w >> 32) as u32;
                }
            }
            0x6c9 | 0x6d9 => {
                let v = r1(self);
                self.set_real(&ops[1], v, k)
            }
            0x6e1 => {
                let v = match ops[0] {
                    Operand::Reg(r) => {
                        let r = r as usize;
                        ext80_to_f64(self.r[r], self.r[(r + 1) & 31], self.r[(r + 2) & 31])
                    }
                    _ => self.get_real(&ops[0], Double),
                };
                match ops[1] {
                    Operand::Reg(r) => {
                        let (a, b, c) = f64_to_ext80(v);
                        let r = r as usize;
                        self.r[r] = a;
                        self.r[(r + 1) & 31] = b;
                        self.r[(r + 2) & 31] = c;
                    }
                    _ => self.set_real(&ops[1], v, Double),
                }
            }
            0x6e2 | 0x6e3 => {
                let (a, b) = (self.get_real(&ops[0], Double), self.get_real(&ops[1], Double));
                let sign_neg = if full == 0x6e2 { b.is_sign_negative() } else { !b.is_sign_negative() };
                let v = if sign_neg { -a.abs() } else { a.abs() };
                self.set_real(&ops[2], v, Double)
            }
            0x78b..=0x79f => {
                let (a, b) = (r1(self), r2(self));
                let mut v = match full & 0xf {
                    0xb => b / a,
                    0xc => b * a,
                    0xd => b - a,
                    _ => b + a,
                };
                if v.is_nan() {
                    v = self.nan_result(&ops[..2], k);
                }
                self.set_real(&ops[2], v, k)
            }
            _ => return Err(FaultKind::Unimplemented(insn.mnemonic)),
        }
        Ok(())
    }

    fn exec_mem(&mut self, bus: &mut impl Bus, insn: &InsnRef, next: u32) -> Result<(), FaultKind> {
        let op = insn.word >> 24;
        let ops = insn.operands;
        let (Some(Operand::Mem(m)), reg) = (ops.iter().find(|o| matches!(o, Operand::Mem(_))), ops.first()) else {
            return Err(FaultKind::Operation);
        };
        let ea = self.ea(m);
        let ri = |o: Option<&Operand>| match o {
            Some(Operand::Reg(r)) => *r as usize,
            _ => 0,
        };
        match op {
            0x84 => self.ip = ea,
            0x85 => {
                self.set(&ops[1], next);
                self.ip = ea;
            }
            0x86 => self.call(bus, ea, next),
            0x8c => self.set(&ops[1], ea),
            0x80 => self.r[ri(ops.get(1))] = bus.read8(ea) as u32,
            0xc0 => self.r[ri(ops.get(1))] = bus.read8(ea) as i8 as i32 as u32,
            0x88 => self.r[ri(ops.get(1))] = bus.read16(ea) as u32,
            0xc8 => self.r[ri(ops.get(1))] = bus.read16(ea) as i16 as i32 as u32,
            0x82 | 0xc2 => bus.write8(ea, self.r[ri(reg)] as u8),
            0x8a | 0xca => bus.write16(ea, self.r[ri(reg)] as u16),
            0x90 | 0x98 | 0xa0 | 0xb0 => {
                let n = match op {
                    0x90 => 1,
                    0x98 => 2,
                    0xa0 => 3,
                    _ => 4,
                };
                let d = ri(ops.get(1));
                for i in 0..n {
                    self.r[(d + i) & 31] = bus.read32(ea.wrapping_add(4 * i as u32));
                }
            }
            0x92 | 0x9a | 0xa2 | 0xb2 => {
                let n = match op {
                    0x92 => 1,
                    0x9a => 2,
                    0xa2 => 3,
                    _ => 4,
                };
                let s = ri(reg);
                for i in 0..n {
                    bus.write32(ea.wrapping_add(4 * i as u32), self.r[(s + i) & 31]);
                }
            }
            _ => return Err(FaultKind::Operation),
        }
        Ok(())
    }

    fn iac(&mut self, bus: &mut impl Bus, msg: [u32; 4]) {
        match msg[0] >> 24 {
            // Reinitialise processor: new SAT, PRCB and first IP.
            0x93 => self.reinit(bus, msg[1], msg[2], msg[3]),
            // Interrupt: vector in the low byte.
            0x40 => self.post_interrupt(msg[0] as u8),
            // Purge instruction cache, test pending interrupts.
            0x89 => {}
            0x41 => self.check_interrupts(bus),
            _ => self.unhandled_iac.push(msg),
        }
    }
}

/// The on-chip local-register cache.
///
/// What it models (Intel 80960KB data sheet, "Multiple Register Sets";
/// i960 Jx Microprocessor Developer's Manual, ch. 7 and `flushreg`):
/// - The 80960KB "holds up to four local register frames", so "up to three
///   procedure calls can be made without having to access the procedure
///   stack resident in memory"; when another is called "the 80960KB moves
///   the oldest local register set in the stack-frame cache to a procedure
///   stack in memory" (80960KB data sheet). One frame is the current
///   procedure's, so three callers' sets are cached here.
/// - A call (and an interrupt, an implicit call) pushes the caller's r0-r15;
///   a return pops the newest set, or reads the frame from memory if none
///   is cached (it was spilled, or `flushreg` ran).
/// - `flushreg` "copies the contents of every cached register set, except
///   the current set, to its associated stack frame in memory" and marks
///   the cache purged (i960 Jx manual, `flushreg`; assumed the same on the
///   KB, which shares the architecture).
/// - Like the hardware as documented, it is a stack, not tagged by address:
///   a store to a cached frame in memory doesn't change the set, and code
///   that changes a caller's PFP must `flushreg` first. `sgt24h` relies on
///   the first: it clears work RAM, its own callers' frames included, from
///   inside a call and then returns.
///
/// Not modelled: memory is also written when a set is pushed
/// ([`WRITE_THROUGH`]), so RAM, and the state hash over it, is what it was
/// before the cache was modelled. Reading a cached frame from memory, the
/// only way to tell, is undefined by the architecture until `flushreg`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalCache {
    /// Frame address and r0-r15 of each cached set, oldest first.
    sets: [(u32, [u32; 16]); CACHED_SETS],
    len: usize,
}

/// [`Cpu::arch_state`]: the CPU's state but its instruction count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchState {
    r: [u32; 32],
    fpr: [u64; 4],
    /// IP, AC, PC, TC, SAT, PRCB, ICR, the interrupt table and stack.
    ctl: [u32; 9],
    pending: [u32; 8],
    locals: LocalCache,
}

impl ArchState {
    /// How `self` differs from `before`, if only in r0-r15/g0-g15: each
    /// register that changed, with what was added to it (wrapping).
    pub fn changes(&self, before: &ArchState) -> Option<Vec<(usize, u32)>> {
        let same = ArchState { r: before.r, ..self.clone() };
        (same == *before).then(|| {
            (0..32).filter(|&i| self.r[i] != before.r[i]).map(|i| (i, self.r[i].wrapping_sub(before.r[i]))).collect()
        })
    }
}

/// Cached caller frames: the KB's four sets less the current procedure's.
pub const CACHED_SETS: usize = 3;

/// Also write each pushed set to its frame at once. Measured on the eight
/// supported games' coin-start runs, false (write-back only, as the chip
/// does) leaves every game's behaviour unchanged (same report, same final
/// IP) but changes the state hash: 100-200 words of dead stack frames in
/// work RAM hold older contents.
const WRITE_THROUGH: bool = true;

impl LocalCache {
    /// Cached sets, oldest first.
    pub fn sets(&self) -> &[(u32, [u32; 16])] {
        &self.sets[..self.len]
    }

    #[inline(always)]
    fn push(&mut self, bus: &mut impl Bus, fp: u32, locals: [u32; 16]) {
        if self.len == CACHED_SETS {
            let (old_fp, old) = self.sets[0];
            write_frame(bus, old_fp, &old);
            self.sets.rotate_left(1);
            self.len -= 1;
        }
        self.sets[self.len] = (fp, locals);
        self.len += 1;
        if WRITE_THROUGH {
            write_frame(bus, fp, &locals);
        }
    }

    #[inline(always)]
    fn pop(&mut self, bus: &mut impl Bus, fp: u32) -> [u32; 16] {
        if self.len > 0 {
            self.len -= 1;
            return self.sets[self.len].1;
        }
        std::array::from_fn(|i| bus.read32(fp + 4 * i as u32))
    }

    fn flush(&mut self, bus: &mut impl Bus) {
        for (fp, locals) in &self.sets[..self.len] {
            write_frame(bus, *fp, locals);
        }
        self.len = 0;
    }
}

fn write_frame(bus: &mut impl Bus, fp: u32, locals: &[u32; 16]) {
    for (i, &v) in locals.iter().enumerate() {
        bus.write32(fp + 4 * i as u32, v);
    }
}

state::fields!(LocalCache { sets, len });

/// The quiet bit of an `f64` NaN.
const QUIET: u64 = 1 << 51;

/// The NaN an invalid operation without a NaN operand gives. Its fraction is
/// the manual's "standard QNaN"; the manual does not give the sign (it is "not
/// interpreted"), which is set here, as an x86's is, *unconfirmed*: an ARM's is
/// clear, and `skytargt` stores one (`divr` at 0xAE50).
const NEW_NAN: u64 = 0xfff8_0000_0000_0000;

/// A single real NaN's bits as an `f64`'s, the fraction extended with zeros.
fn widen_nan(v: u32) -> u64 {
    if !f32::from_bits(v).is_nan() {
        return f64::from(f32::from_bits(v)).to_bits();
    }
    u64::from(v >> 31) << 63 | 0x7ff << 52 | u64::from(v & 0x7f_ffff) << 29
}

/// A single real's value; a NaN quieted, with its sign and fraction.
fn single_to_f64(v: u32) -> f64 {
    let x = f32::from_bits(v);
    if x.is_nan() {
        f64::from_bits(widen_nan(v) | QUIET)
    } else {
        f64::from(x)
    }
}

/// `v` as a single real's bits; a NaN's fraction truncated.
fn f64_to_single(v: f64) -> u32 {
    if v.is_nan() {
        let b = v.to_bits();
        return (b >> 63 << 31) as u32 | 0x7fc0_0000 | (b >> 29) as u32 & 0x3f_ffff;
    }
    (v as f32).to_bits()
}

/// 80-bit extended real (in three registers: mantissa lo, hi, sign/exp) to f64.
fn ext80_to_f64(lo: u32, hi: u32, se: u32) -> f64 {
    let mant = ((hi as u64) << 32) | lo as u64;
    let sign = if se & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = (se & 0x7fff) as i32;
    if exp == 0 && mant == 0 {
        return 0.0 * sign;
    }
    if exp == 0x7fff {
        return if mant << 1 == 0 { sign * f64::INFINITY } else { f64::NAN };
    }
    sign * (mant as f64) * 2f64.powi(exp - 16383 - 63)
}

fn f64_to_ext80(v: f64) -> (u32, u32, u32) {
    let sign = if v.is_sign_negative() { 0x8000 } else { 0 };
    if v == 0.0 {
        return (0, 0, sign);
    }
    if v.is_infinite() {
        return (0, 0x8000_0000, sign | 0x7fff);
    }
    if v.is_nan() {
        return (0, 0xc000_0000, 0x7fff);
    }
    let a = v.abs();
    let e = a.log2().floor() as i32;
    let mut mant = (a / 2f64.powi(e) * 2f64.powi(63)) as u64;
    let mut exp = e + 16383;
    if mant >> 63 == 0 {
        mant <<= 1;
        exp -= 1;
    }
    (mant as u32, (mant >> 32) as u32, sign | exp as u32)
}

// Save states: the decoded-instruction cache and diagnostics are rebuilt or
// dropped.
// (`state::fields!`, but `pending_words` is derived from `pending` on load.)
macro_rules! cpu_state {
    ($($f:ident),*) => {
        impl state::State for Cpu {
            fn save(&self, w: &mut state::Writer) {
                $( state::State::save(&self.$f, w); )*
            }
            fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
                $( state::State::load(&mut self.$f, r)?; )*
                self.sum_pending();
                Ok(())
            }
        }
    };
}
cpu_state!(r, fpr, ip, ac, pc, tc, sat, prcb, int_table, int_stack, icr, pending, icount, locals);

#[cfg(test)]
mod tests;
