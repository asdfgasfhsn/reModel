//! Bindings to a named device (a wheel, a pedal set, any controller that is
//! not a standard pad): one element of one device, by the code the system
//! gives it, as `joy:VID:PID[#unit]/element`:
//!
//! ```text
//! joy:346e:0004/a0      axis 0 (-a0: the other way round)
//! joy:346e:0004/a1+     the upper half of an axis (a1-: the lower), for
//!                       two pedals on one axis
//! joy:346e:0004/b8      a button
//! joy:346e:0004/h0u     a hat's direction (u, d, l, r)
//! joy:346e:0004#2/b8    the second device of that model
//! joy:~1a2b3c4d/b8      a device with no USB ids, by a hash of its name
//! joy:054c:09cc#2/South       a button of one particular standard pad
//! joy:054c:09cc/LeftStickUp   its stick pushed one way
//! joy:054c:09cc/-LeftStickY   its stick's axis, the other way round
//! joy:none              nothing here, on purpose
//! ```
//!
//! A standard pad's elements go by the names every pad has
//! ([`PadButton`], [`PadAxis`]), and are only those of a device read as one.
//!
//! The numbers are the system's own: on Windows the index in its kind, on
//! Linux the evdev code, on macOS the HID usage (X is `a48`; one off the
//! kind's usual usage page has the page after a dot, `a196.2`). They differ
//! between systems, so a file that holds such bindings says which system it
//! was made on ([`this_os`]) and is not read on another.

use crate::controls::{Dir, PadAxis, PadButton};
use std::fmt;

/// Start of every token here.
pub const PREFIX: &str = "joy:";
/// The token for "nothing, on purpose".
pub const NONE: &str = "joy:none";

/// The system whose element numbers this build reads and writes: the value
/// of a file's `os =` line.
pub const fn this_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

/// A device model: what is the same on any port and after any replug.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Model {
    /// USB vendor and product id.
    Usb(u16, u16),
    /// No ids: a hash of the device's name.
    Name(u32),
}

impl Model {
    /// The model of a device as the system describes it.
    pub fn of(usb: Option<(u16, u16)>, name: &str) -> Model {
        match usb {
            Some((v, p)) if (v, p) != (0, 0) => Model::Usb(v, p),
            // FNV-1a: stable between versions, unlike the standard hasher.
            _ => Model::Name(name.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))),
        }
    }

    pub fn parse(s: &str) -> Option<Model> {
        if let Some(h) = s.strip_prefix('~') {
            return hex(h, 8).map(Model::Name);
        }
        let (v, p) = s.split_once(':')?;
        Some(Model::Usb(hex(v, 4)? as u16, hex(p, 4)? as u16))
    }
}

/// Exactly `len` hex digits.
fn hex(s: &str, len: usize) -> Option<u32> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(s, 16).ok()).flatten()
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Model::Usb(v, p) => write!(f, "{v:04x}:{p:04x}"),
            Model::Name(h) => write!(f, "~{h:08x}"),
        }
    }
}

/// One device: a model and which of them (from 1, in the order they
/// connected in this session).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceKey {
    pub model: Model,
    pub unit: u8,
}

/// What kind of element a device's number means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElementKind {
    Axis,
    Button,
    /// A hat's two halves, each -1 to 1 (left and up are -1).
    HatX,
    HatY,
    /// An element of a standard pad, by its name ([`Element::pad_button`],
    /// [`Element::pad_axis`]); `n` is its place among them.
    Pad,
}

/// The pad axes that are no button besides, after the buttons and the
/// sticks' directions in `n`.
const PAD_AXES: [PadAxis; 5] =
    [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickX, PadAxis::RightStickY, PadAxis::Triggers];
const PAD_BUTTONS: usize = PadButton::ALL.len() + PadButton::STICK_DIRS.len();

/// One element of a device: a value the system reports by one code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Element {
    pub kind: ElementKind,
    /// The system's number for it (a hat's: from 0).
    pub n: u16,
    /// macOS: its HID usage page where it is not the kind's usual one; else 0.
    pub page: u16,
}

impl Element {
    pub const fn new(kind: ElementKind, n: u16) -> Element {
        Element { kind, n, page: 0 }
    }
    pub const fn axis(n: u16) -> Element {
        Element::new(ElementKind::Axis, n)
    }
    pub const fn button(n: u16) -> Element {
        Element::new(ElementKind::Button, n)
    }

    /// A standard pad's button, or its stick pushed one way.
    pub fn of_pad_button(b: PadButton) -> Element {
        Element::new(ElementKind::Pad, b as u16)
    }

    /// A standard pad's axis. (A trigger is its button too, by one name.)
    pub fn of_pad_axis(a: PadAxis) -> Option<Element> {
        match a {
            PadAxis::None => None,
            PadAxis::LeftTrigger => Some(Element::of_pad_button(PadButton::LeftTrigger)),
            PadAxis::RightTrigger => Some(Element::of_pad_button(PadButton::RightTrigger)),
            a => {
                let i = PAD_AXES.iter().position(|x| *x == a)?;
                Some(Element::new(ElementKind::Pad, (PAD_BUTTONS + i) as u16))
            }
        }
    }

    pub fn is_pad(&self) -> bool {
        self.kind == ElementKind::Pad
    }

    /// The pad button or stick direction this is.
    pub fn pad_button(&self) -> Option<PadButton> {
        let all = || PadButton::ALL.into_iter().chain(PadButton::STICK_DIRS);
        self.is_pad().then(|| all().nth(self.n as usize)).flatten()
    }

    /// The pad axis this is.
    pub fn pad_axis(&self) -> Option<PadAxis> {
        match self.pad_button() {
            Some(PadButton::LeftTrigger) => Some(PadAxis::LeftTrigger),
            Some(PadButton::RightTrigger) => Some(PadAxis::RightTrigger),
            Some(_) => None,
            None if self.is_pad() => PAD_AXES.get((self.n as usize).checked_sub(PAD_BUTTONS)?).copied(),
            None => None,
        }
    }

    /// The pad element of a name.
    fn pad_named(s: &str) -> Option<Element> {
        PadButton::from_name(s).map(Element::of_pad_button).or_else(|| Element::of_pad_axis(PadAxis::from_name(s)?))
    }

    /// The movements of a pad this reads, a bit for each button and each way
    /// of a stick: a stick's axis is both its ways, `Triggers` both triggers.
    fn pad_moves(&self) -> u32 {
        let bit = |b: PadButton| 1u32 << b as u32;
        let ways = |a| [true, false].into_iter().filter_map(|n| PadButton::stick_dir(a, n)).map(bit).sum();
        match (self.pad_button(), self.pad_axis()) {
            (Some(b), _) => bit(b),
            (_, Some(PadAxis::Triggers)) => bit(PadButton::LeftTrigger) | bit(PadButton::RightTrigger),
            (_, Some(a)) => ways(a),
            _ => 0,
        }
    }

    /// The number as a token has it: `48`, `196.2`.
    fn number(&self) -> String {
        if self.page == 0 {
            self.n.to_string()
        } else {
            format!("{}.{}", self.n, self.page)
        }
    }

    /// An element as `devices.txt` names it (`a48`, `b8`): axes and buttons.
    pub fn parse(s: &str) -> Option<Element> {
        let kind = match s.as_bytes().first()? {
            b'a' => ElementKind::Axis,
            b'b' => ElementKind::Button,
            _ => return None,
        };
        let (n, page) = number(&s[1..])?;
        Some(Element { kind, n, page })
    }
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let n = self.number();
        match self.kind {
            ElementKind::Axis => write!(f, "a{n}"),
            ElementKind::Button => write!(f, "b{n}"),
            ElementKind::HatX => write!(f, "h{n}x"),
            ElementKind::HatY => write!(f, "h{n}y"),
            ElementKind::Pad => match (self.pad_button(), self.pad_axis()) {
                (Some(b), _) => write!(f, "{b:?}"),
                (_, Some(a)) => write!(f, "{a:?}"),
                _ => write!(f, "?"),
            },
        }
    }
}

/// Digits only (`parse` alone would take a `+`), with an optional page.
fn number(s: &str) -> Option<(u16, u16)> {
    let int = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u16>().ok()).flatten();
    match s.split_once('.') {
        Some((n, p)) => Some((int(n)?, int(p).filter(|&p| p != 0)?)),
        None => Some((int(s)?, 0)),
    }
}

/// What of an element a binding reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// All of it (`a0`), or a button.
    Whole,
    /// The axis the other way round (`-a0`).
    Inverted,
    /// The half above or below where the axis rests (`a1+`, `a1-`); of a
    /// hat's half, the direction.
    Upper,
    Lower,
}

impl Part {
    /// Whether two parts of one element are read by the same movement.
    pub fn overlaps(self, o: Part) -> bool {
        !matches!((self, o), (Part::Upper, Part::Lower) | (Part::Lower, Part::Upper))
    }
}

/// A binding to a named device: one element of it, and which part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JoyToken {
    pub device: DeviceKey,
    pub element: Element,
    pub part: Part,
}

impl JoyToken {
    /// Parse `joy:VID:PID[#n]/element`; None if it isn't one ([`NONE`]
    /// included: it names no device).
    pub fn parse(s: &str) -> Option<JoyToken> {
        let (dev, el) = s.strip_prefix(PREFIX)?.split_once('/')?;
        let (model, unit) = match dev.split_once('#') {
            Some((m, u)) => (m, number(u).filter(|&(n, p)| p == 0 && (1..=255).contains(&n))?.0 as u8),
            None => (dev, 1),
        };
        let device = DeviceKey { model: Model::parse(model)?, unit };
        let (element, part) = if let Some(e) = Element::pad_named(el) {
            (e, Part::Whole)
        } else if let Some(e) = el.strip_prefix('-').and_then(Element::pad_named) {
            (e, Some(Part::Inverted).filter(|_| e.pad_button().is_none())?)
        } else if let Some(h) = el.strip_prefix('h') {
            let dir = h.chars().last()?;
            let (n, page) = number(h.strip_suffix(dir)?)?;
            let (kind, part) = match dir {
                'l' => (ElementKind::HatX, Part::Lower),
                'r' => (ElementKind::HatX, Part::Upper),
                'u' => (ElementKind::HatY, Part::Lower),
                'd' => (ElementKind::HatY, Part::Upper),
                _ => return None,
            };
            (Element { kind, n, page }, part)
        } else if let Some(a) = el.strip_prefix('-') {
            (Element::parse(a).filter(|e| e.kind == ElementKind::Axis)?, Part::Inverted)
        } else if let Some(a) = el.strip_suffix('+') {
            (Element::parse(a).filter(|e| e.kind == ElementKind::Axis)?, Part::Upper)
        } else if let Some(a) = el.strip_suffix('-') {
            (Element::parse(a).filter(|e| e.kind == ElementKind::Axis)?, Part::Lower)
        } else {
            (Element::parse(el)?, Part::Whole)
        };
        Some(JoyToken { device, element, part })
    }

    /// The direction a hat's token is.
    pub fn hat_dir(&self) -> Option<Dir> {
        Some(match (self.element.kind, self.part) {
            (ElementKind::HatX, Part::Lower) => Dir::Left,
            (ElementKind::HatX, Part::Upper) => Dir::Right,
            (ElementKind::HatY, Part::Lower) => Dir::Up,
            (ElementKind::HatY, Part::Upper) => Dir::Down,
            _ => return None,
        })
    }

    /// Whether both would read one movement of one device.
    pub fn overlaps(&self, o: &JoyToken) -> bool {
        let one = self.element == o.element && self.part.overlaps(o.part);
        self.device == o.device && (one || self.element.pad_moves() & o.element.pad_moves() != 0)
    }
}

impl fmt::Display for JoyToken {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{PREFIX}{}", self.device.model)?;
        if self.device.unit != 1 {
            write!(f, "#{}", self.device.unit)?;
        }
        if let Some(d) = self.hat_dir() {
            let d = match d {
                Dir::Up => 'u',
                Dir::Down => 'd',
                Dir::Left => 'l',
                Dir::Right => 'r',
            };
            return write!(f, "/h{}{d}", self.element.number());
        }
        match self.part {
            Part::Whole => write!(f, "/{}", self.element),
            Part::Inverted => write!(f, "/-{}", self.element),
            Part::Upper => write!(f, "/{}+", self.element),
            Part::Lower => write!(f, "/{}-", self.element),
        }
    }
}

/// A line's value as bindings to named devices: `None` if it is not one of
/// those at all, `Some(None)` if it starts as one and does not parse, and
/// an empty list for [`NONE`].
pub fn parse_list(value: &str) -> Option<Option<Vec<JoyToken>>> {
    let value = value.trim();
    if !value.split_whitespace().any(|t| t.starts_with(PREFIX)) {
        return None;
    }
    if value == NONE {
        return Some(Some(Vec::new()));
    }
    let mut v: Vec<JoyToken> = Vec::new();
    for t in value.split_whitespace() {
        match JoyToken::parse(t) {
            Some(t) if !v.contains(&t) => v.push(t),
            Some(_) => {}
            None => return Some(None),
        }
    }
    Some(Some(v))
}

/// A list as a line's value ([`NONE`] when empty).
pub fn list_text(v: &[JoyToken]) -> String {
    if v.is_empty() {
        return NONE.to_string();
    }
    v.iter().map(JoyToken::to_string).collect::<Vec<_>>().join(" ")
}

/// Lines for named devices from other systems, by system (empty: the file
/// did not say), kept as they are and written back with this one's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foreign(Vec<(String, Vec<String>)>);

impl Foreign {
    pub(super) fn keep(&mut self, os: &str, line: &str) {
        let i = self.0.iter().position(|f| f.0 == os).unwrap_or_else(|| {
            self.0.push((os.to_string(), Vec::new()));
            self.0.len() - 1
        });
        self.0[i].1.push(line.to_string());
    }

    /// The first system named, if there is any.
    pub fn first(&self) -> Option<&str> {
        self.0.first().map(|f| f.0.as_str())
    }

    /// Every system's lines in a section of its own, with `own` as `here`'s.
    /// Lines of no named system come first: under an `os = ` they would be its.
    pub(super) fn text(&self, here: &str, own: &str) -> String {
        let section = |f: &(String, Vec<String>)| f.1.iter().map(|l| format!("{l}\n")).collect::<String>();
        let mut out: String = self.0.iter().filter(|f| f.0.is_empty()).map(section).collect();
        if !own.is_empty() {
            out += &format!("os = {here}\n{own}");
        }
        for f in self.0.iter().filter(|f| !f.0.is_empty()) {
            out += &format!("os = {}\n{}", f.0, section(f));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_round_trip() {
        for s in [
            "joy:346e:0004/a0",
            "joy:346e:0004/-a0",
            "joy:346e:0004/a1+",
            "joy:346e:0004/a1-",
            "joy:346e:0004/b35",
            "joy:346e:0004/h0u",
            "joy:346e:0004/h1d",
            "joy:346e:0004/h0l",
            "joy:346e:0004/h0r",
            "joy:045e:028e#2/b8",
            "joy:~0a1b2c3d/a196.2",
            "joy:0eb7:0020/-a196.2",
            "joy:054c:09cc#2/South",
            "joy:054c:09cc/LeftTrigger",
            "joy:054c:09cc/LeftStickUp",
            "joy:054c:09cc/-LeftStickY",
            "joy:054c:09cc/Triggers",
        ] {
            let t = JoyToken::parse(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(t.to_string(), s);
        }
        let t = JoyToken::parse("joy:346E:0004#1/a5").unwrap();
        assert_eq!(t.to_string(), "joy:346e:0004/a5", "one spelling when written");
        assert_eq!((t.element, t.part), (Element::axis(5), Part::Whole));
    }

    #[test]
    fn what_is_not_a_token_is_refused() {
        for s in [
            "",
            "joy:",
            "joy:none",
            "joy:346e:0004",
            "joy:346e:0004/",
            "joy:346e:0004/a",
            "joy:346e:0004/a+1",
            "joy:346e:0004/a99999",
            "joy:346e:0004/-b3",
            "joy:346e:0004/b3+",
            "joy:346e:0004/-a1+",
            "joy:346e:0004/h0",
            "joy:346e:0004/h0x",
            "joy:346e:0004/hé",
            "joy:346e:0004/é1",
            "joy:346e:0004#0/a0",
            "joy:346e:0004#256/a0",
            "joy:346e:4/a0",
            "joy:+46e:0004/a0",
            "joy:~12/a0",
            "joy:346e:0004/a1.0",
            "joy:054c:09cc/None",
            "joy:054c:09cc/-None",
            "joy:054c:09cc/-South",
            "joy:054c:09cc/-LeftTrigger",
            "joy:054c:09cc/LeftStickY+",
            "joy:054c:09cc/south",
            "pad:South",
        ] {
            assert_eq!(JoyToken::parse(s), None, "{s}");
        }
    }

    #[test]
    fn halves_of_an_axis_do_not_overlap_but_the_whole_does() {
        let t = |s: &str| JoyToken::parse(&format!("joy:346e:0004/{s}")).unwrap();
        assert!(!t("a1+").overlaps(&t("a1-")));
        for s in ["a1", "-a1", "a1+"] {
            assert!(t("a1+").overlaps(&t(s)), "{s}");
        }
        assert!(!t("a1").overlaps(&t("a2")) && !t("a1").overlaps(&t("b1")));
        assert!(!t("a1").overlaps(&JoyToken::parse("joy:346e:0004#2/a1").unwrap()), "another unit");
    }

    #[test]
    fn a_pads_elements_go_by_their_names_and_share_their_movements() {
        let all = || PadButton::ALL.into_iter().chain(PadButton::STICK_DIRS);
        for b in all() {
            let e = Element::of_pad_button(b);
            assert_eq!((e.pad_button(), Element::pad_named(&e.to_string())), (Some(b), Some(e)));
            assert_eq!(all().filter(|&o| Element::of_pad_button(o).pad_moves() & e.pad_moves() != 0).count(), 1);
            assert_eq!(Element::parse(&e.to_string()), None, "no calibration has one");
        }
        for a in PadAxis::ALL.into_iter().filter(|a| *a != PadAxis::None) {
            let e = Element::of_pad_axis(a).unwrap();
            assert_eq!((e.pad_axis(), Element::pad_named(&e.to_string())), (Some(a), Some(e)));
        }
        let t = |s: &str| JoyToken::parse(&format!("joy:054c:09cc/{s}")).unwrap();
        for (a, b, both) in [
            ("LeftStickUp", "LeftStickY", true),
            ("LeftStickUp", "-LeftStickY", true),
            ("LeftStickUp", "LeftStickDown", false),
            ("LeftStickUp", "LeftStickX", false),
            ("LeftStickX", "RightStickX", false),
            ("Triggers", "RightTrigger", true),
            ("LeftTrigger", "RightTrigger", false),
            ("South", "South", true),
            ("South", "a0", false),
        ] {
            assert_eq!((t(a).overlaps(&t(b)), t(b).overlaps(&t(a))), (both, both), "{a} {b}");
        }
    }

    #[test]
    fn a_device_without_ids_goes_by_its_name() {
        assert_eq!(Model::of(Some((0x346e, 4)), "x"), Model::Usb(0x346e, 4));
        let m = Model::of(None, "Some Wheel");
        assert_eq!(m, Model::of(Some((0, 0)), "Some Wheel"));
        assert_ne!(m, Model::of(None, "Some Pedals"));
        assert_eq!(Model::parse(&m.to_string()), Some(m));
    }
}
