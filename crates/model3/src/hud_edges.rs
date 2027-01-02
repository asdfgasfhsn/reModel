//! A wide picture's HUD at the edges (the player's "HUD position"):
//! not the board's, an enhancement, Model 2's (docs/play.md, "With the
//! HUD at the edges"), from the code both boards share (`hud`).
//!
//! The 2D HUD is what the 2D layers in front of the 3D picture hold
//! (`tiles::Device::in_front`): its elements are found in that plane as
//! Model 2's are in its tile chip's high-priority cells, and each goes
//! to the edge of the third it is in. The game's 3D parts of the HUD (a
//! needle, a map, a position's digits) are in views of their own over
//! the scene, from the layer its data names (`romset`'s `WideHud`): a
//! view narrower than the screen goes whole with the element under it,
//! as Model 2's needle in a window over its dial does; the models of
//! one as wide as the screen each go with the element they lie on, else
//! by their own third.

use crate::{draw, tiles};
pub use romset::games::model3::{hud_3d, wide_hud, Hud3d, WideHud, NO_3D};

/// How far the 3D parts of the HUD move ([`Moves::find`]), by view and
/// model (`WHOLE`: all of a view's), in points, and the gauges they were
/// found with ([`gauges`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    parts: Vec<((u32, u32), f32)>,
    gauges: Vec<hud::Box2>,
}

/// A [`Moves`] key's model for all of a view's.
const WHOLE: u32 = u32::MAX;

/// The share of the screen's width from which a model in a HUD view is a
/// fade or a backdrop, not a gauge (Model 2's `HUD_MODEL_MAX_WIDTH`).
const MOST_WIDTH: f32 = 0.75;

/// Whether `list` is a picture of the race (`WideHud::race`): as many
/// models drawn in views of each layer named as it asks. Model 2's HUD
/// goes to the edges whenever there is 3D; a Model 3 racer's menus are
/// drawn over 3D too, as pages for the 4:3 screen whose parts would part
/// and move as they come and go, so it goes by the race's own views.
pub fn has_scene(list: &draw::List, hud: &WideHud) -> bool {
    has_models(list, hud.race)
}

fn has_models(list: &draw::List, race: &[(u32, usize)]) -> bool {
    race.iter().all(|&(layer, least)| {
        let mut seen: Vec<(u32, u32)> = Vec::new();
        for i in list.items.iter().filter(|i| i.layer == layer) {
            if !seen.contains(&(i.view, i.model)) {
                seen.push((i.view, i.model));
                if seen.len() >= least {
                    return true;
                }
            }
        }
        least == 0
    })
}

/// Photo mode: whether `list`, a picture from the game's own camera, has
/// the 3D parts of `hud` over it.
pub fn has_hud(list: &draw::List, hud: &Hud3d) -> bool {
    has_models(list, hud.race)
}

/// Take the 3D parts of `hud` out of `list`, with their views' backdrops.
pub fn take_out(list: &mut draw::List, hud: &Hud3d) {
    let rects: Vec<[f32; 4]> = list.items.iter().filter(|i| i.layer >= hud.layer).map(|i| i.clip).collect();
    list.items.retain(|i| i.layer < hud.layer);
    let width = list.width as f32;
    // (A view as wide as the screen has the scene's own under it.)
    list.backdrops.retain(|(r, ..)| r[2] - r[0] >= width - 1.0 || !rects.contains(r));
}

/// Put `from`'s 3D parts of `hud` over `list`, a picture of the same size.
pub fn put_over(list: &mut draw::List, from: &draw::List, hud: &Hud3d) {
    for item in from.items.iter().filter(|i| i.layer >= hud.layer) {
        let first = list.spots.len() as u32;
        list.spots.extend_from_slice(from.spots(item));
        list.items.push(draw::Item { spots: first..list.spots.len() as u32, ..item.clone() });
        let narrow = item.clip[2] - item.clip[0] < from.width as f32 - 1.0;
        for b in from.backdrops.iter().filter(|b| narrow && b.0 == item.clip) {
            if !list.backdrops.contains(b) {
                list.backdrops.push(*b);
            }
        }
    }
}

/// The gauges of `list`'s HUD: the boxes on the screen of its views of
/// `hud`'s layer and above narrower than the screen (a dial, a radar, a
/// position's digits), which the 2D elements in them go with
/// (`hud::with_gauges`).
pub fn gauges(list: &draw::List, hud: &WideHud) -> Vec<hud::Box2> {
    let more = list.more as f32;
    let mut out: Vec<hud::Box2> = Vec::new();
    for item in list.items.iter().filter(|i| i.layer >= hud.layer) {
        let c = item.clip;
        let b = (c[0] - more, c[1], c[2] - more, c[3]);
        if c[2] - c[0] < list.width as f32 - 1.0 && !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

/// The 2D layers of `tiles` for a picture `more` points wider on each
/// side, with what is in front of the 3D picture placed by `hud` (None:
/// as the game drew it, in the middle) and the `gauges` it is drawn with
/// ([`gauges`]), and the elements' boxes, for the 3D parts
/// ([`Moves::find`]).
pub fn layers(
    tiles: &tiles::Device,
    more: usize,
    hud: Option<&WideHud>,
    gauges: &[hud::Box2],
) -> ([Vec<u8>; 2], hud::Boxes) {
    let Some(h) = hud.filter(|_| more > 0) else { return (tiles.layers_widened(more), hud::Boxes::default()) };
    layers_of(tiles, tiles.layers(), more, h, gauges)
}

/// [`layers`] of the board's own `screen` (`tiles.layers()`), `hud`'s.
fn layers_of(
    tiles: &tiles::Device,
    screen: [Vec<u8>; 2],
    more: usize,
    h: &WideHud,
    gauges: &[hud::Box2],
) -> ([Vec<u8>; 2], hud::Boxes) {
    // What slides across (by line) is no element: it stays with the
    // middle, so it does not jump from third to third as it goes.
    let sliding = tiles.front_sliding();
    let slides = |i: usize| sliding.get(i).copied().unwrap_or(false);
    let front: Vec<Option<[u8; 3]>> = screen[1]
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(i, p)| (p[3] != 0 && !slides(i)).then_some([p[0], p[1], p[2]]))
        .collect();
    let rules = hud::Rules { pad: more as f32, fine_rows: h.fine_rows, split: h.split };
    let mut elements = hud::elements(&front, &rules);
    hud::with_gauges(&mut elements, gauges, more as f32);
    let shifts = hud::cell_shifts(&elements, more);
    let shift =
        |x: usize, y: usize| if slides(y * tiles::WIDTH + x) { more } else { shifts[y / 8 * ::hud::CELLS_X + x / 8] };
    (tiles.widened_with(screen, more, &shift), hud::Boxes::of(&elements, more as f32))
}

/// The race over the pictures in turn: [`has_scene`], held on after the
/// scene goes for as long as the 2D in front draws in no cell (8 points
/// square) it left bare in the race's last picture, and draws in one at
/// least: only while what is left of the HUD stays as it was. As a `scud` set's race ends the
/// game takes away the tacho, its needle and `POSITION`'s box two frames
/// before the 2D HUD (docs/hw/model3.md, "Wider pictures"): unheld, the
/// HUD left would jump to the middle for those two frames, then go; the
/// `RESULT` page after it draws in new cells, so it is in the middle
/// from its first frame (held a fixed count of frames instead, it was
/// spread to the edges for one). Model 3 only, as the race gate is
/// (Model 2 moves its HUD whenever there is 3D: it has nothing to hold).
/// Not the start: its first frame's HUD comes before its scene, which
/// only the picture after could tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Race {
    /// Whether the last picture seen was taken as a race's.
    on: bool,
    /// Whether it was by the hold, with no scene.
    held: bool,
    /// The cells the 2D in front drew in the race's last picture with a
    /// scene (`y / 8 * CELLS_X + x / 8`).
    cells: Vec<bool>,
}

impl Race {
    /// Whether the next picture, `list` with `front` (the 2D layer in
    /// front, RGBA, `tiles::Device::layers`'s second), is taken as a
    /// race's.
    pub fn see(&mut self, list: &draw::List, front: &[u8], hud: &WideHud) -> bool {
        let drawn = cells(front);
        self.held = false;
        if has_scene(list, hud) {
            self.cells = drawn;
            self.on = true;
        } else {
            // Nothing left in front: the HUD has gone, and so has the race.
            let left = drawn.iter().any(|&c| c);
            self.on = self.on && left && drawn.iter().zip(&self.cells).all(|(&now, &was)| was || !now);
            self.held = self.on;
        }
        self.on
    }

    /// Whether the last picture seen was taken as a race's.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Whether the last picture seen was taken as a race's by the hold
    /// alone, with no scene.
    pub fn held(&self) -> bool {
        self.held
    }
}

/// The cells (8 points square) `front` (RGBA, the board's width) draws
/// in.
fn cells(front: &[u8]) -> Vec<bool> {
    let mut out = vec![false; ::hud::CELLS_X * ::hud::CELLS_Y];
    for (i, p) in front.as_chunks::<4>().0.iter().enumerate() {
        if p[3] != 0 {
            let (x, y) = (i % tiles::WIDTH, i / tiles::WIDTH);
            if let Some(c) = out.get_mut(y / 8 * ::hud::CELLS_X + x / 8) {
                *c = true;
            }
        }
    }
    out
}

/// A picture's 2D layers and the moves of its 3D HUD, `list` moved by
/// them: the HUD at the edges for a set with `hud` over a race (`race`,
/// the pictures before's, [`Race::see`]: a picture alone takes a fresh
/// one), else as the game drew it.
pub fn place(
    tiles: &tiles::Device,
    list: &mut draw::List,
    hud: Option<&WideHud>,
    race: &mut Race,
) -> ([Vec<u8>; 2], Moves) {
    let Some(h) = hud.filter(|_| list.more > 0) else {
        *race = Race::default();
        return (tiles.layers_widened(list.more), Moves::default());
    };
    let screen = tiles.layers();
    if !race.see(list, &screen[1], h) {
        return (tiles.widened(screen, list.more), Moves::default());
    }
    let gauges = gauges(list, h);
    let (layers, boxes) = layers_of(tiles, screen, list.more, h, &gauges);
    let mut moves = Moves::find(list, &boxes, h);
    moves.apply(list);
    moves.gauges = gauges;
    (layers, moves)
}

impl Moves {
    /// How the 3D parts of `list`'s HUD (its views of `hud`'s layer and
    /// above) go with the 2D elements at `boxes`.
    pub fn find(list: &draw::List, boxes: &hud::Boxes, hud: &WideHud) -> Moves {
        let more = list.more as f32;
        if list.more == 0 {
            return Moves::default();
        }
        // By its own third, where it is on no element.
        let by_third =
            |b: hud::Box2| boxes.under(b).unwrap_or_else(|| hud::third_offset(more, hud::centre(b).0) as f32 - more);
        // Each HUD view's clip, and each of its models' box on the screen.
        let mut views: Vec<(u32, [f32; 4])> = Vec::new();
        let mut models: Vec<((u32, u32), hud::Box2)> = Vec::new();
        for item in list.items.iter().filter(|i| i.layer >= hud.layer) {
            if !views.iter().any(|v| v.0 == item.view) {
                views.push((item.view, item.clip));
            }
            let key = (item.view, item.model);
            let at = match models.iter().position(|m| m.0 == key) {
                Some(at) => at,
                None => {
                    models.push((key, (f32::MAX, f32::MAX, f32::MIN, f32::MIN)));
                    models.len() - 1
                }
            };
            let b = &mut models[at].1;
            for s in list.spots(item) {
                // (On the screen: the picture's points less `more`.)
                *b = (b.0.min(s[0] - more), b.1.min(s[1]), b.2.max(s[0] - more), b.3.max(s[1]));
            }
        }
        let mut moves = Vec::new();
        for (view, clip) in views {
            if clip[2] - clip[0] < list.width as f32 - 1.0 {
                // A view of its own over a gauge: whole.
                let b = (clip[0] - more, clip[1], clip[2] - more, clip[3]);
                moves.push(((view, WHOLE), by_third(b)));
                continue;
            }
            for &(key, b) in models.iter().filter(|m| m.0 .0 == view) {
                if b.0 <= b.2 && b.2 - b.0 < tiles::WIDTH as f32 * MOST_WIDTH {
                    moves.push((key, by_third(b)));
                }
            }
        }
        moves.retain(|m| m.1 != 0.0);
        Moves { parts: moves, gauges: Vec::new() }
    }

    /// Move `list`'s HUD parts: their corners, and the clip and backdrop
    /// of a view moved whole.
    pub fn apply(&self, list: &mut draw::List) {
        if self.parts.is_empty() {
            return;
        }
        let width = list.width as f32;
        let mut moved_views: Vec<([f32; 4], f32)> = Vec::new();
        for item in &mut list.items {
            let dx =
                self.parts.iter().find(|((v, m), _)| *v == item.view && (*m == item.model || *m == WHOLE)).map(|m| m.1);
            let Some(dx) = dx else { continue };
            if item.clip[2] - item.clip[0] < width - 1.0 {
                if !moved_views.iter().any(|v| v.0 == item.clip) {
                    moved_views.push((item.clip, dx));
                }
                item.clip[0] += dx;
                item.clip[2] += dx;
            }
            for s in &mut list.spots[item.spots.start as usize..item.spots.end as usize] {
                s[0] += dx;
            }
        }
        for (rect, ..) in &mut list.backdrops {
            if let Some((_, dx)) = moved_views.iter().find(|v| v.0 == *rect) {
                rect[0] += dx;
                rect[2] += dx;
            }
        }
    }

    /// Whether nothing moves.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The gauges the moves were found with ([`gauges`]), for the 2D
    /// layers of a picture that keeps the 3D one before.
    pub fn gauges(&self) -> &[hud::Box2] {
        &self.gauges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{Item, List};

    /// A racer's HUD as `daytona2`'s data has it: views of layer 3 over a
    /// race in layer 0.
    const HUD: WideHud = WideHud { layer: 3, fine_rows: false, split: (0, 0), race: &[(0, 1), (3, 1)] };

    /// A polygon of `model` in `view` (of `layer`, clipped to `clip`), a
    /// square at `at` on the picture.
    fn square(list: &mut List, view: u32, layer: u32, model: u32, clip: [f32; 4], at: (f32, f32)) {
        let first = list.spots.len() as u32;
        for (dx, dy) in [(0.0, 0.0), (8.0, 0.0), (8.0, 8.0), (0.0, 8.0)] {
            list.spots.push([at.0 + dx, at.1 + dy, 1.0, 0.0, 0.0, 1.0, 0.0]);
        }
        list.items.push(Item {
            view,
            layer,
            haze: Default::default(),
            clip,
            spots: first..first + 4,
            texture: None,
            colour: [1.0; 3],
            level: crate::scene::SOLID,
            shine: 0.0,
            mixed: false,
            once: 0,
            model,
            polygon: 0,
            header: [0; 7],
            faces: true,
        });
    }

    /// A picture `more` points wider on each side, with a race in view 0.
    fn race(more: usize) -> List {
        let width = tiles::WIDTH + 2 * more;
        let mut list =
            List { width, more, height: tiles::HEIGHT, items: Vec::new(), spots: Vec::new(), backdrops: Vec::new() };
        square(&mut list, 0, 0, 1, [0.0, 0.0, width as f32, 384.0], (300.0, 200.0));
        list
    }

    /// A needle in a view of its own over a dial goes whole with the 2D
    /// element under it, its clip and backdrop too; a map's model in a
    /// view as wide as the screen goes by its own third; the race stays.
    #[test]
    fn the_hud_s_3d_parts_go_with_their_elements() {
        let more = 83;
        let mut list = race(more);
        let m = more as f32;
        // The needle: a view 80 points square at (398, 118) on the screen.
        let dial = [398.0 + m, 118.0, 478.0 + m, 198.0];
        square(&mut list, 1, 3, 2, dial, (430.0 + m, 150.0));
        list.backdrops.push((dial, [0.0; 3], 1.0));
        // The map: right of the middle, in a view as wide as the picture.
        let wide = list.width as f32;
        square(&mut list, 2, 3, 3, [0.0, 0.0, wide, 384.0], (400.0 + m, 300.0));
        // A model as wide as the screen in a HUD view (a fade) stays.
        list.spots.extend([[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0], [wide, 384.0, 1.0, 0.0, 0.0, 1.0, 0.0]]);
        square(&mut list, 2, 3, 4, [0.0, 0.0, wide, 384.0], (m, 0.0));
        let n = list.spots.len() as u32;
        list.items.last_mut().unwrap().spots = n - 6..n;
        assert!(has_scene(&list, &HUD));
        // The dial's 2D element, moved right with the right third.
        let boxes = ::hud::Boxes(vec![((396.0, 116.0, 480.0, 200.0), m)]);
        let moves = Moves::find(&list, &boxes, &HUD);
        moves.apply(&mut list);
        let x = |k: usize| list.spots(&list.items[k])[0][0];
        assert_eq!((x(0), x(1), x(2), x(3)), (300.0, 430.0 + 2.0 * m, 400.0 + 2.0 * m, 0.0));
        assert_eq!(list.items[1].clip[0], 398.0 + 2.0 * m);
        assert_eq!(list.backdrops[0].0[0], 398.0 + 2.0 * m);
        assert_eq!(list.items[2].clip[0], 0.0);
    }

    /// A HUD all in 2D (`fvipers2`'s, and its clone's by the title): no
    /// view is the HUD's, so nothing 3D moves and no gauge is found, a
    /// fighter in a narrow view as well; the fight is still told by its
    /// models.
    #[test]
    fn a_hud_all_in_2d_moves_no_3d() {
        let hud = wide_hud("fvipers2o").unwrap();
        assert_eq!(hud.layer, NO_3D);
        let more = 83;
        let mut list = race(more);
        let m = more as f32;
        for model in 0..50 {
            square(&mut list, 1, 2, model, [m, 0.0, 200.0 + m, 384.0], (100.0 + m, 100.0));
        }
        assert!(has_scene(&list, &hud));
        assert!(gauges(&list, &hud).is_empty());
        let boxes = ::hud::Boxes(vec![((0.0, 0.0, 496.0, 384.0), -m)]);
        assert!(Moves::find(&list, &boxes, &hud).parts.is_empty());
        list.items.truncate(2);
        assert!(!has_scene(&list, &hud));
    }

    /// A race's end: its scene gone, the race is held on while the 2D
    /// draws in no cell it left bare, and off from the first that does
    /// (the next page); a scene again starts it afresh.
    #[test]
    fn a_race_is_held_on_while_its_hud_only_goes() {
        let mut on = race(83);
        let wide = on.width as f32;
        square(&mut on, 2, 3, 3, [0.0, 0.0, wide, 384.0], (400.0, 300.0));
        let mut off = race(83);
        off.items.clear();
        let mut front = vec![0u8; 4 * tiles::WIDTH * tiles::HEIGHT];
        let draw_at = |front: &mut Vec<u8>, x: usize, y: usize| front[4 * (y * tiles::WIDTH + x) + 3] = 0xff;
        draw_at(&mut front, 10, 10);
        draw_at(&mut front, 400, 20);
        let mut r = Race::default();
        assert!(!r.see(&off, &front, &HUD), "no race before one");
        assert!(r.see(&on, &front, &HUD) && r.on());
        let mut less = vec![0u8; front.len()];
        draw_at(&mut less, 12, 14);
        assert!(r.see(&off, &less, &HUD), "held: what is left of the HUD stays");
        assert!(r.see(&off, &less, &HUD), "and again");
        let blank = vec![0u8; front.len()];
        assert!(!r.clone().see(&off, &blank, &HUD), "nothing in front: the HUD and the race gone");
        let mut page = less.clone();
        draw_at(&mut page, 200, 200);
        assert!(!r.see(&off, &page, &HUD) && !r.on(), "a cell drawn anew: off");
        assert!(!r.see(&off, &less, &HUD), "and stays off");
        assert!(r.see(&on, &page, &HUD));
    }

    /// No race (a menu drawn over 3D in other layers): nothing moves.
    #[test]
    fn a_menu_is_not_a_race() {
        let mut list = race(83);
        list.items[0].layer = 1;
        let wide = list.width as f32;
        square(&mut list, 1, 3, 2, [0.0, 0.0, wide, 384.0], (100.0, 100.0));
        assert!(!has_scene(&list, &HUD));
        let (_, moves) = place(&tiles::Device::default(), &mut list, Some(&HUD), &mut Race::default());
        assert!(moves.is_empty());
        assert_eq!(list.spots(&list.items[1])[0][0], 100.0);
    }

    /// The 2D layer in front, placed by a shift a point: what goes to the
    /// left edge is at the layer's first column, what stays is `more`
    /// in, and nothing is carried on beside what went to an edge.
    #[test]
    fn the_front_layer_goes_point_by_point() {
        let more = 10;
        let (w, wide) = (tiles::WIDTH, tiles::WIDTH + 2 * more);
        let mut front = vec![0u8; 4 * w * tiles::HEIGHT];
        for x in [0, 1, 200, w - 1] {
            front[4 * x..4 * x + 4].copy_from_slice(&[9, 9, 9, 255]);
        }
        let layers = [vec![0u8; 4 * w * tiles::HEIGHT], front];
        let shift = |x: usize, _: usize| {
            if x < 100 {
                0
            } else if x > 400 {
                2 * more
            } else {
                more
            }
        };
        let [_, out] = tiles::Device::default().widened_with(layers, more, &shift);
        let lit: Vec<usize> = (0..wide).filter(|&x| out[4 * x + 3] != 0).collect();
        assert_eq!(lit, [0, 1, 200 + more, w - 1 + 2 * more]);
    }

    /// Photo mode takes the HUD's own views and their backdrops out, and
    /// puts them back from the picture the game drew.
    #[test]
    fn a_photos_hud_comes_out_and_goes_back() {
        let hud = Hud3d { layer: HUD.layer, race: HUD.race };
        let mut game = race(0);
        let scene = game.items.len();
        let dial = [400.0, 300.0, 480.0, 380.0];
        square(&mut game, 1, 3, 9, dial, (420.0, 320.0));
        game.backdrops.push((dial, [1.0, 2.0, 3.0], 1.0));
        game.backdrops.push(([0.0, 0.0, tiles::WIDTH as f32, 384.0], [4.0, 5.0, 6.0], 1.0));
        assert!(has_hud(&game, &hud) && !has_hud(&race(0), &hud));
        let mut bare = game.clone();
        take_out(&mut bare, &hud);
        assert_eq!((bare.items.len(), bare.backdrops.len()), (scene, 1), "the scene and its backdrop stay");
        put_over(&mut bare, &game, &hud);
        let (a, b) = (game.items.last().unwrap(), bare.items.last().unwrap());
        assert_eq!(bare.items.len(), scene + 1);
        assert_eq!((bare.spots(b), b.clip, b.layer), (game.spots(a), a.clip, 3));
        assert!(bare.backdrops.contains(&(dial, [1.0, 2.0, 3.0], 1.0)));
    }
}
