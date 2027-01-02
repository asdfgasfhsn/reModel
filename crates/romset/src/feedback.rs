//! What a game's drive-board commands ask of a force feedback device, as a
//! generic value per command (`Feedback`: which kind of command, how
//! strong, which way it pushes), and the per-game decoding of the command
//! bytes (`FfProtocol`). Nothing here touches emulation, and nothing here
//! knows about pads: which commands a pad's motors play is the player's
//! rule (`crates/play/src/ff.rs`), and a wheel would use the same decoding.
//!
//! The readings come from the games' own code and test menus and from
//! scripted runs (docs/force-feedback.md, sections 7 and 8). What a real board
//! does with a byte is unconfirmed. A byte not listed decodes to `None`: no
//! rumble for the Model 2 protocols, no change for the Model 3 drive boards'
//! (`FfProtocol::read`).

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
    /// A vibration held until the game ends it (the Model 3 drive boards'
    /// `0x3N`, [`FfProtocol::Nibble`]): a level, not an event.
    Vibrate,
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

/// What one byte says (`FfProtocol::read`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decoded {
    /// A request: the force from now on (a level) or for a moment (a
    /// pulse).
    Is(Feedback),
    /// Not decoded: whatever was asked stops (the Model 2 protocols, which
    /// restate the force every frame, so a byte not known ends it).
    Unknown,
    /// No change: the byte is not about this force (another class of
    /// command, a setting), and what was asked goes on. For protocols that
    /// send a byte only when it changes, or that interleave classes of
    /// command: the Model 3 drive boards' ([`FfProtocol::Nibble`]). No
    /// Model 2 protocol answers it.
    Keep,
    /// Everything off: the level and any pulse still running end now (a
    /// new game state, a test row: [`FfProtocol::Nibble`]'s `0x8N` and
    /// `0xCN`). No Model 2 protocol answers it.
    Stop,
}

/// The command protocol a game speaks to its drive board's force output.
///
/// The Model 2 games' are set per game (`Game::force_feedback`), the Model
/// 3 sets' by name (`games::m3_force_feedback`). To add one: a variant
/// here with its decoding in [`FfProtocol::decode`] and [`FfProtocol::name`],
/// what each byte was seen to do in its doc comment and the guesses marked
/// GUESS, a test as those below, and the set (or game) pointed at it.
/// A protocol that sends a byte only when the force changes, or mixes in
/// bytes of other classes (`Nibble`), answers [`Decoded::Keep`] for the
/// bytes that leave the force as it was (and [`Decoded::Stop`] for those
/// that end everything): give it an arm in [`FfProtocol::read`] (its
/// `decode` then gives the requests). The Model 2 protocols go through
/// `decode` alone, where a byte not known stops the force; `Rally2` does
/// too, but for a few bytes that are not forces (its `read` arm). A
/// decode is one byte at a time, with no memory of the bytes before: a
/// protocol whose bytes come in pairs (a command and its value) or that
/// needs to know which port a byte came on would keep that state in the
/// player's `ff::Driver`.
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
    /// Sega Rally 2 and Emergency Call Ambulance (Model 3,
    /// docs/force-feedback.md section 11.1): one byte a frame, the force
    /// on the wheel as a sign and a level of 6 bits: `0x01`-`0x3F` pushes
    /// left by N/63, `0x41`-`0x7F` right by (N & 0x3F)/63 (the sign and
    /// the scale from the game's code; which way is which from its test
    /// menu's RIGHT, `0x4N`). `0x00` and `0x40` are no force; so are the
    /// state bytes `0xC1` (attract), `0xC4`, `0xC7` (a coin, before the
    /// race) and `0xC8`, `0xC9` (`eca`, after its race). No change
    /// ([`Decoded::Keep`]): the test menu's `0xD1`, `0xD2` and echo check
    /// `0xF0`-`0xFF`, and `ecap`'s `0x90`, which it sends in place of a
    /// byte that would repeat the last (never the same force on both
    /// sides of a run of them). The games send it on every frame of a race,
    /// with the road's texture in it (`srally2`'s is random), so a pad
    /// plays nothing of it: the hits and the grass are in the games' RAM
    /// (`games/bumps.rs`, `games/ground.rs`).
    Rally2,
    /// Scud Race, Daytona USA 2 and Le Mans 24 (Model 3,
    /// docs/force-feedback.md section 11.2): a high nibble that says what
    /// and a low one how much, a byte sent only when it changes, other
    /// classes between. `0x31`-`0x3F`: a vibration held at N/15 until
    /// `0x30`; `0x5N`/`0x6N` (N > 0): a kick to one side, a pulse of
    /// N/`side_full`; `0x47`/`0x4F`: a kick at a slide, a pulse at full
    /// strength; `0x8N` (the test menu's motor rows) and `0xCN` (a new
    /// game state) stop everything, `0x30` the vibration only (a kick
    /// runs on: `lemans24` restates `0x30` every few frames). Every other
    /// byte (`0x0N`, `0x1N`, `0x2N`, `0x50`/`0x60`, `0x7N`, `0x9N`-`0xBN`,
    /// the queries `0xDN` ...) leaves the force as it is
    /// ([`Decoded::Keep`]). The kicks' side, where `sided`: `0x5N`
    /// pushes the wheel right, `0x6N` left (from the drive board's own
    /// program: docs/force-feedback.md, "Which side 5 and 6 push").
    /// `0x47`/`0x4F` have no side: `scud`'s and `daytona2`'s boards swing
    /// the wheel one way and back the other (bit 3 only says which way
    /// first). GUESSES: a
    /// kick is a pulse (100 ms) rather than a level, so it cannot stick
    /// when the game goes quiet; the scales.
    Nibble {
        /// The kick level that is full strength: 7 (`scud`, `lemans24`,
        /// whose kicks were seen at 1-7), 14 (`daytona2`, whose kicks
        /// are even levels 0-14).
        side_full: u8,
        /// Whether the kicks' side is known (`scud`, `daytona2`: their
        /// drive boards' programs push `0x5N` the way of the test menu's
        /// ROLL RIGHT). `false` plays them on both motors (`lemans24`,
        /// whose board's program is another and labels no side).
        sided: bool,
        /// The lowest kick level that is a blow: 1, but 4 for `lemans24`,
        /// whose 1 and 3 are the pull of a corner, sent again and again
        /// for as long as it lasts (docs/games/lemans24.md).
        from: u8,
    },
    /// Dirt Devils (Model 3): `Nibble`'s bytes, one in three frames, but of
    /// its vibration (`0x3N`) a pad plays nothing: the game sends it for as
    /// long as the wheels turn on its courses, which are dirt and rock. The
    /// kicks (`0x5N`, `0x6N`) are another car's blows, harder with N.
    Kicks,
    /// OverRev and Super GT 24h: no command register; the force is in the
    /// byte with the lamps (register 5), in bits 4-7 (level) and 1 (side).
    /// The cabinet types below `kinds` do; the others put it elsewhere or
    /// lay it out another way. The type is the byte at `kind_at` in work RAM.
    LampByte { kind_at: u32, kinds: u8 },
    /// A mounted gun's reaction (`oceanhun`, Model 3: docs/games/oceanhun.md,
    /// "Rumble"): no command; the lamps byte, read once a frame, has the
    /// mount's motor on while `bit` is set, a few frames at each shot, and
    /// nothing while the operator's CONTROLLER REACTION is OFF. Each frame
    /// with it set is a kick (GUESS: the strength); the pad has player 1's.
    LampPulse { bit: u8 },
    /// Wave Runner: commands for the valves of a ride-on cabinet, every bit
    /// inverted, one at a time from a queue and restated every frame on
    /// register 4. Most follow the handlebar and the waves; the blows are
    /// `0x6B`, `0x6D` and `0x68` (hits) and `0x54` (landing on the water).
    WaveRunner,
    /// Sega Bass Fishing (`bass`, Model 3; docs/force-feedback.md, "The
    /// fishing rod"): the rod's motor and its clutch on port `0x10`, written
    /// every frame, the motor's bytes (bits 6 and 7) before the clutch's
    /// (bits 6 and 7 clear). The clutch byte's low six bits are 63 less how
    /// hard the clutch holds (the OUTPUT TEST's CLUTCH row, from the game's
    /// code): `0x3F` lets the line run free, as in attract and between
    /// fights; a hooked bass sets it from `0x37` (8) to `0x00` (63), changed
    /// every few frames as the fish pulls. Read as a vibration of that
    /// level: the last clutch byte of a frame is the frame's (GUESS that a
    /// pad's motor stands for the pull on the line). The motor's bytes and
    /// every other leave it as it is.
    RodClutch,
    /// Get Bass and Sega Bass Fishing Deluxe (`getbass`, `bassdx`, Model 3;
    /// docs/force-feedback.md, "The fishing rod"): commands to the rod's own
    /// I/O board on port `0x10`, a byte sent only when it changes. Their
    /// names are the game's own (a table of them in its program): `0x5N`
    /// PULL_POWER, how hard the rod's motor pulls the line, 0 to 15 (a
    /// hooked bass's fight is `0x56` to `0x5B`), read as a vibration held
    /// at N/15; `0x30`-`0x3D` VIBE_LINE 0 to 13, which a fight sends every
    /// few frames, each followed by `0x3F` (the vibration's stop) a frame
    /// later, read as a pulse of (N + 1)/14, and `0x3E` (VIBE_RANDOM) as one
    /// of half; `0x70` (PULL_MECHA_HOME, the rod back to its rest) and a
    /// new game state, `0xCN` (`0xC2` as a fight ends), stop everything.
    /// The rest (PULL_LINE, SWING_MOVEPOS, the REEL_BRAKE levels, the
    /// board's checks `0xD0`, `0xF0` ...) leave it as it is. GUESSES: that
    /// a pad's motor stands for the line's pull, and the scales.
    RodBoard,
    /// Star Wars Trilogy's feedback lever (Model 3, `swtrilgy`): one byte
    /// a frame to the lever's board, read from that board's own program
    /// (`epr-21119.ic8`, docs/force-feedback.md, "The lever's board's
    /// program"). `0x6N` and `0x7N` set a shake on the lever's X and Y
    /// that lasts until `0x60`/`0x70` or a new state (`0xC_`); the game
    /// sends `0x75` `0x65` as the player's ship is hit and `0x70` `0x60`
    /// a second later. They are played as one held vibration (the hit
    /// always sends both). Only while the board's servo is on (`0xC1`,
    /// `0xC8`; `0xC0` and `0xC9` turn it off): the attract mode's `0x61`
    /// `0x71` come while it is off, and the board does nothing with them
    /// ([`FfProtocol::gates_on`]). Every other byte holds the lever or
    /// moves it (stiffness, a creep, a place, a raw push, a query) and is
    /// no change. GUESS: N's level, the board's strength parameter's step
    /// of five ([`lever_level`]).
    Lever,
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
            // GUESS: a shot's kick at 4/7, as Indy 500's wall.
            FfProtocol::LampPulse { bit } => (cmd & bit != 0).then(|| Feedback::new(Kind::Kick, 4.0 / 7.0)),
            FfProtocol::Rally2 => match cmd {
                0x00 | 0x40 | 0xc1 | 0xc4 | 0xc7 | 0xc8 | 0xc9 => Some(Feedback::new(Kind::Force, 0.0)),
                0x01..=0x3f => Some(Feedback::pushing(Kind::Force, cmd as f32 / 63.0, -1.0)),
                0x41..=0x7f => Some(Feedback::pushing(Kind::Force, (cmd & 0x3f) as f32 / 63.0, 1.0)),
                _ => None,
            },
            FfProtocol::Nibble { side_full, sided, from } => {
                let (class, n) = (cmd >> 4, cmd & 0x0f);
                let kick = |strength: f32, push: Option<f32>| Feedback {
                    kind: Kind::Kick,
                    strength: strength.clamp(0.0, 1.0),
                    push,
                };
                // The drive boards' programs (`scud`'s, `daytona2`'s) drive
                // the motor for `0x5N` the way of the test's ROLL RIGHT.
                let side = sided.then_some(if class == 5 { 1.0 } else { -1.0 });
                match cmd {
                    0x30 => Some(Feedback::new(Kind::Vibrate, 0.0)),
                    0x31..=0x3f => Some(Feedback::new(Kind::Vibrate, n as f32 / 15.0)),
                    0x47 | 0x4f => Some(kick(1.0, None)),
                    _ if matches!(class, 5 | 6) && n >= from => Some(kick(n as f32 / side_full.max(1) as f32, side)),
                    _ if matches!(class, 0x8 | 0xc) => Some(Feedback::new(Kind::Vibrate, 0.0)),
                    _ => None,
                }
            }
            FfProtocol::Kicks => match cmd >> 4 {
                3 => None,
                _ => FfProtocol::Nibble { side_full: 7, sided: false, from: 1 }.decode(cmd),
            },
            FfProtocol::RodClutch => match cmd {
                0x00..=0x3f => Some(Feedback::new(Kind::Vibrate, (0x3f - cmd) as f32 / 63.0)),
                _ => None,
            },
            FfProtocol::RodBoard => match cmd {
                0x30..=0x3d => Some(Feedback::new(Kind::Kick, (cmd - 0x2f) as f32 / 14.0)),
                0x3e => Some(Feedback::new(Kind::Kick, 0.5)),
                0x50..=0x5f => Some(Feedback::new(Kind::Vibrate, (cmd & 15) as f32 / 15.0)),
                0x70 | 0xc0..=0xcf => Some(Feedback::new(Kind::Vibrate, 0.0)),
                _ => None,
            },
            FfProtocol::Lever => match cmd {
                0x60 | 0x70 => Some(Feedback::new(Kind::Vibrate, 0.0)),
                0x61..=0x6f | 0x71..=0x7f => Some(Feedback::new(Kind::Vibrate, lever_level(cmd & 0x0f))),
                0xc0 | 0xc1 | 0xc8 | 0xc9 => Some(Feedback::new(Kind::Vibrate, 0.0)),
                _ => None,
            },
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

    /// What command `cmd` says, as the player takes it: a request, not
    /// decoded (the force stops), or no change. The Model 2 protocols are
    /// [`FfProtocol::decode`]'s: a request or not decoded, never "no
    /// change". A protocol that has "no change" answers it here, before
    /// falling back to `decode`.
    pub fn read(self, cmd: u8) -> Decoded {
        match (self, self.decode(cmd)) {
            // `Nibble`: a new game state or a test row stops everything
            // (`0x30` only the vibration: `lemans24` restates it round its
            // ring every few frames, so it must not cut a kick short), and
            // every byte it does not decode is another class's: the force
            // goes on.
            (FfProtocol::Nibble { .. } | FfProtocol::Kicks, Some(_)) if matches!(cmd >> 4, 0x8 | 0xc) => Decoded::Stop,
            (FfProtocol::Nibble { .. } | FfProtocol::Kicks, None) => Decoded::Keep,
            // `RodClutch`: the motor's bytes are not the clutch's.
            (FfProtocol::RodClutch, None) => Decoded::Keep,
            // `RodBoard`: the rod sent home or a new game state ends
            // everything; the commands it does not decode are about
            // something else.
            (FfProtocol::RodBoard, Some(_)) if cmd == 0x70 || cmd >> 4 == 0xc => Decoded::Stop,
            (FfProtocol::RodBoard, None) => Decoded::Keep,
            // `Lever`: a new state zeroes the shake's strength in the board.
            (FfProtocol::Lever, Some(_)) if cmd >> 4 == 0xc => Decoded::Stop,
            (FfProtocol::Lever, None) => Decoded::Keep,
            // `Rally2`: the test menu's `0xD1`, `0xD2`, the echo check's
            // `0xF0`-`0xFF` and `ecap`'s "the same again" `0x90` are not
            // forces: the level stays as it was.
            (FfProtocol::Rally2, None) if matches!(cmd, 0x90 | 0xd1 | 0xd2 | 0xf0..=0xff) => Decoded::Keep,
            (_, d) => d.map_or(Decoded::Unknown, Decoded::Is),
        }
    }

    /// The force is in the lamp byte (`Bus::lamp_latch`), to be read once a
    /// frame, rather than in the bytes the command tap collects.
    pub fn in_lamp_byte(self) -> bool {
        matches!(self, FfProtocol::LampByte { .. } | FfProtocol::LampPulse { .. })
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
            FfProtocol::LampPulse { .. } => vec![lamp_byte],
            _ => tapped,
        }
    }

    /// `Some(on)` for a byte that turns the board's servo on or off, where
    /// the protocol's shakes run only while it is on (`Lever`: `0xC1` and
    /// `0xC8` on, `0xC0` and `0xC9` off; the board's state table). `None`:
    /// no such state, or not such a byte.
    pub fn gates_on(self, cmd: u8) -> Option<bool> {
        match (self, cmd) {
            (FfProtocol::Lever, 0xc1 | 0xc8) => Some(true),
            (FfProtocol::Lever, 0xc0 | 0xc9) => Some(false),
            _ => None,
        }
    }

    /// The game restates its command every frame, so a command lasts as long
    /// as it is sent (`daytona` sends each once).
    /// (Model 3's `Nibble` and `RodBoard` send a byte only when it changes,
    /// as `daytona`.)
    pub fn restated(self) -> bool {
        !matches!(
            self,
            FfProtocol::Daytona
                | FfProtocol::Nibble { .. }
                | FfProtocol::Kicks
                | FfProtocol::RodBoard
                | FfProtocol::Lever
        )
    }

    /// Short name, for logs.
    pub fn name(self) -> &'static str {
        match self {
            FfProtocol::Stcc => "stcc",
            FfProtocol::Indy500 => "indy500",
            FfProtocol::Rally => "rally",
            FfProtocol::Daytona => "daytona",
            FfProtocol::Rally2 => "rally2",
            FfProtocol::Nibble { .. } => "nibble",
            FfProtocol::Kicks => "kicks",
            FfProtocol::LampByte { .. } => "lamp-byte",
            FfProtocol::LampPulse { .. } => "lamp-pulse",
            FfProtocol::WaveRunner => "waverunner",
            FfProtocol::RodClutch => "rod-clutch",
            FfProtocol::RodBoard => "rod-board",
            FfProtocol::Lever => "lever",
            FfProtocol::Ram => "ram",
        }
    }
}

/// `Lever`'s shake level for N of 1 to 15: the lever board's program
/// takes N in three groups (1-5, 6-10, 11-15) with a strength in five
/// steps within each, N 1 the lowest (one fifth) and 5, 10 and 15 the
/// highest; the group is another parameter, taken for how fast it shakes,
/// and left out (GUESS: the steps as a pad's level).
fn lever_level(n: u8) -> f32 {
    match n {
        0 => 0.0,
        n => ((n - 1) % 5 + 1) as f32 / 5.0,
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

    /// `oceanhun`'s mount: its pulsing bit is a kick, the held bit and the
    /// other mount's nothing.
    #[test]
    fn a_lamp_pulse_kicks_on_its_bit_alone() {
        let p = FfProtocol::LampPulse { bit: 0x40 };
        for c in [0x40, 0x50, 0x70, 0xf0] {
            assert_eq!(get(p, c), (Kind::Kick, 4.0 / 7.0, None), "{c:#x}");
        }
        for c in [0x00, 0x10, 0x30, 0x0c, 0xa0] {
            assert_eq!(p.decode(c), None, "{c:#x}");
        }
        assert!(p.in_lamp_byte() && p.commands(vec![0x10], 0x50, |_| None) == [0x50]);
    }

    #[test]
    fn the_lever_shakes_from_a_hit_until_its_stop() {
        let p = FfProtocol::Lever;
        assert_eq!(get(p, 0x75), (Kind::Vibrate, 1.0, None));
        assert_eq!(get(p, 0x65), (Kind::Vibrate, 1.0, None));
        assert_eq!(get(p, 0x61).1, 0.2);
        assert_eq!(get(p, 0x6b).1, 0.2);
        assert_eq!(get(p, 0x60).1, 0.0);
        assert_eq!(p.read(0xc8), Decoded::Stop);
        // The polls (stiffness), the creeps, places, raw pushes and queries.
        for c in [0x03, 0x13, 0x28, 0x37, 0x40, 0x57, 0x88, 0x98, 0xd1, 0xf0] {
            assert_eq!(p.read(c), Decoded::Keep, "{c:#x}");
        }
        assert_eq!((p.gates_on(0xc8), p.gates_on(0xc0), p.gates_on(0x75)), (Some(true), Some(false), None));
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

    /// The Model 2 protocols never answer "no change": a byte not decoded
    /// stops the force, as it always did.
    #[test]
    fn model_2_protocols_read_as_they_decode() {
        for p in [FfProtocol::Stcc, FfProtocol::Indy500, FfProtocol::Rally, FfProtocol::Daytona] {
            for c in 0..=255u8 {
                let want = p.decode(c).map_or(Decoded::Unknown, Decoded::Is);
                assert_eq!(p.read(c), want, "{} {c:#x}", p.name());
            }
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
    fn rally2_signed_levels() {
        let r = FfProtocol::Rally2;
        for c in [0x00, 0x40, 0xc1, 0xc4, 0xc7, 0xc8, 0xc9] {
            assert_eq!(r.read(c), Decoded::Is(Feedback::new(Kind::Force, 0.0)), "{c:#x}");
        }
        assert_eq!(get(r, 0x3f), (Kind::Force, 1.0, Some(-1.0)));
        assert_eq!(get(r, 0x7f), (Kind::Force, 1.0, Some(1.0)));
        let f = r.decode(0x54).unwrap();
        assert_eq!(f.push, Some(1.0));
        assert!((f.strength - 20.0 / 63.0).abs() < 1e-6);
        assert!((r.decode(0x14).unwrap().strength - 20.0 / 63.0).abs() < 1e-6);
        assert_eq!(r.decode(0x14).unwrap().push, Some(-1.0));
        // The test menu's bytes, the echo check and `ecap`'s "the same
        // again" leave the level as it was; other bytes are not decoded.
        for c in [0x90, 0xd1, 0xd2, 0xf0, 0xf7, 0xff] {
            assert_eq!(r.decode(c), None, "{c:#x}");
            assert_eq!(r.read(c), Decoded::Keep, "{c:#x}");
        }
        for c in [0x80, 0x8f, 0x91, 0xc0, 0xd0, 0xd3, 0xef] {
            assert_eq!(r.read(c), Decoded::Unknown, "{c:#x}");
        }
    }

    /// `bass`'s clutch: a held level, 63 less the low bits; the motor's
    /// bytes change nothing.
    #[test]
    fn rod_clutch_levels() {
        let p = FfProtocol::RodClutch;
        assert_eq!(p.read(0x3f), Decoded::Is(Feedback::new(Kind::Vibrate, 0.0)));
        assert_eq!(p.read(0x00), Decoded::Is(Feedback::new(Kind::Vibrate, 1.0)));
        let Decoded::Is(f) = p.read(0x17) else { panic!() };
        assert!(f.kind == Kind::Vibrate && (f.strength - 40.0 / 63.0).abs() < 1e-6);
        for c in [0x40, 0x80, 0xc0, 0x7f, 0xbf, 0xff] {
            assert_eq!(p.read(c), Decoded::Keep, "{c:#x}");
        }
        assert_eq!(p.name(), "rod-clutch");
    }

    /// `getbass`'s rod board: the pull a held level, the line's vibration
    /// pulses, home and a new state stop, the rest no change.
    #[test]
    fn rod_board_commands() {
        let p = FfProtocol::RodBoard;
        let Decoded::Is(f) = p.read(0x5b) else { panic!() };
        assert!(f.kind == Kind::Vibrate && (f.strength - 11.0 / 15.0).abs() < 1e-6);
        assert_eq!(p.read(0x50), Decoded::Is(Feedback::new(Kind::Vibrate, 0.0)));
        let Decoded::Is(f) = p.read(0x30) else { panic!() };
        assert!(f.kind == Kind::Kick && (f.strength - 1.0 / 14.0).abs() < 1e-6);
        assert_eq!(p.read(0x3d), Decoded::Is(Feedback::new(Kind::Kick, 1.0)));
        assert_eq!(p.read(0x3e), Decoded::Is(Feedback::new(Kind::Kick, 0.5)));
        for c in [0x70, 0xc0, 0xc1, 0xc2, 0xcf] {
            assert_eq!(p.read(c), Decoded::Stop, "{c:#x}");
        }
        for c in [0x10, 0x17, 0x1e, 0x1f, 0x3f, 0x40, 0x49, 0x4f, 0x67, 0x6f, 0x71, 0x8a, 0xa0, 0xd0, 0xf0, 0xff] {
            assert_eq!(p.read(c), Decoded::Keep, "{c:#x}");
        }
        assert!(!p.restated());
        assert_eq!(p.name(), "rod-board");
    }

    #[test]
    fn nibble_classes() {
        let n = FfProtocol::Nibble { side_full: 7, sided: false, from: 1 };
        let d = FfProtocol::Nibble { side_full: 14, sided: true, from: 1 };
        // A held vibration, N/15, no side.
        assert_eq!(n.read(0x3f), Decoded::Is(Feedback::new(Kind::Vibrate, 1.0)));
        let Decoded::Is(f) = n.read(0x35) else { panic!() };
        assert!(f.kind == Kind::Vibrate && (f.strength - 5.0 / 15.0).abs() < 1e-6);
        // Kicks: events, N/7 or N/14, clamped; with no side unless the
        // set's are known, then `0x5N` right and `0x6N` left.
        let Decoded::Is(f) = n.read(0x63) else { panic!() };
        assert!(f.kind == Kind::Kick && f.push.is_none() && (f.strength - 3.0 / 7.0).abs() < 1e-6);
        assert_eq!(n.decode(0x53).unwrap().push, None);
        let Decoded::Is(f) = d.read(0x5a) else { panic!() };
        assert!(f.kind == Kind::Kick && f.push == Some(1.0) && (f.strength - 10.0 / 14.0).abs() < 1e-6);
        assert_eq!(d.decode(0x6a).unwrap().push, Some(-1.0));
        assert_eq!(d.decode(0x5e).unwrap().strength, 1.0);
        assert_eq!(n.decode(0x5e).unwrap().strength, 1.0);
        // `lemans24`'s corners are no blows.
        let l = FfProtocol::Nibble { side_full: 7, sided: false, from: 4 };
        assert_eq!([0x51, 0x63, 0x53].map(|c| l.read(c)), [Decoded::Keep; 3]);
        assert_eq!(get(l, 0x64).0, Kind::Kick);
        // The slide's swing goes both ways, sided set or not.
        for c in [0x47, 0x4f] {
            assert_eq!(n.read(c), Decoded::Is(Feedback { kind: Kind::Kick, strength: 1.0, push: None }));
            assert_eq!(d.read(c), Decoded::Is(Feedback { kind: Kind::Kick, strength: 1.0, push: None }));
        }
        // Everything off; `0x30` the vibration only.
        for c in [0x80, 0x81, 0x87, 0xc1, 0xc7, 0xc9, 0xcb] {
            assert_eq!(n.read(c), Decoded::Stop, "{c:#x}");
        }
        assert_eq!(n.read(0x30), Decoded::Is(Feedback::new(Kind::Vibrate, 0.0)));
        // The other classes leave the force as it is.
        for c in [0x00, 0x05, 0x0c, 0x10, 0x17, 0x20, 0x2b, 0x2f, 0x41, 0x50, 0x60, 0x73, 0x90, 0x9c, 0xaf, 0xd5, 0xe1]
        {
            assert_eq!(n.read(c), Decoded::Keep, "{c:#x}");
            assert_eq!(d.read(c), Decoded::Keep, "{c:#x}");
        }
    }

    #[test]
    fn dirt_devils_kicks_alone() {
        let p = FfProtocol::Kicks;
        for c in [0x10, 0x27, 0x2f, 0x30, 0x38, 0x3d, 0x50, 0x9f] {
            assert_eq!(p.read(c), Decoded::Keep, "{c:#x}");
        }
        assert_eq!(p.read(0xc7), Decoded::Stop);
        assert_eq!(get(p, 0x67), (Kind::Kick, 1.0, None));
        assert!((p.decode(0x53).unwrap().strength - 3.0 / 7.0).abs() < 1e-6);
        assert!(!p.restated());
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
