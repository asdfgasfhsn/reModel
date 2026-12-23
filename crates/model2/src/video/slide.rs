//! Lines of the HUD that slide across the screen, in a wide view with the HUD
//! at the edges.
//!
//! A piece that stands still goes to an edge or stays in the middle by the
//! third of the screen it is in ([`third_of`]), which for a piece that moves
//! means a jump at each boundary it passes. Games slide such lines by the
//! scroll of a tile plane (`daytona`'s "ROLLING START!!", `topskatr`'s
//! CREDIT), so a line of a plane whose scroll moves is known to move, and
//! everything high-priority on it moves with it. Such a band of lines is taken
//! out of the elements and placed by one shift that goes continuously with
//! its place ([`Band::offset`]).
//!
//! That a line moves takes the frames before to tell ([`Tracker`], part of
//! [`super::PanTracker`]); a frame drawn on its own has no sliding lines.

use super::*;

/// The most bands a frame has; more are left to the elements.
const SLIDES: usize = 8;

/// The most a line's scroll moves in a frame and is still a slide. A larger
/// step is a jump: a page put up, or a line taken back to the other side.
const STEP: u32 = 48;

/// The most frames between two looked at for the second to follow the first
/// (a player leaves some undrawn); after more, or going back, no line is
/// known to move.
const FOLLOWS: u64 = 8;

/// How many frames after it last moved a line back at scroll zero, where the
/// tiles were laid out, still counts as sliding. One stopped elsewhere stays
/// so while its scroll holds: it has no other shift to take without a jump.
const HOLD: u64 = 2;

/// The tallest band, in lines, that is a line of text or a short block of
/// them. A taller one is a page or the whole HUD (a shake), left alone.
const BAND_LINES: usize = 96;

/// The most blank lines inside one band.
const BAND_GAP: usize = 16;

/// The most blank pixels inside one piece across: more than the six cells
/// games leave in "CREDIT      0".
const PIECE_GAP: i32 = 64;

/// The widest piece; wider is a pattern repeated round the plane.
const PIECE_WIDTH: i32 = 768;

/// The least distance (game pixels) from the middle of the screen over which
/// a piece's shift goes from nothing to an edge's: for a piece as wide as
/// the screen, or wider, which touches both sides at once.
const RAMP: f32 = 124.0;

/// How far (game pixels) from rest a line goes before it is one that slides
/// (a shaken HUD does not), and a piece before its shift changes (so a line
/// that overshoots and settles, `topskatr`'s, does not move for it).
const STILL: f32 = 16.0;

/// A piece sliding across: a run of lines of one tile plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Band {
    /// 0 (plane A, in front) or 1.
    plane: u8,
    /// Lines `top..bottom`.
    top: u16,
    bottom: u16,
    /// Columns `left..right` in game pixels, past the screen's sides too.
    left: i16,
    right: i16,
    /// The scroll of its lines.
    scroll: u16,
    /// The column of its centre at scroll zero, where it comes to rest.
    rest: i16,
}

impl Band {
    /// The box of the piece in game pixels: (x0, y0, x1, y1).
    pub(super) fn bounds(&self) -> (f32, f32, f32, f32) {
        (self.left as f32, self.top as f32, self.right as f32, self.bottom as f32)
    }

    /// Where the extended layer puts original game pixel x of the piece
    /// (`x + offset`, whole pixels, as [`third_offset`]).
    ///
    /// The right edge's shift while the piece touches the screen's right
    /// side, so it comes in at the wide picture's side, the left edge's once
    /// it touches the left side, and in between linear in its place, through
    /// the shift it has at rest (at scroll zero, by its third as a piece
    /// that stands), which it keeps within [`STILL`] of there. So it never jumps, and stops where one drawn there
    /// would be.
    pub(super) fn offset(&self, view: &View) -> usize {
        let middle = WIDTH as f32 / 2.0;
        let width = (self.right - self.left) as f32;
        let at = (self.left + self.right) as f32 / 2.0 - middle;
        let rest = self.rest as f32 - middle;
        let half = ((WIDTH as f32 - width) / 2.0).max(RAMP);
        let side = third_of(self.rest as f32) as f32 - 1.0;
        // The stretch about rest over which the shift holds.
        let lo = (rest.min(half) - STILL).max(-half);
        let hi = (rest.max(-half) + STILL).min(half);
        let t = if at <= -half {
            -1.0
        } else if at >= half {
            1.0
        } else if at < lo {
            -1.0 + (side + 1.0) * (at + half) / (lo + half)
        } else if at > hi {
            side + (1.0 - side) * (at - hi) / (half - hi)
        } else {
            side
        };
        (view.pad * (1.0 + t)).round() as usize
    }
}

/// The frame's sliding pieces ([`super::PanTracker::slides`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slides([Band; SLIDES]);

impl Slides {
    pub(super) fn bands(&self) -> impl Iterator<Item = &Band> {
        self.0.iter().take_while(|b| b.bottom > 0)
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].bottom == 0
    }

    /// For each pixel of the frame, the band (its number + 1; 0: none) whose
    /// piece its high-priority tile is; None without bands.
    pub(super) fn mask(&self, tiles: &[u8]) -> Option<Vec<u8>> {
        if self.is_empty() {
            return None;
        }
        let mut mask = vec![0u8; WIDTH * HEIGHT];
        for (n, band) in self.bands().enumerate() {
            let plane = band.plane as usize;
            for y in band.top as usize..band.bottom as usize {
                if line_scroll(tiles, plane, y).is_none_or(|(h, _)| h != band.scroll) {
                    continue;
                }
                let line = Line::of(tiles, plane, y);
                for x in band.left.max(0) as usize..(band.right.max(0) as usize).min(WIDTH) {
                    // Which plane's tile the HUD shows here: a drawn pixel of
                    // plane A, else one of B, else a clear one of either.
                    let here = |plane: usize| {
                        let (map, scroll) = map_for(tiles, plane, x, y);
                        sample(tiles, map, scroll, x, y, true).filter(|s| s.1).map(|s| s.0 & 0xf != 0)
                    };
                    let mine = match (line.high(tiles, x as i32), here(plane ^ 1)) {
                        (None, _) => false,
                        (Some(_), None) => true,
                        (Some(drawn), Some(other)) if plane == 0 => drawn || !other,
                        (Some(drawn), Some(other)) => drawn && !other,
                    };
                    if mine {
                        mask[y * WIDTH + x] = n as u8 + 1;
                    }
                }
            }
        }
        Some(mask)
    }
}

/// The scroll of `plane` on line `y`, and the width of the surface it goes
/// round; None where the line is not one surface moved as a whole: a map
/// off, or two cut by the window mask.
fn line_scroll(tiles: &[u8], plane: usize, y: usize) -> Option<(u16, u16)> {
    let first = plane * 2;
    let vs = rd16(tiles, VSCROLL + 2 * first);
    let (map, width) = match (vs >> 13) & 3 {
        0 => {
            let of = |x: usize| map_for(tiles, plane, x, y).0;
            let map = of(0);
            if (8..WIDTH).step_by(8).any(|x| of(x) != map) {
                return None;
            }
            (map, 512)
        }
        1 => (first, 512),
        _ => (first, 1024),
    };
    let shown = if width == 1024 || vs >> 13 & 3 == 1 { map_for(tiles, plane, 0, y).0 } else { map };
    if rd16(tiles, VSCROLL + 2 * shown) & 0x8000 != 0 {
        return None;
    }
    Some((hscroll(tiles, map, y) & (width - 1), width))
}

/// One line of one plane, to look at past the screen's sides too.
struct Line {
    /// The maps of the left and right halves of the surface.
    maps: [usize; 2],
    width: i32,
    scroll: i32,
    /// The row of the maps the line shows.
    row: usize,
}

impl Line {
    /// Only for a line [`line_scroll`] knows.
    fn of(tiles: &[u8], plane: usize, y: usize) -> Line {
        let first = plane * 2;
        let (scroll, width) = line_scroll(tiles, plane, y).unwrap_or((0, 512));
        let (maps, of) = match (rd16(tiles, VSCROLL + 2 * first) >> 13) & 3 {
            0 => {
                let map = map_for(tiles, plane, 0, y).0;
                ([map; 2], map)
            }
            1 => ([map_for(tiles, plane, 0, y).0; 2], first),
            _ => ([first, first + 1], first),
        };
        let row = (y + rd16(tiles, VSCROLL + 2 * of) as usize) & 511;
        Line { maps, width: width as i32, scroll: scroll as i32, row }
    }

    /// Whether a high-priority pixel is drawn on the screen's part.
    fn shows(&self, tiles: &[u8]) -> bool {
        // (A look at each tile first: most scrolled lines have none.)
        let tiled = (0..WIDTH as i32).step_by(8).chain([WIDTH as i32 - 1]).any(|x| self.high(tiles, x).is_some());
        tiled && (0..WIDTH as i32).any(|x| self.high(tiles, x) == Some(true))
    }

    /// The high-priority tile at screen column `x` (which may be off the
    /// screen): whether it has a drawn pixel there; None for none.
    fn high(&self, tiles: &[u8], x: i32) -> Option<bool> {
        let u = (x - self.scroll).rem_euclid(self.width) as usize;
        let map = self.maps[u / 512];
        let entry = rd16(tiles, map * 0x2000 + ((self.row / 8) * 64 + u % 512 / 8) * 2) as usize;
        (entry & 0x8000 != 0).then(|| pen(tiles, entry, self.row & 7, u & 7) != 0)
    }
}

#[derive(Clone, Copy, Default)]
struct Followed {
    /// [`line_scroll`] in the last frame.
    at: Option<(u16, u16)>,
    /// The frame it last moved in, while it counts as sliding.
    moved: Option<u64>,
}

/// Follows the line scrolls of both planes from frame to frame.
#[derive(Default)]
pub(super) struct Tracker {
    frame: u64,
    /// Both planes' lines; empty before the first frame.
    lines: Vec<Followed>,
    pub(super) slides: Slides,
}

impl Tracker {
    /// Game frame `frame`, whose tile RAM is `tiles`. The same frame again
    /// changes nothing.
    pub(super) fn update(&mut self, frame: u64, tiles: &[u8]) {
        let follows = !self.lines.is_empty() && frame >= self.frame && frame - self.frame <= FOLLOWS;
        if follows && frame == self.frame {
            return;
        }
        let elapsed = if follows { (frame - self.frame).min(4) as u32 } else { 0 };
        if !follows {
            self.lines = vec![Followed::default(); 2 * HEIGHT];
        }
        self.frame = frame;
        for (i, line) in self.lines.iter_mut().enumerate() {
            let at = line_scroll(tiles, i / HEIGHT, i % HEIGHT);
            match (line.at, at) {
                _ if !follows => {}
                (Some((was, w)), Some((h, width))) if w == width => {
                    let d = h.wrapping_sub(was) & (width - 1);
                    let step = d.min(width - d) as u32;
                    if step == 0 {
                        if h == 0 && line.moved.is_some_and(|m| frame - m > HOLD) {
                            line.moved = None;
                        }
                    } else {
                        // It slides once it is away from rest, and then
                        // until it is back and stays there.
                        let away = line.moved.is_some() || u32::from(h.min(width - h)) > STILL as u32;
                        line.moved = (step <= STEP * elapsed && away).then_some(frame);
                    }
                }
                _ => line.moved = None,
            }
            line.at = at;
        }
        self.slides = self.find(tiles);
    }

    /// The bands of the lines that move.
    fn find(&self, tiles: &[u8]) -> Slides {
        let mut slides = Slides::default();
        let mut n = 0;
        for plane in 0..2 {
            let lines = &self.lines[plane * HEIGHT..][..HEIGHT];
            // Each moving line with something on screen, and its scroll.
            let moving: Vec<Option<(u16, u16)>> = (0..HEIGHT)
                .map(|y| lines[y].at.filter(|_| lines[y].moved.is_some() && Line::of(tiles, plane, y).shows(tiles)))
                .collect();
            // Runs of them with one scroll.
            let mut runs: Vec<(Vec<usize>, u16, u16)> = Vec::new();
            for (y, at) in moving.iter().enumerate() {
                let Some((h, width)) = *at else { continue };
                match runs.last_mut() {
                    Some((ys, was, w)) if (*was, *w) == (h, width) && y - ys[ys.len() - 1] <= BAND_GAP + 1 => ys.push(y),
                    _ => runs.push((vec![y], h, width)),
                }
            }
            for (ys, scroll, width) in runs {
                let (top, bottom) = (ys[0], ys[ys.len() - 1] + 1);
                // Lines that moved alike further on, drawn on or not, are
                // part of it: a shake moves the whole plane.
                let alike = |y: &usize| lines[*y].moved.is_some() && lines[*y].at == Some((scroll, width));
                let above = (0..top).rev().take_while(alike).count();
                let below = (bottom..HEIGHT).take_while(alike).count();
                if above + bottom - top + below > BAND_LINES {
                    continue;
                }
                // Lines right next to each other that move differently are
                // one picture bent or combed (`fvipers`' name cards), which
                // shifts of their own would pull apart.
                let other = |y: usize| moving.get(y).copied().flatten().is_some_and(|at| at != (scroll, width));
                if ys.iter().any(|&y| other(y.wrapping_sub(1)) || other(y + 1)) {
                    continue;
                }
                let shown: Vec<Line> = ys.iter().map(|&y| Line::of(tiles, plane, y)).collect();
                for (left, right) in pieces(tiles, &shown) {
                    if n == SLIDES {
                        break;
                    }
                    if right - left > PIECE_WIDTH {
                        continue;
                    }
                    // Its centre at scroll zero: the one nearest the middle of
                    // those the surface has.
                    let middle = WIDTH as i32 / 2;
                    let (centre, round) = ((left + right) / 2, width as i32);
                    let rest = (centre - scroll as i32 - middle + round / 2).rem_euclid(round) - round / 2 + middle;
                    slides.0[n] = Band {
                        plane: plane as u8,
                        top: top as u16,
                        bottom: bottom as u16,
                        left: left as i16,
                        right: right as i16,
                        scroll,
                        rest: rest as i16,
                    };
                    n += 1;
                }
            }
        }
        slides
    }
}

/// The pieces of `lines` that have something on screen, as columns
/// `left..right` in game pixels, followed past the screen's sides.
fn pieces(tiles: &[u8], lines: &[Line]) -> Vec<(i32, i32)> {
    let drawn = |x: i32| lines.iter().any(|l| l.high(tiles, x) == Some(true));
    let mut pieces: Vec<(i32, i32)> = Vec::new();
    for x in (0..WIDTH as i32).filter(|&x| drawn(x)) {
        match pieces.last_mut() {
            Some(p) if x - p.1 <= PIECE_GAP => p.1 = x + 1,
            _ => pieces.push((x, x + 1)),
        }
    }
    let go_on = |mut from: i32, step: i32| {
        let mut x = from;
        while (x - from).abs() <= PIECE_GAP && from.abs() <= 2 * PIECE_WIDTH {
            x += step;
            if drawn(x) {
                from = x;
            }
        }
        from
    };
    let last = pieces.len().saturating_sub(1);
    for (i, p) in pieces.iter_mut().enumerate() {
        if i == 0 {
            p.0 = go_on(p.0, -1);
        }
        if i == last {
            p.1 = go_on(p.1 - 1, 1) + 1;
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    /// Made-up tiles: plane A one 1024-pixel surface scrolled line by line
    /// (the left/right split, as `daytona`'s banner), plane B off until
    /// used; tile n a high-priority block in colour n.
    struct Scene {
        tiles: Vec<u8>,
        palette: Vec<u8>,
        tracker: PanTracker,
        frame: u64,
    }

    fn put(t: &mut [u8], off: usize, v: u16) {
        t[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }

    impl Scene {
        fn new() -> Self {
            let mut tiles = vec![0u8; 0x10_0000];
            put(&mut tiles, HSCROLL, 0x8000);
            put(&mut tiles, VSCROLL, 0x4000);
            put(&mut tiles, VSCROLL + 2, 0x4000);
            put(&mut tiles, VSCROLL + 4, 0x8000);
            put(&mut tiles, VSCROLL + 6, 0x8000);
            for n in 1..4 {
                tiles[CHAR_BASE + 32 * n..CHAR_BASE + 32 * (n + 1)].fill(0x11 * n as u8);
            }
            let mut palette = vec![0u8; 0x2_0000];
            for (n, c) in [(1, 0x001f), (2, 0x03e0), (3, 0x7c00)] {
                put(&mut palette, 2 * n, c);
            }
            Scene { tiles, palette, tracker: PanTracker::default(), frame: 100 }
        }

        /// `len` cells of tile `tile` from surface column `col`, on cell row
        /// `row` of plane A.
        fn text(&mut self, col: usize, row: usize, len: usize, tile: u16) {
            for c in col..col + len {
                let c = c % 128;
                put(&mut self.tiles, (c / 64) * 0x2000 + (row * 64 + c % 64) * 2, 0x8000 | tile);
            }
        }

        fn scroll(&mut self, rows: std::ops::Range<usize>, h: i32) {
            for y in rows.start * 8..rows.end * 8 {
                put(&mut self.tiles, LINE_SCROLL + 2 * y, (h & 0x3ff) as u16);
            }
        }

        /// The next frame followed and its HUD layer drawn: per colour the
        /// first column and one past the last, on cell row `row`.
        fn draw(&mut self, view: &View, row: usize, colour: [u8; 3]) -> Option<(i32, i32)> {
            self.tracker.update(self.frame, &self.tiles);
            let view = view.with_slides(self.tracker.slides());
            let l = layers_2d(&self.tiles, &self.palette, &view, true);
            let y = row * 8 + 4;
            let cols: Vec<usize> =
                (0..l.ext_w).filter(|&x| l.hud[(y * l.ext_w + x) * 4..][..4] == [colour[0], colour[1], colour[2], 255]).collect();
            // In the screen's columns: 0 at the 4:3 left edge.
            let at = |x: usize| x as i32 - view.pad.round() as i32;
            Some((at(*cols.first()?), at(cols[cols.len() - 1]) + 1))
        }

        fn next(&mut self, view: &View, row: usize, colour: [u8; 3]) -> Option<(i32, i32)> {
            self.frame += 1;
            self.draw(view, row, colour)
        }
    }

    fn views() -> [View; 3] {
        [16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0].map(|a| View::new(384, a, Hud::Edges))
    }

    /// Slide text `len` cells long from just past the right side to just past
    /// the left, `v` pixels a frame, and check it in every frame.
    fn slide_across(len: usize, v: i32) {
        for view in views() {
            let mut s = Scene::new();
            s.text(0, 20, len, 1);
            let pad = view.pad.round() as i32;
            let width = len as i32 * 8;
            let mut last: Option<(i32, i32)> = None;
            let mut x = WIDTH as i32 + 8;
            let mut seen = 0;
            while x + width > -8 {
                s.scroll(20..21, x);
                if let Some((l, r)) = s.next(&view, 20, RED) {
                    seen += 1;
                    if let Some((was_l, was_r)) = last {
                        // Never back, never more than the ramp's step.
                        let most = (v as f32 * (1.0 + view.pad / (RAMP - STILL - 8.0))).ceil() as i32 + 1;
                        for step in [was_l - l, was_r - r] {
                            assert!((0..=most).contains(&step), "{step} at {x}, {len} cells, pad {pad}");
                        }
                    } else {
                        // In at the wide picture's side.
                        assert!(r >= WIDTH as i32 + pad - v, "{r} {pad}");
                    }
                    last = Some((l, r));
                }
                x -= v;
            }
            assert!(seen > (WIDTH as i32 + width) / v - 3);
            // And out at the other side.
            assert!(last.unwrap().1 <= v - pad + 8, "{last:?} {pad}");
        }
    }

    #[test]
    fn a_sliding_line_crosses_without_a_jump() {
        slide_across(20, 4);
        slide_across(27, 16);
        slide_across(2, 3);
        // As wide as the screen and wider (`daytona`'s banner).
        slide_across(63, 4);
    }

    #[test]
    fn a_line_that_touches_a_side_is_at_that_side() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let pad = view.pad.round() as i32;
        let mut s = Scene::new();
        s.text(0, 20, 20, 1);
        // Its right end on the screen's right edge, then its left on the left.
        for (from, at) in [(WIDTH as i32 - 160 + 4, WIDTH as i32 + pad - 160), (4, -pad)] {
            s.scroll(20..21, from);
            s.next(&view, 20, RED);
            s.scroll(20..21, from - 4);
            assert_eq!(s.next(&view, 20, RED).unwrap().0, at);
        }
    }

    #[test]
    fn a_line_at_rest_is_where_it_was() {
        // Text in each third, standing still with a scroll or without: placed
        // by its third, as a frame drawn on its own.
        for view in views() {
            for (col, h) in [(2, 0), (20, 0), (50, 0), (2, 24), (20, -40)] {
                let mut s = Scene::new();
                s.text(col, 20, 8, 1);
                s.scroll(20..21, h);
                let first = s.draw(&view, 20, RED);
                for _ in 0..5 {
                    assert_eq!(s.next(&view, 20, RED), first);
                }
                assert!(s.tracker.slides().is_empty());
            }
        }
    }

    #[test]
    fn a_line_slides_in_and_stops_without_a_jump() {
        for view in views() {
            // Off the middle too, and bouncing past rest, as `topskatr`'s.
            for col in [8, 21, 40] {
                let mut s = Scene::new();
                s.text(col, 20, 20, 1);
                let mut standing = Scene::new();
                standing.text(col, 20, 20, 1);
                let rest = standing.draw(&view, 20, RED).unwrap();
                let from = WIDTH as i32;
                let path = (0..=from / 8).map(|i| (from - 8 * i).max(0)).chain([-6, -9, -6, -3, 0, 0, 0, 0, 0, 0]);
                let mut last = None;
                let mut end = None;
                for h in path {
                    s.scroll(20..21, h);
                    let now = s.next(&view, 20, RED);
                    if let (Some((l, r)), Some((was_l, _))) = (now, last) {
                        let most = (8.0 * (1.0 + view.pad / (RAMP - STILL - 8.0))).ceil() as i32 + 1;
                        let step: i32 = was_l - l;
                        // (The last part is cut at the screen's side coming in.)
                        assert!(r - l < 160 || step.abs() <= most, "{step} at {h} col {col}");
                    }
                    last = now;
                    end = now;
                }
                assert_eq!(end.unwrap(), rest, "col {col}");
                assert!(s.tracker.slides().is_empty(), "released at rest");
            }
        }
    }

    #[test]
    fn a_line_stopped_off_its_rest_stays_put() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        s.text(0, 20, 12, 1);
        for h in (0..20).map(|i| 400 - 8 * i) {
            s.scroll(20..21, h);
            s.next(&view, 20, RED);
        }
        let stopped = s.draw(&view, 20, RED);
        for _ in 0..10 {
            assert_eq!(s.next(&view, 20, RED), stopped);
        }
    }

    #[test]
    fn what_stands_beside_a_sliding_line_stays() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        // A label right above the line (`daytona`'s AUTO DRIVE), and a number
        // on plane B under its path.
        s.text(24, 19, 12, 2);
        s.text(0, 20, 30, 1);
        s.scroll(20..21, 500);
        for off in [VSCROLL + 4, VSCROLL + 6] {
            put(&mut s.tiles, off, 0);
        }
        for c in 2..6 {
            put(&mut s.tiles, 2 * 0x2000 + (20 * 64 + c) * 2, 0x8003);
        }
        let label = s.draw(&view, 19, GREEN);
        let under = s.draw(&view, 20, BLUE);
        for h in (0..80).map(|i| 500 - 8 * i) {
            s.scroll(20..21, h);
            s.next(&view, 20, RED);
            assert_eq!(s.draw(&view, 19, GREEN), label, "at {h}");
            // Seen but where the line is over it.
            if !(-240..48).contains(&h) {
                assert_eq!(s.draw(&view, 20, BLUE), under, "at {h}");
            }
        }
    }

    #[test]
    fn a_loaded_state_and_a_jump_of_the_scroll_slide_nothing() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        s.text(0, 20, 12, 1);
        s.scroll(20..21, 300);
        s.draw(&view, 20, RED);
        s.scroll(20..21, 292);
        s.next(&view, 20, RED);
        assert!(!s.tracker.slides().is_empty());
        // An earlier frame, or one long after: a state load.
        for frame in [50, 500] {
            s.frame = frame;
            s.draw(&view, 20, RED);
            assert!(s.tracker.slides().is_empty());
            s.scroll(20..21, 284);
            s.next(&view, 20, RED);
            assert!(!s.tracker.slides().is_empty());
            s.scroll(20..21, 292);
        }
        // A scroll that jumps is another page, not a slide.
        s.scroll(20..21, 100);
        s.next(&view, 20, RED);
        assert!(s.tracker.slides().is_empty());
    }

    #[test]
    fn a_number_that_grows_or_blinks_slides_nothing() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        let mut alone = |len: usize| {
            s.text(18, 20, len, 1);
            let now = s.next(&view, 20, RED);
            assert!(s.tracker.slides().is_empty());
            let mut fresh = Scene::new();
            fresh.text(18, 20, len, 1);
            assert_eq!(now, fresh.draw(&view, 20, RED));
        };
        for len in [1, 2, 3, 4] {
            alone(len);
        }
    }

    #[test]
    fn a_wide_bar_and_a_tall_page_are_not_text() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        s.text(0, 0, 128, 1);
        (2..40).for_each(|row| s.text(10, row, 4, 2));
        for h in [0, 8, 16] {
            s.scroll(0..40, h);
            s.next(&view, 20, RED);
            assert!(s.tracker.slides().is_empty());
        }
    }

    #[test]
    fn a_shaken_hud_moves_as_the_game_moves_it() {
        for view in views() {
            for col in [2, 26, 50] {
                let mut s = Scene::new();
                s.text(col, 20, 10, 1);
                let rest = s.draw(&view, 20, RED).unwrap();
                for h in [6, -9, 12, -14, 3, 0, 0, 0, 0] {
                    s.scroll(20..21, h);
                    assert_eq!(s.next(&view, 20, RED), Some((rest.0 + h, rest.1 + h)), "col {col}");
                }
            }
        }
    }

    #[test]
    fn a_shake_of_the_whole_plane_slides_nothing() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        // Labels at both sides, close enough to be one run across.
        (0..6).for_each(|i| s.text(i * 11, 2, 5, 1));
        for h in [0, 40, -40, 24, 0, 32] {
            s.scroll(0..48, h);
            s.next(&view, 2, RED);
            assert!(s.tracker.slides().is_empty(), "{h}");
        }
    }

    #[test]
    fn lines_that_bend_or_comb_are_left_whole() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        // Every other line from one side and the rest from the other, and a
        // slant: each line a little further than the one above.
        let combed: fn(i32, i32) -> i32 = |i, y| if y % 2 == 0 { 200 - 4 * i } else { 4 * i - 200 };
        let bent: fn(i32, i32) -> i32 = |i, y| 200 - 4 * i + 2 * (y % 8);
        for at in [combed, bent] {
            let mut s = Scene::new();
            s.text(24, 20, 16, 1);
            for i in 1..8 {
                for y in 160..168 {
                    put(&mut s.tiles, LINE_SCROLL + 2 * y as usize, (at(i, y) & 0x3ff) as u16);
                }
                s.next(&view, 20, RED);
                assert!(s.tracker.slides().is_empty(), "{i}");
            }
        }
    }

    #[test]
    fn a_line_reads_as_the_screen_does() {
        let mut s = Scene::new();
        (0..128).step_by(3).for_each(|c| s.text(c, 20, 2, 1));
        for h in [0, 5, 360, 511, 512, 700, 1023] {
            s.scroll(20..21, h);
            let line = Line::of(&s.tiles, 0, 163);
            for x in 0..WIDTH {
                let (map, scroll) = map_for(&s.tiles, 0, x, 163);
                let on = sample(&s.tiles, map, scroll, x, 163, false).is_some();
                assert_eq!(line.high(&s.tiles, x as i32) == Some(true), on, "{x} at {h}");
            }
        }
    }
}
