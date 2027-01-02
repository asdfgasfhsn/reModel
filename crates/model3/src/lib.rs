//! Sega Model 3, as far as running a game's own program has shown it
//! (docs/hw/model3.md): a PowerPC 603e (`ppc`), the ROMs, RAM, the data
//! ROM's bank register, the settings EEPROM, a frame interrupt, the
//! chips' scan chain, the SCSI chip the games copy memory with, the 3D
//! hardware's memories and the scene in them, the 2D device's layers,
//! and a log of every access to anything else. The Model 3 player
//! (`remodel-play-m3`) plays the games on it (`docs/status.md`); `draw`
//! is a stand-in picture for checking the reading of the scene by.

pub mod audio;
pub mod bus;
pub mod clock;
pub mod code;
pub mod controls;
pub mod dma;
pub mod draw;
pub mod hud_edges;
pub mod idle;
#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(idle::REACH == jit::ppc::BACK);
pub mod inputs;
pub mod kept;
pub mod keys;
pub mod netboard;
pub mod pages;
pub mod pci13;
pub mod photo;
pub mod rom;
pub mod runahead;
pub mod save;
pub mod scan;
pub mod scene;
#[cfg(not(target_arch = "wasm32"))]
pub mod scout;
pub mod scsi;
pub mod serial;
pub mod signals;
pub mod sky;
pub mod smooth;
pub mod tiles;
pub mod unscramble;

use ppc::cpu::Cpu;
pub use ppc::cpu::Stop;

/// How many instructions make a tick of the time base, and a frame, on
/// the first board. Nominal, both unconfirmed: a 16.7 MHz time base and
/// 60 frames a second at 100 million instructions a second. The later
/// board's CPU is faster (`bus::Board::timebase_period`,
/// `Machine::frame_period`): the same time base and frames, of more
/// instructions.
pub const TIMEBASE_PERIOD: u64 = 6;
pub const FRAME_PERIOD: u64 = TICKS_A_FRAME * TIMEBASE_PERIOD;
/// The time base's ticks in a frame, on either board.
pub const TICKS_A_FRAME: u64 = 277_778;

/// When in a frame PCI device 13's status bit changes, in instructions
/// after the frame interrupt, on the first board. Half way of the
/// frame on either: unconfirmed.
pub const FLIP_AT: u64 = FRAME_PERIOD / 2;

/// The frames from power-on in which no cheat is held (`run_frame`): the
/// board's start-up. `lemans24` fills its RAM with `0xffffffff` across
/// frames 1 and 2 and reads it back after, and a value held there fails
/// that and stops it (a black screen from then on); from frame 5 a hold is
/// safe. No game is past its start-up by frame 10.
pub const HOLD_FROM: u64 = 10;

pub struct Machine {
    pub cpu: Cpu,
    pub bus: bus::Bus,
    /// Frame interrupts raised so far.
    pub frames: u64,
    /// How many instructions make a frame on this machine's board
    /// (`FRAME_PERIOD` on the first).
    pub frame_period: u64,
    /// The instruction count the next one is raised at.
    next_frame: u64,
    /// The count at which PCI device 13's status bit next changes.
    next_flip: u64,
    /// What has run, when it is being kept.
    pub cover: Option<code::Cover>,
    /// Skipping the wait loops (`idle`).
    pub idle: idle::IdleSkip,
    /// The program translated to machine code, when it is to be
    /// (`jit::ppc`): a run is the interpreter's, instruction for
    /// instruction.
    #[cfg(not(target_arch = "wasm32"))]
    pub jit: Option<Box<jit::ppc::PpcJit<bus::Bus>>>,
    /// Run each block that touched nothing but memory again on the
    /// interpreter and stop where the two differ (a check of the JIT;
    /// slow).
    pub jit_check: bool,
    /// The JIT's hot-block list (`set_jit_list`), given to each JIT
    /// `set_jit` makes.
    #[cfg(not(target_arch = "wasm32"))]
    jit_list: Option<std::sync::Arc<jit::HotList>>,
    /// States loaded into it so far (even partly): the bezel surround
    /// starts its events afresh at a load, as a Model 2 machine's. Not a
    /// part of its state.
    pub loads: u64,
    /// The paintings behind its stages (`hold_sky`).
    sky: sky::Source,
}

impl Machine {
    /// A machine at reset.
    pub fn new(roms: rom::Roms) -> Machine {
        let mut cpu = Cpu::new();
        let bus = bus::Bus::new(roms);
        cpu.set_timebase_period(bus.board.timebase_period());
        cpu.pvr = bus.board.pvr();
        let frame_period = TICKS_A_FRAME * bus.board.timebase_period();
        Machine {
            cpu,
            bus,
            frames: 0,
            frame_period,
            next_frame: frame_period,
            next_flip: frame_period / 2,
            cover: None,
            idle: idle::IdleSkip::default(),
            #[cfg(not(target_arch = "wasm32"))]
            jit: None,
            jit_check: false,
            #[cfg(not(target_arch = "wasm32"))]
            jit_list: None,
            loads: 0,
            sky: Default::default(),
        }
    }

    /// Run for the time `steps` instructions take (fewer run when some
    /// of them wait on the bus, or are a wait loop's and skipped);
    /// `Err` when the CPU meets something it does not model. Every
    /// `frame_period` instructions the frame interrupt's source is
    /// raised.
    pub fn run(&mut self, steps: u64) -> Result<(), Stop> {
        let until = self.cpu.icount + steps;
        while self.cpu.icount < until {
            if !self.translated(until)? {
                self.step()?;
                // No block here: nor is one looked for at the
                // instructions that follow in line (blocks start where
                // branches go, and where blocks end).
                while self.cpu.pc == self.bus.pc.wrapping_add(4) && self.cpu.icount < until && self.translating() {
                    self.step()?;
                }
            }
            // A branch a short way back (or to itself)?
            if self.bus.pc.wrapping_sub(self.cpu.pc) < idle::REACH && self.idle.on {
                self.wait_loop(until)?;
            }
        }
        Ok(())
    }

    /// Run up to and into the next frame: until its interrupt has been
    /// raised (the instruction at that time is run too). The player's
    /// cheats that are on (`bus.holds`) are written first, so every frame
    /// run this way holds them: the player's, run-ahead's and a research
    /// run's alike; but not in the first [`HOLD_FROM`] frames from power-on.
    pub fn run_frame(&mut self) -> Result<(), Stop> {
        if self.frames >= HOLD_FROM {
            self.bus.apply_holds();
        }
        let frame = self.frames;
        while self.frames == frame {
            self.run(self.next_frame.saturating_sub(self.cpu.icount).max(1))?;
        }
        Ok(())
    }

    /// Have the game send what is beside the 4:3 screen too (`on`: the
    /// picture is wider), or not, as the board's: `words` is its set's
    /// (`romset::games::m3_wide`), called before a frame is run. Nothing is
    /// written unless every word is one of its two, so never before the
    /// program is in the RAM, nor over another program; nor in the
    /// board's start-up ([`HOLD_FROM`]). The change is in the RAM: take it
    /// out (`on` false) before the state is saved.
    pub fn widen(&mut self, words: &[romset::games::WideWord], on: bool) {
        let there = |w: &romset::games::WideWord| self.bus.peek32(w.addr).is_some_and(|v| v == w.game || v == w.wide);
        if self.frames < HOLD_FROM || !words.iter().all(there) {
            return;
        }
        for w in words {
            self.bus.poke(w.addr, if on { w.wide } else { w.game }, 4);
        }
    }

    /// Give the machine a network board (`netboard`), the only node of its
    /// ring, or take it away: before it runs (a state saved with one loads
    /// only into a machine with one, `save`).
    pub fn set_net_board(&mut self, on: bool) {
        self.bus.net = on.then(netboard::NetBoard::default);
    }

    /// Turn the JIT on (`background`: translating on other threads,
    /// the interpreter going on meanwhile) or off.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_jit(&mut self, on: bool, background: bool) -> Result<(), String> {
        self.jit = if on { Some(Box::new(jit::ppc::PpcJit::new(background)?)) } else { None };
        if let Some(list) = self.jit_list.clone() {
            self.set_jit_list(list);
        }
        Ok(())
    }

    /// Have the JIT (this one and those `set_jit` makes later) note the
    /// blocks it translates in `list`, and translate those it lists
    /// already ahead of the game (docs/jit.md, "Hot-block list"), under
    /// the hash of this set's program. What the machine does is the
    /// same with a list or without.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_jit_list(&mut self, list: std::sync::Arc<jit::HotList>) {
        let hash = save::program_hash(&self.bus.roms.program);
        if let Some(jit) = &mut self.jit {
            jit.set_hot_list(list.clone(), hash);
        }
        self.jit_list = Some(list);
    }

    /// The JIT's hot-block list, if it keeps one (`set_jit_list`): for a
    /// machine made in its place (Reset game) or beside it (link play),
    /// which shares it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn jit_list(&self) -> Option<&std::sync::Arc<jit::HotList>> {
        self.jit_list.as_ref()
    }

    /// Run the translated block at the PC, if there is one that fits
    /// before anything is due and before `until`; false if not. No
    /// block runs while what runs is being counted or logged, with an
    /// interrupt to take, or with the processor stopped.
    #[cfg(not(target_arch = "wasm32"))]
    fn translated(&mut self, until: u64) -> Result<bool, Stop> {
        if self.jit.is_none() || self.cover.is_some() || self.bus.trace_range.is_some() {
            return Ok(false);
        }
        self.due();
        if self.cpu.waiting || self.cpu.interrupt_ready() {
            return Ok(false);
        }
        // The interrupt line is judged by the time the bus was last
        // told, an instruction behind (the serial port's follows the
        // time): if it is to change after the next instruction, that
        // one is the interpreter's.
        let told = std::mem::replace(&mut self.bus.now, self.cpu.icount);
        let changes = self.bus.irq_line() != self.cpu.irq();
        self.bus.now = told;
        if changes {
            return Ok(false);
        }
        let room = self.quiet_until().min(until).saturating_sub(self.cpu.icount);
        let before = self.jit_check.then(|| self.cpu.clone());
        self.bus.undo = self.jit_check.then(Vec::new);
        self.bus.outside = false;
        let jit = self.jit.as_mut().expect("checked");
        // A block may go round on itself where the wait for a loop's
        // fixed point would not be tried (`wait_loop`): the interpreter
        // then only notes where each branch back went.
        let loops = if self.idle.on { self.idle.retry_at } else { u64::MAX };
        // Each block on its own while each is run again to compare.
        jit.chain = !self.jit_check;
        jit.last_back = self.idle.last;
        let entered = jit.enter(&mut self.cpu, &mut self.bus, room, loops);
        if let Some(back) = jit.back().filter(|_| self.idle.on) {
            self.idle.last = back;
        }
        let wrote = self.bus.undo.take().unwrap_or_default();
        let Some(outcome) = entered else { return Ok(false) };
        self.bus.pc = jit.last();
        // As after an interpreted instruction: the time the bus was last
        // told is that of the last instruction (the serial port's
        // interrupt is judged by it).
        self.bus.now = self.cpu.icount - 1;
        if let Some(before) = before.filter(|_| outcome.is_ok() && !self.bus.outside && self.bus.waited == 0) {
            self.replay(before, &wrote)?;
        }
        self.cpu.icount += std::mem::take(&mut self.bus.waited);
        outcome.map(|()| true)
    }

    /// The block that turned the processor from `before` into what it
    /// is, again on the interpreter (it reached nothing but memory,
    /// the block's stores undone first): stop if that
    /// gives another processor. The interpreter's is kept.
    #[cfg(not(target_arch = "wasm32"))]
    fn replay(&mut self, before: Cpu, wrote: &[(u32, u8)]) -> Result<(), Stop> {
        let start = before.pc;
        let translated = std::mem::replace(&mut self.cpu, before);
        let left = self.bus.rewind(wrote);
        self.bus.undo = Some(Vec::new());
        while self.cpu.icount < translated.icount {
            self.bus.pc = self.cpu.pc;
            self.bus.now = self.cpu.icount;
            self.cpu.step(&mut self.bus)?;
        }
        // What the interpreter wrote, as the block left it.
        let again = self.bus.undo.take().unwrap_or_default();
        let mut now: Vec<(u32, u8)> =
            again.iter().map(|&(addr, _)| (addr, self.bus.peek8(addr).unwrap_or(0))).collect();
        now.sort_unstable();
        now.dedup();
        if self.cpu.same_but_icount(&translated) && now == left {
            return Ok(());
        }
        if now != left {
            eprintln!("jit check: memory differs: the block left {left:x?}, the interpreter {now:x?}");
        }
        let (a, b) = (&translated, &self.cpu);
        let gpr: Vec<_> = (0..32).filter(|&r| a.gpr[r] != b.gpr[r]).map(|r| (r, a.gpr[r], b.gpr[r])).collect();
        let fpr: Vec<_> = (0..32).filter(|&r| a.fpr[r] != b.fpr[r]).map(|r| (r, a.fpr[r], b.fpr[r])).collect();
        eprintln!(
            "jit check: the block at {start:08x} (to {:08x}, instruction {}) differs from the interpreter: \
             pc {:08x}/{:08x} gpr {gpr:x?} fpr {fpr:x?} cr {:08x}/{:08x} xer {:08x}/{:08x} lr {:08x}/{:08x} \
             ctr {:08x}/{:08x} msr {:08x}/{:08x} fpscr {:08x}/{:08x}",
            self.bus.pc,
            b.icount,
            a.pc,
            b.pc,
            a.cr,
            b.cr,
            a.xer,
            b.xer,
            a.lr,
            b.lr,
            a.ctr,
            b.ctr,
            a.msr,
            b.msr,
            a.fpscr(),
            b.fpscr()
        );
        let mut pc = start;
        while pc <= self.bus.pc {
            if let Some(w) = self.cpu.code_addr(pc).and_then(|addr| self.bus.peek32(addr)) {
                eprintln!("  {pc:08x} {w:08x} {}", ppc::decode(pc, w));
            }
            pc += 4;
        }
        Err(Stop::Unimplemented { pc: start, what: "a translated block that differs from the interpreter" })
    }

    #[cfg(target_arch = "wasm32")]
    fn translated(&mut self, _: u64) -> Result<bool, Stop> {
        Ok(false)
    }

    /// Whether the JIT is on.
    fn translating(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.jit.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// What is due at this instruction count: the frame interrupt, the
    /// status bit's turn, a script's end, the 3D hardware's geometry
    /// done, the interrupt line.
    fn due(&mut self) {
        if self.cpu.icount >= self.next_frame {
            self.next_frame += self.frame_period;
            self.frames += 1;
            self.bus.irq_status |= bus::IRQ_FRAME;
            if let Some(net) = &mut self.bus.net {
                net.frame();
            }
        }
        if self.cpu.icount >= self.next_flip {
            self.next_flip += self.frame_period;
            self.bus.pci13.status ^= pci13::STATUS_FLIP;
        }
        if self.cpu.icount >= self.bus.script_done_at {
            self.bus.finish_script();
        }
        if self.cpu.icount >= self.bus.geometry_done_at {
            self.bus.finish_geometry();
        }
        let line = self.bus.irq_line();
        if line != self.cpu.irq() {
            self.cpu.set_irq(line);
        }
    }

    /// What is due at this instruction count, then one instruction.
    fn step(&mut self) -> Result<(), Stop> {
        self.due();
        self.bus.pc = self.cpu.pc;
        self.bus.now = self.cpu.icount;
        let from = self.cpu.srr0;
        self.cpu.step(&mut self.bus)?;
        self.cpu.icount += std::mem::take(&mut self.bus.waited);
        if let Some(cover) = &mut self.cover {
            let word = self.bus.peek32(self.bus.pc);
            // SRR0 changes when an exception is taken, and when the
            // program sets it (`mtspr`) to go somewhere by `rfi`.
            let sets = word.is_some_and(|w| ppc::decode_op(w) == ppc::Op::Mtspr);
            match word {
                _ if self.cpu.srr0 != from && !sets => cover.exception(self.cpu.srr0),
                Some(word) => cover.ran(self.bus.pc, word, self.cpu.pc, |at| self.bus.peek32(at)),
                None => cover.elsewhere += 1,
            }
        }
        Ok(())
    }

    /// A number that two machines in the same state share, to compare
    /// runs by: over the processor's state, the RAM and the backup
    /// memory, the 3D and 2D devices' memories and status, the
    /// interrupt, control and bank registers, and the counts of frames,
    /// triggers, pictures, SCSI moves and serial bytes; and, when the
    /// machine has one, the network board's whole state. Not over the
    /// rest of the devices' state.
    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut bytes = |b: &[u8]| {
            let (words, rest) = b.as_chunks::<8>();
            for c in words {
                hash = (hash ^ u64::from_le_bytes(*c)).wrapping_mul(0x0000_0100_0000_01b3);
                hash ^= hash >> 29;
            }
            for &x in rest {
                hash = (hash ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        let mut cpu = state::Writer::default();
        state::State::save(&self.cpu, &mut cpu);
        bytes(&cpu.buf);
        let b = &self.bus;
        bytes(&b.ram);
        bytes(&b.ram2);
        b.pci13.memories.iter().for_each(|m| bytes(m));
        let (tiles, registers) = b.tiles.contents();
        bytes(tiles);
        registers.iter().for_each(|r| bytes(&r.to_le_bytes()));
        bytes(&[b.irq_status, b.irq_enable, b.control, b.bank]);
        for n in [
            u64::from(b.pci13.status),
            b.pci13.triggers,
            b.pci13.pictures,
            b.scsi.moves,
            b.scsi.bytes,
            b.serial.count,
            self.frames,
        ] {
            bytes(&n.to_le_bytes());
        }
        // The network board, when the machine has one (none: as before).
        if let Some(net) = &b.net {
            bytes(&state::to_bytes(net));
        }
        hash
    }

    /// Make this machine's state `src`'s, as `load_state(&src.save_state())`
    /// would, but by copying (see [`bus::Bus::copy_from`], whose `marks`
    /// this takes): run-ahead's fork of the real machine
    /// ([`runahead::RunAhead`]). Its JIT and what it has translated stay
    /// its own (a block from RAM copied over is checked, as after a
    /// write, but its page is not counted as written over: `PpcJit::copied`);
    /// so do the diagnostics. Both must be built from the same
    /// `Roms`.
    pub fn copy_from(&mut self, src: &mut Machine, marks: &mut bus::CopyMarks) {
        use state::State as _;
        // The processor and the timing as a state has them.
        let mut w = state::Writer::default();
        state::State::save(&src.cpu, &mut w);
        src.idle.save(&mut w);
        let mut r = state::Reader::new(&w.buf);
        state::State::load(&mut self.cpu, &mut r)
            .and_then(|()| self.idle.load(&mut r))
            .expect("a machine's own state loads");
        // And the loops not to be tried for a while (host time only).
        self.idle.noisy = src.idle.noisy;
        // Its segments and TLBs are now `src`'s.
        self.cpu.retranslated();
        (self.frames, self.next_frame, self.next_flip) = (src.frames, src.next_frame, src.next_flip);
        self.bus.copy_from(&mut src.bus, marks);
        // The translated code it put back (written over while ahead) is
        // not counted towards giving its pages up.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(jit) = &mut self.jit {
            jit.copied(&mut self.bus);
        }
        if bus::verify_copies() {
            assert!(self.save_state() == src.save_state(), "a copy that is not the machine's state");
        }
    }

    /// Give the 2D device the whole of the painting behind the stage
    /// (`sky`), for a picture wider than the screen. No part of the state.
    pub fn hold_sky(&mut self) {
        let mut sky = std::mem::take(&mut self.sky);
        self.bus.tiles.painting = sky.read(self);
        self.sky = sky;
    }

    /// The instruction count up to which instructions that touch no
    /// device only pass time: one that starts at this count or later
    /// may find something changed (the frame interrupt raised, PCI
    /// device 13's status bit turned, a SCSI script stopped, the 3D
    /// hardware's geometry done, the serial port free, the decrementer
    /// past zero).
    pub fn quiet_until(&self) -> u64 {
        let now = self.cpu.icount;
        self.next_frame.min(self.next_flip).min(self.bus.quiet_until(now)).min(self.cpu.dec_quiet_until())
    }

    /// A short branch back has just been taken, in a run that goes on
    /// to `until`: if it went where the last one did, run a pass from
    /// there, and if the pass is a fixed point add the time of the
    /// passes that fit before anything changes (`idle`).
    fn wait_loop(&mut self, until: u64) -> Result<(), Stop> {
        let start = self.cpu.pc;
        if std::mem::replace(&mut self.idle.last, start) != start || self.cpu.icount < self.idle.retry_at {
            return Ok(());
        }
        // The counts of what ran and the log of a traced range are of
        // every pass: with either kept, every pass is run.
        if self.cover.is_some() || self.bus.trace_range.is_some() {
            return Ok(());
        }
        if self.quiet_until().min(until).saturating_sub(self.cpu.icount) < 3 * idle::MAX_PASS {
            return Ok(());
        }
        // A loop whose last pass wrote or reached a device is left to
        // run for a while before it is tried again.
        if self.idle.noisy(start, self.cpu.icount) {
            return Ok(());
        }
        let before = self.cpu.clone();
        (self.bus.wrote, self.bus.outside) = (false, false);
        self.idle.stats.probes += 1;
        // The pass, and where its first four instructions were.
        let (mut back, mut ran, mut at) = (false, 0, [0; 4]);
        while !back && self.cpu.icount - before.icount < idle::MAX_PASS {
            if let Some(pc) = at.get_mut(ran) {
                *pc = self.cpu.pc;
            }
            ran += 1;
            self.step()?;
            back = self.cpu.pc == start;
        }
        let pass = self.cpu.icount - before.icount;
        let quiet = back && pass <= idle::MAX_PASS && !self.bus.wrote && !self.bus.outside;
        let end = self.quiet_until().min(until);
        let passes = if !quiet {
            0
        } else if self.cpu.same_but_icount(&before) {
            (end - self.cpu.icount) / pass
        } else if ran == 3 && pass == 3 {
            match self.decrementer_wait(&before, [at[0], at[1], at[2]], end) {
                0 => self.timebase_wait(&before, &at[..3], end),
                n => n,
            }
        } else if ran == 4 && pass == 4 {
            self.timebase_wait(&before, &at, end)
        } else {
            0
        };
        if passes == 0 {
            self.idle.refused(self.cpu.icount);
            if self.bus.wrote || self.bus.outside {
                self.idle.was_noisy(start);
            }
            return Ok(());
        }
        self.cpu.icount += passes * pass;
        self.idle.skipped(start, pass, passes);
        Ok(())
    }

    /// How many passes to credit of a loop of the instructions at `at`
    /// (three or four), one pass of which has just turned the processor
    /// from `before` into what it is, in quiet time that goes on to
    /// `end`: none unless it is a wait on the time base's lower word
    /// (`idle::timebase_wait`) that changed nothing but what such a pass
    /// changes; then all the passes that fit while the word it reads
    /// stays on the same side of what it is compared with but one, which
    /// is left to run and write the register and the condition field as
    /// the last pass does.
    fn timebase_wait(&mut self, before: &Cpu, at: &[u32], end: u64) -> u64 {
        let mut words = [0; 4];
        for (k, (word, &pc)) in words.iter_mut().zip(at).enumerate() {
            if pc != at[0].wrapping_add(4 * k as u32) {
                return 0;
            }
            match self.cpu.code_addr(pc).and_then(|addr| self.bus.peek32(addr)) {
                Some(w) => *word = w,
                None => return 0,
            }
        }
        let Some((reg, other, field)) = idle::timebase_wait(&words[..at.len()]) else { return 0 };
        let mut was = before.clone();
        was.gpr[reg] = self.cpu.gpr[reg];
        was.cr = was.cr & !field | self.cpu.cr & field;
        was.diag.clock_reads = self.cpu.diag.clock_reads;
        // One read a pass, and nothing else changed.
        if !self.cpu.same_but_icount(&was) || self.cpu.diag.clock_reads != before.diag.clock_reads + 1 {
            return 0;
        }
        let n = at.len() as u64;
        let until = self.cpu.tbl_side_until(self.cpu.gpr[reg], self.cpu.gpr[other]);
        let passes = end.min(until).saturating_sub(self.cpu.icount) / n;
        let credited = passes.saturating_sub(1);
        self.cpu.diag.clock_reads += credited;
        credited
    }

    /// How many passes to credit of a loop of the three instructions
    /// at `at`, one pass of which has just turned the processor from
    /// `before` into what it is, in quiet time that goes on to `end`:
    /// none unless it is a wait on the decrementer's sign
    /// (`idle::decrementer_wait`) that changed nothing but what such a
    /// pass changes; then all the passes that fit while the sign holds
    /// but one, which is left to run and write the register and the
    /// condition field as the last pass does.
    fn decrementer_wait(&mut self, before: &Cpu, at: [u32; 3], end: u64) -> u64 {
        let mut words = [0; 3];
        for (word, pc) in words.iter_mut().zip(at) {
            match self.cpu.code_addr(pc).and_then(|addr| self.bus.peek32(addr)) {
                Some(w) => *word = w,
                None => return 0,
            }
        }
        let Some((reg, field)) = idle::decrementer_wait(words).filter(|_| at[1] == at[0] + 4 && at[2] == at[0] + 8)
        else {
            return 0;
        };
        let mut was = before.clone();
        was.gpr[reg] = self.cpu.gpr[reg];
        was.cr = was.cr & !field | self.cpu.cr & field;
        was.diag.clock_reads = self.cpu.diag.clock_reads;
        // The pass went back on the sign it read: the passes credited
        // must read the same one.
        if !self.cpu.same_but_icount(&was) || idle::sign(self.cpu.gpr[reg]) != idle::sign(self.cpu.dec()) {
            return 0;
        }
        let passes = end.min(self.cpu.dec_sign_until()).saturating_sub(self.cpu.icount) / 3;
        let credited = passes.saturating_sub(1);
        self.cpu.diag.clock_reads += credited;
        credited
    }
}

#[cfg(test)]
mod tests;
