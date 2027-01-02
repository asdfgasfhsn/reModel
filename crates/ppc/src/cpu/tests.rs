use super::*;
use crate::spr_name;

/// Where test programs are loaded and start.
const BASE: u32 = 0x1000;
const RC: u32 = 1;
const OE: u32 = 0x400;
const NOP: u32 = 0x6000_0000;
const SC: u32 = 0x4400_0002;
const RFI: u32 = 0x4c00_0064;
const BLR: u32 = 0x4e80_0020;

/// 1 MB of big-endian memory, mirrored through the address space, with a
/// hole at `0x7xxx_xxxx` where there is nothing to fetch.
struct Ram(Vec<u8>);

impl Ram {
    fn new() -> Self {
        Ram(vec![0; 0x10_0000])
    }
    fn at(&self, a: u32) -> usize {
        a as usize & (self.0.len() - 1)
    }
    fn load(&mut self, addr: u32, words: &[u32]) {
        for (i, w) in words.iter().enumerate() {
            self.write32(addr + 4 * i as u32, *w);
        }
    }
    fn bytes(&self, addr: u32, n: usize) -> &[u8] {
        &self.0[self.at(addr)..self.at(addr) + n]
    }
}

impl Bus for Ram {
    fn read8(&mut self, a: u32) -> u8 {
        self.0[self.at(a)]
    }
    fn read16(&mut self, a: u32) -> u16 {
        u16::from_be_bytes([self.read8(a), self.read8(a.wrapping_add(1))])
    }
    fn read32(&mut self, a: u32) -> u32 {
        (u32::from(self.read16(a)) << 16) | u32::from(self.read16(a.wrapping_add(2)))
    }
    fn write8(&mut self, a: u32, v: u8) {
        let i = self.at(a);
        self.0[i] = v;
    }
    fn write16(&mut self, a: u32, v: u16) {
        for (i, b) in v.to_be_bytes().into_iter().enumerate() {
            self.write8(a.wrapping_add(i as u32), b);
        }
    }
    fn write32(&mut self, a: u32, v: u32) {
        for (i, b) in v.to_be_bytes().into_iter().enumerate() {
            self.write8(a.wrapping_add(i as u32), b);
        }
    }
    fn fetch(&self, a: u32) -> Option<u32> {
        if a >> 28 == 7 {
            return None;
        }
        let i = self.at(a);
        Some(u32::from_be_bytes(self.0[i..i + 4].try_into().unwrap()))
    }
}

// Minimal encoders for hand-written test programs.
fn dform(op: u32, d: u32, a: u32, imm: i32) -> u32 {
    op << 26 | d << 21 | a << 16 | (imm as u32 & 0xffff)
}
/// Opcode 31: `d`, `a` and `b` are the three register fields in word order.
fn xform(xo: u32, d: u32, a: u32, b: u32) -> u32 {
    31 << 26 | d << 21 | a << 16 | b << 11 | xo << 1
}
/// Opcodes 59 and 63.
fn fform(op: u32, xo: u32, d: u32, a: u32, b: u32, c: u32) -> u32 {
    op << 26 | d << 21 | a << 16 | b << 11 | c << 6 | xo << 1
}
fn li(r: u32, v: i32) -> u32 {
    dform(14, r, 0, v)
}
fn mtspr(n: u32, s: u32) -> u32 {
    xform(467, s, n & 31, n >> 5)
}
fn mfspr(d: u32, n: u32) -> u32 {
    xform(339, d, n & 31, n >> 5)
}
fn b(disp: i32, link: bool) -> u32 {
    18 << 26 | (disp as u32 & 0x03ff_fffc) | u32::from(link)
}
fn bc(bo: u32, bi: u32, disp: i32) -> u32 {
    16 << 26 | bo << 21 | bi << 16 | (disp as u32 & 0xfffc)
}
fn bclr(bo: u32, bi: u32, link: bool) -> u32 {
    19 << 26 | bo << 21 | bi << 16 | 16 << 1 | u32::from(link)
}
fn bcctr(bo: u32, bi: u32) -> u32 {
    19 << 26 | bo << 21 | bi << 16 | 528 << 1
}
fn crop(xo: u32, d: u32, a: u32, b: u32) -> u32 {
    19 << 26 | d << 21 | a << 16 | b << 11 | xo << 1
}

struct M {
    cpu: Cpu,
    ram: Ram,
}

impl M {
    fn run(&mut self, steps: u64) {
        self.cpu.run(&mut self.ram, steps).unwrap();
    }
    fn cr0(&self) -> u32 {
        self.cpu.cr >> 28
    }
}

/// A machine with `program` at [`BASE`], about to run it in supervisor
/// mode with floating point on and exceptions vectoring to low memory.
fn machine(program: &[u32]) -> M {
    let mut ram = Ram::new();
    ram.load(BASE, program);
    let mut cpu = Cpu::new();
    cpu.pc = BASE;
    cpu.msr = MSR_FP;
    M { cpu, ram }
}

/// Run all of a straight-line `program` after `setup`.
fn exec(program: &[u32], setup: impl FnOnce(&mut Cpu)) -> M {
    let mut m = machine(program);
    setup(&mut m.cpu);
    m.run(program.len() as u64);
    m
}

fn f(x: f64) -> u64 {
    x.to_bits()
}

#[test]
fn reset_state() {
    let cpu = Cpu::new();
    assert_eq!(cpu.pc, 0xfff0_0100);
    assert_eq!(cpu.msr, MSR_IP);
    assert_eq!(cpu.dec(), 0xffff_ffff);
    assert_eq!(cpu.pvr >> 16, 6);
}

#[test]
fn add_with_carries() {
    let m = exec(
        &[
            xform(10, 5, 3, 4),  // addc r5, r3, r4
            xform(138, 6, 3, 3), // adde r6, r3, r3
            xform(202, 7, 4, 0), // addze r7, r4
            xform(234, 8, 4, 0), // addme r8, r4
        ],
        |c| {
            c.gpr[3] = 0xffff_ffff;
            c.gpr[4] = 1;
        },
    );
    assert_eq!(m.cpu.gpr[5], 0);
    assert_eq!(m.cpu.gpr[6], 0xffff_ffff);
    assert_eq!(m.cpu.gpr[7], 2);
    assert_eq!(m.cpu.gpr[8], 0);
    assert_ne!(m.cpu.xer & XER_CA, 0);
}

#[test]
fn add_overflow_and_record() {
    let mut m = machine(&[
        xform(266, 5, 3, 4) | OE | RC, // addo. r5, r3, r4
        xform(266, 6, 4, 4) | OE | RC, // addo. r6, r4, r4
        dform(13, 7, 6, -2),           // addic. r7, r6, -2
    ]);
    m.cpu.gpr[3] = 0x7fff_ffff;
    m.cpu.gpr[4] = 1;
    m.run(1);
    assert_eq!(m.cpu.gpr[5], 0x8000_0000);
    assert_eq!(m.cpu.xer & (XER_SO | XER_OV), XER_SO | XER_OV);
    assert_eq!(m.cr0(), 0b1001); // negative, summary overflow
    m.run(1);
    // No overflow this time: OV clears, SO sticks.
    assert_eq!(m.cpu.xer & (XER_SO | XER_OV), XER_SO);
    assert_eq!(m.cr0(), 0b0101);
    m.run(1);
    assert_eq!(m.cpu.gpr[7], 0);
    assert_eq!(m.cr0(), 0b0011);
    assert_ne!(m.cpu.xer & XER_CA, 0);
}

#[test]
fn subtract_from() {
    let mut m = machine(&[
        xform(40, 5, 3, 4),   // subf r5, r3, r4     5 - 3
        xform(8, 6, 4, 3),    // subfc r6, r4, r3    3 - 5
        xform(8, 7, 3, 4),    // subfc r7, r3, r4    5 - 3
        dform(8, 8, 3, 10),   // subfic r8, r3, 10
        xform(136, 9, 3, 4),  // subfe r9, r3, r4
        xform(104, 10, 3, 0), // neg r10, r3
        xform(200, 11, 3, 0), // subfze r11, r3
        xform(232, 12, 3, 0), // subfme r12, r3
    ]);
    m.cpu.gpr[3] = 3;
    m.cpu.gpr[4] = 5;
    m.run(2);
    assert_eq!(m.cpu.gpr[5], 2);
    assert_eq!(m.cpu.gpr[6], -2i32 as u32);
    assert_eq!(m.cpu.xer & XER_CA, 0, "a borrow clears CA");
    m.run(1);
    assert_eq!(m.cpu.gpr[7], 2);
    assert_ne!(m.cpu.xer & XER_CA, 0);
    m.run(3);
    assert_eq!(m.cpu.gpr[8], 7);
    assert_eq!(m.cpu.gpr[9], 2);
    assert_eq!(m.cpu.gpr[10], -3i32 as u32);
    assert_ne!(m.cpu.xer & XER_CA, 0);
    m.run(1);
    assert_eq!(m.cpu.gpr[11], -3i32 as u32);
    assert_eq!(m.cpu.xer & XER_CA, 0);
    m.run(1);
    assert_eq!(m.cpu.gpr[12], -5i32 as u32);
    assert_ne!(m.cpu.xer & XER_CA, 0);

    let m = exec(&[xform(104, 5, 3, 0) | OE], |c| c.gpr[3] = 0x8000_0000);
    assert_eq!(m.cpu.gpr[5], 0x8000_0000);
    assert_ne!(m.cpu.xer & XER_OV, 0);
}

#[test]
fn multiply_and_divide() {
    let m = exec(
        &[
            xform(235, 5, 3, 4),  // mullw
            xform(75, 6, 3, 4),   // mulhw
            xform(11, 7, 3, 4),   // mulhwu
            dform(7, 8, 3, -2),   // mulli r8, r3, -2
            xform(491, 9, 3, 4),  // divw
            xform(459, 10, 3, 4), // divwu
        ],
        |c| {
            c.gpr[3] = -7i32 as u32;
            c.gpr[4] = 3;
        },
    );
    assert_eq!(m.cpu.gpr[5], -21i32 as u32);
    assert_eq!(m.cpu.gpr[6], 0xffff_ffff);
    assert_eq!(m.cpu.gpr[7], 2);
    assert_eq!(m.cpu.gpr[8], 14);
    assert_eq!(m.cpu.gpr[9], -2i32 as u32);
    assert_eq!(m.cpu.gpr[10], 0x5555_5553);
    assert_eq!(m.cpu.xer, 0);

    let m = exec(&[xform(235, 5, 3, 3) | OE], |c| c.gpr[3] = 0x1_0000);
    assert_eq!(m.cpu.gpr[5], 0);
    assert_ne!(m.cpu.xer & XER_OV, 0);
}

/// The quotients the architecture leaves undefined: this model's choices,
/// and the overflow flag, which is defined.
#[test]
fn divide_without_a_quotient() {
    let program = [
        xform(491, 5, 3, 0) | OE,  // divwo r5, r3, r0   -7 / 0
        xform(491, 6, 4, 0) | OE,  // divwo r6, r4, r0    3 / 0
        xform(459, 7, 3, 0) | OE,  // divwuo r7, r3, r0
        xform(491, 8, 9, 10) | OE, // divwo r8, r9, r10  most negative / -1
    ];
    let mut m = machine(&program);
    m.cpu.gpr[3] = -7i32 as u32;
    m.cpu.gpr[4] = 3;
    m.cpu.gpr[9] = 0x8000_0000;
    m.cpu.gpr[10] = 0xffff_ffff;
    m.run(4);
    assert_eq!(m.cpu.gpr[5], 0xffff_ffff);
    assert_eq!(m.cpu.gpr[6], 0);
    assert_eq!(m.cpu.gpr[7], 0);
    assert_eq!(m.cpu.gpr[8], 0xffff_ffff);
    assert_eq!(m.cpu.xer & (XER_SO | XER_OV), XER_SO | XER_OV);
}

#[test]
fn logic() {
    let m = exec(
        &[
            xform(28, 3, 5, 4),       // and r5, r3, r4
            xform(60, 3, 6, 4),       // andc
            xform(444, 3, 7, 4),      // or
            xform(412, 3, 8, 4),      // orc
            xform(316, 3, 9, 4),      // xor
            xform(476, 3, 10, 4),     // nand
            xform(124, 3, 11, 4),     // nor
            xform(284, 3, 12, 4),     // eqv
            dform(26, 3, 13, 0xffff), // xori r13, r3, 0xffff
            dform(27, 3, 14, 0xffff), // xoris r14, r3, 0xffff
            dform(25, 3, 15, 0x0f0f), // oris r15, r3, 0x0f0f
        ],
        |c| {
            c.gpr[3] = 0xf0f0_1234;
            c.gpr[4] = 0x0ff0_ff00;
        },
    );
    let want = [
        0x00f0_1200,
        0xf000_0034,
        0xfff0_ff34,
        0xf0ff_12ff,
        0xff00_ed34,
        0xff0f_edff,
        0x000f_00cb,
        0x00ff_12cb,
        0xf0f0_edcb,
        0x0f0f_1234,
        0xffff_1234,
    ];
    assert_eq!(m.cpu.gpr[5..16], want);
    assert_eq!(m.cpu.cr, 0, "no record bit, no CR0");

    let mut m = machine(&[
        dform(28, 3, 5, 0x00f0),           // andi. r5, r3, 0xf0
        dform(29, 3, 5, 0x8000u16 as i32), // andis. r5, r3, 0x8000
        xform(28, 3, 5, 0) | RC,           // and. r5, r3, r0
        xform(954, 6, 7, 0),               // extsb r7, r6
        xform(922, 8, 9, 0),               // extsh r9, r8
        xform(26, 10, 11, 0),              // cntlzw r11, r10
        xform(26, 0, 12, 0),               // cntlzw r12, r0
    ]);
    m.cpu.gpr[3] = 0xf0f0_1234;
    m.cpu.gpr[6] = 0x80;
    m.cpu.gpr[8] = 0x7fff_8000;
    m.cpu.gpr[10] = 0x0001_0000;
    m.run(1);
    assert_eq!((m.cpu.gpr[5], m.cr0()), (0x30, 0b0100));
    m.run(1);
    assert_eq!((m.cpu.gpr[5], m.cr0()), (0x8000_0000, 0b1000));
    m.run(1);
    assert_eq!((m.cpu.gpr[5], m.cr0()), (0, 0b0010));
    m.run(4);
    assert_eq!(m.cpu.gpr[7], 0xffff_ff80);
    assert_eq!(m.cpu.gpr[9], 0xffff_8000);
    assert_eq!(m.cpu.gpr[11], 15);
    assert_eq!(m.cpu.gpr[12], 32);
}

#[test]
fn shifts() {
    let shift = |xo: u32, x: u32, n: u32| {
        let m = exec(&[xform(xo, 3, 5, 4)], |c| {
            c.gpr[3] = x;
            c.gpr[4] = n;
        });
        (m.cpu.gpr[5], m.cpu.xer & XER_CA != 0)
    };
    const SLW: u32 = 24;
    const SRW: u32 = 536;
    const SRAW: u32 = 792;
    assert_eq!(shift(SLW, 1, 31).0, 0x8000_0000);
    assert_eq!(shift(SLW, 1, 32).0, 0);
    assert_eq!(shift(SLW, 1, 63).0, 0);
    assert_eq!(shift(SLW, 1, 64).0, 1, "only the low six bits count");
    assert_eq!(shift(SRW, 0x8000_0000, 31).0, 1);
    assert_eq!(shift(SRW, 0x8000_0000, 32).0, 0);
    // CA: a negative value with one bits shifted out.
    assert_eq!(shift(SRAW, 0x8000_0001, 1), (0xc000_0000, true));
    assert_eq!(shift(SRAW, 0x8000_0000, 1), (0xc000_0000, false));
    assert_eq!(shift(SRAW, 0x8000_0000, 32), (0xffff_ffff, true));
    assert_eq!(shift(SRAW, 0x7fff_ffff, 32), (0, false));
    assert_eq!(shift(SRAW, 0x7fff_ffff, 4), (0x07ff_ffff, false));
    assert_eq!(shift(SRAW, 0x8000_0001, 0), (0x8000_0001, false));

    // srawi. r5, r3, 4
    let m = exec(&[xform(824, 3, 5, 4) | RC], |c| c.gpr[3] = -17i32 as u32);
    assert_eq!(m.cpu.gpr[5], -2i32 as u32);
    assert_ne!(m.cpu.xer & XER_CA, 0);
    assert_eq!(m.cr0(), 0b1000);
}

#[test]
fn rotates() {
    let rot = |op: u32, s: u32, a: u32, sh: u32, mb: u32, me: u32| {
        op << 26 | s << 21 | a << 16 | sh << 11 | mb << 6 | me << 1
    };
    let m = exec(
        &[
            rot(21, 3, 4, 8, 0, 31),       // rlwinm r4, r3, 8, 0, 31
            rot(21, 3, 5, 0, 24, 31),      // rlwinm r5, r3, 0, 24, 31
            rot(21, 3, 6, 4, 28, 3),       // rlwinm r6, r3, 4, 28, 3   (the mask wraps)
            rot(20, 3, 7, 16, 8, 15),      // rlwimi r7, r3, 16, 8, 15
            rot(23, 3, 8, 9, 0, 31),       // rlwnm r8, r3, r9, 0, 31
            rot(21, 3, 10, 1, 0, 30) | RC, // rlwinm. r10, r3, 1, 0, 30
        ],
        |c| {
            c.gpr[3] = 0x1234_5678;
            c.gpr[7] = 0xffff_ffff;
            c.gpr[9] = 36;
        },
    );
    assert_eq!(m.cpu.gpr[4], 0x3456_7812);
    assert_eq!(m.cpu.gpr[5], 0x78);
    assert_eq!(m.cpu.gpr[6], 0x2000_0001);
    assert_eq!(m.cpu.gpr[7], 0xff78_ffff);
    assert_eq!(m.cpu.gpr[8], 0x2345_6781);
    assert_eq!(m.cpu.gpr[10], 0x2468_acf0);
    assert_eq!(m.cr0(), 0b0100);
}

#[test]
fn compares_and_condition_register() {
    let mut m = machine(&[
        xform(0, 0, 3, 4),                // cmpw cr0, r3, r4
        xform(32, 1 << 2, 3, 4),          // cmplw cr1, r3, r4
        dform(11, 2 << 2, 3, -1),         // cmpwi cr2, r3, -1
        dform(10, 3 << 2, 4, 0xffff),     // cmplwi cr3, r4, 0xffff
        crop(257, 31, 0, 5),              // crand 31, 0, 5
        crop(193, 30, 0, 5),              // crxor 30, 0, 5
        crop(33, 29, 1, 2),               // crnor 29, 1, 2
        crop(289, 28, 0, 1),              // creqv 28, 0, 1
        crop(129, 27, 0, 1),              // crandc 27, 0, 1
        crop(417, 26, 1, 0),              // crorc 26, 1, 0
        crop(225, 25, 0, 5),              // crnand 25, 0, 5
        crop(449, 24, 1, 5),              // cror 24, 1, 5
        19 << 26 | 4 << 23 | 1 << 18,     // mcrf cr4, cr1
        xform(19, 5, 0, 0),               // mfcr r5
        xform(144, 6, 0, 0) | 0x81 << 12, // mtcrf 0x81, r6
        xform(512, 5 << 2, 0, 0),         // mcrxr cr5
    ]);
    m.cpu.gpr[3] = -1i32 as u32;
    m.cpu.gpr[4] = 1;
    m.cpu.gpr[6] = 0x1234_5678;
    m.run(4);
    assert_eq!(m.cpu.cr, 0x8428_0000);
    m.run(8);
    assert_eq!(m.cpu.cr, 0x8428_0095);
    m.run(2);
    assert_eq!(m.cpu.cr, 0x8428_4095);
    assert_eq!(m.cpu.gpr[5], 0x8428_4095);
    m.run(1);
    assert_eq!(m.cpu.cr, 0x1428_4098);
    m.cpu.xer = XER_SO | XER_CA | 0x7f;
    m.run(1);
    assert_eq!(m.cpu.cr, 0x1428_4a98);
    assert_eq!(m.cpu.xer, 0x7f);

    // Compares copy the summary overflow into the field.
    let m = exec(&[xform(0, 0, 3, 3)], |c| c.xer = XER_SO);
    assert_eq!(m.cr0(), 0b0011);
}

#[test]
fn branches() {
    // A counted loop.
    let mut m = machine(&[
        li(3, 0),
        li(4, 5),
        mtspr(9, 4),
        dform(14, 3, 3, 1), // addi r3, r3, 1
        bc(16, 0, -4),      // bdnz
        NOP,
    ]);
    m.run(3 + 5 * 2);
    assert_eq!((m.cpu.gpr[3], m.cpu.ctr, m.cpu.pc), (5, 0, BASE + 20));

    // Call and return.
    let mut m = machine(&[b(12, true), li(4, 1), b(12, false), li(3, 7), BLR, NOP]);
    m.run(5);
    assert_eq!(m.cpu.pc, BASE + 20);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4], m.cpu.lr), (7, 1, BASE + 4));

    // Conditions: beq taken, bne not.
    let mut m = machine(&[
        dform(11, 0, 3, 0), // cmpwi r3, 0
        bc(12, 2, 8),       // beq +8
        li(5, 1),
        bc(4, 2, 8), // bne +8
        li(6, 1),
        NOP,
    ]);
    m.run(4);
    assert_eq!((m.cpu.gpr[5], m.cpu.gpr[6], m.cpu.pc), (0, 1, BASE + 20));

    // Absolute, and through LR and CTR. blrl goes to the old LR.
    let mut m = machine(&[b(0x2000, false) | 2]);
    m.run(1);
    assert_eq!(m.cpu.pc, 0x2000);
    let mut m = machine(&[bclr(20, 0, true)]);
    m.cpu.lr = 0x3003;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.lr), (0x3000, BASE + 4));
    let mut m = machine(&[bcctr(20, 0)]);
    m.cpu.ctr = 0x4000;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.ctr), (0x4000, 0x4000));
    // bnectr: CTR is the target and is not counted down.
    let mut m = machine(&[bcctr(4, 2)]);
    m.cpu.ctr = 0x4000;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.ctr), (0x4000, 0x4000));

    // Count and condition together: BO 0 branches while CTR is not zero
    // and the bit is clear, BO 2 when CTR reaches zero.
    let taken = |bo: u32, ctr: u32, cr: u32| {
        let mut m = machine(&[bc(bo, 2, 16)]);
        m.cpu.ctr = ctr;
        m.cpu.cr = cr;
        m.run(1);
        (m.cpu.pc == BASE + 16, m.cpu.ctr)
    };
    assert_eq!(taken(0, 2, 0), (true, 1));
    assert_eq!(taken(0, 1, 0), (false, 0));
    assert_eq!(taken(0, 2, 0x2000_0000), (false, 1));
    assert_eq!(taken(2, 1, 0), (true, 0));
    assert_eq!(taken(2, 2, 0), (false, 1));
    assert_eq!(taken(10, 1, 0x2000_0000), (true, 0));
    // A conditional return not taken still links.
    let mut m = machine(&[bclr(12, 2, true)]);
    m.cpu.lr = 0x3000;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.lr), (BASE + 4, BASE + 4));
}

#[test]
fn loads_and_stores() {
    let mut m = machine(&[
        dform(36, 3, 4, 0),       // stw r3, 0(r4)
        dform(34, 5, 4, 0),       // lbz r5, 0(r4)
        dform(40, 6, 4, 2),       // lhz r6, 2(r4)
        dform(42, 7, 4, 4),       // lha r7, 4(r4)
        dform(37, 1, 1, -16),     // stwu r1, -16(r1)
        dform(38, 3, 4, 9),       // stb r3, 9(r4)
        dform(44, 3, 4, 10),      // sth r3, 10(r4)
        xform(23, 8, 4, 9),       // lwzx r8, r4, r9
        xform(55, 10, 11, 9),     // lwzux r10, r11, r9
        dform(32, 12, 0, 0x2000), // lwz r12, 0x2000(0)
        dform(35, 13, 11, 1),     // lbzu r13, 1(r11)
    ]);
    m.cpu.gpr[0] = 0xdead_0000; // never a base
    m.cpu.gpr[1] = 0x8000;
    m.cpu.gpr[3] = 0x1234_5678;
    m.cpu.gpr[4] = 0x2000;
    m.cpu.gpr[9] = 8;
    m.cpu.gpr[11] = 0x1ff8;
    m.ram.write16(0x2004, 0x8001);
    m.run(11);
    assert_eq!(m.ram.bytes(0x2000, 4), [0x12, 0x34, 0x56, 0x78]);
    assert_eq!(m.cpu.gpr[5], 0x12);
    assert_eq!(m.cpu.gpr[6], 0x5678);
    assert_eq!(m.cpu.gpr[7], 0xffff_8001);
    assert_eq!(m.cpu.gpr[1], 0x7ff0);
    assert_eq!(m.ram.read32(0x7ff0), 0x8000);
    assert_eq!(m.ram.bytes(0x2008, 4), [0, 0x78, 0x56, 0x78]);
    assert_eq!(m.cpu.gpr[8], 0x0078_5678);
    assert_eq!((m.cpu.gpr[10], m.cpu.gpr[11]), (0x1234_5678, 0x2001));
    assert_eq!(m.cpu.gpr[12], 0x1234_5678);
    assert_eq!(m.cpu.gpr[13], 0x34);
}

#[test]
fn byte_reversed_and_multiple() {
    let mut m = machine(&[
        xform(790, 5, 0, 4),  // lhbrx r5, 0, r4
        xform(534, 6, 0, 4),  // lwbrx r6, 0, r4
        xform(918, 3, 4, 9),  // sthbrx r3, r4, r9
        xform(662, 3, 4, 10), // stwbrx r3, r4, r10
        dform(47, 29, 4, 32), // stmw r29, 32(r4)
        dform(46, 30, 4, 32), // lmw r30, 32(r4)
    ]);
    m.cpu.gpr[3] = 0xaabb_ccdd;
    m.cpu.gpr[4] = 0x2000;
    m.cpu.gpr[9] = 8;
    m.cpu.gpr[10] = 12;
    m.cpu.gpr[29] = 29;
    m.cpu.gpr[30] = 30;
    m.cpu.gpr[31] = 31;
    m.ram.write32(0x2000, 0x1234_5678);
    m.run(6);
    assert_eq!(m.cpu.gpr[5], 0x3412);
    assert_eq!(m.cpu.gpr[6], 0x7856_3412);
    assert_eq!(m.ram.bytes(0x2008, 2), [0xdd, 0xcc]);
    assert_eq!(m.ram.bytes(0x200c, 4), [0xdd, 0xcc, 0xbb, 0xaa]);
    assert_eq!(m.ram.read32(0x2028), 31);
    // lmw from r30 read what stmw wrote from r29.
    assert_eq!((m.cpu.gpr[30], m.cpu.gpr[31]), (29, 30));
}

#[test]
fn string_moves() {
    let mut m = machine(&[
        xform(597, 5, 4, 7),  // lswi r5, r4, 7
        xform(725, 5, 8, 6),  // stswi r5, r8, 6
        xform(597, 31, 4, 8), // lswi r31, r4, 8     (wraps to r0)
        xform(533, 9, 0, 4),  // lswx r9, 0, r4      (XER says 3 bytes)
        xform(661, 5, 8, 10), // stswx r5, r8, r10
    ]);
    m.cpu.gpr[4] = 0x2000;
    m.cpu.gpr[6] = 0xffff_ffff;
    m.cpu.gpr[8] = 0x3000;
    m.cpu.gpr[10] = 0x10;
    m.cpu.xer = 3;
    for i in 0..8 {
        m.ram.write8(0x2000 + i, i as u8 + 1);
    }
    m.run(5);
    assert_eq!((m.cpu.gpr[5], m.cpu.gpr[6]), (0x0102_0304, 0x0506_0700));
    assert_eq!(m.ram.bytes(0x3000, 8), [1, 2, 3, 4, 5, 6, 0, 0]);
    assert_eq!((m.cpu.gpr[31], m.cpu.gpr[0]), (0x0102_0304, 0x0506_0708));
    assert_eq!(m.cpu.gpr[9], 0x0102_0300);
    assert_eq!(m.ram.bytes(0x3010, 4), [1, 2, 3, 0]);
}

#[test]
fn reservation() {
    let mut m = machine(&[
        xform(20, 5, 0, 4),       // lwarx r5, 0, r4
        xform(150, 6, 0, 4) | RC, // stwcx. r6, 0, r4
        xform(150, 7, 0, 4) | RC, // stwcx. r7, 0, r4
    ]);
    m.cpu.gpr[4] = 0x2000;
    m.cpu.gpr[6] = 66;
    m.cpu.gpr[7] = 77;
    m.ram.write32(0x2000, 55);
    m.run(2);
    assert_eq!((m.cpu.gpr[5], m.ram.read32(0x2000), m.cr0()), (55, 66, 0b0010));
    m.run(1);
    assert_eq!((m.ram.read32(0x2000), m.cr0()), (66, 0), "no reservation, no store");
}

#[test]
fn cache_block_zero() {
    let mut m = machine(&[xform(1014, 0, 0, 4), xform(86, 0, 0, 4), xform(982, 0, 0, 4)]);
    m.cpu.gpr[4] = 0x2024;
    for i in 0..0x60 {
        m.ram.write8(0x2000 + i, 0xff);
    }
    m.run(3);
    assert!(m.ram.bytes(0x2000, 0x20).iter().all(|&b| b == 0xff));
    assert!(m.ram.bytes(0x2020, 0x20).iter().all(|&b| b == 0));
    assert!(m.ram.bytes(0x2040, 0x20).iter().all(|&b| b == 0xff));
}

#[test]
fn float_loads_stores_and_arithmetic() {
    let mut m = machine(&[
        dform(48, 1, 4, 0),        // lfs f1, 0(r4)
        dform(50, 2, 4, 8),        // lfd f2, 8(r4)
        fform(63, 21, 3, 1, 2, 0), // fadd f3, f1, f2
        fform(59, 25, 5, 1, 0, 2), // fmuls f5, f1, f2
        fform(63, 29, 6, 1, 3, 2), // fmadd f6, f1, f2, f3    f1*f2 + f3
        fform(63, 30, 7, 1, 3, 2), // fnmsub f7, f1, f2, f3   -(f1*f2 - f3)
        fform(63, 20, 8, 1, 2, 0), // fsub f8, f1, f2
        dform(52, 3, 4, 16),       // stfs f3, 16(r4)
        dform(54, 3, 4, 24),       // stfd f3, 24(r4)
        fform(63, 15, 9, 0, 3, 0), // fctiwz f9, f3
        xform(983, 9, 4, 9),       // stfiwx f9, r4, r9
        dform(49, 10, 4, 4),       // lfsu f10, 4(r4)
    ]);
    m.cpu.gpr[4] = 0x2000;
    m.cpu.gpr[9] = 32;
    m.ram.write32(0x2000, 1.5f32.to_bits());
    m.ram.write32(0x2004, (-0.75f32).to_bits());
    m.ram.write64(0x2008, f(2.25));
    m.run(12);
    assert_eq!(m.cpu.fpr[1], f(1.5));
    assert_eq!(m.cpu.fpr[2], f(2.25));
    assert_eq!(m.cpu.fpr[3], f(3.75));
    assert_eq!(m.cpu.fpr[5], f(3.375));
    assert_eq!(m.cpu.fpr[6], f(7.125));
    assert_eq!(m.cpu.fpr[7], f(0.375));
    assert_eq!(m.cpu.fpr[8], f(-0.75));
    assert_eq!(m.ram.read32(0x2010), 3.75f32.to_bits());
    assert_eq!(m.ram.read64(0x2018), f(3.75));
    assert_eq!(m.cpu.fpr[9] as u32, 3);
    assert_eq!(m.ram.read32(0x2020), 3);
    assert_eq!((m.cpu.fpr[10], m.cpu.gpr[4]), (f(-0.75), 0x2004));
    // The class of the last arithmetic result (f8, a negative number).
    assert_eq!(m.cpu.fpscr() >> 12 & 0x1f, 0x08);
    assert_eq!(m.cpu.diag, Diag::default());
}

#[test]
fn float_moves_selects_and_rounds() {
    let mut m = machine(&[
        fform(63, 40, 3, 0, 1, 0),   // fneg f3, f1
        fform(63, 264, 4, 0, 3, 0),  // fabs f4, f3
        fform(63, 136, 5, 0, 1, 0),  // fnabs f5, f1
        fform(63, 72, 6, 0, 5, 0),   // fmr f6, f5
        fform(63, 23, 7, 1, 2, 3),   // fsel f7, f1, f3, f2    f1 >= 0 ? f3 : f2
        fform(63, 23, 8, 5, 2, 3),   // fsel f8, f5, f3, f2
        fform(63, 12, 9, 0, 10, 0),  // frsp f9, f10
        fform(63, 14, 11, 0, 12, 0), // fctiw f11, f12
        fform(59, 24, 13, 0, 2, 0),  // fres f13, f2
        fform(63, 26, 14, 0, 2, 0),  // frsqrte f14, f2
    ]);
    m.cpu.fpr[1] = f(1.5);
    m.cpu.fpr[2] = f(4.0);
    m.cpu.fpr[10] = f(1.0 + 2f64.powi(-30));
    m.cpu.fpr[12] = f(2.5);
    m.run(10);
    assert_eq!(m.cpu.fpr[3], f(-1.5));
    assert_eq!(m.cpu.fpr[4], f(1.5));
    assert_eq!(m.cpu.fpr[5], f(-1.5));
    assert_eq!(m.cpu.fpr[6], f(-1.5));
    assert_eq!(m.cpu.fpr[7], f(-1.5));
    assert_eq!(m.cpu.fpr[8], f(4.0));
    assert_eq!(m.cpu.fpr[9], f(1.0));
    assert_eq!(m.cpu.fpr[11] as u32, 2, "to nearest, ties to even");
    assert_eq!(m.cpu.fpr[13], f(0.25));
    assert_eq!(m.cpu.fpr[14], f(0.5));
    assert_eq!(m.cpu.diag.estimates, 2);

    // fctiw follows the rounding mode: toward +infinity here.
    let m = exec(&[fform(63, 14, 11, 0, 12, 0)], |c| {
        c.set_fpscr(2);
        c.fpr[12] = f(2.5);
    });
    assert_eq!(m.cpu.fpr[11] as u32, 3);
}

#[test]
fn float_compares_and_flags() {
    let mut m = machine(&[
        fform(63, 0, 0, 1, 2, 0),       // fcmpu cr0, f1, f2
        fform(63, 32, 1 << 2, 2, 1, 0), // fcmpo cr1, f2, f1
        fform(63, 0, 2 << 2, 1, 3, 0),  // fcmpu cr2, f1, f3 (a NaN)
        fform(63, 18, 4, 1, 5, 0) | RC, // fdiv. f4, f1, f5   (by zero)
        fform(63, 21, 6, 4, 7, 0),      // fadd f6, f4, f7    (inf - inf)
    ]);
    m.cpu.fpr[1] = f(1.0);
    m.cpu.fpr[2] = f(2.0);
    m.cpu.fpr[3] = fp::QNAN;
    m.cpu.fpr[7] = f(f64::NEG_INFINITY);
    m.run(3);
    assert_eq!(m.cpu.cr >> 20, 0x841);
    assert_eq!(m.cpu.fpscr(), 0x1000, "unordered in FPCC, nothing raised");
    m.run(1);
    assert_eq!(m.cpu.fpr[4], f(f64::INFINITY));
    assert_eq!(m.cpu.fpscr(), fp::FX | fp::ZX | 0x5000);
    // CR1 takes FX, FEX, VX and OX.
    assert_eq!(m.cpu.cr >> 24 & 0xf, 0b1000);
    m.run(1);
    assert_eq!(m.cpu.fpr[6], fp::QNAN);
    assert_eq!(m.cpu.fpscr(), fp::FX | fp::VX | fp::ZX | fp::VXISI | 0x11000);
}

#[test]
fn fpscr_instructions() {
    let mut m = machine(&[
        fform(63, 38, 5, 0, 0, 0),                       // mtfsb1 5   (ZX)
        fform(63, 38, 27, 0, 0, 0),                      // mtfsb1 27  (ZE)
        fform(63, 64, 3 << 2, 1 << 2, 0, 0),             // mcrfs cr3, cr1
        fform(63, 64, 4 << 2, 0, 0, 0),                  // mcrfs cr4, cr0
        fform(63, 70, 27, 0, 0, 0),                      // mtfsb0 27
        63 << 26 | 0xff << 17 | 1 << 11 | 711 << 1,      // mtfsf 0xff, f1
        fform(63, 583, 2, 0, 0, 0),                      // mffs f2
        63 << 26 | 7 << 23 | 0x9 << 12 | 134 << 1,       // mtfsfi cr7, 9
        63 << 26 | 0x80 << 17 | 3 << 11 | 711 << 1 | RC, // mtfsf. 0x80, f3
    ]);
    m.cpu.fpr[1] = 0xffff_ffff;
    m.run(2);
    assert_eq!(m.cpu.fpscr(), fp::FX | fp::FEX | fp::ZX | 0x10);
    m.run(1);
    assert_eq!(m.cpu.cr >> 16 & 0xf, 0b0100);
    assert_eq!(m.cpu.fpscr(), fp::FX | 0x10, "the copied exception bit clears");
    m.run(2);
    assert_eq!(m.cpu.cr >> 12 & 0xf, 0b1000);
    assert_eq!(m.cpu.fpscr(), 0);
    m.run(2);
    // Every bit but the reserved one; FEX and VX follow from the rest.
    assert_eq!(m.cpu.fpscr(), 0xffff_f7ff);
    assert_eq!(m.cpu.fpr[2] as u32, 0xffff_f7ff);
    m.run(1);
    assert_eq!(m.cpu.fpscr(), 0xffff_f7f9);
    // Field 0 from zero: FX and OX clear, FEX and VX stay (still raised).
    m.run(1);
    assert_eq!(m.cpu.fpscr(), 0x6fff_f7f9);
    assert_eq!(m.cpu.cr >> 24 & 0xf, 0b0110);
}

#[test]
fn rounding_mode_is_counted_not_applied() {
    let m = exec(&[fform(63, 21, 3, 1, 2, 0)], |c| {
        c.set_fpscr(1);
        c.fpr[1] = f(1.0);
        c.fpr[2] = f(2f64.powi(-60));
    });
    assert_eq!(m.cpu.fpr[3], f(1.0));
    assert_eq!(m.cpu.diag.directed_rounding, 1);
}

#[test]
fn floating_point_unavailable() {
    let mut m = machine(&[NOP, dform(50, 2, 4, 8)]);
    m.cpu.msr = MSR_EE;
    m.run(2);
    assert_eq!(m.cpu.pc, vector::FP_UNAVAILABLE);
    assert_eq!(m.cpu.srr0, BASE + 4);
    assert_eq!(m.cpu.srr1, MSR_EE);
    assert_eq!(m.cpu.msr, 0);
}

#[test]
fn system_call_and_return() {
    let mut m = machine(&[SC, li(3, 1)]);
    m.ram.load(vector::SYSTEM_CALL, &[li(4, 2), RFI]);
    let msr = MSR_EE | MSR_FP | MSR_RI | MSR_ME;
    m.cpu.msr = msr;
    m.run(1);
    assert_eq!(m.cpu.pc, vector::SYSTEM_CALL);
    assert_eq!((m.cpu.srr0, m.cpu.srr1), (BASE + 4, msr));
    assert_eq!(m.cpu.msr, MSR_ME, "everything but ME, ILE and IP clears");
    m.run(2);
    assert_eq!((m.cpu.pc, m.cpu.msr), (BASE + 4, msr));
    m.run(1);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4]), (1, 2));

    // With the prefix bit, vectors are at 0xFFFn_nnnn.
    let mut m = machine(&[SC]);
    m.cpu.msr = MSR_IP;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.msr), (0xfff0_0c00, MSR_IP));
}

#[test]
fn external_interrupt() {
    let mut m = machine(&[NOP; 8]);
    m.ram.load(vector::EXTERNAL, &[NOP; 4]);
    m.cpu.set_irq(true);
    m.run(2);
    assert_eq!(m.cpu.pc, BASE + 8, "masked while MSR[EE] is clear");
    m.cpu.msr |= MSR_EE;
    m.run(1);
    // Taken before the next instruction; the handler's first one ran.
    assert_eq!(m.cpu.srr0, BASE + 8);
    assert_eq!(m.cpu.srr1, MSR_FP | MSR_EE);
    assert_eq!(m.cpu.pc, vector::EXTERNAL + 4);
    assert_eq!(m.cpu.msr & MSR_EE, 0);
    // The line is still up, but the handler runs with interrupts off.
    m.run(2);
    assert_eq!(m.cpu.pc, vector::EXTERNAL + 12);
}

#[test]
fn decrementer() {
    let mut m = machine(&[NOP; 64]);
    m.ram.load(vector::DECREMENTER, &[NOP; 4]);
    m.cpu.set_timebase_period(4);
    m.cpu.msr = MSR_EE;
    m.cpu.set_dec(2);
    // Two ticks to zero and one more to pass it: 12 instructions.
    m.run(11);
    assert_eq!(m.cpu.pc, BASE + 44);
    assert_eq!(m.cpu.dec(), 0);
    m.run(1);
    assert_eq!(m.cpu.dec(), 0xffff_ffff);
    assert_eq!(m.cpu.srr0, BASE + 44);
    assert_eq!(m.cpu.pc, vector::DECREMENTER + 4);
    assert_eq!(m.cpu.timebase(), 3);

    // It waits for MSR[EE], and is raised once.
    let mut m = machine(&[NOP; 64]);
    m.ram.load(vector::DECREMENTER, &[NOP; 4]);
    m.cpu.msr = 0;
    m.cpu.set_dec(0);
    m.run(8);
    assert_eq!(m.cpu.pc, BASE + 32);
    m.cpu.msr = MSR_EE;
    m.run(1);
    assert_eq!(m.cpu.srr0, BASE + 32);
    m.cpu.msr = MSR_EE;
    m.run(2);
    assert_eq!(m.cpu.pc, vector::DECREMENTER + 12);

    // A write that sets the top bit raises it too.
    let mut m = machine(&[mtspr(22, 3), NOP]);
    m.ram.load(vector::DECREMENTER, &[NOP; 4]);
    m.cpu.msr = MSR_EE;
    m.cpu.set_dec(0x100);
    m.cpu.gpr[3] = 0x8000_0000;
    m.run(2);
    assert_eq!(m.cpu.srr0, BASE + 4);
}

#[test]
fn time_base() {
    let mut m = machine(&[
        mtspr(285, 4), // mtspr tbu, r4
        mtspr(284, 3), // mtspr tbl, r3
        NOP,
        NOP,
        xform(371, 5, 12, 8), // mftb r5
        xform(371, 6, 13, 8), // mftbu r6
    ]);
    m.cpu.set_timebase_period(2);
    m.cpu.gpr[3] = 0xffff_ffff;
    m.cpu.gpr[4] = 7;
    m.run(6);
    // The lower half is written at the first tick and read at the second:
    // it has wrapped, and carried into the upper half.
    assert_eq!(m.cpu.gpr[5], 0);
    assert_eq!(m.cpu.gpr[6], 8);
}

#[test]
fn privileged_instructions_in_user_mode() {
    for word in [
        xform(83, 3, 0, 0),  // mfmsr
        xform(146, 3, 0, 0), // mtmsr
        RFI,
        mfspr(3, 26),        // srr0
        mtspr(1008, 3),      // hid0
        xform(595, 3, 0, 0), // mfsr
        xform(306, 0, 0, 3), // tlbie
        xform(470, 0, 0, 3), // dcbi
    ] {
        let mut m = machine(&[word]);
        m.cpu.msr = MSR_PR;
        m.run(1);
        assert_eq!(m.cpu.pc, vector::PROGRAM, "{word:08x}");
        assert_eq!(m.cpu.srr0, BASE);
        assert_eq!(m.cpu.srr1, MSR_PR | 1 << 18);
    }
    // LR, CTR and XER are everyone's.
    let m = exec(&[mtspr(8, 3), mfspr(4, 8), mtspr(9, 3), mtspr(1, 3)], |c| {
        c.msr = MSR_PR;
        c.gpr[3] = 0xffff_ffff;
    });
    assert_eq!((m.cpu.gpr[4], m.cpu.ctr, m.cpu.xer), (0xffff_ffff, 0xffff_ffff, 0xe000_007f));
}

#[test]
fn traps() {
    let twi = |to: u32, a: u32, imm: i32| dform(3, to, a, imm);
    let traps = |word: u32, x: u32, y: u32| {
        let mut m = machine(&[word]);
        m.cpu.gpr[3] = x;
        m.cpu.gpr[4] = y;
        m.run(1);
        if m.cpu.pc == vector::PROGRAM {
            assert_eq!((m.cpu.srr0, m.cpu.srr1), (BASE, MSR_FP | 1 << 17));
            true
        } else {
            assert_eq!(m.cpu.pc, BASE + 4);
            false
        }
    };
    assert!(traps(twi(31, 0, 0), 0, 0));
    assert!(traps(twi(4, 3, 5), 5, 0));
    assert!(!traps(twi(4, 3, 5), 6, 0));
    assert!(traps(twi(16, 3, 0), -1i32 as u32, 0), "less than, signed");
    assert!(!traps(twi(2, 3, 1), 1, 0));
    assert!(traps(twi(1, 3, 0), -1i32 as u32, 0), "greater than, unsigned");
    let tw = |to: u32| xform(4, to, 3, 4);
    assert!(traps(tw(8), 5, 3));
    assert!(!traps(tw(8), 3, 5));
    assert!(traps(tw(2), 3, 0xffff_fff0));
    assert!(!traps(tw(16), 3, 0xffff_fff0));
}

#[test]
fn what_is_not_modelled_stops() {
    let mut m = machine(&[0]);
    assert_eq!(m.cpu.step(&mut m.ram), Err(Stop::Illegal { pc: BASE, word: 0 }));
    assert_eq!(m.cpu.pc, BASE);

    // Or takes the chip's program exception when asked to.
    let mut m = machine(&[0]);
    m.cpu.illegal_traps = true;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.srr0, m.cpu.srr1), (vector::PROGRAM, BASE, MSR_FP | 1 << 19));

    let mut m = machine(&[]);
    m.cpu.pc = 0x7000_0000;
    assert_eq!(m.cpu.step(&mut m.ram), Err(Stop::Fetch { pc: 0x7000_0000 }));

    // Little-endian mode, external control, a direct-store segment.
    let unimplemented = |word: u32, setup: fn(&mut Cpu)| {
        let mut m = machine(&[word]);
        setup(&mut m.cpu);
        let stop = m.cpu.step(&mut m.ram);
        assert!(matches!(stop, Err(Stop::Unimplemented { pc: BASE, .. })), "{stop:?}");
    };
    unimplemented(xform(146, 3, 0, 0), |c| c.gpr[3] = MSR_LE);
    unimplemented(xform(310, 3, 0, 4), |_| {});
    unimplemented(dform(32, 5, 0, 0x2000), |c| {
        c.msr = MSR_DR;
        c.sr[0] = 0x8000_0000;
    });
}

#[test]
fn special_purpose_registers() {
    // Each register the 603e has holds what is written, with these
    // exceptions.
    let masked = |n: u32, v: u32| match n {
        1 => v & 0xe000_007f, // XER's bits
        287 => PVR_603E,      // read-only
        1009 => 0,            // HID1, read-only
        _ => v,
    };
    for n in (0..1024).filter(|&n| spr_name(n).is_some() && n != 284 && n != 285) {
        let mut m = machine(&[mtspr(n, 3), mfspr(4, n)]);
        m.cpu.set_timebase_period(1000);
        m.cpu.gpr[3] = 0x9abc_def0 ^ n;
        m.run(2);
        assert_eq!(m.cpu.gpr[4], masked(n, 0x9abc_def0 ^ n), "{}", spr_name(n).unwrap());
        assert!(m.cpu.diag.unknown_spr.is_empty());
    }
    // The BATs are four pairs, upper then lower.
    let m = exec(&[mtspr(531, 3), mtspr(540, 3)], |c| c.gpr[3] = 5);
    assert_eq!((m.cpu.ibat[1][1], m.cpu.dbat[2][0]), (5, 5));
    // One the 603e has not: read as zero, written nowhere, and noted.
    let m = exec(&[mtspr(1023, 3), mfspr(4, 1023)], |c| {
        c.gpr[3] = 5;
        c.gpr[4] = 5;
    });
    assert_eq!(m.cpu.gpr[4], 0);
    assert_eq!(m.cpu.diag.unknown_spr.iter().collect::<Vec<_>>(), [&1023]);
}

#[test]
fn segment_registers() {
    let m = exec(
        &[
            xform(210, 3, 5, 0), // mtsr 5, r3
            xform(595, 6, 5, 0), // mfsr r6, 5
            xform(242, 3, 0, 4), // mtsrin r3, r4
            xform(659, 7, 0, 4), // mfsrin r7, r4
        ],
        |c| {
            c.gpr[3] = 0x1234;
            c.gpr[4] = 0xa000_0000;
        },
    );
    assert_eq!((m.cpu.sr[5], m.cpu.sr[10]), (0x1234, 0x1234));
    assert_eq!((m.cpu.gpr[6], m.cpu.gpr[7]), (0x1234, 0x1234));
}

#[test]
fn block_address_translation() {
    let mut m = machine(&[
        dform(32, 5, 3, 0x2000), // lwz r5, 0x2000(r3)
        dform(32, 6, 4, 0x2000), // lwz r6, 0x2000(r4)
        dform(36, 5, 3, 0x2004), // stw r5, 0x2004(r3)
        dform(36, 5, 4, 0x2004), // stw r5, 0x2004(r4)     read-only: DSI
    ]);
    m.ram.load(vector::DSI, &[NOP]);
    m.cpu.msr = MSR_DR;
    m.cpu.gpr[3] = 0x8000_0000;
    m.cpu.gpr[4] = 0x9abc_0000;
    // 128 KB at 0x8000_0000 to 0x0004_0000, read and write, supervisor.
    m.cpu.dbat[0] = [0x8000_0002, 0x0004_0002];
    // 256 MB at 0x9000_0000 to 0, read only.
    m.cpu.dbat[3] = [0x9000_1ffe, 0x0000_0001];
    m.ram.write32(0x4_2000, 0x1111_1111);
    m.ram.write32(0xc_2000, 0x2222_2222);
    m.run(3);
    assert_eq!(m.cpu.gpr[5], 0x1111_1111);
    assert_eq!(m.cpu.gpr[6], 0x2222_2222);
    assert_eq!(m.ram.read32(0x4_2004), 0x1111_1111);
    m.run(1);
    assert_eq!(m.cpu.pc, vector::DSI);
    assert_eq!(m.cpu.srr0, BASE + 12);
    assert_eq!(m.cpu.dar, 0x9abc_2004);
    assert_eq!(m.cpu.dsisr, 0x0a00_0000);
    assert_eq!(m.ram.read32(0xc_2004), 0);
    // The exception turned translation off.
    assert_eq!(m.cpu.msr & MSR_DR, 0);

    // No access at all: a load faults, without the store bit.
    let mut m = machine(&[dform(32, 5, 3, 0)]);
    m.cpu.msr = MSR_DR;
    m.cpu.gpr[3] = 0x8000_0000;
    m.cpu.dbat[1] = [0x8000_0002, 0];
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.dar, m.cpu.dsisr), (vector::DSI, 0x8000_0000, 0x0800_0000));

    // A block valid for user mode only does not map the supervisor's
    // access, which goes on to the TLB (and misses).
    let mut m = machine(&[dform(32, 5, 3, 0)]);
    m.cpu.msr = MSR_DR;
    m.cpu.gpr[3] = 0x8000_0000;
    m.cpu.dbat[1] = [0x8000_0001, 2];
    m.run(1);
    assert_eq!(m.cpu.pc, vector::DTLB_LOAD_MISS);
    let mut m = machine(&[dform(32, 5, 3, 0)]);
    m.cpu.msr = MSR_DR | MSR_PR;
    m.cpu.gpr[3] = 0x8000_0000;
    m.cpu.dbat[1] = [0x8000_0001, 2];
    m.run(1);
    assert_eq!(m.cpu.pc, BASE + 4);
}

#[test]
fn instruction_address_translation() {
    // Code at 0xC000_1000 runs from the RAM at 0x0000_1000.
    let mut m = machine(&[li(3, 1), li(4, 2)]);
    m.cpu.msr = MSR_IR;
    m.cpu.pc = 0xc000_0000 + BASE;
    m.cpu.ibat[2] = [0xc000_0002, 0x0000_0002];
    m.run(2);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4], m.cpu.pc), (1, 2, 0xc000_1008));
    // No access: the instruction storage exception.
    m.cpu.ibat[2] = [0xc000_0002, 0];
    m.cpu.pc = 0xc000_1000;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.srr0, m.cpu.srr1), (vector::ISI, 0xc000_1000, 0x0800_0000 | MSR_IR));
}

#[test]
fn power_saving_waits_for_an_interrupt() {
    let mut m = machine(&[xform(146, 3, 0, 0), li(4, 1), NOP]);
    m.ram.load(vector::EXTERNAL, &[NOP; 2]);
    m.cpu.hid0 = 0x0080_0000; // doze
    m.cpu.gpr[3] = MSR_POW | MSR_EE;
    m.run(1);
    assert!(m.cpu.waiting);
    m.run(100);
    assert_eq!((m.cpu.pc, m.cpu.gpr[4], m.cpu.icount), (BASE + 4, 0, 101));
    m.cpu.set_irq(true);
    m.run(1);
    assert!(!m.cpu.waiting);
    assert_eq!(m.cpu.srr0, BASE + 4);
    // SRR1 does not keep POW, so the handler's rfi does not stop again.
    assert_eq!(m.cpu.srr1, MSR_EE);
    assert_eq!(m.cpu.msr, 0);

    // With no mode chosen in HID0 the bit does nothing.
    let mut m = machine(&[xform(146, 3, 0, 0), li(4, 1)]);
    m.cpu.gpr[3] = MSR_POW;
    m.run(2);
    assert_eq!(m.cpu.gpr[4], 1);
}

#[test]
fn save_state_round_trip() {
    let program = [
        li(3, 0),
        li(4, 9),
        mtspr(9, 4),
        dform(14, 3, 3, 3),        // addi r3, r3, 3
        dform(48, 1, 0, 0x2000),   // lfs f1, 0x2000(0)
        fform(63, 21, 2, 2, 1, 0), // fadd f2, f2, f1
        mtspr(22, 3),              // mtspr dec, r3
        bc(16, 0, -16),            // bdnz
        NOP,
    ];
    let mut a = machine(&program);
    a.ram.write32(0x2000, 0.1f32.to_bits());
    a.cpu.set_timebase_period(3);
    a.cpu.set_irq(true);
    a.run(20);
    let saved = state::to_bytes(&a.cpu);

    let mut b = machine(&program);
    b.ram.write32(0x2000, 0.1f32.to_bits());
    let mut reader = state::Reader::new(&saved);
    state::State::load(&mut b.cpu, &mut reader).unwrap();
    assert!(reader.done());
    assert_eq!(state::to_bytes(&b.cpu), saved);
    assert!(b.cpu.irq());

    a.run(29);
    b.run(29);
    assert_eq!(state::to_bytes(&b.cpu), state::to_bytes(&a.cpu));
    assert_eq!((a.cpu.dec(), a.cpu.timebase()), (b.cpu.dec(), b.cpu.timebase()));
    assert_eq!(a.cpu.gpr[3], 27);
    assert_eq!(a.cpu.pc, BASE + 36);
}

// The software table search registers.
const DMISS: u32 = 976;
const IMISS: u32 = 980;
const RPA: u32 = 982;
const SRR1: u32 = 27;

/// A TLB miss handler as the 603e's manual outlines one, for a flat
/// address space: the page maps to itself with `pte_bits`. It counts its
/// runs in the word at 0x3000 and uses only r0-r3, which are the
/// temporary registers while it runs.
fn miss_handler(miss: u32, pte_bits: i32, instruction: bool) -> Vec<u32> {
    vec![
        mfspr(1, miss),
        (21 << 26) | (1 << 21) | (3 << 16) | (19 << 1), // rlwinm r3, r1, 0, 0, 19
        dform(24, 3, 3, pte_bits),                      // ori r3, r3, pte_bits
        mtspr(RPA, 3),
        dform(32, 2, 0, 0x3000), // lwz r2, 0x3000(0)
        dform(14, 2, 2, 1),      // addi r2, r2, 1
        dform(36, 2, 0, 0x3000), // stw r2, 0x3000(0)
        dform(11, 0, 2, 0),      // cmpwi r2, 0      (CR0 is the handler's to use)
        mfspr(3, SRR1),
        xform(144, 3, 0, 0) | (0x80 << 12), // mtcrf 0x80, r3  (and to put back)
        xform(if instruction { 1010 } else { 978 }, 0, 0, 1), // tlbli r1 / tlbld r1
        RFI,
    ]
}

/// The handlers' length in instructions.
const HANDLER: u64 = 12;

/// A machine with data translation on, no BATs, and handlers that map
/// pages to themselves: loads without the changed bit, stores with it.
fn paged(program: &[u32]) -> M {
    let mut m = machine(program);
    m.ram.load(vector::DTLB_LOAD_MISS, &miss_handler(DMISS, 0x102, false));
    m.ram.load(vector::DTLB_STORE_MISS, &miss_handler(DMISS, 0x182, false));
    m.cpu.msr = MSR_DR;
    m.cpu.sr[0] = 0x123;
    m
}

#[test]
fn tlb_miss_and_reload() {
    let mut m = paged(&[
        dform(32, 5, 4, 0x2000), // lwz r5, 0x2000(r4)
        dform(36, 5, 4, 0x2004), // stw r5, 0x2004(r4)
        dform(32, 6, 4, 0x2004), // lwz r6, 0x2004(r4)
    ]);
    m.cpu.sdr1 = 0x0030_0000;
    m.cpu.gpr[..4].copy_from_slice(&[0xa0, 0xa1, 0xa2, 0xa3]);
    m.cpu.gpr[4] = 0x0010_0000;
    m.cpu.cr = 0x4000_0000;
    m.ram.write32(0x10_2000, 0x5555_aaaa);

    // The load misses: nothing is in the TLB.
    m.run(1);
    assert_eq!(m.cpu.pc, vector::DTLB_LOAD_MISS);
    assert_eq!(m.cpu.msr, MSR_TGPR, "translation is off in the handler");
    assert_eq!(m.cpu.srr0, BASE);
    // CR0, no key, a load, the first way; and the MSR as it was.
    assert_eq!(m.cpu.srr1, 0x4000_0000 | MSR_DR);
    let [dmiss, dcmp, hash1, hash2, ..] = m.cpu.tlb_regs;
    assert_eq!(dmiss, 0x10_2000);
    // Valid, the segment's VSID, and the page index's top six bits.
    assert_eq!(dcmp, 0x8000_0000 | 0x123 << 7);
    // VSID xor page index is 0x21: the group at 64 times that, and the
    // secondary one at its complement's ten low bits.
    assert_eq!((hash1, hash2), (0x0030_0840, 0x0030_f780));
    assert_eq!(m.cpu.gpr[..4], [0; 4], "the temporary registers");

    // The handler loads the entry and the load runs again.
    m.run(HANDLER + 1);
    assert_eq!(m.cpu.gpr[5], 0x5555_aaaa);
    assert_eq!(m.cpu.gpr[..4], [0xa0, 0xa1, 0xa2, 0xa3]);
    assert_eq!((m.cpu.cr, m.cpu.msr), (0x4000_0000, MSR_DR));
    assert_eq!(m.cpu.dtlb.sets[2][0].pte, 0x10_2102);

    // The store finds the entry, but its changed bit is clear: the store
    // miss, naming that entry's way so the reload replaces it.
    m.run(1);
    assert_eq!(m.cpu.pc, vector::DTLB_STORE_MISS);
    assert_eq!(m.cpu.srr1, 0x4000_0000 | 1 << 16 | MSR_DR);
    m.run(HANDLER + 1);
    assert_eq!(m.ram.read32(0x10_2004), 0x5555_aaaa);
    assert_eq!(m.cpu.dtlb.sets[2][0].pte, 0x10_2182);
    assert!(!m.cpu.dtlb.sets[2][1].valid);

    // And then nothing misses.
    m.run(1);
    assert_eq!((m.cpu.gpr[6], m.cpu.pc), (0x5555_aaaa, BASE + 12));
    assert_eq!(m.ram.read32(0x3000), 2);
}

#[test]
fn tlb_replacement_and_invalidation() {
    // Three pages of one set (their indices differ by 32), as A B A C A B.
    let load = |r: u32| dform(32, 5, r, 0);
    let mut m = paged(&[
        load(6),
        load(7),
        load(6),
        load(8),
        load(6),
        load(7),
        xform(306, 0, 0, 6), // tlbie r6
        load(6),
    ]);
    m.cpu.gpr[6] = 0x10_2000;
    m.cpu.gpr[7] = 0x12_2000;
    m.cpu.gpr[8] = 0x14_2000;
    let misses = |m: &mut M| m.ram.read32(0x3000);
    // A and B fill the set.
    m.run(2 * (HANDLER + 2));
    assert_eq!(misses(&mut m), 2);
    assert_eq!(m.cpu.dtlb.sets[2].map(|e| e.page), [0x102, 0x122]);
    // A again, then C replaces B, the one used less recently.
    m.run(1 + HANDLER + 2);
    assert_eq!(misses(&mut m), 3);
    assert_eq!(m.cpu.dtlb.sets[2].map(|e| e.page), [0x102, 0x142]);
    // A is still there; B is not, and takes C's place.
    m.run(1 + HANDLER + 2);
    assert_eq!(misses(&mut m), 4);
    assert_eq!(m.cpu.dtlb.sets[2].map(|e| e.page), [0x102, 0x122]);
    // tlbie empties the set.
    m.run(1);
    assert!(m.cpu.dtlb.sets[2].iter().all(|e| !e.valid));
    m.run(HANDLER + 2);
    assert_eq!(misses(&mut m), 5);
    assert_eq!(m.cpu.pc, BASE + 32);
}

#[test]
fn page_protection() {
    // (PP, key, privileged) -> may read, may write.
    let cases = [
        (0, false, false, true, true),
        (1, false, false, true, true),
        (2, false, false, true, true),
        (3, false, false, true, false),
        (0, true, false, false, false),
        (1, true, false, true, false),
        (2, true, false, true, true),
        (3, true, false, true, false),
        // In user mode the key is the segment's Kp, not Ks.
        (0, false, true, false, false),
        (0, true, true, true, true),
    ];
    for (pp, ks, user, read, write) in cases {
        for store in [false, true] {
            let opcode = if store { 36 } else { 32 };
            let mut m = machine(&[dform(opcode, 5, 4, 8)]);
            m.cpu.msr = MSR_DR | if user { MSR_PR } else { 0 };
            // Ks for the supervisor's key, Kp the opposite.
            m.cpu.sr[4] = 0x77 | if ks { 0x4000_0000 } else { 0x2000_0000 };
            m.cpu.gpr[4] = 0x4000_5000;
            m.cpu.dtlb.load(0x4000_5000, 1, 0x77, 0x0000_9180 | pp);
            m.run(1);
            let ok = if store { write } else { read };
            let what = format!("PP {pp} Ks {ks} user {user} store {store}");
            if ok {
                assert_eq!(m.cpu.pc, BASE + 4, "{what}");
            } else {
                assert_eq!(m.cpu.pc, vector::DSI, "{what}");
                assert_eq!(m.cpu.dar, 0x4000_5008);
                assert_eq!(m.cpu.dsisr, if store { 0x0a00_0000 } else { 0x0800_0000 });
            }
        }
    }
    // The entry maps the page elsewhere: to 0x9000.
    let mut m = machine(&[dform(32, 5, 4, 8)]);
    m.cpu.msr = MSR_DR;
    m.cpu.sr[4] = 0x77;
    m.cpu.gpr[4] = 0x4000_5000;
    m.cpu.dtlb.load(0x4000_5000, 0, 0x77, 0x0000_9182);
    m.ram.write32(0x9008, 0x1357_9bdf);
    m.run(1);
    assert_eq!(m.cpu.gpr[5], 0x1357_9bdf);
    // Another segment's entry for the same page does not match.
    m.cpu.sr[4] = 0x78;
    m.cpu.pc = BASE;
    m.run(1);
    assert_eq!(m.cpu.pc, vector::DTLB_LOAD_MISS);
    assert_eq!(m.cpu.tlb_regs[1], 0x8000_0000 | 0x78 << 7, "DCMP: valid, VSID");
    // DCMP's low six bits are the top six of the page index.
    m.cpu.msr = MSR_DR;
    m.cpu.gpr[4] = 0x4fc0_5000;
    m.cpu.pc = BASE;
    m.run(1);
    assert_eq!(m.cpu.tlb_regs[..2], [0x4fc0_5008, 0x8000_0000 | 0x78 << 7 | 0x3f]);
}

#[test]
fn instruction_tlb() {
    // Away from BASE, which is where the miss handler goes.
    const CODE: u32 = 0x8000;
    let mut m = machine(&[]);
    m.ram.load(CODE, &[li(3, 7), li(4, 8)]);
    m.ram.load(vector::ITLB_MISS, &miss_handler(IMISS, 0x102, true));
    m.cpu.pc = CODE;
    m.cpu.msr = MSR_IR;
    m.cpu.sr[0] = 0x55;
    m.run(1);
    assert_eq!(m.cpu.pc, vector::ITLB_MISS);
    assert_eq!(m.cpu.srr1, 1 << 18 | MSR_IR, "an instruction miss");
    assert_eq!(m.cpu.tlb_regs[4..6], [CODE, 0x8000_0000 | 0x55 << 7]);
    m.run(HANDLER + 2);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4], m.cpu.pc), (7, 8, CODE + 8));
    assert_eq!(m.ram.read32(0x3000), 1);
    assert!(m.cpu.itlb.sets[8][0].valid && !m.cpu.dtlb.sets[8][0].valid);

    // A no-execute segment, and a page the key forbids.
    m.cpu.sr[0] |= 0x1000_0000;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.srr0, m.cpu.srr1), (vector::ISI, CODE + 8, 0x1000_0000 | MSR_IR));
    m.cpu.sr[0] = 0x55 | 0x4000_0000;
    m.cpu.itlb.load(CODE, 0, 0x55, 0x8100);
    m.cpu.msr = MSR_IR;
    m.cpu.pc = CODE;
    m.run(1);
    assert_eq!((m.cpu.pc, m.cpu.srr1), (vector::ISI, 0x0800_0000 | MSR_IR));
}

/// The path a handler takes when it finds no translation: it leaves the
/// temporary registers by clearing MSR[TGPR] itself.
#[test]
fn leaving_the_temporary_registers_by_mtmsr() {
    let mut m = paged(&[dform(32, 5, 4, 0)]);
    m.ram.load(
        vector::DTLB_LOAD_MISS,
        &[
            li(1, 0x11),
            xform(83, 2, 0, 0),                                         // mfmsr r2
            (21 << 26) | (2 << 21) | (2 << 16) | (15 << 6) | (13 << 1), // rlwinm r2, r2, 0, 15, 13
            xform(146, 2, 0, 0),                                        // mtmsr r2
            NOP,
        ],
    );
    m.cpu.gpr[1] = 0xa1;
    m.cpu.gpr[2] = 0xa2;
    m.cpu.gpr[4] = 0x10_0000;
    m.run(4);
    assert_eq!((m.cpu.gpr[1], m.cpu.gpr[2]), (0x11, 0));
    m.run(1);
    assert_eq!(m.cpu.msr, 0);
    assert_eq!((m.cpu.gpr[1], m.cpu.gpr[2]), (0xa1, 0xa2));
}
