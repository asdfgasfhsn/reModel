//! What a game's drive-board commands ask of a force feedback device, as a
//! generic value per command (`Feedback`), and the per-game decoding of
//! the command bytes (`FfProtocol`). Nothing here touches emulation: a
//! player reads the bytes the game wrote and turns the decoded value into
//! rumble (docs/force-feedback.md).
//!
//! Every reading of a byte here comes from scripted runs (the note's
//! section 1), not from a cabinet: what the real board does with a byte is
//! unconfirmed, and the guesses are marked where they are made. A byte not
//! listed decodes to `None` and makes no rumble.

/// One command's request, independent of the game and of the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
    /// How hard, 0 (nothing) to 1.
    pub strength: f32,
    /// Which side, -1 (left) to 1 (right), if the game says; `None` for a
    /// command with no side.
    pub side: Option<f32>,
    /// A one-off event (kept for a short time by the player) rather than a
    /// level the game restates each frame.
    pub pulse: bool,
}

impl Feedback {
    /// "No force": a command that is known to ask for nothing.
    pub const NONE: Feedback = Feedback { strength: 0.0, side: None, pulse: false };

    fn level(strength: f32, side: f32) -> Feedback {
        Feedback { strength: strength.clamp(0.0, 1.0), side: Some(side), pulse: false }
    }
}

/// The command protocol a game speaks to its drive board's force output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfProtocol {
    /// Sega Touring Car Championship and Indy 500: one byte a frame on I/O
    /// register 4. Guess: `0x5N` and `0x6N` (bit 3 clear) are a level N
    /// (1-7) to one side each; `0x30`, `0x34`, `0x38` and `0x00` are
    /// modes with no force. Which of 5 and 6 is left is a guess too: `0x6N`
    /// was seen with the wheel held left, but a force may push the other
    /// way (docs/force-feedback.md section 1).
    Wheel,
    /// Sega Rally Championship: one byte a frame on register 4. Seen: right
    /// `0xC0`-`0xCF` (`0xC0` idle), left `0x80`-`0x91`, `0x00` and `0x7E`
    /// in boot and menus. Guess: the low bits are the level.
    Rally,
    /// Daytona USA: sparse bytes on register 17 (the original Model 2
    /// board). Guess: `0x20`-`0x27`, a staircase seen while the wheel was
    /// held over, are short events whose size is the low three bits.
    /// `0x38`-`0x3C`, `0x42`, `0x52` and `0x53` around the race start are
    /// not decoded.
    Daytona,
}

impl FfProtocol {
    /// The request command `cmd` makes, or `None` if it is not one this
    /// protocol decodes (no rumble).
    pub fn decode(self, cmd: u8) -> Option<Feedback> {
        match self {
            FfProtocol::Wheel => match cmd {
                0x00 | 0x30 | 0x34 | 0x38 => Some(Feedback::NONE),
                c if matches!(c >> 4, 5 | 6) && c & 8 == 0 => {
                    let n = c & 7;
                    let side = if c >> 4 == 6 { -1.0 } else { 1.0 };
                    Some(Feedback::level(n as f32 / 7.0, side))
                }
                _ => None,
            },
            FfProtocol::Rally => match cmd {
                0x00 | 0x7e => Some(Feedback::NONE),
                0xc0..=0xcf => Some(Feedback::level((cmd & 0x0f) as f32 / 15.0, 1.0)),
                0x80..=0x91 => Some(Feedback::level((cmd & 0x1f) as f32 / 17.0, -1.0)),
                _ => None,
            },
            FfProtocol::Daytona => match cmd {
                0x01 | 0x03 => Some(Feedback::NONE),
                0x20..=0x27 => Some(Feedback { strength: ((cmd & 7) + 1) as f32 / 8.0, side: None, pulse: true }),
                _ => None,
            },
        }
    }

    /// Short name, for logs.
    pub fn name(self) -> &'static str {
        match self {
            FfProtocol::Wheel => "wheel",
            FfProtocol::Rally => "rally",
            FfProtocol::Daytona => "daytona",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_levels_and_sides() {
        let w = FfProtocol::Wheel;
        assert_eq!(w.decode(0x38), Some(Feedback::NONE));
        assert_eq!(w.decode(0x34), Some(Feedback::NONE));
        let f = w.decode(0x67).unwrap();
        assert_eq!((f.strength, f.side, f.pulse), (1.0, Some(-1.0), false));
        let f = w.decode(0x51).unwrap();
        assert_eq!((f.side, f.pulse), (Some(1.0), false));
        assert!((f.strength - 1.0 / 7.0).abs() < 1e-6);
        assert_eq!(w.decode(0x60).unwrap().strength, 0.0);
        // Every documented racing byte decodes; modes and unknowns do not rumble.
        for c in (0x51..=0x57).chain(0x61..=0x67).chain(0x50..=0x54).chain(0x60..=0x64) {
            assert!(w.decode(c).is_some(), "{c:#x}");
        }
        for c in [0xa0, 0x35, 0xb0, 0x40, 0x58, 0x98, 0xff] {
            assert_eq!(w.decode(c), None, "{c:#x}");
        }
    }

    #[test]
    fn rally_sides() {
        let r = FfProtocol::Rally;
        assert_eq!(r.decode(0xc0), Some(Feedback::level(0.0, 1.0)));
        assert_eq!(r.decode(0xcf).unwrap().side, Some(1.0));
        assert_eq!(r.decode(0xcf).unwrap().strength, 1.0);
        assert_eq!(r.decode(0x91).unwrap().side, Some(-1.0));
        assert_eq!(r.decode(0x91).unwrap().strength, 1.0);
        assert_eq!(r.decode(0x84).unwrap().side, Some(-1.0));
        assert_eq!(r.decode(0x7e), Some(Feedback::NONE));
        assert_eq!(r.decode(0x92), None);
        assert_eq!(r.decode(0x42), None);
    }

    #[test]
    fn daytona_pulses() {
        let d = FfProtocol::Daytona;
        let f = d.decode(0x23).unwrap();
        assert!(f.pulse && f.side.is_none());
        assert_eq!(f.strength, 0.5);
        assert_eq!(d.decode(0x27).unwrap().strength, 1.0);
        assert_eq!(d.decode(0x01), Some(Feedback::NONE));
        for c in [0x38, 0x3c, 0x42, 0x52, 0x53, 0x39, 0x3a, 0x28, 0x1f] {
            assert_eq!(d.decode(c), None, "{c:#x}");
        }
    }
}
