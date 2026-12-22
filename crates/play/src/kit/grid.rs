//! The one column grid. Every row, in every layout and state, is laid out
//! from these numbers, so names and group headings share a left edge, marks
//! have their own column and every value ends on one right edge. All sizes
//! are design points (the window is 720 high).

use egui::Rect;

/// Row heights: on a page and in a step, in the side panel, in an overlay.
pub const ROW_H: f32 = 48.0;
pub const SIDE_ROW_H: f32 = 40.0;
pub const OVER_ROW_H: f32 = 44.0;
/// An Info row in a step's column.
pub const STEP_INFO_H: f32 = 42.0;
pub const ROW_GAP: f32 = 6.0;
pub const RADIUS: f32 = 12.0;

/// From a row's left edge to its name, a group heading, a card's title.
pub const NAME_PAD: f32 = 18.0;
/// The side panel's (its game name, heading and version share it).
pub const SIDE_NAME_PAD: f32 = 16.0;
/// From a value's right end to the row's right edge.
pub const VALUE_PAD: f32 = 14.0;
pub const SIDE_VALUE_PAD: f32 = 12.0;
/// Between the name, mark and value slots.
pub const GAP: f32 = 12.0;
/// The value column: on a page, at 4:3, in the side panel.
pub const VALUE_W: f32 = 264.0;
pub const VALUE_W_NARROW: f32 = 220.0;
pub const VALUE_W_SIDE: f32 = 156.0;
/// The changed mark's square.
pub const SQUARE: f32 = 8.0;

/// Page margins: the page's inset, which the bar's heading and the hint
/// bar share (and at 4:3), and step by step's content (and at 4:3).
pub const PAGE_INSET: f32 = 28.0;
pub const PAGE_INSET_NARROW: f32 = 14.0;
pub const STEPS_PAD: f32 = 32.0;
pub const STEPS_PAD_NARROW: f32 = 20.0;
/// The side panel's rows from its edge, its version line's and rows' room.
pub const SIDE_INSET: f32 = 10.0;
/// A toast's distance from the window's edge, and its width at most.
pub const TOAST_PAD: f32 = 16.0;
pub const TOAST_W: f32 = 640.0;
/// A slider's value text takes at least this, and its track at least this.
pub const NUMBER_W: f32 = 62.0;
pub const TRACK_MIN: f32 = 60.0;
/// Text under this many lines of a Text block, at 4:3 and elsewhere.
pub const TEXT_LINES_NARROW: usize = 3;
pub const TEXT_LINES: usize = 8;

/// Every row's text sits this far under the row's middle.
pub const BASELINE: f32 = 6.0;
/// Line height, as a multiple of the size.
pub const LINE: f32 = 1.3;

/// The smallest size of text that carries meaning, and the key caps'.
pub const TEXT: f32 = 16.0;
pub const NAME_SIZE: f32 = 18.0;
pub const CAP_SIZE: f32 = 14.0;

/// Under this many points wide (4:3) the detail panel goes.
pub const NARROW: f32 = 1100.0;
/// From this many points wide (21:9) the detail panel grows.
pub const WIDE: f32 = 1500.0;

/// The settings page: the bar, the hint bar, the list and detail widths.
pub const BAR_H: f32 = 60.0;
pub const HINT_H: f32 = 48.0;
pub const LIST_W: f32 = 760.0;
pub const LIST_W_STAGE: f32 = 600.0;
/// The stage's columns at 21:9.
pub const LIST_W_STAGE_WIDE: f32 = 680.0;
pub const DETAIL_W_STAGE_WIDE: f32 = 760.0;
pub const DETAIL_W: f32 = 380.0;
pub const DETAIL_W_WIDE: f32 = 520.0;
/// The detail panel narrows to this before the rows give way.
pub const DETAIL_W_MIN: f32 = 340.0;
pub const COLUMN_GAP: f32 = 36.0;
pub const COLUMN_GAP_WIDE: f32 = 56.0;
/// The least between the columns and beside them.
pub const COLUMN_GAP_MIN: f32 = 20.0;
pub const PAGE_PAD_MIN: f32 = 16.0;
/// A sub-page's line above the rows.
pub const SUB_H: f32 = 42.0;

/// A step column's first line (a box's title or a group's heading): its
/// baseline under the column's top.
pub const STEP_TITLE_BASE: f32 = 28.0;

/// The side panel's width.
pub const SIDE_W: f32 = 340.0;
/// Step by step's content, at most.
pub const STEPS_W: f32 = 1240.0;
/// The dock.
pub const DOCK_W: f32 = 1180.0;
pub const CELL_H: f32 = 58.0;
pub const DOCK_BUTTON_H: f32 = 40.0;
/// Overlay list and Question widths.
pub const LIST_OVER_W: f32 = 520.0;
pub const QUESTION_W: f32 = 460.0;

pub const BUTTON_H: f32 = 44.0;
pub const PRESET_H: f32 = 62.0;
pub const PRESET_COLUMNS: usize = 3;

/// Which grid a row is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Page,
    Side,
    Over,
    /// An Info row in a step's column.
    StepInfo,
}

impl Style {
    pub fn height(self) -> f32 {
        match self {
            Style::Page => ROW_H,
            Style::Side => SIDE_ROW_H,
            Style::Over => OVER_ROW_H,
            Style::StepInfo => STEP_INFO_H,
        }
    }
}

/// A row's slots, in screen points.
#[derive(Clone, Copy, Debug)]
pub struct Slots {
    /// The name's left edge.
    pub name_x: f32,
    /// Where marks end: the mark column's right edge.
    pub mark_x: f32,
    /// The value column.
    pub value_left: f32,
    pub value_right: f32,
    /// The baseline of every text in the row.
    pub baseline: f32,
}

/// The slots of the row `rect` at UI scale `s`; `narrow` at 4:3.
pub fn slots(rect: Rect, s: f32, style: Style, narrow: bool) -> Slots {
    let (l, r, w) = match style {
        Style::Page => (NAME_PAD, VALUE_PAD, if narrow { VALUE_W_NARROW } else { VALUE_W }),
        Style::Side => (SIDE_NAME_PAD, SIDE_VALUE_PAD, VALUE_W_SIDE),
        // An overlay is 520 wide whatever the window.
        Style::Over => (NAME_PAD, VALUE_PAD, VALUE_W_SIDE),
        // Flat, but on the same edges as the rows beside and below.
        Style::StepInfo => (NAME_PAD, VALUE_PAD, VALUE_W),
    };
    let value_right = rect.right() - r * s;
    let value_left = value_right - w * s;
    Slots {
        name_x: rect.left() + l * s,
        mark_x: value_left - GAP * s,
        value_left,
        value_right,
        baseline: rect.center().y + BASELINE * s,
    }
}
