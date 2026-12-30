//! The bars: section tabs, sub-tabs, the step header, key caps and the hint
//! bar.

use super::grid;
use super::log::Role;
use super::pen::{self, look, At, Face, Pen};
use super::spec::Tab;
use super::{Cx, Press, Source};
use crate::look::{pal, printed, variants};
use crate::theme::face_disc;
use egui::{pos2, vec2, Id, Rect, Sense, Stroke, Ui};
use romset::PadButton;

/// A key cap's height.
pub const CAP_H: f32 = 26.0;

/// What a hint or a button shows to press.
#[derive(Clone, Debug, PartialEq)]
pub enum Cap {
    A,
    B,
    X,
    Y,
    /// A boxed name.
    Key(&'static str),
    /// Left and right, painted.
    Arrows,
    /// Up and down, painted.
    UpDown,
}

/// The cap that does `press` on the input used last.
pub fn cap(press: Press, source: Source) -> Cap {
    let pad = source == Source::Pad;
    match press {
        Press::Accept if pad => Cap::A,
        Press::Accept => Cap::Key("Enter"),
        Press::Back if pad => Cap::B,
        Press::Back => Cap::Key("Esc"),
        Press::SaveFor if pad => Cap::X,
        Press::SaveFor => Cap::Key("S"),
        Press::Extra | Press::Tune | Press::Options if pad => Cap::Y,
        Press::Options => Cap::Key("O"),
        Press::Extra | Press::Tune => Cap::Key("T"),
        Press::SectionPrev if pad => Cap::Key("LB"),
        Press::SectionPrev => Cap::Key("Shift+Tab"),
        Press::SectionNext if pad => Cap::Key("RB"),
        Press::SectionNext => Cap::Key("Tab"),
        Press::SubPrev if pad => Cap::Key("LT"),
        Press::SubPrev => Cap::Key("PgUp"),
        Press::SubNext if pad => Cap::Key("RT"),
        Press::SubNext => Cap::Key("PgDn"),
        Press::Undo if pad => Cap::Key("View"),
        Press::Undo if cfg!(target_os = "macos") => Cap::Key("Cmd+Z"),
        Press::Undo => Cap::Key("Ctrl+Z"),
        Press::Remove => Cap::Key("Del"),
        Press::Find => Cap::Key("/"),
        Press::Done if pad => Cap::Key("Start"),
        Press::Done => Cap::Key("Enter"),
        Press::Up | Press::Down => Cap::UpDown,
        Press::Left | Press::Right => Cap::Arrows,
    }
}

/// A boxed cap's name on the pad last used ("LB" is "L1" on a PlayStation
/// one). No keyboard key is called as a pad's button is.
fn named(k: &'static str) -> &'static str {
    crate::controls::pad_in_use().key_cap(k)
}

impl Pen<'_> {
    pub fn cap_width(&self, c: &Cap) -> f32 {
        match c {
            Cap::A | Cap::B | Cap::X | Cap::Y => self.px(CAP_H),
            Cap::Key(k) => {
                let w = self.width(named(k), look(grid::CAP_SIZE, Face::Semi, pal().text));
                (w + self.px(14.0)).max(self.px(28.0))
            }
            Cap::Arrows => self.px(32.0),
            Cap::UpDown => self.px(28.0),
        }
    }

    /// A key cap, its left edge at `x`, centred on `y`; returns its width.
    pub fn cap(&mut self, c: &Cap, x: f32, y: f32, within: Rect) -> f32 {
        let (w, h) = (self.cap_width(c), self.px(CAP_H));
        let r = Rect::from_min_size(pos2(x, y - h / 2.0), vec2(w, h));
        let base = self.centre_baseline(y, grid::CAP_SIZE);
        let face = match c {
            Cap::A => Some(PadButton::South),
            Cap::B => Some(PadButton::East),
            Cap::X => Some(PadButton::West),
            Cap::Y => Some(PadButton::North),
            _ => None,
        };
        if let Some(button) = face {
            let letter = face_disc(&self.p, r.center(), h, button);
            self.painted(r);
            if let Some(letter) = letter {
                let l = look(grid::CAP_SIZE, Face::Bold, pal().ink);
                self.text(letter, l, At::Centre, r.center().x, base, None, Role::Cap, within);
            }
            return w;
        }
        self.outline(r, grid::SMALL, 1.0, pen::white(102));
        let c_ = r.center();
        let tri = |a: egui::Vec2, b: egui::Vec2, d: egui::Vec2| {
            egui::Shape::convex_polygon(
                vec![c_ + a * self.s, c_ + b * self.s, c_ + d * self.s],
                pal().text,
                Stroke::NONE,
            )
        };
        match c {
            Cap::Key(k) => {
                let l = look(grid::CAP_SIZE, Face::Semi, pal().text);
                self.text(named(k), l, At::Centre, r.center().x, base, None, Role::Cap, within);
            }
            Cap::Arrows => {
                self.p.add(tri(vec2(-10.0, 0.0), vec2(-3.0, -5.0), vec2(-3.0, 5.0)));
                self.p.add(tri(vec2(10.0, 0.0), vec2(3.0, 5.0), vec2(3.0, -5.0)));
            }
            _ => {
                self.p.add(tri(vec2(0.0, -9.0), vec2(5.0, -3.0), vec2(-5.0, -3.0)));
                self.p.add(tri(vec2(0.0, 9.0), vec2(-5.0, 3.0), vec2(5.0, 3.0)));
            }
        }
        w
    }
}

/// Tabs from `x` in the band `band`, a key cap at each end: sections (cyan
/// underline) or sub-tabs (grey). Returns where they end, and what was
/// clicked: a tab, or a cap's press.
#[allow(clippy::too_many_arguments)]
pub(super) fn tabs(
    cx: &mut Cx,
    ui: &mut Ui,
    id: &str,
    tabs: &[Tab],
    on: usize,
    x: f32,
    band: Rect,
    sub: bool,
) -> (f32, Option<usize>) {
    let (prev, next) = if sub { (Press::SubPrev, Press::SubNext) } else { (Press::SectionPrev, Press::SectionNext) };
    let caps = [cap(prev, cx.st.source), cap(next, cx.st.source)];
    tabs_with(cx, ui, id, tabs, on, x, band, sub, caps)
}

/// [`tabs`] with the caps at their ends named by the caller (the launcher's
/// keys are not the settings').
#[allow(clippy::too_many_arguments)]
pub(super) fn tabs_with(
    cx: &mut Cx,
    ui: &mut Ui,
    id: &str,
    tabs: &[Tab],
    on: usize,
    mut x: f32,
    band: Rect,
    sub: bool,
    caps: [Cap; 2],
) -> (f32, Option<usize>) {
    let s = cx.s;
    let pad = if cx.narrow { 8.0 } else { 12.0 } * s;
    let (prev, next) = if sub { (Press::SubPrev, Press::SubNext) } else { (Press::SectionPrev, Press::SectionNext) };
    let live = cx.takes(false) && cx.st.listening.is_none();
    let mut chosen = None;
    let mut queued = Vec::new();
    let mut pen = Pen::new(ui, s, cx.log);
    let y = band.center().y;
    let mut end_cap = |pen: &mut Pen, x: f32, press: Press| {
        let c = caps[usize::from(press == next)].clone();
        let w = pen.cap(&c, x, y, band);
        let r = Rect::from_min_max(pos2(x, band.top()), pos2(x + w, band.bottom()));
        if ui.interact(r, Id::unique(("kit-tabcap", id, press == next)), Sense::CLICK).clicked() {
            queued.push(press);
        }
        x + w
    };
    x = end_cap(&mut pen, x, prev) + 6.0 * s;
    for (i, tab) in tabs.iter().enumerate() {
        let lit = i == on;
        // (Printed, the chosen tab is reversed, in the headings' face.)
        let l = if printed() {
            look(grid::TEXT, Face::Title, if lit { pal().ground } else { pal().text })
        } else {
            look(grid::TEXT, Face::Semi, if lit { pal().text } else { pal().text_dim })
        };
        let tw = pen.width(&tab.label, l);
        let aw = tab.attention.map_or(0.0, |n| pen.attention_width(n) + 7.0 * s);
        let r = Rect::from_min_size(pos2(x, band.top()), vec2(tw + aw + 2.0 * pad, band.height()));
        let base = pen.centre_baseline(y, grid::TEXT);
        if printed() && lit {
            let slip = Rect::from_center_size(r.center(), vec2(r.width(), 30.0 * s));
            pen.fill(slip, 2.0, pal().text);
        }
        pen.text(&tab.label, l, At::Left, x + pad, base, None, Role::Value, band);
        if let Some(n) = tab.attention {
            pen.attention(x + pad + tw + 7.0 * s, y, n, band);
        }
        if lit && !printed() {
            let line = Rect::from_min_max(pos2(r.left(), band.bottom() - 3.0 * s), r.right_bottom());
            pen.fill(line, 0.0, if sub { pal().text_2 } else { cx.accent.unwrap_or(pal().accent) });
        }
        if ui.interact(r, Id::unique(("kit-tab", id, i)), Sense::CLICK).clicked() && live {
            chosen = Some(i);
        }
        x = r.right() + 2.0 * s;
    }
    x = end_cap(&mut pen, x + 4.0 * s, next);
    if live {
        cx.st.queued.extend(queued);
    }
    (x, chosen)
}

/// The step header: numbered names, the current one underlined.
pub(super) fn step_header(cx: &mut Cx, ui: &mut Ui, steps: &[String], at: usize, mut x: f32, band: Rect) -> f32 {
    let s = cx.s;
    let narrow = cx.narrow;
    let mut pen = Pen::new(ui, s, cx.log);
    for (i, name) in steps.iter().enumerate() {
        let ink = match i.cmp(&at) {
            std::cmp::Ordering::Less => pal().text_2,
            std::cmp::Ordering::Equal => pal().text,
            std::cmp::Ordering::Greater => pal().text_dim,
        };
        let face = if i == at { Face::Semi } else { Face::Regular };
        let base = pen.centre_baseline(band.center().y, grid::TEXT);
        let text = format!("{} {name}", i + 1);
        let (left, right) = pen.text(&text, look(grid::TEXT, face, ink), At::Left, x, base, None, Role::Value, band);
        if i == at {
            pen.fill(Rect::from_min_max(pos2(left, base + 10.0 * s), pos2(right, base + 13.0 * s)), 0.0, pal().accent);
        }
        x = right + if narrow { 14.0 } else { 22.0 } * s;
    }
    x
}

/// Which hints go first when there is no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// The section, tab and dock entries.
    First,
    Normal,
    /// Back stays.
    Last,
}

#[derive(Clone, Debug)]
pub struct Hint {
    pub caps: Vec<Cap>,
    pub what: String,
    /// What a click does.
    pub press: Option<Press>,
    pub rank: Rank,
}

/// The most entries the hint bar shows.
pub const HINTS: usize = 6;

/// The hint bar across `r`, its entries from `left` to `right`; `note` at the
/// right if there is room. Every entry is a click target.
pub(super) fn hint_bar(cx: &mut Cx, ui: &mut Ui, r: Rect, (left, right): (f32, f32), mut hints: Vec<Hint>, note: &str) {
    let _band = crate::look::band();
    let s = cx.s;
    let narrow = cx.narrow;
    let live = cx.takes(false) || cx.takes(true);
    let mut queued = Vec::new();
    let mut pen = Pen::new(ui, s, cx.log);
    // (Its fill and rule run on past the stage.)
    let under = crate::stage::to_window(pen.p.ctx(), r);
    let beyond = crate::stage::ground(&pen.p);
    beyond.rect_filled(under, 0.0, pal().panel);
    if variants().flat_plate {
        beyond.hline(under.x_range(), r.top() + pen.s, egui::Stroke::new(2.0 * pen.s, pal().panel_edge));
    } else {
        beyond.hline(under.x_range(), r.top() + 0.5, egui::Stroke::new(1.0, pen::line()));
    }
    let l = look(grid::TEXT, Face::Regular, pal().text_2);
    let gap = if r.width() < 500.0 * s { 16.0 } else { 20.0 } * s;
    let width = |pen: &Pen, h: &Hint| {
        let caps: f32 = h.caps.iter().map(|c| pen.cap_width(c) + 4.0 * pen.s).sum();
        caps + 3.0 * pen.s + pen.width(&h.what, l)
    };
    let total = |pen: &Pen, hints: &[Hint]| {
        hints.iter().map(|h| width(pen, h)).sum::<f32>() + gap * hints.len().saturating_sub(1) as f32
    };
    let room = right - left;
    // Drop the lowest rank, last of them first, until it all fits; at 4:3
    // the section, tab and dock entries go first in any case.
    while hints.len() > 1
        && (hints.len() > HINTS
            || total(&pen, &hints) > room
            || (narrow && hints.len() > 4 && hints.iter().any(|h| h.rank == Rank::First)))
    {
        let low = hints.iter().map(|h| h.rank).min().unwrap_or(Rank::Normal);
        let at = hints.iter().rposition(|h| h.rank == low).unwrap_or(hints.len() - 1);
        hints.remove(at);
    }
    let y = r.center().y;
    let base = pen.centre_baseline(y, grid::TEXT);
    let mut x = left;
    for (i, h) in hints.iter().enumerate() {
        let start = x;
        for c in &h.caps {
            x += pen.cap(c, x, y, r) + 4.0 * s;
        }
        x = pen.text(&h.what, l, At::Left, x + 3.0 * s, base, None, Role::Other, r).1;
        if let Some(press) = h.press {
            let hit = Rect::from_min_max(pos2(start, r.top()), pos2(x, r.bottom()));
            if ui.interact(hit, Id::unique(("kit-hint", i)), Sense::CLICK).clicked() {
                queued.push(press);
            }
        }
        x += gap;
    }
    if !note.is_empty() && !narrow {
        let l = look(grid::TEXT, Face::Regular, pal().text_dim);
        let w = pen.width(note, l);
        let at = right - w;
        if at >= x {
            pen.text(note, l, At::Left, at, base, None, Role::Other, r);
        }
    }
    if live {
        cx.st.queued.extend(queued);
    }
}
