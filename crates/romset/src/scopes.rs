//! The scopes a game's settings, bindings and artwork are looked up in, from
//! the most specific to the widest: the one lookup order every file that
//! can differ per game shares.
//!
//! ```text
//! game  >  kind-<cabinet>  >  board-<revision>  >  board-<family>  >  default
//! ```
//!
//! (A run's command line is above all of them, and the built-in values
//! below, but neither is a file.) Each scope has a name that is also its file
//! name: `daytona`, `kind-driving`, `board-model2a`, `board-model2`,
//! `default`.

use crate::{Board, BoardFamily, Cabinet, Game};

/// One step of the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every game.
    Default,
    /// Every game on a family of boards.
    BoardFamily(BoardFamily),
    /// Every game on one revision of a board.
    BoardRevision(Board),
    /// Every game with one kind of cabinet.
    Cabinet(Cabinet),
    /// One game (a variant is its own game here; it reads its parent's
    /// files while it has none: the caller's concern).
    Game(&'static str),
}

impl Scope {
    /// The scope's name: `daytona`, `kind-driving`, `board-model2a`,
    /// `board-model2`, `default`.
    pub fn name(self) -> String {
        match self {
            Scope::Default => "default".to_string(),
            Scope::BoardFamily(f) => format!("board-{}", f.slug()),
            Scope::BoardRevision(b) => {
                format!("board-{}", b.slug().expect("a board scope needs a confirmed revision (chain skips it)"))
            }
            Scope::Cabinet(c) => format!("kind-{}", c.slug()),
            Scope::Game(id) => id.to_string(),
        }
    }
}

/// The scopes `game` is in, most specific first. A board whose revision is
/// unconfirmed has no revision step.
pub fn chain(game: &'static Game) -> Vec<Scope> {
    let mut out = vec![Scope::Game(game.id), Scope::Cabinet(game.cabinet)];
    if game.board.slug().is_some() {
        out.push(Scope::BoardRevision(game.board));
    }
    out.push(Scope::BoardFamily(game.board.family()));
    out.push(Scope::Default);
    out
}

/// The scopes of the set `id` as the menus know it
/// ([`crate::catalogue::Entry::scopes`]); None for a set no game list holds.
pub fn chain_of(id: &str) -> Option<Vec<Scope>> {
    crate::catalogue::find(id).map(|e| e.scopes())
}

/// [`chain`] as names, most specific first
/// (`["daytona", "kind-driving", "board-model2-original", "board-model2", "default"]`).
pub fn chain_names(game: &'static Game) -> Vec<String> {
    GameKey::of(game).chain_names()
}

/// What the artwork and signal lookups need to know of a game: a small plain
/// value (no board or cabinet types), so code that looks things up takes it
/// and stays board-neutral.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameKey {
    /// The set id (`daytona`).
    pub id: &'static str,
    /// The parent set, for a clone.
    pub parent: Option<&'static str>,
    /// The cabinet kind's slug (`driving`): the `kind-<cabinet>` scope.
    pub cabinet: &'static str,
    /// The board family's slug: the `board-<family>` scope.
    pub board_family: &'static str,
    /// The board revision's slug: the `board-<revision>` scope; None while
    /// it is unconfirmed (no such scope).
    pub board_revision: Option<&'static str>,
}

impl GameKey {
    /// The key of `game`.
    pub fn of(game: &Game) -> GameKey {
        GameKey {
            id: game.id,
            parent: game.parent,
            cabinet: game.cabinet.slug(),
            board_family: game.board.family().slug(),
            board_revision: game.board.slug(),
        }
    }

    /// The key of the set `id` as the menus know it
    /// ([`crate::catalogue::Entry::key`]).
    pub fn of_set(id: &str) -> Option<GameKey> {
        crate::catalogue::find(id).map(|e| e.key())
    }

    /// The scope names, most specific first (the same order as [`chain_names`]).
    pub fn chain_names(&self) -> Vec<String> {
        let mut out = vec![self.id.to_string(), format!("kind-{}", self.cabinet)];
        if let Some(r) = self.board_revision {
            out.push(format!("board-{r}"));
        }
        out.push(format!("board-{}", self.board_family));
        out.push("default".to_string());
        out
    }
}

impl From<&Game> for GameKey {
    fn from(game: &Game) -> GameKey {
        GameKey::of(game)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games;

    #[test]
    fn a_games_chain_goes_from_the_game_to_the_default() {
        let d = games::find("daytona").unwrap();
        assert_eq!(chain_names(d), ["daytona", "kind-driving", "board-model2-original", "board-model2", "default"]);
        let h = games::find("hotd").unwrap();
        assert_eq!(chain_names(h), ["hotd", "kind-gun", "board-model2c", "board-model2", "default"]);
    }

    #[test]
    fn a_variant_is_its_own_game_in_its_parents_cabinet() {
        let v = games::find("overrevb").unwrap();
        let n = chain_names(v);
        assert_eq!(n[0], "overrevb");
        assert_eq!(n[1], "kind-driving");
    }

    #[test]
    fn a_key_names_the_same_chain_as_the_game() {
        for g in games::ALL {
            let by_chain: Vec<String> = chain(g).into_iter().map(Scope::name).collect();
            assert_eq!(GameKey::of(g).chain_names(), by_chain, "{}", g.id);
        }
    }

    #[test]
    fn every_name_is_a_file_name() {
        for g in games::ALL {
            for n in chain_names(g) {
                assert!(n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{n}");
            }
        }
    }

    #[test]
    fn the_names_of_a_chain_differ() {
        for g in games::ALL {
            let n = chain_names(g);
            for (i, a) in n.iter().enumerate() {
                assert!(!n[..i].contains(a), "{}: {a}", g.id);
            }
        }
    }
}
