//! Same-screen linked play (docs/play.md, "Link play"): two to four
//! machines of one game in one window, joined by a link hub
//! (`model2::link::LinkHub`) and stepped in lockstep, one controller each.
//!
//! Machine 0 is the session's own (`Session::machine`: its sound, saves,
//! catalogue and so on work as in single play); the others are kept here.
//! Each frame the machines run alongside each other, one thread each, kept
//! for the session (the frame is a barrier), then the hub carries their
//! link blocks across (`model2::link::LinkHub::exchange`); the hub's
//! frame-boundary exchange is the only thing the machines share, so the whole set stays deterministic
//! (the same inputs give the same states: `remodel link-run`'s combined
//! hash, which the player's `--frames` run prints too).
//!
//! What a game needs to be linked this way is its manifest's
//! `romset::LinkPlay`; this module knows nothing of any one game. The
//! machines are reached through [`Board`], so it holds no one machine's type.

use model2::link::LinkHub;
use model2::Machine;
use romset::link_port::LinkPort;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

/// A machine of a link session as the session runs it (`LinkSet` on one
/// screen, `netplay::NetPlay` over a network): its frames, its link board,
/// its settings, its state and its sound boards.
///
/// # Safety
///
/// Implementing it says a machine may be handed to another thread for one
/// frame and back ([`Lent`]), used by one thread at a time.
pub unsafe trait Board {
    /// The game's frames a second: what the link's pacing counts.
    const FPS: f64;
    /// Why a frame stopped (a CPU's fault).
    type Stop: Send;
    /// The machine's sound boards, as the player plays them.
    type Sound;
    /// A scripted input (`--input`).
    type Script;

    /// Frames run so far.
    fn frames(&self) -> u64;
    /// How many times a saved state has been loaded into the machine (the
    /// bezel surround starts its events afresh at a load).
    fn loads(&self) -> u64;
    /// Run until the frame count moves on.
    fn run_frame(&mut self) -> Result<(), Self::Stop>;
    /// The link board, as the hub reaches it.
    fn link_port(&mut self) -> &mut dyn LinkPort;
    /// The machine as the bezel surround reads it (the game's variables,
    /// lamps and the player's controls), for display only.
    fn signal_port(&self) -> &dyn romset::signal_port::SignalPort;
    /// Load a settings `image` where the game keeps them (`store`) and fit a
    /// link board that has joined a session.
    fn join_link(&mut self, store: romset::SettingsStore, image: &[u8]);
    /// The whole machine's state, and back.
    fn save_state(&mut self) -> Vec<u8>;
    fn load_state(&mut self, data: &[u8]) -> Result<(), String>;
    /// A hash of the machine's state (its part of the combined hash).
    fn state_hash(&mut self) -> u64;
    /// Hand the sound boards what the game sent them this frame (None: they
    /// don't run, and it is dropped).
    fn send_sound(&mut self, sound: Option<&mut Self::Sound>);
    /// The sound boards' state, and back (for this machine, just loaded).
    fn save_sound(sound: &Self::Sound) -> Vec<u8>;
    fn load_sound(&self, sound: &mut Self::Sound, saved: Vec<u8>) -> Result<(), String>;
    /// The sound boards' left and right gain.
    fn set_gain(sound: &Self::Sound, left: f32, right: f32);
    /// The sound boards' levels (dB: the sound board, the music board): the
    /// menu's Sound tab.
    fn set_mix(sound: &Self::Sound, sfx_db: f32, music_db: f32);
}

// SAFETY: `Machine` isn't `Send` only because the JIT's fast-page table holds raw
// pointers into memory the same machine owns, and the interpreter's decode
// cache holds `Rc`s no other machine sees. Nothing in a machine is tied to
// the thread that made it (its only thread-local, the JIT pool's inline
// compiler, is for jobs run where they were asked for and is made by the
// thread that runs them) and nothing is shared between machines but the
// compile pool's locked queue, so a machine used by one thread at a time,
// lent to its runner and given back each frame (`Runner`), is as safe as it
// is on the thread that made it.
unsafe impl Board for Machine {
    const FPS: f64 = model2::pacing::FPS;
    type Stop = i960::cpu::Stop;
    type Sound = crate::sound::Sound;
    type Script = model2::input::InputScript;

    fn frames(&self) -> u64 {
        self.frames
    }

    fn loads(&self) -> u64 {
        Machine::loads(self)
    }

    fn run_frame(&mut self) -> Result<(), Self::Stop> {
        let f0 = self.frames;
        while self.frames == f0 {
            self.run_slice(u64::MAX)?;
        }
        Ok(())
    }

    fn link_port(&mut self) -> &mut dyn LinkPort {
        &mut self.bus
    }

    fn signal_port(&self) -> &dyn romset::signal_port::SignalPort {
        &self.bus
    }

    fn join_link(&mut self, store: romset::SettingsStore, image: &[u8]) {
        self.bus.settings_load(store, image);
        let kind = self.bus.link.as_ref().map_or(romset::LinkBoard::Idle, |l| l.kind());
        self.bus.link = Some(model2::link::Link::new(kind).joined());
    }

    fn save_state(&mut self) -> Vec<u8> {
        Machine::save_state(self)
    }

    fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        Machine::load_state(self, data)
    }

    fn state_hash(&mut self) -> u64 {
        self.bus.geo.sync();
        self.bus.state_hash()
    }

    fn send_sound(&mut self, sound: Option<&mut Self::Sound>) {
        match sound {
            Some(snd) => snd.send(&mut self.bus),
            None => self.bus.uart_log.clear(),
        }
    }

    fn save_sound(sound: &Self::Sound) -> Vec<u8> {
        sound.save()
    }

    fn load_sound(&self, sound: &mut Self::Sound, saved: Vec<u8>) -> Result<(), String> {
        sound.load(saved, &self.bus)
    }

    fn set_gain(sound: &Self::Sound, left: f32, right: f32) {
        sound.set_gain(left, right)
    }

    fn set_mix(sound: &Self::Sound, sfx_db: f32, music_db: f32) {
        sound.set_mix(sfx_db, music_db)
    }
}

/// The games the player splits the screen for, and the most machines on
/// one screen (the layout's quadrants).
const SPLIT_GAMES: &[&str] = &[
    "srallyc", "daytona", "manxtt", "indy500", "motoraid", "waverunr", "von", "stcc", "skisuprg", "sgt24h", "overrev",
];
pub const MAX_ON_SCREEN: usize = 4;

/// The link data of `id` if it can be played linked on one screen (a Model 3
/// set's: `m3::linked`).
pub fn play_for(id: &str) -> Option<&'static romset::LinkPlay> {
    if romset::catalogue::model3(id).is_some() {
        return crate::m3::linked::play_for(id);
    }
    SPLIT_GAMES.contains(&romset::variants::title_of(id)).then(|| romset::games::link_play(id)).flatten()
}

/// Whether the title `id` (a title's set or one of its versions) can link: it
/// is one the player splits the screen for and has link data.
pub fn title_links(id: &str) -> bool {
    if romset::catalogue::model3(id).is_some() {
        return crate::m3::linked::play_for(id).is_some();
    }
    let title = romset::variants::title_of(id);
    SPLIT_GAMES.contains(&title) && romset::games::link_play(title).is_some()
}

/// The most machines the title `id` links over a network, if it links.
pub fn title_machines(id: &str) -> Option<usize> {
    if romset::catalogue::model3(id).is_some() {
        return crate::m3::linked::play_for(id).map(|_| crate::m3::linked::most(id));
    }
    let title = romset::variants::title_of(id);
    SPLIT_GAMES.contains(&title).then(|| romset::games::link_play(title)).flatten().map(|p| p.max_nodes)
}

/// The most machines of `play`'s game on one screen.
pub fn max_players(play: &romset::LinkPlay) -> usize {
    play.max_nodes.min(MAX_ON_SCREEN)
}

/// The most machines of the set `id` on one screen, if it links (a Model 3
/// set's as far as its cabinets can be set up, `m3::linked::most`).
pub fn on_screen(id: &str) -> Option<usize> {
    let play = play_for(id)?;
    Some(match romset::catalogue::model3(id) {
        Some(_) => max_players(play).min(crate::m3::linked::most(id)),
        None => max_players(play),
    })
}

/// Machine `i`'s settings image (`base`: the settings the session starts from, see
/// `romset::LinkPlay::base_with_free_play`) with its role and car number set, loaded into
/// the machine where the game keeps them.
pub fn load_settings<B: Board>(m: &mut B, play: &romset::LinkPlay, base: Option<&[u8]>, i: usize, nodes: usize) {
    let role = *play.roles.get(i).or(play.roles.last()).unwrap();
    let car = play.node_set(i, nodes, &[]);
    let image = play.settings.image(base, play.role_off, role, &car);
    m.join_link(play.settings.store, &image);
}

/// Whether a game starts on free play (the `free_play` setting, `--free-play`): the
/// game's own FREE PLAY coin setting (`romset::LinkPlay::free_play`), for the games
/// that have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FreePlay {
    /// On in link play, where nobody wants to feed coins to a screen each, off in a
    /// single game.
    #[default]
    Auto,
    On,
    Off,
}

impl FreePlay {
    pub const ALL: [FreePlay; 3] = [FreePlay::Auto, FreePlay::On, FreePlay::Off];

    pub fn name(self) -> &'static str {
        match self {
            FreePlay::Auto => "auto",
            FreePlay::On => "on",
            FreePlay::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FreePlay::Auto => "Only in linked games",
            FreePlay::On => "Always",
            FreePlay::Off => "Never",
        }
    }

    pub fn parse(s: &str) -> Option<FreePlay> {
        let t = s.trim().to_lowercase();
        match t.as_str() {
            "true" | "yes" => Some(FreePlay::On),
            "false" | "no" => Some(FreePlay::Off),
            _ => FreePlay::ALL.into_iter().find(|f| f.name() == t),
        }
    }

    /// Free play for a game of `linked` play (two or more machines) or a single game.
    pub fn on(self, linked: bool) -> bool {
        match self {
            FreePlay::Auto => linked,
            FreePlay::On => true,
            FreePlay::Off => false,
        }
    }
}

/// How the views are laid out in the window (the `link_layout` setting).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Two players: side by side or stacked, whichever gives each picture
    /// more room in this window (side by side on a 16:9 window, stacked on
    /// a tall one); three or four: quadrants.
    #[default]
    Auto,
    /// Two players side by side.
    Side,
    /// Two players one above the other.
    Stacked,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Auto, Layout::Side, Layout::Stacked];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Auto => "auto",
            Layout::Side => "side",
            Layout::Stacked => "stacked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Layout::Auto => "Auto",
            Layout::Side => "Side by side",
            Layout::Stacked => "Stacked",
        }
    }

    pub fn parse(s: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.name() == s.trim().to_lowercase())
    }
}

/// Which views of a linked game draw the texture pack (the `link_pack`
/// setting; only with the pack on): a bit for each view, the first view's
/// the lowest. Nothing a pack does reaches the machines, so any choice
/// leaves the link and its state hashes as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackViews(pub u8);

impl Default for PackViews {
    fn default() -> Self {
        PackViews::ALL
    }
}

impl PackViews {
    /// Every view (at most four are on one screen).
    pub const ALL: PackViews = PackViews(0b1111);

    /// Whether view `i` (0 is the first) draws the pack.
    pub fn has(self, i: usize) -> bool {
        i < 8 && self.0 >> i & 1 == 1
    }

    /// `all`, `none`, or the views' numbers from 1 joined by commas (`2`, `1,3`).
    pub fn name(self) -> String {
        match self.0 {
            0b1111 => "all".to_string(),
            0 => "none".to_string(),
            m => (0..8).filter(|i| m >> i & 1 == 1).map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(","),
        }
    }

    pub fn parse(s: &str) -> Option<PackViews> {
        match s.trim().to_lowercase().as_str() {
            "all" => Some(PackViews::ALL),
            "none" => Some(PackViews(0)),
            list => list
                .split(',')
                .try_fold(0u8, |m, v| {
                    let n: u8 = v.trim().parse().ok().filter(|n| (1..=4).contains(n))?;
                    Some(m | 1 << (n - 1))
                })
                .map(PackViews),
        }
    }

    /// The menu's choices for `n` views: every view, each view alone, and
    /// all but the first (for three or four).
    pub fn choices(n: usize) -> Vec<(PackViews, String)> {
        let mut v = vec![(PackViews::ALL, "Every view".to_string())];
        for i in 0..n.min(4) {
            v.push((PackViews(1 << i), format!("View {} only", i + 1)));
        }
        if n > 2 {
            v.push((PackViews(0b1110), "All but view 1".to_string()));
        }
        v
    }
}

/// What the machines' sound does (the `link_audio` setting).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Audio {
    /// Player 1's machine at full level, the others quiet behind it (their
    /// engines and announcers still there, so a pass is heard).
    #[default]
    P1,
    /// Every machine, equally loud.
    Mix,
    /// Every machine, spread from left to right in player order.
    Pan,
    /// Player 1's machine only: the others' sound boards don't run at all
    /// (the cheapest).
    P1Only,
}

impl Audio {
    pub const ALL: [Audio; 4] = [Audio::P1, Audio::Mix, Audio::Pan, Audio::P1Only];

    pub fn name(self) -> &'static str {
        match self {
            Audio::P1 => "p1",
            Audio::Mix => "mix",
            Audio::Pan => "pan",
            Audio::P1Only => "p1only",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Audio::P1 => "Player 1 loudest",
            Audio::Mix => "All equal",
            Audio::Pan => "Spread left to right",
            Audio::P1Only => "Player 1 only",
        }
    }

    pub fn parse(s: &str) -> Option<Audio> {
        Audio::ALL.into_iter().find(|a| a.name() == s.trim().to_lowercase())
    }

    /// The left and right gain of seat `seat` of `n`, or None if its sound
    /// board doesn't run.
    pub fn gains(self, seat: usize, n: usize) -> Option<(f32, f32)> {
        match self {
            Audio::P1Only => (seat == 0).then_some((1.0, 1.0)),
            Audio::P1 => Some(if seat == 0 { (1.0, 1.0) } else { (0.3, 0.3) }),
            Audio::Mix => {
                let g = 1.0 / (n as f32).sqrt();
                Some((g, g))
            }
            Audio::Pan => {
                // Equal power across the stereo field.
                let at = if n > 1 { seat as f32 / (n - 1) as f32 } else { 0.5 };
                let a = at * std::f32::consts::FRAC_PI_2;
                Some((a.cos() * 0.85, a.sin() * 0.85))
            }
        }
    }
}

/// A rectangle in the window, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Space left between the views and round the window's edge (pixels).
const GAP: u32 = 3;

/// Whether two machines' pictures stand one above the other in `win`.
pub fn stacked(win: (u32, u32), layout: Layout) -> bool {
    let (cells, _) = cells(2, win, layout);
    cells[0].x == cells[1].x
}

/// The window's `w` x `h` pixels divided for `n` machines: a cell for each,
/// and for three the fourth quadrant, empty.
pub fn cells(n: usize, win: (u32, u32), layout: Layout) -> (Vec<Cell>, Option<Cell>) {
    let (w, h) = win;
    let grid = |cols: u32, rows: u32| -> Vec<Cell> {
        let (cw, ch) = (w / cols, h / rows);
        (0..rows * cols)
            .map(|i| {
                let (c, r) = (i % cols, i / cols);
                Cell { x: c * cw + GAP / 2, y: r * ch + GAP / 2, w: cw.saturating_sub(GAP), h: ch.saturating_sub(GAP) }
            })
            .collect()
    };
    let one = |c: &Cell| {
        // The 4:3 picture's height in the cell.
        c.h.min(c.w * 3 / 4)
    };
    match n {
        0 | 1 => (vec![Cell { x: 0, y: 0, w, h }], None),
        2 => {
            let side = grid(2, 1);
            let stacked = grid(1, 2);
            let use_side = match layout {
                Layout::Side => true,
                Layout::Stacked => false,
                Layout::Auto => one(&side[0]) >= one(&stacked[0]),
            };
            (if use_side { side } else { stacked }, None)
        }
        _ => {
            let mut g = grid(2, 2);
            let empty = (n == 3).then(|| g.pop().unwrap());
            g.truncate(n.min(4));
            (g, empty)
        }
    }
}

/// The 4:3 picture's place in `cell`: its height in pixels, and its top-left
/// corner (centred).
pub fn fit(cell: Cell) -> (u32, (u32, u32)) {
    let vh = cell.h.min(cell.w * 3 / 4).max(1);
    let vw = vh * 4 / 3;
    (vh, (cell.x + (cell.w.saturating_sub(vw)) / 2, cell.y + (cell.h - vh.min(cell.h)) / 2))
}

/// The machines beyond the session's own and the hub that joins them. Player
/// N plays machine N (`cabinet::Cabinet::apply_machine`).
pub struct LinkSet<B: Board = Machine> {
    /// Seats 1 to n-1 (seat 0 is `Session::machine`).
    pub machines: Vec<B>,
    pub hub: LinkHub,
    /// Their sound boards (None where the audio mode leaves them out), and
    /// seat 0's mode and level.
    pub sounds: Vec<Option<B::Sound>>,
    pub audio: Audio,
    /// Where the set's own EEPROMs and saves are (never the player's own).
    pub dir: PathBuf,
    /// Per seat from 1, a scripted input (`--input`, `--input2`..).
    pub scripts: Vec<Option<B::Script>>,
    /// Host time the last frame's machines took running (the slowest of
    /// them, the barrier) and the exchange.
    pub last_step: std::time::Duration,
    pub step_total: std::time::Duration,
    pub steps: u64,
    /// The slowest of the machines' own time in the last frames, summed.
    pub busiest_total: std::time::Duration,
    /// The threads the other machines run on (`step`), made as they are
    /// wanted.
    runners: Vec<Runner<B>>,
}

impl<B: Board> LinkSet<B> {
    pub fn new(machines: Vec<B>, hub: LinkHub, sounds: Vec<Option<B::Sound>>, dir: PathBuf) -> Self {
        let n = machines.len() + 1;
        LinkSet {
            scripts: (0..n - 1).map(|_| None).collect(),
            machines,
            hub,
            sounds,
            audio: Audio::default(),
            dir,
            last_step: Default::default(),
            step_total: Default::default(),
            steps: 0,
            busiest_total: Default::default(),
            runners: Vec::new(),
        }
    }

    /// How many machines, the session's own included.
    pub fn n(&self) -> usize {
        self.machines.len() + 1
    }

    /// The audio mode `audio` (the `link_audio` setting changed): the
    /// levels it gives, and the sound boards it leaves out stopped. A mode
    /// that wants a board that isn't running gets it when the game next
    /// starts. `m0` is seat 0's sound.
    pub fn set_audio(&mut self, audio: Audio, m0: Option<&B::Sound>) {
        self.audio = audio;
        let n = self.n();
        for (i, slot) in self.sounds.iter_mut().enumerate() {
            if audio.gains(i + 1, n).is_none() {
                *slot = None;
            }
        }
        self.apply_audio(m0);
    }

    /// The sound slots whose boards don't run (bit i: `sounds[i]`), whose
    /// audio streams a player that keeps them apart closes (Model 3's).
    pub fn off(&self) -> u64 {
        self.sounds.iter().enumerate().filter(|(_, s)| s.is_none()).fold(0, |m, (i, _)| m | 1 << i)
    }

    /// Start the game over: sound boards made again for slots that had none, which
    /// the audio mode wants (`made`: (slot, sound)), as a new session's
    /// start makes every board the mode wants (Model 2's Start the game over in link
    /// play is one); each at its level. `m0` is seat 0's sound.
    pub fn put_back(&mut self, made: Vec<(usize, B::Sound)>, m0: Option<&B::Sound>) {
        for (i, snd) in made {
            if let Some(slot) = self.sounds.get_mut(i).filter(|s| s.is_none()) {
                *slot = Some(snd);
            }
        }
        self.apply_audio(m0);
    }

    /// Set every sound board's level for the audio mode.
    pub fn apply_audio(&self, m0: Option<&B::Sound>) {
        let n = self.n();
        if let (Some(snd), Some((l, r))) = (m0, self.audio.gains(0, n)) {
            B::set_gain(snd, l, r);
        }
        for (i, s) in self.sounds.iter().enumerate() {
            if let (Some(snd), Some((l, r))) = (s, self.audio.gains(i + 1, n)) {
                B::set_gain(snd, l, r);
            }
        }
    }

    /// The menu's sound levels changed: the other machines' sound boards
    /// take them as seat 0's does (each still at its link audio share).
    pub fn set_mix(&self, sfx_db: f32, music_db: f32) {
        for snd in self.sounds.iter().flatten() {
            B::set_mix(snd, sfx_db, music_db);
        }
    }

    /// Run one frame of every machine (`m0` is seat 0's) and carry the link
    /// blocks across: each machine on its own thread (the others on the
    /// set's [`Runner`]s), the frame a barrier.
    pub fn step(&mut self, m0: &mut B) -> Result<(), B::Stop>
    where
        B: 'static,
    {
        let t = std::time::Instant::now();
        let mut busiest = std::time::Duration::ZERO;
        while self.runners.len() < self.machines.len() {
            let n = self.runners.len() + 2;
            self.runners.push(Runner::new(n));
        }
        let lent: Vec<bool> = self.machines.iter_mut().zip(&self.runners).map(|(m, r)| r.lend(m)).collect();
        // Seat 0's frame here, unless a runner is gone. A panic waits for
        // the lent machines' frames to end before it goes on, as no machine
        // is to be touched or dropped while a runner has it.
        let t0 = std::time::Instant::now();
        let first = if lent.iter().all(|&l| l) {
            catch_unwind(AssertUnwindSafe(|| m0.run_frame().map(|_| t0.elapsed())))
        } else {
            Err(Box::new("a link machine's thread ended") as Box<dyn std::any::Any + Send>)
        };
        let others: Vec<_> = self.runners.iter().zip(&lent).filter(|(_, &l)| l).map(|(r, _)| r.back()).collect();
        let mut r = Ok(());
        for frame in std::iter::once(first).chain(others) {
            match frame {
                Ok(Ok(d)) => busiest = busiest.max(d),
                Ok(Err(e)) => r = r.and(Err(e)),
                Err(panic) => resume_unwind(panic),
            }
        }
        r?;
        let frame = m0.frames();
        let mut buses = ports(m0, &mut self.machines);
        for line in self.hub.exchange(frame, &mut buses) {
            println!("link          frame {frame}: {line}");
        }
        self.last_step = t.elapsed();
        self.step_total += self.last_step;
        self.busiest_total += busiest;
        self.steps += 1;
        Ok(())
    }

    /// The machines' sound link bytes to their sound boards (or dropped, for
    /// a machine whose board doesn't run).
    pub fn send_sound(&mut self) {
        for (m, s) in self.machines.iter_mut().zip(&mut self.sounds) {
            m.send_sound(s.as_mut());
        }
    }

    /// The whole set for a save: after the session's own machine's state,
    /// as its "live" tail. Seat 0's sound board state comes in as
    /// `sound0`.
    pub fn save(&mut self, m0: &mut B, sound0: Option<Vec<u8>>) -> Vec<u8> {
        let mut o = b"LINKSET1".to_vec();
        o.push(self.n() as u8);
        put(&mut o, &sound0.unwrap_or_default());
        for (m, s) in self.machines.iter_mut().zip(&self.sounds) {
            put(&mut o, &m.save_state());
            put(&mut o, &s.as_ref().map(B::save_sound).unwrap_or_default());
        }
        let hub = self.hub.save(&ports(m0, &mut self.machines));
        put(&mut o, &hub);
        o
    }

    /// Load what [`LinkSet::save`] wrote into the other machines and the
    /// hub (seat 0's machine is loaded already); returns seat 0's sound
    /// state.
    pub fn load(&mut self, m0: &mut B, data: &[u8]) -> Result<Vec<u8>, String> {
        let short = || "link save truncated".to_string();
        let rest = data.strip_prefix(b"LINKSET1").ok_or("not a link play save (a single machine's?)")?;
        let n = *rest.first().ok_or_else(short)? as usize;
        if n != self.n() {
            return Err(format!("the save is of {n} machines, this game has {}", self.n()));
        }
        let mut at = 1;
        let sound0 = take(rest, &mut at).ok_or_else(short)?.to_vec();
        for (m, s) in self.machines.iter_mut().zip(self.sounds.iter_mut()) {
            m.load_state(take(rest, &mut at).ok_or_else(short)?)?;
            let sound = take(rest, &mut at).ok_or_else(short)?;
            if let (Some(snd), false) = (s, sound.is_empty()) {
                m.load_sound(snd, sound.to_vec())?;
            }
        }
        let hub = take(rest, &mut at).ok_or_else(short)?;
        // (The save holds the hub's state; its geometry and the board's slot
        // order are the session's own, as `remodel link-run --load` sets them.)
        let mut loaded = LinkHub::load(hub, &mut ports(m0, &mut self.machines))?;
        loaded.set_up_as(&self.hub);
        self.hub = loaded;
        Ok(sound0)
    }

    /// FNV of every machine's state hash and the hub's state, the combined
    /// hash `remodel link-run` prints.
    pub fn combined_hash(&mut self, m0: &mut B) -> u64 {
        let fold = |mut h: u64, bytes: &[u8]| {
            for &b in bytes {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
            h
        };
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for m in std::iter::once(&mut *m0).chain(self.machines.iter_mut()) {
            h = fold(h, &m.state_hash().to_le_bytes());
        }
        fold(h, &self.hub.save(&ports(m0, &mut self.machines)))
    }
}

/// Every machine's link board, seat 0's (`m0`) first.
fn ports<'a, B: Board>(m0: &'a mut B, others: &'a mut [B]) -> Vec<&'a mut dyn LinkPort> {
    std::iter::once(m0.link_port()).chain(others.iter_mut().map(|m| m.link_port())).collect()
}

/// A machine lent to its [`Runner`] for one frame (see [`Board`]'s safety).
struct Lent<B>(*mut B);

// SAFETY: a `Board` may be used from another thread, one at a time; the
// lender waits for the frame (`Runner::back`) before it touches the machine
// again.
unsafe impl<B: Board> Send for Lent<B> {}

/// What a runner's frame came to: its time, the machine's stop, or the
/// panic it ended in.
type Ran<B> = std::thread::Result<Result<std::time::Duration, <B as Board>::Stop>>;

/// The thread a machine other than seat 0's runs its frames on, kept for
/// the session (the machine is lent to it and given back each frame). A
/// thread made afresh each frame, as these were before, was put on a hybrid
/// CPU's efficiency cores more often than not (likely as the scheduler
/// knows nothing yet of a new thread's load), so the other machines' frames
/// ran longer than seat 0's and the barrier waited for them (docs/play.md,
/// "What link play costs").
struct Runner<B: Board> {
    to: Sender<Lent<B>>,
    from: Receiver<Ran<B>>,
}

impl<B: Board + 'static> Runner<B> {
    /// Machine `n`'s (seat 0's is 1) thread, waiting for its first frame.
    fn new(n: usize) -> Self {
        let (to, frames) = channel::<Lent<B>>();
        let (done, from) = channel::<Ran<B>>();
        std::thread::Builder::new()
            .name(format!("link machine {n}"))
            .spawn(move || {
                // Until the set is dropped.
                while let Ok(lent) = frames.recv() {
                    let ran = catch_unwind(AssertUnwindSafe(|| {
                        // SAFETY: lent for this frame only (`Lent`).
                        let m = unsafe { &mut *lent.0 };
                        let t = std::time::Instant::now();
                        m.run_frame().map(|_| t.elapsed())
                    }));
                    if done.send(ran).is_err() {
                        break;
                    }
                }
            })
            .expect("link machine thread");
        Runner { to, from }
    }
}

impl<B: Board> Runner<B> {
    /// Run a frame of `m`, which is not to be touched until [`Runner::back`]
    /// if this says it was lent (false: the thread is gone).
    fn lend(&self, m: &mut B) -> bool {
        self.to.send(Lent(m)).is_ok()
    }

    /// The frame lent, when it has run.
    fn back(&self) -> Ran<B> {
        self.from.recv().unwrap_or_else(|_| Err(Box::new("a link machine's thread ended")))
    }
}

fn put(o: &mut Vec<u8>, b: &[u8]) {
    o.extend((b.len() as u64).to_le_bytes());
    o.extend(b);
}

fn take<'a>(d: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let n = u64::from_le_bytes(d.get(*at..*at + 8)?.try_into().ok()?) as usize;
    let s = d.get(*at + 8..*at + 8 + n)?;
    *at += 8 + n;
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_split_screen_game_has_link_data_for_two_to_four_machines() {
        for id in SPLIT_GAMES {
            let p = play_for(id).unwrap_or_else(|| panic!("{id}: no link data"));
            assert!((2..=MAX_ON_SCREEN).contains(&max_players(p)), "{id}");
        }
        assert!(play_for("vf2").is_none());
        // A variant links as its parent does where its record is the parent's, and not otherwise.
        for id in [
            "manxttc",
            "srallycb",
            "srallyp",
            "daytonat",
            "daytonata",
            "daytonas",
            "daytonase",
            "indy500d",
            "indy500to",
            "overrevb",
        ] {
            assert!(play_for(id).is_some(), "{id}");
        }
        // `dayton93`'s program has no link code.
        assert!(play_for("dayton93").is_none());
        assert!(play_for("topskatrj").is_none());
    }

    #[test]
    fn two_players_side_by_side_on_a_wide_window_and_stacked_on_a_tall_one() {
        let (c, empty) = cells(2, (1920, 1080), Layout::Auto);
        assert_eq!((c.len(), empty), (2, None));
        assert!(c[0].x + c[0].w <= c[1].x, "side by side: {c:?}");
        assert_eq!(fit(c[0]).0, (960 - GAP) * 3 / 4, "a 957x1077 cell holds a 957x717 picture");
        let (c, _) = cells(2, (1080, 1920), Layout::Auto);
        assert!(c[0].y + c[0].h <= c[1].y, "stacked on a tall window: {c:?}");
        // The setting overrides.
        let (c, _) = cells(2, (1920, 1080), Layout::Stacked);
        assert!(c[0].y + c[0].h <= c[1].y);
        assert_eq!(fit(c[0]).0, 540 - GAP);
    }

    #[test]
    fn three_and_four_players_take_quadrants_and_three_leave_one_empty() {
        let (c, empty) = cells(3, (1920, 1080), Layout::Auto);
        assert_eq!(c.len(), 3);
        let e = empty.expect("an empty fourth quadrant");
        assert!(e.x > c[0].x && e.y > c[0].y, "bottom right: {e:?}");
        let (c, empty) = cells(4, (1920, 1080), Layout::Auto);
        assert_eq!((c.len(), empty), (4, None));
        // No two cells overlap and all are inside the window.
        for (i, a) in c.iter().enumerate() {
            assert!(a.x + a.w <= 1920 && a.y + a.h <= 1080);
            for b in &c[i + 1..] {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y);
            }
        }
        assert_eq!(fit(c[0]).0, 540 - GAP, "a 957x537 quadrant holds a 4:3 picture 537 high");
    }

    #[test]
    fn a_picture_is_four_to_three_and_centred_in_its_cell() {
        let cell = Cell { x: 100, y: 50, w: 900, h: 300 };
        let (vh, (ox, oy)) = fit(cell);
        assert_eq!((vh, oy), (300, 50));
        assert_eq!(ox, 100 + (900 - 400) / 2);
    }

    /// A board whose sound is the levels and gains it was last given.
    struct Quiet;
    type Heard = std::cell::Cell<((f32, f32), (f32, f32))>;
    // SAFETY: never handed to another thread (the test steps nothing).
    unsafe impl Board for Quiet {
        const FPS: f64 = 60.0;
        type Stop = ();
        type Sound = Heard;
        type Script = ();
        fn frames(&self) -> u64 {
            0
        }
        fn loads(&self) -> u64 {
            0
        }
        fn signal_port(&self) -> &dyn romset::signal_port::SignalPort {
            unreachable!("no bezel surround reads this machine")
        }
        fn run_frame(&mut self) -> Result<(), ()> {
            Ok(())
        }
        fn link_port(&mut self) -> &mut dyn LinkPort {
            unreachable!("no frames run")
        }
        fn join_link(&mut self, _: romset::SettingsStore, _: &[u8]) {}
        fn save_state(&mut self) -> Vec<u8> {
            Vec::new()
        }
        fn load_state(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn state_hash(&mut self) -> u64 {
            0
        }
        fn send_sound(&mut self, _: Option<&mut Heard>) {}
        fn save_sound(_: &Heard) -> Vec<u8> {
            Vec::new()
        }
        fn load_sound(&self, _: &mut Heard, _: Vec<u8>) -> Result<(), String> {
            Ok(())
        }
        fn set_gain(sound: &Heard, left: f32, right: f32) {
            sound.set((sound.get().0, (left, right)));
        }
        fn set_mix(sound: &Heard, sfx_db: f32, music_db: f32) {
            sound.set(((sfx_db, music_db), sound.get().1));
        }
    }

    /// The menu's levels reach every machine's sound boards, not seat 0's
    /// alone, and Player 1 only stops the others' (both boards' link play).
    #[test]
    fn the_levels_reach_every_machine_and_p1_only_stops_the_others() {
        let play = play_for("daytona").unwrap();
        let sounds = (0..2).map(|_| Some(Heard::new(((0.0, 0.0), (1.0, 1.0))))).collect();
        let mut l = LinkSet::new(vec![Quiet, Quiet], LinkHub::for_game(3, 1, play), sounds, PathBuf::new());
        l.set_mix(-12.0, 4.0);
        assert!(l.sounds.iter().flatten().all(|s| s.get().0 == (-12.0, 4.0)));
        let m0 = Heard::new(((0.0, 0.0), (0.0, 0.0)));
        l.set_audio(Audio::P1, Some(&m0));
        assert_eq!(m0.get().1, (1.0, 1.0));
        assert!(l.sounds.iter().flatten().all(|s| s.get().1 .0 < 0.5));
        l.set_audio(Audio::P1Only, Some(&m0));
        assert!(l.sounds.iter().all(Option::is_none), "the others' boards stop");
        assert_eq!(l.off(), 0b11);
    }

    /// Start the game over after Player 1 only: a mode that wants the others' boards
    /// again (here Player 1 loudest) gets them back at the reset, as a new
    /// session's start makes them, each at the mode's level; a slot that
    /// has a board keeps it (Model 3's Start the game over, `m3::switches`).
    #[test]
    fn a_reset_puts_back_the_boards_the_mode_wants() {
        let play = play_for("daytona").unwrap();
        let fresh = || Heard::new(((0.0, 0.0), (1.0, 1.0)));
        let sounds = (0..2).map(|_| Some(fresh())).collect();
        let mut l = LinkSet::new(vec![Quiet, Quiet], LinkHub::for_game(3, 1, play), sounds, PathBuf::new());
        let m0 = fresh();
        l.set_audio(Audio::P1Only, Some(&m0));
        assert_eq!(l.off(), 0b11);
        l.set_audio(Audio::P1, Some(&m0));
        assert_eq!(l.off(), 0b11, "a mode that wants them does not start them mid-session");
        l.put_back(vec![(0, fresh()), (1, fresh())], Some(&m0));
        assert_eq!(l.off(), 0);
        assert!(l.sounds.iter().flatten().all(|s| s.get().1 == (0.3, 0.3)), "at Player 1 loudest's level");
        // A slot already running keeps its board.
        let kept = Heard::new(((5.0, 5.0), (0.0, 0.0)));
        l.sounds[0] = Some(kept);
        l.put_back(vec![(0, fresh())], Some(&m0));
        assert_eq!(l.sounds[0].as_ref().unwrap().get().0, (5.0, 5.0));
    }

    #[test]
    fn audio_modes_set_each_machines_level() {
        assert_eq!(Audio::P1.gains(0, 3), Some((1.0, 1.0)));
        assert!(Audio::P1.gains(1, 3).unwrap().0 < 0.5);
        assert_eq!(Audio::P1Only.gains(1, 2), None);
        let (l0, r0) = Audio::Pan.gains(0, 4).unwrap();
        let (l3, r3) = Audio::Pan.gains(3, 4).unwrap();
        assert!(l0 > r0 && r3 > l3, "spread from the left to the right");
        let (a, b) = (Audio::Mix.gains(0, 4).unwrap(), Audio::Mix.gains(3, 4).unwrap());
        assert_eq!(a, b);
        for x in Audio::ALL {
            assert_eq!(Audio::parse(x.name()), Some(x));
        }
        for x in Layout::ALL {
            assert_eq!(Layout::parse(x.name()), Some(x));
        }
    }

    /// A machine with a link board and nothing else (its state is empty).
    #[derive(Default)]
    struct Bare {
        flags: (bool, bool, u64),
    }

    impl LinkPort for Bare {
        fn link_flags(&self) -> (bool, bool, u64) {
            self.flags
        }
        fn set_link_flags(&mut self, started: bool, master: bool, start_frame: u64) {
            self.flags = (started, master, start_frame);
        }
        fn link_ram(&self) -> Option<&[u8]> {
            None
        }
        fn link_set_ready(&mut self, _: bool, _: u8, _: u8) {}
        fn link_rx_write_at(&mut self, _: usize, _: usize, _: usize, _: &[u8]) {}
    }

    // SAFETY: never handed to another thread (the test steps nothing).
    unsafe impl Board for Bare {
        const FPS: f64 = 60.0;
        type Stop = ();
        type Sound = ();
        type Script = ();
        fn frames(&self) -> u64 {
            0
        }
        fn loads(&self) -> u64 {
            0
        }
        fn signal_port(&self) -> &dyn romset::signal_port::SignalPort {
            unreachable!("no bezel surround reads this machine")
        }
        fn run_frame(&mut self) -> Result<(), ()> {
            Ok(())
        }
        fn link_port(&mut self) -> &mut dyn LinkPort {
            self
        }
        fn join_link(&mut self, _: romset::SettingsStore, _: &[u8]) {}
        fn save_state(&mut self) -> Vec<u8> {
            Vec::new()
        }
        fn load_state(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn state_hash(&mut self) -> u64 {
            0
        }
        fn send_sound(&mut self, _: Option<&mut ()>) {}
        fn save_sound(_: &()) -> Vec<u8> {
            Vec::new()
        }
        fn load_sound(&self, _: &mut (), _: Vec<u8>) -> Result<(), String> {
            Ok(())
        }
        fn set_gain(_: &(), _: f32, _: f32) {}
        fn set_mix(_: &(), _: f32, _: f32) {}
    }

    /// A load keeps the session's hub set-up, which the saved hub state
    /// leaves out: before, every game went on with `srallyc`'s link RAM
    /// geometry after a quick load (wrong for these, whose blocks are
    /// elsewhere or whose leaver's ghost differs).
    #[test]
    fn a_load_keeps_the_games_link_setup() {
        for id in ["sgt24h", "overrev", "von", "stcc", "skisuprg"] {
            let play = play_for(id).unwrap_or_else(|| panic!("{id} links"));
            let want = LinkHub::for_game(2, 1, play);
            let mut l = LinkSet::new(vec![Bare::default()], LinkHub::for_game(2, 1, play), vec![None], PathBuf::new());
            let mut m0 = Bare::default();
            let saved = l.save(&mut m0, None);
            l.load(&mut m0, &saved).unwrap();
            let h = &l.hub;
            assert_eq!((h.tx, h.rx, h.id_base, h.layout), (want.tx, want.rx, want.id_base, want.layout), "{id}");
            assert_eq!((h.ghost, &h.ghost_keep, h.ghost_sum), (want.ghost, &want.ghost_keep, want.ghost_sum), "{id}");
        }
    }

    /// A machine that counts its frames and notes the thread each ran on;
    /// it stops, or panics, at a frame if told to.
    #[derive(Default)]
    struct Counted {
        bare: Bare,
        frames: u64,
        threads: Vec<std::thread::ThreadId>,
        stop_at: Option<u64>,
        panic_at: Option<u64>,
    }

    // SAFETY: plain data, used by one thread at a time.
    unsafe impl Board for Counted {
        const FPS: f64 = 60.0;
        type Stop = u64;
        type Sound = ();
        type Script = ();
        fn frames(&self) -> u64 {
            self.frames
        }
        fn loads(&self) -> u64 {
            0
        }
        fn signal_port(&self) -> &dyn romset::signal_port::SignalPort {
            unreachable!("no bezel surround reads this machine")
        }
        fn run_frame(&mut self) -> Result<(), u64> {
            self.frames += 1;
            self.threads.push(std::thread::current().id());
            assert_ne!(self.panic_at, Some(self.frames), "the machine's own panic");
            match self.stop_at {
                Some(f) if f == self.frames => Err(f),
                _ => Ok(()),
            }
        }
        fn link_port(&mut self) -> &mut dyn LinkPort {
            &mut self.bare
        }
        fn join_link(&mut self, _: romset::SettingsStore, _: &[u8]) {}
        fn save_state(&mut self) -> Vec<u8> {
            Vec::new()
        }
        fn load_state(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn state_hash(&mut self) -> u64 {
            0
        }
        fn send_sound(&mut self, _: Option<&mut ()>) {}
        fn save_sound(_: &()) -> Vec<u8> {
            Vec::new()
        }
        fn load_sound(&self, _: &mut (), _: Vec<u8>) -> Result<(), String> {
            Ok(())
        }
        fn set_gain(_: &(), _: f32, _: f32) {}
        fn set_mix(_: &(), _: f32, _: f32) {}
    }

    /// The other machines run each frame on a thread of their own, the same
    /// one every frame (a thread made each frame ran on a hybrid CPU's
    /// efficiency cores more often than not); a stop comes back after
    /// every machine's frame, and so does a panic.
    #[test]
    fn each_other_machine_keeps_its_thread() {
        let others = vec![Counted::default(), Counted::default()];
        let mut l = LinkSet::new(others, LinkHub::new(3, 1), vec![None, None], PathBuf::new());
        let mut m0 = Counted::default();
        for _ in 0..5 {
            l.step(&mut m0).unwrap();
        }
        let here = std::thread::current().id();
        assert!(m0.threads.iter().all(|&t| t == here), "seat 0's machine on the caller's thread");
        let (a, b) = (&l.machines[0].threads, &l.machines[1].threads);
        assert_eq!((a.len(), b.len()), (5, 5));
        assert!(a.iter().all(|&t| t == a[0]) && b.iter().all(|&t| t == b[0]), "one thread each, kept");
        assert!(a[0] != b[0] && a[0] != here && b[0] != here);
        // A stop of another machine's, its frame run as every other's.
        l.machines[1].stop_at = Some(6);
        assert_eq!(l.step(&mut m0), Err(6));
        assert_eq!((m0.frames, l.machines[0].frames, l.machines[1].frames), (6, 6, 6));
        // A panic in another machine's frame reaches the caller once seat
        // 0's frame is done, and the set runs on after it.
        l.machines[0].panic_at = Some(7);
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.step(&mut m0)));
        assert!(panicked.is_err());
        assert_eq!((m0.frames, l.machines[1].frames), (7, 7));
        l.step(&mut m0).unwrap();
        assert_eq!((m0.frames, l.machines[0].frames, l.machines[1].frames), (8, 8, 8));
    }
}
