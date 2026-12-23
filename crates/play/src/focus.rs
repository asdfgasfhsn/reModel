//! Gamepad focus over a page of egui widgets (the menu's): the d-pad moves
//! it between them as they're laid out on screen, A activates the focused
//! one, left and right change a stepper row ("label ◂ value ▸"), and
//! the focused one gets the theme's focus ring. Widgets register as they're drawn
//! (`Focus::button` and so on); the moves apply to where they were the
//! frame before.

use crate::launcher::Nav;
use egui::{Id, Rect, Response};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Button,
    /// A "label ◂ value ▸" row: left and right change it, A steps on.
    Stepper,
}

#[derive(Clone, Copy, Debug)]
struct Item {
    id: Id,
    rect: Rect,
    kind: Kind,
    enabled: bool,
}

#[derive(Default)]
pub struct Focus {
    /// The focused widget, and where it came in the page.
    on: Option<(Id, usize)>,
    /// The page's widgets last frame, and so far this frame.
    last: Vec<Item>,
    items: Vec<Item>,
    /// Widgets activated this frame, and sliders stepped.
    click: Vec<Id>,
    step: Vec<(Id, i32)>,
    /// The focus moved this frame (scroll it into view).
    moved: bool,
    /// Left (-1) and right (+1) presses this frame that moved nothing: no
    /// stepper took them and no widget lay beside the focused one (a page
    /// can use them for itself: `take_loose`).
    loose: i32,
    /// Draw the ring (the pad or keyboard is in use).
    pub show: bool,
    /// The height of `menu_row`s (design points) if not the theme's.
    pub row_h: Option<f32>,
    /// Up from the first line goes to the last, and down the other way
    /// (the kit's lists wrap; the menu pages of old stop at the ends).
    pub wrap: bool,
    /// A widget to focus as soon as it is drawn ([`Focus::want`]).
    want: Option<Id>,
    /// Where the content of the list being drawn starts. With it, the
    /// focused widget is scrolled into view whenever its place in the list,
    /// or the view's height, changes (the kit's lists).
    pub origin: Option<egui::Pos2>,
    /// What to bring into view along with the next widget: its heading or
    /// card.
    pub lead: Option<Rect>,
    /// The focused widget's place in its list, and the view's height.
    place: Option<(Id, Rect, f32)>,
    /// This frame's left and right presses are a held direction repeating.
    pub held: bool,
}

/// Whether this frame's input hands the page back to the mouse: the
/// pointer moved more than a nudge, a mouse button, or a key pressed (a
/// page's own navigation keys are counted before this, and releasing a key
/// is not new input: counting it turned the keyboard's focus ring off as
/// soon as an arrow key came up).
pub fn pointer_or_other_key(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.pointer.delta().length() > 2.0
            || i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. })
            })
    })
}

/// Two rects on the same line: their heights mostly overlap.
fn same_row(a: Rect, b: Rect) -> bool {
    a.y_range().intersection(b.y_range()).span() >= 0.5 * a.height().min(b.height())
}

/// The horizontal gap between two rects, 0 if they overlap.
fn x_gap(a: Rect, b: Rect) -> f32 {
    (a.left() - b.right()).max(b.left() - a.right()).max(0.0)
}

impl Focus {
    /// A page's scroll list: its own state (not shared with the page that
    /// was in the same place before), starting at the top when the page has
    /// just opened. It keeps a little room round its rows (so the focus
    /// ring isn't clipped at the edges) and fades its top or bottom edge
    /// where more of it lies beyond.
    pub fn scroll_area(&self, salt: &str) -> List {
        let area = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
        let area = if self.on.is_none() { area.vertical_scroll_offset(0.0) } else { area };
        List(area, salt.to_string(), false, crate::theme::PANEL_FILL)
    }

    /// The focused widget.
    /// Where the focused item was drawn this frame.
    pub fn focused_rect(&self) -> Option<Rect> {
        let on = self.focused()?;
        self.items.iter().find(|i| i.id == on).map(|i| i.rect)
    }

    pub fn focused(&self) -> Option<Id> {
        self.on.map(|o| o.0)
    }

    /// Start a frame: apply `navs` (directions and Accept) to the page as
    /// it was last drawn; the others are returned for the page.
    pub fn begin(&mut self, navs: &[Nav]) -> Vec<Nav> {
        self.items.clear();
        self.click.clear();
        self.step.clear();
        self.moved = false;
        self.loose = 0;
        self.held = false;
        self.lead = None;
        let mut rest = Vec::new();
        for &nav in navs {
            if !self.apply(nav, false) {
                rest.push(nav);
            }
        }
        rest
    }

    /// One press, on the page as last drawn (after [`Focus::begin`]); false:
    /// not a move or Accept. `repeat`: the direction is held, so it stops at
    /// the ends.
    pub fn apply(&mut self, nav: Nav, repeat: bool) -> bool {
        if !matches!(nav, Nav::Up | Nav::Down | Nav::Left | Nav::Right | Nav::Accept) {
            return false;
        }
        let Some(at) = self.on.and_then(|(id, _)| self.last.iter().position(|i| i.id == id)) else {
            return true;
        };
        let item = self.last[at];
        match nav {
            Nav::Accept if item.enabled => self.click.push(item.id),
            Nav::Left | Nav::Right => {
                let d = if nav == Nav::Left { -1 } else { 1 };
                match item.kind {
                    Kind::Stepper if item.enabled => {
                        self.step.push((item.id, d));
                        self.held |= repeat;
                    }
                    _ => match self.across(at, d as f32) {
                        Some(to) => self.go(to),
                        None => self.loose += d,
                    },
                }
            }
            Nav::Up | Nav::Down => {
                if let Some(to) = self.vertical(at, if nav == Nav::Up { -1.0 } else { 1.0 }, repeat) {
                    self.go(to);
                }
            }
            _ => {}
        }
        true
    }

    /// The net left and right presses this frame that nothing took (see
    /// `loose`), once.
    pub fn take_loose(&mut self) -> i32 {
        std::mem::take(&mut self.loose)
    }

    /// Move the `n` widgets registered last by `dy` for the d-pad's moves
    /// up and down only (not for drawing or scrolling): a page whose list
    /// scrolls under a pinned footer puts the footer after the whole list
    /// (a big `dy`), where the clipped list entries' real places would
    /// put them beyond it.
    pub fn shift_last(&mut self, n: usize, dy: f32) {
        for item in self.items.iter_mut().rev().take(n) {
            item.rect = item.rect.translate(egui::vec2(0.0, dy));
        }
    }

    fn go(&mut self, to: usize) {
        self.on = Some((self.last[to].id, to));
        self.moved = true;
    }

    /// The nearest widget beside `at` on its line, towards `d` (-1 left).
    fn across(&self, at: usize, d: f32) -> Option<usize> {
        let c = self.last[at].rect;
        (0..self.last.len())
            .filter(|&i| i != at && self.last[i].enabled)
            .filter(|&i| same_row(self.last[i].rect, c) && (self.last[i].rect.center().x - c.center().x) * d > 0.0)
            .min_by(|&a, &b| {
                let dx = |i: usize| (self.last[i].rect.center().x - c.center().x).abs();
                dx(a).total_cmp(&dx(b))
            })
    }

    /// The widget on the nearest line above (`d` -1) or below `at`: the one
    /// most in line with it.
    fn vertical(&self, at: usize, d: f32, repeat: bool) -> Option<usize> {
        let c = self.last[at].rect;
        let lines = |towards: f32| -> Vec<usize> {
            (0..self.last.len())
                .filter(|&i| i != at && self.last[i].enabled)
                .filter(|&i| {
                    let r = self.last[i].rect;
                    !same_row(r, c) && (r.center().y - c.center().y) * towards > 0.0
                })
                .collect()
        };
        let mut cands = lines(d);
        let mut wrapped = false;
        if cands.is_empty() && self.wrap && !repeat {
            // Past the end: the farthest line the other way.
            cands = lines(-d);
            wrapped = true;
        }
        let dy = |i: usize| (self.last[i].rect.center().y - c.center().y).abs();
        let far = |a: &usize, b: &usize| dy(*a).total_cmp(&dy(*b));
        let nearest =
            if wrapped { *cands.iter().max_by(|a, b| far(a, b))? } else { *cands.iter().min_by(|a, b| far(a, b))? };
        let row: Vec<usize> =
            cands.into_iter().filter(|&i| same_row(self.last[i].rect, self.last[nearest].rect)).collect();
        let key = |i: usize| {
            let r = self.last[i].rect;
            (x_gap(r, c), (r.left() - c.left()).abs())
        };
        let best = *row.iter().min_by(|&&a, &&b| key(a).partial_cmp(&key(b)).unwrap())?;
        Some(best)
    }

    fn item(&mut self, ui: &egui::Ui, r: &Response, kind: Kind) -> bool {
        self.item_with(ui, r, kind, true)
    }

    /// Move the focus to `id`, a widget of the page as last drawn.
    pub fn focus_to(&mut self, id: Id) {
        if let Some(i) = self.last.iter().position(|x| x.id == id) {
            self.on = Some((id, i));
            self.moved = true;
        }
    }

    /// Focus `id` when it is next drawn (a page reopening where it was
    /// left), scrolling it into view.
    pub fn want(&mut self, id: Id) {
        self.want = Some(id);
    }

    /// Whether the pad or keyboard's focus is on `id` (and shows).
    pub fn is_on(&self, id: Id) -> bool {
        self.show && self.focused() == Some(id)
    }

    /// A widget that paints its own focus (ask `is_on` with its id first):
    /// clicked, or activated from the pad.
    pub fn register(&mut self, ui: &egui::Ui, r: &Response) -> bool {
        self.item_with(ui, r, Kind::Button, false) || r.clicked()
    }

    /// A widget that paints its own focus and reads its own clicks: the
    /// left and right presses it takes (`steps`: it changes with them,
    /// else they move across), and whether A was pressed on it.
    pub fn custom(&mut self, ui: &egui::Ui, r: &Response, steps: bool) -> (i32, bool) {
        let kind = if steps { Kind::Stepper } else { Kind::Button };
        let accepted = self.item_with(ui, r, kind, false);
        (self.step.iter().filter(|s| s.0 == r.id).map(|s| s.1).sum(), accepted)
    }

    /// A menu row (`theme::menu_row`): clicked, or activated from the pad.
    pub fn menu_row(&mut self, ui: &mut egui::Ui, label: &str, hint: &str) -> bool {
        let id = ui.make_persistent_id(("menu-row", label));
        let r = crate::theme::menu_row_h(ui, label, hint, self.is_on(id), self.row_h.unwrap_or(crate::theme::ROW_H));
        self.register(ui, &r)
    }

    /// A menu row whose id is made from `key` too (rows of the same label
    /// in different lists).
    pub fn menu_row_keyed(
        &mut self,
        ui: &mut egui::Ui,
        key: impl std::hash::Hash + std::fmt::Debug,
        label: &str,
        hint: &str,
    ) -> bool {
        let id = ui.make_persistent_id(("menu-row", label, key));
        let r =
            crate::theme::menu_row_with(ui, id, label, hint, self.is_on(id), self.row_h.unwrap_or(crate::theme::ROW_H));
        self.register(ui, &r)
    }

    /// A two-line menu row ([`crate::theme::menu_row2`]), clicked or accepted.
    pub fn menu_row2(
        &mut self,
        ui: &mut egui::Ui,
        key: impl std::hash::Hash + std::fmt::Debug,
        title: &str,
        sub: &str,
    ) -> bool {
        let id = ui.make_persistent_id(("menu-row2", key));
        let r = crate::theme::menu_row2(ui, id, title, sub, self.is_on(id));
        self.register(ui, &r)
    }

    /// `item`, with `ring` off for a widget that paints its own focus.
    fn item_with(&mut self, ui: &egui::Ui, r: &Response, kind: Kind, ring: bool) -> bool {
        // A window's first frame sizes it, its widgets disabled.
        let enabled = r.enabled() || ui.is_sizing_pass();
        self.items.push(Item { id: r.id, rect: r.rect, kind, enabled });
        if self.want == Some(r.id) {
            self.want = None;
            self.on = Some((r.id, self.items.len() - 1));
            self.moved = true;
        }
        let lead = self.lead.take();
        if self.focused() == Some(r.id) {
            let place = self.origin.map(|o| (r.id, r.rect.translate(-o.to_vec2()), ui.clip_rect().height()));
            let shifted = matches!((self.place, place), (Some(a), Some(b)) if a.0 == b.0
                && ((a.1.min - b.1.min).length() > 1.0 || (a.2 - b.2).abs() > 1.0));
            self.place = place;
            if self.moved || shifted {
                // The whole ring in view, not just the row.
                let room = LIST_PAD * crate::theme::scale(ui.ctx());
                let whole = lead.map_or(r.rect, |l| l.union(r.rect));
                ui.scroll_to_rect(whole.expand2(egui::vec2(0.0, room)), None);
            }
            if self.show && ring {
                glow(ui.painter(), r.rect);
            }
        }
        self.click.contains(&r.id)
    }
    /// A stepper row: how many steps the pad moved it this frame (left
    /// and right), and whether A was pressed on it.
    pub fn stepper(&mut self, ui: &egui::Ui, r: &Response) -> (i32, bool) {
        let accepted = self.item(ui, r, Kind::Stepper);
        (self.step.iter().filter(|s| s.0 == r.id).map(|s| s.1).sum(), accepted)
    }

    /// End the frame: focus the first widget if none is (the page just
    /// opened), or the one in the same place if the focused one has gone.
    pub fn end(&mut self) {
        self.last = std::mem::take(&mut self.items);
        self.want = None;
        let gone = self.on.is_none_or(|(id, _)| !self.last.iter().any(|i| i.id == id));
        if gone && !self.last.is_empty() {
            let from = self.on.map_or(0, |o| o.1.min(self.last.len() - 1));
            let to = (from..self.last.len()).chain((0..from).rev()).find(|&i| self.last[i].enabled).unwrap_or(from);
            self.on = Some((self.last[to].id, to));
        } else if let Some((id, _)) = self.on {
            self.on = self.last.iter().position(|i| i.id == id).map(|i| (id, i));
        }
    }
}

/// The room kept round a list's rows, design points: the focus ring's two
/// points and some air.
pub const LIST_PAD: f32 = 6.0;
/// The height of the fade on a list's edge, design points.
const FADE_H: f32 = 22.0;

/// A scrolling list (`Focus::scroll_area`).
pub struct List(egui::ScrollArea, String, bool, egui::Color32);

impl List {
    /// What lies behind the list, for its faded edges, where that is not a
    /// panel.
    pub fn on(mut self, behind: egui::Color32) -> List {
        self.3 = behind;
        self
    }

    /// No room under the last row (a list that wants every point it can get).
    pub fn tight(mut self) -> List {
        self.2 = true;
        self
    }

    pub fn show<R>(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let s = crate::theme::scale(ui.ctx());
        let pad = (LIST_PAD * s).round() as i8;
        let (area, salt, tight, behind) = (self.0, self.1, self.2, self.3);
        let bottom_pad = if tight { 0 } else { pad };
        let out = area.show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin { left: pad, right: pad, top: pad, bottom: bottom_pad })
                .show(ui, add)
                .inner
        });
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::unique(("remodel-list", &salt)), (out.content_size.y, out.inner_rect.height()))
        });
        let (top, bottom) = edges_hidden(out.state.clamped_offset().y, out.content_size.y, out.inner_rect.height());
        let clip = out.inner_rect;
        let p = ui.painter().with_clip_rect(clip);
        if top {
            fade(&p, Rect::from_min_size(clip.min, egui::vec2(clip.width(), FADE_H * s)), true, behind);
        }
        if bottom {
            let h = FADE_H * s;
            fade(
                &p,
                Rect::from_min_max(egui::pos2(clip.left(), clip.bottom() - h), clip.right_bottom()),
                false,
                behind,
            );
        }
        out.inner
    }
}

/// Whether a list scrolled to `offset` (its content `content` tall in a view
/// `view` tall) has more beyond its top, and beyond its bottom.
pub fn edges_hidden(offset: f32, content: f32, view: f32) -> (bool, bool) {
    (offset > 1.0, offset + view < content - 1.0)
}

/// The panel's colour fading out across `r`, solid at the edge it sits on.
fn fade(p: &egui::Painter, r: Rect, top: bool, behind: egui::Color32) {
    let solid = behind.gamma_multiply(0.9);
    let clear = egui::Color32::TRANSPARENT;
    let (a, b) = if top { (solid, clear) } else { (clear, solid) };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), a);
    mesh.colored_vertex(r.right_top(), a);
    mesh.colored_vertex(r.right_bottom(), b);
    mesh.colored_vertex(r.left_bottom(), b);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

/// The focus highlight: the theme's cyan ring round `r`.
pub fn glow(p: &egui::Painter, r: Rect) {
    crate::theme::focus_ring(p, r, crate::theme::scale(p.ctx()), crate::theme::ROW_RADIUS);
}

/// How tall the list `salt` (`Focus::scroll_area`) was last drawn, and how
/// tall its view was: it scrolls when the first is more than the second.
#[cfg(test)]
pub fn list_extent(ctx: &egui::Context, salt: &str) -> Option<(f32, f32)> {
    ctx.data(|d| d.get_temp(Id::unique(("remodel-list", salt))))
}
