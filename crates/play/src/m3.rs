//! A Model 3 set played in the player's window (docs/hw/model3.md, "A
//! window to play in"): a [`Session`] the player (`Play`, main.rs) owns
//! while the set runs, in its own window and on its own GPU device, as a
//! Model 2 game runs there; started from the launcher, by `--game SET`,
//! or straight away by `remodel-play --model3 SET` (`remodel-play-m3`,
//! `make m3-play`), which is the same player with no launcher behind it.
//! It has the Model 2 player's Esc menu, settings and control remapping
//! (`menu`), as far as they apply.
//!
//! The board model runs on a thread of its own, a frame a display refresh
//! when the display is near the board's 60 Hz (59.95 Hz runs it 0.08%
//! slow, the sound with it), else a frame every sixtieth of a second by
//! the clock (variable refresh, the exact speed, another display rate,
//! or a board model too slow to keep up): the Model 2 player's pacing
//! (`crate::pacing`, `crate::sync`, `crate::sound::Rate`). Each frame it
//! sends the picture's list of polygons
//! (`model3::draw::list`) to the window, which draws it on the GPU
//! (`gpu::m3`), and the bytes the game sent its sound board to a third
//! thread, which runs that board and feeds the audio device. Keys and a
//! gamepad work the game's controls (`model3::controls`).
//!
//! What the player gives a session: the window, the GPU device and queue
//! and the surface's configuration ([`Host`]), the surface to draw into
//! at each redraw, the gamepads, the window's events, and a way to wake
//! its event loop ([`Waker`]). What a session gives back: the end of the
//! run ([`Ended`]), once its threads are joined and its GPU resources
//! dropped.

mod aim;
pub(crate) mod binds;
mod check;
mod feel;
pub(crate) mod launch;
mod lever;
pub(crate) mod linked;
pub(crate) mod menu;
mod perf;
mod photo;
mod picture;
mod pictures;
pub(crate) mod preview;
mod report;
pub(crate) mod rumble;
mod seated;
mod surround;
mod switches;
pub(crate) mod taped;

use crate::saves::{loaded_said, resume_in, slot_in, slot_said};
use crate::shortcuts::Shortcut;
use crate::theme::Level;
use crate::watch;
use crate::Src;
use binds::{Bind, Does, Input, Layout};
use gilrs::{Button, EventType, GamepadId, Gilrs};
use model3::controls::{self, Control, Kind};
use model3::pci13::SheetsSent;
use model3::{draw, kept, keys, rom, scene, Machine};
use pictures::{Carry, Pictures};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

/// What a Model 3 session plays with: the set and its files, and the
/// player's options that reach it. There is no command line of its own:
/// `remodel-play`'s one parser (`crate::options`, `crate::args`) reads
/// every option once for both boards, and `crate::args::model3` builds
/// this from it, for `--model3 SET`, `--game SET` and the launcher alike.
pub(crate) struct Args {
    /// The set, then the sets it borrows chips from.
    pub(crate) names: Vec<String>,
    pub(crate) rom: PathBuf,
    pub(crate) eeprom: Option<PathBuf>,
    pub(crate) kept: Option<PathBuf>,
    pub(crate) sound: bool,
    pub(crate) jit: bool,
    /// `--keys`: the script of switches and dials by frame.
    pub(crate) keys: keys::Keys,
    /// The session's own end (`REMODEL_M3_ARGS`; the player's `--seconds`
    /// ends the player, for both boards).
    pub(crate) seconds: Option<f64>,
    pub(crate) frames: Option<u64>,
    pub(crate) fast: bool,
    pub(crate) stats: bool,
    /// `--perf-log`, and the file it names.
    pub(crate) perf_log: Option<Option<PathBuf>>,
    /// `--refresh`: the display's rate when the window system does not
    /// say it.
    pub(crate) refresh: Option<f64>,
    /// `--vrr`: variable refresh for this run, over the saved setting.
    pub(crate) vrr: Option<bool>,
    /// `--overlay`: the performance overlay for this run (never saved).
    pub(crate) overlay: Option<crate::overlay::Mode>,
    /// The player's command-line settings layer (`Settings::cli`: the
    /// picture styles, smooth motion, run-ahead, the sound levels, the
    /// rumble, `wide`, `render`, ...), put over the set's own for this run.
    pub(crate) cli: crate::settings::Layer,
    /// `--aspect W:H` wider than 4:3, which no setting holds.
    pub(crate) aspect_wide: Option<f32>,
    pub(crate) shot: Option<PathBuf>,
    /// The frames F5 and F9 are taken as pressed at.
    pub(crate) quick_at: (Option<u64>, Option<u64>),
    /// `--reset-at`: the frame the menu's Start the game over is taken as chosen at.
    pub(crate) reset_at: Option<u64>,
    /// The pad's buttons by time (seconds from the session's start):
    /// `REMODEL_M3_ARGS`'s `--nav` (the player's own reaches every session).
    pub(crate) nav: std::collections::VecDeque<(f64, crate::pad::Event)>,
    /// Started by the launcher: the menu goes back to it.
    pub(crate) from_launcher: bool,
    /// `--home`: the set's folder for its saves and its still.
    pub(crate) home: Option<PathBuf>,
    /// `--load-state`, or the launcher's resume or slot: the state to
    /// start from.
    pub(crate) load: Option<PathBuf>,
    /// `--photo`: photo mode's scripted sessions, and `--photo-history`:
    /// the seconds of pictures its time scrub reaches back.
    pub(crate) photo: std::collections::VecDeque<crate::photo::Script>,
    pub(crate) photo_history: f64,
    /// `--photo-dir`: where photos go (else `crate::photo::dir`'s).
    pub(crate) photo_dir: Option<PathBuf>,
    /// `--cheats NAME,..`: the set's cheats on from the start (its poke
    /// table's names, `make m3-ram-pokes`), for a scripted run; the menu's
    /// Cheats page turns them on and off.
    pub(crate) cheats: Vec<String>,
    /// `REMODEL_M3_ARGS`'s `--ff-log` (the player's own is opened by the
    /// player and reaches every session).
    pub(crate) ff_log: Option<PathBuf>,
    /// Link play (`linked`): this many machines on one screen, or this
    /// window's cabinet of a network session.
    pub(crate) link: Option<LinkAsk>,
    /// The launcher's attract mode preview (`preview`), as a Model 2
    /// game's `Session::preview`: no input, quieter, never saved, drawn
    /// into the launcher's picture.
    pub(crate) preview: bool,
    /// `--record`, `--replay` (`taped`).
    pub(crate) tape: Option<taped::Tape>,
}

impl Args {
    /// A run whose controls are not a person's: `--keys`, `--replay`.
    fn scripted(&self) -> bool {
        !self.keys.is_empty() || matches!(self.tape, Some(taped::Tape::Replay(_)))
    }
}

/// The link play a Model 3 session is asked for.
pub(crate) enum LinkAsk {
    /// `players` machines on one screen, a seat each.
    Screen(usize),
    /// This window's cabinet of an agreed network session.
    Net(Box<(linknet::Session, linknet::Params)>),
}

/// What the board model sends the window for a frame.
struct Frame {
    /// The board model's frame it is of.
    frame: u64,
    list: draw::List,
    /// The 2D layers behind and in front.
    layers: [Vec<u8>; 2],
    /// What of the texture sheets has changed, when something has.
    sheets: Option<SheetsSent>,
    /// The 2D layers alone are new: the 3D picture is the one shown
    /// before (`list` is empty, for when there is none), as the board
    /// keeps showing the last picture the game asked for ([`STILL`]).
    still: bool,
    /// Smooth motion: the scene as listed, matched with the picture
    /// before's, for the in-betweens drawn before the next picture
    /// (`model3::smooth`); None when it is off, and for the 2D layers
    /// alone.
    between: Option<Arc<model3::smooth::Between>>,
    /// How its HUD's 3D parts moved with the 2D at the edges
    /// (`model3::hud_edges`): its in-betweens' move the same.
    hud: model3::hud_edges::Moves,
    /// When its frame was due on a steady clock (the refresh that made it
    /// due, or its place on the board's clock): what an in-between's place
    /// between it and the picture before is reckoned from.
    steady: Instant,
}

impl Frame {
    /// This frame shown after `before`: a frame of the 2D layers alone
    /// keeps the 3D picture `before` had.
    fn after(mut self, before: Option<Frame>) -> Frame {
        if let Some(before) = before.filter(|_| self.still) {
            (self.list, self.still, self.frame, self.hud) = (before.list, before.still, before.frame, before.hud);
        }
        if self.still {
            // The picture stands: no in-betweens.
            self.between = None;
        }
        self
    }
}

/// These sheets, and `newer` after them: as one.
fn sheets_then(older: Option<SheetsSent>, newer: Option<SheetsSent>) -> Option<SheetsSent> {
    match (older, newer) {
        (Some(o), Some(n)) => Some(o.then(n)),
        (o, n) => n.or(o),
    }
}

/// `sent` put in `sheets`, all of the sheets as last sent.
fn keep_sheets(sheets: &mut Vec<u16>, sent: SheetsSent) {
    match sent {
        SheetsSent::Whole(whole) => *sheets = whole,
        SheetsSent::Parts(parts) => {
            // Parts of sheets never sent whole: of sheets all 0 till then,
            // as the device's and the GPU's are.
            sheets.resize(model3::pci13::level_from(model3::pci13::LEVELS), 0);
            parts.iter().for_each(|p| p.put_in(sheets));
        }
    }
}

/// A frame dropped before it was drawn hands its sheets to the next.
/// A frame of the 2D layers alone keeps the 3D picture of the one dropped.
impl Carry for Frame {
    fn carry(&mut self, mut older: Frame) {
        self.sheets = sheets_then(older.sheets.take(), self.sheets.take());
        if self.still {
            (self.list, self.still, self.frame, self.hud) = (older.list, older.still, older.frame, older.hud);
            self.between = None;
        }
    }
}

/// What the board model sends the lister for a frame.
struct Scene {
    /// The board model's frame it is of.
    frame: u64,
    /// The 3D device as it was when the game asked for the picture; None
    /// for the 2D layers alone ([`STILL`]).
    device: Option<model3::pci13::Device>,
    tiles: model3::tiles::Device,
    /// What of the texture sheets has changed since the scene before.
    sheets: Option<SheetsSent>,
    /// When its frame was due: the refresh that made it due, or the
    /// frame's start on the board's clock.
    due: Instant,
    /// The same on a steady clock: the refresh that made it due, or the
    /// frame's place on the board's clock (`Frame::steady`).
    steady: Instant,
}

/// What the threads share.
#[derive(Default)]
struct Shared {
    /// The newest scene not yet listed, and the word that there is one.
    scene: Mutex<Option<Scene>>,
    scene_sent: std::sync::Condvar,
    /// A scene listed (or replaced before it was), given back for its
    /// memory to be copied into again: the board model's copies then
    /// take only what changed (`pci13::Device::give_back`).
    spare: Mutex<Option<Scene>>,
    /// How many points wider than the screen the next picture is to be,
    /// on each side.
    more: AtomicUsize,
    /// The set's HUD at the edges of a wide picture (`model3::hud_edges`;
    /// None: it stays in the middle), and the setting that puts it there
    /// (`hud_edges`, "HUD position", the Model 2 player's own).
    wide_hud: Option<model3::hud_edges::WideHud>,
    hud_edges: AtomicBool,
    /// The frames listed and not yet drawn (`pictures`: following the
    /// display, a queue the window shows oldest first).
    frame: Mutex<Pictures<Frame>>,
    /// For `--stats` and the end's report: from a frame's being due to its
    /// picture's being listed, ms, in all and since the last line; and
    /// how many took over a refresh, likewise.
    ready: Mutex<[crate::pacing::Hist; 2]>,
    ready_over: [AtomicU64; 2],
    /// Since the last `--stats` line: the intervals between the window's
    /// surface textures coming (a refresh each when it follows the
    /// display), under 8 ms, 8 to 25 and over 25.
    acquires: [AtomicU64; 3],
    /// A network session as its panel and a report have it ([`net_tick`]).
    net: Mutex<NetShown>,
    /// How far each control is held or turned, and the player's tuning
    /// (`feel`: the board model makes `controls::set`'s amounts of it).
    held: Mutex<feel::Held>,
    /// Frames run, and time spent running them (microseconds).
    frames: AtomicU64,
    busy: AtomicU64,
    /// Frames that took more than a frame's time, and the longest.
    slow: AtomicU64,
    longest: AtomicU64,
    /// Pictures the game asked for, those the lister made a list of, and
    /// the lister's time: in all and at most (microseconds).
    asked: AtomicU64,
    /// Frames the game asked for no picture in, with its last still up (not
    /// the 2D layers alone, sent every frame): the overlay's `quiet`.
    quiet: AtomicU64,
    listed: AtomicU64,
    listing: AtomicU64,
    listing_longest: AtomicU64,
    /// For `--stats`, since its last line: lists made and the longest,
    /// pictures drawn and the longest (microseconds).
    lately: [AtomicU64; 4],
    /// What the window's presents showed (`pacing::Presents`), and the
    /// pictures replaced before they were presented: a scene the lister
    /// had not got to, or a list the window had not drawn.
    shown: Mutex<crate::pacing::Shown>,
    dropped: AtomicU64,
    /// Following the display: the frames its refreshes have made due that
    /// the board model has not run yet, and when the window last counted
    /// them; the board model waits on `ticked` for them.
    ticks: Mutex<Ticks>,
    ticked: std::sync::Condvar,
    /// The window's choice: game frames a refresh when the board model
    /// follows the display (f64 bits; 0: the clock paces), and the
    /// display's rate (f64 bits).
    per_refresh: AtomicU64,
    hz: AtomicU64,
    /// The board model's frames take longer than a refresh
    /// (`crate::sync::Sync`), so the clock paces.
    behind: AtomicBool,
    /// Frames paced by the display and by the clock: in all, and since
    /// the last `--stats` line.
    paced: [AtomicU64; 2],
    quit: AtomicBool,
    /// F5 and F9, or the menu's slots: save the state to a slot, or load
    /// it, between this frame and the next ([`Shared::ask`]).
    save: AtomicU8,
    load: AtomicU8,
    /// The menu's Start the game over: power the board off and on between this
    /// frame and the next (`switches::power_cycle`); and, once it has, the
    /// window's picture is to go (the game draws its own when it asks).
    reset: AtomicBool,
    /// The reset asked for is Factory settings': the cabinet's files go
    /// first and the board starts as a new cabinet (`switches::power_cycle`).
    factory: AtomicBool,
    /// The cabinet settings chosen while the game ran (`crate::cabset`),
    /// handed over with the menu's Restart the game now: the power cycle
    /// writes them into the kept file and the board's EEPROM.
    cabinet: Mutex<Option<crate::cabset::Pending>>,
    /// Keep what the cabinet keeps in its file now, between frames (the
    /// menu opened: its Cabinet page reads the file), then false again.
    keep_kept: AtomicBool,
    blank: AtomicBool,
    /// Operator mode's start: the frames the test switch is still to be
    /// held, which opens the game's test menu (`switches::tap_test`).
    test_tap: AtomicU32,
    /// The save states loaded this session, in order (file names), for a
    /// report (`report`).
    states: Mutex<Vec<String>>,
    /// The player's cheats (docs/play.md, "Cheats"): those the board model
    /// holds, those the menu asked for since, and every one on this session.
    cheats: Mutex<Cheats>,
    /// The menu is open: the board model waits, a tick a frame.
    paused: AtomicBool,
    /// The launcher's Settings picture of a preview (0: none): the board
    /// model waits, as paused, once the machine is at this frame
    /// (`Session::preview_hold_at`).
    hold_at: AtomicU64,
    /// The menu's Link play sound, changed: for the board model's link set
    /// (`link::LinkSet::set_audio`) between this frame and the next.
    link_audio: Mutex<Option<crate::link::Audio>>,
    /// The menu's sound levels changed (dB: effects, music), for the other
    /// machines' sound boards (`link::LinkSet::set_mix`); and the link
    /// set's sound slots (bit i: `sounds[i]`) the link audio mode has
    /// stopped, whose streams the window closes.
    link_mix: Mutex<Option<(f32, f32)>>,
    streams_off: AtomicU64,
    /// Start the game over in link play on one screen: sound boards the window made
    /// again (slot, sound) for the slots the link audio mode wants and that
    /// had none, their streams opened and kept on the window's thread, for
    /// the board model to put in at the reset (`switches::restart_link`),
    /// as Model 2's Start the game over, a new session, makes them.
    link_reopened: Mutex<Vec<(usize, Sound)>>,
    /// The bezel surround's signals (`crate::surround::session`): the
    /// window drew something that reads them at its last redraw, and what
    /// the board model read of this machine after its last frame (through
    /// its signal port, `model3::signals`, as a Model 2 player reads its
    /// machine): the window does not own the machine.
    signals_wanted: AtomicBool,
    signals: Mutex<Option<crate::surround::Signals>>,
    /// What the board model's side has to tell the player, at the levels
    /// the Model 2 player's notices have: the menu shows it in a corner.
    notes: Mutex<Vec<(Level, String)>>,
    /// Why the board model stopped, if it did.
    stopped: Mutex<Option<Stopped>>,
    /// A replay's end: the exit code it gives the player (`taped`).
    replayed: Mutex<Option<i32>>,
    /// Whether the load last asked for (`load`) took: what the menu that
    /// asked waits for (`Session::load_slot`).
    load_answer: Mutex<Option<bool>>,
    /// Where the game was left is kept as its resume state (`keep_resume`).
    place_kept: AtomicBool,
    /// `--photo`: the frame the board model waits at for photo mode (0:
    /// none), and its word that it is waiting there (`photo`).
    photo_at: AtomicU64,
    photo_due: AtomicBool,
    /// The frame of the last scene sent to the lister, and of the last
    /// it listed.
    sent_frame: AtomicU64,
    listed_frame: AtomicU64,
    /// Smooth motion's in-betweens are drawn: the lister takes each scene
    /// for them (`model3::smooth`), else it lists them alone.
    smooth: AtomicBool,
    /// Photo mode's history of the pictures listed (`model3::photo`), and
    /// the loads, resets and run-ahead changes since the start: each
    /// starts the pictures afresh (`lister`).
    history: Option<Arc<model3::photo::History>>,
    loads: AtomicU64,
    /// The game's lever aims a sight now (`lever::Use`).
    sight_aims: AtomicBool,
    /// Run-ahead (`model3::runahead`): the frames the menu's row asks for
    /// (0: off), and whether the board model turned it off for not keeping
    /// up (until the row is set again). And for the row's note and the
    /// end's report: the board model's own frame and the copy, in seconds
    /// (f64 bits, kept as running averages, `note_ahead`), and the time
    /// run-ahead took in all (microseconds: the copies, and the frames
    /// ahead), the frames it ran for, and the game's own frames' time in
    /// those.
    run_ahead: AtomicU32,
    run_ahead_dropped: AtomicBool,
    frame_cost: AtomicU64,
    copy_cost: AtomicU64,
    ahead: [AtomicU64; 4],
    /// The rumble's bytes, the real machine's, a frame at a time
    /// (`rumble`).
    ff: rumble::Feed,
}

/// The board model's frame rate (Hz).
const FPS: f64 = 60.0;

/// Frames without a picture asked for after which the 2D layers go to
/// the window alone, a frame each, over the last picture: the board's
/// 2D layers are on the screen every frame whether a 3D picture is asked
/// for or not, and a game in its test menu draws on them alone (`vf3a`
/// asks for none in it). Fewer than this is a game drawing at 30 or 20
/// frames a second, whose pictures bring the layers with them.
const STILL: u32 = 4;

/// Frames the display's refreshes may have made due before the board
/// model runs them; past this they are dropped (a board model that fell
/// behind catches up at most this far, rather than run fast).
const OWED_MOST: u64 = 2;

/// Following the display: the frames its refreshes have made due.
#[derive(Default)]
struct Ticks {
    owed: u64,
    at: Option<Instant>,
}

/// The player's cheats, between the window and the board model, by the
/// poke table's names: the board model holds `on` (`bus.holds`, written
/// before every frame, run-ahead's frames' too); the menu's toggle asks
/// for `wanted`, which the board model takes between frames.
#[derive(Default)]
struct Cheats {
    on: Vec<String>,
    wanted: Option<Vec<String>>,
    /// Every cheat that has been on this session (a report's: one turned
    /// off again may still have changed the game).
    ever: Vec<String>,
}

impl Shared {
    /// The board model holds `machine`'s cheats now (a load, a reset, the
    /// menu's toggle taken): what the menu shows.
    fn cheats_held(&self, machine: &Machine) {
        let mut c = self.cheats.lock().unwrap();
        c.on = machine.bus.holds.iter().map(|h| h.name.clone()).collect();
        for n in c.on.clone() {
            if !c.ever.contains(&n) {
                c.ever.push(n);
            }
        }
    }

    /// The cheats on as the menu shows them: those asked for, else held.
    fn cheats_shown(&self) -> Vec<String> {
        let c = self.cheats.lock().unwrap();
        c.wanted.clone().unwrap_or_else(|| c.on.clone())
    }

    /// A save state was loaded (for a report).
    fn loaded(&self, file: &Path) {
        let name = file.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        self.states.lock().unwrap().push(name);
    }

    fn note(&self, level: Level, text: impl Into<String>) {
        self.notes.lock().unwrap().push((level, text.into()));
    }

    fn answer_load(&self, took: bool) {
        *self.load_answer.lock().unwrap() = Some(took);
    }

    /// Ask for slot `slot` (0 the quick save) to be saved or loaded
    /// (`what`: `save` or `load`), between this frame and the next.
    fn ask(what: &AtomicU8, slot: u8) {
        what.store(slot + 1, Ordering::Relaxed);
    }

    /// The slot asked for, if one was: once.
    fn asked(what: &AtomicU8) -> Option<u8> {
        what.swap(0, Ordering::Relaxed).checked_sub(1)
    }
}

/// What the session's threads tell the player's event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// A frame has run; with a picture to draw or not.
    Frame(bool),
    /// The board model has stopped (its run is over, or it was told to
    /// stop) and has kept what it keeps.
    Done,
}

/// How the session's threads wake the player's event loop.
pub type Waker = Arc<dyn Fn(Wake) + Send + Sync>;

// ------------------------------------------------------------- sound

/// A Model 3 set's sound boards as the shared sound thread runs them
/// (`crate::sound::Board`): the sound board and the music board if the set
/// has one, fed a frame's MIDI bytes from the main board at a time.
pub struct Boards {
    boards: model3::audio::Sound,
    /// The one level of a set with no music board (`level`).
    level: f32,
    /// Stereo samples made since the thread started.
    made: u64,
}

/// The boards' samples (44.1 kHz) a frame of the board model's makes.
const A_FRAME: usize = (::sound::board::SAMPLE_RATE as f64 / 60.0) as usize;

/// The sound as the board model's thread drives it, and the session's
/// view of it (its menu's levels, the overlay, the end's report).
type Sound = crate::sound::Sound<Boards>;
type Heard = crate::sound::Handle<Boards>;

impl Boards {
    /// The set's boards at the levels given (dB: sound board, music board).
    fn new(mut boards: model3::audio::Sound, mix: (f32, f32)) -> Boards {
        boards.set_diagnostics(false);
        let mut b = Boards { boards, level: 1.0, made: 0 };
        crate::sound::Board::set_mix(&mut b, mix.0, mix.1);
        b
    }
}

impl crate::sound::Board for Boards {
    type Feed = Vec<u8>;
    const RATE: u32 = ::sound::board::SAMPLE_RATE;

    fn feed(&mut self, bytes: Vec<u8>, pcm: &mut Vec<i16>) {
        bytes.into_iter().for_each(|b| self.boards.midi_in(b));
        self.boards.run(A_FRAME, pcm);
        self.made += (pcm.len() / 2) as u64;
    }

    /// Counted here, not in the boards' state: what the game asks for
    /// (`A_FRAME` a frame) counts from the thread's start too.
    fn samples(&self) -> u64 {
        self.made
    }

    fn save(&self) -> Vec<u8> {
        ::state::to_bytes(&self.boards)
    }

    /// Go on from the boards' saved state; as they were if it will not load.
    fn load(&mut self, saved: &[u8]) -> Result<(), String> {
        use ::state::State as _;
        let board = &mut self.boards;
        let before = ::state::to_bytes(&*board);
        let mut r = ::state::Reader::new(saved);
        let loaded = board.load(&mut r).map_err(|e| e.to_string()).and_then(|()| {
            r.done().then_some(()).ok_or_else(|| "the sound boards' state goes on past its end".to_string())
        });
        if loaded.is_err() {
            board.load(&mut ::state::Reader::new(&before)).expect("the boards' own state loads");
        }
        loaded
    }

    fn set_mix(&mut self, sound_db: f32, music_db: f32) {
        self.boards.set_mix(sound_db, music_db);
        // A set with no music board has one level (`--sound-db`, the menu's
        // Volume), which its boards' mix leaves alone: it scales the output.
        // The game's own level (`oceanhun`'s, `skichamp`'s) is in the boards'
        // mix either way, so it holds whatever this is set to.
        self.level = if self.boards.music.is_some() { 1.0 } else { ::sound::gain(sound_db) };
    }

    fn level(&self) -> f32 {
        self.level
    }
}

/// The set's sound board, and its music board if it has one.
fn boards(set: &rom::Set, mix: (f32, f32)) -> Result<model3::audio::Sound, String> {
    let mut sound = model3::audio::Sound::new(set)?;
    sound.set_mix(mix.0, mix.1);
    Ok(sound)
}

/// Link play on one screen: machine `seat`'s (of `n`) sound boards, if the
/// link audio mode `audio` gives it a share (`link::Audio::gains`, as
/// Model 2's link play makes them), at the levels `mix`: at a session's
/// start, and at Start the game over for a slot that had none
/// (`Session::reopen_link_sounds`).
fn link_board(
    set: &rom::Set,
    audio: crate::link::Audio,
    seat: usize,
    n: usize,
    mix: (f32, f32),
) -> Option<model3::audio::Sound> {
    audio.gains(seat, n)?;
    let mut b =
        model3::audio::Sound::new(set).inspect_err(|e| eprintln!("no sound for machine {}: {e}", seat + 1)).ok()?;
    b.set_mix(mix.0, mix.1);
    Some(b)
}

/// A link machine's sound boards started on the shared sound thread: the
/// sound for the board model, its stream for the window to keep (on the
/// thread that opened it) and its thread for the window to join.
fn start_link_sound(
    board: model3::audio::Sound,
    mix: (f32, f32),
) -> Option<(Sound, Option<crate::sound::Stream>, Option<JoinHandle<()>>)> {
    let mut snd = Sound::start(Boards::new(board, mix)).inspect_err(|e| eprintln!("no sound: {e}")).ok()?;
    let (stream, thread) = (snd.take_stream(), snd.take_thread());
    Some((snd, stream, thread))
}

// ------------------------------------------------------ the board model

struct Game {
    machine: Machine,
    controls: Vec<Control>,
    script: keys::Keys,
    eeprom: Option<PathBuf>,
    kept: Option<PathBuf>,
    /// The set's name, its home (`home_of`) and the folder of its save
    /// states (`crate::saves`' names: `quick.save`, `slot1.save`,
    /// `resume.save`; a link session's own, `linked::saves_dir`).
    set: String,
    home: PathBuf,
    saves: PathBuf,
    /// The frames F5 and F9 are taken as pressed at (`--quick-save-at`,
    /// `--quick-load-at`).
    quick_at: (Option<u64>, Option<u64>),
    /// `--reset-at`.
    reset_at: Option<u64>,
    /// `--load-state`: the state to go on from before the first frame.
    load_first: Option<PathBuf>,
    /// Started from power-on: leaving it keeps the resume state it replaces
    /// (`saves::replace_resume`, as a Model 2 game's).
    fresh: bool,
    /// Keep where the game was left (`resume.save`) at the end: not for a
    /// `--keys` script's run.
    resume: bool,
    /// The set's cheats (its poke table's labelled lines,
    /// `romset::pokes::m3_cheats`).
    cheat_defs: Vec<romset::pokes::Poke>,
    /// Link play (`linked`): nothing in a single game.
    link: LinkPart,
    /// The recording being made or played back.
    tape: taped::Running,
    /// Run a scout ahead of the game from where it starts
    /// (`model3::scout`): a single game's, not the launcher's preview's.
    scout: bool,
}

/// A link session's part of the board model's side.
#[derive(Default)]
struct LinkPart {
    /// On one screen: the other machines and the hub that joins them to
    /// this one, each other machine's kept file, and each one's view (its
    /// lister's side of the pictures).
    set: Option<crate::link::LinkSet<Machine>>,
    kept: Vec<PathBuf>,
    views: Vec<Arc<Shared>>,
    /// A network session: this cabinet's.
    net: Option<crate::netplay::NetPlay>,
    /// The player's own cabinet's kept file, which link play starts the
    /// cabinets from the first time and never writes (Factory settings
    /// deletes it, as a Model 2 game's own EEPROM).
    own: Option<PathBuf>,
    /// The cabinets are on free play (`linked::cabinets`), a reset's too.
    free: bool,
    /// The machine (0 this one, then the others) and the control as it has
    /// it that each of the game's controls works (a seat's own cabinet,
    /// `linked::seat_controls`); empty: all this machine's.
    seat_of: Vec<(usize, Control)>,
}

impl Game {
    /// Whether this is link play (on one screen or over a network).
    fn linked(&self) -> bool {
        self.link.set.is_some() || self.link.net.is_some()
    }
}

/// The other machines' sound boards of a link session on one screen (none
/// in a single game or a network one).
fn link_sounds(link: &mut LinkPart) -> impl Iterator<Item = &mut Sound> {
    link.set.iter_mut().flat_map(|l| l.sounds.iter_mut().flatten())
}

/// The set's folder for its saves and its still: `--home`, else the
/// folder of the cabinet's `--kept` file when that is the set's own
/// (`SET/SET.kept`, as the launcher and `make m3-play` keep it,
/// `launch::kept_file`), else `SET/` beside the kept file, else
/// out/model3/SET. Beside the settings the Model 2 player keeps for it
/// (`menu::id_of`) when the kept file is in its data folder's `model3/`.
fn home_of(set: &str, kept: Option<&Path>, home: Option<&Path>) -> PathBuf {
    if let Some(home) = home {
        return home.to_path_buf();
    }
    match kept.and_then(|k| k.parent()).filter(|f| !f.as_os_str().is_empty()) {
        Some(folder) if folder.file_name().is_some_and(|n| n == set) => folder.to_path_buf(),
        Some(folder) => folder.join(set),
        None => Path::new("out/model3").join(set),
    }
}

/// The folder an older player kept the set's files loose in (`SET.kept`
/// and `SET.save` in the data folder's `model3/`): the kept file's, or,
/// for a kept file in the set's own folder, the one above it.
fn loose_folder<'a>(set: &str, kept: &'a Path) -> Option<&'a Path> {
    let folder = kept.parent()?;
    if folder.file_name().is_some_and(|n| n == set) {
        folder.parent()
    } else {
        Some(folder)
    }
}

/// The cabinet's `--kept` file `kept`, in the set's own folder
/// (`SET/SET.kept`, `launch::kept_file`): if there is none yet and an older
/// player's `SET.kept` is in the folder above, that one is moved there
/// (once; one already there is never written over). The file to use:
/// `kept`, or the old one where it could not be moved, so what the
/// cabinet kept is never lost.
fn move_old_kept(set: &str, kept: &Path) -> PathBuf {
    let own = kept.parent().is_some_and(|f| f.file_name().is_some_and(|n| n == set));
    let old = loose_folder(set, kept).map(|f| f.join(format!("{set}.kept")));
    let Some(old) = old.filter(|o| own && o.is_file() && !kept.exists()) else { return kept.to_path_buf() };
    let moved = kept.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::rename(&old, kept));
    match moved {
        Ok(()) => {
            println!("kept          moved {} to {}", old.display(), kept.display());
            kept.to_path_buf()
        }
        Err(e) => {
            eprintln!("kept: can't move {} to {}: {e}; using it where it is", old.display(), kept.display());
            old
        }
    }
}

/// The state `--start-from` names for `remodel-play --model3 SET` (its
/// saves in the home `--kept` and `--home` give), as the launcher's
/// `library::state_file` names it for a set it starts; with `--players N`,
/// the link session's own (`linked::saves_dir`), as a Model 2 game's.
pub(crate) fn start_file(
    set: &str,
    kept: Option<&Path>,
    home: Option<&Path>,
    from: crate::library::Start,
    players: usize,
) -> Option<PathBuf> {
    let home = home_of(set, kept, home);
    let saves = if players > 1 { linked::saves_dir(&home, players) } else { home.join("saves") };
    match from {
        crate::library::Start::New => None,
        crate::library::Start::Resume => Some(resume_in(&saves)),
        crate::library::Start::Before => Some(crate::saves::before_in(&saves)),
        crate::library::Start::Slot(n) => Some(slot_in(&saves, n)),
    }
}

/// The quick save an older player kept as `SET.save` beside the `--kept`
/// file is moved to `saves/quick.save`, where it is now (once, unless
/// there is a quick save there already).
fn move_old_quick_save(set: &str, kept: Option<&Path>, saves: &Path) {
    let Some(old) = kept.and_then(|k| loose_folder(set, k)).map(|f| f.join(format!("{set}.save"))) else { return };
    let new = slot_in(saves, 0);
    if !old.is_file() || new.exists() {
        return;
    }
    let moved = std::fs::create_dir_all(saves).and_then(|()| std::fs::rename(&old, &new));
    match moved {
        Ok(()) => println!("quick save    moved {} to {}", old.display(), new.display()),
        Err(e) => eprintln!("quick save: can't move {} to {}: {e}", old.display(), new.display()),
    }
}

/// The sound part of a state file of `g` as it is now: its sound boards'
/// state, or in link play on one screen the whole link set's after it (the
/// other machines, their sound boards and the hub: `link::LinkSet::save`),
/// as a Model 2 link save's tail.
fn live_part(g: &mut Game, sound: Option<&Sound>) -> Option<Vec<u8>> {
    let sound = sound.and_then(Sound::state);
    match &mut g.link.set {
        Some(l) => Some(l.save(&mut g.machine, sound)),
        None => sound,
    }
}

/// Wait for the saves still being written: before a load, which may be of
/// one of them, before another save to the same file, and at the end.
fn written(writing: &mut Vec<std::thread::JoinHandle<()>>) {
    writing.drain(..).for_each(|w| drop(w.join()));
}

/// F5 or a slot's Save here: the machine's state now, between frames, and
/// the sound boards' as they are at the same point (their thread has run
/// the frames before), written to the slot's file on a thread of its own.
/// In link play the state is the whole set's (`live_part`), and the log
/// says its combined hash.
fn quick_save(
    g: &mut Game,
    slot: u8,
    sound: Option<&Sound>,
    shared: Arc<Shared>,
) -> Option<std::thread::JoinHandle<()>> {
    g.machine.widen(romset::games::m3_wide(&g.set), false);
    let machine = g.machine.save_state();
    let cheats: Vec<String> = g.machine.bus.holds.iter().map(|h| h.name.clone()).collect();
    let id = model3::save::Identity::of(&g.set, &g.machine);
    let sound = live_part(g, sound);
    let (file, frame) = (slot_in(&g.saves, slot), g.machine.frames);
    if let Some(l) = &mut g.link.set {
        println!("{}", crate::saves::link_hash_line(l.combined_hash(&mut g.machine), frame, "saved"));
    }
    std::thread::Builder::new()
        .name("m3 save".into())
        .spawn(move || {
            let bytes = model3::save::encode(
                &id,
                &machine,
                sound.as_deref(),
                &cheats.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            match crate::saves::write_whole(&file, &bytes) {
                Ok(()) => {
                    println!(
                        "saved         frame {frame} to {} ({:.1} MB{})",
                        file.display(),
                        bytes.len() as f64 / 1e6,
                        if sound.is_some() { ", with the sound boards" } else { "" }
                    );
                    shared.note(Level::Ok, slot_said(slot, true));
                }
                Err(e) => {
                    eprintln!("quick save: {}: {e}", file.display());
                    shared.note(Level::Error, format!("Save failed: {e}"));
                }
            }
        })
        .ok()
}

/// Leaving the game: keep where it was, the machine and its sound boards,
/// in `resume.save`, for the launcher's quick resume and its Saves; a run
/// from power-on keeps the place it replaces as `before.save`
/// (`saves::replace_resume`, as a Model 2 game's).
/// True once it is kept.
fn keep_resume(g: &mut Game, sound: Option<&Sound>) -> bool {
    let file = resume_in(&g.saves);
    let id = model3::save::Identity::of(&g.set, &g.machine);
    let live = live_part(g, sound);
    g.machine.widen(romset::games::m3_wide(&g.set), false);
    let bytes = model3::save::encode(&id, &g.machine.save_state(), live.as_deref(), &g.machine.bus.cheat_names());
    let (keep, frames) = (std::mem::take(&mut g.fresh), g.machine.frames);
    let written = std::fs::create_dir_all(&g.saves)
        .and_then(|()| crate::saves::replace_resume(&file, &bytes, keep, frames))
        .map_err(|e| e.to_string());
    match &written {
        Ok(()) => println!(
            "resume        frame {} to {} ({:.1} MB)",
            g.machine.frames,
            file.display(),
            bytes.len() as f64 / 1e6
        ),
        Err(e) => eprintln!("resume: {}: {e}", file.display()),
    }
    written.is_ok()
}

/// F9 (the quick save, `file`) or `--load-state`: go on from a state
/// file, the machine and (in step, on their thread) the sound boards; as
/// before if it will not load. The cheats on are then exactly those the
/// state was made with (none for one made with none, as on Model 2):
/// whether there were any.
fn load_state(g: &mut Game, file: &Path, sound: Option<&mut Sound>) -> Result<bool, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let id = model3::save::Identity::of(&g.set, &g.machine);
    let saved = model3::save::decode(&bytes, &id).map_err(|e| format!("{}: {e}", file.display()))?;
    let before = g.machine.save_state();
    // Link play: the other machines and the hub as they are, to go back to
    // if the save's will not load (`link::LinkSet::load`).
    let before_link = g.link.set.as_mut().map(|l| l.save(&mut g.machine, None));
    let mut sound_part = saved.sound;
    let loaded = g.machine.load_state(&saved.machine).and_then(|()| match &mut g.link.set {
        // The save's tail is the link set's, seat 0's sound boards in it.
        Some(l) => {
            let tail = sound_part.take().ok_or("not a link play save (a single machine's?)")?;
            let sound0 = l.load(&mut g.machine, &tail)?;
            sound_part = (!sound0.is_empty()).then_some(sound0);
            Ok(())
        }
        None => Ok(()),
    });
    if let Err(e) = loaded {
        g.machine.load_state(&before).expect("the machine's own state loads");
        if let (Some(l), Some(b)) = (&mut g.link.set, before_link) {
            l.load(&mut g.machine, &b).expect("the link set's own state loads");
        }
        return Err(format!("{}: {e}", file.display()));
    }
    g.machine.bus.holds = romset::pokes::holds(&g.cheat_defs, &saved.cheats);
    if let Some(l) = &mut g.link.set {
        println!("{}", crate::saves::link_hash_line(l.combined_hash(&mut g.machine), g.machine.frames, "loaded"));
    }
    let mut note = "";
    match (sound, sound_part) {
        (Some(snd), Some(boards)) => {
            if let Err(e) = snd.restore(boards) {
                note = " (its sound boards' state would not load: the sound goes on as it was)";
                eprintln!("quick load: the sound boards: {e}");
            }
        }
        (Some(_), None) => note = " (it has no sound boards' state: the sound goes on as it was)",
        (None, _) => {}
    }
    let marked = !g.machine.bus.holds.is_empty();
    let cheats =
        if marked { format!(", cheats on: {}", g.machine.bus.cheat_names().join(", ")) } else { String::new() };
    println!("loaded        frame {} from {}{note}{cheats}", g.machine.frames, file.display());
    Ok(marked)
}

/// What sending a machine's pictures keeps from one frame to the next:
/// the trigger's count at the last picture, the sheets' count of pictures
/// placed when they were last taken (MAX: all of them are to go, as at the
/// start and after a load), and the frames since the last picture asked
/// for.
#[derive(Clone, Copy)]
struct Pic {
    triggers: u64,
    pictures: u64,
    still: u32,
}

impl Pic {
    /// The pictures from the first, or from `m`'s next after a load.
    fn fresh(triggers: u64) -> Pic {
        Pic { triggers, pictures: u64::MAX, still: 0 }
    }
}

/// Send `m`'s picture to its lister (`shared`'s) when the game has asked
/// for one since the last, in place of one the lister has not got to; and
/// after [`STILL`] frames without one, its 2D layers alone. `due` is when
/// the frame was due, `steady` the same on a steady clock. Whether a
/// picture was asked for.
fn send_picture(m: &mut Machine, shared: &Shared, pic: &mut Pic, due: Instant, steady: Instant) -> bool {
    m.hold_sky();
    let d = &mut m.bus.pci13;
    pic.still = if d.triggers != pic.triggers { 0 } else { pic.still.saturating_add(1) };
    if pic.still >= STILL {
        // The 2D layers alone, unless a scene is waiting for the lister.
        let mut slot = shared.scene.lock().unwrap();
        if slot.is_none() {
            let mut tiles = match shared.spare.lock().unwrap().take() {
                Some(spare) => {
                    if let Some(device) = spare.device {
                        d.give_back(device);
                    }
                    spare.tiles
                }
                None => Default::default(),
            };
            tiles.copy_from(&m.bus.tiles);
            *slot = Some(Scene { frame: m.frames, device: None, tiles, sheets: None, due, steady: due });
            drop(slot);
            shared.scene_sent.notify_one();
        }
    }
    if d.triggers == pic.triggers {
        if pic.still < STILL {
            shared.quiet.fetch_add(1, Ordering::Relaxed);
        }
        return false;
    }
    pic.triggers = d.triggers;
    shared.asked.fetch_add(1, Ordering::Relaxed);
    // Copying it all is this thread's time, so: the scene is given up, of
    // the sheets only what has changed goes, when something has, and the 2D
    // layers are the lister's to make.
    if let Some(device) = d.take_triggered(false) {
        let sheets = match pic.pictures {
            u64::MAX => {
                // All of them, and from here on what changes.
                let _ = d.take_sheet_parts();
                Some(SheetsSent::Whole(d.sheets().to_vec()))
            }
            // (Run-ahead's copy may put back parts of the sheets without a
            // picture placed.)
            _ if d.sheets_changed() => Some(d.take_sheet_parts()),
            _ => None,
        };
        pic.pictures = d.pictures;
        // The 2D device into the memory of a scene given back.
        let mut tiles = match shared.spare.lock().unwrap().take() {
            Some(spare) => {
                if let Some(device) = spare.device {
                    d.give_back(device);
                }
                spare.tiles
            }
            None => Default::default(),
        };
        tiles.copy_from(&m.bus.tiles);
        let mut scene = Scene { frame: m.frames, device: Some(device), tiles, sheets, due, steady };
        let mut slot = shared.scene.lock().unwrap();
        // A scene replaced before it was listed hands its sheets on.
        if let Some(old) = slot.as_mut() {
            scene.sheets = sheets_then(old.sheets.take(), scene.sheets.take());
        }
        shared.sent_frame.store(m.frames, Ordering::Relaxed);
        let old = slot.replace(scene);
        drop(slot);
        shared.scene_sent.notify_one();
        if let Some(device) = old.and_then(|old| old.device) {
            shared.dropped.fetch_add(1, Ordering::Relaxed);
            m.bus.pci13.give_back(device);
        }
    }
    true
}

/// The controls as the window holds them, put on the machines for the
/// next frame: the script's switches and dials, then each control the
/// keys and the pads hold (a seat's on its own machine in link play,
/// `Game::seat_of`).
fn put_controls(g: &mut Game, shared: &Shared, hands: &mut feel::Hands, idle: &[model3::inputs::Inputs]) {
    keys::apply(&mut g.machine, &idle[0], &g.script);
    if let Some(l) = &mut g.link.set {
        // Every machine takes the script, as `m3-link-run`'s `--keys`.
        for (m, idle) in l.machines.iter_mut().zip(&idle[1..]) {
            keys::apply(m, idle, &g.script);
        }
    }
    let held = shared.held.lock().unwrap().take_taps();
    use romset::signal_port::SignalPort;
    let usage = hands.read(|a| g.machine.bus.signal_ram(a, 1).map(|b| b[0]));
    shared.sight_aims.store(usage != lever::Use::Menu, Ordering::Relaxed);
    let held = hands.step(&g.controls, &held);
    let scripted = !g.script.is_empty();
    for (k, held) in held.into_iter().enumerate() {
        let (to, control) = g.link.seat_of.get(k).copied().unwrap_or((0, g.controls[k]));
        let m = match (to, &mut g.link.set) {
            (0, _) | (_, None) => &mut g.machine,
            (i, Some(l)) => &mut l.machines[i - 1],
        };
        match control.kind {
            Kind::Switch(..) if held >= 0.5 => controls::set(&mut m.bus.inputs, &control, 1.0),
            Kind::Switch(..) => {}
            // With a script the dials are the script's.
            _ if scripted => {}
            _ => controls::set(&mut m.bus.inputs, &control, held),
        }
    }
    switches::tap_test(shared, &g.controls, &mut g.machine.bus.inputs);
}

/// This window's cabinet of a network session as the session's pacer
/// (`linknet::NetPacer`, the Model 2 player's) runs it: the controls and
/// the frame, then the boundary the others' records must be in for.
struct NetRun<'a> {
    g: &'a mut Game,
    net: &'a mut crate::netplay::NetPlay,
    shared: &'a Shared,
    hands: &'a mut feel::Hands,
    idle: &'a [model3::inputs::Inputs],
}

impl linknet::Runner for NetRun<'_> {
    type Error = model3::Stop;

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn frames(&self) -> u64 {
        self.g.machine.frames
    }

    fn run_frame(&mut self) -> Result<(), Self::Error> {
        // The menu open: the game runs on, its controls let go (a network
        // game does not pause).
        if self.shared.paused.load(Ordering::Relaxed) {
            self.shared.held.lock().unwrap().release();
        }
        put_controls(self.g, self.shared, self.hands, self.idle);
        self.shared.ff.before(&mut self.g.machine);
        self.g.machine.run_frame()?;
        self.shared.ff.after(&mut self.g.machine);
        Ok(())
    }

    fn boundary(&mut self) -> linknet::Pass {
        if self.net.boundary(&mut self.g.machine) {
            return linknet::Pass::Done;
        }
        match self.net.link.sess.end.clone() {
            Some(e) => linknet::Pass::End(e),
            None => linknet::Pass::Held,
        }
    }

    fn pump(&mut self) {
        self.net.pump();
    }

    fn keepalive(&mut self) {
        self.net.keepalive();
    }

    fn take_slip(&mut self) -> Option<Duration> {
        self.net.take_slip()
    }
}

/// The board model's thread: a frame at a time until told to stop.
fn emulate(
    mut g: Game,
    shared: Arc<Shared>,
    wake: Waker,
    mut sound: Option<Sound>,
    (frames, seconds, fast, stats): (Option<u64>, Option<f64>, bool, bool),
) {
    // Watched by the hang watchdog until it ends, a panic or not.
    let _watched = watch::watched(&watch::BOARD);
    // For `--stats`: the board model's time in all and at most, and the
    // pictures asked for, since the last line.
    let mut lately = [0u64; 3];
    let (mut shown, mut dropped) = (crate::pacing::Shown::default(), 0);
    g.machine.bus.pci13.latch = true;
    g.machine.bus.serial.log = Some(Vec::new());
    // The other machines' sound bytes too, for their sound boards
    // (`link::Board::send_sound`).
    for m in g.link.set.iter_mut().flat_map(|l| l.machines.iter_mut()) {
        m.bus.serial.log = Some(Vec::new());
    }
    // Each machine's controls at rest (the session's own first).
    let idle: Vec<_> = std::iter::once(g.machine.bus.inputs.clone())
        .chain(g.link.set.iter().flat_map(|l| l.machines.iter().map(|m| m.bus.inputs.clone())))
        .collect();
    let mut writing = Vec::new();
    let linked = g.linked();
    let report = g.quick_at != (None, None) || g.reset_at.is_some() || frames.is_some() && linked;
    // Where each control is now: a wheel and a pedal move towards where
    // they are held, a switch is there at once (`feel`).
    let mut hands = feel::Hands::of(&g.set, &g.controls);
    // The set's key for the bezel surround's signal table.
    let surround_key = romset::scopes::GameKey::of_set(&g.set);
    // Each machine's pictures (the session's own, then the other views').
    let mut pics = vec![Pic::fresh(0); 1 + g.link.views.len()];
    let period = Duration::from_secs_f64(1.0 / FPS);
    let start = Instant::now();
    let until = seconds.map(|s| start + Duration::from_secs_f64(s));
    // The board's own clock: when it started, and the frames run on it.
    let mut clock = (start, 0u64);
    // Whether the board model keeps up with the display, and for the
    // sound's rate control the last frame's start, and whether the game is
    // paused.
    let mut sync = crate::sync::Sync::default();
    let (mut last_frame, mut quiet) = (None::<Instant>, false);
    let mut paced_lately = [0u64; 2];
    // Link play, for `--stats`: the slowest machine's time and the step's
    // (the machines, the hand-over to their threads and the hub) so far.
    let mut link_lately = (Duration::ZERO, Duration::ZERO);
    // Run-ahead's machine, when it is on: its pictures are the ones shown.
    let mut ra: Option<model3::runahead::RunAhead> = None;
    // A network session: this cabinet's, paced as the Model 2 player's.
    let mut net = g.link.net.take();
    let mut pacer = linknet::NetPacer::new(FPS);
    pacer.fast = fast;
    pacer.stop_at = frames;
    let mut tape = std::mem::take(&mut g.tape);
    // `--load-state`: go on from it, else from power-on.
    if let Some(file) = g.load_first.take() {
        watch::run!(watch::BOARD, "loading the state to start from");
        match load_state(&mut g, &file, sound.as_mut()) {
            Ok(marked) => {
                shared.loaded(&file);
                let said = if tape.is_replay() { "Replay" } else { "Continued" };
                shared.note(Level::Ok, loaded_said(said, marked));
                if tape.is_replay() {
                    if let Err(e) = tape.loaded(&mut g) {
                        tape.failed(&e);
                    }
                }
            }
            // A place that does not load starts nothing, as on Model 2: a
            // game run on from power-on would be kept over it on the way
            // out. No frame has run, so nothing of the cabinet's is written
            // either.
            Err(e) => {
                eprintln!("load state: {e}");
                *shared.stopped.lock().unwrap() = Some(Stopped::Place(e));
                return;
            }
        }
    }
    shared.cheats_held(&g.machine);
    if !g.machine.bus.holds.is_empty() {
        println!("cheats        on: {}", g.machine.bus.cheat_names().join(", "));
    }
    // The scout: a copy of the machine run ahead on a thread of its own,
    // so that the code the game reaches next is translated before it gets
    // there (docs/jit.md, "The scout"). It stops when it has run its
    // frames, or with the session. Model 2 has none (a divergence): its
    // first sessions' frames have not been measured long for want of
    // translations, so it has no need shown yet; a scout there would
    // share this one's shape.
    let _scout = if g.scout {
        use model3::scout;
        let s = scout::Scout::start(&mut g.machine, scout::FRAMES, scout::script(scout::ATTRACT, scout::FRAMES));
        if s.is_some() {
            println!("jit scout     {} frames ahead of the game, translating as it goes", scout::FRAMES);
        }
        s
    } else {
        None
    };
    while !shared.quit.load(Ordering::Relaxed)
        && frames.is_none_or(|n| g.machine.frames < n)
        && until.is_none_or(|t| Instant::now() < t)
        && !tape.over(g.machine.frames)
    {
        watch::run!(watch::BOARD, "between frames");
        watch::test_hang(&watch::BOARD);
        // Between frames: a quick save or load.
        if g.quick_at.0 == Some(g.machine.frames) {
            g.quick_at.0 = None;
            Shared::ask(&shared.save, 0);
        }
        if g.quick_at.1 == Some(g.machine.frames) {
            g.quick_at.1 = None;
            Shared::ask(&shared.load, 0);
        }
        if g.reset_at == Some(g.machine.frames) {
            g.reset_at = None;
            shared.reset.store(true, Ordering::Relaxed);
        }
        if net.is_some() {
            // A network game refuses saves, a reset and Factory settings, in
            // the Model 2 player's words (the others' machines would not
            // follow); its cheats are greyed in the menu.
            if Shared::asked(&shared.save).is_some() | Shared::asked(&shared.load).is_some() {
                shared.note(Level::Error, crate::saves::NET_SAVES);
            }
            if shared.reset.swap(false, Ordering::Acquire) {
                let factory = shared.factory.swap(false, Ordering::Relaxed);
                shared.note(Level::Error, if factory { crate::saves::NET_FACTORY } else { crate::saves::NET_RESET });
            }
            drop(shared.cheats.lock().unwrap().wanted.take());
        }
        // Start the game over: the board powered off and on; in link play on one
        // screen, the session from power-on, as Model 2's.
        if shared.reset.swap(false, Ordering::Acquire) {
            watch::run!(watch::BOARD, "reset game");
            let factory = shared.factory.swap(false, Ordering::Relaxed);
            let done = match g.link.set.is_some() {
                true => {
                    let made = std::mem::take(&mut *shared.link_reopened.lock().unwrap());
                    let done = switches::restart_link(&mut g, sound.as_ref(), factory, made);
                    // The slots with no board now: the window closes their streams.
                    if let Some(l) = &g.link.set {
                        shared.streams_off.store(l.off(), Ordering::Relaxed);
                    }
                    done
                }
                false => {
                    let cabinet = shared.cabinet.lock().unwrap().take();
                    let done = switches::power_cycle(&mut g, ra.as_mut(), sound.as_ref(), factory, cabinet);
                    done.map(|said| said.into_iter().for_each(|e| shared.note(Level::Error, e)))
                }
            };
            match done {
                Ok(()) => {
                    pics[0] = Pic::fresh(g.machine.bus.pci13.triggers);
                    fresh_views(&mut g.link, &mut pics);
                    hands = feel::Hands::of(&g.set, &g.controls);
                    // Operator mode's Test tap is the board before's too.
                    shared.test_tap.store(0, Ordering::Relaxed);
                    shared.frames.store(0, Ordering::Relaxed);
                    // The scene not yet listed is of the board before, as
                    // are the history and one being listed (`lister`).
                    drop(shared.scene.lock().unwrap().take());
                    for view in &g.link.views {
                        drop(view.scene.lock().unwrap().take());
                    }
                    shared.loads.fetch_add(1, Ordering::Relaxed);
                    shared.blank.store(true, Ordering::Relaxed);
                    // Cheats are off each time a game starts (the new
                    // machine holds none), as on Model 2.
                    shared.cheats.lock().unwrap().wanted = None;
                    shared.cheats_held(&g.machine);
                    // What the game asked of the motors is over.
                    shared.ff.restart();
                    shared.note(
                        Level::Ok,
                        if factory { crate::saves::FACTORY_RESTORED } else { crate::saves::GAME_RESET },
                    );
                    wake(Wake::Frame(true));
                }
                Err(e) => {
                    // (Only the new machine's start can fail, with the old
                    // one gone: the cabinet's files are as the reset wrote
                    // them, and are left so.)
                    *shared.stopped.lock().unwrap() = Some(Stopped::Game(format!("the reset failed: {e}")));
                    break;
                }
            }
        }
        // The menu opened: what the cabinet keeps, to its file, for the
        // Cabinet page to read (as a Model 2 game's EEPROM is written when
        // its menu opens).
        if shared.keep_kept.load(Ordering::Acquire) {
            if let Some(file) = g.kept.as_ref().filter(|_| !g.linked()) {
                if let Err(e) = write_kept(file, &g.machine, &g.set) {
                    eprintln!("{e}");
                }
            }
            shared.keep_kept.store(false, Ordering::Release);
        }
        // The menu's Cheats page: hold what it asked for, from this frame.
        let wanted = shared.cheats.lock().unwrap().wanted.take();
        if let Some(names) = wanted {
            let before: Vec<String> = g.machine.bus.holds.iter().map(|h| h.name.clone()).collect();
            tape.cheats(g.machine.frames, start.elapsed().as_secs_f64(), &before, &names);
            g.machine.bus.holds = romset::pokes::holds(&g.cheat_defs, &names);
            shared.cheats_held(&g.machine);
            println!("cheats        at frame {}: {}", g.machine.frames, {
                let on = g.machine.bus.cheat_names();
                if on.is_empty() {
                    "none on".to_string()
                } else {
                    format!("on: {}", on.join(", "))
                }
            });
        }
        if let Some(slot) = Shared::asked(&shared.save) {
            watch::run!(watch::BOARD, "save state");
            written(&mut writing);
            writing.extend(quick_save(&mut g, slot, sound.as_ref(), shared.clone()));
        }
        // A replay's next state, where the recorded game loaded one (or
        // started over), is loaded as a slot is.
        let replayed = tape.state_due(g.machine.frames);
        let asked = Shared::asked(&shared.load).map(|slot| (slot_in(&g.saves, slot), slot_said(slot, false), slot));
        if let Some((file, said, slot)) = replayed.map(|f| (f, "Replay: state loaded".to_string(), 0)).or(asked) {
            watch::run!(watch::BOARD, "load state");
            written(&mut writing);
            match load_state(&mut g, &file, sound.as_mut()) {
                Ok(marked) => {
                    if let Err(e) = tape.loaded(&mut g) {
                        tape.failed(&e);
                    }
                    shared.cheats_held(&g.machine);
                    shared.loaded(&file);
                    // The picture's scene comes with the next trigger,
                    // and the sheets go with it.
                    pics[0] = Pic::fresh(g.machine.bus.pci13.triggers);
                    fresh_views(&mut g.link, &mut pics);
                    shared.loads.fetch_add(1, Ordering::Relaxed);
                    g.machine.bus.serial.log = Some(Vec::new());
                    shared.ff.restart();
                    shared.note(Level::Ok, loaded_said(said, marked));
                    shared.answer_load(true);
                }
                Err(e) if !file.exists() && !tape.is_replay() => {
                    shared.note(Level::Warn, crate::saves::empty_said(slot));
                    eprintln!("quick load: {e}");
                    shared.answer_load(false);
                }
                Err(e) => {
                    tape.failed(&e);
                    eprintln!("quick load: {e}");
                    shared.note(Level::Error, crate::saves::UNREADABLE);
                    shared.answer_load(false);
                }
            }
        }
        // Run-ahead on, off or to another number of frames: the pictures
        // go from then on from the machine shown, as after a load.
        watch::run!(watch::BOARD, "between frames");
        if let Some(shown) = run_ahead_as_asked(&mut ra, &mut g.machine, &shared) {
            pics[0] = Pic::fresh(shown);
            shared.loads.fetch_add(1, Ordering::Relaxed);
        }
        // `--photo`'s frame: wait there for photo mode, as for the menu.
        let photo_at = shared.photo_at.load(Ordering::Relaxed);
        if photo_at != 0 && g.machine.frames >= photo_at {
            shared.photo_at.store(0, Ordering::Relaxed);
            shared.paused.store(true, Ordering::Relaxed);
            shared.photo_due.store(true, Ordering::Relaxed);
        }
        // The menu is open: nothing runs, but the window has its ticks (a
        // network game runs on: the others' are not held up). Settings'
        // picture of a preview holds it at its frame likewise.
        let hold_at = shared.hold_at.load(Ordering::Relaxed);
        let held = hold_at != 0 && g.machine.frames >= hold_at;
        if (held || shared.paused.load(Ordering::Relaxed)) && net.is_none() {
            watch::idle!(watch::BOARD, "paused (the menu or photo mode)");
            for snd in sound.iter_mut().chain(link_sounds(&mut g.link)) {
                snd.pause(true);
            }
            quiet = true;
            std::thread::sleep(period);
            wake(Wake::Frame(false));
            (clock, last_frame) = ((Instant::now(), 0), None);
            continue;
        }
        if quiet {
            for snd in sound.iter_mut().chain(link_sounds(&mut g.link)) {
                snd.pause(false);
            }
            quiet = false;
        }
        // The menu's Link play sound changed (as Model 2's `set_link_audio`):
        // a machine's sound boards it leaves out stop, and the window closes
        // their audio stream (it keeps them: `Session::close_dropped_streams`).
        let audio = shared.link_audio.lock().unwrap().take();
        if let (Some(audio), Some(l)) = (audio, &mut g.link.set) {
            l.set_audio(audio, sound.as_ref());
            shared.streams_off.store(l.off(), Ordering::Relaxed);
        }
        // The menu's sound levels changed: every other machine's boards too
        // (the window sets this machine's itself).
        let mix = shared.link_mix.lock().unwrap().take();
        if let (Some((sfx, music)), Some(l)) = (mix, &g.link.set) {
            l.set_mix(sfx, music);
        }
        let (tick, started, ran) = match net.as_mut() {
            // A network session: the frames its pacer says are due, each
            // through its boundary; then a wait for the next.
            Some(np) => {
                watch::run!(watch::BOARD, "network link play");
                let started = Instant::now();
                let r = pacer.wake(&mut NetRun { g: &mut g, net: np, shared: &shared, hands: &mut hands, idle: &idle });
                let w = match r {
                    Ok(w) => w,
                    Err(stop) => {
                        *shared.stopped.lock().unwrap() = Some(Stopped::Game(format!("{stop:?}")));
                        break;
                    }
                };
                net_tick(np, &shared, &g.set, g.machine.frames, started.elapsed(), w.ran);
                if let Some(end) = w.end {
                    println!("net link play ended: {}", np.anon(&end.to_string()));
                    *shared.stopped.lock().unwrap() = Some(Stopped::Net(end.to_string()));
                    break;
                }
                if w.ran == 0 {
                    // Nothing due (or the others' records not in yet): the
                    // window still has its ticks.
                    let rest = w.at.saturating_duration_since(Instant::now()).min(Duration::from_millis(4));
                    std::thread::sleep(rest);
                    continue;
                }
                (None, started, w.ran as u64)
            }
            None => {
                // This frame's turn: the display's next refresh, or the clock's.
                watch::run!(watch::BOARD, "waiting for the frame's turn");
                let tick = match fast {
                    true => None,
                    false => match turn(&shared, clock) {
                        Some(d) => d,
                        None => continue,
                    },
                };
                watch::run!(watch::BOARD, "emulate");
                let started = Instant::now();
                put_controls(&mut g, &shared, &mut hands, &idle);
                let wall = start.elapsed().as_secs_f64();
                if tape.before_frame(&mut g, sound.as_ref(), &idle[0], ra.is_some(), wall) {
                    shared.cheats_held(&g.machine);
                }
                // A wider picture has what the game leaves out beside the
                // 4:3 screen; not with a recording, which is the board's.
                let wide = shared.more.load(Ordering::Relaxed) > 0 && matches!(tape, taped::Running::Off);
                g.machine.widen(romset::games::m3_wide(&g.set), wide);
                shared.ff.before(&mut g.machine);
                let run = match &mut g.link.set {
                    // Every machine on this screen, one thread each, and
                    // the hub between them (`link::LinkSet`).
                    Some(l) => l.step(&mut g.machine),
                    None => g.machine.run_frame(),
                };
                if let Err(stop) = run {
                    *shared.stopped.lock().unwrap() = Some(Stopped::Game(format!("{stop:?}")));
                    break;
                }
                // The rumble's bytes are the real machine's, never
                // run-ahead's frames ahead (`rumble`).
                shared.ff.after(&mut g.machine);
                (tick, started, 1)
            }
        };
        let by_display = tick.is_some();
        let m = &mut g.machine;
        let sent: Vec<u8> =
            m.bus.serial.log.as_mut().map(std::mem::take).unwrap_or_default().iter().map(|s| s.1).collect();
        if let Some(snd) = &mut sound {
            let asked = snd.asked() + A_FRAME as u64 * ran;
            snd.feed(sent, asked);
        }
        // The other machines' bytes to their sound boards (or dropped).
        if let Some(l) = &mut g.link.set {
            l.send_sound();
        }
        let frame = m.frames;
        // Run-ahead: the frames ahead, from this one, with the controls as
        // they are; their picture is the one shown.
        let took_frame = started.elapsed();
        if let Some(r) = &mut ra {
            watch::run!(watch::BOARD, "run-ahead");
            let before = r.stats;
            let ok = r.run(m);
            let (copy, ahead) = (r.stats.copying - before.copying, r.stats.running - before.running);
            note_ahead(&shared, took_frame, copy, ahead);
            if let Err(stop) = ok {
                // (The game itself may not meet it: the frames ahead ran
                // on a guess of the controls.)
                eprintln!("run-ahead     off: its frames ahead stopped ({stop:?})");
                shared.note(Level::Error, "Run-ahead is off: its frames ahead stopped");
                shared.run_ahead_dropped.store(true, Ordering::Relaxed);
            }
        } else {
            note_ahead(&shared, took_frame, Duration::ZERO, Duration::ZERO);
        }
        watch::run!(watch::BOARD, "sending the picture");
        let m: &mut Machine = match &mut ra {
            Some(r) => r.shadow(),
            None => m,
        };
        // On the board's clock the frame is due a frame after those run on
        // it (`pacing::next_frame_at`).
        let due = tick.unwrap_or(started);
        let steady = tick.unwrap_or_else(|| clock.0 + period.mul_f64((clock.1 + 1) as f64));
        if send_picture(m, &shared, &mut pics[0], due, steady) {
            lately[2] += 1;
        }
        // The other machines' pictures, each to its view's lister.
        if let Some(l) = &mut g.link.set {
            for ((m, view), pic) in l.machines.iter_mut().zip(&g.link.views).zip(&mut pics[1..]) {
                send_picture(m, view, pic, due, steady);
            }
        }
        // The bezel surround's signals, of this cabinet's own machine (not
        // run-ahead's), while the window asks for them.
        surround::read_signals(&g.machine, &shared, surround_key.as_ref());
        wake(Wake::Frame(false));
        watch::run!(watch::BOARD, "after the frame");
        let m = &mut g.machine;
        shared.frames.store(m.frames, Ordering::Relaxed);
        let took = started.elapsed().as_micros() as u64 / ran.max(1);
        shared.busy.fetch_add(took * ran, Ordering::Relaxed);
        shared.longest.fetch_max(took, Ordering::Relaxed);
        shared.slow.fetch_add(u64::from(took > period.as_micros() as u64), Ordering::Relaxed);
        lately[0] += took * ran;
        lately[1] = lately[1].max(took);
        // The clock goes on from this frame: from its start when the display
        // paced it, a frame on when the clock did (and from now when it has
        // fallen more than four frames behind).
        let hz = f64::from_bits(shared.hz.load(Ordering::Relaxed));
        let k = f64::from_bits(shared.per_refresh.load(Ordering::Relaxed));
        if by_display {
            clock = (started, 0);
        } else {
            clock.1 += ran;
            if Instant::now() > clock.0 + period.mul_f64((clock.1 + 4) as f64) {
                clock = (Instant::now(), 0);
            }
        }
        shared.paced[usize::from(!by_display)].fetch_add(ran, Ordering::Relaxed);
        // Too slow to follow the display: the clock paces until it is well
        // inside a refresh again (the Model 2 player's test, `crate::sync`).
        if let Some(d) = crate::pacing::divisor(hz, FPS).filter(|_| hz > 0.0 && net.is_none()) {
            if let Some(change) = sync.note(took as f64 / 1e6, 1, 1.0 / (hz * d)) {
                let behind = change == crate::sync::Change::Behind;
                shared.behind.store(behind, Ordering::Relaxed);
                println!(
                    "pacing        frame {}: {}",
                    m.frames,
                    if behind {
                        "the board model takes longer than a refresh: the clock paces"
                    } else {
                        "the board model fits in a refresh again: the display paces"
                    }
                );
            }
        }
        // Run-ahead the computer can't keep up with: off (until the row is
        // set again), rather than the game running slow, as on Model 2.
        if ra.is_some() && f64::from(sync.behind_frames) > crate::RUN_AHEAD_GRACE * FPS {
            shared.run_ahead_dropped.store(true, Ordering::Relaxed);
            shared.note(Level::Warn, "Run-ahead is off: this computer can't keep up with it");
            println!("run-ahead     off at frame {frame}: too slow to keep up");
            // Not behind any more, for the window's pacing too: the game
            // follows the display again (as `sync.behind` does on Model 2).
            sync.reset();
            shared.behind.store(false, Ordering::Relaxed);
        }
        // The sound at the game's speed (the display's rate over the board's
        // when following it), the queue held at its target.
        let dt = last_frame.map_or(0.0, |l| started.saturating_duration_since(l).as_secs_f64());
        let speed = if by_display && k > 0.0 { hz * k / FPS } else { 1.0 };
        for snd in sound.iter_mut().chain(link_sounds(&mut g.link)) {
            snd.set_speed(speed, dt, 1.0, dt * FPS * speed);
        }
        last_frame = Some(started);
        if stats && m.frames.is_multiple_of(60) {
            let [listed, list, drawn, draw] = [0, 1, 2, 3].map(|k| shared.lately[k].swap(0, Ordering::Relaxed));
            // What the display was given since the last line: repeats and
            // drops are the stutter (`pacing::Shown`).
            let now_dropped = shared.dropped.load(Ordering::Relaxed) + shared.frame.lock().unwrap().dropped;
            let now_shown = *shared.shown.lock().unwrap();
            let d = now_shown - shown;
            let lost = d.drops + now_dropped - dropped;
            (shown, dropped) = (now_shown, now_dropped);
            // What settles a stutter's cause: the surface's textures coming
            // a refresh apart or not, and the pictures ready within a
            // refresh of their frame's being due or not.
            let gaps = [0, 1, 2].map(|k| shared.acquires[k].swap(0, Ordering::Relaxed));
            let ready = std::mem::take(&mut shared.ready.lock().unwrap()[1]);
            let pct = |p| ready.percentile(p).map_or("-".to_string(), |ms| format!("{ms:.1}"));
            println!(
                "frame {:6}  board {:4.1} ms (most {:4.1})  pictures: asked {:2}, listed {listed:2} (most {:5.1} ms), \
                 drawn {drawn:2} (most {:5.1} ms)  presents {:2}: repeated {}, dropped {lost}, stalls {}  \
                 paced by the display {:2}, the clock {:2}  acquires <8/8-25/>25 ms {}/{}/{}  \
                 ready p50 {} p99 {} ms, {} over a refresh",
                m.frames,
                lately[0] as f64 / 60_000.0,
                lately[1] as f64 / 1000.0,
                lately[2],
                list as f64 / 1000.0,
                draw as f64 / 1000.0,
                d.presents,
                d.repeats,
                d.stalls,
                shared.paced[0].load(Ordering::Relaxed) - paced_lately[0],
                shared.paced[1].load(Ordering::Relaxed) - paced_lately[1],
                gaps[0],
                gaps[1],
                gaps[2],
                pct(0.5),
                pct(0.99),
                shared.ready_over[1].swap(0, Ordering::Relaxed),
            );
            if let Some(l) = &g.link.set {
                let ms = |d: Duration| d.as_secs_f64() * 1e3 / 60.0;
                println!(
                    "              link: the machines {:4.1} ms at the slowest, the step {:4.1} ms",
                    ms(l.busiest_total - link_lately.0),
                    ms(l.step_total - link_lately.1)
                );
                link_lately = (l.busiest_total, l.step_total);
            }
            paced_lately = [0, 1].map(|k| shared.paced[k].load(Ordering::Relaxed));
            lately = [0; 3];
        }
    }
    watch::run!(watch::BOARD, "ending: the saves, the resume state and the cabinet");
    written(&mut writing);
    let stopped = shared.stopped.lock().unwrap().is_some();
    *shared.replayed.lock().unwrap() = tape.finish(&mut g, sound.as_ref(), stopped);
    if report {
        // To compare runs by: the machine's state and the sound boards'.
        let boards = sound.as_ref().and_then(Sound::state);
        let fnv = |b: &[u8]| {
            b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3))
        };
        println!(
            "state hash    {:016x} at frame {}; the sound boards' state {}",
            g.machine.hash(),
            g.machine.frames,
            boards.map_or("none".into(), |s| format!("{:016x}", fnv(&s)))
        );
        if let Some(l) = &mut g.link.set {
            for (i, m) in l.machines.iter().enumerate() {
                println!("link          machine {} state hash {:016x} at frame {}", i + 2, m.hash(), m.frames);
            }
            // Each machine's sound (`link::Audio`): what its boards made,
            // their state and the loudest sample queued for the device.
            for (i, snd) in std::iter::once(sound.as_ref()).chain(l.sounds.iter().map(Option::as_ref)).enumerate() {
                match snd {
                    Some(snd) => {
                        let (w, ..) = snd.handle().report();
                        println!(
                            "link sound    machine {}: {:.1} s made in {:.2} s (at most {:.2} ms a frame), peak {}, the boards' state {}",
                            i + 1,
                            w.made,
                            w.busy,
                            w.longest * 1000.0,
                            if w.peak > 0.0 { format!("{:.1} dBFS", 20.0 * w.peak.log10()) } else { "silent".into() },
                            snd.state().map_or("none".into(), |s| format!("{:016x}", fnv(&s)))
                        );
                    }
                    None => println!("link sound    machine {}: off", i + 1),
                }
            }
            println!("link          combined state hash {:016x}", l.combined_hash(&mut g.machine));
        }
    }
    if let Some(np) = &net {
        println!("{}", np.summary());
    }
    // A network session ends with its cabinet (BYE to the others).
    drop(net);
    // Where it was left, unless the board model stopped (its state is
    // not one to go on from).
    if g.resume && shared.stopped.lock().unwrap().is_none() {
        // (A linked game's place has no Continue to say it for.)
        let kept = keep_resume(&mut g, sound.as_ref()) && !g.linked();
        shared.place_kept.store(kept, Ordering::Relaxed);
    }
    write_cabinet(&g);
}

/// The other machines' pictures in link play on one screen start afresh
/// (a load, a reset), as the window's own does: from each machine's next.
fn fresh_views(link: &mut LinkPart, pics: &mut [Pic]) {
    let Some(l) = &link.set else { return };
    for ((m, view), pic) in l.machines.iter().zip(&link.views).zip(&mut pics[1..]) {
        *pic = Pic::fresh(m.bus.pci13.triggers);
        view.loads.fetch_add(1, Ordering::Relaxed);
    }
}

/// What the board model's side and the window tell each other of a network
/// session: the session is the former's, the sound queue, the log and the
/// pages are the latter's.
#[derive(Default)]
struct NetShown {
    /// For the overlay's Network section and the badge.
    panel: Option<Arc<crate::netverdict::Panel>>,
    /// A report's `net.txt`, made once a second, and when.
    text: Option<(Instant, String)>,
    audio: Option<crate::overlay::Audio>,
    /// `--perf-log`: the session's lines go into the log.
    logging: bool,
}

/// A network session's panel, report and log lines after a wake of its
/// pacer, as the Model 2 player's (`netplay::NetPlay::tick`, `log_lines`):
/// the verdict when it changes, and the session's notices (a player who
/// left) as the menu's.
fn net_tick(np: &mut crate::netplay::NetPlay, shared: &Shared, set: &str, frames: u64, took: Duration, ran: u32) {
    let at = np.secs();
    if ran > 0 {
        np.feed_emulate(took.as_secs_f64() * 1000.0 / f64::from(ran), at);
    }
    np.tick(at, frames);
    if let Some(line) = np.verdict_change() {
        let line = np.anon(&line);
        match shared.net.lock().unwrap().logging {
            true => crate::perf::emit(&format!("{}net verdict   {line}", crate::perf::stamp())),
            false => println!("net verdict   {line}"),
        }
    }
    for t in np.take_toasts() {
        shared.note(Level::Warn, t);
    }
    let (logging, audio) = {
        let mut n = shared.net.lock().unwrap();
        n.panel = np.panel.clone();
        if n.text.as_ref().is_none_or(|t| t.0.elapsed() >= Duration::from_secs(1)) {
            n.text = Some((Instant::now(), np.report_text(set, frames, n.audio.map(Into::into))));
        }
        (n.logging, n.audio)
    };
    let pacing = match f64::from_bits(shared.per_refresh.load(Ordering::Relaxed)) > 0.0 {
        true => format!("display {:.0} Hz", f64::from_bits(shared.hz.load(Ordering::Relaxed))),
        false => "exact".to_string(),
    };
    np.log_lines(logging, frames, &pacing, || audio.map(|a| (a.ratio, a.queued * 1000.0, a.underruns)));
}

/// What [`net_tick`] tells the window of `np`: the panel, the report's text
/// and the notices.
#[cfg(test)]
pub(crate) fn net_told(
    np: &mut crate::netplay::NetPlay,
    set: &str,
    frames: u64,
) -> (Option<Arc<crate::netverdict::Panel>>, Option<String>, Vec<String>) {
    let shared = Shared::default();
    net_tick(np, &shared, set, frames, Duration::ZERO, 0);
    let n = std::mem::take(&mut *shared.net.lock().unwrap());
    let notes = std::mem::take(&mut *shared.notes.lock().unwrap());
    (n.panel, n.text.map(|t| t.1), notes.into_iter().map(|n| n.1).collect())
}

/// At the end of a run: what the cabinet keeps, to the `--kept` and
/// `--eeprom` files.
fn write_cabinet(g: &Game) {
    if let Some(file) = &g.kept {
        if let Err(e) = write_kept(file, &g.machine, &g.set) {
            eprintln!("{e}");
        }
    }
    // Link play's other cabinets, each to its own file.
    if let Some(l) = &g.link.set {
        for (m, file) in l.machines.iter().zip(&g.link.kept) {
            if let Err(e) = write_kept(file, m, &g.set) {
                eprintln!("{e}");
            }
        }
    }
    if let Some(file) = &g.eeprom {
        if let Err(e) = crate::saves::write_whole(file, &g.machine.bus.eeprom.save()) {
            eprintln!("{}: {e}", file.display());
        }
    }
}

/// Run-ahead as the menu's row asks for it now (`Shared::run_ahead`, 0
/// if the board model turned it off): made, dropped or set to another
/// number of frames. When that changes the machine shown, the trigger's
/// count of the machine whose pictures are shown from now (the real
/// machine latches its pictures only while it is the one).
fn run_ahead_as_asked(ra: &mut Option<model3::runahead::RunAhead>, real: &mut Machine, shared: &Shared) -> Option<u64> {
    let wanted = match shared.run_ahead_dropped.load(Ordering::Relaxed) {
        true => 0,
        false => shared.run_ahead.load(Ordering::Relaxed).min(crate::settings::MAX_RUN_AHEAD),
    };
    // (A reset's new machine latches, as it does without run-ahead.)
    real.bus.pci13.latch = ra.is_none();
    if wanted == ra.as_ref().map_or(0, |r| r.frames()) {
        return None;
    }
    match ra {
        _ if wanted == 0 => *ra = None,
        Some(r) => r.set_frames(wanted),
        None => match model3::runahead::RunAhead::new(real, wanted) {
            Ok(r) => *ra = Some(r),
            Err(e) => {
                eprintln!("run-ahead: {e}");
                shared.note(Level::Error, format!("Run-ahead is off: {e}"));
                shared.run_ahead_dropped.store(true, Ordering::Relaxed);
                return None;
            }
        },
    }
    println!("run-ahead     {wanted} from frame {}", real.frames);
    real.bus.pci13.latch = ra.is_none();
    Some(match ra {
        Some(r) => r.shadow().bus.pci13.triggers,
        None => real.bus.pci13.triggers,
    })
}

/// A frame's times for the run-ahead row's note and the end's report: the
/// game's own frame, the copy and the frames ahead (zero when off).
fn note_ahead(shared: &Shared, frame: Duration, copy: Duration, ahead: Duration) {
    let average = |a: &AtomicU64, x: f64| {
        let old = f64::from_bits(a.load(Ordering::Relaxed));
        a.store((if old == 0.0 { x } else { old + (x - old) * 0.05 }).to_bits(), Ordering::Relaxed);
    };
    average(&shared.frame_cost, frame.as_secs_f64());
    if !ahead.is_zero() {
        average(&shared.copy_cost, copy.as_secs_f64());
        shared.ahead[0].fetch_add(copy.as_micros() as u64, Ordering::Relaxed);
        shared.ahead[1].fetch_add(ahead.as_micros() as u64, Ordering::Relaxed);
        shared.ahead[2].fetch_add(1, Ordering::Relaxed);
        shared.ahead[3].fetch_add(frame.as_micros() as u64, Ordering::Relaxed);
    }
}

/// Wait for the next frame's turn: Some(Some(when)) when a display
/// refresh made it due (`Ticks`: the window counted it `when`), Some(None)
/// when the board's clock did (`clock`: its start and the frames run on
/// it), None to look again (paused, or the end). Following the display,
/// a window that has not counted a refresh for `REFRESH_STALL` (a hitch,
/// a window the desktop keeps out of sight) leaves the board model to its
/// clock until it does again; a refresh counted after such a gap makes
/// nothing due (the clock kept the time).
fn turn(shared: &Shared, clock: (Instant, u64)) -> Option<Option<Instant>> {
    let stall = Duration::from_secs_f64(crate::pacing::REFRESH_STALL);
    let mut t = shared.ticks.lock().unwrap();
    loop {
        if shared.quit.load(Ordering::Relaxed) || shared.paused.load(Ordering::Relaxed) {
            return None;
        }
        let now = Instant::now();
        let follow = shared.per_refresh.load(Ordering::Relaxed) != 0;
        if follow && t.owed > 0 {
            t.owed -= 1;
            return Some(Some(t.at.unwrap_or(now)));
        }
        let ticking = t.at.filter(|a| follow && now < *a + stall);
        let wake = match (ticking, crate::pacing::next_frame_at(now, clock.0, clock.1, FPS)) {
            (Some(a), _) => a + stall,
            (None, None) => return Some(None),
            (None, Some(at)) => at,
        };
        t = shared.ticked.wait_timeout(t, wake.saturating_duration_since(now)).unwrap().0;
    }
}

/// The lister's thread: each scene's polygons as a list for the window
/// (1 to 3 ms of a game's picture with the model ROM's models kept, and
/// far longer of what a start-up test leaves in the scene's memory: not
/// the board model's time).
fn lister(shared: Arc<Shared>, wake: Waker, models: Option<Arc<Vec<u32>>>, layout: scene::Layout) {
    // Watched by the hang watchdog until it ends, a panic or not.
    let _watched = watch::watched(&watch::LISTER);
    let mut kept = draw::Kept::default();
    // Smooth motion's: each scene's placings, matched with the one
    // before's (not across a load: its epoch is `loads`).
    let mut recorder = model3::smooth::Recorder::default();
    // How much wider than the screen the last picture listed was: the 2D
    // layers alone are made as wide, to go with it.
    let mut last_more = None;
    // The race over the pictures listed (`model3::hud_edges::Race`):
    // the 2D layers alone go with the last one's.
    let mut race = model3::hud_edges::Race::default();
    // And its HUD's gauges (`model3::hud_edges::gauges`), likewise.
    let mut last_gauges = Vec::new();
    // The loads (and resets, and run-ahead changes) seen: a scene taken
    // after one starts the pictures afresh, and one taken before one is
    // dropped.
    let mut seen_loads = 0;
    while !shared.quit.load(Ordering::Relaxed) {
        watch::idle!(watch::LISTER, "waiting for a scene");
        let slot = shared.scene.lock().unwrap();
        let (mut slot, _) =
            shared.scene_sent.wait_timeout_while(slot, Duration::from_millis(100), |s| s.is_none()).unwrap();
        let Some(mut scene) = slot.take() else { continue };
        let loads = shared.loads.load(Ordering::Relaxed);
        drop(slot);
        watch::run!(watch::LISTER, "listing a scene");
        watch::test_hang(&watch::LISTER);
        // The history, the width and the picture before are of another run.
        let fresh = loads != seen_loads;
        if fresh {
            seen_loads = loads;
            last_more = None;
            race = Default::default();
            if let Some(h) = &shared.history {
                h.clear();
            }
        }
        // Since a scene taken: a load has made it another run's.
        let gone = || shared.loads.load(Ordering::Relaxed) != loads;
        let Some(device) = scene.device.take() else {
            // The 2D layers alone, over the picture shown before (but one
            // of another run, or of another width: the window's aspect
            // changed since).
            let now = shared.more.load(Ordering::Relaxed);
            let fresh = fresh || last_more.is_some_and(|m| m != now);
            if fresh {
                last_more = None;
            }
            let more = last_more.unwrap_or(now);
            let edges = shared.hud_edges.load(Ordering::Relaxed) && race.on();
            let hud = shared.wide_hud.filter(|_| edges);
            let (layers, _) = model3::hud_edges::layers(&scene.tiles, more, hud.as_ref(), &last_gauges);
            let list = draw::List {
                width: model3::tiles::WIDTH + 2 * more,
                more,
                height: model3::tiles::HEIGHT,
                items: Vec::new(),
                spots: Vec::new(),
                backdrops: Vec::new(),
            };
            let (at, steady) = (scene.frame, scene.steady);
            {
                let mut spare = shared.spare.lock().unwrap();
                // A 3D device given back stays for the board model.
                scene.device = spare.take().and_then(|s| s.device);
                *spare = Some(scene);
            }
            let follow = shared.per_refresh.load(Ordering::Relaxed) != 0;
            let hud = Default::default();
            let frame = Frame { frame: at, list, layers, sheets: None, still: !fresh, between: None, hud, steady };
            let mut frames = shared.frame.lock().unwrap();
            if !gone() {
                frames.push(frame, follow);
            }
            drop(frames);
            wake(Wake::Frame(true));
            continue;
        };
        if gone() {
            *shared.spare.lock().unwrap() = Some(Scene { device: Some(device), ..scene });
            continue;
        }
        let started = Instant::now();
        let more = shared.more.load(Ordering::Relaxed);
        last_more = Some(more);
        let rom = models.as_deref().map(Vec::as_slice);
        let (list, between) = if shared.smooth.load(Ordering::Relaxed) {
            let (list, between) = model3::smooth::list_and_record(
                &mut recorder,
                &mut kept,
                &device,
                rom,
                layout,
                more,
                scene.frame,
                loads,
            );
            (list, Some(between))
        } else {
            recorder.forget();
            (draw::list_with(&mut kept, &device, rom, layout, None, more), None)
        };
        let mut list = list;
        let hud = shared.wide_hud.filter(|_| shared.hud_edges.load(Ordering::Relaxed));
        let (layers, hud) = model3::hud_edges::place(&scene.tiles, &mut list, hud.as_ref(), &mut race);
        last_gauges = hud.gauges().to_vec();
        let took = started.elapsed().as_micros() as u64;
        shared.listed.fetch_add(1, Ordering::Relaxed);
        shared.listing.fetch_add(took, Ordering::Relaxed);
        shared.listing_longest.fetch_max(took, Ordering::Relaxed);
        shared.lately[0].fetch_add(1, Ordering::Relaxed);
        shared.lately[1].fetch_max(took, Ordering::Relaxed);
        let sheets = scene.sheets.take();
        // From its frame's being due to now, against a refresh.
        let ms = scene.due.elapsed().as_secs_f64() * 1000.0;
        let (frame, steady) = (scene.frame, scene.steady);
        // To photo mode's history, which gives it back once copied; else
        // back now.
        match &shared.history {
            Some(h) => h.push(frame, device, scene.tiles, sheets.clone()),
            None => *shared.spare.lock().unwrap() = Some(Scene { device: Some(device), ..scene }),
        }
        let hz = f64::from_bits(shared.hz.load(Ordering::Relaxed));
        let refresh_ms = if hz > 0.0 { 1000.0 / hz } else { 1000.0 / FPS };
        shared.ready.lock().unwrap().iter_mut().for_each(|h| h.add(ms));
        for over in &shared.ready_over {
            over.fetch_add(u64::from(ms > refresh_ms), Ordering::Relaxed);
        }
        // Following the display, queued; else in place of one not yet drawn
        // (whose sheets it keeps).
        let follow = shared.per_refresh.load(Ordering::Relaxed) != 0;
        let mut frames = shared.frame.lock().unwrap();
        // (Checked with the frames held: a reset's blank, after its load,
        // takes what is there by then.)
        if !gone() {
            frames.push(Frame { frame, list, layers, sheets, still: false, between, hud, steady }, follow);
        }
        drop(frames);
        shared.listed_frame.store(frame, Ordering::Relaxed);
        wake(Wake::Frame(true));
    }
}

// ------------------------------------------------------------ the window

/// The picture stretched over a rectangle of the window.
const SHOW: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) n: u32) -> V {
    let p = vec2<f32>(f32(n & 1u), f32(n >> 1u));
    return V(vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    return textureSample(picture, smooth_sampler, v.uv);
}
";

/// The narrowest and the widest picture: the board's, and twice 16 to 9.
const ASPECTS: std::ops::RangeInclusive<f32> = 4.0 / 3.0..=32.0 / 9.0;

/// `16:9` as a width over a height, if it is in `ASPECTS`.
pub(crate) fn parse_aspect(v: &str) -> Option<f32> {
    let (w, h) = v.split_once(':')?;
    Some(w.parse::<f32>().ok()? / h.parse::<f32>().ok()?).filter(|r| ASPECTS.contains(r))
}

/// How many points a picture of this width over its height goes on
/// beyond the screen's, on each side.
fn more_for(aspect: f32) -> usize {
    let wider = aspect.clamp(*ASPECTS.start(), *ASPECTS.end()) / ASPECTS.start() - 1.0;
    (wider * model3::tiles::WIDTH as f32 / 2.0).round() as usize
}

/// Where the picture goes in a `w` by `h` target: where the player's frame
/// places it (`place`, in the window's pixels) when the target is the
/// window, else as large as fits ([`shown`]). A copy of the picture alone
/// (the still, a save's thumbnail, a photo: `Session::picture_at`) is never
/// placed by the window's frame, which put it off to one side, cut off.
fn place_in(
    place: Option<(f32, f32, f32, f32)>,
    window: bool,
    (w, h): (u32, u32),
    width: usize,
    more: usize,
) -> (f32, f32, f32, f32) {
    place.filter(|_| window).unwrap_or_else(|| shown(w, h, width, more))
}

/// Where a window of this size has a picture `width` points across,
/// `more` of them on each side beyond the board's, which is four to
/// three: as large as fits. Its left and top, width and height.
fn shown(w: u32, h: u32, width: usize, more: usize) -> (f32, f32, f32, f32) {
    let aspect = ASPECTS.start() * width as f32 / (width - 2 * more).max(1) as f32;
    let (w, h) = (w as f32, h as f32);
    // Within a point or two of the window's shape is the window's shape.
    let (pw, ph) = if (w / h / aspect - 1.0).abs() < 0.005 {
        (w, h)
    } else if w > h * aspect {
        (h * aspect, h)
    } else {
        (w, w / aspect)
    };
    ((w - pw) / 2.0, (h - ph) / 2.0, pw, ph)
}

/// The picture's scale for a resolution setting: the board's pixels this
/// many times, or (None) as many as the window has room for.
fn scale_of(r: gpu::RenderRes) -> Option<u32> {
    match r {
        gpu::RenderRes::Board(k) => Some(u32::from(k).clamp(1, 8)),
        _ => None,
    }
}

/// [`paint_picture`], and with the picture page's Compare up (`wipe`:
/// the part of the window left of its divider, in pixels) the arcade
/// original there: the picture drawn again with no styles and no CRT
/// look (the screen rows stay: they are not a style's) into a kept
/// picture, and that part of it copied over (`gpu::screen::Screen::wipe`, the
/// Model 2 player's). Twice the drawing, only while the menu is open.
fn paint_window(
    g: &mut Gpu,
    frame: Option<&Frame>,
    scale: Option<u32>,
    (w, h): (u32, u32),
    target: &wgpu::TextureView,
    look: picture::Look,
    wipe: Option<(u32, u32, u32, u32)>,
) {
    let Some(rect) = wipe.filter(|_| frame.is_some()) else {
        g.compare = None;
        return paint_picture(g, frame, scale, (w, h), target, look, true);
    };
    let format = g.config.format;
    let mut compare = g.compare.take().unwrap_or_else(|| gpu::screen::Screen::new(&g.device, &g.queue));
    let before = compare.before(&g.device, w, h, format);
    (g.original, g.drawn) = (true, None);
    paint_picture(g, frame, scale, (w, h), &before, picture::Look { filter: gpu::ScreenFilter::OFF, ..look }, true);
    (g.original, g.drawn) = (false, None);
    paint_picture(g, frame, scale, (w, h), target, look, true);
    let mut enc = g.device.create_command_encoder(&Default::default());
    compare.wipe(&g.device, &mut enc, target, format, rect);
    g.queue.submit([enc.finish()]);
    g.compare = Some(compare);
}

/// Where [`paint_game`] draws the game's picture.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Onto {
    /// The window.
    Window,
    /// Settings' picture of it on a page of the menu (`Gpu::live`), which
    /// covers the window.
    Page,
    /// The style's close-up there ([`paint_closeup`]); `compare`: the
    /// arcade original beside it.
    Closeup { compare: bool },
}

/// The game's picture at a redraw (`Session::redraw`, `window_shot`): as
/// [`paint_window`] into `target`, or with a page of the menu showing
/// Settings' picture of it (`Session::onto`) into that texture
/// (`Gpu::live`), the window cleared under the page, which covers it, as
/// the Model 2 player draws the game for the page alone (`draw::Live`).
#[allow(clippy::too_many_arguments)]
fn paint_game(
    g: &mut Gpu,
    frame: Option<&Frame>,
    scale: Option<u32>,
    (w, h): (u32, u32),
    target: &wgpu::TextureView,
    look: picture::Look,
    wipe: Option<(u32, u32, u32, u32)>,
    onto: Onto,
) {
    let page = g.live.as_ref().map(|t| t.view.clone());
    // (Inside the gun border the picture's corners are square.)
    let mut squared = look;
    squared.filter.square |= g.border.is_some();
    let Some(page) = page.filter(|_| onto != Onto::Window) else {
        paint_window(g, frame, scale, (w, h), target, squared, wipe);
        return paint_border(g, (w, h), target);
    };
    match onto {
        Onto::Closeup { compare } => paint_closeup(g, frame, scale, &page, look, compare),
        _ => {
            paint_window(g, frame, scale, (w, h), &page, squared, wipe);
            paint_border(g, (w, h), &page);
        }
    }
    paint_picture(g, None, scale, (w, h), target, look, true);
}

/// The light-gun border, when it is on, over the black round the picture.
fn paint_border(g: &mut Gpu, size: (u32, u32), target: &wgpu::TextureView) {
    if let Some(border) = g.border {
        let on = (&g.device, &g.queue);
        crate::gunborder::Fill::draw(&mut g.border_fill, on, target, g.config.format, size, border);
    }
}

/// The style's close-up, as the Model 2 player's (`crate::closeup`): the
/// picture as large as fits in `target`, [`crate::CLOSEUP`] in size (the
/// page shows the middle of it larger), never placed by the player's
/// frame, without the screen filter, which is no part of a style; and with
/// `compare` the arcade original left of the middle, as Compare's wipe
/// draws it ([`paint_window`]).
fn paint_closeup(
    g: &mut Gpu,
    frame: Option<&Frame>,
    scale: Option<u32>,
    target: &wgpu::TextureView,
    look: picture::Look,
    compare: bool,
) {
    let [w, h] = crate::CLOSEUP;
    let place = g.place.take();
    let look = picture::Look { filter: gpu::ScreenFilter::OFF, ..look };
    paint_window(g, frame, scale, (w, h), target, look, compare.then_some((0, 0, w / 2, h)));
    g.place = place;
}
/// Clear `target`, `w` by `h`, and draw `frame`'s picture on it as large
/// as fits, `scale` times the board's pixels (None: as many as fit, up to
/// four times).
fn paint_picture(
    g: &mut Gpu,
    frame: Option<&Frame>,
    scale: Option<u32>,
    (w, h): (u32, u32),
    target: &wgpu::TextureView,
    look: picture::Look,
    window: bool,
) {
    let place = g.place;
    let picture = frame.map(|frame| {
        let (left, top, pw, ph) = place_in(place, window, (w, h), frame.list.width, frame.list.more);
        let scale = scale.unwrap_or_else(|| (ph.ceil() as u32).div_ceil(frame.list.height.max(1) as u32).clamp(1, 4));
        // The picture is drawn once at a scale: a refresh that shows it
        // again (a display faster than the board's 60 Hz, the menu open,
        // a picture late) puts the same in the window.
        let drawn = g.renderer.drawn().filter(|_| g.drawn == Some(scale));
        let picture = match drawn {
            Some(picture) => picture,
            None => {
                g.drawn = Some(scale);
                let layers = Some((&frame.layers[0][..], &frame.layers[1][..]));
                match g.original {
                    true => g.renderer.draw_original(&frame.list, layers, scale),
                    false => g.renderer.draw(&frame.list, layers, scale),
                }
            }
        };
        let view = picture.create_view(&Default::default());
        // The screen filter and the Screen rows (`picture`), when set.
        if look.active() {
            let rect = (left, top, pw, ph);
            let game = (frame.list.width as f32, frame.list.height as f32, frame.list.more as f32);
            g.finish.paint(&g.device, &g.queue, &view, &g.sampler, target, g.config.format, rect, look, game);
            return None;
        }
        let bind = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("show"),
            layout: &g.show_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&g.sampler) },
            ],
        });
        Some((bind, (left, top, pw, ph)))
    });
    if picture.as_ref().is_some_and(Option::is_none) {
        return;
    }
    let picture = picture.flatten();
    let mut enc = g.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("show"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some((bind, (left, top, pw, ph))) = &picture {
            pass.set_viewport(*left, *top, *pw, *ph, 0.0, 1.0);
            pass.set_pipeline(&g.show);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..4, 0..1);
        }
    }
    g.queue.submit([enc.finish()]);
}

/// Where a linked machine's picture `frame` stands in the window, as large as
/// fits in its `cell` of it: left, top, width and height (the board's four to
/// three while there is none).
fn in_cell(cell: &crate::link::Cell, frame: Option<&Frame>) -> (f32, f32, f32, f32) {
    let (width, more) = frame.map_or((4, 0), |f| (f.list.width, f.list.more));
    let (left, top, w, h) = shown(cell.w, cell.h, width, more);
    (cell.x as f32 + left, cell.y as f32 + top, w, h)
}

/// Link play on one screen: each machine's picture as large as fits in its
/// cell of the window (`link::cells`, the Model 2 player's layout), this
/// machine's first; each drawn once at a scale, as [`paint_picture`]
/// draws one (no screen filter or Compare: those are a single picture's).
fn paint_link(
    g: &mut Gpu,
    views: &mut [View],
    main: Option<&Frame>,
    scale: Option<u32>,
    (w, h): (u32, u32),
    target: &wgpu::TextureView,
    layout: crate::link::Layout,
) {
    let (cells, _) = crate::link::cells(1 + views.len(), (w, h), layout);
    let Gpu { device, queue, renderer, drawn, show, show_layout, sampler, .. } = g;
    let mut shows = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        let (renderer, drawn, frame) = match i {
            0 => (&mut *renderer, &mut *drawn, main),
            _ => {
                let v = &mut views[i - 1];
                (
                    v.renderer.get_or_insert_with(|| gpu::m3::Renderer::new(device, queue)),
                    &mut v.drawn,
                    v.frame.as_ref(),
                )
            }
        };
        let Some(frame) = frame else { continue };
        let (left, top, pw, ph) = in_cell(cell, Some(frame));
        let scale = scale.unwrap_or_else(|| (ph.ceil() as u32).div_ceil(frame.list.height.max(1) as u32).clamp(1, 4));
        let fresh = renderer.drawn().is_none() || *drawn != Some(scale);
        if fresh {
            *drawn = Some(scale);
            renderer.draw(&frame.list, Some((&frame.layers[0][..], &frame.layers[1][..])), scale);
        }
        let Some(picture) = renderer.drawn() else { continue };
        let view = picture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("show"),
            layout: show_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        shows.push((bind, (left, top, pw, ph)));
    }
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("show"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(show);
        for (bind, (left, top, pw, ph)) in &shows {
            pass.set_viewport(*left, *top, *pw, *ph, 0.0, 1.0);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..4, 0..1);
        }
    }
    queue.submit([enc.finish()]);
}

/// Where the gear lever stands (0 neutral, 1 to 4) after `does` is
/// pressed (`down`) or let go, from `gear` ([`Session::lever`]): a step
/// moves it a place and stops at the ends; a place's button puts it there,
/// and with a real gate (`gate`, "Gear lever" as a Model 2 game's
/// `GearLatch::gate`) letting go of the place it is in is neutral.
fn lever_moved(gear: usize, does: Does, down: bool, gate: bool) -> usize {
    match does {
        Does::Shift(true) if down => (gear + 1).min(4),
        Does::Shift(false) if down => gear.saturating_sub(1),
        Does::Gear(n) if down => usize::from(n).min(4),
        Does::Gear(n) if gate && n > 0 && gear == usize::from(n) => 0,
        _ => gear,
    }
}

/// The window and the GPU as the player lends them ([`Session::start`]):
/// the session draws with the player's device and queue, into the
/// player's surface (given at each redraw), configured as `config`.
pub struct Host {
    pub window: Arc<Window>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    /// The surface can be made copyable (`COPY_SRC`), which the surround's
    /// spill and lighting read the picture back with; the player makes it
    /// so while they do ([`Session::surface_copy`]).
    pub copy_offered: bool,
    /// The window has been out of the full screen (`crate::set_fullscreen`).
    pub was_windowed: bool,
}

/// The session's side of the window and the GPU: the player's (`Host`)
/// and what the Model 3 picture and the menu over it are drawn with.
struct Gpu {
    window: Arc<Window>,
    /// The display's refresh rate (Hz), if known.
    refresh: Option<f64>,
    /// The player's surface's configuration, as last configured.
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: gpu::m3::Renderer,
    show: wgpu::RenderPipeline,
    show_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The menu over the picture: egui, its window input and its renderer.
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui: egui_wgpu::Renderer,
    /// The GPU's time a frame (`crate::gputime`), where the device has
    /// timestamp queries (the player opened it with the performance
    /// overlay on): timed only while the overlay is up.
    gpu_timer: Option<crate::gputime::GpuTimer>,
    /// What keeps a graphics card's clocks up in play, and how much of it
    /// a frame (`gpu::warm`); None on one that is not to be.
    warm: Option<(gpu::warm::Warm, u32)>,
    /// The board's frame it last worked for.
    warmed: u64,
    /// The picture's screen filter and screen adjustment (`picture`).
    finish: picture::Finish,
    /// The picture styles drawn with (`picture::Styling`), and Compare's
    /// "before" picture and wipe while it is up; the next picture is drawn
    /// as the arcade original (`paint_window`).
    styling: picture::Styling,
    compare: Option<gpu::screen::Screen>,
    original: bool,
    /// The scale the frame shown was drawn at, by `renderer`: None until
    /// it is drawn.
    drawn: Option<u32>,
    /// Photo mode's passes (the Model 2 player's: depth of field, the
    /// look, the finish), made the first time it opens.
    passes: Option<gpu::PhotoPasses>,
    /// The bezel surround's pass (the Model 2 player's, `surround_gpu`):
    /// the frame, the spill, the streaks and the lamps round the picture.
    surround: crate::surround_gpu::Surround,
    /// Where the picture goes in the window when a frame of the player's
    /// places it (left, top, width, height in pixels); None: as large as
    /// fits ([`shown`]).
    place: Option<(f32, f32, f32, f32)>,
    /// The light-gun border round it (`crate::gunborder`), and what fills it.
    border: Option<crate::gunborder::Border>,
    border_fill: Option<crate::gunborder::Fill>,
    /// Settings' picture of the game while a page of the menu wants it
    /// (`pages::Pages::live`): a texture of the window's size, made and
    /// freed as the Model 2 player's is (`crate::live_slot`), known to the
    /// menu's egui.
    live: Option<crate::PreviewTarget>,
}

impl Gpu {
    /// What the session draws with, on `host`'s device; the GPU timed when
    /// `timing` (and the device can).
    fn new(host: Host, timing: bool, refresh: Option<f64>) -> Gpu {
        let Host { window, device, queue, config, copy_offered: _, was_windowed: _ } = host;
        let surround = crate::surround_gpu::Surround::new(&device, config.format);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("show"),
            source: wgpu::ShaderSource::Wgsl(SHOW.into()),
        });
        let show_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("show"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("show"),
            bind_group_layouts: &[Some(&show_layout)],
            immediate_size: 0,
        });
        let show = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("show"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let renderer = gpu::m3::Renderer::new(&device, &queue);
        let egui_ctx = egui::Context::default();
        crate::theme::install(&egui_ctx);
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui = egui_wgpu::Renderer::new(&device, config.format, Default::default());
        let timing = timing && device.features().contains(crate::gputime::features());
        let gpu_timer = timing.then(|| crate::gputime::GpuTimer::new(&device, &queue)).flatten();
        let warm = gpu::warm::Warm::for_game(&device);
        Gpu {
            window,
            refresh,
            config,
            device,
            queue,
            renderer,
            show,
            show_layout,
            sampler,
            egui_ctx,
            egui_state,
            egui,
            gpu_timer,
            warm,
            warmed: 0,
            finish: Default::default(),
            styling: Default::default(),
            compare: None,
            original: false,
            drawn: None,
            passes: None,
            surround,
            place: None,
            border: None,
            border_fill: None,
            live: None,
        }
    }
}

/// What the pads hold of the game's controls (by the controls' order) at
/// a read (`Session::read_pads`): the buttons and the sticks' ways bound as
/// keys (`level`), the presses since the last read no longer held
/// (`tapped`, kept for the board model's next read), and the sticks and
/// triggers on dials (`analog`).
struct PadsRead {
    level: Vec<f32>,
    tapped: Vec<f32>,
    analog: Vec<feel::Analog>,
}

impl PadsRead {
    fn new(n: usize) -> PadsRead {
        PadsRead { level: vec![0.0; n], tapped: vec![0.0; n], analog: vec![Default::default(); n] }
    }

    /// Each player's pads onto their controls, as `who` says (`read_pads`):
    /// just you, every pad is player 1's. A player's pads give their
    /// buttons together, each through its own gate in `hub`, and the one in
    /// charge of the player its sticks and triggers (`value`, `axis`: a
    /// pad's). A pad the bindings name is none of this: `joy` reads it.
    fn players<I: Copy + Eq + std::hash::Hash>(
        &mut self,
        binds: &[Bind],
        controls: &[Control],
        (who, ctx): (&crate::players::Players<I>, &crate::players::Ctx<I>),
        hub: &crate::padhub::PadHub<I>,
        value: &dyn Fn(I, Button) -> f32,
        axis: &dyn Fn(I, gilrs::Axis) -> f32,
    ) {
        let players = if who.is_set(ctx) { ctx.players.min(crate::players::MAX) } else { 1 };
        for p in 0..players {
            let mine: Vec<I> = who.pads_of(p, ctx).into_iter().filter(|id| !hub.is_claimed(*id)).collect();
            let charge = match who.in_charge(p, ctx) {
                Some(crate::players::Who::Pad(id)) if mine.contains(&id) => Some(id),
                _ => None,
            };
            let held = |b| mine.iter().any(|&id| hub.pad_held(id, b));
            let seen = |b| mine.iter().any(|&id| hub.pad_button(id, b));
            let value = |b| charge.map(|id| value(id, b));
            let axis = |a| charge.map(|id| axis(id, a));
            self.source(binds, controls, p as u8 + 1, &held, &seen, &value, &axis);
        }
    }

    /// One player's pads onto the controls of `player` (where a binding
    /// leaves it to the pad's), through `binds`: their buttons, `held` now
    /// or `seen` (held, or pressed since the last read: `padhub::PadHub`),
    /// and the sticks and triggers of the pad in charge of the player
    /// (`value`, `axis`: None without one; `players::Players::in_charge`). A wheel's or a gun's
    /// inputs add up (two keys' ways), any other control is held by the
    /// most any of its inputs holds it; of two dials' inputs the one
    /// pushed the furthest steers.
    #[allow(clippy::too_many_arguments)]
    fn source(
        &mut self,
        binds: &[Bind],
        controls: &[Control],
        player: u8,
        held: &dyn Fn(Button) -> bool,
        seen: &dyn Fn(Button) -> bool,
        value: &dyn Fn(Button) -> Option<f32>,
        axis: &dyn Fn(gilrs::Axis) -> Option<f32>,
    ) {
        for (k, input, amount) in binds.iter().filter_map(|&(input, does)| match does {
            Does::Hold(name, whose, amount) => {
                let p = if whose == 0 { player } else { whose };
                controls.iter().position(|c| c.name == name && c.player == p).map(|k| (k, input, amount))
            }
            Does::Shift(_) | Does::Gear(_) => None,
        }) {
            let kind = controls[k].kind;
            let dial = matches!(kind, Kind::Wheel(..) | Kind::Pedal(..));
            match input {
                // A trigger on a dial is a position (`feel`), the pad's own.
                Input::Pad(b @ (Button::LeftTrigger2 | Button::RightTrigger2)) if dial => {
                    if let Some(v) = value(b) {
                        self.steer(k, feel::Analog { v: v * amount, from: feel::From::Trigger });
                    }
                }
                Input::Pad(b) => {
                    if held(b) {
                        Self::put(&mut self.level, kind, k, amount);
                    } else if seen(b) {
                        Self::put(&mut self.tapped, kind, k, amount);
                    }
                }
                // A wheel, a dial or a gun's aim takes the stick's whole
                // way, a pedal its half, through the player's tuning
                // (`feel`); a switch its half.
                Input::Stick(a, back) => {
                    let Some(v) = axis(a).map(|v| if back { -v } else { v }) else { continue };
                    match kind {
                        // (A gun's are the cursor's: `aim`.)
                        Kind::Aim(..) => {}
                        Kind::Wheel(..) => self.steer(k, feel::Analog { v, from: feel::From::Stick }),
                        Kind::Pedal(..) => self.steer(k, feel::Analog { v: v.max(0.0), from: feel::From::Stick }),
                        Kind::Switch(..) => Self::put(&mut self.level, kind, k, v.max(0.0)),
                    }
                }
                // A way of the stick bound as a key: it holds its control
                // as far as it is pushed.
                Input::Dir(a, back) => {
                    let Some(v) = axis(a).map(|v| if back { -v } else { v }) else { continue };
                    Self::put(&mut self.level, kind, k, v.max(0.0) * amount);
                }
                Input::Key(_) | Input::Mouse(_) | Input::Point(_) | Input::Joy(..) => {}
            }
        }
    }

    /// The named devices' elements (`Input::Joy`) onto the controls of the
    /// players they are bound to, read as a Model 2 game reads them
    /// (`crate::joy::Joy`, the player's, through `wheel` and `tuning`): an
    /// axis on a wheel or a pedal is its position (of a wheel and a stick,
    /// the one turned further steers; past the device's calibration and
    /// the wheel tuning, not the steering feel, which is a stick's), on an
    /// aim where it points; an axis bound to a pedal that is a button of
    /// the manifest (`harley`'s rear brake) how far it is pressed; any
    /// other element a button, held as a key holds it.
    fn joy(
        &mut self,
        binds: &[Bind],
        controls: &[Control],
        joy: &crate::joy::Joy,
        wheel: crate::joy::WheelTuning,
        tuning: crate::controls::Tuning,
    ) {
        use romset::bindings::joy::ElementKind;
        use romset::controls::AxisUse;
        for &(input, does) in binds {
            let (Input::Joy(t, how), Does::Hold(name, whose, amount)) = (input, does) else { continue };
            let Some(k) = controls.iter().position(|c| c.name == name && c.player == whose.max(1)) else { continue };
            let kind = controls[k].kind;
            let device = |v: f32| feel::Analog { v: v * amount, from: feel::From::Device };
            match (how, kind) {
                (Some(how), Kind::Wheel(..) | Kind::Pedal(..)) => {
                    self.steer(k, device(joy.axis(&t, how, wheel, tuning)))
                }
                (Some(how), _) => Self::put(&mut self.level, kind, k, joy.axis(&t, how, wheel, tuning) * amount),
                (None, Kind::Pedal(..)) if t.element.kind == ElementKind::Axis => {
                    self.steer(k, device(joy.axis(&t, AxisUse::OneWay, wheel, tuning)))
                }
                (None, _) => {
                    if joy.button(&t) {
                        Self::put(&mut self.level, kind, k, amount);
                    }
                }
            }
        }
    }

    fn put(to: &mut [f32], kind: Kind, k: usize, v: f32) {
        to[k] = match kind {
            Kind::Wheel(..) | Kind::Aim(..) => to[k] + v,
            _ => to[k].max(v),
        };
    }

    fn steer(&mut self, k: usize, a: feel::Analog) {
        if a.v.abs() >= self.analog[k].v.abs() {
            self.analog[k] = a;
        }
    }
}

pub struct Session {
    /// The JIT's hot-block list, kept now and then and at the end.
    jit_list: Option<crate::jitlist::JitList>,
    shared: Arc<Shared>,
    controls: Vec<Control>,
    /// The game's controls as the menu's manifest, their bindings (the
    /// defaults with the player's changes, kept as `id`'s), and what each
    /// key, the mouse and a gamepad's inputs do from them.
    layout: Layout,
    bindings: romset::Bindings,
    binds: Vec<Bind>,
    /// The settings the Model 2 player keeps, this game's place in them
    /// (`model3/SET`, and the borrowed set's), and its settings as they
    /// are now.
    settings: crate::settings::Settings,
    id: String,
    parent: Option<String>,
    values: crate::settings::GameSettings,
    /// `--aspect W:H` wider than 4:3, until the menu's Aspect row changes.
    aspect_wide: Option<f32>,
    /// The Esc menu, what the pad asks it for, and its way to the sound.
    menu: crate::menu::Menu,
    pad_nav: crate::pad::PadNav,
    /// Between the pads and the game, the Model 2 player's own (`padhub`,
    /// `pad::Gate`): Start and Select together open the menu, Select with
    /// another button is a hotkey, and neither leaks into the game. `gate`
    /// is the player's own (`--nav`'s), and while a pad's event is handled
    /// that pad's, swapped in (`swap_gate`); `hub` has every pad, each with
    /// its gate and its presses since the board model last read, and `pad`
    /// is the pad in use (the player's, lent with who plays: `lend_pads`);
    /// `pad_taps` is what the last read found pressed and let go, for the
    /// board model's next read.
    gate: crate::pad::Gate,
    hub: crate::padhub::PadHub<GamepadId>,
    pad: Option<GamepadId>,
    pad_taps: Vec<f32>,
    /// On the settings screen View is Undo, and the tuning dock tells a
    /// trigger's tap from a hold.
    view_tap: crate::pages::ViewTap,
    triggers: crate::pad::Triggers,
    /// The pad's moves for the menu, each with whether it is a repeat.
    navs: Vec<(crate::launcher::Nav, bool)>,
    /// The named devices (wheels, pedals, shifters: `crate::joy`), the
    /// player's, lent with its pads (`lend_joy`, given back in `Ended`):
    /// one `devices.txt` and one profile of each kind of cabinet for both
    /// boards. Read for the game as a Model 2 game's (`PadsRead::joy`),
    /// set up on the Controls page. Until lent, none known and nothing
    /// written.
    joy: crate::joy::Joy,
    /// The named devices' elements on the gear lever held at the last
    /// read: a press moves it, as a key's does.
    lever_held: std::collections::HashSet<Input>,
    /// The sound, for the menu's levels, the overlay and the report (the
    /// board model's thread drives it).
    sound: Option<Heard>,
    args: Args,
    gpu: Option<Gpu>,
    /// The pad in use as the menu's Controls page shows it, as it was at
    /// the last frame.
    pad_live: crate::controls::PadLive,
    /// The audio stream, kept on this thread, which opened it.
    stream: Option<crate::sound::Stream>,
    /// Link play on one screen: the other machines' audio streams, likewise,
    /// one a slot of the link set's sounds (None: that machine's boards
    /// don't run). The board model's thread stops a machine's boards that
    /// the link audio mode leaves out (`LinkSet::set_audio`, as Model 2's)
    /// and says so (`Shared::streams_off`); the stream, which must stay on
    /// the thread that opened it, is closed here then
    /// ([`Session::close_dropped_streams`]), as Model 2's closes with its
    /// boards.
    link_streams: Vec<Option<crate::sound::Stream>>,
    /// A network session (this window's cabinet of one): the menu says the
    /// game runs on under it, and greys what Model 2's greys there.
    net: bool,
    /// The board model's, the lister's and the sound boards' threads,
    /// joined as the session closes.
    threads: Vec<JoinHandle<()>>,
    /// What the keys (and the mouse) and the gamepads each hold of the
    /// controls.
    by_key: Vec<f32>,
    by_pad: Vec<f32>,
    /// The guns as the pads' sticks aim them.
    aims: aim::Aims,
    /// Where the mouse last was, as shares of the board's picture (`lever`).
    mouse: Option<[f32; 2]>,
    /// What a pad's sticks and triggers hold of the dials (`feel`), and
    /// F6's steering feel set aside (not kept).
    by_analog: Vec<feel::Analog>,
    steer_ab: bool,
    /// Where the gear lever stands: 0 neutral, 1 to 4.
    gear: usize,
    /// The frame being shown, and the sheets as last sent.
    frame: Option<Frame>,
    /// Smooth motion's in-betweens drawn, and their lists' time in all
    /// (for `--stats` and the end's report).
    smoothed: u64,
    smoothing: Duration,
    sheets: Vec<u16>,
    started: Instant,
    drawn: u64,
    /// What each present showed, for `--stats` and the end's report.
    presents: crate::pacing::Presents,
    /// Following the display: when the surface last gave a texture, and
    /// the intervals between (for the end's report).
    acquired: Option<Instant>,
    acquire_gaps: crate::pacing::Hist,
    /// Since when the menu has been open, and its time open before: the
    /// board model waits then, so it is not in the run's speed.
    menu_since: Option<Instant>,
    menu_time: Duration,
    /// Variable refresh (`--vrr` over the saved setting): the board's
    /// clock paces, and each picture is presented once.
    vrr: bool,
    /// Following the display: the refreshes counted ([`Follow`]), and the
    /// pacing last said in the log.
    follow: Follow,
    said: Option<String>,
    /// The surface gave no texture at the last redraw (a window minimised
    /// or out of sight): the board's clock paces until it does again, and
    /// its frames ask for the redraws (as the Model 2 player's draw, no
    /// redraw asks for the next itself, which would spin).
    no_surface: bool,
    /// The performance overlay (`perf`).
    perf: perf::Perf,
    /// The set's save states' folder (`--home`'s `saves/`), and what the
    /// menu's slots page last read of it.
    saves: PathBuf,
    slot_cache: Option<Vec<Option<crate::saves::SlotInfo>>>,
    /// `Host::was_windowed`, as it is now.
    was_windowed: bool,
    /// The screen filter drawn with, and whether it is too slow
    /// (`watch_filter`).
    filter_watch: crate::tooslow::Watch,
    /// The menu asked for a load, and closes once it has taken.
    load_closes: bool,
    /// The menu's Quit reModel was chosen: the player quits once the
    /// session has closed.
    quit_asked: bool,
    /// Photo mode while it is open, and what it lists the scene with: the
    /// model ROM's words, the node layout and the models it has parsed
    /// (kept from one session to the next).
    photo: Option<photo::Photo>,
    models: Option<Arc<Vec<u32>>>,
    scene_layout: scene::Layout,
    photo_kept: draw::Kept,
    /// The keys held while the menu's controller check is up (`check`).
    check_keys: std::collections::HashSet<KeyCode>,
    /// Who plays: the player's model (`players::Players`), lent
    /// (`seated`), and what it is asked about this set, as the pads were at
    /// the last poll (`crate::Seating`: its kind of cabinet, how many
    /// players a cabinet of it seats, `binds::players`, or the machines
    /// linked on this screen); the Players page over the menu while it is
    /// open, or set aside while Controls is up from one of its cards, and
    /// the shoulder buttons held to join on it.
    who: crate::players::Players<gilrs::GamepadId>,
    seating: crate::Seating,
    /// The player's `--stick-log` (lent as the pads are, by the player:
    /// `Ended::stick_log` gives it back): what the pad in use's sticks and
    /// triggers read, a line a board frame, as over a Model 2 game.
    pub stick_log: Option<crate::sticklog::StickLog>,
    seat_n: usize,
    players: Option<crate::launcher::PlayersScreen>,
    players_held: Option<crate::launcher::PlayersScreen>,
    shoulders: crate::players::Shoulders<gilrs::GamepadId>,
    /// The box over the game that has lost a player's controller, and
    /// those played on without (`crate::lost::Watch`, the Model 2
    /// player's), the keys pressed under it (not the game's until let go),
    /// and whether the player's run is one nobody sits at (`--seconds`,
    /// `--frames`, `--shot`, a replay: no box, as over a Model 2 game).
    lost: crate::lost::Watch,
    held_back: std::collections::HashSet<KeyCode>,
    pub(crate) unattended: bool,
    /// Operator mode while it is on (`crate::operator`, `switches`), and
    /// when Select+X was pressed once, waiting for a second.
    operator: Option<crate::operator::Mode>,
    operator_armed: Option<Instant>,
    /// The rumble (`rumble`): the set's protocol (None: not decoded), a
    /// stop asked for (a pad gone), Test rumble asked for, and what the
    /// Rumble tab says.
    ff_protocol: Option<romset::FfProtocol>,
    ff_stop: bool,
    /// Not link play.
    alone: bool,
    ff_test: Option<Option<u8>>,
    rumble_view: crate::menu::RumbleView,
    /// Link play on one screen: the other machines' pictures, each beside
    /// this machine's (`paint_link`).
    views: Vec<View>,
    /// The bezel surround (`surround`, the Model 2 player's own session of
    /// it): the set's key for its lookups (None: a set the catalogue does
    /// not know), the player's frame and what it keeps between redraws,
    /// whether the window's surface can be copied from, and what the last
    /// redraw drew round the picture (something, and something that reads
    /// the picture back).
    surround_key: Option<romset::scopes::GameKey>,
    surround: crate::surround::session::Surround,
    copy_offered: bool,
    surround_on: bool,
    surround_copy: bool,
    /// The player's start cover is held (`Play::start_held`, set before each wake): A or
    /// Start lifts it (`starting::Lift`, the Model 2 player's rule), and `start_lifted`
    /// tells the player so. (The cover is the player's: only the pads are read here.)
    pub(crate) start_held: bool,
    pub(crate) start_lifted: bool,
    /// What the player does for the session, as it does for its own games: the
    /// menu's sound to play after this redraw, and Factory settings' "forget
    /// how long it was played".
    pub(crate) cue: Option<crate::menusound::Cue>,
    pub(crate) forget_played: bool,
    menu_sound: crate::menusound::OverGame,
    /// The sound of the keys pressed in the menu since its last redraw.
    typed: Option<crate::menusound::Cue>,
    /// The board's frames when the play time was last counted.
    counted: u64,
    lift: crate::starting::Lift,
    /// The title's poster beside Game settings (`pages.sheet_art`), read once
    /// on a thread (`read_poster`): the launcher's texture is its egui's, not
    /// this session's.
    poster: Option<menu::Poster>,
    /// What System settings over the set names of the player's library
    /// (`crate::system_view`): the Model 2 games found and the launcher's
    /// count of games, lent by the player (`Session::lend_library`).
    library: (Vec<&'static str>, usize),
    /// The launcher's preview drawn as the screen would show the set (its
    /// settings stand beside it), as a Model 2 preview's `presented`.
    pub(crate) presented: bool,
    /// The launcher's preview is Settings' picture of the set, held at a
    /// frame (`Session::preview_hold_at`) and silent, as a Model 2
    /// preview's `sample`.
    pub(crate) sample: bool,
}

/// Another machine's picture in link play on one screen: its lister's side
/// (`Shared`, of which it uses the pictures), the frame shown, and what it
/// is drawn with (made at its first picture).
struct View {
    shared: Arc<Shared>,
    frame: Option<Frame>,
    renderer: Option<gpu::m3::Renderer>,
    drawn: Option<u32>,
}

impl View {
    fn of(shared: Arc<Shared>) -> View {
        View { shared, frame: None, renderer: None, drawn: None }
    }
}

/// The window's count of the display's refreshes, which make the board
/// model's frames due when it follows the display.
#[derive(Default)]
struct Follow {
    /// When it last counted, the fraction of a refresh carried, and the
    /// refreshes counted.
    last: Option<Instant>,
    part: f64,
    refreshes: u64,
}

impl Follow {
    /// A redraw at `now` on a display of `hz`, at `k` game frames a
    /// refresh: the frames due since the last are the board model's to run
    /// (at most `OWED_MOST` waiting). After a gap over `REFRESH_STALL` none
    /// are: the board model went on by its clock meanwhile.
    fn tick(&mut self, shared: &Shared, now: Instant, hz: f64, k: f64) {
        let n = match self.last {
            Some(l) if now.saturating_duration_since(l).as_secs_f64() <= crate::pacing::REFRESH_STALL => {
                crate::pacing::refreshes_gone(&mut self.part, now.saturating_duration_since(l).as_secs_f64(), hz)
            }
            _ => {
                self.part = 0.0;
                0
            }
        };
        self.last = Some(now);
        let before = self.refreshes;
        self.refreshes += n;
        let frames = ((self.refreshes as f64 * k).floor() - (before as f64 * k).floor()) as u64;
        let mut t = shared.ticks.lock().unwrap();
        t.owed = (t.owed + frames).min(OWED_MOST);
        t.at = Some(now);
        drop(t);
        shared.ticked.notify_one();
    }

    /// Not following (the clock paces, or the menu is open): the next
    /// count starts afresh.
    fn stop(&mut self, shared: &Shared) {
        self.last = None;
        *shared.ticks.lock().unwrap() = Ticks::default();
    }
}

impl Session {
    fn control(&self, name: &str, player: u8) -> Option<usize> {
        self.controls.iter().position(|c| c.name == name && c.player == player)
    }

    /// The lever put in place `gear` (0 neutral): the board's switch of
    /// that place closed, the others open.
    fn put_gear(&mut self, gear: usize) {
        self.gear = gear.min(4);
        for (k, name) in ["gear1", "gear2", "gear3", "gear4"].iter().enumerate() {
            if let Some(c) = self.control(name, 1) {
                self.by_key[c] = f32::from(u8::from(self.gear == k + 1));
            }
        }
    }

    /// What an input on the gear lever does as it is pressed (`down`) or
    /// let go: a step moves it a place as it is pressed; a place's button
    /// (an H gate's) puts it there, and with "Gear lever: a real gate"
    /// (`gear_gate`, as a Model 2 game's) letting go of it is neutral.
    fn lever(&mut self, does: Does, down: bool) {
        let gear = lever_moved(self.gear, does, down, self.values.gear_gate);
        if gear != self.gear {
            self.put_gear(gear);
        }
    }

    /// The mouse in the window: where the first player's gun points. It
    /// reaches as far as the board's own picture does, and beside that,
    /// in a wider one, points at its edge.
    fn point(&mut self, x: f64, y: f64) {
        self.mouse_at(x, y);
        let Some([left, top, w, h]) = self.aimed_picture() else { return };
        let along = |at: f64, from: f32, size: f32| (2.0 * (at as f32 - from) / size.max(1.0) - 1.0).clamp(-1.0, 1.0);
        for (down, v) in [(false, along(x, left, w)), (true, along(y, top, h))] {
            for (k, _) in self.keyed(Input::Point(down)) {
                self.by_key[k] = v;
            }
        }
        self.mouse = Some([(x as f32 - left) / w.max(1.0), (y as f32 - top) / h.max(1.0)]);
        self.hold();
    }

    /// The controls `input` holds, of player `player` where the binding
    /// leaves it to the input's, with the amount each is held at.
    fn held_by(&self, input: Input, player: u8) -> Vec<(usize, f32)> {
        self.binds
            .iter()
            .filter(|(i, _)| *i == input)
            .filter_map(|(_, does)| match *does {
                Does::Hold(name, whose, amount) => {
                    self.control(name, if whose == 0 { player } else { whose }).map(|k| (k, amount))
                }
                Does::Shift(_) | Does::Gear(_) => None,
            })
            .collect()
    }

    /// The gear lever moved, if `input` moves it (`lever`): pressed, or
    /// let go (`down` false).
    fn shifted(&mut self, input: Input, down: bool) {
        let does = self.binds.iter().find(|(i, d)| *i == input && matches!(d, Does::Shift(_) | Does::Gear(_)));
        if let Some(&(_, does)) = does {
            self.lever(does, down);
        }
    }

    /// Put together what the keys and the pad hold, for the board model.
    fn hold(&mut self) {
        let mut held = self.shared.held.lock().unwrap();
        for (k, c) in self.controls.iter().enumerate() {
            held.digital[k] = match c.kind {
                Kind::Wheel(..) | Kind::Aim(..) => (self.by_key[k] + self.by_pad[k]).clamp(-1.0, 1.0),
                _ => self.by_key[k].max(self.by_pad[k]),
            };
            // A pad's press let go before the board model read stays
            // until it does (`feel::Held::tapped`).
            if self.pad_taps[k] != 0.0 {
                held.tapped[k] = std::mem::take(&mut self.pad_taps[k]);
            }
        }
        // Operator mode: the pad's d-pad down and A as Service and Test
        // (added to the keyboard's F1 and F2).
        if let Some(op) = &self.operator {
            for (name, on) in [("service", op.service), ("test", op.test)] {
                if let Some(k) = self.control(name, 1).filter(|_| on) {
                    held.digital[k] = 1.0;
                }
            }
        }
        held.analog.clone_from(&self.by_analog);
        held.tuning = self.values.tuning.with_feel_bypassed(self.steer_ab);
        held.stick_moves = !self.values.stick_point;
        held.mouse = self.mouse;
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        let button = self.shot(button, down);
        self.press(Input::Mouse(button), down);
    }

    fn key(&mut self, code: KeyCode, down: bool) {
        self.press(Input::Key(code), down);
    }

    /// A key or a mouse button pressed or let go.
    fn press(&mut self, input: Input, down: bool) {
        self.shifted(input, down);
        for (k, turn) in self.keyed(input) {
            let held = &mut self.by_key[k];
            // A wheel's two keys: letting go of one while the other is
            // held leaves the other's turn.
            *held = if down {
                turn
            } else if *held == turn {
                0.0
            } else {
                *held
            };
        }
        self.hold();
    }

    /// The gamepads' events since the last frame (`gilrs`, the player's),
    /// `--nav`'s due and the player's own `--nav` events due (`nav`), as
    /// the Model 2 player takes its own (`Play::poll_pads`, `Play::heard`):
    /// each is told to who plays (`players::wiring`), and to the Players
    /// page while it is up; every pad's buttons go through the pad hub
    /// (`padhub`), each pad through its own gate; to the menu while it is
    /// open. Then what the pads hold now is read for the game (`read_pads`).
    fn pad(&mut self, mut gilrs: Option<&mut Gilrs>, nav: Vec<crate::pad::Event>) {
        use crate::players::{self, wiring};
        let now = Instant::now();
        let mut events: Vec<(crate::pad::Event, Src)> = Vec::new();
        self.claim_pads(gilrs.as_deref());
        self.seating = self.seating_now(gilrs.as_deref());
        self.who.tick(now);
        self.return_from_buttons();
        let (pointing, unpointed) = self.pointing_now();
        if let Some(gilrs) = gilrs.as_deref_mut() {
            // The controller check counts every device's raw events.
            crate::inputcheck::see_pads(gilrs);
            // A device that is not (or no more) a pad is not the pad in use
            // (as the Model 2 player's `poll_pads`).
            for (id, _) in gilrs.gamepads().filter(|(id, _)| self.joy.is_named(usize::from(*id))) {
                crate::joy::source::leave_pads(id, &mut self.pad, &mut self.hub);
            }
            // The player's gilrs keeps no state of its own
            // (`joy::source::builder`): its events come through the Model 2
            // player's pump, which filters a pad's and keeps the state the
            // sticks and triggers are read from (`read_pads`), and gives
            // every device's raw elements to `joy`. (Sticks that point a
            // gun come unfiltered, as there.)
            if unpointed {
                crate::joy::source::rest_sticks(gilrs);
            }
            let mut raw = Vec::new();
            loop {
                let next =
                    crate::joy::source::pump(gilrs, |g, id| self.joy.names(id, &g.gamepad(id)), pointing, &mut raw);
                raw.iter().for_each(|e| crate::wheel_input(&mut self.menu.pages.wheel, e, now));
                raw.drain(..).for_each(|e| self.joy.event(e, now));
                let Some((e, named)) = next else { break };
                crate::inputcheck::see_pad_event(gilrs, &e, now);
                // When it happened, which a stall can leave well before now.
                let at = now.checked_sub(e.time.elapsed().unwrap_or_default()).unwrap_or(now);
                let p = gilrs.gamepad(e.id);
                let name = p.name().to_string();
                // What is pressed under the box is not the game's until let
                // go (as the Model 2 player's `heard`).
                if let Some(crate::pad::Event::Pressed(b)) = crate::pad::Event::from_gilrs(&e.event) {
                    if self.lost.holds_back(b) {
                        self.hub.gate_mut(e.id).keep(b);
                    }
                }
                // Whose it is, and what it says about who is in charge (the
                // Model 2 player's `heard`).
                if let Some(said) = wiring::PadEv::of(&e.event) {
                    let seating = self.seating.clone();
                    let ctx = seating.ctx();
                    let describe = || (players::pad_key(&p), players::pad_detail(&p));
                    let lost = wiring::seen(&mut self.who, e.id, said, named, describe, &ctx, at);
                    // A network game can't be paused for it (`lost::said_gone`).
                    if let Some(text) = crate::lost::said_gone(&lost, self.net, self.alone(), &mut self.who, &ctx) {
                        self.menu.warn(text);
                    }
                    // Under the box, a press that joins takes the lost place,
                    // and a wheel, which the menus don't read, works it (the
                    // Model 2 player's, `lost::Watch::heard`).
                    let under = !self.menu.open && self.players.is_none();
                    let (joy, bindings) = (&self.joy, &self.bindings);
                    let mine = |t: &romset::bindings::joy::JoyToken| joy.id_of(t.device) == Some(e.id.into());
                    let gun = |b| wiring::gun_fire(bindings, b, mine, |t| joy.button(t));
                    let turn = |b| wiring::wheel_move(bindings, b, mine, |t| joy.button(t));
                    let (shoulders, who) = (&mut self.shoulders, &mut self.who);
                    let heard = self.lost.heard(under, shoulders, who, e.id, said, named, gun, turn, &ctx, at, now);
                    if let Some(p) = heard.joined {
                        crate::say_joined(&name, p);
                    }
                    self.navs.extend(heard.nav.map(|n| (n, false)));
                    if heard.all {
                        continue;
                    }
                    if let Some(screen) = &mut self.players {
                        let gun = match said {
                            wiring::PadEv::Down(b) if ctx.kind == romset::Cabinet::Gun => {
                                let mine =
                                    |t: &romset::bindings::joy::JoyToken| self.joy.id_of(t.device) == Some(e.id.into());
                                wiring::gun_fire(&self.bindings, b, mine, |t| self.joy.button(t))
                            }
                            _ => None,
                        };
                        let shoulders = &mut self.shoulders;
                        let (all, done) =
                            wiring::on_screen(screen, shoulders, &mut self.who, e.id, said, named, gun, &ctx, at);
                        if let Some(done) = done {
                            crate::say_joined(&name, done);
                        }
                        if all {
                            continue;
                        }
                    }
                }
                // Named devices (wheels, pedals) are read by `joy` alone: no
                // menu.
                if named {
                    match e.event {
                        EventType::Connected => println!("controller    connected: {name} (not a gamepad: bind it)"),
                        EventType::Disconnected => {
                            println!("controller    disconnected: {name}");
                            self.hub.forget(e.id);
                        }
                        _ => {}
                    }
                    continue;
                }
                let input = crate::pad::Event::from_gilrs(&e.event);
                // Caps and sentences follow the pad last pressed or pushed well over.
                if let Some(ev) = input {
                    crate::controls::note_pad_use(e.id.into(), ev, &name, p.vendor_id());
                }
                match e.event {
                    EventType::Connected => println!("controller    connected: {name}"),
                    EventType::Disconnected => {
                        println!("controller    disconnected: {name}");
                        // Rumble stops with the pad gone (as the Model 2 player's).
                        self.ff_stop = true;
                        self.hub.forget(e.id);
                        crate::controls::pad_gone(e.id.into());
                        if self.pad == Some(e.id) {
                            self.pad = None;
                        }
                    }
                    _ => {}
                }
                // Its press answers which of two it is: neither the game's
                // nor the menu's.
                if input.is_some_and(|ev| self.joy.who_pad(e.id.into(), ev)) {
                    continue;
                }
                let Some(ev) = input else { continue };
                // A pad the game's bindings name: its ordinary layout is off
                // (`Joy::claims`).
                let r = if self.hub.is_claimed(e.id) {
                    self.hub.claimed_event(e.id, ev, self.pad, self.playing())
                } else {
                    self.hub.event(e.id, ev, self.pad)
                };
                if r.took_over {
                    self.pad = Some(e.id);
                }
                events.extend(r.forward.map(|ev| (ev, Src::Pad(e.id))));
            }
            // Before any is used, the first pad there stands in.
            if !crate::controls::pad_in_use_known() {
                if let Some((id, p)) = gilrs.gamepads().find(|(id, _)| !self.joy.is_named(usize::from(*id))) {
                    crate::controls::pad_stands_in(id.into(), p.name(), p.vendor_id());
                }
            }
            // The pad in use is the Controls page's, the controller check's
            // and photo mode's.
            let in_use = self.pad.map(|id| gilrs.gamepad(id));
            self.pad_live = crate::controls::PadLive::of(in_use.as_ref());
            self.photo_steer(in_use);
            if self.menu.checking() {
                self.check_sample(in_use);
            }
        } else {
            self.photo_steer(None);
        }
        // Both shoulder buttons held long enough on the Players page.
        match &mut self.players {
            Some(screen) => {
                let ctx = self.seating.ctx();
                for (id, done) in wiring::screen_tick(screen, &mut self.shoulders, &mut self.who, &ctx, now) {
                    let name = gilrs.as_deref().map_or_else(String::new, |g| g.gamepad(id).name().to_string());
                    crate::say_joined(&name, done);
                }
            }
            // Under the box, both shoulders held take a lost place.
            None => {
                let (ctx, under) = (self.seating.ctx(), !self.menu.open);
                for (id, p) in self.lost.shoulders_tick(under, &mut self.shoulders, &mut self.who, &ctx, now) {
                    let name = gilrs.as_deref().map_or_else(String::new, |g| g.gamepad(id).name().to_string());
                    crate::say_joined(&name, p);
                }
            }
        }
        self.announce_controllers();
        self.watch_players(now);
        // `--nav`: the player's own pad (its gate, the menu's and the
        // hotkeys'), as the Model 2 player's.
        let at = self.started.elapsed().as_secs_f64();
        while let Some((_, ev)) =
            self.args.nav.front().is_some_and(|(t, _)| *t <= at).then(|| self.args.nav.pop_front()).flatten()
        {
            events.push((ev, Src::Player));
        }
        events.extend(nav.into_iter().map(|ev| (ev, Src::Player)));
        for (ev, src) in events {
            // A or Start lifts a held start and is kept from the game in every gate until
            // let go, as over a Model 2 game (`Play::pad_event`).
            match self.lift.event(ev, self.start_held && !self.over_the_game()) {
                crate::starting::Press::Lifts(b) => {
                    self.each_gate(|g| g.keep(b));
                    (self.start_held, self.start_lifted) = (false, true);
                    continue;
                }
                crate::starting::Press::LetGo(b) => self.each_gate(|g| g.release(b, now)),
                crate::starting::Press::Other => {}
            }
            if matches!(src, Src::Player) {
                self.triggers.scripted(ev);
            }
            // The pad's own gate stands in for the player's for this event.
            let swapped = self.swap_gate(src);
            self.pad_event(ev, src);
            if swapped {
                self.swap_gate(src);
            }
            // A press over before the board reads still lasts a frame
            // (`padhub`), unless the pad's gate keeps it from the game.
            if let (crate::pad::Event::Pressed(b), true, Src::Pad(id)) = (ev, self.playing(), src) {
                if crate::pad::tappable(b) {
                    self.hub.tap(id, b);
                }
            }
        }
        let in_use = gilrs.as_deref().zip(self.pad).map(|(g, id)| g.gamepad(id));
        self.menu.pages.triggers = self.triggers.held(in_use);
        // Start and Select held together long enough on any pad open the
        // menu; a Start or Select that was no chord reaches the game.
        if !self.menu.open && self.photo.is_none() {
            let mut open = self.gate.tick(now);
            open |= self.hub.tick(now);
            if open {
                self.set_menu(true);
                self.menu.pad_used = true;
            }
        }
        // A direction held in the menu (or the box) repeats.
        if (self.menu.open || self.lost.is_up()) && !self.menu.pages_listen() {
            self.navs.extend(self.pad_nav.repeat(Instant::now()).map(|n| (n, true)));
        }
        // The named devices, as the Model 2 player's `poll_pads` has them:
        // what is pressed in the menu or photo mode is not the game's, a
        // capture or calibration ends when its page is gone, the devices
        // waiting to be set up are told of over the menu, and so is which
        // of two sticks is which.
        if !self.playing() {
            self.joy.end_read();
        }
        self.joy.tick(now);
        if self.menu.open {
            // Settings > Controls chooses from the games found, starting on
            // the set's kind (the Model 2 player's `offer_kinds`).
            let games: Vec<&'static romset::Game> =
                self.library.0.iter().filter_map(|id| romset::games::find(id).ok()).collect();
            self.menu.pages.offer_kinds(&games, self.bindings.kind());
            // System settings' Controls opens on a stand-in of a kind, as
            // over a Model 2 game.
            let own = (!self.menu.system).then_some(&self.bindings);
            crate::tell_devices(&mut self.menu, &mut self.joy, own, self.photo.is_some());
        } else {
            self.menu.waiting = None;
        }
        if self.playing() && !self.args.scripted() && !self.args.preview {
            self.joy.watch_sticks(&self.bindings);
        }
        if let Some(text) = self.joy.who_said(now) {
            self.menu.warn(text);
        }
        self.read_pads(gilrs.as_deref());
        self.hold();
        // (Who plays, and a rumble chosen by a press, are kept.)
        self.who.save();
    }

    /// Say that a controller came, in the corner, as over a Model 2 game
    /// (`Play::announce_controllers`): never while the Players page is up
    /// (it shows there), and a device that needs setting up is told of as
    /// that.
    fn announce_controllers(&mut self) {
        if !self.who.has_arrivals() {
            return;
        }
        if self.players.is_some() || self.players_held.is_some() {
            self.who.settle_arrivals();
            return;
        }
        // (Under photo mode it waits.)
        if self.photo.is_some() {
            return;
        }
        let (joy, devices) = (&self.joy, std::cell::OnceCell::new());
        self.who.pass_over(|id| {
            let devices: &Vec<_> = devices.get_or_init(|| joy.devices(None));
            let own = devices.iter().find(|d| joy.id_of(d.key) == Some(id.into()));
            own.is_some_and(|d| d.setup == crate::joy::Setup::NotSetUp)
        });
        let ctx = self.seating.ctx();
        for d in self.who.arrivals(Instant::now()) {
            if let Some(text) = self.who.arrival_note(&d.name, &ctx) {
                self.menu.notify(text);
            }
        }
    }

    /// The pads the set's bindings name are theirs alone in it
    /// (`Joy::claims`), as the Model 2 player's `claim_pads`: no seat, and
    /// their ordinary layout off. (A scripted run or the launcher's
    /// preview reads no device: it has nothing to ask.)
    fn claim_pads(&mut self, gilrs: Option<&Gilrs>) {
        let real = !self.args.scripted() && !self.args.preview;
        let ask = !self.menu.open && self.photo.is_none();
        let ids = self.joy.playing(real.then_some(&self.bindings), ask);
        let pads = gilrs.into_iter().flat_map(|g| g.gamepads()).map(|(id, _)| id);
        self.hub.claim(pads.filter(|id| ids.contains(&usize::from(*id))).collect());
    }

    /// The game plays: its pad buttons are read (not the menu's, photo
    /// mode's, the box's over a lost controller or a binding's being
    /// waited for).
    fn playing(&self) -> bool {
        !self.menu.open && self.photo.is_none() && !self.lost.is_up()
    }

    /// Put the gate of `src`'s pad in `gate` and the player's in its place
    /// (call again to put them back); false for the player's own.
    fn swap_gate(&mut self, src: Src) -> bool {
        match src {
            Src::Pad(id) => std::mem::swap(&mut self.gate, self.hub.gate_mut(id)),
            Src::Player => return false,
        }
        true
    }

    /// What the pads hold of the game's controls now, read as the Model 2
    /// player reads its game's (`cabinet::Cabinet::devices`): each player's
    /// pads (`players::Players::pads_of`; just you, every pad is player
    /// 1's) give their buttons together, through each pad's own gate, and
    /// the pad in charge of the player (`Players::in_charge`: the one used
    /// last on purpose) its sticks and triggers. A press since the last
    /// read that is no longer held is a tap, kept for the board model's
    /// next read (`feel::Held::tapped`).
    fn read_pads(&mut self, gilrs: Option<&Gilrs>) {
        let mut read = PadsRead::new(self.controls.len());
        // Operator mode: every pad's d-pad down and A are service and test,
        // not the game's (a pad that came since too, as the Model 2 player
        // has it).
        self.operator_gates();
        let tuning = self.values.tuning.with_feel_bypassed(self.steer_ab);
        if self.playing() {
            // A pad the bindings name is read by `joy` (its buttons through
            // its own gate), as the Model 2 player feeds it.
            let dead = self.values.tuning.stick.dead as f32 / 100.0;
            for &id in self.hub.claimed() {
                let Some(p) = gilrs.map(|g| g.gamepad(id)) else { continue };
                let held = |b| self.hub.pad_button(id, crate::controls::button(b));
                self.joy.feed_pad(id.into(), crate::controls::raw_axes(&p), held, dead);
            }
            let seating = self.seating.clone();
            let ctx = seating.ctx();
            let pad = |id| gilrs.map(|g| g.gamepad(id));
            let value = |id, b| pad(id).map_or(0.0, |p| p.button_data(b).map_or(0.0, |d| d.value()));
            let axis = |id, a| pad(id).map_or(0.0, |p| p.value(a));
            read.players(&self.binds, &self.controls, (&self.who, &ctx), &self.hub, &value, &axis);
            self.aim_sticks(gilrs, &mut read.level, tuning);
            // The named devices, as a Model 2 game reads them.
            read.joy(&self.binds, &self.controls, &self.joy, self.values.wheel, tuning);
            self.joy_levers();
            // `--stick-log`: player 1's pad in charge, and what the named devices
            // give, as the Model 2 player logs them.
            let in_use = match self.who.in_charge(0, &ctx) {
                Some(crate::players::Who::Pad(id)) if !self.hub.is_claimed(id) => gilrs.map(|g| g.gamepad(id)),
                _ => None,
            };
            if let Some(log) = &mut self.stick_log {
                let b = &self.bindings;
                log.game(|a| {
                    (0..b.controls().analogs.len()).any(|i| b.controls().analogs[i].steering && b.axis(i).axis == a)
                });
                let raw = in_use.map(|p| crate::controls::raw_axes(&p));
                // What the read above hands the board model of the wheel and
                // pedals from a device (so the log shows what the set gets,
                // not only what the bindings say), where one is bound.
                let mut devices = crate::sticklog::Devices::of(Some(&self.joy), b, self.values.wheel, tuning);
                let got = |name: &str| {
                    let k = self.controls.iter().position(|c| c.name == name && c.player == 1);
                    k.map(|k| read.analog[k]).filter(|a| a.from == feel::From::Device).map_or(0.0, |a| a.v)
                };
                devices.steer = devices.steer.map(|_| got("wheel"));
                devices.gas = devices.gas.map(|_| got("accelerator"));
                devices.brake = devices.brake.map(|_| got("brake"));
                log.frame(self.shared.frames.load(Ordering::Relaxed), raw.as_ref(), None, tuning, devices);
            }
        }
        self.by_pad = read.level;
        self.by_analog = read.analog;
        self.pad_taps = read.tapped;
        // What was pressed since the last read is the board's now.
        self.hub.end_read();
        self.joy.end_read();
    }

    /// The named devices' elements on the gear lever (`Does::Shift`,
    /// `Does::Gear`): each moves it as it is pressed or let go, as a key
    /// bound there does (`lever`).
    fn joy_levers(&mut self) {
        let on: Vec<(Input, Does, bool)> = self
            .binds
            .iter()
            .filter_map(|&(input, does)| match (input, does) {
                (Input::Joy(t, _), Does::Shift(_) | Does::Gear(_)) => Some((input, does, self.joy.button(&t))),
                _ => None,
            })
            .collect();
        for (input, does, down) in on {
            if down != self.lever_held.contains(&input) {
                self.lever(does, down);
            }
            if down {
                self.lever_held.insert(input);
            } else {
                self.lever_held.remove(&input);
            }
        }
    }

    /// Load slot `slot` between this frame and the next. From the menu the
    /// game goes on once it has loaded; one that does not load leaves the
    /// menu up, its reason over it, as over a Model 2 game ([`take_notes`]
    /// closes it).
    ///
    /// [`take_notes`]: Session::take_notes
    fn load_slot(&mut self, slot: u8) {
        *self.shared.load_answer.lock().unwrap() = None;
        Shared::ask(&self.shared.load, slot);
        self.load_closes = self.menu.open;
    }

    /// Nothing the pads pressed is kept for the board model (the menu or
    /// photo mode opened or closed).
    fn forget_taps(&mut self) {
        self.hub.end_read();
        self.pad_taps.fill(0.0);
        self.shared.held.lock().unwrap().tapped.fill(0.0);
    }

    /// A gamepad's event, through the gate in `gate` (the pad's own) as a
    /// Model 2 game's (`App::pad_event`): Guide, or Start and Select
    /// together, opens and closes the menu; Select with Y, RB, LB or B is
    /// F8, F5, F9 or F6; to photo mode, a binding waited for, operator
    /// mode or the menu while they are up. The game reads the pads' buttons
    /// as they are held (`read_pads`); a press here only moves the gear
    /// lever.
    fn pad_event(&mut self, ev: crate::pad::Event, src: Src) {
        use crate::pad::Event;
        if self.photo.is_some() {
            return self.photo_pad_event(ev);
        }
        let now = Instant::now();
        if let Src::Pad(id) = src {
            if self.points(&ev, id) {
                return;
            }
        }
        if let Event::Released(b) = ev {
            self.gate.release(b, now);
        }
        if self.pages_input(ev, src, now) {
            return;
        }
        if self.operator.is_some() && self.operator_pad(ev) {
            return;
        }
        if let (Event::Pressed(b), false) = (ev, self.menu.open) {
            if let Some(hotkey) = self.gate.hotkey(b) {
                return self.hotkey(hotkey);
            }
        }
        if let Event::Pressed(b) = ev {
            if self.gate.press(b, now, self.menu.open) {
                self.set_menu(!self.menu.open);
                // (The focus ring and the pad's hints from the first frame.)
                self.menu.pad_used = true;
                return;
            }
        }
        // (The box over a lost controller is worked as the menu is, as over
        // a Model 2 game.)
        if self.menu.open || self.lost.is_up() {
            let nav = self.view_tap.nav(&mut self.pad_nav, ev, now, self.menu.on_pages());
            self.navs.extend(nav.map(|n| (n, false)));
            return;
        }
        match ev {
            Event::Pressed(b) if self.gate.passes(b, true) => self.shifted(Input::Pad(b), true),
            Event::Released(b) => self.shifted(Input::Pad(b), false),
            _ => {}
        }
    }

    /// What Select and a button do with the menu closed (`pad::Hotkey`), as
    /// over a Model 2 game: F8's photo, F5's quick save, F9's quick load,
    /// F6's steering feel, and the operator menu (Select+X twice,
    /// `switches`).
    fn hotkey(&mut self, hotkey: crate::pad::Hotkey) {
        use crate::pad::Hotkey;
        match hotkey {
            Hotkey::Photo => {
                self.end_operator();
                self.photo_open()
            }
            Hotkey::QuickSave => self.save_slot(0),
            Hotkey::QuickLoad => self.load_slot(0),
            Hotkey::Steering => self.toggle_steering_feel(),
            Hotkey::Operator => self.operator_hotkey(Instant::now()),
        }
    }

    /// Every gate (the player's own and each pad's of the hub).
    fn each_gate(&mut self, mut f: impl FnMut(&mut crate::pad::Gate)) {
        f(&mut self.gate);
        self.hub.gates_mut().for_each(&mut f);
    }

    /// How the board model is paced now (the Model 2 player's choice,
    /// `crate::pacing::follow`): game frames a display refresh when it
    /// follows the display, None when the board's clock paces; told to the
    /// board model's thread, and to the log when it changes.
    fn pacing(&mut self) -> Option<f64> {
        let g = self.gpu.as_mut()?;
        // A window not yet on a monitor (or kept out of sight) may not know it.
        if g.refresh.is_none() && self.drawn.is_multiple_of(60) {
            g.refresh = crate::refresh_hz(&g.window).or(self.args.refresh);
        }
        let hz = g.refresh;
        let behind = self.shared.behind.load(Ordering::Relaxed);
        let exact = self.values.exact;
        let k = hz
            .filter(|_| !self.no_surface)
            .and_then(|hz| crate::pacing::follow(self.vrr, false, exact, behind, crate::pacing::divisor(hz, FPS)));
        self.shared.per_refresh.store(k.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
        self.shared.hz.store(hz.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
        let say = match (k, hz) {
            (Some(k), Some(hz)) => format!(
                "following the display: a frame {} at {hz:.3} Hz, {:.2}% of the board's speed, the sound with it",
                if k == 1.0 { "a refresh" } else { "every other refresh" },
                hz * k / FPS * 100.0
            ),
            _ => format!(
                "the board's clock, {FPS} frames a second ({})",
                match hz {
                    _ if self.no_surface => "the window has no surface to draw on now".to_string(),
                    _ if self.vrr => "variable refresh: each picture presented once".to_string(),
                    _ if exact => "exact speed".to_string(),
                    _ if behind => "the board model is slower than a refresh".to_string(),
                    None => "the display's refresh rate is not known".to_string(),
                    Some(hz) => format!("a {hz:.2} Hz display is not near 60 or 120 Hz"),
                }
            ),
        };
        if self.said.as_ref() != Some(&say) {
            println!("pacing        {say}");
            self.said = Some(say);
        }
        k
    }

    /// Draw the newest frame into the window (the player's surface, in
    /// `core`), and the menu over it; `cover`, the player's start cover
    /// (`Play::m3_redraw`, in the player's egui, painted with `core`'s
    /// renderer), between them, as over a Model 2 game.
    pub fn redraw(&mut self, core: &mut crate::draw::Core, cover: Option<&crate::draw::OverlayPaint>) {
        if self.photo.is_some() {
            self.perf.pause();
            return self.photo_redraw(core);
        }
        let started = Instant::now();
        if let Some(l) = &mut self.jit_list {
            l.now_and_then();
        }
        // Start the game over: the board's picture before goes, as at power-on.
        let blank = self.shared.blank.swap(false, Ordering::Relaxed);
        if blank {
            drop(self.shared.frame.lock().unwrap().newest());
            self.frame = None;
            // Link play's other machines were reset with it.
            for v in &mut self.views {
                drop(v.shared.frame.lock().unwrap().newest());
                v.frame = None;
            }
        }
        self.overlay_sample();
        let overlay = self.menu_pass();
        let aspect = self.aspect();
        let k = self.pacing().filter(|_| !self.menu.open);
        self.perf.per_refresh = k;
        // (The too-slow rule needs the whole picture's time too.)
        let look = self.look();
        let time_gpu = self.want_gpu_time() || !look.filter.is_off();
        self.sync_styles();
        let wipe = self.menu.wipe_rect();
        // (Its texture goes as the pages close, as the Model 2 player's.)
        if !self.menu.on_pages() {
            self.live_picture(None);
        }
        let onto = self.onto();
        // The player's frame, if one is drawn, places the picture and says
        // how wide it is (`surround`).
        self.refresh_surround();
        let bordered = self.gpu.as_ref().and_then(|g| self.bordered(g.config.width, g.config.height));
        let framed = match &bordered {
            Some(b) => Some(b.0),
            None => self.gpu.as_ref().and_then(|g| self.framed(g.config.width, g.config.height)),
        };
        let Some(g) = &mut self.gpu else { return };
        g.border = bordered.map(|b| b.1);
        let aspect = framed.map_or_else(|| aspect(g.config.width as f32 / g.config.height as f32), |f| f.0);
        g.place = framed.map(|f| f.1);
        // Link play's pictures are each the board's 4:3 in its cell.
        let more = if self.views.is_empty() { more_for(aspect) } else { 0 };
        self.shared.more.store(more, Ordering::Relaxed);
        self.shared.hud_edges.store(self.values.hud_edges, Ordering::Relaxed);
        for v in &self.views {
            v.shared.more.store(more, Ordering::Relaxed);
            v.shared.per_refresh.store(self.shared.per_refresh.load(Ordering::Relaxed), Ordering::Relaxed);
            v.shared.hz.store(self.shared.hz.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        let waiting = !self.shared.frame.lock().unwrap().is_empty();
        if self.frame.is_none() && !waiting && overlay.is_none() && !blank && cover.is_none() {
            return;
        }
        watch::run!(watch::MAIN, "model 3: surface acquire");
        let span = crate::perf::spans::begin();
        let acquired = core.surface.get_current_texture();
        crate::perf::spans::end(crate::perf::spans::Kind::Surface, span);
        let target = match acquired {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            outcome => {
                // As the Model 2 player's draw: a window not shown (a
                // timeout) is not configured again at each miss, which
                // left a swapchain behind each time.
                crate::draw::recover_surface(core, &g.config, &outcome);
                if let Some(o) = &overlay {
                    crate::draw::apply_egui_textures(&g.device, &g.queue, &mut g.egui, o);
                }
                if let Some(c) = cover {
                    crate::draw::apply_egui_textures(&g.device, &g.queue, &mut core.egui, c);
                }
                // The clock paces from now (`pacing`), the board model's
                // frames asking for the redraws (`user_event`).
                self.no_surface = true;
                self.perf.pause();
                self.perf.per_refresh = None;
                self.shared.per_refresh.store(0, Ordering::Relaxed);
                self.follow.stop(&self.shared);
                return;
            }
        };
        self.no_surface = false;
        // Following the display: the surface has given an image back, so a
        // refresh has gone by; its frame is the board model's to run now, and
        // the oldest picture waiting is shown (that of the refresh before,
        // or of the one before that when a picture came late).
        let acquired = Instant::now();
        match (k, g.refresh) {
            (Some(k), Some(hz)) => {
                self.follow.tick(&self.shared, acquired, hz, k);
                if let Some(ms) = self.acquired.map(|a| acquired.saturating_duration_since(a).as_secs_f64() * 1000.0) {
                    self.acquire_gaps.add(ms);
                    let at = if ms < 8.0 {
                        0
                    } else if ms <= 25.0 {
                        1
                    } else {
                        2
                    };
                    self.shared.acquires[at].fetch_add(1, Ordering::Relaxed);
                }
                self.acquired = Some(acquired);
            }
            _ => {
                self.follow.stop(&self.shared);
                self.acquired = None;
            }
        }
        // Following the display, the oldest picture waiting (`pictures`).
        let mut new = false;
        let taken = self.shared.frame.lock().unwrap().take(k);
        if let Some(mut frame) = taken {
            new = true;
            if let Some(sheets) = frame.sheets.take() {
                g.renderer.send_sheets_sent(&sheets);
                keep_sheets(&mut self.sheets, sheets);
            }
            self.frame = Some(frame.after(self.frame.take()));
            g.drawn = None;
        }
        // Link play: each other machine's oldest picture waiting too.
        for v in &mut self.views {
            let taken = v.shared.frame.lock().unwrap().take(k);
            if let Some(mut frame) = taken {
                new = true;
                let renderer = v.renderer.get_or_insert_with(|| gpu::m3::Renderer::new(&g.device, &g.queue));
                if let Some(sheets) = frame.sheets.take() {
                    renderer.send_sheets_sent(&sheets);
                }
                v.frame = Some(frame.after(v.frame.take()));
                v.drawn = None;
            }
        }
        // Smooth motion's in-betweens, as the Model 2 player's: on a display
        // faster than the board (not with variable refresh), not while the
        // board model is behind, nor with the menu open; the lister takes
        // each scene for them meanwhile. Each refresh draws the newest
        // picture's scene part way from the picture before's placings to
        // its own, by the time since its frame was due (one frame of
        // latency, never a guess at the next).
        let fast = crate::pacing::in_betweens(self.vrr, self.values.smooth, g.refresh, FPS)
            && !self.shared.behind.load(Ordering::Relaxed)
            && !self.menu.open
            && self.views.is_empty();
        self.shared.smooth.store(fast, Ordering::Relaxed);
        let between = self.frame.as_ref().filter(|_| fast).and_then(|f| {
            let b = f.between.as_ref().filter(|b| !b.still())?;
            let t = acquired.saturating_duration_since(f.steady).as_secs_f64() * FPS / b.gap as f64;
            let listing = Instant::now();
            let mut list = b.list(t as f32)?;
            f.hud.apply(&mut list);
            Some((list, listing.elapsed()))
        });
        let between = between.and_then(|(mut list, took)| {
            let f = self.frame.as_mut()?;
            std::mem::swap(&mut f.list, &mut list);
            g.drawn = None;
            (self.smoothed, self.smoothing) = (self.smoothed + 1, self.smoothing + took);
            Some(list)
        });
        watch::run!(watch::MAIN, "model 3: draw");
        let drawing = Instant::now();
        let span = crate::perf::spans::begin();
        let timed = time_gpu && g.gpu_timer.is_some();
        if let Some(t) = g.gpu_timer.as_mut().filter(|_| timed) {
            t.begin();
        }
        let view = target.texture.create_view(&Default::default());
        let (w, h) = (g.config.width, g.config.height);
        let scale = self.values.render;
        if self.views.is_empty() {
            paint_game(g, self.frame.as_ref(), scale_of(scale), (w, h), &view, look, wipe, onto);
        } else {
            paint_link(
                g,
                &mut self.views,
                self.frame.as_ref(),
                scale_of(scale),
                (w, h),
                &view,
                self.values.link_layout,
            );
        }
        if let (Some(mut list), Some(f)) = (between, self.frame.as_mut()) {
            // The frame's own list back; the next refresh draws afresh.
            std::mem::swap(&mut f.list, &mut list);
            g.drawn = None;
        }
        // The bezel surround round the picture (`surround`), over it and
        // under the menu, as on Model 2.
        let pic = g.place.or_else(|| self.frame.as_ref().map(|f| shown(w, h, f.list.width, f.list.more)));
        let pic = pic.map(|(x, y, pw, ph)| [x as u32, y as u32, pw as u32, ph as u32]);
        // (With the picture on the page alone, the surround has none round
        // it: it keeps its last light for the way back, as on Model 2.)
        let job = pic.filter(|_| onto == Onto::Window).and_then(|pic| self.surround_job(w, h, pic, false));
        self.surround_on = job.is_some();
        self.surround_copy = job.as_ref().is_some_and(|j| j.wants_copy([w, h]));
        let Some(g) = &mut self.gpu else { return };
        match &job {
            Some(j) => g.surround.draw(&g.device, &g.queue, &target.texture, j),
            None => g.surround.idle(),
        }
        // The start's cover over the game and its surround, under the menu.
        if let Some(c) = cover {
            crate::draw::paint_egui(&g.device, &g.queue, &mut core.egui, c, &view);
        }
        if let Some(o) = &overlay {
            crate::draw::paint_egui(&g.device, &g.queue, &mut g.egui, o, &view);
        }
        // Still collects the frames in flight when timing has been turned off.
        let filter_gpu = g.gpu_timer.as_mut().map_or_else(Vec::new, |t| t.finish(timed));
        self.perf.overlay.gpu.note(&filter_gpu, Instant::now());
        self.perf.overlay.last_draw = drawing.elapsed();
        crate::perf::spans::end(crate::perf::spans::Kind::Draw, span);
        // No `pre_present_notify`: on Wayland that holds the next redraw
        // for the compositor's frame callback, so nothing is queued ahead
        // and a redraw that comes late misses its refresh. The surface's
        // wait for a texture paces the redraws instead, as the Model 2
        // player's, with a present queued ahead to absorb a late one.
        watch::run!(watch::MAIN, "model 3: present");
        let span = crate::perf::spans::begin();
        g.queue.present(target);
        crate::perf::spans::end(crate::perf::spans::Kind::Present, span);
        let refresh = g.refresh;
        watch::run!(watch::MAIN, "model 3: after present");
        self.perf.overlay.presents.note(Instant::now());
        if self.menu.open {
            self.presents.pause();
        } else {
            self.presents.present(Instant::now(), g.refresh.unwrap_or(60.0), new);
            *self.shared.shown.lock().unwrap() = self.presents.total;
        }
        // Following the display, a redraw every refresh; and with
        // in-betweens, whatever paces.
        if k.is_some() || fast {
            g.window.request_redraw();
        }
        self.drawn += 1;
        self.presented(refresh, k.is_some() || fast);
        let running = self.shared.frames.load(Ordering::Relaxed) >= 400
            && self.views.is_empty()
            && !(self.menu.visible() || self.operator.is_some() || cover.is_some());
        self.watch_filter(look.filter.filter, &filter_gpu, running, k.is_some() || fast);
        self.shared.lately[2].fetch_add(1, Ordering::Relaxed);
        self.shared.lately[3].fetch_max(started.elapsed().as_micros() as u64, Ordering::Relaxed);
    }

    /// How the run has gone, as the end of a run says it: the frames run
    /// and the board model's time, the pictures, the sound, the pacing, the
    /// presents. Also a report's `pacing.txt` (`super::report`).
    pub(super) fn run_text(&self) -> Vec<String> {
        let mut lines = Vec::new();
        // The frames run this session (the machine's count starts again at
        // a reset, and is a state's after a load).
        let frames = self.shared.paced.iter().map(|p| p.load(Ordering::Relaxed)).sum::<u64>();
        // The time the board model ran: not the menu's.
        let menu = self.menu_time + self.menu_since.map_or(Duration::ZERO, |t| t.elapsed());
        let all = self.started.elapsed().as_secs_f64();
        let secs = (all - menu.as_secs_f64()).max(0.0);
        lines.push(format!(
            "ran           {frames} frames in {secs:.1} s{} ({:.2} of the board's speed), {:.1} ms of the board model a \
             frame ({} frames took more than a frame's time, the longest {:.1} ms); {} pictures drawn",
            if menu.is_zero() { String::new() } else { format!(" and {:.1} s in the menu", menu.as_secs_f64()) },
            frames as f64 / 60.0 / secs.max(1e-9),
            self.shared.busy.load(Ordering::Relaxed) as f64 / 1000.0 / frames.max(1) as f64,
            self.shared.slow.load(Ordering::Relaxed),
            self.shared.longest.load(Ordering::Relaxed) as f64 / 1000.0,
            self.drawn
        ));
        // Run-ahead's part of that (`model3::runahead`).
        let [copy, ahead, n, own] = [0, 1, 2, 3].map(|k| self.shared.ahead[k].load(Ordering::Relaxed));
        if n > 0 {
            lines.push(format!(
                "run-ahead     {} frames ahead for {n} frames: {:.2} ms of copying and {:.1} ms of frames ahead a \
                 frame, beside {:.1} ms of the game's own frame{}",
                self.values.run_ahead,
                copy as f64 / 1000.0 / n as f64,
                ahead as f64 / 1000.0 / n as f64,
                own as f64 / 1000.0 / n as f64,
                if self.shared.run_ahead_dropped.load(Ordering::Relaxed) { "; switched off" } else { "" }
            ));
        }
        let listed = self.shared.listed.load(Ordering::Relaxed);
        lines.push(format!(
            "pictures      the game asked for {} ({:.1} a second), {listed} were listed, {:.1} ms each ({:.1} ms the longest)",
            self.shared.asked.load(Ordering::Relaxed),
            self.shared.asked.load(Ordering::Relaxed) as f64 / secs.max(1e-9),
            self.shared.listing.load(Ordering::Relaxed) as f64 / 1000.0 / listed.max(1) as f64,
            self.shared.listing_longest.load(Ordering::Relaxed) as f64 / 1000.0,
        ));
        if self.smoothed > 0 {
            lines.push(format!(
                "in-betweens   {} drawn (smooth motion), their lists {:.2} ms each",
                self.smoothed,
                self.smoothing.as_secs_f64() * 1000.0 / self.smoothed as f64
            ));
        }
        if let Some(h) = &self.sound {
            let (m, rate, underruns, at) = h.report();
            lines.push(format!(
                "sound         {:.1} s made at the board's rate, for a device at {} Hz, {:.1} ms of the sound board's \
                 model a frame ({:.1} ms the longest); it ran dry {} times{}",
                m.made,
                rate,
                m.busy * 1000.0 / (m.made * 60.0).max(1.0),
                m.longest * 1000.0,
                underruns,
                if at.is_empty() { String::new() } else { format!(", at {at:.1?} s") }
            ));
        }
        let paced = [0, 1].map(|k| self.shared.paced[k].load(Ordering::Relaxed));
        lines.push(format!(
            "paced         {} frames by the display's refreshes, {} by the board's clock",
            paced[0], paced[1]
        ));
        let shown = self.presents.total;
        let lost =
            shown.drops + self.shared.dropped.load(Ordering::Relaxed) + self.shared.frame.lock().unwrap().dropped;
        let per_min = |n: u64| n as f64 * 60.0 / secs.max(1e-9);
        lines.push(format!(
            "presents      {} ({} of new pictures) to a {} display: {} repeated ({:.1} a minute), {lost} dropped \
             ({:.1} a minute), {} stalls over {:.0} ms; {} of {} refreshes had no new picture",
            shown.presents,
            shown.pictures,
            self.gpu.as_ref().and_then(|g| g.refresh).map_or("?".to_string(), |hz| format!("{hz:.3} Hz")),
            shown.repeats,
            per_min(shown.repeats),
            per_min(lost),
            shown.stalls,
            crate::pacing::REFRESH_STALL * 1000.0,
            shown.refreshes.saturating_sub(shown.pictures),
            shown.refreshes,
        ));
        // What settles a stutter's cause: the surface's textures a refresh
        // apart or bunched, and the pictures listed within a refresh of
        // their frame's being due or not.
        let a = &self.acquire_gaps;
        if let (Some(p1), Some(p50), Some(p99)) = (a.percentile(0.01), a.percentile(0.5), a.percentile(0.99)) {
            let (under, over) = (a.count_below(8.0), a.count_above(25.0));
            lines.push(format!(
                "acquires      {p50:.2} ms apart (p1 {p1:.2}, p99 {p99:.2}, the longest {:.1}): {under} under 8 ms, \
                 {over} over 25 ms",
                a.worst()
            ));
        }
        let ready = self.shared.ready.lock().unwrap()[0].clone();
        if let (Some(p50), Some(p99)) = (ready.percentile(0.5), ready.percentile(0.99)) {
            let q = self.shared.frame.lock().unwrap().queued;
            lines.push(format!(
                "ready         a picture listed {p50:.1} ms after its frame was due (p99 {p99:.1}, the longest {:.1}), \
                 {} over a refresh; {q} shown a refresh late from the queue",
                ready.worst(),
                self.shared.ready_over[0].load(Ordering::Relaxed),
            ));
        }
        lines
    }

    /// The run is over: say how it went, write the last picture if asked.
    fn finish(&mut self) {
        // Photo mode open at the end: `--shot` is of it, then it closes.
        self.photo_at_end();
        for line in self.run_text() {
            println!("{line}");
        }
        if let Some(l) = &self.perf.log {
            l.finish();
        }
        self.photo_report();
        if let Some(why) = self.shared.stopped.lock().unwrap().as_ref() {
            println!("stopped       {}", why.why());
        }
        let newest = self.shared.frame.lock().unwrap().newest();
        if let Some(mut frame) = newest {
            // Its sheets (and those of the frames dropped before it) to the
            // renderer, for the still and the shot.
            if let (Some(sheets), Some(g)) = (frame.sheets.take(), self.gpu.as_mut()) {
                g.renderer.send_sheets_sent(&sheets);
                keep_sheets(&mut self.sheets, sheets);
            }
            if let Some(g) = self.gpu.as_mut() {
                g.drawn = None;
            }
            self.frame = Some(frame.after(self.frame.take()));
        }
        // A game played (not a script's run): its last picture is where it
        // was left's thumbnail.
        if !self.args.scripted() {
            self.keep_left_thumb();
        }
        let over = if self.menu.open {
            "the menu"
        } else if self.operator.is_some() {
            "the operator bar"
        } else if self.shot_overlay() {
            "the performance overlay"
        } else if self.gpu.as_ref().is_some_and(|g| g.border.is_some()) {
            "the gun border"
        } else {
            "the bezel surround"
        };
        // A bezel surround drawn round the picture is in the shot too: the
        // window as it shows, as a Model 2 game's `--shot` is.
        let bordered = self.gpu.as_ref().is_some_and(|g| g.border.is_some());
        let over_picture =
            self.menu.open || self.operator.is_some() || self.shot_overlay() || self.surround_on || bordered;
        if let (Some(file), true) = (self.args.shot.clone(), over_picture && self.gpu.is_some()) {
            // The window as it shows, the menu or the overlay over the picture.
            match self.window_shot() {
                Ok((w, h, rgb)) => match std::fs::write(&file, ::png::encode_rgb(w as usize, h as usize, &rgb)) {
                    Ok(()) => println!("shot          {} (the window, with {over})", file.display()),
                    Err(e) => eprintln!("{}: {e}", file.display()),
                },
                Err(e) => eprintln!("--shot: {e}"),
            }
        } else if let (Some(file), Some(frame), Some(g)) = (&self.args.shot, &self.frame, self.gpu.as_mut()) {
            // The board's picture at its scale, as the renderer draws it (a
            // window that was never shown still has it).
            let scale = scale_of(self.values.render).unwrap_or(2);
            let layers = Some((&frame.layers[0][..], &frame.layers[1][..]));
            let (w, h) = (frame.list.width as u32 * scale, frame.list.height as u32 * scale);
            g.drawn = None;
            if let Some(styles) = g.styling.update(&self.values, self.saves.parent()) {
                g.renderer.set_styles(styles);
            }
            let picture = g.renderer.draw(&frame.list, layers, scale);
            let rgba = menu::read_back(&g.device, &g.queue, picture, w, h);
            let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            match std::fs::write(file, ::png::encode_rgb(w as usize, h as usize, &rgb)) {
                Ok(()) => println!("shot          {}", file.display()),
                Err(e) => eprintln!("{}: {e}", file.display()),
            }
        }
        // Link play's other machines: each its own picture beside it
        // (`shot-2.png` ..), as its renderer draws it.
        if let (Some(file), Some(g)) = (self.args.shot.clone(), self.gpu.as_ref()) {
            let scale = scale_of(self.values.render).unwrap_or(2);
            for (i, v) in self.views.iter_mut().enumerate() {
                if let Some(newest) = v.shared.frame.lock().unwrap().newest() {
                    v.frame = Some(newest.after(v.frame.take()));
                }
                let (Some(frame), Some(r)) = (v.frame.as_mut(), v.renderer.as_mut()) else { continue };
                if let Some(sheets) = frame.sheets.take() {
                    r.send_sheets_sent(&sheets);
                }
                let layers = Some((&frame.layers[0][..], &frame.layers[1][..]));
                let (w, h) = (frame.list.width as u32 * scale, frame.list.height as u32 * scale);
                let picture = r.draw(&frame.list, layers, scale);
                let rgba = menu::read_back(&g.device, &g.queue, picture, w, h);
                let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let to = file.with_file_name(format!(
                    "{}-{}.png",
                    file.file_stem().map_or("shot".into(), |s| s.to_string_lossy()),
                    i + 2
                ));
                match std::fs::write(&to, ::png::encode_rgb(w as usize, h as usize, &rgb)) {
                    Ok(()) => println!("shot          {} (machine {})", to.display(), i + 2),
                    Err(e) => eprintln!("{}: {e}", to.display()),
                }
            }
        }
    }
}

/// Why the board model stopped when it was not told to.
#[derive(Clone, Debug, PartialEq)]
pub enum Stopped {
    /// It can't go on: its CPU, a reset, a panic.
    Game(String),
    /// The save it was to start from does not load: nothing has run, and
    /// nothing was written.
    Place(String),
    /// The network game ended.
    Net(String),
}

impl Stopped {
    /// The reason itself, for the log.
    pub fn why(&self) -> &str {
        match self {
            Stopped::Game(why) | Stopped::Place(why) | Stopped::Net(why) => why,
        }
    }

    /// What the player is told, as of a Model 2 game.
    pub fn said(&self) -> String {
        match self {
            Stopped::Game(_) => crate::saves::GAME_STOPPED.to_string(),
            Stopped::Place(_) => crate::saves::UNREADABLE.to_string(),
            Stopped::Net(why) => format!("The network game ended: {why}"),
        }
    }
}

/// How a session ended ([`Session::close`]).
pub struct Ended {
    /// The set.
    pub set: String,
    /// How long it ran.
    pub secs: f64,
    /// Why the board model stopped, when it was not told to (its error, or
    /// the thread's panic): the player says so.
    pub stopped: Option<Stopped>,
    /// A replay's exit code (`--replay`).
    pub replayed: Option<i32>,
    /// The player-wide settings its menu, F7 and F11 may have changed (the
    /// session keeps its own copy of the settings: `menu::Kept`).
    pub fullscreen: bool,
    pub was_windowed: bool,
    pub overlay: crate::overlay::Setting,
    pub vrr: bool,
    /// Quit reModel was chosen in its menu.
    pub quit: bool,
    /// Where it was left is kept, to continue from.
    pub place_kept: bool,
    /// The menu it was left from was worked by a pad.
    pub pad_used: bool,
    /// The player's model of who plays, pad hub and pad in use, lent to the
    /// session (`Session::lend_pads`), with what its Players page and its
    /// pads changed.
    pub who: crate::players::Players<gilrs::GamepadId>,
    pub hub: crate::padhub::PadHub<gilrs::GamepadId>,
    pub pad: Option<gilrs::GamepadId>,
    /// The player's `--stick-log`, lent with the pads (`stick_log`).
    pub stick_log: Option<crate::sticklog::StickLog>,
    /// The player's named devices, lent with the pads (`Session::lend_joy`),
    /// with what its Controls page set up.
    pub joy: crate::joy::Joy,
    /// The player's wheel force (`Session::lend_wheel`).
    pub wheel: crate::wheel_force::Force,
    /// Writing the cabinet settings chosen while it ran failed: why.
    pub cabinet: Option<String>,
    /// The session's copy of the settings, with what its System settings
    /// changed (`Settings::take_system`).
    pub settings: crate::settings::Settings,
}

impl Session {
    /// Write the picture (or the window, with the menu or `--overlay` up)
    /// to `file` as the session closes, as `--shot` does: the player's own
    /// `--shot` when its run ends with a Model 3 set playing.
    pub fn shoot_at_end(&mut self, file: PathBuf) {
        self.args.shot = Some(file);
    }

    /// The set playing.
    pub fn set(&self) -> &str {
        &self.args.names[0]
    }

    /// A wake from the session's threads (`gilrs`: the player's gamepads,
    /// `nav`: the player's `--nav` events due, as the first pad's). True
    /// once the board model has stopped: the player then closes the
    /// session ([`Session::close`]).
    pub fn user_event(&mut self, wake: Wake, gilrs: Option<&mut Gilrs>, nav: Vec<crate::pad::Event>) -> bool {
        match wake {
            Wake::Frame(picture) => {
                self.keep_gpu_awake();
                self.pad(gilrs, nav);
                self.take_notes();
                self.close_dropped_streams();
                self.photo_tick();
                // The menu (or a notice) is redrawn a frame at a time, the
                // game paused or not. Following the display, the window
                // redraws every refresh anyway, and a picture waits for it.
                let following = self.drawn > 0 && self.perf.per_refresh.is_some();
                let over = self.menu.visible() || self.lost.is_up();
                if let (true, Some(g)) = ((picture && !following) || over, &self.gpu) {
                    g.window.request_redraw();
                }
                false
            }
            Wake::Done => true,
        }
    }

    /// Start the game over (and Factory settings) in link play on one screen, before
    /// the board model is asked: the sound boards the link audio mode wants
    /// and that don't run (Player 1 only stopped them, `close_dropped_streams`)
    /// made again, their streams opened here, the thread that keeps them, as
    /// Model 2's Start the game over in link play, a new session, makes them; the board
    /// model puts them in at the reset (`Shared::link_reopened`).
    pub(super) fn reopen_link_sounds(&mut self) {
        let n = self.link_streams.len() + 1;
        if self.net || self.views.is_empty() || self.sound.is_none() {
            return;
        }
        let audio = self.values.link_audio;
        let want: Vec<usize> =
            (0..n - 1).filter(|&i| self.link_streams[i].is_none() && audio.gains(i + 1, n).is_some()).collect();
        if want.is_empty() {
            return;
        }
        let (name, parents) = self.args.names.split_first().expect("a set");
        let set = match rom::Set::open(&self.args.rom, name, parents) {
            Ok(set) => set,
            Err(e) => return eprintln!("no sound for the other machines: {e}"),
        };
        let mix = (self.values.sfx_db, self.values.music_db);
        let mut made = Vec::new();
        for i in want {
            let Some((snd, stream, thread)) =
                link_board(&set, audio, i + 1, n, mix).and_then(|b| start_link_sound(b, mix))
            else {
                continue;
            };
            println!("link sound    machine {}: on again at the reset, its audio stream opened", i + 2);
            self.link_streams[i] = stream;
            self.threads.extend(thread);
            // Not to be closed as off before the board model has it.
            self.shared.streams_off.fetch_and(!(1 << i), Ordering::Relaxed);
            made.push((i, snd));
        }
        self.shared.link_reopened.lock().unwrap().extend(made);
    }

    /// In play, a little work for the GPU each of the board's frames,
    /// whether the game drew a picture in it or not: a card with too little
    /// to do lowers its clocks, and is then late with the next heavy
    /// pictures (docs/play.md, "Keeping the GPU awake").
    fn keep_gpu_awake(&mut self) {
        let frame = self.shared.frames.load(Ordering::Relaxed);
        if self.menu.open || self.photo.is_some() || self.no_surface || self.args.preview {
            return;
        }
        let Some(g) = &mut self.gpu else { return };
        if let Some((warm, times)) = g.warm.as_ref().filter(|_| g.warmed != frame) {
            warm.work(&g.device, &g.queue, *times);
            g.warmed = frame;
        }
    }

    /// Link play: close the audio streams of the machines whose sound boards
    /// the board model's thread has stopped (`Shared::streams_off`), as
    /// Model 2's link play closes a machine's stream with its boards.
    fn close_dropped_streams(&mut self) {
        let off = self.shared.streams_off.load(Ordering::Relaxed);
        for (i, stream) in self.link_streams.iter_mut().enumerate() {
            if off & (1 << i) != 0 && stream.take().is_some() {
                println!("link sound    machine {}: off, its audio stream closed", i + 2);
            }
        }
    }

    /// An event of the window's (the player's handles its closing, its
    /// size and its redraws: [`Session::resized`], [`Session::redraw`]).
    pub fn window_event(&mut self, event: &WindowEvent, held: winit::keyboard::ModifiersState) {
        // Remapping: the next key binds (Esc cancels), and doesn't reach the
        // menu or the game.
        // (As the Model 2 player's: the settings screen cancels its own
        // wait, and sees each key go down so its repeats are not presses.)
        if self.menu.pages_listen() && !self.menu.pages_tries() {
            if let WindowEvent::KeyboardInput { event: key, .. } = event {
                if key.state == ElementState::Pressed && !key.repeat {
                    match key.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {}
                        PhysicalKey::Code(k) => match crate::controls::code_name(k) {
                            Some(name) => {
                                self.menu.pages.caught(None, romset::bindings::Capture::Key(name.to_string()))
                            }
                            None => self.menu.warn("That key can't be bound: pick another"),
                        },
                        _ => self.menu.warn("That key can't be bound: pick another"),
                    }
                }
                if key.state == ElementState::Pressed {
                    if let Some(g) = &mut self.gpu {
                        let _ = g.egui_state.on_window_event(&g.window, event);
                        g.window.request_redraw();
                    }
                    return;
                }
            }
        }
        // egui sees everything (where the pointer is); while the menu is
        // open the game sees nothing.
        if let Some(g) = &mut self.gpu {
            let r = g.egui_state.on_window_event(&g.window, event);
            if (self.menu.visible() || self.lost.is_up()) && r.repaint {
                g.window.request_redraw();
            }
        }
        if self.photo.is_some() {
            return self.photo_window_event(event, held);
        }
        let open = self.menu.open;
        match *event {
            WindowEvent::KeyboardInput { ref event, .. } if !event.repeat => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    // (A field, a list or an armed action of the settings has every key.)
                    if self.menu.holds_keys() {
                        return;
                    }
                    if let Some(op) = self.operator.as_mut().filter(|_| down) {
                        op.pad_used = false;
                    }
                    let over = crate::shortcuts::Over {
                        menu: open,
                        pages: self.menu.on_pages(),
                        players: self.players.is_some(),
                        operator: self.operator.is_some(),
                    };
                    let does =
                        down.then(|| crate::shortcuts::of(code, held, cfg!(target_os = "macos"), over)).flatten();
                    match does {
                        Some(Shortcut::Fullscreen) => self.set_fullscreen(!self.settings.fullscreen),
                        Some(Shortcut::EndOperator) => self.end_operator(),
                        Some(Shortcut::Menu) => self.set_menu(!open),
                        Some(Shortcut::QuickSave) => self.save_slot(0),
                        Some(Shortcut::QuickLoad) => {
                            // (As the menu's own row: the game goes on from there.)
                            self.load_slot(0);
                        }
                        Some(Shortcut::Steering) => self.toggle_steering_feel(),
                        Some(Shortcut::Overlay) => self.cycle_overlay(),
                        Some(Shortcut::Photo) => {
                            self.end_operator();
                            self.photo_open()
                        }
                        Some(Shortcut::Theirs) => {}
                        None if open => {}
                        // Pressed under the box, it is not the game's until let go.
                        None if crate::lost::key_held_back(
                            &mut self.held_back,
                            code,
                            down,
                            false,
                            self.lost.is_up(),
                        ) => {}
                        None => self.key(code, down),
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } if !open => {
                self.who.mouse_moved((position.x, position.y), Instant::now());
                self.point(position.x, position.y)
            }
            WindowEvent::MouseInput { state, button, .. } if !open => {
                let down = state == ElementState::Pressed;
                if down {
                    self.who.click(Instant::now());
                }
                if !(down && self.lost.is_up()) {
                    self.button(button, down)
                }
            }
            _ => {}
        }
    }

    /// The window has lost the focus: a button let go elsewhere is never heard
    /// of, so photo mode's drag ends, and a control being tried is not tried
    /// any more, as over a Model 2 game.
    pub fn unfocused(&mut self) {
        self.photo_drag_ends();
        self.menu.pages.end_try();
    }

    /// The player's surface has been configured again (`config`: a new
    /// size, a new present mode).
    pub fn resized(&mut self, config: &wgpu::SurfaceConfiguration) {
        if let Some(g) = &mut self.gpu {
            g.config = config.clone();
            // A resize can mean the window moved to another monitor.
            g.refresh = crate::refresh_hz(&g.window).or(self.args.refresh);
            g.window.request_redraw();
        }
    }

    /// Ask the board model to stop (Back to games, the window closing, the
    /// player quitting): it keeps where it was, then wakes the player with
    /// [`Wake::Done`].
    pub fn stop(&self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        drop(self.shared.ticks.lock().unwrap());
        self.shared.ticked.notify_all();
        self.shared.scene_sent.notify_all();
        for v in &self.views {
            v.shared.quit.store(true, Ordering::Relaxed);
            v.shared.scene_sent.notify_all();
        }
    }

    /// End the session: its threads stopped and joined (the board model's
    /// first, which keeps where the game was), the run reported, the last
    /// picture kept as the launcher's still (and `--shot`), then its sound,
    /// its GPU resources and its board model dropped.
    pub fn close(mut self) -> Ended {
        self.stop();
        // The board model's first: it keeps the resume state, the cabinet
        // and the EEPROM, then ends.
        let mut threads = std::mem::take(&mut self.threads).into_iter();
        if let Some(board) = threads.next() {
            let _ = board.join();
        }
        if let Some(l) = &mut self.jit_list {
            l.save();
        }
        self.finish();
        // The lister ends with `quit`; the sound boards' thread when the
        // last sender to it has gone.
        self.sound = None;
        self.stream = None;
        self.link_streams.clear();
        for t in threads {
            let _ = t.join();
        }
        let stopped = self.shared.stopped.lock().unwrap_or_else(|e| e.into_inner()).take();
        // The cabinet settings chosen while it ran, now that it does not
        // (as a Model 2 game's when it is left: `Play::write_cabinet`), into
        // the kept file the board model has just written.
        // (Written, they change the cabinet: its place is no Continue.)
        let waited = self.menu.pages.cabinet.waits();
        let cabinet = self.menu.pages.cabinet.write().err();
        let place_kept = self.shared.place_kept.load(Ordering::Relaxed) && (!waited || cabinet.is_some());
        // (What a slider being dragged held back is written.)
        self.settings.hold_writes(false);
        let ended = Ended {
            set: self.args.names[0].clone(),
            secs: self.started.elapsed().as_secs_f64(),
            stopped,
            replayed: self.shared.replayed.lock().unwrap_or_else(|e| e.into_inner()).take(),
            fullscreen: self.settings.fullscreen,
            was_windowed: self.was_windowed,
            overlay: self.settings.overlay,
            vrr: self.settings.vrr,
            quit: self.quit_asked,
            place_kept,
            pad_used: self.menu.pad_used,
            who: {
                // The set is over: what it fell back to ends with it, as a
                // Model 2 game's (`Players::end_game`).
                self.who.end_game();
                std::mem::take(&mut self.who)
            },
            hub: std::mem::take(&mut self.hub),
            pad: self.pad.take(),
            stick_log: self.stick_log.take(),
            joy: std::mem::replace(&mut self.joy, crate::joy::Joy::lent()),
            wheel: std::mem::take(&mut self.menu.pages.wheel),
            cabinet,
            settings: self.settings.clone(),
        };
        // Its GPU resources go now, not at the device's next use.
        if let Some(g) = self.gpu.take() {
            let device = g.device.clone();
            drop(g);
            let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        }
        ended
    }
}

/// Keep what the cabinet keeps in `file`, whole or not at all
/// (`saves::write_whole`, as every file the player keeps).
fn write_kept(file: &std::path::Path, machine: &Machine, set: &str) -> Result<(), String> {
    crate::saves::write_whole(file, &machine.bus.kept(set)).map_err(|e| format!("{}: {e}", file.display()))
}

/// Put back what the cabinet kept in `file`. With no such file it is a
/// new cabinet ([`new_cabinet`]), kept in `file` from then on. A file
/// that does not read (damaged, another set's, a newer reModel's) is
/// moved aside, not written over, and the cabinet starts new.
/// `chips` gives the set's ROMs for that machine.
fn power_on(
    file: &std::path::Path,
    set: &str,
    chips: &dyn Fn() -> Result<rom::Roms, String>,
    jit: bool,
    machine: &mut Machine,
) -> Result<(), String> {
    match std::fs::read(file) {
        Ok(bytes) => match machine.bus.remember(&bytes, set) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let aside = kept::set_aside(file).map_err(|e| format!("{}: {e}", file.display()))?;
                eprintln!(
                    "kept          {} does not load ({e}); it is kept as {}, and this is a new cabinet",
                    file.display(),
                    aside.display()
                );
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", file.display())),
    }
    let Some(kept) = new_cabinet(set, chips, jit, Some(&format!("{} keeps it", file.display())))? else {
        return Ok(());
    };
    crate::saves::write_whole(file, &kept).map_err(|e| format!("{}: {e}", file.display()))?;
    machine.bus.remember(&kept, set).map_err(|e| format!("{}: {e}", file.display()))
}

/// What a new cabinet of `set` keeps: one of a linked game set to stand
/// alone first, on a machine of its own (`kept::alone`), None for one that
/// comes standing alone. The player's cabinet keeps it in its file
/// ([`power_on`]); the launcher's preview, a fresh cabinet each time, only
/// in memory (`preview`), so a linked racer's attract mode is the one a
/// player sees and never the network board's wait. `kept_in` says where
/// it is kept, for the log (None: nothing is said, for the preview, which
/// says only its one `preview` line, as a Model 2 game's).
fn new_cabinet(
    set: &str,
    chips: &dyn Fn() -> Result<rom::Roms, String>,
    jit: bool,
    kept_in: Option<&str>,
) -> Result<Option<Vec<u8>>, String> {
    let Some((script, frames)) = kept::alone(set) else { return Ok(None) };
    if let Some(kept_in) = kept_in {
        println!("new cabinet   setting {set} to stand alone in its test menu (once; {kept_in})");
    }
    let mut first = Machine::new(chips()?);
    first.set_jit(jit, true)?;
    controls::at_rest(&mut first.bus.inputs, &controls::of(set));
    first.work(&script, frames).map_err(|stop| format!("setting it to stand alone: {stop:?}"))?;
    Ok(Some(first.bus.kept(set)))
}

/// A set made ready to play, before there is a window: its chips loaded,
/// its machine powered on with what its cabinet kept, its settings and its
/// sound boards ([`prepare`]); [`Session::start`] plays it.
pub struct Prepared {
    args: Args,
    game: Game,
    controls: Vec<Control>,
    kept: menu::Kept,
    music: bool,
    mix: (f32, f32),
    sound: Option<model3::audio::Sound>,
    /// Link play on one screen: each other machine's sound boards, where
    /// the link audio setting gives it a share (`link::Audio::gains`).
    link_sound: Vec<Option<model3::audio::Sound>>,
    models: Option<Arc<Vec<u32>>>,
    layout: scene::Layout,
    saves: PathBuf,
    jit_list: Option<crate::jitlist::JitList>,
}

impl Prepared {
    /// `--vrr` and `--overlay`, for the player's window and device when the
    /// session is the player's only business (`remodel-play --model3`).
    pub fn vrr(&self) -> Option<bool> {
        self.args.vrr
    }

    pub fn overlay(&self) -> Option<crate::overlay::Mode> {
        self.args.overlay
    }

    /// The set.
    pub fn set(&self) -> &str {
        &self.args.names[0]
    }

    /// The machine's frames so far (a preview's: its attract frame).
    #[cfg(test)]
    pub fn frames(&self) -> u64 {
        self.game.machine.frames
    }
}

/// Make the set the command line `args` names ready to play (on this
/// thread: the chips are read and checked, a new cabinet of a linked game
/// runs its test menu once): an error says what is missing or wrong.
pub fn prepare(args: Args) -> Result<Prepared, String> {
    prepare_with(args, None)
}

/// The set's chips, read and checked (the program, data and model ROMs;
/// the sound boards' are read from `set` as they are made).
pub fn chips(args: &Args) -> Result<(rom::Set, rom::Roms), String> {
    let (name, parents) = args.names.split_first().expect("checked");
    let set = rom::Set::open(&args.rom, name, parents)?;
    let roms = rom::Roms::load(&set)?;
    Ok((set, roms))
}

/// [`prepare`], from the chips `roms` read already ([`chips`]: the
/// launcher's preview's, for the start that follows it, as a Model 2
/// game's start takes its preview's), else read here. (The set is opened
/// again: its zips' lists, for the sound boards' chips.)
pub fn prepare_with(mut args: Args, roms: Option<rom::Roms>) -> Result<Prepared, String> {
    // An older player's `model3/SET.kept` goes into the set's folder.
    args.kept = args.kept.take().map(|k| move_old_kept(&args.names[0], &k));
    let (set, roms) = match roms {
        Some(roms) => {
            let (name, parents) = args.names.split_first().expect("checked");
            (rom::Set::open(&args.rom, name, parents)?, roms)
        }
        None => self::chips(&args)?,
    };
    let (name, parents) = args.names.split_first().expect("checked");
    let layout = scene::Layout::of(&model3::scan::versions_in(&roms.program));
    let models = roms.models.clone();
    let chips = roms.clone();
    let mut machine = Machine::new(roms);
    // Translated on other threads, the interpreter going on meanwhile,
    // the blocks of the set's hot-block list ahead of the game.
    machine.set_jit(args.jit, true)?;
    let jit_list = machine.jit.is_some().then(|| {
        let l = crate::jitlist::JitList::open(name);
        machine.set_jit_list(l.list().clone());
        l
    });
    // The settings and the bindings, kept with the Model 2 player's.
    let music = rom::music(&set).ok().flatten().is_some();
    let kept = menu::Kept::load(name, parents.first().map(String::as_str), music, &args);
    let mix = (kept.values.sfx_db, kept.values.music_db);
    // `--record` and `--replay`: a replay starts from the recording's own
    // state and writes nothing of the cabinet's.
    let tape = {
        let ahead = kept.values.run_ahead > 0 && args.tape.is_some();
        let keys = ["preset", "exact", "run_ahead", "smooth", "aa", "render"];
        let said: Vec<String> = keys.iter().map(|k| format!("{k} {}", kept.values.get(k))).collect();
        taped::Running::open(args.tape.as_ref(), name, args.link.is_some(), ahead, said.join(" "))?
    };
    // Its saves and the still it was left at.
    let home = home_of(name, args.kept.as_deref(), args.home.as_deref());
    if tape.is_replay() {
        (args.kept, args.eeprom, args.load) = (None, None, tape.start_state());
    }
    let link_ask = args.link.take();
    let link_ask_none = link_ask.is_none();
    let net_play = matches!(link_ask, Some(LinkAsk::Net(_)));
    let mut link = LinkPart::default();
    match link_ask {
        None => {
            if let Some(file) = &args.kept {
                power_on(file, name, &|| rom::Roms::load(&set), args.jit, &mut machine)?;
            }
            if let Some(bytes) = args.eeprom.as_ref().and_then(|f| std::fs::read(f).ok()) {
                machine.bus.eeprom.load(&bytes);
            }
        }
        // Link play: the cabinets are the session's own, never the
        // player's single machine's (`linked::cabinets`).
        Some(ask) => {
            let play = linked::play_for(name).ok_or_else(|| format!("{name} has no link play"))?;
            let (nodes, mine): (usize, Vec<usize>) = match &ask {
                LinkAsk::Screen(n) => (*n, (0..*n).collect()),
                LinkAsk::Net(b) => (b.1.nodes(), vec![b.1.hosts[b.0.me].nodes[0] as usize]),
            };
            let most = linked::most(name);
            if !(2..=most).contains(&nodes) {
                return Err(format!("{name} links 2 to {most} cabinets here, not {nodes}"));
            }
            if !args.cheats.is_empty() {
                return Err("--cheats: not in link play (link play has none, as a Model 2 game's)".into());
            }
            if args.load.is_some() && net_play {
                return Err(crate::saves::NET_SAVES.into());
            }
            let dir = linked::link_dir(&home);
            // From the player's own cabinet the first time (its settings and
            // rankings), the role set for each.
            let own = args.kept.as_ref().and_then(|f| std::fs::read(f).ok());
            link.own = args.kept.clone();
            // Free play unless the setting says never (`link::FreePlay`): a
            // network session's cabinets each go by their own player's.
            link.free = kept.values.free_play.on(true);
            let chips_of = || Ok(chips.clone());
            let kepts = linked::cabinets(name, nodes, &mine, &dir, own.as_deref(), link.free, &chips_of, args.jit)?;
            machine.bus.remember(&kepts[0], name).map_err(|e| format!("the linked cabinet: {e}"))?;
            machine.bus.net = Some(model3::netboard::NetBoard::default().join());
            args.kept = Some(linked::node_file(&dir, mine[0]));
            args.eeprom = None;
            match ask {
                LinkAsk::Screen(n) => {
                    let mut others = Vec::new();
                    for (i, kept) in kepts.iter().enumerate().skip(1) {
                        others.push(linked::machine(chips.clone(), kept, name, args.jit, machine.jit_list())?);
                        link.kept.push(linked::node_file(&dir, i));
                        link.views.push(Arc::new(Shared::default()));
                    }
                    let mut hub = model2::link::LinkHub::for_game(n, 1, play);
                    linked::fit_hub(&mut hub);
                    let sounds = (1..n).map(|_| None).collect();
                    link.set = Some(crate::link::LinkSet::new(others, hub, sounds, dir.clone()));
                    println!(
                        "link play     {n} cabinets of {name} on one screen, one thread each; kept in {}",
                        dir.display()
                    );
                }
                LinkAsk::Net(b) => {
                    let (sess, params) = *b;
                    let mut np = crate::netplay::NetPlay::new(sess, &params, play);
                    linked::fit_hub(&mut np.link.hub);
                    println!("{}", np.start_line(name));
                    link.net = Some(np);
                }
            }
        }
    }
    let controls = controls::of(name);
    controls::at_rest(&mut machine.bus.inputs, &controls);
    // In link play each seat plays its own cabinet (`linked::seat_controls`).
    let controls = match &link.set {
        Some(l) => {
            let (all, to) = linked::seat_controls(&controls, l.n());
            link.seat_of = to;
            all
        }
        None => controls,
    };
    // A link session's saves are its own (`linked::saves_dir`), as a Model
    // 2 game's `SET-linkN/saves/`.
    let saves = match &link.set {
        Some(l) => linked::saves_dir(&home, l.n()),
        None => home.join("saves"),
    };
    move_old_quick_save(name, link.own.as_deref().or(args.kept.as_deref()), &home.join("saves"));
    let sound = match args.sound.then(|| boards(&set, mix)) {
        Some(Ok(board)) => {
            // (The launcher's preview says only its one `preview` line, as a
            // Model 2 game's: not the player's start-up lines.)
            if let Some(m) = board.music.as_ref().filter(|_| !args.preview) {
                println!("music         from the set's {} board", m.name());
            }
            Some(board)
        }
        Some(Err(e)) => {
            eprintln!("no sound: {e}");
            None
        }
        None => None,
    };
    // Link play on one screen: the other machines' sound boards as Model 2's
    // link play has them (`link::Audio`, the `link_audio` setting).
    let link_sound = match &link.set {
        Some(l) if sound.is_some() => {
            (1..l.n()).map(|i| link_board(&set, kept.values.link_audio, i, l.n(), mix)).collect()
        }
        _ => Vec::new(),
    };
    // `--cheats`: on from the start.
    let cheat_defs = romset::pokes::m3_cheats(name);
    if let Some(n) = args.cheats.iter().find(|n| !cheat_defs.iter().any(|p| &p.name == *n)) {
        let have: Vec<&str> = cheat_defs.iter().map(|p| p.name.as_str()).collect();
        return Err(format!(
            "--cheats: {name} has no cheat named {n} ({})",
            if have.is_empty() { "it has none".to_string() } else { format!("it has {}", have.join(", ")) }
        ));
    }
    machine.bus.holds = romset::pokes::holds(&cheat_defs, &args.cheats);
    if !args.preview {
        println!("game          {name} on the {:?} board; {} controls", machine.bus.board, controls.len());
    }
    let game = Game {
        machine,
        controls: controls.clone(),
        script: args.keys.clone(),
        eeprom: args.eeprom.clone(),
        kept: args.kept.clone(),
        set: name.clone(),
        home: home.clone(),
        saves: saves.clone(),
        quick_at: args.quick_at,
        reset_at: args.reset_at,
        load_first: args.load.clone(),
        fresh: args.load.is_none(),
        // (None for a network game, as on Model 2, nor for the launcher's
        // preview, which is never saved.)
        resume: !args.scripted() && !net_play && !args.preview,
        cheat_defs,
        scout: !args.preview && link_ask_none && model3::scout::wanted(),
        link,
        tape,
    };
    report::sources(set, parents.to_vec());
    Ok(Prepared { args, game, controls, kept, music, mix, sound, link_sound, models, layout, saves, jit_list })
}

impl Session {
    /// Play `p` in the player's window, on its GPU device (`host`): the
    /// sound opened and the board model's, the lister's and the sound
    /// boards' threads started, each waking the player through `wake`.
    pub fn start(p: Prepared, host: Host, wake: Waker) -> Result<Session, String> {
        let Prepared {
            args,
            mut game,
            controls,
            kept,
            music,
            mix,
            sound: board,
            link_sound,
            models,
            layout,
            saves,
            jit_list,
        } = p;
        // Link play: the other machines' views, and how many machines.
        let views = game.link.views.clone();
        let link_n = game.link.set.as_ref().map(crate::link::LinkSet::n);
        let linked = game.linked();
        // The sound: driven by the board model's thread, its stream kept
        // here, and a view of it for the menu, the overlay and the report.
        let mut sound = match board.map(|b| Sound::start(Boards::new(b, mix))) {
            Some(Ok(snd)) => Some(snd),
            Some(Err(e)) => {
                eprintln!("no sound: {e}");
                None
            }
            None => None,
        };
        let stream = sound.as_mut().and_then(Sound::take_stream);
        let sound_thread = sound.as_mut().and_then(Sound::take_thread);
        let heard = sound.as_ref().map(Sound::handle);
        // Link play on one screen: each other machine's sound as Model 2's
        // (`link::LinkSet`'s `sounds`, mixed by the link audio setting),
        // their streams kept here as the window's own machine's is.
        let mut link_streams = Vec::new();
        let mut link_threads = Vec::new();
        let net = game.link.net.is_some();
        if let Some(l) = &mut game.link.set {
            l.audio = kept.values.link_audio;
            for (slot, board) in l.sounds.iter_mut().zip(link_sound) {
                let (snd, stream, thread) = match board.and_then(|b| start_link_sound(b, mix)) {
                    Some((snd, stream, thread)) => (Some(snd), stream, thread),
                    None => (None, None, None),
                };
                *slot = snd;
                link_streams.push(stream);
                link_threads.extend(thread);
            }
            l.apply_audio(sound.as_ref());
            let on = l.sounds.iter().filter(|s| s.is_some()).count();
            println!(
                "link play     sound: {} ({} of {} machines' sound boards run)",
                l.audio.label(),
                on + usize::from(sound.is_some()),
                l.n()
            );
        }
        // (No time scrub for the launcher's preview, as a Model 2 one has none.)
        let history_secs = if args.preview { 0.0 } else { args.photo_history };
        let shared = Arc::new_cyclic(|me: &std::sync::Weak<Shared>| {
            let me = me.clone();
            // A scene the history has copied goes back to the board model,
            // as one the lister is done with does.
            let back = move |device, tiles| {
                if let Some(s) = me.upgrade() {
                    *s.spare.lock().unwrap() = Some(Scene {
                        frame: 0,
                        device: Some(device),
                        tiles,
                        sheets: None,
                        due: Instant::now(),
                        steady: Instant::now(),
                    });
                }
            };
            let history = (history_secs > 0.0)
                .then(|| Arc::new(model3::photo::History::new(history_secs, photo::HISTORY_BYTES, Box::new(back))));
            // Run-ahead from the first frame, as the setting has it (not in
            // link play, nor for the launcher's preview, as on Model 2).
            let run_ahead = AtomicU32::new(if linked || args.preview { 0 } else { kept.values.run_ahead });
            let run_ahead_dropped = AtomicBool::new(linked);
            Shared {
                held: Mutex::new(feel::Held::new(controls.len())),
                // (The machine's frame before its first here: a state's, as
                // the launcher's preview starts at its attract frame.)
                frames: AtomicU64::new(game.machine.frames),
                history,
                run_ahead,
                run_ahead_dropped,
                wide_hud: model3::hud_edges::wide_hud(&args.names[0]),
                ..Default::default()
            }
        });
        let mut threads = Vec::new();
        let (s, w, pace) = (shared.clone(), wake.clone(), (args.frames, args.seconds, args.fast, args.stats));
        let for_menu = heard.clone();
        threads.push(
            std::thread::Builder::new()
                .name("m3 board".into())
                .stack_size(16 << 20)
                .spawn(move || {
                    // A panic in the board model ends the game, not the player.
                    let shared = s.clone();
                    let run = std::panic::AssertUnwindSafe(|| emulate(game, s, w.clone(), sound, pace));
                    if let Err(p) = std::panic::catch_unwind(run) {
                        let why = format!("the board model failed: {}", gpu::panic_text(&*p));
                        eprintln!("model 3       {why}");
                        *shared.stopped.lock().unwrap_or_else(|e| e.into_inner()) = Some(Stopped::Game(why));
                    }
                    w(Wake::Done);
                })
                .map_err(|e| format!("board thread: {e}"))?,
        );
        let (s, w) = (shared.clone(), wake.clone());
        let for_photo = models.clone();
        let lister = std::thread::Builder::new().name("m3 lister".into()).spawn(move || {
            let shared = s.clone();
            let run = std::panic::AssertUnwindSafe(|| lister(s, w, models, layout));
            if let Err(p) = std::panic::catch_unwind(run) {
                let why = format!("the picture's lister failed: {}", gpu::panic_text(&*p));
                eprintln!("model 3       {why}");
                shared.stopped.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(Stopped::Game(why));
                shared.quit.store(true, Ordering::Relaxed);
                shared.ticked.notify_all();
            }
        });
        let lister = match lister {
            Ok(t) => t,
            Err(e) => {
                // The board model runs already: it is stopped and joined,
                // and the sound with it, before the session gives up.
                shared.quit.store(true, Ordering::Relaxed);
                drop(shared.ticks.lock().unwrap());
                shared.ticked.notify_all();
                threads.into_iter().for_each(|t| drop(t.join()));
                drop((for_menu, stream, link_streams));
                if let Some(t) = sound_thread {
                    let _ = t.join();
                }
                link_threads.into_iter().for_each(|t| drop(t.join()));
                return Err(format!("lister thread: {e}"));
            }
        };
        threads.push(lister);
        // Each other machine's pictures in link play: a lister of its own.
        for (i, view) in views.iter().enumerate() {
            let (s, w, models) = (view.clone(), wake.clone(), for_photo.clone());
            let t = std::thread::Builder::new()
                .name(format!("m3 lister {}", i + 2))
                .spawn(move || self::lister(s, w, models, layout));
            threads.extend(t.inspect_err(|e| eprintln!("model 3       a view's lister thread: {e}")).ok());
        }
        threads.extend(sound_thread);
        threads.extend(link_threads);
        let n = controls.len();
        let seat_n = link_n.unwrap_or_else(|| binds::players(&controls));
        let bound = Layout::of_set(&args.names[0], &controls);
        // (Its kind's profile goes under them once the player's devices
        // are lent: `lend_joy`.)
        let bindings =
            crate::settings::load_bindings_of(&kept.id, kept.parent.as_deref(), bound.controls, &Default::default());
        let mut kept = kept;
        let aa_aside = menu::aa_set_aside(&mut kept.settings, &args.names[0]);
        let vrr = args.vrr.unwrap_or(kept.settings.vrr);
        let overlay = crate::overlay::Setting {
            mode: args.overlay.unwrap_or(kept.settings.overlay.mode),
            corner: kept.settings.overlay.corner,
        };
        // The GPU's time a frame, where the device can: for the performance
        // overlay, which F7 can turn on, and the screen filter's too-slow
        // rule (nothing is timed until one of them asks).
        let timing = !args.preview;
        // Its late redraws are counted for a report whether or not they are logged.
        let perf_log = (!args.preview).then(|| {
            let id = romset::catalogue::model3(&args.names[0]).map_or("model3", |e| e.id);
            if let Some(file) = &args.perf_log {
                crate::perf::start(id, file.clone(), &kept.values);
            }
            crate::perf::PerfLog::new(id, crate::perf::Counts::default(), FPS, args.perf_log.is_some())
        });
        let refresh = crate::refresh_hz(&host.window).or(args.refresh);
        let (copy_offered, was_windowed) = (host.copy_offered, host.was_windowed);
        let surround_key = romset::scopes::GameKey::of_set(&args.names[0]);
        let gpu = Gpu::new(host, timing, refresh);
        let ff_protocol = romset::games::m3_force_feedback(&args.names[0]);
        shared.ff.set_lamps(ff_protocol.is_some_and(|p| p.in_lamp_byte()));
        shared.ff.set_words(romset::games::m3_feedback_words(&args.names[0]));
        let args_set = args.names[0].clone();
        let session = Session {
            jit_list,
            shared,
            binds: bound.binds(&bindings),
            layout: bound,
            bindings,
            controls,
            settings: kept.settings,
            id: kept.id,
            parent: kept.parent,
            values: kept.values,
            aspect_wide: kept.aspect_wide,
            menu: {
                let mut m = crate::menu::Menu::default();
                m.offers = menu::offers_for(&args.names[0], music, args.from_launcher);
                // Photo mode is the Model 2 player's (`photo`).
                m.offers.photo = true;
                m.offers.aa_aside = aa_aside > 0;
                m
            },
            pad_nav: Default::default(),
            gate: Default::default(),
            hub: Default::default(),
            pad: None,
            pad_taps: vec![0.0; n],
            view_tap: Default::default(),
            triggers: Default::default(),
            navs: Vec::new(),
            joy: crate::joy::Joy::lent(),
            lever_held: Default::default(),
            sound: for_menu,
            args,
            gpu: Some(gpu),
            pad_live: Default::default(),
            stream,
            link_streams,
            net,
            threads,
            by_key: vec![0.0; n],
            by_pad: vec![0.0; n],
            aims: Default::default(),
            mouse: None,
            by_analog: vec![Default::default(); n],
            steer_ab: false,
            gear: 0,
            frame: None,
            smoothed: 0,
            smoothing: Duration::ZERO,
            sheets: Vec::new(),
            started: Instant::now(),
            drawn: 0,
            presents: Default::default(),
            acquired: None,
            acquire_gaps: Default::default(),
            menu_since: None,
            menu_time: Duration::ZERO,
            vrr,
            follow: Default::default(),
            said: None,
            no_surface: false,
            perf: perf::Perf::new(overlay).logging(perf_log),
            saves,
            slot_cache: None,
            was_windowed,
            filter_watch: Default::default(),
            load_closes: false,
            quit_asked: false,
            photo: None,
            start_held: false,
            start_lifted: false,
            cue: None,
            forget_played: false,
            menu_sound: Default::default(),
            typed: None,
            counted: 0,
            lift: Default::default(),
            poster: None,
            library: Default::default(),
            presented: false,
            sample: false,
            models: for_photo,
            scene_layout: layout,
            photo_kept: Default::default(),
            check_keys: Default::default(),
            who: Default::default(),
            seating: seated::bare_seating(&args_set, seat_n),
            stick_log: None,
            seat_n,
            players: None,
            players_held: None,
            shoulders: Default::default(),
            lost: Default::default(),
            held_back: Default::default(),
            unattended: false,
            operator: None,
            operator_armed: None,
            ff_protocol,
            ff_stop: false,
            alone: !linked,
            ff_test: None,
            rumble_view: Default::default(),
            views: views.into_iter().map(View::of).collect(),
            surround_key,
            surround: Default::default(),
            copy_offered,
            surround_on: false,
            surround_copy: false,
        };
        // (The launcher draws its preview at its own redraws.)
        if session.args.preview {
            return Ok(session);
        }
        if let Some(g) = &session.gpu {
            g.window.request_redraw();
        }
        session.photo_next_script();
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A linked machine's picture, and its tag with it, stands in its own cell
    /// of the window, four to three, before its first picture too.
    #[test]
    fn a_linked_picture_stands_in_its_cell() {
        let (cells, _) = crate::link::cells(2, (1920, 1080), crate::link::Layout::Side);
        for c in &cells {
            let (x, y, w, h) = in_cell(c, None);
            assert!((w / h - 4.0 / 3.0).abs() < 0.01);
            assert!(x >= c.x as f32 && x + w <= (c.x + c.w) as f32 + 0.1);
            assert!(y > c.y as f32 && y + h <= (c.y + c.h) as f32 + 0.1);
        }
        assert!(in_cell(&cells[1], None).0 >= 960.0, "the second player's is on the right");
    }

    /// The gear lever: steps stop at the ends, a place's button puts it
    /// there, and letting go is neutral only with a real gate, as a Model 2
    /// game's shifter (`model2::input::GearLatch`).
    #[test]
    fn the_gear_lever_moves_as_a_model_2_games() {
        let (up, down) = (Does::Shift(true), Does::Shift(false));
        assert_eq!((lever_moved(4, up, true, false), lever_moved(0, down, true, false)), (4, 0));
        assert_eq!((lever_moved(1, up, true, false), lever_moved(1, up, false, false)), (2, 1), "as it is pressed");
        assert_eq!(lever_moved(3, Does::Gear(1), true, false), 1);
        assert_eq!(lever_moved(2, Does::Gear(0), true, false), 0, "neutral's button");
        assert_eq!(lever_moved(2, Does::Gear(2), false, false), 2, "stays put");
        assert_eq!(lever_moved(2, Does::Gear(2), false, true), 0, "a real gate: let go is neutral");
        assert_eq!(lever_moved(3, Does::Gear(2), false, true), 3, "not the place it is in");
    }

    /// A data folder for a test (in out/scratch: /tmp is RAM here) with a
    /// wheel's `devices.txt` and `controls/kind-driving.txt` as its set-up
    /// writes them; the player's devices read from it, the wheel connected
    /// with its wheel turned full left, its accelerator pressed and its
    /// second button held.
    fn wheel_set_up(name: &str) -> crate::joy::Joy {
        use crate::joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("m3-wheel-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("controls")).unwrap();
        let os = romset::bindings::joy::this_os();
        let devices = format!(
            "os = {os}\n[1209:0001]\nname = Test wheel\na0 = steer min=-1.000 max=1.000 centre=0.000 noise=0.0100\n\
             a2 = pedal rest=-1.000 full=1.000 noise=0.0100\na5 = pedal rest=-1.000 full=1.000 noise=0.0100\n"
        );
        std::fs::write(dir.join("devices.txt"), devices).unwrap();
        let kind = format!(
            "os = {os}\nsteer.axis = joy:1209:0001/a0\ngas.axis = joy:1209:0001/a2\nbrake.axis = joy:1209:0001/a5\n\
             view1 = joy:1209:0001/b289\nshiftup = joy:1209:0001/b290\ngear2 = joy:1209:0001/b291\n"
        );
        std::fs::write(dir.join("controls/kind-driving.txt"), kind).unwrap();
        let mut joy = crate::joy::Joy::load(dir.clone());
        joy.no_write = true;
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (Element::axis, Element::button);
        let values = vec![(a(0), 0.0), (a(2), -1.0), (a(5), -1.0), (b(289), 0.0), (b(290), 0.0), (b(291), 0.0)];
        let seen = Seen {
            id: 70,
            name: "Test wheel".into(),
            usb: Some((0x1209, 1)),
            place: None,
            auto: crate::joy::Class::Named,
            values,
            has: Vec::new(),
        };
        let now = Instant::now();
        joy.event(SrcEvent::Connected(seen), now);
        for (e, v) in [(a(0), -1.0), (a(2), 1.0), (b(289), 1.0)] {
            joy.event(SrcEvent::Value(70, e, v), now);
        }
        joy
    }

    /// A wheel set up once, for every driving game, drives a Model 3 racer
    /// as it drives a Model 2 one: the kind's profile is under the set's
    /// bindings, its elements are the set's inputs (the gear lever's
    /// shifter buttons too), and the wheel, pedals and button reach the
    /// controls the board reads, as `daytona` reads them.
    #[test]
    fn a_wheel_set_up_once_drives_a_model_3_racer_as_a_model_2_one() {
        use romset::bindings::RESERVED_KEYS;
        let joy = wheel_set_up("drive");
        let controls = controls::of("daytona2");
        let layout = Layout::of_set("daytona2", &controls);
        let profile = joy.profile(romset::Cabinet::Driving);
        let b = romset::Bindings::with_profile(layout.controls, profile, "", RESERVED_KEYS);
        let binds = layout.binds(&b);
        let joys: Vec<String> = binds
            .iter()
            .filter(|(i, _)| matches!(i, Input::Joy(..)))
            .map(|(i, d)| format!("{} {d:?}", if let Input::Joy(t, _) = i { t.to_string() } else { String::new() }))
            .collect();
        for want in [
            "joy:1209:0001/a0 Hold(\"wheel\", 1, 1.0)",
            "joy:1209:0001/a2 Hold(\"accelerator\", 1, 1.0)",
            "joy:1209:0001/a5 Hold(\"brake\", 1, 1.0)",
            "joy:1209:0001/b289 Hold(\"view1\", 1, 1.0)",
            "joy:1209:0001/b290 Shift(true)",
            "joy:1209:0001/b291 Gear(2)",
        ] {
            assert!(joys.contains(&want.to_string()), "{want}: {joys:?}");
        }
        let mut read = PadsRead::new(controls.len());
        let (wheel, tuning) = (crate::joy::WheelTuning::default(), crate::controls::Tuning::default());
        read.joy(&binds, &controls, &joy, wheel, tuning);
        let at = |n: &str| controls.iter().position(|c| c.name == n && c.player == 1).unwrap();
        assert_eq!(read.analog[at("wheel")], feel::Analog { v: -1.0, from: feel::From::Device });
        assert_eq!(read.analog[at("accelerator")], feel::Analog { v: 1.0, from: feel::From::Device });
        assert_eq!(read.analog[at("brake")].v, 0.0, "at rest");
        assert_eq!(read.level[at("view1")], 1.0);
        // Model 2's `daytona` reads the same wheel from the same files the same.
        let m2 = romset::games::find("daytona").unwrap();
        let mb = romset::Bindings::with_profile(&m2.controls, profile, "", RESERVED_KEYS);
        let both = [&mb, &b].map(|b| crate::sticklog::Devices::of(Some(&joy), b, wheel, tuning));
        assert_eq!(both[0], both[1]);
        assert_eq!((both[0].steer, both[0].gas, both[0].buttons), (Some(-1.0), Some(1.0), Some(1)));
        // A stick turned further steers instead, as on Model 2.
        let mut read = PadsRead::new(controls.len());
        read.analog[at("wheel")] = feel::Analog { v: 0.5, from: feel::From::Stick };
        read.joy(&binds, &controls, &joy, wheel, tuning);
        assert_eq!(read.analog[at("wheel")].from, feel::From::Device, "the wheel is turned further");
    }

    /// `eca`'s shifter: the same profile's shift button stays a button the
    /// game reads as pressed (GEAR LEVER UP/DOWN), and its gear buttons put
    /// the lever's place on the switches GEAR LEVER 4-SPEED reads,
    /// `daytona2`'s; its keys and pad have no gear buttons of their own.
    #[test]
    fn ecas_h_gate_takes_a_wheels_gears_and_keeps_its_shift_buttons() {
        use romset::bindings::RESERVED_KEYS;
        let joy = wheel_set_up("eca");
        for set in ["eca", "ecap"] {
            let controls = controls::of(set);
            let layout = Layout::of_set(set, &controls);
            let b = romset::Bindings::with_profile(
                layout.controls,
                joy.profile(romset::Cabinet::Driving),
                "",
                RESERVED_KEYS,
            );
            let binds = layout.binds(&b);
            let joy_does = |e: &str| {
                binds.iter().find_map(|(i, d)| match i {
                    Input::Joy(t, _) if t.to_string() == format!("joy:1209:0001/{e}") => Some(*d),
                    _ => None,
                })
            };
            assert_eq!(joy_does("b290"), Some(Does::Hold("shiftup", 1, 1.0)), "{set}");
            assert_eq!(joy_does("b291"), Some(Does::Gear(2)), "{set}");
            let lever: Vec<_> = binds.iter().filter(|(_, d)| matches!(d, Does::Shift(_) | Does::Gear(_))).collect();
            assert!(lever.iter().all(|(i, _)| matches!(i, Input::Joy(..))), "{set}: no key or pad on the lever");
            let at = |n: &str| controls.iter().position(|c| c.name == n && c.player == 1).unwrap();
            let mut inputs = model3::inputs::Inputs::default();
            model3::controls::at_rest(&mut inputs, &controls);
            model3::controls::set(&mut inputs, &controls[at("gear2")], 1.0);
            assert_eq!(inputs.first, 0x60, "{set}: the 2nd place");
        }
    }

    /// A copy of the picture (the still the launcher shows and a start's cover
    /// grows from, a save's thumbnail) fills its own size, as large as fits:
    /// the window's frame, which places the picture in the window's pixels,
    /// is the window's alone. (It once put scud's still in its lower right,
    /// cut off, with a built-in frame on.)
    #[test]
    fn a_copy_of_the_picture_is_not_placed_by_the_windows_frame() {
        let framed = Some((690.0, 214.0, 1012.0, 759.0));
        assert_eq!(place_in(framed, true, (1816, 1146), 496, 0), (690.0, 214.0, 1012.0, 759.0));
        assert_eq!(place_in(framed, false, (640, 480), 496, 0), (0.0, 0.0, 640.0, 480.0));
        assert_eq!(place_in(None, false, (640, 480), 496, 0), shown(640, 480, 496, 0));
    }

    /// A Model 3 set reads its pads as a Model 2 game does (`padhub`,
    /// `players::Players`): just you, a second pad's press is player 1's
    /// punch (it used to be player 2's), and a tap shorter than a frame is
    /// kept for the board model's read; with two players set, the pad of
    /// player 2 is player 2's, through its own gate.
    #[test]
    fn a_second_pad_plays_player_1_on_a_model_3_set_until_players_are_set() {
        use crate::pad::Event;
        use crate::padhub::PadHub;
        use crate::players::{presses, Ctx, PadKey, Players, Who};
        let controls = model3::controls::of("vf3a");
        let layout = Layout::of_set("vf3a", &controls);
        let binds = layout.binds(&romset::Bindings::defaults(layout.controls));
        let punch_of = |p: u8| controls.iter().position(|c| c.name == "punch" && c.player == p).unwrap();
        let (punch1, punch2) = (punch_of(1), punch_of(2));
        let button = binds
            .iter()
            .find_map(|&(i, d)| match (i, d) {
                (Input::Pad(b), Does::Hold("punch", 0, _)) => Some(b),
                _ => None,
            })
            .unwrap();
        let (mut hub, mut who) = (PadHub::<u8>::default(), Players::<u8>::default());
        let ctx = Ctx { kind: romset::Cabinet::StickAndButtons, players: 2, rigs: &[], claimed: &[], applies: true };
        for id in [1, 2] {
            let key = PadKey { name: format!("{id}"), uuid: format!("{id}"), serial: None, place: None };
            who.sight(id, key, String::new(), false);
        }
        let read = |hub: &PadHub<u8>, who: &Players<u8>| {
            let mut r = PadsRead::new(controls.len());
            r.players(&binds, &controls, (who, &ctx), hub, &|_, _| 0.0, &|_, _| 0.0);
            r
        };
        hub.event(1, Event::Pressed(Button::Mode), None);
        hub.event(2, Event::Pressed(button), None);
        hub.tap(2, button);
        let r = read(&hub, &who);
        assert_eq!((r.level[punch1], r.level[punch2]), (1.0, 0.0), "pad 2 punches for player 1");
        hub.event(2, Event::Released(button), None);
        let r = read(&hub, &who);
        assert_eq!((r.level[punch1], r.tapped[punch1]), (0.0, 1.0), "let go before the read: a tap");
        hub.end_read();
        assert_eq!(read(&hub, &who).tapped[punch1], 0.0);
        // Pad 1 is player 1, pad 2 player 2: each punches for their own.
        let now = std::time::Instant::now();
        who.start_setting();
        assert_eq!(who.join(Who::Pad(1), presses::SHOULDERS, &ctx, now), Some(0));
        assert_eq!(who.join(Who::Pad(2), presses::SHOULDERS, &ctx, now + Duration::from_secs(1)), Some(1));
        who.end_setting();
        assert!(who.is_set(&ctx));
        hub.event(2, Event::Pressed(button), None);
        let r = read(&hub, &who);
        assert_eq!((r.level[punch1], r.level[punch2]), (0.0, 1.0), "pad 2 is player 2's");
        hub.event(1, Event::Pressed(button), None);
        let r = read(&hub, &who);
        assert_eq!((r.level[punch1], r.level[punch2]), (1.0, 1.0), "both pads hold it");
    }

    fn frame_of(frame: u64, items: usize, still: bool) -> Frame {
        let list = draw::List {
            width: 496,
            more: 0,
            height: 384,
            items: Vec::with_capacity(items),
            spots: vec![[0.0; 7]; items],
            backdrops: Vec::new(),
        };
        Frame {
            frame,
            list,
            layers: [vec![frame as u8], Vec::new()],
            sheets: None,
            still,
            between: None,
            steady: Instant::now(),
            hud: Default::default(),
        }
    }

    /// The 2D layers alone are shown over the 3D picture before (the board
    /// keeps showing the last one the game asked for), the picture shown
    /// or one dropped on the way; with none before, over nothing.
    #[test]
    fn the_2d_layers_alone_keep_the_picture_before() {
        let shown = frame_of(10, 3, false).after(Some(frame_of(4, 1, false)));
        assert_eq!((shown.frame, shown.list.spots.len()), (10, 3));
        let still = frame_of(20, 0, true).after(Some(shown));
        assert_eq!((still.frame, still.list.spots.len(), still.layers[0][0], still.still), (10, 3, 20, false));
        let alone = frame_of(30, 0, true).after(None);
        assert!(alone.still && alone.list.spots.is_empty());
        // Dropped from the queue: the next one, the layers alone, has its
        // picture.
        let mut q = Pictures::default();
        q.push(frame_of(40, 2, false), false);
        q.push(frame_of(41, 0, true), false);
        let f = q.take(None).unwrap();
        assert_eq!((f.frame, f.list.spots.len(), f.layers[0][0], f.still), (40, 2, 41, false));
    }

    /// After a load (or a reset, or run-ahead changed) the 2D layers alone
    /// are over no picture: the one shown before is of the run before.
    #[test]
    fn after_a_load_the_2d_layers_alone_are_over_no_picture() {
        let shared = Arc::new(Shared::default());
        let send = |frame| {
            let due = Instant::now();
            *shared.scene.lock().unwrap() =
                Some(Scene { frame, device: None, tiles: Default::default(), sheets: None, due, steady: due });
            shared.scene_sent.notify_one();
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let wake: Waker = Arc::new(move |w| {
            let _ = tx.lock().unwrap().send(w);
        });
        let lister = {
            let shared = shared.clone();
            std::thread::spawn(move || lister(shared, wake, None, scene::Layout::EIGHT))
        };
        let next = || {
            while rx.recv_timeout(Duration::from_secs(5)).unwrap() != Wake::Frame(true) {}
            shared.frame.lock().unwrap().take(None)
        };
        send(1);
        assert!(next().is_some_and(|f| f.still));
        shared.loads.fetch_add(1, Ordering::Relaxed);
        send(2);
        let f = next().unwrap();
        assert_eq!((f.frame, f.still), (2, false));
        send(3);
        assert!(next().is_some_and(|f| f.still));
        // The hang watchdog sees the lister while it runs, and idle once
        // it has ended (a closed session's never reports a hang).
        let n = watch::snap_of(&watch::LISTER);
        assert!(["waiting for a scene", "listing a scene"].contains(&n.stage), "{n:?}");
        shared.quit.store(true, Ordering::Relaxed);
        lister.join().unwrap();
        let n = watch::snap_of(&watch::LISTER);
        assert!(!n.counts && n.stage == "thread ended", "{n:?}");
    }

    #[test]
    fn the_display_s_refreshes_pace_the_board_and_a_silent_window_leaves_it_to_its_clock() {
        let shared = Shared::default();
        let mut follow = Follow::default();
        let t0 = Instant::now() - Duration::from_secs(2);
        let at = |r: f64| t0 + Duration::from_secs_f64(r / 59.95);
        // The clock started long ago: a frame on it would be due at once.
        let clock = (t0, 0);
        shared.per_refresh.store(1f64.to_bits(), Ordering::Relaxed);
        // The first count makes nothing due; each refresh after it, a frame.
        follow.tick(&shared, at(0.0), 59.95, 1.0);
        assert_eq!(shared.ticks.lock().unwrap().owed, 0);
        follow.tick(&shared, at(1.0), 59.95, 1.0);
        follow.tick(&shared, at(3.0), 59.95, 1.0);
        // Two refreshes late: both frames, and at most OWED_MOST waiting.
        assert_eq!(shared.ticks.lock().unwrap().owed, 3.min(OWED_MOST));
        // Due by the refresh the window last counted.
        assert_eq!(turn(&shared, clock), Some(Some(at(3.0))));
        assert_eq!(turn(&shared, clock), Some(Some(at(3.0))));
        // Nothing owed, and the window silent for over REFRESH_STALL: the clock.
        assert_eq!(turn(&shared, clock), Some(None));
        // A count after the gap makes nothing due (the clock kept the time).
        follow.tick(&shared, at(100.0), 59.95, 1.0);
        assert_eq!(shared.ticks.lock().unwrap().owed, 0);
        // Every other refresh at 120 Hz.
        let (mut f, s) = (Follow::default(), Shared::default());
        for r in 0..=120 {
            f.tick(&s, t0 + Duration::from_secs_f64(r as f64 / 119.88), 119.88, 0.5);
            let mut t = s.ticks.lock().unwrap();
            assert!(t.owed <= 1);
            t.owed = 0;
        }
        assert_eq!(f.refreshes, 120);
        // Not following: the clock, and the count starts afresh.
        follow.stop(&shared);
        shared.per_refresh.store(0, Ordering::Relaxed);
        assert_eq!(turn(&shared, clock), Some(None));
        assert!(follow.last.is_none() && shared.ticks.lock().unwrap().at.is_none());
    }

    #[test]
    fn a_picture_is_as_wide_as_its_window_from_4_to_3_to_32_to_9() {
        assert_eq!([4.0 / 3.0, 1.0, 16.0 / 9.0, 32.0 / 9.0, 9.0].map(more_for), [0, 0, 83, 413, 413]);
        // The board's picture, in windows wider and taller than it.
        assert_eq!(shown(1920, 1080, 496, 0), (240.0, 0.0, 1440.0, 1080.0));
        assert_eq!(shown(1000, 1000, 496, 0), (0.0, 125.0, 1000.0, 750.0));
        // 16 to 9 fills its window, and has bars over it in a 4 to 3 one.
        assert_eq!(shown(1920, 1080, 662, 83), (0.0, 0.0, 1920.0, 1080.0));
        let (left, top, w, h) = shown(1200, 900, 662, 83);
        assert!(left == 0.0 && w == 1200.0 && (top - 112.5).abs() < 1.0 && (h - 675.0).abs() < 2.0, "{top} {h}");
        assert!(parse_aspect("16:9").is_some_and(|a| (a - 16.0 / 9.0).abs() < 1e-6));
        assert_eq!(["1:1", "5:1", "wide"].map(parse_aspect), [None; 3]);
        assert!(parse_aspect("4:3").is_some() && parse_aspect("32:9").is_some());
    }

    /// The set's home: `--home`, else the kept file's folder when it is
    /// the set's own, so the launcher's (`data/model3/SET/SET.kept`) is
    /// `data/model3/SET`, where the settings are and where the launcher
    /// looks for its saves (else `SET/` beside the kept file); the files in
    /// it have the Model 2 player's names.
    #[test]
    fn a_set_keeps_its_saves_at_home_as_the_launcher_reads_them() {
        let kept = Path::new("data/model3/vf3a/vf3a.kept");
        assert_eq!(home_of("vf3a", Some(kept), None), Path::new("data/model3/vf3a"));
        assert_eq!(home_of("vf3a", Some(Path::new("data/model3/vf3a.kept")), None), Path::new("data/model3/vf3a"));
        assert_eq!(home_of("vf3a", None, None), Path::new("out/model3/vf3a"));
        assert_eq!(home_of("vf3a", Some(Path::new("vf3a.kept")), None), Path::new("out/model3/vf3a"));
        assert_eq!(home_of("vf3a", Some(kept), Some(Path::new("h"))), Path::new("h"));
        let saves = crate::saves::dir("model3/vf3a");
        for n in 0..crate::menu::SLOTS {
            assert_eq!(slot_in(&saves, n), crate::saves::slot_file("model3/vf3a", n));
        }
        assert_eq!(resume_in(&saves), crate::saves::resume_file("model3/vf3a"));
        let args =
            crate::args::model3_line(["vf3a", "--home", "h", "--load-state", "s.save"].map(String::from).to_vec())
                .unwrap();
        assert_eq!((args.home.as_deref(), args.load.as_deref()), (Some(Path::new("h")), Some(Path::new("s.save"))));
    }

    /// The quick save an older player kept beside the kept file moves to
    /// the saves folder once; one there already is never written over.
    /// A state saved with a cheat on is marked, and loading it holds that
    /// cheat again (labelled in the slots page); loading one saved with
    /// none turns every cheat off.
    #[test]
    fn a_load_holds_exactly_the_cheats_its_state_was_saved_with() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-cheats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program: Vec<u8> = (0..1u32 << 20).map(|i| (i * 7) as u8).collect();
        let defs = romset::pokes::m3_cheats("srally2");
        let mut g = Game {
            machine: Machine::new(model3::rom::Roms::program_only(program)),
            controls: Vec::new(),
            script: Vec::new(),
            eeprom: None,
            kept: None,
            set: "srally2".into(),
            home: dir.clone(),
            saves: dir.clone(),
            quick_at: (None, None),
            reset_at: None,
            load_first: None,
            fresh: false,
            resume: false,
            cheat_defs: defs.clone(),
            link: Default::default(),
            scout: false,
            tape: Default::default(),
        };
        let save = |g: &Game, file: &Path| {
            let id = model3::save::Identity::of(&g.set, &g.machine);
            let bytes = model3::save::encode(&id, &g.machine.save_state(), None, &g.machine.bus.cheat_names());
            std::fs::write(file, bytes).unwrap();
        };
        let (plain, marked) = (dir.join("slot1.save"), dir.join("slot2.save"));
        save(&g, &plain);
        g.machine.bus.holds = romset::pokes::holds(&defs, &["hold-clock".to_string()]);
        save(&g, &marked);
        // The slots page's card: the cheat's label.
        assert!(crate::saves::read_info(&plain).unwrap().cheats.is_empty());
        assert_eq!(crate::saves::read_info(&marked).unwrap().cheats, ["Time never runs out"]);
        assert_eq!(load_state(&mut g, &plain, None), Ok(false));
        assert!(g.machine.bus.holds.is_empty(), "an unmarked state turns the cheats off");
        assert_eq!(load_state(&mut g, &marked, None), Ok(true));
        assert_eq!(g.machine.bus.cheat_names(), ["hold-clock"]);
        assert_eq!(loaded_said("Loaded slot 2", true), "Loaded slot 2, cheats on");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A start from a save damaged past its header starts nothing: the
    /// place kept before, the save itself and the cabinet's file stay as
    /// they were, and the player is told.
    #[test]
    fn a_start_from_a_damaged_save_writes_nothing() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // (A loop at the start, so that frames run.)
        let mut program = vec![0u8; 1 << 20];
        program[0x100..0x104].copy_from_slice(&0x4800_0000u32.to_be_bytes());
        let machine = Machine::new(model3::rom::Roms::program_only(program));
        let id = model3::save::Identity::of("srally2", &machine);
        let whole = model3::save::encode(&id, &machine.save_state(), None, &[]);
        let (resume, kept) = (resume_in(&dir), dir.join("srally2.kept"));
        std::fs::write(&resume, &whole[..whole.len() / 2]).unwrap();
        std::fs::write(&kept, b"the cabinet's").unwrap();
        assert!(crate::saves::cannot_load_at(&resume).is_none(), "its header is good: it is tried");
        let g = Game {
            machine,
            controls: Vec::new(),
            script: Vec::new(),
            eeprom: None,
            kept: Some(kept.clone()),
            set: "srally2".into(),
            home: dir.clone(),
            saves: dir.clone(),
            quick_at: (None, None),
            reset_at: None,
            load_first: Some(resume.clone()),
            fresh: false,
            resume: true,
            cheat_defs: Vec::new(),
            link: Default::default(),
            scout: false,
            tape: Default::default(),
        };
        let shared = Arc::new(Shared::default());
        emulate(g, shared.clone(), Arc::new(|_| {}), None, (Some(2), None, true, false));
        let stopped = shared.stopped.lock().unwrap().clone().expect("it says why");
        assert!(matches!(stopped, Stopped::Place(_)), "{stopped:?}");
        assert_eq!(stopped.said(), "That save can't be read. The log has the details.");
        assert_eq!(std::fs::read(&resume).unwrap(), &whole[..whole.len() / 2], "the save stays as it was");
        assert!(!crate::saves::before_in(&dir).exists());
        assert_eq!(std::fs::read(&kept).unwrap(), b"the cabinet's");
        assert!(!shared.place_kept.load(Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A game left says its place is kept once it is, and a menu's load says
    /// whether it took: a damaged slot does not, and the game goes on.
    #[test]
    fn a_place_kept_and_a_slot_loaded_are_answered() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/m3-answers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let roms = || model3::rom::Roms::program_only(vec![0u8; 1 << 20]);
        let machine = Machine::new(roms());
        let id = model3::save::Identity::of("srally2", &machine);
        let whole = model3::save::encode(&id, &machine.save_state(), None, &[]);
        let run = |quick_at, frames| {
            let g = Game {
                machine: Machine::new(roms()),
                controls: Vec::new(),
                script: Vec::new(),
                eeprom: None,
                kept: None,
                set: "srally2".into(),
                home: dir.clone(),
                saves: dir.clone(),
                quick_at,
                reset_at: None,
                load_first: None,
                fresh: true,
                resume: true,
                cheat_defs: Vec::new(),
                link: Default::default(),
                scout: false,
                tape: Default::default(),
            };
            let shared = Arc::new(Shared::default());
            emulate(g, shared.clone(), Arc::new(|_| {}), None, (Some(frames), None, true, false));
            let said = shared.notes.lock().unwrap().iter().map(|n| n.1.clone()).collect::<Vec<_>>();
            let answer = *shared.load_answer.lock().unwrap();
            (shared.place_kept.load(Ordering::Relaxed), answer, said)
        };
        assert_eq!(run((None, None), 0), (true, None, vec![]));
        assert!(resume_in(&dir).is_file());
        let load = |bytes: Option<&[u8]>| {
            let file = slot_in(&dir, 0);
            let _ = std::fs::remove_file(&file);
            bytes.into_iter().for_each(|b| std::fs::write(&file, b).unwrap());
            let (_, answer, said) = run((None, Some(0)), 1);
            (answer, said)
        };
        assert_eq!(load(None), (Some(false), vec![crate::saves::empty_said(0).to_string()]));
        assert_eq!(load(Some(&whole[..whole.len() / 2])), (Some(false), vec![crate::saves::UNREADABLE.to_string()]));
        assert_eq!(load(Some(&whole)), (Some(true), vec![slot_said(0, false)]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_old_quick_save_moves_to_the_saves_folder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("m3-old-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.join("vf3a/vf3a.kept");
        let saves = home_of("vf3a", Some(&kept), None).join("saves");
        assert_eq!(saves, dir.join("vf3a/saves"));
        std::fs::write(dir.join("vf3a.save"), b"old").unwrap();
        move_old_quick_save("vf3a", Some(&kept), &saves);
        assert_eq!(std::fs::read(slot_in(&saves, 0)).unwrap(), b"old");
        assert!(!dir.join("vf3a.save").exists());
        std::fs::write(dir.join("vf3a.save"), b"older").unwrap();
        move_old_quick_save("vf3a", Some(&kept), &saves);
        assert_eq!(std::fs::read(slot_in(&saves, 0)).unwrap(), b"old", "never written over");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An older player's `model3/SET.kept` moves into the set's folder
    /// (`model3/SET/SET.kept`) the first time the set is played, so the
    /// cabinet's settings, records and clock go on; one there already is
    /// never written over, a kept file given elsewhere is left where it is,
    /// and one that can't be moved is used where it is.
    #[test]
    fn the_old_kept_file_moves_into_the_sets_folder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch")
            .join(format!("m3-old-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // `dir` as a data folder's `model3/`.
        assert_eq!(launch::kept_file(Path::new("d"), "vf3a"), Path::new("d/model3/vf3a/vf3a.kept"));
        let (old, new) = (dir.join("vf3a.kept"), dir.join("vf3a/vf3a.kept"));
        // None anywhere: a new cabinet, at the new place.
        assert_eq!(move_old_kept("vf3a", &new), new);
        assert!(!new.exists());
        std::fs::write(&old, b"cabinet").unwrap();
        assert_eq!(move_old_kept("vf3a", &new), new);
        assert_eq!(std::fs::read(&new).unwrap(), b"cabinet");
        assert!(!old.exists(), "moved, not copied");
        // Once: an old file seen again (another player) never replaces it.
        std::fs::write(&old, b"older").unwrap();
        assert_eq!(move_old_kept("vf3a", &new), new);
        assert_eq!(std::fs::read(&new).unwrap(), b"cabinet");
        assert_eq!(std::fs::read(&old).unwrap(), b"older", "left where it is");
        // A kept file named by hand, not in the set's folder: as given.
        assert_eq!(move_old_kept("vf3a", &old), old);
        // The set's folder can't be made (a file is in its way): the old one is used.
        std::fs::remove_dir_all(dir.join("vf3a")).unwrap();
        std::fs::write(dir.join("vf3a"), b"in the way").unwrap();
        assert_eq!(move_old_kept("vf3a", &new), old);
        assert_eq!(std::fs::read(&old).unwrap(), b"older");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
