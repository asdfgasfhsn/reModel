//! What the copro JITs share (docs/jit.md, "Copro JITs"): the Cranelift
//! module, its settings, the counters, and the IR helpers both lowerings
//! use. The chips' own lowerings are `mb86234` and `mb86235`.

use crate::pool::{Compiled, Compiler, Job, Ticket, Urgency};
use cranelift_codegen::ir::{types, AbiParam, InstBuilder, MemFlagsData, SigRef, Signature, Type, Value};
use cranelift_frontend::FunctionBuilder;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Module};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const I8: Type = types::I8;
pub(crate) const I32: Type = types::I32;
pub(crate) const I64: Type = types::I64;
pub(crate) const F32: Type = types::F32;
pub(crate) const F64: Type = types::F64;

pub(crate) fn trusted() -> MemFlagsData {
    MemFlagsData::trusted()
}

/// A Cranelift JIT module for this machine, optimiser off unless
/// `optimise` (as the i960's: docs/jit.md, "Back end"). The blocks it
/// holds are compiled by the translation workers (`pool`) and copied in.
pub(crate) fn module(optimise: bool) -> Result<JITModule, String> {
    Ok(JITModule::new(JITBuilder::with_isa(
        crate::pool::isa(crate::pool::Opt::of(optimise, crate::pool::Opt::Quick))?,
        default_libcall_names(),
    )))
}

/// A module whose code is freed with it. JITs are dropped with their
/// machines (run-ahead's and the launcher's previews come and go), so each
/// gives its memory back.
pub(crate) struct OwnedModule(pub ManuallyDrop<JITModule>);

impl Drop for OwnedModule {
    fn drop(&mut self) {
        // SAFETY: the module's code is only reachable through the JITs
        // that own this (a copro's, or the PowerPC JITs that share it
        // through an `Arc`: this is dropped with the last of them).
        unsafe { ManuallyDrop::take(&mut self.0).free_memory() };
    }
}

// SAFETY: a JIT moves between threads with the geometrizer that owns it
// (its worker runs one frame at a time); it is never used from two.
unsafe impl Send for OwnedModule {}

/// What a copro JIT has done.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoproStats {
    /// Blocks translated, and their words.
    pub blocks: u64,
    pub words: u64,
    /// Of those, words left to the interpreter's step (in a block).
    pub fallbacks: u64,
    /// Host time translating (on the workers, and installing the code
    /// here), and the slowest block.
    pub time: Duration,
    pub slowest: Duration,
    /// Bytes of machine code.
    pub code_bytes: u64,
    /// Block runs, and words run on the interpreter outside any block (a
    /// start the JIT couldn't take: mid-repeat, a delay slot, the budget).
    pub runs: u64,
    pub interpreted: u64,
    /// Words run in blocks, and of those, words run on the interpreter's
    /// step from inside one (the ADSP-21062's: its words not lowered yet).
    pub block_words: u64,
    pub helper_words: u64,
    /// Finished translations thrown away (the chip had another program
    /// by then).
    pub discarded: u64,
}

impl CoproStats {
    pub fn add(&mut self, o: &CoproStats) {
        self.blocks += o.blocks;
        self.words += o.words;
        self.fallbacks += o.fallbacks;
        self.time += o.time;
        self.slowest = self.slowest.max(o.slowest);
        self.code_bytes += o.code_bytes;
        self.runs += o.runs;
        self.interpreted += o.interpreted;
        self.block_words += o.block_words;
        self.helper_words += o.helper_words;
        self.discarded += o.discarded;
    }
}

/// A signature for a helper: `params` in, an I32 out if `ret`.
pub(crate) fn sig(b: &mut FunctionBuilder, params: &[Type], ret: Option<Type>) -> SigRef {
    let mut s = Signature::new(b.func.signature.call_conv);
    s.params.extend(params.iter().map(|&t| AbiParam::new(t)));
    if let Some(r) = ret {
        s.returns.push(AbiParam::new(r));
    }
    b.import_signature(s)
}

/// Call helper `f` (an `extern "C"` function's address) through `sig`.
pub(crate) fn call(b: &mut FunctionBuilder, ptr: Type, sig: SigRef, f: usize, args: &[Value]) -> Option<Value> {
    let callee = b.ins().iconst(ptr, f as i64);
    let call = b.ins().call_indirect(sig, callee, args);
    b.inst_results(call).first().copied()
}

/// A copro JIT's side of the translation workers (`pool`): the blocks
/// queued, their results coming back, and the run of words the
/// interpreter is going through while one isn't ready.
pub(crate) struct Background {
    /// On the workers; off: translated at once, here (tests).
    pub on: bool,
    /// Cranelift's optimiser on (`pool::isa`).
    pub optimise: bool,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    alive: Arc<AtomicBool>,
    /// Blocks queued: start, and the program's key, the word after the
    /// block's last, and (queued ahead of time, not yet promoted) the job.
    pending: HashMap<u32, (u64, u32, Option<Ticket>)>,
    /// Finished, by start, not yet installed: each goes in when the chip
    /// reaches it (so a boot's hot-block list doesn't all go in at once).
    received: HashMap<u32, Done>,
    /// Some have come since `finished_of` last looked.
    fresh: bool,
    /// A queued block being interpreted (after its start, before its
    /// end): those words aren't block starts and aren't queued.
    pub through: (u32, u32),
}

/// A finished translation: for the program with `key`, the block from
/// `start` to `end`.
pub(crate) struct Done {
    pub key: u64,
    pub start: u32,
    pub end: u32,
    pub code: Result<Compiled, String>,
}

impl Background {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Background {
            on: true,
            optimise: false,
            tx,
            rx,
            alive: Arc::new(AtomicBool::new(true)),
            pending: HashMap::new(),
            received: HashMap::new(),
            fresh: false,
            through: (0, 0),
        }
    }

    /// True if `pc` is inside the queued block being interpreted.
    #[inline]
    pub fn inside(&self, pc: u32) -> bool {
        self.through.0 < pc && pc < self.through.1
    }

    /// Queue the block at `start` (to `end`) of program `key`, its IR
    /// emitted by `build` (a function of three pointers, returning `ret`).
    #[allow(clippy::too_many_arguments)]
    pub fn queue(
        &mut self,
        key: u64,
        start: u32,
        end: u32,
        urgency: Urgency,
        ret: Option<Type>,
        build: impl FnOnce(&mut FunctionBuilder, Type) + Send + 'static,
    ) {
        let (tx, alive, optimise) = (self.tx.clone(), self.alive.clone(), self.optimise);
        let job: Job = Box::new(move |c: &mut Compiler| {
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            let code = catch_unwind(AssertUnwindSafe(|| {
                c.compile(crate::pool::Opt::of(optimise, crate::pool::Opt::Quick), 3, ret, build)
            }))
            .unwrap_or_else(|_| Err("the translation panicked".into()));
            let _ = tx.send(Done { key, start, end, code });
        });
        let ticket = crate::pool::submit(self.on, urgency, job).filter(|_| urgency == Urgency::Later);
        // A result here for an earlier job at this start (another
        // program's, or, the PowerPC's, other instructions' or the other
        // tier's) is stale now: what is taken for `start` is this job's.
        self.received.remove(&start);
        self.pending.insert(start, (key, end, ticket));
    }

    /// Where the block queued at `start` ends, if one is; and if it was
    /// queued ahead of time, it moves to the front of the line (the chip
    /// is there).
    pub fn reached(&mut self, start: u32) -> Option<u32> {
        let p = self.pending.get_mut(&start)?;
        if let Some(t) = p.2.take() {
            crate::pool::promote(&t);
        }
        Some(p.1)
    }

    /// Translations finished: `want`'s, if it is (`wait`: every one
    /// queued, waiting for them).
    pub fn finished(&mut self, wait: bool, want: u32) -> Vec<Done> {
        while let Ok(d) = self.rx.try_recv() {
            // A result for a start queued again since, for another program
            // (after a `clear`), is stale: workers finish in any order, so
            // it can arrive after the current one, which it mustn't
            // replace (`wait` would then wait for a result already taken).
            if self.pending.get(&d.start).is_some_and(|p| p.0 != d.key) {
                continue;
            }
            self.received.insert(d.start, d);
            self.fresh = true;
        }
        let mut v = Vec::new();
        if wait {
            v.extend(self.received.drain().map(|(_, d)| d));
            for d in &v {
                self.settled(d);
            }
            while !self.pending.is_empty() {
                let Ok(d) = self.rx.recv() else { break };
                self.settled(&d);
                v.push(d);
            }
            return v;
        }
        v.extend(self.received.remove(&want));
        for d in &v {
            self.settled(d);
        }
        v
    }

    /// Translations finished of the starts `of` picks, without waiting
    /// (looked for only when more have come since the last look).
    pub fn finished_of(&mut self, of: impl Fn(u32) -> bool) -> Vec<Done> {
        self.finished(false, u32::MAX);
        if !std::mem::take(&mut self.fresh) {
            return Vec::new();
        }
        let starts: Vec<u32> = self.received.keys().copied().filter(|&s| of(s)).collect();
        let v: Vec<Done> = starts.iter().filter_map(|s| self.received.remove(s)).collect();
        for d in &v {
            self.settled(d);
        }
        v
    }

    /// Up to `most` translations finished, of the starts `of` picks
    /// (without waiting), to put in beside one wanted now.
    pub fn finished_some(&mut self, most: usize, of: impl Fn(u32) -> bool) -> Vec<Done> {
        let starts: Vec<u32> = self.received.keys().copied().filter(|&s| of(s)).take(most).collect();
        let v: Vec<Done> = starts.iter().filter_map(|s| self.received.remove(s)).collect();
        for d in &v {
            self.settled(d);
        }
        v
    }

    /// `d` is no longer pending (unless a newer job for its start is).
    fn settled(&mut self, d: &Done) {
        if self.pending.get(&d.start).is_some_and(|p| p.0 == d.key) {
            self.pending.remove(&d.start);
        }
    }

    /// Forget what is queued (the chip has another program): its results
    /// are told apart by their key.
    pub fn clear(&mut self) {
        self.pending.clear();
        self.received.clear();
        self.through = (0, 0);
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

/// Put `done`'s code in `module` and make it executable: the entry points
/// and code sizes, in order, `None` for any that failed.
pub(crate) fn install(module: &mut JITModule, sig: &Signature, done: &[&Compiled]) -> Vec<Option<(*const u8, usize)>> {
    let ids: Vec<_> = done.iter().map(|c| c.define(module, sig)).collect();
    if module.finalize_definitions().is_err() {
        return vec![None; done.len()];
    }
    ids.iter().zip(done).map(|(id, c)| id.map(|id| (module.get_finalized_function(id), c.bytes.len()))).collect()
}

/// A block's signature in `module`: three pointers in, `ret` out.
pub(crate) fn block_signature(module: &JITModule, ret: Option<Type>) -> Signature {
    let ptr = module.target_config().pointer_type();
    let mut s = module.make_signature();
    s.params.extend([AbiParam::new(ptr), AbiParam::new(ptr), AbiParam::new(ptr)]);
    s.returns.extend(ret.map(AbiParam::new));
    s
}
