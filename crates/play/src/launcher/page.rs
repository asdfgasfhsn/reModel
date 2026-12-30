//! The game page's state and what it draws from (`gamepage` draws it): the
//! level asked for, the version's facts, its saves and its host.

use super::*;

/// What the page is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Main,
    Version,
    Together,
}

impl Level {
    /// The key of the main menu's row that opens the level.
    fn row(self) -> &'static str {
        match self {
            Level::Main => "play",
            Level::Version => "version",
            Level::Together => "together",
        }
    }
}

/// The page's state: where it is and what it keeps between frames.
pub struct GamePage {
    pub level: Level,
    /// A row to move the focus to when the page is next drawn.
    pub(super) seek: Option<String>,
    /// The slots, read for `saves_for` when the Saves level was entered.
    pub(super) saves: Vec<SaveItem>,
    pub(super) saves_for: Option<&'static str>,
    /// The game page's shelf tab, and where its picture grows from.
    pub(super) tab: usize,
    pub(super) from: Option<Rect>,
    pub(super) placed: bool,
    /// The game's files were found unreadable, and focus has been moved off
    /// Continue for it.
    pub(super) broken: bool,
    /// Choosing the cover, over the page.
    pub(super) cover: Option<Box<super::coverpage::CoverPage>>,
    /// The Cover tab's row, while it is up.
    pub(super) covers: Option<Box<super::covershelf::CoverShelf>>,
    /// The Cover tab has just been come to: the focus goes to the cover in
    /// use, once the folders are read and unless the player moves first.
    pub(super) cover_seek: bool,
    /// The host whose game "Join" means: its set, address and name. Set on
    /// the card that was chosen, or when the row first shows, and kept: the
    /// row and the join never turn to another host of the same game.
    pub(super) host: Option<(&'static str, std::net::SocketAddr, String)>,
}

impl GamePage {
    fn new(level: Level) -> GamePage {
        GamePage {
            level,
            seek: None,
            saves: Vec::new(),
            saves_for: None,
            tab: 0,
            from: None,
            placed: false,
            broken: false,
            cover: None,
            covers: None,
            cover_seek: false,
            host: None,
        }
    }

    /// A game was played from here: its saves are not what was read, and the
    /// page starts over on its first row.
    pub(super) fn back_from_game(&mut self) {
        self.saves_for = None;
        // (A photo may have been taken.)
        self.covers = None;
        (self.level, self.seek) = (Level::Main, None);
    }

    /// Focus the row `key` once it is drawn.
    pub fn want(&mut self, key: &str) {
        self.seek = Some(key.to_string());
    }
}

/// The host the page's "Join" goes to.
pub(super) struct Hosted {
    pub(super) name: String,
    pub(super) players: usize,
    pub(super) max: usize,
    /// It can still be joined; else it left or filled up.
    pub(super) open: bool,
}

impl Hosted {
    pub(super) const GONE: &str = "No longer open";
}

/// What the page draws from, gathered before it draws.
pub(super) struct Info {
    pub(super) card: &'static romset::Game,
    pub(super) game: &'static romset::Game,
    pub(super) versions: Vec<&'static romset::Game>,
    pub(super) links: bool,
    pub(super) link_ok: bool,
    pub(super) machines: Option<usize>,
    pub(super) on_screen: usize,
    pub(super) hosted: Option<Hosted>,
    pub(super) version_label: String,
    /// How many players one cabinet of the game seats (`cabinet::cabinet_players`).
    pub(super) cabinet: usize,
}

impl Launcher {
    /// Open the selected game's page at `level` (a level the game lacks
    /// opens the main menu).
    pub(super) fn open_page(&mut self, level: Level) {
        let Some(card) = self.cur else { return };
        let level = match level {
            Level::Version if self.versions_of(card).len() < 2 => Level::Main,
            // (A version that can't be linked: the page's greyed button says so.)
            Level::Together if self.version().is_none_or(|v| crate::link::play_for(v.id).is_none()) => Level::Main,
            other => other,
        };
        // The panel starts fresh: on its first row (Continue, else Play).
        self.panel = Default::default();
        let mut page = GamePage::new(level);
        // A place that can't be loaded: the next A must not be the one that
        // starts over.
        if level == Level::Main && self.place().is_some_and(|p| p.why_not.is_some()) {
            page.seek = Some("saves".to_string());
        }
        if level == Level::Version {
            if let Some(v) = self.version() {
                page.want(v.id);
            }
        }
        self.page = Some(page);
    }

    /// Back a level, or from the main menu to the games.
    pub(super) fn page_back(&mut self) {
        let Some(page) = &self.page else { return };
        if page.level == Level::Main {
            // (Its picture goes back where it came from.)
            self.leaving = Some(Instant::now());
            self.page = None;
        } else {
            self.page_leave(page.level);
        }
    }

    /// Back to the main menu from `from`, the row that opened it focused.
    pub(super) fn page_leave(&mut self, from: Level) {
        if let Some(page) = &mut self.page {
            page.level = Level::Main;
            page.want(from.row());
        }
    }

    /// Down to `level`.
    pub(super) fn page_enter(&mut self, level: Level) {
        if let Some(page) = &mut self.page {
            (page.level, page.seek) = (level, None);
        }
    }

    /// The selected game's save files and slots: read when the Saves level is entered.
    fn read_saves(ctx: &egui::Context, game: &'static romset::Game) -> Vec<SaveItem> {
        let mut items = Vec::new();
        let left = [
            (Start::Resume, "Where you left off".to_string(), saves::resume_file(game.id)),
            (Start::Before, "Before that".to_string(), saves::before_file(game.id)),
        ];
        let entries = left
            .into_iter()
            // (A slot says it is empty; these are only there when they are.)
            .filter(|(from, _, path)| *from == Start::Resume || path.exists())
            .chain((0..menu::SLOTS).map(|n| {
                (
                    Start::Slot(n),
                    if n == 0 { "Quick save".to_string() } else { format!("Slot {n}") },
                    saves::slot_file(game.id, n),
                )
            }));
        for (from, name, path) in entries {
            let info = saves::read_info(&path);
            let thumb = info.as_ref().and_then(|i| i.thumb.as_ref()).and_then(|(png, _)| saves::read_thumb(png)).map(
                |(size, rgba)| {
                    ctx.load_texture(
                        format!("save {} {name}", game.id),
                        egui::ColorImage::from_rgba_unmultiplied(size, &rgba),
                        egui::TextureOptions::LINEAR,
                    )
                },
            );
            items.push(SaveItem { from, name, info, thumb });
        }
        items
    }

    /// What the page draws from: the version's facts, and its saves (read
    /// when the version changes, their pictures when the Saves level is).
    pub(super) fn page_info(
        &mut self,
        ctx: &egui::Context,
        page: &mut GamePage,
        card: &'static romset::Game,
        game: &'static romset::Game,
    ) -> Info {
        if page.saves_for != Some(game.id) {
            page.saves = Self::read_saves(ctx, game);
            page.saves_for = Some(game.id);
        }
        let versions = self.versions_of(card);
        let play = crate::link::play_for(game.id);
        Info {
            card,
            game,
            links: crate::link::title_links(card.id),
            link_ok: play.is_some(),
            machines: crate::link::title_machines(card.id),
            on_screen: play.map_or(2, crate::link::max_players),
            hosted: self.page_host(page, card, game.id),
            cabinet: crate::cabinet::cabinet_players(&game.controls),
            version_label: if versions.len() > 1 { library::version_label(game) } else { String::new() },
            versions,
        }
    }

    /// The page's host, choosing the first heard if it has none: of the
    /// version shown, `set`, else of another of the title's the player has
    /// (joining takes that version).
    fn page_host(&self, page: &mut GamePage, card: &'static romset::Game, set: &'static str) -> Option<Hosted> {
        if page.host.as_ref().is_some_and(|h| !library::is_version_of(h.0, card)) {
            page.host = None;
        }
        if page.host.is_none() {
            let others = self.versions_of(card).into_iter().map(|v| v.id).filter(|&v| v != set);
            page.host = std::iter::once(set).chain(others).find_map(|v| {
                let f = self.lan_hosts.iter().find(|f| f.game == v)?;
                Some((v, f.addr, f.name.clone()))
            });
        }
        let (hosts, addr, name) = page.host.as_ref()?;
        let found = self.lan_hosts.iter().find(|f| f.addr == *addr && f.game == *hosts);
        Some(Hosted {
            name: found.map_or_else(|| name.clone(), |f| f.name.clone()),
            players: found.map_or(0, |f| f.players),
            max: found.map_or(0, |f| f.max),
            open: found.is_some(),
        })
    }
}
