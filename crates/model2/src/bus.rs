//! Model 2B-CRX and 2C-CRX i960 address space.
//!
//! Provenance: the layout below is a working hypothesis. Treat every
//! register meaning as unverified until the game's own code confirms it
//! (docs/hw/peripherals.md marks which are).
//!
//! Memory regions are plain byte arrays. Hardware registers are modelled
//! only as far as needed for the game to make progress; every access to
//! anything that isn't plain memory is counted so the runner can report
//! what the game is waiting on.

use crate::drive::Drive;
use crate::eeprom::Eeprom;
use crate::geo::{self, Geometrizer};
use crate::gun::GunBoard;
use crate::protection;
use crate::sharc;
use crate::tgp2a::{Shared, Tgp2a};
use i960::cpu::Bus;
use mb86235::cpu::{External, Step, Tgp};
use romset::{Board, Role, RomSet};
use std::collections::{BTreeMap, VecDeque};

/// One of the player's cheats held on (shared with Model 3's board:
/// `romset::pokes::Hold`). A save made with it on records its name
/// (`save_session_parts`).
pub use romset::pokes::Hold;

/// Main CPU clock: 25 MHz.
pub const CPU_HZ: u64 = 25_000_000;
/// One video frame in CPU cycles: 656x424 total pixels at a 16 MHz pixel
/// clock gives 57.524 Hz, which matches measured captures of Model 2 boards
/// (see docs/hw/peripherals.md).
pub const FRAME_CYCLES: u64 = 434_600;
/// Cycles after the vblank at which a linked board's heartbeat bit flips
/// (`Model2Bus::link_beat`).
pub const LINK_BEAT_PHASE: u64 = FRAME_CYCLES / 32;

// IRQ controller request/enable bits.
pub const IRQ_VBLANK: u32 = 1 << 0;
pub const IRQ_TIMER0: u32 = 1 << 2;
pub const IRQ_UART: u32 = 1 << 10;

/// i960 external line driven by each request bit group.
fn irq_line(bits: u32) -> [bool; 4] {
    [bits & 0x1 != 0, bits & 0x2 != 0, bits & 0x3fc != 0, bits & 0xc00 != 0]
}

#[derive(Default, Clone, Copy)]
pub struct Access {
    pub reads: u64,
    pub writes: u64,
    pub last_write: u32,
}

struct Mem {
    data: Vec<u8>,
    writable: bool,
    /// Writes so far: a version number for caching what's derived from it.
    writes: u64,
    /// For [`Model2Bus::copy_from`]: one flag per [`DIRTY_PAGE`] bytes of
    /// a writable memory, 1 if anything wrote it since the last copy that
    /// took the flags (every write path sets it: the bus's, the JIT's
    /// inline stores through `jit::FastPage::dirty`, the direct pokes of
    /// the link and settings code, a state load). Not saved. Empty for
    /// ROM.
    dirty: Vec<u8>,
}

/// Bytes per dirty flag (`jit::DIRTY_PAGE`).
const DIRTY_PAGE: usize = 1 << DIRTY_SHIFT;
const DIRTY_SHIFT: u32 = 12;

impl Mem {
    /// Load contents and write count saved by [`Model2Bus`]'s state.
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        let len = self.data.len();
        state::State::load(&mut self.data, r)?;
        if self.data.len() != len {
            return Err(state::Error("memory size differs".into()));
        }
        self.mark_all();
        state::State::load(&mut self.writes, r)
    }
    fn save(&self, w: &mut state::Writer) {
        state::State::save(&self.data, w);
        state::State::save(&self.writes, w);
    }
    fn zeroed(size: usize) -> Self {
        Mem::from(vec![0; size], true)
    }
    fn from(data: Vec<u8>, writable: bool) -> Self {
        let dirty = if writable { vec![1; data.len().div_ceil(DIRTY_PAGE)] } else { Vec::new() };
        Mem { data, writable, writes: 0, dirty }
    }
    /// Note that the `n` bytes at `off` (or, wrapping in a mirror, the
    /// last of them) were written.
    #[inline]
    fn mark(&mut self, off: usize, n: usize) {
        let len = self.data.len();
        self.dirty[off >> DIRTY_SHIFT] = 1;
        self.dirty[((off + n - 1) % len) >> DIRTY_SHIFT] = 1;
    }
    /// Note that anything in it may have been written.
    fn mark_all(&mut self) {
        self.dirty.fill(1);
    }
}

/// Index of buffer RAM in `mems`; shared with the TGP's external bus.
const BUFFER_RAM: usize = 3;
/// The RAMs code can be copied to and run from (0x200000 and work RAM at
/// 0x500000), whose writes the JIT counts.
const CODE_RAMS: [usize; 2] = [1, 2];
/// Bytes per write counter (`jit::GEN_PAGE`).
const CODE_GEN_SHIFT: u32 = 10;
/// The original Model 2's I/O registers (`Model2Bus::m2_io`).
const M2_IO_REGS: usize = 64;
/// Indexes of palette RAM and render RAM in `mems`.
const PALETTE_RAM: usize = 6;
const RENDER_RAM: usize = 10;
/// How far the TGP may run while the i960 waits on an empty output FIFO.
const TGP_STALL_LIMIT: u64 = 2_000_000;

/// The TGP's view of its external bus.
pub struct TgpExt<'a> {
    buffer: &'a mut [u8],
    data: &'a [u32],
    /// The geometrizer's command words in buffer RAM, which a store ends
    /// (`Geometrizer::commands`).
    commands: &'a mut BTreeMap<u32, u32>,
}

impl External for TgpExt<'_> {
    #[inline]
    fn read(&mut self, addr: u32) -> u32 {
        match addr {
            0x40_0000..=0x7f_ffff => {
                let o = (addr as usize & 0x7fff) * 4;
                u32::from_le_bytes(self.buffer[o..o + 4].try_into().unwrap())
            }
            0x80_0000..=0x9f_ffff => self.data.get((addr - 0x80_0000) as usize).copied().unwrap_or(0),
            _ => 0,
        }
    }
    #[inline]
    fn write(&mut self, addr: u32, v: u32) {
        if let 0x40_0000..=0x7f_ffff = addr {
            let o = (addr as usize & 0x7fff) * 4;
            self.buffer[o..o + 4].copy_from_slice(&v.to_le_bytes());
            if !self.commands.is_empty() {
                self.commands.remove(&(o as u32));
            }
        }
    }
}

/// Region table entry: [start, end] inclusive, index into `mems`. A window
/// larger than its backing store mirrors it.
struct Map {
    start: u32,
    end: u32,
    mem: usize,
    /// Where in the memory `start` is.
    base: usize,
}

pub struct Timer {
    reload: u32,
    started_at: u64,
    running: bool,
}

/// Where `peek` shows the output registers: register N is the byte at
/// `OUTPUT_WINDOW + N`. Nothing the game addresses is there.
pub const OUTPUT_WINDOW: u32 = 0xF000_0000;

pub struct Model2Bus {
    /// The board revision (from the game's manifest): 2B has SHARCs where
    /// 2C has MB86235s, and moves the sound UART.
    pub board: Board,
    /// Where the game's sky panorama is (`Machine::sky`, `sky_ram`).
    pub(crate) sky_spec: Option<&'static romset::SkySpec>,
    /// The game's trigger flash ([`Self::shown_tiles`]).
    pub(crate) trigger_flash: Option<romset::games::trigger_flash::TriggerFlash>,
    /// Leave the trigger flash out of the picture: read by nothing but
    /// [`Self::shown_tiles`]. The player's setting, not the game's state: not in save states or hashes.
    pub hide_trigger_flash: bool,
    mems: Vec<Mem>,
    /// Index in `mems` of the first memory-test-only RAM (the rest follow).
    test_rams: usize,
    /// Index in `mems` of the first RAM kept out of save states and the
    /// state hash (2A's video-board test RAMs; the rest follow).
    unsaved_rams: usize,
    /// Model 2A: index in `mems` of its texture RAM (the luma tables follow).
    video_2a: Option<usize>,
    /// Model 2A: the TGP's data ROM on its external bus.
    tgp_rom: Vec<u32>,
    map: Vec<Map>,
    /// For each 64 KB page, 1 + the index of the map entry in it (0: none).
    pages: Vec<u8>,
    /// Current time in CPU cycles; advanced by the machine.
    pub now: u64,
    /// Video frames completed (vblanks).
    pub frames: u64,
    next_vblank: u64,
    /// Cached first cycle at which `retire_insn` may do more than pass
    /// time (see [`Model2Bus::quiet_clocks`]); valid unless `events_dirty`.
    event_at: u64,
    /// Set whenever an input of `event_at` changes.
    events_dirty: bool,
    /// Instructions recompiled code may still run before returning.
    pub budget: u64,
    /// Retires whose copro work (the 2C TGP's words, the 2B SHARC's
    /// steps) hasn't been run yet: the copro runs behind the i960 and
    /// catches up ([`Model2Bus::sync_copro`]) before anything that can see
    /// it or that it can see (`copro_lazy`).
    copro_owed: u64,
    /// The copro runs behind (2B and 2C): it touches nothing but its
    /// FIFOs, buffer RAM and its own ROMs, so it catches up exactly when
    /// the i960 goes to I/O or buffer RAM, at vblank and before a state is
    /// taken; the 2A and the original Model 2's TGP run on the i960's
    /// accesses anyway.
    copro_lazy: bool,

    pub irq_request: u32,
    pub irq_enable: u32,
    /// Lines newly asserted since the machine last looked.
    pub raised_lines: [bool; 4],
    pub timers: [Timer; 4],
    /// The TGP words the next retire runs, from the measuring model
    /// (`timing`), in place of the constant.
    pub(crate) timed: Option<u64>,
    /// What the bus adds to instructions' clocks, on a board whose timing
    /// is known (docs/hw/i960-timing-design.md).
    pub(crate) waits: Option<Waits>,
    /// The full timing model's clocks for interrupts since it last looked
    /// (`timing.rs`; `None` without it).
    pub(crate) timed_interrupts: Option<u32>,
    /// Clocks the frame bit flips after the vblank interrupt (`timing`).
    pub(crate) frame_bit_lag: i64,

    // Geometry coprocessor (MB86235) interface.
    copro_ctrl: u32,
    copro_uploading: bool,
    pub copro_program: Vec<u64>,
    copro_upload_half: Option<u32>,
    pub copro_booted: bool,
    /// The second MB86235: transforms display lists for the rasteriser.
    pub geo: Geometrizer,
    /// "textures" ROM (texture headers and point lists) as u16 words;
    /// shared, so a renderer can hold it while the machine runs on.
    pub texture_rom: std::sync::Arc<[u16]>,
    /// The geometry processor, running the uploaded program.
    pub tgp: Tgp,
    /// Model 2B's copro, a SHARC, in place of `tgp`.
    pub sharc: Option<Box<sharc::Copro>>,
    /// Model 2A's TGP interface and stand-in (`tgp2a`), in place of `tgp`.
    pub tgp2a: Option<Box<Tgp2a>>,
    /// "copro_data" ROM as 32-bit words, at TGP external address 0x800000.
    copro_data: Vec<u32>,
    /// First instruction the TGP model couldn't execute, if any.
    pub tgp_fault: Option<u32>,
    /// The last run stopped waiting for input.
    tgp_stalled: bool,
    /// `tgp` on the JIT (docs/jit.md, "Copro JITs"), when it is on.
    #[cfg(not(target_arch = "wasm32"))]
    tgp_jit: crate::copro_jit::TgpJit,
    pub copro_empty_reads: u64,
    /// Running FNV-1a hash of every value the i960 read from the copro, to
    /// compare runs.
    pub copro_result_hash: u64,
    /// Where the CPU read the copro output FIFO while it was empty (real
    /// hardware stalls there until a result arrives), by IP.
    pub copro_empty_by_ip: BTreeMap<u32, u64>,
    /// IP of the instruction being executed, set by the machine.
    pub cur_ip: u32,
    /// For the JIT (docs/jit.md): a write counter per KB of the RAMs code
    /// can run from ([`CODE_RAMS`]), bumped by every write there; empty
    /// (and not counted) unless [`Model2Bus::count_code_writes`] was called.
    code_gens: Vec<u32>,
    /// This bus's number, and for [`Model2Bus::copy_from`]: the copy
    /// (`CopyMarks::id`) that last took this bus's dirty flags as the
    /// source, and the last that made this bus the destination.
    uid: u64,
    flags_taken_by: u64,
    copied_into_by: u64,
    /// For the JIT: the plain memory its blocks reach without a call
    /// (`jit::FastPage`, docs/jit.md "Plain memory inline"), made with
    /// `code_gens` and again after a state load; empty until then.
    #[cfg(not(target_arch = "wasm32"))]
    fast: Vec<jit::FastPage>,
    pub geo_words: u64,
    /// When set, geo port writes (address, value) are recorded here.
    pub geo_trace: Option<Vec<(u32, u32)>>,
    /// Write watch (debugging; `session.watch`): see [`Watch`]. Never part
    /// of the state, and no memory or emulation changes because of it. One
    /// `Option` test on each memory write when it is `None`.
    pub watch: Option<Box<Watch>>,
    /// The catalogue's texture upload watch (`crate::texwatch`); render
    /// side only, never part of the state.
    pub tex_watch: Option<Box<crate::texwatch::TexWatch>>,
    /// Everything written to the sound link UART: (cycle, control register,
    /// byte). Data bytes are the commands for the sound boards.
    pub uart_log: Vec<(u64, bool, u8)>,
    /// The sound link UART's transmitter, for its TxRDY interrupt.
    uart: Uart,
    /// The instruction running wrote the interrupt enable register (never
    /// set between instructions, so no part of the state).
    irq_enable_written: bool,
    /// Video status bit 2 at 0x98000C. Hypothesis (from the boot code, which
    /// times how long it takes to change): toggles once per frame, or once
    /// per two frames in 30 Hz mode (`video_30hz`).
    pub frame_toggle: bool,
    /// 30 Hz mode: bit 0 of what the game wrote to 0x98000C (`vstriker`,
    /// `vcop`, `skytargt` and `desert` set it, docs/games/vstriker.md,
    /// "Frame rate"). The frame bit
    /// then toggles, and the geometrizer starts a frame, on every second
    /// vblank only. Saved with `frame_toggle` in one byte.
    pub video_30hz: bool,
    board_ctrl: u8,

    // 315-5649 I/O: inputs are active low.
    pub inputs: [u8; 4],
    /// The player's cheats that are on: values held in RAM, each written
    /// before every frame ([`Model2Bus::apply_holds`]). Players' state, not
    /// the machine's: not in a save state or its hash, but copied with the
    /// machine ([`Model2Bus::copy_from`]) so run-ahead and photo mode run
    /// the same frames.
    pub holds: std::sync::Arc<[Hold]>,
    /// The latched gear lever (`input::apply_player`, for games with a
    /// `Controls::shifter`). Players' state, not the machine's.
    pub gear: crate::input::GearLatch,
    /// Where "Next view" stands (`input::apply_player`). Players' state too.
    pub view: crate::input::ViewLatch,
    /// Where the keys have turned the analog inputs that ramp
    /// (`input::apply_player`, `romset::KeyRamp`). Players' state too.
    pub key_ramps: crate::input::KeyRamps,
    io_analog_channel: usize,
    pub analog: [u8; 8],
    /// Diagnostics, not machine state: when each analog channel was last
    /// read (CPU cycle) and the value it gave (`remodel latency`).
    pub analog_reads: [(u64, u8); 8],
    /// 315-5649 output latches, by register.
    io_latch: [u8; 16],
    pub eeprom: Eeprom,
    /// The game's controls (from its manifest): what `input` sets.
    pub controls: &'static romset::Controls,
    /// The cabinet's drive board, if the game has one: commands on I/O
    /// register 4, replies on register 3 (in place of port `inputs[2]`).
    pub drive: Option<Drive>,
    /// Diagnostics, not machine state (never saved or hashed): when a
    /// player has switched it on (`Some`), the command bytes the game
    /// writes to the drive board's register, in order, for it to read and
    /// clear each frame (force feedback, docs/force-feedback.md). Games
    /// with no drive board model send theirs here too.
    pub ff_tap: Option<Vec<u8>>,
    /// The communication board in the expansion slot at `0x1A10000`, if
    /// the game has one fitted (`model2::link`); empty slots read as all
    /// ones.
    pub link: Option<crate::link::Link>,
    /// Debugging (`REMODEL_LINK`, `docs/hw/link-board.md`): every CPU
    /// access to `0x1A00000`-`0x1A1FFFF` (shared RAM and the board's
    /// registers). Never part of the state; `None` costs a test per access.
    pub link_trace: Option<Vec<LinkHit>>,
    /// The light gun interface, for games with guns: commands on I/O
    /// registers 9 and 10, replies on 12, status on 13.
    pub gun: Option<GunBoard>,
    /// The protection device at 0x1D80000, for games whose manifest has one.
    protection: Option<Box<protection::Device>>,
    /// The original Model 2's I/O registers at 0x1C00000 (a byte each,
    /// every other byte address; docs/hw/model2.md), in place of the
    /// 315-5649's: what the game last wrote to each.
    m2_io: Option<Box<[u8; M2_IO_REGS]>>,

    /// Non-memory accesses, by word address.
    pub io_log: AccessLog,
    /// Collect `io_log` and the TGP interface's call statistics (off by
    /// default: they cost a map lookup per register access; see
    /// [`Model2Bus::set_diagnostics`]).
    diagnostics: bool,
    /// Accesses that hit nothing, by word address.
    pub unmapped: BTreeMap<u32, Access>,

    /// An idle-loop probe is watching the i960's accesses (`crate::idle`).
    probing: bool,
    probe: Probe,
}

/// What the i960 touched during an idle-loop probe ([`Model2Bus::probe_begin`]).
#[derive(Default)]
pub(crate) struct Probe {
    /// It wrote, or read something that may change before the next event.
    pub impure: bool,
    /// It read something the copro changes (buffer RAM, its output
    /// status): stable only while the copro is idle.
    pub needs_copro_idle: bool,
    /// Registers it read, for their access counts.
    pub io_reads: Vec<u32>,
}

/// Backup SRAM's contents at power-on: all ones, with the operator
/// settings the game's manifest gives (`Game::backup_ram`).
/// (On the original Model 2 they go to its I/O board's store instead.)
fn backup_ram(game: &romset::Game) -> Vec<u8> {
    let mut ram = vec![0xff; 0x4000];
    for &(at, bytes) in game.backup_ram.iter().filter(|_| game.board != Board::Model2) {
        ram[at..at + bytes.len()].copy_from_slice(bytes);
    }
    ram
}

/// The bezel surround reads a Model 2 board through its work RAMs, output
/// registers and input ports.
impl romset::signal_port::SignalPort for Model2Bus {
    fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
        let (base, bytes) =
            self.work_ram().into_iter().find(|(b, r)| addr >= *b && (addr - *b) as usize + len <= r.len())?;
        let o = (addr - base) as usize;
        Some(&bytes[o..o + len])
    }

    fn signal_output(&self, reg: usize) -> Option<u8> {
        self.output_regs().get(reg).copied()
    }

    fn signal_controls(&self) -> romset::signal_port::ControlSignals {
        let c = self.controls;
        let down =
            |name: &str| c.button(name).map_or(0.0, |b| (self.inputs[b.port as usize] & b.bit == 0) as u8 as f32);
        let gas = c.analog("gas").map(|a| {
            ((self.analog[a.channel as usize] as f32 - a.centre as f32) / a.span.max(1) as f32).clamp(0.0, 1.0)
        });
        let opt = |name: &str| c.button(name).map(|b| (self.inputs[b.port as usize] & b.bit == 0) as u8 as f32);
        let ex = romset::signal_port::extra_controls(c);
        let by_name = |n: Option<&str>| n.and_then(opt);
        romset::signal_port::ControlSignals {
            start: down("start"),
            start2: by_name(ex.start2),
            fire: ex.fire.map(by_name),
            btn: ex.btn.map(|row| row.map(by_name)),
            sel: ex.sel.map(by_name),
            coin: ex.coin.into_iter().filter_map(by_name).reduce(f32::max),
            // (Sega Rally and others have one `view` button: it is View 1.)
            view: [down("view1").max(down("view")), down("view2"), down("view3"), down("view4")],
            gas,
        }
    }
}

impl Model2Bus {
    pub fn new(roms: &RomSet) -> Self {
        let mut program = roms.program.clone();
        program.resize(0x20_0000, 0);
        let mut main_data = roms.bank(Role::MainData);
        main_data.resize(0x200_0000, 0);
        let main_data_high = roms.bank(Role::MainDataHigh);

        let mut mems = vec![
            Mem::from(program, false),
            Mem::zeroed(0x4_0000),
            Mem::zeroed(0x10_0000),
            Mem::zeroed(0x2_0000),
            Mem::zeroed(0x40),
            Mem::zeroed(0x20_0000),
            Mem::zeroed(0x2_0000),
            Mem::zeroed(0x4000),
            Mem::from(backup_ram(roms.game), true),
            Mem::from(main_data, false),
            Mem::zeroed(0x70_0000),
        ];
        let mut map = vec![
            Map { start: 0x0000_0000, end: 0x001f_ffff, mem: 0, base: 0 },
            Map { start: 0x0020_0000, end: 0x0023_ffff, mem: 1, base: 0 },
            Map { start: 0x0050_0000, end: 0x005f_ffff, mem: 2, base: 0 },
            Map { start: 0x0090_0000, end: 0x0097_ffff, mem: 3, base: 0 },
            Map { start: 0x00e0_0000, end: 0x00e0_0037, mem: 4, base: 0 },
            // Tile RAM and character RAM, 1 MB, repeating once through the
            // 2 MB window: Last Bronx's gauge routine writes its tile
            // patterns at 0x1181000 and draws them from tile 0x80
            // (docs/hw/tilemap.md).
            Map { start: 0x0100_0000, end: 0x010f_ffff, mem: 5, base: 0 },
            Map { start: 0x0110_0000, end: 0x011f_ffff, mem: 5, base: 0 },
            Map { start: 0x0180_0000, end: 0x0181_ffff, mem: 6, base: 0 },
            Map { start: 0x01a0_0000, end: 0x01a0_3fff, mem: 7, base: 0 },
            Map { start: 0x01a1_0000, end: 0x01a1_3fff, mem: 7, base: 0 },
            Map { start: 0x01d0_0000, end: 0x01d0_3fff, mem: 8, base: 0 },
            Map { start: 0x0200_0000, end: 0x03ff_ffff, mem: 9, base: 0 },
        ];
        // The original Model 2 (docs/hw/model2.md): the program ROM's
        // second 128 KB is also at 0x220000, where the code is linked to
        // run (`daytona` calls it there); 0x200000-0x21FFFF stays RAM,
        // which the boot code fills with the first 128 KB.
        if roms.game.board == Board::Model2 {
            map[1].end = 0x0021_ffff;
            map.push(Map { start: 0x0022_0000, end: 0x0023_ffff, mem: 0, base: 0x2_0000 });
        }
        // Render RAM: the two texture banks, then the luma tables. Some
        // boards have 1 MB texture banks, each repeating through its 2 MB
        // window (`Game::texture_ram_mirrored`).
        if roms.game.texture_ram_mirrored {
            for (start, base) in
                [(0x1100_0000, 0), (0x1110_0000, 0), (0x1120_0000, 0x20_0000), (0x1130_0000, 0x20_0000)]
            {
                map.push(Map { start, end: start + 0xf_ffff, mem: 10, base });
            }
            map.push(Map { start: 0x1140_0000, end: 0x116f_ffff, mem: 10, base: 0x40_0000 });
        } else {
            map.push(Map { start: 0x1100_0000, end: 0x116f_ffff, mem: 10, base: 0 });
        }
        // The second main data bank, mapped only for games with chips in
        // it (segawski, waverunr), so the others keep their memory map unchanged.
        if !main_data_high.is_empty() {
            map.push(Map { start: 0x0600_0000, end: 0x07ff_ffff, mem: mems.len(), base: 0 });
            mems.push(Mem::from(main_data_high, false));
        }
        // Model 2A's video RAM at 0x12000000 (docs/hw/model2a.md): texture
        // RAM, 8 MB of which the game fills below 0x12180000 and from
        // 0x12580000, and a small block above it.
        let mut video_2a = None;
        if roms.game.board.has_tgp_2a() {
            video_2a = Some(mems.len());
            for (start, size) in [(0x1200_0000u32, 0x80_0000usize), (0x1280_0000, 0x1_0000)] {
                map.push(Map { start, end: start + size as u32 - 1, mem: mems.len(), base: 0 });
                mems.push(Mem::zeroed(size));
            }
        }
        // The original Model 2's I/O board buffer at 0x1C00200: 128 bytes
        // the game reads and writes a byte a 16-bit word, around the
        // commands of register 0x20 (docs/hw/model2.md). Plain RAM here.
        // The game keeps its operator settings there, not in the SRAM, so
        // `Game::backup_ram` fills this store (byte N at 0x1C00200 + 2N).
        if roms.game.board == Board::Model2 {
            map.push(Map { start: 0x01c0_0200, end: 0x01c0_03ff, mem: mems.len(), base: 0 });
            let mut store = vec![0; 0x200];
            for &(at, bytes) in roms.game.backup_ram {
                for (i, &b) in bytes.iter().enumerate() {
                    store[2 * (at + i)] = b;
                }
            }
            mems.push(Mem::from(store, true));
        }
        // Two 64 KB RAMs on the video side that only the memory test uses:
        // IC55 at 0x10A00000 and IC54 at 0x10C00000 (segawski, skisuprg and
        // waverunr test them byte-wide, comparing the low four bits, with
        // render mode bit 0 set). Kept last, apart from the rest of RAM
        // in save states and the state hash, so neither changes for runs
        // that never touch them (docs/hw/geometrizer.md 1.1).
        let test_rams = mems.len();
        for start in [0x10a0_0000, 0x10c0_0000] {
            map.push(Map { start, end: start + 0xffff, mem: mems.len(), base: 0 });
            mems.push(Mem::zeroed(0x1_0000));
        }
        // 2A's video board has two more RAMs only the memory test uses:
        // IC30-33 (64 KB at 0x12810000) and IC43 (16 KB at 0x12C00000)
        // (docs/hw/model2a.md). Kept out of save states and the state
        // hash: they came after the states' layout was fixed, so a state
        // from before loads as it was, and the games write them at boot
        // and never read them outside the test.
        let unsaved_rams = mems.len();
        if roms.game.board.has_tgp_2a() {
            for (start, size) in [(0x1281_0000u32, 0x1_0000usize), (0x12c0_0000, 0x4000)] {
                map.push(Map { start, end: start + size as u32 - 1, mem: mems.len(), base: 0 });
                mems.push(Mem::zeroed(size));
            }
        }
        let mut pages = vec![0u8; 0x1_0000];
        for (i, m) in map.iter().enumerate() {
            for p in m.start >> 16..=m.end >> 16 {
                assert_eq!(pages[p as usize], 0, "two map entries share page {p:#x}");
                pages[p as usize] = i as u8 + 1;
            }
        }
        let timer = || Timer { reload: 0xfffff, started_at: 0, running: false };
        let board = roms.game.board;
        let copro_data: Vec<u32> =
            roms.bank(Role::CoproData).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        Model2Bus {
            board,
            sky_spec: None,
            trigger_flash: romset::games::trigger_flash::trigger_flash(roms.game.id),
            hide_trigger_flash: false,
            mems,
            test_rams,
            unsaved_rams,
            video_2a,
            tgp_rom: roms.bank(Role::TgpData).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect(),
            map,
            pages,
            now: 0,
            frames: 0,
            next_vblank: FRAME_CYCLES,
            event_at: 0,
            events_dirty: true,
            budget: 0,
            irq_request: 0,
            irq_enable: 0,
            raised_lines: [false; 4],
            timers: [timer(), timer(), timer(), timer()],
            timed: None,
            waits: Waits::of(board),
            timed_interrupts: None,
            frame_bit_lag: 0,
            copro_ctrl: 0,
            copro_uploading: false,
            copro_program: Vec::new(),
            copro_upload_half: None,
            copro_booted: false,
            tgp: Tgp::new(),
            sharc: (board == Board::Model2B).then(|| Box::new(sharc::Copro::with_data(&copro_data))),
            tgp2a: board.has_tgp_2a().then(|| Box::new(Tgp2a::new(copro_data.clone()))),
            copro_data,
            tgp_fault: None,
            tgp_stalled: false,
            #[cfg(not(target_arch = "wasm32"))]
            // Run two words at a time: short blocks (docs/jit.md).
            tgp_jit: crate::copro_jit::TgpJit::new("copro", 16),
            texture_rom: roms
                .bank(Role::Textures)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect::<Vec<_>>()
                .into(),
            geo: {
                let mut geo = Geometrizer::new(polygon_rom(roms), geo::Core::of(board));
                // 2A only: docs/hw/geometrizer.md section 4.7.
                geo.set_z_low(board == Board::Model2A);
                geo
            },
            copro_empty_reads: 0,
            copro_result_hash: 0xcbf2_9ce4_8422_2325,
            copro_empty_by_ip: BTreeMap::new(),
            cur_ip: 0,
            code_gens: Vec::new(),
            uid: next_id(),
            flags_taken_by: 0,
            copied_into_by: 0,
            #[cfg(not(target_arch = "wasm32"))]
            fast: Vec::new(),
            copro_owed: 0,
            copro_lazy: matches!(board, Board::Model2B | Board::Model2C),
            geo_words: 0,
            geo_trace: None,
            watch: None,
            tex_watch: None,
            uart_log: Vec::new(),
            frame_toggle: false,
            video_30hz: false,
            board_ctrl: 0,
            uart: Uart::default(),
            irq_enable_written: false,
            inputs: [0xff; 4],
            holds: Default::default(),
            gear: Default::default(),
            view: Default::default(),
            key_ramps: Default::default(),
            io_analog_channel: 0,
            analog: [0x80; 8],
            analog_reads: [(0, 0); 8],
            io_latch: [0; 16],
            eeprom: Eeprom::new(),
            controls: &roms.game.controls,
            drive: roms.game.drive_board.map(Drive::new),
            ff_tap: None,
            link: roms.game.link_board.map(crate::link::Link::new),
            link_trace: None,
            gun: roms
                .game
                .controls
                .guns
                .iter()
                .any(|g| matches!(g.source, romset::GunSource::Counters { .. }))
                .then(GunBoard::default),
            m2_io: (board == Board::Model2).then(|| Box::new([0; M2_IO_REGS])),
            protection: roms.game.protection.as_ref().map(|p| Box::new(protection::Device::new(p, &roms.program))),
            io_log: AccessLog::default(),
            diagnostics: false,
            unmapped: BTreeMap::new(),
            probing: false,
            probe: Probe::default(),
        }
    }

    #[inline]
    fn find(&self, addr: u32) -> Option<(usize, usize)> {
        let m = &self.map[self.pages[(addr >> 16) as usize].checked_sub(1)? as usize];
        if addr < m.start || addr > m.end {
            return None;
        }
        let len = self.mems[m.mem].data.len();
        let o = m.base + (addr - m.start) as usize;
        // Sizes are almost all powers of two: a mask, not a division.
        Some((m.mem, if len.is_power_of_two() { o & (len - 1) } else { o % len }))
    }

    /// Run the TGP for up to `n` words, stopping when it waits for input.
    // Called on every i960 instruction: the checks inline into the
    // recompiled program crates, the stepping doesn't.
    #[inline]
    pub fn run_tgp(&mut self, n: u64) {
        if !self.copro_booted || self.tgp_fault.is_some() {
            return;
        }
        // A stalled TGP stays stalled until its input FIFO has a word; this
        // is called on every i960 instruction, so don't step it until then.
        if self.tgp_stalled && self.tgp.fifo_in.is_empty() {
            return;
        }
        self.step_tgp(n);
    }

    #[inline(never)]
    fn step_tgp(&mut self, n: u64) {
        let mut ext =
            TgpExt { buffer: &mut self.mems[BUFFER_RAM].data, data: &self.copro_data, commands: self.geo.commands() };
        #[cfg(not(target_arch = "wasm32"))]
        let jit = self
            .tgp_jit
            .run(&mut self.tgp, &mut ext, n, &|a| (0x40_0000..=0x7f_ffff).contains(&a).then_some(a & 0x7fff));
        #[cfg(target_arch = "wasm32")]
        let jit = None;
        let r = match (jit, crate::recomp::copro(self.tgp.program_hash)) {
            (Some(r), _) => r,
            (None, Some(step)) => {
                (0..n).map(|_| step(&mut self.tgp, &mut ext)).find(|&r| r != Step::Ran).unwrap_or(Step::Ran)
            }
            (None, None) => self.tgp.run(&mut ext, n),
        };
        match r {
            Step::Unsupported(pc) => self.tgp_fault = Some(pc),
            r => self.tgp_stalled = r == Step::Stalled,
        }
    }

    /// Start processing this frame's display list (called at vblank). It
    /// runs alongside the i960; `geo.sync()` waits for it.
    pub fn run_geometrizer(&mut self) {
        self.geo.start_frame(&self.mems[BUFFER_RAM].data);
    }

    /// Everything that happens between two i960 instructions: the TGP runs,
    /// time and timers advance, vblank and interrupt lines are raised.
    /// True if this instruction ended a frame.
    #[inline]
    pub fn retire_insn(&mut self, cpu: &mut i960::cpu::Cpu, clocks: u32) -> bool {
        // The TGP runs at 20 MHz against the i960's 25 MHz: about two of its
        // words per i960 instruction at our cycles-per-instruction estimate;
        // the SHARC five steps. On 2B and 2C that is owed, run in one go
        // when it is next needed (`sync_copro`).
        match self.timed.take() {
            None => {
                if self.copro_lazy {
                    self.copro_owed += 1;
                } else {
                    self.run_copro(1);
                }
            }
            Some(words) => {
                if self.copro_lazy {
                    self.copro_owed += 1;
                } else {
                    self.run_tgp(words);
                }
            }
        }
        self.now += u64::from(clocks + self.take_waits());
        if std::mem::take(&mut self.irq_enable_written) {
            self.uart.hold(self.now + UART_IRQ_LATENCY);
            self.events_dirty = true;
        }
        self.tick_timers();
        // The UART's TxRDY pin holds request bit 10 while it's enabled: set
        // again whenever the game clears it with the transmitter ready.
        if self.irq_enable & IRQ_UART != 0 && self.irq_request & IRQ_UART == 0 && self.uart.tx_ready(self.now) {
            self.request_irq(IRQ_UART);
        }
        let vblank = self.now >= self.next_vblank;
        if vblank {
            // The geometrizer takes buffer RAM and its command words now.
            self.sync_copro();
            self.next_vblank += FRAME_CYCLES;
            self.events_dirty = true;
            self.frames += 1;
            if self.tex_watch.is_some() {
                self.watch_textures();
            }
            // In 30 Hz mode the frame bit and the geometrizer's start come
            // on every second vblank (the even ones); the vblank interrupt
            // still comes on each (*unconfirmed*).
            if !self.video_30hz || self.frames.is_multiple_of(2) {
                self.frame_toggle = !self.frame_toggle;
                self.run_geometrizer();
            }
            if self.link.as_ref().is_some_and(|l| l.fake().is_some()) {
                self.link_mirror();
            }
            self.request_irq(IRQ_VBLANK);
        }
        for line in 0..4 {
            if std::mem::take(&mut self.raised_lines[line]) {
                cpu.raise_line(line as u32);
            }
        }
        vblank
    }

    /// The texture upload watch's look at the frame that just ended.
    fn watch_textures(&mut self) {
        let mut writes = self.mems[RENDER_RAM].writes;
        if let Some(b) = self.video_2a {
            writes += self.mems[b].writes + self.mems[b + 1].writes;
        }
        if let Some(w) = self.tex_watch.as_deref_mut() {
            w.frame_end(self.frames, &self.mems[RENDER_RAM].data, writes);
        }
    }

    /// Raise IRQ request bits (only those already enabled latch).
    pub fn request_irq(&mut self, bits: u32) {
        self.events_dirty = true;
        let before = irq_line(self.irq_request);
        self.irq_request |= bits & self.irq_enable;
        let after = irq_line(self.irq_request);
        for i in 0..4 {
            if after[i] && !before[i] {
                self.raised_lines[i] = true;
            }
        }
    }

    /// Clocks the bus has held up the instruction running, to be charged
    /// once.
    #[inline]
    fn take_waits(&mut self) -> u32 {
        self.waits.as_mut().map_or(0, |w| std::mem::take(&mut w.owed))
    }

    /// An access to the 2A TGP was made: what the chip has run since keeps
    /// it busy, and a read of a result waits for it.
    fn tgp_waits(&mut self, read: bool) {
        let (Some(w), Some(t)) = (&mut self.waits, &self.tgp2a) else { return };
        let words = t.words_run();
        let new = words.saturating_sub(std::mem::replace(&mut w.words, words));
        let at = (self.now + u64::from(w.owed)) << 8;
        if new != 0 {
            w.busy = w.busy.max(at) + new * w.tgp_word;
        }
        if read {
            w.owed += (w.busy.saturating_sub(at) >> 8) as u32;
        }
    }

    fn owe_interrupt(&mut self, clocks: u32) {
        if let Some(w) = &mut self.waits {
            w.owed += clocks;
        } else if let Some(t) = &mut self.timed_interrupts {
            *t += clocks;
        }
    }

    pub(crate) fn take_timed_interrupts(&mut self) -> u64 {
        self.timed_interrupts.as_mut().map_or(0, |t| u64::from(std::mem::take(t)))
    }

    /// How many clocks from now pass with nothing happening but the copro
    /// running: no vblank, no timer expiring, no sound UART interrupt (all
    /// `retire_insn` does besides).
    pub(crate) fn quiet_clocks(&mut self) -> u64 {
        if self.irq_enable_written || self.waits.as_ref().is_some_and(|w| w.owed != 0) {
            // The next retire has the UART to hold, or an interrupt to charge.
            return 0;
        }
        if self.events_dirty {
            self.event_at = self.compute_event_at();
            self.events_dirty = false;
        }
        debug_assert_eq!(self.event_at, self.compute_event_at(), "stale event horizon");
        self.event_at.saturating_sub(self.now).saturating_sub(1)
    }

    /// The earliest cycle at which a vblank, a timer expiry or the sound
    /// UART's interrupt is due: what [`Model2Bus::quiet_clocks`] caches.
    fn compute_event_at(&self) -> u64 {
        let mut at = self.next_vblank;
        for t in self.timers.iter().filter(|t| t.running) {
            at = at.min(t.started_at + t.reload as u64);
        }
        if self.irq_enable & IRQ_UART != 0 && self.irq_request & IRQ_UART == 0 && self.uart.tx_enabled {
            at = at.min(self.uart.ready_at);
        }
        at
    }

    /// What `n` retires of the copro do: the TGP's words and the SHARC's
    /// steps, run in as few goes as that allows. Exactly `n` single
    /// retires' runs: the TGP stops early only on an empty input FIFO,
    /// which nothing fills meanwhile, and stays stalled; the SHARC as
    /// `sharc::Copro::run_calls` says.
    fn run_copro(&mut self, n: u64) {
        self.run_tgp(crate::TGP_WORDS_PER_INSN * n);
        if let Some(c) = &mut self.sharc {
            if n == 1 {
                c.run(sharc::STEPS_PER_INSN, &mut self.mems[BUFFER_RAM].data, self.geo.commands());
            } else {
                c.run_calls(n, sharc::STEPS_PER_INSN, &mut self.mems[BUFFER_RAM].data, self.geo.commands());
            }
        }
    }

    /// Run the copro on every retire instead of behind (`copro_lazy`): the
    /// schedule running behind must be indistinguishable from, for a
    /// lockstep's reference.
    pub fn run_copro_every_retire(&mut self) {
        self.sync_copro();
        self.copro_lazy = false;
        #[cfg(not(target_arch = "wasm32"))]
        if !self.fast.is_empty() {
            self.make_fast_pages();
        }
    }

    /// Run the copro work the retires so far owe it (`copro_owed`), so
    /// that it is where running it on every retire would have left it.
    #[inline]
    pub fn sync_copro(&mut self) {
        if self.copro_owed != 0 {
            self.run_copro_owed();
        }
    }

    #[inline(never)]
    fn run_copro_owed(&mut self) {
        let n = std::mem::take(&mut self.copro_owed);
        self.run_copro(n);
    }

    /// Can the copro see an i960 access to `addr`, or the access see the
    /// copro: anything but plain memory other than buffer RAM.
    #[inline]
    fn copro_sees(&self, addr: u32) -> bool {
        self.find(addr).is_none_or(|(m, _)| m == BUFFER_RAM)
    }

    /// True if the copro can't change anything the i960 reads until the
    /// i960 gives it work: no program, stopped, or waiting on its input.
    pub(crate) fn copro_idle(&mut self) -> bool {
        self.sync_copro();
        let tgp = !self.copro_booted || self.tgp_fault.is_some() || (self.tgp_stalled && self.tgp.fifo_in.is_empty());
        tgp && self.sharc.as_ref().is_none_or(|c| c.idle())
    }

    /// Retire `n` quiet instructions (within [`Model2Bus::quiet_clocks`])
    /// at once, `k` passes of an idle loop that read the registers
    /// `io_reads` each: the copro runs as far as `n` single retires take
    /// it, batched, and time moves on. The 2C TGP's batch is exact: `n`
    /// runs of a few words stop where one long one does (it stalls only
    /// on an empty input FIFO, which nothing fills meanwhile, and stays
    /// stalled), and so is the SHARC's (`sharc::Copro::run_calls`).
    pub(crate) fn idle_advance(&mut self, n: u64, k: u64, io_reads: &[u32], clocks: u64) {
        if self.copro_lazy {
            self.copro_owed += n;
        } else {
            self.run_copro(n);
        }
        self.now += clocks;
        for &a in io_reads.iter().filter(|_| self.diagnostics) {
            self.io_log.entry(a & !3).or_default().reads += k;
        }
    }

    /// Start watching the i960's accesses for an idle-loop probe.
    pub(crate) fn probe_begin(&mut self) {
        self.probe.impure = false;
        self.probe.needs_copro_idle = false;
        self.probe.io_reads.clear();
        self.probing = true;
    }

    /// Stop watching: what the probe saw. [`Model2Bus::probe_return`] gives
    /// it back, to keep its buffer.
    pub(crate) fn probe_end(&mut self) -> Probe {
        self.probing = false;
        std::mem::take(&mut self.probe)
    }

    pub(crate) fn probe_return(&mut self, p: Probe) {
        self.probe = p;
    }

    /// A read during a probe. Plain memory other than buffer RAM is
    /// written only by the i960, and a few registers change only at events
    /// (`quiet_clocks`) or by the i960's own writes; anything else may
    /// change at any time (timer counts, inputs, FIFO data) or has side
    /// effects.
    #[cold]
    #[inline(never)]
    fn probe_read(&mut self, addr: u32) {
        match self.find(addr) {
            Some((m, _)) => self.probe.needs_copro_idle |= m == BUFFER_RAM,
            None => match addr & !3 {
                // Video status (vblank), interrupt requests and enable,
                // copro control and status, board control.
                0x0098_000c | 0x00e8_0000 | 0x00e8_0004 | 0x0098_0000 | 0x0098_0014 | 0x00f8_0000 => {
                    self.probe.io_reads.push(addr)
                }
                // The copro's output FIFO empty flag.
                0x0098_0004 => {
                    self.probe.needs_copro_idle = true;
                    self.probe.io_reads.push(addr);
                }
                _ => self.probe.impure = true,
            },
        }
    }

    /// The frame bit as the i960 reads it: `frame_toggle`, unless the cost
    /// model moves its flip away from the vblank interrupt (not in 30 Hz mode).
    fn frame_bit(&self) -> bool {
        let lag = self.frame_bit_lag;
        let since = self.now as i64 - (self.next_vblank - FRAME_CYCLES) as i64;
        let other = !self.video_30hz && if lag >= 0 { since < lag } else { since >= FRAME_CYCLES as i64 + lag };
        self.frame_toggle ^ (lag != 0 && other)
    }

    /// Cycles since timer `n` was started, or -1 once it has expired.
    pub(crate) fn timer_elapsed(&self, n: usize) -> i64 {
        let t = &self.timers[n];
        if t.running {
            (self.now - t.started_at) as i64
        } else {
            -1
        }
    }

    /// Advance timers to `now`, raising their IRQs on expiry.
    #[inline]
    pub fn tick_timers(&mut self) {
        for i in 0..4 {
            let t = &mut self.timers[i];
            if t.running && self.now - t.started_at >= t.reload as u64 {
                t.running = false;
                t.reload = 0xfffff;
                self.events_dirty = true;
                self.request_irq(IRQ_TIMER0 << i);
            }
        }
    }

    /// The link board's heartbeat bit (bit 7 of `0x1A14002`): the frame
    /// number's parity, with the flip `LINK_BEAT_PHASE` cycles into the frame
    /// (emulated cycles, never wall time). Daytona's vblank handler latches
    /// the bit and its network step spins until the bit differs from the
    /// latch, so the flip has to fall after the handler's read and before the
    /// main loop's poll (docs/hw/link-board.md section 10.2).
    pub fn link_beat(&self) -> u64 {
        let into = self.now.saturating_sub(self.next_vblank.saturating_sub(FRAME_CYCLES));
        let phase = self.link.as_ref().map_or(LINK_BEAT_PHASE, |l| l.beat_phase);
        (self.frames + u64::from(into >= phase)) & 1
    }

    /// Collect the register access log and (on 2A) the TGP call
    /// statistics, which `run` reports; not machine state.
    pub fn set_diagnostics(&mut self, on: bool) {
        self.diagnostics = on;
        if let Some(t) = self.tgp2a.as_deref_mut() {
            t.diagnostics = on;
        }
    }

    #[inline]
    fn log(&mut self, addr: u32, write: Option<u32>) {
        if !self.diagnostics {
            return;
        }
        let e = self.io_log.entry(addr & !3).or_default();
        match write {
            Some(v) => {
                e.writes += 1;
                e.last_write = v;
            }
            None => e.reads += 1,
        }
    }

    /// Model 2B's registers where they differ from 2C's.
    fn io_read32_2b(&mut self, addr: u32) -> Option<u32> {
        let c = self.sharc.as_mut()?;
        Some(match addr & !3 {
            0x0088_4000..=0x0088_7fff => {
                // The i960 stalls until a result arrives: let the copro run.
                if c.fifo_out.is_empty() {
                    c.run_for_result(&mut self.mems[BUFFER_RAM].data, self.geo.commands());
                }
                pop_result(
                    &mut c.fifo_out,
                    &mut self.copro_result_hash,
                    &mut self.copro_empty_reads,
                    &mut self.copro_empty_by_ip,
                    self.cur_ip,
                )
            }
            0x0098_0004 => c.fifo_out.is_empty() as u32,
            // Copro status. indy500's T.G.P. test reads it once and calls
            // the chips IC31 (bit 1) and IC37 (bit 0) bad if their bit is
            // set. As on 2C, all ones until the programs are uploaded, then
            // 0 (*unconfirmed*: no other 2B game reads it).
            0x0098_0014 => copro_status(c.booted && self.geo.booted),
            0x008c_0000..=0x008c_03ff => c.host_read((addr - 0x008c_0000) >> 2),
            0x0084_0000..=0x0084_03ff => 0,
            // Sound UART (8251 type): status, then data, a register a word.
            // Status: transmitter ready and empty, nothing received.
            0x009c_0004 => 0x05,
            0x009c_0000 => 0,
            // 2C's UART isn't here on 2B. (The 2B program writes mode
            // bytes beside it, to 0x1C80004, which stays unmapped.)
            0x01c8_0000..=0x01c8_0003 => 0,
            _ => return None,
        })
    }

    /// Model 2B's registers where they differ from 2C's. False if `addr`
    /// isn't one.
    fn io_write32_2b(&mut self, addr: u32, v: u32) -> bool {
        let Some(c) = self.sharc.as_mut() else { return false };
        match addr & !3 {
            0x0088_4000..=0x0088_7fff if c.held => c.host_write(adsp2106x::cpu::EPB0, v),
            0x0088_4000..=0x0088_7fff => c.fifo_in.push_back(v),
            0x0088_0000..=0x0088_3fff => c.fifo_in.push_back(tag_command(v, addr)),
            0x008c_0000..=0x008c_03ff => c.host_write((addr - 0x008c_0000) >> 2, v),
            0x0084_0000..=0x0084_03ff => {
                self.geo.host_write((addr - 0x0084_0000) >> 2, v);
            }
            0x0098_0000 => {
                c.control(v & 0x8000_0000 != 0);
                self.copro_ctrl = v;
            }
            0x009c_0000 | 0x009c_0004 => {
                let control = addr & 4 != 0;
                self.uart_log.push((self.now, control, v as u8));
                self.uart.write(control, v as u8, self.now);
                self.events_dirty = true;
            }
            0x01c8_0000..=0x01c8_0003 => {}
            _ => return false,
        }
        true
    }

    /// Model 2A's registers where they differ from 2C's.
    fn io_read32_2a(&mut self, addr: u32) -> Option<u32> {
        let t = self.tgp2a.as_mut()?;
        let bus =
            &mut Shared { buffer: &mut self.mems[BUFFER_RAM].data, commands: self.geo.commands(), rom: &self.tgp_rom };
        Some(match addr & !3 {
            0x0088_4000..=0x0088_7fff => t.data_read(self.frames, self.cur_ip, bus),
            0x0098_0004 => t.output_empty() as u32,
            // As on 2C: all ones while the TGP holds no program.
            0x0098_0014 => copro_status(!t.program.is_empty()),
            _ => return None,
        })
    }

    /// Model 2A's registers where they differ from 2C's. False if `addr`
    /// isn't one.
    fn io_write32_2a(&mut self, addr: u32, v: u32) -> bool {
        let Some(t) = self.tgp2a.as_mut() else { return false };
        let bus =
            &mut Shared { buffer: &mut self.mems[BUFFER_RAM].data, commands: self.geo.commands(), rom: &self.tgp_rom };
        match addr & !3 {
            0x0088_4000..=0x0088_7fff => {
                t.data_write(addr & 0x3fff, v, self.frames, self.cur_ip, bus);
                self.tgp_waits(false);
            }
            0x0088_0000..=0x0088_3fff => {
                t.command_write(addr & 0x3fff, v, self.frames, self.cur_ip, bus);
                self.tgp_waits(false);
            }
            0x0098_0000 => {
                t.control(self.copro_ctrl, v);
                self.copro_ctrl = v;
            }
            _ => return false,
        }
        true
    }

    /// The original Model 2's I/O registers (docs/hw/model2.md): register
    /// N at 0x1C00000 + 2N, in byte lanes 0 and 2 of its word. *From
    /// `daytona`'s code:* 0-7 the analog channels (read directly, no
    /// channel select), 8, 9, 10 and 14 switch inputs (active low), 11 DIP
    /// switches (`vcop`'s; read as all off), 15 an
    /// output latch, 17 the drive board's command; 32 a command register
    /// (the game waits for it to read 0) and 33 a status (it waits for
    /// 0x40). The commands complete at once here.
    fn m2_io_reg_read(&mut self, reg: usize) -> u8 {
        let latched = self.m2_io.as_ref().map_or(0, |r| r[reg % M2_IO_REGS]);
        match reg {
            0..=7 => {
                let v = self.analog[reg];
                self.analog_reads[reg] = (self.now, v);
                v
            }
            8 => self.inputs[0],
            9 => self.inputs[1],
            10 => self.inputs[2],
            // DIP switches, active low: all off (`vcop` reads its reload
            // and enemy type from bits 7 and 6, docs/games/vcop.md).
            11 => 0xff,
            14 => self.inputs[3],
            32 => 0,
            33 => 0x40,
            _ => latched,
        }
    }

    fn io_read32_m2(&mut self, addr: u32) -> Option<u32> {
        self.m2_io.as_ref()?;
        // The light gun registers at 0x1C00100 (`vcop`, docs/hw/model2.md):
        // register N, a byte at 0x1C00100 + 2N, is gun counter N, laid out
        // as the 2C gun interface's (players' Y and X in 0-7, the "sees
        // no screen" bits in 8), but read directly.
        if let Some(g) = &self.gun {
            if (0x01c0_0100..0x01c0_0120).contains(&addr) {
                let n = ((addr & !3) - 0x01c0_0100) as usize / 2;
                return Some(g.counters[n] as u32 | (g.counters[n + 1] as u32) << 16);
            }
        }
        if !(0x01c0_0000..0x01c0_0000 + 2 * M2_IO_REGS as u32).contains(&addr) {
            return None;
        }
        let reg = ((addr & !3) - 0x01c0_0000) as usize / 2;
        Some(self.m2_io_reg_read(reg) as u32 | (self.m2_io_reg_read(reg + 1) as u32) << 16)
    }

    fn io_write32_m2(&mut self, addr: u32, v: u32, lanes: u32) -> bool {
        if self.m2_io.is_none() || !(0x01c0_0000..0x01c0_0000 + 2 * M2_IO_REGS as u32).contains(&addr) {
            return false;
        }
        let reg = ((addr & !3) - 0x01c0_0000) as usize / 2;
        for k in 0..2 {
            if lanes & (1 << (2 * k)) != 0 {
                let b = (v >> (16 * k)) as u8;
                if let Some(r) = self.m2_io.as_mut() {
                    r[reg + k] = b;
                }
                if reg + k == 17 {
                    if let Some(t) = &mut self.ff_tap {
                        t.push(b);
                    }
                    if let Some(d) = &mut self.drive {
                        d.command(b);
                    }
                }
            }
        }
        true
    }

    fn io_read32(&mut self, addr: u32) -> Option<u32> {
        if let Some(w) = &mut self.waits {
            w.owed += w.io;
        }
        let board_hit = match self.board {
            Board::Model2B => self.io_read32_2b(addr),
            Board::Model2A => {
                let v = self.io_read32_2a(addr);
                if matches!(addr, 0x0088_4000..=0x0088_7fff) {
                    self.tgp_waits(true);
                }
                v
            }
            Board::Model2 => self.io_read32_2a(addr).or_else(|| self.io_read32_m2(addr)),
            Board::Model2C | Board::Unconfirmed => None,
        };
        if let Some(v) = board_hit {
            self.log(addr, None);
            return Some(v);
        }
        let v = match addr & !3 {
            0x0080_0000..=0x0080_7fff => self.geo.port_read(addr - 0x0080_0000),
            0x0088_4000..=0x0088_7fff => {
                // The i960 stalls until a result arrives: let the TGP run.
                if self.tgp.fifo_out.is_empty() {
                    self.run_tgp(TGP_STALL_LIMIT);
                }
                pop_result(
                    &mut self.tgp.fifo_out,
                    &mut self.copro_result_hash,
                    &mut self.copro_empty_reads,
                    &mut self.copro_empty_by_ip,
                    self.cur_ip,
                )
            }
            0x0098_0000 => self.copro_ctrl,
            0x0098_0004 => self.tgp.fifo_out.is_empty() as u32,
            0x0098_000c => (self.frame_bit() as u32) << 2,
            // All ones while the copro holds no program: from reset until
            // an upload's first word, and again once a new upload starts.
            // bel uploads its program only if it reads bit 0 set at boot.
            0x0098_0014 => copro_status(!self.copro_program.is_empty()),
            0x0098_0008..=0x0098_003f => 0,
            // Board control byte set during reset; meaning unknown.
            0x00f8_0000 => self.board_ctrl as u32,
            0x00e8_0000 => self.irq_request,
            // Reads of the second word of the pair: the requests that are
            // enabled. Last Bronx's interrupt dispatcher loads the pair
            // (`ldl 0xE80000`) and services the bits of the second word
            // until none is left, so it can't be the mask it was written as
            // (docs/games/lastbrnx.md); *unconfirmed* what the
            // hardware returns. No other game reads it.
            0x00e8_0004 => self.irq_request & self.irq_enable,
            // A timer's count reads one word above where it is written:
            // timer N (written at 0xF00000 + 4N) counts at 0xF00004 + 4N.
            // Every game that reads the timers does so with `ldl` and uses
            // the second word just after writing the timer of the first:
            // `vf2` times a frame on timer 2 (`st 0xF00008` at vblank, then
            // the second word of `ldl 0xF00008`), `lastbrnx` and
            // `dynabb97` profile on timers 0 and 1 the same way
            // (docs/hw/peripherals.md). What a lone read of 0xF00000
            // returns is *unconfirmed* (no game makes one); it wraps to
            // timer 3 here.
            0x00f0_0000..=0x00f0_000f => {
                let t = &self.timers[(((addr >> 2) + 3) & 3) as usize];
                if t.running {
                    t.reload.saturating_sub((self.now - t.started_at) as u32)
                } else {
                    t.reload
                }
            }
            0x01c0_0000..=0x01c0_001f => {
                let lo = self.io_reg_read((((addr - 0x01c0_0000) >> 2) * 2) as usize) as u32;
                let hi = self.io_reg_read((((addr - 0x01c0_0000) >> 2) * 2 + 1) as usize) as u32;
                lo | (hi << 16)
            }
            // UART: status reports transmitter ready and empty, nothing received.
            0x01c8_0000..=0x01c8_0003 => 0x0005_0000,
            // Communication (link) board registers with no board fitted:
            // they read as all ones. Bit 0 of 0x1A14000 set is "no
            // communication board" to stcc's and overrev's network checks,
            // and overrev's stand-alone boot then waits for bit 7 of
            // 0x1A14002 to be set (docs/games/overrev.md).
            // On a link joined to a hub, bit 7 of 0x1A14002 flips every frame,
            // `LINK_BEAT_PHASE` cycles after the vblank (`link_beat`; daytona's network check waits on that flip, docs/hw/link-board.md section 10).
            0x01a1_4000 => self.link.as_ref().map_or(u32::MAX, |l| {
                l.status()
                    | if l.hub && (l.beat_until == 0 || self.frames < l.beat_until) {
                        (self.link_beat() as u32) << 23
                    } else {
                        0
                    }
            }),
            0x1000_0000..=0x105f_ffff => 0,
            _ => return None,
        };
        self.log(addr, None);
        Some(v)
    }

    /// 315-5649 register read. Inputs are active low. Confirmed by topskatr's EEPROM use (docs/games/topskatr.md):
    /// port A bit 0 ("control mode") routes EEPROM DO onto port B bit 5, with
    /// bits 7, 6 and 4 reading high.
    fn io_reg_read(&mut self, reg: usize) -> u8 {
        match reg {
            0 | 5 => self.io_latch[reg],
            1 if self.io_latch[0] & 1 != 0 => (self.inputs[0] & 0x0f) | 0xd0 | ((self.eeprom.dout() as u8) << 5),
            1 => self.inputs[0],
            2 => self.inputs[1],
            3 => self.drive.as_ref().map_or(self.inputs[2], Drive::reply),
            6 => self.inputs[3],
            8 => 0xff,
            12 if self.gun.is_some() => self.gun.as_ref().map_or(0, GunBoard::reply),
            13 if self.gun.is_some() => GunBoard::STATUS,
            0xf => {
                let v = self.analog[self.io_analog_channel & 7];
                self.analog_reads[self.io_analog_channel & 7] = (self.now, v);
                self.io_analog_channel = (self.io_analog_channel + 1) & 7;
                v
            }
            _ => 0,
        }
    }

    fn io_reg_write(&mut self, reg: usize, v: u8) {
        self.io_latch[reg & 15] = v;
        match reg {
            // Port A: bit 5 DI, bit 6 CS, bit 7 CLK.
            0 => self.eeprom.set_lines(v & 0x40 != 0, v & 0x80 != 0, v & 0x20 != 0),
            4 => {
                if let Some(t) = &mut self.ff_tap {
                    t.push(v);
                }
                if let Some(d) = &mut self.drive {
                    d.command(v);
                }
            }
            9 => {
                if let Some(g) = &mut self.gun {
                    g.command(v, self.io_latch[10]);
                }
            }
            0xf => self.io_analog_channel = (v & 7) as usize,
            _ => {}
        }
    }

    /// `lanes` is the byte-enable mask of the access within its word.
    fn io_write32(&mut self, addr: u32, v: u32, lanes: u32) -> bool {
        if let Some(w) = &mut self.watch {
            // The access itself, not the word it is in.
            w.note(self.now, self.frames, self.cur_ip, addr, v >> ((addr & 3) * 8), lanes.count_ones() as usize);
        }
        if let (Some(t), 0x0080_0000..=0x0080_7fff) = (self.geo_trace.as_mut(), addr) {
            t.push((addr, v));
        }
        let board_hit = match self.board {
            Board::Model2B => self.io_write32_2b(addr, v),
            Board::Model2A => self.io_write32_2a(addr, v),
            Board::Model2 => self.io_write32_2a(addr, v) || self.io_write32_m2(addr, v, lanes),
            Board::Model2C | Board::Unconfirmed => false,
        };
        if board_hit {
            self.log(addr, Some(v));
            return true;
        }
        match addr & !3 {
            0x0080_0000..=0x0080_7fff => {
                if addr >= 0x0080_4000 {
                    self.geo_words += 1;
                }
                let buffer = &mut self.mems[BUFFER_RAM].data;
                if !self.geo.port_write(addr - 0x0080_0000, v, buffer) {
                    return false;
                }
            }
            0x0088_4000..=0x0088_7fff => {
                if self.copro_uploading {
                    // Program RAM takes 64-bit words, low half first.
                    match self.copro_upload_half.take() {
                        None => self.copro_upload_half = Some(v),
                        Some(lo) => self.copro_program.push(((v as u64) << 32) | lo as u64),
                    }
                } else {
                    self.tgp.fifo_in.push_back(v);
                }
            }
            0x0088_0000..=0x0088_3fff => {
                self.tgp.fifo_in.push_back(tag_command(v, addr));
            }
            0x0098_0000 => {
                let rising = v & 0x8000_0000 != 0 && self.copro_ctrl & 0x8000_0000 == 0;
                let falling = v & 0x8000_0000 == 0 && self.copro_ctrl & 0x8000_0000 != 0;
                if rising {
                    self.copro_uploading = true;
                    self.copro_program.clear();
                }
                if falling {
                    self.copro_uploading = false;
                    self.copro_booted = true;
                    self.tgp.boot(&self.copro_program);
                    self.tgp_stalled = false;
                    #[cfg(not(target_arch = "wasm32"))]
                    self.tgp_jit.reset();
                }
                self.copro_ctrl = v;
            }
            0x0098_0008 => self.geo.control_write(v),
            // Bit 0: 30 Hz mode, on every board (`vstriker`, `vcop`, `skytargt` and `desert`
            // select it: docs/games/vstriker.md, "Frame rate").
            0x0098_000c => self.video_30hz = v & 1 != 0,
            0x0098_0004..=0x0098_003f => {}
            0x00f8_0000 => self.board_ctrl = v as u8,
            0x00e8_0000 => {
                self.irq_request &= v;
                self.events_dirty = true;
            }
            0x00e8_0004 => {
                self.irq_enable = v;
                // The TxRDY line follows an enable write a little later,
                // not within the next instruction (`retire_insn` holds it).
                self.irq_enable_written = true;
                self.events_dirty = true;
            }
            0x00f0_0000..=0x00f0_000f => {
                let t = &mut self.timers[((addr >> 2) & 3) as usize];
                t.reload = v & 0xff_ffff;
                t.started_at = self.now;
                t.running = true;
                self.events_dirty = true;
            }
            0x01c0_0000..=0x01c0_001f => {
                // Two 8-bit registers per word, in byte lanes 0 and 2.
                let reg = (((addr - 0x01c0_0000) >> 2) * 2) as usize;
                for k in 0..2 {
                    if lanes & (1 << (2 * k)) != 0 {
                        self.io_reg_write(reg + k, (v >> (16 * k)) as u8);
                    }
                }
            }
            0x01c8_0000..=0x01c8_0003 => {
                // Sound link UART: data in lane 0, mode/command in lane 2.
                for (lane, control) in [(0, false), (2, true)] {
                    if lanes & (1 << lane) != 0 {
                        let b = (v >> (8 * lane)) as u8;
                        self.uart_log.push((self.now, control, b));
                        self.uart.write(control, b, self.now);
                        self.events_dirty = true;
                    }
                }
            }
            0x1000_0000..=0x105f_ffff => {}
            _ => return false,
        }
        self.log(addr, Some(v));
        true
    }

    #[inline]
    fn mem_read(&self, addr: u32, n: usize) -> Option<u32> {
        let (m, off) = self.find(addr)?;
        let d = &self.mems[m].data;
        // In bounds (no wrap inside the access): one load.
        if let Some(b) = d.get(off..off + n) {
            return Some(match n {
                4 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                2 => u16::from_le_bytes([b[0], b[1]]) as u32,
                1 => b[0] as u32,
                _ => b.iter().enumerate().fold(0, |v, (i, &x)| v | (x as u32) << (8 * i)),
            });
        }
        let mut v = 0u32;
        for i in 0..n {
            v |= (d[(off + i) % d.len()] as u32) << (8 * i);
        }
        Some(v)
    }

    /// `n` bytes of memory at `addr`, little-endian (RAM or ROM; None where
    /// nothing is mapped). Reads nothing with side effects: `ram search` and
    /// tours look at the machine with it.
    ///
    /// The output registers are readable too, as bytes at
    /// [`OUTPUT_WINDOW`] `+ N` (register N, as [`Self::output_regs`] has it).
    pub fn peek(&self, addr: u32, n: usize) -> Option<u32> {
        if let Some(i) = addr.checked_sub(OUTPUT_WINDOW) {
            let regs = self.output_regs();
            let b = regs.get(i as usize..(i as usize).checked_add(n.min(4))?)?;
            return Some(b.iter().enumerate().fold(0u32, |v, (k, x)| v | (*x as u32) << (8 * k)));
        }
        self.mem_read(addr, n)
    }

    /// The output byte beside the drive board's command, as last written:
    /// I/O register 5 (`0x1C0000A`), or 15 on the original board, taken for
    /// the lamps (unconfirmed). `overrev` and `sgt24h` send their steering
    /// force in it too (`romset::FfProtocol::LampByte`). For the player's
    /// rumble and for reports (`remodel ff-trace`).
    pub fn lamp_latch(&self) -> u8 {
        self.m2_io.as_ref().map_or(self.io_latch[5], |r| r[15])
    }

    /// The two work RAMs as (address, bytes): 0x200000 (256 KB) and
    /// 0x500000 (1 MB), where a game keeps its variables.
    pub fn work_ram(&self) -> [(u32, &[u8]); 2] {
        [(0x20_0000, &self.mems[CODE_RAMS[0]].data[..]), (0x50_0000, &self.mems[CODE_RAMS[1]].data[..])]
    }

    /// The work RAM a game keeps its sky panorama in (`SkyLayout::Ram`), for
    /// `sky::SkySource::hold`; empty for the other games.
    pub fn sky_ram(&self) -> &[u8] {
        let Some(romset::SkySpec { sectors, layout: romset::SkyLayout::Ram { at, column, row, rows }, .. }) =
            self.sky_spec
        else {
            return &[];
        };
        let len = (sectors * 32 - 1) * column + (rows - 1) * row + 2;
        let ram = self.work_ram().into_iter().find_map(|(base, ram)| ram.get(at.checked_sub(base)? as usize..));
        ram.and_then(|r| r.get(..len)).unwrap_or(&[])
    }

    /// The output registers the game last wrote, for display only (the
    /// surround's lamp signals): the original Model 2's I/O registers
    /// 0-63 where the board has them, else the 315-5649's 16 ports.
    pub fn output_regs(&self) -> &[u8] {
        match &self.m2_io {
            Some(r) => &r[..],
            None => &self.io_latch[..],
        }
    }

    /// Write every held cheat's value (what a tour's held poke does, once a
    /// frame before it runs). Nothing with no cheat on.
    pub fn apply_holds(&mut self) {
        if self.holds.is_empty() {
            return;
        }
        let holds = self.holds.clone();
        for h in holds.iter() {
            self.poke(h.addr, h.value, h.width);
        }
    }

    /// Write `n` bytes of work RAM at `addr` (a poke: a cheat, only ever
    /// asked for by a tour or script that names it). False, and nothing
    /// written, where the address is not writable memory.
    pub fn poke(&mut self, addr: u32, v: u32, n: usize) -> bool {
        // A poke is not the program's write: a watch does not see it.
        let watch = self.watch.take();
        let done = match self.find(addr) {
            Some((m, _)) if self.mems[m].writable => self.mem_write(addr, v, n),
            _ => false,
        };
        self.watch = watch;
        done
    }

    #[inline]
    fn mem_write(&mut self, addr: u32, v: u32, n: usize) -> bool {
        let Some((m, off)) = self.find(addr) else { return false };
        if let Some(w) = &mut self.watch {
            w.note(self.now, self.frames, self.cur_ip, addr, v, n);
        }
        if !self.code_gens.is_empty() {
            self.count_code_write(m, off, n);
        }
        let mem = &mut self.mems[m];
        if mem.writable {
            mem.writes += 1;
            mem.mark(off, n);
            let len = mem.data.len();
            if let Some(b) = mem.data.get_mut(off..off + n) {
                match n {
                    4 => b.copy_from_slice(&v.to_le_bytes()),
                    2 => b.copy_from_slice(&(v as u16).to_le_bytes()),
                    _ => b.iter_mut().enumerate().for_each(|(i, x)| *x = (v >> (8 * i)) as u8),
                }
            } else {
                for i in 0..n {
                    mem.data[(off + i) % len] = (v >> (8 * i)) as u8;
                }
            }
            if let Some(v2a) = self.video_2a.filter(|&b| m == b || m == b + 1) {
                self.mirror_video_2a(m - v2a, off & !3);
            }
        }
        true
    }

    /// Model 2A's video RAM holds one 16-bit value in each 32-bit word
    /// (docs/hw/model2a.md, 3); the rasteriser reads the 2C's layout, the
    /// same values back to back, so the word at byte offset `o` of video
    /// RAM block `block` (0 texture RAM, 1 the luma tables) is kept there
    /// too. Texture RAM's banks are 4 MB apart here and 2 MB there, and a
    /// bank holds 512K words (the sheet's 1 MB): the 2 MB of 32-bit words
    /// in its window repeat (`vf2` fills only the window's upper half,
    /// words 0x80000 up; docs/hw/model2a.md, 3).
    fn mirror_video_2a(&mut self, block: usize, o: usize) {
        let b = self.video_2a.unwrap_or(0) + block;
        let w = [self.mems[b].data[o], self.mems[b].data[o + 1]];
        let k = o / 4;
        let at = if block == 0 { (k >> 20) * 0x20_0000 + (k & 0x7_ffff) * 2 } else { 0x40_0000 + k * 2 };
        let render = &mut self.mems[RENDER_RAM];
        if let Some(d) = render.data.get_mut(at..at + 2) {
            d.copy_from_slice(&w);
            render.writes += 1;
            render.mark(at, 2);
        }
    }

    /// Start counting writes to the RAMs code can run from (the JIT's
    /// check that code it translated from RAM is still there).
    pub fn count_code_writes(&mut self) {
        if self.code_gens.is_empty() {
            let len: usize = CODE_RAMS.iter().map(|&m| self.mems[m].data.len() >> CODE_GEN_SHIFT).sum();
            self.code_gens = vec![0; len];
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.make_fast_pages();
    }

    /// The JIT's view of plain memory below `jit::FAST_SPAN`: a page whose
    /// 64 KB are all one memory, in order (no wrap of a mirror inside it),
    /// is read inline; written inline too if that memory is writable and
    /// a write does nothing but store, count (`Mem::writes`) and bump its
    /// code RAM counter (`count_code_write` adds 2 for a write within one
    /// counter's KB: its first and last byte's). Not Model 2A's video RAM,
    /// whose writes are mirrored.
    #[cfg(not(target_arch = "wasm32"))]
    fn make_fast_pages(&mut self) {
        let mut fast = vec![jit::FastPage::NONE; jit::FAST_PAGES];
        for (p, e) in fast.iter_mut().enumerate() {
            let first = (p as u32) << jit::FAST_SHIFT;
            let last = first + (jit::FAST_PAGE - 1);
            let (Some((m, off)), Some((m2, off2))) = (self.find(first), self.find(last)) else { continue };
            if m != m2 || off2 != off + (jit::FAST_PAGE - 1) as usize {
                continue;
            }
            // Buffer RAM is the copro's too: an access to it must let a
            // copro that runs behind catch up first (`sync_copro`).
            if self.copro_lazy && m == BUFFER_RAM {
                continue;
            }
            let video = self.video_2a.is_some_and(|b| m == b || m == b + 1);
            let gen = self.code_gen(m, off).filter(|_| !self.code_gens.is_empty());
            let gens = self.code_gens.as_mut_ptr();
            let mem = &mut self.mems[m];
            e.data = mem.data[off..].as_mut_ptr();
            // Stores are inline only where the page's 16 flags are the
            // memory's own.
            if mem.writable && !video && off % DIRTY_PAGE == 0 {
                e.writes = &mut mem.writes;
                // SAFETY: the page's bytes are in the memory, so its
                // flags are in `dirty`.
                e.dirty = unsafe { mem.dirty.as_mut_ptr().add(off >> DIRTY_SHIFT) };
                if let Some(g) = gen {
                    // SAFETY: the counters of this page's 64 KB are in
                    // `code_gens` (`code_gen` of its first byte, the rest
                    // after it).
                    e.gen = unsafe { gens.add(g) };
                    e.gen_add = 2;
                }
            }
        }
        self.fast = fast;
    }

    /// Run the copro programs on their JITs, or not (docs/jit.md, "Copro
    /// JITs") as `c` says: `copro`, and with `copro_check` each beside its
    /// interpreter (a lockstep), translating on the workers if
    /// `background`; noting their blocks in `list` and translating those
    /// it has at once (docs/jit.md, "Hot-block list").
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_copro_jit(
        &mut self,
        c: &jit::Config,
        list: Option<&std::sync::Arc<jit::HotList>>,
    ) -> Result<(), String> {
        if let Some(t) = self.tgp2a.as_deref_mut() {
            t.set_jit(c, list)?;
        }
        // Model 2C's copro (2A's `tgp` and 2B's never run).
        if self.tgp2a.is_none() && self.sharc.is_none() {
            self.tgp_jit.set(c.copro, c, list)?;
        }
        // Model 2B's.
        if let Some(s) = self.sharc.as_deref_mut() {
            s.set_jit(c, list)?;
        }
        self.geo.set_tgp_jit(c, list)
    }

    /// The copro JITs' counters, by chip, with the runs compared in a
    /// lockstep.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn copro_jit_stats(&self) -> Vec<(&'static str, jit::CoproStats, u64)> {
        let mut v = Vec::new();
        if let Some((s, n)) = self.tgp2a.as_deref().and_then(|t| t.jit_stats()) {
            v.push(("MB86234", s, n));
        }
        if let Some(j) = &self.tgp_jit.code {
            v.push(("MB86235 copro", j.stats(), self.tgp_jit.checked));
        }
        if let Some(s) = self.sharc.as_deref() {
            if let Some(j) = &s.jit.code {
                v.push(("ADSP-21062 copro", j.stats(), s.jit.checked));
            }
        }
        if let Some((s, n)) = self.geo.tgp_jit_stats() {
            v.push(("MB86235 geometrizer", s, n));
        }
        if let Some((s, n)) = self.geo.sharc_jit_stats() {
            v.push(("ADSP-21062 geometrizer", s, n));
        }
        v
    }

    /// Move every write counter, as if all of the code RAMs had been
    /// written (after their contents were replaced directly).
    pub fn code_written_everywhere(&mut self) {
        self.code_gens.iter_mut().for_each(|g| *g = g.wrapping_add(1));
    }

    /// The write counter of byte `off` of memory `m`, if it has one.
    #[inline]
    fn code_gen(&self, m: usize, off: usize) -> Option<usize> {
        let below = if m == CODE_RAMS[1] { self.mems[CODE_RAMS[0]].data.len() >> CODE_GEN_SHIFT } else { 0 };
        CODE_RAMS.contains(&m).then_some(below + (off >> CODE_GEN_SHIFT))
    }

    #[inline]
    fn count_code_write(&mut self, m: usize, off: usize, n: usize) {
        let len = self.mems[m].data.len();
        for o in [off, (off + n - 1) % len] {
            if let Some(i) = self.code_gen(m, o) {
                self.code_gens[i] = self.code_gens[i].wrapping_add(1);
            }
        }
    }

    fn unmapped(&mut self, addr: u32, write: Option<u32>) {
        let e = self.unmapped.entry(addr & !3).or_default();
        match write {
            Some(v) => {
                e.writes += 1;
                e.last_write = v;
            }
            None => e.reads += 1,
        }
    }

    #[inline]
    fn read(&mut self, addr: u32, n: usize) -> u32 {
        let v = self.read_untraced(addr, n);
        if addr >> 17 == 0x01a0_0000 >> 17 {
            let hit = LinkHit { cycle: self.now, ip: self.cur_ip, addr, value: v, size: n as u8, write: false };
            if let Some(t) = &mut self.link_trace {
                t.push(hit);
            }
        }
        v
    }

    #[inline]
    fn read_untraced(&mut self, addr: u32, n: usize) -> u32 {
        if self.probing {
            self.probe_read(addr);
        }
        if self.copro_owed != 0 && self.copro_sees(addr) {
            self.run_copro_owed();
        }
        if let Some(v) = self.mem_read(addr, n) {
            return v;
        }
        if let Some(w) = self.io_read32(addr) {
            let shift = (addr & 3) * 8;
            let mask = if n == 4 { u32::MAX } else { (1u32 << (8 * n)) - 1 };
            return (w >> shift) & mask;
        }
        if let Some(p) = self.protection.as_mut().filter(|p| (protection::START..=p.end()).contains(&addr)) {
            let v = p.read(addr - protection::START, n);
            self.log(addr, None);
            return v;
        }
        self.unmapped(addr, None);
        0
    }

    #[inline]
    fn write(&mut self, addr: u32, v: u32, n: usize) {
        if addr >> 17 == 0x01a0_0000 >> 17 {
            let hit = LinkHit { cycle: self.now, ip: self.cur_ip, addr, value: v, size: n as u8, write: true };
            if let Some(t) = &mut self.link_trace {
                t.push(hit);
            }
        }
        if self.probing {
            self.probe.impure = true;
        }
        if self.copro_owed != 0 && self.copro_sees(addr) {
            self.run_copro_owed();
        }
        if self.mem_write(addr, v, n) {
            return;
        }
        let shift = (addr & 3) * 8;
        let shifted = v << shift;
        let lanes = ((1u32 << n) - 1) << (addr & 3);
        if self.io_write32(addr, shifted, lanes) {
            return;
        }
        if let Some(p) = self.protection.as_mut().filter(|p| (protection::START..=p.end()).contains(&addr)) {
            p.write(addr - protection::START, v, n);
            self.log(addr, Some(v));
            return;
        }
        if self.link.is_some() && addr & !3 == 0x01a1_4000 {
            self.link_register_write(addr, v);
        }
        self.unmapped(addr, Some(v));
    }

    /// A write to the link board's registers (experimental: the scripted
    /// partner of `REMODEL_LINK=fake`, `docs/hw/link-board.md`).
    fn link_register_write(&mut self, addr: u32, v: u32) {
        let frame = self.frames;
        if let Some(l) = self.link.as_mut().filter(|l| l.hub) {
            // Joined to a hub: note what the game does, the hub answers.
            match addr {
                0x01a1_4000 => {
                    l.latch = v as u8;
                    // The frame it started at is the first write of 1: a game that writes 1 again
                    // later (`skisuprg` does, a frame on) must not move it, or each machine sees its
                    // own start a frame after the others' and numbers the nodes differently.
                    let started = v & 0xff == 1;
                    if started && !l.started {
                        l.start_frame = frame;
                    }
                    l.started = started;
                }
                0x01a1_4002 => l.master = v & 0xff == 1,
                _ => {}
            }
            return;
        }
        if let (Some(l), 0x01a1_4000) = (self.link.as_mut(), addr) {
            l.latch = v as u8;
        }
        let Some((id, total)) = self.link.as_ref().and_then(crate::link::Link::fake) else { return };
        if addr == 0x01a1_4000 && v & 0xff == 1 {
            if let Some((m, off)) = self.find(0x01a1_0000) {
                let d = &mut self.mems[m].data;
                (d[off], d[off + 2], d[off + 3]) = (1, id, total);
                self.mems[m].mark_all();
            }
        }
    }

    /// Experimental partner that does what the game does (`REMODEL_LINK=
    /// fake`): at each vblank the game's own block (`0x1A12000`, 0x1C0
    /// bytes) is copied into the TOTAL receive blocks (`0x1A121C0` +
    /// 0x1C0 each), as if every node were in the same state as it.
    fn link_mirror(&mut self) {
        let Some((_, total)) = self.link.as_ref().and_then(crate::link::Link::fake) else { return };
        let Some((m, base)) = self.find(0x01a1_2000) else { return };
        let sent = self.mems[m].data[base..base + 0x1c0].to_vec();
        let frame = self.frames;
        // The last received block is the game's own, echoed at once; the
        // others come from the partner, `delay` frames late.
        let got = self.link.as_mut().and_then(|l| l.deliver(frame, &sent));
        let drop_at = self.link.as_ref().map_or(0, |l| l.drop_at);
        self.mems[m].mark_all();
        let d = &mut self.mems[m].data;
        if drop_at != 0 && frame >= drop_at {
            if let Some((m, off)) = self.find(0x01a1_0000) {
                self.mems[m].data[off] = 0;
                self.mems[m].mark_all();
            }
            return;
        }
        // The own block is the last received one (`link::source`).
        let n = total.clamp(1, 4) as usize;
        let at = base + 0x1c0 * n;
        d[at..at + 0x1c0].copy_from_slice(&sent);
        if let Some(got) = got {
            for k in 0..n - 1 {
                let at = base + 0x1c0 * (k + 1);
                d[at..at + 0x1c0].copy_from_slice(&got);
            }
        }
    }

    /// The link board's 16 KB of shared RAM from `0x1A10000`.
    pub fn link_ram(&self) -> Option<&[u8]> {
        let (m, off) = self.find(crate::link::RAM)?;
        self.mems[m].data.get(off..off + 0x4000)
    }

    /// The hub's ready byte (`0x1A10000`), ID (`0x1A10002`) and node count
    /// (`0x1A10003`); while not ready the byte reads 0.
    pub fn link_set_ready(&mut self, ready: bool, id: u8, total: u8) {
        if let Some((m, off)) = self.find(crate::link::RAM) {
            let d = &mut self.mems[m].data;
            (d[off], d[off + 2], d[off + 3]) = if ready { (1, id, total) } else { (0, d[off + 2], d[off + 3]) };
            self.mems[m].mark_all();
        }
    }

    /// Write received block `k` at `rx + block * k` of the link RAM, with
    /// the geometry of the game's `romset::LinkPlay`.
    pub fn link_rx_write_at(&mut self, rx: usize, block: usize, k: usize, data: &[u8]) {
        if let Some((m, off)) = self.find(crate::link::RAM) {
            let at = off + rx + block * k;
            if let Some(d) = self.mems[m].data.get_mut(at..at + data.len()) {
                d.copy_from_slice(data);
            }
            self.mems[m].mark_all();
        }
    }

    /// Set the original Model 2 I/O board's settings buffer (`0x1C00200`,
    /// byte N at word N) from a record: the link-run harness's per-node settings.
    pub fn io_store_load(&mut self, record: &[u8]) {
        if let Some((m, off)) = self.find(0x01c0_0200) {
            self.mems[m].mark_all();
            for (i, &b) in record.iter().enumerate() {
                if let Some(d) = self.mems[m].data.get_mut(off + 2 * i) {
                    *d = b;
                }
            }
        }
    }

    /// Load a settings image where the game keeps its settings (`store`).
    pub fn settings_load(&mut self, store: romset::SettingsStore, image: &[u8]) {
        match store {
            romset::SettingsStore::Eeprom => {
                self.eeprom.load(image);
                // An image longer than the EEPROM carries the backup SRAM's first bytes after it (`sgt24h`).
                if let Some(sram) = image.get(romset::EEPROM_BYTES..) {
                    let n = sram.len().min(self.mems[8].data.len());
                    self.mems[8].data[..n].copy_from_slice(&sram[..n]);
                    self.mems[8].mark_all();
                }
            }
            romset::SettingsStore::IoBoard => self.io_store_load(image),
            romset::SettingsStore::BackupRam => {
                self.mems[8].data[..image.len()].copy_from_slice(image);
                self.mems[8].mark_all();
            }
            // Not a Model 2 store.
            romset::SettingsStore::Model3Kept | romset::SettingsStore::Model3Backup => {}
        }
    }

    /// The settings store as an image of `n` bytes (what a game saved).
    pub fn settings_dump(&self, store: romset::SettingsStore, n: usize) -> Vec<u8> {
        match store {
            romset::SettingsStore::Eeprom => self.eeprom.save(),
            romset::SettingsStore::IoBoard => self.io_store_dump(n),
            romset::SettingsStore::BackupRam => self.mems[8].data[..n].to_vec(),
            romset::SettingsStore::Model3Kept | romset::SettingsStore::Model3Backup => Vec::new(),
        }
    }

    /// The I/O board's settings buffer as a record of `n` bytes.
    pub fn io_store_dump(&self, n: usize) -> Vec<u8> {
        match self.find(0x01c0_0200) {
            Some((m, off)) => (0..n).map(|i| self.mems[m].data.get(off + 2 * i).copied().unwrap_or(0)).collect(),
            None => vec![],
        }
    }

    /// The whole memory `addr` falls in (diagnostics: dumping a region).
    pub fn memory_at(&self, addr: u32) -> Option<&[u8]> {
        self.find(addr).map(|(m, _)| self.mems[m].data.as_slice())
    }

    /// Backup SRAM at 0x01D00000.
    pub fn backup_ram(&self) -> &[u8] {
        &self.mems[8].data
    }

    /// Tile RAM, character RAM and tilemap registers: 0x01000000-0x011FFFFF.
    pub fn tile_ram(&self) -> &[u8] {
        &self.mems[5].data
    }

    /// Whether this frame is a light-gun game's trigger flash: plane A's window
    /// mask all 1, and the game's own counter as it is in that frame
    /// (`romset::games::trigger_flash`). Never for a game without one.
    pub fn trigger_flash_showing(&self) -> bool {
        use romset::games::trigger_flash::TriggerFlash;
        self.trigger_flash.is_some_and(|f| {
            self.mem_read(f.counter, f.bytes) == Some(TriggerFlash::SHOWING)
                && self.tile_ram()[crate::video::MASK_A].iter().all(|&b| b == 0xff)
        })
    }

    /// Tile RAM as the renderers are to draw it: [`Self::tile_ram`], except
    /// that with [`Self::hide_trigger_flash`] a flash's frame has plane A's
    /// window mask as in the frames around it, all 0. So the scene and the
    /// HUD show, which the game drew under the flash.
    pub fn shown_tiles(&self) -> std::borrow::Cow<'_, [u8]> {
        if !self.hide_trigger_flash || !self.trigger_flash_showing() {
            return self.tile_ram().into();
        }
        let mut tiles = self.tile_ram().to_vec();
        tiles[crate::video::MASK_A].fill(0);
        tiles.into()
    }

    /// Buffer RAM shared with the geometrizer and TGP: 0x00900000-0x0091FFFF.
    pub fn buffer_ram(&self) -> &[u8] {
        &self.mems[BUFFER_RAM].data
    }

    /// 3D screen offsets from the H/V sync registers (0x01040000 and
    /// 0x01060000): (84 + H, 130 + V), per docs/hw/geometrizer.md 4.4.
    pub fn sync_offsets(&self) -> (f32, f32) {
        let t = &self.mems[5].data;
        let h = i16::from_le_bytes([t[0x4_0000], t[0x4_0001]]) as f32;
        let v = i16::from_le_bytes([t[0x6_0000], t[0x6_0001]]) as f32;
        (84.0 + h, 130.0 + v)
    }

    /// Tile RAM's write counter (a version number: the catalogue's
    /// measure of how much of the 2D layer the game rewrote).
    pub fn tile_ram_writes(&self) -> u64 {
        self.mems[5].writes
    }

    /// The main data ROM (0x02000000), where the game's own art and data
    /// are copied from.
    pub fn data_rom(&self) -> &[u8] {
        &self.mems[9].data
    }

    /// Render RAM from 0x11000000: texture banks, luma tables, framebuffers.
    pub fn render_ram(&self) -> &[u8] {
        &self.mems[10].data
    }

    /// Palette and colour tables: 0x01800000-0x0181FFFF.
    pub fn palette_ram(&self) -> &[u8] {
        &self.mems[6].data
    }

    /// The level (0-255) the display shows as black: on the original Model
    /// 2 the pedestal its games build their colour tables on
    /// ([`crate::video::black_pedestal`]), else 0. Renderers apply it to
    /// the finished frame ([`crate::video::lift_black`]).
    pub fn black_level(&self) -> f32 {
        if self.board != Board::Model2 {
            return 0.0;
        }
        crate::video::black_pedestal(self.palette_ram()).unwrap_or(0.0)
    }

    /// Versions of render RAM and palette RAM: they change whenever the
    /// memory does, so a renderer can skip re-uploading it.
    pub fn video_ram_versions(&self) -> (u64, u64) {
        (self.mems[RENDER_RAM].writes, self.mems[PALETTE_RAM].writes)
    }

    /// Hashes of the writable RAM apart from buffer RAM (the game's own
    /// state), and of buffer RAM (the display list), for comparing two runs
    /// frame by frame (`remodel latency`).
    pub fn ram_hashes(&self) -> (u64, u64) {
        let (mut ram, mut buffer) = (Fnv(0xcbf2_9ce4_8422_2325), Fnv(0xcbf2_9ce4_8422_2325));
        for (i, m) in self.mems[..self.test_rams].iter().enumerate().filter(|(_, m)| m.writable) {
            let h = if i == BUFFER_RAM { &mut buffer } else { &mut ram };
            m.data.chunks(8).for_each(|c| h.word(c.iter().fold(0, |a, &b| a << 8 | b as u64)));
        }
        (ram.0, buffer.0)
    }

    /// Hash of all RAM, the last raster stream and the copro results. Two
    /// runs with the same inputs must agree; used to check that speed-ups
    /// and the recompiler don't change behaviour.
    pub fn state_hash(&mut self) -> u64 {
        self.sync_copro();
        self.geo.sync();
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        let (core, test) = self.mems[..self.unsaved_rams].split_at(self.test_rams);
        for m in core.iter().filter(|m| m.writable).chain(test.iter().filter(|m| m.writes > 0)) {
            m.data.chunks(8).for_each(|c| h.word(c.iter().fold(0, |a, &b| a << 8 | b as u64)));
        }
        self.geo.engine().stream.iter().for_each(|&w| h.word(w as u64));
        h.word(self.copro_result_hash);
        h.0
    }
}

/// The polygon ROM as the geometrizer reads it (u32 words).
pub fn polygon_rom(roms: &RomSet) -> Vec<u32> {
    roms.bank(Role::Polygons).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect()
}

/// The JIT's view of writes to code (docs/jit.md).
#[cfg(not(target_arch = "wasm32"))]
impl jit::JitHost for Model2Bus {
    fn code_generations(&self) -> &[u32] {
        &self.code_gens
    }
    fn code_generation_index(&self, addr: u32) -> Option<usize> {
        let (m, off) = self.find(addr)?;
        self.code_gen(m, off)
    }
    /// Not while an idle-loop probe or a write watch looks at accesses.
    #[inline]
    fn fast_pages(&mut self) -> *const jit::FastPage {
        if self.fast.is_empty() || self.probing || self.watch.is_some() || self.link_trace.is_some() {
            jit::no_fast_pages()
        } else {
            self.fast.as_ptr()
        }
    }
    /// Quiet: the copro does nothing when run (no program, stopped, or
    /// waiting on its input), no interrupt line was raised for the next
    /// retire to pass on, no event is due (`quiet_clocks`), and the
    /// budget lasts.
    #[inline]
    fn quiet(&mut self) -> u64 {
        if (!self.copro_lazy && !self.copro_idle()) || self.raised_lines.iter().any(|&l| l) {
            return 0;
        }
        // (An instruction takes a clock or more, so no more of them than
        // clocks: the budget lasts.)
        self.quiet_clocks().min(self.budget.saturating_sub(1))
    }
    /// What that many `retire`s do then: time passes, the budget goes
    /// down, and a copro that runs behind is owed their work.
    #[inline]
    fn take_waits(&mut self) -> u32 {
        Model2Bus::take_waits(self)
    }
    #[inline]
    fn retire_quiet(&mut self, _cpu: &mut i960::cpu::Cpu, clocks: u64, n: u64) {
        if self.copro_lazy {
            self.copro_owed += n;
        }
        self.now += clocks;
        self.budget -= n;
    }
}

/// Recompiled code returns at the end of each frame and when its budget
/// runs out.
impl i960::cpu::Host for Model2Bus {
    #[inline(always)]
    fn at(&mut self, ip: u32) {
        self.cur_ip = ip;
    }
    // Inline into the recompiled program crates, as it was when they were
    // compiled into this one.
    #[inline]
    fn retire(&mut self, cpu: &mut i960::cpu::Cpu, clocks: u32) -> bool {
        let vblank = self.retire_insn(cpu, clocks);
        self.budget -= 1;
        !vblank && self.budget > 0
    }
}

impl Bus for Model2Bus {
    fn interrupt_taken(&mut self, interrupted: bool) {
        self.owe_interrupt(i960::cost::interrupt_entry(interrupted));
    }

    fn interrupt_returned(&mut self) {
        self.owe_interrupt(i960::cost::INTERRUPT_RETURN);
    }

    #[inline]
    fn read8(&mut self, a: u32) -> u8 {
        self.read(a, 1) as u8
    }
    #[inline]
    fn read16(&mut self, a: u32) -> u16 {
        self.read(a, 2) as u16
    }
    #[inline]
    fn read32(&mut self, a: u32) -> u32 {
        self.read(a, 4)
    }
    #[inline]
    fn write8(&mut self, a: u32, v: u8) {
        self.write(a, v as u32, 1)
    }
    #[inline]
    fn write16(&mut self, a: u32, v: u16) {
        self.write(a, v as u32, 2)
    }
    #[inline]
    fn write32(&mut self, a: u32, v: u32) {
        self.write(a, v, 4)
    }
    fn fetch(&self, a: u32) -> Option<u32> {
        self.mem_read(a, 4)
    }
    fn is_rom(&self, a: u32) -> bool {
        a < 0x20_0000
    }
}

/// Access counts by address, with a cheap hash (logged on every I/O access).
pub type AccessLog = std::collections::HashMap<u32, Access, std::hash::BuildHasherDefault<AddrHasher>>;

#[derive(Default)]
pub struct AddrHasher(u64);

impl std::hash::Hasher for AddrHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.0 = (self.0 << 8 | b as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// One CPU access to the link board's range (`Model2Bus::link_trace`).
#[derive(Clone, Copy, Debug)]
pub struct LinkHit {
    pub cycle: u64,
    pub ip: u32,
    pub addr: u32,
    pub value: u32,
    pub size: u8,
    pub write: bool,
}

/// A watched write: (cycle, ip, address, value, size in bytes).
pub type WatchHit = (u64, u32, u32, u32, usize, u64);

/// A write watch: the address ranges to watch (`[start, end)`), and the
/// (cycle, ip, address, value, size, frame) of every write (memory or I/O,
/// where the value is the whole word on the bus) that touches one, up to `cap` of them (`dropped` counts the rest). The frame
/// is the one being run: the machine's frame counter when the write
/// happened. `ip` is the i960 instruction that wrote (the block's start on
/// recompiled code that does not report it).
#[derive(Clone, Debug, Default)]
pub struct Watch {
    pub ranges: Vec<(u32, u32)>,
    pub hits: Vec<WatchHit>,
    pub cap: usize,
    pub dropped: u64,
}

impl Watch {
    /// The 32-bit word at `addr` (what `REMODEL_WATCH` watches), unbounded.
    pub fn word(addr: u32) -> Watch {
        Watch { ranges: vec![(addr & !3, (addr & !3).wrapping_add(4))], hits: Vec::new(), cap: usize::MAX, dropped: 0 }
    }

    #[inline]
    fn note(&mut self, now: u64, frame: u64, ip: u32, addr: u32, v: u32, n: usize) {
        let end = addr.wrapping_add(n as u32);
        if self.ranges.iter().any(|&(a, b)| addr < b && end > a) {
            if self.hits.len() < self.cap {
                self.hits.push((now, ip, addr, v, n, frame));
            } else {
                self.dropped += 1;
            }
        }
    }
}

struct Fnv(u64);

impl Fnv {
    fn word(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3);
    }
}

// Save states: writable memory (with its write counts), time, interrupts,
// timers, the copro and its upload state, the geometrizer, I/O and the
// EEPROM. ROMs, the memory map and diagnostics stay as they are.
impl state::State for Model2Bus {
    fn save(&self, w: &mut state::Writer) {
        self.save_parts(w, Parts::All);
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.load_parts(r, Parts::All)
    }
}

/// What [`Model2Bus::save_parts`] covers: the whole state, or all of it
/// but memory, the copro and the geometrizer's engine (which
/// [`Model2Bus::copy_from`] copies directly).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parts {
    All,
    Small,
}

/// A number no other has had (for buses and copies).
fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Whether [`Model2Bus::copy_from`] checks each copy against a full one
/// (always in a debug build; in a release build with `REMODEL_VERIFY_COPY`
/// set).
fn verify_copies() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(debug_assertions) || *ON.get_or_init(|| std::env::var_os("REMODEL_VERIFY_COPY").is_some())
}

/// What the bus adds to the i960's clocks (docs/hw/i960-timing-design.md).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waits {
    /// Clocks of an I/O register read; a TGP word's, in 1/256.
    pub io: u32,
    pub tgp_word: u64,
    /// When the TGP is done, in 1/256 clocks, and the words counted so far.
    pub busy: u64,
    pub words: u64,
    /// Clocks the instruction running has waited.
    pub owed: u32,
}

/// How `board`'s i960 is charged (docs/hw/i960-timing-design.md): worked out
/// for Model 2A, wait states of 5 and then 4 clocks for the ROM, 2 and then 1
/// for RAM; three clocks an instruction on the others.
pub fn costs_of(board: Board) -> i960::cost::Costs {
    match board {
        // A line is four words: address, five more clocks, recovery.
        Board::Model2A => i960::cost::Costs { flat: 0, rom_miss: 23, ram_miss: 11, load: 7 },
        _ => i960::cost::Costs::FLAT,
    }
}

impl Waits {
    fn of(board: Board) -> Option<Waits> {
        // 25 MHz against 16 million TGP words a second.
        (board == Board::Model2A).then_some(Waits { io: 4, tgp_word: (25 << 8) / 16, busy: 0, words: 0, owed: 0 })
    }
}

/// What the last [`Model2Bus::copy_from`] into a bus did, so the next can
/// copy only the pages either side has written since (the dirty flags of
/// its memories, [`Mem::dirty`]); and a buffer kept for the rest of the
/// state.
#[derive(Default)]
pub struct CopyMarks {
    /// Zero until the first copy, then this one's number; with the buses'
    /// (`Model2Bus::uid`) that copy was between. A copy is partial only
    /// if nothing else has taken the source's flags or copied into the
    /// destination since (they hold this number).
    id: u64,
    buses: (u64, u64),
    rest: Vec<u8>,
    /// For the CPU's state (`Machine::copy_from`).
    pub(crate) cpu: Vec<u8>,
    /// Bytes of memory the last copy moved (diagnostics).
    pub copied: usize,
}

/// A command word written through the 0x880000 window with its function
/// number (the address bits 11 to 4) merged into bits 30 to 23.
fn tag_command(v: u32, addr: u32) -> u32 {
    (v & 0x800f_ffff) | (((addr >> 4) & 0xff) << 23)
}

/// The copro status register: all ones until its programs are uploaded,
/// then 0.
fn copro_status(ready: bool) -> u32 {
    if ready {
        0
    } else {
        u32::MAX
    }
}

/// A read of the copro's output FIFO (the caller has run the copro if it
/// was empty): the next result, folded into the result hash; an empty read
/// is counted, in total and by the i960 instruction that made it, and
/// reads 0.
fn pop_result(
    fifo: &mut VecDeque<u32>,
    hash: &mut u64,
    empty_reads: &mut u64,
    empty_by_ip: &mut BTreeMap<u32, u64>,
    ip: u32,
) -> u32 {
    match fifo.pop_front() {
        Some(v) => {
            *hash = (*hash ^ v as u64).wrapping_mul(0x100_0000_01b3);
            v
        }
        None => {
            *empty_reads += 1;
            *empty_by_ip.entry(ip).or_default() += 1;
            0
        }
    }
}

/// `$save` when expanding for saving, `$load` for loading.
macro_rules! pick {
    (save, $save:block, $load:block) => {
        $save
    };
    (load, $save:block, $load:block) => {
        $load
    };
}

/// Fields that are always there, saved or loaded in the order listed.
macro_rules! plain {
    (save, $bus:ident, $io:ident; $($f:ident),+) => {
        $(state::State::save(&$bus.$f, $io);)+
    };
    (load, $bus:ident, $io:ident; $($f:ident),+) => {
        $(state::State::load(&mut $bus.$f, $io)?;)+
    };
}

/// Parts only some boards and games have: saved and loaded where there.
macro_rules! present {
    (save, $bus:ident, $io:ident; $f:ident) => {
        if let Some(x) = &$bus.$f {
            x.save($io);
        }
    };
    (load, $bus:ident, $io:ident; $f:ident) => {
        if let Some(x) = &mut $bus.$f {
            x.load($io)?;
        }
    };
}

/// The RAMs `$range` of `mems` covers (only the writable ones if `$writable`).
macro_rules! mems {
    (save, $bus:ident, $io:ident; $range:expr, $writable:expr) => {
        for m in $bus.mems[$range].iter().filter(|m| !$writable || m.writable) {
            m.save($io);
        }
    };
    (load, $bus:ident, $io:ident; $range:expr, $writable:expr) => {
        for m in $bus.mems[$range].iter_mut().filter(|m| !$writable || m.writable) {
            m.load($io)?;
        }
    };
}

/// What a bus saves and loads, in one list so that the two can't drift
/// apart (`save_parts` and `load_parts` expand it as `save` and `load`).
/// `$all` is false for [`Parts::Small`]. The order is the state's layout
/// (`STATE_FORMAT`): new parts go last.
macro_rules! bus_state {
    ($m:ident, $bus:ident, $io:ident, $all:ident) => {
        // The RAMs the games' memory tests don't touch.
        if $all {
            mems!($m, $bus, $io; ..$bus.test_rams, true);
        }
        pick!($m,
            { [$bus.now, $bus.frames, $bus.next_vblank].save($io); },
            {
                let mut t = [0u64; 3];
                t.load($io)?;
                [$bus.now, $bus.frames, $bus.next_vblank] = t;
                $bus.events_dirty = true;
            });
        plain!($m, $bus, $io; irq_request, irq_enable, raised_lines, timers, copro_ctrl, copro_uploading,
            copro_program, copro_upload_half, copro_booted);
        pick!($m,
            { if $all { $bus.geo.save($io); } else { $bus.geo.save_front($io); } },
            { if $all { $bus.geo.load($io)?; } else { $bus.geo.load_front($io)?; } });
        if $all {
            plain!($m, $bus, $io; tgp);
        }
        plain!($m, $bus, $io; tgp_fault, tgp_stalled, copro_result_hash, uart_log);
        pick!($m,
            { (($bus.frame_toggle as u8) | ($bus.video_30hz as u8) << 1).save($io); },
            {
                let mut video = 0u8;
                video.load($io)?;
                ($bus.frame_toggle, $bus.video_30hz) = (video & 1 != 0, video & 2 != 0);
            });
        plain!($m, $bus, $io; board_ctrl, inputs, io_analog_channel, analog, io_latch, eeprom);
        // Only games with a drive board have one, or a gun interface.
        present!($m, $bus, $io; drive);
        present!($m, $bus, $io; gun);
        // The geometrizer's list jumps, then the memory-test RAMs.
        pick!($m,
            { $bus.geo.jumps().save($io); },
            {
                let mut jumps: Vec<(u32, u32)> = Vec::new();
                jumps.load($io)?;
                $bus.geo.set_jumps(jumps);
            });
        if $all {
            mems!($m, $bus, $io; $bus.test_rams..$bus.unsaved_rams, false);
        }
        // Then the UART's transmitter, and on 2B the copro SHARC.
        plain!($m, $bus, $io; uart);
        if $all {
            present!($m, $bus, $io; sharc);
        }
        // The protection device (games with one), on 2A the TGP interface,
        // and on the original Model 2 its I/O registers.
        present!($m, $bus, $io; protection);
        present!($m, $bus, $io; tgp2a);
        // Model 2A's timing: when its TGP is done.
        pick!($m,
            {
                // (The cost model has none: 0, done long ago.)
                if costs_of($bus.board).flat == 0 {
                    $bus.waits.as_ref().map_or(0, |t| t.busy).save($io);
                }
            },
            {
                let run = $bus.tgp2a.as_ref().map_or(0, |t| t.words_run());
                if costs_of($bus.board).flat == 0 {
                    let mut busy = 0u64;
                    busy.load($io)?;
                    if let Some(t) = &mut $bus.waits {
                        (t.busy, t.words, t.owed) = (busy, run, 0);
                    }
                }
            });
        pick!($m,
            { if let Some(r) = &$bus.m2_io { (**r).save($io); } },
            { if let Some(regs) = &mut $bus.m2_io { (**regs).load($io)?; } });
        // Last, and only if there is one: the native geometrizer's halt. A
        // state without it, from before or from a geometrizer that is
        // running, is one that is not halted (the one part a state in the
        // current format may lack).
        if $all {
            pick!($m,
                { if let Some(halt) = $bus.geo.halt() { halt.save($io); } },
                {
                    let mut halt = [0u32; 2];
                    let halted = !$io.done();
                    if halted {
                        halt.load($io)?;
                    }
                    $bus.geo.set_halt(halted.then_some(halt));
                });
        }
    };
}

impl Model2Bus {
    fn save_parts(&self, w: &mut state::Writer, parts: Parts) {
        use state::State as _;
        assert_eq!(self.copro_owed, 0, "a state taken with the copro behind (sync_copro first)");
        let (bus, all) = (self, parts == Parts::All);
        bus_state!(save, bus, w, all);
    }

    fn load_parts(&mut self, r: &mut state::Reader, parts: Parts) -> Result<(), state::Error> {
        use state::State as _;
        let (bus, all) = (self, parts == Parts::All);
        bus.copro_owed = 0;
        bus_state!(load, bus, r, all);
        if all {
            #[cfg(not(target_arch = "wasm32"))]
            bus.tgp_jit.reset();
            // Memory may have been reallocated.
            #[cfg(not(target_arch = "wasm32"))]
            if !bus.fast.is_empty() {
                bus.make_fast_pages();
            }
        }
        Ok(())
    }

    /// Make this bus's state `src`'s, as saving `src`'s and loading it here
    /// would (for run-ahead, `crate::runahead`), but faster: memory is
    /// copied directly, and only where either bus has written it since the
    /// last copy into this one with the same `marks` (buffer RAM, which the
    /// copro and TGP write behind the counts, always); the geometrizer's
    /// engine is copied directly too ([`Geometrizer::copy_from`]). Both
    /// buses must be for the same ROM set.
    ///
    /// `marks` belong to this bus: start with new ones after changing it
    /// any other way (loading a state). The write counts a renderer's
    /// versions come from ([`Model2Bus::video_ram_versions`]) only ever
    /// grow here, past both buses' counts, so a renderer drawing this bus
    /// re-uploads what a copy changed (and a front end drawing both buses
    /// must forget what it uploaded when it switches). Otherwise the copy
    /// is exact: the same state hash.
    pub fn copy_from(&mut self, src: &mut Model2Bus, marks: &mut CopyMarks) {
        assert_eq!(self.mems.len(), src.mems.len(), "copy between buses of different games");
        src.sync_copro();
        self.copro_owed = 0;
        self.holds = src.holds.clone();
        self.hide_trigger_flash = src.hide_trigger_flash;
        // Partial only if this destination was last made by these marks
        // from this source, and no other copy has taken the source's flags
        // since; else all pages count as dirty. (The destination's own
        // writes, in the frames run ahead, are in its flags: they are
        // undone too.)
        let partial = marks.id != 0
            && marks.buses == (src.uid, self.uid)
            && src.flags_taken_by == marks.id
            && self.copied_into_by == marks.id;
        if marks.id == 0 || !partial {
            marks.id = next_id();
            marks.buses = (src.uid, self.uid);
        }
        marks.copied = 0;
        for (i, (d, s)) in self.mems.iter_mut().zip(&mut src.mems).enumerate() {
            if !s.writable {
                continue;
            }
            // Buffer RAM is written by the copro and the TGP behind the
            // flags: always all of it.
            let all = !partial || i == BUFFER_RAM;
            let mut copied = 0;
            let len = d.data.len();
            let mut p = 0;
            while p < s.dirty.len() {
                if !all && s.dirty[p] | d.dirty[p] == 0 {
                    p += 1;
                    continue;
                }
                let mut q = p + 1;
                while q < s.dirty.len() && (all || s.dirty[q] | d.dirty[q] != 0) {
                    q += 1;
                }
                let range = p * DIRTY_PAGE..(q * DIRTY_PAGE).min(len);
                d.data[range.clone()].copy_from_slice(&s.data[range.clone()]);
                copied += range.len();
                p = q;
            }
            s.dirty.fill(0);
            d.dirty.fill(0);
            if copied > 0 {
                // The counts are also versions for a renderer: render and
                // palette RAM's only grow here (see above); the others
                // are the source's, as a load would leave them.
                d.writes = if matches!(i, PALETTE_RAM | RENDER_RAM) { d.writes.max(s.writes) + 1 } else { s.writes };
            } else if !matches!(i, PALETTE_RAM | RENDER_RAM) {
                d.writes = s.writes;
            }
            marks.copied += copied;
        }
        src.flags_taken_by = marks.id;
        self.copied_into_by = marks.id;
        self.geo.copy_from(&mut src.geo);
        self.tgp.copy_from(&src.tgp);
        #[cfg(not(target_arch = "wasm32"))]
        self.tgp_jit.reset();
        if let (Some(d), Some(s)) = (self.sharc.as_deref_mut(), src.sharc.as_deref()) {
            d.copy_from(s, &mut marks.rest);
        }
        let mut w = state::Writer { buf: std::mem::take(&mut marks.rest) };
        w.buf.clear();
        src.save_parts(&mut w, Parts::Small);
        self.load_parts(&mut state::Reader::new(&w.buf), Parts::Small).expect("a bus's own state loads");
        marks.rest = w.buf;
        if verify_copies() {
            for (i, (d, s)) in self.mems.iter().zip(&src.mems).enumerate() {
                if let Some(at) = (s.writable).then(|| d.data.iter().zip(&s.data).position(|(a, b)| a != b)).flatten() {
                    panic!(
                        "copy left memory {i} different from its source at {at:#x}: a write path missed its dirty flag"
                    );
                }
            }
        }
    }
}

state::fields!(Timer { reload, started_at, running });

/// One byte on the sound link: 10 bits at 31.25 kbaud, in 25 MHz cycles.
const UART_BYTE_CYCLES: u64 = 8_000;

/// Cycles from the end of an instruction that writes the interrupt enable
/// register to the UART's TxRDY interrupt reaching the i960: with the flat 3
/// clocks, four instructions from the write. Counted from the end because the
/// instruction's own cache miss comes before its write. vcop2's (and the Sega
/// library's) command queue enables the interrupt one instruction before it
/// stores the new queue length; an interrupt taken in between saw an empty
/// queue, reset it, and lost the message just queued (the second of two in
/// one frame, as stage 1's music; docs/games/vcop2.md). The number is a
/// guess: the game needs more than one instruction, nothing bounds it above.
const UART_IRQ_LATENCY: u64 = 9;

/// The sound link UART's transmit side (an 8251-type uPD71051), as far as
/// its TxRDY interrupt needs: bel sends its sound commands a byte per
/// interrupt (docs/hw/peripherals.md). The first control write after a
/// reset is the mode, later ones are commands; TxRDY is high while the
/// command enables the transmitter (bit 0) and it can take a byte, a byte
/// time after the last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Uart {
    expect_mode: bool,
    tx_enabled: bool,
    ready_at: u64,
}

impl Default for Uart {
    fn default() -> Self {
        Uart { expect_mode: true, tx_enabled: false, ready_at: 0 }
    }
}

impl Uart {
    fn write(&mut self, control: bool, b: u8, now: u64) {
        if !control {
            self.ready_at = now + UART_BYTE_CYCLES;
        } else if self.expect_mode {
            self.expect_mode = false;
        } else if b & 0x40 != 0 {
            // Internal reset: a mode byte comes next.
            *self = Uart { ready_at: self.ready_at, ..Uart::default() };
        } else {
            self.tx_enabled = b & 1 != 0;
        }
    }

    /// Keep TxRDY from raising the interrupt before cycle `until`.
    fn hold(&mut self, until: u64) {
        self.ready_at = self.ready_at.max(until);
    }

    #[inline]
    fn tx_ready(&self, now: u64) -> bool {
        self.tx_enabled && now >= self.ready_at
    }
}

state::fields!(Uart { expect_mode, tx_enabled, ready_at });

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A bus for `game` with no ROM contents (enough for memory and I/O).
    pub(crate) fn bus(game: &str) -> Model2Bus {
        let game = romset::games::find(game).unwrap();
        let roms =
            RomSet { game, program: vec![0; 0x1000], chips: vec![Vec::new(); game.files.len()], sources: Vec::new() };
        let mut b = Model2Bus::new(&roms);
        b.geo.set_threaded(false);
        b
    }

    /// Only Model 2A keeps the bits of z its raster stream drops.
    #[test]
    fn only_2a_keeps_the_low_bits_of_z() {
        for (game, keeps) in
            [("srallyc", true), ("vf2", true), ("daytona", false), ("indy500", false), ("topskatr", false)]
        {
            let b = bus(game);
            assert_eq!((b.board == Board::Model2A, b.geo.engine().keeps_z_low()), (keeps, keeps), "{game}");
        }
    }

    /// `peek` shows the output registers as bytes at `OUTPUT_WINDOW + N`: the
    /// original board's 64, the later boards' 16, and nothing past the end.
    #[test]
    fn the_output_registers_peek_at_their_window() {
        use romset::signal_port::SignalPort;
        let mut b = bus("daytona");
        assert_eq!(b.output_regs().len(), M2_IO_REGS);
        b.m2_io.as_mut().unwrap()[5] = 0x20;
        b.m2_io.as_mut().unwrap()[M2_IO_REGS - 1] = 0x81;
        assert_eq!(b.peek(OUTPUT_WINDOW + 5, 1), Some(0x20));
        assert_eq!(b.peek(OUTPUT_WINDOW, 1), Some(0));
        let last = M2_IO_REGS as u32 - 1;
        assert_eq!(b.peek(OUTPUT_WINDOW + last, 1), Some(0x81));
        // Wider reads are little-endian over successive registers; one that runs off the end is None.
        b.m2_io.as_mut().unwrap()[6] = 0x01;
        assert_eq!(b.peek(OUTPUT_WINDOW + 5, 2), Some(0x0120));
        assert_eq!(b.peek(OUTPUT_WINDOW + last - 3, 4), Some(0x8100_0000));
        assert_eq!(b.peek(OUTPUT_WINDOW + last - 2, 4), None);
        assert_eq!(b.peek(OUTPUT_WINDOW + M2_IO_REGS as u32, 1), None);
        assert_eq!(b.peek(OUTPUT_WINDOW + 0x1000, 1), None);
        assert_eq!(b.signal_output(5), Some(0x20));
        // The signal port answers each register as the register file holds it, and None past it.
        for (i, r) in b.output_regs().iter().enumerate() {
            assert_eq!(b.signal_output(i), Some(*r), "register {i}");
        }
        assert_eq!(b.signal_output(M2_IO_REGS), None);
        assert!(!b.big_endian(), "Model 2's words are little-endian");

        // The later boards have the 315-5649's 16 ports.
        let mut h = bus("hotd");
        assert_eq!(h.output_regs().len(), 16);
        h.io_latch[5] = 0x04;
        h.io_latch[15] = 0xC0;
        assert_eq!(h.peek(OUTPUT_WINDOW + 5, 1), Some(0x04));
        assert_eq!(h.peek(OUTPUT_WINDOW + 15, 1), Some(0xC0));
        assert_eq!(h.peek(OUTPUT_WINDOW + 16, 1), None);
        assert_eq!(h.peek(OUTPUT_WINDOW + 12, 4), Some(0xC000_0000));
        assert_eq!(h.peek(OUTPUT_WINDOW + 13, 4), None);
        // Memory below the window is as before.
        assert!(h.peek(0x500000, 4).is_some());
    }

    /// The surround's view of a board: only work RAM, read inside its bounds,
    /// and a game with one `view` button has it as view 1.
    #[test]
    fn the_signal_port_reads_work_ram_inside_its_bounds_and_the_controls() {
        use romset::signal_port::SignalPort;
        let mut b = bus("srallyc");
        let ram0 = b.work_ram()[0].1.len();
        let ram1 = b.work_ram()[1].1.len();
        assert_eq!((ram0, ram1), (0x40000, 0x100000));
        assert_eq!(b.signal_ram(0x20_0000, 4).map(<[u8]>::len), Some(4));
        assert!(b.signal_ram(0x20_0000 + ram0 as u32 - 4, 4).is_some());
        assert!(b.signal_ram(0x20_0000 + ram0 as u32 - 3, 4).is_none(), "off the end of the first RAM");
        assert!(b.signal_ram(0x50_0000 + ram1 as u32 - 2, 2).is_some());
        assert!(b.signal_ram(0x50_0000 + ram1 as u32 - 1, 2).is_none());
        assert!(b.signal_ram(0x1F_FFFC, 8).is_none(), "below the RAM, even where it would reach into it");
        assert!(b.signal_ram(0x24_0000, 1).is_none(), "between the two");
        assert!(b.signal_ram(0x0, 1).is_none());
        assert!(b.signal_ram(u32::MAX, 4).is_none());
        // The bytes are the RAM's own.
        let mut ram = vec![0u8; 0];
        ram.extend_from_slice(b.work_ram()[1].1);
        assert_eq!(b.signal_ram(0x50_0010, 2), Some(&ram[0x10..0x12]));

        // Sega Rally has one `view` button: it is view 1. A button is down when its port bit is 0.
        let c = b.controls;
        let view = c.button("view").expect("one view button");
        assert!(c.button("view1").is_none());
        let idle = b.signal_controls();
        assert_eq!(idle.view, [0.0; 4]);
        b.inputs[view.port as usize] &= !view.bit;
        let held = b.signal_controls();
        assert_eq!(held.view, [1.0, 0.0, 0.0, 0.0]);
        b.inputs[view.port as usize] |= view.bit;
        assert_eq!(b.signal_controls().view, [0.0; 4]);
    }

    /// The extra control signals come from each game's own declaration: player
    /// buttons from its roles, triggers from its guns. A button is down when
    /// its port bit is 0.
    #[test]
    fn control_signals_follow_each_games_declared_controls() {
        use romset::signal_port::SignalPort;
        let press = |b: &mut Model2Bus, name: &str| {
            let x = b.controls.button(name).unwrap_or_else(|| panic!("no button {name}"));
            b.inputs[x.port as usize] &= !x.bit;
        };
        // A fighter: the punch, kick and guard of both players, no trigger.
        let mut b = bus("vf2");
        let idle = b.signal_controls();
        assert_eq!(idle.btn, [[Some(0.0); 3]; 2]);
        assert_eq!(idle.fire, [None, None]);
        press(&mut b, "kick2");
        assert_eq!(b.signal_controls().btn[1], [Some(0.0), Some(1.0), Some(0.0)]);
        assert_eq!(b.signal_controls().btn[0], [Some(0.0); 3]);
        // A light-gun game: both triggers, no player buttons.
        let mut b = bus("hotd");
        assert_eq!(b.signal_controls().fire, [Some(0.0), Some(0.0)]);
        assert_eq!(b.signal_controls().btn, [[None; 3]; 2]);
        press(&mut b, "trigger1");
        assert_eq!(b.signal_controls().fire, [Some(1.0), Some(0.0)]);
        // A driving game has neither.
        let c = bus("daytona").signal_controls();
        assert_eq!((c.fire, c.btn), ([None, None], [[None; 3]; 2]));
        // Dead or Alive has hold, punch and kick, in the order of the port's bits.
        let mut b = bus("doa");
        press(&mut b, "hold");
        assert_eq!(b.signal_controls().btn[0], [Some(1.0), Some(0.0), Some(0.0)]);
    }

    /// The link board's heartbeat (bit 7 of 0x1A14002) changes once a frame,
    /// `LINK_BEAT_PHASE` cycles after the vblank: after the vblank handler's
    /// read (a few cycles in) and well before a frame's end, so the game's
    /// poll sees a change in every frame whenever it starts.
    #[test]
    fn link_heartbeat_flips_mid_frame_in_emulated_cycles() {
        let mut b = bus("daytona");
        let mut l = crate::link::Link::new(romset::LinkBoard::Idle);
        l.hub = true;
        b.link = Some(l);
        let bit = |b: &mut Model2Bus| (b.read_untraced(0x01a1_4000, 4) >> 23) & 1;
        let start = b.next_vblank - FRAME_CYCLES;
        let mut seen = Vec::new();
        for off in [0, 2, LINK_BEAT_PHASE - 1, LINK_BEAT_PHASE, FRAME_CYCLES - 1] {
            b.now = start + off;
            seen.push(bit(&mut b));
        }
        // Frame 0: the bit reads 0 until the phase, then 1 to the end of the frame.
        assert_eq!(seen, [0, 0, 0, 1, 1]);
        // The next frame (after the vblank) starts at 1 and flips back to 0.
        b.frames += 1;
        b.next_vblank += FRAME_CYCLES;
        let start = b.next_vblank - FRAME_CYCLES;
        b.now = start + 2;
        assert_eq!(bit(&mut b), 1);
        b.now = start + LINK_BEAT_PHASE;
        assert_eq!(bit(&mut b), 0);
    }

    /// The cached event horizon `quiet_clocks` uses always equals the one
    /// computed from the timers, vblank, interrupt registers and UART, through
    /// writes to each and retires that expire and raise them.
    #[test]
    fn cached_event_horizon_matches_recomputed() {
        let mut b = bus("overrevb");
        let mut cpu = i960::cpu::Cpu::default();
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for step in 0..400_000u32 {
            match rnd() % 64 {
                0 => b.write32(0x00f0_0000 + 4 * (rnd() % 4) as u32, (rnd() % 3000) as u32),
                1 => b.write32(0x00e8_0004, rnd() as u32 & 0x7ff),
                2 => b.write32(0x00e8_0000, rnd() as u32),
                3 => b.write32(0x01c8_0000, (rnd() % 0x4_0000) as u32 & 0x00ff_00ff | 0x0001_0000),
                _ => {}
            }
            b.retire_insn(&mut cpu, 3);
            assert_eq!(
                b.quiet_clocks(),
                {
                    let at = b.compute_event_at();
                    at.saturating_sub(b.now).saturating_sub(1)
                },
                "step {step}"
            );
            assert_eq!(b.event_at, b.compute_event_at(), "step {step}");
        }
    }

    /// A copro that runs behind (`copro_lazy`) against one that runs on
    /// every retire: a SHARC program that counts in a word of buffer RAM,
    /// which the i960 reads and overwrites at random moments between
    /// accesses to work RAM and the copro's FIFO status. Every read and the
    /// states must agree.
    #[test]
    fn a_copro_running_behind_is_never_seen_behind() {
        let mut p = vec![0u64; 0x88];
        p[0x05] = 0x063e_0002_0080; // JUMP 0x20080
        p[0x40] = 0x0b3e_0000_0000; // RTI
        p[0x80..0x86].copy_from_slice(&[
            0x0f10_0140_0000, // I0 = 0x1400000 (buffer RAM's first word)
            0x0f20_0000_0000, // M0 = 0
            0x503e_0000_0000, // R0 = DM(I0,M0)
            0x013e_0002_9000, // R0 = R0 + 1
            0x503e_8000_0000, // DM(I0,M0) = R0
            0x063e_0002_0082, // JUMP 0x20082
        ]);
        let (mut a, mut b) = (bus("overrevb"), bus("overrevb"));
        b.run_copro_every_retire();
        for m in [&mut a, &mut b] {
            crate::sharc::tests::upload(m.sharc.as_deref_mut().unwrap(), &p);
        }
        let mut cpu = i960::cpu::Cpu::default();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut behind, mut counted, mut last) = (0, 0, 0);
        for step in 0..20_000u32 {
            for _ in 0..rnd() % 40 {
                a.retire_insn(&mut cpu, 3);
                b.retire_insn(&mut cpu, 3);
            }
            behind = behind.max(a.copro_owed);
            let v = rnd() as u32;
            match rnd() % 8 {
                0 => {
                    last = v;
                    [&mut a, &mut b].map(|m| m.write32(0x0090_0000, v))
                }
                1 => [&mut a, &mut b].map(|m| m.write32(0x0050_0000, v)),
                _ => [(); 2],
            };
            let at = [0x0090_0000, 0x0050_0000, 0x0098_0004][(rnd() % 3) as usize];
            let (x, y) = (a.read32(at), b.read32(at));
            assert_eq!(x, y, "step {step}: {at:#x}");
            counted += (at == 0x0090_0000 && x != last) as u32;
            if step % 1000 == 0 {
                assert_eq!(a.state_hash(), b.state_hash(), "step {step}");
            }
        }
        assert!(behind > 10 && counted > 1000, "the copro ran, behind ({behind}, {counted})");
        assert_eq!(a.state_hash(), b.state_hash());
    }

    /// The trigger flash left out: only the mask of its own frame is taken
    /// off, in what is drawn and nowhere else; a full mask without the
    /// game's counter (`hotd`'s story card) and a part of one (`vcop`'s
    /// wipes) are drawn as they are, and so is another game's.
    #[test]
    fn a_hidden_trigger_flash_changes_only_what_is_drawn() {
        for (game, counter, size) in [("vcop", 0x5b_1e50, 4), ("vcop2", 0x50_7200, 4), ("hotd", 0x51_ef6c, 1)] {
            let mut b = bus(game);
            let count =
                |b: &mut Model2Bus, v: u8| if size == 1 { b.write8(counter, v) } else { b.write32(counter, v as u32) };
            let fill = |b: &mut Model2Bus, v: u32| (0..0xc00).step_by(4).for_each(|o| b.write32(0x0100_c000 + o, v));
            // The HUD's map, plane B's mask, and what follows plane A's.
            for at in [0x0100_0100, 0x0100_cc00, 0x0100_d000] {
                b.write32(at, 0x1234_5678);
            }
            fill(&mut b, !0);
            count(&mut b, 4);
            assert!(b.trigger_flash_showing(), "{game}");
            assert_eq!(b.shown_tiles(), b.tile_ram(), "{game}: shown unless asked");
            let hash = b.state_hash();
            b.hide_trigger_flash = true;
            let (shown, ram) = (b.shown_tiles().into_owned(), b.tile_ram());
            assert!(shown[0xc000..0xcc00].iter().all(|&v| v == 0) && ram[0xc000..0xcc00].iter().all(|&v| v == 0xff));
            assert!(shown[..0xc000] == ram[..0xc000] && shown[0xcc00..] == ram[0xcc00..], "{game}: the rest");
            assert_eq!(b.state_hash(), hash, "{game}: the game's state");
            let mut ahead = bus(game);
            ahead.copy_from(&mut b, &mut CopyMarks::default());
            assert!(ahead.hide_trigger_flash && ahead.shown_tiles() == shown, "{game}: run-ahead's copy");
            // The frames after it, and a full mask that is no flash.
            for v in [3, 1, 0] {
                count(&mut b, v);
                assert_eq!(b.shown_tiles(), b.tile_ram(), "{game}: counter {v}");
            }
            count(&mut b, 4);
            b.write32(0x0100_c800, 0xffff_fffe);
            assert_eq!(b.shown_tiles(), b.tile_ram(), "{game}: part of a mask");
        }
        let mut b = bus("bel");
        b.hide_trigger_flash = true;
        (0..0xc00).step_by(4).for_each(|o| b.write32(0x0100_c000 + o, !0));
        assert_eq!(b.shown_tiles(), b.tile_ram());
    }

    /// Tile RAM is 1 MB, repeating through its 2 MB window (`lastbrnx`'s
    /// gauge patterns are written at `0x1181000` and drawn from `0x1081000`).
    #[test]
    fn tile_ram_repeats_through_its_window() {
        let mut b = bus("overrevb");
        b.write32(0x0118_1000, 0x1234_5678);
        assert_eq!(b.read32(0x0108_1000), 0x1234_5678);
        b.write32(0x0100_0004, 0x9abc_def0);
        assert_eq!(b.read32(0x0110_0004), 0x9abc_def0);
    }

    /// A timer's count reads one word above where it was written (`vf2`
    /// writes 0xF00008 at vblank and times the frame with the second word
    /// of `ldl 0xF00008`).
    #[test]
    fn timer_counts_read_a_word_above() {
        let mut b = bus("vf2");
        b.write32(0x00f0_0008, 0xfffff);
        b.now += 2500;
        assert_eq!(b.read32(0x00f0_000c), 0xfffff - 2500);
        // Timer 3, not running, reads back as written (wrapping to 0xF00000).
        assert_eq!(b.read32(0x00f0_0000), 0xfffff);
    }

    /// Bit 0 of the video control register selects 30 Hz mode on every board,
    /// not just the 2B's: `vcop` and `skytargt` (2A) write it, count their
    /// clocks in 30ths (`divi 30`) and ran twice too fast with it ignored.
    #[test]
    fn thirty_hz_bit_applies_on_every_board() {
        for game in ["vcop", "skytargt", "vstriker", "vcop2", "daytona"] {
            let mut b = bus(game);
            assert!(!b.video_30hz, "{game}");
            b.write32(0x0098_000c, 1);
            assert!(b.video_30hz, "{game}");
            b.write32(0x0098_000c, 0);
            assert!(!b.video_30hz, "{game}");
        }
    }

    /// The word after the requests (what `lastbrnx`'s `ldl 0xE80000` takes
    /// for them) is the enabled requests, and an acknowledge clears them.
    #[test]
    fn interrupt_pair_reads_the_requests() {
        let mut b = bus("overrevb");
        b.write32(0x00e8_0004, 0x401);
        b.request_irq(0x401);
        assert_eq!((b.read32(0x00e8_0000), b.read32(0x00e8_0004)), (0x401, 0x401));
        b.write32(0x00e8_0000, !1);
        assert_eq!((b.read32(0x00e8_0000), b.read32(0x00e8_0004)), (0x400, 0x400));
        b.write32(0x00e8_0004, 1);
        assert_eq!(b.read32(0x00e8_0004), 0, "a masked request isn't enabled");
    }

    /// The UART's TxRDY interrupt reaches the i960 a few instructions after
    /// the enable register is written, not at the next one: the sound
    /// command queue of `vcop2` (and `bel`'s) writes the enable, then the
    /// new queue length, and an interrupt between the two reset the queue
    /// and lost the message (stage 1's music in `vcop2`).
    #[test]
    fn uart_interrupt_follows_the_enable_write_by_a_few_instructions() {
        let mut b = bus("vcop2");
        let mut cpu = i960::cpu::Cpu::default();
        b.write16(0x01c8_0002, 0x4e); // mode
        b.write16(0x01c8_0002, 0x37); // command: transmitter on
        b.write32(0x00e8_0004, 0x401);
        b.retire_insn(&mut cpu, 3);
        assert_eq!(b.read32(0x00e8_0000) & IRQ_UART, 0, "not in the very next instruction");
        for _ in 0..4 {
            b.retire_insn(&mut cpu, 3);
        }
        assert_ne!(b.read32(0x00e8_0000) & IRQ_UART, 0, "a few instructions later");
        // Writing the enable again holds it off again.
        b.write32(0x00e8_0000, !IRQ_UART);
        b.write32(0x00e8_0004, 0x401);
        b.retire_insn(&mut cpu, 3);
        assert_eq!(b.read32(0x00e8_0000) & IRQ_UART, 0);
    }

    /// However long the enable write itself takes (a cache miss comes before
    /// the write), the interrupt isn't there for the next instruction:
    /// vcop2's queue would lose its message (issue #30).
    #[test]
    fn uart_interrupt_waits_out_a_cache_miss_on_the_enable_write() {
        for clocks in [1, 3, 12, 26, 49, 75, 500] {
            let mut b = bus("vcop2");
            let mut cpu = i960::cpu::Cpu::default();
            b.write16(0x01c8_0002, 0x4e); // mode
            b.write16(0x01c8_0002, 0x37); // command: transmitter on
            b.write32(0x00e8_0004, 0x401);
            assert_eq!(b.quiet_clocks(), 0, "the write's own retire is a full one");
            b.retire_insn(&mut cpu, clocks);
            assert_eq!(b.irq_request & IRQ_UART, 0, "a write of {clocks} clocks");
            b.retire_insn(&mut cpu, 3);
            assert_eq!(b.irq_request & IRQ_UART, 0, "the instruction after a write of {clocks} clocks");
            for _ in 0..3 {
                b.retire_insn(&mut cpu, 3);
            }
            assert_ne!(b.irq_request & IRQ_UART, 0, "and then it comes");
        }
    }

    /// `copy_from` leaves the state a load of a save would (the same state
    /// hash), copying only what either side wrote since the last copy;
    /// the video RAM versions only grow.
    #[test]
    fn copy_is_a_save_and_load_of_what_changed() {
        for game in ["topskatr", "overrevb", "srallyc"] {
            let (mut real, mut shadow) = (bus(game), bus(game));
            for (a, v) in [(0x0050_0000, 1), (0x0100_0000, 2), (0x1100_0000, 3), (0x0090_0010, 4), (0x0180_0000, 5)] {
                real.write32(a, v);
            }
            real.inputs[0] = 0x7f;
            let mut marks = CopyMarks::default();
            shadow.copy_from(&mut real, &mut marks);
            let same = |a: &mut Model2Bus, b: &mut Model2Bus| {
                assert_eq!(a.state_hash(), b.state_hash());
                assert_eq!(a.inputs, b.inputs);
                let mut loaded = bus(game);
                state::State::load(&mut loaded, &mut state::Reader::new(&state::to_bytes(a))).unwrap();
                assert_eq!(loaded.state_hash(), b.state_hash());
            };
            same(&mut real, &mut shadow);
            let versions = shadow.video_ram_versions();
            assert!(versions.0 > real.video_ram_versions().0 && versions.1 > real.video_ram_versions().1);
            // The shadow runs ahead (writes), the real machine too.
            shadow.write32(0x0050_0004, 6);
            shadow.write32(0x1100_0004, 7);
            real.write32(0x0100_0004, 8);
            shadow.copy_from(&mut real, &mut marks);
            same(&mut real, &mut shadow);
            assert!(shadow.video_ram_versions().0 > versions.0, "render RAM changed: a new version");
            assert_eq!(shadow.video_ram_versions().1, versions.1, "palette RAM didn't");
            // Nothing written: only buffer RAM, which the copro writes
            // behind the counts, is copied.
            shadow.copy_from(&mut real, &mut marks);
            assert_eq!(marks.copied, 0x2_0000);
            same(&mut real, &mut shadow);
        }
    }

    /// Copying only the pages written since the last copy, by either side
    /// (the real machine's and the one run ahead), leaves every memory
    /// byte-identical to the source's across many rounds, whatever width
    /// the writes have, a state load between, and a second destination
    /// taking the source's flags.
    #[test]
    fn page_copy_matches_a_full_copy() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let targets = [0x0050_0000u32, 0x0020_0000, 0x0100_0000, 0x0110_0000, 0x0180_0000, 0x0090_0000, 0x1100_0000];
        let same =
            |a: &Model2Bus, b: &Model2Bus| a.mems.iter().zip(&b.mems).all(|(x, y)| !x.writable || x.data == y.data);
        for game in ["topskatr", "srallyc"] {
            let (mut real, mut shadow, mut other) = (bus(game), bus(game), bus(game));
            let (mut marks, mut other_marks) = (CopyMarks::default(), CopyMarks::default());
            let mut scatter = |b: &mut Model2Bus, n: usize| {
                for _ in 0..n {
                    let base = targets[rnd() as usize % targets.len()];
                    let a = base + (rnd() % 0x2_0000) as u32;
                    match rnd() % 3 {
                        0 => b.write8(a, rnd() as u8),
                        1 => b.write16(a & !1, rnd() as u16),
                        _ => b.write32(a & !3, rnd() as u32),
                    }
                }
            };
            for round in 0..40 {
                scatter(&mut real, 30);
                scatter(&mut shadow, 10);
                if round == 13 {
                    // Another destination takes the source's flags.
                    other.copy_from(&mut real, &mut other_marks);
                    assert!(same(&real, &other));
                    scatter(&mut real, 5);
                }
                if round == 27 {
                    let state = state::to_bytes(&bus(game));
                    state::State::load(&mut real, &mut state::Reader::new(&state)).unwrap();
                    scatter(&mut real, 5);
                }
                shadow.copy_from(&mut real, &mut marks);
                assert!(same(&real, &shadow), "{game} round {round}");
                assert_eq!(real.state_hash(), shadow.state_hash());
                if round % 13 > 1 && round != 28 {
                    assert!(marks.copied < 0x2_0000 + 0x10_0000, "{game} round {round}: {}", marks.copied);
                }
            }
        }
    }

    /// Model 2A: 32-bit program words to the data port during an upload,
    /// the ping after it answered with 8, texture RAM at 0x12000000, and
    /// none of it on the other boards.
    #[test]
    fn model_2a_tgp_and_video_ram() {
        let mut b = bus("srallyc");
        // The stand-in (this program is no program).
        b.tgp2a.as_mut().unwrap().use_hle = true;
        b.write32(0x0098_0000, 0x8000_0000);
        for w in [0xbf60_0010u32, 0xbf60_0006, 0x1c00_0001] {
            b.write32(0x0088_4000, w);
        }
        assert_eq!(b.read32(0x0098_0014), 0, "a program is there");
        b.write32(0x0098_0000, 0);
        b.write32(0x0088_0080, 0);
        assert_eq!(b.read32(0x0088_4000), 8);
        assert_eq!(b.read32(0x0088_4000), 0, "empty: nothing else is answered");
        let t = b.tgp2a.as_ref().unwrap();
        assert_eq!(t.program, [0xbf60_0010, 0xbf60_0006, 0x1c00_0001]);
        assert_eq!(t.empty_reads, 1);
        b.write32(0x1200_0004, 0x1133);
        b.write32(0x1280_0000, 5);
        assert_eq!((b.read32(0x1200_0004), b.read32(0x1280_0000)), (0x1133, 5));
        // The rasteriser's render RAM has the 16-bit words back to back
        // (texture bank 1 is 2 MB above bank 0 there, 4 MB here; luma
        // tables from 4 MB).
        b.write32(0x1240_0008, 0xabcd);
        b.write32(0x1280_0004, 0x77);
        let r = b.render_ram();
        assert_eq!(u16::from_le_bytes([r[2], r[3]]), 0x1133);
        assert_eq!(u16::from_le_bytes([r[0x20_0004], r[0x20_0005]]), 0xabcd);
        assert_eq!(r[0x40_0002], 0x77);
        let mut other = bus("topskatr");
        other.write32(0x1200_0004, 0x1133);
        assert_eq!(other.read32(0x1200_0004), 0, "unmapped there");
        assert!(other.tgp2a.is_none());
    }

    #[test]
    fn a_watch_on_an_io_word_sees_the_bytes_written_to_it_alone() {
        let mut b = bus("overrev");
        b.watch = Some(Box::new(Watch::word(0x01c0_000c)));
        b.write8(0x01c0_000a, 0x12);
        b.write16(0x01c0_000a, 0x3456);
        assert!(b.watch.as_ref().unwrap().hits.is_empty(), "the word before");
        b.write8(0x01c0_000e, 0x78);
        b.write32(0x01c0_000c, 0x9a);
        let hits: Vec<_> = b.watch.take().unwrap().hits.iter().map(|h| (h.2, h.3, h.4)).collect();
        assert_eq!(hits, [(0x01c0_000e, 0x78, 1), (0x01c0_000c, 0x9a, 4)]);
    }
}
