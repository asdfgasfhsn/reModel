//! The one column grid. Every row, in every layout and state, is laid out
//! from these numbers, so names and group headings share a left edge, marks
//! have their own column and every value ends on one right edge. All sizes
//! are design points (the window is 720 high).

use egui::Rect;

/// Row heights: on a page and in a step, in the side panel, in an overlay.
pub const ROW_H: f32 = 48.0;
pub const SIDE_ROW_H: f32 = 38.0;
/// Between a side panel's rows: the focus ring's room.
pub const SIDE_ROW_GAP: f32 = 4.0;
/// Between the side panel's blocks, where the rule is.
pub const SIDE_BLOCK_GAP: f32 = 11.0;
/// Where its rows start: clear of the heading, a focused first row's ring too.
pub const SIDE_ROWS_TOP: f32 = 87.0;
pub const OVER_ROW_H: f32 = 44.0;
/// An Info row in a step's column.
pub const STEP_INFO_H: f32 = 42.0;
/// Over a group that has no heading.
pub const GROUP_GAP: f32 = 24.0;
pub const ROW_GAP: f32 = 6.0;
/// The corners (docs/ui-kit.md, "Shapes"): boxes, and the small parts under
/// 24 high. Slanted and edge-to-edge parts have none.
pub const RADIUS: f32 = 4.0;
pub const SMALL: f32 = 2.0;
/// Past a value's right end: the chosen row's right arrow, or a link's mark,
/// in a place of its own, so that no value moves.
pub const SLOT: f32 = 18.0;

/// From a row's left edge to its name, a group heading, a card's title.
pub const NAME_PAD: f32 = 18.0;
/// The side panel's (its game name, heading and version share it).
pub const SIDE_NAME_PAD: f32 = 16.0;
/// From a value's right end to the row's right edge.
pub const VALUE_PAD: f32 = NAME_PAD;
pub const SIDE_VALUE_PAD: f32 = 12.0;
/// Between the name, mark and value slots.
pub const GAP: f32 = 12.0;
/// The value column: on a page, at 4:3, in the side panel.
pub const VALUE_W: f32 = 264.0;
pub const VALUE_W_NARROW: f32 = 220.0;
pub const VALUE_W_SIDE: f32 = 156.0;
/// The changed mark's square.
pub const SQUARE: f32 = 8.0;

/// The frame of a page and of a step: one left and one right text edge,
/// shared by the bar's heading, the sub-tabs, group headings, row names, the
/// 4:3 help and the first hint (left) and by the game's name, the detail
/// panel and, at 4:3, the values (right). Rows, cards and focus rings reach
/// [`NAME_PAD`] outside it on each side. The frame is as wide as the window
/// less a margin, and centred where that would be more than [`FRAME_W`].
pub const FRAME_MARGIN_NARROW: f32 = 32.0;
pub const FRAME_MARGIN_MIN: f32 = 28.0;
pub const FRAME_MARGIN: f32 = 64.0;
pub const FRAME_W: f32 = 1440.0;

/// The frame's left and right text edges across `screen`, screen points.
pub fn frame(screen: Rect, s: f32) -> (f32, f32) {
    let w = screen.width() / s;
    // (16:10's margin grows to 16:9's as the window widens.)
    let margin =
        if w < NARROW { FRAME_MARGIN_NARROW } else { ((w - 1152.0) / 2.0).clamp(FRAME_MARGIN_MIN, FRAME_MARGIN) };
    let half = (w - 2.0 * margin).min(FRAME_W) * s / 2.0;
    (screen.center().x - half, screen.center().x + half)
}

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
/// The heading in a page's bar.
pub const HEADING_SIZE: f32 = 22.0;
pub const CAP_SIZE: f32 = 14.0;

/// Under this many points wide (4:3) the detail panel goes.
pub const NARROW: f32 = 1100.0;
/// A cover beside the rows of a narrow page.
pub const COVER_W: f32 = 230.0;
/// From this many points wide (21:9) the detail panel grows.
pub const WIDE: f32 = 1500.0;

/// The settings page: the bar, the hint bar, the list and detail widths.
pub const BAR_H: f32 = 60.0;
pub const HINT_H: f32 = 48.0;
pub const LIST_W: f32 = 760.0;
pub const LIST_W_STAGE: f32 = 600.0;
/// The stage's columns at 21:9.
pub const LIST_W_STAGE_WIDE: f32 = 680.0;
pub const DETAIL_W: f32 = 380.0;
/// The detail panel narrows to this before the rows give way.
pub const DETAIL_W_MIN: f32 = 340.0;
pub const COLUMN_GAP: f32 = 36.0;
pub const COLUMN_GAP_WIDE: f32 = 56.0;
/// The least between the columns.
pub const COLUMN_GAP_MIN: f32 = 20.0;
/// A sub-page's line above the rows.
pub const SUB_H: f32 = 42.0;

/// A step column's first line (a box's title or a group's heading): its
/// baseline under the column's top.
pub const STEP_TITLE_BASE: f32 = 28.0;

/// The side panel's width.
pub const SIDE_W: f32 = 340.0;
/// The dock.
pub const DOCK_W: f32 = 1180.0;
pub const CELL_H: f32 = 58.0;
pub const DOCK_BUTTON_H: f32 = 40.0;
/// Overlay list and Question widths.
pub const LIST_OVER_W: f32 = 520.0;
pub const QUESTION_W: f32 = 460.0;

/// The start page: its column, the logo's height and middle, and the
/// heading's baseline, design points from the top.
pub const START_W: f32 = 680.0;
pub const LOGO_H: f32 = 112.0;
pub const LOGO_MIDDLE: f32 = 122.0;
pub const START_HEADING_BASE: f32 = 253.0;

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
    /// Where values end, and the slot after it ends.
    pub value_right: f32,
    pub slot_right: f32,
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
    let slot_right = rect.right() - r * s;
    let value_right = slot_right - SLOT * s;
    let value_left = value_right - w * s;
    Slots {
        name_x: rect.left() + l * s,
        mark_x: value_left - GAP * s,
        value_left,
        value_right,
        slot_right,
        baseline: rect.center().y + BASELINE * s,
    }
}
