//! L6, the game's page (docs/ui-kit.md): the picture at the left, growing
//! from where the player came from; the game's name, what to do with it and
//! its version beside it; below, a shelf with tabs.

use super::bar::{self, Cap};
use super::front;
use super::grid::{self, Style};
use super::log::Role;
use super::motion::{self, Pace};
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Entry, GameAction, GameView};
use super::state::Hit;
use super::{detail, hints, parts, rows, Cx, Event, Source};
use crate::look::pal;
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Ui, UiBuilder};

/// The picture's height, design points; less in a narrow window.
const HERO_H: f32 = 372.0;
const HERO_H_NARROW: f32 = 300.0;
const TOP: f32 = 40.0;
/// Between the picture and the column beside it.
const BESIDE: f32 = 36.0;
/// A save's card on the shelf.
const CARD_W: f32 = 360.0;
/// A fact's height, and the least a column of them takes.
const FACT_H: f32 = 46.0;
const FACT_W: f32 = 180.0;
const CARD_GAP: f32 = 12.0;
/// A row of the shelf is no wider than this.
const ROW_W: f32 = 560.0;

/// The egui id of an action's button.
pub fn action_id(id: &str) -> Id {
    Id::unique(("kit-action", id))
}

/// Where the picture stands once the page is up.
pub fn hero(screen: Rect, s: f32) -> Rect {
    let (left, _) = grid::frame(screen, s);
    let h = if screen.width() / s < grid::NARROW { HERO_H_NARROW } else { HERO_H } * s;
    Rect::from_min_size(pos2(left, screen.top() + TOP * s), vec2(h * 4.0 / 3.0, h))
}

fn between(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min + (b.min - a.min) * t, a.max + (b.max - a.max) * t)
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, page: &GameView, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    let ctx = ui.ctx().clone();
    let (now, reduced) = (cx.time, motion::reduced(&ctx));
    // (Under another layer it is simply there.)
    if page.covered {
        cx.st.game_grow.jump(1.0);
    } else {
        cx.st.game_grow.travel(1.0, Pace::Scene, now, reduced);
    }
    let grown = cx.st.game_grow.drive(&ctx);
    ui.painter().rect_filled(screen, 0.0, pal().ground);
    let (left, right) = grid::frame(screen, s);
    let foot = screen.bottom() - grid::HINT_H * s;
    // The cover, blurred and faint, behind the lot.
    if let Some(blur) = page.hero.row.iter().find(|r| r.0 == 0).and_then(|r| r.1.blur) {
        let k = (screen.width() / 2.0).max(screen.height() / 3.0);
        let crop = vec2(screen.width() / (2.0 * k), screen.height() / (3.0 * k));
        let uv = Rect::from_center_size(pos2(0.5, 0.5), crop);
        ui.painter().image(blur, screen, uv, pen::shaded(46, grown));
    }
    let at = hero(screen, s);
    // (The words come in once the picture is most of the way, so that it
    // never passes over them.)
    let words = ((grown - 0.5) * 2.0).clamp(0.0, 1.0);
    ui.scope(|ui| {
        ui.set_opacity(words);
        column(cx, ui, page, at, right);
    });
    let column_end = cx.st.game_column_end;
    let r = between(page.from.unwrap_or(at), at, grown);
    front::picture(cx, ui, &page.hero, r);
    let edge = egui::Stroke::new(1.5 * s, pal().accent.gamma_multiply(0.35 * grown));
    ui.painter().rect_stroke(r, 0.0, edge, egui::StrokeKind::Outside);
    ui.scope(|ui| {
        ui.set_opacity(words);
        shelf(cx, ui, page, (left, right), at.bottom().max(column_end) + 18.0 * s, foot);
    });
    if page.covered {
        ui.painter().rect_filled(screen, 0.0, pen::veil(110));
    } else {
        let r = Rect::from_min_max(pos2(screen.left(), foot), screen.max);
        bar::hint_bar(cx, ui, r, (left, right), hint.hints, &hint.note);
    }
}

/// The name, what to do, and the version.
fn column(cx: &mut Cx, ui: &mut Ui, page: &GameView, hero: Rect, right: f32) {
    let s = cx.s;
    let x = hero.right() + BESIDE * s;
    let room = right - x;
    let within = Rect::from_min_max(pos2(x, hero.top()), pos2(right, hero.top() + 500.0 * s));
    let top = hero.top();
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(&page.kicker, dim, At::Left, x, top + 14.0 * s, Some(room), Role::Other, within);
        // A title too long for the line is set smaller before it is cut.
        let mut title = look(44.0, Face::Title, pal().text);
        if pen.width(&page.title, title) > room {
            title = look(30.0, Face::Title, pal().text);
        }
        pen.text(&page.title, title, At::Left, x, top + 62.0 * s, Some(room), Role::Other, within);
        let state = look(18.0, Face::Regular, pal().text_2);
        pen.text(&page.state, state, At::Left, x, top + 92.0 * s, Some(room), Role::Other, within);
    }
    // The actions, wrapping.
    let (h, gap) = (grid::BUTTON_H * s, 10.0 * s);
    let mut at = pos2(x, top + 112.0 * s);
    for (i, a) in page.actions.iter().enumerate() {
        let w = action_width(cx, ui, a);
        if at.x > x && at.x + w > right {
            at = pos2(x, at.y + h + gap);
        }
        action(cx, ui, a, i == 0, Rect::from_min_size(at, vec2(w.min(room), h)), within);
        at.x += w + gap;
    }
    let mut y = at.y + h + 14.0 * s;
    if !page.reason.is_empty() {
        let mut pen = Pen::new(ui, s, cx.log);
        let l = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(&page.reason, l, At::Left, x, y + 6.0 * s, Some(room), Role::Other, within);
        y += 22.0 * s;
    }
    // The version: a stepper where there are several, else said.
    if let Some(row) = &page.version {
        let r = Rect::from_min_size(pos2(x, y), vec2(room.min(ROW_W * s), Style::Page.height() * s));
        rows::row(cx, ui, row, Style::Page, r);
        y = r.bottom();
    }
    if !page.note.is_empty() {
        let mut pen = Pen::new(ui, s, cx.log);
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        y = detail::paragraph(&mut pen, &page.note, dim, pos2(x, y + 6.0 * s), room, 2, within, Role::Other);
    }
    cx.st.game_column_end = y;
}

fn action_width(cx: &mut Cx, ui: &mut Ui, a: &GameAction) -> f32 {
    let pen = Pen::new(ui, cx.s, cx.log);
    let label = pen.width(&a.label, look(17.0, Face::Semi, pal().text));
    let note = if a.note.is_empty() {
        0.0
    } else {
        pen.width(&a.note, look(grid::TEXT, Face::Regular, pal().text_dim)) + 8.0 * cx.s
    };
    label + note + 40.0 * cx.s
}

fn action(cx: &mut Cx, ui: &mut Ui, a: &GameAction, first: bool, r: Rect, within: Rect) {
    let s = cx.s;
    let resp = ui.interact(r, action_id(&a.id), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    let fill = if first && !a.off { pal().plate_lit } else { pen::white(if resp.hovered() { 26 } else { 15 }) };
    pen.fill(r, grid::RADIUS, fill);
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
    }
    // The main button is a lit plate: what is on it is that plate's text.
    let lit = first && !a.off;
    let ink = if a.off {
        pal().text_off
    } else if lit {
        pal().on_plate
    } else {
        pal().text
    };
    let base = pen.centre_baseline(r.center().y, 17.0);
    let room = r.width() - 32.0 * s;
    let l = look(17.0, Face::Semi, ink);
    let (_, end) = pen.text(&a.label, l, At::Left, r.left() + 20.0 * s, base, Some(room), Role::Value, within);
    if !a.note.is_empty() {
        let l = look(grid::TEXT, Face::Regular, if lit { pal().on_plate } else { pal().text_dim });
        pen.text(&a.note, l, At::Left, end + 8.0 * s, base, Some(r.right() - end - 16.0 * s), Role::Other, within);
    }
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
    ui.painter().hline(band.x_range(), band.bottom(), egui::Stroke::new(1.0, pen::line()));
    let area = Rect::from_min_max(pos2(left - 6.0 * s, band.bottom() + 8.0 * s), pos2(right + 6.0 * s, foot - 4.0 * s));
    if area.height() < 24.0 * s {
        return;
    }
    let shelf = &page.shelf;
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        cx.st.focus.scroll_area("kit-game").on(pal().ground).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            cx.st.focus.origin = Some(ui.cursor().min);
            let width = right - left;
            parts::take(ui, 4.0 * s);
            if !shelf.lead.is_empty() {
                text(cx, ui, &shelf.lead, pal().text_dim, width);
                parts::take(ui, 8.0 * s);
            }
            if shelf.entries.iter().any(|e| matches!(e, Entry::Slot(_))) {
                cards(cx, ui, &shelf.entries, width);
            }
            facts(cx, ui, &shelf.facts, width);
            for line in &shelf.lines {
                text(cx, ui, line, pal().text_2, width);
                parts::take(ui, 6.0 * s);
            }
            for (i, entry) in shelf.entries.iter().filter(|e| !matches!(e, Entry::Slot(_))).enumerate() {
                // (Between rows only: a gap after the last would scroll.)
                if i > 0 {
                    parts::take(ui, grid::ROW_GAP * s);
                }
                let r = parts::take(ui, Style::Page.height() * s);
                if let Entry::Row(row) = entry {
                    let r = Rect::from_min_size(pos2(left, r.top()), vec2(width.min(ROW_W * s), r.height()));
                    rows::row(cx, ui, row, Style::Page, r);
                }
            }
        });
    });
}

/// A paragraph in the flow, on the shelf's left edge.
fn text(cx: &mut Cx, ui: &mut Ui, text: &str, colour: Color32, width: f32) {
    let s = cx.s;
    let at = ui.cursor().min + vec2(6.0 * s, 0.0);
    let within = Rect::from_min_size(at, vec2(width, 600.0 * s));
    let mut pen = Pen::new(ui, s, cx.log);
    let l = look(grid::TEXT, Face::Regular, colour);
    let end = detail::paragraph(&mut pen, text, l, at, width.min(820.0 * s), 6, within, Role::Other);
    parts::take(ui, end - at.y);
}

/// The saves, side by side.
fn cards(cx: &mut Cx, ui: &mut Ui, entries: &[Entry], width: f32) {
    let s = cx.s;
    let slots = entries.iter().filter(|e| matches!(e, Entry::Slot(_)));
    let n = slots.clone().count();
    let across = ((width + CARD_GAP * s) / ((CARD_W + CARD_GAP) * s)).floor().max(1.0) as usize;
    // A grid: every card is reached with the pad, and the shelf scrolls.
    let h = 88.0 * s;
    let lines = n.div_ceil(across);
    let area = parts::take(ui, lines as f32 * h + lines.saturating_sub(1) as f32 * CARD_GAP * s);
    let w = (CARD_W * s).min(width);
    for (i, entry) in slots.enumerate() {
        let (col, line) = (i % across, i / across);
        let min = area.min + vec2(6.0 * s + col as f32 * (w + CARD_GAP * s), line as f32 * (h + CARD_GAP * s));
        let r = Rect::from_min_size(min, vec2(w, h));
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| parts::entry(cx, ui, entry, Style::Side));
    }
    parts::take(ui, 8.0 * s);
}

/// Facts in columns: what it is, over what it says.
fn facts(cx: &mut Cx, ui: &mut Ui, facts: &[(String, String)], width: f32) {
    if facts.is_empty() {
        return;
    }
    let s = cx.s;
    let columns = ((width / s / FACT_W) as usize).clamp(3, 6);
    let each = (width / columns as f32).min(300.0 * s);
    let lines = facts.len().div_ceil(columns);
    let area = parts::take(ui, lines as f32 * FACT_H * s);
    let mut pen = Pen::new(ui, s, cx.log);
    for (i, (what, says)) in facts.iter().enumerate() {
        let min = area.min + vec2(6.0 * s + (i % columns) as f32 * each, (i / columns) as f32 * FACT_H * s);
        let r = Rect::from_min_size(min, vec2(each - 16.0 * s, FACT_H * s));
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(what, dim, At::Left, r.left(), r.top() + 14.0 * s, Some(r.width()), Role::Other, r);
        let l = look(17.0, Face::Semi, pal().text);
        pen.text(says, l, At::Left, r.left(), r.top() + 35.0 * s, Some(r.width()), Role::Value, r);
    }
}
