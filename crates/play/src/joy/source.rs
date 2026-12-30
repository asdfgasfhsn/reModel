//! Where devices and their values come from: gilrs, a dump played back, or
//! a fake in tests. Values are raw, by the system's own element numbers.
//!
//! gilrs names every element as a pad's and changes values to fit: it
//! negates what it takes for a stick's Y, gives an axis it takes for a
//! trigger as a 0 to 1 button, and filters small movements out. The names
//! are ignored here and those changes undone ([`raw_value`]). Its filters
//! are switched off when it is built ([`builder`]) and applied to pads only
//! ([`pump`]), so a pad reads as it always did and a wheel keeps every step.

use super::Class;
use gilrs::ev::filter::{axis_dpad_to_button, deadzone, Filter, Jitter};
use gilrs::{Axis, EventType, Gamepad, Gilrs, GilrsBuilder, MappingSource};
use romset::bindings::joy::{Element, ElementKind};

/// A device for as long as it is connected.
pub type Id = usize;

/// A device as it connects.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub id: Id,
    pub name: String,
    pub usb: Option<(u16, u16)>,
    /// What tells it from another of its model at the next start.
    pub place: Option<super::place::Place>,
    /// The class it has unless the player says otherwise.
    pub auto: Class,
    /// The values known already.
    pub values: Vec<(Element, f32)>,
    /// What else it is known to have (gilrs tells only what it has a pad's
    /// name for).
    pub has: Vec<Element>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SrcEvent {
    Connected(Seen),
    Disconnected(Id),
    Value(Id, Element, f32),
}

pub trait JoySource {
    /// What happened since the last call.
    fn events(&mut self) -> Vec<SrcEvent>;
}

/// Linux's codes for a gamepad's south button and its two sticks.
const PAD_CODES: [u32; 5] = [1 << 16 | 0x130, 3 << 16, 3 << 16 | 1, 3 << 16 | 3, 3 << 16 | 4];

/// The class of a device by itself: a pad has a real pad's layout, by
/// - an SDL mapping;
/// - on Windows, the all-zero uuid, which gilrs gives what Windows itself
///   offers as a Gamepad (every other uuid holds a bus number);
/// - on Linux, the kernel's own gamepad codes: the south button and both
///   sticks (`has` a code). gilrs finds a mapping by the exact version of a
///   pad, so ordinary pads of another version have none. (The east button is
///   not asked for: gilrs claims it of every device.)
///
/// Anything else is a named device.
pub fn auto_class(sdl_mapping: bool, os: &str, zero_uuid: bool, has: impl Fn(u32) -> bool) -> Class {
    match os {
        _ if sdl_mapping => Class::Pad,
        "windows" if zero_uuid => Class::Pad,
        "linux" if PAD_CODES.into_iter().all(has) => Class::Pad,
        _ => Class::Named,
    }
}

/// The element a system's code means on `os`: Windows `kind << 16 | index`
/// (0 a button, 1 an axis, 2 half a hat), Linux evdev `type << 16 | code`
/// (1 a key, 3 an axis; 16 to 23 are the hats), macOS HID `page << 16 |
/// usage` (gilrs gives a hat's halves as usages 0x39 and 0x3a).
pub fn element(code: u32, os: &str) -> Option<Element> {
    let (kind, n) = ((code >> 16) as u16, code as u16);
    let hat = |n: u16| Element::new(if n.is_multiple_of(2) { ElementKind::HatX } else { ElementKind::HatY }, n / 2);
    Some(match (os, kind) {
        ("windows", 0) => Element::button(n),
        ("windows", 1) => Element::axis(n),
        ("windows", 2) => hat(n),
        ("linux", 1) => Element::button(n),
        ("linux", 3) if (16..24).contains(&n) => hat(n - 16),
        ("linux", 3) => Element::axis(n),
        ("macos", 1) if n == 0x39 || n == 0x3a => hat(n - 0x39),
        ("macos", 1) if (0x30..=0x38).contains(&n) => Element::axis(n),
        ("macos", 2) => Element { kind: ElementKind::Axis, n, page: 2 },
        ("macos", 9) => Element::button(n),
        ("macos", p) => Element { kind: ElementKind::Button, n, page: p },
        _ => return None,
    })
}

/// How gilrs delivered a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// As an axis, `flipped` if it took it for one it negates.
    Axis {
        flipped: bool,
    },
    Button,
}

impl Given {
    /// By the name a dump prints ("RightStickY").
    pub fn axis_named(name: &str) -> Given {
        Given::Axis { flipped: matches!(name, "LeftStickY" | "RightStickY" | "DPadY") }
    }
}

/// The value the system gave, from what gilrs made of it.
pub fn raw_value(e: Element, given: Given, v: f32) -> f32 {
    match (e.kind, given) {
        // A button gilrs calls an axis is given as it is.
        (ElementKind::Button, _) => v,
        (_, Given::Axis { flipped: true }) => -v,
        (_, Given::Axis { .. }) => v,
        (_, Given::Button) => v * 2.0 - 1.0,
    }
}

/// A gilrs event as an element's raw value. (Presses and releases say
/// nothing more: a `ButtonChanged` comes with each.)
pub fn translate(ev: &EventType, os: &str) -> Option<(Element, f32)> {
    let (code, given, v) = match *ev {
        EventType::AxisChanged(a, v, c) => {
            let flipped = matches!(a, Axis::LeftStickY | Axis::RightStickY | Axis::DPadY);
            (c, Given::Axis { flipped }, v)
        }
        EventType::ButtonChanged(_, v, c) => (c, Given::Button, v),
        _ => return None,
    };
    let e = element(code.into_u32(), os)?;
    Some((e, raw_value(e, given, v)))
}

/// Our own gilrs: no filters, and its state kept by [`pump`].
pub fn builder() -> GilrsBuilder {
    GilrsBuilder::new().with_default_filters(false).set_update_state(false)
}

pub fn class_of(p: &Gamepad) -> Class {
    let sdl = p.mapping_source() == MappingSource::SdlMappings;
    let button = p.button_code(gilrs::Button::South);
    let sticks = [Axis::LeftStickX, Axis::LeftStickY, Axis::RightStickX, Axis::RightStickY];
    let codes: Vec<u32> = sticks.iter().filter_map(|a| p.axis_code(*a)).chain(button).map(|c| c.into_u32()).collect();
    auto_class(sdl, romset::bindings::joy::this_os(), p.uuid() == [0; 16], |c| codes.contains(&c))
}

/// The elements gilrs can name before any was used. (Not the east button:
/// it claims that of every device.)
fn has(p: &Gamepad) -> Vec<Element> {
    use gilrs::Button as B;
    let axes = [
        Axis::LeftStickX,
        Axis::LeftStickY,
        Axis::LeftZ,
        Axis::RightStickX,
        Axis::RightStickY,
        Axis::RightZ,
        Axis::DPadX,
        Axis::DPadY,
    ];
    let buttons = [
        B::South,
        B::North,
        B::West,
        B::C,
        B::Z,
        B::LeftTrigger,
        B::LeftTrigger2,
        B::RightTrigger,
        B::RightTrigger2,
        B::Select,
        B::Start,
        B::Mode,
        B::LeftThumb,
        B::RightThumb,
    ];
    let codes = axes.iter().filter_map(|a| p.axis_code(*a)).chain(buttons.iter().filter_map(|b| p.button_code(*b)));
    codes.filter_map(|c| element(c.into_u32(), romset::bindings::joy::this_os())).collect()
}

/// Whether a device that is no pad could be a controller at all. Keyboards
/// and mice come with interfaces the system lists as joysticks ("K8 Pro
/// System Control"): those have no axis (but for a volume wheel) and no
/// button of a joystick's or gamepad's. `used`: the player has pressed or
/// moved something on it, which is enough for one of another name.
pub fn could_be_controller(name: &str, has: impl IntoIterator<Item = Element>, used: bool, os: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let side = ["keyboard", "mouse", "system control", "consumer control", "touchpad"].iter().any(|w| name.contains(w));
    let real = |e: Element| match (e.kind, os) {
        // (ABS_VOLUME and ABS_MISC are above the axes.)
        (ElementKind::Axis, "linux") => e.n < 0x20,
        (ElementKind::Axis, _) => true,
        // BTN_JOYSTICK to the last gamepad button, and BTN_TRIGGER_HAPPY.
        (ElementKind::Button, "linux") => (0x120..0x140).contains(&e.n) || (0x2c0..0x2e8).contains(&e.n),
        (ElementKind::Button, _) => e.page == 0 && !side,
        _ => !side,
    };
    has.into_iter().any(real) || used && !side
}

/// Whether an element's moving shows a controller in use. (On Linux an
/// ordinary key is a button too: that is a keyboard being typed on.)
pub fn counts_as_use(e: Element, os: &str) -> bool {
    let key = e.n < 0x100 || (0x160..0x2c0).contains(&e.n);
    !(os == "linux" && e.kind == ElementKind::Button && key)
}

pub fn usb_of(p: &Gamepad) -> Option<(u16, u16)> {
    Some((p.vendor_id()?, p.product_id()?))
}

/// A connected gamepad as a source describes it.
pub fn seen(id: gilrs::GamepadId, p: &Gamepad) -> Seen {
    Seen {
        id: id.into(),
        name: p.os_name().to_string(),
        usb: usb_of(p),
        place: super::place::of(p),
        auto: class_of(p),
        values: Vec::new(),
        has: has(p),
    }
}

/// What an event says of a device's raw elements.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Connected(Seen),
    Disconnected,
    Value(Element, f32),
    Other,
}

/// What [`pump`] needs of a controller library: gilrs, or a test's.
pub trait PadLib {
    type Id: Copy;
    type Event;
    /// The next event as it came, with no filter on it.
    fn next(&mut self) -> Option<(Self::Id, Self::Event)>;
    fn number(id: Self::Id) -> Id;
    fn what(&self, id: Self::Id, ev: &Self::Event) -> What;
    /// The event past the filters a pad's go through; None: dropped.
    fn filter(&mut self, ev: Self::Event) -> Option<Self::Event>;
    /// Whether the event is a stick's axis moving.
    fn is_stick(_ev: &Self::Event) -> bool {
        false
    }
    /// Take the event into the library's own state of the device.
    fn update(&mut self, ev: &Self::Event);
    /// The sticks as the library's state has them, an event an axis.
    fn sticks(&self) -> Vec<Self::Event> {
        Vec::new()
    }
    /// The event that centres `ev`'s axis, if its value is inside the dead zone.
    fn rest(&mut self, _ev: Self::Event) -> Option<Self::Event> {
        None
    }
}

/// Centre the sticks that rest inside their dead zone: read unfiltered while
/// they pointed a gun, a resting stick's drift would stay until it next moved.
pub fn rest_sticks<L: PadLib>(lib: &mut L) {
    for ev in lib.sticks() {
        if let Some(ev) = lib.rest(ev) {
            lib.update(&ev);
        }
    }
}

impl PadLib for Gilrs {
    type Id = gilrs::GamepadId;
    type Event = gilrs::Event;

    fn next(&mut self) -> Option<(Self::Id, gilrs::Event)> {
        self.next_event().map(|e| (e.id, e))
    }
    fn number(id: Self::Id) -> Id {
        id.into()
    }
    fn what(&self, id: Self::Id, ev: &gilrs::Event) -> What {
        match &ev.event {
            EventType::Connected => What::Connected(seen(id, &self.gamepad(id))),
            EventType::Disconnected => What::Disconnected,
            e => translate(e, romset::bindings::joy::this_os()).map_or(What::Other, |(e, v)| What::Value(e, v)),
        }
    }
    /// What gilrs' own `next_event` does with its default filters, in order.
    fn filter(&mut self, ev: gilrs::Event) -> Option<gilrs::Event> {
        let ev = Some(ev).filter_ev(&axis_dpad_to_button, self);
        ev.filter_ev(&Jitter::new(), self).filter_ev(&deadzone, self).filter(|e| !e.is_dropped())
    }
    fn is_stick(ev: &gilrs::Event) -> bool {
        use Axis::*;
        matches!(ev.event, EventType::AxisChanged(LeftStickX | LeftStickY | RightStickX | RightStickY, ..))
    }
    fn update(&mut self, ev: &gilrs::Event) {
        Gilrs::update(self, ev);
    }
    fn sticks(&self) -> Vec<gilrs::Event> {
        use Axis::*;
        let mut out = Vec::new();
        for (id, pad) in self.gamepads() {
            for axis in [LeftStickX, LeftStickY, RightStickX, RightStickY] {
                if let Some(code) = pad.axis_code(axis).filter(|_| pad.value(axis) != 0.0) {
                    out.push(gilrs::Event::new(id, EventType::AxisChanged(axis, pad.value(axis), code)));
                }
            }
        }
        out
    }
    fn rest(&mut self, ev: gilrs::Event) -> Option<gilrs::Event> {
        let out = Some(ev).filter_ev(&deadzone, self);
        out.filter(|e| matches!(e.event, EventType::AxisChanged(_, v, _) if v == 0.0))
    }
}

/// The next event, and whether its device is a named one; what it says of
/// the raw elements goes to `raw`. `named` tells the devices that are not
/// pads: theirs come unfiltered. So do a pad's sticks with `raw_sticks`:
/// they point a gun, and gilrs' dead zone (10% where the system names none)
/// would leave a hole in the middle of the screen.
pub fn pump<L: PadLib>(
    lib: &mut L,
    named: impl Fn(&L, L::Id) -> bool,
    raw_sticks: bool,
    raw: &mut Vec<SrcEvent>,
) -> Option<(L::Event, bool)> {
    loop {
        let (id, ev) = lib.next()?;
        let n = L::number(id);
        match lib.what(id, &ev) {
            What::Connected(s) => raw.push(SrcEvent::Connected(s)),
            What::Disconnected => raw.push(SrcEvent::Disconnected(n)),
            What::Value(e, v) => raw.push(SrcEvent::Value(n, e, v)),
            What::Other => {}
        }
        let named = named(lib, id);
        let plain = named || raw_sticks && L::is_stick(&ev);
        if let Some(ev) = if plain { Some(ev) } else { lib.filter(ev) } {
            lib.update(&ev);
            return Some((ev, named));
        }
    }
}

/// Take a named device `id` out of all that is a pad's: the hub, the seats
/// and the pad in use.
pub fn leave_pads<I: Copy + Eq + std::hash::Hash>(
    id: I,
    pad: &mut Option<I>,
    hub: &mut crate::padhub::PadHub<I>,
    seats: &mut crate::seats::Seats<I>,
) {
    hub.forget(id);
    if *pad == Some(id) {
        *pad = None;
    }
    if seats.knows(id) {
        seats.unplug(id);
    }
}

/// The first of a replay's device numbers.
pub const REPLAY_ID: Id = 1 << 16;

/// How the table that ends a dump begins (`InputLog::raw_text`).
const TABLE: &str = "Raw elements";

/// A dump's "  1.234  NAME  connected" or "disconnected" line.
fn plugged(line: &str) -> Option<(f64, &str, bool)> {
    let (head, what) = line.trim().rsplit_once("  ")?;
    let on = match what {
        "connected" => true,
        "disconnected" => false,
        _ => return None,
    };
    let (t, name) = head.split_once(' ')?;
    Some((t.parse().ok()?, name.trim(), on))
}

/// A `--joy-dump` played back: its devices, then its events at their times.
/// (The events name their device: of two with one name, the first gets all.)
#[derive(Debug, Default)]
pub struct Replay {
    /// The system the dump was made on.
    pub os: String,
    devices: Vec<Seen>,
    /// Seconds from the start, in order.
    events: std::collections::VecDeque<(f64, SrcEvent)>,
    started: bool,
    /// The time to play up to.
    pub at: f64,
}

impl Replay {
    /// Read a dump's text. The `os = ` line says whose numbers it holds:
    /// without one they can't be told, so it is refused.
    pub fn parse(text: &str) -> Result<Replay, String> {
        let mut r = Replay::default();
        if let Some(os) = super::devices::file_os(text) {
            if !["windows", "linux", "macos"].contains(&os) {
                return Err("the system in `os = ` is windows, linux or macos".into());
            }
            r.os = os.to_string();
        }
        // Who there is: the list at the top, then any only named later (plugged
        // in while the dump ran, or in the table at the end).
        let mut top = true;
        for line in text.lines() {
            // The class it had where it was, if the dump says.
            if let Some((name, class)) = line.rsplit_once(": class ") {
                let class = Class::parse(class.trim());
                if let Some((d, c)) = r.devices.iter_mut().rfind(|d| d.name == name.trim()).zip(class) {
                    d.auto = c;
                }
                continue;
            }
            top &= !(line.contains(" code ") || line.starts_with(TABLE) || plugged(line).is_some());
            let Some((name, rest)) = line.split_once(": usb ") else { continue };
            let name = name.trim();
            if !top && r.devices.iter().any(|d| d.name == name) {
                continue;
            }
            let usb = rest.split(',').next().and_then(|u| u.split_once(':'));
            let hex = |s: &str| u16::from_str_radix(s, 16).ok();
            let usb = usb.and_then(|(v, p)| Some((hex(v)?, hex(p)?)));
            let zero = rest.split_once("uuid ").is_some_and(|u| u.1.starts_with(&"0".repeat(32)));
            let auto = auto_class(rest.contains("mapping SDL mapping"), &r.os, zero, |_| false);
            // (Clear of the numbers gilrs gives the devices that are here.)
            let id = REPLAY_ID + r.devices.len();
            r.devices.push(Seen {
                id,
                name: name.to_string(),
                usb,
                place: None,
                auto,
                values: Vec::new(),
                has: Vec::new(),
            });
        }
        for (n, line) in text.lines().enumerate() {
            let line = line.trim_end();
            let bad = |why: &str| format!("line {}: {why}", n + 1);
            if line.starts_with(TABLE) {
                break;
            }
            if line.contains(": usb ") {
                continue;
            } else if let Some((t, name, on)) = plugged(line) {
                let d = r.devices.iter().find(|d| d.name == name).ok_or_else(|| bad("a device not listed"))?;
                let ev = if on { SrcEvent::Connected(d.clone()) } else { SrcEvent::Disconnected(d.id) };
                r.events.push_back((t, ev));
            } else if let Some((head, rest)) = line.split_once(" code ") {
                let mut f = rest.split_whitespace();
                let code = f.next().and_then(|c| c.parse::<u32>().ok()).ok_or_else(|| bad("no code"))?;
                let (label, what) = (f.nth(1).unwrap_or(""), f.next().unwrap_or(""));
                if r.os.is_empty() {
                    return Err(bad("no `os = ` line before the events: whose codes are these?"));
                }
                let e = element(code, &r.os).ok_or_else(|| bad("an unknown code"))?;
                let head = head.trim();
                let axis = head.ends_with("axis");
                let head = head.trim_end_matches("axis").trim_end_matches("button").trim();
                let (time, name) = head.split_once(' ').ok_or_else(|| bad("no device"))?;
                let name = name.trim();
                let i = r.devices.iter().position(|d| d.name == name).ok_or_else(|| bad("a device not listed"))?;
                // A press or release: its value has a line of its own.
                if what != "value" {
                    continue;
                }
                let v = f.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
                let v = v.ok_or_else(|| bad("no value"))?;
                let given = if axis { Given::axis_named(label) } else { Given::Button };
                let v = raw_value(e, given, v);
                if time == "now" {
                    r.devices[i].values.push((e, v));
                    continue;
                }
                let t = time.parse::<f64>().map_err(|_| bad("no time"))?;
                r.events.push_back((t, SrcEvent::Value(REPLAY_ID + i, e, v)));
            }
        }
        if r.devices.is_empty() {
            return Err("no device in it: a line like \"MOZA R5: usb 346e:0004, ...\"".into());
        }
        r.events.make_contiguous().sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(r)
    }

    pub fn done(&self) -> bool {
        self.started && self.events.is_empty()
    }
}

impl JoySource for Replay {
    fn events(&mut self) -> Vec<SrcEvent> {
        let mut out = Vec::new();
        if !self.started {
            self.started = true;
            out.extend(self.devices.iter().cloned().map(SrcEvent::Connected));
        }
        while self.events.front().is_some_and(|e| e.0 <= self.at) {
            out.extend(self.events.pop_front().map(|e| e.1));
        }
        out
    }
}

/// A source a test writes.
#[cfg(test)]
#[derive(Default)]
pub struct Fake(pub Vec<SrcEvent>);

#[cfg(test)]
impl JoySource for Fake {
    fn events(&mut self) -> Vec<SrcEvent> {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_systems_codes_name_their_elements() {
        let t = |c: u32, os: &str| element(c, os).map(|e| e.to_string()).unwrap_or_default();
        assert_eq!(
            (t(0x10005, "windows"), t(35, "windows"), t(0x20001, "windows")),
            ("a5".into(), "b35".into(), "h0y".into())
        );
        assert_eq!(
            (t(0x30000, "linux"), t(0x10120, "linux"), t(0x30012, "linux")),
            ("a0".into(), "b288".into(), "h1x".into())
        );
        assert_eq!(
            (t(0x10030, "macos"), t(0x90001, "macos"), t(0x1003a, "macos")),
            ("a48".into(), "b1".into(), "h0y".into())
        );
        assert_eq!((t(0x200c4, "macos"), t(0xc0223, "macos")), ("a196.2".into(), "b547.12".into()));
        assert_eq!(element(0x10030, "other"), None);
    }

    #[test]
    fn what_gilrs_changes_is_undone() {
        let (a, b, h) = (Element::axis(5), Element::button(3), Element::new(ElementKind::HatY, 0));
        assert_eq!(raw_value(a, Given::axis_named("RightStickY"), 0.999), -0.999);
        assert_eq!(raw_value(a, Given::axis_named("RightStickX"), -0.99), -0.99);
        assert_eq!(raw_value(a, Given::Button, 0.0), -1.0, "a pedal taken for a trigger");
        assert_eq!(raw_value(h, Given::axis_named("DPadY"), 1.0), -1.0, "up is -1");
        assert_eq!((raw_value(b, Given::Button, 1.0), raw_value(b, Given::axis_named("DPadY"), 1.0)), (1.0, 1.0));
    }

    #[test]
    fn a_real_pads_layout_makes_a_pad() {
        const WHEEL: &[u32] = &[0x10120, 0x10121, 0x30000, 0x30001, 0x30002, 0x30005];
        let sticks = &PAD_CODES[1..];
        let no_south: Vec<u32> = sticks.iter().copied().chain([0x10131]).collect();
        let more: Vec<u32> = PAD_CODES.iter().copied().chain([0x10131, 0x30002]).collect();
        for (sdl, os, zero, codes, want, why) in [
            (true, "linux", false, &[][..], Class::Pad, "a pad gilrs knows"),
            (false, "linux", false, &more[..], Class::Pad, "045e:0b12 at a version gilrs does not list"),
            (false, "linux", false, WHEEL, Class::Named, "a wheel with joystick codes"),
            (false, "linux", false, &no_south[..], Class::Named, "sticks and the east button gilrs makes up"),
            (false, "linux", false, &PAD_CODES[..3], Class::Named, "one stick"),
            (false, "linux", true, &[], Class::Named, "a zero uuid says nothing on Linux"),
            (false, "windows", true, &[], Class::Pad, "an Xbox pad: driver default, zero uuid"),
            (false, "windows", false, &[], Class::Named, "a wheel on Windows"),
            (false, "windows", false, &PAD_CODES[..], Class::Named, "Linux's codes mean nothing on Windows"),
            (false, "macos", false, &PAD_CODES[..], Class::Named, "nor on macOS"),
        ] {
            assert_eq!(auto_class(sdl, os, zero, |c| codes.contains(&c)), want, "{why}");
        }
    }

    /// A library with a pad (0) and a wheel (1), which drops movements under
    /// 0.1 where it is asked to filter.
    #[derive(Default)]
    struct Lib {
        queue: std::collections::VecDeque<(usize, f32)>,
        state: Vec<(usize, f32)>,
    }

    impl PadLib for Lib {
        type Id = usize;
        type Event = (usize, f32);
        fn next(&mut self) -> Option<(usize, (usize, f32))> {
            self.queue.pop_front().map(|e| (e.0, e))
        }
        fn number(id: usize) -> Id {
            id
        }
        fn what(&self, _: usize, ev: &(usize, f32)) -> What {
            What::Value(Element::axis(0), ev.1)
        }
        fn filter(&mut self, ev: (usize, f32)) -> Option<(usize, f32)> {
            (ev.1.abs() >= 0.1).then_some((ev.0, ev.1 * 0.5))
        }
        fn is_stick(ev: &(usize, f32)) -> bool {
            ev.1 < 0.0
        }
        fn update(&mut self, ev: &(usize, f32)) {
            self.state.push(*ev);
        }
        fn sticks(&self) -> Vec<(usize, f32)> {
            self.queue.iter().copied().collect()
        }
        fn rest(&mut self, ev: (usize, f32)) -> Option<(usize, f32)> {
            (ev.1.abs() < 0.1).then_some((ev.0, 0.0))
        }
    }

    /// Pointing over, a stick at rest reads as centred again and one pushed
    /// is left as it is.
    #[test]
    fn resting_sticks_are_centred_after_pointing() {
        let mut lib = Lib { queue: [(0, 0.04), (0, 0.6)].into(), ..Lib::default() };
        rest_sticks(&mut lib);
        assert_eq!(lib.state, [(0, 0.0)]);
    }

    /// Sticks that point a gun come as they are, and only then.
    #[test]
    fn pointing_sticks_are_not_filtered() {
        for (raw_sticks, want) in [(false, vec![(0, 0.4)]), (true, vec![(0, -0.05), (0, 0.4)])] {
            let mut lib = Lib { queue: [(0, -0.05), (0, 0.8)].into(), ..Lib::default() };
            let got = std::iter::from_fn(|| pump(&mut lib, |_, _| false, raw_sticks, &mut Vec::new()));
            assert_eq!(got.map(|e| e.0).collect::<Vec<_>>(), want);
            assert_eq!(lib.state, want);
        }
    }

    #[test]
    fn only_pads_are_filtered_and_every_raw_value_is_kept() {
        let mut lib = Lib { queue: [(0, 0.05), (1, 0.05), (0, 0.8), (1, 0.8)].into(), ..Lib::default() };
        let mut raw = Vec::new();
        let got: Vec<_> = std::iter::from_fn(|| pump(&mut lib, |_, id| id == 1, false, &mut raw)).collect();
        assert_eq!(got, [((1, 0.05), true), ((0, 0.4), false), ((1, 0.8), true)]);
        assert_eq!(lib.state, [(1, 0.05), (0, 0.4), (1, 0.8)], "the library's state holds what was let through");
        let values: Vec<_> =
            raw.iter().map(|e| if let SrcEvent::Value(i, _, v) = e { (*i, *v) } else { panic!() }).collect();
        assert_eq!(values, [(0, 0.05), (1, 0.05), (0, 0.8), (1, 0.8)]);
    }

    #[test]
    fn a_named_device_leaves_the_seats_and_the_pads() {
        use crate::pad::Event;
        use crate::seats::{Seats, Who};
        let (mut hub, mut seats) = (crate::padhub::PadHub::default(), Seats::default());
        let key = |n: &str| crate::seats::PadKey { name: n.into(), uuid: String::new(), place: None };
        for (id, n) in [(0, "Pad"), (1, "Wheel")] {
            seats.sight(id, key(n), String::new());
            hub.event(id, Event::Pressed(gilrs::Button::South), None);
            hub.end_read();
        }
        seats.join_pad(1, 2);
        let mut pad = Some(1);
        assert!(hub.button(gilrs::Button::South));
        leave_pads(1, &mut pad, &mut hub, &mut seats);
        assert_eq!((pad, seats.knows(1), seats.seat_of(Who::Pad(1))), (None, false, None));
        assert!(seats.knows(0) && hub.button(gilrs::Button::South), "the pad beside it stays");
        leave_pads(0, &mut pad, &mut hub, &mut seats);
        assert!(!hub.button(gilrs::Button::South), "no button is left held");
    }

    #[test]
    fn a_dump_plays_back() {
        let text = "os = windows\n  Test Wheel 2: usb 346e:0004, uuid 03, mapping driver default (no SDL mapping), 3 elements\n   0.500  Test Wheel 2  axis   code 65541 (0x10005) RightStickY    value +0.9990\n   0.100  Test Wheel 2  button code 22 (0x16) Unknown        pressed\n   0.100  Test Wheel 2  button code 22 (0x16) Unknown        value +1.0000\nother text\n";
        let mut r = Replay::parse(text).unwrap();
        let [SrcEvent::Connected(d)] = &r.events()[..] else { panic!() };
        assert_eq!((d.name.as_str(), d.usb, d.auto), ("Test Wheel 2", Some((0x346e, 4)), Class::Named));
        r.at = 0.2;
        assert_eq!(r.events(), [SrcEvent::Value(REPLAY_ID, Element::button(22), 1.0)]);
        r.at = 1.0;
        assert_eq!(r.events(), [SrcEvent::Value(REPLAY_ID, Element::axis(5), -0.999)]);
        assert!(r.done());
        assert!(Replay::parse(&text.replace("os = windows\n", "")).unwrap_err().contains("os = "));
        assert!(Replay::parse("").is_err());
    }

    /// What `--joy-dump` prints, by its own code, with the table at its end.
    #[test]
    fn a_dump_as_it_is_printed_is_read() {
        use crate::inputcheck::{InputLog, PadSnap};
        let snap = |name: &str, usb: &str| PadSnap {
            name: name.into(),
            id: "03ab".into(),
            usb: usb.into(),
            mapping: "driver default (no SDL mapping)".into(),
            elems: vec![(0x10000, true, 0.25), (3, false, 0.0)],
        };
        let (wheel, late) = (snap("Wheel", "346e:0004"), snap("Pedals", "1209:0002"));
        let mut log = InputLog::counting();
        log.set_pads(vec![wheel.clone(), late.clone()]);
        let head = crate::joydump::device_lines(&[wheel]).join("\n  ");
        let event = "   0.100  Pedals  axis   code 65538 (0x10002) RightStickX    value -1.0000";
        let text = format!("os = windows\n  {head}\n  Wheel: class pad\n   0.010  Wheel  connected\n  {head}\n   0.050  Pedals  connected\n{event}\n\n{}",
            log.raw_text());
        assert!(text.contains(TABLE) && text.matches(": usb ").count() == 4);
        let mut r = Replay::parse(&text).unwrap();
        r.at = 1.0;
        let evs = r.events();
        let first: Vec<_> =
            evs.iter().filter_map(|e| if let SrcEvent::Connected(s) = e { Some(s.usb) } else { None }).collect();
        assert_eq!(
            first,
            [Some((0x346e, 4)), Some((0x1209, 2)), Some((0x346e, 4)), Some((0x1209, 2))],
            "each once, then their own lines"
        );
        let SrcEvent::Connected(wheel) = &evs[0] else { panic!() };
        assert_eq!(wheel.auto, Class::Pad, "the class it was given there");
        assert_eq!(evs.last(), Some(&SrcEvent::Value(REPLAY_ID + 1, Element::axis(2), -1.0)));
    }

    /// With a pad connected: gilrs' own filters and ours give the same
    /// events. Move everything for ten seconds.
    /// `cargo test -p remodel-play pads_read_as -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a pad and someone to move it"]
    fn pads_read_as_with_gilrs_own_filters() {
        use std::time::{Duration, Instant};
        let (mut theirs, mut ours) = (Gilrs::new().unwrap(), builder().build().unwrap());
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            a.extend(std::iter::from_fn(|| theirs.next_event()).map(|e| e.event));
            b.extend(std::iter::from_fn(|| pump(&mut ours, |_, _| false, false, &mut Vec::new())).map(|e| e.0.event));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(a.len() > 200, "only {} events: was a pad moved?", a.len());
        // The two may be read a moment apart at the very end.
        let n = a.len().min(b.len());
        assert!(a.len().abs_diff(b.len()) < 8, "{} and {}", a.len(), b.len());
        assert_eq!(a[..n], b[..n]);
    }
}
