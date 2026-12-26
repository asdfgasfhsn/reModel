//! The kit's drawing: colours, text on a baseline, and the few shapes every
//! part is made of. Everything that sets text goes through [`Pen::text`], so
//! it is logged for the text rules.

use super::grid;
use super::log::{Log, Role, Text};
use crate::theme;
use egui::{pos2, vec2, Color32, FontFamily, FontId, Galley, Painter, Rect, Shape, Stroke, StrokeKind};
use std::sync::Arc;

pub use crate::theme::{BG, CYAN, INK, TEXT, TEXT_2, TEXT_DIM, YELLOW};
/// The top of the Marquee header's shade (its foot is [`BG`]).
pub const HEAD_TOP: Color32 = Color32::from_rgb(7, 11, 20);
/// What a lit plate is filled with.
pub const PLATE_LIT: Color32 = Color32::from_rgba_unmultiplied_const(34, 229, 255, 31);

/// A picture dimmed to `level`, shown at `strength` (0 to 1).
pub fn shaded(level: u8, strength: f32) -> Color32 {
    Color32::from_gray(level).gamma_multiply(strength)
}

/// Black over a picture, at `a`.
pub fn veil(a: u8) -> Color32 {
    Color32::from_black_alpha(a)
}

/// The logo's red, at `a`: the rail and its glow.
pub fn red(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(255, 42, 61, a)
}

/// An unavailable row's reason, a disconnected device.
pub const OFF: Color32 = Color32::from_rgb(110, 118, 135);
pub const PANEL: Color32 = theme::PANEL_FILL;
pub const EDGE: Color32 = theme::PANEL_EDGE;

pub fn white(a: u8) -> Color32 {
    Color32::from_white_alpha(a)
}

/// Channels: behind a picture that isn't there yet, the shade under its
/// title block (dark enough for the dimmest text over white), and the
/// cabinet drawing's faces (top, towards the player, side, glass) and lines.
pub const SCREEN_BEHIND: Color32 = Color32::BLACK;
pub const POOL: Color32 = Color32::from_rgba_unmultiplied_const(4, 6, 11, 212);
pub const CABINET_TONES: [Color32; 4] = [
    Color32::from_rgb(0x2b, 0x34, 0x47),
    Color32::from_rgb(0x1b, 0x22, 0x31),
    Color32::from_rgb(0x11, 0x16, 0x20),
    Color32::from_rgb(0x07, 0x09, 0x0e),
];
pub const CABINET_LINE: Color32 = Color32::from_rgb(0xdf, 0xe5, 0xf0);
/// A save's own picture, drawn as it is.
pub const PICTURE: Color32 = Color32::WHITE;
/// A save's card, under its picture.
pub const CARD: Color32 = Color32::from_rgb(14, 20, 34);

/// A hairline.
pub fn black(a: u8) -> Color32 {
    Color32::from_black_alpha(a)
}

pub fn line() -> Color32 {
    white(26)
}

/// The focus fill: cyan at 10%.
pub fn focus_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(34, 229, 255, 26)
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
        let size = l.size * self.s;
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
        let colour = g.job.sections.first().map_or(TEXT, |s| s.format.color);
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
        self.p.galley(top, g, TEXT);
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
        self.p.rect_filled(r, radius * self.s, fill);
    }

    /// `r` fading to the background at its right: a row that goes on.
    pub fn fade_right(&self, r: Rect) {
        let mut mesh = egui::Mesh::default();
        let dark = Color32::from_rgba_premultiplied(BG.r(), BG.g(), BG.b(), 255);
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
        self.p.rect_stroke(r, radius * self.s, Stroke::new(width * self.s, colour), StrokeKind::Inside);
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
        if fill {
            self.fill(r, radius, focus_fill());
        }
        let radius = radius.min(grid::RADIUS) * self.s;
        let glow = Stroke::new(4.0 * self.s, CYAN.gamma_multiply(0.35));
        let glow = egui::epaint::RectShape::stroke(r, radius, glow, StrokeKind::Outside);
        self.p.add(glow.with_blur_width(8.0 * self.s));
        self.p.rect_stroke(r, radius, Stroke::new(2.0 * self.s, CYAN), StrokeKind::Outside);
    }

    /// The focus in a game's sheet: a white edge, the glow in its colour.
    pub fn focus_in(&mut self, r: Rect, radius: f32, edge: Color32, glow: Color32) {
        if cfg!(test) {
            self.log.focused.push((r, self.p.clip_rect()));
        }
        self.fill(r, radius, white(16));
        let radius = radius.min(grid::RADIUS) * self.s;
        let halo = Stroke::new(4.0 * self.s, glow.gamma_multiply(0.45));
        let halo = egui::epaint::RectShape::stroke(r, radius, halo, StrokeKind::Outside);
        self.p.add(halo.with_blur_width(8.0 * self.s));
        self.p.rect_stroke(r, radius, Stroke::new(2.0 * self.s, edge), StrokeKind::Outside);
    }

    /// The bar at a focused row's left.
    pub fn focus_bar(&mut self, r: Rect) {
        let bar = Rect::from_min_size(r.min, vec2(self.px(4.0), r.height())).shrink2(vec2(0.0, self.px(8.0)));
        self.fill(bar, 2.0, CYAN);
    }

    /// The changed mark's square, its right edge at `x`, centred on `y`.
    pub fn square(&mut self, x: f32, y: f32) -> Rect {
        let d = self.px(grid::SQUARE);
        let r = Rect::from_min_size(pos2(x - d, y - d / 2.0), vec2(d, d));
        self.painted(r);
        self.p.rect_filled(r, 0.0, CYAN);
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
        let l = look(grid::TEXT, Face::Bold, YELLOW);
        let w = self.attention_width(count);
        let r = Rect::from_min_size(pos2(x, y - self.px(10.0)), vec2(w, self.px(20.0)));
        self.outline(r, grid::SMALL, 2.0, YELLOW);
        // On the row's baseline, like all of its text.
        let base = y + grid::BASELINE * self.s;
        self.text(&text, l, At::Centre, r.center().x, base, None, Role::Value, within);
        w
    }

    pub fn attention_width(&self, count: u32) -> f32 {
        let text = if count == 0 { "!".to_string() } else { count.to_string() };
        (self.width(&text, look(grid::TEXT, Face::Bold, YELLOW)) + self.px(8.0)).max(self.px(20.0))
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
