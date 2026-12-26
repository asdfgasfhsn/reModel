//! What a force feedback device can be told. Two of them: evdev
//! (`evdev.rs`) and the tests' recorder.

use std::io;

/// Constant force direction, always: the sign is in the level (a positive
/// level pushes left).
pub const DIRECTION: u16 = 0x4000;
/// Each effect's length, and how often it is uploaded and played again: a
/// hung player leaves the wheel free.
pub const LEASE_MS: u16 = 300;
pub const RENEW_MS: u16 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Constant,
    Spring,
}

/// An effect's parameters; its length is always [`LEASE_MS`]. No damper yet: the
/// `evdev` crate gives one no conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Params {
    Constant { direction: u16, level: i16 },
    Spring { coefficient: i16, saturation: u16 },
}

impl Params {
    pub fn effect(self) -> Effect {
        match self {
            Params::Constant { .. } => Effect::Constant,
            Params::Spring { .. } => Effect::Spring,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub constant: bool,
    pub spring: bool,
    pub autocentre: bool,
    /// Effects it can hold at once.
    pub effects: usize,
    /// Its own centring could not be switched off, or read: it may pull
    /// beside what is sent.
    pub own_pull: bool,
}

/// A device held open. Dropping it erases its effects.
pub trait Backend {
    fn caps(&self) -> Caps;
    /// Make the effect, or change it in place.
    fn upload(&mut self, p: Params) -> io::Result<()>;
    fn play(&mut self, e: Effect) -> io::Result<()>;
    fn stop(&mut self, e: Effect) -> io::Result<()>;
    fn autocentre(&mut self, value: u16) -> io::Result<()>;

    // What only DirectInput needs; a device that is ours while open does
    // none of it.

    /// Take the device, before force is written. [`lost`]: not now.
    fn acquire(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// Give it back: nothing is playing.
    fn release(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// The steering as the taken device itself reads it, -1 to 1; None: it
    /// is not one that reads it.
    fn position(&mut self) -> Option<io::Result<f32>> {
        None
    }
    /// The device is being closed (released already): hand back what was
    /// changed for as long as it was ours.
    fn put_back(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// The spring is sent steep, its level the most it reaches: force from a
    /// spring grows with the distance from the centre, and at the level
    /// itself as the slope it gets there only at the end of travel. Else the
    /// slope is the level.
    fn steep_spring(&self) -> bool {
        false
    }
    /// The backend turns autocentre off while it has the device.
    fn turns_autocentre_off(&self) -> bool {
        false
    }
    /// Put autocentre back after a run that was killed; `default`: the
    /// driver's at plug-in.
    fn restore(&mut self, default: u16) -> io::Result<()> {
        self.autocentre(default)
    }
}

/// The device was taken from us (another window, another program): not a
/// failure.
#[derive(Debug)]
pub struct Lost(pub String);
/// The device is no longer there.
#[derive(Debug)]
pub struct Unplugged(pub String);

macro_rules! error {
    ($t:ident) => {
        impl std::fmt::Display for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
        impl std::error::Error for $t {}
    };
}
error!(Lost);
error!(Unplugged);

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn lost(why: impl Into<String>) -> io::Error {
    io::Error::other(Lost(why.into()))
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn unplugged(why: impl Into<String>) -> io::Error {
    io::Error::other(Unplugged(why.into()))
}

pub fn is_lost(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Lost>())
}

pub fn is_unplugged(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Unplugged>())
}
