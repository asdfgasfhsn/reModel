//! Skipping the wait for the next frame (docs/hw/model3.md, "The wait
//! for the next frame"; `docs/idle-skip.md` is Model 2's, which this
//! follows).
//!
//! In play the games spend most of their instructions in loops of a
//! few that read something in RAM until an interrupt's routine changes
//! it. The machine finds such a loop as it runs, with no list of them:
//! when a branch goes back a short way to where the one before it went,
//! it runs the next pass with the bus watching, and if that pass is a
//! fixed point it adds the time of as many more passes as fit before
//! anything could change, which leaves the machine as running them
//! would:
//!
//! - the pass wrote nothing and read only the RAM and the fixed ROM,
//!   which nothing but the CPU's own writes and a SCSI script change;
//! - it took no time on the bus, and did not read the decrementer or
//!   the time base;
//! - the processor came back to the loop's start with everything but
//!   its instruction count as it was (`Cpu::same_but_icount`);
//! - nothing happened during the pass and nothing happens during the
//!   passes credited: they end before the next frame interrupt, the
//!   change of PCI device 13's status bit, the end of a SCSI script,
//!   the serial port's becoming free, the decrementer's passing zero
//!   and the end of the run asked for (`Machine::quiet_until`).
//!
//! One loop that does read the clock is skipped too, `scudj`'s wait
//! for the decrementer to be reloaded ([`decrementer_wait`]): what it
//! reads only tells it the decrementer's sign, so its passes are
//! credited while the sign holds (`Cpu::dec_sign_until`), all but one,
//! and that last pass is run, inside the same quiet time, to leave the
//! register and the condition field as the last pass leaves them. So is
//! `vs2`'s delay on the time base ([`timebase_wait`]): its passes go
//! back while the lower word they read stays on the same side of what
//! it is compared with (`Cpu::tbl_side_until`).
//!
//! Only whole passes are credited; the rest of the way to the event is
//! run, so the event lands in the pass where stepping puts it. None of
//! this is the machine's state.

use std::collections::BTreeMap;

/// Most instructions a pass of a loop may be, and how far back (in
/// bytes) a branch may go to be taken for a loop's.
pub const MAX_PASS: u64 = 64;
pub const REACH: u32 = 4 * MAX_PASS as u32;
/// After this many passes in a row that were no fixed point, none is
/// tried for [`BACKOFF`] instructions.
const MAX_FAILS: u32 = 2;
const BACKOFF: u64 = 4096;

/// What skipping has done so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Instructions credited without running them, and how many times.
    pub skipped: u64,
    pub skips: u64,
    /// Passes run to look for a fixed point, and those that were none.
    pub probes: u64,
    pub refused: u64,
}

/// A machine's skipping: whether it is on, and its bookkeeping.
pub struct IdleSkip {
    pub on: bool,
    /// Where the last short branch back went.
    pub(crate) last: u32,
    /// No pass is tried before this instruction count.
    pub(crate) retry_at: u64,
    fails: u32,
    pub stats: Stats,
    /// The loops skipped, by their start: the instructions credited and
    /// how many a pass is.
    pub loops: BTreeMap<u32, (u64, u64)>,
    /// Loops whose last pass tried wrote or reached more than memory,
    /// by their start, and the chances to try one left untaken before
    /// it is tried again (a pass tried is run on the interpreter). Not
    /// in a state, but copied with one (`Machine::copy_from`).
    pub(crate) noisy: [(u32, u8); NOISY],
}

/// The loops `IdleSkip::noisy` keeps (by their start's bits), and the
/// chances not taken after such a pass.
const NOISY: usize = 64;
const QUIET_FOR: u8 = 16;

impl Default for IdleSkip {
    fn default() -> IdleSkip {
        IdleSkip {
            on: true,
            last: u32::MAX,
            retry_at: 0,
            fails: 0,
            stats: Stats::default(),
            loops: BTreeMap::new(),
            noisy: [(u32::MAX, 0); NOISY],
        }
    }
}

impl IdleSkip {
    pub(crate) fn refused(&mut self, icount: u64) {
        self.stats.refused += 1;
        self.fails += 1;
        if self.fails >= MAX_FAILS {
            self.fails = 0;
            self.retry_at = icount + BACKOFF;
        }
    }

    /// Whether the loop at `start` is not to be tried this time (its
    /// last pass tried wrote or reached a device): then none is tried
    /// for a while, as after passes that fail (so translated code may
    /// go round its loops meanwhile).
    pub(crate) fn noisy(&mut self, start: u32, icount: u64) -> bool {
        let e = &mut self.noisy[(start >> 2) as usize % NOISY];
        if e.0 != start || e.1 == 0 {
            return false;
        }
        e.1 -= 1;
        self.retry_at = icount + BACKOFF;
        true
    }

    /// The pass of the loop at `start` just tried wrote or reached a
    /// device.
    pub(crate) fn was_noisy(&mut self, start: u32) {
        self.noisy[(start >> 2) as usize % NOISY] = (start, QUIET_FOR);
    }

    pub(crate) fn skipped(&mut self, start: u32, pass: u64, passes: u64) {
        self.fails = 0;
        self.stats.skips += 1;
        self.stats.skipped += pass * passes;
        let entry = self.loops.entry(start).or_default();
        *entry = (entry.0 + pass * passes, pass);
    }
}

/// The instructions of a loop that waits on the decrementer's sign, as
/// the first board's library has it: `mfspr rX, DEC`, `cmpwi crN, rX,
/// 0`, and a branch back to the first on a bit of crN that leaves the
/// count register alone. The register, and the condition field's bits
/// in the CR. A pass of it changes nothing else, and goes the same way
/// while the decrementer's sign is the same.
pub fn decrementer_wait(words: [u32; 3]) -> Option<(usize, u32)> {
    use ppc::field;
    let [read, compare, branch] = words;
    let reg = field::d(read);
    let field = (compare >> 23) & 7;
    let reads = ppc::decode_op(read) == ppc::Op::Mfspr && field::spr(read) == 22;
    // `cmpi` with L clear, of the register with zero.
    let compares = compare >> 26 == 11 && compare & 0x0020_0000 == 0 && (compare >> 16) as usize & 0x1f == reg;
    let with_zero = compare & 0xffff == 0;
    // `bc` back eight bytes, not absolute, no link, on a bit of the
    // field, the count register neither counted nor tested.
    let (bo, bi) = ((branch >> 21) & 0x1f, (branch >> 16) & 0x1f);
    let back = branch >> 26 == 16 && branch & 0xffff == 0xfff8 && bo & 0x14 == 0x04 && bi >> 2 == field;
    (reads && compares && with_zero && back).then_some((reg, 0xf000_0000 >> (4 * field)))
}

/// The instructions of a loop that waits on the time base's lower word
/// reaching a value, as `vs2`'s library has it: `mftb rX`, `cmplw crN`
/// of rX with another register (either way round), and a branch back to
/// the first on a bit of crN that leaves the count register alone; with,
/// or without, a branch between the last two on a bit of another field
/// that leaves the count register alone too. The register read into,
/// the other register and the condition field's bits in the CR. A pass
/// of it changes nothing else, and goes the same way while the word it
/// reads is on the same side of the other register (below, equal or
/// above: `Cpu::tbl_side_until`).
pub fn timebase_wait(words: &[u32]) -> Option<(usize, usize, u32)> {
    use ppc::field;
    let (&read, &compare, &branch) = (words.first()?, words.get(1)?, words.last()?);
    let middle = match words.len() {
        3 => None,
        4 => Some(words[2]),
        _ => return None,
    };
    let reg = field::d(read);
    let reads = ppc::decode_op(read) == ppc::Op::Mftb && field::spr(read) == 268;
    let field = (compare >> 23) & 7;
    let (a, b) = ((compare >> 16) as usize & 0x1f, (compare >> 11) as usize & 0x1f);
    let other = if a == reg { b } else { a };
    // `cmpl` with L clear, of the register with another.
    let compares = ppc::decode_op(compare) == ppc::Op::Cmpl && compare & 0x0020_0000 == 0 && (a == reg) != (b == reg);
    // `bc`, not absolute, no link, the count register neither counted
    // nor tested.
    let bc = |w: u32| w >> 26 == 16 && w & 3 == 0 && (w >> 21) & 0x14 == 0x04;
    let bi_field = |w: u32| ((w >> 16) & 0x1f) >> 2;
    let back_by = (4 * (words.len() as u32 - 1)).wrapping_neg() & 0xffff;
    let back = bc(branch) && branch & 0xfffc == back_by && bi_field(branch) == field;
    let aside = middle.is_none_or(|w| bc(w) && bi_field(w) != field);
    (reads && compares && back && aside).then_some((reg, other, 0xf000_0000 >> (4 * field)))
}

/// The decrementer's sign as a loop's compare with zero sees it.
pub fn sign(dec: u32) -> std::cmp::Ordering {
    (dec as i32).cmp(&0)
}

// Save states: what decides the next pass tried; whether it is on, the
// counts and the loops met stay as they are.
state::fields!(IdleSkip { last, retry_at, fails });
