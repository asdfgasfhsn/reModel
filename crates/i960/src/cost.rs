//! PROTOTYPE (docs/hw/i960-timing-design.md): fixed clocks an instruction,
//! and the instruction cache's misses. The one definition the interpreter
//! and the JIT share. The clocks are the 80960KB manual's (docs/hw/
//! i960-timing.md), the slow end of each range.

use crate::{Insn, MemRef, Operand};

/// The instruction cache: 32 lines of 16 bytes, direct-mapped.
pub const LINES: usize = 32;

/// What a board's memory adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Costs {
    /// Clocks of a line's fill, from the program ROM and from RAM.
    pub rom_miss: u32,
    pub ram_miss: u32,
    /// Clocks a load adds, whatever it reads.
    pub load: u32,
}

impl Costs {
    /// Clocks to fill cache line `line` (address / 16).
    #[inline]
    pub fn miss(&self, line: u32) -> u32 {
        if line < 0x20_0000 >> 4 {
            self.rom_miss
        } else {
            self.ram_miss
        }
    }

    /// Clocks of `i` but for cache misses and the I/O's waits: at least 1,
    /// and the same for every instruction with the same first word.
    pub fn insn(&self, i: &Insn) -> u32 {
        let n = i.mnemonic;
        let address = i.operands.iter().find_map(|o| match o {
            Operand::Mem(m) => Some(match *m {
                MemRef::Abs(_) | MemRef::Base { disp: 0, .. } => 0,
                MemRef::Base { .. } | MemRef::IpRel { .. } => 1,
                MemRef::Index { .. } => 2,
                MemRef::BaseIndex { .. } => 4,
            }),
            _ => None,
        });
        // (A displacement of 0 is in the second word: count it as any.)
        let address = match (i.size, address) {
            (8, Some(0)) if !i.operands.iter().any(|o| matches!(o, Operand::Mem(MemRef::Abs(_)))) => 1,
            (_, a) => a.unwrap_or(0),
        };
        let words = match n {
            "ldl" | "stl" => 2,
            "ldt" | "stt" => 3,
            "ldq" | "stq" => 4,
            _ => 1,
        };
        if n.starts_with("ld") && n != "lda" {
            return 1 + address + self.load + words - 1;
        }
        if n.starts_with("st") {
            return 3 + address + words - 1;
        }
        let literal = i.operands.iter().take(2).any(|o| matches!(o, Operand::Lit(_)));
        let alu = |base: u32| base + u32::from(!literal);
        address
            + match n {
                "b" => 2,
                "be" | "bne" | "bl" | "ble" | "bg" | "bge" | "bo" | "bno" => 2,
                "bbc" | "bbs" => 5,
                s if s.starts_with("cmpib") || s.starts_with("cmpob") => 5,
                "bx" => 6,
                "bal" | "balx" => 8,
                "call" | "callx" | "calls" => 9,
                "ret" => 7,
                s if s.starts_with("test") => 4,
                s if s.starts_with("fault") => 2,
                "and" | "nand" | "or" | "nor" | "xor" | "xnor" | "andnot" | "notand" | "notor" | "ornot" | "rotate"
                | "shlo" | "shro" | "addo" | "addi" | "subo" | "subi" | "cmpo" | "cmpi" => alu(1),
                "shli" | "shri" | "shrdi" | "notbit" | "setbit" | "clrbit" | "alterbit" | "chkbit" | "cmpinco"
                | "cmpdeco" | "cmpinci" | "cmpdeci" => alu(2),
                "not" | "mov" | "lda" | "addc" | "subc" | "concmpo" | "concmpi" => 1,
                "movl" => 2,
                "movt" => 3,
                "movq" => 4,
                "extract" => 7,
                "modify" | "daddc" | "dsubc" => 8,
                "scanbit" | "spanbit" | "scanbyte" => 14,
                "mulo" | "muli" => 14,
                "divo" | "divi" | "remo" | "remi" | "modi" | "emul" => 37,
                "ediv" => 40,
                "dmovt" | "movrl" => 7,
                "movr" => 5,
                "movre" => 8,
                "addr" | "subr" => 17,
                "addrl" | "subrl" => 20,
                "mulr" => 22,
                "mulrl" => 43,
                "divr" => 35,
                "divrl" => 77,
                "cmpr" | "cmpor" => 10,
                "cmprl" | "cmporl" => 12,
                "cvtir" => 33,
                "cvtilr" => 35,
                "cvtri" | "cvtzri" => 45,
                "cvtril" | "cvtzril" => 46,
                "roundr" | "roundrl" => 70,
                "scaler" => 28,
                "scalerl" => 30,
                "logbnr" | "logbnrl" => 43,
                "sqrtr" | "sqrtrl" => 138,
                "expr" => 400,
                "exprl" => 445,
                "logepr" => 533,
                "logeprl" => 560,
                "logr" | "logrl" => 584,
                "remr" | "remrl" => 200,
                "atanr" => 356,
                "atanrl" => 466,
                "sinr" | "sinrl" | "cosr" => 541,
                "cosrl" => 588,
                "tanr" => 390,
                "tanrl" => 430,
                _ => 20,
            }
    }
}

/// What the interpreter keeps: the costs of the first words seen lately.
#[derive(Clone)]
pub struct Meter {
    pub costs: Costs,
    seen: Box<[(u32, u32); 4096]>,
}

impl Meter {
    pub fn new(costs: Costs) -> Self {
        Meter { costs, seen: Box::new([(0, 0); 4096]) }
    }

    /// Clocks of `i` with the cache's `tags`, which it updates.
    #[inline]
    pub fn charge(&mut self, i: &Insn, tags: &mut [u32; LINES]) -> u32 {
        let slot = &mut self.seen[(i.word.wrapping_mul(0x9e37_79b1) >> 20) as usize];
        if slot.0 != i.word || slot.1 == 0 {
            *slot = (i.word, self.costs.insn(i));
        }
        let mut t = slot.1;
        for line in (i.addr >> 4)..=((i.addr + i.size - 1) >> 4) {
            let tag = &mut tags[line as usize % LINES];
            if *tag != line {
                *tag = line;
                t += self.costs.miss(line);
            }
        }
        t
    }
}
