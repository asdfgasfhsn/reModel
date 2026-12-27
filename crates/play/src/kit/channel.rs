//! The inside of the Channels place (docs/ui-kit.md, "Channels"): the chosen
//! game's picture in a clean screen, lit round by its own edges, the games
//! either side as standing posters in the grid's perspective, and the title
//! block under it. Moving hands over: the screen narrows into its poster
//! while the next swings round to face the front, both at once, retargeting
//! from wherever they are. The launcher says what is there ([`Channel`]);
//! this draws it and reports the mouse as presses.
//!
//! Light is added with egui's own premultiplied blending (a colour with no
//! alpha adds), from a small copy of the picture, so the picture itself is
//! never tinted or covered.

use crate::look::{pal, variants};
use std::sync::Arc;

use super::grid;
use super::log::{Log, Role};
use super::motion::{self, Pace, Value};
use super::pen::{self, look, At, Face, Pen};
use crate::drawing::Drawing;
use crate::launcher::Nav;
use egui::{pos2, vec2, Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, TextureId, Ui};

/// The screen under the header, design points.
const SCREEN_TOP: f32 = 28.0;
const SCREEN_H: f32 = 372.0;
/// The pane's width over its height from which two posters stand at a side
/// (16:9 has two, 16:10 and 4:3 one).
const TWO_A_SIDE: f32 = 1.9;
const THREE_A_SIDE: f32 = 2.4;
/// A standing poster: height, brightness, turn (degrees), gap before it.
const PLACES: [(f32, f32, f32, f32); 3] =
    [(260.0, 0.66, 30.0, 30.0), (200.0, 0.42, 38.0, 6.0), (155.0, 0.26, 44.0, 6.0)];
/// The eye's distance from the posters, design points.
const EYE: f32 = 1100.0;
/// Presses closer together than this shorten every move.
const FLICK: f64 = 0.26;
/// The picture opens from a bright line over this.
const TUNE: f64 = 0.3;
/// The cabinet drawing draws itself in over this.
const DRAW_IN: f64 = 0.55;

/// A game of the row.
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// The set its pictures are of (the chosen version's).
    pub set: &'static str,
    pub title: String,
    /// Its poster (2:3) without and with the title lettered on (the same
    /// for a player's own cover), and a small blurred copy.
    pub poster: Option<TextureId>,
    pub titled: Option<TextureId>,
    pub blur: Option<TextureId>,
    /// The poster is the stand-in every game without one gets: the title is
    /// written on it.
    pub stand_in: bool,
}

/// The live preview: its texture, the picture's part of it, and the small
/// copy its light comes from.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub set: &'static str,
    pub texture: TextureId,
    pub uv: Rect,
    pub alpha: f32,
    pub light: Option<TextureId>,
}

/// Right of the title.
#[derive(Clone, Debug, Default)]
pub struct LeftOff {
    /// "You left off 2 hours ago", "Not played yet".
    pub head: String,
    /// Never played, with nothing saved: the channel says nothing of it (a
    /// game's page still shows `head`).
    pub unplayed: bool,
    /// "Today 14:02 · Rev A".
    pub line: String,
    /// The save's own picture.
    pub picture: Option<TextureId>,
}

/// The preview window's own picture, and the game it is of.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub set: &'static str,
    pub texture: TextureId,
}

/// The label of a window that will get no picture, at its foot's left, beside
/// the poster.
pub(super) fn no_preview_label(log: &mut Log, ui: &mut Ui, s: f32, window: Rect) {
    let _sheet = crate::look::printed().then(crate::look::sheet);
    let p = ui.painter().clone();
    let mut pen = Pen::new(ui, s, log);
    let job = pen.job("No preview", look(13.0, Face::Semi, pal().text));
    let g = pen.wrapped(job, window.width(), 1);
    let pad = vec2(7.0, 5.0) * s;
    let size = g.size() + pad * 2.0;
    let r = Rect::from_min_size(pos2(window.left() + 8.0 * s, window.bottom() - 8.0 * s - size.y), size);
    p.rect_filled(r, 2.0 * s, pal().panel);
    p.rect_stroke(r, 2.0 * s, Stroke::new(1.0 * s, pal().screen_edge), egui::StrokeKind::Inside);
    pen.put(g, r.min + pad, Role::Other, 13.0, window);
}

/// Where the window's size on screen is kept for whoever draws it.
pub fn window_size_id() -> Id {
    Id::unique("preview-window-size")
}

#[derive(Clone, Debug, Default)]
pub struct Channel {
    /// The picture's width over its height.
    pub aspect: f32,
    pub live: Option<Live>,
    /// The picture of the game just left, going from its screen.
    pub gone: Option<Live>,
    /// The chosen game's window while its preview is on the way, drawn whole
    /// elsewhere (`preview_window`): it stands for the poster and the picture.
    pub window: Option<Window>,
    /// The chosen game has no preview.
    pub no_preview: bool,
    /// The row: how many places from the chosen game, and what stands there.
    pub row: Vec<(i32, Item)>,
    /// Counts the steps along the row, so a step can be told from a jump.
    pub turn: i64,
    /// How far getting the first preview ready is.
    pub progress: Option<f32>,
    pub title: String,
    /// "Model 2 · 1994 · Racing · Wheel and pedals".
    pub facts: String,
    /// What is being waited for, or what is wrong; after the facts.
    pub state: String,
    pub left_off: Option<LeftOff>,
    /// "1 of 3" and the version's name.
    pub version: Option<(String, String)>,
    pub drawing: Option<Arc<Drawing>>,
    /// The header's and title's opacity, which the title block here leaves
    /// alone: nothing of it lies over the picture.
    pub shown: f32,
    /// The chosen picture is elsewhere, on its way here: its screen stands
    /// empty.
    pub away: bool,
}

/// What the row keeps between frames.
#[derive(Clone, Default)]
struct Row {
    started: bool,
    turn: i64,
    /// How many places the row still has to travel.
    lag: Value,
    turned_at: f64,
    /// Under reduced motion: the new screen's fade.
    fresh: Value,
    /// The set whose picture is up, and since when.
    tuned: Option<(&'static str, f64)>,
    /// The game at the middle, and since when.
    arrived: (&'static str, f64),
}

impl Row {
    fn update(&mut self, c: &Channel, now: f64, reduced: bool) {
        let by = c.turn - self.turn;
        let set = c.row.iter().find(|r| r.0 == 0).map_or("", |r| r.1.set);
        if !self.started {
            (self.started, self.turn) = (true, c.turn);
            self.fresh.jump(1.0);
            self.arrived = (set, now);
        } else if by != 0 {
            self.turn = c.turn;
            if reduced {
                self.lag.jump(0.0);
                self.fresh.jump(0.0);
                self.fresh.fade(1.0, Pace::Quick, now, true);
            } else {
                let pace = if now - self.turned_at < FLICK { Pace::Flick } else { Pace::Scene };
                // (Never far behind: a held stick goes round, not along.)
                let from = (self.lag.get(now) + by as f32).clamp(-2.0, 2.0);
                self.lag.jump(from);
                self.lag.travel(0.0, pace, now, false);
            }
            self.turned_at = now;
        }
        if self.arrived.0 != set {
            self.arrived = (set, now);
        }
        match c.live {
            Some(l) if l.alpha > 0.0 => {
                if self.tuned.is_none_or(|t| t.0 != l.set) {
                    self.tuned = Some((l.set, now));
                }
            }
            _ => self.tuned = None,
        }
    }
}

/// How long the live picture takes to leave a screen that turns away.
const GOING: f64 = 0.12;

/// Where the picture is, in the pane between the header and the hint bar.
pub fn screen_rect(pane: Rect, aspect: f32) -> Rect {
    // (The pane is the window less the header and hint bar, at the window's
    // scale: 608 design points tall.)
    let s = pane.height() / (720.0 - crate::kit::marquee::HEADER_H - grid::HINT_H);
    let h = (SCREEN_H * s).min(pane.width() * 0.66 / aspect).max(1.0);
    let w = h * aspect;
    Rect::from_min_size(pos2(pane.center().x - w / 2.0, pane.top() + SCREEN_TOP * s), vec2(w, h))
}

/// A thing in the row: its middle, size, turn about its upright (radians),
/// brightness and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub centre: Pos2,
    pub size: egui::Vec2,
    pub turn: f32,
    pub bright: f32,
    pub alpha: f32,
}

/// The place `d` from the chosen one.
fn place(d: i32, screen: Rect, s: f32, a_side: usize) -> Slot {
    if d == 0 {
        return Slot { centre: screen.center(), size: screen.size(), turn: 0.0, bright: 1.0, alpha: 1.0 };
    }
    let dir = d.signum() as f32;
    let mut x = if d < 0 { screen.left() } else { screen.right() };
    let mut slot = None;
    let n = d.unsigned_abs() as usize;
    for i in 0..n.min(a_side + 1) {
        let (ph, bright, deg, gap) = PLACES[i.min(PLACES.len() - 1)];
        let size = vec2(ph * 2.0 / 3.0, ph) * s;
        x += dir * gap * s;
        let bottom = screen.bottom() - (6.0 + 8.0 * i as f32) * s;
        slot = Some(Slot {
            centre: pos2(x + dir * size.x / 2.0, bottom - size.y / 2.0),
            size,
            // (CSS's rotateY(-dir * deg).)
            turn: -dir * deg.to_radians(),
            bright,
            alpha: 1.0,
        });
        x += dir * size.x;
    }
    let mut slot =
        slot.unwrap_or(Slot { centre: screen.center(), size: screen.size(), turn: 0.0, bright: 0.2, alpha: 0.0 });
    if n > a_side {
        slot.alpha = 0.0;
        slot.centre.x += dir * 40.0 * s;
        slot.bright = 0.2;
    }
    slot
}

/// Where something `o` places along is, part way between two places.
pub fn slot_at(o: f32, screen: Rect, s: f32, a_side: usize) -> Slot {
    let lo = o.floor();
    let t = o - lo;
    let a = place(lo as i32, screen, s, a_side);
    if t <= 0.0 {
        return a;
    }
    let b = place(lo as i32 + 1, screen, s, a_side);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Slot {
        centre: a.centre + (b.centre - a.centre) * t,
        size: a.size + (b.size - a.size) * t,
        turn: mix(a.turn, b.turn),
        bright: mix(a.bright, b.bright),
        alpha: mix(a.alpha, b.alpha),
    }
}

/// How many posters stand at each side of a pane this shape.
fn a_side(pane: Rect) -> usize {
    if pane.width() / pane.height() >= THREE_A_SIDE {
        3
    } else if pane.width() / pane.height() >= TWO_A_SIDE {
        2
    } else {
        1
    }
}

impl Slot {
    /// The point at `(u, v)` of its face (0..1 across and down), in the
    /// window: turned about its upright and seen from `eye`.
    pub fn point(&self, u: f32, v: f32, eye: f32) -> Pos2 {
        let x = (u - 0.5) * self.size.x;
        let y = (v - 0.5) * self.size.y;
        let k = eye / (eye + x * self.turn.sin());
        self.centre + vec2(x * self.turn.cos() * k, y * k)
    }

    fn corners(&self, eye: f32) -> Vec<Pos2> {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| self.point(u, v, eye)).to_vec()
    }
}

const COLUMNS: usize = 8;

/// Part of a slot's face as a mesh: `span` across it, the texture's `uv`
/// over that span, and each vertex's colour from where it is (0..1 of the
/// span, 0..1 down).
fn face(
    slot: &Slot,
    eye: f32,
    texture: TextureId,
    span: (f32, f32),
    down: (f32, f32),
    uv: Rect,
    colour: impl Fn(f32, f32) -> Color32,
) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    for i in 0..=COLUMNS {
        let a = i as f32 / COLUMNS as f32;
        for (j, v) in [down.0, down.1].into_iter().enumerate() {
            let pos = slot.point(span.0 + (span.1 - span.0) * a, v, eye);
            let at = pos2(uv.left() + uv.width() * a, uv.top() + uv.height() * j as f32);
            mesh.vertices.push(egui::epaint::Vertex { pos, uv: at, color: colour(a, j as f32) });
        }
    }
    for i in 0..COLUMNS as u32 {
        let k = 2 * i;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    mesh
}

/// A colour that adds `v` (0..1) of the texture under it.
fn add(v: f32) -> Color32 {
    let v = (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_premultiplied(v, v, v, 0)
}

/// What stands behind a picture that isn't there yet: black, or in print the
/// darker paper.
pub(super) fn behind() -> Color32 {
    if crate::look::printed() {
        pal().well
    } else {
        pen::SCREEN_BEHIND
    }
}

/// `bright` of the texture at `alpha`.
fn tone(bright: f32, alpha: f32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    let v = (bright.clamp(0.0, 1.0) * a * 255.0) as u8;
    Color32::from_rgba_premultiplied(v, v, v, (a * 255.0) as u8)
}

/// The part of a texture of `aspect` that fills a box of `of`.
fn crop(aspect: f32, of: f32) -> Rect {
    let size = if of > aspect { vec2(1.0, aspect / of) } else { vec2(of / aspect, 1.0) };
    Rect::from_center_size(pos2(0.5, 0.5), size)
}

/// How far into the picture the light is taken from.
const INSET: f32 = 0.05;
/// How bright the light is beside the screen, from the live picture.
const LIT: f32 = 0.62;
/// And from the poster, until there is one.
const LIT_STILL: f32 = 0.34;
/// The light's reach beside the screen, of its height, and how it falls off
/// along it (part of the reach, part of the light).
const REACH: f32 = 0.36;
const FALL: [(f32, f32); 4] = [(0.0, 1.0), (0.2, 0.46), (0.5, 0.15), (1.0, 0.0)];

/// The light round the screen: rings outward from its edge, each point the
/// colour of the picture's nearest edge.
fn halo(screen: Rect, texture: TextureId, strength: f32) -> Mesh {
    const ALONG: usize = 10;
    const ROUND: usize = 5;
    // Round the edge: a point, the way out of it, and where in the picture.
    let mut edge: Vec<(Pos2, egui::Vec2, Pos2)> = Vec::new();
    let corners = [screen.left_top(), screen.right_top(), screen.right_bottom(), screen.left_bottom()];
    let out = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
    let uv_of = |p: Pos2| {
        let u = (p.x - screen.left()) / screen.width();
        let v = (p.y - screen.top()) / screen.height();
        pos2(u.clamp(INSET, 1.0 - INSET), v.clamp(INSET, 1.0 - INSET))
    };
    for side in 0..4 {
        let (from, to, n) = (corners[side], corners[(side + 1) % 4], out[side]);
        for i in 0..=ALONG {
            let p = from + (to - from) * (i as f32 / ALONG as f32);
            edge.push((p, n, uv_of(p)));
        }
        let next = out[(side + 1) % 4];
        for i in 1..ROUND {
            let a = i as f32 / ROUND as f32 * std::f32::consts::FRAC_PI_2;
            edge.push((to, n * a.cos() + next * a.sin(), uv_of(to)));
        }
    }
    let reach = screen.height() * REACH;
    let mut mesh = Mesh::with_texture(texture);
    for (p, n, uv) in &edge {
        for (part, light) in FALL {
            let pos = *p + *n * (reach * part);
            mesh.vertices.push(egui::epaint::Vertex { pos, uv: *uv, color: add(strength * light) });
        }
    }
    let (points, rings) = (edge.len() as u32, FALL.len() as u32);
    for i in 0..points {
        let (a, b) = (i * rings, (i + 1) % points * rings);
        for r in 0..rings - 1 {
            mesh.add_triangle(a + r, a + r + 1, b + r);
            mesh.add_triangle(a + r + 1, b + r + 1, b + r);
        }
    }
    mesh
}

/// The light round the screen as a dot screen: the same colours and reach,
/// each dot the colour of the picture's nearest edge, drawn over (not added).
fn halo_dots(screen: Rect, s: f32, texture: TextureId, strength: f32) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    let reach = screen.height() * REACH;
    let pitch = 8.0 * s;
    let outer = screen.expand(reach);
    let across = (outer.width() / pitch) as usize + 1;
    let down = (outer.height() / pitch) as usize + 1;
    for j in 0..down {
        for i in 0..across {
            let at = outer.min + vec2(i as f32, j as f32) * pitch;
            if screen.contains(at) {
                continue;
            }
            let near = pos2(at.x.clamp(screen.left(), screen.right()), at.y.clamp(screen.top(), screen.bottom()));
            let part = at.distance(near) / reach;
            let light = FALL.windows(2).find(|w| part <= w[1].0).map_or(0.0, |w| {
                let t = (part - w[0].0) / (w[1].0 - w[0].0);
                w[0].1 + (w[1].1 - w[0].1) * t
            });
            let u = ((near.x - screen.left()) / screen.width()).clamp(INSET, 1.0 - INSET);
            let v = ((near.y - screen.top()) / screen.height()).clamp(INSET, 1.0 - INSET);
            dot(&mut mesh, at, 1.7 * s, pos2(u, v), DOTS * strength * light);
        }
    }
    mesh
}

/// The floor's light as dots, a little coarser.
fn floor_dots(screen: Rect, bottom: f32, s: f32, texture: TextureId, strength: f32) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    let half = screen.width() / 2.0 + 170.0 * s;
    let depth = (bottom - screen.bottom()).max(1.0);
    let pitch = 10.0 * s;
    for j in 0..(depth / pitch) as usize + 1 {
        for i in 0..(2.0 * half / pitch) as usize + 1 {
            let at = pos2(screen.center().x - half + i as f32 * pitch, screen.bottom() + (j as f32 + 0.5) * pitch);
            let (a, t) = ((at.x - screen.center().x) / half, (at.y - screen.bottom()) / depth);
            let w = (1.0 - (a * a + t * t).sqrt()).max(0.0);
            let u = ((at.x - screen.left()) / screen.width()).clamp(INSET, 1.0 - INSET);
            dot(&mut mesh, at, 2.0 * s, pos2(u, 1.0 - INSET), DOTS * strength * w);
        }
    }
    mesh
}

/// A dot covers less than the light it stands for, so it is drawn stronger.
const DOTS: f32 = 1.8;

/// A six-sided dot, its whole face the texture's colour at `uv`.
fn dot(mesh: &mut Mesh, at: Pos2, radius: f32, uv: Pos2, alpha: f32) {
    if alpha < 0.04 {
        return;
    }
    let color = tone(1.0, alpha.min(1.0));
    let first = mesh.vertices.len() as u32;
    for (x, y) in [(1.0, 0.0), (0.5, 0.866), (-0.5, 0.866), (-1.0, 0.0), (-0.5, -0.866), (0.5, -0.866)] {
        mesh.vertices.push(egui::epaint::Vertex { pos: at + vec2(x, y) * radius * 1.1, uv, color });
    }
    for k in 1..5 {
        mesh.add_triangle(first, first + k, first + k + 1);
    }
}

/// The screen's light on the floor under it, from the picture's foot.
fn floor(screen: Rect, bottom: f32, s: f32, texture: TextureId, strength: f32) -> Mesh {
    const ACROSS: usize = 12;
    const DOWN: usize = 4;
    let half = screen.width() / 2.0 + 170.0 * s;
    let depth = (bottom - screen.bottom()).max(1.0);
    let mut mesh = Mesh::with_texture(texture);
    for j in 0..=DOWN {
        let t = j as f32 / DOWN as f32;
        for i in 0..=ACROSS {
            let a = i as f32 / ACROSS as f32 * 2.0 - 1.0;
            let pos = pos2(screen.center().x + a * half, screen.bottom() + t * depth);
            let u = ((pos.x - screen.left()) / screen.width()).clamp(INSET, 1.0 - INSET);
            let w = (1.0 - (a * a + t * t).sqrt()).max(0.0);
            mesh.vertices.push(egui::epaint::Vertex { pos, uv: pos2(u, 1.0 - INSET), color: add(strength * w) });
        }
    }
    let w = ACROSS as u32 + 1;
    for j in 0..DOWN as u32 {
        for i in 0..ACROSS as u32 {
            let k = j * w + i;
            mesh.add_triangle(k, k + 1, k + w);
            mesh.add_triangle(k + 1, k + w + 1, k + w);
        }
    }
    mesh
}

/// The same light for a picture standing elsewhere (the game's page): beside
/// it and on the floor down to `foot`. `live`: the light is the running
/// game's, else its poster's.
pub(super) fn light(p: &egui::Painter, screen: Rect, foot: f32, s: f32, texture: TextureId, live: f32) {
    let strength = if live > 0.0 { LIT * live } else { LIT_STILL };
    cast(p, screen, foot, s, texture, strength);
}

/// The screen's light in `texture`'s colours, round `lit` and on the floor to
/// `foot`: a soft fall added to the scene, or a dot screen over it.
fn cast(p: &egui::Painter, screen: Rect, foot: f32, s: f32, texture: TextureId, strength: f32) {
    // (Print has no glow: the picture stands on its block.)
    if crate::look::printed() {
        return;
    }
    if variants().dot_light {
        p.add(Shape::mesh(halo_dots(screen, s, texture, strength)));
        p.add(Shape::mesh(floor_dots(screen, foot, s, texture, strength * 0.8)));
    } else {
        p.add(Shape::mesh(halo(screen, texture, strength)));
        p.add(Shape::mesh(floor(screen, foot, s, texture, strength * 0.8)));
    }
}

/// A poster `height` high turned as a neighbour in the row is, its middle at
/// `centre`; `strength`: how far it has come.
pub(super) fn turned(p: &egui::Painter, centre: Pos2, height: f32, s: f32, texture: TextureId, strength: f32) {
    let size = vec2(height * 2.0 / 3.0, height);
    // (Print dims nothing.)
    let bright = if crate::look::printed() { 1.0 } else { PLACES[0].1 };
    let slot = Slot { centre, size, turn: 16f32.to_radians(), bright, alpha: strength };
    let outline = slot.corners(EYE * s);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let shade = tone(slot.bright, strength);
    p.add(Shape::mesh(face(&slot, EYE * s, texture, (0.0, 1.0), (0.0, 1.0), whole, |_, _| shade)));
    p.add(Shape::closed_line(outline, Stroke::new(1.0 * s, pen::white((60.0 * strength) as u8))));
}

/// The light's sources now: each texture and how strong.
fn sources(c: &Channel, chosen: Option<&Item>, liveness: f32) -> Vec<(TextureId, f32)> {
    let mut out = Vec::new();
    let live = c.live.and_then(|l| l.light);
    let liveness = if live.is_some() { liveness } else { 0.0 };
    if let Some(t) = live.filter(|_| liveness > 0.0) {
        out.push((t, LIT * liveness));
    }
    if let Some(t) = chosen.and_then(|i| i.blur).filter(|_| liveness < 1.0) {
        out.push((t, LIT_STILL * (1.0 - liveness)));
    }
    out
}

/// Draw the channel into `pane`; the presses the mouse made.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    c: &Channel,
    pane: Rect,
    (left, right): (f32, f32),
    inert: bool,
) -> Vec<Nav> {
    let ctx = ui.ctx().clone();
    let (now, reduced) = (ctx.input(|i| i.time), motion::reduced(&ctx));
    let id = Id::unique("channel-row");
    let mut row: Row = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if inert {
        // (A place seen at the edge stands still.)
        row = Row::default();
        row.update(c, now - 60.0, true);
    } else {
        row.update(c, now, reduced);
        ctx.data_mut(|d| d.insert_temp(id, row.clone()));
    }
    let mut navs = Vec::new();
    let lag = row.lag.drive(&ctx);
    let fresh = row.fresh.drive(&ctx);
    let screen = screen_rect(pane, c.aspect);
    if !inert {
        ctx.data_mut(|d| d.insert_temp(window_size_id(), screen.size()));
    }
    // Where the window is its own picture, the live one is in it.
    let windowed = c.window.map(|w| w.set);
    let eye = EYE * s;
    let n = a_side(pane);

    // The picture's part of the screen: live once it has tuned in.
    let tune = match (c.live, row.tuned) {
        (Some(l), Some((set, since))) if set == l.set => ((now - since) / TUNE).clamp(0.0, 1.0) as f32,
        _ => 0.0,
    };
    if c.live.is_some() && tune < 1.0 {
        ctx.request_repaint();
    }
    // (The preview's own fade is its way out; its way in is the tuning.)
    let opacity = c.live.map_or(0.0, |l| if tune < 1.0 { 1.0 } else { l.alpha });
    let chosen = c.row.iter().find(|r| r.0 == 0).map(|r| &r.1);
    let near = (1.0 - lag.abs()).clamp(0.0, 1.0);
    let ours = c.live.is_some_and(|l| chosen.is_some_and(|i| i.set == l.set));
    let liveness = if ours { opacity * tune * near } else { 0.0 };
    let lights = sources(c, chosen, liveness);

    let p = ui.painter().clone();
    // A faint wash of the poster's colours behind it all.
    if let Some(blur) = chosen.and_then(|i| i.blur).filter(|_| !variants().paper_sky) {
        let r = pane.with_max_y(screen.bottom());
        let uv = crop(2.0 / 3.0, r.width() / r.height());
        let mut mesh = Mesh::with_texture(blur);
        // (Fading out at its sides too: the pane's edges are not seen.)
        let across = [(0.0, 0.0), (0.22, 1.0), (0.78, 1.0), (1.0, 0.0)];
        for (y, v, strong) in [(r.top(), uv.top(), 0.22), (r.bottom(), uv.bottom(), 0.0)] {
            for (at, part) in across {
                let pos = pos2(r.left() + r.width() * at, y);
                let uv = pos2(uv.left() + uv.width() * at, v);
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color: tone(1.0, strong * part * near) });
            }
        }
        for i in 0..3 {
            mesh.add_triangle(i, i + 1, i + 4);
            mesh.add_triangle(i + 1, i + 5, i + 4);
        }
        p.add(Shape::mesh(mesh));
    }
    // Where the screen is now: its light goes with it.
    let lit_at = slot_at(lag, screen, s, n);
    let lit_rect = Rect::from_center_size(lit_at.centre, lit_at.size);
    // (Print has no glow.)
    for &(texture, strength) in lights.iter().filter(|_| !crate::look::printed()) {
        // (The floor's light stays where the screen rests.)
        if variants().dot_light {
            p.add(Shape::mesh(halo_dots(lit_rect, s, texture, strength)));
            p.add(Shape::mesh(floor_dots(screen, pane.bottom(), s, texture, strength * 0.8)));
        } else {
            p.add(Shape::mesh(halo(lit_rect, texture, strength)));
            p.add(Shape::mesh(floor(screen, pane.bottom(), s, texture, strength * 0.8)));
        }
    }

    // The row, the farthest first.
    let mut order: Vec<(f32, &Item, i32)> = c.row.iter().map(|(k, i)| (*k as f32 + lag, i, *k)).collect();
    order.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    for (o, item, k) in order {
        let mut slot = slot_at(o, screen, s, n);
        if k == 0 && reduced {
            slot.alpha *= fresh;
        }
        if slot.alpha <= 0.01 {
            continue;
        }
        let closeness = (1.0 - o.abs()).clamp(0.0, 1.0);
        let aspect = slot.size.x / slot.size.y;
        // (Print does not dim: the block and the size carry the difference.)
        let bright = if crate::look::printed() { 1.0 } else { slot.bright };
        // Its reflection, the foot of it on the floor.
        if closeness < 1.0 && !variants().floor_dots {
            // (Without its title where that is to be had, and gone soon:
            // lettering upside down draws the eye.)
            if let Some(poster) = item.poster.or(item.titled) {
                let strength = 0.22 * slot.alpha * (1.0 - closeness);
                let below = 0.11;
                let mut mesh = face(&slot, eye, poster, (0.0, 1.0), (1.0, 1.0 + below), Rect::EVERYTHING, |_, v| {
                    tone(slot.bright, strength * (1.0 - v).powi(3))
                });
                // (Mirrored: the reflection's uv runs up from the foot.)
                for (i, vertex) in mesh.vertices.iter_mut().enumerate() {
                    vertex.uv = pos2((i / 2) as f32 / COLUMNS as f32, 1.0 - below * (i % 2) as f32);
                }
                p.add(Shape::mesh(mesh));
            }
        }
        // Behind it all, black, with a soft fall of shadow.
        let outline = slot.corners(eye);
        // Print tips the chosen picture onto a paper mount, inside its place.
        let mounted = crate::look::printed() && k == 0 && closeness > 0.0;
        // The solid block behind the chosen screen, where the look has one.
        if variants().block_focus && closeness > 0.0 {
            let by = vec2(9.0, 9.0) * s;
            let block = outline.iter().map(|p| *p + by).collect();
            let colour = pal().block.gamma_multiply(slot.alpha * closeness);
            p.add(Shape::convex_polygon(block, colour, Stroke::NONE));
        }
        // (A picture on its way here has only its place's edge: a black
        // screen would read as one that failed.)
        if c.away && k == 0 {
            let edge = pen::white((60.0 * slot.alpha) as u8);
            p.add(Shape::closed_line(outline, Stroke::new(1.0 * s, edge)));
            continue;
        }
        if mounted {
            p.add(Shape::convex_polygon(outline.clone(), pal().panel.gamma_multiply(slot.alpha), Stroke::NONE));
            slot.size -= vec2(16.0, 16.0) * s * closeness;
        }
        let picture = slot.corners(eye);
        p.add(Shape::convex_polygon(picture.clone(), behind().gamma_multiply(slot.alpha), Stroke::NONE));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some(blur) = item.blur.filter(|_| closeness > 0.0 && !crate::look::printed()) {
            let shade = tone(0.45, slot.alpha * closeness);
            let mesh = face(&slot, eye, blur, (0.0, 1.0), (0.0, 1.0), crop(2.0 / 3.0, aspect), |_, _| shade);
            p.add(Shape::mesh(mesh));
        }
        if let Some(poster) = item.poster {
            // Whole, standing in the middle of what it is in.
            let part = (2.0 / 3.0 / aspect).min(1.0);
            let span = (0.5 - part / 2.0, 0.5 + part / 2.0);
            let shade = tone(bright, slot.alpha);
            p.add(Shape::mesh(face(&slot, eye, poster, span, (0.0, 1.0), whole, |_, _| shade)));
            // Its title, gone where it stands in the screen: the block under
            // the screen says it.
            // (Print cuts the title; it does not fade it away.)
            let cut = if crate::look::printed() { closeness < 0.5 } else { closeness < 1.0 };
            if let Some(titled) = item.titled.filter(|_| cut) {
                let shade = tone(bright, slot.alpha * if crate::look::printed() { 1.0 } else { 1.0 - closeness });
                p.add(Shape::mesh(face(&slot, eye, titled, span, (0.0, 1.0), whole, |_, _| shade)));
            }
        }
        if let Some(w) = c.window.filter(|w| w.set == item.set && k == 0) {
            let shade = tone(1.0, slot.alpha * closeness);
            p.add(Shape::mesh(face(&slot, eye, w.texture, (0.0, 1.0), (0.0, 1.0), whole, |_, _| shade)));
        }
        if item.stand_in || item.poster.is_none() {
            let mut pen = Pen::new(ui, s, log);
            let size = if closeness > 0.5 { 30.0 } else { 17.0 };
            let ink = pal().text.gamma_multiply(slot.alpha * slot.bright.max(0.6));
            let mut job = pen.job(&item.title, look(size, Face::Title, ink));
            job.halign = egui::Align::Center;
            let width = slot.size.x.min(slot.size.y * 2.0 / 3.0) * 0.8;
            let g = pen.wrapped(job, width.max(20.0), 4);
            let at = pos2(slot.centre.x, slot.centre.y - g.size().y / 2.0);
            let within = Rect::from_center_size(slot.centre, slot.size);
            pen.put_centred(g, at, Role::Other, size, within);
        }
        // The picture itself, opening from a bright line.
        if let Some(l) = c.live.filter(|l| l.set == item.set && k == 0 && windowed != Some(l.set)) {
            let shown = opacity * closeness;
            if shown > 0.0 && tune > 0.0 {
                // (Print puts the picture down: no bright line, no fade.)
                let printed = crate::look::printed();
                let open = if reduced || printed { 1.0 } else { 0.01 + 0.99 * (1.0 - (1.0 - tune).powi(3)) };
                // (With motion reduced the picture is swapped in.)
                let fade = 1.0;
                let down = (0.5 - open / 2.0, 0.5 + open / 2.0);
                let uv = Rect::from_min_max(
                    pos2(l.uv.left(), l.uv.top() + l.uv.height() * down.0),
                    pos2(l.uv.right(), l.uv.top() + l.uv.height() * down.1),
                );
                let shade = tone(1.0, shown * fade);
                p.add(Shape::mesh(face(&slot, eye, l.texture, (0.0, 1.0), down, uv, |_, _| shade)));
                if tune < 1.0 && !reduced && !printed {
                    let glow = add((1.0 - tune) * 0.8 * shown);
                    p.add(Shape::mesh(face(&slot, eye, l.texture, (0.0, 1.0), down, uv, |_, _| glow)));
                }
            }
        }
        // The picture just left turns away with its screen into its poster.
        if let Some(l) = c.gone.filter(|l| l.set == item.set && k != 0) {
            let left = 1.0 - ((now - row.turned_at) / GOING) as f32;
            if left > 0.0 && !reduced {
                let shade = tone(1.0, l.alpha * left.min(1.0));
                p.add(Shape::mesh(face(&slot, eye, l.texture, (0.0, 1.0), (0.0, 1.0), l.uv, |_, _| shade)));
                ctx.request_repaint();
            }
        }
        // The screen's light on the near side of a poster beside it. (Print
        // has no light.)
        if !crate::look::printed() && closeness < 1.0 && o.abs() <= 1.5 {
            let strength = (1.0 - closeness) * slot.alpha * (2.0 - o.abs()).clamp(0.0, 1.0);
            let right_of = o > 0.0;
            let span = if right_of { (0.0, 0.65) } else { (0.35, 1.0) };
            for &(texture, light) in &lights {
                let u = if right_of { 1.0 - INSET } else { INSET };
                let uv = Rect::from_min_max(pos2(u, INSET), pos2(u, 1.0 - INSET));
                let mesh = face(&slot, eye, texture, span, (0.0, 1.0), uv, |a, _| {
                    let from_near = if right_of { a } else { 1.0 - a };
                    add(light * strength * (1.0 - from_near).powi(2))
                });
                p.add(Shape::mesh(mesh));
            }
        }
        // A thin plain edge; a keyline, where the look has one.
        let edge = if !variants().block_focus {
            Stroke::new(1.0 * s, pen::white((60.0 * slot.alpha * (0.6 + 0.4 * closeness)) as u8))
        } else {
            let part = 0.7 + 0.3 * closeness;
            Stroke::new((1.5 + 0.5 * closeness) * s, pal().screen_edge.gamma_multiply(slot.alpha * part))
        };
        p.add(Shape::closed_line(outline, edge));
        if mounted {
            // The second hairline, round the picture itself.
            p.add(Shape::closed_line(picture, Stroke::new(1.0 * s, pal().screen_edge.gamma_multiply(slot.alpha))));
        }
        if k != 0 && !inert && slot.alpha > 0.5 {
            let hit = Rect::from_center_size(slot.centre, slot.size * vec2(slot.turn.cos(), 1.0));
            if ui.interact(hit, Id::unique(("channel-poster", k)), Sense::CLICK).clicked() {
                let nav = if k < 0 { Nav::Left } else { Nav::Right };
                navs.extend((0..k.unsigned_abs()).map(|_| nav));
            }
        }
    }

    if c.no_preview && !inert {
        no_preview_label(log, ui, s, screen);
    }
    // The first preview, being made.
    if let Some(done) = c.progress {
        let line = Rect::from_min_max(pos2(screen.left(), screen.bottom() - 3.0 * s), screen.max);
        if crate::look::printed() {
            crate::theme::control_strip(&p, screen.center_bottom() - vec2(0.0, 14.0 * s), s, done);
        } else {
            let part = line.with_max_x(line.left() + line.width() * done.clamp(0.0, 1.0));
            p.rect_filled(part.expand2(vec2(0.0, 2.0 * s)), 2.0 * s, pal().mark.gamma_multiply(0.25));
            p.rect_filled(part, 0.0, pal().mark);
        }
    }
    if !inert && ui.interact(screen, Id::unique("channel-screen"), Sense::CLICK).double_clicked() {
        navs.push(Nav::Accept);
    }

    let since = now - row.arrived.1;
    title_block(log, ui, s, c, screen, pane, (left, right), lag, since, inert, &mut navs);
    navs
}

/// The pool of shade the title block stands on, fading out round it.
fn pool(solid: Rect, fade: egui::Vec2) -> Mesh {
    let outer = solid.expand2(fade);
    let xs = [outer.left(), solid.left(), solid.right(), outer.right()];
    let ys = [outer.top(), solid.top(), solid.bottom(), outer.bottom()];
    let mut mesh = Mesh::default();
    for (j, y) in ys.into_iter().enumerate() {
        for (i, x) in xs.into_iter().enumerate() {
            let inside = (1..3).contains(&i) && (1..3).contains(&j);
            mesh.colored_vertex(pos2(x, y), if inside { pal().ground_at(212) } else { Color32::TRANSPARENT });
        }
    }
    for j in 0..3u32 {
        for i in 0..3u32 {
            let k = j * 4 + i;
            mesh.add_triangle(k, k + 1, k + 4);
            mesh.add_triangle(k + 1, k + 5, k + 4);
        }
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
fn title_block(
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    c: &Channel,
    screen: Rect,
    pane: Rect,
    (left, right): (f32, f32),
    lag: f32,
    since: f64,
    inert: bool,
    navs: &mut Vec<Nav>,
) {
    let narrow = pane.width() / s < 1100.0;
    // (On the frame's edges, as every other place is, whatever the shape.)
    let (x0, width) = (left, right - left);
    let top = screen.bottom() + 34.0 * s;
    let bottom = (top + 118.0 * s).min(pane.bottom());
    let block = Rect::from_min_max(pos2(x0, top), pos2(x0 + width, bottom));
    let ctx = ui.ctx().clone();
    let slide = vec2(lag.clamp(-1.0, 1.0) * 70.0 * s, 0.0);
    ui.scope(|ui| {
        if !variants().floor_dots {
            ui.painter().add(Shape::mesh(pool(block.shrink2(vec2(0.0, 6.0 * s)), vec2(64.0, 20.0) * s)));
        }
        ui.set_opacity(if crate::look::printed() { 1.0 } else { (1.0 - lag.abs()).clamp(0.0, 1.0) });
        let within = block.expand2(vec2(80.0 * s, 24.0 * s));
        let block = block.translate(slide);
        // Printed, the words stand on two slips of paper over the ground,
        // drawn behind them once their widths are known.
        let slips = crate::look::printed().then(|| [(), ()].map(|()| ui.painter().add(Shape::Noop)));

        // The cabinet, drawn in as its game arrives.
        let mut x = block.left();
        if let Some(drawing) = &c.drawing {
            let side = if narrow { 112.0 } else { 140.0 } * s;
            let at = Rect::from_min_size(pos2(x, block.center().y - side / 2.0), vec2(side, side));
            // (In print it stands clear under the horizon, its foot where it was.)
            let at = if crate::look::printed() {
                Rect::from_min_max(at.min + vec2(8.0, 16.0) * s, at.max - vec2(8.0, 0.0) * s)
            } else {
                at
            };
            let done = if motion::reduced(&ctx) || inert { 1.0 } else { (since / DRAW_IN).min(1.0) as f32 };
            if done < 1.0 {
                ctx.request_repaint();
            }
            drawing.paint(ui.painter(), at, done, &pal().cabinet(), pal().cab_line);
            x = at.right() + 18.0 * s;
        }
        let mut pen = Pen::new(ui, s, log);

        // At the right: where it was left, and the version under that. A game
        // never played, with nothing saved, has nothing said of it.
        let left_off = c
            .left_off
            .as_ref()
            .filter(|l| !l.unplayed && (!l.head.is_empty() || !l.line.is_empty() || l.picture.is_some()));
        let mut taken = 0.0f32;
        let edge = block.right();
        let mut right_x = edge;
        if let Some(left_off) = left_off {
            if let Some(picture) = left_off.picture {
                let r = Rect::from_min_size(pos2(edge - 76.0 * s, block.top() + 10.0 * s), vec2(76.0, 57.0) * s);
                pen.p.image(picture, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), pen::PICTURE);
                if variants().block_focus {
                    // (The block below and beside the picture, then its keyline.)
                    let by = 4.0 * s;
                    let below = Rect::from_min_max(pos2(r.left() + by, r.bottom()), r.max + vec2(by, by));
                    let beside = Rect::from_min_max(pos2(r.right(), r.top() + by), r.max + vec2(by, 0.0));
                    pen.p.rect_filled(below, 0.0, pal().block);
                    pen.p.rect_filled(beside, 0.0, pal().block);
                    pen.p.rect_stroke(r, 0.0, Stroke::new(1.5 * s, pal().screen_edge), egui::StrokeKind::Outside);
                } else {
                    pen.p.rect_stroke(r, 4.0 * s, Stroke::new(1.0, pen::white(48)), egui::StrokeKind::Outside);
                }
                right_x = r.left() - 12.0 * s;
            }
            let room = 300.0 * s;
            let head = look(17.0, Face::Semi, pal().text);
            let (a, _) = pen.text(
                &left_off.head,
                head,
                At::Right,
                right_x,
                block.top() + 34.0 * s,
                Some(room),
                Role::Value,
                within,
            );
            taken = taken.max(edge - a);
            if !left_off.line.is_empty() {
                let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
                let (a, _) = pen.text(
                    &left_off.line,
                    dim,
                    At::Right,
                    right_x,
                    block.top() + 56.0 * s,
                    Some(room),
                    Role::Other,
                    within,
                );
                taken = taken.max(edge - a);
            }
        }
        // A version on its own goes after the game's facts, where the line has
        // room for it; else it stays at the right.
        let facts = look(if narrow { 16.0 } else { 18.0 }, Face::Regular, pal().text_2);
        let inline = left_off.is_none()
            && c.version.as_ref().is_some_and(|(of, name)| {
                x + pen.width(&c.facts, facts) + 28.0 * s + version_width(&pen, s, of, name) <= edge
            });
        if let Some(version) = c.version.as_ref().filter(|_| !inline) {
            let at = pos2(edge - version_width(&pen, s, &version.0, &version.1), block.top() + 92.0 * s);
            version_line(&mut pen, ui, s, version, at, within, inert, navs);
            taken = taken.max(edge - at.x);
        }

        // The title, as large as the room allows.
        let room = (edge - x - taken - 24.0 * s).max(80.0 * s);
        let sizes = if narrow { [39.0, 34.0, 30.0, 26.0] } else { [52.0, 44.0, 38.0, 32.0] };
        let mut title = look(sizes[0], Face::Title, pal().text);
        for size in sizes {
            title.size = size;
            if pen.width(&c.title, title) <= room {
                break;
            }
        }
        let mut said =
            pen.text(&c.title, title, At::Left, x, block.top() + 50.0 * s, Some(room), Role::Other, within).1;
        let base = block.top() + 82.0 * s;
        let (_, mut end) = pen.text(&c.facts, facts, At::Left, x, base, Some(room), Role::Other, within);
        if let Some(version) = c.version.as_ref().filter(|_| inline) {
            let at = pos2(end + 28.0 * s, base);
            version_line(&mut pen, ui, s, version, at, within, inert, navs);
            end = at.x + version_width(&pen, s, &version.0, &version.1);
        }
        if !c.state.is_empty() {
            // Under them: what is wrong may be long.
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            let rest = x + room - end;
            let (at, width, base) = if pen.width(&c.state, dim) + 12.0 * s <= rest {
                (end + 12.0 * s, rest - 12.0 * s, base)
            } else {
                (x, room, base + 24.0 * s)
            };
            said = said.max(pen.text(&c.state, dim, At::Left, at, base, Some(width), Role::Other, within).1);
        }
        if let Some([left, right]) = slips {
            let across = |from: f32, to: f32| Rect::from_x_y_ranges(from..=to, block.top()..=block.bottom());
            // (The right one is as tall as what it holds: the version's line is
            // at the foot of the block, so with one it reaches down there, and
            // with nothing else it is that line's height.)
            let (from, holds) = match (left_off, &c.version) {
                (None, _) => (68.0, f32::INFINITY),
                (Some(_), Some(_)) => (0.0, f32::INFINITY),
                (Some(l), None) if l.picture.is_some() => (0.0, 80.0),
                (Some(l), None) if !l.line.is_empty() => (0.0, 68.0),
                (Some(_), None) => (0.0, 46.0),
            };
            let head = block.top() + from * s;
            let foot = block.bottom().min(block.top() + holds * s);
            let slip = |r: Rect| {
                let edge = Stroke::new(1.5 * s, pal().panel_edge);
                Shape::Rect(egui::epaint::RectShape::new(r, 0.0, pal().panel, edge, egui::StrokeKind::Inside))
            };
            let pad = 16.0 * s;
            ui.painter().set(left, slip(across(block.left() - pad, said.max(end) + pad)));
            if taken > 0.0 {
                let r = across(block.right() - taken - pad, block.right() + pad);
                ui.painter().set(right, slip(r.with_min_y(head).with_max_y(foot)));
            }
        }
    });
}

/// How wide [`version_line`] is.
fn version_width(pen: &Pen, s: f32, of: &str, name: &str) -> f32 {
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    let name_w = pen.width(name, look(18.0, Face::Semi, pal().text)).min(200.0 * s);
    pen.width("Version", dim) + name_w + pen.width(of, dim) + 40.0 * s
}

/// "Version", its two arrows, the version's name and "1 of 3", from `at` (the
/// left end of the baseline).
#[allow(clippy::too_many_arguments)]
fn version_line(
    pen: &mut Pen,
    ui: &Ui,
    s: f32,
    (of, name): &(String, String),
    at: Pos2,
    within: Rect,
    inert: bool,
    navs: &mut Vec<Nav>,
) {
    let base = at.y;
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    let (_, end) = pen.text("Version", dim, At::Left, at.x, base, None, Role::Other, within);
    let ax = end + 16.0 * s;
    let mid = base - 6.0 * s;
    for (nav, up) in [(Nav::Up, true), (Nav::Down, false)] {
        let side = if up { -1.0 } else { 1.0 };
        pen.arrow_upright(ax, mid + side * 5.0 * s, up, pal().mark);
        let hit = Rect::from_two_pos(pos2(ax - 14.0 * s, mid), pos2(ax + 14.0 * s, mid + side * 18.0 * s));
        if !inert && ui.interact(hit, Id::unique(("channel-version", up)), Sense::CLICK).clicked() {
            navs.push(nav);
        }
    }
    let name_l = look(18.0, Face::Semi, pal().text);
    let (_, end) = pen.text(name, name_l, At::Left, ax + 14.0 * s, base, Some(200.0 * s), Role::Value, within);
    pen.text(of, dim, At::Left, end + 10.0 * s, base, None, Role::Other, within);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::pen::contrast::over_white;

    #[test]
    fn the_title_block_s_text_reads_over_any_floor() {
        crate::look::in_each(|_| {
            // (Light adds at most up to white; the pool lies over it.)
            for ink in [pal().text, pal().text_2, pal().text_dim] {
                assert!(over_white(ink, &[pal().ground_at(212)]) >= 4.5, "{ink:?}");
            }
        });
    }

    fn pane(w: f32, h: f32) -> (Rect, f32) {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let s = crate::theme::scale_for(h);
        (crate::kit::marquee::pane(full, s), s)
    }

    #[test]
    fn the_screen_and_its_posters_fit_every_shape() {
        for (w, h, sides) in [(1280.0, 720.0, 2), (1024.0, 768.0, 1), (3440.0, 1440.0, 3), (1920.0, 1200.0, 1)] {
            let (pane, s) = pane(w, h);
            let screen = screen_rect(pane, 4.0 / 3.0);
            assert!((screen.width() / screen.height() - 4.0 / 3.0).abs() < 0.001);
            assert!((screen.center().x - pane.center().x).abs() < 0.01);
            assert_eq!(a_side(pane), sides, "{w}x{h}");
            for d in 1..=sides as i32 {
                for d in [d, -d] {
                    let slot = place(d, screen, s, sides);
                    for p in slot.corners(EYE * s) {
                        assert!(pane.contains(p), "{w}x{h} {d}: {p:?} outside {pane:?}");
                        assert!(!screen.shrink(1.0).contains(p), "{w}x{h} {d}: over the screen");
                    }
                }
            }
            // Past the last: gone.
            assert_eq!(place(sides as i32 + 1, screen, s, sides).alpha, 0.0);
            // The title block is above the hint bar.
            assert!(screen.bottom() + (34.0 + 112.0) * s <= pane.bottom(), "{w}x{h}");
        }
    }

    #[test]
    fn a_poster_turned_is_nearer_at_its_outer_edge_and_moves_without_a_jump() {
        let (pane, s) = pane(1280.0, 720.0);
        let screen = screen_rect(pane, 4.0 / 3.0);
        let right = place(1, screen, s, 2);
        let tall = |u| right.point(u, 1.0, EYE * s).y - right.point(u, 0.0, EYE * s).y;
        assert!(tall(1.0) > tall(0.0));
        let mut last = slot_at(-1.0, screen, s, 2);
        for i in 1..=80 {
            let next = slot_at(-1.0 + i as f32 / 40.0, screen, s, 2);
            assert!(next.centre.distance(last.centre) < 12.0 * s, "{i}");
            last = next;
        }
        assert_eq!(slot_at(0.0, screen, s, 2).size, screen.size());
    }

    fn channel(turn: i64, set: &'static str) -> Channel {
        Channel { aspect: 4.0 / 3.0, turn, row: vec![(0, Item { set, ..Item::default() })], ..Channel::default() }
    }

    #[test]
    fn a_step_travels_and_a_fast_one_is_quicker() {
        let mut row = Row::default();
        row.update(&channel(5, "a"), 1.0, false);
        assert_eq!(row.lag.get(1.0), 0.0, "a first look does not travel");
        row.update(&channel(6, "b"), 2.0, false);
        assert_eq!(row.lag.get(2.0), 1.0);
        assert!(row.lag.moving(2.3) && !row.lag.moving(2.43));
        // Again straight after: from where it is, over less time.
        row.update(&channel(7, "c"), 2.1, false);
        let from = row.lag.get(2.1);
        assert!(from > 1.0 && from <= 2.0, "{from}");
        assert!(!row.lag.moving(2.23), "shortened");
        // Under reduced motion nothing travels.
        row.update(&channel(8, "d"), 3.0, true);
        assert_eq!(row.lag.get(3.0), 0.0);
        assert!(row.fresh.moving(3.05) && !row.fresh.moving(3.1));
    }
}
