//! Run-ahead: show the game a few frames ahead of where it is, to take
//! away that much of its own input lag (docs/play.md, "Run-ahead"), as
//! the Model 2 player does (`model2::runahead`, the same design).
//!
//! After each real frame, a second machine (the *shadow*) takes the real
//! one's state and runs `frames` more frames with the same inputs; the
//! front end shows the shadow's picture. The real machine never runs a
//! speculative frame, so its timeline, state hash, sound, EEPROM, backup
//! memory and save states are exactly as without run-ahead.
//!
//! What the copy moves ([`Machine::copy_from`]): the processor, the
//! timing, every device's registers by their saved state, and of the
//! memories only what either machine wrote since the last copy (the RAM
//! and the 3D hardware's memories by 4 KB pages, its texture sheets by
//! rows; the second RAM and the 2D device's 1.2 MB whole). The ROMs are
//! the same bytes, shared (`rom::Roms` is a set of shared handles).
//!
//! The shadow has a JIT of its own that shares the real machine's
//! translations (`jit::ppc::PpcJit::beside`): the machine code of a block
//! is the same on either machine, given where it starts and its
//! instructions, so each takes what the other made of the same
//! instructions at the same place and translates only what neither has
//! (the shadow, ahead, mostly meets new code first, and the real machine
//! then finds it made). The code is kept once and freed with the last of
//! the two. A translation is taken only for the very instructions it was
//! made from, read from the machine's own memory: code the shadow wrote
//! that the real machine did not (with inputs it guessed wrong) is never
//! run on the real machine, nor the other way round. Each JIT keeps its
//! own blocks, pages watched and memory maps; what the shadow translated
//! from a RAM page the copy wrote over is checked again before it runs.
//!
//! The sound board and the music board are not on the shadow at all: they
//! are the front end's, fed the bytes the real machine's serial port sent
//! (the board model answers the port itself, `serial`), so nothing the
//! picture needs comes back from them. The shadow's port keeps no log:
//! what the frames ahead send goes nowhere. Nor does anything else leave
//! the shadow (its EEPROM, backup memory and clock are never written out),
//! since a front end only takes its pictures.

use crate::bus::CopyMarks;
use crate::{Machine, Stop};
use std::time::{Duration, Instant};

/// Most frames run ahead.
pub const MAX_FRAMES: u32 = 8;

pub struct RunAhead {
    shadow: Box<Machine>,
    frames: u32,
    marks: CopyMarks,
    pub stats: Stats,
}

/// What run-ahead has cost so far: forks of the real machine, and host
/// time copying the state and running the frames ahead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub forks: u64,
    pub copying: Duration,
    pub running: Duration,
    /// Memory bytes the last copy moved.
    pub copied: usize,
}

impl RunAhead {
    /// Run-ahead of `frames` (1 to [`MAX_FRAMES`]) for `real`: a second
    /// machine of the same ROMs, running as it does (its JIT on or off,
    /// the wait loops skipped or not; its JIT beside the real machine's,
    /// translating on other threads if that does).
    pub fn new(real: &Machine, frames: u32) -> Result<RunAhead, String> {
        let mut shadow = Box::new(Machine::new(real.bus.roms.clone()));
        #[cfg(not(target_arch = "wasm32"))]
        Self::jit_beside(&mut shadow, real);
        shadow.idle.on = real.idle.on;
        // Its pictures are kept as the trigger asks for them, as the
        // front end has the real machine's.
        shadow.bus.pci13.latch = true;
        shadow.bus.serial.log = None;
        Ok(RunAhead {
            shadow,
            frames: frames.clamp(1, MAX_FRAMES),
            marks: CopyMarks::default(),
            stats: Stats::default(),
        })
    }

    /// The shadow's JIT: one beside the real machine's, sharing its
    /// translations, if that is on; a new one if the real machine's is
    /// another since (a reset makes a new machine), the RAM then no
    /// longer watched for what the old one translated.
    #[cfg(not(target_arch = "wasm32"))]
    fn jit_beside(shadow: &mut Machine, real: &Machine) {
        match (&real.jit, &shadow.jit) {
            (Some(r), Some(s)) if s.shares_with(r) => {}
            (None, None) => {}
            (r, _) => {
                shadow.jit = r.as_ref().map(|r| Box::new(r.beside(r.in_background())));
                shadow.bus.forget_code();
            }
        }
    }

    /// The shadow's JIT goes (a reset: it shares the old machine's
    /// code, which goes with it); one is made beside the real machine's
    /// at the next run.
    pub fn forget_jit(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.shadow.jit = None;
        }
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn set_frames(&mut self, frames: u32) {
        self.frames = frames.clamp(1, MAX_FRAMES);
    }

    /// After a real frame: fork `real` and run the frames ahead, with the
    /// inputs it has now. A stop in them is returned (the real machine
    /// will meet it too, that many frames later).
    pub fn run(&mut self, real: &mut Machine) -> Result<(), Stop> {
        let t = Instant::now();
        #[cfg(not(target_arch = "wasm32"))]
        Self::jit_beside(&mut self.shadow, real);
        self.shadow.copy_from(real, &mut self.marks);
        let copied = t.elapsed();
        let r = (0..self.frames).try_for_each(|_| self.shadow.run_frame());
        let s = &mut self.stats;
        s.forks += 1;
        s.copying += copied;
        s.running += t.elapsed() - copied;
        s.copied = self.marks.copied;
        r
    }

    /// The shadow, as last run: the machine whose picture is shown.
    pub fn shadow(&mut self) -> &mut Machine {
        &mut self.shadow
    }
}
