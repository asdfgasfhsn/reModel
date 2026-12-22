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
    /// The class it has unless the player says otherwise.
    pub auto: Class,
    /// The values known already.
    pub values: Vec<(Element, f32)>,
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

/// The class of a device by itself. gilrs knows a pad by an SDL mapping; on
/// Windows it also gives the all-zero uuid to what Windows itself offers as
/// a Gamepad, which has no such mapping (every other device's uuid holds a
/// bus number, so it is never zero).
pub fn auto_class(sdl_mapping: bool, windows: bool, zero_uuid: bool) -> Class {
    if sdl_mapping || (windows && zero_uuid) {
        Class::Pad
    } else {
        Class::Named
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
    auto_class(sdl, cfg!(windows), p.uuid() == [0; 16])
}

pub fn usb_of(p: &Gamepad) -> Option<(u16, u16)> {
    Some((p.vendor_id()?, p.product_id()?))
}

/// A connected gamepad as a source describes it.
pub fn seen(id: gilrs::GamepadId, p: &Gamepad) -> Seen {
    Seen { id: id.into(), name: p.os_name().to_string(), usb: usb_of(p), auto: class_of(p), values: Vec::new() }
}

/// The next event of a [`builder`]'s gilrs, and what it says of the device's
/// raw elements. `named` tells the devices that are not pads: theirs come
/// unfiltered. For a pad this does what gilrs' own `next_event` does with its
/// default filters, in the same order.
pub fn pump(g: &mut Gilrs, named: impl Fn(&Gamepad) -> bool, raw: &mut Vec<SrcEvent>) -> Option<(gilrs::Event, bool)> {
    loop {
        let ev = g.next_event()?;
        let id = usize::from(ev.id);
        match ev.event {
            EventType::Connected => raw.push(SrcEvent::Connected(seen(ev.id, &g.gamepad(ev.id)))),
            EventType::Disconnected => raw.push(SrcEvent::Disconnected(id)),
            ref e => {
                let os = romset::bindings::joy::this_os();
                raw.extend(translate(e, os).map(|(el, v)| SrcEvent::Value(id, el, v)));
            }
        }
        if named(&g.gamepad(ev.id)) {
            g.update(&ev);
            return Some((ev, true));
        }
        let out = Some(ev).filter_ev(&axis_dpad_to_button, g).filter_ev(&Jitter::new(), g).filter_ev(&deadzone, g);
        if let Some(ev) = out.filter(|e| !e.is_dropped()) {
            g.update(&ev);
            return Some((ev, false));
        }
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
            let auto = auto_class(rest.contains("mapping SDL mapping"), r.os == "windows", zero);
            // (Clear of the numbers gilrs gives the devices that are here.)
            let id = REPLAY_ID + r.devices.len();
            r.devices.push(Seen { id, name: name.to_string(), usb, auto, values: Vec::new() });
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
    fn windows_own_gamepads_are_pads() {
        assert_eq!(auto_class(true, false, false), Class::Pad);
        assert_eq!(auto_class(false, true, true), Class::Pad, "an Xbox pad: driver default, zero uuid");
        assert_eq!(auto_class(false, true, false), Class::Named, "a wheel");
        assert_eq!(auto_class(false, false, true), Class::Named, "elsewhere a zero uuid says nothing");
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
        let text = format!("os = windows\n  {head}\n   0.050  Pedals  connected\n{event}\n\n{}", log.raw_text());
        assert!(text.contains(TABLE) && text.matches(": usb ").count() == 3);
        let mut r = Replay::parse(&text).unwrap();
        r.at = 1.0;
        let evs = r.events();
        let first: Vec<_> =
            evs.iter().filter_map(|e| if let SrcEvent::Connected(s) = e { Some(s.usb) } else { None }).collect();
        assert_eq!(first, [Some((0x346e, 4)), Some((0x1209, 2)), Some((0x1209, 2))], "each once, then its own line");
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
            b.extend(std::iter::from_fn(|| pump(&mut ours, |_| false, &mut Vec::new())).map(|e| e.0.event));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(a.len() > 200, "only {} events: was a pad moved?", a.len());
        // The two may be read a moment apart at the very end.
        let n = a.len().min(b.len());
        assert!(a.len().abs_diff(b.len()) < 8, "{} and {}", a.len(), b.len());
        assert_eq!(a[..n], b[..n]);
    }
}
