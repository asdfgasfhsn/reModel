//! How far a wheel turns, and how that is known: read from its driver
//! (Linux), measured by the quarter turn, or only typed in. The driver's
//! word goes first, since the range may have been changed since it was
//! measured. Only a range read or measured allows wheel force
//! ([`crate::wheel_force`]'s `range_gate`): its centring is worked out from
//! where the wheel is, and a typed number may be wrong.
//!
//! The driver's setting is only ever read. *Unconfirmed on a real wheel.*

use super::{DeviceKey, Joy, WheelTuning};
use romset::bindings::joy::Model;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The cabinets' own turn, as we take it. *Unconfirmed* and second-hand: the
/// figure is from another program's list, and no manual or measurement of a
/// cabinet that we know of says it. A wheel within a tenth of it is not scaled.
pub const CABINET: u16 = 270;

pub fn near_cabinet(turn: u16) -> bool {
    turn.abs_diff(CABINET) <= CABINET / 10
}

/// The wheel's whole turn, in turns of the game's full lock: 1 at least. The
/// steering and the force of the game's board both go by this.
pub fn scale(turn: Option<u16>, lock: u16) -> f32 {
    let (turn, lock) = (turn.unwrap_or(lock), lock.max(1));
    if lock == CABINET && near_cabinet(turn) {
        return 1.0;
    }
    (f32::from(turn) / f32::from(lock)).max(1.0)
}

/// How a wheel's range is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Driver,
    Measured,
    /// Typed in by the player: enough to steer by, not for force.
    Typed,
}

#[derive(Default)]
pub struct Ranges {
    /// Where `/sys` is; None: this system tells no range.
    pub root: Option<PathBuf>,
    read: BTreeMap<Model, u16>,
    /// The wheels already asked for the step ([`Joy::ask_range`]).
    asked: Vec<Model>,
}

/// Where this system's drivers say it.
pub fn system() -> Option<PathBuf> {
    cfg!(target_os = "linux").then(|| "/".into())
}

/// The range the driver of the wheel with these ids has set: the `range` file
/// Linux' Logitech driver documents, and other wheel drivers have too. None:
/// no such file, no sensible number in it, or two wheels that differ.
fn read(root: &Path, usb: (u16, u16)) -> Option<u16> {
    let mut found = None;
    for e in std::fs::read_dir(root.join("sys/class/input")).ok()?.flatten() {
        if !e.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let text = |f: &str| std::fs::read_to_string(e.path().join("device").join(f)).ok();
        let id = |f: &str| text(f).and_then(|t| u16::from_str_radix(t.trim(), 16).ok());
        if id("id/vendor").zip(id("id/product")) != Some(usb) {
            continue;
        }
        let turn = text("device/range").and_then(|t| t.trim().parse().ok());
        let Some(turn) = turn.filter(|t| super::devices::ROTATION.contains(t)) else { continue };
        if found.is_some_and(|f| f != turn) {
            return None;
        }
        found = Some(turn);
    }
    found
}

impl Joy {
    /// Ask the drivers again: at the start and when a device is plugged in,
    /// when a game starts, and before a range is measured.
    pub(super) fn read_ranges(&mut self) {
        let Some(root) = &self.ranges.root else { return };
        let mut now = BTreeMap::new();
        for d in &self.devs {
            if let Some(turn) = d.usb.and_then(|usb| read(root, usb)) {
                if self.ranges.read.get(&d.key.model) != Some(&turn) {
                    println!("controller    {} is set to turn {turn} degrees, says its driver", d.name);
                }
                now.insert(d.key.model, turn);
            }
        }
        self.ranges.read = now;
    }

    pub(super) fn range_read(&self, m: Model) -> Option<u16> {
        self.ranges.read.get(&m).copied()
    }

    fn range(&self, m: Model) -> Option<(u16, From)> {
        let kept = self.file.models.get(&m);
        let kept = kept.and_then(|k| Some((k.rotation?, if k.measured { From::Measured } else { From::Typed })));
        self.range_read(m).map(|t| (t, From::Driver)).or(kept)
    }

    pub fn range_of(&self, key: DeviceKey) -> Option<(u16, From)> {
        self.range(key.model)
    }

    pub(super) fn turns(&self, m: Model) -> Option<u16> {
        self.range(m).map(|r| r.0)
    }

    /// The range, if it was read or measured: what force may rely on.
    pub(super) fn sure_range(&self, m: Model) -> Option<u16> {
        self.range(m).filter(|r| r.1 != From::Typed).map(|r| r.0)
    }

    /// How much of the wheel's turn is the game's lock: the steering times
    /// this.
    pub(super) fn lock_scale(&self, m: Model, wheel: WheelTuning) -> f32 {
        scale(self.turns(m), wheel.lock)
    }

    /// What to tell the player whose wheel had force until now and has none
    /// for want of its range: once a run.
    pub fn ask_range(&mut self, s: &crate::wheel_force::Steering) -> Option<String> {
        let model = self.devs.iter().find(|d| d.id == s.id)?.key.model;
        let had = s.saved.on && s.saved.tested && s.calibrated && crate::wheel_force::classify(s.usb).is_ok();
        if !had || !crate::wheel_force::range_unknown(s) || self.ranges.asked.contains(&model) {
            return None;
        }
        self.ranges.asked.push(model);
        Some(
            "Wheel force waits for one step: how far your wheel turns. Pause, then Settings > Controls > Wheel \
             force. Your test is kept."
                .into(),
        )
    }
}

#[cfg(test)]
mod tests;
