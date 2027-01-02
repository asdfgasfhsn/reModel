//! The settings screen: seven sections on the settings kit ([`crate::kit`]),
//! opened by the launcher's Settings and by the Esc menu's. A section builds
//! its groups each frame from the settings and says what each row does; this
//! module shows the page and applies what the player did. The sections draw
//! nothing themselves (docs/ui-kit.md).
//!
//! The Esc menu is the kit's side panel, from here too ([`Panel`]): it is
//! drawn and driven as the settings screen is, and its Picture style and
//! Volume are the settings' own rows.
//!
//! The menu's old Picture page and its Advanced page
//! ([`menu::Page::Picture`], [`menu::Page::Advanced`]) repeat rows of the
//! Picture, Screen and Speed sections: they are how the picture is tuned over
//! the game until the live dock takes over, and go away with it (stage K5).
//! A setting's one home is its row here.

mod beside;
pub(crate) mod controls;
mod esc;
mod find;
pub mod first_look;
mod game;
mod picture;
mod save;
#[cfg(test)]
mod save_tests;
mod screen;
pub mod sight;
pub use beside::Opened;
mod sound;
mod speed;
pub mod start;
mod system;
#[cfg(test)]
mod tests;
mod tune;
#[cfg(test)]
pub use tests::{gallery_screens, stopped_panel};

use crate::joy::source::Id;
use crate::joy::{Joy, Notice};
use crate::kit::poster;
use crate::kit::spec::Scope as Scoping;
use crate::kit::spec::{Control, Entry, Group, Layout, Over, Page, Question, Row, Screen, Slider, Tab, Toast};
use crate::kit::{Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use crate::menu::{self, Action, PictureState, Prefs, View};
use crate::settings::{GameSettings, Preset, Settings, Source as From, KEYS, PRESET_KEYS};
use crate::tooslow::Slow;
use controls::{Controls, Outcome, Rumble};
use romset::bindings::Capture;
use romset::scopes::Scope;
use romset::Bindings;
use std::time::Instant;
use tune::Tune;

use crate::thumbs::Thumbs;
pub use esc::Panel;
pub(crate) use esc::PHOTO;
use find::{Find, Found};
use save::Todo;

/// The pages of the two places: Settings (reModel and this machine) and Game
/// settings (one game).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    /// A game's first chapter.
    Cabinet,
    /// Settings' Picture; a game's "Picture and sound".
    #[default]
    Picture,
    /// Settings' Display; a game's "Speed".
    Display,
    Controls,
    Sound,
    System,
    Cheats,
    Players,
}

impl Section {
    /// Settings' pages.
    pub const SETTINGS: [Section; 5] =
        [Section::Picture, Section::Display, Section::Controls, Section::Sound, Section::System];

    /// Game settings' chapters.
    pub const GAME: [Section; 6] =
        [Section::Cabinet, Section::Picture, Section::Display, Section::Controls, Section::Cheats, Section::Players];

    /// The pages here: Settings' five, or the game's chapters that have
    /// something in them.
    fn shown(view: &View) -> Vec<Section> {
        if view.system.is_some() {
            return Section::SETTINGS.to_vec();
        }
        let show = |s: &Section| match s {
            Section::Cabinet => game::has_cabinet(view),
            Section::Cheats => !view.cheats.is_empty() && view.link.is_none() && !view.running,
            Section::Players => game::has_players(view),
            _ => true,
        };
        Section::GAME.into_iter().filter(show).collect()
    }

    /// The page's name; `game`: as a chapter of Game settings.
    pub fn label(self, game: bool) -> &'static str {
        match self {
            Section::Cabinet => "Cabinet",
            Section::Picture if game => "Picture and sound",
            Section::Picture => "Picture",
            Section::Display if game => "Speed",
            Section::Display => "Display",
            Section::Controls => "Controls",
            Section::Sound => "Sound",
            Section::System => "System",
            Section::Cheats => "Cheats",
            Section::Players => "Players",
        }
    }
}

/// The settings a row stands for.
type Keys = &'static [&'static str];

/// What a section reads to build its groups.
#[derive(Clone, Copy)]
struct Cx<'a> {
    s: &'a GameSettings,
    view: &'a View<'a>,
    /// The player-wide settings (None: no row for it).
    fullscreen: bool,
    overlay: Option<crate::overlay::Setting>,
    vrr: Option<bool>,
    /// Where in the section: Picture's Fine tuning and its tab.
    fine: Option<usize>,
    /// The rows are read for the dock's cells.
    docked: bool,
    /// There is a picture of the running game to show.
    live: bool,
    /// It has been drawn.
    drawn: bool,
    /// The style's close-up, not the whole picture.
    close: bool,
    /// The game in it, where that is not the one being played.
    of: Option<&'static str>,
    /// The player has made a Custom picture.
    mixed: bool,
    /// The screen filters turned off for being too slow.
    slow: &'a [Slow],
    /// The game's own cabinet settings.
    cabinet: &'a crate::cabset::Cabinet,
}

impl Cx<'_> {
    /// Game settings, not Settings.
    fn game(&self) -> bool {
        self.view.system.is_none()
    }

    /// The game shown, and whether it can be played linked.
    fn can_link(&self) -> bool {
        self.view.entry().is_none_or(|e| crate::link::play_for(e.id).is_some())
    }

    /// A game is running, and it is not a link game.
    fn playing_alone(&self) -> bool {
        self.view.playing.is_some() && self.view.link.is_none()
    }

    /// The game's picture style gives the value of one of `keys` (it has no
    /// line of its own).
    fn styled(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        self.s.preset != Preset::Custom && keys.iter().any(|k| PRESET_KEYS.contains(k) && i.origin(k) != From::Default)
    }

    /// The kind's or a board's scope that says one of `keys` (a style's row:
    /// the style alone).
    fn wider(&self, keys: Keys) -> Option<Scope> {
        let i = self.view.inherit?;
        let keys = if keys.first() == Some(&"preset") { &keys[..1] } else { keys };
        keys.iter().find_map(|k| i.wider(k))
    }

    /// The value is the one kept for every game.
    fn kept_for_all(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        keys.first().is_some_and(|k| i.origin(k) == From::AllGames)
    }

    /// The game's own value for any of `keys`.
    fn own(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        match keys {
            // (The style's row is marked for the style alone.)
            ["preset", ..] => i.is_own("preset"),
            _ => keys.iter().any(|k| i.is_own(k)),
        }
    }
}

/// What a row's effect can change.
struct Target<'a, 'p> {
    /// Open the live dock: its tab, the cell to focus, and the row Back
    /// returns to.
    tune: Option<(usize, String, String)>,
    s: &'a mut GameSettings,
    prefs: &'a mut Prefs<'p>,
    actions: &'a mut Vec<Action>,
    /// The style's stash, for choosing Custom again.
    picture: &'a mut PictureState,
    game: Option<&'static romset::Game>,
    /// Whose the style's stash is ([`menu::View::style_owner`]).
    owner: &'static str,
    /// Leave for one of the menu's own pages; Back there returns here.
    goto: Option<menu::Page>,
    /// Open Picture's Fine tuning.
    fine: bool,
    /// Open the crosshairs' settings.
    sight: bool,
    /// Ask before erasing the game's records.
    ask_factory: bool,
    /// A cabinet setting was chosen: its row and choice.
    cab: Option<(&'static str, usize)>,
    /// Open the screen filters' list.
    filters: bool,
    /// A screen filter was chosen (one turned off as too slow is tried
    /// again).
    chose: Option<gpu::Filter>,
    /// Go to one of the side panel's pages, to the settings screen or to
    /// Report a problem.
    panel: Option<Panel>,
    settings: bool,
    system: bool,
    /// The settings screen on Controls, from the panel's Help.
    controls: bool,
    /// Ask "Quit reModel?", over the panel.
    quit: bool,
}

impl Target<'_, '_> {
    fn choose_filter(&mut self, f: gpu::Filter) {
        self.s.shader = f;
        self.chose = Some(f);
    }
}

/// What the player did with a row.
enum Did {
    Set(Value),
    Activate,
}

type Act = Box<dyn Fn(&mut Target, &Did)>;

struct Wired {
    id: String,
    keys: Keys,
    act: Act,
}

/// What a section makes of itself: the page's groups and what each row does.
#[derive(Default)]
struct Out {
    page: Page,
    wired: Vec<Wired>,
}

impl Out {
    /// `row`, standing for the settings `keys`, and what `act` does when the
    /// player changes or follows it. A row the game has its own value for is
    /// marked.
    fn row(&mut self, cx: &Cx, mut row: Row, keys: Keys, act: impl Fn(&mut Target, &Did) + 'static) -> Entry {
        if !keys.is_empty() && row.unavailable.is_none() {
            row.scope = Scoping::PerGame;
            // The mark and the line name the place the value comes from.
            let place = if cx.own(keys) { Some("This game".to_string()) } else { cx.wider(keys).map(place_name) };
            row.changed = place;
            // (Over a game's own settings X only ever changes this game.)
            if let Some(i) = cx.view.inherit.filter(|_| row.changed.is_some()) {
                let under = keys.iter().find_map(|k| i.wider(k));
                row.takes = match () {
                    // Its own goes: what lies under it counts again.
                    _ if cx.own(keys) => {
                        let differs = |k: &&str| i.system.get(k) != i.plain.get(k);
                        under
                            .filter(|_| keys.iter().any(differs))
                            .map(|s| format!("Follow {}", place_name(s).to_lowercase()))
                    }
                    _ => Some("Use Settings' value here".to_string()),
                };
            }
        }
        // (A row only a game has follows nothing: there is no line for it.)
        let only_games = keys.iter().all(|k| GAME_ONLY.contains(k));
        if cx.view.inherit.is_some() && !only_games && row.scope_line.is_none() && row.unavailable.is_none() {
            let line = match () {
                _ if cx.own(keys) => format!("Only for {}.", title(cx.view).unwrap_or("this game")),
                _ if cx.wider(keys).is_some() => {
                    format!("Set for {}.", row.changed.as_deref().unwrap_or_default().to_lowercase())
                }
                _ if cx.styled(keys) => "From the picture style.".to_string(),
                _ if cx.kept_for_all(keys) => "Set for every game.".to_string(),
                _ => "Follows Settings.".to_string(),
            };
            row.scope_line = Some(line);
        }
        // A game's sheet says it beside the name.
        if let Some(game) = title(cx.view).filter(|_| cx.view.inherit.is_some()) {
            // (Coins are the cabinet's: Settings has no such row.)
            let coins = keys == ["free_play"];
            let follows = keys.iter().any(|k| !GAME_ONLY.contains(k)) || cx.own(keys);
            if !keys.is_empty() && !coins && follows && row.unavailable.is_none() {
                row.beside = Some(match () {
                    _ if cx.own(keys) => (true, format!("Only for {game}")),
                    _ => match cx.wider(keys) {
                        Some(place) => (true, format!("Set for {}", place_name(place).to_lowercase())),
                        None => (false, "Follows Settings".to_string()),
                    },
                });
            }
        }
        self.wired.push(Wired { id: row.id.clone(), keys, act: Box::new(act) });
        Entry::Row(row)
    }

    /// One of `options` by name: a Switch of two, a Stepper of up to six, a
    /// List of more or of longer names.
    #[allow(clippy::too_many_arguments)]
    fn pick<T: Clone + PartialEq + 'static>(
        &mut self,
        cx: &Cx,
        (id, name): (&str, &str),
        keys: Keys,
        options: Vec<(T, String)>,
        current: &T,
        help: &str,
        set: impl Fn(&mut Target, T) + 'static,
    ) -> Entry {
        let at = options.iter().position(|o| o.0 == *current).unwrap_or(0);
        let names: Vec<String> = options.iter().map(|o| o.1.clone()).collect();
        let short = names.iter().all(|n| n.chars().count() <= crate::kit::limits::CHOICE);
        let control = match names.len() {
            2 if names.concat().chars().count() <= crate::kit::limits::SWITCH_NAMES => {
                Control::Switch { names: [names[0].clone(), names[1].clone()], at }
            }
            3..=6 if short => Control::Stepper { choices: names, at },
            _ => Control::List { choices: names, at },
        };
        self.row(cx, Row::new(id, name, control).help(help), keys, move |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                if let Some(o) = options.get(*i) {
                    set(t, o.0.clone());
                }
            }
        })
    }

    /// Off or On.
    fn switch(
        &mut self,
        cx: &Cx,
        row: (&str, &str),
        keys: Keys,
        on: bool,
        help: &str,
        set: impl Fn(&mut Target, bool) + 'static,
    ) -> Entry {
        let options = vec![(false, "Off".to_string()), (true, "On".to_string())];
        self.pick(cx, row, keys, options, &on, help, set)
    }

    fn slider(
        &mut self,
        cx: &Cx,
        (id, name): (&str, &str),
        keys: Keys,
        slider: Slider,
        help: &str,
        set: impl Fn(&mut Target, f32) + 'static,
    ) -> Entry {
        self.row(cx, Row::new(id, name, Control::Slider(slider)).help(help), keys, move |t, did| {
            if let Did::Set(Value::Number(v)) = did {
                set(t, *v);
            }
        })
    }

    /// A row that can't be changed now: `why` in place of its value.
    fn unavailable(&mut self, cx: &Cx, (id, name): (&str, &str), keys: Keys, why: &str, help: &str) -> Entry {
        let row = Row::new(id, name, Control::Nothing).unavailable(why).help(help);
        self.row(cx, row, keys, |_, _| {})
    }

    /// A row that opens one of the menu's own pages.
    fn goto(&mut self, cx: &Cx, row: Row, page: menu::Page) -> Entry {
        self.row(cx, row, &[], move |t, did| {
            if matches!(did, Did::Activate) {
                t.goto = Some(page);
            }
        })
    }

    fn group(&mut self, title: &str, entries: Vec<Entry>) {
        if !entries.is_empty() {
            self.page.groups.push(Group::new(title, entries));
        }
    }

    /// A line under every setting's help that has none of its own (the games
    /// that keep their own values).
    fn note(&mut self, note: &str) {
        for group in &mut self.page.groups {
            for entry in &mut group.entries {
                if let Entry::Row(row) = entry {
                    // (A row no game can set has nothing to say of games.)
                    let setting = !matches!(row.control, Control::Link { .. } | Control::Info { .. })
                        && row.scope != Scoping::EveryGame;
                    if setting && row.scope_line.is_none() && row.unavailable.is_none() {
                        row.scope_line = Some(note.to_string());
                    }
                }
            }
        }
    }
}

/// The settings Settings has no row for: a game's alone.
const GAME_ONLY: [&str; 10] = [
    "pack",
    "trigger_flash",
    "gun_border",
    "gun_border_width",
    "gun_border_light",
    "side_panels",
    "link_layout",
    "link_audio",
    "link_pack",
    "net_delay",
];

/// How the mark names a kind's or a board's scope.
fn place_name(scope: Scope) -> String {
    match scope {
        Scope::Cabinet(c) => {
            let mut n = c.name().chars();
            let first: String = n.next().into_iter().flat_map(char::to_uppercase).collect();
            format!("{first}{} games", n.as_str())
        }
        _ => "Games like this".to_string(),
    }
}

/// The settings a row of the page stands for: a section's by what it wired,
/// Controls' by its id.
fn keys_of(wired: &[Wired], id: &str, controls: bool) -> Vec<&'static str> {
    if !controls {
        return wired.iter().find(|w| w.id == id).map(|w| w.keys.to_vec()).unwrap_or_default();
    }
    let key = controls::TUNED.iter().find(|k| **k == id);
    let mut keys: Vec<&'static str> = key.into_iter().copied().collect();
    // (Custom takes its rates along.)
    if id == "steer_feel" {
        keys.extend(["steer_turn", "steer_back"]);
    }
    keys
}

/// The row `id` of a page.
fn row_of<'a>(screen: &'a Screen, id: &str) -> Option<&'a Row> {
    settings_rows(screen).into_iter().find(|r| r.id == id)
}

/// The rows of the settings screen's page, or the live dock's cells.
fn settings_rows(screen: &Screen) -> Vec<&Row> {
    match &screen.layout {
        Layout::Page(p) => p
            .groups
            .iter()
            .flat_map(|g| &g.entries)
            .filter_map(|e| match e {
                Entry::Row(r) => Some(r),
                _ => None,
            })
            .collect(),
        Layout::Dock(d) => d.cells.iter().collect(),
        _ => Vec::new(),
    }
}

/// Where to go when the settings screen is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Back,
    /// From the Esc panel to the settings screen, or to Report a problem.
    Settings,
    /// From the Esc panel to Settings, reModel's own.
    System,
    /// From the panel's Help to the game's Controls.
    Controls,
    /// One of the menu's own pages, to come back from.
    To(menu::Page),
    /// The controller check, to come back from.
    Check,
}

/// What the Controls section works on, besides the settings.
pub struct Devices<'a> {
    pub joy: &'a mut Joy,
    /// The game's bindings (None: the page is about every game).
    pub bindings: Option<&'a mut Bindings>,
}

/// The running game's picture with the settings as they are: the player
/// draws it into a texture while a page shows it.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub texture: egui::TextureId,
    /// The game's picture in the texture, and its width over its height.
    pub uv: egui::Rect,
    pub aspect: f32,
}

/// The kit's handle for [`Live`].
pub(crate) const LIVE: u64 = 1;

struct Held {
    keys: Vec<&'static str>,
    values: GameSettings,
}

/// The pad's View on the settings screen: it is Undo, so it acts when let go,
/// and not at all if anything else was pressed meanwhile (with Start it is the
/// menu's chord).
#[derive(Default)]
pub struct ViewTap(bool);

impl ViewTap {
    /// `nav`, which the pad's `event` made, with View held back until then.
    pub fn take(&mut self, event: crate::pad::Event, nav: Option<Nav>) -> Option<Nav> {
        use crate::pad::Event;
        match event {
            Event::Pressed(b) => self.0 = b == gilrs::Button::Select,
            Event::Released(gilrs::Button::Select) if std::mem::take(&mut self.0) => return Some(Nav::View),
            _ => {}
        }
        nav.filter(|n| *n != Nav::View)
    }

    /// What the pad's `event` asks of the menu, by `pad`: on the settings
    /// screen (`on_pages`) View is Undo. Both boards' players ask it here.
    pub fn nav(
        &mut self,
        pad: &mut crate::pad::PadNav,
        event: crate::pad::Event,
        now: std::time::Instant,
        on_pages: bool,
    ) -> Option<Nav> {
        let nav = pad.event(event, now);
        match on_pages {
            true => self.take(event, nav),
            false => nav,
        }
    }
}

/// The settings screen and where the player is in it.
#[derive(Default)]
pub struct Pages {
    /// The page stands under the launcher's header, and the last one drawn
    /// there, to be seen leaving.
    below: bool,
    ghost: Option<Screen>,
    kit: Kit,
    /// The player's wheel force: the screens show it and the game drives it.
    pub wheel: crate::wheel_force::Force,
    /// Time passed on a test's clock.
    #[cfg(test)]
    skew: std::time::Duration,
    section: Section,
    /// The side panel's page that shows, in the settings screen's place.
    panel: Option<Panel>,
    /// The slot whose list is open, and the save slots' thumbnails.
    slot: Option<u8>,
    thumbs: Thumbs,
    /// The row the panel opens on next, when it isn't the first.
    returning: Option<&'static str>,
    /// The panel's page and row to show again once the screen it opened is
    /// left.
    back_on: Option<(Panel, &'static str)>,
    /// Devices that wait to be set up, as the menu has them.
    pub waiting: Option<u32>,
    /// The kinds of cabinet among the games found, each by the game that
    /// stands for it, and how many games that was made from.
    kinds: (Vec<&'static romset::Game>, Vec<&'static str>),
    /// The kind Settings > Controls was set to, and the kind last played.
    kind: Option<romset::Cabinet>,
    last_kind: Option<romset::Cabinet>,
    /// Picture's Fine tuning is open, on this tab.
    fine: Option<usize>,
    /// The section the crosshairs' page was opened from.
    sight_from: Option<Section>,
    /// The screen filters' list is up.
    filters: bool,
    /// The screen filters turned off for this run as too slow.
    slow: Vec<Slow>,
    /// Factory settings is asking.
    asking: bool,
    /// The game's cabinet settings: the caller reads and writes them.
    pub cabinet: crate::cabset::Cabinet,
    /// A change to them is asking, the first time.
    cab_ask: Option<(&'static str, usize)>,
    /// "Quit reModel?" is up.
    quitting: bool,
    /// The pad's presses for the next frame, each with whether it repeats.
    pad: Vec<(Nav, bool)>,
    controls: Controls,
    /// The bindings Controls shows with no game.
    stand_in: Option<Bindings>,
    /// What was pressed while Controls waits for an input, for the next frame.
    caught: Vec<(Option<Id>, Capture)>,
    /// Since when B is held in such a wait: let go soon, it is the input
    /// itself; held, it cancels (the kit's).
    back: Option<Instant>,
    /// A setting was changed: Controls looks up again where each is set.
    stale: bool,
    /// The section the player last went to.
    chosen: Section,
    /// The chapter of Game settings last gone to.
    chapter: Option<Section>,
    toasts: Vec<Toast>,
    /// The device pictures drawn so far (None: it would not load).
    /// (By art, and by whether it is the printed look's.)
    art: std::collections::HashMap<(crate::figure::Art, bool), Option<egui::TextureHandle>>,
    /// The settings changed that are kept for the game's kind of cabinet
    /// (the others are the game's own): the caller takes them.
    pub kept: Vec<&'static str>,
    /// The settings the player took back, and where from: the caller takes
    /// them too.
    pub dropped: Vec<(Scope, &'static str)>,
    /// What a slider of Controls is being dragged to: the caller sees it, and
    /// saves it, once it is let go.
    held: Option<Held>,
    /// The devices' file is to be saved, likewise.
    save_devices: bool,
    /// Drawn as it is, for a picture: nothing is read, measured or changed.
    pub still: bool,
    /// The row with focus in the last frame.
    focused: Option<String>,
    /// The game's picture, if one is running behind the screen.
    pub live: Option<Live>,
    /// A game is running whose picture can be had, if a page asks.
    pub has_game: bool,
    /// Its name, where it is not being played (the launcher's preview).
    pub shown_game: Option<&'static str>,
    /// The game being played has a style of its own, so its picture is not
    /// the one Settings is on.
    pub own_style: bool,
    /// The player has made a Custom picture, to choose again.
    mixed: bool,
    /// The page shown has room for it.
    room: bool,
    find: Option<Find>,
    todo: Option<Todo>,
    /// What `undo` would take back, as the dock's tab line names it.
    undo_of: &'static str,
    /// What the last save or removal did, for Undo.
    undo: Vec<crate::settings::scoped::Saved>,
    /// The poster of the game whose settings are up, from the launcher.
    pub sheet_art: Option<poster::Tile>,
    /// The game's page the settings were opened from, from the launcher.
    pub opened_from: Option<beside::Opened>,
    /// An event a test hands the screen.
    #[cfg(test)]
    replay: Option<Event>,
    /// What Controls said it removed, for the toast with Undo.
    removed_text: Option<String>,
    /// The live dock, when tuning over the game.
    tune: Option<Tune>,
    /// LT and RT are down (the dock tells a tap from a hold).
    pub triggers: [bool; 2],
    /// View put a value of the dock back this frame.
    taken_back: bool,
    /// The search lists the pages' own rows alone (their tests).
    #[cfg(test)]
    pages_only: bool,
}

impl Pages {
    /// The pad's presses, as they come from the pad, for the next
    /// [`Pages::show`].
    pub fn feed(&mut self, pad: &[(Nav, bool)]) {
        self.pad = pad.to_vec();
    }

    /// Open on `section`, the hint bar naming the pad's buttons or the keys.
    pub fn open(&mut self, section: Section, pad: bool) {
        self.section = section;
        self.tune = None;
        (self.panel, self.slot) = (None, None);
        (self.fine, self.filters) = (None, false);
        (self.asking, self.quitting) = (false, false);
        self.controls.fresh();
        self.kind = None;
        (self.stand_in, self.stale) = (None, true);
        self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
    }

    /// The games found, and the kind of the one last played: what Settings >
    /// Controls offers and starts on.
    pub fn offer_kinds(&mut self, games: &[&'static romset::Game], last: Option<romset::Cabinet>) {
        if !self.kinds.1.iter().copied().eq(games.iter().map(|g| g.id)) {
            self.kinds = (controls::kinds_of(games), games.iter().map(|g| g.id).collect());
        }
        self.last_kind = last;
    }

    /// The game that stands for the kind Settings > Controls shows.
    pub fn controls_game(&self) -> &'static romset::Game {
        let want = self.kind.or(self.last_kind).unwrap_or(controls::STAND_IN);
        let found = self.kinds.0.iter().find(|g| g.cabinet == want).or(self.kinds.0.first());
        found.copied().unwrap_or(&romset::games::DAYTONA)
    }

    /// Settings > Controls is about `kind`.
    pub fn set_controls_kind(&mut self, kind: romset::Cabinet) {
        self.kind = Some(kind);
    }

    /// Controls, on a device's tab.
    pub fn show_device_tab(&mut self, tab: controls::DeviceTab) {
        self.controls.show_tab(tab);
    }

    /// The kind Settings > Controls shows.
    pub fn controls_kind(&self) -> romset::Cabinet {
        self.controls_game().cabinet
    }

    /// The Esc panel is what shows: as it was left, or with `fresh` (the menu
    /// just opened) from its first row.
    pub fn show_panel(&mut self, fresh: bool, pad: bool) {
        if fresh {
            self.tune = None;
            (self.panel, self.slot, self.quitting) = (Some(Panel::Esc), None, false);
            self.back_on = None;
            self.kit.focus(self.returning.take().unwrap_or(esc::RESUME));
            self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
        }
        // Back from a screen one of the panel's pages opened: that page.
        if self.panel.is_none() {
            if let Some((panel, row)) = self.back_on.take() {
                self.panel = Some(panel);
                self.kit.focus(row);
            }
        }
        self.panel.get_or_insert(Panel::Esc);
    }

    /// The panel about to open has its focus on `row`, not the first.
    pub fn return_to(&mut self, row: &'static str) {
        self.returning = Some(row);
    }

    /// `filter` was too slow: it stays off until it is chosen again.
    pub fn turn_off_slow(&mut self, slow: Slow) {
        self.slow.retain(|s| s.filter != slow.filter);
        self.slow.push(slow);
    }

    /// Whether `filter` was turned off as too slow.
    pub fn is_slow(&self, filter: gpu::Filter) -> bool {
        self.slow.iter().any(|s| s.filter == filter)
    }

    /// The row with the focus, and a row's place on the screen.
    #[cfg(test)]
    pub fn focused_id(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    #[cfg(test)]
    pub fn row_rect(&self, id: &str) -> Option<egui::Rect> {
        self.kit.row_rect(id)
    }

    #[cfg(test)]
    pub fn has_thumb(&self, slot: u8) -> bool {
        self.thumbs.get(slot).is_some()
    }

    /// The side panel's page that shows, if one does.
    pub fn panel(&self) -> Option<Panel> {
        self.panel
    }

    /// The picture of the state just saved to `slot`, for the slots' page.
    pub fn fresh_thumb(&mut self, game: &str, slot: u8, size: [usize; 2], rgba: Vec<u8>) {
        self.thumbs.fresh(game, slot, size, rgba);
    }

    #[cfg(test)]
    pub fn controls_tab(&mut self, tab: usize) {
        self.controls.open_tab(tab);
    }

    #[cfg(test)]
    pub fn on(&self) -> (Section, bool, Option<&str>) {
        (self.section, self.kit.has_toast(controls::NOTICE), self.focused.as_deref())
    }

    #[cfg(test)]
    pub fn texture(&self, art: crate::figure::Art) -> Option<egui::TextureId> {
        self.art.get(&(art, crate::look::printed()))?.as_ref().map(|t| t.id())
    }

    #[cfg(test)]
    pub fn focus(&mut self, id: &str) {
        self.kit.focus(id);
    }

    /// A slider is being dragged: what it changes is not to be saved yet.
    pub fn dragging(&self) -> bool {
        self.kit.dragging()
    }

    /// Controls holds back `values` of `keys` for a slider being dragged.
    #[cfg(test)]
    pub fn hold_back(&mut self, keys: Vec<&'static str>, values: GameSettings) {
        self.held = Some(Held { keys, values });
    }

    #[cfg(test)]
    pub fn hold_slider(&mut self, id: &str) {
        self.kit.hold_slider(id);
    }

    #[cfg(test)]
    pub fn on_controls_tab(&self) -> usize {
        self.controls.open_on()
    }

    /// Ask "Quit reModel?" over the launcher, which shows underneath.
    pub fn ask_quit(&mut self, pad: bool) {
        self.open(Section::System, pad);
        self.quitting = true;
    }

    /// It asks that over the launcher (over the panel, the game's menu is up).
    pub fn quitting(&self) -> bool {
        self.quitting && self.panel.is_none()
    }

    /// The launcher's header stands over the page: see
    /// [`crate::kit::Kit::set_below_header`].
    /// The settings up are the ones the game's screen stands beside.
    pub fn shows_screen(&self) -> bool {
        self.section == Section::Picture
    }

    pub fn set_below_header(&mut self, at: Option<f32>) {
        self.below = at.is_some();
        self.kit.set_below_header(at);
    }

    /// Draw the page that was left, `at` across, on its way out.
    pub fn show_leaving(&mut self, ctx: &egui::Context, at: f32) {
        let Some(screen) = &self.ghost else { return };
        self.kit.set_below_header(Some(at));
        self.kit.set_leaving(true);
        self.kit.show(ctx, screen, &Input::default());
        self.kit.set_leaving(false);
        ctx.request_repaint();
    }

    /// The page that was left is gone from the window.
    pub fn drop_leaving(&mut self) {
        if self.ghost.take().is_some() {
            self.kit.hide();
        }
    }

    /// The screen is put away (and [`Pages::show`] not run again until it is
    /// opened).
    pub fn hide(&mut self) {
        // (A page still to be seen leaving keeps its focus and scroll.)
        if self.ghost.is_none() {
            self.kit.hide();
        }
        self.wheel.listen(false);
        (self.panel, self.slot) = (None, None);
        self.tune = None;
        self.thumbs.clear();
        self.pad.clear();
        (self.asking, self.quitting) = (false, false);
        self.cab_ask = None;
        self.caught.clear();
        self.back = None;
        self.held = None;
        (self.live, self.has_game, self.shown_game, self.room) = (None, false, None, false);
        (self.find, self.todo) = (None, None);
        self.filters = false;
        self.forget_undo();
    }

    /// What Controls holds back for a slider still being dragged, as if it
    /// had been let go: the values in `settings`, the keys in `kept`. For
    /// the caller to save before [`Pages::hide`]. The devices' own file is
    /// written here.
    pub fn let_go(&mut self, settings: &mut GameSettings, joy: &mut Joy) -> bool {
        if std::mem::take(&mut self.save_devices) {
            if let Err(e) = joy.save() {
                eprintln!("warning: the devices could not be saved: {e}");
            }
        }
        let Some(h) = self.held.take() else { return false };
        controls::lend(&h.values, settings);
        self.kept.extend(h.keys);
        true
    }

    /// Nothing is listened for or measured any more (with [`Pages::hide`]).
    pub fn close_devices(&mut self, joy: &mut Joy) {
        self.wheel.listen(false);
        self.controls.close(joy);
    }

    /// Controls waits for an input: keys and presses go to [`Pages::caught`].
    pub fn listens(&self) -> bool {
        self.panel.is_none() && self.section == Section::Controls && self.controls.listens()
    }

    /// Controls has a controller being tried: it listens, and takes nothing.
    pub fn tries(&self) -> bool {
        self.listens() && self.controls.tries()
    }

    pub fn end_try(&mut self) {
        self.controls.end_try();
    }

    /// Controls waits for any gamepad, and keys still work the page.
    pub fn asks_pads(&self) -> bool {
        self.listens() && self.controls.asks_pads()
    }

    /// The input waited for may be a pad's.
    pub fn listens_to_pads(&self) -> bool {
        self.listens() && !self.controls.listens_to_keys()
    }

    /// A key, or an input of the pad `id`, while [`Pages::listens`].
    pub fn caught(&mut self, id: Option<Id>, c: Capture) {
        self.caught.push((id, c));
    }

    /// The pad's B went down, or came up, while [`Pages::listens`]: true if
    /// it was let go soon enough to be the input wanted.
    pub fn back_button(&mut self, down: bool, now: Instant) -> bool {
        if down {
            self.back = Some(now);
            return false;
        }
        self.back.take().is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() < crate::kit::HOLD_BACK)
    }

    /// A device that does nothing yet was used: a toast here, or if the
    /// screen is not up (`shown`) what to say instead. The screen then opens
    /// on the device.
    /// `waiting`: how many there are to set up. (On Controls its card says it.)
    pub fn notice(&mut self, said: &[Notice], waiting: u32, shown: bool) -> Option<String> {
        if said.is_empty() || shown && self.section == Section::Controls {
            return None;
        }
        let toast = self.controls.notice(said, waiting);
        if shown {
            self.toasts.push(toast);
            return None;
        }
        Some(toast.text)
    }

    /// The section the player last went to.
    pub fn chosen(&self) -> Section {
        self.chosen
    }

    /// Where Game settings opens: the chapter it was left on, the first
    /// time the first (one that isn't there for the game gives way).
    pub fn chapter(&self) -> Section {
        self.chapter.unwrap_or(Section::Cabinet)
    }

    /// The same, opened over a running game: the first time on Picture and
    /// sound, which is what one is after there.
    pub fn chapter_in_play(&self) -> Section {
        self.chapter.unwrap_or(Section::Picture)
    }

    /// Whether a device noticed waits to be looked at.
    pub fn has_noticed(&self) -> bool {
        self.controls.has_noticed()
    }

    /// Look up where the settings of Controls are set, if one changed.
    /// `set`: the game the settings are for.
    pub fn refresh(&mut self, settings: &mut Settings, set: Option<&str>) {
        if self.section == Section::Controls && std::mem::take(&mut self.stale) {
            self.controls.kind = Some(self.controls_kind());
            self.controls.refresh(settings, set);
        }
    }

    /// The page shown has the game's picture on it, so it is to be drawn.
    pub fn shows_picture(&self) -> bool {
        self.live.is_some() && self.section == Section::Picture && self.room
    }

    /// A preview is up for the game's picture, so there is to be a texture.
    pub fn wants_picture(&self) -> bool {
        self.has_game && self.room
    }

    /// The style's row has focus (or nothing yet: it is the first).
    fn on_style(&self) -> bool {
        !self.own_style && self.fine.is_none() && self.focused.as_deref().is_none_or(|f| f == "preset")
    }

    /// The picture shown is the style's close-up: beside the arcade original.
    pub fn closeup(&self) -> bool {
        self.shows_picture() && self.on_style()
    }

    /// Every key is the screen's: the caller acts on none.
    pub fn holds_keys(&self) -> bool {
        self.kit.holds_keys()
    }

    /// What the side panel does with `event` itself; false: it is for a row.
    fn panel_event(&mut self, event: &Event, view: &View, actions: &mut Vec<Action>) -> bool {
        match event {
            // (A list of one line is not asked: an empty slot is saved to.)
            Event::Slot(id) => match esc::slot_of(id) {
                Some(n) if view.saves.get(n as usize).and_then(Option::as_ref).is_none() => {
                    actions.push(Action::Save(n));
                }
                slot => self.slot = slot,
            },
            Event::Choose(i) if self.slot.is_some() => {
                let n = self.slot.take().expect("just looked");
                let info = view.saves.get(n as usize).and_then(Option::as_ref);
                actions.extend(esc::slot_list(n, info).1.into_iter().nth(*i));
            }
            Event::Close if self.slot.is_some() => self.slot = None,
            Event::Back if self.panel != Some(Panel::Esc) => {
                let from = if self.panel == Some(Panel::Help) { esc::HELP } else { "slots" };
                self.panel = Some(Panel::Esc);
                self.kit.focus(from);
            }
            // The wheel's force, stopped by its key: On lifts that.
            Event::Set(id, Value::Index(i)) if id == esc::WHEEL => {
                if *i == 1 {
                    self.wheel.resume();
                    self.kit.focus(esc::RESUME);
                }
            }
            // (No search over the panel.)
            Event::Find => {}
            _ => return false,
        }
        true
    }

    /// Open the live dock on `tab` with the cell `on` focused; Back returns to
    /// the row `from`, with Compare on if it opened that way.
    fn open_tune(&mut self, tab: usize, on: &str, from: &str) {
        let tune = Tune::new(tab, from, self.panel.is_none());
        self.tune = Some(tune);
        if !on.is_empty() {
            self.kit.focus(on);
        }
    }

    /// The crosshairs over the game while the dock's tab sets them, above the
    /// dock.
    fn show_sights(&self, ctx: &egui::Context, settings: &GameSettings, view: &View) {
        let picture = view.picture.filter(|_| self.tune.as_ref().is_some_and(|t| t.tab == tune::SIGHT));
        if let Some((picture, sights)) = picture.zip(sight::sample(settings, view)) {
            sights.sample_over(ctx, picture);
        }
    }

    /// What the live dock does with `event` itself; false: it is for a row.
    fn tune_event(&mut self, event: &Event, view: &View, picture: &mut PictureState) -> bool {
        let Some(t) = &mut self.tune else { return false };
        match event {
            Event::SubTab(i) => t.tab = *i,
            Event::DockHidden(hidden) => t.hidden = *hidden,
            Event::Compare(_) if view.link.is_some() => {
                let text = "No Compare in link play: it would draw the game twice.".to_string();
                self.toasts.push(Toast { id: "compare".into(), word: "Compare:".into(), text, button: None });
            }
            Event::Compare(None) => t.compare = !t.compare,
            Event::Compare(Some(by)) => {
                t.compare = true;
                picture.sweep(*by);
            }
            Event::Back => {
                let from = std::mem::take(&mut t.from);
                self.tune = None;
                self.kit.focus(&from);
            }
            // (No search over the game.)
            Event::Find | Event::Section(_) => {}
            _ => return false,
        }
        true
    }

    /// View: the last value changed in the dock is put back.
    fn take_back(&mut self, u: tune::Undo, settings: &mut GameSettings, prefs: &Prefs, view: &View) {
        for (key, was) in &u.was {
            settings.set(key, was);
        }
        // (The cell may be on another tab than the one up.)
        let value = tune::tab_of(&u.id).and_then(|tab| {
            let up = std::mem::replace(&mut self.tune.as_mut()?.tab, tab);
            let there = self.build(settings, prefs, view).0;
            self.tune.as_mut()?.tab = up;
            row_of(&there, &u.id).map(save::value_of)
        });
        let text = match value {
            Some(v) => format!("{} is {v} again.", u.name),
            None => format!("{} is as it was.", u.name),
        };
        self.toasts.push(Toast { id: "undone".into(), word: "Undone:".into(), text, button: None });
        self.taken_back = true;
    }

    /// Every cell of the dock, for the search.
    fn dock_index(&self, settings: &GameSettings, prefs: &Prefs, view: &View) -> Vec<Found> {
        let cx = Cx {
            s: settings,
            view,
            fullscreen: *prefs.fullscreen,
            overlay: None,
            vrr: None,
            docked: false,
            fine: None,
            live: false,
            drawn: false,
            close: false,
            of: None,
            mixed: self.mixed,
            slow: &self.slow,
            cabinet: &self.cabinet,
        };
        let mut rows = Vec::new();
        for tab in 0..tune::tab_count(view) {
            for r in tune::cells(&cx, tab, &mut Out::default()) {
                let place = format!("Over the game · {}", tune::tab_name(tab));
                let (section, fine, controls, dock) = (self.section, self.fine, None, true);
                let (id, name, help, off) = (r.id, r.name, r.help, false);
                rows.push(Found { id, name, help, section, fine, controls, place, dock, off });
            }
        }
        // A CRT filter's controls are found with the filter off too.
        if !crate::settings::TUNED_FILTERS.iter().any(|t| t.0 == settings.shader) {
            let mut crt = settings.clone();
            crt.shader = gpu::Filter::ArcadeCrt;
            let look = tune::cells(&Cx { s: &crt, ..cx }, 0, &mut Out::default());
            for r in look {
                if rows.iter().any(|f| f.id == r.id) {
                    continue;
                }
                let place = format!("Over the game · {} · needs a CRT filter", tune::tab_name(0));
                let (section, fine, controls, dock) = (self.section, self.fine, None, true);
                let (id, name, help, off) = (r.id, r.name, r.help, true);
                rows.push(Found { id, name, help, section, fine, controls, place, dock, off });
            }
        }
        rows
    }

    /// The row is marked for the game itself.
    fn own_row(&self, i: &menu::Inherit, keys: Keys) -> bool {
        match keys {
            ["preset", ..] => i.is_own("preset"),
            _ => keys.iter().any(|k| i.is_own(k)),
        }
    }

    fn build(&self, s: &GameSettings, prefs: &Prefs, view: &View) -> (Screen, Vec<Wired>) {
        let cx = Cx {
            s,
            view,
            fullscreen: *prefs.fullscreen,
            overlay: prefs.overlay.as_deref().copied(),
            vrr: prefs.vrr.as_deref().copied(),
            docked: false,
            fine: self.fine,
            live: self.has_game,
            drawn: self.live.is_some(),
            close: self.on_style(),
            of: self.shown_game,
            mixed: self.mixed,
            slow: &self.slow,
            cabinet: &self.cabinet,
        };
        let mut out = Out::default();
        if let Some(t) = &self.tune {
            let mut dock = tune::dock(&cx, t, &mut out);
            // A save or removal is what View takes back first.
            if !self.undo.is_empty() {
                dock.undo = Some(self.undo_of.into());
            }
            return (Screen { layout: Layout::Dock(dock), over: None }, out.wired);
        }
        if self.quitting() {
            return (Screen { layout: Layout::Under, over: Some(esc::quit_list()) }, out.wired);
        }
        if let Some(panel) = self.panel {
            let pictures = std::array::from_fn(|n| self.thumbs.get(n as u8).is_some());
            let stopped = self.wheel.stopped();
            let wheel = controls::force_paused(&self.wheel);
            let keys = self.kit.source() == Source::Keys;
            let facts = esc::Facts { waiting: self.waiting, pictures, stopped, wheel, keys };
            let mut side = esc::build(&cx, panel, &facts, &mut out);
            for block in &mut side.blocks {
                block.retain(|e| is_offered(&view.offers, e));
            }
            let slot = self.slot.map(|n| esc::slot_list(n, view.saves.get(n as usize).and_then(Option::as_ref)).0);
            let over = if self.quitting { Some(esc::quit_list()) } else { slot };
            return (Screen { layout: Layout::Side(side), over }, out.wired);
        }
        match self.section {
            Section::Picture => picture::build(&cx, &mut out),
            Section::Display if cx.game() => speed::pace(&cx, &mut out),
            Section::Display => speed::build(&cx, &mut out),
            // (Its page is its own: `Pages::show`.)
            Section::Controls => {}
            Section::Sound => sound::page(&cx, &mut out),
            Section::System => system::build(&cx, &mut out),
            Section::Cabinet => game::cabinet(&cx, &mut out),
            Section::Cheats => esc::cheat_page(&cx, &mut out),
            Section::Players => game::players(&cx, &mut out),
        }
        // Which games keep their own values, on the defaults every game
        // starts from.
        if let Some(sv) = view.system {
            let note = match self.section {
                // (The shape and the bezel are on Picture too.)
                Section::Picture => Some([sv.picture_note(), sv.keepers_note(1)]),
                Section::Display => Some([sv.keepers_note(2), String::new()]),
                Section::Sound => Some([sv.keepers_note(3), String::new()]),
                _ => None,
            };
            if let Some([first, second]) = note {
                // (One sentence for both where they say the same.)
                let second = Some(second).filter(|n| *n != first).unwrap_or_default();
                let note = format!("{first} {second}");
                if !note.trim().is_empty() {
                    out.note(note.trim());
                }
            }
        }
        let Out { mut page, wired } = out;
        if view.offers != menu::Offers::ALL {
            for g in &mut page.groups {
                g.entries.retain(|e| is_offered(&view.offers, e));
            }
            page.groups.retain(|g| !g.entries.is_empty());
        }
        let cab = self.cab_ask.map(|_| {
            let sentence = match view.playing {
                Some(_) => "This setting only works from a fresh start, so your place is lost. Your save slots stay.",
                None => "This setting only works from a fresh start. Your save slots stay.",
            };
            Over::Question(Question {
                title: format!("Lose your place in {}?", title(view).unwrap_or("this game")),
                sentence: sentence.into(),
                buttons: ["Change it".into(), "Cancel".into()],
                safe: 1,
                ..Question::default()
            })
        });
        let over = self.asking.then(|| {
            Over::Question(Question {
                title: "Factory settings".into(),
                sentence: "This game's high scores, records, settings and play time are erased, and so is your place in it. Then it starts again. Save slots, controls and reModel's settings are kept.".into(),
                buttons: ["Erase and reset".into(), "Keep them".into()],
                safe: 1,
                ..Question::default()
            })
        });
        (Screen { layout: Layout::Page(page), over: over.or(cab) }, wired)
    }

    /// Why the save of the focused slot's card can't be loaded, if it can't.
    fn cannot_load(&self, screen: &Screen, view: &View) -> Option<&'static str> {
        let n = esc::slot_of(self.kit.focused_slot(screen)?)?;
        view.saves.get(n as usize)?.as_ref().and_then(crate::saves::cannot_load)
    }

    /// One frame: draw the page, apply what the player did to `settings` and
    /// `prefs`, ask for the rest in `actions`, and say whether to leave.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: &mut Prefs,
        view: &View,
        devices: Option<Devices>,
        actions: &mut Vec<Action>,
        picture: &mut PictureState,
    ) -> Option<Leave> {
        let now = Instant::now();
        #[cfg(test)]
        let now = now + self.skew;
        // (Another section or the side panel: no row waits for the stop input.)
        if self.section != Section::Controls || self.panel.is_some() {
            self.controls.stop_waiting();
            self.wheel.listen(false);
        }
        let mut leave = None;
        // (A game that ended took its dock with it.)
        if view.playing.is_none() || view.picture.is_none() {
            self.tune = None;
        }
        let sections = Section::shown(view);
        if !sections.contains(&self.section) {
            self.section = Section::Picture;
        }
        match self.live {
            Some(l) => self.kit.set_picture_part(LIVE, l.texture, l.uv, l.aspect),
            None => self.kit.clear_picture(LIVE),
        }
        if self.panel == Some(Panel::Slots) {
            // (A Model 3 set's are by its name: it has no Model 2 game.)
            self.thumbs.sync(ctx, view.game.map_or(view.playing.unwrap_or(""), |g| g.id), view.saves);
            for n in 0..crate::menu::SLOTS {
                let picture = esc::SLOT_PICTURE + u64::from(n);
                match self.thumbs.get(n) {
                    Some(t) => self.kit.set_picture(picture, t),
                    None => self.kit.clear_picture(picture),
                }
            }
        }
        // (The dock may be up from a row of Controls.)
        let on_controls = self.panel.is_none() && self.section == Section::Controls && self.tune.is_none();
        let base = (on_controls || self.held.is_some()).then(|| settings.clone());
        if let Some(h) = &self.held {
            controls::lend(&h.values, settings);
        }
        let close = self.on_style();
        self.mixed = picture.stash.contains_key(view.style_owner());
        let (mut built, wired) = self.build(settings, prefs, view);
        // The foot says why the focused slot can't be loaded.
        if let Some(why) = self.cannot_load(&built, view) {
            if let Layout::Side(panel) = &mut built.layout {
                panel.version = why.to_string();
            }
        }
        // Lend the Controls section what it works on.
        let (mut joy, mut bindings) = devices.map_or((None, None), |d| (Some(d.joy), d.bindings));
        // (Held here, so that the pages can still be built meanwhile.)
        let mut stand_in = self.stand_in.take();
        let of_kind = self.controls_game();
        self.controls.kinds = self.kinds.0.iter().map(|g| g.cabinet).collect();
        if let (Some(joy), None) = (&joy, &bindings) {
            if stand_in.as_ref().is_some_and(|b| b.kind() != Some(of_kind.cabinet)) {
                stand_in = None;
            }
            bindings = Some(stand_in.get_or_insert_with(|| controls::stand_in_for(joy, of_kind)));
        }
        let focused = self.focused.take();
        let was_on = focused.clone();
        macro_rules! lent {
            ($settings:expr) => {
                match (joy.as_deref_mut(), bindings.as_deref_mut()) {
                    (Some(joy), Some(b)) => Some(controls::View {
                        joy,
                        b,
                        settings: $settings,
                        game: title(view),
                        lever_sight: view.entry().is_some_and(|e| romset::games::model3::lever_sight(e.id).is_some()),
                        running: view.playing.is_some(),
                        players_set: view.players_set,
                        pad: view.pad,
                        rumble: Rumble {
                            pad: view.rumble.pad.as_ref().map(|p| p.name.clone()),
                            player: view.rumble.pad.as_ref().and_then(|p| p.player),
                            sends: view.rumble.game.clone(),
                            testing: view.rumble.testing,
                            never: cfg!(target_os = "macos"),
                        },
                        force: &mut self.wheel,
                        focused: focused.as_deref(),
                        now,
                    }),
                    _ => None,
                }
            };
        }
        let mut outcomes = Vec::new();
        let mut screen = None;
        let mut figure = None;
        let mut waiting = None;
        if let Some(mut v) = lent!(settings) {
            if on_controls {
                if !self.still {
                    self.kit.dismiss(controls::NOTICE);
                    if self.controls.has_noticed() {
                        outcomes.extend(self.controls.open_noticed(&mut v));
                    }
                    self.controls.choose_tab(&v);
                    outcomes.extend(self.controls.poll(&mut v));
                }
                screen = Some(self.controls.screen(&v));
                figure = self.controls.figure(&v);
            }
            waiting = Controls::attention(v.joy, v.b);
        }
        let mut screen = screen.unwrap_or(built);
        // Only the settings' own rows can be saved: a binding is not one.
        if on_controls {
            if let Layout::Page(p) = &mut screen.layout {
                for entry in p.groups.iter_mut().flat_map(|g| &mut g.entries) {
                    if let Entry::Row(row) = entry {
                        if row.scope == Scoping::PerGame && keys_of(&wired, &row.id, true).is_empty() {
                            row.scope = Scoping::None;
                        }
                    }
                }
            }
        }
        if let Some(find) = &self.find {
            screen.over = Some(Over::List(find.list()));
        }
        if self.filters {
            screen.over = Some(Over::List(picture::filter_list(settings.shader, view)));
        }
        let mut drawn = figure.map(|f| {
            // (The art is loaded once.)
            let art = f.art.and_then(|a| {
                let new =
                    || Some(ctx.load_texture(format!("figure-{a:?}"), crate::figure::load(a)?, Default::default()));
                self.art.entry((a, crate::look::printed())).or_insert_with(new).as_ref().map(|t| t.id())
            });
            Box::new(move |p: &egui::Painter, r, s| f.draw(p, r, s, art)) as crate::kit::DrawFigure
        });
        if let Layout::Page(p) = &mut screen.layout {
            note_link(self.section, p, view);
        }
        if let Layout::Page(p) = &mut screen.layout {
            dress(self.section, p, view, waiting);
            match &self.opened_from {
                Some(opened) if beside::applies(view) => {
                    let note = sheet_note(self.section, view, self.cabinet.waits());
                    let box_ = beside::dress(self.section, p, view, opened, self.sheet_art.clone(), note);
                    drawn = drawn.or(box_);
                }
                _ => sheet(self.section, p, view, self.sheet_art.clone(), self.cabinet.waits()),
            }
        }
        self.kit.set_figure(drawn);
        // Compare's divider over the picture, under the dock.
        match self.tune.as_ref().filter(|t| t.compare && view.link.is_none()) {
            Some(_) => {
                // (A filter turned off for being slow is not in the picture.)
                let off = self.slow.iter().any(|s| s.filter == settings.shader);
                let filter = if off { gpu::Filter::Off } else { settings.shader };
                picture.show_wipe(ctx, settings.preset, filter, view)
            }
            None => picture.compare = false,
        }
        if self.still {
            // (What the kit makes of the frame is dropped.)
            self.kit.show(ctx, &screen, &Input::default());
            self.focused = focused;
            if let Some(b) = base {
                *settings = b;
            }
            self.stand_in = stand_in;
            return None;
        }
        for t in self.toasts.drain(..) {
            self.kit.toast(ctx, t);
        }
        let mut pad = std::mem::take(&mut self.pad);
        // The pad's View undoes only while something offers it: a toast, or
        // the dock's tab line.
        let dock_undo = self.tune.as_ref().is_some_and(|t| !t.hidden && (t.undo.is_some() || !self.undo.is_empty()));
        if !self.kit.has_toast(save::UNDO) && !dock_undo {
            // (On the panel View still goes back, as it does in the menus.)
            if self.panel.is_some() && self.tune.is_none() {
                pad.iter_mut().filter(|p| p.0 == Nav::View).for_each(|p| p.0 = Nav::Back);
            }
            pad.retain(|p| p.0 != Nav::View);
        }
        // Left and right answer which way the wheel pushed.
        if on_controls && self.wheel.asks_side() {
            let mut side = None;
            pad.retain(|p| match p.0 {
                Nav::Left | Nav::Right => {
                    side = Some(p.0 == Nav::Right);
                    false
                }
                _ => true,
            });
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    let egui::Event::Key { key, pressed, repeat, .. } = e else { return true };
                    let right = match key {
                        egui::Key::ArrowLeft => false,
                        egui::Key::ArrowRight => true,
                        _ => return true,
                    };
                    if *pressed && !*repeat {
                        side = Some(right);
                    }
                    false
                })
            });
            if let Some(mut v) = lent!(settings) {
                if let Some(right) = side {
                    self.controls.answer_side(right, &mut v);
                }
            }
        }
        self.show_sights(ctx, settings, view);
        self.ghost = self.below.then(|| screen.clone());
        let back_held = self.back.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        let shown =
            self.kit.show(ctx, &screen, &Input { pad: &pad, back_held, triggers: self.triggers, ..Input::default() });
        self.focused = self.kit.focused_row(&screen).map(String::from);
        if let Some(u) = self.tune.as_mut().and_then(|t| t.undo.as_mut()) {
            u.open &= self.focused.as_deref() == Some(u.id.as_str());
        }
        // (A list over the dock takes all of the window; so does nothing else.)
        picture.over = if self.filters || self.kit.holds_keys() {
            Some(ctx.content_rect())
        } else {
            shown.dock.map(|d| shown.foot.map_or(d, |f| d.union(f)))
        };
        let had = (self.room, close);
        self.room = self.kit.has_picture_box() && self.section == Section::Picture;
        // The first frame with room for the picture: the next one draws it.
        if (self.room, self.on_style()) != had {
            ctx.request_repaint();
        }
        // While Controls is up it measures and waits, with no input to wake it.
        if on_controls {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        #[cfg(test)]
        let shown = {
            let mut shown = shown;
            shown.events.extend(self.replay.take());
            shown
        };
        let acted = !shown.events.is_empty();

        // What Controls makes of it; the rest is for the rows below.
        let mut events = Vec::new();
        let over_ours = self.find.is_some() || self.filters;
        for event in shown.events {
            // The question has all there is to do while it is up.
            if self.quitting {
                match event {
                    // Its first item is Quit; Stay, B and Esc close it, back to
                    // the launcher or the panel.
                    Event::Choose(0) => actions.push(Action::Quit),
                    Event::Choose(_) | Event::Close | Event::Back => {
                        if self.panel.is_none() {
                            leave = Some(Leave::Back);
                        }
                    }
                    _ => continue,
                }
                self.quitting = false;
                continue;
            }
            if event == Event::Activate(PLAYERS.into()) {
                actions.push(Action::Players);
                continue;
            }
            match lent!(settings).filter(|_| !over_ours) {
                Some(mut v) if event == Event::ToastButton(controls::NOTICE.into()) => {
                    self.section = Section::Controls;
                    outcomes.extend(self.controls.open_noticed(&mut v));
                }
                Some(mut v) if on_controls => outcomes.extend(self.controls.apply(event, &mut v)),
                _ => events.push(event),
            }
        }
        // (After the kit has had the frame: it knows the wait from its rows.)
        for (id, c) in std::mem::take(&mut self.caught) {
            if let Some(mut v) = lent!(settings) {
                outcomes.extend(self.controls.pressed(id, &c, &mut v));
            }
        }
        if !self.controls.listens() {
            self.back = None;
        }
        let mut to_sight = false;
        let mut keep = Vec::new();
        let dropping = outcomes.iter().any(|o| matches!(o, Outcome::Drop(..)));
        if outcomes.iter().any(|o| matches!(o, Outcome::Keep(_) | Outcome::KeepBindings | Outcome::SaveDevices)) {
            self.forget_undo();
        }
        for o in outcomes {
            match o {
                Outcome::Focus(id) => self.kit.focus(&id),
                Outcome::FocusButton(i) => self.kit.focus_button(i),
                // (Said with Undo on it, once it is taken out.)
                Outcome::Toast(t) if dropping && t.id == "controls-removed" => self.removed_text = Some(t.text),
                Outcome::Toast(t) => self.kit.toast(ctx, t),
                Outcome::Keep(keys) => keep.extend(keys),
                Outcome::Drop(scope, keys) => {
                    self.dropped.extend(keys.into_iter().map(|k| (scope, k)));
                    self.stale = true;
                }
                Outcome::Own(keys) => {
                    if let Some(inherit) = view.inherit {
                        let mut values = Box::new(settings.clone());
                        for k in &keys {
                            values.set(k, &inherit.plain.get(k));
                        }
                        self.todo = Some(Todo::Own { values, keys });
                        self.stale = true;
                    }
                }
                Outcome::Kind(kind) => {
                    self.kind = Some(kind);
                    self.stale = true;
                    ctx.request_repaint();
                }
                Outcome::SaveDevices => self.save_devices = true,
                Outcome::KeepBindings => actions.push(Action::Bindings),
                Outcome::TestRumble => actions.push(Action::TestRumble(settings.ff_gain)),
                Outcome::Check => leave = Some(Leave::Check),
                Outcome::Crosshair => to_sight = true,
                Outcome::Leave => leave = Some(Leave::Back),
                Outcome::Pass(e) => events.push(e),
            }
        }
        // The screen's own lists, Undo and the search.
        let mut rest = Vec::new();
        let mut picked_filter = None;
        for event in events {
            match event {
                // (The filters' list has its own choices and nothing else.)
                Event::Choose(i) if self.filters => {
                    picked_filter = gpu::Filter::ALL.get(i).copied();
                    self.filters = false;
                }
                Event::Close | Event::Back if self.filters => self.filters = false,
                Event::Close if self.find.is_some() => self.find = None,
                Event::Undo if !self.undo.is_empty() => self.todo = Some(Todo::Undo),
                Event::Undo if self.tune.is_some() => {
                    let undo = self.tune.as_mut().and_then(|t| t.undo.take());
                    if let Some(u) = undo {
                        self.take_back(u, settings, prefs, view);
                    }
                }
                Event::ToastButton(id) if id == save::UNDO => {
                    self.todo = Some(Todo::Undo);
                }
                Event::Find if matches!(screen.layout, Layout::Page(_)) && !self.asking && self.cab_ask.is_none() => {
                    let (section, fine) = (self.section, self.fine);
                    // Over a game, what the dock has is found there.
                    let mut rows = Vec::new();
                    #[cfg(test)]
                    let dock = !self.pages_only;
                    #[cfg(not(test))]
                    let dock = true;
                    if dock && view.playing.is_some() && view.picture.is_some() {
                        rows = self.dock_index(settings, prefs, view);
                    }
                    for s in sections.iter().filter(|s| **s != Section::Controls) {
                        // (Fine tuning is Settings'.)
                        let tabs: &[Option<usize>] = match *s {
                            Section::Picture if view.system.is_some() => {
                                &[None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(sight::PAGE)]
                            }
                            Section::Picture if sight::applies(view) => &[None, Some(sight::PAGE)],
                            _ => &[None],
                        };
                        for tab in tabs {
                            (self.section, self.fine) = (*s, *tab);
                            let built = self.build(settings, prefs, view).0;
                            let Layout::Page(p) = built.layout else { continue };
                            let label = s.label(view.system.is_none());
                            let place = match &p.sub_page {
                                Some(sub) => format!("{label} · {sub}"),
                                None => label.to_string(),
                            };
                            for e in p.groups.iter().flat_map(|g| &g.entries) {
                                let Entry::Row(r) = e else { continue };
                                let in_dock = |f: &Found| f.dock && tune::cell_of(&r.id) == Some(f.id.as_str());
                                // (A tab past the last shows the last again.)
                                if !rows.iter().any(|f: &Found| in_dock(f) || f.section == *s && f.id == r.id) {
                                    let (id, name, help) = (r.id.clone(), r.name.clone(), r.help.clone());
                                    let (section, fine, controls, place) = (*s, *tab, None, place.clone());
                                    rows.push(Found {
                                        id,
                                        name,
                                        help,
                                        section,
                                        fine,
                                        controls,
                                        place,
                                        dock: false,
                                        off: false,
                                    });
                                }
                            }
                        }
                    }
                    (self.section, self.fine) = (section, fine);
                    if let Some(v) = lent!(settings) {
                        rows.extend(self.controls.index(&v).into_iter().map(|r| Found {
                            id: r.id,
                            name: r.name,
                            help: r.help,
                            section: Section::Controls,
                            fine: None,
                            controls: Some(r.at),
                            place: r.place,
                            dock: false,
                            off: false,
                        }));
                    }
                    self.find = Some(Find { query: String::new(), rows });
                }
                Event::Query(q) => {
                    if let Some(find) = &mut self.find {
                        find.query = q;
                    }
                }
                Event::Choose(i) if self.find.is_some() => {
                    let find = self.find.take().expect("just looked");
                    let Some(to) = find.matches().get(i).map(|f| (*f).clone()) else { continue };
                    if let Some(tab) = tune::tab_of(&to.id).filter(|_| to.dock) {
                        // (Back returns to the row the search was opened on.)
                        let from = self.focused.clone().or_else(|| was_on.clone()).unwrap_or_default();
                        // (A filter's control with the filter off has
                        // no cell: the filter's own.)
                        let on = match to.off {
                            true => {
                                let text = format!("Turn a CRT filter on first: {} is one of its controls.", to.name);
                                let id = "crt".into();
                                self.toasts.push(Toast { id, word: "Screen filter:".into(), text, button: None });
                                picture::FILTER.to_string()
                            }
                            false => to.id.clone(),
                        };
                        self.open_tune(tab, &on, &from);
                        continue;
                    }
                    (self.section, self.fine) = (to.section, to.fine);
                    match view.system {
                        Some(_) => self.chosen = to.section,
                        None => self.chapter = Some(to.section),
                    }
                    if let Some(at) = to.controls {
                        if let Some(joy) = joy.as_deref_mut() {
                            self.controls.close(joy);
                        }
                        self.controls.go(at);
                    }
                    self.stale = true;
                    self.kit.focus(&to.id);
                }
                e => rest.push(e),
            }
        }
        let mut events = rest;
        if self.tune.is_some() {
            events.retain(|e| !self.tune_event(e, view, picture));
        } else if self.panel.is_some() {
            events.retain(|e| !self.panel_event(e, view, actions));
        }
        let was = settings.preset;
        let game = view.game;
        let mut target = Target {
            s: settings,
            prefs,
            actions,
            picture,
            game,
            owner: view.style_owner(),
            goto: None,
            fine: false,
            sight: false,
            ask_factory: false,
            cab: None,
            filters: false,
            chose: None,
            tune: None,
            panel: None,
            settings: false,
            system: false,
            controls: false,
            quit: false,
        };
        let mut changed = false;
        // What the dock changes, for View.
        let before = self.tune.is_some().then(|| target.s.clone());
        let mut set = None;
        if let Some(f) = picked_filter {
            changed |= target.s.shader != f;
            target.choose_filter(f);
        }
        for event in events {
            let (id, did) = match event {
                // (B or Esc on the question closes it: the kit says Close.)
                Event::Back | Event::Close if self.asking => {
                    self.asking = false;
                    continue;
                }
                Event::Back | Event::Close if self.cab_ask.is_some() => {
                    self.cab_ask = None;
                    continue;
                }
                Event::Button(i) if self.cab_ask.is_some() => {
                    if let (Some((id, n)), 0) = (self.cab_ask.take(), i) {
                        self.cabinet.agreed = true;
                        target.actions.push(Action::Cabinet(id, n));
                    }
                    continue;
                }
                Event::Back if self.fine == Some(sight::PAGE) => {
                    self.fine = None;
                    self.section = self.sight_from.take().unwrap_or(Section::Picture);
                    self.stale = true;
                    self.kit.focus(sight::LINK);
                    continue;
                }
                Event::Back if self.fine.is_some() => {
                    self.fine = None;
                    self.kit.focus(picture::FINE);
                    continue;
                }
                Event::Back => {
                    leave = Some(Leave::Back);
                    continue;
                }
                Event::Button(i) if self.asking => {
                    self.asking = false;
                    if i == 0 {
                        target.actions.push(Action::Factory);
                    }
                    continue;
                }
                Event::Before => {
                    target.actions.push(Action::PreviousPlace);
                    continue;
                }
                Event::Section(i) => {
                    self.section = sections[i.min(sections.len() - 1)];
                    match view.system {
                        Some(_) => self.chosen = self.section,
                        None => self.chapter = Some(self.section),
                    }
                    self.stale = true;
                    self.fine = None;
                    continue;
                }
                Event::SubTab(i) => {
                    self.fine = self.fine.map(|_| i);
                    continue;
                }
                Event::Set(id, value) => (id, Did::Set(value)),
                Event::Activate(id) => (id, Did::Activate),
                Event::Remove(id) => {
                    let w = wired.iter().find(|w| w.id == id);
                    let (Some(w), Some(inherit)) = (w, view.inherit) else { continue };
                    let wider = if w.keys.first().is_some_and(|_| self.own_row(inherit, w.keys)) {
                        None
                    } else {
                        let keys = if w.keys.first() == Some(&"preset") { &w.keys[..1] } else { w.keys };
                        keys.iter().find_map(|k| inherit.wider(k))
                    };
                    // A value the kind of cabinet (or the board) sets is
                    // the other games' too: this game gets Settings' as
                    // its own instead.
                    if wider.is_some() {
                        let keys = if w.keys.first() == Some(&"preset") { &w.keys[..1] } else { w.keys };
                        let mut values = Box::new(target.s.clone());
                        for k in keys {
                            if *k == "look_tuning" {
                                match inherit.plain.look_tuning.get(&id) {
                                    Some(v) => values.look_tuning.insert(id.clone(), v.clone()),
                                    None => values.look_tuning.remove(&id),
                                };
                            } else {
                                values.set(k, &inherit.plain.get(k));
                            }
                        }
                        self.todo = Some(Todo::Own { values, keys: keys.to_vec() });
                        continue;
                    }
                    match w.keys {
                        [] => continue,
                        // One key holds every value of the look: only this
                        // row's goes back.
                        ["look_tuning"] => {
                            let mut values = Box::new(target.s.clone());
                            match inherit.system.look_tuning.get(&id) {
                                Some(v) => values.look_tuning.insert(id.clone(), v.clone()),
                                None => values.look_tuning.remove(&id),
                            };
                            let empty = values.look_tuning == inherit.system.look_tuning;
                            self.todo = Some(Todo::Look { values, empty });
                        }
                        // Taken out, not written back: the value is then
                        // what the layers under it give.
                        keys => {
                            let what = "this game's own setting".into();
                            self.todo = Some(Todo::Remove { scope: None, keys: keys.to_vec(), what });
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some(w) = wired.iter().find(|w| w.id == id) {
                (w.act)(&mut target, &did);
                changed = true;
                if matches!(did, Did::Set(_)) {
                    set = Some((id.clone(), w.keys));
                }
            }
        }
        // (A value put back by View is a change like any other.)
        changed |= std::mem::take(&mut self.taken_back);
        if changed || !keep.is_empty() {
            self.forget_undo();
        }
        if changed {
            // A style whose picture rows no longer all match is Custom, from
            // the style it was.
            *target.s = target.s.clone().settled(game);
            if was != Preset::Custom && target.s.preset == Preset::Custom {
                target.picture.base = Some(was);
            }
        }
        if let (Some(before), Some((id, _)), Some(t)) = (before, set, &mut self.tune) {
            let now = &*target.s;
            let was: Vec<_> =
                KEYS.into_iter().filter(|k| before.get(k) != now.get(k)).map(|k| (k, before.get(k))).collect();
            if !was.is_empty() {
                let name = row_of(&screen, &id).map_or_else(|| id.clone(), |r| r.name.clone());
                // While the same cell is being set, the value it had before
                // that is the one View returns to.
                match &mut t.undo {
                    Some(u) if u.open && u.id == id => {
                        for (key, value) in was {
                            if !u.was.iter().any(|w| w.0 == key) {
                                u.was.push((key, value));
                            }
                        }
                        // (The picture style goes back before what it sets.)
                        u.was.sort_by_key(|w| KEYS.iter().position(|k| *k == w.0));
                    }
                    _ => t.undo = Some(tune::Undo { id, name, was, open: true }),
                }
                // Back where it was by hand: nothing to take back.
                if let Some(u) = &mut t.undo {
                    u.was.retain(|(key, value)| now.get(key) != *value);
                    if u.was.is_empty() {
                        t.undo = None;
                    }
                }
            }
        }
        if target.fine {
            self.fine = Some(0);
        }
        // Over a game its own are set on its picture; elsewhere on a page.
        let mut open = target.tune.take();
        if to_sight || target.sight {
            if view.system.is_none() && view.playing.is_some() && view.picture.is_some() {
                open = Some((tune::SIGHT, "crosshair".into(), sight::LINK.into()));
            } else {
                self.sight_from = Some(self.section);
                (self.section, self.fine) = (Section::Picture, Some(sight::PAGE));
                self.kit.focus("crosshair");
            }
            ctx.request_repaint();
        }
        if let Some(f) = target.chose {
            self.slow.retain(|s| s.filter != f);
        }
        if target.filters {
            self.filters = true;
            ctx.request_repaint();
        }
        if let Some(panel) = target.panel {
            self.panel = Some(panel);
        }
        if target.settings {
            leave = Some(Leave::Settings);
        }
        if target.system {
            leave = Some(Leave::System);
        }
        if target.controls {
            self.back_on = Some((Panel::Help, esc::CONTROLS));
            leave = Some(Leave::Controls);
        }
        self.quitting |= target.quit;
        self.asking |= target.ask_factory;
        if let Some((id, n)) = target.cab {
            // Asked once, where there is something to lose: a game in
            // progress, or a place to Continue from.
            if !self.cabinet.agreed && (view.playing.is_some() || self.cabinet.place) {
                self.cab_ask = Some((id, n));
                ctx.request_repaint();
            } else {
                target.actions.push(Action::Cabinet(id, n));
            }
        }
        // The next frame shows what changed. With nothing done, egui rests.
        if acted || changed {
            ctx.request_repaint();
        }
        let leave = target.goto.map(Leave::To).or(leave);
        if let Some((tab, on, from)) = open {
            self.open_tune(tab, &on, &from);
            ctx.request_repaint();
        }
        // A slider being dragged changes its value many times a second: it is
        // saved, and where it is set looked up, once it is let go.
        let dragging = self.kit.dragging() && leave.is_none();
        let mut keys = self.held.take().map(|h| h.keys).unwrap_or_default();
        keys.extend(keep);
        keys.sort_unstable();
        keys.dedup();
        match base {
            Some(base) if dragging && !keys.is_empty() => {
                self.held = Some(Held { keys, values: settings.clone() });
                controls::lend(&base, settings);
            }
            _ if !keys.is_empty() => {
                self.kept.extend(keys);
                self.stale = true;
            }
            _ => {}
        }
        if let Some(joy) = joy {
            if !dragging && std::mem::take(&mut self.save_devices) {
                if let Err(e) = joy.save() {
                    let text = e.to_string();
                    self.kit.toast(ctx, Toast { id: "devices".into(), word: "Failed:".into(), text, button: None });
                }
            }
            if leave.is_some() {
                self.controls.close(joy);
            }
        }
        self.stand_in = stand_in;
        leave
    }
}

/// Whether the player offers row `id` (`menu::Offers`): the Model 3
/// player leaves out what its board or renderer has not.
pub(crate) fn offered(o: &menu::Offers, id: &str) -> bool {
    match id {
        "slots" => o.slots,
        "photo" => o.photo,
        "reset" => o.reset,
        "operator" => o.operator,
        "games" => o.games,
        "report" => o.report,
        "preset" => o.styles,
        "hud_edges" => o.hud,
        "frame" | "lighting" | "edge_glow" | "bezel_wide" | "bezel_fill" => o.bezel,
        "run_ahead" => o.latency,
        "smooth" => o.smooth,
        "factory" => o.more,
        // The Model 2 renderer's and geometrizer's.
        "temporal" | "shading" | "depth" | "stipple" | "crease" | "shading_fine" | "shading_balance" | "pack"
        | "link_pack" | "tex_filter" | "materials" | "materials_relief" | "geo" | "catalogue" => !o.model3,
        _ => true,
    }
}

/// An entry that is no row, or a row the player offers.
fn is_offered(o: &menu::Offers, e: &Entry) -> bool {
    match e {
        Entry::Row(r) => offered(o, &r.id),
        _ => true,
    }
}

/// A link game keeps what it started with, and hides those rows: the first
/// row of a section that lost some says so.
fn note_link(section: Section, page: &mut Page, view: &View) {
    let fixed = view.running || view.link.is_some();
    if !fixed || !matches!(section, Section::Display | Section::Cabinet | Section::Players) {
        return;
    }
    let first = page.groups.iter_mut().flat_map(|g| &mut g.entries).find_map(|e| match e {
        Entry::Row(row) => Some(row),
        _ => None,
    });
    if let Some(row) = first {
        row.help = format!("{} Some settings are fixed during link play.", row.help).trim_start().into();
    }
}

/// The panel's row that opens the Players page.
const PLAYERS: &str = "players";

/// The heading, the sections and who the settings are for.
fn dress(section: Section, page: &mut Page, view: &View, waiting: Option<u32>) {
    let game = view.system.is_none();
    page.heading = if game { "Game settings" } else { "Settings" }.into();
    let tab = |s: &Section| Tab { label: s.label(game).into(), attention: waiting.filter(|_| *s == Section::Controls) };
    let shown = Section::shown(view);
    page.sections = shown.iter().map(tab).collect();
    page.section = shown.iter().position(|x| *x == section).unwrap_or(0);
    // (Settings never names a game.)
    page.who = if game { title(view).unwrap_or_default() } else { "reModel and this machine" }.into();
}

/// One game's settings stand in a sheet with its poster and title.
fn sheet(section: Section, page: &mut Page, view: &View, art: Option<poster::Tile>, waits: bool) {
    // (Either board's set: a Model 3 set's sheet is the same, `View::entry`.)
    let Some(game) = view.entry().filter(|_| view.system.is_none()) else { return };
    let controls = section == Section::Controls;
    // A sheet is short: its rows stand together, and only the sound is set
    // off with a title.
    // (Controls has its own groups and titles.)
    let mut groups: Vec<Group> = Vec::new();
    let merged = if controls { Vec::new() } else { std::mem::take(&mut page.groups) };
    for mut group in merged {
        match group.title.as_deref() {
            Some("Volume") => group.title = Some("Sound".into()),
            Some("Style" | "Light" | "Shape and bezel") => group.title = None,
            _ => {}
        }
        match groups.last_mut() {
            Some(last) if group.title.is_none() => last.entries.append(&mut group.entries),
            _ => groups.push(group),
        }
    }
    if !controls {
        page.groups = groups;
    }
    let note = sheet_note(section, view, waits);
    let banner = match section {
        Section::Cheats => esc::CHEATS_LEAD,
        _ => "",
    };
    let name = title(view).unwrap_or(game.title);
    page.sheet = Some(Box::new(crate::kit::spec::Sheet {
        title: name.into(),
        facts: match game.year {
            Some(year) => format!("Game settings · {} · {year} · only this game", game.board_name()),
            None => format!("Game settings · {} · only this game", game.board_name()),
        },
        accent: crate::titled::accent(&game),
        poster: art.unwrap_or_else(|| poster::Tile { art: None, title: Some(name.into()), note: String::new() }),
        note,
        banner: banner.into(),
    }));
}

/// What a game's settings say of where their values come from.
fn sheet_note(section: Section, view: &View, waits: bool) -> String {
    // (Either board's set has a Cabinet page.)
    let cabinet = section == Section::Cabinet;
    let Some(entry) = view.entry().filter(|_| !cabinet && view.system.is_none()) else {
        return match () {
            _ if !cabinet || view.entry().is_none() => String::new(),
            _ if waits => "The changes are used when the game starts again.".into(),
            _ if sight::applies(view) => {
                "The cabinet's own settings, used from its next start. The crosshair changes at once.".into()
            }
            _ => "The cabinet's own settings, used from its next start. Nothing here comes from Settings.".into(),
        };
    };
    let controls = section == Section::Controls;
    let own = view.inherit.map_or(0, |i| {
        let style = KEYS.iter().position(|k| *k == "preset").is_some_and(|p| i.own[p]);
        KEYS.iter().zip(i.own).filter(|(k, own)| *own && !(style && PRESET_KEYS.contains(*k))).count()
    });
    match own {
        _ if controls => controls::kind_line(romset::Bindings::defaults(entry.controls()).kind()),
        0 => "Everything here follows Settings.".into(),
        1 => "1 setting is this game's own. The rest follow Settings.".into(),
        n => format!("{n} settings are this game's own. The rest follow Settings."),
    }
}

/// The game the settings are for.
fn title<'a>(view: &View<'a>) -> Option<&'a str> {
    // (A Model 3 set's Game settings are named by its entry: `View::set`.)
    view.title().filter(|_| view.system.is_none())
}
