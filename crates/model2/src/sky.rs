//! A game's sky panorama, read from its ROM or its work RAM, for wide views.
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
//! The games store it in several layouts (`romset::SkyLayout`); all of them
//! come out as columns of tile entries, a multiple of 64 columns round. Some
//! unpack it to the work RAM first: theirs is read from there, with each
//! frame's tile RAM ([`SkySource::hold`]).
//!
//! Render-only: ROM and RAM are read, never written, and nothing here touches
//! the machine or its state hash. A frame whose map does not match the
//! panorama (another scene in that map) gets no help and is drawn as before.

use romset::{SkyLayout, SkySpec};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// A tile map is 64 x 64 entries.
const MAP_COLS: usize = 64;
const MAP_ROWS: usize = 64;
/// Columns in a sector.
const SECTOR_COLS: usize = 32;
/// The most 64-column blocks a panorama has.
const MAX_BLOCKS: usize = 8;
/// How many columns beyond the 4:3 view a wide view may draw (a 48:9 view's sides).
const SIDE_COLS: i64 = 80;

/// Reads the ROMs as the CPU sees them: `n` (2 or 4) bytes at an address,
/// little-endian (`Model2Bus::peek`).
pub type Reader<'a> = &'a dyn Fn(u32, usize) -> Option<u32>;

/// One panorama: `cols` columns of `rows` entries, column by column.
#[derive(PartialEq, Eq)]
struct Pano {
    cols: usize,
    rows: usize,
    data: Vec<u16>,
}

impl Pano {
    fn entry(&self, col: usize, row: usize) -> u16 {
        self.data[col * self.rows + row]
    }
}

/// How a panorama lies in the work RAM: `SkyLayout::Ram`'s steps in bytes.
struct RamSky {
    cols: usize,
    rows: usize,
    column: usize,
    row: usize,
    /// The game frame the last panorama held first came with.
    since: Mutex<u64>,
}

/// The panoramas a game can have in a map (one for each course or mode),
/// built from its ROM, or the ones its work RAM held last.
pub struct SkySource {
    map: usize,
    first_row: usize,
    panos: Mutex<Vec<Arc<Pano>>>,
    /// Where the panorama is in the work RAM, for a game that keeps it there
    /// (`SkyLayout::Ram`).
    ram: Option<RamSky>,
    /// Counts what was held.
    version: AtomicU64,
    /// Where the last frame with a clear shift put the panorama (which,
    /// the pixel at screen x 0, the scroll), to settle a later frame whose
    /// view fits two laps of a panorama that repeats itself but for a
    /// sector or two (`fvipers`): the lap nearest to where the sky was.
    anchor: Mutex<Option<(Arc<Pano>, i64, usize)>>,
}

impl std::fmt::Debug for SkySource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SkySource(map {}, {} panoramas)", self.map, self.panoramas())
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
        // (Read with each frame: `hold`.)
        SkyLayout::Ram { .. } => {}
    }
    out.into_iter().flatten().collect()
}

impl SkySource {
    /// The panoramas `spec` names in the ROMs `rd` reads, or the place for
    /// the one in the work RAM ([`SkySource::hold`]); None if there is
    /// neither.
    pub fn from_rom(spec: &SkySpec, rd: Reader) -> Option<SkySource> {
        let mut panos: Vec<Pano> = Vec::new();
        for p in read_panos(spec, rd) {
            if !panos.contains(&p) {
                panos.push(p);
            }
        }
        let ram = match spec.layout {
            SkyLayout::Ram { column, row, rows, .. } => {
                Some(RamSky { cols: spec.sectors * SECTOR_COLS, rows, column, row, since: Mutex::default() })
            }
            _ => None,
        };
        (!panos.is_empty() || ram.is_some()).then(|| SkySource {
            map: spec.map,
            first_row: spec.first_row,
            panos: Mutex::new(panos.into_iter().map(Arc::new).collect()),
            ram,
            version: AtomicU64::new(0),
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

    /// For a game that keeps its panorama in the work RAM: the panorama of
    /// the frame drawn next, game frame `frame`, from `ram`
    /// (`Model2Bus::sky_ram`, taken with the frame's tile RAM). Until it has
    /// stood for a frame the one before goes first: a game may be writing it
    /// (`lastbrnx` does again at a round's end, over four frames). Empty (a
    /// saved capture has none): no panorama.
    pub fn hold(&self, ram: &[u8], frame: u64) {
        let Some(RamSky { cols, rows, column, row, since }) = &self.ram else { return };
        let (cols, rows) = (*cols, *rows);
        let (mut since, mut panos) = (since.lock().unwrap(), self.panos.lock().unwrap());
        let at = |c: usize, r: usize| {
            let o = c * column + r * row;
            Some(u16::from_le_bytes([*ram.get(o)?, *ram.get(o + 1)?]))
        };
        let data: Option<Vec<u16>> = (0..cols).flat_map(|c| (0..rows).map(move |r| at(c, r))).collect();
        let new = data.map(|data| Arc::new(Pano { cols, rows, data }));
        if panos.last() != new.as_ref() {
            panos.truncate(new.is_some() as usize);
            panos.extend(new);
            *since = frame;
        } else if *since != frame && panos.len() > 1 {
            panos.remove(0);
        } else {
            return;
        }
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    /// Changes when [`SkySource::hold`] held another panorama.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    /// How many panoramas there are: the ROM's (one per distinct course or
    /// mode), or the ones held.
    pub fn panoramas(&self) -> usize {
        self.panos.lock().unwrap().len()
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
    /// scroll of `h`: the game's own stream against the panorama's.
    pub fn agree(&self, tiles: &[u8], panorama: usize, h: usize, a: i64) -> (usize, usize) {
        let (Some(p), true) =
            (self.panos.lock().unwrap().get(panorama).cloned(), tiles.len() >= self.map * 0x2000 + 0x2000)
        else {
            return (0, 0);
        };
        let base = self.map * 0x2000;
        let map_entry = |col: usize, row: usize| {
            let o = base + (row * MAP_COLS + col) * 2;
            u16::from_le_bytes([tiles[o], tiles[o + 1]])
        };
        let (mut ok, mut n) = (0, 0);
        for x in (0..496).step_by(8) {
            let q = (x as i64 - h as i64).div_euclid(8).rem_euclid(MAP_COLS as i64) as usize;
            let pc = (a + x as i64).div_euclid(8).rem_euclid(p.cols as i64) as usize;
            n += 1;
            ok += (0..p.rows).all(|r| p.entry(pc, r) == map_entry(q, self.first_row + r)) as usize;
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
    pub(crate) fn locate(&self, tiles: &[u8]) -> Option<Located<'_>> {
        // (A panorama taller than a map goes on in the next one, which
        // follows it in the tile RAM.)
        let base = self.map * 0x2000;
        let entry = |col: usize, row: usize| {
            let o = base + (row * MAP_COLS + col) * 2;
            u16::from_le_bytes([tiles[o], tiles[o + 1]])
        };
        if tiles.len() < base + 0x4000 {
            return None;
        }
        let mut best: Option<Located> = None;
        for (index, p) in self.panos.lock().unwrap().iter().enumerate() {
            let mut mask = [0u8; MAP_COLS];
            let mut n = 0;
            for (c, m) in mask.iter_mut().enumerate() {
                for k in 0..p.cols / MAP_COLS {
                    let pc = c + MAP_COLS * k;
                    if (0..p.rows).all(|r| p.entry(pc, r) == entry(c, self.first_row + r)) {
                        *m |= 1 << k;
                    }
                }
                n += (*m != 0) as usize;
            }
            if n >= MAP_COLS / 2 && best.as_ref().is_none_or(|b| n > b.matched) {
                best = Some(Located { sky: self, pano: p.clone(), mask, index, matched: n });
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
    pano: Arc<Pano>,
    mask: [u8; MAP_COLS],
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
        let carried = |anchor: &Option<(Arc<Pano>, i64, usize)>| {
            let (pano, a, last_h) = anchor.as_ref()?;
            let dh = (h as i64 - *last_h as i64 + 256).rem_euclid(512) - 256;
            (*pano == self.pano).then(|| (a - dh).rem_euclid(span))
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
            *anchor = Some((self.pano.clone(), a, h));
            return Some(s);
        }
        let tied: Vec<usize> = (0..blocks).filter(|&k| votes[k] == n).collect();
        if tied.len() == 1 {
            *anchor = Some((self.pano.clone(), position(tied[0]), h));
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
            *anchor = Some((self.pano.clone(), position(nearest), h));
            nearest
        })
    }

    /// The panorama's entry for map row `row` at map column `q` (not
    /// wrapped) under `shift`; None where the panorama has no row.
    pub(crate) fn entry(&self, shift: usize, q: i64, row: usize) -> Option<u16> {
        let r = row.checked_sub(self.sky.first_row).filter(|&r| r < self.pano.rows)?;
        let col = (q + (MAP_COLS * shift) as i64).rem_euclid(self.pano.cols as i64) as usize;
        Some(self.pano.entry(col, r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(pano: Pano) -> SkySource {
        SkySource {
            map: 2,
            first_row: 0,
            panos: Mutex::new(vec![Arc::new(pano)]),
            ram: None,
            version: AtomicU64::new(0),
            anchor: Mutex::new(None),
        }
    }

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

    #[test]
    fn a_panorama_in_ram_is_the_one_held_and_goes_on_in_the_next_map() {
        // 128 columns of 70 rows, column by column: rows 64-69 are the next map's.
        static SPEC: SkySpec = SkySpec {
            map: 2,
            slots: &[],
            sectors: 4,
            first_row: 0,
            layout: SkyLayout::Ram { at: 0, column: 0x100, row: 2, rows: 70 },
        };
        let sky = SkySource::from_rom(&SPEC, &|_, _| None).expect("a place for one");
        let mut ram = vec![0u8; 0x100 * 128];
        let e = |c: usize, r: usize| (c * 70 + r + 1) as u16;
        let mut tiles = vec![0u8; 0x8000];
        for r in 0..70usize {
            (0..128).for_each(|c| put16(&mut ram, c * 0x100 + r * 2, e(c, r)));
            (0..64).for_each(|c| put16(&mut tiles, 2 * 0x2000 + (r * 64 + c) * 2, e(64 + c, r)));
        }
        assert!(sky.locate(&tiles).is_none(), "nothing held yet");
        sky.hold(&ram, 1);
        let l = sky.locate(&tiles).expect("found");
        assert_eq!((l.matched, l.shift(0)), (64, Some(1)));
        // The columns the map does not hold, in both maps.
        assert_eq!((l.entry(1, 64, 3), l.entry(1, 64, 69), l.entry(1, 64, 70)), (Some(e(0, 3)), Some(e(0, 69)), None));
        // The same again is no new version.
        let v = sky.version();
        sky.hold(&ram, 2);
        assert_eq!(sky.version(), v);
        // The game writes the RAM again, first what the map does not hold:
        // the sky before stays, however often a frame is drawn.
        for (frame, n) in [(3, 40), (3, 40), (4, 90), (5, 128)] {
            let mut part = ram.clone();
            part[..0x100 * n].fill(0);
            sky.hold(&part, frame);
            let l = sky.locate(&tiles).expect("the one before");
            assert_eq!((l.matched, l.entry(1, 64, 3)), (64, Some(e(0, 3))), "{n}");
        }
        // Another sky that stands is taken; a frame without one has none.
        ram.fill(0);
        sky.hold(&ram, 6);
        sky.hold(&ram, 7);
        assert!(sky.locate(&tiles).is_none());
        sky.hold(&[], 8);
        assert!(sky.panoramas() == 0 && sky.version() != v);
    }

    #[test]
    fn where_the_sky_was_is_not_the_next_skys() {
        static SPEC: SkySpec = SkySpec {
            map: 2,
            slots: &[],
            sectors: 4,
            first_row: 0,
            layout: SkyLayout::Ram { at: 0, column: 4, row: 2, rows: 2 },
        };
        let sky = SkySource::from_rom(&SPEC, &|_, _| None).expect("a place for one");
        // Two laps that differ in the last two columns alone, as below.
        let ram = |base: usize| {
            let mut ram = vec![0u8; 4 * 128];
            for c in 0..128usize {
                let v = if c >= 126 { base + 0x800 + c } else { base + 2 * (c % 64) };
                (0..2).for_each(|r| put16(&mut ram, c * 4 + r * 2, (v + r) as u16));
            }
            ram
        };
        let tiles = |base: usize| {
            let mut tiles = vec![0u8; 0x8000];
            for (c, r) in (0..64usize).flat_map(|c| [(c, 0), (c, 1)]) {
                put16(&mut tiles, 2 * 0x2000 + (r * 64 + c) * 2, (base + 2 * c + r) as u16);
            }
            tiles
        };
        let at = |base: usize, h: usize| sky.locate(&tiles(base)).unwrap().shift(h);
        sky.hold(&ram(0x1000), 1);
        assert_eq!(at(0x1000, 16), Some(1), "a clear frame");
        // Written again and the same once it stands: still known.
        sky.hold(&ram(0x5000), 2);
        sky.hold(&ram(0x1000), 3);
        sky.hold(&ram(0x1000), 4);
        assert_eq!((sky.panoramas(), at(0x1000, 0)), (1, Some(1)), "the same sky");
        // Another sky in its place: a first frame that fits both laps has no shift.
        sky.hold(&ram(0x3000), 5);
        sky.hold(&ram(0x3000), 6);
        assert_eq!((sky.panoramas(), at(0x3000, 0)), (1, None), "another sky");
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
        let pano = Pano { cols: 128, rows: 2, data };
        let sky = of(pano);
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
        let pano = Pano { cols: 128, rows: 2, data };
        let sky = of(pano);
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
