//! L4, step by step: the step header, the prompt, up to two columns of
//! blocks, up to three buttons and one note. Over a picture
//! ([`Steps::behind`]) they are a panel along the foot instead.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Behind, Control, Row, StepBlock, Steps, Tab, TextBlock};
use super::state::{Hit, STEP_GUARD};
use super::{bar, detail, hints, parts, rows, Cx, Event, Value};
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui, UiBuilder};

/// The egui id of a step's button.
pub fn button_id(i: usize) -> Id {
    Id::unique(("kit-button", i))
}

/// The egui id of a Text block.
pub fn text_id(id: &str) -> Id {
    Id::unique(("kit-text", id))
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, steps: &Steps, hint: hints::Bar, screen: Rect) {
    if let Some(behind) = &steps.behind {
        return over(cx, ui, steps, behind, hint, screen);
    }
    let s = cx.s;
    crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), screen), 0.0, pal().ground);
    let narrow = cx.narrow;
    let (left, right) = grid::frame(screen, s);
    let top = Rect::from_min_size(screen.min, vec2(screen.width(), grid::BAR_H * s));
    let foot = screen.bottom() - grid::HINT_H * s;
    {
        let x = left;
        let mut pen = Pen::new(ui, s, cx.log);
        pen.hline(top.x_range(), top.bottom() - 0.5);
        let base = pen.centre_baseline(top.center().y, grid::HEADING_SIZE);
        let l = look(grid::HEADING_SIZE, Face::Bold, pal().text);
        let end = pen.text(&steps.heading, l, At::Left, x, base, None, Role::Other, top).1;
        let end = bar::step_header(cx, ui, &steps.steps, steps.at, end + 18.0 * s, top);
        if !narrow {
            let mut pen = Pen::new(ui, s, cx.log);
            let base = pen.centre_baseline(top.center().y, grid::TEXT);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            pen.text(&steps.who, dim, At::Right, right, base, Some(right - end), Role::Other, top);
        }
    }
    // The rows of the columns, as a page's: the frame and their pads.
    let (from, to) = (left - grid::NAME_PAD * s, right + grid::VALUE_PAD * s);
    let width = to - from;
    let pad = (LIST_PAD * s).round();
    let area = Rect::from_min_max(pos2(from - pad, top.bottom()), pos2(to + pad, foot - 4.0 * s));
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        cx.st.focus.scroll_area("kit-steps").tight().on(pal().ground).show(ui, |ui| {
            cx.st.focus.origin = Some(ui.cursor().min);
            body(cx, ui, steps, width)
        });
    });
    let r = Rect::from_min_max(pos2(screen.left(), foot), screen.max);
    bar::hint_bar(cx, ui, r, (left, right), hint.hints, &hint.note);
}

/// Prompt, lead, columns, buttons and note.
fn body(cx: &mut Cx, ui: &mut Ui, steps: &Steps, width: f32) {
    let s = cx.s;
    let narrow = cx.narrow;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let start = ui.cursor().min;
    let left = start.x + ((ui.available_width() - width) / 2.0).max(0.0);
    let mut y = start.y + if narrow { 10.0 } else { 16.0 } * s;
    // All the text stands on one edge, that of the rows' names.
    let edge = left + grid::NAME_PAD * s;
    let text_w = width - (grid::NAME_PAD + grid::VALUE_PAD) * s;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let within = Rect::from_x_y_ranges(left..=left + width, start.y..=f32::MAX);
        let size = if narrow { 23.0 } else { 26.0 };
        let prompt = look(size, Face::Bold, pal().text);
        y = detail::paragraph(&mut pen, &steps.prompt, prompt, pos2(edge, y), text_w, 2, within, Role::Other) + 6.0 * s;
        let lead = look(17.0, Face::Regular, pal().text_2);
        let mut w = text_w.min(720.0 * s);
        let mut x = edge;
        if steps.warn {
            let took = pen.attention(x, y + 11.0 * s, 0, within) + 8.0 * s;
            (x, w) = (x + took, w - took);
        }
        y = detail::paragraph(&mut pen, &steps.lead, lead, pos2(x, y), w, 3, within, Role::Help);
    }
    y += if narrow { 10.0 } else { 18.0 } * s;
    let n = steps.columns.len().max(1);
    let gap = if narrow { 12.0 } else { 28.0 } * s;
    let col = if narrow || n == 1 { width } else { (width - gap) / 2.0 };
    let mut bottom = y;
    for (i, blocks) in steps.columns.iter().enumerate() {
        let (x, top) =
            if narrow { (left, bottom + if i > 0 { gap } else { 0.0 }) } else { (left + i as f32 * (col + gap), y) };
        let r = Rect::from_min_size(pos2(x, top), vec2(col, 4000.0 * s));
        let used = ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (b, block) in blocks.iter().enumerate() {
                // A column's first line stands level with its neighbour's,
                // whether a box's title or a group's heading.
                if b == 0 && matches!(block, StepBlock::Rows(g) if g.title.is_some()) {
                    let above = parts::heading_drop(cx, ui, grid::STEP_TITLE_BASE);
                    parts::take(ui, above * s);
                }
                self::block(cx, ui, block);
                parts::take(ui, if narrow { 8.0 } else { 14.0 } * s);
            }
            ui.min_rect().bottom()
        });
        bottom = bottom.max(used.inner);
    }
    y = bottom + if narrow { 4.0 } else { 8.0 } * s;
    let within = Rect::from_x_y_ranges(left..=left + width, start.y..=f32::MAX);
    let mut x = left;
    let guarded = cx.time - cx.st.step_changed < STEP_GUARD;
    for (i, label) in steps.buttons.iter().enumerate() {
        let off = steps.greyed.contains(&i);
        let ink = if off { pal().text_dim } else { pal().text };
        let at = pos2(x, y);
        let (w, pressed) = if steps.pointer_only {
            parts::pointer_button(cx, ui, button_id(i), label, at, within, ink)
        } else {
            parts::button_in(cx, ui, button_id(i), label, at, false, within, ink)
        };
        x += w + 10.0 * s;
        if pressed && !off && !(guarded && i == 0) {
            cx.out.push(Event::Button(i));
        }
    }
    if !steps.buttons.is_empty() {
        y += (grid::BUTTON_H + 12.0) * s;
    }
    let mut pen = Pen::new(ui, s, cx.log);
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    y = detail::paragraph(&mut pen, &steps.note, dim, pos2(edge, y), text_w, 2, within, Role::Other);
    // What the scroll area has to hold.
    ui.allocate_rect(Rect::from_min_max(start, pos2(start.x + 1.0, y + 8.0 * s)), Sense::hover());
}

fn block(cx: &mut Cx, ui: &mut Ui, block: &StepBlock) {
    let s = cx.s;
    match block {
        StepBlock::Meters(m) => {
            let at = ui.cursor().min;
            let h = detail::meters_h(m.meters.len()) * s;
            let w = ui.available_width();
            parts::take(ui, h);
            detail::meters(cx, ui, m, at, w, 1);
        }
        StepBlock::Rows(group) => {
            if let Some(title) = &group.title {
                // The heading stands on the names below it: flat Info rows
                // and rows that take focus have different ones.
                parts::heading(cx, ui, title, true, Style::Page);
            }
            for entry in &group.entries {
                parts::entry(cx, ui, entry, Style::StepInfo);
            }
        }
        StepBlock::Text(t) => text_block(cx, ui, t),
        StepBlock::Choice(row) => {
            let r = parts::take(ui, CHOICE_H * cx.s);
            choice(cx, ui, row, r.min + vec2(grid::NAME_PAD * cx.s, 0.0));
        }
        StepBlock::Busy(what) => busy(cx, ui, what),
    }
}

/// A side-by-side choice's height, and the least one side is wide.
const CHOICE_H: f32 = 44.0;
const SIDE_LEAST: f32 = 120.0;
/// The panel over a picture stands this far outside the frame's edges and
/// above the hint bar.
const OUT: f32 = 9.0;
const UNDER: f32 = grid::HINT_H + 8.0;
const HEAD_H: f32 = 34.0;
const PROMPT_H: f32 = 34.0;
/// Under the lead: room for a look's focus marks above the choice.
const LEAD_GAP: f32 = 22.0;

/// The panel's height, design points: the same on every step.
fn panel_h(narrow: bool) -> f32 {
    let lead = if narrow { 2.0 } else { 1.0 } * grid::TEXT * grid::LINE;
    HEAD_H + 10.0 + PROMPT_H + lead + LEAD_GAP + CHOICE_H + 12.0
}

/// The steps along the foot of a picture.
fn over(cx: &mut Cx, ui: &mut Ui, steps: &Steps, behind: &Behind, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    let narrow = cx.narrow;
    if let Some(&(texture, uv, _)) = behind.picture.and_then(|p| cx.st.pictures.get(&p)) {
        let window = crate::stage::to_window(ui.ctx(), screen);
        crate::stage::ground(ui.painter()).image(texture, window, uv, egui::Color32::WHITE);
    }
    let (left, right) = grid::frame(screen, s);
    if steps.prompt.is_empty() {
        let foot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - grid::HINT_H * s), screen.max);
        cx.foot_rect = Some(foot);
        return bar::hint_bar(cx, ui, foot, (left, right), hint.hints, &hint.note);
    }
    let bottom = screen.bottom() - UNDER * s;
    let panel = Rect::from_min_max(pos2(left - OUT * s, bottom - panel_h(narrow) * s), pos2(right + OUT * s, bottom));
    let foot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - grid::HINT_H * s), screen.max);
    cx.foot_rect = Some(foot);
    bar::hint_bar(cx, ui, foot, (left, right), hint.hints, &hint.note);
    if let Some(what) = &behind.busy {
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        let w = Pen::new(ui, s, cx.log).width(what, l) + (grid::NAME_PAD + 120.0 + 12.0 + 24.0) * s;
        let middle = pos2(screen.center().x, (screen.top() + panel.top()) / 2.0);
        let plate = Rect::from_center_size(middle, vec2(w, 56.0 * s));
        Pen::new(ui, s, cx.log).fill(plate, grid::RADIUS, pal().deep_at(226));
        ui.scope_builder(UiBuilder::new().max_rect(plate.shrink2(vec2(0.0, 12.0 * s))), |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            busy(cx, ui, what)
        });
    }
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(panel, grid::RADIUS, pal().deep_at(244));
        pen.outline(panel, grid::RADIUS, 1.0, pen::white(31));
    }
    let band = Rect::from_min_max(pos2(left, panel.top()), pos2(right, panel.top() + HEAD_H * s));
    let names: Vec<Tab> = steps.steps.iter().enumerate().map(|(i, n)| Tab::new(&format!("{} {n}", i + 1))).collect();
    let (end, chosen) = bar::tabs(cx, ui, "steps", &names, steps.at, left, band, false);
    if let Some(i) = chosen.filter(|&i| i != steps.at) {
        cx.out.push(Event::Section(i));
    }
    let mut pen = Pen::new(ui, s, cx.log);
    pen.hline(band.x_range(), band.bottom() - 0.5);
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    let base = pen.centre_baseline(band.center().y, grid::TEXT);
    pen.text(&steps.who, dim, At::Right, right, base, Some(right - end), Role::Other, band);
    let size = if narrow { 23.0 } else { 26.0 };
    let prompt = look(size, Face::Bold, pal().text);
    let mut y = band.bottom() + 10.0 * s;
    let within = Rect::from_x_y_ranges(left..=right, y..=panel.bottom());
    detail::paragraph(&mut pen, &steps.prompt, prompt, pos2(left, y), right - left, 1, within, Role::Other);
    y += PROMPT_H * s;
    let lead = look(17.0, Face::Regular, pal().text_2);
    let lines = if narrow { 2 } else { 1 };
    detail::paragraph(&mut pen, &steps.lead, lead, pos2(left, y), right - left, lines, within, Role::Help);
    let top = panel.bottom() - (12.0 + CHOICE_H) * s;
    for block in steps.columns.iter().flatten() {
        if let StepBlock::Choice(row) = block {
            choice(cx, ui, row, pos2(left, top));
        }
    }
    let within = Rect::from_x_y_ranges(left..=right, top..=panel.bottom());
    let mut x = right;
    let guarded = cx.time - cx.st.step_changed < STEP_GUARD;
    for (i, label) in steps.buttons.iter().enumerate() {
        x -= parts::button_width(cx, ui, label);
        let at = pos2(x, top + (CHOICE_H - grid::BUTTON_H) / 2.0 * s);
        let (_, pressed) = parts::pointer_button(cx, ui, button_id(i), label, at, within, pal().text);
        if pressed && !(guarded && i == 0) {
            cx.out.push(Event::Button(i));
        }
        x -= 10.0 * s;
    }
}

/// The names a choice offers, and the chosen one.
fn sides_of(row: &Row) -> (&[String], usize) {
    match &row.control {
        Control::Switch { names, at } => (names, *at),
        Control::Stepper { choices, at } => (choices, *at),
        _ => (&[], 0),
    }
}

/// How wide one side of the choice is.
fn side_width(cx: &mut Cx, ui: &mut Ui, row: &Row) -> f32 {
    let pen = Pen::new(ui, cx.s, cx.log);
    let l = look(grid::TEXT, Face::Semi, pal().text);
    let widest = sides_of(row).0.iter().fold(0.0f32, |w, n| w.max(pen.width(n, l)));
    (widest + 32.0 * cx.s).max(SIDE_LEAST * cx.s)
}

/// How wide the whole choice is.
pub(super) fn choice_width(cx: &mut Cx, ui: &mut Ui, row: &Row) -> f32 {
    side_width(cx, ui, row) * sides_of(row).0.len() as f32 + 4.0 * cx.s
}

/// A row's choices side by side in one box, the chosen one filled.
pub(super) fn choice(cx: &mut Cx, ui: &mut Ui, row: &Row, at: egui::Pos2) {
    let s = cx.s;
    let (names, on) = sides_of(row);
    if names.is_empty() {
        return;
    }
    let l = |c| look(grid::TEXT, Face::Semi, c);
    let side = side_width(cx, ui, row);
    let whole = Rect::from_min_size(at, vec2(side * names.len() as f32 + 4.0 * s, CHOICE_H * s));
    let resp = ui.interact(whole, rows::row_id(&row.id, false), Sense::CLICK);
    let hit = if cx.takes(false) { cx.st.hit(ui, &resp, true, false) } else { Hit::default() };
    let sides = |i: usize| {
        let min = whole.min + vec2(2.0 * s + side * i as f32, 2.0 * s);
        Rect::from_min_size(min, vec2(side, whole.height() - 4.0 * s))
    };
    // (They are all on screen: the ends are ends.)
    let mut to = rows::step(on, hit.steps, names.len(), true);
    if let Some(p) = hit.clicked {
        to = (0..names.len()).find(|&i| p.x < sides(i).right()).unwrap_or(names.len() - 1);
    }
    if to != on {
        cx.out.push(Event::Set(row.id.clone(), Value::Index(to)));
    }
    if hit.accepted && cx.time - cx.st.step_changed >= STEP_GUARD {
        cx.out.push(Event::Activate(row.id.clone()));
    }
    let mut pen = Pen::new(ui, s, cx.log);
    let base = pen.centre_baseline(whole.center().y, grid::TEXT);
    for (i, name) in names.iter().enumerate() {
        let half = sides(i);
        let lit = i == on;
        if lit {
            pen.fill(half, grid::SMALL, pal().text);
        }
        let ink = if lit { pal().ink } else { pal().text_2 };
        pen.text(name, l(ink), At::Centre, half.center().x, base, None, Role::Value, whole);
    }
    pen.outline(whole, grid::RADIUS, 1.0, pen::white(72));
    if hit.focused {
        pen.focus(whole, grid::RADIUS, false);
    }
}

/// Read-only text that scrolls. It takes focus; left and right page it.
fn text_block(cx: &mut Cx, ui: &mut Ui, t: &TextBlock) {
    let s = cx.s;
    let shown = if cx.narrow { grid::TEXT_LINES_NARROW } else { grid::TEXT_LINES };
    let line = grid::TEXT * grid::LINE;
    let r = parts::take(ui, (12.0 + line + 8.0 + shown as f32 * line + 12.0) * s);
    let resp = ui.interact(r, text_id(&t.id), Sense::CLICK);
    let max = t.lines.len().saturating_sub(shown);
    // (Text that is all there has nothing to page: it takes no focus, and the
    // step's button keeps it.)
    let hit = if max > 0 && cx.takes(false) { cx.st.hit(ui, &resp, true, false) } else { Hit::default() };
    let mut at = cx.st.scrolled.get(&t.id).copied().unwrap_or(0) as i64;
    at += (hit.steps * shown as i32) as i64;
    if resp.hovered() {
        // The wheel turns in points: keep what is not yet a line.
        cx.st.wheel -= ui.input(|i| i.smooth_scroll_delta().y) / (line * s);
        let whole = cx.st.wheel.trunc();
        cx.st.wheel -= whole;
        at += whole as i64;
    }
    let at = (at.max(0) as usize).min(max);
    cx.st.scrolled.insert(t.id.clone(), at);
    let mut pen = Pen::new(ui, s, cx.log);
    pen.outline(r, grid::RADIUS, 1.0, pen::line());
    if hit.focused {
        pen.focus(r, grid::RADIUS, false);
    }
    let x = r.left() + grid::NAME_PAD * s;
    let head = look(grid::TEXT, Face::Semi, pal().text_dim);
    // (The column's edge, where the block stands without rows.)
    #[cfg(test)]
    pen.log.headings.push(x);
    pen.text(&t.title.to_uppercase(), head, At::Left, x, r.top() + 28.0 * s, None, Role::Heading, r);
    let top = r.top() + (12.0 + line + 8.0) * s;
    let body = look(grid::TEXT, Face::Regular, pal().text_2);
    for (i, text) in t.lines.iter().skip(at).take(shown).enumerate() {
        let base = top + (i as f32 * line + 16.0) * s;
        pen.text(text, body, At::Left, x, base, Some(r.width() - 40.0 * s), Role::Other, r);
    }
    if max > 0 {
        let track =
            Rect::from_min_max(pos2(r.right() - 12.0 * s, top), pos2(r.right() - 8.0 * s, r.bottom() - 12.0 * s));
        let thumb = track.height() * shown as f32 / t.lines.len() as f32;
        let y = track.top() + (track.height() - thumb) * at as f32 / max as f32;
        pen.fill(Rect::from_min_size(pos2(track.left(), y), vec2(track.width(), thumb)), 2.0, pen::white(56));
    }
}

/// Work that takes over a second: a bar and one line.
fn busy(cx: &mut Cx, ui: &mut Ui, what: &str) {
    let s = cx.s;
    let r = parts::take(ui, 32.0 * s);
    let r = r.with_min_x(r.left() + grid::NAME_PAD * s);
    let t = (cx.time / 1.4).fract() as f32;
    let mut pen = Pen::new(ui, s, cx.log);
    let track = Rect::from_min_size(pos2(r.left(), r.center().y - 3.0 * s), vec2(120.0 * s, 6.0 * s));
    pen.fill(track, 3.0, pen::white(41));
    let w = track.width() * 0.35;
    let from = track.left() - w + t * (track.width() + w);
    let piece = Rect::from_x_y_ranges(from..=from + w, track.y_range()).intersect(track);
    pen.fill(piece, 3.0, pal().text_2);
    let base = pen.centre_baseline(r.center().y, grid::TEXT);
    let l = look(grid::TEXT, Face::Regular, pal().text_2);
    pen.text(what, l, At::Left, track.right() + 12.0 * s, base, None, Role::Other, r);
    ui.ctx().request_repaint();
}
