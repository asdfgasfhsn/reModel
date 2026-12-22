//! Named devices: wheels, pedal sets, levers and any other controller that
//! is not a standard pad, read by the system's own element numbers and
//! bound by them (`romset::bindings::joy`), never by a pad's button names.
//!
//! - [`cal`]: what an axis' values mean (where it rests, how far it goes)
//!   and the calibration that finds out;
//! - [`capture`]: which element the player moved, to bind it.
//!
//! Neither knows gilrs, a window or a clock: they are fed values and the
//! time, so tests drive them with made-up devices.

// Not yet called from the player: the source over gilrs and the hooks come next.
#![allow(dead_code)]

pub mod cal;
pub mod capture;
