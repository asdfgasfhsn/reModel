//! The PowerPC JIT against the interpreter: random programs on both,
//! everything compared after every run.

use super::*;

const RAM: usize = 1 << 16;
const CODE: u32 = 0x4000;
const WORDS: u32 = 1024;

/// 64 KB of RAM at every address below 0x8000_0000, and above it a
/// device that counts its accesses, each of which takes the processor
/// some time (none to seven instructions' worth, by what the device
/// has seen).
#[derive(Clone)]
struct Machine {
    ram: Vec<u8>,
    device: u32,
    left: bool,
    watched: HashSet<u32>,
    dirty: Vec<u32>,
    /// If kept, the words of the watched pages that hold code
    /// (`Host::code_at`): only writes to those are noted.
    code: Option<HashSet<u32>>,
    /// Where `begin` was last told the processor is.
    at: (u32, u64),
    /// The time the device's accesses have taken that is not yet in
    /// the processor's count.
    waited: u64,
    /// The count blocks were last told they may run to, and how often
    /// a block was let go on past the device (`Host::resume`).
    limit: u64,
    resumed: u64,
}

impl Machine {
    fn read(&mut self, addr: u32, len: u32) -> u32 {
        if addr >> 31 != 0 {
            self.left = true;
            self.device = self.device.wrapping_mul(0x9e37_79b9).wrapping_add(addr ^ self.at.0 ^ self.at.1 as u32);
            self.waited += u64::from(self.device >> 20 & 7);
            return self.device >> (32 - 8 * len);
        }
        (0..len).fold(0, |v, k| v << 8 | u32::from(self.ram[(addr + k) as usize % RAM]))
    }

    fn write(&mut self, addr: u32, len: u32, v: u32) {
        if addr >> 31 != 0 {
            self.left = true;
            self.device = self.device.wrapping_mul(0x9e37_79b9).wrapping_add(addr ^ v ^ self.at.1 as u32);
            self.waited += u64::from(self.device >> 20 & 7);
            return;
        }
        for k in 0..len {
            let at = (addr + k) as usize % RAM;
            self.ram[at] = (v >> (8 * (len - 1 - k))) as u8;
            let code = self.code.as_ref().is_none_or(|c| c.contains(&(at as u32 >> 2)));
            if code && self.watched.remove(&(at as u32 >> 12)) {
                self.dirty.push(at as u32 >> 12);
                self.forget_words(at as u32 >> 12);
            }
        }
    }
}

impl Machine {
    fn forget_words(&mut self, page: u32) {
        if let Some(c) = &mut self.code {
            c.retain(|w| w >> 10 != page);
        }
    }
}

impl Bus for Machine {
    fn read8(&mut self, addr: u32) -> u8 {
        self.read(addr, 1) as u8
    }
    fn read16(&mut self, addr: u32) -> u16 {
        self.read(addr, 2) as u16
    }
    fn read32(&mut self, addr: u32) -> u32 {
        self.read(addr, 4)
    }
    fn write8(&mut self, addr: u32, v: u8) {
        self.write(addr, 1, v.into());
    }
    fn write16(&mut self, addr: u32, v: u16) {
        self.write(addr, 2, v.into());
    }
    fn write32(&mut self, addr: u32, v: u32) {
        self.write(addr, 4, v);
    }
    fn fetch(&self, addr: u32) -> Option<u32> {
        let at = addr as usize;
        (addr >> 31 == 0 && at % RAM + 4 <= RAM).then(|| {
            let b = &self.ram[at % RAM..];
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    }
}

impl Host for Machine {
    fn begin(&mut self, pc: u32, now: u64) {
        self.at = (pc, now);
        self.left = false;
    }
    fn left(&self) -> bool {
        self.left || !self.dirty.is_empty()
    }
    fn code(&self, addr: u32) -> Code {
        // The RAM's other images are not translated from: a page is
        // watched under one number.
        if (addr as usize) < RAM {
            Code::Ram
        } else {
            Code::No
        }
    }
    fn watch(&mut self, page: u32, on: bool) {
        if on {
            self.watched.insert(page);
        } else {
            self.watched.remove(&page);
            self.forget_words(page);
        }
    }
    fn code_at(&mut self, addr: u32, len: u32) {
        if let Some(c) = &mut self.code {
            c.extend((addr >> 2..).take(len as usize));
        }
    }
    fn written(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.dirty)
    }
    fn plain(&mut self) -> [Option<Plain>; 3] {
        [
            Some(Plain {
                addr: 0,
                len: RAM as u32,
                ptr: self.ram.as_mut_ptr(),
                writable: true,
                dirty: std::ptr::null_mut(),
            }),
            None,
            None,
        ]
    }
    /// Three times in four a block goes on past the device, and then
    /// often not as far as it was to.
    fn resume(&mut self, cpu: &mut Cpu, limit: u64, need: u64) -> Option<u64> {
        let after = cpu.icount + self.waited;
        if !self.dirty.is_empty() || self.device >> 12 & 3 == 0 || after + need > limit {
            return None;
        }
        cpu.icount = after;
        self.waited = 0;
        self.resumed += 1;
        self.limit = limit.min(after + need + u64::from(self.device >> 14 & 31));
        Some(self.limit)
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) as u32
    }
    fn of(&mut self, list: &[u32]) -> u32 {
        list[self.next() as usize % list.len()]
    }
}

/// Extended opcodes under 31 that are instructions.
const X31: [u32; 72] = [
    0, 32, 266, 10, 138, 234, 202, 40, 8, 136, 232, 200, 104, 235, 75, 11, 491, 459, 28, 60, 444, 412, 316, 476, 124,
    284, 954, 922, 26, 24, 536, 792, 824, 19, 144, 339, 467, 23, 55, 87, 119, 279, 311, 343, 375, 151, 183, 215, 247,
    407, 439, 790, 534, 918, 662, 512, 83, 535, 567, 599, 631, 663, 695, 727, 759, 983, 598, 854, 86, 54, 278, 246,
];
/// And under 63 and 59 (floating point), and 19 (branches and the
/// condition register's bits).
const X63: [u32; 21] = [18, 20, 21, 25, 26, 28, 29, 30, 31, 40, 72, 264, 14, 15, 0, 32, 136, 12, 23, 24, 64];
const X19: [u32; 12] = [16, 528, 257, 129, 289, 225, 33, 449, 417, 193, 0, 50];

/// A random instruction: mostly a real one with random operands.
fn word(r: &mut Rng) -> u32 {
    let rest = r.next();
    match r.next() % 16 {
        0 if rest & 3 == 0 => 31 << 26 | (rest & 0x03e0_0000) | (268 + (rest >> 8 & 1)) << 16 | 8 << 11 | 371 << 1,
        // What ends a block and changes only the MSR or the translation,
        // or nothing (`only_translates`): mtmsr, tlbli, isync.
        0 if rest & 0x7c == 4 => match r.next() % 3 {
            0 => 31 << 26 | (rest & 0x03e0_0000) | 146 << 1,
            1 => 31 << 26 | (rest & 0x0000_f800) | 1010 << 1,
            _ => 19 << 26 | 150 << 1,
        },
        0 => rest,
        // The special registers a program may write without turning its
        // own code into another's: LR, CTR, XER, the decrementer.
        // What changes where data is: tlbie, tlbld, mtsr to segment 0.
        1 if rest & 0xc == 0 => {
            // (The segment seldom: its entries are then another's.)
            let xo = if rest & 0x3f0 == 0 { 210 } else { r.of(&[306, 306, 978]) };
            31 << 26 | (rest & if xo == 210 { 0x03e0_0000 } else { 0x0000_f800 }) | xo << 1
        }
        1 => {
            let spr = r.of(&[1, 8, 9, 18, 19, 22, 26, 272, 273, 274, 275, 976, 977, 982, 282]);
            let xo = r.of(&[339, 467]);
            31 << 26 | (rest & 0x03e0_0000) | (spr & 0x1f) << 16 | (spr >> 5) << 11 | xo << 1
        }
        // One in eight with the overflow bit.
        2..=6 => 31 << 26 | (rest & 0x03ff_f801) | r.of(&X31) << 1 | if r.next().is_multiple_of(8) { 0x400 } else { 0 },
        7 => r.of(&[59, 63]) << 26 | (rest & 0x03ff_f801) | r.of(&X63) << 1,
        8 => 19 << 26 | (rest & 0x03ff_f801) | r.of(&X19) << 1,
        // Short branches, mostly forward.
        // One in six back.
        9 if rest >> 26 < 11 => 16 << 26 | (rest & 0x03ff_0000) | ((r.next() % 24).wrapping_neg() & 0x3fff) << 2,
        9 => 16 << 26 | (rest & 0x03ff_0000) | (r.next() % 48) << 2 | (rest & 1),
        10 => 18 << 26 | (r.next() % 48) << 2 | (rest & 1),
        _ => {
            let op = r.of(&[
                3, 7, 8, 10, 11, 12, 13, 14, 15, 20, 21, 23, 24, 25, 26, 27, 28, 29, 32, 33, 34, 35, 36, 37, 38, 39,
                40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
            ]);
            // Half the loads and stores a little way from their base,
            // so that the same pages are come back to.
            let near = if op >= 32 && r.next().is_multiple_of(2) { 0x03ff_00fc } else { 0x03ff_ffff };
            op << 26 | (rest & near)
        }
    }
}

/// A machine with a random program at `CODE`, and at every exception's
/// vector a handler that goes back to the instruction after; and its
/// processor, with random registers.
fn machine(seed: u64) -> (Cpu, Machine) {
    let mut r = Rng(seed);
    let mut m = Machine {
        ram: vec![0; RAM],
        device: seed as u32,
        left: false,
        watched: HashSet::new(),
        dirty: Vec::new(),
        code: None,
        at: (0, 0),
        waited: 0,
        limit: 0,
        resumed: 0,
    };
    for b in m.ram.iter_mut() {
        *b = r.next() as u8;
    }
    let mut place = |at: u32, words: &[u32]| {
        for (k, w) in words.iter().enumerate() {
            m.ram[at as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
    };
    // mfsrr0 r31; addi r31, r31, 4; mtsrr0 r31; rfi
    for vector in (0x100..0x1500).step_by(0x100) {
        place(vector, &[0x7ffa_02a6, 0x3bff_0004, 0x7ffa_03a6, 0x4c00_0064]);
    }
    let program: Vec<u32> = (0..WORDS).map(|_| word(&mut r)).collect();
    place(CODE, &program);
    // And back to the start: b CODE (absolute).
    place(CODE + 4 * WORDS, &[18 << 26 | CODE | 2]);
    let mut cpu = Cpu::new();
    cpu.msr = 0;
    cpu.pc = CODE;
    cpu.illegal_traps = true;
    for g in cpu.gpr.iter_mut() {
        *g = match r.next() % 4 {
            0 => r.next(),
            1 => r.next() % 64,
            _ => r.next() % RAM as u32,
        };
    }
    // The floating-point registers: numbers that take a double, numbers
    // a single holds, and the odd ones (zeros, infinities, NaNs quiet
    // and signalling, the least and the most of each format).
    for f in cpu.fpr.iter_mut() {
        *f = match r.next() % 4 {
            0 => (f64::from(r.next() as i32) / 256.0).to_bits(),
            1 | 2 => f64::from(r.next() as i16 as f32 / 16.0).to_bits(),
            _ => [
                0.0,
                -0.0,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NAN,
                f64::from_bits(0x7ff0_0000_0000_0001),
                f64::from(f32::from_bits(0x7fa0_0000)),
                f64::MIN_POSITIVE / 4.0,
                f64::MAX,
                f64::from(f32::MIN_POSITIVE) / 8.0,
                f64::from(f32::MIN_POSITIVE),
                f64::from(f32::MAX),
                -f64::from(f32::MAX),
                1.0e-30,
                3.0e38,
                1.0,
            ][r.next() as usize % 16]
                .to_bits(),
        };
    }
    // One in six rounds another way than to nearest.
    if r.next().is_multiple_of(6) {
        cpu.fpscr = r.next() % 4;
    }
    // One in eight without floating point.
    cpu.msr = if r.next().is_multiple_of(8) { 0 } else { ::ppc::cpu::MSR_FP };
    // One in three with its data addresses translated: the RAM where
    // it is, again above that, a third time to be read only, and beyond
    // those no BAT (a miss, whose handler has them untranslated).
    if r.next().is_multiple_of(3) {
        cpu.msr |= ::ppc::cpu::MSR_DR;
        cpu.dbat = [[2, 2], [0x0002_0002, 2], [0x0004_0002, 1], [0; 2]];
        // Two in three of those with pages above the BATs in the data
        // TLB (segment 0, both entries of every set): most to store
        // to, some to read only, some not yet marked changed (a store
        // is a miss), some not to be reached; one page in eight with
        // no entry.
        let tlb = !r.next().is_multiple_of(3);
        for page in 0x60..0xa0u32 {
            if tlb && !r.next().is_multiple_of(8) {
                let pp = [2, 2, 2, 2, 0x82, 0x82, 0x82, 0x82, 0x82, 0x82, 0x83, 0x81, 0x80, 0][r.next() as usize % 14];
                cpu.dtlb.load(page << 12, page >> 5 & 1, 0, (r.next() % 16) << 12 | pp);
            }
        }
        // What a tlbld loads, until a miss says otherwise.
        cpu.tlb_regs[6] = (r.next() % 16) << 12 | 0x82;
        cpu.sr[0] = if r.next().is_multiple_of(4) { 0x4000_0000 } else { 0 };
        for g in cpu.gpr.iter_mut().filter(|g| (**g as usize) < RAM) {
            *g += (r.next() % 5) * 0x0002_0000;
        }
    }
    (cpu, m)
}

/// What of the two machines differs, if anything.
fn differ(cpu_a: &Cpu, a: &Machine, cpu_b: &Cpu, b: &Machine) -> Option<String> {
    if cpu_a.icount == cpu_b.icount && cpu_a.same_but_icount(cpu_b) && a.ram == b.ram && a.device == b.device {
        return None;
    }
    let gpr: Vec<_> = (0..32).filter(|&r| cpu_a.gpr[r] != cpu_b.gpr[r]).collect();
    let fpr: Vec<_> = (0..32).filter(|&r| cpu_a.fpr[r] != cpu_b.fpr[r]).collect();
    let ram: Vec<_> = (0..RAM).filter(|&k| a.ram[k] != b.ram[k]).take(8).collect();
    Some(format!(
        "at {} and {}, pc {:08x}/{:08x}, gpr {gpr:?} fpr {fpr:?} ram {ram:x?} cr {:08x}/{:08x} xer {:08x}/{:08x} \
         lr {:08x}/{:08x} ctr {:08x}/{:08x} msr {:08x}/{:08x} srr0 {:08x}/{:08x} device {}",
        cpu_a.icount,
        cpu_b.icount,
        cpu_a.pc,
        cpu_b.pc,
        cpu_a.cr,
        cpu_b.cr,
        cpu_a.xer,
        cpu_b.xer,
        cpu_a.lr,
        cpu_b.lr,
        cpu_a.ctr,
        cpu_b.ctr,
        cpu_a.msr,
        cpu_b.msr,
        cpu_a.srr0,
        cpu_b.srr0,
        a.device == b.device
    ))
}

/// Run program `seed` for `runs` stretches of the `lengths`, as a
/// machine would (a block where one fits in the stretch and before the
/// decrementer passes zero, else the interpreter), with the interpreter
/// alone beside it: the same after every block.
fn alike(seed: u64, lengths: &[u64], runs: usize) -> Stats {
    let (cpu, m) = machine(seed);
    alike_from(cpu, m, seed, lengths, runs)
}

/// The same of a machine as it is given.
fn alike_from(cpu: Cpu, m: Machine, seed: u64, lengths: &[u64], runs: usize) -> Stats {
    let mut jit = PpcJit::<Machine>::new(false).unwrap();
    // Every other program with the optimiser.
    jit.set_optimise(seed % 4 == 1);
    // And some a block at a time.
    jit.chain = !seed.is_multiple_of(5);
    alike_on(&mut jit, cpu, m, seed, lengths, runs)
}

/// The same with `jit` as it is given.
fn alike_on(
    jit: &mut PpcJit<Machine>,
    mut cpu_a: Cpu,
    mut a: Machine,
    seed: u64,
    lengths: &[u64],
    runs: usize,
) -> Stats {
    let (mut cpu_b, mut b) = (cpu_a.clone(), a.clone());
    for k in 0..runs {
        let until = cpu_a.icount + lengths[k % lengths.len()];
        while cpu_a.icount < until {
            let from = cpu_a.pc;
            let mut ra = None;
            if !cpu_a.waiting && !cpu_a.interrupt_ready() {
                let room = until.min(cpu_a.dec_quiet_until()).saturating_sub(cpu_a.icount);
                // Loops in a block: for some programs always, for some
                // never, for some a little way on.
                let loops = match seed % 3 {
                    0 => u64::MAX,
                    1 => 0,
                    _ => cpu_a.icount + 20,
                };
                a.limit = cpu_a.icount + room;
                ra = jit.enter(&mut cpu_a, &mut a, room, loops);
                assert!(cpu_a.icount <= a.limit, "seed {seed}, run {k}, from {from:08x}: past what it was let");
                // A block on its own (to be run again and compared,
                // in a machine) does not go on past the device.
                assert!(jit.chain || a.resumed == 0, "seed {seed}, run {k}, from {from:08x}: went on, on its own");
            }
            let block = ra.is_some();
            let ra = ra.unwrap_or_else(|| {
                a.begin(cpu_a.pc, cpu_a.icount);
                cpu_a.step(&mut a)
            });
            cpu_a.icount += std::mem::take(&mut a.waited);
            let mut rb = Ok(());
            while rb.is_ok() && cpu_b.icount < cpu_a.icount {
                b.begin(cpu_b.pc, cpu_b.icount);
                rb = cpu_b.step(&mut b);
                cpu_b.icount += std::mem::take(&mut b.waited);
            }
            let what = differ(&cpu_a, &a, &cpu_b, &b);
            if ra != rb || what.is_some() {
                let words: Vec<String> = (0..MAX_BLOCK as u32)
                    .map_while(|i| b.fetch(from + 4 * i))
                    .take((cpu_a.icount.max(cpu_b.icount) - (cpu_b.icount.min(cpu_a.icount)).min(until)) as usize + 8)
                    .enumerate()
                    .map(|(i, w)| {
                        format!("  {:08x} {w:08x} {}", from + 4 * i as u32, ::ppc::decode(from + 4 * i as u32, w))
                    })
                    .collect();
                panic!(
                    "seed {seed}, run {k}, from {from:08x} (a block: {block}): {ra:?} and {rb:?}; {}\n{}",
                    what.unwrap_or_default(),
                    words.join("\n")
                );
            }
            if ra.is_err() {
                return jit.stats;
            }
        }
    }
    jit.stats
}

/// A page the data TLB maps is loaded from in line once it has been
/// reached through the bus, and no longer when its entry is replaced
/// (`tlbld`), dropped (`tlbie`) or another segment's (`mtsr`).
#[test]
fn a_page_the_tlb_maps_is_left_when_its_entry_changes() {
    let lwz = |d: u32, a: u32, at: u32| 32 << 26 | d << 21 | a << 16 | at;
    let x = |xo: u32, s: u32, b: u32| 31 << 26 | s << 21 | b << 11 | xo << 1;
    let program = [
        lwz(3, 4, 0),
        lwz(5, 4, 4),
        x(978, 0, 4),
        lwz(6, 4, 0),
        lwz(7, 4, 4),
        x(306, 0, 4),
        lwz(9, 4, 0),
        x(978, 0, 4),
        lwz(10, 4, 0),
        lwz(11, 4, 4),
        x(210, 8, 0),
        lwz(12, 4, 0),
        lwz(13, 4, 4),
        18 << 26 | CODE | 2,
    ];
    for seed in 0..12 {
        let (mut cpu, mut m) = machine(seed * 2 + 1);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        cpu.msr = ::ppc::cpu::MSR_DR;
        (cpu.dbat, cpu.sr, cpu.dtlb) = ([[0; 2]; 4], [0; 16], Default::default());
        cpu.dtlb.load(0x6_0000, 0, 0, 0x1082);
        cpu.tlb_regs[6] = 0x2082;
        (cpu.gpr[4], cpu.gpr[8]) = (0x6_0000, 1);
        let s = alike_from(cpu, m, seed, &[1, 2, 3, 50][seed as usize % 4..], 40);
        assert!(s.blocks > 0);
    }
}

/// A block whose page the instruction TLB does not hold when it is
/// reached is kept for when it does again (the program drops its own
/// page each time round, and the miss handler puts it back), and one
/// whose page has moved is not.
#[test]
fn a_block_is_kept_while_the_tlb_does_not_hold_its_page() {
    let x = |xo: u32, s: u32, b: u32| 31 << 26 | s << 21 | b << 11 | xo << 1;
    let place = |m: &mut Machine, at: u32, words: &[u32]| {
        for (k, w) in words.iter().enumerate() {
            m.ram[at as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
    };
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let rfi = 0x4c00_0064;
    const PAGE: u32 = 0x6_0000;
    for moves in [false, true] {
        let (mut cpu, mut m) = machine(1);
        // addi r3, r3, 1; addi r5, r5, 1; tlbie r4; b to the start
        let program = [addi(3, 3, 1), addi(5, 5, 1), x(306, 0, 4), 18 << 26 | (PAGE & 0x3ff_fffc) | 2];
        place(&mut m, CODE, &program);
        place(&mut m, CODE + 0x1000, &program);
        // The miss on a fetch: tlbli r4; rfi. With `moves` the entry's
        // address goes from one copy of the program to the other each
        // time (xor r9, r9, r10; mtspr rpa, r9).
        let to_other =
            [31 << 26 | 9 << 21 | 9 << 16 | 10 << 11 | 316 << 1, 31 << 26 | 9 << 21 | 22 << 16 | 30 << 11 | 467 << 1];
        let handler: Vec<u32> = to_other.into_iter().filter(|_| moves).chain([x(1010, 0, 4), rfi]).collect();
        place(&mut m, 0x1000, &handler);
        cpu.msr = ::ppc::cpu::MSR_IR;
        (cpu.ibat, cpu.sr, cpu.itlb) = ([[0; 2]; 4], [0; 16], Default::default());
        (cpu.gpr[3], cpu.gpr[4], cpu.gpr[5]) = (0, PAGE, 0);
        (cpu.gpr[9], cpu.gpr[10]) = (CODE | 0x182, 0x1000);
        cpu.tlb_regs[6] = CODE | 0x182;
        cpu.pc = PAGE;
        let s = alike_from(cpu, m, 4, &[50], 200);
        if moves {
            assert!(s.moved > 100, "{s:?}");
        } else {
            assert!(s.blocks < 10 && s.moved == 0 && s.runs > 1_000, "{s:?}");
        }
    }
}

/// Blocks in pages the instruction TLB places, calling and returning
/// to each other across pages, follow one another in the dispatcher
/// with the TLB's least recently used bits as fetches leave
/// them: two pages of one set, a third that takes one's place (the miss
/// handler loads it), and one of another set; entries dropped, and the
/// segment another's, now and then.
#[test]
fn blocks_in_pages_the_tlb_places_follow_one_another() {
    let place = |m: &mut Machine, at: u32, words: &[u32]| {
        for (k, w) in words.iter().enumerate() {
            m.ram[at as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
    };
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by & 0xffff;
    let x = |xo: u32, s: u32, b: u32| 31 << 26 | s << 21 | b << 11 | xo << 1;
    let spr = |n: u32, r: u32, xo: u32| 31 << 26 | r << 21 | (n & 31) << 16 | (n >> 5) << 11 | xo << 1;
    let (bl, ba) = (|to: u32| 18 << 26 | to | 3, |to: u32| 18 << 26 | to | 2);
    const BLR: u32 = 0x4e80_0020;
    // Pages 0, 0 and 0 of the TLB's sets, and 1; where the handler has
    // them: 0x1000 above their address's bits 17 to 19, in page order.
    let (a, b, c, d) = (0x6_0000u32, 0x8_0000u32, 0xa_0000u32, 0xe_1000u32);
    for seed in 0..10u64 {
        let (mut cpu, mut m) = machine(seed * 2 + 1);
        // bl b; bl c; bl d; addi r3, r3, 1; andi. r6, r3, 0x1f; bne a;
        // andi. r6, r3, 0x60; bne 1f; tlbie r4; b a;
        // 1: xor r11, r11, r12; mtsr 0, r11; b a
        place(
            &mut m,
            0x4000,
            &[
                bl(b),
                bl(c),
                bl(d),
                addi(3, 3, 1),
                28 << 26 | 3 << 21 | 6 << 16 | 0x1f,
                16 << 26 | 4 << 21 | 2 << 16 | 0x14u32.wrapping_neg() & 0xfffc,
                28 << 26 | 3 << 21 | 6 << 16 | 0x60,
                16 << 26 | 4 << 21 | 2 << 16 | 0xc,
                x(306, 0, 4),
                ba(a),
                31 << 26 | 11 << 21 | 11 << 16 | 12 << 11 | 316 << 1,
                31 << 26 | 11 << 21 | 210 << 1,
                ba(a),
            ],
        );
        // mflr r8; addi r7, r7, 1; bl d; mtlr r8; blr
        place(&mut m, 0x5000, &[spr(8, 8, 339), addi(7, 7, 1), bl(d), spr(8, 8, 467), BLR]);
        place(&mut m, 0x6000, &[addi(9, 9, 1), BLR]);
        // add r10, r10, r7; blr
        place(&mut m, 0x8000, &[31 << 26 | 10 << 21 | 10 << 16 | 7 << 11 | 266 << 1, BLR]);
        // The miss on a fetch: mfspr r1, imiss; rlwinm r2, r1, 27, 17,
        // 19; addi r2, r2, 0x1182; mtspr rpa, r2; tlbli r1; rfi.
        place(
            &mut m,
            0x1000,
            &[
                spr(980, 1, 339),
                21 << 26 | 1 << 21 | 2 << 16 | 27 << 11 | 17 << 6 | 19 << 1,
                addi(2, 2, 0x1182),
                spr(982, 2, 467),
                x(1010, 0, 1),
                0x4c00_0064,
            ],
        );
        cpu.msr = ::ppc::cpu::MSR_IR;
        (cpu.ibat, cpu.sr, cpu.itlb) = ([[0; 2]; 4], [0; 16], Default::default());
        (cpu.gpr[3], cpu.gpr[4], cpu.gpr[7], cpu.gpr[11], cpu.gpr[12]) = (0, c, 0, 0, 5);
        cpu.pc = a;
        let lengths: &[u64] = if seed < 5 { &[4000] } else { &[1, 2, 3, 7, 50, 1000] };
        let s = alike_from(cpu, m, seed, lengths, 60);
        assert!(seed.is_multiple_of(5) || s.looked > 1_000, "seed {seed}: {s:?}");
    }
}

/// Every arithmetic instruction on operands of every kind (the host's
/// arithmetic in line, where a block takes it for `ppc::fp`'s), then
/// on its results, and on registers that were a single's and are a
/// double's now.
#[test]
fn floating_point_in_a_block_is_the_interpreters() {
    let a_form =
        |op: u32, xo: u32, d: u32, a: u32, b: u32, c: u32| op << 26 | d << 21 | a << 16 | b << 11 | c << 6 | xo << 1;
    // The FPSCR as f0 has it (mtfsf), so that each pass raises its own
    // flags; and after each of the first instructions the FPSCR to
    // memory (mffs, stfd), so that each one's class of result is seen.
    // The condition register all clear first (li, mtcrf), so that every
    // compare's field is one it changes.
    let mut program =
        vec![63 << 26 | 0xff << 17 | 711 << 1, 14 << 26 | 6 << 21, 31 << 26 | 6 << 21 | 0xff << 12 | 144 << 1];
    // fadd, fsub, fmul, fdiv, fmadd, fmsub, fnmadd, fnmsub of f1, f2, f3:
    // a double's, then a single's.
    for (k, xo) in [21, 20, 25, 18, 29, 28, 31, 30].into_iter().enumerate() {
        let (b, c) = if xo == 25 {
            (0, 3)
        } else if xo < 25 {
            (2, 0)
        } else {
            (2, 3)
        };
        for (n, op) in [63, 59].into_iter().enumerate() {
            let d = 4 + 2 * k as u32 + n as u32;
            program.extend([
                a_form(op, xo, d, 1, b, c),
                63 << 26 | 31 << 21 | 583 << 1,
                54 << 26 | 31 << 21 | 4 << 16 | (8 * d),
            ]);
        }
    }
    program.extend([
        // Of their results.
        a_form(59, 21, 20, 5, 7, 0),
        a_form(59, 25, 21, 9, 0, 20),
        a_form(59, 18, 22, 20, 11, 0),
        a_form(59, 29, 22, 5, 21, 13),
        // A single's result (f20), then a double's over it, used.
        a_form(63, 21, 20, 1, 2, 0),
        a_form(59, 21, 21, 20, 1, 0),
        // A single loaded, used, then a double loaded over it and used.
        48 << 26 | 23 << 21 | 4 << 16,
        a_form(59, 21, 24, 23, 23, 0),
        50 << 26 | 23 << 21 | 4 << 16 | 8,
        a_form(59, 21, 25, 23, 1, 0),
        // fmr and fneg: of the double, of a single.
        63 << 26 | 26 << 21 | 23 << 11 | 72 << 1,
        a_form(59, 25, 27, 26, 0, 26),
        63 << 26 | 28 << 21 | 5 << 11 | 40 << 1,
        a_form(59, 21, 29, 28, 28, 0),
        a_form(63, 21, 30, 28, 23, 0),
        a_form(59, 20, 24, 30, 5, 0),
    ]);
    // Compares (in a block: the condition register's field, and
    // FPSCR[FPCC] over the class the arithmetic before left), the
    // FPSCR to memory after: fcmpu, fcmpo, one after an arithmetic
    // instruction, an arithmetic instruction after one, two in a row;
    // then the condition register (mfcr).
    let compare = |ordered: u32, field: u32, a: u32, b: u32| 63 << 26 | field << 23 | a << 16 | b << 11 | ordered << 6;
    let fpscr_to = |at: u32| [63 << 26 | 31 << 21 | 583 << 1, 54 << 26 | 31 << 21 | 4 << 16 | at];
    program.push(compare(0, 1, 1, 2));
    program.extend(fpscr_to(0x200));
    program.push(compare(1, 6, 2, 3));
    program.extend(fpscr_to(0x208));
    program.extend([a_form(59, 21, 20, 1, 2, 0), compare(0, 2, 20, 3)]);
    program.extend(fpscr_to(0x210));
    program.extend([compare(0, 3, 3, 1), a_form(59, 25, 21, 1, 0, 3)]);
    program.extend(fpscr_to(0x218));
    program.extend([compare(0, 0, 1, 1), compare(1, 5, 5, 7), compare(0, 7, 3, 2)]);
    program.extend(fpscr_to(0x220));
    // A register the block has a value of (a sum's), written again by
    // an instruction of each kind and stored: fmr, fnabs, a sum that
    // sets the condition register, fctiw that does, fsel, frsqrte,
    // frsp that does; none of them the interpreter's, so the block has
    // only what it kept. f14 and f15 are stored first (they are
    // results above).
    let x_form = |xo: u32, d: u32, b: u32| 63 << 26 | d << 21 | b << 11 | xo << 1;
    let stfd = |s: u32, at: u32| 54 << 26 | s << 21 | 4 << 16 | at;
    program.extend([stfd(14, 0x300), stfd(15, 0x308)]);
    let again = [
        x_form(72, 14, 3),
        x_form(136, 14, 3),
        a_form(63, 21, 14, 2, 3, 0) | 1,
        x_form(14, 14, 3) | 1,
        a_form(63, 23, 14, 1, 2, 3),
        x_form(26, 14, 3),
        x_form(12, 14, 3) | 1,
    ];
    for (k, w) in again.into_iter().enumerate() {
        program.extend([a_form(63, 21, 14, 1, 2, 0), w, stfd(14, 0x310 + 8 * k as u32)]);
    }
    // And what the block keeps of a register beside its double: the
    // word fctiw made (stfiwx), the single of a single's sum, of
    // frsp's and of a loaded single (used, and stored as a single:
    // stfs), and of a double that is no single's value.
    let stfs = |s: u32, at: u32| 52 << 26 | s << 21 | 4 << 16 | at;
    program.extend([
        x_form(14, 15, 3),
        14 << 26 | 5 << 21 | 4 << 16 | 0x350,
        31 << 26 | 15 << 21 | 5 << 11 | 983 << 1,
        stfd(15, 0x358),
        a_form(59, 21, 15, 1, 2, 0),
        stfs(15, 0x360),
        a_form(59, 21, 14, 15, 15, 0),
        stfs(14, 0x364),
        x_form(12, 15, 3),
        stfs(15, 0x368),
        a_form(59, 25, 14, 15, 0, 15),
        stfd(14, 0x370),
        48 << 26 | 15 << 21 | 4 << 16,
        stfs(15, 0x378),
        a_form(59, 20, 14, 15, 1, 0),
        stfd(14, 0x380),
        a_form(63, 21, 15, 1, 3, 0),
        stfs(15, 0x388),
        stfs(3, 0x38c),
        // An infinity loaded as a single (not the host's conversion),
        // used as one.
        48 << 26 | 15 << 21 | 4 << 16 | 0x10,
        a_form(59, 21, 14, 15, 1, 0),
        stfd(14, 0x390),
        stfs(15, 0x398),
        // A signalling NaN loaded as a single and stored as one: as
        // it was (the host's conversion would quiet it).
        48 << 26 | 15 << 21 | 4 << 16 | 0x14,
        stfs(15, 0x39c),
    ]);
    // The rounding changed in the block, after it has been asked about
    // (mtfsfi: to zero), and what rounds then: a sum, a product, fctiw.
    program.extend([
        31 << 26 | 20 << 21 | 19 << 1,
        63 << 26 | 7 << 23 | 1 << 12 | 134 << 1,
        a_form(59, 21, 22, 1, 2, 0),
        a_form(59, 25, 23, 1, 0, 3),
        a_form(63, 14, 24, 0, 2, 0),
    ]);
    program.extend(fpscr_to(0x228));
    program.push(18 << 26 | CODE | 2);
    // Pairs whose product as a double is half way between two singles
    // and is not the exact product, which is above it (the first and
    // third) or below: the single is the exact product's. And two
    // whose product as a double is the next double above half way,
    // the exact product under it.
    let ties: [(u64, u64); 6] = [
        (0x418d_0f92_c800_0000, 0x3f7a_7540_43ec_487b),
        (0x418d_52b3_8800_0000, 0x3f7c_9fc2_b6e0_3c93),
        (0x418f_1d63_1800_0000, 0x3f74_a361_40f5_62cd),
        (0x418e_d065_6800_0000, 0x3f78_e633_0d83_14b3),
        (0x4189_6011_0800_0000, 0x3f7f_d038_70c7_33ae),
        (0x418e_df4b_b800_0000, 0x3f7c_be8f_cedb_65b8),
    ];
    let odd = [
        0.0,
        -0.0,
        1.0,
        -1.5,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001),
        f64::MIN_POSITIVE / 4.0,
        f64::MAX,
        -f64::MAX,
        f64::from(f32::MIN_POSITIVE) / 8.0,
        -f64::from(f32::MIN_POSITIVE),
        f64::from(f32::MAX),
        0.1,
        1.0e-30,
        3.0e38,
        16_777_217.0,
        1.0 + f64::EPSILON,
        f64::from(f32::from_bits(1)),
    ];
    let cases = if cfg!(debug_assertions) { 160 } else { 1600 };
    let mut r = Rng(7);
    for case in 0..cases {
        let (mut cpu, mut m) = machine(1);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        m.ram[0x8000..0x8004].copy_from_slice(&1.5f32.to_be_bytes());
        m.ram[0x8008..0x8010].copy_from_slice(&0.1f64.to_be_bytes());
        m.ram[0x8010..0x8014].copy_from_slice(&f32::NEG_INFINITY.to_be_bytes());
        m.ram[0x8014..0x8018].copy_from_slice(&0x7f80_0001u32.to_be_bytes());
        cpu.msr = ::ppc::cpu::MSR_FP;
        cpu.gpr[4] = 0x8000;
        // Each pair of the odd ones, then any three of all kinds.
        let any = |r: &mut Rng| match r.next() % 3 {
            0 => odd[r.next() as usize % odd.len()],
            1 => f64::from(r.next() as i16 as f32 / 16.0),
            _ => f64::from(r.next() as i32) / 256.0,
        };
        let (a, b, c) = if case < 24 {
            // Each of the pairs, each way round and with each sign.
            let (x, y) = ties[case % 6];
            let (x, y) = if case % 12 < 6 { (x, y) } else { (y, x) };
            let x = f64::from_bits(x ^ u64::from(case >= 12) << 63);
            (x, any(&mut r), f64::from_bits(y))
        } else if case - 24 < odd.len() * odd.len() {
            let case = case - 24;
            (odd[case % odd.len()], odd[case / odd.len()], odd[(case * 7 + 3) % odd.len()])
        } else {
            (any(&mut r), any(&mut r), any(&mut r))
        };
        (cpu.fpr[1], cpu.fpr[2], cpu.fpr[3]) = (a.to_bits(), b.to_bits(), c.to_bits());
        cpu.fpr[0] = u64::from(case % 7 == 6);
        let s = alike_from(cpu, m, case as u64 * 3, &[12 * program.len() as u64 + 3], 1);
        assert!(s.ran >= 4 * program.len() as u64, "case {case}: {s:?}");
    }
}

/// A block that goes on past the device (`Host::resume`) has the time
/// the access took in its count from there, and it and the blocks after
/// it run no further than the machine then lets: here the device is
/// read, then 150 instructions follow in three blocks, and the machine
/// lets fewer than the second block's after each read it lets go on.
#[test]
fn a_block_goes_on_past_the_device_only_as_far_as_it_is_let() {
    let mut program = vec![32 << 26 | 3 << 21 | 4 << 16, 31 << 26 | 3 << 21 | 6 << 16 | 4 << 11 | 151 << 1];
    program.extend((0..150).map(|k| 14 << 26 | 5 << 21 | 5 << 16 | k));
    program.push(18 << 26 | CODE | 2);
    let mut went_on = 0;
    for seed in 0..40 {
        let (mut cpu, mut m) = machine(seed);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        (cpu.gpr[4], cpu.gpr[6]) = (0x8000_0000, 0x10);
        went_on += alike_from(cpu, m, seed, &[4096, 300, 7], 12).went_on;
    }
    assert!(went_on > 1000, "{went_on}");
}

/// The other instructions a block has of its own or by a short call:
/// the rounding to a single and the conversion to a word (the host's,
/// where that is `ppc::fp`'s), the estimates, `fsel`, `mcrfs`, the word
/// of a register stored (`stfiwx`), the divides with the quotients that
/// cannot be had, the decrementer read, and those that do nothing
/// here. On operands of every kind, the FPSCR to memory after each.
#[test]
fn conversions_estimates_and_divides_in_a_block_are_the_interpreters() {
    let a_form =
        |op: u32, xo: u32, d: u32, a: u32, b: u32, c: u32| op << 26 | d << 21 | a << 16 | b << 11 | c << 6 | xo << 1;
    let x = |xo: u32, d: u32, a: u32, b: u32| 31 << 26 | d << 21 | a << 16 | b << 11 | xo << 1;
    let mut program = vec![63 << 26 | 0xff << 17 | 711 << 1];
    let floating = [
        // frsp of each; fctiwz of each; fctiw.
        a_form(63, 12, 4, 0, 1, 0),
        a_form(63, 12, 5, 0, 2, 0),
        a_form(63, 12, 6, 0, 3, 0),
        a_form(63, 15, 7, 0, 1, 0),
        a_form(63, 15, 8, 0, 2, 0),
        a_form(63, 15, 9, 0, 3, 0),
        a_form(63, 14, 10, 0, 1, 0),
        // fres, frsqrte, fsel twice.
        a_form(59, 24, 11, 0, 1, 0),
        a_form(63, 26, 12, 0, 2, 0),
        a_form(63, 23, 13, 1, 2, 3),
        a_form(63, 23, 14, 3, 1, 2),
        // frsp. and fctiwz. (CR1 too).
        a_form(63, 12, 15, 0, 1, 0) | 1,
        a_form(63, 15, 16, 0, 2, 0) | 1,
        // A single's instruction on what frsp left (singles), and on
        // what fctiwz left (not one).
        a_form(59, 21, 17, 4, 5, 0),
        a_form(59, 21, 18, 7, 6, 0),
        a_form(59, 25, 19, 15, 0, 4),
        // An estimate (a double) over what frsp left, used by a
        // single's instruction.
        a_form(63, 26, 4, 0, 2, 0),
        a_form(59, 21, 20, 4, 5, 0),
        // mcrfs of three fields, after a compare (cmpwi cr0, r11, 0).
        11 << 26 | 11 << 16,
        63 << 26 | 2 << 23 | 64 << 1,
        63 << 26 | 3 << 23 | 3 << 18 | 64 << 1,
        63 << 26 | 1 << 23 | 1 << 18 | 64 << 1,
    ];
    for (k, w) in floating.into_iter().enumerate() {
        program.extend([w, 63 << 26 | 31 << 21 | 583 << 1, 54 << 26 | 31 << 21 | 4 << 16 | (0x100 + 8 * k as u32)]);
    }
    program.extend([
        // With nothing of the interpreter's between (it would have the
        // block forget what it knows): frsp, and its result used by a
        // single's instruction; fsel (a double) over it, used again;
        // a compare (of r12: cmpwi), mcrfs, the condition register read.
        a_form(63, 12, 22, 0, 3, 0),
        a_form(59, 21, 23, 22, 22, 0),
        a_form(63, 23, 22, 1, 2, 3),
        a_form(59, 21, 24, 22, 23, 0),
        11 << 26 | 12 << 16,
        63 << 26 | 2 << 23 | 3 << 18 | 64 << 1,
        x(19, 19, 0, 0),
        // stfiwx of a converted word and of a double's low word, to
        // memory and to the device; mfcr.
        x(983, 7, 4, 6),
        x(983, 1, 4, 7),
        x(983, 8, 5, 6),
        x(19, 9, 0, 0),
        // divw, divwu, and with CR0 the other way round; mfcr.
        x(491, 10, 11, 12),
        x(459, 13, 11, 12),
        x(491, 14, 12, 11) | 1,
        x(459, 15, 12, 11) | 1,
        x(19, 16, 0, 0),
        // sync, eieio, dcbf, dcbst, dcbt, dcbtst.
        x(598, 0, 0, 0),
        x(854, 0, 0, 0),
        x(86, 0, 4, 6),
        x(54, 0, 4, 6),
        x(278, 0, 4, 6),
        x(246, 0, 5, 6),
        // mfspr r17, DEC; and r17 used.
        x(339, 17, 22, 0),
        x(266, 18, 17, 10),
        18 << 26 | CODE | 2,
    ]);
    let odd = [
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.5,
        -2.5,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001),
        2_147_483_647.0,
        2_147_483_647.5,
        2_147_483_648.0,
        -2_147_483_648.0,
        -2_147_483_648.5,
        -2_147_483_649.0,
        1.0e300,
        -3.0e38,
        f64::MAX,
        f64::MIN_POSITIVE / 4.0,
        f64::from(f32::MIN_POSITIVE) / 8.0,
        f64::from(f32::MAX) * 1.000_000_1,
        16_777_217.0,
        0.1,
    ];
    let whole = [0x8000_0000, u32::MAX, 0, 1, 7, 0x7fff_ffff, 0xffff_fff9, 1000];
    let cases = if cfg!(debug_assertions) { 200 } else { 2400 };
    let mut r = Rng(11);
    for case in 0..cases {
        let (mut cpu, mut m) = machine(1);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        // One in five not the supervisor (the decrementer is its).
        cpu.msr = ::ppc::cpu::MSR_FP | if case % 5 == 4 { ::ppc::cpu::MSR_PR } else { 0 };
        (cpu.gpr[4], cpu.gpr[5], cpu.gpr[6], cpu.gpr[7]) = (0x8000, 0x8000_0000, 0x400, 0x404);
        let any = |r: &mut Rng| match r.next() % 3 {
            0 => odd[r.next() as usize % odd.len()],
            1 => f64::from(r.next() as i16 as f32 / 16.0),
            _ => f64::from(r.next() as i32) * 1.5,
        };
        let (a, b, c) = if case < odd.len() * odd.len() {
            (odd[case % odd.len()], odd[case / odd.len()], odd[(case * 5 + 1) % odd.len()])
        } else {
            (any(&mut r), any(&mut r), any(&mut r))
        };
        (cpu.fpr[1], cpu.fpr[2], cpu.fpr[3]) = (a.to_bits(), b.to_bits(), c.to_bits());
        // One in seven rounding another way.
        cpu.fpr[0] = u64::from(case % 7 == 6) * (1 + case as u64 % 3);
        (cpu.gpr[11], cpu.gpr[12]) = if case < 64 {
            (whole[case % 8], whole[case / 8])
        } else {
            (r.next() >> (r.next() % 32), r.next() >> (r.next() % 32))
        };
        let s = alike_from(cpu, m, case as u64 * 3, &[12 * program.len() as u64 + 3], 1);
        assert!(s.ran >= 4 * program.len() as u64, "case {case}: {s:?}");
    }
}

/// A program that stores beside its code, on the page its blocks were
/// made from: they are kept (none is translated again, the page is not
/// given up), whether the machine notes every write to a watched page
/// or only those to its code's words.
#[test]
fn a_block_is_kept_when_data_beside_it_is_written() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let stw = |s: u32, a: u32, d: u32| 36 << 26 | s << 21 | a << 16 | d;
    let program = [addi(3, 3, 1), stw(3, 0, CODE + 0x800), 18 << 26 | CODE | 2];
    for (seed, words) in [(1, false), (2, true), (3, false), (4, true)] {
        let (mut cpu, mut m) = machine(seed * 6 + 1);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        m.code = words.then(HashSet::new);
        (cpu.msr, cpu.gpr[3]) = (0, 0);
        let s = alike_from(cpu, m, seed, &[1, 2, 3, 50, 400], 60);
        assert!(s.ran > 1000, "{s:?}");
        // A block from each instruction at most (a store to a watched
        // page ends one), each made once.
        assert!(s.blocks <= program.len() as u64, "{s:?}");
        assert_eq!((s.rewritten, s.given_up), (0, 0), "{s:?}");
        // Noted, and found the same, only if every write is.
        assert_eq!(s.kept > 0, !words, "{s:?}");
    }
}

/// A program that writes over its own code, the instruction it runs
/// next: the block made from that goes each time, and runs as the
/// interpreter's (the new instruction) until the page is given up.
#[test]
fn a_block_written_over_is_dropped() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let stw = |s: u32, a: u32, d: u32| 36 << 26 | s << 21 | a << 16 | d;
    let xor = |a: u32, s: u32, b: u32| 31 << 26 | s << 21 | a << 16 | b << 11 | 316 << 1;
    let (one, two) = (addi(5, 5, 1), addi(5, 5, 2));
    let program =
        [xor(4, 4, 7), stw(4, 0, CODE + 0x10), 18 << 26 | (CODE + 0x10) | 2, 0x6000_0000, one, 18 << 26 | CODE | 2];
    for (seed, words) in [(1, false), (2, true), (3, false), (4, true)] {
        let (mut cpu, mut m) = machine(seed * 6 + 5);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        m.code = words.then(HashSet::new);
        (cpu.msr, cpu.gpr[4], cpu.gpr[5], cpu.gpr[7]) = (0, one, 0, one ^ two);
        let s = alike_from(cpu, m, seed, &[1, 2, 3, 50, 400], 60);
        assert!(s.rewritten > 0 && s.given_up == 1, "{s:?}");
    }
}

#[test]
fn random_programs_run_as_interpreted() {
    let programs = if cfg!(debug_assertions) { 40 } else { 600 };
    let mut total = Stats::default();
    for seed in 0..programs {
        for lengths in [&[1, 2, 3, 7, 50, 1000][..], &[4096]] {
            let s = alike(seed * 2 + 1, lengths, 60);
            total.blocks += s.blocks;
            total.ran += s.ran;
            total.interpreted += s.interpreted;
            total.rewritten += s.rewritten;
            total.went_on += s.went_on;
        }
    }
    // The programs do run translated, do write their own code, and do
    // go on in a block past the device.
    assert!(total.blocks > programs && total.ran > 1000 * programs, "{total:?}");
    assert!(total.went_on > programs, "{total:?}");
    assert!(total.rewritten > 0, "{total:?}");
}

/// Two JITs that share their translations (`PpcJit::beside`, run-ahead's
/// two machines), each on a machine of its own: one takes what the other
/// made only where its machine has the very instructions it was made
/// from, and runs as the interpreter either way. Here two programs alike
/// but for the first instruction of their loop, at the same address: a
/// JIT beside one that ran the first translates the second itself
/// (nothing taken), whichever ran first; and on the same program it
/// takes every block and translates nothing.
#[test]
fn a_jit_beside_another_takes_its_code_only_for_the_same_instructions() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    // Every instruction another (the branch back absolute in one and
    // relative in the other).
    let back = |by: u32| if by == 1 { 18 << 26 | CODE | 2 } else { 18 << 26 | (-8i32 as u32 & 0x03ff_fffc) };
    let program = |by: u32| [addi(5, 5, by), addi(6, 6, by), back(by)];
    let on = |by: u32| {
        let (mut cpu, mut m) = machine(7);
        for (k, w) in program(by).iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        (cpu.msr, cpu.gpr[5], cpu.gpr[6]) = (0, 0, 0);
        (cpu, m)
    };
    let lengths = [1, 2, 3, 50, 400];
    for (first, second) in [(1, 2), (2, 1)] {
        let mut a = PpcJit::<Machine>::new(false).unwrap();
        let (cpu, m) = on(first);
        let s = alike_on(&mut a, cpu, m, 1, &lengths, 60);
        assert!(s.blocks > 0 && s.ran > 1000 && s.shared == 0, "{s:?}");
        let mut b = a.beside(false);
        assert!(b.shares_with(&a));
        let (cpu, m) = on(second);
        let s = alike_on(&mut b, cpu, m, 1, &lengths, 60);
        assert!(s.blocks > 0 && s.ran > 1000, "{s:?}");
        assert_eq!(s.shared, 0, "the other's instructions taken: {s:?}");
        // The same program beside either: all taken.
        for jit in [&a, &b] {
            let mut c = jit.beside(false);
            let (cpu, m) = on(second);
            let s = alike_on(&mut c, cpu, m, 1, &lengths, 60);
            assert!(s.blocks > 0 && s.ran > 1000, "{s:?}");
            assert_eq!((s.shared, s.code_bytes), (s.blocks, 0), "{s:?}");
        }
    }
}

/// A scout (`PpcJit::scout_beside`): what it translated running a program
/// ahead is in the store (`share_finished`), and a JIT that then runs the
/// same program takes all of it, translating nothing, each block from the
/// first time it is reached (so more runs in blocks than without the
/// scout, where a start is interpreted a few times first); beside a scout
/// that ran another program at the same addresses, it takes nothing. As
/// the interpreter either way.
#[test]
fn a_scouts_translations_are_taken_where_they_are_the_same() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let back = |by: u32| if by == 1 { 18 << 26 | CODE | 2 } else { 18 << 26 | (-8i32 as u32 & 0x03ff_fffc) };
    let program = |by: u32| [addi(5, 5, by), addi(6, 6, by), back(by)];
    let on = |by: u32| {
        let (mut cpu, mut m) = machine(7);
        for (k, w) in program(by).iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        (cpu.msr, cpu.gpr[5], cpu.gpr[6]) = (0, 0, 0);
        (cpu, m)
    };
    let lengths = [1, 2, 3, 50, 400];
    for (scouted, played) in [(1, 1), (2, 1)] {
        let mut game = PpcJit::<Machine>::new(false).unwrap();
        let mut scout = game.scout_beside(false);
        assert!(scout.shares_with(&game));
        let (cpu, mut m) = on(scouted);
        let s = alike_on(&mut scout, cpu, m.clone(), 1, &lengths, 60);
        assert!(s.blocks > 0, "{s:?}");
        scout.share_finished(&mut m);
        let (cpu, m) = on(played);
        let s = alike_on(&mut game, cpu, m, 1, &lengths, 60);
        assert!(s.blocks > 0 && s.ran > 1000, "{s:?}");
        if scouted == played {
            assert_eq!((s.shared, s.code_bytes), (s.blocks, 0), "{s:?}");
            let (cpu, m) = on(played);
            let alone = alike_on(&mut PpcJit::<Machine>::new(false).unwrap(), cpu, m, 1, &lengths, 60);
            assert!(s.ran > alone.ran, "taken no sooner: {s:?}, alone {alone:?}");
        } else {
            assert_eq!(s.shared, 0, "the other's instructions taken: {s:?}");
        }
    }
}

/// A program that writes over its own code (`a_block_written_over_is_dropped`)
/// beside a JIT that ran it already: the translations of both of the
/// instructions it writes are taken, each only while it is the one there;
/// and the first JIT takes its own again when what it was made from is
/// written back.
#[test]
fn a_jit_beside_another_takes_code_written_over_only_while_it_is_there() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let stw = |s: u32, a: u32, d: u32| 36 << 26 | s << 21 | a << 16 | d;
    let xor = |a: u32, s: u32, b: u32| 31 << 26 | s << 21 | a << 16 | b << 11 | 316 << 1;
    let (one, two) = (addi(5, 5, 1), addi(5, 5, 2));
    let program =
        [xor(4, 4, 7), stw(4, 0, CODE + 0x10), 18 << 26 | (CODE + 0x10) | 2, 0x6000_0000, one, 18 << 26 | CODE | 2];
    let on = || {
        let (mut cpu, mut m) = machine(29);
        for (k, w) in program.iter().enumerate() {
            m.ram[CODE as usize + 4 * k..][..4].copy_from_slice(&w.to_be_bytes());
        }
        m.code = Some(HashSet::new());
        (cpu.msr, cpu.gpr[4], cpu.gpr[5], cpu.gpr[7]) = (0, one, 0, one ^ two);
        (cpu, m)
    };
    let mut a = PpcJit::<Machine>::new(false).unwrap();
    let (cpu, m) = on();
    let s = alike_on(&mut a, cpu, m, 2, &[1, 2, 3, 50, 400], 60);
    // Its own translations taken again, when the instruction they were
    // made from is written back.
    assert!(s.rewritten > 0 && s.shared > 0 && s.shared < s.blocks, "{s:?}");
    let mut b = a.beside(false);
    let (cpu, m) = on();
    let s = alike_on(&mut b, cpu, m, 2, &[1, 2, 3, 50, 400], 60);
    assert!(s.rewritten > 0 && s.shared == s.blocks && s.code_bytes == 0, "{s:?}");
}

/// Random programs, each beside a JIT that ran another (other
/// instructions at the same addresses) and beside one that ran the same:
/// as the interpreter, taking nothing of the other's that is not the
/// same, and much of the same's.
#[test]
fn random_programs_beside_others_run_as_interpreted() {
    let programs = if cfg!(debug_assertions) { 8 } else { 60 };
    let lengths = [1, 2, 3, 7, 50, 1000];
    let (mut taken, mut blocks) = (0, 0);
    for seed in 0..programs {
        let seed = seed * 2 + 1;
        let mut first = PpcJit::<Machine>::new(false).unwrap();
        let (cpu, m) = machine(seed);
        alike_on(&mut first, cpu, m, seed, &lengths, 60);
        for other in [seed + 2, seed] {
            let mut jit = first.beside(false);
            jit.chain = !other.is_multiple_of(5);
            let (cpu, m) = machine(other);
            let s = alike_on(&mut jit, cpu, m, other, &lengths, 60);
            if other == seed {
                (taken, blocks) = (taken + s.shared, blocks + s.blocks);
            }
        }
    }
    assert!(taken > 0 && taken * 2 > blocks, "{taken} of {blocks} taken");
}

/// Random programs (which write over their own code) run by a JIT given
/// the hot-block list another JIT made running them, or running other
/// programs at the same addresses: as the interpreter either way, the
/// listed blocks translated ahead of the program, and blocks put in
/// beside those wanted (`install`) taken only where their code is still
/// what they were made from.
#[test]
fn random_programs_with_a_hot_list_run_as_interpreted() {
    let programs = if cfg!(debug_assertions) { 8 } else { 60 };
    let lengths = [1, 2, 3, 7, 50, 1000];
    let (mut ahead, mut stale) = (0, 0);
    for seed in 0..programs {
        let seed = seed * 2 + 1;
        let list = Arc::new(HotList::new());
        let mut first = PpcJit::<Machine>::new(false).unwrap();
        first.set_hot_list(list.clone(), seed);
        let (cpu, m) = machine(seed);
        let s = alike_on(&mut first, cpu, m, seed, &lengths, 60);
        assert_eq!(s.ahead, 0, "nothing listed yet: {s:?}");
        if list.is_empty() {
            // Stopped before a block was made.
            continue;
        }
        for other in [seed, seed + 2] {
            // A new JIT (a new session), its list from the first.
            let mut jit = PpcJit::<Machine>::new(false).unwrap();
            jit.set_hot_list(list.clone(), seed);
            jit.listed_every = 1;
            jit.chain = !other.is_multiple_of(5);
            let (cpu, m) = machine(other);
            let s = alike_on(&mut jit, cpu, m, other, &lengths, 60);
            ahead += s.ahead;
            stale += s.stale;
        }
    }
    assert!(ahead > programs, "{ahead} queued ahead");
    // Debug builds run too few programs to be sure of one.
    assert!(stale > 0 || cfg!(debug_assertions), "nothing written over before it was reached");
}

/// A block promoted (`two_tier`) whose optimised translation is
/// finished but not yet put in when its code is written over: once the
/// new instructions there are translated, what runs is theirs, and the
/// old one's translation is not filed under them for a JIT beside it
/// to take.
#[test]
fn a_promoted_translation_is_not_put_in_for_code_written_over() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let on = |first: u32| {
        let (mut cpu, mut m) = machine(31);
        for (at, w) in [(CODE, first), (CODE + 4, 18 << 26 | (CODE + 0x100) | 2), (CODE + 0x100, 18 << 26 | CODE | 2)] {
            m.ram[at as usize..][..4].copy_from_slice(&w.to_be_bytes());
        }
        cpu.msr = 0;
        (cpu, m)
    };
    // The block at `CODE` run once its translation is in (the
    // interpreter waits for it): what it added to r5, and its number.
    let run = |jit: &mut PpcJit<Machine>, cpu: &mut Cpu, m: &mut Machine| {
        let t0 = Instant::now();
        loop {
            (cpu.pc, cpu.gpr[5]) = (CODE, 0);
            if jit.enter(cpu, m, 2, 0).is_some() {
                let Some(&Slot::Block(id)) = jit.slots.get(&CODE) else { unreachable!() };
                return (cpu.gpr[5], id);
            }
            assert!(t0.elapsed() < Duration::from_secs(30), "never translated");
            std::thread::yield_now();
        }
    };
    let mut jit = PpcJit::<Machine>::new(false).unwrap();
    (jit.two_tier, jit.chain) = (true, false);
    let (mut cpu, mut m) = on(addi(5, 5, 1));
    let (by, id) = run(&mut jit, &mut cpu, &mut m);
    assert_eq!(by, 1);
    // Promoted, and the optimised translation back (not yet put in).
    jit.promote(&mut m, id);
    jit.jobs.finished(false, u32::MAX);
    m.write(CODE, 4, addi(5, 5, 2));
    jit.jobs.on = true;
    let here = run(&mut jit, &mut cpu, &mut m).0;
    // Beside it, a machine with the new code only.
    let mut b = jit.beside(false);
    let (mut cpu, mut m) = on(addi(5, 5, 2));
    let beside = run(&mut b, &mut cpu, &mut m).0;
    assert_eq!((here, beside), (2, 2), "the old instruction's translation ran: {:?}, {:?}", jit.stats, b.stats);
}

/// A machine whose memory is copied over from another's (run-ahead's
/// shadow): each copy that puts back the code it wrote over drops the
/// blocks made from what it wrote, but is not counted towards giving the
/// page up, however often it comes.
#[test]
fn code_put_back_by_a_copy_does_not_give_its_page_up() {
    let addi = |d: u32, a: u32, by: u32| 14 << 26 | d << 21 | a << 16 | by;
    let (mut cpu, mut m) = machine(37);
    for (at, w) in
        [(CODE, addi(5, 5, 1)), (CODE + 4, 18 << 26 | (CODE + 0x100) | 2), (CODE + 0x100, 18 << 26 | CODE | 2)]
    {
        m.ram[at as usize..][..4].copy_from_slice(&w.to_be_bytes());
    }
    cpu.msr = 0;
    let mut jit = PpcJit::<Machine>::new(false).unwrap();
    jit.chain = false;
    for k in 0..4 * MOST_REWRITES {
        let by = 1 + k % 2;
        for _ in 0..=HOT {
            (cpu.pc, cpu.gpr[5]) = (CODE, 0);
            if jit.enter(&mut cpu, &mut m, 2, 0).is_some() {
                break;
            }
        }
        assert_eq!(cpu.gpr[5], by, "copy {k}: {:?}", jit.stats);
        m.write(CODE, 4, addi(5, 5, 3 - by));
        jit.copied(&mut m);
    }
    assert!(jit.stats.rewritten >= 2 * MOST_REWRITES as u64 && jit.stats.given_up == 0, "{:?}", jit.stats);
}
