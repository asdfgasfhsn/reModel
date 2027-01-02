//! A game's settings: its poster at the left and a sheet at the right with
//! its title, chapters and rows, over the game's picture or page. The same
//! [`Page`] as a settings page, which has a [`spec::Sheet`] set. The
//! Controls chapter needs the width of a settings page (its device picture
//! and meters): its sheet covers both columns, laid out as [`page`] has them,
//! and the poster goes.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{self, Page, Row};
use super::{bar, detail, hints, page as settings, parts, poster, Cx, Event};
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, vec2, Rect, Ui, UiBuilder};

/// The poster's width and the sheet's, design points.
const POSTER_W: f32 = 230.0;
const SHEET_W: f32 = 700.0;
/// The narrowest a sheet is before the poster goes.
const SHEET_MIN: f32 = 600.0;
const GAP: f32 = 28.0;
const TOP: f32 = 28.0;
/// A window shorter than this, design points, has a short sheet: it starts
/// higher and its title and facts share a line, for the rows' sake.
const SHORT: f32 = 640.0;
const TOP_SHORT: f32 = 8.0;
const TITLE: f32 = 30.0;
const PAD: f32 = 14.0;

/// Where the poster (if there is room) and the sheet go.
pub(super) fn columns(screen: Rect, s: f32) -> (Option<Rect>, Rect) {
    let (left, right) = grid::frame(screen, s);
    let room = (right - left) / s;
    let poster = (room - SHEET_MIN - GAP).min(POSTER_W);
    let poster = (poster >= 150.0).then_some(poster);
    let sheet = SHEET_W.min(room - poster.map_or(0.0, |w| w + GAP));
    let top = if screen.height() / s < SHORT { TOP_SHORT } else { TOP };
    let y = screen.top() + top * s..=screen.bottom() - (grid::HINT_H + 8.0) * s;
    let sheet_r = Rect::from_x_y_ranges(right - sheet * s..=right, y);
    let poster_r = poster.map(|w| Rect::from_min_size(pos2(left, sheet_r.top()), vec2(w, w * 1.5) * s));
    (poster_r, sheet_r)
}

pub(super) fn show(
    cx: &mut Cx,
    ui: &mut Ui,
    page: &Page,
    game: &spec::Sheet,
    row: Option<&Row>,
    hint: hints::Bar,
    screen: Rect,
) {
    let s = cx.s;
    cx.accent = Some(game.accent);
    // The game behind, dimmed.
    crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), screen), 0.0, pal().shade_at(176));
    let (mut at, mut sheet) = columns(screen, s);
    // The wide sheet: the settings page's own list and panel on it.
    let wide = page.stage.then(|| settings::columns(screen, s, true));
    if wide.is_some() {
        let (left, right) = grid::frame(screen, s);
        at = None;
        sheet = Rect::from_x_y_ranges(left - grid::NAME_PAD * s - PAD * s..=right + PAD * s, sheet.y_range());
    }
    let foot = screen.bottom() - grid::HINT_H * s;
    if let Some(r) = at {
        let mut pen = Pen::new(ui, s, cx.log);
        poster::draw(&mut pen, r, &game.poster);
        if !game.note.is_empty() {
            let l = look(grid::TEXT, Face::Regular, pal().text_2);
            let job = pen.job(&game.note, l);
            let g = pen.wrapped(job, r.width() - 2.0 * PAD * s, 4);
            let under = pos2(r.left(), r.bottom() + 12.0 * s);
            let note = Rect::from_min_size(under, vec2(r.width(), g.size().y + 2.0 * PAD * s));
            pen.fill(note, grid::RADIUS, pal().ground);
            pen.put(g, under + vec2(PAD, PAD) * s, Role::Other, grid::TEXT, note);
        }
    }
    let inner = match wide {
        Some((list, _)) => list,
        None => sheet.shrink2(vec2(PAD * s, 0.0)),
    };
    // One edge for the title, the facts, the tabs and the rows' names: the
    // list draws its rows its own pad inside.
    let text_x = inner.left() + (LIST_PAD + grid::NAME_PAD) * s;
    let mut y = sheet.top() + 16.0 * s;
    let short = screen.height() / s < SHORT;
    let mut banner_up = false;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.fill(sheet, grid::RADIUS, pal().ground);
        let edge = Rect::from_min_size(sheet.min, vec2(sheet.width(), 3.0 * s));
        pen.fill(edge, 0.0, game.accent);
        let x = text_x;
        let room = inner.right() - grid::NAME_PAD * s - text_x;
        let l = look(TITLE, Face::Bold, pal().text);
        let end = pen.text(&game.title, l, At::Left, x, y + TITLE * s, Some(room), Role::Other, sheet).1;
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        if short {
            // Beside the title: the banner where it goes there whole, or
            // the facts.
            let x = end + 16.0 * s;
            let rest = (inner.right() - grid::NAME_PAD * s - x).max(0.0);
            let wide = |t: &str, pen: &mut Pen| {
                let job = pen.job(t, look(grid::TEXT, Face::Regular, pal().text_2));
                pen.wrapped(job, f32::INFINITY, 1).size().x
            };
            let up = !game.banner.is_empty() && wide(&game.banner, &mut pen) <= rest;
            let text = if up { &game.banner } else { &game.facts };
            banner_up = up;
            pen.text(text, l, At::Left, x, y + TITLE * s, Some(rest), Role::Value, sheet);
        } else {
            y += (TITLE + 12.0) * s;
            pen.text(&game.facts, l, At::Left, x, y + grid::TEXT * s, Some(room), Role::Value, sheet);
        }
        y += if short { (TITLE + 12.0) * s } else { (grid::TEXT + 12.0) * s };
    }
    let band = Rect::from_x_y_ranges(inner.x_range(), y..=y + grid::SUB_H * s);
    if let (_, Some(i)) = bar::tabs(cx, ui, "section", &page.sections, page.section, text_x, band, false) {
        cx.out.push(Event::Section(i));
    }
    y = band.bottom() + 6.0 * s;
    if !game.banner.is_empty() && !banner_up {
        let mut pen = Pen::new(ui, s, cx.log);
        let x = text_x;
        let job = pen.job(&game.banner, look(grid::TEXT, Face::Regular, pal().text_2));
        let g = pen.wrapped(job, inner.width() - (3.0 * grid::NAME_PAD) * s, 3);
        let r = Rect::from_min_size(pos2(x, y), vec2(inner.width() - 2.0 * grid::NAME_PAD * s, g.size().y + 16.0 * s));
        pen.fill(r, grid::SMALL, pen::white(12));
        pen.fill(Rect::from_min_size(r.min, vec2(3.0 * s, r.height())), 0.0, game.accent);
        pen.put(g, r.min + vec2(14.0, 8.0) * s, Role::Other, grid::TEXT, r);
        y = r.bottom() + 6.0 * s;
    }
    if page.sub_page.is_some() || !page.sub_tabs.is_empty() {
        let line = Rect::from_x_y_ranges(inner.x_range(), y..=y + grid::SUB_H * s);
        settings::sub_line(cx, ui, page, line);
        y = line.bottom() + 8.0 * s;
    }
    let low = sheet.bottom() - 6.0 * s;
    // The focused row's help stands at the sheet's foot, or beside the list.
    let panel = wide.and_then(|w| w.1);
    let body_bottom = match panel {
        Some(_) => low,
        None => detail::narrow_foot(cx, ui, page, row, inner, sheet, (y, low)),
    };
    cx.foot = body_bottom;
    if let Some(panel) = panel {
        // (Beside the title and the tabs, which are the list's: started under
        // them the device's picture left no room for what stands below it.)
        let r = Rect::from_x_y_ranges(panel.x_range(), sheet.top() + 16.0 * s..=low);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            detail::panel(cx, ui, page, row, r);
        });
    }
    let area = Rect::from_x_y_ranges(inner.x_range(), y..=body_bottom - 4.0 * s);
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        let scroll = cx.st.focus.scroll_area("kit-sheet").tight().on(pal().ground);
        scroll.show(ui, |ui| {
            cx.st.focus.origin = Some(ui.cursor().min);
            parts::groups(cx, ui, &page.groups, Style::Page);
        });
    });
    let r = Rect::from_min_max(pos2(screen.left(), foot), screen.max);
    bar::hint_bar(cx, ui, r, grid::frame(screen, s), hint.hints, &hint.note);
}
