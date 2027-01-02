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
use super::spec::Toast;
use super::{Cx, Kit, Press, Source};
use crate::launcher::Nav;
use crate::look::{pal, variants};
use egui::{pos2, vec2, Color32, Context, Id, Rect, Sense, Shape, TextureId, Ui};

/// The filters' band and the Wall's name line, design points, the Wall's
/// from the top of its place.
const FILTER_TOP: f32 = 8.0;
const FILTER_H: f32 = 43.0;
/// Above the Wall's tiles and below them.
const WALL_AIR: f32 = 12.0;
const LINE_H: f32 = 44.0;
/// The Filter panel, its inset and its rows.
const PANEL_W: f32 = 340.0;
const PANEL_PAD: f32 = 26.0;
const PANEL_ROW: f32 = 42.0;
const TICK: f32 = 16.0;
/// What the chosen tile's edge takes beside it, print's corner marks too.
const TILE_EDGE: f32 = 20.0;
/// What a heading's soft shade takes beside it.
const SHADE_EDGE: f32 = 40.0;
/// What is behind the text over a moving picture: see-through, and dark
/// enough that the dimmest text reads over pure white (tested).
const DIM_ALPHA: u8 = 150;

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
    /// A note with a button, under the header.
    pub toast: Option<Toast>,
    pub hints: Vec<Hint>,
    /// The hint bar is left to what lies over this (the menu's).
    pub covered: bool,
    /// Dimmed, for what lies over it: the Wall behind a game's panel.
    pub dim: bool,
    /// The chosen place.
    pub body: Body,
    /// The others, by their place: drawn while a slide passes, taking no input.
    pub beside: Vec<(usize, Body)>,
}

#[derive(Clone, Debug)]
pub enum Body {
    Channel(Box<Channel>),
    Wall(Wall),
    Together(Together),
    /// Settings: the menu's page lies here; beside it, only its edge.
    Settings,
}

/// Where the picture is in a pane.
pub use super::channel::screen_rect as picture_rect;
pub use super::channel::{window_size_id, Channel, Item, LeftOff, Live, Window};
pub use super::together::Together;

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
    /// The chosen tile's picture is on its way here: its place stands empty.
    pub away: bool,
    /// The boards to filter by (none: no Filter button).
    pub boards: Vec<Board>,
    /// The Filter panel is open, on this one of them.
    pub panel: Option<usize>,
}

/// A line of the Filter panel: a board, how many games the filter above has
/// on it, and whether it is ticked.
#[derive(Clone, Debug)]
pub struct Board {
    pub name: String,
    pub games: usize,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A click that stands for a press: a hint, an end cap, an arrow at the
    /// picture's side, the version's arrows, the wheel.
    Press(Nav),
    /// A plate, a cap, or the edge of the place beside.
    Place(usize),
    /// The button of [`Front::toast`].
    ToastButton,
    Filter(usize),
    /// The Filter button: its panel opens or closes.
    FilterPanel,
    /// A line of the panel, and what the button says is ticked (a click
    /// takes it all off).
    Board(usize),
    NoBoards,
    /// A tile clicked, and the chosen one clicked.
    Tile(usize),
    Play(usize),
    Banner,
    /// A row of Together: its list and place in it.
    Row(usize, usize),
    /// The wheel over a row of Together: the band, and the notches.
    Scroll(usize, i32),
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
        Press::Tune | Press::Remove | Press::Undo | Press::Done => return None,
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
            typed: None,
            dock: None,
            foot_rect: None,
            inert: false,
            accent: None,
            under_header: false,
            unruled: false,
        };
        // A layer egui has not seen is only measured on its first frame, and
        // shows nothing: the pages' is made ready here, under the front.
        let pages = Id::unique("kit");
        if egui::AreaState::load(ctx, pages).is_none() {
            let empty = egui::Area::new(pages).order(egui::Order::Middle).fixed_pos(full.min);
            empty.show(ctx, |_| {});
        }
        let mut out = Vec::new();
        let at = cx.st.marquee.go(ctx, front.place);
        cx.st.together.shown(matches!(front.body, Body::Together(_)), time);
        let (pane, step) = (marquee::pane(full, s), marquee::step(full, s));
        let area = egui::Area::new(Id::unique("launcher-front")).fixed_pos(full.min).constrain(false).fade_in(false);
        area.order(egui::Order::Background).show(ctx, |ui| {
            ui.allocate_rect(full, Sense::hover());
            let (left, right) = grid::frame(full, s);
            // The chosen one last, over the others' edges.
            let others = front.beside.iter().map(|(i, b)| (*i, b));
            for (i, body) in others.chain([(front.place, &front.body)]) {
                let Some(slot) = cx.st.marquee.slot(i) else { continue };
                let dx = (slot - at) * step;
                let r = pane.translate(vec2(dx, 0.0));
                let shown = marquee::strength(slot, at);
                let current = i == front.place;
                if r.right() <= full.left() || r.left() >= full.right() || (!current && shown <= 0.0) {
                    continue;
                }
                ui.scope(|ui| {
                    // (The edge of a tile grown into the margin is seen whole,
                    // and the shade behind a heading fades out there.)
                    let more = match body {
                        Body::Wall(_) if current => TILE_EDGE * s,
                        Body::Together(_) if current => SHADE_EDGE * s,
                        _ => 0.0,
                    };
                    ui.set_clip_rect(r.expand2(vec2(more, 0.0)).intersect(full));
                    ui.set_opacity(shown);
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
            if front.dim {
                ui.painter().rect_filled(pane, 0.0, pal().shade_at(DIM_ALPHA));
            }
            header(&mut cx, ui, front, full, pad, &mut out);
            if let Some(t) = front.toast.as_ref().filter(|_| !front.covered) {
                let at = full.min + vec2(grid::TOAST_PAD, marquee::HEADER_H + 10.0) * s;
                super::over::toast(
                    &mut cx,
                    ui,
                    t,
                    at,
                    (full.width() - 2.0 * grid::TOAST_PAD * s).min(grid::TOAST_W * s),
                );
                let pressed = cx.out.iter().any(|e| matches!(e, super::Event::ToastButton(_)));
                if pressed {
                    out.push(Event::ToastButton);
                }
            }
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
        Body::Channel(c) => {
            let _red = crate::look::over_red_ground();
            channel(cx, ui, c, pane, edges, out)
        }
        Body::Wall(w) => {
            let _ground = crate::look::on_ground();
            wall(cx, ui, w, pane, edges, out)
        }
        Body::Together(t) => {
            let _ground = crate::look::on_ground();
            let bands = super::together::draw(&mut cx.st.together, cx.log, ui, cx.s, t, pane, edges, out);
            // The wheel steps along the row under the pointer.
            for (band, r) in bands.into_iter().enumerate() {
                if !cx.inert && ui.rect_contains_pointer(r) {
                    let turned = notches(cx, ui, |d| d.x + d.y);
                    if turned != 0 {
                        out.push(Event::Scroll(band, turned));
                    }
                }
            }
        }
        // (The menu's own page, drawn over this as it comes and goes.)
        Body::Settings => {}
    }
}

fn foot(cx: &mut Cx, ui: &mut Ui, front: &Front, full: Rect) {
    let s = cx.s;
    let (left, right) = grid::frame(full, s);
    let pen = Pen::new(ui, s, cx.log);
    let text = |t: &str| pen.width(t, look(grid::TEXT, Face::Regular, pal().text_2));
    // The kit's own measure of an entry, and its gap between two.
    let wide = |h: &Hint| pen.cap_width(&h.cap) + 7.0 * s + text(&h.what) + 20.0 * s;
    // Too many, or too wide: what only says how to move goes, the last first
    // (Version has its arrows beside it; Channel is what a stranger needs).
    let mut shown: Vec<&Hint> = front.hints.iter().collect();
    while shown.len() > HINTS || shown.iter().map(|h| wide(h)).sum::<f32>() - 20.0 * s > right - left {
        let Some(at) = shown.iter().rposition(|h| h.spare) else { break };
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

/// Behind the Wall's name line.
pub fn line_shade() -> Color32 {
    // (Print backs a text with solid paper.)
    pal().ground_at(if crate::look::printed() { 255 } else { 204 })
}

/// The chosen game's picture in `full`: the preview, or until there is one
/// its cover over a blurred copy.
pub(super) fn picture(cx: &mut Cx, ui: &mut Ui, c: &Channel, full: Rect) {
    let p = ui.painter().clone();
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let chosen = c.row.iter().find(|r| r.0 == 0).map(|r| &r.1);
    let printed = crate::look::printed();
    p.rect_filled(full, 0.0, super::channel::behind());
    if let Some(item) = chosen.filter(|_| c.live.is_none_or(|l| l.alpha < 1.0)) {
        if let Some(blur) = item.blur.filter(|_| !printed) {
            p.image(blur, full, uv, Color32::from_gray(90));
        }
        match item.poster.filter(|_| !item.stand_in) {
            Some(poster) => {
                let h = full.height().min(full.width() * 1.5);
                let r = Rect::from_center_size(full.center(), vec2(h / 1.5, h));
                p.image(poster, r, uv, Color32::from_gray(if printed { 255 } else { 200 }));
            }
            None => {
                let s = cx.s;
                let mut pen = Pen::new(ui, s, cx.log);
                let mut job = pen.job(&item.title, look(32.0, Face::Title, pal().text));
                job.halign = egui::Align::Center;
                let g = pen.wrapped(job, full.width() * 0.7, 3);
                let at = pos2(full.center().x, full.center().y - g.size().y / 2.0);
                pen.put_centred(g, at, Role::Other, 32.0, full);
            }
        }
    }
    let window = c.window.filter(|w| chosen.is_some_and(|i| i.set == w.set));
    if let Some(window) = window {
        p.image(window.texture, full, uv, Color32::WHITE);
    } else if let Some(live) = c.live {
        p.image(live.texture, full, live.uv, Color32::from_white_alpha((live.alpha * 255.0) as u8));
    }
    if c.no_preview {
        super::channel::no_preview_label(cx.log, ui, cx.s, full);
    }
}

fn channel(cx: &mut Cx, ui: &mut Ui, c: &Channel, full: Rect, edges: (f32, f32), out: &mut Vec<Event>) {
    let navs = super::channel::draw(cx.log, ui, cx.s, c, full, edges, cx.inert);
    out.extend(navs.into_iter().map(Event::Press));
    // The wheel steps through the channels.
    if !cx.inert && ui.rect_contains_pointer(full) {
        let turned = notches(cx, ui, |d| d.x + d.y);
        let nav = if turned > 0 { Nav::Left } else { Nav::Right };
        out.extend((0..turned.unsigned_abs()).map(|_| Event::Press(nav)));
    }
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

/// The Filter button at the right of the filters' row, `room` for it, with
/// what is ticked before it.
fn filter_button(cx: &mut Cx, ui: &mut Ui, w: &Wall, room: (f32, f32), band: Rect, out: &mut Vec<Event>) {
    let (s, y) = (cx.s, band.center().y);
    let cap = match cx.st.source {
        Source::Pad => Cap::Key("View"),
        Source::Keys => Cap::Key("F"),
    };
    let on: Vec<&Board> = w.boards.iter().filter(|b| b.on).collect();
    let mut pen = Pen::new(ui, s, cx.log);
    let base = pen.centre_baseline(y, grid::TEXT);
    let l = look(grid::TEXT, Face::Semi, pal().text);
    let (word, cap_w) = (pen.width("Filter", l), pen.cap_width(&cap));
    let from = room.1 - word - 8.0 * s - cap_w;
    pen.text("Filter", l, At::Left, room.1 - word, base, None, Role::Value, band);
    // (A narrow window leaves the key out before the word.)
    if from >= room.0 {
        pen.cap(&cap, from, y, band);
    }
    let all = Rect::from_x_y_ranges(from.max(room.0)..=room.1, band.y_range());
    if click(ui, "filter-button", all).clicked() {
        out.push(Event::FilterPanel);
    }
    let said = match on[..] {
        [] => return,
        [one] => one.name.clone(),
        _ => format!("{} boards", on.len()),
    };
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    let (name, cross) = (pen.width(&said, l), pen.width("×", dim));
    let r = Rect::from_center_size(
        pos2(from - 14.0 * s - (name + cross + 32.0 * s) / 2.0, y),
        vec2(name + cross + 32.0 * s, 28.0 * s),
    );
    if r.left() < room.0 {
        return;
    }
    pen.outline(r, grid::SMALL, 1.0, pen::white(102));
    pen.text(&said, l, At::Left, r.left() + 11.0 * s, base, None, Role::Value, band);
    pen.text("×", dim, At::Left, r.right() - 11.0 * s - cross, base, None, Role::Other, band);
    if click(ui, "filter-off", r).clicked() {
        out.push(Event::NoBoards);
    }
}

/// The Filter panel in `r`, on line `at`.
fn filter_panel(cx: &mut Cx, ui: &mut Ui, w: &Wall, at: usize, r: Rect, out: &mut Vec<Event>) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    // (Its ground goes on to the window's edge.)
    let ground = crate::stage::ground(ui.painter());
    ground.rect_filled(r.with_max_x(ui.ctx().viewport_rect().right()), 0.0, pal().panel);
    pen.p.vline(r.left(), r.y_range(), egui::Stroke::new(1.0, pal().panel_edge));
    let (left, right) = (r.left() + PANEL_PAD * s, r.right() - PANEL_PAD * s);
    let title = look(24.0, Face::heading(), pal().text);
    pen.text("Board", title, At::Left, left, r.top() + 44.0 * s, Some(right - left), Role::Other, r);
    let top = r.top() + 62.0 * s;
    // As many as fit, round the one it is on.
    let fits = (((r.bottom() - top) / (PANEL_ROW * s)) as usize).max(1);
    let first = (at + 1).saturating_sub(fits);
    for (i, b) in w.boards.iter().enumerate().skip(first).take(fits) {
        let y = top + (i - first) as f32 * PANEL_ROW * s;
        let row = Rect::from_min_max(pos2(left - 10.0 * s, y), pos2(right + 10.0 * s, y + (PANEL_ROW - 3.0) * s));
        if i == at {
            pen.focus(row, 4.0, true);
        }
        let (mid, tick) = (row.center().y, TICK * s);
        let base = pen.centre_baseline(mid, grid::TEXT);
        let tick = Rect::from_min_size(pos2(left, mid - tick / 2.0), vec2(tick, tick));
        pen.outline(tick, 2.0, 1.5, pal().text_2);
        if b.on {
            pen.fill(tick.shrink(4.0 * s), 1.0, pal().text);
        }
        let name = look(grid::TEXT, Face::Semi, pal().text);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(&b.name, name, At::Left, tick.right() + 12.0 * s, base, None, Role::Name, row);
        pen.text(&b.games.to_string(), dim, At::Right, right, base, None, Role::Value, row);
        if click(ui, ("board", i), row).clicked() {
            out.push(Event::Board(i));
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
    let (end, chosen) = bar::tabs_with(cx, ui, "front-filters", &filters, w.filter, left, band, true, caps);
    out.extend(chosen.map(Event::Filter));
    if !w.boards.is_empty() {
        filter_button(cx, ui, w, (end + 16.0 * s, right), band, out);
    }
    ui.painter().hline(band.x_range(), band.bottom(), egui::Stroke::new(1.0, pen::line()));

    let bottom = full.bottom() - (LINE_H + 6.0) * s;
    let top = band.bottom() + WALL_AIR * s;
    // (Beside the open panel, the tiles keep clear of it.)
    let panel = w.panel.map(|at| {
        (
            at,
            Rect::from_min_max(
                pos2(right - (PANEL_W - PANEL_PAD) * s, band.bottom()),
                pos2(right + PANEL_PAD * s, full.bottom()),
            ),
        )
    });
    let right = panel.map_or(right, |(_, r)| r.left() - PANEL_PAD * s);
    let area = Rect::from_min_max(pos2(left, top), pos2(right, bottom - (WALL_AIR - 6.0) * s));
    if let Some((at, r)) = panel {
        filter_panel(cx, ui, w, at, r, out);
    }
    let n = w.tiles.len();
    // No tile so small, on this screen, that its title can't be read.
    let narrowest = poster::LETTERED_PX / (s * ui.ctx().pixels_per_point());
    let f = poster::fit(n, area.width() / s, area.height() / s, narrowest);
    let (tw, th, gap, between) = (f.w * s, f.w * 1.5 * s, poster::GAP * s, f.gap * s);
    // Whole rows, with room left for an edge of the next.
    let shown_rows =
        if f.scroll { (((area.height() - poster::PEEK * th) / (th + gap)) as usize).clamp(1, f.rows) } else { f.rows };
    let cursor = w.cursor.min(n.saturating_sub(1));
    let row = cursor / f.cols;
    let first = w.first_row.clamp((row + 1).saturating_sub(shown_rows), row).min(f.rows.saturating_sub(shown_rows));
    out.push(Event::Packed { cols: f.cols, first_row: first });
    let block = shown_rows.min(f.rows) as f32 * (th + gap) - gap;
    // The first column on the frame's left edge, whatever the count.
    // Where rows scroll, the whole height is used: from the top, or at the
    // end from the bottom, so that the row left behind shows its edge.
    // (From the top, however few: the rows do not move as a filter does.)
    let y = if !f.scroll {
        area.top()
    } else if first + shown_rows >= f.rows && first > 0 {
        area.bottom() - block
    } else {
        area.top()
    };
    let origin = pos2(area.left(), y);
    let rect_of = |i: usize| {
        let at = vec2((i % f.cols) as f32 * (tw + between), ((i / f.cols) as f32 - first as f32) * (th + gap));
        Rect::from_min_size(origin + at, vec2(tw, th))
    };
    if !cx.inert && f.scroll && ui.rect_contains_pointer(area) {
        let turned = notches(cx, ui, |d| d.y);
        let nav = if turned > 0 { Nav::Up } else { Nav::Down };
        out.extend((0..turned.unsigned_abs()).map(|_| Event::Press(nav)));
    }
    let from = if f.scroll { first.saturating_sub(1) } else { first };
    let visible = from * f.cols..n.min((first + shown_rows + 1) * f.cols);
    let mut pen = Pen::new(ui, s, cx.log);
    let whole = pen.p.clone();
    // (A row cut off at an edge; the focus ring has its little room.)
    // (At the sides the chosen tile's growth goes into the frame's margin.)
    let margin = poster::FOCUS_MORE / 2.0 * s;
    pen.p = whole.with_clip_rect(area.expand2(vec2(margin + TILE_EDGE * s, 4.0 * s)).intersect(whole.clip_rect()));
    // The focused one is drawn last, over its neighbours, inside the area.
    let big = (n > 0).then(|| {
        let r = rect_of(cursor);
        // Grown about its own middle, so that it covers its neighbours
        // evenly; never taller than there is room for.
        let size = r.size() * poster::focus_scale(f.w).min(area.height() / r.height()).max(1.0);
        let inside = |c: f32, half: f32, lo: f32, hi: f32| c.clamp(lo + half, (hi - half).max(lo + half));
        let c = pos2(
            inside(r.center().x, size.x / 2.0, area.left() - margin, area.right() + margin),
            inside(r.center().y, size.y / 2.0, area.top(), area.bottom()),
        );
        Rect::from_center_size(c, size)
    });
    // (Its click before the others', which it covers.)
    for i in visible.clone().filter(|i| *i != cursor) {
        let r = rect_of(i);
        let seen = r.intersect(area);
        if !seen.is_positive() {
            continue;
        }
        poster::draw(&mut pen, r, &w.tiles[i]);
        let resp = click(ui, ("tile", i), seen);
        if resp.hovered() {
            pen.outline(r, 4.0, 2.0, pen::white(120));
        }
        tile_click(&resp, i, false, out);
    }
    if let Some(r) = big {
        if variants().block_focus {
            pen.p.rect_filled(r.translate(vec2(9.0, 9.0) * s), 0.0, pal().block);
        }
        pen.p.add(
            egui::epaint::RectShape::filled(r, 4.0 * s, crate::look::soft(pal().shade_at(180)))
                .with_blur_width(24.0 * s),
        );
        if w.away {
            pen.fill(r, 4.0, super::channel::behind());
        } else {
            poster::draw(&mut pen, r, &w.tiles[cursor]);
        }
        pen.focus(r, 4.0, false);
        if !cx.inert {
            cx.st.tile = Some(r);
        }
        tile_click(&click(ui, "focused-tile", r), cursor, true, out);
    }
    pen.p = whole;
    // Where the rows scroll: how far down, in the frame's margin.
    if f.scroll && f.rows > shown_rows {
        let track = Rect::from_min_size(pos2(right + 10.0 * s, area.top()), vec2(4.0 * s, area.height()));
        let part = |row: usize| track.top() + track.height() * row as f32 / f.rows as f32;
        pen.fill(track, 2.0, pen::white(28));
        pen.fill(track.with_min_y(part(first)).with_max_y(part(first + shown_rows)), 2.0, pen::white(150));
    }
    // The line that names it, on the frame's edge.
    let line = Rect::from_min_max(pos2(left, bottom + 4.0 * s), pos2(right, bottom + (4.0 + LINE_H) * s));
    let base = pen.centre_baseline(line.center().y, 18.0);
    if n == 0 {
        let l = look(18.0, Face::Regular, pal().text_dim);
        pen.text("No games here.", l, At::Left, left, base, None, Role::Other, line);
        return;
    }
    // A soft shade behind the words only: the floor is at its brightest beside
    // them.
    let shade = pen.p.add(Shape::Noop);
    let mut said = left;
    let name = look(18.0, Face::Bold, pal().text);
    let (_, end) = pen.text(&w.line.0, name, At::Left, left, base, Some(right - left), Role::Other, line);
    let rest = right - end - 14.0 * s;
    if rest > 60.0 * s {
        let facts = look(grid::TEXT, Face::Regular, pal().text_dim);
        said = pen.text(&w.line.1, facts, At::Left, end + 14.0 * s, base, Some(rest), Role::Value, line).1;
    }
    let behind = line.with_min_x(left - 16.0 * s).with_max_x(said.max(end) + 24.0 * s).expand2(vec2(0.0, 4.0 * s));
    let soft = egui::epaint::RectShape::filled(behind, 6.0 * s, line_shade()).with_blur_width(8.0 * s);
    pen.p.set(shade, soft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::pen::contrast::over_white;

    #[test]
    fn text_over_a_white_picture_reads() {
        crate::look::in_each(|_| {
            for fill in [pal().panel] {
                for text in [pal().text, pal().text_2, pal().text_dim] {
                    assert!(over_white(text, &[fill]) >= 4.5, "{text:?} on {fill:?}: {}", over_white(text, &[fill]));
                }
                assert!(over_white(pal().accent, &[fill]) >= 3.0, "symbols on {fill:?}");
                // (Paper is solid.)
                assert!(crate::look::printed() || fill.a() < 255, "still see-through");
            }
        });
    }
}
