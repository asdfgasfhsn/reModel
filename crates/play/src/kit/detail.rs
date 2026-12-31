//! The detail panel and, at 4:3, the lines above the hint bar that stand in
//! for it. Nothing here takes focus.

use super::grid;
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{DeviceInfo, Meters, Page, Preview, Row};
use super::Cx;
use crate::focus::LIST_PAD;
use crate::look::pal;
use egui::{pos2, vec2, Color32, Rect, Ui};

/// The meters' box: height for `n` meters, design points.
pub fn meters_h(n: usize) -> f32 {
    12.0 + grid::TEXT * grid::LINE + 10.0 + n as f32 * 26.0 + 8.0
}

/// How many meters stand in one column at 4:3, before they go two abreast so
/// as to leave the list its room.
const NARROW_METERS: usize = 3;
/// What the list keeps at the least, design points: four rows and a group's
/// heading. Meters nobody is waiting on give way to it.
const LIST_LEAST: f32 = 4.0 * grid::ROW_H + 34.0;

/// The game's picture beside the help at 4:3: its height, and the least worth
/// drawing, design points.
const FOOT_PICTURE: f32 = 200.0;
const FOOT_PICTURE_LEAST: f32 = 120.0;

/// Live meters in a box across `width` from `at`, in `columns` filled row by
/// row; returns the box.
pub(super) fn meters(cx: &mut Cx, ui: &mut Ui, m: &Meters, at: egui::Pos2, width: f32, columns: usize) -> Rect {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let r = Rect::from_min_size(at, vec2(width, meters_h(m.meters.len().div_ceil(columns)) * s));
    pen.outline(r, grid::RADIUS, 1.0, pen::line());
    let x = r.left() + grid::NAME_PAD * s;
    let mut y = r.top() + 12.0 * s;
    let head = look(grid::TEXT, Face::Semi, pal().text_dim);
    let base = r.top() + grid::STEP_TITLE_BASE * s;
    let title = if crate::look::printed() { m.title.clone() } else { m.title.to_uppercase() };
    pen.text(&title, head, At::Left, x, base, Some(width - 32.0 * s), Role::Heading, r);
    if cfg!(test) {
        pen.log.headings.push(x);
    }
    y += (grid::TEXT * grid::LINE + 10.0) * s;
    let label = look(grid::TEXT, Face::Regular, pal().text_2);
    let reading = look(grid::TEXT, Face::Regular, pal().text_dim);
    let longest =
        |pen: &Pen, texts: &mut dyn Iterator<Item = &str>, l| texts.fold(0.0f32, |w, t| w.max(pen.width(t, l)));
    // A column and the space between two.
    let gap = 32.0 * s;
    let col = (width - gap * (columns - 1) as f32) / columns as f32;
    let lw = longest(&pen, &mut m.meters.iter().map(|m| m.label.as_str()), label).min(col * 0.45);
    let rw = longest(&pen, &mut m.meters.iter().map(|m| m.reading.as_str()), reading).min(col * 0.35);
    for (i, meter) in m.meters.iter().enumerate() {
        let left = r.left() + (i % columns) as f32 * (col + gap);
        let x = left + grid::NAME_PAD * s;
        let cy = y + (i / columns) as f32 * 26.0 * s + 10.0 * s;
        let base = pen.centre_baseline(cy, grid::TEXT);
        pen.text(&meter.label, label, At::Left, x, base, Some(lw), Role::Other, r);
        let right = left + col - grid::NAME_PAD * s;
        pen.text(&meter.reading, reading, At::Right, right, base, Some(rw), Role::Other, r);
        let bar = Rect::from_min_max(pos2(x + lw + 12.0 * s, cy - 6.0 * s), pos2(right - rw - 12.0 * s, cy + 6.0 * s));
        pen.fill(bar, 3.0, pen::white(20));
        let ink = if meter.watched { pal().yellow } else { pal().accent };
        let v = meter.value.clamp(-1.0, 1.0);
        let (from, to) = if meter.centred {
            let mid = bar.center().x;
            let end = mid + v * bar.width() / 2.0;
            (mid.min(end), mid.max(end))
        } else {
            (bar.left(), bar.left() + v.max(0.0) * bar.width())
        };
        pen.fill(Rect::from_x_y_ranges(from..=to.max(from + 2.0 * s), bar.y_range()), 0.0, ink);
        if meter.centred {
            pen.p.vline(bar.center().x, bar.y_range(), egui::Stroke::new(1.0, pen::white(128)));
        }
    }
    r
}

/// Sixteen greys, black to white.
pub(super) fn grey_strip(pen: &Pen, r: Rect) {
    for i in 0..16 {
        let w = r.width() / 16.0;
        let cell = Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w + 0.5, r.height()));
        pen.p.rect_filled(cell, 0.0, Color32::from_gray((i * 17) as u8));
    }
}

/// `text` wrapped from `at`; returns the bottom.
#[allow(clippy::too_many_arguments)]
pub(super) fn paragraph(
    pen: &mut Pen,
    text: &str,
    l: pen::Look,
    at: egui::Pos2,
    width: f32,
    rows: usize,
    within: Rect,
    role: Role,
) -> f32 {
    let job = pen.job(text, l);
    let g = pen.wrapped(job, width, rows);
    let h = g.size().y;
    pen.put(g, at, role, l.size, within);
    at.y + h
}

fn device(pen: &mut Pen, d: &DeviceInfo, r: Rect) {
    let s = pen.s;
    pen.outline(r, grid::RADIUS, 1.0, pen::line());
    let x = r.left() + grid::NAME_PAD * s;
    let room = r.width() - (grid::NAME_PAD + grid::VALUE_PAD) * s;
    let grey = d.state.greyed();
    let ink = |c| if grey { pal().text_off } else { c };
    let mut y = r.top() + 10.0 * s;
    let within = r;
    let name = look(17.0, Face::Semi, ink(pal().text));
    y = paragraph(pen, &d.name, name, pos2(x, y), room, 2, within, Role::Other);
    let dim = look(grid::TEXT, Face::Regular, ink(pal().text_dim));
    for text in [&d.kind, &d.used_for].into_iter().filter(|t| !t.is_empty()) {
        y = paragraph(pen, text, dim, pos2(x, y), room, 2, within, Role::Other);
    }
    let mut at = x;
    if d.state.waits() {
        at += pen.attention(x, y + 12.0 * s, 0, within) + 8.0 * s;
    }
    let state = look(grid::TEXT, Face::Regular, ink(pal().text_2));
    paragraph(pen, &d.state.line(), state, pos2(at, y + 1.0 * s), r.right() - 16.0 * s - at, 2, within, Role::Other);
}

/// How tall a detail panel's device box is, design points.
const DEVICE_H: f32 = 132.0;

/// Whether the page's picture is taller than it is wide.
pub(super) fn tall(cx: &Cx, page: &Page) -> bool {
    let picture = page.preview.as_ref().and_then(|p| p.picture).and_then(|p| cx.st.pictures.get(&p));
    picture.is_some_and(|p| p.2 > 0.0 && p.2 < 1.0)
}

/// How much of the picture's height a close-up shows, and where its middle is:
/// below the picture's, where the games have their cars and fighters.
const CLOSE: f32 = 0.42;
const CLOSE_AT: f32 = 0.6;

/// `preview` in `pic`, and what it is under it; returns the bottom.
fn picture_box(
    pen: &mut Pen,
    preview: &Preview,
    picture: Option<(egui::TextureId, Rect, f32)>,
    pic: Rect,
    within: Rect,
) -> f32 {
    let s = pen.s;
    pen.p.rect_filled(pic, 0.0, Color32::BLACK);
    let shape = pic.width() / pic.height();
    if let Some((t, uv, aspect)) = picture {
        let (at, uv) = match aspect {
            a if a > 0.0 && preview.close.is_some() => {
                // (Never wider than the picture.)
                let part = vec2((CLOSE * shape / a).min(1.0), CLOSE);
                (pic, Rect::from_center_size(uv.lerp_inside(vec2(0.5, CLOSE_AT)), uv.size() * part))
            }
            a if a > shape => (Rect::from_center_size(pic.center(), vec2(pic.width(), pic.width() / a)), uv),
            a if a > 0.0 => (Rect::from_center_size(pic.center(), vec2(pic.height() * a, pic.height())), uv),
            _ => (pic, uv),
        };
        pen.p.image(t, at, uv, Color32::WHITE);
    }
    if let Some(sights) = &preview.sights {
        // (Also while the game's picture is on its way.)
        if picture.is_none() {
            grey_strip(pen, pic);
        }
        sights.sample(&pen.p, pic);
    }
    let halves = preview.close.as_ref().filter(|h| !h[1].is_empty());
    if halves.is_some() && picture.is_some() {
        pen.p.vline(pic.center().x, pic.y_range(), egui::Stroke::new((2.0 * s).max(1.0), Color32::WHITE));
    }
    pen.outline(pic, 0.0, 1.0, pen::line());
    let y = pic.bottom() + 6.0 * s;
    let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
    match (&preview.close, halves) {
        (_, Some([left, right])) => {
            let base = y + 15.0 * s;
            let room = pic.width() / 2.0 - 8.0 * s;
            pen.text(left, dim, At::Left, pic.left(), base, Some(room), Role::Other, within);
            pen.text(right, dim, At::Right, pic.right(), base, Some(room), Role::Other, within);
            y + grid::TEXT * grid::LINE * s
        }
        (Some([only, _]), None) => paragraph(pen, only, dim, pos2(pic.left(), y), pic.width(), 1, within, Role::Other),
        _ => paragraph(pen, &preview.caption, dim, pos2(pic.left(), y), pic.width(), 2, within, Role::Other),
    }
}

/// The detail panel in `r`.
pub(super) fn panel(cx: &mut Cx, ui: &mut Ui, page: &Page, row: Option<&Row>, r: Rect) {
    let s = cx.s;
    let mut y = r.top() + 4.0 * s;
    let w = r.width();
    let picture = page.preview.as_ref().and_then(|p| p.picture).and_then(|p| cx.st.pictures.get(&p).copied());
    // A game's settings page: the box in the window's shape, and what it
    // shows said under it.
    if let Some(game) = page.from_game.as_deref() {
        if game.stage {
            let shape = game.window.max(0.5);
            // (The screen is mounted as the game page's window is, its
            // picture in the window's own shape inside the mount.)
            let mount = if game.screen { super::stand::screen_mount(s) } else { 0.0 };
            let tall = ((w - 2.0 * mount) / shape).min((r.height() * 0.62).max(120.0 * s));
            let size = vec2((w - 2.0 * mount).min(tall * shape), tall) + vec2(2.0, 2.0) * mount;
            let at = Rect::from_min_size(pos2(r.left(), y), size);
            if let Some(draw) = &cx.st.figure {
                draw(ui.painter(), at, s);
            }
            if let Some(sights) = &game.sights {
                sights.sample(ui.painter(), at.shrink(mount));
            }
            // (The player composes the screen, and its loading picture, at
            // the box's size.)
            if game.screen {
                ui.data_mut(|d| {
                    d.insert_temp(super::stand::screen_box_id(), at.shrink(mount).size());
                    d.insert_temp(super::front::window_size_id(), at.shrink(mount).size());
                });
            }
            y = at.bottom() + 12.0 * s;
        }
        if !game.caption.is_empty() {
            let mut pen = Pen::new(ui, s, cx.log);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            y = paragraph(&mut pen, &game.caption, dim, pos2(r.left(), y), w, 2, r, Role::Other) + 14.0 * s;
        }
    }
    // A picture of the device comes first, and the help under it.
    if let Some(h) = page.figure {
        let at = Rect::from_min_size(pos2(r.left(), y), vec2(w, h * s)).intersect(r);
        if let Some(draw) = &cx.st.figure {
            draw(ui.painter(), at, s);
        }
        y = at.bottom() + 14.0 * s;
    }
    let stage = page.stage && page.figure.is_none();
    // The stage variant leads with what the devices are doing.
    if stage {
        y = devices_and_meters(cx, ui, page, r, y);
    }
    if let Some(preview) = &page.preview {
        let mut pen = Pen::new(ui, s, cx.log);
        // A tall picture (a cover) is shown tall, the rest in a screen's
        // shape.
        let tall = picture.map(|p| p.2).filter(|a| *a > 0.0 && *a < 1.0);
        let size = match tall {
            Some(a) => {
                let h = (w / a).min(r.bottom() - y - 170.0 * s).max(w * 9.0 / 16.0);
                vec2(h * a, h)
            }
            None => vec2(w, w * 9.0 / 16.0),
        };
        let pic = Rect::from_min_size(pos2(r.left(), y), size);
        cx.st.picture_box = true;
        y = picture_box(&mut pen, preview, picture, pic, r) + 16.0 * s;
    }
    if let Some(row) = row {
        let mut pen = Pen::new(ui, s, cx.log);
        if !row.help.is_empty() {
            let title = look(19.0, Face::heading(), pal().text);
            y = paragraph(&mut pen, &row.name, title, pos2(r.left(), y), w, 2, r, Role::Other) + 6.0 * s;
            let text = look(grid::TEXT, Face::Regular, pal().text_2);
            y = paragraph(&mut pen, &row.help, text, pos2(r.left(), y), w, 4, r, Role::Help) + 12.0 * s;
        }
        if let Some(caption) = &row.pattern {
            let strip = Rect::from_min_size(pos2(r.left(), y), vec2(w, 24.0 * s));
            grey_strip(&pen, strip);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            y = paragraph(&mut pen, caption, dim, pos2(r.left(), strip.bottom() + 6.0 * s), w, 2, r, Role::Other)
                + 16.0 * s;
        }
        if let Some(line) = &row.scope_line {
            let mut x = r.left();
            if row.changed.is_some() {
                x = pen.square(x + grid::SQUARE * s, y + 10.0 * s).right() + 8.0 * s;
            }
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            y = paragraph(&mut pen, line, dim, pos2(x, y), r.right() - x, 3, r, Role::Other) + 16.0 * s;
        }
    }
    if !stage {
        devices_and_meters(cx, ui, page, r, y);
    }
}

/// Meters then device cards, or the other way round on the stage.
fn devices_and_meters(cx: &mut Cx, ui: &mut Ui, page: &Page, r: Rect, mut y: f32) -> f32 {
    let s = cx.s;
    let shown = page.meters.as_ref().filter(|_| !page.meters_folded);
    if !page.stage {
        if let Some(m) = shown {
            y = meters(cx, ui, m, pos2(r.left(), y), r.width(), 1).bottom() + 16.0 * s;
        }
    }
    if !page.devices.is_empty() {
        let mut pen = Pen::new(ui, s, cx.log);
        let gap = 12.0 * s;
        // One card fills the panel.
        let cols = if page.devices.len() < 2 || r.width() < 500.0 * s { 1 } else { 2 };
        let w = (r.width() - gap * (cols - 1) as f32) / cols as f32;
        for (i, d) in page.devices.iter().enumerate() {
            let at = pos2(r.left() + (i % cols) as f32 * (w + gap), y + (i / cols) as f32 * (DEVICE_H * s + gap));
            // (Under a figure not all may fit: none is cut.)
            if at.y + DEVICE_H * s > r.bottom() {
                break;
            }
            device(&mut pen, d, Rect::from_min_size(at, vec2(w, DEVICE_H * s)));
        }
        y += page.devices.len().div_ceil(cols) as f32 * (DEVICE_H * s + gap) + 4.0 * s;
    }
    if page.stage {
        if let Some(m) = shown {
            y = meters(cx, ui, m, pos2(r.left(), y), r.width(), 1).bottom() + 16.0 * s;
        }
    }
    y
}

/// At 4:3: the meters, then two lines of help, above `bottom`, under a list
/// that starts at `list_top`. Returns where it starts.
pub(super) fn narrow_foot(
    cx: &mut Cx,
    ui: &mut Ui,
    page: &Page,
    row: Option<&Row>,
    list: Rect,
    screen: Rect,
    (list_top, bottom): (f32, f32),
) -> f32 {
    let s = cx.s;
    let help = row.filter(|r| !r.help.is_empty());
    let shown = page.meters.as_ref().filter(|_| !page.meters_folded_narrow);
    let columns = shown.map_or(1, |m| if m.meters.len() > NARROW_METERS { 2 } else { 1 });
    let tall = |m: &Meters| (meters_h(m.meters.len().div_ceil(columns)) + 8.0) * s;
    // Always three lines, whatever has focus: the list above must not move
    // as the focus does. Two of help, and what a marked row's square says.
    let line_h = grid::TEXT * grid::LINE * s;
    let help_h = 3.0 * line_h;
    // (By the window's size alone, not by the row with focus: the list must
    // not move as that does.)
    let left = |m: &Meters| bottom - tall(m) - help_h - 24.0 * s - list_top;
    let shown = shown.filter(|m| page.meters_needed || left(m) >= LIST_LEAST * s);
    // A picture of the game stands left of the help, as tall as leaves the
    // list its rows.
    let caption = 6.0 * s + line_h;
    let room = bottom - shown.map_or(0.0, tall) - 20.0 * s - caption - LIST_LEAST * s - list_top;
    let preview = page.preview.as_ref().filter(|p| p.foot && room >= FOOT_PICTURE_LEAST * s);
    let pic_h = room.min(FOOT_PICTURE * s);
    let help_h = if preview.is_some() { help_h.max(pic_h + caption) } else { help_h };
    let top = bottom - shown.map_or(0.0, tall) - help_h - 20.0 * s;
    // On the list's column: the rows' edges, and their names' for the text.
    let edge = LIST_PAD * s;
    let inner = Rect::from_min_max(pos2(list.left() + edge, top), pos2(list.right() - edge, bottom));
    {
        let pen = Pen::new(ui, s, cx.log);
        pen.hline(screen.x_range(), top);
    }
    let mut y = top + 10.0 * s;
    if let Some(m) = shown {
        y = meters(cx, ui, m, pos2(inner.left(), y), inner.width(), columns).bottom() + 8.0 * s;
    }
    let (mut inner, mut rows) = (inner, 2);
    if let Some(p) = preview {
        cx.st.picture_box = true;
        let picture = p.picture.and_then(|p| cx.st.pictures.get(&p).copied());
        let at = pos2(inner.left() + grid::NAME_PAD * s, y);
        let mut pen = Pen::new(ui, s, cx.log);
        let pic = Rect::from_min_size(at, vec2(pic_h * 16.0 / 9.0, pic_h));
        picture_box(&mut pen, p, picture, pic, inner);
        (inner.min.x, rows) = (pic.right() + (24.0 - grid::NAME_PAD) * s, 5);
    }
    if let Some(row) = help {
        let mut pen = Pen::new(ui, s, cx.log);
        let mut job = pen.job(&format!("{}. ", row.name), look(grid::TEXT, Face::Bold, pal().text));
        job.append(&row.help, 0.0, pen.format(look(grid::TEXT, Face::Regular, pal().text_2)));
        let g = pen.wrapped(job, inner.width() - (grid::NAME_PAD + grid::VALUE_PAD) * s, rows);
        let under = y + g.size().y;
        pen.put(g, pos2(inner.left() + grid::NAME_PAD * s, y), Role::Help, grid::TEXT, inner);
        if let Some(line) = &row.scope_line {
            let mut x = inner.left() + grid::NAME_PAD * s;
            let marked = row.changed.is_some();
            // (A row changed here has its square before the line.)
            if marked {
                x = pen.square(x + grid::SQUARE * s, under + line_h / 2.0).right() + 8.0 * s;
            }
            let width = inner.right() - grid::VALUE_PAD * s - x;
            let g = pen.wrapped(pen.job(line, look(grid::TEXT, Face::Regular, pal().text_dim)), width, 1);
            // There is one line for it here: a changed row's is always said,
            // another's only if it is whole, not as a stump.
            if marked || !g.elided {
                pen.put(g, pos2(x, under), Role::Other, grid::TEXT, inner);
            }
        }
    }
    top
}
