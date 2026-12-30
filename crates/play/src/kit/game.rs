//! L6, the game's page (docs/ui-kit.md): the Channels scene with the chosen
//! game's picture large at the left, grown from where the player came from;
//! its name, what to do with it, its version and cabinet beside it; below, a
//! shelf with tabs.

use super::bar::{self, Cap};
use super::channel;
use super::front;
use super::grid::{self, Style};
use super::log::Role;
use super::motion::{self, Pace};
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Control, Entry, GameAction, GameView, Shelf, Slot};
use super::state::Hit;
use super::{detail, hints, marquee, parts, rows, Cx, Event, Source};
use crate::look::{pal, printed};
use egui::{pos2, vec2, Id, Rect, Sense, TextureId, Ui, UiBuilder};

/// The picture: its top and height, design points; less in a narrow window.
const TOP: f32 = 76.0;
const HERO_H: f32 = 380.0;
const HERO_H_NARROW: f32 = 324.0;
/// What a short window keeps under the picture for the shelf and the hint bar.
const UNDER_HERO: f32 = SHELF_AIR + 46.0 + 150.0 + grid::HINT_H;
/// Between the picture and the column beside it.
const BESIDE: f32 = 26.0;
/// The cabinet drawing's largest side.
const CABINET: f32 = 258.0;
/// From this width the poster stands beside the cabinet.
const WIDE: f32 = 1500.0;
/// The cabinet draws itself in over this long, this long after opening.
const DRAW_IN: f64 = 1.5;
const DRAW_AFTER: f64 = 0.26;
/// A save's card: the most its height, and the gap between two.
const CARD_H: f32 = 176.0;
const CARD_GAP: f32 = 14.0;
/// A cover's card: the most its height, its words' width and the gap before
/// them, and the gap to the next.
const COVER_H: f32 = 150.0;
const WORDS: f32 = 66.0;
const WORDS_GAP: f32 = 20.0;
const COVER_GAP: f32 = 18.0;
/// The tile of words that ends the covers.
pub const MORE: &str = "cover-more";
/// Between the picture's foot and the tabs.
const SHELF_AIR: f32 = 14.0;
/// The pad's drawing: the least and most its height, the room for its
/// labels each side, and what is left for the words beside it.
const PAD_H: f32 = 130.0;
const PAD_MOST: f32 = 230.0;
const PAD_LABELS: f32 = 150.0;
const PAD_BESIDE: f32 = 340.0;
/// A row of the shelf is no wider than this.
const ROW_W: f32 = 560.0;

/// The egui id of an action's button.
pub fn action_id(id: &str) -> Id {
    Id::unique(("kit-action", id))
}

/// Where the picture stands once the page is up.
pub fn hero(screen: Rect, s: f32) -> Rect {
    let (left, _) = grid::frame(screen, s);
    let most = if screen.width() / s < grid::NARROW { HERO_H_NARROW } else { HERO_H } * s;
    let h = most.min(screen.height() - (TOP + UNDER_HERO) * s);
    Rect::from_min_size(pos2(left, screen.top() + TOP * s), vec2(h * 4.0 / 3.0, h))
}

fn between(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min + (b.min - a.min) * t, a.max + (b.max - a.max) * t)
}

/// How far a part that comes in `after` seconds over `over` is, eased.
fn arrived(since: f64, after: f64, over: f64) -> f32 {
    let t = ((since - after) / over).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// The opacity of a part `come` of the way in: print slides, it does not fade.
fn opacity(come: f32) -> f32 {
    if printed() {
        1.0
    } else {
        come
    }
}

/// The Players row at its widest, and what of it is neither its name nor its
/// value.
const PLAYERS_W: f32 = 340.0;
const PLAYERS_PAD: f32 = 84.0;

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, page: &GameView, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    let ctx = ui.ctx().clone();
    let (now, reduced) = (cx.time, motion::reduced(&ctx));
    // (Under another layer it is simply there.)
    let still = reduced || page.covered;
    if page.covered {
        cx.st.game_grow.jump(1.0);
    } else {
        cx.st.game_grow.travel(1.0, Pace::Scene, now, reduced);
    }
    let grown = cx.st.game_grow.drive(&ctx);
    // (Print: on the navy ground, with slips for what is read.)
    let _ground = crate::look::on_ground();
    let since = now - *cx.st.game_since.get_or_insert(now);
    let since = if still { 60.0 } else { since };
    if since < DRAW_AFTER + DRAW_IN {
        ctx.request_repaint();
    }
    let (left, right) = grid::frame(screen, s);
    let foot = screen.bottom() - grid::HINT_H * s;
    let at = hero(screen, s);
    let r = between(page.from.unwrap_or(at), at, grown);
    // (The preview window's size once the page has grown, inside its mount.)
    let mount = if printed() { 8.0 * s } else { 0.0 };
    ui.ctx().data_mut(|d| d.insert_temp(super::front::window_size_id(), at.shrink(mount).size()));
    light(ui, page, r, foot, s);

    let back = match cx.st.source {
        Source::Pad => Cap::B,
        Source::Keys => Cap::Key("Esc"),
    };
    if marquee::crumb(cx.log, ui, s, screen, page.logo, (&back, page.home), (&page.title, None)) && !page.covered {
        cx.out.push(Event::Back);
    }

    // The column comes in from the right, the words after the buttons.
    let words = arrived(since, 0.22, 0.3);
    ui.scope(|ui| {
        ui.set_opacity(opacity(arrived(since, 0.14, 0.3)));
        let dx = (1.0 - arrived(since, 0.14, 0.3)) * 26.0 * s;
        column(cx, ui, page, at, right, dx, words, since);
    });
    if printed() {
        // The paper mount, the picture tipped in.
        ui.painter().rect_filled(r, 0.0, pal().panel);
        front::picture(cx, ui, &page.hero, r.shrink(8.0 * s));
        let hair = egui::Stroke::new(1.0 * s, pal().screen_edge);
        ui.painter().rect_stroke(r.shrink(8.0 * s), 0.0, hair, egui::StrokeKind::Outside);
    } else {
        front::picture(cx, ui, &page.hero, r);
    }
    // The preview, being made: a line along the picture's foot.
    if let Some(done) = page.hero.progress {
        let line = Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0 * s), r.max);
        if printed() {
            crate::theme::control_strip(ui.painter(), r.center_bottom() - vec2(0.0, 16.0 * s), s, done);
        } else {
            let part = line.with_max_x(line.left() + line.width() * done.clamp(0.0, 1.0));
            ui.painter().rect_filled(part.expand2(vec2(0.0, 2.0 * s)), 2.0 * s, pal().accent.gamma_multiply(0.25));
            ui.painter().rect_filled(part, 0.0, pal().accent);
        }
    }
    let edge = egui::Stroke::new(1.0 * s, if printed() { pal().screen_edge } else { pen::white(60) });
    ui.painter().rect_stroke(r, 0.0, edge, egui::StrokeKind::Outside);
    ui.scope(|ui| {
        let come = arrived(since, 0.26, 0.34);
        ui.set_opacity(opacity(come));
        let top = at.bottom() + SHELF_AIR * s + (1.0 - come) * 36.0 * s;
        // Darker under the shelf, so that its words read over the horizon.
        // (The quiet printed ground needs none: tested.)
        let edge = at.bottom() + SHELF_AIR * s / 2.0;
        if !printed() {
            let under = Rect::from_min_max(pos2(screen.left(), edge), pos2(screen.right(), foot));
            let beyond = crate::stage::ground(ui.painter());
            let under = crate::stage::to_window(ui.ctx(), under);
            beyond.rect_filled(under, 0.0, pen::veil(190));
            // (The tabs stand on a plain row: the hill line runs just there.)
            let tabs = Rect::from_min_max(pos2(screen.left(), edge), pos2(screen.right(), top + 44.0 * s));
            beyond.rect_filled(
                crate::stage::to_window(ui.ctx(), tabs.intersect(Rect::everything_above(foot))),
                0.0,
                pen::veil(235),
            );
            beyond.hline(under.x_range(), edge, egui::Stroke::new(1.0 * s, pen::white(24)));
        }
        shelf(cx, ui, page, (left, right), top, foot);
    });
    if page.covered {
        crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), screen), 0.0, pen::veil(110));
    } else {
        let r = Rect::from_min_max(pos2(screen.left(), foot), screen.max);
        bar::hint_bar(cx, ui, r, (left, right), hint.hints, &hint.note);
    }
}

/// The page's picture on its way back to where it came from: over the
/// launcher, the live preview or the cover.
pub fn leaving(
    ctx: &egui::Context,
    texture: egui::TextureId,
    uv: Rect,
    // Set for a poster, which is not stretched.
    aspect: Option<f32>,
    (from, to): (Rect, Rect),
    t: f32,
) {
    let t = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("game-leaving")));
    let mut at = between(from, to, t);
    if let Some(aspect) = aspect {
        let w = at.width().min(at.height() * aspect);
        at = Rect::from_center_size(at.center(), egui::vec2(w, w / aspect));
    }
    // (Whole until it lands: its place stands empty till then.)
    p.image(texture, at, uv, egui::Color32::WHITE);
}

/// The picture's light beside it and on the floor, as on its channel.
fn light(ui: &mut Ui, page: &GameView, r: Rect, foot: f32, s: f32) {
    let c = &page.hero;
    let live = c.live.and_then(|l| l.light.map(|t| (t, l.alpha)));
    let blur = c.row.iter().find(|i| i.0 == 0).and_then(|i| i.1.blur);
    match (live, blur) {
        (Some((t, alpha)), _) if alpha > 0.0 => channel::light(ui.painter(), r, foot, s, t, alpha),
        (_, Some(t)) => channel::light(ui.painter(), r, foot, s, t, 0.0),
        _ => {}
    }
}

/// The name, what to do, the version, where the player stands; the cabinet.
#[allow(clippy::too_many_arguments)]
fn column(cx: &mut Cx, ui: &mut Ui, page: &GameView, hero: Rect, right: f32, dx: f32, words: f32, since: f64) {
    let s = cx.s;
    let ctx = ui.ctx().clone();
    let narrow = ctx.content_rect().width() / s < grid::NARROW;
    let x = hero.right() + BESIDE * s + dx;
    let room = right - x;
    let within = Rect::from_min_max(pos2(x, hero.top() - 8.0 * s), pos2(right + 30.0 * s, hero.bottom()));
    let top = hero.top();
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let long = page.title.chars().count() > 22;
        let sizes = match (narrow, long) {
            (false, false) => [52.0, 43.0, 36.0],
            (false, true) => [43.0, 36.0, 30.0],
            (true, false) => [39.0, 31.0, 26.0],
            (true, true) => [31.0, 26.0, 22.0],
        };
        let mut title = look(sizes[0], Face::Title, pal().text);
        for size in sizes {
            title.size = size;
            if pen.width(&page.title, title) <= room {
                break;
            }
        }
        let base = top + if printed() { 45.0 } else { 40.0 } * s;
        pen.text(&page.title, title, At::Left, x, base, Some(room), Role::Other, within);
        let facts = look(18.0, Face::Regular, pal().text_2);
        pen.text(&page.facts, facts, At::Left, x, top + 70.0 * s, Some(room), Role::Other, within);
    }
    // The actions, in one row where the column is wide enough.
    let (h, gap) = (44.0 * s, 10.0 * s);
    let mut at = pos2(x, top + 88.0 * s);
    for (i, a) in page.actions.iter().enumerate() {
        let w = action_width(cx, ui, a);
        if at.x > x && at.x + w > right + 1.0 {
            at = pos2(x, at.y + h + gap);
        }
        action(cx, ui, a, i == 0, Rect::from_min_size(at, vec2(w.min(room), h)), within);
        at.x += w + gap;
    }
    let under = at.y + h;
    // The version's row, measured first: it keeps its width, and the cabinet
    // takes what is left beside it, or stands under it, or goes.
    let row_w = (room + grid::SIDE_NAME_PAD * s).min(280.0 * s);
    let (row_h, need) = {
        let pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        if page.version.is_some() {
            let note = pen.width(&page.version_note, dim);
            (Style::Side.height() * s, row_w - grid::SIDE_NAME_PAD * s + 12.0 * s + note)
        } else {
            let name = pen.width(&page.version_note, look(17.0, Face::Semi, pal().text));
            (30.0 * s, pen.width("Version", dim) + 18.0 * s + name)
        }
    };
    // Who plays, under the version: as wide as its row and note together, and
    // the value's short form where the whole one does not fit.
    let players_w = (room + grid::SIDE_NAME_PAD * s).min(PLAYERS_W * s);
    let players_h = Style::Side.height() * s;
    let mut players = page.players.clone();
    if let Control::Link { value, .. } = &mut players.control {
        let pen = Pen::new(ui, s, cx.log);
        let label = pen.width(&players.name, look(grid::TEXT, Face::Semi, pal().text));
        if label + pen.width(value, look(grid::TEXT, Face::Regular, pal().text_dim)) + PLAYERS_PAD * s > players_w {
            value.clone_from(&page.players_short);
        }
    }
    let need = need.max(players_w - grid::SIDE_NAME_PAD * s);
    // The cabinet at the right, on the picture's foot line; the poster where
    // there is no drawing, and beside it in a wide window.
    let floor = hero.bottom() - 30.0 * s;
    let beside_row = (floor - under - 4.0 * s).min(right - x - need - 16.0 * s);
    let below_row = floor - (under + 12.0 * s + row_h + players_h) - 4.0 * s;
    let side = beside_row.max(below_row).min(CABINET * s);
    let mut free = right;
    if side >= 90.0 * s {
        let wide = ctx.content_rect().width() / s >= WIDE;
        if let Some(drawing) = &page.hero.drawing {
            let r = Rect::from_min_size(pos2(right - side + dx, floor - side), vec2(side, side));
            let done = ((since - DRAW_AFTER) / DRAW_IN).clamp(0.0, 1.0) as f32;
            drawing.paint(ui.painter(), r, done, &pal().cabinet(), pal().cab_line);
            let mut pen = Pen::new(ui, s, cx.log);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            let base = hero.bottom() - 10.0 * s;
            // (The kind's name may be wider than a small drawing.)
            let wide_enough = side.max(130.0 * s);
            pen.text(&page.cabinet, dim, At::Centre, r.center().x, base, Some(wide_enough), Role::Other, within);
            free = r.left() - 12.0 * s;
        }
        let w = side * 2.0 / 3.0;
        // (Beside the drawing only where it clears the version's row.)
        let fits = page.hero.drawing.is_none() || (wide && free - w - x >= need + 16.0 * s);
        if let Some(poster) = page.poster.filter(|_| fits) {
            let centre = pos2(free - w / 2.0 + dx, floor - side / 2.0);
            channel::turned(ui.painter(), centre, side, s, poster, words);
            free = centre.x - w / 2.0 - 16.0 * s - dx;
        }
    }
    ui.set_opacity(opacity(words));
    // The version and where the player stands are read: on paper.
    let _sheet = crate::look::sheet();
    let beside = (free - x).max(240.0 * s);
    let mut y = under + 12.0 * s;
    // Printed, the facts stand in a spec box, drawn behind them once their
    // end is known.
    let spec = printed().then(|| ui.painter().add(egui::Shape::Noop));
    let mut said_to = 0.0;
    // The version: a stepper where there are several, else said.
    if let Some(row) = &page.version {
        // The side panel's row: a page row's value column is wider than
        // the room here, and ran into the label.
        let r = Rect::from_min_size(pos2(x - grid::SIDE_NAME_PAD * s, y), vec2(row_w, row_h));
        rows::row(cx, ui, row, Style::Side, r);
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        let base = pen.centre_baseline(r.center().y, grid::TEXT);
        said_to = pen.text(&page.version_note, dim, At::Left, r.right() + 12.0 * s, base, None, Role::Other, within).1;
        y = r.bottom() + 10.0 * s;
    } else {
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        let base = y + 22.0 * s;
        let (_, end) = pen.text("Version", dim, At::Left, x, base, None, Role::Other, within);
        let l = look(17.0, Face::Semi, pal().text);
        let at = end + 18.0 * s;
        let room = Some((x + beside - at).max(0.0));
        let (_, end) = pen.text(&page.version_note, l, At::Left, at, base, room, Role::Value, within);
        // (Said where it fits: the version's name comes first.)
        if end + 18.0 * s + pen.width("the only one", dim) <= x + beside {
            pen.text("the only one", dim, At::Left, end + 18.0 * s, base, None, Role::Other, within);
        }
        y += 38.0 * s;
    }
    rows::row(
        cx,
        ui,
        &players,
        Style::Side,
        Rect::from_min_size(pos2(x - grid::SIDE_NAME_PAD * s, y), vec2(players_w, players_h)),
    );
    y += players_h + 10.0 * s;
    let mut pen = Pen::new(ui, s, cx.log);
    let said = [page.state.as_str(), page.reason.as_str()];
    let lines = said.iter().filter(|l| !l.is_empty()).map(|l| (*l, false));
    // Where the player stands comes first, whatever else there is to say.
    let played = page.played.iter().enumerate().map(|(i, l)| (l.as_str(), i == 0));
    let first = played.clone().take(1);
    for (line, head) in first.chain(lines).chain(played.skip(1)) {
        let (size, face, ink) =
            if head { (18.0, Face::Semi, pal().text) } else { (grid::TEXT, Face::Regular, pal().text_2) };
        if y + 22.0 * s > hero.bottom() + 6.0 * s {
            break;
        }
        pen.text(line, look(size, face, ink), At::Left, x, y + 16.0 * s, Some(beside), Role::Other, within);
        y += 23.0 * s;
    }
    if let Some(spec) = spec {
        let box_ = Rect::from_min_max(
            pos2(x - 12.0 * s, under + 8.0 * s),
            pos2(
                // (Round the "1 of 6" too.)
                (x + beside.min(row_w + 40.0 * s))
                    .max(said_to + 14.0 * s)
                    .max(x - grid::SIDE_NAME_PAD * s + players_w + 8.0 * s),
                (y + 8.0 * s).min(hero.bottom() + 6.0 * s),
            ),
        );
        let edge = egui::Stroke::new(1.5 * s, pal().panel_edge);
        let mut parts = vec![egui::Shape::Rect(egui::epaint::RectShape::new(
            box_,
            0.0,
            pal().panel,
            edge,
            egui::StrokeKind::Inside,
        ))];
        parts.push(egui::Shape::rect_filled(box_.with_max_y(box_.top() + 4.0 * s), 0.0, pal().panel_edge));
        ui.painter().set(spec, egui::Shape::Vec(parts));
    }
}

fn action_width(cx: &mut Cx, ui: &mut Ui, a: &GameAction) -> f32 {
    let pen = Pen::new(ui, cx.s, cx.log);
    pen.width(&a.label, look(17.0, Face::Title, pal().text)) + 36.0 * cx.s
}

fn action(cx: &mut Cx, ui: &mut Ui, a: &GameAction, first: bool, r: Rect, within: Rect) {
    let s = cx.s;
    let resp = ui.interact(r, action_id(&a.id), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    // The main button is a lit plate; in print, where a filled one is the
    // focus, it is only that while it has it, and a whole keyline till then.
    let printed = crate::look::printed();
    let lit = first && !a.off && (!printed || hit.focused);
    let fill = if lit { pal().plate_lit } else { pen::white(if resp.hovered() { 26 } else { 14 }) };
    pen.fill(r, grid::RADIUS, pen::veil(150));
    pen.fill(r, grid::RADIUS, fill);
    match printed && first && !a.off {
        true => pen.outline(r, grid::RADIUS, 1.5, pal().text),
        false => pen.outline(r, grid::RADIUS, 1.0, pen::white(36)),
    };
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
    }
    let _lit = crate::look::lit(hit.focused);
    // (What is on a lit plate is that plate's text.)
    let ink = if a.off {
        pal().text_off
    } else if lit {
        pal().on_plate
    } else {
        pal().text
    };
    let base = pen.centre_baseline(r.center().y, 17.0);
    let l = look(17.0, Face::Title, ink);
    pen.text(&a.label, l, At::Centre, r.center().x, base, Some(r.width() - 16.0 * s), Role::Value, within);
    if !a.off && (hit.accepted || hit.clicked.is_some()) {
        cx.out.push(Event::Activate(a.id.clone()));
    }
}

fn shelf(cx: &mut Cx, ui: &mut Ui, page: &GameView, (left, right): (f32, f32), top: f32, foot: f32) {
    let s = cx.s;
    let band = Rect::from_min_max(pos2(left, top), pos2(right, top + 40.0 * s));
    let caps = match cx.st.source {
        Source::Pad => [Cap::Key("LB"), Cap::Key("RB")],
        Source::Keys => [Cap::Key("Q"), Cap::Key("E")],
    };
    let (_, chosen) = bar::tabs_with(cx, ui, "game-shelf", &page.tabs, page.tab, left, band, true, caps);
    if let Some(i) = chosen {
        cx.out.push(Event::SubTab(i));
    }
    let area = Rect::from_min_max(pos2(left, band.bottom() + 6.0 * s), pos2(right, foot - 6.0 * s));
    if area.height() < 40.0 * s {
        return;
    }
    let shelf = &page.shelf;
    let cards: Vec<&Slot> = shelf
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Slot(slot) => Some(slot),
            _ => None,
        })
        .collect();
    if shelf.tall {
        row_of_covers(cx, ui, shelf, &cards, area, band);
        return;
    }
    if !cards.is_empty() {
        row_of_saves(cx, ui, &cards, page.poster, area, band);
        return;
    }
    let mut pen = Pen::new(ui, s, cx.log);
    let mut y = area.top() + 4.0 * s;
    if !shelf.heading.is_empty() {
        let l = look(20.0, Face::Semi, pal().text);
        pen.text(&shelf.heading, l, At::Left, left, y + 20.0 * s, None, Role::Other, area);
        y += 30.0 * s;
    }
    // About: the time at the left, what is known beside it.
    let mut x = left;
    if let Some((figure, last)) = &shelf.figure {
        let l = look(40.0, Face::Title, pal().text);
        let (_, end) = pen.text(figure, l, At::Left, left, y + 38.0 * s, Some(280.0 * s), Role::Value, area);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text("played", dim, At::Left, left, y + 62.0 * s, None, Role::Other, area);
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        let (_, end2) = pen.text(last, l, At::Left, left, y + 92.0 * s, Some(280.0 * s), Role::Other, area);
        x = end.max(end2).max(left + 180.0 * s) + 36.0 * s;
    }
    // Running text, in two columns where there is room.
    if !shelf.lines.is_empty() {
        let two = shelf.figure.is_some() && area.width() / s >= 1000.0;
        let width = if two { (right - x - 32.0 * s) / 2.0 } else { (right - x).min(640.0 * s) };
        let body = look(17.0, Face::Regular, pal().text_2);
        let (mut cx_, mut yy) = (x, y);
        for (i, line) in shelf.lines.iter().enumerate() {
            if two && i == shelf.lines.len().div_ceil(2) {
                (cx_, yy) = (x + width + 32.0 * s, y);
            }
            let job = pen.job(line, body);
            if yy + pen.wrapped(job, width, 8).size().y > area.bottom() {
                break;
            }
            yy = detail::paragraph(&mut pen, line, body, pos2(cx_, yy), width, 8, area, Role::Other);
            yy += 6.0 * s;
        }
    }
    // Controls: what each input does, in two columns; the rest beside.
    let mut beside = left;
    let narrow = ui.ctx().content_rect().width() / s < grid::NARROW;
    let drawn = shelf.drawn && !narrow && area.height() >= PAD_H * s && cx.st.figure.is_some();
    if drawn {
        // The pad with a line from each part to what it does.
        let wide = (area.height() * 1.5 + 2.0 * PAD_LABELS * s).min(right - left - PAD_BESIDE * s);
        let r = Rect::from_min_size(pos2(left, area.top()), vec2(wide, area.height().min(PAD_MOST * s)));
        if let Some(draw) = &cx.st.figure {
            draw(ui.painter(), r, s);
        }
        beside = r.right() + 32.0 * s;
        let mut pen = Pen::new(ui, s, cx.log);
        if !shelf.lead.is_empty() {
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            let at = pos2(beside, y);
            y = detail::paragraph(&mut pen, &shelf.lead, dim, at, right - beside, 2, area, Role::Other) + 10.0 * s;
        }
    } else if !shelf.binds.is_empty() {
        let mut pen = Pen::new(ui, s, cx.log);
        let each = shelf.binds.len().div_ceil(2);
        let line = ((area.bottom() - y) / each.max(1) as f32).min(28.0 * s);
        for (i, (input, does)) in shelf.binds.iter().enumerate() {
            let at = pos2(left + (i / each) as f32 * 300.0 * s, y + (i % each) as f32 * line);
            let l = look(16.0, Face::Semi, pal().text);
            let base = at.y + 18.0 * s;
            let (_, end) = pen.text(does, l, At::Left, at.x, base, Some(150.0 * s), Role::Value, area);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            pen.text(input, dim, At::Left, end + 8.0 * s, base, Some(at.x + 290.0 * s - end), Role::Other, area);
        }
        beside = left + 620.0 * s;
        if !shelf.lead.is_empty() {
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            let at = pos2(beside, y);
            y = detail::paragraph(&mut pen, &shelf.lead, dim, at, right - beside, 2, area, Role::Other) + 10.0 * s;
        }
    } else if !shelf.lead.is_empty() {
        let body = look(18.0, Face::Regular, pal().text_2);
        let width = (right - left).min(640.0 * s);
        y = detail::paragraph(&mut pen, &shelf.lead, body, pos2(left, y), width, 4, area, Role::Other) + 8.0 * s;
    }
    // Rows: beside the controls, else in two columns.
    let rows_ = shelf.entries.iter().filter_map(|e| match e {
        Entry::Row(row) => Some(row),
        _ => None,
    });
    let h = Style::Page.height() * s;
    for (i, row) in rows_.enumerate() {
        let r = if shelf.binds.is_empty() {
            let w = ((right - left - 24.0 * s) / 2.0).min(ROW_W * s);
            let min =
                pos2(left - grid::NAME_PAD * s + (i % 2) as f32 * (w + 24.0 * s), y + (i / 2) as f32 * (h + 4.0 * s));
            Rect::from_min_size(min, vec2(w, h))
        } else {
            Rect::from_min_size(pos2(beside - grid::NAME_PAD * s, y), vec2((right - beside).min(380.0 * s), h))
        };
        rows::row(cx, ui, row, Style::Page, r);
    }
}

/// The saves as pictures, one row, scrolled so that the lit one is near the
/// middle.
fn row_of_saves(cx: &mut Cx, ui: &mut Ui, cards: &[&Slot], poster: Option<TextureId>, area: Rect, tabs: Rect) {
    let s = cx.s;
    let h = area.height().min(CARD_H * s);
    let (w, gap) = (h * 4.0 / 3.0, CARD_GAP * s);
    let total = cards.len() as f32 * (w + gap) - gap;
    let lit = cards.iter().position(|c| cx.st.focus.focused() == Some(parts::slot_id(&c.id)));
    if let Some(i) = lit {
        cx.st.game_card = i;
    }
    let at = cx.st.game_card.min(cards.len() - 1);
    let centre = at as f32 * (w + gap) + w / 2.0;
    let off = (centre - area.width() / 2.0).clamp(0.0, (total - area.width()).max(0.0));
    let ctx = ui.ctx().clone();
    cx.st.game_row.travel(off, Pace::Move, cx.time, motion::reduced(&ctx));
    let off = cx.st.game_row.drive(&ctx);
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        let count = match cards.len() {
            1 => "1 save".to_string(),
            n => format!("{} of {n} saves", at + 1),
        };
        let base = pen.centre_baseline(tabs.center().y, grid::TEXT);
        pen.text(&count, dim, At::Right, tabs.right(), base, None, Role::Other, tabs);
    }
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area.expand(5.0 * s));
        for (i, card) in cards.iter().enumerate() {
            let min = pos2(area.left() + i as f32 * (w + gap) - off, area.top());
            let r = Rect::from_min_size(min, vec2(w, h));
            save(cx, ui, card, poster, r);
        }
        if area.left() + total - off > area.right() + 1.0 {
            // More follow: the edge fades.
            let fade = Rect::from_min_max(
                pos2(area.right() - 48.0 * s, area.top()),
                pos2(area.right() + 5.0 * s, area.top() + h),
            );
            let pen = Pen::new(ui, s, cx.log);
            pen.fade_right(fade);
        }
    });
}

fn save(cx: &mut Cx, ui: &mut Ui, card: &Slot, poster: Option<TextureId>, r: Rect) {
    let _sheet = crate::look::sheet();
    let s = cx.s;
    let resp = ui.interact(r, parts::slot_id(&card.id), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let picture = card.picture.and_then(|p| cx.st.pictures.get(&p).map(|p| p.0));
    let [line, broken] = card.saved.clone().unwrap_or_default();
    let mut pen = Pen::new(ui, s, cx.log);
    pen.fill(r, grid::RADIUS, pal().card);
    if broken.is_empty() {
        if let Some(t) = picture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            pen.p.image(t, r, uv, pen::shaded(if hit.focused { 255 } else { 184 }, 1.0));
        } else if let Some(t) = poster {
            // No picture was kept: the middle of the game's poster, dimmed.
            let uv = Rect::from_min_max(pos2(0.0, 0.25), pos2(1.0, 0.75));
            pen.p.image(t, r, uv, pen::shaded(if hit.focused { 150 } else { 110 }, 1.0));
        }
        let band = Rect::from_min_max(pos2(r.left(), r.bottom() - 44.0 * s), r.max);
        // (Printed, a solid strip of paper under the picture.)
        let strip = if printed() { pal().panel } else { pen::veil(190) };
        pen.fill(band, 0.0, strip);
        let l = look(grid::TEXT, Face::Semi, pal().text);
        let room = Some(r.width() - 16.0 * s);
        pen.text(&card.name, l, At::Left, r.left() + 8.0 * s, band.top() + 19.0 * s, room, Role::Name, r);
        let dim = look(grid::TEXT, Face::Regular, pal().text_2);
        pen.text(&line, dim, At::Left, r.left() + 8.0 * s, band.top() + 37.0 * s, room, Role::Other, r);
    } else {
        let x = r.left() + 10.0 * s;
        let width = r.width() - 20.0 * s;
        let l = look(grid::TEXT, Face::Semi, pal().text);
        pen.text("Can't be loaded", l, At::Left, x, r.top() + 24.0 * s, Some(width), Role::Name, r);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(&line, dim, At::Left, x, r.top() + 46.0 * s, Some(width), Role::Other, r);
        detail::paragraph(&mut pen, &broken, dim, pos2(x, r.top() + 56.0 * s), width, 4, r, Role::Other);
    }
    if hit.focused {
        pen.focus(r, grid::RADIUS, !crate::look::printed());
    }
    if broken.is_empty() && (hit.accepted || hit.clicked.is_some()) {
        cx.out.push(Event::Slot(card.id.clone()));
    }
}

/// The covers, one row: each picture with its words beside it, then the tile
/// for more. Scrolled as the saves are, and by the wheel.
fn row_of_covers(cx: &mut Cx, ui: &mut Ui, shelf: &Shelf, cards: &[&Slot], area: Rect, tabs: Rect) {
    let s = cx.s;
    let h = area.height().min(COVER_H * s);
    let w = h * 2.0 / 3.0;
    let pitch = w + (WORDS_GAP + WORDS + COVER_GAP) * s;
    let pictures = cards.iter().filter(|c| c.saved.is_some()).count();
    // Every card has its words but the last, the tile.
    let total = cards.len().saturating_sub(1) as f32 * pitch + w;
    let lit = cards.iter().position(|c| cx.st.focus.focused() == Some(parts::slot_id(&c.id)));
    if let Some(i) = lit {
        // (The focus moving takes the row with it; the wheel moves it on.)
        if i != cx.st.game_card {
            cx.st.game_card = i;
            cx.st.game_wheel = 0.0;
        }
    }
    let at = cx.st.game_card.min(cards.len().saturating_sub(1));
    let centre = at as f32 * pitch + w / 2.0;
    let far = (total - area.width()).max(0.0);
    let resting = (centre - area.width() / 2.0).clamp(0.0, far);
    let ctx = ui.ctx().clone();
    let over = ctx.pointer_hover_pos().is_some_and(|p| area.contains(p));
    if over && cx.takes(false) {
        let turned = ctx.input(|i| i.smooth_scroll_delta);
        cx.st.game_wheel = (resting + cx.st.game_wheel - turned.x - turned.y).clamp(0.0, far) - resting;
    }
    let off = (resting + cx.st.game_wheel).clamp(0.0, far);
    cx.st.game_row.travel(off, Pace::Move, cx.time, motion::reduced(&ctx));
    let off = cx.st.game_row.drive(&ctx);
    // (The cards in view and a view's worth each side: what wants pictures.)
    let seen = (area.width() / pitch).ceil() as usize;
    let first = (off / pitch) as usize;
    cx.st.shelf_near = (first.saturating_sub(seen), (first + 2 * seen + 1).min(cards.len()));
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        let base = pen.centre_baseline(tabs.center().y, grid::TEXT);
        let count = match pictures {
            1 => "1 cover".to_string(),
            n if total > area.width() && at < n => format!("{} of {n} covers", at + 1),
            n => format!("{n} covers"),
        };
        let said = if !shelf.note.is_empty() {
            shelf.note.as_str()
        } else if shelf.lead.is_empty() {
            count.as_str()
        } else {
            ""
        };
        // (Clear of the tabs.)
        let room = Some(tabs.width() - 420.0 * s);
        pen.text(said, dim, At::Right, tabs.right(), base, room, Role::Other, tabs);
    }
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        // (Room for the printed mark round the lit one.)
        ui.set_clip_rect(area.expand2(vec2(20.0 * s, 9.0 * s)));
        for (i, card) in cards.iter().enumerate() {
            let min = pos2(area.left() + i as f32 * pitch - off, area.top());
            let r = Rect::from_min_size(min, vec2(w, h));
            cover_card(cx, ui, card, r, area);
        }
        if area.left() + total - off > area.right() + 1.0 {
            let fade = Rect::from_min_max(
                pos2(area.right() - 48.0 * s, area.top()),
                pos2(area.right() + 20.0 * s, area.top() + h),
            );
            let pen = Pen::new(ui, s, cx.log);
            pen.fade_right(fade);
        }
        // What there is to say of an empty row, after the tile.
        if !shelf.lead.is_empty() {
            let x = area.left() + total + 28.0 * s;
            let width = (area.right() - x).min(440.0 * s);
            if width > 120.0 * s {
                let dim = look(grid::TEXT, Face::Regular, pal().text_2);
                let mut pen = Pen::new(ui, s, cx.log);
                let at = pos2(x, area.top() + h * 0.3);
                detail::paragraph(&mut pen, &shelf.lead, dim, at, width, 5, area, Role::Other);
            }
        }
    });
}

/// One cover: `r` is its picture's place.
fn cover_card(cx: &mut Cx, ui: &mut Ui, card: &Slot, r: Rect, area: Rect) {
    let s = cx.s;
    let resp = ui.interact(r, parts::slot_id(&card.id), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let whole = card.saved.as_ref().is_none_or(|l| l[1].is_empty());
    if whole && (hit.accepted || hit.clicked.is_some()) {
        cx.out.push(Event::Slot(card.id.clone()));
    }
    // (Far off the side: nothing to draw.)
    if r.right() + (WORDS_GAP + WORDS) * s < area.left() - 8.0 * s || r.left() > area.right() + 8.0 * s {
        return;
    }
    let picture = card.picture.and_then(|p| cx.st.pictures.get(&p).map(|p| p.0));
    let mut pen = Pen::new(ui, s, cx.log);
    // (Words on the picture's place: a line each, centred.)
    let placed = |pen: &mut Pen, words: &[&str]| {
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        let top = r.center().y - (words.len() as f32 - 1.0) * 9.0 * s;
        for (i, line) in words.iter().enumerate() {
            let base = pen.centre_baseline(top + i as f32 * 18.0 * s, grid::TEXT);
            pen.text(line, dim, At::Centre, r.center().x, base, Some(r.width() - 6.0 * s), Role::Other, r);
        }
    };
    let Some([line, broken]) = &card.saved else {
        pen.fill(r, grid::RADIUS, pen::veil(120));
        let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        let stroke = egui::Stroke::new(1.0 * s, pal().text_dim);
        ui.painter().extend(egui::Shape::dashed_line(&corners, stroke, 4.0 * s, 3.0 * s));
        let mut pen = Pen::new(ui, s, cx.log);
        match card.name.split_once(", ") {
            Some((a, b)) => placed(&mut pen, &[&format!("{a},"), b]),
            None => placed(&mut pen, &[&card.name]),
        }
        if hit.focused {
            pen.focus(r, grid::RADIUS, !printed());
        }
        return;
    };
    pen.fill(r, grid::RADIUS, pal().card);
    if !broken.is_empty() {
        placed(&mut pen, &broken.split('\n').collect::<Vec<_>>());
    } else if let Some(t) = picture {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        pen.p.image(t, r, uv, egui::Color32::WHITE);
    } else {
        placed(&mut pen, &["Reading"]);
    }
    pen.outline(r, grid::RADIUS, 1.0, pen::white(48));
    if hit.focused {
        pen.focus(r, grid::RADIUS, !printed());
    }
    let x = r.right() + WORDS_GAP * s;
    let within = Rect::from_min_max(pos2(x, r.top()), pos2(x + WORDS * s, r.bottom() + 4.0 * s));
    let name = look(grid::TEXT, Face::Semi, pal().text);
    let base = r.bottom() - 50.0 * s;
    pen.text(&card.name, name, At::Left, x, base, Some(WORDS * s), Role::Name, within);
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    detail::paragraph(&mut pen, line, dim, pos2(x, base + 4.0 * s), WORDS * s, 2, within, Role::Other);
}
