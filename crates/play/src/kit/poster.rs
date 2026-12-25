//! The Poster tile: a game's cover at 2:3, with its title on it where it has
//! no cover of its own; and how the Wall packs them.

use super::grid;
use super::log::Role;
use super::pen::{self, look, Face, Pen};
use egui::{pos2, vec2, Color32, Rect, TextureId};

/// Between tiles, design points.
pub const GAP: f32 = 6.0;
/// A tile's widest, and the narrowest before rows scroll.
pub const MAX_W: f32 = 220.0;
pub const MIN_W: f32 = 48.0;
/// From this width a tile holds text of its own.
const TEXT_FROM: f32 = 96.0;
/// The focused tile is drawn at least this wide, and at most this many
/// times its size.
const FOCUS_W: f32 = 136.0;
const FOCUS_MOST: f32 = 2.85;
const RADIUS: f32 = 4.0;

/// One tile's content.
#[derive(Clone, Debug, Default)]
pub struct Tile {
    /// The cover, or the placeholder poster; None until it is decoded.
    pub art: Option<TextureId>,
    /// Set where the game has no cover of its own.
    pub title: Option<String>,
    /// A line at the foot under a title (the year).
    pub note: String,
}

/// How many tiles go where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// A tile's width, design points (its height is 1.5 of it).
    pub w: f32,
    pub cols: usize,
    pub rows: usize,
    /// Not all rows fit.
    pub scroll: bool,
}

/// The largest tiles that show all `n` in an area `aw` by `ah` design
/// points; never narrower than [`MIN_W`], below which the rows scroll.
pub fn fit(n: usize, aw: f32, ah: f32) -> Fit {
    let n = n.max(1);
    let mut best = Fit { w: 0.0, cols: 1, rows: n, scroll: false };
    for cols in 1..=n.min(64) {
        let rows = n.div_ceil(cols);
        let wide = (aw - (cols - 1) as f32 * GAP) / cols as f32;
        let tall = (ah - (rows - 1) as f32 * GAP) / rows as f32 / 1.5;
        let w = wide.min(tall).min(MAX_W);
        // (Equal widths: the fewer rows.)
        if w >= best.w - 0.01 {
            best = Fit { w, cols, rows, scroll: false };
        }
    }
    if best.w < MIN_W {
        let cols = (((aw + GAP) / (MIN_W + GAP)) as usize).max(1);
        return Fit { w: MIN_W, cols, rows: n.div_ceil(cols), scroll: true };
    }
    best
}

/// How much larger the focused tile is drawn.
pub fn focus_scale(w: f32) -> f32 {
    (FOCUS_W / w).clamp(1.1, FOCUS_MOST)
}

/// Draw `tile` in `r`.
pub(super) fn draw(pen: &mut Pen, r: Rect, tile: &Tile) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    pen.painted(r);
    let radius = RADIUS * pen.s;
    pen.p.rect_filled(r, radius, Color32::from_rgb(12, 18, 32));
    if let Some(texture) = tile.art {
        pen.p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(texture, uv));
    }
    let Some(title) = &tile.title else { return };
    if r.width() < TEXT_FROM * pen.s - 0.5 {
        return;
    }
    let pad = 8.0 * pen.s;
    let inner = r.shrink2(vec2(pad, pad));
    let style = look(grid::TEXT, Face::Semi, pen::TEXT);
    // A word is never broken: a tile too narrow for one has no title (the
    // Wall's line names the focused game).
    if title.split_whitespace().any(|w| pen.width(w, style) > inner.width() - 4.0 * pen.s) {
        return;
    }
    let job = pen.job(title, style);
    // Room above the note.
    let rows = ((inner.height() - 28.0 * pen.s) / (grid::TEXT * grid::LINE * pen.s)).max(1.0) as usize;
    let g = pen.wrapped(job, inner.width(), rows.min(4));
    pen.put(g, inner.min, Role::Other, grid::TEXT, r);
    if !tile.note.is_empty() {
        let l = look(grid::TEXT, Face::Regular, pen::TEXT_2);
        let base = inner.bottom() - 2.0 * pen.s;
        pen.text(&tile.note, l, pen::At::Left, inner.left(), base, Some(inner.width()), Role::Other, r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Wall's area at 1280x720, design points.
    const AREA: (f32, f32) = (1152.0, 473.0);

    fn inside(n: usize, f: Fit, (aw, ah): (f32, f32)) {
        assert!(f.cols * f.rows >= n && f.cols * (f.rows - 1) < n, "{n}: {f:?}");
        assert!(f.cols as f32 * (f.w + GAP) - GAP <= aw + 0.01, "{n}: too wide {f:?}");
        if !f.scroll {
            assert!(f.rows as f32 * (f.w * 1.5 + GAP) - GAP <= ah + 0.01, "{n}: too tall {f:?}");
        }
    }

    #[test]
    fn every_game_fits_until_tiles_would_be_under_48() {
        let mut last = MAX_W;
        for n in 1..=300 {
            for area in [AREA, (896.0, 510.0), (1440.0, 473.0)] {
                let f = fit(n, area.0, area.1);
                inside(n, f, area);
                assert!((MIN_W..=MAX_W).contains(&f.w), "{n}: {f:?}");
            }
            let f = fit(n, AREA.0, AREA.1);
            assert!(f.w <= last + 0.01, "more games never make tiles larger: {n}");
            last = f.w;
        }
        assert!(!fit(100, AREA.0, AREA.1).scroll && fit(300, AREA.0, AREA.1).scroll);
        assert_eq!(fit(1, AREA.0, AREA.1), Fit { w: MAX_W, cols: 1, rows: 1, scroll: false });
        assert_eq!(fit(4, AREA.0, AREA.1).rows, 1);
        // A filter's fewer games get larger tiles.
        assert!(fit(27, AREA.0, AREA.1).w > 1.3 * fit(96, AREA.0, AREA.1).w);
    }
}
