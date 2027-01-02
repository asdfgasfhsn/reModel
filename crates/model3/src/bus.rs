//! The memory map as far as it is known, and a log of everything else.
//!
//! An access to an address nothing is known to be at reads zero, is
//! dropped when a write, and is recorded: that record is how the map gets
//! filled in. What is here, and how each part was found, is in
//! docs/hw/model3.md.

use crate::rom::{Roms, DATA_GROUP};
use crate::scan::{self, Tap};
use crate::{clock, dma, inputs, netboard, pci13, scsi, serial, tiles, unscramble};
use eeprom::Eeprom;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Work RAM at 0. How much each board has is unconfirmed: `vf3a` uses and
/// maps 2 MB, `srally2` writes up to 0x0057_FFCC.
pub const RAM_SIZE: usize = 8 << 20;
/// The first `WINDOW` bytes of the data ROM, under the program ROM.
pub const DATA_ROM: u32 = 0xff80_0000;
/// The bank of the data ROM the bank register selects.
pub const BANK_WINDOW: u32 = 0xff00_0000;
pub const WINDOW: usize = 8 << 20;
/// Selects the bank at `BANK_WINDOW` (a byte; see `bank_of`).
pub const BANK_REGISTER: u32 = 0xf010_0008;
/// Memory the boot code tests by writing and reading back. What it is for
/// is unconfirmed.
pub const RAM2: u32 = 0xf00c_0000;
pub const RAM2_SIZE: usize = 128 << 10;
/// The most words one copy of the later board makes (`Bus::run_copy`): all the RAM.
const MOST_COPIED: u32 = (RAM_SIZE / 4) as u32;

/// The control latch: a byte the game sets and clears bits of, reading it
/// back each time. Bits 5, 6 and 7 are the serial EEPROM's data in, chip
/// select and clock; what bits 0 and 4 do is unconfirmed.
pub const CONTROL: u32 = 0xf004_0000;
/// Whether `addr` is one of the first board's registers of a byte,
/// which lie one every four bytes in blocks of 64: the input board's
/// from the latch, the serial port's, and the interrupts', scan
/// chain's and bank's.
fn byte_register(addr: u32) -> bool {
    addr.is_multiple_of(4)
        && [CONTROL, serial::BASE, IRQ_ENABLE & !0x3f].iter().any(|&block| (block..block + 0x40).contains(&addr))
}
/// How many looks at the EEPROM's data out after a write find it busy.
const EEPROM_BUSY: u32 = 4;
pub const CONTROL_DI: u8 = 0x20;
pub const CONTROL_CS: u8 = 0x40;
pub const CONTROL_CLK: u8 = 0x80;
/// The first of the input ports (`inputs.rs` has them all): eight
/// switches, the EEPROM's data out among the board's.
pub const INPUTS: u32 = 0xf004_0004;
/// The ports a game's bytes for its drive board go out of, which the
/// force feedback tap ([`Bus::ff_tap`]) takes: `0xF004_0010`
/// (`inputs::SENT`, docs/hw/model3.md, "I/O ports"), on the later board
/// `0xFE04_0010` (`daytona2`), which `Board::place` moves here before the
/// tap looks, so it is the same entry (the tap gives each byte the
/// address the game wrote it to, the later board's own). A port found to
/// carry drive-board bytes too is added here (after the byte-register
/// fold, so as the address a byte write uses); the tap then has its bytes,
/// each with its port.
pub const FF_PORTS: &[u32] = &[CONTROL + inputs::SENT];
pub const INPUTS_DO: u8 = inputs::EEPROM_OUT;

/// Interrupts: a byte of sources that want service, and a byte of which
/// may interrupt the CPU. The game's handler serves `status & enable`.
pub const IRQ_ENABLE: u32 = 0xf010_0014;
pub const IRQ_STATUS: u32 = 0xf010_0018;
/// The sources the device at 0xF118_0000 raises, which the handler
/// clears by writing the source's bit here (a little-endian word).
pub const VIDEO_IRQ_ACK: u32 = 0xf118_0010;
pub const VIDEO_IRQS: u8 = 0x0f;
/// The source whose handler does the game's once-a-frame work.
pub const IRQ_FRAME: u8 = 0x02;
/// The 3D hardware's "geometry done": raised a while after each trigger
/// (`0xDEAD_DEAD` to `0x8800_0000`, "draw this"). The games' debug
/// meters call the time from it to the status bit's turn `GP` (the
/// geometry processor's), and `von2` and others wait for it after a
/// trigger before they send more pictures (docs/hw/model3.md,
/// "Interrupts").
pub const IRQ_GEOMETRY: u8 = 0x08;
/// How long the 3D hardware takes over a frame's geometry, in time base
/// ticks after the trigger: an eighth of a frame. Nominal: the games
/// show only that it ends before the status bit's turn and, `von2`'s
/// loader, before the next frame interrupt after a trigger made early in
/// a frame. Unconfirmed, and on the hardware it would depend on the
/// scene.
pub const GEOMETRY_TICKS: u64 = crate::TICKS_A_FRAME / 8;

/// The enable bit the SCSI chip's interrupt is taken to go by. The
/// chip's interrupt is not among the sources the status byte shows:
/// the handler looks at the chip first on every interrupt, whatever
/// that byte says, and its routine for this bit only waits for the bit
/// to clear. Were the bit the chip's line, a step that ended between
/// those two would leave the handler waiting for ever, with nothing to
/// read the chip's status (the model did, once accesses took time; see
/// "PCI configuration and the SCSI chip" in docs/hw/model3.md). What
/// the status bit is, and that this enable bit gates the chip, are
/// unconfirmed.
pub const IRQ_SCSI: u8 = 0x20;
/// The serial port's source: its routine sends the next byte.
pub const IRQ_SERIAL: u8 = 0x40;

/// How long the SCSI chip takes over a script instruction, in CPU
/// instructions: so many, and one more for each byte it moves. Nominal
/// and unconfirmed. It has to be longer than the rest of the games'
/// interrupt handler: the handler starts the next step and then waits
/// for the chip's interrupt source to be clear.
pub const SCRIPT_STEP: u64 = 1000;

/// PCI configuration: a little-endian word says which device and
/// register (the 0xCF8 convention: bit 31, bus, device, function,
/// register), and the data port then reads or writes it, little-endian.
pub const PCI_ADDRESS: u32 = 0xf080_0cf8;
pub const PCI_DATA: u32 = 0xf0c0_0cfc;
/// The PCI bridge is device 0, and its ID is what `scudplus` will not
/// start without: vendor `0x1057`, device 1.
pub const BRIDGE_DEVICE: u32 = 0;
pub const BRIDGE_ID: u32 = 0x0001_1057;

/// The clock: sixteen registers of four bits, four bytes apart. Both
/// boards have it (the later board's addresses are placed here).
/// `srally2` reads and writes a register as a byte; `vf3a` as a word,
/// with the register in its top byte.
pub const CLOCK: u32 = 0xf014_0000;
/// The byte after a clock register's: two lines of the battery's. After
/// every word it reads `vf3a` prints "BATTERY VOLTAGE IS LESS THAN 2.65
/// V" when bit 0 is clear and "... 2.37 V" when bit 1 is; `srally2`
/// reads the byte after register 0's twice a frame and saves to its
/// backup memory only when both are set. The model's battery is good.
pub const CLOCK_BATTERY_GOOD: u8 = 0x03;
/// How many instructions make a second of the clock's, on the first
/// board (`Bus::second` is the machine's own).
pub const CLOCK_SECOND: u64 = 60 * crate::FRAME_PERIOD;

/// How long the CPU waits on an access its cache does not meet, in
/// instructions: one to a device or to the data ROM's banked window,
/// which the games' own page tables mark not to be cached (the RAM and
/// the ROM from `DATA_ROM` up are marked cached, and cost nothing
/// here). The figure is unconfirmed (see "The time an access takes"
/// in docs/hw/model3.md).
pub const BUS_WAIT: u64 = 16;

/// The two boards the games were seen to be for. They have the same
/// devices; the later one has its registers and its bridge elsewhere,
/// and a newer CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    /// `vf3`'s and `scud`'s: registers from `0xF000_0000`, the bridge's
    /// configuration ports at `PCI_ADDRESS` and `PCI_DATA`.
    First,
    /// `srally2`'s: registers from `0xFE00_0000`, the bridge's ports
    /// anywhere in `0xFEC0_0000`-`0xFEDF_FFFF` and
    /// `0xFEE0_0000`-`0xFEEF_FFFF`.
    Later,
}

impl Board {
    /// The board a program is for, by where its code looks for the
    /// bridge: `Later` if it loads `0xFEC0` into a register's upper half
    /// (`lis`) and never `0xF080`. (`scudplusa` has both and tries the
    /// first board's first.)
    pub fn of(program: &[u8]) -> Board {
        let lis = |upper: u32| {
            program.as_chunks::<4>().0.iter().any(|c| u32::from_be_bytes(*c) & 0xfc1f_ffff == 0x3c00_0000 | upper)
        };
        // A program with both is the games' library for either board
        // (`vs2`, `harley`, `fvipers2`, `daytona2`, and `scudplusa`):
        // those of 4 MB and more are taken for the later board's, the
        // first board's programs seen being 2 MB. A guess by size.
        if lis(0xfec0) && (!lis(0xf080) || program.len() > 2 << 20) {
            Board::Later
        } else {
            Board::First
        }
    }

    /// What the board's CPU says it is. The first board's games do not
    /// ask; `srally2` halts with code `0x10` unless the answer is above
    /// `0x0007_0000`, and the least such that a 603e's manual has is the
    /// 603ev's `0x0007_0100`-odd. What the real CPU reports is unknown.
    pub fn pvr(self) -> u32 {
        match self {
            Board::First => ppc::cpu::PVR_603E,
            Board::Later => 0x0007_0100,
        }
    }

    /// How many instructions make a tick of the time base: how fast
    /// the board's CPU is, the time base being the same 16.7 MHz. The
    /// first board's is nominal (`crate::TIMEBASE_PERIOD`: 100 million
    /// instructions a second). With that many `srally2` cannot keep
    /// up: in the races of its own attract mode it asks for 30 to 45
    /// pictures a second, and with 7 instructions a tick (116.7
    /// million a second) or more it asks for 60 throughout. The later
    /// board's CPU is published as 166 MHz, and the model runs an
    /// instruction a cycle of that: unconfirmed.
    pub fn timebase_period(self) -> u64 {
        match self {
            Board::First => crate::TIMEBASE_PERIOD,
            Board::Later => 10,
        }
    }

    /// Where the first board has what this board has at `addr`.
    fn place(self, addr: u32) -> u32 {
        match (self, addr) {
            (Board::Later, 0xfec0_0000..=0xfedf_ffff) => PCI_ADDRESS,
            (Board::Later, 0xfee0_0000..=0xfeef_ffff) => PCI_DATA + (addr & 3),
            (Board::Later, 0xfe00_0000..=0xfe1f_ffff) => addr - 0x0e00_0000,
            _ => addr,
        }
    }
}

/// A little-endian value of `len` bytes as the big-endian CPU reads or
/// writes it, and back.
fn swapped(value: u32, len: usize) -> u32 {
    match len {
        4 => value.swap_bytes(),
        2 => u32::from((value as u16).swap_bytes()),
        _ => value & 0xff,
    }
}

/// The bank a value written to the bank register selects, the banks
/// counted through the sockets in order: the low three bits, inverted.
/// (The games' routine takes a number whose bits it rotates left by one
/// first, so their own bank numbers are not these.)
pub fn bank_of(value: u8) -> u8 {
    !value & 7
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Read,
    Write,
}

/// One access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// The instruction that made it.
    pub pc: u32,
    pub addr: u32,
    pub kind: Kind,
    /// Bytes: 1, 2 or 4.
    pub size: u8,
    /// What was written or read (zero for a read of nothing), as the CPU
    /// gave or got it.
    pub value: u32,
}

/// The accesses to one 64 KB of address space, of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageUse {
    pub count: u64,
    pub lowest: u32,
    pub highest: u32,
    pub first: Event,
}

/// A record of accesses: totals by page, and the first `keep` in order.
#[derive(Clone, Debug, Default)]
pub struct Log {
    /// By address >> 16 and kind.
    pub pages: BTreeMap<(u32, Kind), PageUse>,
    pub events: Vec<Event>,
    pub keep: usize,
    pub total: u64,
}

impl Log {
    pub fn keeping(keep: usize) -> Log {
        Log { keep, ..Log::default() }
    }

    fn note(&mut self, e: Event) {
        self.total += 1;
        if self.events.len() < self.keep {
            self.events.push(e);
        }
        let p = self.pages.entry((e.addr >> 16, e.kind)).or_insert(PageUse {
            count: 0,
            lowest: e.addr,
            highest: e.addr,
            first: e,
        });
        p.count += 1;
        p.lowest = p.lowest.min(e.addr);
        p.highest = p.highest.max(e.addr);
    }
}

pub struct Bus {
    pub board: Board,
    pub ram: Vec<u8>,
    pub ram2: Vec<u8>,
    pub roms: Roms,
    prog_base: u32,
    /// The sources that want service, but for the SCSI chip's, which
    /// follows the chip (`irq_sources` has them all).
    pub irq_status: u8,
    pub irq_enable: u8,
    /// The word last written to the PCI configuration address port.
    pub pci_address: u32,
    /// Configuration accesses to devices the model does not have, by
    /// device, register and kind: how many, and the first value.
    pub pci_unknown: BTreeMap<(u32, u32, Kind), (u64, u32)>,
    /// PCI device 13, where the game puts it.
    pub pci13: pci13::Device,
    pub tiles: tiles::Device,
    /// The SCSI chip (PCI device 14), where the game puts it.
    pub scsi: scsi::Chip,
    /// The later board's PCI device 13, which the 3D hardware is behind.
    pub dma: dma::Device,
    /// What stands in for the device that turns one block of words
    /// into another (`unscramble`).
    pub unscramble: unscramble::Device,
    /// The clock chip.
    pub clock: clock::Clock,
    /// The network board at `0xC000_0000`-`0xC003_FFFF`, when the run has
    /// one (`Machine::set_net_board`; docs/model3-link.md). None, the
    /// default: nothing answers there and the games find no board.
    pub net: Option<netboard::NetBoard>,
    /// The instruction count now (set by the machine), and the count at
    /// which the SCSI chip's running script stops, with the reason it
    /// will give in DSTAT; `u64::MAX` when none is running.
    pub now: u64,
    /// How many instructions make a second of the clock chip's, on
    /// this board.
    pub second: u64,
    pub script_done_at: u64,
    script_stop: u8,
    /// The count at which the 3D hardware is done with the geometry of
    /// the last trigger and raises `IRQ_GEOMETRY`; `u64::MAX` when it
    /// has nothing in hand. A trigger while it has one in hand is taken
    /// with that one.
    pub geometry_done_at: u64,
    /// The scan chain on 0xF010_000C and 0xF010_0010.
    pub tap: Tap,
    pub control: u8,
    /// The settings EEPROM (a 93C46), on the control latch's lines.
    pub eeprom: Eeprom,
    /// After a write the EEPROM's data out reads low, busy, with its
    /// chip select high: for this many more of the game's looks at it
    /// (a read of the line or a clock), and the writes the board has
    /// seen the part do (counted here, by the part's count before and
    /// after each change of the lines: the part's own count is not in a
    /// state, and differs from this after one is loaded or copied).
    /// `lostwsga` waits for the line to
    /// go low after each write before it waits for it to go high (the
    /// part's manual has it low while it writes, some milliseconds).
    eeprom_busy: u32,
    eeprom_writes: u64,
    /// The switches, dials and lamps on the ports after the latch.
    pub inputs: inputs::Inputs,
    /// Which of the set's controls the bezel surround reads (`signals`):
    /// the set's, fixed; not a part of the state.
    pub signal_controls: crate::signals::Controls,
    /// The serial port the sound commands go out of.
    pub serial: serial::Port,
    /// The data ROM bank at `BANK_WINDOW`. Its value at reset is
    /// unconfirmed (the boot code sets it before reading the window).
    pub bank: u8,
    /// The byte last written to the bank register, which reads back
    /// (`srally2` writes it until it does).
    bank_written: u8,
    /// What an access the cache does not meet costs (`BUS_WAIT`), and the time
    /// the CPU has waited so since the machine last took it.
    pub wait: u64,
    pub waited: u64,
    /// Since the machine last cleared them: the CPU wrote something,
    /// and it read or wrote something that is not the RAM or the fixed
    /// ROM (`idle` asks, of a pass of a wait loop).
    pub wrote: bool,
    pub outside: bool,
    /// For translated code (`jit`): each 4 KB page of the RAM that is
    /// watched (1; 2 once it is in `code_written`), the words of those
    /// pages that hold translated code (a bit a word), and the watched
    /// pages written since they were last taken: by a write to one of
    /// those words (data written beside code is not noted).
    code_pages: Vec<u8>,
    code_words: Vec<u64>,
    code_written: Vec<u32>,
    /// When kept: each byte of memory written, with what it was (for
    /// the JIT's check, which runs a block twice).
    pub undo: Option<Vec<(u32, u8)>>,
    /// The instruction being executed (set by the machine), for the logs.
    pub pc: u32,
    /// Accesses to addresses nothing is known to be at.
    pub unknown: Log,
    /// Accesses to these addresses (first to last) go in `trace`, whether
    /// or not the map knows them.
    pub trace_range: Option<(u32, u32)>,
    pub trace: Log,
    /// For [`Bus::copy_from`] (run-ahead's copy, `crate::runahead`): a
    /// byte for each 4 KB page of the RAM, set by every write there (the
    /// bus's, and translated code's stores, `jit::ppc::Plain::dirty`)
    /// until a copy takes them; this bus's number, and the copies
    /// (`CopyMarks::id`) that last took its flags as the source and last
    /// made it the destination.
    ram_dirty: Vec<u8>,
    /// The player's cheats that are on: values held in the RAM, each
    /// written before every frame ([`Bus::apply_holds`], at the start of
    /// `Machine::run_frame`). Players' state, not the machine's: not in a
    /// save state or the hash, but copied with the machine (`copy_from`)
    /// so run-ahead's frames hold them as the real ones do.
    pub holds: std::sync::Arc<[romset::pokes::Hold]>,
    /// Force feedback's tap (docs/force-feedback.md): when a player or a
    /// tool switches it on (`Some`), each byte written to one of
    /// [`FF_PORTS`] is pushed here, in order, as (the instruction count
    /// `now` it was written at, which gives its frame; the port, as the
    /// game wrote it: the later board's `0xFE04_0010`; the byte),
    /// for it to take and clear. Not the machine's state: never saved,
    /// hashed or copied (`copy_from`: run-ahead's shadow has none), and
    /// `None` but for the player's rumble and `m3-boot --ff-log`, so
    /// emulation and the state hashes are the same either way.
    pub ff_tap: Option<Vec<(u64, u32, u8)>>,
    uid: u64,
    flags_taken_by: u64,
    copied_into_by: u64,
}

/// A number no other has had (for buses and copies).
fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Bytes a RAM page's dirty flag stands for.
const DIRTY_PAGE: usize = 4096;

/// What the last [`Bus::copy_from`] into a bus did, so the next can copy
/// only the pages either side has written since (Model 2's run-ahead
/// keeps the same, `model2::bus::CopyMarks`); and a buffer kept for the
/// rest of the state.
#[derive(Default)]
pub struct CopyMarks {
    /// Zero until the first copy, then this one's number; with the buses'
    /// (`Bus::uid`) that copy was between. A copy is partial only if
    /// nothing else has taken the source's flags or copied into the
    /// destination since (they hold this number).
    id: u64,
    buses: (u64, u64),
    rest: Vec<u8>,
    /// Bytes of memory the last copy moved (diagnostics).
    pub copied: usize,
}

/// Whether [`Bus::copy_from`] checks each copy against a save state's
/// (in tests; in a release build with `REMODEL_VERIFY_COPY` set).
pub fn verify_copies() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(test) || *ON.get_or_init(|| std::env::var_os("REMODEL_VERIFY_COPY").is_some())
}

/// Copy the pages of `to` from `from` whose flags are set on either side
/// (all of them if `all`), clearing the flags; the bytes copied, and
/// `copied` told of each run of pages (its first page and the page after).
fn copy_pages(
    to: &mut [u8],
    from: &[u8],
    to_dirty: &mut [u8],
    from_dirty: &mut [u8],
    page: usize,
    all: bool,
    mut copied: impl FnMut(usize, usize),
) -> usize {
    let (pages, len) = (to_dirty.len().min(from_dirty.len()), to.len().min(from.len()));
    let (mut p, mut bytes) = (0, 0);
    while p < pages {
        if !all && to_dirty[p] | from_dirty[p] == 0 {
            p += 1;
            continue;
        }
        let mut q = p + 1;
        while q < pages && (all || to_dirty[q] | from_dirty[q] != 0) {
            q += 1;
        }
        let range = (p * page).min(len)..(q * page).min(len);
        to[range.clone()].copy_from_slice(&from[range.clone()]);
        bytes += range.len();
        copied(p, q);
        p = q;
    }
    to_dirty.fill(0);
    from_dirty.fill(0);
    bytes
}

impl Bus {
    pub fn new(roms: Roms) -> Bus {
        let size = roms.program.len();
        assert!(size.is_power_of_two() && (8..=WINDOW).contains(&size), "the program is a power of two, 8 MB at most");
        // The six-chip board with the chip versions the game checks for;
        // which board each game ran on is unconfirmed.
        let mut tap = Tap::new(scan::chain(1, &scan::versions_in(&roms.program)));
        let board = Board::of(&roms.program);
        tap.later = board == Board::Later;
        let signal_controls = crate::signals::Controls::of(&roms.set);
        let mut inputs = inputs::Inputs::with_loopback(roms.loopback);
        inputs.lever = roms.lever.then(inputs::Lever::default);
        inputs.io_loop = roms.io_loop;
        Bus {
            board,
            ram: vec![0; RAM_SIZE],
            ram2: vec![0; RAM2_SIZE],
            prog_base: (size as u32).wrapping_neg(),
            roms,
            irq_status: 0,
            irq_enable: 0,
            pci_address: 0,
            pci_unknown: BTreeMap::new(),
            pci13: pci13::Device::default(),
            tiles: tiles::Device::default(),
            scsi: scsi::Chip::default(),
            dma: dma::Device::default(),
            unscramble: unscramble::Device::default(),
            clock: clock::Clock::default(),
            net: None,
            now: 0,
            second: 60 * crate::TICKS_A_FRAME * board.timebase_period(),
            script_done_at: u64::MAX,
            script_stop: 0,
            geometry_done_at: u64::MAX,
            tap,
            control: 0,
            eeprom: Eeprom::new(),
            eeprom_busy: 0,
            eeprom_writes: 0,
            inputs,
            signal_controls,
            serial: serial::Port::default(),
            bank: 0,
            bank_written: 0,
            wait: BUS_WAIT,
            waited: 0,
            wrote: false,
            outside: false,
            code_pages: vec![0; RAM_SIZE >> 12],
            code_words: vec![0; RAM_SIZE >> 8],
            code_written: Vec::new(),
            undo: None,
            pc: 0,
            unknown: Log::keeping(256),
            trace_range: None,
            trace: Log::keeping(4096),
            ram_dirty: vec![1; RAM_SIZE / DIRTY_PAGE],
            holds: Default::default(),
            ff_tap: None,
            uid: next_id(),
            flags_taken_by: 0,
            copied_into_by: 0,
        }
    }

    /// The interrupt sources that want service, as the status byte
    /// shows them.
    pub fn irq_sources(&self) -> u8 {
        let serial = if self.serial.irq(self.now) { IRQ_SERIAL } else { 0 };
        self.irq_status | serial
    }

    /// The instruction count, after `now`, up to which nothing here
    /// changes but by the CPU's own accesses: before the running script
    /// stops, before the 3D hardware is done with a frame's geometry,
    /// and before the serial port is free again or has a byte.
    pub fn quiet_until(&self, now: u64) -> u64 {
        self.script_done_at.min(self.geometry_done_at).min(self.serial.changes_after(now))
    }

    /// The 3D hardware is done with the last trigger's geometry: its
    /// source wants service. The machine calls this at
    /// `geometry_done_at`.
    pub fn finish_geometry(&mut self) {
        if self.geometry_done_at != u64::MAX {
            self.geometry_done_at = u64::MAX;
            self.irq_status |= IRQ_GEOMETRY;
        }
    }

    /// The CPU's interrupt input: an enabled source wants service, or
    /// the SCSI chip does.
    pub fn irq_line(&self) -> bool {
        self.irq_sources() & self.irq_enable != 0
            || (self.scsi.irq() || self.dma.irq()) && self.irq_enable & IRQ_SCSI != 0
    }

    /// The device and register the PCI configuration address selects.
    fn pci_target(&self) -> (u32, u32) {
        (self.pci_address >> 11 & 0x1f, self.pci_address & 0xfc)
    }

    /// The configuration register the address selects, if it selects
    /// one of `device` (on bus 0, function 0).
    fn pci_reg(&self, device: u32) -> Option<u32> {
        let a = self.pci_address;
        (a >> 31 == 1 && a >> 8 & 0xffff == device << 3).then_some(a & 0xfc)
    }

    /// The SCSI chip's register `len` bytes at `addr` start at.
    fn scsi_reg(&self, addr: u32, len: usize) -> Option<usize> {
        let o = addr.checked_sub(self.scsi.base()?)? as usize;
        (o + len <= scsi::SIZE as usize).then_some(o)
    }

    /// A little-endian word of the SCSI chip's script.
    fn script_word(&mut self, addr: u32) -> u32 {
        self.read(addr, 4).swap_bytes()
    }

    /// Run the SCSI chip's script from its pointer: one instruction in
    /// single-step mode, else until one stops it. The memory is moved at
    /// once; the chip says it has stopped `SCRIPT_STEP` and a byte's time
    /// each later (`finish_script`).
    fn run_script(&mut self) {
        self.finish_script();
        let mut time = 0;
        let why = loop {
            time += SCRIPT_STEP;
            let at = self.scsi.word(scsi::DSP);
            let first = self.script_word(at);
            match scsi::Instruction::of(first) {
                scsi::Instruction::Move { bytes } => {
                    let source = self.script_word(at.wrapping_add(4));
                    let dest = self.script_word(at.wrapping_add(8));
                    self.scsi.set_word(scsi::DSP, at.wrapping_add(12));
                    let head =
                        [0, 4].map(|k| if k < bytes { self.read(source.wrapping_add(k), 4).swap_bytes() } else { 0 });
                    self.scsi.moved(scsi::Move { at: self.now, source, dest, bytes, head });
                    self.copy(source, dest, bytes);
                    time += u64::from(bytes);
                }
                scsi::Instruction::Interrupt => {
                    let data = self.script_word(at.wrapping_add(4));
                    self.scsi.set_word(scsi::DSPS, data);
                    self.scsi.set_word(scsi::DSP, at.wrapping_add(8));
                    break scsi::DSTAT_SIR;
                }
                scsi::Instruction::Unknown => {
                    self.scsi.unknown.get_or_insert((at, first));
                    break scsi::DSTAT_IID;
                }
            }
            if self.scsi.single_step() {
                break scsi::DSTAT_SSI;
            }
        };
        self.script_stop = why;
        self.script_done_at = self.now + time;
    }

    /// The running script, if there is one, stops now: the chip shows why
    /// in DSTAT and interrupts. The machine calls this at `script_done_at`.
    pub fn finish_script(&mut self) {
        if self.script_done_at != u64::MAX {
            self.script_done_at = u64::MAX;
            self.scsi.stop(self.script_stop);
        }
    }

    /// Copy memory as the SCSI chip does: through the map, so a copy to
    /// or from a device nothing is known of is logged like the CPU's.
    fn copy(&mut self, source: u32, dest: u32, bytes: u32) {
        if self.copy_at_once(source, dest, bytes) {
            return;
        }
        let step = if (source | dest | bytes) & 3 == 0 { 4 } else { 1 };
        for k in (0..bytes).step_by(step) {
            let v = self.read(source.wrapping_add(k), step);
            self.write(dest.wrapping_add(k), step, v);
        }
    }

    /// Make a copy in one go where word by word would only move the
    /// bytes: words from the RAM to one of the 3D hardware's memories
    /// that keeps what is written and does no more, nothing traced
    /// (the games' frames go this way, 60 KB of them a frame in `vf3a`).
    /// False, with nothing done, if it is not such a copy.
    fn copy_at_once(&mut self, source: u32, dest: u32, bytes: u32) -> bool {
        let (from, len) = (source as usize, bytes as usize);
        let last = dest.wrapping_add(bytes.wrapping_sub(1));
        if (source | dest | bytes) & 3 != 0
            || bytes == 0
            || self.trace_range.is_some()
            || from + len > RAM_SIZE
            || self.board.place(dest) != dest
            || self.board.place(last) != last
        {
            return false;
        }
        self.pci13.keep(dest, &self.ram[from..from + len], false)
    }

    /// The clock's register a byte or a word at `addr` is.
    fn clock_reg(&self, addr: u32, len: usize) -> Option<usize> {
        let o = addr.checked_sub(CLOCK).filter(|o| (len == 1 || len == 4) && o.is_multiple_of(4))?;
        Some(o as usize / 4).filter(|&reg| reg < clock::REGISTERS)
    }

    /// The later board's copy in one go, as `copy_at_once` makes the
    /// first's: words from the RAM to one of the 3D hardware's memories
    /// that only keeps them (not its one word, nor the pictures'),
    /// nothing traced. `srally2` sends a frame so, 2.5 million copies
    /// in 3,000 frames. False, with nothing done, for any other.
    fn run_copy_at_once(&mut self, c: &mut dma::Copy) -> bool {
        let (from, len) = (c.source as usize, 4 * c.words as usize);
        let last = c.dest.wrapping_add((len as u32).wrapping_sub(1));
        if c.words == 0
            || self.trace_range.is_some()
            || from + len > RAM_SIZE
            || self.board.place(c.dest) != c.dest
            || self.board.place(last) != last
        {
            return false;
        }
        let (words, turns) = (&self.ram[from..from + len], self.dma.turns());
        if !self.pci13.keep(c.dest, words, turns) {
            return false;
        }
        let word = |k: usize| {
            let w = words.get(4 * k..4 * k + 4).map_or(0, |w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]));
            if turns {
                w
            } else {
                w.swap_bytes()
            }
        };
        c.head = [word(0), word(1)];
        true
    }

    /// The memories of a fixed size that a state holds. (Device 13's are as
    /// long as what was written to them, and read so.)
    pub(crate) fn memories(&mut self) -> Vec<&mut Vec<u8>> {
        let mut all = vec![&mut self.ram, &mut self.ram2, self.tiles.memory_mut()];
        if let Some(net) = &mut self.net {
            all.extend([&mut net.shared, &mut net.program]);
        }
        all
    }

    /// Make a copy for the later board's device 13: words from RAM or
    /// ROM, to the 3D hardware (whose memories keep a word's bytes low
    /// first) or anywhere else on the map. The device turns each
    /// word's bytes round on the way or not, as the game set it
    /// (`dma::Device::turns`).
    fn run_copy(&mut self, mut c: dma::Copy) {
        c.at = self.now;
        if self.run_copy_at_once(&mut c) {
            return self.dma.copied(c);
        }
        // No game's copy is longer than the RAM; a wild count from a game
        // gone wrong is cut short, not a wait of minutes and 16 GB.
        if c.words > MOST_COPIED {
            eprintln!("model 3       a copy of {} words from {:08x} cut to {MOST_COPIED}", c.words, c.source);
            c.words = MOST_COPIED;
        }
        let turns = self.dma.turns();
        // Each word as the 3D hardware is to have it.
        let words: Vec<u32> = (0..c.words)
            .map(|k| self.read(c.source.wrapping_add(4 * k), 4))
            .map(|w| if turns { w } else { w.swap_bytes() })
            .collect();
        c.head = [0, 1].map(|k| words.get(k).copied().unwrap_or(0));
        let base = self.pci13.base();
        // Three words to the 3D hardware's one name a picture in the
        // model ROM, and a copy can name several, three words each
        // (`fvipers2` names four at its choice of fighter); a picture
        // sent is two copies to one address.
        let names =
            base.is_some_and(|b| c.dest == b + pci13::WORD) && !words.is_empty() && words.len().is_multiple_of(3);
        if names {
            for &[at, word, length] in words.as_chunks::<3>().0 {
                self.pci13.name_picture(at, word, length, self.roms.models());
            }
            return self.dma.copied(c);
        }
        let port = base.is_some_and(|b| c.dest == b + pci13::MEMORIES[2]);
        let (skip, short) = if port { self.dma.picture_part(&c) } else { (0, 0) };
        for (k, word) in words.into_iter().chain((0..short).map(|_| 0)).enumerate() {
            let to = c.dest.wrapping_add(skip + 4 * k as u32);
            let at_13 = base.is_some_and(|b| to.wrapping_sub(b) >> 29 == 0);
            self.write(to, 4, if at_13 || !turns { word.swap_bytes() } else { word });
        }
        self.dma.copied(c);
    }

    /// Where the program ROM starts.
    pub fn prog_base(&self) -> u32 {
        self.prog_base
    }

    /// `len` bytes of the data ROM at `offset` of its space.
    fn data_rom(&self, offset: usize, len: usize) -> Option<&[u8]> {
        let stride = self.roms.data_stride();
        // A group smaller than its place repeats through it (the lines
        // it has no use for left out: unconfirmed).
        let group = self.roms.data.get(offset / stride)?.as_ref()?;
        let o = offset % stride % group.len();
        group.get(o..o + len)
    }

    /// The memory `len` bytes at `addr` are in, if they are in one.
    fn mem(&self, addr: u32, len: usize) -> Option<&[u8]> {
        let a = addr as usize;
        if a < RAM_SIZE {
            return self.ram.get(a..a + len);
        }
        if addr >= self.prog_base {
            let o = (addr - self.prog_base) as usize;
            return self.roms.program.get(o..o + len);
        }
        if addr >= DATA_ROM {
            return self.data_rom((addr - DATA_ROM) as usize, len);
        }
        if addr >= BANK_WINDOW {
            return self.data_rom(usize::from(self.bank) * WINDOW + (addr - BANK_WINDOW) as usize, len);
        }
        let o = addr.checked_sub(RAM2)? as usize;
        self.ram2.get(o..o + len)
    }

    fn mem_mut(&mut self, addr: u32, len: usize) -> Option<&mut [u8]> {
        let a = addr as usize;
        if a < RAM_SIZE {
            let b = self.ram.get_mut(a..a + len)?;
            self.ram_dirty[a / DIRTY_PAGE] = 1;
            self.ram_dirty[(a + len.max(1) - 1) / DIRTY_PAGE] = 1;
            return Some(b);
        }
        let o = addr.checked_sub(RAM2)? as usize;
        self.ram2.get_mut(o..o + len)
    }

    fn traced(&self, addr: u32) -> bool {
        self.trace_range.is_some_and(|(lo, hi)| (lo..=hi).contains(&addr))
    }

    /// A byte of a device register, if `addr` is one that can be read.
    fn register(&self, addr: u32) -> Option<u8> {
        match addr {
            CONTROL => Some(self.control),
            BANK_REGISTER => Some(self.bank_written),
            IRQ_ENABLE => Some(self.irq_enable),
            IRQ_STATUS => Some(self.irq_sources()),
            scan::OUT => Some(if self.tap.tdo() { scan::OUT_TDO } else { 0 }),
            _ => None,
        }
    }

    /// What a device gives for `len` bytes at `addr`, if one is there.
    fn device_read(&mut self, addr: u32, len: usize) -> Option<u32> {
        // A word at one of the board's byte registers has the
        // register's byte at the top (`lostwsga` reads and writes them
        // so: the latch's bit 0 is the word's bit 24).
        if len == 4 && byte_register(addr) {
            return self.device_read(addr, 1).map(|byte| byte << 24);
        }
        if let Some(r) = self.register(addr).filter(|_| len == 1) {
            return Some(u32::from(r));
        }
        if let Some(port) = addr.checked_sub(CONTROL).filter(|_| len == 1) {
            let busy = self.eeprom_busy != 0 && self.control & CONTROL_CS != 0;
            if let Some(byte) = self.inputs.read(port, self.control, self.eeprom.dout() && !busy) {
                if port == INPUTS - CONTROL {
                    self.eeprom_busy = self.eeprom_busy.saturating_sub(1);
                }
                return Some(u32::from(byte));
            }
        }
        if let Some(status) =
            addr.checked_sub(serial::BASE).filter(|_| len == 1).and_then(|o| self.serial.read(o, self.now))
        {
            return Some(u32::from(status));
        }
        if let Some(reg) = self.dma.reg(addr, len) {
            return Some(self.dma.read(reg, len, &self.pci13));
        }
        if len == 1 && addr % 4 == 1 && self.clock_reg(addr - 1, 1).is_some() {
            return Some(u32::from(CLOCK_BATTERY_GOOD));
        }
        if let Some(reg) = self.clock_reg(addr, len) {
            // A word has the register in its top byte and the battery's
            // lines in the next.
            let digit = u32::from(self.clock.read(reg, self.now / self.second));
            return Some(if len == 4 { digit << 24 | u32::from(CLOCK_BATTERY_GOOD) << 16 } else { digit });
        }
        if let Some(reg) = self.scsi_reg(addr, len) {
            return Some((0..len).fold(0, |v, k| v << 8 | u32::from(self.scsi.read(reg + k))));
        }
        if let Some(net) = self.net.as_ref().filter(|_| netboard::NetBoard::has(addr, len)) {
            return Some(net.read(addr, len));
        }
        if let Some(status) = self.pci13.status_at(addr).filter(|_| len == 4) {
            return Some(status.swap_bytes());
        }
        if let Some(v) = self.pci13.read(addr, len).or_else(|| self.tiles.read(addr, len)) {
            return Some(v);
        }
        // The data port's four bytes are the selected register's, low
        // byte first; a read may start at any of them.
        if let Some(skip) = addr.checked_sub(PCI_DATA).filter(|&o| o as usize + len <= 4) {
            let part = |word: u32| Some(swapped(word >> (8 * skip), len));
            if let Some(reg) = self.pci_reg(scsi::PCI_DEVICE) {
                return part(self.scsi.config_read(reg));
            }
            if let Some(reg) = self.pci_reg(pci13::PCI_DEVICE) {
                // The later board has another device under that number.
                return part(match self.board {
                    Board::First => self.pci13.config_read(reg),
                    Board::Later => self.dma.config_read(reg),
                });
            }
            if self.pci_reg(BRIDGE_DEVICE) == Some(0) {
                // The later board's bridge is the next of its maker's:
                // `vs2`'s reset code goes on only if the device number
                // it reads at the later board's ports is 2 (and at the
                // first board's, 1).
                return part(match self.board {
                    Board::First => BRIDGE_ID,
                    Board::Later => BRIDGE_ID + 0x0001_0000,
                });
            }
            let (device, reg) = self.pci_target();
            self.pci_unknown.entry((device, reg, Kind::Read)).or_insert((0, 0)).0 += 1;
        }
        None
    }

    fn read(&mut self, addr: u32, len: usize) -> u32 {
        // The later board's backup memory is where its devices are.
        let placed = self.board.place(addr);
        let value = match self.mem(addr, len).or_else(|| self.mem(placed, len)) {
            Some(b) => b.iter().fold(0, |v, &x| (v << 8) | u32::from(x)),
            None if len == 4 && unscramble::Device::has(placed) => self.unscramble.read(placed),
            None => self.device_read(placed, len).unwrap_or_else(|| {
                self.unknown.note(Event { pc: self.pc, addr, kind: Kind::Read, size: len as u8, value: 0 });
                0
            }),
        };
        if self.traced(addr) {
            self.trace.note(Event { pc: self.pc, addr, kind: Kind::Read, size: len as u8, value });
        }
        value
    }

    fn write(&mut self, addr: u32, len: usize, v: u32) {
        let e = Event { pc: self.pc, addr, kind: Kind::Write, size: len as u8, value: v };
        if self.traced(addr) {
            self.trace.note(e);
        }
        let addr = self.board.place(addr);
        let (len, v) = if len == 4 && byte_register(addr) { (1, v >> 24) } else { (len, v) };
        self.over_code(addr, len);
        if let Some(mut log) = self.undo.take() {
            let was = self.mem(addr, len).unwrap_or_default();
            log.extend(was.iter().enumerate().map(|(k, x)| (addr + k as u32, *x)));
            self.undo = Some(log);
        }
        if let Some(b) = self.mem_mut(addr, len) {
            for (k, x) in b.iter_mut().enumerate() {
                *x = (v >> (8 * (len - 1 - k))) as u8;
            }
            return;
        }
        // (Past the memories: a test of an `Option` a device write.)
        if let Some(t) = self.ff_tap.as_mut().filter(|_| len == 1 && FF_PORTS.contains(&addr)) {
            // Under the address the game wrote (the later board's own).
            t.push((self.now, e.addr, v as u8));
        }
        if addr == BANK_REGISTER && len == 1 {
            // A board with the bigger chips has sixteen banks.
            let more = if self.roms.data_stride() > DATA_GROUP { !(v as u8) & 8 } else { 0 };
            self.bank = bank_of(v as u8) | more;
            self.bank_written = v as u8;
        } else if addr == IRQ_ENABLE && len == 1 {
            self.irq_enable = v as u8;
        } else if addr == VIDEO_IRQ_ACK && len == 4 {
            self.irq_status &= !(v.swap_bytes() as u8 & VIDEO_IRQS);
            self.tiles.write(addr, len, v);
        } else if self.tiles.write(addr, len, v) {
            // The 2D device keeps it.
        } else if addr == PCI_ADDRESS && len == 4 {
            self.pci_address = v.swap_bytes();
        } else if let Some(reg) = self.pci_reg(scsi::PCI_DEVICE).filter(|_| addr == PCI_DATA) {
            self.scsi.config_write(reg, len, swapped(v, len));
        } else if let Some(reg) = self.pci_reg(pci13::PCI_DEVICE).filter(|_| addr == PCI_DATA) {
            match self.board {
                Board::First => self.pci13.config_write(reg, len, swapped(v, len)),
                Board::Later => self.dma.config_write(reg, len, swapped(v, len)),
            }
        } else if let Some(reg) = self.clock_reg(addr, len) {
            self.clock.write(reg, (v >> (8 * (len - 1))) as u8, self.now / self.second);
        } else if let Some(reg) = self.dma.reg(addr, len) {
            if let Some(copy) = self.dma.write(reg, len, v, &mut self.pci13) {
                self.run_copy(copy);
            }
        } else if let Some(reg) = self.scsi_reg(addr, len) {
            let mut start = false;
            for k in 0..len {
                start |= self.scsi.write(reg + k, (v >> (8 * (len - 1 - k))) as u8);
            }
            if start {
                self.run_script();
            }
        } else if let Some(net) = self.net.as_mut().filter(|_| netboard::NetBoard::has(addr, len)) {
            net.write(addr, len, v);
        } else if addr == scan::PORT && len == 1 {
            self.tap.write_port(v as u8);
        } else if addr.checked_sub(CONTROL).is_some_and(|port| self.inputs.write(port, v as u8)) {
            // A lamp, a byte for another board, or the dials from the first.
        } else if len == 1 && addr.checked_sub(serial::BASE).is_some_and(|o| self.serial.write(o, v as u8, self.now)) {
            // The serial port keeps it or sends it.
        } else if addr == CONTROL && len == 1 {
            let clocked = v as u8 & !self.control & CONTROL_CLK != 0;
            self.control = v as u8;
            let line = |bit: u8| self.control & bit != 0;
            let writes = self.eeprom.writes;
            self.eeprom.set_lines(line(CONTROL_CS), line(CONTROL_CLK), line(CONTROL_DI));
            if self.eeprom.writes != writes {
                self.eeprom_writes += self.eeprom.writes - writes;
                self.eeprom_busy = EEPROM_BUSY;
            } else if clocked && line(CONTROL_CS) {
                self.eeprom_busy = self.eeprom_busy.saturating_sub(1);
            }
        } else if len == 4 && unscramble::Device::has(addr) {
            if self.unscramble.write(addr, v, self.pc) {
                // The block is whole: the answer, if the game keeps it
                // by the block, in its RAM or its program.
                let block = self.unscramble.block_bytes();
                let kept = |memory: &[u8], base: u32| {
                    unscramble::kept_answer(memory, &block)
                        .or_else(|| unscramble::kept_text(memory, &block))
                        .map(|(at, len)| (memory[at..at + len].to_vec(), base + at as u32))
                };
                if let Some((answer, at)) = kept(&self.ram, 0).or_else(|| kept(&self.roms.program, self.prog_base)) {
                    self.unscramble.answer_with(&answer, at);
                }
            }
        } else {
            let triggers = self.pci13.triggers;
            if !self.pci13.write(addr, len, v, self.roms.models()) {
                if (PCI_DATA..PCI_DATA + 4).contains(&addr) {
                    let (device, reg) = self.pci_target();
                    self.pci_unknown.entry((device, reg, Kind::Write)).or_insert((0, swapped(v, len))).0 += 1;
                }
                // A write to a ROM is recorded like one to nothing.
                self.unknown.note(e);
            } else if self.pci13.triggers != triggers && self.geometry_done_at == u64::MAX {
                // A trigger: the 3D hardware sets to work on the frame's
                // geometry, unless it has some in hand.
                self.geometry_done_at = self.now + GEOMETRY_TICKS * self.board.timebase_period();
            }
        }
    }

    /// A write of `len` bytes at `addr`: if it is over code translated code
    /// was made from, its page is to be looked at again before a block
    /// runs (`code_written`, which the JIT takes).
    fn over_code(&mut self, addr: u32, len: usize) {
        if (addr as usize) < RAM_SIZE {
            for word in [addr >> 2, (addr + len as u32 - 1) >> 2] {
                let page = word >> 10;
                let code = self.code_words.get(word as usize >> 6).is_some_and(|w| w >> (word & 63) & 1 != 0);
                if let Some(watched @ 1) = self.code_pages.get_mut(page as usize).filter(|_| code) {
                    *watched = 2;
                    self.code_written.push(page);
                }
            }
        }
    }

    /// Write `width` bytes (1, 2 or 4) of `value` at `addr`, big-endian as
    /// the CPU stores it, in the RAM or the second RAM (a poke: a cheat, or
    /// a research run that holds one). As a store would: translated code
    /// over it is looked at again, and run-ahead's copy sees its page
    /// written. A value already there is left alone (a cheat held over code
    /// costs no translation after the first, nor a copied page). False,
    /// and nothing written, anywhere else.
    pub fn poke(&mut self, addr: u32, value: u32, width: usize) -> bool {
        let to = (addr as usize) < RAM_SIZE || addr.checked_sub(RAM2).is_some_and(|o| (o as usize) < RAM2_SIZE);
        if !matches!(width, 1 | 2 | 4) || !to {
            return false;
        }
        let bytes = value.to_be_bytes();
        let want = &bytes[4 - width..];
        match self.mem(addr, width) {
            Some(now) if now == want => return true,
            Some(_) => {}
            None => return false,
        }
        self.over_code(addr, width);
        let b = self.mem_mut(addr, width).expect("checked");
        for (k, x) in b.iter_mut().enumerate() {
            *x = (value >> (8 * (width - 1 - k))) as u8;
        }
        true
    }

    /// The names of the cheats held (what a save state made now records).
    pub fn cheat_names(&self) -> Vec<&str> {
        self.holds.iter().map(|h| h.name.as_str()).collect()
    }

    /// Write every held cheat's value (once a frame, before it runs).
    /// Nothing with no cheat on.
    pub fn apply_holds(&mut self) {
        if self.holds.is_empty() {
            return;
        }
        let holds = self.holds.clone();
        for h in holds.iter() {
            self.poke(h.addr, h.value, h.width);
        }
    }

    /// Put back what `log` (`undo`'s) says the memory held, last first;
    /// what each byte held instead, in the log's order.
    pub fn rewind(&mut self, log: &[(u32, u8)]) -> Vec<(u32, u8)> {
        let mut now: Vec<(u32, u8)> = log.iter().map(|&(addr, _)| (addr, self.peek8(addr).unwrap_or(0))).collect();
        for &(addr, was) in log.iter().rev() {
            if let Some(b) = self.mem_mut(addr, 1) {
                b[0] = was;
            }
        }
        now.sort_unstable();
        now.dedup();
        now
    }

    /// Read without logging (a debugger's read): None where nothing is known.
    pub fn peek8(&self, addr: u32) -> Option<u8> {
        self.mem(addr, 1).map(|b| b[0])
    }

    pub fn peek32(&self, addr: u32) -> Option<u32> {
        self.mem(addr, 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

impl Bus {
    /// The CPU's own access at `addr`: one the cache does not meet
    /// takes time (a device's copies, which go through `read` and
    /// `write`, do not take the CPU's).
    fn reached(&mut self, addr: u32) {
        if (RAM_SIZE as u32..DATA_ROM).contains(&addr) {
            self.waited += self.wait;
            self.outside = true;
        }
    }
}

impl ppc::cpu::Bus for Bus {
    fn read8(&mut self, addr: u32) -> u8 {
        self.reached(addr);
        self.read(addr, 1) as u8
    }
    fn read16(&mut self, addr: u32) -> u16 {
        self.reached(addr);
        self.read(addr, 2) as u16
    }
    fn read32(&mut self, addr: u32) -> u32 {
        self.reached(addr);
        self.read(addr, 4)
    }
    fn write8(&mut self, addr: u32, v: u8) {
        self.wrote = true;
        self.reached(addr);
        self.write(addr, 1, u32::from(v));
    }
    fn write16(&mut self, addr: u32, v: u16) {
        self.wrote = true;
        self.reached(addr);
        self.write(addr, 2, u32::from(v));
    }
    fn write32(&mut self, addr: u32, v: u32) {
        self.wrote = true;
        self.reached(addr);
        self.write(addr, 4, v);
    }
    fn fetch(&self, addr: u32) -> Option<u32> {
        self.peek32(addr)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl jit::ppc::Host for Bus {
    fn begin(&mut self, pc: u32, now: u64) {
        self.pc = pc;
        self.now = now;
        self.outside = false;
    }

    fn left(&self) -> bool {
        self.outside || self.waited != 0 || !self.code_written.is_empty()
    }

    /// Code is translated from the RAM and from the program ROM (not
    /// from the data ROM, whose bank changes, nor through the later
    /// board's other addresses for anything).
    fn code(&self, addr: u32) -> jit::ppc::Code {
        if (addr as usize) < RAM_SIZE {
            jit::ppc::Code::Ram
        } else if addr >= self.prog_base {
            jit::ppc::Code::Fixed
        } else {
            jit::ppc::Code::No
        }
    }

    fn watch(&mut self, page: u32, on: bool) {
        if let Some(watched) = self.code_pages.get_mut(page as usize) {
            *watched = (*watched).max(u8::from(on)) * u8::from(on);
            if !on {
                self.forget_words(page);
            }
        }
    }

    fn code_at(&mut self, addr: u32, len: u32) {
        for word in (addr >> 2..).take(len as usize) {
            if let Some(w) = self.code_words.get_mut(word as usize >> 6) {
                *w |= 1 << (word & 63);
            }
        }
    }

    /// The RAM, the program ROM and what shows of the data ROM under
    /// it (the second RAM is not, nor the data ROM's window: reaching
    /// them takes time), unless reads are traced; not to be stored to
    /// while stores are logged to be undone.
    fn plain(&mut self) -> [Option<jit::ppc::Plain>; 3] {
        if self.trace_range.is_some() {
            return [None; 3];
        }
        let writable = self.undo.is_none();
        let dirty = self.ram_dirty.as_mut_ptr();
        let of = |addr: u32, m: &[u8], writable: bool| {
            let dirty = if writable { dirty } else { std::ptr::null_mut() };
            Some(jit::ppc::Plain { addr, len: m.len() as u32, ptr: m.as_ptr() as *mut u8, writable, dirty })
        };
        // Of the program ROM, what `reached` takes no time for.
        let skip = DATA_ROM.saturating_sub(self.prog_base) as usize;
        let rom = self.roms.program.get(skip..).and_then(|m| of(self.prog_base.max(DATA_ROM), m, false));
        // The data ROM's first bytes, from `DATA_ROM` up to the program.
        let under = self.prog_base.saturating_sub(DATA_ROM) as usize;
        let data = self.roms.data[0].as_ref().filter(|_| under != 0);
        let data = data.and_then(|m| of(DATA_ROM, &m[..under.min(m.len())], false));
        [of(0, &self.ram[..RAM_SIZE], writable), rom, data]
    }

    fn stored(&mut self) {
        self.wrote = true;
    }

    fn written(&mut self) -> Vec<u32> {
        let written = std::mem::take(&mut self.code_written);
        for &page in &written {
            self.code_pages[page as usize] = 0;
            self.forget_words(page);
        }
        written
    }

    /// As `Machine::translated` would find it at the next instruction:
    /// the time waited counted, the interrupt line as the processor
    /// has it (by the time the bus was last told and by the new time,
    /// as there), and `need` instructions before anything here changes
    /// (a script stops, the serial port is free).
    fn resume(&mut self, cpu: &mut ppc::cpu::Cpu, limit: u64, need: u64) -> Option<u64> {
        if !self.code_written.is_empty() || self.undo.is_some() {
            return None;
        }
        let after = cpu.icount + self.waited;
        let line = cpu.irq();
        if self.irq_line() != line {
            return None;
        }
        let told = std::mem::replace(&mut self.now, after);
        let changes = self.irq_line() != line;
        self.now = told;
        let limit = limit.min(self.quiet_until(after));
        if changes || after + need > limit {
            return None;
        }
        cpu.icount = after;
        self.waited = 0;
        Some(limit)
    }
}

// Save states (`save`): the memories and every device's state. The ROMs,
// the board and its settings, the logs, and what the JIT watches
// (`forget_code`, on load) stay as they are.
state::fields!(Bus {
    ram,
    ram2,
    irq_status,
    irq_enable,
    pci_address,
    pci13,
    tiles,
    scsi,
    dma,
    unscramble,
    clock,
    now,
    script_done_at,
    script_stop,
    geometry_done_at,
    tap,
    control,
    eeprom,
    eeprom_busy,
    eeprom_writes,
    inputs,
    serial,
    bank,
    bank_written,
    waited,
    wrote,
    outside,
    pc,
});

impl Bus {
    /// No word of RAM page `page` holds translated code.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn forget_words(&mut self, page: u32) {
        let first = page as usize * 16;
        if let Some(words) = self.code_words.get_mut(first..first + 16) {
            words.fill(0);
        }
    }

    /// The RAM was replaced without the bus seeing writes (a state was
    /// loaded): no page is watched for translated code any more (the
    /// JIT forgets what it made from the RAM: `jit::ppc::PpcJit::forget_ram`).
    pub(crate) fn forget_code(&mut self) {
        self.code_pages.fill(0);
        self.code_words.fill(0);
        self.code_written.clear();
        // And a copy from or into it is to take all of it.
        self.ram_dirty.fill(1);
    }

    /// Make this bus's state `src`'s, as saving `src`'s and loading it
    /// here would (for run-ahead, `crate::runahead`), but faster: the RAM
    /// and the 3D hardware's memories and sheets are copied only where
    /// either bus has written them since the last copy into this one with
    /// the same `marks` (the second RAM and the 2D device's memory, 1.2 MB,
    /// always), the rest by its state. The ROMs are shared already (the
    /// buses are of one set's `Roms`). What this bus's JIT translated from
    /// a RAM page copied is checked again before it runs (as after a
    /// write: `code_written`); the 3D device's pictures latched and its
    /// sheets' parts not yet taken are this bus's own, brought up to date
    /// (`pci13::Device::copy_from`). The logs and counts kept for reports
    /// stay this bus's.
    ///
    /// `marks` belong to this bus: they are taken afresh after a state
    /// load into either (a load marks everything written).
    pub fn copy_from(&mut self, src: &mut Bus, marks: &mut CopyMarks) {
        assert!(Arc::ptr_eq(&self.roms.program, &src.roms.program), "copy between buses of different ROMs");
        let partial = marks.id != 0
            && marks.buses == (src.uid, self.uid)
            && src.flags_taken_by == marks.id
            && self.copied_into_by == marks.id;
        if !partial {
            marks.id = next_id();
            marks.buses = (src.uid, self.uid);
        }
        let (pages, written) = (&mut self.code_pages, &mut self.code_written);
        marks.copied = copy_pages(
            &mut self.ram,
            &src.ram,
            &mut self.ram_dirty,
            &mut src.ram_dirty,
            DIRTY_PAGE,
            !partial,
            |p, q| {
                // Translated code from a page copied over is looked at again.
                for page in p..q {
                    if let Some(watched @ 1) = pages.get_mut(page) {
                        *watched = 2;
                        written.push(page as u32);
                    }
                }
            },
        );
        src.flags_taken_by = marks.id;
        self.copied_into_by = marks.id;
        self.ram2.copy_from_slice(&src.ram2);
        self.tiles.copy_from(&src.tiles);
        marks.copied += self.ram2.len() + tiles::MEMORY;
        marks.copied += self.pci13.copy_from(&mut src.pci13, partial);
        let mut w = state::Writer { buf: std::mem::take(&mut marks.rest) };
        w.buf.clear();
        src.save_small(&mut w);
        self.load_small(&mut state::Reader::new(&w.buf)).expect("a bus's own state loads");
        marks.rest = w.buf;
        self.holds = src.holds.clone();
        match (&mut self.net, &src.net) {
            (Some(net), Some(from)) => net.clone_from(from),
            (net, from) => *net = from.clone(),
        }
    }

    /// The state of everything but the memories (`copy_from`): what the
    /// save state has (`state::fields!(Bus ...)` below) but the RAMs and
    /// the 3D and 2D devices.
    fn save_small(&self, w: &mut state::Writer) {
        use state::State;
        (self.irq_status, self.irq_enable, self.pci_address).save(w);
        self.scsi.save(w);
        self.dma.save(w);
        self.unscramble.save(w);
        self.clock.save(w);
        (self.now, self.script_done_at, self.script_stop).save(w);
        self.geometry_done_at.save(w);
        self.tap.save(w);
        self.control.save(w);
        State::save(&self.eeprom, w);
        (self.eeprom_busy, self.eeprom_writes).save(w);
        self.inputs.save(w);
        self.serial.save(w);
        (self.bank, self.bank_written, self.waited).save(w);
        (self.wrote, self.outside, self.pc).save(w);
    }

    fn load_small(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        use state::State;
        let mut t = (self.irq_status, self.irq_enable, self.pci_address);
        t.load(r)?;
        (self.irq_status, self.irq_enable, self.pci_address) = t;
        self.scsi.load(r)?;
        self.dma.load(r)?;
        self.unscramble.load(r)?;
        self.clock.load(r)?;
        let mut t = (self.now, self.script_done_at, self.script_stop);
        t.load(r)?;
        (self.now, self.script_done_at, self.script_stop) = t;
        self.geometry_done_at.load(r)?;
        self.tap.load(r)?;
        self.control.load(r)?;
        State::load(&mut self.eeprom, r)?;
        let mut t = (self.eeprom_busy, self.eeprom_writes);
        t.load(r)?;
        (self.eeprom_busy, self.eeprom_writes) = t;
        self.inputs.load(r)?;
        self.serial.load(r)?;
        let mut t = (self.bank, self.bank_written, self.waited);
        t.load(r)?;
        (self.bank, self.bank_written, self.waited) = t;
        let mut t = (self.wrote, self.outside, self.pc);
        t.load(r)?;
        (self.wrote, self.outside, self.pc) = t;
        Ok(())
    }
}
