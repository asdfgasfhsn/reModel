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

    /// `game`'s title's poster, for its settings. Where the launcher has not
    /// read it (a game started from the command line), it is read here, once.
    pub fn game_poster(&mut self, ctx: &egui::Context, game: &'static romset::Game) -> Tile {
        let card = romset::games::find(romset::variants::title_of(game.id)).unwrap_or(game);
        let tile = self.tile(card);
        if tile.art.is_some() {
            return tile;
        }
        if self.sheet_cover.as_ref().is_none_or(|c| c.card != card.id) {
            let dir = self.covers_dir();
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = std::thread::Builder::new().name("sheet art".into()).spawn(move || {
                let cover = crate::own_cover::load(card, &dir).map(|(image, letter)| {
                    let image = super::covers::shrink(image, 512);
                    crate::own_cover::lettered(&image, card, letter).unwrap_or(image)
                });
                let _ = tx.send(cover);
            });
            self.sheet_cover = Some(SheetCover { card: card.id, coming: Some(rx), texture: None });
        }
        let cover = self.sheet_cover.as_mut().expect("just set");
        if let Some(rx) = &cover.coming {
            match rx.try_recv() {
                Ok(image) => {
                    cover.texture =
                        image.map(|i| ctx.load_texture(format!("sheet {}", card.id), i, egui::TextureOptions::LINEAR));
                    cover.coming = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(30));
                    return Tile::default();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => cover.coming = None,
            }
        }
        match &cover.texture {
            Some(t) => Tile { art: Some(t.id()), ..Tile::default() },
            None => Tile { art: None, title: Some(card.title.to_string()), note: card.year.to_string() },
        }
    }

    /// Where the player's covers are.
    pub(super) fn covers_dir(&self) -> std::path::PathBuf {
        self.covers.dir.clone().unwrap_or_else(|| crate::settings::data_dir().join("covers"))
    }

    pub(super) fn tile(&self, card: &'static romset::Game) -> Tile {
        let titled = |art| Tile { art, title: Some(card.title.to_string()), note: card.year.to_string() };
        match self.covers.tile(card.id) {
            Some(Some(_)) => Tile { art: self.covers.tile_titled(card.id).map(|t| t.id()), ..Tile::default() },
            Some(None) => titled(self.covers.placeholder().map(|t| t.id())),
            // (Not decoded yet: a dark tile for a moment.)
            None => Tile::default(),
        }
    }

    pub(super) fn wall_data(&self, ctx: &egui::Context) -> front::Wall {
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
        // (Filters over a single game would only say it again.)
        let lone = self.all.len() <= 1;
        front::Wall {
            filters: self.chips.iter().filter(|_| !lone).map(|f| f.label().to_string()).collect(),
            filter: self.chips.iter().position(|f| *f == self.filter).unwrap_or(0),
            tiles: self.grid.iter().map(|c| self.tile(c)).collect(),
            // (Beside, while Channels has a game the filter leaves out.)
            cursor: self.nearest_in_grid().unwrap_or(0),
            line,
            first_row: self.packed.1,
            away: self.picture_away(ctx),
        }
    }
}

/// "Model 2 · 1994 · Racing".
pub(super) fn facts(game: &romset::Game) -> String {
    format!("{} · {} · {}", game.board.name(), game.year, game.kind.label())
}
