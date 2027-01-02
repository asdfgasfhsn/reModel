//! What an instruction does, as an operation on the register file: the
//! part of the interpreter's `exec` a translator can emit without
//! calling it. [`lower`] gives `None` for everything else (floating
//! point, the string and multiple-word moves, the system instructions,
//! the overflow forms), which translated code runs through the
//! interpreter (`Cpu::exec_one`); [`ends_block`] says after which of
//! those nothing more of a block may run.
//!
//! The interpreter stays the definition: `crates/jit`'s tests run random
//! programs on both and compare everything.

use crate::{decode_op, field, Op as I};

/// A register or a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Reg(u8),
    Imm(u32),
}

/// What comes in as an addition's carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    Zero,
    One,
    /// XER[CA].
    Ca,
}

/// The two-operand logical operations (of registers, and of bits of
/// the condition register).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logic {
    And,
    Andc,
    Or,
    Orc,
    Xor,
    Nand,
    Nor,
    Eqv,
}

/// A load or store's address: a base register (none for zero) and a
/// displacement or an index register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ea {
    pub base: Option<u8>,
    pub offset: Src,
}

/// Where a branch goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Addr(u32),
    Lr,
    Ctr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `d = (a or !a) + b + carry`, the carry out to XER[CA] if
    /// `sets_ca`, CR0 from the result if `rc`: the additions,
    /// subtractions and `neg`.
    Add {
        d: u8,
        a: Src,
        not_a: bool,
        b: Src,
        carry: Carry,
        sets_ca: bool,
        rc: bool,
    },
    /// `d = a * b`: the low word, or the high word of the signed or
    /// unsigned product.
    Mul {
        d: u8,
        a: u8,
        b: Src,
        high: Option<bool>,
        rc: bool,
    },
    /// `d = a / b`, signed or not. Where that cannot be had (by zero,
    /// or the least number by -1) it is what the interpreter has: zero
    /// unsigned, the dividend's sign in every bit signed.
    Div {
        d: u8,
        a: u8,
        b: u8,
        signed: bool,
        rc: bool,
    },
    /// Nothing, here: `sync`, `eieio` and the data cache's instructions.
    Nop,
    /// `a = s op b`.
    Logic {
        kind: Logic,
        a: u8,
        s: u8,
        b: Src,
        rc: bool,
    },
    /// `a` = the low `bits` of `s`, sign-extended.
    Extend {
        a: u8,
        s: u8,
        bits: u8,
        rc: bool,
    },
    Cntlzw {
        a: u8,
        s: u8,
        rc: bool,
    },
    /// `slw` and `srw`: zero from a count over 31.
    Shift {
        a: u8,
        s: u8,
        b: u8,
        left: bool,
        rc: bool,
    },
    /// `sraw` and `srawi`, with their carry.
    Sra {
        a: u8,
        s: u8,
        n: Src,
        rc: bool,
    },
    /// `a = rotl(s, n) & mask`, keeping `a`'s other bits if `insert`.
    Rotate {
        a: u8,
        s: u8,
        n: Src,
        mask: u32,
        insert: bool,
        rc: bool,
    },
    /// Compare into CR field `field`.
    Cmp {
        field: u8,
        signed: bool,
        a: u8,
        b: Src,
    },
    /// A bit of the condition register from two.
    CrLogic {
        kind: Logic,
        d: u8,
        a: u8,
        b: u8,
    },
    Mcrf {
        d: u8,
        s: u8,
    },
    Mfcr {
        d: u8,
    },
    /// CR's bits under `mask` from `s`.
    Mtcrf {
        s: u8,
        mask: u32,
    },
    /// LR (`lr`) or CTR to or from a register.
    Mfspr {
        d: u8,
        lr: bool,
    },
    Mtspr {
        s: u8,
        lr: bool,
    },
    /// `size` bytes (1, 2 or 4) into `d`: sign-extended (`lha`), with
    /// the bytes turned round (`lhbrx`, `lwbrx`); `update` leaves the
    /// address in the base register, after the load.
    Load {
        d: u8,
        ea: Ea,
        size: u8,
        signed: bool,
        reversed: bool,
        /// The register the address is left in (rA: r0 too, though as
        /// a base that is zero).
        update: Option<u8>,
    },
    Store {
        s: u8,
        ea: Ea,
        size: u8,
        reversed: bool,
        /// The register the address is left in (rA: r0 too, though as
        /// a base that is zero).
        update: Option<u8>,
    },
    /// The floating-point instruction `w` through a function of the
    /// interpreter's that needs no decode: the arithmetic
    /// (`Cpu::fp_arith`, `op` its number in `Op::ALL`), a compare, a
    /// conversion to an integer. With floating point unavailable
    /// (MSR[FP]) it is the interpreter's, like the next four.
    FpArith {
        op: u16,
        w: u32,
    },
    FpCompare {
        w: u32,
        ordered: bool,
    },
    FpToInt {
        w: u32,
        zero: bool,
    },
    /// `d` = `b`, its sign kept, turned (`flip`), cleared or set
    /// (`sign`): `fmr`, `fneg`, `fabs`, `fnabs`.
    FpMove {
        d: u8,
        b: u8,
        flip: bool,
        sign: Option<bool>,
    },
    /// A floating-point register from memory or to it: a single in
    /// memory unless `double`.
    LoadFp {
        d: u8,
        ea: Ea,
        double: bool,
        update: Option<u8>,
    },
    StoreFp {
        s: u8,
        ea: Ea,
        double: bool,
        update: Option<u8>,
    },
    /// The low word of FPR `s` to memory as it is (`stfiwx`).
    StoreFpWord {
        s: u8,
        ea: Ea,
    },
    /// The floating-point instruction `w` through `Cpu::fp_other` (`op`
    /// its number in `Op::ALL`): `fres`, `frsqrte`, `frsp`, `fsel`,
    /// `mcrfs`.
    FpOther {
        op: u16,
        w: u32,
    },
    /// A half of the time base into `d`.
    Mftb {
        d: u8,
        upper: bool,
    },
    /// The decrementer into `d` (`mfspr`, the supervisor's: with
    /// MSR[PR] it is the interpreter's `w`, which takes the exception).
    Mfdec {
        d: u8,
    },
    /// A special register an exception's handler keeps things in, into
    /// `d` or from `s` (the supervisor's, as `Mfdec`).
    MfKept {
        d: u8,
        from: Kept,
    },
    MtKept {
        s: u8,
        to: Kept,
    },
    /// XER into `d`, and from `s` (its carry, overflow and summary bits
    /// and the byte count `lswx` and `stswx` take; the rest are
    /// [`XER_BITS`]' zeros).
    Mfxer {
        d: u8,
    },
    Mtxer {
        s: u8,
    },
    /// `tw`, `twi`: the program exception (the interpreter's `w`) if
    /// `a` is to `b` any of what `to` says: less (16), greater (8),
    /// equal (4), less (2) and greater (1) as unsigned numbers.
    Trap {
        to: u8,
        a: u8,
        b: Src,
    },
    /// A branch: `ctr` counts CTR down and wants it zero (true) or not;
    /// `cr` wants a bit of the condition register (numbered from the
    /// top) set or clear; `link` leaves the next address in LR, taken
    /// or not.
    Branch {
        ctr: Option<bool>,
        cr: Option<(u8, bool)>,
        to: Target,
        link: bool,
    },
}

/// `w`, the instruction at `pc`, as an [`Op`]; `None` if it is left to
/// the interpreter.
pub fn lower(pc: u32, w: u32) -> Option<Op> {
    let (d, a, b) = (field::d(w) as u8, field::a(w) as u8, field::b(w) as u8);
    let (rc, oe) = (field::rc(w), field::oe(w));
    let s = d;
    let (simm, uimm) = (Src::Imm(field::simm(w)), Src::Imm(field::uimm(w)));
    let reg = Src::Reg;
    // rA, or zero when the field is 0.
    let base = if a == 0 { Src::Imm(0) } else { reg(a) };
    let add = |a: Src, not_a: bool, b: Src, carry: Carry, sets_ca: bool, rc: bool| {
        Some(Op::Add { d, a, not_a, b, carry, sets_ca, rc })
    };
    let logic = |kind: Logic, b: Src, rc: bool| Some(Op::Logic { kind, a, s, b, rc });
    let cr_logic = |kind: Logic| Some(Op::CrLogic { kind, d, a, b });
    let mask = || field::mask(field::c(w) as u32, field::me(w));
    let op = decode_op(w);
    // The overflow forms (XER[OV] and [SO]) are the interpreter's.
    if oe
        && matches!(
            op,
            I::Add
                | I::Addc
                | I::Adde
                | I::Addme
                | I::Addze
                | I::Subf
                | I::Subfc
                | I::Subfe
                | I::Subfme
                | I::Subfze
                | I::Neg
                | I::Mullw
                | I::Divw
                | I::Divwu
        )
    {
        return None;
    }
    match op {
        I::Addi => add(base, false, simm, Carry::Zero, false, false),
        I::Addis => add(base, false, Src::Imm(field::uimm(w) << 16), Carry::Zero, false, false),
        I::Addic => add(reg(a), false, simm, Carry::Zero, true, false),
        I::AddicRc => add(reg(a), false, simm, Carry::Zero, true, true),
        I::Subfic => add(reg(a), true, simm, Carry::One, true, false),
        I::Add => add(reg(a), false, reg(b), Carry::Zero, false, rc),
        I::Addc => add(reg(a), false, reg(b), Carry::Zero, true, rc),
        I::Adde => add(reg(a), false, reg(b), Carry::Ca, true, rc),
        I::Addme => add(reg(a), false, Src::Imm(!0), Carry::Ca, true, rc),
        I::Addze => add(reg(a), false, Src::Imm(0), Carry::Ca, true, rc),
        I::Subf => add(reg(a), true, reg(b), Carry::One, false, rc),
        I::Subfc => add(reg(a), true, reg(b), Carry::One, true, rc),
        I::Subfe => add(reg(a), true, reg(b), Carry::Ca, true, rc),
        I::Subfme => add(reg(a), true, Src::Imm(!0), Carry::Ca, true, rc),
        I::Subfze => add(reg(a), true, Src::Imm(0), Carry::Ca, true, rc),
        I::Neg => add(reg(a), true, Src::Imm(0), Carry::One, false, rc),
        I::Mulli => Some(Op::Mul { d, a, b: simm, high: None, rc: false }),
        I::Mullw => Some(Op::Mul { d, a, b: reg(b), high: None, rc }),
        I::Mulhw => Some(Op::Mul { d, a, b: reg(b), high: Some(true), rc }),
        I::Mulhwu => Some(Op::Mul { d, a, b: reg(b), high: Some(false), rc }),
        I::Divw => Some(Op::Div { d, a, b, signed: true, rc }),
        I::Divwu => Some(Op::Div { d, a, b, signed: false, rc }),
        I::Sync | I::Eieio | I::Dcbf | I::Dcbst | I::Dcbt | I::Dcbtst => Some(Op::Nop),

        I::Cmp => Some(Op::Cmp { field: field::crfd(w) as u8, signed: true, a, b: reg(b) }),
        I::Cmpi => Some(Op::Cmp { field: field::crfd(w) as u8, signed: true, a, b: simm }),
        I::Cmpl => Some(Op::Cmp { field: field::crfd(w) as u8, signed: false, a, b: reg(b) }),
        I::Cmpli => Some(Op::Cmp { field: field::crfd(w) as u8, signed: false, a, b: uimm }),

        I::And => logic(Logic::And, reg(b), rc),
        I::Andc => logic(Logic::Andc, reg(b), rc),
        I::Or => logic(Logic::Or, reg(b), rc),
        I::Orc => logic(Logic::Orc, reg(b), rc),
        I::Xor => logic(Logic::Xor, reg(b), rc),
        I::Nand => logic(Logic::Nand, reg(b), rc),
        I::Nor => logic(Logic::Nor, reg(b), rc),
        I::Eqv => logic(Logic::Eqv, reg(b), rc),
        I::Andi => logic(Logic::And, uimm, true),
        I::Andis => logic(Logic::And, Src::Imm(field::uimm(w) << 16), true),
        I::Ori => logic(Logic::Or, uimm, false),
        I::Oris => logic(Logic::Or, Src::Imm(field::uimm(w) << 16), false),
        I::Xori => logic(Logic::Xor, uimm, false),
        I::Xoris => logic(Logic::Xor, Src::Imm(field::uimm(w) << 16), false),
        I::Extsb => Some(Op::Extend { a, s, bits: 8, rc }),
        I::Extsh => Some(Op::Extend { a, s, bits: 16, rc }),
        I::Cntlzw => Some(Op::Cntlzw { a, s, rc }),

        I::Slw => Some(Op::Shift { a, s, b, left: true, rc }),
        I::Srw => Some(Op::Shift { a, s, b, left: false, rc }),
        I::Sraw => Some(Op::Sra { a, s, n: reg(b), rc }),
        I::Srawi => Some(Op::Sra { a, s, n: Src::Imm(b.into()), rc }),
        I::Rlwinm => Some(Op::Rotate { a, s, n: Src::Imm(b.into()), mask: mask(), insert: false, rc }),
        I::Rlwnm => Some(Op::Rotate { a, s, n: reg(b), mask: mask(), insert: false, rc }),
        I::Rlwimi => Some(Op::Rotate { a, s, n: Src::Imm(b.into()), mask: mask(), insert: true, rc }),

        I::B => {
            let disp = field::li(w);
            let to = Target::Addr(if field::aa(w) { disp } else { pc.wrapping_add(disp) });
            Some(Op::Branch { ctr: None, cr: None, to, link: rc })
        }
        I::Bc | I::Bclr | I::Bcctr => {
            let (bo, bi) = (d, a);
            // bcctr cannot count.
            let counts = bo & 4 == 0 && op != I::Bcctr;
            let to = match op {
                I::Bc if field::aa(w) => Target::Addr(field::bd(w)),
                I::Bc => Target::Addr(pc.wrapping_add(field::bd(w))),
                I::Bclr => Target::Lr,
                _ => Target::Ctr,
            };
            Some(Op::Branch {
                ctr: counts.then_some(bo & 2 != 0),
                cr: (bo & 0x10 == 0).then_some((bi, bo & 8 != 0)),
                to,
                link: rc,
            })
        }

        I::Crand => cr_logic(Logic::And),
        I::Crandc => cr_logic(Logic::Andc),
        I::Creqv => cr_logic(Logic::Eqv),
        I::Crnand => cr_logic(Logic::Nand),
        I::Crnor => cr_logic(Logic::Nor),
        I::Cror => cr_logic(Logic::Or),
        I::Crorc => cr_logic(Logic::Orc),
        I::Crxor => cr_logic(Logic::Xor),
        I::Mcrf => Some(Op::Mcrf { d: field::crfd(w) as u8, s: field::crfs(w) as u8 }),
        I::Mfcr => Some(Op::Mfcr { d }),
        I::Mtcrf => {
            let fields = (w >> 12) & 0xff;
            let mask = (0..8).filter(|i| fields & (0x80 >> i) != 0).fold(0, |m, i| m | (0xf000_0000u32 >> (4 * i)));
            Some(Op::Mtcrf { s, mask })
        }
        I::Mfspr if matches!(field::spr(w), 8 | 9) => Some(Op::Mfspr { d, lr: field::spr(w) == 8 }),
        I::Mtspr if matches!(field::spr(w), 8 | 9) => Some(Op::Mtspr { s, lr: field::spr(w) == 8 }),

        I::Lbz | I::Lbzu | I::Lbzx | I::Lbzux => load(w, 1, false, false),
        I::Lhz | I::Lhzu | I::Lhzx | I::Lhzux => load(w, 2, false, false),
        I::Lha | I::Lhau | I::Lhax | I::Lhaux => load(w, 2, true, false),
        I::Lwz | I::Lwzu | I::Lwzx | I::Lwzux => load(w, 4, false, false),
        I::Lhbrx => load(w, 2, false, true),
        I::Lwbrx => load(w, 4, false, true),
        I::Stb | I::Stbu | I::Stbx | I::Stbux => store(w, 1, false),
        I::Sth | I::Sthu | I::Sthx | I::Sthux => store(w, 2, false),
        I::Stw | I::Stwu | I::Stwx | I::Stwux => store(w, 4, false),
        I::Sthbrx => store(w, 2, true),
        I::Stwbrx => store(w, 4, true),
        I::Fadd
        | I::Fadds
        | I::Fsub
        | I::Fsubs
        | I::Fmul
        | I::Fmuls
        | I::Fdiv
        | I::Fdivs
        | I::Fmadd
        | I::Fmadds
        | I::Fmsub
        | I::Fmsubs
        | I::Fnmadd
        | I::Fnmadds
        | I::Fnmsub
        | I::Fnmsubs => Some(Op::FpArith { op: I::ALL.iter().position(|o| *o == op)? as u16, w }),
        I::Fcmpu | I::Fcmpo => Some(Op::FpCompare { w, ordered: op == I::Fcmpo }),
        I::Fctiw | I::Fctiwz => Some(Op::FpToInt { w, zero: op == I::Fctiwz }),
        I::Fmr if !rc => Some(Op::FpMove { d, b, flip: false, sign: None }),
        I::Fneg if !rc => Some(Op::FpMove { d, b, flip: true, sign: None }),
        I::Fabs if !rc => Some(Op::FpMove { d, b, flip: false, sign: Some(false) }),
        I::Fnabs if !rc => Some(Op::FpMove { d, b, flip: false, sign: Some(true) }),
        I::Lfs | I::Lfsu | I::Lfsx | I::Lfsux => {
            let (ea, update) = address(w);
            Some(Op::LoadFp { d, ea, double: false, update })
        }
        I::Lfd | I::Lfdu | I::Lfdx | I::Lfdux => {
            let (ea, update) = address(w);
            Some(Op::LoadFp { d, ea, double: true, update })
        }
        I::Stfs | I::Stfsu | I::Stfsx | I::Stfsux => {
            let (ea, update) = address(w);
            Some(Op::StoreFp { s, ea, double: false, update })
        }
        I::Stfd | I::Stfdu | I::Stfdx | I::Stfdux => {
            let (ea, update) = address(w);
            Some(Op::StoreFp { s, ea, double: true, update })
        }
        I::Stfiwx => Some(Op::StoreFpWord { s, ea: address(w).0 }),
        I::Fres | I::Frsqrte | I::Frsp | I::Fsel | I::Mcrfs => {
            Some(Op::FpOther { op: I::ALL.iter().position(|o| *o == op)? as u16, w })
        }
        I::Mftb if matches!(field::spr(w), 268 | 269) => Some(Op::Mftb { d, upper: field::spr(w) == 269 }),
        I::Mfspr if field::spr(w) == 22 => Some(Op::Mfdec { d }),
        I::Mfspr if field::spr(w) == 1 => Some(Op::Mfxer { d }),
        I::Mtspr if field::spr(w) == 1 => Some(Op::Mtxer { s }),
        I::Mfspr => Some(Op::MfKept { d, from: Kept::of(field::spr(w))? }),
        I::Mtspr => Some(Op::MtKept { s, to: Kept::of(field::spr(w))? }),
        I::Tw => Some(Op::Trap { to: d, a: field::a(w) as u8, b: Src::Reg(field::b(w) as u8) }),
        I::Twi => Some(Op::Trap { to: d, a: field::a(w) as u8, b: Src::Imm(field::simm(w)) }),
        _ => None,
    }
}

/// The special registers that only keep what is written to them, until
/// an `rfi`, a `tlbld` or a `tlbli` reads some of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Dsisr,
    Dar,
    Srr0,
    Srr1,
    /// SPRG0 to 3.
    Sprg(u8),
    /// What a TLB miss leaves and the loads of an entry take
    /// (`Cpu::tlb_regs`).
    Tlb(u8),
    /// The EAR, which only `eciwx` and `ecowx` read (`daytona2`'s TLB
    /// miss handlers keep a register in it: as the interpreter's, each
    /// of its writes ended a block and went back to the machine).
    Ear,
}

impl Kept {
    fn of(n: u32) -> Option<Kept> {
        Some(match n {
            18 => Kept::Dsisr,
            19 => Kept::Dar,
            26 => Kept::Srr0,
            27 => Kept::Srr1,
            272..=275 => Kept::Sprg((n - 272) as u8),
            976..=982 => Kept::Tlb((n - 976) as u8),
            282 => Kept::Ear,
            _ => return None,
        })
    }
}

/// The address of the load or store `w` and whether it has the update
/// form: `d(rA|0)` for the D forms, `(rA|0) + rB` for the indexed ones
/// (opcode 31); the odd primary opcodes update, and the indexed ones
/// with bit 6 of the word.
fn address(w: u32) -> (Ea, Option<u8>) {
    let indexed = w >> 26 == 31;
    let a = field::a(w) as u8;
    let offset = if indexed { Src::Reg(field::b(w) as u8) } else { Src::Imm(field::simm(w)) };
    let update = if indexed { w & 0x40 != 0 } else { (w >> 26) & 1 != 0 };
    (Ea { base: (a != 0).then_some(a), offset }, update.then_some(a))
}

fn load(w: u32, size: u8, signed: bool, reversed: bool) -> Option<Op> {
    let (ea, update) = address(w);
    // The byte-reversed loads have no update form (their bit 6 is part
    // of the opcode).
    Some(Op::Load { d: field::d(w) as u8, ea, size, signed, reversed, update: update.filter(|_| !reversed) })
}

fn store(w: u32, size: u8, reversed: bool) -> Option<Op> {
    let (ea, update) = address(w);
    Some(Op::Store { s: field::d(w) as u8, ea, size, reversed, update: update.filter(|_| !reversed) })
}

/// Of an instruction [`lower`] leaves to the interpreter: whether
/// nothing more of a block may run after it, because it can change what
/// the code after it is or means (the MSR, the translation registers,
/// the decrementer, a power-saving state), or always goes elsewhere.
/// After the others (floating point, the multiple-word and string
/// moves, divisions, the overflow forms, reads of registers) a block
/// goes on if the processor is at the next instruction with no
/// interrupt to take. `tlbld` changes only where data is, which the
/// blocks' tables follow.
pub fn ends_block(w: u32) -> bool {
    !matches!(
        decode_op(w),
        I::Add
            | I::Addc
            | I::Adde
            | I::Addme
            | I::Addze
            | I::Subf
            | I::Subfc
            | I::Subfe
            | I::Subfme
            | I::Subfze
            | I::Neg
            | I::Mullw
            | I::Divw
            | I::Divwu
            | I::Mcrxr
            | I::Lmw
            | I::Stmw
            | I::Lswi
            | I::Lswx
            | I::Stswi
            | I::Stswx
            | I::Lfs
            | I::Lfsu
            | I::Lfsx
            | I::Lfsux
            | I::Lfd
            | I::Lfdu
            | I::Lfdx
            | I::Lfdux
            | I::Stfs
            | I::Stfsu
            | I::Stfsx
            | I::Stfsux
            | I::Stfd
            | I::Stfdu
            | I::Stfdx
            | I::Stfdux
            | I::Stfiwx
            | I::Fadd
            | I::Fadds
            | I::Fsub
            | I::Fsubs
            | I::Fmul
            | I::Fmuls
            | I::Fdiv
            | I::Fdivs
            | I::Fmadd
            | I::Fmadds
            | I::Fmsub
            | I::Fmsubs
            | I::Fnmadd
            | I::Fnmadds
            | I::Fnmsub
            | I::Fnmsubs
            | I::Fsel
            | I::Fres
            | I::Frsqrte
            | I::Fabs
            | I::Fnabs
            | I::Fneg
            | I::Fmr
            | I::Frsp
            | I::Fctiw
            | I::Fctiwz
            | I::Fcmpu
            | I::Fcmpo
            | I::Mffs
            | I::Mtfsf
            | I::Mtfsfi
            | I::Mtfsb0
            | I::Mtfsb1
            | I::Mcrfs
            | I::Mfmsr
            | I::Mfspr
            | I::Mftb
            | I::Mfsr
            | I::Mfsrin
            | I::Dcbf
            | I::Dcbst
            | I::Dcbt
            | I::Dcbtst
            | I::Sync
            | I::Eieio
            | I::Tlbld
    )
}

/// Of an instruction that ends a block ([`ends_block`]): whether it
/// changes only the MSR, the translation registers or the TLBs, or
/// nothing a model has (`isync`, `tlbsync`), so that what the code
/// after it is may be looked for again as after an exception's `rfi`,
/// with nothing else due sooner than it was.
pub fn only_translates(w: u32) -> bool {
    matches!(decode_op(w), I::Mtmsr | I::Isync | I::Mtsr | I::Mtsrin | I::Tlbie | I::Tlbsync | I::Tlbli)
}
