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
/// The focused tile is drawn this many times its size, more for the
/// smallest (to [`FOCUS_W`], at most [`FOCUS_MOST`]): its neighbours on
/// every side stay in sight.
const FOCUS: f32 = 1.3;
const FOCUS_W: f32 = 80.0;
const FOCUS_MOST: f32 = 1.6;
/// The most width it gains, design points.
pub const FOCUS_MORE: f32 = 24.0;
/// Tiles this near the largest size may be taken for a fuller layout, and
/// the gap between columns may grow to this part of a tile to fill the width.
const NEARLY: f32 = 0.85;
const SPREAD: f32 = 0.35;
const RADIUS: f32 = 4.0;
/// Behind a cover not there yet.
pub(super) const BLANK: Color32 = Color32::from_rgb(12, 18, 32);
/// The narrowest tile, in the screen's own pixels, whose lettered title can be
/// read: the Wall scrolls before it draws one smaller.
pub const LETTERED_PX: f32 = 110.0;
/// How much of the next row shows where the rows scroll, at the least.
pub const PEEK: f32 = 0.2;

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
    /// Between columns: [`GAP`], or more where that fills the width.
    pub gap: f32,
    pub cols: usize,
    pub rows: usize,
    /// Not all rows fit.
    pub scroll: bool,
}

/// The gap between `cols` tiles of `w`: what spreads them over `aw`, where
/// that is within its limit; else [`GAP`].
fn spread(cols: usize, w: f32, aw: f32) -> f32 {
    let fills = (aw - cols as f32 * w) / cols.saturating_sub(1).max(1) as f32;
    if cols < 2 || fills > (w * SPREAD).max(GAP) {
        GAP
    } else {
        fills.max(GAP)
    }
}

/// Tiles for all `n` in an area `aw` by `ah` design points, its left edge
/// the first column's: near the largest that show them all, of those the
/// layout with the fullest last row and width. Never narrower than `min`
/// (and [`MIN_W`]), below which the rows scroll.
pub fn fit(n: usize, aw: f32, ah: f32, min: f32) -> Fit {
    let n = n.max(1);
    let min = min.clamp(MIN_W, MAX_W);
    let width = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = (aw - (cols - 1) as f32 * GAP) / cols as f32;
        let tall = (ah - (rows - 1) as f32 * GAP) / rows as f32 / 1.5;
        wide.min(tall).min(MAX_W)
    };
    let most = (1..=n.min(64)).map(width).fold(0.0, f32::max);
    if most < min {
        // As many columns as there is width for, stretched to fill it.
        let most = (((aw + GAP) / (min + GAP)) as usize).max(1);
        let wide = |cols: usize| ((aw - (cols - 1) as f32 * GAP) / cols as f32).min(MAX_W);
        // The height must end part way down a row, so that the next one
        // shows: where whole rows would fill it, a column or two fewer.
        let ends_in_a_row = |&cols: &usize| {
            let h = wide(cols) * 1.5;
            (PEEK * h..=0.9 * h).contains(&(ah % (h + GAP)))
        };
        let cols = (1..=most).rev().take(3).find(ends_in_a_row).unwrap_or(most);
        let w = wide(cols);
        return Fit { w, gap: spread(cols, w, aw), cols, rows: n.div_ceil(cols), scroll: true };
    }
    // How far a layout is from whole: the last row's empty part, a row that
    // stops short of the edge, and the size given up.
    let short = |cols: usize| {
        let (w, rows) = (width(cols), n.div_ceil(cols));
        let last = n - (rows - 1) * cols;
        let used = cols as f32 * w + (cols - 1) as f32 * spread(cols, w, aw);
        let open = if aw - used > 1.0 { 0.25 } else { 0.0 };
        (1.0 - last as f32 / cols as f32) + open + 0.5 * (1.0 - w / most)
    };
    let cols = (1..=n.min(64))
        .filter(|&c| width(c) >= NEARLY * most && width(c) >= min)
        // (Ties: the fewer rows.)
        .min_by(|&a, &b| short(a).total_cmp(&short(b)).then(b.cmp(&a)))
        .unwrap_or(1);
    let w = width(cols);
    Fit { w, gap: spread(cols, w, aw), cols, rows: n.div_ceil(cols), scroll: false }
}

/// How much larger the focused tile is drawn.
pub fn focus_scale(w: f32) -> f32 {
    // (A big tile needs less to stand out, and would bury its neighbour.)
    (FOCUS_W / w).clamp(FOCUS, FOCUS_MOST).min(1.0 + FOCUS_MORE / w)
}

/// Draw `tile` in `r`.
pub(super) fn draw(pen: &mut Pen, r: Rect, tile: &Tile) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    pen.painted(r);
    let radius = RADIUS * pen.s;
    pen.p.rect_filled(r, radius, BLANK);
    if let Some(texture) = tile.art {
        pen.p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(texture, uv));
    }
    lettering(pen, r, tile);
}

/// The title and note of a tile without a cover of its own.
pub(super) fn lettering(pen: &mut Pen, r: Rect, tile: &Tile) {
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
        assert!(f.cols as f32 * (f.w + f.gap) - f.gap <= aw + 0.01, "{n}: too wide {f:?}");
        if !f.scroll {
            assert!(f.rows as f32 * (f.w * 1.5 + GAP) - GAP <= ah + 0.01, "{n}: too tall {f:?}");
        }
    }

    fn last_row(n: usize, f: Fit) -> usize {
        n - (f.rows - 1) * f.cols
    }

    #[test]
    fn every_game_fits_until_tiles_would_be_under_48() {
        for n in 1..=300 {
            for area in [AREA, (896.0, 510.0), (1440.0, 473.0)] {
                let f = fit(n, area.0, area.1, MIN_W);
                inside(n, f, area);
                assert!((MIN_W..=MAX_W).contains(&f.w), "{n}: {f:?}");
            }
        }
        assert!(!fit(100, AREA.0, AREA.1, MIN_W).scroll && fit(300, AREA.0, AREA.1, MIN_W).scroll);
        assert_eq!(fit(1, AREA.0, AREA.1, MIN_W), Fit { w: MAX_W, gap: GAP, cols: 1, rows: 1, scroll: false });
        assert_eq!(fit(4, AREA.0, AREA.1, MIN_W).rows, 1);
        // A filter's fewer games get larger tiles.
        assert!(fit(27, AREA.0, AREA.1, MIN_W).w > 1.3 * fit(96, AREA.0, AREA.1, MIN_W).w);
    }

    #[test]
    fn no_tile_is_left_alone_and_a_full_row_reaches_both_edges() {
        // Nine racing games at 21:9, and all 31 at 4:3.
        for (n, area) in [(9, (1440.0, 473.0)), (9, AREA), (31, (896.0, 510.0)), (31, AREA), (31, (1440.0, 473.0))] {
            let f = fit(n, area.0, area.1, MIN_W);
            assert!(last_row(n, f) * 2 >= f.cols, "{n} in {area:?}: {f:?}");
        }
        for (n, area) in [(31, AREA), (31, (896.0, 510.0)), (100, AREA), (400, AREA)] {
            let f = fit(n, area.0, area.1, MIN_W);
            let used = f.cols as f32 * (f.w + f.gap) - f.gap;
            assert!((area.0 - used).abs() < 1.0, "{n} in {area:?} leaves {} {f:?}", area.0 - used);
        }
    }

    #[test]
    fn the_focused_tile_never_grows_by_more_than_it_needs() {
        for w in [48.0, 60.0, 98.0, 160.0, 220.0, 400.0] {
            let more = w * (focus_scale(w) - 1.0);
            assert!(more > 0.0 && more <= FOCUS_MORE + 0.01, "{w}: {more}");
        }
    }

    #[test]
    fn nine_games_are_five_and_four_where_no_row_of_them_fills_the_width() {
        let f = fit(9, AREA.0, AREA.1, MIN_W);
        assert_eq!((f.cols, f.rows, f.gap), (5, 2, GAP), "{f:?}");
    }

    #[test]
    fn the_focused_tile_leaves_its_neighbours_in_sight() {
        for w in [48.0, 62.0, 84.0, 160.0, 220.0] {
            // What it covers of the one beside it.
            let over = (focus_scale(w) - 1.0) * w / 2.0 - GAP;
            assert!(over < 0.2 * w, "{w}: covers {over}");
            assert!(focus_scale(w) >= (1.0 + FOCUS_MORE / w).min(FOCUS));
        }
    }

    #[test]
    fn no_tile_is_under_the_narrowest_asked_for() {
        for min in [73.0, 103.2, 110.0, 130.0] {
            for n in [1, 9, 31, 96] {
                for area in [AREA, (920.0, 490.0), (1440.0, 473.0), (300.0, 200.0)] {
                    let f = fit(n, area.0, area.1, min);
                    inside(n, f, area);
                    assert!(f.w >= min - 0.01, "{n} in {area:?} over {min}: {f:?}");
                    let full = f.cols as f32 * (f.w + f.gap) - f.gap;
                    assert!(!f.scroll || (area.0 - full).abs() < 1.0 || f.w == MAX_W, "{f:?}");
                }
            }
        }
        // 31 games at 1024x768: seven or eight across, scrolling, and the
        // next row shows.
        let area = (896.0, 495.0);
        let f = fit(31, area.0, area.1, LETTERED_PX / (768.0 / 720.0));
        assert!(f.scroll && (7..=8).contains(&f.cols), "{f:?}");
        let h = f.w * 1.5;
        assert!(area.1 % (h + GAP) >= PEEK * h, "{f:?}");
    }
}
