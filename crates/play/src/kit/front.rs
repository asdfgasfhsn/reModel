//! The launcher's places, side by side under the Marquee header: a game's
//! channel, the Wall of covers, playing together (and Settings, which is the
//! menu's page), with the hint bar. The launcher says what is there ([`Front`]);
//! this draws it and reports the mouse ([`Event`]). The pad and the keyboard
//! are the launcher's own: the focus is its selected game, so no widget here
//! takes it.

use super::bar::{self, Rank};
pub use super::bar::{Cap, HINTS};
use super::grid;
use super::log::Role;
use super::marquee;
use super::pen::{self, look, At, Face, Pen};
use super::poster::{self, Tile};
use super::spec::Tab;
use super::{Cx, Kit, Press, Source};
use crate::launcher::Nav;
use egui::{pos2, vec2, Color32, Context, Id, Mesh, Rect, Sense, Shape, TextureId, Ui};

/// The filters' band and the Wall's name line, design points, the Wall's
/// from the top of its place.
const FILTER_TOP: f32 = 8.0;
const FILTER_H: f32 = 43.0;
const WALL_TOP: f32 = 75.0;
const LINE_H: f32 = 44.0;
/// The shade under the title block: a fade, then this much solid fill,
/// which holds all of its text.
const SHADE_H: f32 = 230.0;
const SOLID_H: f32 = 120.0;
/// What is behind the text over a moving picture: see-through, and dark
/// enough that the dimmest text reads over pure white (tested).
const DIM_ALPHA: u8 = 150;
const SHADE_FILL: Color32 = Color32::from_rgba_unmultiplied_const(4, 6, 11, 245);

/// An entry of the hint bar: its caps, what it does, the press a click on it
/// makes, and whether it goes first when the bar is full (what only says how
/// to move; never a button's).
#[derive(Clone, Debug)]
pub struct Hint {
    pub cap: Cap,
    pub what: String,
    pub spare: bool,
    pub press: Nav,
}

#[derive(Clone, Debug)]
pub struct Front {
    /// The logo and its width over its height.
    pub logo: Option<(TextureId, f32)>,
    /// The chosen place, in [`marquee::PLACES`].
    pub place: usize,
    /// At the bar's right: "3 of 96".
    pub who: String,
    /// A filter is on, and `who` stands out.
    pub filtered: bool,
    /// A game hosted on the network, in place of `who`; a click joins.
    pub banner: Option<String>,
    pub hints: Vec<Hint>,
    /// The hint bar is left to what lies over this (the menu's).
    pub covered: bool,
    /// Dimmed, for what lies over it: the Wall behind a game's panel.
    pub dim: bool,
    /// The chosen place.
    pub body: Body,
    /// The others, by their place: drawn faint at the sides, taking no input.
    pub beside: Vec<(usize, Body)>,
}

#[derive(Clone, Debug)]
pub enum Body {
    Channel(Channel),
    Wall(Wall),
    Together(Together),
    /// Settings: the menu's page lies here; beside it, only its edge.
    Settings,
}

/// Playing together: what there is to say.
#[derive(Clone, Debug)]
pub struct Together {
    pub columns: [Column; 3],
    /// The focused row: its list and place in it.
    pub at: (usize, usize),
}

/// One of Together's lists: rows of a game and what to say of it, or what
/// stands in an empty one.
#[derive(Clone, Debug)]
pub struct Column {
    pub title: &'static str,
    pub rows: Vec<(String, String)>,
    pub empty: Vec<&'static str>,
}

/// The live preview: its texture and the picture's part of it.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub texture: TextureId,
    pub uv: Rect,
    pub alpha: f32,
}

/// What stands for the game until its preview runs.
#[derive(Clone, Copy, Debug)]
pub enum Still {
    /// Its cover, whole, over a blurred copy.
    Cover(Option<TextureId>, Option<TextureId>),
    /// It has none: its title on a plain panel.
    Title,
}

#[derive(Clone, Debug)]
pub struct Channel {
    /// The picture's width over its height.
    pub aspect: f32,
    pub live: Option<Live>,
    pub still: Still,
    /// Bezels are on: the game's (and its width over its height), else a
    /// plain one.
    pub bezel: Option<Option<(TextureId, f32)>>,
    pub title: String,
    /// "Model 2 · 1994 · Racing".
    pub facts: String,
    /// "Not played yet", after the facts; or what is being waited for.
    pub state: String,
    /// "Version 1 of 3" and its name.
    pub version: Option<(String, String)>,
    /// The bar's and the title's opacity (they fade when left alone).
    pub shown: f32,
}

#[derive(Clone, Debug)]
pub struct Wall {
    pub filters: Vec<String>,
    pub filter: usize,
    pub tiles: Vec<Tile>,
    pub cursor: usize,
    /// The focused game: its name and its facts.
    pub line: (String, String),
    /// The first row shown, when they scroll.
    pub first_row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A click that stands for a press: a hint, an end cap, an arrow at the
    /// picture's side, the version's arrows, the wheel.
    Press(Nav),
    /// A plate, a cap, or the edge of the place beside.
    Place(usize),
    Filter(usize),
    /// A tile clicked, and the chosen one clicked.
    Tile(usize),
    Play(usize),
    Banner,
    /// A row of Together: its list and place in it.
    Row(usize, usize),
    /// How the Wall was packed.
    Packed {
        cols: usize,
        first_row: usize,
    },
}

/// A press the kit's own caps and hint bar queue, as the launcher's.
fn nav_of(press: Press) -> Option<Nav> {
    Some(match press {
        Press::Left => Nav::Left,
        Press::Right => Nav::Right,
        Press::Up => Nav::Up,
        Press::Down => Nav::Down,
        Press::Accept => Nav::Accept,
        Press::Back => Nav::Back,
        Press::SectionPrev => Nav::PrevGroup,
        Press::SectionNext => Nav::NextGroup,
        Press::SubPrev => Nav::PrevFilter,
        Press::SubNext => Nav::NextFilter,
        Press::SaveFor => Nav::Saves,
        Press::Extra => Nav::Continue,
        Press::Options => Nav::Settings,
        Press::Find => Nav::View,
        Press::Tune | Press::Remove | Press::Undo => return None,
    })
}

fn press_of(nav: Nav) -> Press {
    match nav {
        Nav::Start | Nav::Settings => Press::Options,
        Nav::View => Press::Find,
        other => Press::from_nav(other),
    }
}

impl Kit {
    /// The Wall's focused tile, as it was last drawn.
    pub fn tile(&self) -> Option<Rect> {
        self.st.tile
    }

    /// Draw a view of the launcher over the whole window, its caps the
    /// pad's (`pad`) or the keys'.
    pub fn front(&mut self, ctx: &Context, front: &Front, pad: bool) -> Vec<Event> {
        let full = ctx.content_rect();
        let s = crate::theme::scale(ctx);
        let time = ctx.input(|i| i.time);
        self.log = super::log::Log::default();
        self.st.source = if pad { Source::Pad } else { Source::Keys };
        self.st.queued.clear();
        let mut cx = Cx {
            st: &mut self.st,
            log: &mut self.log,
            out: Vec::new(),
            s,
            narrow: full.width() / s < grid::NARROW,
            time,
            covered: false,
            foot: full.bottom() - grid::HINT_H * s,
            figure: None,
            typed: None,
            dock: None,
            foot_rect: None,
            inert: false,
            under_header: false,
        };
        let mut out = Vec::new();
        let at = cx.st.marquee.go(ctx, front.place);
        let (pane, step) = (marquee::pane(full, s), marquee::step(full, s));
        let area = egui::Area::new(Id::unique("launcher-front")).fixed_pos(full.min).constrain(false).fade_in(false);
        area.order(egui::Order::Background).show(ctx, |ui| {
            ui.allocate_rect(full, Sense::hover());
            let (left, right) = grid::frame(full, s);
            // The chosen one last, over the others' edges.
            let others = front.beside.iter().map(|(i, b)| (*i, b));
            for (i, body) in others.chain([(front.place, &front.body)]) {
                let dx = (i as f32 - at) * step;
                let r = pane.translate(vec2(dx, 0.0));
                if r.right() <= full.left() || r.left() >= full.right() {
                    continue;
                }
                let current = i == front.place;
                ui.scope(|ui| {
                    ui.set_clip_rect(r.intersect(full));
                    ui.set_opacity(marquee::strength(i, at));
                    let edges = (left + dx, right + dx);
                    if current {
                        place(&mut cx, ui, body, r, edges, &mut out);
                    } else {
                        // Seen, not used: its events and its text are dropped.
                        let log = std::mem::take(cx.log);
                        cx.inert = true;
                        place(&mut cx, ui, body, r, edges, &mut Vec::new());
                        cx.inert = false;
                        *cx.log = log;
                    }
                });
            }
            // A click on the edge of the one beside goes there.
            if !front.covered {
                let beside = [
                    (front.place.checked_sub(1), Rect::from_min_max(pos2(full.left(), pane.top()), pane.left_bottom())),
                    (
                        Some(front.place + 1).filter(|p| *p < marquee::PLACES.len()),
                        Rect::from_min_max(pane.right_top(), pos2(full.right(), pane.bottom())),
                    ),
                ];
                for (to, r) in beside {
                    if let Some(to) = to {
                        if click(ui, ("beside", to), r).clicked() {
                            out.push(Event::Place(to));
                        }
                    }
                }
            }
            if front.dim {
                ui.painter().rect_filled(pane, 0.0, Color32::from_black_alpha(DIM_ALPHA));
            }
            header(&mut cx, ui, front, full, pad, &mut out);
            if !front.covered {
                foot(&mut cx, ui, front, full);
            }
        });
        out.extend(std::mem::take(&mut cx.st.queued).into_iter().filter_map(nav_of).map(Event::Press));
        if !out.iter().all(|e| matches!(e, Event::Packed { .. })) {
            ctx.request_repaint();
        }
        out
    }
}

#[cfg(test)]
impl Kit {
    /// The Wall's tiles as the last frame painted them, the focused one last.
    pub fn tiles(&self) -> Vec<Rect> {
        let tile = |t: &&Rect| (t.height() / t.width() - 1.5).abs() < 0.01;
        self.log.painted.iter().filter(tile).copied().collect()
    }
}

/// The page frame's edges, for the launcher's tests.
#[cfg(test)]
pub fn frame(screen: Rect, s: f32) -> (f32, f32) {
    grid::frame(screen, s)
}

/// A click on a tile chooses its game; on the chosen one it plays.
fn tile_click(resp: &egui::Response, i: usize, chosen: bool, out: &mut Vec<Event>) {
    if resp.clicked() {
        out.push(if chosen { Event::Play(i) } else { Event::Tile(i) });
    }
}

/// A click target.
fn click(ui: &Ui, id: impl std::hash::Hash + std::fmt::Debug, r: Rect) -> egui::Response {
    ui.interact(r, Id::unique(("front", id)), Sense::CLICK)
}

fn header(cx: &mut Cx, ui: &mut Ui, front: &Front, full: Rect, pad: bool, out: &mut Vec<Event>) {
    let header = marquee::Header {
        logo: front.logo,
        place: front.place,
        who: &front.who,
        filtered: front.filtered,
        banner: front.banner.as_deref(),
        caps: if pad { [Cap::Key("LB"), Cap::Key("RB")] } else { [Cap::Key("Q"), Cap::Key("E")] },
    };
    out.extend(marquee::header(&mut cx.st.marquee, cx.log, ui, cx.s, full, &header).map(|c| match c {
        marquee::Clicked::Place(i) => Event::Place(i),
        marquee::Clicked::Banner => Event::Banner,
    }));
}

/// The place's own content in `pane`, its text on `edges` (the page frame's,
/// moved with it).
fn place(cx: &mut Cx, ui: &mut Ui, body: &Body, pane: Rect, edges: (f32, f32), out: &mut Vec<Event>) {
    match body {
        Body::Channel(c) => channel(cx, ui, c, pane, edges, out),
        Body::Wall(w) => wall(cx, ui, w, pane, edges, out),
        Body::Together(t) => together(cx, ui, t, pane, edges, out),
        Body::Settings => {
            let s = cx.s;
            let pen = Pen::new(ui, s, cx.log);
            pen.p.rect_filled(pane.shrink(1.0), 0.0, pen::PANEL);
            pen.p.rect_stroke(pane.shrink(1.0), 0.0, egui::Stroke::new(1.0, pen::EDGE), egui::StrokeKind::Inside);
        }
    }
}

fn together(cx: &mut Cx, ui: &mut Ui, t: &Together, pane: Rect, (left, right): (f32, f32), out: &mut Vec<Event>) {
    let s = cx.s;
    let gap = 32.0 * s;
    let wide = (right - left - 2.0 * gap) / 3.0;
    let (top, row) = (pane.top() + 96.0 * s, 56.0 * s);
    let fit = (((pane.bottom() - 28.0 * s - top) / row).floor() as usize).max(1);
    for (c, column) in t.columns.iter().enumerate() {
        let x = left + c as f32 * (wide + gap);
        let mut pen = Pen::new(ui, s, cx.log);
        let title = look(24.0, Face::Bold, pen::TEXT);
        pen.text(column.title, title, At::Left, x, pane.top() + 56.0 * s, Some(wide), Role::Heading, pane);
        pen.hline(egui::Rangef::new(x, x + wide), pane.top() + 76.0 * s);
        if column.rows.is_empty() {
            for (i, line) in column.empty.iter().enumerate() {
                let l = look(18.0, Face::Regular, pen::TEXT_2);
                let base = top + (32.0 + i as f32 * 28.0) * s;
                pen.text(line, l, At::Left, x, base, Some(wide), Role::Help, pane);
            }
            continue;
        }
        // (The focused list scrolls to keep its row in sight.)
        let first = if t.at.0 == c { (t.at.1 + 1).saturating_sub(fit) } else { 0 };
        for (i, (name, note)) in column.rows.iter().enumerate().skip(first).take(fit) {
            let r = Rect::from_min_size(pos2(x, top + (i - first) as f32 * row), vec2(wide, row - 4.0 * s));
            if click(ui, ("together", c, i), r).clicked() {
                out.push(Event::Row(c, i));
            }
            let mut pen = Pen::new(ui, s, cx.log);
            if t.at == (c, i) {
                pen.focus(r, 0.0, true);
            } else {
                // (The floor runs behind: the words keep their ground.)
                pen.p.rect_filled(r, 0.0, pen::PANEL);
            }
            let inside = Some(wide - 24.0 * s);
            let l = look(18.0, Face::Semi, pen::TEXT);
            pen.text(name, l, At::Left, x + 12.0 * s, r.top() + 23.0 * s, inside, Role::Other, pane);
            let l = look(14.0, Face::Regular, pen::TEXT_2);
            pen.text(note, l, At::Left, x + 12.0 * s, r.top() + 43.0 * s, inside, Role::Value, pane);
        }
        let under = column.rows.len().saturating_sub(first + fit);
        if under > 0 {
            let mut pen = Pen::new(ui, s, cx.log);
            let l = look(14.0, Face::Regular, pen::TEXT_2);
            let base = top + fit as f32 * row + 18.0 * s;
            pen.text(
                &format!("{under} more"),
                l,
                At::Left,
                x + 12.0 * s,
                base,
                Some(wide - 24.0 * s),
                Role::Help,
                pane,
            );
        }
    }
}

fn foot(cx: &mut Cx, ui: &mut Ui, front: &Front, full: Rect) {
    let s = cx.s;
    let (left, right) = grid::frame(full, s);
    let pen = Pen::new(ui, s, cx.log);
    let text = |t: &str| pen.width(t, look(grid::TEXT, Face::Regular, pen::TEXT_2));
    // The kit's own measure of an entry, and its gap between two.
    let wide = |h: &Hint| pen.cap_width(&h.cap) + 7.0 * s + text(&h.what) + 20.0 * s;
    // Too many, or too wide: what only says how to move goes, the first first.
    let mut shown: Vec<&Hint> = front.hints.iter().collect();
    while shown.len() > HINTS || shown.iter().map(|h| wide(h)).sum::<f32>() - 20.0 * s > right - left {
        let Some(at) = shown.iter().position(|h| h.spare) else { break };
        shown.remove(at);
    }
    let hints = shown
        .into_iter()
        .map(|h| bar::Hint {
            caps: vec![h.cap.clone()],
            what: h.what.clone(),
            press: Some(press_of(h.press)),
            rank: if h.press == Nav::Back { Rank::Last } else { Rank::Normal },
        })
        .collect();
    let r = Rect::from_min_max(pos2(full.left(), full.bottom() - grid::HINT_H * s), full.max);
    bar::hint_bar(cx, ui, r, (left, right), hints, "");
}

/// A vertical shade from `top` to `bottom`.
fn shade(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(r.left_top(), top);
    mesh.colored_vertex(r.right_top(), top);
    mesh.colored_vertex(r.left_bottom(), bottom);
    mesh.colored_vertex(r.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(Shape::mesh(mesh));
}

/// A solid triangle: `dir` points it (a unit step), `size` its half width.
fn triangle(p: &egui::Painter, at: egui::Pos2, dir: egui::Vec2, size: f32, colour: Color32) {
    let side = vec2(dir.y, dir.x) * size;
    let points = vec![at + dir * size, at - dir * size * 0.5 + side, at - dir * size * 0.5 - side];
    p.add(Shape::convex_polygon(points, colour, egui::Stroke::NONE));
}

/// Behind the Wall's name line.
pub const LINE_SHADE: Color32 = Color32::from_rgba_premultiplied(3, 5, 9, 204);

/// Where the picture is in the window: as large as fits, centred.
pub fn picture_rect(full: Rect, aspect: f32) -> Rect {
    let w = full.width().min(full.height() * aspect);
    Rect::from_center_size(full.center(), vec2(w, w / aspect))
}

/// The picture, and the bezel and fill beside it.
fn picture(cx: &mut Cx, ui: &mut Ui, c: &Channel, full: Rect) {
    let s = cx.s;
    let p = ui.painter().clone();
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.rect_filled(full, 0.0, Color32::BLACK);
    let pic = picture_rect(full, c.aspect);
    let blur = match c.still {
        Still::Cover(_, blur) => blur,
        Still::Title => None,
    };
    if pic.width() < full.width() - 2.0 {
        // The blurred cover over the whole window, the bezel over that.
        if let Some(blur) = blur {
            let k = (full.width() / 2.0).max(full.height() / 3.0);
            let crop = vec2(full.width() / (2.0 * k), full.height() / (3.0 * k));
            p.image(blur, full, Rect::from_center_size(pos2(0.5, 0.5), crop), Color32::from_gray(110));
        }
        match c.bezel {
            Some(Some((texture, aspect))) => {
                let h = pic.height();
                let w = h * aspect;
                let art = [full.center().x - w / 2.0, pic.top(), w, h];
                crate::bezel::paint_on(&p, texture, art, (pic.left(), pic.right()), full.right(), 1.0);
            }
            Some(None) => {
                let r = Rect::from_center_size(full.center(), vec2(pic.height() * 16.0 / 9.0, pic.height()));
                shade(&p, r.intersect(full), Color32::from_rgb(27, 32, 43), Color32::from_rgb(11, 14, 20));
            }
            None => {}
        }
    }
    p.rect_filled(pic, 0.0, Color32::BLACK);
    let faded = c.live.is_none_or(|l| l.alpha < 1.0);
    if faded {
        match c.still {
            Still::Cover(cover, blur) => {
                if let Some(blur) = blur {
                    p.image(blur, pic, uv, Color32::from_gray(90));
                }
                if let Some(cover) = cover {
                    let h = pic.height().min(pic.width() * 1.5);
                    let r = Rect::from_center_size(pic.center(), vec2(h / 1.5, h));
                    p.image(cover, r, uv, Color32::from_gray(200));
                }
            }
            Still::Title => {
                shade(&p, pic, Color32::from_rgb(24, 34, 52), Color32::from_rgb(9, 13, 22));
                let mut pen = Pen::new(ui, s, cx.log);
                let mut job = pen.job(&c.title, look(32.0, Face::Bold, pen::TEXT));
                job.halign = egui::Align::Center;
                let g = pen.wrapped(job, pic.width() * 0.7, 3);
                let at = pos2(pic.center().x, pic.center().y - g.size().y / 2.0);
                pen.put_centred(g, at, Role::Other, 32.0, pic);
            }
        }
    }
    if let Some(live) = c.live {
        p.image(live.texture, pic, live.uv, Color32::from_white_alpha((live.alpha * 255.0) as u8));
    }
}

fn channel(cx: &mut Cx, ui: &mut Ui, c: &Channel, full: Rect, (left, right): (f32, f32), out: &mut Vec<Event>) {
    let s = cx.s;
    picture(cx, ui, c, full);
    let foot = full.bottom();
    let body = full;
    // Twice on the picture plays; the wheel steps through the channels.
    if !cx.inert && click(ui, "picture", body).double_clicked() {
        out.push(Event::Press(Nav::Accept));
    }
    if !cx.inert && ui.rect_contains_pointer(body) {
        let turned = notches(cx, ui, |d| d.x + d.y);
        let nav = if turned > 0 { Nav::Left } else { Nav::Right };
        out.extend((0..turned.unsigned_abs()).map(|_| Event::Press(nav)));
    }
    // An arrow at each side, shown under the pointer.
    for (nav, dir) in [(Nav::Left, -1.0), (Nav::Right, 1.0)] {
        let w = 80.0 * s;
        let x = if dir < 0.0 { full.left() } else { full.right() - w };
        let r = Rect::from_min_max(pos2(x, body.top()), pos2(x + w, body.bottom() - SHADE_H * s / 2.0));
        if cx.inert {
            break;
        }
        let resp = click(ui, ("side", dir < 0.0), r);
        if resp.hovered() {
            ui.painter().circle_filled(r.center(), 26.0 * s, Color32::from_black_alpha(150));
            triangle(ui.painter(), r.center(), vec2(dir, 0.0), 11.0 * s, pen::TEXT);
        }
        if resp.clicked() {
            out.push(Event::Press(nav));
        }
    }
    ui.scope(|ui| {
        ui.set_opacity(c.shown);
        let r = Rect::from_min_max(pos2(full.left(), foot - SHADE_H * s), pos2(full.right(), foot));
        let mid = r.bottom() - SOLID_H * s;
        shade(ui.painter(), r.with_max_y(mid), Color32::TRANSPARENT, SHADE_FILL);
        ui.painter().rect_filled(r.with_min_y(mid), 0.0, SHADE_FILL);
        title_block(cx, ui, c, (left, right), r, out);
    });
}

/// A notch of the wheel, in the points a trackpad's turns are in.
const NOTCH: f32 = 40.0;

/// How many whole notches the wheel has turned (`along` takes the way that
/// counts); what is left over is kept for the next frame.
fn notches(cx: &mut Cx, ui: &Ui, along: fn(egui::Vec2) -> f32) -> i32 {
    let turned: f32 = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => Some(along(*delta)),
                egui::Event::MouseWheel { delta, .. } => Some(along(*delta) * NOTCH),
                _ => None,
            })
            .sum()
    });
    cx.st.wheel += turned;
    let whole = (cx.st.wheel / NOTCH).trunc();
    cx.st.wheel -= whole * NOTCH;
    whole as i32
}

/// The game at the foot: its title, its facts, and the version at the right.
fn title_block(cx: &mut Cx, ui: &mut Ui, c: &Channel, (left, right): (f32, f32), r: Rect, out: &mut Vec<Event>) {
    let s = cx.s;
    let base = r.bottom() - 24.0 * s;
    let mut pen = Pen::new(ui, s, cx.log);
    let mut room = right - left;
    let mut arrows = None;
    if let Some((of, name)) = &c.version {
        let x = right - 26.0 * s;
        let name_l = look(20.0, Face::Semi, pen::TEXT);
        let of_l = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
        let w = pen.width(name, name_l).max(pen.width(of, of_l)).min(room * 0.4);
        pen.text(name, name_l, At::Right, x, base, Some(w + 1.0), Role::Value, r);
        pen.text(of, of_l, At::Right, x, base - 30.0 * s, Some(w + 1.0), Role::Other, r);
        room -= w + 26.0 * s + 32.0 * s;
        arrows = Some(right - 8.0 * s);
    }
    // A title too long for the line is set smaller before it is cut.
    let mut title = look(38.0, Face::Bold, pen::TEXT);
    if pen.width(&c.title, title) > room {
        title = look(28.0, Face::Bold, pen::TEXT);
    }
    pen.text(&c.title, title, At::Left, left, base - 34.0 * s, Some(room), Role::Other, r);
    let facts = look(18.0, Face::Regular, pen::TEXT_2);
    let (_, end) = pen.text(&c.facts, facts, At::Left, left, base, Some(room), Role::Other, r);
    let state = look(18.0, Face::Regular, pen::TEXT_DIM);
    let rest = left + room - end;
    if !c.state.is_empty() && rest > 40.0 * s {
        pen.text(&format!(" · {}", c.state), state, At::Left, end, base, Some(rest), Role::Other, r);
    }
    if let Some(x) = arrows {
        // Stacked, as up and down are.
        let mid = base - 7.0 * s;
        for (nav, up) in [(Nav::Up, true), (Nav::Down, false)] {
            let side = if up { -1.0 } else { 1.0 };
            pen.arrow_upright(x, mid + side * 5.0 * s, up, pen::CYAN);
            let hit = Rect::from_two_pos(pos2(x - 16.0 * s, mid), pos2(x + 16.0 * s, mid + side * 20.0 * s));
            if c.shown > 0.0 && click(ui, ("version", up), hit).clicked() {
                out.push(Event::Press(nav));
            }
        }
    }
}

fn wall(cx: &mut Cx, ui: &mut Ui, w: &Wall, full: Rect, (left, right): (f32, f32), out: &mut Vec<Event>) {
    let s = cx.s;
    let band = Rect::from_min_max(
        pos2(full.left(), full.top() + FILTER_TOP * s),
        pos2(full.right(), full.top() + (FILTER_TOP + FILTER_H) * s),
    );
    let filters: Vec<Tab> = w.filters.iter().map(|f| Tab::new(f)).collect();
    let caps = match cx.st.source {
        Source::Pad => [Cap::Key("LT"), Cap::Key("RT")],
        Source::Keys => [Cap::Key("["), Cap::Key("]")],
    };
    let (_, chosen) = bar::tabs_with(cx, ui, "front-filters", &filters, w.filter, left, band, true, caps);
    out.extend(chosen.map(Event::Filter));
    ui.painter().hline(band.x_range(), band.bottom(), egui::Stroke::new(1.0, pen::line()));

    let bottom = full.bottom() - (LINE_H + 6.0) * s;
    let area = Rect::from_min_max(pos2(left, full.top() + WALL_TOP * s), pos2(right, bottom));
    let n = w.tiles.len();
    let f = poster::fit(n, area.width() / s, area.height() / s);
    let (tw, th, gap, between) = (f.w * s, f.w * 1.5 * s, poster::GAP * s, f.gap * s);
    let shown_rows = if f.scroll { (((area.height() + gap) / (th + gap)) as usize).max(1) } else { f.rows };
    let cursor = w.cursor.min(n.saturating_sub(1));
    let row = cursor / f.cols;
    let first = w.first_row.clamp((row + 1).saturating_sub(shown_rows), row).min(f.rows.saturating_sub(shown_rows));
    out.push(Event::Packed { cols: f.cols, first_row: first });
    let block = shown_rows.min(f.rows) as f32 * (th + gap) - gap;
    // The first column on the frame's left edge, whatever the count.
    let origin = pos2(area.left(), area.top() + ((area.height() - block) / 2.0).max(0.0));
    let rect_of = |i: usize| {
        let at = vec2((i % f.cols) as f32 * (tw + between), ((i / f.cols) as f32 - first as f32) * (th + gap));
        Rect::from_min_size(origin + at, vec2(tw, th))
    };
    if !cx.inert && f.scroll && ui.rect_contains_pointer(area) {
        let turned = notches(cx, ui, |d| d.y);
        let nav = if turned > 0 { Nav::Up } else { Nav::Down };
        out.extend((0..turned.unsigned_abs()).map(|_| Event::Press(nav)));
    }
    let visible = first * f.cols..n.min((first + shown_rows) * f.cols);
    let mut pen = Pen::new(ui, s, cx.log);
    // The focused one is drawn last, over its neighbours, inside the area.
    let big = (n > 0).then(|| {
        let r = rect_of(cursor);
        let size = r.size() * poster::focus_scale(f.w);
        let inside = |c: f32, half: f32, lo: f32, hi: f32| c.clamp(lo + half, (hi - half).max(lo + half));
        let c = pos2(
            inside(r.center().x, size.x / 2.0, area.left(), area.right()),
            inside(r.center().y, size.y / 2.0, area.top(), area.bottom()),
        );
        Rect::from_center_size(c, size)
    });
    // (Its click before the others', which it covers.)
    for i in visible.clone().filter(|i| *i != cursor) {
        poster::draw(&mut pen, rect_of(i), &w.tiles[i]);
        let r = rect_of(i);
        let resp = click(ui, ("tile", i), r);
        if resp.hovered() {
            pen.outline(r, 4.0, 2.0, pen::white(120));
        }
        tile_click(&resp, i, false, out);
    }
    if let Some(r) = big {
        pen.p
            .add(egui::epaint::RectShape::filled(r, 4.0 * s, Color32::from_black_alpha(180)).with_blur_width(24.0 * s));
        poster::draw(&mut pen, r, &w.tiles[cursor]);
        pen.focus(r, 4.0, false);
        cx.st.tile = Some(r);
        tile_click(&click(ui, "focused-tile", r), cursor, true, out);
    }
    // Where the rows scroll: how far down, in the frame's margin.
    if f.scroll && f.rows > shown_rows {
        let track = Rect::from_min_size(pos2(right + 10.0 * s, origin.y), vec2(4.0 * s, block));
        let part = |row: usize| track.top() + track.height() * row as f32 / f.rows as f32;
        pen.fill(track, 2.0, pen::white(28));
        pen.fill(track.with_min_y(part(first)).with_max_y(part(first + shown_rows)), 2.0, pen::white(150));
    }
    // The line that names it, on the frame's edge.
    let line = Rect::from_min_max(pos2(left, bottom + 4.0 * s), pos2(right, bottom + (4.0 + LINE_H) * s));
    let base = pen.centre_baseline(line.center().y, 18.0);
    if n == 0 {
        let l = look(18.0, Face::Regular, pen::TEXT_DIM);
        pen.text("No games here.", l, At::Left, left, base, None, Role::Other, line);
        return;
    }
    // A soft shade behind the words only: the floor is at its brightest beside
    // them.
    let shade = pen.p.add(Shape::Noop);
    let mut said = left;
    let name = look(18.0, Face::Bold, pen::TEXT);
    let (_, end) = pen.text(&w.line.0, name, At::Left, left, base, Some(right - left), Role::Other, line);
    let rest = right - end - 14.0 * s;
    if rest > 60.0 * s {
        let facts = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
        said = pen.text(&w.line.1, facts, At::Left, end + 14.0 * s, base, Some(rest), Role::Value, line).1;
    }
    let behind = line.with_min_x(left - 16.0 * s).with_max_x(said.max(end) + 24.0 * s).expand2(vec2(0.0, 4.0 * s));
    let soft = egui::epaint::RectShape::filled(behind, 6.0 * s, LINE_SHADE).with_blur_width(8.0 * s);
    pen.p.set(shade, soft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::pen::contrast::over_white;

    #[test]
    fn text_over_a_white_picture_reads() {
        for fill in [SHADE_FILL, pen::PANEL] {
            for text in [pen::TEXT, pen::TEXT_2, pen::TEXT_DIM] {
                assert!(over_white(text, &[fill]) >= 4.5, "{text:?} on {fill:?}: {}", over_white(text, &[fill]));
            }
            assert!(over_white(pen::CYAN, &[fill]) >= 3.0, "symbols on {fill:?}");
            assert!(fill.a() < 255, "still see-through");
        }
    }

    #[test]
    fn all_the_title_block_stands_on_the_solid_fill() {
        for size in [vec2(1280.0, 720.0), vec2(1024.0, 768.0), vec2(3440.0, 1440.0)] {
            let ctx = crate::kit::gallery::context(size);
            let mut kit = Kit::default();
            let channel = Channel {
                aspect: 4.0 / 3.0,
                live: None,
                still: Still::Title,
                bezel: None,
                title: "A Very Long Title of a Game That Goes On: Twin Ride".into(),
                facts: "Model 2 · 1996 · Racing".into(),
                state: "Not played yet".into(),
                version: Some(("Version 1 of 3".into(), "Revision B".into())),
                shown: 1.0,
            };
            let front = Front {
                logo: None,
                place: 0,
                who: "3 of 96".into(),
                filtered: false,
                banner: None,
                hints: Vec::new(),
                covered: false,
                dim: false,
                body: Body::Channel(channel),
                beside: Vec::new(),
            };
            let s = crate::theme::scale(&ctx);
            let input =
                egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| {
                    kit.front(ui.ctx(), &front, true);
                });
                out.textures_delta.clear();
            }
            let solid = size.y - (grid::HINT_H + SOLID_H) * s;
            let head = marquee::HEADER_H * s;
            let texts = &kit.log.texts;
            for t in texts {
                // (The picture's own title, in its middle, is on no video.)
                let middle = t.ink.center().y > head && t.ink.center().y < size.y / 2.0 + 120.0 * s;
                assert!(middle || t.ink.bottom() <= head || t.ink.top() >= solid, "{size:?} {} {:?}", t.text, t.ink);
            }
            assert!(texts.iter().any(|t| t.text == "Revision B"), "{size:?}");
        }
    }
}
