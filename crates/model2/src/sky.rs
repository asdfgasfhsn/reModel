//! A game's sky panorama, read from its ROM, for wide views.
//!
//! Some games scroll a background panorama through one tile map of 64
//! columns and stream the next columns into it only just ahead of the
//! scroll (daytona's cloud sky: `docs/games/daytona.md`, "Wide views: the
//! sky seam"). A wide view shows more than the map holds, so what lies
//! beyond the 4:3 frame is stale. The panorama itself sits in the main data
//! ROM; this module finds which part of it the map holds now by comparing
//! columns, and gives [`crate::video`] the column that belongs at any
//! position, so the sides of a wide view continue the picture.
//!
//! Render-only: the ROM is read, never written, and nothing here touches
//! the machine or its state hash. A frame whose map does not match the
//! panorama (another scene in that map) gets no help and is drawn as before.

use romset::SkySpec;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Where the main data ROM starts in the i960's address space.
const DATA_ROM: u32 = 0x0200_0000;
/// A tile map is 64 x 64 entries.
const MAP_COLS: usize = 64;
const MAP_ROWS: usize = 64;
/// Columns in a sector.
const SECTOR_COLS: usize = 32;

/// One panorama: `cols` columns of `rows` entries, column by column.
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

/// The panoramas a game can have in a map (one for each course or mode),
/// built from its ROM.
pub struct SkySource {
    map: usize,
    first_row: usize,
    panos: Vec<Pano>,
}

impl std::fmt::Debug for SkySource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SkySource(map {}, {} panoramas)", self.map, self.panos.len())
    }
}

fn rd32(rom: &[u8], addr: u32) -> Option<u32> {
    let o = addr.checked_sub(DATA_ROM)? as usize;
    Some(u32::from_le_bytes(rom.get(o..o + 4)?.try_into().ok()?))
}

fn rd16(rom: &[u8], addr: u32) -> Option<u16> {
    let o = addr.checked_sub(DATA_ROM)? as usize;
    Some(u16::from_le_bytes(rom.get(o..o + 2)?.try_into().ok()?))
}

fn read_pano(spec: &SkySpec, rom: &[u8], slot: u32) -> Option<Pano> {
    let base = rd32(rom, slot)?;
    let mut data: Vec<u16> = Vec::new();
    let mut rows = 0;
    for s in 0..spec.sectors {
        let sector = rd32(rom, base + 8 + 4 * s as u32)?;
        let (r, stride) = (rd32(rom, sector + 4)? as usize, rd32(rom, sector + 8)? as usize);
        // A pointer that is not a panorama's: plausible sizes only, all
        // sectors the same height, and the panorama fits the map.
        if r == 0 || stride != SECTOR_COLS || spec.first_row + r > MAP_ROWS || (s > 0 && r != rows) {
            return None;
        }
        rows = r;
        for c in 0..SECTOR_COLS {
            for row in 0..r {
                data.push(rd16(rom, sector + 12 + 2 * (row * stride + c) as u32)?);
            }
        }
    }
    let cols = spec.sectors * SECTOR_COLS;
    cols.is_multiple_of(MAP_COLS).then_some(Pano { cols, rows, data })
}

impl SkySource {
    /// The panoramas `spec` names in `rom` (the main data ROM, from
    /// 0x02000000); None if none of its slots holds one.
    pub fn from_rom(spec: &SkySpec, rom: &[u8]) -> Option<SkySource> {
        let mut panos: Vec<Pano> = Vec::new();
        for &slot in spec.slots {
            if let Some(p) = read_pano(spec, rom, slot) {
                if !panos.iter().any(|q| q.cols == p.cols && q.rows == p.rows && q.data == p.data) {
                    panos.push(p);
                }
            }
        }
        (!panos.is_empty()).then_some(SkySource { map: spec.map, first_row: spec.first_row, panos })
    }

    /// The source for game `id`, built once and kept for the run (a
    /// panorama is about 25 KB).
    pub fn for_game(id: &'static str, spec: &SkySpec, rom: &[u8]) -> Option<&'static SkySource> {
        static CACHE: OnceLock<Mutex<HashMap<&'static str, Option<&'static SkySource>>>> = OnceLock::new();
        let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
        *cache.entry(id).or_insert_with(|| SkySource::from_rom(spec, rom).map(|s| &*Box::leak(Box::new(s))))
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
        let mut best: Option<(usize, &Pano, [u8; MAP_COLS])> = None;
        for p in &self.panos {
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
            if n >= MAP_COLS / 2 && best.as_ref().is_none_or(|b| n > b.0) {
                best = Some((n, p, mask));
            }
        }
        best.map(|(_, pano, mask)| Located { sky: self, pano, mask })
    }
}

/// The panorama in the map in one frame.
pub(crate) struct Located<'a> {
    sky: &'a SkySource,
    pano: &'a Pano,
    mask: [u8; MAP_COLS],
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
        let (best, n) = votes.iter().copied().enumerate().max_by_key(|&(_, n)| n)?;
        // A clear majority of the view, and no other shift as good (blank
        // columns match anywhere and would not tell).
        let rivals = votes.iter().filter(|&&v| v == n).count();
        (n * 4 >= columns * 3 && rivals == 1).then_some(best)
    }

    /// The panorama's entry for map row `row` at map column `q` (not
    /// wrapped) under `shift`; None where the panorama has no row.
    pub(crate) fn entry(&self, shift: usize, q: i64, row: usize) -> Option<u16> {
        let r = row.checked_sub(self.sky.first_row).filter(|&r| r < self.pano.rows)?;
        let col = (q + (MAP_COLS * shift) as i64).rem_euclid(self.pano.cols as i64) as usize;
        Some(self.pano.entry(col, r))
    }
}
