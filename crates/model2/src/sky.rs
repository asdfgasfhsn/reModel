//! A game's sky panorama, read from its ROM, for wide views.
//!
//! Some games scroll a background panorama through one tile map of 64
//! columns and stream the next columns into it only just ahead of the
//! scroll (daytona's cloud sky: `docs/games/daytona.md`, "Wide views: the
//! sky seam"). A wide view shows more than the map holds, so what lies
//! beyond the 4:3 frame is stale. The panorama itself sits in the game's
//! ROMs; this module finds which part of it the map holds now by comparing
//! columns, and gives [`crate::video`] the column that belongs at any
//! position, so the sides of a wide view continue the picture.
//!
//! The games store it in four layouts (`romset::SkyLayout`); all of them
//! come out as columns of tile entries, a multiple of 64 columns round.
//!
//! Render-only: the ROM is read, never written, and nothing here touches
//! the machine or its state hash. A frame whose map does not match the
//! panorama (another scene in that map) gets no help and is drawn as before.

use romset::{SkyLayout, SkySpec};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// A tile map is 64 x 64 entries.
const MAP_COLS: usize = 64;
const MAP_ROWS: usize = 64;
/// Columns in a sector.
const SECTOR_COLS: usize = 32;
/// The most 64-column blocks a panorama has.
const MAX_BLOCKS: usize = 8;
/// How many columns beyond the 4:3 view a wide view may draw (a 48:9 view's sides).
const SIDE_COLS: i64 = 80;
/// What a block's tile base is added modulo, where it has one.
const TILE_MASK: u16 = 0x3fff;

/// Reads the ROMs as the CPU sees them: `n` (2 or 4) bytes at an address,
/// little-endian (`Model2Bus::peek`).
pub type Reader<'a> = &'a dyn Fn(u32, usize) -> Option<u32>;

/// One panorama: `cols` columns of `rows` entries, column by column.
struct Pano {
    cols: usize,
    rows: usize,
    data: Vec<u16>,
    /// The game adds a tile base to each 64-column block's entries as it
    /// copies them (not in the ROM: found in the map, `learn`).
    based: bool,
}

impl Pano {
    fn entry(&self, col: usize, row: usize) -> u16 {
        self.data[col * self.rows + row]
    }

    /// The entry as the map holds it, given the block's base.
    fn shown(&self, col: usize, row: usize, delta: u16) -> u16 {
        let e = self.entry(col, row);
        if self.based {
            e.wrapping_add(delta) & TILE_MASK
        } else {
            e
        }
    }

    /// The tile base of each 64-column block that makes it the map's
    /// (`entry(col, row)` reads the map from `first_row`), and which blocks
    /// have one (a bit each). A panorama without bases has them all, 0.
    fn learn(&self, first_row: usize, entry: &dyn Fn(usize, usize) -> u16) -> ([u16; MAX_BLOCKS], u8) {
        let blocks = self.cols / MAP_COLS;
        let mut deltas = [0u16; MAX_BLOCKS];
        if !self.based {
            return (deltas, ((1u16 << blocks) - 1) as u8);
        }
        let mut known = 0u8;
        for (k, delta) in deltas.iter_mut().enumerate().take(blocks) {
            let fits = |c: usize, d: u16| {
                (0..self.rows).all(|r| self.shown(k * MAP_COLS + c, r, d) == entry(c, first_row + r))
            };
            // Candidates: what turns a cell of the block into the map's.
            let mut cands: Vec<u16> = Vec::new();
            for c in 0..MAP_COLS {
                for r in [0, self.rows / 2, self.rows - 1] {
                    let d = entry(c, first_row + r).wrapping_sub(self.entry(k * MAP_COLS + c, r)) & TILE_MASK;
                    if !cands.contains(&d) {
                        cands.push(d);
                    }
                }
            }
            let best = cands
                .iter()
                .map(|&d| (d, (0..MAP_COLS).filter(|&c| fits(c, d)).count()))
                .max_by_key(|&(_, n)| n)
                .filter(|&(_, n)| n >= MAP_COLS / 4);
            if let Some((d, _)) = best {
                *delta = d;
                known |= 1 << k;
            }
        }
        (deltas, known)
    }
}

/// The panoramas a game can have in a map (one for each course or mode),
/// built from its ROM.
pub struct SkySource {
    map: usize,
    first_row: usize,
    panos: Vec<Pano>,
    /// Where the last frame with a clear shift put the panorama (panorama,
    /// the pixel at screen x 0, the scroll), to settle a later frame whose
    /// view fits two laps of a panorama that repeats itself but for a
    /// sector or two (`fvipers`): the lap nearest to where the sky was.
    anchor: Mutex<Option<(usize, i64, usize)>>,
}

impl std::fmt::Debug for SkySource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SkySource(map {}, {} panoramas)", self.map, self.panos.len())
    }
}

fn rd32(rd: Reader, addr: u32) -> Option<u32> {
    rd(addr, 4)
}

fn rd16(rd: Reader, addr: u32) -> Option<u16> {
    rd(addr, 2).map(|v| v as u16)
}

/// One sector's 32 columns of `rows` rows, column by column: `rows` is the
/// table's where the sector has no header (`Some`), else the sector's own.
fn read_sector(rd: Reader, sector: u32, rows: Option<usize>) -> Option<(usize, Vec<u16>)> {
    let (r, stride, at) = match rows {
        Some(r) => (r, SECTOR_COLS, sector),
        None => (rd32(rd, sector + 4)? as usize, rd32(rd, sector + 8)? as usize, sector + 12),
    };
    // A pointer that is not a panorama's: plausible sizes only.
    if r == 0 || r > MAP_ROWS || stride != SECTOR_COLS {
        return None;
    }
    let mut data = Vec::with_capacity(r * SECTOR_COLS);
    for c in 0..SECTOR_COLS {
        for row in 0..r {
            data.push(rd16(rd, at + 2 * (row * stride + c) as u32)?);
        }
    }
    Some((r, data))
}

/// A panorama from its sector pointers: all the same height, fitting the
/// map from `first_row`, a whole number of 64-column blocks.
fn gather(spec: &SkySpec, rd: Reader, sectors: &[u32], rows: Option<usize>) -> Option<Pano> {
    let mut data: Vec<u16> = Vec::new();
    let mut height = 0;
    for (s, &sector) in sectors.iter().enumerate() {
        let (r, d) = read_sector(rd, sector, rows)?;
        if spec.first_row + r > MAP_ROWS || (s > 0 && r != height) {
            return None;
        }
        height = r;
        data.extend(d);
    }
    let cols = sectors.len() * SECTOR_COLS;
    (cols > 0 && cols.is_multiple_of(MAP_COLS) && cols <= MAX_BLOCKS * MAP_COLS).then_some(Pano {
        cols,
        rows: height,
        data,
        based: false,
    })
}

/// A panorama of blocks: each a header word (columns, rows << 16) and its
/// rows of 64 entries from +4, made into columns.
fn gather_blocks(spec: &SkySpec, rd: Reader, blocks: &[u32]) -> Option<Pano> {
    let mut data: Vec<u16> = Vec::new();
    let mut height = 0;
    for (b, &block) in blocks.iter().enumerate() {
        let head = rd32(rd, block)?;
        let (cols, r) = ((head & 0xffff) as usize, (head >> 16) as usize);
        if cols != MAP_COLS || r == 0 || spec.first_row + r > MAP_ROWS || (b > 0 && r != height) {
            return None;
        }
        height = r;
        for c in 0..MAP_COLS {
            for row in 0..r {
                data.push(rd16(rd, block + 4 + 2 * (row * MAP_COLS + c) as u32)?);
            }
        }
    }
    (!blocks.is_empty() && blocks.len() <= MAX_BLOCKS).then_some(Pano {
        cols: blocks.len() * MAP_COLS,
        rows: height,
        data,
        based: true,
    })
}

/// Every panorama `spec` names, for the slots or stages it lists (those
/// that do not hold one are left out).
fn read_panos(spec: &SkySpec, rd: Reader) -> Vec<Pano> {
    let sectors_of = |structure: u32| -> Option<Vec<u32>> {
        (0..spec.sectors).map(|s| rd32(rd, structure + 8 + 4 * s as u32)).collect()
    };
    let mut out: Vec<Option<Pano>> = Vec::new();
    match &spec.layout {
        SkyLayout::Sectors => {
            for &slot in spec.slots {
                out.push(rd32(rd, slot).and_then(sectors_of).and_then(|p| gather(spec, rd, &p, None)));
            }
        }
        SkyLayout::Table => {
            for &slot in spec.slots {
                out.push((|| {
                    let table = rd32(rd, slot)?;
                    let rows = rd16(rd, table)? as usize;
                    let ptrs: Option<Vec<u32>> =
                        (0..spec.sectors).map(|s| rd32(rd, table + 4 + 4 * s as u32)).collect();
                    gather(spec, rd, &ptrs?, Some(rows))
                })());
            }
        }
        SkyLayout::Stages { records, count, ids } => {
            for stage in 0..*count {
                out.push((|| {
                    let list = rd32(rd, records + 32 * stage as u32 + 0x14)?;
                    let ptrs: Option<Vec<u32>> =
                        (0..spec.sectors).map(|s| rd32(rd, ids + 4 * rd32(rd, list + 4 + 4 * s as u32)?)).collect();
                    gather(spec, rd, &ptrs?, None)
                })());
            }
        }
        SkyLayout::Blocks { stages, count, records } => {
            for stage in 0..*count {
                out.push((|| {
                    let ptrs: Option<Vec<u32>> = (0..spec.sectors)
                        .map(|b| {
                            let id = rd16(rd, stages + 8 * stage as u32 + 2 * b as u32)? as u32;
                            rd32(rd, records + 12 * id + 8)
                        })
                        .collect();
                    gather_blocks(spec, rd, &ptrs?)
                })());
            }
        }
    }
    out.into_iter().flatten().collect()
}

impl SkySource {
    /// The panoramas `spec` names in the ROMs `rd` reads; None if none of
    /// them holds one.
    pub fn from_rom(spec: &SkySpec, rd: Reader) -> Option<SkySource> {
        let mut panos: Vec<Pano> = Vec::new();
        for p in read_panos(spec, rd) {
            if !panos.iter().any(|q| q.cols == p.cols && q.rows == p.rows && q.data == p.data) {
                panos.push(p);
            }
        }
        (!panos.is_empty()).then_some(SkySource {
            map: spec.map,
            first_row: spec.first_row,
            panos,
            anchor: Mutex::new(None),
        })
    }

    /// The source for game `id`, built once and kept for the run (a
    /// panorama is about 25 KB).
    pub fn for_game(id: &'static str, spec: &SkySpec, rd: Reader) -> Option<&'static SkySource> {
        static CACHE: OnceLock<Mutex<HashMap<&'static str, Option<&'static SkySource>>>> = OnceLock::new();
        let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
        *cache.entry(id).or_insert_with(|| SkySource::from_rom(spec, rd).map(|s| &*Box::leak(Box::new(s))))
    }

    /// How many panoramas the ROM gave (one per distinct course or mode).
    pub fn panoramas(&self) -> usize {
        self.panos.len()
    }

    /// What `locate` finds in this frame, for a scroll of `h` pixels
    /// (`remodel run --sky-log`): None if no panorama is in the map.
    pub fn probe(&self, tiles: &[u8], h: usize) -> Option<Probe> {
        let l = self.locate(tiles)?;
        let shift = l.shift(h);
        Some(Probe {
            panorama: l.index,
            matched: l.matched,
            shift,
            position: shift.map(|s| (512 * s as i64 - h as i64).rem_euclid(l.pano.cols as i64 * 8)),
        })
    }

    /// How many of the 4:3 view's columns (of 62) hold the panorama column
    /// that a position `a` (panorama pixel at screen x 0) puts there, for a
    /// scroll of `h`: the game's own stream against the ROM's.
    pub fn agree(&self, tiles: &[u8], panorama: usize, h: usize, a: i64) -> (usize, usize) {
        let (Some(p), true) = (self.panos.get(panorama), tiles.len() >= self.map * 0x2000 + 0x2000) else {
            return (0, 0);
        };
        let base = self.map * 0x2000;
        let map_entry = |col: usize, row: usize| {
            let o = base + (row * MAP_COLS + col) * 2;
            u16::from_le_bytes([tiles[o], tiles[o + 1]])
        };
        let (deltas, known) = p.learn(self.first_row, &map_entry);
        let (mut ok, mut n) = (0, 0);
        for x in (0..496).step_by(8) {
            let q = (x as i64 - h as i64).div_euclid(8).rem_euclid(MAP_COLS as i64) as usize;
            let pc = (a + x as i64).div_euclid(8).rem_euclid(p.cols as i64) as usize;
            n += 1;
            let block = pc / MAP_COLS;
            ok += (known & (1 << block) != 0
                && (0..p.rows).all(|r| p.shown(pc, r, deltas[block]) == map_entry(q, self.first_row + r)))
                as usize;
        }
        (ok, n)
    }

    /// The map the panorama goes in.
    pub fn map(&self) -> usize {
        self.map
    }

    /// Which panorama the map holds in this frame, and which of its
    /// columns each map column holds (a bit per 64-column block), if any
    /// panorama is in it.
    pub(crate) fn locate<'a>(&'a self, tiles: &[u8]) -> Option<Located<'a>> {
        let base = self.map * 0x2000;
        let entry = |col: usize, row: usize| {
            let o = base + (row * MAP_COLS + col) * 2;
            u16::from_le_bytes([tiles[o], tiles[o + 1]])
        };
        if tiles.len() < base + 0x2000 {
            return None;
        }
        let mut best: Option<Located<'a>> = None;
        for (index, p) in self.panos.iter().enumerate() {
            let (deltas, known) = p.learn(self.first_row, &entry);
            let mut mask = [0u8; MAP_COLS];
            let mut n = 0;
            for (c, m) in mask.iter_mut().enumerate() {
                for k in (0..p.cols / MAP_COLS).filter(|k| known & (1 << k) != 0) {
                    let pc = c + MAP_COLS * k;
                    if (0..p.rows).all(|r| p.shown(pc, r, deltas[k]) == entry(c, self.first_row + r)) {
                        *m |= 1 << k;
                    }
                }
                n += (*m != 0) as usize;
            }
            if n >= MAP_COLS / 2 && best.as_ref().is_none_or(|b| n > b.matched) {
                best = Some(Located { sky: self, pano: p, mask, deltas, known, index, matched: n });
            }
        }
        best
    }
}

/// What [`SkySource::probe`] found.
#[derive(Debug, Clone, Copy)]
pub struct Probe {
    /// Which of the game's panoramas the map holds.
    pub panorama: usize,
    /// How many of the map's 64 columns hold one of its columns.
    pub matched: usize,
    /// The shift the 4:3 view agrees on (None: no clear majority, the
    /// sides are drawn as before).
    pub shift: Option<usize>,
    /// The panorama pixel at screen x 0, if there is a shift.
    pub position: Option<i64>,
}

/// The panorama in the map in one frame.
pub(crate) struct Located<'a> {
    sky: &'a SkySource,
    pano: &'a Pano,
    mask: [u8; MAP_COLS],
    /// The tile base of each block, for the blocks that have one.
    deltas: [u16; MAX_BLOCKS],
    known: u8,
    /// Which panorama, and how many of the map's 64 columns hold one of its columns.
    index: usize,
    matched: usize,
}

impl Located<'_> {
    /// How far the map's columns sit from the panorama's, for a scroll of
    /// `h` pixels: `Some(s)` where most of the 496 pixels of the game's own
    /// view (map column `q = floor((x - h) / 8)`) agree that panorama
    /// column `q + 64 * s` is at column `q`. None if no shift has a clear
    /// majority.
    pub(crate) fn shift(&self, h: usize) -> Option<usize> {
        let blocks = self.pano.cols / MAP_COLS;
        let (q0, q1) = ((0 - h as i64).div_euclid(8), (495 - h as i64).div_euclid(8));
        let mut votes = vec![0usize; blocks];
        for q in q0..=q1 {
            let block = q.div_euclid(MAP_COLS as i64);
            let mask = self.mask[q.rem_euclid(MAP_COLS as i64) as usize];
            for k in (0..blocks).filter(|k| mask & (1 << k) != 0) {
                votes[(k as i64 - block).rem_euclid(blocks as i64) as usize] += 1;
            }
        }
        let columns = (q1 - q0 + 1) as usize;
        let (_, n) = votes.iter().copied().enumerate().max_by_key(|&(_, n)| n)?;
        let span = self.pano.cols as i64 * 8;
        let position = |s: usize| (512 * s as i64 - h as i64).rem_euclid(span);
        let mut anchor = self.sky.anchor.lock().ok()?;
        // Where the last clear frame had the sky, carried by the scroll's
        // change since: None if that was another panorama.
        let carried = |anchor: &Option<(usize, i64, usize)>| {
            let (index, a, last_h) = (*anchor)?;
            let dh = (h as i64 - last_h as i64 + 256).rem_euclid(512) - 256;
            (index == self.index).then(|| (a - dh).rem_euclid(span))
        };
        // A clear majority of the view, and no other shift as good (blank
        // columns match anywhere and would not tell), unless the shifts
        // that tie draw the same sides: a panorama that repeats itself.
        if n * 4 < columns * 3 {
            // No clear majority: the game has drawn something of its own
            // over part of the sky's map (vf2's lightning, docs/games/vf2.md).
            // Hold the shift the last clear frame had, carried by the scroll,
            // while it still has most of the view and no shift has more; a
            // camera cut or another scene has neither.
            let a = carried(&anchor)?;
            let s = (0..blocks).find(|&s| position(s) == a)?;
            if votes[s] < n || votes[s] * 2 < columns {
                return None;
            }
            *anchor = Some((self.index, a, h));
            return Some(s);
        }
        let tied: Vec<usize> = (0..blocks).filter(|&k| votes[k] == n).collect();
        if tied.len() == 1 {
            *anchor = Some((self.index, position(tied[0]), h));
            return Some(tied[0]);
        }
        let (first, rest) = (tied[0], &tied[1..]);
        let same = |a: usize, b: usize| {
            (q0 - SIDE_COLS..=q1 + SIDE_COLS).all(|q| {
                (self.sky.first_row..self.sky.first_row + self.pano.rows)
                    .all(|r| self.entry(a, q, r) == self.entry(b, q, r))
            })
        };
        if rest.iter().all(|&k| same(first, k)) {
            return Some(first);
        }
        // The laps differ somewhere in the sides: the one nearest to where
        // the last clear frame had the sky, carried by the scroll's change.
        let a = carried(&anchor)?;
        let away = |s: usize| {
            let d = (position(s) - a).rem_euclid(span);
            d.min(span - d)
        };
        let nearest = *tied.iter().min_by_key(|&&s| away(s))?;
        // Close enough to be the same lap (a scroll's jump apart is not).
        (away(nearest) <= 512).then(|| {
            *anchor = Some((self.index, position(nearest), h));
            nearest
        })
    }

    /// The panorama's entry for map row `row` at map column `q` (not
    /// wrapped) under `shift`; None where the panorama has no row, or the
    /// column is in a block whose tile base is not known.
    pub(crate) fn entry(&self, shift: usize, q: i64, row: usize) -> Option<u16> {
        let r = row.checked_sub(self.sky.first_row).filter(|&r| r < self.pano.rows)?;
        let col = (q + (MAP_COLS * shift) as i64).rem_euclid(self.pano.cols as i64) as usize;
        let block = col / MAP_COLS;
        (self.known & (1 << block) != 0).then(|| self.pano.shown(col, r, self.deltas[block]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat test memory: reads at an address from a byte vector.
    fn reader(mem: &[u8]) -> impl Fn(u32, usize) -> Option<u32> + '_ {
        move |a, n| {
            let a = a as usize;
            let b = mem.get(a..a + n)?;
            Some(b.iter().rev().fold(0u32, |v, &x| (v << 8) | x as u32))
        }
    }

    fn put32(r: &mut [u8], a: usize, v: u32) {
        r[a..a + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put16(r: &mut [u8], a: usize, v: u16) {
        r[a..a + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// The value at column `c` (0-63 of 2 sectors) and row `row`.
    fn val(c: usize, row: usize) -> u16 {
        (0x1000 + c * 64 + row) as u16
    }

    /// A ROM with one panorama of 2 sectors (64 columns) of `rows` rows, in
    /// the layout `SkySpec` describes, and the slot that points to it.
    fn rom(rows: usize) -> (Vec<u8>, SkySpec) {
        let mut r = vec![0u8; 0x4000];
        // slot at 0x20 -> structure at 0x100; sectors at 0x200 and 0x1000
        put32(&mut r, 0x20, 0x100);
        for (s, at) in [0x200usize, 0x1000].into_iter().enumerate() {
            put32(&mut r, 0x100 + 8 + 4 * s, at as u32);
            put32(&mut r, at + 4, rows as u32);
            put32(&mut r, at + 8, 32);
            for row in 0..rows {
                for c in 0..32 {
                    put16(&mut r, at + 12 + 2 * (row * 32 + c), val(s * 32 + c, row));
                }
            }
        }
        (r, SkySpec { map: 2, slots: &[0x20], sectors: 2, first_row: 6, layout: SkyLayout::Sectors })
    }

    /// A map (all four, 0x8000 bytes) holding panorama columns 0-63 of
    /// `val` in map 2 from row 6, each plus `delta`.
    fn map_with(rows: usize, first_row: usize, delta: u16) -> Vec<u8> {
        let mut tiles = vec![0u8; 0x8000];
        for c in 0..64usize {
            for r in 0..rows {
                put16(&mut tiles, 2 * 0x2000 + ((first_row + r) * 64 + c) * 2, val(c, r).wrapping_add(delta) & 0x3fff);
            }
        }
        tiles
    }

    #[test]
    fn it_finds_the_panorama_in_the_map_and_its_shift() {
        let (rom, spec) = rom(10);
        let sky = SkySource::from_rom(&spec, &reader(&rom)).expect("a panorama");
        assert_eq!(sky.panoramas(), 1);
        // The map holds panorama columns 0..63 as streamed, scrolled by 100.
        let tiles = map_with(10, 6, 0);
        let p = sky.probe(&tiles, 100).expect("found");
        assert_eq!((p.panorama, p.matched, p.shift), (0, 64, Some(0)));
        // Screen x 0 is map pixel -100: panorama pixel 512 * 0 - 100, wrapped.
        assert_eq!(p.position, Some(512 - 100));
        // Another scene in the map: no match.
        assert!(sky.probe(&vec![0x55; 0x8000], 100).is_none());
        // The agreement check: the right position agrees everywhere, a wrong one nowhere.
        assert_eq!(sky.agree(&tiles, 0, 100, 412), (62, 62));
        assert_eq!(sky.agree(&tiles, 0, 100, 412 + 64).0, 0);
    }

    #[test]
    fn a_pointer_that_is_not_a_panorama_loads_nothing() {
        let (mut rom, spec) = rom(10);
        rom[0x1000 + 8] = 31; // a stride that is not 32
        assert!(SkySource::from_rom(&spec, &reader(&rom)).is_none());
    }

    #[test]
    fn a_table_with_headerless_sectors_loads_like_sectors() {
        // slot 0x20 -> table 0x100: rows 10, v 3, then two sector pointers
        let mut r = vec![0u8; 0x4000];
        put32(&mut r, 0x20, 0x100);
        put16(&mut r, 0x100, 10);
        put16(&mut r, 0x102, 3);
        for (s, at) in [0x200usize, 0x1000].into_iter().enumerate() {
            put32(&mut r, 0x104 + 4 * s, at as u32);
            for row in 0..10 {
                for c in 0..32 {
                    put16(&mut r, at + 2 * (row * 32 + c), val(s * 32 + c, row));
                }
            }
        }
        let spec = SkySpec { map: 2, slots: &[0x20], sectors: 2, first_row: 0, layout: SkyLayout::Table };
        let sky = SkySource::from_rom(&spec, &reader(&r)).expect("a panorama");
        let p = sky.probe(&map_with(10, 0, 0), 0).expect("found");
        assert_eq!((p.matched, p.shift), (64, Some(0)));
        // A table whose rows are 0 is not one.
        put16(&mut r, 0x100, 0);
        assert!(SkySource::from_rom(&spec, &reader(&r)).is_none());
    }

    #[test]
    fn stages_name_their_sectors_by_id() {
        // record 1 of 2 at 0x20 + 32: +0x14 -> list 0x100 (4 bytes, ids 5 and 3);
        // the id table at 0x3000: id 5 -> sector 0x1000, id 3 -> 0x200
        let (base, _) = rom(10);
        let mut r = base;
        put32(&mut r, 0x20 + 32 + 0x14, 0x2000);
        put32(&mut r, 0x2004, 5);
        put32(&mut r, 0x2008, 3);
        put32(&mut r, 0x3000 + 4 * 5, 0x1000);
        put32(&mut r, 0x3000 + 4 * 3, 0x200);
        let spec = SkySpec {
            map: 2,
            slots: &[],
            sectors: 2,
            first_row: 6,
            layout: SkyLayout::Stages { records: 0x20, count: 2, ids: 0x3000 },
        };
        // Stage 0's record is zeros (no panorama); stage 1's has the sectors in swapped order.
        let sky = SkySource::from_rom(&spec, &reader(&r)).expect("a panorama");
        assert_eq!(sky.panoramas(), 1);
        // The map holds the panorama's columns 32-63 then 0-31: shift 0 with the halves swapped
        // is not what the ROM has, so the map the game has (sector 0x1000 first) is found at 0.
        let mut tiles = vec![0u8; 0x8000];
        for c in 0..64usize {
            for row in 0..10usize {
                let src = (c + 32) % 64; // sector 0x1000 is val's columns 32-63
                put16(&mut tiles, 2 * 0x2000 + ((6 + row) * 64 + c) * 2, val(src, row));
            }
        }
        assert_eq!(sky.probe(&tiles, 0).map(|p| (p.matched, p.shift)), Some((64, Some(0))));
    }

    /// A `doa`-like ROM: stage 0 is ids 1, 2 (two blocks of 64 columns, 5 rows),
    /// records of 12 bytes at 0x100 (pointer in the third word), blocks at 0x1000 and 0x2000.
    fn blocks_rom() -> (Vec<u8>, SkySpec) {
        let mut r = vec![0u8; 0x4000];
        put16(&mut r, 0x20, 1);
        put16(&mut r, 0x22, 2);
        put32(&mut r, 0x100 + 12 + 8, 0x1000);
        put32(&mut r, 0x100 + 24 + 8, 0x2000);
        for (b, at) in [0x1000usize, 0x2000].into_iter().enumerate() {
            put32(&mut r, at, 64 | 5 << 16);
            for row in 0..5 {
                for c in 0..64 {
                    // block 1 is not block 0 plus a constant, so one base cannot fit both
                    put16(&mut r, at + 4 + 2 * (row * 64 + c), ((c * 5 + row) * (b + 1) + b) as u16);
                }
            }
        }
        let spec = SkySpec {
            map: 2,
            slots: &[],
            sectors: 2,
            first_row: 0,
            layout: SkyLayout::Blocks { stages: 0x20, count: 2, records: 0x100 },
        };
        (r, spec)
    }

    #[test]
    fn blocks_learn_their_tile_base_from_the_map() {
        let (r, spec) = blocks_rom();
        let sky = SkySource::from_rom(&spec, &reader(&r)).expect("a panorama");
        // The map holds block 1 with a base of 0x1180 (what the game added), block 0's
        // base not shown anywhere in the map.
        let mut tiles = vec![0u8; 0x8000];
        for c in 0..64usize {
            for row in 0..5usize {
                put16(&mut tiles, 2 * 0x2000 + (row * 64 + c) * 2, (((c * 5 + row) * 2 + 1 + 0x1180) & 0x3fff) as u16);
            }
        }
        let p = sky.probe(&tiles, 0).expect("found");
        assert_eq!((p.matched, p.shift), (64, Some(1)));
        let l = sky.locate(&tiles).unwrap();
        // Block 1 (panorama columns 64-127) is drawn with the learned base,
        assert_eq!(l.entry(1, 3, 2), Some(((3 * 5 + 2) * 2 + 1 + 0x1180) as u16));
        // block 0's base is not known, so its columns are not drawn from the panorama.
        assert_eq!(l.entry(0, 3, 2), None);
        // A base beyond 14 bits wraps, as the game's mask does.
        let mut t2 = tiles.clone();
        for c in 0..64usize {
            for row in 0..5usize {
                put16(&mut t2, 2 * 0x2000 + (row * 64 + c) * 2, (((c * 5 + row) * 2 + 1 + 0x3ff0) & 0x3fff) as u16);
            }
        }
        assert_eq!(sky.probe(&t2, 0).map(|p| p.matched), Some(64));
    }

    #[test]
    fn two_laps_that_differ_only_in_the_sides_are_told_apart_by_where_the_sky_was() {
        // 128 columns, 2 rows: the second lap is the first but for the map's last two columns.
        let col = |c: usize| (0x100 + c) as u16;
        let mut data = Vec::new();
        for c in 0..128usize {
            let v = if c >= 126 { 0x2000 + c as u16 } else { col(c % 64) };
            data.extend([v, v + 1]);
        }
        let pano = Pano { cols: 128, rows: 2, data, based: false };
        let sky = SkySource { map: 2, first_row: 0, panos: vec![pano], anchor: Mutex::new(None) };
        // The map holds the first lap.
        let mut tiles = vec![0u8; 0x8000];
        for c in 0..64usize {
            for r in 0..2usize {
                put16(&mut tiles, 2 * 0x2000 + (r * 64 + c) * 2, col(c) + r as u16);
            }
        }
        let at = |h: usize| sky.locate(&tiles).unwrap().shift(h);
        // At a scroll of 0 the view holds columns 0-61 only: both laps fit it. With nothing
        // known yet that is no shift.
        assert_eq!(at(0), None);
        // Scrolled by 16 the view holds the map's last two columns too (the first lap's: the
        // sky is on its second lap, shift 1).
        assert_eq!(at(16), Some(1));
        // And now the tie at 0 goes to the lap the sky was on.
        assert_eq!(at(0), Some(1));
    }

    #[test]
    fn an_overlay_on_the_sky_holds_the_last_clear_shift() {
        // 128 distinct columns, 2 rows; the map holds the second lap's columns (64-127).
        let col = |c: usize| (0x100 + 2 * c) as u16;
        let data = (0..128usize).flat_map(|c| [col(c), col(c) + 1]).collect();
        let pano = Pano { cols: 128, rows: 2, data, based: false };
        let sky = SkySource { map: 2, first_row: 0, panos: vec![pano], anchor: Mutex::new(None) };
        let mut tiles = vec![0u8; 0x8000];
        for c in 0..64usize {
            for r in 0..2usize {
                put16(&mut tiles, 2 * 0x2000 + (r * 64 + c) * 2, col(64 + c) + r as u16);
            }
        }
        // Something of the game's own over 20 of the view's columns (as vf2's lightning).
        let mut bolt = tiles.clone();
        for c in 30..50usize {
            for r in 0..2usize {
                put16(&mut bolt, 2 * 0x2000 + (r * 64 + c) * 2, 0x3abc);
            }
        }
        let at = |t: &[u8], h: usize| sky.locate(t).unwrap().shift(h);
        // With no clear frame seen yet there is no shift to hold.
        assert_eq!(at(&bolt, 0), None);
        // A clear frame finds it; the overlay then holds it, carried by the scroll.
        assert_eq!(at(&tiles, 0), Some(1));
        assert_eq!(at(&bolt, 8), Some(1));
        assert_eq!(at(&bolt, 16), Some(1));
        // Most of the view no longer agrees with it (another scene): nothing.
        let mut other = bolt.clone();
        for c in 0..30usize {
            put16(&mut other, 2 * 0x2000 + c * 2, 0x3abc);
        }
        assert_eq!(sky.locate(&other).and_then(|l| l.shift(16)), None);
    }
}
