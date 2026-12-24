//! Which wheels may have force at all, and what is kept of one in
//! `devices.txt`.

use super::engine::{Tune, MIN_MAX, STRENGTH_DEFAULT, STRENGTH_MAX};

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
const MOZA: u16 = 0x346e;

/// The driver of a wheel we know to be gear or belt driven, or why it gets no
/// force. Only wheels on the list: any other may be direct drive, which is
/// refused.
pub fn classify(usb: Option<(u16, u16)>) -> Result<Driver, &'static str> {
    let unknown = "reModel does not know this wheel; it may be direct drive, which gets no force yet";
    match usb {
        Some((LOGITECH, 0xc24f | 0xc29b | 0xc299 | 0xc29a | 0xc298 | 0xc294)) => Ok(Driver::Logitech),
        // (G920 and G923: they queue commands, and it is not proven that
        // the rumble thread stays out of the way.)
        Some((LOGITECH, 0xc262 | 0xc266 | 0xc267 | 0xc26e)) => {
            Err("the G920 and G923 get no force yet: rumble commands might run beside the force")
        }
        Some((LOGITECH, 0xc260)) => Err("set the switch behind the lights to PS3 and plug the wheel in again"),
        Some((MOZA, _)) => Err("direct drive wheels get no force yet"),
        _ => Err(unknown),
    }
}

/// What `devices.txt` keeps of a wheel's force, per model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub on: bool,
    /// The push test passed.
    pub tested: bool,
    pub invert: bool,
    pub strength: Option<u8>,
    pub min: u8,
    pub centring: Option<u8>,
}

impl Saved {
    /// Take a `devices.txt` line; false if it is not one of ours.
    pub fn parse(&mut self, key: &str, v: &str) -> bool {
        let percent = |max: u8| v.parse().ok().filter(|n: &u8| *n <= max);
        match key {
            "wheel_force" => self.on = v == "on",
            "wheel_tested" => self.tested = v == "yes",
            "wheel_invert" => self.invert = v == "yes",
            "wheel_strength" => self.strength = percent(STRENGTH_MAX),
            "wheel_min" => self.min = percent(MIN_MAX).unwrap_or(0),
            "wheel_centring" => self.centring = percent(100),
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
        if self.invert {
            s += "wheel_invert = yes\n";
        }
        if let Some(n) = self.strength {
            s += &format!("wheel_strength = {n}\n");
        }
        if self.min > 0 {
            s += &format!("wheel_min = {}\n", self.min);
        }
        if let Some(n) = self.centring {
            s += &format!("wheel_centring = {n}\n");
        }
        s
    }

    pub fn tune(&self) -> Tune {
        Tune {
            strength: self.strength.unwrap_or(STRENGTH_DEFAULT),
            min: self.min,
            centring: self.centring.unwrap_or(100),
            invert: self.invert,
        }
    }
}
