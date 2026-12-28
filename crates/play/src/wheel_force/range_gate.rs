//! The gate on a wheel's turning range: no force until it was measured or
//! read from the driver. The centring is worked out from where the wheel is,
//! in degrees, and a wrong range makes it several times too strong.
//!
//! `joy` leaves [`Steering::rotation`] empty for a range nobody checked
//! (`joy::range`). Asked in three places: [`super::allowed`], for a game,
//! [`super::Force::offer`], for the pages and the push test there (and again
//! while that runs), and the terminal's test (`cli.rs`).

use super::Steering;

/// Why, in the log and the pause menu.
pub const RANGE_TEXT: &str = "show how far the wheel turns first: Settings > Controls > Wheel force";

pub fn range_unknown(s: &Steering) -> bool {
    s.rotation.is_none()
}
