//! The on-screen keyboard: a sheet over the page with the text being typed,
//! the keys and its own hint bar, so that a pad can fill in a Text row
//! ([`super::spec::Row::keyboard`]). A real keyboard types straight into it,
//! and the keys take the mouse and touch.
//!
//! The pad: A types the lit key, B goes back without saving, X deletes, Y is
//! a space, LB capitals, RB the next page of keys, Start is Done. The d-pad
//! and stick move, round at the ends of rows and columns.
//!
//! The old text starts selected: the first letter replaces it and Delete
//! clears it. A first letter, and one after a space, is a capital by itself.

use super::bar::{self, cap, hint_bar, Cap, Hint, Rank};
use super::grid;
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::state::Source;
use super::{over, Cx, Event, Input, Press, Value};
use crate::launcher::Nav;
use crate::look::pal;
use egui::{pos2, vec2, Context, Id, Key, Rect, Sense, Ui};

/// A page of keys: what the key that leads here says, and its four rows.
struct Keys {
    name: &'static str,
    rows: [&'static str; 4],
}

/// Letters; the symbols of an ordinary keyboard and a few more; accented
/// Latin letters. Every one is a single character in either case, is kept by
/// `linknet::sanitize_name` and is drawn by the menu's fonts (tested).
const PAGES: [Keys; 3] = [
    Keys { name: "Letters", rows: ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm-_."] },
    Keys { name: "Symbols", rows: ["!@#$%^&*()", "`~-_=+[]{}", "\\|;:'\",.<>", "/?€£¥§°¡¿·"] },
    Keys {
        name: "Accents", rows: ["àáâãäåæçèé", "êëìíîïñòóô", "õöøœùúûüýÿ", "ßšžłčćřğşő"]
    },
];

/// Keys a row, and the rows: four of characters and the named keys'.
const COLS: usize = 10;
const ROWS: usize = 5;
/// The named keys, each two characters wide.
const NAMED: [Named; 5] = [Named::Capitals, Named::Space, Named::Delete, Named::Page, Named::Done];

/// Sizes, design points.
const KEY_W: f32 = 60.0;
const KEY_H: f32 = 48.0;
const GAP: f32 = 4.0;
const PAD: f32 = 20.0;
const FIELD_H: f32 = 48.0;
const TITLE_SIZE: f32 = 18.0;
const TEXT_SIZE: f32 = 24.0;
const KEY_SIZE: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    Capitals,
    Space,
    Delete,
    Page,
    Done,
}

/// A key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Char(char),
    Named(Named),
}

/// The keyboard while it is up.
#[derive(Clone, Debug)]
pub struct Board {
    /// The Text row it fills in.
    pub row: String,
    pub title: String,
    pub text: String,
    /// The most characters the text holds.
    pub limit: usize,
    /// The old text, to be replaced by the first letter.
    pub selected: bool,
    /// Capitals pressed: the other case than would come by itself.
    pub shift: bool,
    /// Which of [`PAGES`].
    pub page: usize,
    /// The lit key: its row, and the column of ten (kept under a named key,
    /// so that down and up again comes back).
    pub at: (usize, usize),
}

/// `c` in the other case, where that is one character.
fn capital(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

impl Board {
    pub fn new(row: &str, title: &str, value: &str, limit: usize) -> Board {
        Board {
            row: row.into(),
            title: title.into(),
            text: value.into(),
            limit,
            selected: !value.is_empty(),
            shift: false,
            page: 0,
            // ("q".)
            at: (1, 0),
        }
    }

    /// Whether the next letter from the keys is a capital.
    fn upper(&self) -> bool {
        (self.selected || self.text.is_empty() || self.text.ends_with(' ')) != self.shift
    }

    fn cased(&self, c: char) -> char {
        if self.upper() {
            capital(c)
        } else {
            c
        }
    }

    /// Add `c` as it is: no control character, no space at the start or after
    /// another (the name would lose it), nothing past the limit.
    fn put(&mut self, c: char) {
        let space = c.is_whitespace();
        if c.is_control() || space && (self.selected || self.text.is_empty() || self.text.ends_with(' ')) {
            return;
        }
        if std::mem::take(&mut self.selected) {
            self.text.clear();
        }
        if self.text.chars().count() < self.limit {
            self.text.push(if space { ' ' } else { c });
            self.shift = false;
        }
    }

    fn delete(&mut self) {
        if std::mem::take(&mut self.selected) {
            self.text.clear();
        } else {
            self.text.pop();
        }
    }

    fn key(&self, (row, col): (usize, usize)) -> Pressed {
        match PAGES[self.page].rows.get(row) {
            Some(r) => Pressed::Char(r.chars().nth(col).expect("ten a row")),
            None => Pressed::Named(NAMED[col / 2]),
        }
    }

    /// One step, round at the ends.
    fn step(&mut self, dx: isize, dy: isize) {
        let (row, col) = self.at;
        let turn = |at: usize, d: isize, n: usize| (at as isize + d).rem_euclid(n as isize) as usize;
        self.at = match (dx, row == ROWS - 1) {
            (0, _) => (turn(row, dy, ROWS), col),
            (_, false) => (row, turn(col, dx, COLS)),
            (_, true) => (row, turn(col / 2, dx, COLS / 2) * 2 + col % 2),
        };
    }

    /// Press `key`; true: Done.
    fn press(&mut self, key: Pressed) -> bool {
        match key {
            Pressed::Char(c) => self.put(self.cased(c)),
            Pressed::Named(Named::Capitals) => self.shift = !self.shift,
            Pressed::Named(Named::Space) => self.put(' '),
            Pressed::Named(Named::Delete) => self.delete(),
            Pressed::Named(Named::Page) => self.page = (self.page + 1) % PAGES.len(),
            Pressed::Named(Named::Done) => return true,
        }
        false
    }
}

/// Done: what was typed goes to the row. Back: nothing does.
fn close(cx: &mut Cx, keep: bool) {
    let Some(b) = cx.st.board.take() else { return };
    if keep {
        cx.out.push(Event::Set(b.row, Value::Text(b.text.trim_end().to_string())));
    }
}

/// A press of the pad's, or of a hint clicked.
fn act(cx: &mut Cx, press: Press) {
    let Some(b) = cx.st.board.as_mut() else { return };
    match press {
        Press::Up => b.step(0, -1),
        Press::Down => b.step(0, 1),
        Press::Left => b.step(-1, 0),
        Press::Right => b.step(1, 0),
        Press::Accept => {
            if b.press(b.key(b.at)) {
                close(cx, true);
            }
        }
        Press::Back => close(cx, false),
        Press::SaveFor => b.delete(),
        Press::Extra => b.put(' '),
        Press::SectionPrev => b.shift = !b.shift,
        Press::SectionNext => {
            b.press(Pressed::Named(Named::Page));
        }
        Press::Done => close(cx, true),
        _ => {}
    }
}

/// This frame's input, all of it the keyboard's. The pad's presses come as
/// `Nav`s (not through [`Press::from_nav`], where Start is Back); the keys
/// are read from egui, so the caller's are passed over. A real keyboard
/// types, deletes, keeps and leaves; it does not walk the keys.
pub(super) fn input(cx: &mut Cx, ctx: &Context, input: &Input) {
    for press in std::mem::take(&mut cx.st.queued) {
        act(cx, press);
    }
    for &(nav, _) in input.pad.iter().filter(|_| !input.from_keys) {
        cx.st.source = Source::Pad;
        match nav {
            Nav::Start => act(cx, Press::Done),
            Nav::Settings => {}
            nav => act(cx, Press::from_nav(nav)),
        }
    }
    let events = ctx.input(|i| i.events.clone());
    for e in events {
        match e {
            egui::Event::Text(t) | egui::Event::Paste(t) => {
                cx.st.source = Source::Keys;
                if let Some(b) = cx.st.board.as_mut() {
                    t.chars().for_each(|c| b.put(c));
                }
            }
            egui::Event::Key { key, pressed: true, repeat, .. } => {
                cx.st.source = Source::Keys;
                match key {
                    Key::Enter if !repeat => act(cx, Press::Done),
                    Key::Escape if !repeat => act(cx, Press::Back),
                    Key::Backspace | Key::Delete => act(cx, Press::SaveFor),
                    _ => {}
                }
            }
            egui::Event::PointerButton { pressed: true, .. } => cx.st.source = Source::Keys,
            _ => {}
        }
    }
}

/// The bar's entries. LB and RB are on their keys.
fn hints(source: Source) -> Vec<Hint> {
    let one = |press: Press, what: &str, rank| Hint {
        caps: vec![cap(press, source)],
        what: what.into(),
        press: Some(press),
        rank,
    };
    let mut out = Vec::new();
    if source == Source::Pad {
        out.push(one(Press::Accept, "Type", Rank::Normal));
        out.push(one(Press::SaveFor, "Delete", Rank::Normal));
        out.push(one(Press::Extra, "Space", Rank::Normal));
    } else {
        out.push(Hint {
            caps: vec![Cap::Key("Backspace")],
            what: "Delete".into(),
            press: Some(Press::SaveFor),
            rank: Rank::Normal,
        });
    }
    out.push(one(Press::Done, "Done", Rank::Last));
    out.push(one(Press::Back, "Back", Rank::Last));
    out
}

pub(super) fn show(cx: &mut Cx, ui: &mut Ui, screen: Rect) {
    let Some(b) = cx.st.board.clone() else { return };
    let s = cx.s;
    let pad = cx.st.source == Source::Pad;
    over::dim(ui, screen);
    // (What is read lies on paper.)
    let sheet = crate::look::sheet();
    let width = COLS as f32 * KEY_W + (COLS - 1) as f32 * GAP + 2.0 * PAD;
    let title_h = TITLE_SIZE * grid::LINE;
    let height = 16.0 + title_h + 10.0 + FIELD_H + 12.0 + ROWS as f32 * (KEY_H + GAP) - GAP + PAD;
    let room = screen.with_max_y(screen.bottom() - grid::HINT_H * s);
    let r = Rect::from_center_size(room.center(), vec2(width, height) * s);
    // (The sheet itself takes the pointer: nothing under it is clicked.)
    ui.interact(screen, Id::unique("kit-keyboard"), Sense::CLICK);
    let left = r.left() + PAD * s;
    let right = r.right() - PAD * s;
    let field = Rect::from_min_size(pos2(left, r.top() + (16.0 + title_h + 10.0) * s), vec2(right - left, FIELD_H * s));
    {
        let mut pen = Pen::new(ui, s, cx.log);
        over::boxed(&mut pen, r);
        let title = look(TITLE_SIZE, Face::Bold, pal().text);
        let base = pen.centre_baseline(r.top() + (16.0 + title_h / 2.0) * s, TITLE_SIZE);
        pen.text(&b.title, title, At::Left, left, base, Some(right - left), Role::Other, r);
        pen.fill(field, grid::RADIUS, pen::white(15));
        pen.outline(field, grid::RADIUS, 1.0, pal().yellow);
        // (A real keyboard types here: the pad's light is on a key.)
        if !pad {
            pen.focus(field, grid::RADIUS, false);
        }
        let base = pen.centre_baseline(field.center().y, TEXT_SIZE);
        let count = format!("{} of {}", b.text.chars().count(), b.limit);
        let full = !b.selected && b.text.chars().count() >= b.limit;
        let small = look(grid::TEXT, Face::Regular, if full { pal().yellow } else { pal().text_dim });
        let end = pen.text(&count, small, At::Right, field.right() - 12.0 * s, base, None, Role::Value, field).0;
        let x = field.left() + 12.0 * s;
        let l = look(TEXT_SIZE, Face::Semi, pal().text);
        let typed_w = pen.width(&b.text, l);
        if b.selected {
            let marked = Rect::from_min_max(
                pos2(x - 2.0 * s, field.top() + 9.0 * s),
                pos2(x + typed_w.min(end - x - 16.0 * s) + 2.0 * s, field.bottom() - 9.0 * s),
            );
            pen.fill(marked, grid::SMALL, pal().accent.gamma_multiply(0.35));
        }
        let after = pen.text(&b.text, l, At::Left, x, base, Some(end - x - 16.0 * s), Role::Value, field).1;
        if !b.selected {
            let caret = Rect::from_min_size(pos2(after + 2.0 * s, field.top() + 10.0 * s), vec2(2.0 * s, 28.0 * s));
            pen.fill(caret, 0.0, pal().text);
        }
    }
    let top = field.bottom() + 12.0 * s;
    let mut clicked = None;
    for row in 0..ROWS {
        let named = row == ROWS - 1;
        let span = if named { 2 } else { 1 };
        for col in (0..COLS).step_by(span) {
            let w = span as f32 * KEY_W + (span - 1) as f32 * GAP;
            let at = pos2(left + col as f32 * (KEY_W + GAP) * s, top + row as f32 * (KEY_H + GAP) * s);
            let k = Rect::from_min_size(at, vec2(w, KEY_H) * s);
            let resp = ui.interact(k, Id::unique(("kit-key", row, col)), Sense::CLICK);
            let lit = pad && b.at.0 == row && b.at.1 / span == col / span;
            let mut pen = Pen::new(ui, s, cx.log);
            pen.fill(k, grid::RADIUS, pen::white(if resp.hovered() { 36 } else { 15 }));
            if lit {
                pen.focus(k, grid::RADIUS, true);
            }
            // (A printed look's focused key is ink, its letter paper.)
            let _lit = crate::look::lit(lit);
            match b.key((row, col)) {
                Pressed::Char(c) => {
                    let base = pen.centre_baseline(k.center().y, KEY_SIZE);
                    let l = look(KEY_SIZE, Face::Semi, pal().text);
                    let text = b.cased(c).to_string();
                    pen.text(&text, l, At::Centre, k.center().x, base, None, Role::Value, k);
                }
                Pressed::Named(n) => {
                    let (name, button) = match n {
                        Named::Capitals => ("Capitals", bar::cap(Press::SectionPrev, Source::Pad)),
                        Named::Space => ("Space", Cap::Y),
                        Named::Delete => ("Delete", Cap::X),
                        Named::Page => {
                            (PAGES[(b.page + 1) % PAGES.len()].name, bar::cap(Press::SectionNext, Source::Pad))
                        }
                        Named::Done => ("Done", Cap::Key("Start")),
                    };
                    let l = look(grid::TEXT, Face::Semi, pal().text);
                    let text_w = pen.width(name, l);
                    let cap_w = if pad { pen.cap_width(&button) + 6.0 * s } else { 0.0 };
                    let mut x = k.center().x - (cap_w + text_w) / 2.0;
                    if pad {
                        pen.cap(&button, x, k.center().y, k);
                        x += cap_w;
                    }
                    let base = pen.centre_baseline(k.center().y, grid::TEXT);
                    pen.text(name, l, At::Left, x, base, None, Role::Value, k);
                    if n == Named::Capitals && b.shift {
                        let under = Rect::from_min_max(
                            pos2(k.left() + 8.0 * s, k.bottom() - 4.0 * s),
                            pos2(k.right() - 8.0 * s, k.bottom() - 1.0 * s),
                        );
                        pen.fill(under, 0.0, pal().accent);
                    }
                }
            }
            if resp.clicked() {
                clicked = Some((row, col));
            }
        }
    }
    drop(sheet);
    let _ground = crate::look::on_ground();
    let foot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - grid::HINT_H * s), screen.max);
    hint_bar(cx, ui, foot, grid::frame(screen, s), hints(cx.st.source), "");
    // A click or a tap is a press of the key, wherever the light was.
    if let Some(at) = clicked {
        if let Some(b) = cx.st.board.as_mut() {
            b.at = at;
            act(cx, Press::Accept);
        }
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests;
