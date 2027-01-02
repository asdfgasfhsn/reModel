//! The hang watchdog (docs/play.md, "Files"): each thread that matters
//! keeps a heartbeat and a stage (a short name for what it is doing,
//! set around anything that can block), and a watchdog thread looks at
//! them twice a second. A thread that should be beating and has not for
//! [`STALL_MS`] gets a `hang` line in `play.log` naming it, its stage and
//! how long, with the other threads' stages; the line repeats every
//! [`REPEAT_MS`] while it lasts, and `hang over` says when it moved again.
//! On Windows the first hang also writes `hang.dmp` (`dump`).
//!
//! A stage costs two relaxed stores and a clock read. A thread waiting by
//! design (the draw thread with nothing queued, the sound thread between
//! commands, the event loop with nothing on screen to redraw) is in an
//! [`idle!`] stage, which is never a hang.

use std::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long a thread may go without a heartbeat before it is stuck.
pub const STALL_MS: u64 = 3000;
/// How often a hang already reported is reported again.
pub const REPEAT_MS: u64 = 5000;
/// How often the watchdog looks.
const TICK: Duration = Duration::from_millis(500);

/// What a thread is doing: a name, and whether it should be beating
/// meanwhile (`counts`) or is waiting for work by design.
pub struct Stage {
    pub name: &'static str,
    pub counts: bool,
}

/// Set a thread's stage to `name`, which must beat again within a few
/// seconds: `watch::run!(watch::MAIN, "emulate")`.
macro_rules! run {
    ($slot:expr, $name:literal) => {
        $slot.set(&$crate::watch::Stage { name: $name, counts: true })
    };
}
/// Set a thread's stage to `name`, a wait with no limit.
macro_rules! idle {
    ($slot:expr, $name:literal) => {
        $slot.set(&$crate::watch::Stage { name: $name, counts: false })
    };
}
pub(crate) use {idle, run};

static NOT_STARTED: Stage = Stage { name: "not started", counts: false };

/// One watched thread's heartbeat.
pub struct Slot {
    name: &'static str,
    stage: AtomicPtr<Stage>,
    /// Milliseconds since [`start`] of the last `set` or `beat`.
    beat: AtomicU64,
}

impl Slot {
    const fn new(name: &'static str) -> Slot {
        Slot { name, stage: AtomicPtr::new(&NOT_STARTED as *const Stage as *mut Stage), beat: AtomicU64::new(0) }
    }

    /// A new stage, and a heartbeat (the stage is the heartbeat: a thread
    /// beats by passing through stages).
    pub fn set(&self, s: &'static Stage) {
        self.stage.store(s as *const Stage as *mut Stage, Relaxed);
        self.beat.store(now_ms(), Relaxed);
    }

    fn snap(&self) -> Snap {
        let beat = self.beat.load(Relaxed);
        // SAFETY: only ever set from a `&'static Stage`.
        let st = unsafe { &*self.stage.load(Relaxed) };
        Snap { name: self.name, stage: st.name, counts: st.counts, beat }
    }
}

/// The main thread: the event loop, input, emulation, the launcher's draw.
pub static MAIN: Slot = Slot::new("main");
/// The draw thread.
pub static DRAW: Slot = Slot::new("draw");
/// The board model's thread, for a board emulated off the main thread
/// (Model 3's).
pub static BOARD: Slot = Slot::new("board");
/// The thread making each picture's draw list off the board model's
/// thread (Model 3's lister).
pub static LISTER: Slot = Slot::new("lister");
/// The audio device's callback (any stream: one beating is enough).
pub static AUDIO: Slot = Slot::new("audio");
/// The sound boards' thread.
pub static SOUND: Slot = Slot::new("sound");
/// The tee threads copying stdout and stderr on (`log`): stuck writing
/// when whatever started the player has stopped reading its output.
pub static OUT: Slot = Slot::new("stdout");
pub static ERR: Slot = Slot::new("stderr");

const ALL: [&Slot; 8] = [&MAIN, &DRAW, &BOARD, &LISTER, &AUDIO, &SOUND, &OUT, &ERR];

/// A thread watched in `slot` for as long as this is kept: started, and
/// idle ("thread ended") once it is dropped, at the thread's end or as a
/// panic unwinds it, so a session closed never reports a hang of its
/// threads and the next one's start where it left them.
pub struct Watched(&'static Slot);

/// Watch the calling thread in `slot` until the guard is dropped.
pub fn watched(slot: &'static Slot) -> Watched {
    run!(slot, "starting");
    Watched(slot)
}

impl Drop for Watched {
    fn drop(&mut self) {
        idle!(self.0, "thread ended");
    }
}

static START: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Streams open: the audio slot counts only while there is one.
static STREAMS: AtomicUsize = AtomicUsize::new(0);

/// An audio stream was made: its callback should beat.
pub fn audio_opened() {
    if STREAMS.fetch_add(1, Relaxed) == 0 {
        run!(AUDIO, "waiting for the first callback");
    }
}

/// An audio stream was dropped.
pub fn audio_closed() {
    if STREAMS.fetch_sub(1, Relaxed) == 1 {
        idle!(AUDIO, "no audio stream");
    }
}

/// What the event loop's wait counts as: a hang if the loop should be
/// getting events (a game or the launcher is drawing and the window has
/// focus), else the wait is by design.
pub fn main_parked(expecting_events: bool) {
    if expecting_events {
        run!(MAIN, "event loop, waiting for the next event");
    } else {
        idle!(MAIN, "event loop, nothing to redraw");
    }
}

/// What a thread says it is doing now (for tests).
#[cfg(test)]
pub fn snap_of(slot: &Slot) -> Snap {
    slot.snap()
}

/// Test aid: `REMODEL_TEST_HANG=main:5` (or `draw:`, `audio:`, `sound:`,
/// `board:`, `lister:`) makes that
/// thread sleep 5 s once, in a stage of its own, to see the watchdog's
/// lines (docs/play.md, "Files"). Costs a flag read otherwise.
pub fn test_hang(slot: &Slot) {
    static WANT: OnceLock<Option<(String, f64)>> = OnceLock::new();
    static DONE: AtomicUsize = AtomicUsize::new(0);
    let want = WANT.get_or_init(|| {
        let v = std::env::var("REMODEL_TEST_HANG").ok()?;
        let (n, s) = v.split_once(':')?;
        Some((n.to_string(), s.parse().ok()?))
    });
    let Some((n, secs)) = want else { return };
    if n == slot.name && DONE.swap(1, Relaxed) == 0 {
        run!(slot, "test hang (REMODEL_TEST_HANG)");
        std::thread::sleep(Duration::from_secs_f64(*secs));
        run!(slot, "after test hang");
    }
}

/// One thread's state at a look.
#[derive(Clone, Copy, Debug)]
pub struct Snap {
    pub name: &'static str,
    pub stage: &'static str,
    pub counts: bool,
    pub beat: u64,
}

/// A thread that was reported stuck and has not moved since.
struct Stuck {
    since: u64,
    stage: &'static str,
    reported: u64,
}

/// What a look found.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// A `hang` line's text (after the label).
    Hang(String),
    /// A `hang over` line's text.
    Over(String),
}

/// The watchdog's memory between looks. Pure: given the time and the
/// snapshots it says what to write (tested with a fake clock).
#[derive(Default)]
pub struct Watch {
    stuck: Vec<Option<Stuck>>,
}

fn secs(ms: u64) -> String {
    format!("{:.1} s", ms as f64 / 1000.0)
}

impl Watch {
    pub fn look(&mut self, now: u64, snaps: &[Snap]) -> Vec<Event> {
        self.stuck.resize_with(snaps.len(), || None);
        let mut out = Vec::new();
        let mut report = false;
        for (s, mem) in snaps.iter().zip(&mut self.stuck) {
            let quiet = now.saturating_sub(s.beat);
            let is_stuck = s.counts && quiet > STALL_MS;
            match (is_stuck, mem.as_mut()) {
                (true, None) => {
                    *mem = Some(Stuck { since: s.beat, stage: s.stage, reported: now });
                    report = true;
                }
                (true, Some(m)) if m.since != s.beat => {
                    // It moved and stuck again between two looks.
                    out.push(Event::Over(format!(
                        "{} moved again after {}",
                        s.name,
                        secs(now.saturating_sub(m.since))
                    )));
                    *mem = Some(Stuck { since: s.beat, stage: s.stage, reported: now });
                    report = true;
                }
                (true, Some(m)) => {
                    if now.saturating_sub(m.reported) >= REPEAT_MS {
                        report = true;
                    }
                }
                (false, Some(m)) => {
                    out.push(Event::Over(format!(
                        "{} moved again after {} (it was in \"{}\")",
                        s.name,
                        secs(now.saturating_sub(m.since)),
                        m.stage
                    )));
                    *mem = None;
                }
                (false, None) => {}
            }
        }
        if report {
            let mut stuck = Vec::new();
            let mut rest = Vec::new();
            for (s, mem) in snaps.iter().zip(&mut self.stuck) {
                if let Some(m) = mem {
                    m.reported = now;
                    stuck.push(format!(
                        "{} has not moved for {}, in \"{}\"",
                        s.name,
                        secs(now.saturating_sub(s.beat)),
                        s.stage
                    ));
                } else if s.stage == NOT_STARTED.name {
                    // A thread of the other board's player (Model 3's
                    // board model's, in a Model 2 game): not listed.
                } else if s.counts {
                    rest.push(format!("{} \"{}\" {} ago", s.name, s.stage, secs(now.saturating_sub(s.beat))));
                } else {
                    rest.push(format!("{} idle (\"{}\")", s.name, s.stage));
                }
            }
            out.push(Event::Hang(format!("{}; others: {}", stuck.join("; "), rest.join(", "))));
        }
        out
    }
}

/// Start the clock and the watchdog thread (once).
pub fn start() {
    START.get_or_init(Instant::now);
    let _ = std::thread::Builder::new().name("watchdog".into()).spawn(|| {
        let mut watch = Watch::default();
        let mut dumped = false;
        loop {
            std::thread::sleep(TICK);
            let snaps: Vec<Snap> = ALL.iter().map(|s| s.snap()).collect();
            for e in watch.look(now_ms(), &snaps) {
                match e {
                    Event::Hang(t) => {
                        crate::log::note(&format!("hang          {t}"));
                        if !dumped {
                            dumped = true;
                            dump();
                        }
                    }
                    Event::Over(t) => crate::log::note(&format!("hang over     {t}")),
                }
            }
        }
    });
}

/// The first hang's minidump, `<data>/hang.dmp` (older one overwritten),
/// with every thread's stack. Windows only.
fn dump() {
    #[cfg(windows)]
    {
        let path = crate::settings::data_dir().join("hang.dmp");
        match crate::log::write_minidump(&path) {
            Ok(n) => crate::log::note(&format!("hang          wrote {} ({} KiB)", path.display(), n / 1024)),
            Err(e) => crate::log::note(&format!("hang          no minidump: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(name: &'static str, stage: &'static str, counts: bool, beat: u64) -> Snap {
        Snap { name, stage, counts, beat }
    }

    #[test]
    fn quiet_threads_are_not_hangs_until_three_seconds() {
        let mut w = Watch::default();
        assert!(w.look(2900, &[snap("main", "frame", true, 0)]).is_empty());
        assert!(w.look(3000, &[snap("main", "frame", true, 0)]).is_empty());
        let e = w.look(3500, &[snap("main", "frame", true, 0)]);
        assert_eq!(e.len(), 1);
        match &e[0] {
            Event::Hang(t) => assert!(t.contains("main has not moved for 3.5 s, in \"frame\""), "{t}"),
            _ => panic!(),
        }
    }

    #[test]
    fn waiting_by_design_is_never_a_hang() {
        let mut w = Watch::default();
        assert!(w.look(60_000, &[snap("draw", "waiting for a job", false, 0)]).is_empty());
    }

    #[test]
    fn repeats_every_five_seconds_then_says_it_is_over() {
        let mut w = Watch::default();
        let stuck = |beat| [snap("main", "wait for draw thread", true, beat), snap("draw", "present", true, 9000)];
        assert_eq!(w.look(3500, &stuck(0)).len(), 1);
        assert!(w.look(4000, &stuck(0)).is_empty());
        assert!(w.look(8000, &stuck(0)).is_empty());
        assert_eq!(w.look(8500, &stuck(0)).len(), 1);
        let e = w.look(10_000, &[snap("main", "frame", true, 9900), snap("draw", "present", true, 9900)]);
        assert_eq!(e.len(), 1);
        match &e[0] {
            Event::Over(t) => {
                assert!(t.contains("main moved again after 10.0 s") && t.contains("wait for draw thread"), "{t}")
            }
            _ => panic!(),
        }
        assert!(w.look(10_500, &[snap("main", "frame", true, 10_400)]).is_empty());
    }

    #[test]
    fn going_idle_ends_a_hang_and_others_are_listed() {
        let mut w = Watch::default();
        let e = w.look(
            5000,
            &[
                snap("main", "emulate", true, 100),
                snap("draw", "waiting for a job", false, 0),
                snap("audio", "in callback", true, 4990),
            ],
        );
        match &e[0] {
            Event::Hang(t) => {
                assert!(t.contains("draw idle") && t.contains("audio \"in callback\" 0.0 s ago"), "{t}");
            }
            _ => panic!(),
        }
        let e = w.look(5500, &[snap("main", "emulate", false, 100)]);
        assert!(matches!(&e[0], Event::Over(_)));
    }

    #[test]
    fn threads_never_started_are_not_listed() {
        let mut w = Watch::default();
        let e = w.look(5000, &[snap("main", "frame", true, 100), snap("board", "not started", false, 0)]);
        match &e[0] {
            Event::Hang(t) => assert!(!t.contains("board"), "{t}"),
            _ => panic!(),
        }
    }

    #[test]
    fn a_watched_thread_is_idle_once_it_ends_or_panics() {
        static S: Slot = Slot::new("t");
        assert_eq!(S.snap().stage, "not started");
        std::thread::spawn(|| {
            let _w = watched(&S);
            assert!(S.snap().counts && S.snap().stage == "starting");
            run!(S, "working");
        })
        .join()
        .unwrap();
        let n = S.snap();
        assert!(!n.counts && n.stage == "thread ended", "{n:?}");
        let r = std::thread::spawn(|| {
            let _w = watched(&S);
            run!(S, "about to fail");
            panic!("a board model's failure");
        })
        .join();
        assert!(r.is_err());
        assert!(!S.snap().counts && S.snap().stage == "thread ended");
    }

    #[test]
    fn stage_set_costs_no_allocation_and_reads_back() {
        let s = Slot::new("t");
        run!(s, "x");
        let n = s.snap();
        assert!(n.counts && n.stage == "x");
        idle!(s, "y");
        assert!(!s.snap().counts);
    }
}
