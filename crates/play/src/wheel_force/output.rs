//! The output thread: all calls on the device are made here, never on the
//! game's or the window's thread, because an upload can block. It ticks by
//! its own clock, so a stalled game or window stops the force.

use super::backend::{is_lost, is_unplugged, Backend, Caps};
use super::device::Driver;
use super::engine::{Engine, Frame, State, Tune};
use super::sender::Sender;
use super::Cause;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_millis(8);
/// How long closing waits for the thread; one stuck in an upload is left (the
/// lease frees the wheel).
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
    /// A swing halved the force earlier in this game.
    pub halved: bool,
    pub tune: Tune,
    /// The push test's pulse: a number of its own, and the push.
    pub pulse: (u32, f32),
    /// The stop step's steady push ([`Engine::hold`]).
    pub hold: Option<(Instant, f32)>,
    pub quit: bool,
    /// The steering as the player reads it, -1 to 1 of its turn.
    pub steer: Option<f32>,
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
    /// The steering stopped arriving once the wheel was taken.
    Silent,
    /// A panic, here or elsewhere: no output runs again in this process.
    Panic,
}

#[derive(Clone, Default)]
pub struct Report {
    /// Set once the device is open.
    pub caps: Option<Caps>,
    pub state: State,
    pub halved: bool,
    /// The constant force last sent, of full, right positive.
    pub sent: f32,
    pub centring: f32,
    /// What the last tick's writes took.
    pub upload_us: u64,
    pub failed: Option<Failed>,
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
                Ok(_) => locked(&r).failed = Some(Failed::Open("this wheel offers no constant force".into())),
                Err(e) => locked(&r).failed = Some(Failed::Open(e)),
            }
            RUNNING.fetch_sub(1, Ordering::SeqCst);
        });
        let thread = match thread {
            Ok(t) => Some(t),
            Err(e) => {
                RUNNING.fetch_sub(1, Ordering::SeqCst);
                locked(&report).failed = Some(Failed::Open(format!("no thread: {e}")));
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
            locked(report).failed = Some(Failed::Open(format!("{}: {e}", path.display())));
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
        engine.held = engine.held.or(i.held);
        engine.halved |= i.halved;
        engine.unfocused = i.unfocused;
        if std::mem::replace(&mut restarts, i.restarts) != i.restarts {
            engine.restart();
        }
        if let Some(f) = i.frame.filter(|f| framed != Some(f.at)) {
            framed = Some(f.at);
            engine.frame(f);
        }
        engine.paused = i.paused;
        engine.hold = i.hold;
        if std::mem::replace(&mut pulses, i.pulse.0) != i.pulse.0 {
            engine.pulse(i.pulse.1, now);
        }
        let command = engine.tick(now);
        // (A wheel is taken only while something is to play.)
        let mut silent = false;
        let done = if command.on {
            match sender.backend.acquire() {
                Ok(()) => {
                    refused = None;
                    silent = watch.deaf(i.steer, sender.backend.position(), now);
                    if silent {
                        sender.stop()
                    } else {
                        sender.apply(&command, now)
                    }
                }
                Err(e) if is_lost(&e) => {
                    // (Not taken yet: fade in once it is.)
                    engine.restart();
                    watch = Watch::default();
                    if now.duration_since(*refused.get_or_insert(now)) >= REFUSED {
                        return Some(Failed::Open(format!("the system will not give reModel the wheel: {e}")));
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else {
            (refused, watch) = (None, Watch::default());
            sender.apply(&command, now).and(sender.backend.release())
        };
        let done = match done {
            // (Taken from us: stop, and arm and fade in again.)
            Err(e) if is_lost(&e) => {
                // (The writes fail as well: what was playing is forgotten.)
                let _ = sender.stop();
                let _ = sender.backend.release();
                engine.disarm();
                watch = Watch::default();
                Ok(())
            }
            done => done,
        };
        if silent {
            let _ = sender.backend.release();
            return Some(Failed::Silent);
        }
        let upload_us = now.elapsed().as_micros() as u64;
        {
            let mut r = locked(report);
            (r.state, r.sent, r.centring, r.upload_us) = (command.state, sender.sent(), command.centring, upload_us);
            r.halved = engine.halved;
        }
        if let Err(e) = done {
            return Some(if gone(&e) { Failed::Gone } else { Failed::Upload(e.to_string()) });
        }
        std::thread::sleep(TICK);
    }
}
