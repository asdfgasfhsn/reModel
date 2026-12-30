//! The keyboard and gamepad as a [`model2::input::PlayerInput`]: the
//! game's manifest names its bindings as W3C key codes and standard-pad
//! buttons and axes, mapped here onto winit and gilrs (and back, for
//! capturing what a player presses to remap a control).

use crate::steer::{Feel, Smoothing};
use gilrs::{Axis, Button};
use romset::bindings::joy::JoyToken;
use romset::bindings::Capture;
use romset::controls::AxisUse;
use romset::{PadAxis, PadButton, StickDirs};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use winit::keyboard::KeyCode;

/// How a deflection reads: its curve, and a dead zone and sensitivity in
/// percent. The player's tuning of the analog inputs (Controls page).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// What the stick does, one to one.
    #[default]
    Linear,
    /// Fine: a little finer than linear near the middle, full at the end
    /// (the steering default).
    Fine,
    /// Gentle: small movements count for less (finer control near the middle).
    Gentle,
    /// Quick: small movements count for more.
    Quick,
}

impl Curve {
    pub const ALL: [Curve; 4] = [Curve::Linear, Curve::Fine, Curve::Gentle, Curve::Quick];

    pub fn name(self) -> &'static str {
        match self {
            Curve::Linear => "linear",
            Curve::Fine => "fine",
            Curve::Gentle => "gentle",
            Curve::Quick => "quick",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Curve::Linear => "Linear",
            Curve::Fine => "Fine",
            Curve::Gentle => "Gentle",
            Curve::Quick => "Quick",
        }
    }

    pub fn parse(s: &str) -> Option<Curve> {
        Curve::ALL.into_iter().find(|c| c.name() == s)
    }

    /// The curve's shape on 0 to 1.
    fn shape(self, u: f32) -> f32 {
        match self {
            Curve::Linear => u,
            // Half straight, half cubed: finer than Linear around the middle,
            // not as flat as Gentle.
            Curve::Fine => 0.5 * u + 0.5 * u * u * u,
            Curve::Gentle => u * u,
            Curve::Quick => u.sqrt(),
        }
    }
}

/// Tuning of one kind of analog input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Response {
    /// Deflections up to this (percent of full) read as none.
    pub dead: u8,
    /// Percent of full deflection the largest deflection reaches (over 100
    /// reaches full before the end of the travel).
    pub sens: u8,
    pub curve: Curve,
}

impl Response {
    /// The most the dead zone can be, and the range of the sensitivity.
    pub const MAX_DEAD: u8 = 40;
    pub const SENS: std::ops::RangeInclusive<u8> = 50..=150;

    /// Sticks that aren't steering (aiming, flying): a 15% dead zone.
    pub const STICK: Response = Response { dead: 15, sens: 100, curve: Curve::Linear };
    /// Triggers and pedals: read as they are.
    pub const PEDAL: Response = Response { dead: 0, sens: 100, curve: Curve::Linear };
    /// Steering (a wheel, handlebar or bank on a stick): a small dead zone
    /// and a curve that is finer than linear near the middle.
    pub const STEER: Response = Response { dead: 8, sens: 100, curve: Curve::Fine };

    /// The reading for a deflection `v` (-1 to 1, or 0 to 1): none inside
    /// the dead zone; past it the curve over the rest of the travel,
    /// rescaled so the reading starts from none at the dead zone's edge
    /// (never a step there, whatever the curve) and reaches full at the
    /// end of the travel; times the sensitivity. With no dead zone, the
    /// Linear curve and 100% it gives `v` itself.
    pub fn apply(&self, v: f32) -> f32 {
        let dead = self.dead as f32 / 100.0;
        let a = v.abs();
        if a <= dead {
            return 0.0;
        }
        let u = ((a - dead) / (1.0 - dead)).clamp(0.0, 1.0);
        (self.curve.shape(u) * (self.sens as f32 / 100.0)).min(1.0).copysign(v)
    }
}

/// The player's tuning of the sticks, of steering and of the triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub stick: Response,
    pub steer: Response,
    pub pedal: Response,
    /// How much a steering stick is smoothed ([`crate::steer`]).
    pub smooth: Smoothing,
    /// The steering feel ([`crate::steer::Feel`]) of a pad stick, and the
    /// Custom feel's rates: frames to full lock and back to centre (0: no
    /// limit).
    pub feel: Feel,
    pub turn: u8,
    pub back: u8,
}

impl Tuning {
    /// The tuning for axis `a`; `steering`: it drives a steering input.
    pub fn for_axis(&self, a: PadAxis, steering: bool) -> Response {
        match (is_stick(a), steering) {
            (true, true) => self.steer,
            (true, false) => self.stick,
            (false, _) => self.pedal,
        }
    }

    /// Choose a steering feel. Moving from a preset to Custom starts its two
    /// rates from the preset's; the other rows stay the player's own.
    pub fn set_feel(&mut self, to: Feel) {
        if to == Feel::Custom && matches!(self.feel, Feel::Smooth | Feel::Arcade) {
            let p = self.shaping();
            (self.turn, self.back) = (p.turn, p.back);
        }
        self.feel = to;
    }
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            stick: Response::STICK,
            steer: Response::STEER,
            pedal: Response::PEDAL,
            smooth: Smoothing::default(),
            feel: Feel::default(),
            turn: 10,
            back: 6,
        }
    }
}

/// A gamepad that looks like a PlayStation one (by name or vendor) is
/// drawn with its sticks side by side, as its own are; any other as an
/// Xbox-style pad, the sticks offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadStyle {
    #[default]
    Offset,
    SideBySide,
}

impl PadStyle {
    /// How a pad button reads on a pad of this style.
    pub fn name(self, b: PadButton) -> &'static str {
        if self == PadStyle::Offset {
            return b.label();
        }
        match b {
            PadButton::South => "Cross",
            PadButton::East => "Circle",
            PadButton::West => "Square",
            PadButton::North => "Triangle",
            PadButton::LeftShoulder => "L1",
            PadButton::RightShoulder => "R1",
            PadButton::LeftTrigger => "L2",
            PadButton::RightTrigger => "R2",
            PadButton::Select => "Share",
            PadButton::Start => "Options",
            other => other.label(),
        }
    }

    /// The name in a boxed cap that reads `xbox` on an Xbox pad (Start is
    /// "Options" on a PlayStation one); any other cap as it is.
    pub fn key_cap(self, xbox: &'static str) -> &'static str {
        if self == PadStyle::Offset {
            return xbox;
        }
        use PadButton::{LeftShoulder, LeftTrigger, RightShoulder, RightTrigger, Select, Start};
        let all = [LeftShoulder, RightShoulder, LeftTrigger, RightTrigger, Start];
        match all.into_iter().find(|b| b.label() == xbox) {
            Some(b) => self.name(b),
            // (The cap for Select says "View", as an Xbox pad prints it.)
            None if xbox == "View" => self.name(Select),
            None => xbox,
        }
    }

    /// An axis' name on a pad of this style (the triggers are L2 and R2).
    pub fn axis_name(self, a: PadAxis) -> &'static str {
        match (self, a) {
            (PadStyle::SideBySide, PadAxis::LeftTrigger) => "L2",
            (PadStyle::SideBySide, PadAxis::RightTrigger) => "R2",
            (PadStyle::SideBySide, PadAxis::Triggers) => "R2 − L2",
            _ => a.label(),
        }
    }
}

thread_local! {
    /// The pad last used, by its id, and its style (None: none is there).
    /// The drawing thread's own, like the look.
    static IN_USE: std::cell::Cell<Option<(Option<usize>, PadStyle)>> = const { std::cell::Cell::new(None) };
}

/// The style every cap, sentence and picture of a pad follows: the pad last
/// used.
pub fn pad_in_use() -> PadStyle {
    IN_USE.get().map_or_else(PadStyle::default, |p| p.1)
}

/// Draw for a pad of this style, with no device behind it.
#[cfg(test)]
pub fn set_pad_in_use(style: PadStyle) {
    IN_USE.set(Some((None, style)));
}

/// Before any pad is used, one that is there stands in.
pub fn pad_stands_in(id: usize, name: &str, vendor: Option<u16>) {
    if IN_USE.get().is_none() {
        IN_USE.set(Some((Some(id), pad_style(name, vendor))));
    }
}

/// A pad has gone: if it was the one followed, another may stand in.
pub fn pad_gone(id: usize) {
    if IN_USE.get().is_some_and(|p| p.0 == Some(id)) {
        IN_USE.set(None);
    }
}

/// A pad's event: a press, or a stick or trigger well over, makes that pad
/// the one caps follow. (Steam Input shows a PlayStation pad as an Xbox one,
/// and so it is taken.)
pub fn note_pad_use(id: usize, event: crate::pad::Event, name: &str, vendor: Option<u16>) {
    let used = match event {
        crate::pad::Event::Pressed(_) => true,
        crate::pad::Event::Axis(_, v) => v.abs() > 0.5,
        crate::pad::Event::Released(_) => false,
    };
    if used {
        IN_USE.set(Some((Some(id), pad_style(name, vendor))));
    }
}

/// Whether any pad's style is known.
pub fn pad_in_use_known() -> bool {
    IN_USE.get().is_some()
}

/// Sony's USB vendor id.
const SONY: u16 = 0x054c;

pub fn pad_style(name: &str, vendor: Option<u16>) -> PadStyle {
    let n = name.to_ascii_lowercase();
    let sony = vendor == Some(SONY)
        || n == "wireless controller"
        || ["playstation", "dualshock", "dualsense", "ps3", "ps4", "ps5", "sony"].iter().any(|k| n.contains(k));
    if sony {
        PadStyle::SideBySide
    } else {
        PadStyle::Offset
    }
}

/// What the pad reads now, for the Controls page's live meters and its
/// picture of the pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadLive {
    pub connected: bool,
    pub style: PadStyle,
    /// Each axis' raw deflection (before tuning), in `PadAxis::ALL` order.
    pub axes: [f32; 8],
    /// The buttons held, a bit each in `PadButton::ALL` order.
    pub held: u32,
}

impl PadLive {
    /// A pad as gilrs has it (`None`: none connected).
    pub fn of(pad: Option<&gilrs::Gamepad>) -> PadLive {
        let Some(p) = pad else { return PadLive::default() };
        let axes = raw_axes(p);
        let down = |(i, b): (usize, romset::PadButton)| (p.is_pressed(button(b)) as u32) << i;
        let held = romset::PadButton::ALL.into_iter().enumerate().map(down).sum();
        PadLive { connected: true, style: pad_style(p.name(), p.vendor_id()), axes, held }
    }

    /// The parts pressed or pushed well over.
    pub fn pressed(&self) -> Vec<romset::PadButton> {
        let all = romset::PadButton::ALL.into_iter().enumerate();
        let mut out: Vec<_> = all.filter(|(i, _)| self.held >> i & 1 == 1).map(|b| b.1).collect();
        for (v, a) in self.axes.iter().zip(PadAxis::ALL) {
            // (Both triggers as one are each there by themselves.)
            if v.abs() > 0.5 && a != PadAxis::Triggers {
                out.extend(crate::figure::axis_buttons(a));
            }
        }
        out
    }

    pub fn axis(&self, a: PadAxis) -> f32 {
        PadAxis::ALL.iter().position(|x| *x == a).map_or(0.0, |i| self.axes[i])
    }
}

/// Every axis of `p` as the manifest reads it, in `PadAxis::ALL` order.
pub fn raw_axes(p: &gilrs::Gamepad) -> [f32; 8] {
    let mut axes = [0.0; 8];
    for (v, a) in axes.iter_mut().zip(PadAxis::ALL) {
        *v = raw_axis(p, a);
    }
    axes
}

/// A pad axis as the manifest reads it, before any tuning.
pub fn raw_axis(p: &gilrs::Gamepad, a: PadAxis) -> f32 {
    let stick = |axis: Axis, sign: f32| (p.value(axis) * sign).clamp(-1.0, 1.0);
    let trigger = |b: Button| p.button_data(b).map_or(0.0, |d| d.value());
    match a {
        PadAxis::None => 0.0,
        PadAxis::LeftStickX => stick(Axis::LeftStickX, 1.0),
        // gilrs reads up as positive; the manifest's down is.
        PadAxis::LeftStickY => stick(Axis::LeftStickY, -1.0),
        PadAxis::RightStickX => stick(Axis::RightStickX, 1.0),
        PadAxis::RightStickY => stick(Axis::RightStickY, -1.0),
        PadAxis::LeftTrigger => trigger(Button::LeftTrigger2),
        PadAxis::RightTrigger => trigger(Button::RightTrigger2),
        PadAxis::Triggers => trigger(Button::RightTrigger2) - trigger(Button::LeftTrigger2),
    }
}

/// Whether `a` is a stick's axis (else a trigger's, or none).
pub fn is_stick(a: PadAxis) -> bool {
    matches!(a, PadAxis::LeftStickX | PadAxis::LeftStickY | PadAxis::RightStickX | PadAxis::RightStickY)
}

/// Presses seen since the game last read its inputs, so one that came and
/// went between two reads (shorter than a game frame, 17 ms) still lasts a
/// frame: the game reads its controls once a frame, as a level, and would
/// never see it. A press is let go by the next read after it was taken
/// (`clear`), so a normal press is not made any longer; and the game's own
/// edge detection sees one frame of it, which it takes (`docs/games/topskatr.md`).
pub struct Taps<I = gilrs::GamepadId> {
    pads: HashMap<I, HashSet<Button>>,
    keys: HashSet<KeyCode>,
}

impl<I> Default for Taps<I> {
    fn default() -> Self {
        Taps { pads: HashMap::new(), keys: HashSet::new() }
    }
}

/// What a pad with no taps holds.
static NO_BUTTONS: std::sync::LazyLock<HashSet<Button>> = std::sync::LazyLock::new(HashSet::new);

impl<I: Copy + Eq + std::hash::Hash> Taps<I> {
    /// A pad button went down (and the gate did not keep it from the game).
    pub fn pad_press(&mut self, id: I, b: Button) {
        self.pads.entry(id).or_default().insert(b);
    }

    /// A key went down.
    pub fn key_press(&mut self, k: KeyCode) {
        self.keys.insert(k);
    }

    /// The game read its inputs (or cannot now): the taps are spent.
    pub fn clear(&mut self) {
        self.pads.clear();
        self.keys.clear();
    }

    /// The buttons `id` pressed since the last read.
    pub fn pad(&self, id: Option<I>) -> &HashSet<Button> {
        id.and_then(|i| self.pads.get(&i)).unwrap_or(&NO_BUTTONS)
    }

    /// `held` with the keys pressed since the last read (a copy only when a
    /// key was pressed and let go in between).
    pub fn keys<'a>(&self, held: &'a HashSet<KeyCode>) -> Cow<'a, HashSet<KeyCode>> {
        if self.keys.iter().all(|k| held.contains(k)) {
            Cow::Borrowed(held)
        } else {
            Cow::Owned(held.union(&self.keys).copied().collect())
        }
    }
}

pub struct Devices<'a> {
    pub keys: &'a HashSet<KeyCode>,
    pub pad: Option<gilrs::Gamepad<'a>>,
    /// The pad's presses since the game last read (`Taps`); empty set for none.
    pub taps: &'a HashSet<Button>,
    /// Every pad that holds no seat, together (`padhub::PadHub`): when set, their buttons
    /// (each through its own gate, taps included) are the game's, and `pad`, `gate` and
    /// `taps` serve only the pad in use's sticks. Unset for a seat's own pad.
    pub pads: Option<&'a crate::padhub::PadHub<gilrs::GamepadId>>,
    /// Which of the pad's buttons the game sees (not the menu's).
    pub gate: &'a crate::pad::Gate,
    /// The player's tuning of the sticks and triggers.
    pub tuning: Tuning,
    /// What the sticks hold as directions ([`read_sticks`]).
    pub dirs: StickDirs,
    /// The sticks past the steering tuning and the smoothing, stepped once
    /// a frame ([`crate::steer::SteerFilter::step`]): what steering reads.
    pub steer: [f32; 8],
    /// The named devices (wheels, pedals: `joy`), where they play, and how
    /// the player has a wheel tuned.
    pub joy: Option<&'a crate::joy::Joy>,
    pub wheel: crate::joy::WheelTuning,
}

/// Move `dirs` by one frame of `pad`'s sticks, past the player's dead zone.
pub fn read_sticks(dirs: &mut StickDirs, pad: Option<&gilrs::Gamepad>, tuning: Tuning) -> StickDirs {
    let Some(p) = pad else { return dirs.update((0.0, 0.0), (0.0, 0.0), 0.0) };
    let xy = |x, y| (raw_axis(p, x), raw_axis(p, y));
    let (l, r) = (xy(PadAxis::LeftStickX, PadAxis::LeftStickY), xy(PadAxis::RightStickX, PadAxis::RightStickY));
    dirs.update(l, r, tuning.stick.dead as f32 / 100.0)
}

impl Devices<'_> {
    /// An axis past the player's tuning: a stick's is the steering tuning
    /// when it steers (`steering`), else the stick one; a trigger's the
    /// pedal one.
    fn axis(&self, a: PadAxis, steering: bool) -> f32 {
        let Some(p) = &self.pad else { return 0.0 };
        match a {
            PadAxis::None => 0.0,
            a if steering && is_stick(a) => PadAxis::ALL.iter().position(|x| *x == a).map_or(0.0, |i| self.steer[i]),
            a => self.tuning.for_axis(a, steering).apply(raw_axis(p, a)),
        }
    }
}

impl model2::input::PlayerInput for Devices<'_> {
    fn key(&self, code: &str) -> bool {
        key_code(code).is_some_and(|k| self.keys.contains(&k))
    }

    fn pad_button(&self, b: PadButton) -> bool {
        if b.is_stick_dir() {
            return self.dirs.held(b);
        }
        let b = button(b);
        if let Some(hub) = self.pads {
            return hub.button(b);
        }
        let own = self.pad.as_ref().is_some_and(|p| {
            self.gate.passes(b, p.is_pressed(b) || (crate::pad::tappable(b) && self.taps.contains(&b)))
        });
        own
    }

    fn pad_axis(&self, a: PadAxis) -> f32 {
        self.axis(a, false)
    }

    fn analog_axis(&self, a: PadAxis, steering: bool) -> f32 {
        self.axis(a, steering)
    }

    fn raw_axis(&self, a: PadAxis) -> f32 {
        self.pad.as_ref().map_or(0.0, |p| raw_axis(p, a))
    }

    fn has_pad(&self) -> bool {
        self.pad.is_some()
    }

    fn skip_game_dead(&self, a: PadAxis) -> bool {
        self.pad.is_some() && is_stick(a) && self.tuning.shaping().skip
    }

    fn joy_axis(&self, t: &JoyToken, how: AxisUse) -> f32 {
        self.joy.map_or(0.0, |j| j.axis(t, how, self.wheel, self.tuning))
    }

    fn joy_button(&self, t: &JoyToken) -> bool {
        self.joy.is_some_and(|j| j.button(t))
    }
}

/// gilrs names the shoulder buttons triggers, and the triggers trigger 2.
pub fn button(b: PadButton) -> Button {
    match b {
        PadButton::South => Button::South,
        PadButton::East => Button::East,
        PadButton::West => Button::West,
        PadButton::North => Button::North,
        PadButton::LeftShoulder => Button::LeftTrigger,
        PadButton::RightShoulder => Button::RightTrigger,
        PadButton::LeftTrigger => Button::LeftTrigger2,
        PadButton::RightTrigger => Button::RightTrigger2,
        PadButton::Select => Button::Select,
        PadButton::Start => Button::Start,
        PadButton::LeftStick => Button::LeftThumb,
        PadButton::RightStick => Button::RightThumb,
        PadButton::DPadUp => Button::DPadUp,
        PadButton::DPadDown => Button::DPadDown,
        PadButton::DPadLeft => Button::DPadLeft,
        PadButton::DPadRight => Button::DPadRight,
        // Not buttons: read from the axes (`StickDirs`).
        _ => Button::Unknown,
    }
}

/// The keys a game can be bound to (and the player's own, so capturing
/// one can say it's taken): winit names them as `KeyboardEvent.code` does.
macro_rules! keys {
    ($($k:ident)*) => {
        /// winit's key for a `KeyboardEvent.code`.
        pub fn key_code(code: &str) -> Option<KeyCode> {
            match code {
                $(stringify!($k) => Some(KeyCode::$k),)*
                _ => None,
            }
        }

        /// The `KeyboardEvent.code` of a winit key, if it's one of these.
        pub fn code_name(key: KeyCode) -> Option<&'static str> {
            match key {
                $(KeyCode::$k => Some(stringify!($k)),)*
                _ => None,
            }
        }
    };
}

keys!(
    KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU
    KeyV KeyW KeyX KeyY KeyZ Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9
    ArrowLeft ArrowRight ArrowUp ArrowDown Enter Space Tab Backspace ShiftLeft ShiftRight ControlLeft
    ControlRight AltLeft AltRight Comma Period Slash Semicolon Quote BracketLeft BracketRight Minus Equal
    Backquote Backslash CapsLock Insert Delete Home End PageUp PageDown Escape
    F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12
    Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9
    NumpadAdd NumpadSubtract NumpadMultiply NumpadDivide NumpadDecimal NumpadEnter
);

/// What a gamepad event gives when capturing a binding: a button pressed,
/// or a stick moved well off centre (in the manifest's sense: down is
/// positive).
pub fn captured(ev: crate::pad::Event) -> Option<Capture> {
    use crate::pad::Event;
    match ev {
        Event::Pressed(b) => pad_button(b).map(Capture::Button),
        Event::Axis(a, v) if v.abs() > 0.6 => {
            let (axis, v) = match a {
                Axis::LeftStickX => (PadAxis::LeftStickX, v),
                Axis::LeftStickY => (PadAxis::LeftStickY, -v),
                Axis::RightStickX => (PadAxis::RightStickX, v),
                Axis::RightStickY => (PadAxis::RightStickY, -v),
                _ => return None,
            };
            Some(Capture::Axis(axis, v < 0.0))
        }
        _ => None,
    }
}

/// The standard-pad button gilrs reports as `b`.
fn pad_button(b: Button) -> Option<PadButton> {
    PadButton::ALL.into_iter().find(|&p| button(p) == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_names_its_own_buttons() {
        let ps = PadStyle::SideBySide;
        let caps = |s: PadStyle| ["LB", "RB", "LT", "RT", "Start", "View", "D-pad", "Keyboard"].map(|k| s.key_cap(k));
        assert_eq!(caps(ps), ["L1", "R1", "L2", "R2", "Options", "Share", "D-pad", "Keyboard"]);
        assert_eq!(caps(PadStyle::Offset), ["LB", "RB", "LT", "RT", "Start", "View", "D-pad", "Keyboard"]);
        assert_eq!(ps.axis_name(PadAxis::RightTrigger), "R2");
        assert_eq!(ps.axis_name(PadAxis::Triggers), "R2 − L2");
        assert_eq!(PadStyle::Offset.axis_name(PadAxis::LeftTrigger), "LT");
    }

    #[test]
    fn caps_follow_the_pad_last_used() {
        use crate::pad::Event;
        let ds4 = |e| note_pad_use(0, e, "Wireless Controller", Some(0x054c));
        let xbox = |e| note_pad_use(1, e, "Xbox Wireless Controller", Some(0x045e));
        let press = Event::Pressed(gilrs::Button::South);
        ds4(press);
        assert_eq!(pad_in_use(), PadStyle::SideBySide);
        // A release or a resting stick's drift is no use of a pad.
        xbox(Event::Released(gilrs::Button::South));
        xbox(Event::Axis(gilrs::Axis::LeftStickX, 0.2));
        assert_eq!(pad_in_use(), PadStyle::SideBySide);
        xbox(Event::Axis(gilrs::Axis::LeftStickX, -0.9));
        assert_eq!(pad_in_use(), PadStyle::Offset);
        ds4(press);
        assert_eq!(pad_in_use(), PadStyle::SideBySide);
        // Steam Input shows a PlayStation pad as an Xbox one, and so it is taken.
        note_pad_use(2, press, "Microsoft X-Box 360 pad 0", Some(0x28de));
        assert_eq!(pad_in_use(), PadStyle::Offset);

        // Another pad's going changes nothing; the followed one's does, and
        // one still there stands in. With none, the usual picture.
        ds4(press);
        pad_gone(1);
        assert_eq!(pad_in_use(), PadStyle::SideBySide);
        pad_stands_in(1, "Xbox Wireless Controller", Some(0x045e));
        assert_eq!(pad_in_use(), PadStyle::SideBySide, "one already followed");
        pad_gone(0);
        assert_eq!((pad_in_use(), pad_in_use_known()), (PadStyle::Offset, false));
        pad_stands_in(0, "Wireless Controller", Some(0x054c));
        assert_eq!(pad_in_use(), PadStyle::SideBySide);
    }

    #[test]
    fn every_bound_key_maps() {
        for g in romset::games::ALL {
            let c = &g.controls;
            let keys = c
                .buttons
                .iter()
                .flat_map(|b| b.keys)
                .chain(c.analogs.iter().flat_map(|a| a.keys_neg.iter().chain(a.keys_pos)));
            for k in keys {
                assert!(key_code(k).is_some(), "{}: key {k}", g.id);
            }
        }
    }

    /// Remapping from the pad: buttons and sticks bind; Guide isn't a
    /// game's (it cancels instead).
    #[test]
    fn pad_events_capture() {
        use crate::pad::Event;
        assert_eq!(captured(Event::Pressed(Button::South)), Some(Capture::Button(PadButton::South)));
        assert_eq!(captured(Event::Pressed(Button::Start)), Some(Capture::Button(PadButton::Start)));
        assert_eq!(captured(Event::Pressed(Button::Mode)), None);
        assert_eq!(captured(Event::Released(Button::South)), None);
        // gilrs reads up as positive: up is the manifest's negative.
        assert_eq!(captured(Event::Axis(Axis::LeftStickY, 0.9)), Some(Capture::Axis(PadAxis::LeftStickY, true)));
        assert_eq!(captured(Event::Axis(Axis::LeftStickX, 0.3)), None);
    }

    /// Pedals read as they are; a stick reads none up to its dead zone and
    /// then rises from none, with no step at the edge.
    #[test]
    fn default_tuning_is_continuous() {
        for i in -1000..=1000 {
            let v = i as f32 / 1000.0;
            assert_eq!(Response::PEDAL.apply(v.abs()), v.abs(), "{v}");
        }
        for r in [Response::STICK, Response::STEER] {
            let d = r.dead as f32 / 100.0;
            assert_eq!(r.apply(d), 0.0);
            assert!(r.apply(d + 0.005) < 0.01, "{r:?}");
            assert!((r.apply(1.0) - 1.0).abs() < 1e-6 && (r.apply(-1.0) + 1.0).abs() < 1e-6);
        }
        // Every curve, every dead zone: the reading never jumps.
        for c in Curve::ALL {
            for dead in [0, 8, 15, 40] {
                let r = Response { dead, sens: 100, curve: c };
                let mut last = 0.0;
                for i in 0..=2000 {
                    let y = r.apply(i as f32 / 2000.0);
                    assert!(y >= last && (c == Curve::Quick || y - last < 0.01), "{c:?} {dead} {i}");
                    last = y;
                }
            }
        }
    }

    /// Steering takes the steering tuning on a stick, the pedal one on a
    /// trigger; other sticks the stick one.
    #[test]
    fn tuning_by_axis() {
        let mut t = Tuning::default();
        t.steer.dead = 1;
        t.stick.dead = 2;
        t.pedal.dead = 3;
        assert_eq!(t.for_axis(PadAxis::LeftStickX, true).dead, 1);
        assert_eq!(t.for_axis(PadAxis::RightStickY, false).dead, 2);
        assert_eq!(t.for_axis(PadAxis::RightTrigger, true).dead, 3);
        assert_eq!(t.for_axis(PadAxis::Triggers, false).dead, 3);
    }

    #[test]
    fn tuning_curves() {
        let r = |dead, sens, curve| Response { dead, sens, curve };
        assert_eq!(r(20, 100, Curve::Linear).apply(0.2), 0.0);
        assert_eq!(r(20, 100, Curve::Linear).apply(-0.19), 0.0);
        assert!((r(20, 100, Curve::Linear).apply(-0.6) + 0.5).abs() < 1e-6);
        assert!((r(0, 50, Curve::Linear).apply(0.8) - 0.4).abs() < 1e-6);
        assert_eq!(r(0, 150, Curve::Linear).apply(0.9), 1.0);
        assert_eq!(r(0, 150, Curve::Linear).apply(-0.9), -1.0);
        let (g, q) = (r(0, 100, Curve::Gentle), r(0, 100, Curve::Quick));
        assert!(g.apply(0.5) < 0.5 && q.apply(0.5) > 0.5);
        assert!((g.apply(1.0) - 1.0).abs() < 1e-6 && (q.apply(1.0) - 1.0).abs() < 1e-6);
        let g = r(15, 100, Curve::Gentle);
        let mut last = 0.0;
        for i in 0..=100 {
            let y = g.apply(i as f32 / 100.0);
            assert!(y >= last, "{i}");
            last = y;
        }
    }

    #[test]
    fn pads_are_told_apart_by_name_and_vendor() {
        assert_eq!(pad_style("Xbox Wireless Controller", Some(0x045e)), PadStyle::Offset);
        assert_eq!(pad_style("DualSense Wireless Controller", None), PadStyle::SideBySide);
        assert_eq!(pad_style("Some Pad", Some(0x054c)), PadStyle::SideBySide);
        assert_eq!(pad_style("PS4 Controller", None), PadStyle::SideBySide);
        assert_eq!(pad_style("8BitDo Pro 2", Some(0x2dc8)), PadStyle::Offset);
    }

    #[test]
    fn keys_and_buttons_map_both_ways() {
        for k in ["KeyZ", "ArrowLeft", "Numpad5", "F5", "Escape"] {
            assert_eq!(key_code(k).and_then(code_name), Some(k));
        }
        for k in romset::bindings::RESERVED_KEYS {
            assert!(key_code(k).is_some(), "{k}");
        }
        for b in PadButton::ALL {
            assert_eq!(pad_button(button(b)), Some(b));
        }
    }
}

#[cfg(test)]
mod tap_tests {
    use super::*;

    #[test]
    fn a_key_pressed_and_let_go_between_reads_is_held_for_one() {
        let mut taps = Taps::<u8>::default();
        let mut held = HashSet::new();
        taps.key_press(KeyCode::KeyZ);
        // (released before the read: not in `held`)
        assert!(taps.keys(&held).contains(&KeyCode::KeyZ));
        taps.clear();
        assert!(!taps.keys(&held).contains(&KeyCode::KeyZ), "a tap lasts one read");
        // A key still held is the same with or without the tap, and no copy is made.
        held.insert(KeyCode::KeyX);
        taps.key_press(KeyCode::KeyX);
        assert!(matches!(taps.keys(&held), Cow::Borrowed(_)));
    }

    /// What the game reads for its jump through the keyboard's path, frame by frame.
    #[test]
    fn a_short_tap_is_one_frame_of_the_game_and_a_long_press_is_not_lengthened() {
        let c = &romset::games::find("topskatr").unwrap().controls;
        let b = romset::Bindings::defaults(c);
        let jump = c.buttons.iter().position(|x| x.name == "jumpfront").unwrap();
        let gate = crate::pad::Gate::default();
        let (mut held, mut taps) = (HashSet::new(), Taps::<u8>::default());
        let read = |held: &HashSet<KeyCode>, taps: &mut Taps<u8>| {
            let keys = taps.keys(held);
            let devices = Devices {
                keys: &keys,
                pad: None,
                taps: taps.pad(None),
                pads: None,
                gate: &gate,
                tuning: Tuning::default(),
                dirs: StickDirs::default(),
                steer: [0.0; 8],
                joy: None,
                wheel: Default::default(),
            };
            let down = model2::input::held(&devices, b.button(jump));
            taps.clear();
            down
        };
        // Down and up between two reads: read as held once, then let go.
        held.insert(KeyCode::KeyZ);
        taps.key_press(KeyCode::KeyZ);
        held.remove(&KeyCode::KeyZ);
        assert!(read(&held, &mut taps));
        assert!(!read(&held, &mut taps));
        // Held over three reads: three frames, let go at the first read after.
        held.insert(KeyCode::KeyZ);
        taps.key_press(KeyCode::KeyZ);
        assert!([read(&held, &mut taps), read(&held, &mut taps), read(&held, &mut taps)] == [true; 3]);
        held.remove(&KeyCode::KeyZ);
        assert!(!read(&held, &mut taps));
        // Two quick taps, one between each pair of reads: one frame each.
        taps.key_press(KeyCode::KeyZ);
        assert!(read(&held, &mut taps));
        taps.key_press(KeyCode::KeyZ);
        assert!(read(&held, &mut taps));
        assert!(!read(&held, &mut taps));
    }

    #[test]
    fn pad_taps_are_per_pad_and_not_for_start_select_mode() {
        assert!(
            crate::pad::tappable(Button::South)
                && crate::pad::tappable(Button::DPadUp)
                && crate::pad::tappable(Button::LeftTrigger2)
        );
        assert!(
            !crate::pad::tappable(Button::Start)
                && !crate::pad::tappable(Button::Select)
                && !crate::pad::tappable(Button::Mode)
        );
        // A seat's pad (link play, a cabinet's seats) keeps its own taps.
        let mut taps = Taps::<u8>::default();
        taps.pad_press(3, Button::South);
        assert!(taps.pad(Some(3)).contains(&Button::South));
        assert!(taps.pad(Some(4)).is_empty() && taps.pad(None).is_empty());
        taps.clear();
        assert!(taps.pad(Some(3)).is_empty());
    }
}
