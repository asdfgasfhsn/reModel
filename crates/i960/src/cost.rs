//! What an instruction costs in i960 clocks (docs/hw/i960-timing-design.md):
//! a fixed number, and the instruction cache's misses. The one definition
//! the interpreter, the JIT and recompiled code share. The clocks are the
//! 80960KB manual's (docs/hw/i960-timing.md), the slow end of each range.

use crate::{decode, Insn, MemRef, Operand};

/// The instruction cache: 32 lines of 16 bytes, direct-mapped.
pub const LINES: usize = 32;

/// How a board's i960 is charged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Costs {
    /// Not 0: every instruction takes this many clocks and nothing else
    /// counts (a board whose timing hasn't been worked out).
    pub flat: u32,
    /// Clocks of a line's fill, from the program ROM and from RAM.
    pub rom_miss: u32,
    pub ram_miss: u32,
    /// Clocks a load adds, whatever it reads.
    pub load: u32,
}

impl Costs {
    /// Three clocks an instruction.
    pub const FLAT: Costs = Costs { flat: 3, rom_miss: 0, ram_miss: 0, load: 0 };

    /// What recompiled code made with these costs is told apart by, beside
    /// its program's hash (0 for [`Costs::FLAT`]): a hash of what every kind
    /// of instruction costs, so a changed table changes it by itself.
    pub fn key(&self) -> u64 {
        if *self == Costs::FLAT {
            return 0;
        }
        self.key_with(|i| self.insn(i))
    }

    fn key_with(&self, clocks: impl Fn(&Insn) -> u32) -> u64 {
        let own = [self.flat, self.rom_miss, self.ram_miss, self.load];
        let kinds = kinds().map(|i| clocks(&i));
        own.into_iter()
            .chain(kinds)
            .fold(0xcbf2_9ce4_8422_2325, |h, v| (h ^ u64::from(v)).wrapping_mul(0x100_0000_01b3))
    }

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
        if self.flat != 0 {
            return self.flat;
        }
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

/// One of every kind of instruction that can cost its own: every opcode, with
/// registers and with literals, and with every way to give an address.
fn kinds() -> impl Iterator<Item = Insn> {
    (0..0x100u32).flat_map(|op| {
        let forms: Vec<u32> = match op {
            // The rest of the opcode, and the first two operands' literal bits.
            0x58..=0x7f => (0..64).map(|k| (k & 15) << 7 | (k >> 4) << 11).collect(),
            // The addressing mode, and an offset of 0 and another.
            0x80..=0xcf => (0..32).map(|k| (k & 15) << 10 | (k >> 4) << 3).collect(),
            _ => vec![0, 1 << 13],
        };
        forms.into_iter().map(move |f| decode(0x1000, |a| Some(if a == 0x1000 { op << 24 | f } else { 0x10 })))
    })
}

/// Clocks from an interrupt to its handler's first instruction: Intel,
/// *32-Bit Embedded Controller Handbook* (1989), 80960KB Hardware Reference,
/// 3.9.9, table 5 (base interrupt latency 85, broken down in table 6), and
/// table 7: 14 more if the process is in the "interrupted" state already. The
/// chip resets into that state, and vf2 and vcop2 never leave it.
pub fn interrupt_entry(interrupted: bool) -> u32 {
    if interrupted {
        85 + 14
    } else {
        85
    }
}

/// What returning from an interrupt takes beyond a plain `ret`'s 7 clocks: 78
/// in all (table 5, "Return").
pub const INTERRUPT_RETURN: u32 = 78 - 7;

/// The cache lines instruction `i` is in.
pub fn lines(i: &Insn) -> std::ops::RangeInclusive<u32> {
    (i.addr >> 4)..=((i.addr + i.size - 1) >> 4)
}

/// What the interpreter keeps: the costs of the first words seen lately.
pub(crate) struct Meter {
    costs: Costs,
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
        for line in lines(i) {
            t += touch(tags, line, self.costs.miss(line));
        }
        t
    }
}

/// Fetch from cache line `line`: `miss` clocks if `tags` has another in its
/// place, which it replaces.
#[inline(always)]
pub fn touch(tags: &mut [u32; LINES], line: u32, miss: u32) -> u32 {
    let tag = &mut tags[line as usize % LINES];
    if *tag == line {
        0
    } else {
        *tag = line;
        miss
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode;

    const BOARD: Costs = Costs { flat: 0, rom_miss: 23, ram_miss: 11, load: 7 };

    fn insn(at: u32, words: [u32; 2]) -> Insn {
        decode(at, |a| words.get((a - at) as usize / 4).copied())
    }

    #[test]
    fn instructions_take_their_own_clocks() {
        for (words, name, clocks) in [
            ([0x5c80_0e01, 0], "mov", 1),
            ([0x0a00_0000, 0], "ret", 7),
            ([0x0900_0010, 0], "call", 9),
            // An absolute load of a word, and of four.
            ([0x90a0_3000, 0x51_0914], "ld", 8),
            ([0xb0a0_3000, 0x51_0910], "ldq", 11),
        ] {
            let i = insn(0x1000, words);
            assert_eq!((i.mnemonic, BOARD.insn(&i)), (name, clocks));
            assert_eq!(Costs::FLAT.insn(&i), 3);
        }
    }

    /// Any one instruction's cost changed alone gives another key, so code
    /// recompiled with the old one isn't taken.
    #[test]
    fn the_key_covers_every_instruction() {
        let names: std::collections::BTreeSet<_> = kinds().map(|i| i.mnemonic).collect();
        for n in ["b", "call", "callx", "calls", "ret", "bbc", "lda", "ldq", "stob", "mulo", "ediv", "logeprl", "tanrl"]
        {
            assert!(names.contains(n), "{n}");
        }
        assert_eq!(Costs::FLAT.key(), 0);
        let key = BOARD.key();
        for n in names {
            let other = BOARD.key_with(|i| BOARD.insn(i) + u32::from(i.mnemonic == n));
            assert_ne!(other, key, "{n}");
        }
        // And what an address, a literal and each number of the board adds.
        let has = |i: &Insn, f: fn(&Operand) -> bool| u32::from(i.operands.iter().any(f));
        for f in [
            (|o| matches!(o, Operand::Lit(_))) as fn(&Operand) -> bool,
            |o| matches!(o, Operand::Mem(MemRef::Base { disp: 0, .. })),
            |o| matches!(o, Operand::Mem(MemRef::Base { disp: 1.., .. })),
            |o| matches!(o, Operand::Mem(MemRef::IpRel { .. })),
            |o| matches!(o, Operand::Mem(MemRef::Index { .. })),
            |o| matches!(o, Operand::Mem(MemRef::BaseIndex { .. })),
        ] {
            assert_ne!(BOARD.key_with(|i| BOARD.insn(i) + has(i, f)), key);
        }
        for c in [Costs { rom_miss: 24, ..BOARD }, Costs { ram_miss: 12, ..BOARD }, Costs { load: 8, ..BOARD }] {
            assert_ne!(c.key(), key);
        }
    }

    #[test]
    fn a_line_is_fetched_once_until_another_takes_its_place() {
        let mut m = Meter::new(BOARD);
        let mut tags = [u32::MAX; LINES];
        let mut at = |a| m.charge(&insn(a, [0x5c80_0e01, 0]), &mut tags);
        assert_eq!([at(0x1000), at(0x1004), at(0x100c), at(0x1010)], [24, 1, 1, 24]);
        // 512 bytes on is the same slot; RAM's lines come faster.
        assert_eq!([at(0x1200), at(0x1000), at(0x50_1000), at(0x50_1000)], [24, 24, 12, 1]);
    }

    #[test]
    fn an_instruction_over_two_lines_fetches_both() {
        let mut m = Meter::new(BOARD);
        let mut tags = [u32::MAX; LINES];
        let i = insn(0x100c, [0x90a0_3000, 0x51_0914]);
        assert_eq!(i.size, 8);
        assert_eq!([m.charge(&i, &mut tags), m.charge(&i, &mut tags)], [8 + 46, 8]);
    }
}
