//! L3, the live dock: cells along the bottom, the dock bar, and the chip top
//! left naming what is tuned.

use super::bar::{cap, CAP_H};
use super::grid;
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::rows::{self, row_id};
use super::spec::{Control, Dock, Row};
use super::state::Hit;
use super::{detail, Cx, Event, Press, Source, Value};
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Ui};

/// The egui id of a button on the dock bar. By what it does, not what it
/// says: the hidden dock's Back is not the bar's.
fn button_id(does: &Does, hidden: bool) -> Id {
    let which = match does {
        Does::Hide => ("hide", 0),
        Does::Show => ("show", 0),
        Does::Tab(i) => ("tab", *i),
        Does::Action(i) => ("action", *i),
        Does::Back => ("back", 0),
    };
    Id::unique(("kit-dock", which, hidden))
}

/// The focus's id for the bar's action `i`.
#[cfg(test)]
pub fn action_id(i: usize) -> Id {
    button_id(&Does::Action(i), false)
}

const FILL: Color32 = Color32::from_rgba_unmultiplied_const(6, 9, 16, 209);

/// What a dock bar button does.
enum Does {
    Hide,
    Show,
    Tab(usize),
    Action(usize),
    Back,
}

struct Button {
    label: String,
    cap: Option<Press>,
    on: bool,
    does: Does,
}

impl Button {
    fn new(label: &str, cap: Option<Press>, does: Does) -> Button {
        Button { label: label.into(), cap, on: false, does }
    }
}

/// How wide a button is, and draw it at `left`.
fn button(cx: &mut Cx, ui: &mut Ui, b: &Button, left: egui::Pos2, measure: bool) -> (f32, bool) {
    let s = cx.s;
    let source = cx.st.source;
    let l = look(17.0, Face::Semi, if b.on { pen::INK } else { pen::TEXT });
    let pad = if cx.narrow { 8.0 } else { 14.0 } * s;
    let pen = Pen::new(ui, s, cx.log);
    let c = b.cap.map(|p| cap(p, source));
    let cw = c.as_ref().map_or(0.0, |c| pen.cap_width(c) + 6.0 * s);
    let w = pen.width(&b.label, l) + cw + 2.0 * pad;
    if measure {
        return (w, false);
    }
    let r = Rect::from_min_size(left, vec2(w, grid::DOCK_BUTTON_H * s));
    let resp = ui.interact(r, button_id(&b.does, cx.st.page == "hidden"), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, false, false) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    if b.on {
        pen.fill(r, grid::RADIUS, pen::CYAN);
    } else if resp.hovered() {
        pen.fill(r, grid::RADIUS, pen::white(26));
    }
    if hit.focused {
        pen.focus(r, grid::RADIUS, !b.on);
    }
    let mut x = r.left() + pad;
    if let Some(c) = &c {
        x += pen.cap(c, x, r.center().y, r.expand(CAP_H)) + 6.0 * s;
    }
    let base = pen.centre_baseline(r.center().y, 17.0);
    pen.text(&b.label, l, At::Left, x, base, None, Role::Value, r);
    (w, hit.accepted || hit.clicked.is_some())
}

fn act(cx: &mut Cx, d: &Does) {
    cx.out.push(match d {
        Does::Hide => Event::DockHidden(true),
        Does::Show => Event::DockHidden(false),
        Does::Tab(i) => Event::SubTab(*i),
        Does::Action(i) => Event::DockAction(*i),
        Does::Back => Event::Back,
    });
}

/// A run of buttons ending or starting at `x`.
fn run(cx: &mut Cx, ui: &mut Ui, buttons: &[Button], mut x: f32, y: f32, from_right: bool) {
    let gap = if cx.narrow { 2.0 } else { 6.0 } * cx.s;
    if from_right {
        let total: f32 = buttons.iter().map(|b| button(cx, ui, b, pos2(0.0, 0.0), true).0 + gap).sum::<f32>() - gap;
        x -= total;
    }
    for b in buttons {
        let (w, pressed) = button(cx, ui, b, pos2(x, y), false);
        x += w + gap;
        if pressed {
            act(cx, &b.does);
        }
    }
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, dock: &Dock, screen: Rect) {
    let s = cx.s;
    if dock.hidden {
        let buttons =
            [Button::new("Show", Some(Press::Extra), Does::Show), Button::new("Back", Some(Press::Back), Does::Back)];
        let h = (grid::DOCK_BUTTON_H + 8.0) * s;
        let width: f32 =
            buttons.iter().map(|b| button(cx, ui, b, pos2(0.0, 0.0), true).0).sum::<f32>() + 14.0 * s + 16.0 * s;
        let r = Rect::from_min_size(
            pos2(screen.right() - 14.0 * s - width, screen.bottom() - 10.0 * s - h),
            vec2(width, h),
        );
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(r, 16.0, FILL);
        pen.outline(r, 16.0, 1.0, pen::white(31));
        run(cx, ui, &buttons, r.left() + 8.0 * s, r.top() + 4.0 * s, false);
        return;
    }
    chip(cx, ui, dock, screen);
    let width = (screen.width() - 24.0 * s).min(grid::DOCK_W * s);
    let cols = if cx.narrow { 3 } else { 6 };
    let gap = 8.0 * s;
    let inner_w = width - 28.0 * s;
    let cell_w = (inner_w - gap * (cols - 1) as f32) / cols as f32;
    // Where each cell goes, in columns; the pattern takes three.
    let mut col = 0;
    let mut line = 0;
    let mut place = |span: usize| {
        if col + span > cols {
            col = 0;
            line += 1;
        }
        let at = (col, line, span);
        col += span;
        at
    };
    let places: Vec<_> = dock.cells.iter().map(|_| place(1)).collect();
    let pattern = dock.pattern.as_ref().map(|p| (place(3), p));
    let lines: usize = pattern.map(|p| p.0 .1).into_iter().chain(places.iter().map(|p| p.1)).max().map_or(0, |l| l + 1);
    let cells_h = lines as f32 * grid::CELL_H * s + lines.saturating_sub(1) as f32 * gap;
    let height = 8.0 * s + cells_h + 6.0 * s + 48.0 * s + 8.0 * s;
    let panel = Rect::from_min_size(
        pos2(screen.center().x - width / 2.0, screen.bottom() - 10.0 * s - height),
        vec2(width, height),
    );
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(panel, 16.0, FILL);
        pen.outline(panel, 16.0, 1.0, pen::white(31));
    }
    let origin = panel.min + vec2(14.0 * s, 8.0 * s);
    let rect_of = |(col, line, span): (usize, usize, usize)| {
        Rect::from_min_size(
            origin + vec2(col as f32 * (cell_w + gap), line as f32 * (grid::CELL_H * s + gap)),
            vec2(span as f32 * cell_w + (span - 1) as f32 * gap, grid::CELL_H * s),
        )
    };
    for (row, at) in dock.cells.iter().zip(&places) {
        cell(cx, ui, row, rect_of(*at));
    }
    if let Some((at, caption)) = pattern {
        let r = rect_of(at);
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(r, grid::RADIUS, pen::white(14));
        let strip = Rect::from_min_max(r.min + vec2(12.0 * s, 8.0 * s), pos2(r.right() - 12.0 * s, r.top() + 28.0 * s));
        detail::grey_strip(&pen, strip);
        let l = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
        pen.text(caption, l, At::Left, strip.left(), r.top() + 48.0 * s, Some(strip.width()), Role::Other, r);
    }
    // The dock bar: Hide, the tabs, then the actions and Back at the right.
    let y = origin.y + cells_h + 10.0 * s;
    let mut left = vec![Button::new("Hide", Some(Press::Extra), Does::Hide)];
    left.extend(dock.tabs.iter().enumerate().map(|(i, t)| Button {
        label: t.clone(),
        cap: None,
        on: i == dock.tab,
        does: Does::Tab(i),
    }));
    let mut right: Vec<Button> = dock
        .actions
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, (label, press))| Button::new(label, *press, Does::Action(i)))
        .collect();
    right.push(Button::new("Back", (cx.st.source == Source::Pad).then_some(Press::Back), Does::Back));
    if cx.narrow {
        // No room for every cap beside the tabs.
        for b in right.iter_mut() {
            b.cap = None;
        }
    }
    run(cx, ui, &left, origin.x, y, false);
    run(cx, ui, &right, panel.right() - 14.0 * s, y, true);
}

/// The dock chip: section, tab and game, top left.
fn chip(cx: &mut Cx, ui: &mut Ui, dock: &Dock, screen: Rect) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let title = look(18.0, Face::Display, pen::CYAN);
    let game = look(grid::TEXT, Face::Regular, pen::TEXT_2);
    let text = dock.section.to_uppercase();
    let w = pen.width(&text, title) + pen.width(&dock.game, game) + 40.0 * s;
    let r = Rect::from_min_size(screen.min + vec2(14.0 * s, 12.0 * s), vec2(w, 40.0 * s));
    pen.fill(r, grid::RADIUS, FILL);
    pen.outline(r, grid::RADIUS, 1.0, pen::white(31));
    let base = r.center().y + 6.0 * s;
    let end = pen.text(&text, title, At::Left, r.left() + 14.0 * s, base, None, Role::Other, r).1;
    pen.text(&dock.game, game, At::Left, end + 12.0 * s, base, None, Role::Other, r);
}

/// A dock cell: name (with the changed square), value, two arrows.
fn cell(cx: &mut Cx, ui: &mut Ui, row: &Row, r: Rect) {
    let s = cx.s;
    let resp = ui.interact(r, row_id(&row.id, false), Sense::CLICK);
    let off = row.unavailable.is_some();
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, true, false) } else { Hit::default() };
    let value = match (&row.unavailable, &row.control) {
        (Some(why), _) => why.clone(),
        (None, Control::Stepper { choices, at }) => choices.get(*at).cloned().unwrap_or_default(),
        (None, Control::Switch { names, at }) => names[(*at).min(1)].clone(),
        (None, Control::List { choices, at }) => choices.get(*at).cloned().unwrap_or_default(),
        (None, Control::Presets { cards, at }) => cards.get(*at).map_or_else(String::new, |c| c.title.clone()),
        (None, Control::Slider(sl)) => match &sl.named_stop {
            Some(n) if sl.value <= sl.min => n.clone(),
            _ => rows::number(sl.value, sl),
        },
        _ => String::new(),
    };
    let mut pen = Pen::new(ui, s, cx.log);
    pen.fill(r, grid::RADIUS, pen::white(if resp.hovered() { 26 } else { 14 }));
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
    }
    let x = r.left() + 12.0 * s;
    let name = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
    let (_, end) = pen.text(&row.name, name, At::Left, x, r.top() + 22.0 * s, None, Role::Name, r);
    if row.changed.is_some() {
        pen.square(end + 8.0 * s + grid::SQUARE * s, r.top() + 16.0 * s);
    }
    let ink = if off { pen::OFF } else { pen::TEXT };
    let face = if off { Face::Regular } else { Face::Semi };
    let arrows = if off { 0.0 } else { 50.0 * s };
    let room = r.right() - x - arrows - 8.0 * s;
    pen.text(&value, look(17.0, face, ink), At::Left, x, r.top() + 45.0 * s, Some(room), Role::Value, r);
    if off {
        return;
    }
    let y = r.bottom() - 16.0 * s;
    let right = r.right() - 10.0 * s - 10.0 * s;
    let left = right - 28.0 * s;
    pen.arrow(left, y, -1.0, pen::CYAN);
    pen.arrow(right, y, 1.0, pen::CYAN);
    let mut d = hit.steps + hit.accepted as i32;
    // The name's line only focuses; the value's line changes.
    if let Some(p) = hit.clicked.filter(|p| p.y >= r.center().y) {
        let back = p.x >= left - 12.0 * s && p.x < left + 19.0 * s;
        d += if back { -1 } else { 1 };
    }
    if d == 0 {
        return;
    }
    let id = row.id.clone();
    let mut index = |at: usize, n: usize| {
        let to = rows::step(at, d, n, hit.held);
        if to != at {
            cx.out.push(Event::Set(id.clone(), Value::Index(to)));
        }
    };
    match &row.control {
        Control::Stepper { choices, at } | Control::List { choices, at } => index(*at, choices.len()),
        Control::Switch { at, .. } => index(*at, 2),
        Control::Presets { cards, at } => index(*at, cards.len()),
        Control::Slider(sl) => {
            let to = rows::quantize(sl.value + d as f32 * sl.step, sl);
            if to != sl.value {
                cx.out.push(Event::Set(id, Value::Number(to)));
            }
        }
        _ => {}
    }
}
