//! Linux: the devices gilrs leaves out. It takes a device only with at least
//! one button and two axes, so a handbrake with its own plug, a single pedal
//! or a shifter that is all buttons is never told of. They are found here in
//! what the kernel says of every input device, and read directly. (Windows
//! and macOS: gilrs tells of all.)
//!
//! What to take is decided from `/sys` and `/run/udev`, without opening a
//! device: a keyboard or a touchpad is never opened. All but the reading
//! itself ([`Reader`]) builds and is tested on every system.
//!
//! *Unconfirmed on a real device.*

use super::source::{self, Id, Seen, SrcEvent};
use super::{wheels, Class};
use romset::bindings::joy::Element;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The first of these devices' numbers: clear of gilrs' (from 0) and of a
/// replay's.
pub const FIRST_ID: Id = source::REPLAY_ID * 2;
/// How often the list of devices is looked at.
const EVERY: Duration = Duration::from_secs(2);

/// Linux's event types.
const KEY: u32 = 1;
const ABS: u32 = 3;

/// An input device as the kernel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// "event5".
    event: String,
    name: String,
    usb: Option<(u16, u16)>,
    keys: Vec<u16>,
    axes: Vec<u16>,
    /// udev calls it a joystick; None: it has not looked at it yet.
    joystick: Option<bool>,
}

impl Node {
    fn elements(&self) -> Vec<Element> {
        let codes = self.keys.iter().map(|k| KEY << 16 | u32::from(*k));
        let codes = codes.chain(self.axes.iter().map(|a| ABS << 16 | u32::from(*a)));
        codes.filter_map(|c| source::element(c, "linux")).collect()
    }

    /// gilrs' own rule (gilrs-core 0.6: udev's joysticks with a button and
    /// two axes).
    fn in_gilrs(&self) -> bool {
        self.joystick == Some(true) && !self.keys.is_empty() && self.axes.len() >= 2
    }

    /// One to read: left out by gilrs, and a controller by udev's word or the
    /// table's (udev does not know a lone X axis for one).
    fn wanted(&self) -> bool {
        let ours = self.joystick == Some(true) || wheels::known(self.usb).is_some();
        ours && !self.in_gilrs() && source::could_be_controller(&self.name, self.elements(), false, "linux")
    }
}

/// The bits set in a line of `/sys/.../capabilities/*`: words of 64 bits in
/// hex, the highest first.
fn bits(text: &str) -> Vec<u16> {
    let words = text.split_whitespace().rev().map(|w| u64::from_str_radix(w, 16).unwrap_or(0));
    let set = |(i, w): (usize, u64)| (0..64).filter(move |b| w >> b & 1 == 1).map(move |b| (i * 64 + b) as u16);
    words.enumerate().flat_map(set).collect()
}

/// What is known of one device, or None if it is gone or udev is not done.
fn node(root: &Path, event: &str) -> Option<Node> {
    let dir = root.join("sys/class/input").join(event);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok().map(|t| t.trim().to_string());
    let id = |f: &str| read(f).and_then(|t| u16::from_str_radix(&t, 16).ok());
    let udev = std::fs::read_to_string(root.join("run/udev/data").join(format!("c{}", read("dev")?)));
    let usb = id("device/id/vendor").zip(id("device/id/product")).filter(|u| *u != (0, 0));
    Some(Node {
        event: event.into(),
        name: read("device/name").unwrap_or_default(),
        usb,
        keys: bits(&read("device/capabilities/key")?),
        axes: bits(&read("device/capabilities/abs")?),
        joystick: udev.ok().map(|t| t.lines().any(|l| l == "E:ID_INPUT_JOYSTICK=1")),
    })
}

/// A raw axis value, -1 to 1 of the range the device states. (Some state none,
/// and some send more than they state.)
fn in_range(min: i32, max: i32, v: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    crate::wheel_force::of_range(v, min, max).clamp(-1.0, 1.0)
}

/// An open device.
pub trait Reader {
    /// What changed since the last call, by the system's type and code; an
    /// error when the device is gone.
    fn read(&mut self) -> io::Result<Vec<(u32, f32)>>;
}

type Open = Box<dyn FnMut(&Path) -> io::Result<Box<dyn Reader>>>;

struct Held {
    id: Id,
    node: Node,
    reader: Box<dyn Reader>,
}

/// The devices gilrs leaves out, found and read.
pub struct Dropped {
    root: PathBuf,
    open: Open,
    next: Option<Instant>,
    /// What was read of each device, by its own place in `/sys` (event
    /// numbers are used again).
    nodes: HashMap<PathBuf, Node>,
    /// Told of as not to be opened.
    refused: HashSet<PathBuf>,
    /// Wanted at the last look too: all parts of a device are there then.
    settled: HashSet<PathBuf>,
    held: HashMap<PathBuf, Held>,
    ids: Id,
}

impl Dropped {
    pub fn new(root: &Path, open: Open) -> Dropped {
        Dropped {
            root: root.into(),
            open,
            next: None,
            nodes: HashMap::new(),
            refused: HashSet::new(),
            settled: HashSet::new(),
            held: HashMap::new(),
            ids: FIRST_ID,
        }
    }

    /// What happened since the last call, once a frame.
    pub fn events(&mut self, now: Instant) -> Vec<SrcEvent> {
        let mut out = Vec::new();
        if self.next.is_none_or(|t| now >= t) {
            self.next = Some(now + EVERY);
            self.look(&mut out);
        }
        self.held.retain(|_, h| match h.reader.read() {
            Ok(values) => {
                let of = |(code, v)| Some(SrcEvent::Value(h.id, source::element(code, "linux")?, v));
                out.extend(values.into_iter().filter_map(of));
                true
            }
            Err(_) => {
                println!("controller    disconnected: {}", h.node.name);
                out.push(SrcEvent::Disconnected(h.id));
                false
            }
        });
        out
    }

    fn look(&mut self, out: &mut Vec<SrcEvent>) {
        let list = std::fs::read_dir(self.root.join("sys/class/input")).into_iter().flatten().flatten();
        let events = list.filter(|e| e.file_name().to_string_lossy().starts_with("event"));
        let events = events.map(|e| (std::fs::read_link(e.path()).unwrap_or(e.path()), e.file_name()));
        let mut events: Vec<(PathBuf, String)> = events.map(|(p, e)| (p, e.to_string_lossy().into_owned())).collect();
        events.sort();
        let here: HashSet<&PathBuf> = events.iter().map(|e| &e.0).collect();
        self.nodes.retain(|p, _| here.contains(p));
        self.refused.retain(|p| here.contains(p));
        for (at, event) in &events {
            // (Until udev has looked at it, it is asked for again.)
            if self.nodes.get(at).is_none_or(|n| n.joystick.is_none()) {
                self.nodes.extend(node(&self.root, event).map(|n| (at.clone(), n)));
            }
        }
        // A part of a device whose main part gilrs has shares its ids. It is
        // left alone: it would look like a second device of the model, and
        // could take the first one's place in the bindings.
        let main: HashSet<(u16, u16)> = self.nodes.values().filter(|n| n.in_gilrs()).filter_map(|n| n.usb).collect();
        let shares = |n: &Node| n.usb.is_some_and(|u| main.contains(&u));
        let wanted = |n: &Node| n.joystick.is_some() && n.wanted() && !shares(n);
        let was = std::mem::take(&mut self.settled);
        self.settled = self.nodes.iter().filter(|(_, n)| wanted(n)).map(|(p, _)| p.clone()).collect();
        for (at, _) in &events {
            if !was.contains(at) || !self.settled.contains(at) || self.held.contains_key(at) {
                continue;
            }
            let node = self.nodes[at].clone();
            let path = self.root.join("dev/input").join(&node.event);
            match (self.open)(&path) {
                Ok(reader) => {
                    let id = self.ids;
                    self.ids += 1;
                    println!("controller    connected: {} (not a gamepad: bind it)", node.name);
                    out.push(SrcEvent::Connected(Seen {
                        id,
                        name: node.name.clone(),
                        usb: node.usb,
                        place: None,
                        auto: Class::Named,
                        // (As of gilrs' devices: not known until it moves.)
                        values: Vec::new(),
                        has: node.elements(),
                    }));
                    self.held.insert(at.clone(), Held { id, node, reader });
                }
                Err(e) if self.refused.insert(at.clone()) => println!(
                    "controller    {} can't be opened ({}: {e}): docs/wheels.md, \"Linux\"",
                    node.name,
                    path.display()
                ),
                Err(_) => {}
            }
        }
    }
}

/// The system's own, where gilrs leaves some out.
#[cfg(target_os = "linux")]
pub fn system() -> Option<Dropped> {
    Some(Dropped::new(Path::new("/"), Box::new(evdev::open)))
}
#[cfg(not(target_os = "linux"))]
pub fn system() -> Option<Dropped> {
    None
}

#[cfg(target_os = "linux")]
mod evdev;
#[cfg(test)]
mod tests;
