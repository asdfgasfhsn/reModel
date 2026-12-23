//! What a game's drive-board commands ask of a force feedback device, as a
//! generic value per command (`Feedback`: which kind of command, how
//! strong, which way it pushes), and the per-game decoding of the command
//! bytes (`FfProtocol`). Nothing here touches emulation, and nothing here
//! knows about pads: which commands a pad's motors play is the player's
//! rule (`crates/play/src/ff.rs`), and a wheel would use the same decoding.
//!
//! The readings come from the games' own code and test menus and from
//! scripted runs (docs/force-feedback.md, section 7). What a real board
//! does with a byte is unconfirmed. A byte not listed decodes to `None`.

/// What sort of thing a command asks for. The names follow `daytona`'s
/// drive board test where it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The steering force of the moment, restated every frame: a level, not
    /// an event.
    Force,
    /// A blow (a wall, another car): an event. ROLL LEFT and ROLL RIGHT in
    /// `daytona`'s test.
    Kick,
    /// SPRING: a state of the wheel.
    Spring,
    /// CLUTCH: a state of the wheel (`daytona` at low speed).
    Clutch,
    /// CENTERING: a state of the wheel.
    Center,
    /// UNCENTERING: `daytona` sends it after a car contact and over and over
    /// on rough ground, taking it back each time: an event.
    Uncenter,
}

/// One command's request, independent of the game and of the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
    pub kind: Kind,
    /// How strong, 0 (nothing) to 1.
    pub strength: f32,
    /// Which way it pushes the wheel, -1 (left) to 1 (right); `None` for a
    /// command with no direction. The obstacle is on the other side: a wall
    /// on the right pushes left.
    pub push: Option<f32>,
}

impl Feedback {
    fn new(kind: Kind, strength: f32) -> Feedback {
        Feedback { kind, strength, push: None }
    }

    fn pushing(kind: Kind, strength: f32, push: f32) -> Feedback {
        Feedback { kind, strength, push: Some(push) }
    }

    /// Strength and direction in one number, -1 (full left) to 1.
    pub fn signed(&self) -> f32 {
        self.strength * self.push.unwrap_or(0.0)
    }
}

/// The command protocol a game speaks to its drive board's force output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfProtocol {
    /// Sega Touring Car Championship: one byte a frame on I/O register 4, a
    /// signed steering force of 7 levels worked out from the front tyres.
    /// It has no command for a crash.
    Stcc,
    /// Indy 500: one byte a frame on register 4. `0x5N`/`0x6N` are the kick
    /// off a wall. The two other layers it sends in turn (`0xAN`, `0xBN`)
    /// and its `0x4N` have no confirmed meaning and are not decoded.
    Indy500,
    /// Sega Rally Championship: one byte a frame on register 4, a signed
    /// force of 32 levels. The full level came only from a crash in every
    /// run, so it is read as a kick.
    Rally,
    /// Daytona USA: sparse bytes on register 17 (the original Model 2
    /// board), each sent once, repeats left out.
    Daytona,
    /// OverRev and Super GT 24h: no command register; the force is in the
    /// byte with the lamps (register 5), in bits 4-7 (level) and 1 (side).
    /// The cabinet types below `kinds` do; the others put it elsewhere or
    /// lay it out another way. The type is the byte at `kind_at` in work RAM.
    LampByte { kind_at: u32, kinds: u8 },
    /// Wave Runner: commands for the valves of a ride-on cabinet, every bit
    /// inverted, one at a time from a queue and restated every frame on
    /// register 4. Most follow the handlebar and the waves; the blows are
    /// `0x6B`, `0x6D` and `0x68` (hits) and `0x54` (landing on the water).
    WaveRunner,
    /// No command is decoded: the game's rumble is all in its RAM tables
    /// (`games/bumps.rs`, `games/ground.rs`).
    Ram,
}

impl FfProtocol {
    /// The request command `cmd` makes, or `None` if it is not one this
    /// protocol decodes.
    pub fn decode(self, cmd: u8) -> Option<Feedback> {
        let level = (cmd & 7) as f32 / 7.0;
        // `0x5N` pushes left, `0x6N` right: named in `daytona`'s test, taken
        // over for the other two (their obstacles are on the same sides).
        let roll = if cmd >> 4 == 6 { 1.0 } else { -1.0 };
        match self {
            FfProtocol::Stcc => match cmd {
                // "No force" in play, and the bytes of menus and replays.
                0x00 | 0x30 | 0x34 | 0x38 => Some(Feedback::new(Kind::Force, 0.0)),
                0x50..=0x57 | 0x60..=0x67 => Some(Feedback::pushing(Kind::Force, level, roll)),
                _ => None,
            },
            FfProtocol::Indy500 => match cmd {
                0x30..=0x3f => Some(Feedback::new(Kind::Center, level)),
                0x50..=0x57 | 0x60..=0x67 => Some(Feedback::pushing(Kind::Kick, level, roll)),
                _ => None,
            },
            FfProtocol::Rally => match cmd {
                // The wheel left free (boot, attract); level 0 in a race.
                0x00 | 0x7e => Some(Feedback::new(Kind::Force, 0.0)),
                0x80..=0x9f | 0xc0..=0xdf => {
                    let n = (cmd & 0x1f) + 1;
                    let kind = if n == 32 { Kind::Kick } else { Kind::Force };
                    let push = if cmd < 0xc0 { 1.0 } else { -1.0 };
                    Some(Feedback::pushing(kind, n as f32 / 32.0, push))
                }
                _ => None,
            },
            FfProtocol::Daytona => match cmd {
                0x10..=0x17 => Some(Feedback::new(Kind::Spring, level)),
                0x20..=0x27 => Some(Feedback::new(Kind::Clutch, level)),
                // Sixteen levels here: 8 and up with speed.
                0x30..=0x3f => Some(Feedback::new(Kind::Center, (cmd & 15) as f32 / 15.0)),
                0x40..=0x47 => Some(Feedback::new(Kind::Uncenter, level)),
                0x50..=0x57 | 0x60..=0x67 => Some(Feedback::pushing(Kind::Kick, level, roll)),
                _ => None,
            },
            // Bit 1 is set with the wheel left of the centre, so it pushes
            // right (taken from "back to the centre").
            FfProtocol::LampByte { .. } => {
                let push = if cmd & 2 != 0 { 1.0 } else { -1.0 };
                Some(Feedback::pushing(Kind::Force, (cmd >> 4) as f32 / 15.0, push))
            }
            FfProtocol::Ram => None,
            // The game grades neither, so the levels are ours. The two sides
            // of a hit are 0x6B and 0x6D, which is which not known.
            FfProtocol::WaveRunner => match !cmd {
                0x68 | 0x6b | 0x6d => Some(Feedback::new(Kind::Kick, 5.0 / 7.0)),
                0x54 => Some(Feedback::new(Kind::Kick, 4.0 / 7.0)),
                _ => None,
            },
        }
    }

    /// The force is in the lamp byte (`Bus::lamp_latch`), to be read once a
    /// frame, rather than in the bytes the command tap collects.
    pub fn in_lamp_byte(self) -> bool {
        matches!(self, FfProtocol::LampByte { .. })
    }

    /// The commands of a frame that ended: the ones the tap collected, or
    /// for a force in the lamp byte that byte, if the cabinet type (read
    /// with `peek`) puts it there.
    pub fn commands(self, tapped: Vec<u8>, lamp_byte: u8, peek: impl Fn(u32) -> Option<u32>) -> Vec<u8> {
        match self {
            FfProtocol::LampByte { kind_at, kinds } => match peek(kind_at) {
                Some(kind) if kind < kinds as u32 => vec![lamp_byte],
                _ => Vec::new(),
            },
            _ => tapped,
        }
    }

    /// The game restates its command every frame, so a command lasts as long
    /// as it is sent (`daytona` sends each once).
    pub fn restated(self) -> bool {
        self != FfProtocol::Daytona
    }

    /// Short name, for logs.
    pub fn name(self) -> &'static str {
        match self {
            FfProtocol::Stcc => "stcc",
            FfProtocol::Indy500 => "indy500",
            FfProtocol::Rally => "rally",
            FfProtocol::Daytona => "daytona",
            FfProtocol::LampByte { .. } => "lamp-byte",
            FfProtocol::WaveRunner => "waverunner",
            FfProtocol::Ram => "ram",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(p: FfProtocol, c: u8) -> (Kind, f32, Option<f32>) {
        let f = p.decode(c).unwrap_or_else(|| panic!("{c:#x}"));
        (f.kind, f.strength, f.push)
    }

    #[test]
    fn stcc_is_a_signed_force() {
        let p = FfProtocol::Stcc;
        assert_eq!(get(p, 0x57), (Kind::Force, 1.0, Some(-1.0)));
        assert_eq!(get(p, 0x67), (Kind::Force, 1.0, Some(1.0)));
        assert_eq!(p.decode(0x57).unwrap().signed(), -1.0);
        for c in [0x00, 0x30, 0x34, 0x38] {
            assert_eq!(p.decode(c).unwrap().signed(), 0.0, "{c:#x}");
        }
        for c in [0x58, 0x6f, 0xa0, 0xb0, 0xff] {
            assert_eq!(p.decode(c), None, "{c:#x}");
        }
    }

    #[test]
    fn indy500_kicks_off_walls() {
        let p = FfProtocol::Indy500;
        assert_eq!(get(p, 0x54), (Kind::Kick, 4.0 / 7.0, Some(-1.0)));
        assert_eq!(get(p, 0x64), (Kind::Kick, 4.0 / 7.0, Some(1.0)));
        assert_eq!(get(p, 0x35).0, Kind::Center);
        for c in [0xa0, 0xa3, 0xb0, 0xb7, 0x40, 0x73, 0x01] {
            assert_eq!(p.decode(c), None, "{c:#x}");
        }
    }

    #[test]
    fn wave_runner_hits_and_landings_only() {
        let p = FfProtocol::WaveRunner;
        for c in [0x92, 0x94, 0x97] {
            assert_eq!(get(p, c), (Kind::Kick, 5.0 / 7.0, None), "{c:#x}");
        }
        assert_eq!(get(p, 0xab), (Kind::Kick, 4.0 / 7.0, None));
        let felt = (0..=0xff).filter(|&c| p.decode(c).is_some()).count();
        assert_eq!(felt, 4, "the handlebar's, the waves', the ground's and the menus' bytes are silent");
    }

    #[test]
    fn rally_sides_levels_and_crashes() {
        let p = FfProtocol::Rally;
        assert_eq!(get(p, 0x8f), (Kind::Force, 0.5, Some(1.0)));
        assert_eq!(get(p, 0xcf), (Kind::Force, 0.5, Some(-1.0)));
        assert_eq!(get(p, 0x9e).0, Kind::Force);
        assert_eq!(get(p, 0x9f), (Kind::Kick, 1.0, Some(1.0)));
        assert_eq!(get(p, 0xdf), (Kind::Kick, 1.0, Some(-1.0)));
        assert_eq!(p.decode(0x00).unwrap().signed(), 0.0);
        assert_eq!(p.decode(0x7e).unwrap().signed(), 0.0);
        for c in [0x07, 0x10, 0x15, 0x42, 0xa0, 0xe0] {
            assert_eq!(p.decode(c), None, "{c:#x}");
        }
    }

    #[test]
    fn daytona_families() {
        let p = FfProtocol::Daytona;
        assert_eq!(get(p, 0x10).0, Kind::Spring);
        assert_eq!(get(p, 0x27), (Kind::Clutch, 1.0, None));
        assert_eq!(get(p, 0x3c).0, Kind::Center);
        // Centring grows with the level through all sixteen.
        assert!((0x30..0x3f).all(|c| get(p, c).1 < get(p, c + 1).1));
        assert_eq!(get(p, 0x42), (Kind::Uncenter, 2.0 / 7.0, None));
        assert_eq!(get(p, 0x57), (Kind::Kick, 1.0, Some(-1.0)));
        assert_eq!(get(p, 0x63), (Kind::Kick, 3.0 / 7.0, Some(1.0)));
        for c in [0x01, 0x03, 0x07, 0x28, 0x58, 0x70, 0x82] {
            assert_eq!(p.decode(c), None, "{c:#x}");
        }
    }

    #[test]
    fn the_lamp_byte_carries_side_and_level() {
        let p = FfProtocol::LampByte { kind_at: 0x50_0000, kinds: 2 };
        assert!(p.in_lamp_byte());
        assert_eq!(get(p, 0xf2), (Kind::Force, 1.0, Some(1.0)));
        assert_eq!(get(p, 0xf0), (Kind::Force, 1.0, Some(-1.0)));
        // The lamps in the other bits change nothing.
        assert_eq!(p.decode(0x3d), p.decode(0x30));
        assert_eq!(p.decode(0x0d).unwrap().signed(), 0.0);
        // Only from the cabinet types that put it there.
        let of = |kind| p.commands(vec![1], 0xf2, |a| (a == 0x50_0000).then_some(kind));
        assert_eq!((of(0), of(1), of(2)), (vec![0xf2], vec![0xf2], vec![]));
        assert_eq!(p.commands(vec![1], 0xf2, |_| None), []);
        assert_eq!(FfProtocol::Stcc.commands(vec![0x57], 0xf2, |_| None), [0x57]);
    }
}
