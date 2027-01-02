//! A wide view's HUD at the edges, for both boards: the screen's 2D HUD
//! (what is drawn in front of the 3D picture, in 8x8 cells) split into
//! elements (words joined into lines, tables kept whole, a gauge and its
//! label together), each placed by the third of the screen it is in: the
//! left third's to the new left edge, the right's to the right, the
//! middle's in the middle. 3D parts of the HUD (a needle, a map drawn in
//! polygons) go with the element they lie on ([`Boxes`]).
//!
//! An enhancement, not the boards': the rules are written in
//! `docs/play.md` ("With the HUD at the edges"). Model 2 finds its HUD in
//! its tile chip's high-priority cells (`model2::video`), Model 3 in its
//! 2D layers in front of the 3D picture (`model3::tiles`); both screens are
//! 496 by 384, and both go through [`elements`].

/// Both boards' screen, in points: 496 across, 384 down.
pub const WIDTH: usize = 496;
pub const HEIGHT: usize = 384;

/// The HUD's elements ([`elements`]): each one's cells (`y * CELLS_X + x`)
/// and its shift, in points, in a layer `2 * pad` wider than the screen
/// (`pad` for one that stays in the middle).
pub type Elements = Vec<(Vec<usize>, usize)>;

/// What a game's data and the view say about finding the elements.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rules {
    /// Points added on each side of the screen.
    pub pad: f32,
    /// Cells join an element only one apart up or down, not two
    /// (`romset::HUD_FINE_ROWS`): a frame drawn in pieces a few points
    /// apart moves as separate elements.
    pub fine_rows: bool,
    /// A line no element crosses, as (column, rows above `y` it holds
    /// for), in points; (0, 0) none (`romset::hud_split`).
    pub split: (usize, usize),
}

/// The shift of each 8x8 cell of the screen in the wider layer: its
/// element's ([`elements`]), else `centre` (the shift of what stays in the
/// middle).
pub fn cell_shifts(elements: &Elements, centre: usize) -> Vec<usize> {
    let mut shift = vec![centre; CELLS_X * CELLS_Y];
    for (members, s) in elements {
        members.iter().for_each(|&c| shift[c] = *s);
    }
    shift
}

/// A box (x0, y0, x1, y1) in points of the screen.
pub type Box2 = (f32, f32, f32, f32);

/// The elements' boxes and how far each moves from where it stands in a
/// view centred on the screen (`shift - pad`): what 3D parts of the HUD
/// (a needle on its dial) go by.
#[derive(Clone, Debug, Default)]
pub struct Boxes(pub Vec<(Box2, f32)>);

impl Boxes {
    /// The boxes of `elements`, found for a view `pad` points wider on
    /// each side.
    pub fn of(elements: &Elements, pad: f32) -> Boxes {
        Boxes(
            elements
                .iter()
                .map(|(members, s)| {
                    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
                    for c in members {
                        let (cx, cy) = (c % CELLS_X, c / CELLS_X);
                        (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx + 1), y1.max(cy + 1));
                    }
                    // The layer puts screen x at x + s, which is x + pad
                    // for what stays.
                    ((x0 as f32 * 8.0, y0 as f32 * 8.0, x1 as f32 * 8.0, y1 as f32 * 8.0), *s as f32 - pad)
                })
                .collect(),
        )
    }

    /// The shift for a point (`x`, `y`): that of the smallest element
    /// containing it, else none.
    pub fn shift_at(&self, x: f32, y: f32) -> f32 {
        let area = |b: &Box2| (b.2 - b.0) * (b.3 - b.1);
        self.0
            .iter()
            .filter(|(b, _)| x >= b.0 && x < b.2 && y >= b.1 && y < b.3)
            .min_by(|a, b| area(&a.0).total_cmp(&area(&b.0)))
            .map_or(0.0, |&(_, dx)| dx)
    }

    /// The shift for a HUD part with box `b`: that of the element its
    /// centre is in, else that of the elements whose centres it covers (a
    /// bar longer than its label) when they agree, else none.
    pub fn shift_under(&self, b: Box2) -> f32 {
        self.under(b).unwrap_or(0.0)
    }

    /// [`Boxes::shift_under`], None where it finds no element.
    pub fn under(&self, b: Box2) -> Option<f32> {
        let (x, y) = centre(b);
        if self.0.iter().any(|(e, _)| within(*e, (x, y))) {
            return Some(self.shift_at(x, y));
        }
        self.shift_where(|e| within(b, centre(e)))
    }

    /// The shift of the elements whose box `is` picks: None when there are
    /// none, or they move apart.
    pub fn shift_where(&self, is: impl Fn(Box2) -> bool) -> Option<f32> {
        let mut picked = self.0.iter().filter(|(e, _)| is(*e)).map(|&(_, dx)| dx);
        let first = picked.next()?;
        picked.all(|dx| dx == first).then_some(first)
    }
}

/// Make the elements that lie in a gauge's box (`gauges`, on the screen)
/// go with the gauge, by the third its middle is in, as they would with
/// a view `pad` points wider on each side. A Model 3 racer draws a dial
/// in 3D, in a window of its own over the scene, and its marks in 2D:
/// with nothing in 2D between them, a mark by a third's edge (`scud`'s
/// tacho's `0`) is an element of its own and would part from its dial.
/// (Model 2's dials are 2D, whole elements: it has no use for this.)
pub fn with_gauges(elements: &mut Elements, gauges: &[Box2], pad: f32) {
    if gauges.is_empty() {
        return;
    }
    // (An element's box is whole cells: up to a cell past its points.)
    let cell = 8.0;
    let area = |b: &&Box2| (b.2 - b.0) * (b.3 - b.1);
    let boxes = Boxes::of(elements, pad);
    for ((_, shift), (b, _)) in elements.iter_mut().zip(boxes.0) {
        let in_gauge = |g: &&Box2| b.0 >= g.0 - cell && b.1 >= g.1 - cell && b.2 <= g.2 + cell && b.3 <= g.3 + cell;
        if let Some(g) = gauges.iter().filter(in_gauge).min_by(|a, b| area(a).total_cmp(&area(b))) {
            *shift = third_offset(pad, centre(*g).0);
        }
    }
}

/// The middle of a box.
pub fn centre(b: Box2) -> (f32, f32) {
    ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)
}

/// Whether a point is in a box (its right and bottom edges out).
pub fn within(b: Box2, (x, y): (f32, f32)) -> bool {
    x >= b.0 && x < b.2 && y >= b.1 && y < b.3
}

/// The cells of the screen across (one more than its 62 columns of 8: a
/// split's column is clamped to the grid) and down.
pub const CELLS_X: usize = WIDTH / 8 + 1;
pub const CELLS_Y: usize = HEIGHT / 8;

/// The 2D HUD split into elements: groups of touching 8x8 cells (allowing
/// a one-cell gap so words stay together), each as its cells and its
/// horizontal shift in the extended layer: an element stays left, moves
/// right by `2 * pad`, or moves by `pad`, by which third of the screen its
/// centre is in ([`third_offset`]). `hud` is the screen's HUD plane, a
/// colour where it has a point, `WIDTH` by `HEIGHT`.
pub fn elements(hud: &[Option<[u8; 3]>], rules: &Rules) -> Elements {
    debug_assert_eq!(hud.len(), WIDTH * HEIGHT);
    let ink = Ink::of(hud);
    let used: Vec<bool> = ink.masks.iter().map(|&m| m != 0).collect();
    let reach_y = if rules.fine_rows { 1 } else { 2 };
    // (Clamped to the grid: a split outside the screen must not index past `used`.)
    let split_cell = ((rules.split.0 / 8) as i32).min(CELLS_X as i32 - 1);
    let split_rows = ((rules.split.1 / 8) as i32).min(CELLS_Y as i32);
    // The split holds in the rows where its column is clear: text that runs
    // across it (a title, "RESULTS", a message under the gauge) is one piece,
    // but only in its own rows; the rest of the split stays, so POSITION does
    // not drop back to the gauge's third while such text is up.
    // A gauge's text that grows (a flashing speed) can reach the column: the
    // split then moves to the nearest column within SPLIT_REACH cells that is
    // clear, so POSITION still parts from it.
    let clear =
        |c: i32| c > 0 && (c as usize) < CELLS_X && (0..split_rows as usize).all(|cy| !used[cy * CELLS_X + c as usize]);
    let split_cell = if split_cell > 0 {
        (0..=SPLIT_REACH).flat_map(|d| [split_cell + d, split_cell - d]).find(|&c| clear(c)).unwrap_or(split_cell)
    } else {
        split_cell
    };
    let crossing: Vec<bool> = (0..CELLS_Y)
        .map(|cy| split_cell > 0 && cy < split_rows as usize && used[cy * CELLS_X + split_cell as usize])
        .collect();
    let cut = |cy: i32, ny: i32, cx: i32, nx: i32| {
        split_cell > 0
            && (cx < split_cell) != (nx < split_cell)
            && cy.max(ny) < split_rows
            && !crossing[cy as usize]
            && !crossing[ny as usize]
    };
    let mut label = vec![usize::MAX; CELLS_X * CELLS_Y];
    let mut pieces: Vec<Vec<usize>> = Vec::new();
    for start in 0..used.len() {
        if !used[start] || label[start] != usize::MAX {
            continue;
        }
        let (mut stack, mut members) = (vec![start], Vec::new());
        label[start] = start;
        while let Some(c) = stack.pop() {
            members.push(c);
            let (cx, cy) = ((c % CELLS_X) as i32, (c / CELLS_X) as i32);
            for dy in -reach_y..=reach_y {
                for dx in -2..=2i32 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= CELLS_X as i32 || ny >= CELLS_Y as i32 {
                        continue;
                    }
                    let n = ny as usize * CELLS_X + nx as usize;
                    if cut(cy, ny, cx, nx) {
                        continue;
                    }
                    if used[n] && label[n] == usize::MAX {
                        label[n] = start;
                        stack.push(n);
                    }
                }
            }
        }
        pieces.push(members);
    }
    let across_split = |cy: i32, ax: i32, bx: i32| {
        split_cell > 0 && cy < split_rows && !crossing[cy as usize] && (ax < split_cell) != (bx < split_cell)
    };
    let (pieces, columns) = join_by_style(&ink, pieces, reach_y == 2, &across_split);
    join_text_lines(&ink, pieces, &columns, split_cell, split_rows, &crossing)
        .into_iter()
        .map(|(members, (lo, hi))| {
            let mid = (lo + hi + 1) * 4; // centre in game pixels
            let offset = third_offset(rules.pad, mid as f32);
            (members, offset)
        })
        .collect()
}

/// How far, in cells, a game's HUD split column may move in a frame to find a
/// clear column ([`elements`]).
const SPLIT_REACH: i32 = 3;

/// The most blank cells between two words of one line of text for them to
/// move together (`join_text_lines`). A game slides a line like
/// "CREDIT      0" across the screen with spaces between its words;
/// 3 covers the runs seen (2 or 3) and stays under the 4 cells between a
/// scoreboard digit and a team badge (`dynabb97`), which are two pieces.
pub const WORD_GAP: i32 = 3;

/// The most blank cells between a tall piece and a word beside it for them
/// to move together (`join_text_lines`): Top Skater's "CREDIT 0" under
/// "INSERT COIN(S)" has 2; `dynabb97`'s team badge and score digits, 4.
const TALL_GAP: i32 = 2;

/// The tallest piece, in cell rows, that counts as text (a line, or a short
/// stack of them). Taller ones (gauges, frames, maps) keep their own third.
pub const LINE_ROWS: i32 = 3;

/// The most blank cell rows between two pieces, one above the other and
/// overlapping across, for them to count as one column of a table
/// (`join_text_lines`).
const COLUMN_GAP: i32 = 3;

/// The width, in cells, from which a piece counts as across the whole screen.
const FULL_WIDTH_CELLS: i32 = 40;

/// The most blank cells between two words in one style for them to be one
/// line ([`same_line`]): `daytona`'s "CREDIT      0/1" has 6; separate labels
/// of a race's HUD in one style (TIME, POSITION) are 7 or more apart.
const STYLE_GAP: i32 = 6;

/// [`STYLE_GAP`] for a word that a tall piece of another style is beside:
/// enough to tell that it is not that piece's.
const MATE_GAP: i32 = 12;

/// How far (pixels) the tops, and the bottoms, of two words of a line may
/// differ ("TIME IS UP" in `sgt24h`: 1).
const STYLE_EDGE: usize = 2;

/// The share of a word's lit pixels whose colour the other word must have too.
const STYLE_SHARE: f32 = 0.6;

/// How many cells of a word, from its end, are compared with the next one.
const STYLE_CELLS: i32 = 3;

/// Colours ([`Ink`] numbers) with how many pixels have each, by number.
#[derive(Clone, Default)]
struct Colours(Vec<(u32, u32)>);

impl Colours {
    fn has(&self, id: u32) -> bool {
        self.0.binary_search_by_key(&id, |c| c.0).is_ok()
    }

    fn sum(cells: &[&Colours]) -> Colours {
        let mut all: Vec<(u32, u32)> = cells.iter().flat_map(|c| c.0.iter().copied()).collect();
        all.sort_unstable_by_key(|c| c.0);
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            a.1 += if same { b.1 } else { 0 };
            same
        });
        Colours(all)
    }
}

/// A frame's HUD plane as the elements are worked out from it, cell by cell:
/// which pixels are drawn, and their colours, counted for a cell when it is
/// first asked about.
struct Ink<'a> {
    hud: &'a [Option<[u8; 3]>],
    /// Per cell, a bit per pixel drawn, row by row from bit 0.
    masks: Vec<u64>,
    /// Per cell, its colours.
    cells: Vec<std::cell::OnceCell<Colours>>,
    numbers: std::cell::RefCell<Numbers>,
}

impl<'a> Ink<'a> {
    fn of(hud: &'a [Option<[u8; 3]>]) -> Self {
        let mut masks = vec![0u64; CELLS_X * CELLS_Y];
        for (y, row) in hud.as_chunks::<WIDTH>().0.iter().enumerate() {
            for (cx, cell) in row.as_chunks::<8>().0.iter().enumerate() {
                let bits = cell.iter().enumerate().fold(0u64, |m, (x, c)| m | (c.is_some() as u64) << x);
                masks[y / 8 * CELLS_X + cx] |= bits << (y % 8 * 8);
            }
        }
        let cells = vec![std::cell::OnceCell::new(); masks.len()];
        Ink { hud, masks, cells, numbers: Default::default() }
    }

    /// The colours of a cell's pixels.
    fn cell(&self, cell: usize) -> &Colours {
        self.cells[cell].get_or_init(|| {
            if self.masks[cell] == 0 {
                return Colours::default();
            }
            let mut numbers = self.numbers.borrow_mut();
            let (x, y) = (cell % CELLS_X * 8, cell / CELLS_X * 8);
            let mut seen: Vec<u32> = Vec::new();
            for y in y..y + 8 {
                for &c in self.hud[y * WIDTH + x..][..8].iter().flatten() {
                    let id = numbers.of(c);
                    let n = &mut numbers.count[id as usize];
                    if *n == 0 {
                        seen.push(id);
                    }
                    *n += 1;
                }
            }
            seen.sort_unstable();
            Colours(seen.into_iter().map(|id| (id, std::mem::take(&mut numbers.count[id as usize]))).collect())
        })
    }

    /// Without near black: every font has it as its outline.
    fn lit(&self, colours: &Colours) -> Colours {
        let known = &self.numbers.borrow().known;
        Colours(colours.0.iter().filter(|c| lit(known[c.0 as usize])).copied().collect())
    }

    /// The colours in the cell columns `x0..=x1` and cell rows `y0..=y1`.
    fn patch(&self, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) -> Colours {
        let cells = (y0..=y1).flat_map(|y| (x0.max(0)..=x1).map(move |x| y as usize * CELLS_X + x as usize));
        Colours::sum(&cells.map(|c| self.cell(c)).collect::<Vec<_>>())
    }

    /// The lit colours of a piece.
    fn piece(&self, piece: &[usize]) -> Colours {
        self.lit(&Colours::sum(&piece.iter().map(|&c| self.cell(c)).collect::<Vec<_>>()))
    }

    /// Whether pixel row `y` has something drawn in the cell columns
    /// `x0..=x1`: in one of the colours `of`, if given.
    fn drawn(&self, y: usize, (x0, x1): (i32, i32), of: Option<&[[u8; 3]]>) -> bool {
        let cells = y / 8 * CELLS_X + x0.max(0) as usize..=y / 8 * CELLS_X + x1 as usize;
        let any = self.masks[cells].iter().any(|m| m >> (y % 8 * 8) & 0xff != 0);
        any && of.is_none_or(|of| self.hud[y * WIDTH..][pixels(x0, x1)].iter().flatten().any(|c| of.contains(c)))
    }
}

/// The colours of a frame by number, in the order they are met.
#[derive(Default)]
struct Numbers {
    known: Vec<[u8; 3]>,
    /// Per colour, a count that [`Ink::cell`] uses; 0 between calls.
    count: Vec<u32>,
    /// A hash table: a colour and its number + 1 (0: free), at the colour's
    /// hash or in the slots after it. At least twice as many slots (a power
    /// of two) as colours.
    slots: Vec<([u8; 3], u32)>,
}

impl Numbers {
    fn slot(&self, c: [u8; 3]) -> usize {
        // (The product's high bits are the ones that depend on all of `c`.)
        let hash = u32::from_le_bytes([c[0], c[1], c[2], 0]).wrapping_mul(0x9e37_79b1);
        let mut at = (hash >> (32 - self.slots.len().trailing_zeros())) as usize;
        while self.slots[at].1 != 0 && self.slots[at].0 != c {
            at = (at + 1) & (self.slots.len() - 1);
        }
        at
    }

    fn of(&mut self, c: [u8; 3]) -> u32 {
        if self.slots.len() <= 2 * self.known.len() {
            self.slots = vec![([0; 3], 0); (4 * self.known.len()).next_power_of_two().max(1024)];
            for (i, &c) in self.known.iter().enumerate() {
                let at = self.slot(c);
                self.slots[at] = (c, i as u32 + 1);
            }
        }
        let at = self.slot(c);
        if self.slots[at].1 == 0 {
            self.known.push(c);
            self.count.push(0);
            self.slots[at] = (c, self.known.len() as u32);
        }
        self.slots[at].1 - 1
    }
}

fn lit(c: [u8; 3]) -> bool {
    c.iter().any(|&v| v > 48)
}

/// The share of `a`'s pixels in a colour that `b` has.
fn colour_share(a: &Colours, b: &Colours) -> f32 {
    let all: u32 = a.0.iter().map(|c| c.1).sum();
    let shared: u32 = a.0.iter().filter(|c| b.has(c.0)).map(|c| c.1).sum();
    if all == 0 {
        0.0
    } else {
        shared as f32 / all as f32
    }
}

/// A piece's cells as rows, from the top: (cell row, first and last cell
/// column).
fn cell_rows(piece: &[usize]) -> Vec<(i32, i32, i32)> {
    let mut rows = [(i32::MAX, i32::MIN); CELLS_Y];
    for &c in piece {
        let (x, r) = ((c % CELLS_X) as i32, &mut rows[c / CELLS_X]);
        *r = (r.0.min(x), r.1.max(x));
    }
    rows.iter().enumerate().filter(|(_, r)| r.0 <= r.1).map(|(y, r)| (y as i32, r.0, r.1)).collect()
}

/// The pixel columns of the cell columns `x0..=x1`.
fn pixels(x0: i32, x1: i32) -> std::ops::Range<usize> {
    x0.max(0) as usize * 8..((x1 as usize + 1) * 8).min(WIDTH)
}

/// The top and bottom pixel row of what is drawn (in the colours `of`, if
/// given) in the cell columns `x` and cell rows `y0..=y1`, followed on past
/// those rows.
fn reach(ink: &Ink, of: Option<&[[u8; 3]]>, x: (i32, i32), band: (i32, i32)) -> Option<(usize, usize)> {
    let (mut top, mut bottom) = edges(ink, of, x, band)?;
    while top > 0 && ink.drawn(top - 1, x, of) {
        top -= 1;
    }
    while bottom + 1 < HEIGHT && ink.drawn(bottom + 1, x, of) {
        bottom += 1;
    }
    Some((top, bottom))
}

/// [`reach`] within the cell rows `y0..=y1` alone.
fn edges(ink: &Ink, of: Option<&[[u8; 3]]>, x: (i32, i32), (y0, y1): (i32, i32)) -> Option<(usize, usize)> {
    let mut rows = (y0 as usize * 8..(y1 as usize + 1) * 8).filter(|&y| ink.drawn(y, x, of));
    let top = rows.next()?;
    Some((top, rows.next_back().unwrap_or(top)))
}

/// Whether two sets of colours have `share` of their pixels in common.
fn alike(a: &Colours, b: &Colours, share: f32) -> bool {
    colour_share(a, b) >= share && colour_share(b, a) >= share
}

/// Whether piece `b`, to the right of `a`, goes on a line of text that `a`
/// begins: on the cell rows both have, at most `gap` blank cells apart, the
/// ends that face each other are in one set of colours, and what is drawn in
/// those has one top and one bottom. Then: those rows, and the first and
/// last cell column of the line.
fn same_line(
    ink: &Ink,
    a: &[(i32, i32, i32)],
    b: &[(i32, i32, i32)],
    gap: i32,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> Option<TextLine> {
    if a.last()?.0 < b.first()?.0 || b.last()?.0 < a[0].0 {
        return None;
    }
    // The rows both have that are near enough (both lists go downwards).
    let mut below = b.iter().peekable();
    let (mut band, mut near) = (None::<(i32, i32)>, 0);
    let (mut end, mut start, mut first, mut last) = (i32::MIN, i32::MAX, i32::MAX, i32::MIN);
    for r in a {
        while below.next_if(|s| s.0 < r.0).is_some() {}
        let Some(s) = below.peek().filter(|s| s.0 == r.0) else { continue };
        if r.2 < s.1 && s.1 - r.2 - 1 <= gap && !across_split(r.0, r.2, s.1) {
            band = Some((band.map_or(r.0, |b| b.0), r.0));
            near += 1;
            (end, start, first, last) = (end.max(r.2), start.min(s.1), first.min(r.1), last.max(s.2));
        }
    }
    let band = band.filter(|b| b.1 - b.0 + 1 == near)?;
    let (at_a, at_b) = ((end - STYLE_CELLS + 1, end), (start, (start + STYLE_CELLS - 1).min(CELLS_X as i32 - 1)));
    let (all_a, all_b) = (ink.patch(at_a, band), ink.patch(at_b, band));
    let (lit_a, lit_b) = (ink.lit(&all_a), ink.lit(&all_b));
    let styled = alike(&lit_a, &lit_b, STYLE_SHARE);
    // Large letters shaded from one end of the line to the other share
    // their outline.
    if !styled && !(start - end - 1 <= WORD_GAP && alike(&all_a, &all_b, OUTLINE_SHARE)) {
        return None;
    }
    let shared: Vec<u32> = lit_a.0.iter().map(|c| c.0).filter(|&c| lit_b.has(c)).collect();
    let colours: Vec<[u8; 3]> = shared.iter().map(|&c| ink.numbers.borrow().known[c as usize]).collect();
    let of = styled.then_some(&colours[..]);
    let level = |a: (i32, i32), b: (i32, i32)| {
        let (p, q) = (reach(ink, of, a, band)?, reach(ink, of, b, band)?);
        (p.0.abs_diff(q.0) <= STYLE_EDGE && p.1.abs_diff(q.1) <= STYLE_EDGE).then_some(p.1 - p.0 + 1)
    };
    // Letters that fill their cells may touch the line above or below
    // (`rchase2`'s INSERT over CREDIT): level then by the shared rows alone,
    // to the pixel. (Letters have holes; a solid bar is a gauge.)
    let solid = |at: (i32, i32)| {
        (band.0 as usize * 8..(band.1 as usize + 1) * 8)
            .all(|y| ink.hud[y * WIDTH..][pixels(at.0, at.1)].iter().all(|c| c.is_some_and(lit)))
    };
    let filled = || {
        let (a, b) = (edges(ink, of, at_a, band)?, edges(ink, of, at_b, band)?);
        (a == b && !solid(at_a) && !solid(at_b)).then_some(a.1 - a.0 + 1)
    };
    let height = level(at_a, at_b).or_else(|| level((first, end), (start, last))).or_else(filled)?;
    if !styled && height <= LARGE_TYPE {
        return None;
    }
    let (mut x0, mut x1) = (end, start);
    for y in band.0..=band.1 {
        for x in first..=last {
            if ink.cell(y as usize * CELLS_X + x as usize).0.iter().any(|c| shared.contains(&c.0)) {
                (x0, x1) = (x0.min(x), x1.max(x));
            }
        }
    }
    Some((band, (x0, x1)))
}

/// A line of text two pieces are on: its cell rows, and its first and last
/// cell column.
type TextLine = ((i32, i32), (i32, i32));

/// The pieces that go on a line one piece begins, in order, with the line.
type LinesFrom = Vec<(usize, TextLine)>;

/// The share of its colours a panel's line must have in common with the line
/// above it ([`join_by_style`]).
const STACK_SHARE: f32 = 0.8;

/// The height (pixels) from which letters are large type, and the share of
/// colours, outline and all, that two large words of one line have in common
/// ("TIME IS UP" in `sgt24h` goes from red to violet).
const LARGE_TYPE: usize = 24;
const OUTLINE_SHARE: f32 = 0.4;

/// The cell columns of an element that is centred whatever it holds.
const WHOLE: (i32, i32) = (0, CELLS_X as i32 - 1);

/// How many lines at the same heights make two columns a table, and how many
/// pieces with a common side edge one above the other.
const TABLE_LINES: usize = 3;

/// The width, in cells, from which a line or a table is centred: a third of
/// the screen.
const THIRD_CELLS: i32 = 21;

/// The heights (pixels) a table's line of text may have.
const TABLE_LINE: std::ops::RangeInclusive<usize> = 7..=40;

/// The most blank cells between the two halves of a pair ([`mirrored`]).
const PAIR_GAP: i32 = 12;

/// How many times as wide as it is high half a pair may be ([`mirrored`]).
const PAIR_LENGTH: usize = 8;

/// The box (x0, y0, x1, y1) of the pixels drawn in a piece.
fn pixel_box(ink: &Ink, piece: &[usize]) -> [usize; 4] {
    let mut b = [usize::MAX, usize::MAX, 0, 0];
    for &cell in piece {
        let m = ink.masks[cell];
        // The columns drawn, in the low byte.
        let c = [32, 16, 8].iter().fold(m, |c, s| c | c >> s) as u8;
        if m != 0 {
            let (x, y) = (cell % CELLS_X * 8, cell / CELLS_X * 8);
            let (x0, x1) = (c.trailing_zeros() as usize, 7 - c.leading_zeros() as usize);
            let (y0, y1) = (m.trailing_zeros() as usize / 8, 7 - m.leading_zeros() as usize / 8);
            b = [b[0].min(x + x0), b[1].min(y + y0), b[2].max(x + x1), b[3].max(y + y1)];
        }
    }
    b
}

/// Whether two pieces are a pair, one the other's mirror image about the
/// middle of the screen and close to it: `manxtt`'s AT and MT panels, the two
/// times of `daytona`'s results. Not long bars: life bars on both sides of a
/// clock mirror each other only while both are full.
fn mirrored(a: [usize; 4], b: [usize; 4]) -> bool {
    a[2] < b[0]
        && a[2] + 1 - a[0] <= PAIR_LENGTH * (a[3] + 1 - a[1])
        && (b[0] - a[2]) as i32 / 8 <= PAIR_GAP
        && (a[0] + b[2]).abs_diff(WIDTH - 1) <= STYLE_EDGE
        && (a[2] + b[0]).abs_diff(WIDTH - 1) <= STYLE_EDGE
        && a[1].abs_diff(b[1]) <= STYLE_EDGE
}

/// The lines of text of a column: the top and bottom of each run of pixel
/// rows in `cells` with something drawn.
fn text_lines(ink: &Ink, cells: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    let mut rows = [0u64; CELLS_Y];
    cells.for_each(|cell| rows[cell / CELLS_X] |= ink.masks[cell]);
    let drawn = |y: usize| y < HEIGHT && rows[y / 8] >> (y % 8 * 8) & 0xff != 0;
    let (mut lines, mut from) = (Vec::new(), None);
    for y in 0..=HEIGHT {
        match (drawn(y), from) {
            (true, None) => from = Some(y),
            (false, Some(top)) => {
                if TABLE_LINE.contains(&(y - top)) {
                    lines.push((top, y - 1));
                }
                from = None;
            }
            _ => {}
        }
    }
    lines
}

/// Whether no pixel drawn in the cells `a` touches one drawn in `b`, sideways,
/// up or down or at a corner.
fn apart(ink: &Ink, a: &[usize], b: &[usize]) -> bool {
    let mut other = [0u64; CELLS_X * CELLS_Y];
    b.iter().for_each(|&c| other[c] = ink.masks[c]);
    let at = |x: i32, y: i32| match (0..CELLS_X as i32).contains(&x) && (0..CELLS_Y as i32).contains(&y) {
        true => other[y as usize * CELLS_X + x as usize],
        false => 0,
    };
    // A side column's eight pixels as a byte, and those around a set.
    let column = |m: u64, x: u32| (0..8).fold(0u64, |c, y| c | (m >> (y * 8 + x) & 1) << y);
    let wide = |m: u64| m | m << 1 | m >> 1;
    a.iter().all(|&cell| {
        let (x, y, m) = ((cell % CELLS_X) as i32, (cell / CELLS_X) as i32, ink.masks[cell]);
        let (top, bottom, left, right) = (m & 0xff, m >> 56, column(m, 0), column(m, 7));
        wide(top) & (at(x, y - 1) >> 56) == 0
            && wide(bottom) & at(x, y + 1) & 0xff == 0
            && wide(left) & column(at(x - 1, y), 7) == 0
            && wide(right) & column(at(x + 1, y), 0) == 0
            && (top & 1 == 0 || at(x - 1, y - 1) >> 63 == 0)
            && (top & 0x80 == 0 || at(x + 1, y - 1) >> 56 & 1 == 0)
            && (bottom & 1 == 0 || at(x - 1, y + 1) >> 7 & 1 == 0)
            && (bottom & 0x80 == 0 || at(x + 1, y + 1) & 1 == 0)
    })
}

/// The most pieces of a frame's HUD for words to be cut from them.
const CUT_PIECES: usize = 63;

/// Cuts from a larger piece the words of a line it touches only by the reach
/// that groups cells: `daytona`'s "COIN(S)", right above the SEGA logo, is
/// part of "INSERT COIN(S)". Words whose pixels touch the rest stay in it,
/// and so does a line across most of the screen, which is centred with it.
/// Returns the pieces and, per piece, those that go on a line it begins.
fn cut_words(
    ink: &Ink,
    mut pieces: Vec<Vec<usize>>,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> (Vec<Vec<usize>>, Vec<LinesFrom>) {
    let mut rows: Vec<_> = pieces.iter().map(|p| cell_rows(p)).collect();
    let on_rows = |r: &[(i32, i32, i32)]| r.iter().fold(0u64, |m, r| m | 1 << r.0);
    let mut masks: Vec<u64> = rows.iter().map(|r| on_rows(r)).collect();
    let mut lines: Vec<LinesFrom> = vec![Vec::new(); pieces.len()];
    let cut = |piece: &[usize], (band, line): TextLine| {
        let (word, rest): (Vec<usize>, Vec<usize>) = piece.iter().partition(|&&c| {
            (band.0..=band.1).contains(&((c / CELLS_X) as i32)) && (line.0..=line.1).contains(&((c % CELLS_X) as i32))
        });
        (!word.is_empty() && !rest.is_empty() && apart(ink, &word, &rest)).then_some((word, rest))
    };
    // Per piece, the others still to be looked at as what follows it on a
    // line, in order; a cut puts the pieces it changed back.
    let all = |i: usize, n: usize| (0..n).map(|k| k != i).collect::<Vec<bool>>();
    let mut open: Vec<_> = (0..pieces.len()).map(|i| all(i, pieces.len())).collect();
    let (mut i, mut from) = (0, 0);
    while i < pieces.len() {
        let Some(k) = (from..open[i].len()).find(|&k| masks[i] & masks[k] != 0 && open[i][k]) else {
            (i, from) = (i + 1, 0);
            continue;
        };
        (open[i][k], from) = (false, k + 1);
        let Some(at) = same_line(ink, &rows[i], &rows[k], STYLE_GAP, across_split) else { continue };
        lines[i].push((k, at));
        if at.1 .1 - at.1 .0 + 1 >= FULL_WIDTH_CELLS || pieces.len() >= CUT_PIECES {
            continue;
        }
        let mut changed = Vec::new();
        for p in [i, k] {
            if let Some((word, rest)) = cut(&pieces[p], at) {
                (rows[p], pieces[p]) = (cell_rows(&rest), rest);
                changed.extend([p, pieces.len()]);
                rows.push(cell_rows(&word));
                masks[p] = on_rows(&rows[p]);
                masks.push(on_rows(&rows[rows.len() - 1]));
                lines.push(Vec::new());
                pieces.push(word);
                open.push(Default::default());
            }
        }
        if !changed.is_empty() {
            for (a, of) in lines.iter_mut().enumerate() {
                of.retain(|(b, _)| !changed.contains(&a) && !changed.contains(b));
            }
            for (p, open) in open.iter_mut().enumerate() {
                match changed.contains(&p) {
                    true => *open = all(p, pieces.len()),
                    false => {
                        open.resize(pieces.len(), true);
                        changed.iter().for_each(|&c| open[c] = true);
                    }
                }
            }
            (i, from) = (0, 0);
        }
    }
    lines.iter_mut().for_each(|l| l.sort_unstable_by_key(|l| l.0));
    (pieces, lines)
}

/// Cuts what hangs under a table from a piece of it: the cells below pixel
/// row `bottom`, where no pixel of them touches the rest, as pieces of their
/// own (`vstriker`'s logo and copyright line, two cells under its ranking).
fn cut_below(ink: &Ink, piece: &mut Vec<usize>, bottom: usize) -> Vec<Vec<usize>> {
    let (below, rest): (Vec<usize>, Vec<usize>) = piece.iter().partition(|&&c| c / CELLS_X * 8 > bottom);
    if below.is_empty() || rest.is_empty() || !apart(ink, &below, &rest) {
        return Vec::new();
    }
    *piece = rest;
    let mut left = below;
    let mut out = Vec::new();
    while let Some(start) = left.pop() {
        let (mut members, mut k) = (vec![start], 0);
        while k < members.len() {
            let (x, y) = (members[k] % CELLS_X, members[k] / CELLS_X);
            let (near, far): (Vec<usize>, Vec<usize>) =
                left.iter().partition(|&&c| (c % CELLS_X).abs_diff(x) <= 2 && (c / CELLS_X).abs_diff(y) <= 2);
            members.extend(near);
            left = far;
            k += 1;
        }
        out.push(members);
    }
    out
}

/// Puts the pieces of `k`'s group into `i`'s. (A group goes by the number of
/// a piece in it, so there is a group `g` only if `g`'s own is `g`.)
fn join_groups(group: &mut [usize], i: usize, k: usize) {
    let (from, to) = (group[k], group[i]);
    if from == to {
        return;
    }
    group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
}

/// The cell columns and rows (first, last, first, last) of a piece.
fn cell_box(rows: &[(i32, i32, i32)]) -> (i32, i32, i32, i32) {
    rows.iter()
        .fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |e, r| (e.0.min(r.1), e.1.max(r.2), e.2.min(r.0), e.3.max(r.0)))
}

/// Joins the pieces that are one line of text in one style, whatever its
/// height ([`same_line`]: "RING OUT", a clock whose 1 leaves a gap); the lines
/// of a panel in one style, one above the other (with `stacks`); a pair of
/// panels ([`mirrored`]); and the parts of a table ([`join_tables`]). With
/// each piece come the cell columns it is placed by: its own; all of the
/// screen, so that it is centred, for a table wider than a third, or a line
/// as wide whose words would otherwise part (with the labels above it);
/// and for a narrower line whose words would part, its first word's, so that a
/// label does not move as the number after it, or a line over it, changes.
fn join_by_style(
    ink: &Ink,
    pieces: Vec<Vec<usize>>,
    stacks: bool,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> (Vec<Vec<usize>>, Vec<(i32, i32)>) {
    let (mut pieces, lines) = cut_words(ink, pieces, across_split);
    let sizes: Vec<usize> = pieces.iter().map(Vec::len).collect();
    let mut group: Vec<usize> = (0..pieces.len()).collect();
    let tables = join_tables(ink, &mut pieces, &mut group);
    // (The lines found hold for the pieces no table cut since.)
    let kept = |p: usize| sizes.get(p) == Some(&pieces[p].len());
    let n = pieces.len();
    let rows: Vec<_> = pieces.iter().map(|p| cell_rows(p)).collect();
    let bounds: Vec<_> = rows.iter().map(|r| cell_box(r)).collect();
    let boxes: Vec<_> = pieces.iter().map(|p| pixel_box(ink, p)).collect();
    let union = |a: (i32, i32), b: (i32, i32)| (a.0.min(b.0), a.1.max(b.1));
    // Per piece: the line it is on, and the cell columns of the line's first
    // word (on the line's own rows).
    let (mut line, mut first) = (vec![None::<(i32, i32)>; n], vec![None::<(i32, i32)>; n]);
    // Words that only this joins: `join_text_lines` keeps small text over
    // small gaps together, and places it by the line's own centre.
    let mut parted = vec![false; n];
    let tall = |i: usize| bounds[i].3 - bounds[i].2 + 1 > LINE_ROWS;
    let mut centred = vec![false; n];
    tables.iter().for_each(|&t| centred[t] = true);
    let mut colours: Vec<Option<Colours>> = vec![None; n];
    for i in 0..n {
        let mut from_i = lines.get(i).into_iter().flatten().peekable();
        for k in (0..n).filter(|&k| k != i) {
            let known = from_i.next_if(|l| l.0 == k);
            let (a, b) = (bounds[i], bounds[k]);
            let on_a_line = match kept(i) && kept(k) {
                true => known.map(|l| l.1),
                false => same_line(ink, &rows[i], &rows[k], STYLE_GAP, across_split),
            };
            if let Some((band, at)) = on_a_line {
                let most = if tall(i) || tall(k) { TALL_GAP } else { WORD_GAP };
                let on_line = |p: usize| {
                    let r = rows[p].iter().filter(|r| (band.0..=band.1).contains(&r.0));
                    r.map(|r| (r.1, r.2)).reduce(union).unwrap()
                };
                first[i] = Some(on_line(i));
                let far = (tall(i) && tall(k)) || on_line(k).0 - on_line(i).1 - 1 > most;
                for p in [i, k] {
                    parted[p] |= far;
                    line[p] = Some(line[p].map_or(at, |l| (l.0.min(at.0), l.1.max(at.1))));
                }
                join_groups(&mut group, i, k);
            }
            let over = a.1.min(b.1) - a.0.max(b.0) + 1;
            let stacked =
                stacks && b.2 > a.3 && b.2 - a.3 - 1 <= COLUMN_GAP && 2 * over >= (a.1 - a.0 + 1).min(b.1 - b.0 + 1);
            let pair = mirrored(boxes[i], boxes[k]);
            // A label in a panel's own style, in the space inside it.
            let inside = stacks && !tall(i) && tall(k) && {
                let within = a.0 >= b.0 && a.1 <= b.1 && a.2 >= b.2 && a.3 <= b.3;
                within && b.1 - b.0 < FULL_WIDTH_CELLS
            };
            if inside && colour_share(&ink.piece(&pieces[i]), &ink.piece(&pieces[k])) >= STACK_SHARE {
                join_groups(&mut group, i, k);
            }
            if stacked || pair {
                for p in [i, k] {
                    colours[p].get_or_insert_with(|| ink.piece(&pieces[p]));
                }
                let (Some(ca), Some(cb)) = (&colours[i], &colours[k]) else { continue };
                if alike(ca, cb, if pair { STYLE_SHARE } else { STACK_SHARE }) {
                    if pair {
                        (line[i], line[k]) = (Some((a.0, b.1)), Some((a.0, b.1)));
                        (parted[i], parted[k]) = (true, true);
                    }
                    join_groups(&mut group, i, k);
                }
            }
        }
    }
    let third = |i: usize| third_of((bounds[i].0 + bounds[i].1 + 1) as f32 * 4.0);
    for g in 0..n {
        if group[g] != g {
            continue;
        }
        // A line wider than a third whose words would part: centred, with
        // the labels right above it.
        let words: Vec<usize> = (0..n).filter(|&i| group[i] == g && line[i].is_some()).collect();
        let Some(at) = words.iter().filter_map(|&i| line[i]).reduce(union) else { continue };
        let apart = words.iter().any(|&i| parted[i]) && words.iter().any(|&i| third(i) != third(words[0]));
        if at.1 - at.0 + 1 < THIRD_CELLS || !apart {
            continue;
        }
        centred[words[0]] = true;
        let top = words.iter().map(|&i| bounds[i].2).min().unwrap();
        for (i, b) in bounds.iter().enumerate() {
            let over = (2 * at.0..=2 * at.1).contains(&(b.0 + b.1));
            if over && b.2 < top && b.3 <= top && top - b.3 - 1 <= COLUMN_GAP {
                join_groups(&mut group, words[0], i);
            }
        }
    }
    let (mut out, mut columns) = (Vec::new(), Vec::new());
    for g in 0..n {
        if group[g] != g {
            continue;
        }
        let mine: Vec<usize> = (0..n).filter(|&i| group[i] == g).collect();
        let whole = mine.iter().map(|&i| (bounds[i].0, bounds[i].1)).reduce(union).unwrap();
        columns.push(if mine.iter().any(|&i| centred[i]) {
            WHOLE
        } else {
            // A line that would part goes with its first word, a label mostly.
            let word = mine.iter().filter(|&&i| parted[i]).filter_map(|&i| first[i]).min_by_key(|w| w.0);
            word.unwrap_or(whole)
        });
        out.push(mine.iter().flat_map(|&i| pieces[i].iter().copied()).collect());
    }
    (out, columns)
}

/// Joins the parts of the tables in a frame (rankings, mostly) in `group`:
/// pieces one above the other with a common left or right edge, columns with
/// lines at the same heights, and what lies among or right above them (the
/// columns' heads). What only hangs under a table is cut from it. Returns a
/// piece of each table wider than a third of the screen.
fn join_tables(ink: &Ink, pieces: &mut Vec<Vec<usize>>, group: &mut Vec<usize>) -> Vec<usize> {
    let boxes: Vec<_> = pieces.iter().map(|p| pixel_box(ink, p)).collect();
    // Rows with a common edge, each at most a line's height under the last.
    let a_line = |b: &[usize; 4]| TABLE_LINE.contains(&(b[3] + 1 - b[1]));
    let mut by_edge = vec![Vec::new(); 2 * WIDTH];
    for (k, b) in boxes.iter().enumerate() {
        by_edge[b[0]].push(k);
        by_edge[WIDTH + b[2]].push(k);
    }
    // The pieces whose edge `side` is `x`, a pixel or two aside.
    let on_edge = |side: usize, x: usize| {
        let (lo, hi) = (x.saturating_sub(STYLE_EDGE), (x + STYLE_EDGE).min(WIDTH - 1));
        by_edge[side / 2 * WIDTH..][lo..=hi].iter().flatten().copied()
    };
    for side in [0, 2] {
        for i in (0..pieces.len()).filter(|&i| a_line(&boxes[i])) {
            let mut run = vec![i];
            while let Some(k) = on_edge(side, boxes[i][side])
                .filter(|&k| {
                    let (a, b) = (boxes[*run.last().unwrap()], boxes[k]);
                    a_line(&b) && b[1] > a[3] && b[1] - a[3] <= *TABLE_LINE.end()
                })
                .min_by_key(|&k| (boxes[k][1], k))
            {
                run.push(k);
            }
            if run.len() >= TABLE_LINES {
                run.iter().for_each(|&k| join_groups(group, i, k));
            }
        }
    }
    let mut members = vec![Vec::new(); pieces.len()];
    group.iter().enumerate().for_each(|(i, &g)| members[g].push(i));
    let lines: Vec<(usize, Vec<(usize, usize)>)> = members
        .iter()
        .filter(|m| !m.is_empty())
        .map(|m| (m[0], text_lines(ink, m.iter().flat_map(|&i| pieces[i].iter().copied()))))
        .filter(|(_, l)| l.len() >= TABLE_LINES)
        .collect();
    // Beside such a column two lines are enough, if they share an edge: the
    // rest of theirs may be under another text (`hotd`'s ranking, whose last
    // rows the credits message covers as it blinks).
    let level =
        |a: (usize, usize), b: (usize, usize)| a.0.abs_diff(b.0) <= STYLE_EDGE && a.1.abs_diff(b.1) <= STYLE_EDGE;
    let mut beside: Vec<(usize, usize, (usize, usize))> = Vec::new();
    for (p, column) in &lines {
        // Per piece, the line of the column it is level with.
        let at: Vec<Option<usize>> = (0..pieces.len())
            .map(|i| match group[i] != group[*p] {
                true => column.iter().position(|&l| level(l, (boxes[i][1], boxes[i][3]))),
                false => None,
            })
            .collect();
        let rows = (column[0].0, column[column.len() - 1].1);
        let mates = |i: usize, side: usize| on_edge(side, boxes[i][side]).any(|k| at[k].is_some() && at[k] != at[i]);
        beside.extend(
            (0..pieces.len()).filter(|&i| at[i].is_some() && (mates(i, 0) || mates(i, 2))).map(|i| (*p, i, rows)),
        );
    }
    // Per table: a piece of it, and the pixel rows its lines are in.
    let mut tables: Vec<(usize, (usize, usize))> = Vec::new();
    for (i, (p, a)) in lines.iter().enumerate() {
        for (q, b) in &lines[i + 1..] {
            let matched: Vec<_> = a.iter().filter(|&&l| b.iter().any(|&m| level(l, m))).collect();
            if matched.len() >= TABLE_LINES {
                join_groups(group, *p, *q);
                tables.push((*p, (matched[0].0, matched[matched.len() - 1].1)));
            }
        }
    }
    for (p, i, at) in beside {
        join_groups(group, p, i);
        tables.push((p, at));
    }
    let mut wide = Vec::new();
    for g in 0..pieces.len() {
        let mine = tables.iter().filter(|t| group[t.0] == g).map(|t| t.1);
        let Some((top, bottom)) = mine.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
        for i in (0..pieces.len()).filter(|&i| group[i] == g).collect::<Vec<_>>() {
            for part in cut_below(ink, &mut pieces[i], bottom) {
                group.push(pieces.len());
                pieces.push(part);
            }
        }
        let (top, bottom) = ((top / 8) as i32, (bottom / 8) as i32);
        let bounds: Vec<_> = pieces.iter().map(|p| cell_box(&cell_rows(p))).collect();
        let mut e = (i32::MAX, i32::MIN);
        for i in (0..pieces.len()).filter(|&i| group[i] == g) {
            e = (e.0.min(bounds[i].0), e.1.max(bounds[i].1));
        }
        loop {
            let joins = |i: usize| {
                let b = bounds[i];
                let among = (2 * e.0..=2 * e.1).contains(&(b.0 + b.1)) && (2 * top..=2 * bottom).contains(&(b.2 + b.3));
                let line = (b.3 - b.2) * 8 < *TABLE_LINE.end() as i32;
                let head = line && b.3 < top && top - b.3 - 1 <= COLUMN_GAP && b.0 <= e.1 && b.1 >= e.0;
                // Next to it within its rows: a column without blank rows, a
                // mark at the end of a row (`daytona`'s times, "TA" and "R").
                let next = b.2 >= top - 1 && b.3 <= bottom + 1 && (b.0 - e.1 - 1).max(e.0 - b.1 - 1) <= STYLE_GAP;
                among || head || next
            };
            let Some(i) = (0..pieces.len()).find(|&i| group[i] != g && joins(i)) else { break };
            let from = group[i];
            for k in (0..pieces.len()).filter(|&k| group[k] == from).collect::<Vec<_>>() {
                group[k] = g;
                e = (e.0.min(bounds[k].0), e.1.max(bounds[k].1));
            }
        }
        if e.1 - e.0 + 1 >= THIRD_CELLS {
            wide.push(group.iter().position(|&x| x == g).unwrap());
        }
    }
    wide
}

/// Joins the pieces that are words of one line: pieces at most
/// [`LINE_ROWS`] cell rows tall that both have cells on one cell row, with at
/// most [`WORD_GAP`] blank cells between them there, so that a line gets one
/// third (by its centre) and is not pulled apart when its words fall in
/// different thirds. A line across the whole screen has its centre in the
/// middle and stays put. Pieces on either side of the HUD split
/// ([`Rules::split`]) are never joined.
fn join_text_lines(
    ink: &Ink,
    pieces: Vec<Vec<usize>>,
    columns: &[(i32, i32)],
    split_cell: i32,
    split_rows: i32,
    crossing: &[bool],
) -> Vec<(Vec<usize>, (i32, i32))> {
    // Per piece and cell row: the first and last cell column it has there.
    let spans: Vec<Vec<(i32, i32, i32)>> = pieces.iter().map(|m| cell_rows(m)).collect();
    // A word beside a tall piece in other colours that is on a line of its
    // own, however far its other words are (`desert`'s "SCORE       0", next
    // to the compass).
    let colours = std::cell::RefCell::new(vec![None::<std::rc::Rc<Colours>>; pieces.len()]);
    let colours = |i: usize| colours.borrow_mut()[i].get_or_insert_with(|| ink.piece(&pieces[i]).into()).clone();
    let mates = std::cell::RefCell::new(vec![None::<std::rc::Rc<Vec<usize>>>; pieces.len()]);
    let on_line = |a: usize, b: usize| same_line(ink, &spans[a], &spans[b], MATE_GAP, &|_, _, _| false).is_some();
    let mates = |i: usize| {
        let find = || (0..pieces.len()).filter(|&k| k != i && (on_line(k, i) || on_line(i, k))).collect::<Vec<_>>();
        mates.borrow_mut()[i].get_or_insert_with(|| find().into()).clone()
    };
    let own_line = |word: usize, tall: usize| {
        colour_share(&colours(word), &colours(tall)) < STYLE_SHARE && mates(word).iter().any(|&k| k != tall)
    };
    let tall = |s: &Vec<(i32, i32, i32)>| {
        let (lo, hi) = s.iter().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.0), b.max(r.0)));
        let (x0, x1) = s.iter().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.1), b.max(r.2)));
        // A piece across most of the screen is centred whatever it holds, so
        // a word joining it goes with it, not away from its own neighbours.
        hi - lo >= LINE_ROWS && x1 - x0 < FULL_WIDTH_CELLS
    };
    let mut root: Vec<usize> = (0..pieces.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for i in 0..pieces.len() {
        let tall_i = tall(&spans[i]);
        for j in i + 1..pieces.len() {
            let tall_j = tall(&spans[j]);
            // Two tall pieces never join; a tall one (two stacked lines, such
            // as Top Skater's "INSERT COIN(S)" over "CREDIT") takes a word
            // beside it only across a tight gap.
            let reach = match (tall_i, tall_j) {
                (true, true) => continue,
                (false, false) => WORD_GAP,
                _ => TALL_GAP,
            };
            let near = spans[i].iter().any(|a| {
                spans[j].iter().any(|b| {
                    if a.0 != b.0 {
                        return false;
                    }
                    let gap = if a.2 < b.1 {
                        b.1 - a.2 - 1
                    } else if b.2 < a.1 {
                        a.1 - b.2 - 1
                    } else {
                        0
                    };
                    let across_split = split_cell > 0
                        && a.0 < split_rows
                        && !crossing[a.0 as usize]
                        && (a.2 < split_cell) != (b.2 < split_cell);
                    gap <= reach && !across_split
                })
            });
            if near && (tall_i == tall_j || !if tall_i { own_line(j, i) } else { own_line(i, j) }) {
                let (ri, rj) = (find(&mut root, i), find(&mut root, j));
                root[rj] = ri;
            }
        }
    }
    // A table (a ranking: rank, name and time in columns) must keep its
    // columns: when a join leaves two pieces of one column in different
    // thirds although they were in the same third on their own, the lines
    // they belong to are taken apart again, until no column is broken.
    let third = |x0: i32, x1: i32| third_of(((x0 + x1 + 1) * 4) as f32);
    let bounds: Vec<_> = spans.iter().map(|s| cell_box(s)).collect();
    let own: Vec<usize> = columns.iter().map(|b| third(b.0, b.1)).collect();
    // The cell columns a line goes by: all of it, or, when it holds a tall
    // piece (a logo, two stacked lines), the widest such piece alone, so a
    // word that joins a tall piece follows it and does not move it (Daytona's
    // "(C)SEGA 1994" beside the SEGA logo).
    let talls: Vec<bool> = spans.iter().map(tall).collect();
    let extents = |root: &mut Vec<usize>| {
        let mut all: Vec<(i32, i32)> = vec![(i32::MAX, i32::MIN); pieces.len()];
        let mut big: Vec<Option<usize>> = vec![None; pieces.len()];
        for i in 0..pieces.len() {
            let r = find(root, i);
            all[r] = (all[r].0.min(columns[i].0), all[r].1.max(columns[i].1));
            let width = |k: usize| bounds[k].1 - bounds[k].0;
            if talls[i] && big[r].is_none_or(|k| width(i) > width(k)) {
                big[r] = Some(i);
            }
        }
        // (A line or table centred for its width stays so beside anything.)
        let of = |r: usize| if all[r] == WHOLE { WHOLE } else { big[r].map_or(all[r], |k| columns[k]) };
        (0..pieces.len()).map(of).collect::<Vec<(i32, i32)>>()
    };
    loop {
        let extent = extents(&mut root);
        let mut broken = vec![false; pieces.len()];
        for i in 0..pieces.len() {
            for k in i + 1..pieces.len() {
                let (a, b) = (bounds[i], bounds[k]);
                let column = a.0 <= b.1 && b.0 <= a.1 && (b.2 - a.3).max(a.2 - b.3) <= COLUMN_GAP + 1;
                if !column || own[i] != own[k] {
                    continue;
                }
                let (ri, rk) = (find(&mut root, i), find(&mut root, k));
                if ri != rk && third(extent[ri].0, extent[ri].1) != third(extent[rk].0, extent[rk].1) {
                    broken[ri] = true;
                    broken[rk] = true;
                }
            }
        }
        if !broken.iter().any(|&b| b) {
            break;
        }
        let gone: Vec<usize> = (0..pieces.len()).filter(|&i| broken[find(&mut root, i)]).collect();
        for i in gone {
            root[i] = i;
        }
    }
    let extent = extents(&mut root);
    let mut lines: Vec<(Vec<usize>, (i32, i32))> = Vec::new();
    let mut slot = vec![usize::MAX; pieces.len()];
    for (i, members) in pieces.into_iter().enumerate() {
        let r = find(&mut root, i);
        if slot[r] == usize::MAX {
            slot[r] = lines.len();
            lines.push((Vec::new(), extent[r]));
        }
        lines[slot[r]].0.extend(members);
    }
    lines
}

/// Where the extended layer puts original game pixel x for a HUD element
/// centred at game x `mid` (edges): `x + offset`, whole pixels. Left third
/// 0, right third `2 * pad` (rounded up, so that what ends at the screen's
/// side covers the layer's last column: rounded down it left a line of the
/// scene beside `topskatr`'s credits at 1920x1080), middle `pad`. The tile HUD and the polygons
/// that go with it (Model 2's `HudLayout::anchor`, Model 3's `draw::List::move_hud`) both take it from here, so a
/// polygon frame and the tiles round the same way and stay together.
pub fn third_offset(pad: f32, mid: f32) -> usize {
    match third_of(mid) {
        0 => 0,
        1 => pad.round() as usize,
        _ => (2.0 * pad).ceil() as usize,
    }
}

/// How far (game pixels) past the middle third's edges an element's centre
/// still counts as in the middle: half a cell, so what a game puts right at
/// the edge (`rchase2`'s credit line with another line over it, `skisuprg`'s
/// row of three buttons, a message in `vcop2`) stays with its neighbours.
pub const THIRD_MARGIN: f32 = 4.0;

/// The third of the screen game x `mid` is in: 0, 1 or 2 from the left.
pub fn third_of(mid: f32) -> usize {
    if mid < WIDTH as f32 / 3.0 - THIRD_MARGIN {
        0
    } else if mid > WIDTH as f32 * 2.0 / 3.0 + THIRD_MARGIN {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colour numbers stay right as their table grows.
    #[test]
    fn colours_keep_their_numbers() {
        let mut n = Numbers::default();
        let colour = |i: u32| [i as u8, (i >> 8) as u8, (i * 7) as u8];
        let first: Vec<u32> = (0..5000).map(|i| n.of(colour(i))).collect();
        assert_eq!(first, (0..5000).collect::<Vec<_>>());
        assert!((0..5000).all(|i| n.of(colour(i)) == i && n.known[i as usize] == colour(i)));
    }

    /// A word in each third, with 3D around: the left one goes to the new
    /// left edge, the right one to the right, the middle one stays.
    #[test]
    fn words_go_by_their_third() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for x0 in [16, 240, 456] {
            for y in 16..24 {
                for x in x0..x0 + 24 {
                    hud[y * WIDTH + x] = (x % 3 != 0).then_some([255, 255, 255]);
                }
            }
        }
        let rules = Rules { pad: 83.0, ..Rules::default() };
        let mut found: Vec<(usize, usize)> =
            elements(&hud, &rules).iter().map(|(m, s)| (m.iter().map(|c| c % CELLS_X).min().unwrap(), *s)).collect();
        found.sort();
        assert_eq!(found, [(2, 0), (30, 83), (57, 166)]);
        let shifts = cell_shifts(&elements(&hud, &rules), 83);
        assert_eq!((shifts[2 * CELLS_X + 2], shifts[2 * CELLS_X + 57], shifts[0]), (0, 166, 83));
        // A 3D part on the right word's box goes with it; one on none
        // stays.
        let boxes = Boxes::of(&elements(&hud, &rules), 83.0);
        assert_eq!(boxes.shift_under((460.0, 14.0, 470.0, 26.0)), 83.0);
        assert_eq!(boxes.shift_under((16.0, 14.0, 30.0, 26.0)), -83.0);
        assert_eq!(boxes.under((100.0, 100.0, 110.0, 110.0)), None);
    }

    /// A dial's mark in the left third, on a gauge in the middle, stays
    /// with the gauge; a word outside it still goes by its own third.
    #[test]
    fn a_dial_s_marks_stay_on_it() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for x0 in [16, 152] {
            for y in 48..56 {
                for x in x0..x0 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        }
        let rules = Rules { pad: 83.0, ..Rules::default() };
        let mut found = elements(&hud, &rules);
        with_gauges(&mut found, &[(112.0, 8.0, 384.0, 136.0)], 83.0);
        let mut shifts: Vec<(usize, usize)> =
            found.iter().map(|(m, s)| (m.iter().map(|c| c % CELLS_X).min().unwrap(), *s)).collect();
        shifts.sort();
        assert_eq!(shifts, [(2, 0), (19, 83)]);
    }
}
