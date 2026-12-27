//! The output thread: all calls on the device are made here, never on the
//! game's or the window's thread, because an upload can block. It ticks by
//! its own clock, so a stalled game or window stops the force.

use super::backend::{is_lost, is_unplugged, Backend, Caps};
use super::device::Driver;
use super::engine::{Engine, Frame, State, Tune, PULSE_HOLD, PULSE_RAMP};
use super::sender::Sender;
use super::swing::Level;
use super::{Axis, Cause};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_millis(8);
/// How long closing waits for the thread; one stuck in an upload is left (the
/// lease frees the wheel of a player that hangs; whether it does of one that
/// dies is unconfirmed on Windows).
const CLOSE_WAIT: Duration = Duration::from_millis(600);

/// A panic: every thread stops its force and restores.
static PANIC: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// Whether [`stop_all`] was called: nothing plays until reModel is restarted.
pub fn panicked() -> bool {
    PANIC.load(Ordering::SeqCst)
}

/// From the panic and second-signal handlers, best effort.
pub fn stop_all() {
    PANIC.store(true, Ordering::SeqCst);
    if RUNNING.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// What the player tells the thread; it takes the latest.
#[derive(Clone, Default)]
pub struct Inbox {
    pub frame: Option<Frame>,
    /// Counts the game's jumps.
    pub restarts: u32,
    pub paused: bool,
    pub unfocused: bool,
    pub held: Option<Cause>,
    /// Where the swing guard stood in an earlier output of this game.
    pub guard: Level,
    pub tune: Tune,
    /// The push test's pulse: a number of its own, and the push.
    pub pulse: (u32, f32),
    /// The stop step's steady push ([`Engine::hold`]).
    pub hold: Option<(Instant, f32)>,
    pub quit: bool,
    /// The test's screens: the wheel stays taken while the window has the
    /// focus, between its pushes too.
    pub keep: bool,
    /// The steering as the player reads it, -1 to 1 of its turn.
    pub steer: Option<f32>,
    /// How to read that on the device itself.
    pub axis: Option<Axis>,
    /// Test hook: the thread hangs.
    #[cfg(test)]
    pub freeze: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    Open(String),
    /// Unplugged.
    Gone,
    Upload(String),
    /// What was watched went wrong: off, and why.
    Unsafe(&'static str),
    /// A panic, here or elsewhere: no output runs again in this process.
    Panic,
}

/// What became of the test's latest pulse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pushed {
    /// [`Inbox::pulse`]'s number.
    pub number: u32,
    /// The strongest level written while it ran, of full, and the writes.
    pub peak: f32,
    pub uploads: u32,
    /// Why it did not run whole, if it did not.
    pub cut: Option<String>,
    /// Its time is over: the thread pushes no more of it.
    pub done: bool,
}

#[derive(Clone, Default)]
pub struct Report {
    /// Set once the device is open.
    pub caps: Option<Caps>,
    pub state: State,
    /// Where the swing guard stands, once a game frame came.
    pub guard: Option<Level>,
    /// The wheel has been turned enough for a game's force.
    pub armed: bool,
    /// The constant force last sent, of full, right positive.
    pub sent: f32,
    pub centring: f32,
    /// Where the rim is, -1 to 1 of its turn, by the best reading there is.
    pub rim: Option<f32>,
    /// What the last tick's writes took.
    pub upload_us: u64,
    pub failed: Option<Failed>,
    pub push: Option<Pushed>,
    /// Test hook: the thread's ticks so far.
    #[cfg(test)]
    pub ticks: u64,
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Open(e) => write!(f, "could not be opened: {e}"),
            Failed::Gone => f.write_str("unplugged"),
            Failed::Upload(e) => write!(f, "the wheel refused a command: {e}"),
            Failed::Unsafe(why) => write!(f, "off: {why}"),
            Failed::Panic => f.write_str("off: an internal error"),
        }
    }
}

/// The device's thread ends without force, and why: into the log.
fn give_up(report: &Mutex<Report>, why: Failed) {
    println!("wheel force   {why}");
    locked(report).failed = Some(why);
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Output {
    inbox: Arc<Mutex<Inbox>>,
    report: Arc<Mutex<Report>>,
    thread: Option<JoinHandle<()>>,
}

/// The file that says autocentre may have been left on, and what it holds.
pub type Marker = (PathBuf, String);

impl Output {
    pub fn start<B: Backend + 'static>(
        open: impl FnOnce() -> Result<B, String> + Send + 'static,
        driver: Driver,
        tune: Tune,
        marker: Option<Marker>,
    ) -> Output {
        let inbox = Arc::new(Mutex::new(Inbox { tune, ..Inbox::default() }));
        let report = Arc::new(Mutex::new(Report::default()));
        let (i, r) = (inbox.clone(), report.clone());
        RUNNING.fetch_add(1, Ordering::SeqCst);
        let thread = std::thread::Builder::new().name("wheel force".into()).spawn(move || {
            match open() {
                Ok(b) if b.caps().constant && b.caps().effects > 0 => serve(Sender::new(b, driver), &i, &r, marker),
                Ok(_) => give_up(&r, Failed::Open("this wheel offers no constant force".into())),
                Err(e) => give_up(&r, Failed::Open(e)),
            }
            RUNNING.fetch_sub(1, Ordering::SeqCst);
        });
        let thread = match thread {
            Ok(t) => Some(t),
            Err(e) => {
                RUNNING.fetch_sub(1, Ordering::SeqCst);
                give_up(&report, Failed::Open(format!("no thread: {e}")));
                None
            }
        };
        Output { inbox, report, thread }
    }

    pub fn tell(&self, f: impl FnOnce(&mut Inbox)) {
        f(&mut locked(&self.inbox));
    }

    pub fn report(&self) -> Report {
        locked(&self.report).clone()
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.tell(|i| i.quit = true);
        let Some(t) = self.thread.take() else { return };
        let end = Instant::now() + CLOSE_WAIT;
        while !t.is_finished() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(2));
        }
        if t.is_finished() {
            let _ = t.join();
        }
    }
}

/// Refused this long while force is wanted: it is a failure.
const REFUSED: Duration = Duration::from_secs(2);
/// The device itself read a turn this large (-1 to 1) while the player's
/// steering did not move at all, for [`DEAF`]: the steering has stopped
/// arriving.
const TURNED: f32 = 0.1;
const DEAF: Duration = Duration::from_millis(500);

/// [`Failed::Unsafe`]'s reasons.
pub const SILENT: &str = "the steering stopped arriving once reModel took the wheel";
pub const UNREAD: &str = "reModel could no longer read where the wheel is";
/// Reads of a taken wheel failing for this long: it is not watched.
const UNREAD_FOR: Duration = Duration::from_secs(1);
/// With the spring alone playing, a wheel that goes outward by [`OUTWARD`] (of
/// half its turn) without coming back, and is still doing so [`DRIFTING`] after
/// it passed [`DRIFTED`], is being driven there, not centred. (Time spent short
/// of [`DRIFTED`] does not count: a wheel held still there, then turned, is a
/// player's.)
const DRIFTED: f32 = 0.6;
const OUTWARD: f32 = 0.2;
const CAME_BACK: f32 = 0.02;
const DRIFTING: Duration = Duration::from_millis(1500);

/// The spring's run outward: see [`DRIFTED`].
#[derive(Clone, Copy)]
struct Drift {
    right: bool,
    from: f32,
    furthest: f32,
    /// When it passed [`DRIFTED`].
    past: Option<Instant>,
}

impl Drift {
    /// The run carried on with the wheel at `at`, or begun anew there.
    fn on(run: Option<Drift>, at: f32, now: Instant) -> Drift {
        let (right, out) = (at > 0.0, at.abs());
        let run = match run {
            Some(d) if d.right == right && out >= d.furthest - CAME_BACK => {
                Drift { furthest: d.furthest.max(out), ..d }
            }
            _ => Drift { right, from: out, furthest: out, past: None },
        };
        Drift { past: run.past.or((run.furthest >= DRIFTED).then_some(now)), ..run }
    }

    fn driven(self, now: Instant) -> bool {
        self.furthest - self.from >= OUTWARD && self.past.is_some_and(|past| now.duration_since(past) >= DRIFTING)
    }
}

/// Whether the player still hears the steering of a taken wheel.
#[derive(Default)]
pub struct Watch {
    /// The player's and the device's reading when the player's last changed.
    at: Option<(f32, f32)>,
    since: Option<Instant>,
    /// Said in the log that it arrives.
    heard: bool,
}

impl Watch {
    /// True: the steering no longer arrives.
    pub fn deaf(&mut self, player: Option<f32>, device: Option<f32>, now: Instant) -> bool {
        let (Some(p), Some(d)) = (player, device) else {
            *self = Watch::default();
            return false;
        };
        // (At the measured ends the player's stays put while the device's
        // goes on.)
        match self.at {
            Some((was, from)) if was == p && p.abs() < 0.9 => {
                if (d - from).abs() < TURNED {
                    self.since = None;
                    return false;
                }
                let deaf = now.duration_since(*self.since.get_or_insert(now)) >= DEAF;
                if deaf {
                    println!("wheel force   the wheel turned ({from:.2} to {d:.2}) and the steering stayed at {p:.2}");
                }
                deaf
            }
            _ => {
                if self.at.is_some_and(|a| a.0 != p) && !std::mem::replace(&mut self.heard, true) {
                    println!("wheel force   the steering arrives while the wheel is taken");
                }
                (self.at, self.since) = (Some((p, d)), None);
                false
            }
        }
    }
}

/// The device's reading and the player's this far apart, for this long: the
/// device's is not the axis the player steers with (a mapping of the system's
/// between them, say).
const APART: f32 = 0.15;
const APART_FOR: Duration = Duration::from_secs(1);

/// Where the rim is: the device's own reading of this tick while it agrees
/// with the player's, which is a game frame old and has a band of noise taken
/// out of its middle.
#[derive(Default)]
pub struct Rim {
    apart: Option<Instant>,
    /// They did not agree: the player's, for as long as the device is open.
    off: bool,
}

impl Rim {
    pub fn at(&mut self, player: Option<f32>, device: Option<f32>, now: Instant) -> Option<f32> {
        let (Some(p), Some(d)) = (player, device) else { return player };
        if (p - d).abs() < APART {
            self.apart = None;
        } else if !self.off && now.duration_since(*self.apart.get_or_insert(now)) >= APART_FOR {
            self.off = true;
            println!("wheel force   the wheel reads {d:.2} and the steering {p:.2}: going by the steering");
        }
        Some(if self.off { p } else { d })
    }
}

/// Whether an error says the device is no longer there.
fn gone(e: &std::io::Error) -> bool {
    if is_unplugged(e) {
        return true;
    }
    #[cfg(unix)]
    return e.raw_os_error() == Some(libc::ENODEV);
    #[cfg(not(unix))]
    return e.kind() == std::io::ErrorKind::NotFound;
}

/// Play until told to quit or something fails, a panic of our own included,
/// then stop, put autocentre back and close.
fn serve<B: Backend>(mut sender: Sender<B>, inbox: &Mutex<Inbox>, report: &Mutex<Report>, marker: Option<Marker>) {
    let marker = marker.filter(|_| sender.changes_autocentre());
    if let Some((path, text)) = &marker {
        // (Before autocentre is first written.)
        if let Err(e) = std::fs::write(path, text) {
            give_up(report, Failed::Open(format!("{}: {e}", path.display())));
            return;
        }
    }
    locked(report).caps = Some(sender.backend.caps());
    let ran = catch_unwind(AssertUnwindSafe(|| run(&mut sender, inbox, report)));
    // (A panic elsewhere in reModel stops us too: the same notice.)
    let failed = match ran {
        Ok(None) if !PANIC.load(Ordering::SeqCst) => None,
        Ok(Some(f)) => Some(f),
        _ => Some(Failed::Panic),
    };
    if let Some(why) = &failed {
        println!("wheel force   {why}");
    }
    {
        // (Both at once: a failed output is never seen as on.)
        let mut r = locked(report);
        (r.state, r.sent, r.centring) = (State::Off, 0.0, 0.0);
        r.failed = failed;
    }
    let closed = catch_unwind(AssertUnwindSafe(|| sender.close()));
    if let (Ok(Ok(())), Some((path, _))) = (closed, &marker) {
        let _ = std::fs::remove_file(path);
    }
}

/// The ticks; what ended them, if it was a failure.
fn run<B: Backend>(sender: &mut Sender<B>, inbox: &Mutex<Inbox>, report: &Mutex<Report>) -> Option<Failed> {
    let mut engine = Engine::default();
    let (mut restarts, mut pulses, mut framed) = (0, 0, None);
    let (mut watch, mut refused) = (Watch::default(), None::<Instant>);
    let (mut taken, mut unread, mut drift) = (false, None::<Instant>, None::<Drift>);
    let mut rim = Rim::default();
    // (The pulse being followed, from when, and the writes before it.)
    let mut pushing = None::<(Pushed, Instant, u32)>;
    loop {
        let i = locked(inbox).clone();
        if i.quit || PANIC.load(Ordering::SeqCst) {
            return None;
        }
        #[cfg(test)]
        if i.freeze {
            std::thread::sleep(TICK);
            continue;
        }
        let now = Instant::now();
        engine.tune = i.tune;
        engine.guard.own_pull = sender.backend.caps().own_pull;
        engine.held = engine.held.or(i.held);
        engine.unfocused = i.unfocused;
        if std::mem::replace(&mut restarts, i.restarts) != i.restarts {
            engine.restart();
        }
        if let Some(f) = i.frame.filter(|f| framed != Some(f.at)) {
            if framed.replace(f.at).is_none() {
                engine.guard.carry(i.guard);
            }
            engine.frame(f);
        }
        engine.paused = i.paused;
        engine.hold = i.hold;
        if std::mem::replace(&mut pulses, i.pulse.0) != i.pulse.0 {
            engine.pulse(i.pulse.1, now);
            // (One of nothing ends a push; what was seen of it stays.)
            if i.pulse.1 != 0.0 {
                pushing = Some((Pushed { number: i.pulse.0, ..Pushed::default() }, now, sender.uploads));
            }
        }
        let command = engine.tick(now);
        let mut at = i.steer;
        // (A wheel is taken once something is to play. In a game it is then
        // kept through a short silence or a wait: given back and taken again
        // it could jerk. A pause, a lost focus and a stop give it back.)
        let let_go = matches!(command.state, State::Stopped(c) if c != Cause::Silence);
        let want = command.on || (!i.unfocused && (i.keep || (taken && !let_go)));
        let mut wrong = None;
        let mut cut = match command.state {
            State::Stopped(c) => Some(c.text().to_string()),
            _ => None,
        };
        let done = if want {
            match sender.backend.acquire() {
                Ok(()) => {
                    (refused, taken) = (None, true);
                    match sender.backend.position(i.axis.map(|a| a.code)) {
                        Some(Ok(raw)) => {
                            unread = None;
                            let own = i.axis.map_or(raw, |a| a.read(raw));
                            // (In a stall the player's reading goes stale.)
                            if command.state == State::Stopped(Cause::Silence) {
                                watch = Watch::default();
                            } else {
                                if i.axis.is_some() {
                                    at = rim.at(i.steer, Some(own), now);
                                }
                                if watch.deaf(i.steer, Some(own), now) {
                                    wrong = Some(SILENT);
                                }
                            }
                            let alone = command.on
                                && command.push == 0.0
                                && command.centring > 0.0
                                && sender.backend.caps().spring;
                            drift = i.steer.filter(|_| alone).map(|p| Drift::on(drift, p, now));
                            if drift.is_some_and(|d| d.driven(now)) {
                                engine.held = Some(Cause::Drift);
                            }
                        }
                        Some(Err(e)) if gone(&e) => return Some(Failed::Gone),
                        Some(Err(_)) => {
                            (watch, drift) = (Watch::default(), None);
                            if now.duration_since(*unread.get_or_insert(now)) >= UNREAD_FOR {
                                wrong = Some(UNREAD);
                            }
                        }
                        None => {}
                    }
                    if wrong.is_some() || engine.held == Some(Cause::Drift) {
                        sender.stop()
                    } else {
                        sender.apply(&command, now)
                    }
                }
                Err(e) if is_lost(&e) => {
                    cut = Some(e.to_string());
                    // (Not taken yet: fade in once it is.)
                    engine.restart();
                    (watch, drift) = (Watch::default(), None);
                    if now.duration_since(*refused.get_or_insert(now)) >= REFUSED {
                        return Some(Failed::Open(format!("the system will not give reModel the wheel: {e}")));
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else {
            (refused, watch, drift, taken) = (None, Watch::default(), None, false);
            if let_go {
                unread = None;
            }
            sender.apply(&command, now).and(sender.backend.release())
        };
        let done = match done {
            // (Taken from us: stop, and arm and fade in again.)
            Err(e) if is_lost(&e) => {
                cut = Some(e.to_string());
                // (The writes fail as well: what was playing is forgotten.)
                let _ = sender.stop();
                let _ = sender.backend.release();
                engine.disarm();
                (watch, drift, taken) = (Watch::default(), None, false);
                Ok(())
            }
            done => done,
        };
        if let Some(why) = wrong {
            let _ = sender.backend.release();
            return Some(Failed::Unsafe(why));
        }
        let upload_us = now.elapsed().as_micros() as u64;
        if let Some((p, since, before)) = &mut pushing {
            if now.duration_since(*since) < PULSE_RAMP * 2 + PULSE_HOLD {
                p.cut = p.cut.take().or(cut);
                p.peak = p.peak.max(sender.sent().abs());
                p.uploads = sender.uploads - *before;
            } else {
                p.done = true;
            }
        }
        {
            let mut r = locked(report);
            (r.state, r.sent, r.centring, r.upload_us) = (command.state, sender.sent(), command.centring, upload_us);
            r.rim = at;
            (r.guard, r.armed) = (framed.map(|_| engine.guard.level()), engine.armed());
            r.push = pushing.as_ref().map(|p| p.0.clone());
            #[cfg(test)]
            {
                r.ticks += 1;
            }
            // (Taking it may have told more of it.)
            r.caps = Some(sender.backend.caps());
        }
        if let Err(e) = done {
            return Some(if gone(&e) { Failed::Gone } else { Failed::Upload(e.to_string()) });
        }
        std::thread::sleep(TICK);
    }
}
