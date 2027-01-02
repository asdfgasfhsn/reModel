//! The network board, as the games see it (docs/model3-link.md): the
//! shared memory, the window its 68000's program is uploaded through,
//! and its registers. The board's own 68000 and its network chip are not
//! run: each command the host sends is answered at once with what the
//! board's program would answer, and the link reports a ring of the
//! nodes it was built with: one, alone; or, joined to the link hub
//! Model 2's boards use (`model2::link::LinkHub`, through
//! `romset::link_port::LinkPort`), the ring the hub makes of several
//! machines, the others' blocks written into their slots by the hub.
//!
//! Off unless a run asks for it (`Machine::with_net_board`): with none,
//! the bus has nothing at these addresses, as before, and every game takes
//! the board to be missing.
//!
//! Byte order: the shared memory and the program window keep the bytes
//! as the host writes them (a word read back is the word written). The
//! registers are 16-bit little-endian values, one in the low half of each
//! 32-bit word (the games read and write them with `lwbrx`/`stwbrx`):
//! board register `0xC_0000 + n` is host `0xC001_0000 + 2n`.

/// Where the board is on the host's map, and its three parts.
pub const SHARED: u32 = 0xc000_0000;
pub const SHARED_SIZE: usize = 0x1_0000;
pub const REGISTERS: u32 = 0xc001_0000;
pub const REGISTERS_SIZE: u32 = 0x1_0000;
pub const PROGRAM: u32 = 0xc002_0000;
pub const PROGRAM_SIZE: usize = 0x2_0000;
pub const END: u32 = PROGRAM + PROGRAM_SIZE as u32;

/// The registers the games use, by their offset from `REGISTERS`.
/// Bit 0: the board has done a command's work; the host waits for it
/// and clears it.
pub const DONE: u32 = 0x0000;
/// The host acknowledges the board's interrupt here.
pub const ACK: u32 = 0x0080;
/// A command: bit 15 busy (set by the host with the command in bits
/// 12-14, cleared by the board with its answer in bits 0-14).
pub const COMMAND: u32 = 0x0110;
/// The link's status (`Status`).
pub const STATUS: u32 = 0x0114;
/// The board's 68000: 0 holds it in reset, anything else runs it.
pub const RESET: u32 = 0x0180;

pub const BUSY: u16 = 0x8000;

/// What the board's program puts in the status when it starts, before a
/// command: the `lemans24` library shows `INITIALIZING BOARD` for it.
pub const STATUS_STARTING: u16 = 0xe000;
/// The high byte of the status of `dirtdvls`' version C program once the
/// network is up (its check waits for it, *code* and *run*): the low byte
/// is the count of nodes less one (bits 4-7) and the node's number from 0
/// (bits 0-3).
pub const STATUS_UP_C: u16 = 0x7400;
/// `dirtdvls`' program's status while it starts and while it looks for
/// the ring (`COMMUNICATION BOARD INITIALIZING`, `SYNCHRONIZE NETWORK`).
pub const STATUS_STARTING_C2: u16 = 0x4004;
pub const STATUS_LOOKING_C2: u16 = 0x4040;

/// Which of the board programs the games carry (docs/model3-link.md,
/// section 3) the host uploaded, as far as the model tells them apart:
/// the two libraries the games share read the status differently (2.2),
/// and the program writes the one its library reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Library {
    /// Versions A and B, `scud`'s library (and `daytona2`'s, `srally2`'s,
    /// `eca`'s ...): the network starts at command `0xF000`, and then
    /// the status has bits 13-15 the state (1 up), bits 5-9 the count of
    /// nodes and bits 0-4 the node's number, both from 1 (the order
    /// settled by running `scud`: docs/model3-link.md, section 5).
    Scud,
    /// Version C, `lemans24`'s library (and `dirtdvls`', `von2`'s,
    /// `lamachin`'s ...): the program starts the network by itself, and
    /// once the ring is up its status holds the count of nodes and the
    /// node's number, in one of two forms by the program
    /// (`NetBoard::up_status`); the role is the board's word `0x200` (0
    /// the master, 1 a slave, `0xFFFF` a satellite or no link) and the
    /// block size its word `0x204`. Each node sends its block at
    /// `0x100` and reads the others' at `0x100 + size * k`, k from 1, node
    /// (own + k) mod count's in slot k (docs/model3-link.md, section 2.7).
    Lemans,
}

/// Version C's size in bytes (section 3), where `coded_status` looks.
const VERSION_C_SIZE: u32 = 0x2820;

/// The board's address its exception handlers start at in version C
/// (its bus error vector, the program's third long word): versions A
/// (`0x1386`) and B (`0x1502`) have theirs below it (*run*: as `scud`,
/// `daytona2` and `lemans24` upload them).
const VERSION_C_HANDLERS: u32 = 0x1800;

/// The board.
#[derive(Clone)]
pub struct NetBoard {
    /// The shared memory, as the host's bytes.
    pub shared: Vec<u8>,
    /// The board's program and work memory, as the host writes it: a
    /// 16-bit word of the board's in each 32-bit word.
    pub program: Vec<u8>,
    /// The registers the games use (the others read 0 and keep nothing).
    done: u16,
    command: u16,
    status: u16,
    /// The board's 68000 runs (the host has written its reset register
    /// with something other than 0).
    running: bool,
    /// The latch commands `0xB000` and `0xB001` write (which side owns
    /// the shared memory, unconfirmed).
    pub latch: u8,
    /// The network was started (command `0xF000`).
    pub started: bool,
    /// The ring this board reports: how many nodes, and its own number
    /// (1 to `nodes`).
    pub nodes: u8,
    pub node: u8,
    /// Joined to a link hub (`join`): the ring is the hub's. The status
    /// says "still looking" after the start until the hub says the link
    /// is up, and the hub, not the board, brings the node's own block
    /// back with the others'.
    pub hub: bool,
    /// Frames the board has seen (a frame boundary each), and the one its
    /// network was started at: the hub orders the slaves by it.
    pub ticks: u64,
    pub start_frame: u64,
    /// Counts, for reports: commands answered, and frames the link has
    /// run.
    pub commands: u64,
    pub frames: u64,
}

impl Default for NetBoard {
    fn default() -> NetBoard {
        NetBoard::alone()
    }
}

/// The 16-bit register at `offset` (a multiple of 4), little-endian in
/// its 32-bit word: byte `k` of the word as the host addresses it.
fn reg_byte(value: u16, k: u32) -> u8 {
    match k {
        0 => value as u8,
        1 => (value >> 8) as u8,
        _ => 0,
    }
}

impl NetBoard {
    /// A board that is the only node of its ring.
    pub fn alone() -> NetBoard {
        NetBoard {
            shared: vec![0; SHARED_SIZE],
            program: vec![0; PROGRAM_SIZE],
            done: 0,
            command: 0,
            // At power on the board runs: `srally2` never writes the reset
            // register, and sends its first command straight after the
            // upload (*run*); the others hold it in reset first.
            status: STATUS_STARTING,
            running: true,
            latch: 0,
            started: false,
            nodes: 1,
            node: 1,
            hub: false,
            ticks: 0,
            start_frame: 0,
            commands: 0,
            frames: 0,
        }
    }

    /// A board joined to a link hub (`hub`).
    pub fn join(mut self) -> NetBoard {
        self.hub = true;
        self
    }

    /// Whether `len` bytes at `addr` are the board's.
    pub fn has(addr: u32, len: usize) -> bool {
        addr >= SHARED && addr.checked_add(len as u32).is_some_and(|end| end <= END)
    }

    /// The board's 16-bit word at its address `at` (even), as uploaded:
    /// each in the low half of a host word, little-endian.
    pub fn board_word(&self, at: u32) -> u16 {
        let o = (2 * at) as usize;
        self.program.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }

    /// The board's 32-bit long word at `at`, as its 68000 reads it.
    pub fn board_long(&self, at: u32) -> u32 {
        u32::from(self.board_word(at)) << 16 | u32::from(self.board_word(at + 2))
    }

    /// Which program the host uploaded.
    pub fn library(&self) -> Library {
        if self.board_long(8) >= VERSION_C_HANDLERS {
            Library::Lemans
        } else {
            Library::Scud
        }
    }

    /// Whether the uploaded version C program is `dirtdvls`' (its status
    /// coded `0x74`, count, number), told by the instruction that builds
    /// that status, `or.w #$7400,d1` (*code*: it is in `dirtdvls`', not in
    /// `lemans24`'s or `von2`'s, which put the count and number in the
    /// status's two bytes).
    fn coded_status(&self) -> bool {
        (0..VERSION_C_SIZE).step_by(2).any(|at| self.board_long(at) == 0x827c_7400)
    }

    /// The status the link reports once it is up (the count of nodes and
    /// this node's number, from 1, in `nodes` and `node`):
    /// - versions A and B: `0x2000 | count << 5 | number`;
    /// - version C (*code*, the board's program and the games' reads):
    ///   `lemans24`'s and `von2`'s program, the count less one in the high
    ///   byte and the number from 0 in the low (`0x0100` the master of two,
    ///   `0x0101` the slave; alone, `0`, which the games take for still
    ///   looking); `dirtdvls`', `0x7400 | (count - 1) << 4 | (number - 1)`.
    pub fn up_status(&self) -> u16 {
        let (nodes, node) = (u16::from(self.nodes), u16::from(self.node));
        match self.library() {
            Library::Scud => 0x2000 | (nodes & 0x1f) << 5 | node & 0x1f,
            Library::Lemans if self.coded_status() => {
                STATUS_UP_C | (nodes.saturating_sub(1) & 0xf) << 4 | node.saturating_sub(1) & 0xf
            }
            Library::Lemans => (nodes.saturating_sub(1) & 0xff) << 8 | node.saturating_sub(1) & 0xff,
        }
    }

    /// The status while the program starts, and while the network looks
    /// for the ring (version C: `lemans24`'s program clears it after its
    /// start, `0x115A`; `dirtdvls`' says so).
    fn starting_status(&self) -> u16 {
        match self.library() {
            Library::Lemans if self.coded_status() => STATUS_STARTING_C2,
            _ => STATUS_STARTING,
        }
    }

    fn looking_status(&self) -> u16 {
        match self.library() {
            Library::Scud => 0,
            Library::Lemans if self.coded_status() => STATUS_LOOKING_C2,
            Library::Lemans => 0,
        }
    }

    /// The value of the register at `offset` (a multiple of 4).
    pub fn register(&self, offset: u32) -> u16 {
        match offset {
            DONE => self.done,
            COMMAND => self.command,
            STATUS => self.status,
            RESET => u16::from(self.running),
            _ => 0,
        }
    }

    /// Read `len` bytes at `addr` (`has` it), big-endian as the host reads.
    pub fn read(&self, addr: u32, len: usize) -> u32 {
        (0..len as u32).fold(0, |v, k| v << 8 | u32::from(self.byte(addr + k)))
    }

    fn byte(&self, addr: u32) -> u8 {
        let o = addr - SHARED;
        match addr {
            SHARED..REGISTERS => self.shared[o as usize],
            REGISTERS..PROGRAM => {
                let r = addr - REGISTERS;
                reg_byte(self.register(r & !3), r & 3)
            }
            _ => self.program[(addr - PROGRAM) as usize],
        }
    }

    /// Write `len` bytes of `value` at `addr` (`has` it), big-endian as
    /// the host writes.
    pub fn write(&mut self, addr: u32, len: usize, value: u32) {
        if addr < REGISTERS {
            let o = (addr - SHARED) as usize;
            self.shared[o..o + len].copy_from_slice(&value.to_be_bytes()[4 - len..]);
            return;
        }
        if addr >= PROGRAM {
            let o = (addr - PROGRAM) as usize;
            self.program[o..o + len].copy_from_slice(&value.to_be_bytes()[4 - len..]);
            return;
        }
        // A register's bytes, low first in its word; the access may be
        // of part of one (all the games' are of a whole word).
        let r = addr - REGISTERS;
        let offset = r & !3;
        let mut v = self.register(offset);
        for k in 0..len as u32 {
            let byte = u16::from((value >> (8 * (len as u32 - 1 - k))) as u8);
            match (r & 3) + k {
                0 => v = v & 0xff00 | byte,
                1 => v = v & 0x00ff | byte << 8,
                _ => {}
            }
        }
        self.set_register(offset, v);
    }

    /// The host writes `value` to the register at `offset`.
    pub fn set_register(&mut self, offset: u32, value: u16) {
        match offset {
            DONE => self.done = value,
            RESET => {
                self.running = value != 0;
                if self.running {
                    // The board's program starts and says so; then it
                    // takes a command the host sent while it was held
                    // (the `scud` library sends `0x8000` before it lets
                    // the board run, and waits for the answer after).
                    self.status = self.starting_status();
                    if self.command & BUSY != 0 {
                        self.answer(self.command);
                    }
                } else {
                    self.status = 0;
                    self.command = 0;
                    self.done = 0;
                    self.started = false;
                }
            }
            COMMAND => {
                self.command = value;
                if value & BUSY != 0 && self.running {
                    self.answer(value);
                }
            }
            _ => {}
        }
    }

    /// Do a command at once and answer it: busy clear, the answer in
    /// the command register's low bits, and the done flag set.
    fn answer(&mut self, command: u16) {
        self.commands += 1;
        let answer = match command >> 12 & 7 {
            // `0xA000`: clear the shared memory.
            2 => {
                self.shared.fill(0);
                0
            }
            // `0xB000`, `0xB001`: a latch.
            3 => {
                self.latch = (command & 1) as u8;
                0
            }
            // `0xF000`: start the network. The ring is found at once.
            7 => {
                self.start();
                0
            }
            // `0x8000` does nothing, `0x9000` tests the shared memory
            // (good): both answer 0, as do the others.
            _ => 0,
        };
        self.command = answer & !BUSY;
        self.done |= 1;
    }

    /// A frame of the link, once the network is started: the board's beat
    /// (the header's half-word at `+4`, which the games watch to know the
    /// link is alive) moves on; and for `scud`'s library the counter at
    /// `0x70` too, and, not joined to a hub, the node's own block (`block`)
    /// comes back in its slot, the last (`0x0100 + block * nodes`; alone,
    /// `scud`'s record at `0x0104` is read back from `0x0504`), as the
    /// ring would bring it round (joined, the hub writes every slot): `scud` waits at NETWORK CHECKING until every
    /// node's record, its own among them, shows the master's settings
    /// (`0x4BF80`; without its own back it waits there for ever, *run*).
    pub fn frame(&mut self) {
        // Version C's program finds the ring by itself, a frame after it
        // starts (the host has seen `STATUS_STARTING`).
        self.ticks += 1;
        if self.running && !self.started && self.library() == Library::Lemans {
            self.start();
            return;
        }
        if !self.started {
            return;
        }
        self.frames += 1;
        let bump = |m: &mut [u8], at: usize| {
            let v = u16::from_be_bytes([m[at], m[at + 1]]).wrapping_add(1);
            m[at..at + 2].copy_from_slice(&v.to_be_bytes());
        };
        // Both libraries watch the beat: without it `scud`'s takes the
        // link as lost (`0x4BB20`), and `lemans24` starts again after its
        // first attract pages (*run*; its check is `0xD4E3C`). Version C's
        // own block is its received block 0 already (`hub_slots`).
        bump(&mut self.shared, 0x04);
        if self.library() == Library::Scud {
            bump(&mut self.shared, 0x70);
            let block = if self.hub { 0 } else { self.block() };
            // The own block is received last, after the other nodes' (the
            // library indexes the slots from its own number down,
            // docs/model3-link.md section 2.6): alone, the only slot.
            let slot = RECORDS + block * usize::from(self.nodes.max(1));
            if block != 0 && slot + block <= SHARED_SIZE {
                self.shared.copy_within(RECORDS..RECORDS + block, slot);
            }
        }
    }

    /// The network starts (command `0xF000`, or version C by itself): alone,
    /// the ring of `nodes` is found at once; joined to a hub, it is still
    /// looking (`scud`'s state 0; version C's starting code) until the hub
    /// makes the link ready.
    fn start(&mut self) {
        self.started = true;
        self.start_frame = self.ticks;
        self.status = if self.hub { self.looking_status() } else { self.up_status() };
    }

    /// The role the host gave the board before starting it, 0 for the
    /// master: the board's word `0x400` for the `scud` library (1 a slave:
    /// section 2.1), its word `0x200` for version C (1 a slave, `0xFFFF` a
    /// satellite).
    pub fn master(&self) -> bool {
        match self.library() {
            Library::Scud => self.board_word(0x400) == 0,
            Library::Lemans => self.board_word(0x200) == 0,
        }
    }

    /// The size of a node's block in the shared memory, as the host set
    /// it for version A's program: the board's word at `0x404`, in bytes
    /// (`scud` `0x400`, `harley` and `srally2` `0x800`, `spikeout`
    /// `0xC00`, *run*; and the blocks are where they read them, *run* for
    /// `scud` and `harley`). The node's own block is the first, at `RECORDS`;
    /// node n's as received is the (n + 1)th.
    /// Version C's is its word `0x204` (`lemans24` `0xCC0`, `dirtdvls`
    /// `0xE00`, `von2` `0xCA0`, *run*).
    pub fn block(&self) -> usize {
        match self.library() {
            Library::Scud => usize::from(self.board_word(0x404)),
            Library::Lemans => usize::from(self.board_word(0x204)),
        }
    }

    /// Where the link hub reads the node's own block and writes the
    /// received ones, and in what order (`model2::link::source`): `(tx,
    /// rx, layout)`, block k at `rx + block() * k`. The `scud` library's
    /// own block is at `RECORDS` and the received ones after it, its own
    /// last and the others by number going down (layout 4); version C's
    /// own is at `RECORDS` and is received block 0, node (own + k) mod
    /// count's block k (layout 0).
    pub fn hub_slots(&self) -> (usize, usize, u8) {
        let rx = match self.library() {
            Library::Scud => RECORDS + self.block(),
            Library::Lemans => RECORDS,
        };
        (RECORDS, rx, layout_of(RECORDS, rx))
    }
}

/// The order of the received blocks (`model2::link::source`) on a board
/// whose own block is at `tx` and whose first received block is at `rx`
/// (a set's `romset::LinkPlay`, or [`NetBoard::hub_slots`]): version C's
/// own block is its received block 0 (`tx` = `rx`), the others after it by
/// number going up, layout 0; the `scud` library's own is sent from before
/// the received blocks and comes back last, [`LAYOUT`]. The board's two
/// programs, not a game's: the player and the link runs set their hubs by
/// it before the board has a program to say so.
pub fn layout_of(tx: usize, rx: usize) -> u8 {
    if tx == rx {
        0
    } else {
        LAYOUT
    }
}

/// Where version A's blocks start in the shared memory: the node's own,
/// to send, then each node's as received.
pub const RECORDS: usize = 0x0100;

/// The order of the received blocks, as the link hub numbers its layouts
/// (`model2::link::source`): the node's own last, the others by number
/// going down from it, as the `scud` library indexes its slots
/// (docs/model3-link.md section 2.6). The board's, not a game's.
pub const LAYOUT: u8 = 4;

// Save states: what the board holds and where its program is, and the
// ring it reports (`nodes`, `node`: a hub's, which set them when the link
// came up). Whether it is joined to a hub, and its library (from the
// program), are the machine's make-up and stay as they are.
state::fields!(NetBoard {
    shared,
    program,
    done,
    command,
    status,
    running,
    latch,
    started,
    commands,
    frames,
    ticks,
    start_frame,
    nodes,
    node
});

/// The link hub's port (`romset::link_port::LinkPort`): the flags are the
/// board's start and role, the memory the hub reads the own block from and
/// writes the others' into is the shared memory, where `hub_slots` says.
impl romset::link_port::LinkPort for NetBoard {
    fn link_flags(&self) -> (bool, bool, u64) {
        (self.started, self.started && self.master(), if self.started { self.start_frame } else { 0 })
    }

    fn set_link_flags(&mut self, started: bool, _master: bool, start_frame: u64) {
        // The role is the board's word, in its memory already.
        (self.started, self.start_frame) = (started, start_frame);
    }

    fn link_ram(&self) -> Option<&[u8]> {
        Some(&self.shared[..])
    }

    /// The hub's ID is the node's 0-based number (its layout 2); the
    /// status numbers nodes from 1.
    fn link_set_ready(&mut self, ready: bool, id: u8, total: u8) {
        if ready {
            (self.nodes, self.node) = (total, id + 1);
        }
        if !self.started {
            return;
        }
        let status = if ready { self.up_status() } else { self.looking_status() };
        self.status = status;
    }

    fn link_rx_write_at(&mut self, rx: usize, block: usize, k: usize, data: &[u8]) {
        let at = rx + block * k;
        if let Some(d) = self.shared.get_mut(at..at + data.len()) {
            d.copy_from_slice(data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32-bit `stwbrx` of `v` to register `offset`, as the bus sees it.
    fn stwbrx(b: &mut NetBoard, offset: u32, v: u32) {
        b.write(REGISTERS + offset, 4, v.swap_bytes());
    }

    fn lwbrx(b: &NetBoard, offset: u32) -> u32 {
        b.read(REGISTERS + offset, 4).swap_bytes()
    }

    #[test]
    fn registers_are_little_endian_half_words() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, RESET, 0xffff_ffff);
        b.set_register(DONE, 0x1234);
        // The low half of the word, its low byte first.
        assert_eq!(b.read(REGISTERS + DONE, 4), 0x3412_0000);
        assert_eq!(lwbrx(&b, DONE), 0x1234);
        assert_eq!(b.read(REGISTERS + DONE, 1), 0x34);
        assert_eq!(b.read(REGISTERS + DONE + 1, 1), 0x12);
        assert_eq!(b.read(REGISTERS + DONE + 2, 2), 0);
        // A half-word write of the low byte alone.
        b.write(REGISTERS + DONE, 1, 0x56);
        assert_eq!(lwbrx(&b, DONE), 0x1256);
        // Registers nothing is known of keep nothing.
        stwbrx(&mut b, 0x0200, 0xbeef);
        assert_eq!(lwbrx(&b, 0x0200), 0);
    }

    #[test]
    fn memories_keep_what_is_written() {
        let mut b = NetBoard::default();
        b.write(SHARED, 4, 0x5555_5555);
        assert_eq!(b.read(SHARED, 4), 0x5555_5555);
        b.write(SHARED + 0xfffc, 4, 0xdeb0_0bed);
        assert_eq!(b.read(SHARED + 0xfffe, 2), 0x0bed);
        b.write(PROGRAM, 4, 0xaaaa_0000);
        assert_eq!(b.read(PROGRAM, 4), 0xaaaa_0000);
        assert!(NetBoard::has(PROGRAM + 0x1_fffc, 4));
        assert!(!NetBoard::has(END - 2, 4));
        assert!(!NetBoard::has(SHARED - 4, 4));
    }

    #[test]
    fn commands_are_answered_only_while_it_runs() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, COMMAND, 0x8000);
        assert_eq!(lwbrx(&b, COMMAND), 0, "it runs from power on");
        stwbrx(&mut b, DONE, 0);
        stwbrx(&mut b, RESET, 0);
        stwbrx(&mut b, COMMAND, 0x8000);
        assert_eq!(lwbrx(&b, COMMAND), 0x8000, "held in reset: busy stays");
        assert_eq!(lwbrx(&b, DONE), 0);
        stwbrx(&mut b, RESET, 0xffff_ffff);
        assert_eq!(lwbrx(&b, STATUS), u32::from(STATUS_STARTING));
        // The command sent while it was held is answered as it starts.
        assert_eq!((lwbrx(&b, COMMAND), lwbrx(&b, DONE)), (0, 1));
        stwbrx(&mut b, DONE, 0);
        for c in [0x8000, 0x9000] {
            stwbrx(&mut b, COMMAND, c);
            assert_eq!(lwbrx(&b, COMMAND), 0, "{c:#x}");
            assert_eq!(lwbrx(&b, DONE) & 1, 1);
            stwbrx(&mut b, DONE, 0);
        }
        b.write(SHARED + 0x40, 4, 0x1234_5678);
        stwbrx(&mut b, COMMAND, 0xa000);
        assert_eq!(b.read(SHARED + 0x40, 4), 0, "cleared");
        stwbrx(&mut b, COMMAND, 0xb001);
        assert_eq!(b.latch, 1);
        stwbrx(&mut b, COMMAND, 0xb000);
        assert_eq!(b.latch, 0);
        // Written without busy, a command is only kept.
        stwbrx(&mut b, COMMAND, 0x7000);
        assert_eq!(lwbrx(&b, COMMAND), 0x7000);
        assert_eq!(b.commands, 7);
        stwbrx(&mut b, RESET, 0);
        assert_eq!((lwbrx(&b, STATUS), lwbrx(&b, COMMAND), lwbrx(&b, DONE)), (0, 0, 0));
    }

    #[test]
    fn the_network_starts_as_one_node() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, RESET, 0xffff_ffff);
        b.frame();
        assert_eq!(b.read(SHARED + 4, 2), 0, "no beat before it starts");
        stwbrx(&mut b, COMMAND, 0xf000);
        // Up, one node, node 1.
        assert_eq!(lwbrx(&b, STATUS), 0x2021);
        let mut lemans = NetBoard { nodes: 2, node: 1, ..NetBoard::alone() };
        lemans.write(PROGRAM + 0x14, 4, 0x0018_0000);
        assert_eq!(lemans.library(), Library::Lemans);
        assert_eq!(lemans.up_status(), 0x0100, "the count less one, the number from 0");
        assert_eq!(NetBoard { node: 2, ..lemans.clone() }.up_status(), 0x0101);
        // `dirtdvls`' program: its `or.w #$7400,d1` anywhere in it.
        lemans.write(PROGRAM + 4 * 0x1218 / 2, 4, 0x7c82_0000);
        lemans.write(PROGRAM + 4 * 0x121a / 2, 4, 0x0074_0000);
        assert_eq!(lemans.up_status(), 0x7410);
        assert_eq!(NetBoard { nodes: 4, node: 3, ..lemans.clone() }.up_status(), 0x7432);
        let scud = NetBoard { nodes: 3, node: 2, ..NetBoard::default() };
        assert_eq!(scud.up_status(), 0x2000 | 3 << 5 | 2);
    }

    #[test]
    fn version_c_starts_by_itself() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, RESET, 0);
        // Its vectors as uploaded: stack 0xFF00, reset 0x800, bus error 0x1800.
        for (k, w) in [0u32, 0x00ff_0000, 0, 0x0008_0000, 0, 0x0018_0000].into_iter().enumerate() {
            b.write(PROGRAM + 4 * k as u32, 4, w);
        }
        assert_eq!((b.board_long(0), b.board_long(4), b.board_long(8)), (0xff00, 0x800, 0x1800));
        b.frame();
        assert_eq!(lwbrx(&b, STATUS), 0, "held");
        b.write(REGISTERS + RESET, 1, 0xff);
        assert_eq!(lwbrx(&b, STATUS), u32::from(STATUS_STARTING));
        b.frame();
        assert_eq!(lwbrx(&b, STATUS), 0, "a ring of one: no other node, which the games take for still looking");
        b.frame();
        assert_eq!((b.read(SHARED, 4), b.read(SHARED + 4, 4)), (0, 0x0001_0000), "the beat alone");
        assert_eq!(b.read(SHARED + 0x70, 2), 0);
    }

    #[test]
    fn a_frame_beats_and_brings_the_record_round() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, RESET, 1);
        stwbrx(&mut b, COMMAND, 0xf000);
        // `scud`'s blocks: 0x400 bytes (the board's word at 0x404).
        b.write(PROGRAM + 0x808, 4, 0x0004_0000);
        assert_eq!(b.block(), 0x400);
        b.write(SHARED + 0x104, 4, 0xcafe_f00d);
        b.write(SHARED + 0x140, 2, 0x0007);
        b.frame();
        b.frame();
        assert_eq!(b.read(SHARED + 4, 2), 2);
        assert_eq!(b.read(SHARED + 0x70, 2), 2);
        assert_eq!(b.read(SHARED + 0x504, 4), 0xcafe_f00d);
        assert_eq!(b.read(SHARED + 0x540, 2), 0x0007);
    }

    #[test]
    fn joined_to_a_hub_it_looks_until_the_hub_says_the_link_is_up() {
        use romset::link_port::LinkPort;
        let mut b = NetBoard::default().join();
        stwbrx(&mut b, RESET, 1);
        // A slave (the board's word 0x400 is 1) of blocks of 0x400 bytes.
        b.write(PROGRAM + 0x800, 4, 0x0001_0000);
        b.write(PROGRAM + 0x808, 4, 0x0004_0000);
        b.frame();
        assert_eq!(b.link_flags(), (false, false, 0));
        stwbrx(&mut b, COMMAND, 0xf000);
        assert_eq!(lwbrx(&b, STATUS), 0, "still looking");
        assert_eq!(b.link_flags(), (true, false, 1));
        b.write(SHARED + 0x104, 4, 0x1234_5678);
        b.frame();
        assert_eq!(b.read(SHARED + 0x504, 4), 0, "the hub, not the board, brings blocks round");
        assert_eq!(b.link_ram().map(<[u8]>::len), Some(SHARED_SIZE));
        b.link_set_ready(true, 1, 2);
        assert_eq!(lwbrx(&b, STATUS), 0x2000 | 2 << 5 | 2, "up, 2 nodes, node 2");
        b.link_rx_write_at(RECORDS + 0x400, 0x400, 1, &[0xab; 4]);
        assert_eq!(b.read(SHARED + 0x900, 4), 0xabab_abab);
        b.link_set_ready(false, 1, 2);
        assert_eq!(lwbrx(&b, STATUS), 0, "down: looking again");
        // The master's role word.
        b.write(PROGRAM + 0x800, 4, 0);
        assert!(b.link_flags().1);
    }

    #[test]
    fn version_c_joined_takes_its_role_size_and_slots_from_the_program() {
        use romset::link_port::LinkPort;
        let mut b = NetBoard::default().join();
        stwbrx(&mut b, RESET, 0);
        b.write(PROGRAM + 0x14, 4, 0x0018_0000);
        // `lemans24`'s role (a slave) and block size, as its library writes them.
        b.write(PROGRAM + 0x400, 4, 0x0100_0000);
        b.write(PROGRAM + 0x408, 4, 0xc00c_0000);
        assert_eq!((b.master(), b.block(), b.hub_slots()), (false, 0xcc0, (RECORDS, RECORDS, 0)));
        stwbrx(&mut b, RESET, 0xffff_ffff);
        b.frame();
        assert_eq!(b.link_flags(), (true, false, 1));
        assert_eq!(lwbrx(&b, STATUS), 0, "looking");
        b.link_set_ready(true, 1, 2);
        assert_eq!(lwbrx(&b, STATUS), 0x0101, "up: 2 nodes, node 1 from 0");
        b.write(PROGRAM + 0x400, 4, 0);
        assert!(b.master());
        assert!(b.link_ram().is_some());
    }

    #[test]
    fn its_state_round_trips() {
        let mut b = NetBoard::default();
        stwbrx(&mut b, RESET, 1);
        stwbrx(&mut b, COMMAND, 0xf000);
        b.write(PROGRAM + 8, 4, 0x1111_2222);
        b.frame();
        let bytes = state::to_bytes(&b);
        let mut c = NetBoard::default();
        state::State::load(&mut c, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(state::to_bytes(&c), bytes);
        assert_eq!(lwbrx(&c, STATUS), 0x2021);
        assert_eq!(c.read(PROGRAM + 8, 4), 0x1111_2222);
    }
}
