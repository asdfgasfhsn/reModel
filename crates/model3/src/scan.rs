//! The scan chain: a test access port (IEEE 1149.1, "JTAG") the games
//! clock by hand through two bytes at 0xF010_000C and 0xF010_0010.
//!
//! The games use it to check which chips the board has and then to load
//! values into them. The state machine, the bypass register and the
//! instruction register's capture are the standard's; the chips, their
//! register lengths and the ID instruction are worked out from what the
//! games shift and expect back (docs/hw/model3.md). What the games load
//! into the chips is recorded and does nothing yet.

use std::collections::VecDeque;

/// The port the games write: a byte with the clock, mode and data-in
/// lines. Bit 7 is set in every write seen; what it is is unconfirmed.
pub const PORT: u32 = 0xf010_000c;
pub const PORT_TMS: u8 = 0x04;
pub const PORT_TDI: u8 = 0x20;
pub const PORT_TCK: u8 = 0x40;
/// The byte the games read the chain's data out from, in bit 5.
pub const OUT: u32 = 0xf010_0010;
pub const OUT_TDO: u8 = 0x20;

/// The standard's sixteen controller states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Reset,
    Idle,
    SelectDr,
    CaptureDr,
    ShiftDr,
    Exit1Dr,
    PauseDr,
    Exit2Dr,
    UpdateDr,
    SelectIr,
    CaptureIr,
    ShiftIr,
    Exit1Ir,
    PauseIr,
    Exit2Ir,
    UpdateIr,
}

impl State {
    /// The state a rising clock edge leads to, by the mode line.
    pub fn next(self, tms: bool) -> State {
        use State::*;
        match (self, tms) {
            (Reset, true) => Reset,
            (Reset | Idle | UpdateDr | UpdateIr, false) => Idle,
            (Idle | UpdateDr | UpdateIr, true) => SelectDr,
            (SelectDr, false) => CaptureDr,
            (SelectDr, true) => SelectIr,
            (CaptureDr | ShiftDr | Exit2Dr, false) => ShiftDr,
            (CaptureDr | ShiftDr, true) => Exit1Dr,
            (Exit1Dr | PauseDr, false) => PauseDr,
            (PauseDr, true) => Exit2Dr,
            (Exit1Dr | Exit2Dr, true) => UpdateDr,
            (SelectIr, false) => CaptureIr,
            (SelectIr, true) => Reset,
            (CaptureIr | ShiftIr | Exit2Ir, false) => ShiftIr,
            (CaptureIr | ShiftIr, true) => Exit1Ir,
            (Exit1Ir | PauseIr, false) => PauseIr,
            (PauseIr, true) => Exit2Ir,
            (Exit1Ir | Exit2Ir, true) => UpdateIr,
        }
    }
}

/// A chip on the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    /// The length of its instruction register.
    pub ir_bits: usize,
    /// Its 32-bit ID, if it has an ID register.
    pub id: Option<u32>,
}

/// The instruction that selects a chip's ID register.
pub const ID_INSTRUCTION: u32 = 3;

/// The five kinds of chip with an ID, by the names the games' error
/// messages give them, and the ID each has without its version (the top
/// four bits, by the standard).
pub const KINDS: [(&str, u32); 5] = [
    ("Mercury", 0x016c_3057),
    ("Venus", 0x016c_4057),
    ("Earth", 0x016c_5057),
    ("Mars", 0x016c_6057),
    ("Jupiter", 0x016c_7057),
];
const MERCURY: usize = 0;
const VENUS: usize = 1;
const EARTH: usize = 2;
const MARS: usize = 3;
const JUPITER: usize = 4;

/// The version of each kind of chip, in the order of `KINDS`. A game
/// halts if a chip's is not the one its code compares with.
pub type Versions = [u8; 5];

/// The versions `vf3a` wants.
pub const VERSIONS: Versions = [2, 1, 2, 1, 1];

/// The versions `daytona2` wants. It compares each ID with its version
/// masked off, and the version apart (at `0x0001_2D74` and on): Mercury
/// 4, Venus 3, Earth 4 or 5, Mars 3, Jupiter 4 or 5. A program that
/// masks the version of every ID it compares is taken to want these.
pub const VERSIONS_APART: Versions = [4, 3, 4, 3, 4];

/// The versions a program compares the chips' IDs with: it loads each ID
/// with a `lis` and an `ori`, and those pairs are looked for. `VERSIONS`
/// where a kind is not found, in a first board's program; the later
/// board's that names none gets `VERSIONS_APART`.
pub fn versions_in(program: &[u8]) -> Versions {
    let mut versions = VERSIONS;
    let (mut named, mut masked) = ([None; 5], false);
    let words: Vec<u32> = program.as_chunks::<4>().0.iter().map(|c| u32::from_be_bytes(*c)).collect();
    for w in words.windows(2) {
        // lis rD, 0xV16c ; ori rD, rD, 0xK057
        let (lis, ori) = (w[0], w[1]);
        let reg = lis >> 21 & 31;
        if lis & 0xfc1f_0fff != 0x3c00_016c || ori & 0xffff_0fff != 0x6000_0057 | reg << 21 | reg << 16 {
            continue;
        }
        let id = (lis & 0xffff) << 16 | ori & 0xffff;
        let kind = KINDS.iter().position(|k| k.1 == id & 0x0fff_ffff);
        // Version 0 is how the games write an ID with its version masked off.
        match (kind, (id >> 28) as u8) {
            (Some(_), 0) => masked = true,
            (Some(k), v) => named[k] = Some(v),
            (None, _) => {}
        }
    }
    // A program that names no version beside an ID checks them apart,
    // or (`fvipers2`) keeps its check packed, where it cannot be read:
    // the later board's program is then taken to want that board's
    // chips. Its check, unpacked at `0x0003_4A40`, wants `daytona2`'s.
    if named.iter().all(Option::is_none) && (masked || crate::bus::Board::of(program) == crate::bus::Board::Later) {
        return VERSIONS_APART;
    }
    for (version, name) in versions.iter_mut().zip(named) {
        *version = name.unwrap_or(*version);
    }
    versions
}

/// A chain of chips from the data-out end. The games accept two: a board
/// with six chips with IDs (`groups` 1) and one with nine (2), which has
/// the first seven chips twice.
pub fn chain(groups: usize, versions: &Versions) -> Vec<Chip> {
    let plain = Chip { ir_bits: 4, id: None };
    let id = |kind: usize| Chip { ir_bits: 5, id: Some(KINDS[kind].1 | u32::from(versions[kind]) << 28) };
    let mut chips = Vec::new();
    for _ in 0..groups {
        chips.extend([plain, plain, plain, id(MARS), id(MARS), plain, id(EARTH)]);
    }
    chips.extend([id(VENUS), id(MERCURY), id(JUPITER)]);
    chips
}

impl Chip {
    /// The instruction of all ones: the one-bit bypass register.
    pub fn bypass(&self) -> u32 {
        (1 << self.ir_bits) - 1
    }

    /// The instruction after a reset: the ID register if there is one.
    fn at_reset(&self) -> u32 {
        if self.id.is_some() {
            ID_INSTRUCTION
        } else {
            self.bypass()
        }
    }

    /// The name the games give the chip, if it has an ID.
    pub fn name(&self) -> Option<&'static str> {
        let id = self.id? & 0x0fff_ffff;
        KINDS.iter().find(|k| k.1 == id).map(|k| k.0)
    }

    /// The length of the data register `instruction` selects. The three
    /// of Jupiter are from how many bits the games shift under them; an
    /// instruction never seen counts as bypass (unconfirmed).
    pub fn data_bits(&self, instruction: u32) -> usize {
        match (self.name(), instruction) {
            (Some(_), ID_INSTRUCTION) => 32,
            (Some("Jupiter"), 8) => 33,
            (Some("Jupiter"), 15) => 25,
            (Some("Jupiter"), 16) => 10,
            _ => 1,
        }
    }

    /// What that register holds when a scan starts: the ID, or zero
    /// (the standard's for bypass; unconfirmed for the others).
    fn capture(&self, instruction: u32) -> u64 {
        match (self.id, instruction) {
            (Some(id), ID_INSTRUCTION) => u64::from(id),
            _ => 0,
        }
    }

    /// The length of that register as the later board's game shifts it:
    /// every chip with an ID has 32 bits under `KEPT_INSTRUCTION`, and
    /// Jupiter's other two are each a bit shorter than the first
    /// board's games take them to be.
    fn later_data_bits(&self, instruction: u32) -> usize {
        match (self.name(), instruction) {
            (Some(_), KEPT_INSTRUCTION) => 32,
            (Some("Jupiter"), 15) => 24,
            (Some("Jupiter"), 16) => 9,
            _ => self.data_bits(instruction),
        }
    }

    /// Whether the later board's game reads the register back as loaded.
    fn is_kept(&self, instruction: u32) -> bool {
        self.id.is_some() && instruction == KEPT_INSTRUCTION
    }
}

/// The instruction for the 32-bit register of a chip with an ID that
/// `srally2` loads and then reads back.
pub const KEPT_INSTRUCTION: u32 = 8;

/// A value the game loaded into a chip's data register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    /// The chip, counted from the data-out end of the chain.
    pub chip: usize,
    pub instruction: u32,
    pub bits: usize,
    pub value: u64,
}

pub struct Tap {
    pub state: State,
    tck: bool,
    chain: Vec<Chip>,
    /// Each chip's instruction.
    pub instructions: Vec<u32>,
    /// The register being shifted, the bit at the data-out end first.
    shift: VecDeque<bool>,
    /// How many times the chain was reset, instructions were loaded, and
    /// a data register other than an ID or bypass was loaded.
    pub resets: u64,
    pub instruction_loads: u64,
    pub loads: u64,
    /// The first `keep` of those data loads.
    pub log: Vec<Load>,
    pub keep: usize,
    /// The chain is the later board's: the registers have the lengths
    /// `srally2` shifts, and each chip's under `KEPT_INSTRUCTION` gives
    /// back what was last loaded into it (`kept`, a chip each).
    pub later: bool,
    pub kept: Vec<u64>,
}

/// Append the low `bits` of `value`, the least significant first.
fn push(shift: &mut VecDeque<bool>, value: u64, bits: usize) {
    shift.extend((0..bits).map(|k| value >> k & 1 != 0));
}

/// Take `bits` from the front as a number.
fn pull(shift: &mut VecDeque<bool>, bits: usize) -> u64 {
    (0..bits).fold(0, |v, k| v | (u64::from(shift.pop_front().unwrap_or(false)) << k))
}

impl Tap {
    pub fn new(chain: Vec<Chip>) -> Tap {
        Tap {
            state: State::Reset,
            tck: false,
            instructions: chain.iter().map(Chip::at_reset).collect(),
            chain,
            shift: VecDeque::new(),
            resets: 0,
            instruction_loads: 0,
            loads: 0,
            log: Vec::new(),
            keep: 64,
            later: false,
            kept: Vec::new(),
        }
    }

    /// The chips, from the data-out end.
    pub fn chain(&self) -> &[Chip] {
        &self.chain
    }

    /// The length of the data register `instruction` selects in `c`.
    fn data_bits(&self, c: &Chip, instruction: u32) -> usize {
        if self.later {
            c.later_data_bits(instruction)
        } else {
            c.data_bits(instruction)
        }
    }

    /// The data-out line: the end of the register being shifted.
    pub fn tdo(&self) -> bool {
        matches!(self.state, State::ShiftDr | State::ShiftIr) && self.shift.front().copied().unwrap_or(false)
    }

    /// Set the three lines; the chain acts on a rising clock.
    pub fn set_lines(&mut self, tck: bool, tms: bool, tdi: bool) {
        let rising = tck && !self.tck;
        self.tck = tck;
        if !rising {
            return;
        }
        match self.state {
            State::CaptureDr => {
                self.shift.clear();
                for (chip, (c, &i)) in self.chain.iter().zip(&self.instructions).enumerate() {
                    let kept = self.kept.get(chip).copied().filter(|_| self.later && c.is_kept(i));
                    let bits = self.data_bits(c, i);
                    push(&mut self.shift, kept.unwrap_or_else(|| c.capture(i)), bits);
                }
            }
            // The standard's capture: each instruction register reads 01.
            State::CaptureIr => {
                self.shift.clear();
                for c in &self.chain {
                    push(&mut self.shift, 1, c.ir_bits);
                }
            }
            State::ShiftDr | State::ShiftIr => {
                self.shift.pop_front();
                self.shift.push_back(tdi);
            }
            _ => {}
        }
        let next = self.state.next(tms);
        if next != self.state {
            match next {
                State::Reset => {
                    self.resets += 1;
                    self.instructions = self.chain.iter().map(Chip::at_reset).collect();
                }
                State::UpdateIr => {
                    self.instruction_loads += 1;
                    for (c, i) in self.chain.iter().zip(&mut self.instructions) {
                        *i = pull(&mut self.shift, c.ir_bits) as u32;
                    }
                }
                State::UpdateDr => {
                    for (chip, (c, &instruction)) in self.chain.iter().zip(&self.instructions).enumerate() {
                        let bits = self.data_bits(c, instruction);
                        let value = pull(&mut self.shift, bits);
                        if c.is_kept(instruction) {
                            self.kept.resize(self.chain.len(), 0);
                            self.kept[chip] = value;
                        }
                        if instruction == c.bypass() || (c.id.is_some() && instruction == ID_INSTRUCTION) {
                            continue;
                        }
                        self.loads += 1;
                        if self.log.len() < self.keep {
                            self.log.push(Load { chip, instruction, bits, value });
                        }
                    }
                }
                _ => {}
            }
        }
        self.state = next;
    }

    /// The lines as the games' port byte has them.
    pub fn write_port(&mut self, value: u8) {
        self.set_lines(value & PORT_TCK != 0, value & PORT_TMS != 0, value & PORT_TDI != 0);
    }
}

// Save states: where the chain is in its shifting, and what each chip
// holds; the chain itself, the counts and the log stay as they are.
state::byte_enum!(State, "scan chain state", {
    0 => Reset, 1 => Idle, 2 => SelectDr, 3 => CaptureDr, 4 => ShiftDr, 5 => Exit1Dr, 6 => PauseDr,
    7 => Exit2Dr, 8 => UpdateDr, 9 => SelectIr, 10 => CaptureIr, 11 => ShiftIr, 12 => Exit1Ir,
    13 => PauseIr, 14 => Exit2Ir, 15 => UpdateIr,
});
state::fields!(Tap { state, tck, instructions, shift, kept });
