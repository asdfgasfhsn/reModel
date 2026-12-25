//! An opt-in cost model for the i960KB's time (docs/hw/i960-timing.md):
//! clocks per instruction, instruction cache misses, the bus and the wait
//! for the TGP's results, in place of [`crate::CYCLES_PER_INSN`]. For
//! measuring, not for play: the interpreter only, no idle skip, and off
//! unless [`set_default`] is called (the CLI's `--i960-timing`).
//!
//! Instruction clocks are the 80960KB Programmer's Reference Manual's
//! (March 1988), appendix C; bus cycles the Hardware Designer's Reference
//! Manual's. The board's wait states and the TGP's rate are not known:
//! the three profiles bracket them.

use crate::{bus::FRAME_CYCLES, Machine};
use i960::{cpu::Stop, Insn, MemRef, Operand};
use std::collections::HashMap;
use std::io::Write;
use std::sync::OnceLock;

/// Which end of every unknown range to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Mid,
    High,
}

/// What `--i960-timing` asks for.
#[derive(Clone, Debug)]
pub struct Config {
    pub level: Level,
    /// Log a line when the i960 reaches this address (and at each vblank).
    pub probe: Option<u32>,
    pub log: Option<std::path::PathBuf>,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Machines built from now on use this cost model.
pub fn set_default(c: Config) {
    let _ = CONFIG.set(c);
}

pub(crate) fn from_default() -> Option<Box<Timing>> {
    CONFIG.get().map(|c| Box::new(Timing::new(c)))
}

/// What `REMODEL_TIMING` changes in a profile, to vary one thing at a time:
/// `ram=A/B`, `rom=A/B`, `io=A/B` (wait states), `tgp=M` (million words a
/// second; 0: its results never make the i960 wait), `fifo=N` (words the TGP's
/// input holds before a store waits; 0: no limit), `cvt=swap`, `bit=N` (clocks
/// the frame bit at 0x98000C flips after the vblank interrupt; negative: before).
#[derive(Clone, Default, Debug)]
struct Vary {
    waits: [Option<(u64, u64)>; 3],
    tgp: Option<f64>,
    fifo: usize,
    swap: bool,
    bit: i64,
}

impl Vary {
    fn from_env() -> Self {
        let mut v = Self::default();
        for kv in std::env::var("REMODEL_TIMING").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
            let (k, x) = kv.split_once('=').expect("REMODEL_TIMING: key=value");
            let pair = || {
                let (a, b) = x.split_once('/').expect("REMODEL_TIMING: A/B");
                Some((a.parse().unwrap(), b.parse().unwrap()))
            };
            match k {
                "ram" => v.waits[0] = pair(),
                "rom" => v.waits[1] = pair(),
                "io" => v.waits[2] = pair(),
                "tgp" => v.tgp = Some(x.parse().unwrap()),
                "fifo" => v.fifo = x.parse().unwrap(),
                "bit" => v.bit = x.parse().unwrap(),
                "cvt" => v.swap = x == "swap",
                _ => panic!("REMODEL_TIMING: {k}?"),
            }
        }
        v
    }
}

/// Wait states of a bus access: before the first word, before each later one.
#[derive(Clone, Copy)]
struct Waits(u64, u64);

pub struct Timing {
    level: Level,
    probe: Option<u32>,
    log: Option<std::io::BufWriter<std::fs::File>>,
    /// The 512-byte direct-mapped instruction cache: 32 lines of 16 bytes.
    icache: [u32; 32],
    /// The cycle each register's pending load arrives.
    ready: [u64; 32],
    bus_free: u64,
    /// Completion times of the bus unit's last three requests.
    queue: [u64; 3],
    next_ip: u32,
    last_dst: Option<u8>,
    /// The last instruction set the condition code.
    next_cc_set: bool,
    tgp_acc: f64,
    /// Model 2A: the chip's words so far, and the cycle it would have run
    /// them by (the board model runs each call to its end at once).
    tgp_words: u64,
    tgp_busy: u64,
    decoded: HashMap<u32, (u32, Insn)>,
    frame: u64,
    frame_start: u64,
    insns: u64,
    idle: u64,
    fifo: u64,
    vary: Vary,
    /// When the TGP takes each word still in its input FIFO.
    input: std::collections::VecDeque<u64>,
    /// This frame's: waits on a full input FIFO, instructions outside the
    /// idle loop, conversions (to integer rounded, truncated, to real).
    full: u64,
    busy: u64,
    cvt: [u64; 3],
    /// Vblanks that came with the game outside its wait loop.
    pub overruns: u64,
}

impl Timing {
    pub(crate) fn new(c: &Config) -> Self {
        Self {
            level: c.level,
            probe: c.probe,
            log: c.log.as_ref().map(|p| std::io::BufWriter::new(std::fs::File::create(p).expect("timing log"))),
            icache: [u32::MAX; 32],
            ready: [0; 32],
            bus_free: 0,
            queue: [0; 3],
            next_ip: 0,
            last_dst: None,
            next_cc_set: false,
            tgp_acc: 0.0,
            tgp_words: 0,
            tgp_busy: 0,
            decoded: HashMap::new(),
            frame: 0,
            frame_start: 0,
            insns: 0,
            idle: 0,
            fifo: 0,
            vary: Vary::from_env(),
            input: Default::default(),
            full: 0,
            busy: 0,
            cvt: [0; 3],
            overruns: 0,
        }
    }

    fn pick(&self, low: u64, mid: u64, high: u64) -> u64 {
        match self.level {
            Level::Low => low,
            Level::Mid => mid,
            Level::High => high,
        }
    }

    /// The board's wait states by address. *Unknown*: chosen to bracket.
    fn waits(&self, addr: u32) -> Waits {
        let ram = matches!(addr, 0x0020_0000..=0x002f_ffff | 0x0050_0000..=0x005f_ffff);
        let rom = addr < 0x0020_0000 || matches!(addr, 0x0200_0000..=0x07ff_ffff);
        if let Some((a, b)) = self.vary.waits[if ram {
            0
        } else if rom {
            1
        } else {
            2
        }] {
            return Waits(a, b);
        }
        let (a, b) = if ram {
            [(0, 0), (1, 0), (2, 1)][self.level as usize]
        } else if rom {
            [(1, 1), (3, 2), (5, 4)][self.level as usize]
        } else {
            [(0, 0), (2, 2), (4, 4)][self.level as usize]
        };
        Waits(a, b)
    }

    /// TGP instruction words an i960 clock. *Unknown*: 25, 16 and 8 MHz.
    fn tgp_rate(&self) -> f64 {
        match self.vary.tgp {
            Some(0.0) => 1e9,
            Some(m) => m / 25.0,
            None => [1.0, 0.64, 0.32][self.level as usize],
        }
    }

    /// Clocks of a bus transaction: address, the words with their waits,
    /// recovery (Hardware Designer's Reference, chapter 3).
    fn transaction(&self, addr: u32, words: u64) -> u64 {
        let Waits(first, next) = self.waits(addr);
        2 + (1 + first) + (words - 1) * (1 + next)
    }

    /// Queue a bus transaction wanted at `at`; returns (the cycle the
    /// instruction stream may go on, the cycle the transaction ends).
    fn request(&mut self, at: u64, addr: u32, words: u64, extra: u64) -> (u64, u64) {
        // Three requests may be outstanding (appendix C, "Bus Control Logic").
        let go = at.max(self.queue[0]);
        let end = go.max(self.bus_free) + self.transaction(addr, words) + extra;
        self.bus_free = end;
        self.queue = [self.queue[1], self.queue[2], end];
        (go, end)
    }

    /// Fetch the instruction's cache lines; returns the stall.
    fn fetch(&mut self, t: u64, ip: u32, size: u32) -> u64 {
        let sequential = ip == self.next_ip;
        let mut stall = 0;
        for line in (ip >> 4)..=((ip + size - 1) >> 4) {
            let slot = (line & 31) as usize;
            if self.icache[slot] == line {
                continue;
            }
            self.icache[slot] = line;
            let (_, end) = self.request(t + stall, line << 4, 4, 0);
            let full = end - (t + stall);
            // A sequential line is prefetched while earlier instructions run;
            // a branch target's first word bypasses the cache.
            stall += if sequential {
                [0, full / 2, full][self.level as usize]
            } else {
                [2 + self.waits(ip).0, full, full][self.level as usize].min(full)
            };
        }
        stall
    }

    fn regs(op: Option<&Operand>, words: u32) -> impl Iterator<Item = usize> {
        let r = match op {
            Some(&Operand::Reg(r)) => Some(r as usize),
            _ => None,
        };
        r.into_iter().flat_map(move |r| (r..r + words as usize).map(|r| r & 31))
    }

    fn address_regs(m: &MemRef) -> [Option<u8>; 2] {
        match *m {
            MemRef::Abs(_) | MemRef::IpRel { .. } => [None, None],
            MemRef::Base { abase, .. } => [Some(abase), None],
            MemRef::Index { index, .. } => [Some(index), None],
            MemRef::BaseIndex { abase, index, .. } => [Some(abase), Some(index)],
        }
    }

    /// Extra clocks of an effective address (0 to 4, "usually under two").
    fn address_cost(&self, m: &MemRef) -> u64 {
        match *m {
            MemRef::Abs(_) | MemRef::Base { disp: 0, .. } => 0,
            MemRef::Base { .. } | MemRef::IpRel { .. } => self.pick(0, 0, 1),
            MemRef::Index { .. } => self.pick(1, 1, 2),
            MemRef::BaseIndex { .. } => self.pick(1, 2, 4),
        }
    }

    /// Clocks of an instruction that is not a load or a store.
    fn execute(&self, insn: &Insn, m: &Machine, taken: bool, cc_just_set: bool) -> u64 {
        let ops = &insn.operands;
        let bypass = matches!(ops.first(), Some(Operand::Lit(_)))
            || matches!(ops.get(1), Some(Operand::Lit(_)))
            || matches!(ops.get(1), Some(&Operand::Reg(r)) if Some(r) == self.last_dst);
        let alu = |base: u64| base + u64::from(!bypass && self.level != Level::Low);
        // Src1's significant bits set a multiply's time (table C-9).
        let mul = || {
            let v = match ops.first() {
                Some(&Operand::Reg(r)) => m.cpu.reg(r),
                Some(&Operand::Lit(v)) => v,
                _ => 0,
            };
            match 32 - (v as i32).unsigned_abs().leading_zeros() {
                0..=2 => 9,
                3..=4 => 10,
                5..=8 => 11,
                b => 11 + (u64::from(b) - 8) * 10 / 24,
            }
        };
        // Complex floating point varies "by 30-40%" (table C-13).
        let complex = |typical: u64| self.pick(typical * 2 / 3, typical, typical * 4 / 3);
        let n = match insn.mnemonic {
            "cvtir" if self.vary.swap => "cvtri",
            "cvtri" if self.vary.swap => "cvtir",
            n => n,
        };
        match n {
            "b" => self.pick(0, 1, 2),
            "be" | "bne" | "bl" | "ble" | "bg" | "bge" | "bo" | "bno" => {
                if taken {
                    self.pick(0, 1, if cc_just_set { 3 } else { 2 })
                } else {
                    self.pick(0, 1, if cc_just_set { 2 } else { 1 })
                }
            }
            "bbc" | "bbs" => self.pick(3, 4, if taken { 5 } else { 4 }),
            s if s.starts_with("cmpib") || s.starts_with("cmpob") => self.pick(3, 4, if taken { 5 } else { 4 }),
            "bx" => self.pick(0, 3, 6),
            "bal" | "balx" => self.pick(2, 4, 8),
            "call" | "callx" | "calls" => 9,
            "ret" => 7,
            s if s.starts_with("test") => self.pick(0, 2, 4),
            s if s.starts_with("fault") => self.pick(0, 1, 2),
            "and" | "nand" | "or" | "nor" | "xor" | "xnor" | "andnot" | "notand" | "notor" | "ornot" | "rotate"
            | "shlo" | "shro" | "addo" | "addi" | "subo" | "subi" | "cmpo" | "cmpi" => alu(1),
            "shli" | "shri" | "shrdi" | "notbit" | "setbit" | "clrbit" | "alterbit" | "chkbit" | "cmpinco"
            | "cmpdeco" | "cmpinci" | "cmpdeci" => alu(2),
            "not" | "mov" | "lda" => 1,
            "movl" => 2,
            "movt" => 3,
            "movq" => 4,
            "addc" | "subc" | "concmpo" | "concmpi" => 1 + u64::from(cc_just_set),
            "extract" => 7,
            "modify" => 8,
            "scanbit" | "spanbit" | "scanbyte" => self.pick(8, 11, 14),
            "mulo" | "muli" => mul(),
            "divo" | "divi" | "remo" | "remi" | "modi" => 37,
            "emul" => self.pick(24, 30, 37),
            "ediv" => self.pick(37, 40, 40),
            "daddc" | "dsubc" => 8,
            "dmovt" => 7,
            "movr" => 5,
            "movrl" => self.pick(5, 6, 7),
            "movre" => self.pick(7, 7, 8),
            "addr" | "subr" => self.pick(9, 10, 17),
            "addrl" | "subrl" => self.pick(12, 13, 20),
            "mulr" => self.pick(11, 20, 22),
            "mulrl" => self.pick(14, 36, 43),
            "divr" => 35,
            "divrl" => 77,
            "cmpr" | "cmpor" => 10,
            "cmprl" | "cmporl" => 12,
            "cvtir" => self.pick(25, 29, 33),
            "cvtilr" => self.pick(26, 30, 35),
            "cvtri" | "cvtzri" => self.pick(41, 43, 45),
            "cvtril" | "cvtzril" => self.pick(42, 44, 46),
            "roundr" | "roundrl" => self.pick(56, 62, 70),
            "scaler" => 28,
            "scalerl" => 30,
            "logbnr" | "logbnrl" => self.pick(32, 36, 43),
            "sqrtr" | "sqrtrl" => complex(104),
            "expr" => complex(300),
            "exprl" => complex(334),
            "logepr" => complex(400),
            "logeprl" => complex(420),
            "logr" | "logrl" => complex(438),
            "remr" | "remrl" => self.pick(67, 100, 200),
            "atanr" => complex(267),
            "atanrl" => complex(350),
            "sinr" | "sinrl" | "cosr" => complex(406),
            "cosrl" => complex(441),
            "tanr" => complex(293),
            "tanrl" => complex(323),
            // Not in the tables (mode registers, atomics, IAC): *unknown*.
            _ => self.pick(5, 10, 20),
        }
    }

    /// Add the 2A chip's words since the last look to its backlog.
    fn tgp_catch_up(&mut self, m: &Machine, at: u64) {
        let Some(chip) = &m.bus.tgp2a else { return };
        let words = chip.words_run();
        let new = words.saturating_sub(self.tgp_words);
        self.tgp_words = words;
        if new != 0 {
            self.tgp_busy = self.tgp_busy.max(at) + (new as f64 / self.tgp_rate()) as u64;
        }
    }

    /// Run one instruction and charge it.
    pub(crate) fn step(&mut self, m: &mut Machine) -> Result<(), Stop> {
        let (entry, nested) = (m.cpu.ip, m.cpu.pc & 0x2000 != 0);
        m.bus.frame_bit_lag = self.vary.bit;
        m.cpu.take_interrupts(&mut m.bus);
        let ip = m.cpu.ip;
        let t0 = m.bus.now;
        let mut t = t0;
        if ip != entry {
            t += u64::from(i960::cost::interrupt_entry(nested));
        }
        let word = m.bus.peek(ip, 4).unwrap_or(0);
        let insn = match self.decoded.get(&ip) {
            Some((w, i)) if *w == word => i.clone(),
            _ => {
                let i = m.cpu.decode_at(&m.bus);
                self.decoded.insert(ip, (word, i.clone()));
                i
            }
        };
        if self.probe == Some(ip) {
            self.report(m, "probe");
        }
        let cc_just_set = self.next_cc_set;
        self.next_cc_set = insn.mnemonic.starts_with("cmp") || insn.mnemonic.starts_with("concmp");
        t += self.fetch(t, ip, insn.size);

        let n = insn.mnemonic;
        if n == "ret" && m.cpu.reg(0) & 7 == 7 {
            t += u64::from(i960::cost::INTERRUPT_RETURN);
        }
        let load = n.starts_with("ld") && n != "lda";
        let store = n.starts_with("st");
        let words = match n {
            "ldl" | "stl" | "movl" => 2,
            "ldt" | "stt" | "movt" => 3,
            "ldq" | "stq" | "movq" => 4,
            "addrl" | "subrl" | "mulrl" | "divrl" | "cmprl" | "cmporl" => 2,
            _ => 1,
        };
        let mem = insn.operands.iter().find_map(|o| match o {
            Operand::Mem(m) => Some(*m),
            _ => None,
        });
        // Registers it reads or overwrites wait for the loads that fill them
        // (the register scoreboard).
        for (k, op) in insn.operands.iter().enumerate() {
            let w = if load && k == 0 { 1 } else { words };
            for r in Self::regs(Some(op), w) {
                t = t.max(self.ready[r]);
            }
        }
        if let Some(mem) = &mem {
            for r in Self::address_regs(mem).into_iter().flatten() {
                t = t.max(self.ready[usize::from(r)]);
            }
        }
        let locals = m.cpu.locals.sets().len();
        let ea = mem.map(|x| m.cpu.effective_address(&x));
        let tgp_before = m.bus.tgp.steps;

        let (_, flow) = m.cpu.step_insn(&mut m.bus)?;
        let taken = m.cpu.ip != ip.wrapping_add(insn.size);
        m.coverage.insert(ip);
        if matches!(flow, i960::Flow::IndirectJump | i960::Flow::IndirectCall | i960::Flow::IndirectLink) {
            m.indirect.insert((ip, m.cpu.ip));
        }

        match (load, store, ea) {
            (true, _, Some(ea)) => {
                t += 1 + mem.map_or(0, |x| self.address_cost(&x));
                // The FIFO read holds READY until the TGP has a result.
                let wait = if !matches!(ea, 0x0088_4000..=0x0088_7fff) {
                    0
                } else if m.bus.tgp2a.is_some() {
                    self.tgp_catch_up(m, t);
                    self.tgp_busy.saturating_sub(t)
                } else {
                    ((m.bus.tgp.steps - tgp_before) as f64 / self.tgp_rate()) as u64
                };
                self.fifo += wait;
                let (go, end) = self.request(t, ea, words.into(), wait);
                t = go;
                for r in Self::regs(insn.operands.get(1), words) {
                    self.ready[r] = end;
                }
            }
            (_, true, Some(ea)) => {
                t += self.pick(2, 2, 3) + mem.map_or(0, |x| self.address_cost(&x));
                let tgp = matches!(ea, 0x0088_0000..=0x0088_7fff) && m.bus.tgp2a.is_some() && self.vary.fifo > 0;
                if tgp {
                    while self.input.front().is_some_and(|&f| f <= t) {
                        self.input.pop_front();
                    }
                    if self.input.len() >= self.vary.fifo {
                        let free = self.input[self.input.len() - self.vary.fifo];
                        self.full += free - t;
                        t = free;
                    }
                }
                let (go, end) = self.request(t, ea, words.into(), 0);
                t = go;
                if tgp {
                    // The chip takes the word once done with those before it.
                    self.input.push_back(self.tgp_busy.max(end));
                }
            }
            _ => {
                t += self.execute(&insn, m, taken, cc_just_set) + mem.map_or(0, |x| self.address_cost(&x));
                // A call with all the register sets full writes the oldest
                // out; a return to a set that was written reads it back
                // (appendix C, "Call/Return Instructions": four quad-words).
                let spill = (matches!(n, "call" | "callx" | "calls") && locals == i960::cpu::CACHED_SETS)
                    || (n == "ret" && locals == 0);
                if spill {
                    let fp = m.cpu.reg(31);
                    for q in 0..4 {
                        t = self.request(t, fp + q * 16, 4, 0).1;
                    }
                }
            }
        }
        self.tgp_catch_up(m, t);
        self.last_dst = match insn.operands.last() {
            Some(&Operand::Reg(r)) if !store => Some(r),
            _ => None,
        };
        self.next_ip = ip.wrapping_add(insn.size);

        let cycles = t - t0;
        self.insns += 1;
        if m.idle_loop_at(ip) {
            self.idle += cycles;
        } else {
            self.busy += 1;
        }
        match n {
            "cvtri" | "cvtril" => self.cvt[0] += 1,
            "cvtzri" | "cvtzril" => self.cvt[1] += 1,
            "cvtir" | "cvtilr" => self.cvt[2] += 1,
            _ => {}
        }
        self.tgp_acc += cycles as f64 * self.tgp_rate();
        let words = self.tgp_acc as u64;
        self.tgp_acc -= words as f64;
        m.bus.timed = Some(words);
        if m.bus.retire_insn(&mut m.cpu, cycles as u32) {
            if !m.idle_loop_at(m.cpu.ip) {
                self.overruns += 1;
                self.report(m, "overrun");
            }
            self.report(m, "vblank");
            m.frames = m.bus.frames;
            m.frame_profile.clear();
            (self.frame, self.frame_start) = (m.frames, m.bus.now);
            (self.insns, self.idle, self.fifo) = (0, 0, 0);
            (self.full, self.busy, self.cvt) = (0, 0, [0; 3]);
        }
        Ok(())
    }

    fn report(&mut self, m: &mut Machine, what: &str) {
        let now = m.bus.now;
        let (start, frame, insns, idle, fifo, ip) =
            (self.frame_start, self.frame, self.insns, self.idle, self.fifo, m.cpu.ip);
        let timer = m.bus.timer_elapsed(2);
        let (full, busy, [ri, zri, ir]) = (self.full, self.busy, self.cvt);
        let count = m.bus.peek(0x20_2000, 4).unwrap_or(0) as i32;
        if let Some(f) = &mut self.log {
            let cycles = now - start;
            let _ = writeln!(
                f,
                "{what} frame {frame} cycles {cycles} of {FRAME_CYCLES} insns {insns} idle {idle} fifo {fifo} timer2 {timer} count {count} ip {ip:x} busy {busy} full {full} cvtri {ri} cvtzri {zri} cvtir {ir}"
            );
        }
    }
}
