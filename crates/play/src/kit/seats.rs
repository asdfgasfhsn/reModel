//! The Players page (docs/ui-kit.md, "Seats"): the settings bar, one line
//! under it, a card for each seat where its picture is (one centred, two side
//! by side, three or four two by two with the unused place left empty), one
//! line and one button above the hint bar.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Page, SeatCard, SeatsPage};
use super::{bar, hints, page, parts, rows, Cx};
use crate::look::{pal, printed};
use egui::{pos2, vec2, Color32, Id, Rect, Ui};

/// Seat `i`'s colour: in print one of the look's inks (red, yellow, paper
/// and the navy's tint), its number standing in it too; else `own`.
pub fn seat_ink(i: usize, own: Color32) -> Color32 {
    if !printed() {
        return own;
    }
    let _ground = crate::look::on_ground();
    [pal().block, pal().yellow, pal().text, pal().text_dim][i]
}

/// The button's name, for [`super::Kit::focus`].
pub const GO: &str = "seats-go";

pub(super) fn go_id() -> Id {
    Id::unique("kit-seats-go")
}

/// From a card's edge to its rows, and to its text: a row's name starts
/// where the text above it does.
const INSET: f32 = 4.0;
const PAD: f32 = INSET + grid::NAME_PAD;
/// Between two cards: across, and down in the two-by-two.
const GAP: f32 = 24.0;
const GAP_DOWN: f32 = 14.0;
/// The one seat's card at most; two side by side and four at most this high.
const ONE: (f32, f32) = (820.0, 470.0);
const TWO_H: f32 = 330.0;
const FOUR_H: f32 = 220.0;

/// Where the `n` cards go in `body`: design sizes times `s`. The places of
/// three or four are the players' pictures' (left to right, then down).
fn places(n: usize, body: Rect, span: (f32, f32), centre: f32, s: f32) -> Vec<Rect> {
    let (left, width) = (span.0, span.1 - span.0);
    let half = (width - GAP * s) / 2.0;
    let mid = |h: f32| body.top() + (body.height() - h) / 2.0;
    match n {
        0 => Vec::new(),
        1 => {
            let size = vec2((ONE.0 * s).min(width * 0.74), (ONE.1 * s).min(body.height()));
            vec![Rect::from_min_size(pos2(centre - size.x / 2.0, mid(size.y)), size)]
        }
        2 => {
            let h = (TWO_H * s).min(body.height());
            (0..2)
                .map(|i| Rect::from_min_size(pos2(left + i as f32 * (half + GAP * s), mid(h)), vec2(half, h)))
                .collect()
        }
        _ => {
            let h = (FOUR_H * s).min((body.height() - GAP_DOWN * s) / 2.0);
            let top = mid(h * 2.0 + GAP_DOWN * s);
            (0..n.min(4))
                .map(|i| {
                    let at = pos2(left + (i % 2) as f32 * (half + GAP * s), top + (i / 2) as f32 * (h + GAP_DOWN * s));
                    Rect::from_min_size(at, vec2(half, h))
                })
                .collect()
        }
    }
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, v: &SeatsPage, hint: hints::Bar, full: Rect) {
    let s = cx.s;
    // (Print: on the quiet ground, as the other pages.)
    let _ground = crate::look::on_ground();
    let under = crate::stage::to_window(ui.ctx(), full);
    crate::look::page_ground(&crate::stage::ground(ui.painter()), under);
    let head = Page { heading: "Players".into(), who: v.who.clone(), ..Page::default() };
    let top = full.top() + grid::BAR_H * s;
    page::section_bar(cx, ui, &head, Rect::from_min_max(full.min, pos2(full.right(), top)));
    let (left, right) = grid::frame(full, s);
    let foot = full.bottom() - grid::HINT_H * s;
    cx.foot = foot;
    {
        let mut pen = Pen::new(ui, s, cx.log);
        let l = look(grid::NAME_SIZE, Face::Regular, pal().text_2);
        pen.text(&v.lead, l, At::Left, left, top + 34.0 * s, Some(right - left), Role::Other, full);
    }
    let line = foot - (grid::BUTTON_H + 12.0) * s;
    let body = Rect::from_min_max(pos2(left, top + 52.0 * s), pos2(right, line - 12.0 * s));
    // (The cards' text stands on the frame's edges, as rows' names do.)
    let span = (left - PAD * s, right + PAD * s);
    let n = v.seats.len();
    // The rows of every card on the same lines.
    let lines = v.seats.iter().map(|c| c.rows.len()).max().unwrap_or(0);
    for (i, (card, r)) in v.seats.iter().zip(places(n, body, span, full.center().x, s)).enumerate() {
        // (The one card of a one-player game is no seat among several.)
        let number = (n > 1).then_some(i + 1);
        match n {
            1 | 2 => tall(cx, ui, card, number, r, lines, n == 1),
            _ => wide(cx, ui, card, number, r),
        }
    }
    let w = Pen::new(ui, s, cx.log).width(&v.button, look(grid::TEXT, Face::Semi, pal().text)) + 40.0 * s;
    let at = pos2(right - w, line);
    let (_, go) = parts::button(cx, ui, go_id(), &v.button, at, false, full);
    if go {
        cx.out.push(super::Event::Button(0));
    }
    let mut pen = Pen::new(ui, s, cx.log);
    let l = look(grid::NAME_SIZE, Face::Regular, pal().text_2);
    let base = pen.centre_baseline(line + grid::BUTTON_H * s / 2.0, grid::NAME_SIZE);
    pen.text(&v.status, l, At::Left, left, base, Some(at.x - left - 20.0 * s), Role::Other, full);
    let r = Rect::from_min_max(pos2(full.left(), foot), full.max);
    bar::hint_bar(cx, ui, r, (left, right), hint.hints, &hint.note);
}

/// A card's ground, and the line that says whose it is: the seat's colour as
/// a small square, the place, the player. `head`: how high the line is.
fn header(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, number: Option<usize>, r: Rect, head: f32) {
    let s = cx.s;
    let x = r.left() + PAD * s;
    let edge = r.right() - PAD * s;
    let mut pen = Pen::new(ui, s, cx.log);
    if card.device.is_some() {
        pen.fill(r, grid::RADIUS, pen::white(10));
    }
    pen.outline(r, grid::RADIUS, 1.0, pen::line());
    // (Print's inks sit close: the seat's number is in its square too.)
    let number = number.filter(|_| printed());
    let side = if number.is_some() { 24.0 } else { 12.0 } * s;
    let mid = r.top() + head * s / 2.0;
    let square = Rect::from_min_size(pos2(x, mid - side / 2.0), vec2(side, side));
    pen.fill(square, grid::SMALL, card.colour);
    if let Some(number) = number {
        let l = look(grid::TEXT, Face::Title, pen::on(card.colour));
        let base = pen.centre_baseline(mid, grid::TEXT);
        pen.text(&number.to_string(), l, At::Centre, square.center().x, base, None, Role::Other, square);
    }
    let base = pen.centre_baseline(mid, grid::NAME_SIZE);
    let l = look(grid::NAME_SIZE, Face::heading(), pal().text);
    let room = (edge - square.right()) * 0.66;
    let end = pen.text(&card.place, l, At::Left, square.right() + 10.0 * s, base, Some(room), Role::Name, r).1;
    let l = look(grid::TEXT, Face::Regular, pal().text_dim);
    pen.text(&card.player, l, At::Right, edge, base, Some(edge - end - 14.0 * s), Role::Other, r);
    pen.hline(r.x_range().shrink(PAD * s), r.top() + head * s);
}

/// The largest of `sizes` at which `text` fits `room`.
fn size_for(pen: &mut Pen, text: &str, sizes: &[f32], room: f32) -> f32 {
    sizes
        .iter()
        .copied()
        .find(|&z| pen.width(text, look(z, Face::Semi, pal().text)) <= room)
        .unwrap_or(sizes[sizes.len() - 1])
}

/// The device (or the ask) from `top`, in `room`: its name in one of `sizes`,
/// then what stands under it.
#[allow(clippy::too_many_arguments)]
fn device(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, x: f32, top: f32, room: f32, sizes: &[f32], within: Rect) {
    let s = cx.s;
    let base = {
        let mut pen = Pen::new(ui, s, cx.log);
        let name = card.device.as_ref().map_or(card.ask.0.as_str(), |d| d.name.as_str());
        let size = size_for(&mut pen, name, sizes, room);
        let base = top + size * s;
        pen.text(name, look(size, Face::Semi, pal().text), At::Left, x, base, Some(room), Role::Value, within);
        base
    };
    under_name(cx, ui, card, x, base + 8.0 * s, room, within);
}

/// Under the name, from `top`: the line about it (or the rest of the ask), and
/// whether it is being pressed.
fn under_name(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, x: f32, top: f32, room: f32, within: Rect) {
    let s = cx.s;
    let mut pen = Pen::new(ui, s, cx.log);
    let (line, ink) = match &card.device {
        Some(d) => (d.detail.as_str(), pal().text_2),
        None => (card.ask.1.as_str(), pal().text_dim),
    };
    let base = top + 20.0 * s;
    pen.text(line, look(grid::TEXT, Face::Regular, ink), At::Left, x, base, Some(room), Role::Other, within);
    let Some(d) = &card.device else { return };
    let y = base + 26.0 * s;
    let lamp = Rect::from_min_size(pos2(x, y - 11.0 * s), vec2(12.0 * s, 12.0 * s));
    let (fill, ink) = if d.lit { (pal().accent, pal().text) } else { (pen::white(40), pal().text_dim) };
    pen.fill(lamp, grid::SMALL, fill);
    let l = look(grid::TEXT, Face::Regular, ink);
    let words = if d.lit { &d.pressed.0 } else { &d.pressed.1 };
    pen.text(words, l, At::Left, lamp.right() + 8.0 * s, y, Some(room - 20.0 * s), Role::Other, within);
}

/// One or two seats: the device over the rows, which stand at the foot.
fn tall(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, number: Option<usize>, r: Rect, lines: usize, one: bool) {
    let s = cx.s;
    const HEAD: f32 = 52.0;
    header(cx, ui, card, number, r, HEAD);
    let row_h = Style::Page.height() * s;
    let gap = grid::ROW_GAP * s;
    let rows_h = lines as f32 * (row_h + gap);
    let rows_top = r.bottom() - INSET * s - rows_h;
    let sizes: &[f32] = if one { &[48.0, 40.0, 32.0, 24.0] } else { &[28.0, 24.0, 20.0, 17.0] };
    let (from, to) = (r.top() + HEAD * s, rows_top);
    let content = (sizes[0] + 60.0) * s;
    let top = from + ((to - from - content) / 2.0).max(6.0 * s);
    let x = r.left() + PAD * s;
    let room = r.width() - 2.0 * PAD * s;
    device(cx, ui, card, x, top, room, sizes, r);
    let inner = r.shrink(INSET * s);
    for (i, row) in card.rows.iter().enumerate() {
        let at = pos2(inner.left(), rows_top + i as f32 * (row_h + gap));
        rows::row(cx, ui, row, Style::Page, Rect::from_min_size(at, vec2(inner.width(), row_h)));
    }
}

/// The height of a row in a card of the two-by-two.
const WIDE_ROW: f32 = 38.0;

/// A card of the two-by-two: the device at the left, its name on up to two
/// lines, and the rows stacked at the right with the first on the name's line.
/// Cards stand above each other in any window.
fn wide(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, number: Option<usize>, r: Rect) {
    let s = cx.s;
    const HEAD: f32 = 44.0;
    /// The rows' column.
    const ROWS: f32 = 252.0;
    header(cx, ui, card, number, r, HEAD);
    let x = r.left() + PAD * s;
    let rows_left = r.right() - (ROWS + INSET) * s;
    let room = rows_left - x - 8.0 * s;
    let name = card.device.as_ref().map_or(card.ask.0.as_str(), |d| d.name.as_str());
    // Large on one line, or smaller on two.
    let (size, lines, galley) = {
        let pen = Pen::new(ui, s, cx.log);
        let size = if pen.width(name, look(24.0, Face::Semi, pal().text)) <= room { 24.0 } else { 19.0 };
        let job = pen.job(name, look(size, Face::Semi, pal().text));
        let galley = pen.wrapped(job, room, 2);
        (size, galley.rows.len().max(1), galley)
    };
    let line = galley.size().y / lines as f32;
    // The device's block, and the rows', centred under the header.
    let block = (line * lines as f32 + 52.0 * s).max(2.0 * WIDE_ROW * s);
    let top = r.top() + HEAD * s + ((r.height() - HEAD * s - block) / 2.0).max(6.0 * s);
    {
        let mut pen = Pen::new(ui, s, cx.log);
        pen.put(galley, pos2(x, top), Role::Value, size, r);
    }
    under_name(cx, ui, card, x, top + line * lines as f32, room, r);
    let h = WIDE_ROW * s;
    for (i, row) in card.rows.iter().enumerate() {
        let at = pos2(rows_left, top + line / 2.0 - h / 2.0 + i as f32 * (h + grid::SIDE_ROW_GAP * s));
        rows::row(cx, ui, row, Style::Page, Rect::from_min_size(at, vec2(ROWS * s, h)));
    }
}
