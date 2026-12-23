//! The save slots' thumbnails as textures: the PNG beside each state, read
//! when it is new to the menu, or the picture just taken.

use crate::menu::SLOTS;
use crate::saves::{self, SlotInfo};
use std::collections::HashMap;
use std::time::SystemTime;

/// A slot's thumbnail on the GPU: of the save made at `saved`, read from
/// the PNG written at `stamp` (None: taken just now, the PNG not yet seen).
struct Thumb {
    saved: SystemTime,
    stamp: Option<SystemTime>,
    tex: egui::TextureHandle,
}

#[derive(Default)]
pub struct Thumbs {
    shown: HashMap<u8, Thumb>,
    /// The game they are of.
    game: String,
    /// Pictures just taken, waiting to become textures.
    fresh: HashMap<u8, egui::ColorImage>,
}

impl Thumbs {
    /// The picture of the state just saved to `slot` (its PNG is being
    /// written beside the state).
    pub fn fresh(&mut self, game: &str, slot: u8, size: [usize; 2], rgba: Vec<u8>) {
        self.of(game);
        if rgba.len() == size[0] * size[1] * 4 {
            self.fresh.insert(slot, egui::ColorImage::from_rgba_unmultiplied(size, &rgba));
        }
    }

    /// Bring them up to date with `saves`, as the slots page shows.
    pub fn sync(&mut self, ctx: &egui::Context, game: &str, saves: &[Option<SlotInfo>]) {
        self.of(game);
        for slot in 0..SLOTS {
            let Some(info) = saves.get(slot as usize).and_then(|i| i.as_ref()) else {
                self.shown.remove(&slot);
                self.fresh.remove(&slot);
                continue;
            };
            let stamp = info.thumb.as_ref().map(|t| t.1);
            let image = if let Some(img) = self.fresh.remove(&slot) {
                Some(img)
            } else if let Some((path, _)) =
                info.thumb.as_ref().filter(|(_, t)| self.shown.get(&slot).is_none_or(|k| k.stamp != Some(*t)))
            {
                saves::read_thumb(path).map(|(size, rgba)| egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
            } else {
                // Nothing new; a picture of an older save with none now.
                if self.shown.get(&slot).is_some_and(|k| k.saved != info.time && stamp.is_none()) {
                    self.shown.remove(&slot);
                }
                continue;
            };
            match image {
                Some(img) => {
                    let tex = ctx.load_texture(format!("slot-{slot}"), img, egui::TextureOptions::LINEAR);
                    self.shown.insert(slot, Thumb { saved: info.time, stamp, tex });
                }
                None => {
                    self.shown.remove(&slot);
                }
            }
        }
    }

    /// Another game's pictures are no use.
    fn of(&mut self, game: &str) {
        if self.game != game {
            self.game = game.to_string();
            self.shown.clear();
            self.fresh.clear();
        }
    }

    pub fn get(&self, slot: u8) -> Option<egui::TextureId> {
        self.shown.get(&slot).map(|t| t.tex.id())
    }

    pub fn clear(&mut self) {
        self.shown.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture belongs to its game: another game's slot never shows it.
    #[test]
    fn a_thumbnail_stays_with_its_game() {
        let ctx = egui::Context::default();
        let info = SlotInfo {
            time: std::time::SystemTime::UNIX_EPOCH,
            made_by: None,
            loads: true,
            thumb: None,
            cheats: Vec::new(),
        };
        let saves = [Some(info)];
        let picture = || vec![255; 16];
        let mut t = Thumbs::default();
        t.fresh("one", 0, [2, 2], picture());
        t.sync(&ctx, "one", &saves);
        assert!(t.get(0).is_some());
        t.sync(&ctx, "two", &saves);
        assert!(t.get(0).is_none(), "shown");
        // One taken and not shown yet goes too.
        t.fresh("one", 0, [2, 2], picture());
        t.sync(&ctx, "two", &saves);
        assert!(t.get(0).is_none(), "waiting");
    }
}
