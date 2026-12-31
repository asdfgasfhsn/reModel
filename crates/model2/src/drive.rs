//! Drive boards: the cabinet boards that move a platform or push back on a
//! wheel, which a game commands through the I/O chip. Which one a game has,
//! if any, is in its manifest (`romset::DriveBoard`); each kind speaks its
//! own protocol and is modelled here as far as the game's code shows what
//! it expects. Nothing physical moves, so the models answer as a healthy
//! board at rest would; the commands are kept for players that might want
//! to turn them into gamepad rumble.
//!
//! The I/O chip side is the same for every kind seen so far: the game
//! writes a command byte to register 4 (`0x1C00008`) and reads a reply
//! byte from register 3 (`0x1C00006`).

use crate::wheel_board::Commands;
use romset::DriveBoard;

/// A drive board's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drive {
    Ski(SkiPlatform),
    Wheel(Wheel),
    Slider(MotionSlider),
    Ride(RideLink),
}

impl Drive {
    pub fn new(kind: DriveBoard) -> Self {
        match kind {
            DriveBoard::SkiPlatform => Drive::Ski(SkiPlatform::default()),
            DriveBoard::Wheel { old_offset } => Drive::Wheel(Wheel { old_offset, ..Wheel::default() }),
            DriveBoard::MotionSlider => Drive::Slider(MotionSlider::default()),
            DriveBoard::RideLink => Drive::Ride(RideLink::default()),
        }
    }

    /// The game wrote a command byte.
    pub fn command(&mut self, v: u8) {
        match self {
            Drive::Ski(b) => b.command(v),
            Drive::Wheel(b) => b.command(v),
            Drive::Slider(b) => b.command(v),
            Drive::Ride(b) => b.command(v),
        }
    }

    /// The reply the game reads.
    pub fn reply(&self) -> u8 {
        match self {
            Drive::Ski(b) => b.reply,
            Drive::Wheel(_) => Wheel::REPLY,
            Drive::Slider(b) => b.reply,
            Drive::Ride(b) => b.reply,
        }
    }

    /// What a steering board was last told, for a player to play.
    pub fn wheel(&self) -> Option<&Commands> {
        match self {
            Drive::Wheel(b) => Some(&b.board),
            _ => None,
        }
    }

    /// The next state loaded is (or is not) from before a steering board
    /// kept its [`Commands`]: they are then taken as the game leaves them in
    /// a race, waiting for the next command.
    pub fn expect_old(&mut self, old: bool) {
        if let Drive::Wheel(b) = self {
            b.loads_old = old;
        }
    }

    /// One line on the board's state, for reports.
    pub fn describe(&self) -> String {
        match self {
            Drive::Ski(b) => format!(
                "ski platform: last command {:#04x}, reply {:#04x}, centre {}",
                b.last,
                b.reply,
                b.centre.map_or("not sent".into(), |c| format!("{c:#04x}"))
            ),
            Drive::Wheel(b) => {
                let (c, shakes) = (&b.board, if b.board.vibrates() { ", vibrating" } else { "" });
                format!(
                    "wheel: last command {:#04x}, recent {:02x?}, {} commands; {:?}, offset {}, centre {:#04x}{shakes}",
                    b.last(),
                    b.recent(),
                    b.count,
                    c.effect(),
                    c.offset(),
                    c.centre()
                )
            }
            Drive::Ride(b) => format!("ride link: last command {:#04x}, reply {:#04x}", b.last, b.reply),
            Drive::Slider(b) => format!(
                "motion slider: last command {:#04x}, reply {:#04x}, setting {}",
                b.last,
                b.reply,
                b.setting.map_or("not sent".into(), |c| format!("{c:#04x}"))
            ),
        }
    }

    /// The last command written: what the board was last told to do.
    #[cfg(test)]
    pub fn last_command(&self) -> u8 {
        match self {
            Drive::Ski(b) => b.last,
            Drive::Wheel(b) => b.last(),
            Drive::Slider(b) => b.last,
            Drive::Ride(b) => b.last,
        }
    }
}

/// Sega Ski Super G's platform drive board. What the game's code shows
/// (docs/games/skisuprg.md):
///
/// - Boot: the game sends `0x00` until the reply is `0xCE`, then a byte
///   from its settings (the swing channel's calibrated centre) until the
///   reply is `0xFF`, then `0x00`; after 479 frames without that it stops
///   with "DRIVE BOARD TROUBLE CODE" and the last reply.
/// - Replies `0xB0`-`0xB7` are faults; `0xB8`/`0xB9` start a two-second
///   warning. After command `0xDC` (input test) each nibble of the reply is
///   a switch, all set reading "on"; after `0xA3`/`0xA4` (drive test) bit 4
///   is a status the test shows and follows.
/// - Commands seen: `0x10`-`0x1F` and `0x40` (during a run, with `0xD1`,
///   in turn each frame; the `0x1x` ones depend on the skis' angles),
///   `0x80` (at rest), `0xA0`-`0xA6` and `0xD0` (drive tests), `0xC2` /
///   `0xC3` (test mode, attract), `0xDC` (input test).
///
/// The model answers `0xCE` while it is told `0x00` and `0xFF`, idle with
/// no fault and every switch on, to everything else: that passes every
/// check the game makes. What the real board replies to the motion
/// commands is unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkiPlatform {
    /// Reply to the last command.
    pub reply: u8,
    /// Last command.
    pub last: u8,
    /// The byte the game sent after the `0x00`/`0xCE` handshake (the
    /// calibrated centre), once it has.
    pub centre: Option<u8>,
}

impl Default for SkiPlatform {
    fn default() -> Self {
        // Before any command: nothing a game treats as a fault.
        SkiPlatform { reply: 0xff, last: 0, centre: None }
    }
}

impl SkiPlatform {
    fn command(&mut self, v: u8) {
        if self.last == 0 && v != 0 && self.reply == 0xce {
            self.centre = Some(v);
        }
        self.last = v;
        self.reply = if v == 0 { 0xce } else { 0xff };
    }
}

/// The steering board of Sega Touring Car Championship and Indianapolis
/// 500. What the games' code and runs show (docs/games/stcc.md):
///
/// - Each frame the I/O routine reads a reply byte from `0x1C00006` and
///   writes the frame's command to `0x1C00008`, as `skisuprg` does, but the
///   game only stores the reply: nothing reads it back, so there is no
///   boot handshake and no fault check, and the game runs the same with
///   no board attached.
/// - Commands seen in runs: `0x00` through boot, `0x98` a while after it,
///   then `0x30` (attract, menus), `0x34` (selection screens), `0x38`
///   (racing, centred) and, while racing, `0x5x`/`0x6x` (by the run with
///   steering and collisions, the force effects). What each does on the
///   board is in [`crate::wheel_board`] (second-hand, unconfirmed).
///
/// The model replies `0xFF` (what the port reads with nothing attached,
/// so runs are as without a board), keeps the last commands for reports,
/// and what the board was told, for a player to turn into force.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wheel {
    /// The last [`Wheel::HISTORY`] commands, oldest first.
    history: Vec<u8>,
    /// Commands received.
    pub count: u64,
    board: Commands,
    /// The game's `DriveBoard::Wheel::old_offset`; and [`Drive::expect_old`].
    old_offset: u8,
    loads_old: bool,
}

impl Wheel {
    pub const REPLY: u8 = 0xff;
    pub const HISTORY: usize = 8;

    fn command(&mut self, v: u8) {
        if self.history.len() == Self::HISTORY {
            self.history.remove(0);
        }
        self.history.push(v);
        self.count += 1;
        self.board.command(v);
    }

    /// The last command, `0x00` before any.
    pub fn last(&self) -> u8 {
        self.history.last().copied().unwrap_or(0)
    }

    /// The last few commands, oldest first.
    pub fn recent(&self) -> &[u8] {
        &self.history
    }
}

/// Manx TT Superbike's deluxe cabinet platform, the "Active Motion
/// Slider". What the game's code shows (docs/games/manxtt.md):
///
/// - Boot ("DANGER! ACTIVE MOTION SLIDER NOW CHECKING SYSTEM"): the I/O
///   routine reads the reply from `0x1C00006` and writes the command to
///   `0x1C00008` each frame. The game sends `0x3D` until the reply is
///   `0xCE`, then a byte from its settings (`0xFF` minus a calibration
///   value) until the reply is `0xCD`, and goes on to the attract. A reply
///   `0xB0`-`0xB7` before it starts is a fault the game names; no `0xCE`
///   within 846 frames, or no `0xCD` within 564, is a fault too.
///
/// The model answers `0xCE` until a command other than `0x3D` (or the
/// `0x00` start-up leaves) follows `0x3D` (the settings byte), and `0xCD`
/// from then on: the healthy board
/// at rest that the check looks for. What the real board replies to the
/// motion commands of a race is unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotionSlider {
    /// Reply to the last command.
    pub reply: u8,
    /// Last command.
    pub last: u8,
    /// The byte the game sent after the `0xCE` reply, once it has.
    pub setting: Option<u8>,
}

impl Default for MotionSlider {
    fn default() -> Self {
        // Before any command: no fault (a reply 0xB0-0xB7 would be one).
        MotionSlider { reply: 0xff, last: 0, setting: None }
    }
}

impl MotionSlider {
    /// The command the game sends until the board answers `0xCE`.
    const CHECK: u8 = 0x3d;

    fn command(&mut self, v: u8) {
        // Start-up clears the command byte before the check begins.
        if self.setting.is_none() && v != Self::CHECK && v != 0 && self.last == Self::CHECK {
            self.setting = Some(v);
        }
        self.last = v;
        self.reply = if self.setting.is_some() { 0xcd } else { 0xce };
    }
}

/// Rail Chase 2's ride drive board, linked to the main board "by network"
/// (docs/games/rchase2.md). What the game's code shows:
///
/// - The I/O routine writes a command byte to `0x1C00008` each frame and
///   reads the reply from `0x1C00006`, of which it keeps only the low
///   nibble, inverted.
/// - Boot ("CHECKING NET_WORK NOW", MAIN BD / DRIVE BD): a wire test of
///   eight commands, three frames apart, repeated twelve times: `0x07`,
///   `0x0B`, `0x0D`, `0x0E`, `0x70`, `0xB0`, `0xD0`, `0xE0` (one nibble
///   with a single clear bit, the other nibble 0). Each must be answered
///   with the matching single bit set in the reply's low nibble (`08`,
///   `04`, `02`, `01`, `08`, `04`, `02`, `01`); one miss in any round and the
///   screen says NET_BAD and the game stays there (as run). It then
///   sends `0x3B`, and from there a command each frame (`0x2F`, `0xAF`,
///   `0xB8`, `0xC0`, `0xC8`, `0xF8` seen in the attract and in play).
/// - The output test shows two reply bits (0 and 3) as ON or OFF.
///
/// The model answers with the nibbles of the command folded together,
/// `(cmd | cmd >> 4) & 0x0F`: that reads back as the wire test expects.
/// What a real board answers to the other commands is unknown; nothing
/// physical moves, so the commands are kept for a player that might want
/// to turn them into rumble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RideLink {
    /// Reply to the last command (a nibble).
    pub reply: u8,
    /// Last command.
    pub last: u8,
}

impl Default for RideLink {
    fn default() -> Self {
        // Before any command: the port reads as with nothing attached.
        RideLink { reply: 0xff, last: 0 }
    }
}

impl RideLink {
    fn command(&mut self, v: u8) {
        self.last = v;
        self.reply = (v | v >> 4) & 0x0f;
    }
}

// The kind comes from the manifest, so a state only holds the board's own.
impl state::State for Drive {
    fn save(&self, w: &mut state::Writer) {
        match self {
            Drive::Ski(b) => b.save(w),
            Drive::Wheel(b) => b.save(w),
            Drive::Slider(b) => b.save(w),
            Drive::Ride(b) => b.save(w),
        }
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        match self {
            Drive::Ski(b) => b.load(r),
            Drive::Wheel(b) => b.load(r),
            Drive::Slider(b) => b.load(r),
            Drive::Ride(b) => b.load(r),
        }
    }
}

state::fields!(SkiPlatform { reply, last, centre });
state::fields!(MotionSlider { reply, last, setting });
state::fields!(RideLink { reply, last });

/// [`Commands`] last (`STATE_FORMAT_WHEEL`): what is before them is an older
/// state's layout.
impl state::State for Wheel {
    fn save(&self, w: &mut state::Writer) {
        self.history.save(w);
        self.count.save(w);
        self.board.save(w);
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.history.load(r)?;
        self.count.load(r)?;
        if self.loads_old {
            self.board = Commands::with_offset(self.old_offset);
            return Ok(());
        }
        self.board.load(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's boot handshake, one command a frame with the reply read
    /// before each command is written, as its vblank handler does.
    #[test]
    fn ski_platform_passes_the_boot_handshake() {
        let mut d = Drive::new(DriveBoard::SkiPlatform);
        let mut cmd = 0u8;
        let mut step = 0;
        for _ in 0..10 {
            let reply = d.reply();
            d.command(cmd);
            match step {
                0 => (cmd, step) = (0, 1),
                1 if reply == 0xce => step = 2,
                2 => {
                    cmd = 0x7c;
                    if reply == 0xff {
                        step = 3;
                    }
                }
                3 => (cmd, step) = (0, 4),
                _ => {}
            }
        }
        assert_eq!(step, 4);
        let Drive::Ski(b) = &d else { panic!() };
        assert_eq!(b.centre, Some(0x7c));
    }

    /// Manx TT's boot check: `0x3D` until `0xCE`, then the settings byte
    /// until `0xCD`, the reply read before each frame's command.
    #[test]
    fn motion_slider_passes_the_boot_check() {
        let mut d = Drive::new(DriveBoard::MotionSlider);
        let mut cmd = 0;
        let mut step = 0;
        for i in 0..12 {
            if i == 2 {
                cmd = 0x3d;
            }
            let reply = d.reply();
            assert!(reply & 0xf0 != 0xb0, "no fault");
            d.command(cmd);
            match step {
                0 if cmd == 0x3d && reply == 0xce => (cmd, step) = (0x80, 1),
                1 if reply == 0xcd => step = 2,
                _ => {}
            }
        }
        assert_eq!(step, 2);
        let Drive::Slider(b) = &d else { panic!() };
        assert_eq!(b.setting, Some(0x80));
        let bytes = state::to_bytes(&d);
        let mut e = Drive::new(DriveBoard::MotionSlider);
        state::State::load(&mut e, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(d, e);
    }

    #[test]
    fn wheel_keeps_recent_commands() {
        let kind = DriveBoard::Wheel { old_offset: 3 };
        let mut d = Drive::new(kind);
        assert_eq!(d.last_command(), 0);
        for v in 0..20u8 {
            d.command(v);
            assert_eq!(d.reply(), 0xff);
        }
        assert_eq!(d.last_command(), 19);
        let Drive::Wheel(b) = &d else { panic!() };
        assert_eq!(b.recent(), &[12, 13, 14, 15, 16, 17, 18, 19]);
        assert_eq!(b.count, 20);
        let bytes = state::to_bytes(&d);
        let mut e = Drive::new(kind);
        state::State::load(&mut e, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(d, e);
    }

    /// The board's settings are in a state; an older state, which ends before
    /// them, gives the game's own offset and no effect, that one time.
    #[test]
    fn a_wheel_s_commands_are_kept_and_old_states_do_without() {
        use state::State as _;
        for old_offset in [1, 3] {
            let kind = DriveBoard::Wheel { old_offset };
            let mut d = Drive::new(kind);
            [0x76, 0x98, 0xc3, 0xa3, 0xb7, 0x64].into_iter().for_each(|b| d.command(b));
            let bytes = state::to_bytes(&d);
            let mut e = Drive::new(kind);
            e.load(&mut state::Reader::new(&bytes)).unwrap();
            assert_eq!((e.wheel(), e.wheel().unwrap().offset()), (d.wheel(), 5));
            let old = &bytes[..bytes.len() - state::to_bytes(d.wheel().unwrap()).len()];
            e.expect_old(true);
            let mut r = state::Reader::new(old);
            e.load(&mut r).unwrap();
            e.expect_old(false);
            assert!(r.done());
            assert_eq!(e.wheel(), Some(&Commands::with_offset(old_offset)));
            e.load(&mut state::Reader::new(&bytes)).unwrap();
            assert_eq!(d, e);
        }
    }

    /// The network check's wire test: each walking command is answered with
    /// the single bit the game compares the inverted nibble against.
    #[test]
    fn ride_link_answers_the_wire_test() {
        let mut d = Drive::new(DriveBoard::RideLink);
        for (cmd, bit) in [
            (0x07, 0x08),
            (0x0b, 0x04),
            (0x0d, 0x02),
            (0x0e, 0x01),
            (0x70, 0x08),
            (0xb0, 0x04),
            (0xd0, 0x02),
            (0xe0, 0x01),
        ] {
            d.command(cmd);
            // The game keeps the reply's low nibble inverted.
            assert_eq!(!d.reply() & 0x0f, bit, "command {cmd:#04x}");
        }
        let bytes = state::to_bytes(&d);
        let mut e = Drive::new(DriveBoard::RideLink);
        state::State::load(&mut e, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(d, e);
    }

    #[test]
    fn state_round_trips() {
        let mut d = Drive::new(DriveBoard::SkiPlatform);
        d.command(0);
        d.command(0x55);
        let bytes = state::to_bytes(&d);
        let mut e = Drive::new(DriveBoard::SkiPlatform);
        state::State::load(&mut e, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(d, e);
    }
}
