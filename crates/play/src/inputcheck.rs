//! The controller check (docs/play.md, "Reporting a problem"): what the
//! devices deliver, counted from the same path the player plays by.
//!
//! While the check page is open, `poll_pads` and the keyboard handler
//! feed every raw event here (`pad_event`, `key_event`), and after each the
//! player says what each of the game's own buttons holds through its
//! bindings (`action_device`). The game is paused behind the menu and
//! reads nothing, so a press is judged by its length: one that ends within
//! a game frame can fall between two of the game's reads and never reach
//! it (`is_short`), and is counted as short. The same events give, per
//! device, the button
//! and axis ids with their names, press durations against the game's
//! frame, events per second, and whether two devices deliver the same
//! press (a Steam Input virtual pad beside the real one, a keyboard
//! emulated from a pad).

use gilrs::EventType;
use std::collections::BTreeMap;
#[cfg(not(test))]
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One game frame (the arcade's 57.52 Hz): a press shorter than this can
/// fall between two reads of the inputs.
pub const FRAME: Duration = Duration::from_micros(17_385);

/// One game frame of a Model 3 board (its nominal 60 Hz).
pub const FRAME_M3: Duration = Duration::from_micros(16_667);

/// A gamepad's GUID as gilrs reports it (hex).
pub fn pad_guid(p: &gilrs::Gamepad) -> String {
    p.uuid().iter().map(|b| format!("{b:02x}")).collect()
}

/// While the check is open: the connected devices, with their elements'
/// state (either player's pad loop, each time it reads the pads).
pub fn see_pads(g: &gilrs::Gilrs) {
    with(|l| {
        if l.on {
            l.set_pads(g.gamepads().map(|(_, p)| PadSnap::of(&p)).collect());
        }
    });
}

/// While the check is open: a gamepad's raw event, as gilrs gave it.
pub fn see_pad_event(g: &gilrs::Gilrs, ev: &gilrs::Event, now: Instant) {
    with(|l| {
        if l.on {
            let p = g.gamepad(ev.id);
            l.pad_event(p.name(), &pad_guid(&p), &ev.event, now);
        }
    });
}

/// What each of a game's buttons holds now, read through its `bindings`
/// (either board's: `romset::Bindings`) from the devices as they are, not
/// the menu's gate: the `keys` held and `pad`, with the player's
/// `tuning`, and the named devices `joy` with their `wheel` tuning (the
/// Model 2 player's; None on Model 3, which has none yet). `frame` is the
/// game's frame, by which a press is short.
pub fn sample(
    bindings: &romset::Bindings,
    keys: &std::collections::HashSet<winit::keyboard::KeyCode>,
    pad: Option<gilrs::Gamepad>,
    tuning: crate::controls::Tuning,
    (joy, wheel): (Option<&crate::joy::Joy>, crate::joy::WheelTuning),
    frame: Duration,
) {
    let now = Instant::now();
    let b = bindings;
    let n = b.controls().buttons.len();
    // The devices as they are: no taps held over, no gate, the one pad.
    let axes = pad.as_ref().map(crate::controls::raw_axes);
    let mut dirs = romset::StickDirs::default();
    let dirs = crate::controls::read_sticks(&mut dirs, axes.as_ref(), tuning);
    let buttons = crate::controls::buttons_down(|b| pad.as_ref().is_some_and(|p| p.is_pressed(b)));
    let devices =
        crate::controls::Devices { keys, axes, buttons, tuning, dirs, steer: [0.0; 8], joy, mine: None, wheel };
    with(|l| {
        l.frame = frame;
        if l.acts.len() != n {
            let acts = (0..n)
                .map(|i| {
                    let keys = b.button(i).iter().map(|x| x.text()).collect::<Vec<_>>().join(" / ");
                    (b.controls().buttons[i].label(), keys)
                })
                .collect();
            l.set_actions(acts);
        }
        for i in 0..n {
            l.action_device(i, model2::input::held(&devices, b.button(i)), now);
        }
    });
}

/// The same press on two devices within this is one press delivered twice.
const TWICE: Duration = Duration::from_millis(5);
/// A keyboard press and a pad press within this are treated as together.
const TOGETHER: Duration = Duration::from_millis(3);

/// Whether a press held for `held` is shorter than one `frame` of the game:
/// it can have fallen between two reads of the inputs.
pub fn is_short(held: Duration, frame: Duration) -> bool {
    held < frame
}

/// The text for a press length: "12 ms", or "0.8 ms" under 10.
fn ms(d: Duration) -> String {
    let v = d.as_secs_f64() * 1000.0;
    if v < 10.0 {
        format!("{v:.1} ms")
    } else {
        format!("{v:.0} ms")
    }
}

/// What a device's button (or key) has done.
#[derive(Clone, Debug, Default)]
pub struct Btn {
    /// The device's own code for it (`code 304`).
    pub code: String,
    pub presses: u32,
    /// Presses that ended within a game frame.
    pub short: u32,
    pub total: Duration,
    pub min: Option<Duration>,
    pub max: Duration,
    down: Option<Instant>,
}

impl Btn {
    fn press(&mut self, now: Instant) {
        if self.down.is_none() {
            self.presses += 1;
            self.down = Some(now);
        }
    }

    fn release(&mut self, now: Instant, frame: Duration) {
        if let Some(t) = self.down.take() {
            let d = now.saturating_duration_since(t);
            self.total += d;
            self.max = self.max.max(d);
            self.min = Some(self.min.map_or(d, |m| m.min(d)));
            if is_short(d, frame) {
                self.short += 1;
            }
        }
    }
}

/// What a device's axis has done.
#[derive(Clone, Debug)]
pub struct AxisStat {
    pub code: String,
    pub events: u32,
    pub min: f32,
    pub max: f32,
    pub last: f32,
}

/// One device the events came from.
#[derive(Clone, Debug)]
pub struct Dev {
    pub name: String,
    /// "gamepad", "keyboard" or "scripted".
    pub kind: &'static str,
    /// The device's id as the OS and gilrs give it (the GUID), if any.
    pub id: String,
    pub events: u64,
    pub first: Option<Instant>,
    pub last: Option<Instant>,
    /// The most events in one second.
    pub peak: u32,
    bucket: (u64, u32),
    pub buttons: BTreeMap<String, Btn>,
    pub axes: BTreeMap<String, AxisStat>,
    /// Every element that sent an event, by the device's native code.
    pub raw: BTreeMap<u32, Elem>,
}

impl Dev {
    fn new(name: &str, kind: &'static str, id: &str) -> Dev {
        Dev {
            name: name.to_string(),
            kind,
            id: id.to_string(),
            events: 0,
            first: None,
            last: None,
            peak: 0,
            bucket: (0, 0),
            buttons: BTreeMap::new(),
            axes: BTreeMap::new(),
            raw: BTreeMap::new(),
        }
    }

    fn event(&mut self, now: Instant, start: Instant) {
        self.events += 1;
        self.first.get_or_insert(now);
        self.last = Some(now);
        let sec = now.saturating_duration_since(start).as_secs();
        if self.bucket.0 != sec {
            self.bucket = (sec, 0);
        }
        self.bucket.1 += 1;
        self.peak = self.peak.max(self.bucket.1);
    }

    /// Events per second over the time between its first and last event.
    pub fn rate(&self) -> f64 {
        match (self.first, self.last) {
            (Some(a), Some(b)) if b > a => self.events as f64 / b.duration_since(a).as_secs_f64(),
            _ => 0.0,
        }
    }

    /// Presses that ended within a game frame, over all its buttons.
    pub fn short(&self) -> u32 {
        self.buttons.values().map(|b| b.short).sum()
    }

    pub fn presses(&self) -> u32 {
        self.buttons.values().map(|b| b.presses).sum()
    }
}

/// One element of a device (a button, an axis, a hat half), by its native
/// code: what gilrs called it and the range of values it sent.
#[derive(Clone, Debug)]
pub struct Elem {
    /// The event kind gilrs delivered it as: an axis or a button.
    pub axis: bool,
    /// gilrs' name for it ("LeftStickX", "LeftTrigger2", "Unknown").
    pub label: String,
    pub min: f32,
    pub max: f32,
    pub last: f32,
    pub changes: u32,
}

impl Elem {
    fn new(axis: bool, label: String, v: f32) -> Elem {
        Elem { axis, label, min: v, max: v, last: v, changes: 0 }
    }

    fn change(&mut self, v: f32) {
        self.changes += 1;
        self.min = self.min.min(v);
        self.max = self.max.max(v);
        self.last = v;
    }
}

/// Whether the OS's native `code` is an axis there, if the codes say.
pub fn native_axis(code: u32) -> Option<bool> {
    native_axis_on(code, cfg!(windows), cfg!(target_os = "linux"))
}

/// Windows' raw controllers: `kind << 16 | index`, kind 0 a button, 1 an
/// axis, 2 a hat's half; Linux evdev: `type << 16 | code`, type 3 (EV_ABS)
/// an axis, 1 (EV_KEY) a button. Other systems: unknown.
fn native_axis_on(code: u32, windows: bool, linux: bool) -> Option<bool> {
    let kind = code >> 16;
    if windows {
        match kind {
            0 => Some(false),
            1 | 2 => Some(true),
            _ => None,
        }
    } else if linux {
        match kind {
            1 => Some(false),
            3 => Some(true),
            _ => None,
        }
    } else {
        None
    }
}

/// A connected device as the check lists it, whether it sent anything or not.
#[derive(Clone, Debug, Default)]
pub struct PadSnap {
    pub name: String,
    /// The GUID (hex), as `Dev::id`.
    pub id: String,
    /// "346e:0004", or empty.
    pub usb: String,
    /// How gilrs maps it, as text.
    pub mapping: String,
    /// Every element gilrs holds a state for: native code, is an axis, value.
    pub elems: Vec<(u32, bool, f32)>,
}

impl PadSnap {
    /// Read a gilrs gamepad's identity and the state of every element.
    pub fn of(p: &gilrs::Gamepad) -> PadSnap {
        let usb = match (p.vendor_id(), p.product_id()) {
            (Some(v), Some(d)) => format!("{v:04x}:{d:04x}"),
            _ => String::new(),
        };
        let mapping = match p.mapping_source() {
            gilrs::MappingSource::SdlMappings => {
                format!("SDL mapping{}", p.map_name().map(|n| format!(" \"{n}\"")).unwrap_or_default())
            }
            gilrs::MappingSource::Driver => "driver default (no SDL mapping)".to_string(),
            gilrs::MappingSource::None => "none (every element is Unknown)".to_string(),
        };
        let st = p.state();
        let mut elems: Vec<(u32, bool, f32)> = st.buttons().map(|(c, d)| (c.into_u32(), false, d.value())).collect();
        elems.extend(st.axes().map(|(c, d)| (c.into_u32(), true, d.value())));
        PadSnap { name: p.name().to_string(), id: crate::players::uuid_hex(p), usb, mapping, elems }
    }
}

/// One raw event as a line of the dump: the time, the device, the native
/// code (decimal and hex), what gilrs called it, and the value.
pub fn event_line(secs: f64, name: &str, ev: &EventType) -> Option<String> {
    Some(match ev {
        EventType::AxisChanged(a, v, c) => {
            line(secs, name, "axis", &format!("{a:?}"), c.into_u32(), &format!("value {v:+.4}"))
        }
        EventType::ButtonChanged(b, v, c) => {
            line(secs, name, "button", &format!("{b:?}"), c.into_u32(), &format!("value {v:+.4}"))
        }
        EventType::ButtonPressed(b, c) => line(secs, name, "button", &format!("{b:?}"), c.into_u32(), "pressed"),
        EventType::ButtonReleased(b, c) => line(secs, name, "button", &format!("{b:?}"), c.into_u32(), "released"),
        EventType::Connected => format!("{secs:8.3}  {name}  connected"),
        EventType::Disconnected => format!("{secs:8.3}  {name}  disconnected"),
        _ => return None,
    })
}

fn line(secs: f64, name: &str, kind: &str, label: &str, code: u32, what: &str) -> String {
    format!("{secs:8.3}  {name}  {kind:<6} code {} {label:<14} {what}", code_text(code))
}

fn code_text(c: u32) -> String {
    format!("{c} (0x{c:x})")
}

/// One of the game's own buttons, as the check follows it.
#[derive(Clone, Debug, Default)]
pub struct Act {
    pub name: String,
    /// What the bindings say presses it ("Z / Up / A").
    pub keys: String,
    pub presses: u32,
    /// Presses held for a game frame or more.
    pub reached: u32,
    /// Presses that ended within a frame: they may never reach the game.
    pub short: u32,
    /// Held now, as the devices say.
    pub down: Option<Instant>,
    /// The shortest and longest press, device side.
    pub min: Option<Duration>,
    pub max: Duration,
}

/// The check's counters: one per player run, cleared by the page.
#[derive(Debug, Default)]
pub struct InputLog {
    /// The check page is open: events are counted.
    pub on: bool,
    started: Option<Instant>,
    pub devices: Vec<Dev>,
    pub acts: Vec<Act>,
    /// The same button pressed within `TWICE` on two different gamepads,
    /// by their names, and how often.
    pub twice: BTreeMap<String, u32>,
    /// A keyboard press within `TOGETHER` of a pad's, or the other way.
    pub together: u32,
    pub steam: bool,
    /// The connected devices, refreshed while the check is open.
    pub pads: Vec<PadSnap>,
    last_pad: Option<(Instant, usize, String)>,
    last_key: Option<Instant>,
    /// The latest press of each pad button (by name): when and on which device.
    recent: BTreeMap<String, (Instant, usize)>,
    /// The game's frame, for the short count.
    pub frame: Duration,
}

#[cfg(not(test))]
static LOG: Mutex<Option<InputLog>> = Mutex::new(None);

/// Run `f` on the check's counters (shared: the player feeds them, the page
/// reads them).
#[cfg(not(test))]
pub fn with<R>(f: impl FnOnce(&mut InputLog) -> R) -> R {
    let mut g = LOG.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| InputLog { frame: FRAME, ..Default::default() }))
}

// In tests each thread has its own counters: tests run in parallel, and one
// test's menu closing must not switch off another's check.
#[cfg(test)]
thread_local! {
    static LOG: std::cell::RefCell<InputLog> =
        std::cell::RefCell::new(InputLog { frame: FRAME, ..Default::default() });
}

#[cfg(test)]
pub fn with<R>(f: impl FnOnce(&mut InputLog) -> R) -> R {
    LOG.with(|l| f(&mut l.borrow_mut()))
}

impl InputLog {
    /// Counters that are on, for a run with no menu (`--joy-dump`).
    pub fn counting() -> InputLog {
        InputLog { on: true, frame: FRAME, ..Default::default() }
    }

    /// Count from now: the page opened or the counters were cleared.
    pub fn clear(&mut self) {
        self.started = Some(Instant::now());
        self.devices.clear();
        self.twice.clear();
        self.together = 0;
        self.last_pad = None;
        self.last_key = None;
        self.recent.clear();
        for a in &mut self.acts {
            *a = Act { name: std::mem::take(&mut a.name), keys: std::mem::take(&mut a.keys), ..Default::default() };
        }
    }

    /// The game's buttons, with what presses each; keeps the counts of
    /// those already there (a game's controls are the same all session).
    pub fn set_actions(&mut self, acts: Vec<(String, String)>) {
        if self.acts.len() == acts.len() && self.acts.iter().zip(&acts).all(|(a, b)| a.name == b.0 && a.keys == b.1) {
            return;
        }
        self.acts = acts.into_iter().map(|(name, keys)| Act { name, keys, ..Default::default() }).collect();
    }

    fn dev(&mut self, name: &str, kind: &'static str, id: &str) -> usize {
        match self.devices.iter().position(|d| d.name == name && d.id == id && d.kind == kind) {
            Some(i) => i,
            None => {
                self.devices.push(Dev::new(name, kind, id));
                self.devices.len() - 1
            }
        }
    }

    fn start(&mut self, now: Instant) -> Instant {
        *self.started.get_or_insert(now)
    }

    /// Record the element an event came from in the device's raw table.
    fn raw_event(&mut self, name: &str, id: &str, ev: &EventType) {
        let (axis, label, code, v, counts) = match ev {
            EventType::AxisChanged(a, v, c) => (true, format!("{a:?}"), c.into_u32(), *v, true),
            EventType::ButtonChanged(b, v, c) => (false, format!("{b:?}"), c.into_u32(), *v, true),
            EventType::ButtonPressed(b, c) => (false, format!("{b:?}"), c.into_u32(), 1.0, false),
            EventType::ButtonReleased(b, c) => (false, format!("{b:?}"), c.into_u32(), 0.0, false),
            _ => return,
        };
        self.raw_note(name, id, axis, label, code, v, counts);
    }

    /// Note an element's event: `counts` is false for a press or release,
    /// since every button event comes with its own ButtonChanged.
    #[allow(clippy::too_many_arguments)]
    fn raw_note(&mut self, name: &str, id: &str, axis: bool, label: String, code: u32, v: f32, counts: bool) {
        let i = self.dev(name, "gamepad", id);
        let e = self.devices[i].raw.entry(code).or_insert_with(|| Elem::new(axis, label.clone(), v));
        e.axis = axis;
        e.label = label;
        if counts {
            e.change(v);
        }
    }

    /// Replace the list of connected devices.
    pub fn set_pads(&mut self, pads: Vec<PadSnap>) {
        self.pads = pads;
    }

    /// The raw tables of every connected device (and of any that sent
    /// events and went away), as text for `controllers.txt` and the page.
    pub fn raw_text(&self) -> String {
        let mut s = String::from(
            "Raw elements (codes as the system gives them, decimal and hex; values as gilrs scales them: axes -1..1, buttons 0..1)\n",
        );
        let mut seen = vec![false; self.devices.len()];
        for p in &self.pads {
            let dev = self.devices.iter().position(|d| d.kind == "gamepad" && d.name == p.name && d.id == p.id);
            if let Some(i) = dev {
                seen[i] = true;
            }
            s.push_str(&raw_device(&p.name, &p.id, &p.usb, &p.mapping, true, dev.map(|i| &self.devices[i]), &p.elems));
        }
        for (i, d) in self.devices.iter().enumerate() {
            if d.kind == "gamepad" && !seen[i] {
                s.push_str(&raw_device(&d.name, &d.id, "", "", false, Some(d), &[]));
            }
        }
        if self.pads.is_empty() && self.devices.iter().all(|d| d.kind != "gamepad") {
            s.push_str("  no controller connected\n");
        }
        s
    }

    /// A gamepad event. `name` and `id` say which pad.
    pub fn pad_event(&mut self, name: &str, id: &str, ev: &EventType, now: Instant) {
        if !self.on {
            return;
        }
        if name.to_lowercase().contains("steam") {
            self.steam = true;
        }
        let start = self.start(now);
        let frame = self.frame;
        self.raw_event(name, id, ev);
        let (label, code, kind) = match ev {
            EventType::ButtonPressed(b, c) => (format!("{b:?}"), c.into_u32(), 1),
            EventType::ButtonReleased(b, c) => (format!("{b:?}"), c.into_u32(), 2),
            EventType::ButtonChanged(b, _, c) => (format!("{b:?}"), c.into_u32(), 3),
            EventType::AxisChanged(a, v, c) => {
                let i = self.dev(name, "gamepad", id);
                let d = &mut self.devices[i];
                d.event(now, start);
                let s = d.axes.entry(format!("{a:?}")).or_insert(AxisStat {
                    code: format!("code {}", c.into_u32()),
                    events: 0,
                    min: *v,
                    max: *v,
                    last: *v,
                });
                s.events += 1;
                s.min = s.min.min(*v);
                s.max = s.max.max(*v);
                s.last = *v;
                return;
            }
            _ => return,
        };
        let i = self.dev(name, "gamepad", id);
        self.devices[i].event(now, start);
        if kind == 3 {
            // An analog button's value: counted as an event, its press and
            // release come as their own events.
            return;
        }
        let b = self.devices[i].buttons.entry(label.clone()).or_default();
        b.code = format!("code {code}");
        if kind == 1 {
            b.press(now);
            if let Some((t, other)) = self.recent.get(&label).copied() {
                if other != i && now.saturating_duration_since(t) <= TWICE {
                    let key = format!("{} and {}", self.devices[other].name, self.devices[i].name);
                    *self.twice.entry(key).or_default() += 1;
                }
            }
            self.recent.insert(label.clone(), (now, i));
            if self.last_key.is_some_and(|k| now.saturating_duration_since(k) <= TOGETHER) {
                self.together += 1;
            }
            self.last_pad = Some((now, i, label));
        } else {
            b.release(now, frame);
        }
    }

    /// A key of the keyboard (`code` is the physical key's name).
    pub fn key_event(&mut self, code: &str, pressed: bool, repeat: bool, now: Instant) {
        if !self.on || repeat {
            return;
        }
        let start = self.start(now);
        let frame = self.frame;
        let i = self.dev("Keyboard", "keyboard", "");
        self.devices[i].event(now, start);
        let b = self.devices[i].buttons.entry(code.to_string()).or_default();
        if pressed {
            b.press(now);
            if self.last_pad.as_ref().is_some_and(|(t, _, _)| now.saturating_duration_since(*t) <= TOGETHER) {
                self.together += 1;
            }
            self.last_key = Some(now);
        } else {
            b.release(now, frame);
        }
    }

    /// What the devices say the game's button `i` holds now.
    pub fn action_device(&mut self, i: usize, held: bool, now: Instant) {
        if !self.on {
            return;
        }
        let frame = self.frame;
        let Some(a) = self.acts.get_mut(i) else { return };
        match (held, a.down) {
            (true, None) => {
                a.presses += 1;
                a.down = Some(now);
            }
            (false, Some(t)) => {
                a.down = None;
                let d = now.saturating_duration_since(t);
                a.max = a.max.max(d);
                a.min = Some(a.min.map_or(d, |m| m.min(d)));
                if is_short(d, frame) {
                    a.short += 1;
                } else {
                    a.reached += 1;
                }
            }
            _ => {}
        }
    }

    /// Duplicates worth telling about, as text.
    pub fn duplicates(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (who, n) in &self.twice {
            out.push(format!(
                "{who} delivered the same button within 5 ms {n} times: one of them is a copy of the other"
            ));
        }
        if self.together >= 3 {
            out.push(format!(
                "a keyboard key and a pad button arrived within 3 ms {} times: one device may be sending the other's input as keys",
                self.together
            ));
        }
        if self.steam {
            out.push(
                "a device is named Steam: Steam Input may be translating the controllers (a guess from the name)"
                    .into(),
            );
        }
        out
    }

    /// The summary for `controllers.txt` and the page's raw view.
    pub fn summary(&self, game: &str) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "game: {game}\ngame frame: {} (a press shorter than this can fall between two reads)\n",
            ms(self.frame)
        ));
        if let Some(t) = self.started {
            s.push_str(&format!("counted over {:.0} s\n", t.elapsed().as_secs_f64()));
        }
        s.push_str("\nGame buttons (presses / held a game frame or more / shorter than a frame, which may never reach the game)\n");
        if self.acts.is_empty() {
            s.push_str("  none (no game running)\n");
        }
        for a in &self.acts {
            s.push_str(&format!(
                "  {:<14} presses {:>3}  reached {:>3}  short {:>3}",
                a.name, a.presses, a.reached, a.short
            ));
            if let Some(m) = a.min {
                s.push_str(&format!("  held {}..{}", ms(m), ms(a.max)));
            }
            s.push_str(&format!("  [{}]\n", a.keys));
        }
        s.push_str("\nDevices\n");
        if self.devices.is_empty() {
            s.push_str("  no events seen\n");
        }
        for d in &self.devices {
            s.push_str(&format!(
                "  {} ({}{}): {} events, {:.0} per second while in use, up to {} in one second\n",
                d.name,
                d.kind,
                if d.id.is_empty() { String::new() } else { format!(", id {}", d.id) },
                d.events,
                d.rate(),
                d.peak
            ));
            s.push_str(&format!("    presses {}, shorter than a game frame {}\n", d.presses(), d.short()));
            for (name, b) in &d.buttons {
                let held = match b.min {
                    Some(m) => format!("held {}..{}, mean {}", ms(m), ms(b.max), ms(b.total / b.presses.max(1))),
                    None => "never released".to_string(),
                };
                s.push_str(&format!(
                    "    button {name:<14} {:<10} presses {:>3} short {:>3}  {held}\n",
                    b.code, b.presses, b.short
                ));
            }
            for (name, a) in &d.axes {
                s.push_str(&format!(
                    "    axis   {name:<14} {:<10} events {:>5}  range {:+.2}..{:+.2}\n",
                    a.code, a.events, a.min, a.max
                ));
            }
        }
        s.push('\n');
        s.push_str(&self.raw_text());
        s.push_str("\nDuplicate events\n");
        let dups = self.duplicates();
        if dups.is_empty() {
            s.push_str("  none seen\n");
        }
        for d in dups {
            s.push_str(&format!("  {d}\n"));
        }
        s
    }
}

/// One device's raw table: its identity line, then each element it has
/// (from the state gilrs holds, the events seen, or both).
fn raw_device(
    name: &str,
    id: &str,
    usb: &str,
    mapping: &str,
    connected: bool,
    dev: Option<&Dev>,
    state: &[(u32, bool, f32)],
) -> String {
    let mut s = format!(
        "  {name}: usb {}, uuid {}, mapping {}{}\n",
        if usb.is_empty() { "unknown" } else { usb },
        if id.is_empty() { "unknown" } else { id },
        if mapping.is_empty() { "unknown" } else { mapping },
        if connected { "" } else { " (no longer connected)" }
    );
    // Every code in either source, axes first.
    let mut codes: std::collections::BTreeSet<(bool, u32)> = std::collections::BTreeSet::new();
    for (c, a, _) in state {
        codes.insert((!*a, *c));
    }
    if let Some(d) = dev {
        for (c, e) in &d.raw {
            codes.insert((!e.axis, *c));
        }
    }
    if codes.is_empty() {
        s.push_str("    no elements known\n");
    }
    for &(not_axis, c) in &codes {
        let seen = dev.and_then(|d| d.raw.get(&c));
        let now = state.iter().find(|(sc, _, _)| *sc == c).map(|e| e.2);
        let kind = if not_axis { "button" } else { "axis  " };
        let label = seen.map_or("-", |e| e.label.as_str());
        let as_button = seen.is_some_and(|e| !e.axis && native_axis(c) == Some(true));
        s.push_str(&format!("    {kind} code {:<18} gilrs {label:<14}", code_text(c)));
        match seen {
            Some(e) => s.push_str(&format!(" range {:+.3}..{:+.3}  changes {:>4}", e.min, e.max, e.changes)),
            None => s.push_str("  no event seen"),
        }
        if let Some(v) = now.or(seen.map(|e| e.last)) {
            s.push_str(&format!("  now {v:+.3}"));
        }
        if as_button {
            s.push_str("  (an axis, delivered as a button)");
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn an_elements_range_and_changes_are_tracked() {
        let mut l = InputLog { on: true, frame: FRAME, ..Default::default() };
        for v in [0.0, 0.5, -0.25, 1.0, 0.75] {
            l.raw_note("Wheel", "u1", true, "Unknown".into(), 0x30000, v, true);
        }
        // A press and its ButtonChanged are one change.
        l.raw_note("Wheel", "u1", false, "South".into(), 1 << 16 | 4, 1.0, false);
        l.raw_note("Wheel", "u1", false, "South".into(), 1 << 16 | 4, 1.0, true);
        l.raw_note("Wheel", "u1", false, "South".into(), 1 << 16 | 4, 0.0, false);
        l.raw_note("Wheel", "u1", false, "South".into(), 1 << 16 | 4, 0.0, true);
        let d = &l.devices[0];
        let a = &d.raw[&0x30000];
        assert_eq!((a.min, a.max, a.last, a.changes), (-0.25, 1.0, 0.75, 5));
        let b = &d.raw[&(1 << 16 | 4)];
        assert_eq!((b.min, b.max, b.changes, b.axis), (0.0, 1.0, 2, false));
    }

    #[test]
    fn native_codes_say_whether_the_system_sent_an_axis() {
        // Windows raw controllers: kind in the high half.
        assert_eq!(native_axis_on(3, true, false), Some(false));
        assert_eq!(native_axis_on(1 << 16 | 3, true, false), Some(true));
        assert_eq!(native_axis_on(2 << 16 | 1, true, false), Some(true));
        // evdev: EV_KEY 1, EV_ABS 3.
        assert_eq!(native_axis_on(1 << 16 | 304, false, true), Some(false));
        assert_eq!(native_axis_on(3 << 16 | 1, false, true), Some(true));
        assert_eq!(native_axis_on(3 << 16 | 1, false, false), None);
    }

    #[test]
    fn the_raw_table_lists_the_device_and_flags_an_axis_sent_as_a_button() {
        let mut l = InputLog { on: true, frame: FRAME, ..Default::default() };
        // A pedal: native axis on Windows (kind 1), delivered as LeftTrigger2.
        let pedal = 1 << 16 | 3;
        l.raw_note("MOZA R5", "abcd", false, "LeftTrigger2".into(), pedal, 0.0, true);
        l.raw_note("MOZA R5", "abcd", false, "LeftTrigger2".into(), pedal, 0.8, true);
        l.set_pads(vec![PadSnap {
            name: "MOZA R5".into(),
            id: "abcd".into(),
            usb: "346e:0004".into(),
            mapping: "driver default (no SDL mapping)".into(),
            elems: vec![(pedal, false, 0.8), (0, false, 0.0), (1 << 16, true, 0.25)],
        }]);
        let t = l.raw_text();
        assert!(t.contains("MOZA R5: usb 346e:0004, uuid abcd, mapping driver default"), "{t}");
        assert!(t.contains("range +0.000..+0.800  changes    2  now +0.800"), "{t}");
        assert!(t.contains("no event seen  now +0.000"), "{t}");
        assert!(t.contains("axis   code 65536 (0x10000)"), "{t}");
        // The axis-as-button note depends on the system's code layout.
        assert_eq!(t.contains("an axis, delivered as a button"), cfg!(windows) || native_axis(pedal) == Some(true));
        // Axes list before buttons.
        assert!(t.find("axis   code").unwrap() < t.find("button code").unwrap(), "{t}");
        let s = l.summary("g");
        assert!(s.contains("Raw elements"), "the summary carries the raw table");
    }

    #[test]
    fn a_dump_line_has_time_device_code_label_and_value() {
        let t = line(1.5, "Wheel", "axis", "Unknown", 65537, "value -0.5000");
        assert_eq!(t, "   1.500  Wheel  axis   code 65537 (0x10001) Unknown        value -0.5000");
    }

    #[test]
    fn a_press_shorter_than_a_frame_is_short() {
        let f = FRAME;
        assert!(is_short(Duration::from_millis(5), f));
        assert!(is_short(Duration::from_micros(17_384), f));
        assert!(!is_short(Duration::from_micros(17_385), f));
        assert!(!is_short(Duration::from_millis(120), f));
    }

    #[test]
    fn a_tap_shorter_than_a_frame_is_counted_as_short() {
        let mut l = InputLog { on: true, frame: FRAME, ..Default::default() };
        l.set_actions(vec![("Jump".into(), "Z".into())]);
        let t0 = Instant::now();
        // A tap shorter than a frame, and a press held for a while.
        l.action_device(0, true, at(t0, 0));
        l.action_device(0, false, at(t0, 4));
        l.action_device(0, true, at(t0, 50));
        l.action_device(0, false, at(t0, 90));
        let a = &l.acts[0];
        assert_eq!((a.presses, a.reached, a.short), (2, 1, 1));
        assert_eq!(a.min, Some(Duration::from_millis(4)));
        assert_eq!(a.max, Duration::from_millis(40));
    }

    #[test]
    fn nothing_is_counted_while_the_check_is_off() {
        let mut l = InputLog { frame: FRAME, ..Default::default() };
        l.set_actions(vec![("Jump".into(), "Z".into())]);
        l.action_device(0, true, Instant::now());
        l.key_event("KeyZ", true, false, Instant::now());
        assert_eq!(l.acts[0].presses, 0);
        assert!(l.devices.is_empty());
    }

    #[test]
    fn key_presses_are_timed_and_repeats_ignored() {
        let mut l = InputLog { on: true, frame: FRAME, ..Default::default() };
        let t0 = Instant::now();
        l.key_event("KeyZ", true, false, at(t0, 0));
        l.key_event("KeyZ", true, true, at(t0, 30));
        l.key_event("KeyZ", false, false, at(t0, 8));
        let d = &l.devices[0];
        assert_eq!((d.presses(), d.short()), (1, 1));
        assert_eq!(d.events, 2);
    }

    #[test]
    fn keys_and_pad_buttons_at_once_are_noted() {
        let mut l = InputLog { on: true, frame: FRAME, ..Default::default() };
        let t0 = Instant::now();
        l.key_event("KeyZ", true, false, at(t0, 0));
        assert_eq!(l.together, 0);
        l.last_pad = Some((at(t0, 400), 0, "South".into()));
        l.key_event("KeyX", true, false, at(t0, 401));
        assert_eq!(l.together, 1);
    }
}
