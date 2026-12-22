//! What the kit keeps between frames: the focus, what it is waiting for, and
//! the input last used. None of it is the caller's data.

use super::{Press, Toast};
use crate::focus::Focus;
use egui::{Id, Response, TextureId, Ui};
use std::collections::HashMap;

/// Which caps the hint bar shows: the input used last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Keys,
    Pad,
}

/// A wait ends by itself after this long, seconds.
pub const WAIT: f64 = 10.0;
/// How long a new step ignores Next, seconds.
pub const STEP_GUARD: f64 = 0.5;
/// How long B is held to cancel listening where it may be the answer.
pub const HOLD_BACK: f32 = 1.0;

/// An overlay the kit opened itself: a List's choices or a Binding's options.
#[derive(Clone, Debug)]
pub struct Open {
    pub row: String,
    pub options: bool,
}

#[derive(Default)]
pub struct State {
    pub focus: Focus,
    /// The overlay's own focus, so the page keeps its place beneath.
    pub over: Focus,
    pub open: Option<Open>,
    /// The overlay on screen (to start its focus once).
    pub over_key: Option<String>,
    pub armed: Option<(String, f64)>,
    pub typing: Option<(String, String)>,
    /// When typing last heard a key.
    pub typed: f64,
    pub listening: Option<(String, f64)>,
    pub source: Source,
    /// The page on screen, and where each was left.
    pub page: String,
    pub remember: HashMap<String, Id>,
    /// When the step on screen last changed.
    pub step_changed: f64,
    pub toasts: Vec<(Toast, f64)>,
    /// Presses clicked in the hint bar, for the next frame.
    pub queued: Vec<Press>,
    pub pictures: HashMap<u64, TextureId>,
    /// Text blocks' scroll, lines.
    pub scrolled: HashMap<String, usize>,
}

/// What happened to a focusable thing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub focused: bool,
    /// Left and right presses it took.
    pub steps: i32,
    /// A or Enter.
    pub accepted: bool,
    /// The mouse: where it was clicked.
    pub clicked: Option<egui::Pos2>,
}

impl State {
    /// Register `r` with the page's focus (or the overlay's, `over`) and say
    /// what happened to it. A click focuses it.
    pub fn hit(&mut self, ui: &Ui, r: &Response, steps: bool, over: bool) -> Hit {
        let focus = if over { &mut self.over } else { &mut self.focus };
        let (steps, accepted) = focus.custom(ui, r, steps);
        let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten();
        if clicked.is_some() {
            focus.focus_to(r.id);
        }
        Hit { focused: focus.focused() == Some(r.id), steps, accepted, clicked }
    }
}
