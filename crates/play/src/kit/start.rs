//! L5, the start page: the logo, a heading and a line or two in a narrow
//! centred column, then a few rows or a scan's progress, over the hint bar.
//! For the screens before there are any games.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Progress, StartPage};
use super::{bar, hints, parts, Cx};
use crate::look::pal;
use egui::{pos2, vec2, Color32, Rect, Ui, UiBuilder};

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, page: &StartPage, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), screen), 0.0, pal().ground);
    let top = screen.top();
    let foot = screen.bottom() - grid::HINT_H * s;
    cx.foot = foot;
    let width = (grid::START_W * s).min(screen.width() - 2.0 * grid::FRAME_MARGIN_NARROW * s);
    let left = screen.center().x - width / 2.0;
    // All the text stands on one edge, that of the rows' names.
    let edge = left + grid::NAME_PAD * s;
    let text_w = width - (grid::NAME_PAD + grid::VALUE_PAD) * s;
    let column = Rect::from_x_y_ranges(left..=left + width, top..=foot);
    if let Some(&(texture, uv, aspect)) = page.logo.and_then(|p| cx.st.pictures.get(&p)) {
        let size = vec2(grid::LOGO_H * aspect, grid::LOGO_H) * s;
        let at = Rect::from_center_size(pos2(screen.center().x, top + grid::LOGO_MIDDLE * s), size);
        ui.painter().image(texture, at, uv, Color32::WHITE);
    }
    let mut y = {
        let mut pen = Pen::new(ui, s, cx.log);
        let heading = look(30.0, Face::Bold, pal().text);
        let base = top + grid::START_HEADING_BASE * s;
        pen.text(&page.heading, heading, At::Left, edge, base, Some(text_w), Role::Heading, column);
        let mut job = egui::text::LayoutJob::default();
        for (text, bold) in &page.lead {
            let l = match bold {
                true => look(18.0, Face::Bold, pal().text),
                false => look(18.0, Face::Regular, pal().text_2),
            };
            job.append(text, 0.0, pen.format(l));
        }
        let at = pos2(edge, base + 16.0 * s);
        let g = pen.wrapped(job, text_w, 3);
        let bottom = at.y + g.size().y;
        pen.put(g, at, Role::Help, 18.0, column);
        bottom + 22.0 * s
    };
    if let Some(progress) = &page.progress {
        bar_and_lines(cx, ui, progress, Rect::from_x_y_ranges(edge..=edge + text_w, y..=foot));
        y += 90.0 * s;
    }
    let area = Rect::from_x_y_ranges(column.x_range(), y..=foot);
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        cx.st.focus.origin = Some(ui.cursor().min);
        for entry in &page.rows {
            parts::entry(cx, ui, entry, Style::Page);
        }
    });
    let r = Rect::from_min_max(pos2(screen.left(), foot), screen.max);
    bar::hint_bar(cx, ui, r, grid::frame(screen, s), hint.hints, &hint.note);
}

/// The progress bar, the count under it and the line about what is being done.
fn bar_and_lines(cx: &mut Cx, ui: &mut Ui, p: &Progress, r: Rect) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let track = Rect::from_min_size(r.min, vec2(r.width(), 6.0 * s));
    pen.fill(track, 3.0, pen::white(41));
    let done = track.width() * p.fraction.clamp(0.0, 1.0);
    pen.fill(track.with_max_x(track.left() + done), 3.0, pal().accent);
    let count = look(18.0, Face::Regular, pal().text_2);
    pen.text(&p.count, count, At::Left, r.left(), r.top() + 36.0 * s, Some(r.width()), Role::Value, r);
    let note = look(grid::TEXT, Face::Regular, pal().text_dim);
    pen.text(&p.note, note, At::Left, r.left(), r.top() + 64.0 * s, Some(r.width()), Role::Other, r);
}
