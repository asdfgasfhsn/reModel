//! What a frame laid out: every text the kit set and every row's edges, for
//! the grid and text tests.

use egui::Rect;

/// What a text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A row's name (or a cell's): never shortened.
    Name,
    Value,
    Mark,
    /// A group heading or a column's title.
    Heading,
    /// An Unavailable row's reason.
    Reason,
    /// A key cap's letters (14 points).
    Cap,
    Help,
    Other,
}

#[derive(Clone, Debug)]
pub struct Text {
    pub text: String,
    pub role: Role,
    /// Design points.
    pub size: f32,
    /// Where its glyphs are.
    pub ink: Rect,
    /// What it must stay inside.
    pub within: Rect,
    pub baseline: f32,
    /// Cut short with an ellipsis.
    pub elided: bool,
}

/// One row as drawn: its edges as painted, not as planned.
#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub kind: &'static str,
    pub rect: Rect,
    pub name_left: f32,
    pub name_right: f32,
    pub name_baseline: f32,
    /// The right end of what shows the value.
    pub value_end: f32,
    pub value_start: f32,
    /// None: the value holds no text.
    pub value_baseline: Option<f32>,
    pub mark_end: Option<f32>,
    pub mark_start: Option<f32>,
}

/// Filled only in tests.
#[derive(Clone, Debug, Default)]
pub struct Log {
    /// The box of everything painted by the pen, in order.
    pub painted: Vec<Rect>,
    pub texts: Vec<Text>,
    pub rows: Vec<Row>,
    /// The left edge of each group heading.
    pub headings: Vec<f32>,
    /// Items drawn focused (there must be one), each with what clipped it.
    pub focused: Vec<(Rect, Rect)>,
}
