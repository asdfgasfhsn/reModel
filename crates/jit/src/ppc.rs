//! The PowerPC 603e on Cranelift (docs/jit.md, "The PowerPC"): blocks
//! of a program translated to machine code, each instruction either
//! emitted from [`::ppc::lower`] or run by the interpreter's own code
//! (`Cpu::exec_one`), so a translated run is instruction for instruction
//! an interpreted one.
//!
//! The machine keeps the time: it runs a block only when every
//! instruction of it fits before anything is due ([`PpcJit::enter`]'s
//! `room`), with no interrupt to take. A block is a straight line from
//! where execution arrived to the first branch, the end of its 4 KB page
//! or an instruction after which the code may mean something else; it
//! leaves early when an instruction takes an exception, reaches
//! something that is not plain memory ([`Host::left`]) or writes a page
//! that holds translated code.
//!
//! Registers stay in the `Cpu` (loads and stores at fixed offsets);
//! memory goes through the processor's translation and the machine's
//! bus by a call an access. Nothing is linked: every block returns to
//! the dispatcher ([`PpcJit::enter`]), which goes on to the next where
//! it may.
//!
//! A block's machine code depends only on where it starts and its
//! instructions (the machine is reached through the block's arguments),
//! so it is kept once, by those, in a store the JITs of machines of one
//! program share ([`PpcJit::beside`]: run-ahead's two machines, in
//! `model3::runahead`). A JIT about to translate a block takes the
//! store's translation of the very instructions its own machine has
//! there, if there is one (made by the other JIT, or by itself before the
//! code was written over and back), and translates only otherwise. Its
//! blocks, the pages it watches and its memory maps stay its own, so
//! what one machine writes over its code never reaches the other's. The
//! store's code is freed with the last JIT that shares it.

use crate::copro::{block_signature, call, install, module, sig, trusted, Background, Done, OwnedModule, I32, I64, I8};
use crate::hotlist::{Chip, HotList};
use crate::pool::{Compiled, Urgency};
use ::ppc::cpu::{Bus, Cpu, Key, Stop, TLB_LOG, WROTE_ALL, XER_CA};
use ::ppc::lower::{ends_block, lower, only_translates, Carry, Ea, Kept, Logic, Op, Src, Target};
use cranelift_codegen::ir::{
    self, condcodes::FloatCC, condcodes::IntCC, types, InstBuilder, MemFlagsData, SigRef, Type, Value,
};
use cranelift_frontend::FunctionBuilder;
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::mem::offset_of;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Instructions in a block at most.
pub const MAX_BLOCK: usize = 64;
/// Times a start is reached before it is translated.
const HOT: u8 = 2;
/// Runs of a block translated without the optimiser (the first of two
/// tiers: `PpcJit::new`) before it is translated again with it.
const PROMOTE: u32 = 512;
/// Times a page's translations are thrown away (it was written over
/// one of them) before nothing of it is translated again.
const MOST_REWRITES: u32 = 16;
/// The table by address that is looked in first (large enough that few
/// of a program's blocks put each other out of it: a block not in it ends
/// the run from block to block).
const CACHE: usize = 1 << 16;
/// The hot-block list's blocks queued at a time (`PpcJit::queue_listed`),
/// at most every so many instructions' time: some 110 a frame, so a list
/// of 5,000 is queued in the first second, for some tenths of a
/// millisecond of the machine's thread a frame.
const LISTED_STEP: usize = 16;
const LISTED_EVERY: u64 = 400_000;
/// Finished translations put in the store with one wanted now, at most.
const BESIDE: usize = 15;
/// Translations a scout puts in the store at most at a time
/// (`share_finished`, once a frame).
const SHARED_MOST: usize = 64;

/// What memory an address of code is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// Nothing to translate from.
    No,
    /// Never changes (ROM).
    Fixed,
    /// May be written: [`Host::watch`] it.
    Ram,
}

/// A stretch of plain memory: the bytes of the (physical) addresses
/// from `addr`, as the processor reads them (big-endian), at `ptr`.
/// Reading them through the bus does nothing else; nor does writing
/// them, if `writable`, but for the pages watched (`Host::watch`).
/// Whole 4 KB pages of it are used. Of a writable stretch (a host has
/// one at most), `dirty` is a byte for each 4 KB page from `ptr`, which
/// each store a block makes there without the bus sets to 1, for a
/// host that copies only what was written (run-ahead's copy); null
/// when none is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Plain {
    pub addr: u32,
    pub len: u32,
    pub ptr: *mut u8,
    pub writable: bool,
    pub dirty: *mut u8,
}

/// The machine a translated program runs on: its bus, and what a block
/// asks of it.
pub trait Host: Bus {
    /// The plain memory blocks may read and write without the bus, now
    /// (asked before every block: none while reads are being traced,
    /// say).
    fn plain(&mut self) -> [Option<Plain>; 3] {
        [None; 3]
    }
    /// The block just run stored to plain memory without the bus.
    fn stored(&mut self) {}
    /// The instruction at `pc` is about to use the bus, at time `now`
    /// (the count of the instructions before it).
    fn begin(&mut self, pc: u32, now: u64);
    /// Since `begin`: something other than plain memory was reached
    /// (which may have taken time or changed an interrupt line), or a
    /// watched page was written.
    fn left(&self) -> bool;
    /// What the code at (physical) `addr` is in.
    fn code(&self, addr: u32) -> Code;
    /// Note writes to the 4 KB page of RAM numbered `page`, or stop.
    fn watch(&mut self, page: u32, on: bool);
    /// The `len` words from `addr`, on a watched page, are code
    /// translated: a host may note only writes to those words of its
    /// watched pages (until the page is no longer watched, when it
    /// forgets them), and not data written beside the code. By
    /// default every write to a watched page is noted.
    fn code_at(&mut self, _addr: u32, _len: u32) {}
    /// The watched pages written since this was last asked (each is no
    /// longer watched).
    fn written(&mut self) -> Vec<u32>;
    /// The access since `begin` left plain memory (`left`), in a block
    /// that may run to the instruction count `limit` and has at most
    /// `need` instructions more: if the machine would go straight back
    /// into a block at the next instruction, with `need` to run (the
    /// time the access took counted, nothing due, no interrupt line
    /// changed, no watched page written), count the time in
    /// `cpu.icount` and give the count blocks may now run to, no more
    /// than `limit`. `None`, with nothing changed, to have the block
    /// end and the machine look.
    fn resume(&mut self, _cpu: &mut Cpu, _limit: u64, _need: u64) -> Option<u64> {
        None
    }
}

/// A taken branch that goes back by less than this many bytes is one
/// the dispatcher is to see (`PpcJit::enter`'s `loops`) or be told of
/// (`PpcJit::back`).
pub const BACK: u32 = 256;

/// How a block's end may be followed (`Ctx::chain`).
#[derive(Clone, Copy)]
enum Chain {
    /// Not by a branch taken: by the next block at once.
    Free,
    /// By a branch taken to an address, or to one in a register.
    To(u32),
    Dynamic,
}

/// In the first table: no block will be made at this address.
const NEVER: u32 = u32::MAX;

/// A translated block: `(cpu, host, ctx)`.
type BlockFn = unsafe extern "C" fn(*mut Cpu, *mut u8, *mut Ctx);

/// What a block and its helpers leave for the dispatcher.
#[repr(C)]
struct Ctx {
    /// The last instruction run.
    last: u32,
    stop: Option<Stop>,
    /// What a floating-point load read.
    wide: u64,
    /// For each 4 KB page of addresses, what to add to an address in it
    /// for where its byte is, or 0: to load, and to store.
    loads: *const usize,
    stores: *const usize,
    /// The maps those are of, for the helpers (`Fast::note`).
    fast: *mut Fast,
    /// Not 0 once a block has stored to plain memory.
    stored: u32,
    /// The writable plain memory's start, and the bytes a 4 KB page of
    /// it that its stores set ([`Plain::dirty`], or `Fast::no_dirty`).
    dirty_base: usize,
    dirty: *mut u8,
    /// Where the last branch a short way back went that the dispatcher
    /// did not see (a block going round on itself, or on to the next):
    /// 1 if none.
    back: u32,
    /// How a block ended: 0, or the block at the PC may be run at once
    /// (1), perhaps by a branch a short way back ([`MAYBE_BACK`]); or
    /// where the MSR or the translation may be another ([`ELSEWHERE`]).
    chain: u32,
    /// A block that branches to its own start goes round again while
    /// the instruction count is under `loops` and the whole block fits
    /// before `limit`.
    loops: u64,
    limit: u64,
    /// Not 0 if a block may go on past an access that left plain
    /// memory, where the machine lets it (`Host::resume`); and the time
    /// such accesses have taken since the dispatcher last looked.
    go_on: u32,
    waited: u64,
    went_on: u64,
    /// FPSCR[FPRF] not yet in the processor's FPSCR (`settle`): the
    /// class of the result `fprf_bits`, a double's (`fprf_kind` 1) or a
    /// single's (2), that an arithmetic instruction in a block left;
    /// and over its four condition bits, what a compare in a block
    /// left since (`fprf_cmp`: 0x10 and the bits). 0: nothing.
    fprf_bits: u64,
    fprf_kind: u32,
    fprf_cmp: u32,
    calls: Calls,
}

/// Where in the first table the block at `pc` is looked for: by the
/// address's low bits, which are the same at places 256 KB apart, with
/// the bits above added in.
fn cache_slot(pc: u32) -> usize {
    (pc >> 2 ^ pc >> 18) as usize & (CACHE - 1)
}

/// A page of code the instruction TLB has placed: the page's number,
/// its place's and `Cpu::code_translations` then, under the code key
/// `key`; and what a fetch from it does to the TLB's bits of which
/// entry is replaced next (and-ed with `keep`, or-ed with `set`).
#[derive(Clone, Copy, Default)]
struct Placed {
    at: (u32, u32, u64),
    key: u32,
    keep: u32,
    set: u32,
}

/// The pages `PpcJit::placed` keeps, by their number.
const PLACED: usize = 64;

/// Put in the processor's FPSCR what the blocks' floating-point
/// instructions have left to be put there: before anything reads the
/// FPSCR or writes those bits itself, and before the dispatcher
/// returns. (The class of every result is seldom read, and takes more
/// working out than the result.)
fn settle(cpu: &mut Cpu, ctx: &mut Ctx) {
    if ctx.fprf_kind != 0 {
        let class = ::ppc::fp::class(ctx.fprf_bits, ctx.fprf_kind == 2);
        cpu.fpscr = cpu.fpscr & !::ppc::fp::FPRF | class << 12;
        ctx.fprf_kind = 0;
    }
    if ctx.fprf_cmp != 0 {
        cpu.fpscr = cpu.fpscr & !0xf000 | (ctx.fprf_cmp & 0xf) << 12;
        ctx.fprf_cmp = 0;
    }
}

/// After an access that left plain memory: whether the block goes on
/// (`Host::resume`), the time the access took then counted.
fn goes_on<H: Host>(cpu: &mut Cpu, host: &mut H, ctx: &mut Ctx) -> bool {
    if ctx.go_on == 0 {
        return false;
    }
    let before = cpu.icount;
    let Some(limit) = host.resume(cpu, ctx.limit, MAX_BLOCK as u64) else { return false };
    ctx.limit = limit;
    ctx.waited += cpu.icount - before;
    ctx.went_on += 1;
    true
}

/// The pages of plain memory under one translation of data addresses
/// (`Cpu::data_key`).
struct Map {
    key: Key,
    loads: Vec<usize>,
    stores: Vec<usize>,
    /// The pages of addresses that store to each physical page, and
    /// what their entry is when it is not watched.
    back: HashMap<u32, Vec<(u32, usize)>>,
    /// The pages in the tables that the data TLB maps: for each of the
    /// TLB's sets one at most, the entry last used (a load or store
    /// through it leaves the TLB's choice of which to replace as it
    /// is), as its page of addresses and its physical page.
    tlb: [(u32, u32); 32],
    /// The sets that have one, the TLB's bits of what to replace as
    /// they are while those entries are the last used, and
    /// `Cpu::translations` when they were last found as they were put
    /// in.
    tlb_sets: u32,
    tlb_replace: u32,
    tlb_seen: u64,
}

impl Map {
    /// Take the TLB's page of `set` out of the tables.
    fn drop_set(&mut self, set: usize) {
        if self.tlb_sets & 1 << set != 0 {
            let n = self.tlb[set].0 as usize;
            (self.loads[n], self.stores[n]) = (0, 0);
            self.tlb_sets &= !(1 << set);
        }
    }

    /// Take out the TLB's pages that the processor's TLB no longer
    /// answers for as when they were put in: those of the sets whose
    /// other entry has been used since, and, if a segment or an entry
    /// has been written since, those whose segment or entry is no
    /// longer what it was (a miss's handler loads one entry, of one
    /// set).
    fn resync(&mut self, cpu: &Cpu) {
        if self.tlb_sets == 0 {
            return;
        }
        let mut stale = (cpu.data_tlb_replace() ^ self.tlb_replace) & self.tlb_sets;
        if self.tlb_seen != cpu.translations {
            // Those written since, by the log of the last few writes;
            // all, if there have been more than it keeps (the rest of
            // what `Cpu::data_tlb` reads is in the map's key).
            if cpu.translations - self.tlb_seen > TLB_LOG as u64 {
                stale = self.tlb_sets;
            }
            for k in self.tlb_seen..cpu.translations.min(self.tlb_seen + TLB_LOG as u64) {
                stale |= match cpu.tlb_log[k as usize % TLB_LOG] {
                    WROTE_ALL => self.tlb_sets,
                    set if set < 32 => self.tlb_sets & 1 << set,
                    _ => 0,
                };
            }
            self.tlb_seen = cpu.translations;
        }
        while stale != 0 {
            self.drop_set(stale.trailing_zeros() as usize);
            stale &= stale - 1;
        }
    }
}

/// A set of 4 KB pages of the 32-bit address space, a bit each (asked
/// at every store through the TLB to plain memory: `Fast::note`).
#[derive(Default)]
struct Pages(Vec<u64>);

impl Pages {
    fn contains(&self, page: u32) -> bool {
        self.0.get(page as usize >> 6).is_some_and(|w| w >> (page & 63) & 1 != 0)
    }

    fn set(&mut self, page: u32, on: bool) {
        let k = page as usize >> 6;
        if self.0.len() <= k {
            if !on {
                return;
            }
            self.0.resize(k + 1, 0);
        }
        self.0[k] = self.0[k] & !(1 << (page & 63)) | u64::from(on) << (page & 63);
    }
}

/// The maps made so far, and what they were made from.
struct Fast {
    plain: [Option<Plain>; 3],
    /// The dirty bytes stores set in a writable stretch that keeps none
    /// (`Plain::dirty` null): set and never read.
    no_dirty: Vec<u8>,
    maps: Vec<Map>,
    current: usize,
    /// The RAM pages watched: not stored to but through the bus.
    watched: Pages,
    /// Maps made, and times they were all dropped.
    made: u64,
    dropped: u64,
}

const PAGES: usize = 1 << 20;
/// The translations kept (a program has two or three: with and without
/// MSR[DR]).
const MOST_MAPS: usize = 8;

impl Fast {
    fn new() -> Fast {
        Fast {
            plain: [None; 3],
            no_dirty: Vec::new(),
            maps: Vec::new(),
            current: 0,
            watched: Pages::default(),
            made: 0,
            dropped: 0,
        }
    }

    /// Where the stores to the writable plain memory set their pages'
    /// dirty bytes: its start, and the bytes.
    fn dirty(&mut self) -> (usize, *mut u8) {
        let mut writable = self.plain.iter().flatten().filter(|p| p.writable);
        let Some(p) = writable.next().copied() else { return (0, std::ptr::null_mut()) };
        assert!(writable.next().is_none(), "one writable stretch of plain memory at most");
        if !p.dirty.is_null() {
            return (p.ptr as usize, p.dirty);
        }
        let pages = (p.len as usize).div_ceil(0x1000);
        if self.no_dirty.len() < pages {
            self.no_dirty.resize(pages, 0);
        }
        (p.ptr as usize, self.no_dirty.as_mut_ptr())
    }

    /// The map for the processor as it is and the memory as it is.
    fn select(&mut self, cpu: &Cpu, plain: [Option<Plain>; 3]) -> &Map {
        if plain != self.plain {
            self.plain = plain;
            self.maps.clear();
            self.dropped += 1;
        }
        self.select_again(cpu)
    }

    /// The same with the plain memory as it was when last asked (it
    /// does not change while blocks run).
    fn select_again(&mut self, cpu: &Cpu) -> &Map {
        if self.maps.get(self.current).is_none_or(|m| !cpu.data_key_is(&m.key)) {
            let key = cpu.data_key();
            self.current = match self.maps.iter().position(|m| m.key == key) {
                Some(k) => k,
                None => {
                    if self.maps.len() == MOST_MAPS {
                        self.maps.clear();
                    }
                    self.made += 1;
                    self.maps.push(self.make(cpu, key));
                    self.maps.len() - 1
                }
            };
        }
        self.maps[self.current].resync(cpu);
        &self.maps[self.current]
    }

    /// A load or a store at `ea` has just gone through the bus: if it
    /// was by the data TLB, to a page of plain memory, that page goes
    /// in the current map's tables in place of the one of its set
    /// (the entry is now its set's last used).
    fn note(&mut self, cpu: &Cpu, ea: u32) {
        let Some((addr, may_store, set, way)) = cpu.data_tlb(ea) else { return };
        let Some(map) = self.maps.get_mut(self.current).filter(|m| cpu.data_key_is(&m.key)) else { return };
        map.resync(cpu);
        map.drop_set(set);
        map.tlb_seen = cpu.translations;
        let n = (ea >> 12) as usize;
        let Some(p) = self
            .plain
            .iter()
            .flatten()
            .find(|p| addr >= p.addr && u64::from(addr) + 0x1000 <= u64::from(p.addr) + u64::from(p.len))
        else {
            return;
        };
        let delta = (p.ptr as usize).wrapping_add((addr - p.addr) as usize).wrapping_sub((ea & !0xfff) as usize);
        if delta == 0 || map.loads[n] != 0 {
            return;
        }
        map.loads[n] = delta;
        if may_store && p.writable && !self.watched.contains(addr >> 12) {
            map.stores[n] = delta;
        }
        map.tlb[set] = (n as u32, addr >> 12);
        map.tlb_sets |= 1 << set;
        map.tlb_replace = map.tlb_replace & !(1 << set) | (way ^ 1) << set;
    }

    fn make(&self, cpu: &Cpu, key: Key) -> Map {
        let mut map = Map {
            key,
            loads: vec![0; PAGES],
            stores: vec![0; PAGES],
            back: HashMap::new(),
            tlb: [(0, 0); 32],
            tlb_sets: 0,
            tlb_replace: 0,
            tlb_seen: 0,
        };
        let mut page = |ea: u32| {
            let Some((addr, may_store)) = cpu.plain_data(ea) else { return };
            let Some(p) = self
                .plain
                .iter()
                .flatten()
                .find(|p| addr >= p.addr && u64::from(addr) + 0x1000 <= u64::from(p.addr) + u64::from(p.len))
            else {
                return;
            };
            let delta = (p.ptr as usize).wrapping_add((addr - p.addr) as usize).wrapping_sub(ea as usize);
            if delta == 0 {
                return;
            }
            let n = (ea >> 12) as usize;
            // The first BAT that has an address is the one that maps it.
            if map.loads[n] != 0 {
                return;
            }
            map.loads[n] = delta;
            if may_store && p.writable {
                map.back.entry(addr >> 12).or_default().push((ea >> 12, delta));
                if !self.watched.contains(addr >> 12) {
                    map.stores[n] = delta;
                }
            }
        };
        if key.msr & ::ppc::cpu::MSR_DR == 0 {
            for p in self.plain.iter().flatten() {
                let first = p.addr.next_multiple_of(0x1000);
                for k in 0..(p.len.saturating_sub(first - p.addr) >> 12) {
                    page(first + (k << 12));
                }
            }
        } else {
            for bat in key.bat {
                // As `Cpu::bat` reads the upper word: the block's
                // length, less one, above its 128 KB.
                let block = (bat[0] & 0x1ffc) << 15;
                let first = bat[0] & 0xfffe_0000 & !block;
                for k in 0..=(block | 0x1_ffff) >> 12 {
                    page(first + (k << 12));
                }
            }
        }
        map
    }

    /// The current map's TLB pages, brought up to the processor's TLB.
    fn resync(&mut self, cpu: &Cpu) {
        if let Some(map) = self.maps.get_mut(self.current) {
            map.resync(cpu);
        }
    }

    /// The RAM page numbered `page` is watched from now, or is not.
    fn watch(&mut self, page: u32, on: bool) {
        if on {
            self.watched.set(page, true);
        } else {
            self.watched.set(page, false);
        }
        for map in &mut self.maps {
            for &(n, delta) in map.back.get(&page).map_or(&[][..], |v| v) {
                map.stores[n as usize] = if on { 0 } else { delta };
            }
            // The TLB's: stored to through the bus from now (and after
            // the watch, until a store through the bus notes it again).
            for set in 0..32 {
                if on && map.tlb_sets & 1 << set != 0 && map.tlb[set].1 == page {
                    map.stores[map.tlb[set].0 as usize] = 0;
                }
            }
        }
    }
}

/// The calls blocks have made: loads, stores, and the interpreter's
/// instructions by what they are.
#[derive(Clone, Debug, Default)]
pub struct Calls {
    /// Count the interpreter's instructions by kind (slow: a lookup
    /// each).
    pub by_kind: bool,
    pub loads: u64,
    pub stores: u64,
    pub interpreted: std::collections::BTreeMap<&'static str, u64>,
}

struct Block {
    code: BlockFn,
    pc: u32,
    /// Where its code is, and its instructions.
    addr: u32,
    len: u32,
    /// The instructions it was made from, for code in RAM (to be found
    /// still there when the page is written: `PpcJit::rewritten`).
    words: Box<[u32]>,
    live: bool,
    /// Times run while it is the first tier's translation (u32::MAX
    /// once it is not: optimised, or on its way).
    runs: u32,
    /// The translation of code addresses (`PpcJit::code_key`) under
    /// which its code was last found to be where it was made from, or
    /// 0.
    checked: u32,
}

#[derive(Clone, Copy)]
enum Slot {
    /// Reached this many times.
    Seen(u8),
    Queued,
    Never,
    Block(u32),
}

/// What a JIT has done.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Blocks translated, their instructions, and how many of those are
    /// the interpreter's (a call each).
    pub blocks: u64,
    pub instructions: u64,
    pub interpreted: u64,
    pub code_bytes: u64,
    /// Time translating.
    pub time: Duration,
    /// Time on the machine's own thread putting translations in (their
    /// code copied to executable memory) and queueing the hot-block
    /// list's.
    pub here: Duration,
    /// Blocks run, and the instructions they ran.
    pub runs: u64,
    pub ran: u64,
    /// Blocks thrown away because their page was written over them,
    /// and pages given up on; blocks kept when their page was written
    /// elsewhere, and translations not installed because their code had
    /// been written over while they were made.
    pub rewritten: u64,
    pub given_up: u64,
    pub kept: u64,
    pub stale: u64,
    /// Blocks thrown away because their address had come to mean other
    /// memory.
    pub moved: u64,
    /// Times a block went on past an access that left plain memory
    /// (`Host::resume`).
    pub went_on: u64,
    /// Blocks translated again with the optimiser (two tiers).
    pub promoted: u64,
    /// Blocks queued ahead of the game, from the hot-block list.
    pub ahead: u64,
    /// Of the blocks and those translated again, the ones whose code
    /// was made already, for the same instructions at the same place: by
    /// a JIT beside this one (`PpcJit::beside`), or by this one before
    /// they were written over and back. Not translated again, nor
    /// counted in `code_bytes`.
    pub shared: u64,
    /// Times `enter` ran a block (and those that followed it), and times
    /// it looked for a following block's page in the TLB.
    pub entered: u64,
    pub looked: u64,
}

/// Translations, shared by the JITs of machines of one program
/// (`PpcJit::beside`: run-ahead's two): the code, and what each was made
/// from. A block's code is the same whichever machine it is made for,
/// given its start and its instructions: it reaches the machine only
/// through its arguments, by the processor's field offsets and the
/// helpers, which are the same functions for every host of a kind, and
/// through the `Ctx` it is given, whose tables are each JIT's own. So a
/// JIT takes a translation of the same instructions at the same start
/// in place of making its own, wherever they were read (and its own
/// again, when the instructions it was made from are written back); one
/// of other instructions is never taken, so nothing one machine wrote
/// over its code reaches the other's (each JIT watches its own machine's
/// pages).
struct Shared {
    /// Freed with the last JIT that shares it.
    module: OwnedModule,
    /// By start: the instructions, whether with the optimiser, the code.
    made: HashMap<u32, Vec<Made>>,
}

struct Made {
    words: Box<[u32]>,
    optimised: bool,
    code: BlockFn,
}

impl Shared {
    /// The translation of `words` at `pc`, with the optimiser or not.
    fn find(&self, pc: u32, words: &[u32], optimised: bool) -> Option<BlockFn> {
        let made = self.made.get(&pc)?;
        made.iter().find(|m| m.optimised == optimised && *m.words == *words).map(|m| m.code)
    }

    /// The best translation of `words` at `pc`: with the optimiser if
    /// there is one; and whether it is.
    fn best(&self, pc: u32, words: &[u32]) -> Option<(BlockFn, bool)> {
        [true, false].into_iter().find_map(|o| Some((self.find(pc, words, o)?, o)))
    }

    /// Put in what the workers made: for each (start, instructions,
    /// whether optimised, the machine code), the code, and the bytes
    /// put in for it (0 if a translation of the same was here: that one
    /// is taken), or `None` if it could not be put in.
    fn put(&mut self, done: &[(u32, &[u32], bool, &Compiled)]) -> Vec<Option<(BlockFn, usize)>> {
        let mut out: Vec<Option<(BlockFn, usize)>> = Vec::with_capacity(done.len());
        let mut new = Vec::new();
        for (k, &(pc, words, optimised, _)) in done.iter().enumerate() {
            match self.find(pc, words, optimised) {
                Some(code) => out.push(Some((code, 0))),
                // (Two of the same in one batch: both are put in the
                // module, and the second takes the first's, below, its
                // own left unused.)
                None => {
                    out.push(None);
                    new.push(k);
                }
            }
        }
        if new.is_empty() {
            return out;
        }
        let sig = block_signature(&self.module.0, None);
        let compiled: Vec<&Compiled> = new.iter().map(|&k| done[k].3).collect();
        let entries = install(&mut self.module.0, &sig, &compiled);
        for (k, entry) in new.into_iter().zip(entries) {
            let (pc, words, optimised, _) = done[k];
            if let Some(code) = self.find(pc, words, optimised) {
                out[k] = Some((code, 0));
                continue;
            }
            let Some((ptr, size)) = entry else { continue };
            // SAFETY: made with the signature of `BlockFn` (the C convention).
            let code = unsafe { std::mem::transmute::<*const u8, BlockFn>(ptr) };
            self.made.entry(pc).or_default().push(Made { words: words.into(), optimised, code });
            out[k] = Some((code, size));
        }
        out
    }
}

/// The helpers' addresses for a machine.
#[derive(Clone, Copy)]
struct Helpers {
    load: usize,
    store: usize,
    exec: usize,
    load_fp: usize,
    store_fp: usize,
}

/// The JIT for a machine's PowerPC.
pub struct PpcJit<H: Host> {
    /// Its code, shared with the JITs made `beside` it and freed with
    /// the last of them: a Model 3 set played again from the launcher,
    /// in one process, makes a new JIT each time.
    shared: Arc<Mutex<Shared>>,
    jobs: Background,
    blocks: Vec<Block>,
    slots: HashMap<u32, Slot>,
    cache: Vec<(u32, u32)>,
    /// The blocks of each RAM page, and how often it has been written.
    pages: HashMap<u32, Vec<u32>>,
    rewrites: HashMap<u32, u32>,
    banned: HashSet<u32>,
    /// What is queued: its code's address and instructions, and
    /// whether with the optimiser. A translation whose code is no longer
    /// there is not installed.
    queued: HashMap<u32, (u32, Box<[u32]>, bool)>,
    /// The key of what is queued: another once a block is dropped (code
    /// written over, or moved), so that a job queued for a start after
    /// that is told apart from one queued before (`Background::queue`).
    generation: u64,
    /// Two tiers: blocks are translated without the optimiser, which
    /// takes a third of the time, and again with it once run
    /// [`PROMOTE`] times (`promote`); those queued again so, by start:
    /// the block, its code's address and instructions.
    two_tier: bool,
    /// A scout's JIT (`scout_beside`).
    scout: bool,
    promoting: HashMap<u32, (u32, u32, Box<[u32]>)>,
    /// Blocks run in a chain that have reached `PROMOTE`; entries, to
    /// look for optimised blocks finished every so many.
    due: Vec<u32>,
    looks: u32,
    /// The hot-block list this JIT notes its blocks in, and the program's
    /// hash (docs/jit.md, "Hot-block list").
    list: Option<(Arc<HotList>, u64)>,
    /// Listed blocks not yet queued (`queue_listed`), by address and
    /// their code's, and the instruction count from which the next are;
    /// and whether the game has run code in RAM yet (none is queued
    /// before).
    listed: Vec<(u32, u32)>,
    listed_next: u64,
    listed_open: bool,
    /// [`LISTED_EVERY`] (tests queue sooner).
    listed_every: u64,
    /// Queued starts whose translation is in the store already, put in
    /// beside another's (`install`).
    ready: HashSet<u32>,
    helpers: Helpers,
    ctx: Ctx,
    fast: Fast,
    code_keys: Vec<Key>,
    code_now: u32,
    /// Go from a block straight to the next where one may (on unless
    /// each block is to be looked at on its own).
    pub chain: bool,
    /// Where the last branch a short way back went before `enter`: one
    /// that goes there again while loops are not let is left to the
    /// caller, one that goes elsewhere is followed (and told of:
    /// `back`).
    pub last_back: u32,
    /// Where the TLB had the pages of code last looked for in it.
    placed: [Placed; PLACED],
    pub stats: Stats,
    host: PhantomData<fn(&mut H)>,
}

// SAFETY: a JIT moves between threads with the machine that owns it and
// is never used from two; its code is only reached through it and the
// JITs beside it (`beside`), whose shared store is behind a lock, and
// installing more code leaves the pages of what was made as they are.
unsafe impl<H: Host> Send for PpcJit<H> {}

impl<H: Host> PpcJit<H> {
    /// `background`: translate on the workers (`pool`), the interpreter
    /// going on meanwhile, in two tiers; off, a block is translated
    /// where it is first wanted (tests, and runs that must repeat
    /// exactly in time), without the optimiser.
    pub fn new(background: bool) -> Result<Self, String> {
        let module = OwnedModule(std::mem::ManuallyDrop::new(module(false)?));
        Ok(Self::with(background, Arc::new(Mutex::new(Shared { module, made: HashMap::new() }))))
    }

    /// A JIT for another machine of the same kind (run-ahead's second
    /// machine) that shares this one's translations, made and to be made
    /// (`Shared`): what either has translated the other takes as it is,
    /// where its own machine has the same instructions there. All else
    /// (the blocks, the pages watched, the memory maps) is its own.
    pub fn beside(&self, background: bool) -> Self {
        let mut jit = Self::with(background, self.shared.clone());
        // Its blocks noted in the same hot-block list; those listed are
        // this one's to queue (`queue_listed`), and go into the store
        // they share.
        jit.list = self.list.clone();
        jit
    }

    /// A JIT for a scout: a machine of the same program run ahead of
    /// this one's on another thread (`model3::scout`), sharing this
    /// one's translations as [`beside`](Self::beside) does, so that the
    /// code it reaches is translated before this one's machine gets
    /// there. Its translations queue behind every one this JIT waits
    /// for, in one tier (no optimiser), and go into the store as they
    /// are finished ([`share_finished`](Self::share_finished)); its
    /// blocks are noted in the same hot-block list. `background` as for
    /// [`new`](Self::new) (off: tests).
    pub fn scout_beside(&self, background: bool) -> Self {
        let mut jit = Self::with(background, self.shared.clone());
        jit.list = self.list.clone();
        jit.scout = true;
        jit.two_tier = false;
        jit
    }

    /// Whether this JIT shares `other`'s translations (`beside`).
    pub fn shares_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    /// Whether it translates on the workers (`new`'s `background`).
    pub fn in_background(&self) -> bool {
        self.jobs.on
    }

    /// The instructions of each translation made at `pc`, by this JIT or
    /// one beside it (for tests).
    pub fn translations_at(&self, pc: u32) -> Vec<Vec<u32>> {
        self.shared().made.get(&pc).map_or(Vec::new(), |v| v.iter().map(|m| m.words.to_vec()).collect())
    }

    fn with(background: bool, shared: Arc<Mutex<Shared>>) -> Self {
        let mut jobs = Background::new();
        jobs.on = background;
        // The optimiser makes blocks a tenth faster and takes two and a
        // half to three times as long: on the workers a block is first
        // translated without it, so that the interpreter, running the
        // code meanwhile, waits for less (new code's first frames:
        // `swtrilgy`'s longest went from 30 to 16 ms of the board's
        // time), and again with it once it has run often.
        jobs.optimise = false;
        PpcJit {
            shared,
            jobs,
            blocks: Vec::new(),
            slots: HashMap::new(),
            cache: vec![(0, 0); CACHE],
            pages: HashMap::new(),
            rewrites: HashMap::new(),
            banned: HashSet::new(),
            queued: HashMap::new(),
            generation: 0,
            two_tier: background,
            scout: false,
            promoting: HashMap::new(),
            due: Vec::new(),
            looks: 0,
            list: None,
            listed: Vec::new(),
            listed_next: 0,
            listed_open: false,
            listed_every: LISTED_EVERY,
            ready: HashSet::new(),
            helpers: Helpers {
                load: h_load::<H> as HLoad<H> as usize,
                store: h_store::<H> as HStore<H> as usize,
                exec: h_exec::<H> as HExec<H> as usize,
                load_fp: h_load_fp::<H> as HLoadFp<H> as usize,
                store_fp: h_store_fp::<H> as HStoreFp<H> as usize,
            },
            ctx: Ctx {
                last: 0,
                stop: None,
                wide: 0,
                loads: std::ptr::null(),
                stores: std::ptr::null(),
                fast: std::ptr::null_mut(),
                stored: 0,
                dirty_base: 0,
                dirty: std::ptr::null_mut(),
                back: 1,
                chain: 0,
                loops: 0,
                limit: 0,
                go_on: 0,
                waited: 0,
                went_on: 0,
                fprf_bits: 0,
                fprf_kind: 0,
                fprf_cmp: 0,
                calls: Calls::default(),
            },
            fast: Fast::new(),
            code_keys: Vec::new(),
            code_now: 0,
            chain: true,
            last_back: u32::MAX,
            placed: [Placed::default(); PLACED],
            stats: Stats::default(),
            host: PhantomData,
        }
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Note the blocks translated in `list`, under the program `hash`,
    /// and translate those it lists already ahead of the game (behind any
    /// the game is waiting for), from when the game first runs code in
    /// RAM (it has copied its program there by then: `queue_listed`).
    /// Each entry is a block's address and its code's, as it was: a hint.
    /// It is planned from the code there now as for any block, and run
    /// only where the game reaches it, its address found to mean that
    /// code and the code still what it was made from, as always.
    pub fn set_hot_list(&mut self, list: Arc<HotList>, hash: u64) {
        self.listed = list.get_pairs(Chip::Ppc, hash);
        // Taken from the end: the lowest addresses first.
        self.listed.reverse();
        self.listed_next = 0;
        self.list = Some((list, hash));
    }

    /// The next [`LISTED_STEP`] listed blocks queued to be translated
    /// ahead of the game.
    #[cold]
    fn queue_listed(&mut self, cpu: &Cpu, host: &mut H) {
        let t0 = Instant::now();
        let at = self.listed.len().saturating_sub(LISTED_STEP);
        for (pc, addr) in self.listed.split_off(at) {
            if pc & 3 == 0 && matches!(self.slots.get(&pc), None | Some(Slot::Seen(_))) {
                self.queue_ahead(host, pc, addr);
            }
        }
        self.listed_next = cpu.icount + self.listed_every;
        self.stats.here += t0.elapsed();
    }

    /// Queue the block at `pc`, whose code is at `addr`, to be translated
    /// ahead of the game (behind what it waits for), unless nothing would
    /// be: a block when the game reaches it (`find`).
    fn queue_ahead(&mut self, host: &mut H, pc: u32, addr: u32) {
        let words = plan(host, pc, addr);
        let page = (host.code(addr) == Code::Ram).then_some(addr >> 12);
        if words.is_empty() || page.is_some_and(|p| self.banned.contains(&p)) {
            return;
        }
        let instructions: Box<[u32]> = words.iter().map(|w| w.1).collect();
        self.slots.insert(pc, Slot::Queued);
        let found = self.shared().best(pc, &instructions).map(|(_, optimised)| optimised);
        if let Some(optimised) = found {
            // Made by a JIT beside this one: in the store already.
            self.queued.insert(pc, (addr, instructions, optimised));
            self.ready.insert(pc);
            return;
        }
        self.queued.insert(pc, (addr, instructions, self.jobs.optimise));
        self.stats.ahead += 1;
        let helpers = self.helpers;
        self.jobs.queue(self.generation, pc, pc + 4 * words.len() as u32, Urgency::Later, None, move |b, ptr| {
            Emit::new(b, ptr, helpers).block(&words)
        });
    }

    /// Translate with Cranelift's optimiser, or without, in one tier
    /// (`new` has two on the workers): for blocks not yet queued.
    pub fn set_optimise(&mut self, on: bool) {
        self.jobs.optimise = on;
        self.two_tier = false;
    }

    /// Memory maps made, and times all were dropped.
    pub fn maps(&self) -> (u64, u64) {
        (self.fast.made, self.fast.dropped)
    }

    /// The calls the blocks have made so far.
    pub fn calls(&self) -> &Calls {
        &self.ctx.calls
    }

    /// Count the interpreter's instructions in blocks by kind, or not.
    pub fn count_calls(&mut self, on: bool) {
        self.ctx.calls.by_kind = on;
    }

    /// Where the last branch a short way back ([`BACK`]) went that was
    /// taken inside the last `enter` (a block round to its start, or on
    /// to the next block), if one was.
    pub fn back(&self) -> Option<u32> {
        (self.ctx.back != 1).then_some(self.ctx.back)
    }

    /// The translation of code addresses the processor is in now, as a
    /// number: blocks checked under it need no checking again.
    fn code_key(&mut self, cpu: &Cpu) -> u32 {
        if self.code_keys.get(self.code_now as usize).is_none_or(|k| !cpu.code_key_is(k)) {
            let key = cpu.code_key();
            self.code_now = match self.code_keys.iter().position(|k| *k == key) {
                Some(k) => k as u32,
                None => {
                    if self.code_keys.len() == 64 {
                        self.code_keys.clear();
                        self.blocks.iter_mut().for_each(|b| b.checked = 0);
                        self.placed = [Placed::default(); PLACED];
                    }
                    self.code_keys.push(key);
                    self.code_keys.len() as u32 - 1
                }
            };
        }
        self.code_now + 1
    }

    /// The last instruction the last block ran.
    pub fn last(&self) -> u32 {
        self.ctx.last
    }

    /// Run the block at `cpu.pc`, if there is one of no more than `room`
    /// instructions: `None` if not (the interpreter runs the
    /// instruction). The caller has found no interrupt to take and the
    /// processor not stopped, and `room` instructions may run before
    /// anything is due.
    pub fn enter(&mut self, cpu: &mut Cpu, host: &mut H, room: u64, loops: u64) -> Option<Result<(), Stop>> {
        let written = host.written();
        if !written.is_empty() {
            for page in &written {
                self.fast.watch(*page, false);
            }
            self.rewritten(host, &written, true);
        }
        let pc = cpu.pc;
        let cached = self.cache[cache_slot(pc)];
        let id = match cached {
            (at, NEVER) if at == pc => return None,
            (at, id) if at == pc && id != 0 => id - 1,
            _ => self.find(cpu, host, pc)?,
        };
        let (mut code, addr, len, checked) = {
            let b = &self.blocks[id as usize];
            (b.code, b.addr, b.len, b.checked)
        };
        if u64::from(len) > room {
            return None;
        }
        if !self.promoting.is_empty() {
            self.looks = self.looks.wrapping_add(1);
            if self.looks.is_multiple_of(64) {
                self.promoted(host);
            }
        }
        let b = &mut self.blocks[id as usize];
        if b.runs < PROMOTE {
            b.runs += 1;
            if b.runs == PROMOTE {
                self.promote(host, id);
            }
        }
        // The block is of the code that was at the address `pc` then
        // meant: it may mean another now.
        let mut key = self.code_key(cpu);
        if checked != key {
            match cpu.code_addr(pc) {
                Some(at) if at == addr => {}
                // The TLB does not hold the page just now: the
                // interpreter takes the miss, and the block is as good as
                // it was once the game's handler has put the page back.
                None => return None,
                Some(_) => {
                    self.forget(id);
                    self.stats.moved += 1;
                    return None;
                }
            }
            if cpu.plain_code(pc) == Some(addr) {
                self.blocks[id as usize].checked = key;
            }
        }
        let map = self.fast.select(cpu, host.plain());
        (self.ctx.loads, self.ctx.stores) = (map.loads.as_ptr(), map.stores.as_ptr());
        (self.ctx.dirty_base, self.ctx.dirty) = self.fast.dirty();
        self.ctx.fast = &mut self.fast;
        let before = cpu.icount;
        let limit = before + room;
        (self.ctx.back, self.ctx.loops, self.ctx.limit) = (1, loops, limit);
        (self.ctx.go_on, self.ctx.waited) = (self.chain.into(), 0);
        // The page of code addresses last found through the page tables,
        // and where: the next block in it needs no finding (the TLB's
        // entry is its set's last used already).
        let mut page = (pc >> 12, addr >> 12, cpu.code_translations);
        loop {
            self.ctx.chain = 0;
            // SAFETY: made by `Emit` for this machine's helpers; it
            // touches the CPU by field offsets and through the helpers
            // below.
            unsafe { code(cpu, host as *mut H as *mut u8, &mut self.ctx) };
            // On to the next block without the dispatcher's own look:
            // if the block ended where that is let, and there is one in
            // the first table, checked under this translation, that
            // fits. Nothing that the look is for can have changed (a
            // block that reached more than memory did not end so).
            if self.ctx.chain == 0 || !self.chain {
                break;
            }
            // Into an exception's handler or out of one, or past an
            // `mtmsr`, `tlbli` or the like: the MSR may be another, and
            // with it the translations; an interrupt that
            // was kept waiting may now be let. What is due and when is
            // as it was, as long as nothing but memory was reached.
            if self.ctx.chain == ELSEWHERE {
                if self.ctx.stop.is_some() || host.left() || cpu.waiting || cpu.interrupt_ready() {
                    break;
                }
                key = self.code_key(cpu);
                let map = self.fast.select_again(cpu);
                (self.ctx.loads, self.ctx.stores) = (map.loads.as_ptr(), map.stores.as_ptr());
                page.0 = u32::MAX;
            }
            let pc = cpu.pc;
            let back = self.ctx.chain == MAYBE_BACK && self.ctx.last.wrapping_sub(pc) < BACK;
            if back && cpu.icount >= self.ctx.loops {
                // The machine looks at a loop it may try for a wait from
                // its second pass in a row. Where this is the first (as
                // with a loop in a loop, at each turn) it would only
                // note where the branch went: that is done below.
                let last = if self.ctx.back == 1 { self.last_back } else { self.ctx.back };
                if last == pc {
                    break;
                }
            }
            let (at, next) = self.cache[cache_slot(pc)];
            if at != pc || next == 0 || next == NEVER {
                break;
            }
            let b = &self.blocks[next as usize - 1];
            let (to, runs) = (b.code, b.runs);
            if cpu.icount + u64::from(b.len) > self.ctx.limit {
                break;
            }
            // A block whose code the page tables place is looked for in
            // the TLB, as the interpreter's fetch would be: the look
            // says which entry of its set is replaced next. A page
            // found there before is there still if no entry and no
            // segment was written since (`Placed`).
            if b.checked != key {
                let here = (pc >> 12, b.addr >> 12, cpu.code_translations);
                if here != page {
                    let seen = &mut self.placed[(pc >> 12) as usize % PLACED];
                    if (seen.at, seen.key) == (here, key) {
                        cpu.code_tlb_used(seen.keep, seen.set);
                    } else {
                        if cpu.code_addr(pc) != Some(b.addr) {
                            break;
                        }
                        self.stats.looked += 1;
                        if cpu.plain_code(pc).is_some() {
                            self.blocks[next as usize - 1].checked = key;
                        } else {
                            let bit = 1 << (pc >> 12 & 31);
                            *seen = Placed { at: here, key, keep: !bit, set: cpu.code_tlb_replace() & bit };
                        }
                    }
                    page = here;
                }
            }
            if back {
                self.ctx.back = pc;
            }
            code = to;
            self.stats.runs += 1;
            if runs < PROMOTE {
                let b = &mut self.blocks[next as usize - 1];
                b.runs += 1;
                if b.runs == PROMOTE {
                    self.due.push(next - 1);
                }
            }
        }
        for id in std::mem::take(&mut self.due) {
            self.promote(host, id);
        }
        if self.ctx.stored != 0 {
            self.ctx.stored = 0;
            host.stored();
        }
        settle(cpu, &mut self.ctx);
        self.stats.runs += 1;
        self.stats.entered += 1;
        self.stats.ran += cpu.icount - before - self.ctx.waited;
        self.stats.went_on = self.ctx.went_on;
        Some(self.ctx.stop.take().map_or(Ok(()), Err))
    }

    /// The block at `pc`, which the first table does not have: from the
    /// second, or queued when it has been reached often enough.
    #[cold]
    fn find(&mut self, cpu: &mut Cpu, host: &mut H, pc: u32) -> Option<u32> {
        if self.listed_open && !self.listed.is_empty() && cpu.icount >= self.listed_next {
            self.queue_listed(cpu, host);
        }
        let slot = *self.slots.entry(pc).or_insert(Slot::Seen(0));
        match slot {
            Slot::Never => {
                self.cache[cache_slot(pc)] = (pc, NEVER);
                return None;
            }
            Slot::Block(id) => {
                self.cache[cache_slot(pc)] = (pc, id + 1);
                return Some(id);
            }
            // Not yet, unless a JIT beside this one has translated code
            // at this start (a scout's, `scout_beside`): taken at once.
            Slot::Seen(n) if n < HOT && !self.shared().made.contains_key(&pc) => {
                self.slots.insert(pc, Slot::Seen(n + 1));
                return None;
            }
            Slot::Seen(_) => {
                let addr = cpu.code_addr(pc)?;
                let words = plan(host, pc, addr);
                let page = (host.code(addr) == Code::Ram).then_some(addr >> 12);
                if words.is_empty() || page.is_some_and(|p| self.banned.contains(&p)) {
                    self.slots.insert(pc, Slot::Never);
                    return None;
                }
                self.stats.interpreted += words.iter().filter(|(at, w)| lower(*at, *w).is_none()).count() as u64;
                let instructions: Box<[u32]> = words.iter().map(|w| w.1).collect();
                // Translated already, by a JIT beside this one: as it is
                // here now (just read).
                let found = self.shared().best(pc, &instructions);
                if let Some((code, optimised)) = found {
                    self.stats.shared += 1;
                    return Some(self.add(host, pc, addr, instructions, code, optimised));
                }
                // The listed starts are looked at from when the game
                // first runs code in RAM (it has copied its program
                // there by then).
                self.listed_open |= page.is_some();
                // Its page is watched once it is installed (`install`
                // finds its code still there).
                self.slots.insert(pc, Slot::Queued);
                self.queued.insert(pc, (addr, instructions, self.jobs.optimise));
                let helpers = self.helpers;
                let urgency = if self.scout { Urgency::Later } else { Urgency::Now };
                self.jobs.queue(self.generation, pc, pc + 4 * words.len() as u32, urgency, None, move |b, ptr| {
                    Emit::new(b, ptr, helpers).block(&words)
                });
            }
            Slot::Queued if self.ready.remove(&pc) => {
                // In the store already (`install`): a block if its code
                // is still what was translated.
                let (addr, words, optimised) = self.queued.remove(&pc).expect("ready blocks are queued");
                let code = self.shared().find(pc, &words, optimised);
                return match code {
                    Some(code) if same(host, addr, &words) => Some(self.add(host, pc, addr, words, code, optimised)),
                    _ => {
                        self.slots.remove(&pc);
                        self.stats.stale += 1;
                        None
                    }
                };
            }
            Slot::Queued if self.scout => {}
            Slot::Queued => {
                // Translated meanwhile by a JIT beside this one (a
                // scout's): taken, if its code is still what was queued.
                let found = self.queued.get(&pc).and_then(|(addr, words, _)| {
                    let (code, optimised) = self.shared().best(pc, words)?;
                    same(host, *addr, words).then_some((code, optimised))
                });
                if let Some((code, optimised)) = found {
                    let (addr, words, _) = self.queued.remove(&pc).expect("just found");
                    self.ready.remove(&pc);
                    self.stats.shared += 1;
                    return Some(self.add(host, pc, addr, words, code, optimised));
                }
                // Queued ahead (the hot-block list): to the front now.
                self.jobs.reached(pc);
            }
        }
        self.install(host, pc);
        match self.slots.get(&pc) {
            Some(&Slot::Block(id)) => Some(id),
            _ => None,
        }
    }

    /// Put the finished translation for `want` among the blocks.
    fn install(&mut self, host: &mut H, want: u32) {
        let mut done = self.jobs.finished(false, want);
        if done.is_empty() {
            return;
        }
        // With it, others finished and not yet reached, put in the
        // store beside it (one copy into executable memory for the lot,
        // which costs much the same as for one), to become blocks when
        // the game reaches them (`find`).
        let extra = done.len();
        done.extend(self.jobs.finished_some(BESIDE, |s| s != want && self.queued.contains_key(&s)));
        self.put_in(host, done, extra);
    }

    /// A scout's (`scout_beside`): put the translations finished in the
    /// store, where the JIT it scouts for finds them, whether the scout
    /// reaches their starts again or not; [`SHARED_MOST`] at a time, so
    /// the store is not held long from the game's thread.
    pub fn share_finished(&mut self, host: &mut H) {
        self.jobs.finished(false, u32::MAX);
        let done = self.jobs.finished_some(SHARED_MOST, |s| self.queued.contains_key(&s));
        if !done.is_empty() {
            self.put_in(host, done, 0);
        }
    }

    /// Put `done` in the store: the first `extra` as blocks, the rest as
    /// translations ready for when the game reaches them.
    fn put_in(&mut self, host: &mut H, done: Vec<Done>, extra: usize) {
        let t0 = Instant::now();
        let mut keep = Vec::new();
        for (k, d) in done.into_iter().enumerate() {
            if k >= extra {
                match (d.code, self.queued.get(&d.start)) {
                    (Ok(c), Some((_, words, optimised))) => {
                        keep.push((d.start, 0, words.clone(), *optimised, c));
                        self.ready.insert(d.start);
                    }
                    (Err(e), _) => {
                        eprintln!("jit: PowerPC block at {:#x}: {e}", d.start);
                        self.queued.remove(&d.start);
                        self.slots.insert(d.start, Slot::Never);
                    }
                    _ => {}
                }
                continue;
            }
            let Some((addr, words, optimised)) = self.queued.remove(&d.start) else { continue };
            match d.code {
                // Written over since: what was translated is not what is
                // there.
                Ok(_) if !same(host, addr, &words) => {
                    self.slots.remove(&d.start);
                    self.stats.stale += 1;
                }
                Ok(c) => keep.push((d.start, addr, words, optimised, c)),
                Err(e) => {
                    eprintln!("jit: PowerPC block at {:#x}: {e}", d.start);
                    self.slots.insert(d.start, Slot::Never);
                }
            }
        }
        if keep.is_empty() {
            return;
        }
        let entries = self.shared().put(&keep.iter().map(|k| (k.0, &k.2[..], k.3, &k.4)).collect::<Vec<_>>());
        for ((pc, addr, words, optimised, c), entry) in keep.into_iter().zip(entries) {
            self.stats.time += c.time;
            let Some((code, size)) = entry else {
                self.ready.remove(&pc);
                self.queued.remove(&pc);
                self.slots.insert(pc, Slot::Never);
                continue;
            };
            self.stats.shared += u64::from(size == 0);
            self.stats.code_bytes += size as u64;
            if !self.ready.contains(&pc) {
                self.add(host, pc, addr, words, code, optimised);
            }
        }
        self.stats.time += t0.elapsed();
        self.stats.here += t0.elapsed();
    }

    /// Block `code`, at `pc` from the instructions `words` at `addr`
    /// (which are there now), among the blocks: its number.
    fn add(&mut self, host: &mut H, pc: u32, addr: u32, words: Box<[u32]>, code: BlockFn, optimised: bool) -> u32 {
        let id = self.blocks.len() as u32;
        let len = words.len() as u32;
        let ram = host.code(addr) == Code::Ram;
        let words = if ram { words } else { Box::default() };
        let runs = if self.two_tier && !optimised { 0 } else { u32::MAX };
        self.blocks.push(Block { code, pc, addr, len, words, live: true, runs, checked: 0 });
        if let Some((list, hash)) = &self.list {
            list.add_pairs(Chip::Ppc, *hash, [(pc, addr)]);
        }
        self.slots.insert(pc, Slot::Block(id));
        if ram {
            // Its code is as it was made from now: watched from now
            // (the page may have been written, and not watched,
            // since the block was queued).
            let page = addr >> 12;
            self.pages.entry(page).or_default().push(id);
            if !self.fast.watched.contains(page) {
                host.watch(page, true);
                self.fast.watch(page, true);
            }
            host.code_at(addr, len);
        }
        self.stats.blocks += 1;
        self.stats.instructions += u64::from(len);
        id
    }

    /// Block `id`, of the first tier, has run often: queue it to be
    /// translated with the optimiser, behind what is wanted now.
    #[cold]
    fn promote(&mut self, host: &mut H, id: u32) {
        let b = &mut self.blocks[id as usize];
        b.runs = u32::MAX;
        if !b.live || self.promoting.contains_key(&b.pc) {
            return;
        }
        let (pc, addr) = (b.pc, b.addr);
        let words = plan(host, pc, addr);
        // Its code as it was made from (a block in RAM is dropped when
        // its page is written over it, so this is a check).
        if words.len() != b.len as usize
            || (!b.words.is_empty() && words.iter().map(|w| w.1).ne(b.words.iter().copied()))
        {
            return;
        }
        let instructions: Box<[u32]> = words.iter().map(|w| w.1).collect();
        let found = self.shared().find(pc, &instructions, true);
        if let Some(code) = found {
            self.blocks[id as usize].code = code;
            self.stats.promoted += 1;
            self.stats.shared += 1;
            return;
        }
        self.promoting.insert(pc, (id, addr, instructions));
        let helpers = self.helpers;
        self.jobs.optimise = true;
        self.jobs.queue(self.generation, pc, pc + 4 * words.len() as u32, Urgency::Later, None, move |b, ptr| {
            Emit::new(b, ptr, helpers).block(&words)
        });
        self.jobs.optimise = false;
    }

    /// Put in the optimised translations finished: each in place of its
    /// block's code, if the block is still the one it was made for and
    /// its code is still there.
    fn promoted(&mut self, host: &mut H) {
        let done = self.jobs.finished_of(|start| self.promoting.contains_key(&start));
        if done.is_empty() {
            return;
        }
        let t0 = Instant::now();
        let mut keep = Vec::new();
        for d in done {
            let Some((id, addr, words)) = self.promoting.remove(&d.start) else { continue };
            let b = &self.blocks[id as usize];
            match d.code {
                Ok(c) if b.live && b.pc == d.start && b.addr == addr && same(host, addr, &words) => {
                    keep.push((id, d.start, words, c))
                }
                Ok(_) => self.stats.stale += 1,
                Err(e) => eprintln!("jit: PowerPC block at {:#x}, optimised: {e}", d.start),
            }
        }
        if keep.is_empty() {
            return;
        }
        let entries = self.shared().put(&keep.iter().map(|k| (k.1, &k.2[..], true, &k.3)).collect::<Vec<_>>());
        for ((id, _, _, c), entry) in keep.into_iter().zip(entries) {
            self.stats.time += c.time;
            let Some((code, size)) = entry else { continue };
            self.blocks[id as usize].code = code;
            self.stats.promoted += 1;
            self.stats.shared += u64::from(size == 0);
            self.stats.code_bytes += size as u64;
        }
        self.stats.time += t0.elapsed();
        self.stats.here += t0.elapsed();
    }

    /// Block `id` is not to be run again: nor is its optimised
    /// translation, if one is being made, put in (it is told apart from
    /// what is queued at its start next by the key).
    fn forget(&mut self, id: u32) {
        let b = &mut self.blocks[id as usize];
        if std::mem::replace(&mut b.live, false) {
            let pc = b.pc;
            self.generation += 1;
            if self.promoting.get(&pc).is_some_and(|p| p.0 == id) {
                self.promoting.remove(&pc);
            }
            self.slots.remove(&pc);
            let cached = &mut self.cache[cache_slot(pc)];
            if cached.0 == pc {
                *cached = (0, 0);
            }
        }
    }

    /// The RAM was replaced as a whole (a save state loaded): every block
    /// made from it goes, and what is being translated is installed only
    /// if its code is still there; the pages are not counted as written
    /// (nor given up on). The host is to stop watching them itself.
    pub fn forget_ram(&mut self) {
        self.generation += 1;
        // And the processor with it, its TLB too.
        self.fast.maps.clear();
        self.placed = [Placed::default(); PLACED];
        for (page, ids) in std::mem::take(&mut self.pages) {
            self.fast.watch(page, false);
            ids.into_iter().for_each(|id| self.forget(id));
        }
    }

    /// The machine's memory was copied over from another's (run-ahead's
    /// shadow: `Machine::copy_from`): the pages of translated code it
    /// wrote are looked at as after a write, but not counted towards
    /// giving them up, as each copy puts back code the machine wrote
    /// over while ahead (code the machine wrote itself since it last ran
    /// a block, taken with them, is not counted either).
    pub fn copied(&mut self, host: &mut H) {
        let written = host.written();
        for page in &written {
            self.fast.watch(*page, false);
        }
        self.rewritten(host, &written, false);
    }

    /// Pages that hold translated code were written: the blocks whose
    /// instructions are no longer there go, and the rest are kept, their
    /// page watched again (a page's data written beside its code). A
    /// page written over its blocks `MOST_REWRITES` times is given up
    /// (if `count`).
    /// What is being translated is checked the same way when it is
    /// done (`install`).
    #[cold]
    fn rewritten(&mut self, host: &mut H, pages: &[u32], count: bool) {
        for &page in pages {
            let mut kept = Vec::new();
            let mut over = false;
            for id in self.pages.remove(&page).unwrap_or_default() {
                let b = &self.blocks[id as usize];
                if !b.live {
                    continue;
                }
                if same(host, b.addr, &b.words) {
                    kept.push(id);
                } else {
                    self.forget(id);
                    self.stats.rewritten += 1;
                    over = true;
                }
            }
            if over && count {
                let times = self.rewrites.entry(page).or_insert(0);
                *times += 1;
                if *times > MOST_REWRITES && self.banned.insert(page) {
                    self.stats.given_up += 1;
                    kept.drain(..).for_each(|id| self.forget(id));
                }
            }
            if !kept.is_empty() {
                self.stats.kept += kept.len() as u64;
                host.watch(page, true);
                self.fast.watch(page, true);
                for &id in &kept {
                    let b = &self.blocks[id as usize];
                    host.code_at(b.addr, b.len);
                }
                self.pages.insert(page, kept);
            }
        }
    }
}

/// Whether the code at `addr` is still `words`.
fn same<H: Host>(host: &H, addr: u32, words: &[u32]) -> bool {
    (0..words.len() as u32).all(|k| host.fetch(addr.wrapping_add(4 * k)) == Some(words[k as usize]))
}

/// The instructions of the block at `pc`, whose code is at `addr`: to
/// the first branch or instruction that ends a block, the end of the
/// 4 KB page, or [`MAX_BLOCK`]. None if the first is the interpreter's
/// and ends the block (nothing would be gained).
fn plan<H: Host>(host: &H, pc: u32, addr: u32) -> Vec<(u32, u32)> {
    let mut words = Vec::new();
    if host.code(addr) == Code::No {
        return words;
    }
    for k in 0..MAX_BLOCK as u32 {
        let at = pc.wrapping_add(4 * k);
        if k > 0 && at & 0xfff == 0 {
            break;
        }
        let Some(w) = host.fetch(addr.wrapping_add(4 * k)) else { break };
        let lowered = lower(at, w);
        let ends = match lowered {
            // A branch on a condition that does not link is left by if
            // taken, and the block goes on if not.
            Some(Op::Branch { ctr, cr, link, .. }) => link || (ctr.is_none() && cr.is_none()),
            Some(_) => false,
            None => ends_block(w),
        };
        if ends && lowered.is_none() && k == 0 && !only_translates(w) {
            break;
        }
        words.push((at, w));
        if ends {
            break;
        }
    }
    words
}

// ---- the helpers a block calls

type HLoad<H> = unsafe extern "C" fn(*mut Cpu, *mut H, *mut Ctx, u32, u32, u32) -> u64;
type HStore<H> = unsafe extern "C" fn(*mut Cpu, *mut H, *mut Ctx, u32, u32, u32, u32) -> u32;
type HExec<H> = unsafe extern "C" fn(*mut Cpu, *mut H, *mut Ctx, u32, u32) -> u32;

/// What a helper tells its block: go on; the instruction is done but
/// the block is over (the PC is at the next); the instruction ended in
/// an exception or a stop (the PC is where that left it).
const ON: u32 = 0;
const OVER: u32 = 1;
const ENDED: u32 = 2;

/// In `Ctx::chain`: the block ended in an exception, an `rfi` or an
/// instruction that changes what addresses mean or which interrupts are
/// let (`only_translates`).
const ELSEWHERE: u32 = 3;
/// In `Ctx::chain`: the block ended in a branch that may be one a short
/// way back (to an address in a register, or one known to be): the
/// dispatcher says whether it is, and whether it is let.
const MAYBE_BACK: u32 = 2;
const RFI: u32 = 0x4c00_0064;
const SC: u32 = 0x4400_0002;

/// A load of `size` bytes: the value, and the status above bit 32.
unsafe extern "C" fn h_load<H: Host>(cpu: *mut Cpu, host: *mut H, ctx: *mut Ctx, pc: u32, ea: u32, size: u32) -> u64 {
    // SAFETY: the block was entered with these (`PpcJit::enter`).
    let (cpu, host, ctx) = unsafe { (&mut *cpu, &mut *host, &mut *ctx) };
    host.begin(pc, cpu.icount - 1);
    ctx.last = pc;
    ctx.calls.loads += 1;
    let got = cpu.load(host, pc, ea, size as u8);
    if matches!(got, Ok(Some(_))) {
        // SAFETY: `enter` set it to the maps the block's tables are of.
        unsafe { (*ctx.fast).note(cpu, ea) };
    }
    match got {
        Ok(Some(v)) if host.left() && !goes_on(cpu, host, ctx) => {
            cpu.pc = pc.wrapping_add(4);
            u64::from(OVER) << 32 | u64::from(v)
        }
        Ok(Some(v)) => v.into(),
        Ok(None) => {
            ctx.chain = ELSEWHERE;
            u64::from(ENDED) << 32
        }
        Err(stop) => {
            cpu.pc = pc;
            ctx.stop = Some(stop);
            u64::from(ENDED) << 32
        }
    }
}

unsafe extern "C" fn h_store<H: Host>(
    cpu: *mut Cpu,
    host: *mut H,
    ctx: *mut Ctx,
    pc: u32,
    ea: u32,
    size: u32,
    v: u32,
) -> u32 {
    // SAFETY: the block was entered with these (`PpcJit::enter`).
    let (cpu, host, ctx) = unsafe { (&mut *cpu, &mut *host, &mut *ctx) };
    host.begin(pc, cpu.icount - 1);
    ctx.last = pc;
    ctx.calls.stores += 1;
    let got = cpu.store(host, pc, ea, size as u8, v);
    if matches!(got, Ok(true)) {
        // SAFETY: `enter` set it to the maps the block's tables are of.
        unsafe { (*ctx.fast).note(cpu, ea) };
    }
    match got {
        Ok(true) if host.left() && !goes_on(cpu, host, ctx) => {
            cpu.pc = pc.wrapping_add(4);
            OVER
        }
        Ok(true) => ON,
        Ok(false) => {
            ctx.chain = ELSEWHERE;
            ENDED
        }
        Err(stop) => {
            cpu.pc = pc;
            ctx.stop = Some(stop);
            ENDED
        }
    }
}

/// The instruction `word` at `pc` on the interpreter: `ON` if the block
/// may go on after it.
unsafe extern "C" fn h_exec<H: Host>(cpu: *mut Cpu, host: *mut H, ctx: *mut Ctx, pc: u32, word: u32) -> u32 {
    // SAFETY: the block was entered with these (`PpcJit::enter`).
    let (cpu, host, ctx) = unsafe { (&mut *cpu, &mut *host, &mut *ctx) };
    host.begin(pc, cpu.icount - 1);
    ctx.last = pc;
    if ctx.calls.by_kind {
        *ctx.calls.interpreted.entry(::ppc::decode_op(word).name()).or_insert(0) += 1;
    }
    cpu.pc = pc;
    settle(cpu, ctx);
    if let Err(stop) = cpu.exec_one(host, pc, word) {
        ctx.stop = Some(stop);
        return ENDED;
    }
    // The instruction may have used the data TLB, or written it.
    // SAFETY: `enter` set it to the maps the block's tables are of.
    unsafe { (*ctx.fast).resync(cpu) };
    // An exception's handler is left, or the instruction is one that
    // has an exception only, or changes only what addresses mean or
    // which interrupts are let, which the dispatcher asks again (of the
    // others that end a block some move what is due, and the machine
    // looks at that).
    if matches!(word, RFI | SC) || (cpu.pc != pc.wrapping_add(4) && !ends_block(word)) || only_translates(word) {
        ctx.chain = ELSEWHERE;
    }
    if cpu.pc != pc.wrapping_add(4) || host.left() || cpu.interrupt_ready() || cpu.waiting {
        OVER
    } else {
        ON
    }
}

/// A floating-point load: the value in `ctx.wide`.
unsafe extern "C" fn h_load_fp<H: Host>(
    cpu: *mut Cpu,
    host: *mut H,
    ctx: *mut Ctx,
    pc: u32,
    ea: u32,
    double: u32,
) -> u32 {
    // SAFETY: the block was entered with these (`PpcJit::enter`).
    let (cpu, host, ctx) = unsafe { (&mut *cpu, &mut *host, &mut *ctx) };
    host.begin(pc, cpu.icount - 1);
    ctx.last = pc;
    ctx.calls.loads += 1;
    let got = cpu.load_fp(host, pc, ea, double != 0);
    if matches!(got, Ok(Some(_))) {
        // SAFETY: `enter` set it to the maps the block's tables are of.
        unsafe { (*ctx.fast).note(cpu, ea) };
    }
    match got {
        Ok(Some(v)) => {
            ctx.wide = v;
            if host.left() && !goes_on(cpu, host, ctx) {
                cpu.pc = pc.wrapping_add(4);
                OVER
            } else {
                ON
            }
        }
        Ok(None) => {
            ctx.chain = ELSEWHERE;
            ENDED
        }
        Err(stop) => {
            cpu.pc = pc;
            ctx.stop = Some(stop);
            ENDED
        }
    }
}

unsafe extern "C" fn h_store_fp<H: Host>(
    cpu: *mut Cpu,
    host: *mut H,
    ctx: *mut Ctx,
    pc: u32,
    ea: u32,
    double: u32,
    bits: u64,
) -> u32 {
    // SAFETY: the block was entered with these (`PpcJit::enter`).
    let (cpu, host, ctx) = unsafe { (&mut *cpu, &mut *host, &mut *ctx) };
    host.begin(pc, cpu.icount - 1);
    ctx.last = pc;
    ctx.calls.stores += 1;
    let got = cpu.store_fp(host, pc, ea, double != 0, bits);
    if matches!(got, Ok(true)) {
        // SAFETY: `enter` set it to the maps the block's tables are of.
        unsafe { (*ctx.fast).note(cpu, ea) };
    }
    match got {
        Ok(true) if host.left() && !goes_on(cpu, host, ctx) => {
            cpu.pc = pc.wrapping_add(4);
            OVER
        }
        Ok(true) => ON,
        Ok(false) => {
            ctx.chain = ELSEWHERE;
            ENDED
        }
        Err(stop) => {
            cpu.pc = pc;
            ctx.stop = Some(stop);
            ENDED
        }
    }
}

type HLoadFp<H> = unsafe extern "C" fn(*mut Cpu, *mut H, *mut Ctx, u32, u32, u32) -> u32;
type HStoreFp<H> = unsafe extern "C" fn(*mut Cpu, *mut H, *mut Ctx, u32, u32, u32, u64) -> u32;

// The interpreter's functions that touch the processor alone.

unsafe extern "C" fn h_fp_arith(cpu: *mut Cpu, ctx: *mut Ctx, op: u32, w: u32) {
    // SAFETY: the block's processor; `op` is `lower`'s, in `Op::ALL`.
    unsafe {
        settle(&mut *cpu, &mut *ctx);
        (*cpu).fp_arith(::ppc::Op::ALL[op as usize], w)
    }
}

unsafe extern "C" fn h_fp_compare(cpu: *mut Cpu, ctx: *mut Ctx, w: u32, ordered: u32) {
    // SAFETY: the block's processor.
    unsafe {
        settle(&mut *cpu, &mut *ctx);
        (*cpu).fp_compare(w, ordered != 0)
    }
}

unsafe extern "C" fn h_fp_to_int(cpu: *mut Cpu, ctx: *mut Ctx, w: u32, zero: u32) {
    // SAFETY: the block's processor.
    unsafe {
        settle(&mut *cpu, &mut *ctx);
        (*cpu).fp_to_int(w, zero != 0)
    }
}

unsafe extern "C" fn h_fp_other(cpu: *mut Cpu, ctx: *mut Ctx, op: u32, w: u32) {
    // SAFETY: the block's processor; `op` is `lower`'s, in `Op::ALL`.
    unsafe {
        settle(&mut *cpu, &mut *ctx);
        (*cpu).fp_other(::ppc::Op::ALL[op as usize], w)
    }
}

unsafe extern "C" fn h_mfdec(cpu: *mut Cpu, _: u32) -> u32 {
    // SAFETY: the block's processor.
    unsafe { (*cpu).read_dec() }
}

unsafe extern "C" fn h_mftb(cpu: *mut Cpu, upper: u32) -> u32 {
    // SAFETY: the block's processor.
    unsafe { (*cpu).read_timebase(upper != 0) }
}

extern "C" fn h_single_to_double(w: u32) -> u64 {
    ::ppc::fp::single_to_double(w)
}

extern "C" fn h_double_to_single(d: u64) -> u32 {
    ::ppc::fp::double_to_single(d)
}

type HFp = unsafe extern "C" fn(*mut Cpu, *mut Ctx, u32, u32);
type HCpu2 = unsafe extern "C" fn(*mut Cpu, u32) -> u32;

// ---- the emitter

const OFF_GPR: i32 = offset_of!(Cpu, gpr) as i32;
const OFF_PC: i32 = offset_of!(Cpu, pc) as i32;
const OFF_CR: i32 = offset_of!(Cpu, cr) as i32;
const OFF_XER: i32 = offset_of!(Cpu, xer) as i32;
const OFF_LR: i32 = offset_of!(Cpu, lr) as i32;
const OFF_CTR: i32 = offset_of!(Cpu, ctr) as i32;
const OFF_ICOUNT: i32 = offset_of!(Cpu, icount) as i32;
const OFF_LAST: i32 = offset_of!(Ctx, last) as i32;
const OFF_WIDE: i32 = offset_of!(Ctx, wide) as i32;
const OFF_LOADS: i32 = offset_of!(Ctx, loads) as i32;
const OFF_STORES: i32 = offset_of!(Ctx, stores) as i32;
const OFF_STORED: i32 = offset_of!(Ctx, stored) as i32;
const OFF_DIRTY_BASE: i32 = offset_of!(Ctx, dirty_base) as i32;
const OFF_DIRTY: i32 = offset_of!(Ctx, dirty) as i32;
const OFF_BACK: i32 = offset_of!(Ctx, back) as i32;
const OFF_CHAIN: i32 = offset_of!(Ctx, chain) as i32;
const OFF_LOOPS: i32 = offset_of!(Ctx, loops) as i32;
const OFF_LIMIT: i32 = offset_of!(Ctx, limit) as i32;
const OFF_FPRF_BITS: i32 = offset_of!(Ctx, fprf_bits) as i32;
const OFF_FPRF_KIND: i32 = offset_of!(Ctx, fprf_kind) as i32;
const OFF_FPRF_CMP: i32 = offset_of!(Ctx, fprf_cmp) as i32;
const OFF_FPR: i32 = offset_of!(Cpu, fpr) as i32;
const OFF_MSR: i32 = offset_of!(Cpu, msr) as i32;
/// The most registers a load's or store's slow path stores.
const MOST_SPILLED: usize = 8;
const OFF_FPSCR: i32 = offset_of!(Cpu, fpscr) as i32;

/// Where the processor keeps a special register.
fn off_kept(kept: Kept) -> i32 {
    let at = match kept {
        Kept::Dsisr => offset_of!(Cpu, dsisr),
        Kept::Dar => offset_of!(Cpu, dar),
        Kept::Srr0 => offset_of!(Cpu, srr0),
        Kept::Srr1 => offset_of!(Cpu, srr1),
        Kept::Sprg(n) => offset_of!(Cpu, sprg) + 4 * usize::from(n),
        Kept::Tlb(n) => offset_of!(Cpu, tlb_regs) + 4 * usize::from(n),
        Kept::Ear => offset_of!(Cpu, ear),
    };
    at as i32
}

struct Emit<'a, 'b> {
    b: &'a mut FunctionBuilder<'b>,
    ptr: Type,
    cpu: Value,
    host: Value,
    ctx: Value,
    h: Helpers,
    s_load: SigRef,
    s_store: SigRef,
    s_exec: SigRef,
    s_load_fp: SigRef,
    s_store_fp: SigRef,
    s_cpu2: SigRef,
    s_fp: SigRef,
    s_widen: SigRef,
    s_narrow: SigRef,
    /// The instruction count on entry, or at the start of this pass.
    base: Value,
    /// The processor's registers the block has in values of its own,
    /// by offset: the value, and whether it is yet to be stored.
    held: std::collections::BTreeMap<i32, (Value, bool)>,
    /// For a block that branches to its own start: the start, where
    /// its code begins again (given the count), and its length.
    again: Option<(u32, ir::Block, u64)>,
    /// MSR[FP] has been seen set since the block began or last called
    /// the interpreter: floating point is available.
    fp_on: bool,
    /// MSR[PR] has been found clear since the interpreter last ran.
    supervisor: bool,
    /// The floating-point registers known to hold a value a single
    /// holds exactly, or a NaN: what a single's load or arithmetic
    /// left there.
    singles: u32,
    /// Whether the FPSCR's rounding is to nearest, once the block has
    /// asked (nothing a block does itself changes it).
    nearest: Option<Value>,
    /// Of the values the block has the floating-point registers in
    /// (`fpr`): the 64 bits, and the single the host converts it to,
    /// where the block has made them (on its main line).
    bits: HashMap<Value, Value>,
    narrowed: HashMap<Value, Value>,
}

impl<'a, 'b> Emit<'a, 'b> {
    fn new(b: &'a mut FunctionBuilder<'b>, ptr: Type, h: Helpers) -> Self {
        let entry = b.create_block();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        let p = b.block_params(entry).to_vec();
        let base = b.ins().load(I64, trusted(), p[0], OFF_ICOUNT);
        let s_load = sig(b, &[ptr, ptr, ptr, I32, I32, I32], Some(I64));
        let s_store = sig(b, &[ptr, ptr, ptr, I32, I32, I32, I32], Some(I32));
        let s_exec = sig(b, &[ptr, ptr, ptr, I32, I32], Some(I32));
        let s_load_fp = sig(b, &[ptr, ptr, ptr, I32, I32, I32], Some(I32));
        let s_store_fp = sig(b, &[ptr, ptr, ptr, I32, I32, I32, I64], Some(I32));
        let s_cpu2 = sig(b, &[ptr, I32], Some(I32));
        let s_fp = sig(b, &[ptr, ptr, I32, I32], None);
        let s_widen = sig(b, &[I32], Some(I64));
        let s_narrow = sig(b, &[I64], Some(I32));
        Emit {
            b,
            ptr,
            cpu: p[0],
            host: p[1],
            ctx: p[2],
            h,
            s_load,
            s_store,
            s_exec,
            s_load_fp,
            s_store_fp,
            s_cpu2,
            s_fp,
            s_widen,
            s_narrow,
            base,
            held: Default::default(),
            again: None,
            fp_on: false,
            supervisor: false,
            singles: 0,
            nearest: None,
            bits: HashMap::new(),
            narrowed: HashMap::new(),
        }
    }

    fn k(&mut self, v: u32) -> Value {
        self.b.ins().iconst(I32, i64::from(v))
    }

    /// The 32-bit register of the processor at `off`: what the block
    /// last read or wrote there, if it has (`held`).
    fn ld(&mut self, off: i32) -> Value {
        if let Some(&(v, _)) = self.held.get(&off) {
            return v;
        }
        let v = self.b.ins().load(I32, trusted(), self.cpu, off);
        self.held.insert(off, (v, false));
        v
    }

    /// Write it: in the block's own keeping until `sync`.
    fn st(&mut self, off: i32, v: Value) {
        self.held.insert(off, (v, true));
    }

    /// Store the registers written since the last time, so the
    /// processor is as the interpreter would have it: before anything
    /// that may leave the block or that reads the processor itself.
    /// Only on the block's main line (never in a side block that
    /// leaves: what is noted here holds for the code that follows).
    fn sync(&mut self) {
        for (&off, (v, dirty)) in self.held.iter_mut() {
            if std::mem::take(dirty) {
                self.b.ins().store(trusted(), *v, self.cpu, off);
            }
        }
    }

    /// Floating-point register `r`, a double: what the block last
    /// read or wrote there, if it has. Unlike the others these are
    /// stored as they are written (`hold`), so a call that reads them
    /// needs nothing stored first; what is kept is the value, with its
    /// bits and its single. On the block's main line only.
    fn fpr(&mut self, r: u32) -> Value {
        let off = OFF_FPR + 8 * (r & 31) as i32;
        if let Some(&(v, _)) = self.held.get(&off) {
            return v;
        }
        let v = self.b.ins().load(types::F64, trusted(), self.cpu, off);
        self.held.insert(off, (v, false));
        v
    }

    /// Register `r` is `v`, which is stored there already.
    fn hold(&mut self, r: u32, v: Value) {
        self.held.insert(OFF_FPR + 8 * (r & 31) as i32, (v, false));
    }

    /// Register `r` is no longer what the block has it as: a call
    /// wrote it.
    fn forget(&mut self, r: u32) {
        self.held.remove(&(OFF_FPR + 8 * (r & 31) as i32));
    }

    /// Register `r`'s 64 bits.
    fn fpr_bits(&mut self, r: u32) -> Value {
        let v = self.fpr(r);
        if let Some(&bits) = self.bits.get(&v) {
            return bits;
        }
        let bits = self.b.ins().bitcast(I64, MemFlagsData::new(), v);
        self.bits.insert(v, bits);
        bits
    }

    /// Register `r` as the host converts it to a single.
    fn fpr_single(&mut self, r: u32) -> Value {
        let v = self.fpr(r);
        if let Some(&f) = self.narrowed.get(&v) {
            return f;
        }
        let f = self.b.ins().fdemote(types::F32, v);
        self.narrowed.insert(v, f);
        f
    }

    fn reg(&mut self, r: u8) -> Value {
        self.ld(OFF_GPR + 4 * i32::from(r & 31))
    }

    fn set_reg(&mut self, r: u8, v: Value) {
        self.st(OFF_GPR + 4 * i32::from(r & 31), v);
    }

    fn src(&mut self, s: Src) -> Value {
        match s {
            Src::Reg(r) => self.reg(r),
            Src::Imm(v) => self.k(v),
        }
    }

    /// 1 or 0 from a comparison.
    fn bit(&mut self, c: Value) -> Value {
        self.b.ins().uextend(I32, c)
    }

    /// The count of instructions is `n` more than on entry.
    fn counted(&mut self, n: u64) {
        let k = self.b.ins().iconst(I64, n as i64);
        let v = self.b.ins().iadd(self.base, k);
        self.b.ins().store(trusted(), v, self.cpu, OFF_ICOUNT);
    }

    /// Store the registers written since the last `sync`, in a side
    /// block that may leave: they stay to be stored on the main line.
    fn spill(&mut self) {
        for (&off, &(v, dirty)) in &self.held {
            if dirty {
                self.b.ins().store(trusted(), v, self.cpu, off);
            }
        }
    }

    /// The count on entry as it is after a helper's call at the block's
    /// `n`th instruction, which may have counted the time an access
    /// took (`goes_on`): what `counted(n)` stored and that time.
    fn rebased(&mut self, n: u64) -> Value {
        let now = self.b.ins().load(I64, trusted(), self.cpu, OFF_ICOUNT);
        self.b.ins().iadd_imm_s(now, -(n as i64))
    }

    /// Leave if `status` is not `ON`; go on in a new block. The status
    /// of a call made with the registers stored (`sync`, or `spill` on
    /// the side path the call is on): only those at `since`, written
    /// after it, are stored on the way out.
    fn over_unless_on(&mut self, status: Value, since: &[i32]) {
        let (out, on) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(out);
        self.b.ins().brif(status, out, &[], on, &[]);
        self.b.switch_to_block(out);
        for off in since {
            if let Some(&(v, true)) = self.held.get(off) {
                self.b.ins().store(trusted(), v, self.cpu, *off);
            }
        }
        self.b.ins().return_(&[]);
        self.b.switch_to_block(on);
    }

    /// Leave if `status` is `ENDED`; go on in a new block. The status
    /// of a call made with the registers stored, none written since.
    fn over_if_ended(&mut self, status: Value) {
        let ended = self.b.ins().icmp_imm_u(IntCC::Equal, status, i64::from(ENDED));
        let (out, on) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ended, out, &[], on, &[]);
        self.b.switch_to_block(out);
        self.b.ins().return_(&[]);
        self.b.switch_to_block(on);
    }

    /// Leave for `pc` after instruction `n`, at `last`, saying how the
    /// next block may follow (`Ctx::chain`).
    fn leave(&mut self, pc: Value, last: u32, n: u64, chain: Chain) {
        self.sync();
        self.b.ins().store(trusted(), pc, self.cpu, OFF_PC);
        let chain = self.k(match chain {
            Chain::To(to) if last.wrapping_sub(to) >= BACK => 1,
            Chain::Free => 1,
            Chain::To(_) | Chain::Dynamic => MAYBE_BACK,
        });
        self.b.ins().store(trusted(), chain, self.ctx, OFF_CHAIN);
        let last = self.k(last);
        self.b.ins().store(trusted(), last, self.ctx, OFF_LAST);
        self.counted(n);
        self.b.ins().return_(&[]);
    }

    fn block(&mut self, words: &[(u32, u32)]) {
        let start = words[0].0;
        let back = |&(pc, w): &(u32, u32)| matches!(lower(pc, w), Some(Op::Branch { to: Target::Addr(a), link: false, .. }) if a == start);
        if words.iter().any(back) {
            let head = self.b.create_block();
            self.b.append_block_param(head, I64);
            self.b.ins().jump(head, &[self.base.into()]);
            self.b.switch_to_block(head);
            self.base = self.b.block_params(head)[0];
            self.again = Some((start, head, words.len() as u64));
        }
        let mut open = true;
        for (k, &(pc, w)) in words.iter().enumerate() {
            let n = k as u64 + 1;
            match lower(pc, w) {
                Some(Op::Branch { ctr, cr, to, link }) => {
                    let last = k + 1 == words.len();
                    self.branch(pc, n, ctr, cr, to, link, last);
                    open = !last;
                }
                Some(op) => self.op(pc, n, w, op),
                None => {
                    self.sync();
                    self.counted(n);
                    let (cpu, host, ctx, s, f) = (self.cpu, self.host, self.ctx, self.s_exec, self.h.exec);
                    let (pcv, wv) = (self.k(pc), self.k(w));
                    let status = call(self.b, self.ptr, s, f, &[cpu, host, ctx, pcv, wv]).expect("a status");
                    // The interpreter may have written any register.
                    self.held.clear();
                    (self.fp_on, self.supervisor, self.singles, self.nearest) = (false, false, 0, None);
                    if ends_block(w) {
                        self.b.ins().return_(&[]);
                        open = false;
                    } else {
                        self.over_unless_on(status, &[]);
                    }
                }
            }
        }
        if open {
            let &(last, _) = words.last().expect("a block has instructions");
            let next = self.k(last.wrapping_add(4));
            self.leave(next, last, words.len() as u64, Chain::Free);
        }
    }

    /// CR field `field` from `nibble`'s three bits and XER[SO].
    fn set_crf(&mut self, field: u8, nibble: Value) {
        let shift = 28 - 4 * u32::from(field & 7);
        let xer = self.ld(OFF_XER);
        let so = self.b.ins().ushr_imm_u(xer, 31);
        let nibble = self.b.ins().bor(nibble, so);
        let nibble = self.b.ins().ishl_imm_u(nibble, i64::from(shift));
        let cr = self.ld(OFF_CR);
        let cr = self.b.ins().band_imm_u(cr, i64::from(!(0xfu32 << shift)));
        let cr = self.b.ins().bor(cr, nibble);
        self.st(OFF_CR, cr);
    }

    /// 8, 4 or 2: `lt`, else `gt`, else neither.
    fn nibble(&mut self, lt: Value, gt: Value) -> Value {
        let (eight, four, two) = (self.k(8), self.k(4), self.k(2));
        let rest = self.b.ins().select(gt, four, two);
        self.b.ins().select(lt, eight, rest)
    }

    fn set_cr0(&mut self, r: Value) {
        let lt = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, r, 0);
        let gt = self.b.ins().icmp_imm_u(IntCC::NotEqual, r, 0);
        let nibble = self.nibble(lt, gt);
        self.set_crf(0, nibble);
    }

    /// The result of a logical instruction: into `a`, and CR0 if `rc`.
    fn result(&mut self, a: u8, r: Value, rc: bool) {
        self.set_reg(a, r);
        if rc {
            self.set_cr0(r);
        }
    }

    fn set_ca(&mut self, carry: Value) {
        let xer = self.ld(OFF_XER);
        let xer = self.b.ins().band_imm_u(xer, i64::from(!XER_CA));
        let carry = self.b.ins().ishl_imm_u(carry, 29);
        let xer = self.b.ins().bor(xer, carry);
        self.st(OFF_XER, xer);
    }

    fn logic(&mut self, kind: Logic, x: Value, y: Value) -> Value {
        let i = self.b.ins();
        match kind {
            Logic::And => i.band(x, y),
            Logic::Or => i.bor(x, y),
            Logic::Xor => i.bxor(x, y),
            Logic::Andc => {
                let n = i.bnot(y);
                self.b.ins().band(x, n)
            }
            Logic::Orc => {
                let n = i.bnot(y);
                self.b.ins().bor(x, n)
            }
            Logic::Nand => {
                let r = i.band(x, y);
                self.b.ins().bnot(r)
            }
            Logic::Nor => {
                let r = i.bor(x, y);
                self.b.ins().bnot(r)
            }
            Logic::Eqv => {
                let r = i.bxor(x, y);
                self.b.ins().bnot(r)
            }
        }
    }

    fn ea(&mut self, ea: Ea) -> Value {
        let offset = self.src(ea.offset);
        match ea.base {
            Some(r) => {
                let base = self.reg(r);
                self.b.ins().iadd(base, offset)
            }
            None => offset,
        }
    }

    /// The `size` bytes at `ea`, if they are plain memory by the map at
    /// `map` in the context (and `ea` a multiple of `size`, so in one
    /// page): where they are, with the emitter in the block for that;
    /// the block for when they are not; and the block both end in, made
    /// with `results`.
    fn plain(&mut self, ea: Value, size: u8, map: i32, results: &[Type]) -> (Value, ir::Block, ir::Block) {
        // The slow path stores the registers written (`spill`): past a
        // few, they are stored here once instead of there each time.
        if self.held.values().filter(|h| h.1).count() > MOST_SPILLED {
            self.sync();
        }
        let (fast, slow, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        for t in results {
            self.b.append_block_param(join, *t);
        }
        // And the count on entry, which the slow path may move on
        // (`rebased`).
        self.b.append_block_param(join, I64);
        self.b.set_cold_block(slow);
        let table = self.b.ins().load(self.ptr, trusted(), self.ctx, map);
        let wide = self.b.ins().uextend(I64, ea);
        let page = self.b.ins().ushr_imm_u(wide, 12);
        let entry = self.b.ins().ishl_imm_u(page, 3);
        let entry = self.b.ins().iadd(table, entry);
        let delta = self.b.ins().load(I64, trusted(), entry, 0);
        let mut ok = delta;
        if size > 1 {
            // An entry or nothing: nothing for an address that is not a
            // multiple of the size.
            let low = self.b.ins().band_imm_u(ea, i64::from(size - 1));
            let zero = self.b.ins().iconst(I64, 0);
            ok = self.b.ins().select(low, zero, delta);
        }
        self.b.ins().brif(ok, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        let at = self.b.ins().iadd(wide, delta);
        if map == OFF_STORES {
            let one = self.k(1);
            self.b.ins().store(trusted(), one, self.ctx, OFF_STORED);
            // The page's dirty byte (`Plain::dirty`).
            let base = self.b.ins().load(I64, trusted(), self.ctx, OFF_DIRTY_BASE);
            let off = self.b.ins().isub(at, base);
            let page = self.b.ins().ushr_imm_u(off, 12);
            let flags = self.b.ins().load(I64, trusted(), self.ctx, OFF_DIRTY);
            let flag = self.b.ins().iadd(flags, page);
            let one = self.b.ins().iconst(I8, 1);
            self.b.ins().store(trusted(), one, flag, 0);
        }
        (at, slow, join)
    }

    /// The double a single in memory is in a register
    /// (`fp::single_to_double`): the host's conversion, but for a NaN
    /// or an infinity (it would quiet a signalling NaN). And the
    /// single the host converts that double to (`fpr_single`).
    fn widen(&mut self, w: Value) -> (Value, Value) {
        let (plain, odd, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.append_block_param(join, types::F64);
        self.b.append_block_param(join, types::F32);
        self.b.set_cold_block(odd);
        let exp = self.b.ins().band_imm_u(w, 0x7f80_0000);
        let top = self.b.ins().icmp_imm_u(IntCC::Equal, exp, 0x7f80_0000);
        self.b.ins().brif(top, odd, &[], plain, &[]);
        self.b.switch_to_block(plain);
        let f = self.b.ins().bitcast(types::F32, MemFlagsData::new(), w);
        let d = self.b.ins().fpromote(types::F64, f);
        self.b.ins().jump(join, &[d.into(), f.into()]);
        self.b.switch_to_block(odd);
        let s = self.s_widen;
        let v =
            call(self.b, self.ptr, s, h_single_to_double as extern "C" fn(u32) -> u64 as usize, &[w]).expect("a value");
        let d = self.b.ins().bitcast(types::F64, MemFlagsData::new(), v);
        let f = self.b.ins().fdemote(types::F32, d);
        self.b.ins().jump(join, &[d.into(), f.into()]);
        self.b.switch_to_block(join);
        (self.b.block_params(join)[0], self.b.block_params(join)[1])
    }

    /// The single a register's double `v` is stored as
    /// (`fp::double_to_single`), given the single `f` the host
    /// converts it to: that, where the conversion is exact (it
    /// converts back to the same double, or `known` to be a single's
    /// value it is a number), which is where the two agree.
    fn narrow(&mut self, v: Value, f: Value, known: bool) -> Value {
        let (odd, join) = (self.b.create_block(), self.b.create_block());
        self.b.append_block_param(join, I32);
        self.b.set_cold_block(odd);
        let w = self.b.ins().bitcast(I32, MemFlagsData::new(), f);
        let same = if known {
            self.b.ins().fcmp(FloatCC::Ordered, f, f)
        } else {
            let back = self.b.ins().fpromote(types::F64, f);
            self.b.ins().fcmp(FloatCC::Equal, back, v)
        };
        self.b.ins().brif(same, join, &[w.into()], odd, &[]);
        self.b.switch_to_block(odd);
        let s = self.s_narrow;
        let v = self.b.ins().bitcast(I64, MemFlagsData::new(), v);
        let w =
            call(self.b, self.ptr, s, h_double_to_single as extern "C" fn(u64) -> u32 as usize, &[v]).expect("a value");
        self.b.ins().jump(join, &[w.into()]);
        self.b.switch_to_block(join);
        self.b.block_params(join)[0]
    }

    /// Whether the FPSCR's rounding is to nearest (RN 0).
    fn rounds_to_nearest(&mut self) -> Value {
        if let Some(v) = self.nearest {
            return v;
        }
        let fpscr = self.b.ins().load(I32, trusted(), self.cpu, OFF_FPSCR);
        let directed = self.b.ins().band_imm_u(fpscr, i64::from(::ppc::fp::RN));
        let v = self.b.ins().icmp_imm_u(IntCC::Equal, directed, 0);
        self.nearest = Some(v);
        v
    }

    /// FPSCR[FPRF] is the class of the result `bits` (a register's
    /// double), of a single's instruction if `single`: left for
    /// `settle`.
    fn class_later(&mut self, bits: Value, single: bool) {
        self.b.ins().store(trusted(), bits, self.ctx, OFF_FPRF_BITS);
        let kind = self.k(if single { 2 } else { 1 });
        self.b.ins().store(trusted(), kind, self.ctx, OFF_FPRF_KIND);
        let none = self.k(0);
        self.b.ins().store(trusted(), none, self.ctx, OFF_FPRF_CMP);
    }

    /// A single's product of two registers' doubles, neither known to
    /// be a value a single holds: as `fp::mul` has it, the double
    /// product rounded to odd by its error (which a fused
    /// multiply-add gives exactly), then to a single.
    fn single_product(&mut self, x: Value, y: Value) -> Value {
        let p = self.b.ins().fmul(x, y);
        let minus = self.b.ins().fneg(p);
        let err = self.b.ins().fma(x, y, minus);
        let bits = self.b.ins().bitcast(I64, MemFlagsData::new(), p);
        let zero = self.b.ins().f64const(0.0);
        // Not exact, and even (`fp::to_odd`). That leaves an infinite
        // product and a zero one alone too, which nothing here does:
        // the step from either gives the same single (from the
        // greatest double, infinite; from the least, zero) or a NaN,
        // and a NaN is the call's.
        let inexact = self.b.ins().fcmp(FloatCC::OrderedNotEqual, err, zero);
        let low = self.b.ins().band_imm_u(bits, 1);
        let even = self.b.ins().icmp_imm_u(IntCC::Equal, low, 0);
        let adjust = self.b.ins().band(inexact, even);
        // To the neighbour on the exact product's side: the bits grow
        // away from zero.
        let (above, positive) =
            (self.b.ins().fcmp(FloatCC::GreaterThan, err, zero), self.b.ins().fcmp(FloatCC::GreaterThan, p, zero));
        let away = self.b.ins().icmp(IntCC::Equal, above, positive);
        let (more, less) = (self.b.ins().iadd_imm_s(bits, 1), self.b.ins().iadd_imm_s(bits, -1));
        let odd = self.b.ins().select(away, more, less);
        let bits = self.b.ins().select(adjust, odd, bits);
        let p = self.b.ins().bitcast(types::F64, MemFlagsData::new(), bits);
        self.b.ins().fdemote(types::F32, p)
    }

    /// An arithmetic instruction (`fadd` to `fnmsubs`): the host's own
    /// arithmetic where that is `ppc::fp`'s to the bit, the call
    /// otherwise. It is the same when the rounding is to nearest, the
    /// result is no NaN (so no operand was one and nothing was
    /// invalid: no flag), nothing is divided by zero, and, for a
    /// single's instruction, every operand is a value a single holds
    /// (the single's arithmetic then rounds the exact result once, as
    /// `fp`'s does). Then only the register and FPSCR[FPRF] change
    /// (the class of the result: `class_later`).
    fn fp_arith(&mut self, op: u16, w: u32) {
        use ::ppc::Op as I;
        let kind = I::ALL[usize::from(op)];
        let single = w >> 26 == 59;
        let (d, ra, rb, rc) = (w >> 21 & 31, w >> 16 & 31, w >> 11 & 31, w >> 6 & 31);
        if w & 1 != 0 {
            // The call writes the condition register (a field of it):
            // as it is, first.
            self.sync();
            let (cpu, ctx, s, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(op.into()), self.k(w));
            call(self.b, self.ptr, s, h_fp_arith as HFp as usize, &[cpu, ctx, a, b]);
            self.held.remove(&OFF_CR);
            self.forget(d);
            self.singles = self.singles & !(1 << d) | u32::from(single) << d;
            return;
        }
        let (fast, slow, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(slow);
        self.b.append_block_param(join, types::F64);
        if single {
            self.b.append_block_param(join, types::F32);
        }
        let mut ok = self.rounds_to_nearest();
        let operand = |e: &mut Self, r: u32, ok: &mut Value| {
            if !single {
                return e.fpr(r);
            }
            let f = e.fpr_single(r);
            if e.singles >> r & 1 == 0 {
                // A value a single holds: it converts back to the
                // same (a NaN does not, and is the call's anyway).
                let v = e.fpr(r);
                let back = e.b.ins().fpromote(types::F64, f);
                let same = e.b.ins().fcmp(FloatCC::Equal, back, v);
                *ok = e.b.ins().band(*ok, same);
            }
            f
        };
        let r = match kind {
            I::Fadd | I::Fadds | I::Fsub | I::Fsubs | I::Fdiv | I::Fdivs => {
                let (x, y) = (operand(self, ra, &mut ok), operand(self, rb, &mut ok));
                match kind {
                    I::Fadd | I::Fadds => self.b.ins().fadd(x, y),
                    I::Fsub | I::Fsubs => self.b.ins().fsub(x, y),
                    _ => {
                        let zero = if single { self.b.ins().f32const(0.0) } else { self.b.ins().f64const(0.0) };
                        let some = self.b.ins().fcmp(FloatCC::NotEqual, y, zero);
                        ok = self.b.ins().band(ok, some);
                        self.b.ins().fdiv(x, y)
                    }
                }
            }
            // A single's product of doubles not known to be
            // singles (an estimate's, often): of the doubles.
            I::Fmuls if self.singles >> ra & self.singles >> rc & 1 == 0 => {
                let (x, z) = (self.fpr(ra), self.fpr(rc));
                self.single_product(x, z)
            }
            I::Fmul | I::Fmuls => {
                let (x, z) = (operand(self, ra, &mut ok), operand(self, rc, &mut ok));
                self.b.ins().fmul(x, z)
            }
            _ => {
                let (x, z) = (operand(self, ra, &mut ok), operand(self, rc, &mut ok));
                let mut y = operand(self, rb, &mut ok);
                if matches!(kind, I::Fmsub | I::Fmsubs | I::Fnmsub | I::Fnmsubs) {
                    y = self.b.ins().fneg(y);
                }
                let r = self.b.ins().fma(x, z, y);
                if matches!(kind, I::Fnmadd | I::Fnmadds | I::Fnmsub | I::Fnmsubs) {
                    self.b.ins().fneg(r)
                } else {
                    r
                }
            }
        };
        let number = self.b.ins().fcmp(FloatCC::Ordered, r, r);
        let ok = self.b.ins().band(ok, number);
        self.b.ins().brif(ok, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        let wide = if single { self.b.ins().fpromote(types::F64, r) } else { r };
        self.b.ins().store(trusted(), wide, self.cpu, OFF_FPR + 8 * d as i32);
        self.class_later(wide, single);
        if single {
            self.b.ins().jump(join, &[wide.into(), r.into()]);
        } else {
            self.b.ins().jump(join, &[wide.into()]);
        }
        self.b.switch_to_block(slow);
        let (cpu, ctx, s, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(op.into()), self.k(w));
        call(self.b, self.ptr, s, h_fp_arith as HFp as usize, &[cpu, ctx, a, b]);
        self.called(d, single, join);
        self.singles = self.singles & !(1 << d) | u32::from(single) << d;
    }

    /// A call has written floating-point register `d`: to `join`,
    /// whose parameters are the register's double and, if `single`,
    /// its single, which the block then has the register as.
    fn called(&mut self, d: u32, single: bool, join: ir::Block) {
        let v = self.b.ins().load(types::F64, trusted(), self.cpu, OFF_FPR + 8 * d as i32);
        if single {
            let f = self.b.ins().fdemote(types::F32, v);
            self.b.ins().jump(join, &[v.into(), f.into()]);
        } else {
            self.b.ins().jump(join, &[v.into()]);
        }
        self.b.switch_to_block(join);
        let v = self.b.block_params(join)[0];
        self.hold(d, v);
        if single {
            let f = self.b.block_params(join)[1];
            self.narrowed.insert(v, f);
        }
    }

    /// With floating point unavailable (MSR[FP] clear) the instruction
    /// `w` is the interpreter's, which takes the exception, and the
    /// block is over; go on in a new block with it available.
    fn fp_available(&mut self, pc: u32, n: u64, w: u32) {
        if std::mem::replace(&mut self.fp_on, true) {
            return;
        }
        self.sync();
        let msr = self.ld(OFF_MSR);
        let fp = self.b.ins().band_imm_u(msr, i64::from(::ppc::cpu::MSR_FP));
        let (on, off) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(fp, on, &[], off, &[]);
        self.b.switch_to_block(off);
        self.counted(n);
        let (cpu, host, ctx, s, f) = (self.cpu, self.host, self.ctx, self.s_exec, self.h.exec);
        let (pcv, wv) = (self.k(pc), self.k(w));
        call(self.b, self.ptr, s, f, &[cpu, host, ctx, pcv, wv]);
        self.b.ins().return_(&[]);
        self.b.switch_to_block(on);
    }

    /// One instruction that is not a branch, the block's `n`th.
    fn op(&mut self, pc: u32, n: u64, w: u32, op: Op) {
        if matches!(
            op,
            Op::FpArith { .. }
                | Op::FpCompare { .. }
                | Op::FpToInt { .. }
                | Op::FpMove { .. }
                | Op::LoadFp { .. }
                | Op::StoreFp { .. }
                | Op::StoreFpWord { .. }
                | Op::FpOther { .. }
        ) {
            self.fp_available(pc, n, w);
        }
        match op {
            Op::FpArith { op, w } => self.fp_arith(op, w),
            Op::FpCompare { w, ordered } => {
                // Of two numbers: the condition register's field and
                // FPSCR[FPCC] (left for `settle`), no flag. With a NaN
                // the call, the condition register as it is first and
                // as the call leaves it after.
                let (field, ra, rb) = (w >> 23 & 7, w >> 16 & 31, w >> 11 & 31);
                let shift = 28 - 4 * field;
                let (x, y) = (self.fpr(ra), self.fpr(rb));
                let cr = self.ld(OFF_CR);
                let (fast, slow, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
                self.b.set_cold_block(slow);
                self.b.append_block_param(join, I32);
                let numbers = self.b.ins().fcmp(FloatCC::Ordered, x, y);
                self.b.ins().brif(numbers, fast, &[], slow, &[]);
                self.b.switch_to_block(fast);
                let (lt, gt) =
                    (self.b.ins().fcmp(FloatCC::LessThan, x, y), self.b.ins().fcmp(FloatCC::GreaterThan, x, y));
                let nibble = self.nibble(lt, gt);
                let later = self.b.ins().bor_imm_u(nibble, 0x10);
                self.b.ins().store(trusted(), later, self.ctx, OFF_FPRF_CMP);
                let rest = self.b.ins().band_imm_u(cr, i64::from(!(0xfu32 << shift)));
                let nibble = self.b.ins().ishl_imm_u(nibble, i64::from(shift));
                let with = self.b.ins().bor(rest, nibble);
                self.b.ins().jump(join, &[with.into()]);
                self.b.switch_to_block(slow);
                self.b.ins().store(trusted(), cr, self.cpu, OFF_CR);
                let (cpu, ctx, s, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(w), self.k(ordered.into()));
                call(self.b, self.ptr, s, h_fp_compare as HFp as usize, &[cpu, ctx, a, b]);
                let after = self.b.ins().load(I32, trusted(), self.cpu, OFF_CR);
                self.b.ins().jump(join, &[after.into()]);
                self.b.switch_to_block(join);
                let cr = self.b.block_params(join)[0];
                self.st(OFF_CR, cr);
            }
            Op::FpToInt { w, zero } if w & 1 == 0 => {
                // `fctiwz` of a number that is in a word's range once
                // cut off, or `fctiw` of one that is once rounded,
                // when rounding is to nearest: the host's conversion,
                // no flag. Else the call.
                let (d, rb) = (w >> 21 & 31, w >> 11 & 31);
                let (fast, slow, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
                self.b.set_cold_block(slow);
                self.b.append_block_param(join, types::F64);
                self.b.append_block_param(join, I64);
                let x = self.fpr(rb);
                let x = if zero { x } else { self.b.ins().nearest(x) };
                let (under, over) = (self.b.ins().f64const(-2_147_483_649.0), self.b.ins().f64const(2_147_483_648.0));
                let above = self.b.ins().fcmp(FloatCC::GreaterThan, x, under);
                let below = self.b.ins().fcmp(FloatCC::LessThan, x, over);
                let mut within = self.b.ins().band(above, below);
                if !zero {
                    let nearest = self.rounds_to_nearest();
                    within = self.b.ins().band(within, nearest);
                }
                self.b.ins().brif(within, fast, &[], slow, &[]);
                self.b.switch_to_block(fast);
                let int = self.b.ins().fcvt_to_sint_sat(I32, x);
                let int = self.b.ins().uextend(I64, int);
                // The upper half as `Cpu::fp_to_int` leaves it.
                let upper = self.b.ins().iconst(I64, 0xfff8_0000_0000_0000u64 as i64);
                let r = self.b.ins().bor(int, upper);
                self.b.ins().store(trusted(), r, self.cpu, OFF_FPR + 8 * d as i32);
                let as_double = self.b.ins().bitcast(types::F64, MemFlagsData::new(), r);
                self.b.ins().jump(join, &[as_double.into(), r.into()]);
                self.b.switch_to_block(slow);
                let (cpu, ctx, s, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(w), self.k(zero.into()));
                call(self.b, self.ptr, s, h_fp_to_int as HFp as usize, &[cpu, ctx, a, b]);
                let after = self.b.ins().load(types::F64, trusted(), self.cpu, OFF_FPR + 8 * d as i32);
                let r = self.b.ins().load(I64, trusted(), self.cpu, OFF_FPR + 8 * d as i32);
                self.b.ins().jump(join, &[after.into(), r.into()]);
                self.b.switch_to_block(join);
                // The word is what is wanted of it (`stfiwx`): its bits.
                let (v, bits) = (self.b.block_params(join)[0], self.b.block_params(join)[1]);
                self.hold(d, v);
                self.bits.insert(v, bits);
                self.singles &= !(1 << d);
            }
            Op::FpToInt { w, zero } => {
                self.sync();
                let (cpu, ctx, s, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(w), self.k(zero.into()));
                call(self.b, self.ptr, s, h_fp_to_int as HFp as usize, &[cpu, ctx, a, b]);
                // It writes the condition register (a field of it).
                self.held.remove(&OFF_CR);
                self.forget(w >> 21 & 31);
                self.singles &= !(1 << (w >> 21 & 31));
            }
            Op::FpMove { d, b, flip, sign } => {
                // A single with its sign changed is a single.
                self.singles = self.singles & !(1 << (d & 31)) | (self.singles >> (b & 31) & 1) << (d & 31);
                // Of the sign's bit alone, as the host's are (of a NaN
                // too).
                let mut v = self.fpr(b.into());
                if flip {
                    v = self.b.ins().fneg(v);
                }
                match sign {
                    Some(true) => {
                        v = self.b.ins().fabs(v);
                        v = self.b.ins().fneg(v);
                    }
                    Some(false) => v = self.b.ins().fabs(v),
                    None => {}
                }
                self.b.ins().store(trusted(), v, self.cpu, OFF_FPR + 8 * i32::from(d & 31));
                self.hold(d.into(), v);
            }
            Op::Mftb { d, upper } => {
                // The time is the count of instructions.
                self.counted(n);
                let (cpu, s, a) = (self.cpu, self.s_cpu2, self.k(upper.into()));
                let v = call(self.b, self.ptr, s, h_mftb as HCpu2 as usize, &[cpu, a]).expect("a value");
                self.set_reg(d, v);
            }
            Op::LoadFp { d, ea, double, update } => {
                let ea_v = self.ea(ea);
                // The double, for a single its single too, the status.
                let results: &[Type] = if double { &[types::F64, I32] } else { &[types::F64, types::F32, I32] };
                let (at, slow, join) = self.plain(ea_v, if double { 8 } else { 4 }, OFF_LOADS, results);
                let on = self.k(ON);
                if double {
                    let v = self.b.ins().load(I64, MemFlagsData::new(), at, 0);
                    let v = self.b.ins().bswap(v);
                    let v = self.b.ins().bitcast(types::F64, MemFlagsData::new(), v);
                    self.b.ins().jump(join, &[v.into(), on.into(), self.base.into()]);
                } else {
                    let w = self.b.ins().load(I32, MemFlagsData::new(), at, 0);
                    let w = self.b.ins().bswap(w);
                    let (v, f) = self.widen(w);
                    self.b.ins().jump(join, &[v.into(), f.into(), on.into(), self.base.into()]);
                }
                self.b.switch_to_block(slow);
                self.spill();
                self.counted(n);
                let (cpu, host, ctx, s, f) = (self.cpu, self.host, self.ctx, self.s_load_fp, self.h.load_fp);
                let (pcv, dv) = (self.k(pc), self.k(double.into()));
                let status = call(self.b, self.ptr, s, f, &[cpu, host, ctx, pcv, ea_v, dv]).expect("a status");
                self.over_if_ended(status);
                let v = self.b.ins().load(types::F64, trusted(), self.ctx, OFF_WIDE);
                let base = self.rebased(n);
                if double {
                    self.b.ins().jump(join, &[v.into(), status.into(), base.into()]);
                } else {
                    let f = self.b.ins().fdemote(types::F32, v);
                    self.b.ins().jump(join, &[v.into(), f.into(), status.into(), base.into()]);
                }
                self.b.switch_to_block(join);
                let got = self.b.block_params(join).to_vec();
                let (v, status) = (got[0], got[got.len() - 2]);
                self.base = got[got.len() - 1];
                self.b.ins().store(trusted(), v, self.cpu, OFF_FPR + 8 * i32::from(d & 31));
                self.hold(d.into(), v);
                if !double {
                    self.narrowed.insert(v, got[1]);
                }
                self.singles = self.singles & !(1 << (d & 31)) | u32::from(!double) << (d & 31);
                if let Some(base) = update {
                    self.set_reg(base, ea_v);
                }
                let since: Vec<i32> = update.iter().map(|base| OFF_GPR + 4 * i32::from(base & 31)).collect();
                self.over_unless_on(status, &since);
            }
            Op::StoreFp { s, ea, double, update } => {
                let ea_v = self.ea(ea);
                let v = self.fpr(s.into());
                let known = self.singles >> (s & 31) & 1 != 0;
                let (bits, f) = if double { (self.fpr_bits(s.into()), v) } else { (v, self.fpr_single(s.into())) };
                let (at, slow, join) = self.plain(ea_v, if double { 8 } else { 4 }, OFF_STORES, &[I32]);
                if double {
                    let be = self.b.ins().bswap(bits);
                    self.b.ins().store(MemFlagsData::new(), be, at, 0);
                } else {
                    let w = self.narrow(v, f, known);
                    let be = self.b.ins().bswap(w);
                    self.b.ins().store(MemFlagsData::new(), be, at, 0);
                }
                let on = self.k(ON);
                self.b.ins().jump(join, &[on.into(), self.base.into()]);
                self.b.switch_to_block(slow);
                self.spill();
                self.counted(n);
                let (cpu, host, ctx, sg, f) = (self.cpu, self.host, self.ctx, self.s_store_fp, self.h.store_fp);
                let (pcv, dv) = (self.k(pc), self.k(double.into()));
                let v = self.b.ins().bitcast(I64, MemFlagsData::new(), v);
                let status = call(self.b, self.ptr, sg, f, &[cpu, host, ctx, pcv, ea_v, dv, v]).expect("a status");
                let base = self.rebased(n);
                self.b.ins().jump(join, &[status.into(), base.into()]);
                self.b.switch_to_block(join);
                self.base = self.b.block_params(join)[1];
                let status = self.b.block_params(join)[0];
                if let Some(base) = update {
                    self.over_if_ended(status);
                    self.set_reg(base, ea_v);
                }
                let since: Vec<i32> = update.iter().map(|base| OFF_GPR + 4 * i32::from(base & 31)).collect();
                self.over_unless_on(status, &since);
            }
            Op::Add { d, a, not_a, b, carry, sets_ca, rc } => {
                let x = self.src(a);
                let x = if not_a { self.b.ins().bnot(x) } else { x };
                let y = self.src(b);
                let carry = match carry {
                    Carry::Zero => None,
                    Carry::One => Some(self.k(1)),
                    Carry::Ca => {
                        let xer = self.ld(OFF_XER);
                        let ca = self.b.ins().ushr_imm_u(xer, 29);
                        Some(self.b.ins().band_imm_u(ca, 1))
                    }
                };
                let r = if sets_ca {
                    let (x, y) = (self.b.ins().uextend(I64, x), self.b.ins().uextend(I64, y));
                    let mut sum = self.b.ins().iadd(x, y);
                    if let Some(c) = carry {
                        let c = self.b.ins().uextend(I64, c);
                        sum = self.b.ins().iadd(sum, c);
                    }
                    let out = self.b.ins().ushr_imm_u(sum, 32);
                    let out = self.b.ins().ireduce(I32, out);
                    self.set_ca(out);
                    self.b.ins().ireduce(I32, sum)
                } else {
                    let sum = self.b.ins().iadd(x, y);
                    match carry {
                        Some(c) => self.b.ins().iadd(sum, c),
                        None => sum,
                    }
                };
                self.result(d, r, rc);
            }
            Op::Mul { d, a, b, high, rc } => {
                let (x, y) = (self.reg(a), self.src(b));
                let r = match high {
                    None => self.b.ins().imul(x, y),
                    Some(true) => self.b.ins().smulhi(x, y),
                    Some(false) => self.b.ins().umulhi(x, y),
                };
                self.result(d, r, rc);
            }
            Op::Logic { kind, a, s, b, rc } => {
                let (x, y) = (self.reg(s), self.src(b));
                let r = self.logic(kind, x, y);
                self.result(a, r, rc);
            }
            Op::Extend { a, s, bits, rc } => {
                let x = self.reg(s);
                let narrow = self.b.ins().ireduce(if bits == 8 { I8 } else { types::I16 }, x);
                let r = self.b.ins().sextend(I32, narrow);
                self.result(a, r, rc);
            }
            Op::Cntlzw { a, s, rc } => {
                let x = self.reg(s);
                let r = self.b.ins().clz(x);
                self.result(a, r, rc);
            }
            Op::Shift { a, s, b, left, rc } => {
                let (x, count) = (self.reg(s), self.reg(b));
                let count = self.b.ins().band_imm_u(count, 0x3f);
                let shifted = if left { self.b.ins().ishl(x, count) } else { self.b.ins().ushr(x, count) };
                let over = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, count, 31);
                let zero = self.k(0);
                let r = self.b.ins().select(over, zero, shifted);
                self.result(a, r, rc);
            }
            Op::Sra { a, s, n, rc } => {
                let x = self.reg(s);
                // The value shifted, and the bits it lost.
                let (r, lost) = match n {
                    Src::Imm(n) => {
                        let r = self.b.ins().sshr_imm_u(x, i64::from(n & 31));
                        let lost = self.b.ins().band_imm_u(x, i64::from(!(0xffff_ffffu32 << (n & 31))));
                        (r, lost)
                    }
                    Src::Reg(b) => {
                        let count = self.reg(b);
                        let count = self.b.ins().band_imm_u(count, 0x3f);
                        let over = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, count, 31);
                        let most = self.k(31);
                        let by = self.b.ins().select(over, most, count);
                        let r = self.b.ins().sshr(x, by);
                        let ones = self.k(!0);
                        let kept = self.b.ins().ishl(ones, by);
                        let kept = self.b.ins().bnot(kept);
                        let some = self.b.ins().band(x, kept);
                        (r, self.b.ins().select(over, x, some))
                    }
                };
                // The carry: a negative value lost one bits.
                let negative = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, x, 0);
                let lost = self.b.ins().icmp_imm_u(IntCC::NotEqual, lost, 0);
                let carry = self.b.ins().band(negative, lost);
                let carry = self.bit(carry);
                self.set_ca(carry);
                self.result(a, r, rc);
            }
            Op::Rotate { a, s, n, mask, insert, rc } => {
                let x = self.reg(s);
                let turned = match n {
                    Src::Imm(n) => self.b.ins().rotl_imm_u(x, i64::from(n & 31)),
                    Src::Reg(b) => {
                        let count = self.reg(b);
                        let count = self.b.ins().band_imm_u(count, 31);
                        self.b.ins().rotl(x, count)
                    }
                };
                let mut r = self.b.ins().band_imm_u(turned, i64::from(mask));
                if insert {
                    let old = self.reg(a);
                    let old = self.b.ins().band_imm_u(old, i64::from(!mask));
                    r = self.b.ins().bor(r, old);
                }
                self.result(a, r, rc);
            }
            Op::Cmp { field, signed, a, b } => {
                let (x, y) = (self.reg(a), self.src(b));
                let (lt, gt) = if signed {
                    (IntCC::SignedLessThan, IntCC::SignedGreaterThan)
                } else {
                    (IntCC::UnsignedLessThan, IntCC::UnsignedGreaterThan)
                };
                let (lt, gt) = (self.b.ins().icmp(lt, x, y), self.b.ins().icmp(gt, x, y));
                let nibble = self.nibble(lt, gt);
                self.set_crf(field, nibble);
            }
            Op::CrLogic { kind, d, a, b } => {
                let cr = self.ld(OFF_CR);
                let x = self.b.ins().ushr_imm_u(cr, i64::from(31 - (a & 31)));
                let y = self.b.ins().ushr_imm_u(cr, i64::from(31 - (b & 31)));
                let r = self.logic(kind, x, y);
                let r = self.b.ins().band_imm_u(r, 1);
                let at = 31 - u32::from(d & 31);
                let r = self.b.ins().ishl_imm_u(r, i64::from(at));
                let cr = self.b.ins().band_imm_u(cr, i64::from(!(1u32 << at)));
                let cr = self.b.ins().bor(cr, r);
                self.st(OFF_CR, cr);
            }
            Op::Mcrf { d, s } => {
                let cr = self.ld(OFF_CR);
                let v = self.b.ins().ushr_imm_u(cr, i64::from(28 - 4 * u32::from(s & 7)));
                let v = self.b.ins().band_imm_u(v, 0xf);
                let shift = 28 - 4 * u32::from(d & 7);
                let v = self.b.ins().ishl_imm_u(v, i64::from(shift));
                let cr = self.b.ins().band_imm_u(cr, i64::from(!(0xfu32 << shift)));
                let cr = self.b.ins().bor(cr, v);
                self.st(OFF_CR, cr);
            }
            Op::Mfcr { d } => {
                let cr = self.ld(OFF_CR);
                self.set_reg(d, cr);
            }
            Op::Mtcrf { s, mask } => {
                let (cr, v) = (self.ld(OFF_CR), self.reg(s));
                let cr = self.b.ins().band_imm_u(cr, i64::from(!mask));
                let v = self.b.ins().band_imm_u(v, i64::from(mask));
                let cr = self.b.ins().bor(cr, v);
                self.st(OFF_CR, cr);
            }
            Op::Mfspr { d, lr } => {
                let v = self.ld(if lr { OFF_LR } else { OFF_CTR });
                self.set_reg(d, v);
            }
            Op::Mtspr { s, lr } => {
                let v = self.reg(s);
                self.st(if lr { OFF_LR } else { OFF_CTR }, v);
            }
            Op::Load { d, ea, size, signed, reversed, update } => {
                let ea_v = self.ea(ea);
                let (at, slow, join) = self.plain(ea_v, size, OFF_LOADS, &[I32, I32]);
                let v = match size {
                    1 => self.b.ins().uload8(I32, MemFlagsData::new(), at, 0),
                    2 => {
                        let half = self.b.ins().load(types::I16, MemFlagsData::new(), at, 0);
                        let half = self.b.ins().bswap(half);
                        self.b.ins().uextend(I32, half)
                    }
                    _ => {
                        let v = self.b.ins().load(I32, MemFlagsData::new(), at, 0);
                        self.b.ins().bswap(v)
                    }
                };
                let on = self.k(ON);
                self.b.ins().jump(join, &[v.into(), on.into(), self.base.into()]);
                self.b.switch_to_block(slow);
                self.spill();
                self.counted(n);
                let (cpu, host, ctx, s, f) = (self.cpu, self.host, self.ctx, self.s_load, self.h.load);
                let (pcv, sz) = (self.k(pc), self.k(size.into()));
                let got = call(self.b, self.ptr, s, f, &[cpu, host, ctx, pcv, ea_v, sz]).expect("a value");
                let status = self.b.ins().ushr_imm_u(got, 32);
                let status = self.b.ins().ireduce(I32, status);
                self.over_if_ended(status);
                let v = self.b.ins().ireduce(I32, got);
                let base = self.rebased(n);
                self.b.ins().jump(join, &[v.into(), status.into(), base.into()]);
                self.b.switch_to_block(join);
                self.base = self.b.block_params(join)[2];
                let (mut v, status) = (self.b.block_params(join)[0], self.b.block_params(join)[1]);
                if size == 2 && (signed || reversed) {
                    let mut half = self.b.ins().ireduce(types::I16, v);
                    if reversed {
                        half = self.b.ins().bswap(half);
                    }
                    v = if signed { self.b.ins().sextend(I32, half) } else { self.b.ins().uextend(I32, half) };
                } else if reversed {
                    v = self.b.ins().bswap(v);
                }
                self.set_reg(d, v);
                if let Some(base) = update {
                    self.set_reg(base, ea_v);
                }
                let since: Vec<i32> = update.iter().chain([&d]).map(|r| OFF_GPR + 4 * i32::from(r & 31)).collect();
                self.over_unless_on(status, &since);
            }
            Op::Store { s, ea, size, reversed, update } => {
                let v = self.reg(s);
                self.store(pc, n, v, ea, size, reversed, update);
            }
            Op::StoreFpWord { s, ea } => {
                let bits = self.fpr_bits(s.into());
                let v = self.b.ins().ireduce(I32, bits);
                self.store(pc, n, v, ea, 4, false, None);
            }
            Op::FpOther { op, w } => self.fp_other(op, w),
            Op::Nop => {}
            Op::Div { d, a, b, signed, rc } => {
                let (x, y) = (self.reg(a), self.reg(b));
                let (zero, one) = (self.k(0), self.k(1));
                let mut none = self.b.ins().icmp(IntCC::Equal, y, zero);
                let r = if signed {
                    let (least, minus) = (self.k(0x8000_0000), self.k(u32::MAX));
                    let least = self.b.ins().icmp(IntCC::Equal, x, least);
                    let minus = self.b.ins().icmp(IntCC::Equal, y, minus);
                    let over = self.b.ins().band(least, minus);
                    none = self.b.ins().bor(none, over);
                    let by = self.b.ins().select(none, one, y);
                    let q = self.b.ins().sdiv(x, by);
                    let sign = self.b.ins().sshr_imm_u(x, 31);
                    self.b.ins().select(none, sign, q)
                } else {
                    let by = self.b.ins().select(none, one, y);
                    let q = self.b.ins().udiv(x, by);
                    self.b.ins().select(none, zero, q)
                };
                self.result(d, r, rc);
            }
            Op::Mfdec { d } => {
                self.supervisor(pc, n, w);
                // The time is the count of instructions.
                self.counted(n);
                let (cpu, sg, none) = (self.cpu, self.s_cpu2, self.k(0));
                let v = call(self.b, self.ptr, sg, h_mfdec as HCpu2 as usize, &[cpu, none]).expect("a value");
                self.set_reg(d, v);
            }
            Op::MfKept { d, from } => {
                self.supervisor(pc, n, w);
                let v = self.b.ins().load(I32, trusted(), self.cpu, off_kept(from));
                self.set_reg(d, v);
            }
            Op::Mfxer { d } => {
                let v = self.ld(OFF_XER);
                self.set_reg(d, v);
            }
            Op::Mtxer { s } => {
                let v = self.reg(s);
                let v = self.b.ins().band_imm_u(v, i64::from(::ppc::cpu::XER_BITS));
                self.st(OFF_XER, v);
            }
            Op::MtKept { s, to } => {
                self.supervisor(pc, n, w);
                let v = self.reg(s);
                self.b.ins().store(trusted(), v, self.cpu, off_kept(to));
            }
            Op::Trap { to, a, b } => {
                let (x, y) = (self.reg(a), self.src(b));
                let mut traps = None;
                for (bit, cc) in [
                    (16, IntCC::SignedLessThan),
                    (8, IntCC::SignedGreaterThan),
                    (4, IntCC::Equal),
                    (2, IntCC::UnsignedLessThan),
                    (1, IntCC::UnsignedGreaterThan),
                ] {
                    if to & bit != 0 {
                        let is = self.b.ins().icmp(cc, x, y);
                        traps = Some(traps.map_or(is, |t| self.b.ins().bor(t, is)));
                    }
                }
                if let Some(traps) = traps {
                    self.sync();
                    self.interpreted_if(traps, pc, n, w);
                }
            }
            Op::Branch { .. } => unreachable!("a branch ends its block"),
        }
    }

    /// The instruction `w` is the supervisor's: with MSR[PR] the
    /// interpreter takes the exception, and the block is over.
    fn supervisor(&mut self, pc: u32, n: u64, w: u32) {
        if std::mem::replace(&mut self.supervisor, true) {
            return;
        }
        self.sync();
        let msr = self.ld(OFF_MSR);
        let user = self.b.ins().band_imm_u(msr, i64::from(::ppc::cpu::MSR_PR));
        self.interpreted_if(user, pc, n, w);
    }

    /// If `is`, the instruction `w` is the interpreter's and ends the
    /// block in an exception (the registers are stored already).
    fn interpreted_if(&mut self, is: Value, pc: u32, n: u64, w: u32) {
        let (on, off) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(off);
        self.b.ins().brif(is, off, &[], on, &[]);
        self.b.switch_to_block(off);
        self.counted(n);
        let (cpu, host, ctx, sg, f) = (self.cpu, self.host, self.ctx, self.s_exec, self.h.exec);
        let (pcv, wv) = (self.k(pc), self.k(w));
        call(self.b, self.ptr, sg, f, &[cpu, host, ctx, pcv, wv]);
        self.b.ins().return_(&[]);
        self.b.switch_to_block(on);
    }

    /// Store the low `size` bytes of `v` at `ea`, for the block's `n`th
    /// instruction, at `pc`.
    #[allow(clippy::too_many_arguments)]
    fn store(&mut self, pc: u32, n: u64, mut v: Value, ea: Ea, size: u8, reversed: bool, update: Option<u8>) {
        let ea_v = self.ea(ea);
        if reversed && size == 2 {
            let half = self.b.ins().ireduce(types::I16, v);
            let half = self.b.ins().bswap(half);
            v = self.b.ins().uextend(I32, half);
        } else if reversed {
            v = self.b.ins().bswap(v);
        }
        let (at, slow, join) = self.plain(ea_v, size, OFF_STORES, &[I32]);
        match size {
            1 => {
                self.b.ins().istore8(MemFlagsData::new(), v, at, 0);
            }
            2 => {
                let half = self.b.ins().ireduce(types::I16, v);
                let half = self.b.ins().bswap(half);
                self.b.ins().store(MemFlagsData::new(), half, at, 0);
            }
            _ => {
                let be = self.b.ins().bswap(v);
                self.b.ins().store(MemFlagsData::new(), be, at, 0);
            }
        }
        let on = self.k(ON);
        self.b.ins().jump(join, &[on.into(), self.base.into()]);
        self.b.switch_to_block(slow);
        self.spill();
        self.counted(n);
        let (cpu, host, ctx, sg, f) = (self.cpu, self.host, self.ctx, self.s_store, self.h.store);
        let (pcv, sz) = (self.k(pc), self.k(size.into()));
        let status = call(self.b, self.ptr, sg, f, &[cpu, host, ctx, pcv, ea_v, sz, v]).expect("a status");
        let base = self.rebased(n);
        self.b.ins().jump(join, &[status.into(), base.into()]);
        self.b.switch_to_block(join);
        self.base = self.b.block_params(join)[1];
        let status = self.b.block_params(join)[0];
        if let Some(base) = update {
            self.over_if_ended(status);
            self.set_reg(base, ea_v);
        }
        let since: Vec<i32> = update.iter().map(|base| OFF_GPR + 4 * i32::from(base & 31)).collect();
        self.over_unless_on(status, &since);
    }

    /// `fres`, `frsqrte`, `frsp`, `fsel` or `mcrfs` (`Cpu::fp_other`):
    /// a call, but `frsp` where the host's rounding is `fp`'s (to
    /// nearest, of a number: no flag), which then writes the register
    /// and FPSCR[FPRF] as an arithmetic instruction does.
    fn fp_other(&mut self, op: u16, w: u32) {
        let (d, rb) = (w >> 21 & 31, w >> 11 & 31);
        let round = ::ppc::Op::ALL[usize::from(op)] == ::ppc::Op::Frsp;
        if round && w & 1 == 0 {
            let (fast, slow, join) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
            self.b.set_cold_block(slow);
            self.b.append_block_param(join, types::F64);
            self.b.append_block_param(join, types::F32);
            let nearest = self.rounds_to_nearest();
            let r = self.fpr_single(rb);
            let number = self.b.ins().fcmp(FloatCC::Ordered, r, r);
            let ok = self.b.ins().band(nearest, number);
            self.b.ins().brif(ok, fast, &[], slow, &[]);
            self.b.switch_to_block(fast);
            let wide = self.b.ins().fpromote(types::F64, r);
            self.b.ins().store(trusted(), wide, self.cpu, OFF_FPR + 8 * d as i32);
            self.class_later(wide, true);
            self.b.ins().jump(join, &[wide.into(), r.into()]);
            self.b.switch_to_block(slow);
            let (cpu, ctx, sg, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(op.into()), self.k(w));
            call(self.b, self.ptr, sg, h_fp_other as HFp as usize, &[cpu, ctx, a, b]);
            self.called(d, true, join);
        } else {
            // The call may write the condition register: as it is, first.
            self.sync();
            let (cpu, ctx, sg, a, b) = (self.cpu, self.ctx, self.s_fp, self.k(op.into()), self.k(w));
            call(self.b, self.ptr, sg, h_fp_other as HFp as usize, &[cpu, ctx, a, b]);
            self.held.remove(&OFF_CR);
            // Its register (`mcrfs` has none: what is forgotten
            // there is read again).
            self.forget(d);
        }
        // `frsp` leaves a single (or a NaN); of the others' results
        // nothing is known (`mcrfs` has no register here).
        self.singles = self.singles & !(1 << d) | u32::from(round) << d;
    }

    /// A branch, the block's `n`th instruction: the block's `last`, or
    /// one on a condition after which the block goes on if it is not
    /// taken.
    #[allow(clippy::too_many_arguments)]
    fn branch(
        &mut self,
        pc: u32,
        n: u64,
        ctr: Option<bool>,
        cr: Option<(u8, bool)>,
        to: Target,
        link: bool,
        last: bool,
    ) {
        let next = pc.wrapping_add(4);
        let mut taken: Option<Value> = None;
        if let Some(wants_zero) = ctr {
            let v = self.ld(OFF_CTR);
            let v = self.b.ins().iadd_imm_s(v, -1);
            self.st(OFF_CTR, v);
            let cc = if wants_zero { IntCC::Equal } else { IntCC::NotEqual };
            taken = Some(self.b.ins().icmp_imm_u(cc, v, 0));
        }
        if let Some((bit, set)) = cr {
            let v = self.ld(OFF_CR);
            let v = self.b.ins().band_imm_u(v, i64::from(1u32 << (31 - u32::from(bit & 31))));
            let ok = self.b.ins().icmp_imm_u(if set { IntCC::NotEqual } else { IntCC::Equal }, v, 0);
            taken = Some(match taken {
                Some(t) => self.b.ins().band(t, ok),
                None => ok,
            });
        }
        // The target is read before the link is written (`blrl`).
        let target = match to {
            Target::Addr(a) => self.k(a),
            Target::Lr => {
                let v = self.ld(OFF_LR);
                self.b.ins().band_imm_u(v, i64::from(!3u32))
            }
            Target::Ctr => {
                let v = self.ld(OFF_CTR);
                self.b.ins().band_imm_u(v, i64::from(!3u32))
            }
        };
        if link {
            let v = self.k(next);
            self.st(OFF_LR, v);
        }
        self.sync();
        match taken {
            Some(t) if !last => {
                let (out, on) = (self.b.create_block(), self.b.create_block());
                self.b.ins().brif(t, out, &[], on, &[]);
                self.b.switch_to_block(out);
                self.go(target, to, link, pc, n);
                self.b.switch_to_block(on);
            }
            Some(t) => {
                let (out, on) = (self.b.create_block(), self.b.create_block());
                self.b.ins().brif(t, out, &[], on, &[]);
                self.b.switch_to_block(out);
                self.go(target, to, link, pc, n);
                self.b.switch_to_block(on);
                let next = self.k(next);
                self.leave(next, pc, n, Chain::Free);
            }
            None => self.go(target, to, link, pc, n),
        }
    }

    /// Whether a branch `to` is to the block's own start, to go round
    /// in the block.
    fn goes_back(&self, to: Target, link: bool) -> bool {
        matches!((self.again, to), (Some((start, ..)), Target::Addr(a)) if a == start && !link)
    }

    /// The branch at `pc`, the block's `n`th instruction, is taken to
    /// `target`: leave for it, or if it is the block's start go round
    /// again when the dispatcher lets a loop (`Ctx::loops`) and the
    /// whole block fits again (`Ctx::limit`).
    fn go(&mut self, target: Value, to: Target, link: bool, pc: u32, n: u64) {
        let chain = match to {
            Target::Addr(a) => Chain::To(a),
            _ => Chain::Dynamic,
        };
        let Some((start, head, len)) = self.again.filter(|_| self.goes_back(to, link)) else {
            return self.leave(target, pc, n, chain);
        };
        let now = self.b.ins().iadd_imm_s(self.base, n as i64);
        let loops = self.b.ins().load(I64, trusted(), self.ctx, OFF_LOOPS);
        let limit = self.b.ins().load(I64, trusted(), self.ctx, OFF_LIMIT);
        let may = self.b.ins().icmp(IntCC::UnsignedLessThan, now, loops);
        let end = self.b.ins().iadd_imm_s(now, len as i64);
        let fits = self.b.ins().icmp(IntCC::UnsignedLessThanOrEqual, end, limit);
        let both = self.b.ins().band(may, fits);
        let (round, out) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(both, round, &[], out, &[]);
        self.b.switch_to_block(round);
        let start = self.k(start);
        self.b.ins().store(trusted(), start, self.ctx, OFF_BACK);
        self.b.ins().jump(head, &[now.into()]);
        self.b.switch_to_block(out);
        self.leave(target, pc, n, chain);
    }
}

#[cfg(test)]
#[path = "ppc_tests.rs"]
mod tests;
