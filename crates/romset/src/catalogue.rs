//! What the player's menus and launcher know of a game: one small entry for
//! each set a game list holds (its title, year, kind, cabinet, board, controls
//! and the few facts the settings pages ask about), so the menus read one
//! description that every listed game has, and a rule keyed on a game cannot
//! quietly skip one.
//!
//! An entry is made from its [`Game`] (a title of [`crate::games::ALL`] or a
//! variant resolved) and leads back to it ([`Entry::game`]): the code that
//! runs the machine keeps using the `Game`. Facts a game may not have are
//! `Option`s, and the menus fall back to what they show with no game.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::scopes::{GameKey, Scope};
use crate::{Board, BoardFamily, Cabinet, Controls, Game, Kind, LinkPlay, Recommended, Shading};

/// A game's input lag and the run-ahead worth offering for it
/// ([`Game::input_lag`], [`Game::run_ahead_max`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lag {
    /// Frames after the first that reads a control before the picture shows it.
    pub input_lag: u8,
    /// The most frames of run-ahead worth offering (0: none).
    pub run_ahead_max: u8,
}

impl Lag {
    /// Frames of run-ahead the "Enhanced" preset sets
    /// ([`Game::run_ahead_recommended`]).
    pub fn recommended(self) -> u8 {
        self.input_lag.min(self.run_ahead_max)
    }
}

/// One set as the menus and launcher know it.
#[derive(Clone, Copy)]
pub struct Entry {
    /// The set's name (`topskatr`, `topskatrj`).
    pub id: &'static str,
    pub title: &'static str,
    /// Year of release as the title screen's copyright line gives it; None
    /// where nobody has noted it.
    pub year: Option<u16>,
    /// What sort of game it is in a few words, as the launcher shows it.
    pub genre: &'static str,
    /// The launcher's filter it falls under.
    pub kind: Kind,
    /// The kind of cabinet it is played on (the `kind-<cabinet>` scope, the
    /// control profiles).
    pub cabinet: Cabinet,
    /// The set this one is a clone of, if any ([`Game::parent`]).
    pub parent: Option<&'static str>,
    /// The family of boards it runs on (the `board-<family>` scope).
    pub family: BoardFamily,
    /// The board revision, where it is known (the `board-<revision>` scope);
    /// None: the family's only.
    pub board: Option<Board>,
    /// The cabinet's controls (light guns, sticks, pedals, buttons).
    pub controls: &'static Controls,
    /// Input lag and run-ahead; None where it is not measured: the menus
    /// offer what they offer with no game.
    pub lag: Option<Lag>,
    /// What the "Enhanced" picture preset turns on ([`Recommended::DEFAULT`]
    /// where nothing is known).
    pub recommended: Recommended,
    /// Rules for smooth shading ([`Shading::DEFAULT`] where nothing is known).
    pub shading: Shading,
    /// The game plays its music on a board of its own (a second level).
    pub music_board: bool,
    /// What linked play takes, for a game that links.
    pub link: Option<&'static LinkPlay>,
    /// The game that runs, where there is one.
    pub game: Option<&'static Game>,
}

impl Entry {
    /// An entry with only what every game has: no board revision, lag,
    /// link or music board known, the default picture and shading rules.
    pub fn new(id: &'static str, title: &'static str, cabinet: Cabinet, controls: &'static Controls) -> Entry {
        Entry {
            id,
            title,
            year: None,
            genre: "",
            kind: Kind::Racing,
            cabinet,
            parent: None,
            family: BoardFamily::Model2,
            board: None,
            controls,
            lag: None,
            recommended: Recommended::DEFAULT,
            shading: Shading::DEFAULT,
            music_board: false,
            link: None,
            game: None,
        }
    }

    /// The entry for the game `g` (a title, or a variant resolved).
    pub fn from_game(g: &'static Game) -> Entry {
        Entry {
            id: g.id,
            title: g.title,
            year: Some(g.year),
            genre: g.genre,
            kind: g.kind,
            cabinet: g.cabinet,
            parent: g.parent,
            family: g.board.family(),
            board: Some(g.board),
            controls: &g.controls,
            lag: Some(Lag { input_lag: g.input_lag, run_ahead_max: g.run_ahead_max }),
            recommended: g.recommended,
            shading: g.shading,
            music_board: g.has_music_board(),
            link: crate::games::link_play(g.id),
            game: Some(g),
        }
    }

    /// The board's name, as the menus show it ("Model 2B").
    pub fn board_name(&self) -> &'static str {
        self.board.map_or(self.family.name(), Board::name)
    }

    /// The game is played with light guns.
    pub fn light_guns(&self) -> bool {
        !self.controls.guns.is_empty()
    }

    /// The scopes its settings are looked up in, most specific first
    /// ([`crate::scopes::chain`]).
    pub fn scopes(&self) -> Vec<Scope> {
        let mut out = vec![Scope::Game(self.id), Scope::Cabinet(self.cabinet)];
        if let Some(b) = self.board.filter(|b| b.slug().is_some()) {
            out.push(Scope::BoardRevision(b));
        }
        out.push(Scope::BoardFamily(self.family));
        out.push(Scope::Default);
        out
    }

    /// Its key for the artwork and signal lookups.
    pub fn key(&self) -> GameKey {
        GameKey {
            id: self.id,
            parent: self.parent,
            cabinet: self.cabinet.slug(),
            board_family: self.family.slug(),
            board_revision: self.board.and_then(Board::slug),
        }
    }
}

/// One set is one entry.
impl PartialEq for Entry {
    fn eq(&self, other: &Entry) -> bool {
        self.id == other.id
    }
}

impl Eq for Entry {}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({})", self.id)
    }
}

/// The entry of the game `g`, made once for each game.
pub fn of(g: &'static Game) -> &'static Entry {
    static MADE: OnceLock<Mutex<HashMap<usize, &'static Entry>>> = OnceLock::new();
    let mut made = MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    made.entry(g as *const Game as usize).or_insert_with(|| Box::leak(Box::new(Entry::from_game(g))))
}

/// The set `id` as the menus know it: a title or a variant a game list can
/// hold ([`crate::games::playable`]).
pub fn find(id: &str) -> Option<&'static Entry> {
    crate::games::playable(id).map(of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games;

    #[test]
    fn every_game_has_an_entry_that_leads_back_to_it() {
        let ids = games::ALL.iter().map(|g| g.id).chain(crate::variants::all().iter().map(|v| v.id));
        for id in ids {
            let Some(g) = games::playable(id) else { continue };
            let e = find(id).unwrap();
            assert!(std::ptr::eq(e.game.unwrap(), g), "{id}");
            assert!(std::ptr::eq(e, of(g)), "{id}: one entry for each game");
            assert_eq!(
                (e.title, e.year, e.kind, e.cabinet, e.parent),
                (g.title, Some(g.year), g.kind, g.cabinet, g.parent)
            );
            assert_eq!(e.scopes(), crate::scopes::chain(g), "{id}");
            assert_eq!(e.key(), GameKey::of(g), "{id}");
            assert_eq!(e.board_name(), g.board.name(), "{id}");
            assert_eq!(e.light_guns(), !g.controls.guns.is_empty(), "{id}");
            assert_eq!(e.lag.unwrap().recommended(), g.run_ahead_recommended(), "{id}");
            assert_eq!(e.music_board, g.has_music_board(), "{id}");
            assert_eq!(e.link.map(|l| l as *const _), games::link_play(id).map(|l| l as *const _), "{id}");
        }
        assert!(find("nosuchset").is_none());
    }

    #[test]
    fn an_entry_with_no_game_has_the_wide_scopes() {
        static NONE: Controls = Controls {
            buttons: &[],
            analogs: &[],
            guns: &[],
            shifter: None,
            view_cycle: None,
            coin_start: "",
            roles: &[],
        };
        let e = Entry::new("bare", "Bare", Cabinet::Gun, &NONE);
        let names: Vec<String> = e.scopes().into_iter().map(Scope::name).collect();
        assert_eq!(names, ["bare", "kind-gun", "board-model2", "default"]);
        assert_eq!(e.key().chain_names(), names);
        assert_eq!(e.board_name(), "Model 2");
        assert!(!e.light_guns() && e.game.is_none() && e.lag.is_none());
    }
}
