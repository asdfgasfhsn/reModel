//! The serial port at `0xF008_0000`, which the games send their sound
//! commands through (docs/hw/model3.md, "The serial port"): a data byte
//! at `+0` and a control byte at `+4`, set up the way an 8251's
//! datasheet has it (a reset, a mode, a command). While the command's
//! transmit bit is set and the port is free it asks for an interrupt,
//! and a byte written is on its way for `BYTE_TIME` instructions.
//!
//! The sound board is not at the other end of it (its model runs apart,
//! from the bytes sent), so what it would answer is kept here: the one
//! answer a game is known to wait for (`ASKS`).

pub const BASE: u32 = 0xf008_0000;
pub const DATA: u32 = 0;
pub const CONTROL: u32 = 4;

/// The command's bits the model goes by: enable the transmitter, and
/// reset the part (the next control byte is then its mode).
pub const COMMAND_SEND: u8 = 0x01;
pub const COMMAND_RESET: u8 = 0x40;

/// The bits of the byte read at `CONTROL` that say the port can take a
/// byte to send: `srally2`'s routine (`0x000776E4`) sends only when
/// bit 7 is set, and `lostwsga`'s (`0x001187E8`) waits for bit 0. (An
/// 8251's datasheet has the transmitter ready in bit 0 and empty in
/// bit 2, by memory of it; the other bits read 0 here.)
pub const STATUS_FREE: u8 = 0x85;

/// The bit that says a byte from the other end is there to be read at
/// `DATA`: `magtruck`'s routine (`0x0014B244`) reads one when it is set.
pub const STATUS_GOT: u8 = 0x02;

/// The command `magtruck` sends at start-up and waits for the answer to
/// (`COUNTRY CHECKING NOW`), and the answer: what its sound program
/// sends back, run on the sound board's model (`m3-sound` with the
/// bytes it sent prints them). The second byte is the country the sound
/// program is for: 0, or 1, at which the game's setting is put to 0 or
/// to one of the others.
pub const ASKS: [u8; 3] = [0xa0, 0x10, 0x10];
pub const ANSWERS: [u8; 3] = [0xb0, 0x01, 0x00];
/// How long after the command the answer's first byte is there, in
/// instructions: 10 ms, not measured.
pub const ANSWER_TIME: u64 = 1_000_000;

/// How long a byte takes to go, in instructions. Unconfirmed: it is a
/// MIDI byte's 320 microseconds at the model's nominal 100 million
/// instructions a second, MIDI being a guess from the three-byte
/// commands the games send.
pub const BYTE_TIME: u64 = 32_000;

#[derive(Clone, Default)]
pub struct Port {
    pub mode: u8,
    pub command: u8,
    /// The next control byte is the mode.
    mode_next: bool,
    /// The instruction count the byte being sent is gone at.
    free_at: u64,
    /// The last three bytes sent, and the bytes on their way back, each
    /// with the instruction count it is there at.
    asked: [u8; 3],
    answer: std::collections::VecDeque<(u64, u8)>,
    /// How many bytes were sent, and the last of them (as many as
    /// `keep`), oldest first.
    pub count: u64,
    pub keep: usize,
    pub last: std::collections::VecDeque<u8>,
    /// Every byte sent with the instruction count it was sent at, when
    /// this is `Some`.
    pub log: Option<Vec<(u64, u8)>>,
}

impl Port {
    /// A byte written at `offset`, at instruction count `now`; whether
    /// the port has such a register.
    pub fn write(&mut self, offset: u32, value: u8, now: u64) -> bool {
        match offset {
            DATA => {
                self.free_at = now + BYTE_TIME;
                self.count += 1;
                self.asked = [self.asked[1], self.asked[2], value];
                if self.asked == ASKS {
                    let at = |k: usize| now + ANSWER_TIME + k as u64 * BYTE_TIME;
                    self.answer = ANSWERS.iter().enumerate().map(|(k, &byte)| (at(k), byte)).collect();
                }
                if let Some(log) = &mut self.log {
                    log.push((now, value));
                }
                if self.keep > 0 {
                    if self.last.len() == self.keep {
                        self.last.pop_front();
                    }
                    self.last.push_back(value);
                }
            }
            CONTROL if self.mode_next => (self.mode, self.mode_next) = (value, false),
            CONTROL if value & COMMAND_RESET != 0 => (self.command, self.mode_next) = (0, true),
            CONTROL => self.command = value,
            _ => return false,
        }
        true
    }

    /// The byte read at `offset`, if it is one that reads. One read at
    /// `DATA` is gone; with none there, `DATA` is not a register.
    pub fn read(&mut self, offset: u32, now: u64) -> Option<u8> {
        let got = self.answer.front().is_some_and(|&(at, _)| at <= now);
        match offset {
            CONTROL => Some(if now >= self.free_at { STATUS_FREE } else { 0 } | if got { STATUS_GOT } else { 0 }),
            DATA if got => self.answer.pop_front().map(|(_, byte)| byte),
            _ => None,
        }
    }

    /// The next instruction count after `now` that something here
    /// changes at: the port has nothing on its way (its status and its
    /// interrupt change then), or a byte is there to be read.
    pub fn changes_after(&self, now: u64) -> u64 {
        let times = self.answer.iter().map(|&(at, _)| at).chain([self.free_at]);
        times.filter(|&at| at > now).min().unwrap_or(u64::MAX)
    }

    /// Whether the port wants its interrupt at instruction count `now`:
    /// it may send and has nothing on its way.
    pub fn irq(&self, now: u64) -> bool {
        self.command & COMMAND_SEND != 0 && now >= self.free_at
    }
}

// Save states: the port and its count of bytes; the bytes kept and the
// log stay as they are.
state::fields!(Port { mode, command, mode_next, free_at, asked, answer, count });
