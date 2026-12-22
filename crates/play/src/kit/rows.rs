//! The eight rows: Stepper, Switch, Slider, List, Link, Binding, Text and
//! Info, and their states. All are laid out from [`super::grid`].

use super::grid::{self, Style};
use super::log::{self, Role};
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Control, Row, Scope, Slider};
use super::state::{Hit, Open, Source, WAIT};
use super::{Cx, Event, Value};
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

/// `v` on the slider's steps, inside its ends.
pub fn quantize(v: f32, s: &Slider) -> f32 {
    let steps = ((v - s.min) / s.step).round();
    (s.min + steps * s.step).clamp(s.min, s.max)
}

/// The stepped index, wrapping at the ends.
pub fn wrap(at: usize, d: i32, n: usize) -> usize {
    (at as i32 + d).rem_euclid(n.max(1) as i32) as usize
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
fn chip(
    pen: &mut Pen,
    at: &Place,
    text: &str,
    colour: egui::Color32,
    edge: egui::Color32,
    h: f32,
    cursor: bool,
) -> Drawn {
    let pad = pen.px(10.0);
    let extra = if cursor { pen.px(4.0) } else { 0.0 };
    let l = look(grid::TEXT, Face::Semi, colour);
    let right = at.slots.value_right;
    let room = right - at.free_left - 2.0 * pad - extra;
    let g = pen.galley(text, l, Some(room));
    let w = g.size().x + 2.0 * pad + extra;
    let r = Rect::from_min_max(
        pos2(right - w, at.rect.center().y - pen.px(h) / 2.0),
        pos2(right, at.rect.center().y + pen.px(h) / 2.0),
    );
    pen.fill(r, 8.0, pen::white(15));
    pen.outline(r, 8.0, 1.0, edge);
    let width = g.size().x;
    let top = at.slots.baseline - pen::first_baseline(&g);
    pen.put(g, pos2(r.left() + pad, top), Role::Value, l.size, at.rect);
    if cursor {
        let x = r.left() + pad + width + pen.px(1.0);
        pen.fill(
            Rect::from_min_size(pos2(x, r.center().y - pen.px(9.0)), vec2(pen.px(2.0), pen.px(18.0))),
            0.0,
            pen::YELLOW,
        );
    }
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
    let pad = pen.px(12.0);
    let w = [0, 1].map(|i| pen.width(&names[i], l(pen::TEXT)) + 2.0 * pad);
    let (h, right, cy) = (pen.px(30.0), at.slots.value_right, at.rect.center().y);
    let second = Rect::from_min_max(pos2(right - w[1], cy - h / 2.0), pos2(right, cy + h / 2.0));
    let first = Rect::from_min_max(pos2(second.left() - w[0], second.top()), pos2(second.left(), second.bottom()));
    for (i, half) in [first, second].into_iter().enumerate() {
        let lit = i == on;
        if lit {
            pen.fill(half, 7.0, pen::TEXT_2);
        }
        let colour = if lit { pen::INK } else { pen::TEXT_DIM };
        pen.text(&names[i], l(colour), At::Centre, half.center().x, at.slots.baseline, None, Role::Value, at.rect);
    }
    pen.outline(first.union(second), 8.0, 1.0, pen::white(72));
    (
        Drawn { start: first.left(), end: second.right(), baseline: Some(at.slots.baseline) },
        SwitchParts { first, second },
    )
}

/// The slider's track; returns what was drawn and the track.
fn slider(pen: &mut Pen, at: &Place, sl: &Slider, focused: bool, colour: egui::Color32) -> (Drawn, Rect) {
    let s = &at.slots;
    let number_w = pen.px(62.0);
    let cy = at.rect.center().y;
    let track = Rect::from_min_max(
        pos2(s.value_left, cy - pen.px(3.0)),
        pos2(s.value_right - number_w - pen.px(12.0), cy + pen.px(3.0)),
    );
    let at_stop = sl.named_stop.is_some() && sl.value <= sl.min;
    let t = ((sl.value - sl.min) / (sl.max - sl.min).max(f32::EPSILON)).clamp(0.0, 1.0);
    let x = track.left() + t * track.width();
    pen.fill(track, 3.0, pen::white(41));
    if !at_stop {
        let fill = if focused { pen::CYAN } else { pen::TEXT_2 };
        pen.fill(Rect::from_min_max(track.min, pos2(x, track.bottom())), 3.0, fill);
    }
    if sl.named_stop.is_some() {
        let tick =
            Rect::from_min_size(pos2(track.left() - pen.px(1.0), cy - pen.px(8.0)), vec2(pen.px(2.0), pen.px(16.0)));
        pen.fill(tick, 0.0, pen::TEXT_DIM);
    }
    let thumb = Rect::from_center_size(pos2(x, cy), vec2(pen.px(6.0), pen.px(18.0)));
    pen.fill(thumb, 2.0, pen::TEXT);
    let text = match &sl.named_stop {
        Some(name) if at_stop => name.clone(),
        _ => number(sl.value, sl),
    };
    pen.text(
        &text,
        look(grid::TEXT, Face::Regular, colour),
        At::Right,
        s.value_right,
        s.baseline,
        None,
        Role::Value,
        at.rect,
    );
    (Drawn { start: track.left(), end: s.value_right, baseline: Some(s.baseline) }, track)
}

fn stepper(pen: &mut Pen, at: &Place, text: &str, focused: bool, colour: egui::Color32) -> Drawn {
    let s = &at.slots;
    let arrow = if focused { pen::CYAN } else { pen::TEXT_DIM };
    let (cy, w) = (at.rect.center().y, pen.px(10.0));
    pen.arrow(s.value_left, cy, -1.0, arrow);
    pen.arrow(s.value_right - w, cy, 1.0, arrow);
    let room = s.value_right - s.value_left - 2.0 * w - pen.px(8.0);
    pen.text(
        text,
        look(grid::TEXT, Face::Regular, colour),
        At::Centre,
        (s.value_left + s.value_right) / 2.0,
        s.baseline,
        Some(room),
        Role::Value,
        at.rect,
    );
    Drawn { start: s.value_left, end: s.value_right, baseline: Some(s.baseline) }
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
    let typing = cx.st.typing.as_ref().filter(|t| t.0 == row.id).map(|t| t.1.clone());
    let slots = grid::slots(rect, cx.s, style, cx.narrow);
    let listening = match &row.control {
        Control::Binding { listening: Some(l), .. } => {
            let since = cx.st.listening.as_ref().filter(|x| x.0 == row.id).map_or(cx.time, |x| x.1);
            let left = (WAIT - (cx.time - since)).ceil().clamp(0.0, WAIT);
            Some(format!("{} {left}", l.prompt))
        }
        _ => None,
    };

    let mut pen = Pen::new(ui, cx.s, cx.log);
    if focused {
        pen.focus(rect, grid::RADIUS, true);
        pen.focus_bar(rect);
    } else if resp.hovered() && !info_only {
        pen.fill(rect, grid::RADIUS, pen::white(12));
    }
    if info_only {
        pen.hline(rect.x_range(), rect.top());
    }
    let name_size = if info_only { grid::TEXT } else { grid::NAME_SIZE };
    let name_colour = if unavailable { pen::TEXT_DIM } else { pen::TEXT };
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
    if style == Style::Page && !unavailable {
        let (text, colour) = match (&row.changed, row.scope) {
            (Some(place), _) => (Some((place.as_str(), pen::TEXT_DIM)), true),
            (None, Scope::EveryGame) => (Some(("Same for every game", pen::OFF)), false),
            _ => (None, false),
        };
        let changed = colour;
        if let Some((words, ink)) = text {
            let mut start = slots.mark_x;
            // At 4:3 the words drop; the square stays.
            if !cx.narrow {
                let l = look(grid::TEXT, Face::Regular, ink);
                let room = slots.mark_x - name_right - 2.0 * gap;
                if pen.width(words, l) <= room {
                    start = pen.text(words, l, At::Right, slots.mark_x, slots.baseline, None, Role::Mark, rect).0;
                }
            }
            if changed {
                let x = if start < slots.mark_x { start - pen.px(8.0) } else { slots.mark_x };
                start = pen.square(x, rect.center().y).left();
            }
            if start < slots.mark_x {
                mark = Some((start, slots.mark_x));
            }
        }
    }

    let free_left = if mark.is_some() { slots.value_left } else { name_right + gap };
    let at = Place { slots, rect, free_left };
    let colour = pen::TEXT;
    let mut halves = None;
    let mut track = None;
    let (drawn, kind) = if let Some(why) = &row.unavailable {
        let at = Place { free_left: name_right + gap, ..at };
        (plain(&mut pen, &at, why, pen::OFF, slots.value_right, Role::Reason), "unavailable")
    } else {
        match &row.control {
            Control::Stepper { choices, at: i } => {
                let text = choices.get(*i).map_or("", String::as_str);
                (stepper(&mut pen, &at, text, focused, colour), "stepper")
            }
            Control::Switch { names, at: i } => {
                let (d, h) = switch(&mut pen, &at, names, *i);
                halves = Some(h);
                (d, "switch")
            }
            Control::Slider(sl) => {
                let (d, t) = slider(&mut pen, &at, sl, focused, colour);
                track = Some(t);
                (d, "slider")
            }
            Control::List { choices, at: i } => {
                let chevron = pen.chevron(slots.value_right, rect.center().y, pen::TEXT_DIM);
                let text = choices.get(*i).map_or("", String::as_str);
                let end = chevron - pen.px(10.0);
                let mut d = plain(&mut pen, &at, text, pen::TEXT, end, Role::Value);
                d.end = slots.value_right;
                (d, "list")
            }
            Control::Link { .. } if armed => {
                (chip(&mut pen, &at, "Press again to confirm", pen::YELLOW, pen::YELLOW, 30.0, false), "link")
            }
            Control::Link { value, chevron, attention, .. } => {
                let mut end = slots.value_right;
                if *chevron {
                    end = pen.chevron(end, rect.center().y, pen::TEXT_DIM) - pen.px(10.0);
                }
                let mut d = plain(&mut pen, &at, value, pen::TEXT_DIM, end, Role::Value);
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
                    (Some(prompt), Some(_)) => chip(&mut pen, &at, prompt, pen::YELLOW, pen::YELLOW, 30.0, false),
                    _ => {
                        let text = if input.is_empty() { "Not set" } else { input };
                        let ink = if *gone || input.is_empty() { pen::OFF } else { pen::TEXT };
                        chip(&mut pen, &at, text, ink, pen::line(), 30.0, false)
                    }
                };
                (d, "binding")
            }
            Control::Text { value } => {
                let d = match &typing {
                    Some(t) => chip(&mut pen, &at, t, pen::TEXT, pen::YELLOW, 32.0, true),
                    None => chip(&mut pen, &at, value, pen::TEXT, pen::white(72), 32.0, false),
                };
                (d, "text")
            }
            Control::Info { value } => {
                (plain(&mut pen, &at, value, pen::TEXT_2, slots.value_right, Role::Value), "info")
            }
            Control::Nothing | Control::Presets { .. } => {
                (Drawn { start: slots.value_right, end: slots.value_right, baseline: None }, "empty")
            }
        }
    };
    pen.log.rows.push(log::Row {
        id: row.id.clone(),
        kind,
        rect,
        name_left,
        name_right,
        name_baseline: slots.baseline,
        value_start: drawn.start,
        value_end: drawn.end,
        value_baseline: drawn.baseline,
        mark_start: mark.map(|m| m.0),
        mark_end: mark.map(|m| m.1),
    });
    if unavailable || info_only {
        return;
    }
    act(cx, row, &hit, halves, track, &resp, slots);
}

/// Turn what happened to a row into an event.
fn act(
    cx: &mut Cx,
    row: &Row,
    hit: &Hit,
    halves: Option<SwitchParts>,
    track: Option<Rect>,
    resp: &egui::Response,
    slots: grid::Slots,
) {
    let id = row.id.clone();
    let press = hit.accepted || hit.clicked.is_some();
    match &row.control {
        Control::Stepper { choices, at } => {
            let mut d = hit.steps;
            if hit.accepted {
                d += 1;
            }
            if let Some(p) = hit.clicked {
                // The left arrow steps back; anywhere else is the next.
                let left = p.x >= slots.value_left - 12.0 * cx.s && p.x < slots.value_left + 34.0 * cx.s;
                d += if left { -1 } else { 1 };
            }
            if d != 0 {
                cx.out.push(Event::Set(id, Value::Index(wrap(*at, d, choices.len()))));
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
            if let (Some(p), Some(h)) = (hit.clicked, &halves) {
                to = if h.first.contains(p) {
                    0
                } else if h.second.contains(p) {
                    1
                } else {
                    1 - to
                };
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
            if let (Some(t), true) = (track, resp.is_pointer_button_down_on()) {
                if let Some(p) = resp.interact_pointer_pos() {
                    let grab = t.expand2(vec2(8.0 * cx.s, 24.0 * cx.s));
                    if grab.contains(p) {
                        let f = ((p.x - t.left()) / t.width().max(1.0)).clamp(0.0, 1.0);
                        to = quantize(sl.min + f * (sl.max - sl.min), sl);
                    }
                }
            }
            if to != sl.value {
                cx.out.push(Event::Set(id, Value::Number(to)));
            }
        }
        Control::List { .. } if press => cx.open(Open { row: id, options: false }),
        Control::Link { confirm, .. } if press => {
            let armed = cx.st.armed.as_ref().is_some_and(|a| a.0 == id);
            if *confirm && !armed {
                cx.st.armed = Some((id, cx.time));
            } else {
                cx.st.armed = None;
                cx.out.push(Event::Activate(id));
            }
        }
        Control::Binding { listening: None, .. } if press => cx.out.push(Event::Listen(id)),
        // Typing wants a keyboard.
        Control::Text { value } if press && (hit.clicked.is_some() || cx.st.source == Source::Keys) => {
            cx.st.typing = Some((id, value.clone()));
            cx.st.typed = cx.time;
        }
        _ => {}
    }
}
