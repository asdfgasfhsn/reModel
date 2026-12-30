//! The Players page (docs/ui-kit.md, "Seats"): the settings bar, a line under
//! it, a card for each player (one centred, two side by side, three or four two
//! by two; in a tall window one above another), a row of the devices that are
//! in no card, and over the hint bar either a line or a choice, with the
//! page's button and at most one more.

use super::grid::{self, Style};
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::{Page, SeatCard, SeatDevice, SeatPicture, SeatsPage};
use super::{bar, hints, page, parts, rows, steps, Cx};
use crate::look::{pal, printed};
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Ui};

/// Seat `i`'s colour: in print one of the look's inks (red, yellow, paper
/// and the navy's tint), its number standing in it too; else `own`.
pub fn seat_ink(i: usize, own: Color32) -> Color32 {
    if !printed() {
        return own;
    }
    let _ground = crate::look::on_ground();
    [pal().block, pal().yellow, pal().text, pal().text_dim][i]
}

/// The two buttons' names, for [`super::Kit::focus`].
pub const GO: &str = "seats-go";
pub const SECOND: &str = "seats-second";
/// A click on the page itself: [`super::Event::Activate`] with this.
pub const PAGE: &str = "seats-page";

pub(super) fn go_id() -> Id {
    Id::unique("kit-seats-go")
}

pub(super) fn second_id() -> Id {
    Id::unique("kit-seats-second")
}

/// The narrowest a page is laid out, design points: a window narrower than
/// this for its height (a tall one) is scaled by its width instead.
pub const LEAST_W: f32 = 720.0;
/// Under this wide, the cards stand one above another.
const ONE_COLUMN: f32 = 760.0;

/// From a card's edge to its rows, and to its text: a row's name starts
/// where the text above it does.
const INSET: f32 = 4.0;
const PAD: f32 = INSET + grid::NAME_PAD;
/// Between two cards: across, and down.
const GAP: f32 = 24.0;
const GAP_DOWN: f32 = 14.0;
/// The one card at most this wide.
const ONE_W: f32 = 820.0;
/// The least and most a card is high: alone, one of two, one of more.
const ONE_H: (f32, f32) = (440.0, 500.0);
const TWO_H: (f32, f32) = (330.0, 380.0);
const FOUR_H: (f32, f32) = (176.0, 220.0);
/// A card's header: tall cards and short ones.
const HEAD: f32 = 52.0;
const HEAD_SHORT: f32 = 44.0;
/// A line about a device in a card, and its rows' pitch.
const INFO_H: f32 = 40.0;
const INFO_HEAD_H: f32 = 30.0;
const SHORT_ROW: f32 = 38.0;
/// A device card under the seats, and what stands over the row of them.
const DEVICE_H: f32 = 63.0;
const STRIP_OVER: f32 = 44.0;
/// The most lines a device's name takes there.
const NAME_LINES: usize = 3;
/// One where the window is too low: the name alone.
const BRIEF_H: f32 = 36.0;

/// The same where the rows close up.
fn pitch_low() -> f32 {
    SHORT_ROW + grid::SIDE_ROW_GAP
}

/// The height of a tall card's row and the gap after it.
fn row_pitch() -> f32 {
    grid::ROW_H + grid::ROW_GAP
}

/// How the page's cards stand, which the focus goes by.
#[derive(Clone, Copy, Default)]
pub struct Places {
    pub columns: usize,
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, v: &SeatsPage, hint: hints::Bar, full: Rect) {
    let s = cx.s;
    // (Print: on the quiet ground, as the other pages.)
    let _ground = crate::look::on_ground();
    let under = crate::stage::to_window(ui.ctx(), full);
    crate::look::page_ground(&crate::stage::ground(ui.painter()), under);
    // (Under everything else, which takes its own clicks.)
    if ui.interact(full, Id::unique("kit-seats-page"), Sense::CLICK).clicked() && !cx.covered {
        cx.out.push(super::Event::Activate(PAGE.into()));
    }
    let head = Page { heading: "Players".into(), who: v.who.clone(), ..Page::default() };
    let top = full.top() + grid::BAR_H * s;
    page::section_bar(cx, ui, &head, Rect::from_min_max(full.min, pos2(full.right(), top)));
    let (left, right) = grid::frame(full, s);
    let foot = full.bottom() - grid::HINT_H * s;
    cx.foot = foot;
    let lead_bottom = {
        let mut pen = Pen::new(ui, s, cx.log);
        let l = look(grid::NAME_SIZE, Face::Regular, pal().text_2);
        let job = pen.job(&v.lead, l);
        let g = pen.wrapped(job, right - left, 3);
        let at = pos2(left, top + 34.0 * s - pen::first_baseline(&g));
        let bottom = at.y + g.size().y;
        pen.put(g, at, Role::Help, grid::NAME_SIZE, full);
        bottom
    };
    let line_top = foot_line(cx, ui, v, (left, right), foot, full);
    let body = Rect::from_min_max(pos2(left, lead_bottom + 14.0 * s), pos2(right, line_top - 10.0 * s));
    cards(cx, ui, v, body, full);
    let r = Rect::from_min_max(pos2(full.left(), foot), full.max);
    bar::hint_bar(cx, ui, r, (left, right), hint.hints, &hint.note);
}

/// The foot: the buttons at the right, and at the left the choice (with its
/// name) or a line. Returns its top.
fn foot_line(cx: &mut Cx, ui: &mut Ui, v: &SeatsPage, (left, right): (f32, f32), foot: f32, full: Rect) -> f32 {
    let s = cx.s;
    let line = foot - (grid::BUTTON_H + 12.0) * s;
    let go_w = parts::button_width(cx, ui, &v.button);
    let mut x = right - go_w;
    let second_at = v.second.as_ref().map(|label| {
        x -= parts::button_width(cx, ui, label) + 10.0 * s;
        pos2(x, line)
    });
    let buttons_left = x;
    let mut top = line;
    match &v.keep {
        Some(row) => {
            let l = look(grid::NAME_SIZE, Face::Semi, pal().text);
            let name_w = Pen::new(ui, s, cx.log).width(&row.name, l);
            let wide = name_w + 24.0 * s + steps::choice_width(cx, ui, row);
            // (Where they don't fit beside the buttons, over them; where they
            // don't fit a line at all, the name over the choice.)
            let stacked = left + wide > right;
            if left + wide > buttons_left - 20.0 * s {
                top = line - (grid::BUTTON_H + 10.0) * s;
            }
            let choice_top = top;
            if stacked {
                top -= 32.0 * s;
            }
            let mut pen = Pen::new(ui, s, cx.log);
            let mid = top + if stacked { 16.0 } else { grid::BUTTON_H / 2.0 } * s;
            let base = pen.centre_baseline(mid, grid::NAME_SIZE);
            pen.text(&row.name, l, At::Left, left, base, None, Role::Name, full);
            let x = if stacked { left } else { left + name_w + 24.0 * s };
            steps::choice(cx, ui, row, pos2(x, choice_top));
        }
        None => {
            let mut pen = Pen::new(ui, s, cx.log);
            let l = look(grid::NAME_SIZE, Face::Regular, pal().text_2);
            let room = buttons_left - left - 20.0 * s;
            let job = pen.job(&v.status, l);
            let g = pen.wrapped(job, room, 2);
            let at = pos2(left, line + (grid::BUTTON_H * s - g.size().y) / 2.0);
            pen.put(g, at, Role::Help, grid::NAME_SIZE, full);
        }
    }
    if let (Some(label), Some(at)) = (&v.second, second_at) {
        if parts::button(cx, ui, second_id(), label, at, false, full).1 {
            cx.out.push(super::Event::Button(1));
        }
    }
    if parts::button(cx, ui, go_id(), &v.button, pos2(right - go_w, line), false, full).1 {
        cx.out.push(super::Event::Button(0));
    }
    top
}

/// The seats' cards and the devices under them, centred in `body`.
fn cards(cx: &mut Cx, ui: &mut Ui, v: &SeatsPage, body: Rect, full: Rect) {
    let s = cx.s;
    let n = v.seats.len();
    if n == 0 {
        return;
    }
    let columns = if n == 1 || full.width() / s < ONE_COLUMN { 1 } else { 2 };
    cx.st.seat_places = Places { columns };
    let short = n > 2;
    // (The cards' text stands on the frame's edges, as rows' names do.)
    let (from, to) = (body.left() - PAD * s, body.right() + PAD * s);
    let width = match (n, columns) {
        (_, 2) => (to - from - GAP * s) / 2.0,
        (1, _) if full.width() / s >= ONE_COLUMN => (ONE_W * s).min((to - from) * 0.74).max(560.0 * s),
        _ => to - from,
    };
    let per = strip_per_row(full.width() / s);
    let rows_n = n.div_ceil(columns);
    let gaps = (rows_n - 1) as f32 * GAP_DOWN * s;
    let sh = shared(cx, ui, &v.seats, width, short);
    let (least, most) = match n {
        1 => ONE_H,
        2 => TWO_H,
        _ => FOUR_H,
    };
    let one = n == 1;
    let held = v.seats.iter().map(|c| need(cx, ui, c, &sh, short, one)).fold(0.0, f32::max);
    let want = held.max(least * s).min(most * s);
    // The strip takes a second row and more where the cards don't need it;
    // in a window too low for the cards, its cards are names on a line.
    let mut strip_rows = 1;
    let mut brief = false;
    // The least the cards can be: their words over rows closed up.
    let least_held = v
        .seats
        .iter()
        .map(|c| match &c.device {
            Some(_) if !short => (HEAD + 12.0 + INSET) * s + sh.words(s) + sh.lines as f32 * pitch_low() * s,
            _ => 0.0,
        })
        .fold(0.0, f32::max);
    let strip_h = if v.strip.is_empty() {
        0.0
    } else {
        let one = strip_cards(cx, ui, v, to - from, per).1;
        let spare = body.height() - rows_n as f32 * want - gaps - STRIP_OVER * s - 8.0 * s;
        let fit = ((spare + 12.0 * s) / (one + 12.0 * s)).floor().max(1.0) as usize;
        strip_rows = fit.min(v.strip.len().div_ceil(per));
        brief = (body.height() - STRIP_OVER * s - one - 8.0 * s - gaps) / (rows_n as f32) < least_held;
        if brief {
            strip_rows = 1;
            (STRIP_OVER + BRIEF_H + 8.0) * s
        } else {
            STRIP_OVER * s + strip_rows as f32 * (one + 12.0 * s) - 4.0 * s
        }
    };
    let h = want.min((body.height() - strip_h - gaps) / rows_n as f32);
    let block = rows_n as f32 * h + gaps + strip_h;
    // (Under the line, whatever is spare left below.)
    let top = body.top();
    let left = if columns == 1 { body.center().x - width / 2.0 } else { from };
    for (i, card) in v.seats.iter().enumerate() {
        let at = pos2(left + (i % columns) as f32 * (width + GAP * s), top + (i / columns) as f32 * (h + GAP_DOWN * s));
        let r = Rect::from_min_size(at, vec2(width, h));
        // (The one card of a one-player game is no seat among several.)
        let number = (n > 1).then_some(i + 1);
        if short {
            wide(cx, ui, card, number, r, &sh);
        } else {
            tall(cx, ui, card, number, r, &sh, one);
        }
    }
    if !v.strip.is_empty() {
        strip(cx, ui, v, (from, to), top + block - strip_h, (per, strip_rows, brief));
    }
}

fn strip_per_row(w: f32) -> usize {
    match w {
        w if w >= grid::NARROW => 4,
        w if w >= ONE_COLUMN => 3,
        _ => 2,
    }
}

/// How the devices in no card are laid, `per` a row: one card's width, the
/// height (a name too long for a line has more), and how many one row shows.
fn strip_cards(cx: &mut Cx, ui: &mut Ui, v: &SeatsPage, width: f32, per: usize) -> (f32, f32, usize) {
    let s = cx.s;
    let w = (width - (per - 1) as f32 * 12.0 * s) / per as f32;
    let shown = if v.strip.len() > per { per - 1 } else { v.strip.len() };
    let pen = Pen::new(ui, s, cx.log);
    let lines = |name: &str| {
        let job = pen.job(name, look(17.0, Face::Semi, pal().text));
        pen.wrapped(job, w - (PAD + grid::NAME_PAD) * s, NAME_LINES).rows.len()
    };
    let most = v.strip.iter().map(|d| lines(&d.0)).max().unwrap_or(1);
    let h = (DEVICE_H + 22.0 * (most.max(1) - 1) as f32) * s;
    (w, h, shown)
}

/// The devices in no card: a heading, and rows of cards.
fn strip(
    cx: &mut Cx,
    ui: &mut Ui,
    v: &SeatsPage,
    (from, to): (f32, f32),
    top: f32,
    (per, rows, brief): (usize, usize, bool),
) {
    let s = cx.s;
    let (w, tall, _) = strip_cards(cx, ui, v, to - from, per);
    let h = if brief { BRIEF_H * s } else { tall };
    // More than the rows hold: the last card says how many more.
    let more = if v.strip.len() > per * rows { v.strip.len() - (per * rows - 1) } else { 0 };
    let mut pen = Pen::new(ui, s, cx.log);
    let title = if printed() { v.strip_title.clone() } else { v.strip_title.to_uppercase() };
    let face = if printed() { Face::Title } else { Face::Semi };
    let head = Rect::from_min_size(pos2(from, top), vec2(to - from, STRIP_OVER * s));
    let l = look(grid::TEXT, face, pal().text_dim);
    pen.text(&title, l, At::Left, from + PAD * s, top + 32.0 * s, None, Role::Heading, head);
    let shown = v.strip.len() - more;
    let rest = (more > 0).then(|| (format!("And {more} more"), String::new()));
    for (i, (name, state)) in v.strip[..shown].iter().chain(rest.iter()).enumerate() {
        let at =
            pos2(from + (i % per) as f32 * (w + 12.0 * s), top + STRIP_OVER * s + (i / per) as f32 * (h + 12.0 * s));
        let r = Rect::from_min_size(at, vec2(w, h));
        pen.outline(r, grid::RADIUS, 1.0, pen::line());
        let x = r.left() + PAD * s;
        let room = w - (PAD + grid::NAME_PAD) * s;
        let job = pen.job(name, look(17.0, Face::Semi, pal().text));
        if brief {
            let l = look(17.0, Face::Semi, pal().text);
            let name = shortened(&pen, name, l, room);
            let base = pen.centre_baseline(r.center().y, 17.0);
            pen.text(&name, l, At::Left, x, base, None, Role::Name, r);
            continue;
        }
        let g = pen.wrapped(job, room, NAME_LINES);
        let y = if state.is_empty() { r.center().y - g.size().y / 2.0 } else { r.top() + 10.0 * s };
        let under = y + g.size().y + 19.0 * s;
        pen.put(g, pos2(x, y), Role::Name, 17.0, r);
        let l = look(grid::TEXT, Face::Regular, pal().text_dim);
        pen.text(state, l, At::Left, x, under, Some(room), Role::Other, r);
    }
}

/// A card's ground, and the line that says whose it is: the seat's colour as
/// a small square, the player, and the place. `head`: how high the line is.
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
    let end = pen.text(&card.player, l, At::Left, square.right() + 10.0 * s, base, Some(room), Role::Name, r).1;
    let l = look(grid::TEXT, Face::Regular, pal().text_dim);
    pen.text(&card.place, l, At::Right, edge, base, Some(edge - end - 14.0 * s), Role::Other, r);
    pen.hline(r.x_range().shrink(PAD * s), r.top() + head * s);
}

/// The square that is lit while a device is used.
fn lamp(pen: &mut Pen, x: f32, baseline: f32, lit: bool) -> f32 {
    let side = pen.px(12.0);
    let r = Rect::from_min_size(pos2(x, baseline - pen.px(11.0)), vec2(side, side));
    pen.fill(r, grid::SMALL, if lit { pal().accent } else { pen::white(40) });
    r.right()
}

/// A device's picture, fitted into `area`; nothing where a look has none.
fn picture(cx: &mut Cx, ui: &mut Ui, what: SeatPicture, area: Rect, dim: bool) {
    let key = (what, printed());
    let ctx = ui.ctx().clone();
    let found = cx.st.seat_art.iter().find(|a| a.0 == key).map(|a| a.1.clone());
    let texture = found.unwrap_or_else(|| {
        let loaded = what.load().map(|image| ctx.load_texture("seat-art", image, egui::TextureOptions::LINEAR));
        cx.st.seat_art.push((key, loaded.clone()));
        loaded
    });
    if let Some(t) = texture {
        let tint = if dim { Color32::WHITE.gamma_multiply(0.35) } else { Color32::WHITE };
        ui.painter().image(t.id(), what.fit(area), what.uv(), tint);
    }
}

/// How wide and high a card `w` design points wide draws its picture, at most.
fn picture_box(w: f32, one: bool) -> (f32, f32) {
    match () {
        _ if one && w >= 600.0 => (250.0, 160.0),
        _ if w >= 560.0 => (172.0, 118.0),
        _ if w >= 380.0 => (128.0, 92.0),
        _ => (0.0, 0.0),
    }
}

/// What the cards of a page share, so that all are laid out alike whatever
/// their names' lengths. Screen points.
#[derive(Clone, Copy)]
struct Shared {
    /// The devices' names: their size, and the height of the longest.
    size: f32,
    name_h: f32,
    detail_h: f32,
    /// The words' width, and the picture's box beside them (0: none).
    room: f32,
    picture: (f32, f32),
    /// The line about the game, and the rows: how many, and their column
    /// (cards of three or four).
    about_h: f32,
    lines: usize,
    column: f32,
}

impl Shared {
    /// The name, the detail and the lamp, one under another.
    fn words(&self, s: f32) -> f32 {
        self.name_h + self.detail_h + 33.0 * s
    }
}

/// How high `text` stands in `room`.
fn height_of(pen: &Pen, text: &str, size: f32, room: f32, rows: usize) -> f32 {
    let face = if size > grid::TEXT { Face::Semi } else { Face::Regular };
    let job = pen.job(text, look(size, face, pal().text));
    pen.wrapped(job, room, rows).size().y
}

/// The largest of `sizes` that holds `text` on one line, else the smallest.
fn size_for(pen: &Pen, text: &str, sizes: &[f32], room: f32) -> f32 {
    let fits = |z: &f32| pen.width(text, look(*z, Face::Semi, pal().text)) <= room;
    sizes.iter().copied().find(|z| fits(z)).unwrap_or(sizes[sizes.len() - 1])
}

fn sizes_of(one: bool) -> &'static [f32] {
    if one {
        &[40.0, 32.0, 24.0, 20.0]
    } else {
        &[28.0, 24.0, 20.0, 17.0]
    }
}

/// What the cards, `width` wide each, share; `short`: cards of three or four.
fn shared(cx: &mut Cx, ui: &mut Ui, cards: &[SeatCard], width: f32, short: bool) -> Shared {
    let s = cx.s;
    let pen = Pen::new(ui, s, cx.log);
    let lines = cards.iter().map(|c| c.rows.len()).max().unwrap_or(0);
    let widest = cards
        .iter()
        .flat_map(|c| &c.rows)
        .fold(0.0f32, |w, row| w.max(pen.width(&row.name, look(grid::TEXT, Face::Semi, pal().text))));
    let column = if short && lines > 0 { (widest + 2.0 * grid::NAME_PAD * s).max(150.0 * s) } else { 0.0 };
    let names: Vec<&str> = cards.iter().filter_map(|c| c.device.as_ref()).map(|d| d.name.as_str()).collect();
    let pictures = cards.iter().any(|c| c.picture.is_some());
    let (mut picture, sizes): ((f32, f32), &[f32]) = if short {
        ((104.0 * s, 74.0 * s), &[24.0, 19.0])
    } else {
        let (w, h) = picture_box(width / s, cards.len() == 1);
        ((w * s, h * s), sizes_of(cards.len() == 1))
    };
    if !pictures {
        picture = (0.0, 0.0);
    }
    let room_with = |picture: f32| {
        let beside = if picture > 0.0 { picture + if short { 14.0 } else { 12.0 } * s } else { 0.0 };
        let taken = if short { (PAD + INSET + 4.0) * s + column } else { 2.0 * PAD * s };
        width - taken - beside
    };
    // (A short card too narrow for both, a name past three lines beside the
    // picture, gives the words the picture's room.)
    let crowded = |n: &&str| pen.width(n, look(19.0, Face::Semi, pal().text)) > 2.6 * room_with(picture.0);
    if short && (width / s < 540.0 || names.iter().any(crowded)) {
        picture = (0.0, 0.0);
    }
    let room = room_with(picture.0);
    let size = names.iter().map(|n| size_for(&pen, n, sizes, room)).fold(sizes[0], f32::min);
    let name_h = names.iter().map(|n| height_of(&pen, n, size, room, NAME_LINES)).fold(0.0, f32::max);
    let detail = |c: &SeatCard| {
        let d = c.device.as_ref().filter(|d| !d.detail.is_empty())?;
        Some(height_of(&pen, &d.detail, grid::TEXT, room, 2))
    };
    let detail_h = cards.iter().filter_map(detail).fold(0.0, f32::max);
    let full = width - 2.0 * PAD * s;
    let about_h = cards
        .iter()
        .filter(|c| c.device.is_some() && !c.about.is_empty())
        .map(|c| height_of(&pen, &c.about, grid::TEXT, full, 2))
        .fold(0.0, f32::max);
    Shared { size, name_h, detail_h, room, picture, about_h, lines, column }
}

/// What a card holds, screen points high.
fn need(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, sh: &Shared, short: bool, one: bool) -> f32 {
    let s = cx.s;
    let pen = Pen::new(ui, s, cx.log);
    let ask = |size: f32| {
        height_of(&pen, &card.ask.0, size, sh.room, 2)
            + height_of(&pen, if short { &card.ask.1 } else { &card.about }, grid::TEXT, sh.room, 3)
            + 4.0 * s
    };
    if short {
        let words = if card.device.is_some() { sh.words(s) } else { ask(24.0) };
        let n = card.rows.len() as f32;
        let rows = n * (SHORT_ROW + grid::SIDE_ROW_GAP) * s;
        return (HEAD_SHORT + 8.0 + 8.0) * s + words.max(rows).max(sh.picture.1);
    }
    let heading = if card.info_heading.is_empty() { 0.0 } else { INFO_HEAD_H };
    let info = if card.info.is_empty() { 0.0 } else { (12.0 + heading + card.info.len() as f32 * INFO_H) * s };
    let rows = if card.rows.is_empty() { 0.0 } else { sh.lines as f32 * row_pitch() * s };
    let body = if card.device.is_some() {
        let about = if sh.about_h > 0.0 { sh.about_h + 12.0 * s } else { 0.0 };
        sh.words(s).max(sh.picture.1.min(130.0 * s)) + about
    } else {
        ask(sizes_of(one)[0])
    };
    (HEAD + 12.0 + INSET + 8.0) * s + body + info + rows
}

/// `text` from `top` in `room` at `size`. Returns its bottom.
fn title(pen: &mut Pen, text: &str, size: f32, ink: Color32, (x, top, room): (f32, f32, f32), within: Rect) -> f32 {
    let job = pen.job(text, look(size, Face::Semi, ink));
    let g = pen.wrapped(job, room, NAME_LINES);
    let bottom = top + g.size().y;
    pen.put(g, pos2(x, top), Role::Value, size, within);
    bottom
}

/// A dim or plain line or two from `top`. Returns the bottom.
fn words(pen: &mut Pen, text: &str, ink: Color32, (x, top, room): (f32, f32, f32), within: Rect) -> f32 {
    if text.is_empty() {
        return top;
    }
    let job = pen.job(text, look(grid::TEXT, Face::Regular, ink));
    let g = pen.wrapped(job, room, 3);
    let bottom = top + g.size().y;
    pen.put(g, pos2(x, top), Role::Help, grid::TEXT, within);
    bottom
}

/// Whether it is being pressed, in words with its lamp.
fn pressed(pen: &mut Pen, card: &SeatCard, (x, top, room): (f32, f32, f32), within: Rect) {
    let Some(d) = card.device.as_ref().filter(|d| !d.pressed.0.is_empty()) else { return };
    let base = top + pen.px(19.0);
    let after = lamp(pen, x, base, d.lit) + pen.px(8.0);
    let (text, ink) = if d.lit { (&d.pressed.0, pal().text) } else { (&d.pressed.1, pal().text_dim) };
    let l = look(grid::TEXT, Face::Regular, ink);
    pen.text(text, l, At::Left, after, base, Some(x + room - after), Role::Other, within);
}

/// The device's name, its line and its lamp from `top`, on the page's shared
/// lines; a device that has gone has the warning mark for a lamp.
fn device(pen: &mut Pen, d: &SeatDevice, card: &SeatCard, sh: &Shared, (x, top): (f32, f32), within: Rect) {
    let ink = if d.gone { pal().text_dim } else { pal().text };
    title(pen, &d.name, sh.size, ink, (x, top, sh.room), within);
    let y = top + sh.name_h + pen.px(4.0);
    if d.gone {
        let mid = y + pen.px(11.0);
        let after = x + pen.attention(x, mid, 0, within) + pen.px(10.0);
        let base = mid + pen.px(grid::BASELINE);
        let l = look(grid::TEXT, Face::Regular, pal().text);
        pen.text(&d.detail, l, At::Left, after, base, Some(x + sh.room - after), Role::Other, within);
        return;
    }
    words(pen, &d.detail, pal().text_2, (x, y, sh.room), within);
    pressed(pen, card, (x, y + sh.detail_h + pen.px(4.0), sh.room), within);
}

/// `name` cut with an ellipsis to fit `room`, keeping the number that tells
/// two of one model apart.
fn shortened(pen: &Pen, name: &str, l: super::pen::Look, room: f32) -> String {
    if pen.width(name, l) <= room {
        return name.to_string();
    }
    let number = name.rfind(" (").filter(|_| name.ends_with(')'));
    let (head, tail) = name.split_at(number.unwrap_or(name.len()));
    let mut head = head.to_string();
    while !head.is_empty() && pen.width(&format!("{head}\u{2026}{tail}"), l) > room {
        head.pop();
    }
    format!("{}\u{2026}{tail}", head.trim_end())
}

/// The rows of a card, the last with no line under it.
fn card_rows(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, skip: usize, at: impl Fn(usize) -> Rect) {
    for (i, row) in card.rows.iter().skip(skip).enumerate() {
        cx.unruled = i + 1 + skip == card.rows.len();
        rows::row(cx, ui, row, Style::Page, at(i));
    }
    cx.unruled = false;
}

/// A card of one or two: the device and its picture, a line about this game,
/// lines about other devices, and the rows at the foot.
fn tall(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, number: Option<usize>, r: Rect, sh: &Shared, one: bool) {
    let s = cx.s;
    header(cx, ui, card, number, r, HEAD);
    let x = r.left() + PAD * s;
    let room = r.width() - 2.0 * PAD * s;
    let from = r.top() + HEAD * s;
    let top = from + 12.0 * s;
    let about_space = if sh.about_h > 0.0 { sh.about_h + 12.0 * s } else { 0.0 };
    // (In a low card the rows close up, on every card alike.)
    // (Three rows are always closed up: the card is for the device.)
    let low =
        sh.lines > 2 || top + sh.words(s) + about_space + (sh.lines as f32 * row_pitch() + INSET) * s > r.bottom();
    let (row_h, pitch) = if low { (SHORT_ROW, pitch_low()) } else { (grid::ROW_H, row_pitch()) };
    // (A spare row is left out where the words would lie under the rows.)
    let cramped = top + sh.words(s) + (sh.lines as f32 * pitch + INSET) * s > r.bottom();
    let skip = usize::from(card.spare && cramped && card.rows.len() > 1);
    let lines = if card.rows.is_empty() { 0 } else { sh.lines - usize::from(cramped && sh.lines > 1) };
    let rows_top = r.bottom() - INSET * s - lines as f32 * pitch * s;
    // The picture's height, the same on every card: what the rows and the
    // line under it leave.
    let tallest = r.bottom() - INSET * s - sh.lines as f32 * pitch * s - about_space - top - 4.0 * s;
    let (pw, ph) = (sh.picture.0, sh.picture.1.min(tallest));
    let heading = if card.info_heading.is_empty() { 0.0 } else { INFO_HEAD_H } * s;
    // The lines about other devices, and where they begin.
    let (info_top, bottom) = match &card.device {
        Some(d) => {
            if let Some(p) = card.picture.filter(|_| pw > 0.0) {
                let area = Rect::from_min_size(pos2(x + room - pw, top), vec2(pw, ph));
                picture(cx, ui, p, area, d.gone);
            }
            let mut pen = Pen::new(ui, s, cx.log);
            device(&mut pen, d, card, sh, (x, top), r);
            let mut bottom = top + sh.words(s);
            if !card.about.is_empty() {
                let y = top + sh.words(s).max(ph) + 12.0 * s;
                if y + sh.about_h <= rows_top + 2.0 * s {
                    bottom = words(&mut pen, &card.about, pal().text_dim, (x, y, room), r);
                }
            }
            (None, bottom)
        }
        None => {
            let mut pen = Pen::new(ui, s, cx.log);
            let size = sizes_of(one)[0];
            let y = title(&mut pen, &card.ask.0, size, pal().text, (x, top, room), r) + 4.0 * s;
            let bottom = words(&mut pen, &card.about, pal().text_dim, (x, y, room), r);
            (Some(bottom + 12.0 * s), bottom)
        }
    };
    // As many as there is room for, the last of them saying what is left out.
    let least = info_top.unwrap_or(bottom + 8.0 * s);
    let fit = ((rows_top - least - heading) / (INFO_H * s)).floor().max(0.0) as usize;
    let shown = if card.info.len() > fit { fit.saturating_sub(1) } else { card.info.len() };
    let listed = shown + usize::from(shown < card.info.len() && fit > 0);
    // (A filled card's stand on its rows; an empty one's follow its words.)
    let info_top = info_top.unwrap_or(rows_top - heading - listed as f32 * INFO_H * s);
    let inner = r.shrink(INSET * s);
    let mut pen = Pen::new(ui, s, cx.log);
    if listed > 0 {
        if !card.info_heading.is_empty() {
            let title = &card.info_heading;
            let title = if printed() { title.clone() } else { title.to_uppercase() };
            let face = if printed() { Face::Title } else { Face::Semi };
            let l = look(grid::TEXT, face, pal().text_dim);
            pen.text(&title, l, At::Left, x, info_top + 20.0 * s, Some(room), Role::Heading, r);
        }
        for i in 0..listed {
            let y = info_top + heading + i as f32 * INFO_H * s;
            let base = y + INFO_H * s / 2.0 + grid::BASELINE * s;
            if i > 0 {
                pen.hline(inner.x_range(), y);
            }
            let name_look = look(grid::TEXT, Face::Semi, pal().text);
            if i == shown {
                let more = format!("And {} more", card.info.len() - shown);
                pen.text(&more, name_look, At::Left, x, base, Some(room), Role::Name, r);
                continue;
            }
            let line = &card.info[i];
            let l = look(grid::TEXT, Face::Regular, pal().text_dim);
            // The value is kept whole; a long name gives way to it.
            let w = pen.width(&line.value, l);
            let name = shortened(&pen, &line.name, name_look, room - w - 40.0 * s);
            pen.text(&name, name_look, At::Left, x, base, None, Role::Name, r);
            let start = pen.text(&line.value, l, At::Right, r.right() - PAD * s, base, None, Role::Value, r).0;
            if let Some(lit) = line.lit {
                lamp(&mut pen, start - 20.0 * s, base, lit);
            }
        }
    }
    card_rows(cx, ui, card, skip, |i| {
        let at = pos2(inner.left(), rows_top + i as f32 * pitch * s);
        Rect::from_min_size(at, vec2(inner.width(), row_h * s))
    });
}

/// A card of three or four: the picture at the left where it fits, the words,
/// and the rows stacked at the right.
fn wide(cx: &mut Cx, ui: &mut Ui, card: &SeatCard, number: Option<usize>, r: Rect, sh: &Shared) {
    let s = cx.s;
    header(cx, ui, card, number, r, HEAD_SHORT);
    let x = r.left() + PAD * s;
    let top = r.top() + (HEAD_SHORT + 8.0) * s;
    match &card.device {
        Some(d) => {
            let mut left = x;
            let (pw, ph) = sh.picture;
            if pw > 0.0 {
                if let Some(p) = card.picture {
                    picture(cx, ui, p, Rect::from_min_size(pos2(x, top), vec2(pw, ph)), d.gone);
                }
                left += pw + 14.0 * s;
            }
            let mut pen = Pen::new(ui, s, cx.log);
            device(&mut pen, d, card, sh, (left, top), r);
        }
        None => {
            let mut pen = Pen::new(ui, s, cx.log);
            let room = r.width() - (PAD + INSET) * s;
            let y = title(&mut pen, &card.ask.0, 24.0, pal().text, (x, top, room), r) + 4.0 * s;
            words(&mut pen, &card.ask.1, pal().text_dim, (x, y, room), r);
        }
    }
    let h = SHORT_ROW * s;
    let n = card.rows.len() as f32;
    let cramped = top + n * (h + grid::SIDE_ROW_GAP * s) > r.bottom() + grid::SIDE_ROW_GAP * s;
    let skip = usize::from(card.spare && cramped && card.rows.len() > 1);
    card_rows(cx, ui, card, skip, |i| {
        let at = pos2(r.right() - INSET * s - sh.column, top + i as f32 * (h + grid::SIDE_ROW_GAP * s));
        Rect::from_min_size(at, vec2(sh.column, h))
    });
}
