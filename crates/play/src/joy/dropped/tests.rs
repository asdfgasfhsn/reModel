//! On a made-up `/sys`, with made-up readers.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The values each device is to send; None: unplugged.
type Feed = Rc<RefCell<HashMap<String, Option<Vec<(u32, f32)>>>>>;

struct Fake(String, Feed);

impl Reader for Fake {
    fn read(&mut self) -> io::Result<Vec<(u32, f32)>> {
        match self.1.borrow_mut().get_mut(&self.0) {
            Some(Some(v)) => Ok(std::mem::take(v)),
            Some(None) => Err(io::Error::other("gone")),
            None => Ok(Vec::new()),
        }
    }
}

struct Pc {
    root: PathBuf,
    feed: Feed,
    d: Dropped,
    now: Instant,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Pc {
    fn new(name: &str) -> Pc {
        let root = std::env::temp_dir().join(format!("remodel-dropped-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sys/class/input")).unwrap();
        let feed = Feed::default();
        let f = feed.clone();
        let open: Open = Box::new(move |p| {
            let event = p.file_name().unwrap().to_string_lossy().into_owned();
            if event == "event99" {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(Box::new(Fake(event, f.clone())))
        });
        Pc { d: Dropped::new(&root, open), root, feed, now: Instant::now() }
    }
    fn plug(&self, n: u16, name: &str, usb: (u16, u16), key: &str, abs: &str, joystick: Option<bool>) {
        let dir = self.root.join(format!("sys/class/input/event{n}"));
        let put = |f: &str, t: &str| {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("{t}\n")).unwrap();
        };
        put("dev", &format!("13:{}", 64 + n));
        put("device/name", name);
        put("device/id/vendor", &format!("{:04x}", usb.0));
        put("device/id/product", &format!("{:04x}", usb.1));
        put("device/capabilities/key", key);
        put("device/capabilities/abs", abs);
        if let Some(j) = joystick {
            self.udev(n, j);
        }
    }
    fn udev(&self, n: u16, joystick: bool) {
        let dir = self.root.join("run/udev/data");
        std::fs::create_dir_all(&dir).unwrap();
        let more = if joystick { "E:ID_INPUT_JOYSTICK=1\n" } else { "" };
        std::fs::write(dir.join(format!("c13:{}", 64 + n)), format!("I:1\nE:ID_INPUT=1\n{more}")).unwrap();
    }
    fn unplug(&self, n: u16) {
        std::fs::remove_dir_all(self.root.join(format!("sys/class/input/event{n}"))).unwrap();
        self.feed.borrow_mut().insert(format!("event{n}"), None);
    }
    /// The next look at the devices.
    fn look(&mut self) -> Vec<SrcEvent> {
        self.now += EVERY;
        self.d.events(self.now)
    }
    fn names(&mut self) -> Vec<String> {
        let evs = [self.look(), self.look()].concat();
        let name = |e| if let SrcEvent::Connected(s) = e { Some(s.name) } else { None };
        evs.into_iter().filter_map(name).collect()
    }
}

/// BTN_TRIGGER (288): the fifth word, bit 32.
const TRIGGER: &str = "100000000 0 0 0 0";
const X: &str = "1";
const XYZ: &str = "7";

#[test]
fn capability_words() {
    assert!(bits("0").is_empty());
    assert_eq!(bits(TRIGGER), [288]);
    assert_eq!(bits("3 8000000000000001"), [0, 63, 64, 65]);
}

/// Every step of an axis arrives, and as gilrs gives it.
#[test]
fn values_are_scaled_as_gilrs_does() {
    assert_eq!([0, 127, 255].map(|v| in_range(0, 255, v)), [-0.9921875, 0.0, 1.0]);
    assert_eq!([-32768, 32767].map(|v| in_range(-32768, 32767, v))[1], 1.0);
    assert_eq!([0, 512, 1024].map(|v| in_range(0, 1024, v)), [-1.0, 0.0, 1.0]);
    assert!((0..65535).all(|v| in_range(0, 65535, v) < in_range(0, 65535, v + 1)));
    assert_eq!((in_range(0, 255, 300), in_range(0, 255, -9)), (1.0, -1.0), "more than it states");
    assert_eq!((in_range(0, 0, 0), in_range(5, 1, 3)), (0.0, 0.0));
    assert!(in_range(i32::MIN, i32::MAX, i32::MAX) <= 1.0);
}

#[test]
fn only_what_gilrs_leaves_out_is_taken() {
    let mut pc = Pc::new("filter");
    pc.plug(0, "Handbrake", (0x1209, 1), "0", X, Some(true));
    pc.plug(1, "One pedal, one button", (0x1209, 2), TRIGGER, X, Some(true));
    pc.plug(2, "Shifter", (0x1209, 3), TRIGGER, "0", Some(true));
    // gilrs has these.
    pc.plug(3, "Wheel", (0x1209, 4), TRIGGER, XYZ, Some(true));
    // No controllers: a keyboard, a tilt sensor, a mouse's volume wheel.
    pc.plug(4, "Keyboard", (0x1209, 5), "fffffffffffffffe", "0", Some(false));
    pc.plug(5, "Accelerometer", (0x1209, 6), "0", XYZ, Some(false));
    pc.plug(6, "Volume", (0x1209, 7), "0", "100000000", Some(true));
    // A second part of the wheel gilrs has.
    pc.plug(7, "Wheel extra", (0x1209, 4), "0", X, Some(true));
    // udev does not call it a joystick; the table knows it.
    pc.plug(8, "Pedals", (0x30b7, 0x1003), "0", X, Some(false));
    let mut names = pc.names();
    names.sort();
    assert_eq!(names, ["Handbrake", "One pedal, one button", "Pedals", "Shifter"]);
}

#[test]
fn it_is_read_and_goes_and_its_number_is_its_own() {
    let mut pc = Pc::new("read");
    pc.plug(5, "Handbrake", (0x1209, 1), "0", X, Some(true));
    assert_eq!(pc.look(), [], "its other parts may still come");
    let Some(SrcEvent::Connected(s)) = pc.look().pop() else { panic!() };
    assert_eq!((s.id, s.usb, s.has), (FIRST_ID, Some((0x1209, 1)), vec![Element::axis(0)]));
    pc.feed.borrow_mut().insert("event5".into(), Some(vec![(ABS << 16, 0.25), (5 << 16, 1.0)]));
    assert_eq!(pc.d.events(pc.now), [SrcEvent::Value(FIRST_ID, Element::axis(0), 0.25)]);
    pc.unplug(5);
    assert_eq!(pc.d.events(pc.now), [SrcEvent::Disconnected(FIRST_ID)]);
    pc.look();
    // Another device with the same event number.
    pc.feed.borrow_mut().clear();
    pc.plug(5, "Pedal", (0x1209, 2), "0", X, Some(true));
    assert_eq!(pc.names(), ["Pedal"]);
    assert_eq!(pc.d.held.values().next().unwrap().id, FIRST_ID + 1);
}

#[test]
fn it_waits_for_udev_and_tries_again_what_it_may_not_open() {
    let mut pc = Pc::new("udev");
    pc.plug(1, "Handbrake", (0x1209, 1), "0", X, None);
    assert!(pc.names().is_empty());
    pc.udev(1, true);
    assert_eq!(pc.names(), ["Handbrake"]);
    pc.plug(99, "Locked", (0x1209, 2), "0", X, Some(true));
    assert!(pc.names().is_empty());
    assert_eq!(pc.d.refused.len(), 1);
}

/// To the bindings it is a device like any other.
#[test]
fn a_handbrake_reaches_the_bindings() {
    use super::super::tests::Rig;
    let mut pc = Pc::new("joy");
    pc.plug(1, "Handbrake", (0x1209, 1), "0", X, Some(true));
    let mut r = Rig::new();
    r.j.dropped = Some(std::mem::replace(&mut pc.d, Dropped::new(Path::new("/nowhere"), Box::new(|_| panic!()))));
    let mut now = r.now;
    for _ in 0..2 {
        r.j.tick(now);
        now += EVERY;
    }
    let d = &r.j.devices(None)[0];
    assert!(d.likely && d.axes == 1 && d.name == "Handbrake" && d.usb == Some((0x1209, 1)), "{d:?}");
}
