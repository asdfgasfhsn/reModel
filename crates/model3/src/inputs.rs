//! The cabinet's switches, dials and lamps, on the byte ports after the
//! control latch at `0xF004_0000` (docs/hw/model3.md, "Inputs"). What
//! each bit is comes from the games' own input tests, which name them.
//!
//! A switch reads 0 while it is held: the games invert every byte they
//! read. Here a set bit is a held switch, and the ports give the inverse.

/// The ports, as offsets from the control latch.
pub const SWITCHES: u32 = 0x04;
pub const FIRST: u32 = 0x08;
pub const SECOND: u32 = 0x0c;
pub const SENT: u32 = 0x10;
pub const LAMPS: u32 = 0x14;
pub const DIPS: u32 = 0x18;
pub const DIALS: u32 = 0x3c;
/// Written `0x4E` once at start-up by every game; `skichamp` writes
/// `0x5E` here, reads `SECOND`, and writes `0x4E` again, every frame:
/// with `0x5E` `SECOND` is the drive board's answer.
pub const SELECT: u32 = 0x20;
pub const SELECT_DRIVE: u8 = 0x5e;
/// A stand-in for `skichamp`'s drive board, which the model does not
/// have: its start-up (`0x0005_2694` on) sends 0 and waits for `0xCE`,
/// then sends a setting and waits for `0xFF`, and after eight seconds
/// shows `DRIVE BOARD TROUBLE CODE: FF` and waits for the test button.
/// The stand-in answers `0xCE` to 0 and `0xFF` to anything else. What
/// the board answers to the game's later bytes is not known.
pub const DRIVE_READY: u8 = 0xce;

/// The control latch's bit that picks which eight switches `SWITCHES`
/// shows: the cabinet's with it clear, the board's with it set.
pub const BANK: u8 = 0x01;
/// The board's eight have the settings EEPROM's data out among them.
pub const EEPROM_OUT: u8 = 0x20;

/// The cabinet's switches both games' tests name alike.
pub const COIN_1: u8 = 0x01;
pub const COIN_2: u8 = 0x02;
pub const TEST: u8 = 0x04;
pub const SERVICE: u8 = 0x08;
pub const START_1: u8 = 0x10;
pub const START_2: u8 = 0x20;
/// The board's own service and test buttons.
pub const BOARD_SERVICE: u8 = 0x40;
pub const BOARD_TEST: u8 = 0x80;

/// What the stand-in for a drive board answers when it is not echoing.
pub const LOOPBACK_READY: u8 = 0xcc;

/// How many dials there are: a read gives the next one's value.
pub const DIAL_COUNT: usize = 8;

#[derive(Clone, Default)]
pub struct Inputs {
    /// What is held of the cabinet's eight switches (coins, test,
    /// service, starts) and of the board's.
    pub cabinet: u8,
    pub board: u8,
    /// The two further bytes of switches: the first player's and the
    /// second's in `vf3`; in `scud` the first has the view buttons and
    /// the gear lever, and the second is another board's answer, which
    /// the game does not invert.
    pub first: u8,
    pub second: u8,
    /// The eight switches on the board, a bit each.
    pub dips: u8,
    /// The dials' values (`scud`: steering, accelerator, brake).
    pub dials: [u8; DIAL_COUNT],
    /// The byte last written to `SELECT`.
    pub select: u8,
    /// The dial the next read gives.
    next_dial: usize,
    /// The bytes last written to `SENT` and to `LAMPS`, and how many
    /// were written to each.
    pub sent: u8,
    pub sent_count: u64,
    pub lamps: u8,
    pub lamps_count: u64,
    /// The second byte is a drive board's answer, stood in for: the board
    /// itself is not modelled. `eca` checks its board twice at start
    /// (`0x0002_4440`, `0x0002_456C`): it wants `0xCC` for a board that
    /// is ready, then sends `0xF0` to `0xFF` a frame apart and wants each
    /// frame the byte it sent the frame before. So the stand-in gives
    /// back a byte of that run it was sent, and `0xCC` otherwise.
    pub loopback: bool,
    /// The board of a lever that pushes back, which answers on `SECOND`
    /// what it is sent on `SENT`, in place of switches.
    pub lever: Option<Lever>,
    /// The set's I/O board answers what is sent on the switch ports
    /// (`rom::IO_LOOP_SETS`, `looped`).
    pub io_loop: bool,
}

/// What `getbass`'s start-up check (`0x0001_06C4` on) wants back on the
/// first player's port for a byte it sends, if it is one the check
/// sends: it sends `0xF0` to `0xFE` and `0x0F` to `0xEF` (a nibble of
/// ones and a nibble that counts), and wants one switch lit, bit `n` of
/// the count for 0 to 7 and back down from 8, the other way round for
/// the high nibble; for `0xFF`, none. The cabinet's port's top four bits
/// are the same as the first's. Read from the check's table (at `0x0009_2008`); what
/// the board is and what it does once the check is over is not known.
pub fn looped(sent: u8) -> Option<u8> {
    let (high, low) = (sent >> 4, sent & 0x0f);
    let bit = match (high, low) {
        (0x0f, 0x0f) => return Some(0),
        (0x0f, n) => {
            if n < 8 {
                n
            } else {
                14 - n
            }
        }
        (n, 0x0f) => {
            if n < 8 {
                7 - n
            } else {
                n - 7
            }
        }
        _ => return None,
    };
    Some(1 << bit)
}

/// What `getbass` and `bassdx` send their I/O board after its check
/// (`MACHINE INITIALIZE` on the screen; the code at `0x0001_09E8`), and
/// the bit of the cabinet's port they then wait to read low, as a held
/// switch reads, before `[ COMPLETE ]` (`0x0001_0A58`: after `0x12B`
/// frames). It is the start button's bit: with start held they go on.
/// The stand-in says the machine is ready at once while `0xC0` is the
/// last byte sent; the next the game sends (`0xD0`, `0xF0`, `0xC1`, ...)
/// end it. What the board does in that time (the rod's motor, at a
/// guess) is not known.
pub const MACHINE_INITIALIZE: u8 = 0xc0;

/// The first player's switches that read high when pressed on `getbass`'s
/// and `bassdx`'s I/O board, where the rest read low (`rom::IO_LOOP_SETS`):
/// CAST (bit 4) and SELECT (bit 5), by their INPUT TEST, which shows both
/// ON with the bits high and OFF with them low, and by the game, which
/// takes them as held while high (from `0x0004_A860`, which reads the port
/// without inverting it). Read low at rest, the game sees CAST held all the
/// time and never takes a press (its lure choice waits to the end of the
/// clock). `bass`, with no such board, has CAST and SELECT on bits 0 and 1,
/// low when pressed.
pub const ROD_HIGH: u8 = 0x30;
pub const MACHINE_READY: u8 = START_1;

/// The answers of `swtrilgy`'s feedback lever's board, as far as its
/// game waits for them at start-up (docs/games/swtrilgy.md): without
/// them it stops on `FAILED FEEDBACK LEVER INITIALIZE.` From the game's
/// code alone: `0xCD` has it send `0xFF`, and `0xCB`, after that, means
/// the lever is set up. What the board does with the rest it is sent
/// (the pushes) is not modelled.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Lever {
    set_up: bool,
}

state::fields!(Lever { set_up });

impl Lever {
    const SET_UP: u8 = 0xff;
    const WAITS: u8 = 0xcd;
    const DONE: u8 = 0xcb;

    fn sent(&mut self, value: u8) {
        self.set_up |= value == Self::SET_UP;
    }

    fn answer(self) -> u8 {
        if self.set_up {
            Self::DONE
        } else {
            Self::WAITS
        }
    }
}

impl Inputs {
    /// Nothing held, with or without the drive board's stand-in.
    pub fn with_loopback(loopback: bool) -> Inputs {
        Inputs { loopback, ..Default::default() }
    }

    /// Whether the next dial to be read is one there is (a state's word).
    pub(crate) fn in_range(&self) -> bool {
        self.next_dial < DIAL_COUNT
    }

    #[cfg(test)]
    pub(crate) fn spoil_dial(&mut self) {
        self.next_dial = DIAL_COUNT;
    }

    /// The first dial next, as after a write of the dials' port.
    pub(crate) fn reset_dial(&mut self) {
        self.next_dial = 0;
    }

    /// The byte at a port, if it is one that reads. `control` is the
    /// control latch and `eeprom_out` the EEPROM's data out line.
    pub fn read(&mut self, port: u32, control: u8, eeprom_out: bool) -> Option<u8> {
        Some(match port {
            SWITCHES if control & BANK == 0 => match looped(self.sent).filter(|_| self.io_loop) {
                Some(lit) => !self.cabinet & 0x0f | lit & 0xf0,
                None if self.io_loop && self.sent == MACHINE_INITIALIZE => !(self.cabinet | MACHINE_READY),
                None => !self.cabinet,
            },
            SWITCHES => !(self.board & !EEPROM_OUT) & if eeprom_out { 0xff } else { !EEPROM_OUT },
            FIRST => match looped(self.sent).filter(|_| self.io_loop) {
                Some(lit) => lit,
                None if self.io_loop => !(self.first ^ ROD_HIGH),
                None => !self.first,
            },
            SECOND if self.select == SELECT_DRIVE => {
                if self.sent == 0 {
                    DRIVE_READY
                } else {
                    0xff
                }
            }
            SECOND if self.loopback => {
                if self.sent >= 0xf0 {
                    self.sent
                } else {
                    LOOPBACK_READY
                }
            }
            SECOND => self.lever.map_or(!self.second, Lever::answer),
            DIPS => !self.dips,
            DIALS => {
                let value = self.dials[self.next_dial];
                self.next_dial = (self.next_dial + 1) % DIAL_COUNT;
                value
            }
            _ => return None,
        })
    }

    /// A write to a port; whether it is one that is known.
    pub fn write(&mut self, port: u32, value: u8) -> bool {
        match port {
            // Any write starts the dials again from the first.
            DIALS => self.next_dial = 0,
            SENT => {
                (self.sent, self.sent_count) = (value, self.sent_count + 1);
                self.lever.iter_mut().for_each(|l| l.sent(value));
            }
            LAMPS => (self.lamps, self.lamps_count) = (value, self.lamps_count + 1),
            SELECT => self.select = value,
            _ => return false,
        }
        true
    }
}

// Save states: the switches, dials and lamps, all of them.
state::fields!(Inputs {
    cabinet,
    board,
    first,
    second,
    dips,
    dials,
    next_dial,
    sent,
    sent_count,
    lamps,
    lamps_count,
    select,
    lever
});

#[cfg(test)]
mod tests {
    use super::*;

    /// With `SELECT_DRIVE` written, the second byte of switches is the
    /// drive board's answer to the last byte sent, as `skichamp` reads it.
    /// `getbass`'s I/O board check: the table of bytes it sends and
    /// what it wants back (`!first`, and `!switches >> 4`).
    #[test]
    fn the_loop_gives_what_getbass_checks_for() {
        let table = [
            (0xf0, 0xfe, 0x0f),
            (0xf4, 0xef, 0x0e),
            (0xf7, 0x7f, 0x07),
            (0xf8, 0xbf, 0x0b),
            (0xfe, 0xfe, 0x0f),
            (0x0f, 0x7f, 0x07),
            (0x3f, 0xef, 0x0e),
            (0x7f, 0xfe, 0x0f),
            (0x8f, 0xfd, 0x0f),
            (0xef, 0x7f, 0x07),
            (0xff, 0xff, 0x0f),
        ];
        for (sent, first, top) in table {
            let mut i = Inputs { io_loop: true, ..Inputs::default() };
            i.write(SENT, sent);
            assert_eq!(!i.read(FIRST, 0, false).unwrap(), first, "{sent:02x}");
            assert_eq!(!i.read(SWITCHES, 0, false).unwrap() >> 4, top, "{sent:02x}");
        }
        let mut i = Inputs { io_loop: true, first: 0x01, ..Inputs::default() };
        i.write(SENT, 0xff);
        assert_eq!(i.read(FIRST, 0, false), Some(0), "the last of the check's");
        i.write(SENT, 0x00);
        // Past the check, the rod's CAST and SELECT read high when held
        // (`ROD_HIGH`), the rest low.
        assert_eq!(i.read(FIRST, 0, false), Some(0xce), "not a byte of the check's");
        i.first = 0x10;
        assert_eq!(i.read(FIRST, 0, false), Some(0xdf), "CAST held");
        i.first = 0;
        assert_eq!(i.read(FIRST, 0, false), Some(0xcf), "nothing held");
    }

    /// The I/O board says the machine is ready while it is being set up,
    /// on the start button's bit, and only then.
    #[test]
    fn an_io_board_says_the_machine_is_ready() {
        let mut i = Inputs { io_loop: true, ..Inputs::default() };
        i.write(SENT, MACHINE_INITIALIZE);
        assert_eq!(i.read(SWITCHES, 0, false), Some(!MACHINE_READY));
        i.write(SENT, 0xd0);
        assert_eq!(i.read(SWITCHES, 0, false), Some(0xff));
        let mut plain = Inputs::default();
        plain.write(SENT, MACHINE_INITIALIZE);
        assert_eq!(plain.read(SWITCHES, 0, false), Some(0xff));
    }

    #[test]
    fn the_drive_board_says_it_is_ready() {
        let mut i = Inputs { second: 0x01, ..Inputs::default() };
        assert_eq!(i.read(SECOND, 0, false), Some(0xfe));
        assert!(i.write(SELECT, SELECT_DRIVE) && i.write(SENT, 0));
        assert_eq!(i.read(SECOND, 0, false), Some(DRIVE_READY));
        i.write(SENT, 0x03);
        assert_eq!(i.read(SECOND, 0, false), Some(0xff));
        i.write(SELECT, 0x4e);
        assert_eq!(i.read(SECOND, 0, false), Some(0xfe));
    }

    /// The drive board's stand-in says it is ready, and gives back the
    /// run of bytes `eca` checks it with; without it the port is switches.
    #[test]
    fn a_loopback_answers_for_the_drive_board() {
        let mut i = Inputs { loopback: true, second: 0x0f, ..Default::default() };
        assert_eq!(i.read(SECOND, 0, false), Some(LOOPBACK_READY));
        for byte in 0xf0..=0xff {
            assert!(i.write(SENT, byte));
            assert_eq!(i.read(SECOND, 0, false), Some(byte));
        }
        i.write(SENT, 0x00);
        assert_eq!(i.read(SECOND, 0, false), Some(LOOPBACK_READY));
        i.loopback = false;
        assert_eq!(i.read(SECOND, 0, false), Some(0xf0));
    }

    /// The words between `swtrilgy` and its lever's board, and the
    /// switches another game has at the same port.
    #[test]
    fn a_levers_board_answers_until_it_is_set_up() {
        let mut lever = Inputs { lever: Some(Lever::default()), second: 0x01, ..Inputs::default() };
        assert!(lever.write(SENT, 0x00));
        assert_eq!(lever.read(SECOND, 0, false), Some(0xcd));
        lever.write(SENT, 0xff);
        lever.write(SENT, 0x80);
        assert_eq!((lever.read(SECOND, 0, false), lever.sent_count), (Some(0xcb), 3));
        let mut switches = Inputs { second: 0x01, ..Inputs::default() };
        switches.write(SENT, 0xff);
        assert_eq!(switches.read(SECOND, 0, false), Some(0xfe));
    }
}
