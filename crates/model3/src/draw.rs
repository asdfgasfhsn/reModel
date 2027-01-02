//! A picture of the scene in PCI device 13's memories, to check the
//! reading of it by eye.
//!
//! This is not the hardware's renderer and does not try to be: it fills
//! each polygon with its colour and its texture's nearest point, lit by
//! the view's light and its light from all round (corner by
//! corner where the polygon's corners have normals), nearest
//! polygon in front, all views in one picture. Polygons that are not
//! wholly solid, by their own word or by their texture's points, are
//! drawn after the rest and mixed with what is behind them. The 2D
//! device's layers (`tiles`) can go behind and in front. None of the hardware's own rules are here (how
//! it lights, which size of a texture it uses, what most of a polygon's
//! words ask for). What it does take from the scene is where things are
//! and what covers them: the placings, the corners' order, what each
//! view sees (`scene::View`) and the textures' places and formats.
//! docs/hw/model3.md has what is confirmed of those.

use crate::pci13::Device;
use crate::scene::{self, Haze, Layout, Models, Placing, Points, Polygon, Texture, View};
use crate::tiles;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;

/// The picture is no bigger than this, whatever the views say.
const MOST_SIDE: usize = 2048;
/// The most polygons a list holds; the rest are left out. (The model's
/// bound, not the board's, which is not known: the games' pictures have
/// some 10,000, and what vf3a's start-up tests leave in the scene's
/// memory reads as 322,446.)
pub const MOST_POLYGONS: usize = 1 << 16;

/// The most polygons a list reads out of models, and the most the
/// model ROM's kept between lists may have: as `MOST_POLYGONS`, the
/// model's bound. A game's start-up can leave the scene's memory full of
/// what is not a scene: `oceanhun`'s, some 30 frames before its warning,
/// leads to 32,548 "models" of up to 72 million polygons, which made no
/// polygon of the picture and filled 8 GB on the way.
pub const MOST_PARSED: usize = 1 << 21;
/// What is nearer the eye than this is cut off.
const NEAR: f32 = 1.0 / 1024.0;
/// How tight a shine's highlight is: the power its glint is raised to.
/// Made up.
pub const SHINE_POWER: f32 = 16.0;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Three bytes a point: red, green, blue.
    pub rgb: Vec<u8>,
    /// Polygons that put at least one point in the picture's frame.
    pub polygons: u64,
}

/// Questions about a picture: the polygons that cover the point `at`,
/// in the order they were drawn, and the polygons that show in the
/// picture when it is done.
#[derive(Default)]
pub struct Probe {
    pub at: Option<(usize, usize)>,
    pub hits: Vec<Hit>,
    pub shown: Vec<Shown>,
}

/// A polygon that shows in the finished picture: the view and the model
/// it is in, which of the model's polygons it is, its seven words,
/// whether its normal is towards the eye, and how many of the picture's
/// points are its own (the last solid thing drawn there: a see-through
/// polygon over a point does not take it).
pub struct Shown {
    pub view: u32,
    pub model: u32,
    pub polygon: usize,
    pub header: [u32; 7],
    pub faces: bool,
    /// Whether its corners go clockwise on the screen.
    pub clockwise: bool,
    pub points: usize,
}

/// A polygon over a probe's point: the view and the model it is in,
/// which of the model's polygons it is, its seven words, one over how
/// far it is there, what it would put there (None: nothing, a
/// see-through point of its texture), and whether its normal is
/// towards the eye.
pub struct Hit {
    pub view: u32,
    pub model: u32,
    pub polygon: usize,
    pub header: [u32; 7],
    pub near: f32,
    pub paint: Option<[u8; 4]>,
    pub faces: bool,
}

/// How a triangle's depth and place in the texture (a spot's numbers
/// 2, 3 and 4, each of which goes evenly over the screen) change from
/// a point to the next across and to the next down.
fn slopes([a, b, c]: [Spot; 3], area: f32) -> [[f32; 2]; 3] {
    [2, 3, 4].map(|i| {
        [
            ((b[1] - c[1]) * a[i] + (c[1] - a[1]) * b[i] + (a[1] - b[1]) * c[i]) / area,
            ((c[0] - b[0]) * a[i] + (a[0] - c[0]) * b[i] + (b[0] - a[0]) * c[i]) / area,
        ]
    })
}

/// How many sizes bigger than its long way gives a texture seen on
/// the slant is drawn with, at most: `reach`.
pub const SLANT_SIZES: u32 = 2;

/// How far a texture goes in a point of the picture, for choosing
/// which of its sizes to draw, where its place changes by `across`
/// (u, v) from a point to the next across and by `down` to the next
/// down. A point of the picture covers a patch of the texture, long
/// one way and short the other when the texture is seen on the slant:
/// it is the patch's short way, or its long way over 4
/// (`SLANT_SIZES`) if that is more. By the long way alone lettering
/// seen nearly edge-on was a smear; by the short way alone a crowd or
/// gravel seen so is grain that changes from frame to frame. (The
/// model's own rule: docs/hw/model3.md, "A texture seen on the slant".)
pub fn reach(across: [f32; 2], down: [f32; 2]) -> f32 {
    // The patch's two ways are the two stretches of the matrix whose
    // columns are `across` and `down`: their squares add up to `sum`
    // and their product is `area`.
    let sum = across[0] * across[0] + across[1] * across[1] + down[0] * down[0] + down[1] * down[1];
    let area = (across[0] * down[1] - across[1] * down[0]).abs();
    if sum.is_nan() || sum <= 0.0 {
        return 0.0;
    }
    let round = (1.0 - (2.0 * area / sum).min(1.0).powi(2)).sqrt();
    let long = (sum * 0.5 * (1.0 + round)).sqrt();
    (area / long).max(long / (1 << SLANT_SIZES) as f32)
}

/// How far in the texture (in the corners' units) the next point of
/// the picture is, as `reach` has it, where the texture is at `u`, `v`
/// and one over the depth is `near`.
fn span([near_by, u_by, v_by]: [[f32; 2]; 3], near: f32, u: f32, v: f32) -> f32 {
    let by = |k: usize| [(u_by[k] - u * near_by[k]) / near, (v_by[k] - v * near_by[k]) / near];
    reach(by(0), by(1))
}

/// One over the depth of a triangle that faces the eye squarely: its
/// corners are all as far off, and so is every point of it, to the last
/// bit. (Mixed from the corners' three it comes out a bit more or less
/// from point to point, and of two such triangles as far off as each
/// other, each had some of the points.)
fn level(a: f32, b: f32, c: f32) -> Option<f32> {
    (a == b && b == c).then_some(a)
}

/// What a triangle has at the middle of a point, if it covers it: one
/// over its depth, its place in the texture, its share of colour, its
/// glint and its `span`.
fn at_point([a, b, c]: [Spot; 3], clip: [f32; 4], (x, y): (usize, usize)) -> Option<[f32; 6]> {
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let wa = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
    let wb = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
    let wc = 1.0 - wa - wb;
    let inside = px >= clip[0] && py >= clip[1] && px < clip[2] && py < clip[3];
    (area != 0.0 && area.is_finite() && inside && wa >= 0.0 && wb >= 0.0 && wc >= 0.0).then(|| {
        let mix = |i: usize| wa * a[i] + wb * b[i] + wc * c[i];
        let near = level(a[2], b[2], c[2]).unwrap_or_else(|| mix(2));
        let (u, v) = (mix(3) / near, mix(4) / near);
        [near, u, v, mix(5) / near, mix(6) / near, span(slopes([a, b, c], area), near, u, v)]
    })
}

struct Canvas {
    /// The haze of the view being drawn (`scene::View::haze`).
    haze: Haze,
    width: usize,
    height: usize,
    rgb: Vec<u8>,
    /// One over the depth of what is at each point; 0 for nothing.
    nearness: Vec<f32>,
    /// For a probe: whose each point is, a number from 1, or 0. Empty
    /// when nobody asks.
    owner: Vec<u32>,
    /// The `Item::once` of the last such polygon to go over each point.
    once: Vec<u32>,
}

/// A corner placed before the eye: where it is, where in its polygon's
/// texture, how much of its colour it shows, and its glint (`glint`).
type Placed = [f32; 7];
/// A corner on the screen: across, down, one over its depth, and its
/// place in the texture, its share of colour and its glint, each over
/// its depth.
type Spot = [f32; 7];

/// A point of five bits each of red, green and blue under a see-through
/// bit, as red, green, blue and how solid (0 or 255).
pub fn fives(point: u16) -> [u8; 4] {
    let five = |shift: u16| ((point >> shift & 31) * 255 / 31) as u8;
    [five(10), five(5), five(0), if point & 0x8000 != 0 { 0 } else { 255 }]
}

/// A point of four bits each of red, green, blue and how solid.
pub fn fours(point: u16) -> [u8; 4] {
    [12, 8, 4, 0].map(|shift| (point >> shift & 15) as u8 * 17)
}

impl Canvas {
    /// Fill a triangle, inside `clip` (left, top, right, bottom), with
    /// what `paint` gives for a place in the texture, a share of colour,
    /// a glint and a `span`: red, green, blue and how solid, or nothing.
    /// The points it fills solid are `id`'s. `once`: an `Item::once`.
    fn triangle(
        &mut self,
        [a, b, c]: [Spot; 3],
        clip: [f32; 4],
        paint: &impl Fn(f32, f32, f32, f32, f32) -> Option<[u8; 4]>,
        id: u32,
        once: u32,
    ) -> bool {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area == 0.0 || !area.is_finite() {
            return false;
        }
        let low = |i: usize, edge: f32| a[i].min(b[i]).min(c[i]).max(edge).max(0.0) as usize;
        let high =
            |i: usize, edge: f32, most: usize| (a[i].max(b[i]).max(c[i]).min(edge).ceil().max(0.0) as usize).min(most);
        let slopes = slopes([a, b, c], area);
        let mut drawn = false;
        for y in low(1, clip[1])..high(1, clip[3], self.height) {
            for x in low(0, clip[0])..high(0, clip[2], self.width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let wa = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                let wb = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                let wc = 1.0 - wa - wb;
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                drawn = true;
                let mix = |i: usize| wa * a[i] + wb * b[i] + wc * c[i];
                let (near, at) = (level(a[2], b[2], c[2]).unwrap_or_else(|| mix(2)), y * self.width + x);
                // What is as far off as what is there goes over it.
                if near < self.nearness[at] {
                    continue;
                }
                let (u, v) = (mix(3) / near, mix(4) / near);
                let at_it = paint(u, v, mix(5) / near, mix(6) / near, span(slopes, near, u, v));
                let Some([mut red, mut green, mut blue, solid]) = at_it else {
                    continue;
                };
                // The view's haze over it.
                let haze = if self.haze.none() { 0.0 } else { self.haze.share(1.0 / near) };
                if haze > 0.0 {
                    let mixed = |c: u8, to: f32| (f32::from(c) * (1.0 - haze) + to * haze) as u8;
                    let to = self.haze.colour;
                    (red, green, blue) = (mixed(red, to[0]), mixed(green, to[1]), mixed(blue, to[2]));
                }
                let here = &mut self.rgb[3 * at..3 * at + 3];
                if solid == 255 {
                    self.nearness[at] = near;
                    here.copy_from_slice(&[red, green, blue]);
                    if let Some(owner) = self.owner.get_mut(at) {
                        *owner = id;
                    }
                } else if once == 0 || std::mem::replace(&mut self.once[at], once) != once {
                    for (h, c) in here.iter_mut().zip([red, green, blue]) {
                        *h = ((u32::from(c) * u32::from(solid) + u32::from(*h) * (255 - u32::from(solid))) / 255) as u8;
                    }
                }
            }
        }
        drawn
    }
}

/// The part of an outline where `inside` is not below 0: its corners
/// as they are, with new ones where an edge crosses to the other side
/// (`inside` is taken to go evenly along an edge). Into `kept`, emptied
/// first: a list cuts thousands of outlines, and keeps the room from
/// one to the next.
fn cut(outline: &[Placed], kept: &mut Vec<Placed>, inside: impl Fn(&Placed) -> f32) {
    kept.clear();
    for (k, p) in outline.iter().enumerate() {
        let q = &outline[(k + 1) % outline.len()];
        let (at_p, at_q) = (inside(p), inside(q));
        if at_p >= 0.0 {
            kept.push(*p);
        }
        if (at_p >= 0.0) != (at_q >= 0.0) {
            let t = at_p / (at_p - at_q);
            kept.push(std::array::from_fn(|i| p[i] + t * (q[i] - p[i])));
        }
    }
}

/// The part of an outline in front of the eye, `near` away or more (`NEAR`
/// for the game's eye), into `kept`.
fn in_front(outline: &[Placed], kept: &mut Vec<Placed>, near: f32) {
    cut(outline, kept, |p| -p[2] - near);
}

/// The part of the outline in `outline` (in front of the eye; left
/// there, with `spare` as room to work in) that is in the view or
/// within `MARGIN` views of it on any side. What is cut off is not
/// seen, and without the cut a polygon that passes close by the eye
/// has corners millions of points off the screen, where neither the
/// fill here nor a GPU's has the figures to say which points are in it:
/// `harley`'s sky, 64,000 away and wider, came out in dots with a wedge
/// missing.
fn in_sight(outline: &mut Vec<Placed>, spare: &mut Vec<Placed>, view: &View) {
    const MARGIN: f32 = 1.0;
    let sides: [(usize, f32, f32); 4] = [
        (0, view.across, view.centre[0] + MARGIN),
        (0, -view.across, 1.0 + MARGIN - view.centre[0]),
        (1, -view.down, view.centre[1] + MARGIN),
        (1, view.down, 1.0 + MARGIN - view.centre[1]),
    ];
    for (axis, by, ahead) in sides {
        if outline.len() < 3 {
            break;
        }
        // Where the corner is on the screen, less the side's place,
        // times how far ahead it is.
        if outline.iter().any(|p| by * p[axis] - ahead * p[2] < 0.0) {
            cut(outline, spare, |p| by * p[axis] - ahead * p[2]);
            std::mem::swap(outline, spare);
        }
    }
}

/// Draw out `spots`, if they are a panel that stands upright and square
/// to the eye from one side of the screen to the other, to the edges of
/// a `view` made `more` points wider on each side: the bars and fades
/// that games lay over the whole screen as polygons.
fn to_the_edges(spots: &mut [Spot], view: &View, more: f32) {
    // The screen's sides, with a point to spare for the panel's.
    let (left, right) = (view.x0 + more + 1.0, view.x0 + view.width - more - 1.0);
    if spots.len() != 4 || view.width <= 2.0 * more + 2.0 {
        return;
    }
    let near = spots[0][2];
    if spots.iter().any(|s| (s[0] > left && s[0] < right) || (s[2] - near).abs() > 1.0e-3 * near) {
        return;
    }
    let was = [spots[0], spots[1], spots[2], spots[3]];
    if was.iter().filter(|s| s[0] <= left).count() != 2 {
        return;
    }
    for k in 0..4 {
        // The other end of the edge this corner has across the screen.
        let on_left = was[k][0] <= left;
        let Some(far) = [(k + 1) % 4, (k + 3) % 4].into_iter().map(|n| was[n]).find(|s| (s[0] <= left) != on_left)
        else {
            return;
        };
        let to = if on_left { view.x0 } else { view.x0 + view.width };
        let by = (to - far[0]) / (was[k][0] - far[0]);
        if by > 1.0 {
            for (s, (was, far)) in spots[k].iter_mut().zip(was[k].iter().zip(far)) {
                *s = far + by * (was - far);
            }
        }
    }
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length > 0.0 && length.is_finite() {
        v.map(|c| c / length)
    } else {
        [0.0; 3]
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How much of its colour a point shows whose normal (placed, of any
/// length) is `normal`, by `view`'s light: what there is all round, and
/// as much of the sun as it faces, no more than the whole together. A
/// polygon's own normal is first turned towards the eye, which sees the
/// point at `at`; a corner's is taken as it is.
fn lit(normal: [f32; 3], at: Option<[f32; 3]>, view: &View) -> f32 {
    let mut n = unit(normal);
    if at.is_some_and(|at| dot(n, at) > 0.0) {
        n = n.map(|c| -c);
    }
    (view.ambient + view.sun * dot(n, unit(view.light)).max(0.0)).clamp(0.0, 1.0)
}

/// How nearly a point mirrors the light to the eye, 0 to 1: the cosine
/// of the angle between its normal (placed, of any length) and the way
/// half between the light and the eye, which sees the point at `at`.
/// `flat`: the normal is a polygon's own, and is first turned towards
/// the eye. A picture raises it to `SHINE_POWER` at each point for a
/// polygon that shines (`Item::shine`).
fn glint(normal: [f32; 3], at: [f32; 3], light: [f32; 3], flat: bool) -> f32 {
    let mut n = unit(normal);
    if flat && dot(n, at) > 0.0 {
        n = n.map(|c| -c);
    }
    let (to_light, to_eye) = (unit(light), unit(at.map(|c| -c)));
    let half = unit([0, 1, 2].map(|k| to_light[k] + to_eye[k]));
    dot(n, half).clamp(0.0, 1.0)
}

/// What a point of a texture's picture shows: red, green, blue and how
/// solid. A point of eight bits of grey that is 255 is see-through if
/// the polygon's see-through bit counts: `lostwsga`'s trees are grey
/// leaves on 255, and `harley`'s speedometer a dial on 255, and both
/// were shown on a square of their polygon's colour. So is one of four
/// bits of grey that is 15: `harley`'s railings, shop signs and gulls
/// are grey shapes on 15, and a railing by its start was a dark wall.
/// A point of four bits each whose polygon names none of them as how
/// solid (`Points::Threes`) is wholly solid: `harley`'s brick walls
/// have nothing in the low four bits, and were not there.
fn seen(t: &Texture, point: u16) -> [u8; 4] {
    match (t.points, fives(point)) {
        (Points::Fours, _) => fours(point),
        (Points::Threes, _) => {
            let [red, green, blue, _] = fours(point);
            [red, green, blue, 255]
        }
        (Points::Grey(from), _) => {
            let four = (point >> from & 15) as u8;
            let grey = four * 17;
            [grey, grey, grey, if t.cut_out && four == 15 { 0 } else { 255 }]
        }
        (Points::GreySolid(from, solid), _) => {
            let four = |from: u32| (point >> from & 15) as u8 * 17;
            let grey = four(from);
            [grey, grey, grey, four(solid)]
        }
        (Points::Grey8(from), _) => {
            let grey = (point >> from) as u8;
            [grey, grey, grey, if t.cut_out && grey == 255 { 0 } else { 255 }]
        }
        (Points::Fives, [red, green, blue, _]) if !t.cut_out => [red, green, blue, 255],
        (Points::Fives, colour) => colour,
    }
}

/// The point of a texture's size `level` (0 the full one) at `x`, `y`,
/// counted in that size's points (the texture repeats, turned round
/// every other time if it mirrors): red, green, blue and how solid.
fn point_at(d: &Device, t: &Texture, x: f32, y: f32, level: u32) -> [u8; 4] {
    let within = |at: f32, size: usize, mirror: bool| {
        let (at, size) = (at as i64, size >> level);
        let (repeat, within) = (at.div_euclid(size as i64), at.rem_euclid(size as i64) as usize);
        if mirror && repeat & 1 != 0 {
            size - 1 - within
        } else {
            within
        }
    };
    let (x, y) = ((t.x >> level) + within(x, t.width, t.mirror[0]), (t.y >> level) + within(y, t.height, t.mirror[1]));
    seen(t, d.point_of(t.sheet, level as usize, x, y))
}

/// The four points of a texture's size `level` round the place `u`,
/// `v` (in the texture's units), mixed by how near each is: red, green
/// and blue, each times how solid, and how solid. `whole`: every point
/// counts as solid, whatever its see-through bit says.
fn around(d: &Device, t: &Texture, u: f32, v: f32, level: u32, whole: bool) -> [f32; 4] {
    // A point's middle is half a point in.
    let size = (t.unit << level) as f32;
    let (u, v) = (u / size - 0.5, v / size - 0.5);
    let (left, top) = (u.floor(), v.floor());
    let (across, down) = (u - left, v - top);
    let mut sum = [0.0; 4];
    for (du, dv, part) in [
        (0.0, 0.0, (1.0 - across) * (1.0 - down)),
        (1.0, 0.0, across * (1.0 - down)),
        (0.0, 1.0, (1.0 - across) * down),
        (1.0, 1.0, across * down),
    ] {
        let [red, green, blue, solid] = point_at(d, t, left + du, top + dv, level).map(f32::from);
        let solid = if whole { 255.0 } else { solid };
        for (sum, c) in sum.iter_mut().zip([red * solid, green * solid, blue * solid, solid]) {
            *sum += c * part;
        }
    }
    sum
}

/// How many places a side `there` looks at.
const THERE_SIDE: u32 = 4;

/// Whether a texture is there at `u`, `v` as its size `level` sees it,
/// by its full size: of the full size's points under one point of
/// that size, at sixteen places four to a side, half or more are not
/// see-through.
fn there(d: &Device, t: &Texture, u: f32, v: f32, level: u32) -> bool {
    let (unit, step) = (t.unit as f32, (t.unit << level) as f32 / THERE_SIDE as f32);
    let from = (THERE_SIDE - 1) as f32 / 2.0;
    let mut solid = 0;
    for k in 0..THERE_SIDE * THERE_SIDE {
        let (across, down) = ((k % THERE_SIDE) as f32 - from, (k / THERE_SIDE) as f32 - from);
        let (x, y) = (((u + across * step) / unit).floor(), ((v + down * step) / unit).floor());
        solid += u32::from(point_at(d, t, x, y, 0)[3] != 0);
    }
    2 * solid >= THERE_SIDE * THERE_SIDE
}

/// A polygon's texture at `u`, `v` (in the texture's units; it
/// repeats, turned round every other time if it mirrors), in its size
/// `level` (0 the full one): red, green, blue and how solid. It is the
/// four points round the place mixed by how near each is, a
/// see-through one giving no colour; and where a point is either
/// there or not (the see-through bit), so is the mix, by the greater
/// part. (The mixing is the model's own: what the board does between
/// a texture's points is unknown.)
///
/// Where the see-through bit counts, a smaller size gives the colour
/// and the full size says whether the point is there (`there`). The
/// smaller sizes the games send do not all keep the bit: `lostwsga`'s
/// spray (a few dots on see-through points, nine in ten of them) has
/// it in a smaller size only where all four points it is made of
/// have, so three sizes down a quarter are see-through and four down
/// none, and by the smaller sizes a ring of spray far off was a solid
/// wall of the see-through points' colour. (A guess that fits: what
/// the board goes by is unknown.)
fn texel(d: &Device, t: &Texture, u: f32, v: f32, level: u32) -> [u8; 4] {
    let mut sum = around(d, t, u, v, level, false);
    if t.cut_out && t.points == Points::Fives && level > 0 {
        if !there(d, t, u, v, level) {
            return [0; 4];
        }
        if sum[3] <= 0.0 {
            sum = around(d, t, u, v, level, true);
        }
        let [red, green, blue, solid] = sum;
        return [red / solid + 0.5, green / solid + 0.5, blue / solid + 0.5, 255.0].map(|c| c as u8);
    }
    let [red, green, blue, solid] = sum;
    if solid <= 0.0 {
        return [0; 4];
    }
    let solid = if matches!(t.points, Points::Fives | Points::Threes | Points::Grey8(_) | Points::Grey(_)) {
        if solid >= 127.5 {
            255.0
        } else {
            0.0
        }
    } else {
        solid
    };
    [red / sum[3] + 0.5, green / sum[3] + 0.5, blue / sum[3] + 0.5, solid + 0.5].map(|c| c as u8)
}

/// A polygon as a picture draws it: the view it is in and that view's
/// rectangle (left, top, right, bottom), its corners on the screen in
/// order round it (drawn as a fan from the first), what covers it, and
/// which polygon of which model it is.
#[derive(Clone)]
pub struct Item {
    pub view: u32,
    /// Its view's layer (`scene::View::layer`): a picture draws a layer
    /// over those of lower numbers, whatever is nearer.
    pub layer: u32,
    /// Its view's haze (`scene::View::haze`).
    pub haze: Haze,
    pub clip: [f32; 4],
    /// Where its corners are in its list's (`List::spots`): each
    /// across, down, one over its depth, and its place in the texture,
    /// its share of colour and its glint, each over its depth.
    pub spots: std::ops::Range<u32>,
    pub texture: Option<Texture>,
    /// The polygon's colour, each part 0 to 1.
    pub colour: [f32; 3],
    /// How solid it is, of `scene::SOLID`.
    pub level: u32,
    /// How much it shines, 0 to 1: the share of white its highlight
    /// adds where the glint is whole.
    pub shine: f32,
    /// Not solid throughout, by its level or its texture's points:
    /// mixed with what is behind it, and drawn after the solid ones.
    pub mixed: bool,
    /// Not 0: it is see-through by its level and has no texture, and
    /// a point one such polygon has gone over, no other with the same
    /// number goes over (one of the same view, as see-through): the
    /// first drawn there has it. `vf3a`'s shadows are such polygons
    /// lying over each other, four deep in places, and mixed one over
    /// another they come out all but black. (The model's own rule:
    /// how the board mixes such polygons is unknown.)
    pub once: u32,
    pub model: u32,
    pub polygon: usize,
    pub header: [u32; 7],
    /// Its normal is towards the eye.
    pub faces: bool,
}

impl Item {
    /// One over the depth of its furthest corner (infinite with none),
    /// its corners being in `spots`.
    fn least_near(&self, spots: &[Spot]) -> f32 {
        spots[self.spots.start as usize..self.spots.end as usize].iter().map(|s| s[2]).fold(f32::INFINITY, f32::min)
    }

    /// Not solid by its texture's points alone: the polygon's own
    /// level is whole.
    fn veil(&self) -> bool {
        self.mixed && self.level >= scene::SOLID
    }
}

/// The order the models' polygons that are not solid are drawn in.
/// `starts` is where each model's begin in the list of them (and where
/// the last one's ends); `of` gives for a polygon one over the depth
/// of its furthest corner, and whether it is not solid by its
/// texture's points alone (`Item::veil`). The answer is the models'
/// ranges. They are as they came, but that the models all of whose
/// polygons are such veils change places among themselves: the one
/// that reaches furthest off is first of them, and where two reach as
/// far, the one that came first.
///
/// A polygon that is not solid is mixed over what has been drawn and
/// leaves no depth, so a further one drawn after a nearer one goes over
/// it. `fvipers2`'s foam at the head of its falls is in a view before
/// the one its river is in, a little above it, and the river, drawn
/// second, covered the foam wherever the foam's points were less than
/// wholly solid, which left it a patch with square edges. (The model's
/// own rule: in what order the board mixes such polygons is unknown.
/// Polygons not solid by their own level, shadows and glass, stay
/// where they came: `srally2`'s car lost its shadow under the dust
/// when they were put in order too.)
pub(crate) fn furthest_first(starts: &[usize], of: impl Fn(usize) -> (f32, bool)) -> Vec<(usize, usize)> {
    let mut models: Vec<(usize, usize)> = starts.windows(2).filter(|p| p[1] > p[0]).map(|p| (p[0], p[1])).collect();
    let mut veils: Vec<(f32, usize)> = models
        .iter()
        .enumerate()
        .filter(|(_, m)| (m.0..m.1).all(|k| of(k).1))
        .map(|(at, m)| ((m.0..m.1).map(|k| of(k).0).fold(f32::INFINITY, f32::min), at))
        .collect();
    let places: Vec<usize> = veils.iter().map(|v| v.1).collect();
    veils.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ranges: Vec<(usize, usize)> = veils.iter().map(|v| models[v.1]).collect();
    for (place, range) in places.into_iter().zip(ranges) {
        models[place] = range;
    }
    models
}

/// What a picture draws, in order: the views' layers from the lowest up
/// (`Item::layer`), and of each the solid polygons, then the rest
/// (`furthest_first`).
#[derive(Clone)]
pub struct List {
    pub width: usize,
    /// How many points of the width are beyond the screen's, on each
    /// side: what `list_with` was asked for.
    pub more: usize,
    pub height: usize,
    pub items: Vec<Item>,
    /// The items' corners, each item's together (`Item::spots`): one
    /// buffer for the list, not one an item.
    pub spots: Vec<[f32; 7]>,
    /// The views' backdrops (`View::backdrop`): a rectangle (left, top,
    /// right, bottom), its colour, and how much of that (to 1) is over the
    /// 2D layers behind, or black, where none of the views' polygons is;
    /// the last a point is in counts alone (`List::backdrop_over`).
    pub backdrops: Vec<([f32; 4], [f32; 3], f32)>,
}

impl List {
    /// The corners of `item`, one of this list's items.
    pub fn spots(&self, item: &Item) -> &[[f32; 7]] {
        &self.spots[item.spots.start as usize..item.spots.end as usize]
    }

    /// What is at the picture's point `x`, `y` with `behind` there and
    /// over it the backdrop of the last rectangle the point's middle is
    /// in, by its share; None for a point in none.
    pub fn backdrop_over(&self, x: usize, y: usize, behind: [u8; 3]) -> Option<[u8; 3]> {
        let (_, colour, share) = self.backdrops.iter().rev().find(|(r, ..)| inside(r, x, y))?;
        Some([0, 1, 2].map(|k| mixed(behind[k], colour[k], *share)))
    }

    /// The 2D layers behind the 3D picture (four bytes a point, `across`
    /// points wide, the picture's point `beyond` at the first) with the
    /// backdrops over them: as the picture shows them. (The player does
    /// this for every picture it draws: a line in one backdrop from end to
    /// end, as nearly all are, goes by a table of what each byte becomes.)
    pub fn under(&self, behind: &mut [u8], across: usize, beyond: isize) {
        if self.backdrops.is_empty() || across == 0 {
            return;
        }
        let table = |(_, colour, share): &([f32; 4], [f32; 3], f32)| {
            [0, 1, 2].map(|k| std::array::from_fn::<u8, 256, _>(|b| mixed(b as u8, colour[k], *share)))
        };
        let tables: Vec<[[u8; 256]; 3]> = self.backdrops.iter().map(table).collect();
        for (y, line) in behind.chunks_exact_mut(4 * across).enumerate() {
            let points = line.as_chunks_mut::<4>().0;
            let top = |x: usize| self.backdrops.iter().rposition(|(r, ..)| inside(r, x, y));
            // The last backdrop anywhere on the line, if it is all along it.
            let ends = (beyond >= 0).then(|| [beyond as usize, beyond as usize + across - 1]);
            let on_line = |r: &[f32; 4]| y as f32 + 0.5 >= r[1] && (y as f32 + 0.5) < r[3];
            let last = self.backdrops.iter().rposition(|(r, ..)| on_line(r));
            let whole = ends.zip(last).filter(|(e, n)| e.iter().all(|&x| top(x) == Some(*n)));
            match whole {
                Some((_, n)) if self.backdrops[n].2 >= 1.0 => {
                    let [r, g, b] = [0, 1, 2].map(|k| tables[n][k][0]);
                    points.fill([r, g, b, 255]);
                }
                Some((_, n)) => points.iter_mut().for_each(|p| *p = by(&tables[n], *p)),
                None => {
                    for (at, here) in points.iter_mut().enumerate() {
                        let x = at as isize + beyond;
                        if let Some(n) = usize::try_from(x).ok().and_then(top) {
                            *here = by(&tables[n], *here);
                        }
                    }
                }
            }
        }
    }
}

/// Whether the middle of the picture's point `x`, `y` is in `r` (left,
/// top, right, bottom).
fn inside(r: &[f32; 4], x: usize, y: usize) -> bool {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// `share` (0 to 1) of `colour` over `under`, rounded.
fn mixed(under: u8, colour: f32, share: f32) -> u8 {
    let under = f32::from(under);
    (under + (colour - under) * share + 0.5) as u8
}

/// A point of a layer with a backdrop's table over it: a see-through one
/// is black under it.
fn by(table: &[[u8; 256]; 3], [r, g, b, there]: [u8; 4]) -> [u8; 4] {
    let at = |k: usize, c: u8| table[k][if there == 0 { 0 } else { usize::from(c) }];
    [at(0, r), at(1, g), at(2, b), 255]
}

/// A model as a list takes it: its polygons, and the box its corners
/// are in (the least and the most of each axis, in the units placings
/// are in; None for a model of no corners).
struct Parsed {
    polygons: Vec<Polygon>,
    bounds: Option<[[f32; 3]; 2]>,
}

impl Parsed {
    fn of(models: &Models, model: u32, unit: f32) -> Parsed {
        let polygons = models.polygons(model);
        let mut bounds: Option<[[f32; 3]; 2]> = None;
        for p in polygons.iter().flat_map(|p| &p.corners).map(|c| c.place(unit)) {
            let b = bounds.get_or_insert([p, p]);
            for k in 0..3 {
                b[0][k] = b[0][k].min(p[k]);
                b[1][k] = b[1][k].max(p[k]);
            }
        }
        Parsed { polygons, bounds }
    }

    /// No point of the model placed by `placing` can be in `view`'s
    /// rectangle: the eight corners of its box are all behind the eye,
    /// or all beyond the same edge. (The edges as `View::project` puts
    /// them, with a margin for the arithmetic's rounding; what is in
    /// front of the eye and beyond an edge stays beyond it when it is
    /// cut off at `NEAR`.)
    fn out_of(&self, placing: &Placing, view: &View) -> bool {
        const MARGIN: f32 = 1.0e-3;
        let Some([low, high]) = self.bounds else { return true };
        // For each of the five sides, whether every corner is beyond it.
        let mut beyond = [true; 5];
        for corner in 0..8 {
            let pick = |k: usize| if corner >> k & 1 == 0 { low[k] } else { high[k] };
            let [x, y, z] = placing.apply([pick(0), pick(1), pick(2)]);
            let ahead = -z;
            // Across and down the view's rectangle, 0 to 1, times `ahead`.
            let (ax, ay) = (view.across * x, view.down * y);
            let (across, down) = (view.centre[0] * ahead + ax, view.centre[1] * ahead - ay);
            let slack = |a: f32, b: f32| MARGIN * (a.abs() + b.abs() + ahead.abs());
            let (sx, sy) = (slack(view.centre[0] * ahead, ax), slack(view.centre[1] * ahead, ay));
            let sides =
                [ahead < NEAR * (1.0 - MARGIN), across < -sx, across - ahead > sx, down < -sy, down - ahead > sy];
            for (b, side) in beyond.iter_mut().zip(sides) {
                // A number that is not one is beyond nothing.
                *b &= side;
            }
        }
        beyond.contains(&true)
    }
}

/// The model ROM's models as lists take them, kept from one list to the
/// next: the ROM does not change. For one set's ROM and one layout.
#[derive(Default)]
pub struct Kept(HashMap<u32, Arc<Parsed>>, usize, Written);

/// The models in the memory the games write, as the last list took
/// them, with the words each was made from: one whose words are the same
/// now is taken again without being made again. Those the last list did
/// not reach are let go.
#[derive(Default)]
struct Written {
    models: HashMap<u32, (Vec<u8>, Arc<Parsed>, u64)>,
    /// Lists made, to tell this list's models from the last's.
    lists: u64,
    /// How many items, of them not solid, and corners the last list had:
    /// room for as many is made at once.
    sizes: [usize; 3],
}

/// The words the model at `model` is read from (`Models::polygons`): to
/// its last polygon's end, and a header's length on.
fn model_words(models: &Models, model: u32) -> std::ops::Range<u32> {
    let start = model & scene::ADDRESS;
    let words = models.model(model).map_or(0, |m| m.1);
    start..start + words + scene::POLYGON_WORDS
}

/// The bytes of the words `range` (`Models::word`'s, low byte first):
/// the memory's own where they are all in it, which is to compare them
/// a whole model at a time.
fn model_bytes<'a>(models: &Models<'a>, range: std::ops::Range<u32>) -> std::borrow::Cow<'a, [u8]> {
    let (a, b) = (range.start as usize * 4, range.end as usize * 4);
    match models.written.get(a..b) {
        Some(bytes) if range.end <= scene::rom_from(models.rom).0 && range.end <= scene::ADDRESS + 1 => bytes.into(),
        _ => range.flat_map(|at| models.word(at).to_le_bytes()).collect::<Vec<u8>>().into(),
    }
}

/// The polygons the scene's views show (or the one view numbered
/// `only`), placed, lit and cut off in front of the eye, in the order a
/// picture draws them. `picture` fills them; a GPU can as well. A model
/// none of which can be in its view's rectangle is left out.
pub fn list(d: &Device, rom: Option<&[u32]>, layout: Layout, only: Option<u32>) -> List {
    list_with(&mut Kept::default(), d, rom, layout, only, 0)
}

/// `list`, with the model ROM's models `kept` from the lists before,
/// for a picture `more` points wider than the screen on each side
/// (`View::widened`).
pub fn list_with(
    kept: &mut Kept,
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    more: usize,
) -> List {
    list_seen(kept, d, rom, layout, only, more, None)
}

/// An eye other than the game's (photo mode's free camera, docs/photo-
/// mode.md): what the game's eye sees is placed again by `eye` (from the
/// game's eye's axes to the new one's, as `View::project` takes them), the
/// views see `zoom` times as close (their angles narrower), and what is
/// nearer than `near` is cut off. The views' lights turn with the
/// placings, so the light stays where it was in the scene. Every view
/// moves alike, as the Model 2 player's photo mode moves every window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub eye: Placing,
    pub zoom: f32,
    pub near: f32,
}

/// `list_with`, seen from `moved`'s eye if given.
pub fn list_seen(
    kept: &mut Kept,
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    more: usize,
    moved: Option<&Moved>,
) -> List {
    list_taking(kept, d, rom, layout, only, more, moved, None)
}

/// `list_with`, also giving back the scene as it was taken ([`Taken`]):
/// what smooth motion's in-betweens list again with other placings.
pub fn list_taken(
    kept: &mut Kept,
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    more: usize,
) -> (List, Taken) {
    let mut taken =
        Taken { views: Vec::new(), width: 0, height: 0, more, only, unit: layout.corner_unit(), models: Vec::new() };
    let list = list_taking(kept, d, rom, layout, only, more, None, Some(&mut taken));
    (list, taken)
}

/// A scene as a list took it ([`list_taken`]), with all a list of it needs
/// but the device: its views, and the models they show as the walk reached
/// them, each with its placing and its polygons. Smooth motion's
/// in-betweens (`crate::smooth`) list it again with other placings
/// ([`Taken::list`]); the 2D layers and the textures are the frame's.
pub struct Taken {
    views: Vec<View>,
    width: usize,
    height: usize,
    more: usize,
    only: Option<u32>,
    unit: f32,
    models: Vec<TakenModel>,
}

/// A model of a [`Taken`] scene: where the walk reached it, and its
/// polygons as the list took them.
pub struct TakenModel {
    pub reached: scene::Reached,
    parsed: Arc<Parsed>,
}

impl Taken {
    /// The models, in the order the walk reached them (those a list
    /// reached before it was full).
    pub fn models(&self) -> &[TakenModel] {
        &self.models
    }

    /// The list again, each model placed by `placings` (one each, in
    /// [`Taken::models`]' order; the textures' moves stay the model's
    /// own); with none, as it was taken.
    pub fn list(&self, placings: Option<&[Placing]>) -> List {
        let mut l = Lister::new(self.views.clone(), NEAR, self.more, self.unit);
        for (k, m) in self.models.iter().enumerate() {
            if l.full() == [true; 2] {
                break;
            }
            let r = &m.reached;
            let placing = match placings.and_then(|p| p.get(k)) {
                Some(p) => Placing { textures: r.placing.textures, ..*p },
                None => r.placing,
            };
            l.place(r.view, r.model, &m.parsed, &placing);
        }
        l.finish(self.width, self.height, self.only)
    }

    /// Roughly the bytes it holds of its own (its polygons are shared
    /// with the list's models kept, `Kept`).
    pub fn bytes(&self) -> usize {
        self.models.len() * std::mem::size_of::<TakenModel>() + self.views.len() * std::mem::size_of::<View>()
    }
}

/// What a list is made with while its models are placed: the views, the
/// polygons that are solid throughout, then those that are not with where
/// each model's begin, the corners, and room for a polygon's outline as
/// it is placed and cut, kept from one polygon to the next.
struct Lister {
    views: Vec<View>,
    near: f32,
    more: usize,
    unit: f32,
    items: Vec<Item>,
    mixed: Vec<Item>,
    starts: Vec<usize>,
    corners: Vec<Spot>,
    outline: Vec<Placed>,
    cut_off: Vec<Placed>,
    spare: Vec<Placed>,
}

impl Lister {
    fn new(views: Vec<View>, near: f32, more: usize, unit: f32) -> Lister {
        Lister {
            views,
            near,
            more,
            unit,
            items: Vec::new(),
            mixed: Vec::new(),
            starts: Vec::new(),
            corners: Vec::new(),
            outline: Vec::new(),
            cut_off: Vec::new(),
            spare: Vec::new(),
        }
    }

    /// Room for as many as the last list had (`Written::sizes`).
    fn reserve(&mut self, [items, mixed, corners]: [usize; 3]) {
        self.items.reserve(items);
        self.mixed.reserve(mixed);
        self.corners.reserve(corners);
    }

    /// Whether the solid polygons, and those that are not, are as many
    /// as a list holds. (`mixed` is no longer than what the list will
    /// have by then.)
    fn full(&self) -> [bool; 2] {
        [self.items.len() >= MOST_POLYGONS, self.mixed.len() >= MOST_POLYGONS]
    }

    /// The view numbered `number`, if it sees and is the one asked for.
    fn view(&self, number: u32, only: Option<u32>) -> Option<&View> {
        self.views.get(number as usize).filter(|v| v.sees() && only.is_none_or(|o| o == number))
    }

    /// The polygons of `model` (`parsed`), placed by `placing`, in view
    /// `number` (one that sees).
    fn place(&mut self, number: u32, model: u32, parsed: &Parsed, placing: &Placing) {
        let full = self.full();
        let Some(view) = self.views.get(number as usize) else { return };
        let view = *view;
        if parsed.out_of(placing, &view) {
            return;
        }
        let (near, more, unit) = (self.near, self.more, self.unit);
        let clip = [view.x0, view.y0, view.x0 + view.width, view.y0 + view.height];
        self.starts.push(self.mixed.len());
        let turn = Placing { t: [0.0; 3], ..*placing };
        for (index, polygon) in parsed.polygons.iter().enumerate() {
            let texture = polygon.texture().map(|t| t.moved(placing.textures));
            let level = polygon.solid();
            let shine = polygon.shine() as f32 / scene::MOST_SHINE as f32;
            let is_mixed = texture.is_some_and(|t| matches!(t.points, Points::Fours | Points::GreySolid(..)))
                || level < scene::SOLID;
            if polygon.hidden() || full[usize::from(is_mixed)] {
                continue;
            }
            // A polygon whose normal is away from the eye is not
            // drawn, unless it is one for both sides. A normal that
            // is side-on, or nothing, is not away.
            let flat = turn.apply(polygon.normal());
            let faces = polygon.corners.first().is_none_or(|c| dot(flat, placing.apply(c.place(unit))) <= 0.0);
            if !faces && !polygon.both_sides() {
                continue;
            }
            // The light on each corner: by the corner's own normal
            // if the polygon has them, else by the polygon's. The
            // glint only of a polygon that shines.
            self.outline.clear();
            self.outline.extend(polygon.corners.iter().map(|c| {
                let ([x, y, z], [u, v]) = (placing.apply(c.place(unit)), c.texture_at());
                let (share, glint) = if polygon.unlit() {
                    (1.0, 0.0)
                } else if polygon.smooth() {
                    let normal = turn.apply(c.normal.map(f32::from));
                    let glint = if shine > 0.0 { glint(normal, [x, y, z], view.light, false) } else { 0.0 };
                    (lit(normal, None, &view), glint)
                } else {
                    let glint = if shine > 0.0 { glint(flat, [x, y, z], view.light, true) } else { 0.0 };
                    (lit(flat, Some([x, y, z]), &view), glint)
                };
                [x, y, z, u, v, share, glint]
            }));
            in_front(&self.outline, &mut self.cut_off, near);
            in_sight(&mut self.cut_off, &mut self.spare, &view);
            let first = self.corners.len();
            self.corners.extend(self.cut_off.iter().filter_map(|p| {
                view.project([p[0], p[1], p[2]])
                    .map(|[x, y, near]| [x, y, near, p[3] * near, p[4] * near, p[5] * near, p[6] * near])
            }));
            if more > 0 {
                to_the_edges(&mut self.corners[first..], &view, more as f32);
            }
            let spots = first as u32..self.corners.len() as u32;
            if is_mixed { &mut self.mixed } else { &mut self.items }.push(Item {
                view: number,
                layer: view.layer,
                // The view's haze, as much of what depth adds as the
                // polygon takes.
                haze: view.haze.taking(polygon.haze() as f32 / scene::HAZE as f32),
                clip,
                spots,
                texture,
                colour: polygon.colour().map(|c| f32::from(c) / 255.0),
                level,
                shine,
                mixed: is_mixed,
                once: if level < scene::SOLID && texture.is_none() { (number + 1) << 6 | level } else { 0 },
                model,
                polygon: index,
                header: polygon.header,
                faces,
            });
        }
    }

    /// The list: the polygons in the order a picture draws them, and the
    /// views' backdrops.
    fn finish(self, width: usize, height: usize, only: Option<u32>) -> List {
        let Lister { views, mut items, mixed, mut starts, corners, .. } = self;
        // A model's polygons that are not solid go in whole, while there is
        // room when it is come to; those not solid by their textures alone,
        // the one that reaches furthest off first (`furthest_first`).
        starts.push(mixed.len());
        let mut mixed: Vec<Option<Item>> = mixed.into_iter().map(Some).collect();
        for (from, to) in furthest_first(&starts, |k| {
            mixed[k].as_ref().map_or((f32::INFINITY, false), |i| (i.least_near(&corners), i.veil()))
        }) {
            if items.len() >= MOST_POLYGONS {
                break;
            }
            items.extend(mixed[from..to].iter_mut().filter_map(Option::take));
        }
        // A layer's polygons together, the solid ones first, and the layers
        // from the lowest up.
        if !items.is_sorted_by_key(|i| i.layer) {
            items.sort_by_key(|i: &Item| i.layer);
        }
        // The backdrops, the views' layers from the lowest up.
        let mut seen: Vec<(u32, usize)> = (0..views.len())
            .filter(|&n| views[n].sees() && views[n].backdrop > 0.0 && only.is_none_or(|o| o as usize == n))
            .map(|n| (views[n].layer, n))
            .collect();
        seen.sort_by_key(|v| v.0);
        let backdrops = seen
            .into_iter()
            .map(|(_, n)| {
                let v = &views[n];
                ([v.x0, v.y0, v.x0 + v.width, v.y0 + v.height], v.haze.colour, v.backdrop)
            })
            .collect();
        let more = self.more;
        List { width, more, height, items, spots: corners, backdrops }
    }
}

#[allow(clippy::too_many_arguments)]
fn list_taking(
    kept: &mut Kept,
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    more: usize,
    moved: Option<&Moved>,
    mut taking: Option<&mut Taken>,
) -> List {
    let mut views: Vec<View> = scene::views(d);
    let (width, height) = size(&views);
    let width = width + 2 * more;
    views.iter_mut().for_each(|v| *v = v.widened(more as f32));
    if let Some(m) = moved {
        let turn = Placing { t: [0.0; 3], ..m.eye };
        for v in &mut views {
            (v.across, v.down) = (v.across * m.zoom, v.down * m.zoom);
            v.light = turn.apply(v.light);
        }
    }
    if let Some(t) = taking.as_deref_mut() {
        (t.views, t.width, t.height) = (views.clone(), width, height);
    }
    let near = moved.map_or(NEAR, |m| m.near.max(NEAR));
    let models = Models { written: &d.memories[3], rom };
    let rom_from = scene::rom_from(rom).0;
    // The models the game writes, for this list alone.
    let mut written: HashMap<u32, Arc<Parsed>> = HashMap::new();
    // What is kept is the ROM's, but which of its models a scene that is
    // not one leads to is anybody's guess: past the bound, start again.
    if kept.1 > MOST_PARSED {
        *kept = Kept::default();
    }
    let mut parsed_here = 0;
    let Kept(rom_kept, rom_parsed, cache) = kept;
    cache.lists += 1;
    let this_list = cache.lists;
    let mut l = Lister::new(views, near, more, layout.corner_unit());
    l.reserve(cache.sizes.map(|n| n.min(MOST_POLYGONS * 8)));
    scene::each_reached(d, layout, &mut |r: &scene::Reached| {
        let (number, model) = (r.view, r.model);
        let placing = &match moved {
            Some(m) => Placing { textures: r.placing.textures, ..m.eye.of(&r.placing) },
            None => r.placing,
        };
        if l.full() == [true; 2] || l.view(number, only).is_none() {
            return;
        }
        let in_rom = model & scene::ADDRESS >= rom_from;
        if !in_rom && !written.contains_key(&model) {
            // Made for an earlier list from the same words, it is as
            // this one would make it: taken again, and counted as made.
            if parsed_here >= MOST_PARSED {
                return;
            }
            let now = model_bytes(&models, model_words(&models, model));
            let parsed = match cache.models.get_mut(&model) {
                Some((words, parsed, list)) if **words == *now => {
                    *list = this_list;
                    parsed.clone()
                }
                _ => {
                    let parsed = Arc::new(Parsed::of(&models, model, layout.corner_unit()));
                    cache.models.insert(model, (now.into_owned(), parsed.clone(), this_list));
                    parsed
                }
            };
            parsed_here += parsed.polygons.len();
            written.insert(model, parsed);
        }
        let of = if in_rom { &mut *rom_kept } else { &mut written };
        let parsed = match of.entry(model) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(_) if parsed_here >= MOST_PARSED => return,
            Entry::Vacant(e) => {
                let parsed = Parsed::of(&models, model, layout.corner_unit());
                parsed_here += parsed.polygons.len();
                if in_rom {
                    *rom_parsed += parsed.polygons.len();
                }
                e.insert(Arc::new(parsed))
            }
        };
        if let Some(t) = taking.as_deref_mut() {
            t.models.push(TakenModel { reached: *r, parsed: parsed.clone() });
        }
        l.place(number, model, parsed, placing);
    });
    // The written models this list did not reach go.
    cache.models.retain(|_, entry| entry.2 == this_list);
    cache.sizes = [l.items.len() + l.mixed.len(), l.mixed.len(), l.corners.len()];
    l.finish(width, height, only)
}

/// A picture's size: as far as the views that see go, or the 2D
/// device's where none does.
fn size(views: &[View]) -> (usize, usize) {
    let side = |f: fn(&View) -> f32, least: usize| {
        let most = views.iter().filter(|v| v.sees()).map(f).fold(0.0, f32::max);
        if most >= 1.0 {
            (most.ceil() as usize).min(MOST_SIDE)
        } else {
            least
        }
    };
    (side(|v| v.x0 + v.width, tiles::WIDTH), side(|v| v.y0 + v.height, tiles::HEIGHT))
}

/// Draw what the scene's views show (`rom`: the model ROM's words), or
/// what the one view numbered `only` shows. With `layers`, the 2D
/// device's layers that are behind the 3D picture are drawn first and
/// those in front of it last: the screen, as far as it is understood.
pub fn picture(
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    layers: Option<&tiles::Device>,
) -> Picture {
    picture_probed(d, rom, layout, only, layers, None)
}

/// The same, noting for `probe` the polygons over its point.
pub fn picture_probed(
    d: &Device,
    rom: Option<&[u32]>,
    layout: Layout,
    only: Option<u32>,
    layers: Option<&tiles::Device>,
    mut probe: Option<&mut Probe>,
) -> Picture {
    let (width, height) = size(&scene::views(d));
    let owner = vec![0; if probe.is_some() { width * height } else { 0 }];
    let mut canvas = Canvas {
        width,
        height,
        rgb: vec![0; 3 * width * height],
        nearness: vec![0.0; width * height],
        owner,
        once: vec![0; width * height],
        haze: Haze::default(),
    };
    let lay = |front: bool, rgb: &mut [u8]| {
        for (at, here) in rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = (at % width, at / width);
            let colour = layers.filter(|_| x < tiles::WIDTH && y < tiles::HEIGHT).and_then(|t| t.colour(x, y, front));
            if let Some(colour) = colour {
                here.copy_from_slice(&colour);
            }
        }
    };
    let list = list(d, rom, layout, only);
    lay(false, &mut canvas.rgb);
    if !list.backdrops.is_empty() {
        for (at, here) in canvas.rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            if let Some(colour) = list.backdrop_over(at % width, at / width, *here) {
                *here = colour;
            }
        }
    }
    let mut polygons = 0;
    let mut layer = list.items.first().map_or(0, |i| i.layer);
    for item in &list.items {
        // A layer goes over the ones before it, however near they are.
        if item.layer != layer {
            layer = item.layer;
            canvas.nearness.fill(0.0);
        }
        canvas.haze = item.haze;
        let (texture, colour, level, shine) = (item.texture, item.colour, item.level, item.shine);
        let paint = |u: f32, v: f32, share: f32, glint: f32, span: f32| {
            let [red, green, blue, solid] =
                texture.map_or([255; 4], |t| texel(d, &t, u, v, t.level(span / t.unit as f32)));
            let solid = (u32::from(solid) * level / scene::SOLID) as u8;
            let shown = [red, green, blue].map(f32::from);
            // The highlight is white, over the colour.
            let white = if shine > 0.0 { 255.0 * shine * glint.clamp(0.0, 1.0).powf(SHINE_POWER) } else { 0.0 };
            (solid != 0).then(|| {
                [
                    (shown[0] * colour[0] * share + white) as u8,
                    (shown[1] * colour[1] * share + white) as u8,
                    (shown[2] * colour[2] * share + white) as u8,
                    solid,
                ]
            })
        };
        let spots = list.spots(item);
        let round: f32 = (1..spots.len().saturating_sub(1))
            .map(|k| {
                let (a, b, c) = (spots[0], spots[k], spots[k + 1]);
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            })
            .sum();
        let clockwise = round > 0.0;
        let (number, model, index, header, faces) = (item.view, item.model, item.polygon, item.header, item.faces);
        let id = probe.as_deref_mut().map_or(0, |probe| {
            probe.shown.push(Shown { view: number, model, polygon: index, header, faces, clockwise, points: 0 });
            probe.shown.len() as u32
        });
        let mut drawn = false;
        for k in 1..spots.len().saturating_sub(1) {
            let corners = [spots[0], spots[k], spots[k + 1]];
            if let Some(probe) = probe.as_deref_mut() {
                let at = probe.at.and_then(|at| at_point(corners, item.clip, at));
                if let Some([near, u, v, share, glint, span]) = at {
                    let paint = paint(u, v, share, glint, span);
                    probe.hits.push(Hit { view: number, model, polygon: index, header, near, paint, faces });
                }
            }
            drawn |= canvas.triangle(corners, item.clip, &paint, id, item.once);
        }
        polygons += u64::from(drawn);
    }
    lay(true, &mut canvas.rgb);
    if let Some(probe) = probe {
        for &id in canvas.owner.iter().filter(|&&id| id != 0) {
            probe.shown[id as usize - 1].points += 1;
        }
        probe.shown.retain(|s| s.points != 0);
    }
    Picture { width, height, rgb: canvas.rgb, polygons }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glint is whole where the normal is half way between the light
    /// and the eye, falls off away from it, and is nothing from behind;
    /// a polygon's own normal is turned to the eye first.
    #[test]
    fn a_glint_is_whole_where_the_light_mirrors_to_the_eye() {
        // The eye looks along -z at a point straight ahead; the light
        // is up and behind the eye, so the mirror's normal leans up.
        let (at, light) = ([0.0, 0.0, -10.0], [0.0, 1.0, 1.0]);
        let half = unit([0.0, light[1] / 2.0_f32.sqrt(), light[2] / 2.0_f32.sqrt() + 1.0]);
        assert!((glint(half, at, light, false) - 1.0).abs() < 1e-6);
        assert!((glint(half.map(|c| 5.0 * c), at, light, false) - 1.0).abs() < 1e-6, "any length");
        let towards_eye = glint([0.0, 0.0, 1.0], at, light, false);
        assert!(towards_eye > 0.5 && towards_eye < 0.99, "{towards_eye}");
        assert_eq!(glint(half.map(|c| -c), at, light, false), 0.0);
        assert!((glint(half.map(|c| -c), at, light, true) - 1.0).abs() < 1e-6, "a flat normal turns round");
        assert_eq!(glint([0.0; 3], at, light, false), 0.0);
    }

    /// A view of the whole screen straight ahead, the light behind the
    /// eye.
    fn looking() -> View {
        View {
            at: 0,
            x0: 0.0,
            y0: 0.0,
            width: 496.0,
            height: 384.0,
            across: 0.5,
            down: 0.5,
            centre: [0.5, 0.5],
            light: [0.0, 0.0, 1.0],
            ambient: 0.5,
            sun: 0.5,
            layer: 0,
            haze: Haze::default(),
            backdrop: 0.0,
        }
    }

    /// The light on a point is what there is all round and as much of
    /// the sun as it faces, no more than the whole of its colour.
    #[test]
    fn the_light_is_what_is_all_round_and_the_sun_up_to_the_whole() {
        let view = |ambient, sun| View { light: [0.0, 3.0, 4.0], ambient, sun, ..looking() };
        let (facing, half, away) = ([0.0, 6.0, 8.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]);
        let near = |got: f32, want: f32| assert!((got - want).abs() < 1e-6, "{got} for {want}");
        near(lit(facing, None, &view(0.2, 0.5)), 0.7);
        near(lit(half, None, &view(0.2, 0.5)), 0.6);
        near(lit(away, None, &view(0.2, 0.5)), 0.2);
        near(lit(facing, None, &view(0.7, 1.0)), 1.0);
        near(lit(away, Some([0.0, -1.0, -10.0]), &view(0.2, 0.5)), 0.5);
        near(lit(facing, None, &view(0.0, 0.0)), 0.0);
    }

    /// How much a polygon shines is in four bits of its first word.
    #[test]
    fn a_polygons_shine_is_four_bits_of_word_0() {
        let with = |word: u32| Polygon { header: [word, 0, 0, 0, 0, 0, 0], corners: Vec::new() }.shine();
        assert_eq!(with(0xfc00_00c6), scene::MOST_SHINE);
        assert_eq!(with(0x8000_00c6), 0, "srally2's road");
        assert_eq!(with(0x4400_0080), 1);
        assert_eq!(with(0x03ff_ffff), 0);
    }

    /// With bits 27 to 30 of word 6 all set a colour counts sixteenths
    /// (`dirtdvls`'s course: `0x101010`, word 6 `0x7F80_8460`).
    #[test]
    fn a_colour_counts_sixteenths_with_bits_27_to_30_of_word_6() {
        let with = |w4: u32, w6: u32| Polygon { header: [0, 2, 0, 0, w4, 0, w6], corners: Vec::new() }.colour();
        assert_eq!(with(0x1010_10e0, 0x7f80_8460), [255; 3]);
        assert_eq!(with(0x0e0f_1100, 0x7f80_8460), [224, 240, 255], "held to the whole");
        assert_eq!(with(0x0807_0500, 0x7880_8000), [128, 112, 80]);
        assert_eq!(with(0x1010_10e0, 0x0480_8460), [16; 3], "not without them");
        assert_eq!(with(0xc1c1_c100, 0x1080_8400), [193; 3], "nor with some of them (`harley`)");
    }

    /// A view's backdrop is where the middle of a point is in its
    /// rectangle, over the 2D layers behind by its share, the last view's
    /// alone where two are: a whole one hides them (`bass` under water).
    #[test]
    fn a_backdrop_goes_over_the_layers_behind_by_its_share() {
        let list = List {
            width: 8,
            more: 0,
            height: 2,
            items: Vec::new(),
            spots: Vec::new(),
            backdrops: vec![
                ([0.0, 0.0, 8.0, 2.0], [0.0, 180.0, 130.0], 1.0),
                ([2.4, 0.0, 4.6, 1.0], [200.0, 80.0, 30.0], 0.5),
            ],
        };
        let sky = [250, 160, 70];
        assert_eq!(list.backdrop_over(0, 1, sky), Some([0, 180, 130]));
        assert_eq!([2, 3, 4].map(|x| list.backdrop_over(x, 0, sky)), [Some([225, 120, 50]); 3]);
        assert_eq!([1, 5].map(|x| list.backdrop_over(x, 0, sky)), [Some([0, 180, 130]); 2]);
        assert_eq!(list.backdrop_over(8, 0, sky), None);
        // A layer three points wide, the picture's point 1 at its first;
        // what is see-through there counts as black.
        let half = List { backdrops: vec![([0.0, 0.0, 8.0, 2.0], [200.0, 80.0, 30.0], 0.5)], ..list };
        let mut behind = vec![9, 9, 9, 0, 100, 20, 10, 255, 0, 0, 0, 0];
        half.under(&mut behind, 3, 1);
        assert_eq!(behind, [100, 40, 15, 255, 150, 50, 20, 255, 100, 40, 15, 255]);
        // Line by line it is as point by point, a backdrop along part of
        // the line, one over another, and the picture's edge before it.
        let whole = ([0.0, 0.0, 8.0, 2.0], [7.0, 180.0, 130.0], 1.0);
        let part = ([2.4, 0.0, 4.6, 1.0], [200.0, 80.0, 30.0], 0.3);
        let below = ([0.0, 1.0, 8.0, 2.0], [9.0, 90.0, 255.0], 0.6);
        for backdrops in [vec![whole], vec![below], vec![whole, part], vec![part, whole], vec![whole, part, below]] {
            let list = List { backdrops, ..half.clone() };
            for beyond in [0isize, 2, -2] {
                let layer: Vec<u8> =
                    (0..4 * 6 * 2).map(|k| if k % 20 == 3 { 0 } else { (k * 37 + 11) as u8 }).collect();
                let mut lines = layer.clone();
                list.under(&mut lines, 6, beyond);
                for (at, (got, was)) in lines.as_chunks::<4>().0.iter().zip(layer.as_chunks::<4>().0).enumerate() {
                    let (x, y) = ((at % 6) as isize + beyond, at / 6);
                    let under = if was[3] == 0 { [0; 3] } else { [was[0], was[1], was[2]] };
                    let want = usize::try_from(x).ok().and_then(|x| list.backdrop_over(x, y, under));
                    assert_eq!(*got, want.map_or(*was, |[r, g, b]| [r, g, b, 255]), "{x} {y} {beyond}");
                }
            }
        }
    }

    /// See-through polygons with the same `Item::once` go over a point
    /// once between them; others each time.
    #[test]
    fn polygons_that_go_over_a_point_once_do_not_darken_it_twice() {
        let mut canvas = Canvas {
            width: 4,
            height: 4,
            rgb: vec![200; 48],
            nearness: vec![0.0; 16],
            owner: Vec::new(),
            once: vec![0; 16],
            haze: Haze::default(),
        };
        let corner = |x: f32, y: f32| [x, y, 1.0, 0.0, 0.0, 0.0, 0.0];
        let over = [corner(0.0, 0.0), corner(8.0, 0.0), corner(0.0, 8.0)];
        let half = |_: f32, _: f32, _: f32, _: f32, _: f32| Some([0, 0, 0, 127]);
        let clip = [0.0, 0.0, 4.0, 4.0];
        for (once, shows) in [(65, 100), (65, 100), (66, 50), (0, 25), (0, 12), (66, 12), (65, 6)] {
            assert!(canvas.triangle(over, clip, &half, 0, once));
            assert_eq!(canvas.rgb[0], shows, "after one with {once}");
        }
    }

    /// Of two solid polygons as far off as each other, the one drawn
    /// second shows, at every point of it: `vs2`'s gauge is a bar on a
    /// black box, both squarely before the eye and 8,175.5 away. One
    /// further off than what is there does not show.
    #[test]
    fn a_polygon_as_far_off_as_what_is_there_goes_over_it() {
        let (width, height) = (64, 16);
        let mut canvas = Canvas {
            width,
            height,
            rgb: vec![9; 3 * width * height],
            nearness: vec![0.0; width * height],
            owner: Vec::new(),
            once: vec![0; width * height],
            haze: Haze::default(),
        };
        let near = 1.0 / 8175.464;
        let corner = |x: f32, y: f32, near: f32| [x, y, near, 0.0, 0.0, 0.0, 0.0];
        let box_of = |x0: f32, y0: f32, x1: f32, y1: f32, near: f32| {
            let c = [corner(x0, y0, near), corner(x1, y0, near), corner(x1, y1, near), corner(x0, y1, near)];
            [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        };
        let clip = [0.0, 0.0, width as f32, height as f32];
        let fill = |canvas: &mut Canvas, corners: [[Spot; 3]; 2], grey: u8| {
            let paint = move |_: f32, _: f32, _: f32, _: f32, _: f32| Some([grey, grey, grey, 255]);
            for half in corners {
                canvas.triangle(half, clip, &paint, 0, 0);
            }
        };
        fill(&mut canvas, box_of(0.3, 0.2, 63.7, 15.9, near), 0);
        fill(&mut canvas, box_of(2.1, 2.3, 38.6, 13.8, near), 200);
        fill(&mut canvas, box_of(20.0, 0.0, 30.0, 16.0, near * 0.999), 77);
        for y in 0..height {
            for x in 0..width {
                let bar = (2..39).contains(&x) && (2..14).contains(&y);
                let inside = (3..38).contains(&x) && (3..13).contains(&y);
                let here = canvas.rgb[3 * (y * width + x)];
                if inside {
                    assert_eq!(here, 200, "the bar at {x}, {y}");
                } else if !bar {
                    assert_ne!(here, 200, "no bar at {x}, {y}");
                }
                assert_ne!(here, 77, "what is further off at {x}, {y}");
            }
        }
        assert_eq!(level(near, near, near), Some(near));
        assert_eq!(level(near, near, near * 0.999), None);
    }

    /// A texture is drawn with the size of it whose points are nearest
    /// the picture's, down to its smallest.
    /// A polygon that passes close by the eye is cut to the view and
    /// a margin round it, what is left keeping its place on the screen
    /// and in the texture; one that is in sight is left as it is.
    #[test]
    fn a_polygon_is_cut_to_a_margin_round_its_view() {
        let view = looking();
        // A floor two units under the eye, from just ahead of it to
        // 1,000 off, the texture's place going with the distance.
        let corner = |x: f32, ahead: f32| [x, -2.0, -ahead, ahead, x, 1.0, 0.0];
        let floor = vec![corner(-1000.0, 0.01), corner(1000.0, 0.01), corner(1000.0, 1000.0), corner(-1000.0, 1000.0)];
        let on_screen = |p: &Placed| view.project([p[0], p[1], p[2]]).unwrap();
        assert!(floor.iter().any(|p| on_screen(p)[1] > 30_000.0), "uncut, it is far off the screen");
        let cut_to_view = |outline: &[Placed]| {
            let (mut kept, mut spare) = (Vec::new(), Vec::new());
            in_front(outline, &mut kept, NEAR);
            in_sight(&mut kept, &mut spare, &view);
            kept
        };
        let kept = cut_to_view(&floor);
        assert!(kept.len() >= 4);
        for p in &kept {
            let [x, y, _] = on_screen(p);
            assert!((-497.0..=993.0).contains(&x) && (-385.0..=769.0).contains(&y), "{x}, {y}");
            assert!((p[1] + 2.0).abs() < 1e-3 && (p[3] + p[2]).abs() < 1e-2, "still on the floor: {p:?}");
        }
        let seen = vec![corner(-1.0, 4.0), corner(1.0, 4.0), corner(1.0, 8.0)];
        assert_eq!(cut_to_view(&seen), seen);
        let behind = vec![corner(-1.0, -4.0), corner(1.0, -4.0), corner(1.0, -8.0)];
        assert!(cut_to_view(&behind).is_empty());
    }

    #[test]
    fn four_bits_each_are_wholly_solid_where_the_polygon_names_no_bits_for_it() {
        let t = |points| Texture {
            sheet: 0,
            x: 0,
            y: 0,
            width: 32,
            height: 32,
            unit: 8,
            points,
            mirror: [false; 2],
            cut_out: false,
        };
        // `harley`'s brick: a colour over nothing.
        assert_eq!(seen(&t(Points::Threes), 0xfdb0), [255, 221, 187, 255]);
        assert_eq!(seen(&t(Points::Fours), 0xfdb0), [255, 221, 187, 0], "named, nothing is nothing");
        assert_eq!(seen(&t(Points::Fours), 0xfdb9), [255, 221, 187, 153]);
        assert_eq!(seen(&t(Points::Threes), 0xfdb9), [255, 221, 187, 255]);
    }

    #[test]
    fn a_grey_point_of_all_ones_is_see_through_where_the_bit_counts() {
        let t = |points, cut_out| Texture {
            sheet: 0,
            x: 0,
            y: 0,
            width: 32,
            height: 32,
            unit: 8,
            points,
            mirror: [false; 2],
            cut_out,
        };
        assert_eq!(seen(&t(Points::Grey8(0), true), 0x12ff), [255, 255, 255, 0]);
        assert_eq!(seen(&t(Points::Grey8(0), true), 0xfffe), [254, 254, 254, 255]);
        assert_eq!(seen(&t(Points::Grey8(8), true), 0xff12), [255, 255, 255, 0]);
        assert_eq!(seen(&t(Points::Grey8(0), false), 0x12ff), [255; 4], "not without the bit");
        // Four bits of grey with another four how solid.
        assert_eq!(seen(&t(Points::GreySolid(0, 4), false), 0x12b6), [102, 102, 102, 187]);
        assert_eq!(seen(&t(Points::GreySolid(12, 8), false), 0x0c34), [0, 0, 0, 204]);
        assert_eq!(seen(&t(Points::GreySolid(8, 12), false), 0x5f34), [255, 255, 255, 85]);
        assert_eq!(seen(&t(Points::Grey(0), false), 0x12b6), [102, 102, 102, 255]);
        // Four bits of grey that are 15, where the bit counts
        // (`harley`'s railings and shop signs): in the four bits the
        // code names, and not without the bit.
        assert_eq!(seen(&t(Points::Grey(0), true), 0x123f), [255, 255, 255, 0]);
        assert_eq!(seen(&t(Points::Grey(4), true), 0x12f3), [255, 255, 255, 0]);
        assert_eq!(seen(&t(Points::Grey(4), true), 0x12ef), [238, 238, 238, 255]);
        assert_eq!(seen(&t(Points::Grey(0), false), 0x123f), [255; 4], "not without the bit");
        // Between a point of 15 and one of 6 the picture is there or
        // not, by the greater part, and where it is there it is the 6's
        // grey: the 15 gives it no white.
        let rail = t(Points::Grey(0), true);
        let mut d = Device::default();
        for (x, y) in (0..32 * 32).map(|at| (at % 32, at / 32)) {
            d.put(0, 0, x, y, if x < 16 { 0x000f } else { 0x0006 });
        }
        let at = |x: f32| texel(&d, &rail, 8.0 * x, 8.0 * 8.5, 0);
        assert_eq!([at(8.5)[3], at(15.9)[3]], [0, 0]);
        assert_eq!([at(16.1), at(20.5)], [[102, 102, 102, 255]; 2]);
    }

    #[test]
    fn a_texture_far_off_is_drawn_with_a_smaller_size() {
        let t = Texture {
            sheet: 0,
            x: 64,
            y: 0,
            width: 64,
            height: 32,
            unit: 8,
            points: Points::Fives,
            mirror: [false; 2],
            cut_out: true,
        };
        assert_eq!(t.smallest(), 4, "32 down to 2");
        assert_eq!([0.5, 1.0, 1.4, 1.5, 2.9, 3.0, 100.0].map(|span| t.level(span)), [0, 0, 0, 1, 2, 2, 4]);
        // A triangle flat on to the eye, 8 points of the picture a side,
        // with 64 of the texture's units across it and 32 down.
        let span = slopes(
            [
                [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
                [8.0, 0.0, 1.0, 64.0, 0.0, 0.0, 0.0],
                [0.0, 8.0, 1.0, 0.0, 32.0, 0.0, 0.0],
            ],
            64.0,
        );
        assert_eq!(span, [[0.0, 0.0], [8.0, 0.0], [0.0, 4.0]]);
        let flat_on = super::span(span, 1.0, 3.0, 5.0);
        assert!((flat_on - 4.0).abs() < 1e-5, "flat on, the shorter of across and down: {flat_on}");
    }

    /// A texture seen on the slant is drawn with the size its short
    /// way gives, and no more than two sizes bigger than its long way
    /// gives; which way it lies on the screen makes no difference.
    #[test]
    fn a_texture_on_the_slant_goes_by_its_short_way() {
        let near = |a: f32, b: f32| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
        // Flat on: both ways the same.
        assert!(near(reach([3.0, 0.0], [0.0, 3.0]), 3.0));
        // A banner seen at an angle: 3 one way, 1 the other. The short.
        assert!(near(reach([3.0, 0.0], [0.0, 1.0]), 1.0));
        assert!(near(reach([0.0, 1.0], [3.0, 0.0]), 1.0));
        // Nearly edge-on: 40 and 2. The long over 4.
        assert!(near(reach([40.0, 0.0], [0.0, 2.0]), 10.0));
        // Where it stops being the short way: at 4 to 1.
        assert!(near(reach([8.0, 0.0], [0.0, 2.0]), 2.0));
        assert!(near(reach([8.4, 0.0], [0.0, 2.0]), 2.1));
        // Turned on the screen by any angle, the same. (By the further
        // of across and down its size changed as it turned.)
        for turn in [0.3_f32, 0.785, 1.2, 2.0] {
            let (s, c) = turn.sin_cos();
            assert!(near(reach([3.0 * c, 3.0 * s], [-s, c]), 1.0), "{turn}");
            assert!(near(reach([3.0 * c, -s], [3.0 * s, c]), 1.0), "{turn}");
            assert!(near(reach([40.0 * c, 40.0 * s], [-2.0 * s, 2.0 * c]), 10.0), "{turn}");
        }
        // A texture that does not change one way across the screen, or
        // at all; and steps too big to square.
        assert!(near(reach([8.0, 0.0], [0.0, 0.0]), 2.0));
        assert!(near(reach([6.0, 8.0], [3.0, 4.0]), 125.0_f32.sqrt() / 4.0));
        assert_eq!(reach([0.0, 0.0], [0.0, 0.0]), 0.0);
        assert_eq!(reach([f32::NAN, 0.0], [0.0, 1.0]), 0.0);
        assert!(near(reach([1.0e15, 0.0], [0.0, 1.0e15]), 1.0e15));
        // The size it gives a texture of 64 by 32 points, 8 units a
        // point: a banner 6 points a point along and 1.2 up is drawn
        // with its size 1 (6 over 4), not its 3.
        let t = Texture {
            sheet: 0,
            x: 0,
            y: 0,
            width: 64,
            height: 32,
            unit: 8,
            points: Points::Fives,
            mirror: [false; 2],
            cut_out: false,
        };
        assert_eq!(t.level(reach([48.0, 0.0], [0.0, 9.6]) / 8.0), 1);
        assert_eq!(t.level(48.0 / 8.0), 3);
        assert_eq!(t.level(reach([16.0, 0.0], [0.0, 9.6]) / 8.0), 0);
    }

    /// `lostwsga`'s spray: dots on see-through points, whose smaller
    /// sizes are not see-through wherever one of the four points they
    /// are made of is not.
    #[test]
    fn the_full_size_says_where_a_smaller_size_is_see_through() {
        let t = Texture {
            sheet: 1,
            x: 64,
            y: 32,
            width: 32,
            height: 32,
            unit: 8,
            points: Points::Fives,
            mirror: [false; 2],
            cut_out: true,
        };
        // Its left half white but for a see-through point in every
        // four, its right half see-through pale blue but for a white
        // dot in every sixteen; the smaller sizes solid all over, a mix.
        let (clear, white, mix) = (0xcfdf, 0x7fff, 0x4bbe);
        let mut d = Device::default();
        for (x, y) in (0..32 * 32).map(|at| (at % 32, at / 32)) {
            let gap = x % 2 == 0 && y % 2 == 0;
            let dot = x % 4 == 1 && y % 4 == 1;
            d.put(1, 0, 64 + x, 32 + y, if (x < 16 && !gap) || (x >= 16 && dot) { white } else { clear });
        }
        for at in 0..16 * 16 {
            d.put(1, 1, 32 + at % 16, 16 + at / 16, mix);
        }
        for at in 0..8 * 8 {
            d.put(1, 2, 16 + at % 8, 8 + at / 8, mix);
        }
        // The full size as it is: a gap, a dot.
        let middle = |x: f32, y: f32| (8.0 * (x + 0.5), 8.0 * (y + 0.5));
        assert_eq!(texel(&d, &t, middle(4.0, 4.0).0, middle(4.0, 4.0).1, 0), [0; 4]);
        assert_eq!(texel(&d, &t, middle(21.0, 5.0).0, middle(21.0, 5.0).1, 0), [255; 4]);
        // A smaller size is there on the left, in its own colour, and
        // not on the right, though its points say solid.
        let ((u, v), (far_u, far_v)) = ((8.0 * 8.0, 8.0 * 16.0), (8.0 * 24.0, 8.0 * 16.0));
        for level in [1, 2] {
            assert_eq!(texel(&d, &t, u, v, level), fives(mix), "size {level}");
            assert_eq!(texel(&d, &t, far_u, far_v, level), [0; 4], "size {level}");
            assert!(there(&d, &t, u, v, level) && !there(&d, &t, far_u, far_v, level));
        }
        // Where a smaller size is see-through and the full one is not,
        // the smaller one's colour as it is.
        for at in 0..16 * 16 {
            d.put(1, 1, 32 + at % 16, 16 + at / 16, clear);
        }
        let [red, green, blue, _] = fives(clear);
        assert_eq!(texel(&d, &t, u, v, 1), [red, green, blue, 255]);
        // Without the bit counting, the smaller size as it is.
        let plain = Texture { cut_out: false, ..t };
        assert_eq!(texel(&d, &plain, far_u, far_v, 2), fives(mix));
    }

    /// A model is left out of a list only when its box is wholly behind
    /// the eye or wholly beyond one edge of its view.
    #[test]
    fn a_model_outside_its_view_is_left_out() {
        let view = View {
            at: 0,
            x0: 0.0,
            y0: 0.0,
            width: 496.0,
            height: 384.0,
            across: 0.5,
            down: 0.5,
            centre: [0.5, 0.5],
            light: [0.0; 3],
            ambient: 1.0,
            sun: 0.0,
            layer: 0,
            haze: Haze::default(),
            backdrop: 0.0,
        };
        let boxed = |low: [f32; 3], high: [f32; 3]| Parsed { polygons: Vec::new(), bounds: Some([low, high]) };
        let ahead = boxed([-1.0, -1.0, -11.0], [1.0, 1.0, -9.0]);
        assert!(!ahead.out_of(&Placing::NONE, &view));
        // The view sees as far to a side as ahead: 10 ahead, 10 across.
        for (to, out) in [(8.0, false), (10.5, false), (13.0, true), (-13.0, true)] {
            assert_eq!(ahead.out_of(&Placing::offset([to, 0.0, 0.0]), &view), out, "{to} across");
            assert_eq!(ahead.out_of(&Placing::offset([0.0, to, 0.0]), &view), out, "{to} up");
        }
        // Behind the eye; and across it, which is not out.
        assert!(ahead.out_of(&Placing::offset([0.0, 0.0, 20.0]), &view));
        assert!(!ahead.out_of(&Placing::offset([0.0, 0.0, 10.0]), &view));
        // Beyond two edges, but no one of them: kept.
        assert!(!boxed([-30.0, -1.0, -11.0], [30.0, 1.0, -9.0]).out_of(&Placing::NONE, &view));
        assert!(!boxed([f32::NAN; 3], [f32::NAN; 3]).out_of(&Placing::NONE, &view));
        assert!(Parsed { polygons: Vec::new(), bounds: None }.out_of(&Placing::NONE, &view));
    }
}
