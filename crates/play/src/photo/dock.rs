//! Photo mode's dock: the kit's live dock, never a panel over the picture,
//! with the tabs Camera, Time, Focus, Look, Effects and Frame. LB and RB
//! switch tabs; left and right walk the cells and up and down change the one
//! focused; A takes the photo wherever the focus is, but on a button (Reset,
//! Save this moment); LT and RT zoom. The picture the shot is drawn from never
//! includes any of this.

use super::{Action, Mode, Row};
use crate::kit::spec::{self, Control, Layout, Screen};
use crate::kit::{Event, Input, Kit, Press, Source, Value};
use crate::launcher::Nav;
use crate::look::pal;
use egui::{vec2, Color32, Id, Order, Rect, Stroke};
use std::time::Instant;

/// The ids of the cells that are buttons, of the grid's and of the time strip.
const GRID: &str = "grid";
const SAVE: &str = "save";
const FRAME: &str = "frame";

/// Photo mode's own keys, where the arrows move the camera.
const KEYS: [(Press, &str); 9] = [
    (Press::SectionPrev, "["),
    (Press::SectionNext, "]"),
    (Press::Up, "PgUp"),
    (Press::Down, "PgDn"),
    (Press::Left, ","),
    (Press::Right, "."),
    (Press::SubPrev, "Z"),
    (Press::SubNext, "X"),
    (Press::Extra, "H"),
];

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
    /// ids and the one with the focus.
    pub top: f32,
    pub height: f32,
    /// What of the window the dock's strip covers (none while hidden).
    pub rect: Option<Rect>,
    pub cells: Vec<String>,
    pub focused: Option<String>,
    /// The hint bar as drawn.
    pub foot: Option<Rect>,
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

/// What the setting does.
fn help_of(row: Row) -> &'static str {
    match row {
        Row::Frame => "The moment photographed.",
        Row::Zoom => "A higher zoom is a narrower view, as with a longer lens.",
        Row::Roll => "Tilts the camera to one side or the other.",
        Row::Near => "Geometry closer to the camera than this is not drawn, to see past what is in the way.",
        Row::Reset => "Puts the camera back where the game had it.",
        Row::Dof => "Blurs what is nearer or farther than the focus distance.",
        Row::Focus => "The distance that is sharp. A double-click on the picture sets it too.",
        Row::Aperture => "The wider the opening, the stronger the blur.",
        Row::Bokeh => "The shape that out-of-focus points of light take.",
        Row::Exposure => "Makes the whole picture lighter or darker.",
        Row::Contrast => "How far the darks and lights stand apart.",
        Row::Saturation => "How strong the colours are.",
        Row::Warmth => "Shifts the colours towards orange or blue.",
        Row::Tint => "Shifts the colours towards magenta or green.",
        Row::Shading => "How light is spread across the polygons.",
        Row::Vignette => "Darkens the corners.",
        Row::Grain => "Adds the grain of film.",
        Row::Aberration => "Fringes of colour towards the edges, as from a cheap lens.",
        Row::Bloom => "A glow round the bright parts.",
        Row::Blur => "Motion blur: more frames of movement averaged into one.",
        Row::Shutter => "How much of each frame's time the motion blur covers.",
        Row::Letterbox => "Black bars that crop the photo to a wider shape.",
        Row::Resolution => "The size the photo is rendered at.",
        Row::Hud => "The game's own overlay: scores, timers and maps.",
        Row::Background => "The game's 2D backdrop behind the 3D.",
        Row::Depth => "Sorts surfaces by distance, dot by dot, in place of the board's polygon order.",
    }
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
        .help(help_of(row))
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
                span: 5,
            };
            // The strip, and the button that saves the moment shown.
            let mut time = spec::Row::info(FRAME, "Time", "").help("The moment photographed.");
            time.control = strip;
            let save =
                spec::Row::action(SAVE, "Save this moment", "F5", false).help("Keeps this moment as a save state.");
            return vec![time, save];
        }
        let mut cells: Vec<_> =
            self.tab.rows().iter().copied().filter(|r| self.shows(*r)).map(|r| self.cell(r)).collect();
        if self.tab == Tab::Frame {
            let grid = spec::Row::switch(GRID, "Grid", ["Off", "On"], usize::from(self.dock.grid))
                .help("A rule-of-thirds grid over the picture. It is not in the photo.");
            cells.push(grid);
        }
        cells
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
        // (A held direction stops at the ends.)
        let pad: Vec<(Nav, bool)> = navs.into_iter().map(|n| (n, matches!(n, Nav::Up | Nav::Down))).collect();
        let screen = Screen {
            layout: Layout::Dock(spec::Dock {
                scope: format!("Photo mode · {readout}"),
                scope_narrow: "Photo mode".into(),
                tabs: tabs.iter().map(|t| t.name().to_string()).collect(),
                tab: tabs.iter().position(|t| *t == self.tab).unwrap_or(0),
                cells,
                accept: Some("Take photo".into()),
                triggers: Some("Zoom".into()),
                keys: &KEYS,
                // (Either way it leaves photo mode, for the game.)
                back: if self.ui { "Back" } else { "Back to the game" }.into(),
                note: readout.into(),
                hidden: !self.ui,
                ..Default::default()
            }),
            over: None,
        };
        self.dock.kit.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        let frame = self.dock.kit.show(ctx, &screen, &Input { pad: &pad, ..Input::default() });
        self.dock.rect = frame.dock;
        self.dock.foot = frame.foot;
        let whole = frame.dock.filter(|_| self.ui);
        self.dock.top = whole.map_or(ctx.content_rect().bottom(), |r| r.top());
        self.dock.height = whole.map_or(0.0, |r| r.height());
        self.dock.focused = self.dock.kit.focused_row(&screen).map(String::from);
        for event in frame.events {
            let row = |id: &str| self.tab.rows().iter().copied().find(|r| id_of(*r) == id);
            match event {
                Event::Set(id, Value::Index(n)) if id == GRID => self.dock.grid = n != 0,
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
                Event::DockAccept => actions.push(Action::Take),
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
    let line = Stroke::new(1.0, pal().light(90));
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
