//! Named devices: wheels, pedal sets, levers and any other controller that
//! is not a standard pad, read by the system's own element numbers and
//! bound by them (`romset::bindings::joy`), never by a pad's button names.
//!
//! - [`source`]: devices and raw values, from gilrs, a dump or a test;
//! - [`cal`]: what an axis' values mean, and the calibration that finds out;
//! - [`capture`]: which element the player moved, to bind it;
//! - [`devices`]: `devices.txt`, what is known of each model;
//! - [`place`] and [`which`]: which of two of one model is which.
//!
//! [`Joy`] ties them together and is all the menus call. It knows no window,
//! no clock (what takes time is told it), and of gilrs only [`Joy::names`]. Its polls do
//! nothing when nothing is running, and [`Joy::devices`] and [`Joy::live`]
//! only copy what is held, so all of them can be called every frame.
//!
//! A device is a pad or a named device ([`Class`]), one or the other: a
//! named one is not in `PadHub`, never the pad in use, takes no seat and
//! moves no menu, and does nothing until something is bound to it. It then
//! plays for the player whose input it is bound to.

// The Controls page (stage 1's other half) calls what the player does not yet.
#![cfg_attr(not(test), allow(dead_code))]

pub mod cal;
pub mod capture;
pub mod devices;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod dropped;
mod pass;
pub mod place;
pub mod range;
mod recognise;
pub mod source;
pub mod wheel_steps;
pub mod wheels;
pub mod which;

use crate::controls::{Curve, Response, Tuning};
use cal::{AxisCal, CalPart, CalStep, Calibration, Range};
use capture::{Capture, Got, Want};
use devices::{write_whole, DeviceFile, Told};
use romset::bindings::joy::{DeviceKey, Element, ElementKind, JoyToken, Model, Part};
use romset::bindings::profile::{self, Profile, RoleSlot, Side, Source};
use romset::bindings::Capture as Pressed;
use romset::bindings::{Axis, Input, Slot, Value};
use romset::controls::{AxisUse, RoleKind};
use romset::{Bindings, Cabinet, PadAxis, PadButton, StickDirs};
use source::{Id, SrcEvent};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

/// How a device is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A standard pad, by its buttons' names.
    Pad,
    /// A wheel or other device, by its own element numbers.
    Named,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Pad => "pad",
            Class::Named => "device",
        }
    }
    pub fn parse(s: &str) -> Option<Class> {
        [Class::Pad, Class::Named].into_iter().find(|c| c.name() == s)
    }
}

/// Why something could not be done, for players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoyError(pub String);

impl std::fmt::Display for JoyError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a device still needs from the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setup {
    /// Nothing is bound to it: it does nothing.
    NotSetUp,
    /// Bound, but these parts ("Brake") are not calibrated: an axis with a
    /// guessed calibration, or with none (a pedal then gives nothing).
    Partly(Vec<String>),
    /// Ready to play (a standard pad always is).
    Ready,
    /// The player wants nothing of it ([`Joy::set_ignored`]).
    Ignored,
}

/// Something to tell the player of a device ([`Joy::notice`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub device: DeviceKey,
    pub name: String,
    pub setup: Setup,
}

impl Notice {
    /// In words, `waiting` devices being without a set-up: its name only if
    /// it is the one.
    pub fn text(&self, waiting: u32) -> String {
        match waiting {
            0 | 1 => format!("{} is not set up yet", self.name),
            n => format!("{n} devices are not set up"),
        }
    }
}

/// The system whose rules say what is a controller: this one. (A test run can
/// name another in `REMODEL_TEST_OS`.)
fn rules_os() -> &'static str {
    let here = romset::bindings::joy::this_os();
    #[cfg(test)]
    if let Ok(os) = std::env::var("REMODEL_TEST_OS") {
        return ["linux", "windows", "macos"].into_iter().find(|o| *o == os).unwrap_or(here);
    }
    here
}

/// Whether the player has a page to set a device up on. Once it has, those
/// told before are told once more ([`Told::Early`]).
const PAGE: bool = true;

/// A device as a page lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub key: DeviceKey,
    pub name: String,
    pub usb: Option<(u16, u16)>,
    pub class: Class,
    pub class_override: Option<Class>,
    pub connected: bool,
    /// Every axis it has a calibration for was measured, and it has one.
    pub calibrated: bool,
    pub setup: Setup,
    /// First met in this run (or never yet told of): said once for a model,
    /// and remembered.
    pub new: bool,
    /// Another of the same model is connected: which is which goes by the
    /// order they connected.
    pub twins: bool,
    pub rotation: Option<u16>,
    /// It could be a controller: not a keyboard's or mouse's side interface.
    pub likely: bool,
    /// Its row of the table of known wheels.
    pub listed: Option<&'static wheels::Known>,
    /// A listed device read as a gamepad: offered, and a gamepad until set up.
    pub poses: bool,
    /// It may still be waking under another id: not spoken of yet.
    pub waking: bool,
    /// The axes and buttons it is known to have. (Often not all, or none,
    /// before it is used.)
    pub axes: usize,
    pub buttons: usize,
}

/// One element of a device now.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub element: Element,
    /// "Axis 3", "Button 9": counted from 1 among those seen.
    pub label: String,
    /// None: the system has sent nothing for it yet.
    pub raw: Option<f32>,
    /// Past its calibration (a wheel -1 to 1, else 0 to 1); None without one.
    pub value: Option<f32>,
    pub cal: Option<AxisCal>,
}

/// Where a binding goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every game of the same kind of cabinet as the one whose `Bindings`
    /// are given (`controls/kind-driving.txt` and so on).
    Kind,
    /// The game whose `Bindings` are given.
    Game,
}

/// What is bound: a role of the cabinet's kind (`profile::roles`), or a
/// game's own input by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleRef {
    /// Player 1's, or the cabinet's own.
    Role(RoleKind),
    /// Player 2's.
    P2(RoleKind),
    Input(&'static str),
}

impl RoleRef {
    pub fn of(player: u8, role: RoleKind) -> RoleRef {
        if player > 1 {
            RoleRef::P2(role)
        } else {
            RoleRef::Role(role)
        }
    }

    /// The role, and whose.
    pub fn role(self) -> Option<(u8, RoleKind)> {
        match self {
            RoleRef::Role(r) => Some((1, r)),
            RoleRef::P2(r) => Some((2, r)),
            RoleRef::Input(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub role: RoleRef,
    pub scope: Scope,
}

/// Something to bind.
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Joy(JoyToken),
    /// A key or pad button.
    Input(Input),
    /// A pad's axis.
    PadAxis(Axis),
}

/// How to bind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct How {
    /// Take it from another analog role that has it, rather than say so.
    pub take: bool,
    /// Beside the class' other bindings, rather than in their place.
    pub add: bool,
}

/// Why `bind` did not.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    /// It drives something else already: ask, then bind with `take`.
    Conflict {
        held_by: RoleRef,
        /// "Axis 2 is Gas".
        text: String,
    },
    No(JoyError),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureState {
    /// First it has to be known which of two units is which: a press on the
    /// one asked for answers ([`Joy::who_cancel`]: the order they came in).
    Which(which::WhoAsk),
    /// No capture is running.
    Idle,
    Waiting {
        moving: Option<(DeviceKey, Element, f32)>,
        /// It has moved enough: ask the player to let go of it. A pedal is
        /// bound only once it is back at rest.
        let_go: bool,
        /// It may have been held down at the start: the player should press
        /// it and let go once more.
        again: bool,
    },
    /// Bound (in memory: [`Joy::save`], or the game's own save, keeps it).
    Bound {
        token: JoyToken,
        /// Other axes that moved with it.
        moves_with: Vec<(DeviceKey, Element)>,
    },
    /// Answer with [`Joy::capture_answer`].
    Conflict {
        token: JoyToken,
        held_by: RoleRef,
        text: String,
    },
    /// The device being used was unplugged: its name.
    Lost(String),
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassSel {
    Keyboard,
    Pad,
    Named,
}

/// One class' bindings of a role.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub tokens: Vec<String>,
    pub text: String,
    pub from: Source,
    /// Every named device in it is connected (true for keys and pads).
    pub connected: bool,
}

/// A role as a page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleRow {
    pub role: RoleRef,
    pub label: String,
    /// What this game calls it ("Hold" for button 1); None: not in it.
    pub game_label: Option<String>,
    pub analog: bool,
    /// The game has an input for it.
    pub in_game: bool,
    pub keyboard: Cell,
    pub pad: Cell,
    pub named: Cell,
}

/// A button's keys, or those of one end of an analog ([`Joy::keys`]).
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRow {
    pub role: RoleRef,
    pub side: Side,
    /// What this game calls it.
    pub label: String,
    pub cell: Cell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Ok,
    /// It holds only another system's devices (its name; empty if the file
    /// does not say), which are kept and not used here.
    OtherSystem(String),
    Unreadable(String),
}

/// The player's tuning of a named device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WheelTuning {
    /// Dead zone in percent, and the curve: none and straight unless asked.
    pub dead: u8,
    pub curve: Curve,
    /// Degrees of the wheel, lock to lock, that are the game's full lock.
    pub lock: u16,
}

impl WheelTuning {
    pub const LOCK: std::ops::RangeInclusive<u16> = 90..=1080;
}

impl Default for WheelTuning {
    fn default() -> Self {
        WheelTuning { dead: 0, curve: Curve::Linear, lock: 270 }
    }
}

/// A connected device.
struct Dev {
    id: Id,
    key: DeviceKey,
    name: String,
    usb: Option<(u16, u16)>,
    place: Option<place::Place>,
    auto: Class,
    /// When it came.
    since: Instant,
    raw: BTreeMap<Element, f32>,
    /// The first value each axis sent, and whether the player has used the
    /// device since: a press, or an axis moved an eighth of its range.
    first: BTreeMap<Element, f32>,
    used: bool,
    /// The elements that have sent a value: any other's is the system's word.
    heard: HashSet<Element>,
    /// The least and most each axis sent (for a report).
    reached: BTreeMap<Element, (f32, f32)>,
    /// What it is known to have besides (`Seen::has`).
    has: Vec<Element>,
    /// What a standard pad holds, for the bindings that name it.
    pad: PadState,
    /// What a standard pad holds by its events, for pages that show it
    /// (claimed or not, and past no gate).
    held: Vec<PadButton>,
}

/// A standard pad as the game may see it, read once a frame
/// ([`Joy::feed_pad`]).
#[derive(Default)]
struct PadState {
    /// In `PadAxis::ALL`'s order.
    axes: [f32; 8],
    held: Vec<PadButton>,
    dirs: StickDirs,
}

/// The ends of an axis set by hand, so far.
#[derive(Clone, Copy, Default)]
struct Ends {
    rest: Option<f32>,
    /// A pedal's full; the ends of an axis with a middle.
    full: Option<f32>,
    low: Option<f32>,
    high: Option<f32>,
}

struct Running {
    target: Target,
    capture: Capture,
    /// A result waiting for an answer.
    asked: Option<(Got, RoleRef, String)>,
}

pub struct Joy {
    os: &'static str,
    /// The system whose rules say what is a controller ([`rules_os`]).
    rules: &'static str,
    /// The data folder; None keeps nothing (tests).
    dir: Option<PathBuf>,
    devs: Vec<Dev>,
    file: DeviceFile,
    /// Each kind of cabinet's profile, by its place in `Cabinet::ALL`.
    profiles: [Profile; KINDS],
    states: [FileState; FILES],
    dirty: [bool; FILES],
    /// Each file's text as last read or written, to tell someone else's change.
    seen: [Option<String>; FILES],
    /// Nothing is written: the devices are a replay's, or the changes a test's.
    pub no_write: bool,
    /// The devices gilrs leaves out ([`dropped`]).
    pub dropped: Option<dropped::Dropped>,
    pub ranges: range::Ranges,
    /// What each game's own file binds (`<set>/controls.txt`), by its controls.
    /// With what each does there.
    in_games: BTreeMap<usize, Vec<(JoyToken, String)>>,
    /// What steers, by all of them ([`pass`]).
    steering: pass::Steering,
    /// Models the player was first told of in this run.
    told: HashSet<Model>,
    /// Those used since the start: one plugged in again is still known.
    was_used: HashSet<Model>,
    ends: BTreeMap<(Model, Element), Ends>,
    /// When the capture or calibration running was last polled, and the
    /// ticks since.
    polled: Option<Instant>,
    unpolled: u32,
    capture: Option<Running>,
    /// What is captured goes beside what the role has.
    adding: bool,
    cal: Option<(DeviceKey, wheel_steps::Measuring)>,
    /// Buttons pressed since the game last read, and axes held as buttons
    /// (a little less than half way lets go, so noise there does not flutter).
    taps: HashSet<(DeviceKey, Element)>,
    /// The time as last told, and a gamepad being set up as a wheel
    /// ([`recognise`]).
    clock: Option<Instant>,
    taken: Option<(DeviceKey, Option<Class>)>,
    down: RefCell<HashSet<JoyToken>>,
    /// Buttons and hats that answered something else: not read until let go.
    kept: HashSet<(DeviceKey, Element)>,
    /// Which of several units of a model is which.
    which: which::Which,
}

/// Whether an axis measured as `c` can be bound as `t` to an analog that
/// moves both ways (`steers`: a wheel, a stick) or does not. (A wheel's whole axis is no pedal: that one would be
/// half pressed with the wheel straight; one side of it is.)
fn fits(t: &JoyToken, steers: bool, c: &AxisCal) -> bool {
    c.steers() == steers || !steers && matches!(t.part, Part::Upper | Part::Lower)
}

/// A page that has not polled for this long is gone.
const ABANDONED: std::time::Duration = std::time::Duration::from_secs(5);
const DEVICES: usize = 0;
const KINDS: usize = Cabinet::ALL.len();
/// `devices.txt`, then each kind's profile.
const FILES: usize = 1 + KINDS;
const DEVICES_FILE: &str = "devices.txt";

/// File `i`, in the data folder.
fn file_name(i: usize) -> String {
    match i.checked_sub(1) {
        None => DEVICES_FILE.to_string(),
        Some(k) => format!("controls/kind-{}.txt", Cabinet::ALL[k].slug()),
    }
}

fn index(kind: Cabinet) -> usize {
    Cabinet::ALL.iter().position(|k| *k == kind).expect("every kind is in it")
}

/// The number a button is shown with, from 1 as wheels' makers count. Windows
/// counts from 0 and macOS from 1. Linux gives evdev codes: 288 to 303 are a
/// joystick's first sixteen, and from 704 on it continues at 17 (unconfirmed
/// on a real wheel). Any other code is shown as it is. Files keep the codes.
pub fn button_number(n: u16, os: &str) -> u32 {
    let n32 = u32::from(n);
    match (os, n) {
        ("windows", _) => n32 + 1,
        ("linux", 0x120..=0x12f) => n32 - 0x120 + 1,
        ("linux", 0x2c0..=0x2e7) => n32 - 0x2c0 + 17,
        _ => n32,
    }
}

impl Joy {
    /// Read what is known from the data folder. (Once, at the start: a change
    /// made to the files later is seen when this next saves.)
    pub fn load(dir: PathBuf) -> Joy {
        let mut j = Joy::empty();
        for i in 0..FILES {
            match std::fs::read_to_string(dir.join(file_name(i))) {
                Ok(text) => {
                    j.read(i, &text);
                    j.seen[i] = Some(text);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => j.states[i] = FileState::Unreadable(e.to_string()),
            }
        }
        let ids = romset::games::ALL.iter().map(|g| g.id).chain(romset::variants::all().iter().map(|v| v.id));
        for id in ids {
            let Ok(text) = std::fs::read_to_string(dir.join(id).join("controls.txt")) else { continue };
            let Ok(game) = romset::games::find(id) else { continue };
            j.game_changed(&Bindings::with_overrides(&game.controls, &text, romset::bindings::RESERVED_KEYS));
        }
        // A Model 3 set's own, under `model3/SET/` (`m3::menu::id_of`).
        for e in romset::games::model3::SETS {
            let path = dir.join("model3").join(e.id).join("controls.txt");
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            let controls = romset::games::model3_controls::of(e.id);
            j.game_changed(&Bindings::with_overrides(controls, &text, romset::bindings::RESERVED_KEYS));
        }
        j.look_at_steering();
        j.dir = Some(dir);
        j
    }

    /// What stands in while the player's are lent (to a Model 3 session):
    /// nothing known, and nothing written.
    pub fn lent() -> Joy {
        Joy { no_write: true, ..Joy::empty() }
    }

    /// Nothing known and nothing kept.
    pub fn empty() -> Joy {
        Joy {
            os: romset::bindings::joy::this_os(),
            rules: rules_os(),
            dir: None,
            devs: Vec::new(),
            file: DeviceFile::default(),
            profiles: Default::default(),
            states: [const { FileState::Ok }; FILES],
            dirty: [false; FILES],
            seen: [const { None }; FILES],
            no_write: false,
            dropped: None,
            ranges: Default::default(),
            in_games: BTreeMap::new(),
            steering: Default::default(),
            told: HashSet::new(),
            was_used: HashSet::new(),
            ends: BTreeMap::new(),
            polled: None,
            unpolled: 0,
            capture: None,
            adding: false,
            cal: None,
            taps: HashSet::new(),
            clock: None,
            taken: None,
            down: RefCell::default(),
            kept: HashSet::new(),
            which: Default::default(),
        }
    }

    fn read(&mut self, i: usize, text: &str) {
        match i.checked_sub(1) {
            Some(k) => self.profiles[k] = Profile::parse(text, romset::bindings::RESERVED_KEYS),
            None => self.file = DeviceFile::parse(text, self.os),
        }
        self.states[i] = self.state(i);
    }

    /// Whether what is held is all another system's.
    fn state(&self, i: usize) -> FileState {
        let other = match i.checked_sub(1) {
            Some(k) => self.profiles[k].other_system(),
            None => self.file.others.first().map(|o| o.0.as_str()).filter(|_| self.file.models.is_empty()),
        };
        other.map_or(FileState::Ok, |os| FileState::OtherSystem(os.to_string()))
    }

    /// `devices.txt` and the profile of each kind, as they were read.
    pub fn files(&self) -> Vec<(String, FileState)> {
        (0..FILES).map(|i| (file_name(i), self.states[i].clone())).collect()
    }

    /// Keep what changed. Each file is replaced whole. If someone else
    /// changed it since it was read (another player, an editor), what was
    /// changed here goes on top of theirs. One that can't be read is moved
    /// aside first, to `devices.unreadable.txt`.
    pub fn save(&mut self) -> Result<(), JoyError> {
        (0..FILES).try_for_each(|i| self.save_file(i))
    }

    fn save_file(&mut self, i: usize) -> Result<(), JoyError> {
        let Some(dir) = self.dir.clone().filter(|_| !self.no_write) else { return Ok(()) };
        if !self.dirty[i] {
            return Ok(());
        }
        let f = file_name(i);
        let path = dir.join(&f);
        let fail = |e: std::io::Error| JoyError(format!("Could not save {f}: {e}"));
        let disk = match std::fs::read_to_string(&path) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                std::fs::rename(&path, path.with_extension("unreadable.txt")).map_err(fail)?;
                None
            }
            Err(e) => return Err(fail(e)),
        };
        if let Some(theirs) = disk.filter(|t| self.seen[i].as_ref() != Some(t)) {
            let base = self.seen[i].as_deref().unwrap_or("");
            if let Some(k) = i.checked_sub(1) {
                let read = |t: &str| Profile::parse(t, romset::bindings::RESERVED_KEYS);
                self.profiles[k] = self.profiles[k].merged(&read(base), &read(&theirs));
            } else {
                let read = |t: &str| DeviceFile::parse(t, self.os);
                self.file = self.file.merged(&read(base), &read(&theirs));
            }
        }
        let text = i.checked_sub(1).map_or_else(|| self.file.text(self.os), |k| self.profiles[k].text());
        write_whole(&path, &text).map_err(fail)?;
        self.seen[i] = Some(text);
        self.dirty[i] = false;
        self.states[i] = self.state(i);
        Ok(())
    }

    /// A game's own bindings are now `b`'s.
    pub fn game_changed(&mut self, b: &Bindings) {
        let of = |s: Slot| b.joy(s).unwrap_or(&[]).iter().map(move |t| (*t, Joy::role_label(b, Joy::role_of(b, s))));
        let own = b.slots().iter().flat_map(|s| of(s.0)).collect();
        self.in_games.insert(std::ptr::from_ref(b.controls()) as usize, own);
        self.note_steering(b);
        self.read_ranges();
    }

    /// Go by another system's rules of what is a controller.
    #[cfg(test)]
    pub fn set_os(&mut self, os: &'static str) {
        self.rules = os;
    }

    /// Keep a game's bindings, in its own file.
    pub fn save_game(&mut self, game: &romset::Game, b: &Bindings) {
        self.game_changed(b);
        if !self.no_write {
            crate::settings::save_bindings(game, b);
        }
    }

    /// The profile of a kind of cabinet, for its games' bindings.
    pub fn profile(&self, kind: Cabinet) -> &Profile {
        &self.profiles[index(kind)]
    }

    /// The profile under `b`'s own lines.
    fn under(&self, b: &Bindings) -> Option<&Profile> {
        b.kind().map(|k| self.profile(k))
    }

    /// That profile, to change.
    fn under_mut(&mut self, b: &Bindings) -> Option<&mut Profile> {
        b.kind().map(|k| &mut self.profiles[index(k)])
    }

    // Devices.

    /// Whether `usb`/`name`'s device is a named one: the player's choice, else `auto`.
    pub fn class_for(&self, usb: Option<(u16, u16)>, name: &str, auto: Class) -> Class {
        self.file.models.get(&Model::of(usb, name)).and_then(|k| k.class).unwrap_or(auto)
    }

    fn class(&self, d: &Dev) -> Class {
        self.file.models.get(&d.key.model).and_then(|k| k.class).unwrap_or(d.auto)
    }

    /// Whether connected device `id` is a named one.
    pub fn is_named(&self, id: Id) -> bool {
        self.devs.iter().any(|d| d.id == id && self.class(d) == Class::Named)
    }

    /// Whether gilrs gamepad `id` is a named device: by the class it has
    /// here, or for one not seen yet the one it will have.
    pub fn names(&self, id: gilrs::GamepadId, p: &gilrs::Gamepad) -> bool {
        if let Some(d) = self.devs.iter().find(|d| d.id == usize::from(id)) {
            return self.class(d) == Class::Named;
        }
        self.class_for(source::usb_of(p), p.os_name(), source::class_of(p)) == Class::Named
    }

    fn dev(&self, key: DeviceKey) -> Option<&Dev> {
        self.devs.iter().find(|d| d.key == key)
    }

    fn name_of(&self, key: DeviceKey) -> String {
        let known = || self.file.models.get(&key.model).map(|k| k.name.clone()).filter(|n| !n.is_empty());
        self.dev(key).map(|d| d.name.clone()).or_else(known).unwrap_or_else(|| key.model.to_string())
    }

    /// Something happened to a device.
    pub fn event(&mut self, ev: SrcEvent, now: Instant) {
        self.time(now);
        match ev {
            SrcEvent::Connected(s) => {
                let model = Model::of(s.usb, &s.name);
                // Said again of one that is there (gilrs lists those it starts with).
                if self.devs.iter().any(|d| d.id == s.id && d.key.model == model) {
                    return;
                }
                self.drop_dev(s.id);
                let free = |u: &u8| !self.devs.iter().any(|d| d.key == DeviceKey { model, unit: *u });
                let unit = (1..=u8::MAX).find(free).unwrap_or(u8::MAX);
                let raw: BTreeMap<_, _> = s.values.into_iter().filter(|v| v.1.is_finite()).collect();
                let key = DeviceKey { model, unit };
                self.who_came(key);
                self.devs.push(Dev {
                    id: s.id,
                    key,
                    name: recognise::name(s.usb, s.name),
                    usb: s.usb,
                    place: s.place,
                    auto: s.auto,
                    since: now,
                    first: raw.clone(),
                    raw,
                    used: self.was_used.contains(&model),
                    heard: HashSet::new(),
                    reached: BTreeMap::new(),
                    has: s.has,
                    pad: PadState::default(),
                    held: Vec::new(),
                });
                self.read_ranges();
                self.recall(model);
            }
            SrcEvent::Disconnected(id) => self.drop_dev(id),
            SrcEvent::Value(id, e, v) => {
                // Not a number is no value: it would read as a full pedal.
                if !v.is_finite() {
                    return;
                }
                let v = v.clamp(-1.0, 1.0);
                let Some(d) = self.devs.iter_mut().find(|d| d.id == id) else { return };
                let key = d.key;
                let first = *d.first.entry(e).or_insert(v);
                d.heard.insert(e);
                let counts = source::counts_as_use(e, self.rules);
                if counts && ((v - first).abs() >= 0.25 || (e.kind != ElementKind::Axis && v.abs() > 0.5)) {
                    d.used = true;
                    self.was_used.insert(key.model);
                }
                let was = d.raw.insert(e, v);
                if e.kind == ElementKind::Axis {
                    let r = d.reached.entry(e).or_insert((v, v));
                    *r = (r.0.min(v), r.1.max(v));
                }
                if v.abs() <= 0.5 {
                    self.kept.remove(&(key, e));
                }
                if self.who_event(id, e, v, was) {
                    return;
                }
                if !self.devs.iter().any(|d| d.id == id && self.active(d)) {
                    return;
                }
                if let Some(c) = &mut self.capture {
                    c.capture.event(key, e, v, now);
                }
                if let Some((_, c)) = self.cal.as_mut().filter(|c| c.0 == key) {
                    c.event(e, v, now);
                }
                let press = e.kind != ElementKind::Axis && v.abs() > 0.5 && was.is_none_or(|w| w.abs() <= 0.5);
                if press && !self.busy() {
                    self.taps.insert((key, e));
                }
            }
        }
    }

    fn drop_dev(&mut self, id: Id) {
        let Some(i) = self.devs.iter().position(|d| d.id == id) else { return };
        let named = self.is_named(id);
        let d = self.devs.remove(i);
        self.who_left(id, d.key);
        self.taps.retain(|t| t.0 != d.key);
        self.kept.retain(|t| t.0 != d.key);
        self.down.borrow_mut().retain(|t| t.device != d.key);
        if named {
            self.left(d.key, &d.name);
        }
    }

    /// A named device is there no more: a capture or calibration using it ends.
    fn left(&mut self, key: DeviceKey, name: &str) {
        let others = self.devs.iter().any(|d| d.key != key && self.active(d));
        if let Some(c) = &mut self.capture {
            c.capture.unplugged(key, name, others);
        }
        if let Some((_, c)) = self.cal.as_mut().filter(|c| c.0 == key) {
            c.unplugged();
        }
    }

    /// Every device: those connected in the order they came, then the known
    /// ones that are not.
    /// `b`: the bindings of the game being played or set up, if there is one.
    pub fn devices(&self, b: Option<&Bindings>) -> Vec<DeviceInfo> {
        let known = |m: &Model| self.file.models.get(m);
        let calibrated =
            |m: &Model| known(m).is_some_and(|k| !k.axes.is_empty() && k.axes.values().all(|a| !a.provisional));
        let mut v: Vec<DeviceInfo> = self
            .devs
            .iter()
            .map(|d| DeviceInfo {
                key: d.key,
                name: d.name.clone(),
                usb: d.usb,
                class: self.class(d),
                class_override: known(&d.key.model).and_then(|k| k.class),
                connected: true,
                calibrated: calibrated(&d.key.model),
                setup: self.setup(d.key.model, self.class(d), b),
                new: self.is_new(d.key.model),
                twins: self.devs.iter().any(|o| o.key.model == d.key.model && o.key != d.key),
                rotation: self.turns(d.key.model),
                likely: self.likely(d),
                listed: wheels::known(d.usb),
                poses: self.poses(d),
                waking: self.waking(d),
                axes: self.count(d, ElementKind::Axis),
                buttons: self.count(d, ElementKind::Button),
            })
            .collect();
        for (&model, k) in self.file.models.iter().filter(|m| !self.devs.iter().any(|d| d.key.model == *m.0)) {
            v.push(DeviceInfo {
                key: DeviceKey { model, unit: 1 },
                name: recognise::of(model).map_or_else(|| k.name.clone(), |l| l.name.into()),
                usb: if let Model::Usb(a, b) = model { Some((a, b)) } else { None },
                class: k.class.unwrap_or(self.unplugged_class(model)),
                class_override: k.class,
                connected: false,
                calibrated: calibrated(&model),
                setup: self.setup(model, k.class.unwrap_or(self.unplugged_class(model)), b),
                new: self.is_new(model),
                twins: false,
                rotation: k.rotation,
                likely: true,
                listed: recognise::of(model),
                poses: false,
                waking: false,
                axes: k.axes.len(),
                buttons: 0,
            });
        }
        v
    }

    /// A model that bindings name by a pad's names is a pad.
    fn unplugged_class(&self, m: Model) -> Class {
        let slots = self.profiles.iter().flat_map(Profile::slots);
        let pad = slots.flat_map(|s| s.1.joy.iter().flatten()).any(|t| t.device.model == m && t.element.is_pad());
        if pad {
            Class::Pad
        } else {
            Class::Named
        }
    }

    fn count(&self, d: &Dev, kind: ElementKind) -> usize {
        let mut v = self.elements(d.key);
        v.extend(&d.has);
        v.retain(|e| e.kind == kind);
        v.sort();
        v.dedup();
        v.len()
    }

    /// Whether a device could be a controller, by what is known of it.
    fn likely(&self, d: &Dev) -> bool {
        let known = self.file.models.get(&d.key.model).into_iter().flat_map(|k| k.axes.keys());
        let has = d.raw.keys().chain(&d.has).chain(known).copied();
        self.class(d) == Class::Pad
            || wheels::known(d.usb).is_some()
            || source::could_be_controller(&d.name, has, d.used, self.rules)
    }

    /// A device's elements: those that have sent a value or have a
    /// calibration. (gilrs does not say what others there are.)
    pub fn live(&self, key: DeviceKey) -> Vec<Live> {
        let cals = self.file.models.get(&key.model).map(|k| &k.axes);
        self.elements(key)
            .into_iter()
            .map(|e| {
                let raw = self.dev(key).and_then(|d| d.raw.get(&e).copied());
                let cal = cals.and_then(|c| c.get(&e).copied());
                let value =
                    if e.kind == ElementKind::Axis { raw.zip(cal).map(|(r, c)| c.read(Part::Whole, r)) } else { raw };
                Live { element: e, label: self.label(key, e), raw, value, cal }
            })
            .collect()
    }

    fn elements(&self, key: DeviceKey) -> Vec<Element> {
        let mut v: Vec<Element> = self.dev(key).into_iter().flat_map(|d| d.raw.keys().copied()).collect();
        v.extend(self.file.models.get(&key.model).into_iter().flat_map(|k| k.axes.keys().copied()));
        v.sort();
        v.dedup();
        v
    }

    /// "Axis 3": its place among the device's axes; a button or hat by the
    /// system's number (from 1), since a device's others may not be known.
    fn label(&self, key: DeviceKey, e: Element) -> String {
        match e.kind {
            ElementKind::Axis => {
                let axes = self.elements(key).into_iter().filter(|x| x.kind == ElementKind::Axis);
                match axes.zip(1..).find(|x| x.0 == e) {
                    Some((_, n)) => format!("Axis {n}"),
                    None => format!("Axis {e}"),
                }
            }
            ElementKind::Button if e.page != 0 => format!("Button {e}"),
            ElementKind::Button => format!("Button {}", button_number(e.n, self.os)),
            ElementKind::HatX => "Hat left and right".into(),
            ElementKind::HatY => "Hat up and down".into(),
            ElementKind::Pad => e.to_string(),
        }
    }

    fn token_label(&self, t: &JoyToken) -> String {
        use romset::controls::Dir;
        if let Some(b) = t.element.pad_button() {
            return b.label().into();
        }
        if let Some(axis) = t.element.pad_axis() {
            return Axis { axis, invert: t.part == Part::Inverted }.text();
        }
        match (t.hat_dir(), t.part) {
            (Some(Dir::Up), _) => "Hat up".into(),
            (Some(Dir::Down), _) => "Hat down".into(),
            (Some(Dir::Left), _) => "Hat left".into(),
            (Some(Dir::Right), _) => "Hat right".into(),
            (_, Part::Inverted) => format!("{} (inverted)", self.label(t.device, t.element)),
            (_, Part::Upper) => format!("{} +", self.label(t.device, t.element)),
            (_, Part::Lower) => format!("{} −", self.label(t.device, t.element)),
            _ => self.label(t.device, t.element),
        }
    }

    fn known(&mut self, key: DeviceKey) -> &mut devices::Known {
        let name = self.name_of(key);
        self.dirty[DEVICES] = true;
        let k = self.file.models.entry(key.model).or_default();
        if k.name.is_empty() {
            k.name = name;
        }
        k
    }

    fn ignored(&self, m: Model) -> bool {
        self.file.models.get(&m).is_some_and(|k| k.ignored)
    }

    /// A named device the player has not set aside.
    fn active(&self, d: &Dev) -> bool {
        self.class(d) == Class::Named && !self.ignored(d.key.model)
    }

    /// Whether the player knows of a model already; `page`: there is a page
    /// to set it up on, which an early notice could not name.
    fn was_told(&self, m: Model, page: bool) -> bool {
        match self.file.models.get(&m).map_or(Told::No, |k| k.told) {
            Told::No => false,
            Told::Early => !page,
            Told::Yes => true,
        }
    }

    fn is_new(&self, m: Model) -> bool {
        self.told.contains(&m) || !self.was_told(m, PAGE)
    }

    /// What model `m` still needs: bound for a kind of cabinet, in `b`, or
    /// in some game's own file.
    fn setup(&self, m: Model, class: Class, b: Option<&Bindings>) -> Setup {
        if class == Class::Pad {
            return Setup::Ready;
        }
        if self.ignored(m) {
            return Setup::Ignored;
        }
        // Each token, what it is bound to, and for an analog whether it moves both ways.
        let mut bound: Vec<(JoyToken, Option<String>, Option<bool>)> = Vec::new();
        for (s, e) in self.profiles.iter().flat_map(Profile::slots) {
            let steers = (s.side == Side::Axis).then_some(profile::role_two_way(s.role));
            bound.extend(e.joy.iter().flatten().map(|t| (*t, profile::role_label(s.role), steers)));
        }
        for &(s, _) in b.iter().flat_map(|b| b.slots()) {
            let label = b.map(|b| Joy::role_label(b, Joy::role_of(b, s)));
            let steers =
                b.and_then(|b| if let Slot::Axis(i) = s { Some(b.controls().axis_use(i).two_way()) } else { None });
            bound.extend(b.iter().flat_map(|b| b.joy_for(s)).map(|t| (*t, label.clone(), steers)));
        }
        let here = b.map(|b| std::ptr::from_ref(b.controls()) as usize);
        let others = self.in_games.iter().filter(|g| Some(*g.0) != here);
        bound.extend(others.flat_map(|g| g.1).map(|t| (t.0, None, None)));
        // (A pad's names mean nothing of a device that is not read as one.)
        bound.retain(|t| t.0.device.model == m && !t.0.element.is_pad());
        if bound.is_empty() {
            return Setup::NotSetUp;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut said: HashSet<Element> = HashSet::new();
        for (t, label, steers) in bound {
            let guess = t.element.kind == ElementKind::Axis
                && self
                    .cal(t.device, t.element)
                    .is_none_or(|c| c.provisional || !steers.is_none_or(|s| fits(&t, s, c)));
            // (Bound in another game only: by its number.)
            if guess && (label.is_some() || !said.contains(&t.element)) {
                let label = label.unwrap_or_else(|| self.label(t.device, t.element));
                if !parts.contains(&label) {
                    parts.push(label);
                }
                said.insert(t.element);
            }
        }
        if parts.is_empty() {
            Setup::Ready
        } else {
            Setup::Partly(parts)
        }
    }

    /// Set a model aside, or take it back: a mouse, keyboard or hub that
    /// shows up as a controller. Nothing is read of it or said about it; its
    /// bindings and calibration stay.
    pub fn set_ignored(&mut self, key: DeviceKey, on: bool) -> Result<(), JoyError> {
        let d = self.devs.iter().find(|d| d.key.model == key.model);
        if d.is_none() && !self.file.models.contains_key(&key.model) {
            return Err(JoyError(format!("{} is not known", key.model)));
        }
        if on && d.is_some_and(|d| self.class(d) == Class::Pad) {
            return Err(JoyError(format!("{} is used as a gamepad", self.name_of(key))));
        }
        self.known(key).ignored = on;
        let same = self.devs.iter().filter(|d| on && d.key.model == key.model);
        for (k, name) in same.map(|d| (d.key, d.name.clone())).collect::<Vec<_>>() {
            self.taps.retain(|t| t.0 != k);
            self.down.borrow_mut().retain(|t| t.device != k);
            self.left(k, &name);
        }
        Ok(())
    }

    /// The player has been told of a model (a page showed it as new).
    pub fn mark_seen(&mut self, key: DeviceKey) {
        self.told.remove(&key.model);
        if self.is_new(key.model) {
            self.known(key).told = Told::Yes;
        }
    }

    /// What to tell the player of a listed device that nothing is bound to,
    /// once it is there: once for each model, kept in `devices.txt` at once.
    /// (Not of any other: some keyboards and mice show up as controllers.
    /// [`recognise`].)
    pub fn notice(&mut self, b: Option<&Bindings>) -> Option<Notice> {
        if self.busy() {
            return None;
        }
        let waits = |d: &&Dev| {
            let m = d.key.model;
            self.offers(d)
                && self.is_new(m)
                && !self.told.contains(&m)
                && (self.poses(d) || self.setup(m, self.class(d), b) == Setup::NotSetUp)
        };
        let (key, name) = self.devs.iter().find(waits).map(|d| (d.key, d.name.clone()))?;
        self.known(key).told = if PAGE { Told::Yes } else { Told::Early };
        self.told.insert(key.model);
        if let Err(e) = self.save_file(DEVICES) {
            println!("controller    {e}");
        }
        Some(Notice { device: key, name, setup: Setup::NotSetUp })
    }

    /// Time passing, once a frame. A capture or calibration nobody polls any
    /// more ends by itself, one that asked something too: while one runs the
    /// game reads no device.
    pub fn tick(&mut self, now: Instant) {
        self.time(now);
        let more = self.dropped.as_mut().map(|d| d.events(now)).unwrap_or_default();
        more.into_iter().for_each(|e| self.event(e, now));
        if !self.busy() {
            return;
        }
        self.unpolled += 1;
        let polled = *self.polled.get_or_insert(now);
        if self.unpolled > 30 && now.saturating_duration_since(polled) >= ABANDONED {
            self.capture_cancel();
            self.cal = None;
        }
    }

    fn polled(&mut self, now: Instant) {
        (self.polled, self.unpolled) = (Some(now), 0);
    }

    fn need(&self, key: DeviceKey) -> Result<&Dev, JoyError> {
        self.dev(key).ok_or_else(|| JoyError(format!("{} is not connected", self.name_of(key))))
    }

    /// Say how a model is read (`None`: by itself). At once, both ways.
    pub fn set_class(&mut self, key: DeviceKey, class: Option<Class>) -> Result<(), JoyError> {
        self.need(key)?;
        let was: Vec<(DeviceKey, String)> = self
            .devs
            .iter()
            .filter(|d| d.key.model == key.model && self.class(d) == Class::Named)
            .map(|d| (d.key, d.name.clone()))
            .collect();
        self.known(key).class = class;
        for (k, name) in was {
            if self.dev(k).is_some_and(|d| self.class(d) == Class::Pad) {
                self.taps.retain(|t| t.0 != k);
                self.down.borrow_mut().retain(|t| t.device != k);
                self.left(k, &name);
            }
        }
        Ok(())
    }

    /// The degrees the wheel turns lock to lock, as its own software has it
    /// (`None`: not known; its whole turn is then the game's).
    pub fn set_rotation(&mut self, key: DeviceKey, degrees: Option<u16>) -> Result<(), JoyError> {
        if degrees.is_some_and(|d| !devices::ROTATION.contains(&d)) {
            return Err(JoyError("A wheel turns 90 to 2520 degrees".into()));
        }
        let k = self.known(key);
        if k.rotation != degrees {
            (k.rotation, k.measured) = (degrees, false);
        }
        Ok(())
    }

    /// The named device behind a binding of the steering, if it is connected
    /// (`wheel_force`; its event device is the caller's to add).
    pub fn wheel_of(&self, t: &JoyToken) -> Option<(Id, crate::wheel_force::Steering)> {
        let d = self.dev(t.device).filter(|d| t.element.kind == ElementKind::Axis && self.active(d))?;
        let calibrated = self.cal(d.key, t.element).is_some_and(|c| !c.provisional);
        let heard = calibrated && d.raw.contains_key(&t.element);
        let position = heard.then(|| self.axis(t, AxisUse::TwoWay, WheelTuning::default(), Tuning::default()));
        let axis = self.cal(d.key, t.element).filter(|c| !c.provisional).and_then(|c| match c.range {
            cal::Range::Steer { min, max, centre } => {
                let inverted = t.part == Part::Inverted;
                Some(crate::wheel_force::Axis { code: t.element.n, min, max, centre, inverted })
            }
            _ => None,
        });
        Some((
            d.id,
            crate::wheel_force::Steering {
                id: d.id,
                name: d.name.clone(),
                usb: d.usb,
                rotation: self.sure_range(d.key.model),
                lock: WheelTuning::default().lock,
                saved: self.wheel_pass(t),
                calibrated,
                position,
                axis,
                path: None,
                twins: self.devs.iter().any(|o| o.key.model == d.key.model && o.id != d.id),
            },
        ))
    }

    /// The force settings kept of this device's model.
    pub fn wheel_saved(&self, key: DeviceKey) -> crate::wheel_force::Saved {
        self.file.models.get(&key.model).map(|k| k.wheel).unwrap_or_default()
    }

    /// Whether this device's model has wheel force turned on.
    pub fn wheel_on(&self, (vendor, product): (Option<u16>, Option<u16>), name: &str) -> bool {
        let model = Model::of(vendor.zip(product), name);
        self.file.models.get(&model).is_some_and(|k| k.wheel.on)
    }

    /// Keep a wheel's force feedback settings.
    pub fn set_wheel(&mut self, key: DeviceKey, saved: crate::wheel_force::Saved) -> Result<(), JoyError> {
        self.need(key)?;
        self.known(key).wheel = saved;
        Ok(())
    }

    /// Take where an axis is now as its rest (a wheel's centre).
    pub fn set_rest(&mut self, key: DeviceKey, e: Element, b: &Bindings) -> Result<(), JoyError> {
        self.set_end(key, e, true, b)
    }

    /// Take where an axis is now as fully pressed, or as the wheel's end on
    /// that side. A pedal whose rest is not known yet still does nothing.
    pub fn set_full(&mut self, key: DeviceKey, e: Element, b: &Bindings) -> Result<(), JoyError> {
        self.set_end(key, e, false, b)
    }

    /// The part of an axis that is bound, and whether it moves both ways.
    fn use_of(&self, key: DeviceKey, e: Element, b: &Bindings) -> Option<(Part, bool)> {
        let find = |v: &[JoyToken]| v.iter().find(|t| t.device.model == key.model && t.element == e).map(|t| t.part);
        let here = b.slots().iter().find_map(|&(s, _)| {
            let steers = matches!(s, Slot::Axis(i) if b.controls().axis_use(i).two_way());
            Some((find(b.joy_for(s))?, steers))
        });
        let everywhere = || {
            let of =
                |(s, x): &(RoleSlot, profile::Entry)| Some((find(x.joy.as_deref()?)?, profile::role_two_way(s.role)));
            self.profiles.iter().flat_map(Profile::slots).find_map(of)
        };
        here.or_else(everywhere)
    }

    /// For a report: how far each axis of the wheels and pedals in use went
    /// since it was plugged in, and how it is set up.
    pub fn axes_report(&self) -> Vec<String> {
        let mut out = Vec::new();
        for d in self.devs.iter().filter(|d| !d.reached.is_empty() && self.class(d) != Class::Pad && self.active(d)) {
            for (e, (low, high)) in &d.reached {
                let set = match self.cal(d.key, *e) {
                    Some(c) => {
                        let (a, b) = (c.read(Part::Whole, *low), c.read(Part::Whole, *high));
                        format!("set up as {}; the game got {:.2} to {:.2}", c.text(), a.min(b), a.max(b))
                    }
                    None => "not set up".into(),
                };
                out.push(format!("{} {e}: sent {low:.3} to {high:.3}, {set}", d.name));
            }
        }
        out
    }

    fn set_end(&mut self, key: DeviceKey, e: Element, rest: bool, b: &Bindings) -> Result<(), JoyError> {
        let label = self.label(key, e);
        let v = self.need(key)?.raw.get(&e).copied().filter(|_| e.kind == ElementKind::Axis);
        let v = v.ok_or_else(|| JoyError(format!("{label} has sent nothing yet: move it first")))?;
        let used = self.use_of(key, e, b);
        let have = self.cal(key, e).copied().filter(|c| used.is_none_or(|u| u.1 == c.steers()));
        let (part, steers) = match (used, have) {
            (Some(u), _) => u,
            (None, Some(c)) => (Part::Whole, c.steers()),
            (None, None) => return Err(JoyError(format!("Bind {label} first: what it is for says how it is read"))),
        };
        let mut ends = self.ends.get(&(key.model, e)).copied().unwrap_or_default();
        let middle = |c: &AxisCal| match c.range {
            Range::Steer { centre: m, .. } | Range::Shared { rest: m, .. } => Some(m),
            _ => None,
        };
        let halves = steers || have.as_ref().and_then(middle).is_some() || matches!(part, Part::Upper | Part::Lower);
        if rest {
            ends.rest = Some(v);
        } else if !halves {
            ends.full = Some(v);
        } else {
            let m = ends.rest.or(have.as_ref().and_then(middle)).unwrap_or(0.0);
            *if v < m { &mut ends.low } else { &mut ends.high } = Some(v);
        }
        // What was set, else what there was, else the ends there can be.
        let cal = if halves {
            let (lo, hi, m) = match have.map(|c| c.range) {
                Some(Range::Steer { min, max, centre }) => (min, max, Some(centre)),
                Some(Range::Shared { low, high, rest }) => (low, high, Some(rest)),
                _ => (-1.0, 1.0, steers.then_some(0.0)),
            };
            let (lo, hi) = (ends.low.unwrap_or(lo), ends.high.unwrap_or(hi));
            let all = ends.rest.is_some() && ends.low.is_some() && ends.high.is_some();
            ends.rest.or(m).map(|m| {
                let steer = Range::Steer { min: lo, max: hi, centre: m };
                (if steers { steer } else { Range::Shared { low: lo, high: hi, rest: m } }, all)
            })
        } else {
            let (was, lever) = match have.map(|c| c.range) {
                Some(Range::Pedal { rest, full }) => (Some((rest, full)), false),
                Some(Range::Lever { rest, full }) => (Some((rest, full)), true),
                _ => (None, false),
            };
            ends.rest.or(was.map(|w| w.0)).map(|rest| {
                let other = if rest > 0.0 { -1.0 } else { 1.0 };
                let full = ends.full.or(was.map(|w| w.1)).unwrap_or(other);
                let range = if lever { Range::Lever { rest, full } } else { Range::Pedal { rest, full } };
                (range, ends.rest.is_some() && ends.full.is_some())
            })
        };
        if let Some((range, all)) = cal {
            let provisional = have.is_none_or(|c| c.provisional) && !all;
            let c = AxisCal { range, noise: have.map_or(0.01, |c| c.noise), provisional };
            // What a calibration can't be is what the file would not read back.
            if AxisCal::parse(&c.text()).is_none() {
                return Err(JoyError(format!("{label} rests and ends at the same place: move it first")));
            }
            self.known(key).axes.insert(e, c);
        }
        self.ends.insert((key.model, e), ends);
        Ok(())
    }

    fn cal(&self, key: DeviceKey, e: Element) -> Option<&AxisCal> {
        self.file.models.get(&key.model)?.axes.get(&e)
    }

    /// How a bound axis is read. A wheel or stick without a calibration has
    /// its middle in the middle; where a pedal without one rests is not known, and until
    /// it is the pedal gives nothing: a car must never drive itself.
    fn cal_of(&self, t: &JoyToken, two_way: bool) -> Option<AxisCal> {
        let wheel = Range::Steer { min: -1.0, max: 1.0, centre: 0.0 };
        match self.cal(t.device, t.element) {
            Some(c) if !two_way || fits(t, true, c) => Some(*c),
            _ if two_way => Some(AxisCal { range: wheel, noise: 0.01, provisional: true }),
            _ => None,
        }
    }

    // What the game reads.

    /// A capture or calibration is running: the devices are its, not the game's.
    pub fn busy(&self) -> bool {
        self.capture.is_some() || self.cal.is_some() || self.which.waiting.is_some()
    }

    /// The device of `t`, if it is there and the game's to read: a named one,
    /// or for a pad's element a standard pad.
    fn readable(&self, t: &JoyToken) -> Option<&Dev> {
        self.dev(t.device).filter(|d| !self.busy() && self.has(d, t) && self.settled(d))
    }

    /// Whether `t` means something of `d` as it is read: a pad's names of a
    /// pad, the system's numbers of a named device.
    fn has(&self, d: &Dev, t: &JoyToken) -> bool {
        if t.element.is_pad() {
            self.class(d) == Class::Pad
        } else {
            self.active(d)
        }
    }

    /// The connected standard pads that a binding in force in `b` names. In
    /// that game each is its bindings' alone: its ordinary layout is off and
    /// it holds no seat.
    pub fn claims(&self, b: &Bindings) -> Vec<Id> {
        let tokens = b.slots().iter().flat_map(|s| b.joy_for(s.0)).filter(|t| t.element.is_pad());
        let mut v: Vec<Id> =
            tokens.filter_map(|t| self.dev(t.device)).filter(|d| self.class(d) == Class::Pad).map(|d| d.id).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The connected device `key` is, by its id.
    pub fn id_of(&self, key: DeviceKey) -> Option<Id> {
        self.dev(key).map(|d| d.id)
    }

    /// Whether `b` binds button `button` of connected pad `id` by name.
    pub fn claims_button(&self, b: &Bindings, id: Id, button: PadButton) -> bool {
        let element = Element::of_pad_button(button);
        let tokens = b.slots().iter().flat_map(|s| b.joy_for(s.0));
        tokens.filter(|t| t.element == element).any(|t| self.id_of(t.device) == Some(id))
    }

    /// The connected devices `b` binds, together by the player they are bound
    /// for: those set up as one player's (a wheel and its pedals, two sticks
    /// as twin sticks).
    pub fn rigs(&self, b: &Bindings) -> Vec<Vec<Id>> {
        let mut rigs: [Vec<Id>; 2] = Default::default();
        for &(slot, _) in b.slots() {
            let player = b.role_slot(slot).map_or(1, |r| r.player);
            for id in b.joy_for(slot).iter().filter_map(|t| self.id_of(t.device)) {
                let rig = &mut rigs[usize::from(player > 1)];
                if !rig.contains(&id) {
                    rig.push(id);
                }
            }
        }
        rigs.into_iter().filter(|r| r.len() > 1).collect()
    }

    /// What a claimed pad reads this frame: its axes (`controls::raw_axes`)
    /// and the buttons the game may see; `dead`: the sticks' dead zone.
    pub fn feed_pad(&mut self, id: Id, axes: [f32; 8], held: impl Fn(PadButton) -> bool, dead: f32) {
        let Some(d) = self.devs.iter_mut().find(|d| d.id == id) else { return };
        d.pad.axes = axes;
        d.pad.held = PadButton::ALL.into_iter().filter(|b| held(*b)).collect();
        let at = |a| axes[PadAxis::ALL.iter().position(|x| *x == a).unwrap_or(0)];
        let (l, r) =
            ((at(PadAxis::LeftStickX), at(PadAxis::LeftStickY)), (at(PadAxis::RightStickX), at(PadAxis::RightStickY)));
        d.pad.dirs.update(l, r, dead);
    }

    /// The binding to one particular standard pad for what it just did
    /// (`controls::captured`): for an analog its axis, else its button or
    /// its stick's direction. None if it is not a pad or that can't be bound.
    pub fn pad_token(&self, id: Id, c: &Pressed, analog: bool) -> Option<JoyToken> {
        let d = self.devs.iter().find(|d| d.id == id && self.class(d) == Class::Pad)?;
        let (element, part) = match *c {
            Pressed::Button(b) => (Element::of_pad_button(b), Part::Whole),
            Pressed::Axis(a, _) if analog && !crate::controls::is_stick(a) => (Element::of_pad_axis(a)?, Part::Whole),
            Pressed::Axis(a, negative) if analog => {
                (Element::of_pad_axis(a)?, if negative { Part::Inverted } else { Part::Whole })
            }
            Pressed::Axis(a, negative) => {
                let way = PadButton::stick_dir(a, negative).map(Element::of_pad_button);
                (way.or_else(|| Element::of_pad_axis(a))?, Part::Whole)
            }
            Pressed::Key(_) => return None,
        };
        Some(JoyToken { device: d.key, element, part })
    }

    /// A pad's element past the player's tuning of pads.
    fn pad_axis(&self, d: &Dev, t: &JoyToken, how: AxisUse, tuning: Tuning) -> f32 {
        let Some(a) = t.element.pad_axis() else { return if self.button(t) { 1.0 } else { 0.0 } };
        let v = d.pad.axes[PadAxis::ALL.iter().position(|x| *x == a).unwrap_or(0)];
        let v = tuning.for_axis(a, how == AxisUse::Steering).apply(v);
        let v = if t.part == Part::Inverted { -v } else { v };
        if how.two_way() {
            v
        } else {
            v.max(0.0)
        }
    }

    /// What a bound axis gives the game: past its calibration, for a wheel
    /// how much of its turn is the game's lock, and the player's tuning.
    pub fn axis(&self, t: &JoyToken, how: AxisUse, wheel: WheelTuning, tuning: Tuning) -> f32 {
        let Some(d) = self.readable(t) else { return 0.0 };
        if t.element.is_pad() {
            return self.pad_axis(d, t, how, tuning);
        }
        let Some(&raw) = d.raw.get(&t.element) else { return 0.0 };
        if t.element.kind != ElementKind::Axis {
            return if self.button(t) { 1.0 } else { 0.0 };
        }
        let cal = self.cal_of(t, how.two_way()).filter(|c| fits(t, how.two_way(), c));
        let v = cal.map_or(0.0, |c| c.read(t.part, raw));
        match how {
            AxisUse::OneWay => return tuning.pedal.apply(v),
            AxisUse::TwoWay => return v,
            AxisUse::Steering => {}
        }
        let v = (v * self.lock_scale(t.device.model, wheel)).clamp(-1.0, 1.0);
        Response { dead: wheel.dead, sens: 100, curve: wheel.curve }.apply(v)
    }

    /// Whether a bound element is held: a button, a hat's direction, or an
    /// axis past half its travel.
    pub fn button(&self, t: &JoyToken) -> bool {
        let Some(d) = self.readable(t) else { return false };
        if self.kept.contains(&(t.device, t.element)) {
            return false;
        }
        if let Some(b) = t.element.pad_button() {
            return if b.is_stick_dir() { d.pad.dirs.held(b) } else { d.pad.held.contains(&b) };
        }
        let raw = d.raw.get(&t.element).copied();
        let part = |v: f32| match t.part {
            Part::Upper => v > 0.5,
            Part::Lower => v < -0.5,
            _ => v.abs() > 0.5,
        };
        match t.element.kind {
            ElementKind::Button => raw.is_some_and(part) || self.taps.contains(&(t.device, t.element)),
            ElementKind::HatX | ElementKind::HatY => raw.is_some_and(part),
            // (An axis of a pad is no button: `bind` refuses it.)
            ElementKind::Pad => false,
            ElementKind::Axis => {
                let v = raw.zip(self.cal_of(t, false)).map_or(0.0, |(r, c)| c.read(t.part, r));
                let mut down = self.down.borrow_mut();
                let on = v > if down.contains(t) { 0.4 } else { 0.5 };
                if on {
                    down.insert(*t);
                } else {
                    down.remove(t);
                }
                on
            }
        }
    }

    /// The named devices' buttons and hats held now are not the game's until
    /// let go. (A pad's are its gate's.)
    pub fn keep_down(&mut self) {
        for d in &self.devs {
            let held = d.raw.iter().filter(|(e, v)| e.kind != ElementKind::Axis && v.abs() > 0.5);
            self.kept.extend(held.map(|(e, _)| (d.key, *e)));
        }
    }

    /// The game read its inputs: presses before now are spent.
    pub fn end_read(&mut self) {
        self.taps.clear();
    }

    // Binding.

    /// The game's slot for a target's role, if it has one.
    pub fn slot(b: &Bindings, role: RoleRef) -> Option<Slot> {
        match role {
            RoleRef::Role(_) | RoleRef::P2(_) => {
                let main = Joy::profile_slot(role)?;
                b.slots().iter().map(|s| s.0).find(|&s| b.role_slot(s) == Some(main))
            }
            RoleRef::Input(n) => b.slot_named(&format!("{n}.axis")).or_else(|| b.slot_named(n)),
        }
    }

    fn role_of(b: &Bindings, s: Slot) -> RoleRef {
        let c = b.controls();
        let name = match s {
            Slot::Axis(i) | Slot::Neg(i) | Slot::Pos(i) => c.analogs[i].name,
            Slot::Button(i) => c.buttons[i].name,
            Slot::Reload(i) => c.guns[i].name,
            Slot::PadFire | Slot::PadReload => "",
        };
        b.role_slot(s).map_or(RoleRef::Input(name), |r| RoleRef::of(r.player, r.role))
    }

    fn role_label(b: &Bindings, r: RoleRef) -> String {
        match r {
            RoleRef::Role(k) => profile::role_label(k).unwrap_or_default(),
            RoleRef::P2(k) => format!("Player 2: {}", profile::role_label(k).unwrap_or_default()),
            RoleRef::Input(_) => Joy::slot(b, r).map(|s| b.label(s)).unwrap_or_default(),
        }
    }

    fn profile_slot(role: RoleRef) -> Option<RoleSlot> {
        let (player, role) = role.role()?;
        profile::role_name(role)?;
        Some(RoleSlot { player, role, side: if profile::role_analog(role) { Side::Axis } else { Side::Button } })
    }

    fn analog(b: &Bindings, role: RoleRef) -> bool {
        match role.role() {
            Some((_, r)) => profile::role_analog(r),
            None => matches!(Joy::slot(b, role), Some(Slot::Axis(_))),
        }
    }

    /// Whether an analog role moves both ways from its middle.
    pub fn two_way(b: &Bindings, role: RoleRef) -> bool {
        match (role.role(), Joy::slot(b, role)) {
            (Some((_, r)), _) => profile::role_two_way(r),
            (_, Some(Slot::Axis(i))) => b.controls().axis_use(i).two_way(),
            _ => false,
        }
    }

    /// The analog roles named devices drive, for every game of `b`'s kind and in it.
    fn analogs(&self, b: &Bindings) -> Vec<(JoyToken, RoleRef)> {
        let everywhere = self.under(b).into_iter().flat_map(Profile::slots).filter(|(s, _)| s.side == Side::Axis);
        let everywhere =
            everywhere.flat_map(|(s, e)| e.joy.iter().flatten().map(|t| (*t, RoleRef::of(s.player, s.role))));
        let here = b.slots().iter().map(|s| s.0).filter(|s| matches!(s, Slot::Axis(_)));
        everywhere.chain(here.flat_map(|s| b.joy_for(s).iter().map(move |t| (*t, Joy::role_of(b, s))))).collect()
    }

    /// What else `t` drives already, if the target is an analog: another
    /// analog, or a button (turning the wheel would shift a gear too).
    fn holder(&self, target: &Target, t: &JoyToken, b: &Bindings) -> Option<RoleRef> {
        if !Joy::analog(b, target.role) {
            return None;
        }
        let hit = |v: &[JoyToken]| v.iter().any(|o| o.overlaps(t));
        let profile = || {
            let of = |(s, e): &(RoleSlot, profile::Entry)| {
                let role = RoleRef::of(s.player, s.role);
                let other = matches!(s.side, Side::Axis | Side::Button) && role != target.role;
                (other && hit(e.joy.as_deref()?)).then_some(role)
            };
            self.under(b)?.slots().iter().find_map(of)
        };
        let game = || {
            let axes = b.slots().iter().map(|s| s.0).filter(|s| matches!(s, Slot::Axis(_) | Slot::Button(_)));
            axes.filter(|&s| hit(b.joy_for(s))).map(|s| Joy::role_of(b, s)).find(|r| *r != target.role)
        };
        // This game's own lines, which the profile does not change.
        let own = || {
            let axes = b.slots().iter().map(|s| s.0).filter(|s| matches!(s, Slot::Axis(_) | Slot::Button(_)));
            axes.filter(|&s| b.joy(s).is_some_and(hit)).map(|s| Joy::role_of(b, s)).find(|r| *r != target.role)
        };
        if target.scope == Scope::Kind {
            profile().or_else(own)
        } else {
            game()
        }
    }

    /// Let `t` go from role `held_by`, at the target's scope.
    fn take(&mut self, scope: Scope, held_by: RoleRef, t: &JoyToken, b: &mut Bindings) {
        let rest = |v: &[JoyToken]| v.iter().filter(|o| !o.overlaps(t)).copied().collect::<Vec<_>>();
        match scope {
            Scope::Kind => {
                if let Some((s, p)) = Joy::profile_slot(held_by).zip(self.under_mut(b)) {
                    let v = p.get(s).and_then(|e| e.joy.as_deref()).map(rest).filter(|v| !v.is_empty());
                    p.set_joy(s, v);
                }
                if let Some(s) = Joy::slot(b, held_by) {
                    if let Some(v) = b.joy(s).map(rest) {
                        b.set_joy(s, Some(v));
                    }
                }
            }
            Scope::Game => {
                if let Some(s) = Joy::slot(b, held_by) {
                    let v = rest(b.joy_for(s));
                    b.set_joy(s, Some(v));
                }
            }
        }
    }

    /// Bind `token` to a role: for every game of `b`'s kind (kept by
    /// [`save`](Self::save)) or for `b`'s game (kept with its bindings). One
    /// element of a device drives one analog role: if it drives another,
    /// this says which and changes nothing, unless `how` says to take it.
    /// (Taking can change this game's own lines too: keep both.) Refused
    /// while it is not known which of two units of its model is which.
    pub fn bind(&mut self, at: &Target, token: Token, how: How, b: &mut Bindings) -> Result<(), Refused> {
        // (A capture asks which is which before it gets here.)
        if let Token::Joy(t) = &token {
            self.settle();
            self.order_open(t.device.model, b).map_err(Refused::No)?;
        }
        self.bind_as_is(at, token, how, b)
    }

    /// [`bind`](Self::bind), the units taken as they are.
    fn bind_as_is(&mut self, at: &Target, token: Token, how: How, b: &mut Bindings) -> Result<(), Refused> {
        let no = |s: &str| Err(Refused::No(JoyError(s.into())));
        let slot = Joy::slot(b, at.role);
        let role = self.role_in(b, at.role);
        if at.scope == Scope::Kind && role.is_none() || at.scope == Scope::Game && slot.is_none() {
            return no("This game has no such control");
        }
        let analog = Joy::analog(b, at.role);
        match token {
            Token::Joy(t) => {
                self.first_bound(t.device.model, b);
                if at.scope == Scope::Game && !slot.is_some_and(|s| b.takes_joy(s)) {
                    return no("This takes gamepad buttons only");
                }
                // A wheel or pedal is no button besides.
                let same = |o: &JoyToken| o.device == t.device && o.element == t.element || o.overlaps(&t);
                let drives = |o: &&(JoyToken, RoleRef)| same(&o.0);
                if !analog && t.element.is_pad() && t.element.pad_button().is_none() {
                    return no("This takes a button or key");
                }
                if let Some((_, r)) = self.analogs(b).iter().find(drives).filter(|_| !analog) {
                    return no(&format!("{} is {}", self.token_label(&t), Joy::role_label(b, *r)));
                }
                while let Some(held_by) = self.holder(at, &t, b) {
                    if !how.take {
                        let text = format!("{} is {}", self.token_label(&t), Joy::role_label(b, held_by));
                        return Err(Refused::Conflict { held_by, text });
                    }
                    self.take(at.scope, held_by, &t, b);
                }
                let with = |old: &[JoyToken]| {
                    let mut v: Vec<_> = if how.add { old.to_vec() } else { Vec::new() };
                    v.retain(|o| *o != t);
                    v.push(t);
                    Some(v)
                };
                if let (Scope::Kind, Some(r)) = (at.scope, role) {
                    if let Some(p) = self.under_mut(b) {
                        let v = with(p.get(r).and_then(|e| e.joy.as_deref()).unwrap_or(&[]));
                        p.set_joy(r, v);
                    }
                } else if let Some(s) = slot {
                    let v = with(b.joy_for(s));
                    b.set_joy(s, v);
                }
            }
            Token::PadAxis(a) if analog => match (at.scope, role, slot) {
                (Scope::Kind, Some(r), _) => self.entry(b, r, |e| e.axis = Some(a)),
                (_, _, Some(s)) => drop(b.set(s, Value::Axis(a))),
                _ => {}
            },
            Token::PadAxis(_) => return no("This takes a button or key"),
            Token::Input(_) if analog => return no("This takes a wheel, pedal, stick or trigger"),
            Token::Input(i) => {
                if matches!(&i, Input::Key(k) if romset::bindings::RESERVED_KEYS.contains(&k.as_str())) {
                    return no("That is the player's own key: pick another");
                }
                let key = matches!(i, Input::Key(_));
                let now = slot.and_then(|s| b.get(s)).map(|v| v.inputs().to_vec()).unwrap_or_default();
                let (mut same, rest): (Vec<Input>, Vec<Input>) =
                    now.into_iter().partition(|o| matches!(o, Input::Key(_)) == key);
                if !how.add {
                    same.clear();
                }
                same.retain(|o| *o != i);
                same.push(i);
                self.put_inputs(at.scope, role, slot, key, same, rest, b);
            }
        }
        self.changed(at.scope, b);
        Ok(())
    }

    /// Set a button's keys (`key`) or pad buttons, leaving the others (`rest`).
    #[allow(clippy::too_many_arguments)]
    fn put_inputs(
        &mut self,
        scope: Scope,
        role: Option<RoleSlot>,
        slot: Option<Slot>,
        key: bool,
        same: Vec<Input>,
        rest: Vec<Input>,
        b: &mut Bindings,
    ) {
        // A game's line holds the slot's keys and pad buttons together, so
        // one set for a game keeps the other as it is now: a later change to
        // the kind's does not reach it. To carry one alone the file would
        // need a new form of line, which older releases would not read.
        match (scope, role, slot) {
            (Scope::Kind, Some(r), _) => {
                let keys = same.iter().filter_map(|i| if let Input::Key(k) = i { Some(k.clone()) } else { None });
                let pads = same.iter().filter_map(|i| if let Input::Pad(p) = i { Some(*p) } else { None });
                let (keys, pads) = (keys.collect(), pads.collect());
                self.entry(b, r, |e| if key { e.keys = Some(keys) } else { e.pad = Some(pads) });
            }
            (_, _, Some(s)) => {
                // Keys first, as everywhere.
                let (mut v, tail) = if key { (same, rest) } else { (rest, same) };
                v.extend(tail);
                b.set(s, Value::Inputs(v));
            }
            _ => {}
        }
    }

    /// The profile slot of a role that the profile of `b`'s kind has.
    fn role_in(&self, b: &Bindings, role: RoleRef) -> Option<RoleSlot> {
        let (player, r) = role.role()?;
        profile::roles(b.kind()?).any(|x| x == (player, r)).then(|| Joy::profile_slot(role)).flatten()
    }

    /// Change a slot of the profile of `b`'s kind.
    fn entry(&mut self, b: &Bindings, s: RoleSlot, set: impl FnOnce(&mut profile::Entry)) {
        if let Some(p) = self.under_mut(b) {
            set(p.entry(s));
        }
    }

    fn changed(&mut self, scope: Scope, b: &mut Bindings) {
        let steered = self.steering_now();
        // (Taking an axis for every game can change this one's lines too.)
        self.game_changed(b);
        self.untest(&steered);
        if let Some(k) = b.kind().filter(|_| scope == Scope::Kind) {
            self.dirty[1 + index(k)] = true;
            b.set_profile(self.profile(k), romset::bindings::RESERVED_KEYS);
        }
    }

    /// Bind nothing of a class here, on purpose: what lies under it does not show.
    pub fn clear(&mut self, at: &Target, class: ClassSel, b: &mut Bindings) {
        let (role, slot, analog) = (self.role_in(b, at.role), Joy::slot(b, at.role), Joy::analog(b, at.role));
        match (class, at.scope) {
            (ClassSel::Named, Scope::Kind) => {
                if let Some(r) = role {
                    self.entry(b, r, |e| e.joy = Some(Vec::new()));
                }
            }
            (ClassSel::Named, Scope::Game) => {
                if let Some(s) = slot {
                    b.set_joy(s, Some(Vec::new()));
                }
            }
            (ClassSel::Pad, Scope::Kind) if analog => {
                if let Some(r) = role {
                    self.entry(b, r, |e| e.axis = Some(Axis::NONE));
                }
            }
            (ClassSel::Pad, Scope::Game) if analog => {
                if let Some(s) = slot {
                    b.set(s, Value::Axis(Axis::NONE));
                }
            }
            // An analog's keys are its two ends'.
            (ClassSel::Keyboard, _) if analog => {
                for (side, s) in self.ends(b, at.role) {
                    let rest = s.map(|s| b.get(s).map_or(Vec::new(), |v| v.inputs().to_vec())).unwrap_or_default();
                    let rest = rest.into_iter().filter(|i| !matches!(i, Input::Key(_))).collect();
                    let r = role.map(|r| RoleSlot { side, ..r });
                    self.put_inputs(at.scope, r, s, true, Vec::new(), rest, b);
                }
            }
            (class, scope) => {
                let key = class == ClassSel::Keyboard;
                let now = slot.and_then(|s| b.get(s)).map(|v| v.inputs().to_vec()).unwrap_or_default();
                let rest = now.into_iter().filter(|o| matches!(o, Input::Key(_)) != key).collect();
                self.put_inputs(scope, role, slot, key, Vec::new(), rest, b);
            }
        }
        self.changed(at.scope, b);
    }

    /// An analog's two key slots.
    fn ends(&self, b: &Bindings, role: RoleRef) -> [(Side, Option<Slot>); 2] {
        let i = if let Some(Slot::Axis(i)) = Joy::slot(b, role) { Some(i) } else { None };
        [(Side::Neg, i.map(Slot::Neg)), (Side::Pos, i.map(Slot::Pos))]
    }

    /// Say nothing of a class here: what lies under it shows. (Of a game's
    /// keys and pad buttons, which are one line, the other half stays.)
    pub fn inherit(&mut self, at: &Target, class: ClassSel, b: &mut Bindings) {
        let (role, slot) = (self.role_in(b, at.role), Joy::slot(b, at.role));
        let analog = Joy::analog(b, at.role);
        let ends = self.ends(b, at.role);
        match at.scope {
            Scope::Kind => {
                let Some(r) = role else { return };
                match class {
                    ClassSel::Named => self.entry(b, r, |e| e.joy = None),
                    ClassSel::Pad => self.entry(b, r, |e| (e.pad, e.axis) = (None, None)),
                    ClassSel::Keyboard if analog => {
                        ends.iter().for_each(|x| self.entry(b, RoleSlot { side: x.0, ..r }, |e| e.keys = None))
                    }
                    ClassSel::Keyboard => self.entry(b, r, |e| e.keys = None),
                }
            }
            Scope::Game => {
                let Some(s) = slot else { return };
                match class {
                    ClassSel::Keyboard if analog => {
                        ends.iter().filter_map(|e| e.1).for_each(|s| Joy::reset_own(class, b, s))
                    }
                    _ => Joy::reset_own(class, b, s),
                }
            }
        }
        self.changed(at.scope, b);
    }

    /// What `reset_class` would change: for every game of the kind, and in
    /// this game's own lines.
    pub fn changed_of(&self, class: ClassSel, b: &Bindings) -> (bool, bool) {
        let kind = self.under(b).is_some_and(|p| p.slots().iter().any(|s| Joy::says(class, &s.1)));
        (kind, b.slots().iter().any(|s| Joy::own_of(class, b, s.0)))
    }

    /// Whether the game's own line for a slot differs, in this class, from
    /// what lies under it.
    pub fn own_of(class: ClassSel, b: &Bindings, s: Slot) -> bool {
        if class == ClassSel::Named {
            return b.joy(s).is_some();
        }
        match (b.get(s), b.default_of(s)) {
            (Some(Value::Inputs(now)), Some(Value::Inputs(under))) => {
                Joy::of_class(class, now) != Joy::of_class(class, under)
            }
            (now, under) => class == ClassSel::Pad && now != under,
        }
    }

    /// A slot's keys, or its pad buttons.
    fn of_class(class: ClassSel, all: &[Input]) -> Vec<Input> {
        let key = class == ClassSel::Keyboard;
        all.iter().filter(|i| matches!(i, Input::Key(_)) == key).cloned().collect()
    }

    /// This class of a game's own line for a slot back to what lies under it.
    /// Its keys and pad buttons are one line: the other half stays as it is,
    /// and with it the line.
    fn reset_own(class: ClassSel, b: &mut Bindings, s: Slot) {
        if class == ClassSel::Named {
            b.set_joy(s, None);
            return;
        }
        let (Some(Value::Inputs(now)), Some(Value::Inputs(under))) = (b.get(s), b.default_of(s)) else {
            if class == ClassSel::Pad {
                b.reset(s);
            }
            return;
        };
        let other = if class == ClassSel::Keyboard { ClassSel::Pad } else { ClassSel::Keyboard };
        let kept = Joy::of_class(other, now);
        if kept == Joy::of_class(other, under) {
            b.reset(s);
            return;
        }
        let mine = Joy::of_class(class, under);
        let all = if class == ClassSel::Keyboard { [mine, kept].concat() } else { [kept, mine].concat() };
        b.set(s, Value::Inputs(all));
    }

    /// A game's own line for a slot, set to what `plain` (reModel's own
    /// defaults) has there for this class.
    pub fn own_default(&mut self, class: ClassSel, s: Slot, b: &mut Bindings, plain: &Bindings) {
        let value = match plain.get(s) {
            Some(Value::Inputs(d)) => {
                let now = b.get(s).map_or(Vec::new(), |v| v.inputs().to_vec());
                let key = class == ClassSel::Keyboard;
                let other: Vec<Input> = now.into_iter().filter(|i| matches!(i, Input::Key(_)) != key).collect();
                let mine = Joy::of_class(class, d);
                Value::Inputs(if key { [mine, other].concat() } else { [other, mine].concat() })
            }
            Some(v) => v.clone(),
            None => return,
        };
        b.set(s, value);
        self.changed(Scope::Game, b);
    }

    /// [`Joy::reset_own`] for a slot that has no role.
    pub fn reset_slot(&mut self, class: ClassSel, s: Slot, b: &mut Bindings) {
        Joy::reset_own(class, b, s);
        self.changed(Scope::Game, b);
    }

    /// Whether the profile of the game's kind says something of this class
    /// for a role (`side`: the end of an analog, for its keys).
    pub fn kind_has(&self, class: ClassSel, b: &Bindings, role: RoleRef, side: Side) -> bool {
        let Some(r) = self.role_in(b, role) else { return false };
        let r = if side == Side::Button || class != ClassSel::Keyboard { r } else { RoleSlot { side, ..r } };
        self.under(b).and_then(|p| p.get(r)).is_some_and(|e| Joy::says(class, e))
    }

    fn says(class: ClassSel, e: &profile::Entry) -> bool {
        match class {
            ClassSel::Named => e.joy.is_some(),
            ClassSel::Pad => e.pad.is_some() || e.axis.is_some(),
            ClassSel::Keyboard => e.keys.is_some(),
        }
    }

    /// Every binding of one class back to its default: for all games of the
    /// kind (inputs this game does not have too), and in this game's own
    /// lines. The other classes, calibration and other games' own lines stay.
    pub fn reset_class(&mut self, class: ClassSel, b: &mut Bindings) {
        if self.changed_of(class, b).0 {
            let slots: Vec<RoleSlot> = self.under(b).iter().flat_map(|p| p.slots()).map(|s| s.0).collect();
            for s in slots {
                self.entry(b, s, |e| match class {
                    ClassSel::Named => e.joy = None,
                    ClassSel::Pad => (e.pad, e.axis) = (None, None),
                    ClassSel::Keyboard => e.keys = None,
                });
            }
            self.changed(Scope::Kind, b);
        }
        self.reset_game(class, b);
    }

    /// [`reset_class`](Self::reset_class) for this game alone: its own lines
    /// go, and the kind's stay.
    pub fn reset_game(&mut self, class: ClassSel, b: &mut Bindings) {
        let own: Vec<Slot> = b.slots().iter().map(|s| s.0).filter(|s| Joy::own_of(class, b, *s)).collect();
        for s in own {
            Joy::reset_own(class, b, s);
        }
        self.changed(Scope::Game, b);
    }

    /// The roles of the kind of cabinet, then the game's other inputs, each
    /// with its bindings by class.
    pub fn bindings(&self, b: &Bindings) -> Vec<RoleRow> {
        let own = b
            .slots()
            .iter()
            .map(|s| s.0)
            .filter(|&s| matches!(s, Slot::Axis(_) | Slot::Button(_)) && b.role_slot(s).is_none());
        let own = own.map(|s| Joy::role_of(b, s));
        b.kind()
            .into_iter()
            .flat_map(profile::roles)
            .map(|(p, r)| RoleRef::of(p, r))
            .chain(own)
            .map(|r| self.row(b, r))
            .collect()
    }

    fn row(&self, b: &Bindings, role: RoleRef) -> RoleRow {
        let slot = Joy::slot(b, role);
        let analog = Joy::analog(b, role);
        let profile = self.role_in(b, role).and_then(|r| self.under(b)?.get(r));
        let mut keys: Vec<Input> = Vec::new();
        let mut pads: Vec<Input> = Vec::new();
        let (mut key_from, mut pad_from) = (Source::Manifest, Source::Manifest);
        let mut axis = Axis::NONE;
        for s in slot.into_iter().chain(self.ends(b, role).into_iter().filter_map(|e| e.1).filter(|_| analog)) {
            let v = b.get(s).map(|v| v.inputs().to_vec()).unwrap_or_default();
            let (k, p): (Vec<Input>, Vec<Input>) = v.into_iter().partition(|i| matches!(i, Input::Key(_)));
            keys.extend(k);
            pads.extend(p);
            if let Slot::Axis(i) = s {
                (axis, pad_from) = (b.axis(i), b.source(s));
            } else if key_from != Source::Game {
                key_from = b.source(s);
            }
        }
        if !analog {
            pad_from = key_from;
        }
        let inputs = |v: &[Input], from: Source| Cell {
            tokens: v.iter().map(Input::token).collect(),
            text: v.iter().map(Input::text).collect::<Vec<_>>().join(", "),
            from,
            connected: true,
        };
        let mut pad = inputs(&pads, pad_from);
        if axis != Axis::NONE {
            pad.tokens.insert(0, axis.token());
            pad.text = if pad.text.is_empty() { axis.text() } else { format!("{}, {}", axis.text(), pad.text) };
        }
        let (joy, from) = match slot {
            Some(s) => (b.joy_for(s), b.joy_source(s)),
            // Not in this game: what the profile has for the others.
            None => match profile.and_then(|e| e.joy.as_deref()) {
                Some(v) => (v, Source::Profile),
                None => (&[][..], Source::Manifest),
            },
        };
        let text = |t: &JoyToken| {
            let name = if t.element.is_pad() { self.pad_name(t.device) } else { self.name_of(t.device) };
            format!("{} · {name}", self.token_label(t))
        };
        let named = Cell {
            tokens: joy.iter().map(JoyToken::to_string).collect(),
            text: joy.iter().map(text).collect::<Vec<_>>().join(", "),
            from,
            connected: joy.iter().all(|t| self.dev(t.device).is_some()),
        };
        let game_label = slot.map(|s| match s {
            Slot::Axis(_) => b.input_label(s),
            s => b.label(s),
        });
        let label = match role {
            RoleRef::Input(_) => game_label.clone().unwrap_or_default(),
            r => Joy::role_label(b, r),
        };
        RoleRow {
            role,
            label,
            game_label,
            analog,
            in_game: slot.is_some(),
            keyboard: inputs(&keys, key_from),
            pad,
            named,
        }
    }

    /// Every key the game's inputs can have: a button's, and those of each
    /// end of an analog.
    pub fn keys(&self, b: &Bindings) -> Vec<KeyRow> {
        let mut v = Vec::new();
        for r in self.bindings(b).into_iter().filter(|r| r.in_game) {
            if !r.analog {
                let label = r.game_label.unwrap_or(r.label);
                v.push(KeyRow { role: r.role, side: Side::Button, label, cell: r.keyboard });
                continue;
            }
            for (side, s) in self.ends(b, r.role) {
                let Some((s, value)) = s.and_then(|s| Some((s, b.get(s)?))) else { continue };
                let keys: Vec<&Input> = value.inputs().iter().filter(|i| matches!(i, Input::Key(_))).collect();
                let cell = Cell {
                    tokens: keys.iter().map(|i| i.token()).collect(),
                    text: keys.iter().map(|i| i.text()).collect::<Vec<_>>().join(", "),
                    from: b.source(s),
                    connected: true,
                };
                v.push(KeyRow { role: r.role, side, label: b.label(s), cell });
            }
        }
        v
    }

    /// Set the keys of a button (`Side::Button`) or of one end of an analog;
    /// `None`: say nothing of them here, what lies under shows. (A game's pad
    /// buttons, on the same line, stay.)
    pub fn set_keys(
        &mut self,
        at: &Target,
        side: Side,
        keys: Option<Vec<String>>,
        b: &mut Bindings,
    ) -> Result<(), JoyError> {
        let reserved = |k: &String| romset::bindings::RESERVED_KEYS.contains(&k.as_str());
        if keys.iter().flatten().any(reserved) {
            return Err(JoyError("reModel uses that key itself: pick another".into()));
        }
        let slot = match side {
            Side::Neg | Side::Pos => self.ends(b, at.role).into_iter().find(|e| e.0 == side).and_then(|e| e.1),
            _ => Joy::slot(b, at.role),
        };
        let role = self.role_in(b, at.role).map(|r| RoleSlot { side, ..r });
        if at.scope == Scope::Kind && role.is_none() || at.scope == Scope::Game && slot.is_none() {
            return Err(JoyError("This game has no such control".into()));
        }
        match (keys, at.scope, role, slot) {
            (Some(keys), ..) => {
                let rest = slot.and_then(|s| b.get(s)).map(|v| v.inputs().to_vec()).unwrap_or_default();
                let rest = rest.into_iter().filter(|i| !matches!(i, Input::Key(_))).collect();
                let keys = keys.into_iter().map(Input::Key).collect();
                self.put_inputs(at.scope, role, slot, true, keys, rest, b);
            }
            (None, Scope::Kind, Some(r), _) => self.entry(b, r, |e| e.keys = None),
            (None, _, _, Some(s)) => Joy::reset_own(ClassSel::Keyboard, b, s),
            _ => {}
        }
        self.changed(at.scope, b);
        Ok(())
    }

    /// Turn a wheel's or stick's direction round, a named device's or the
    /// pad's. Nothing for a pedal or button: a pedal the wrong way round
    /// would be pressed while nobody touches it.
    pub fn flip(&mut self, at: &Target, class: ClassSel, b: &mut Bindings) {
        let (role, slot) = (self.role_in(b, at.role), Joy::slot(b, at.role));
        let Some(s) = slot.filter(|_| Joy::analog(b, at.role) && Joy::two_way(b, at.role)) else { return };
        match class {
            ClassSel::Keyboard => return,
            ClassSel::Named => {
                let mut v = b.joy_for(s).to_vec();
                for t in &mut v {
                    t.part = match t.part {
                        Part::Whole => Part::Inverted,
                        Part::Inverted => Part::Whole,
                        p => p,
                    };
                }
                match (at.scope, role) {
                    (Scope::Kind, Some(r)) => self.entry(b, r, |e| e.joy = Some(v)),
                    _ => drop(b.set_joy(s, Some(v))),
                }
            }
            ClassSel::Pad => {
                let Slot::Axis(i) = s else { return };
                let a = b.axis(i);
                let a = Axis { invert: !a.invert, ..a };
                match (at.scope, role) {
                    _ if a.axis == PadAxis::None => return,
                    (Scope::Kind, Some(r)) => self.entry(b, r, |e| e.axis = Some(a)),
                    _ => drop(b.set(s, Value::Axis(a))),
                }
            }
        }
        self.changed(at.scope, b);
    }

    /// Whether the profile of `b`'s kind binds anything to this device.
    pub fn kind_uses(&self, key: DeviceKey, b: &Bindings) -> bool {
        let slots = self.under(b).into_iter().flat_map(Profile::slots);
        slots.flat_map(|(_, e)| e.joy.iter().flatten()).any(|t| t.device == key)
    }

    /// Whether the profile of `b`'s kind has a named device for a role.
    pub fn kind_drives(&self, role: RoleKind, b: &Bindings) -> bool {
        let entry = self.role_in(b, RoleRef::Role(role)).and_then(|r| self.under(b)?.get(r));
        entry.and_then(|e| e.joy.as_ref()).is_some_and(|j| !j.is_empty())
    }

    /// Whether a role is one of its cabinet's kind, so that it can be set for
    /// every game of the kind.
    pub fn shared(&self, b: &Bindings, role: RoleRef) -> bool {
        self.role_in(b, role).is_some()
    }

    // Capture.

    /// Wait for a named device to be moved for `target` (pads and keys are
    /// not looked at). Ends a capture or calibration already running.
    /// Where two units of a model have bindings and it is not known which is
    /// which, that is asked first ([`CaptureState::Which`]; a pad can answer
    /// too): a page that binds a pad by name starts one of these before.
    pub fn capture_start(&mut self, target: Target, b: &Bindings, now: Instant) {
        self.adding = false;
        self.capture_begin(target, b, now);
    }

    /// [`capture_start`](Self::capture_start), and what is caught goes beside
    /// the devices the role has, rather than in their place.
    pub fn capture_add(&mut self, target: Target, b: &Bindings, now: Instant) {
        self.adding = true;
        self.capture_begin(target, b, now);
    }

    fn capture_begin(&mut self, target: Target, b: &Bindings, now: Instant) {
        if self.ask_before(target, b) {
            return self.polled(now);
        }
        let want = match (Joy::analog(b, target.role), Joy::two_way(b, target.role)) {
            (true, true) => Want::Steer,
            (true, false) => Want::Pedal,
            _ => Want::Button,
        };
        let named = self.devs.iter().filter(|d| self.active(d));
        let values = named.flat_map(|d| d.raw.iter().map(|(e, v)| (d.key, *e, *v)));
        let values: Vec<_> = values.collect();
        let named = self.devs.iter().filter(|d| self.active(d));
        let firsts = named.flat_map(|d| d.first.iter().map(|(e, v)| ((d.key, *e), *v))).collect();
        // Turning the wheel does not answer what shifts up.
        let drive = self.analogs(b).into_iter().filter(|_| want == Want::Button);
        let leave = drive.map(|(t, _)| (t.device, t.element)).filter(|l| l.1.kind == ElementKind::Axis).collect();
        let capture = Capture::new(want, now, values).knowing(firsts, leave);
        self.cal = None;
        self.polled(now);
        self.capture = Some(Running { target, capture, asked: None });
    }

    /// The capture's state; what it caught is bound here. Ended states are
    /// said once, then it is `Idle`.
    pub fn capture_poll(&mut self, b: &mut Bindings, now: Instant) -> CaptureState {
        self.polled(now);
        if let Some(s) = self.which_first(b, now) {
            return s;
        }
        let Some(run) = &mut self.capture else { return CaptureState::Idle };
        if let Some((got, held_by, text)) = &run.asked {
            return CaptureState::Conflict { token: got.token, held_by: *held_by, text: text.clone() };
        }
        let target = run.target;
        match run.capture.poll(now) {
            capture::State::Waiting { moving, let_go, again } => CaptureState::Waiting { moving, let_go, again },
            capture::State::Got(got) => self.captured(target, got, false, b),
            capture::State::Lost(name) => {
                self.capture = None;
                CaptureState::Lost(name)
            }
            capture::State::TimedOut => {
                self.capture = None;
                CaptureState::TimedOut
            }
        }
    }

    fn captured(&mut self, target: Target, got: Got, take: bool, b: &mut Bindings) -> CaptureState {
        let (token, moves_with) = (got.token, got.moves_with.clone());
        match self.bind(&target, Token::Joy(token), How { take, add: self.adding }, b) {
            Ok(()) => {
                // A guess never replaces a measurement.
                let measured = self.cal(token.device, token.element).is_some_and(|c| !c.provisional);
                if let Some(c) = got.cal.filter(|_| !measured) {
                    self.known(token.device).axes.insert(token.element, c);
                    self.ends.remove(&(token.device.model, token.element));
                }
                self.capture = None;
                CaptureState::Bound { token, moves_with }
            }
            Err(Refused::Conflict { held_by, text }) => {
                if let Some(run) = &mut self.capture {
                    run.asked = Some((got, held_by, text.clone()));
                }
                CaptureState::Conflict { token, held_by, text }
            }
            Err(Refused::No(_)) => {
                self.capture = None;
                CaptureState::Idle
            }
        }
    }

    /// Answer a conflict: `true` moves the element to the new role, `false`
    /// leaves everything as it was. Nothing if none was asked.
    pub fn capture_answer(&mut self, move_it: bool, b: &mut Bindings) -> CaptureState {
        match self.capture.as_mut().and_then(|r| Some((r.target, r.asked.take()?.0))) {
            Some((target, got)) if move_it => self.captured(target, got, true, b),
            Some(_) => {
                self.capture = None;
                CaptureState::Idle
            }
            None => CaptureState::Idle,
        }
    }

    /// Stop a capture; nothing it saw is kept.
    pub fn capture_cancel(&mut self) {
        self.capture = None;
        self.which_dropped();
    }

    // Calibration.

    /// Calibrate a connected named device: all of it, or `parts` again.
    pub fn calibrate_start(&mut self, key: DeviceKey, parts: &[CalPart], now: Instant) -> Result<(), JoyError> {
        let d = self.need(key)?;
        if self.class(d) != Class::Named {
            return Err(JoyError(format!("{} is used as a gamepad", d.name)));
        }
        if self.ignored(key.model) {
            return Err(JoyError(format!("{} is ignored", d.name)));
        }
        let cal = Calibration::new(&d.name, now, d.raw.iter().map(|(e, v)| (*e, *v)), parts).firsts(d.first.clone());
        self.capture_cancel();
        self.polled(now);
        self.cal = Some((key, wheel_steps::Measuring::Cal(Box::new(cal))));
        Ok(())
    }

    /// The calibration's step; None when none is running. The last step
    /// (`Done`, `Failed`) is said once: what it measured is then in place,
    /// and [`save`](Self::save) keeps it. `Done` lists what was found, for
    /// [`bind_found`](Self::bind_found).
    pub fn calibrate_poll(&mut self, now: Instant) -> Option<CalStep> {
        self.polled(now);
        let (key, c) = self.cal.as_mut()?;
        let (key, step) = (*key, c.poll(now));
        match &step.step {
            cal::Step::Done(s) => {
                self.cal = None;
                self.measured(key, s);
            }
            cal::Step::Failed(_) => self.cal = None,
            _ => {}
        }
        Some(step)
    }

    /// Bind a calibrated device's wheel, pedals and gears for every game of
    /// `b`'s kind (what it has no role for stays unbound). Nothing is bound
    /// while it is not known which of two of its model is which; that is
    /// looked at once, so a set is never left half bound by it. Another
    /// refusal does not stop the rest: the first is returned.
    pub fn bind_found(&mut self, key: DeviceKey, s: &cal::Summary, b: &mut Bindings) -> Result<(), JoyError> {
        self.bind_found_at(Scope::Kind, key, s, b)
    }

    /// [`bind_found`](Self::bind_found), for the kind or for `b`'s game alone.
    pub fn bind_found_at(
        &mut self,
        scope: Scope,
        key: DeviceKey,
        s: &cal::Summary,
        b: &mut Bindings,
    ) -> Result<(), JoyError> {
        self.settle();
        self.order_open(key.model, b)?;
        let mut result = Ok(());
        for &(found, element, part) in &s.found {
            let cal::Found::Role(role) = found else { continue };
            let at = Target { role: RoleRef::Role(role), scope };
            let lacks = scope == Scope::Game && Joy::slot(b, at.role).is_none();
            if self.role_in(b, at.role).is_none() || lacks {
                continue;
            }
            let token = Token::Joy(JoyToken { device: key, element, part });
            let refused = match self.bind_as_is(&at, token, How { take: true, add: false }, b) {
                Ok(()) => continue,
                Err(Refused::No(e)) => e,
                Err(Refused::Conflict { text, .. }) => JoyError(text),
            };
            result = result.and(Err(refused));
        }
        result
    }

    pub fn calibrate_skip(&mut self, now: Instant) {
        if let Some((_, c)) = &mut self.cal {
            c.skip(now);
        }
    }

    /// Stop a calibration and keep the parts it is done with: measured, and
    /// to be bound with [`bind_found`](Self::bind_found). What was not found
    /// stays as it was before.
    pub fn calibrate_leave(&mut self) -> Option<(DeviceKey, cal::Summary)> {
        let (key, c) = self.cal.take()?;
        let s = c.leave()?;
        self.measured(key, &s);
        Some((key, s))
    }

    fn measured(&mut self, key: DeviceKey, s: &cal::Summary) {
        self.known(key).axes.extend(s.axes.iter().copied());
        // (What the driver says is not written down as measured, and what was
        // measured before may be of another setting.)
        let read = self.range_read(key.model).is_some();
        if s.rotation.is_some() {
            let k = self.known(key);
            k.rotation = if read { k.rotation } else { s.rotation };
            k.measured = !read;
        }
        self.ends.retain(|k, _| k.0 != key.model || !s.axes.iter().any(|a| a.0 == k.1));
    }

    /// Stop a calibration; nothing it saw is kept.
    pub fn calibrate_cancel(&mut self) {
        self.cal = None;
    }
}

#[cfg(test)]
pub(crate) mod tests;
