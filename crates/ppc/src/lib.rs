//! PowerPC 603e instruction decoder and disassembler (32-bit PowerPC, big
//! endian), with the reference interpreter in [`cpu`].
//!
//! From the public manuals (docs/hw/ppc603e.md lists them): the instruction
//! set of "PowerPC Microprocessor Family: The Programming Environments for
//! 32-Bit Microprocessors" as the MPC603e implements it, plus the 603e's own
//! `tlbld` and `tlbli`. Not in the 603e, so [`Op::Invalid`] here: the 64-bit
//! instructions, `fsqrt`, `fsqrts`, `tlbia` and AltiVec.
//!
//! Every instruction is one 32-bit word. Bits are numbered as IBM does, 0
//! the most significant:
//!   opcode[0:5], then by form
//!   D     rD/rS[6:10] rA[11:15] d/SIMM/UIMM[16:31]
//!   X/XO  rD/rS[6:10] rA[11:15] rB[16:20] OE[21] xo[21:30 or 22:30] Rc[31]
//!   I     LI[6:29] AA[30] LK[31]
//!   B     BO[6:10] BI[11:15] BD[16:29] AA[30] LK[31]
//!   M     rS[6:10] rA[11:15] SH/rB[16:20] MB[21:25] ME[26:30] Rc[31]
//!   A     frD[6:10] frA[11:15] frB[16:20] frC[21:25] xo[26:30] Rc[31]
//!
//! Reserved bits are not checked: a word decodes by its opcode fields alone.

pub mod cpu;
pub mod fp;
pub mod lower;

use std::fmt;

macro_rules! ops {
    ($($v:ident $n:literal),* $(,)?) => {
        /// An instruction, without its operands (those stay in the word:
        /// [`field`]). The record, overflow, link and absolute bits are
        /// operands too.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Op {
            /// Not a 603e instruction.
            Invalid,
            $($v),*
        }

        impl Op {
            /// Every instruction, [`Op::Invalid`] aside.
            pub const ALL: &'static [Op] = &[$(Op::$v),*];

            /// The base mnemonic, without the `o`, `.`, `l` and `a` suffixes.
            pub fn name(self) -> &'static str {
                match self {
                    Op::Invalid => ".long",
                    $(Op::$v => $n),*
                }
            }
        }
    };
}

ops! {
    // Integer arithmetic.
    Addi "addi", Addis "addis", Addic "addic", AddicRc "addic.", Subfic "subfic", Mulli "mulli",
    Add "add", Addc "addc", Adde "adde", Addme "addme", Addze "addze",
    Subf "subf", Subfc "subfc", Subfe "subfe", Subfme "subfme", Subfze "subfze", Neg "neg",
    Mullw "mullw", Mulhw "mulhw", Mulhwu "mulhwu", Divw "divw", Divwu "divwu",
    // Compares.
    Cmp "cmp", Cmpl "cmpl", Cmpi "cmpi", Cmpli "cmpli",
    // Logic.
    And "and", Andc "andc", Or "or", Orc "orc", Xor "xor", Nand "nand", Nor "nor", Eqv "eqv",
    Andi "andi.", Andis "andis.", Ori "ori", Oris "oris", Xori "xori", Xoris "xoris",
    Extsb "extsb", Extsh "extsh", Cntlzw "cntlzw",
    // Shifts and rotates.
    Slw "slw", Srw "srw", Sraw "sraw", Srawi "srawi",
    Rlwimi "rlwimi", Rlwinm "rlwinm", Rlwnm "rlwnm",
    // Flow control.
    B "b", Bc "bc", Bclr "bclr", Bcctr "bcctr", Sc "sc", Rfi "rfi", Tw "tw", Twi "twi",
    // Condition register.
    Crand "crand", Crandc "crandc", Creqv "creqv", Crnand "crnand", Crnor "crnor",
    Cror "cror", Crorc "crorc", Crxor "crxor",
    Mcrf "mcrf", Mcrxr "mcrxr", Mfcr "mfcr", Mtcrf "mtcrf",
    // Integer loads and stores.
    Lbz "lbz", Lbzu "lbzu", Lbzx "lbzx", Lbzux "lbzux",
    Lhz "lhz", Lhzu "lhzu", Lhzx "lhzx", Lhzux "lhzux",
    Lha "lha", Lhau "lhau", Lhax "lhax", Lhaux "lhaux",
    Lwz "lwz", Lwzu "lwzu", Lwzx "lwzx", Lwzux "lwzux",
    Stb "stb", Stbu "stbu", Stbx "stbx", Stbux "stbux",
    Sth "sth", Sthu "sthu", Sthx "sthx", Sthux "sthux",
    Stw "stw", Stwu "stwu", Stwx "stwx", Stwux "stwux",
    Lhbrx "lhbrx", Lwbrx "lwbrx", Sthbrx "sthbrx", Stwbrx "stwbrx",
    Lmw "lmw", Stmw "stmw", Lswi "lswi", Lswx "lswx", Stswi "stswi", Stswx "stswx",
    Lwarx "lwarx", Stwcx "stwcx.",
    // Floating-point loads and stores.
    Lfs "lfs", Lfsu "lfsu", Lfsx "lfsx", Lfsux "lfsux",
    Lfd "lfd", Lfdu "lfdu", Lfdx "lfdx", Lfdux "lfdux",
    Stfs "stfs", Stfsu "stfsu", Stfsx "stfsx", Stfsux "stfsux",
    Stfd "stfd", Stfdu "stfdu", Stfdx "stfdx", Stfdux "stfdux", Stfiwx "stfiwx",
    // Floating point.
    Fadd "fadd", Fadds "fadds", Fsub "fsub", Fsubs "fsubs",
    Fmul "fmul", Fmuls "fmuls", Fdiv "fdiv", Fdivs "fdivs",
    Fmadd "fmadd", Fmadds "fmadds", Fmsub "fmsub", Fmsubs "fmsubs",
    Fnmadd "fnmadd", Fnmadds "fnmadds", Fnmsub "fnmsub", Fnmsubs "fnmsubs",
    Fsel "fsel", Fres "fres", Frsqrte "frsqrte",
    Fabs "fabs", Fnabs "fnabs", Fneg "fneg", Fmr "fmr",
    Frsp "frsp", Fctiw "fctiw", Fctiwz "fctiwz", Fcmpu "fcmpu", Fcmpo "fcmpo",
    Mffs "mffs", Mtfsf "mtfsf", Mtfsfi "mtfsfi", Mtfsb0 "mtfsb0", Mtfsb1 "mtfsb1", Mcrfs "mcrfs",
    // Processor control.
    Mfmsr "mfmsr", Mtmsr "mtmsr", Mfspr "mfspr", Mtspr "mtspr", Mftb "mftb",
    Mfsr "mfsr", Mtsr "mtsr", Mfsrin "mfsrin", Mtsrin "mtsrin",
    Tlbie "tlbie", Tlbsync "tlbsync", Tlbld "tlbld", Tlbli "tlbli",
    // Caches and synchronisation.
    Dcbf "dcbf", Dcbi "dcbi", Dcbst "dcbst", Dcbt "dcbt", Dcbtst "dcbtst", Dcbz "dcbz",
    Icbi "icbi", Sync "sync", Isync "isync", Eieio "eieio",
    // External control.
    Eciwx "eciwx", Ecowx "ecowx",
}

/// The fields of an instruction word.
pub mod field {
    /// rD, rS, frD, frS, BO, TO or crbD: bits 6-10.
    #[inline(always)]
    pub fn d(w: u32) -> usize {
        (w >> 21) as usize & 31
    }
    /// rA, frA, BI or crbA: bits 11-15.
    #[inline(always)]
    pub fn a(w: u32) -> usize {
        (w >> 16) as usize & 31
    }
    /// rB, frB, SH, NB or crbB: bits 16-20.
    #[inline(always)]
    pub fn b(w: u32) -> usize {
        (w >> 11) as usize & 31
    }
    /// frC or MB: bits 21-25.
    #[inline(always)]
    pub fn c(w: u32) -> usize {
        (w >> 6) as usize & 31
    }
    /// ME: bits 26-30.
    #[inline(always)]
    pub fn me(w: u32) -> u32 {
        (w >> 1) & 31
    }
    /// The 16-bit immediate, sign-extended.
    #[inline(always)]
    pub fn simm(w: u32) -> u32 {
        w as u16 as i16 as u32
    }
    /// The 16-bit immediate, zero-extended.
    #[inline(always)]
    pub fn uimm(w: u32) -> u32 {
        w & 0xffff
    }
    /// Rc, or LK in a branch: bit 31.
    #[inline(always)]
    pub fn rc(w: u32) -> bool {
        w & 1 != 0
    }
    /// OE: bit 21.
    #[inline(always)]
    pub fn oe(w: u32) -> bool {
        w & 0x400 != 0
    }
    /// AA: bit 30.
    #[inline(always)]
    pub fn aa(w: u32) -> bool {
        w & 2 != 0
    }
    /// crfD: bits 6-8.
    #[inline(always)]
    pub fn crfd(w: u32) -> u32 {
        (w >> 23) & 7
    }
    /// crfS: bits 11-13.
    #[inline(always)]
    pub fn crfs(w: u32) -> u32 {
        (w >> 18) & 7
    }
    /// The SPR or TBR number of `mfspr`, `mtspr` and `mftb` (its two halves
    /// are swapped in the word).
    #[inline(always)]
    pub fn spr(w: u32) -> u32 {
        ((w >> 16) & 0x1f) | ((w >> 6) & 0x3e0)
    }
    /// A branch's displacement: LI of `b`, sign-extended.
    #[inline(always)]
    pub fn li(w: u32) -> u32 {
        (((w & 0x03ff_fffc) << 6) as i32 >> 6) as u32
    }
    /// A branch's displacement: BD of `bc`, sign-extended.
    #[inline(always)]
    pub fn bd(w: u32) -> u32 {
        (w & 0xfffc) as u16 as i16 as u32
    }
    /// The 32-bit mask of a rotate: ones from bit `mb` to bit `me` (IBM
    /// numbering), wrapping round when `mb > me`.
    #[inline(always)]
    pub fn mask(mb: u32, me: u32) -> u32 {
        let from = 0xffff_ffffu32 >> mb;
        let to = 0xffff_ffffu32 << (31 - me);
        if mb <= me {
            from & to
        } else {
            from | to
        }
    }
}

/// Decode an instruction word.
pub fn decode_op(w: u32) -> Op {
    use Op::*;
    match w >> 26 {
        3 => Twi,
        7 => Mulli,
        8 => Subfic,
        10 => Cmpli,
        11 => Cmpi,
        12 => Addic,
        13 => AddicRc,
        14 => Addi,
        15 => Addis,
        16 => Bc,
        17 => Sc,
        18 => B,
        19 => match (w >> 1) & 0x3ff {
            0 => Mcrf,
            16 => Bclr,
            33 => Crnor,
            50 => Rfi,
            129 => Crandc,
            150 => Isync,
            193 => Crxor,
            225 => Crnand,
            257 => Crand,
            289 => Creqv,
            417 => Crorc,
            449 => Cror,
            528 => Bcctr,
            _ => Invalid,
        },
        20 => Rlwimi,
        21 => Rlwinm,
        23 => Rlwnm,
        24 => Ori,
        25 => Oris,
        26 => Xori,
        27 => Xoris,
        28 => Andi,
        29 => Andis,
        31 => decode_31((w >> 1) & 0x3ff),
        32 => Lwz,
        33 => Lwzu,
        34 => Lbz,
        35 => Lbzu,
        36 => Stw,
        37 => Stwu,
        38 => Stb,
        39 => Stbu,
        40 => Lhz,
        41 => Lhzu,
        42 => Lha,
        43 => Lhau,
        44 => Sth,
        45 => Sthu,
        46 => Lmw,
        47 => Stmw,
        48 => Lfs,
        49 => Lfsu,
        50 => Lfd,
        51 => Lfdu,
        52 => Stfs,
        53 => Stfsu,
        54 => Stfd,
        55 => Stfdu,
        59 => match (w >> 1) & 0x1f {
            18 => Fdivs,
            20 => Fsubs,
            21 => Fadds,
            24 => Fres,
            25 => Fmuls,
            28 => Fmsubs,
            29 => Fmadds,
            30 => Fnmsubs,
            31 => Fnmadds,
            _ => Invalid,
        },
        // The A-form instructions have bit 26 set and a 5-bit extended
        // opcode; no X-form one here has.
        63 if w & 0x20 != 0 => match (w >> 1) & 0x1f {
            18 => Fdiv,
            20 => Fsub,
            21 => Fadd,
            23 => Fsel,
            25 => Fmul,
            26 => Frsqrte,
            28 => Fmsub,
            29 => Fmadd,
            30 => Fnmsub,
            31 => Fnmadd,
            _ => Invalid,
        },
        63 => match (w >> 1) & 0x3ff {
            0 => Fcmpu,
            12 => Frsp,
            14 => Fctiw,
            15 => Fctiwz,
            32 => Fcmpo,
            38 => Mtfsb1,
            40 => Fneg,
            64 => Mcrfs,
            70 => Mtfsb0,
            72 => Fmr,
            134 => Mtfsfi,
            136 => Fnabs,
            264 => Fabs,
            583 => Mffs,
            711 => Mtfsf,
            _ => Invalid,
        },
        _ => Invalid,
    }
}

/// Opcode 31 by its 10-bit extended opcode. The arithmetic instructions
/// with an OE bit have a 9-bit one, so each appears twice (OE is the 512).
fn decode_31(xo: u32) -> Op {
    use Op::*;
    match xo {
        0 => Cmp,
        4 => Tw,
        8 | 520 => Subfc,
        10 | 522 => Addc,
        11 => Mulhwu,
        19 => Mfcr,
        20 => Lwarx,
        23 => Lwzx,
        24 => Slw,
        26 => Cntlzw,
        28 => And,
        32 => Cmpl,
        40 | 552 => Subf,
        54 => Dcbst,
        55 => Lwzux,
        60 => Andc,
        75 => Mulhw,
        83 => Mfmsr,
        86 => Dcbf,
        87 => Lbzx,
        104 | 616 => Neg,
        119 => Lbzux,
        124 => Nor,
        136 | 648 => Subfe,
        138 | 650 => Adde,
        144 => Mtcrf,
        146 => Mtmsr,
        150 => Stwcx,
        151 => Stwx,
        183 => Stwux,
        200 | 712 => Subfze,
        202 | 714 => Addze,
        210 => Mtsr,
        215 => Stbx,
        232 | 744 => Subfme,
        234 | 746 => Addme,
        235 | 747 => Mullw,
        242 => Mtsrin,
        246 => Dcbtst,
        247 => Stbux,
        266 | 778 => Add,
        278 => Dcbt,
        279 => Lhzx,
        284 => Eqv,
        306 => Tlbie,
        310 => Eciwx,
        311 => Lhzux,
        316 => Xor,
        339 => Mfspr,
        343 => Lhax,
        371 => Mftb,
        375 => Lhaux,
        407 => Sthx,
        412 => Orc,
        438 => Ecowx,
        439 => Sthux,
        444 => Or,
        459 | 971 => Divwu,
        467 => Mtspr,
        470 => Dcbi,
        476 => Nand,
        491 | 1003 => Divw,
        512 => Mcrxr,
        533 => Lswx,
        534 => Lwbrx,
        535 => Lfsx,
        536 => Srw,
        566 => Tlbsync,
        567 => Lfsux,
        595 => Mfsr,
        597 => Lswi,
        598 => Sync,
        599 => Lfdx,
        631 => Lfdux,
        659 => Mfsrin,
        661 => Stswx,
        662 => Stwbrx,
        663 => Stfsx,
        695 => Stfsux,
        725 => Stswi,
        727 => Stfdx,
        759 => Stfdux,
        790 => Lhbrx,
        792 => Sraw,
        824 => Srawi,
        854 => Eieio,
        918 => Sthbrx,
        922 => Extsh,
        954 => Extsb,
        978 => Tlbld,
        982 => Icbi,
        983 => Stfiwx,
        1010 => Tlbli,
        1014 => Dcbz,
        _ => Invalid,
    }
}

/// Where control goes after an instruction, for code discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Falls through to the next instruction.
    Next,
    /// `b`, or a `bc` that always branches.
    Jump(u32),
    /// Conditional branch: target or fall through.
    Branch(u32),
    /// `bl` and `bcl` (the latter may not branch; either way execution
    /// can come back to the next instruction).
    Call(u32),
    /// `bctr`.
    IndirectJump,
    /// A conditional `bcctr`: through CTR or fall through.
    CondIndirectJump,
    /// `bctrl`, `blrl` and their conditional forms.
    IndirectCall,
    /// `blr`.
    Return,
    /// A conditional `bclr`: return or fall through.
    CondReturn,
    /// `sc`: the system call exception, which returns to the next
    /// instruction.
    SysCall,
    /// `rfi`.
    ExceptionReturn,
    Invalid,
}

/// A decoded instruction: the word, where it is and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Insn {
    pub addr: u32,
    pub word: u32,
    pub op: Op,
}

/// Decode the instruction `word` at `addr`.
pub fn decode(addr: u32, word: u32) -> Insn {
    Insn { addr, word, op: decode_op(word) }
}

/// True if a branch's BO field asks for no condition at all.
fn bo_always(bo: usize) -> bool {
    bo & 0x14 == 0x14
}

impl Insn {
    pub fn next(&self) -> u32 {
        self.addr.wrapping_add(4)
    }

    /// The target of `b` and `bc`.
    pub fn target(&self) -> Option<u32> {
        let disp = match self.op {
            Op::B => field::li(self.word),
            Op::Bc => field::bd(self.word),
            _ => return None,
        };
        Some(if field::aa(self.word) { disp } else { self.addr.wrapping_add(disp) })
    }

    pub fn flow(&self) -> Flow {
        let w = self.word;
        let link = field::rc(w);
        let always = bo_always(field::d(w));
        match self.op {
            Op::Invalid => Flow::Invalid,
            Op::B | Op::Bc => {
                let target = self.target().unwrap();
                if link {
                    Flow::Call(target)
                } else if self.op == Op::B || always {
                    Flow::Jump(target)
                } else {
                    Flow::Branch(target)
                }
            }
            Op::Bclr | Op::Bcctr if link => Flow::IndirectCall,
            Op::Bclr if always => Flow::Return,
            Op::Bclr => Flow::CondReturn,
            Op::Bcctr if always => Flow::IndirectJump,
            Op::Bcctr => Flow::CondIndirectJump,
            Op::Sc => Flow::SysCall,
            Op::Rfi => Flow::ExceptionReturn,
            _ => Flow::Next,
        }
    }
}

/// The name of a special-purpose register the 603e has.
pub fn spr_name(n: u32) -> Option<&'static str> {
    Some(match n {
        1 => "xer",
        8 => "lr",
        9 => "ctr",
        18 => "dsisr",
        19 => "dar",
        22 => "dec",
        25 => "sdr1",
        26 => "srr0",
        27 => "srr1",
        272 => "sprg0",
        273 => "sprg1",
        274 => "sprg2",
        275 => "sprg3",
        282 => "ear",
        284 => "tbl",
        285 => "tbu",
        287 => "pvr",
        528 => "ibat0u",
        529 => "ibat0l",
        530 => "ibat1u",
        531 => "ibat1l",
        532 => "ibat2u",
        533 => "ibat2l",
        534 => "ibat3u",
        535 => "ibat3l",
        536 => "dbat0u",
        537 => "dbat0l",
        538 => "dbat1u",
        539 => "dbat1l",
        540 => "dbat2u",
        541 => "dbat2l",
        542 => "dbat3u",
        543 => "dbat3l",
        976 => "dmiss",
        977 => "dcmp",
        978 => "hash1",
        979 => "hash2",
        980 => "imiss",
        981 => "icmp",
        982 => "rpa",
        1008 => "hid0",
        1009 => "hid1",
        1010 => "iabr",
        _ => return None,
    })
}

/// A signed 16-bit immediate as assemblers write it.
struct Simm(u32);

impl fmt::Display for Simm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.0 as i32;
        if v < 0 {
            write!(f, "-0x{:x}", -(v as i64))
        } else {
            write!(f, "0x{v:x}")
        }
    }
}

impl Insn {
    /// A conditional branch's simplified mnemonic and operand prefix
    /// (`beq`, `cr1, `), or `None` for a BO with no simplified form.
    fn condition(&self) -> Option<(String, String)> {
        let (bo, bi) = (field::d(self.word), field::a(self.word));
        let cr = if bi >= 4 { format!("cr{}, ", bi / 4) } else { String::new() };
        let name = if bo & 0x1c == 0x0c {
            ["lt", "gt", "eq", "so"][bi & 3]
        } else if bo & 0x1c == 0x04 {
            ["ge", "le", "ne", "ns"][bi & 3]
        } else if bo & 0x16 == 0x10 {
            return Some(("dnz".into(), String::new()));
        } else if bo & 0x16 == 0x12 {
            return Some(("dz".into(), String::new()));
        } else {
            return None;
        };
        Some((name.into(), cr))
    }
}

impl fmt::Display for Insn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Op::*;
        let w = self.word;
        let (d, a, b, c) = (field::d(w), field::a(w), field::b(w), field::c(w));
        let (simm, uimm) = (Simm(field::simm(w)), field::uimm(w));
        let name = self.op.name();
        let dot = if field::rc(w) { "." } else { "" };
        let o = if field::oe(w) { "o" } else { "" };
        match self.op {
            Invalid => write!(f, ".long 0x{w:08x}"),
            Addi if a == 0 => write!(f, "li r{d}, {simm}"),
            Addis if a == 0 => write!(f, "lis r{d}, 0x{uimm:x}"),
            Addis => write!(f, "addis r{d}, r{a}, 0x{uimm:x}"),
            Addi | Addic | AddicRc | Subfic | Mulli => write!(f, "{name} r{d}, r{a}, {simm}"),
            Add | Addc | Adde | Subf | Subfc | Subfe | Mullw | Divw | Divwu => {
                write!(f, "{name}{o}{dot} r{d}, r{a}, r{b}")
            }
            Mulhw | Mulhwu => write!(f, "{name}{dot} r{d}, r{a}, r{b}"),
            Addme | Addze | Subfme | Subfze | Neg => write!(f, "{name}{o}{dot} r{d}, r{a}"),
            Cmp | Cmpl if w & 0x0020_0000 != 0 => {
                write!(f, "{name} cr{}, 1, r{a}, r{b}", field::crfd(w))
            }
            Cmp => write!(f, "cmpw cr{}, r{a}, r{b}", field::crfd(w)),
            Cmpl => write!(f, "cmplw cr{}, r{a}, r{b}", field::crfd(w)),
            Cmpi => write!(f, "cmpwi cr{}, r{a}, {simm}", field::crfd(w)),
            Cmpli => write!(f, "cmplwi cr{}, r{a}, 0x{uimm:x}", field::crfd(w)),
            Or if d == b => write!(f, "mr{dot} r{a}, r{d}"),
            And | Andc | Or | Orc | Xor | Nand | Nor | Eqv | Slw | Srw | Sraw => {
                write!(f, "{name}{dot} r{a}, r{d}, r{b}")
            }
            Ori if w == 0x6000_0000 => write!(f, "nop"),
            Andi | Andis | Ori | Oris | Xori | Xoris => {
                write!(f, "{name} r{a}, r{d}, 0x{uimm:x}")
            }
            Extsb | Extsh | Cntlzw => write!(f, "{name}{dot} r{a}, r{d}"),
            Srawi => write!(f, "srawi{dot} r{a}, r{d}, {b}"),
            Rlwinm => {
                let (sh, mb, me) = (b as u32, c as u32, field::me(w));
                if mb == 0 && me == 31 - sh {
                    write!(f, "slwi{dot} r{a}, r{d}, {sh}")
                } else if me == 31 && sh == (32 - mb) & 31 && mb != 0 {
                    write!(f, "srwi{dot} r{a}, r{d}, {mb}")
                } else if sh == 0 && me == 31 {
                    write!(f, "clrlwi{dot} r{a}, r{d}, {mb}")
                } else {
                    write!(f, "rlwinm{dot} r{a}, r{d}, {sh}, {mb}, {me}")
                }
            }
            Rlwimi => write!(f, "rlwimi{dot} r{a}, r{d}, {b}, {c}, {}", field::me(w)),
            Rlwnm => write!(f, "rlwnm{dot} r{a}, r{d}, r{b}, {c}, {}", field::me(w)),
            B => {
                let abs = if field::aa(w) { "a" } else { "" };
                let l = if field::rc(w) { "l" } else { "" };
                write!(f, "b{l}{abs} 0x{:08x}", self.target().unwrap())
            }
            Bc | Bclr | Bcctr => {
                let l = if field::rc(w) { "l" } else { "" };
                let (to, target) = match self.op {
                    Bc if field::aa(w) => ("a", format!("0x{:08x}", self.target().unwrap())),
                    Bc => ("", format!("0x{:08x}", self.target().unwrap())),
                    Bclr => ("lr", String::new()),
                    _ => ("ctr", String::new()),
                };
                // `bclr` and `bcctr` put the link suffix last (`beqlrl`),
                // `bc` before the `a` (`beqla`).
                let suffix = if self.op == Bc { format!("{l}{to}") } else { format!("{to}{l}") };
                if bo_always(d) && self.op != Bc {
                    return write!(f, "b{suffix}");
                }
                match self.condition() {
                    Some((cond, cr)) => {
                        let operands = format!("{cr}{target}");
                        let operands = operands.trim_end_matches(", ");
                        if operands.is_empty() {
                            write!(f, "b{cond}{suffix}")
                        } else {
                            write!(f, "b{cond}{suffix} {operands}")
                        }
                    }
                    None if target.is_empty() => write!(f, "{name}{l} {d}, {a}"),
                    None => {
                        let abs = if field::aa(w) { "a" } else { "" };
                        write!(f, "bc{l}{abs} {d}, {a}, {target}")
                    }
                }
            }
            Sc | Rfi | Sync | Isync | Eieio | Tlbsync => write!(f, "{name}"),
            Tw => write!(f, "tw {d}, r{a}, r{b}"),
            Twi => write!(f, "twi {d}, r{a}, {simm}"),
            Crand | Crandc | Creqv | Crnand | Crnor | Cror | Crorc | Crxor => {
                write!(f, "{name} {d}, {a}, {b}")
            }
            Mcrf | Mcrfs => write!(f, "{name} cr{}, cr{}", field::crfd(w), field::crfs(w)),
            Mcrxr => write!(f, "mcrxr cr{}", field::crfd(w)),
            Mfcr | Mfmsr => write!(f, "{name} r{d}"),
            Mtmsr => write!(f, "mtmsr r{d}"),
            Mtcrf => write!(f, "mtcrf 0x{:02x}, r{d}", (w >> 12) & 0xff),
            Lbz | Lbzu | Lhz | Lhzu | Lha | Lhau | Lwz | Lwzu | Stb | Stbu | Sth | Sthu | Stw | Stwu | Lmw | Stmw => {
                write!(f, "{name} r{d}, {simm}(r{a})")
            }
            Lfs | Lfsu | Lfd | Lfdu | Stfs | Stfsu | Stfd | Stfdu => {
                write!(f, "{name} f{d}, {simm}(r{a})")
            }
            Lbzx | Lbzux | Lhzx | Lhzux | Lhax | Lhaux | Lwzx | Lwzux | Stbx | Stbux | Sthx | Sthux | Stwx | Stwux
            | Lhbrx | Lwbrx | Sthbrx | Stwbrx | Lswx | Stswx | Lwarx | Stwcx | Eciwx | Ecowx => {
                write!(f, "{name} r{d}, r{a}, r{b}")
            }
            Lfsx | Lfsux | Lfdx | Lfdux | Stfsx | Stfsux | Stfdx | Stfdux | Stfiwx => {
                write!(f, "{name} f{d}, r{a}, r{b}")
            }
            Lswi | Stswi => write!(f, "{name} r{d}, r{a}, {b}"),
            Fadd | Fadds | Fsub | Fsubs | Fdiv | Fdivs => {
                write!(f, "{name}{dot} f{d}, f{a}, f{b}")
            }
            Fmul | Fmuls => write!(f, "{name}{dot} f{d}, f{a}, f{c}"),
            Fmadd | Fmadds | Fmsub | Fmsubs | Fnmadd | Fnmadds | Fnmsub | Fnmsubs | Fsel => {
                write!(f, "{name}{dot} f{d}, f{a}, f{c}, f{b}")
            }
            Fres | Frsqrte | Fabs | Fnabs | Fneg | Fmr | Frsp | Fctiw | Fctiwz => {
                write!(f, "{name}{dot} f{d}, f{b}")
            }
            Fcmpu | Fcmpo => write!(f, "{name} cr{}, f{a}, f{b}", field::crfd(w)),
            Mffs => write!(f, "mffs{dot} f{d}"),
            Mtfsf => write!(f, "mtfsf{dot} 0x{:02x}, f{b}", (w >> 17) & 0xff),
            Mtfsfi => write!(f, "mtfsfi{dot} cr{}, {}", field::crfd(w), (w >> 12) & 15),
            Mtfsb0 | Mtfsb1 => write!(f, "{name}{dot} {d}"),
            Mfspr | Mtspr | Mftb => {
                let n = field::spr(w);
                let from = self.op != Mtspr;
                let mnemonic = match (self.op, n) {
                    (Mftb, 268) => Some("mftb"),
                    (Mftb, 269) => Some("mftbu"),
                    (Mftb, _) => None,
                    (_, 1) => Some(if from { "mfxer" } else { "mtxer" }),
                    (_, 8) => Some(if from { "mflr" } else { "mtlr" }),
                    (_, 9) => Some(if from { "mfctr" } else { "mtctr" }),
                    _ => None,
                };
                match (mnemonic, spr_name(n)) {
                    (Some(m), _) => write!(f, "{m} r{d}"),
                    (None, _) if self.op == Mftb => write!(f, "mftb r{d}, {n}"),
                    (None, Some(spr)) if from => write!(f, "mfspr r{d}, {spr}"),
                    (None, Some(spr)) => write!(f, "mtspr {spr}, r{d}"),
                    (None, None) if from => write!(f, "mfspr r{d}, {n}"),
                    (None, None) => write!(f, "mtspr {n}, r{d}"),
                }
            }
            Mfsr => write!(f, "mfsr r{d}, {}", a & 15),
            Mtsr => write!(f, "mtsr {}, r{d}", a & 15),
            Mfsrin | Mtsrin => write!(f, "{name} r{d}, r{b}"),
            Tlbie | Tlbld | Tlbli => write!(f, "{name} r{b}"),
            Dcbf | Dcbi | Dcbst | Dcbt | Dcbtst | Dcbz | Icbi => write!(f, "{name} r{a}, r{b}"),
        }
    }
}

#[cfg(test)]
mod tests;
