use super::*;

const G0: u32 = 16;
const G1: u32 = 17;
const G2: u32 = 18;
const G3: u32 = 19;
const G4: u32 = 20;
const G5: u32 = 21;
const R4: u32 = 4;

/// Memory, and the interrupts taken and returned from.
struct Ram(Vec<u8>, Vec<&'static str>);

impl Ram {
    fn new() -> Self {
        Ram(vec![0; 0x10_0000], Vec::new())
    }
    fn at(&self, a: u32) -> usize {
        a as usize & (self.0.len() - 1)
    }
    fn load(&mut self, addr: u32, words: &[u32]) {
        for (i, w) in words.iter().enumerate() {
            self.write32(addr + 4 * i as u32, *w);
        }
    }
}

impl Bus for Ram {
    fn interrupt_taken(&mut self, nested: bool) {
        self.1.push(if nested { "nested" } else { "taken" });
    }
    fn interrupt_returned(&mut self) {
        self.1.push("returned");
    }
    fn read8(&mut self, a: u32) -> u8 {
        self.0[self.at(a)]
    }
    fn read16(&mut self, a: u32) -> u16 {
        u16::from_le_bytes([self.read8(a), self.read8(a + 1)])
    }
    fn read32(&mut self, a: u32) -> u32 {
        self.fetch(a).unwrap()
    }
    fn write8(&mut self, a: u32, v: u8) {
        let i = self.at(a);
        self.0[i] = v;
    }
    fn write16(&mut self, a: u32, v: u16) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.write8(a + i as u32, b);
        }
    }
    fn write32(&mut self, a: u32, v: u32) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.write8(a + i as u32, b);
        }
    }
    fn fetch(&self, a: u32) -> Option<u32> {
        let i = self.at(a);
        Some(u32::from_le_bytes(self.0[i..i + 4].try_into().unwrap()))
    }
}

// Minimal encoders for hand-written test programs.
fn reg(op: u32, src1: u32, src2: u32, dst: u32, m1: bool) -> u32 {
    ((op >> 4) << 24) | (dst << 19) | (src2 << 14) | ((m1 as u32) << 11) | ((op & 0xf) << 7) | src1
}
fn lit(op: u32, lit1: u32, src2: u32, dst: u32) -> u32 {
    reg(op, lit1, src2, dst, true)
}
fn ctrl(op: u32, from: u32, to: u32) -> u32 {
    (op << 24) | (to.wrapping_sub(from) & 0x00ff_fffc)
}
fn cobr_lit(op: u32, lit1: u32, src2: u32, from: u32, to: u32) -> u32 {
    (op << 24) | (lit1 << 19) | (src2 << 14) | (1 << 13) | (to.wrapping_sub(from) & 0x1ffc)
}
/// MEMB absolute: returns the two words.
fn mem_abs(op: u32, r: u32, addr: u32) -> [u32; 2] {
    [(op << 24) | (r << 19) | (0xc << 10) | (1 << 12), addr]
}
/// MEMA `offset(abase)`.
fn mem_base(op: u32, r: u32, abase: u32, off: u32) -> u32 {
    (op << 24) | (r << 19) | (abase << 14) | (1 << 13) | off
}
fn mov_lit(v: u32, dst: u32) -> u32 {
    lit(0x5cc, v, 0, dst)
}
const RET: u32 = 0x0a00_0000;

fn setup(prog: &[u32]) -> (Cpu, Ram) {
    let mut ram = Ram::new();
    ram.load(0x1000, prog);
    let mut cpu = Cpu::new();
    cpu.ip = 0x1000;
    cpu.r[FP] = 0x8000;
    cpu.r[SP] = 0x8040;
    (cpu, ram)
}

fn run(cpu: &mut Cpu, ram: &mut Ram, steps: usize) {
    for _ in 0..steps {
        cpu.step(ram).unwrap();
    }
}

#[test]
fn code_in_ram_is_decoded_again_when_it_changes() {
    // Decoded instructions in writable memory are cached; a store that
    // changes the code (one word, or the second word of a two-word
    // instruction) must show on the next run.
    let [load, addr] = mem_abs(0x90, G1, 0x2000);
    let (mut cpu, mut ram) = setup(&[mov_lit(1, G0), load, addr, RET]);
    ram.load(0x2000, &[7]);
    ram.load(0x2004, &[8]);
    run(&mut cpu, &mut ram, 2);
    assert_eq!((cpu.r[G0 as usize], cpu.r[G1 as usize]), (1, 7));
    cpu.ip = 0x1000;
    ram.write32(0x1000, mov_lit(2, G0));
    ram.write32(0x1008, 0x2004);
    run(&mut cpu, &mut ram, 2);
    assert_eq!((cpu.r[G0 as usize], cpu.r[G1 as usize]), (2, 8));
}

#[test]
fn counted_loop() {
    // g0 = 0; g1 = 10; loop: g0 += g1; g1 -= 1; if g1 != 0 goto loop
    let prog = [
        mov_lit(0, G0),
        mov_lit(10, G1),
        reg(0x590, G1, G0, G0, false),
        lit(0x592, 1, G1, G1),
        cobr_lit(0x35, 0, G1, 0x1010, 0x1008),
    ];
    let (mut cpu, mut ram) = setup(&prog);
    run(&mut cpu, &mut ram, 2 + 3 * 10);
    assert_eq!(cpu.r[G0 as usize], 55);
    assert_eq!(cpu.ip, 0x1014);
}

#[test]
fn call_preserves_caller_locals() {
    let prog = [
        mov_lit(7, R4),               // 0x1000
        ctrl(0x09, 0x1004, 0x1100),   // 0x1004 call
        reg(0x5cc, R4, 0, G1, false), // 0x1008 mov r4, g1
    ];
    let (mut cpu, mut ram) = setup(&prog);
    ram.load(0x1100, &[mov_lit(31, R4), reg(0x5cc, R4, 0, G0, false), RET]);
    run(&mut cpu, &mut ram, 6);
    assert_eq!(cpu.r[G0 as usize], 31, "callee result");
    assert_eq!(cpu.r[G1 as usize], 7, "caller r4 restored");
    assert_eq!(cpu.r[FP], 0x8000);
    assert_eq!(cpu.r[SP], 0x8040);
}

// The callee overwrites the caller's register save area (as sgt24h's boot
// does when it clears work RAM); the caller's locals come back from the
// on-chip cache regardless.
#[test]
fn return_restores_cached_frame_not_memory() {
    let prog = [mov_lit(7, R4), ctrl(0x09, 0x1004, 0x1100), reg(0x5cc, R4, 0, G1, false)];
    let (mut cpu, mut ram) = setup(&prog);
    let st = mem_abs(0x92, G0, 0x8010); // st g0 (= 0), caller's r4 slot
    ram.load(0x1100, &[st[0], st[1], RET]);
    run(&mut cpu, &mut ram, 5);
    assert_eq!(cpu.r[G1 as usize], 7);
    assert!(cpu.locals.sets().is_empty());
}

// A frame set up by hand on a 16-byte boundary (as doa's task switch
// does): the call's new frame is 64-byte aligned, and the return gives
// back the caller's FP from PFP's address bits, 4 and 5 included.
#[test]
fn return_keeps_pfp_address_bits_4_and_5() {
    let prog = [ctrl(0x09, 0x1000, 0x1100), mov_lit(1, G0)];
    let (mut cpu, mut ram) = setup(&prog);
    cpu.r[FP] = 0x80d0;
    cpu.r[SP] = 0x8110;
    ram.load(0x1100, &[RET]);
    run(&mut cpu, &mut ram, 1);
    assert_eq!(cpu.r[FP], 0x8140, "new frame on a 64-byte boundary");
    assert_eq!(cpu.r[PFP], 0x80d0);
    run(&mut cpu, &mut ram, 1);
    assert_eq!(cpu.r[FP], 0x80d0);
    assert_eq!(cpu.r[SP], 0x8110);
}

// Four nested calls overflow the three cached sets: the oldest (the
// outermost caller's) goes to memory and returns from there.
#[test]
fn fourth_nested_call_spills_oldest_frame() {
    let prog = [mov_lit(7, R4), ctrl(0x09, 0x1004, 0x1100), reg(0x5cc, R4, 0, G1, false)];
    let (mut cpu, mut ram) = setup(&prog);
    ram.load(0x1100, &[ctrl(0x09, 0x1100, 0x1200), RET]);
    ram.load(0x1200, &[ctrl(0x09, 0x1200, 0x1300), RET]);
    ram.load(0x1300, &[ctrl(0x09, 0x1300, 0x1400), RET]);
    let st = mem_abs(0x92, G0, 0x8010);
    ram.load(0x1400, &[st[0], st[1], RET]);
    run(&mut cpu, &mut ram, 5);
    assert_eq!(cpu.locals.sets().iter().map(|s| s.0).collect::<Vec<_>>(), [0x8040, 0x8080, 0x80c0]);
    run(&mut cpu, &mut ram, 6);
    assert_eq!(cpu.r[G1 as usize], 0, "spilled frame reloaded from memory");
    assert_eq!(cpu.r[FP], 0x8000);
}

// `flushreg` writes the cached sets to memory and empties the cache, so a
// change to a saved frame made after it takes effect.
#[test]
fn flushreg_spills_cached_frames() {
    let prog = [mov_lit(7, R4), ctrl(0x09, 0x1004, 0x1100), reg(0x5cc, R4, 0, G1, false)];
    let (mut cpu, mut ram) = setup(&prog);
    let st = mem_abs(0x92, G0, 0x8010);
    ram.load(0x1100, &[reg(0x66d, 0, 0, 0, false), st[0], st[1], RET]);
    run(&mut cpu, &mut ram, 3);
    assert!(cpu.locals.sets().is_empty());
    assert_eq!(ram.fetch(0x8010), Some(7), "flushed to the frame");
    run(&mut cpu, &mut ram, 3);
    assert_eq!(cpu.r[G1 as usize], 0);
}

#[test]
fn bal_links_through_g14() {
    let prog = [ctrl(0x0b, 0x1000, 0x1100), mov_lit(1, G0)];
    let (mut cpu, mut ram) = setup(&prog);
    // bx (g14)
    ram.load(0x1100, &[(0x84 << 24) | (30 << 14) | (0x4 << 10) | (1 << 12)]);
    run(&mut cpu, &mut ram, 3);
    assert_eq!(cpu.r[G0 as usize], 1);
}

#[test]
fn extended_multiply_divide() {
    let prog = [
        mov_lit(0, G0),
        reg(0x5cc, 0, 0, G0, false), // placeholder replaced below
    ];
    let (mut cpu, mut ram) = setup(&prog);
    cpu.r[G0 as usize] = 0x1234_5678;
    cpu.r[G1 as usize] = 0x9abc_def0;
    ram.load(0x1000, &[reg(0x670, G0, G1, G2, false), reg(0x671, G0, G2, G2, false)]);
    run(&mut cpu, &mut ram, 1);
    let prod = 0x1234_5678u64 * 0x9abc_def0u64;
    assert_eq!(cpu.r[G2 as usize], prod as u32);
    assert_eq!(cpu.r[G3 as usize], (prod >> 32) as u32);
    run(&mut cpu, &mut ram, 1);
    assert_eq!(cpu.r[G2 as usize], 0, "remainder");
    assert_eq!(cpu.r[G3 as usize], 0x9abc_def0, "quotient");
}

#[test]
fn single_precision_add() {
    let (mut cpu, mut ram) = setup(&[reg(0x78f, G0, G1, G2, false)]);
    cpu.r[G0 as usize] = 1.5f32.to_bits();
    cpu.r[G1 as usize] = 2.25f32.to_bits();
    run(&mut cpu, &mut ram, 1);
    assert_eq!(f32::from_bits(cpu.r[G2 as usize]), 3.75);
}

/// The NaN an operation gives is the same on every host: a new one is one
/// fixed pattern, an operand's own goes on, and of two the one with the greater
/// fraction (80960KB manual, "Operations on NaNs").
#[test]
fn nans_do_not_depend_on_the_host() {
    const NEW: u32 = 0xffc0_0000;
    const INF: u32 = 0x7f80_0000;
    let one = 1.0f32.to_bits();
    let single = |op: u32, a: u32, b: u32| {
        let (mut cpu, mut ram) = setup(&[reg(op, G0, G1, G2, false)]);
        (cpu.r[G0 as usize], cpu.r[G1 as usize]) = (a, b);
        run(&mut cpu, &mut ram, 1);
        cpu.r[G2 as usize]
    };
    let (div, mul, sub, add, rem) = (0x78b, 0x78c, 0x78d, 0x78f, 0x683);
    // New ones: 0/0, inf/inf, inf*0, inf-inf, inf + -inf, 0 rem 0.
    for (op, a, b) in [
        (div, 0, 0),
        (div, 0x8000_0000, 0),
        (div, INF, INF),
        (mul, INF, 0),
        (mul, 0, INF | 1 << 31),
        (sub, INF, INF),
        (add, INF, INF | 1 << 31),
        (rem, 0, one),
    ] {
        assert_eq!(single(op, a, b), NEW, "{op:x} {a:x} {b:x}");
    }
    for op in [div, mul, sub, add, rem, 0x680, 0x681, 0x682] {
        // One operand's, either way round, its sign and fraction kept.
        for nan in [0x7fc0_0000, 0xffc0_0000, 0x7fff_ffff, 0xffd2_3456] {
            assert_eq!(single(op, nan, one), nan, "{op:x} {nan:x}, 1");
            assert_eq!(single(op, one, nan), nan, "{op:x} 1, {nan:x}");
            // A new NaN's operands do not count beside it.
            assert_eq!(single(op, INF, nan), nan, "{op:x} inf, {nan:x}");
        }
        // A signalling one is quieted.
        assert_eq!(single(op, 0xff80_0001, one), 0xffc0_0001, "{op:x}");
        // Of two, the greater fraction, whatever the signs; a signalling one's
        // is the smaller.
        for (a, b, want) in [
            (0x7fc0_0001, 0xffc0_0002, 0xffc0_0002),
            (0xffc0_0002, 0x7fc0_0001, 0xffc0_0002),
            (0x7fbf_ffff, 0xffc0_0001, 0xffc0_0001),
            (0xffc0_0001, 0x7fbf_ffff, 0xffc0_0001),
        ] {
            assert_eq!(single(op, a, b), want, "{op:x} {a:x} {b:x}");
        }
    }
    // One operand: sqrt(-1), sin, cos and tan of infinity, log2(-1) by logr.
    let unary = |op: u32, a: u32| {
        let (mut cpu, mut ram) = setup(&[reg(op, G0, 0, G2, false)]);
        cpu.r[G0 as usize] = a;
        run(&mut cpu, &mut ram, 1);
        cpu.r[G2 as usize]
    };
    assert_eq!(unary(0x688, (-1.0f32).to_bits()), NEW);
    for op in [0x68c, 0x68d, 0x68e] {
        assert_eq!(unary(op, INF), NEW, "{op:x}");
    }
    assert_eq!(single(0x682, (-1.0f32).to_bits(), one), NEW);
    for op in 0x688..=0x68e {
        assert_eq!(unary(op, 0xffd2_3456), 0xffd2_3456, "{op:x}");
    }
    // To an integer (cvtri, cvtzri): 0, as before.
    for op in [0x6c0, 0x6c2] {
        assert_eq!(unary(op, NEW), 0, "{op:x}");
        assert_eq!(unary(op, 0x7fc0_0000), 0, "{op:x}");
    }
    // scaler: infinity times 2^-5000, and a NaN.
    let scaled = |v| single(0x677, (-5000i32) as u32, v);
    assert_eq!((scaled(INF), scaled(0xffd2_3456)), (NEW, 0xffd2_3456));
}

#[test]
fn long_real_nans_do_not_depend_on_the_host() {
    let long = |op: u32, a: u64, b: u64| {
        let (mut cpu, mut ram) = setup(&[reg(op, G0, G2, G4, false)]);
        for (r, v) in [(G0, a), (G2, b)] {
            (cpu.r[r as usize], cpu.r[r as usize + 1]) = (v as u32, (v >> 32) as u32);
        }
        run(&mut cpu, &mut ram, 1);
        u64::from(cpu.r[G5 as usize]) << 32 | u64::from(cpu.r[G4 as usize])
    };
    let one = 1.0f64.to_bits();
    assert_eq!(long(0x79b, 0, 0), 0xfff8_0000_0000_0000);
    for nan in [0x7ff8_0000_0000_0000, 0xfff8_0000_0000_0001] {
        assert_eq!(long(0x79f, nan, one), nan);
        assert_eq!(long(0x79d, one, nan), nan);
    }
    assert_eq!(long(0x79c, 0x7ff8_0000_0000_0001, 0xfff8_0000_0000_0002), 0xfff8_0000_0000_0002);
    assert_eq!(long(0x79c, 0xfff8_0000_0000_0002, 0x7ff8_0000_0000_0001), 0xfff8_0000_0000_0002);
}

/// `scaler` (0x677) scales a single real, leaving the next register alone
/// (`daytona`'s camera eases toward a new view with it: as a long real it
/// changed the next register and the view flew off).
#[test]
fn scaler_is_single_precision() {
    let (mut cpu, mut ram) = setup(&[reg(0x677, G0, G2, G2, false), reg(0x676, G0, G4, G4, false)]);
    cpu.r[G0 as usize] = (-3i32) as u32;
    cpu.r[G2 as usize] = 6.0f32.to_bits();
    cpu.r[G3 as usize] = 2.15f32.to_bits();
    cpu.r[G4 as usize] = 8.0f64.to_bits() as u32;
    cpu.r[G5 as usize] = (8.0f64.to_bits() >> 32) as u32;
    run(&mut cpu, &mut ram, 2);
    assert_eq!(f32::from_bits(cpu.r[G2 as usize]), 0.75);
    assert_eq!(f32::from_bits(cpu.r[G3 as usize]), 2.15);
    let l = (cpu.r[G5 as usize] as u64) << 32 | cpu.r[G4 as usize] as u64;
    assert_eq!(f64::from_bits(l), 1.0);
}

#[test]
fn byte_store_and_signed_load() {
    let st = mem_abs(0x82, G0, 0x4000);
    let ld = mem_abs(0xc0, G1, 0x4000);
    let (mut cpu, mut ram) = setup(&[mov_lit(0, G0), st[0], st[1], ld[0], ld[1]]);
    cpu.r[G0 as usize] = 0xffff_ff80;
    cpu.ip = 0x1004;
    run(&mut cpu, &mut ram, 2);
    assert_eq!(ram.0[0x4000], 0x80);
    assert_eq!(cpu.r[G1 as usize], 0xffff_ff80);
}

#[test]
fn shifts_and_bit_branches() {
    let prog = [
        lit(0x59b, 4, G0, G1),                 // shri 4, g0, g1
        lit(0x59a, 4, G0, G2),                 // shrdi 4, g0, g2
        cobr_lit(0x37, 3, G3, 0x1008, 0x1010), // bbs 3, g3 -> 0x1010
        mov_lit(1, G0),
        mov_lit(2, G0),
    ];
    let (mut cpu, mut ram) = setup(&prog);
    cpu.r[G0 as usize] = (-17i32) as u32;
    cpu.r[G3 as usize] = 0b1000;
    run(&mut cpu, &mut ram, 4);
    assert_eq!(cpu.r[G1 as usize] as i32, -2, "shri floors");
    assert_eq!(cpu.r[G2 as usize] as i32, -1, "shrdi truncates toward zero");
    assert_eq!(cpu.r[G0 as usize], 2, "bbs taken");
}

#[test]
fn iac_reinit_jumps_to_new_ip() {
    // synmovq g3 (= IAC port), g1 (= message)
    let (mut cpu, mut ram) = setup(&[reg(0x602, G3, G1, 0, false)]);
    let prcb = 0x6000;
    ram.load(0x5000, &[0x9300_0000, 0, prcb, 0x2000]);
    ram.write32(prcb + 24, 0x9000);
    cpu.r[G3 as usize] = IAC_PORT;
    cpu.r[G1 as usize] = 0x5000;
    run(&mut cpu, &mut ram, 1);
    assert_eq!(cpu.ip, 0x2000);
    assert_eq!(cpu.prcb, prcb);
    assert_eq!(cpu.r[FP], 0x9000);
    assert_eq!(cpu.int_stack, 0x9000);
}

#[test]
fn interrupt_enters_and_returns() {
    let (mut cpu, mut ram) = setup(&[mov_lit(1, G0), mov_lit(2, G1)]);
    let prcb = 0x6000;
    let table = 0x7000;
    cpu.prcb = prcb;
    (cpu.int_table, cpu.int_stack) = (table, 0xa000);
    let vector = 0x52u8; // priority 10
    ram.write32(table + 36 + (vector as u32 - 8) * 4, 0x3000);
    ram.load(0x3000, &[mov_lit(9, G2), RET]);
    // Running at priority 0, not interrupted.
    cpu.pc = PC_SUPERVISOR;
    cpu.ac = 0b010;

    cpu.step(&mut ram).unwrap(); // mov 1, g0
    cpu.post_interrupt(vector);
    cpu.step(&mut ram).unwrap(); // enters handler, runs mov 9, g2
    assert_eq!(cpu.priority(), 10);
    assert!(cpu.r[FP] >= 0xa000, "on interrupt stack");
    cpu.step(&mut ram).unwrap(); // ret
    assert_eq!(cpu.ip, 0x1004);
    assert_eq!(cpu.priority(), 0);
    assert_eq!(cpu.ac, 0b010);
    cpu.step(&mut ram).unwrap();
    assert_eq!((cpu.r[G0 as usize], cpu.r[G1 as usize], cpu.r[G2 as usize]), (1, 2, 9));
}

/// The board is told of every interrupt taken, whether already interrupted,
/// and every return from one, but not of plain calls and returns.
#[test]
fn the_board_hears_of_interrupts_and_their_returns() {
    let (mut cpu, mut ram) = setup(&[mov_lit(1, G0), mov_lit(2, G1)]);
    let table = 0x7000;
    cpu.prcb = 0x6000;
    (cpu.int_table, cpu.int_stack) = (table, 0xa000);
    for (vector, handler) in [(0x52u32, 0x3000), (0x92, 0x3100)] {
        ram.write32(table + 36 + (vector - 8) * 4, handler);
        ram.load(handler, &[mov_lit(9, G2), RET]);
    }
    cpu.pc = PC_SUPERVISOR;
    cpu.step(&mut ram).unwrap();
    assert!(ram.1.is_empty());
    cpu.post_interrupt(0x52);
    cpu.step(&mut ram).unwrap(); // the first handler's mov
    cpu.post_interrupt(0x92);
    cpu.step(&mut ram).unwrap(); // the second's
    assert_eq!(ram.1, ["taken", "nested"]);
    cpu.step(&mut ram).unwrap(); // its ret
    cpu.step(&mut ram).unwrap(); // the first's
    assert_eq!(cpu.ip, 0x1004);
    assert_eq!(ram.1, ["taken", "nested", "returned", "returned"]);
}

#[test]
fn masked_interrupt_waits() {
    let (mut cpu, mut ram) = setup(&[mov_lit(1, G0)]);
    cpu.pc = PC_SUPERVISOR | (20 << PC_PRIORITY_SHIFT);
    cpu.post_interrupt(0x52); // priority 10 < 20
    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.ip, 0x1004);
    assert!(cpu.has_pending());
}

#[test]
fn ext80_roundtrip() {
    for v in [1.0, -2.5, 1e-10, 123456.789] {
        let (a, b, c) = f64_to_ext80(v);
        assert_eq!(ext80_to_f64(a, b, c), v);
    }
}

#[test]
fn mem_base_load_quad() {
    let (mut cpu, mut ram) = setup(&[mem_base(0xb0, G0, G1, 8)]);
    ram.load(0x4008, &[1, 2, 3, 4]);
    cpu.r[G1 as usize] = 0x4000;
    run(&mut cpu, &mut ram, 1);
    assert_eq!(&cpu.r[16..20], &[1, 2, 3, 4]);
}

#[test]
fn icr_routes_external_lines() {
    // synmov g3 (= ICR port), g1 (= value address)
    let (mut cpu, mut ram) = setup(&[reg(0x600, G3, G1, 0, false)]);
    ram.write32(0x5000, 0x0000_5a00); // IRQ1 -> vector 0x5a, others off
    cpu.r[G3 as usize] = ICR_PORT;
    cpu.r[G1 as usize] = 0x5000;
    run(&mut cpu, &mut ram, 1);
    cpu.pc = PC_INTERRUPTED | PC_SUPERVISOR | (31 << PC_PRIORITY_SHIFT);
    cpu.raise_line(0);
    assert!(!cpu.has_pending(), "line 0 unprogrammed");
    cpu.raise_line(1);
    assert_eq!(cpu.highest_pending(), Some(0x5a));
}

/// Where the zero-divide tests put their PRCB, fault table and handler.
const PRCB: u32 = 0x6000;
const TABLE: u32 = 0x6100;
const HANDLER: u32 = 0x2000;

/// `prog` with a fault table whose arithmetic entry is `entry`, the code at
/// [`HANDLER`] being `handler`.
fn faulting(prog: &[u32], entry: u32, handler: &[u32]) -> (Cpu, Ram) {
    let (mut cpu, mut ram) = setup(prog);
    cpu.prcb = PRCB;
    ram.write32(PRCB + 40, TABLE);
    ram.write32(TABLE + 24, entry);
    ram.load(HANDLER, handler);
    (cpu, ram)
}

#[test]
fn a_divide_by_zero_calls_the_games_handler_and_goes_on() {
    // mov 7, g1; divo 0, g1, g2; mov 1, g3. The handler sets the
    // condition code (modac 7, 5, g4) and returns.
    let prog = [mov_lit(7, G1), lit(0x70b, 0, G1, G2), mov_lit(1, G3)];
    let modac = reg(0x645, 7, 5, G4, true) | 1 << 12;
    let (mut cpu, mut ram) = faulting(&prog, HANDLER, &[modac, RET]);
    cpu.r[G2 as usize] = 0x1234;
    cpu.r[R4 as usize] = 44;
    cpu.ac = 2;
    let pc = cpu.pc;
    run(&mut cpu, &mut ram, 2);
    // A frame above the 48-byte record on the stack in use.
    let fp = 0x8080;
    assert_eq!((cpu.ip, cpu.r[FP], cpu.r[SP], cpu.r[PFP]), (HANDLER, fp, fp + 64, 0x8000 | 1));
    assert_eq!([ram.read32(fp - 16), ram.read32(fp - 12)], [pc, 2], "the controls");
    assert_eq!([ram.read32(fp - 8), ram.read32(fp - 4)], [0x0003_0002, 0x1004], "kind and address");
    run(&mut cpu, &mut ram, 1);
    assert_eq!(cpu.ac & 7, 5);
    run(&mut cpu, &mut ram, 1);
    assert_eq!((cpu.ip, cpu.r[FP], cpu.r[SP]), (0x1008, 0x8000, 0x8040), "back after the divide");
    assert_eq!((cpu.ac, cpu.r[R4 as usize], cpu.pc), (2, 44, pc), "controls and locals as they were");
    run(&mut cpu, &mut ram, 1);
    assert_eq!((cpu.r[G2 as usize], cpu.r[G3 as usize]), (0x1234, 1), "the destination is untouched");
    assert_eq!(cpu.faults, [Handled { ip: 0x1004, handler: HANDLER, restarted: false }]);
}

#[test]
fn a_handler_that_restarts_the_game_is_noted_once() {
    // synmovq g4 (the IAC port), g5 (a reinitialise back to the divide);
    // ret, never reached.
    let handler = [reg(0x602, G4, G5, 0, false), RET];
    let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, &handler);
    ram.load(0x5000, &[0x9300_0000, 0, PRCB, 0x1000]);
    (cpu.r[G4 as usize], cpu.r[G5 as usize]) = (IAC_PORT, 0x5000);
    for _ in 0..2 {
        run(&mut cpu, &mut ram, 1);
        assert_eq!(cpu.ip, HANDLER);
        (cpu.r[G4 as usize], cpu.r[G5 as usize]) = (IAC_PORT, 0x5000);
        run(&mut cpu, &mut ram, 1);
        assert_eq!(cpu.ip, 0x1000, "started over");
    }
    assert_eq!(cpu.faults, [Handled { ip: 0x1000, handler: HANDLER, restarted: true }]);
}

#[test]
fn every_integer_divide_takes_the_handler() {
    // ediv, remo, divo, remi, modi, divi.
    for op in [0x671, 0x708, 0x70b, 0x748, 0x749, 0x74b] {
        let (mut cpu, mut ram) = faulting(&[lit(op, 0, G1, G2)], HANDLER, &[RET]);
        (cpu.r[G2 as usize], cpu.r[G3 as usize]) = (5, 6);
        run(&mut cpu, &mut ram, 1);
        assert_eq!(cpu.ip, HANDLER, "{op:#x}");
        run(&mut cpu, &mut ram, 1);
        assert_eq!((cpu.ip, cpu.r[G2 as usize], cpu.r[G3 as usize]), (0x1004, 5, 6), "{op:#x}");
    }
}

#[test]
fn a_divide_by_zero_stops_without_a_handler_that_comes_back() {
    let stop = Stop::Fault { kind: FaultKind::ZeroDivide, ip: 0x1000 };
    let halt = ctrl(0x08, HANDLER, HANDLER);
    let says_and_halts = [ctrl(0x09, HANDLER, HANDLER + 0x100), ctrl(0x08, HANDLER + 4, HANDLER + 4), RET];
    for (name, entry, handler) in [
        ("no entry", 0, &[RET][..]),
        ("a system-procedure entry", HANDLER | 2, &[RET]),
        ("halts", HANDLER, &[halt, RET]),
        ("says what happened, then halts", HANDLER, &says_and_halts),
    ] {
        let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], entry, handler);
        assert_eq!(cpu.step(&mut ram), Err(stop), "{name}");
        assert_eq!(cpu.r[FP], 0x8000, "{name}: no frame");
    }
    let (mut cpu, mut ram) = setup(&[lit(0x70b, 0, G1, G2)]);
    assert_eq!(cpu.step(&mut ram), Err(stop), "no table");
}

#[test]
fn a_handler_that_may_halt_counts_as_halting() {
    // be HANDLER+8; b . ; ret
    let handler = [ctrl(0x12, HANDLER, HANDLER + 8), ctrl(0x08, HANDLER + 4, HANDLER + 4), RET];
    let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, &handler);
    assert!(cpu.step(&mut ram).is_err());
}

#[test]
fn a_loop_nothing_moves_on_counts_as_halting_and_a_counted_one_does_not() {
    // ld 0x5000, g4; cmpobne 0, g4, .-8; ret -- and the same with the
    // count taken down in the loop (subo 1, g4, g4).
    let [load, addr] = mem_abs(0x90, G4, 0x5000);
    let waits = [load, addr, cobr_lit(0x35, 0, G4, HANDLER + 8, HANDLER), RET];
    let counts = [lit(0x592, 1, G4, G4), cobr_lit(0x35, 0, G4, HANDLER + 4, HANDLER), RET];
    for (handler, entered) in [(&waits[..], false), (&counts[..], true)] {
        let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, handler);
        assert_eq!(cpu.step(&mut ram).is_ok(), entered);
    }
}

#[test]
fn a_cpu_told_not_to_enter_handlers_stops() {
    let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, &[RET]);
    cpu.enter_faults = false;
    assert!(cpu.step(&mut ram).is_err());
}

#[test]
fn a_string_written_after_a_bal_is_stepped_over() {
    // bal HANDLER+0x100, the text "IP:%x\0", then ret, or `b .`.
    let bal = ctrl(0x0b, HANDLER, HANDLER + 0x100);
    let text = [u32::from_le_bytes(*b"IP:%"), u32::from_le_bytes(*b"x\0\0\0")];
    let returns = [bal, text[0], text[1], RET];
    let halts = [bal, text[0], text[1], ctrl(0x08, HANDLER + 12, HANDLER + 12)];
    for (handler, entered) in [(&returns, true), (&halts, false)] {
        let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, handler);
        assert_eq!(cpu.step(&mut ram).is_ok(), entered);
    }
}

#[test]
fn a_handler_that_halts_in_a_procedure_it_calls_stops() {
    // call HANDLER+0x100; ret -- where HANDLER+0x100 is `b .`, then `ret`.
    let handler = [ctrl(0x09, HANDLER, HANDLER + 0x100), RET];
    for (callee, entered) in [(ctrl(0x08, HANDLER + 0x100, HANDLER + 0x100), false), (RET, true)] {
        let (mut cpu, mut ram) = faulting(&[lit(0x70b, 0, G1, G2)], HANDLER, &handler);
        ram.write32(HANDLER + 0x100, callee);
        assert_eq!(cpu.step(&mut ram).is_ok(), entered);
    }
}

#[test]
fn dmovt_moves_and_says_when_it_is_no_digit() {
    for (v, cc) in [(u32::from(b'0'), 0), (0x1234_5639, 0), (u32::from(b'/'), 2), (u32::from(b':'), 2), (0, 2)] {
        let (mut cpu, mut ram) = setup(&[reg(0x644, G1, 0, G2, false)]);
        cpu.r[G1 as usize] = v;
        cpu.set_cc(7);
        run(&mut cpu, &mut ram, 1);
        assert_eq!((cpu.r[G2 as usize], cpu.cc()), (v, cc), "{v:#x}");
    }
}
