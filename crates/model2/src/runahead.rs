//! Run-ahead: show the game a few frames ahead of where it is, to take
//! away that much of its own input lag (docs/play.md, "Run-ahead").
//!
//! After each real frame, a second machine (the *shadow*) takes the real
//! one's state and runs `frames` more frames with the same inputs; the
//! front end draws the shadow's last frame. A game that shows an input
//! `L` frames after reading it then shows it `L - frames` frames after,
//! as long as `frames` isn't more than `L` (beyond that, what is shown
//! jumps back whenever an input changes the guessed future).
//!
//! The real machine never runs a speculative frame, so nothing has to be
//! restored: its timeline, state hash, sound, EEPROM and save states are
//! exactly as without run-ahead, whenever a front end looks at them.
//! (Saving one machine, running it ahead and loading it back would leave
//! it off its timeline from the frames ahead until the restore, which the
//! drawing needs to come after; every save, pause and EEPROM write would
//! have to know. Two machines cost memory instead, and one copy a frame
//! where that costs a save and a load.) The
//! shadow's own side effects go nowhere: its sound commands are dropped
//! after each frame, and nothing else (EEPROM, drive board, coverage)
//! leaves it, since a front end only draws it. The cost is a copy of the
//! real machine's state per shown frame ([`crate::Machine::copy_from`],
//! memory neither machine wrote since the last copy skipped) and the
//! extra frames, plus a second machine's memory.
//!
//! Smooth motion's in-betweens blend consecutive *shown* frames: the
//! shadow records only the last frame of each run
//! ([`crate::geo::Geometrizer::set_smooth_shown`]), and keeps that record
//! across copies, so its next shown frame blends with it. The real
//! machine's smooth motion is wasted while this runs: a front end can turn
//! it off there.

use crate::bus::CopyMarks;
use crate::geo::Stopwatch;
use crate::Machine;
use i960::cpu::Stop;
use romset::RomSet;
use std::time::Duration;

/// Most frames run ahead.
pub const MAX_FRAMES: u32 = 8;

pub struct RunAhead {
    shadow: Box<Machine>,
    frames: u32,
    marks: CopyMarks,
    /// The real machine's frame count and loads the shown frame was run
    /// ahead from.
    from: Option<(u64, u64)>,
    /// The real machine's loads when `marks` started.
    marks_loads: u64,
    pub stats: Stats,
}

/// What run-ahead has cost so far: forks of the real machine, and host
/// time waiting for the geometrizers' frames in progress (the real
/// machine's, whose state the copy needs: on its own thread it would
/// otherwise run alongside the next frame), copying the state and running
/// the frames ahead (the shadow's geometrizer work on its own thread not
/// counted).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub forks: u64,
    pub waiting: Duration,
    pub copying: Duration,
    pub running: Duration,
    /// Memory bytes the last copy moved.
    pub copied: usize,
}

/// A second machine built before there is a real one to copy, on any
/// thread: building it (and loading its ROM set) is most of what turning
/// run-ahead on costs.
pub struct Spare(Box<Machine>);

// SAFETY: the invariant of `photo::Shadow` (guarded in `lib.rs` by the SAFETY
// note above `Machine` and its test): the only non-`Send` part of a `Machine`
// is the i960's instruction cache, shared with no other machine. This one is
// new: it has not run, has no JIT and no remote geometrizer, and moves whole.
#[allow(unsafe_code)]
unsafe impl Send for Spare {}

impl Spare {
    pub fn new(roms: &RomSet) -> Self {
        Spare(Box::new(Machine::new(roms)))
    }
}

impl RunAhead {
    /// Run-ahead of `frames` (1 to [`MAX_FRAMES`]) for `real`, built from
    /// `roms`, running the way it does ([`Machine::configure_like`]).
    pub fn new(roms: &RomSet, real: &mut Machine, frames: u32) -> Self {
        Self::from_spare(Spare::new(roms), real, frames)
    }

    /// [`RunAhead::new`] with the second machine already built.
    pub fn from_spare(spare: Spare, real: &mut Machine, frames: u32) -> Self {
        let mut shadow = spare.0;
        shadow.configure_like(real);
        RunAhead {
            shadow,
            frames: frames.clamp(1, MAX_FRAMES),
            marks: CopyMarks::default(),
            from: None,
            marks_loads: real.loads(),
            stats: Stats::default(),
        }
    }

    /// Take up again after a while off: `real` has run, loaded or changed
    /// how it runs since. The next [`RunAhead::run`] copies all of it, and
    /// smooth motion starts afresh.
    pub fn resume(&mut self, real: &mut Machine, frames: u32) {
        self.shadow.configure_like(real);
        self.shadow.bus.geo.set_smooth(false);
        self.marks = CopyMarks::default();
        self.marks_loads = real.loads();
        self.from = None;
        self.set_frames(frames);
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn set_frames(&mut self, frames: u32) {
        self.frames = frames.clamp(1, MAX_FRAMES);
    }

    /// Smooth motion for the shown frames (the shadow's geometrizer).
    pub fn set_smooth(&mut self, on: bool) {
        self.shadow.bus.geo.set_smooth(on);
    }

    /// After a real frame: fork `real` and run the frames ahead, with the
    /// inputs it has now. A stop in them is returned (the real machine
    /// will meet it too, that many frames later).
    pub fn run(&mut self, real: &mut Machine) -> Result<(), Stop> {
        let t = Stopwatch::start();
        real.bus.geo.sync();
        self.shadow.bus.geo.sync();
        let waited = t.elapsed();
        // What the last copy skipped may differ after a load into `real`.
        if self.marks_loads != real.loads() {
            self.marks = CopyMarks::default();
            self.marks_loads = real.loads();
        }
        self.from = None;
        self.shadow.copy_from(real, &mut self.marks);
        let copied = t.elapsed();
        for i in 1..=self.frames {
            self.shadow.bus.geo.set_smooth_shown(i == self.frames);
            // The player's cheats hold in the frames ahead as in the real ones.
            self.shadow.bus.apply_holds();
            let r = self.shadow.run_slice(u64::MAX);
            // Speculative sound never plays.
            self.shadow.bus.uart_log.clear();
            r?;
        }
        self.from = Some((real.frames, real.loads()));
        let s = &mut self.stats;
        s.forks += 1;
        s.waiting += waited;
        s.copying += copied - waited;
        s.running += t.elapsed() - copied;
        s.copied = self.marks.copied;
        Ok(())
    }

    /// True if the shadow holds frames run ahead from `real` as it is now
    /// (after [`RunAhead::run`], before `real` runs again or loads).
    pub fn is_ahead_of(&self, real: &Machine) -> bool {
        self.from == Some((real.frames, real.loads()))
    }

    /// The machine to draw: the shadow when it is ahead of `real`, else
    /// `real` itself. For drawing only: anything that saves, loads or runs
    /// takes `real`.
    pub fn shown<'a>(&'a mut self, real: &'a mut Machine) -> &'a mut Machine {
        if self.is_ahead_of(real) {
            &mut self.shadow
        } else {
            real
        }
    }

    /// The shadow, as last run (tests and checks).
    pub fn shadow(&mut self) -> &mut Machine {
        &mut self.shadow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine whose program branches to itself: frames pass.
    fn idling() -> (RomSet, Machine) {
        let game = romset::games::find("topskatr").expect("a game");
        let mut program = vec![0; 0x1000];
        // The start address (the boot record's fourth word), and `b .` there.
        program[12..16].copy_from_slice(&0x100u32.to_le_bytes());
        program[0x100..0x104].copy_from_slice(&0x0800_0000u32.to_le_bytes());
        let roms = RomSet { game, program, chips: vec![Vec::new(); game.files.len()], sources: Vec::new() };
        let m = Machine::new(&roms);
        (roms, m)
    }

    /// One frame of a game that changes RAM, with its run-ahead if on.
    fn frame(m: &mut Machine, ra: Option<&mut RunAhead>, n: u32) {
        m.bus.poke(0x50_0000 + n * 0x404, n + 1, 4);
        m.run_slice(u64::MAX).expect("runs");
        if let Some(ra) = ra {
            ra.run(m).expect("runs ahead");
        }
    }

    #[test]
    fn run_ahead_turned_off_and_on_is_as_if_never_off() {
        let (roms, mut steady) = idling();
        let mut toggled = Machine::new(&roms);
        let mut on = RunAhead::new(&roms, &mut steady, 2);
        let mut again = RunAhead::from_spare(Spare::new(&roms), &mut toggled, 2);
        for n in 0..40 {
            // Off from frame 10 to 30, the game running on.
            let off = (10..30).contains(&n);
            if n == 30 {
                again.resume(&mut toggled, 2);
                assert!(!again.is_ahead_of(&toggled), "nothing run ahead yet");
            }
            frame(&mut steady, Some(&mut on), n);
            frame(&mut toggled, (!off).then_some(&mut again), n);
            if !off {
                assert_eq!(again.shadow().bus.state_hash(), on.shadow().bus.state_hash(), "shown frame {n}");
                assert_eq!(again.shadow().frames, on.shadow().frames);
            }
        }
        assert_eq!(toggled.bus.state_hash(), steady.bus.state_hash());
        assert!(toggled.frames >= 40, "frames passed: {}", toggled.frames);
    }
}
