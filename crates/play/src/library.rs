//! What the launcher lists, apart from how it draws it: the two views, the
//! grid's filters and sort, and the quick resume (the game and state the Y
//! button goes straight back to). Pure functions of the playable games, the
//! recently played and the save files, so they're tested without a window.

use romset::{variants, BoardFamily, Game, Kind, VariantKind};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

/// How many of the recently played the "Recent" filter shows.
pub const RECENT_SHOWN: usize = 8;

/// Whether the set `played` (a title or one of its versions) is a version of
/// the card `game`: a title's card stands for its variants too.
pub fn is_version_of(played: &str, game: &Game) -> bool {
    played == game.id || variants::get(played).is_some_and(|v| v.parent == game.id)
}

/// Where the card `game` is in `recent` (0 the latest played), by any of its
/// versions.
pub fn played_rank(recent: &[String], game: &Game) -> Option<usize> {
    recent.iter().position(|r| is_version_of(r, game))
}

/// The cards to list among `games`: the titles, and a variant whose title is
/// not among them (only its own ROMs are there).
pub fn cards(games: &[&'static Game]) -> Vec<&'static Game> {
    games
        .iter()
        .copied()
        .filter(|g| variants::get(g.id).is_none_or(|v| !games.iter().any(|t| t.id == v.parent)))
        .collect()
}

/// The versions of the card `card` among `games`, in the version list's
/// order: the title itself, then official revisions, regions, other boards,
/// prototypes and hacks (each kind in the table's order): every version
/// there is, none hidden.
pub fn versions(card: &Game, games: &[&'static Game]) -> Vec<&'static Game> {
    let mut out: Vec<(VariantKind, usize, &'static Game)> = Vec::new();
    for g in games {
        if g.id == card.id {
            continue;
        }
        let Some(v) = variants::get(g.id).filter(|v| v.parent == card.id) else { continue };
        let order = variants::all().iter().position(|x| x.id == g.id).unwrap_or(0);
        out.push((v.kind, order, g));
    }
    out.sort_by_key(|&(k, order, _)| (k, order));
    games.iter().copied().filter(|g| g.id == card.id).chain(out.into_iter().map(|o| o.2)).collect()
}

/// A version's name in the list: its label, or the title's own label ("Export").
pub fn version_label(g: &Game) -> String {
    match variants::get(g.id) {
        Some(v) => v.label.to_string(),
        None => variants::parent_label(g.id).unwrap_or("Original").to_string(),
    }
}

/// The version of `card` the player chose (`chosen`: title to set), when it is
/// listed in `versions`; else the card's own.
pub fn chosen_version(
    card: &'static Game,
    versions: &[&'static Game],
    chosen: &BTreeMap<String, String>,
) -> &'static Game {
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
    /// A family of boards (the Wall's, where the games span two).
    Board(BoardFamily),
}

impl Filter {
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Recent => "Recent",
            Filter::Kind(k) => k.label(),
            Filter::Board(f) => f.name(),
        }
    }

    /// The chips to offer for `games`: All, Recent (when something has been
    /// played), then each kind that has a game.
    pub fn chips(games: &[&Game], recent: &[String]) -> Vec<Filter> {
        let mut chips = vec![Filter::All];
        if games.iter().any(|g| played_rank(recent, g).is_some_and(|i| i < RECENT_SHOWN)) {
            chips.push(Filter::Recent);
        }
        chips.extend(Kind::ALL.into_iter().filter(|k| games.iter().any(|g| g.kind == *k)).map(Filter::Kind));
        chips
    }

    /// A filter for each board family among `games`; none where they are
    /// all of one.
    pub fn boards(games: &[&Game]) -> Vec<Filter> {
        let present = BoardFamily::ALL.into_iter().filter(|f| games.iter().any(|g| g.board.family() == *f));
        let boards: Vec<Filter> = present.map(Filter::Board).collect();
        if boards.len() < 2 {
            Vec::new()
        } else {
            boards
        }
    }

    fn keeps(self, game: &Game, recent: &[String]) -> bool {
        match self {
            Filter::All => true,
            Filter::Recent => played_rank(recent, game).is_some_and(|i| i < RECENT_SHOWN),
            Filter::Kind(k) => game.kind == k,
            Filter::Board(f) => game.board.family() == f,
        }
    }
}

/// The games to list: those of `games` (the playable ones, whose ROMs are
/// there) that `filter` keeps, A to Z.
pub fn list(games: &[&'static Game], recent: &[String], filter: Filter) -> Vec<&'static Game> {
    let mut out: Vec<&'static Game> = games.iter().copied().filter(|g| filter.keeps(g, recent)).collect();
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

/// Where a set can be picked up: its latest state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub from: Start,
    pub at: SystemTime,
    /// Why this build can't load it, if it can't.
    pub why_not: Option<&'static str>,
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
    pub game: &'static Game,
    pub from: Start,
}

/// The game last played among `games` (`recent` is most recent first) and
/// its latest state (`saved` lists a game's), else from the start; none if
/// nothing has been played.
pub fn quick_resume(
    games: &[&'static Game],
    recent: &[String],
    saved: impl Fn(&str) -> Vec<(Start, SystemTime)>,
) -> Option<Continue> {
    let game = recent.iter().find_map(|r| games.iter().copied().find(|g| g.id == r))?;
    Some(match latest(&saved(game.id)) {
        Some((from, _)) => Continue { game, from },
        None => Continue { game, from: Start::New },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn games(ids: &[&str]) -> Vec<&'static Game> {
        ids.iter().map(|id| romset::games::find(id).unwrap()).collect()
    }

    fn ids(list: &[&Game]) -> Vec<&'static str> {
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
        assert_eq!(Filter::boards(&g).len(), if BoardFamily::ALL.len() < 2 { 0 } else { 2 });
        let family = g[0].board.family();
        assert_eq!(list(&g, &[], Filter::Board(family)).len(), g.len());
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
        let states = |set: &str| match set {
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
}
