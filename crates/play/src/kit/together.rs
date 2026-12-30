//! The inside of the Together place (docs/ui-kit.md, "Together"): three bands
//! stacked on the horizon. At the top, the games hosted on the network; under
//! it two shelves of posters, the games that can be hosted and the games for
//! two on this screen. The launcher says what is there and where the focus is
//! ([`Together`]); this draws it and reports the mouse.

use super::front::Event;
use super::grid;
use super::log::{Log, Role};
use super::motion::{self, Pace, Value};
use super::pen::{self, look, At, Face, Pen};
use super::poster::{self, Tile};
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui};

/// The content inside its place, design points: from its top and from its
/// foot.
const TOP: f32 = 18.0;
const FOOT: f32 = 8.0;
/// The network's band with nobody hosting, and with hosts.
const QUIET_H: f32 = 70.0;
const HOSTS_H: f32 = 178.0;
/// A host's card: its narrowest and widest, and between two.
const CARD_MIN: f32 = 300.0;
const CARD_MAX: f32 = 430.0;
const CARD_GAP: f32 = 16.0;
/// A place in a host's game.
const MARK: (f32, f32, f32) = (12.0, 16.0, 17.0);
/// A full game's card is dimmed by this much black.
const FULL_DARK: u8 = 97;
/// Under the network's band, and between the shelves.
const UNDER_LOBBY: f32 = 16.0;
const BETWEEN: f32 = 12.0;
/// The focused shelf's share is the rest of the height, the other's this
/// part of it at the most, and neither taller than these.
const SMALL_PART: f32 = 0.36;
const SMALL_MAX: f32 = 190.0;
const LARGE_MAX: f32 = 330.0;
/// A band's heading line, and where its content starts.
const HEAD_BASE: f32 = 22.0;
const CONTENT: f32 = 34.0;
/// Above and below the posters, inside a shelf.
const AIR: f32 = 8.0;
const GAP: f32 = 12.0;
/// The lit poster against the others.
const LIT: f32 = 1.045;
/// What the lit poster's glow may spill over.
const SPILL: f32 = 14.0;
/// The fade where a row goes on, and how faint a card wholly past the edge.
const FADE: f32 = 80.0;
const PAST: f32 = 0.8;
/// How much black lies over a poster: of another band, and of this one.
const DARK_AWAY: u8 = 97;
const DARK_HERE: u8 = 36;

/// The bands, top to bottom.
pub const LOBBY: usize = 0;
pub const SHELVES: [usize; 2] = [1, 2];

#[derive(Clone, Debug)]
pub struct Together {
    /// The games hosted on the network, those with a place first.
    pub hosts: Vec<HostCard>,
    pub shelves: [Shelf; 2],
    /// The focus: its band and its place in it.
    pub at: (usize, usize),
    /// Each band's remembered place.
    pub cols: [usize; 3],
}

#[derive(Clone, Debug)]
pub struct HostCard {
    /// Which host: the same one while it is heard.
    pub key: std::net::SocketAddr,
    /// The game's poster, without its title.
    pub art: Tile,
    pub title: String,
    pub who: String,
    pub players: usize,
    pub max: usize,
    /// Why it can't be joined, places or not.
    pub why: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Shelf {
    pub title: &'static str,
    /// What the heading says while the focus is elsewhere.
    pub summary: String,
    /// What stands in an empty one.
    pub empty: &'static str,
    pub items: Vec<ShelfItem>,
}

#[derive(Clone, Debug)]
pub struct ShelfItem {
    pub name: String,
    /// What you get: "2 to 4 machines", "Split screen".
    pub detail: String,
    /// The poster with its title, and without.
    pub titled: Tile,
    pub plain: Tile,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// When the player came here, while they stay.
    arrived: Option<f64>,
    /// Each host's card, and how far it still has to come in.
    cards: Vec<(std::net::SocketAddr, Value)>,
    /// Each shelf's lit place, on its way.
    at: [Value; 2],
    /// The lit host's place, on its way.
    host: Value,
    /// The network's band's height, and how large the second shelf is
    /// against the first (0 the first, 1 the second), on their way.
    lobby: Value,
    grown: Value,
    started: bool,
}

impl State {
    /// Whether Together is the place shown, at the screen's time `now`.
    pub(super) fn shown(&mut self, shown: bool, now: f64) {
        self.arrived = shown.then(|| self.arrived.unwrap_or(now));
    }
}

/// How long the light takes along the quiet line, and how many times it goes.
const SWEEP: f64 = 2.6;
const SWEEPS: f64 = 3.0;
/// Its width.
const LIGHT: f32 = 140.0;
/// From how far to the right a new host's card comes in.
const SLIDE: f32 = 60.0;

/// The quiet line under the band, and the light that goes along it when the
/// player arrives: `since` then, if it is to move.
fn line(pen: &mut Pen, r: Rect, since: Option<f64>, now: f64) -> bool {
    let s = pen.s;
    pen.fill(r, 0.0, pal().accent.gamma_multiply(0.22));
    let Some(t) = since.map(|since| (now - since) / SWEEP).filter(|t| (0.0..SWEEPS).contains(t)) else {
        return false;
    };
    let wide = LIGHT * s;
    let x = r.left() - wide + t.fract() as f32 * (r.width() + wide);
    let mut mesh = egui::Mesh::default();
    for (at, colour) in
        [(x, egui::Color32::TRANSPARENT), (x + wide / 2.0, pal().accent), (x + wide, egui::Color32::TRANSPARENT)]
    {
        mesh.colored_vertex(pos2(at, r.top()), colour);
        mesh.colored_vertex(pos2(at, r.bottom()), colour);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    pen.p.with_clip_rect(r.intersect(pen.p.clip_rect())).add(egui::Shape::mesh(mesh));
    true
}

/// Where the content's parts are in `pane`: the network's band and the two
/// shelves.
fn bands(pane: Rect, s: f32, lobby: f32, grown: f32) -> [Rect; 3] {
    let top = pane.top() + TOP * s;
    let rest = (pane.bottom() - FOOT * s - top) / s - lobby - UNDER_LOBBY - BETWEEN;
    let small = (rest * SMALL_PART).min(SMALL_MAX);
    let large = (rest - small).min(LARGE_MAX);
    let first_h = large + (small - large) * grown;
    let second_h = small + (large - small) * grown;
    let band = |y: f32, h: f32| Rect::from_min_size(pos2(pane.left(), top + y * s), vec2(pane.width(), h * s));
    let first = lobby + UNDER_LOBBY;
    [band(0.0, lobby), band(first, first_h), band(first + first_h + BETWEEN, second_h)]
}

/// A band's heading: its name, and what follows it on the same line.
struct Head<'a> {
    name: &'a str,
    here: bool,
    /// The lit item and what you get, in the focused band.
    lit: Option<(&'a str, &'a str)>,
    /// Said instead elsewhere.
    summary: &'a str,
    count: Option<String>,
}

fn heading(pen: &mut Pen, band: Rect, (left, right): (f32, f32), head: &Head) {
    let s = pen.s;
    let base = band.top() + HEAD_BASE * s;
    // (The floor runs behind: the words keep their ground, under a shade
    // soft enough to have no edge of its own.)
    let shades = [pen.p.add(egui::Shape::Noop), pen.p.add(egui::Shape::Noop)];
    let colour = if head.here { pal().text } else { pal().text_2 };
    let name = look(22.0, Face::Title, colour);
    let mut end = pen.text(head.name, name, At::Left, left, base, Some(right - left), Role::Heading, band).1;
    let counted = head.count.as_deref().map(|count| {
        let l = look(16.0, Face::Regular, pal().text_dim);
        pen.text(count, l, At::Right, right, base, None, Role::Value, band).0
    });
    let count = counted.map_or(right, |x| x - 14.0 * s);
    let mut say = |pen: &mut Pen, text: &str, l, gap: f32| {
        let x = end + gap * s;
        if count - x > 40.0 * s {
            end = pen.text(text, l, At::Left, x, base, Some(count - x), Role::Other, band).1;
        }
    };
    match head.lit {
        Some((name, detail)) => {
            say(pen, name, look(19.0, Face::Semi, pal().text), 20.0);
            say(pen, "·", look(17.0, Face::Regular, pal().text_dim), 12.0);
            say(pen, detail, look(17.0, Face::Regular, pal().text_2), 12.0);
        }
        None => say(pen, head.summary, look(17.0, Face::Regular, pal().text_dim), 14.0),
    }
    let soft = |from: f32, to: f32| {
        let behind =
            Rect::from_min_max(pos2(from - 28.0 * s, band.top() - 8.0 * s), pos2(to + 36.0 * s, band.top() + 38.0 * s));
        egui::epaint::RectShape::filled(behind, 16.0 * s, super::front::line_shade()).with_blur_width(22.0 * s)
    };
    pen.p.set(shades[0], soft(left, end));
    if let Some(x) = counted {
        pen.p.set(shades[1], soft(x, right));
    }
}

fn click(ui: &Ui, id: impl std::hash::Hash + std::fmt::Debug, r: Rect) -> egui::Response {
    ui.interact(r, Id::unique(("together", id)), Sense::CLICK)
}

/// Draw the place in `pane`, its text between `edges`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    state: &mut State,
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    t: &Together,
    pane: Rect,
    edges: (f32, f32),
    out: &mut Vec<Event>,
) -> [Rect; 3] {
    let ctx = ui.ctx().clone();
    let (now, reduced) = (ctx.input(|i| i.time), motion::reduced(&ctx));
    let lobby_h = if t.hosts.is_empty() { QUIET_H } else { HOSTS_H };
    // The second shelf is the large one only while the focus is on it.
    let grown = if t.at.0 == SHELVES[1] { 1.0 } else { 0.0 };
    if !state.started {
        for (at, row) in state.at.iter_mut().zip(SHELVES) {
            at.jump(t.cols[row] as f32);
        }
        state.host.jump(t.cols[LOBBY] as f32);
        state.lobby.jump(lobby_h);
        state.grown.jump(grown);
    }
    state.lobby.travel(lobby_h, Pace::Shift, now, reduced);
    state.grown.travel(grown, Pace::Shift, now, reduced);
    let grown = state.grown.drive(&ctx);
    let areas = bands(pane, s, state.lobby.drive(&ctx), grown);
    state.host.travel(t.cols[LOBBY] as f32, Pace::Move, now, reduced);
    let host = state.host.drive(&ctx);
    // A host not there a moment ago slides in (those found here already are
    // in their places).
    let fresh = if state.started { SLIDE } else { 0.0 };
    state.cards.retain(|(key, _)| t.hosts.iter().any(|h| h.key == *key));
    for h in &t.hosts {
        if !state.cards.iter().any(|(key, _)| *key == h.key) {
            state.cards.push((h.key, Value::at_rest(fresh)));
        }
    }
    let cards = &mut state.cards;
    let offsets: Vec<f32> = t
        .hosts
        .iter()
        .map(|h| {
            let card = cards.iter_mut().find(|c| c.0 == h.key).map(|c| &mut c.1);
            card.map_or(0.0, |v| {
                v.travel(0.0, Pace::Scene, now, reduced);
                v.drive(&ctx)
            })
        })
        .collect();
    state.started = true;
    let since = state.arrived.filter(|_| !reduced);
    if lobby(log, ui, s, t, areas[LOBBY], edges, host, &offsets, since, now, out) {
        ctx.request_repaint();
    }
    for (i, row) in SHELVES.into_iter().enumerate() {
        state.at[i].travel(t.cols[row] as f32, Pace::Move, now, reduced);
        let at = state.at[i].drive(&ctx);
        let large = if i == 0 { 1.0 - grown } else { grown };
        shelf(log, ui, s, t, row, areas[row], edges, at, large, out);
    }
    areas
}

/// The games hosted on the network: a card each, or a quiet line. `at`: the
/// lit card, on its way.
#[allow(clippy::too_many_arguments)]
fn lobby(
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    t: &Together,
    band: Rect,
    (left, right): (f32, f32),
    at: f32,
    offsets: &[f32],
    since: Option<f64>,
    now: f64,
    out: &mut Vec<Event>,
) -> bool {
    let mut pen = Pen::new(ui, s, log);
    let here = t.at.0 == LOBBY;
    let joinable = t.hosts.iter().filter(|h| h.why.is_none() && h.players < h.max).count();
    let summary = match joinable {
        _ if t.hosts.is_empty() => String::new(),
        0 if t.hosts.iter().any(|h| h.why.is_some()) => "none you can join".to_string(),
        0 => "no places left".to_string(),
        1 => "1 game to join".to_string(),
        n => format!("{n} games to join"),
    };
    let head = Head { name: "On your network", here, lit: None, summary: &summary, count: None };
    heading(&mut pen, band, (left, right), &head);
    let top = band.top() + CONTENT * s;
    if t.hosts.is_empty() {
        let base = top + 20.0 * s;
        let l = look(17.0, Face::Regular, pal().text_2);
        let end = pen.text("Nobody is hosting right now.", l, At::Left, left, base, None, Role::Help, band).1;
        let more = if (right - left) / s > 900.0 {
            "A game shows up here the moment someone on your network hosts one."
        } else {
            "Hosted games show up here."
        };
        let x = end + 14.0 * s;
        let l = look(17.0, Face::Regular, pal().text_dim);
        pen.text(more, l, At::Left, x, base, Some(right - x), Role::Help, band);
        let r = Rect::from_min_max(pos2(left, band.bottom() - 2.0 * s), pos2(right, band.bottom()));
        return line(&mut pen, r, since, now);
    }
    let n = t.hosts.len() as f32;
    let width = right - left;
    let w = ((width - (n - 1.0) * CARD_GAP * s) / n).clamp(CARD_MIN * s, CARD_MAX * s);
    let step = w + CARD_GAP * s;
    let strip = n * step - CARD_GAP * s;
    let end = (strip - width).max(0.0);
    let shift = (at * step - (width - w) / 2.0).clamp(0.0, end);
    let view =
        Rect::from_min_max(pos2(left - SPILL * s, band.top()), pos2(right + SPILL * s, band.bottom() + SPILL * s));
    for (i, host) in t.hosts.iter().enumerate() {
        let off = offsets.get(i).copied().unwrap_or(0.0);
        let x = left - shift + i as f32 * step + off * s;
        // (Its full size from the start: the band opens over it.)
        let foot = band.top() + (HOSTS_H - 4.0) * s;
        let r = Rect::from_min_max(pos2(x, top + 4.0 * s), pos2(x + w, foot));
        let seen = r.intersect(view);
        if !seen.is_positive() {
            continue;
        }
        if click(ui, (LOBBY, i), seen).clicked() {
            out.push(Event::Row(LOBBY, i));
        }
        let mut pen = Pen::new(ui, s, log);
        pen.p = pen.p.with_clip_rect(view.intersect(pen.p.clip_rect()));
        // (One that runs past the edge is that much fainter.)
        let past = ((r.right() - right) / r.width()).clamp(0.0, 1.0);
        // (Print does not fade: it is cut at the frame's edge.)
        let past = if crate::look::printed() { 0.0 } else { past };
        let slid = if crate::look::printed() { 1.0 } else { 1.0 - off / SLIDE };
        pen.p.multiply_opacity(slid * (1.0 - past * PAST));
        card(&mut pen, r, host, t.at == (LOBBY, i));
    }
    // Room left after them says that more may come.
    let x = left + strip + CARD_GAP * s;
    if t.hosts.len() < 3 && width / s > 900.0 && right - x > 150.0 * s {
        let mut pen = Pen::new(ui, s, log);
        let l = look(16.0, Face::Regular, pal().text_dim);
        let wide = (right - x).min(260.0 * s);
        let at = pos2(x, top + ((HOSTS_H - CONTENT) / 2.0 - 22.0) * s);
        super::detail::paragraph(
            &mut pen,
            "reModel keeps listening for other hosts.",
            l,
            at,
            wide,
            2,
            band,
            Role::Help,
        );
    }
    false
}

/// A hosted game: its poster, title, who hosts it and the places.
fn card(pen: &mut Pen, r: Rect, host: &HostCard, lit: bool) {
    // (What is read lies on paper.)
    let _sheet = crate::look::sheet();
    let s = pen.s;
    if lit && !crate::look::printed() {
        let glow =
            egui::epaint::RectShape::filled(r.expand(2.0 * s), grid::RADIUS * s, pal().accent.gamma_multiply(0.42))
                .with_blur_width(22.0 * s);
        pen.p.add(glow);
    }
    pen.fill(r, grid::RADIUS, pal().panel);
    if lit {
        pen.fill(r, grid::RADIUS, pen::focus_fill());
        pen.focus(r, grid::RADIUS, false);
    } else {
        pen.outline(r, grid::RADIUS, 1.5, pen::white(40));
    }
    let h = r.height() - 20.0 * s;
    let art = Rect::from_min_size(r.min + vec2(10.0, 10.0) * s, vec2(h / 1.5, h));
    poster::draw(pen, art, &host.art);
    pen.outline(art, 4.0, 1.0, pen::white(50));
    let x = art.right() + 16.0 * s;
    let wide = (r.right() - 18.0 * s - x).max(1.0);
    let name = pen.job(&host.title, look(26.0, Face::Title, pal().text));
    let name = pen.wrapped(name, wide, 2);
    let (w, mh, step) = MARK;
    let left = host.max.saturating_sub(host.players);
    let said = match left {
        _ if host.why.is_some() => host.why.clone().unwrap_or_default(),
        0 => "Full".to_string(),
        1 => "1 place left".to_string(),
        n => format!("{n} places left"),
    };
    let l = if left == 0 && host.why.is_none() {
        look(16.0, Face::Regular, pal().text_dim)
    } else {
        look(16.0, Face::Semi, pal().text)
    };
    let places = if host.why.is_some() { 0 } else { host.max };
    let marks = places as f32 * step * s;
    // (The words go under the places where they don't fit beside them.)
    let beside = marks + 8.0 * s + pen.width(&said, l) <= wide;
    let block = name.size().y + 24.0 * s + 9.0 * s + mh * s + if beside { 0.0 } else { 24.0 * s };
    let mut y = r.center().y - block / 2.0;
    let after = y + name.size().y;
    pen.put(name, pos2(x, y), Role::Other, 26.0, r);
    y = after + 3.0 * s;
    let who = format!("{} is hosting", host.who);
    let small = look(17.0, Face::Regular, pal().text_2);
    pen.text(&who, small, At::Left, x, y + 17.0 * s, Some(wide), Role::Other, r);
    y += 30.0 * s;
    for i in 0..places {
        let mark = Rect::from_min_size(pos2(x + i as f32 * step * s, y), vec2(w, mh) * s);
        if i < host.players {
            pen.fill(mark, 2.0, pal().text);
        } else {
            pen.outline(mark, 2.0, 1.5, pen::white(128));
        }
    }
    let (at, base) = if places == 0 {
        (x, y + 13.0 * s)
    } else if beside {
        (x + marks + 8.0 * s, y + 13.0 * s)
    } else {
        (x, y + mh * s + 20.0 * s)
    };
    pen.text(&said, l, At::Left, at, base, Some(r.right() - 8.0 * s - at), Role::Value, r);
    if left == 0 {
        pen.fill(r, grid::RADIUS, pen::veil(FULL_DARK));
    }
}

/// A band's posters in a row, the lit one kept in the middle until an end is
/// reached. `at`: the lit place, on its way.
#[allow(clippy::too_many_arguments)]
fn shelf(
    log: &mut Log,
    ui: &mut Ui,
    s: f32,
    t: &Together,
    row: usize,
    band: Rect,
    (left, right): (f32, f32),
    at: f32,
    large: f32,
    out: &mut Vec<Event>,
) {
    let shelf = &t.shelves[row - 1];
    let here = t.at.0 == row;
    let col = t.cols[row].min(shelf.items.len().saturating_sub(1));
    let item = shelf.items.get(col);
    let mut pen = Pen::new(ui, s, log);
    let head = Head {
        name: shelf.title,
        here,
        lit: item.filter(|_| here).map(|i| (i.name.as_str(), i.detail.as_str())),
        summary: &shelf.summary,
        count: (here && item.is_some()).then(|| format!("{} of {}", col + 1, shelf.items.len())),
    };
    heading(&mut pen, band, (left, right), &head);
    let top = band.top() + CONTENT * s;
    let Some(_) = item else {
        let l = look(17.0, Face::Regular, pal().text_2);
        pen.text(shelf.empty, l, At::Left, left, top + 24.0 * s, Some(right - left), Role::Help, band);
        return;
    };
    let h = band.bottom() - top - 2.0 * AIR * s;
    let w = h / 1.5;
    let step = w + GAP * s;
    let strip = shelf.items.len() as f32 * step - GAP * s;
    let end = (strip - (right - left)).max(0.0);
    let shift = (at * step - (right - left - w) / 2.0).clamp(0.0, end);
    let rect_of = |i: usize| Rect::from_min_size(pos2(left - shift + i as f32 * step, top + AIR * s), vec2(w, h));
    let view = Rect::from_min_max(pos2(left - SPILL * s, top - 4.0 * s), pos2(right + SPILL * s, band.bottom()));
    // Where the row goes on, its posters fade into the floor: by their own
    // alpha, so that no edge of a shade shows against it.
    let from = right + (SPILL - FADE) * s;
    let printed = crate::look::printed();
    let more = if printed { 0.0 } else { ((end - shift) / step).clamp(0.0, 1.0) };
    // And the same where it came from.
    let to = left + (FADE - SPILL) * s;
    let before = if printed { 0.0 } else { (shift / step).clamp(0.0, 1.0) };
    let alpha = |x: f32| {
        (1.0 - more * ((x - from) / (FADE * s)).clamp(0.0, 1.0))
            * (1.0 - before * ((to - x) / (FADE * s)).clamp(0.0, 1.0))
    };
    // (The lit one last, over its neighbours.)
    let others = (0..shelf.items.len()).filter(|&i| !(here && i == col));
    for i in others.chain((here).then_some(col)) {
        let lit = here && i == col;
        let r = rect_of(i);
        let r = if lit { Rect::from_center_size(r.center(), r.size() * LIT) } else { r };
        let seen = r.intersect(view);
        if !seen.is_positive() {
            continue;
        }
        if click(ui, (row, i), seen).clicked() {
            out.push(Event::Row(row, i));
        }
        let (on, back) = (!lit && more > 0.0 && r.right() > from, !lit && before > 0.0 && r.left() < to);
        let fades = on || back;
        let mut pen = Pen::new(ui, s, log);
        // (A printed poster's block of ink stands outside the row's frame.)
        let frame = if lit && printed { view.expand(8.0 * s) } else { view };
        let clip = frame.intersect(pen.p.clip_rect());
        let lo = if back { to.max(clip.left()) } else { clip.left() };
        let hi = if on { from.min(clip.right()) } else { clip.right() };
        let solid = Rect::from_min_max(pos2(lo, clip.top()), pos2(hi.max(lo), clip.bottom()));
        pen.p = pen.p.with_clip_rect(solid);
        if lit && !printed {
            let glow = egui::epaint::RectShape::filled(r.expand(2.0 * s), 4.0 * s, pal().accent.gamma_multiply(0.45))
                .with_blur_width(26.0 * s);
            pen.p.add(glow);
        }
        // (A small shelf's titles can't be read: its heading names the game.)
        let item = &shelf.items[i];
        let tile = if large > 0.5 { &item.titled } else { &item.plain };
        let dark = match (printed, here) {
            (true, _) => 0,
            (_, true) => DARK_HERE,
            _ => DARK_AWAY,
        };
        if fades {
            poster::draw(&mut pen, r, &Tile { title: None, ..tile.clone() });
        } else {
            poster::draw(&mut pen, r, tile);
        }
        if lit && printed {
            pen.keyed(r);
        } else if lit {
            pen.outline(r.expand(2.0 * s), 4.0, 2.0, pal().accent);
        } else {
            pen.fill(r, 4.0, pen::veil(dark));
            // Where the band was left, if not at its start.
            let kept = !here && i == col && col > 0;
            pen.outline(r, 4.0, if kept { 1.5 } else { 1.0 }, pen::white(if kept { 115 } else { 36 }));
        }
        if fades {
            pen.p.set_clip_rect(clip);
            let ahead = Rect::from_min_max(pos2(r.left().max(from), r.top()), r.max);
            let behind = Rect::from_min_max(r.min, pos2(r.right().min(to), r.bottom()));
            for (side, part) in [(on, ahead), (back, behind)] {
                let part = part.intersect(view);
                if side && part.is_positive() {
                    pen.p.add(egui::Shape::mesh(faded(tile.art, r, part, dark, alpha)));
                }
            }
            pen.p.multiply_opacity(alpha(r.center().x));
            poster::lettering(&mut pen, r, tile);
        }
    }
}

/// `part` of the poster at `r`, its veil in its colour and its alpha by
/// `alpha` of each side (which runs evenly between them).
fn faded(art: Option<egui::TextureId>, r: Rect, part: Rect, dark: u8, alpha: impl Fn(f32) -> f32) -> egui::Mesh {
    let mut mesh = art.map_or_else(egui::Mesh::default, egui::Mesh::with_texture);
    let base = if art.is_some() { egui::Color32::WHITE } else { pal().blank };
    let lit = 1.0 - f32::from(dark) / 255.0;
    for x in [part.left(), part.right()] {
        let a = alpha(x);
        let of = |v: u8| (f32::from(v) * lit * a).round() as u8;
        let colour =
            egui::Color32::from_rgba_premultiplied(of(base.r()), of(base.g()), of(base.b()), (255.0 * a) as u8);
        for y in [part.top(), part.bottom()] {
            let uv = if art.is_some() {
                pos2((x - r.left()) / r.width(), (y - r.top()) / r.height())
            } else {
                egui::epaint::WHITE_UV
            };
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv, color: colour });
        }
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh
}
