//! What the launcher lists, apart from how it draws it: the two views, the
//! grid's filters and sort, and the quick resume (the game and state the Y
//! button goes straight back to). Pure functions of the playable games, the
//! recently played and the save files, so they're tested without a window.
//!
//! The games are catalogue entries (`romset::catalogue::Entry`), Model 2's
//! and Model 3's alike; what runs a Model 2 machine takes the entry's `game`.

use romset::catalogue::{self, Entry, System};
use romset::{variants, BoardFamily, Kind, VariantKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many of the recently played the "Recent" filter shows.
pub const RECENT_SHOWN: usize = 8;

/// The sets the launcher lists among `games` (those whose ROMs are there):
/// the ready ones, and the experimental ones too with "Show experimental
/// games" on (`experimental`). A set left out is as if its ROMs were not
/// there: no card, no version, not among the recent, no quick resume.
pub fn shown(games: &[Entry], experimental: bool) -> Vec<Entry> {
    games.iter().copied().filter(|g| g.ready || experimental).collect()
}

/// The recently played among `games`: a set not listed (its ROMs gone, or
/// an experimental one hidden) is skipped, so it does not bring its
/// title's card forward either.
pub fn recent_among(recent: &[String], games: &[Entry]) -> Vec<String> {
    recent.iter().filter(|r| games.iter().any(|g| g.id == r.as_str())).cloned().collect()
}

/// Whether the set `played` (a title or one of its versions) is a version of
/// the card `game`: a title's card stands for its variants too.
pub fn is_version_of(played: &str, game: &Entry) -> bool {
    played == game.id || catalogue::title_of(played) == game.id
}

/// Where the card `game` is in `recent` (0 the latest played), by any of its
/// versions.
pub fn played_rank(recent: &[String], game: &Entry) -> Option<usize> {
    recent.iter().position(|r| is_version_of(r, game))
}

/// The cards to list among `games`, one a title: the titles, and where a
/// title's own set is not there, its one version, or the title's card over
/// the several that are (none of them is the title's: it only stands for
/// them, and [`chosen_version`] starts the first).
pub fn cards(games: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for g in games {
        let card = match g.parent {
            Some(p) if games.iter().any(|t| t.id == p) => continue,
            Some(p) if games.iter().filter(|o| o.parent == Some(p)).count() > 1 => catalogue::find(p).unwrap_or(*g),
            _ => *g,
        };
        if !out.iter().any(|c| c.id == card.id) {
            out.push(card);
        }
    }
    out
}

/// The versions of the card `card` among `games`, in the version list's
/// order: the title itself, then official revisions, regions, other boards,
/// prototypes and hacks (each kind in the table's order): every version
/// there is, none hidden. (A Model 3 title's in its table's order.)
pub fn versions(card: &Entry, games: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<(Option<VariantKind>, usize, Entry)> = Vec::new();
    for g in games {
        if g.id == card.id || g.parent != Some(card.id) {
            continue;
        }
        let (kind, order) = match variants::get(g.id) {
            Some(v) => (Some(v.kind), variants::all().iter().position(|x| x.id == g.id).unwrap_or(0)),
            None => (None, romset::games::model3::SETS.iter().position(|x| x.id == g.id).unwrap_or(0)),
        };
        out.push((kind, order, *g));
    }
    out.sort_by_key(|&(k, order, _)| (k, order));
    games.iter().copied().filter(|g| g.id == card.id).chain(out.into_iter().map(|o| o.2)).collect()
}

/// A version's name in the list: its label, or the title's own label ("Export").
pub fn version_label(g: &Entry) -> String {
    if g.system == System::Model3 {
        return if g.label.is_empty() { g.id } else { g.label }.to_string();
    }
    match variants::get(g.id) {
        Some(v) => v.label.to_string(),
        None => variants::parent_label(g.id).unwrap_or("Original").to_string(),
    }
}

/// The version of `card` the player chose (`chosen`: title to set), when it is
/// listed in `versions`; else the card's own.
pub fn chosen_version(card: Entry, versions: &[Entry], chosen: &BTreeMap<String, String>) -> Entry {
    chosen.get(card.id).and_then(|set| versions.iter().copied().find(|g| g.id == set)).unwrap_or_else(|| {
        versions.iter().copied().find(|g| g.id == card.id).or_else(|| versions.first().copied()).unwrap_or(card)
    })
}

/// The launcher's two views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    /// One game's preview over the whole window.
    #[default]
    Channels,
    /// Every game as a cover at once, with filters.
    Wall,
}

impl ViewMode {
    /// The name the settings file keeps it under.
    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Channels => "channels",
            ViewMode::Wall => "wall",
        }
    }

    pub fn parse(text: &str) -> Option<ViewMode> {
        [ViewMode::Channels, ViewMode::Wall].into_iter().find(|v| v.name() == text.trim().to_lowercase())
    }
}

/// The Wall's filter chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    /// The games played lately (`RECENT_SHOWN`).
    Recent,
    Kind(Kind),
}

impl Filter {
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Recent => "Recent",
            Filter::Kind(k) => k.label(),
        }
    }

    /// The chips to offer for `games`: All, Recent (when something has been
    /// played), then each kind that has a game.
    pub fn chips(games: &[Entry], recent: &[String]) -> Vec<Filter> {
        let mut chips = vec![Filter::All];
        if games.iter().any(|g| played_rank(recent, g).is_some_and(|i| i < RECENT_SHOWN)) {
            chips.push(Filter::Recent);
        }
        chips.extend(Kind::ALL.into_iter().filter(|k| games.iter().any(|g| g.kind == *k)).map(Filter::Kind));
        chips
    }

    pub fn keeps(self, game: &Entry, recent: &[String]) -> bool {
        match self {
            Filter::All => true,
            Filter::Recent => played_rank(recent, game).is_some_and(|i| i < RECENT_SHOWN),
            Filter::Kind(k) => game.kind == k,
        }
    }
}

/// The board families among `games`, for the Library's Filter panel; none
/// where they are all of one.
pub fn boards(games: &[Entry]) -> Vec<BoardFamily> {
    let there: Vec<_> = BoardFamily::ALL.into_iter().filter(|f| games.iter().any(|g| g.family() == *f)).collect();
    if there.len() < 2 {
        Vec::new()
    } else {
        there
    }
}

/// The games to list: those of `games` (the playable ones, whose ROMs are
/// there) that `filter` keeps, A to Z.
pub fn list(games: &[Entry], recent: &[String], filter: Filter) -> Vec<Entry> {
    let mut out: Vec<Entry> = games.iter().copied().filter(|g| filter.keeps(g, recent)).collect();
    out.sort_by_key(|g| (g.title, g.id));
    out
}

/// Where a game starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Power-on.
    New,
    /// Where it was left (`saves::resume_file`).
    Resume,
    /// A save slot: 0 the quick save.
    Slot(u8),
    /// The place a run from power-on replaced (`saves::before_file`).
    Before,
}

impl Start {
    /// What to call it: "where you left off", "quick save", "slot 2".
    pub fn label(self) -> String {
        match self {
            Start::New => "from the start".into(),
            Start::Resume => "where you left off".into(),
            Start::Slot(0) => "quick save".into(),
            Start::Slot(n) => format!("slot {n}"),
            Start::Before => "before that".into(),
        }
    }
}

/// Where a set can be picked up: its latest state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub from: Start,
    pub at: SystemTime,
    /// Why this build can't load it, if it can't.
    pub why_not: Option<&'static str>,
}

/// Where a set keeps what is its own in the data folder (its settings,
/// controls, saves and the like), as the settings code names it: a Model 2
/// set by its name (`topskatr`), a Model 3 set under `model3/`
/// (`model3/vf3a`, as the Model 3 player keeps it, `m3::menu::id_of`), so
/// the two boards' sets never share a folder.
pub fn home(entry: &Entry) -> String {
    match entry.system {
        System::Model2 => entry.id.to_string(),
        System::Model3 => crate::m3::menu::id_of(entry.id),
    }
}

/// A page of a game's settings, as a front end lists them for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    /// The picture styles and their rows (the Model 2 renderer's).
    Picture,
    /// Remapping, and the steering and pedals tuning.
    Controls,
    /// The aspect, fullscreen, the overlay (and for Model 3 the
    /// resolution).
    Display,
    /// The levels.
    Sound,
    /// Exact speed, smooth motion, run-ahead.
    Speed,
    /// The free play setting of a game that has one.
    FreePlay,
}

/// What a front end can offer for a set, whichever board it runs on: the
/// one place that says what differs, so a front end asks this rather than
/// the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offers {
    /// Its saved states can be listed and started from ([`saves_of`]).
    pub saves: bool,
    /// The pages of its own settings, in the order to list them (empty:
    /// none).
    pub settings: Vec<SettingsPage>,
    /// Play together: its title links (one screen or the network).
    pub together: bool,
    /// How many players one cabinet seats: from 2, the game page's Players
    /// and the Esc menu's Players row (`cabinet::cabinet_players` for a Model
    /// 2 game, `m3::binds::players` for a Model 3 set).
    pub players: usize,
}

/// What `entry` offers.
pub fn offers(entry: &Entry) -> Offers {
    match entry.system {
        System::Model2 => {
            let mut settings = vec![
                SettingsPage::Picture,
                SettingsPage::Controls,
                SettingsPage::Display,
                SettingsPage::Sound,
                SettingsPage::Speed,
            ];
            if crate::link::play_for(entry.id).is_some_and(|p| p.free_play.is_some()) {
                settings.push(SettingsPage::FreePlay);
            }
            Offers {
                saves: true,
                settings,
                together: crate::link::title_links(entry.id),
                players: entry.game.map_or(1, |g| crate::cabinet::cabinet_players(&g.controls)),
            }
        }
        // The Model 3 player's menu's pages (`m3::menu::offers`).
        System::Model3 => Offers {
            saves: true,
            settings: [
                SettingsPage::Picture,
                SettingsPage::Controls,
                SettingsPage::Display,
                SettingsPage::Sound,
                SettingsPage::Speed,
            ]
            .into_iter()
            .chain(romset::games::model3_link::has_free_play(entry.id).then_some(SettingsPage::FreePlay))
            .collect(),
            // A linked racer's link play (`m3::linked`), the Model 2 games' pages.
            together: crate::link::title_links(entry.id),
            players: crate::m3::binds::players(&model3::controls::of(entry.id)),
        },
    }
}

/// `entry`'s controls as the Controls page remaps them, with the player's
/// changes: a Model 2 game's manifest, the Model 3 player's for a Model 3
/// set (`m3::binds::controls_of`), its changes kept in its [`home`] (and
/// read from the set it borrows from while it has none of its own). A
/// Model 2 game's have its kind's profile in `joy` under them; a Model 3
/// set's have none yet.
pub fn bindings(entry: &Entry, joy: &crate::joy::Joy) -> romset::Bindings {
    match entry.game {
        Some(g) => crate::settings::load_bindings(g, joy.profile(g.cabinet)),
        None => crate::settings::load_bindings_of(
            &home(entry),
            bindings_parent(entry).as_deref(),
            crate::m3::binds::controls_of(entry.id),
            joy.profile(entry.cabinet),
        ),
    }
}

/// Keep the changes in `b`, `entry`'s bindings.
pub fn save_bindings(entry: &Entry, b: &romset::Bindings) {
    match entry.game {
        Some(g) => crate::settings::save_bindings(g, b),
        None => crate::settings::save_bindings_of(&home(entry), bindings_parent(entry).as_deref(), b),
    }
}

/// Where a Model 3 set's bindings are read from while it has none of its
/// own: the set it borrows from first, as its player reads them.
fn bindings_parent(entry: &Entry) -> Option<String> {
    entry.borrows.first().map(|b| crate::m3::menu::id_of(b))
}

/// The file of the state `from` of `entry` (None for power-on): where the
/// game was left, the quick save or a slot, in `saves::dir` of its
/// [`home`]. The same names for both boards.
pub fn state_file(entry: &Entry, from: Start) -> Option<PathBuf> {
    let home = home(entry);
    match from {
        Start::New => None,
        Start::Resume => Some(crate::saves::resume_file(&home)),
        Start::Slot(n) => Some(crate::saves::slot_file(&home, n)),
        Start::Before => Some(crate::saves::before_file(&home)),
    }
}

/// A state a game can be started from, as its Saves list names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub from: Start,
    /// "Where you left off", "Quick save", "Slot 2".
    pub name: String,
    /// Its file (there or not: [`crate::saves::read_info`] says when it
    /// was saved, by whom, whether this build loads it, its thumbnail).
    pub file: PathBuf,
}

/// `entry`'s states in the order to list them: where it was left, the
/// state before that (if there is one), the quick save, then the slots;
/// either board's, from its [`home`].
pub fn saves_of(entry: &Entry) -> Vec<Save> {
    let named = |from: Start| match from {
        Start::Resume => "Where you left off".to_string(),
        Start::Slot(0) => "Quick save".to_string(),
        Start::Slot(n) => format!("Slot {n}"),
        Start::New => "From the start".to_string(),
        Start::Before => "Before that".to_string(),
    };
    // (A slot says it is empty; the state before is only listed when it is there.)
    [Start::Resume, Start::Before]
        .into_iter()
        .chain((0..crate::menu::SLOTS).map(Start::Slot))
        .filter_map(|from| Some(Save { from, name: named(from), file: state_file(entry, from)? }))
        .filter(|s| s.from != Start::Before || s.file.exists())
        .collect()
}

/// The states saved in `dir` (a game's `saves` folder) and when each was
/// written: the resume state, the quick save and the numbered slots.
pub fn saved_in(dir: &Path) -> Vec<(Start, SystemTime)> {
    let files = std::iter::once(("resume.save".to_string(), Start::Resume)).chain(
        (0..crate::menu::SLOTS)
            .map(|n| (if n == 0 { "quick.save".to_string() } else { format!("slot{n}.save") }, Start::Slot(n))),
    );
    files
        .filter_map(|(name, start)| {
            let time = std::fs::metadata(dir.join(name)).and_then(|m| m.modified()).ok()?;
            Some((start, time))
        })
        .collect()
}

/// The latest of `saved`.
pub fn latest(saved: &[(Start, SystemTime)]) -> Option<(Start, SystemTime)> {
    saved.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a })
}

/// The quick resume: the game last played and the state to pick it up from.
#[derive(Clone, Copy)]
pub struct Continue {
    pub game: Entry,
    pub from: Start,
}

/// The game last played among `games` (`recent` is most recent first) and
/// its latest state (`saved` lists a game's), else from the start; none if
/// nothing has been played.
pub fn quick_resume(
    games: &[Entry],
    recent: &[String],
    saved: impl Fn(&Entry) -> Vec<(Start, SystemTime)>,
) -> Option<Continue> {
    let game = recent.iter().find_map(|r| games.iter().copied().find(|g| g.id == r))?;
    Some(match latest(&saved(&game)) {
        Some((from, _)) => Continue { game, from },
        None => Continue { game, from: Start::New },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn games(ids: &[&str]) -> Vec<Entry> {
        ids.iter().map(|id| catalogue::find(id).unwrap()).collect()
    }

    fn ids(list: &[Entry]) -> Vec<&'static str> {
        list.iter().map(|g| g.id).collect()
    }

    fn recent(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    const SET: [&str; 6] = ["topskatr", "hotd", "vf2", "stcc", "srallyc", "vcop"];

    #[test]
    fn views_round_trip_through_their_names() {
        for v in [ViewMode::Channels, ViewMode::Wall] {
            assert_eq!(ViewMode::parse(v.name()), Some(v));
        }
        assert_eq!(ViewMode::parse(" Wall "), Some(ViewMode::Wall));
        assert_eq!(ViewMode::parse("grid"), None);
    }

    #[test]
    fn chips_are_the_kinds_present() {
        let none = recent(&[]);
        let chips =
            |ids: &[&str], r: &[String]| Filter::chips(&games(ids), r).iter().map(|f| f.label()).collect::<Vec<_>>();
        assert_eq!(chips(&SET, &none), ["All", "Racing", "Fighting", "Shooting", "Sports"]);
        // Nothing of a kind, no chip for it; Recent once something is played.
        assert_eq!(chips(&["hotd", "vcop"], &none), ["All", "Shooting"]);
        assert_eq!(chips(&["hotd", "vcop"], &recent(&["vcop"])), ["All", "Recent", "Shooting"]);
        // A played game that isn't here doesn't make Recent.
        assert_eq!(chips(&["hotd"], &recent(&["topskatr"])), ["All", "Shooting"]);
    }

    #[test]
    fn a_board_filter_needs_two_families() {
        // Every game here is of one family, so it has no filter; a family's
        // filter keeps its games.
        let g = games(&SET);
        assert!(boards(&g).is_empty());
        let family = g[0].family();
        assert!(g.iter().all(|e| e.family() == family));
    }

    #[test]
    fn filters_keep_what_they_name() {
        let g = games(&SET);
        let r = recent(&["vf2", "hotd"]);
        let by = |f| ids(&list(&g, &r, f));
        assert_eq!(by(Filter::All).len(), 6);
        assert_eq!(by(Filter::Kind(Kind::Racing)), ["srallyc", "stcc"]);
        assert_eq!(by(Filter::Kind(Kind::Fighting)), ["vf2"]);
        assert_eq!(by(Filter::Kind(Kind::Shooting)), ["hotd", "vcop"]);
        assert_eq!(by(Filter::Kind(Kind::Sports)), ["topskatr"]);
        assert_eq!(by(Filter::Recent), ["hotd", "vf2"], "A to Z, even among the recent");
    }

    #[test]
    fn only_games_given_are_listed() {
        // The ROMs a player has are the games: a set that isn't passed in
        // never shows, whatever the played list says.
        let g = games(&["hotd"]);
        let r = recent(&["topskatr", "hotd"]);
        for f in [Filter::All, Filter::Recent, Filter::Kind(Kind::Sports)] {
            assert!(!ids(&list(&g, &r, f)).contains(&"topskatr"));
        }
    }

    #[test]
    fn every_game_has_a_genre_and_every_kind_a_game() {
        for g in romset::games::ALL {
            assert!(!g.genre.is_empty(), "{}", g.id);
        }
        for k in Kind::ALL {
            assert!(romset::games::ALL.iter().any(|g| g.kind == k), "{k:?}");
        }
    }

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn the_latest_state_wins() {
        assert_eq!(latest(&[]), None);
        let s = [(Start::Resume, at(10)), (Start::Slot(0), at(30)), (Start::Slot(2), at(20))];
        assert_eq!(latest(&s), Some((Start::Slot(0), at(30))));
    }

    #[test]
    fn quick_resume_is_the_last_game_and_its_latest_state() {
        let g = games(&SET);
        let states = |e: &Entry| match e.id {
            "hotd" => vec![(Start::Resume, at(100)), (Start::Slot(3), at(200))],
            _ => Vec::new(),
        };
        // The latest played among the games present (the unlisted skipped).
        let c = quick_resume(&g, &recent(&["gone", "hotd", "vf2"]), states).unwrap();
        assert_eq!((c.game.id, c.from), ("hotd", Start::Slot(3)));
        // With no save, from the start.
        let c = quick_resume(&g, &recent(&["vf2", "hotd"]), states).unwrap();
        assert_eq!((c.game.id, c.from), ("vf2", Start::New));
        // Nothing played (or nothing played is here): no quick resume.
        assert!(quick_resume(&g, &recent(&[]), states).is_none());
        assert!(quick_resume(&g, &recent(&["gone"]), states).is_none());
    }

    #[test]
    fn saved_states_are_read_from_the_folder() {
        let dir = std::env::temp_dir().join(format!("remodel-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(saved_in(&dir).is_empty());
        for name in ["resume.save", "slot2.save", "slot9.save", "notes.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let found: Vec<Start> = saved_in(&dir).iter().map(|s| s.0).collect();
        assert_eq!(found, [Start::Resume, Start::Slot(2)], "slot 9 is past the slots listed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_boards_are_offered_where_there_are_two() {
        // Model 2 alone: none, as on main.
        assert!(boards(&games(&SET)).is_empty());
        // Both: one each, in the families' order.
        let mut all: Vec<Entry> = romset::games::ALL.iter().map(|g| Entry::model2(g)).collect();
        all.extend(romset::games::model3::SETS.iter().copied());
        let cards = cards(&all);
        assert_eq!(boards(&cards), BoardFamily::ALL);
        // One card a title: the Model 3 versions sit under theirs.
        let m3: Vec<&str> = cards.iter().filter(|c| c.family() == BoardFamily::Model3).map(|c| c.id).collect();
        assert!(m3.contains(&"von2") && !m3.contains(&"von2a") && !m3.contains(&"spikeofe"), "{m3:?}");
        let von2 = catalogue::find("von2").unwrap();
        assert_eq!(ids(&versions(&von2, &all)), ["von2", "von2a", "von2o", "von254g"]);
        assert_eq!(version_label(&catalogue::find("von254g").unwrap()), "Ver. 5.4g");
        assert_eq!(version_label(&catalogue::find("von2a").unwrap()), "von2a");
    }

    /// A Model 3 set played last is the quick resume, at its latest state
    /// as a Model 2 game's is, from its own folder.
    #[test]
    fn quick_resume_takes_model3_as_model2() {
        let mut g = games(&SET);
        g.push(catalogue::find("vf3a").unwrap());
        let states = |e: &Entry| match e.id {
            "vf3a" => vec![(Start::Slot(0), at(300)), (Start::Resume, at(200))],
            _ => vec![(Start::Resume, at(100))],
        };
        let c = quick_resume(&g, &recent(&["vf3a", "hotd"]), states).unwrap();
        assert_eq!((c.game.id, c.from), ("vf3a", Start::Slot(0)));
        let c = quick_resume(&g, &recent(&["vf3a", "hotd"]), |_| Vec::new()).unwrap();
        assert_eq!((c.game.id, c.from), ("vf3a", Start::New));
        let vf3a = catalogue::find("vf3a").unwrap();
        let hotd = catalogue::find("hotd").unwrap();
        assert_eq!(home(&vf3a), "model3/vf3a");
        assert_eq!(home(&hotd), "hotd");
        let data = crate::settings::data_dir();
        assert_eq!(state_file(&vf3a, Start::Resume), Some(data.join("model3/vf3a/saves/resume.save")));
        assert_eq!(state_file(&vf3a, Start::Slot(2)), Some(data.join("model3/vf3a/saves/slot2.save")));
        assert_eq!(state_file(&hotd, Start::Slot(0)), Some(data.join("hotd/saves/quick.save")));
        assert_eq!(state_file(&hotd, Start::New), None);
        assert!(is_version_of("vf3c", &catalogue::find("vf3a").unwrap()));
        assert_eq!(played_rank(&recent(&["hotd", "vf3c"]), &catalogue::find("vf3a").unwrap()), Some(1));
    }

    /// What each board's set offers: a Model 3 set its player's pages and
    /// no linking; a Model 2 game everything, free play where it has it.
    /// (Either board's has a live preview, `crate::preview`.)
    #[test]
    fn offers_say_what_each_board_has() {
        let hotd = offers(&catalogue::find("hotd").unwrap());
        assert!(hotd.saves && !hotd.together);
        assert_eq!(hotd.settings.len(), 5);
        let daytona = offers(&catalogue::find("daytona").unwrap());
        assert!(daytona.together && daytona.settings.contains(&SettingsPage::FreePlay));
        let vf3a = offers(&catalogue::find("vf3a").unwrap());
        assert!(vf3a.saves);
        assert_eq!(
            vf3a.settings,
            [
                SettingsPage::Picture,
                SettingsPage::Controls,
                SettingsPage::Display,
                SettingsPage::Sound,
                SettingsPage::Speed
            ]
        );
        assert!(!vf3a.together);
        let scud = offers(&catalogue::find("scud").unwrap());
        assert!(scud.together && scud.settings.contains(&SettingsPage::FreePlay), "a linked Model 3 racer");
        // Who plays P1 and P2: a game of two players' controls, either board's.
        let players = |id: &str| offers(&catalogue::find(id).unwrap()).players;
        assert_eq!((players("vf2"), players("vf3a"), players("vs2"), players("lostwsga")), (2, 2, 2, 2));
        assert_eq!((players("daytona"), players("daytona2"), players("scud"), players("von2")), (1, 1, 1, 1));
    }

    /// A game's Saves list: where it was left, the quick save, the slots,
    /// in its own folder, either board's.
    #[test]
    fn saves_are_listed_from_the_games_own_folder() {
        let vf3a = catalogue::find("vf3a").unwrap();
        let saves = saves_of(&vf3a);
        let names: Vec<&str> = saves.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Where you left off", "Quick save", "Slot 1", "Slot 2", "Slot 3", "Slot 4"]);
        let dir = crate::saves::dir("model3/vf3a");
        assert!(saves.iter().all(|s| s.file.parent() == Some(dir.as_path())));
        assert_eq!(saves[1].file, dir.join("quick.save"));
        let hotd = saves_of(&catalogue::find("hotd").unwrap());
        assert_eq!(hotd[0].file, crate::saves::resume_file("hotd"));
    }

    /// What the launcher remaps for a Model 3 set is what its player plays
    /// by: the same manifest, the changes in the same file, and a version
    /// reads its title's until it has its own.
    #[test]
    fn a_model3_sets_bindings_are_its_players() {
        let scud = catalogue::find("scud").unwrap();
        let joy = crate::joy::Joy::empty();
        let mut b = bindings(&scud, &joy);
        let controls = crate::m3::binds::controls_of("scud");
        assert!(std::ptr::eq(b.controls(), controls), "the player's manifest");
        let before = b.overrides();
        let slot = b.slots().iter().find(|s| matches!(s.0, romset::bindings::Slot::Button(_))).unwrap().0;
        b.capture(slot, None, romset::bindings::Capture::Key("KeyJ".into()), romset::bindings::RESERVED_KEYS).unwrap();
        save_bindings(&scud, &b);
        let file = crate::settings::data_dir().join("model3/scud/controls.txt");
        assert!(std::fs::read_to_string(&file).unwrap().contains("KeyJ"));
        // The player's read (`m3::run`: its place, its borrowed set's).
        let theirs = crate::settings::load_bindings_of("model3/scud", None, controls, &Default::default());
        assert_eq!(theirs.overrides(), b.overrides());
        assert_ne!(theirs.overrides(), before);
        // scudplus borrows from scud: it reads scud's until it has its own.
        let plus = catalogue::find("scudplus").unwrap();
        assert_eq!(bindings(&plus, &joy).overrides(), b.overrides());
        let _ = std::fs::remove_file(file);
    }

    /// Every set there is: Model 2's titles and variants, and Model 3's.
    fn everything() -> Vec<Entry> {
        let mut all: Vec<Entry> = romset::games::ALL.iter().map(|g| Entry::model2(g)).collect();
        all.extend(romset::variants::all().iter().filter_map(|v| catalogue::find(v.id)));
        all.extend(romset::games::model3::SETS.iter().copied());
        all
    }

    /// By default the launcher lists every Model 2 game and the seven
    /// Model 3 titles ready for release; the setting brings the rest.
    #[test]
    fn the_default_lists_the_ready_model3_titles_and_model2() {
        let all = everything();
        let model3 = |list: &[Entry]| -> Vec<&'static str> {
            let mut ids: Vec<_> = cards(list).iter().filter(|c| c.system == System::Model3).map(|c| c.id).collect();
            ids.sort_unstable();
            ids
        };
        let model2 = |list: &[Entry]| list.iter().filter(|c| c.system == System::Model2).count();
        let off = shown(&all, false);
        assert_eq!(
            model3(&off),
            [
                "bass", "daytona2", "eca", "fvipers2", "harley", "lemans24", "lostwsga", "oceanhun", "scud",
                "skichamp", "srally2", "swtrilgy", "vf3a", "vs2"
            ]
        );
        assert_eq!(model2(&off), model2(&all), "every Model 2 set");
        let on = shown(&all, true);
        assert_eq!(on.len(), all.len(), "the setting shows every set");
        assert_eq!(model3(&on).len(), 19);
        // A ready title's broken versions only with the setting on.
        let vs2 = catalogue::find("vs2").unwrap();
        assert!(!ids(&versions(&vs2, &off)).contains(&"vs298"));
        assert!(ids(&versions(&vs2, &on)).contains(&"vs298"));
        let srally2 = catalogue::find("srally2").unwrap();
        assert_eq!(ids(&versions(&srally2, &off)), ["srally2", "srally2x"]);
        assert_eq!(ids(&versions(&srally2, &on)), ["srally2", "srally2x", "srally2p", "srally2pa"]);
        // Its ROMs alone (no vs2): no card either.
        assert!(cards(&shown(&games(&["vs298", "hotd"]), false)).iter().all(|c| c.id == "hotd"));
    }

    /// Two versions without their title's own set (`scud.zip` holding
    /// `scuda`) are one card, and it starts one that is there.
    #[test]
    fn versions_without_their_title_share_a_card() {
        for (there, title) in [(["scuda", "scudplus"], "scud"), (["vf3", "vf3d"], "vf3a"), (["vcopa", "vcop2"], "")] {
            let g = games(&there);
            let c = cards(&g);
            if title.is_empty() {
                assert_eq!(ids(&c), there, "one version alone is its own card");
                continue;
            }
            assert_eq!(ids(&c), [title]);
            let v = versions(&c[0], &g);
            assert_eq!(ids(&v), there);
            assert_eq!(chosen_version(c[0], &v, &BTreeMap::new()).id, there[0]);
            assert!(played_rank(&recent(&[there[1]]), &c[0]).is_some());
        }
        // Any two versions of any title, of either board.
        let all = everything();
        for t in all.iter().filter(|t| t.parent.is_none()) {
            let v: Vec<Entry> = all.iter().copied().filter(|g| g.parent == Some(t.id)).take(2).collect();
            assert!(v.len() < 2 || ids(&cards(&v)) == [t.id], "{}", t.id);
        }
    }

    /// Promoting a title is the catalogue's one word: an entry made ready
    /// is listed, with its versions, and nothing else changes.
    #[test]
    fn a_title_made_ready_is_listed() {
        let mut all = games(&["hotd", "von2", "von2a", "vf3a"]);
        assert_eq!(ids(&cards(&shown(&all, false))), ["hotd", "vf3a"]);
        for e in all.iter_mut().filter(|e| catalogue::title_of(e.id) == "von2") {
            e.ready = true;
        }
        assert_eq!(ids(&cards(&shown(&all, false))), ["hotd", "von2", "vf3a"]);
        assert_eq!(ids(&versions(&all[1], &shown(&all, false))), ["von2", "von2a"]);
    }

    /// A hidden game played lately neither lists nor resumes, nor brings
    /// its title's card into Recent.
    #[test]
    fn a_hidden_game_played_lately_stays_hidden() {
        let g = shown(&games(&["hotd", "vf2", "von2", "vs2", "vs298"]), false);
        let r = recent(&["von2", "vs298", "vf2"]);
        let among = recent_among(&r, &g);
        assert_eq!(among, ["vf2"]);
        assert_eq!(ids(&list(&cards(&g), &among, Filter::All)), ["hotd", "vf2", "vs2"]);
        assert_eq!(ids(&list(&cards(&g), &among, Filter::Recent)), ["vf2"]);
        let c = quick_resume(&g, &r, |_| Vec::new()).unwrap();
        assert_eq!(c.game.id, "vf2");
        assert!(!ids(&g).contains(&"von2") && !ids(&g).contains(&"vs298"));
    }

    #[test]
    fn states_are_named() {
        assert_eq!(Start::Slot(0).label(), "quick save");
        assert_eq!(Start::Slot(3).label(), "slot 3");
        assert_eq!(Start::Resume.label(), "where you left off");
    }
}
