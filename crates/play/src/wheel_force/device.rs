//! Which wheels may have force at all, and what is kept of one in
//! `devices.txt`.

use super::engine::{Limits, Tune, MIN_MAX, STRENGTH_MAX};
use super::games::Previews;
use romset::bindings::joy::{Element, ElementKind};
use winit::keyboard::KeyCode;

/// The player's own stop input, beside F10 (which always works).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stop {
    #[default]
    F10,
    Key(KeyCode),
    /// A button of the wheel.
    Button(Element),
}

impl Stop {
    /// As the screens and notices name it.
    pub fn name(self) -> String {
        match self {
            Stop::F10 => "F10".into(),
            Stop::Key(k) => {
                crate::controls::code_name(k).map_or("a key".into(), |c| romset::bindings::Input::Key(c.into()).text())
            }
            Stop::Button(e) if e.page != 0 => format!("Button {e}"),
            // (As the Controls page numbers them.)
            Stop::Button(e) => format!("Button {}", crate::joy::button_number(e.n, std::env::consts::OS)),
        }
    }

    /// Keys that work the menus (Page Up and Down change the tabs): none of them stops the force.
    pub fn menu_key(k: KeyCode) -> bool {
        use KeyCode::*;
        matches!(
            k,
            Enter
                | NumpadEnter
                | Space
                | Tab
                | Escape
                | ArrowUp
                | ArrowDown
                | ArrowLeft
                | ArrowRight
                | PageUp
                | PageDown
        )
    }

    fn parse(v: &str) -> Option<Stop> {
        if let Some(code) = v.strip_prefix("key:") {
            return crate::controls::key_code(code).filter(|&k| !Stop::menu_key(k)).map(Stop::Key);
        }
        let (n, page) = v.strip_prefix("button:")?.split_once(':')?;
        let e = Element { kind: ElementKind::Button, n: n.parse().ok()?, page: page.parse().ok()? };
        Some(Stop::Button(e))
    }

    fn text(self) -> Option<String> {
        match self {
            Stop::F10 => None,
            Stop::Key(k) => crate::controls::code_name(k).map(|c| format!("key:{c}")),
            Stop::Button(e) => Some(format!("button:{}:{}", e.n, e.page)),
        }
    }
}

/// How the wheel's driver takes commands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Driver {
    /// `hid-logitech` and its relatives: autocentre off at plug-in.
    #[default]
    Logitech,
    /// `hid-logitech-hidpp`: queues each command, so one upload a game frame.
    /// (No wheel of this kind is allowed yet.)
    #[cfg_attr(not(test), allow(dead_code))]
    HidPp,
    /// A PID wheel: autocentre fully on at plug-in. (No real wheel of this
    /// kind is allowed yet; the virtual one tests it.)
    #[cfg_attr(not(test), allow(dead_code))]
    Pid,
}

impl Driver {
    /// What autocentre is at plug-in, to put back.
    pub fn autocentre_default(self) -> u16 {
        match self {
            Driver::Pid => u16::MAX,
            _ => 0,
        }
    }
}

const LOGITECH: u16 = 0x046d;
const THRUSTMASTER: u16 = 0x044f;
const MOZA: u16 = 0x346e;

/// Why a wheel model gets no force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The G920 and G923.
    Queued,
    /// A G29 with its switch at PS4.
    Switch,
    DirectDrive,
    /// An id wheels have only until their driver wakes them: it may be any
    /// model.
    StartingUp,
    Unknown,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refusal::Queued => "the G920 and G923 get no force yet: rumble commands might run beside the force",
            Refusal::Switch => "set the switch behind the lights to PS3 and plug the wheel in again",
            Refusal::DirectDrive => "direct drive wheels get no force yet",
            Refusal::StartingUp => "the wheel is not woken by its driver yet, so its model is not known",
            Refusal::Unknown => "reModel does not know this wheel; it may be direct drive, which gets no force yet",
        })
    }
}

/// The driver of a wheel we know to be gear or belt driven, or why it gets no
/// force. Only wheels on the list: any other may be direct drive, which is
/// refused.
pub fn classify(usb: Option<(u16, u16)>) -> Result<Driver, Refusal> {
    classify_on(usb, cfg!(windows))
}

/// [`classify`] on Windows or elsewhere. A G29 at PS4 (046d:c260) has no
/// driver on Linux; on Windows that is the position Logitech asks for.
pub fn classify_on(usb: Option<(u16, u16)>, windows: bool) -> Result<Driver, Refusal> {
    match usb {
        Some((LOGITECH, 0xc260)) if windows => Ok(Driver::Logitech),
        Some((LOGITECH, 0xc24f | 0xc29b | 0xc299 | 0xc29a | 0xc298)) => Ok(Driver::Logitech),
        // (G920 and G923: they queue commands, and it is not proven that
        // the rumble thread stays out of the way. And before they are ever
        // allowed: renewals restart the 17 ms gap on that path, so one step
        // can reach 0.32 of full. Fix that first.)
        Some((LOGITECH, 0xc262 | 0xc266 | 0xc267 | 0xc26e)) => Err(Refusal::Queued),
        Some((LOGITECH, 0xc260)) => Err(Refusal::Switch),
        Some((LOGITECH, 0xc294 | 0xc261 | 0xc26d) | (THRUSTMASTER, 0xb65d | 0xb664 | 0xb691)) => {
            Err(Refusal::StartingUp)
        }
        Some((MOZA, _)) => Err(Refusal::DirectDrive),
        _ => Err(Refusal::Unknown),
    }
}

/// What `devices.txt` keeps of a wheel's force, per model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub on: bool,
    /// The push test passed.
    pub tested: bool,
    /// The steering was reversed in reModel when it did: passed for that way
    /// round only. (None: a pass from before this was kept.)
    pub reversed: Option<bool>,
    pub invert: bool,
    /// The axis was seen to go the way it was pushed in that test.
    pub known: bool,
    pub strength: Option<u8>,
    /// Whether reModel put `strength` there and not the player: a new test sets
    /// it anew. (None: not said, by a release that did not know.)
    pub strength_auto: Option<bool>,
    pub min: u8,
    pub stop: Stop,
    /// The games it has force in beside `indy500`.
    pub previews: Previews,
}

impl Saved {
    /// Take a `devices.txt` line; false if it is not one of ours.
    pub fn parse(&mut self, key: &str, v: &str) -> bool {
        let percent = |max: u8| v.parse().ok().filter(|n: &u8| *n <= max);
        match key {
            "wheel_force" => self.on = v == "on",
            "wheel_tested" => self.tested = v == "yes",
            "wheel_tested_reversed" => self.reversed = Some(v == "yes"),
            "wheel_invert" => self.invert = v == "yes",
            "wheel_known" => self.known = v == "yes",
            "wheel_strength" => self.strength = percent(STRENGTH_MAX),
            "wheel_strength_auto" => self.strength_auto = Some(v == "yes"),
            // (Releases up to 0.26 went to 20.)
            "wheel_min" => self.min = percent(20).unwrap_or(0).min(MIN_MAX),
            // (Releases up to 0.26 had a setting for the pull to the middle.)
            "wheel_centring" => {}
            "wheel_games" => self.previews = Previews::parse(v),
            "wheel_stop" => self.stop = Stop::parse(v).unwrap_or_default(),
            _ => return false,
        }
        true
    }

    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.on {
            s += "wheel_force = on\n";
        }
        if self.tested {
            s += "wheel_tested = yes\n";
        }
        if let Some(v) = self.reversed.filter(|_| self.tested) {
            s += &format!("wheel_tested_reversed = {}\n", if v { "yes" } else { "no" });
        }
        if self.invert {
            s += "wheel_invert = yes\n";
        }
        if self.known && self.tested {
            s += "wheel_known = yes\n";
        }
        if let Some(n) = self.strength {
            s += &format!("wheel_strength = {n}\n");
        }
        if let Some(v) = self.strength_auto {
            s += &format!("wheel_strength_auto = {}\n", if v { "yes" } else { "no" });
        }
        if self.min > 0 {
            s += &format!("wheel_min = {}\n", self.min);
        }
        if !self.previews.is_empty() {
            s += &format!("wheel_games = {}\n", self.previews.text());
        }
        if let Some(v) = self.stop.text() {
            s += &format!("wheel_stop = {v}\n");
        }
        s
    }

    /// As it counts with the steering this way round: a pass is for the way it
    /// was tested. (One that does not say is of before reModel could reverse
    /// the steering.)
    pub fn turned(self, reversed: Option<bool>) -> Saved {
        let same = reversed.is_none_or(|is| self.reversed.unwrap_or(false) == is);
        Saved { tested: self.tested && same, ..self }
    }

    /// The strength the player chose, if they did. (On Windows releases
    /// before 0.26.3 wrote their own defaults, 5 and 30, unmarked.)
    pub fn chosen_strength(&self, windows: bool) -> Option<u8> {
        self.strength.filter(|n| match self.strength_auto {
            Some(auto) => !auto,
            None => !(windows && [5, 30].contains(n)),
        })
    }

    pub fn tune(&self) -> Tune {
        self.tune_for(Limits::default())
    }

    /// [`Saved::tune`] with a system's defaults.
    pub fn tune_for(&self, limits: Limits) -> Tune {
        Tune {
            strength: self.strength.unwrap_or(limits.default),
            min: self.min,
            invert: self.invert,
            // (A floor is only learnt from an axis seen to move: a pass of
            // before this was kept.)
            known: self.tested && (self.known || self.min > 0),
        }
    }
}
