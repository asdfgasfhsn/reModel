//! What lies over a screen: the Overlay list, the Question, and the toast.

use super::field::{field, field_id};
use super::grid::{self, Style};
use super::log::{self, Role};
use super::pen::{self, look, At, Face, Pen};
use super::spec::{List, ListItem, Question, Toast};
use super::state::Hit;
use super::{detail, parts, rows, Cx, Event};
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui, UiBuilder};

const RADIUS: f32 = grid::RADIUS;

/// The egui id of an Overlay list's item.
pub fn item_id(i: usize) -> Id {
    Id::unique(("kit-item", i))
}

/// The egui id of a Question's button.
pub fn answer_id(i: usize) -> Id {
    Id::unique(("kit-answer", i))
}

pub(super) fn dim(ui: &Ui, screen: Rect) {
    // (A printed page's own ground is its paper: the dim is the navy's.)
    let _ground = crate::look::on_ground();
    let dark = pal().ground_at(153);
    crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), screen), 0.0, dark);
}

pub(super) fn boxed(pen: &mut Pen, r: Rect) {
    pen.p.add(
        egui::Shadow { offset: [0, 12], blur: 28, spread: 0, color: crate::look::soft(pal().shade_at(150)) }
            .as_shape(r, RADIUS * pen.s),
    );
    pen.fill(r, RADIUS, pal().boxed);
    pen.outline(r, RADIUS, 1.0, pal().panel_edge);
}

/// What the list's items take, design points.
fn items_h(list: &List) -> f32 {
    let field = list.query.is_some() as u8 as f32 * (grid::OVER_ROW_H + 2.0);
    field
        + list
            .items
            .iter()
            .map(|i| match i {
                ListItem::Rule => 13.0,
                _ => grid::OVER_ROW_H + 2.0,
            })
            .sum::<f32>()
}

/// The Overlay list, 520 wide, centred.
pub(super) fn list(cx: &mut Cx, ui: &mut Ui, list: &List, screen: Rect) {
    let s = cx.s;
    dim(ui, screen);
    // (What is read lies on paper.)
    let _sheet = crate::look::sheet();
    let line = grid::TEXT * grid::LINE;
    let lead = if list.lead.is_empty() { 0.0 } else { line };
    let note = if list.note.is_empty() { 0.0 } else { 2.0 * line + 10.0 };
    let head = 12.0 + 18.0 * grid::LINE + lead + 8.0;
    let w = (grid::LIST_OVER_W * s).min(screen.width() - 32.0 * s);
    let body = items_h(list);
    let room = screen.height() / s - 80.0 - head - note - 8.0;
    let shown = body.min(room);
    let h = (head + shown + note + 8.0) * s;
    let r = Rect::from_center_size(screen.center(), vec2(w, h));
    let inner = r.shrink2(vec2(8.0 * s, 0.0));
    // Titles share the rows' name edge.
    let x = inner.left() + grid::NAME_PAD * s;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        boxed(&mut pen, r);
        let title = look(18.0, Face::Bold, pal().text);
        pen.text(&list.title, title, At::Left, x, r.top() + 30.0 * s, Some(r.right() - x - 8.0 * s), Role::Other, r);
        if !list.lead.is_empty() {
            let l = look(grid::TEXT, Face::Regular, pal().text_dim);
            pen.text(&list.lead, l, At::Left, x, r.top() + 52.0 * s, Some(r.right() - x - 8.0 * s), Role::Other, r);
        }
    }
    // The ticked choices keep a column at the right; values end before it.
    let ticks = list.items.iter().any(|i| matches!(i, ListItem::Choice { tick: true, .. }));
    let area = Rect::from_min_size(
        pos2(inner.left() - LIST_PAD * s, r.top() + head * s - LIST_PAD * s),
        vec2(inner.width() + 2.0 * LIST_PAD * s, (shown + 2.0 * LIST_PAD) * s),
    );
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        cx.st.over.scroll_area("kit-over").tight().on(pal().boxed).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            cx.st.over.origin = Some(ui.cursor().min);
            if let Some(q) = &list.query {
                let r = parts::take(ui, grid::OVER_ROW_H * s);
                search(cx, ui, &list.title, q, r);
                parts::take(ui, 2.0 * s);
            }
            for (i, item) in list.items.iter().enumerate() {
                match item {
                    ListItem::Rule => {
                        let gap = parts::take(ui, 13.0 * s);
                        let pen = Pen::new(ui, s, cx.log);
                        pen.hline(gap.shrink2(vec2(8.0 * s, 0.0)).x_range(), gap.center().y);
                    }
                    ListItem::Row(row) => {
                        let rect = parts::take(ui, grid::OVER_ROW_H * s);
                        rows::row(cx, ui, &row.0, Style::Over, rect);
                        parts::take(ui, 2.0 * s);
                    }
                    ListItem::Choice { name, value, tick } => {
                        let rect = parts::take(ui, grid::OVER_ROW_H * s);
                        choice(cx, ui, i, name, value, *tick, ticks, rect);
                        parts::take(ui, 2.0 * s);
                    }
                }
            }
        });
    });
    if !list.note.is_empty() {
        let mut pen = Pen::new(ui, s, cx.log);
        let l = look(grid::TEXT, Face::Regular, pal().text_dim);
        let top = r.bottom() - (note + 4.0) * s;
        detail::paragraph(&mut pen, &list.note, l, pos2(x, top), r.right() - x - 16.0 * s, 2, r, Role::Other);
    }
}

/// Search's field. The caller keeps the words; a change is reported.
fn search(cx: &mut Cx, ui: &mut Ui, owner: &str, query: &str, r: Rect) {
    let s = cx.s;
    let id = field_id(owner);
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(r, grid::RADIUS, pen::white(15));
        pen.outline(r, grid::RADIUS, 1.0, pal().yellow);
    }
    let (seen, mut text) = match cx.st.search.take() {
        // The caller has not changed it: keep what is being typed.
        Some((seen, text)) if seen == query => (seen, text),
        had => {
            if had.is_none() {
                ui.data_mut(|d| d.remove::<egui::widgets::text_edit::TextEditState>(id));
            }
            (query.to_string(), query.to_string())
        }
    };
    let pad = grid::NAME_PAD * s;
    let base = r.center().y + grid::BASELINE * s;
    if field(cx, ui, id, &mut text, r.left() + pad, base, r.width() - 2.0 * pad, grid::NAME_SIZE, r) {
        cx.out.push(Event::Query(text.clone()));
    }
    cx.st.search = Some((seen, text));
}

#[allow(clippy::too_many_arguments)]
fn choice(cx: &mut Cx, ui: &mut Ui, i: usize, name: &str, value: &str, tick: bool, ticks: bool, r: Rect) {
    let s = cx.s;
    let resp = ui.interact(r, item_id(i), Sense::CLICK);
    let hit = if cx.takes(true) { cx.st.hit(ui, &resp, false, true) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
        pen.focus_bar(r);
    } else if resp.hovered() {
        pen.fill(r, grid::RADIUS, pen::white(12));
    }
    let _lit = crate::look::lit(hit.focused);
    let slots = grid::slots(r, s, Style::Over, false);
    let l = look(grid::NAME_SIZE, Face::Semi, pal().text);
    let painted = pen.log.painted.len();
    let (left, right) = pen.text(name, l, At::Left, slots.name_x, slots.baseline, None, Role::Name, r);
    let end = slots.value_right - if ticks { 24.0 * s } else { 0.0 };
    if tick {
        let (x, y) = (slots.value_right - 15.0 * s, r.center().y);
        pen.painted(Rect::from_min_max(pos2(x, y - 6.0 * s), pos2(slots.value_right, y + 5.0 * s)));
        pen.p.add(egui::Shape::line(
            vec![pos2(x, y), pos2(x + 5.0 * s, y + 5.0 * s), pos2(x + 15.0 * s, y - 6.0 * s)],
            egui::Stroke::new(2.0 * s, pal().accent),
        ));
    }
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    let room = end - right - grid::GAP * s;
    let start = pen.text(value, dim, At::Right, end, slots.baseline, Some(room), Role::Value, r).0;
    if cfg!(test) {
        // The right edge of the value and the tick, as painted.
        let shown = pen.log.painted[painted + 1..].iter().copied().reduce(|a, b| a.union(b));
        let edge = if ticks && !tick { slots.value_right } else { shown.map_or(slots.value_right, |r| r.right()) };
        pen.log.rows.push(log::Row {
            id: format!("item-{i}"),
            kind: "choice",
            rect: r,
            name_left: left,
            name_right: right,
            name_baseline: slots.baseline,
            value_start: start,
            value_end: edge,
            value_baseline: (!value.is_empty()).then_some(slots.baseline),
            mark_start: None,
            mark_end: None,
        });
    }
    if hit.accepted || hit.clicked.is_some() {
        cx.chose(i);
    }
}

/// The Question: title, one sentence, two buttons; an introduction has its
/// points between.
pub(super) fn question(cx: &mut Cx, ui: &mut Ui, q: &Question, screen: Rect) {
    let s = cx.s;
    dim(ui, screen);
    let _sheet = crate::look::sheet();
    let intro = !q.points.is_empty();
    let w = (if intro { grid::INTRO_W } else { grid::QUESTION_W } * s).min(screen.width() - 32.0 * s);
    let text_w = w - 40.0 * s;
    // The points' names have a column of their own; what they are may take two lines.
    let line = grid::TEXT * grid::LINE * s;
    let (names, tall) = {
        let pen = Pen::new(ui, s, cx.log);
        let names = q.points.iter().map(|p| pen.width(&p[0], look(grid::TEXT, Face::Semi, pal().text)));
        let names = names.fold(0.0f32, f32::max) + 20.0 * s;
        let rows = |p: &[String; 2]| {
            let job = pen.job(&p[1], look(grid::TEXT, Face::Regular, pal().text_2));
            pen.wrapped(job, text_w - names, 2).rows.len() as f32 * line + 6.0 * s
        };
        (names, q.points.iter().map(rows).collect::<Vec<f32>>())
    };
    let more = if intro { tall.iter().sum::<f32>() + 12.0 * s + 8.0 * s + line } else { 0.0 };
    let lines = {
        let pen = Pen::new(ui, s, cx.log);
        let job = pen.job(&q.sentence, look(grid::TEXT, Face::Regular, pal().text_2));
        pen.wrapped(job, text_w, 4).rows.len()
    };
    let h = (18.0 + 18.0 * grid::LINE + 4.0 + lines as f32 * grid::TEXT * grid::LINE + 16.0 + grid::BUTTON_H + 18.0)
        * s
        + more;
    let r = Rect::from_center_size(screen.center(), vec2(w, h));
    let x = r.left() + 20.0 * s;
    let y = {
        let mut pen = Pen::new(ui, s, cx.log);
        boxed(&mut pen, r);
        pen.text(
            &q.title,
            look(18.0, Face::Bold, pal().text),
            At::Left,
            x,
            r.top() + 34.0 * s,
            Some(text_w),
            Role::Other,
            r,
        );
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        let mut y = detail::paragraph(&mut pen, &q.sentence, l, pos2(x, r.top() + 46.0 * s), text_w, 4, r, Role::Help);
        if intro {
            y += 12.0 * s;
            let name = look(grid::TEXT, Face::Semi, pal().text);
            for (p, h) in q.points.iter().zip(&tall) {
                detail::paragraph(&mut pen, &p[0], name, pos2(x, y), names, 1, r, Role::Other);
                detail::paragraph(&mut pen, &p[1], l, pos2(x + names, y), text_w - names, 2, r, Role::Help);
                y += h;
            }
            y = detail::paragraph(&mut pen, &q.close, l, pos2(x, y + 8.0 * s), text_w, 1, r, Role::Help);
        }
        y
    };
    let mut at = pos2(x, y + 16.0 * s);
    for (i, label) in q.buttons.iter().enumerate() {
        let (bw, pressed) = parts::button(cx, ui, answer_id(i), label, at, true, r);
        at.x += bw + 10.0 * s;
        if pressed {
            cx.out.push(Event::Button(i));
        }
    }
}

/// A toast's text, its button's width and its size.
fn toast_parts(pen: &Pen, t: &Toast, max: f32) -> (std::sync::Arc<egui::Galley>, Option<f32>, egui::Vec2) {
    let s = pen.s;
    let button = t.button.as_ref().map(|b| pen.width(b, look(grid::TEXT, Face::Semi, pal().text)) + 40.0 * s);
    let bw = button.map_or(0.0, |b| b + 14.0 * s);
    let mut job = pen.job(&format!("{} ", t.word), look(grid::TEXT, Face::Bold, pal().text));
    job.append(&t.text, 0.0, pen.format(look(grid::TEXT, Face::Regular, pal().text_2)));
    let g = pen.wrapped(job, (max - bw - 32.0 * s).max(120.0 * s), 3);
    let size = g.size();
    let h = if button.is_some() { size.y.max(grid::BUTTON_H * s) + 16.0 * s } else { size.y + 20.0 * s };
    (g, button, vec2(size.x + bw + 32.0 * s, h))
}

pub(super) fn toast_size(cx: &mut Cx, ui: &Ui, t: &Toast, max: f32) -> egui::Vec2 {
    let pen = Pen::new(ui, cx.s, cx.log);
    toast_parts(&pen, t, max).2
}

/// A toast: its kind's word, the text, and maybe a button. It
/// takes no focus; a click puts it away, and on the button also reports it.
pub(super) fn toast(cx: &mut Cx, ui: &mut Ui, t: &Toast, at: egui::Pos2, max: f32) -> f32 {
    let _sheet = crate::look::sheet();
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let (g, button, whole) = toast_parts(&pen, t, max);
    let size = g.size();
    let button = t.button.as_ref().zip(button);
    let r = Rect::from_min_size(at, whole);
    let live = cx.st.listening.is_none();
    // Under the button, which is registered after it.
    let body = ui.interact(r, Id::unique(("kit-toast-body", &t.id)), Sense::CLICK);
    let mut gone = body.clicked() && live;
    pen.fill(r, grid::RADIUS, pal().panel);
    pen.outline(r, grid::RADIUS, 1.0, pen::white(56));
    pen.put(g, pos2(r.left() + 16.0 * s, r.center().y - size.y / 2.0), Role::Other, grid::TEXT, r);
    if let Some((label, w)) = button {
        let b = Rect::from_min_size(
            pos2(r.right() - 10.0 * s - w, r.center().y - grid::BUTTON_H * s / 2.0),
            vec2(w, grid::BUTTON_H * s),
        );
        let resp = ui.interact(b, Id::unique(("kit-toast", &t.id)), Sense::CLICK);
        pen.fill(b, grid::RADIUS, pen::white(if resp.hovered() { 36 } else { 20 }));
        let base = pen.centre_baseline(b.center().y, grid::TEXT);
        let l = look(grid::TEXT, Face::Semi, pal().text);
        pen.text(label, l, At::Centre, b.center().x, base, None, Role::Value, b);
        if resp.clicked() && live {
            cx.out.push(Event::ToastButton(t.id.clone()));
            gone = true;
        }
    }
    if gone {
        cx.st.toasts.retain(|x| x.0.id != t.id);
        ui.ctx().request_repaint();
    }
    r.height()
}
