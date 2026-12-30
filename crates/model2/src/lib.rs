//! Sega Model 2 board model, driving the reference i960 interpreter.
//!
//! This is the "slow path": it runs the original program code so its
//! behaviour can be observed (which code runs, what hardware it touches)
//! and later used as the oracle for the recompiled build.

pub mod audio;
pub mod bus;
pub mod capture;
pub mod catalogue;
#[cfg(not(target_arch = "wasm32"))]
mod copro_jit;
#[cfg(not(target_arch = "wasm32"))]
pub mod dirpack;
pub mod drive;
pub mod eeprom;
pub mod enhance;
pub mod geo;
pub mod geo_native;
pub mod geo_native_2c;
pub mod gun;
pub mod idle;
pub mod idmap;
pub mod input;
#[cfg(not(target_arch = "wasm32"))]
pub mod jit_warm;
pub mod layered;
pub mod light;
pub mod link;
pub mod look;
pub mod pacing;
pub mod pack;
pub mod packlog;
pub mod panels;
pub mod photo;
pub mod protection;
pub mod raster;
pub mod readmap;
pub mod recording;
pub mod regions;
pub mod sharc;
pub mod sky;
pub mod smooth;
pub mod tgp2a;
pub mod tgp2a_hle;
pub mod video;

pub mod recomp;
pub mod runahead;
pub mod texwatch;
pub mod timing;
pub mod wheel_board;

pub use bus::Model2Bus;
use i960::cpu::{Cpu, Stop};
/// The i960 JIT (native builds; docs/jit.md), for the front ends' settings.
#[cfg(not(target_arch = "wasm32"))]
pub use jit;
use romset::RomSet;
use std::collections::BTreeSet;

/// Average cycles per instruction, for timing timers and vblank against
/// instruction count. The i960KB averages a little under this on game code.
pub const CYCLES_PER_INSN: u64 = i960::cost::Costs::FLAT.flat as u64;
pub(crate) const TGP_WORDS_PER_INSN: u64 = 2;

/// A recompiled i960 block: runs from its start address until it
/// transfers control, ends a frame or uses up `Model2Bus::budget`.
pub type Block = fn(&mut Cpu, &mut Model2Bus) -> Result<(), Stop>;

/// A machine on its way from the thread that built it (and loaded its state)
/// to the one that will run it.
pub struct Built(Box<Machine>);

// SAFETY: the invariant above `Machine`. `Built::new` takes a whole machine
// with no JIT, and nothing but the machine itself can reach its `Rc`s or
// the pointers into its own memory; a remote geometrizer is set by the web
// player alone, which has no threads to send this to.
#[allow(unsafe_code)]
unsafe impl Send for Built {}

impl Built {
    /// `None` if `machine` has a JIT: enable that where it runs.
    pub fn new(machine: Machine) -> Option<Built> {
        #[cfg(not(target_arch = "wasm32"))]
        if machine.jit.is_some() {
            return None;
        }
        Some(Built(Box::new(machine)))
    }

    pub fn take(self) -> Machine {
        *self.0
    }
}

// SAFETY (photo.rs, `unsafe impl Send for Shadow`): a `Machine` is moved to
// another thread there as a whole, which is sound only while the one thing
// in it that is not `Send` is the i960's decoded-instruction cache (`Rc`s
// inside `cpu`), none of it shared with another machine. Adding a field
// that holds shared non-`Send` state (an `Rc`, a handle another machine
// also has) breaks that. The compile-time guard in `tests`
// (`machine_fields_are_send_but_the_cpu`) stops compiling on a new field
// until it is looked at.
pub struct Machine {
    pub cpu: Cpu,
    pub bus: Model2Bus,
    /// Video frames completed (a copy of `bus.frames`).
    pub frames: u64,
    /// `program_hash` of the ROM set (save states carry it).
    program_hash: u64,
    /// The set id the machine was built from: a variant's own (save files
    /// carry it, so a state is never loaded into another variant).
    game_id: &'static str,
    /// Recompiled blocks by address / 4 over the program ROM, if this build
    /// has recompiled code for the game's ROM.
    native: Option<Vec<Option<Block>>>,
    /// The i960 JIT, when it is on (`enable_jit`, docs/jit.md): it takes
    /// the place of recompiled code.
    #[cfg(not(target_arch = "wasm32"))]
    jit: Option<Box<jit::Jit<Model2Bus>>>,
    /// The JITs' hot-block list, if they keep one (docs/jit.md, "Hot-block
    /// list").
    #[cfg(not(target_arch = "wasm32"))]
    jit_list: Option<std::sync::Arc<jit::HotList>>,
    /// Every instruction address executed.
    pub coverage: Coverage,
    /// Targets of indirect branches/calls actually taken, by source.
    pub indirect: BTreeSet<(u32, u32)>,
    /// Execution counts per IP over the most recent frame (hot-spot view).
    frame_profile: Profile,
    /// States loaded into it so far: a copy from it must start afresh
    /// after one (`runahead`).
    loads: u64,
    /// The game's idle loops and their skipping (`idle`).
    idle: idle::IdleSkip,
    /// The opt-in cost model (`timing`); None in normal running.
    timing: Option<Box<timing::Timing>>,
}

impl Machine {
    pub fn new(roms: &RomSet) -> Self {
        let mut bus = Model2Bus::new(roms);
        bus.sky_spec = roms.game.sky;
        let mut cpu = Cpu::new();
        cpu.set_costs(bus::costs_of(roms.game.board));
        cpu.set = roms.game.id;
        cpu.enter_faults = romset::games::fault_handler_shown(roms.game.id);
        cpu.reset(&mut bus);
        let program_hash = program_hash(roms);
        let native = recomp::i960_blocks(program_hash ^ cpu.costs().key()).map(|blocks| {
            let mut table = vec![None; (PROGRAM_END / 4) as usize];
            // Only word-aligned starts can be dispatched; a block at an
            // odd address (from a build before `remodel recomp` dropped
            // them) would otherwise take its word's slot.
            for (a, f) in blocks.into_iter().filter(|&(a, _)| a & 3 == 0) {
                table[(a / 4) as usize] = Some(f);
            }
            table
        });
        Machine {
            cpu,
            bus,
            frames: 0,
            program_hash,
            game_id: roms.game.id,
            native,
            #[cfg(not(target_arch = "wasm32"))]
            jit: None,
            #[cfg(not(target_arch = "wasm32"))]
            jit_list: None,
            coverage: Coverage::default(),
            indirect: BTreeSet::new(),
            frame_profile: Profile::default(),
            loads: 0,
            idle: idle::IdleSkip::new(roms.game),
            timing: timing::from_default(),
        }
        .timed()
    }

    /// The game's own sky panorama, from its ROM or work RAM, for wide views
    /// ([`video::View::with_sky`]); None for a game without one.
    pub fn sky(&self) -> Option<&'static sky::SkySource> {
        sky::SkySource::for_game(self.game_id, self.bus.sky_spec?, &|a, n| self.bus.peek(a, n))
    }

    /// [`Machine::sky`] for drawing the frame the bus holds now.
    pub fn sky_now(&self) -> Option<&'static sky::SkySource> {
        self.sky().inspect(|s| s.hold(self.bus.sky_ram(), self.bus.frames))
    }

    /// The cost model runs on the interpreter alone, every instruction
    /// stepped and the copro run with each.
    fn timed(mut self) -> Self {
        if self.timing.is_some() {
            self.cpu.set_costs(i960::cost::Costs::FLAT);
            self.bus.waits = None;
            self.bus.timed_interrupts = Some(0);
            self.disable_native();
            self.disable_native_sharc();
            self.idle.set(false);
            self.bus.run_copro_every_retire();
        }
        self
    }

    /// Whether `ip` is in one of the game's idle loops.
    fn idle_loop_at(&self, ip: u32) -> bool {
        self.idle.contains(ip)
    }

    pub fn step(&mut self) -> Result<(), Stop> {
        let r = self.step_behind();
        self.bus.sync_copro();
        r
    }

    /// [`Machine::step`], leaving the copro behind (`Model2Bus::sync_copro`)
    /// where it may run so: for loops that bring it up to date at their end.
    fn step_behind(&mut self) -> Result<(), Stop> {
        if let Some(mut t) = self.timing.take() {
            let r = t.step(self);
            self.timing = Some(t);
            return r;
        }
        // Interrupt entry happens inside `step`, so attribute bus accesses
        // to the instruction actually executed (approximate on IRQ entry).
        self.bus.cur_ip = self.cpu.ip;
        let (ip, flow) = self.cpu.step(&mut self.bus)?;
        self.coverage.insert(ip);
        self.frame_profile.count(ip);
        if matches!(flow, i960::Flow::IndirectJump | i960::Flow::IndirectCall | i960::Flow::IndirectLink) {
            self.indirect.insert((ip, self.cpu.ip));
        }

        let clocks = self.cpu.last_cost;
        if self.bus.retire_insn(&mut self.cpu, clocks) {
            self.frames = self.bus.frames;
            self.frame_profile.clear();
        }
        Ok(())
    }

    /// True if the i960 runs recompiled code (this build has it for the
    /// game's ROM and it hasn't been turned off) or JIT-translated code.
    pub fn is_native(&self) -> bool {
        self.native.is_some() || self.jit_on()
    }

    /// Run the interpreter only, even if recompiled code is available (and
    /// turn the JIT off).
    pub fn disable_native(&mut self) {
        self.native = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jit = None;
        }
    }

    /// True if the i960 runs on the JIT.
    pub fn jit_on(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.jit.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Run the i960 on the JIT (docs/jit.md): its code translated to the
    /// host's machine code as it runs, in place of any recompiled code.
    /// Fails where Cranelift has no back end for the host.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn enable_jit(&mut self, config: jit::Config) -> Result<(), String> {
        self.enable_jit_with(config, None)
    }

    /// [`Machine::enable_jit`], the JITs noting the blocks they translate
    /// in `list` and translating those it already has for this game's
    /// programs on the workers at once, before the game reaches them
    /// (docs/jit.md, "Hot-block list").
    #[cfg(not(target_arch = "wasm32"))]
    pub fn enable_jit_with(
        &mut self,
        config: jit::Config,
        list: Option<std::sync::Arc<jit::HotList>>,
    ) -> Result<(), String> {
        let config = jit::Config { costs: self.cpu.costs(), ..config };
        let mut j = jit::Jit::new(config)?;
        j.set_stops(self.idle.starts());
        self.bus.count_code_writes();
        if let Some(l) = &list {
            j.set_hot_list(l.clone(), self.program_hash, &self.bus);
        }
        self.native = None;
        self.jit = Some(Box::new(j));
        self.bus.set_copro_jit(&config, list.as_ref())?;
        self.jit_list = list;
        Ok(())
    }

    /// The JITs' hot-block list, if they keep one.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_list(&self) -> Option<&std::sync::Arc<jit::HotList>> {
        self.jit_list.as_ref()
    }

    /// The copro JITs' counters (docs/jit.md, "Copro JITs"), by chip, with
    /// the runs compared in a lockstep.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn copro_jit_stats(&self) -> Vec<(&'static str, jit::CoproStats, u64)> {
        self.bus.copro_jit_stats()
    }

    /// The JIT's settings, when it is on.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_config(&self) -> Option<jit::Config> {
        self.jit.as_ref().map(|j| j.config())
    }

    /// The JIT's counters, when it is on.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_stats(&self) -> Option<jit::Stats> {
        self.jit.as_ref().map(|j| j.stats())
    }

    /// What translated blocks leave to the interpreter, by mnemonic.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_fallbacks(&self) -> Vec<(&'static str, u64)> {
        self.jit.as_ref().map(|j| j.fallback_kinds()).unwrap_or_default()
    }

    /// Translate the whole program now, as the static recompiler cuts it
    /// (`insns` and its entry points, from `analyze`): a measurement of
    /// what translating everything ahead of time costs. Returns the number
    /// of blocks, or `None` with the JIT off.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_translate_program(
        &mut self,
        insns: &std::collections::BTreeMap<u32, i960::Insn>,
        entries: &BTreeSet<u32>,
    ) -> Option<usize> {
        let bus = &self.bus;
        self.jit.as_mut().map(|j| j.translate_program(insns, entries, bus))
    }

    /// Run the SHARCs (Model 2B) on their interpreter, even if the build has
    /// recompiled code for their programs.
    pub fn disable_native_sharc(&mut self) {
        if let Some(c) = self.bus.sharc.as_deref_mut() {
            c.interpret = true;
            c.attach();
        }
        self.bus.geo.set_sharc_interpret(true);
    }

    /// Run up to `max` instructions, stopping after the one that ends a
    /// frame. Returns how many ran. Identical in effect to calling `step`
    /// that many times, but runs recompiled code where there is some, and
    /// skips through the game's idle loops (`idle`).
    pub fn run_slice(&mut self, max: u64) -> Result<u64, Stop> {
        let (start, frames) = (self.cpu.icount, self.frames);
        let native = self.is_native() && self.timing.is_none();
        while self.cpu.icount - start < max && self.frames == frames {
            let left = max - (self.cpu.icount - start);
            if !self.idle_skip(left)? {
                if native {
                    self.dispatch(left)?;
                } else {
                    self.step_behind()?;
                }
            }
        }
        // Leave the copro where it would be had it run on every retire, for
        // whoever looks at the machine between slices.
        self.bus.sync_copro();
        Ok(self.cpu.icount - start)
    }

    /// Run one recompiled block (or, where none starts, one interpreted
    /// instruction). Returns how many instructions ran.
    pub fn run_block(&mut self) -> Result<u64, Stop> {
        let start = self.cpu.icount;
        self.dispatch_one(u64::MAX)?;
        self.bus.sync_copro();
        Ok(self.cpu.icount - start)
    }

    /// Run translated blocks one after another for as long as the JIT goes
    /// on by itself, as [`Machine::run_slice`] does between its looks at
    /// the idle loops (or one interpreted instruction). Returns how many
    /// instructions ran.
    pub fn run_chain(&mut self) -> Result<u64, Stop> {
        let start = self.cpu.icount;
        self.dispatch(u64::MAX)?;
        self.bus.sync_copro();
        Ok(self.cpu.icount - start)
    }

    /// Blocks from the CPU's IP on, up to `budget` instructions (the JIT's
    /// run on from one to the next where it can), or an instruction.
    fn dispatch(&mut self, budget: u64) -> Result<(), Stop> {
        self.run_blocks(budget, true)
    }

    /// One block from the CPU's IP, or an instruction.
    fn dispatch_one(&mut self, budget: u64) -> Result<(), Stop> {
        self.run_blocks(budget, false)
    }

    #[inline(always)]
    fn run_blocks(&mut self, budget: u64, chain: bool) -> Result<(), Stop> {
        self.bus.budget = budget;
        self.cpu.take_interrupts(&mut self.bus);
        let ip = self.cpu.ip;
        #[cfg(target_arch = "wasm32")]
        let _ = chain; // no JIT in the browser
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(j) = self.jit.as_deref_mut() {
            match j.run(&mut self.cpu, &mut self.bus, chain) {
                Some(r) => r?,
                None => self.interpret_one(ip)?,
            }
            self.frames = self.bus.frames;
            return Ok(());
        }
        let block = self.native.as_ref().and_then(|t| t.get((ip / 4) as usize).copied().flatten());
        match block {
            Some(block) if ip & 3 == 0 => block(&mut self.cpu, &mut self.bus)?,
            _ => self.interpret_one(ip)?,
        }
        self.frames = self.bus.frames;
        Ok(())
    }

    /// One interpreted instruction at `ip`, where no translated block starts.
    fn interpret_one(&mut self, ip: u32) -> Result<(), Stop> {
        self.bus.cur_ip = ip;
        let (ip, _) = self.cpu.step_insn(&mut self.bus)?;
        self.coverage.insert(ip);
        let clocks = self.cpu.last_cost;
        self.bus.retire_insn(&mut self.cpu, clocks);
        Ok(())
    }

    /// Run up to `max` instructions; returns the stop reason if any.
    pub fn run(&mut self, max: u64) -> Option<Stop> {
        for _ in 0..max {
            if let Err(stop) = self.step() {
                return Some(stop);
            }
        }
        None
    }

    /// The whole machine's state (see `remodel-state`): load it into a
    /// machine built from the same ROMs with [`Machine::load_state`].
    pub fn save_state(&mut self) -> Vec<u8> {
        self.save_state_into(Vec::new())
    }

    /// [`Machine::save_state`] written into `buf` (emptied first), whose
    /// capacity is kept: a state of tens of MB made often (photo mode's
    /// history) then costs a copy, not a fresh allocation grown by
    /// doubling and faulted in page by page.
    pub fn save_state_into(&mut self, mut buf: Vec<u8>) -> Vec<u8> {
        use state::State as _;
        self.bus.sync_copro();
        self.bus.geo.sync();
        buf.clear();
        let mut w = state::Writer { buf };
        w.buf.extend_from_slice(format!("REMODEL-STATE-{}\n", self.state_format()).as_bytes());
        self.program_hash.save(&mut w);
        self.save_cpu(&mut w);
        self.bus.save(&mut w);
        w.buf
    }

    /// The time so far, the instruction cache's lines and when the 2A TGP is
    /// done: what a lockstep compares beside the CPU.
    pub fn clocks(&self) -> (u64, &[u32], Option<u64>) {
        (self.bus.now, &self.cpu.tags, self.bus.waits.as_ref().map(|w| w.busy))
    }

    /// The layout this machine's states have (`REMODEL-STATE-<n>`).
    fn state_format(&self) -> u32 {
        if self.bus.drive.as_ref().is_some_and(|d| d.wheel().is_some()) {
            STATE_FORMAT_WHEEL
        } else {
            self.board_format()
        }
    }

    /// The same, without a steering board's commands: what such a game's
    /// states were before those were kept.
    fn board_format(&self) -> u32 {
        if self.timed_states() {
            STATE_FORMAT_2A
        } else {
            STATE_FORMAT
        }
    }

    /// Whether its states carry Model 2A's timing.
    fn timed_states(&self) -> bool {
        bus::costs_of(self.bus.board).flat == 0
    }

    /// The CPU's state and, where the format has them (the opt-in cost model
    /// runs without them), the lines its instruction cache holds.
    fn save_cpu(&self, w: &mut state::Writer) {
        use state::State as _;
        self.cpu.save(w);
        if self.timed_states() {
            self.cpu.tags.save(w);
        }
    }

    fn load_cpu(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        use state::State as _;
        self.cpu.load(r)?;
        if self.timed_states() {
            self.cpu.tags.load(r)?;
        }
        Ok(())
    }

    /// Restore a state from [`Machine::save_state`]. On error the machine
    /// may be partly loaded: build a new one, unless [`Machine::loads`] has
    /// not moved (the state was refused, and nothing loaded).
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        use state::State as _;
        let format = self.state_format();
        let (n, body) = split_header(data, STATE_PREFIX).ok_or("not a reModel save state")?;
        match n {
            n if n > format => return Err(too_new("machine state", None, n, format)),
            n if n == format || n == self.board_format() => {}
            _ if self.timed_states() => return Err(OLDER_TIMING.into()),
            n => return Err(format!("machine state format {n} is older than this build's {format}")),
        }
        let mut r = state::Reader::new(body);
        let mut hash = 0u64;
        hash.load(&mut r).map_err(|e| e.to_string())?;
        if hash != self.program_hash {
            return Err("save state is for a different ROM set".into());
        }
        self.loads += 1;
        self.load_cpu(&mut r).map_err(|e| e.to_string())?;
        self.expect_old_drive(n != format);
        let loaded = self.bus.load(&mut r);
        self.expect_old_drive(false);
        loaded.map_err(|e| e.to_string())?;
        if !r.done() {
            return Err("save state has trailing data".into());
        }
        self.frames = self.bus.frames;
        // (The view chosen is not in a state.)
        self.bus.view.forget();
        self.forget_ram_code();
        Ok(())
    }

    fn expect_old_drive(&mut self, old: bool) {
        if let Some(d) = &mut self.bus.drive {
            d.expect_old(old);
        }
    }

    /// Make this machine's state `src`'s, as `load_state(&src.save_state())`
    /// would, but by copying (see [`Model2Bus::copy_from`], whose `marks`
    /// this takes): run-ahead's fork of the real machine
    /// ([`runahead::RunAhead`]). Diagnostics (coverage, profiles) stay
    /// this machine's own. Both must be built from the same ROM set.
    pub fn copy_from(&mut self, src: &mut Machine, marks: &mut bus::CopyMarks) {
        assert_eq!(self.program_hash, src.program_hash, "copy between machines of different games");
        let mut w = state::Writer { buf: std::mem::take(&mut marks.cpu) };
        w.buf.clear();
        src.save_cpu(&mut w);
        self.load_cpu(&mut state::Reader::new(&w.buf)).expect("a CPU's own state loads");
        marks.cpu = w.buf;
        self.bus.copy_from(&mut src.bus, marks);
        self.frames = src.frames;
        self.forget_ram_code();
    }

    /// RAM was replaced without the bus seeing writes: code the JIT
    /// translated from it must be checked against it again (each block
    /// compares its words on its next entry; run-ahead copies every frame,
    /// so dropping them all would mean translating them every frame).
    fn forget_ram_code(&mut self) {
        self.bus.code_written_everywhere();
    }

    /// Run the way `src` runs: the interpreter or recompiled code, and the
    /// geometrizer's settings ([`geo::Geometrizer::configure_like`]).
    pub fn configure_like(&mut self, src: &mut Machine) {
        if !src.is_native() {
            self.disable_native();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(j), false) = (src.jit.as_deref(), self.jit_on()) {
            // Same settings; a JIT that worked there works here.
            let _ = self.enable_jit_with(j.config(), src.jit_list.clone());
        }
        self.set_idle_skip(src.idle_skip_on());
        if let (Some(c), Some(s)) = (self.bus.sharc.as_deref_mut(), src.bus.sharc.as_deref()) {
            if c.interpret != s.interpret {
                c.interpret = s.interpret;
                c.attach();
            }
        }
        self.bus.geo.configure_like(&mut src.bus.geo);
        self.bus.hide_trigger_flash = src.bus.hide_trigger_flash;
    }

    /// How many times a state has been loaded into it (even partly).
    pub fn loads(&self) -> u64 {
        self.loads
    }

    /// Hottest instruction addresses in the current frame window.
    pub fn hot_spots(&self, n: usize) -> Vec<(u32, u64)> {
        let mut v = self.frame_profile.counts();
        v.sort_by_key(|&(a, c)| (std::cmp::Reverse(c), a));
        v.truncate(n);
        v
    }
}

/// Save file header: `REMODEL-SAVE-<format>\n`, then (format 2 on) a
/// `made-by <app version>\n` line, informational, and (format 3 on) a
/// `game <set id>\n` line, the variant the state is of, which a load checks;
/// and (format 4 on, only when the player had cheats on) a
/// `cheats NAME,NAME\n` line, the poke table's names of the cheats on
/// (docs/play.md, "Cheats"); the rest is zlib-compressed.
const SAVE_PREFIX: &[u8] = b"REMODEL-SAVE-";

/// The save file layout this build writes and the newest it reads. An
/// integer bumped when the layout changes, not the app's version. Format 1
/// (no `made-by` line) and 2 (no `game` line) are still read; docs/usage.md,
/// "Save states". Format 4 is written only for a state made with a cheat on
/// (every other state is still written as format 3, byte for byte as
/// before, and older builds say they need a newer reModel for a marked one
/// instead of failing on its body).
pub const SAVE_FORMAT: u32 = 4;

/// The longest `cheats` header line read.
const CHEATS_LINE_MAX: usize = 400;

/// The inner machine state's layout (`REMODEL-STATE-<n>`), bumped when any
/// saved field is added, removed or reordered.
pub const STATE_FORMAT: u32 = 2;
/// Model 2A's, whose timing (docs/hw/i960-timing-design.md) is part of the
/// state: 3. The other boards still write and read 2.
pub const STATE_FORMAT_2A: u32 = 3;
/// A game's with a steering board (`stcc`, `indy500`), whose commands are
/// part of the state: 4. Its board's own number, the layout without them, is
/// still read ([`drive::Drive::expect_old`]).
pub const STATE_FORMAT_WHEEL: u32 = 4;

/// The refusal of a Model 2A state from before its timing changed.
pub const OLDER_TIMING: &str = "this save was made by an older reModel, before this game's timing was corrected, \
     and can't be loaded; start the game again and make a new save";

static APP_VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// The version string the front end was built as, recorded in the save
/// files it writes (for information; never read back into the machine).
pub fn set_app_version(v: &'static str) {
    let _ = APP_VERSION.set(v);
}

/// Split `<prefix><n>\n` off `data`: the format number and what follows.
fn split_header<'a>(data: &'a [u8], prefix: &[u8]) -> Option<(u32, &'a [u8])> {
    let rest = data.strip_prefix(prefix)?;
    let end = rest.iter().take(12).position(|&b| b == b'\n')?;
    let n = std::str::from_utf8(&rest[..end]).ok()?.parse::<u32>().ok().filter(|&n| n >= 1)?;
    Some((n, &rest[end + 1..]))
}

/// The error for a file of a format this build can't read.
fn too_new(what: &str, made_by: Option<&str>, format: u32, reads: u32) -> String {
    let by = made_by.map_or("a newer reModel".to_string(), |v| format!("reModel {v}"));
    format!("this {what} was made by {by} with format {format}; this build reads format {reads} (and older): update reModel")
}

/// The refusal of a save state from another set or version than the machine's.
fn another_version(saved: &str, this: &str) -> String {
    let same_title = romset::variants::title_of(saved) == romset::variants::title_of(this);
    format!(
        "this save state is from {}: it is for {}, this is {}; states only load into the version they were saved in",
        if same_title { "another version of the game" } else { "another game" },
        romset::variants::display_name(saved),
        romset::variants::display_name(this)
    )
}

/// A save file: the machine's state and, if given, the sound boards' (see
/// [`audio::Live`]), compressed (about 1 MB for topskatr).
pub fn save_session(machine: &mut Machine, live: Option<&audio::Live>) -> Vec<u8> {
    save_session_parts(machine, live.map(state::to_bytes))
}

/// [`save_session`] with the sound boards' state already saved (for boards
/// running on another thread).
pub fn save_session_parts(machine: &mut Machine, live: Option<Vec<u8>>) -> Vec<u8> {
    let m = machine.save_state();
    let mut raw = (m.len() as u64).to_le_bytes().to_vec();
    raw.extend(m);
    raw.extend(live.unwrap_or_default());
    let made_by = APP_VERSION.get().copied().unwrap_or("unknown").replace(['\n', '\r'], " ");
    let cheats: Vec<&str> = machine.bus.holds.iter().map(|h| h.name.as_str()).collect();
    let mut out = if cheats.is_empty() {
        format!("REMODEL-SAVE-3\nmade-by {made_by}\ngame {}\n", machine.game_id)
    } else {
        format!("REMODEL-SAVE-4\nmade-by {made_by}\ngame {}\ncheats {}\n", machine.game_id, cheats.join(","))
    }
    .into_bytes();
    out.extend(png::zlib::compress(&raw));
    out
}

/// What a save file's header says (`save_info`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveInfo {
    pub format: u32,
    /// The reModel that wrote it (format 2 on).
    pub made_by: Option<String>,
    /// The set (a variant's own id) it was saved from (format 3 on).
    pub game: Option<String>,
    /// This build can read its format (`load_session_parts` won't refuse it).
    pub loads: bool,
    /// The cheats on when it was saved, by the poke table's names (format
    /// 4 on; empty for a state made with none).
    pub cheats: Vec<String>,
}

/// Read a save file's header from its first bytes (a hundred or so are
/// enough), without decompressing it. None: not a reModel save file.
pub fn save_info(head: &[u8]) -> Option<SaveInfo> {
    let (format, body) = split_header(head, SAVE_PREFIX)?;
    let made_by = body.strip_prefix(b"made-by ").and_then(|b| {
        b.iter().take(80).position(|&c| c == b'\n').map(|e| String::from_utf8_lossy(&b[..e]).into_owned())
    });
    let game = made_by.as_ref().and_then(|m| {
        let rest = &body[b"made-by ".len() + m.len() + 1..];
        let line = rest.strip_prefix(b"game ")?;
        line.iter().take(40).position(|&c| c == b'\n').map(|e| String::from_utf8_lossy(&line[..e]).into_owned())
    });
    // The cheats line follows the game line (read from the head, which may
    // cut it short: then the cheats are not known).
    let cheats = (|| {
        let m = made_by.as_ref()?;
        let rest = &body[b"made-by ".len() + m.len() + 1..];
        let rest = rest.strip_prefix(b"game ")?;
        let rest = &rest[rest.iter().take(40).position(|&c| c == b'\n')? + 1..];
        let line = rest.strip_prefix(b"cheats ")?;
        let end = line.iter().take(CHEATS_LINE_MAX).position(|&c| c == b'\n')?;
        Some(String::from_utf8_lossy(&line[..end]).split(',').filter(|n| !n.is_empty()).map(str::to_string).collect())
    })()
    .unwrap_or_default();
    Some(SaveInfo { format, made_by, game, loads: format <= SAVE_FORMAT, cheats })
}

/// Load a file from [`save_session`]. Without `live`, any sound board state
/// in it is ignored; with `live` but none saved, the boards are left as
/// they are.
pub fn load_session(machine: &mut Machine, live: Option<&mut audio::Live>, data: &[u8]) -> Result<(), String> {
    let rest = load_session_parts(machine, data)?;
    match live {
        Some(l) if !rest.is_empty() => audio::load_state(l, &rest),
        _ => Ok(()),
    }
}

/// Load the machine from a [`save_session`] file; returns the sound
/// boards' state (empty if none was saved), for [`audio::load_state`].
pub fn load_session_parts(machine: &mut Machine, data: &[u8]) -> Result<Vec<u8>, String> {
    let (format, body) = split_header(data, SAVE_PREFIX).ok_or("not a reModel save file")?;
    let made_by = body.strip_prefix(b"made-by ").and_then(|b| {
        b.iter().take(80).position(|&c| c == b'\n').map(|e| String::from_utf8_lossy(&b[..e]).into_owned())
    });
    if format > SAVE_FORMAT {
        return Err(too_new("save state", made_by.as_deref(), format, SAVE_FORMAT));
    }
    // Format 1 has no `made-by` line, formats 1 and 2 no `game` line.
    let body = if format >= 2 {
        let line = made_by.as_ref().ok_or("save file damaged: no `made-by` line")?;
        &body[b"made-by ".len() + line.len() + 1..]
    } else {
        body
    };
    let body = if format >= 3 {
        let line = body
            .strip_prefix(b"game ")
            .and_then(|b| b.iter().take(40).position(|&c| c == b'\n').map(|e| (&b[..e], &b[e + 1..])))
            .ok_or("save file damaged: no `game` line")?;
        let saved = String::from_utf8_lossy(line.0);
        if saved != machine.game_id {
            return Err(another_version(&saved, machine.game_id));
        }
        line.1
    } else {
        body
    };
    // Format 4: the cheats line (what a load restores is the front end's: `save_info`).
    let body = if format >= 4 {
        let line = body.strip_prefix(b"cheats ").ok_or("save file damaged: no `cheats` line")?;
        let end =
            line.iter().take(CHEATS_LINE_MAX).position(|&c| c == b'\n').ok_or("save file damaged: `cheats` line")?;
        &line[end + 1..]
    } else {
        body
    };
    let data = png::zlib::decompress(body).map_err(|e| format!("save file damaged: {e}"))?;
    let len = data.get(..8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize).ok_or("save file truncated")?;
    let m = data.get(8..8 + len).ok_or("save file truncated")?;
    machine.load_state(m)?;
    Ok(data[8 + len..].to_vec())
}

/// Machine state header: format name and number (`STATE_FORMAT`).
const STATE_PREFIX: &[u8] = b"REMODEL-STATE-";

/// Identifies the program ROM image, which recompiled i960 code is keyed by.
pub fn program_hash(roms: &RomSet) -> u64 {
    let p = &roms.program;
    let word = |a: u32| p.get(a as usize..a as usize + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    i960::codegen::image_hash(word, p.len() as u32)
}

/// End of the program ROM, where all recompilable code lives.
const PROGRAM_END: u32 = 0x20_0000;

/// Instruction addresses below this are tracked in flat arrays (the program
/// ROM and the RAM code is copied to); the rest fall back to a set.
const TRACKED_SPAN: u32 = 0x100_0000;

/// Set of executed instruction addresses, cheap enough to update on every
/// instruction.
#[derive(Default)]
pub struct Coverage {
    /// Off unless asked for ([`Coverage::enable`]): `insert` then does nothing.
    on: bool,
    bits: Vec<u64>,
    other: BTreeSet<u32>,
    len: usize,
}

impl Coverage {
    /// Start (or stop) recording. Off by default: only `run`'s report and
    /// trace files, and the link runs' `--coverage`, read it.
    pub fn enable(&mut self, on: bool) {
        self.on = on;
    }

    pub fn is_enabled(&self) -> bool {
        self.on
    }

    /// Forget the addresses seen, keeping the on/off choice.
    pub fn clear(&mut self) {
        *self = Coverage { on: self.on, ..Coverage::default() };
    }

    #[inline]
    pub fn insert(&mut self, ip: u32) {
        if self.on {
            self.insert_on(ip);
        }
    }

    fn insert_on(&mut self, ip: u32) {
        if ip >= TRACKED_SPAN {
            if self.other.insert(ip) {
                self.len += 1;
            }
            return;
        }
        if self.bits.is_empty() {
            self.bits = vec![0; (TRACKED_SPAN / 4 / 64) as usize];
        }
        let (w, b) = ((ip / 4 / 64) as usize, (ip / 4) % 64);
        if self.bits[w] & (1 << b) == 0 {
            self.bits[w] |= 1 << b;
            self.len += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Addresses in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        let low =
            self.bits.iter().enumerate().flat_map(|(w, &bits)| {
                (0..64).filter(move |b| bits & (1 << b) != 0).map(move |b| (w as u32 * 64 + b) * 4)
            });
        low.chain(self.other.iter().copied())
    }
}

/// Per-IP execution counts for one frame, cleared at each vblank.
#[derive(Default)]
struct Profile {
    counts: Vec<u32>,
    touched: Vec<u32>,
}

impl Profile {
    fn count(&mut self, ip: u32) {
        if ip >= TRACKED_SPAN {
            return;
        }
        if self.counts.is_empty() {
            self.counts = vec![0; (TRACKED_SPAN / 4) as usize];
        }
        let c = &mut self.counts[(ip / 4) as usize];
        if *c == 0 {
            self.touched.push(ip);
        }
        *c += 1;
    }

    /// `n` more executions of `ip`, already counted once.
    fn add(&mut self, ip: u32, n: u64) {
        if let Some(c) = self.counts.get_mut((ip / 4) as usize) {
            *c = c.saturating_add(n.min(u32::MAX as u64) as u32);
        }
    }

    fn counts(&self) -> Vec<(u32, u64)> {
        self.touched.iter().map(|&ip| (ip, self.counts[(ip / 4) as usize] as u64)).collect()
    }

    fn clear(&mut self) {
        for ip in self.touched.drain(..) {
            self.counts[(ip / 4) as usize] = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guard for `photo::Shadow`'s `unsafe impl Send`: every field of
    /// `Machine` is named here (a new one will not compile until it is added
    /// and judged), and all but `cpu` and `bus` (raw pointers into its own memory pages and
    /// the remote geometrizer's closure, see photo.rs) must be `Send` on their own. Checked
    /// at compile time; never called.
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(dead_code)]
    fn machine_fields_are_send_but_the_cpu(m: &Machine) {
        fn send<T: Send>(_: &T) {}
        let Machine {
            cpu: _,
            bus: _,
            frames,
            program_hash,
            game_id,
            native,
            jit,
            jit_list,
            coverage,
            indirect,
            frame_profile,
            loads,
            idle,
            timing: _,
        } = m;
        send(frames);
        send(program_hash);
        send(game_id);
        send(native);
        send(jit);
        send(jit_list);
        send(coverage);
        send(indirect);
        send(frame_profile);
        send(loads);
        send(idle);
    }

    #[test]
    fn coverage_counts_each_address_once_in_order() {
        let mut c = Coverage::default();
        c.insert(0x44);
        assert!(c.is_empty(), "off by default");
        c.enable(true);
        for ip in [0x48, 0x40, 0x48, 0x2000_0000, 0x40] {
            c.insert(ip);
        }
        assert_eq!(c.len(), 3);
        assert_eq!(c.iter().collect::<Vec<_>>(), [0x40, 0x48, 0x2000_0000]);
    }

    #[test]
    fn save_headers_name_their_format() {
        assert_eq!(split_header(b"REMODEL-SAVE-1\nxyz", SAVE_PREFIX), Some((1, &b"xyz"[..])));
        assert_eq!(split_header(b"REMODEL-SAVE-12\n", SAVE_PREFIX), Some((12, &b""[..])));
        let info = save_info(b"REMODEL-SAVE-2\nmade-by v1.2.3\nxyz").unwrap();
        assert_eq!((info.format, info.made_by.as_deref(), info.loads), (2, Some("v1.2.3"), true));
        assert_eq!(info.game, None);
        let info = save_info(b"REMODEL-SAVE-3\nmade-by v1.2.3\ngame topskatrj\nxyz").unwrap();
        assert_eq!((info.format, info.game.as_deref(), info.loads), (3, Some("topskatrj"), true));
        assert!(!save_info(b"REMODEL-SAVE-99\nmade-by v9\n").unwrap().loads);
        assert_eq!(save_info(b"PK\x03\x04"), None);
        for bad in [&b"REMODEL-SAVE-\n"[..], b"REMODEL-SAVE-0\n", b"REMODEL-SAVE-x\n", b"PK\x03\x04", b"REMODEL-SAVE-1"]
        {
            assert_eq!(split_header(bad, SAVE_PREFIX), None);
        }
        let e = too_new("save state", Some("v9.0.0"), 7, SAVE_FORMAT);
        assert!(e.contains("made by reModel v9.0.0 with format 7") && e.contains("reads format 4"), "{e}");
    }

    /// A state made with cheats on records their names in the header (as
    /// format 4); one made with none is format 3 as before. Both load, and
    /// a header's cheats read back from its first bytes.
    #[test]
    fn a_save_with_cheats_on_is_marked_and_one_without_is_as_before() {
        let game = romset::games::find("topskatr").unwrap();
        let roms = romset::RomSet {
            game,
            program: vec![0; 0x1000],
            chips: vec![Vec::new(); game.files.len()],
            sources: Vec::new(),
        };
        let mut m = Machine::new(&roms);
        let plain = save_session(&mut m, None);
        assert!(plain.starts_with(b"REMODEL-SAVE-3\nmade-by "), "{:?}", &plain[..30]);
        let info = save_info(&plain[..plain.len().min(512)]).unwrap();
        assert_eq!((info.format, info.cheats.is_empty(), info.loads), (3, true, true));
        let hold = |name: &str| bus::Hold { name: name.into(), addr: 0x500000, value: 1, width: 1 };
        m.bus.holds = vec![hold("hold-clock"), hold("free-play")].into();
        let marked = save_session(&mut m, None);
        assert!(marked.starts_with(b"REMODEL-SAVE-4\nmade-by "));
        let info = save_info(&marked[..marked.len().min(512)]).unwrap();
        assert_eq!((info.format, info.game.as_deref(), info.loads), (4, Some("topskatr"), true));
        assert_eq!(info.cheats, ["hold-clock", "free-play"]);
        // Loading either works, into a machine with no cheats; holds are the front end's to restore.
        let mut other = Machine::new(&roms);
        load_session(&mut other, None, &marked).unwrap();
        assert!(other.bus.holds.is_empty());
        load_session(&mut other, None, &plain).unwrap();
        // The state itself is the same with and without the mark.
        assert_eq!(other.save_state(), m.save_state());
        // An older build's save (format 3 header written by hand) still reads.
        let mut old = b"REMODEL-SAVE-3\nmade-by v0.9.0\ngame topskatr\n".to_vec();
        old.extend(
            &plain[plain.iter().position(|&b| b == b'\n').map_or(0, |_| {
                // Past the three header lines of `plain`.
                let mut n = 0;
                plain
                    .iter()
                    .position(|&b| {
                        n += (b == b'\n') as usize;
                        n == 3
                    })
                    .unwrap()
            }) + 1..],
        );
        load_session(&mut other, None, &old).unwrap();
    }

    #[test]
    fn another_variants_state_is_refused_by_name() {
        let m = another_version("topskatrj", "topskatru");
        assert!(m.contains("another version of the game") && m.contains("Top Skater (Japan)"), "{m}");
        assert!(m.contains("Top Skater (USA)"), "{m}");
        assert!(another_version("topskatr", "vcop").contains("another game"));
    }

    /// A divide by zero in each set whose fault table was looked at, given
    /// to the CPU on its own between two of the game's instructions (nothing
    /// of the game's is changed): `vf2`, `fvipers`, `schamp` and `stcc`'s
    /// handlers (and those of their other versions) return and the game runs on; `srallyc` and `manxtt`'s, which
    /// wait for ever, are not entered. Needs the ROMs; a set without them is
    /// skipped.
    #[test]
    fn a_divide_by_zero_does_what_each_games_handler_was_shown_to_do() {
        let rom = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        // None: the run stops with the fault.
        for (set, restarted) in [
            ("vf2", Some(false)),
            ("fvipers", Some(false)),
            ("schamp", Some(false)),
            ("stcc", Some(false)),
            ("vf2o", Some(false)),
            ("vf2a", Some(false)),
            ("vf2b", Some(false)),
            ("sfight", Some(false)),
            ("stcca", Some(false)),
            ("stccb", Some(false)),
            ("srallyc", None),
            ("manxtt", None),
            ("manxttc", None),
        ] {
            let game = romset::games::find(set).expect("a game");
            let Ok(roms) = RomSet::load(game, &rom, false) else {
                eprintln!("skipped: no {set} ROMs in {}", rom.display());
                continue;
            };
            let mut m = Machine::new(&roms);
            let frames = |m: &mut Machine, n: u64| {
                let end = m.frames + n;
                while m.frames < end {
                    m.run_slice(u64::MAX).unwrap_or_else(|e| panic!("{set}: {e:?}"));
                }
            };
            frames(&mut m, 600);
            // divo 0, g1, g2, as if it ended where the CPU is now, so that
            // the handler's return goes on with the instruction that was due.
            let at = m.cpu.ip - 4;
            let divide = i960::decode(at, |a| (a == at).then_some(0x7094_4d80));
            assert_eq!(divide.mnemonic, "divo");
            let taken = m.cpu.exec(&mut m.bus, &divide.view());
            let Some(restarted) = restarted else {
                assert_eq!(taken, Err(i960::cpu::FaultKind::ZeroDivide), "{set}");
                continue;
            };
            taken.unwrap_or_else(|e| panic!("{set}: {e:?}"));
            frames(&mut m, 600);
            let [fault] = m.cpu.faults[..] else { panic!("{set}: {:x?}", m.cpu.faults) };
            assert_eq!((fault.ip, fault.restarted), (at, restarted), "{set}");
        }
    }
}
