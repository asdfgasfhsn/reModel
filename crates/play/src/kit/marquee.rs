//! The Marquee header (docs/ui-kit.md): the launcher's four places as lit
//! plates cut on the logo's slant, the logo's red bar as a rail that runs to
//! the chosen one, and the places side by side under it, sliding.

use super::bar::Cap;
use super::grid;
use super::log::{Log, Role};
use super::motion::{self, Pace, Value};
use super::pen::{self, look, At, Face, Pen};
use crate::look::{pal, printed, variants};
use egui::{pos2, vec2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, TextureId, Ui};

/// The header's height, design points.
pub const HEADER_H: f32 = 64.0;
/// The logo's height on the header, design points.
pub const LOGO_H: f32 = 34.0;
/// The names shown for the two views of the games: here and nowhere else.
pub const SHOWCASE: &str = "Showcase";
pub const LIBRARY: &str = "Library";
/// The places, in order along the header.
pub const PLACES: [&str; 4] = [SHOWCASE, LIBRARY, "Together", "Settings"];
/// Between two places side by side.
const APART: f32 = 14.0;

const PLATE_H: f32 = 38.0;
const PLATE_TOP: f32 = 13.0;
const PLATE_PAD: f32 = 20.0;
const PLATE_GAP: f32 = 10.0;
/// The plates' lean: tan 14 degrees.
const LEAN: f32 = 0.249;
/// A plate coming on flickers like a tube.
const FLICKER: f64 = 0.26;

/// What the header keeps between frames.
#[derive(Default)]
pub struct State {
    /// Where the row of places is, as a place's number.
    at: Value,
    rail_x: Value,
    rail_w: Value,
    chosen: usize,
    /// In a jump past other places: the place left, and where in the row it
    /// stands meanwhile, beside the new one.
    stand: Option<(usize, usize)>,
    since: f64,
    /// The window the rail was placed in: in another it is put, not run.
    sized: (f32, f32),
    started: bool,
}

/// The header of one frame.
pub struct Header<'a> {
    /// The logo and its width over its height.
    pub logo: Option<(TextureId, f32)>,
    /// The chosen place, in [`PLACES`].
    pub place: usize,
    /// At the right: "3 of 96".
    pub who: &'a str,
    /// A filter is on, and `who` stands out.
    pub filtered: bool,
    /// A game hosted on the network, in place of `who`.
    pub banner: Option<&'a str>,
    /// LB and RB, or their keys.
    pub caps: [Cap; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    Place(usize),
    Banner,
}

/// Where the places stand: between the header and the hint bar, a margin at
/// each side for the edge of the next one.
pub fn pane(full: Rect, s: f32) -> Rect {
    let (left, _) = grid::frame(full, s);
    let peek = (left - full.left() - 12.0 * s).max(18.0 * s);
    Rect::from_min_max(
        pos2(full.left() + peek, full.top() + HEADER_H * s),
        pos2(full.right() - peek, full.bottom() - grid::HINT_H * s),
    )
}

/// From one place's left edge to the next's.
pub fn step(full: Rect, s: f32) -> f32 {
    pane(full, s).width() + APART * s
}

impl State {
    /// Move towards `place`; where the row is now.
    pub fn go(&mut self, ctx: &egui::Context, place: usize) -> f32 {
        let (now, reduced) = (ctx.input(|i| i.time), motion::reduced(ctx));
        if !self.started {
            self.at.jump(place as f32);
            (self.chosen, self.since, self.started) = (place, f64::NEG_INFINITY, true);
        }
        if place != self.chosen {
            // Straight from one to the other: none between flies past.
            self.stand = None;
            if place.abs_diff(self.chosen) > 1 && !reduced {
                let beside = if place > self.chosen { place - 1 } else { place + 1 };
                self.stand = Some((self.chosen, beside));
                self.at.jump(beside as f32);
            }
            (self.chosen, self.since) = (place, now);
        }
        // (Print cuts from one place to the next.)
        if printed() {
            self.at.jump(place as f32);
        }
        self.at.travel(place as f32, Pace::Shift, now, reduced);
        if !self.at.moving(now) {
            self.stand = None;
        }
        self.at.drive(ctx)
    }

    /// Where the place `i` stands in the row, if it is in it just now.
    pub fn slot(&self, i: usize) -> Option<f32> {
        match self.stand {
            Some((place, slot)) if place == i => Some(slot as f32),
            Some((_, slot)) if slot == i => None,
            _ => Some(i as f32),
        }
    }

    /// Where the row is, as a place's number.
    pub fn at(&self, now: f64) -> f32 {
        self.at.get(now)
    }

    /// Whether the row stands at `place`, nothing sliding.
    pub fn rests_at(&self, now: f64, place: usize) -> bool {
        self.started && (self.at.get(now) - place as f32).abs() < 1e-3
    }

    /// The chosen plate's brightness while it comes on.
    fn flicker(&self, ctx: &egui::Context) -> f32 {
        let t = (ctx.input(|i| i.time) - self.since) / FLICKER;
        if motion::reduced(ctx) || !(0.0..1.0).contains(&t) {
            return 1.0;
        }
        ctx.request_repaint();
        match t {
            t if t < 0.18 => 0.25,
            t if t < 0.30 => 1.0,
            t if t < 0.46 => 0.4,
            _ => 1.0,
        }
    }
}

/// How strongly the place `i` shows while the row is at `at`. A place beside
/// the chosen one is drawn only while a slide is under way, and fades with it.
pub fn strength(slot: f32, at: f32) -> f32 {
    let off = (slot - at).abs().min(1.0);
    1.0 - off * off
}

/// Print: how long the double rule takes to draw across, on a new place.
const RULE: f64 = 0.16;

/// The printed header's foot: a heavy rule and a hair one on the paper.
fn double_rule(pen: &Pen, across: egui::Rangef, top: f32, paper: Color32, ink: Color32) {
    let s = pen.s;
    let p = crate::stage::ground(&pen.p);
    let strip = |from: f32, to: f32| Rect::from_x_y_ranges(across, egui::Rangef::new(top + from * s, top + to * s));
    p.rect_filled(strip(0.0, 7.0), 0.0, paper);
    p.rect_filled(strip(2.0, 5.0), 0.0, ink);
    p.rect_filled(strip(6.0, 7.0), 0.0, ink);
}

/// A plate's corners, leaning as the logo does.
fn plate(r: Rect) -> Vec<Pos2> {
    let lean = r.height() * LEAN / 2.0;
    vec![
        pos2(r.left() + lean, r.top()),
        pos2(r.right() + lean, r.top()),
        pos2(r.right() - lean, r.bottom()),
        pos2(r.left() - lean, r.bottom()),
    ]
}

fn band_fill(pen: &Pen, band: Rect) {
    // (Across the window, and up to its top, past the stage.)
    let ctx = pen.p.ctx();
    let p = crate::stage::ground(&pen.p);
    let wide = crate::stage::to_window(ctx, band);
    if wide.top() < band.top() {
        p.rect_filled(Rect::from_min_max(wide.min, pos2(wide.right(), band.top())), 0.0, pal().head_top);
    }
    let band = Rect::from_min_max(pos2(wide.left(), band.top()), pos2(wide.right(), band.bottom()));
    let mut fill = egui::Mesh::default();
    fill.colored_vertex(band.left_top(), pal().head_top);
    fill.colored_vertex(band.right_top(), pal().head_top);
    fill.colored_vertex(band.left_bottom(), pal().ground);
    fill.colored_vertex(band.right_bottom(), pal().ground);
    fill.add_triangle(0, 1, 2);
    fill.add_triangle(1, 3, 2);
    p.add(Shape::mesh(fill));
}

/// The logo at `left`, around `mid`: where what follows it starts.
fn draw_logo(pen: &Pen, ctx: &egui::Context, s: f32, left: f32, mid: f32, logo: Option<(TextureId, f32)>) -> f32 {
    let Some((texture, aspect)) = logo else { return left };
    // Pixel for pixel: the texture was made at this size.
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let tall = snap(LOGO_H * s);
    let r = Rect::from_min_size(pos2(snap(left), snap(mid - tall / 2.0)), vec2(tall * aspect, tall));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    pen.p.image(texture, r, uv, Color32::WHITE);
    r.right() + 24.0 * s
}

/// Draw the header over the top of `full`.
pub(super) fn header(state: &mut State, log: &mut Log, ui: &mut Ui, s: f32, full: Rect, h: &Header) -> Option<Clicked> {
    let paper = pal().ground;
    let ink = pal().text;
    let _band = crate::look::band();
    let ctx = ui.ctx().clone();
    let (now, reduced) = (ctx.input(|i| i.time), motion::reduced(&ctx));
    let (left, right) = grid::frame(full, s);
    let band = Rect::from_min_size(full.min, vec2(full.width(), HEADER_H * s));
    let mut clicked = None;
    let flicker = state.flicker(&ctx);
    let mut pen = Pen::new(ui, s, log);
    band_fill(&pen, band);
    let mid = band.top() + (PLATE_TOP + PLATE_H / 2.0) * s;
    let mut x = draw_logo(&pen, &ctx, s, left, mid, h.logo);
    let hit =
        |ui: &Ui, id: &str, i: usize, r: Rect| ui.interact(r, Id::unique(("marquee", id, i)), Sense::CLICK).clicked();
    // LB and RB at the two ends: a click goes one along. In Settings they are
    // its tabs', which show them: here their room is kept, empty.
    let ours = h.place + 1 < PLACES.len();
    let cap = |pen: &mut Pen, x: f32, c: &Cap| {
        let w = if ours { pen.cap(c, x, mid, band) } else { pen.cap_width(c) };
        (Rect::from_min_max(pos2(x, band.top()), pos2(x + w, band.bottom())), x + w)
    };
    let (r, end) = cap(&mut pen, x, &h.caps[0]);
    if ours && hit(ui, "cap", 0, r) && h.place > 0 {
        clicked = Some(Clicked::Place(h.place - 1));
    }
    x = end + 16.0 * s;
    let mut chosen = Rect::NOTHING;
    for (i, name) in PLACES.iter().enumerate() {
        let lit = i == h.place;
        let l = look(18.0, Face::Title, if lit { pal().on_plate } else { pal().text_dim });
        let w = pen.width(name, l) + 2.0 * PLATE_PAD * s;
        let r = Rect::from_min_size(pos2(x, band.top() + PLATE_TOP * s), vec2(w, PLATE_H * s));
        if lit && variants().flat_plate {
            chosen = r;
            let block = plate(r.translate(vec2(5.0, 5.0) * s));
            pen.p.add(Shape::convex_polygon(block, pal().block, Stroke::NONE));
            pen.p.add(Shape::convex_polygon(plate(r), pal().plate_lit, Stroke::NONE));
        } else if lit {
            chosen = r;
            // A glow: two soft strokes under the edge.
            for (width, alpha) in [(9.0, 22.0), (4.5, 55.0)] {
                let glow = pal().accent.gamma_multiply(alpha / 255.0 * flicker);
                pen.p.add(Shape::closed_line(plate(r), Stroke::new(width * s, glow)));
            }
            let edge = Stroke::new(1.5 * s, pal().accent.gamma_multiply(flicker));
            pen.p.add(Shape::convex_polygon(plate(r), pal().plate_lit.gamma_multiply(flicker), edge));
        } else {
            let edge = Stroke::new(1.5 * s, pal().plate_edge);
            let fill = if variants().flat_plate { Color32::TRANSPARENT } else { pen::white(8) };
            pen.p.add(Shape::convex_polygon(plate(r), fill, edge));
        }
        let base = pen.centre_baseline(r.center().y, 18.0);
        pen.text(name, l, At::Centre, r.center().x, base, None, Role::Value, band);
        if hit(ui, "plate", i, r) {
            clicked = Some(Clicked::Place(i));
        }
        x = r.right() + PLATE_GAP * s;
    }
    let (r, end) = cap(&mut pen, x + 2.0 * s, &h.caps[1]);
    if ours && hit(ui, "cap", 1, r) {
        clicked = Some(Clicked::Place(h.place + 1));
    }
    // The rail, and the lit length of it under the chosen plate.
    let y = band.bottom() - 1.0 * s;
    let across = crate::stage::to_window(&ctx, band).x_range();
    if printed() {
        let t =
            if motion::reduced(&ctx) { 1.0 } else { ((ctx.input(|i| i.time) - state.since) / RULE).clamp(0.0, 1.0) };
        if t < 1.0 {
            ctx.request_repaint();
        }
        let drawn = egui::Rangef::new(across.min, across.min + across.span() * t as f32);
        double_rule(&pen, drawn, band.bottom(), paper, ink);
    } else {
        crate::stage::ground(&pen.p).hline(across, y, Stroke::new(2.0 * s, pal().rail));
    }
    let (to_x, to_w) = (chosen.left() - 4.0 * s, chosen.width() + 8.0 * s);
    if state.sized != (full.width(), full.height()) {
        state.sized = (full.width(), full.height());
        state.rail_x.jump(to_x);
        state.rail_w.jump(to_w);
    }
    state.rail_x.travel(to_x, Pace::Shift, now, reduced);
    state.rail_w.travel(to_w, Pace::Shift, now, reduced);
    let lit = Rect::from_min_size(pos2(state.rail_x.drive(&ctx), y - 2.0 * s), vec2(state.rail_w.drive(&ctx), 4.0 * s));
    if printed() {
        // (No lit piece of rail: the lit plate says it.)
    } else if variants().flat_plate {
        pen.p.rect_filled(lit.expand2(vec2(0.0, 1.0 * s)), 0.0, pal().rail_lit);
    } else {
        for (grow, alpha) in [(5.0, 30), (2.0, 70)] {
            pen.p.rect_filled(lit.expand(grow * s), (2.0 + grow) * s, pen::red(alpha));
        }
        pen.p.rect_filled(lit, 2.0 * s, pen::red(255));
    }
    // At the right, what is shown or who is hosting.
    let base = pen.centre_baseline(mid, grid::TEXT);
    let room = right - end - 24.0 * s;
    if let Some(banner) = h.banner {
        let l = look(grid::TEXT, Face::Semi, pal().text);
        let (from, _) = pen.text(banner, l, At::Right, right, base, Some(room), Role::Other, band);
        if hit(ui, "banner", 0, Rect::from_min_max(pos2(from, band.top()), pos2(right, band.bottom()))) {
            clicked = Some(Clicked::Banner);
        }
    } else if room > 40.0 * s {
        let colour = if h.filtered { pal().text_2 } else { pal().text_dim };
        let l = look(grid::TEXT, Face::Regular, colour);
        pen.text(h.who, l, At::Right, right, base, Some(room), Role::Value, band);
    }
    clicked
}

/// The header over a game's page: the logo, "B Games › Title" where the
/// plates stand, and the rail (`then`: a further step, "Game settings"). True
/// when what Back goes to was clicked.
pub(super) fn crumb(
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    full: Rect,
    logo: Option<(TextureId, f32)>,
    (back, home): (&Cap, &str),
    (title, then): (&str, Option<&str>),
) -> bool {
    let paper = pal().ground;
    let ink = pal().text;
    let _band = crate::look::band();
    let ctx = ui.ctx().clone();
    let (left, right) = grid::frame(full, s);
    let band = Rect::from_min_size(full.min, vec2(full.width(), HEADER_H * s));
    let mut pen = Pen::new(ui, s, log);
    band_fill(&pen, band);
    let mid = band.top() + (PLATE_TOP + PLATE_H / 2.0) * s;
    let mut x = draw_logo(&pen, &ctx, s, left, mid, logo);
    let from = x;
    x += pen.cap(back, x, mid, band) + 10.0 * s;
    let base = pen.centre_baseline(mid, 18.0);
    let dim = look(18.0, Face::Title, pal().text_dim);
    let (_, end) = pen.text(home, dim, At::Left, x, base, None, Role::Other, band);
    let hit = Rect::from_min_max(pos2(from, band.top()), pos2(end, band.bottom()));
    x = end + 10.0 * s;
    pen.arrow(x, mid, 1.0, pal().text_dim);
    x += 20.0 * s;
    let l = look(18.0, Face::Title, pal().text);
    match then {
        None => {
            pen.text(title, l, At::Left, x, base, Some(right - x), Role::Value, band);
        }
        Some(then) => {
            // (The name gives way first, then the step.)
            let room = (right - x - 30.0 * s - pen.width(then, l)).max(0.0);
            let (_, end) = pen.text(title, dim, At::Left, x, base, Some(room), Role::Value, band);
            x = end + 10.0 * s;
            pen.arrow(x, mid, 1.0, pal().text_dim);
            x += 20.0 * s;
            pen.text(then, l, At::Left, x, base, Some((right - x).max(0.0)), Role::Other, band);
        }
    }
    let across = crate::stage::to_window(&ctx, band).x_range();
    if printed() {
        let across = crate::stage::to_window(&ctx, band).x_range();
        double_rule(&pen, across, band.bottom(), paper, ink);
    } else {
        crate::stage::ground(&pen.p).hline(across, band.bottom() - 1.0 * s, Stroke::new(2.0 * s, pen::red(140)));
    }
    ui.interact(hit, Id::unique("marquee-crumb"), Sense::CLICK).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::pen::contrast::over_white;
    use crate::theme;

    #[test]
    fn plate_names_read_on_their_plates() {
        crate::look::in_each(|_| {
            // (The header is opaque: white behind it changes nothing.)
            for under in [pal().head_top, pal().ground] {
                assert!(over_white(pal().on_plate, &[under, pal().plate_lit]) >= 4.5);
                assert!(over_white(pal().text_dim, &[under, pen::white(8)]) >= 4.5);
            }
        });
    }

    #[test]
    fn places_stand_side_by_side_and_show_only_while_sliding() {
        for size in [vec2(1280.0, 720.0), vec2(1024.0, 768.0), vec2(3440.0, 1440.0)] {
            let full = Rect::from_min_size(Pos2::ZERO, size);
            let s = theme::scale_for(size.y);
            let p = pane(full, s);
            assert!(p.left() >= 18.0 * s - 0.01 && (p.left() - (full.right() - p.right())).abs() < 0.01, "{size:?}");
            assert!((p.top() - HEADER_H * s).abs() < 0.01);
            // The frame's text edge is inside the pane.
            assert!(grid::frame(full, s).0 >= p.left());
        }
        assert_eq!(strength(1.0, 1.0), 1.0);
        assert_eq!((strength(0.0, 1.0), strength(2.0, 1.0)), (0.0, 0.0));
        assert!(strength(1.0, 1.5) > 0.5 && strength(2.0, 1.5) > 0.5);
    }

    #[test]
    fn a_new_window_size_puts_the_rail_under_its_plate_at_once() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut state = State::default();
        let (mut log, header_of) = (Log::default(), || Header {
            logo: None,
            place: 1,
            who: "",
            filtered: false,
            banner: None,
            caps: [Cap::Key("LB"), Cap::Key("RB")],
        });
        for size in [vec2(1280.0, 720.0), vec2(3440.0, 1440.0)] {
            let full = Rect::from_min_size(Pos2::ZERO, size);
            let input = egui::RawInput { screen_rect: Some(full), time: Some(1.0), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                header(&mut state, &mut log, ui, theme::scale_for(size.y), full, &header_of());
            });
            out.textures_delta.clear();
            assert!(!state.rail_x.moving(1.0) && !state.rail_w.moving(1.0), "{size:?}");
        }
    }

    #[test]
    fn the_row_of_places_slides_and_the_first_frame_does_not() {
        let ctx = egui::Context::default();
        let mut state = State::default();
        let frame = |ctx: &egui::Context, state: &mut State, time: f64, place: usize| {
            let input = egui::RawInput { time: Some(time), predicted_dt: 0.0, ..Default::default() };
            let mut at = 0.0;
            let mut out = ctx.run_ui(input, |ui| at = state.go(ui.ctx(), place));
            out.textures_delta.clear();
            at
        };
        assert_eq!(frame(&ctx, &mut state, 1.0, 1), 1.0);
        assert_eq!(frame(&ctx, &mut state, 2.0, 2), 1.0);
        let mid = frame(&ctx, &mut state, 2.12, 2);
        assert!(mid > 1.0 && mid < 2.0, "{mid}");
        assert_eq!(frame(&ctx, &mut state, 2.5, 2), 2.0);
        // Past other places, straight: the one left stands beside the new
        // one, and none between is in the row.
        assert_eq!(frame(&ctx, &mut state, 3.0, 0), 1.0);
        assert_eq!([0, 1, 2, 3].map(|i| state.slot(i)), [Some(0.0), None, Some(1.0), Some(3.0)]);
        assert_eq!(frame(&ctx, &mut state, 3.5, 0), 0.0);
        assert_eq!(state.slot(2), Some(2.0));
        motion::set_reduced(&ctx, true);
        assert_eq!(frame(&ctx, &mut state, 4.0, 3), 3.0);
        assert_eq!(state.slot(2), Some(2.0));
    }
}
