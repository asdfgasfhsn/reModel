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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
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
