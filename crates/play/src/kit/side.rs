//! L1, the side panel: the Esc menu and its short pages, on the right of the
//! paused game.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{look, At, Face, Pen};
use super::spec::{Entry, SidePanel};
use super::{bar, detail, hints, parts, Cx};
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, Rect, Ui, UiBuilder};

/// The room the version line takes at the foot.
const VERSION_H: f32 = 36.0;

/// How a panel full of rows is closed up to need no scrolling: the gaps at
/// the rules first, then those between rows, then the version line goes.
#[derive(Clone, Copy)]
struct Fit {
    block: f32,
    row: f32,
    version: bool,
}

impl Fit {
    /// For `side`'s rows in `height` design points down to the hint bar.
    fn to(self, side: &SidePanel, height: f32) -> Fit {
        // (Cards are a list of their own, which scrolls.)
        if side.blocks.iter().flatten().any(|e| !matches!(e, Entry::Row(_))) {
            return self;
        }
        let rows: usize = side.blocks.iter().map(Vec::len).sum();
        let gaps: usize = side.blocks.iter().map(|b| b.len().saturating_sub(1)).sum();
        let rules = side.blocks.len().saturating_sub(1);
        let need = |f: Fit| rows as f32 * grid::SIDE_ROW_H + gaps as f32 * f.row + rules as f32 * f.block;
        let closer = [Fit { block: 7.0, ..self }, Fit { block: 7.0, row: 2.0, ..self }];
        let full = [self].into_iter().chain(closer).find(|&f| need(f) <= height - VERSION_H);
        full.unwrap_or(Fit { block: 7.0, row: 2.0, version: false })
    }
}

/// The panel on `screen`.
pub fn panel_rect(screen: Rect, s: f32) -> Rect {
    Rect::from_min_max(pos2(screen.right() - grid::SIDE_W * s, screen.top()), screen.max)
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, side: &SidePanel, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    let panel = panel_rect(screen, s);
    // (The panel's ground goes on to the window's edges beside it.)
    let p = crate::stage::ground(ui.painter());
    let under = crate::stage::to_window(ui.ctx(), panel);
    p.add(
        egui::Shadow { offset: [-10, 0], blur: 60, spread: 0, color: crate::look::soft(pal().shade_at(140)) }
            .as_shape(panel, 0.0),
    );
    let _ground = crate::look::on_ground();
    if crate::look::printed() {
        crate::look::page_ground(&p, under);
    } else {
        p.rect_filled(under, 0.0, pal().panel);
    }
    let p = ui.painter();
    // (A printed slip has a heavy edge.)
    let edge = if crate::look::printed() { 3.0 * s } else { 1.0 };
    p.vline(panel.left(), panel.y_range(), egui::Stroke::new(edge, pal().panel_edge));
    // The rows are 10 in from the panel; the headings stand on their names.
    let edge = panel.left() + (grid::SIDE_INSET + grid::SIDE_NAME_PAD) * s;
    let foot = screen.bottom() - grid::HINT_H * s;
    // Where the rows start: under the heading, or under the line below it.
    let mut top = grid::SIDE_ROWS_TOP;
    let mut fit = Fit { block: grid::SIDE_BLOCK_GAP, row: grid::SIDE_ROW_GAP, version: true };
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let room = panel.right() - edge - 16.0 * s;
        let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(&side.game, dim, At::Left, edge, panel.top() + 36.0 * s, Some(room), Role::Other, panel);
        // A title too long for the panel is set smaller before it is cut.
        let mut l = look(24.0, Face::heading(), pal().text);
        if pen.width(&side.heading, l) > room {
            l = look(18.0, Face::heading(), pal().text);
        }
        pen.text(&side.heading, l, At::Left, edge, panel.top() + 70.0 * s, Some(room), Role::Other, panel);
        if !side.lead.is_empty() {
            let at = pos2(edge, panel.top() + 80.0 * s);
            let end = detail::paragraph(&mut pen, &side.lead, dim, at, room, 14, panel, Role::Other);
            top = (end - panel.top()) / s + 8.0;
        }
        fit = fit.to(side, (foot - panel.top()) / s - top);
        if fit.version {
            pen.text(&side.version, dim, At::Left, edge, foot - 14.0 * s, Some(room), Role::Other, panel);
        }
    }
    let area = Rect::from_min_max(
        pos2(panel.left() + (grid::SIDE_INSET - LIST_PAD) * s, panel.top() + (top - LIST_PAD) * s),
        pos2(
            panel.right() - (grid::SIDE_INSET - LIST_PAD) * s,
            foot - (if fit.version { VERSION_H } else { 0.0 } - LIST_PAD).max(0.0) * s,
        ),
    );
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        cx.st.focus.scroll_area("kit-side").show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            cx.st.focus.origin = Some(ui.cursor().min);
            for (i, block) in side.blocks.iter().enumerate() {
                if i > 0 {
                    let gap = parts::take(ui, fit.block * s);
                    let pen = Pen::new(ui, s, cx.log);
                    pen.hline(gap.shrink2(egui::vec2(2.0 * s, 0.0)).x_range(), gap.center().y);
                }
                for (j, entry) in block.iter().enumerate() {
                    if j > 0 {
                        parts::take(ui, fit.row * s);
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
