//! The one-line text field (egui's, so paste, the caret, Home, End and the
//! arrows work), used by a Text row being typed into and by Search. A long
//! text scrolls to keep the caret, so its tail shows.

use super::log::{self, Role};
use super::pen::{self, look, Face, Pen};
use super::Cx;
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Ui, UiBuilder};

/// The field's egui id for the row or list `owner`.
pub fn field_id(owner: &str) -> Id {
    Id::unique(("kit-field", owner))
}

/// The field from `left`, `width` wide, its text of `size` points on
/// `baseline`; true if `text` changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn field(
    cx: &mut Cx,
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    left: f32,
    baseline: f32,
    width: f32,
    size: f32,
    within: Rect,
) -> bool {
    let font = egui::FontId::new(size * cx.s, egui::FontFamily::Proportional);
    let g = Pen::new(ui, cx.s, cx.log).p.layout_no_wrap("Ag".into(), font.clone(), pal().text);
    let rect = Rect::from_min_size(pos2(left, baseline - pen::first_baseline(&g)), vec2(width, g.size().y));
    // A child that takes no room: the row has its place already.
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    child.set_clip_rect(child.clip_rect().intersect(within));
    if !child.memory(|m| m.has_focus(id)) {
        child.memory_mut(|m| m.request_focus(id));
    }
    let out = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font)
        .text_color(look(size, Face::Regular, pal().text).colour)
        .desired_width(width)
        .show(&mut child);
    if cfg!(test) {
        let g = &out.galley;
        cx.log.texts.push(log::Text {
            text: g.job.text.clone(),
            role: Role::Value,
            size,
            ink: g.mesh_bounds.translate(out.galley_pos.to_vec2()).intersect(out.text_clip_rect),
            within,
            baseline: out.galley_pos.y + pen::first_baseline(g),
            elided: false,
        });
    }
    out.response.changed()
}
