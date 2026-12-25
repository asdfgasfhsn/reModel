//! L3, the live dock: along the bottom, over the game or the photo. A line of
//! tabs, the tab's cells, a line of help about the focused one, and the hint
//! bar under it. Its text starts and ends on the page's frame edges, and its
//! height is the same on every tab. Only cells take the focus, and they read
//! as a row (line by line where there are two): left and right walk them, up
//! and down change the one focused.

use super::bar::{self, cap};
use super::grid;
use super::hints::{dock_cap, Bar};
use super::log::{self, Role};
use super::pen::{self, look, At, Face, Pen};
use super::rows::{self, row_id};
use super::spec::{Control, Dock, Row};
use super::state::{Hit, Open};
use super::{detail, Cx, Event, Press, Value};
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Ui};

/// The panel over the picture: the least solid at which its text still reads
/// over white (4.5:1, and 3:1 for symbols and a reason a cell is off).
const FILL: Color32 = Color32::from_rgba_unmultiplied_const(6, 9, 16, 226);
/// A cell's white on the panel, resting and under the pointer.
const CELL: u8 = 14;
const CELL_HOVER: u8 = 26;
/// The panel stands this far outside the frame's edges (its padding).
const OUT: f32 = 9.0;
/// Under the panel: the hint bar and a little air.
const UNDER: f32 = grid::HINT_H + 8.0;
const TABS_H: f32 = 38.0;
const CELL_GAP: f32 = 8.0;
/// Between the columns of the two-line dock.
const COLUMN_GAP: f32 = 20.0;
const HELP_H: f32 = 26.0;
const HELP_H_NARROW: f32 = 44.0;
/// The part of a cell's right that its arrows' clicks take: up's above their
/// middle, down's below.
const ARROWS_W: f32 = 36.0;
const ARROWS_H: f32 = 30.0;

/// The panel's height, design points: the same on every tab.
pub(super) fn height(narrow: bool) -> f32 {
    let (lines, help) = if narrow { (2.0, HELP_H_NARROW) } else { (1.0, HELP_H) };
    8.0 + TABS_H + 8.0 + lines * grid::CELL_H + (lines - 1.0) * CELL_GAP + 4.0 + help + 6.0
}

/// The dock, `on` the focused cell, `under` what the hint bar says.
pub(super) fn show(cx: &mut Cx, ui: &mut Ui, dock: &Dock, screen: Rect, on: Option<&Row>, under: Bar) {
    let s = cx.s;
    let (left, right) = grid::frame(screen, s);
    let foot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - grid::HINT_H * s), screen.max);
    cx.foot_rect = Some(foot);
    if !under.hints.is_empty() {
        bar::hint_bar(cx, ui, foot, (left, right), under.hints, &under.note);
    }
    if dock.hidden {
        return;
    }
    let bottom = screen.bottom() - UNDER * s;
    let panel = Rect::from_min_max(pos2(left - OUT * s, bottom - height(cx.narrow) * s), pos2(right + OUT * s, bottom));
    cx.dock = Some(panel);
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(panel, 16.0, FILL);
        pen.outline(panel, 16.0, 1.0, pen::white(31));
    }
    let top = panel.top() + 8.0 * s;
    tab_line(cx, ui, dock, Rect::from_min_max(pos2(left, top), pos2(right, top + TABS_H * s)));

    let cells_top = top + (TABS_H + 8.0) * s;
    let (cols, lines) = if cx.narrow { (3, 2) } else { (6, 1) };
    let gap = if cx.narrow { COLUMN_GAP } else { CELL_GAP } * s;
    let w = (right - left - gap * (cols - 1) as f32) / cols as f32;
    let h = grid::CELL_H * s;
    let rect_of = |col: usize, line: usize, span: usize, deep: usize| {
        Rect::from_min_size(
            pos2(left + col as f32 * (w + gap), cells_top + line as f32 * (h + CELL_GAP * s)),
            vec2(span as f32 * w + (span - 1) as f32 * gap, deep as f32 * h + (deep - 1) as f32 * CELL_GAP * s),
        )
    };
    // The cells fill each line in turn, the order left and right walk. The
    // time strip takes a line's columns (all but its button's where there is
    // one line).
    let strip = dock.cells.iter().any(|c| matches!(c.control, Control::Strip { .. }));
    for (i, row) in dock.cells.iter().enumerate() {
        let (col, line, span) = match () {
            _ if strip && cx.narrow && i == 0 => (0, 0, cols),
            _ if strip && cx.narrow => (i - 1, 1, 1),
            _ if strip && i == 0 => (0, 0, cols - 1),
            _ if strip => (cols - 2 + i, 0, 1),
            _ => (i % cols, i / cols, 1),
        };
        cell(cx, ui, dock, row, rect_of(col, line, span, 1));
    }
    if let Some(caption) = &dock.pattern {
        // (Narrow, it has the second line, which its tab's cells leave free.)
        let r = if cx.narrow { rect_of(0, 1, cols, 1) } else { rect_of(3, 0, 3, 1) };
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(r, grid::RADIUS, pen::white(CELL));
        let strip = Rect::from_min_max(r.min + vec2(12.0, 7.0) * s, pos2(r.right() - 12.0 * s, r.top() + 25.0 * s));
        detail::grey_strip(&pen, strip);
        let l = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
        let job = pen.job(caption, l);
        let g = pen.wrapped(job, strip.width(), 1);
        pen.put(g, pos2(strip.left(), r.top() + 31.0 * s), Role::Help, l.size, r);
    }
    if let Some(row) = on {
        let help_h = if cx.narrow { HELP_H_NARROW } else { HELP_H };
        let help_top = cells_top + (lines as f32 * grid::CELL_H + (lines - 1) as f32 * CELL_GAP + 4.0) * s;
        let within = Rect::from_min_size(pos2(left, help_top), vec2(right - left, help_h * s));
        help(cx, ui, row, within);
    }
}

/// "Name." and what it does, or why it can't be changed now.
fn help(cx: &mut Cx, ui: &mut Ui, row: &Row, within: Rect) {
    let lines = if cx.narrow { 2 } else { 1 };
    let mut pen = Pen::new(ui, cx.s, cx.log);
    let name = look(grid::TEXT, Face::Semi, pen::TEXT);
    let rest = look(grid::TEXT, Face::Regular, pen::TEXT_2);
    let says = match &row.unavailable {
        Some(why) if !why.ends_with('.') => format!("{why}."),
        Some(why) => why.clone(),
        None => row.help.clone(),
    };
    let mut job = pen.job(&format!("{}. ", row.name), name);
    job.append(&says, 0.0, pen.format(rest));
    let g = pen.wrapped(job, within.width(), lines);
    pen.put(g, within.min, Role::Help, grid::TEXT, within);
}

/// LB, the tabs, RB; and at the right what a change applies to, or what View
/// takes back.
fn tab_line(cx: &mut Cx, ui: &mut Ui, dock: &Dock, band: Rect) {
    let s = cx.s;
    let source = cx.st.source;
    let live = cx.takes(false);
    let mut queued = Vec::new();
    let mut pen = Pen::new(ui, s, cx.log);
    pen.p.hline(band.x_range(), band.bottom(), egui::Stroke::new(1.0, pen::white(31)));
    let y = band.center().y;
    let base = pen.centre_baseline(y, grid::TEXT);
    let mut tab_cap = |pen: &mut Pen, x: f32, press: Press| {
        let w = pen.cap(&dock_cap(dock, press, source), x, y, band);
        let r = Rect::from_min_max(pos2(x, band.top()), pos2(x + w, band.bottom()));
        if ui.interact(r, Id::unique(("kit-dockcap", press == Press::SectionNext)), Sense::CLICK).clicked() {
            queued.push(press);
        }
        x + w
    };
    let mut x = tab_cap(&mut pen, band.left(), Press::SectionPrev) + 8.0 * s;
    for (i, tab) in dock.tabs.iter().enumerate() {
        let lit = i == dock.tab;
        let l = look(grid::TEXT, Face::Semi, if lit { pen::TEXT } else { pen::TEXT_DIM });
        let pad = 12.0 * s;
        let r = Rect::from_min_size(pos2(x, band.top()), vec2(pen.width(tab, l) + 2.0 * pad, band.height()));
        pen.text(tab, l, At::Left, x + pad, base, None, Role::Value, band);
        if lit {
            pen.fill(Rect::from_min_max(pos2(r.left(), band.bottom() - 2.0 * s), r.right_bottom()), 0.0, pen::TEXT);
        }
        if ui.interact(r, Id::unique(("kit-docktab", i)), Sense::CLICK).clicked() && live {
            cx.out.push(Event::SubTab(i));
        }
        x = r.right() + 2.0 * s;
    }
    tab_cap(&mut pen, x + 6.0 * s, Press::SectionNext);
    let dim = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
    let right = band.right() - 4.0 * s;
    match &dock.undo {
        Some(name) => {
            let text = format!("Undo {name}");
            let at = right - pen.width(&text, dim);
            pen.text(&text, dim, At::Left, at, base, None, Role::Other, band);
            let c = cap(Press::Undo, source);
            let start = at - 6.0 * s - pen.cap_width(&c);
            pen.cap(&c, start, y, band);
            let r = Rect::from_min_max(pos2(start, band.top()), pos2(right, band.bottom()));
            if ui.interact(r, Id::unique("kit-dockundo"), Sense::CLICK).clicked() {
                queued.push(Press::Undo);
            }
        }
        None => {
            let text = if cx.narrow { &dock.scope_narrow } else { &dock.scope };
            pen.text(text, dim, At::Right, right, base, None, Role::Other, band);
        }
    }
    if live {
        cx.st.queued.extend(queued);
    }
}

/// A cell's value as text.
fn value_of(row: &Row) -> String {
    match (&row.unavailable, &row.control) {
        (Some(why), _) => why.clone(),
        (None, Control::Stepper { choices, at } | Control::List { choices, at }) => {
            choices.get(*at).cloned().unwrap_or_default()
        }
        (None, Control::Switch { names, at }) => names[(*at).min(1)].clone(),
        (None, Control::Presets { cards, at }) => cards.get(*at).map_or_else(String::new, |c| c.title.clone()),
        (None, Control::Slider(sl)) => match &sl.named_stop {
            Some(n) if sl.value <= sl.min => n.clone(),
            _ => rows::number(sl.value, sl),
        },
        (None, Control::Link { value, .. }) => value.clone(),
        _ => String::new(),
    }
}

/// The dim text of a cell (its name, what stands under a button, the ends of
/// time): a step lighter in the focused one, whose fill is lighter.
fn dim(focused: bool) -> Color32 {
    if focused {
        pen::TEXT_2
    } else {
        pen::TEXT_DIM
    }
}

/// A dock cell: name (with the changed square), value, a level for a slider,
/// and the arrows while focused or under the pointer. A Link is a button; a
/// Strip is time.
fn cell(cx: &mut Cx, ui: &mut Ui, dock: &Dock, row: &Row, r: Rect) {
    let s = cx.s;
    let strip = matches!(row.control, Control::Strip { .. });
    let sense = if strip { Sense::click_and_drag() } else { Sense::CLICK };
    let resp = ui.interact(r, row_id(&row.id, false), sense);
    let off = row.unavailable.is_some();
    let button = matches!(row.control, Control::Link { .. });
    let was = cx.st.focus.focused() == Some(resp.id);
    // (Every cell takes steps, so that none of them walks the focus.)
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, true, false) } else { Hit::default() };
    let mut pen = Pen::new(ui, s, cx.log);
    pen.fill(r, grid::RADIUS, pen::white(if resp.hovered() { CELL_HOVER } else { CELL }));
    if hit.focused {
        pen.focus(r, grid::RADIUS, true);
    }
    // A does one thing on the whole dock where it says so (the shutter).
    if hit.accepted && !button && dock.accept.is_some() {
        cx.out.push(Event::DockAccept);
    }
    let accepted = hit.accepted && dock.accept.is_none();
    let x = r.left() + 12.0 * s;
    let value_base = r.top() + 45.0 * s;
    if button {
        let name = look(grid::TEXT, Face::Semi, pen::TEXT);
        let room = Some(r.width() - 16.0 * s);
        let value = value_of(row);
        let up = if value.is_empty() { 35.0 } else { 24.0 };
        pen.text(&row.name, name, At::Centre, r.center().x, r.top() + up * s, room, Role::Name, r);
        let under = look(grid::TEXT, Face::Regular, dim(hit.focused));
        pen.text(&value, under, At::Centre, r.center().x, value_base, room, Role::Other, r);
        if hit.accepted || hit.clicked.is_some() {
            cx.out.push(Event::Activate(row.id.clone()));
        }
        return;
    }
    if let Control::Strip { oldest, at, value, .. } = &row.control {
        time(cx, ui, row, r, &resp, hit, (oldest, *at, value));
        return;
    }
    let value = value_of(row);
    let quiet = look(grid::TEXT, Face::Regular, dim(hit.focused));
    let name_base = r.top() + 22.0 * s;
    let square = if row.changed.is_some() { (8.0 + grid::SQUARE) * s } else { 0.0 };
    let room = Some(r.right() - x - 8.0 * s - square);
    let (_, end) = pen.text(&row.name, quiet, At::Left, x, name_base, room, Role::Name, r);
    if row.changed.is_some() {
        pen.square(end + square, r.top() + 16.0 * s);
    }
    // The arrows stand beside the name; beside the value where the name
    // is too long for that.
    let low = end + square + 4.0 * s > r.right() - ARROWS_W * s;
    let arrows_y = r.top() + if low { 39.0 } else { 15.0 } * s;
    // (Not `pen::OFF`, which the panel over white would leave unreadable.)
    let ink = if off { pen::TEXT_DIM } else { pen::TEXT };
    let face = if off { Face::Regular } else { Face::Semi };
    let room = Some(r.right() - x - if low { ARROWS_W } else { 8.0 } * s);
    pen.text(&value, look(grid::TEXT + 1.0, face, ink), At::Left, x, value_base, room, Role::Value, r);
    let cell = log::Row {
        id: row.id.clone(),
        kind: "cell",
        rect: r,
        name_left: x,
        name_right: end,
        name_baseline: name_base,
        value_start: x,
        value_end: r.right() - 8.0 * s,
        value_baseline: Some(value_base),
        mark_start: None,
        mark_end: None,
    };
    if cfg!(test) {
        pen.log.rows.push(cell);
    }
    if off {
        return;
    }
    if let Control::Slider(sl) = &row.control {
        let part = ((sl.value - sl.min) / (sl.max - sl.min).max(f32::EPSILON)).clamp(0.0, 1.0);
        let level = Rect::from_min_max(pos2(x, r.bottom() - 7.0 * s), pos2(r.right() - 12.0 * s, r.bottom() - 4.0 * s));
        pen.fill(level, 1.5, Color32::from_rgb(36, 39, 44));
        let filled = Rect::from_min_size(level.min, vec2(level.width() * part, level.height()));
        pen.fill(filled, 1.5, Color32::from_rgb(223, 229, 240));
    }
    if hit.focused || resp.hovered() {
        pen.arrow_upright(r.right() - 16.0 * s, arrows_y - 5.0 * s, true, pen::CYAN);
        pen.arrow_upright(r.right() - 16.0 * s, arrows_y + 5.0 * s, false, pen::CYAN);
    }
    let mut d = hit.steps;
    // The mouse: an arrow acts when pressed, then repeats while held.
    let zone = |p: egui::Pos2| {
        let inside = p.x >= r.right() - ARROWS_W * s && (p.y - arrows_y).abs() <= ARROWS_H / 2.0 * s;
        match inside {
            true if p.y < arrows_y => 1,
            true => -1,
            false => 0,
        }
    };
    let was_held = cx.st.hold.as_ref().is_some_and(|h| h.0 == row.id);
    let down = resp.is_pointer_button_down_on().then(|| resp.interact_pointer_pos()).flatten();
    if let Some(dir) = down.map(zone).filter(|d| *d != 0 && cx.takes(false)) {
        let t = ui.input(|i| i.pointer.press_start_time().map_or(0.0, |at| i.time - at));
        let k = if t < 0.4 { -1 } else { ((t - 0.4) / 0.07) as i64 };
        // (The cell being set is the focused one.)
        cx.st.focus.focus_to(resp.id);
        match cx.st.hold.clone() {
            Some((id, n)) if id == row.id => {
                if k > n {
                    d += dir;
                    cx.st.hold = Some((id, k));
                }
            }
            _ => {
                d += dir;
                cx.st.hold = Some((row.id.clone(), -1));
            }
        }
        ui.ctx().request_repaint();
    } else if was_held {
        cx.st.hold = None;
    }
    let clicked = hit.clicked.filter(|_| !was_held);
    if let Some(p) = clicked {
        d += zone(p);
    }
    // Elsewhere a click only focuses; on the focused cell it does what A
    // does to a list or a switch.
    let again = was && clicked.is_some_and(|p| zone(p) == 0);
    let list = matches!(row.control, Control::List { .. });
    let switch = matches!(row.control, Control::Switch { .. });
    if list && (accepted || again) {
        cx.open(Open { row: row.id.clone(), options: false });
        return;
    }
    // A steps a short value round; a switch flips.
    let round = accepted || switch && again;
    let id = row.id.clone();
    let mut index = |at: usize, n: usize| {
        let to = if round && n > 0 { (at + 1) % n } else { rows::step(at, d, n, true) };
        if to != at {
            cx.out.push(Event::Set(id.clone(), Value::Index(to)));
        }
    };
    if d == 0 && !round {
        return;
    }
    match &row.control {
        Control::Stepper { choices, at } | Control::List { choices, at } => index(*at, choices.len()),
        Control::Switch { at, .. } => index(*at, 2),
        Control::Presets { cards, at } => index(*at, cards.len()),
        Control::Slider(sl) => {
            let to = rows::quantize(sl.value + if round { 1.0 } else { d as f32 } * sl.step, sl);
            if to != sl.value {
                cx.out.push(Event::Set(id, Value::Number(to)));
            }
        }
        _ => {}
    }
}

/// The time strip: the oldest frame kept, the one shown, and live.
fn time(
    cx: &mut Cx,
    ui: &mut Ui,
    row: &Row,
    r: Rect,
    resp: &egui::Response,
    hit: Hit,
    (oldest, at, value): (&str, f32, &str),
) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let l = look(grid::TEXT, Face::Regular, dim(hit.focused));
    let (x0, x1) = (r.left() + 14.0 * s, r.right() - 14.0 * s);
    let base = r.top() + 20.0 * s;
    pen.text(oldest, l, At::Left, x0, base, None, Role::Other, r);
    let now = look(17.0, Face::Semi, pen::TEXT);
    pen.text(value, now, At::Centre, (x0 + x1) / 2.0, base, None, Role::Value, r);
    pen.text("Live", l, At::Right, x1, base, None, Role::Other, r);
    let bar = Rect::from_min_max(pos2(x0, r.top() + 29.0 * s), pos2(x1, r.bottom() - 6.0 * s));
    let n = 20;
    let seg = (bar.width() - 3.0 * s * (n - 1) as f32) / n as f32;
    let lit = ((at * n as f32) as usize).min(n - 1);
    for i in 0..n {
        let x = bar.left() + i as f32 * (seg + 3.0 * s);
        let ink = if i == lit { pen::CYAN } else { pen::white(36 + (i % 4) as u8 * 10) };
        pen.fill(Rect::from_min_size(pos2(x, bar.top()), vec2(seg, bar.height())), 3.0, ink);
    }
    for _ in 0..hit.steps.abs() {
        cx.out.push(Event::Set(row.id.clone(), Value::Index(if hit.steps < 0 { 0 } else { 2 })));
    }
    if resp.is_pointer_button_down_on() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let f = ((p.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
            cx.out.push(Event::Set(row.id.clone(), Value::Number(f)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How light a colour is, as WCAG measures it.
    fn luminance([r, g, b]: [f32; 3]) -> f32 {
        let lin = |c: f32| {
            let c = c / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    /// `c` over `under`, as egui blends (premultiplied, display values).
    fn over(c: Color32, under: [f32; 3]) -> [f32; 3] {
        let through = 1.0 - f32::from(c.a()) / 255.0;
        let top = [c.r(), c.g(), c.b()];
        std::array::from_fn(|i| f32::from(top[i]) + under[i] * through)
    }

    /// The contrast of `ink` on `layers` over a white picture, the worst
    /// there is for light text on a see-through panel.
    fn over_white(ink: Color32, layers: &[Color32]) -> f32 {
        let ground = layers.iter().fold([255.0; 3], |under, c| over(*c, under));
        let (a, b) = (luminance(over(ink, ground)), luminance(ground));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Over white, the dock's text reads at 4.5:1 or better, and its symbols
    /// and the reason a cell is off at 3:1: on the panel, on a cell, under
    /// the pointer and focused; and so do the hint bar and Compare's labels.
    #[test]
    fn the_dock_reads_over_a_white_picture() {
        let text = |name: &str, ink, layers: &[Color32], least: f32| {
            let got = over_white(ink, layers);
            assert!(got >= least, "{name}: {got:.2}, wanted {least}");
        };
        let (cell, hover) = (pen::white(CELL), pen::white(CELL_HOVER));
        // The panel itself: tabs, the scope or Undo, the help line.
        for ink in [pen::TEXT, pen::TEXT_2, dim(false)] {
            text("panel", ink, &[FILL], 4.5);
        }
        text("focus ring", pen::CYAN, &[FILL], 3.0);
        // A cell not focused: name, value, the pattern's caption.
        for ground in [cell, hover] {
            for ink in [pen::TEXT, dim(false)] {
                text("cell", ink, &[FILL, ground], 4.5);
            }
        }
        // The focused one: and its arrows, ring and level.
        for ground in [cell, hover] {
            let under = [FILL, ground, pen::focus_fill()];
            for ink in [pen::TEXT, dim(true)] {
                text("focused cell", ink, &under, 4.5);
            }
            for ink in [pen::CYAN, pen::TEXT_DIM] {
                text("focused cell's arrows, or why it is off", ink, &under, 3.0);
            }
        }
        for ink in [pen::TEXT, pen::TEXT_2] {
            text("hint bar", ink, &[pen::PANEL], 4.5);
        }
        for ink in [pen::TEXT, crate::theme::CYAN_LIGHT] {
            text("Compare's labels", ink, &[crate::theme::TAG_FILL], 4.5);
        }
    }
}
