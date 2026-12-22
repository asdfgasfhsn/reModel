//! The component kit for settings screens and in-game menus: 4 layouts, 8
//! rows and 21 parts, and no others (docs/ui-kit.md). A page is data
//! ([`spec`]); the kit draws it, moves the focus, writes the hint bar and
//! reports what the player did as [`Event`]s. It knows nothing about
//! settings keys, games or devices.
//!
//! A new layout, row or part needs the owner's approval.

// The player's pages move onto the kit in a later step; until then only the
// gallery and the tests use most of it.
#![allow(dead_code)]

mod bar;
mod detail;
mod dock;
mod event;
pub mod gallery;
mod grid;
mod hints;
mod log;
mod over;
mod page;
mod parts;
mod pen;
mod rows;
mod side;
pub mod spec;
mod state;
mod steps;
#[cfg(test)]
mod tests;

pub use event::{Event, Input, Press, Value};
pub use spec::{Layout, Over, Screen, Toast};
pub use state::Source;

use crate::theme;
use egui::{Context, Id, Rect, Sense, TextureId, Ui};
use hints::{Focused, Waiting};
use spec::{Control, Entry, ListItem, Row, StepBlock};
use state::{Open, State, HOLD_BACK, WAIT};

/// The kit's own state between frames. One per screen stack.
#[derive(Default)]
pub struct Kit {
    st: State,
    log: log::Log,
}

/// What a frame gave back.
#[derive(Debug, Default)]
pub struct Frame {
    pub events: Vec<Event>,
    /// Where the detail panel kept room for a device figure.
    pub figure: Option<Rect>,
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
    figure: Option<Rect>,
}

impl Cx<'_> {
    /// Whether the layer (`over`: the overlay) takes focus and clicks now.
    fn takes(&self, over: bool) -> bool {
        over == self.covered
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
fn rows_of(screen: &Screen) -> Vec<&Row> {
    match &screen.layout {
        Layout::Page(p) => p.groups.iter().flat_map(|g| &g.entries).filter_map(row_of).collect(),
        Layout::Side(p) => p.blocks.iter().flatten().filter_map(row_of).collect(),
        Layout::Dock(d) => d.cells.iter().collect(),
        Layout::Steps(s) => s
            .columns
            .iter()
            .flatten()
            .filter_map(|b| match b {
                StepBlock::Rows(g) => Some(&g.entries),
                _ => None,
            })
            .flatten()
            .filter_map(row_of)
            .collect(),
    }
}

/// What the page's focus is on.
fn focused_of(screen: &Screen, on: Option<Id>) -> Focused<'_> {
    let Some(on) = on else { return Focused::Nothing };
    if let Some(row) = rows_of(screen).into_iter().find(|r| rows::row_id(&r.id, false) == on) {
        return Focused::Row(row);
    }
    match &screen.layout {
        Layout::Page(p) => {
            for e in p.groups.iter().flat_map(|g| &g.entries) {
                if let Entry::Device(d) = e {
                    for (i, label) in d.info.state.buttons().iter().enumerate() {
                        if parts::device_button_id(&d.id, i) == on {
                            return Focused::Device(label);
                        }
                    }
                }
            }
        }
        Layout::Side(p) => {
            if p.blocks.iter().flatten().any(|e| matches!(e, Entry::Slot(s) if parts::slot_id(&s.id) == on)) {
                return Focused::Slot;
            }
        }
        Layout::Steps(s) => {
            if let Some(i) = (0..s.buttons.len()).find(|&i| steps::button_id(i) == on) {
                return Focused::Button(&s.buttons[i]);
            }
            if s.columns.iter().flatten().any(|b| matches!(b, StepBlock::Text(t) if steps::text_id(&t.id) == on)) {
                return Focused::Text;
            }
        }
        Layout::Dock(_) => {}
    }
    Focused::Nothing
}

/// Which screen this is, for coming back to where it was left.
fn key(screen: &Screen) -> String {
    match &screen.layout {
        Layout::Page(p) => format!("page {} {} {:?}", p.section, p.sub_tab, p.sub_page),
        Layout::Side(p) => format!("side {}", p.heading),
        Layout::Dock(d) => format!("dock {}", d.tab),
        Layout::Steps(s) => format!("steps {} {}", s.heading, s.at),
    }
}

/// The overlay to draw: the kit's own for an open List or Binding, else the
/// caller's.
fn overlay(screen: &Screen, open: Option<&Open>) -> Option<Over> {
    let Some(open) = open else { return screen.over.clone() };
    let row = rows_of(screen).into_iter().find(|r| r.id == open.row)?;
    let (title, items) = match &row.control {
        Control::List { choices, at } if !open.options => {
            (row.name.clone(), choices.iter().enumerate().map(|(i, c)| ListItem::choice(c, "", i == *at)).collect())
        }
        Control::Binding { options, .. } if open.options => {
            (row.name.clone(), options.iter().map(|c| ListItem::choice(c, "", false)).collect())
        }
        _ => return None,
    };
    Some(Over::List(spec::List { title, items, ..Default::default() }))
}

impl Kit {
    /// The picture for the handle `id` (a preview, a save slot).
    pub fn set_picture(&mut self, id: u64, texture: TextureId) {
        self.st.pictures.insert(id, texture);
    }

    /// The input used last: which caps the screen shows.
    pub fn source(&self) -> Source {
        self.st.source
    }

    pub fn set_source(&mut self, source: Source) {
        self.st.source = source;
    }

    /// The focused row's id.
    pub fn focused_row<'a>(&self, screen: &'a Screen) -> Option<&'a str> {
        match focused_of(screen, self.st.focus.focused()) {
            Focused::Row(r) => Some(&r.id),
            _ => None,
        }
    }

    /// Show a toast (the same one again starts over).
    pub fn toast(&mut self, ctx: &Context, toast: Toast) {
        let now = ctx.input(|i| i.time);
        self.st.toasts.retain(|t| t.0 != toast);
        self.st.toasts.push((toast, now));
        let extra = self.st.toasts.len().saturating_sub(3);
        self.st.toasts.drain(..extra);
    }

    /// Draw `screen` over the whole window and say what the player did.
    pub fn show(&mut self, ctx: &Context, screen: &Screen, input: &Input) -> Frame {
        let full = ctx.content_rect();
        let s = theme::scale(ctx);
        let time = ctx.input(|i| i.time);
        self.log = log::Log::default();
        let narrow = full.width() / s < grid::NARROW;

        // A new screen: keep where the old one was, go back to where this one
        // was left.
        let now = key(screen);
        if now != self.st.page {
            if let Some(on) = self.st.focus.focused() {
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
            if was_step {
                self.st.step_changed = time;
            }
            self.st.page = now;
        }
        self.st.focus.wrap = true;
        self.st.over.wrap = true;

        let shown = overlay(screen, self.st.open.as_ref());
        if shown.is_none() {
            self.st.open = None;
        }
        let over_key = shown.as_ref().map(|o| match o {
            Over::List(l) => format!("list {}", l.title),
            Over::Question(q) => format!("question {}", q.title),
        });
        if over_key != self.st.over_key {
            self.st.over = Default::default();
            self.st.over.wrap = true;
            match (&shown, &self.st.open) {
                (Some(Over::Question(q)), _) => self.st.over.want(over::answer_id(q.safe)),
                // A list with a current choice starts on it.
                (Some(Over::List(l)), _) => {
                    let ticked = l.items.iter().position(|i| matches!(i, ListItem::Choice { tick: true, .. }));
                    if let Some(i) = ticked {
                        self.st.over.want(over::item_id(i));
                    }
                }
                _ => {}
            }
            self.st.over_key = over_key;
        }

        let mut cx = Cx {
            st: &mut self.st,
            log: &mut self.log,
            out: Vec::new(),
            s,
            narrow,
            time,
            covered: shown.is_some(),
            figure: None,
        };
        let seen = Screen { layout: screen.layout.clone(), over: shown };
        presses(&mut cx, ctx, &seen, input);

        // Lay the screen out.
        let area = egui::Area::new(Id::unique("kit"))
            .order(egui::Order::Middle)
            .fixed_pos(full.min)
            .constrain(false)
            .fade_in(false);
        area.show(ctx, |ui| {
            // Under the dock and beside the panel the game shows through and
            // keeps the pointer.
            match &seen.layout {
                Layout::Page(_) | Layout::Steps(_) => {
                    ui.allocate_rect(full, Sense::hover());
                }
                Layout::Side(_) => {
                    ui.allocate_rect(side::panel_rect(full, s), Sense::hover());
                }
                Layout::Dock(_) => {}
            }
            draw(&mut cx, ui, &seen, full);
        });
        let Cx { out, figure, .. } = cx;
        let before = (self.st.focus.focused(), self.st.over.focused());
        // A covered page registers nothing: ending its focus would lose it.
        if seen.over.is_some() {
            self.st.over.end();
        } else {
            self.st.focus.end();
        }
        let waiting = self.st.armed.is_some() || self.st.listening.is_some();
        let changed = before != (self.st.focus.focused(), self.st.over.focused());
        if changed || !out.is_empty() || !self.st.queued.is_empty() || self.st.open.is_some() != seen.over.is_some() {
            ctx.request_repaint();
        }
        if waiting || !self.st.toasts.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        Frame { events: out, figure }
    }
}

fn draw(cx: &mut Cx, ui: &mut Ui, screen: &Screen, full: Rect) {
    let focused = focused_of(screen, cx.st.focus.focused());
    let waiting = if cx.st.typing.is_some() {
        Waiting::Typing
    } else if cx.st.armed.is_some() {
        Waiting::Armed
    } else {
        Waiting::No
    };
    // In an overlay the hints are about its focused item.
    let about = match &screen.over {
        Some(Over::List(l)) => l
            .items
            .iter()
            .find_map(|i| match i {
                ListItem::Row(r) if Some(rows::row_id(&r.id, true)) == cx.st.over.focused() => Some(Focused::Row(r)),
                _ => None,
            })
            .unwrap_or(Focused::Nothing),
        Some(Over::Question(_)) => Focused::Nothing,
        None => focused,
    };
    let bar = hints::bar(screen, about, cx.st.source, waiting);
    let row = match focused {
        Focused::Row(r) => Some(r),
        _ => None,
    };
    // While something lies over the page, the hint bar is drawn over it.
    let under = if screen.over.is_some() { hints::Bar::default() } else { bar.clone() };
    match &screen.layout {
        Layout::Side(p) => side::show(cx, ui, p, under, full),
        Layout::Page(p) => page::show(cx, ui, p, row, under, full),
        Layout::Dock(d) => dock::show(cx, ui, d, full),
        Layout::Steps(p) => steps::show(cx, ui, p, under, full),
    }
    if let Some(over) = &screen.over {
        match over {
            Over::List(l) => over::list(cx, ui, l, full),
            Over::Question(q) => over::question(cx, ui, q, full),
        }
        // The hint bar stays above the dimmer.
        let r = match &screen.layout {
            Layout::Page(_) | Layout::Steps(_) => Some((full, 24.0)),
            Layout::Side(_) => Some((side::panel_rect(full, cx.s), 20.0)),
            Layout::Dock(_) => None,
        };
        if let Some((r, pad)) = r {
            let foot = Rect::from_min_max(egui::pos2(r.left(), r.bottom() - grid::HINT_H * cx.s), r.max);
            bar::hint_bar(cx, ui, foot, foot.left() + pad * cx.s, bar.hints, &bar.note);
        }
    }
    let time = cx.time;
    cx.st.toasts.retain(|t| time - t.1 < t.0.life());
    let top = match &screen.layout {
        Layout::Page(_) | Layout::Steps(_) => grid::BAR_H + 10.0,
        Layout::Dock(_) => 64.0,
        Layout::Side(_) => 16.0,
    };
    let mut at = full.min + egui::vec2(16.0, top) * cx.s;
    let room = match &screen.layout {
        Layout::Side(_) => full.width() - (grid::SIDE_W + 32.0) * cx.s,
        _ => (full.width() - 32.0 * cx.s).min(640.0 * cx.s),
    };
    for (t, _) in cx.st.toasts.clone() {
        at.y += over::toast(cx, ui, &t, at, room) + 8.0 * cx.s;
    }
}

/// This frame's presses, from the pad, the keyboard and hint bar clicks.
fn gather(cx: &mut Cx, ctx: &Context, input: &Input, typing: bool) -> (Vec<Press>, String, usize) {
    let mut presses = std::mem::take(&mut cx.st.queued);
    if !input.pad.is_empty() {
        cx.st.source = Source::Pad;
        presses.extend(input.pad.iter().map(|&n| Press::from_nav(n)));
    }
    let (mut text, mut erased, mut keys) = (String::new(), 0, false);
    ctx.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::Key { key, pressed: true, repeat, modifiers, .. } => {
                    keys = true;
                    if *key == egui::Key::Backspace {
                        erased += 1;
                    }
                    let Some(p) = Press::from_key(*key, *modifiers) else { continue };
                    // Letters are text while typing; only moving repeats.
                    let moves = matches!(p, Press::Up | Press::Down | Press::Left | Press::Right);
                    let letter = matches!(p, Press::SaveFor | Press::Tune | Press::Options | Press::Find);
                    if (!*repeat || moves) && !(typing && letter) {
                        presses.push(p);
                    }
                }
                egui::Event::Text(t) => {
                    keys = true;
                    text.push_str(t);
                }
                egui::Event::PointerButton { pressed: true, .. } => keys = true,
                _ => {}
            }
        }
    });
    if keys {
        cx.st.source = Source::Keys;
    }
    (presses, text, erased)
}

/// Act on this frame's presses; those that move the focus go to it.
fn presses(cx: &mut Cx, ctx: &Context, screen: &Screen, input: &Input) {
    let query = match &screen.over {
        Some(Over::List(l)) => l.query.clone(),
        _ => None,
    };
    // A click elsewhere ends typing into a row, and disarms one.
    let on = cx.st.focus.focused();
    if cx.st.typing.as_ref().is_some_and(|t| on != Some(rows::row_id(&t.0, false))) {
        cx.st.typing = None;
    }
    if cx.st.armed.as_ref().is_some_and(|a| on != Some(rows::row_id(&a.0, false))) {
        cx.st.armed = None;
    }
    let typing = cx.st.typing.is_some() || query.is_some();
    let (presses, text, erased) = gather(cx, ctx, input, typing);
    let edit = |s: &mut String| {
        for _ in 0..erased {
            s.pop();
        }
        s.extend(text.chars().filter(|c| !c.is_control()));
    };

    // Typing into a Text row takes everything.
    if let Some((id, mut value)) = cx.st.typing.take() {
        edit(&mut value);
        if erased > 0 || !text.is_empty() {
            cx.st.typed = cx.time;
        }
        // Like every wait, it ends by itself: after 10 s with no key.
        let mut keep = cx.time - cx.st.typed < WAIT;
        for p in &presses {
            match p {
                Press::Accept if keep => {
                    cx.out.push(Event::Set(id.clone(), Value::Text(value.clone())));
                    keep = false;
                }
                Press::Back => keep = false,
                _ => {}
            }
        }
        if keep {
            cx.st.typing = Some((id, value));
        }
        cx.st.focus.begin(&[]);
        cx.st.over.begin(&[]);
        return;
    }

    // Listening for an input: only cancelling gets through.
    let listening = rows_of(screen).into_iter().find_map(|r| match &r.control {
        Control::Binding { listening: Some(l), .. } => Some((r.id.clone(), l.hold_back)),
        _ => None,
    });
    if let Some((id, hold_back)) = listening {
        let since = cx.st.listening.as_ref().filter(|x| x.0 == id).map_or(cx.time, |x| x.1);
        cx.st.listening = Some((id.clone(), since));
        let held = input.back_held >= HOLD_BACK;
        let back = presses.contains(&Press::Back);
        // B may be the button wanted: the pad's short press is the caller's.
        let cancel = if hold_back && cx.st.source == Source::Pad { held } else { back };
        if cancel || cx.time - since >= WAIT {
            cx.out.push(Event::CancelListen(id));
        }
        cx.st.focus.begin(&[]);
        return;
    }
    cx.st.listening = None;

    let mut presses = presses;
    if let Some((id, since)) = cx.st.armed.clone() {
        if cx.time - since >= WAIT {
            cx.st.armed = None;
        } else if let Some(&p) = presses.first() {
            cx.st.armed = None;
            match p {
                Press::Accept => {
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

    let mut moves = Vec::new();
    if screen.over.is_some() {
        for p in presses {
            match p {
                Press::Back => {
                    if cx.st.open.take().is_none() {
                        cx.out.push(Event::Close);
                    }
                }
                _ => moves.extend(p.focus_nav()),
            }
        }
        if let Some(q) = query {
            let mut new = q.clone();
            edit(&mut new);
            if new != q {
                cx.out.push(Event::Query(new));
            }
        }
        cx.st.over.begin(&moves);
        cx.st.focus.begin(&[]);
        return;
    }
    for p in presses {
        match p.focus_nav() {
            Some(n) => moves.push(n),
            None => page_press(cx, screen, p),
        }
    }
    cx.st.focus.begin(&moves);
}

/// A press that is not a move, on the page itself.
fn page_press(cx: &mut Cx, screen: &Screen, p: Press) {
    let row = match focused_of(screen, cx.st.focus.focused()) {
        Focused::Row(r) => Some(r),
        _ => None,
    };
    let usable = row.filter(|r| r.unavailable.is_none());
    let step = |at: usize, d: i32, n: usize| rows::wrap(at, d, n);
    let d = if matches!(p, Press::SectionPrev | Press::SubPrev) { -1 } else { 1 };
    match (p, &screen.layout) {
        (Press::Back, _) => cx.out.push(Event::Back),
        (Press::SectionPrev | Press::SectionNext, Layout::Page(page)) if page.sections.len() > 1 => {
            cx.out.push(Event::Section(step(page.section, d, page.sections.len())))
        }
        (Press::SubPrev | Press::SubNext, Layout::Page(page)) if page.sub_tabs.len() > 1 => {
            cx.out.push(Event::SubTab(step(page.sub_tab, d, page.sub_tabs.len())))
        }
        // In the dock LB and RB change tab, and Y hides.
        (Press::SectionPrev | Press::SectionNext, Layout::Dock(dock)) if dock.tabs.len() > 1 => {
            cx.out.push(Event::SubTab(step(dock.tab, d, dock.tabs.len())))
        }
        (Press::Extra | Press::Tune, Layout::Dock(dock)) => cx.out.push(Event::DockHidden(!dock.hidden)),
        (Press::SaveFor, _) => {
            if let Some(r) = usable.filter(|r| r.scope == spec::Scope::PerGame) {
                cx.out.push(Event::SaveFor(r.id.clone()));
            }
        }
        (Press::Extra | Press::Options, _) if matches!(usable.map(|r| &r.control), Some(Control::Binding { options, .. }) if !options.is_empty()) => {
            if let Some(r) = usable {
                cx.open(Open { row: r.id.clone(), options: true });
            }
        }
        (Press::Extra | Press::Tune, _) => {
            if let Some(r) = usable.filter(|r| r.dock) {
                cx.out.push(Event::Tune(r.id.clone()));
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
