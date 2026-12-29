//! Panels drawn beside a game's own border in a wide view
//! (docs/play.md, "Side panels").
//!
//! `bel` draws a gun sight's metal housing round a 4:3 picture. In a wide
//! view the housing goes on to both sides here, at the game's own pixel size
//! and in its 2D layer, so whatever is done to the picture (a CRT filter, the
//! screen adjustment) is done to the panels too. The art is original
//! (assets/panels/README.md); nothing in it is from the game.

use crate::video::HEIGHT;
use std::sync::OnceLock;

/// The two sides, each `width` x [`HEIGHT`] pixels.
#[derive(Debug)]
pub struct SidePanels {
    width: usize,
    /// Rows of the left panel, then of the right one.
    rgb: Vec<[u8; 3]>,
}

const BEL: &[u8] = include_bytes!("../../../assets/panels/bel.png");

/// Whether `id` has side panels.
pub fn has(id: &str) -> bool {
    id == "bel"
}

/// `id`'s panels; None for a game without any.
pub fn for_game(id: &str) -> Option<&'static SidePanels> {
    static PANELS: OnceLock<Option<SidePanels>> = OnceLock::new();
    has(id).then(|| PANELS.get_or_init(|| SidePanels::decode(BEL).ok()).as_ref()).flatten()
}

impl SidePanels {
    fn decode(png: &[u8]) -> Result<SidePanels, String> {
        let img = png::decode(png)?;
        if img.height != HEIGHT || img.width == 0 || img.width % 2 != 0 {
            return Err(format!("side panels: {}x{}", img.width, img.height));
        }
        let rgb = img.rgba.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2]]).collect();
        Ok(SidePanels { width: img.width / 2, rgb })
    }

    /// The pixel `d` columns out from the game's edge in row `y`. Farther out
    /// than the art goes, it goes back and forth.
    fn at(&self, right: bool, d: usize, y: usize) -> [u8; 3] {
        let w = self.width;
        let d = match d % (2 * w) {
            d if d < w => d,
            d => 2 * w - 1 - d,
        };
        self.rgb[y * 2 * w + if right { w + d } else { w - 1 - d }]
    }

    /// Draw them over the extended HUD layer `hud` (`ext_w` wide), whose
    /// middle `game` columns from `left` on are the game's.
    pub(crate) fn draw(&self, hud: &mut [Option<[u8; 3]>], ext_w: usize, left: usize, game: usize) {
        for (y, row) in hud.chunks_exact_mut(ext_w).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                if x < left {
                    *p = Some(self.at(false, left - 1 - x, y));
                } else if x >= left + game {
                    *p = Some(self.at(true, x - left - game, y));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bel_has_panels_and_they_decode() {
        assert!(for_game("daytona").is_none());
        let p = for_game("bel").expect("the art decodes");
        assert_eq!((p.width, p.rgb.len()), (210, 420 * HEIGHT));
        assert!(romset::games::find("bel").is_ok());
    }

    #[test]
    fn they_leave_the_game_s_columns_alone_and_fill_the_rest() {
        let p = for_game("bel").unwrap();
        for left in [1, 93, 210, 434] {
            let ext_w = 2 * left + 496;
            let mut hud = vec![None; ext_w * HEIGHT];
            p.draw(&mut hud, ext_w, left, 496);
            for row in hud.chunks_exact(ext_w) {
                assert!(row[left..left + 496].iter().all(|c| c.is_none()));
                assert!(row[..left].iter().chain(&row[left + 496..]).all(|c| c.is_some()));
            }
            // The art's inner columns are against the game's.
            assert_eq!(hud[left - 1], Some(p.rgb[209]));
            assert_eq!(hud[left + 496], Some(p.rgb[210]));
        }
    }
}
