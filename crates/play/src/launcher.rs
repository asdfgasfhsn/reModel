//! The launcher: the player's start screen, drawn with egui over the
//! backdrop (`backdrop`), in the theme's look (`theme`).
//!
//! The games found in the ROM folder (never the ones missing) in two
//! views, remembered:
//!
//! * **Showcase** (`channels`): one game at a time, its live attract mode
//!   (`preview`, once it has been selected for `SETTLE`) in a screen with
//!   the games either side standing as posters;
//! * **Library** (`wall`): every game as a poster, filtered by kind
//!   (`library::Filter`).
//!
//! Both stand on the header of places (Showcase, Library, Together,
//! Settings) and a hint bar (the pad's buttons, or the keys when the
//! keyboard was used last), drawn with the UI kit (`kit`). Everything is
//! reachable from a pad (`focus`) and from the mouse. A game's **game page**
//! (`gamepage`) has Play, its versions, saves and controls, and the way into
//! its own settings (the menu's side panel, `menu`).
//!
//! Keyboard: arrows choose, Enter plays, S opens the game's page, C
//! continues, Q and E (or Page Up and Down) walk the places, [ and ] the
//! Library's filter; L and V open the page at Play together and the
//! versions, J joins a host found on the network, Tab opens Settings. Pad:
//! d-pad or stick, A, X, Y, LB RB, LT RT (View and Start do what L and Tab
//! do).
//!
//! Sizes are in design points at 1280x720, scaled to the window, so it
//! reads the same at 1080p, ultrawide and 4K.

mod channels;
mod coverpage;
mod covers;
mod covershelf;
mod gamepage;
mod page;
mod players;
mod sections;
mod together;
pub use sections::Section;
mod wall;
pub use channels::broken_file;
#[cfg(test)]
pub use coverpage::samples as cover_samples;
pub(crate) use covers::shrink as shrink_cover;
pub(crate) use covers::shrink;
#[cfg(test)]
pub use gamepage::samples as cover_tab_samples;
#[cfg(test)]
pub use players::sample_pad as players_sample_pad;
#[cfg(test)]
pub use players::samples as players_samples;
pub use players::{Goes as PlayersGoes, Outcome as PlayersOutcome, PlayersScreen, PlayersView};

use crate::library::{self, Continue, Filter, Place, Start, ViewMode};
use crate::menusound::Cue;
use crate::saves::{self, SlotInfo};
use crate::theme;
use egui::{pos2, vec2, Color32, Rect, Vec2};
#[cfg(test)]
use egui::{FontFamily, FontId, Pos2};
use romset::catalogue::Entry;
use romset::BoardFamily;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant, SystemTime};

/// How long a closed lobby of our own may still be heard.
const HOSTED_LINGERS: Duration = Duration::from_secs(150);

/// How long a game stays selected before its preview starts.
pub const SETTLE: Duration = Duration::from_millis(500);
/// The preview's fade in and out.
pub const FADE_IN: Duration = Duration::from_millis(450);

/// What the player asked for, from any device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Up,
    Down,
    Accept,
    /// The pad's Start (the menu button).
    Start,
    Back,
    Settings,
    /// LB (and Q, Page Up): the menu's previous tab; the launcher's place.
    PrevGroup,
    /// RB (and E, Page Down).
    NextGroup,
    /// X: the selected game's save slots.
    Saves,
    /// Y: the quick resume.
    Continue,
    /// LT and RT (and [ and ]): the Library's previous and next filter.
    PrevFilter,
    NextFilter,
    /// The pad's View (Select) button: Link play on the launcher's page,
    /// Back everywhere else ([`Nav::view_as_back`]).
    View,
}

impl Nav {
    /// View is Back in the panels and menus.
    pub fn view_as_back(navs: &[Nav]) -> Vec<Nav> {
        navs.iter().map(|&n| if n == Nav::View { Nav::Back } else { n }).collect()
    }
}

pub enum Action {
    /// Start `set`, from power-on or a saved state.
    Play {
        set: String,
        from: Start,
    },
    /// Start `set` as link play: this many machines on one screen.
    PlayLink {
        set: String,
        players: usize,
    },
    /// Open the Players screen for `set`: one cabinet, or (`link`) this many machines on
    /// this screen, whose Start plays.
    Players {
        set: String,
        link: Option<usize>,
        /// Play together: with nobody set it opens setting.
        asks: bool,
    },
    /// Host a network link session of `set` (the player makes the lobby's socket).
    NetHost {
        set: String,
    },
    /// Join the host at `addr` (a game found on the network, from the launcher's banner).
    NetJoinAt {
        set: String,
        addr: String,
    },
    /// Join one.
    NetJoin {
        set: String,
    },
    /// A network session is agreed: start `set` as one cabinet of it.
    PlayNet {
        set: String,
        session: Box<linknet::Session>,
        params: Box<linknet::Params>,
    },
    /// The player chose a version of a title (its card shows `set`): remember it.
    Version {
        title: String,
        set: String,
    },
    /// Open the menu over the launcher (its settings).
    Settings,
    /// Ask "Quit reModel?" (Esc or B on the first page).
    AskQuit,
    /// Open it on one of the selected game's pages (the game page's
    /// Game settings rows); going back closes it.
    GameSettings,
    /// The same, on its Controls.
    GameControls,
    /// Close it (Esc, Start).
    CloseSettings,
    /// The player's name for network link play was edited.
    SetPlayerName(String),
    Quit,
}

/// Where everything goes, in points. The 1280x720 design scaled by `u` to
/// fit, its content centred and no wider than a 3440x1440 screen takes.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// Points per design point.
    pub u: f32,
    pub screen: Rect,
}

pub fn layout(screen: Rect) -> Layout {
    let u = (screen.width() / 1280.0).min(screen.height() / 720.0).max(theme::MIN_SCALE);
    Layout { u, screen }
}

impl Layout {
    /// The preview's size where it is not a channel's or the game page's:
    /// the screen's shape at 0.6 of its size.
    pub fn hero(&self) -> Rect {
        Rect::from_center_size(self.screen.center(), self.screen.size() * 0.6)
    }

    /// Where the backdrop's horizon is, as a fraction of the screen's
    /// height (the floor the screen stands on: `horizon`), and how bright.
    pub const BACKDROP: (f32, f32) = (0.72, 1.0);
}

/// What the launcher shows of the selected game besides what it keeps.
pub struct View<'a> {
    /// The live preview, once it has a frame.
    pub preview: Option<PreviewView>,
    /// Making its preview state: how far (0..1).
    pub progress: Option<f32>,
    /// Why it can't be previewed.
    pub no_preview: Option<&'a str>,
    /// The chosen game's window while its preview is on the way.
    pub window: Option<crate::kit::front::Window>,
    /// The quick resume: the last game played and its latest state.
    pub cont: Option<Continue>,
    /// The menu is open over the launcher (Settings).
    pub menu_open: bool,
    /// The menu is waiting for a key or button to bind (Esc is the
    /// binding's, not the way out).
    pub capturing: bool,
    /// The menu up reads Esc and Start itself (the settings screen).
    pub menu_owns_keys: bool,
    /// Left alone: the preview holds still and silent until a press.
    pub resting: bool,
    /// Who plays the selected game, for its page's Players row.
    pub players: crate::players::Summary,
}

/// The preview as a texture, and where the game's picture is in it.
#[derive(Clone, Copy, Debug)]
pub struct PreviewView {
    /// The game it is of.
    pub set: &'static str,
    pub texture: egui::TextureId,
    /// Opacity (fading in or out).
    pub alpha: f32,
    /// The picture in the texture, as fractions (x, y, width, height): a
    /// 4:3 picture is narrower than the texture, the bezel beside it.
    pub picture: [f32; 4],
    /// The small copy of the picture that its light comes from (`glow`).
    pub light: Option<egui::TextureId>,
}

/// What an experimental set (not ready for release: `Entry::ready`) is
/// marked with: a word of its facts, on the Library's line, the Showcase
/// and its page (the board's name is one of them too). Words, not a badge
/// on its poster: the launcher's own facts line says it for either board.
pub const EXPERIMENTAL: &str = "Experimental";
/// The About tab's line for one.
pub const EXPERIMENTAL_ABOUT: &str = "Experimental: it is not ready for release yet, and is listed because \
     Show experimental games is on.";

/// A save slot's entry in the Saves panel.
struct SaveItem {
    from: Start,
    name: String,
    info: Option<SlotInfo>,
    thumb: Option<egui::TextureHandle>,
}

/// A click (or a pad press) on the launcher's page, applied after it is
/// drawn.
#[derive(Clone, Copy)]
pub(crate) enum Click {
    Continue,
    /// The player's settings (the menu's pause page).
    Settings,
    /// Ask to quit.
    Quit,
    /// Open the selected game's page at a level (the S, L and V keys, the
    /// pad's X and View).
    OpenAt(page::Level),
    /// The banner's game hosted on the network: its page at Play together.
    LanJoin,
    /// A row of Together: its list and place in it.
    TogetherRow((usize, usize)),
    /// The wheel over a row of Together: the band, and the notches.
    TogetherScroll(usize, i32),
    /// A on Together's focus.
    TogetherChoose((usize, usize)),
    /// On the page: back a level, or to the games.
    PageBack,
    /// Go down to a level of the page.
    Enter(page::Level),
    /// Start the chosen version.
    Play,
    /// A version chosen in the page's list.
    SetVersion(Entry),
    /// Open the Players screen for the chosen version (one cabinet), as it is.
    Players,
    /// The same from Play together, which asks who plays.
    PlayTogether,
    /// Open it for this many machines on this screen: Start plays.
    Together(usize),
    NetHost,
    NetJoin,
    /// Join the host the banner names.
    NetJoinHosted,
    /// [`Click::Play`] and opening the page for the card that was
    /// selected when the button was pressed: a direction in the same frame
    /// moves on before the click is done.
    PlayCard(Entry),
    OpenCard(Entry),
    /// The panel's Continue row.
    Resume,
    /// A plate of the header.
    Place(Section),
    /// Start from a save slot.
    Load(Start),
    /// Open the menu on a page of the game's settings.
    GameSettings,
    /// The same, on its Controls.
    GameControls,
}

/// The cover for a game's settings sheet where the launcher holds none.
struct SheetCover {
    card: &'static str,
    /// Still being read.
    coming: Option<std::sync::mpsc::Receiver<Option<egui::ColorImage>>>,
    texture: Option<egui::TextureHandle>,
}

/// The new controller's note, by its id.
const NEWCOMER: &str = "new-controller";

pub struct Launcher {
    /// Where photo mode keeps its pictures, if the command line says.
    pub photo_dir: Option<std::path::PathBuf>,
    /// Devices that wait to be set up: the hint to the settings says so.
    pub waiting: Option<u32>,
    pub open: bool,
    /// The playable games (titles and their variants), and the recently
    /// played (latest first).
    all: Vec<Entry>,
    /// The cards: one per title (a variant whose title isn't there stands
    /// alone), the two views draw from these.
    cards: Vec<Entry>,
    /// How many versions each card has (its own set and every variant there).
    versions_n: HashMap<&'static str, usize>,
    recent: Vec<String>,
    /// The version of each title chosen (title to set id), kept by the
    /// player's settings.
    chosen: BTreeMap<String, String>,
    /// The view shown: one game, or all of them.
    pub mode: ViewMode,
    /// `mode` was remembered from a run before: nothing overrides it.
    pub view_kept: bool,
    pub filter: Filter,
    chips: Vec<Filter>,
    /// The boards the Wall can be narrowed to (none with one only), and
    /// those ticked: none is all of them.
    boards: Vec<BoardFamily>,
    boards_on: Vec<BoardFamily>,
    /// The Filter panel is open, on this line.
    filter_panel: Option<usize>,
    /// The filtered list: the Wall's.
    grid: Vec<Entry>,
    /// Every card A to Z: Channels', which no filter touches.
    every: Vec<Entry>,
    /// Channels' game, and the one the Wall chose in its place for its
    /// filter leaving that one out: coming back unmoved restores it.
    stood_in: Option<(Entry, Entry)>,
    /// The selected game.
    cur: Option<Entry>,
    /// When the selection last changed.
    pub selected_at: Instant,
    /// Play together is the place shown.
    together: bool,
    /// The focus in Together ([`together`]): its band, and each band's place.
    together_row: usize,
    together_cols: [usize; 3],
    /// The host the focus is on, and whether Together has opened on one.
    together_host: Option<std::net::SocketAddr>,
    /// When the focus last moved by itself, its host having gone.
    together_moved: Option<Instant>,
    together_entered: bool,
    /// The menu over the launcher is its Settings (the fourth place).
    pub settings_open: bool,
    /// A game's settings are up as a page of their own: nothing of the
    /// launcher is drawn beneath it.
    pub beneath_settings: bool,
    /// Where each set can be picked up ([`Launcher::read_places`]).
    places: HashMap<&'static str, Place>,
    /// When each set's resume state was saved, read with them.
    resumes: HashMap<&'static str, SystemTime>,
    /// The picture of that place, where there is one.
    pictures: HashMap<&'static str, std::path::PathBuf>,
    /// The steps made along Channels' row, one a step, back or on.
    turned: i64,
    /// The last input came from a gamepad (or none yet: the couch's
    /// buttons are the default).
    pub pad_used: bool,
    pub keys_used: bool,
    /// The selected game's page, when it is open.
    page: Option<page::GamePage>,
    /// The player's name was edited on the page this frame.
    name_edited: bool,
    /// The network link play panel (lobby or join), over everything else.
    net_page: Option<crate::netpage::NetPage>,
    /// Games hosted on this network, for the banner and Together: the mDNS
    /// browse (started on the first frame; never in tests), the broadcast
    /// beside it while Together is open (a network that drops multicast),
    /// the hosts this player could join, and when to look again.
    lan: Option<linknet::Browser>,
    /// Don't look at all (the tests).
    lan_off: bool,
    /// mDNS can't be had here: the broadcast alone.
    lan_unnamed: bool,
    lan_ask: Option<linknet::Discovery>,
    lan_hosts: Vec<linknet::Found>,
    /// Those with every place taken, and those this player can't join
    /// ([`Launcher::lan_refusal`]): Together lists them, nothing joins them.
    lan_full: Vec<linknet::Found>,
    /// The port of the lobby this launcher last closed, and when.
    hosted: Option<(u16, Instant)>,
    lan_next: Option<std::time::Instant>,
    posters: HashMap<String, egui::TextureHandle>,
    /// Each poster blurred (a small copy, stretched), what stands behind
    /// the screen's picture while the preview isn't there.
    blurs: HashMap<String, egui::TextureHandle>,
    /// The art ([`covers`]).
    covers: covers::Covers,
    /// The one poster read for a game's settings, by its set.
    sheet_cover: Option<SheetCover>,
    logo: Option<egui::TextureHandle>,
    /// The logo made to the header's size, for the height in pixels.
    small_logo: Option<(usize, egui::TextureHandle)>,
    /// What draws Channels and the Wall.
    front: crate::kit::Kit,
    /// Whether the page's own kit has the note.
    newcomer_said: bool,
    /// The note of a new controller, and when it came.
    newcomer: Option<(crate::kit::Toast, Instant)>,
    cue: Option<Cue>,
    /// What the header has to say, and since when.
    note: Option<(String, Instant)>,
    /// What draws the game's panel over them ([`panel`]).
    panel: crate::kit::Kit,
    /// The page under the layer `panel` shows over it.
    backing: crate::kit::Kit,
    /// The game page closed then: its picture is on its way back.
    leaving: Option<Instant>,
    /// The chosen version's play record.
    pub(crate) played: Option<crate::playtime::Record>,
    /// How the connected pad looks, for its drawing on a game's page.
    pub(crate) pad_style: crate::controls::PadStyle,
    /// The Wall's columns and first row, as last packed.
    packed: (usize, usize),
    /// When something was last pressed or the pointer moved (a channel's
    /// bar and title fade after a while without).
    touched: Instant,
    /// The player's name for network link play, as edited on the Link play page.
    pub player_name: String,
}

impl Default for Launcher {
    fn default() -> Self {
        Launcher {
            waiting: None,
            open: false,
            all: Vec::new(),
            cards: Vec::new(),
            versions_n: HashMap::new(),
            recent: Vec::new(),
            chosen: BTreeMap::new(),
            mode: ViewMode::default(),
            view_kept: false,
            filter: Filter::All,
            chips: vec![Filter::All],
            boards: Vec::new(),
            boards_on: Vec::new(),
            filter_panel: None,
            grid: Vec::new(),
            every: Vec::new(),
            stood_in: None,
            cur: None,
            selected_at: Instant::now(),
            together: false,
            together_row: 1,
            together_cols: [0; 3],
            together_host: None,
            together_moved: None,
            together_entered: false,
            settings_open: false,
            beneath_settings: false,
            places: HashMap::new(),
            resumes: HashMap::new(),
            pictures: HashMap::new(),
            turned: 0,
            pad_used: true,
            keys_used: false,
            page: None,
            name_edited: false,
            net_page: None,
            lan: None,
            lan_off: false,
            lan_ask: None,
            lan_unnamed: false,
            lan_hosts: Vec::new(),
            lan_full: Vec::new(),
            hosted: None,
            lan_next: None,
            posters: HashMap::new(),
            blurs: HashMap::new(),
            covers: covers::Covers::default(),
            sheet_cover: None,
            photo_dir: None,
            logo: None,
            small_logo: None,
            front: Default::default(),
            newcomer: None,
            newcomer_said: false,
            note: None,
            cue: None,
            panel: Default::default(),
            backing: Default::default(),
            leaving: None,
            played: None,
            pad_style: Default::default(),
            packed: (1, 0),
            touched: Instant::now(),
            player_name: String::new(),
        }
    }
}

/// The logo, decoded the first time it is asked for: a window being dragged
/// asks for it at every height on the way.
fn logo_image() -> Option<&'static png::Image> {
    static LOGO: std::sync::OnceLock<Option<png::Image>> = std::sync::OnceLock::new();
    LOGO.get_or_init(|| png::decode(crate::splash::LOGO).ok()).as_ref()
}

/// "2 hours ago" and so on.
pub fn age(t: SystemTime) -> String {
    let s = t.elapsed().unwrap_or_default().as_secs();
    match s {
        0..60 => "just now".into(),
        60..120 => "a minute ago".into(),
        120..3600 => format!("{} minutes ago", s / 60),
        3600..7200 => "an hour ago".into(),
        7200..86400 => format!("{} hours ago", s / 3600),
        86400..172800 => "yesterday".into(),
        _ => format!("{} days ago", s / 86400),
    }
}

/// `image` as a small copy (24 texels across): drawn stretched with linear
/// filtering it is a blur.
fn blur_image(image: &egui::ColorImage) -> egui::ColorImage {
    const W: usize = 24;
    let (w0, h0) = (image.width().max(1), image.height().max(1));
    let h = (h0 * W / w0).max(1);
    let mut pixels = Vec::with_capacity(W * h);
    for y in 0..h {
        for x in 0..W {
            let (x0, x1) = (x * w0 / W, ((x + 1) * w0 / W).clamp(x * w0 / W + 1, w0));
            let (y0, y1) = (y * h0 / h, ((y + 1) * h0 / h).clamp(y * h0 / h + 1, h0));
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            // Every few texels is enough of a cell for a blur.
            for yy in (y0..y1).step_by(((y1 - y0) / 4).max(1)) {
                for xx in (x0..x1).step_by(((x1 - x0) / 4).max(1)) {
                    let c = image.pixels[yy * w0 + xx];
                    sum = [sum[0] + c.r() as u32, sum[1] + c.g() as u32, sum[2] + c.b() as u32];
                    n += 1;
                }
            }
            let n = n.max(1);
            pixels.push(Color32::from_rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8));
        }
    }
    egui::ColorImage::new([W, h], pixels)
}

/// What a press can change that has a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heard {
    place: Section,
    game: Option<&'static str>,
    filter: Filter,
    /// The boards ticked, and the Filter panel's line.
    boards: (usize, Option<usize>),
    page: bool,
    row: (usize, usize),
    /// A would do nothing here.
    refused: bool,
}

/// The sound for a frame that went from `was` to `is` with `navs` pressed.
fn cue_of(was: Heard, is: Heard, navs: &[Nav], actions: &[Action]) -> Option<Cue> {
    let pressed = |want: &[Nav]| navs.iter().any(|n| want.contains(n));
    if actions.iter().any(|a| matches!(a, Action::Play { .. } | Action::PlayLink { .. } | Action::PlayNet { .. })) {
        Some(Cue::Start)
    } else if was.place != is.place {
        Some(Cue::Section)
    } else if was.page != is.page {
        Some(if is.page { Cue::Select } else { Cue::Back })
    } else if (was.game, was.filter, was.boards, was.row) != (is.game, is.filter, is.boards, is.row) {
        Some(Cue::Move)
    } else if pressed(&[Nav::Back]) {
        Some(Cue::Back)
    } else if pressed(&[Nav::Accept]) && is.refused {
        Some(Cue::End)
    } else if pressed(&[Nav::Accept]) {
        Some(Cue::Select)
    } else if pressed(&[Nav::Left, Nav::Right, Nav::Up, Nav::Down, Nav::PrevGroup, Nav::NextGroup]) {
        // (In a page the focus moves and nothing here shows it.)
        Some(if is.page { Cue::Move } else { Cue::End })
    } else {
        None
    }
}

impl Launcher {
    /// Set the games (playable sets in the ROM folder) and the recently
    /// played (most recent first), keeping the selection if it's still
    /// there, else selecting the first.
    pub fn set_games(&mut self, games: &[Entry], recent: &[String]) {
        // (A set not listed, an experimental one hidden, brings nothing forward.)
        let recent = &library::recent_among(recent, games);
        let fresh = self.cards.is_empty();
        // (Every return from a game comes through here: the same games'
        // covers are not read again. A scan says so itself: `rescanned`.)
        let changed = !games.iter().map(|g| g.id).eq(self.all.iter().map(|g| g.id));
        self.all = games.to_vec();
        if changed {
            self.stood_in = None;
        }
        self.cards = library::cards(games);
        self.versions_n = self.cards.iter().map(|c| (c.id, library::versions(c, games).len())).collect();
        self.recent = recent.to_vec();
        self.chips = Filter::chips(&self.cards, recent);
        self.boards = library::boards(&self.cards);
        self.boards_on.retain(|b| self.boards.contains(b));
        if self.boards.is_empty() {
            self.filter_panel = None;
        }
        if !self.chips.contains(&self.filter) {
            self.filter = Filter::All;
        }
        self.relist();
        let keep = self.cur.filter(|c| self.cards.iter().any(|g| g.id == c.id));
        // A game that has gone takes its panel with it.
        if keep.is_none() {
            self.page = None;
        }
        // It opens on the game last played.
        let list = self.view_list();
        let last = recent.iter().find_map(|r| list.iter().copied().find(|c| library::is_version_of(r, c)));
        self.cur = keep.or(last).or_else(|| list.first().copied());
        self.selected_at = Instant::now();
        // The first time, with nothing played, the Wall shows what was found.
        if fresh && !self.view_kept && recent.is_empty() && !games.is_empty() {
            self.mode = ViewMode::Wall;
        }
        if games.is_empty() {
        } else if changed {
            self.covers.reset();
        } else {
            // A game played leaves a new picture of where it was left.
            self.covers.reread_picture();
        }
    }

    /// The ROM folder was looked through again: a cover may have changed with
    /// the same games.
    /// A game's cover was chosen: read them again.
    fn cover_changed(&mut self) {
        self.sheet_cover = None;
        self.rescanned();
    }

    /// The posters are the look's: read them again in another.
    pub fn set_look(&mut self, look: crate::look::Look) {
        if self.covers.look() != look {
            self.covers.set_look(look);
            self.posters.clear();
            self.blurs.clear();
            self.sheet_cover = None;
        }
    }

    pub fn rescanned(&mut self) {
        if !self.all.is_empty() {
            self.covers.reset();
        }
    }

    /// The lists, from the games, the recent, the filter and the sort.
    fn relist(&mut self) {
        self.grid = library::list(&self.cards, &self.recent, self.filter);
        if !self.boards_on.is_empty() {
            self.grid.retain(|g| self.boards_on.contains(&g.family()));
        }
        self.every = library::list(&self.cards, &self.recent, Filter::All);
    }

    /// The games the current view lists.
    fn view_list(&self) -> &[Entry] {
        match self.mode {
            ViewMode::Channels => &self.every,
            ViewMode::Wall => &self.grid,
        }
    }

    /// The selected game's place in the current view.
    fn index(&self) -> Option<usize> {
        let cur = self.cur?;
        self.view_list().iter().position(|g| g.id == cur.id)
    }

    /// Select the game for `set`: its title's card, showing that version.
    pub fn select_set(&mut self, set: &str) {
        let card = self.cards.iter().copied().find(|c| library::is_version_of(set, c));
        if let Some(g) = card {
            // (The main version too, over another chosen meanwhile.)
            self.chosen.insert(g.id.to_string(), set.to_string());
            self.select(g);
            self.filter_gives_way();
        }
    }

    /// Read where each game can be picked up, `dir` being the saves folder of
    /// a set's place in the settings (`library::home`: a Model 3 set's is
    /// under `model3/`): after the games are set and whenever a save may have
    /// changed, so that flicking through them reads nothing.
    pub fn read_places(&mut self, dir: impl Fn(&str) -> std::path::PathBuf) {
        let dirs: Vec<(&'static str, std::path::PathBuf)> =
            self.all.iter().map(|g| (g.id, dir(&library::home(g)))).collect();
        self.places = dirs.iter().filter_map(|(set, d)| Some((*set, crate::saves::place(d)?))).collect();
        let resumed = |d: &std::path::Path| std::fs::metadata(d.join("resume.save")).and_then(|m| m.modified()).ok();
        self.resumes = dirs.iter().filter_map(|(set, d)| Some((*set, resumed(d)?))).collect();
        self.pictures = dirs
            .iter()
            .filter_map(|(set, d)| {
                let place = self.places.get(set)?;
                let picture = crate::saves::thumb_path(&crate::saves::place_file(d, place.from));
                picture.is_file().then_some((*set, picture))
            })
            .collect();
        // (An open page lists them too.)
        if let Some(page) = &mut self.page {
            page.saves_for = None;
        }
    }

    /// When `set`'s resume state was saved, as last read (no file is read).
    pub fn resumed_at(&self, set: &str) -> Option<SystemTime> {
        self.resumes.get(set).copied()
    }

    /// The state Continue goes back to for `set`, as last read.
    pub fn saved(&self, set: &str) -> Vec<(Start, SystemTime)> {
        self.places.get(set).map(|p| (p.from, p.at)).into_iter().collect()
    }

    /// The selected game's chosen version's place.
    pub(crate) fn place(&self) -> Option<Place> {
        self.places.get(self.version()?.id).copied()
    }

    /// A on a channel or a tile: start this version from power-on (going on
    /// from its place is on the game's page, and Y for the last game played).
    /// A place this build can't load is never started over unasked: the panel
    /// says why.
    fn play_card(&mut self, card: Entry, no_preview: Option<&str>, actions: &mut Vec<Action>) {
        self.start_card(card, false, no_preview, actions);
    }

    /// Start `card`'s chosen version, from its place if it has one and `go_on`.
    fn start_card(&mut self, card: Entry, go_on: bool, no_preview: Option<&str>, actions: &mut Vec<Action>) {
        let set = library::chosen_version(card, &self.versions_of(card), &self.chosen).id;
        self.stood_in = None;
        // (What was found wrong is the chosen game's.)
        let broken =
            no_preview.and_then(channels::broken_file).is_some() && self.version().is_some_and(|g| g.id == set);
        let from = match self.places.get(set) {
            Some(p) if p.why_not.is_some() || broken => {
                self.select(card);
                return self.open_page(page::Level::Main);
            }
            Some(p) if go_on => p.from,
            _ => Start::New,
        };
        actions.push(Action::Play { set: set.to_string(), from });
    }

    /// Back from a game: a channel shows its title and bar again, and an
    /// open game's panel starts over (A must not be on "Play from the start"
    /// with a save just made).
    pub fn back_from_game(&mut self) {
        self.touched = Instant::now();
        if let Some(page) = &mut self.page {
            page.back_from_game();
            self.panel = Default::default();
        }
    }

    /// Go to the game `lan_hosts[i]` hosts, its panel on Join.
    fn join_found(&mut self, i: usize, actions: &mut Vec<Action>) {
        let Some(f) = self.lan_hosts.get(i).cloned() else { return };
        let Some(card) = self.cards.iter().copied().find(|c| library::is_version_of(&f.game, c)) else { return };
        self.select(card);
        self.filter_gives_way();
        if let Some(v) = self.all.iter().copied().find(|g| g.id == f.game) {
            self.choose_version(v, actions);
        }
        self.open_page(page::Level::Together);
        let set = self.version().map(|v| v.id);
        if let Some(page) = &mut self.page {
            page.host = set.filter(|s| *s == f.game).map(|s| (s, f.addr, f.name.clone()));
            page.want("join hosted");
        }
    }

    /// On the Wall a filter that leaves the selected game out gives way
    /// (Channels lists every game, whatever the filter).
    fn filter_gives_way(&mut self) {
        if self.index().is_none() {
            self.show_all();
        }
    }

    /// The player's chosen versions (title to set id), from the settings.
    pub fn set_versions(&mut self, chosen: &BTreeMap<String, String>) {
        self.chosen = chosen.clone();
    }

    /// The versions the card `card` lists: the title, then every variant
    /// whose ROMs are there, hacks and prototypes too.
    fn versions_of(&self, card: Entry) -> Vec<Entry> {
        library::versions(&card, &self.all)
    }

    /// The version of the selected card that is shown and played.
    fn version(&self) -> Option<Entry> {
        let card = self.cur?;
        Some(library::chosen_version(card, &self.versions_of(card), &self.chosen))
    }

    /// Choose version `to` of the selected card.
    fn choose_version(&mut self, to: Entry, actions: &mut Vec<Action>) {
        // (The version's own card: the selection may have moved on already.)
        let Some(card) = self.cards.iter().copied().find(|c| library::is_version_of(to.id, c)) else { return };
        if library::chosen_version(card, &self.versions_of(card), &self.chosen).id == to.id {
            return;
        }
        self.chosen.insert(card.id.to_string(), to.id.to_string());
        actions.push(Action::Version { title: card.id.to_string(), set: to.id.to_string() });
        self.selected_at = Instant::now();
    }

    fn select(&mut self, game: Entry) {
        if self.cur.map(|c| c.id) != Some(game.id) {
            self.selected_at = Instant::now();
        }
        self.cur = Some(game);
    }

    /// The game the selected card plays: its chosen version.
    pub fn selected(&self) -> Option<Entry> {
        self.version()
    }

    /// The Model 2 game the selected card plays, if it is one (what runs a
    /// machine here, its settings and its preview, takes this).
    pub fn selected_game(&self) -> Option<&'static romset::Game> {
        self.version().and_then(|e| e.game)
    }

    /// The selected card (the title).
    #[cfg(test)]
    fn card(&self) -> Option<Entry> {
        self.cur
    }

    /// Step the selection through the view's list by `d` (Channels goes
    /// round, the Wall stops at its ends).
    fn step(&mut self, d: i32) {
        let n = self.view_list().len() as i32;
        let Some(at) = self.index().map(|i| i as i32).filter(|_| n > 0) else { return };
        let to = match self.mode {
            ViewMode::Channels => (at + d).rem_euclid(n),
            ViewMode::Wall => (at + d).clamp(0, n - 1),
        };
        if to != at {
            let game = self.view_list()[to as usize];
            self.select(game);
            if self.mode == ViewMode::Channels {
                self.turned += i64::from(d);
            }
        }
    }

    /// Show `mode`, keeping the selected game.
    pub fn set_mode(&mut self, mode: ViewMode) {
        self.together = false;
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        // Unmoved on the Wall since it stood another in: Channels has its own again.
        if let Some((was, instead)) = self.stood_in.take() {
            if mode == ViewMode::Channels && self.cur.is_some_and(|c| c.id == instead.id) {
                self.select(was);
            }
        }
        if self.index().is_none() {
            let was = self.cur;
            let near = self.nearest_in_grid().map(|i| self.grid[i]);
            if let Some(near) = near.or_else(|| self.view_list().first().copied()) {
                self.select(near);
                if let (ViewMode::Wall, Some(was)) = (mode, was) {
                    self.stood_in = Some((was, near));
                    self.say(format!("{} isn't in {}: chose {}", was.title, self.filter_said(), near.title));
                }
            }
        }
    }

    /// Where the chosen game stands in the filtered list, or else the first
    /// after it by title (the last, past the end).
    fn nearest_in_grid(&self) -> Option<usize> {
        let cur = self.cur?;
        let exact = self.grid.iter().position(|g| g.id == cur.id);
        exact
            .or_else(|| self.grid.iter().position(|g| (g.title, g.id) > (cur.title, cur.id)))
            .or_else(|| self.grid.len().checked_sub(1))
    }

    /// Show the games `filter` keeps (when it is among the chips).
    pub fn set_filter(&mut self, filter: Filter) {
        if !self.chips.contains(&filter) {
            return;
        }
        self.filter = filter;
        self.refilter();
    }

    /// The Wall's list again, for a filter changed: a game it leaves out
    /// gives its place to the first.
    fn refilter(&mut self) {
        self.stood_in = None;
        self.relist();
        if self.index().is_none() {
            if let Some(first) = self.grid.first().copied() {
                self.select(first);
            }
        }
    }

    /// Tick board `i` of the Filter panel, or take its tick off.
    fn toggle_board(&mut self, i: usize) {
        let Some(&board) = self.boards.get(i) else { return };
        match self.boards_on.iter().position(|b| *b == board) {
            Some(at) => drop(self.boards_on.remove(at)),
            None => self.boards_on.push(board),
        }
        self.refilter();
    }

    /// Every board's games again.
    fn no_boards(&mut self) {
        self.boards_on.clear();
        self.refilter();
    }

    /// No filter at all.
    fn show_all(&mut self) {
        self.boards_on.clear();
        self.set_filter(Filter::All);
    }

    /// Something keeps games off the Wall.
    fn filtering(&self) -> bool {
        self.filter != Filter::All || !self.boards_on.is_empty()
    }

    /// The filter in words: "Racing", "Model 3", "Racing, Model 3".
    fn filter_said(&self) -> String {
        let kind = (self.filter != Filter::All || self.boards_on.is_empty()).then(|| self.filter.label());
        kind.into_iter().chain(self.boards_on.iter().map(|b| b.name())).collect::<Vec<_>>().join(", ")
    }

    /// The pad's View is the Library's Filter button here.
    fn view_filters(&self) -> bool {
        self.mode == ViewMode::Wall && !self.together && !self.boards.is_empty()
    }

    /// Open the Filter panel, or close it.
    fn turn_filter_panel(&mut self) {
        self.filter_panel = match self.filter_panel {
            None if self.view_filters() => Some(0),
            _ => None,
        };
    }

    /// The filter `d` chips on, wrapping round.
    fn cycle_filter(&mut self, d: i32) {
        let n = self.chips.len() as i32;
        let at = self.chips.iter().position(|c| *c == self.filter).unwrap_or(0) as i32;
        self.set_filter(self.chips[(at + d).rem_euclid(n) as usize]);
    }

    /// The selected game's preview is wanted: Channels and the game's page
    /// show it; the Wall doesn't.
    pub fn wants_preview(&self) -> bool {
        self.mode == ViewMode::Channels && !self.together || self.page.is_some()
    }

    /// What the horizon follows: the chosen game's place among those
    /// listed, and its kind.
    pub fn horizon(&self) -> (usize, usize, Option<romset::Kind>) {
        (self.index().unwrap_or(0), self.view_list().len(), self.selected().map(|g| g.kind))
    }

    /// The games the Wall lists now, and how many there are in all.
    pub fn counts(&self) -> (usize, usize) {
        (self.grid.len(), self.cards.len())
    }

    /// There are games to show (the view means something).
    pub fn has_games(&self) -> bool {
        !self.all.is_empty()
    }

    /// The network panel is open (its lobby talks to the other machines on
    /// each redraw, so the launcher doesn't rest under it).
    pub fn net_open(&self) -> bool {
        self.net_page.is_some()
    }

    /// The keyboard's `Nav`s this frame (taken from egui's input, so the
    /// widgets don't see them twice).
    pub fn keys(ctx: &egui::Context) -> Vec<Nav> {
        use egui::{Key, Modifiers};
        let map = [
            (Key::ArrowLeft, Nav::Left),
            (Key::ArrowRight, Nav::Right),
            (Key::ArrowUp, Nav::Up),
            (Key::ArrowDown, Nav::Down),
            (Key::Enter, Nav::Accept),
            (Key::Space, Nav::Accept),
            (Key::Escape, Nav::Back),
            (Key::Backspace, Nav::Back),
            (Key::Tab, Nav::Settings),
            (Key::S, Nav::Saves),
            (Key::C, Nav::Continue),
            (Key::Q, Nav::PrevGroup),
            (Key::E, Nav::NextGroup),
            (Key::PageUp, Nav::PrevGroup),
            (Key::PageDown, Nav::NextGroup),
            (Key::OpenBracket, Nav::PrevFilter),
            (Key::CloseBracket, Nav::NextFilter),
        ];
        let mut out = Vec::new();
        ctx.input_mut(|i| {
            // A held Back is one Back, or it would go down every level and
            // then open and close "Quit reModel?".
            i.events.retain(|e| {
                let egui::Event::Key { key: Key::Escape | Key::Backspace, pressed: true, repeat, .. } = e else {
                    return true;
                };
                !repeat
            });
            for (key, nav) in map {
                while i.consume_key(Modifiers::NONE, key) {
                    out.push(nav);
                }
            }
        });
        out
    }

    /// Note where this frame's input came from, as the menu does: the
    /// pad's turns the focus ring and the pad's buttons on, the keyboard's
    /// navigation keys the ring and the keys' hints, the pointer or other
    /// keys the ring off.
    fn note_input(&mut self, ctx: &egui::Context, navs: &[Nav], keys: &[Nav]) {
        let other = crate::focus::pointer_or_other_key(ctx);
        let moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_down());
        if other || moved || !navs.is_empty() || !keys.is_empty() {
            self.touched = Instant::now();
        }
        if !navs.is_empty() {
            (self.pad_used, self.keys_used) = (true, false);
        } else if !keys.is_empty() {
            (self.pad_used, self.keys_used) = (false, true);
        } else if other {
            (self.pad_used, self.keys_used) = (false, false);
        }
    }

    /// The logo sampled down to `tall` pixels, to be drawn pixel for pixel:
    /// the big one shrunk on screen comes out jagged.
    fn logo_at(&mut self, ctx: &egui::Context, tall: usize) -> Option<egui::TextureHandle> {
        if self.small_logo.as_ref().is_none_or(|(h, _)| *h != tall) {
            let image = logo_image()?;
            let to = [(image.width * tall + image.height / 2) / image.height.max(1), tall];
            let rgba = crate::bezel_frame::resample(&image.rgba, [image.width, image.height], to);
            let small = egui::ColorImage::from_rgba_unmultiplied(to, &rgba);
            self.small_logo =
                Some((tall, ctx.load_texture("launcher logo small", small, egui::TextureOptions::LINEAR)));
        }
        self.small_logo.as_ref().map(|(_, t)| t.clone())
    }

    /// A game's page is up.
    pub fn on_game_page(&self) -> bool {
        self.page.is_some()
    }

    /// What a page opened from the game's page shows of where it came from:
    /// the place it goes back to, the header's logo and `game`'s cabinet.
    pub fn opened_from(&mut self, ctx: &egui::Context, game: Entry) -> crate::pages::Opened {
        let tall = (crate::kit::marquee::LOGO_H * theme::scale(ctx) * ctx.pixels_per_point()).round().max(1.0) as usize;
        let logo = self.logo_at(ctx, tall).map(|t| (t.id(), t.size()[0] as f32 / t.size()[1].max(1) as f32));
        crate::pages::Opened {
            home: if self.section() == Section::Together { "Together" } else { "Games" },
            logo,
            window: ctx.content_rect().aspect_ratio(),
            seats: Vec::new(),
            drawing: self.covers.drawing(game.id),
            screen: None,
        }
    }

    /// The logo, loaded the first time: the top bar's, and the start page's.
    pub fn logo(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        if self.logo.is_none() {
            if let Some(image) = logo_image() {
                let image = egui::ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba);
                self.logo = Some(ctx.load_texture("launcher logo", image, egui::TextureOptions::LINEAR));
            }
        }
        self.logo.clone()
    }

    /// A controller came: the note with its way to Players.
    pub fn new_controller(&mut self, name: &str) {
        let toast = crate::kit::Toast {
            id: NEWCOMER.into(),
            word: "New controller:".into(),
            text: name.into(),
            button: Some(crate::kit::PLAYERS_OFFER.into()),
        };
        self.newcomer = Some((toast, Instant::now()));
        self.newcomer_said = false;
    }

    /// Who the note up names.
    #[cfg(test)]
    pub(crate) fn told_of(&self) -> Option<&str> {
        self.newcomer().map(|n| n.text.as_str())
    }

    /// The note while it lasts.
    fn newcomer(&self) -> Option<&crate::kit::Toast> {
        let live = |n: &&(crate::kit::Toast, Instant)| n.1.elapsed().as_secs_f64() < n.0.life();
        self.newcomer.as_ref().filter(live).map(|n| &n.0)
    }

    /// Whether View does nothing here: at home, with no game to join or link
    /// and nothing over it. (On a page or a panel it is Back.)
    fn view_free(&self, view: &View) -> bool {
        let links = self.cur.is_some_and(|c| crate::link::title_links(c.id));
        let over = view.menu_open || self.net_page.is_some() || self.page.is_some();
        !over && !self.together && !links && self.lan_hosts.is_empty() && !self.view_filters()
    }

    /// Draw the launcher and act on the input. `navs` are the gamepad's;
    /// the keyboard's and mouse's are read here.
    pub fn ui(&mut self, ctx: &egui::Context, navs: Vec<Nav>, view: &View) -> Vec<Action> {
        let mut actions = Vec::new();
        self.channel_art(ctx);
        let l = layout(ctx.content_rect());
        self.logo(ctx);
        if self.cur.is_none() {
            // No games: the start page (`pages::start`) is up instead.
            return actions;
        }

        // The menu over the launcher takes the input; Esc and Start close it.
        let keys = if view.menu_open {
            if !view.capturing && !view.menu_owns_keys {
                let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                if esc || navs.contains(&Nav::Start) {
                    actions.push(Action::CloseSettings);
                }
            }
            Vec::new()
        } else if ctx.egui_wants_keyboard_input()
            || self.panel.keyboard_up(ctx)
            || self.net_page.as_ref().is_some_and(|p| p.keyboard_up(ctx))
        {
            // Typing an address or a name: the keys are the text's.
            Vec::new()
        } else {
            Self::keys(ctx)
        };
        self.note_input(ctx, &navs, &keys);
        let all: Vec<Nav> = navs.iter().chain(&keys).copied().collect();
        // The menu and the network panel take the input; the page behind
        // gets none.
        let blocked = view.menu_open || self.net_page.is_some();
        // While a new controller is told of, View takes its button where it has
        // no job of its own.
        let mut players = false;
        let all: Vec<Nav> = match self.newcomer().is_some() && self.view_free(view) && all.contains(&Nav::View) {
            true => {
                players = true;
                all.into_iter().filter(|&n| n != Nav::View).collect()
            }
            false => all,
        };
        // View opens Link play from the home screen; over a page or a panel it's Back.
        let page_view = !blocked && self.page.is_none() && all.contains(&Nav::View);
        // (Used up here, so the page it opens doesn't see a Back.)
        let all =
            if page_view { all.into_iter().filter(|&n| n != Nav::View).collect() } else { Nav::view_as_back(&all) };
        let mut clicks = Vec::new();
        if players {
            clicks.push(Click::Players);
        }
        self.poll_lan(ctx);
        let before = self.heard_state();
        if self.beneath_settings {
        } else if self.page.is_some() {
            let page_navs = if blocked { Vec::new() } else { all.clone() };
            let from_keys = navs.is_empty() && !keys.is_empty();
            self.game_frame(ctx, view, page_navs, from_keys, blocked, &mut clicks);
            if std::mem::take(&mut self.name_edited) {
                actions.push(Action::SetPlayerName(self.player_name.clone()));
            }
        } else {
            let navs = if blocked { Vec::new() } else { all.clone() };
            self.front_frame(ctx, view, navs, page_view, &mut clicks);
            self.draw_leaving(ctx, &l, view);
        }
        for click in clicks {
            self.apply(click, view, &mut actions);
        }
        if !blocked {
            self.cue = cue_of(before, self.heard_state(), &all, &actions);
        }
        if let Some(page) = &mut self.net_page {
            page.pad_used = self.pad_used;
            page.from_keys = navs.is_empty() && !keys.is_empty();
            let leave = page.paint(ctx, &all, &mut actions);
            // (Renamed in the lobby: the game's page says the same.)
            if let Some(name) = actions.iter().rev().find_map(|a| match a {
                Action::SetPlayerName(name) => Some(name.clone()),
                _ => None,
            }) {
                self.player_name = name;
            }
            if leave {
                // (Back on the panel's row that led here.)
                if let Some(under) = self.page.as_mut().filter(|p| p.level == page::Level::Together) {
                    under.want(if page.hosted().is_some() { "host" } else { "join" });
                }
                self.hosted = page.hosted().map(|port| (port, Instant::now())).or(self.hosted);
                self.net_page = None;
            }
        }
        actions
    }

    /// Do what a click (or a pad press) on the page asked.
    fn apply(&mut self, click: Click, view: &View, actions: &mut Vec<Action>) {
        let set = self.version().map(|g| g.id.to_string());
        match click {
            Click::Continue => {
                if let Some(c) = view.cont {
                    let broken = view.no_preview.and_then(channels::broken_file).is_some()
                        && self.version().is_some_and(|g| g.id == c.game.id);
                    let blocked = self.places.get(c.game.id).is_some_and(|p| p.why_not.is_some() || broken);
                    if blocked {
                        self.select_set(c.game.id);
                        self.open_page(page::Level::Main);
                    } else {
                        actions.push(Action::Play { set: c.game.id.to_string(), from: c.from });
                    }
                }
            }
            Click::Settings => actions.push(Action::Settings),
            Click::Quit => actions.push(Action::AskQuit),
            Click::OpenAt(level) => self.open_page(level),
            Click::LanJoin => self.join_found(0, actions),
            Click::TogetherRow(at) => self.together_click(at, view, actions),
            Click::TogetherScroll(row, turned) => self.together_scroll(row, turned),
            Click::TogetherChoose(at) => self.together_choose(at, view, actions),
            Click::PageBack => self.page_back(),
            Click::Enter(level) => self.page_enter(level),
            Click::Play => actions.extend(set.map(|set| Action::Play { set, from: Start::New })),
            Click::PlayCard(card) => self.play_card(card, view.no_preview, actions),
            Click::Place(to) => {
                if self.settings_open && to != Section::Settings {
                    actions.push(Action::CloseSettings);
                    self.settings_open = false;
                }
                // (Its plate again is no second opening.)
                if to != self.section() {
                    let mut more = Vec::new();
                    self.go(to, &mut more);
                    for click in more {
                        self.apply(click, view, actions);
                    }
                }
            }
            Click::Resume => {
                if let Some(card) = self.cur {
                    self.start_card(card, true, view.no_preview, actions);
                }
            }
            Click::OpenCard(card) => {
                self.select(card);
                self.open_page(page::Level::Main);
            }
            Click::SetVersion(g) => self.choose_version(g, actions),
            Click::Players | Click::PlayTogether => {
                self.newcomer = None;
                let asks = matches!(click, Click::PlayTogether);
                actions.extend(set.map(|set| Action::Players { set, link: None, asks }));
            }
            Click::Together(players) => {
                actions.extend(set.map(|set| Action::Players { set, link: Some(players), asks: true }));
            }
            Click::NetHost => actions.extend(set.map(|set| Action::NetHost { set })),
            Click::NetJoin => actions.extend(set.map(|set| Action::NetJoin { set })),
            Click::NetJoinHosted => {
                if let Some((set, addr, name)) = self.page.as_ref().and_then(|p| p.host.clone()) {
                    if self.lan_hosts.iter().any(|f| f.addr == addr && f.game == set) {
                        if let Some(v) = self.all.iter().copied().find(|g| g.id == set) {
                            self.choose_version(v, actions);
                        }
                        actions.push(Action::NetJoinAt { set: set.to_string(), addr: addr.to_string() });
                    } else {
                        self.say(format!("{name}'s game is no longer open"));
                    }
                }
            }
            Click::Load(from) => actions.extend(set.map(|set| Action::Play { set, from })),
            Click::GameSettings => actions.push(Action::GameSettings),
            Click::GameControls => actions.push(Action::GameControls),
        }
    }

    /// Whether anything is still moving (else redraws needn't animate).
    /// The sound this frame's presses call for.
    pub fn take_cue(&mut self) -> Option<Cue> {
        self.cue.take()
    }

    fn heard_state(&self) -> Heard {
        Heard {
            place: self.section(),
            game: self.selected().map(|g| g.id),
            filter: self.filter,
            boards: (self.boards_on.len(), self.filter_panel),
            page: self.page.is_some(),
            row: (self.together_row, self.together_cols[self.together_row]),
            refused: self.together && self.together_full(),
        }
    }

    /// Say `text` in the header for a few seconds.
    pub fn say(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), Instant::now()));
    }

    /// Where the chosen game's picture is, or its tile: what a start grows
    /// from and a return shrinks to.
    pub fn picture_at(&self, l: &Layout) -> Rect {
        let tile = (self.mode == ViewMode::Wall && self.page.is_none()).then(|| self.front.tile()).flatten();
        tile.unwrap_or_else(|| self.hero(l))
    }

    /// The chosen game's cover, where it has one decoded.
    pub fn cover_art(&self) -> Option<egui::TextureHandle> {
        let card = self.cur?;
        let small = || self.covers.tile(card.id).flatten().or_else(|| self.covers.placeholder());
        self.posters.get(self.selected()?.id).or_else(small).cloned()
    }

    /// What is in front of the player: what was said of one thing is not to
    /// stand over the next.
    pub fn in_front(&self) -> (Section, bool, Option<&'static str>) {
        (self.section(), self.page.is_some(), self.selected().map(|g| g.id))
    }

    /// The game page or the network panel is open.
    pub fn page_open(&self) -> bool {
        self.page.is_some() || self.net_page.is_some()
    }

    pub fn animating(&self) -> bool {
        self.fading()
    }

    /// Why this player can't join `f`, whatever its places: another reModel,
    /// or a game that isn't here. In a card's few words.
    fn lan_refusal(&self, f: &linknet::Found) -> Option<String> {
        if f.version != env!("CARGO_PKG_VERSION") {
            return Some(format!("Has reModel {}", f.version));
        }
        (!self.all.iter().any(|g| g.id == f.game)).then(|| "You don't have this game".to_string())
    }

    /// The games heard hosted now: those that can be joined (a game this
    /// player has, the same reModel, a free seat), and the others.
    fn hear(&mut self, heard: Vec<linknet::Found>, ctx: &egui::Context) {
        let free = |f: &linknet::Found| f.lobby == linknet::Lobby::Open && f.players < f.max;
        // (A host's advert outlives its closed lobby: our own is not offered
        // back to us.)
        let gone = self.hosted.filter(|h| h.1.elapsed() < HOSTED_LINGERS).map(|h| h.0);
        // Nor while the lobby is open.
        let live = self.net_page.as_ref().and_then(crate::netpage::NetPage::hosted);
        let ours = |f: &linknet::Found| {
            (gone == Some(f.addr.port()) || live == Some(f.addr.port()))
                && (f.addr.ip().is_loopback() || Some(f.addr.ip()) == linknet::lan_address())
        };
        let heard = heard.into_iter().filter(|f| !ours(f));
        let (open, full): (Vec<_>, Vec<_>) = heard.partition(|f| free(f) && self.lan_refusal(f).is_none());
        let told = |v: &[linknet::Found]| v.iter().map(|f| (f.addr, f.players)).collect::<Vec<_>>();
        if told(&open) != told(&self.lan_hosts) || told(&full) != told(&self.lan_full) {
            ctx.request_repaint();
        }
        let new = open.iter().find(|f| !self.lan_hosts.iter().chain(&self.lan_full).any(|h| h.addr == f.addr));
        // (Elsewhere the header's banner says it.)
        if let Some(f) = new.filter(|_| self.together) {
            let title = romset::catalogue::find(&f.game).map_or_else(|| f.game.clone(), |g| g.title.to_string());
            self.say(format!("{} is hosting {title}", f.name));
        }
        let lit = self.together.then(|| self.together_lit()).flatten();
        (self.lan_hosts, self.lan_full) = (open, full);
        if self.together {
            self.together_settle();
            if lit.is_some() && lit != self.together_lit() {
                self.together_moved = Some(Instant::now());
            }
        }
    }

    fn poll_lan(&mut self, ctx: &egui::Context) {
        if self.lan_off {
            return;
        }
        let now = std::time::Instant::now();
        if self.lan_next.is_some_and(|t| now < t) {
            return;
        }
        self.lan_next = Some(now + std::time::Duration::from_secs(1));
        if self.lan.is_none() && !self.lan_unnamed {
            match linknet::Browser::start() {
                Ok(b) => self.lan = Some(b),
                Err(e) => {
                    eprintln!("launcher: no network game discovery ({e})");
                    self.lan_unnamed = true;
                }
            }
        }
        if self.together && self.lan_ask.is_none() {
            self.lan_ask = linknet::Discovery::broadcast().ok();
        } else if !self.together {
            self.lan_ask = None;
        }
        let named = self.lan.as_mut().map(linknet::Browser::poll).unwrap_or_default();
        let answered = self.lan_ask.as_mut().map(|d| d.poll().to_vec()).unwrap_or_default();
        let mut heard = linknet::merge(&[&named, &answered]);
        heard.retain(|f| f.lobby != linknet::Lobby::Starting);
        self.hear(heard, ctx);
    }

    /// Show the network link play panel (the player made its lobby or its join).
    pub fn show_net(&mut self, page: crate::netpage::NetPage) {
        self.net_page = Some(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn games(ids: &[&str]) -> Vec<Entry> {
        ids.iter().map(|id| romset::catalogue::find(id).unwrap()).collect()
    }

    pub(super) const SET: [&str; 8] = ["topskatr", "hotd", "vf2", "stcc", "srallyc", "vcop", "doa", "sgt24h"];

    fn view(cont: Option<Continue>, menu_open: bool) -> View<'static> {
        View {
            preview: None,
            progress: None,
            no_preview: None,
            window: None,
            cont,
            menu_open,
            capturing: false,
            menu_owns_keys: false,
            resting: false,
            players: Default::default(),
        }
    }

    /// A launcher drawn headless, a frame at a time, the way `ui` is called.
    pub(super) struct Rig {
        pub(super) ctx: egui::Context,
        pub(super) l: Launcher,
        pub(super) size: Vec2,
        pub(super) cont: Option<Continue>,
        pub(super) menu_open: bool,
        pub(super) actions: Vec<Action>,
        pub(super) shapes: Vec<egui::epaint::ClippedShape>,
        /// Seconds of the frames so far (a tenth each).
        pub(super) time: f64,
    }

    impl Rig {
        pub(super) fn new(ids: &[&str], recent: &[&str]) -> Rig {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut l = Launcher { lan_off: true, ..Default::default() };
            let recent: Vec<String> = recent.iter().map(|s| s.to_string()).collect();
            l.set_games(&games(ids), &recent);
            let mut rig = Rig {
                ctx,
                l,
                size: vec2(1280.0, 720.0),
                cont: None,
                menu_open: false,
                actions: Vec::new(),
                shapes: Vec::new(),
                time: 0.0,
            };
            // One frame to lay it out, one for the focus to settle in.
            rig.frame(&[], Vec::new());
            rig.frame(&[], Vec::new());
            rig.actions.clear();
            rig
        }

        pub(super) fn frame(&mut self, navs: &[Nav], events: Vec<egui::Event>) {
            let view = view(self.cont, self.menu_open);
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                // (As the player: the launcher is on its stage.)
                safe_area_insets: Some(crate::stage::insets(self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            theme::sync(&self.ctx, crate::stage::of(self.size).height());
            let Rig { ctx, l, actions, .. } = self;
            let mut out = ctx.run_ui(input, |ui| {
                actions.extend(l.ui(ui.ctx(), navs.to_vec(), &view));
            });
            out.textures_delta.clear();
            self.shapes = out.shapes;
        }

        /// `n` presses of `nav`, a frame each, then frames for the scrolling
        /// and sliding to settle.
        pub(super) fn press(&mut self, n: usize, nav: Nav) -> &mut Rig {
            for _ in 0..n {
                self.frame(&[nav], Vec::new());
            }
            for _ in 0..6 {
                self.frame(&[], Vec::new());
            }
            self
        }

        pub(super) fn key(&mut self, key: egui::Key) {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            let mut up = event.clone();
            if let egui::Event::Key { pressed, .. } = &mut up {
                *pressed = false;
            }
            self.frame(&[], vec![event]);
            // (Let go, or egui takes the next press for a repeat.)
            self.frame(&[], vec![up]);
        }

        /// The text drawn last frame, and its sizes in points.
        pub(super) fn texts(&self) -> Vec<(String, f32)> {
            self.shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => {
                        let size = t.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size);
                        Some((t.galley.text().to_string(), size))
                    }
                    _ => None,
                })
                .collect()
        }

        pub(super) fn shows(&self, needle: &str) -> bool {
            self.texts().iter().any(|(t, _)| t.contains(needle))
        }

        pub(super) fn selected(&self) -> &'static str {
            self.l.selected().unwrap().id
        }

        pub(super) fn played(&self) -> Vec<(String, Start)> {
            self.actions
                .iter()
                .filter_map(|a| match a {
                    Action::Play { set, from } => Some((set.clone(), *from)),
                    _ => None,
                })
                .collect()
        }
    }

    /// A state saved just now that this build loads (or `why_not`).
    pub(super) fn saved_place(from: Start, why_not: Option<&'static str>) -> Place {
        Place { from, at: SystemTime::now(), why_not }
    }

    pub(super) fn continuing(set: &str, from: Start) -> Option<Continue> {
        Some(Continue { game: romset::catalogue::find(set).unwrap(), from })
    }

    #[test]
    fn y_on_a_game_s_page_continues_that_game_and_no_other() {
        let mut r = Rig::new(&SET, &["stcc"]);
        r.cont = continuing("hotd", Start::Resume);
        r.l.open_page(page::Level::Main);
        r.press(1, Nav::Up);
        assert!(r.l.page.is_some() && r.selected() != "hotd");
        r.actions.clear();
        r.press(1, Nav::Continue);
        assert!(r.played().is_empty(), "{:?}", r.played());
        assert!(!r.shows("Continue"));
        // (This version's own place, though another game was played last.)
        let game = r.selected();
        r.l.places.insert(game, saved_place(Start::Resume, None));
        r.press(1, Nav::Continue);
        assert_eq!(r.played(), [(game.to_string(), Start::Resume)]);
    }

    #[test]
    fn the_symbols_the_launcher_draws_have_glyphs() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        // Fonts take effect with the first frame.
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        for (family, chars) in [(theme::bold(), "←→↑↓·…"), (theme::semibold(), "·…"), (FontFamily::Proportional, "·…")]
        {
            let font = FontId::new(18.0, family);
            for c in chars.chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyph(&font, c)), "no glyph for {c}");
            }
        }
    }

    #[test]
    fn y_goes_back_to_the_last_game_at_its_latest_state() {
        let mut r = Rig::new(&SET, &["stcc"]);
        r.press(2, Nav::Right);
        assert_ne!(r.selected(), "stcc");
        r.press(1, Nav::Continue);
        assert!(r.played().is_empty(), "nothing to continue");
        r.cont = continuing("stcc", Start::Slot(2));
        r.press(1, Nav::Continue);
        assert_eq!(r.played(), [("stcc".to_string(), Start::Slot(2))], "not the game selected");
        r.key(egui::Key::C);
        assert_eq!(r.played().len(), 2, "the keyboard's C does the same");
    }

    /// Every return from a game sets the same games again: no cover is read
    /// again for it, only after a change of games or a scan.
    #[test]
    fn the_same_games_again_read_no_cover() {
        let mut r = Rig::new(&SET, &[]);
        r.frame(&[], Vec::new());
        let before = r.l.covers.changes();
        r.l.set_games(&games(&SET), &[]);
        assert_eq!(r.l.covers.changes(), before);
        r.l.rescanned();
        assert_eq!(r.l.covers.changes(), before + 1);
        r.l.set_games(&games(&["hotd"]), &[]);
        assert_eq!(r.l.covers.changes(), before + 2);
    }

    /// Nothing under a game's page can take the focus kept for the home
    /// screen, so it must not keep the frames coming.
    #[test]
    fn an_open_page_at_rest_asks_for_no_frames() {
        let mut r = Rig::new(&SET, &[]);
        r.l.open_page(page::Level::Main);
        r.l.set_games(&games(&SET), &[]);
        r.l.open_page(page::Level::Main);
        r.press(1, Nav::Down);
        assert!(!r.l.animating());
    }

    #[test]
    fn start_opens_the_settings_and_esc_or_start_close_them() {
        let mut r = Rig::new(&SET, &[]);
        r.press(1, Nav::Start);
        assert!(r.actions.iter().any(|a| matches!(a, Action::Settings)));
        r.actions.clear();
        // With the menu open the launcher takes nothing but the way out.
        r.menu_open = true;
        let at = r.selected();
        r.press(3, Nav::Right);
        assert_eq!(r.selected(), at);
        r.press(1, Nav::Start);
        assert!(r.actions.iter().any(|a| matches!(a, Action::CloseSettings)));
        r.actions.clear();
        r.key(egui::Key::Escape);
        assert!(r.actions.iter().any(|a| matches!(a, Action::CloseSettings)));
        // Tab opens them from the keyboard.
        r.actions.clear();
        r.menu_open = false;
        r.key(egui::Key::Tab);
        assert!(r.actions.iter().any(|a| matches!(a, Action::Settings)));
        // And the hint bar says so.
        r.actions.clear();
        r.frame(&[], Vec::new());
        assert!(r.shows("Settings"), "{:?}", r.texts());
        // Esc on the home screen asks to quit.
        assert!(r.shows("Quit"), "{:?}", r.texts());
        r.key(egui::Key::Escape);
        assert!(r.actions.iter().any(|a| matches!(a, Action::AskQuit)), "{:?}", r.actions.len());
    }

    #[test]
    fn b_asks_to_quit_and_a_held_esc_asks_once() {
        let asks = |r: &Rig| r.actions.iter().filter(|a| matches!(a, Action::AskQuit)).count();
        let esc = |repeat| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Default::default(),
        };
        // (With no games the start page asks: `pages::start`.)
        let mut r = Rig::new(&SET[..], &[]);
        r.press(1, Nav::Back);
        assert_eq!(asks(&r), 1);
        r.frame(&[], vec![esc(false)]);
        for _ in 0..4 {
            r.frame(&[], vec![esc(true)]);
        }
        assert_eq!(asks(&r), 2);
    }

    #[test]
    fn text_is_never_under_14_points_at_720p() {
        for mode in [ViewMode::Channels, ViewMode::Wall] {
            for cont in [None, continuing("stcc", Start::Resume)] {
                let mut r = Rig::new(&SET, &["stcc"]);
                r.cont = cont;
                r.l.set_mode(mode);
                for _ in 0..3 {
                    r.frame(&[], Vec::new());
                }
                let small: Vec<_> = r.texts().into_iter().filter(|(_, size)| *size < 13.99).collect();
                assert!(small.is_empty(), "{mode:?}: {small:?}");
                assert!(r.texts().len() > 10, "{mode:?}");
            }
        }
    }

    #[test]
    fn only_the_games_there_are_listed() {
        let mut r = Rig::new(&["hotd", "vcop", "topskatr"], &["hotd"]);
        assert_eq!(r.l.counts(), (3, 3));
        r.l.set_games(&games(&["hotd"]), &[]);
        assert_eq!(r.l.counts(), (1, 1));
        assert!(!r.l.view_list().iter().any(|g| g.id == "vcop"));
    }

    #[test]
    fn the_selection_survives_the_list_changing() {
        let mut r = Rig::new(&SET, &[]);
        r.l.select_set("vf2");
        assert_eq!(r.selected(), "vf2");
        let recent = vec!["hotd".to_string()];
        r.l.set_games(&games(&SET), &recent);
        assert_eq!(r.selected(), "vf2", "kept");
        r.l.set_games(&games(&["hotd", "doa"]), &recent);
        assert_eq!(r.selected(), "hotd", "else the first: the one played last");
    }

    #[test]
    fn posters_blur_to_a_small_copy() {
        let mut pixels = vec![Color32::from_rgb(200, 0, 0); 40 * 60 / 2];
        pixels.extend(vec![Color32::from_rgb(0, 0, 200); 40 * 60 / 2]);
        let img = egui::ColorImage::new([40, 60], pixels);
        let blur = blur_image(&img);
        assert_eq!(blur.width(), 24);
        assert_eq!(blur.height(), 36, "the poster's shape");
        assert!(blur.pixels[0].r() > 150 && blur.pixels[0].b() < 50, "red at the top");
        assert!(blur.pixels.last().unwrap().b() > 150, "blue at the foot");
    }

    #[test]
    fn layout_fits_every_shape() {
        for (w, h) in
            [(1280.0, 720.0), (1920.0, 1080.0), (3440.0, 1440.0), (1024.0, 768.0), (1920.0, 1200.0), (800.0, 600.0)]
        {
            let s = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let l = layout(s);
            assert!(l.u >= theme::MIN_SCALE);
            assert!(s.contains_rect(l.hero()));
        }
        // At the design size one point per design point.
        assert_eq!(layout(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))).u, 1.0);
    }

    /// Headless: both views at 1080p, 4K (2x), ultrawide, 4:3 and small,
    /// the animations settling, and the keyboard moving it.
    #[test]
    fn draws_headless() {
        for mode in [ViewMode::Channels, ViewMode::Wall] {
            for (size, ppp) in [
                (vec2(1920.0, 1080.0), 1.0),
                (vec2(3840.0, 2160.0), 2.0),
                (vec2(3440.0, 1440.0), 1.0),
                (vec2(1024.0, 768.0), 1.0),
                (vec2(800.0, 600.0), 1.0),
            ] {
                let mut r = Rig::new(&SET, &["stcc"]);
                r.size = size / ppp;
                r.cont = continuing("stcc", Start::Slot(1));
                r.l.set_mode(mode);
                let before = r.selected();
                for _ in 0..12 {
                    r.frame(&[], Vec::new());
                }
                r.key(egui::Key::ArrowRight);
                for _ in 0..60 {
                    r.frame(&[], Vec::new());
                }
                assert!(!r.l.animating(), "{mode:?} {size:?}: settled");
                assert!(r.selected() != before, "{mode:?} {size:?}: the key moved it");
            }
        }
    }

    fn versions(r: &Rig) -> Vec<&'static str> {
        let card = r.l.card().unwrap();
        r.l.versions_of(card).iter().map(|g| g.id).collect()
    }

    fn chosen(r: &Rig) -> Vec<(String, String)> {
        r.actions
            .iter()
            .filter_map(|a| match a {
                Action::Version { title, set } => Some((title.clone(), set.clone())),
                _ => None,
            })
            .collect()
    }

    /// Select the card `id`, by stepping to it.
    fn go_to(r: &mut Rig, id: &str) {
        while r.l.card().unwrap().id != id {
            r.press(1, Nav::Right);
        }
    }

    #[test]
    fn a_title_with_versions_is_one_card_and_lists_what_is_installed() {
        let mut r = Rig::new(&["topskatr", "topskatrj", "topskatru", "hotd", "vcopa"], &[]);
        // vcopa's title (vcop) is not here, so it stands alone; topskatr's versions are one card.
        let mut cards: Vec<&str> = r.l.view_list().iter().map(|g| g.id).collect();
        cards.sort();
        assert_eq!(cards, ["hotd", "topskatr", "vcopa"]);
        assert_eq!(r.l.counts().1, 3);
        go_to(&mut r, "topskatr");
        assert_eq!(versions(&r), ["topskatr", "topskatrj", "topskatru"], "the title first");
        assert_eq!(r.selected(), "topskatr");
    }

    /// Model 3 sets sit beside the Model 2 games through the same paths: a card a
    /// title (its versions under it), the board among the Library's filters, its
    /// facts naming the board, and Play asking for the set (`main.rs` hands it to its
    /// session).
    #[test]
    fn model3_titles_list_beside_model2_and_play() {
        let mut r = Rig::new(&["hotd", "vcop", "vf3a", "vf3c", "von2", "von2a"], &[]);
        assert_eq!(r.l.counts().1, 4, "vf3c and von2a are versions");
        assert_eq!(r.l.boards, BoardFamily::ALL);
        go_to(&mut r, "vf3a");
        assert_eq!(versions(&r), ["vf3a", "vf3c"]);
        assert!(r.l.selected_game().is_none(), "no Model 2 game behind it");
        assert!(wall::facts(&r.l.version().unwrap()).starts_with("Model 3"));
        r.l.apply(Click::Play, &view(None, false), &mut r.actions);
        assert_eq!(r.played(), [("vf3a".to_string(), Start::New)]);
    }

    /// An experimental set is listed only when given (`library::shown`), its facts
    /// saying so; one played last and hidden brings nothing forward.
    #[test]
    fn experimental_sets_are_marked_and_hidden_ones_leave_no_trace() {
        let ids = ["hotd", "vf3a", "von2", "vs2", "vs298"];
        let all = games(&ids);
        let mut r = Rig::new(&ids, &[]);
        assert_eq!(r.l.counts().1, 4);
        let von2 = romset::catalogue::find("von2").unwrap();
        assert!(wall::facts(&von2).ends_with(EXPERIMENTAL));
        let vf3a = romset::catalogue::find("vf3a").unwrap();
        assert!(!wall::facts(&vf3a).contains(EXPERIMENTAL));
        r.l.set_games(&library::shown(&all, false), &["vs298".to_string(), "von2".to_string()]);
        assert_eq!(r.l.counts().1, 3);
        assert!(!r.l.chips.contains(&Filter::Recent), "nothing listed was played");
        let vs2 = romset::catalogue::find("vs2").unwrap();
        assert_eq!(r.l.versions_of(vs2).iter().map(|g| g.id).collect::<Vec<_>>(), ["vs2"]);
    }

    #[test]
    fn a_choice_is_remembered_and_a_missing_one_falls_back_to_the_title() {
        let mut r = Rig::new(&["srallyc", "srallycb"], &[]);
        let b = romset::catalogue::find("srallycb").unwrap();
        r.l.apply(Click::SetVersion(b), &view(None, false), &mut r.actions);
        assert_eq!(r.selected(), "srallycb");
        assert_eq!(chosen(&r), [("srallyc".to_string(), "srallycb".to_string())]);
        // The settings give it back after a restart (the launcher is built afresh).
        let mut again = Launcher { lan_off: true, ..Default::default() };
        let saved = BTreeMap::from([("srallyc".to_string(), "srallycb".to_string())]);
        again.set_versions(&saved);
        again.set_games(&games(&["srallyc", "srallycb"]), &[]);
        assert_eq!(again.selected().unwrap().id, "srallycb");
        // A choice that is no longer installed falls back to the title.
        again.set_games(&games(&["srallyc"]), &[]);
        assert_eq!(again.selected().unwrap().id, "srallyc");
    }

    #[test]
    fn a_variant_played_last_brings_its_card_forward_and_is_selected_again() {
        let mut ids = SET.to_vec();
        ids.push("topskatrj");
        let mut r = Rig::new(&ids, &["topskatrj"]);
        // The card of its title is the one opened on.
        assert_eq!(r.l.card().unwrap().id, "topskatr");
        // Coming back to the launcher from the game selects that version.
        r.l.select_set("topskatrj");
        assert_eq!(r.selected(), "topskatrj");
        // The quick resume names the version.
        let c = library::quick_resume(&r.l.all, &r.l.recent, |_| Vec::new()).unwrap();
        assert_eq!(c.game.id, "topskatrj");
    }
}

#[cfg(test)]
mod cue_tests {
    use super::*;

    #[test]
    fn a_press_sounds_by_what_it_did() {
        let at = |place, game| Heard {
            place,
            game: Some(game),
            filter: Filter::All,
            boards: (0, None),
            page: false,
            row: (0, 0),
            refused: false,
        };
        let here = at(Section::Channels, "vf2");
        let cue = |is, navs: &[Nav]| cue_of(here, is, navs, &[]);
        assert_eq!(cue(here, &[]), None, "nothing pressed, nothing heard");
        assert_eq!(cue(at(Section::Channels, "doa"), &[Nav::Right]), Some(Cue::Move));
        assert_eq!(cue(here, &[Nav::Right]), Some(Cue::End), "nowhere to go");
        assert_eq!(cue(at(Section::Wall, "vf2"), &[Nav::NextGroup]), Some(Cue::Section));
        assert_eq!(cue(Heard { page: true, ..here }, &[Nav::Accept]), Some(Cue::Select));
        assert_eq!(cue_of(Heard { page: true, ..here }, here, &[Nav::Back], &[]), Some(Cue::Back));
        assert_eq!(cue(here, &[Nav::Accept]), Some(Cue::Select));
        // The pointer: a game chosen with no press still answers.
        assert_eq!(cue(at(Section::Channels, "doa"), &[]), Some(Cue::Move));
    }
}
