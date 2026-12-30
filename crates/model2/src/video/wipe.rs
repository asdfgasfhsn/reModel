//! Two panels that close over the picture from the screen's sides (`schamp`'s
//! wipe before NEXT MATCH), in a wide view.
//!
//! The game draws them into the HUD's plane a column of tiles at a time, over
//! the text there, for 4:3. As elements they would be taken to an edge or the
//! middle by where their centre is, and what is left of the text with them,
//! which changes in every frame. So the panels are placed by themselves: each
//! comes in at the wide picture's side, is where the game has it (from the
//! middle) before it reaches the text ([`RAMP`]), and goes on to the side. The
//! text keeps the place it had before the panels came ([`Held`]), and nothing
//! of it shows on them.
//!
//! Only for the games whose flat pages go on to the sides ([`FLAT_SIDES`]),
//! which is what the panels close to.

use super::*;

/// How far (game pixels) a panel has come in when it is where the game has it.
const RAMP: f32 = 80.0;

/// How far (game pixels) a row of a panel may end from its middle row's end:
/// its teeth.
const TEETH: usize = 24;

/// The narrowest a panel is, and the widest one that has just begun.
const LEAST: usize = 8;
const BEGUN: usize = 96;

/// The two panels in one frame's HUD plane.
pub(super) struct Wipe {
    /// Per row, the columns of the left panel from the left side, and of the
    /// right one from the right side.
    left: Vec<usize>,
    right: Vec<usize>,
    /// The middle one of each.
    middle: (usize, usize),
    /// The columns of an outline at the left and the right side, which the
    /// panels go on over.
    outline: (usize, usize),
}

/// The columns of a panel per row, and the middle one, from the lengths of the
/// rows' runs of one colour at a side. None if they are no panel.
fn panel(mut rows: Vec<usize>) -> Option<(Vec<usize>, usize)> {
    let mut sorted = rows.clone();
    sorted.sort_unstable();
    let middle = sorted[HEIGHT / 2];
    let near = |n: usize| n.abs_diff(middle) <= TEETH;
    if middle < LEAST || rows.iter().filter(|&&n| near(n)).count() * 10 < HEIGHT * 9 {
        return None;
    }
    // (An outline of the other panel's colour runs on over the row.)
    rows.iter_mut().filter(|n| !near(**n)).for_each(|n| *n = middle);
    Some((rows, middle))
}

impl Wipe {
    pub(super) fn of(hud: &[Option<[u8; 3]>], view: &View) -> Option<Wipe> {
        if view.hud_element_windows & (1 << FLAT_SIDES) == 0 || !view.is_wide() {
            return None;
        }
        // (Most frames have nothing there.)
        let sides = |y: usize| hud[y * WIDTH].is_some() && hud[(y + 1) * WIDTH - 1].is_some();
        if (0..HEIGHT).filter(|&y| sides(y)).count() * 2 < HEIGHT {
            return None;
        }
        let row = |y: usize| &hud[y * WIDTH..(y + 1) * WIDTH];
        // The columns of one colour in row `y`, after the first `skip`.
        let run = |right: bool, skip: usize, y: usize| {
            let at = |n: usize| row(y)[if right { WIDTH - 1 - n } else { n }];
            at(skip).map_or(0, |_| (skip..WIDTH).take_while(|&n| at(n) == at(skip)).count())
        };
        let side = |right: bool| {
            let outline = outline((0..HEIGHT).map(|y| run(right, 0, y)));
            panel((0..HEIGHT).map(|y| run(right, outline, y) + outline).collect()).map(|p| (p, outline))
        };
        let (((left, l), left_line), ((right, r), right_line)) = (side(false)?, side(true)?);
        let wipe = Wipe { left, right, middle: (l, r), outline: (left_line, right_line) };
        // (One colour from side to side is a cover.)
        (l < WIDTH - LEAST && r < WIDTH - LEAST).then_some(wipe)
    }

    /// `hud` without the panels.
    pub(super) fn clear(&self, hud: &mut [Option<[u8; 3]>]) {
        for (y, row) in hud.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            row[..self.left[y]].fill(None);
            row[WIDTH - self.right[y]..].fill(None);
        }
    }

    /// Whether something shows between the panels.
    pub(super) fn is_open(&self) -> bool {
        self.middle.0 + self.middle.1 + LEAST < WIDTH
    }

    /// Where the extended layer puts the pixels of the left and of the right
    /// panel (`x + shift`).
    fn shifts(&self, view: &View) -> (usize, usize) {
        let part = |n: usize| (n as f32 / RAMP).min(1.0);
        let (middle, right) = (view.pad.round(), (2.0 * view.pad).ceil());
        let from_right = right + (middle - right) * part(self.middle.1);
        ((middle * part(self.middle.0)).round() as usize, from_right.round() as usize)
    }
}

/// A frame's panels as they are placed in a view.
pub(super) struct Placed {
    wipe: Wipe,
    shifts: (usize, usize),
}

impl Placed {
    pub(super) fn new(wipe: Wipe, view: &View) -> Placed {
        Placed { shifts: wipe.shifts(view), wipe }
    }

    /// The extended layer's column for the frame's (x, y), which has `standing`
    /// for its shift if it is not on a panel; None where a panel covers it.
    pub(super) fn column(&self, x: usize, y: usize, standing: usize) -> Option<usize> {
        let (l, r) = (self.wipe.left[y], WIDTH - self.wipe.right[y]);
        if x < self.wipe.outline.0 || x >= WIDTH - self.wipe.outline.1 {
            return None;
        }
        if x < l {
            return Some(x + self.shifts.0);
        }
        if x >= r {
            return Some(x + self.shifts.1);
        }
        Some(x + standing).filter(|ex| (l + self.shifts.0..r + self.shifts.1).contains(ex))
    }

    /// The panels past the frame's sides: (row, column of the extended layer,
    /// the frame's column whose pixel goes there).
    pub(super) fn sides(&self, ext_w: usize) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        let (l, r) = (self.wipe.outline.0, WIDTH - self.wipe.outline.1);
        let left = 0..self.shifts.0 + l;
        let right = r + self.shifts.1..ext_w;
        (0..HEIGHT).flat_map(move |y| {
            left.clone().map(move |ex| (y, ex, l)).chain(right.clone().map(move |ex| (y, ex, r - 1)))
        })
    }
}

/// The most pieces of the HUD that are held.
const PIECES: usize = 16;

/// Where the HUD's elements were before a wipe began: their boxes in cells
/// (first and last column, first and last row), and a quarter of the column
/// each was placed by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    boxes: [[u8; 5]; PIECES],
    n: u8,
}

/// The cells' box: first and last column, first and last row.
fn cells(members: &[usize]) -> [usize; 4] {
    members.iter().fold([usize::MAX, 0, usize::MAX, 0], |b, c| {
        let (x, y) = (c % CELLS_X, c / CELLS_X);
        [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y)]
    })
}

impl Held {
    /// The shift in `view` of an element made of `members`, a part of one held.
    pub(super) fn shift(&self, members: &[usize], view: &View) -> Option<usize> {
        let [x0, x1, y0, y1] = cells(members);
        let (x, y) = ((x0 + x1) / 2, (y0 + y1) / 2);
        let on =
            |b: &&[u8; 5]| (b[0] as usize..=b[1] as usize).contains(&x) && (b[2] as usize..=b[3] as usize).contains(&y);
        let third = self.boxes[..self.n as usize].iter().find(on)?[4];
        Some([0, view.pad.round() as usize, (2.0 * view.pad).ceil() as usize][third as usize])
    }

    /// The elements of a frame without a wipe.
    fn of(tiles: &[u8], palette: &[u8], view: &View) -> Held {
        // (A view a cell wider at each side: the shifts are 0, 8 or 16.)
        let view = View { pad: 8.0, slides: Slides::default(), ..*view };
        let elements = Planes::of(tiles, palette, &view).elements(&view);
        let mut held = Held::default();
        for ((members, shift), slot) in elements.iter().zip(&mut held.boxes) {
            let [x0, x1, y0, y1] = cells(members);
            *slot = [x0, x1, y0, y1, shift / 8].map(|v| v as u8);
            held.n += 1;
        }
        held
    }
}

/// The tile maps, scrolls and window masks: what a frame's text is made of
/// besides the patterns.
const MAPS: std::ops::Range<usize> = 0..0xe000;

/// Follows the frames, and keeps [`Held`] while a wipe is on.
#[derive(Default)]
pub(super) struct Tracker {
    frame: u64,
    /// [`MAPS`] in the last frame without a wipe.
    maps: Vec<u8>,
    held: Option<Held>,
}

impl Tracker {
    pub(super) fn update(&mut self, frame: u64, tiles: &[u8], palette: &[u8], view: &View) -> Held {
        if view.hud_element_windows & (1 << FLAT_SIDES) == 0 {
            return Held::default();
        }
        if frame == self.frame && !self.maps.is_empty() {
            return self.held.unwrap_or_default();
        }
        if frame < self.frame || frame - self.frame > 8 {
            *self = Tracker::default();
        }
        self.frame = frame;
        // (A look at the sides first: most frames have nothing of the HUD's.)
        let drawn = |x: usize, y: usize| {
            (0..2).any(|plane| {
                let (map, scroll) = map_for(tiles, plane, x, y);
                sample(tiles, map, scroll, x, y, false).is_some_and(|s| s.1)
            })
        };
        let sides = (0..HEIGHT).step_by(8).filter(|&y| drawn(0, y) && drawn(WIDTH - 1, y)).count();
        let wipe = (sides * 16 > HEIGHT)
            .then(|| Wipe::of(&Planes::of(tiles, palette, &View { slides: Slides::default(), ..*view }).hud, view))
            .flatten();
        let Some(wipe) = wipe else {
            self.held = None;
            self.maps.clear();
            self.maps.extend_from_slice(&tiles[MAPS]);
            return Held::default();
        };
        if self.held.is_none() {
            let begun = wipe.middle.0.max(wipe.middle.1) <= BEGUN && !self.maps.is_empty();
            self.held = Some(match begun {
                true => {
                    let mut before = tiles.to_vec();
                    before[MAPS].copy_from_slice(&self.maps);
                    Held::of(&before, palette, view)
                }
                false => Held::default(),
            });
        }
        self.held.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: [u8; 3] = [0; 3];
    const WHITE: [u8; 3] = [255; 3];

    fn view() -> View {
        View::new(384, 21.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::HUD_FLAT_SIDES])
    }

    /// Panels `l` and `r` pixels wide with teeth, over text at the right.
    fn hud(l: usize, r: usize) -> Vec<Option<[u8; 3]>> {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for (y, row) in hud.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            let tooth = (y % 32).abs_diff(16) / 2;
            if (200..208).contains(&y) {
                row[340..420].fill(Some([9, 200, 9]));
            }
            row[..l + tooth].fill(Some(BLACK));
            row[WIDTH - r - tooth..].fill(Some(WHITE));
        }
        hud
    }

    /// The panels come in at the wide picture's sides without a jump, fill it
    /// to the sides, meet in the middle, and no text shows on them.
    #[test]
    fn the_panels_close_from_the_sides() {
        let view = view();
        let held = Held { boxes: std::array::from_fn(|_| [42, 53, 24, 26, 2]), n: 1 };
        let view = view.with_slides(Slides::default().with_held(held));
        let mut last: Option<(usize, usize)> = None;
        for n in (8..=232).step_by(8) {
            let hud = hud(n, n);
            let shift = Shifts::new(&view, true, || elements_of(&hud, None, &view).into(), None).with_sides(
                &[[1; 3]; WIDTH * HEIGHT],
                &hud,
                &view,
                true,
            );
            let (ext, ext_w) = place_hud(&hud, &shift, &view, true, &[], (&TileTable::default(), &[]));
            let row = &ext[204 * ext_w..][..ext_w];
            let l = row.iter().position(|c| *c != Some(BLACK)).unwrap();
            let r = ext_w - row.iter().rev().position(|c| *c != Some(WHITE)).unwrap();
            assert!(l <= r, "{n}: {l} {r}");
            assert!(row[l..r].iter().all(|c| *c != Some(BLACK) && *c != Some(WHITE)), "{n}");
            if let Some((was_l, was_r)) = last {
                let most = 8.0 * (1.0 + view.pad / RAMP) + 2.0;
                assert!(l > was_l && r < was_r && ((l - was_l).max(was_r - r) as f32) < most, "{n}: {l} {r}");
            } else {
                assert!(l < 48 && r > ext_w - 48, "{l} {r}");
            }
            // The text is where it was, or covered.
            let at = 340 + (2.0 * view.pad).ceil() as usize;
            let green = row.iter().position(|c| *c == Some([9, 200, 9]));
            assert!(green.is_none_or(|g| g == at), "{n}: {green:?}, {at}");
            assert_eq!(green.is_some(), r > at, "{n}");
            last = Some((l, r));
        }
    }

    /// Closed, the right panel has an outline at the screen's side: the panels
    /// go on without it, over a scene and as a page.
    #[test]
    fn a_closed_wipe_goes_on_past_its_outline() {
        let view = view();
        let mut hud = hud(248, 240);
        for row in hud.as_chunks_mut::<WIDTH>().0.iter_mut() {
            row[WIDTH - 4..].fill(Some(BLACK));
        }
        let base = vec![BLACK; WIDTH * HEIGHT];
        for (view, has_3d) in [(view, true), (view, false), (View { hud: Hud::Page { black: true }, ..view }, true)] {
            let shift = Shifts::new(&view, has_3d, || elements_of(&hud, None, &view).into(), None);
            let shift = shift.with_sides(&base, &hud, &view, has_3d);
            let (ext, ext_w) = place_hud(&hud, &shift, &view, has_3d, &[], (&TileTable::default(), &[]));
            let mut wide = vec![BLACK; (WIDTH + 2 * view.side()) * HEIGHT];
            fill_flat_sides(&mut wide, &base, &hud, &view, has_3d);
            // (The fill is in the base layer of a page.)
            let at = |x: usize| ext[204 * ext_w + x].unwrap_or(wide[204 * (WIDTH + 2 * view.side()) + x]);
            let white = (0..ext_w).position(|x| at(x) == WHITE).unwrap();
            assert!((white..ext_w).all(|x| at(x) == WHITE), "{has_3d}");
            assert!(white.abs_diff(ext_w / 2) < 16, "{has_3d}: {white}");
        }
    }

    #[test]
    fn what_is_no_wipe_is_left_alone() {
        let v = view();
        assert!(Wipe::of(&hud(40, 40), &v).is_some());
        assert!(Wipe::of(&hud(40, 40), &View { hud_element_windows: 0, ..v }).is_none(), "another game");
        assert!(Wipe::of(&vec![None; WIDTH * HEIGHT], &v).is_none());
        assert!(Wipe::of(&vec![Some(WHITE); WIDTH * HEIGHT], &v).is_none(), "a flash");
        let mut one = hud(40, 40);
        one.as_chunks_mut::<WIDTH>().0.iter_mut().for_each(|r| r[WIDTH / 2..].fill(None));
        assert!(Wipe::of(&one, &v).is_none(), "one side");
    }
}
