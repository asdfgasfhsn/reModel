//! L4, step by step: the step header, the prompt, up to two columns of
//! blocks, up to three buttons and one note.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{StepBlock, Steps, TextBlock};
use super::state::{Hit, STEP_GUARD};
use super::{bar, detail, hints, parts, Cx, Event};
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
        StepBlock::Busy(what) => busy(cx, ui, what),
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
