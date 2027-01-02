//! Steering wheel force feedback (issue #25, docs/force-feedback.md section
//! 8): `indy500`, and as previews the games of [`games`], on Linux (evdev)
//! and, experimental, on Windows (DirectInput); off until the wheel has
//! passed the push test. The player (`main.rs`) calls [`Force`]; nothing here touches
//! emulation.

// (macOS has no device to drive; the rest still builds and is tested.)
#![cfg_attr(target_os = "macos", allow(dead_code))]

mod backend;
mod cli;
mod device;
#[cfg(any(windows, test))]
mod directinput;
mod drive_board;
mod engine;
#[cfg(target_os = "linux")]
mod evdev;
mod feel;
pub mod games;
mod guard;
mod output;
mod push_test;
mod range_gate;
#[cfg(test)]
mod ride_tests;
pub mod run;
mod screens;
mod sender;
#[cfg(test)]
mod sim;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(all(test, target_os = "linux"))]
mod virtual_tests;

pub use backend::of_range;
pub use backend::{Backend, Caps};
pub use cli::{run_cli, FLAG as TEST_FLAG};
pub use device::{classify, classify_on, Driver, Refusal, Saved, Stop};
pub use engine::{Cause, Limits, State, PULSE_FIRST, PULSE_MAX};
pub use output::stop_all;
pub use push_test::Side;
pub use range_gate::{range_unknown, RANGE_TEXT};
pub use run::{Push, Seen as Saw, Stage, WARNING};
pub use screens::{Ended, Offer, Why};

use crate::joy::Joy;
use engine::Frame;
use games::{Asks, Game, Listener};
pub use guard::Cut;
use model2::wheel_board::Commands;
use output::{Failed, Output};
use romset::bindings::joy::DeviceKey;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Stops the force until reModel is restarted.
pub const STOP_KEY: winit::keyboard::KeyCode = winit::keyboard::KeyCode::F10;
/// Two alike cannot be told apart, so neither gets force.
const NOT_X: &str = "on Windows the steering must be on the wheel's first axis (X)";
const TWINS: &str = "two wheels of this kind are connected: unplug one";
/// The game with wheel force that is no preview.
pub const GAME: &str = "indy500";
/// A wheel whose rotation the player has not said is taken to turn this far:
/// the arming then asks for more, not less.
const ROTATION_UNKNOWN: u16 = 270;
/// To the push test it turns this far: a small turn then counts as one.
const ROTATION_UNKNOWN_WIDE: u16 = 900;
/// Left beside `devices.txt` while autocentre may be on.
pub const MARKER: &str = "wheel-autocentre";

/// How the steering axis' own values are read: by its calibration, with
/// neither its noise band nor the player's tuning, so that nothing is lost
/// near the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// The system's number for it.
    pub code: u16,
    /// Its ends and centre, of its own range.
    pub min: f32,
    pub max: f32,
    pub centre: f32,
    pub inverted: bool,
}

impl Axis {
    /// -1 to 1 of its turn, right positive as the game has it.
    fn read(&self, raw: f32) -> f32 {
        let out = raw - self.centre;
        let v = if out > 0.0 { out / (self.max - self.centre) } else { out / (self.centre - self.min) };
        let v = v.clamp(-1.0, 1.0);
        if self.inverted {
            -v
        } else {
            v
        }
    }
}

/// The named device that steers player 1, as the player reads it.
#[derive(Clone, Debug)]
pub struct Steering {
    /// Its number in `joy`.
    pub id: usize,
    pub name: String,
    pub usb: Option<(u16, u16)>,
    pub rotation: Option<u16>,
    /// Its degrees that are the game's full lock (`WheelTuning::lock`).
    pub lock: u16,
    pub saved: Saved,
    /// The steering axis' ends and centre were measured.
    pub calibrated: bool,
    /// Its steering axis, -1 to 1 of its whole turn; None: nothing read yet.
    pub position: Option<f32>,
    /// To read that axis on the device itself, once it is calibrated.
    pub axis: Option<Axis>,
    /// Its event device.
    pub path: Option<PathBuf>,
    /// Another device of the same model is connected.
    pub twins: bool,
}

impl Steering {
    /// DirectInput is read for its X axis only (`directinput.rs`), and
    /// this wheel steers by another: its force could not be watched. (That
    /// number 0 is X on every wheel is unconfirmed.)
    pub(crate) fn not_x(&self, windows: bool) -> bool {
        windows && self.axis.is_none_or(|a| a.code != 0)
    }

    pub fn degrees(&self) -> Option<f32> {
        self.turned(ROTATION_UNKNOWN)
    }

    /// The same, a wheel of unknown rotation taken to turn far.
    pub fn wide_degrees(&self) -> Option<f32> {
        self.turned(ROTATION_UNKNOWN_WIDE)
    }

    /// The game's steps from the centre to the end of the axis, as
    /// [`crate::joy::Joy::axis`] has the game's wheel: a wheel whose turn is
    /// not known is the game's lock and no more.
    pub fn steps(&self) -> f32 {
        feel::LOCK_STEPS * crate::joy::range::scale(self.rotation, self.lock)
    }

    fn turned(&self, unknown: u16) -> Option<f32> {
        self.position.map(|p| p * f32::from(self.rotation.unwrap_or(unknown)) / 2.0)
    }
}

/// The last game frame's state, for the screens.
#[derive(Clone, Default)]
#[allow(dead_code)]
pub struct Status {
    /// The steering device, if a named one is bound.
    pub device: Option<String>,
    /// Why this wheel has no force.
    pub refusal: Option<String>,
    /// Why the wheel could not be opened for force.
    pub failed: Option<String>,
    /// Why the force is cut for the moment ([`guard`]).
    pub cut: Option<Cut>,
    /// Its settings and whether it passed the push test.
    pub saved: Saved,
    /// The stop key or an error holds the force off.
    pub held: Option<Cause>,
    pub state: State,
    /// The effects it offers, once open.
    pub caps: Option<Caps>,
    /// What is being sent, of full.
    pub force: f32,
}

/// Whether somebody is driving: a pedal held or moved, or a button, within the
/// last minute of the game. Not the steering: our own force can turn that.
#[derive(Default)]
pub struct Presence {
    /// The pedals and the buttons as they last changed, and the frames since.
    pedals: Vec<u8>,
    buttons: [u8; 4],
    quiet: u32,
}

/// A minute of the game's 57.5 frames a second.
const AWAY_FRAMES: u32 = 60 * 575 / 10;
/// A pedal this far from its rest is held, and one that moves by so much is moved.
const HELD: u8 = 16;
const MOVED: u8 = 3;

impl Presence {
    /// Once a frame: where each pedal is and rests, and the button ports.
    pub fn frame(&mut self, pedals: impl Iterator<Item = (u8, u8)>, buttons: [u8; 4]) -> bool {
        let mut here = self.buttons != buttons;
        self.buttons = buttons;
        for (i, (at, rest)) in pedals.enumerate() {
            if self.pedals.len() == i {
                self.pedals.push(at);
            }
            here |= at.abs_diff(rest) >= HELD || at.abs_diff(self.pedals[i]) >= MOVED;
            if at.abs_diff(self.pedals[i]) >= MOVED {
                self.pedals[i] = at;
            }
        }
        self.quiet = if here { 0 } else { self.quiet.saturating_add(1) };
        self.quiet < AWAY_FRAMES
    }
}

/// A game's frame, as either board's player has it, for [`Force::game_frame`].
pub struct GameFrame<'a> {
    /// The set being played.
    pub set: &'a str,
    pub number: u64,
    pub proto: romset::FfProtocol,
    /// What it sent its drive board.
    pub sent: &'a [u8],
    /// What the machine's own steering board was told, if it has one.
    pub machine: Option<&'a Commands>,
    /// Where each pedal is and rests, and the button ports.
    pub pedals: &'a [(u8, u8)],
    pub buttons: [u8; 4],
}

/// The named device that `b`'s steering is bound to, by the game's own lines
/// or its kind of cabinet's.
fn bound(joy: &Joy, b: &romset::Bindings) -> Option<(DeviceKey, crate::joy::source::Id, Steering)> {
    let i = b.controls().analogs.iter().position(|a| a.steering)?;
    b.joy_for(romset::bindings::Slot::Axis(i)).iter().find_map(|t| joy.wheel_of(t).map(|(id, s)| (t.device, id, s)))
}

/// [`bound`], with its event device.
pub fn find(joy: &Joy, b: &romset::Bindings, gilrs: &gilrs::Gilrs) -> Option<(DeviceKey, Steering)> {
    let (key, id, mut s) = bound(joy, b)?;
    s.path = gilrs.gamepads().find(|g| usize::from(g.0) == id).and_then(|g| path_of(&g.1));
    Some((key, s))
}

/// What a pad is opened by for force: its event device on Linux; on Windows
/// DirectInput goes by vendor and product, so those stand for it.
pub fn path_of(pad: &gilrs::Gamepad<'_>) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        use gilrs::LinuxGamepadExt;
        Some(pad.devpath().to_path_buf())
    }
    #[cfg(windows)]
    {
        pad.vendor_id().zip(pad.product_id()).map(|(v, p)| format!("dinput:{v:04x}:{p:04x}").into())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = pad;
        None
    }
}

/// Whether this system has wheel force at all.
pub const fn supported() -> bool {
    cfg!(force_feedback)
}

/// The player's window: Windows takes the wheel for one.
pub fn set_window(window: &winit::window::Window) {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) {
            directinput::win::set_window(h.hwnd.get());
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// What keeps a wheel from having force, or how its driver is spoken to.
fn allowed(cli: Option<bool>, s: &Steering) -> Result<Driver, Option<String>> {
    // (Not asked for: nothing is said.)
    if !cli.unwrap_or(s.saved.on) {
        return Err(None);
    }
    if !supported() {
        return Err(Some("not supported on this system yet".into()));
    }
    let driver = classify(s.usb).map_err(|e| Some(e.to_string()))?;
    if s.twins {
        return Err(Some(TWINS.into()));
    }
    if !s.calibrated {
        return Err(Some("set the wheel's steering up first (Settings > Controls)".into()));
    }
    if s.not_x(cfg!(windows)) {
        return Err(Some(NOT_X.into()));
    }
    if range_unknown(s) {
        return Err(Some(RANGE_TEXT.into()));
    }
    if !s.saved.tested {
        return Err(Some("do the test first: Settings > Controls > Wheel force".into()));
    }
    Ok(driver)
}

/// Open `path` for force, if it is still the allowed wheel `usb` it was taken
/// to be: a path can be another device's by now.
fn open(path: &Path, usb: (u16, u16)) -> Result<Box<dyn Backend>, String> {
    #[cfg(target_os = "linux")]
    {
        let e = evdev::Evdev::open(path)?;
        let found = e.usb();
        if found != usb || classify(Some(found)).is_err() {
            let (v, p) = found;
            return Err(format!("{} is {v:04x}:{p:04x}, not the wheel: not used", path.display()));
        }
        Ok(Box::new(e))
    }
    #[cfg(windows)]
    {
        let _ = path;
        classify(Some(usb)).map_err(|e| e.to_string())?;
        Ok(Box::new(directinput::win::open(usb)?))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (path, usb);
        Err("not supported on this system yet".into())
    }
}

impl Backend for Box<dyn Backend> {
    fn caps(&self) -> Caps {
        (**self).caps()
    }
    fn upload(&mut self, p: backend::Params) -> std::io::Result<()> {
        (**self).upload(p)
    }
    fn play(&mut self, e: backend::Effect) -> std::io::Result<()> {
        (**self).play(e)
    }
    fn stop(&mut self, e: backend::Effect) -> std::io::Result<()> {
        (**self).stop(e)
    }
    fn autocentre(&mut self, value: u16) -> std::io::Result<()> {
        (**self).autocentre(value)
    }
    fn acquire(&mut self) -> std::io::Result<()> {
        (**self).acquire()
    }
    fn release(&mut self) -> std::io::Result<()> {
        (**self).release()
    }
    fn position(&mut self, code: Option<u16>) -> Option<std::io::Result<f32>> {
        (**self).position(code)
    }
    fn put_back(&mut self) -> std::io::Result<()> {
        (**self).put_back()
    }
    fn turns_autocentre_off(&self) -> bool {
        (**self).turns_autocentre_off()
    }
    fn restore(&mut self, default: u16) -> std::io::Result<()> {
        (**self).restore(default)
    }
}

type Open = Box<dyn FnOnce() -> Result<Box<dyn Backend>, String> + Send>;
type Opener = Box<dyn Fn(&Path, (u16, u16)) -> Open>;

/// The longest quitting waits for the device's threads.
const SHUT_WITHIN: Duration = Duration::from_millis(1200);

/// A backend that is counted while it lives.
struct Counted {
    inner: Box<dyn Backend>,
    // (Dropped after the device is closed.)
    _busy: Busy,
}

struct Busy(Arc<AtomicUsize>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `open`, counted in `busy` from now until its device is dropped.
fn counted(open: Open, busy: &Arc<AtomicUsize>) -> Open {
    busy.fetch_add(1, Ordering::SeqCst);
    let busy = Busy(busy.clone());
    Box::new(move || Ok(Box::new(Counted { inner: open()?, _busy: busy })))
}

impl Backend for Counted {
    fn caps(&self) -> Caps {
        self.inner.caps()
    }
    fn upload(&mut self, p: backend::Params) -> std::io::Result<()> {
        self.inner.upload(p)
    }
    fn play(&mut self, e: backend::Effect) -> std::io::Result<()> {
        self.inner.play(e)
    }
    fn stop(&mut self, e: backend::Effect) -> std::io::Result<()> {
        self.inner.stop(e)
    }
    fn autocentre(&mut self, value: u16) -> std::io::Result<()> {
        self.inner.autocentre(value)
    }
    fn acquire(&mut self) -> std::io::Result<()> {
        self.inner.acquire()
    }
    fn release(&mut self) -> std::io::Result<()> {
        self.inner.release()
    }
    fn position(&mut self, code: Option<u16>) -> Option<std::io::Result<f32>> {
        self.inner.position(code)
    }
    fn put_back(&mut self) -> std::io::Result<()> {
        self.inner.put_back()
    }
    fn turns_autocentre_off(&self) -> bool {
        self.inner.turns_autocentre_off()
    }
    fn restore(&mut self, default: u16) -> std::io::Result<()> {
        self.inner.restore(default)
    }
}

/// The marker to write in `data` for the wheel `usb`.
fn marker_in(data: Option<&Path>, (v, p): (u16, u16)) -> Option<output::Marker> {
    data.map(|d| (d.join(MARKER), format!("{v:04x}:{p:04x}")))
}

/// A game being played.
#[derive(Default)]
struct Playing {
    game: Option<&'static Game>,
    listener: Listener,
    out: Option<(PathBuf, Output)>,
    number: Option<u64>,
    restarts: u32,
    /// A path that could not be opened, not tried again until the game has
    /// been paused.
    failed: Option<PathBuf>,
    /// Why, and the last reason put on screen.
    why: Option<String>,
    told: Option<String>,
    paused: bool,
    /// What was last said, so it is said once.
    said: String,
    /// The path "on" was last said of.
    on: Option<PathBuf>,
    /// Why the force was cut a frame ago, and what was put on screen of that.
    cut: Option<Cut>,
    cuts_told: [bool; 2],
    /// The ticks were too slow, and it was said.
    slow: bool,
    /// The wheel and its stop input, as of the last frame.
    wheel: Option<(usize, Stop)>,
    /// What the log last said of this game's force, and whether its first
    /// force was logged.
    logged: String,
    sent_logged: bool,
    name: String,
}

/// The player's wheel force.
pub struct Force {
    /// `--wheel-force`: over the wheel's own setting.
    pub cli: Option<bool>,
    /// Where [`MARKER`] goes; None: nowhere (tests).
    data: Option<PathBuf>,
    /// The wheel a killed run's marker names, until it is seen to.
    marked: Option<(u16, u16)>,
    /// Restoring it: a new output waits, so its own marker is not removed.
    restoring: Option<std::thread::JoinHandle<()>>,
    held: Option<Cause>,
    /// The window has said it has the focus.
    focused: bool,
    /// An internal error: no force until reModel is restarted.
    broken: bool,
    stopped_by: Stop,
    /// For the player to see on screen.
    notice: Option<String>,
    playing: Option<Playing>,
    status: Status,
    open: Opener,
    /// What the screens see (`screens.rs`).
    screens: screens::Screens,
    /// Devices being opened or held, on their threads.
    busy: Arc<AtomicUsize>,
    /// Whether the player has gone.
    pub presence: Presence,
}

impl Default for Force {
    fn default() -> Self {
        Force {
            cli: None,
            data: None,
            marked: None,
            restoring: None,
            held: None,
            focused: false,
            broken: false,
            stopped_by: Stop::F10,
            notice: None,
            playing: None,
            status: Status::default(),
            screens: Default::default(),
            busy: Arc::default(),
            presence: Presence::default(),
            open: Box::new(|path, usb| {
                let path = path.to_path_buf();
                Box::new(move || open(&path, usb))
            }),
        }
    }
}

impl Force {
    /// The inputs come from a script or a recording: no wheel is opened, for a
    /// game's force or for the push test.
    pub fn scripted(&mut self) {
        self.open = Box::new(|_, _| Box::new(|| Err("the inputs are played back, so nobody may be there".into())));
    }

    /// Devices being opened or held.
    #[cfg(test)]
    pub fn busy(&self) -> usize {
        self.busy.load(Ordering::SeqCst)
    }

    /// Whether a game is being listened to.
    pub fn active(&self) -> bool {
        self.playing.is_some()
    }

    /// A game that has wheel force started (not a preview, a link or a
    /// network game, or `--fast`).
    pub fn start(&mut self, game: &'static Game) {
        self.playing = Some(Playing { game: Some(game), ..Playing::default() });
    }

    /// Another game: a runaway in the last one holds the force off no longer.
    pub fn next_game(&mut self) {
        self.held = self.held.filter(|&c| c != Cause::Runaway);
    }

    /// The game was left: stop, restore and close.
    pub fn leave(&mut self) {
        self.playing = None;
        self.listen(false);
        self.status = Status { held: self.held, ..Status::default() };
    }

    /// The game being played.
    pub fn game(&self) -> Option<&'static Game> {
        self.playing.as_ref().and_then(|p| p.game)
    }

    /// What the game asks of the wheel after a frame in which it sent `sent`,
    /// or told the steering board the machine has.
    pub fn hear(&mut self, proto: romset::FfProtocol, sent: &[u8], machine: Option<&Commands>) -> Asks {
        let Some(p) = &mut self.playing else { return Asks::default() };
        p.game.map(|g| p.listener.frame(g, proto, sent, machine)).unwrap_or_default()
    }

    /// A device is open for force (the stop key then has something to stop).
    pub fn live(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.out.is_some())
    }

    /// Paused, in a menu, photo mode, or a state loading.
    pub fn pause(&mut self) {
        if let Some(p) = &mut self.playing {
            p.paused = true;
        }
        self.tell(|i| i.paused = true);
    }

    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
        self.tell(|i| i.unfocused = !focused);
    }

    /// What to show on screen, once.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// Whether the wheel `usb`, with `on` its saved setting, has force: it
    /// then gets no pad rumble.
    pub fn has_wheel(&self, usb: (u16, u16), on: bool) -> bool {
        classify(Some(usb)).is_ok() && self.cli.unwrap_or(on)
    }

    #[cfg(test)]
    pub fn stop_key(&mut self) {
        self.stop_by(self.stop_input());
    }

    /// The input the force was last stopped with.
    pub fn stopped_by(&self) -> Stop {
        self.stopped_by
    }

    /// Stop with `by`, F10 or the player's own: off until reModel is
    /// restarted (or [`Force::resume`]).
    pub fn stop_by(&mut self, by: Stop) {
        // (An error's hold is not turned into one the player can lift.)
        if self.held == Some(Cause::Error) || self.broken() {
            self.notice = Some("Wheel force is off until reModel is restarted.".into());
            return;
        }
        self.stopped_by = by;
        let stop = by.name();
        self.notice = Some(format!("Wheel force stopped with {stop}. To have it back: pause, then Wheel force."));
        self.held = Some(Cause::Key);
        self.status.held = self.held;
        self.tell(|i| i.held = Some(Cause::Key));
    }

    /// Turn force on again after the stop key, a runaway or an error.
    pub fn resume(&mut self) {
        if self.broken() {
            return;
        }
        self.held = None;
        self.status.held = None;
        // (A new output: it arms and ramps afresh.)
        if let Some(p) = &mut self.playing {
            (p.out, p.failed, p.on) = (None, None, None);
        }
    }

    /// An error holds the force off until reModel is restarted.
    pub fn held_off(&self) -> bool {
        self.held == Some(Cause::Error) || self.broken()
    }

    /// After an internal error nothing can be turned on again in this run.
    pub fn broken(&self) -> bool {
        self.broken || output::panicked()
    }

    fn forget_failure(&mut self) {
        self.status.failed = None;
        if let Some(p) = &mut self.playing {
            (p.failed, p.why, p.told) = (None, None, None);
        }
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    fn tell(&self, f: impl FnOnce(&mut output::Inbox)) {
        if let Some((_, out)) = self.playing.as_ref().and_then(|p| p.out.as_ref()) {
            out.tell(f);
        }
    }

    /// Once after each game frame: all there is to do with it ([`Force::hear`],
    /// whether it is driven and by someone who is there, [`Force::frame`]).
    /// `peek`: the game's RAM.
    pub fn game_frame(
        &mut self,
        f: &GameFrame,
        peek: impl Fn(u32, usize) -> Option<u32>,
        steering: Option<&Steering>,
    ) -> Option<String> {
        let asks = self.hear(f.proto, f.sent, f.machine);
        let driven = self.game().is_some() && Game::driven(f.set, peek);
        let present = self.presence.frame(f.pedals.iter().copied(), f.buttons);
        self.frame(f.number, asks, (driven, present), steering)
    }

    /// The next frame does not follow the last (a reset, a state loaded): the
    /// force fades in anew, as after a frame number that jumps.
    pub fn restarted(&mut self) {
        if let Some(p) = &mut self.playing {
            p.number = Some(u64::MAX - 1);
        }
    }

    /// Once after each game frame: its number, what the game asks of the wheel
    /// ([`Force::hear`]), whether it is being driven and by someone who is there
    /// ([`Presence`]), and the steering device.
    /// Returns the fields for the `--ff-log` line, if a device is open.
    pub fn frame(
        &mut self,
        number: u64,
        asks: impl Into<Asks>,
        (driven, present): (bool, bool),
        steering: Option<&Steering>,
    ) -> Option<String> {
        let asks = asks.into();
        let self_run = self.screens.run.is_some();
        let Force { cli, data, held, focused, notice, playing, status, open, restoring, broken, busy, .. } = self;
        let p = playing.as_mut()?;
        // (The screens' first run has the wheel to itself.)
        if self_run {
            p.out = None;
            return None;
        }
        if let Some(s) = steering {
            p.wheel = Some((s.id, s.saved.stop));
            p.name.clone_from(&s.name);
        }
        // (After a pause, a wheel that would not open is tried again.)
        if std::mem::take(&mut p.paused) {
            p.failed = None;
        }
        let jumped = p.number.replace(number).is_some_and(|n| n + 1 != number);
        p.restarts += u32::from(jumped);
        if jumped {
            p.listener = Listener::default();
        }

        let wanted = |s: &Steering| p.game.is_none_or(|g| s.saved.previews.allow(g));
        let wheel = steering.map(|s| (s, if wanted(s) { allowed(*cli, s) } else { Err(None) }));
        let want = match &wheel {
            Some((s, Ok(driver))) => s.path.as_ref().map(|path| (*s, *driver, path.clone())),
            _ => None,
        };
        let refusal = match &wheel {
            Some((_, Err(why))) => why.clone(),
            _ => None,
        };
        let unplugged = |name: &str| {
            format!("{name} unplugged. Wheel force is off. Plugged in again, it fades back in once you drive.")
        };
        if steering.is_none() && p.on.take().is_some() {
            *notice = Some(unplugged(&p.name));
        }
        if p.out.as_ref().map(|o| &o.0) != want.as_ref().map(|w| &w.2) {
            p.out = None;
            if let Some((s, driver, path)) = want.clone().filter(|w| held.is_none() && p.failed.as_ref() != Some(&w.2))
            {
                let marker = s.usb.and_then(|usb| marker_in(data.as_deref(), usb));
                let (open, restoring) = (counted(open(&path, s.usb.unwrap_or_default()), busy), restoring.take());
                let open = move || {
                    if let Some(r) = restoring {
                        let _ = r.join();
                    }
                    open()
                };
                let out = Output::start(open, driver, s.saved.tune(), marker);
                out.tell(|i| i.unfocused = !*focused);
                p.out = Some((path, out));
            }
        }
        let mut said = refusal.clone().map(|w| format!("off: {w}"));
        if wheel.is_none() && *cli == Some(true) {
            said = Some("off: no wheel is set up on the game's steering".into());
        }
        let mut report = None;
        let mut fields = None;
        if let (Some((path, out)), Some((s, _, _))) = (&p.out, &want) {
            let frame = Frame { at: Instant::now(), asks, wheel: s.degrees(), steps: s.steps(), driven, present };
            let (tune, restarts) = (s.saved.tune(), p.restarts);
            out.tell(|i| {
                i.frame = Some(frame);
                (i.steer, i.axis) = (s.position, s.axis);
                (i.paused, i.tune, i.restarts) = (false, tune, restarts);
            });
            let r = out.report();
            if r.caps.is_some() && r.failed.is_none() && p.on.as_ref() != Some(path) {
                println!("wheel force   on {}", s.name);
                p.on = Some(path.clone());
            }
            match &r.failed {
                Some(Failed::Open(e)) => {
                    said = Some(format!("off: {e}"));
                    p.why = Some(e.clone());
                    if p.told.as_ref() != Some(e) {
                        *notice = Some(open_notice(e));
                        p.told = Some(e.clone());
                    }
                    p.failed = Some(path.clone());
                    p.out = None;
                }
                Some(Failed::Gone) => {
                    // (Plugged in again it is opened anew, under the same name
                    // too: a new ramp and arming. Still away, the open fails.)
                    said = Some("the wheel was unplugged".into());
                    if p.on.take().is_some() {
                        *notice = Some(unplugged(&p.name));
                    }
                    p.out = None;
                }
                Some(Failed::Upload(e)) => {
                    said = Some(format!("off until reModel is restarted: {e}"));
                    *notice =
                        Some(format!("Wheel force off until reModel is restarted: the wheel refused a command ({e})."));
                    *held = Some(Cause::Error);
                    p.out = None;
                }
                Some(Failed::Unsafe(why)) => {
                    said = Some(format!("off until reModel is restarted: {why}"));
                    *notice = Some(format!("Wheel force off until reModel is restarted: {why}. Please report it."));
                    *held = Some(Cause::Error);
                    p.out = None;
                }
                Some(Failed::Panic) => {
                    said = Some("off until reModel is restarted: an internal error".into());
                    *notice =
                        Some("Wheel force off: reModel had an internal error. Restart reModel to have it back.".into());
                    (*held, *broken) = (Some(Cause::Error), true);
                    p.out = None;
                }
                None => {
                    if r.caps.is_some() {
                        (p.why, p.told) = (None, None);
                    }
                    if let Some(why) = r.cut.filter(|_| r.cut != p.cut) {
                        let text = cut_notice(why);
                        run::note(&format!("game: {text}"));
                        // (Once each in a game: the page and the log have the rest.)
                        if !std::mem::replace(&mut p.cuts_told[why as usize], true) {
                            *notice = Some(text);
                        }
                    }
                    p.cut = r.cut;
                    if let State::Stopped(c @ (Cause::Runaway | Cause::Slow | Cause::Key)) = r.state {
                        said = Some(format!("stopped: {}", c.text()));
                    }
                    if r.state == State::Stopped(Cause::Slow) && !std::mem::replace(&mut p.slow, true) {
                        let text = "Wheel force off: the computer is too slow to watch the wheel. A pause tries again.";
                        *notice = Some(text.into());
                        run::note(&format!("game: {text}"));
                    }
                    if r.state == State::Stopped(Cause::Runaway) && held.is_none() {
                        *held = Some(Cause::Runaway);
                        *notice = Some(RAN_OUT.into());
                        run::note(&format!("game: {RAN_OUT}"));
                    }
                    fields = Some(format!(
                        " wheel={:.3} rim={:.4} driven={} sent={:+.3} cuts={} state={} upload_us={}",
                        s.position.unwrap_or(0.0),
                        r.rim.unwrap_or(0.0),
                        if driven { "yes" } else { "no" },
                        r.sent,
                        r.cuts.map(|n| n.to_string()).join("/"),
                        r.state.text().replace(' ', "-"),
                        r.upload_us,
                    ));
                }
            }
            report = Some(r);
        }
        // (A wheel gone from the list may come back under the same name.)
        if want.is_none() {
            (p.failed, p.why, p.told) = (None, None, None);
        }
        if let Some(said) = said.filter(|s| *s != p.said) {
            println!("wheel force   {said}");
            p.said = said;
        }
        let r = report.unwrap_or_default();
        // (For a report: whether this game has force, and what it waits for.)
        let line = match steering {
            None => Some("no wheel is set up on the steering".to_string()),
            Some(s) if !cli.unwrap_or(s.saved.on) => Some("force is off: turned off in the settings".into()),
            Some(s) if p.game.is_some_and(|g| !s.saved.previews.allow(g)) => {
                Some("force is off: a preview in this game, not turned on".into())
            }
            Some(_) if refusal.is_some() || p.why.is_some() => {
                Some(format!("force is off: {}", refusal.as_deref().or(p.why.as_deref()).unwrap_or_default()))
            }
            Some(_) if held.is_some() => Some("force is off: it was stopped".into()),
            // (Still opening: nothing to say yet.)
            Some(_) if r.caps.is_none() => None,
            Some(s) => {
                let tune = s.saved.tune();
                let waits = match (r.armed, driven) {
                    (false, false) => "waits for the wheel to be turned and the race to run",
                    (false, true) => "waits for the wheel to be turned",
                    (true, false) => "waits for the race to run",
                    (true, true) if r.state == State::Stopped(Cause::Focus) => "waits for the window to be in front",
                    (true, true) if r.state == State::Stopped(Cause::Slow) => {
                        "off until a pause, the ticks were too slow"
                    }
                    (true, true) => "ready",
                };
                let floor = match tune.min {
                    0 => String::new(),
                    min => format!(" (weak forces from {min}%)"),
                };
                Some(format!("force is on, strength {}%{floor}: {waits}", tune.strength))
            }
        };
        if let Some(line) = line.filter(|l| *l != p.logged) {
            run::note(&format!("game: {line}"));
            p.logged = line;
        }
        if driven && r.sent != 0.0 && !std::mem::replace(&mut p.sent_logged, true) {
            // (What was written first is only the start of a ramp.)
            run::note(&format!("game: first force sent: {}", asks.text()));
        }
        *status = Status {
            device: steering.map(|s| s.name.clone()),
            refusal,
            failed: p.why.clone(),
            cut: r.cut,
            saved: steering.map(|s| s.saved).unwrap_or_default(),
            held: *held,
            state: r.state,
            caps: r.caps,
            force: r.sent,
        };
        fields
    }

    fn marker(&self, usb: (u16, u16)) -> Option<output::Marker> {
        marker_in(self.data.as_deref(), usb)
    }

    /// Keep the marker in `data`, and note one a killed run left there.
    pub fn keep_in(&mut self, data: PathBuf) {
        self.marked = std::fs::read_to_string(data.join(MARKER)).ok().and_then(|text| {
            let (v, p) = text.trim().split_once(':')?;
            Some((u16::from_str_radix(v, 16).ok()?, u16::from_str_radix(p, 16).ok()?))
        });
        self.data = Some(data);
    }

    /// Put autocentre back on the marked wheel once `find` has its event
    /// device.
    pub fn restore(&mut self, find: impl FnOnce((u16, u16)) -> Option<PathBuf>) {
        let Some(usb) = self.marked else { return };
        let (Some(data), Ok(driver)) = (self.data.clone(), classify(Some(usb))) else {
            self.marked = None;
            return;
        };
        let Some(path) = find(usb) else { return };
        self.marked = None;
        let open = counted((self.open)(&path, usb), &self.busy);
        self.restoring = Some(std::thread::spawn(move || {
            let done = open().and_then(|mut b| b.restore(driver.autocentre_default()).map_err(|e| e.to_string()));
            match done {
                Ok(()) => {
                    // (On Windows a wheel's own software may not follow.)
                    let done = if cfg!(windows) { "asked for" } else { "restored" };
                    println!("wheel force   autocentre {done} after the last run");
                    let _ = std::fs::remove_file(data.join(MARKER));
                }
                Err(e) => println!("wheel force   could not restore autocentre: {e}"),
            }
        }));
    }
}

/// A failed open as a notice: the reason's first sentence (the page has all of
/// it), so it fits the screen.
fn open_notice(why: &str) -> String {
    let first = why.split(". ").next().unwrap_or(why).trim_end_matches('.');
    let mut rest = first.chars();
    let first: String = rest.next().into_iter().flat_map(char::to_lowercase).chain(rest).collect();
    format!("Wheel force is off: {first}. See Settings > Controls.")
}

/// The second runaway in a game. (Short enough to be read while it shows.)
pub const RAN_OUT: &str = "Wheel force stopped: the wheel ran out to one side twice. To have it back: pause, then \
                           Wheel force. If it pulls the wrong way, redo its test.";

pub fn cut_notice(why: Cut) -> String {
    format!("Wheel force faded out: {}. It comes back once it is turned back.", why.text())
}
