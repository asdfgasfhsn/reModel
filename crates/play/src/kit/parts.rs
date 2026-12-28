//! The parts that sit among the rows: group heading, preset cards, device
//! card, slot card, button; and the list that lays them out.

use super::grid::{self, Style};
use super::log::{self, Role};
use super::pen::{self, look, At, Face, Pen};
use super::rows::{self, row_id};
use super::spec::{Card, Control, Device, Entry, Group, Row, Slot};
use super::state::Hit;
use super::{Cx, Event, Value};
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui};

/// The next `h` screen points of a column.
pub(super) fn take(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()).0
}

/// What to leave above a column's first heading for its baseline to fall
/// `base` under the column's top, design points.
pub(super) fn heading_drop(cx: &mut Cx, ui: &mut Ui, base: f32) -> f32 {
    let pen = Pen::new(ui, cx.s, cx.log);
    let middle = (2.0 + grid::TEXT * grid::LINE / 2.0) * cx.s;
    (base - pen.centre_baseline(middle, grid::TEXT) / cx.s).max(0.0)
}

/// A group heading: 16 semibold capitals, on the name edge.
pub(super) fn heading(cx: &mut Cx, ui: &mut Ui, title: &str, first: bool, style: Style) {
    let above = if first { 2.0 } else { 16.0 };
    let r = take(ui, (above + grid::TEXT * grid::LINE + 8.0) * cx.s);
    // Scrolled into view with the row under it.
    cx.st.focus.lead = Some(r);
    let pad = if style == Style::Side { grid::SIDE_NAME_PAD } else { grid::NAME_PAD };
    let line = Rect::from_min_max(pos2(r.left(), r.top() + above * cx.s), pos2(r.right(), r.bottom() - 8.0 * cx.s));
    let mut pen = Pen::new(ui, cx.s, cx.log);
    let x = r.left() + pad * cx.s;
    let base = pen.centre_baseline(line.center().y, grid::TEXT);
    pen.text(
        // (A printed look's headings: its titles' cut, sentence case.)
        &if crate::look::printed() { title.to_string() } else { title.to_uppercase() },
        look(grid::TEXT, if crate::look::printed() { Face::Title } else { Face::Semi }, pal().text_dim),
        At::Left,
        x,
        base,
        None,
        Role::Heading,
        r,
    );
    if cfg!(test) {
        pen.log.headings.push(x);
    }
}

/// A list of groups, one under another: headings, rows, cards.
pub(super) fn groups(cx: &mut Cx, ui: &mut Ui, groups: &[Group], style: Style) {
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    for (g, group) in groups.iter().enumerate() {
        if let Some(title) = &group.title {
            heading(cx, ui, title, g == 0, style);
        } else if g > 0 && style == Style::Page {
            // A group of its own with no name still stands apart.
            take(ui, grid::GROUP_GAP * cx.s);
        }
        for entry in &group.entries {
            self::entry(cx, ui, entry, style);
        }
    }
}

pub(super) fn entry(cx: &mut Cx, ui: &mut Ui, entry: &Entry, style: Style) {
    let gap = match style {
        Style::Side | Style::StepInfo => 0.0,
        Style::Over => 2.0,
        Style::Page => grid::ROW_GAP,
    };
    match entry {
        Entry::Row(row) => match &row.control {
            Control::Presets { cards, at } => presets(cx, ui, row, cards, *at),
            // In a step's column, only an Info row is drawn flat and takes
            // no focus.
            Control::Info { .. } if style == Style::StepInfo => {
                let r = take(ui, style.height() * cx.s);
                rows::row(cx, ui, row, style, r);
            }
            _ => {
                let (style, gap) = if style == Style::StepInfo { (Style::Page, grid::ROW_GAP) } else { (style, gap) };
                let r = take(ui, style.height() * cx.s);
                rows::row(cx, ui, row, style, r);
                take(ui, gap * cx.s);
                return;
            }
        },
        Entry::Device(d) => device(cx, ui, d),
        Entry::Slot(s) => slot(cx, ui, s),
    }
    take(ui, gap * cx.s);
}

/// The preset cards: three across, one focus stop.
fn presets(cx: &mut Cx, ui: &mut Ui, row: &Row, cards: &[Card], at: usize) {
    let s = cx.s;
    let lines = cards.len().div_ceil(grid::PRESET_COLUMNS);
    let (h, gap) = (grid::PRESET_H * s, grid::ROW_GAP * s);
    let area = take(ui, lines as f32 * h + lines.saturating_sub(1) as f32 * gap);
    let w = (area.width() - gap * (grid::PRESET_COLUMNS - 1) as f32) / grid::PRESET_COLUMNS as f32;
    let rect_of = |i: usize| {
        let (col, line) = (i % grid::PRESET_COLUMNS, i / grid::PRESET_COLUMNS);
        Rect::from_min_size(area.min + vec2(col as f32 * (w + gap), line as f32 * (h + gap)), vec2(w, h))
    };
    let id = row_id(&row.id, false);
    let resp = ui.interact(area, id, Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, true, false) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    for (i, card) in cards.iter().enumerate() {
        let r = rect_of(i);
        let chosen = i == at;
        pen.fill(r, grid::RADIUS, pen::white(if chosen { 28 } else { 15 }));
        if chosen {
            pen.outline(r, grid::RADIUS, 2.0, if hit.focused { pal().accent } else { pal().text });
        }
        // The titles start on the name edge.
        let x = r.left() + grid::NAME_PAD * s;
        let room = r.right() - 8.0 * s - x;
        pen.text(
            &card.title,
            look(17.0, Face::Semi, pal().text),
            At::Left,
            x,
            r.top() + 26.0 * s,
            Some(room),
            Role::Name,
            r,
        );
        if !card.note.is_empty() {
            let l = look(grid::TEXT, Face::Regular, pal().text_dim);
            pen.text(&card.note, l, At::Left, x, r.top() + 48.0 * s, Some(room), Role::Other, r);
        }
    }
    if hit.focused {
        pen.focus(area.expand(2.0 * s), grid::RADIUS + 2.0, false);
    }
    let mut to = at;
    if hit.steps != 0 {
        to = rows::step(at, hit.steps, cards.len(), hit.held);
    }
    if hit.accepted {
        to = rows::step(at, 1, cards.len(), false);
    }
    if let Some(p) = hit.clicked {
        to = (0..cards.len()).find(|&i| rect_of(i).contains(p)).unwrap_or(to);
    }
    if to != at {
        cx.out.push(Event::Set(row.id.clone(), Value::Index(to)));
    }
}

/// A button: 44 high, 16 semibold. Returns its width and whether it was
/// pressed. `left`: its top left corner.
#[allow(clippy::too_many_arguments)]
pub(super) fn button(
    cx: &mut Cx,
    ui: &mut Ui,
    id: Id,
    label: &str,
    left: egui::Pos2,
    over: bool,
    within: Rect,
) -> (f32, bool) {
    button_in(cx, ui, id, label, left, over, within, pal().text)
}

/// [`button`] with its label in `ink`.
#[allow(clippy::too_many_arguments)]
pub(super) fn button_in(
    cx: &mut Cx,
    ui: &mut Ui,
    id: Id,
    label: &str,
    left: egui::Pos2,
    over: bool,
    within: Rect,
    ink: egui::Color32,
) -> (f32, bool) {
    let (w, r, resp) = button_place(cx, ui, id, label, left);
    let hit = if cx.takes(over) { cx.st.hit(ui, &resp, false, over) } else { Hit::default() };
    draw_button(cx, ui, label, r, resp.hovered(), hit.focused, within, ink);
    (w, hit.accepted || hit.clicked.is_some())
}

/// [`button_in`] for the pointer alone: it takes no focus.
#[allow(clippy::too_many_arguments)]
pub(super) fn pointer_button(
    cx: &mut Cx,
    ui: &mut Ui,
    id: Id,
    label: &str,
    left: egui::Pos2,
    within: Rect,
    ink: egui::Color32,
) -> (f32, bool) {
    let (w, r, resp) = button_place(cx, ui, id, label, left);
    draw_button(cx, ui, label, r, resp.hovered(), false, within, ink);
    (w, resp.clicked())
}

fn button_place(cx: &mut Cx, ui: &mut Ui, id: Id, label: &str, left: egui::Pos2) -> (f32, Rect, egui::Response) {
    let s = cx.s;
    let l = look(grid::TEXT, Face::Semi, pal().text);
    let w = Pen::new(ui, s, cx.log).width(label, l) + 40.0 * s;
    let r = Rect::from_min_size(left, vec2(w, grid::BUTTON_H * s));
    (w, r, ui.interact(r, id, Sense::CLICK))
}

#[allow(clippy::too_many_arguments)]
fn draw_button(
    cx: &mut Cx,
    ui: &mut Ui,
    label: &str,
    r: Rect,
    hovered: bool,
    focused: bool,
    within: Rect,
    ink: egui::Color32,
) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    pen.fill(r, grid::RADIUS, pen::white(if hovered { 26 } else { 15 }));
    if focused {
        pen.focus(r, grid::RADIUS, true);
    }
    // (A printed focus is a solid block: its words are cut out of it.)
    let _lit = crate::look::lit(focused);
    let ink = if focused && crate::look::printed() { pal().text } else { ink };
    let l = look(grid::TEXT, Face::Semi, ink);
    let base = pen.centre_baseline(r.center().y, grid::TEXT);
    pen.text(label, l, At::Centre, r.center().x, base, None, Role::Value, within.union(r));
}

/// The egui id of a Device card's button.
pub fn device_button_id(device: &str, i: usize) -> Id {
    Id::unique(("kit-device", device, i))
}

/// A Device card: name, kind, use, state, and up to two buttons, which are
/// what takes focus.
fn device(cx: &mut Cx, ui: &mut Ui, d: &Device) {
    let s = cx.s;
    let info = &d.info;
    let line = grid::TEXT * grid::LINE + 1.0;
    let buttons = info.state.buttons();
    let other = match &info.state {
        super::spec::DeviceState::OtherGame(what) => Some(what.as_str()),
        _ => None,
    };
    let lines = 1.0 + (!info.used_for.is_empty()) as u8 as f32 + 1.0 + other.is_some() as u8 as f32;
    let bh = if buttons.is_empty() { 0.0 } else { 10.0 + grid::BUTTON_H };
    let h = 10.0 + 17.0 * grid::LINE + lines * line + bh + 10.0;
    let card = take(ui, h * s);
    let grey = info.state.greyed();
    let x = card.left() + grid::NAME_PAD * s;
    let room = card.right() - x - grid::VALUE_PAD * s;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.outline(card, grid::RADIUS, 1.0, pen::line());
        let ink = |c| if grey { pal().text_off } else { c };
        let mut base = card.top() + 27.0 * s;
        pen.text(&info.name, look(17.0, Face::Semi, ink(pal().text)), At::Left, x, base, Some(room), Role::Name, card);
        let dim = look(grid::TEXT, Face::Regular, ink(pal().text_dim));
        for text in [info.kind.as_str(), info.used_for.as_str()].into_iter().filter(|t| !t.is_empty()) {
            base += line * s;
            pen.text(text, dim, At::Left, x, base, Some(room), Role::Other, card);
        }
        base += line * s + 2.0 * s;
        let mut at = x;
        if info.state.waits() {
            at += pen.attention(x, base - grid::BASELINE * s, 0, card) + 8.0 * s;
        }
        let state = info.state.line();
        let l = look(grid::TEXT, if info.state.waits() { Face::Semi } else { Face::Regular }, ink(pal().text_2));
        pen.text(&state, l, At::Left, at, base, Some(card.right() - at - grid::VALUE_PAD * s), Role::Value, card);
        if let Some(what) = other {
            base += line * s;
            pen.text(what, dim, At::Left, x, base, Some(room), Role::Other, card);
        }
    }
    let mut left = pos2(x, card.bottom() - (10.0 + grid::BUTTON_H) * s);
    for (i, label) in buttons.iter().enumerate() {
        // The whole card comes into view with its button.
        cx.st.focus.lead = Some(cx.st.focus.lead.map_or(card, |l| l.union(card)));
        let (w, pressed) = button(cx, ui, device_button_id(&d.id, i), label, left, false, card);
        left.x += w + 8.0 * s;
        if pressed {
            cx.out.push(Event::Device(d.id.clone(), i));
        }
    }
}

/// The egui id of a save slot's card.
pub fn slot_id(id: &str) -> Id {
    Id::unique(("kit-slot", id))
}

/// A save slot: picture, when, by what.
fn slot(cx: &mut Cx, ui: &mut Ui, slot: &Slot) {
    let s = cx.s;
    let r = take(ui, 88.0 * s);
    let resp = ui.interact(r, slot_id(&slot.id), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let picture = slot.picture.and_then(|p| cx.st.pictures.get(&p).map(|p| p.0));
    let mut pen = Pen::new(ui, s, cx.log);
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
        pen.focus_bar(r);
    } else {
        pen.fill(r, grid::RADIUS, pen::white(if resp.hovered() { 20 } else { 10 }));
    }
    let _lit = crate::look::lit(hit.focused);
    let pic = Rect::from_min_size(r.min + vec2(grid::SIDE_NAME_PAD * s, 8.0 * s), vec2(96.0 * s, 72.0 * s));
    match picture {
        Some(t) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            pen.p.image(t, pic, uv, egui::Color32::WHITE);
        }
        None => {
            if crate::look::printed() && slot.saved.is_none() {
                crate::theme::dashed(&pen.p, pic, s);
            } else {
                pen.fill(pic, grid::RADIUS, pal().well);
            }
            let text = if slot.saved.is_some() { "No picture" } else { "Empty" };
            let l = look(grid::TEXT, Face::Regular, pal().text_dim);
            let base = pen.centre_baseline(pic.center().y, grid::TEXT);
            pen.text(text, l, At::Centre, pic.center().x, base, None, Role::Other, pic);
        }
    }
    let x = pic.right() + grid::GAP * s;
    let room = r.right() - x - 6.0 * s;
    pen.text(&slot.name, look(17.0, Face::Semi, pal().text), At::Left, x, r.top() + 27.0 * s, None, Role::Name, r);
    if let Some(saved) = &slot.saved {
        for (i, text) in saved.iter().enumerate() {
            let ink = if i == 0 { pal().text_2 } else { pal().text_dim };
            let base = r.top() + (50.0 + 22.0 * i as f32) * s;
            pen.text(text, look(grid::TEXT, Face::Regular, ink), At::Left, x, base, Some(room), Role::Other, r);
        }
    }
    let end = r.right() - grid::SIDE_VALUE_PAD * s;
    if cfg!(test) {
        pen.log.rows.push(log::Row {
            id: slot.id.clone(),
            kind: "slot",
            rect: r,
            name_left: x,
            name_right: x,
            name_baseline: r.top() + 27.0 * s,
            value_start: end,
            value_end: end,
            value_baseline: None,
            mark_start: None,
            mark_end: None,
        });
    }
    if hit.accepted || hit.clicked.is_some() {
        cx.out.push(Event::Slot(slot.id.clone()));
    }
}
