//! The eight rows: Stepper, Switch, Slider, List, Link, Binding, Text and
//! Info, and their states. All are laid out from [`super::grid`].

use super::field::{field, field_id};
use super::grid::{self, Style};
use super::log::{self, Role};
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Control, Ends, Row, Slider};
use super::state::{Hit, Open, Source, WAIT};
use super::{Cx, Event, Value};
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui};

/// A row's egui id (the focus's key).
pub fn row_id(id: &str, over: bool) -> Id {
    Id::unique(("kit-row", over, id))
}

/// A number as a slider shows it.
pub fn number(v: f32, s: &Slider) -> String {
    let n = format!("{:.*}", s.decimals, v);
    match s.unit.as_str() {
        "" => n,
        "%" => n + "%",
        u => format!("{n} {u}"),
    }
}

/// `v` on the slider's steps, inside its ends (whichever way round a
/// caller has them).
pub fn quantize(v: f32, s: &Slider) -> f32 {
    let q = if s.step > 0.0 { s.min + ((v - s.min) / s.step).round() * s.step } else { v };
    q.max(s.min.min(s.max)).min(s.min.max(s.max))
}

/// The stepped index, wrapping at the ends; a held direction stops there.
pub fn step(at: usize, d: i32, n: usize, held: bool) -> usize {
    let (to, n) = (at as i32 + d, n.max(1) as i32);
    if held {
        to.clamp(0, n - 1) as usize
    } else {
        to.rem_euclid(n) as usize
    }
}

/// `text`, or as much of its end as fits `room` (a path's last folders).
fn tail(pen: &Pen, text: &str, l: pen::Look, room: f32) -> String {
    if pen.width(text, l) <= room {
        return text.to_string();
    }
    let starts: Vec<usize> = text.char_indices().map(|c| c.0).collect();
    let cut = |i: usize| format!("\u{2026}{}", &text[starts[i]..]);
    // The first start from which it fits.
    let (mut lo, mut hi) = (1, starts.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if pen.width(&cut(mid), l) <= room {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if lo < starts.len() {
        cut(lo)
    } else {
        "\u{2026}".into()
    }
}

/// What the value part drew.
struct Drawn {
    start: f32,
    end: f32,
    baseline: Option<f32>,
}

/// Where the parts of a row's value go.
struct Place {
    slots: grid::Slots,
    rect: Rect,
    /// The furthest left a value that sizes to its text may start.
    free_left: f32,
}

/// A bordered one-line box whose right edge is the value edge: a binding, a
/// text field, a wait.
#[allow(clippy::too_many_arguments)]
fn chip(pen: &mut Pen, at: &Place, text: &str, colour: egui::Color32, edge: egui::Color32, h: f32) -> Drawn {
    let pad = pen.px(10.0);
    let l = look(grid::TEXT, Face::Semi, colour);
    let right = at.slots.value_right;
    let room = right - at.free_left - 2.0 * pad;
    let g = pen.galley(text, l, Some(room));
    let w = g.size().x + 2.0 * pad;
    let r = Rect::from_min_max(
        pos2(right - w, at.rect.center().y - pen.px(h) / 2.0),
        pos2(right, at.rect.center().y + pen.px(h) / 2.0),
    );
    pen.fill(r, grid::RADIUS, pen::white(15));
    pen.outline(r, grid::RADIUS, 1.0, edge);
    let top = at.slots.baseline - pen::first_baseline(&g);
    pen.put(g, pos2(r.left() + pad, top), Role::Value, l.size, at.rect);
    Drawn { start: r.left(), end: r.right(), baseline: Some(at.slots.baseline) }
}

/// Plain text ending at the value edge, cut to `left`.
fn plain(pen: &mut Pen, at: &Place, text: &str, colour: egui::Color32, end: f32, role: Role) -> Drawn {
    let l = look(grid::TEXT, Face::Regular, colour);
    let (start, _) = pen.text(text, l, At::Right, end, at.slots.baseline, Some(end - at.free_left), role, at.rect);
    Drawn { start, end, baseline: Some(at.slots.baseline) }
}

struct SwitchParts {
    first: Rect,
    second: Rect,
}

fn switch(pen: &mut Pen, at: &Place, names: &[String; 2], on: usize) -> (Drawn, SwitchParts) {
    let l = |c| look(grid::TEXT, Face::Semi, c);
    let (pad, edge) = (pen.px(12.0), pen.px(2.0));
    let w = [0, 1].map(|i| pen.width(&names[i], l(pal().text)) + 2.0 * pad);
    let (h, right, cy) = (pen.px(26.0), at.slots.value_right - edge, at.rect.center().y);
    let second = Rect::from_min_max(pos2(right - w[1], cy - h / 2.0), pos2(right, cy + h / 2.0));
    let first = Rect::from_min_max(pos2(second.left() - w[0], second.top()), pos2(second.left(), second.bottom()));
    for (i, half) in [first, second].into_iter().enumerate() {
        let lit = i == on;
        if lit {
            pen.fill(half, grid::SMALL, pal().text);
        }
        let colour = if lit { pal().ink } else { pal().text_dim };
        pen.text(&names[i], l(colour), At::Centre, half.center().x, at.slots.baseline, None, Role::Value, at.rect);
    }
    let whole = first.union(second).expand(edge);
    pen.outline(whole, grid::RADIUS, 1.0, pen::white(72));
    (
        Drawn { start: whole.left(), end: whole.right(), baseline: Some(at.slots.baseline) },
        SwitchParts { first, second },
    )
}

/// The slider's track; returns what was drawn and the track.
fn slider(pen: &mut Pen, at: &Place, sl: &Slider, colour: egui::Color32) -> (Drawn, Rect) {
    let s = &at.slots;
    // Room for the longest the text can be, the track keeping some.
    let l = look(grid::TEXT, Face::Regular, colour);
    let longest = [number(sl.min, sl), number(sl.max, sl), sl.named_stop.clone().unwrap_or_default()]
        .iter()
        .fold(pen.px(grid::NUMBER_W), |w, t| w.max(pen.width(t, l)));
    let number_w = longest.min(s.value_right - s.value_left - pen.px(12.0 + grid::TRACK_MIN));
    let cy = at.rect.center().y;
    let track = Rect::from_min_max(
        pos2(s.value_left, cy - pen.px(2.0)),
        pos2(s.value_right - number_w - pen.px(12.0), cy + pen.px(2.0)),
    );
    let at_stop = sl.named_stop.is_some() && sl.value <= sl.min;
    let t = ((sl.value - sl.min) / (sl.max - sl.min).max(f32::EPSILON)).clamp(0.0, 1.0);
    let x = track.left() + t * track.width();
    pen.fill(track, grid::SMALL, pen::white(41));
    if !at_stop {
        pen.fill(Rect::from_min_max(track.min, pos2(x, track.bottom())), grid::SMALL, pal().text);
    }
    if sl.named_stop.is_some() {
        let tick =
            Rect::from_min_size(pos2(track.left() - pen.px(1.0), cy - pen.px(8.0)), vec2(pen.px(2.0), pen.px(16.0)));
        pen.fill(tick, 0.0, pal().text_dim);
    }
    let thumb = Rect::from_center_size(pos2(x, cy), vec2(pen.px(6.0), pen.px(18.0)));
    pen.fill(thumb, grid::SMALL, pal().text);
    let text = match &sl.named_stop {
        Some(name) if at_stop => name.clone(),
        _ => number(sl.value, sl),
    };
    pen.text(&text, l, At::Right, s.value_right, s.baseline, Some(number_w), Role::Value, at.rect);
    (Drawn { start: track.left(), end: s.value_right, baseline: Some(s.baseline) }, track)
}

/// The square of a colour beside its name, design points.
const SWATCH: f32 = 16.0;

/// How wide `colours` are before a value, with the space after them.
pub(super) fn swatches_width(pen: &Pen, colours: &[egui::Color32]) -> f32 {
    colours.len() as f32 * pen.px(SWATCH + 8.0)
}

/// `colours` as squares from `x`, their middles at `cy`.
pub(super) fn draw_swatches(pen: &mut Pen, colours: &[egui::Color32], x: f32, cy: f32) {
    let side = pen.px(SWATCH);
    for (n, c) in colours.iter().enumerate() {
        let at = egui::pos2(x + n as f32 * pen.px(SWATCH + 8.0) + side / 2.0, cy);
        let r = Rect::from_center_size(at, egui::Vec2::splat(side));
        pen.p.rect_filled(r, 0.0, *c);
        pen.outline(r, 0.0, 1.0, pen::line());
    }
}

/// The value, ending on the edge. The chosen row has an arrow on each side
/// of it, the right one in the slot.
fn stepper(
    pen: &mut Pen,
    at: &Place,
    text: &str,
    swatches: &[egui::Color32],
    focused: bool,
    colour: egui::Color32,
) -> Drawn {
    let s = &at.slots;
    let (cy, w) = (at.rect.center().y, pen.px(10.0));
    let beside = swatches_width(pen, swatches);
    let room = s.value_right - s.value_left - w - pen.px(8.0) - beside;
    let l = look(grid::TEXT, Face::Regular, colour);
    let (start, _) = pen.text(text, l, At::Right, s.value_right, s.baseline, Some(room), Role::Value, at.rect);
    draw_swatches(pen, swatches, start - beside, cy);
    let left = start - beside - pen.px(8.0) - w;
    if focused {
        pen.arrow(left, cy, -1.0, pal().text);
        pen.arrow(s.slot_right - w, cy, 1.0, pal().text);
    }
    // (Where the left arrow is, drawn or not, for the pointer.)
    Drawn { start: left, end: s.value_right, baseline: Some(s.baseline) }
}

/// One row in `rect`.
pub(super) fn row(cx: &mut Cx, ui: &mut Ui, row: &Row, style: Style, rect: Rect) {
    let over = style == Style::Over;
    let info_only = style == Style::StepInfo;
    let id = row_id(&row.id, over);
    let sense = if matches!(row.control, Control::Slider(_)) { Sense::CLICK | Sense::DRAG } else { Sense::CLICK };
    let resp = ui.interact(rect, id, sense);
    let hit = if info_only || !cx.takes(over) { Hit::default() } else { cx.st.hit(ui, &resp, row.steps(), over) };
    let focused = hit.focused;
    let unavailable = row.unavailable.is_some();
    let armed = cx.st.armed.as_ref().is_some_and(|a| a.0 == row.id);
    let typing = cx.st.typing.as_ref().is_some_and(|t| t.0 == row.id);
    let slots = grid::slots(rect, cx.s, style, cx.narrow);
    let listening = match &row.control {
        Control::Binding { listening: Some(l), .. } => {
            let same = |x: &&(String, f64, String)| x.0 == row.id && x.2 == l.prompt;
            let since = cx.st.listening.as_ref().filter(same).map_or(cx.time, |x| x.1);
            let left = (WAIT - (cx.time - since)).ceil().clamp(0.0, WAIT);
            Some(if l.ends_with == Ends::Never { l.prompt.clone() } else { format!("{} {left}", l.prompt) })
        }
        _ => None,
    };

    let mut pen = Pen::new(ui, cx.s, cx.log);
    if focused {
        match cx.accent {
            Some(glow) => pen.focus_in(rect, grid::RADIUS, pal().text, glow),
            None => {
                pen.focus(rect, grid::RADIUS, true);
                pen.focus_bar(rect);
            }
        }
    } else if resp.hovered() && !info_only {
        pen.fill(rect, grid::RADIUS, pen::white(12));
    }
    // (Printed: a hairline under each row, and the focused one reversed.)
    if crate::look::printed() && !focused && !cx.unruled {
        pen.p.hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, pen::white(70)));
    }
    let _lit = crate::look::lit(focused);
    if info_only {
        pen.hline(rect.x_range(), rect.top());
    }
    let name_size = if info_only { grid::TEXT } else { grid::NAME_SIZE };
    let name_colour = if unavailable { pal().text_dim } else { pal().text };
    let (name_left, name_right) = pen.text(
        &row.name,
        look(name_size, Face::Semi, name_colour),
        At::Left,
        slots.name_x,
        slots.baseline,
        None,
        Role::Name,
        rect,
    );

    // The mark column. The side panel and overlays have none.
    let gap = pen.px(grid::GAP);
    let mut mark: Option<(f32, f32)> = None;
    if let (Some(accent), Some((own, words))) = (cx.accent, &row.beside) {
        let mut x = name_right + gap;
        if *own {
            let side = pen.px(grid::SQUARE);
            let dot = Rect::from_center_size(pos2(x + side / 2.0, rect.center().y), vec2(side, side));
            pen.fill(dot, grid::SMALL, accent);
            x = dot.right() + pen.px(8.0);
        }
        let l = look(grid::TEXT, Face::Regular, if *own { pal().text } else { pal().text_dim });
        let end = pen.text(words, l, At::Left, x, slots.baseline, None, Role::Mark, rect).1;
        mark = Some((name_right + gap, end));
    } else if style == Style::Page && !unavailable && cx.accent.is_none() {
        let words = match (&row.changed, row.scope) {
            (Some(place), _) => Some((place.as_str(), pal().text_dim)),
            _ => None,
        };
        if let Some((words, ink)) = words {
            let mut start = slots.mark_x;
            // The square has one place on every row; the words end before
            // it, and drop at 4:3.
            if row.changed.is_some() {
                start = pen.square(slots.mark_x, rect.center().y).left();
            }
            if !cx.narrow {
                let l = look(grid::TEXT, Face::Regular, ink);
                let end = slots.mark_x - pen.px(grid::SQUARE + 8.0);
                if pen.width(words, l) <= end - name_right - gap {
                    start = pen.text(words, l, At::Right, end, slots.baseline, None, Role::Mark, rect).0;
                }
            }
            if start < slots.mark_x {
                mark = Some((start, slots.mark_x));
            }
        }
    }

    let free_left = match mark {
        _ if cx.accent.is_some() => mark.map_or(name_right, |m| m.1) + gap,
        Some(_) => slots.value_left,
        None => name_right + gap,
    };
    let at = Place { slots, rect, free_left };
    let colour = pal().text;
    let mut halves = None;
    let mut track = None;
    let mut typed_in = None;
    let painted = pen.log.painted.len();
    let (drawn, kind) = if let Some(why) = &row.unavailable {
        let at = Place { free_left: name_right + gap, ..at };
        (plain(&mut pen, &at, why, pal().text_off, slots.value_right, Role::Reason), "unavailable")
    } else {
        match &row.control {
            Control::Stepper { choices, at: i } => {
                let text = choices.get(*i).map_or("", String::as_str);
                (stepper(&mut pen, &at, text, &row.swatches, focused, colour), "stepper")
            }
            Control::Switch { names, at: i } => {
                let (d, h) = switch(&mut pen, &at, names, *i);
                halves = Some(h);
                (d, "switch")
            }
            Control::Slider(sl) => {
                let (d, t) = slider(&mut pen, &at, sl, colour);
                track = Some(t);
                (d, "slider")
            }
            Control::List { choices, at: i } => {
                pen.chevron(slots.slot_right, rect.center().y, pal().text_dim);
                let text = choices.get(*i).map_or("", String::as_str);
                let mut d = plain(&mut pen, &at, text, pal().text, slots.value_right, Role::Value);
                d.end = slots.value_right;
                (d, "list")
            }
            Control::Link { .. } if armed => {
                (chip(&mut pen, &at, "Press again", pal().yellow, pal().yellow, 30.0), "link")
            }
            Control::Link { value, chevron, attention, .. } => {
                let end = slots.value_right;
                if *chevron {
                    pen.chevron(slots.slot_right, rect.center().y, pal().text_dim);
                }
                let mut d = plain(&mut pen, &at, value, pal().text_dim, end, Role::Value);
                if !row.swatches.is_empty() {
                    d.start -= swatches_width(&pen, &row.swatches);
                    draw_swatches(&mut pen, &row.swatches, d.start, rect.center().y);
                }
                if let Some(n) = attention {
                    let w = pen.attention_width(*n);
                    let x = if value.is_empty() { end - w } else { d.start - pen.px(8.0) - w };
                    pen.attention(x, rect.center().y, *n, rect);
                    d.start = x;
                }
                if value.is_empty() && attention.is_none() {
                    d.baseline = None;
                }
                d.end = slots.value_right;
                (d, "link")
            }
            Control::Binding { input, gone, listening: l, .. } => {
                let d = match (&listening, l) {
                    (Some(prompt), Some(_)) => chip(&mut pen, &at, prompt, pal().yellow, pal().yellow, 30.0),
                    _ => {
                        let text = if input.is_empty() { "Not set" } else { input };
                        let ink = if *gone || input.is_empty() { pal().text_off } else { pal().text };
                        chip(&mut pen, &at, text, ink, pen::line(), 30.0)
                    }
                };
                (d, "binding")
            }
            Control::Text { value } => {
                let d = if typing {
                    // A box of the row's free width; the field goes in it.
                    let left = at.free_left;
                    let h = pen.px(32.0);
                    let r = Rect::from_min_max(
                        pos2(left, rect.center().y - h / 2.0),
                        pos2(slots.value_right, rect.center().y + h / 2.0),
                    );
                    pen.fill(r, grid::RADIUS, pen::white(15));
                    pen.outline(r, grid::RADIUS, 1.0, pal().yellow);
                    typed_in = Some(r);
                    Drawn { start: r.left(), end: r.right(), baseline: Some(slots.baseline) }
                } else {
                    let l = look(grid::TEXT, Face::Semi, pal().text);
                    let room = slots.value_right - at.free_left - pen.px(20.0);
                    let empty = value.is_empty();
                    let shown = if empty { "Type here".to_string() } else { tail(&pen, value, l, room) };
                    let ink = if empty { pal().text_dim } else { pal().text };
                    chip(&mut pen, &at, &shown, ink, pen::white(72), 32.0)
                };
                (d, "text")
            }
            Control::Info { value } => {
                (plain(&mut pen, &at, value, pal().text_2, slots.value_right, Role::Value), "info")
            }
            Control::Nothing | Control::Strip { .. } => {
                (Drawn { start: slots.value_right, end: slots.value_right, baseline: None }, "empty")
            }
        }
    };
    if cfg!(test) {
        // Where the value was painted, not where it was meant to go.
        let parts = pen.log.painted[painted..].iter().copied().reduce(|a, b| a.union(b));
        pen.log.rows.push(log::Row {
            id: row.id.clone(),
            kind,
            rect,
            name_left,
            name_right,
            name_baseline: slots.baseline,
            value_start: parts.map_or(slots.value_right, |r| r.left()),
            // (What stands in the slot after the edge isn't the value.)
            value_end: parts.map_or(slots.value_right, |r| r.right().min(slots.value_right)),
            value_baseline: drawn.baseline,
            mark_start: mark.map(|m| m.0),
            mark_end: mark.map(|m| m.1),
        });
    }
    if let Some(r) = typed_in {
        if let Some((_, text)) = cx.st.typing.as_mut() {
            let mut held = std::mem::take(text);
            let pad = 10.0 * cx.s;
            let width = r.width() - 2.0 * pad;
            let fid = field_id(&row.id);
            field(cx, ui, fid, &mut held, r.left() + pad, slots.baseline, width, grid::TEXT, rect);
            if let Some((_, text)) = cx.st.typing.as_mut() {
                *text = held;
            }
        }
    }
    if unavailable || info_only {
        return;
    }
    act(cx, ui, row, &hit, halves, track, &resp, over, drawn.start, slots);
}

/// Turn what happened to a row into an event. A click on a row's name only
/// focuses it: it is the control that changes things. (A Link is all
/// control: it changes nothing, and may have no value to click.)
#[allow(clippy::too_many_arguments)]
fn act(
    cx: &mut Cx,
    ui: &mut Ui,
    row: &Row,
    hit: &Hit,
    halves: Option<SwitchParts>,
    track: Option<Rect>,
    resp: &egui::Response,
    over: bool,
    start: f32,
    slots: grid::Slots,
) {
    let id = row.id.clone();
    let control = hit.clicked.filter(|p| p.x >= start.min(slots.value_left) - 8.0 * cx.s);
    let press = hit.accepted || control.is_some();
    match &row.control {
        Control::Stepper { choices, at } => {
            let mut d = hit.steps + hit.accepted as i32;
            if let Some(p) = control {
                // The left half (its arrow) steps back; the right is the next.
                d += if p.x < (start + slots.value_right) / 2.0 { -1 } else { 1 };
            }
            let to = step(*at, d, choices.len(), hit.held);
            if d != 0 && to != *at {
                cx.out.push(Event::Set(id, Value::Index(to)));
            }
        }
        Control::Switch { at, .. } => {
            let mut to = *at;
            if hit.steps < 0 {
                to = 0;
            } else if hit.steps > 0 {
                to = 1;
            }
            if hit.accepted {
                to = 1 - to;
            }
            if let (Some(p), Some(h)) = (control, &halves) {
                if h.first.contains(p) {
                    to = 0;
                } else if h.second.contains(p) {
                    to = 1;
                }
            }
            if to != *at {
                cx.out.push(Event::Set(id, Value::Index(to)));
            }
        }
        Control::Slider(sl) => {
            let mut to = sl.value;
            if hit.steps != 0 {
                to = quantize(sl.value + hit.steps as f32 * sl.step, sl);
            }
            if let Some(x) = track.and_then(|t| cx.drag(ui, resp, &row.id, t, over)) {
                to = quantize(sl.min + x * (sl.max - sl.min), sl);
            }
            if to != sl.value {
                cx.out.push(Event::Set(id, Value::Number(to)));
            }
        }
        Control::List { .. } if press => cx.open(Open { row: id, options: false }),
        Control::Link { confirm, .. } if hit.accepted || hit.clicked.is_some() => {
            let armed = cx.st.armed.as_ref().is_some_and(|a| a.0 == id);
            if *confirm && !armed {
                cx.st.armed = Some((id, cx.time));
            } else {
                cx.st.armed = None;
                cx.out.push(Event::Activate(id));
            }
        }
        Control::Binding { listening: None, .. } if press => cx.out.push(Event::Listen(id)),
        // A pad types on the on-screen keyboard, where the row has one.
        Control::Text { value }
            if row.keyboard > 0 && hit.accepted && control.is_none() && cx.st.source == Source::Pad =>
        {
            cx.st.board = Some(super::keyboard::Board::new(&id, &row.name, value, row.keyboard));
            cx.st.typing = None;
            ui.ctx().request_repaint();
        }
        // Typing in place wants a real keyboard.
        Control::Text { value }
            if (control.is_some()
                || (hit.accepted && cx.st.source == Source::Keys)
                || (hit.focused && cx.st.edit.as_deref() == Some(&id)))
                && cx.st.typing.as_ref().is_none_or(|t| t.0 != id) =>
        {
            // The caret starts at the end.
            ui.data_mut(|d| d.remove::<egui::widgets::text_edit::TextEditState>(field_id(&id)));
            cx.st.typing = Some((id, value.clone()));
            cx.st.edit = None;
            cx.st.typed = cx.time;
            ui.ctx().request_repaint();
        }
        _ => {}
    }
}
