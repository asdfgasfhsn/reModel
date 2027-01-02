//! ROM set manifests and loading for Model 2 games.
//!
//! Game data is always user-supplied. A manifest only records the chip names,
//! sizes and SHA-1 hashes needed to recognise a good dump and assemble it into
//! the address spaces the hardware sees.
//!
//! A ROM directory holds sets as MAME does, by set name: `ROOT/<set>.zip`
//! or unpacked in `ROOT/<set>/`. Loose chips directly in `ROOT` also work.

pub mod archive;
pub mod bindings;
pub mod bumps;
pub mod catalogue;
pub mod controls;
pub mod datadir;
pub mod feedback;
pub mod games;
pub mod ground;
pub mod gun_cal;
pub mod kept;
pub mod link_port;
pub mod locate;
pub mod m3kept;
pub mod operator;
pub mod opsettings;
pub mod pokes;
pub mod scopes;
#[cfg(not(target_arch = "wasm32"))]
pub mod sevenz;
pub mod signal_port;
#[cfg(not(target_arch = "wasm32"))]
pub use sevenz::set_decode_threads;
#[cfg(test)]
mod cabinet_tests;
mod sha1;
pub mod variants;
pub mod zip;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use locate::{Candidate, HashCache, Locator};
pub use locate::{ScanAt, Watch};

pub use bindings::Bindings;
pub use bumps::{Bump, BumpReader, Bumps, Jolts};
pub use controls::{
    AnalogInput, ButtonInput, Controls, Dir, Gun, GunSource, InputRole, KeyRamp, PadAxis, PadButton, Reload, RoleKind,
    Shifter, StickDirs, ViewCycle,
};
pub use feedback::{Decoded, Feedback, FfProtocol, Kind as FfKind};
pub use ground::{Ground, Kinds, Speed, Surface, Under};
pub use kept::Kept;
pub use sha1::sha1_hex;
pub use variants::{ChipSwap, Variant, VariantKind};

/// Cabinet boards beyond the Model 2 board itself that the game talks to
/// through the I/O chip, and which protocol they speak. The board model
/// (`model2::drive`) emulates each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveBoard {
    /// Sega Ski Super G's platform drive board: one command byte a frame
    /// on I/O `0x1C00008`, one reply byte on `0x1C00006`; boots with a
    /// `0x00` -> `0xCE` handshake (docs/games/skisuprg.md).
    SkiPlatform,
    /// The steering board EPR-18261 (Sega Touring Car Championship,
    /// Indianapolis 500): one command byte a frame on `0x1C00008`; the game
    /// stores the reply from `0x1C00006` but never checks it
    /// (docs/games/stcc.md; the model is `model2::wheel_board`).
    Wheel {
        /// The offset this game leaves the board at in a race, for a save
        /// state from before the board's commands were kept.
        old_offset: u8,
    },
    /// Manx TT Superbike's deluxe "Active Motion Slider" (the bike's
    /// platform): one command byte a frame on `0x1C00008`, one reply on
    /// `0x1C00006`; boots with a `0xCE` then `0xCD` handshake
    /// (docs/games/manxtt.md).
    MotionSlider,
    /// Rail Chase 2's ride drive board, linked "by network": one command
    /// byte a frame on `0x1C00008`, the reply nibble on `0x1C00006`; boots
    /// with a wire test of eight walking-bit commands (docs/games/rchase2.md).
    RideLink,
}

/// A communication (link) board in the cabinet's expansion slot at
/// `0x1A10000`, which the game talks to for linking cabinets. With none
/// fitted the slot reads as all ones ("no board"); the model
/// (`model2::link`) answers each kind as far as the game's code checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkBoard {
    /// A board with no other cabinet on the link: it reports itself fitted
    /// and idle (`0x1A14000` bit 0 clear, `0x1A14002` bit 7 clear), which
    /// is all a game set to stand-alone checks for (`von`,
    /// docs/games/von.md).
    Idle,
    /// A board whose `0x1A14000` register holds what the game last wrote to it (bit 0 at least),
    /// which `skisuprg`'s board check reads back (write 1: bit 0 reads 1, write 0: it reads 0; an
    /// empty slot reads all ones, so it fails the second half; docs/hw/link-board.md section 17).
    Latch,
}

/// How one game sets up and lays out link play (`docs/hw/link-board.md`): what
/// `model2::link::LinkHub` and `remodel link-run` need to run several machines
/// of it. Per-game data in `games/link.rs`, found with [`games::link_play`].
#[derive(Clone, Copy, Debug)]
pub struct LinkPlay {
    /// Cabinets the game can link (the receive blocks that fit the link RAM
    /// bound it too: 16 KB).
    pub max_nodes: usize,
    /// Where the operator settings live and the record of them.
    pub settings: LinkSettings,
    /// Byte of the record that selects the cabinet's role, and its value for
    /// node 0 (the master), 1, 2, ... (the last repeats for more nodes).
    pub role_off: usize,
    pub roles: &'static [u8],
    /// A byte of the record that numbers the cabinet (`daytona`'s CAR NUMBER:
    /// the node's index, 0-based), if the game has one apart from the role.
    pub car_off: Option<usize>,
    /// Offsets in the link RAM (`0x1A10000`): the game's own block, the
    /// first received block, and the size of a block.
    pub tx: usize,
    pub rx: usize,
    pub block: usize,
    /// The node ID register (`0x1A10002`) holds the node's 0-based number
    /// plus this.
    pub id_base: u8,
    /// Where a block holds the node's state word, if known (logged by
    /// `link-run`), and three floats of position.
    pub state_off: Option<usize>,
    pub pos_off: Option<usize>,
    /// A player who leaves a running session is shown by the hub as a copy of the lowest node still
    /// playing, but for these byte ranges of the block, which stay the leaver's last (its identity
    /// and its car's pose), and, if the block has one, the offset of the word-sum checksum
    /// (the sum of the first 16 words but itself) the copy must have recomputed
    /// (`docs/hw/link-board.md` section 12.3).
    pub ghost_keep: &'static [(usize, usize)],
    pub ghost_sum: Option<usize>,
    /// What the game's own FREE PLAY coin setting changes in the record, if
    /// found (`docs/games/<set>.md`); a game without it has no free play.
    pub free_play: Option<&'static [FreePlayByte]>,
    /// Bytes of a linked node's record that depend on the node and the number of nodes in the
    /// session, beyond the role and `car_off` (`sgt24h`'s LINK MAX must equal the number of
    /// machines): `(node, nodes)` gives (offset, value) pairs.
    pub node_bytes: Option<NodeBytes>,
    /// What the others' game does when the master's cabinet leaves a running session, as far as
    /// it is known (docs/play.md, "When a player leaves"): what the session tells the players.
    pub master_leaves: MasterLeaves,
}

/// What a linked game's other cabinets do when the master's leaves mid-session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasterLeaves {
    /// Not seen.
    Unknown,
    /// Nothing changes: the others race on and play the next game.
    RaceOn,
    /// The race and its results finish, but the next game waits for the master (`srallyc`).
    NextGameWaits,
    /// The race itself never ends: its lap count and finish are the master's (`daytona`,
    /// `daytona2`).
    RaceStalls,
}

impl MasterLeaves {
    /// What a player is told when the master's cabinet has left, if anything beyond the leave.
    pub fn told(self) -> Option<&'static str> {
        match self {
            MasterLeaves::Unknown | MasterLeaves::RaceOn => None,
            MasterLeaves::NextGameWaits => {
                Some("that was the master cabinet: this race finishes, but the next one waits for it")
            }
            MasterLeaves::RaceStalls => {
                Some("that was the master cabinet: the race can't finish without it (leave and host a new game)")
            }
        }
    }
}

/// A function of a node and the session's node count that gives bytes (offset, value) of the node's
/// settings record ([`LinkPlay::node_bytes`]).
pub type NodeBytes = fn(usize, usize) -> Vec<(usize, u8)>;

/// One byte of the settings record the COIN ASSIGNMENT page's FREE PLAY
/// changes: its offset, the value with free play on and the value at the
/// game's defaults.
#[derive(Clone, Copy, Debug)]
pub struct FreePlayByte {
    pub at: usize,
    pub on: u8,
    pub off: u8,
}

impl LinkPlay {
    /// The bytes besides the role that make node `node` of `nodes` what it is: its ID byte
    /// (`car_off`, the node's index) and what [`LinkPlay::node_bytes`] says; `extra` last (a test's).
    pub fn node_set(&self, node: usize, nodes: usize, extra: &[(usize, u8)]) -> Vec<(usize, u8)> {
        let mut set: Vec<(usize, u8)> = self.car_off.map(|o| (o, node as u8)).into_iter().collect();
        if let Some(f) = self.node_bytes {
            set.extend(f(node, nodes));
        }
        set.extend_from_slice(extra);
        set
    }

    /// The bytes that put the game on free play (`on`), as `set` bytes for
    /// [`LinkSettings::image`]; none if the game has no free play data. With
    /// `on` false and a base that already holds every free play byte (a
    /// settings file written by an earlier free play session), the bytes
    /// that undo it, so a session's choice never outlives it.
    pub fn free_play_set(&self, base: Option<&[u8]>, on: bool) -> Vec<(usize, u8)> {
        let Some(fp) = self.free_play else { return vec![] };
        if on {
            return fp.iter().map(|b| (b.at, b.on)).collect();
        }
        match base {
            Some(img) if fp.iter().all(|b| img.get(b.at) == Some(&b.on)) => fp.iter().map(|b| (b.at, b.off)).collect(),
            _ => vec![],
        }
    }

    /// The settings record a linked session starts from (what `LinkSettings::image`
    /// takes as its `base`): the player's own settings file `own` (only a game that keeps
    /// its settings in the EEPROM has one) with free play set as `free` says. None if
    /// that is just the game's defaults.
    pub fn base_with_free_play(&self, own: Option<&[u8]>, free: bool) -> Option<Vec<u8>> {
        self.with_free_play(own.filter(|_| self.settings.store == SettingsStore::Eeprom), free)
    }

    /// The master's settings a network session starts every machine from: the host's own
    /// settings file `file` for the game's store (`eeprom.bin`, `io-settings.bin` or `sram.bin`)
    /// with free play set as `free` says, as [`Self::base_with_free_play`]. `sram` is the host's
    /// `sram.bin`, used only by a game whose image runs past the EEPROM into the backup SRAM
    /// (`sgt24h`: its coin settings). A file that is not this game's record (wrong size, another
    /// set's or version's record, a failed checksum or marker) is not used: that part starts from
    /// the defaults, and the reason comes back to be logged. A missing file is the defaults, with
    /// nothing to say.
    pub fn host_base(&self, file: Option<&[u8]>, sram: Option<&[u8]>, free: bool) -> (Option<Vec<u8>>, Option<String>) {
        let mut why: Vec<String> = vec![];
        // A file that was never written (all ones: the game has not saved yet) is the defaults.
        let blank = |f: &[u8]| {
            self.settings.store == SettingsStore::Eeprom && f.len() == EEPROM_BYTES && f.iter().all(|&b| b == 0xff)
        };
        let mut own: Option<Vec<u8>> = match file.filter(|f| !blank(f)).map(|f| self.own_record(f)) {
            None => None,
            Some(Ok(r)) => Some(r.to_vec()),
            Some(Err(e)) => {
                why.push(e);
                None
            }
        };
        if self.has_sram_part() {
            match sram.map(|f| self.own_sram_part(f)) {
                None => {}
                Some(Ok(part)) => {
                    let mut img = own.take().unwrap_or_else(|| self.settings.record.to_vec());
                    img.resize(self.settings.size, self.settings.fill);
                    img[EEPROM_BYTES..].copy_from_slice(part);
                    own = Some(img);
                }
                Some(Err(e)) => why.push(format!("sram.bin: {e}")),
            }
        }
        (self.with_free_play(own.as_deref(), free), (!why.is_empty()).then(|| why.join("; ")))
    }

    /// Whether this game's settings image runs past the EEPROM into the backup SRAM.
    pub fn has_sram_part(&self) -> bool {
        self.settings.store == SettingsStore::Eeprom && self.settings.size > EEPROM_BYTES
    }

    /// The SRAM part of the image in a host's `sram.bin`: the file's size and the marker the
    /// part starts with (the default image's first two bytes) are the game's.
    fn own_sram_part<'a>(&self, file: &'a [u8]) -> Result<&'a [u8], String> {
        let n = self.settings.size - EEPROM_BYTES;
        if file.len() != crate::kept::SRAM_BYTES {
            return Err(format!("{} bytes, not {}", file.len(), crate::kept::SRAM_BYTES));
        }
        if file[..2] != self.settings.record[EEPROM_BYTES..EEPROM_BYTES + 2] {
            return Err("the game's marker is not at its start".into());
        }
        Ok(&file[..n])
    }

    /// The part of `file`, a settings file of the game's store, that is a record of this game's
    /// version: for the EEPROM what fits it (as before), for the I/O board's record and the
    /// backup SRAM the bytes of the image, if the file's size, its header and its checksum
    /// are the game's.
    fn own_record<'a>(&self, file: &'a [u8]) -> Result<&'a [u8], String> {
        let s = &self.settings;
        let (size, head) = match s.store {
            SettingsStore::Eeprom => {
                // The 93C46's file is exactly its 128 bytes. The record's header (the magic and the
                // game's version word, or for the records that start with their checksum the length
                // word after it) and its checksum, in every copy, are the game's own check of it.
                if file.len() != EEPROM_BYTES {
                    return Err(format!("{} bytes, not {EEPROM_BYTES}", file.len()));
                }
                let head = if s.crc.at >= 8 { 0..8 } else { 2..4 };
                if file[head.clone()] != s.record[head.clone()] {
                    return Err(format!(
                        "its record is another set's or version's (header {:02x?}, this game's {:02x?})",
                        &file[head.clone()],
                        &s.record[head]
                    ));
                }
                s.crc.accepted(file, s.record)?;
                return Ok(file);
            }
            SettingsStore::IoBoard => (crate::kept::IO_BYTES, 8),
            SettingsStore::BackupRam => (crate::kept::SRAM_BYTES, 16),
            SettingsStore::Model3Kept | SettingsStore::Model3Backup => {
                return Err("a Model 3 cabinet's settings are its kept file".into())
            }
        };
        if file.len() != size {
            return Err(format!("{} bytes, not {size}", file.len()));
        }
        if file[..head] != s.record[..head] {
            return Err(format!(
                "its record is another set's or version's (header {:02x?}, this game's {:02x?})",
                &file[..head],
                &s.record[..head]
            ));
        }
        let rec = &file[..s.size];
        s.crc.check(rec).map_err(|e| format!("checksum: {e}"))?;
        Ok(rec)
    }

    /// `base` (or the defaults) with settings byte `at` set to `v`, the checksum fixed (a test's
    /// settings: a host whose setting is not the default).
    pub fn with_byte(&self, base: Option<&[u8]>, at: usize, v: u8) -> Vec<u8> {
        let role = base.and_then(|b| b.get(self.role_off).copied()).unwrap_or(self.settings.record[self.role_off]);
        self.settings.image(base, self.role_off, role, &[(at, v)])
    }

    /// `base` with free play set as `free` says, whatever the store (a test's settings file).
    pub fn with_free_play(&self, own: Option<&[u8]>, free: bool) -> Option<Vec<u8>> {
        let set = self.free_play_set(own, free);
        if set.is_empty() {
            return own.map(<[u8]>::to_vec);
        }
        let role = own.and_then(|b| b.get(self.role_off).copied()).unwrap_or(self.settings.record[self.role_off]);
        Some(self.settings.image(own, self.role_off, role, &set))
    }

    /// Take free play out of a settings image a session saved, if it is exactly
    /// what [`Self::free_play_set`] put in (checksum fixed): a session's free play
    /// is not kept in the player's own settings.
    pub fn unset_free_play(&self, image: &mut [u8]) {
        let set = self.free_play_set(Some(image), false);
        for &(o, v) in &set {
            image[o] = v;
        }
        if !set.is_empty() {
            self.settings.crc.fix(image);
        }
    }
}

/// The EEPROM's size in bytes. A settings image longer than this carries, from here on, the first
/// bytes of the backup SRAM (`sgt24h`, whose coin settings are there).
pub const EEPROM_BYTES: usize = 128;

/// The record of operator settings a game keeps, and where.
#[derive(Clone, Copy, Debug)]
pub struct LinkSettings {
    pub store: SettingsStore,
    /// The record at its defaults, with the role set to stand-alone; the
    /// rest of the store is filled with `fill`.
    pub record: &'static [u8],
    pub fill: u8,
    /// The size of the store image.
    pub size: usize,
    pub crc: RecordCrc,
    /// The bits of the role byte that are the role. `0xff` where the whole byte is (the usual); `stcc`'s
    /// byte holds LINK TYPE in bits 5-7 and other settings (COUNTRY) in the rest, which stay as the base
    /// has them.
    pub role_mask: u8,
}

/// Where a game keeps its operator settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsStore {
    /// The 93C46 EEPROM, 128 bytes (`srallyc`: the 2A boards).
    Eeprom,
    /// The original Model 2's I/O board buffer at `0x1C00200`, 128 bytes,
    /// byte N at word N (`daytona`).
    IoBoard,
    /// The battery-backed SRAM at `0x1D00000` (`von`): the image is the start of it, the
    /// rest keeps its power-on ones.
    BackupRam,
    /// A Model 3 cabinet's kept file (`model3::kept`: its EEPROM, backup memory and clock). The
    /// role is the game's own setting, made in its test menu and kept there
    /// (docs/model3-link.md, section 5): link play takes each cabinet's file as it is and
    /// patches nothing, so the entry's record is empty.
    Model3Kept,
    /// A Model 3 cabinet's kept file's backup memory (its `backup` section, 128 KiB, as the
    /// file holds it): a game that keeps its test menu's settings there and not in the
    /// EEPROM (`vf3a`). Model 2's `BackupRam` beside `Eeprom`, for the second board.
    Model3Backup,
}

impl SettingsStore {
    /// A Model 3 cabinet's: kept in its kept file.
    pub fn model3(self) -> bool {
        matches!(self, SettingsStore::Model3Kept | SettingsStore::Model3Backup)
    }
}

/// How a record's checksum is computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SumKind {
    /// CRC-16, CCITT polynomial `0x1021`, MSB first, start value `init`
    /// (low 16 bits), complemented if `complement` (`srallyc`, `manxtt`,
    /// `daytona`).
    Ccitt,
    /// The shifting checksum of the "S32A" records (`docs/hw/eeprom-records.md`
    /// section 2): a 32-bit register started at `init`, whose low byte takes
    /// each data byte, shifted left eight times a byte with `0x10210000`
    /// added whenever a 1 leaves the top (an addition, not an exclusive or),
    /// the result the top 16 bits.
    S32a,
    /// The low 16 bits of the sum of the bytes (`sgt24h`'s record).
    ByteSum,
    /// `von`'s settings in the backup SRAM (`docs/hw/link-board.md` section 15.2): a table-driven
    /// CRC-16 (the CCITT table) over a 32-bit register started at `init`; each byte is added to
    /// the register, which is shifted left eight bits and has the table entry of its old top
    /// byte exclusive-ored into bits 16-31; the result is the table entry of the top byte
    /// exclusive-ored with the register's bits 8-23.
    Table,
}

/// A record's checksum over bytes `from..to`, stored at `at` low byte first
/// ([`SumKind`]). `copy` is the size of the record that starts at `at`
/// when the store keeps a second, identical copy right after it (the "S32A"
/// records): [`RecordCrc::fix`] then rewrites the copy as well.
#[derive(Clone, Copy, Debug)]
pub struct RecordCrc {
    pub kind: SumKind,
    pub at: usize,
    pub from: usize,
    pub to: usize,
    pub init: u32,
    pub complement: bool,
    pub copy: Option<usize>,
    /// Offset in the record of a 2-byte marker the second copy has zeroed (`sgt24h`: the
    /// first copy carries `0xAD85`, the copy zeros, each with its own checksum).
    pub copy_clear: Option<usize>,
}

impl RecordCrc {
    /// A CCITT checksum (the `srallyc` kind), no second copy.
    pub const fn ccitt(at: usize, from: usize, to: usize, init: u16, complement: bool) -> Self {
        RecordCrc { kind: SumKind::Ccitt, at, from, to, init: init as u32, complement, copy: None, copy_clear: None }
    }

    /// An "S32A" record's checksum (`docs/hw/eeprom-records.md`): the record is `size` bytes
    /// from `at` (checksum word first) and repeated right after; `len` bytes after the
    /// checksum word's two are fed to the shifting sum, started at `init`.
    pub const fn s32a(at: usize, size: usize, len: usize, init: u32) -> Self {
        RecordCrc {
            kind: SumKind::S32a,
            at,
            from: at + 2,
            to: at + 2 + len,
            init,
            complement: false,
            copy: Some(size),
            copy_clear: None,
        }
    }

    /// `sgt24h`'s record: the byte sum of the `len` bytes after the checksum word, the record
    /// `size` bytes from `at`, repeated right after with the 2 bytes `clear` into the record
    /// zeroed (`docs/hw/eeprom-records.md` section 3).
    pub const fn byte_sum(at: usize, size: usize, len: usize, clear: usize) -> Self {
        RecordCrc {
            kind: SumKind::ByteSum,
            at,
            from: at + 2,
            to: at + 2 + len,
            init: 0,
            complement: false,
            copy: Some(size),
            copy_clear: Some(clear),
        }
    }

    /// `von`'s settings checksum ([`SumKind::Table`]): the word at `at` covers `from..to`; the
    /// record (`copy` bytes, header included) is repeated right after.
    pub const fn table(at: usize, from: usize, to: usize, init: u32, copy: usize) -> Self {
        RecordCrc { kind: SumKind::Table, at, from, to, init, complement: false, copy: Some(copy), copy_clear: None }
    }

    pub fn compute(&self, image: &[u8]) -> u16 {
        let data = &image[self.from..self.to];
        match self.kind {
            SumKind::Ccitt => {
                let mut c = self.init as u16;
                for &x in data {
                    c ^= (x as u16) << 8;
                    for _ in 0..8 {
                        c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
                    }
                }
                if self.complement {
                    !c
                } else {
                    c
                }
            }
            SumKind::S32a => {
                let mut r = self.init;
                for &x in data {
                    r = (r & 0xffff_ff00).wrapping_add(x as u32);
                    for _ in 0..8 {
                        r = if r & 0x8000_0000 == 0 { r << 1 } else { (r << 1).wrapping_add(0x1021_0000) };
                    }
                }
                (r >> 16) as u16
            }
            SumKind::Table => {
                let table = |i: u32| -> u32 {
                    let mut c = (i & 0xff) << 8;
                    for _ in 0..8 {
                        c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
                    }
                    c & 0xffff
                };
                let mut r = self.init;
                for &x in data {
                    r = (r.wrapping_add(x as u32) << 8) ^ (table(r >> 24) << 16);
                }
                (table(r >> 24) ^ (r << 8 >> 16)) as u16
            }
            SumKind::ByteSum => data.iter().fold(0u16, |a, &x| a.wrapping_add(x as u16)),
        }
    }

    /// Whether the checksum stored in the image (and in the second copy, if the store has
    /// one) is the one the data gives: `Err` names the copy and both values.
    pub fn check(&self, image: &[u8]) -> Result<(), String> {
        let copies = 1 + self.copy.is_some() as usize;
        for c in 0..copies {
            let n = c * self.copy.unwrap_or(0);
            let me = RecordCrc { at: self.at + n, from: self.from + n, to: self.to + n, ..*self };
            let stored = u16::from_le_bytes([image[me.at], image[me.at + 1]]);
            let got = me.compute(image);
            if stored != got {
                return Err(format!("copy {c} (at {:#x}): stored {stored:#06x}, computed {got:#06x}", me.at));
            }
        }
        Ok(())
    }

    /// Whether the game itself keeps `image` as its record, `record` being the game's own
    /// default one: for the records whose checksum the game checks, [`Self::check`]; for
    /// [`SumKind::ByteSum`] (`sgt24h`), where the game keeps a record with a stale sum (its test
    /// menu saves a changed setting under the defaults' sum) and decides by the marker word in
    /// the first copy, that marker.
    pub fn accepted(&self, image: &[u8], record: &[u8]) -> Result<(), String> {
        match (self.kind, self.copy_clear) {
            (SumKind::ByteSum, Some(m)) => {
                let at = self.at + m;
                if image[at..at + 2] == record[at..at + 2] {
                    Ok(())
                } else {
                    Err(format!("the game's marker is not in the first copy (at {at:#x})"))
                }
            }
            _ => self.check(image).map_err(|e| format!("checksum: {e}")),
        }
    }

    /// Store the checksum in the image (and rewrite the second copy from the first).
    pub fn fix(&self, image: &mut [u8]) {
        let c = self.compute(image);
        image[self.at] = c as u8;
        image[self.at + 1] = (c >> 8) as u8;
        if let Some(n) = self.copy {
            // The copy ends where the image does: a record whose second copy is its last
            // (`von`'s) is copied up to the image's end.
            let len = n.min(image.len().saturating_sub(self.at + n));
            image.copy_within(self.at..self.at + len, self.at + n);
            if let Some(m) = self.copy_clear {
                image[self.at + n + m] = 0;
                image[self.at + n + m + 1] = 0;
                let me = RecordCrc { at: self.at + n, from: self.from + n, to: self.to + n, ..*self };
                let c = me.compute(image);
                image[me.at] = c as u8;
                image[me.at + 1] = (c >> 8) as u8;
            }
        }
    }
}

impl LinkSettings {
    /// The store's image for a node: `base` (a settings file) or the
    /// defaults, the role byte set, `set` bytes (offset, value) applied, the
    /// checksum fixed.
    pub fn image(&self, base: Option<&[u8]>, role_off: usize, role: u8, set: &[(usize, u8)]) -> Vec<u8> {
        let mut e = vec![self.fill; self.size];
        // The record's own bytes under whatever the settings file has (its EEPROM only: a file
        // shorter than the image leaves the rest, the backup SRAM of `sgt24h`, as the record has it).
        e[..self.record.len()].copy_from_slice(self.record);
        if let Some(b) = base {
            e[..b.len().min(self.size)].copy_from_slice(&b[..b.len().min(self.size)]);
        }
        e[role_off] = (e[role_off] & !self.role_mask) | (role & self.role_mask);
        for &(o, v) in set {
            if o < self.size {
                e[o] = v;
            }
        }
        self.crc.fix(&mut e);
        e
    }
}

/// A device on the board's expansion bus at `0x1D80000` that the game
/// checks at boot (`model2::protection`). The game sends it a block of
/// data (and, on [`ProtectionInterface::Tables`], two tables) and compares
/// the stream it reads back with bytes in its own program ROM. How the
/// device turns one into the other isn't known, so the board model answers
/// each request with those bytes, read from the ROM at run time. This
/// answers the check; it doesn't model what the device computes for
/// anything else.
#[derive(Clone, Copy, Debug)]
pub struct Protection {
    pub interface: ProtectionInterface,
    pub replies: &'static [ProtectionReply],
}

/// The registers the game drives its [`Protection`] device through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionInterface {
    /// `0x1D80000-0x1D87FFF`: a command at `0x1D84000`, the block, two
    /// tables through `0x1D87FF4/6`, started at `0x1D87FF2`, the answer at
    /// `0x1D87FF8`, status `0xFFF0` at `0x1D8400C` (`doa`,
    /// docs/hw/model2b.md).
    Tables,
    /// The block in RAM at `0x1D80000`, then from `0x1D90000`: its
    /// halfword offset at `+8`, a key at `+0xC` that starts the device,
    /// the answer at `+0xE`, busy in bit 0 of `+0` (`dynamcop`,
    /// docs/hw/model2a.md; `zerogun`, docs/hw/model2b.md).
    Keyed,
}

/// One request the game makes of its [`Protection`] device, and the answer.
#[derive(Clone, Copy, Debug)]
pub struct ProtectionReply {
    /// The value the game writes to the command register (`0x1D84000`)
    /// before the request, or the key that starts it (`0x1D9000C`).
    pub command: u16,
    /// The halfword offset into the device's RAM the request names (the
    /// value written to `0x1D87FF2` or `0x1D90008`), where it tells
    /// requests apart: `zerogun` sends the same key with two pieces of its
    /// block. `None` matches any offset.
    pub offset: Option<u16>,
    /// Where the answer is in the program ROM (i960 address) and how many
    /// bytes long: the bytes the game compares the device's stream with.
    pub rom: u32,
    pub len: u32,
}

/// A data line of a polygon ROM chip that reads some of its 1 bits as 0
/// in the only dump there is (a bad dump; the hash is still the one
/// [`RomFile::sha1`] checks). Loading restores what can be restored: the
/// low half's link bits 8 and 9 of a polygon's attribute word, from their
/// copy in bits 23 and 24 (the high chip of the pair), which every intact
/// polygon ROM keeps equal ([`repair_link_bits`]). A float word that lost
/// the bit stays off by that mantissa bit (at most 2^-14 relative for bit
/// 9 of the low half).
#[derive(Clone, Copy, Debug)]
pub struct Dropout {
    /// The chip: the low half of a [`Role::Polygons`] pair.
    pub chip: &'static str,
    /// The data line, 8 or 9.
    pub bit: u8,
}

/// Model 2 board revisions. They share the i960 main CPU and sound system;
/// the geometry processor differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Model2,
    Model2A,
    Model2B,
    Model2C,
    /// Not yet confirmed from the program code.
    Unconfirmed,
}

impl Board {
    /// The board's name as Sega wrote it ("Model 2C"); "Model 2" for an
    /// unconfirmed revision.
    pub fn name(self) -> &'static str {
        match self {
            Board::Model2 | Board::Unconfirmed => "Model 2",
            Board::Model2A => "Model 2A",
            Board::Model2B => "Model 2B",
            Board::Model2C => "Model 2C",
        }
    }

    /// The boards whose geometry processor is an MB86234 TGP with an
    /// uploaded program, Model 2A's video RAM at `0x12000000` and a
    /// fixed-function geometrizer: 2A and, as far as `daytona` shows, the
    /// original Model 2 (docs/hw/model2.md).
    pub fn has_tgp_2a(self) -> bool {
        matches!(self, Board::Model2 | Board::Model2A)
    }

    /// The family of boards this one belongs to: the scope "every game on
    /// this kind of board" (`<data>/scopes/board-<family slug>.txt`).
    pub fn family(self) -> BoardFamily {
        BoardFamily::Model2
    }

    /// The family's file-name slug (`model2`): [`BoardFamily::slug`].
    pub fn family_slug(self) -> &'static str {
        self.family().slug()
    }

    /// The revision's file-name slug (`model2-original`, `model2a`,
    /// `model2b`, `model2c`): the scope "every game on this revision". None
    /// while the revision is unconfirmed (such a game has the family scope
    /// only).
    pub fn slug(self) -> Option<&'static str> {
        match self {
            Board::Model2 => Some("model2-original"),
            Board::Model2A => Some("model2a"),
            Board::Model2B => Some("model2b"),
            Board::Model2C => Some("model2c"),
            Board::Unconfirmed => None,
        }
    }
}

/// A family of boards sharing a name: the widest board scope. Revisions
/// ([`Board`]) are its members. (A Model 3 set has the family scope only:
/// its revision is not given yet, as a Model 2 game's [`Board::Unconfirmed`]:
/// the board model tells a first board's program from a later one's,
/// but each of those is more than one revision.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardFamily {
    Model2,
    Model3,
}

impl BoardFamily {
    /// Every family a game list can hold, in menu order.
    pub const ALL: [BoardFamily; 2] = [BoardFamily::Model2, BoardFamily::Model3];

    /// File-name slug.
    pub fn slug(self) -> &'static str {
        match self {
            BoardFamily::Model2 => "model2",
            BoardFamily::Model3 => "model3",
        }
    }

    /// What players see it called.
    pub fn name(self) -> &'static str {
        match self {
            BoardFamily::Model2 => "Model 2",
            BoardFamily::Model3 => "Model 3",
        }
    }
}

/// The kind of cabinet a game is played on: what its controls are, as a
/// player meets them. The scope "every game with this kind of cabinet"
/// (`<data>/scopes/kind-<slug>.txt`) and the control profiles are by it.
/// Not the genre ([`Kind`], the launcher's filter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cabinet {
    /// Wheel and pedals, often a gear lever.
    Driving,
    /// A handlebar that banks and steers, with a throttle.
    Handlebar,
    /// A board or skis ridden: lean and slide.
    RideOn,
    /// Light guns.
    Gun,
    /// Two levers per player (one player).
    TwinStick,
    /// A lever and buttons for each player.
    StickAndButtons,
    /// A flight stick with a trigger and weapons.
    FlightStick,
    /// A cabinet of its own kind: bound per game.
    Special,
}

impl Cabinet {
    pub const ALL: [Cabinet; 8] = [
        Cabinet::Driving,
        Cabinet::Handlebar,
        Cabinet::RideOn,
        Cabinet::Gun,
        Cabinet::TwinStick,
        Cabinet::StickAndButtons,
        Cabinet::FlightStick,
        Cabinet::Special,
    ];

    /// File-name slug.
    pub fn slug(self) -> &'static str {
        match self {
            Cabinet::Driving => "driving",
            Cabinet::Handlebar => "handlebar",
            Cabinet::RideOn => "ride-on",
            Cabinet::Gun => "gun",
            Cabinet::TwinStick => "twin-stick",
            Cabinet::StickAndButtons => "stick-and-buttons",
            Cabinet::FlightStick => "flight-stick",
            Cabinet::Special => "special",
        }
    }

    /// What players see it called.
    pub fn name(self) -> &'static str {
        match self {
            Cabinet::Driving => "Driving",
            Cabinet::Handlebar => "Handlebar",
            Cabinet::RideOn => "Ride-on",
            Cabinet::Gun => "Gun",
            Cabinet::TwinStick => "Twin stick",
            Cabinet::StickAndButtons => "Stick and buttons",
            Cabinet::FlightStick => "Flight stick",
            Cabinet::Special => "Special",
        }
    }

    /// The cabinet with file-name slug `slug`.
    pub fn from_slug(slug: &str) -> Option<Cabinet> {
        Cabinet::ALL.into_iter().find(|c| c.slug() == slug)
    }
}

/// The broad sort of a game, for the launcher's filters (the finer one is
/// [`Game::genre`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Racing,
    Fighting,
    Shooting,
    Sports,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Racing, Kind::Fighting, Kind::Shooting, Kind::Sports];

    /// The filter's name.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Racing => "Racing",
            Kind::Fighting => "Fighting",
            Kind::Shooting => "Shooting",
            Kind::Sports => "Sports",
        }
    }
}

/// One chip in a set.
#[derive(Clone, Copy, Debug)]
pub struct RomFile {
    pub name: &'static str,
    pub size: usize,
    pub sha1: &'static str,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// i960 program ROM. Chips appear in pairs, 16-bit interleaved
    /// (first = low half-word).
    Program,
    /// i960-visible data ROM, 16-bit interleaved pairs, in 8 MB slots
    /// from `0x2000000`.
    MainData,
    /// The second bank of i960-visible data ROM, 16-bit interleaved pairs
    /// in 8 MB slots from `0x6000000` (a smaller pair repeats in its slot).
    /// segawski and waverunr (2C) and motoraid (2A) fill it; their program
    /// pointers land on the pairs' data there (docs/games/<set>.md for each).
    /// How the board decodes the rest of `0x4000000-0x7ffffff` is
    /// unconfirmed.
    MainDataHigh,
    /// Geometry coprocessor data ROM, 16-bit interleaved pairs.
    CoproData,
    /// Polygon model data read by the geometry engine, interleaved pairs.
    Polygons,
    /// Data ROM on the external bus of Model 2A's TGP (MB86234), 16-bit
    /// pairs (low half first) packed from address `0x800000` of that bus:
    /// the course data its collision functions read.
    TgpData,
    /// Texture ROM, interleaved pairs.
    Textures,
    /// 68000 sound program and its data (byte-swapped 16-bit; on the
    /// original Model 2, one chip a socket: [`RomSet::sound_program`]).
    AudioCpu,
    /// SCSP sample ROMs (byte-swapped 16-bit, concatenated).
    Samples,
    /// MPEG sound board CPU program (byte-swapped 16-bit).
    MpegCpu,
    /// MPEG sound board stream data, concatenated.
    MpegData,
    /// DSB1 music board Z80 program (plain bytes). The MPEG ROMs beside
    /// it are `MpegData`.
    Dsb1Cpu,
    /// The original Model 2 sound board's first MultiPCM sample ROMs
    /// (plain bytes, in order, the one with the header table first, each in
    /// a 2 MB socket: [`RomSet::multipcm`]). The 68000 program beside it is
    /// `AudioCpu`.
    MultiPcmA,
    /// The second MultiPCM's sample ROMs, likewise.
    MultiPcmB,
    /// The 68000 program of a second sound board (byte-swapped 16-bit;
    /// the deluxe `manxtt` cabinet's, of the original Model 2's design).
    Audio2Cpu,
    /// That board's MultiPCM sample ROMs ([`RomSet::second_sound_board`]).
    MultiPcm2,
    /// Not yet identified.
    Unknown,
}

/// Model 2C's ROM banks give each chip pair an 8 MB slot.
pub const ROM_SLOT: usize = 0x80_0000;

/// One named moment of a game: a recipe, never game data. The same kind of
/// fact as the manifest's `coin-start` script and `attract_frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scene {
    /// Lower-case slug: `[a-z0-9-]`.
    pub name: &'static str,
    pub title: &'static str,
    /// An input script (`romset::Controls`' grammar; `coin-start` allowed).
    pub input: &'static str,
    /// The frame to stop and keep, counted from power-on with a fresh EEPROM.
    pub frame: u64,
    /// From the fixed list: attract, menu, select, play, result, hud.
    pub tags: &'static [&'static str],
}

/// A [`Game::hud_element_windows`] entry that means the windows made of a
/// single full-screen polygon, not one window number.
pub const HUD_LONE_POLY_WINDOWS: usize = 31;

/// A [`Game::hud_element_windows`] entry that means the flat polygons a
/// game draws at sort depth 0 (screen-space HUD art in a 3D window, as
/// `daytona`'s mini map), moved together with the HUD, not a window number.
pub const HUD_SCREEN_POLYS: usize = 30;

/// A [`Game::hud_element_windows`] entry that means every window after the
/// first made of one polygon whatever its clip box (`overrev`'s needle);
/// [`HUD_LONE_POLY_WINDOWS`] wants it to cover the whole screen.
pub const HUD_LONE_BOXED_POLY_WINDOWS: usize = 29;

/// A [`Game::hud_element_windows`] entry that splits the 2D HUD into finer
/// elements in the vertical (cells one apart up or down join, not two), for
/// a game whose HUD frame is drawn in pieces a few pixels apart (`daytona`'s
/// radar corners under its POSITION box); not a window number.
pub const HUD_FINE_ROWS: usize = 28;

/// A [`Game::hud_element_windows`] entry that carries the plain edges of a
/// flat page (a title, a select screen on one colour) on to a wide view's
/// sides, where they are black otherwise (`topskatr`), and lets two panels that
/// close to such a page come in from there (`schamp`); not a window number.
pub const HUD_FLAT_SIDES: usize = 27;

/// A [`Game::hud_element_windows`] entry (not a window number) naming a game
/// pixel column that no 2D HUD element crosses in the rows above a height:
/// [`hud_split`]`(344, 96)` keeps `daytona`'s speed gauge, which stays
/// centred, from joining its POSITION box, which goes to the right edge,
/// across the blank cells between them (the rest of the screen's text is
/// not cut).
pub const HUD_SPLIT: usize = 1 << 20;

/// The [`Game::hud_element_windows`] entry that splits the 2D HUD at game
/// pixel column `x`, in the rows above game pixel `y` (see [`HUD_SPLIT`];
/// both under 1024).
pub const fn hud_split(x: usize, y: usize) -> usize {
    HUD_SPLIT + (y << 10 | x)
}

/// The bit that marks a [`Game::hud_element_windows`] entry as a depth
/// ([`hud_depth`], [`hud_depth_third`], [`hud_depth_beside`],
/// [`hud_depth_on`]), not a window number.
pub const HUD_DEPTH: usize = 1 << 31;

/// The bit of a [`HUD_DEPTH`] entry that says its models go by their own
/// third of the screen ([`hud_depth_third`]).
pub const HUD_DEPTH_THIRD: usize = 1 << 30;

/// The bit of a [`HUD_DEPTH`] entry that says its models keep to a tile
/// element beside them ([`hud_depth_beside`]), or, without
/// [`HUD_DEPTH_THIRD`], to an earlier entry's model ([`hud_depth_on`]).
pub const HUD_DEPTH_BESIDE: usize = 1 << 29;

/// Where a [`HUD_DEPTH`] entry's range width starts (its low bits are the
/// first depth).
pub const HUD_DEPTH_SPAN_SHIFT: usize = 21;

/// The most [`hud_depth`] entries a game may list.
pub const HUD_DEPTHS: usize = 6;

/// The [`Game::hud_element_windows`] entry for HUD models the game draws
/// flat to the screen at a depth of their own, in whatever window (the
/// window's number moves with the camera): sort depths `first` to `last`, in
/// thousandths. Each model moves with the 2D HUD element it lies on (a
/// needle with its dial, a bar with its label) and stays put on none.
pub const fn hud_depth(first: usize, last: usize) -> usize {
    assert!(first <= last && last - first < 1 << 6 && last < 1 << HUD_DEPTH_SPAN_SHIFT);
    HUD_DEPTH | (last - first) << HUD_DEPTH_SPAN_SHIFT | first
}

/// [`hud_depth`] for models with no 2D HUD element under them (`vcop`'s
/// bar over the score): each moves by the third of the screen it is in, and
/// one inside a larger one (a marker on a map) with that one.
pub const fn hud_depth_third(first: usize, last: usize) -> usize {
    hud_depth(first, last) | HUD_DEPTH_THIRD
}

/// [`hud_depth_third`] for models that belong to a tile element beside them,
/// not under them: each moves with the element at most a tile away, and by
/// its third only when there is none (`vcop`'s ammo cylinder beside its
/// hearts, which a message card can keep in the middle).
pub const fn hud_depth_beside(first: usize, last: usize) -> usize {
    hud_depth_third(first, last) | HUD_DEPTH_BESIDE
}

/// [`hud_depth`] for models that belong to a HUD model of an entry listed
/// before, at a depth the game also draws other things at: each moves with
/// the one its centre is in, if that is no smaller, and stays put on none
/// (the fill of `vcop`'s bar, at the depth of the flash of a shot).
pub const fn hud_depth_on(first: usize, last: usize) -> usize {
    hud_depth(first, last) | HUD_DEPTH_BESIDE
}

/// Where a game keeps the panorama it streams into a scrolled tile map
/// a few columns ahead of the scroll (an enhancement reads it: wide views
/// draw the sides from it, not from the map's stale columns;
/// `model2::sky`). Read from the game's ROMs, or its work RAM (as the CPU sees them: the
/// program ROM from 0, the main data ROM from 0x2000000, its second bank
/// from 0x6000000), never written.
///
/// A panorama is `sectors` sectors of 32 columns of 8 pixels that follow each other round the
/// whole picture; the map holds 64 columns of it, column `P` of the
/// panorama at map column `P mod 64`.
#[derive(Debug)]
pub struct SkySpec {
    /// The scrolled map (0-3) the game streams it into.
    pub map: usize,
    /// Where the pointers to each panorama are (one per course or mode);
    /// what a slot is depends on the [`layout`](SkySpec::layout). Empty for
    /// layouts that find their panoramas by a table.
    pub slots: &'static [u32],
    /// Sectors in a panorama.
    pub sectors: usize,
    /// The map row the panorama's first row is copied to.
    pub first_row: usize,
    /// How the panorama is stored.
    pub layout: SkyLayout,
}

/// How a game stores its sky panorama (`SkySpec`).
#[derive(Debug)]
pub enum SkyLayout {
    /// `daytona`, `bel`, `desert`: each slot is the address of a 32-bit
    /// pointer to a panorama structure, which holds `sectors` sector
    /// pointers from byte 8; a sector is a header (rows at +4, row stride in
    /// entries, 32, at +8) and from +12 its rows of 16-bit tile entries.
    Sectors,
    /// `vf2`: each slot is the address of a 32-bit pointer to a table `{u16
    /// rows, u16 v, u32 sector pointer from +4}` (in the program ROM); a
    /// sector has no header: `rows` rows of 32 entries from its first byte.
    Table,
    /// `fvipers`: `count` stage records of 32 bytes from `records`; the
    /// word at +0x14 of one points to a list (4 bytes, then 32-bit ids, one
    /// per sector); an id's sector pointer is the word at `ids + 4 * id`.
    /// The sector is `Sectors`'s (a header, then entries from +12).
    Stages { records: u32, count: usize, ids: u32 },
    /// `doa`, `lastbrnx`: the game unpacks a stage's panorama to its work RAM
    /// when the stage starts, tile bases added, and copies columns into the
    /// map from there. Column `c`, row `r` is the entry at
    /// `at + c * column + r * row` (bytes). More than 64 `rows` go on in the
    /// next map.
    Ram { at: u32, column: usize, row: usize, rows: usize },
}

#[derive(Clone)]
pub struct Game {
    /// Short set name, matching the usual dump naming (e.g. `topskatr`); a
    /// variant's own id (`topskatrj`, resolved from its manifest: [`variants`]).
    pub id: &'static str,
    pub title: &'static str,
    /// Year of release, as on the title screen's copyright line.
    pub year: u16,
    /// What sort of game it is, in a few words ("Rally", "Light gun"), as
    /// the launcher shows it.
    pub genre: &'static str,
    /// The launcher's filter it falls under.
    pub kind: Kind,
    /// The kind of cabinet it is played on ([`Cabinet`]), stated per game
    /// and held to the controls by a test; a variant takes its parent's.
    pub cabinet: Cabinet,
    pub board: Board,
    /// A frame of the attract mode (counted from boot, no inputs) that shows
    /// the game well: the browser build's game card screenshot
    /// (`remodel shot`).
    pub attract_frame: u64,
    /// The game's named scenes: recipes (an input script and a frame) that
    /// `remodel scene make` runs once to keep a frame's captured inputs
    /// (docs/uplift-studio.md, "Scenes"). Small and optional; a project's
    /// `scenes.txt` adds to them and wins on a name.
    pub scenes: &'static [Scene],
    /// The game's own input lag in play, measured: frames after the first
    /// that reads a control before the picture shows it (`make input-lag`,
    /// docs/games/<set>.md; the least seen, for the control
    /// measured). Run-ahead of more frames than this only judders, so the
    /// player suggests up to this much (`docs/play.md`, "Run-ahead").
    pub input_lag: u8,
    /// The most frames of run-ahead worth offering: [`Game::input_lag`]
    /// at most 3, or more where one control has lag and the main one has
    /// none (`schamp`, `lastbrnx`: punches 1, the stick 0, which judders).
    /// 0: nothing to hide, so the player offers no run-ahead
    /// (`docs/play.md`, "Run-ahead").
    pub run_ahead_max: u8,
    pub files: &'static [RomFile],
    /// Banks whose chip pairs follow each other with no gap, rather than
    /// each in its own [`ROM_SLOT`]: bel's main data and polygon ROMs, of
    /// 16 Mbit chips, sit every 4 MB (its textures still take 8 MB slots).
    pub packed: &'static [Role],
    /// Bytes of address space the last main-data pair of a packed bank
    /// decodes, when that is more than the pair holds (0: the pair as it
    /// is): the pair repeats to fill it, as a board that leaves an address
    /// line off the chips. `daytona`'s two 512 KB chips (1 MB as a pair)
    /// sit in a 2 MB window at `0x2800000`, which its memory test
    /// checksums (`docs/games/daytona.md`).
    pub last_main_pair_window: usize,
    /// Output level in dB on top of the player's mix, standing in for the
    /// cabinet amplifier's volume pot so games play at similar loudness.
    /// A listening choice: the ROMs don't set the analog gain.
    pub volume_db: f32,
    /// 3D viewports (window numbers) that hold HUD elements rather than the
    /// scene. Only enhancements use this: with the HUD at the edges of a
    /// wide view, each polygon in one moves by the third of the screen it
    /// is in, like the 2D HUD elements.
    pub hud_windows: &'static [usize],
    /// 3D viewports that hold HUD parts among other 3D (a rev counter's
    /// needle in a window that elsewhere holds cars in panels). Only
    /// enhancements use this: with the HUD at the edges of a wide view, a
    /// polygon in one moves with the 2D HUD element whose box contains the
    /// polygon's centre (a needle with its dial), and stays put if none
    /// does. [`HUD_LONE_POLY_WINDOWS`] in the list stands for every window
    /// (after the first) that is one full-screen polygon, for a game whose
    /// window numbers move with the camera. [`HUD_SCREEN_POLYS`] stands for
    /// the flat polygons at sort depth 0 in any window, moved together by
    /// the third of the screen they are in. [`hud_depth`],
    /// [`hud_depth_third`], [`hud_depth_beside`] and [`hud_depth_on`] name
    /// HUD models by their depth, in any window, and say what each moves
    /// with.
    pub hud_element_windows: &'static [usize],
    /// The panorama a game streams into a scrolled tile map, for wide views.
    pub sky: Option<&'static SkySpec>,
    /// The cabinet's controls, where the board reads them, and default
    /// bindings.
    pub controls: Controls,
    /// A drive (motion or force feedback) board the game needs, if any.
    pub drive_board: Option<DriveBoard>,
    /// How the game's drive-board commands read as force feedback, if at
    /// all (`feedback::FfProtocol`; docs/force-feedback.md).
    pub force_feedback: Option<FfProtocol>,
    /// A communication (link) board the game needs fitted, if any; none
    /// means the slot is empty and reads as no board.
    pub link_board: Option<LinkBoard>,
    /// The set this one is a clone of (another revision of the same game):
    /// its chips are also looked for in the parent's folder or zip, as a
    /// merged MAME set keeps them, and it shares the parent's poster and
    /// bezel.
    pub parent: Option<&'static str>,
    /// Settings the game keeps in its battery-backed SRAM (`0x1D00000`)
    /// and never initialises itself, as (offset, bytes): what an operator
    /// would have chosen in the test menu. Written over the SRAM's power-on
    /// contents (all ones) at boot. sgt24h reads its I/O board type from
    /// there and indexes a table with it unchecked.
    pub backup_ram: &'static [(usize, &'static [u8])],
    /// The protection device the game checks for at `0x1D80000`, if any.
    pub protection: Option<Protection>,
    /// Known bad data lines in the set's dump, repaired at load.
    pub dropouts: &'static [Dropout],
    /// Texture RAM banks of 1 MB, each repeating through its 2 MB window
    /// at `0x11000000` and `0x11200000`: fvipers, schamp and vstriker
    /// upload their texels to the upper half of each window, which the
    /// rasteriser reads as the lower. Other boards keep 2 MB there (overrevb and sgt24h fill
    /// both halves with different data), of which the rasteriser reads the
    /// lower (docs/games/fvipers.md).
    pub texture_ram_mirrored: bool,
    /// Rules for smooth shading (an enhancement, off by default:
    /// `model2::light`); [`Shading::DEFAULT`] unless the game's pictures
    /// asked for something else.
    pub shading: Shading,
    /// What the player's "Enhanced" picture preset turns on for this game
    /// ([`Recommended::DEFAULT`] unless the game's pictures said
    /// otherwise; the evidence in `docs/games/<set>.md`).
    pub recommended: Recommended,
    /// Poll loops the main program waits in, which the board model may
    /// fast-forward through exactly (`model2::idle`, docs/idle-skip.md),
    /// each found and checked in the game's code (docs/games/<set>.md).
    /// Empty: nothing is skipped.
    pub idle_loops: &'static [IdleLoop],
}

/// A loop the i960 polls in until something it reads changes: its
/// instructions from `start` (where the loop branches back to) up to
/// `end`, just past the backward branch. The board model checks every
/// pass before it skips more (no writes, reads that can't change before
/// the next event, the CPU back in the same state but for counters), so
/// a wrong entry costs speed, not correctness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleLoop {
    pub start: u32,
    pub end: u32,
}

impl Game {
    /// The game has a music board (DSB1 or DSB2) whose output the player's
    /// Music level scales apart from the sound board's. Read from the
    /// manifest's ROM roles; every other game plays all its sound on the
    /// sound board, where there is no separate music stream to scale.
    pub fn has_music_board(&self) -> bool {
        self.files.iter().any(|f| matches!(f.role, Role::MpegCpu | Role::Dsb1Cpu))
    }

    /// Frames of run-ahead the "Enhanced" preset sets: the game's own
    /// input lag, within [`Game::run_ahead_max`]. A game whose main
    /// control has no lag gets none, however much a button has.
    pub fn run_ahead_recommended(&self) -> u8 {
        self.input_lag.min(self.run_ahead_max)
    }
}

/// Per-game choices of the player's "Enhanced" picture preset (smooth
/// motion and run-ahead aside: those follow [`Game::input_lag`]). Each is
/// on only where the game's own documentation says it is right for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recommended {
    /// The depth buffer: seen fixing pictures in the game's frames and
    /// breaking none (`docs/enhancements.md`, "Depth buffer").
    pub depth: bool,
    /// Smooth shading (vertex) with the game's crease: curved bodies and
    /// fighters look better (`docs/enhancements.md`, "Smooth shading").
    pub shading: bool,
    /// Temporal anti-aliasing at full size; false: 4x multisampling
    /// instead, where temporal misbehaves (`vstriker`).
    pub temporal: bool,
}

impl Recommended {
    /// What a game without evidence gets: temporal anti-aliasing, nothing
    /// else that changes what the game draws.
    pub const DEFAULT: Recommended = Recommended { depth: false, shading: false, temporal: true };
}

/// Per-game rules for smooth shading (`model2::light`, an enhancement):
/// which polygons it may smooth and how sharp an edge stays sharp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// Faces meeting at more than this many degrees keep a hard edge.
    pub crease: u8,
    /// 3D windows never smooth-shaded (besides [`Game::hud_windows`]).
    pub skip_windows: &'static [usize],
    /// Models never smooth-shaded: address ranges (first, last). Needs the
    /// lighting side channel (not built yet): ignored without it.
    pub skip_models: &'static [(u32, u32)],
    /// Models with a crease angle of their own: (first, last, degrees).
    /// Needs the side channel, as `skip_models`.
    pub model_crease: &'static [(u32, u32, u8)],
    /// Checkerboard (screen door) polygons stay flat.
    pub skip_checker: bool,
    /// Welding tolerance, relative to the position (0: exact bits).
    /// Reserved: only exact welding is implemented.
    pub weld_eps: f32,
    /// Reserved: models whose consecutive object blocks are welded
    /// together. Not implemented.
    pub weld_models: &'static [(u32, u32)],
}

impl Shading {
    /// What every game uses until its pictures say otherwise: a 40 degree
    /// crease (boxes, 8-sided wheels and limbs stay faceted; bodies and
    /// 10+-sided cylinders smooth), nothing else excluded. Checked on all
    /// 18 working games' frames (docs/enhancements.md, "Smooth shading");
    /// a new game starts with it and needs nothing else: the generic code
    /// reads only these fields, never a game's identity. To give a game
    /// its own, write `shading: crate::Shading { crease: N,
    /// ..crate::Shading::DEFAULT }` in its manifest with a one-line reason,
    /// and the pictures behind it in `docs/games/<set>.md`.
    pub const DEFAULT: Shading = Shading {
        crease: 40,
        skip_windows: &[],
        skip_models: &[],
        model_crease: &[],
        skip_checker: false,
        weld_eps: 0.0,
        weld_models: &[],
    };
}

#[derive(Debug)]
pub enum Error {
    UnknownGame(String),
    Io(PathBuf, std::io::Error),
    Size {
        name: &'static str,
        expected: usize,
        actual: usize,
    },
    /// A chip whose SHA-1 is not the known-good dump's, and no file in the
    /// ROM folder has the right one. `file` is where it was read from (empty for
    /// chips handed over in memory).
    Hash {
        name: &'static str,
        file: String,
        expected: &'static str,
        actual: String,
    },
    /// A chip found in none of the places a set can be.
    Missing {
        name: &'static str,
        root: PathBuf,
        set: &'static str,
    },
    Zip(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownGame(id) => {
                let known: Vec<_> = games::ALL.iter().map(|g| g.id).collect();
                write!(f, "unknown game '{id}' (known: {})", known.join(", "))
            }
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::Size { name, expected, actual } => {
                write!(f, "{name}: expected {expected:#x} bytes, found {actual:#x}")
            }
            Error::Hash { name, file, expected, actual } if file.is_empty() => {
                write!(f, "{name}: sha1 {actual} does not match known-good {expected}")
            }
            Error::Hash { name, file, expected, actual } => {
                write!(f, "{name}: {file} has sha1 {actual}, not the known-good {expected}, and no file in the ROM folder has it")
            }
            Error::Missing { name, root, set } => {
                let r = root.display();
                write!(f, "{name}: not in {r}/{set}/, {r}/{set}.zip, {r}/{set}.7z or {r}/")
            }
            Error::Zip(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

/// A loaded, assembled ROM set.
pub struct RomSet {
    pub game: &'static Game,
    /// i960 program space starting at address 0.
    pub program: Vec<u8>,
    /// Raw chip images, in manifest order.
    pub chips: Vec<Vec<u8>>,
    /// Where each chip came from and whether it is the known-good dump, in
    /// manifest order ([`RomSet::load`]; empty for a set assembled from
    /// chips in memory). For problem reports and the log.
    pub sources: Vec<ChipSource>,
}

/// How a chip was found ([`RomSet::sources`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChipCheck {
    /// Where its name says, with the manifest's SHA-1.
    Good,
    /// Under another name or in another file, found by its SHA-1.
    ByContent,
    /// Where its name says but with another SHA-1, used anyway.
    Wrong,
    /// Where its name says; the manifest has no SHA-1 to check it by.
    Unchecked,
}

/// One chip of a loaded set: its manifest name, the file or `zip:member` it
/// was read from, how it checked, and the SHA-1 and CRC-32 of the bytes
/// read (what ROM catalogues list a dump by).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChipSource {
    pub name: &'static str,
    pub from: String,
    pub check: ChipCheck,
    pub sha1: String,
    pub crc32: u32,
}

/// Where a set's chips can be in a ROM directory: its own folder and zip,
/// then its parent's, then the directory itself. This is where a chip is
/// looked for by its name; [`Locator`] looks by content.
struct Places {
    root: PathBuf,
    list: Vec<(PathBuf, Option<Arc<archive::Archive>>)>,
}

impl Places {
    fn open(root: &Path, game: &Game) -> Result<Self, Error> {
        let mut list = Vec::new();
        for set in std::iter::once(game.id).chain(game.parent) {
            // `<set>.zip`, else `<set>.7z`.
            let archive = match archive::find(root, set) {
                Some(path) => Some(Arc::new(archive::Archive::open(&path).map_err(Error::Zip)?)),
                None => None,
            };
            list.push((root.join(set), archive));
        }
        Ok(Places { root: root.to_path_buf(), list })
    }

    /// The chip `name` of set `id`: `<id>/<name>` in each place first, then
    /// the bare name in each place, then loose in the ROM directory. Nothing
    /// is read.
    fn find(&self, id: &str, name: &str) -> Option<Candidate> {
        let prefixed = format!("{id}/{name}");
        for n in [prefixed.as_str(), name] {
            for (dir, archive) in &self.list {
                if let Some(c) = Candidate::file(dir.join(n)) {
                    return Some(c);
                }
                if let Some(c) = archive.as_ref().and_then(|z| Candidate::member(z, n)) {
                    return Some(c);
                }
            }
        }
        Candidate::file(self.root.join(name))
    }

    /// Whether [`Places::find`] finds the chip.
    fn has(&self, id: &str, name: &str) -> bool {
        self.find(id, name).is_some()
    }
}

/// The zip or folder a chip's `from` names (`a.zip:member` gives `a.zip`).
fn container(from: &str) -> String {
    match from.rfind(".zip:").or_else(|| from.rfind(".7z:")) {
        Some(i) => from[..from[i..].find(':').map_or(from.len(), |c| i + c)].to_string(),
        None => Path::new(from).parent().map_or(from.to_string(), |p| p.display().to_string()),
    }
}

/// Print `warning` to stderr the first time this process has it (a player
/// loads a set several times).
fn warn_once(warning: &str) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.iter().any(|w| w == warning) {
        eprintln!("warning: {warning}");
        seen.push(warning.to_string());
    }
}

impl RomSet {
    /// Load `game`'s chips from ROM directory `root`. Each chip is taken by
    /// its SHA-1 first: from where its name says (`root/<set>/`, else
    /// `root/<set>.zip`, then for a variant or clone the same for its parent
    /// set, else `root/` itself; a chip is looked for as `<set id>/<name>`,
    /// a merged set keeps same-named chips of several variants in folders,
    /// `topskatrj/epr-19753.15`, before its bare name), and if that is
    /// missing or has another SHA-1, from any file or zip member under
    /// `root` that has the right one, whatever it is called (MAME's naming
    /// differs by set and version). A chip no file has the right SHA-1 for
    /// is taken from where its name says if it has the size (a warning on
    /// stderr, once, names the chip, the file and both hashes); with `verify`
    /// that is an error. A chip with no hash in its manifest is taken by name
    /// only. Hashes are remembered in the user's cache ([`HashCache::user`]),
    /// so a set is not hashed again until a file changes.
    pub fn load(game: &'static Game, root: &Path, verify: bool) -> Result<Self, Error> {
        let mut cache = HashCache::user();
        let r = Self::load_with(game, root, verify, &mut cache);
        cache.save();
        release_blocks(root);
        let (set, warnings) = r?;
        for w in &warnings {
            warn_once(w);
        }
        Ok(set)
    }

    /// What was loaded, for a problem report: the set (and its parent), a
    /// count of the chips by how they checked, then a line per chip with
    /// where it was read from. Chip names, files and SHA-1s only, no data.
    pub fn sources_text(&self) -> String {
        let g = self.game;
        let mut s = format!("{} ({})", g.id, g.title);
        if let Some(p) = g.parent {
            s.push_str(&format!(", a variant of {p}"));
        }
        s.push('\n');
        if self.sources.is_empty() {
            s.push_str("  chips given in memory, not loaded from files\n");
            return s;
        }
        s.push_str(&format!("  {}\n", self.sources_summary()));
        let w = self.sources.iter().map(|c| c.name.len()).max().unwrap_or(0);
        for c in &self.sources {
            let how = match &c.check {
                ChipCheck::Good => "known-good".to_string(),
                ChipCheck::ByContent => "known-good, found by content".to_string(),
                ChipCheck::Unchecked => "no hash to check".to_string(),
                ChipCheck::Wrong => {
                    let want = g.files.iter().find(|f| f.name == c.name).map_or("", |f| f.sha1);
                    format!("NOT the known-good dump (expected sha1 {want})")
                }
            };
            s.push_str(&format!("  {:<w$}  sha1 {} crc32 {:08x}  {how}  {}\n", c.name, c.sha1, c.crc32, c.from));
        }
        s
    }

    /// One line: how many chips, and how many were not the known-good dump.
    pub fn sources_summary(&self) -> String {
        let n = self.sources.len();
        let count = |f: fn(&ChipCheck) -> bool| self.sources.iter().filter(|c| f(&c.check)).count();
        let wrong = count(|c| *c == ChipCheck::Wrong);
        let moved = count(|c| *c == ChipCheck::ByContent);
        let unchecked = count(|c| *c == ChipCheck::Unchecked);
        let mut parts = vec![format!("{n} chips")];
        if wrong == 0 && unchecked == 0 {
            parts.push("all known-good".into());
        } else {
            parts.push(format!("{} known-good", n - wrong - unchecked));
        }
        if wrong > 0 {
            parts.push(format!("{wrong} NOT the known-good dump"));
        }
        if unchecked > 0 {
            parts.push(format!("{unchecked} unchecked"));
        }
        if moved > 0 {
            parts.push(format!("{moved} found by content under another name"));
        }
        let mut files: Vec<String> = self.sources.iter().map(|c| container(&c.from)).collect();
        files.sort();
        files.dedup();
        format!("{}; from {}", parts.join(", "), files.join(", "))
    }

    /// [`RomSet::load`] with the hash cache given, and the warnings returned rather than printed.
    pub fn load_with(
        game: &'static Game,
        root: &Path,
        verify: bool,
        cache: &mut HashCache,
    ) -> Result<(Self, Vec<String>), Error> {
        let places = Places::open(root, game)?;
        let mut locator = Locator::cached(root, cache);
        let mut chips = Vec::with_capacity(game.files.len());
        let mut warnings = Vec::new();
        let mut sources = Vec::with_capacity(game.files.len());
        for rom in game.files {
            let named = places.find(game.id, rom.name);
            let hashed = !rom.sha1.is_empty();
            // The named file's SHA-1 if it could be had; it is right if it is the manifest's.
            let named_sha1 = named.as_ref().filter(|c| hashed && c.size == rom.size as u64).map(|c| c.sha1(cache));
            let named_good = match (&named, &named_sha1) {
                (Some(_), _) if !hashed => true,
                (Some(_), Some(Ok(h))) => *h == rom.sha1,
                _ => false,
            };
            if named_good {
                let c = named.as_ref().unwrap();
                let data = c.read().map_err(Error::Zip)?;
                let (check, sha1) = if hashed {
                    (ChipCheck::Good, rom.sha1.to_string())
                } else {
                    (ChipCheck::Unchecked, sha1_hex(&data))
                };
                let crc32 = c.listed_crc32().unwrap_or_else(|| png::crc32(&data));
                sources.push(ChipSource { name: rom.name, from: c.label(), check, sha1, crc32 });
                chips.push(data);
                continue;
            }
            if hashed {
                if let Some((c, data)) = locator.find(rom, cache, true) {
                    let crc32 = c.listed_crc32().unwrap_or_else(|| png::crc32(&data));
                    let (from, sha1) = (c.label(), rom.sha1.to_string());
                    sources.push(ChipSource { name: rom.name, from, check: ChipCheck::ByContent, sha1, crc32 });
                    chips.push(data);
                    continue;
                }
            }
            let Some(c) = named else {
                return Err(Error::Missing { name: rom.name, root: root.to_path_buf(), set: game.id });
            };
            let data = c.read().map_err(Error::Zip)?;
            let actual = match &named_sha1 {
                Some(Ok(h)) => h.clone(),
                _ => sha1_hex(&data),
            };
            let crc32 = c.listed_crc32().unwrap_or_else(|| png::crc32(&data));
            sources.push(ChipSource { name: rom.name, from: c.label(), check: ChipCheck::Wrong, sha1: actual, crc32 });
            if let Some(Ok(actual)) = named_sha1 {
                if verify {
                    return Err(Error::Hash { name: rom.name, file: c.label(), expected: rom.sha1, actual });
                }
                warnings.push(format!(
                    "{}: {} has sha1 {actual}, not the known-good {}, and no file in {} has it; using it anyway",
                    rom.name,
                    c.label(),
                    rom.sha1,
                    root.display()
                ));
            }
            chips.push(data);
        }
        let mut set = Self::from_chips(game, chips, verify)?;
        set.sources = sources;
        Ok((set, warnings))
    }

    /// Assemble a set from chip images already in memory, in manifest
    /// order (e.g. fetched by a browser build).
    pub fn from_chips(game: &'static Game, chips: Vec<Vec<u8>>, verify: bool) -> Result<Self, Error> {
        for (rom, data) in game.files.iter().zip(&chips) {
            if data.len() != rom.size {
                return Err(Error::Size { name: rom.name, expected: rom.size, actual: data.len() });
            }
            if verify {
                let actual = sha1_hex(data);
                if actual != rom.sha1 {
                    return Err(Error::Hash { name: rom.name, file: String::new(), expected: rom.sha1, actual });
                }
            }
        }
        let mut chips = chips;
        for d in game.dropouts {
            let (lo, hi) =
                polygon_pair(game, d.chip).unwrap_or_else(|| panic!("{}: {} is no polygon low half", game.id, d.chip));
            let [lo_chip, hi_chip] = chips.get_disjoint_mut([lo, hi]).expect("distinct chips");
            repair_link_bits(lo_chip, hi_chip, d.bit);
        }
        let program = assemble(game, &chips, Role::Program);
        Ok(RomSet { game, program, chips, sources: Vec::new() })
    }

    /// Assemble a 32-bit region from its interleaved chip pairs.
    pub fn region32(&self, role: Role) -> Vec<u8> {
        assemble(self.game, &self.chips, role)
    }

    /// `region32`, with each pair in its own `slot` bytes: a pair smaller
    /// than its slot repeats to fill it, as a board decoding fewer address
    /// lines than the slot has. Model 2C's ROM banks are 8 MB slots
    /// (stcc's 1 MB main data pair is read at `0x2C4B210`, 4 MB into the
    /// second slot).
    pub fn region32_slots(&self, role: Role, slot: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for [lo, hi] in role_pairs(self.game, role) {
            let pair = interleave16(&self.chips[lo], &self.chips[hi]);
            if !pair.is_empty() {
                fill_slot(&mut out, &pair, slot);
            }
        }
        out
    }

    /// The bank of chips with `role` as the board maps it: pairs in
    /// [`ROM_SLOT`]s, or back to back for a bank the manifest lists as
    /// packed.
    pub fn bank(&self, role: Role) -> Vec<u8> {
        if self.game.packed.contains(&role) {
            let mut bank = self.region32(role);
            let window = self.game.last_main_pair_window;
            if role == Role::MainData && window > 0 {
                if let Some(&[lo, hi]) = role_pairs(self.game, role).last() {
                    let pair = interleave16(&self.chips[lo], &self.chips[hi]);
                    if !pair.is_empty() && pair.len() < window {
                        bank.truncate(bank.len() - pair.len());
                        fill_slot(&mut bank, &pair, window);
                    }
                }
            }
            bank
        } else {
            self.region32_slots(role, ROM_SLOT)
        }
    }

    /// Concatenate the chips with `role` (16-bit, stored little-endian per
    /// word) and swap each byte pair, giving a 68000's big-endian view.
    pub fn region16be(&self, role: Role) -> Vec<u8> {
        let mut out = Vec::new();
        for (f, c) in self.game.files.iter().zip(&self.chips) {
            if f.role == role {
                out.extend(c.as_chunks::<2>().0.iter().flat_map(|&[a, b]| [b, a]));
            }
        }
        out
    }

    /// The sound 68000's program as its board sees it (byte-swapped). On
    /// the original Model 2 that is two sockets of 512 KB, at 0 and at
    /// `0x80000`, each [`Role::AudioCpu`] chip repeating through its own:
    /// the program in the first, music sequences in the second (`vcop`,
    /// `daytona`). `desert` has one chip, seen in both
    /// (docs/hw/model2.md §5).
    pub fn sound_program(&self) -> Vec<u8> {
        const SOCKET: usize = 0x8_0000;
        if self.game.board != Board::Model2 {
            return self.region16be(Role::AudioCpu);
        }
        let chips: Vec<&Vec<u8>> = (self.game.files.iter().zip(&self.chips))
            .filter(|(f, c)| f.role == Role::AudioCpu && !c.is_empty())
            .map(|(_, c)| c)
            .collect();
        let mut out = Vec::new();
        if let Some(&first) = chips.first() {
            for chip in [first, chips.get(1).copied().unwrap_or(first)] {
                fill_slot(&mut out, chip, SOCKET);
            }
        }
        out.as_chunks_mut::<2>().0.iter_mut().for_each(|w| w.swap(0, 1));
        out
    }

    /// A second sound board's ROMs, if the set has one: its 68000 program
    /// (byte-swapped) and its MultiPCM's samples.
    pub fn second_sound_board(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let program = self.region16be(Role::Audio2Cpu);
        (!program.is_empty()).then(|| (program, self.multipcm(Role::MultiPcm2)))
    }

    /// A MultiPCM's sample ROMs on the original Model 2 sound board
    /// ([`Role::MultiPcmA`], [`Role::MultiPcmB`]), in manifest order, each
    /// in its own 2 MB socket: a 1 MB chip repeats through its socket.
    /// `vcop`'s first chip has two 1 MB ROMs and selects its second with
    /// bank 2, the MB where a second 2 MB chip starts (`daytona`'s 2 MB
    /// chips fill their sockets; docs/hw/multipcm.md).
    pub fn multipcm(&self, role: Role) -> Vec<u8> {
        const SOCKET: usize = 0x20_0000;
        let mut out = Vec::new();
        for (_, c) in self.game.files.iter().zip(&self.chips).filter(|(f, c)| f.role == role && !c.is_empty()) {
            fill_slot(&mut out, c, SOCKET);
        }
        out
    }

    /// The MPEG sample ROM space of a music board ([`Role::MpegData`]): its
    /// chips back to back.
    pub fn mpeg_data(&self) -> Vec<u8> {
        let files = self.game.files.iter().zip(&self.chips);
        files.filter(|(f, _)| f.role == Role::MpegData).flat_map(|(_, c)| c.iter().copied()).collect()
    }

    pub fn chip(&self, name: &str) -> Option<&[u8]> {
        self.game.files.iter().position(|r| r.name == name).map(|i| self.chips[i].as_slice())
    }
}

/// The set folder in ROM directory `root` that holds every chip of `game`
/// unpacked, at its size: `root/<set>/`, else (for a clone) its parent's,
/// as a merged MAME set keeps them. The browser build fetches chips from
/// there.
pub fn rom_folder(game: &Game, root: &Path) -> Option<&'static str> {
    std::iter::once(game.id).chain(game.parent).find(|set| {
        game.files.iter().all(|f| fs::metadata(root.join(set).join(f.name)).is_ok_and(|m| m.len() == f.size as u64))
    })
}

/// The sets whose texture pack serves `game`, in the order to look for one
/// (docs/texture-packs.md): its own, then for a clone its parent's (not for a
/// variant with textures of its own, `dayton93`). Pack
/// keys are the textures' content, so a parent's images serve every
/// version. The native player looks for `<set>/texpack/` directories in
/// this order, the browser for `/texpack/<set>/index.txt`.
pub fn pack_sets(game: &Game) -> impl Iterator<Item = &'static str> {
    let own = variants::get(game.id).is_some_and(|v| v.own_textures);
    std::iter::once(game.id).chain(game.parent.filter(|_| !own))
}

/// Set names in ROM directory `root`: `<set>.zip` and `<set>.7z` files and directories.
pub fn sets_in(root: &Path) -> Vec<String> {
    let mut sets: Vec<String> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let kind = e.file_type().ok()?;
            let stripped = archive::EXTENSIONS.iter().find_map(|x| name.strip_suffix(&format!(".{x}")));
            match stripped {
                Some(set) if kind.is_file() => Some(set.to_string()),
                None if kind.is_dir() => Some(name),
                _ => None,
            }
        })
        .collect();
    sets.sort();
    sets.dedup();
    sets
}

/// [`sets_in`], with each of a set's variants after it when the variant has
/// no zip or folder of its own and every chip it swaps is there (a merged
/// MAME set keeps a variant's chips in its parent's): a variant whose ROMs
/// are missing is not listed. A variant that has its own zip or folder is
/// listed as the set it is, wherever it sits. A game with no zip or folder
/// of its name is listed too when files under `root` have the SHA-1 of every
/// one of its chips, however the set is laid out and the chips are named
/// ([`RomSet::load`]).
pub fn sets_with_clones(root: &Path) -> Vec<String> {
    sets_with_clones_watched(root, &mut |_| true).map_or_else(Vec::new, |s| s.sets)
}

/// Keeps decoded 7z blocks for `root` in memory across the set loads made while it lives (a
/// scan loads a game and then its variants, which share the parent's blocks); dropped at the end.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct BlockScope(PathBuf);

/// Hold decoded 7z blocks (within their bound) until the returned scope is dropped.
pub fn keep_blocks(root: &Path) -> BlockScope {
    #[cfg(not(target_arch = "wasm32"))]
    sevenz::hold(root);
    BlockScope(root.to_path_buf())
}

impl Drop for BlockScope {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            sevenz::unhold(&self.0);
            if !sevenz::held(&self.0) {
                sevenz::clear_cache_under(&self.0);
            }
        }
    }
}

/// [`sets_with_clones`] with the hash cache given.
pub fn sets_with_clones_in(root: &Path, cache: &mut HashCache) -> Vec<String> {
    let out = sets_with_clones_scan(root, cache, &mut |_| true);
    release_blocks(root);
    out.map_or_else(Vec::new, |s| s.sets)
}

/// What a watched scan found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    /// As [`sets_with_clones`] lists them.
    pub sets: Vec<String>,
    /// How many files the folder holds; 0 if every game was found by name, so
    /// that the folder was not walked.
    pub files: usize,
}

/// [`sets_with_clones`], telling `watch` each file before it is read and then each
/// game looked for by content. None once `watch` returns false.
pub fn sets_with_clones_watched(root: &Path, watch: &mut Watch) -> Option<Scanned> {
    let mut cache = HashCache::user();
    let out = sets_with_clones_scan(root, &mut cache, watch);
    release_blocks(root);
    if out.is_some() {
        cache.save();
    }
    out
}

/// Drop the decoded 7z blocks kept for `root`'s archives (a load or scan of it is over).
fn release_blocks(root: &Path) {
    #[cfg(not(target_arch = "wasm32"))]
    if !sevenz::held(root) {
        sevenz::clear_cache_under(root);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = root;
}

fn sets_with_clones_scan(root: &Path, cache: &mut HashCache, watch: &mut Watch) -> Option<Scanned> {
    let mut out = Vec::new();
    let sets = sets_in(root);
    let mut locator = Locator::cached(root, cache);
    for set in &sets {
        out.push(set.clone());
        if let Ok(parent) = games::find(set) {
            push_variants(root, parent, &sets, &mut locator, cache, &mut out, watch)?;
        }
    }
    // The folder is walked only for what is not there by name.
    for game in games::ALL {
        if !sets.iter().any(|s| s == game.id) {
            let files = locator.walk(watch)?;
            watch(ScanAt { done: files, total: files, file: game.id }).then_some(())?;
            if has_every_chip(game, &mut locator, cache) {
                out.push(game.id.to_string());
                push_variants(root, game, &sets, &mut locator, cache, &mut out, watch)?;
            }
        }
    }
    Some(Scanned { sets: out, files: locator.files() })
}

/// The variants of `parent` that play, have no set of their own in `sets` and whose own chips
/// are there (by name, else by content), onto `out`.
fn push_variants(
    root: &Path,
    parent: &'static Game,
    sets: &[String],
    locator: &mut Locator,
    cache: &mut HashCache,
    out: &mut Vec<String>,
    watch: &mut Watch,
) -> Option<()> {
    let own: Vec<&Variant> = variants::of(parent.id).filter(|v| v.plays && !sets.iter().any(|s| s == v.id)).collect();
    if own.is_empty() {
        return Some(());
    }
    let places = Places::open(root, parent);
    'variants: for v in own {
        let Some(game) = variants::resolve(v) else { continue };
        for f in v.own_chips(game) {
            if places.as_ref().is_ok_and(|p| p.has(v.id, f.name)) {
                continue;
            }
            if f.sha1.is_empty() {
                continue 'variants;
            }
            locator.walk(watch)?;
            if locator.find(f, cache, false).is_none() {
                continue 'variants;
            }
        }
        out.push(v.id.to_string());
    }
    Some(())
}

/// Whether files under the locator's folder have the SHA-1 of each of `game`'s chips.
fn has_every_chip(game: &Game, locator: &mut Locator, cache: &mut HashCache) -> bool {
    if game.files.iter().any(|f| f.sha1.is_empty()) {
        return false;
    }
    // The chips whose size is rarest first: a game that is not there is found out soonest.
    let mut chips: Vec<(usize, &RomFile)> = game.files.iter().map(|f| (locator.count(f.size), f)).collect();
    chips.sort_by_key(|c| c.0);
    chips.iter().all(|&(n, f)| n > 0 && locator.find(f, cache, false).is_some())
}

/// Concatenate the interleaved pairs of chips with `role`, in manifest order.
fn assemble(game: &Game, chips: &[Vec<u8>], role: Role) -> Vec<u8> {
    let mut out = Vec::new();
    for [lo, hi] in role_pairs(game, role) {
        out.extend(interleave16(&chips[lo], &chips[hi]));
    }
    out
}

/// The manifest indices of the chip pairs (low half, high half) with
/// `role`, in manifest order.
fn role_pairs(game: &Game, role: Role) -> Vec<[usize; 2]> {
    let idx: Vec<usize> = game.files.iter().enumerate().filter(|(_, f)| f.role == role).map(|(i, _)| i).collect();
    idx.as_chunks::<2>().0.to_vec()
}

/// Append `data` to `out` as a slot of `slot` bytes: repeated to fill it,
/// as a board decoding fewer address lines than the slot has.
fn fill_slot(out: &mut Vec<u8>, data: &[u8], slot: usize) {
    let start = out.len();
    while out.len() - start < slot {
        let n = data.len().min(slot - (out.len() - start));
        out.extend_from_slice(&data[..n]);
    }
}

/// Combine two 16-bit-wide chips into one 32-bit little-endian bus:
/// `lo` supplies bytes 0-1 of each word, `hi` bytes 2-3.
/// The manifest indices of `chip` and its partner, if `chip` is the low
/// half of a [`Role::Polygons`] pair.
fn polygon_pair(game: &Game, chip: &str) -> Option<(usize, usize)> {
    role_pairs(game, Role::Polygons).into_iter().find(|&[lo, _]| game.files[lo].name == chip).map(|[lo, hi]| (lo, hi))
}

/// Restore link bit `bit` (8 or 9) of the polygon attribute words in a
/// pair's low chip `lo` from its copy 15 bits up, in the high chip `hi`.
/// An attribute word has a polygon type in bits 0-1 and bits 2-7 and 25-26
/// clear; its bits 23-24 repeat the link bits 8-9 (in every intact Model 2
/// polygon ROM here; `docs/hw/geometrizer.md` §3.3). The bit is set where
/// it reads 0, its copy 1, and the other link bit agrees with its own
/// copy. A float word that happens to look like that gets one mantissa bit
/// of its low half set, a change of at most 2^-14 relative, the size of
/// the error the dropout itself leaves in floats. Returns how many words
/// changed.
pub fn repair_link_bits(lo: &mut [u8], hi: &[u8], bit: u8) -> usize {
    assert!(bit == 8 || bit == 9, "only link bits 8 and 9 have a copy");
    let other = 17 - bit as u32;
    let mut n = 0;
    for (l, h) in lo.as_chunks_mut::<2>().0.iter_mut().zip(hi.as_chunks::<2>().0) {
        let w = u16::from_le_bytes(*l) as u32 | (u16::from_le_bytes(*h) as u32) << 16;
        let attr = w & 3 != 0 && w >> 2 & 0x3F == 0 && w >> 25 & 3 == 0;
        let lost = w >> bit & 1 == 0 && w >> (bit + 15) & 1 == 1;
        if attr && lost && w >> other & 1 == w >> (other + 15) & 1 {
            *l = (w as u16 | 1 << bit).to_le_bytes();
            n += 1;
        }
    }
    n
}

pub fn interleave16(lo: &[u8], hi: &[u8]) -> Vec<u8> {
    assert_eq!(lo.len(), hi.len());
    let mut out = Vec::with_capacity(lo.len() * 2);
    for (l, h) in lo.as_chunks::<2>().0.iter().zip(hi.as_chunks::<2>().0) {
        out.extend_from_slice(l);
        out.extend_from_slice(h);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_ahead_is_offered_up_to_three_frames() {
        for g in games::ALL {
            assert!(g.run_ahead_max <= 3, "{}", g.id);
            // Never past what the game's lag gives, except where a button
            // has some and the main control none.
            assert!(g.run_ahead_max <= g.input_lag.max(1) || g.run_ahead_max == 0, "{}", g.id);
            assert!(g.run_ahead_recommended() <= g.run_ahead_max);
        }
        let ra = |id| games::find(id).ok().map(|g| (g.run_ahead_max, g.run_ahead_recommended()));
        assert_eq!(ra("sgt24h"), Some((3, 3)));
        assert_eq!(ra("schamp"), Some((1, 0)));
        assert_eq!(ra("lastbrnx"), Some((1, 0)));
        assert_eq!(ra("topskatr"), Some((0, 0)));
        assert_eq!(ra("stcc"), Some((1, 1)));
    }

    #[test]
    fn clones_fall_back_to_the_parents_pack() {
        let sets = |id| pack_sets(games::find(id).unwrap()).collect::<Vec<_>>();
        assert_eq!(sets("overrevb"), ["overrevb", "overrev"]);
        assert_eq!(sets("topskatr"), ["topskatr"]);
    }

    #[test]
    fn interleave_order() {
        assert_eq!(interleave16(&[1, 2, 5, 6], &[3, 4, 7, 8]), vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    /// Halves of a 32-bit word as two chips' little-endian 16-bit words.
    fn halves(words: &[u32]) -> (Vec<u8>, Vec<u8>) {
        let lo = words.iter().flat_map(|w| (*w as u16).to_le_bytes()).collect();
        let hi = words.iter().flat_map(|w| ((w >> 16) as u16).to_le_bytes()).collect();
        (lo, hi)
    }

    #[test]
    fn link_bit_repair() {
        let words = [
            0x7884_0902, // link 1, copy 1: intact
            0x7984_0902, // link 1, copy 3: bit 9 lost -> 0x7984_0b02
            0x7904_0801, // link 0, copy 2: bit 9 lost -> 0x7904_0a01
            0x7880_0902, // link 1, copy 1 with bit 23 clear: copies disagree on bit 8, left alone
            0x3f80_0001, // 1.0000001: bits 25-26 set, not an attribute word
            0x7984_09c2, // bits 2-7 not clear: not an attribute word
        ];
        let (mut lo, hi) = halves(&words);
        assert_eq!(repair_link_bits(&mut lo, &hi, 9), 2);
        let got: Vec<u32> = lo
            .as_chunks::<2>()
            .0
            .iter()
            .zip(hi.as_chunks::<2>().0)
            .map(|(l, h)| u16::from_le_bytes(*l) as u32 | (u16::from_le_bytes(*h) as u32) << 16)
            .collect();
        assert_eq!(got, [0x7884_0902, 0x7984_0b02, 0x7904_0a01, 0x7880_0902, 0x3f80_0001, 0x7984_09c2]);
    }

    #[test]
    fn dropouts_name_polygon_low_halves() {
        for g in games::ALL {
            for d in g.dropouts {
                assert!(polygon_pair(g, d.chip).is_some(), "{}: {} is no polygon low half", g.id, d.chip);
                assert!(d.bit == 8 || d.bit == 9, "{}: only link bits can be restored", g.id);
            }
        }
    }

    #[test]
    fn srallyc_samples_fill_the_sound_board_window() {
        // The sound programs' sample tables fill 0x800000-0xFFFFFF, `.31` first
        // and `.37` last (docs/games/srallyc.md, vf2.md).
        for g in games::ALL.iter().chain(games::IN_PROGRESS).filter(|g| ["srallyc", "vf2"].contains(&g.id)) {
            let s: Vec<_> = g.files.iter().filter(|f| f.role == Role::Samples).collect();
            assert_eq!(s.iter().map(|f| f.size).sum::<usize>(), 0x80_0000, "{}", g.id);
            assert!(s[0].name.ends_with(".31") && s[3].name.ends_with(".37"), "{}", g.id);
        }
    }

    /// The original Model 2's sound board has two sockets for its 68000's
    /// ROMs, at 0 and 0x80000; one chip alone repeats through both.
    #[test]
    fn model2_sound_program_has_two_sockets() {
        let game = |id| games::find(id).unwrap().clone();
        for id in ["vcop", "vcopa", "daytona", "daytonas", "daytonase", "dayton93", "desert"] {
            let g: &'static Game = Box::leak(Box::new(game(id)));
            let chips = g.files.iter().map(|f| vec![f.name.as_bytes()[f.name.len() - 1]; f.size]).collect();
            let set = RomSet::from_chips(g, chips, false).unwrap();
            let program = set.sound_program();
            assert_eq!(program.len(), 0x10_0000, "{id}");
            let second = if id == "desert" { b'7' } else { b'8' };
            assert!(program[..0x8_0000].iter().all(|&b| b == b'7'), "{id}: the first socket");
            assert!(program[0x8_0000..].iter().all(|&b| b == second), "{id}: the second socket");
        }
    }

    #[test]
    fn manxtt_deluxe_has_a_second_sound_board() {
        let set = |g: &'static Game| {
            let chips = g.files.iter().map(|f| vec![f.name.as_bytes()[f.name.len() - 1]; f.size]).collect();
            RomSet::from_chips(g, chips, false).unwrap()
        };
        let (program, samples) = set(games::find("manxtt").unwrap()).second_sound_board().expect("deluxe");
        assert_eq!((program.len(), samples.len()), (0x2_0000, 0x20_0000));
        assert!(set(games::find("manxttc").unwrap()).second_sound_board().is_none(), "the twin");
        assert!(set(games::find("srallyc").unwrap()).second_sound_board().is_none());
    }

    #[test]
    fn manifests_have_program_pairs() {
        for g in games::ALL.iter().chain(games::IN_PROGRESS) {
            for role in [
                Role::Program,
                Role::MainData,
                Role::MainDataHigh,
                Role::CoproData,
                Role::Polygons,
                Role::Textures,
                Role::TgpData,
            ] {
                let n = g.files.iter().filter(|f| f.role == role).count();
                assert!(n % 2 == 0, "{}: {role:?} chips must come in pairs", g.id);
            }
        }
    }
}

#[cfg(test)]
mod locate_tests {
    //! Finding chips by content, with made-up chips (no ROM bytes anywhere).
    use super::*;
    use crate::zip::tests::archive_of;

    fn chip(seed: u8) -> Vec<u8> {
        (0..64u32).map(|i| (i as u8).wrapping_mul(seed | 1).wrapping_add(seed)).collect()
    }

    /// A game of four program chips (`hashed`: with their SHA-1s) on hotd's other settings.
    fn game(
        id: &'static str,
        parent: Option<&'static str>,
        names: [&'static str; 4],
        seeds: [u8; 4],
        hashed: bool,
    ) -> &'static Game {
        let files: Vec<RomFile> = names
            .iter()
            .zip(seeds)
            .map(|(&name, s)| RomFile {
                name,
                size: 64,
                sha1: if hashed { Box::leak(sha1_hex(&chip(s)).into_boxed_str()) } else { "" },
                role: Role::Program,
            })
            .collect();
        let mut g = games::find("hotd").unwrap().clone();
        g.id = id;
        g.parent = parent;
        g.files = Box::leak(files.into_boxed_slice());
        Box::leak(Box::new(g))
    }

    fn tmp(name: &str) -> PathBuf {
        // Under the repo's git-ignored scratch (not /tmp, which is memory here).
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch/romset-tests")
            .join(format!("remodel-locate-{name}-{}", std::process::id()));
        // (In the system's own spelling, as the index keeps it.)
        let d: PathBuf = d.components().collect();
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn load(g: &'static Game, root: &Path, verify: bool) -> Result<(RomSet, Vec<String>), Error> {
        RomSet::load_with(g, root, verify, &mut HashCache::memory())
    }

    fn expect(set: &RomSet, seeds: [u8; 4]) {
        for (c, s) in set.chips.iter().zip(seeds) {
            assert_eq!(*c, chip(s));
        }
    }

    const SEEDS: [u8; 4] = [3, 5, 7, 9];
    const NAMES: [&str; 4] = ["a.1", "a.2", "a.3", "a.4"];

    #[test]
    fn renamed_members_of_a_zip_are_found() {
        let g = game("t_renamed", None, NAMES, SEEDS, true);
        let root = tmp("renamed");
        // Not the set's name, not the chips' names, and in a different order.
        let members: Vec<(String, Vec<u8>)> =
            [3, 1, 0, 2].iter().map(|&i| (format!("x/{i:02}.bin"), chip(SEEDS[i]))).collect();
        let refs: Vec<(&str, &[u8])> = members.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
        for method in [0, 8] {
            fs::write(root.join("whatever.zip"), archive_of(&refs, method)).unwrap();
            let (set, warnings) = load(g, &root, true).unwrap();
            expect(&set, SEEDS);
            assert!(warnings.is_empty());
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn loose_files_in_subfolders_are_found() {
        let g = game("t_loose", None, NAMES, SEEDS, true);
        let root = tmp("loose");
        fs::create_dir_all(root.join("dump/one/two")).unwrap();
        fs::create_dir_all(root.join("other")).unwrap();
        fs::write(root.join("dump/one/two/p.bin"), chip(SEEDS[0])).unwrap();
        fs::write(root.join("dump/one/q.bin"), chip(SEEDS[1])).unwrap();
        fs::write(root.join("other/r"), chip(SEEDS[2])).unwrap();
        fs::write(root.join("s.rom"), chip(SEEDS[3])).unwrap();
        fs::write(root.join("other/same-size-other-bytes"), chip(42)).unwrap();
        let (set, _) = load(g, &root, true).unwrap();
        expect(&set, SEEDS);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_split_clone_finds_its_chips_in_its_own_and_its_parents_zip() {
        let seeds = [11, 13, 15, 17];
        let kid = game("t_kid", Some("t_par"), ["k.1", "k.2", "k.3", "k.4"], seeds, true);
        let root = tmp("split");
        // The clone's zip has its own two chips (renamed), the parent's holds the other two (renamed).
        fs::write(root.join("t_kid.zip"), archive_of(&[("zz", &chip(seeds[0])), ("yy", &chip(seeds[1]))], 8)).unwrap();
        fs::write(root.join("t_par.zip"), archive_of(&[("qq", &chip(seeds[2])), ("pp", &chip(seeds[3]))], 8)).unwrap();
        let (set, warnings) = load(kid, &root, true).unwrap();
        expect(&set, seeds);
        assert!(warnings.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_wrong_dump_under_the_right_name_gives_way_to_the_right_one_elsewhere() {
        let g = game("t_wrong", None, NAMES, SEEDS, true);
        let root = tmp("wrong-elsewhere");
        fs::create_dir_all(root.join("t_wrong")).unwrap();
        for (n, s) in NAMES.iter().zip(SEEDS) {
            fs::write(root.join("t_wrong").join(n), chip(s)).unwrap();
        }
        // a.2 is another dump of the same size under its name; the right one is in a zip, renamed.
        fs::write(root.join("t_wrong/a.2"), chip(99)).unwrap();
        fs::write(root.join("pack.zip"), archive_of(&[("renamed", &chip(SEEDS[1]))], 8)).unwrap();
        let (set, warnings) = load(g, &root, true).unwrap();
        expect(&set, SEEDS);
        assert!(warnings.is_empty());
        // The report says where each came from and how it checked.
        let checks: Vec<_> = set.sources.iter().map(|c| c.check.clone()).collect();
        assert_eq!(checks, [ChipCheck::Good, ChipCheck::ByContent, ChipCheck::Good, ChipCheck::Good]);
        assert!(set.sources[1].from.ends_with("pack.zip:renamed"), "{:?}", set.sources[1]);
        // Every chip's hashes are those of its bytes, from a file or a zip member alike.
        for (c, s) in set.sources.iter().zip(SEEDS) {
            assert_eq!((c.sha1.as_str(), c.crc32), (sha1_hex(&chip(s)).as_str(), png::crc32(&chip(s))), "{c:?}");
        }
        let summary = set.sources_summary();
        assert!(summary.starts_with("4 chips, all known-good, 1 found by content"), "{summary}");
        assert!(summary.contains("pack.zip") && summary.contains("t_wrong"), "{summary}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_wrong_dump_with_no_right_one_is_named_and_still_plays() {
        let g = game("t_bad", None, NAMES, SEEDS, true);
        let root = tmp("wrong-only");
        fs::create_dir_all(root.join("t_bad")).unwrap();
        for (n, s) in NAMES.iter().zip(SEEDS) {
            fs::write(root.join("t_bad").join(n), chip(s)).unwrap();
        }
        fs::write(root.join("t_bad/a.3"), chip(99)).unwrap();
        let (set, warnings) = load(g, &root, false).unwrap();
        assert_eq!(set.chips[2], chip(99));
        assert_eq!(set.sources[2].check, ChipCheck::Wrong);
        let text = set.sources_text();
        assert!(text.contains("3 known-good, 1 NOT the known-good dump"), "{text}");
        let line = text.lines().find(|l| l.contains("a.3")).unwrap();
        let want = format!("sha1 {} crc32 {:08x}", sha1_hex(&chip(99)), png::crc32(&chip(99)));
        assert!(line.contains(&want), "{line}");
        assert!(line.contains(&format!("NOT the known-good dump (expected sha1 {})", g.files[2].sha1)), "{line}");
        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert!(
            w.contains("a.3")
                && w.contains(&Path::new("t_bad").join("a.3").display().to_string())
                && w.contains(&sha1_hex(&chip(99)))
                && w.contains(g.files[2].sha1),
            "{w}"
        );
        // With verify it is an error that says the same.
        let e = load(g, &root, true).err().unwrap();
        assert!(matches!(&e, Error::Hash { name: "a.3", file, .. } if Path::new(file).ends_with("t_bad/a.3")), "{e}");
        let text = e.to_string();
        let at = Path::new("t_bad").join("a.3").display().to_string();
        assert!(text.contains(&at) && text.contains(g.files[2].sha1), "{text}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_chip_is_missing_and_a_manifest_without_hashes_goes_by_name() {
        let g = game("t_missing", None, NAMES, SEEDS, true);
        let root = tmp("missing");
        fs::write(root.join("a.1"), chip(SEEDS[0])).unwrap();
        assert!(matches!(load(g, &root, false).err().unwrap(), Error::Missing { name: "a.2", .. }));
        let plain = game("t_plain", None, NAMES, SEEDS, false);
        for (n, s) in NAMES.iter().zip(SEEDS) {
            fs::write(root.join(n), chip(s.wrapping_add(100))).unwrap();
        }
        let (set, warnings) = load(plain, &root, false).unwrap();
        expect(&set, SEEDS.map(|s| s.wrapping_add(100)));
        assert!(warnings.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_set_in_a_7z_is_found_by_name_and_by_content() {
        use crate::sevenz::tests::sevenz_of;
        let g = game("t_sevenz", None, NAMES, SEEDS, true);
        let chips: Vec<Vec<u8>> = SEEDS.iter().map(|&s| chip(s)).collect();
        for solid in [true, false] {
            // By name: <set>.7z holding the chips under their manifest names.
            let root = tmp("sevenz-name");
            let named: Vec<(&str, &[u8])> = NAMES.iter().copied().zip(chips.iter().map(|c| c.as_slice())).collect();
            fs::write(root.join("t_sevenz.7z"), sevenz_of(&named, solid)).unwrap();
            let (set, warnings) = load(g, &root, true).unwrap();
            expect(&set, SEEDS);
            assert!(warnings.is_empty());
            assert!(set.sources_text().contains("t_sevenz.7z:"), "{}", set.sources_text());
            assert_eq!(sets_in(&root), ["t_sevenz"]);
            fs::remove_dir_all(&root).unwrap();
            // By content: any archive name, any member names.
            let root = tmp("sevenz-content");
            let odd: Vec<(&str, &[u8])> =
                [("q/9", &chips[3]), ("q/1", &chips[1]), ("q/7", &chips[0]), ("q/2", &chips[2])]
                    .iter()
                    .map(|&(n, c)| (n, c.as_slice()))
                    .collect();
            fs::write(root.join("mixed.7z"), sevenz_of(&odd, solid)).unwrap();
            let (set, warnings) = load(g, &root, true).unwrap();
            expect(&set, SEEDS);
            assert!(warnings.is_empty());
            assert!(has_every_chip(g, &mut Locator::new(&root), &mut HashCache::memory()));
            fs::remove_dir_all(&root).unwrap();
        }
    }

    #[test]
    fn a_cold_scan_decodes_each_solid_block_once() {
        use crate::sevenz::{clear_cache_under, decodes_of, tests::sevenz_of};
        // Four archives, each a solid block holding chips of three sizes; one chip of each size
        // is asked for in turn, the block cache emptied in between (as eviction would).
        let root = tmp("coldscan");
        let sized = |seed: u8, n: usize| -> Vec<u8> {
            (0..n).map(|i| (i as u8).wrapping_mul(seed | 1).wrapping_add(seed)).collect()
        };
        let sizes = [64usize, 96, 128];
        let mut wanted: Vec<Vec<RomFile>> = vec![Vec::new(); 3];
        let mut paths = Vec::new();
        for a in 0..4u8 {
            let bodies: Vec<Vec<u8>> = sizes.iter().map(|&n| sized(a * 3 + n as u8, n)).collect();
            let names: Vec<String> = (0..3).map(|i| format!("m{i}")).collect();
            let members: Vec<(&str, &[u8])> =
                names.iter().map(|n| n.as_str()).zip(bodies.iter().map(|b| b.as_slice())).collect();
            let path = root.join(format!("s{a}.7z"));
            fs::write(&path, sevenz_of(&members, true)).unwrap();
            paths.push(path);
            for (i, b) in bodies.iter().enumerate() {
                wanted[i].push(RomFile {
                    name: "x",
                    size: b.len(),
                    sha1: Box::leak(sha1_hex(b).into_boxed_str()),
                    role: Role::Program,
                });
            }
        }
        let mut locator = Locator::new(&root);
        let mut cache = HashCache::memory();
        for size_class in &wanted {
            for rom in size_class {
                assert!(locator.find(rom, &mut cache, false).is_some());
                clear_cache_under(&root);
            }
        }
        for p in &paths {
            assert_eq!(decodes_of(p), 1, "{}", p.display());
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_scan_matches_7z_members_by_directory_crc_without_unpacking() {
        use crate::sevenz::{decodes_of, tests::sevenz_of};
        // (Seeds of their own: the registered CRCs would let other tests' chips skip hashing.)
        const SEEDS_CRC: [u8; 4] = [21, 23, 25, 27];
        let g = game("t_crcscan", None, NAMES, SEEDS_CRC, true);
        let root = tmp("crcscan");
        let chips: Vec<Vec<u8>> = SEEDS_CRC.iter().map(|&s| chip(s)).collect();
        for (f, c) in g.files.iter().zip(&chips) {
            crate::games::test_crcs().push((f.sha1.to_string(), png::crc32(c)));
        }
        let odd: Vec<(&str, &[u8])> =
            ["q/9", "q/1", "q/7", "q/2"].into_iter().zip(chips.iter().map(|c| c.as_slice())).collect();
        let path = root.join("mixed.7z");
        fs::write(&path, sevenz_of(&odd, true)).unwrap();
        // Listed, with the block never decoded.
        assert!(has_every_chip(g, &mut Locator::new(&root), &mut HashCache::memory()));
        assert_eq!(decodes_of(&path), 0);
        // Loading still unpacks and checks every chip's SHA-1 (once, a solid block).
        let (set, warnings) = load(g, &root, true).unwrap();
        expect(&set, SEEDS_CRC);
        assert!(warnings.is_empty());
        assert_eq!(decodes_of(&path), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    /// Three 7z archives of two chips each in a fresh folder, with a hash cache file beside
    /// which the index cache is kept.
    fn index_folder(name: &str) -> (PathBuf, PathBuf) {
        use crate::sevenz::tests::sevenz_of;
        let root = tmp(name);
        for a in 0..3u8 {
            let (x, y) = (chip(a * 2 + 1), chip(a * 2 + 2));
            fs::write(root.join(format!("s{a}.7z")), sevenz_of(&[("one", &x), ("two", &y)], a % 2 == 0)).unwrap();
        }
        // The cache files live in the folder's sibling, removed with it by `done`.
        let cache = tmp(&format!("{name}-cache")).join("sha1.tsv");
        (root, cache)
    }

    /// Remove an index test's folders.
    fn done(root: &Path, cache: &Path) {
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(cache.parent().unwrap()).unwrap();
    }

    fn walk(root: &Path, cache: &Path) -> (Vec<String>, (usize, usize)) {
        let mut l = Locator::cached(root, &HashCache::at(cache));
        let stats = l.walk_stats();
        (l.listing(), stats)
    }

    #[test]
    fn an_unchanged_folder_is_indexed_from_the_cache_without_opening_an_archive() {
        let (root, cache) = index_folder("idx-hit");
        let (first, stats) = walk(&root, &cache);
        assert_eq!(stats, (3, 0), "nothing cached yet");
        assert!(!first.is_empty());
        let (second, stats) = walk(&root, &cache);
        assert_eq!(stats, (0, 3), "every archive from the cache");
        assert_eq!(second, first, "the same index");
        // A chip found through a cached entry is still read from its archive and checked.
        let rom =
            RomFile { name: "x", size: 64, sha1: Box::leak(sha1_hex(&chip(3)).into_boxed_str()), role: Role::Program };
        let mut l = Locator::cached(&root, &HashCache::at(&cache));
        let (c, data) = l.find(&rom, &mut HashCache::memory(), true).expect("found");
        assert_eq!(data, chip(3));
        assert!(c.label().ends_with("s1.7z:one"), "{}", c.label());
        assert_eq!(l.walk_stats().0, 0);
        done(&root, &cache);
    }

    #[test]
    fn a_changed_size_or_time_reopens_that_archive_only() {
        use crate::sevenz::tests::sevenz_of;
        let (root, cache) = index_folder("idx-change");
        walk(&root, &cache);
        // Another size (new content): one archive is read again and its new member is indexed.
        let extra = vec![9u8; 100];
        fs::write(root.join("s1.7z"), sevenz_of(&[("new", &extra)], false)).unwrap();
        let (listing, stats) = walk(&root, &cache);
        assert_eq!(stats, (1, 2));
        assert!(listing.iter().any(|l| l.starts_with("100 ") && l.contains("s1.7z:new")), "{listing:?}");
        assert!(!listing.iter().any(|l| l.contains("s1.7z:one")), "{listing:?}");
        // Same size, another modification time.
        let f = fs::OpenOptions::new().write(true).open(root.join("s2.7z")).unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600)).unwrap();
        drop(f);
        assert_eq!(walk(&root, &cache).1, (1, 2));
        assert_eq!(walk(&root, &cache).1, (0, 3));
        done(&root, &cache);
    }

    #[test]
    fn a_corrupt_or_old_index_cache_is_a_scan() {
        let (root, cache) = index_folder("idx-bad");
        let index_file = cache.with_file_name("sha1.tsv.index");
        let (want, _) = walk(&root, &cache);
        let good = fs::read_to_string(&index_file).unwrap();
        let path_of_s0 = root.join("s0.7z").display().to_string();
        let stamp_of_s0 =
            good.lines().find(|l| l.contains(&path_of_s0)).unwrap().split('\t').nth(2).unwrap().to_string();
        let lies = format!("A\t{path_of_s0}\t{stamp_of_s0}\t1\nM\tlie\t64\tdeadbeef\n");
        let bad: Vec<(&str, String)> = vec![
            ("garbage", "\u{0}\u{1}not a cache\n".into()),
            ("empty", String::new()),
            ("other version", format!("remodel-rom-index\t0\n{lies}")),
            ("no version", lies.clone()),
            ("truncated", good[..good.len() / 2].to_string()),
            ("cut inside the last line", good[..good.len() - 3].to_string()),
            ("bad count", good.replacen("\t2\n", "\t9\n", 1)),
            ("bad crc", good.replacen("\t-\n", "\tzz\n", 1).replacen("M\tone\t64\t", "M\tone\t64\tzz", 1)),
        ];
        for (what, text) in bad {
            fs::write(&index_file, &text).unwrap();
            let (got, stats) = walk(&root, &cache);
            assert_eq!(got, want, "{what}");
            assert_eq!(stats, (3, 0), "{what}: scanned");
            // ...and the scan rewrote a good file.
            assert_eq!(walk(&root, &cache).1, (0, 3), "{what}: rewritten");
        }
        // A cache file that is a folder, and no cache path at all, are scans too.
        fs::remove_file(&index_file).unwrap();
        fs::create_dir(&index_file).unwrap();
        assert_eq!(walk(&root, &cache), (want.clone(), (3, 0)));
        let mut l = Locator::cached(&root, &HashCache::memory());
        assert_eq!((l.walk_stats(), l.listing()), ((3, 0), want));
        done(&root, &cache);
    }

    #[test]
    fn an_archive_that_failed_to_open_is_tried_again_and_a_zip_is_cached_like_a_7z() {
        let (root, cache) = index_folder("idx-fail");
        let members = [("one", chip(11)), ("two", chip(12))];
        let refs: Vec<(&str, &[u8])> = members.iter().map(|(n, d)| (*n, d.as_slice())).collect();
        let good = archive_of(&refs, 8);
        // Unreadable on the first run (damaged), found on the second.
        // Damaged but the same length: its end-of-central-directory record is overwritten.
        let mut damaged = good.clone();
        let at = damaged.len() - 22;
        damaged[at..].fill(0);
        fs::write(root.join("z.zip"), &damaged).unwrap();
        let (first, stats) = walk(&root, &cache);
        assert_eq!(stats, (4, 0));
        assert!(!first.iter().any(|l| l.contains("z.zip")));
        let index_file = cache.with_file_name("sha1.tsv.index");
        assert!(!fs::read_to_string(&index_file).unwrap().contains("z.zip"), "not remembered");
        // Same size and time, now readable (as when another program let go of it).
        let t = fs::metadata(root.join("z.zip")).unwrap().modified().unwrap();
        fs::write(root.join("z.zip"), &good).unwrap();
        fs::OpenOptions::new().write(true).open(root.join("z.zip")).unwrap().set_modified(t).unwrap();
        let (second, stats) = walk(&root, &cache);
        assert_eq!(stats, (1, 3), "only the one that failed is opened (same size and time as before)");
        assert_eq!(second.iter().filter(|l| l.contains("z.zip:")).count(), 2, "{second:?}");
        // From now on a zip is served from the cache.
        let (third, stats) = walk(&root, &cache);
        assert_eq!((third, stats), (second, (0, 4)));
        done(&root, &cache);
    }

    #[test]
    fn another_folders_entries_survive_and_a_removed_archive_drops_out() {
        let (a, cache) = index_folder("idx-two-a");
        let (b, cache_b) = index_folder("idx-two-b");
        walk(&a, &cache);
        walk(&b, &cache);
        // Both folders are in the one file.
        let text = fs::read_to_string(cache.with_file_name("sha1.tsv.index")).unwrap();
        assert!(text.contains(&a.display().to_string()) && text.contains(&b.display().to_string()));
        assert_eq!(walk(&a, &cache).1, (0, 3));
        assert_eq!(walk(&b, &cache).1, (0, 3));
        // An archive removed from a: gone from its listing and from the file; b keeps its own.
        fs::remove_file(a.join("s1.7z")).unwrap();
        let (listing, stats) = walk(&a, &cache);
        assert_eq!(stats, (0, 2));
        assert!(!listing.iter().any(|l| l.contains("s1.7z")));
        let text = fs::read_to_string(cache.with_file_name("sha1.tsv.index")).unwrap();
        assert!(!text.contains(&a.join("s1.7z").display().to_string()));
        assert!(text.contains(&b.join("s1.7z").display().to_string()));
        assert_eq!(walk(&b, &cache).1, (0, 3));
        done(&a, &cache);
        done(&b, &cache_b);
    }

    #[test]
    fn a_start_with_nothing_new_does_not_rewrite_the_index() {
        let (root, cache) = index_folder("idx-norewrite");
        fs::write(root.join("bad.zip"), b"not a zip").unwrap();
        walk(&root, &cache);
        let index_file = cache.with_file_name("sha1.tsv.index");
        let t = fs::metadata(&index_file).unwrap().modified().unwrap() - std::time::Duration::from_secs(100);
        fs::OpenOptions::new().write(true).open(&index_file).unwrap().set_modified(t).unwrap();
        // The failed archive is tried again each start, but it is no reason to write the file.
        assert_eq!(walk(&root, &cache).1, (1, 3));
        assert_eq!(fs::metadata(&index_file).unwrap().modified().unwrap(), t, "not rewritten");
        done(&root, &cache);
    }

    #[test]
    fn a_relative_rom_folder_is_cached_under_absolute_paths() {
        let (root, cache) = index_folder("idx-rel");
        let cwd = std::env::current_dir().unwrap();
        let rel = pathdiff(&root, &cwd);
        let (listing, _) = walk(&rel, &cache);
        assert!(!listing.is_empty());
        let text = fs::read_to_string(cache.with_file_name("sha1.tsv.index")).unwrap();
        assert!(text.lines().filter(|l| l.starts_with("A\t")).all(|l| l.split('\t').nth(1).unwrap().starts_with('/')
            || l.split('\t').nth(1).unwrap().chars().nth(1) == Some(':')));
        // The same folder given absolute hits the same entries.
        assert_eq!(walk(&root, &cache).1, (0, 3));
        done(&root, &cache);
    }

    /// `to` as a path relative to `from` (both absolute, under the same prefix here).
    fn pathdiff(to: &Path, from: &Path) -> PathBuf {
        let (t, f): (Vec<_>, Vec<_>) = (to.components().collect(), from.components().collect());
        let common = t.iter().zip(&f).take_while(|(a, b)| a == b).count();
        let mut out = PathBuf::new();
        for _ in common..f.len() {
            out.push("..");
        }
        for c in &t[common..] {
            out.push(c);
        }
        out
    }

    #[test]
    fn listing_a_real_folder_twice_through_the_on_disk_cache_gives_the_same_sets() {
        // Real sets, when this tree has them: each linked under another name (found by
        // content, variants through their parent's chips) and one under its own name.
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        let sets: Vec<PathBuf> = fs::read_dir(&rom)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "zip") && p.is_file())
            .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with("m2emu"))
            .collect();
        if sets.len() < 2 {
            eprintln!("skipped: no rom/ in this tree");
            return;
        }
        let root = tmp("e2e");
        let cachedir = tmp("e2e-cache");
        for (i, p) in sets.iter().enumerate() {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let target = if i == 0 { name } else { format!("renamed_{name}") };
            #[cfg(unix)]
            std::os::unix::fs::symlink(fs::canonicalize(p).unwrap(), root.join(target)).unwrap();
            #[cfg(not(unix))]
            fs::copy(p, root.join(target)).unwrap();
        }
        let plain = sets_with_clones_in(&root, &mut HashCache::memory());
        let file = cachedir.join("sha1.tsv");
        let mut cache = HashCache::at(&file);
        let cold = sets_with_clones_in(&root, &mut cache);
        cache.save();
        let mut cache = HashCache::at(&file);
        let warm = sets_with_clones_in(&root, &mut cache);
        assert_eq!(cold, plain, "the cache changes nothing");
        let watched = sets_with_clones_scan(&root, &mut HashCache::memory(), &mut |_| true).unwrap();
        assert_eq!((watched.sets, watched.files), (plain.clone(), sets.len()), "nor does watching");
        assert_eq!(warm, plain, "nor does a cache hit");
        assert!(file.with_file_name("sha1.tsv.index").exists());
        let (opened, cached) = Locator::cached(&root, &HashCache::at(&file)).walk_stats();
        assert_eq!((opened, cached > 0), (0, true), "the warm walk used the cache");
        let second = sets[1].file_stem().unwrap().to_string_lossy().to_string();
        assert!(plain.contains(&second), "{second} (linked under another name) not in {plain:?}");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&cachedir).unwrap();
    }

    #[test]
    fn a_watched_scan_counts_every_file_and_stops_when_told() {
        let root = tmp("watched");
        fs::create_dir_all(root.join("sub/deeper")).unwrap();
        for f in ["a.zip", "b.bin", "sub/c.bin", "sub/deeper/d.zip", ".hidden"] {
            fs::write(root.join(f), b"not a zip").unwrap();
        }
        let file = tmp("watched-cache").join("sha1.tsv");
        let mut seen = Vec::new();
        let done = sets_with_clones_scan(&root, &mut HashCache::at(&file), &mut |at| {
            if at.total > 0 && at.done < at.total {
                seen.push((at.done, at.total, at.file.to_string()));
            }
            true
        })
        .unwrap();
        let named: Vec<_> = seen.iter().map(|(d, t, f)| (*d, *t, f.as_str())).collect();
        assert_eq!(named, [(0, 4, "a.zip"), (1, 4, "b.bin"), (2, 4, "c.bin"), (3, 4, "d.zip")]);
        assert_eq!(done.files, 4);
        assert_eq!(done.sets, sets_with_clones_in(&root, &mut HashCache::memory()));
        // Stopped while listing, while reading and while checking.
        for stop in [0, 5, 9] {
            let mut n = 0;
            let out = sets_with_clones_scan(&root, &mut HashCache::memory(), &mut |_| {
                n += 1;
                n <= stop
            });
            assert_eq!(out, None, "stopped after {stop}");
        }
        // A folder that isn't there holds nothing.
        let gone = sets_with_clones_scan(&root.join("gone"), &mut HashCache::memory(), &mut |_| true);
        assert_eq!(gone, Some(Scanned { sets: Vec::new(), files: 0 }));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_folder_is_walked_only_for_what_is_not_there_by_name_and_once() {
        let root = tmp("walks");
        for game in games::ALL {
            fs::write(root.join(format!("{}.zip", game.id)), b"not a zip").unwrap();
            for v in variants::of(game.id).filter(|v| v.plays) {
                fs::write(root.join(format!("{}.zip", v.id)), b"not a zip").unwrap();
            }
        }
        // Each walk begins by telling the folder's own name.
        let name = root.file_name().unwrap().to_str().unwrap().to_string();
        let scan = || {
            let (mut walks, mut told) = (0, 0);
            let out = sets_with_clones_scan(&root, &mut HashCache::memory(), &mut |at| {
                told += 1;
                walks += usize::from(at.total == 0 && at.file == name);
                true
            });
            (walks, told, out.unwrap())
        };
        let (walks, told, all) = scan();
        assert_eq!((walks, told, all.files), (0, 0, 0), "every set by name: nothing is walked");
        // Two games to look for: one walk between them.
        for game in &games::ALL[..2] {
            fs::remove_file(root.join(format!("{}.zip", game.id))).unwrap();
        }
        let (walks, _, found) = scan();
        assert_eq!(walks, 1);
        assert_eq!(found.files, fs::read_dir(&root).unwrap().count());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_stopped_walk_keeps_the_archives_it_read() {
        let root = tmp("stopped");
        for i in 1..=3 {
            fs::write(root.join(format!("{i}.zip")), archive_of(&[("a.bin", &chip(i))], 0)).unwrap();
        }
        let file = tmp("stopped-cache").join("sha1.tsv");
        let mut l = Locator::cached(&root, &HashCache::at(&file));
        // Stopped before the third.
        assert_eq!(l.walk(&mut |at| at.total == 0 || at.done < 2), None);
        assert_eq!(Locator::cached(&root, &HashCache::at(&file)).walk_stats(), (1, 2));
        // And a walk stopped early again loses none of what is kept.
        fs::write(root.join("0.zip"), archive_of(&[("b.bin", &chip(9))], 0)).unwrap();
        let mut l = Locator::cached(&root, &HashCache::at(&file));
        assert_eq!(l.walk(&mut |at| at.total == 0 || at.done < 1), None);
        assert_eq!(Locator::cached(&root, &HashCache::at(&file)).walk_stats(), (0, 4));
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_member_whose_directory_crc_is_not_the_chips_is_not_unpacked_and_hashed() {
        use crate::sevenz::{decodes_of, tests::sevenz_of};
        const WANT: [u8; 4] = [31, 33, 35, 37];
        let g = game("t_crcskip", None, NAMES, WANT, true);
        for (f, s) in g.files.iter().zip(WANT) {
            crate::games::test_crcs().push((f.sha1.to_string(), png::crc32(&chip(s))));
        }
        // Chips of the right size, none of them the right bytes.
        let root = tmp("crcskip");
        let others: Vec<Vec<u8>> = [41u8, 43, 45, 47].iter().map(|&s| chip(s)).collect();
        let members: Vec<(&str, &[u8])> =
            ["m1", "m2", "m3", "m4"].into_iter().zip(others.iter().map(|c| c.as_slice())).collect();
        let path = root.join("other.7z");
        fs::write(&path, sevenz_of(&members, true)).unwrap();
        assert!(!has_every_chip(g, &mut Locator::new(&root), &mut HashCache::memory()));
        assert_eq!(decodes_of(&path), 0);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_zip_wins_over_a_7z_of_the_same_set() {
        use crate::sevenz::tests::sevenz_of;
        let g = game("t_both", None, NAMES, SEEDS, false);
        let root = tmp("both");
        let zipped: Vec<Vec<u8>> = SEEDS.iter().map(|&s| chip(s)).collect();
        let other: Vec<Vec<u8>> = [11u8, 13, 15, 17].iter().map(|&s| chip(s)).collect();
        let pairs = |c: &'_ [Vec<u8>]| -> Vec<(&'static str, Vec<u8>)> {
            NAMES.iter().copied().zip(c.iter().cloned()).collect()
        };
        let (zp, sp) = (pairs(&zipped), pairs(&other));
        let zr: Vec<(&str, &[u8])> = zp.iter().map(|(n, c)| (*n, c.as_slice())).collect();
        let sr: Vec<(&str, &[u8])> = sp.iter().map(|(n, c)| (*n, c.as_slice())).collect();
        fs::write(root.join("t_both.zip"), archive_of(&zr, 8)).unwrap();
        fs::write(root.join("t_both.7z"), sevenz_of(&sr, true)).unwrap();
        let (set, _) = load(g, &root, false).unwrap();
        expect(&set, SEEDS);
        // Without the zip the 7z is used.
        fs::remove_file(root.join("t_both.zip")).unwrap();
        let (set, _) = load(g, &root, false).unwrap();
        expect(&set, [11, 13, 15, 17]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_damaged_7z_set_says_which_file() {
        let g = game("t_bad7z", None, NAMES, SEEDS, true);
        let root = tmp("bad7z");
        fs::write(root.join("t_bad7z.7z"), b"7z\xbc\xaf\x27\x1c garbage garbage garbage garbage").unwrap();
        let e = load(g, &root, true).err().expect("no set");
        assert!(e.to_string().contains("t_bad7z.7z"), "{e}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_game_is_listed_when_its_chips_are_there_under_any_names() {
        let g = game("t_listed", None, NAMES, SEEDS, true);
        let root = tmp("listed");
        let mut cache = HashCache::memory();
        assert!(!has_every_chip(g, &mut Locator::new(&root), &mut cache));
        fs::write(root.join("m.zip"), archive_of(&[("a", &chip(SEEDS[0])), ("b", &chip(SEEDS[1]))], 8)).unwrap();
        assert!(!has_every_chip(g, &mut Locator::new(&root), &mut cache), "two of four");
        fs::create_dir_all(root.join("loose")).unwrap();
        fs::write(root.join("loose/c"), chip(SEEDS[2])).unwrap();
        fs::write(root.join("loose/d"), chip(SEEDS[3])).unwrap();
        assert!(has_every_chip(g, &mut Locator::new(&root), &mut cache));
        let plain = game("t_listed_plain", None, NAMES, SEEDS, false);
        assert!(!has_every_chip(plain, &mut Locator::new(&root), &mut cache), "no hashes, no content match");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn hashes_are_cached_between_runs_and_a_changed_file_is_hashed_again() {
        let g = game("t_cache", None, NAMES, SEEDS, true);
        let root = tmp("cache");
        let cache_file = root.join("cache/rom-sha1.tsv");
        // The set sits under `sets`, so the cache file is not among its files.
        let sets = root.join("sets");
        fs::create_dir_all(&sets).unwrap();
        let zip = |seeds: [u8; 4]| {
            let chips: Vec<Vec<u8>> = seeds.iter().map(|&s| chip(s)).collect();
            archive_of(&[("a", &chips[0]), ("b", &chips[1]), ("c", &chips[2]), ("d", &chips[3])], 8)
        };
        fs::write(sets.join("m.zip"), zip(SEEDS)).unwrap();
        let mut cache = HashCache::at(&cache_file);
        RomSet::load_with(g, &sets, true, &mut cache).unwrap();
        cache.save();
        let saved = fs::read_to_string(&cache_file).unwrap();
        assert!(saved.contains(g.files[0].sha1), "the cache holds the chips' hashes");
        assert_eq!(HashCache::at(&cache_file).len(), saved.lines().count());
        // A zip with other content (so another stamp or CRC) does not borrow the old entries.
        fs::write(sets.join("m.zip"), zip([1, 2, 4, 6])).unwrap();
        let mut cache = HashCache::at(&cache_file);
        assert!(RomSet::load_with(g, &sets, true, &mut cache).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
