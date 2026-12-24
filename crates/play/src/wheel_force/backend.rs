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
}

/// A device held open. Dropping it erases its effects.
pub trait Backend {
    fn caps(&self) -> Caps;
    /// Make the effect, or change it in place.
    fn upload(&mut self, p: Params) -> io::Result<()>;
    fn play(&mut self, e: Effect) -> io::Result<()>;
    fn stop(&mut self, e: Effect) -> io::Result<()>;
    fn autocentre(&mut self, value: u16) -> io::Result<()>;
}
