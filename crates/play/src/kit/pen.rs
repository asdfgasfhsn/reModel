//! The kit's drawing: colours, text on a baseline, and the few shapes every
//! part is made of. Everything that sets text goes through [`Pen::text`], so
//! it is logged for the text rules.

use super::grid;
use super::log::{Log, Role, Text};
use crate::look::{pal, printed, variants};
use crate::theme;
use egui::{pos2, vec2, Color32, FontFamily, FontId, Galley, Painter, Rect, Shape, Stroke, StrokeKind};
use std::sync::Arc;

/// A picture dimmed to `level`, shown at `strength` (0 to 1).
pub fn shaded(level: u8, strength: f32) -> Color32 {
    // (Print does not dim a picture.)
    Color32::from_gray(if printed() { 255 } else { level }).gamma_multiply(strength)
}

/// Black over a picture, at `a`.
pub fn veil(a: u8) -> Color32 {
    pal().shade_at(a)
}

/// The logo's red, at `a`: the rail and its glow.
pub fn red(a: u8) -> Color32 {
    pal().rail_at(a)
}

pub fn white(a: u8) -> Color32 {
    pal().light(a)
}

/// The ink that reads on `fill`, on a printed ground: the navy on a light
/// one, the paper on a dark one.
pub fn on(fill: Color32) -> Color32 {
    let light = 0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if light > 140.0 {
        pal().ground
    } else {
        pal().text
    }
}

/// Channels: behind a picture that isn't there yet.
pub const SCREEN_BEHIND: Color32 = Color32::BLACK;
/// A save's own picture, drawn as it is.
pub const PICTURE: Color32 = Color32::WHITE;

/// A hairline.
pub fn black(a: u8) -> Color32 {
    pal().shade_at(a)
}

pub fn line() -> Color32 {
    white(26)
}

/// The focus fill: cyan at 10%.
pub fn focus_fill() -> Color32 {
    pal().accent_at(26)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Regular,
    Semi,
    Bold,
    /// Saira Semi Condensed Bold: game titles and the header's plates only.
    Title,
}

impl Face {
    /// What a heading inside a page is set in: a printed look's headings are
    /// all in its titles' cut.
    pub(super) fn heading() -> Face {
        if printed() {
            Face::Title
        } else {
            Face::Bold
        }
    }

    fn family(self) -> FontFamily {
        match self {
            Face::Regular => FontFamily::Proportional,
            Face::Semi => theme::semibold(),
            Face::Bold => theme::bold(),
            Face::Title => theme::title(),
        }
    }
}

/// Where `x` is on a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Left,
    Centre,
    Right,
}

/// A text's look: size in design points, face, colour.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub size: f32,
    pub face: Face,
    pub colour: Color32,
}

pub fn look(size: f32, face: Face, colour: Color32) -> Look {
    Look { size, face, colour }
}

/// The baseline of a galley's first line, from its top.
pub fn first_baseline(g: &Galley) -> f32 {
    g.rows.first().map_or(0.0, |r| r.pos.y + r.row.glyphs.first().map_or(0.0, |x| x.pos.y))
}

/// A painter at a UI scale, and the frame's log.
pub struct Pen<'a> {
    pub p: Painter,
    pub s: f32,
    pub log: &'a mut Log,
}

impl<'a> Pen<'a> {
    /// A pen on `ui`'s painter (and clip).
    pub fn new(ui: &egui::Ui, s: f32, log: &'a mut Log) -> Pen<'a> {
        Pen { p: ui.painter().clone(), s, log }
    }

    pub fn px(&self, v: f32) -> f32 {
        v * self.s
    }

    /// Note what was painted, for the tests.
    pub fn painted(&mut self, r: Rect) {
        if cfg!(test) {
            self.log.painted.push(r);
        }
    }

    /// `text` on one line, cut with an ellipsis at `width` screen points if given.
    pub fn galley(&self, text: &str, l: Look, width: Option<f32>) -> Arc<Galley> {
        let mut job = self.job(text, l);
        job.wrap = match width {
            Some(w) => egui::text::TextWrapping::truncate_at_width(w.max(1.0)),
            None => egui::text::TextWrapping::no_max_width(),
        };
        self.p.layout_job(job)
    }

    /// `text` wrapped at `width`, at most `rows` lines.
    pub fn wrapped(&self, job: egui::text::LayoutJob, width: f32, rows: usize) -> Arc<Galley> {
        let mut job = job;
        job.wrap.max_width = width;
        job.wrap.max_rows = rows;
        self.p.layout_job(job)
    }

    pub fn job(&self, text: &str, l: Look) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.append(text, 0.0, self.format(l));
        job
    }

    pub fn format(&self, l: Look) -> egui::TextFormat {
        // (The printed headings' face is narrow: set a size up.)
        let up = if printed() && matches!(l.face, Face::Title) {
            if l.size < 30.0 {
                1.2
            } else {
                0.9
            }
        } else {
            1.0
        };
        let size = l.size * up * self.s;
        egui::TextFormat {
            font_id: FontId::new(size, l.face.family()),
            color: l.colour,
            line_height: Some(size * grid::LINE),
            ..Default::default()
        }
    }

    /// How wide `text` sets, screen points.
    pub fn width(&self, text: &str, l: Look) -> f32 {
        self.galley(text, l, None).size().x
    }

    /// Paint a galley with its top left at `pos`, and log it.
    pub fn put(&mut self, g: Arc<Galley>, pos: egui::Pos2, role: Role, size: f32, within: Rect) {
        if g.job.text.is_empty() {
            return;
        }
        if cfg!(test) {
            self.painted(Rect::from_min_size(pos, g.size()));
            self.log.texts.push(Text {
                text: g.job.text.clone(),
                role,
                size,
                ink: g.mesh_bounds.translate(pos.to_vec2()),
                within,
                baseline: pos.y + first_baseline(&g),
                elided: g.elided,
            });
        }
        let colour = g.job.sections.first().map_or(pal().text, |s| s.format.color);
        self.p.galley(pos, g, colour);
    }

    /// [`Pen::put`] a galley laid out centred, its middle at `top.x`.
    pub fn put_centred(&mut self, g: Arc<Galley>, top: egui::Pos2, role: Role, size: f32, within: Rect) {
        // (A centred galley's rows stand either side of its position.)
        if cfg!(test) {
            self.painted(g.rect.translate(top.to_vec2()));
            self.log.texts.push(Text {
                text: g.job.text.clone(),
                role,
                size,
                ink: g.mesh_bounds.translate(top.to_vec2()),
                within,
                baseline: top.y + first_baseline(&g),
                elided: g.elided,
            });
        }
        self.p.galley(top, g, pal().text);
    }

    /// Set `text` with `x` at its left, middle or right, on `baseline`; cut at
    /// `width` if given. Returns its left and right edges.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        text: &str,
        l: Look,
        at: At,
        x: f32,
        baseline: f32,
        width: Option<f32>,
        role: Role,
        within: Rect,
    ) -> (f32, f32) {
        let g = self.galley(text, l, width);
        let w = g.size().x;
        let left = match at {
            At::Left => x,
            At::Centre => x - w / 2.0,
            At::Right => x - w,
        };
        let top = baseline - first_baseline(&g);
        self.put(g, pos2(left, top), role, l.size, within);
        (left, left + w)
    }

    /// The baseline that centres a line of `size` design points on `y`.
    pub fn centre_baseline(&self, y: f32, size: f32) -> f32 {
        y + size / 18.0 * grid::BASELINE * self.s
    }

    pub fn fill(&mut self, r: Rect, radius: f32, fill: Color32) {
        self.painted(r);
        self.p.rect_filled(r, self.corner(radius), fill);
    }

    /// A corner of `radius` design points, in this look.
    pub fn corner(&self, radius: f32) -> f32 {
        if variants().square {
            0.0
        } else {
            radius * self.s
        }
    }

    /// `r` fading to the background at its right: a row that goes on.
    pub fn fade_right(&self, r: Rect) {
        let mut mesh = egui::Mesh::default();
        let dark = pal().ground;
        for (at, colour) in [(r.left_top(), Color32::TRANSPARENT), (r.right_top(), dark)] {
            mesh.colored_vertex(at, colour);
        }
        for (at, colour) in [(r.left_bottom(), Color32::TRANSPARENT), (r.right_bottom(), dark)] {
            mesh.colored_vertex(at, colour);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        self.p.add(egui::Shape::mesh(mesh));
    }

    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, colour: Color32) {
        self.painted(r);
        self.p.rect_stroke(r, self.corner(radius), Stroke::new(width * self.s, colour), StrokeKind::Inside);
    }

    pub fn hline(&self, x: egui::Rangef, y: f32) {
        self.p.hline(x, y, Stroke::new(1.0, line()));
    }

    /// The focus drawing: 10% cyan fill, a 2 point outline round `r` in its
    /// own shape and a glow outside it.
    pub fn focus(&mut self, r: Rect, radius: f32, fill: bool) {
        if cfg!(test) {
            self.log.focused.push((r, self.p.clip_rect()));
        }
        if printed() {
            if fill {
                self.lit_row(r);
            } else {
                self.marked(r);
            }
            return;
        }
        if fill {
            self.fill(r, radius, focus_fill());
        }
        let radius = self.corner(radius.min(grid::RADIUS));
        // (A printed look has a hard edge and no glow.)
        if !variants().block_focus {
            let glow = Stroke::new(4.0 * self.s, pal().accent.gamma_multiply(0.35));
            let glow = egui::epaint::RectShape::stroke(r, radius, glow, StrokeKind::Outside);
            self.p.add(glow.with_blur_width(8.0 * self.s));
        }
        self.p.rect_stroke(r, radius, Stroke::new(2.0 * self.s, pal().accent), StrokeKind::Outside);
    }

    /// The focus in a game's sheet: a white edge, the glow in its colour.
    pub fn focus_in(&mut self, r: Rect, radius: f32, edge: Color32, glow: Color32) {
        if cfg!(test) {
            self.log.focused.push((r, self.p.clip_rect()));
        }
        if printed() {
            self.lit_row(r);
            return;
        }
        self.fill(r, radius, white(16));
        let radius = self.corner(radius.min(grid::RADIUS));
        if !variants().block_focus {
            let halo = Stroke::new(4.0 * self.s, glow.gamma_multiply(0.45));
            let halo = egui::epaint::RectShape::stroke(r, radius, halo, StrokeKind::Outside);
            self.p.add(halo.with_blur_width(8.0 * self.s));
        }
        self.p.rect_stroke(r, radius, Stroke::new(2.0 * self.s, edge), StrokeKind::Outside);
    }

    /// A halftone screen of `colour` over `r`, its dots `pitch` design points
    /// apart at `angle` (radians), as large as `tone` (0 to 1) says where they
    /// stand. The screen is fixed to the page.
    pub fn halftone(&mut self, r: Rect, angle: f32, pitch: f32, colour: Color32, tone: impl Fn(egui::Pos2) -> f32) {
        let step = (pitch * self.s).max(5.0 / self.p.ctx().pixels_per_point());
        let (sin, cos) = angle.sin_cos();
        let turn = |u: f32, v: f32| pos2(u * cos - v * sin, u * sin + v * cos);
        // The screen's own rows and columns that can fall on `r`.
        let back = |p: egui::Pos2| (p.x * cos + p.y * sin, p.y * cos - p.x * sin);
        let corners = [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].map(back);
        let span = |part: fn((f32, f32)) -> f32| {
            let of = corners.map(part);
            let (low, high) = of.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
            ((low / step).floor() as i32, (high / step).ceil() as i32)
        };
        let ((u0, u1), (v0, v1)) = (span(|c| c.0), span(|c| c.1));
        let ring: [egui::Vec2; 8] = std::array::from_fn(|i| {
            let (y, x) = (i as f32 * std::f32::consts::TAU / 8.0).sin_cos();
            vec2(x, y)
        });
        let mut mesh = egui::Mesh::default();
        for u in u0..=u1 {
            for v in v0..=v1 {
                let at = turn(u as f32 * step, v as f32 * step);
                let t = if r.contains(at) { tone(at).clamp(0.0, 1.0) } else { 0.0 };
                if t <= 0.015 {
                    continue;
                }
                let size = step * 0.5 * t.sqrt() * 1.13;
                let first = mesh.vertices.len() as u32;
                for p in ring {
                    mesh.colored_vertex(at + p * size, colour);
                }
                for i in 1..7 {
                    mesh.add_triangle(first, first + i, first + i + 1);
                }
            }
        }
        self.p.add(Shape::mesh(mesh));
    }

    /// The offset block of a printed focus: below and beside `r`.
    pub fn block(&mut self, r: Rect, by: f32) {
        let by = by * super::motion::landed(self.p.ctx(), self.p.layer_id(), r);
        let below = Rect::from_min_max(pos2(r.left() + by, r.bottom()), r.max + vec2(by, by));
        let beside = Rect::from_min_max(pos2(r.right(), r.top() + by), r.max + vec2(by, 0.0));
        self.p.rect_filled(below, 0.0, pal().block);
        self.p.rect_filled(beside, 0.0, pal().block);
    }

    /// A printed focused row: reversed, a red tab at its left, the block
    /// behind. What is drawn on it takes `look::lit`'s colours.
    fn lit_row(&mut self, r: Rect) {
        self.block(r, 6.0 * self.s);
        self.p.rect_filled(r, 0.0, pal().text);
        let tab = Rect::from_min_size(r.min, vec2(6.0 * self.s, r.height()));
        self.p.rect_filled(tab, 0.0, pal().block);
    }

    /// A printed focused picture: a keyline, the block and crop marks.
    pub(super) fn marked(&mut self, r: Rect) {
        let s = self.s;
        self.keyed(r);
        let (long, gap, line) = (12.0 * s, 7.0 * s, Stroke::new(1.5 * s, pal().text));
        for (corner, out) in [
            (r.left_top(), vec2(-1.0, -1.0)),
            (r.right_top(), vec2(1.0, -1.0)),
            (r.left_bottom(), vec2(-1.0, 1.0)),
            (r.right_bottom(), vec2(1.0, 1.0)),
        ] {
            let across = [corner.x + out.x * gap, corner.x + out.x * (gap + long)];
            self.p.line_segment([pos2(across[0], corner.y), pos2(across[1], corner.y)], line);
            let down = [corner.y + out.y * gap, corner.y + out.y * (gap + long)];
            self.p.line_segment([pos2(corner.x, down[0]), pos2(corner.x, down[1])], line);
        }
    }

    /// [`marked`](Self::marked) without the corner marks, for where words
    /// stand close by.
    pub(super) fn keyed(&mut self, r: Rect) {
        let s = self.s;
        self.block(r.expand(3.0 * s), 6.0 * s);
        self.p.rect_stroke(r, 0.0, Stroke::new(3.0 * s, pal().text), StrokeKind::Outside);
    }

    /// The bar at a focused row's left.
    pub fn focus_bar(&mut self, r: Rect) {
        if printed() {
            return;
        }
        let bar = Rect::from_min_size(r.min, vec2(self.px(4.0), r.height())).shrink2(vec2(0.0, self.px(8.0)));
        self.fill(bar, 2.0, pal().accent);
    }

    /// The changed mark's square, its right edge at `x`, centred on `y`.
    pub fn square(&mut self, x: f32, y: f32) -> Rect {
        let d = self.px(grid::SQUARE);
        let r = Rect::from_min_size(pos2(x - d, y - d / 2.0), vec2(d, d));
        self.painted(r);
        self.p.rect_filled(r, 0.0, pal().accent);
        r
    }

    /// A stepper's arrow: 10 by 12, its left edge at `x`, pointing `dir`.
    pub fn arrow(&mut self, x: f32, y: f32, dir: f32, colour: Color32) {
        self.painted(Rect::from_min_size(pos2(x, y - self.px(6.0)), vec2(self.px(10.0), self.px(12.0))));
        let (w, h) = (self.px(10.0), self.px(6.0));
        let (tip, back) = if dir < 0.0 { (x, x + w) } else { (x + w, x) };
        self.p.add(Shape::convex_polygon(
            vec![pos2(tip, y), pos2(back, y - h), pos2(back, y + h)],
            colour,
            Stroke::NONE,
        ));
    }

    /// A dock cell's arrow: 12 by 7, centred on `x`, its middle at `y`,
    /// pointing up or down.
    pub fn arrow_upright(&mut self, x: f32, y: f32, up: bool, colour: Color32) {
        let (w, h) = (self.px(6.0), self.px(3.5));
        self.painted(Rect::from_center_size(pos2(x, y), vec2(2.0 * w, 2.0 * h)));
        let (tip, back) = if up { (y - h, y + h) } else { (y + h, y - h) };
        self.p.add(Shape::convex_polygon(
            vec![pos2(x, tip), pos2(x - w, back), pos2(x + w, back)],
            colour,
            Stroke::NONE,
        ));
    }

    /// A link's chevron, its right end at `x`; returns its left edge.
    pub fn chevron(&mut self, x: f32, y: f32, colour: Color32) -> f32 {
        self.painted(Rect::from_min_max(pos2(x - self.px(8.0), y - self.px(6.0)), pos2(x, y + self.px(6.0))));
        let (w, h) = (self.px(6.0), self.px(5.5));
        let stroke = Stroke::new(self.px(2.0), colour);
        let tip = x - self.px(1.0);
        self.p.add(Shape::line(vec![pos2(tip - w, y - h), pos2(tip, y), pos2(tip - w, y + h)], stroke));
        tip - w - self.px(1.0)
    }

    /// The attention mark: a yellow ring with a count (0: "!"), its left
    /// edge at `x`; returns its width.
    pub fn attention(&mut self, x: f32, y: f32, count: u32, within: Rect) -> f32 {
        let text = if count == 0 { "!".to_string() } else { count.to_string() };
        let l = look(grid::TEXT, Face::Bold, pal().yellow);
        let w = self.attention_width(count);
        let r = Rect::from_min_size(pos2(x, y - self.px(10.0)), vec2(w, self.px(20.0)));
        self.outline(r, grid::SMALL, 2.0, pal().yellow);
        // On the row's baseline, like all of its text.
        let base = y + grid::BASELINE * self.s;
        self.text(&text, l, At::Centre, r.center().x, base, None, Role::Value, within);
        w
    }

    pub fn attention_width(&self, count: u32) -> f32 {
        let text = if count == 0 { "!".to_string() } else { count.to_string() };
        (self.width(&text, look(grid::TEXT, Face::Bold, pal().yellow)) + self.px(8.0)).max(self.px(20.0))
    }
}

/// WCAG contrast over a see-through fill, for the kit's readability tests.
#[cfg(test)]
pub mod contrast {
    use egui::Color32;

    /// How light a colour is, as WCAG measures it.
    fn luminance([r, g, b]: [f32; 3]) -> f32 {
        let lin = |c: f32| {
            let c = c / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    /// `c` over `under`, as egui blends (premultiplied, display values).
    fn over(c: Color32, under: [f32; 3]) -> [f32; 3] {
        let through = 1.0 - f32::from(c.a()) / 255.0;
        let top = [c.r(), c.g(), c.b()];
        std::array::from_fn(|i| f32::from(top[i]) + under[i] * through)
    }

    /// The contrast of `ink` on `layers` over a white picture, the worst
    /// there is for light text on a see-through panel.
    pub fn over_white(ink: Color32, layers: &[Color32]) -> f32 {
        let ground = layers.iter().fold([255.0; 3], |under, c| over(*c, under));
        let (a, b) = (luminance(over(ink, ground)), luminance(ground));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}
