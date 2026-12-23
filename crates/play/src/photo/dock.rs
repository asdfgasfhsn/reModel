//! Photo mode's dock: the kit's live dock along the bottom edge, never a
//! panel over the picture. A row of cells for the active tab's settings,
//! below it Hide, the tabs (Camera, Time, Focus, Look, Effects, Frame), the
//! thirds grid, "Take photo" and Back. LB and RB switch tabs; on the pad the
//! d-pad's up and down walk the cells and left and right change the one
//! focused (or move along the bar); A on a value takes the photo, on a
//! button presses it. The picture the shot is drawn from never includes any
//! of this.

use super::{Action, Mode, Row};
use crate::kit::spec::{self, Control, Layout, Screen};
use crate::kit::{Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use egui::{vec2, Color32, Id, Order, Rect, Stroke};
use std::time::Instant;

/// The dock and its margin, in design points: the strip it takes at most.
#[cfg(test)]
pub const FOOTPRINT: f32 = 140.0;
/// The dock's width at most.
#[cfg(test)]
const WIDTH: f32 = 1180.0;
/// The most cells a row has: the time strip takes all but its button's.
const COLUMNS: usize = 6;
/// The ids of the cells that are buttons, and of the time strip.
const SAVE: &str = "save";
const FRAME: &str = "frame";

/// The dock's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Camera,
    Time,
    Focus,
    Look,
    Effects,
    Frame,
}

pub const TABS: [Tab; 6] = [Tab::Camera, Tab::Time, Tab::Focus, Tab::Look, Tab::Effects, Tab::Frame];

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Tab::Camera => "Camera",
            Tab::Time => "Time",
            Tab::Focus => "Focus",
            Tab::Look => "Look",
            Tab::Effects => "Effects",
            Tab::Frame => "Frame",
        }
    }

    /// The settings on this tab, in order (those that do nothing as
    /// things are are left out, and a tab with none is not shown).
    pub fn rows(self) -> &'static [Row] {
        match self {
            Tab::Camera => &[Row::Zoom, Row::Roll, Row::Near, Row::Reset],
            Tab::Time => &[Row::Frame],
            Tab::Focus => &[Row::Dof, Row::Focus, Row::Aperture, Row::Bokeh],
            Tab::Look => &[Row::Exposure, Row::Contrast, Row::Saturation, Row::Warmth, Row::Tint, Row::Shading],
            Tab::Effects => &[Row::Vignette, Row::Grain, Row::Aberration, Row::Bloom, Row::Blur, Row::Shutter],
            Tab::Frame => &[Row::Letterbox, Row::Resolution, Row::Hud, Row::Background, Row::Depth],
        }
    }
}

/// The dock's state between redraws.
#[derive(Default)]
pub struct Dock {
    kit: Kit,
    /// Navigation presses (pad, keys) for the next redraw.
    pub navs: Vec<Nav>,
    /// The rule-of-thirds grid over the picture.
    pub grid: bool,
    /// The d-pad direction held: pressed at, repeated at.
    pub held: Option<(Nav, Instant, Instant)>,
    /// The dock as last drawn: its top edge and height (points), the cells'
    /// ids, the one with the focus and the last that had it.
    pub top: f32,
    pub height: f32,
    /// What of the window is the dock's (hidden: its two buttons).
    pub rect: Option<Rect>,
    pub cells: Vec<String>,
    pub focused: Option<String>,
    last_cell: Option<String>,
}

/// A setting's cell id.
fn id_of(row: Row) -> String {
    match row {
        Row::Frame => FRAME.into(),
        row => format!("{row:?}"),
    }
}

/// The name as the dock writes it (short: a cell is a sixth of the dock).
fn name_of(row: Row, name: &str) -> String {
    match row {
        Row::Aberration => "Aberration",
        Row::Bokeh => "Bokeh",
        Row::Aperture => "Aperture",
        _ => name,
    }
    .to_string()
}

/// The value as the dock writes it.
fn value_of(row: Row, value: String) -> String {
    match row {
        Row::Zoom => value.trim_end_matches(" zoom").to_string(),
        Row::Near => value.trim_end_matches(" of the scene").to_string(),
        Row::Shutter => value.trim_end_matches(" of a frame").to_string(),
        Row::Shading => value.replace("The game's setting", "Game's"),
        _ => value,
    }
}

/// `picture` with the letterbox's bars taken off: where the photo is.
pub fn framed(picture: Rect, letterbox: f32) -> Rect {
    if letterbox <= 0.0 || picture.height() <= 0.0 {
        return picture;
    }
    let (w, h) = (picture.width(), picture.height());
    let size = if letterbox > w / h { vec2(w, w / letterbox) } else { vec2(h * letterbox, h) };
    Rect::from_center_size(picture.center(), size)
}

impl Mode {
    /// The setting's cell: a switch, a button, or its value between arrows.
    fn cell(&self, row: Row) -> spec::Row {
        let (name, value) = self.text(row);
        let (id, name, value) = (id_of(row), name_of(row, name), value_of(row, value));
        let switch = |names: [&str; 2], on: bool| spec::Row::switch(&id, &name, names, usize::from(on));
        match row {
            Row::Reset => spec::Row::action(&id, &name, "", false),
            Row::Dof => switch(["Off", "On"], self.dof),
            Row::Depth => switch(["Off", "On"], self.opts.depth),
            Row::Hud => switch(["Hidden", "Shown"], self.opts.hud),
            Row::Background => switch(["Hidden", "Shown"], !self.opts.hide_base),
            // (A step either way of the value shown is a step of the setting.)
            _ => spec::Row::stepper(&id, &name, &["", &value, ""], 1),
        }
    }

    /// The tab's cells: those of its settings that do something now.
    fn cells(&self) -> Vec<spec::Row> {
        if let (Tab::Time, Some((a, _))) = (self.tab, self.range) {
            let span = self.live.saturating_sub(a).max(1) as f32;
            let at = self.wanted.unwrap_or(self.frame);
            let strip = Control::Strip {
                oldest: format!("−{:.1} s", self.live.saturating_sub(a) as f64 / model2::pacing::FPS),
                at: (at.saturating_sub(a) as f32 / span).clamp(0.0, 1.0),
                value: self.text(Row::Frame).1,
                span: COLUMNS - 1,
            };
            // The strip, and the last column's button to save the moment shown.
            let mut time = spec::Row::info(FRAME, "Time", "");
            time.control = strip;
            return vec![time, spec::Row::action(SAVE, "Save this moment", "F5", false)];
        }
        self.tab.rows().iter().copied().filter(|r| self.shows(*r)).map(|r| self.cell(r)).collect()
    }

    /// Carry out what the pad's presses mean to photo mode itself; the rest
    /// are the kit's, to be fed as they are.
    fn steer(&mut self, navs: Vec<Nav>, actions: &mut Vec<Action>) -> Vec<(Nav, bool)> {
        let mut rest = Vec::new();
        for nav in navs {
            let dock = &mut self.dock;
            let on = dock.focused.as_ref().and_then(|id| dock.cells.iter().position(|c| c == id));
            let to = match (nav, on) {
                (Nav::Up, Some(i)) => Some(i.saturating_sub(1)),
                (Nav::Down, Some(i)) if i + 1 < dock.cells.len() => Some(i + 1),
                // Up from the bar is back to the cell it came from.
                (Nav::Up, None) => {
                    Some(dock.last_cell.as_ref().and_then(|c| dock.cells.iter().position(|x| x == c)).unwrap_or(0))
                }
                // A on a value takes the photo.
                (Nav::Accept, Some(i)) if ![SAVE, &id_of(Row::Reset)].contains(&dock.cells[i].as_str()) => {
                    actions.push(Action::Take);
                    continue;
                }
                // (A held direction stops at the ends; so does a switch.)
                _ => {
                    rest.push((nav, matches!(nav, Nav::Left | Nav::Right)));
                    continue;
                }
            };
            if let Some(id) = to.and_then(|i| dock.cells.get(i).cloned()) {
                dock.kit.focus(&id);
                dock.focused = Some(id);
            }
        }
        rest
    }

    /// The dock over the photo: draws it, and returns what was asked for
    /// (taking a photo, leaving). `picture` is where the picture is in the
    /// window (the thirds grid goes over it), `readout` a line on the
    /// photo about to be taken.
    pub fn ui(&mut self, ctx: &egui::Context, picture: Rect, readout: &str) -> Vec<Action> {
        let mut actions = Vec::new();
        // (Photo mode's keys are its own: the kit is fed `navs` alone.)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        if self.dock.grid {
            paint_grid(ctx, framed(picture, self.look.letterbox));
        }
        let tabs = self.tabs();
        if !tabs.contains(&self.tab) {
            self.tab = tabs[0];
        }
        let cells = self.cells();
        self.dock.cells = cells.iter().map(|c| c.id.clone()).collect();
        let mut navs = std::mem::take(&mut self.dock.navs);
        // Hidden, the pad has only its own buttons (Y, B, the shutter).
        if !self.ui {
            navs.clear();
        }
        let pad = self.steer(navs, &mut actions);
        let grid = if self.dock.grid { "Grid on" } else { "Grid" };
        let screen = Screen {
            layout: Layout::Dock(spec::Dock {
                section: "Photo".into(),
                game: readout.into(),
                tabs: tabs.iter().map(|t| t.name().to_string()).collect(),
                tab: tabs.iter().position(|t| *t == self.tab).unwrap_or(0),
                cells,
                one_row: true,
                actions: vec![(grid.into(), None), ("Take photo".into(), None)],
                hidden: !self.ui,
                ..Default::default()
            }),
            over: None,
        };
        self.dock.kit.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        let frame = self.dock.kit.show(ctx, &screen, &Input { pad: &pad, back_held: 0.0 });
        self.dock.rect = frame.dock;
        let whole = frame.dock.filter(|_| self.ui);
        self.dock.top = whole.map_or(ctx.content_rect().bottom(), |r| r.top());
        self.dock.height = whole.map_or(0.0, |r| r.height());
        self.dock.focused = self.dock.kit.focused_row(&screen).map(String::from);
        if let Some(on) = self.dock.focused.clone().filter(|id| self.dock.cells.contains(id)) {
            self.dock.last_cell = Some(on);
        }
        for event in frame.events {
            let row = |id: &str| self.tab.rows().iter().copied().find(|r| id_of(*r) == id);
            match event {
                Event::Set(id, value) => match (row(&id), value) {
                    (Some(Row::Frame), Value::Number(f)) => {
                        if let Some((a, _)) = self.range {
                            self.wanted = Some(a + (f * self.live.saturating_sub(a) as f32).round() as u64);
                        }
                    }
                    // (A switch's 0 and 1, a stepper's 0 and 2: back and on.)
                    (Some(r), Value::Index(n)) => self.adjust(r, if n == 0 { -1 } else { 1 }),
                    _ => {}
                },
                Event::Activate(id) if id == SAVE => actions.push(Action::Save),
                Event::Activate(id) => {
                    if let Some(r) = row(&id) {
                        self.adjust(r, 1);
                    }
                }
                Event::SubTab(i) => self.tab = tabs.get(i).copied().unwrap_or(self.tab),
                Event::DockHidden(hidden) => self.ui = !hidden,
                Event::DockAction(0) => self.dock.grid = !self.dock.grid,
                Event::DockAction(_) => actions.push(Action::Take),
                Event::Back => actions.push(Action::Leave),
                _ => {}
            }
        }
        actions
    }
}

/// The thirds over `r`.
fn paint_grid(ctx: &egui::Context, r: Rect) {
    let p = ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("photo-thirds")));
    let line = Stroke::new(1.0, Color32::from_white_alpha(90));
    for k in 1..3 {
        let f = k as f32 / 3.0;
        let x = r.left() + r.width() * f;
        let y = r.top() + r.height() * f;
        p.vline(x, r.y_range(), line);
        p.hline(r.x_range(), y, line);
    }
}

#[cfg(test)]
mod tests;
