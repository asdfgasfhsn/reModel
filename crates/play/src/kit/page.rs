//! L2, the settings page: the bar with the section tabs, one column of rows,
//! the detail panel and the hint bar.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{look, At, Face, Pen};
use super::spec::{self, Page, Row};
use super::{bar, detail, hints, marquee, parts, Cx, Event, Source};
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, vec2, Id, Rect, Sense, Ui, UiBuilder};

/// Where the list and the detail panel go across `screen`: the list's column
/// (its rows stand [`LIST_PAD`] inside it) and the panel, both in the frame.
pub fn columns(screen: Rect, s: f32, stage: bool) -> (Rect, Option<Rect>) {
    let w = screen.width() / s;
    let (left, right) = grid::frame(screen, s);
    // (As the scroll area rounds it.)
    let pad = (LIST_PAD * s).round();
    let rows = left - grid::NAME_PAD * s;
    let band = |to: f32| Rect::from_x_y_ranges(rows - pad..=to + pad, screen.y_range());
    if w < grid::NARROW {
        return (band(right + grid::VALUE_PAD * s), None);
    }
    let wide = w >= grid::WIDE;
    // Rows and panel, design points.
    let room = (right - rows) / s;
    let (list, gap) = match (stage, wide) {
        (false, true) => (grid::LIST_W, grid::COLUMN_GAP_WIDE),
        (true, true) => (grid::LIST_W_STAGE_WIDE, grid::COLUMN_GAP_WIDE),
        (true, false) => (grid::LIST_W_STAGE, grid::COLUMN_GAP),
        // Where the two don't fit (16:10), the space between goes first,
        // then the panel narrows, then the rows.
        (false, false) => {
            let gap = (room - grid::LIST_W - grid::DETAIL_W).clamp(grid::COLUMN_GAP_MIN, grid::COLUMN_GAP);
            let panel = (room - grid::LIST_W - gap).clamp(grid::DETAIL_W_MIN, grid::DETAIL_W);
            (room - panel - gap, gap)
        }
    };
    let panel = Rect::from_x_y_ranges(rows + (list + gap) * s..=right, screen.y_range());
    (band(rows + list * s), Some(panel))
}

/// Where the list starts below the sub-tabs, design points from the top.
pub(super) const UNDER_TABS: f32 = grid::BAR_H + 18.0 + grid::SUB_H + 8.0;

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, page: &Page, row: Option<&Row>, hint: hints::Bar, screen: Rect) {
    let s = cx.s;
    // (Print: the page stands on the navy ground, its rows on a slip.)
    let _ground = crate::look::on_ground();
    let mut ground = crate::stage::to_window(ui.ctx(), screen);
    if cx.st.leaving {
        ground.max.y = screen.bottom() - grid::HINT_H * s;
    }
    crate::look::page_ground(&crate::stage::ground(ui.painter()), ground);
    let top = screen.top() + grid::BAR_H * s;
    let foot = screen.bottom() - grid::HINT_H * s;
    let from_game = page.from_game.as_deref();
    let top = match from_game {
        Some(game) => game_bars(cx, ui, page, game, screen),
        None => {
            section_bar(cx, ui, page, Rect::from_min_max(screen.min, pos2(screen.right(), top)));
            top
        }
    };
    let (mut list, mut panel) = match from_game {
        Some(_) => game_columns(screen, s),
        None => columns(screen, s, page.stage),
    };
    // At 4:3 there is no panel, but a tall picture (a cover) still stands
    // beside the rows: what it shows is what they change.
    let beside = panel.is_none() && detail::tall(cx, page);
    if beside {
        let right = grid::frame(screen, s).1;
        let at = right - grid::COVER_W * s;
        list.max.x = at - (grid::COLUMN_GAP_MIN - grid::VALUE_PAD) * s;
        panel = Some(Rect::from_x_y_ranges(at..=right, screen.y_range()));
    }
    let mut y = top + if cx.narrow { 14.0 } else { 18.0 } * s;
    let under_tabs = page.sub_page.is_some() || !page.sub_tabs.is_empty();
    let list_top = y + if under_tabs { (grid::SUB_H + 8.0) * s } else { 0.0 };
    let body_bottom = if cx.narrow && from_game.is_none() {
        detail::narrow_foot(cx, ui, page, row, list, screen, (list_top, foot))
    } else {
        foot
    };
    cx.foot = body_bottom;
    let x = list.x_range();
    let slip = crate::look::sheet();
    // (Filled once the rows are measured: a short page's sheet is short.)
    let paper = slip.is_some().then(|| (ui.painter().add(egui::Shape::Noop), pal().ground, y - 8.0 * s));
    if page.sub_page.is_some() || !page.sub_tabs.is_empty() {
        let line = Rect::from_x_y_ranges(x, y..=y + grid::SUB_H * s);
        sub_line(cx, ui, page, line);
        y = line.bottom() + 8.0 * s;
    }
    let area = Rect::from_x_y_ranges(x, y..=body_bottom - 4.0 * s);
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        let scroll = cx.st.focus.scroll_area("kit-list").tight().on(pal().ground);
        scroll.show(ui, |ui| {
            cx.st.focus.origin = Some(ui.cursor().min);
            // Only the focused row is scrolled to; the rest is the list's.
            parts::groups(cx, ui, &page.groups, Style::Page);
        });
    });
    drop(slip);
    if let Some((shape, colour, top)) = paper {
        let rows = ui.data(|d| d.get_temp::<(f32, f32)>(Id::unique(("remodel-list", "kit-list"))));
        let end = rows.map_or(body_bottom, |(content, _)| area.top() + content + 8.0 * s);
        let r = Rect::from_x_y_ranges(x, top..=end.min(body_bottom - 4.0 * s));
        ui.painter().set(shape, egui::epaint::RectShape::filled(r, 0.0, colour));
    }
    if let Some(panel) = panel {
        let r = Rect::from_x_y_ranges(panel.x_range(), top + 18.0 * s..=foot);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            // (Beside the rows at 4:3, their help stays under them.)
            detail::panel(cx, ui, page, row.filter(|_| !beside), r);
        });
    }
    // (The bar stays where it is while the page slides.)
    if !cx.st.leaving {
        let still = screen.translate(egui::vec2(-cx.st.shift, 0.0));
        let r = Rect::from_min_max(pos2(still.left(), foot), still.max);
        bar::hint_bar(cx, ui, r, grid::frame(still, s), hint.hints, &hint.note);
    }
}

/// The rows' column and the panel of a game's settings page: both at every
/// width, the panel's picture being what the rows change.
pub fn game_columns(screen: Rect, s: f32) -> (Rect, Option<Rect>) {
    let (left, right) = grid::frame(screen, s);
    let pad = (LIST_PAD * s).round();
    let rows = left - grid::NAME_PAD * s;
    let room = (right - rows) / s;
    let list = (room * 0.47).clamp(430.0, grid::LIST_W.max(430.0)).min(room * 0.55);
    let panel = Rect::from_x_y_ranges(rows + (list + grid::COLUMN_GAP_MIN) * s..=right, screen.y_range());
    (Rect::from_x_y_ranges(rows - pad..=rows + list * s + pad, screen.y_range()), Some(panel))
}

/// The header "B Games > NAME > Game settings" and the chapters' tabs under
/// it; returns where the page's body starts.
fn game_bars(cx: &mut Cx, ui: &mut Ui, page: &Page, game: &spec::FromGame, screen: Rect) -> f32 {
    let s = cx.s;
    let back = match cx.st.source {
        Source::Pad => bar::Cap::B,
        Source::Keys => bar::Cap::Key("Esc"),
    };
    if marquee::crumb(cx.log, ui, s, screen, game.logo, (&back, game.home), (&game.game, Some(&page.heading))) {
        cx.out.push(Event::Back);
    }
    let (left, right) = grid::frame(screen, s);
    let under = pos2(screen.left(), screen.top() + (marquee::HEADER_H + 8.0) * s);
    let tabs = Rect::from_min_size(under, vec2(screen.width(), grid::SUB_H * s));
    let (_, chosen) = bar::tabs(cx, ui, "section", &page.sections, page.section, left, tabs, false);
    if let Some(i) = chosen {
        cx.out.push(Event::Section(i));
    }
    let head = Rect::from_min_size(screen.min, vec2(screen.width(), marquee::HEADER_H * s));
    let _band = crate::look::band();
    let mut pen = Pen::new(ui, s, cx.log);
    let l = look(grid::TEXT, Face::Regular, pal().text_dim);
    let base = pen.centre_baseline(head.center().y, grid::TEXT);
    // (Where the path leaves no room for it, it goes unsaid.)
    if !cx.narrow || page.who.len() < 16 {
        pen.text(&page.who, l, At::Right, right, base, None, Role::Other, head);
    }
    tabs.bottom() - 10.0 * s
}

/// The bar: the heading (not at 4:3), the section tabs, whom it applies to.
pub(super) fn section_bar(cx: &mut Cx, ui: &mut Ui, page: &Page, r: Rect) {
    let s = cx.s;
    let (left, right) = grid::frame(r, s);
    let mut x = left;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.hline(r.x_range(), r.bottom() - 0.5);
        // (A page with no sections keeps its heading at 4:3 too; under the
        // Marquee header the plate is the heading.)
        if (!cx.narrow && !cx.under_header) || page.sections.is_empty() {
            let l = look(grid::HEADING_SIZE, Face::heading(), pal().text);
            let base = pen.centre_baseline(r.center().y, grid::HEADING_SIZE);
            x = pen.text(&page.heading, l, At::Left, x, base, None, Role::Other, r).1 + 22.0 * s;
        }
    }
    let (end, chosen) = match page.sections.is_empty() {
        true => (x, None),
        false => bar::tabs(cx, ui, "section", &page.sections, page.section, x, r, false),
    };
    if let Some(i) = chosen {
        cx.out.push(Event::Section(i));
    }
    let mut pen = Pen::new(ui, s, cx.log);
    let room = right - end - 14.0 * s;
    if room > 40.0 * s {
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        let base = pen.centre_baseline(r.center().y, grid::TEXT);
        pen.text(&page.who, l, At::Right, right, base, Some(room), Role::Value, r);
    }
}

/// A sub-page's line: where Back goes, and the sub-tabs.
pub(super) fn sub_line(cx: &mut Cx, ui: &mut Ui, page: &Page, r: Rect) {
    let s = cx.s;
    // The rows' column, and on their names' edge.
    let pad = (LIST_PAD * s).round();
    let r = r.shrink2(vec2(pad, 0.0));
    let mut x = r.left() + grid::NAME_PAD * s;
    {
        let pen = Pen::new(ui, s, cx.log);
        pen.hline(r.x_range(), r.bottom() - 0.5);
    }
    let live = cx.takes(false) && cx.st.listening.is_none();
    if let Some(title) = &page.sub_page {
        let mut pen = Pen::new(ui, s, cx.log);
        let y = r.center().y;
        pen.p.add(egui::Shape::line(
            vec![pos2(x + 6.0 * s, y - 5.5 * s), pos2(x, y), pos2(x + 6.0 * s, y + 5.5 * s)],
            egui::Stroke::new(2.0 * s, pal().text_dim),
        ));
        let base = pen.centre_baseline(y, 17.0);
        let l = look(17.0, Face::Semi, pal().text);
        let end = pen.text(title, l, At::Left, x + 16.0 * s, base, None, Role::Value, r).1;
        let hit = Rect::from_min_size(pos2(x - 8.0 * s, r.top()), vec2(end - x + 16.0 * s, r.height()));
        if ui.interact(hit, Id::unique("kit-back"), Sense::CLICK).clicked() && live {
            cx.out.push(Event::Back);
        }
        x = end + 24.0 * s;
    }
    if !page.sub_tabs.is_empty() {
        let (_, chosen) = bar::tabs(cx, ui, "sub", &page.sub_tabs, page.sub_tab, x, r, true);
        if let Some(i) = chosen {
            cx.out.push(Event::SubTab(i));
        }
    }
}
