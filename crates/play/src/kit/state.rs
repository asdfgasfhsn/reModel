//! What the kit keeps between frames: the focus, what it is waiting for, and
//! the input last used. None of it is the caller's data.

use super::{Press, Toast};
use crate::focus::Focus;
use egui::{Id, Response, TextureId, Ui};
use std::collections::{HashMap, HashSet};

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
/// A trigger down this long is held, not tapped.
pub const TAP: f64 = 0.25;
/// How fast a held trigger moves Compare's divider, pictures a second.
pub const SWEEP: f32 = 0.8;

/// A dock trigger that is down.
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    /// -1: LT, 1: RT.
    pub dir: i8,
    pub since: f64,
    pub swept: bool,
}

/// An overlay the kit opened itself: a List's choices or a Binding's options.
#[derive(Clone, Debug)]
pub struct Open {
    pub row: String,
    pub options: bool,
}

#[derive(Default)]
pub struct State {
    /// How far across a page under the header stands from its place, and
    /// whether it is only seen leaving.
    pub shift: f32,
    pub leaving: bool,
    /// The Wall's focused tile, as it was last drawn.
    pub tile: Option<egui::Rect>,
    /// Draws the page's device figure where the panel keeps room, at a scale.
    pub figure: Option<super::DrawFigure>,
    /// The art of [`super::Kit::pad_drawing`].
    pub pad_art: Option<((crate::figure::Art, bool), egui::TextureHandle)>,
    /// The Players page's pictures, by picture and whether printed.
    pub seat_art: Vec<((super::spec::SeatPicture, bool), Option<egui::TextureHandle>)>,
    /// How its cards stood when last drawn.
    pub seat_places: super::seats::Places,
    pub focus: Focus,
    /// The overlay's own focus, so the page keeps its place beneath.
    pub over: Focus,
    pub open: Option<Open>,
    /// The overlay on screen (to start its focus once).
    pub over_key: Option<String>,
    pub armed: Option<(String, f64)>,
    /// The Text row being typed into, and what it holds.
    pub typing: Option<(String, String)>,
    /// The on-screen keyboard, while it is up.
    pub board: Option<super::keyboard::Board>,
    /// When typing last heard a key.
    pub typed: f64,
    /// The Text row asked to be typed into ([`super::Kit::edit`]).
    pub edit: Option<String>,
    /// The row listening, since when, and the prompt it showed: a new prompt
    /// ("now let go") starts the wait again.
    pub listening: Option<(String, f64, String)>,
    pub source: Source,
    /// The page on screen, and where each was left.
    pub page: String,
    pub remember: HashMap<String, Id>,
    /// When the step on screen last changed.
    pub step_changed: f64,
    pub toasts: Vec<(Toast, f64)>,
    /// Presses clicked in the hint bar, for the next frame.
    pub queued: Vec<Press>,
    /// Each handle's texture, the part of it shown, and that part's aspect
    /// (0: stretched to the box it is shown in).
    pub pictures: HashMap<u64, (TextureId, egui::Rect, f32)>,
    /// The detail panel's preview was painted this frame.
    pub picture_box: bool,
    /// Text blocks' scroll, lines.
    pub scrolled: HashMap<String, usize>,
    /// The wheel's turn not yet a whole line.
    pub wheel: f32,
    /// The egui frame the kit was last shown in, and the one it came up in.
    pub frame: Option<u64>,
    pub fresh: Option<u64>,
    /// Every key is the kit's ([`super::Kit::holds_keys`]).
    pub holds: bool,
    /// Keys still down from a listening wait: presses are ignored until they
    /// are all up.
    pub swallow: HashSet<egui::Key>,
    /// A mouse press held on a dock cell's arrow, and its repeats so far.
    pub hold: Option<(String, i64)>,
    pub trigger: Option<Trigger>,
    /// The slider the mouse is dragging.
    pub drag: Option<String>,
    /// The game's page: how far its picture has grown, when it opened, and
    /// its row of saves (where it is scrolled to, the card last lit).
    pub game_grow: super::motion::Value,
    pub game_since: Option<f64>,
    pub game_row: super::motion::Value,
    pub game_card: usize,
    /// How far the wheel has moved the covers' row on from the focus.
    pub game_wheel: f32,
    /// The covers wanting pictures: those in view and near it.
    pub shelf_near: (usize, usize),
    /// The launcher's header and the places under it.
    pub marquee: super::marquee::State,
    pub together: super::together::State,
    /// A row, device or slot the caller asked to focus.
    pub seek: Option<String>,
    /// Search's field: what the caller last said, and what it holds.
    pub search: Option<(String, String)>,
}

/// What happened to a focusable thing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub focused: bool,
    /// Left and right presses it took.
    pub steps: i32,
    /// Those presses are a held direction repeating.
    pub held: bool,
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
        // While listening, the mouse moves nothing.
        let clicked = (r.clicked() && self.listening.is_none()).then(|| r.interact_pointer_pos()).flatten();
        if clicked.is_some() {
            focus.focus_to(r.id);
            self.seek = None;
        }
        Hit { focused: focus.focused() == Some(r.id), steps, held: focus.held, accepted, clicked }
    }
}
