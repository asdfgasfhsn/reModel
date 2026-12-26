//! The Wall: every game of the filter at once, as large as fits. The focus
//! is the selected game; the d-pad moves it by the rows and columns the tiles
//! were last packed in, and stops at the edges.

use super::*;
use crate::kit::front;
use crate::kit::poster::Tile;

impl Launcher {
    pub(super) fn wall_move(&mut self, nav: Nav) {
        let (n, cols) = (self.grid.len(), self.packed.0.max(1));
        let Some(at) = self.index() else { return };
        let to = match nav {
            Nav::Left if at % cols > 0 => at - 1,
            Nav::Right if at % cols + 1 < cols && at + 1 < n => at + 1,
            Nav::Up if at >= cols => at - cols,
            // Under a short last row, its end is the nearest.
            Nav::Down if at / cols < (n - 1) / cols => (at + cols).min(n - 1),
            _ => return,
        };
        let game = self.grid[to];
        self.select(game);
    }

    fn tile(&self, card: &'static romset::Game) -> Tile {
        let titled = |art| Tile { art, small: None, title: Some(card.title.to_string()), note: card.year.to_string() };
        match self.covers.tile(card.id) {
            Some(Some(t)) => {
                let art = self.covers.tile_titled(card.id).map(|t| t.id());
                Tile { art, small: Some(t.id()), ..Tile::default() }
            }
            Some(None) => titled(self.covers.placeholder().map(|t| t.id())),
            // (Not decoded yet: a dark tile for a moment.)
            None => Tile::default(),
        }
    }

    pub(super) fn wall_data(&self) -> front::Wall {
        let line = match (self.cur, self.version()) {
            (Some(card), Some(game)) => {
                let mut facts = facts(game);
                let n = self.versions_n.get(card.id).copied().unwrap_or(1);
                if n > 1 {
                    facts += &format!(" · {n} versions");
                }
                (card.title.to_string(), facts)
            }
            _ => Default::default(),
        };
        front::Wall {
            filters: self.chips.iter().map(|f| f.label().to_string()).collect(),
            filter: self.chips.iter().position(|f| *f == self.filter).unwrap_or(0),
            tiles: self.grid.iter().map(|c| self.tile(c)).collect(),
            cursor: self.index().unwrap_or(0),
            line,
            first_row: self.packed.1,
        }
    }
}

/// "Model 2 · 1994 · Racing".
pub(super) fn facts(game: &romset::Game) -> String {
    format!("{} · {} · {}", game.board.name(), game.year, game.kind.label())
}
