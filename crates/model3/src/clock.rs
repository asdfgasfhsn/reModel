//! The clock chip: `srally2` reads the time of day from it and times the
//! CPU by it, and `vf3a` shows it in its TIMER TEST.
//!
//! Sixteen registers of four bits, four bytes apart: thirteen decimal
//! digits of the time and date, and three of control. The game reads
//! them between writing 1 and 0 to register 13, sets them when what it
//! reads is no date, and at start-up waits for the seconds to change
//! twice, noting the time base at each: so the clock has to run.
//!
//! What is here is what the game's code uses (docs/hw/model3.md, "The
//! later board"). The clock runs on the model's time, a second every
//! `60 * FRAME_PERIOD` instructions; its seconds carry into its minutes
//! and those into its hours, and no further.

/// The registers, by number (the address is four times it).
pub const SECONDS: usize = 0;
pub const MINUTES: usize = 2;
pub const HOURS: usize = 4;
/// Day, month and year, two digits each, then the day of the week.
pub const DAY: usize = 6;
pub const WEEKDAY: usize = 12;
/// Control: the game sets bit 0 before it reads the digits and clears
/// it after. The model holds the time still while it is set.
pub const HOLD: usize = 13;
pub const HOLD_BIT: u8 = 1;
pub const REGISTERS: usize = 16;

#[derive(Clone, Default)]
pub struct Clock {
    /// The registers as last written; the six digits of the time are
    /// the time at second `set_at`.
    regs: [u8; REGISTERS],
    set_at: u64,
    /// The second the time is held at, while the hold bit is set.
    held: Option<u64>,
    /// How many times a digit was read, and was written.
    pub reads: u64,
    pub writes: u64,
}

impl Clock {
    /// The two digits at `reg` and the next register, as a number.
    fn pair(&self, reg: usize) -> u64 {
        u64::from(self.regs[reg]) + 10 * u64::from(self.regs[reg + 1])
    }

    /// The seconds since midnight at `second` of the model's time.
    fn time(&self, second: u64) -> u64 {
        let set = self.pair(SECONDS) + 60 * self.pair(MINUTES) + 3600 * self.pair(HOURS);
        (set + self.held.unwrap_or(second).saturating_sub(self.set_at)) % 86_400
    }

    /// Put the time at `second` in the registers, to go on from there.
    fn settle(&mut self, second: u64) {
        let time = self.time(second);
        for (reg, part) in [(SECONDS, time % 60), (MINUTES, time / 60 % 60), (HOURS, time / 3600)] {
            self.regs[reg] = (part % 10) as u8;
            self.regs[reg + 1] = (part / 10) as u8;
        }
        self.set_at = self.held.unwrap_or(second);
    }

    /// The registers as they are at `second`, and a clock that goes on
    /// from them, for what is kept with the power off.
    pub fn kept(&self, second: u64) -> [u8; REGISTERS] {
        let mut now = self.clone();
        now.settle(second);
        now.regs
    }

    pub fn from_kept(regs: &[u8; REGISTERS]) -> Clock {
        let mut regs = regs.map(|r| r & 0x0f);
        // No one is reading it at power on.
        regs[HOLD] &= !HOLD_BIT;
        Clock { regs, ..Default::default() }
    }

    /// Read a register at `second` of the model's time.
    pub fn read(&mut self, reg: usize, second: u64) -> u8 {
        if reg < DAY {
            let time = self.time(second);
            let part = [time % 60, time / 60 % 60, time / 3600][reg / 2];
            self.reads += 1;
            return if reg.is_multiple_of(2) { part % 10 } else { part / 10 } as u8;
        }
        self.reads += u64::from(reg <= WEEKDAY);
        self.regs[reg]
    }

    /// Write a register at `second` of the model's time.
    pub fn write(&mut self, reg: usize, value: u8, second: u64) {
        self.settle(second);
        self.regs[reg] = value & 0x0f;
        self.writes += u64::from(reg <= WEEKDAY);
        // The time goes on from where the hold began, so none is lost.
        if reg == HOLD {
            self.held = (value & HOLD_BIT != 0).then_some(self.held.unwrap_or(second));
        }
    }
}

// Save states: the registers and the time; the counts of reads and writes
// stay as they are.
state::fields!(Clock { regs, set_at, held });
