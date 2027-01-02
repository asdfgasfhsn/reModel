//! What of a program's code a run executes and where its indirect
//! branches go, and what a walk of the code from its entry points finds
//! without running it: the measurements a recompiler of the PowerPC
//! programs would start from (docs/hw/model3.md, "The programs' code").

use ppc::{decode, Flow};
use std::collections::{BTreeMap, BTreeSet};

/// The exception vectors a 603e has, as offsets a program's handlers
/// are at once it has moved them to RAM.
pub const VECTORS: [u32; 14] =
    [0x100, 0x200, 0x300, 0x400, 0x500, 0x600, 0x700, 0x800, 0x900, 0xc00, 0xd00, 0x1000, 0x1100, 0x1200];

/// The instructions a run has executed, a bit an instruction word of
/// the 32-bit address space's low part (the RAM) and of its top (the
/// program ROM), and its indirect branches.
pub struct Cover {
    low: Vec<u64>,
    high: Vec<u64>,
    /// The first address of the top part.
    high_base: u32,
    /// How many times each instruction word of the RAM ran.
    times: Vec<u64>,
    /// Instructions executed anywhere else.
    pub elsewhere: u64,
    /// Each branch through CTR or LR, and each `rfi`, that was not a
    /// plain return (to after a call, or to where an exception came
    /// from), with the addresses it went to.
    pub indirect: BTreeMap<u32, BTreeSet<u32>>,
    /// Where exceptions were taken from.
    interrupted: BTreeSet<u32>,
    /// Where the program ROM's code went into the RAM's, however it
    /// did (a return to an address it loaded, in the games seen).
    pub entries: BTreeSet<u32>,
}

fn set(bits: &mut [u64], word: usize) {
    bits[word >> 6] |= 1 << (word & 63);
}

fn words(bits: &[u64], base: u32) -> impl Iterator<Item = u32> + '_ {
    bits.iter().enumerate().flat_map(move |(k, &b)| {
        (0..64).filter(move |i| b >> i & 1 != 0).map(move |i| base.wrapping_add(((k * 64 + i) * 4) as u32))
    })
}

impl Cover {
    /// For a RAM of `ram` bytes at 0 and a program of `program` bytes
    /// at the top of memory.
    pub fn new(ram: usize, program: usize) -> Cover {
        Cover {
            low: vec![0; ram.div_ceil(256)],
            high: vec![0; program.div_ceil(256)],
            high_base: (program as u32).wrapping_neg(),
            times: vec![0; ram.div_ceil(256) * 64],
            elsewhere: 0,
            indirect: BTreeMap::new(),
            interrupted: BTreeSet::new(),
            entries: BTreeSet::new(),
        }
    }

    /// The instruction `word` at `pc` ran, and the next one to run is
    /// at `next`; `read` reads the code.
    pub fn ran(&mut self, pc: u32, word: u32, next: u32, read: impl Fn(u32) -> Option<u32>) {
        let at = (pc >> 2) as usize;
        if at < self.low.len() * 64 {
            set(&mut self.low, at);
            self.times[at] += 1;
        } else if pc >= self.high_base {
            set(&mut self.high, ((pc - self.high_base) >> 2) as usize);
        } else {
            self.elsewhere += 1;
        }
        if pc >= self.high_base && ((next >> 2) as usize) < self.low.len() * 64 {
            self.entries.insert(next);
        }
        if next == pc.wrapping_add(4) {
            return;
        }
        let known = match decode(pc, word).flow() {
            Flow::IndirectJump | Flow::CondIndirectJump | Flow::IndirectCall => false,
            // A return goes to after a call.
            Flow::Return | Flow::CondReturn => read(next.wrapping_sub(4))
                .is_some_and(|w| matches!(decode(0, w).flow(), Flow::Call(_) | Flow::IndirectCall)),
            Flow::ExceptionReturn => self.interrupted.contains(&next),
            _ => true,
        };
        if !known {
            self.indirect.entry(pc).or_default().insert(next);
        }
    }

    /// An exception was taken, to return to `from`: an `rfi` that goes
    /// there is a return.
    pub fn exception(&mut self, from: u32) {
        self.interrupted.insert(from);
    }

    /// The addresses of the instructions that ran, in the RAM and in
    /// the program ROM.
    pub fn ram(&self) -> impl Iterator<Item = u32> + '_ {
        words(&self.low, 0)
    }

    pub fn rom(&self) -> impl Iterator<Item = u32> + '_ {
        words(&self.high, self.high_base)
    }

    /// Start the counts of how many times each instruction ran again
    /// (what ran, and where its branches went, is kept).
    pub fn count_from_here(&mut self) {
        self.times.fill(0);
    }

    /// How many times the RAM's instruction at `pc` ran.
    pub fn times(&self, pc: u32) -> u64 {
        self.times.get((pc >> 2) as usize).copied().unwrap_or(0)
    }

    /// The stretches of the RAM's code the run spent most of its
    /// instructions in: the instructions that ran most, taken until
    /// they are `share` of all that ran in RAM, joined where they are
    /// next to one another. Each is its first and last address and how
    /// many instructions ran in it, the busiest first; with them, how
    /// many instructions were taken and how many ran in RAM in all.
    pub fn busiest(&self, share: f64) -> (Vec<(u32, u32, u64)>, usize, u64) {
        let total: u64 = self.times.iter().sum();
        let mut by_times: Vec<(u64, u32)> = self.ram().map(|pc| (self.times(pc), pc)).collect();
        by_times.sort_by_key(|&(n, pc)| (std::cmp::Reverse(n), pc));
        let mut sum = 0;
        let mut taken: Vec<u32> = by_times
            .iter()
            .take_while(|&&(n, _)| {
                let more = (sum as f64) < share * total as f64;
                sum += if more { n } else { 0 };
                more
            })
            .map(|&(_, pc)| pc)
            .collect();
        taken.sort_unstable();
        let mut runs: Vec<(u32, u32, u64)> = Vec::new();
        for &pc in &taken {
            match runs.last_mut() {
                Some(run) if run.1 + 4 == pc => {
                    run.1 = pc;
                    run.2 += self.times(pc);
                }
                _ => runs.push((pc, pc, self.times(pc))),
            }
        }
        runs.sort_by_key(|r| std::cmp::Reverse(r.2));
        (runs, taken.len(), total)
    }
}

/// The instructions a walk from `seeds` reaches by falling through and
/// by branches whose targets the instructions themselves give, in code
/// `word` reads (None where there is none). A branch through CTR or LR
/// ends its path, but for a call, which is taken to come back.
pub fn walk(word: impl Fn(u32) -> Option<u32>, seeds: impl IntoIterator<Item = u32>) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    let mut todo: Vec<u32> = seeds.into_iter().collect();
    while let Some(mut pc) = todo.pop() {
        while let Some(w) = word(pc).filter(|_| !found.contains(&pc)) {
            let insn = decode(pc, w);
            let flow = insn.flow();
            if flow == Flow::Invalid {
                break;
            }
            found.insert(pc);
            match flow {
                Flow::Jump(target) => pc = target,
                Flow::Branch(target) | Flow::Call(target) => {
                    todo.push(target);
                    pc = insn.next();
                }
                Flow::IndirectJump | Flow::Return | Flow::ExceptionReturn => break,
                _ => pc = insn.next(),
            }
        }
    }
    found
}
