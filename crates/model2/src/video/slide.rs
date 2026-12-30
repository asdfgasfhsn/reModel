//! Lines of the HUD that slide across the screen, in a wide view with the HUD
//! at the edges.
//!
//! A piece that stands still goes to an edge or stays in the middle by the
//! third of the screen it is in ([`third_of`]), which for a piece that moves
//! means a jump at each boundary it passes. Games slide such lines by the
//! scroll of a tile plane (`daytona`'s "ROLLING START!!", `topskatr`'s
//! CREDIT), so a line of a plane whose scroll moves is known to move, and
//! everything high-priority on it moves with it. Such a band of lines is taken
//! out of the elements and placed by a shift that goes continuously with its
//! place ([`Band::shift`]): from the one it had standing, through its place on
//! the way, to the one it has when it stands again, which is always the
//! elements' own.
//!
//! The pieces' pixels on the screen are picked from the tile planes
//! ([`Slides::mask`]); what a piece has past the screen's sides, which a wide
//! view has room for, is read from its lines ([`Slides::past`]).
//!
//! That a line moves takes the frames before to tell ([`Tracker`], part of
//! [`super::PanTracker`]); a frame drawn on its own has no sliding lines.

use super::*;

/// The most bands a frame has; more are left to the elements.
const SLIDES: usize = 16;

/// The most a line's scroll moves in a frame and is still a slide. A larger
/// step is a jump: a page put up, or a line taken back to the other side.
const STEP: u16 = 48;

/// The most frames between two looked at for the second to follow the first
/// (a player leaves some undrawn); after more, or going back, no line is
/// known to move.
const FOLLOWS: u64 = 8;

/// How many frames a line stands before it counts as stopped: some games
/// move theirs every few frames only.
const HOLD: u64 = 3;

/// The frames over which a piece that has stopped goes from the shift it slid
/// by to the one it has standing.
const SETTLE: u8 = 20;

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

/// The most (in half pixels) a piece's middle goes in a frame besides the
/// scroll, when tiles of it are drawn or cleared as it slides; and half as far
/// as the scroll went.
const REDRAWN: i32 = 8;

/// The least blank pixels between the end of a line that goes nearly all
/// round its surface and its beginning.
const SEAM: i32 = 16;

/// The way (game pixels) over which a piece's shift goes from one third's to
/// the next, half of it on either side of the thirds' boundary.
const RAMP: f32 = 124.0;

/// How far (game pixels) from where it stood a piece keeps the shift it had
/// there (a shaken HUD moves as the game moves it), and the way after that on
/// which it goes over to the shift of its place.
const STILL: u16 = 16;
const BEGIN: u8 = 96;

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
    /// Twice its middle column, by which it is placed: that of `left..right`,
    /// which it follows by steps ([`REDRAWN`]) when the game changes
    /// the text on the way.
    middle: i16,
    /// The third whose shift it had standing, before it slid; it counts while
    /// `begun`, how far it is into the slide, is below [`BEGIN`].
    from: u8,
    begun: u8,
    /// How far it has settled since it stopped, up to [`SETTLE`]; 0 while it
    /// slides.
    settled: u8,
}

impl Band {
    /// The box of the piece in game pixels: (x0, y0, x1, y1).
    pub(super) fn bounds(&self) -> (f32, f32, f32, f32) {
        (self.left as f32, self.top as f32, self.right as f32, self.bottom as f32)
    }

    /// Where the extended layer puts original game pixel x of the piece
    /// (`x + offset`, as [`third_offset`]) while it slides.
    ///
    /// A piece that stands has the shift of the third its centre is in; this
    /// is the same but for a ramp ([`RAMP`]) over each boundary. So it never
    /// jumps, comes in at the wide picture's side, and one that stops away
    /// from a boundary is where it would be drawn standing.
    fn offset(&self, view: &View) -> f32 {
        let ramp = |mid: f32| {
            let past = |edge: f32| ((mid - edge) / RAMP + 0.5).clamp(0.0, 1.0);
            past(WIDTH as f32 / 3.0 - THIRD_MARGIN) + past(WIDTH as f32 * 2.0 / 3.0 + THIRD_MARGIN)
        };
        let sliding = ramp(self.middle as f32 / 2.0);
        let from = self.from as f32;
        let thirds = from + (sliding - from) * self.begun as f32 / BEGIN as f32;
        // (The right third's shift is [`third_offset`]'s, rounded up.)
        let right = (2.0 * view.pad).ceil() - view.pad;
        view.pad * thirds.min(1.0) + right * (thirds - 1.0).max(0.0)
    }

    /// [`Band::offset`] for what would have the shift `standing`, which it
    /// reaches as it settles.
    pub(super) fn shift(&self, view: &View, standing: usize) -> usize {
        let (from, part) = (self.offset(view), self.settled as f32 / SETTLE as f32);
        (from + (standing as f32 - from) * part).round() as usize
    }

    /// Whether it has stopped, and is on the way to where it stands: it is
    /// one of the elements then.
    pub(super) fn settles(&self) -> bool {
        self.settled > 0
    }
}

/// A pixel of a piece past the screen's sides, where it goes in the extended
/// HUD layer (`at`: `y * ext_w + ex`).
pub(super) struct Past {
    pub(super) at: usize,
    pub(super) plane: usize,
    /// Its map and cell there (`cy * 64 + cx`), the cell's entry, the row and
    /// column in the tile, and the palette index there.
    pub(super) map: usize,
    pub(super) cell: usize,
    pub(super) entry: usize,
    pub(super) row: usize,
    pub(super) col: usize,
    pub(super) colour: usize,
}

/// Which of a frame's hits each of `past` goes in, one for each place, after
/// the screen's [`WIDTH`] x [`HEIGHT`].
pub(super) fn past_hits(past: &[Past]) -> impl Iterator<Item = (&Past, usize)> {
    let (mut next, mut at) = (WIDTH * HEIGHT, usize::MAX);
    past.iter().map(move |p| {
        next += (p.at != at) as usize;
        at = p.at;
        (p, next - 1)
    })
}

/// The frame's sliding pieces ([`super::PanTracker::slides`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slides {
    bands: [Band; SLIDES],
    /// Where the HUD was before the wipe that is on ([`super::wipe`]).
    held: super::wipe::Held,
}

impl From<&[Band]> for Slides {
    fn from(bands: &[Band]) -> Slides {
        Slides { bands: std::array::from_fn(|n| bands.get(n).copied().unwrap_or_default()), ..Slides::default() }
    }
}

impl Slides {
    pub(super) fn bands(&self) -> impl Iterator<Item = &Band> {
        self.bands.iter().take_while(|b| b.bottom > 0)
    }

    /// The band the mask calls `n`.
    pub(super) fn band(&self, n: u8) -> &Band {
        &self.bands[n as usize - 1]
    }

    /// These, with the HUD held for a wipe.
    pub(super) fn with_held(mut self, held: super::wipe::Held) -> Slides {
        self.held = held;
        self
    }

    pub(super) fn held(&self) -> &super::wipe::Held {
        &self.held
    }

    pub fn is_empty(&self) -> bool {
        self.bands[0].bottom == 0
    }

    /// Which bands (the mask's numbers) are out of the elements.
    pub(super) fn out(&self) -> [bool; SLIDES + 1] {
        std::array::from_fn(|n| n > 0 && !self.bands[n - 1].settles())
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

    /// The high-priority tile pixels the pieces have past the screen's sides
    /// (within their own `left..right`, so not what else the plane holds
    /// there) that fall in an extended layer `ext_w` wide. `shift(n, y,
    /// right)` is band `n`'s shift on line `y` at that side. They are sorted
    /// by place, drawn before pen 0 and then plane A first: the first at a
    /// place counts.
    ///
    /// None on a 512-pixel surface: the screen is nearly as wide, so what is
    /// past one side of it is the piece's other end or its copy one surface
    /// round, which would show beside it.
    pub(super) fn past(&self, tiles: &[u8], ext_w: usize, shift: impl Fn(u8, usize, bool) -> usize) -> Vec<Past> {
        let mut past = Vec::new();
        for plane in 0..2 {
            for (n, band) in self.bands().enumerate().filter(|b| b.1.plane as usize == plane) {
                let (left, right) = (band.left as i32, band.right as i32);
                for y in band.top as usize..band.bottom as usize {
                    if line_scroll(tiles, plane, y).is_none_or(|(h, _)| h != band.scroll) {
                        continue;
                    }
                    let line = Line::of(tiles, plane, y);
                    if line.width == 512 {
                        continue;
                    }
                    for (side, xs) in [(false, left..right.min(0)), (true, left.max(WIDTH as i32)..right)] {
                        if xs.is_empty() {
                            continue;
                        }
                        let by = shift(n as u8 + 1, y, side) as i32;
                        for x in xs.filter(|x| (0..ext_w as i32).contains(&(x + by))) {
                            let Some((map, cell, entry, col)) = line.tile(tiles, x) else { continue };
                            let row = line.row & 7;
                            past.push(Past {
                                at: y * ext_w + (x + by) as usize,
                                plane,
                                map,
                                cell,
                                entry,
                                row,
                                col,
                                colour: (entry & 0x7f80) >> 3 | pen(tiles, entry, row, col) as usize,
                            });
                        }
                    }
                }
            }
        }
        sort(&mut past);
        past
    }

    /// The high-priority pixels of plane B under the pieces of plane A (`mask`
    /// is [`Slides::mask`]'s), which the screen does not show, each at the place
    /// `at` gives for its screen pixel.
    pub(super) fn under(&self, tiles: &[u8], mask: &[u8], at: impl Fn(usize, usize) -> usize) -> Vec<Past> {
        let covered = |i: &usize| mask[*i] != 0 && self.band(mask[*i]).plane == 0;
        (0..WIDTH * HEIGHT)
            .filter(covered)
            .filter_map(|i| {
                let (x, y) = (i % WIDTH, i / WIDTH);
                let (map, scroll) = map_for(tiles, 1, x, y);
                let (entry, row, col, cell) = locate_cell(tiles, map, scroll, x, y)?;
                let colour = (entry & 0x7f80) >> 3 | pen(tiles, entry, row, col) as usize;
                (entry & 0x8000 != 0).then(|| Past { at: at(x, y), plane: 1, map, cell, entry, row, col, colour })
            })
            .collect()
    }
}

/// By place, drawn before pen 0 and then as they were: the first at a place
/// counts.
pub(super) fn sort(past: &mut [Past]) {
    past.sort_by_key(|p| (p.at, p.colour & 0xf == 0, p.plane));
}

/// The scroll of `plane` on line `y`, and the width of the surface it goes
/// round; None where the line is not one surface moved as a whole: a map
/// off, or two cut by the window mask.
fn line_scroll(tiles: &[u8], plane: usize, y: usize) -> Option<(u16, u16)> {
    let (map, width) = scrolled(tiles, plane, y)?;
    Some((hscroll(tiles, map, y) & (width - 1), width))
}

/// Gives line `y` of `plane`, which [`line_scroll`] knows, another scroll.
fn set_scroll(tiles: &mut [u8], plane: usize, y: usize, scroll: u16) {
    let Some((map, _)) = scrolled(tiles, plane, y) else { return };
    let line = rd16(tiles, HSCROLL + 2 * map) & 0x8000 != 0;
    let at = if line { LINE_SCROLL + 0x400 * map + 2 * y } else { HSCROLL + 2 * map };
    tiles[at..at + 2].copy_from_slice(&scroll.to_le_bytes());
}

/// The map whose scroll moves [`line_scroll`]'s line, and the width.
fn scrolled(tiles: &[u8], plane: usize, y: usize) -> Option<(usize, u16)> {
    let first = plane * 2;
    let vs = rd16(tiles, VSCROLL + 2 * first);
    let (map, width) = match (vs >> 13) & 3 {
        0 => {
            // The window mask, a bit for each cell: the same all along.
            let word = |n: usize| rd16(tiles, MASK[plane] + y * 8 + n * 2);
            let map = map_for(tiles, plane, 0, y).0;
            let all = if map == first { 0 } else { 0xffff };
            if (0..3).any(|n| word(n) != all) || (word(3) ^ all) & 0xfffc != 0 {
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
    Some((map, width))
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

    /// The line with another scroll.
    fn at(self, scroll: u16) -> Line {
        Line { scroll: scroll as i32, ..self }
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
        self.tile(tiles, x).map(|(_, _, entry, col)| pen(tiles, entry, self.row & 7, col) != 0)
    }

    /// The high-priority tile there: its map, cell and entry, and the column
    /// in it.
    fn tile(&self, tiles: &[u8], x: i32) -> Option<(usize, usize, usize, usize)> {
        let u = (x - self.scroll).rem_euclid(self.width) as usize;
        let map = self.maps[u / 512];
        let cell = (self.row / 8) * 64 + u % 512 / 8;
        let entry = rd16(tiles, map * 0x2000 + cell * 2) as usize;
        (entry & 0x8000 != 0).then_some((map, cell, entry, u & 7))
    }
}

#[derive(Clone, Copy, Default)]
struct Followed {
    /// [`line_scroll`] in the last frame.
    at: Option<(u16, u16)>,
    /// The scroll it last stood at, or was at when a piece was first seen in
    /// it.
    stood: u16,
    /// It moves, or is part of a piece.
    slides: bool,
    /// For how many frames it has not moved.
    still: u8,
    /// Something was seen on it in the last frame it moved in.
    shown: bool,
    /// The piece it is part of, by [`Slides::band`]'s number; 0 for none.
    band: u8,
    /// [`Band::begun`] and [`Band::settled`].
    begun: u8,
    settled: u8,
}

impl Followed {
    /// It stands at `at`.
    fn stands(at: Option<(u16, u16)>) -> Followed {
        Followed { at, stood: at.map_or(0, |a| a.0), ..Default::default() }
    }
}

/// How far apart two scrolls of a surface `width` wide are.
fn apart(a: u16, b: u16, width: u16) -> u16 {
    let d = a.wrapping_sub(b) & (width - 1);
    d.min(width - d)
}

/// Follows the line scrolls of both planes from frame to frame.
#[derive(Default)]
pub(super) struct Tracker {
    frame: u64,
    /// Both planes' lines; empty before the first frame.
    lines: Vec<Followed>,
    /// For how many frames each piece has stood.
    stands: [u8; SLIDES],
    pub(super) slides: Slides,
}

impl Tracker {
    /// Game frame `frame`, whose tile RAM is `tiles`. The same frame again
    /// changes nothing. `view` is the one the frame is drawn for: its HUD
    /// split tells where a piece stood.
    pub(super) fn update(&mut self, frame: u64, tiles: &[u8], palette: &[u8], view: &View) {
        let follows = !self.lines.is_empty() && frame >= self.frame && frame - self.frame <= FOLLOWS;
        if follows && frame == self.frame {
            return;
        }
        let by = if follows { (frame - self.frame) as u8 } else { 0 };
        self.frame = frame;
        if !follows {
            let at = |i: usize| Followed::stands(line_scroll(tiles, i / HEIGHT, i % HEIGHT));
            self.lines = (0..2 * HEIGHT).map(at).collect();
            self.slides = Slides::default();
            return;
        }
        // The lines that moved; and the pieces that did not, whole.
        let mut moved = vec![false; 2 * HEIGHT];
        let mut stands = [true; SLIDES + 1];
        for (i, line) in self.lines.iter_mut().enumerate() {
            let at = line_scroll(tiles, i / HEIGHT, i % HEIGHT);
            if at == line.at {
                continue;
            }
            stands[line.band as usize] = false;
            match (line.at, at) {
                (Some((was, w)), Some((h, width))) if w == width && apart(h, was, w) <= STEP * u16::from(by.min(4)) => {
                    line.at = at;
                    moved[i] = true;
                }
                _ => *line = Followed::stands(at),
            }
        }
        let was = self.slides;
        self.settle(tiles, &moved, &stands, by);
        for (i, line) in self.lines.iter_mut().enumerate() {
            let Some((h, width)) = line.at.filter(|_| moved[i]) else {
                // (A line in no piece is where it stands already.)
                line.still = line.still.saturating_add(by);
                if line.band == 0 && u64::from(line.still) >= HOLD {
                    *line = Followed { still: line.still, ..Followed::stands(line.at) };
                }
                continue;
            };
            line.still = 0;
            if !line.slides {
                line.slides = true;
                line.shown = Line::of(tiles, i / HEIGHT, i % HEIGHT).at(line.stood).shows(tiles);
                line.begun = if line.shown { 0 } else { BEGIN };
            }
            let gone = apart(h, line.stood, width).saturating_sub(STILL);
            line.begun = line.begun.max(gone.min(BEGIN as u16) as u8);
            line.settled = line.settled.saturating_sub(by);
        }
        let kept = self.slides.bands().count();
        self.find(tiles, &moved);
        self.begin(&was, kept, tiles, palette, view);
    }

    /// Gives the pieces found (those after the first `kept`) the third they
    /// started from: that of the piece it was in the last frame, or that of
    /// the element it was part of, standing (a row of a table goes with the
    /// table).
    fn begin(&mut self, was: &Slides, kept: usize, tiles: &[u8], palette: &[u8], view: &View) {
        let place = |b: &Band| (b.left + b.right) / 2;
        // The frame with every line that moves where it stood, and where each
        // cell goes in a view a cell wider at each side: 0, 8 or 16.
        let mut standing: Option<(Vec<u8>, Vec<usize>)> = None;
        let slides = self.slides;
        for (n, band) in slides.bands().enumerate().skip(kept) {
            let round = self.lines[band.plane as usize * HEIGHT + band.top as usize].at.unwrap().1 as i32;
            let near = |by: i32| (by + round / 2).rem_euclid(round) - round / 2;
            let before = was
                .bands()
                .filter(|b| b.plane == band.plane && b.top < band.bottom && band.top < b.bottom)
                .min_by_key(|b| (place(b) - place(band)).abs());
            let found = &mut self.slides.bands[n];
            if let Some(b) = before {
                let went = near(band.scroll as i32 - b.scroll as i32);
                let there = b.middle as i32 + 2 * went;
                let most = REDRAWN + went.abs();
                let on = band.middle as i32 - there;
                // (Not another one of the line, come in.)
                let (left, right) = (b.left as i32 + went, b.right as i32 + went);
                if left < band.right as i32 && (band.left as i32) < right {
                    found.middle = (there + on.clamp(-most, most)) as i16;
                }
            }
            if band.begun >= BEGIN {
                continue;
            }
            if let Some(b) = before {
                found.from = b.from;
                continue;
            }
            let lines = &self.lines;
            let (tiles, cells) = standing.get_or_insert_with(|| {
                let mut tiles = tiles.to_vec();
                for (i, line) in lines.iter().enumerate().filter(|l| l.1.slides && l.1.begun < BEGIN) {
                    set_scroll(&mut tiles, i / HEIGHT, i % HEIGHT, line.stood);
                }
                let view = View { pad: 8.0, slides: Slides::default(), ..*view };
                let cells = hud_shifts(&view, true, || Planes::of(&tiles, palette, &view).elements(&view));
                (tiles, cells)
            });
            let line = lines[band.plane as usize * HEIGHT + band.top as usize];
            let (stood, width) = (line.stood, line.at.unwrap().1);
            let back =
                (stood.wrapping_sub(band.scroll).wrapping_add(width / 2) & (width - 1)) as i16 - (width / 2) as i16;
            let there = Band { scroll: stood, left: band.left + back, right: band.right + back, ..*band };
            let mask = Slides::from([there].as_slice()).mask(tiles).unwrap_or_default();
            let mut thirds = [0; 3];
            for i in (0..mask.len()).filter(|&i| mask[i] != 0) {
                thirds[cells[i / WIDTH / 8 * CELLS_X + i % WIDTH / 8] / 8] += 1;
            }
            found.from = (0..3).max_by_key(|&t| thirds[t]).unwrap() as u8;
        }
    }

    /// Of the pieces there were, keeps those that have not moved (`stands`,
    /// by number) as they were, a step nearer to where they stand, and lets go
    /// of the rest and of those that are there.
    fn settle(&mut self, tiles: &[u8], moved: &[bool], stands: &[bool; SLIDES + 1], by: u8) {
        let (was, for_frames) = (self.slides, self.stands);
        self.slides = Slides::default();
        let mut kept = 0;
        for (n, band) in was.bands().enumerate() {
            let number = n as u8 + 1;
            let plane = band.plane as usize;
            let of = |i: &usize| self.lines[*i].band == number;
            let lines: Vec<usize> = (plane * HEIGHT..(plane + 1) * HEIGHT).filter(of).collect();
            // (A line may have several pieces, which move alike; it has the
            // number of the first.)
            let first = was.bands().position(|b| (b.plane, b.top) == (band.plane, band.top)).unwrap();
            if !stands[first + 1] {
                for i in lines.into_iter().filter(|&i| !moved[i]) {
                    self.lines[i] = Followed::stands(self.lines[i].at);
                }
                continue;
            }
            let stood = (for_frames[n] + by).min(HOLD as u8 + SETTLE);
            let settled = band.settled.max(stood.saturating_sub(HOLD as u8 - 1));
            let shows = |y: usize| Line::of(tiles, plane, y).shows(tiles);
            if settled >= SETTLE || !(band.top as usize..band.bottom as usize).any(shows) {
                lines.iter().for_each(|&i| self.lines[i] = Followed::stands(self.lines[i].at));
                continue;
            }
            self.slides.bands[kept] = Band { settled, ..*band };
            self.stands[kept] = stood;
            kept += 1;
            for i in lines {
                (self.lines[i].band, self.lines[i].settled) = (kept as u8, settled);
            }
        }
    }

    /// Adds the pieces on the lines that `moved` to those that stand.
    fn find(&mut self, tiles: &[u8], moved: &[bool]) {
        let mut n = self.slides.bands().count();
        for plane in 0..2 {
            let first = plane * HEIGHT;
            // Each sliding line with something on screen, and its scroll.
            let mut moving: Vec<Option<(u16, u16)>> = vec![None; HEIGHT];
            // The piece each was part of.
            let was: Vec<u8> = self.lines[first..][..HEIGHT].iter().map(|l| l.band).collect();
            for y in 0..HEIGHT {
                let line = &mut self.lines[first + y];
                if !line.slides || !moved[first + y] {
                    continue;
                }
                let shows = Line::of(tiles, plane, y).shows(tiles);
                if shows && line.band == 0 && line.shown && line.begun > 0 {
                    // On screen before, but in no piece: it stood, as far as
                    // the elements go.
                    (line.stood, line.begun) = (line.at.unwrap().0, 0);
                }
                line.shown = shows;
                line.band = 0;
                moving[y] = line.at.filter(|_| shows);
            }
            let lines = &mut self.lines[first..][..HEIGHT];
            // Runs of them with one scroll, and the piece that was there: a
            // line just come on screen (a letter's top) joins the piece it is
            // next to.
            let mut runs: Vec<(Vec<usize>, u8, (u16, u16))> = Vec::new();
            for (y, at) in moving.iter().enumerate() {
                let Some(at) = *at else { continue };
                match runs.last_mut() {
                    Some((ys, piece, of))
                        if *of == at
                            && (*piece == 0 || was[y] == 0 || *piece == was[y])
                            && y - ys[ys.len() - 1] <= BAND_GAP + 1 =>
                    {
                        ys.push(y);
                        *piece = was[y].max(*piece);
                    }
                    _ => runs.push((vec![y], was[y], at)),
                }
            }
            for (ys, piece, (scroll, width)) in runs {
                let (top, bottom) = (ys[0], ys[ys.len() - 1] + 1);
                // Lines that moved alike further on, drawn on or not, are
                // part of it: a shake moves the whole plane. (Not another
                // piece: the rows of a table come to rest together.)
                let alike = |y: &usize| {
                    let line = &lines[*y];
                    line.slides && line.at == Some((scroll, width)) && [0, piece].contains(&was[*y])
                };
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
                let line = lines[*ys.iter().find(|&&y| was[y] == piece).unwrap()];
                let number = n as u8 + 1;
                for (left, right) in pieces(tiles, &shown) {
                    if n == SLIDES {
                        break;
                    }
                    if right - left > PIECE_WIDTH {
                        continue;
                    }
                    self.slides.bands[n] = Band {
                        plane: plane as u8,
                        top: top as u16,
                        bottom: bottom as u16,
                        left: left as i16,
                        right: right as i16,
                        scroll,
                        middle: (left + right) as i16,
                        from: 0,
                        begun: line.begun,
                        settled: line.settled,
                    };
                    self.stands[n] = 0;
                    n += 1;
                }
                if n as u8 >= number {
                    for &y in &ys {
                        lines[y] = Followed { band: number, at: lines[y].at, ..line };
                    }
                }
            }
        }
    }
}

/// The pieces of `lines`, which have one scroll, that have something on
/// screen, as columns `left..right` in game pixels, past the screen's sides
/// too. They are found on the surface, so they are the same wherever it is
/// scrolled to; one seen at both sides of the screen is there twice.
fn pieces(tiles: &[u8], lines: &[Line]) -> Vec<(i32, i32)> {
    let (scroll, round) = (lines[0].scroll, lines[0].width);
    let drawn: Vec<bool> = (0..round).map(|u| lines.iter().any(|l| l.high(tiles, u + scroll) == Some(true))).collect();
    // The blanks between drawn columns: the first column, and how many.
    let inked: Vec<i32> = (0..round).filter(|&u| drawn[u as usize]).collect();
    let next = inked.iter().skip(1).copied().chain(inked.first().map(|u| u + round));
    let blanks: Vec<(i32, i32)> = inked.iter().zip(next).map(|(&u, n)| (u + 1, n - u - 1)).collect();
    let mut cuts: Vec<(i32, i32)> = blanks.iter().copied().filter(|b| b.1 > PIECE_GAP).collect();
    if cuts.is_empty() {
        // A line nearly as long as the surface: from its widest blank round to
        // it again. With several as wide it is a pattern.
        let widest = blanks.iter().map(|b| b.1).max().unwrap_or(0);
        cuts.extend(blanks.iter().filter(|b| b.1 == widest && widest >= SEAM));
        if cuts.len() != 1 {
            return Vec::new();
        }
    }
    let mut pieces = Vec::new();
    for (k, &(end, blank)) in cuts.iter().enumerate() {
        let from = end + blank;
        let to = cuts.get(k + 1).map_or(cuts[0].0 + round, |c| c.0);
        for at in [-2, -1, 0, 1].map(|n| scroll + n * round) {
            let (left, right) = (from + at, to + at);
            if (left.max(0)..right.min(WIDTH as i32)).any(|x| drawn[(x - scroll).rem_euclid(round) as usize]) {
                pieces.push((left, right));
            }
        }
    }
    pieces.sort_unstable();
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
            let slides = self.tracker.slides(self.frame, &self.tiles, &self.palette, view);
            let view = view.with_slides(slides);
            let l = layers_2d(&self.tiles, &self.palette, &view, true);
            let y = row * 8 + 4;
            let cols: Vec<usize> = (0..l.ext_w)
                .filter(|&x| l.hud[(y * l.ext_w + x) * 4..][..4] == [colour[0], colour[1], colour[2], 255])
                .collect();
            // In the screen's columns: 0 at the 4:3 left edge.
            let at = |x: usize| x as i32 - view.pad.round() as i32;
            Some((at(*cols.first()?), at(cols[cols.len() - 1]) + 1))
        }

        /// The pieces of the frame last drawn.
        fn slides(&self) -> Slides {
            self.tracker.slides.slides
        }

        fn next(&mut self, view: &View, row: usize, colour: [u8; 3]) -> Option<(i32, i32)> {
            self.frame += 1;
            self.draw(view, row, colour)
        }
    }

    fn views() -> [View; 3] {
        [16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0].map(|a| View::new(384, a, Hud::Edges))
    }

    /// A line crosses a flat page's sides as it does a scene's, and those of a
    /// page of another game not at all.
    #[test]
    fn a_line_slides_past_a_flat_page_s_sides() {
        let wide = View::new(384, 21.0 / 9.0, Hud::Edges);
        let pad = wide.pad.round() as i32;
        for (entries, past) in [(&[romset::HUD_FLAT_SIDES][..], true), (&[][..], false)] {
            let view = wide.with_hud_windows(&[], entries);
            let mut s = Scene::new();
            s.text(0, 20, 10, 1);
            let mut least = 0;
            for x in (-100..WIDTH as i32).rev().step_by(4) {
                s.scroll(20..21, x);
                s.frame += 1;
                let slides = s.tracker.slides(s.frame, &s.tiles, &s.palette, &view);
                let l = layers_2d(&s.tiles, &s.palette, &view.with_slides(slides), false);
                let row = &l.hud[(20 * 8 + 4) * l.ext_w * 4..][..l.ext_w * 4];
                let first = row.as_chunks::<4>().0.iter().position(|p| p[3] != 0);
                least = first.map_or(least, |f| least.min(f as i32 - pad));
            }
            assert_eq!(least < -pad / 2, past, "{least} of {pad}");
        }
    }

    /// Over a page drawn in tiles a line slides in front, and the page is whole
    /// where the line is on the game's own screen.
    #[test]
    fn a_line_slides_over_a_flat_page_and_leaves_it_whole() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::HUD_FLAT_SIDES]);
        let pad = view.pad.round() as usize;
        let mut s = Scene::new();
        put(&mut s.tiles, VSCROLL + 4, 0);
        s.text(0, 20, 10, 1);
        // Plane B, whole row: the page's picture.
        for c in 0..64 {
            put(&mut s.tiles, 2 * 0x2000 + (20 * 64 + c) * 2, 0x8000 | 2);
        }
        let mut seen = 0;
        for x in (-60..WIDTH as i32).rev().step_by(4) {
            s.scroll(20..21, x);
            s.frame += 1;
            let slides = s.tracker.slides(s.frame, &s.tiles, &s.palette, &view);
            let l = layers_2d(&s.tiles, &s.palette, &view.with_slides(slides), false);
            let row = &l.hud[(20 * 8 + 4) * l.ext_w * 4..][..l.ext_w * 4].as_chunks::<4>().0;
            assert!(row[pad..pad + WIDTH].iter().all(|p| p[3] != 0), "a hole with the line at {x}");
            if !slides.is_empty() && (0..WIDTH as i32 - 80).contains(&x) {
                let red = row.iter().filter(|p| p[0] > p[1]).count();
                assert_eq!(red, 80, "the line at {x}");
                seen += 1;
            }
        }
        assert!(seen > 50, "{seen}");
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
                    // Ended by the wide picture's sides only, never by the
                    // screen's.
                    if x < WIDTH as i32 && x + width > 0 {
                        assert!(r - l == width || l == -pad || r >= WIDTH as i32 + pad, "{l}..{r} at {x}, {pad}");
                    }
                    if let Some((was_l, was_r)) = last {
                        // Never back, never more than the ramp's step.
                        let most = (v as f32 * (1.0 + view.pad / RAMP)).ceil() as i32 + 1;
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
                assert!(s.slides().is_empty());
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
                let path = (0..=from / 8)
                    .map(|i| (from - 8 * i).max(0))
                    .chain([-6, -9, -6, -3])
                    .chain([0; HOLD as usize + SETTLE as usize + 2]);
                let mut last = None;
                let mut end = None;
                for h in path {
                    s.scroll(20..21, h);
                    let now = s.next(&view, 20, RED);
                    if let (Some((l, r)), Some((was_l, _))) = (now, last) {
                        let most = (8.0 * (1.0 + view.pad / RAMP)).ceil() as i32 + 1;
                        let step: i32 = was_l - l;
                        // (The last part is cut at the screen's side coming in.)
                        assert!(r - l < 160 || step.abs() <= most, "{step} at {h} col {col}");
                    }
                    last = now;
                    end = now;
                }
                assert_eq!(end.unwrap(), rest, "col {col}");
                assert!(s.slides().is_empty(), "released at rest");
            }
        }
    }

    /// Slide in and stop with any scroll, near a boundary of the thirds too,
    /// stand, and go on: always placed as a line drawn there once it stands,
    /// and on the way never further in a frame than the slide and the settling
    /// make it.
    #[test]
    fn a_line_that_stops_anywhere_ends_where_it_would_stand() {
        for view in views() {
            for stop in [400, 330, 290, 262, 200, 122, 110, 90, 20, 8] {
                let mut s = Scene::new();
                s.text(0, 20, 12, 1);
                let mut fresh = Scene::new();
                fresh.text(0, 20, 12, 1);
                fresh.scroll(20..21, stop);
                let standing = fresh.draw(&view, 20, RED).unwrap();
                let most = (8.0 * (1.0 + view.pad / RAMP + 2.0 * view.pad / BEGIN as f32) + view.pad / SETTLE as f32)
                    .ceil() as i32
                    + 1;
                let mut last: Option<(i32, i32)> = None;
                let mut go = |s: &mut Scene, h: i32| {
                    s.scroll(20..21, h);
                    let now = s.next(&view, 20, RED).unwrap();
                    if let Some(was) = last.filter(|w| w.1 - w.0 == 96 && now.1 - now.0 == 96) {
                        assert!((was.0 - now.0).abs() <= most, "{was:?} {now:?} at {h}, stop {stop}");
                    }
                    last = Some(now);
                    now
                };
                (0..).map(|i| 488 - 8 * i).take_while(|&h| h > stop).for_each(|h| {
                    go(&mut s, h);
                });
                let mut now = (0, 0);
                for _ in 0..HOLD + SETTLE as u64 + 1 {
                    now = go(&mut s, stop);
                }
                assert_eq!(now, standing, "stop {stop}");
                assert!(s.slides().is_empty());
                // And out to the left.
                (0..).map(|i| stop - 8 * i).take_while(|&h| h > -80).for_each(|h| {
                    go(&mut s, h);
                });
            }
        }
    }

    /// The wide picture's columns (0 at the 4:3 left edge) of `row`'s HUD in
    /// a colour.
    fn columns(s: &mut Scene, view: &View, row: usize, colour: [u8; 3]) -> Vec<i32> {
        let slides = s.tracker.slides(s.frame, &s.tiles, &s.palette, view);
        let l = layers_2d(&s.tiles, &s.palette, &view.with_slides(slides), true);
        (0..l.ext_w)
            .filter(|&x| l.hud[((row * 8 + 4) * l.ext_w + x) * 4..][..4] == [colour[0], colour[1], colour[2], 255])
            .map(|x| x as i32 - view.pad.round() as i32)
            .collect()
    }

    /// On a 512-pixel surface the piece's copy, one surface further round, is
    /// past a side of the screen as the piece leaves it: neither is drawn
    /// there, only what the screen shows.
    #[test]
    fn no_copy_shows_beside_a_piece_on_a_512_pixel_surface() {
        for view in views() {
            let mut s = Scene::new();
            put(&mut s.tiles, VSCROLL, 0x2000);
            s.text(0, 20, 30, 1);
            for x in (0..64).map(|i| 500 - 8 * i) {
                s.scroll(20..21, x & 511);
                s.frame += 1;
                let on_screen = (0..WIDTH as i32).filter(|c| (c - x).rem_euclid(512) < 240).count();
                assert_eq!(columns(&mut s, &view, 20, RED).len(), on_screen, "at {x}");
            }
        }
    }

    /// What the plane holds past a side and is no part of the piece (kept off
    /// screen) stays unseen.
    #[test]
    fn only_the_piece_shows_past_the_sides() {
        for view in views() {
            let mut s = Scene::new();
            s.text(0, 20, 30, 1);
            // Another block, 10 cells behind it.
            s.text(40, 20, 4, 2);
            for x in (0..60_i32).map(|i| 470 - 8 * i) {
                s.scroll(20..21, x);
                s.frame += 1;
                assert!(columns(&mut s, &view, 20, RED).len() <= 240, "at {x}");
                // While its own place is off the screen.
                if (WIDTH as i32..992).contains(&(x + 320).rem_euclid(1024)) {
                    assert_eq!(columns(&mut s, &view, 20, GREEN), [] as [i32; 0], "at {x}");
                }
            }
        }
    }

    /// Past the sides too, a tile's replacement is drawn: by the software
    /// compose, and in the map a GPU draws from.
    #[test]
    fn a_tile_replaced_past_a_side() {
        struct Green;
        impl crate::enhance::Enhance for Green {
            fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
                None
            }
            fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
            fn tile(&mut self, _: &TileInfo) -> Option<Arc<Rgba>> {
                Some(Arc::new(Rgba { width: 8, height: 8, data: [0, 255, 0, 255].repeat(64) }))
            }
        }
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        s.text(0, 20, 63, 1);
        for x in [-60, -68] {
            s.scroll(20..21, x);
            s.next(&view, 20, RED);
        }
        let past: Vec<i32> = columns(&mut s, &view, 20, RED);
        assert!(past.len() > WIDTH - 60, "{}", past.len());
        let view = view.with_slides(s.slides());
        let black = vec![0; view.width * view.height * 3];
        let covered = vec![true; view.width * view.height];
        let out = compose_enhanced(&s.tiles, &s.palette, Some((&black, &covered)), &view, &mut Green);
        let plain = compose(&s.tiles, &s.palette, Some((&black, &covered)), &view);
        let row = |px: &[u8], colour: [u8; 3]| -> Vec<usize> {
            let row = &px[164 * view.width * 3..][..view.width * 3];
            (0..view.width).filter(|&x| row[x * 3..][..3] == colour).collect()
        };
        assert!(row(&plain, RED).len() >= past.len());
        assert_eq!(row(&out, GREEN), row(&plain, RED));
        // The map: each of those columns has a hit of its own, replaced.
        let l = layers_2d_replaced(&s.tiles, &s.palette, &view, true, &mut |_| Some(3), None);
        let map = l.tiles.unwrap();
        let cells = (0..l.ext_w).filter_map(|x| {
            let src = map.hud_src[164 * l.ext_w + x] as usize;
            (src != u32::MAX as usize).then(|| (map.hits[src * 2 + 1] >> 12) & 0xfff)
        });
        assert_eq!(cells.clone().count(), past.len());
        assert!(cells.clone().all(|c| c == 3));
    }

    /// A line the window mask cuts between two maps is not one surface.
    #[test]
    fn a_line_cut_by_the_window_mask_does_not_slide() {
        let mut s = Scene::new();
        put(&mut s.tiles, VSCROLL, 0);
        put(&mut s.tiles, VSCROLL + 2, 0);
        for (words, whole) in [([0, 0, 0, 0], true), ([0xffff; 4], true), ([0, 0, 0, 3], true)].into_iter().chain([
            ([0, 1, 0, 0], false),
            ([0, 0, 0, 4], false),
            ([0xffff, 0xffff, 0xffff, 0xfffb], false),
        ]) {
            (0..4).for_each(|n| put(&mut s.tiles, MASK[0] + 160 * 8 + n * 2, words[n]));
            let map = |x: usize| map_for(&s.tiles, 0, x, 160).0;
            assert_eq!((0..WIDTH).all(|x| map(x) == map(0)), whole);
            assert_eq!(line_scroll(&s.tiles, 0, 160).is_some(), whole, "{words:x?}");
        }
    }

    /// A line nearly as long as its 512-pixel surface comes round again right
    /// behind itself (`stcc`'s help): it slides all the same.
    #[test]
    fn a_line_nearly_as_long_as_the_surface_slides() {
        for view in views() {
            for len in [50, 55, 56, 58, 60] {
                let mut s = Scene::new();
                // Both planes' maps one surface each, split top and bottom.
                put(&mut s.tiles, VSCROLL, 0x2000);
                s.text(0, 20, len, 1);
                // A mark in it to follow.
                s.text(20, 20, 1, 2);
                let mut last: Option<(i32, i32)> = None;
                for i in 0..400 {
                    s.scroll(20..21, 512 - 4 * i);
                    let now = s.next(&view, 20, GREEN);
                    if let (Some(was), Some(now)) = (last, now) {
                        let whole = was.1 - was.0 == 8 && now.1 - now.0 == 8 && i > 1;
                        let most = (4.0 * (1.0 + view.pad / RAMP + 2.0 * view.pad / BEGIN as f32)).ceil() as i32 + 1;
                        // (To the left; or round, from one side to the other.)
                        let step = was.0 - now.0;
                        let round = step < -(WIDTH as i32) / 2;
                        assert!(!whole || round || (0..=most).contains(&step), "{was:?} {now:?}, {len} cells, {i}");
                    }
                    last = now;
                }
            }
        }
    }

    /// A word's end is cleared as it slides (`dynabb97` clears the word before
    /// it, just past the side): it goes on without a jump.
    #[test]
    fn a_line_redrawn_on_the_way_does_not_jump() {
        for view in views() {
            for left in [350, 250, 120] {
                let mut s = Scene::new();
                s.text(0, 20, 20, 1);
                s.text(24, 20, 8, 2);
                let mut last: Option<(i32, i32)> = None;
                for h in (0..70).map(|i| 520 - 8 * i) {
                    if h <= left {
                        s.text(24, 20, 8, 0);
                    }
                    s.scroll(20..21, h);
                    let now = s.next(&view, 20, RED);
                    if let (Some(was), Some(now)) = (last, now) {
                        let most = 8.0 + (12.0 + REDRAWN as f32 / 2.0) * view.pad / RAMP;
                        let step = was.0 - now.0;
                        let whole = was.1 - was.0 == now.1 - now.0;
                        assert!(!whole || step.abs() <= most.ceil() as i32 + 1, "{step} at {h}, cleared at {left}");
                    }
                    last = now;
                }
            }
        }
    }

    /// A second piece comes in on a line where one slides already
    /// (`skytargt`'s names and scores): each goes by its own place.
    #[test]
    fn a_piece_coming_in_behind_another_goes_by_its_own_place() {
        for view in views() {
            let mut both = Scene::new();
            both.text(0, 20, 14, 1);
            both.text(24, 20, 30, 2);
            let mut alone = Scene::new();
            alone.text(24, 20, 30, 2);
            let mut seen = 0;
            for h in (0..40).map(|i| 520 - 32 * i) {
                both.scroll(20..21, h);
                alone.scroll(20..21, h);
                let (a, b) = (both.next(&view, 20, GREEN), alone.next(&view, 20, GREEN));
                assert_eq!(a, b, "at {h}");
                seen += a.is_some() as u32;
            }
            assert!(seen > 20);
        }
    }

    /// A letter's top is on a line of its own, which comes on screen later than
    /// the rest: it goes with the letter.
    #[test]
    fn what_comes_on_screen_later_joins_the_piece() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        s.text(0, 20, 30, 1);
        s.text(12, 19, 2, 2);
        for h in (0..150).map(|i| 500 - 4 * i) {
            s.scroll(19..21, h);
            let line = s.next(&view, 20, RED);
            let top = s.draw(&view, 19, GREEN);
            assert!(s.slides().bands().count() <= 1, "at {h}");
            if let (Some(line), Some(top)) = (line, top) {
                if (0..380).contains(&h) {
                    assert_eq!(top.0 - line.0, 96, "at {h}");
                }
            }
        }
    }

    /// The rows of a table stand where the table does, in the middle here, and
    /// go out from there, each to its side.
    #[test]
    fn rows_of_a_table_start_from_where_it_stood() {
        for view in views() {
            let mut s = Scene::new();
            let rows = [10usize, 13, 16, 19, 22, 25];
            for &row in &rows {
                s.text(6, row, 8, 1);
                s.text(24, row, 26, 2);
            }
            let stood = s.draw(&view, 10, RED).unwrap();
            assert_eq!(stood.0, 48, "in the middle");
            let mut last = stood;
            for i in 1..40i32 {
                for (k, &row) in rows.iter().enumerate() {
                    s.scroll(row..row + 1, if k % 2 == 0 { -16 * i } else { 16 * i });
                }
                let Some(now) = s.next(&view, 10, RED) else { break };
                let most = (16.0 * (1.0 + view.pad / RAMP + view.pad / BEGIN as f32)).ceil() as i32 + 1;
                assert!(now.1 - now.0 < 64 || (0..=most).contains(&(last.0 - now.0)), "{last:?} {now:?} frame {i}");
                last = now;
            }
        }
    }

    /// Some games move a line every other frame only.
    #[test]
    fn a_line_that_moves_every_other_frame_slides() {
        for view in views() {
            let mut s = Scene::new();
            s.text(0, 20, 12, 1);
            let (mut last, mut seen) = (None::<(i32, i32)>, 0);
            for h in (0..150).map(|i| 520 - 8 * (i / 2)) {
                s.scroll(20..21, h);
                let now = s.next(&view, 20, RED);
                if let (Some(was), Some(now)) = (last, now) {
                    let most = (8.0 * (1.0 + view.pad / RAMP)).ceil() as i32 + 1;
                    assert!((0..=most).contains(&(was.0 - now.0)), "{was:?} {now:?} at {h}");
                    seen += 1;
                }
                last = now;
            }
            assert!(seen > 100 && !s.slides().is_empty());
        }
    }

    /// Rows that slide in from both sides and land together, as a ranking's:
    /// one tall block then, but still pieces, which settle without a jump.
    #[test]
    fn rows_that_land_together_settle_as_they_were() {
        for view in views() {
            let mut s = Scene::new();
            let rows = [10usize, 13, 16, 19, 22, 25];
            rows.iter().for_each(|&row| s.text(4, row, 14, 1));
            let mut last: [Option<(i32, i32)>; 6] = [None; 6];
            for i in 0..90i32 {
                for (k, &row) in rows.iter().enumerate() {
                    let from = (480 - 16 * i).max(0);
                    s.scroll(row..row + 1, if k % 2 == 0 { from } else { -from });
                }
                for (k, &row) in rows.iter().enumerate() {
                    let now = if k == 0 { s.next(&view, row, RED) } else { s.draw(&view, row, RED) };
                    if let (Some(was), Some(now)) = (last[k], now) {
                        if was.1 - was.0 == 112 && now.1 - now.0 == 112 {
                            let most = (16.0 * (1.0 + view.pad / RAMP) + view.pad / 10.0).ceil() as i32 + 1;
                            assert!((was.0 - now.0).abs() <= most, "{was:?} {now:?} row {row} frame {i}");
                        }
                    }
                    last[k] = now;
                }
            }
            assert!(s.slides().is_empty());
            let mut fresh = Scene::new();
            rows.iter().for_each(|&row| fresh.text(4, row, 14, 1));
            assert!(rows.iter().zip(last).all(|(&row, l)| fresh.draw(&view, row, RED) == l));
        }
    }

    /// A line whose scroll once moved, empty then, is no slide when text comes
    /// on it later.
    #[test]
    fn text_put_on_a_line_that_has_stopped_stands() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        for h in (0..20).map(|i| 400 - 8 * i).chain([248; 4]) {
            s.scroll(20..21, h);
            s.next(&view, 20, RED);
        }
        s.text(0, 20, 12, 1);
        let now = s.next(&view, 20, RED);
        assert!(s.slides().is_empty());
        let mut fresh = Scene::new();
        fresh.text(0, 20, 12, 1);
        fresh.scroll(20..21, 248);
        assert_eq!(now, fresh.draw(&view, 20, RED));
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
        s.scroll(20..21, 280);
        s.next(&view, 20, RED);
        assert!(!s.slides().is_empty());
        // An earlier frame, or one long after: a state load.
        for frame in [50, 500] {
            s.frame = frame;
            s.draw(&view, 20, RED);
            assert!(s.slides().is_empty());
            s.scroll(20..21, 260);
            s.next(&view, 20, RED);
            assert!(!s.slides().is_empty());
            s.scroll(20..21, 280);
        }
        // A scroll that jumps is another page, not a slide.
        s.scroll(20..21, 100);
        s.next(&view, 20, RED);
        assert!(s.slides().is_empty());
    }

    #[test]
    fn a_number_that_grows_or_blinks_slides_nothing() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut s = Scene::new();
        let mut alone = |len: usize| {
            s.text(18, 20, len, 1);
            let now = s.next(&view, 20, RED);
            assert!(s.slides().is_empty());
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
            assert!(s.slides().is_empty());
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
            assert!(s.slides().is_empty(), "{h}");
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
                assert!(s.slides().is_empty(), "{i}");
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
