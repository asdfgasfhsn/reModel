//! The frame of a screen that draws its own middle (the Players screen): the
//! kit's bar and heading, one line under it, one line and one button above
//! the kit's hint bar. Nothing new: the parts a Steps page has.

use super::bar::{self, Cap, Hint, Rank};
use super::grid;
use super::log::Role;
use super::pen::{look, At, Face, Pen};
use super::{parts, Cx, Kit, Press};
use crate::look::pal;
use egui::{pos2, vec2, Context, Id, Rect, Sense, Ui};

pub struct Frame<'a> {
    pub heading: &'a str,
    /// At the bar's right: whom the screen is for.
    pub who: &'a str,
    pub lead: &'a str,
    pub status: &'a str,
    /// The button at the status line's end, and whether it has the focus
    /// (the caller's: the kit moves none here).
    pub button: &'a str,
    pub focused: bool,
    /// The hint bar's entries; a click on one with a press gives it back.
    pub hints: Vec<(Vec<Cap>, String, Option<Press>)>,
}

/// Where the caller draws, and what was clicked.
pub struct Framed {
    pub body: Rect,
    pub button: bool,
    pub presses: Vec<Press>,
}

impl Kit {
    pub fn frame(&mut self, ctx: &Context, ui: &mut Ui, frame: Frame) -> Framed {
        let full = ctx.content_rect();
        let s = crate::theme::scale(ctx);
        self.log = super::log::Log::default();
        self.st.queued.clear();
        let mut cx = Cx {
            st: &mut self.st,
            log: &mut self.log,
            out: Vec::new(),
            s,
            narrow: full.width() / s < grid::NARROW,
            time: ctx.input(|i| i.time),
            covered: false,
            foot: full.bottom() - grid::HINT_H * s,
            figure: None,
            typed: None,
            dock: None,
            foot_rect: None,
            inert: false,
            accent: None,
            under_header: false,
        };
        let (left, right) = grid::frame(full, s);
        let top = Rect::from_min_size(full.min, vec2(full.width(), grid::BAR_H * s));
        let foot = full.bottom() - grid::HINT_H * s;
        let line = foot - (grid::BUTTON_H + 16.0) * s;
        // Over whatever is behind, which gets no click.
        ui.allocate_rect(full, Sense::click_and_drag());
        crate::stage::ground(ui.painter()).rect_filled(crate::stage::to_window(ui.ctx(), full), 0.0, pal().ground);
        {
            let mut pen = Pen::new(ui, s, cx.log);
            pen.hline(top.x_range(), top.bottom() - 0.5);
            let base = pen.centre_baseline(top.center().y, grid::HEADING_SIZE);
            let l = look(grid::HEADING_SIZE, Face::Bold, pal().text);
            let end = pen.text(frame.heading, l, At::Left, left, base, None, Role::Other, top).1;
            let base = pen.centre_baseline(top.center().y, grid::TEXT);
            let dim = look(grid::TEXT, Face::Regular, pal().text_dim);
            pen.text(frame.who, dim, At::Right, right, base, Some(right - end - 20.0 * s), Role::Other, top);
            let l = look(grid::TEXT, Face::Regular, pal().text_2);
            let base = top.bottom() + 36.0 * s;
            pen.text(frame.lead, l, At::Left, left, base, Some(right - left), Role::Other, full);
        }
        let w = Pen::new(ui, s, cx.log).width(frame.button, look(grid::TEXT, Face::Semi, pal().text)) + 40.0 * s;
        let at = pos2(right - w, line);
        let (_, button) = parts::button(&mut cx, ui, Id::unique("kit-frame-button"), frame.button, at, false, full);
        let mut pen = Pen::new(ui, s, cx.log);
        if frame.focused {
            let r = Rect::from_min_size(at, vec2(w, grid::BUTTON_H * s));
            pen.focus(r, grid::RADIUS, !crate::look::printed());
        }
        let l = look(grid::TEXT, Face::Regular, pal().text_2);
        let base = pen.centre_baseline(line + grid::BUTTON_H * s / 2.0, grid::TEXT);
        pen.text(frame.status, l, At::Left, left, base, Some(at.x - left - 20.0 * s), Role::Other, full);
        let hints = frame.hints.into_iter().map(|(caps, what, press)| Hint {
            caps,
            what,
            press,
            rank: if press == Some(Press::Back) { Rank::Last } else { Rank::Normal },
        });
        let r = Rect::from_min_max(pos2(full.left(), foot), full.max);
        bar::hint_bar(&mut cx, ui, r, (left, right), hints.collect(), "");
        let body = Rect::from_min_max(pos2(left, top.bottom() + 64.0 * s), pos2(right, line - 16.0 * s));
        let presses = std::mem::take(&mut cx.st.queued);
        Framed { body, button, presses }
    }
}
