//! The scout: a second machine of the set, run ahead of the game on a
//! thread of its own, so that the code the game is about to reach is
//! translated before it gets there (docs/jit.md, "The scout").
//!
//! The PowerPC JIT translates a block on the workers once the game has
//! reached it a few times, the interpreter running it meanwhile, so a
//! scene that starts hundreds of new blocks at once (`swtrilgy`'s attract
//! mode's 3D, frame 641) is slow while the workers catch up. From a set's
//! second session the hot-block list translates them ahead; the scout
//! does it in the first. It is a copy of the game's machine (by
//! [`Machine::copy_from`], as run-ahead's shadow is), with a JIT beside
//! the game's that shares its translations
//! (`jit::ppc::PpcJit::scout_beside`): it runs as fast as the host lets
//! it, the attract mode and then a coin, a start and the buttons pressed
//! on a timetable of its own (`script`), and what it translates is in the
//! store when the game reaches the same instructions at the same place.
//! Its translations queue behind every one the game waits for, and the
//! thread runs at a lower priority, so the game never waits on the scout.
//!
//! Nothing the scout does reaches the game: it has its own memory, it
//! writes no saves and makes no sound or pictures, and a translation is
//! taken only for the very instructions it was made from, read from the
//! game's own memory, and run only where the game reaches it (as any
//! block, and as the hot-block list's). Its blocks are noted in the
//! set's hot-block list too.

use crate::{bus::CopyMarks, keys, Machine};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

/// The frames the scout runs (100 s of the game's time; a few seconds of
/// the host's): [`ATTRACT`] of the attract mode, the rest from a coin.
pub const FRAMES: u64 = 6_000;

/// The frame of the scout's coin: 40 s of the attract mode first.
pub const ATTRACT: u64 = 2_400;

/// The scout's controls by frame, counted from where it starts: the
/// attract mode for `attract` frames, then a coin, start pressed every
/// second, and the first four buttons of the cabinet's port in turn
/// every few frames (the controls the games share; a dial stays where
/// the game's was).
pub fn script(attract: u64, frames: u64) -> keys::Keys {
    let held = |name: &str| keys::switch(name).expect("a switch the games share");
    let mut k = vec![(attract, attract + 5, held("coin1"))];
    let mut f = attract + 60;
    while f < frames {
        k.push((f, f + 5, held("start1")));
        f += 60;
    }
    let mut f = attract + 120;
    let mut b = 0;
    while f < frames {
        k.push((f, f + 3, held(["c0", "c1", "c2", "c3"][b % 4])));
        (f, b) = (f + 8, b + 1);
    }
    k
}

/// Whether the player runs a scout: unless `REMODEL_SCOUT=0`, where there
/// are two translation workers or more (a host of five cores or more: on
/// fewer, its frames would take the cores the game's threads need).
pub fn wanted() -> bool {
    std::env::var_os("REMODEL_SCOUT").is_none_or(|v| v != "0") && jit::workers() >= 2
}

/// A scout running (dropped: it stops at its next frame).
pub struct Scout {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<u64>>,
}

impl Scout {
    /// Start a scout of `game` (which must translate on the workers:
    /// `Machine::set_jit` with `background`), from where it is now, for
    /// `frames` frames on `script`. None if the game has no JIT or no
    /// thread could be made.
    pub fn start(game: &mut Machine, frames: u64, script: keys::Keys) -> Option<Scout> {
        let jit = game.jit.as_ref().filter(|j| j.in_background())?.scout_beside(true);
        let mut m = Machine::new(game.bus.roms.clone());
        m.copy_from(game, &mut CopyMarks::default());
        m.jit = Some(Box::new(jit));
        m.idle.on = game.idle.on;
        m.bus.serial.log = None;
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread =
            std::thread::Builder::new().name("jit-scout".into()).spawn(move || run(m, frames, &script, &seen)).ok()?;
        Some(Scout { stop, thread: Some(thread) })
    }

    /// Whether it has run all its frames (or stopped).
    pub fn done(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }

    /// Wait for it to end; the frames it ran.
    pub fn join(mut self) -> u64 {
        self.thread.take().and_then(|t| t.join().ok()).unwrap_or(0)
    }
}

impl Drop for Scout {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The scout's thread: `frames` frames of `m` on `script`, each frame's
/// finished translations put in the store. The frames it ran.
fn run(mut m: Machine, frames: u64, script: &keys::Keys, stop: &AtomicBool) -> u64 {
    jit::lower_priority();
    let (from, idle) = (m.frames, m.bus.inputs.clone());
    let script: keys::Keys = script.iter().map(|&(a, b, k)| (a + from, b.saturating_add(from), k)).collect();
    while m.frames < from + frames && !stop.load(Ordering::Relaxed) {
        keys::apply(&mut m, &idle, &script);
        // A stop (an instruction the board model does not have) ends
        // the scout; the game meets it on its own.
        if m.run_frame().is_err() {
            break;
        }
        if let Some(jit) = m.jit.as_mut() {
            jit.share_finished(&mut m.bus);
        }
    }
    m.frames - from
}
