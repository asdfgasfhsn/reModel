//! What goes in (presses) and what comes out (events). The kit reads the
//! keyboard and mouse from egui itself; the caller passes the pad's
//! [`Nav`]s.

use crate::launcher::Nav;

/// One press, from the pad, the keyboard or a click in the hint bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    /// A, Enter.
    Accept,
    /// B, Esc.
    Back,
    /// LB and RB, Shift+Tab and Tab.
    SectionPrev,
    SectionNext,
    /// LT and RT, PgUp and PgDn.
    SubPrev,
    SubNext,
    /// X, S.
    SaveFor,
    /// The pad's Y: the dock on dock rows, a binding's options.
    Extra,
    /// T.
    Tune,
    /// O.
    Options,
    /// Del.
    Remove,
    /// View, Ctrl+Z.
    Undo,
    /// "/".
    Find,
    /// Start or Enter on the on-screen keyboard.
    Done,
}

impl Press {
    pub fn from_nav(nav: Nav) -> Press {
        match nav {
            Nav::Up => Press::Up,
            Nav::Down => Press::Down,
            Nav::Left => Press::Left,
            Nav::Right => Press::Right,
            Nav::Accept => Press::Accept,
            Nav::Back | Nav::Start | Nav::Settings => Press::Back,
            Nav::PrevGroup => Press::SectionPrev,
            Nav::NextGroup => Press::SectionNext,
            Nav::PrevFilter => Press::SubPrev,
            Nav::NextFilter => Press::SubNext,
            Nav::Saves => Press::SaveFor,
            Nav::Continue => Press::Extra,
            Nav::View => Press::Undo,
        }
    }

    pub fn from_key(key: egui::Key, m: egui::Modifiers) -> Option<Press> {
        use egui::Key;
        Some(match key {
            Key::ArrowUp => Press::Up,
            Key::ArrowDown => Press::Down,
            Key::ArrowLeft => Press::Left,
            Key::ArrowRight => Press::Right,
            Key::Enter => Press::Accept,
            Key::Escape => Press::Back,
            Key::Tab if m.shift => Press::SectionPrev,
            Key::Tab => Press::SectionNext,
            Key::PageUp => Press::SubPrev,
            Key::PageDown => Press::SubNext,
            Key::S if !m.command => Press::SaveFor,
            Key::T => Press::Tune,
            Key::O => Press::Options,
            Key::Delete => Press::Remove,
            Key::Z if m.command => Press::Undo,
            Key::Slash => Press::Find,
            _ => return None,
        })
    }

    /// The same as a pad [`Nav`], for the presses that move focus.
    pub(super) fn focus_nav(self) -> Option<Nav> {
        Some(match self {
            Press::Up => Nav::Up,
            Press::Down => Nav::Down,
            Press::Left => Nav::Left,
            Press::Right => Nav::Right,
            Press::Accept => Nav::Accept,
            _ => return None,
        })
    }
}

/// What the caller hands in each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input<'a> {
    /// The pad's presses this frame (not the keyboard's: the kit reads
    /// those from egui), as they come from the pad: not through
    /// [`Nav::view_as_back`], or View could not undo. Each says whether it
    /// is a held direction repeating, which stops at the ends.
    pub pad: &'a [(Nav, bool)],
    /// `pad`'s presses are the keyboard's, read by the caller: the caps
    /// shown stay the keys'.
    pub from_keys: bool,
    /// How long B has been held, seconds (0: not held).
    pub back_held: f32,
    /// LT and RT are down.
    pub triggers: [bool; 2],
    /// The screen is seen under something else and takes nothing: no key,
    /// no press, and typing into a row ends. Its focus stays where it is.
    pub deaf: bool,
}

/// What a row was set to.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A Stepper's, Switch's, List's or Presets' choice.
    Index(usize),
    Number(f32),
    Text(String),
}

/// What the player did. The caller applies it; the kit changes nothing of
/// the caller's.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Set(String, Value),
    /// A link followed or an action confirmed.
    Activate(String),
    /// A binding wants an input.
    Listen(String),
    CancelListen(String),
    /// A binding's option, by its index.
    Option(String, usize),
    /// One level back.
    Back,
    /// Back on a step that leads to the one before it.
    PreviousStep,
    /// LB at the first tab of a page under the Marquee header.
    Before,
    /// A section or a sub-tab chosen, or a step of those over a picture.
    Section(usize),
    SubTab(usize),
    /// Remove this game's own value.
    Remove(String),
    Undo,
    Find,
    /// A save slot chosen.
    Slot(String),
    /// A Device card's button, by its index.
    Device(String, usize),
    /// A button of a step or of a Question, by its index.
    Button(usize),
    /// An item of the caller's Overlay list, by its index.
    Choose(usize),
    /// Close the caller's overlay.
    Close,
    /// Search's text changed.
    Query(String),
    /// A toast's button, by the toast's id.
    ToastButton(String),
    DockHidden(bool),
    /// A on a dock that gives it one job.
    DockAccept,
    /// LT or RT on a dock that sweeps: a tap (None), or a hold, by how far
    /// along the picture to move this frame (left is negative).
    Compare(Option<f32>),
    /// A page's or a step's own action ([`super::spec::Page::actions`]), by its index.
    PageAction(usize),
}
