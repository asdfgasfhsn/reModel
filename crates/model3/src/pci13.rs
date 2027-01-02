//! PCI device 13: the device the games send their megabytes to through
//! the SCSI chip, at the address they give it (0x8000_0000): the 3D
//! hardware.
//!
//! What is modelled is only what the games have needed so far
//! (docs/hw/model3.md): where it is, one bit of its status, its
//! memories as stores of what was last written to them, and the two
//! sheets the pictures sent to it are laid out on. `scene` reads the
//! memories; the device itself does nothing with them.

/// The device number, and the configuration register the games set its
/// address with.
pub const PCI_DEVICE: u32 = 13;
pub const PCI_BASE: u32 = 0x10;

/// Nine little-endian words of status, read once a frame.
pub const STATUS: u32 = 0x0400_0000;
pub const STATUS_WORDS: u32 = 9;
/// A bit of the first word that the games wait to see change, and time
/// against the frame interrupt: it changes at one point in each frame.
pub const STATUS_FLIP: u32 = 0x0200_0000;

/// The device's vendor and device numbers, register 0 of its
/// configuration: what `lostwsga` looks for there before it sets the
/// device up and sends it anything (0x11DB is Sega's vendor number).
pub const ID: u32 = 0x16c3_11db;

/// Where the device answers before a game says where (`Device::base`).
pub const BASE: u32 = 0x8000_0000;

/// A word the games write 0xDEAD_DEAD to once they have sent a frame's
/// data.
pub const TRIGGER: u32 = 0x0800_0000;
/// A word the games write the address of a picture in the model ROM to:
/// the device takes the picture from there.
pub const WORD: u32 = 0x1000_0000;
/// The two words after it (`Device::write`).
pub const WORD_PLACE: u32 = WORD + 4;
pub const WORD_LENGTH: u32 = WORD + 8;
/// Which of the `MEMORIES` pictures are sent to.
const PICTURES: usize = 2;

/// The sheets pictures are placed on, each this many points. How the
/// hardware keeps them, and where it puts a picture's smaller sizes, is
/// unknown: the model keeps each smaller size on a sheet of its own,
/// half the one before across and down, the picture at half its place.
pub const SHEETS: usize = 2;
pub const SHEET_WIDTH: usize = 2048;
pub const SHEET_HEIGHT: usize = 1024;
/// How many sizes of the sheets are kept: the full one and each half
/// the one before. (A picture comes with its sizes down to the one
/// whose shorter side is 2.)
pub const LEVELS: usize = 8;

/// Where in [`Device::sheets`] the sheets of size `level` start (0 the
/// full size); for `LEVELS`, how many points there are in all.
pub const fn level_from(level: usize) -> usize {
    let (mut from, mut k) = (0, 0);
    while k < level {
        from += SHEETS * (SHEET_WIDTH >> k) * (SHEET_HEIGHT >> k);
        k += 1;
    }
    from
}
/// What pictures are placed in units of, and the smallest they come.
pub const PLACE: usize = 32;
/// In the word sent with a picture: it is not a picture but a table
/// (of what is unknown), and the three bits that are all set for a
/// picture of 16-bit points.
pub const PICTURE_TABLE: u32 = 0x8000_0000;
pub const PICTURE_POINTS: u32 = 0x00e0_0000;
/// The same three bits as 1 and 2: a picture of 8-bit points, four to
/// a word, which go in one byte of the sheet's points and leave the
/// other (`lostwsga` sends both kinds to the same places).
pub const PICTURE_BYTES_A: u32 = 0x0020_0000;
pub const PICTURE_BYTES_B: u32 = 0x0040_0000;
const BYTE_A: usize = 0;
/// Bits 24 and 25 of that word: which of a picture's sizes are sent.
/// 0 is all of them, the full size first (all the first board's games
/// and `srally2` send); 1 the full size alone; 2 the smaller sizes
/// alone, from the half size down. `harley` sends all three (55, 50
/// and 50 times in 5,000 frames: a third more points than the full
/// size has, as many, and a third as many).
pub const PICTURE_SIZES: u32 = 0x0300_0000;
pub const PICTURE_FULL_ONLY: u32 = 0x0100_0000;
pub const PICTURE_SMALLER_ONLY: u32 = 0x0200_0000;

/// Where and how big the word sent with a picture says it is: the
/// sheet, across, down, width, height.
pub fn picture_place(word: u32) -> (usize, usize, usize, usize, usize) {
    let field = |shift: u32, mask: u32| (word >> shift & mask) as usize;
    (field(20, 1), field(0, 0x3f) * PLACE, field(7, 0x1f) * PLACE, PLACE << field(14, 7), PLACE << field(17, 7))
}

/// Where in a picture `width` by `height` its point number `n` is.
/// Points are sent in tiles of 8 by 8, a row of tiles at a time; a tile
/// in fours of 2 by 2, a row of fours at a time. A picture less than 8
/// across or down (the smallest sizes) is in tiles as wide or tall as
/// it is: by how its points compare with those of the size above, for
/// a side of 4.
pub fn point_place(n: usize, width: usize, height: usize) -> (usize, usize) {
    let (wide, tall) = (width.clamp(2, 8), height.clamp(2, 8));
    let (tile, p) = (n / (wide * tall), n % (wide * tall));
    let (across, down) = (tile % (width / wide).max(1) * wide, tile / (width / wide).max(1) * tall);
    let four = p / 4;
    (across + four % (wide / 2) * 2 + (p & 1), down + four / (wide / 2) * 2 + (p >> 1 & 1))
}
/// Where the five memories start. How big each is is unconfirmed; none
/// has been written more than 2 MB in.
pub const MEMORIES: [u32; 5] = [0x0c00_0000, 0x0e00_0000, 0x1400_0000, 0x1800_0000, 0x1c00_0000];
/// How much of each the model keeps: a write further in is not known.
pub const KEEP: usize = 8 << 20;

#[derive(Clone, Default)]
pub struct Device {
    /// The PCI configuration registers the games write, by number.
    config: [u32; 16],
    /// The first status word.
    pub status: u32,
    /// The memories, in the order of `MEMORIES`, each as long as the
    /// furthest write into it, holding the bytes as they were written.
    pub memories: [Vec<u8>; 5],
    /// What was last written to `WORD`, as the device's little-endian
    /// word.
    pub word: u32,
    /// The word written after it, kept for the third.
    named: u32,
    /// How many times `TRIGGER` was written, and what with.
    pub triggers: u64,
    pub last_trigger: u32,
    /// The sheets' points, a sheet after another, a row at a time, and
    /// after them each smaller size of the sheets the same way
    /// (`level_from`); empty until a picture is placed.
    sheets: Vec<u16>,
    /// How many pictures were placed, and how many things sent as
    /// pictures were not (tables, and anything not understood).
    pub pictures: u64,
    pub not_pictures: u64,
    /// Keep the scene as it is each time the trigger is written.
    pub latch: bool,
    /// The scene's two memories and the model memory at the last trigger.
    latched: Option<Box<Latched>>,
    /// Copies of them given back (`Device::give_back`), to be brought up
    /// to date at the next trigger rather than made anew.
    spare: Vec<Latched>,
    /// For each of those memories, the count of latches (`epoch`) when
    /// each 4 KB page of it was last written: a copy made at a latch
    /// is brought up to date by copying only the pages written since.
    written: [Vec<u32>; 3],
    epoch: u32,
    /// Of a device made by `take_triggered`: the latch its memories are
    /// a copy of. And the device that latched (a number of its own, given
    /// at its first latch): a copy given back to another device, whose
    /// latches are counted apart, is not used (the player shows run-ahead's
    /// machine or the real one, and a reset makes a new one).
    from_epoch: u32,
    owner: u64,
    /// The parts of the sheets pictures were placed on since they were
    /// last taken (`take_sheet_parts`), or None when that is not known
    /// (from new, after a load, or when too many were placed): then all
    /// of them have changed.
    placed: Option<Vec<[usize; 5]>>,
    /// For a copy of the device (`copy_from`, run-ahead's): a byte for
    /// each 4 KB page of each memory and for each row of the sheets (of
    /// every size, `sheet_row`), set when it is written, until a copy
    /// takes them. Past their ends: not written since.
    dirty: [Vec<u8>; 5],
    rows: Vec<u8>,
}

/// How many rows the sheets have, of all their sizes.
const ROWS: usize = {
    let (mut rows, mut k) = (0, 0);
    while k < LEVELS {
        rows += SHEETS * (SHEET_HEIGHT >> k);
        k += 1;
    }
    rows
};

/// The number of row `y` (counted from the first sheet's top) of the
/// sheets of size `level`, among all the rows of all sizes.
fn sheet_row(level: usize, y: usize) -> usize {
    (0..level).map(|k| SHEETS * (SHEET_HEIGHT >> k)).sum::<usize>() + y
}

/// A part of the sheets ([`Device::sheets`]) as it is now: the size
/// (`level`), where it starts across and down (`y` counted from the
/// first sheet's top, the sheets one under another, as the GPU's
/// texture has them), its width and height, and its points, a row at a
/// time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetPart {
    pub level: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub points: Vec<u16>,
}

/// The sheets as a window is sent them: all of them, or the parts that
/// changed.
#[derive(Clone, Debug)]
pub enum SheetsSent {
    Whole(Vec<u16>),
    Parts(Vec<SheetPart>),
}

impl SheetsSent {
    /// These, and `newer` after them: as one.
    pub fn then(self, newer: SheetsSent) -> SheetsSent {
        match (self, newer) {
            (_, SheetsSent::Whole(w)) => SheetsSent::Whole(w),
            (SheetsSent::Whole(mut w), SheetsSent::Parts(parts)) => {
                parts.iter().for_each(|p| p.put_in(&mut w));
                SheetsSent::Whole(w)
            }
            (SheetsSent::Parts(mut a), SheetsSent::Parts(b)) => {
                a.extend(b);
                SheetsSent::Parts(a)
            }
        }
    }
}

impl SheetPart {
    /// Put the part in `sheets`, all of the sheets ([`Device::sheets`]);
    /// nothing if they are not all there.
    pub fn put_in(&self, sheets: &mut [u16]) {
        if sheets.len() != level_from(LEVELS) {
            return;
        }
        let width = SHEET_WIDTH >> self.level;
        for (row, points) in self.points.chunks_exact(self.width.max(1)).enumerate() {
            let at = level_from(self.level) + (self.y + row) * width + self.x;
            sheets[at..at + points.len()].copy_from_slice(points);
        }
    }
}

/// The most parts kept between two takes, and the most points they may
/// have in all: past either, all the sheets are taken to have changed
/// (a picture placed again and again with nobody taking the parts, as
/// in a run with no window).
const MOST_PARTS: usize = 4096;
const MOST_PART_POINTS: usize = level_from(LEVELS) / 4;

/// A copy of the memories a picture is drawn from (`DRAWN`), as they
/// were at the latch `epoch` (`Device::written`).
#[derive(Clone, Default)]
struct Latched {
    memories: [Vec<u8>; 3],
    epoch: u32,
}

/// The pages `Device::written` keeps a count for.
const PAGE: usize = 4096;

/// Which of the `MEMORIES` hold what a picture is drawn from: the
/// scene's two and the models'.
const DRAWN: [usize; 3] = [0, 1, 3];

impl Device {
    pub fn config_read(&self, reg: u32) -> u32 {
        if reg == 0 {
            return ID;
        }
        self.config.get(reg as usize / 4).copied().unwrap_or(0)
    }

    /// Write the low `len` bytes of a configuration register.
    pub fn config_write(&mut self, reg: u32, len: usize, value: u32) {
        if let Some(c) = self.config.get_mut(reg as usize / 4) {
            let mask = if len >= 4 { !0 } else { (1 << (8 * len)) - 1 };
            *c = *c & !mask | value & mask;
        }
    }

    /// Where the device is: where the games have put it, and until
    /// they do, where they all put it (`lostwsga` never writes the
    /// register and sends its scene there all the same).
    pub fn base(&self) -> Option<u32> {
        Some(self.config[PCI_BASE as usize / 4] & 0xf000_0000).filter(|&b| b != 0).or(Some(BASE))
    }

    /// The status word at `addr`, if `addr` is one that is known.
    pub fn status_at(&self, addr: u32) -> Option<u32> {
        (addr.checked_sub(self.base()?)? == STATUS).then_some(self.status)
    }

    /// The memory `addr` is in, and how far in.
    fn memory_at(&self, addr: u32) -> Option<(usize, usize)> {
        let offset = addr.checked_sub(self.base()?)?;
        let m = MEMORIES.iter().position(|&start| offset >= start && ((offset - start) as usize) < KEEP)?;
        Some((m, (offset - MEMORIES[m]) as usize))
    }

    /// Note that bytes `at..end` of memory `m` were written (for the
    /// copies latched, `Device::latch_now`).
    fn mark(&mut self, m: usize, at: usize, end: usize) {
        let dirty = &mut self.dirty[m];
        if dirty.len() <= (end - 1) / PAGE {
            dirty.resize((end - 1) / PAGE + 1, 0);
        }
        dirty[at / PAGE..=(end - 1) / PAGE].fill(1);
        let Some(k) = DRAWN.iter().position(|&d| d == m) else { return };
        let pages = &mut self.written[k];
        let last = (end - 1) / PAGE;
        if pages.len() <= last {
            pages.resize(last + 1, 0);
        }
        pages[at / PAGE..=last].fill(self.epoch);
    }

    /// Keep the scene and the models as they are now, for a picture
    /// (`latched`): into a copy given back or one latched before and not
    /// taken, the pages written since it was made, or a new one.
    fn latch_now(&mut self) {
        if self.owner == 0 {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.owner = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let mut copy = match self.latched.take() {
            Some(l) => *l,
            None => self.spare.pop().unwrap_or_default(),
        };
        for (k, m) in DRAWN.into_iter().enumerate() {
            let (from, to, pages) = (&self.memories[m], &mut copy.memories[k], &self.written[k]);
            to.truncate(from.len());
            let kept = to.len();
            to.extend_from_slice(&from[kept..]);
            for (p, &when) in pages.iter().enumerate() {
                let start = p * PAGE;
                if when >= copy.epoch && start < kept {
                    let end = (start + PAGE).min(kept);
                    to[start..end].copy_from_slice(&from[start..end]);
                }
            }
        }
        // What is written from here on is newer than the copy.
        self.epoch += 1;
        copy.epoch = self.epoch;
        self.latched = Some(Box::new(copy));
    }

    /// A device `take_triggered` made, done with: its memories are kept
    /// to latch into again.
    pub fn give_back(&mut self, d: Device) {
        let mut memories = d.memories;
        let copy = Latched { memories: DRAWN.map(|m| std::mem::take(&mut memories[m])), epoch: d.from_epoch };
        if d.from_epoch != 0 && d.owner == self.owner && self.spare.len() < 2 {
            self.spare.push(copy);
        }
    }

    /// Write `len` bytes at `addr`, the most significant byte of `value`
    /// first (as the CPU has them); false if nothing known is there.
    /// `rom` is the model ROM's words, which the device reads itself.
    pub fn write(&mut self, addr: u32, len: usize, value: u32, rom: Option<&[u32]>) -> bool {
        if let Some((m, at)) = self.memory_at(addr).filter(|&(_, at)| at + len <= KEEP) {
            self.mark(m, at, at + len);
            let memory = &mut self.memories[m];
            if memory.len() < at + len {
                memory.resize(at + len, 0);
            }
            for (k, b) in memory[at..at + len].iter_mut().enumerate() {
                *b = (value >> (8 * (len - 1 - k))) as u8;
            }
            if m == PICTURES && at + len >= 12 && at + len == self.sent_bytes() {
                let sent: Vec<u32> = self.memories[PICTURES][..at + len]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|w| u32::from_le_bytes(*w))
                    .collect();
                self.place(&sent);
            }
            return true;
        }
        match self.base().and_then(|b| addr.checked_sub(b)).filter(|_| len == 4) {
            Some(TRIGGER) => {
                self.triggers += 1;
                self.last_trigger = value.swap_bytes();
                if self.latch {
                    self.latch_now();
                }
            }
            Some(WORD) => {
                self.word = value.swap_bytes();
                let at = self.word.checked_sub(crate::scene::MODEL_ROM).map(|at| at as usize);
                let stored = rom.zip(at).and_then(|(rom, at)| {
                    let words = (*rom.get(at)? as usize + 4) / 8;
                    rom.get(at..at + words)
                });
                match stored {
                    Some(sent) => self.place(sent),
                    None => self.not_pictures += 1,
                }
            }
            // `lostwsga` writes three words here, as the later board's
            // games send three by their copy device: where the points
            // are in the model ROM, the word that says where they go,
            // and the length. The first alone is taken as above (which
            // finds nothing, or what the third then puts right).
            Some(WORD_PLACE) => self.named = value.swap_bytes(),
            Some(WORD_LENGTH) => self.name_picture(self.word, self.named, value.swap_bytes(), rom),
            _ => return false,
        }
        true
    }

    /// Write `bytes` at `addr` as [`Device::write`] would a word at a
    /// time, where that only keeps them (a memory other than the
    /// pictures', which looks at what it has after each word): false,
    /// with nothing written, anywhere else. `reversed`: each word's
    /// bytes the other way round (the later board's copies, whose words
    /// the memories keep low byte first).
    pub fn keep(&mut self, addr: u32, bytes: &[u8], reversed: bool) -> bool {
        let fits = |&(m, at): &(usize, usize)| m != PICTURES && at + bytes.len() <= KEEP;
        let Some((m, at)) = self.memory_at(addr).filter(fits) else { return false };
        if !bytes.is_empty() {
            self.mark(m, at, at + bytes.len());
        }
        let memory = &mut self.memories[m];
        if memory.len() < at + bytes.len() {
            memory.resize(at + bytes.len(), 0);
        }
        let kept = &mut memory[at..at + bytes.len()];
        kept.copy_from_slice(bytes);
        if reversed {
            kept.as_chunks_mut::<4>().0.iter_mut().for_each(|word| word.reverse());
        }
        true
    }

    /// Name a picture in the model ROM the later board's way, in three
    /// words: where its points are there, the word that says where it
    /// goes and what it is, and its length word. (The ROM has the last
    /// two in front of the points as well.)
    pub fn name_picture(&mut self, at: u32, word: u32, length: u32, rom: Option<&[u32]>) {
        self.word = at;
        let points = ((length as usize + 4) / 8).saturating_sub(2);
        let stored = rom.and_then(|r| {
            let from = at.checked_sub(crate::scene::rom_from(rom).1)? as usize;
            r.get(from..from + points)
        });
        match stored {
            Some(points) => self.place(&[&[length, word], points].concat()),
            None => self.not_pictures += 1,
        }
    }

    /// How many bytes the copy to the picture memory that is under way
    /// has in all, by its first word: the count of 16-bit points less
    /// one, times four, the two words in front counted as points.
    fn sent_bytes(&self) -> usize {
        let first = self.memories[PICTURES].first_chunk::<4>().map_or(0, |w| u32::from_le_bytes(*w));
        (first as usize + 4) / 2
    }

    /// Put a picture on its sheet: `sent` is the length word, the word
    /// that says where and what, and the points, two to a word, the
    /// first in the high half: the full size, then each smaller one
    /// that is all there.
    fn place(&mut self, sent: &[u32]) {
        let word = sent.get(1).copied().unwrap_or(PICTURE_TABLE);
        let (sheet, across, down, width, height) = picture_place(word);
        let points = &sent[sent.len().min(2)..];
        let levels = match word & PICTURE_SIZES {
            PICTURE_FULL_ONLY => 0..1,
            PICTURE_SMALLER_ONLY => 1..LEVELS,
            _ => 0..LEVELS,
        };
        let least = (width >> levels.start) * (height >> levels.start);
        // How many points a word holds, and which bits of a sheet's
        // point they are.
        let (per, shift, mask) = match word & PICTURE_POINTS {
            PICTURE_POINTS => (2, 0, 0xffffu16),
            PICTURE_BYTES_A => (4, BYTE_A, 0xff),
            PICTURE_BYTES_B => (4, 8 - BYTE_A, 0xff),
            _ => (0, 0, 0),
        };
        if word & PICTURE_TABLE != 0 || per == 0 || points.len() * per < least {
            self.not_pictures += 1;
            return;
        }
        let bits = 32 / per;
        self.pictures += 1;
        self.sheets.resize(level_from(LEVELS), 0);
        let mut first = 0;
        for level in levels {
            let (width, height) = (width >> level, height >> level);
            if width.min(height) < 2 || points.len() * per < first + width * height {
                break;
            }
            let (sheet_width, sheet_height) = (SHEET_WIDTH >> level, SHEET_HEIGHT >> level);
            let (x0, y0) = (across >> level, down >> level);
            let (w, h) = (width.min(sheet_width.saturating_sub(x0)), height.min(sheet_height.saturating_sub(y0)));
            if w > 0 && h > 0 {
                self.rows.resize(ROWS, 0);
                let first = sheet_row(level, sheet * sheet_height + y0);
                self.rows[first..first + h].fill(1);
            }
            if let Some(placed) = self.placed.as_mut().filter(|_| w > 0 && h > 0) {
                placed.push([level, x0, sheet * sheet_height + y0, w, h]);
                if placed.len() > MOST_PARTS {
                    self.placed = None;
                }
            }
            for n in 0..width * height {
                let (x, y) = point_place(n, width, height);
                let (x, y) = ((across >> level) + x, (down >> level) + y);
                if x < sheet_width && y < sheet_height {
                    let k = first + n;
                    let point = (points[k / per] >> (bits * (per - 1 - k % per))) as u16 & mask;
                    let kept = &mut self.sheets[level_from(level) + (sheet * sheet_height + y) * sheet_width + x];
                    *kept = *kept & !(mask << shift) | point << shift;
                }
            }
            first += width * height;
        }
    }

    /// The device with its scene and models as they were when the
    /// trigger was last written, if `latch` was set then: what a picture
    /// is taken to be of. (That the board draws what is there at the
    /// trigger is the model's reading of the games sending it once they
    /// have sent a frame's data; the sheets are as they are now.)
    pub fn as_triggered(&self) -> Option<Device> {
        let latched = self.latched.as_ref()?;
        let mut d = self.clone();
        (d.latched, d.spare, d.written) = (None, Vec::new(), Default::default());
        for (m, memory) in DRAWN.into_iter().zip(latched.memories.iter()) {
            d.memories[m].clone_from(memory);
        }
        Some(d)
    }

    /// What a picture is drawn from, for a thread of its own: the scene
    /// and models of [`Device::as_triggered`], given up by this device
    /// and not copied, the sheets only `with_sheets` (they are 11 MB,
    /// and the same from one picture to the next for most), and nothing
    /// of the memories the pictures and the rest are sent to. `None`
    /// when nothing was latched since the last time.
    pub fn take_triggered(&mut self, with_sheets: bool) -> Option<Device> {
        let latched = *self.latched.take()?;
        let mut memories: [Vec<u8>; 5] = Default::default();
        for (m, memory) in DRAWN.into_iter().zip(latched.memories) {
            memories[m] = memory;
        }
        Some(Device {
            config: self.config,
            memories,
            sheets: if with_sheets { self.sheets.clone() } else { Vec::new() },
            latched: None,
            spare: Vec::new(),
            written: Default::default(),
            from_epoch: latched.epoch,
            placed: None,
            dirty: Default::default(),
            rows: Vec::new(),
            ..*self
        })
    }

    /// Whether anything of the sheets changed since they were last taken
    /// (`take_sheet_parts`), or what did is not known.
    pub fn sheets_changed(&self) -> bool {
        self.placed.as_ref().is_none_or(|p| !p.is_empty())
    }

    /// What of the sheets changed since this was last asked (all of
    /// them the first time, and after a load): the parts pictures were
    /// placed on, as they are now, or all the sheets when that is more
    /// than a quarter of them or not known.
    pub fn take_sheet_parts(&mut self) -> SheetsSent {
        let placed = self.placed.replace(Vec::new());
        let parts = placed.filter(|p| p.iter().map(|p| p[3] * p[4]).sum::<usize>() <= MOST_PART_POINTS);
        match parts {
            Some(parts) if self.sheets.len() == level_from(LEVELS) => SheetsSent::Parts(
                parts
                    .into_iter()
                    .map(|[level, x, y, width, height]| {
                        let across = SHEET_WIDTH >> level;
                        let mut points = Vec::with_capacity(width * height);
                        for row in y..y + height {
                            let at = level_from(level) + row * across + x;
                            points.extend_from_slice(&self.sheets[at..at + width]);
                        }
                        SheetPart { level, x, y, width, height, points }
                    })
                    .collect(),
            ),
            _ => SheetsSent::Whole(self.sheets.clone()),
        }
    }

    /// The sheets' points, a sheet after another, a row at a time
    /// (`SHEETS` of `SHEET_WIDTH` by `SHEET_HEIGHT`), and then each
    /// smaller size of them the same way (`level_from`: `LEVELS` sizes
    /// in all); empty until a picture is placed.
    pub fn sheets(&self) -> &[u16] {
        &self.sheets
    }

    /// The point of a sheet at `x`, `y` (0 where nothing was placed).
    pub fn point(&self, sheet: usize, x: usize, y: usize) -> u16 {
        self.point_of(sheet, 0, x, y)
    }

    /// The point at `x`, `y` of a sheet's size `level` (0 the full
    /// size, each one after half the one before).
    pub fn point_of(&self, sheet: usize, level: usize, x: usize, y: usize) -> u16 {
        let (width, height) = (SHEET_WIDTH >> level, SHEET_HEIGHT >> level);
        if level >= LEVELS || x >= width || y >= height {
            return 0;
        }
        self.sheets.get(level_from(level) + (sheet * height + y) * width + x).copied().unwrap_or(0)
    }

    /// Put a point on a sheet's size `level`, as a picture sent would.
    #[cfg(test)]
    pub(crate) fn put(&mut self, sheet: usize, level: usize, x: usize, y: usize, point: u16) {
        let (width, height) = (SHEET_WIDTH >> level, SHEET_HEIGHT >> level);
        self.sheets.resize(level_from(LEVELS), 0);
        self.sheets[level_from(level) + (sheet * height + y) * width + x] = point;
    }

    /// Read back what was written to a memory, where something was.
    pub fn read(&self, addr: u32, len: usize) -> Option<u32> {
        let (m, at) = self.memory_at(addr)?;
        let bytes = self.memories[m].get(at..at + len)?;
        Some(bytes.iter().fold(0, |v, &b| v << 8 | u32::from(b)))
    }
}

impl Device {
    /// Make this device's state `src`'s, as saving `src`'s and loading it
    /// here would, copying of the memories and the sheets only the pages
    /// and rows either has written since the last copy (all of them unless
    /// `partial`), for run-ahead's copy of the machine (`Bus::copy_from`).
    /// What was latched for a picture and what of the sheets is still to
    /// be taken stay this device's own and are brought up to date: the
    /// pages copied count as written for the latch (`mark`), and the rows
    /// copied as placed (`take_sheet_parts`), so a window fed from this
    /// device is sent what the copy changed. The bytes copied.
    ///
    /// [`Bus::copy_from`]: crate::bus::Bus::copy_from
    pub fn copy_from(&mut self, src: &mut Device, partial: bool) -> usize {
        self.config = src.config;
        self.status = src.status;
        (self.word, self.named) = (src.word, src.named);
        (self.triggers, self.last_trigger) = (src.triggers, src.last_trigger);
        (self.pictures, self.not_pictures) = (src.pictures, src.not_pictures);
        let mut copied = 0;
        for m in 0..MEMORIES.len() {
            let len = src.memories[m].len();
            let had = self.memories[m].len();
            self.memories[m].resize(len, 0);
            let mut p = 0;
            while p * PAGE < len {
                let dirty = |d: &[u8]| d.get(p).is_some_and(|&f| f != 0);
                // A page this one has only now is all copied.
                if !partial || (p + 1) * PAGE > had || dirty(&self.dirty[m]) || dirty(&src.dirty[m]) {
                    let range = p * PAGE..((p + 1) * PAGE).min(len);
                    self.memories[m][range.clone()].copy_from_slice(&src.memories[m][range.clone()]);
                    copied += range.len();
                    self.mark(m, range.start, range.end);
                }
                p += 1;
            }
            self.dirty[m].clear();
            src.dirty[m].clear();
        }
        if src.sheets.len() != self.sheets.len() || !partial {
            self.sheets.clone_from(&src.sheets);
            copied += 2 * self.sheets.len();
            // All of them to go to a window.
            self.placed = None;
        } else if !self.sheets.is_empty() {
            let rows = |d: &[u8], r: usize| d.get(r).is_some_and(|&f| f != 0);
            let mut parts = Vec::new();
            for level in 0..LEVELS {
                let width = SHEET_WIDTH >> level;
                let height = SHEETS * (SHEET_HEIGHT >> level);
                let mut y = 0;
                while y < height {
                    let changed =
                        |y: usize| rows(&self.rows, sheet_row(level, y)) || rows(&src.rows, sheet_row(level, y));
                    if !changed(y) {
                        y += 1;
                        continue;
                    }
                    let mut end = y + 1;
                    while end < height && changed(end) {
                        end += 1;
                    }
                    let range = level_from(level) + y * width..level_from(level) + end * width;
                    self.sheets[range.clone()].copy_from_slice(&src.sheets[range.clone()]);
                    copied += 2 * range.len();
                    parts.push([level, 0, y, width, end - y]);
                    y = end;
                }
            }
            if let Some(placed) = &mut self.placed {
                placed.extend(parts);
                if placed.len() > MOST_PARTS {
                    self.placed = None;
                }
            }
        }
        self.rows.clear();
        src.rows.clear();
        copied
    }
}

// Save states: the registers, the memories, the sheets and the counts.
// What was latched for a picture is not kept: loaded, there is none until
// the next trigger.
impl state::State for Device {
    fn save(&self, w: &mut state::Writer) {
        let Device {
            config,
            status,
            memories,
            word,
            named,
            triggers,
            last_trigger,
            sheets,
            pictures,
            not_pictures,
            ..
        } = self;
        config.save(w);
        status.save(w);
        memories.iter().for_each(|m| m.save(w));
        (*word, *named).save(w);
        (*triggers, *last_trigger).save(w);
        sheets.save(w);
        (*pictures, *not_pictures).save(w);
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.config.load(r)?;
        self.status.load(r)?;
        self.memories.iter_mut().try_for_each(|m| m.load(r))?;
        self.word.load(r)?;
        self.named.load(r)?;
        self.triggers.load(r)?;
        self.last_trigger.load(r)?;
        self.sheets.load(r)?;
        self.pictures.load(r)?;
        self.not_pictures.load(r)?;
        self.latched = None;
        // What changed of the sheets is not known.
        self.placed = None;
        // Every copy given back is older than what was loaded.
        self.epoch += 1;
        for (k, m) in DRAWN.into_iter().enumerate() {
            self.written[k] = vec![self.epoch; self.memories[m].len().div_ceil(PAGE)];
        }
        // And a copy from or into it is to take all of it.
        for (m, dirty) in self.memories.iter().zip(&mut self.dirty) {
            *dirty = vec![1; m.len().div_ceil(PAGE)];
        }
        self.rows = vec![1; ROWS];
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheets a window keeps from the parts it is sent are the
    /// device's own: pictures of every format and size placed at random,
    /// some over others and over the sheets' edges, taken now and then,
    /// some takes merged as a window merges those it had no time for.
    #[test]
    fn the_sheets_kept_from_their_parts_are_the_devices() {
        let mut d = Device::default();
        let mut seed = 0x9e37_79b9u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let (mut kept, mut waiting): (Vec<u16>, Option<SheetsSent>) = (Vec::new(), None);
        let mut parts = 0;
        for round in 0..300 {
            for _ in 0..next() % 4 {
                let formats = [PICTURE_POINTS, PICTURE_BYTES_A, PICTURE_BYTES_B];
                let sizes = [0, PICTURE_FULL_ONLY, PICTURE_SMALLER_ONLY];
                let word = (next() & 0x3f)
                    | (next() & 0x1f) << 7
                    | (next() % 3) << 14
                    | (next() % 3) << 17
                    | (next() & 1) << 20
                    | formats[next() as usize % 3]
                    | sizes[next() as usize % 3];
                let (_, _, _, width, height) = picture_place(word);
                let points: Vec<u32> = (0..width * height).map(|_| next()).collect();
                d.place(&[&[0, word], &points[..]].concat());
            }
            let sent = d.take_sheet_parts();
            parts += usize::from(matches!(sent, SheetsSent::Parts(_)));
            waiting = Some(match waiting.take() {
                Some(older) => older.then(sent),
                None => sent,
            });
            if round % 3 != 1 {
                match waiting.take() {
                    Some(SheetsSent::Whole(w)) => kept = w,
                    Some(SheetsSent::Parts(p)) => p.iter().for_each(|p| p.put_in(&mut kept)),
                    None => {}
                }
                assert!(kept == d.sheets, "round {round}: the sheets kept differ from the device's");
            }
        }
        assert!(parts > 250, "only {parts} takes were parts");
    }

    /// A latch brought up to date page by page, into copies given back
    /// late, after a load and into one latched and not taken, holds what
    /// a whole copy of the memories at that trigger would.
    #[test]
    fn a_latch_into_a_copy_given_back_is_a_whole_copy() {
        let mut d = Device { latch: true, ..Device::default() };
        let mut seed = 0x1234_5678u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let mut held: Vec<Device> = Vec::new();
        for round in 0..400 {
            for _ in 0..next() % 40 {
                let m = [0, 1, 3, 2, 4][next() as usize % 5];
                // Mostly near the start, now and then far in.
                let at = if next() % 8 == 0 { next() as usize % (3 << 20) } else { next() as usize % 0x9000 } & !3;
                let addr = BASE + MEMORIES[m] + at as u32;
                if next() % 3 == 0 {
                    let bytes: Vec<u8> = (0..(next() % 9000) as usize & !3).map(|_| next() as u8).collect();
                    d.keep(addr, &bytes, next() % 2 == 0);
                } else if m != PICTURES {
                    d.write(addr, 4, next(), None);
                }
            }
            if round == 200 {
                // A load: what was written before is all new.
                let mut w = state::Writer::default();
                state::State::save(&d, &mut w);
                let mut other = Device { latch: true, ..Device::default() };
                state::State::load(&mut other, &mut state::Reader::new(&w.buf)).unwrap();
                other.memories[0].iter_mut().take(64).for_each(|b| *b ^= 0x5a);
                let mut w = state::Writer::default();
                state::State::save(&other, &mut w);
                state::State::load(&mut d, &mut state::Reader::new(&w.buf)).unwrap();
            }
            let whole = DRAWN.map(|m| d.memories[m].clone());
            d.write(BASE + TRIGGER, 4, 0xadde_adde, None);
            if next() % 4 == 0 {
                // Latched again before it was taken.
                continue;
            }
            let taken = d.take_triggered(false).unwrap();
            assert_eq!(DRAWN.map(|m| taken.memories[m].clone()), whole, "round {round}");
            held.push(taken);
            // Given back late, and out of order.
            while held.len() > (next() % 3) as usize {
                let k = next() as usize % held.len();
                d.give_back(held.swap_remove(k));
            }
        }
    }
}
