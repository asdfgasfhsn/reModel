//! L1, the side panel: the Esc menu and its short pages, on the right of the
//! paused game.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::SidePanel;
use super::{bar, detail, hints, parts, Cx};
use crate::focus::LIST_PAD;
use egui::{pos2, Color32, Rect, Ui, UiBuilder};

/// The panel on `screen`.
pub fn panel_rect(screen: Rect, s: f32) -> Rect {
    Rect::from_min_max(pos2(screen.right() - grid::SIDE_W * s, screen.top()), screen.max)
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, side: &SidePanel, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    let panel = panel_rect(screen, s);
    let p = ui.painter();
    p.add(
        egui::Shadow { offset: [-10, 0], blur: 60, spread: 0, color: Color32::from_black_alpha(140) }
            .as_shape(panel, 0.0),
    );
    p.rect_filled(panel, 0.0, pen::PANEL);
    p.vline(panel.left(), panel.y_range(), egui::Stroke::new(1.0, pen::EDGE));
    // The rows are 10 in from the panel; the headings stand on their names.
    let edge = panel.left() + (grid::SIDE_INSET + grid::SIDE_NAME_PAD) * s;
    let foot = screen.bottom() - grid::HINT_H * s;
    // Where the rows start: under the heading, or under the line below it.
    let mut top = 80.0;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let room = panel.right() - edge - 16.0 * s;
        let dim = look(grid::TEXT, Face::Regular, pen::TEXT_DIM);
        pen.text(&side.game, dim, At::Left, edge, panel.top() + 36.0 * s, Some(room), Role::Other, panel);
        // A title too long for the panel is set smaller before it is cut.
        let mut l = look(24.0, Face::Bold, pen::TEXT);
        if pen.width(&side.heading, l) > room {
            l = look(18.0, Face::Bold, pen::TEXT);
        }
        pen.text(&side.heading, l, At::Left, edge, panel.top() + 70.0 * s, Some(room), Role::Other, panel);
        if !side.lead.is_empty() {
            let at = pos2(edge, panel.top() + 80.0 * s);
            let end = detail::paragraph(&mut pen, &side.lead, dim, at, room, 14, panel, Role::Other);
            top = (end - panel.top()) / s + 8.0;
        }
        pen.text(&side.version, dim, At::Left, edge, foot - 14.0 * s, Some(room), Role::Other, panel);
    }
    let area = Rect::from_min_max(
        pos2(panel.left() + (grid::SIDE_INSET - LIST_PAD) * s, panel.top() + (top - LIST_PAD) * s),
        pos2(panel.right() - (grid::SIDE_INSET - LIST_PAD) * s, foot - (36.0 - LIST_PAD) * s),
    );
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        cx.st.focus.scroll_area("kit-side").show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            cx.st.focus.origin = Some(ui.cursor().min);
            for (i, block) in side.blocks.iter().enumerate() {
                if i > 0 {
                    let gap = parts::take(ui, 11.0 * s);
                    let pen = Pen::new(ui, s, cx.log);
                    pen.hline(gap.shrink2(egui::vec2(2.0 * s, 0.0)).x_range(), gap.center().y);
                }
                for (j, entry) in block.iter().enumerate() {
                    if j > 0 {
                        parts::take(ui, grid::SIDE_ROW_GAP * s);
                    }
                    parts::entry(cx, ui, entry, Style::Side);
                }
            }
        });
    });
    let r = Rect::from_min_max(pos2(panel.left(), foot), screen.max);
    // Under the names.
    bar::hint_bar(cx, ui, r, (edge, r.right() - 8.0 * s), hint.hints, &hint.note);
}
