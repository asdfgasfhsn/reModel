//! What a front end lists, whichever board a set runs on: a small entry
//! for each set (its title, year, genre, the launcher's kind, the title it
//! is a version of, its board), board-neutral, so the launcher's cards,
//! versions, filters and sort treat a Model 2 game and a Model 3 one alike.
//!
//! A Model 2 entry is made from its [`Game`] (a title of
//! [`crate::games::ALL`] or a variant resolved) and leads back to it: the
//! code that runs a Model 2 machine keeps using the `Game`. The Model 3
//! sets have no manifests (their loader goes by socket numbers,
//! `crates/model3/src/rom.rs`); their entries are a table of their own,
//! [`crate::games::model3::SETS`], from what `docs/games/` says of them.
//!
//! [`SERIES`] groups titles of either board into series (Daytona USA and
//! Daytona USA 2), for a front end to group or filter by.

use crate::{BoardFamily, Cabinet, Controls, Game, Kind};

/// The board family a set runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum System {
    Model2,
    Model3,
}

impl System {
    pub const ALL: [System; 2] = [System::Model2, System::Model3];

    /// The launcher's name for it (its filter chip and its tiles' badge).
    pub fn label(self) -> &'static str {
        match self {
            System::Model2 => "Model 2",
            System::Model3 => "Model 3",
        }
    }
}

/// One set as a front end lists it.
#[derive(Clone, Copy)]
pub struct Entry {
    /// The set's name (`topskatr`, `von2a`).
    pub id: &'static str,
    pub title: &'static str,
    /// Year of release as the title screen's copyright line gives it; None
    /// where nobody has noted it (most Model 3 sets, so far).
    pub year: Option<u16>,
    /// What sort of game it is in a few words, as the launcher shows it.
    pub genre: &'static str,
    /// The launcher's filter it falls under.
    pub kind: Kind,
    /// The kind of cabinet it is played on (a Model 2 set's is its game's,
    /// [`Game::cabinet`]; a Model 3 version takes its title's).
    pub cabinet: Cabinet,
    /// The title's set this one is a version of (its card); None: a title.
    pub parent: Option<&'static str>,
    pub system: System,
    /// The Model 2 game, for a Model 2 set.
    pub game: Option<&'static Game>,
    /// A Model 3 set: the sets it borrows the chips it lacks from, nearest
    /// first (`make m3-play`'s `PARENTS`).
    pub borrows: &'static [&'static str],
    /// A Model 3 set: its name in a title's version list (empty: the set's
    /// own name). A Model 2 set's comes from [`crate::variants`].
    pub label: &'static str,
    /// A Model 3 set: a line about the version for the list.
    pub note: &'static str,
    /// Ready for release: listed by default. A set that is not (every
    /// Model 2 set is) is experimental: the launcher lists it only with
    /// "Show experimental games" on, marked so (docs/play.md, "Model 3
    /// sets"). Set per title in `games/model3.rs`, its versions taking
    /// the title's unless known broken.
    pub ready: bool,
    /// A frame of the attract mode (counted from power-on, no inputs, a new
    /// cabinet) that shows the game well: where the launcher's live preview
    /// starts (`crate::Game::attract_frame` for a Model 2 set; a Model 3
    /// title's in `games/model3.rs`, its versions taking it).
    pub attract_frame: u64,
    /// Output level in dB on top of the player's levels, added to both the
    /// sound board's and the music board's, standing in for the cabinet
    /// amplifier's volume pot so games play at similar loudness
    /// ([`Game::volume_db`] for a Model 2 set; a Model 3 title's in
    /// `games/model3.rs`, its versions taking it). A listening choice: the
    /// ROMs don't set the analog gain.
    pub volume_db: f32,
}

impl Entry {
    /// The entry for the Model 2 game `g` (a title, or a variant resolved).
    pub fn model2(g: &'static Game) -> Entry {
        Entry {
            id: g.id,
            title: g.title,
            year: Some(g.year),
            genre: g.genre,
            kind: g.kind,
            cabinet: g.cabinet,
            parent: crate::variants::get(g.id).map(|v| v.parent),
            system: System::Model2,
            game: Some(g),
            borrows: &[],
            label: "",
            note: "",
            ready: true,
            attract_frame: g.attract_frame,
            volume_db: g.volume_db,
        }
    }

    /// The family of boards it runs on (the scope `board-<family>`).
    pub fn family(&self) -> BoardFamily {
        match (self.game, self.system) {
            (Some(g), _) => g.board.family(),
            (None, System::Model2) => BoardFamily::Model2,
            (None, System::Model3) => BoardFamily::Model3,
        }
    }

    /// The board's name, as the launcher's facts show it ("Model 2B").
    pub fn board_name(&self) -> &'static str {
        match self.game {
            Some(g) => g.board.name(),
            None => self.system.label(),
        }
    }

    /// Its controls: a Model 2 game's manifest, a Model 3 set's
    /// ([`crate::games::model3_controls`]), so a front end draws both alike.
    pub fn controls(&self) -> &'static Controls {
        match self.game {
            Some(g) => &g.controls,
            None => crate::games::model3_controls::of(self.id),
        }
    }
}

/// One set is one entry, whichever board's (two entries of a set are the
/// same set).
impl PartialEq for Entry {
    fn eq(&self, other: &Entry) -> bool {
        self.id == other.id && self.system == other.system
    }
}

impl Eq for Entry {}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({}, {})", self.id, self.system.label())
    }
}

/// A series: titles of either board that a front end can group, as their
/// names and the games' own title screens make them one line of games.
/// Only a series with two titles or more in the catalogue is listed.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Series {
    /// Its name for a file or a command line, lower case and one word.
    pub id: &'static str,
    /// Its name as a front end shows it.
    pub name: &'static str,
    /// Its titles' own sets (each a card), oldest first.
    pub titles: &'static [&'static str],
}

/// Every series, A to Z by name.
pub static SERIES: [Series; 7] = [
    Series { id: "daytona", name: "Daytona USA", titles: &["daytona", "daytona2"] },
    Series { id: "fvipers", name: "Fighting Vipers", titles: &["fvipers", "fvipers2"] },
    Series { id: "srally", name: "Sega Rally", titles: &["srallyc", "srally2"] },
    Series { id: "vcop", name: "Virtua Cop", titles: &["vcop", "vcop2"] },
    Series { id: "vf", name: "Virtua Fighter", titles: &["vf2", "vf3a"] },
    Series { id: "vstriker", name: "Virtua Striker", titles: &["vstriker", "vs2"] },
    Series { id: "virtualon", name: "Virtual-On", titles: &["von", "von2"] },
];

impl Series {
    /// The series `id` (its one-word name).
    pub fn find(id: &str) -> Option<&'static Series> {
        SERIES.iter().find(|s| s.id == id)
    }
}

/// The series the set `id` (a title or one of its versions) is part of.
pub fn series_of(id: &str) -> Option<&'static Series> {
    let title = title_of(id);
    SERIES.iter().find(|s| s.titles.contains(&title))
}

impl Entry {
    /// The series this set's title is part of, if it is one of a series.
    pub fn series(&self) -> Option<&'static Series> {
        series_of(self.id)
    }
}

/// The Model 3 set `id`'s entry.
pub fn model3(id: &str) -> Option<&'static Entry> {
    crate::games::model3::SETS.iter().find(|e| e.id == id)
}

/// The game's own output level for set `id`, in dB ([`Entry::volume_db`]):
/// 0 for a set the catalogue does not know.
pub fn volume_db(id: &str) -> f32 {
    find(id).map_or(0.0, |e| e.volume_db)
}

/// The set `id` as a front end lists it: a Model 3 set, or a Model 2 title
/// or variant ([`crate::games::playable`]).
pub fn find(id: &str) -> Option<Entry> {
    model3(id).copied().or_else(|| crate::games::playable(id).map(Entry::model2))
}

/// The title's own set for `id`: the card it is a version of, else `id`.
pub fn title_of(id: &str) -> &str {
    match model3(id) {
        Some(e) => e.parent.unwrap_or(e.id),
        None => crate::variants::title_of(id),
    }
}

/// A set as a message names it: the title, and the version where it has one
/// ("Top Skater (Japan)", "Daytona USA 2 (Power Edition)").
pub fn display_name(id: &str) -> String {
    match model3(id) {
        Some(e) if e.parent.is_some() => format!("{} ({})", e.title, if e.label.is_empty() { e.id } else { e.label }),
        Some(e) => e.title.to_string(),
        None => crate::variants::display_name(id),
    }
}

/// The refusal of a save state of set `saved` by a machine running `this`
/// (both boards' players): another version of the same title, or another
/// game, each by its display name.
pub fn another_version(saved: &str, this: &str) -> String {
    let same_title = title_of(saved) == title_of(this);
    format!(
        "this save state is from {}: it is for {}, this is {}; states only load into the version they were saved in",
        if same_title { "another version of the game" } else { "another game" },
        display_name(saved),
        display_name(this)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::model3::SETS;

    /// A state of another set is refused by name, on either board.
    #[test]
    fn another_versions_state_is_refused_by_name() {
        let m = another_version("topskatrj", "topskatru");
        assert!(m.contains("another version of the game") && m.contains("Top Skater (Japan)"), "{m}");
        assert!(m.contains("Top Skater (USA)"), "{m}");
        assert!(another_version("topskatr", "vcop").contains("another game"));
        let m = another_version("vf3a", "scud");
        assert!(m.contains("another game") && m.contains(&display_name("vf3a")), "{m}");
        let (version, title) = SETS.iter().find_map(|e| Some((e.id, e.parent?))).unwrap();
        let m = another_version(version, title);
        assert!(m.contains("another version of the game") && m.contains(&display_name(version)), "{m}");
    }

    #[test]
    fn ids_are_unique_across_both_boards() {
        let mut seen = std::collections::HashSet::new();
        let model2 = crate::games::ALL.iter().map(|g| g.id).chain(crate::variants::all().iter().map(|v| v.id));
        for id in model2.chain(SETS.iter().map(|e| e.id)) {
            assert!(seen.insert(id), "{id} twice");
        }
    }

    #[test]
    fn model3_versions_name_a_title_of_their_own_board() {
        for e in SETS {
            assert_eq!(e.system, System::Model3, "{}", e.id);
            assert!(e.game.is_none(), "{}", e.id);
            assert!(!e.title.is_empty() && !e.genre.is_empty(), "{}", e.id);
            if let Some(p) = e.parent {
                let title = model3(p).unwrap_or_else(|| panic!("{}: parent {p} is not a Model 3 set", e.id));
                assert!(title.parent.is_none(), "{}: {p} is a version itself", e.id);
                assert_eq!(title.title, e.title, "{}: a version has its title's name", e.id);
            }
            for b in e.borrows {
                assert!(model3(b).is_some(), "{}: borrows from {b}, not a Model 3 set", e.id);
                assert_ne!(*b, e.id);
            }
        }
    }

    /// The Virtua Striker 2 sets that are only programs borrow the data
    /// their program reads: the '99 programs the '99 data
    /// (docs/games/vs2.md).
    #[test]
    fn vs2_program_sets_borrow_their_own_data() {
        for (set, from) in [("vs215o", "vs215"), ("vs299", "vs2v991"), ("vs29915", "vs2v991")] {
            assert_eq!(find(set).unwrap().borrows, &[from][..], "{set}");
        }
    }

    /// The first release candidates are the titles listed by default, with
    /// their versions but the broken ones; every other Model 3 set is
    /// experimental, and every Model 2 set ready (docs/play.md, "Model 3
    /// sets").
    #[test]
    fn the_ready_model3_sets_are_the_release_candidates() {
        let ready: Vec<&str> = SETS.iter().filter(|e| e.ready).map(|e| e.id).collect();
        let titles = [
            "vf3a", "scud", "srally2", "vs2", "harley", "daytona2", "lemans24", "fvipers2", "bass", "lostwsga",
            "swtrilgy", "eca", "oceanhun", "skichamp",
        ];
        let broken = ["srally2p", "srally2pa", "vs298"];
        for e in SETS {
            let want = titles.contains(&title_of(e.id)) && !broken.contains(&e.id);
            assert_eq!(e.ready, want, "{}", e.id);
        }
        assert!(ready.contains(&"vf3c") && ready.contains(&"dayto2pe") && ready.contains(&"vs299"), "{ready:?}");
        // A set whose chip is thought a bad dump is never ready.
        for (set, ..) in crate::games::model3::SUSPECT {
            assert!(!model3(set).unwrap().ready, "{set}");
        }
        assert!(crate::games::ALL.iter().all(|g| Entry::model2(g).ready));
        assert!(crate::variants::all().iter().filter_map(|v| find(v.id)).all(|e| e.ready));
    }

    #[test]
    fn entries_lead_back_to_their_game() {
        let e = find("topskatrj").unwrap();
        assert_eq!((e.parent, e.system, e.game.map(|g| g.id)), (Some("topskatr"), System::Model2, Some("topskatrj")));
        assert_eq!(find("topskatr").unwrap().parent, None);
        let e = find("von2a").unwrap();
        assert_eq!((e.parent, e.system, e.borrows), (Some("von2"), System::Model3, &["von2"][..]));
        assert_eq!(title_of("von2a"), "von2");
        assert_eq!(title_of("topskatrj"), "topskatr");
        assert_eq!(display_name("dayto2pe"), "Daytona USA 2 (Power Edition)");
        assert_eq!(e.board_name(), "Model 3");
        assert!(find("nosuchset").is_none());
    }

    #[test]
    fn every_series_names_titles_of_the_catalogue_and_a_title_is_in_one_at_most() {
        let mut seen = std::collections::HashSet::new();
        for s in SERIES.iter() {
            assert!(s.titles.len() >= 2, "{}: a series of one", s.id);
            assert_eq!(Series::find(s.id), Some(s));
            assert!(s.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "{}", s.id);
            for t in s.titles {
                let e = find(t).unwrap_or_else(|| panic!("{}: no set {t}", s.id));
                assert_eq!(title_of(t), *t, "{}: {t} is a version, not a title", s.id);
                assert_eq!(e.series(), Some(s));
                assert!(seen.insert(*t), "{t} in two series");
            }
        }
        assert!(SERIES.windows(2).all(|w| w[0].name < w[1].name), "A to Z by name");
    }

    #[test]
    fn a_version_is_in_its_titles_series() {
        assert_eq!(series_of("daytona2").map(|s| s.id), Some("daytona"));
        assert_eq!(series_of("dayto2pe").map(|s| s.id), Some("daytona"), "a Model 3 version");
        assert_eq!(series_of("vf2o").map(|s| s.id), Some("vf"), "a Model 2 variant");
        assert_eq!(series_of("vs299").map(|s| s.id), Some("vstriker"));
        assert_eq!(series_of("scud"), None);
    }
}
