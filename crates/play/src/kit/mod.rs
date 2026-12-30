//! The component kit for settings screens and in-game menus: 7 layouts, 8
//! rows and 24 parts, and no others (docs/ui-kit.md). The launcher's two
//! views ([`front`]) are drawn here too. A page is data
//! ([`spec`]); the kit draws it, moves the focus, writes the hint bar and
//! reports what the player did as [`Event`]s. It knows nothing about
//! settings keys, games or devices.
//!
//! **Keys.** While the kit is on screen Esc and Start are its own: the
//! caller closes its menu on [`Event::Back`], never on the key. While
//! [`Kit::holds_keys`] is true every key is the kit's. The first frame a
//! screen comes up takes no input, so the press that opened it does nothing
//! there.
//!
//! A new layout, row or part needs the owner's approval.

// The player's pages move onto the kit in a later step; until then only the
// gallery and the tests use most of it.
#![cfg_attr(not(test), allow(dead_code))]

mod bar;
mod channel;
pub mod cover;
mod detail;
mod dock;
mod event;
#[cfg(test)]
mod example;
mod field;
pub mod front;
use crate::look::pal;
#[cfg(test)]
pub use front::line_shade;
#[cfg(test)]
pub mod gallery;
pub mod game;
mod grid;
pub(crate) mod hints;
mod keyboard;
pub mod limits;
mod log;
pub(crate) mod marks;
pub mod marquee;
pub mod motion;
mod over;
mod page;
mod parts;
mod pen;
pub mod poster;
mod rows;
pub mod seats;
mod sheet;
mod side;
pub mod spec;
pub(crate) mod stand;
mod start;
mod state;
mod steps;
#[cfg(test)]
mod tests;
pub mod together;

pub use event::{Event, Input, Press, Value};
pub use hints::PLAYERS as PLAYERS_OFFER;
pub use seats::seat_ink;
pub use spec::{Layout, Over, Question, Screen, Toast};
pub use state::{Source, HOLD_BACK};
/// Where a test's pointer finds things.
#[cfg(test)]
pub use steps::button_id;

use crate::launcher::Nav;
use crate::theme;
use egui::{Context, Id, Rect, Response, Sense, TextureId, Ui};
use hints::{Focused, Waiting};
use spec::{Control, Ends, Entry, ListItem, Row, StepBack, StepBlock};
use state::{Open, State, WAIT};
use std::borrow::Cow;

/// The kit's own state between frames. One per screen stack.
/// Under a picture that does not fill its box.
pub const PICTURE_GROUND: egui::Color32 = egui::Color32::BLACK;

#[derive(Default)]
pub struct Kit {
    st: State,
    log: log::Log,
    /// See [`Kit::set_below_header`].
    below_header: Option<f32>,
    /// See [`Kit::on_top`].
    on_top: bool,
}

/// Draws a figure in a rectangle at a scale.
pub type DrawFigure = Box<dyn Fn(&egui::Painter, egui::Rect, f32)>;

/// What a frame gave back.
#[derive(Debug, Default)]
pub struct Frame {
    pub events: Vec<Event>,
    /// The dock's strip as drawn (none while hidden).
    pub dock: Option<Rect>,
    /// The dock's hint bar, hidden or not.
    pub foot: Option<Rect>,
}

/// One frame's drawing.
struct Cx<'a> {
    st: &'a mut State,
    log: &'a mut log::Log,
    out: Vec<Event>,
    s: f32,
    /// 4:3.
    narrow: bool,
    time: f64,
    /// Something lies over the page.
    covered: bool,
    /// Where the page's rows end: toasts stand on it.
    foot: f32,
    /// Typing ended this frame: keep what was typed, or drop it.
    typed: Option<bool>,
    dock: Option<Rect>,
    foot_rect: Option<Rect>,
    /// Drawn only to be seen: it reads no pointer.
    inert: bool,
    /// Under the launcher's Marquee header: a page has no heading of its own.
    under_header: bool,
    /// The row being drawn is its group's last: no line under it.
    unruled: bool,
    /// A game's sheet is up: its colour, for the focus and the marks.
    accent: Option<egui::Color32>,
}

impl Cx<'_> {
    /// Whether the layer (`over`: the overlay) takes focus and clicks now.
    fn takes(&self, over: bool) -> bool {
        over == self.covered
    }

    /// The mouse's drag on the slider `row`: how far along `track` the
    /// pointer is, if the press began on the track. It stays with the slider
    /// however far the pointer goes.
    fn drag(&mut self, ui: &Ui, r: &Response, row: &str, track: Rect, over: bool) -> Option<f32> {
        let grab = track.expand2(egui::vec2(8.0, 24.0) * self.s);
        let along = |x: f32| ((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
        let (origin, at, down) =
            ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos(), i.pointer.primary_down()));
        let live = self.takes(over) && self.st.listening.is_none();
        // Pressed and let go within one frame.
        if live && r.clicked() && self.st.drag.is_none() {
            return r.interact_pointer_pos().filter(|p| grab.contains(*p)).map(|p| along(p.x));
        }
        if live && self.st.drag.is_none() && r.is_pointer_button_down_on() && origin.is_some_and(|o| grab.contains(o)) {
            self.st.drag = Some(row.to_string());
            let focus = if over { &mut self.st.over } else { &mut self.st.focus };
            focus.focus_to(r.id);
        }
        if self.st.drag.as_deref() != Some(row) {
            return None;
        }
        if !down {
            self.st.drag = None;
        }
        at.map(|p| along(p.x))
    }

    /// Open the kit's own overlay for a List or a Binding.
    fn open(&mut self, open: Open) {
        self.st.open = Some(open);
    }

    /// An overlay's item was chosen.
    fn chose(&mut self, i: usize) {
        match self.st.open.take() {
            Some(o) if o.options => self.out.push(Event::Option(o.row, i)),
            Some(o) => self.out.push(Event::Set(o.row, Value::Index(i))),
            None => self.out.push(Event::Choose(i)),
        }
    }
}

fn row_of(entry: &Entry) -> Option<&Row> {
    match entry {
        Entry::Row(r) => Some(r),
        _ => None,
    }
}

/// The rows of a screen, in order.
fn rows_of(layout: &Layout) -> Vec<&Row> {
    match layout {
        Layout::Under => Vec::new(),
        Layout::Game(g) => g.version.iter().chain(g.shelf.entries.iter().filter_map(row_of)).collect(),
        Layout::Start(p) => p.rows.iter().filter_map(row_of).collect(),
        Layout::Page(p) => p.groups.iter().flat_map(|g| &g.entries).filter_map(row_of).collect(),
        Layout::Side(p) => p.blocks.iter().flatten().filter_map(row_of).collect(),
        Layout::Dock(d) => d.cells.iter().collect(),
        Layout::Seats(p) => p.seats.iter().flat_map(|s| &s.rows).chain(&p.keep).collect(),
        Layout::Steps(s) => s
            .columns
            .iter()
            .flatten()
            .flat_map(|b| match b {
                StepBlock::Rows(g) => g.entries.iter().filter_map(row_of).collect(),
                StepBlock::Choice(r) => vec![&**r],
                _ => Vec::new(),
            })
            .collect(),
    }
}

/// The cards and rows of a page or side panel.
fn entries_of(layout: &Layout) -> Box<dyn Iterator<Item = &Entry> + '_> {
    match layout {
        Layout::Page(p) => Box::new(p.groups.iter().flat_map(|g| &g.entries)),
        Layout::Side(p) => Box::new(p.blocks.iter().flatten()),
        Layout::Start(p) => Box::new(p.rows.iter()),
        Layout::Game(g) => Box::new(g.shelf.entries.iter()),
        _ => Box::new(std::iter::empty()),
    }
}

/// [`Kit::focus`]'s name for a step's button.
const ACTION: &str = "step-button:";

/// The focus's id for the row, save slot or device card `target`.
fn target_id(layout: &Layout, target: &str) -> Option<Id> {
    if let (Layout::Steps(_), Some(i)) = (layout, target.strip_prefix(ACTION)) {
        return i.parse().ok().map(steps::button_id);
    }
    if matches!(layout, Layout::Seats(_)) && target == seats::GO {
        return Some(seats::go_id());
    }
    if matches!(layout, Layout::Seats(_)) && target == seats::SECOND {
        return Some(seats::second_id());
    }
    if rows_of(layout).iter().any(|r| r.id == target) {
        return Some(rows::row_id(target, false));
    }
    if let Layout::Game(g) = layout {
        if g.actions.iter().any(|a| a.id == target) {
            return Some(game::action_id(target));
        }
    }
    entries_of(layout).find_map(|e| match e {
        Entry::Slot(s) if s.id == target => Some(parts::slot_id(target)),
        Entry::Device(d) if d.id == target && !d.info.state.buttons().is_empty() => {
            Some(parts::device_button_id(target, 0))
        }
        _ => None,
    })
}

/// What the page's focus is on.
fn focused_of(layout: &Layout, on: Option<Id>) -> Focused<'_> {
    let Some(on) = on else { return Focused::Nothing };
    if let Some(row) = rows_of(layout).into_iter().find(|r| rows::row_id(&r.id, false) == on) {
        return Focused::Row(row);
    }
    for e in entries_of(layout) {
        match e {
            Entry::Device(d) => {
                if (0..d.info.state.buttons().len()).any(|i| parts::device_button_id(&d.id, i) == on) {
                    return Focused::Device;
                }
            }
            Entry::Slot(s) if parts::slot_id(&s.id) == on => {
                return Focused::Slot { empty: s.saved.is_none(), verb: s.accept };
            }
            _ => {}
        }
    }
    if let Layout::Game(g) = layout {
        if let Some(a) = g.actions.iter().find(|a| game::action_id(&a.id) == on) {
            return Focused::Button(&a.label);
        }
    }
    if let Layout::Seats(p) = layout {
        if on == seats::go_id() {
            return Focused::Button(&p.button);
        }
        if let Some(second) = p.second.as_ref().filter(|_| on == seats::second_id()) {
            return Focused::Button(second);
        }
    }
    if let Layout::Steps(s) = layout {
        if let Some(i) = (0..s.buttons.len()).find(|&i| steps::button_id(i) == on) {
            return Focused::Button(&s.buttons[i]);
        }
        if s.columns.iter().flatten().any(|b| matches!(b, StepBlock::Text(t) if steps::text_id(&t.id) == on)) {
            return Focused::Text;
        }
    }
    Focused::Nothing
}

/// Which screen this is, for coming back to where it was left.
fn key(layout: &Layout) -> String {
    match layout {
        Layout::Under => "under".into(),
        Layout::Start(p) => format!("start {}", p.heading),
        Layout::Page(p) => format!("page {} {} {:?}", p.section, p.sub_tab, p.sub_page),
        // (One screen whatever its shelf shows.)
        Layout::Game(g) => format!("game {}", g.title),
        Layout::Side(p) => format!("side {}", p.heading),
        // Hidden, it starts on Show and is not remembered.
        Layout::Dock(d) if d.hidden => "hidden".into(),
        Layout::Dock(d) => format!("dock {}", d.tab),
        Layout::Steps(s) => format!("steps {} {}", s.heading, s.at),
        Layout::Seats(_) => "seats".into(),
    }
}

/// The overlay to draw: the kit's own for an open List or Binding, else the
/// caller's.
fn overlay<'a>(layout: &Layout, over: Option<&'a Over>, open: Option<&Open>) -> Option<Cow<'a, Over>> {
    let Some(open) = open else { return over.map(Cow::Borrowed) };
    let row = rows_of(layout).into_iter().find(|r| r.id == open.row)?;
    let (title, items) = match &row.control {
        Control::List { choices, at } if !open.options => {
            (row.name.clone(), choices.iter().enumerate().map(|(i, c)| ListItem::choice(c, "", i == *at)).collect())
        }
        Control::Binding { options, .. } if open.options => {
            (row.name.clone(), options.iter().map(|c| ListItem::choice(c, "", false)).collect())
        }
        _ => return None,
    };
    Some(Cow::Owned(Over::List(spec::List { title, items, ..Default::default() })))
}

impl Kit {
    /// A kit whose screen stands over another kit's (the Players page).
    pub fn on_top() -> Kit {
        Kit { on_top: true, ..Kit::default() }
    }

    /// The picture for the handle `id` (a preview, a save slot).
    pub fn set_picture(&mut self, id: u64, texture: TextureId) {
        let all = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        self.set_picture_part(id, texture, all, 0.0);
    }

    /// The same, of the part `uv` of the texture, which is `aspect` wide to
    /// one high: shown whole, with black beside it.
    pub fn set_picture_part(&mut self, id: u64, texture: TextureId, uv: egui::Rect, aspect: f32) {
        self.st.pictures.insert(id, (texture, uv, aspect));
    }

    /// The picture `id` is gone (its texture is freed).
    pub fn clear_picture(&mut self, id: u64) {
        self.st.pictures.remove(&id);
    }

    /// Whether the last frame's detail panel had a preview: none at 4:3,
    /// where there is no panel.
    pub fn has_picture_box(&self) -> bool {
        self.st.picture_box
    }

    /// Whether the last frame painted `text` as a piece of its own.
    #[cfg(test)]
    pub fn painted(&self, text: &str) -> bool {
        self.log.texts.iter().any(|t| t.text == text)
    }

    /// Where the last frame's first text starting with `head` was inked.
    #[cfg(test)]
    pub fn inked(&self, head: &str) -> Option<Rect> {
        self.log.texts.iter().find(|t| t.text.starts_with(head)).map(|t| t.ink)
    }

    /// Whether any text of the last frame holds `part`.
    #[cfg(test)]
    pub fn painted_part(&self, part: &str) -> bool {
        self.log.texts.iter().any(|t| t.text.contains(part))
    }

    /// Where the last frame painted `text`.
    #[cfg(test)]
    pub fn text_at(&self, text: &str) -> Option<Rect> {
        self.log.texts.iter().find(|t| t.text == text).map(|t| t.ink)
    }

    /// Where the last frame's painted text holding `part` is, and whether it
    /// was cut short.
    #[cfg(test)]
    pub fn drawn(&self, part: &str) -> Option<(Rect, bool)> {
        self.log.texts.iter().find(|t| t.text.contains(part)).map(|t| (t.ink, t.elided))
    }

    /// The texts from elsewhere that lie over the row `id`.
    #[cfg(test)]
    pub fn over_row(&self, id: &str) -> Vec<String> {
        let Some(row) = self.row_rect(id) else { return Vec::new() };
        let theirs = |t: &&log::Text| !row.expand(1.0).contains_rect(t.within);
        let over = |t: &&log::Text| t.ink.shrink(0.5).intersect(row.shrink(1.0)).is_positive();
        self.log.texts.iter().filter(theirs).filter(over).map(|t| t.text.clone()).collect()
    }

    /// The texts the last frame cut short: names, values, reasons, help and
    /// headings, for the tests of the pages.
    #[cfg(test)]
    pub fn cut_short(&self) -> Vec<String> {
        use log::Role::{Heading, Help, Name, Reason, Value};
        let cut = |t: &&log::Text| t.elided && matches!(t.role, Name | Value | Reason | Help | Heading);
        self.log.texts.iter().filter(cut).map(|t| format!("{:?} {:?}", t.role, t.text)).collect()
    }

    /// Where the row `id` was drawn in the last frame.
    #[cfg(test)]
    pub fn row_rect(&self, id: &str) -> Option<Rect> {
        self.log.rows.iter().find(|r| r.id == id).map(|r| r.rect)
    }

    /// The input used last: which caps the screen shows.
    pub fn source(&self) -> Source {
        self.st.source
    }

    pub fn set_source(&mut self, source: Source) {
        self.st.source = source;
    }

    /// What has the focus, row or button.
    #[cfg(test)]
    pub fn on(&self) -> Option<Id> {
        self.st.focus.focused()
    }

    /// The focus is on the row `id`.
    #[cfg(test)]
    pub fn on_row(&self, id: &str) -> bool {
        self.st.focus.focused() == Some(rows::row_id(id, false))
    }

    /// The focus is on the game page's button `id`, or nowhere yet.
    pub fn on_action_or_nothing(&self, id: &str) -> bool {
        self.st.focus.focused().is_none_or(|on| on == game::action_id(id))
    }

    /// The focused row's id.
    pub fn focused_row<'a>(&self, screen: &'a Screen) -> Option<&'a str> {
        match focused_of(&screen.layout, self.st.focus.focused()) {
            Focused::Row(r) => Some(&r.id),
            _ => None,
        }
    }

    /// The launcher's Marquee header stands over settings pages (by how far
    /// across the page still is from its place), or none does.
    pub fn set_below_header(&mut self, at: Option<f32>) {
        self.below_header = at;
    }

    /// Where the place `i` stands in that row.
    pub fn marquee_slot(&self, i: usize) -> Option<f32> {
        self.st.marquee.slot(i)
    }

    /// The page under the header has been left and is only seen going: its
    /// hint bar is not drawn, and it stops above where the next one's is.
    pub fn set_leaving(&mut self, leaving: bool) {
        self.st.leaving = leaving;
    }

    /// Where the row of places under the header is, as a place's number.
    pub fn marquee_at(&self, ctx: &Context) -> f32 {
        self.st.marquee.at(ctx.input(|i| i.time))
    }

    /// Whether the places stand still at `place`: none beside it is drawn.
    pub fn marquee_rests_at(&self, ctx: &Context, place: usize) -> bool {
        self.st.marquee.rests_at(ctx.input(|i| i.time), place)
    }

    /// The covers in the last frame's row and near it.
    pub fn shelf_near(&self) -> std::ops::Range<usize> {
        self.st.shelf_near.0..self.st.shelf_near.1
    }

    /// The focused save slot's id.
    pub fn focused_slot<'a>(&self, screen: &'a Screen) -> Option<&'a str> {
        let on = self.st.focus.focused()?;
        entries_of(&screen.layout).find_map(|e| match e {
            Entry::Slot(s) if parts::slot_id(&s.id) == on => Some(s.id.as_str()),
            _ => None,
        })
    }

    /// Focus the row, save slot or device card `target` when the screen
    /// that has it is next shown (opening on a marked device, a search's
    /// result), scrolled into view. It holds across a change of page.
    pub fn focus(&mut self, target: &str) {
        self.st.seek = Some(target.to_string());
    }

    /// Start typing into the Text row `id` when it is next shown.
    pub fn edit(&mut self, id: &str) {
        self.focus(id);
        self.st.edit = Some(id.to_string());
    }

    /// Put the focus on a step's button `i` when it is next shown.
    pub fn focus_button(&mut self, i: usize) {
        self.st.seek = Some(format!("{ACTION}{i}"));
    }

    #[cfg(test)]
    pub fn hold_slider(&mut self, id: &str) {
        self.st.drag = Some(id.into());
    }

    /// The mouse holds a slider.
    pub fn dragging(&self) -> bool {
        self.st.drag.is_some()
    }

    /// Every key is the kit's: an overlay, a field being typed into, a wait
    /// for an input or an armed action. The caller acts on none of them, not
    /// even its own shortcuts. Ask only while the screen is up.
    pub fn holds_keys(&self) -> bool {
        self.st.holds
    }

    /// The on-screen keyboard is up: it has the keys, and every press of the
    /// pad's, Start included, is to be passed to it.
    pub fn keyboard_up(&self, ctx: &Context) -> bool {
        // (A screen that was put away keeps no keyboard.)
        self.st.board.is_some() && self.st.frame.is_some_and(|f| f + 1 >= ctx.cumulative_frame_nr())
    }

    /// The screen was put away: the next [`Kit::show`] is a first frame
    /// again. Needed only where egui runs no frames in between; the kit
    /// notices the others itself.
    pub fn hide(&mut self) {
        self.st.frame = None;
        self.st.holds = false;
        self.st.drag = None;
    }

    /// What the on-screen keyboard holds, while it is up.
    #[cfg(test)]
    pub fn typed(&self) -> Option<&str> {
        self.st.board.as_ref().map(|b| b.text.as_str())
    }

    /// Show a toast (one with the same id is replaced).
    pub fn toast(&mut self, ctx: &Context, toast: Toast) {
        let now = ctx.input(|i| i.time);
        self.st.toasts.retain(|t| t.0.id != toast.id);
        self.st.toasts.push((toast, now));
        let extra = self.st.toasts.len().saturating_sub(3);
        self.st.toasts.drain(..extra);
    }

    /// The labelled drawing of a pad that the next screens may show (None:
    /// no drawing). Its art is loaded once.
    pub fn pad_drawing(&mut self, ctx: &egui::Context, figure: Option<crate::figure::Figure>) {
        let Some(figure) = figure else { return self.set_figure(None) };
        let art = figure.art.and_then(|a| {
            let key = (a, crate::look::printed());
            if self.st.pad_art.as_ref().is_none_or(|p| p.0 != key) {
                let image = crate::figure::load(a)?;
                self.st.pad_art = Some((key, ctx.load_texture("game-pad", image, Default::default())));
            }
            self.st.pad_art.as_ref().map(|p| p.1.id())
        });
        self.set_figure(Some(Box::new(move |p, r, s| figure.draw(p, r, s, art))));
    }

    /// What draws the page's figure ([`spec::Page::figure`]) from now on.
    pub fn set_figure(&mut self, draw: Option<DrawFigure>) {
        self.st.figure = draw;
    }

    /// Put a toast away.
    pub fn dismiss(&mut self, id: &str) {
        self.st.toasts.retain(|t| t.0.id != id);
    }

    /// Whether a toast shows.
    pub fn has_toast(&self, id: &str) -> bool {
        self.st.toasts.iter().any(|t| t.0.id == id)
    }

    /// Draw `screen` over the whole window and say what the player did.
    pub fn show(&mut self, ctx: &Context, screen: &Screen, input: &Input) -> Frame {
        let mut full = ctx.content_rect();
        let mut s = theme::scale(ctx);
        // (A tall window's Players page is laid out by its width.)
        if matches!(screen.layout, Layout::Seats(_)) {
            s = s.min(full.width() / seats::LEAST_W);
        }
        // Under the header a settings page starts below it, and slides in
        // from the side it stands on.
        let under_header = self.below_header.is_some() && matches!(screen.layout, Layout::Page(_));
        if let Some(dx) = self.below_header.filter(|_| under_header) {
            full.min.y += marquee::HEADER_H * s;
            full = full.translate(egui::vec2(dx, 0.0));
        }
        let time = ctx.input(|i| i.time);
        self.st.shift = self.below_header.filter(|_| under_header).unwrap_or(0.0);
        self.log = log::Log::default();
        self.st.picture_box = false;
        let narrow = full.width() / s < grid::NARROW;
        let layout = &screen.layout;

        // The first frame after the kit was not on screen.
        let nr = ctx.cumulative_frame_nr();
        if self.st.frame != Some(nr) {
            if self.st.frame.is_none_or(|f| f + 1 != nr) {
                self.st.fresh = Some(nr);
            }
            self.st.frame = Some(nr);
        }
        let fresh = self.st.fresh == Some(nr);
        if fresh {
            self.st.armed = None;
            self.st.typing = None;
            self.st.open = None;
            self.st.board = None;
            self.st.listening = None;
            self.st.drag = None;
            self.st.trigger = None;
            self.st.search = None;
            self.st.queued.clear();
            self.st.swallow.clear();
        }

        // A new screen: keep where the old one was, go back to where this one
        // was left.
        let now = key(layout);
        if now != self.st.page {
            if let Some(on) = self.st.focus.focused().filter(|_| self.st.page != "hidden") {
                self.st.remember.insert(self.st.page.clone(), on);
            }
            let was_step = self.st.page.starts_with("steps ");
            self.st.focus = Default::default();
            if let Some(&on) = self.st.remember.get(&now) {
                self.st.focus.want(on);
            }
            self.st.armed = None;
            self.st.typing = None;
            self.st.open = None;
            self.st.board = None;
            self.st.drag = None;
            if was_step {
                self.st.step_changed = time;
            }
            self.st.page = now;
        }
        self.st.focus.wrap = true;

        let shown = overlay(layout, screen.over.as_ref(), self.st.open.as_ref());
        if shown.is_none() {
            self.st.open = None;
            self.st.search = None;
        }
        let over_key = shown.as_deref().map(|o| match o {
            Over::List(l) => format!("list {}", l.title),
            Over::Question(q) => format!("question {}", q.title),
        });
        if over_key != self.st.over_key {
            self.st.over = Default::default();
            self.st.search = None;
            match shown.as_deref() {
                Some(Over::Question(q)) => self.st.over.want(over::answer_id(q.safe)),
                // A list with a current choice starts on it.
                Some(Over::List(l)) => {
                    let ticked = l.items.iter().position(|i| matches!(i, ListItem::Choice { tick: true, .. }));
                    if let Some(i) = l.start.or(ticked) {
                        self.st.over.want(over::item_id(i));
                    }
                }
                None => {}
            }
            self.st.over_key = over_key;
        }
        self.st.over.wrap = true;
        // What the caller asked to focus, now that its page is up.
        // It waits for a target that is not there yet, until the player moves.
        if shown.is_none() {
            if let Some(id) = self.st.seek.as_deref().and_then(|t| target_id(layout, t)) {
                self.st.focus.want(id);
                self.st.seek = None;
            }
        }

        // (The keyboard lies over the page for the whole of the frame it closes on.)
        let board = self.st.board.is_some();
        let mut cx = Cx {
            st: &mut self.st,
            log: &mut self.log,
            out: Vec::new(),
            s,
            narrow,
            time,
            covered: shown.is_some() || board,
            dock: None,
            foot_rect: None,
            foot: full.bottom() - grid::HINT_H * s,
            typed: None,
            inert: false,
            accent: None,
            under_header,
            unruled: false,
        };
        let over = shown.as_deref();
        presses(&mut cx, ctx, layout, over, input, fresh);

        // Lay the screen out.
        let (name, order) = match self.on_top {
            true => ("kit-top", egui::Order::Tooltip),
            false => ("kit", egui::Order::Middle),
        };
        let area = egui::Area::new(Id::unique(name)).order(order).fixed_pos(full.min).constrain(false).fade_in(false);
        area.show(ctx, |ui| {
            // Under the dock and beside the panel the game shows through and
            // keeps the pointer.
            match layout {
                Layout::Under | Layout::Start(_) | Layout::Page(_) | Layout::Game(_) | Layout::Steps(_) => {
                    ui.allocate_rect(full, Sense::hover());
                }
                Layout::Side(_) => {
                    ui.allocate_rect(side::panel_rect(full, s), Sense::hover());
                }
                Layout::Dock(_) => {}
                // Over whatever is behind, which gets no click.
                Layout::Seats(_) => {
                    ui.allocate_rect(full, Sense::click_and_drag());
                }
            }
            draw(&mut cx, ui, layout, over, full);
        });
        let Cx { mut out, dock, foot_rect: foot, typed, .. } = cx;
        // A drag ends with the button, whether or not its slider is still there.
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.st.drag = None;
        }
        // After the field has had this frame's keys.
        if let Some(keep) = typed {
            if let Some((id, value)) = self.st.typing.take() {
                ctx.memory_mut(|m| m.surrender_focus(field::field_id(&id)));
                if keep {
                    out.push(Event::Set(id, Value::Text(value)));
                }
            }
        }
        let covered = shown.is_some();
        let board_up = self.st.board.is_some();
        let listens = rows_of(layout).iter().any(|r| matches!(r.control, Control::Binding { listening: Some(_), .. }));
        self.st.holds = covered
            || board_up
            || self.st.open.is_some()
            || listens
            || self.st.typing.is_some()
            || self.st.armed.is_some();
        let before = (self.st.focus.focused(), self.st.over.focused());
        // A covered page registers nothing: ending its focus would lose it.
        if covered {
            self.st.over.end();
        } else if !board && !board_up {
            self.st.focus.end();
        }
        let waiting = self.st.armed.is_some() || self.st.listening.is_some();
        let changed = before != (self.st.focus.focused(), self.st.over.focused()) || board != board_up;
        if changed || !out.is_empty() || !self.st.queued.is_empty() || self.st.open.is_some() != covered {
            ctx.request_repaint();
        }
        if waiting || !self.st.toasts.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        Frame { events: out, dock, foot }
    }
}

fn draw(cx: &mut Cx, ui: &mut Ui, layout: &Layout, over: Option<&Over>, full: Rect) {
    let focused = focused_of(layout, cx.st.focus.focused());
    let waiting = if cx.st.typing.is_some() {
        Waiting::Typing
    } else if cx.st.armed.is_some() {
        Waiting::Armed
    } else {
        Waiting::No
    };
    // In an overlay the hints are about its focused item.
    let about = match over {
        Some(Over::List(l)) => l
            .items
            .iter()
            .find_map(|i| match i {
                ListItem::Row(r) if Some(rows::row_id(&r.0.id, true)) == cx.st.over.focused() => {
                    Some(Focused::Row(&r.0))
                }
                _ => None,
            })
            .unwrap_or(Focused::Nothing),
        Some(Over::Question(_)) => Focused::Nothing,
        None => focused,
    };
    let mut bar = hints::bar(layout, over, about, cx.st.source, waiting);
    // (Before the hint bar, which names what a toast offers.)
    cx.st.toasts.retain(|t| cx.time - t.1 < t.0.life());
    let pressable = |t: &&(Toast, f64)| matches!(t.0.button.as_deref(), Some(hints::UNDO | hints::PLAYERS));
    let offer = cx.st.toasts.iter().find(pressable).and_then(|t| t.0.button.clone());
    // (A pad's View is Back where a kit screen takes it: only the keys reach
    // Players.)
    let offer = offer.filter(|w| !(w == hints::PLAYERS && cx.st.source == Source::Pad));
    // (The dock's tab line names what View takes back.)
    let dock = matches!(layout, Layout::Dock(_));
    if let Some(word) = offer.filter(|_| !dock && over.is_none() && waiting == Waiting::No && cx.st.listening.is_none())
    {
        bar = bar.with_offer(cx.st.source, &word);
    }
    let row = match focused {
        Focused::Row(r) => Some(r),
        _ => None,
    };
    // While something lies over the page, the hint bar is drawn over it.
    let under = if over.is_some() || cx.st.board.is_some() { hints::Bar::default() } else { bar.clone() };
    match layout {
        Layout::Under => {}
        Layout::Start(p) => start::show(cx, ui, p, under, full),
        Layout::Side(p) => side::show(cx, ui, p, under, full),
        Layout::Page(p) => match &p.sheet {
            Some(game) => sheet::show(cx, ui, p, game, row, under, full),
            None => page::show(cx, ui, p, row, under, full),
        },
        Layout::Game(g) => game::show(cx, ui, g, under, full),
        Layout::Dock(d) => dock::show(cx, ui, d, full, row, under),
        Layout::Steps(p) => steps::show(cx, ui, p, under, full),
        Layout::Seats(p) => seats::show(cx, ui, p, under, full),
    }
    if let Some(over) = over {
        match over {
            Over::List(l) => over::list(cx, ui, l, full),
            Over::Question(q) => over::question(cx, ui, q, full),
        }
        // The hint bar stays above the dimmer.
        let r = match layout {
            Layout::Under
            | Layout::Start(_)
            | Layout::Page(_)
            | Layout::Game(_)
            | Layout::Steps(_)
            | Layout::Seats(_)
            | Layout::Dock(_) => Some((full, grid::frame(full, cx.s))),
            Layout::Side(_) => {
                let r = side::panel_rect(full, cx.s);
                let left = r.left() + (grid::SIDE_INSET + grid::SIDE_NAME_PAD) * cx.s;
                Some((r, (left, r.right() - 8.0 * cx.s)))
            }
        };
        if let Some((r, edges)) = r {
            let foot = Rect::from_min_max(egui::pos2(r.left(), r.bottom() - grid::HINT_H * cx.s), r.max);
            if matches!(layout, Layout::Under) {
                // (The caller's own bar would show through this one.)
                let under = crate::stage::to_window(ui.ctx(), foot);
                crate::stage::ground(ui.painter()).rect_filled(under, 0.0, pal().ground);
            }
            bar::hint_bar(cx, ui, foot, edges, bar.hints, &bar.note);
        }
    }
    if cx.st.board.is_some() {
        keyboard::show(cx, ui, full);
    }
    let top = match layout {
        // (Under the sub-tabs, or the sub-page's title.)
        Layout::Page(p) if p.sub_page.is_some() || !p.sub_tabs.is_empty() => page::UNDER_TABS,
        Layout::Under | Layout::Start(_) | Layout::Page(_) | Layout::Steps(_) | Layout::Seats(_) => grid::BAR_H + 10.0,
        Layout::Dock(_) | Layout::Side(_) | Layout::Game(_) => grid::TOAST_PAD,
    };
    let page = matches!(layout, Layout::Page(_));
    // (The page's and the dock's stand on the frame's edge.)
    let left = if page || matches!(layout, Layout::Dock(_)) {
        (grid::frame(full, cx.s).0 - full.left()) / cx.s
    } else {
        grid::TOAST_PAD
    };
    let mut at = full.min + egui::vec2(left, top) * cx.s;
    let room = match layout {
        Layout::Side(_) => full.width() - (grid::SIDE_W + 2.0 * grid::TOAST_PAD) * cx.s,
        _ => (full.width() - 2.0 * left * cx.s).min(grid::TOAST_W * cx.s),
    };
    let mut toasts = cx.st.toasts.clone();
    if page && !toasts.is_empty() {
        // At the page's foot, or at the top if what has focus is there; as
        // many as leave it clear, the newest first.
        let gap = 8.0 * cx.s;
        let sizes: Vec<_> = toasts.iter().map(|(t, _)| over::toast_size(cx, ui, t, room)).collect();
        let focus = if over.is_some() { &cx.st.over } else { &cx.st.focus };
        let on = focus.focused_rect().map(|r| r.expand(8.0 * cx.s));
        let place = |sizes: &[egui::Vec2]| {
            let size = sizes.iter().fold(egui::Vec2::ZERO, |a, b| egui::vec2(a.x.max(b.x), a.y + b.y + gap));
            let ways = [cx.foot - size.y, at.y].map(|y| Rect::from_min_size(egui::pos2(at.x, y), size));
            ways.into_iter().find(|w| !on.is_some_and(|r| r.intersects(*w))).map(|w| w.top())
        };
        let fit = (0..toasts.len()).find_map(|skip| Some((skip, place(&sizes[skip..])?)));
        match fit {
            Some((skip, y)) => {
                toasts.drain(..skip);
                at.y = y;
            }
            None => toasts.clear(),
        }
    }
    for (t, _) in toasts {
        at.y += over::toast(cx, ui, &t, at, room) + 8.0 * cx.s;
    }
}

/// Every text among `shapes`.
#[cfg(test)]
pub(crate) fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    let text = |c: &egui::epaint::ClippedShape| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    };
    shapes.iter().filter_map(text).collect()
}

/// The texts among `shapes` that end in "…" for want of room.
#[cfg(test)]
pub(crate) fn cut_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    let cut = |c: &egui::epaint::ClippedShape| match &c.shape {
        egui::Shape::Text(t) if t.galley.elided => Some(t.galley.text().to_string()),
        _ => None,
    };
    shapes.iter().filter_map(cut).collect()
}

/// This frame's presses, from the pad, the keyboard and hint bar clicks,
/// each with whether it is a held key repeating; and whether any key was
/// heard.
fn gather(cx: &mut Cx, ctx: &Context, input: &Input, typing: bool) -> (Vec<(Press, bool)>, bool) {
    let mut presses: Vec<(Press, bool)> = std::mem::take(&mut cx.st.queued).into_iter().map(|p| (p, false)).collect();
    if !input.pad.is_empty() {
        cx.st.source = if input.from_keys { Source::Keys } else { Source::Pad };
        presses.extend(input.pad.iter().map(|&(n, repeat)| (Press::from_nav(n), repeat)));
    }
    let (mut heard, mut keys) = (false, false);
    ctx.input(|i| {
        // Keys still down from a wait that has ended: nothing until all are up.
        cx.st.swallow.retain(|k| i.keys_down.contains(k));
        let deaf = !cx.st.swallow.is_empty();
        for e in &i.events {
            match e {
                egui::Event::Key { key, pressed: true, repeat, modifiers, .. } => {
                    (heard, keys) = (true, true);
                    let Some(p) = Press::from_key(*key, *modifiers).filter(|_| !deaf) else { continue };
                    // Letters are text while typing; only moving repeats.
                    let moves = matches!(p, Press::Up | Press::Down | Press::Left | Press::Right);
                    let letter = matches!(p, Press::SaveFor | Press::Tune | Press::Options | Press::Find);
                    if (!*repeat || moves) && !(typing && letter) {
                        presses.push((p, *repeat));
                    }
                }
                egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut => (heard, keys) = (true, true),
                egui::Event::PointerButton { pressed: true, .. } => keys = true,
                _ => {}
            }
        }
    });
    if keys {
        cx.st.source = Source::Keys;
    }
    (presses, heard)
}

/// Act on this frame's presses, in the order they came.
fn presses(cx: &mut Cx, ctx: &Context, layout: &Layout, over: Option<&Over>, input: &Input, fresh: bool) {
    cx.st.focus.begin(&[]);
    cx.st.over.begin(&[]);
    if input.deaf {
        cx.st.queued.clear();
        cx.st.armed = None;
        if let Some((id, _)) = cx.st.typing.take() {
            ctx.memory_mut(|m| m.surrender_focus(field::field_id(&id)));
        }
        return;
    }
    let query = matches!(over, Some(Over::List(l)) if l.query.is_some());
    // A click elsewhere ends typing into a row, and disarms one; so does the
    // row becoming unavailable.
    let on = cx.st.focus.focused();
    let gone = |id: &str| {
        on != Some(rows::row_id(id, false)) || rows_of(layout).iter().any(|r| r.id == id && r.unavailable.is_some())
    };
    if cx.st.typing.as_ref().is_some_and(|t| gone(&t.0)) {
        cx.st.typing = None;
    }
    if cx.st.armed.as_ref().is_some_and(|a| gone(&a.0)) {
        cx.st.armed = None;
    }
    // The press that brought the screen up, and any left over from before.
    if fresh {
        return;
    }
    if cx.st.board.is_some() {
        keyboard::input(cx, ctx, input);
        return;
    }
    let typing = cx.st.typing.is_some() || query;
    let (mut presses, heard) = gather(cx, ctx, input, typing);

    // Typing into a Text row: the field has the keys; Enter and Esc end it.
    if let Some((id, _)) = &cx.st.typing {
        if heard {
            cx.st.typed = cx.time;
        }
        // Like every wait, it ends by itself: after 10 s with no key.
        if cx.time - cx.st.typed >= WAIT {
            ctx.memory_mut(|m| m.surrender_focus(field::field_id(id)));
            cx.st.typing = None;
        } else {
            cx.typed = presses.iter().find_map(|(p, _)| match p {
                Press::Accept => Some(true),
                Press::Back => Some(false),
                _ => None,
            });
        }
        return;
    }

    // Listening for an input: only cancelling gets through.
    let listening = rows_of(layout).into_iter().find_map(|r| match &r.control {
        Control::Binding { listening: Some(l), .. } => {
            Some((r.id.clone(), l.hold_back, l.prompt.clone(), l.ends_with == Ends::Never))
        }
        _ => None,
    });
    if let Some((id, hold_back, prompt, lasts)) = listening {
        let since = cx.st.listening.as_ref().filter(|x| x.0 == id && x.2 == prompt).map_or(cx.time, |x| x.1);
        cx.st.listening = Some((id.clone(), since, prompt));
        let held = input.back_held >= HOLD_BACK;
        let back = presses.iter().any(|p| p.0 == Press::Back);
        // B may be the button wanted: the pad's short press is the caller's.
        // (One that lasts may hear nothing of the pad but B held, and Esc.)
        let cancel = match hold_back && cx.st.source == Source::Pad {
            _ if lasts => held || back,
            true => held,
            false => back,
        };
        if cancel || !lasts && cx.time - since >= WAIT {
            cx.out.push(Event::CancelListen(id));
        }
        return;
    }
    if matches!(layout, Layout::Steps(s) if s.answers) && input.back_held >= HOLD_BACK {
        cx.out.push(Event::Back);
        return;
    }
    // The wait just ended: what ended it is not also a press here.
    if cx.st.listening.take().is_some() {
        cx.st.swallow = ctx.input(|i| i.keys_down.iter().copied().collect());
        return;
    }

    if let Some((id, since)) = cx.st.armed.clone() {
        if cx.time - since >= WAIT {
            cx.st.armed = None;
        } else if let Some(&(p, repeat)) = presses.first() {
            cx.st.armed = None;
            match p {
                Press::Accept if !repeat => {
                    cx.out.push(Event::Activate(id));
                    presses.remove(0);
                }
                Press::Back => {
                    presses.remove(0);
                }
                _ => {}
            }
        }
    }

    let typed_keys = cx.st.source == Source::Keys;
    let dock = match layout {
        Layout::Dock(d) if over.is_none() => Some(d),
        _ => None,
    };
    if !presses.is_empty() {
        cx.st.seek = None;
    }
    for (p, repeat) in presses {
        if over.is_some() {
            match p {
                Press::Back => {
                    if cx.st.open.take().is_none() {
                        cx.out.push(Event::Close);
                    }
                }
                // Left and right move Search's caret.
                Press::Left | Press::Right if query && typed_keys => {}
                _ => {
                    if let Some(n) = p.focus_nav() {
                        cx.st.over.apply(n, repeat);
                    }
                }
            }
        } else if let Some(d) = dock {
            dock_press(cx, d, p, repeat);
        } else if seats_press(cx, layout, p) {
        } else {
            match p.focus_nav() {
                Some(n) => {
                    cx.st.focus.apply(n, repeat);
                }
                None => page_press(cx, layout, p),
            }
        }
    }
    if dock.is_some_and(|d| d.sweeps) {
        sweep(cx, ctx, input);
    } else {
        cx.st.trigger = None;
    }
}

/// A move on the Players page: between a card's rows left and right go to the
/// card beside it, up and down through its rows and to the card above or
/// below; past the last are the foot's buttons and its choice, which stands
/// left of them. False: not that; the focus's own.
fn seats_press(cx: &mut Cx, layout: &Layout, p: Press) -> bool {
    let Layout::Seats(page) = layout else { return false };
    let Some(on) = cx.st.focus.focused() else { return false };
    let n = page.seats.len();
    let columns = cx.st.seat_places.columns.max(1);
    let row = |seat: usize, k: usize| {
        let rows = &page.seats.get(seat)?.rows;
        rows.get(k.min(rows.len().saturating_sub(1)))
    };
    let keep = page.keep.as_ref().map(|r| rows::row_id(&r.id, false));
    let second = page.second.as_ref().map(|_| seats::second_id());
    // Up from the foot: the last row of the lowest card that has one.
    let lowest = || (0..n).rev().find_map(|i| row(i, usize::MAX));
    let to = if on == seats::go_id() {
        match p {
            Press::Left => second.or(keep),
            Press::Up => lowest().map(|r| rows::row_id(&r.id, false)),
            Press::Right | Press::Down => None,
            _ => return false,
        }
    } else if Some(on) == second {
        match p {
            Press::Left => keep,
            Press::Right => Some(seats::go_id()),
            Press::Up => lowest().map(|r| rows::row_id(&r.id, false)),
            Press::Down => None,
            _ => return false,
        }
    } else if Some(on) == keep {
        // (Left and right are the choice's own.)
        match p {
            Press::Up => lowest().map(|r| rows::row_id(&r.id, false)),
            Press::Down => Some(seats::go_id()),
            _ => return false,
        }
    } else {
        let at = page
            .seats
            .iter()
            .enumerate()
            .find_map(|(i, seat)| seat.rows.iter().position(|r| rows::row_id(&r.id, false) == on).map(|k| (i, k)));
        let Some((i, k)) = at else { return false };
        let id = |r: Option<&Row>| r.map(|r| rows::row_id(&r.id, false));
        let rows_here = page.seats[i].rows.len();
        // (The next card up or down that has a row.)
        let above = || (0..i).rev().filter(|j| j % columns == i % columns).find_map(|j| row(j, usize::MAX));
        let below = || (i + 1..n).filter(|j| j % columns == i % columns).find_map(|j| row(j, 0));
        match p {
            // (A stepper's left and right are its own.)
            Press::Left | Press::Right if matches!(page.seats[i].rows[k].control, Control::Stepper { .. }) => {
                return false
            }
            Press::Left if i % columns > 0 => id(row(i - 1, k)),
            Press::Right if i % columns + 1 < columns => id(row(i + 1, k)),
            Press::Left | Press::Right => None,
            Press::Up if k > 0 => id(row(i, k - 1)),
            Press::Up => id(above()),
            Press::Down if k + 1 < rows_here => id(row(i, k + 1)),
            Press::Down => id(below()).or(Some(seats::go_id())),
            _ => return false,
        }
    };
    if let Some(to) = to {
        cx.st.focus.focus_to(to);
    }
    true
}

/// A press on the dock, whose cells read as a row: left and right walk them
/// and stop at the ends, up and down change the focused one (up: more, or the
/// next choice), and A is its own.
fn dock_press(cx: &mut Cx, dock: &spec::Dock, p: Press, repeat: bool) {
    match p {
        Press::Left | Press::Right if !dock.hidden => {
            let ids: Vec<Id> = dock.cells.iter().map(|c| rows::row_id(&c.id, false)).collect();
            let at = cx.st.focus.focused().and_then(|on| ids.iter().position(|i| *i == on));
            let to = match (at, p) {
                (None, _) => 0,
                (Some(i), Press::Left) => i.saturating_sub(1),
                (Some(i), _) => (i + 1).min(ids.len().saturating_sub(1)),
            };
            if let Some(id) = ids.get(to) {
                cx.st.focus.focus_to(*id);
            }
        }
        Press::Up | Press::Down | Press::Accept if !dock.hidden => {
            // (A cell takes its steps as a stepper row does: on and back.)
            let nav = match p {
                Press::Up => Nav::Right,
                Press::Down => Nav::Left,
                _ => Nav::Accept,
            };
            cx.st.focus.apply(nav, repeat);
        }
        Press::Accept if !repeat => cx.out.push(match dock.accept {
            Some(_) => Event::DockAccept,
            None => Event::DockHidden(false),
        }),
        Press::SubPrev | Press::SubNext if dock.sweeps && !repeat => {
            let dir = if p == Press::SubPrev { -1 } else { 1 };
            cx.st.trigger = Some(state::Trigger { dir, since: cx.time, swept: false });
        }
        Press::Up | Press::Down | Press::Left | Press::Right | Press::Accept => {}
        _ => page_press(cx, &Layout::Dock(dock.clone()), p),
    }
}

/// A trigger let go quickly was a tap; held, it moves the divider.
fn sweep(cx: &mut Cx, ctx: &Context, input: &Input) {
    let Some(mut t) = cx.st.trigger else { return };
    let (side, key) = if t.dir < 0 { (0, egui::Key::PageUp) } else { (1, egui::Key::PageDown) };
    if !(input.triggers[side] || ctx.input(|i| i.keys_down.contains(&key))) {
        if !t.swept {
            cx.out.push(Event::Compare(None));
        }
        cx.st.trigger = None;
        return;
    }
    if cx.time - t.since >= state::TAP {
        t.swept = true;
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        cx.out.push(Event::Compare(Some(f32::from(t.dir) * state::SWEEP * dt)));
        cx.st.trigger = Some(t);
    }
    ctx.request_repaint();
}

/// A press that is not a move, on the page itself.
fn page_press(cx: &mut Cx, layout: &Layout, p: Press) {
    if let Layout::Game(game) = layout {
        let d = match p {
            Press::SectionPrev | Press::SubPrev => -1,
            Press::SectionNext | Press::SubNext => 1,
            _ => 0,
        };
        if d != 0 {
            let to = rows::step(game.tab, d, game.tabs.len(), true);
            if to != game.tab {
                cx.out.push(Event::SubTab(to));
            }
            return;
        }
    }
    let actions = match layout {
        Layout::Page(page) => Some(&page.actions),
        Layout::Steps(steps) => Some(&steps.actions),
        _ => None,
    };
    if let Some(actions) = actions {
        let same = |a: Press| a == p || (a == Press::Extra && p == Press::Tune);
        if let Some(i) = actions.iter().position(|a| same(a.0)) {
            cx.out.push(Event::PageAction(i));
            return;
        }
    }
    let row = match focused_of(layout, cx.st.focus.focused()) {
        Focused::Row(r) => Some(r),
        _ => None,
    };
    let usable = row.filter(|r| r.unavailable.is_none());
    let turn = |at: usize, d: i32, n: usize| rows::step(at, d, n, false);
    let d = if matches!(p, Press::SectionPrev | Press::SubPrev) { -1 } else { 1 };
    match (p, layout) {
        (Press::Back, Layout::Steps(s)) if s.back == StepBack::PreviousStep => cx.out.push(Event::PreviousStep),
        (Press::Back, _) => cx.out.push(Event::Back),
        // Under the header LB and RB walk the tabs without coming round: past
        // the first is the place before.
        (Press::SectionPrev | Press::SectionNext, Layout::Page(page))
            if cx.under_header && !page.sections.is_empty() =>
        {
            match (page.section, d) {
                (0, -1) => cx.out.push(Event::Before),
                (at, _) => {
                    let to = rows::step(at, d, page.sections.len(), true);
                    if to != at {
                        cx.out.push(Event::Section(to));
                    }
                }
            }
        }
        (Press::SectionPrev | Press::SectionNext, Layout::Page(page)) if page.sections.len() > 1 => {
            cx.out.push(Event::Section(turn(page.section, d, page.sections.len())))
        }
        // Steps judged on a picture are all open: the ends are ends.
        (Press::SectionPrev | Press::SectionNext, Layout::Steps(s)) if s.behind.is_some() => {
            let to = rows::step(s.at, d, s.steps.len(), true);
            if to != s.at {
                cx.out.push(Event::Section(to));
            }
        }
        (Press::SubPrev | Press::SubNext, Layout::Page(page)) if page.sub_tabs.len() > 1 => {
            cx.out.push(Event::SubTab(turn(page.sub_tab, d, page.sub_tabs.len())))
        }
        // In the dock LB and RB change tab (stopping at the ends), and Y
        // hides.
        (Press::SectionPrev | Press::SectionNext, Layout::Dock(dock)) if !dock.hidden => {
            let to = rows::step(dock.tab, d, dock.tabs.len(), true);
            if to != dock.tab {
                cx.out.push(Event::SubTab(to))
            }
        }
        (Press::Extra | Press::Tune, Layout::Dock(dock)) => cx.out.push(Event::DockHidden(!dock.hidden)),
        (Press::Extra | Press::Tune, Layout::Game(g)) if g.shelf.tall => {
            cx.out.push(Event::Activate(game::MORE.into()));
        }
        // X or S: a game's own value is handed back to what it follows.
        (Press::SaveFor, _) => {
            if let Some(r) = row.filter(|r| r.changed.is_some()) {
                cx.out.push(Event::Remove(r.id.clone()));
            }
        }
        (Press::Extra | Press::Options, _) if matches!(usable.map(|r| &r.control), Some(Control::Binding { options, .. }) if !options.is_empty()) => {
            if let Some(r) = usable {
                cx.open(Open { row: r.id.clone(), options: true });
            }
        }
        (Press::Remove, _) => {
            if let Some(r) = row.filter(|r| r.changed.is_some()) {
                cx.out.push(Event::Remove(r.id.clone()));
            }
        }
        (Press::Undo, _) => cx.out.push(Event::Undo),
        (Press::Find, _) => cx.out.push(Event::Find),
        _ => {}
    }
}
