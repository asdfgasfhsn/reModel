//! Save states (docs/hw/model3.md, "Save states"): the whole machine,
//! and the set's sound boards beside it, to go on from later exactly as
//! it would have gone on.
//!
//! A state is loaded into a machine built from the same set's ROMs, in
//! place (`state`): what it leaves out keeps the value it has there. Left
//! out are the ROMs (the program, the data ROM, the model ROM and the
//! sound boards' programs and samples), the board and its settings, the
//! logs and counts kept for reports, the JIT's translated code (what was
//! made from the RAM is forgotten on load) and what was latched for a
//! picture. In: the processor, the RAM and backup memory, every device's
//! registers and memories (the 3D hardware's memories and the sheets of
//! pictures the game has placed, the 2D device's), the SCSI chip, the
//! later board's copy device, the serial port, the EEPROM, the clock, the
//! scan chain, the inputs, the frame and status timing, and what the
//! wait-loop skipping goes by.
//!
//! A state file (`encode`) is a few lines of text saying what it is,
//! its format, the reModel that wrote it and what it is of (the set, the
//! board, the program; and the player's cheats that were on, if any were),
//! then the rest zlib-compressed: the machine's state
//! and, if they were saved with it, the sound boards'. Two numbers say
//! what a build reads: [`FORMAT`], the file's own layout (its lines), and
//! [`MACHINE`], the layout of the states inside it. A state loads only
//! into a build of the same [`MACHINE`]; older files of the same machine
//! layout load (format 1, which had only the set's line), and anything
//! else is refused with a message saying why (docs/hw/model3.md, "Save
//! states"). The files in `golden/` hold this to account: a change to what
//! a state holds that does not bump [`MACHINE`] fails their tests.

use crate::bus::Board;
use crate::{audio, Machine};
use state::State as _;
use std::sync::OnceLock;

/// The layout of a state file's lines that this build writes, and the
/// newest it reads. Format 1: the set's line only. Format 2: `made-by`,
/// `set`, `board`, `program` and `machine` lines. Format 3: format 2's and
/// a `cheats NAME,NAME` line, the poke table's names of the player's
/// cheats that were on (written only for a state made with one on: one
/// made with none is format 2, byte for byte as before, as on Model 2).
/// Format 4: format 3's lines, its cheats line only if there were cheats
/// on, and a `net-board on` line: a state of a machine with a network
/// board (`Machine::set_net_board`), whose state follows the rest of the
/// machine's (written only for such a state: one without is format 2 or
/// 3, as before).
pub const FORMAT: u32 = 4;

/// The format of a file with no cheats line; with one; of a machine with
/// the network board.
const PLAIN: u32 = 2;
const CHEATS: u32 = 3;
const NET: u32 = 4;

/// The layout of the machine's and the sound boards' states inside a file:
/// bumped whenever a field they save is added, removed, reordered or means
/// something else, and only a state of this layout is loaded. (Format 1
/// files are of layout 1.)
pub const MACHINE: u32 = 2;

const PREFIX: &str = "REMODEL-M3-STATE-";
/// More than any state unpacks to (a machine's is some 30 MB, and link play
/// keeps eight): a small file can't fill the memory.
const MOST_UNPACKED: usize = 1 << 30;

static MADE_BY: OnceLock<&'static str> = OnceLock::new();

/// The reModel version the front end was built as, which the files it
/// writes record (for information and messages; never read back into a
/// machine).
pub fn set_made_by(version: &'static str) {
    let _ = MADE_BY.set(version);
}

/// The version the tests write as, whichever sets it first.
#[cfg(test)]
pub(crate) const TEST_VERSION: &str = "v9.9.9-test";

/// The version [`set_made_by`] gave, as one line.
pub(crate) fn made_by() -> String {
    MADE_BY.get().copied().unwrap_or("unknown").replace(['\n', '\r'], " ")
}

/// What a state is of, beyond its layout: a state of another set, board or
/// program would go on wrongly, so it is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub set: String,
    pub board: Board,
    /// A hash of the program ROM's bytes (another dump of the set's
    /// program, a different program).
    pub program: u64,
    /// The machine has a network board (`Machine::set_net_board`), whose
    /// state follows the rest.
    pub net: bool,
}

impl Identity {
    /// The identity of a state of `machine`, built from `set`'s ROMs.
    pub fn of(set: &str, machine: &Machine) -> Identity {
        Identity {
            set: set.into(),
            board: machine.bus.board,
            program: program_hash(&machine.bus.roms.program),
            net: machine.bus.net.is_some(),
        }
    }
}

/// FNV-1a over the program's bytes, eight at a time.
pub(crate) fn program_hash(program: &[u8]) -> u64 {
    let (words, rest) = program.as_chunks::<8>();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for w in words.iter().map(|c| u64::from_le_bytes(*c)).chain(rest.iter().map(|&b| u64::from(b))) {
        hash = (hash ^ w).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn board_name(board: Board) -> &'static str {
    match board {
        Board::First => "first",
        Board::Later => "later",
    }
}

impl Machine {
    /// The machine's state, to load into one built from the same set
    /// with [`Machine::load_state`].
    pub fn save_state(&self) -> Vec<u8> {
        let mut w = state::Writer::default();
        state::State::save(&self.cpu, &mut w);
        (self.frames, self.next_frame, self.next_flip).save(&mut w);
        self.idle.save(&mut w);
        self.bus.save(&mut w);
        // The network board after the rest, only when there is one: a
        // machine without one saves as before.
        if let Some(net) = &self.bus.net {
            net.save(&mut w);
        }
        w.buf
    }

    /// Go on from a state [`Machine::save_state`] gave, of a machine of
    /// the same set. On an error the machine may be partly loaded: build
    /// another.
    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.loads += 1;
        // (The memories are as long as the board's, whatever a state says:
        // the JIT's code and the devices count on it.)
        let sizes: Vec<usize> = self.bus.memories().iter().map(|m| m.len()).collect();
        let loaded = self.load_parts(bytes);
        let mut same = true;
        for (m, size) in self.bus.memories().into_iter().zip(sizes) {
            same &= m.len() == size;
            m.resize(size, 0);
        }
        loaded?;
        if !same || !self.bus.inputs.in_range() {
            self.bus.inputs.reset_dial();
            return Err("the machine's state does not fit this board".into());
        }
        Ok(())
    }

    fn load_parts(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = state::Reader::new(bytes);
        let e = |e: state::Error| e.to_string();
        state::State::load(&mut self.cpu, &mut r).map_err(e)?;
        let mut times = (0u64, 0u64, 0u64);
        times.load(&mut r).map_err(e)?;
        (self.frames, self.next_frame, self.next_flip) = times;
        self.idle.load(&mut r).map_err(e)?;
        self.bus.load(&mut r).map_err(e)?;
        if let Some(net) = &mut self.bus.net {
            net.load(&mut r).map_err(|e| format!("the network board's state: {e}"))?;
        }
        if !r.done() {
            return Err("the machine's state goes on past its end".into());
        }
        // What was translated from the RAM was of another program.
        self.bus.forget_code();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(jit) = &mut self.jit {
            jit.forget_ram();
        }
        Ok(())
    }
}

/// The sound boards: the sound board, and the music board when the set
/// has one (as their own states have them; the mix is a setting).
impl state::State for audio::Sound {
    fn save(&self, w: &mut state::Writer) {
        self.board.save(w);
        match &self.music {
            None => 0u8.save(w),
            Some(audio::Music::Dsb1(b)) => {
                1u8.save(w);
                b.save(w);
            }
            Some(audio::Music::Dsb2(b)) => {
                2u8.save(w);
                b.save(w);
            }
        }
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.board.load(r)?;
        let mut kind = 0u8;
        kind.load(r)?;
        match (kind, &mut self.music) {
            (0, None) => Ok(()),
            (1, Some(audio::Music::Dsb1(b))) => b.load(r),
            (2, Some(audio::Music::Dsb2(b))) => b.load(r),
            _ => Err(state::Error("the state is of another music board".into())),
        }
    }
}

/// What a state file holds.
#[derive(Debug)]
pub struct File {
    pub set: String,
    /// The reModel that wrote it (format 2 on).
    pub made_by: Option<String>,
    pub machine: Vec<u8>,
    pub sound: Option<Vec<u8>>,
    /// The cheats that were on when it was saved, by the poke table's
    /// names (format 3; empty for a state made with none), which a load
    /// turns back on.
    pub cheats: Vec<String>,
}

/// A state file of `id`: the machine's state and the sound boards', and
/// the names of the cheats on (`bus.holds`) when it was made, if any.
pub fn encode(id: &Identity, machine: &[u8], sound: Option<&[u8]>, cheats: &[&str]) -> Vec<u8> {
    let mut w = state::Writer::default();
    machine.to_vec().save(&mut w);
    sound.map(<[u8]>::to_vec).save(&mut w);
    let format = match (id.net, cheats.is_empty()) {
        (true, _) => NET,
        (false, true) => PLAIN,
        (false, false) => CHEATS,
    };
    let mut text = format!(
        "{PREFIX}{format}\nmade-by {}\nset {}\nboard {}\nprogram {:016x}\nmachine {MACHINE}\n",
        made_by(),
        id.set,
        board_name(id.board),
        id.program
    );
    if !cheats.is_empty() {
        text.push_str(&format!("cheats {}\n", cheats.join(",")));
    }
    if id.net {
        text.push_str("net-board on\n");
    }
    let mut file = text.into_bytes();
    file.extend(png::zlib::compress(&w.buf));
    file
}

/// What a file's lines say, as far as they go.
struct Head<'a> {
    format: u32,
    made_by: Option<String>,
    set: Option<String>,
    board: Option<String>,
    program: Option<String>,
    machine: Option<u32>,
    cheats: Vec<String>,
    /// Format 4's `net-board` line, as it reads (`on`).
    net: Option<String>,
    body: &'a [u8],
}

/// Read a file's lines: None if it is not a state file at all.
fn head(file: &[u8]) -> Option<Head<'_>> {
    let rest = file.strip_prefix(PREFIX.as_bytes())?;
    let line = |rest: &mut &[u8]| -> Option<String> {
        let end = rest.iter().take(200).position(|&b| b == b'\n')?;
        let text = String::from_utf8_lossy(&rest[..end]).into_owned();
        *rest = &rest[end + 1..];
        Some(text)
    };
    let mut rest = rest;
    let format = line(&mut rest)?.parse::<u32>().ok().filter(|&n| n >= 1)?;
    let mut h = Head {
        format,
        made_by: None,
        set: None,
        board: None,
        program: None,
        machine: None,
        cheats: Vec::new(),
        net: None,
        body: rest,
    };
    match format {
        1 => {
            h.set = line(&mut rest);
            h.machine = Some(1);
        }
        2..=NET => {
            let mut take = |key: &str| {
                let mut at = rest;
                let value = line(&mut at)?.strip_prefix(key)?.strip_prefix(' ')?.to_string();
                rest = at;
                Some(value)
            };
            h.made_by = take("made-by");
            h.set = h.made_by.as_ref().and_then(|_| take("set"));
            h.board = h.set.as_ref().and_then(|_| take("board"));
            h.program = h.board.as_ref().and_then(|_| take("program"));
            h.machine = h.program.as_ref().and_then(|_| take("machine")).and_then(|n| n.parse().ok());
            if format >= CHEATS {
                // (Cut short, the line is not known: the cheats then are
                // none. Format 4's is there only if there were some.)
                let names = h.machine.and_then(|_| take("cheats")).unwrap_or_default();
                h.cheats = names.split(',').filter(|n| !n.is_empty()).map(str::to_string).collect();
            }
            if format == NET {
                h.net = h.machine.and_then(|_| take("net-board"));
            }
        }
        // A newer format: its second line is still who made it.
        _ => h.made_by = line(&mut rest).and_then(|l| l.strip_prefix("made-by ").map(str::to_string)),
    }
    h.body = rest;
    Some(h)
}

/// What a state file's lines say, read from its first bytes (a few
/// hundred are enough) without decompressing it: for a list of saves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// The file's format ([`FORMAT`]).
    pub format: u32,
    /// The reModel that wrote it (format 2 on).
    pub made_by: Option<String>,
    /// The set it is of.
    pub set: Option<String>,
    /// This build loads it: its format is not newer than this build's and
    /// its machine layout is this build's [`MACHINE`] (it may still be
    /// refused for being of another set, board or program).
    pub loads: bool,
    /// The cheats on when it was saved, by the poke table's names (format
    /// 3; empty for a state made with none).
    pub cheats: Vec<String>,
}

/// What the head of a state file says; None if it is not a Model 3 state.
pub fn info(head_bytes: &[u8]) -> Option<Info> {
    let h = head(head_bytes)?;
    let loads = h.format <= FORMAT && h.machine == Some(MACHINE);
    Some(Info { format: h.format, made_by: h.made_by, set: h.set, loads, cheats: h.cheats })
}

/// The reModel that wrote a file, for a message.
fn by(made_by: Option<&str>, otherwise: &str) -> String {
    made_by.map_or(otherwise.to_string(), |v| format!("reModel {}", v.trim_start_matches('v')))
}

/// What a state file holds, if this build loads it into a machine of `id`;
/// otherwise a message saying why not.
pub fn decode(file: &[u8], id: &Identity) -> Result<File, String> {
    let h = head(file).ok_or("not a reModel Model 3 save state")?;
    let made_by = h.made_by.as_deref();
    if h.format > FORMAT {
        return Err(format!(
            "this save state was made by {} with format {}; this build reads format {FORMAT} and older: update reModel",
            by(made_by, "a newer reModel"),
            h.format
        ));
    }
    let damaged = |what: &str| format!("the save state is damaged: no `{what}` line");
    let set = h.set.ok_or_else(|| damaged("set"))?;
    if h.format >= 2 {
        h.board.as_ref().ok_or_else(|| damaged("board"))?;
        h.program.as_ref().ok_or_else(|| damaged("program"))?;
    }
    let machine = h.machine.ok_or_else(|| damaged("machine"))?;
    if h.format == CHEATS && h.cheats.is_empty() {
        return Err(damaged("cheats"));
    }
    if h.format == NET && h.net.as_deref() != Some("on") {
        return Err(damaged("net-board"));
    }
    if machine < MACHINE {
        return Err(format!(
            "this save state is from an older reModel ({}): its format {machine} is not loaded by this version, which loads format {MACHINE}",
            by(made_by, "before made-by lines")
        ));
    }
    if machine > MACHINE {
        return Err(format!(
            "this save state was made by {} with machine format {machine}; this build loads format {MACHINE}: update reModel",
            by(made_by, "a newer reModel")
        ));
    }
    if set != id.set {
        return Err(romset::catalogue::another_version(&set, &id.set));
    }
    if let Some(board) = h.board.filter(|b| b != board_name(id.board)) {
        return Err(format!(
            "this save state is of {set} on the {board} board, and this build runs it on the {} board",
            board_name(id.board)
        ));
    }
    if h.program.is_some_and(|p| p != format!("{:016x}", id.program)) {
        return Err(format!("this save state is of another program for {set} (another dump of its ROMs)"));
    }
    match (h.net.is_some(), id.net) {
        (true, false) => {
            return Err("this save state is of a machine with the network board, and this one has none \
                        (m3-boot --net-board)"
                .into())
        }
        (false, true) => {
            return Err("this save state is of a machine without the network board, and this one has it".into())
        }
        _ => {}
    }
    let raw =
        png::zlib::decompress_within(h.body, MOST_UNPACKED).map_err(|e| format!("the save state is damaged: {e}"))?;
    let mut r = state::Reader::new(&raw);
    let (mut machine, mut sound) = (Vec::<u8>::new(), None::<Vec<u8>>);
    machine.load(&mut r).and_then(|()| sound.load(&mut r)).map_err(|e| format!("the save state is damaged: {e}"))?;
    if !r.done() {
        return Err("the save state is damaged: it goes on past its end".into());
    }
    Ok(File { set, made_by: h.made_by, machine, sound, cheats: h.cheats })
}

#[cfg(test)]
mod tests;
