//! 2D tile layer renderer (System 24-style tile chip), per
//! docs/hw/tilemap.md. Everything here is a working hypothesis from public
//! notes; the game's own screens are the test.
//!
//! Tile RAM offsets (bytes, from 0x01000000):
//!   0x0000/0x2000  plane A maps 0/1   0x4000/0x6000  plane B maps 2/3
//!   0x8000 + 0x400*n  line scroll for map n
//!   0xA000 + 2n  HSCROLL[n]   0xA008 + 2n  VSCROLL[n]
//!   0xC000 / 0xD000  window masks for planes A / B
//! Character RAM at +0x80000: 8x8 tiles, 4bpp, 32 bytes per tile.

use crate::enhance::{Address, Enhance, Fnv, Rgba, TileInfo};
use crate::regions::{RegionGrid, RegionSet, Slice};
use std::collections::HashMap;
use std::sync::Arc;

mod slide;
mod wipe;
pub use slide::Slides;

pub const WIDTH: usize = 496;
pub const HEIGHT: usize = 384;

const CHAR_BASE: usize = 0x8_0000;
const LINE_SCROLL: usize = 0x8000;
const HSCROLL: usize = 0xa000;
const VSCROLL: usize = 0xa008;
const MASK: [usize; 2] = [0xc000, 0xd000];
/// Plane A's window mask, a bit a cell and line of the frame (`map_for`).
pub(crate) const MASK_A: std::ops::Range<usize> = MASK[0]..MASK[0] + HEIGHT * 8;

fn rd16(ram: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([ram[off], ram[off + 1]])
}

/// xBGR555 to RGB888.
pub fn rgb(entry: u16) -> [u8; 3] {
    let c = |v: u16| ((v & 31) << 3 | (v & 31) >> 2) as u8;
    [c(entry), c(entry >> 5), c(entry >> 10)]
}

/// The colour translation tables' tile column (column `0x40`, the colour
/// each 5-bit palette component becomes on the tile layer,
/// `tilemap.md` section 4.2), where tile colours go through it.
///
/// Two cases:
///
/// - A curve the 3D layer is drawn through too. `srallyc` and `stcc` build
///   the column as a curve (38 at component 1, 133 at 11, 214 at 24, 255 at
///   31) and their 3D rows the same way, with no floor to take off
///   (`model2.md` section 6.1). A tile colour taken from the palette's own
///   5-bit value would be darker than the same colour made by the 3D layer:
///   `srallyc`'s Forest stage fills the sky behind the polygon ring with a
///   tile-layer colour that the ring's own top rows match only through this
///   column (issue #44, `docs/games/srallyc.md`).
/// - A straight line over a black pedestal on the original Model 2 board
///   (`lifted`: the renderers lift the whole finished frame by the pedestal,
///   [`lift_black`], `Model2Bus::black_level`). The 3D layer carries the
///   pedestal through the tables and the lift cancels it; a tile drawn from
///   the palette's own value has none, so the lift would crush every
///   component below about 12 of 31 to 0 (`daytona`'s sky). Through the
///   column (which carries the pedestal, as the 3D table's column 32 does)
///   the lift makes tiles a straight ramp again (`model2.md` section 6.2).
///
/// Not where the column is a straight line from a floor on a board with no
/// lift ([`tile_floor`]; `doa`, `vf2`: the floor there is the monitor's
/// black and taking it off leaves the palette's own value, `model2.md`
/// section 6.1), and not where the game has not filled the column yet or it
/// is within a few levels of the palette's own values.
#[derive(Clone, Copy, Debug, Default)]
pub struct TileTable {
    table: Option<[[u8; 32]; 3]>,
    /// The column is the original board's pedestal line, lifted afterwards.
    pedestal: bool,
}

impl TileTable {
    /// The column of `palette`'s colour tables, if it is all there.
    fn column(palette: &[u8]) -> Option<[[u8; 32]; 3]> {
        let mut t = [[0u8; 32]; 3];
        for (ch, row) in t.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = *palette.get(0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2)?;
            }
        }
        Some(t)
    }

    /// The table for `palette`. `lifted`: the board lifts its finished
    /// frame by the black pedestal (`Model2Bus::black_level() > 0`, which
    /// [`View::black_lift`] carries): a pedestal-like line on a board with
    /// no lift is not the pedestal case.
    pub fn of(palette: &[u8], lifted: bool) -> TileTable {
        let Some(t) = Self::column(palette) else { return TileTable::default() };
        if lifted && black_pedestal(palette).is_some() {
            return TileTable { table: Some(t), pedestal: true };
        }
        if t.iter().any(|row| row[31] < 192 || row.windows(2).any(|w| w[1] < w[0])) {
            return TileTable::default();
        }
        let differs =
            t.iter().any(|row| row.iter().enumerate().any(|(c, &v)| v.abs_diff(((c << 3) | (c >> 2)) as u8) > 4));
        if !differs || tile_floor(palette).is_some() {
            return TileTable::default();
        }
        TileTable { table: Some(t), pedestal: false }
    }

    /// True where tile colours go through the column.
    pub fn is_curve(&self) -> bool {
        self.table.is_some()
    }

    /// True where they do because the board lifts a pedestal from the frame.
    pub fn is_pedestal(&self) -> bool {
        self.pedestal
    }

    /// A tile palette entry's colour.
    pub fn rgb(&self, entry: u16) -> [u8; 3] {
        match &self.table {
            Some(t) => {
                [t[0][(entry & 31) as usize], t[1][((entry >> 5) & 31) as usize], t[2][((entry >> 10) & 31) as usize]]
            }
            None => rgb(entry),
        }
    }
}

/// Pen (0-15) of pixel `px` in row `row` of tile `tile`.
fn pen(tiles: &[u8], tile: usize, row: usize, px: usize) -> u8 {
    let off = CHAR_BASE + (tile & 0x3fff) * 32 + row * 4;
    let w = u32::from_le_bytes([tiles[off], tiles[off + 1], tiles[off + 2], tiles[off + 3]]);
    // Each 16-bit half holds 4 pixels, leftmost in the top nibble.
    let half = if px < 4 { w & 0xffff } else { w >> 16 };
    ((half >> (12 - 4 * (px & 3))) & 0xf) as u8
}

/// X scroll of `map` on line `y`: its line-scroll table entry if enabled,
/// else its HSCROLL register.
///
/// In the left/right split modes both maps scroll by the first map's value
/// (the callers pass it), and the same value places the split: the plane
/// is one 1024-pixel-wide surface, map 0 then map 1, scrolled by the low
/// 10 bits. Confirmed from schamp's story captions, which scroll a line
/// longer than one map across both; topskatr's attract text scrolls out
/// to the left and back in from the right the same way.
fn hscroll(tiles: &[u8], map: usize, y: usize) -> u16 {
    let hs = rd16(tiles, HSCROLL + 2 * map);
    if hs & 0x8000 != 0 {
        rd16(tiles, LINE_SCROLL + 0x400 * map + 2 * y)
    } else {
        hs
    }
}

/// Palette index and priority bit for `map` at screen pixel (x, y),
/// scrolled by the registers of `scroll_map`, or None if transparent or
/// disabled.
fn sample(tiles: &[u8], map: usize, scroll_map: usize, x: usize, y: usize, opaque: bool) -> Option<(usize, bool)> {
    let (entry, row, col) = locate(tiles, map, scroll_map, x, y)?;
    let p = pen(tiles, entry, row, col);
    if p == 0 && !opaque {
        return None;
    }
    Some((((entry & 0x7f80) >> 3) | p as usize, entry & 0x8000 != 0))
}

/// Map entry, and row and column within its tile, for `map` at screen
/// pixel (x, y) scrolled by the registers of `scroll_map`; None if the map
/// is disabled.
fn locate(tiles: &[u8], map: usize, scroll_map: usize, x: usize, y: usize) -> Option<(usize, usize, usize)> {
    locate_cell(tiles, map, scroll_map, x, y).map(|(entry, row, col, _)| (entry, row, col))
}

/// [`locate`], and the map cell too (`cy * 64 + cx`): where the pixel is in
/// the map, whatever the scroll (region overrides are matched in map space).
fn locate_cell(
    tiles: &[u8],
    map: usize,
    scroll_map: usize,
    x: usize,
    y: usize,
) -> Option<(usize, usize, usize, usize)> {
    if rd16(tiles, VSCROLL + 2 * map) & 0x8000 != 0 {
        return None;
    }
    let h = hscroll(tiles, scroll_map, y) as usize & 0x1ff;
    let v = rd16(tiles, VSCROLL + 2 * scroll_map) as usize & 0x1ff;
    let mx = (x + 512 - h) & 511;
    let my = (y + v) & 511;
    let cell = (my / 8) * 64 + mx / 8;
    let entry = rd16(tiles, map * 0x2000 + cell * 2) as usize;
    Some((entry, my & 7, mx & 7, cell))
}

/// Where a game pixel is in a tile map (for tools that cut regions out of a
/// frame, `remodel studio region-capture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelCell {
    /// The map (0-3), and the cell in it (0-63 each way).
    pub map: usize,
    pub cx: usize,
    pub cy: usize,
    /// The map entry there, and the pixel's row and column in its tile.
    pub entry: u16,
    pub row: usize,
    pub col: usize,
}

/// The tile cell of plane `plane` (0 = A, 1 = B) under game pixel (`x`, `y`),
/// whatever the scroll; None off the frame or where the map is disabled.
pub fn cell_at(tiles: &[u8], plane: usize, x: usize, y: usize) -> Option<PixelCell> {
    if x >= WIDTH || y >= HEIGHT {
        return None;
    }
    let (map, scroll) = map_for(tiles, plane, x, y);
    let (entry, row, col, cell) = locate_cell(tiles, map, scroll, x, y)?;
    Some(PixelCell { map, cx: cell & 63, cy: cell >> 6, entry: entry as u16, row, col })
}

/// One tile layer at a game pixel ([`probe_tiles`]).
#[derive(Clone, Debug)]
pub struct TileProbe {
    /// 0 = plane A, 1 = plane B.
    pub plane: usize,
    /// The map (0-3) and the cell in it (0-63 each way).
    pub map: usize,
    pub cx: usize,
    pub cy: usize,
    /// The map entry's priority bit: drawn over the 3D layer.
    pub high: bool,
    /// The cell's tile pattern; None for a blank one (all pen 0).
    pub info: Option<TileInfo>,
    pub entry: u16,
    pub row: usize,
    pub col: usize,
    /// The pixel's pen in the pattern.
    pub pen: u8,
    /// Whether this layer paints the pixel opaque (a high-priority tile or
    /// plane A with pen 0 is transparent; plane B under the 3D layer is not).
    pub opaque: bool,
}

/// Every tile layer that has a say at game pixel (`x`, `y`), top to bottom:
/// high priority (plane A, then B), then low (A, then B), as [`compose`]
/// stacks them (the 3D layer sits between the high and the low ones), except
/// that where plane A's opaque low-priority pixel covers plane B's
/// high-priority one ([`a_hides_b`]) B's has no say and is left out. Maps
/// that are off give nothing.
pub fn probe_tiles(tiles: &[u8], palette: &[u8], x: usize, y: usize) -> Vec<TileProbe> {
    let mut all = Vec::new();
    for plane in [0usize, 1] {
        let Some(c) = cell_at(tiles, plane, x, y) else { continue };
        let entry = c.entry as usize;
        let p = pen(tiles, entry, c.row, c.col);
        let high = entry & 0x8000 != 0;
        let opaque = if high { p != 0 } else { plane == 1 || p != 0 };
        all.push(TileProbe {
            plane,
            map: c.map,
            cx: c.cx,
            cy: c.cy,
            high,
            info: tile_info(tiles, palette, entry & 0x7fff),
            entry: c.entry,
            row: c.row,
            col: c.col,
            pen: p,
            opaque,
        });
    }
    all.sort_by_key(|t| (!t.high, t.plane));
    // Plane A's opaque low-priority pixel hides plane B's high-priority one.
    if let [b, a] = &all[..] {
        if a.plane == 0 && b.plane == 1 && a.opaque && a_hides_b(b.high, a.high) {
            all.remove(0);
        }
    }
    all
}

/// Where plane A's opaque pixel hides plane B's high-priority one: B's
/// priority bit is set and A's clear. The 2D layers are stacked before the
/// priority decides anything: A is above B, so B's pixel is gone and what
/// remains is A's, at A's priority (under the 3D layer). Inferred from Virtua
/// Cop 2's stage select (text is plane A with the bit clear, the city plane B
/// with it set, drawn text in front of the city) and Last Bronx's character
/// select (plane B's high-priority block over plane A's wallpaper, where the
/// game shows the 3D fighter in front of the wallpaper); docs/hw/tilemap.md,
/// section 3.
fn a_hides_b(b_high: bool, a_high: bool) -> bool {
    b_high && !a_high
}

/// The key of the tile pattern at cell (`cx`, `cy`) of `map` as regions
/// name it ([`crate::regions::BLANK`] for a blank tile), and the entry's
/// priority bit.
pub fn cell_key(tiles: &[u8], palette: &[u8], map: usize, cx: usize, cy: usize) -> (u64, bool) {
    let entry = rd16(tiles, (map & 3) * 0x2000 + ((cy & 63) * 64 + (cx & 63)) * 2) as usize;
    let key = tile_info(tiles, palette, entry & 0x7fff).map_or(crate::regions::BLANK, |t| t.key);
    (key, entry & 0x8000 != 0)
}

/// Whether tile map `map` is enabled in this frame.
pub fn map_enabled(tiles: &[u8], map: usize) -> bool {
    rd16(tiles, VSCROLL + 2 * (map & 3)) & 0x8000 == 0
}

/// Match a pack's regions (docs/texture-packs.md, "Regions") against the
/// four tile maps of a frame: each cell's tile pattern key (the one packs
/// use, so a region's layout is made of the keys `tile_<key>.png` has),
/// searched anywhere in each enabled map, wrapping at its edges. Per map
/// cell, the slice of a region's image to draw there. Scrolling never
/// matters: the maps are searched, not the screen.
pub fn match_regions(tiles: &[u8], palette: &[u8], set: &RegionSet) -> RegionGrid {
    if set.is_empty() {
        return RegionGrid::empty(0);
    }
    let mut memo: HashMap<usize, u64> = HashMap::new();
    let mut keys: [Vec<u64>; 4] = std::array::from_fn(|_| vec![crate::regions::BLANK; 4096]);
    let mut prio: [Vec<bool>; 4] = std::array::from_fn(|_| vec![false; 4096]);
    let enabled: [bool; 4] = std::array::from_fn(|m| rd16(tiles, VSCROLL + 2 * m) & 0x8000 == 0);
    for map in (0..4).filter(|&m| enabled[m]) {
        for i in 0..4096 {
            let entry = rd16(tiles, map * 0x2000 + i * 2) as usize;
            prio[map][i] = entry & 0x8000 != 0;
            keys[map][i] = *memo
                .entry(entry & 0x7fff)
                .or_insert_with(|| tile_info(tiles, palette, entry & 0x7fff).map_or(crate::regions::BLANK, |t| t.key));
        }
    }
    crate::regions::match_layout(set, &keys, &prio, enabled)
}

/// Which map of `plane` (0 = A, 1 = B) covers screen pixel (x, y), and
/// whose scroll registers apply. The plane mode is in bits 14-13 of the
/// first map's VSCROLL: 0 = per-cell window mask, 1 = top/bottom split,
/// 2-3 = left/right split, with the split point per line taken from the
/// line-scroll table when enabled (split modes use the first map's scroll).
fn map_for(tiles: &[u8], plane: usize, x: usize, y: usize) -> (usize, usize) {
    let first = plane * 2;
    let vs = rd16(tiles, VSCROLL + 2 * first);
    match (vs >> 13) & 3 {
        0 => {
            let word = rd16(tiles, MASK[plane] + y * 8 + (x / 128) * 2);
            let m = first + ((word >> (15 - (x / 8) % 16)) & 1) as usize;
            (m, m)
        }
        1 => {
            let neg = 0u16.wrapping_sub(vs);
            let first_on_top = neg & 0x200 != 0;
            let m = if (y < (neg & 0x1ff) as usize) == first_on_top { first } else { first + 1 };
            (m, first)
        }
        _ => {
            let hs = hscroll(tiles, first, y);
            let first_on_left = hs & 0x200 != 0;
            let m = if (x < (hs & 0x1ff) as usize) == first_on_left { first } else { first + 1 };
            (m, first)
        }
    }
}

/// Where HUD (high-priority tile) elements go when the view is wider than
/// the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hud {
    /// Keep the HUD in the middle, where the game drew it.
    Center,
    /// Move each HUD element towards the edge it sits nearest.
    Edges,
    /// What [`frame_view`] makes of either for a page: as `Center`, but what
    /// is flat at the page's edges is part of it, not a cover that goes on.
    /// With `black` sides where the backdrop colour would glare. Not a
    /// setting.
    Page { black: bool },
}

/// How a game frame (`WIDTH` x `HEIGHT` game pixels) maps to the output
/// image: a scale, extra game pixels on each side for wider aspect ratios,
/// and HUD placement. An enhancement: the hardware only has the native view.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub width: usize,
    pub height: usize,
    /// Output pixels per game pixel, horizontally and vertically.
    pub sx: f32,
    pub sy: f32,
    /// Game pixels added on each side of the original 496.
    pub pad: f32,
    pub hud: Hud,
    /// 3D windows holding HUD elements (bit n = window n), placed like
    /// the tile HUD: each polygon by the third of the screen it is in.
    pub hud_windows: u32,
    /// 3D windows holding HUD parts among other 3D (bit n = window n): a
    /// polygon moves with the 2D HUD element (`HudLayout`) whose box
    /// contains its centre, and stays put if none does. Bit
    /// [`LONE_POLY_WINDOWS`] stands for every window after the first that
    /// holds one polygon and covers the whole screen, wherever the game
    /// numbers it. Bit [`LONE_BOXED_POLY_WINDOWS`] stands for every window
    /// after the first that holds one polygon, clipped or not. Bit [`SCREEN_POLYS`] moves, as one group by the third of
    /// the screen it is in, the flat polygons the game draws at depth 0
    /// (a mini map), in any window.
    pub hud_element_windows: u32,
    /// A line no 2D HUD element crosses, as (game pixel column, rows above
    /// game pixel y it holds for); (0, 0): none. Cells
    /// on either side of it never join, however close ([`SPLIT`]).
    pub hud_split: (usize, usize),
    /// Depths at which the game draws HUD models flat to the screen, in any
    /// window (`romset::hud_depth` entries; 0: none): see
    /// [`HudLayout::anchor`].
    pub hud_depths: [u32; romset::HUD_DEPTHS],
    /// The game's own sky panorama, from its ROM or RAM, for the sides of a wide
    /// view (`crate::sky`); None: the sides repeat the map. Not part of the
    /// picture's geometry.
    pub sky: Option<&'static crate::sky::SkySource>,
    /// Art drawn beside the game's own border in a wide view
    /// (`crate::panels`), over whatever is there.
    pub panels: Option<&'static crate::panels::SidePanels>,
    /// The rows of a scrolled tile map that is passing scroll zero
    /// ([`PanTracker`]); none for a frame drawn on its own.
    pub pan: Pan,
    /// The lines of the HUD that are sliding across
    /// ([`PanTracker::slides`]); none for a frame drawn on its own.
    pub slides: Slides,
    /// The board lifts its finished frame by a black pedestal
    /// (`Model2Bus::black_level() > 0`, the original Model 2): tile colours
    /// then go through the colour tables' tile column ([`TileTable`]). Not
    /// part of the picture's geometry; false for a capture, which carries
    /// no lift.
    pub black_lift: bool,
}

/// The bit of [`View::hud_element_windows`] (window number 31, which no
/// game reaches) that selects the windows made of one full-screen polygon.
pub const LONE_POLY_WINDOWS: usize = 31;

/// The bit of [`View::hud_element_windows`] (30, as above) that selects the
/// flat (untextured) polygons at sort depth exactly 0, which a game draws
/// as screen-space HUD art (`daytona`'s mini map): see [`HudLayout::anchor`].
pub const SCREEN_POLYS: usize = 30;

/// The bit of [`View::hud_element_windows`] (29) that selects every window
/// after the first that holds exactly one polygon, whatever its clip box
/// (`overrev`'s needle, in a box over its dial). [`LONE_POLY_WINDOWS`] asks
/// the polygon to cover the whole screen, which leaves a clipped one (a
/// mirror's frame) in place.
pub const LONE_BOXED_POLY_WINDOWS: usize = 29;

/// The bit of [`View::hud_element_windows`] (28) that makes the 2D HUD's
/// elements finer in the vertical: cells join an element only when they are
/// at most one cell apart up or down (two across, as always), not two. A HUD
/// whose frame is drawn in pieces a few pixels apart (`daytona`'s radar
/// corners under the POSITION box) then moves as separate elements, each by
/// its own third, instead of the pieces riding with the text above them.
pub const FINE_ROWS: usize = 28;

/// The bit of [`View::hud_element_windows`] (27) that carries a flat page's
/// plain edges on to the sides ([`fill_flat_sides`]).
pub const FLAT_SIDES: usize = 27;

/// An entry of a game's element list at or above this is not a window
/// number: it is `SPLIT` plus `y << 10 | x`, a column x and a height y in
/// game pixels ([`View::hud_split`]): a line the 2D HUD's elements never
/// cross, in the rows above y. A game whose HUD draws two pieces a cell or
/// two apart that belong to different edges (`daytona`'s speed gauge and its
/// POSITION box) names the column between them, and keeps to the band of
/// rows they are in so text elsewhere on the screen is not cut.
pub const SPLIT: usize = romset::HUD_SPLIT;

impl View {
    /// The hardware's own 496x384.
    pub fn native() -> Self {
        View {
            width: WIDTH,
            height: HEIGHT,
            sx: 1.0,
            sy: 1.0,
            pad: 0.0,
            hud: Hud::Center,
            hud_windows: 0,
            hud_element_windows: 0,
            hud_split: (0, 0),
            hud_depths: [0; romset::HUD_DEPTHS],
            sky: None,
            panels: None,
            pan: Pan::default(),
            slides: Slides::default(),
            black_lift: false,
        }
    }

    /// An output `height` pixels tall with display aspect `aspect` (e.g.
    /// 16/9). The original frame fills a 4:3 display, so its pixels are
    /// slightly wider than tall; wider aspects add game area at the sides.
    pub fn new(height: usize, aspect: f32, hud: Hud) -> Self {
        let sy = height as f32 / HEIGHT as f32;
        let sx = sy * (4.0 / 3.0) / (WIDTH as f32 / HEIGHT as f32);
        let width = (height as f32 * aspect).round() as usize;
        let pad = ((width as f32 / sx - WIDTH as f32) / 2.0).max(0.0);
        View {
            width,
            height,
            sx,
            sy,
            pad,
            hud,
            hud_windows: 0,
            hud_element_windows: 0,
            hud_split: (0, 0),
            hud_depths: [0; romset::HUD_DEPTHS],
            sky: None,
            panels: None,
            pan: Pan::default(),
            slides: Slides::default(),
            black_lift: false,
        }
    }

    /// Whether there is anything at the sides to decide about: at 4:3 the
    /// width rounded to whole pixels can leave a fraction of a game pixel.
    pub fn is_wide(&self) -> bool {
        self.pad >= 0.5
    }

    /// This view drawn `k` times larger in each direction (`k` x `k`
    /// samples per output pixel), for supersampling: render and compose at
    /// this size, then [`downsample`] by `k`. Everything in game pixels
    /// (checkerboard, HUD placement, padding) stays where it is.
    pub fn supersampled(&self, k: usize) -> View {
        let k = k.max(1);
        View { width: self.width * k, height: self.height * k, sx: self.sx * k as f32, sy: self.sy * k as f32, ..*self }
    }

    /// This view with a game's HUD windows (`romset::Game::hud_windows`
    /// and `hud_element_windows`, as window numbers).
    pub fn with_hud_windows(mut self, thirds: &[usize], element: &[usize]) -> View {
        let mask = |w: &[usize]| w.iter().filter(|&&w| w < SPLIT).fold(0, |m, &w| m | 1 << w);
        (self.hud_windows, self.hud_element_windows) = (mask(thirds), mask(element));
        self.hud_split = element
            .iter()
            .find(|&&w| (SPLIT..romset::HUD_DEPTH).contains(&w))
            .map_or((0, 0), |w| ((w - SPLIT) & 1023, (w - SPLIT) >> 10));
        self.hud_depths = [0; romset::HUD_DEPTHS];
        let depths = element.iter().filter(|&&w| w >= romset::HUD_DEPTH);
        debug_assert!(depths.clone().count() <= romset::HUD_DEPTHS);
        for (slot, &w) in self.hud_depths.iter_mut().zip(depths) {
            *slot = w as u32;
        }
        self
    }

    /// This view for a board that lifts its frame by a black pedestal
    /// (`Model2Bus::black_level() > 0`): tiles go through the tile column.
    pub fn with_black_lift(mut self, lifted: bool) -> View {
        self.black_lift = lifted;
        self
    }

    /// This view with the game's sky panorama (`Machine::sky`).
    pub fn with_sky(mut self, sky: Option<&'static crate::sky::SkySource>) -> View {
        self.sky = sky;
        self
    }

    /// This view with the game's side panels ([`crate::panels`]): its HUD then
    /// stays in the middle, inside its border.
    pub fn with_panels(mut self, panels: Option<&'static crate::panels::SidePanels>) -> View {
        self.panels = panels;
        if panels.is_some() {
            self.hud = Hud::Center;
        }
        self
    }

    /// This view with the frame's panning rows ([`PanTracker::update`]).
    pub fn with_pan(mut self, pan: Pan) -> View {
        self.pan = pan;
        self
    }

    /// This view with the frame's sliding lines ([`PanTracker::slides`]).
    pub fn with_slides(mut self, slides: Slides) -> View {
        self.slides = slides;
        self
    }

    /// Horizontal shift in game pixels for a HUD element centred at game x
    /// `mid`: none when centred, else by the third of the screen it is in.
    pub fn hud_shift(&self, mid: f32) -> f32 {
        if self.hud != Hud::Edges {
            return 0.0;
        }
        match third_of(mid) {
            0 => -self.pad,
            1 => 0.0,
            _ => self.pad,
        }
    }

    /// The HUD layer's column (extended game pixels, fractional) under
    /// the output position `ex` (extended game pixels). The HUD is placed
    /// by whole-pixel shifts (`pad.round()` for a centred element), but the
    /// base layer sits at the exact `pad`: sampling the HUD at `ex` itself
    /// leaves the base showing alone in the sliver of an output pixel or
    /// two at the picture's left edge (a bright line on a 2D screen whose
    /// tiles are all HUD, `vstriker`'s title at 16:9, issue #29). Sampling
    /// it at `ex - (pad - pad.round())` puts a centred element exactly on
    /// the base. (Kept inside the layer, so a cover carried on to the view's
    /// edges leaves no sliver of the scene there.)
    pub fn hud_x(&self, ex: f32) -> f32 {
        (ex - (self.pad - self.pad.round())).clamp(0.0, (WIDTH + (2.0 * self.pad).ceil() as usize) as f32 - 0.01)
    }

    /// Whole game pixels covering `pad`: the columns the base layer gains
    /// at each side.
    pub fn side(&self) -> usize {
        self.pad.ceil() as usize
    }

    /// Game-space x of the left edge of the output (negative when widened).
    pub fn x_min(&self) -> f32 {
        -self.pad
    }

    /// Output coordinates of a game-space point.
    pub fn to_output(&self, x: f32, y: f32) -> (f32, f32) {
        ((x + self.pad) * self.sx, y * self.sy)
    }

    /// Where an output point (pixels from the view's top left) falls in the
    /// game's own 496x384 view, as fractions (0 to 1 across and down); None
    /// outside it, including the area a wide view adds at the sides (a gun
    /// pointed there sees no screen).
    pub fn to_view_fraction(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (gx, gy) = (x / self.sx - self.pad, y / self.sy);
        let (fx, fy) = (gx / WIDTH as f32, gy / HEIGHT as f32);
        ((0.0..1.0).contains(&fx) && (0.0..1.0).contains(&fy)).then_some((fx, fy))
    }
}

/// The black pedestal of a game's colour translation tables, if they have
/// one: the level its tile column (0x40, a component's plain colour) gives
/// component 0 when the column is a straight line from there up to 255 at
/// component 31 (within one step, the same in all three channels), with
/// component 0 itself black. `daytona` builds its tables so, over a
/// pedestal of 100 or 69 by its CABINET setting (TWIN or UPLIGHT, DELUXE):
/// calibration for the cabinet's monitor, which shows the pedestal as
/// black (docs/hw/model2.md, "Colour"). `vcop` and `desert` do too (69,
/// 115.5).
pub fn black_pedestal(palette: &[u8]) -> Option<f32> {
    let at = |ch: usize, c: usize| palette.get(0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2).map(|&v| v as f32);
    let mut found = None;
    for ch in 0..3 {
        let (v0, v1, v31) = (at(ch, 0)?, at(ch, 1)?, at(ch, 31)?);
        if v0 != 0.0 || v31 != 255.0 || v1 <= 1.0 {
            return None;
        }
        let k = (v31 - v1) / 30.0;
        let b = v1 - k;
        if k <= 0.0 || b <= 0.0 || (1..32).any(|c| at(ch, c).is_none_or(|v| (v - (b + k * c as f32)).abs() > 1.0)) {
            return None;
        }
        if found.is_some_and(|f: f32| (f - b).abs() > 1.0) {
            return None;
        }
        found = Some(b);
    }
    found
}

/// Show `pedestal` (0-255) as black: every RGB value `v` becomes `(v -
/// pedestal) * 255 / (255 - pedestal)`, at least 0.
pub fn lift_black(rgb: &mut [u8], pedestal: f32) {
    if pedestal <= 0.0 {
        return;
    }
    let lut: [u8; 256] =
        std::array::from_fn(|v| ((v as f32 - pedestal) * 255.0 / (255.0 - pedestal)).round().clamp(0.0, 255.0) as u8);
    for v in rgb {
        *v = lut[*v as usize];
    }
}

/// Rows (5-bit component values) of the colour translation tables
/// [`solid_floor`] fits: the third to the twentieth, in each channel. Rows
/// 0 to 2 and those above hold what a game keeps there besides its ramp
/// (`vf2` has ramp data only in rows 1-27, `lastbrnx` in its even rows), so
/// they are not asked to fit.
const FLOOR_ROWS: std::ops::RangeInclusive<usize> = 3..=20;
/// The luma columns [`solid_floor`] fits: 1 to 40 (a column is a polygon's
/// `luma / 4`, 0-63; `vf2` is a clean ramp to 47, `doa` to 63).
const FLOOR_LUMAS: std::ops::RangeInclusive<usize> = 1..=40;

/// The floor under the 3D layer's colours, per channel, if the game's
/// translation tables (`raster::Sources::translate`: component `c`, luma
/// column `l`) are a clean ramp over it, else None.
///
/// A game that calibrates its tables for a monitor which shows a floor as
/// black builds them as `v = p + k * c * l` (`vf2` and `fvipers`: `p` 63.5,
/// `k` 0.2246, to 255 where it clips, within one level; the same in all
/// three channels but for `fvipers`, whose floors are 63.5, 59 and 54).
/// The test: over [`FLOOR_ROWS`] and [`FLOOR_LUMAS`] the entries below 250
/// (the rest clip) fit a straight line in `c * l`, none off it by more than
/// 2; `k` is positive; the intercept `p` is 16 to 128 (below that there is
/// nothing worth taking off: `doa`'s tables start at 0); and the three
/// channels' floors are within 16 of each other. Anything else (a gamma
/// curve: `srallyc`, `stcc`, `topskatr`; rows that are not all a ramp:
/// `doa`, `lastbrnx`; empty tables) is None: the tables are drawn as they
/// are. That a floor is what the board's monitor shows as black is
/// *unconfirmed* (docs/hw/model2.md, "Colour").
pub fn solid_floor(palette: &[u8]) -> Option<[f32; 3]> {
    let at = |ch: usize, c: usize, l: usize| palette.get(0x1_0000 + ch * 0x4000 + (c * 256 + l) * 2).map(|&v| v as f64);
    let mut floors = [0f32; 3];
    for (ch, floor) in floors.iter_mut().enumerate() {
        let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0f64, 0f64, 0f64, 0f64, 0f64);
        for c in FLOOR_ROWS {
            for l in FLOOR_LUMAS {
                let v = at(ch, c, l)?;
                if v < 250.0 {
                    let x = (c * l) as f64;
                    n += 1.0;
                    sx += x;
                    sy += v;
                    sxx += x * x;
                    sxy += x * v;
                }
            }
        }
        let d = n * sxx - sx * sx;
        if n < 400.0 || d <= 0.0 {
            return None;
        }
        let k = (n * sxy - sx * sy) / d;
        let p = (sy - k * sx) / n;
        if k <= 0.0 || !(16.0..=128.0).contains(&p) {
            return None;
        }
        for c in FLOOR_ROWS {
            for l in FLOOR_LUMAS {
                let v = at(ch, c, l)?;
                if v < 250.0 && (v - (p + k * (c * l) as f64)).abs() > 2.0 {
                    return None;
                }
            }
        }
        *floor = p as f32;
    }
    let (lo, hi) = floors.iter().fold((f32::MAX, 0f32), |(lo, hi), &f| (lo.min(f), hi.max(f)));
    (hi - lo <= 16.0).then_some(floors)
}

/// The floor under a game's tile column (column 0x40, its colour for each
/// component), if that is a clean straight line: the line through
/// components 1-31 at component 0, the same in the three channels to within
/// a level and with every entry within a level of it, else None. Found in `vf2` and
/// `fvipers` (63.4), `doa` (63.6), `topskatr` (39.3) and `lastbrnx` (11.4);
/// `srallyc` and `stcc` have a curve. reModel draws tiles from the
/// palette's own 5-bit values, which carry no floor, so this only reports
/// what the tables sit on; [`solid_floor`] is what is taken off.
pub fn tile_floor(palette: &[u8]) -> Option<f32> {
    let at = |ch: usize, c: usize| palette.get(0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2).map(|&v| v as f32);
    let mut found: Option<f32> = None;
    for ch in 0..3 {
        let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for c in 1..32 {
            let (x, v) = (c as f32, at(ch, c)?);
            n += 1.0;
            sx += x;
            sy += v;
            sxx += x * x;
            sxy += x * v;
        }
        let k = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        let p = (sy - k * sx) / n;
        if k <= 0.0 || p <= 0.0 || (1..32).any(|c| (at(ch, c).unwrap_or(0.0) - (p + k * c as f32)).abs() > 1.0) {
            return None;
        }
        if found.is_some_and(|f| (f - p).abs() > 1.0) {
            return None;
        }
        found = Some(p);
    }
    found
}

/// Take `floor` (per channel, 0-255) off the 3D layer's covered pixels:
/// `max(0, v - floor)`, with no stretch at the top (`compose.wgsl` does the
/// same on the premultiplied layer).
pub fn lower_floor(rgb3d: &mut [u8], covered: &[bool], floor: [f32; 3]) {
    if floor == [0.0; 3] {
        return;
    }
    for (px, _) in rgb3d.as_chunks_mut::<3>().0.iter_mut().zip(covered).filter(|(_, &c)| c) {
        for (v, f) in px.iter_mut().zip(floor) {
            *v = (*v as f32 - f).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Frames the translation tables must hold still before [`FloorTracker`]
/// looks for their floor again: half a second at 60 Hz.
pub const FLOOR_SETTLE: u32 = 30;

/// Keeps the 3D floor steady while a game rewrites its tables. A fade
/// (`srallyc` to white, a flash) writes the tables every frame, and their
/// shape then passes through states that are no clean ramp: a floor decided
/// frame by frame would come and go. So the floor is decided on the first
/// frame seen (a loaded state, a window opening), kept while the tables
/// (the three channel tables, 0x1_0000-0x1_C000) change, and decided again
/// once they have held still for [`FLOOR_SETTLE`] frames. The renderer's,
/// not the machine's: rendering only.
#[derive(Clone, Debug, Default)]
pub struct FloorTracker {
    seen: Vec<u8>,
    still: u32,
    started: bool,
    floor: [f32; 3],
}

impl FloorTracker {
    /// The floor for a frame drawn from `palette`.
    pub fn update(&mut self, palette: &[u8]) -> [f32; 3] {
        let tables = palette.get(0x1_0000..0x1_c000).unwrap_or(&[]);
        if !self.started {
            self.started = true;
            self.seen = tables.to_vec();
            self.still = 0;
            self.floor = solid_floor(palette).unwrap_or([0.0; 3]);
        } else if self.seen != tables {
            self.seen.clear();
            self.seen.extend_from_slice(tables);
            self.still = 0;
        } else if self.still < FLOOR_SETTLE {
            self.still += 1;
            if self.still == FLOOR_SETTLE {
                self.floor = solid_floor(palette).unwrap_or([0.0; 3]);
            }
        }
        self.floor
    }
}

/// Average RGB pixels in `k` x `k` blocks: a `w` x `h` image to
/// `w / k` x `h / k` (the second half of supersampling, see
/// [`View::supersampled`]). Blocks average the stored values, as a GPU's
/// multisample resolve does.
pub fn downsample(rgb: &[u8], w: usize, h: usize, k: usize) -> Vec<u8> {
    if k <= 1 {
        return rgb.to_vec();
    }
    let (ow, oh) = (w / k, h / k);
    let mut out = vec![0u8; ow * oh * 3];
    let n = (k * k) as u32;
    for oy in 0..oh {
        for ox in 0..ow {
            let mut sum = [0u32; 3];
            for sy in 0..k {
                let row = ((oy * k + sy) * w + ox * k) * 3;
                for sx in 0..k {
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += rgb[row + sx * 3 + c] as u32;
                    }
                }
            }
            for (c, s) in sum.iter().enumerate() {
                out[(oy * ow + ox) * 3 + c] = ((s + n / 2) / n) as u8;
            }
        }
    }
    out
}

/// Compose a frame at native resolution (see `compose`).
pub fn render_frame(tiles: &[u8], palette: &[u8], layer3d: Option<(&[u8], &[bool])>) -> Vec<u8> {
    compose(tiles, palette, layer3d, &View::native())
}

/// Compose a frame, back to front: backdrop; low-priority tiles (plane B
/// opaque, then A); the 3D layer (already at the view's size) where it has
/// coverage; then high-priority tiles (B, then A; plane B's high-priority
/// pixel is dropped where plane A's low-priority one is opaque, see
/// `a_hides_b`). Tiles are scaled with
/// nearest-neighbour sampling. With nothing drawn in 3D the frame is a 2D
/// screen and is pillarboxed in a wide view.
pub fn compose(tiles: &[u8], palette: &[u8], layer3d: Option<(&[u8], &[bool])>, view: &View) -> Vec<u8> {
    compose_impl(tiles, palette, layer3d, view, None)
}

/// `compose`, reporting the tile patterns on screen to `hooks` and drawing
/// the replacements it returns, sampled at output resolution.
pub fn compose_enhanced(
    tiles: &[u8],
    palette: &[u8],
    layer3d: Option<(&[u8], &[bool])>,
    view: &View,
    hooks: &mut dyn Enhance,
) -> Vec<u8> {
    compose_impl(tiles, palette, layer3d, view, Some(hooks))
}

/// A tile pixel for the enhanced compose: map entry (with the priority
/// bit), position in the tile, and the replacement (index into the
/// frame's list, NONE for the original pattern).
#[derive(Clone, Copy)]
struct Hit {
    entry: u16,
    row: u8,
    col: u8,
    rep: u16,
}

const NONE: u16 = u16::MAX;

/// Pattern and colours of map entry `entry` (tile and bank), or None for a
/// blank tile (all pen 0), which is not worth replacing.
fn tile_info(tiles: &[u8], palette: &[u8], entry: usize) -> Option<TileInfo> {
    let mut pens = [0u8; 64];
    for (i, p) in pens.iter_mut().enumerate() {
        *p = pen(tiles, entry, i / 8, i % 8);
    }
    if pens.iter().all(|&p| p == 0) {
        return None;
    }
    let base = (entry & 0x7f80) >> 3;
    let colours = std::array::from_fn(|p| rd16(palette, ((base | p) & 0xfff) * 2) & 0x7fff);
    let mut f = Fnv::default();
    f.bytes(&pens);
    let mut used = [false; 16];
    for &p in &pens {
        used[p as usize] = true;
    }
    for p in (0..16).filter(|&p| used[p]) {
        f.byte(p as u8);
        f.bytes(&colours[p].to_le_bytes());
    }
    Some(TileInfo { key: f.0, tile: (entry & 0x3fff) as u16, bank: (base >> 4) as u16, pens, colours })
}

/// Where a game pixel's tile pattern came from ([`tile_pixels`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileHit {
    /// Index into [`TilePixels::infos`], or `u32::MAX` for none (no tile,
    /// or a blank pattern).
    pub info: u32,
    /// Row and column within the 8x8 pattern.
    pub row: u8,
    pub col: u8,
}

impl TileHit {
    pub const NONE: TileHit = TileHit { info: u32::MAX, row: 0, col: 0 };
}

/// The tile patterns on screen and which one shows at each game pixel,
/// for tools that identify what draws where (`remodel texmap`): the same
/// choice [`compose`] makes, in its two layers.
pub struct TilePixels {
    /// Distinct non-blank patterns (the keys texture packs use).
    pub infos: Vec<TileInfo>,
    /// WIDTH x HEIGHT: the high-priority tile pixel (HUD, drawn over the
    /// 3D layer), where one is opaque.
    pub high: Vec<TileHit>,
    /// WIDTH x HEIGHT: the low-priority one that shows under the 3D layer
    /// (plane A over plane B; B is opaque, so pen 0 of a B tile counts).
    pub low: Vec<TileHit>,
}

/// Which tile pattern shows at every game pixel, in the high and low
/// priority layers.
pub fn tile_pixels(tiles: &[u8], palette: &[u8]) -> TilePixels {
    let mut infos: Vec<TileInfo> = Vec::new();
    let mut by_entry: std::collections::HashMap<usize, u32> = std::collections::HashMap::new();
    let mut high = vec![TileHit::NONE; WIDTH * HEIGHT];
    let mut low = vec![TileHit::NONE; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // Plane B's high-priority pixel, and plane A's low one (see `a_hides_b`).
            let mut b_high = false;
            let mut a_low: Option<TileHit> = None;
            for (plane, opaque) in [(1, true), (0, false)] {
                let (map, scroll) = map_for(tiles, plane, x, y);
                let Some((entry, row, col)) = locate(tiles, map, scroll, x, y) else { continue };
                let p = pen(tiles, entry, row, col);
                if p == 0 && !opaque {
                    continue;
                }
                let key = entry & 0x7fff;
                let info = *by_entry.entry(key).or_insert_with(|| match tile_info(tiles, palette, key) {
                    Some(t) => {
                        infos.push(t);
                        infos.len() as u32 - 1
                    }
                    None => u32::MAX,
                });
                let hit = TileHit { info, row: row as u8, col: col as u8 };
                if entry & 0x8000 != 0 {
                    if p != 0 {
                        high[y * WIDTH + x] = hit;
                        if plane == 1 {
                            b_high = true;
                        }
                    }
                } else {
                    low[y * WIDTH + x] = hit;
                    if plane == 0 {
                        a_low = Some(hit);
                    }
                }
            }
            if b_high && a_low.is_some() {
                high[y * WIDTH + x] = TileHit::NONE;
            }
        }
    }
    TilePixels { infos, high, low }
}

/// Per game pixel: the base layer (backdrop and low-priority tiles), the
/// HUD (high-priority tiles, None where transparent) and, when `enhanced`,
/// the tile hits of plane B then A.
#[allow(clippy::type_complexity)]
fn tile_planes(
    tiles: &[u8],
    palette: &[u8],
    lifted: bool,
    enhanced: bool,
    regions: Option<(&RegionGrid, &RegionSet)>,
) -> (Vec<[u8; 3]>, Vec<Option<[u8; 3]>>, Vec<[Option<Hit>; 2]>, Vec<Arc<Rgba>>) {
    let tt = TileTable::of(palette, lifted);
    let mut region_reps: Vec<Arc<Rgba>> = Vec::new();
    let mut slice_rep: HashMap<u32, u16> = HashMap::new();
    let mut hits: Vec<[Option<Hit>; 2]> = if enhanced { vec![[None; 2]; WIDTH * HEIGHT] } else { Vec::new() };
    let backdrop = tt.rgb(rd16(palette, 0));
    let mut base = vec![[0u8; 3]; WIDTH * HEIGHT];
    let mut hud = vec![None; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut samples = [None; 2];
            for (slot, (plane, opaque)) in [(1, true), (0, false)].into_iter().enumerate() {
                let (map, scroll) = map_for(tiles, plane, x, y);
                samples[slot] = sample(tiles, map, scroll, x, y, opaque);
                if enhanced {
                    hits[y * WIDTH + x][slot] = locate_cell(tiles, map, scroll, x, y).map(|(entry, row, col, cell)| {
                        // A region's slice for this map cell takes the place of the tile's own replacement.
                        let rep = regions
                            .and_then(|(g, set)| g.at(map, cell & 63, cell >> 6).map(|s| (s, set)))
                            .map_or(NONE, |(s, set)| {
                                *slice_rep.entry(s).or_insert_with(|| {
                                    region_reps.push(set.slices[s as usize].image.clone());
                                    (region_reps.len() - 1) as u16
                                })
                            });
                        Hit { entry: entry as u16, row: row as u8, col: col as u8, rep }
                    });
                }
            }
            let mut c = backdrop;
            let mut h = None;
            for s in samples.iter().flatten() {
                if !s.1 {
                    c = tt.rgb(rd16(palette, (s.0 & 0xfff) * 2));
                } else if s.0 & 0xf != 0 {
                    // Plane B's pen 0 stays transparent in the high-priority pass.
                    h = Some(tt.rgb(rd16(palette, (s.0 & 0xfff) * 2)));
                }
            }
            // Plane A's low-priority pixel hides plane B's high-priority one.
            if let (Some(b), Some(a)) = (samples[0], samples[1]) {
                if a_hides_b(b.1, a.1) {
                    h = None;
                }
            }
            base[y * WIDTH + x] = c;
            hud[y * WIDTH + x] = h;
        }
    }
    (base, hud, hits, region_reps)
}

/// The HUD placed element by element in an extended game-space layer
/// `ext_w` pixels wide (the view's width in game pixels). Returns it and
/// `ext_w`.
/// `past`: the sliding pieces' pixels past the screen's sides
/// ([`Shifts::past`]), with their colours from `tt` and `palette`.
fn place_hud(
    hud: &[Option<[u8; 3]>],
    shift: &Shifts,
    view: &View,
    has_3d: bool,
    past: &[slide::Past],
    (tt, palette): (&TileTable, &[u8]),
) -> (Vec<Option<[u8; 3]>>, usize) {
    let ext_w = shift.ext_w;
    let mut hud_ext = vec![None; ext_w * HEIGHT];
    for (pass, y) in shift.passes() {
        for x in (0..WIDTH).filter(|&x| shift.goes_in(pass, x, y)) {
            if let Some(c) = hud[y * WIDTH + x] {
                let ex = x + shift.at(x, y);
                if ex < ext_w {
                    hud_ext[y * ext_w + ex] = Some(c);
                }
            }
        }
    }
    for p in past.iter().filter(|p| p.colour & 0xf != 0) {
        hud_ext[p.at] = hud_ext[p.at].or_else(|| Some(tt.rgb(rd16(palette, p.colour * 2))));
    }
    for (y, ex, x) in cover_sides(hud, shift, view, has_3d) {
        let out = &mut hud_ext[y * ext_w + ex];
        *out = out.or(hud[y * WIDTH + x]);
    }
    if let Some(p) = view.panels.filter(|_| view.is_wide()) {
        p.draw(&mut hud_ext, ext_w, view.pad.round() as usize, WIDTH);
    }
    (hud_ext, ext_w)
}

/// How many pixels in from each side edge a row of a cover has in one
/// colour, and the fewest rows a cover has ([`cover_rows`]).
const COVER_EDGE: usize = 8;
const COVER_ROWS: usize = 8;

/// Which rows of the HUD plane are a cover: a letterbox bar, a card or a
/// fade the game draws over its picture, for 4:3. That is a block of rows
/// opaque from side to side, against the top or the bottom of the frame,
/// with one flat colour in every row at both side edges (rows may differ:
/// a white card with a black foot). A block with artwork at an edge in any
/// row stays as it is, and so does one that ends in a slant (a wipe on
/// its way across): there is no telling how they would go on.
fn cover_rows(hud: &[Option<[u8; 3]>]) -> [bool; HEIGHT] {
    let row = |y: usize| &hud[y * WIDTH..(y + 1) * WIDTH];
    let opaque = |y: usize| row(y).iter().all(|c| c.is_some());
    let flat = |y: usize| {
        let r = row(y);
        r[..COVER_EDGE].iter().chain(&r[WIDTH - COVER_EDGE..]).all(|&c| c == r[0])
    };
    let mut cover = [false; HEIGHT];
    for down in [true, false] {
        // Rows counted from the top, or from the bottom.
        let at = |i: usize| if down { i } else { HEIGHT - 1 - i };
        let Some(first) = (0..2).find(|&i| opaque(at(i))) else { continue };
        let count = |i: usize, c: Option<[u8; 3]>| row(at(i)).iter().filter(|&&p| p == c).count();
        let end = (first..HEIGHT).find(|&i| !opaque(at(i))).unwrap_or(HEIGHT);
        let straight = end == HEIGHT || count(end, row(at(end - 1))[0]) < WIDTH / 8;
        if end - first >= COVER_ROWS && straight && (first..end).all(|i| flat(at(i))) {
            // The frame's outermost row, open at its ends only (`manxtt`'s
            // cards), belongs to the cover too.
            let outer = first == 1 && count(0, row(at(1))[0]) > WIDTH / 2;
            (first - outer as usize..end).for_each(|i| cover[at(i)] = true);
        }
    }
    cover
}

/// Where a wide view carries the frame's covers ([`cover_rows`]) on past
/// the game's side edges: (row, column of the extended HUD layer, game
/// column whose pixel goes there). Placed elements stay in front, and a cover
/// that is itself placed off the middle stays as it is. The HUD's own parts
/// do not move for it, so it is the same with the HUD at the edges or in the
/// middle; but a page is a picture for 4:3 with an end (`bel`'s briefing has a
/// rim, flat at the edges).
fn cover_sides(hud: &[Option<[u8; 3]>], shift: &Shifts, view: &View, has_3d: bool) -> Vec<(usize, usize, usize)> {
    if !has_3d || view.pad <= 0.0 || matches!(view.hud, Hud::Page { .. }) {
        return Vec::new();
    }
    let left = view.pad.round() as usize;
    let ext_w = WIDTH + (2.0 * view.pad).ceil() as usize;
    if let Some(w) = &shift.wipe {
        return w.sides(ext_w).collect();
    }
    let rows = cover_rows(hud);
    let sides = |y: usize| {
        // (The first pixel drawn in the row, from each side: the outermost.)
        let row = &hud[y * WIDTH..(y + 1) * WIDTH];
        let (l, r) = (row.iter().position(|c| c.is_some()), row.iter().rposition(|c| c.is_some()));
        let (l, r) = (l.unwrap_or(0), r.unwrap_or(WIDTH - 1));
        (0..left + l).map(move |ex| (ex, l)).chain((left + r + 1..ext_w).map(move |ex| (ex, r)))
    };
    let centred = |y: usize| [0, WIDTH - 1].iter().all(|&x| shift.at(x, y) == left);
    (0..HEIGHT).filter(|&y| rows[y] && centred(y)).flat_map(|y| sides(y).map(move |(ex, x)| (y, ex, x))).collect()
}

/// Whether the frame is a page whose sides are to be filled from its edges:
/// a game that has them ([`FLAT_SIDES`]), and no scene.
fn flat_page(view: &View, has_3d: bool) -> bool {
    view.hud_element_windows & (1 << FLAT_SIDES) != 0
        && view.is_wide()
        && (!has_3d || matches!(view.hud, Hud::Page { .. }))
}

/// The fewest rows (two tiles) a bar at a page's edge has; anything shorter
/// there is text.
const BAR_ROWS: usize = 16;

/// How many pixels in from the edge a page's row is of one colour.
const FLAT_EDGE: usize = 4;

/// The rows of a page's side (`at(n, y)`: `n` columns in from it): its plain
/// colour, or that of a bar that touches the edge (`topskatr`'s course names).
/// What is neither (a line of text on its way past) counts as the plain
/// colour. None where most of the edge is not plain: a picture.
fn flat_edge(at: impl Fn(usize, usize) -> [u8; 3]) -> Option<Vec<[u8; 3]>> {
    let row = |y: usize| {
        let c = at(0, y);
        (1..FLAT_EDGE).all(|n| at(n, y) == c).then_some(c)
    };
    let rows: Vec<Option<[u8; 3]>> = (0..HEIGHT).map(row).collect();
    let mut counts = HashMap::<[u8; 3], usize>::new();
    rows.iter().flatten().for_each(|&c| *counts.entry(c).or_default() += 1);
    let plain = *counts.iter().max_by_key(|&(c, n)| (*n, *c))?.0;
    let mut out = vec![plain; HEIGHT];
    let mut known = counts[&plain];
    let mut y = 0;
    for run in rows.chunk_by(|a, b| a == b) {
        // (A line along the top or the bottom is the page's outline.)
        let outline = y == 0 || y + run.len() == HEIGHT;
        if let Some(c) = run[0].filter(|&c| c != plain && (run.len() >= BAR_ROWS || outline)) {
            out[y..y + run.len()].fill(c);
            known += run.len();
        }
        y += run.len();
    }
    (known * 4 >= HEIGHT * 3).then_some(out)
}

/// The widest line a page or a panel is outlined with at the screen's side.
const OUTLINE: usize = 4;

/// The width of the outline at a side, from the lengths of the rows' runs of one
/// colour there: a thin line of one width in nearly every row; 0 for none.
fn outline(runs: impl Iterator<Item = usize> + Clone) -> usize {
    (1..=OUTLINE).find(|&n| runs.clone().filter(|&r| r == n).count() * 4 >= HEIGHT * 3).unwrap_or(0)
}

/// What a flat page's sides are filled with, left and right: the rows'
/// colours, and how many columns of the page they start inside its edge (its
/// outline's). None for a side whose edge is a picture, or for no such page.
type FlatSides = [Option<(Vec<[u8; 3]>, usize)>; 2];

fn flat_sides(base: &[[u8; 3]], hud: &[Option<[u8; 3]>], view: &View, has_3d: bool) -> FlatSides {
    if !flat_page(view, has_3d) {
        return [None, None];
    }
    let at = |x: usize, y: usize| hud[y * WIDTH + x].unwrap_or(base[y * WIDTH + x]);
    [false, true].map(|right| {
        let from = |n: usize| if right { WIDTH - 1 - n } else { n };
        let run = |y: usize| (0..=OUTLINE).take_while(|&n| at(from(n), y) == at(from(0), y)).count();
        let inset = outline((0..HEIGHT).map(run));
        flat_edge(|n, y| at(from(inset + n), y)).map(|rows| (rows, inset))
    })
}

/// Carry a flat page's plain edges on to the sides of `wide` (the widened
/// base layer), for the games that have such pages ([`FLAT_SIDES`]). A side
/// whose edge is a picture stays as it is.
fn fill_flat_sides(wide: &mut [[u8; 3]], base: &[[u8; 3]], hud: &[Option<[u8; 3]>], view: &View, has_3d: bool) {
    let side = view.side();
    let w = 2 * side + WIDTH;
    for (right, flat) in [false, true].into_iter().zip(flat_sides(base, hud, view, has_3d)) {
        let Some((rows, inset)) = flat else { continue };
        let cols = if right { side + WIDTH - inset..w } else { 0..side + inset };
        for (row, c) in wide.chunks_exact_mut(w).zip(rows) {
            row[cols.clone()].fill(c);
        }
    }
}

/// The 2D layers of a frame for a compositor that blends them with the 3D
/// layer itself (the GPU): output pixel (ox, oy) is at game row
/// `(oy + 0.5) / sy` and extended column `ex = (ox + 0.5) / sx`; the base
/// layer is at `ex - pad`, `side` columns into it (outside it: `backdrop`
/// when there is 3D, else black), then the 3D layer where drawn, then the
/// HUD at `ex` where opaque.
pub struct Layers2d {
    /// `WIDTH + 2 * side` x HEIGHT RGBA (alpha 255): the game's frame with
    /// `side` columns added at each side (see `widen_base`).
    pub base: Vec<u8>,
    pub side: usize,
    /// `ext_w` x HEIGHT RGBA, alpha 0 where transparent.
    pub hud: Vec<u8>,
    pub ext_w: usize,
    pub backdrop: [u8; 3],
    /// Replaced tile patterns, for a compositor that draws them at output
    /// resolution ([`layers_2d_replaced`]); None: the layers above are the
    /// whole picture.
    pub tiles: Option<Box<TileMap>>,
}

/// What a compositor needs to draw replaced tile patterns at output
/// resolution, as [`compose_enhanced`] does (texture packs, docs/
/// texture-packs.md): per game pixel the tiles of planes B and A, and
/// where the HUD's pixels came from. Inside the frame the base layer is
/// then worked out from `hits` (the sides of a wide view stay
/// [`Layers2d::base`], original patterns), and the HUD at extended column
/// `ex` is the high-priority tile pixel of hit `hud_src[ex]` (none:
/// `u32::MAX`), sampled where in that pixel the output pixel falls.
pub struct TileMap {
    /// Rows of WIDTH pixels, 2 words each (plane B, then A): see
    /// [`HIT_PRESENT`]. The screen's, then those of sliding pieces' pixels
    /// past its sides.
    pub hits: Vec<u32>,
    /// `ext_w` x HEIGHT indexes of the `hits`' pixels.
    pub hud_src: Vec<u32>,
    /// Distinct map entries (tile and colour bank) on screen with a
    /// replacement.
    pub replaced: u32,
    /// The 0x1000 palette entries the hits index, as RGBA8 (red in the
    /// low byte, alpha 255): the original pens' colours.
    pub palette: Vec<u32>,
}

/// `tile_planes` without hits, and several times faster: the plane modes,
/// scroll registers and mask words are read once per line, and pixels are
/// produced in runs that share a map and a tile row. Same results.
fn tile_planes_fast(tiles: &[u8], palette: &[u8], lifted: bool) -> (Vec<[u8; 3]>, Vec<Option<[u8; 3]>>) {
    tile_planes_runs::<false>(tiles, palette, lifted, &mut Vec::new(), &mut |_| NO_CELL, &mut |_, _, _| NO_CELL, None)
}

/// A tile pixel's word in [`TileMap::hits`]: bits 0-11 its palette index
/// (bank and pen), 12-23 the atlas cell of its pattern's replacement
/// ([`NO_CELL`]: none), 24-26 its row and 27-29 its column in the tile,
/// 30 the map entry's priority bit, 31 set where the map is enabled (all
/// clear otherwise).
pub const HIT_PRESENT: u32 = 1 << 31;
pub const HIT_PRIORITY: u32 = 1 << 30;
/// No replacement for a tile pattern (a [`TileMap::hits`] cell).
pub const NO_CELL: u16 = 0xfff;

/// [`tile_planes_fast`], and with `HITS` each pixel's two planes (B, then
/// A) as [`TileMap::hits`] words in `hits`, the cell of each map entry
/// (tile and colour bank) from `cell_of`, asked once per entry.
fn tile_planes_runs<const HITS: bool>(
    tiles: &[u8],
    palette: &[u8],
    lifted: bool,
    hits: &mut Vec<u32>,
    cell_of: &mut dyn FnMut(usize) -> u16,
    region_cell: &mut dyn FnMut(usize, usize, usize) -> u16,
    mut uses: Option<&mut TileUses>,
) -> (Vec<[u8; 3]>, Vec<Option<[u8; 3]>>) {
    let tt = TileTable::of(palette, lifted);
    /// No pixel (transparent or map disabled).
    const NONE: u16 = u16::MAX;
    /// An entry not asked about yet.
    const UNSET: u16 = u16::MAX;
    let mut cells = if HITS {
        hits.clear();
        hits.resize(WIDTH * HEIGHT * 2, 0);
        vec![UNSET; 0x8000]
    } else {
        Vec::new()
    };
    /// Priority bit in a packed pixel (palette index in the low 12 bits).
    const PRIORITY: u16 = 0x8000;
    let pal: Vec<[u8; 3]> = (0..0x1000).map(|i| tt.rgb(rd16(palette, i * 2))).collect();
    let backdrop = tt.rgb(rd16(palette, 0));
    let vscroll: [u16; 4] = std::array::from_fn(|m| rd16(tiles, VSCROLL + 2 * m));
    let mut base = vec![backdrop; WIDTH * HEIGHT];
    let mut hud = vec![None; WIDTH * HEIGHT];
    // Per line, per plane: packed pixels.
    let mut line = [[NONE; WIDTH]; 2];
    for y in 0..HEIGHT {
        for (slot, (plane, opaque)) in [(1usize, true), (0usize, false)].into_iter().enumerate() {
            let first = plane * 2;
            let mode = (vscroll[first] >> 13) & 3;
            // Scroll position of each map this line.
            let scroll: [(usize, usize); 4] =
                std::array::from_fn(|m| (hscroll(tiles, m, y) as usize & 0x1ff, vscroll[m] as usize & 0x1ff));
            // Split modes: (map before, map after, split x, first map first).
            let split = match mode {
                1 => {
                    let neg = 0u16.wrapping_sub(vscroll[first]);
                    let first_on_top = neg & 0x200 != 0;
                    let m = if (y < (neg & 0x1ff) as usize) == first_on_top { first } else { first + 1 };
                    Some((m, m, 0, true))
                }
                2 | 3 => {
                    let hs = hscroll(tiles, first, y);
                    Some((first, first + 1, (hs & 0x1ff) as usize, hs & 0x200 != 0))
                }
                _ => None,
            };
            let out = &mut line[slot];
            let mut x = 0;
            while x < WIDTH {
                // The map at x, and where the choice may change next.
                let (map, sm, limit) = match split {
                    None => {
                        let word = rd16(tiles, MASK[plane] + y * 8 + (x / 128) * 2);
                        let m = first + ((word >> (15 - (x / 8) % 16)) & 1) as usize;
                        (m, m, (x / 8 + 1) * 8)
                    }
                    Some((a, b, at, first_on_left)) => {
                        let before = x < at;
                        let m = if before == first_on_left { a } else { b };
                        (m, first, if before { at } else { WIDTH })
                    }
                };
                let (h, v) = scroll[sm];
                let mx = (x + 512 - h) & 511;
                // The run: up to the end of this tile column or the limit.
                let end = (x + 8 - (mx & 7)).min(limit).min(WIDTH);
                if vscroll[map] & 0x8000 != 0 {
                    out[x..end].fill(NONE);
                    x = end;
                    continue;
                }
                let my = (y + v) & 511;
                let entry = rd16(tiles, map * 0x2000 + ((my / 8) * 64 + mx / 8) * 2) as usize;
                let off = CHAR_BASE + (entry & 0x3fff) * 32 + (my & 7) * 4;
                let w = u32::from_le_bytes([tiles[off], tiles[off + 1], tiles[off + 2], tiles[off + 3]]);
                let colour = ((entry & 0x7f80) >> 3) as u16 | if entry & 0x8000 != 0 { PRIORITY } else { 0 };
                for (i, o) in out[x..end].iter_mut().enumerate() {
                    // Each 16-bit half holds 4 pixels, leftmost in the top nibble.
                    let px = (mx + i) & 7;
                    let half = if px < 4 { w & 0xffff } else { w >> 16 };
                    let p = ((half >> (12 - 4 * (px & 3))) & 0xf) as u16;
                    *o = if p == 0 && !opaque { NONE } else { colour | p };
                }
                if HITS {
                    let e = entry & 0x7fff;
                    if cells[e] == UNSET {
                        cells[e] = cell_of(e);
                    }
                    if let Some(u) = uses.as_deref_mut() {
                        let n = (end - x) as f64;
                        let r = u.entries.entry(e as u16).or_default();
                        r.0 += n;
                        r.1 += n * (x + end) as f64 / 2.0;
                        r.2 += n * y as f64;
                    }
                    // A region's slice of this map cell, else the pattern's own replacement.
                    let rc = region_cell(map, mx / 8, my / 8);
                    let cell = if rc != NO_CELL { rc } else { cells[e] };
                    let word = HIT_PRESENT
                        | if entry & 0x8000 != 0 { HIT_PRIORITY } else { 0 }
                        | ((my & 7) as u32) << 24
                        | (cell as u32) << 12
                        | ((entry & 0x7f80) >> 3) as u32;
                    for (i, h) in (x..end).enumerate() {
                        let px = (mx + i) & 7;
                        let half = if px < 4 { w & 0xffff } else { w >> 16 };
                        let p = (half >> (12 - 4 * (px & 3))) & 0xf;
                        hits[(y * WIDTH + h) * 2 + slot] = word | (px as u32) << 27 | p;
                    }
                }
                x = end;
            }
        }
        let row = y * WIDTH;
        for x in 0..WIDTH {
            let (sb, sa) = (line[0][x], line[1][x]);
            for s in [sb, sa] {
                if s == NONE {
                    continue;
                }
                if s & PRIORITY == 0 {
                    base[row + x] = pal[(s & 0xfff) as usize];
                } else if s & 0xf != 0 {
                    // Plane B's pen 0 stays transparent in the high-priority pass.
                    hud[row + x] = Some(pal[(s & 0xfff) as usize]);
                }
            }
            // Plane A's low-priority pixel hides plane B's high-priority one.
            if sb != NONE && sa != NONE && a_hides_b(sb & PRIORITY != 0, sa & PRIORITY != 0) {
                hud[row + x] = None;
            }
        }
    }
    (base, hud)
}

/// `base` (WIDTH x HEIGHT) widened by `side` game pixels at each side, for
/// wide views. With 3D on screen, rows where plane B's map is scrolled
/// carry its low-priority tiles on past the frame's edges, round the
/// 512-pixel map as scrolling would: games that pan a backdrop there keep
/// it a whole map wide (doa's skies stream new columns in ahead of the
/// scroll), so the first 16 columns beyond the frame are the game's own
/// and the rest repeat the map. Unscrolled rows don't: there plane B is a
/// page laid out for the frame (select screens' titles and text), which
/// would repeat at the sides. Every 3D backdrop seen on plane B (doa,
/// fvipers, vstriker, waverunr) has a non-zero vertical scroll; `skisuprg`'s
/// and `dynabb97`'s pass zero in both directions, for a frame, as they pan,
/// and `pan` holds those rows. Which map
/// covers a side pixel (window mask, split) is taken from the frame's
/// nearest column. Elsewhere the sides are the backdrop, or black on a 2D
/// screen (pillarboxed) and beside a page ([`Hud::Page`]). `hud_3d`: the
/// view's HUD mode when the frame draws any 3D, else None.
fn widen_base(
    tiles: &[u8],
    palette: &[u8],
    lifted: bool,
    base: &[[u8; 3]],
    side: usize,
    hud_3d: Option<Hud>,
    (sky, pan): (Option<&crate::sky::SkySource>, &Pan),
) -> Vec<[u8; 3]> {
    let has_3d = hud_3d.is_some();
    let tt = TileTable::of(palette, lifted);
    let w = WIDTH + 2 * side;
    let backdrop = tt.rgb(rd16(palette, 0));
    let mut out =
        vec![if hud_3d.is_some_and(|h| h != (Hud::Page { black: true })) { backdrop } else { [0; 3] }; w * HEIGHT];
    // The game's own panorama (`crate::sky`), where the map holds it: the
    // sides continue it instead of repeating the stale map.
    let located = if has_3d && side > 0 { sky.and_then(|s| s.locate(tiles).map(|l| (s.map(), l))) } else { None };
    let mut shifts: Vec<(usize, Option<usize>)> = Vec::new();
    for y in 0..HEIGHT {
        out[y * w + side..y * w + side + WIDTH].copy_from_slice(&base[y * WIDTH..(y + 1) * WIDTH]);
        if !has_3d {
            continue;
        }
        for (range, edge) in [(0..side, 0), (side + WIDTH..w, WIDTH - 1)] {
            let (map, scroll) = map_for(tiles, 1, edge, y);
            let hs = hscroll(tiles, scroll, y) as usize;
            let (h, v) = (hs & 0x1ff, rd16(tiles, VSCROLL + 2 * scroll) as usize & 0x1ff);
            let split = (rd16(tiles, VSCROLL + 2 * scroll) >> 13) & 3 >= 2;
            if !goes_on(tiles, pan, edge, y) {
                continue;
            }
            let my = (y + v) & 511;
            // (Its row there: a tall panorama goes on in the next map. None
            // where it has no such row: that map's scroll is not its own.)
            let row = located.as_ref().and_then(|(m, l)| {
                let r = map.checked_sub(*m)? * 64 + my / 8;
                l.entry(0, 0, r).map(|_| r)
            });
            let own = located.as_ref().filter(|_| row.is_some()).and_then(|(_, l)| {
                let at = shifts.iter().position(|&(k, _)| k == h);
                let shift = match at {
                    Some(i) => shifts[i].1,
                    None => {
                        let s = l.shift(h);
                        shifts.push((h, s));
                        s
                    }
                };
                shift.map(|s| (l, s))
            });
            for i in range {
                let mx = (i + 1024 - side - h) & 511;
                // A left/right split (maps 2 and 3 of waverunr's sky) is one
                // 1024-pixel ring: the map alternates every 512 pixels from
                // the split, as the frame's own pixels have it, so the sides
                // continue into the other map instead of repeating this one.
                let map = if split {
                    let u = i as i64 - side as i64 - h as i64;
                    let left_map = u.div_euclid(512) & 1 != 0;
                    scroll + (left_map != (hs & 0x200 != 0)) as usize
                } else {
                    map
                };
                if split && rd16(tiles, VSCROLL + 2 * map) & 0x8000 != 0 {
                    continue;
                }
                let mut entry = rd16(tiles, map * 0x2000 + ((my / 8) * 64 + mx / 8) * 2) as usize;
                if let Some((l, s)) = own.filter(|_| !split) {
                    let q = (i as i64 - side as i64 - h as i64).div_euclid(8);
                    if let Some(e) = row.and_then(|r| l.entry(s, q, r)) {
                        entry = e as usize;
                    }
                }
                if entry & 0x8000 == 0 {
                    let p = pen(tiles, entry, my & 7, mx & 7) as usize;
                    out[y * w + i] = tt.rgb(rd16(palette, ((((entry & 0x7f80) >> 3) | p) & 0xfff) * 2));
                }
            }
        }
    }
    out
}

/// The rows of a frame that make its base picture a page ([`frame_view`]).
const PAGE_ROWS: usize = HEIGHT / 2;

/// The share of the sides covered by polygons from which a frame is a 3D
/// scene, whatever tiles are behind it ([`frame_view`]). Over the captured
/// games (every frame of 73 runs) pages rest at 0.35 or less (`motoraid`'s
/// select, as its models turn), scenes in front of a page left behind them at
/// 0.39 or more (`segawski`'s course, with its sky a page).
const SCENE_COVER: f32 = 0.375;

/// The scroll of plane B's tile map at the frame's side edge `edge` (a
/// column) in row `y`, and that map; None where the map is off.
fn edge_scroll(tiles: &[u8], edge: usize, y: usize) -> Option<(usize, (usize, usize))> {
    let (map, scroll) = map_for(tiles, 1, edge, y);
    let h = hscroll(tiles, scroll, y) as usize & 0x1ff;
    let v = rd16(tiles, VSCROLL + 2 * scroll) as usize & 0x1ff;
    (rd16(tiles, VSCROLL + 2 * map) & 0x8000 == 0).then_some((map, (h, v)))
}

/// Whether plane B's map goes on past the frame's side edge `edge` in row
/// `y`: it is scrolled, or `pan` says it is only passing zero.
fn goes_on(tiles: &[u8], pan: &Pan, edge: usize, y: usize) -> bool {
    edge_scroll(tiles, edge, y).is_some_and(|(_, at)| at != (0, 0) || pan.has(edge, y))
}

/// The rows, at each side edge of the frame, of a tile map that was being
/// panned and passes scroll zero in this frame. Zero is where a page is
/// drawn too, so a frame on its own can't tell ([`PanTracker`] does).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pan([[u64; HEIGHT / 64]; 2]);

impl Pan {
    fn has(&self, edge: usize, y: usize) -> bool {
        self.0[(edge > 0) as usize][y / 64] >> (y % 64) & 1 != 0
    }
}

/// How many frames after it was last scrolled a map at scroll zero still
/// counts as passing it (two: a player may leave a frame undrawn). One that
/// stays there is a page.
const PAN_HOLD: u64 = 2;

/// Follows the scroll of plane B's maps from frame to frame, for
/// [`View::pan`]: without it the sides of a wide view blink for the one
/// frame a pan takes to pass zero (`skisuprg`'s world map, `dynabb97`'s team
/// select once a second), and the HUD with them. Only without a split: a
/// split map (two side by side, 1024 pixels) slides a page in and stops at
/// zero (`rchase2`'s title, `segawski`'s select).
#[derive(Default)]
pub struct PanTracker {
    frame: u64,
    /// Per side edge and row: the last frame it was scrolled in, and its map.
    scrolled: Vec<Option<(u64, u8)>>,
    /// Plane B's two maps as they were.
    maps: Vec<u8>,
    pan: Pan,
    /// The lines that slide, for [`PanTracker::slides`].
    slides: slide::Tracker,
    /// The HUD held while a wipe is on, for the same.
    wipe: wipe::Tracker,
}

impl PanTracker {
    /// The panning rows of game frame `frame`, whose tile RAM is `tiles`.
    /// Drawing a frame again changes nothing; one that doesn't follow the
    /// last (a loaded state) starts afresh.
    pub fn update(&mut self, frame: u64, tiles: &[u8]) -> Pan {
        const MAPS: std::ops::Range<usize> = 0x4000..0x8000;
        if self.frame == frame && !self.maps.is_empty() {
            return self.pan;
        }
        if self.maps.is_empty() || frame < self.frame || frame - self.frame > PAN_HOLD {
            self.scrolled = vec![None; 2 * HEIGHT];
            self.maps = tiles[MAPS].to_vec();
        }
        self.frame = frame;
        self.pan = Pan::default();
        let split = rd16(tiles, VSCROLL + 2 * 2) >> 13 & 3 != 0;
        for (side, edge) in [0, WIDTH - 1].into_iter().enumerate() {
            for y in 0..HEIGHT {
                let was = &mut self.scrolled[side * HEIGHT + y];
                match edge_scroll(tiles, edge, y).filter(|_| !split) {
                    Some((map, (0, 0))) => {
                        // The same picture still: a page drawn since is new.
                        let row = (map - 2) * 0x2000 + y / 8 * 128;
                        let same = self.maps[row..row + 128] == tiles[MAPS][row..row + 128];
                        *was = was.filter(|&(at, m)| frame - at <= PAN_HOLD && m as usize == map && same);
                        self.pan.0[side][y / 64] |= (was.is_some() as u64) << (y % 64);
                    }
                    at => *was = at.map(|(map, _)| (frame, map as u8)),
                }
            }
        }
        self.maps.copy_from_slice(&tiles[MAPS]);
        self.pan
    }

    /// The sliding lines of game frame `frame`, for [`View::slides`]: none
    /// unless `view`, for which it is drawn, has the HUD at the edges.
    pub fn slides(&mut self, frame: u64, tiles: &[u8], palette: &[u8], view: &View) -> Slides {
        if view.hud != Hud::Edges || view.pad <= 0.0 {
            self.slides = Default::default();
            self.wipe = Default::default();
            return Slides::default();
        }
        self.slides.update(frame, tiles, palette, view);
        self.slides.slides.with_held(self.wipe.update(frame, tiles, palette, view))
    }
}

/// How many rows of the frame are a page: the tiles, the HUD plane's too, are
/// drawn right to both side edges there (not the backdrop colour), no
/// tile map goes on past them (`widen_base`), and they are not a cover
/// ([`cover_rows`]: a card or a flash over a scene).
///
/// A cover that fills the frame and has a picture on it is a page all the
/// same, unless there is a scene: a logo card stays up in frames without 3D,
/// with black sides, and its sides must not flash in the one frame the game
/// draws a few polygons behind it (`lastbrnx`'s SEGA logo). See
/// [`picture_card`].
fn page_rows(planes: &Planes, tiles: &[u8], palette: &[u8], view: &View) -> usize {
    let backdrop = TileTable::of(palette, view.black_lift).rgb(rd16(palette, 0));
    let card = picture_card(&planes.hud);
    let cover = if card { [false; HEIGHT] } else { cover_rows(&planes.hud) };
    let at = |y: usize, edge: usize| planes.hud[y * WIDTH + edge].unwrap_or(planes.base[y * WIDTH + edge]);
    (0..HEIGHT)
        .filter(|&y| {
            !cover[y]
                && [0, WIDTH - 1].iter().all(|&edge| at(y, edge) != backdrop && !goes_on(tiles, &view.pan, edge, y))
        })
        .count()
}

/// Whether the HUD plane is one cover from top to bottom with something drawn
/// on it: a logo card, not a flash.
fn picture_card(hud: &[Option<[u8; 3]>]) -> bool {
    cover_rows(hud).iter().all(|&c| c) && hud.as_chunks::<WIDTH>().0.iter().any(|r| r.iter().any(|&c| c != r[0]))
}

/// `view` for one frame: with its HUD centred ([`Hud::Page`]) when the frame is a page, a
/// select or title screen drawn in tiles for 4:3 with nothing at the sides
/// (`segawski`'s, `overrev`'s car select), whose labels and buttons belong
/// to places on it; and with black sides when the backdrop colour there would
/// be bright. `polys` are the frame's, as built. Everything that draws the
/// frame (`HudLayout`, `raster::place`, the 2D layers) takes the view from
/// here, so tiles and polygons agree.
pub fn frame_view(tiles: &[u8], palette: &[u8], polys: &[crate::raster::Poly], view: &View) -> View {
    let planes = || std::sync::Arc::new(Planes::of(tiles, palette, view));
    frame_view_with(tiles, palette, view, planes, || no_scene(polys, view))
}

/// Whether a frame's own polygons leave a wide view's sides to a page: some
/// are drawn, and few at the sides.
pub fn no_scene(polys: &[crate::raster::Poly], view: &View) -> bool {
    !polys.is_empty() && crate::raster::side_cover(polys, view) < SCENE_COVER
}

/// [`frame_view`] with the frame's [`Planes`] from `planes` and
/// [`no_scene`]'s answer from `no_scene`, each asked for only if needed. The
/// answer is to be for the game's own frame, whatever polygons are drawn: an
/// in-between frame or a photo's moved camera must not decide otherwise.
pub fn frame_view_with(
    tiles: &[u8],
    palette: &[u8],
    view: &View,
    planes: impl FnOnce() -> std::sync::Arc<Planes>,
    no_scene: impl FnOnce() -> bool,
) -> View {
    if !view.is_wide() {
        return *view;
    }
    let planes = planes();
    // (A wipe that is still open is no page, however little is left to see.)
    let open = || wipe::Wipe::of(&planes.hud, view).is_some_and(|w| w.is_open());
    if page_rows(&planes, tiles, palette, view) < PAGE_ROWS || !no_scene() || open() {
        return *view;
    }
    let glares = || TileTable::of(palette, view.black_lift).rgb(rd16(palette, 0)).iter().any(|&c| c > PAGE_SIDE_MAX);
    View { hud: Hud::Page { black: glares() || picture_card(&planes.hud) }, ..*view }
}

/// The brightest a channel of the backdrop colour may be for it to stay
/// beside a page: a dim one (`rchase2`'s grey, `motoraid`'s dark red) sits
/// quietly there; the bright blue many games leave in palette entry 0
/// (`daytona`, `desert`, `bel`), never seen at 4:3, does not.
const PAGE_SIDE_MAX: u8 = 0xa0;

/// The map a wide view's side sky comes from and its horizontal scroll, as
/// `widen_base` reads them from the frame's left edge (`remodel run
/// --sky-log`).
#[doc(hidden)]
pub fn sky_scroll(tiles: &[u8]) -> (usize, usize) {
    let (map, scroll) = map_for(tiles, 1, 0, 100);
    (map, hscroll(tiles, scroll, 100) as usize & 0x1ff)
}

/// Pixels where the fast 2D layer path differs from the reference one
/// (`remodel gpu-check` runs this over captured frames).
#[doc(hidden)]
pub fn tile_planes_check(tiles: &[u8], palette: &[u8]) -> usize {
    let (b0, h0, _, _) = tile_planes(tiles, palette, false, false, None);
    let (b1, h1) = tile_planes_fast(tiles, palette, false);
    b0.iter().zip(&b1).filter(|(a, b)| a != b).count() + h0.iter().zip(&h1).filter(|(a, b)| a != b).count()
}

/// The 2D layers for `view`. `has_3d`: whether the frame draws any 3D
/// (moves the HUD to the edges and fills the sides with the backdrop).
pub fn layers_2d(tiles: &[u8], palette: &[u8], view: &View, has_3d: bool) -> Layers2d {
    layers_2d_with(&Planes::of(tiles, palette, view), tiles, palette, view, has_3d)
}

/// The two tile layers of a frame before the view's part (what
/// [`layers_2d`] and [`HudLayout`] both start from): the base picture and
/// the high-priority HUD pixels, 496x384. Worked out once for the same
/// `tiles`, `palette`, [`View::black_lift`] and [`View::slides`] by a caller
/// that keeps it.
pub struct Planes {
    base: Vec<[u8; 3]>,
    hud: Vec<Option<[u8; 3]>>,
    /// The sliding pieces, and which of `hud`'s pixels are theirs
    /// (`Slides::mask`).
    slides: Slides,
    slid: Option<std::sync::Arc<Vec<u8>>>,
    /// The HUD's elements, for the view last asked for: the 3D's HUD parts
    /// and the tiles are both placed by them.
    elements: std::sync::Mutex<Option<(ElementsKey, std::sync::Arc<Elements>)>>,
}

/// The HUD's elements ([`hud_elements`]): each one's cells and its shift.
type Elements = Vec<(Vec<usize>, usize)>;

/// What of a view they depend on: `pad`'s bits, [`FINE_ROWS`], the split.
type ElementsKey = (u32, bool, (usize, usize));

impl Planes {
    /// The planes for `view` (of which only [`View::black_lift`] and
    /// [`View::slides`] matter).
    pub fn of(tiles: &[u8], palette: &[u8], view: &View) -> Planes {
        let (base, hud) = tile_planes_fast(tiles, palette, view.black_lift);
        let slid = view.slides.mask(tiles).map(std::sync::Arc::new);
        Planes { base, hud, slides: view.slides, slid, elements: Default::default() }
    }

    fn elements(&self, view: &View) -> std::sync::Arc<Elements> {
        let key = (view.pad.to_bits(), view.hud_element_windows & (1 << FINE_ROWS) != 0, view.hud_split);
        let mut kept = self.elements.lock().unwrap();
        match &*kept {
            Some((k, e)) if *k == key => e.clone(),
            _ => kept.insert((key, elements_of(&self.hud, self.slid.as_ref().map(|m| &m[..]), view).into())).1.clone(),
        }
    }
}

/// [`layers_2d`] from the frame's [`Planes`].
pub fn layers_2d_with(planes: &Planes, tiles: &[u8], palette: &[u8], view: &View, has_3d: bool) -> Layers2d {
    let lifted = view.black_lift;
    let tt = TileTable::of(palette, lifted);
    let (base, hud) = (&planes.base, &planes.hud);
    debug_assert!(planes.slides == view.slides);
    let shift =
        Shifts::new(view, has_3d, || planes.elements(view), planes.slid.clone()).with_sides(base, hud, view, has_3d);
    let (hud_ext, ext_w) = place_hud(hud, &shift, view, has_3d, &shift.past(tiles), (&tt, palette));
    let side = view.side();
    let mut wide = widen_base(tiles, palette, lifted, base, side, has_3d.then_some(view.hud), (view.sky, &view.pan));
    fill_flat_sides(&mut wide, base, hud, view, has_3d);
    Layers2d {
        base: wide.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        side,
        hud: hud_ext.iter().flat_map(|c| c.map_or([0; 4], |c| [c[0], c[1], c[2], 255])).collect(),
        ext_w,
        backdrop: tt.rgb(rd16(palette, 0)),
        tiles: None,
    }
}

/// What a frame's 2D layers drew from the pack, gathered for the diagnostic
/// (`crate::packlog`) by [`layers_2d_replaced_logged`].
#[derive(Default)]
pub struct TileUses {
    /// Per map entry (tile and colour bank) on screen: game pixels and the
    /// sums of their x and y.
    pub entries: HashMap<u16, (f64, f64, f64)>,
    /// Per region of the set, its matches this frame.
    pub region_matches: Vec<u32>,
}

/// Region set plus the resolver from a slice to the compositor cell.
pub type RegionLookup<'a> = (&'a RegionSet, &'a mut dyn FnMut(&Slice) -> Option<u16>);

/// [`layers_2d`] with the tile patterns on screen looked up in a texture
/// pack: `cell` gets each pattern (with its colours; blank ones are
/// skipped) once and returns where the compositor keeps its replacement
/// (below [`NO_CELL`]), or None. With any replaced, the layers carry a
/// [`TileMap`]; otherwise they are exactly [`layers_2d`]'s.
pub fn layers_2d_replaced(
    tiles: &[u8],
    palette: &[u8],
    view: &View,
    has_3d: bool,
    cell: &mut dyn FnMut(&TileInfo) -> Option<u16>,
    regions: Option<RegionLookup<'_>>,
) -> Layers2d {
    layers_2d_replaced_logged(tiles, palette, view, has_3d, cell, regions, None, None)
}

/// [`layers_2d_replaced`] noting in `uses` what it drew. `planes`: the frame's
/// own, if at hand, whose HUD elements then needn't be worked out again.
#[allow(clippy::too_many_arguments)]
pub fn layers_2d_replaced_logged(
    tiles: &[u8],
    palette: &[u8],
    view: &View,
    has_3d: bool,
    cell: &mut dyn FnMut(&TileInfo) -> Option<u16>,
    regions: Option<RegionLookup<'_>>,
    mut uses: Option<&mut TileUses>,
    planes: Option<&Planes>,
) -> Layers2d {
    let lifted = view.black_lift;
    let tt = TileTable::of(palette, lifted);
    let mut hits = Vec::new();
    let mut replaced = 0;
    let mut region_replaced = 0;
    // Regions: matched in map space, then each map cell's slice resolved to
    // the compositor's cell once.
    let mut grid = None;
    let mut slice_cell = None;
    if let Some((set, f)) = regions {
        let g = match_regions(tiles, palette, set);
        if let Some(u) = uses.as_deref_mut() {
            u.region_matches = g.matches.clone();
        }
        if g.any {
            grid = Some((g, set));
            slice_cell = Some(f);
        }
    }
    let mut slice_cache: HashMap<u32, u16> = HashMap::new();
    let mut cells: HashMap<usize, u16> = HashMap::new();
    let mut cell_of = |e: usize| {
        *cells.entry(e).or_insert_with(|| match tile_info(tiles, palette, e).and_then(|info| cell(&info)) {
            Some(c) if c < NO_CELL => {
                replaced += 1;
                c
            }
            _ => NO_CELL,
        })
    };
    let mut region_cell = |map, cx, cy| {
        let (Some((g, set)), Some(f)) = (&grid, slice_cell.as_mut()) else { return NO_CELL };
        let Some(s) = g.at(map, cx, cy) else { return NO_CELL };
        *slice_cache.entry(s).or_insert_with(|| match f(&set.slices[s as usize]) {
            Some(c) if c < NO_CELL => {
                region_replaced += 1;
                c
            }
            _ => NO_CELL,
        })
    };
    let (base, hud) = tile_planes_runs::<true>(tiles, palette, lifted, &mut hits, &mut cell_of, &mut region_cell, uses);
    let slid = match planes {
        Some(p) => p.slid.clone(),
        None => view.slides.mask(tiles).map(std::sync::Arc::new),
    };
    let elements = || match planes {
        // (The HUD plane is of the original patterns here too.)
        Some(p) => p.elements(view),
        None => elements_of(&hud, slid.as_ref().map(|m| &m[..]), view).into(),
    };
    let shift = Shifts::new(view, has_3d, elements, slid.clone()).with_sides(&base, &hud, view, has_3d);
    debug_assert!(planes.is_none_or(|p| p.hud == hud));
    let past = shift.past(tiles);
    let past_cells: Vec<u16> = past
        .iter()
        .map(|p| match region_cell(p.map, p.cell % 64, p.cell / 64) {
            NO_CELL => cell_of(p.entry & 0x7fff),
            c => c,
        })
        .collect();
    replaced += region_replaced;
    let (hud_ext, ext_w) = place_hud(&hud, &shift, view, has_3d, &past, (&tt, palette));
    let side = view.side();
    let mut wide = widen_base(tiles, palette, lifted, &base, side, has_3d.then_some(view.hud), (view.sky, &view.pan));
    fill_flat_sides(&mut wide, &base, &hud, view, has_3d);
    let map = (replaced > 0).then(|| {
        // As `TileLayers::output`: pen-0 pixels are kept too (a replacement
        // may cover them) unless a drawn pixel lands on the same spot.
        let mut hud_src = vec![u32::MAX; ext_w * HEIGHT];
        for (pass, y) in shift.passes() {
            for x in (0..WIDTH).filter(|&x| shift.goes_in(pass, x, y)) {
                let i = y * WIDTH + x;
                let prio = |h: u32| h & (HIT_PRESENT | HIT_PRIORITY) == HIT_PRESENT | HIT_PRIORITY;
                if !prio(hits[i * 2]) && !prio(hits[i * 2 + 1]) {
                    continue;
                }
                let ex = x + shift.at(x, y);
                if ex < ext_w && (hud[i].is_some() || hud_src[y * ext_w + ex] == u32::MAX) {
                    hud_src[y * ext_w + ex] = i as u32;
                }
            }
        }
        for ((p, i), &cell) in slide::past_hits(&past).zip(&past_cells) {
            if i * 2 == hits.len() {
                hits.extend([0, 0]);
                // (Over a screen's own pixel only if there is none.)
                hud_src[p.at] = hud_src[p.at].min(i as u32);
            }
            let word = &mut hits[i * 2 + 1 - p.plane];
            if *word == 0 {
                *word = HIT_PRESENT
                    | HIT_PRIORITY
                    | (p.col as u32) << 27
                    | (p.row as u32) << 24
                    | (cell as u32) << 12
                    | p.colour as u32;
            }
        }
        hits.resize(hits.len().next_multiple_of(WIDTH * 2), 0);
        for (y, ex, x) in cover_sides(&hud, &shift, view, has_3d) {
            let src = &mut hud_src[y * ext_w + ex];
            *src = if *src == u32::MAX { (y * WIDTH + x) as u32 } else { *src };
        }
        let palette = (0..0x1000)
            .map(|i| {
                let c = tt.rgb(rd16(palette, i * 2));
                u32::from_le_bytes([c[0], c[1], c[2], 255])
            })
            .collect();
        Box::new(TileMap { hits, hud_src, replaced, palette })
    });
    Layers2d {
        base: wide.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        side,
        hud: hud_ext.iter().flat_map(|c| c.map_or([0; 4], |c| [c[0], c[1], c[2], 255])).collect(),
        ext_w,
        backdrop: tt.rgb(rd16(palette, 0)),
        tiles: map,
    }
}

fn compose_impl(
    tiles: &[u8],
    palette: &[u8],
    layer3d: Option<(&[u8], &[bool])>,
    view: &View,
    hooks: Option<&mut dyn Enhance>,
) -> Vec<u8> {
    let lifted = view.black_lift;
    let tt = TileTable::of(palette, lifted);
    let enhanced = hooks.is_some();
    let mut hooks = hooks;
    let backdrop = tt.rgb(rd16(palette, 0));
    // The pack's regions (none without `uses regions`): matched once.
    let regions = hooks.as_mut().and_then(|h| h.regions()).and_then(|set| {
        let g = match_regions(tiles, palette, &set);
        g.any.then_some((g, set))
    });
    let (base, hud, mut hits, mut region_reps) = if enhanced {
        tile_planes(tiles, palette, lifted, true, regions.as_ref().map(|(g, s)| (g, &**s)))
    } else {
        let (base, hud) = tile_planes_fast(tiles, palette, lifted);
        (base, hud, Vec::new(), Vec::new())
    };
    let has_3d = layer3d.is_some_and(|(_, cov)| cov.iter().any(|&c| c));
    let slid = view.slides.mask(tiles).map(std::sync::Arc::new);
    let elements = || elements_of(&hud, slid.as_ref().map(|m| &m[..]), view).into();
    let shift = Shifts::new(view, has_3d, elements, slid.clone()).with_sides(&base, &hud, view, has_3d);
    let past = shift.past(tiles);
    let (hud_ext, ext_w) = place_hud(&hud, &shift, view, has_3d, &past, (&tt, palette));

    let side = view.side();
    let mut wide = widen_base(tiles, palette, lifted, &base, side, has_3d.then_some(view.hud), (view.sky, &view.pan));
    fill_flat_sides(&mut wide, &base, &hud, view, has_3d);
    if let Some(hooks) = hooks {
        // The pixels past the sides, as hits after the screen's.
        let mut past_src: Vec<(usize, u32)> = Vec::new();
        for (p, i) in slide::past_hits(&past) {
            if i == hits.len() {
                past_src.push((p.at, i as u32));
                hits.push([None; 2]);
            }
            let slot = &mut hits[i][1 - p.plane];
            if slot.is_some() {
                continue;
            }
            let region = regions.as_ref().and_then(|(g, set)| Some((g.at(p.map, p.cell % 64, p.cell / 64)?, set)));
            let rep = region.map_or(NONE, |(s, set)| {
                region_reps.push(set.slices[s as usize].image.clone());
                (region_reps.len() - 1) as u16
            });
            *slot = Some(Hit { entry: p.entry as u16, row: p.row as u8, col: p.col as u8, rep });
        }
        let tl = TileLayers { tiles, palette, tt, backdrop, hits, reps: region_reps, wide, side, past: past_src };
        return tl.output(hooks, layer3d, view, &hud, &shift, has_3d);
    }
    let wide_w = WIDTH + 2 * side;

    let mut out = vec![0u8; view.width * view.height * 3];
    for oy in 0..view.height {
        let gy = ((oy as f32 + 0.5) / view.sy) as usize;
        if gy >= HEIGHT {
            continue;
        }
        for ox in 0..view.width {
            let o = oy * view.width + ox;
            let ex = (ox as f32 + 0.5) / view.sx;
            let bx = (ex - view.pad).floor() as isize + side as isize;
            let mut c = if (0..wide_w as isize).contains(&bx) {
                wide[gy * wide_w + bx as usize]
            } else if has_3d {
                backdrop
            } else {
                [0, 0, 0]
            };
            if let Some((rgb3d, covered)) = layer3d {
                if covered[o] {
                    c.copy_from_slice(&rgb3d[o * 3..o * 3 + 3]);
                }
            }
            let hx = view.hud_x(ex);
            if let Some(h) = (hx >= 0.0).then(|| hud_ext.get(gy * ext_w + hx as usize).copied().flatten()).flatten() {
                c = h;
            }
            out[o * 3..o * 3 + 3].copy_from_slice(&c);
        }
    }
    out
}

/// The enhanced compose's tile state for one frame.
struct TileLayers<'a> {
    tiles: &'a [u8],
    palette: &'a [u8],
    tt: TileTable,
    backdrop: [u8; 3],
    hits: Vec<[Option<Hit>; 2]>,
    reps: Vec<Arc<Rgba>>,
    /// The base layer with `side` columns added at each side
    /// (`widen_base`); the sides draw from it unreplaced.
    wide: Vec<[u8; 3]>,
    side: usize,
    /// Where the extended HUD layer shows a sliding piece's pixel from past
    /// the screen's sides, and which of `hits` it is (after the screen's).
    past: Vec<(usize, u32)>,
}

impl TileLayers<'_> {
    /// Ask `hooks` about every tile pattern on screen, once each.
    fn resolve(&mut self, hooks: &mut dyn Enhance) {
        let mut seen: HashMap<u16, u16> = HashMap::new();
        for px in self.hits.iter_mut() {
            for hit in px.iter_mut().flatten() {
                let e = hit.entry & 0x7fff;
                // Every pattern on screen is still reported (dumps), but a
                // hit in a region keeps the region's slice.
                let rep = *seen.entry(e).or_insert_with(|| {
                    match tile_info(self.tiles, self.palette, e as usize).and_then(|info| hooks.tile(&info)) {
                        Some(img) if img.width >= 8 && img.height >= 8 => {
                            self.reps.push(img);
                            (self.reps.len() - 1) as u16
                        }
                        _ => NONE,
                    }
                });
                if hit.rep == NONE {
                    hit.rep = rep;
                }
            }
        }
    }

    /// Colour of `hit` at (fx, fy) within its game pixel; None if
    /// transparent. A replacement's alpha decides transparency, except on
    /// the opaque back plane, where the original pen shows through.
    fn colour(&self, hit: Hit, fx: f32, fy: f32, opaque: bool) -> Option<[u8; 3]> {
        if let Some(img) = self.reps.get(hit.rep as usize) {
            let x = (hit.col as f32 + fx) * img.width as f32 / 8.0;
            let y = (hit.row as f32 + fy) * img.height as f32 / 8.0;
            let (c, a) = img.sample(x, y, Address::Clamp, Address::Clamp);
            if a >= 0.5 {
                return Some(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
            if !opaque {
                return None;
            }
        }
        let e = hit.entry as usize;
        let p = pen(self.tiles, e, hit.row as usize, hit.col as usize) as usize;
        if p == 0 && !opaque {
            return None;
        }
        Some(self.tt.rgb(rd16(self.palette, ((((e & 0x7f80) >> 3) | p) & 0xfff) * 2)))
    }

    /// Low-priority tiles over the backdrop at game pixel (x, y).
    fn base(&self, x: usize, y: usize, fx: f32, fy: f32) -> [u8; 3] {
        let mut c = self.backdrop;
        for (slot, hit) in self.hits[y * WIDTH + x].iter().enumerate() {
            if let Some(h) = hit.filter(|h| h.entry & 0x8000 == 0) {
                if let Some(col) = self.colour(h, fx, fy, slot == 0) {
                    c = col;
                }
            }
        }
        c
    }

    /// High-priority tiles at game pixel (x, y); pen 0 is transparent on
    /// both planes.
    /// `i`: the pixel's hits.
    fn hud(&self, i: usize, fx: f32, fy: f32) -> Option<[u8; 3]> {
        let mut c = None;
        let hits = &self.hits[i];
        // Plane A's opaque low-priority pixel hides plane B's high-priority one.
        let a_hides =
            hits[1].filter(|h| h.entry & 0x8000 == 0).is_some_and(|h| self.colour(h, fx, fy, false).is_some());
        for (slot, h) in hits.iter().enumerate() {
            let Some(h) = h.filter(|h| h.entry & 0x8000 != 0) else { continue };
            if slot == 0 && a_hides {
                continue;
            }
            if let Some(col) = self.colour(h, fx, fy, false) {
                c = Some(col);
            }
        }
        c
    }

    /// The output loop of `compose`, sampling every layer at output pixel
    /// centres instead of upscaling game pixels.
    fn output(
        mut self,
        hooks: &mut dyn Enhance,
        layer3d: Option<(&[u8], &[bool])>,
        view: &View,
        hud: &[Option<[u8; 3]>],
        shift: &Shifts,
        has_3d: bool,
    ) -> Vec<u8> {
        let side = self.side;
        let wide_w = WIDTH + 2 * side;
        self.resolve(hooks);
        // Extended HUD layer: the source hit of each placed pixel. Pen-0
        // pixels are kept too (a replacement may cover them) unless a
        // drawn pixel lands on the same spot.
        let ext_w = WIDTH + (2.0 * view.pad).ceil() as usize;
        let mut hud_src = vec![u32::MAX; ext_w * HEIGHT];
        for (pass, y) in shift.passes() {
            for x in (0..WIDTH).filter(|&x| shift.goes_in(pass, x, y)) {
                if !self.hits[y * WIDTH + x].iter().flatten().any(|h| h.entry & 0x8000 != 0) {
                    continue;
                }
                let ex = x + shift.at(x, y);
                if ex < ext_w && (hud[y * WIDTH + x].is_some() || hud_src[y * ext_w + ex] == u32::MAX) {
                    hud_src[y * ext_w + ex] = (y * WIDTH + x) as u32;
                }
            }
        }
        let covers = cover_sides(hud, shift, view, has_3d);
        let covers = covers.iter().map(|&(y, ex, x)| (y * ext_w + ex, (y * WIDTH + x) as u32));
        for (at, i) in self.past.iter().copied().chain(covers) {
            if hud_src[at] == u32::MAX {
                hud_src[at] = i;
            }
        }
        let mut out = vec![0u8; view.width * view.height * 3];
        for oy in 0..view.height {
            let gyf = (oy as f32 + 0.5) / view.sy;
            let gy = gyf as usize;
            if gy >= HEIGHT {
                continue;
            }
            let fy = gyf - gy as f32;
            for ox in 0..view.width {
                let o = oy * view.width + ox;
                let ex = (ox as f32 + 0.5) / view.sx;
                let gx = ex - view.pad;
                let bx = gx.floor() as isize + side as isize;
                let mut c = if gx >= 0.0 && (gx as usize) < WIDTH {
                    self.base(gx as usize, gy, gx - gx.floor(), fy)
                } else if (0..wide_w as isize).contains(&bx) {
                    // The sides: original tile patterns only.
                    self.wide[gy * wide_w + bx as usize]
                } else if has_3d {
                    self.backdrop
                } else {
                    [0, 0, 0]
                };
                if let Some((rgb3d, covered)) = layer3d {
                    if covered[o] {
                        c.copy_from_slice(&rgb3d[o * 3..o * 3 + 3]);
                    }
                }
                let hx = view.hud_x(ex);
                let sx = if hx >= 0.0 {
                    hud_src.get(gy * ext_w + hx as usize).copied().unwrap_or(u32::MAX)
                } else {
                    u32::MAX
                };
                if sx != u32::MAX {
                    if let Some(h) = self.hud(sx as usize, hx - hx.floor(), fy) {
                        c = h;
                    }
                }
                out[o * 3..o * 3 + 3].copy_from_slice(&c);
            }
        }
        out
    }
}

const CELLS_X: usize = WIDTH / 8 + 1;
const CELLS_Y: usize = HEIGHT / 8;

/// The elements of a frame's HUD plane ([`hud_elements`]) without what is
/// placed by itself: the sliding pieces (`slid`, [`Slides::mask`]) and a wipe's
/// panels ([`wipe`]), while which the rest stays where it was.
fn elements_of(hud: &[Option<[u8; 3]>], slid: Option<&[u8]>, view: &View) -> Elements {
    let still = still(hud, slid, &view.slides);
    let Some(wipe) = wipe::Wipe::of(hud, view) else { return hud_elements(&still, view) };
    let mut left = still.into_owned();
    wipe.clear(&mut left);
    let mut elements = hud_elements(&left, view);
    for (members, shift) in &mut elements {
        *shift = view.slides.held().shift(members, view).unwrap_or(*shift);
    }
    elements
}

/// The 2D HUD split into elements: groups of touching 8x8 cells (allowing
/// a one-cell gap so words stay together), each as its cells and its
/// horizontal shift in the extended layer. Edges (only with 3D on screen):
/// an element stays left, moves right by `2 * pad`, or moves by `pad`, by
/// which third of the screen its centre is in.
fn hud_elements(hud: &[Option<[u8; 3]>], view: &View) -> Elements {
    let ink = Ink::of(hud);
    let used: Vec<bool> = ink.masks.iter().map(|&m| m != 0).collect();
    let reach_y = if view.hud_element_windows & (1 << FINE_ROWS) != 0 { 1 } else { 2 };
    // (Clamped to the grid: a split outside the screen must not index past `used`.)
    let split_cell = ((view.hud_split.0 / 8) as i32).min(CELLS_X as i32 - 1);
    let split_rows = ((view.hud_split.1 / 8) as i32).min(CELLS_Y as i32);
    // The split holds in the rows where its column is clear: text that runs
    // across it (a title, "RESULTS", a message under the gauge) is one piece,
    // but only in its own rows; the rest of the split stays, so POSITION does
    // not drop back to the gauge's third while such text is up.
    // A gauge's text that grows (a flashing speed) can reach the column: the
    // split then moves to the nearest column within SPLIT_REACH cells that is
    // clear, so POSITION still parts from it.
    let clear =
        |c: i32| c > 0 && (c as usize) < CELLS_X && (0..split_rows as usize).all(|cy| !used[cy * CELLS_X + c as usize]);
    let split_cell = if split_cell > 0 {
        (0..=SPLIT_REACH).flat_map(|d| [split_cell + d, split_cell - d]).find(|&c| clear(c)).unwrap_or(split_cell)
    } else {
        split_cell
    };
    let crossing: Vec<bool> = (0..CELLS_Y)
        .map(|cy| split_cell > 0 && cy < split_rows as usize && used[cy * CELLS_X + split_cell as usize])
        .collect();
    let cut = |cy: i32, ny: i32, cx: i32, nx: i32| {
        split_cell > 0
            && (cx < split_cell) != (nx < split_cell)
            && cy.max(ny) < split_rows
            && !crossing[cy as usize]
            && !crossing[ny as usize]
    };
    let mut label = vec![usize::MAX; CELLS_X * CELLS_Y];
    let mut pieces: Vec<Vec<usize>> = Vec::new();
    for start in 0..used.len() {
        if !used[start] || label[start] != usize::MAX {
            continue;
        }
        let (mut stack, mut members) = (vec![start], Vec::new());
        label[start] = start;
        while let Some(c) = stack.pop() {
            members.push(c);
            let (cx, cy) = ((c % CELLS_X) as i32, (c / CELLS_X) as i32);
            for dy in -reach_y..=reach_y {
                for dx in -2..=2i32 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= CELLS_X as i32 || ny >= CELLS_Y as i32 {
                        continue;
                    }
                    let n = ny as usize * CELLS_X + nx as usize;
                    if cut(cy, ny, cx, nx) {
                        continue;
                    }
                    if used[n] && label[n] == usize::MAX {
                        label[n] = start;
                        stack.push(n);
                    }
                }
            }
        }
        pieces.push(members);
    }
    let across_split = |cy: i32, ax: i32, bx: i32| {
        split_cell > 0 && cy < split_rows && !crossing[cy as usize] && (ax < split_cell) != (bx < split_cell)
    };
    let (pieces, columns) = join_by_style(&ink, pieces, reach_y == 2, &across_split);
    join_text_lines(&ink, pieces, &columns, split_cell, split_rows, &crossing)
        .into_iter()
        .map(|(members, (lo, hi))| {
            let mid = (lo + hi + 1) * 4; // centre in game pixels
            let offset = third_offset(view, mid as f32);
            (members, offset)
        })
        .collect()
}

/// How far, in cells, a game's HUD split column may move in a frame to find a
/// clear column ([`hud_elements`]).
const SPLIT_REACH: i32 = 3;

/// The most blank cells between two words of one line of text for them to
/// move together (`join_text_lines`). A game slides a line like
/// "CREDIT      0" across the screen with spaces between its words;
/// 3 covers the runs seen (2 or 3) and stays under the 4 cells between a
/// scoreboard digit and a team badge (`dynabb97`), which are two pieces.
const WORD_GAP: i32 = 3;

/// The most blank cells between a tall piece and a word beside it for them
/// to move together (`join_text_lines`): Top Skater's "CREDIT 0" under
/// "INSERT COIN(S)" has 2; `dynabb97`'s team badge and score digits, 4.
const TALL_GAP: i32 = 2;

/// The tallest piece, in cell rows, that counts as text (a line, or a short
/// stack of them). Taller ones (gauges, frames, maps) keep their own third.
const LINE_ROWS: i32 = 3;

/// The most blank cell rows between two pieces, one above the other and
/// overlapping across, for them to count as one column of a table
/// (`join_text_lines`).
const COLUMN_GAP: i32 = 3;

/// The width, in cells, from which a piece counts as across the whole screen.
const FULL_WIDTH_CELLS: i32 = 40;

/// The most blank cells between two words in one style for them to be one
/// line ([`same_line`]): `daytona`'s "CREDIT      0/1" has 6; separate labels
/// of a race's HUD in one style (TIME, POSITION) are 7 or more apart.
const STYLE_GAP: i32 = 6;

/// [`STYLE_GAP`] for a word that a tall piece of another style is beside:
/// enough to tell that it is not that piece's.
const MATE_GAP: i32 = 12;

/// How far (pixels) the tops, and the bottoms, of two words of a line may
/// differ ("TIME IS UP" in `sgt24h`: 1).
const STYLE_EDGE: usize = 2;

/// The share of a word's lit pixels whose colour the other word must have too.
const STYLE_SHARE: f32 = 0.6;

/// How many cells of a word, from its end, are compared with the next one.
const STYLE_CELLS: i32 = 3;

/// Colours ([`Ink`] numbers) with how many pixels have each, by number.
#[derive(Clone, Default)]
struct Colours(Vec<(u32, u32)>);

impl Colours {
    fn has(&self, id: u32) -> bool {
        self.0.binary_search_by_key(&id, |c| c.0).is_ok()
    }

    fn sum(cells: &[&Colours]) -> Colours {
        let mut all: Vec<(u32, u32)> = cells.iter().flat_map(|c| c.0.iter().copied()).collect();
        all.sort_unstable_by_key(|c| c.0);
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            a.1 += if same { b.1 } else { 0 };
            same
        });
        Colours(all)
    }
}

/// A frame's HUD plane as the elements are worked out from it, cell by cell:
/// which pixels are drawn, and their colours, counted for a cell when it is
/// first asked about.
struct Ink<'a> {
    hud: &'a [Option<[u8; 3]>],
    /// Per cell, a bit per pixel drawn, row by row from bit 0.
    masks: Vec<u64>,
    /// Per cell, its colours.
    cells: Vec<std::cell::OnceCell<Colours>>,
    numbers: std::cell::RefCell<Numbers>,
}

impl<'a> Ink<'a> {
    fn of(hud: &'a [Option<[u8; 3]>]) -> Self {
        let mut masks = vec![0u64; CELLS_X * CELLS_Y];
        for (y, row) in hud.as_chunks::<WIDTH>().0.iter().enumerate() {
            for (cx, cell) in row.as_chunks::<8>().0.iter().enumerate() {
                let bits = cell.iter().enumerate().fold(0u64, |m, (x, c)| m | (c.is_some() as u64) << x);
                masks[y / 8 * CELLS_X + cx] |= bits << (y % 8 * 8);
            }
        }
        let cells = vec![std::cell::OnceCell::new(); masks.len()];
        Ink { hud, masks, cells, numbers: Default::default() }
    }

    /// The colours of a cell's pixels.
    fn cell(&self, cell: usize) -> &Colours {
        self.cells[cell].get_or_init(|| {
            if self.masks[cell] == 0 {
                return Colours::default();
            }
            let mut numbers = self.numbers.borrow_mut();
            let (x, y) = (cell % CELLS_X * 8, cell / CELLS_X * 8);
            let mut seen: Vec<u32> = Vec::new();
            for y in y..y + 8 {
                for &c in self.hud[y * WIDTH + x..][..8].iter().flatten() {
                    let id = numbers.of(c);
                    let n = &mut numbers.count[id as usize];
                    if *n == 0 {
                        seen.push(id);
                    }
                    *n += 1;
                }
            }
            seen.sort_unstable();
            Colours(seen.into_iter().map(|id| (id, std::mem::take(&mut numbers.count[id as usize]))).collect())
        })
    }

    /// Without near black: every font has it as its outline.
    fn lit(&self, colours: &Colours) -> Colours {
        let known = &self.numbers.borrow().known;
        Colours(colours.0.iter().filter(|c| lit(known[c.0 as usize])).copied().collect())
    }

    /// The colours in the cell columns `x0..=x1` and cell rows `y0..=y1`.
    fn patch(&self, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) -> Colours {
        let cells = (y0..=y1).flat_map(|y| (x0.max(0)..=x1).map(move |x| y as usize * CELLS_X + x as usize));
        Colours::sum(&cells.map(|c| self.cell(c)).collect::<Vec<_>>())
    }

    /// The lit colours of a piece.
    fn piece(&self, piece: &[usize]) -> Colours {
        self.lit(&Colours::sum(&piece.iter().map(|&c| self.cell(c)).collect::<Vec<_>>()))
    }

    /// Whether pixel row `y` has something drawn in the cell columns
    /// `x0..=x1`: in one of the colours `of`, if given.
    fn drawn(&self, y: usize, (x0, x1): (i32, i32), of: Option<&[[u8; 3]]>) -> bool {
        let cells = y / 8 * CELLS_X + x0.max(0) as usize..=y / 8 * CELLS_X + x1 as usize;
        let any = self.masks[cells].iter().any(|m| m >> (y % 8 * 8) & 0xff != 0);
        any && of.is_none_or(|of| self.hud[y * WIDTH..][pixels(x0, x1)].iter().flatten().any(|c| of.contains(c)))
    }
}

/// The colours of a frame by number, in the order they are met.
#[derive(Default)]
struct Numbers {
    known: Vec<[u8; 3]>,
    /// Per colour, a count that [`Ink::cell`] uses; 0 between calls.
    count: Vec<u32>,
    /// A hash table: a colour and its number + 1 (0: free), at the colour's
    /// hash or in the slots after it. At least twice as many slots (a power
    /// of two) as colours.
    slots: Vec<([u8; 3], u32)>,
}

impl Numbers {
    fn slot(&self, c: [u8; 3]) -> usize {
        // (The product's high bits are the ones that depend on all of `c`.)
        let hash = u32::from_le_bytes([c[0], c[1], c[2], 0]).wrapping_mul(0x9e37_79b1);
        let mut at = (hash >> (32 - self.slots.len().trailing_zeros())) as usize;
        while self.slots[at].1 != 0 && self.slots[at].0 != c {
            at = (at + 1) & (self.slots.len() - 1);
        }
        at
    }

    fn of(&mut self, c: [u8; 3]) -> u32 {
        if self.slots.len() <= 2 * self.known.len() {
            self.slots = vec![([0; 3], 0); (4 * self.known.len()).next_power_of_two().max(1024)];
            for (i, &c) in self.known.iter().enumerate() {
                let at = self.slot(c);
                self.slots[at] = (c, i as u32 + 1);
            }
        }
        let at = self.slot(c);
        if self.slots[at].1 == 0 {
            self.known.push(c);
            self.count.push(0);
            self.slots[at] = (c, self.known.len() as u32);
        }
        self.slots[at].1 - 1
    }
}

fn lit(c: [u8; 3]) -> bool {
    c.iter().any(|&v| v > 48)
}

/// The share of `a`'s pixels in a colour that `b` has.
fn colour_share(a: &Colours, b: &Colours) -> f32 {
    let all: u32 = a.0.iter().map(|c| c.1).sum();
    let shared: u32 = a.0.iter().filter(|c| b.has(c.0)).map(|c| c.1).sum();
    if all == 0 {
        0.0
    } else {
        shared as f32 / all as f32
    }
}

/// A piece's cells as rows, from the top: (cell row, first and last cell
/// column).
fn cell_rows(piece: &[usize]) -> Vec<(i32, i32, i32)> {
    let mut rows = [(i32::MAX, i32::MIN); CELLS_Y];
    for &c in piece {
        let (x, r) = ((c % CELLS_X) as i32, &mut rows[c / CELLS_X]);
        *r = (r.0.min(x), r.1.max(x));
    }
    rows.iter().enumerate().filter(|(_, r)| r.0 <= r.1).map(|(y, r)| (y as i32, r.0, r.1)).collect()
}

/// The pixel columns of the cell columns `x0..=x1`.
fn pixels(x0: i32, x1: i32) -> std::ops::Range<usize> {
    x0.max(0) as usize * 8..((x1 as usize + 1) * 8).min(WIDTH)
}

/// The top and bottom pixel row of what is drawn (in the colours `of`, if
/// given) in the cell columns `x` and cell rows `y0..=y1`, followed on past
/// those rows.
fn reach(ink: &Ink, of: Option<&[[u8; 3]]>, x: (i32, i32), band: (i32, i32)) -> Option<(usize, usize)> {
    let (mut top, mut bottom) = edges(ink, of, x, band)?;
    while top > 0 && ink.drawn(top - 1, x, of) {
        top -= 1;
    }
    while bottom + 1 < HEIGHT && ink.drawn(bottom + 1, x, of) {
        bottom += 1;
    }
    Some((top, bottom))
}

/// [`reach`] within the cell rows `y0..=y1` alone.
fn edges(ink: &Ink, of: Option<&[[u8; 3]]>, x: (i32, i32), (y0, y1): (i32, i32)) -> Option<(usize, usize)> {
    let mut rows = (y0 as usize * 8..(y1 as usize + 1) * 8).filter(|&y| ink.drawn(y, x, of));
    let top = rows.next()?;
    Some((top, rows.next_back().unwrap_or(top)))
}

/// Whether two sets of colours have `share` of their pixels in common.
fn alike(a: &Colours, b: &Colours, share: f32) -> bool {
    colour_share(a, b) >= share && colour_share(b, a) >= share
}

/// Whether piece `b`, to the right of `a`, goes on a line of text that `a`
/// begins: on the cell rows both have, at most `gap` blank cells apart, the
/// ends that face each other are in one set of colours, and what is drawn in
/// those has one top and one bottom. Then: those rows, and the first and
/// last cell column of the line.
fn same_line(
    ink: &Ink,
    a: &[(i32, i32, i32)],
    b: &[(i32, i32, i32)],
    gap: i32,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> Option<TextLine> {
    if a.last()?.0 < b.first()?.0 || b.last()?.0 < a[0].0 {
        return None;
    }
    // The rows both have that are near enough (both lists go downwards).
    let mut below = b.iter().peekable();
    let (mut band, mut near) = (None::<(i32, i32)>, 0);
    let (mut end, mut start, mut first, mut last) = (i32::MIN, i32::MAX, i32::MAX, i32::MIN);
    for r in a {
        while below.next_if(|s| s.0 < r.0).is_some() {}
        let Some(s) = below.peek().filter(|s| s.0 == r.0) else { continue };
        if r.2 < s.1 && s.1 - r.2 - 1 <= gap && !across_split(r.0, r.2, s.1) {
            band = Some((band.map_or(r.0, |b| b.0), r.0));
            near += 1;
            (end, start, first, last) = (end.max(r.2), start.min(s.1), first.min(r.1), last.max(s.2));
        }
    }
    let band = band.filter(|b| b.1 - b.0 + 1 == near)?;
    let (at_a, at_b) = ((end - STYLE_CELLS + 1, end), (start, (start + STYLE_CELLS - 1).min(CELLS_X as i32 - 1)));
    let (all_a, all_b) = (ink.patch(at_a, band), ink.patch(at_b, band));
    let (lit_a, lit_b) = (ink.lit(&all_a), ink.lit(&all_b));
    let styled = alike(&lit_a, &lit_b, STYLE_SHARE);
    // Large letters shaded from one end of the line to the other share
    // their outline.
    if !styled && !(start - end - 1 <= WORD_GAP && alike(&all_a, &all_b, OUTLINE_SHARE)) {
        return None;
    }
    let shared: Vec<u32> = lit_a.0.iter().map(|c| c.0).filter(|&c| lit_b.has(c)).collect();
    let colours: Vec<[u8; 3]> = shared.iter().map(|&c| ink.numbers.borrow().known[c as usize]).collect();
    let of = styled.then_some(&colours[..]);
    let level = |a: (i32, i32), b: (i32, i32)| {
        let (p, q) = (reach(ink, of, a, band)?, reach(ink, of, b, band)?);
        (p.0.abs_diff(q.0) <= STYLE_EDGE && p.1.abs_diff(q.1) <= STYLE_EDGE).then_some(p.1 - p.0 + 1)
    };
    // Letters that fill their cells may touch the line above or below
    // (`rchase2`'s INSERT over CREDIT): level then by the shared rows alone,
    // to the pixel. (Letters have holes; a solid bar is a gauge.)
    let solid = |at: (i32, i32)| {
        (band.0 as usize * 8..(band.1 as usize + 1) * 8)
            .all(|y| ink.hud[y * WIDTH..][pixels(at.0, at.1)].iter().all(|c| c.is_some_and(lit)))
    };
    let filled = || {
        let (a, b) = (edges(ink, of, at_a, band)?, edges(ink, of, at_b, band)?);
        (a == b && !solid(at_a) && !solid(at_b)).then_some(a.1 - a.0 + 1)
    };
    let height = level(at_a, at_b).or_else(|| level((first, end), (start, last))).or_else(filled)?;
    if !styled && height <= LARGE_TYPE {
        return None;
    }
    let (mut x0, mut x1) = (end, start);
    for y in band.0..=band.1 {
        for x in first..=last {
            if ink.cell(y as usize * CELLS_X + x as usize).0.iter().any(|c| shared.contains(&c.0)) {
                (x0, x1) = (x0.min(x), x1.max(x));
            }
        }
    }
    Some((band, (x0, x1)))
}

/// A line of text two pieces are on: its cell rows, and its first and last
/// cell column.
type TextLine = ((i32, i32), (i32, i32));

/// The pieces that go on a line one piece begins, in order, with the line.
type LinesFrom = Vec<(usize, TextLine)>;

/// The share of its colours a panel's line must have in common with the line
/// above it ([`join_by_style`]).
const STACK_SHARE: f32 = 0.8;

/// The height (pixels) from which letters are large type, and the share of
/// colours, outline and all, that two large words of one line have in common
/// ("TIME IS UP" in `sgt24h` goes from red to violet).
const LARGE_TYPE: usize = 24;
const OUTLINE_SHARE: f32 = 0.4;

/// The cell columns of an element that is centred whatever it holds.
const WHOLE: (i32, i32) = (0, CELLS_X as i32 - 1);

/// How many lines at the same heights make two columns a table, and how many
/// pieces with a common side edge one above the other.
const TABLE_LINES: usize = 3;

/// The width, in cells, from which a line or a table is centred: a third of
/// the screen.
const THIRD_CELLS: i32 = 21;

/// The heights (pixels) a table's line of text may have.
const TABLE_LINE: std::ops::RangeInclusive<usize> = 7..=40;

/// The most blank cells between the two halves of a pair ([`mirrored`]).
const PAIR_GAP: i32 = 12;

/// How many times as wide as it is high half a pair may be ([`mirrored`]).
const PAIR_LENGTH: usize = 8;

/// The box (x0, y0, x1, y1) of the pixels drawn in a piece.
fn pixel_box(ink: &Ink, piece: &[usize]) -> [usize; 4] {
    let mut b = [usize::MAX, usize::MAX, 0, 0];
    for &cell in piece {
        let m = ink.masks[cell];
        // The columns drawn, in the low byte.
        let c = [32, 16, 8].iter().fold(m, |c, s| c | c >> s) as u8;
        if m != 0 {
            let (x, y) = (cell % CELLS_X * 8, cell / CELLS_X * 8);
            let (x0, x1) = (c.trailing_zeros() as usize, 7 - c.leading_zeros() as usize);
            let (y0, y1) = (m.trailing_zeros() as usize / 8, 7 - m.leading_zeros() as usize / 8);
            b = [b[0].min(x + x0), b[1].min(y + y0), b[2].max(x + x1), b[3].max(y + y1)];
        }
    }
    b
}

/// Whether two pieces are a pair, one the other's mirror image about the
/// middle of the screen and close to it: `manxtt`'s AT and MT panels, the two
/// times of `daytona`'s results. Not long bars: life bars on both sides of a
/// clock mirror each other only while both are full.
fn mirrored(a: [usize; 4], b: [usize; 4]) -> bool {
    a[2] < b[0]
        && a[2] + 1 - a[0] <= PAIR_LENGTH * (a[3] + 1 - a[1])
        && (b[0] - a[2]) as i32 / 8 <= PAIR_GAP
        && (a[0] + b[2]).abs_diff(WIDTH - 1) <= STYLE_EDGE
        && (a[2] + b[0]).abs_diff(WIDTH - 1) <= STYLE_EDGE
        && a[1].abs_diff(b[1]) <= STYLE_EDGE
}

/// The lines of text of a column: the top and bottom of each run of pixel
/// rows in `cells` with something drawn.
fn text_lines(ink: &Ink, cells: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    let mut rows = [0u64; CELLS_Y];
    cells.for_each(|cell| rows[cell / CELLS_X] |= ink.masks[cell]);
    let drawn = |y: usize| y < HEIGHT && rows[y / 8] >> (y % 8 * 8) & 0xff != 0;
    let (mut lines, mut from) = (Vec::new(), None);
    for y in 0..=HEIGHT {
        match (drawn(y), from) {
            (true, None) => from = Some(y),
            (false, Some(top)) => {
                if TABLE_LINE.contains(&(y - top)) {
                    lines.push((top, y - 1));
                }
                from = None;
            }
            _ => {}
        }
    }
    lines
}

/// Whether no pixel drawn in the cells `a` touches one drawn in `b`, sideways,
/// up or down or at a corner.
fn apart(ink: &Ink, a: &[usize], b: &[usize]) -> bool {
    let mut other = [0u64; CELLS_X * CELLS_Y];
    b.iter().for_each(|&c| other[c] = ink.masks[c]);
    let at = |x: i32, y: i32| match (0..CELLS_X as i32).contains(&x) && (0..CELLS_Y as i32).contains(&y) {
        true => other[y as usize * CELLS_X + x as usize],
        false => 0,
    };
    // A side column's eight pixels as a byte, and those around a set.
    let column = |m: u64, x: u32| (0..8).fold(0u64, |c, y| c | (m >> (y * 8 + x) & 1) << y);
    let wide = |m: u64| m | m << 1 | m >> 1;
    a.iter().all(|&cell| {
        let (x, y, m) = ((cell % CELLS_X) as i32, (cell / CELLS_X) as i32, ink.masks[cell]);
        let (top, bottom, left, right) = (m & 0xff, m >> 56, column(m, 0), column(m, 7));
        wide(top) & (at(x, y - 1) >> 56) == 0
            && wide(bottom) & at(x, y + 1) & 0xff == 0
            && wide(left) & column(at(x - 1, y), 7) == 0
            && wide(right) & column(at(x + 1, y), 0) == 0
            && (top & 1 == 0 || at(x - 1, y - 1) >> 63 == 0)
            && (top & 0x80 == 0 || at(x + 1, y - 1) >> 56 & 1 == 0)
            && (bottom & 1 == 0 || at(x - 1, y + 1) >> 7 & 1 == 0)
            && (bottom & 0x80 == 0 || at(x + 1, y + 1) & 1 == 0)
    })
}

/// The most pieces of a frame's HUD for words to be cut from them.
const CUT_PIECES: usize = 63;

/// Cuts from a larger piece the words of a line it touches only by the reach
/// that groups cells: `daytona`'s "COIN(S)", right above the SEGA logo, is
/// part of "INSERT COIN(S)". Words whose pixels touch the rest stay in it,
/// and so does a line across most of the screen, which is centred with it.
/// Returns the pieces and, per piece, those that go on a line it begins.
fn cut_words(
    ink: &Ink,
    mut pieces: Vec<Vec<usize>>,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> (Vec<Vec<usize>>, Vec<LinesFrom>) {
    let mut rows: Vec<_> = pieces.iter().map(|p| cell_rows(p)).collect();
    let on_rows = |r: &[(i32, i32, i32)]| r.iter().fold(0u64, |m, r| m | 1 << r.0);
    let mut masks: Vec<u64> = rows.iter().map(|r| on_rows(r)).collect();
    let mut lines: Vec<LinesFrom> = vec![Vec::new(); pieces.len()];
    let cut = |piece: &[usize], (band, line): TextLine| {
        let (word, rest): (Vec<usize>, Vec<usize>) = piece.iter().partition(|&&c| {
            (band.0..=band.1).contains(&((c / CELLS_X) as i32)) && (line.0..=line.1).contains(&((c % CELLS_X) as i32))
        });
        (!word.is_empty() && !rest.is_empty() && apart(ink, &word, &rest)).then_some((word, rest))
    };
    // Per piece, the others still to be looked at as what follows it on a
    // line, in order; a cut puts the pieces it changed back.
    let all = |i: usize, n: usize| (0..n).map(|k| k != i).collect::<Vec<bool>>();
    let mut open: Vec<_> = (0..pieces.len()).map(|i| all(i, pieces.len())).collect();
    let (mut i, mut from) = (0, 0);
    while i < pieces.len() {
        let Some(k) = (from..open[i].len()).find(|&k| masks[i] & masks[k] != 0 && open[i][k]) else {
            (i, from) = (i + 1, 0);
            continue;
        };
        (open[i][k], from) = (false, k + 1);
        let Some(at) = same_line(ink, &rows[i], &rows[k], STYLE_GAP, across_split) else { continue };
        lines[i].push((k, at));
        if at.1 .1 - at.1 .0 + 1 >= FULL_WIDTH_CELLS || pieces.len() >= CUT_PIECES {
            continue;
        }
        let mut changed = Vec::new();
        for p in [i, k] {
            if let Some((word, rest)) = cut(&pieces[p], at) {
                (rows[p], pieces[p]) = (cell_rows(&rest), rest);
                changed.extend([p, pieces.len()]);
                rows.push(cell_rows(&word));
                masks[p] = on_rows(&rows[p]);
                masks.push(on_rows(&rows[rows.len() - 1]));
                lines.push(Vec::new());
                pieces.push(word);
                open.push(Default::default());
            }
        }
        if !changed.is_empty() {
            for (a, of) in lines.iter_mut().enumerate() {
                of.retain(|(b, _)| !changed.contains(&a) && !changed.contains(b));
            }
            for (p, open) in open.iter_mut().enumerate() {
                match changed.contains(&p) {
                    true => *open = all(p, pieces.len()),
                    false => {
                        open.resize(pieces.len(), true);
                        changed.iter().for_each(|&c| open[c] = true);
                    }
                }
            }
            (i, from) = (0, 0);
        }
    }
    lines.iter_mut().for_each(|l| l.sort_unstable_by_key(|l| l.0));
    (pieces, lines)
}

/// Cuts what hangs under a table from a piece of it: the cells below pixel
/// row `bottom`, where no pixel of them touches the rest, as pieces of their
/// own (`vstriker`'s logo and copyright line, two cells under its ranking).
fn cut_below(ink: &Ink, piece: &mut Vec<usize>, bottom: usize) -> Vec<Vec<usize>> {
    let (below, rest): (Vec<usize>, Vec<usize>) = piece.iter().partition(|&&c| c / CELLS_X * 8 > bottom);
    if below.is_empty() || rest.is_empty() || !apart(ink, &below, &rest) {
        return Vec::new();
    }
    *piece = rest;
    let mut left = below;
    let mut out = Vec::new();
    while let Some(start) = left.pop() {
        let (mut members, mut k) = (vec![start], 0);
        while k < members.len() {
            let (x, y) = (members[k] % CELLS_X, members[k] / CELLS_X);
            let (near, far): (Vec<usize>, Vec<usize>) =
                left.iter().partition(|&&c| (c % CELLS_X).abs_diff(x) <= 2 && (c / CELLS_X).abs_diff(y) <= 2);
            members.extend(near);
            left = far;
            k += 1;
        }
        out.push(members);
    }
    out
}

/// Puts the pieces of `k`'s group into `i`'s. (A group goes by the number of
/// a piece in it, so there is a group `g` only if `g`'s own is `g`.)
fn join_groups(group: &mut [usize], i: usize, k: usize) {
    let (from, to) = (group[k], group[i]);
    if from == to {
        return;
    }
    group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
}

/// The cell columns and rows (first, last, first, last) of a piece.
fn cell_box(rows: &[(i32, i32, i32)]) -> (i32, i32, i32, i32) {
    rows.iter()
        .fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |e, r| (e.0.min(r.1), e.1.max(r.2), e.2.min(r.0), e.3.max(r.0)))
}

/// Joins the pieces that are one line of text in one style, whatever its
/// height ([`same_line`]: "RING OUT", a clock whose 1 leaves a gap); the lines
/// of a panel in one style, one above the other (with `stacks`); a pair of
/// panels ([`mirrored`]); and the parts of a table ([`join_tables`]). With
/// each piece come the cell columns it is placed by: its own; all of the
/// screen, so that it is centred, for a table wider than a third, or a line
/// as wide whose words would otherwise part (with the labels above it);
/// and for a narrower line whose words would part, its first word's, so that a
/// label does not move as the number after it, or a line over it, changes.
fn join_by_style(
    ink: &Ink,
    pieces: Vec<Vec<usize>>,
    stacks: bool,
    across_split: &dyn Fn(i32, i32, i32) -> bool,
) -> (Vec<Vec<usize>>, Vec<(i32, i32)>) {
    let (mut pieces, lines) = cut_words(ink, pieces, across_split);
    let sizes: Vec<usize> = pieces.iter().map(Vec::len).collect();
    let mut group: Vec<usize> = (0..pieces.len()).collect();
    let tables = join_tables(ink, &mut pieces, &mut group);
    // (The lines found hold for the pieces no table cut since.)
    let kept = |p: usize| sizes.get(p) == Some(&pieces[p].len());
    let n = pieces.len();
    let rows: Vec<_> = pieces.iter().map(|p| cell_rows(p)).collect();
    let bounds: Vec<_> = rows.iter().map(|r| cell_box(r)).collect();
    let boxes: Vec<_> = pieces.iter().map(|p| pixel_box(ink, p)).collect();
    let union = |a: (i32, i32), b: (i32, i32)| (a.0.min(b.0), a.1.max(b.1));
    // Per piece: the line it is on, and the cell columns of the line's first
    // word (on the line's own rows).
    let (mut line, mut first) = (vec![None::<(i32, i32)>; n], vec![None::<(i32, i32)>; n]);
    // Words that only this joins: `join_text_lines` keeps small text over
    // small gaps together, and places it by the line's own centre.
    let mut parted = vec![false; n];
    let tall = |i: usize| bounds[i].3 - bounds[i].2 + 1 > LINE_ROWS;
    let mut centred = vec![false; n];
    tables.iter().for_each(|&t| centred[t] = true);
    let mut colours: Vec<Option<Colours>> = vec![None; n];
    for i in 0..n {
        let mut from_i = lines.get(i).into_iter().flatten().peekable();
        for k in (0..n).filter(|&k| k != i) {
            let known = from_i.next_if(|l| l.0 == k);
            let (a, b) = (bounds[i], bounds[k]);
            let on_a_line = match kept(i) && kept(k) {
                true => known.map(|l| l.1),
                false => same_line(ink, &rows[i], &rows[k], STYLE_GAP, across_split),
            };
            if let Some((band, at)) = on_a_line {
                let most = if tall(i) || tall(k) { TALL_GAP } else { WORD_GAP };
                let on_line = |p: usize| {
                    let r = rows[p].iter().filter(|r| (band.0..=band.1).contains(&r.0));
                    r.map(|r| (r.1, r.2)).reduce(union).unwrap()
                };
                first[i] = Some(on_line(i));
                let far = (tall(i) && tall(k)) || on_line(k).0 - on_line(i).1 - 1 > most;
                for p in [i, k] {
                    parted[p] |= far;
                    line[p] = Some(line[p].map_or(at, |l| (l.0.min(at.0), l.1.max(at.1))));
                }
                join_groups(&mut group, i, k);
            }
            let over = a.1.min(b.1) - a.0.max(b.0) + 1;
            let stacked =
                stacks && b.2 > a.3 && b.2 - a.3 - 1 <= COLUMN_GAP && 2 * over >= (a.1 - a.0 + 1).min(b.1 - b.0 + 1);
            let pair = mirrored(boxes[i], boxes[k]);
            // A label in a panel's own style, in the space inside it.
            let inside = stacks && !tall(i) && tall(k) && {
                let within = a.0 >= b.0 && a.1 <= b.1 && a.2 >= b.2 && a.3 <= b.3;
                within && b.1 - b.0 < FULL_WIDTH_CELLS
            };
            if inside && colour_share(&ink.piece(&pieces[i]), &ink.piece(&pieces[k])) >= STACK_SHARE {
                join_groups(&mut group, i, k);
            }
            if stacked || pair {
                for p in [i, k] {
                    colours[p].get_or_insert_with(|| ink.piece(&pieces[p]));
                }
                let (Some(ca), Some(cb)) = (&colours[i], &colours[k]) else { continue };
                if alike(ca, cb, if pair { STYLE_SHARE } else { STACK_SHARE }) {
                    if pair {
                        (line[i], line[k]) = (Some((a.0, b.1)), Some((a.0, b.1)));
                        (parted[i], parted[k]) = (true, true);
                    }
                    join_groups(&mut group, i, k);
                }
            }
        }
    }
    let third = |i: usize| third_of((bounds[i].0 + bounds[i].1 + 1) as f32 * 4.0);
    for g in 0..n {
        if group[g] != g {
            continue;
        }
        // A line wider than a third whose words would part: centred, with
        // the labels right above it.
        let words: Vec<usize> = (0..n).filter(|&i| group[i] == g && line[i].is_some()).collect();
        let Some(at) = words.iter().filter_map(|&i| line[i]).reduce(union) else { continue };
        let apart = words.iter().any(|&i| parted[i]) && words.iter().any(|&i| third(i) != third(words[0]));
        if at.1 - at.0 + 1 < THIRD_CELLS || !apart {
            continue;
        }
        centred[words[0]] = true;
        let top = words.iter().map(|&i| bounds[i].2).min().unwrap();
        for (i, b) in bounds.iter().enumerate() {
            let over = (2 * at.0..=2 * at.1).contains(&(b.0 + b.1));
            if over && b.2 < top && b.3 <= top && top - b.3 - 1 <= COLUMN_GAP {
                join_groups(&mut group, words[0], i);
            }
        }
    }
    let (mut out, mut columns) = (Vec::new(), Vec::new());
    for g in 0..n {
        if group[g] != g {
            continue;
        }
        let mine: Vec<usize> = (0..n).filter(|&i| group[i] == g).collect();
        let whole = mine.iter().map(|&i| (bounds[i].0, bounds[i].1)).reduce(union).unwrap();
        columns.push(if mine.iter().any(|&i| centred[i]) {
            WHOLE
        } else {
            // A line that would part goes with its first word, a label mostly.
            let word = mine.iter().filter(|&&i| parted[i]).filter_map(|&i| first[i]).min_by_key(|w| w.0);
            word.unwrap_or(whole)
        });
        out.push(mine.iter().flat_map(|&i| pieces[i].iter().copied()).collect());
    }
    (out, columns)
}

/// Joins the parts of the tables in a frame (rankings, mostly) in `group`:
/// pieces one above the other with a common left or right edge, columns with
/// lines at the same heights, and what lies among or right above them (the
/// columns' heads). What only hangs under a table is cut from it. Returns a
/// piece of each table wider than a third of the screen.
fn join_tables(ink: &Ink, pieces: &mut Vec<Vec<usize>>, group: &mut Vec<usize>) -> Vec<usize> {
    let boxes: Vec<_> = pieces.iter().map(|p| pixel_box(ink, p)).collect();
    // Rows with a common edge, each at most a line's height under the last.
    let a_line = |b: &[usize; 4]| TABLE_LINE.contains(&(b[3] + 1 - b[1]));
    let mut by_edge = vec![Vec::new(); 2 * WIDTH];
    for (k, b) in boxes.iter().enumerate() {
        by_edge[b[0]].push(k);
        by_edge[WIDTH + b[2]].push(k);
    }
    // The pieces whose edge `side` is `x`, a pixel or two aside.
    let on_edge = |side: usize, x: usize| {
        let (lo, hi) = (x.saturating_sub(STYLE_EDGE), (x + STYLE_EDGE).min(WIDTH - 1));
        by_edge[side / 2 * WIDTH..][lo..=hi].iter().flatten().copied()
    };
    for side in [0, 2] {
        for i in (0..pieces.len()).filter(|&i| a_line(&boxes[i])) {
            let mut run = vec![i];
            while let Some(k) = on_edge(side, boxes[i][side])
                .filter(|&k| {
                    let (a, b) = (boxes[*run.last().unwrap()], boxes[k]);
                    a_line(&b) && b[1] > a[3] && b[1] - a[3] <= *TABLE_LINE.end()
                })
                .min_by_key(|&k| (boxes[k][1], k))
            {
                run.push(k);
            }
            if run.len() >= TABLE_LINES {
                run.iter().for_each(|&k| join_groups(group, i, k));
            }
        }
    }
    let mut members = vec![Vec::new(); pieces.len()];
    group.iter().enumerate().for_each(|(i, &g)| members[g].push(i));
    let lines: Vec<(usize, Vec<(usize, usize)>)> = members
        .iter()
        .filter(|m| !m.is_empty())
        .map(|m| (m[0], text_lines(ink, m.iter().flat_map(|&i| pieces[i].iter().copied()))))
        .filter(|(_, l)| l.len() >= TABLE_LINES)
        .collect();
    // Beside such a column two lines are enough, if they share an edge: the
    // rest of theirs may be under another text (`hotd`'s ranking, whose last
    // rows the credits message covers as it blinks).
    let level =
        |a: (usize, usize), b: (usize, usize)| a.0.abs_diff(b.0) <= STYLE_EDGE && a.1.abs_diff(b.1) <= STYLE_EDGE;
    let mut beside: Vec<(usize, usize, (usize, usize))> = Vec::new();
    for (p, column) in &lines {
        // Per piece, the line of the column it is level with.
        let at: Vec<Option<usize>> = (0..pieces.len())
            .map(|i| match group[i] != group[*p] {
                true => column.iter().position(|&l| level(l, (boxes[i][1], boxes[i][3]))),
                false => None,
            })
            .collect();
        let rows = (column[0].0, column[column.len() - 1].1);
        let mates = |i: usize, side: usize| on_edge(side, boxes[i][side]).any(|k| at[k].is_some() && at[k] != at[i]);
        beside.extend(
            (0..pieces.len()).filter(|&i| at[i].is_some() && (mates(i, 0) || mates(i, 2))).map(|i| (*p, i, rows)),
        );
    }
    // Per table: a piece of it, and the pixel rows its lines are in.
    let mut tables: Vec<(usize, (usize, usize))> = Vec::new();
    for (i, (p, a)) in lines.iter().enumerate() {
        for (q, b) in &lines[i + 1..] {
            let matched: Vec<_> = a.iter().filter(|&&l| b.iter().any(|&m| level(l, m))).collect();
            if matched.len() >= TABLE_LINES {
                join_groups(group, *p, *q);
                tables.push((*p, (matched[0].0, matched[matched.len() - 1].1)));
            }
        }
    }
    for (p, i, at) in beside {
        join_groups(group, p, i);
        tables.push((p, at));
    }
    let mut wide = Vec::new();
    for g in 0..pieces.len() {
        let mine = tables.iter().filter(|t| group[t.0] == g).map(|t| t.1);
        let Some((top, bottom)) = mine.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
        for i in (0..pieces.len()).filter(|&i| group[i] == g).collect::<Vec<_>>() {
            for part in cut_below(ink, &mut pieces[i], bottom) {
                group.push(pieces.len());
                pieces.push(part);
            }
        }
        let (top, bottom) = ((top / 8) as i32, (bottom / 8) as i32);
        let bounds: Vec<_> = pieces.iter().map(|p| cell_box(&cell_rows(p))).collect();
        let mut e = (i32::MAX, i32::MIN);
        for i in (0..pieces.len()).filter(|&i| group[i] == g) {
            e = (e.0.min(bounds[i].0), e.1.max(bounds[i].1));
        }
        loop {
            let joins = |i: usize| {
                let b = bounds[i];
                let among = (2 * e.0..=2 * e.1).contains(&(b.0 + b.1)) && (2 * top..=2 * bottom).contains(&(b.2 + b.3));
                let line = (b.3 - b.2) * 8 < *TABLE_LINE.end() as i32;
                let head = line && b.3 < top && top - b.3 - 1 <= COLUMN_GAP && b.0 <= e.1 && b.1 >= e.0;
                // Next to it within its rows: a column without blank rows, a
                // mark at the end of a row (`daytona`'s times, "TA" and "R").
                let next = b.2 >= top - 1 && b.3 <= bottom + 1 && (b.0 - e.1 - 1).max(e.0 - b.1 - 1) <= STYLE_GAP;
                among || head || next
            };
            let Some(i) = (0..pieces.len()).find(|&i| group[i] != g && joins(i)) else { break };
            let from = group[i];
            for k in (0..pieces.len()).filter(|&k| group[k] == from).collect::<Vec<_>>() {
                group[k] = g;
                e = (e.0.min(bounds[k].0), e.1.max(bounds[k].1));
            }
        }
        if e.1 - e.0 + 1 >= THIRD_CELLS {
            wide.push(group.iter().position(|&x| x == g).unwrap());
        }
    }
    wide
}

/// Joins the pieces that are words of one line: pieces at most
/// [`LINE_ROWS`] cell rows tall that both have cells on one cell row, with at
/// most [`WORD_GAP`] blank cells between them there, so that a line gets one
/// third (by its centre) and is not pulled apart when its words fall in
/// different thirds. A line across the whole screen has its centre in the
/// middle and stays put. Pieces on either side of the HUD split
/// ([`View::hud_split`]) are never joined.
fn join_text_lines(
    ink: &Ink,
    pieces: Vec<Vec<usize>>,
    columns: &[(i32, i32)],
    split_cell: i32,
    split_rows: i32,
    crossing: &[bool],
) -> Vec<(Vec<usize>, (i32, i32))> {
    // Per piece and cell row: the first and last cell column it has there.
    let spans: Vec<Vec<(i32, i32, i32)>> = pieces.iter().map(|m| cell_rows(m)).collect();
    // A word beside a tall piece in other colours that is on a line of its
    // own, however far its other words are (`desert`'s "SCORE       0", next
    // to the compass).
    let colours = std::cell::RefCell::new(vec![None::<std::rc::Rc<Colours>>; pieces.len()]);
    let colours = |i: usize| colours.borrow_mut()[i].get_or_insert_with(|| ink.piece(&pieces[i]).into()).clone();
    let mates = std::cell::RefCell::new(vec![None::<std::rc::Rc<Vec<usize>>>; pieces.len()]);
    let on_line = |a: usize, b: usize| same_line(ink, &spans[a], &spans[b], MATE_GAP, &|_, _, _| false).is_some();
    let mates = |i: usize| {
        let find = || (0..pieces.len()).filter(|&k| k != i && (on_line(k, i) || on_line(i, k))).collect::<Vec<_>>();
        mates.borrow_mut()[i].get_or_insert_with(|| find().into()).clone()
    };
    let own_line = |word: usize, tall: usize| {
        colour_share(&colours(word), &colours(tall)) < STYLE_SHARE && mates(word).iter().any(|&k| k != tall)
    };
    let tall = |s: &Vec<(i32, i32, i32)>| {
        let (lo, hi) = s.iter().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.0), b.max(r.0)));
        let (x0, x1) = s.iter().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.1), b.max(r.2)));
        // A piece across most of the screen is centred whatever it holds, so
        // a word joining it goes with it, not away from its own neighbours.
        hi - lo >= LINE_ROWS && x1 - x0 < FULL_WIDTH_CELLS
    };
    let mut root: Vec<usize> = (0..pieces.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for i in 0..pieces.len() {
        let tall_i = tall(&spans[i]);
        for j in i + 1..pieces.len() {
            let tall_j = tall(&spans[j]);
            // Two tall pieces never join; a tall one (two stacked lines, such
            // as Top Skater's "INSERT COIN(S)" over "CREDIT") takes a word
            // beside it only across a tight gap.
            let reach = match (tall_i, tall_j) {
                (true, true) => continue,
                (false, false) => WORD_GAP,
                _ => TALL_GAP,
            };
            let near = spans[i].iter().any(|a| {
                spans[j].iter().any(|b| {
                    if a.0 != b.0 {
                        return false;
                    }
                    let gap = if a.2 < b.1 {
                        b.1 - a.2 - 1
                    } else if b.2 < a.1 {
                        a.1 - b.2 - 1
                    } else {
                        0
                    };
                    let across_split = split_cell > 0
                        && a.0 < split_rows
                        && !crossing[a.0 as usize]
                        && (a.2 < split_cell) != (b.2 < split_cell);
                    gap <= reach && !across_split
                })
            });
            if near && (tall_i == tall_j || !if tall_i { own_line(j, i) } else { own_line(i, j) }) {
                let (ri, rj) = (find(&mut root, i), find(&mut root, j));
                root[rj] = ri;
            }
        }
    }
    // A table (a ranking: rank, name and time in columns) must keep its
    // columns: when a join leaves two pieces of one column in different
    // thirds although they were in the same third on their own, the lines
    // they belong to are taken apart again, until no column is broken.
    let third = |x0: i32, x1: i32| third_of(((x0 + x1 + 1) * 4) as f32);
    let bounds: Vec<_> = spans.iter().map(|s| cell_box(s)).collect();
    let own: Vec<usize> = columns.iter().map(|b| third(b.0, b.1)).collect();
    // The cell columns a line goes by: all of it, or, when it holds a tall
    // piece (a logo, two stacked lines), the widest such piece alone, so a
    // word that joins a tall piece follows it and does not move it (Daytona's
    // "(C)SEGA 1994" beside the SEGA logo).
    let talls: Vec<bool> = spans.iter().map(tall).collect();
    let extents = |root: &mut Vec<usize>| {
        let mut all: Vec<(i32, i32)> = vec![(i32::MAX, i32::MIN); pieces.len()];
        let mut big: Vec<Option<usize>> = vec![None; pieces.len()];
        for i in 0..pieces.len() {
            let r = find(root, i);
            all[r] = (all[r].0.min(columns[i].0), all[r].1.max(columns[i].1));
            let width = |k: usize| bounds[k].1 - bounds[k].0;
            if talls[i] && big[r].is_none_or(|k| width(i) > width(k)) {
                big[r] = Some(i);
            }
        }
        // (A line or table centred for its width stays so beside anything.)
        let of = |r: usize| if all[r] == WHOLE { WHOLE } else { big[r].map_or(all[r], |k| columns[k]) };
        (0..pieces.len()).map(of).collect::<Vec<(i32, i32)>>()
    };
    loop {
        let extent = extents(&mut root);
        let mut broken = vec![false; pieces.len()];
        for i in 0..pieces.len() {
            for k in i + 1..pieces.len() {
                let (a, b) = (bounds[i], bounds[k]);
                let column = a.0 <= b.1 && b.0 <= a.1 && (b.2 - a.3).max(a.2 - b.3) <= COLUMN_GAP + 1;
                if !column || own[i] != own[k] {
                    continue;
                }
                let (ri, rk) = (find(&mut root, i), find(&mut root, k));
                if ri != rk && third(extent[ri].0, extent[ri].1) != third(extent[rk].0, extent[rk].1) {
                    broken[ri] = true;
                    broken[rk] = true;
                }
            }
        }
        if !broken.iter().any(|&b| b) {
            break;
        }
        let gone: Vec<usize> = (0..pieces.len()).filter(|&i| broken[find(&mut root, i)]).collect();
        for i in gone {
            root[i] = i;
        }
    }
    let extent = extents(&mut root);
    let mut lines: Vec<(Vec<usize>, (i32, i32))> = Vec::new();
    let mut slot = vec![usize::MAX; pieces.len()];
    for (i, members) in pieces.into_iter().enumerate() {
        let r = find(&mut root, i);
        if slot[r] == usize::MAX {
            slot[r] = lines.len();
            lines.push((Vec::new(), extent[r]));
        }
        lines[slot[r]].0.extend(members);
    }
    lines
}

/// Where the extended layer puts original game pixel x for a HUD element
/// centred at game x `mid` (edges): `x + offset`, whole pixels. Left third
/// 0, right third `2 * pad` (rounded up, so that what ends at the screen's
/// side covers the layer's last column: rounded down it left a line of the
/// scene beside `topskatr`'s credits at 1920x1080), middle `pad`. The tile HUD and the polygons
/// that go with it (`HudLayout::anchor`) both take it from here, so a
/// polygon frame and the tiles round the same way and stay together.
fn third_offset(view: &View, mid: f32) -> usize {
    match third_of(mid) {
        0 => 0,
        1 => view.pad.round() as usize,
        _ => (2.0 * view.pad).ceil() as usize,
    }
}

/// How far (game pixels) past the middle third's edges an element's centre
/// still counts as in the middle: half a cell, so what a game puts right at
/// the edge (`rchase2`'s credit line with another line over it, `skisuprg`'s
/// row of three buttons, a message in `vcop2`) stays with its neighbours.
const THIRD_MARGIN: f32 = 4.0;

/// The third of the screen game x `mid` is in: 0, 1 or 2 from the left.
fn third_of(mid: f32) -> usize {
    if mid < WIDTH as f32 / 3.0 - THIRD_MARGIN {
        0
    } else if mid > WIDTH as f32 * 2.0 / 3.0 + THIRD_MARGIN {
        2
    } else {
        1
    }
}

/// Horizontal shift (in game pixels) for each 8x8 HUD cell (see
/// `hud_elements`; centred: every cell moves by `pad`).
fn hud_shifts(view: &View, has_3d: bool, elements: impl FnOnce() -> std::sync::Arc<Elements>) -> Vec<usize> {
    let centre = view.pad.round() as usize;
    let mut shift = vec![centre; CELLS_X * CELLS_Y];
    if view.hud != Hud::Edges || !has_3d || view.pad <= 0.0 {
        return shift;
    }
    for (members, s) in elements().iter() {
        members.iter().for_each(|&c| shift[c] = *s);
    }
    shift
}

/// Where each pixel of the HUD goes in the extended layer: with its element
/// (by 8x8 cell, [`hud_shifts`]), or with its sliding piece.
struct Shifts {
    cells: Vec<usize>,
    /// The extended layer's width.
    ext_w: usize,
    /// [`Planes`]' mask of sliding pixels, and the bands for their shifts.
    slid: Option<(std::sync::Arc<Vec<u8>>, View)>,
    /// The pieces slide over a page drawn in tiles too ([`flat_page`]), not a
    /// scene: they go in front of it, and leave it whole where they were.
    over_page: bool,
    /// The panels of a wipe, placed by themselves.
    wipe: Option<wipe::Placed>,
    /// The columns of a flat page's outline at the left and the right, which
    /// its filled sides cover ([`flat_sides`]).
    trim: (usize, usize),
}

impl Shifts {
    /// The rows of the screen in the order they are placed in, with the pass:
    /// over a page, the sliding pieces have the second to themselves.
    fn passes(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        (0..1 + usize::from(self.over_page && self.slid.is_some())).flat_map(|pass| (0..HEIGHT).map(move |y| (pass, y)))
    }

    /// Whether pixel (x, y) is placed in `pass`.
    fn goes_in(&self, pass: usize, x: usize, y: usize) -> bool {
        match &self.slid {
            Some((mask, _)) if self.over_page => (mask[y * WIDTH + x] != 0) == (pass == 1),
            _ => true,
        }
    }

    fn new(
        view: &View,
        has_3d: bool,
        elements: impl FnOnce() -> std::sync::Arc<Elements>,
        slid: Option<std::sync::Arc<Vec<u8>>>,
    ) -> Self {
        // (A flat page's lines cross its filled sides too.)
        let moves = view.pad > 0.0 && (view.hud == Hud::Edges && has_3d || flat_page(view, has_3d));
        let slid = slid.filter(|_| moves).map(|m| (m, *view));
        let ext_w = WIDTH + (2.0 * view.pad).ceil() as usize;
        Shifts {
            cells: hud_shifts(view, has_3d, elements),
            ext_w,
            slid,
            over_page: flat_page(view, has_3d),
            wipe: None,
            trim: (0, 0),
        }
    }

    /// The sliding pieces' pixels past the screen's sides ([`Slides::past`]),
    /// and what of a page they covered ([`Slides::under`]).
    fn past(&self, tiles: &[u8]) -> Vec<slide::Past> {
        let Some((mask, view)) = &self.slid else { return Vec::new() };
        let mut past = view.slides.past(tiles, self.ext_w, |n, y, right| {
            let band = view.slides.band(n);
            // One that settles goes as its pixel nearest that side does.
            let row = &mask[y * WIDTH..][..WIDTH];
            let near = band.settles().then(|| {
                let found = if right { row.iter().rposition(|&m| m == n) } else { row.iter().position(|&m| m == n) };
                found.map(|x| y * WIDTH + x).or_else(|| mask.iter().position(|&m| m == n))
            });
            let standing = near.flatten().map(|i| self.cells[i / WIDTH / 8 * CELLS_X + i % WIDTH / 8]);
            band.shift(view, standing.unwrap_or(view.pad.round() as usize))
        });
        if self.over_page {
            past.extend(
                view.slides.under(tiles, mask, |x, y| y * self.ext_w + self.cells[y / 8 * CELLS_X + x / 8] + x),
            );
            slide::sort(&mut past);
        }
        past
    }

    /// With what of `hud` is placed for the sides: the panels of a wipe over a
    /// scene, and a flat page's outline, left out.
    fn with_sides(mut self, base: &[[u8; 3]], hud: &[Option<[u8; 3]>], view: &View, has_3d: bool) -> Shifts {
        let [left, right] = flat_sides(base, hud, view, has_3d).map(|s| s.map_or(0, |s| s.1));
        self.trim = (left, right);
        if has_3d && !matches!(view.hud, Hud::Page { .. }) {
            self.wipe = wipe::Wipe::of(hud, view).map(|w| wipe::Placed::new(w, view));
        }
        self
    }

    /// The shift of pixel (x, y); past the layer's width if a side covers it.
    fn at(&self, x: usize, y: usize) -> usize {
        if x < self.trim.0 || x >= WIDTH - self.trim.1 {
            return self.ext_w;
        }
        let standing = self.standing(x, y);
        match &self.wipe {
            Some(w) => w.column(x, y, standing).map_or(self.ext_w, |ex| ex - x),
            None => standing,
        }
    }

    fn standing(&self, x: usize, y: usize) -> usize {
        let standing = self.cells[(y / 8) * CELLS_X + x / 8];
        match &self.slid {
            Some((mask, view)) => match mask[y * WIDTH + x] {
                0 => standing,
                n => view.slides.band(n).shift(view, standing),
            },
            None => standing,
        }
    }
}

/// `hud` without the pixels of sliding pieces (those that have stopped are in
/// it).
fn still<'a>(
    hud: &'a [Option<[u8; 3]>],
    slid: Option<&[u8]>,
    slides: &Slides,
) -> std::borrow::Cow<'a, [Option<[u8; 3]>]> {
    let out = slides.out();
    match slid {
        Some(mask) => hud.iter().zip(mask).map(|(&c, &m)| c.filter(|_| !out[m as usize])).collect(),
        None => hud.into(),
    }
}

/// Where the 2D HUD elements of a frame are and how far each moves in a
/// wide view with the HUD at the edges, so 3D polygons that belong to an
/// element (a needle on a dial) can move with it. For the view
/// [`frame_view`] gives, as all that draws the frame.
#[derive(Clone, Debug, Default)]
pub struct HudLayout {
    /// Element bounding boxes (x0, y0, x1, y1) in game pixels, and the
    /// element's shift in game pixels from its original position.
    boxes: Vec<((f32, f32, f32, f32), f32)>,
}

impl HudLayout {
    /// The layout of the frame in `tiles` and `palette` for `view`. Empty
    /// (nothing moves) unless the view puts the HUD at the edges.
    pub fn new(tiles: &[u8], palette: &[u8], view: &View) -> Self {
        if !Self::needed(view) {
            return HudLayout::default();
        }
        Self::with_planes(&Planes::of(tiles, palette, view), view)
    }

    /// Whether `view` moves any polygons with the HUD (else the layout is
    /// empty, and `new` and `with_planes` cost nothing).
    pub fn needed(view: &View) -> bool {
        view.hud == Hud::Edges && view.pad > 0.0 && (view.hud_element_windows != 0 || view.hud_depths[0] != 0)
    }

    /// [`HudLayout::new`] from the frame's [`Planes`].
    pub fn with_planes(planes: &Planes, view: &View) -> Self {
        if !Self::needed(view) {
            return HudLayout::default();
        }
        let mut boxes: Vec<_> = planes
            .elements(view)
            .iter()
            .map(|(members, s)| {
                let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
                for c in members {
                    let (cx, cy) = (c % CELLS_X, c / CELLS_X);
                    (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx + 1), y1.max(cy + 1));
                }
                // The tile layer puts original x at x + s in the extended
                // layer, which is game x + pad.
                ((x0 as f32 * 8.0, y0 as f32 * 8.0, x1 as f32 * 8.0, y1 as f32 * 8.0), *s as f32 - view.pad)
            })
            .collect();
        // Sliding pieces carry polygons too. (One that settles is an element
        // as well, whose shift it goes to.)
        for b in planes.slides.bands() {
            let of = b.bounds();
            let element = boxes.iter().position(|e| b.settles() && within(of, centre(e.0)));
            let standing = element.map_or(view.pad, |i| boxes.swap_remove(i).1 + view.pad);
            boxes.push((of, b.shift(view, standing.round() as usize) as f32 - view.pad));
        }
        HudLayout { boxes }
    }

    /// Shift in game pixels for a polygon centred at (`x`, `y`): that of
    /// the smallest HUD element containing the point, else none.
    fn shift_at(&self, x: f32, y: f32) -> f32 {
        let area = |b: &(f32, f32, f32, f32)| (b.2 - b.0) * (b.3 - b.1);
        self.boxes
            .iter()
            .filter(|(b, _)| x >= b.0 && x < b.2 && y >= b.1 && y < b.3)
            .min_by(|a, b| area(&a.0).total_cmp(&area(&b.0)))
            .map_or(0.0, |&(_, dx)| dx)
    }

    /// Shift for a HUD model with box `b`: that of the 2D element its centre
    /// is in, else that of the elements whose centres it covers (a bar longer
    /// than its label) when they agree, else none.
    fn shift_under(&self, b: Box2) -> f32 {
        let (x, y) = centre(b);
        if self.boxes.iter().any(|(e, _)| within(*e, (x, y))) {
            return self.shift_at(x, y);
        }
        self.shift_where(|e| within(b, centre(e))).unwrap_or(0.0)
    }

    /// The shift of the elements whose box `is` picks: None when there are
    /// none, or they move apart.
    fn shift_where(&self, is: impl Fn(Box2) -> bool) -> Option<f32> {
        let mut picked = self.boxes.iter().filter(|(e, _)| is(*e)).map(|&(_, dx)| dx);
        let first = picked.next()?;
        picked.all(|dx| dx == first).then_some(first)
    }

    /// Move the HUD models at `view`'s listed depths ([`View::hud_depths`]).
    /// A model is one object block's polygons at the depth, and is a HUD one
    /// when any of them is exactly flat to the screen: scenery reaches such a
    /// depth only tilted, or by a rare chance. It moves whole, by its box, or
    /// by its window's clip box where that is smaller than the screen (a
    /// radar's lines run past its frame). One nearly as wide as the screen (a
    /// fade) stays.
    fn anchor_depths(&self, polys: &mut [crate::raster::Poly], view: &View) {
        // The models placed so far: the box each had, and its shift.
        let mut placed: Vec<(Box2, f32)> = Vec::new();
        for &entry in view.hud_depths.iter().take_while(|&&e| e != 0) {
            let entry = entry as usize;
            let models = depth_models(polys, entry);
            // Rounded as the tile layer rounds (`View::hud_x`).
            let rounded = |dx: f32| if dx == 0.0 { 0.0 } else { dx + view.pad - view.pad.round() };
            let shift = |b: Box2| {
                match (entry & romset::HUD_DEPTH_THIRD != 0, entry & romset::HUD_DEPTH_BESIDE != 0) {
                    (false, false) => return rounded(self.shift_under(b)),
                    (false, true) => return placed.iter().find(|(o, _)| lies_on(b, *o)).map_or(0.0, |&(_, dx)| dx),
                    (true, _) => {}
                }
                let base = models
                    .values()
                    .copied()
                    .filter(|&o| area(o) > area(b) && within(o, centre(b)))
                    .max_by(|a, b| area(*a).total_cmp(&area(*b)))
                    .unwrap_or(b);
                // Beside a tile element, with it: the hearts next to `vcop`'s
                // cylinder stay in the middle while a message joins them.
                let beside = |e: Box2| {
                    e.0 < base.2 + HUD_MODEL_REACH
                        && base.0 < e.2 + HUD_MODEL_REACH
                        && e.1 < base.3 + HUD_MODEL_REACH
                        && base.1 < e.3 + HUD_MODEL_REACH
                };
                match self.shift_where(beside) {
                    Some(dx) if entry & romset::HUD_DEPTH_BESIDE != 0 => rounded(dx),
                    _ => third_offset(view, centre(base).0) as f32 - view.pad.round(),
                }
            };
            let moves: std::collections::BTreeMap<_, _> = models.iter().map(|(k, &m)| (*k, shift(m))).collect();
            placed.extend(models.iter().map(|(k, &m)| (m, moves[k])));
            for p in polys.iter_mut().filter(|p| at_depth(entry, p)) {
                if let Some(&dx) = moves.get(&(p.block, p.window)) {
                    shift_poly(p, dx);
                }
            }
        }
    }

    /// Move the polygons at `view`'s HUD depths, and those in its element HUD windows with the HUD element each
    /// lies in (a polygon in no element stays), before `raster::place`.
    pub fn anchor(&self, polys: &mut [crate::raster::Poly], view: &View) {
        if view.hud_element_windows & (1 << SCREEN_POLYS) != 0 {
            anchor_screen_polys(polys, view);
        }
        if view.hud_depths[0] != 0 && Self::needed(view) {
            self.anchor_depths(polys, view);
        }
        if self.boxes.is_empty() {
            return;
        }
        let lone = lone_polys(polys, view);
        let element = |p: &crate::raster::Poly| {
            let named = p.window < FINE_ROWS && view.hud_element_windows & (1 << p.window) != 0;
            named || lone(p)
        };
        for p in polys.iter_mut().filter(|p| element(p)) {
            let (x0, x1, y0, y1) = p.points.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |a, v| {
                (a.0.min(v.x), a.1.max(v.x), a.2.min(v.y), a.3.max(v.y))
            });
            let dx = self.shift_at((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            shift_poly(p, dx);
        }
    }
}

/// Picks the polygons alone in their window that `view`'s
/// [`LONE_POLY_WINDOWS`] and [`LONE_BOXED_POLY_WINDOWS`] stand for.
fn lone_polys(polys: &[crate::raster::Poly], view: &View) -> impl Fn(&crate::raster::Poly) -> bool + use<> {
    let lone = view.hud_element_windows & (1 << LONE_POLY_WINDOWS) != 0;
    let boxed = view.hud_element_windows & (1 << LONE_BOXED_POLY_WINDOWS) != 0;
    let mut count = std::collections::HashMap::<usize, usize>::new();
    if lone || boxed {
        for p in polys {
            *count.entry(p.window).or_default() += 1;
        }
    }
    move |p| {
        let all = p.clip.0 <= 0.0 && p.clip.1 <= 0.0 && p.clip.2 >= WIDTH as f32 && p.clip.3 >= HEIGHT as f32;
        p.window >= 1 && count.get(&p.window) == Some(&1) && (boxed || (lone && all))
    }
}

/// A box (x0, y0, x1, y1) in game pixels.
type Box2 = (f32, f32, f32, f32);

/// Whether a polygon is at a [`romset::HUD_DEPTH`] entry's depth.
fn at_depth(entry: usize, p: &crate::raster::Poly) -> bool {
    let first = entry & ((1 << romset::HUD_DEPTH_SPAN_SHIFT) - 1);
    let last = first + (entry >> romset::HUD_DEPTH_SPAN_SHIFT & 63);
    let k = p.key * 1000.0;
    k > first as f32 - 0.5 && k < last as f32 + 0.5
}

/// The HUD models at an entry's depth, by object block and window, and the
/// box of each ([`HudLayout::anchor_depths`]).
fn depth_models(polys: &[crate::raster::Poly], entry: usize) -> std::collections::BTreeMap<(u32, usize), Box2> {
    // Per model: its box, and whether a polygon of it is flat.
    let mut models = std::collections::BTreeMap::<(u32, usize), (Box2, bool)>::new();
    for p in polys.iter().filter(|p| at_depth(entry, p)) {
        let (m, flat) = models.entry((p.block, p.window)).or_insert(((f32::MAX, f32::MAX, f32::MIN, f32::MIN), false));
        let (mut near, mut far) = (f32::MIN, f32::MAX);
        for v in &p.points {
            *m = (m.0.min(v.x), m.1.min(v.y), m.2.max(v.x), m.3.max(v.y));
            (near, far) = (near.max(v.iz), far.min(v.iz));
        }
        *flat |= near - far <= near * FLAT_TOLERANCE;
        if !full_width(p.clip) {
            *m = p.clip;
        }
    }
    models.retain(|_, (b, flat)| *flat && b.2 - b.0 < WIDTH as f32 * HUD_MODEL_MAX_WIDTH);
    // The part on the screen counts: a marker at a map's bottom edge may
    // reach below it.
    let on_screen = |b: Box2| (b.0, b.1.clamp(0.0, HEIGHT as f32), b.2, b.3.clamp(0.0, HEIGHT as f32));
    models.into_iter().map(|(k, (b, _))| (k, on_screen(b))).collect()
}

/// The polygons of the HUD models at `view`'s listed depths
/// ([`View::hud_depths`]), of a map drawn flat ([`SCREEN_POLYS`]) and of a
/// needle in a window of its own ([`LONE_POLY_WINDOWS`]), each by its object
/// block and texture header: so they are known again in the same frame drawn from another camera, where
/// they are at no such depth. A model that would go with another and is on
/// none (the flash of a shot at the depth of `vcop`'s bar) is not one.
pub fn hud_model_parts(polys: &[crate::raster::Poly], view: &View) -> std::collections::HashSet<(u32, [u16; 4])> {
    let (mut parts, mut found) = (std::collections::HashSet::new(), Vec::<Box2>::new());
    for &entry in view.hud_depths.iter().take_while(|&&e| e != 0) {
        let entry = entry as usize;
        let mut models = depth_models(polys, entry);
        if entry & romset::HUD_DEPTH_THIRD == 0 && entry & romset::HUD_DEPTH_BESIDE != 0 {
            models.retain(|_, b| found.iter().any(|&o| lies_on(*b, o)));
        }
        let of = |p: &&crate::raster::Poly| at_depth(entry, p) && models.contains_key(&(p.block, p.window));
        parts.extend(polys.iter().filter(of).map(|p| (p.block, p.header)));
        found.extend(models.values());
    }
    if view.hud_element_windows & (1 << SCREEN_POLYS) != 0 {
        if let Some(mine) = screen_polys(polys) {
            parts.extend(polys.iter().filter(|p| mine(p) || rev_needle(p)).map(|p| (p.block, p.header)));
        }
    }
    // (A large one alone in its window is scenery.)
    let lone = lone_polys(polys, view);
    let small = |p: &crate::raster::Poly| {
        let e = p.points.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |e: Box2, v| {
            (e.0.min(v.x), e.1.min(v.y), e.2.max(v.x), e.3.max(v.y))
        });
        (e.2 - e.0).max(e.3 - e.1) < WIDTH as f32 * NEEDLE_MAX
    };
    parts.extend(polys.iter().filter(|p| lone(p) && small(p)).map(|p| (p.block, p.header)));
    parts
}

/// The share of the screen's width that a needle's length stays under.
const NEEDLE_MAX: f32 = 0.25;

fn area(b: Box2) -> f32 {
    (b.2 - b.0) * (b.3 - b.1)
}

/// Whether a model at `b` is on a larger one (or one its size) at `on`.
fn lies_on(b: Box2, on: Box2) -> bool {
    area(on) >= area(b) && within(on, centre(b))
}

fn centre(b: Box2) -> (f32, f32) {
    ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)
}

fn within(b: Box2, (x, y): (f32, f32)) -> bool {
    x >= b.0 && x < b.2 && y >= b.1 && y < b.3
}

/// Whether a clip box spans the game's whole width.
fn full_width(clip: Box2) -> bool {
    clip.0 <= 1.0 && clip.2 >= WIDTH as f32 - 1.0
}

/// The largest spread of 1/z, as a share of it, over a polygon that is flat
/// to the screen (HUD ones measure under it; tilted ones from 0.05 up).
const FLAT_TOLERANCE: f32 = 1e-4;

/// The share of the screen's width from which a model at a HUD depth is a
/// fade or a backdrop, not a gauge.
const HUD_MODEL_MAX_WIDTH: f32 = 0.75;

/// How near (game pixels, a tile) a tile element is to a model for it to be
/// beside it (`romset::hud_depth_beside`).
const HUD_MODEL_REACH: f32 = 8.0;

/// Sort depths under this count as 0 for [`SCREEN_POLYS`] (the map's are
/// under 0.0005; the nearest scene polygon seen is at 0.04).
const SCREEN_DEPTH: f32 = 1e-3;

/// The sort depth of the radar's flat polygons beside the map (`daytona`'s
/// dark square and its car marker: the frame's blocks after the map's),
/// and how far from it they may be.
const RADAR_DEPTH: f32 = 1.5;
const RADAR_DEPTH_TOLERANCE: f32 = 1e-3;

/// The sort depth of the rev counter's needle (`daytona`: one flat yellow
/// polygon under the tile gauge, which stays in the middle with it).
const REV_NEEDLE_DEPTH: f32 = 0.3;

/// Whether a polygon is that needle: at its depth all over, untextured and small.
fn rev_needle(p: &crate::raster::Poly) -> bool {
    let (x0, x1) = extent(std::iter::once(p));
    let flat = p.points.iter().all(|v| (v.iz * REV_NEEDLE_DEPTH - 1.0).abs() < 1e-3);
    p.texture.is_none()
        && (p.key - REV_NEEDLE_DEPTH).abs() < RADAR_DEPTH_TOLERANCE
        && flat
        && x1 - x0 < WIDTH as f32 * NEEDLE_MAX
}

/// How far (game pixels) a radar polygon may reach outside the map's
/// columns and still go with it.
const RADAR_REACH: f32 = 24.0;

/// The sideways extent of polygons.
fn extent<'a>(it: impl Iterator<Item = &'a crate::raster::Poly>) -> (f32, f32) {
    it.flat_map(|p| p.points.iter()).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.x), a.1.max(v.x)))
}

/// Picks the flat polygons at sort depth 0 ([`SCREEN_POLYS`]: a map and its
/// markers) and the radar's beside them; None when there are none.
fn screen_polys(polys: &[crate::raster::Poly]) -> Option<impl Fn(&crate::raster::Poly) -> bool + use<>> {
    let screen = |p: &crate::raster::Poly| p.texture.is_none() && p.key.abs() < SCREEN_DEPTH;
    let (map_lo, map_hi) = extent(polys.iter().filter(|p| screen(p)));
    let radar = move |p: &crate::raster::Poly| {
        p.texture.is_none()
            && (p.key - RADAR_DEPTH).abs() < RADAR_DEPTH_TOLERANCE
            && p.points.iter().all(|v| v.x >= map_lo - RADAR_REACH && v.x <= map_hi + RADAR_REACH)
    };
    (map_lo <= map_hi).then_some(move |p: &crate::raster::Poly| screen(p) || radar(p))
}

/// The flat polygons at sort depth 0 ([`SCREEN_POLYS`]) move together, by
/// the third of the screen their group's box centre is in (`View::hud_shift`),
/// so a map and its markers keep their layout. A depth of 0 comes only
/// from a game's HUD art: scene polygons sort at their camera depth. The
/// flat polygons at depth 1.5 over the same columns (the radar square above
/// the map, drawn by the game in the radar's own frame, whose corners are
/// tiles) go with them, so the radar, CONDITION box and map stay one column.
fn anchor_screen_polys(polys: &mut [crate::raster::Poly], view: &View) {
    let Some(mine) = screen_polys(polys) else { return };
    let (lo, hi) = extent(polys.iter().filter(|p| mine(p)));
    let dx = if view.hud == Hud::Edges { third_offset(view, (lo + hi) / 2.0) as f32 - view.pad.round() } else { 0.0 };
    if dx == 0.0 {
        return;
    }
    for p in polys.iter_mut().filter(|p| mine(p)) {
        shift_poly(p, dx);
    }
}

/// Move a polygon `dx` game pixels sideways: its points, its motion data
/// (as if the shift was the same in the previous image) and its window's
/// clip box, unless that spans the whole width (`raster::place` widens
/// those): a needle clipped to a box over its dial would otherwise move out
/// of it and vanish.
fn shift_poly(p: &mut crate::raster::Poly, dx: f32) {
    for v in &mut p.points {
        v.x += dx;
    }
    for h in &mut p.prev {
        h[0] += dx * h[2];
    }
    if !full_width(p.clip) {
        p.clip.0 += dx;
        p.clip.2 += dx;
    }
}

#[cfg(test)]
mod tests {
    /// Palette RAM whose tile column is `f(c)` in every channel.
    fn tile_column(f: impl Fn(usize) -> u8) -> Vec<u8> {
        let mut p = vec![0u8; 0x2_0000];
        for ch in 0..3 {
            for c in 0..32 {
                p[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = f(c);
            }
        }
        p
    }

    /// `daytona`'s TWIN tables (`(10c + 201) >> 1`) have a pedestal of 100;
    /// a curve (`srallyc`'s), a column short of 255 or empty RAM none.
    #[test]
    fn black_pedestal_of_linear_tables() {
        let day = tile_column(|c| if c == 0 { 0 } else { ((10 * c + 201) >> 1) as u8 });
        assert_eq!(super::black_pedestal(&day), Some(100.0));
        let curve = tile_column(|c| (255.0 * (c as f32 / 31.0).sqrt()) as u8);
        assert_eq!(super::black_pedestal(&curve), None);
        let short = tile_column(|c| if c == 0 { 0 } else { (64 + c * 9 / 2) as u8 });
        assert_eq!(super::black_pedestal(&short), None);
        assert_eq!(super::black_pedestal(&vec![0; 0x2_0000]), None);
        let mut rgb = vec![0, 100, 105, 255];
        super::lift_black(&mut rgb, 100.0);
        assert_eq!(rgb, [0, 0, 8, 255]);
    }

    /// Palette RAM whose three channel tables are `f(c, l)` (component,
    /// luma column), for columns 0-63 (the rest 0).
    fn tables(f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let mut p = vec![0u8; 0x2_0000];
        for ch in 0..3 {
            for c in 0..32 {
                for l in 0..64 {
                    p[0x1_0000 + ch * 0x4000 + (c * 256 + l) * 2] = f(c, l);
                }
            }
        }
        p
    }

    /// `vf2`'s ramp: `p + 0.2246 c l` (clipped at 255), 0 for component or
    /// column 0.
    fn ramp(p: f32) -> impl Fn(usize, usize) -> u8 {
        move |c, l| if c == 0 || l == 0 { 0 } else { (p + 0.2246 * (c * l) as f32).min(255.0).round() as u8 }
    }

    /// A ramp from 64 (with junk in the rows above 27) has a floor, in each
    /// channel and at its own level where the channels' differ
    /// (`fvipers`); a ramp from nothing (`doa`'s), a gamma curve
    /// (`topskatr`'s, `srallyc`'s), rows that alternate with junk
    /// (`lastbrnx`'s) and empty tables have none.
    #[test]
    fn solid_floor_is_found_in_clean_ramps_only() {
        let mut vf2 = tables(ramp(64.0));
        for c in 28..32 {
            for l in 0..64 {
                vf2[0x1_0000 + (c * 256 + l) * 2] = (l * 3 % 200) as u8;
            }
        }
        let f = super::solid_floor(&vf2).unwrap();
        assert!(f.iter().all(|f| (f - 64.0).abs() < 1.0), "{f:?}");
        let mut tinted = tables(ramp(64.0));
        tinted[0x1_8000..0x1_c000].copy_from_slice(&tables(ramp(54.0))[0x1_8000..0x1_c000]);
        let f = super::solid_floor(&tinted).unwrap();
        assert!((f[0] - 64.0).abs() < 1.0 && (f[2] - 54.0).abs() < 1.0, "{f:?}");
        assert_eq!(super::solid_floor(&tables(ramp(0.0))), None);
        assert_eq!(super::solid_floor(&tables(ramp(8.0))), None);
        let curve = tables(|c, l| (255.0 * ((c * l) as f32 / 1953.0).sqrt()) as u8 / 2 + 22);
        assert_eq!(super::solid_floor(&curve), None);
        let junky = tables(|c, l| if c % 2 == 0 { ramp(40.0)(c, l) } else { (c * 7 + l * 3) as u8 });
        assert_eq!(super::solid_floor(&junky), None);
        assert_eq!(super::solid_floor(&vec![0; 0x2_0000]), None);
        assert_eq!(super::solid_floor(&[]), None);
        // Channels on floors far apart are not one calibration.
        let mut apart = tables(ramp(64.0));
        apart[0x1_8000..0x1_c000].copy_from_slice(&tables(ramp(20.0))[0x1_8000..0x1_c000]);
        assert_eq!(super::solid_floor(&apart), None);
    }

    /// A tile column's floor is the line's value at component 0 (`vf2`'s
    /// 68, 72 ... 202: 63.5); a curve has none.
    #[test]
    fn tile_floor_of_a_straight_column() {
        let vf2 = tile_column(|c| if c == 0 { 0 } else { (63.5 + 4.48 * c as f32).round() as u8 });
        assert!((super::tile_floor(&vf2).unwrap() - 63.5).abs() < 0.6);
        let curve = tile_column(|c| (255.0 * (c as f32 / 31.0).sqrt()) as u8);
        assert_eq!(super::tile_floor(&curve), None);
        assert_eq!(super::tile_floor(&[]), None);
    }

    /// Tile colours go through a curved column (`srallyc`'s backdrop, issue
    /// #44) but not a floored straight line, an unfilled column or a short
    /// palette: those keep the palette's own 5-bit value.
    #[test]
    fn tile_colours_go_through_a_curve_only() {
        let entry = 6 | 11 << 5 | 24 << 10;
        let own = super::rgb(entry);
        let curve = tile_column(|c| (255.0 * (c as f32 / 31.0).sqrt()) as u8);
        let t = super::TileTable::of(&curve, false);
        assert!(t.is_curve());
        let sqrt = |c: f32| (255.0 * (c / 31.0).sqrt()) as u8;
        assert_eq!(t.rgb(entry), [sqrt(6.0), sqrt(11.0), sqrt(24.0)]);
        assert_ne!(t.rgb(entry), own);
        let vf2 = tile_column(|c| if c == 0 { 0 } else { (63.5 + 4.48 * c as f32).round() as u8 });
        assert_eq!(super::TileTable::of(&vf2, false).rgb(entry), own);
        assert_eq!(super::TileTable::of(&tile_column(|_| 0), false).rgb(entry), own);
        assert_eq!(super::TileTable::of(&[], false).rgb(entry), own);
    }

    /// On the original board (`lifted`) a column that is a line over a
    /// black pedestal (`daytona` TWIN: 100) takes tile colours through it,
    /// so the frame lift makes them a straight ramp again, not crushed; the
    /// same column with no lift (another board's `doa`-like line from 64)
    /// keeps the palette's own values.
    #[test]
    fn tile_colours_go_through_a_pedestal_column_where_lifted() {
        let line =
            |p: f32| tile_column(move |c| if c == 0 { 0 } else { (p + (255.0 - p) * c as f32 / 31.0).round() as u8 });
        let twin = line(100.0);
        // A dark sky component (3 of 31), a mid one and a bright one.
        let entry = 3 | 12 << 5 | 28 << 10;
        let own = super::rgb(entry);
        let t = super::TileTable::of(&twin, true);
        assert!(t.is_curve() && t.is_pedestal());
        let through = t.rgb(entry);
        assert_ne!(through, own);
        // Through the column the pedestal is there for the lift to take off.
        assert!(through.iter().all(|&v| v >= 100));
        let mut lifted = through;
        super::lift_black(&mut lifted, 100.0);
        for (got, c) in lifted.iter().zip([3.0f32, 12.0, 28.0]) {
            assert!((*got as f32 - c * 255.0 / 31.0).abs() < 4.0, "{lifted:?}");
        }
        assert!(lifted[0] > 0, "component 3 must not be crushed to 0");
        // The same palette's own value would have been crushed.
        let mut crushed = own;
        super::lift_black(&mut crushed, 100.0);
        assert_eq!(crushed[0], 0);
        // No lift on the board: the palette's own value, as for a floor.
        let t = super::TileTable::of(&twin, false);
        assert!(!t.is_pedestal());
        assert_eq!(t.rgb(entry), own);
        let doa = line(64.0);
        assert_eq!(super::TileTable::of(&doa, false).rgb(entry), own);
        // Lifted, but a column that is no pedestal line (a curve): the
        // curve case, not the pedestal one.
        let curve = tile_column(|c| (255.0 * (c as f32 / 31.0).sqrt()) as u8);
        assert!(!super::TileTable::of(&curve, true).is_pedestal());
        assert!(super::TileTable::of(&curve, true).is_curve());
    }

    /// The floor comes off covered pixels only, never below 0, with no
    /// stretch.
    #[test]
    fn lower_floor_takes_it_off_covered_pixels() {
        let mut rgb = vec![10, 64, 200, 255, 255, 255];
        super::lower_floor(&mut rgb, &[true, false], [64.0, 64.0, 54.0]);
        assert_eq!(rgb, [0, 0, 146, 255, 255, 255]);
        let mut same = rgb.clone();
        super::lower_floor(&mut same, &[true, true], [0.0; 3]);
        assert_eq!(same, rgb);
    }

    /// The floor is decided on the first frame, kept while the tables
    /// change (a fade through states that are no ramp), and decided again
    /// once they have held still for FLOOR_SETTLE frames.
    #[test]
    fn the_floor_holds_through_a_fade() {
        let (clean, white) = (tables(ramp(64.0)), tables(|c, _| if c == 0 { 0 } else { 255 }));
        let mut t = super::FloorTracker::default();
        assert!((t.update(&clean)[0] - 64.0).abs() < 1.0);
        // Faded: every frame differs, the floor stays.
        for i in 0..100usize {
            let mut p = if i % 2 == 0 { white.clone() } else { tables(|c, l| (c * l / 8) as u8) };
            p[0x1_0000 + 7] = i as u8;
            assert!((t.update(&p)[0] - 64.0).abs() < 1.0, "frame {i}");
        }
        // Still on the white tables: the floor stays through the settle
        // time (the first frame is the change), then goes.
        for i in 0..super::FLOOR_SETTLE {
            assert!(t.update(&white)[0] > 0.0, "frame {i}");
        }
        assert_eq!(t.update(&white), [0.0; 3]);
        // And back to the ramp: found again after it holds still.
        let mut f = [0.0; 3];
        for _ in 0..=super::FLOOR_SETTLE {
            f = t.update(&clean);
        }
        assert!((f[0] - 64.0).abs() < 1.0);
    }

    /// An anchored HUD polygon's previous position moves with it.
    #[test]
    fn anchor_moves_motion_too() {
        use crate::raster::{Poly, SVtx};
        let v = |x, y| SVtx { x, y, iz: 0.5, uz: 0.0, vz: 0.0 };
        let mut p = vec![Poly {
            points: vec![v(10.0, 10.0), v(20.0, 10.0), v(20.0, 20.0)],
            key: 1.0,
            window: 1,
            clip: (0.0, 0.0, 496.0, 384.0),
            texture: None,
            colour: [0; 3],
            luma: 0,
            checker: false,
            header: [0; 4],
            block: 0,
            at: 0,
            shadow: false,
            prev: vec![[22.0, 20.0, 2.0], [42.0, 20.0, 2.0], [42.0, 40.0, 2.0]],
            lit: Vec::new(),
            pixel: None,
            lit_range: [0, 255],
            fine: false,
            lamp: None,
        }];
        let mut view = View::new(768, 16.0 / 9.0, Hud::Center);
        view.hud_element_windows = 1 << 1;
        HudLayout { boxes: vec![((0.0, 0.0, 100.0, 100.0), -7.0)] }.anchor(&mut p, &view);
        assert_eq!(p[0].points[0].x, 3.0);
        assert_eq!(p[0].prev.iter().map(|h| h[0] / h[2]).collect::<Vec<_>>(), [4.0, 14.0, 14.0]);
    }

    /// Depth-0 flat polygons ([`SCREEN_POLYS`]) move as one group by their
    /// box's third; textured ones and ones with a scene depth stay.
    #[test]
    fn anchor_moves_screen_polygons_as_a_group() {
        use crate::raster::{Poly, SVtx};
        let v = |x, y| SVtx { x, y, iz: 0.5, uz: 0.0, vz: 0.0 };
        let poly = |x: f32, key: f32, textured: bool| Poly {
            points: vec![v(x, 10.0), v(x + 5.0, 10.0), v(x + 5.0, 20.0)],
            key,
            window: 0,
            clip: (0.0, 0.0, 496.0, 384.0),
            texture: textured.then_some(crate::raster::Texture {
                x0: 0,
                y0: 0,
                w: 8,
                h: 8,
                mirror_x: false,
                mirror_y: false,
                bank: 0,
                translucent: false,
                luma_table: 0,
            }),
            colour: [0; 3],
            luma: 0,
            checker: false,
            header: [0; 4],
            block: 0,
            at: 0,
            shadow: false,
            prev: vec![[x * 2.0, 20.0, 2.0]],
            lit: Vec::new(),
            pixel: None,
            lit_range: [0, 255],
            fine: false,
            lamp: None,
        };
        let mut view = View::new(768, 16.0 / 9.0, Hud::Edges);
        view.hud_element_windows = 1 << SCREEN_POLYS;
        // The tile HUD's effective shift for the right third: whole pixels.
        let pad = (2.0 * view.pad).ceil() - view.pad.round();
        // A map on the right, its marker and an outline piece; a scene
        // polygon of the same place and a textured depth-0 one.
        let mut p = vec![
            poly(400.0, 0.0, false),
            poly(450.0, 0.0, false),
            poly(410.0, 3.0, false),
            poly(420.0, 0.0, true),
            poly(430.0, 0.0004, false),
        ];
        HudLayout::default().anchor(&mut p, &view);
        let x: Vec<f32> = p.iter().map(|p| p.points[0].x).collect();
        assert_eq!(x, [400.0 + pad, 450.0 + pad, 410.0, 420.0, 430.0 + pad]);
        assert_eq!(p[0].prev[0][0] / p[0].prev[0][2], 400.0 + pad);
        // The radar square above the map (depth 1.5, over the map's
        // columns) goes with it; one at that depth far from them, a
        // textured one and a scene one at another depth stay.
        let mut p = vec![
            poly(400.0, 0.0, false),
            poly(380.0, 1.5, false),
            poly(100.0, 1.5, false),
            poly(390.0, 1.5, true),
            poly(390.0, 1.9, false),
        ];
        HudLayout::default().anchor(&mut p, &view);
        let x: Vec<f32> = p.iter().map(|p| p.points[0].x).collect();
        assert_eq!(x, [400.0 + pad, 380.0 + pad, 100.0, 390.0, 390.0]);
        // Centred: nothing moves.
        let mut q = vec![poly(200.0, 0.0, false)];
        HudLayout::default().anchor(&mut q, &view);
        assert_eq!(q[0].points[0].x, 200.0);
        // At the centre view nothing moves either.
        view.hud = Hud::Center;
        let mut r = vec![poly(400.0, 0.0, false)];
        HudLayout::default().anchor(&mut r, &view);
        assert_eq!(r[0].points[0].x, 400.0);
    }

    /// A HUD polygon: the box `b` at sort depth `key` in object block
    /// `block`, its far edge `tilt` further away than its near one.
    fn hud_quad(b: (f32, f32, f32, f32), key: f32, block: u32, tilt: f32) -> crate::raster::Poly {
        use crate::raster::{Poly, SVtx};
        let v = |x, y, iz| SVtx { x, y, iz, uz: 0.0, vz: 0.0 };
        let (near, far) = (1.0 / key, (1.0 - tilt) / key);
        Poly {
            points: vec![v(b.0, b.1, near), v(b.2, b.1, near), v(b.2, b.3, far), v(b.0, b.3, far)],
            key,
            window: 1,
            clip: (0.0, 0.0, 496.0, 384.0),
            texture: None,
            colour: [0; 3],
            luma: 0,
            checker: false,
            header: [0; 4],
            block,
            at: 0,
            shadow: false,
            prev: Vec::new(),
            lit: Vec::new(),
            pixel: None,
            lit_range: [0, 255],
            fine: false,
            lamp: None,
        }
    }

    /// How far each of `polys` moves in a 21:9 view with the HUD at the
    /// edges, for a game listing `entries` whose 2D HUD has a dial at the
    /// bottom right, a label at the left and one in the middle.
    fn depth_moves(entries: &[usize], polys: &[crate::raster::Poly], hud: Hud, aspect: f32) -> Vec<f32> {
        let view = View::new(384, aspect, hud).with_hud_windows(&[], entries);
        let layout = if HudLayout::needed(&view) {
            let s = |mid: f32| third_offset(&view, mid) as f32 - view.pad;
            let boxes = [(380.0, 280.0, 470.0, 380.0), (72.0, 256.0, 104.0, 272.0), (208.0, 256.0, 248.0, 272.0)];
            HudLayout { boxes: boxes.map(|b| (b, s((b.0 + b.2) / 2.0))).to_vec() }
        } else {
            HudLayout::default()
        };
        let mut moved = polys.to_vec();
        layout.anchor(&mut moved, &view);
        moved.iter().zip(polys).map(|(m, p)| m.points[0].x - p.points[0].x).collect()
    }

    /// Models at a listed depth (`romset::hud_depth`) go with the element
    /// they lie on; others at the depth, and other depths, stay.
    #[test]
    fn depth_models_move_with_their_element() {
        let entries = [romset::hud_depth(1000, 1005), romset::hud_split(344, 96)];
        let polys = [
            hud_quad((420.0, 300.0, 440.0, 340.0), 1.0, 0, 0.0), // a needle on the dial
            hud_quad((72.0, 258.0, 152.0, 270.0), 1.003, 1, 0.0), // a bar longer than its label
            hud_quad((208.0, 258.0, 288.0, 270.0), 1.0, 2, 0.0), // one in the middle
            hud_quad((10.0, 20.0, 150.0, 40.0), 1.0, 3, 0.0),    // on no element
            hud_quad((420.0, 300.0, 440.0, 340.0), 1.0, 4, 0.05), // scenery: tilted
            hud_quad((420.0, 300.0, 440.0, 340.0), 1.007, 5, 0.0), // another depth
            hud_quad((0.0, 0.0, 496.0, 384.0), 1.0, 6, 0.0),     // a fade
            hud_quad((420.0, 370.0, 440.0, 400.0), 1.0, 7, 0.0), // reaching below the screen
        ];
        let pad = View::new(384, 21.0 / 9.0, Hud::Edges).pad.round();
        assert!(pad > 100.0);
        let moves = depth_moves(&entries, &polys, Hud::Edges, 21.0 / 9.0);
        assert_eq!(moves, [pad, -pad, 0.0, 0.0, 0.0, 0.0, 0.0, pad]);
        // The split in the same list is read as before.
        let view = View::new(384, 2.0, Hud::Edges).with_hud_windows(&[], &entries);
        assert_eq!((view.hud_split, view.hud_element_windows), ((344, 96), 0));
        // Nothing moves at 4:3 or with the HUD centred.
        for (hud, aspect) in [(Hud::Edges, 4.0 / 3.0), (Hud::Center, 21.0 / 9.0)] {
            assert_eq!(depth_moves(&entries, &polys, hud, aspect), [0.0; 8]);
        }
    }

    /// At 16:9 the side is not a whole number of pixels: a centred model
    /// stays where it is and a moved one goes by whole pixels, as tiles do.
    #[test]
    fn depth_models_round_as_the_tiles_do() {
        let polys =
            [hud_quad((208.0, 258.0, 288.0, 270.0), 1.0, 0, 0.0), hud_quad((420.0, 300.0, 440.0, 340.0), 1.0, 1, 0.0)];
        let view = View::new(384, 16.0 / 9.0, Hud::Edges);
        assert_ne!(view.pad, view.pad.round());
        let moves = depth_moves(&[romset::hud_depth(1000, 1000)], &polys, Hud::Edges, 16.0 / 9.0);
        assert!(moves[0].abs() < 1e-3, "{moves:?}");
        let tiles = third_offset(&view, 425.0) as f32 - view.pad.round();
        assert!((moves[1] - tiles).abs() < 1e-3, "{moves:?}");
    }

    /// A model moves whole, by its window's clip box when that is a part of
    /// the screen, and takes that box with it (`motoraid`'s radar lines).
    #[test]
    fn clipped_depth_models_move_by_their_window() {
        let mut lines = [
            hud_quad((390.0, 200.0, 391.0, 300.0), 0.5, 0, 0.0),
            hud_quad((300.0, 100.0, 301.0, 150.0), 0.5, 1, 0.0), // outside, its box is not
        ];
        lines.iter_mut().for_each(|p| p.clip = (380.0, 280.0, 470.0, 380.0));
        let pad = View::new(384, 21.0 / 9.0, Hud::Edges).pad.round();
        assert_eq!(depth_moves(&[romset::hud_depth(500, 500)], &lines, Hud::Edges, 21.0 / 9.0), [pad, pad]);
        let view = View::new(384, 21.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::hud_depth_third(500, 500)]);
        HudLayout::default().anchor(&mut lines, &view);
        assert_eq!((lines[1].clip.0, lines[1].clip.2), (380.0 + pad, 470.0 + pad));
    }

    /// Models with no element (`romset::hud_depth_third`) go by their own
    /// third, tilted sides included when a face is flat, and a marker with
    /// the map it is on.
    #[test]
    fn depth_models_move_by_their_third() {
        let entries = [romset::hud_depth_third(1_168_750, 1_168_750), romset::hud_depth_third(128_000, 128_000)];
        let polys = [
            hud_quad((14.0, 300.0, 40.0, 330.0), 1168.75, 0, 0.0), // a cylinder's face
            hud_quad((40.0, 290.0, 60.0, 300.0), 1168.75, 0, 0.05), // and its side
            hud_quad((320.0, 20.0, 480.0, 150.0), 128.0, 1, 0.0),  // a map on the right
            hud_quad((322.0, 60.0, 330.0, 70.0), 128.0, 2, 0.0),   // a marker in the middle third
            hud_quad((200.0, 280.0, 300.0, 380.0), 128.0, 3, 0.0), // a dial in the middle
        ];
        let pad = View::new(384, 21.0 / 9.0, Hud::Edges).pad.round();
        assert_eq!(depth_moves(&entries, &polys, Hud::Edges, 21.0 / 9.0), [-pad, -pad, pad, pad, 0.0]);
    }

    /// A `romset::hud_depth_on` model goes with the earlier entry's model it
    /// is on, a full or an empty bar's fill alike; anything else at that
    /// depth stays, over the bar too (the flash of a shot).
    #[test]
    fn depth_models_on_another_go_with_it() {
        let entries = [romset::hud_depth_third(1_201_000, 1_201_000), romset::hud_depth_on(1_200_000, 1_200_000)];
        let polys = [
            hud_quad((18.0, 52.0, 98.0, 62.0), 1201.0, 0, 0.0),
            hud_quad((18.0, 52.0, 20.0, 62.0), 1200.0, 1, 0.0),
            hud_quad((18.0, 52.0, 98.0, 62.0), 1200.0, 2, 0.0),
            hud_quad((110.0, 157.0, 169.0, 217.0), 1200.0, 3, 0.0),
            hud_quad((28.0, 27.0, 88.0, 87.0), 1200.0, 4, 0.0),
        ];
        let pad = View::new(384, 21.0 / 9.0, Hud::Edges).pad.round();
        assert_eq!(depth_moves(&entries, &polys, Hud::Edges, 21.0 / 9.0), [-pad, -pad, -pad, 0.0, 0.0]);
    }

    /// A `romset::hud_depth_beside` model goes with the element beside it:
    /// `vcop`'s cylinder stays by hearts that a message keeps in the middle.
    /// Between elements that move apart it goes by its own third, as a
    /// `romset::hud_depth_third` one always does.
    #[test]
    fn depth_models_keep_to_a_neighbour_when_asked() {
        let view = |entry| View::new(384, 21.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[entry]);
        let beside = view(romset::hud_depth_beside(1_170_000, 1_170_000));
        let third = view(romset::hud_depth_third(1_170_000, 1_170_000));
        let view = beside;
        let pad = view.pad.round();
        let hearts = ((72.0, 184.0, 416.0, 344.0), pad - view.pad);
        let coins = ((16.0, 340.0, 200.0, 370.0), -view.pad);
        let moved = |view: &View, boxes: Vec<(Box2, f32)>| {
            let mut p = [hud_quad((5.0, 273.0, 72.0, 340.0), 1170.0, 0, 0.0)];
            HudLayout { boxes }.anchor(&mut p, view);
            p[0].points[0].x - 5.0
        };
        assert!(moved(&beside, vec![hearts]).abs() < 1e-3);
        assert_eq!(moved(&third, vec![hearts]), -pad);
        assert_eq!(moved(&beside, vec![coins]), -pad);
        assert_eq!(moved(&beside, vec![hearts, coins]), -pad);
        assert_eq!(moved(&beside, vec![((90.0, 273.0, 200.0, 340.0), 0.0)]), -pad);
    }

    /// Every game's depth entries fit the view, and no other entry is read
    /// as one.
    #[test]
    fn every_games_depth_entries_fit() {
        for g in romset::games::ALL {
            let listed = g.hud_element_windows.iter().filter(|&&w| w >= romset::HUD_DEPTH).count();
            let view = View::native().with_hud_windows(g.hud_windows, g.hud_element_windows);
            assert_eq!(view.hud_depths.iter().filter(|&&d| d != 0).count(), listed, "{}", g.id);
        }
    }

    /// A flat page's edges go on to the sides: its colour, a bar that touches
    /// the edge, but not a line of text there; a picture's do not, nor any
    /// page's of a game without the entry, nor a scene's.
    #[test]
    fn a_flat_page_goes_on_to_the_sides() {
        const WHITE: [u8; 3] = [255; 3];
        const RED: [u8; 3] = [200, 0, 0];
        let view = View::new(384, 21.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::HUD_FLAT_SIDES]);
        let (side, w) = (view.side(), WIDTH + 2 * view.side());
        let mut base = vec![WHITE; WIDTH * HEIGHT];
        for y in 20..60 {
            base[y * WIDTH..][..100].fill(RED);
        }
        let mut hud = vec![None; WIDTH * HEIGHT];
        for y in 300..308 {
            hud[y * WIDTH..][..30].fill(Some([0; 3]));
        }
        let fill = |base: &[[u8; 3]], view: &View, has_3d| {
            let mut wide = vec![[0; 3]; w * HEIGHT];
            fill_flat_sides(&mut wide, base, &hud, view, has_3d);
            // The left side's and the right side's colour in some rows.
            [10, 40, 304].map(|y| {
                let (l, r) = (&wide[y * w..][..side], &wide[y * w + side + WIDTH..][..side]);
                assert!(l.iter().all(|c| *c == l[0]) && r.iter().all(|c| *c == r[0]));
                (l[0], r[0])
            })
        };
        let filled = [(WHITE, WHITE), (RED, WHITE), (WHITE, WHITE)];
        assert_eq!(fill(&base, &view, false), filled);
        assert_eq!(fill(&base, &View { hud: Hud::Page { black: true }, ..view }, true), filled);
        let black = [([0; 3], [0; 3]); 3];
        assert_eq!(fill(&base, &view, true), black, "a scene");
        assert_eq!(fill(&base, &View { hud_element_windows: 0, ..view }, false), black, "another game");
        let picture: Vec<[u8; 3]> = (0..WIDTH * HEIGHT).map(|i| [(i % 251) as u8, (i / WIDTH) as u8, 9]).collect();
        assert_eq!(fill(&picture, &view, false), black, "a picture");
    }

    /// The fine-rows selection ([`FINE_ROWS`]) keeps HUD pieces one blank
    /// cell row apart in separate elements (`daytona`'s radar corners under
    /// the POSITION box); without it they are one element and move alike.
    #[test]
    fn fine_rows_split_pieces_a_row_apart() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        // A box of text on the right at cell row 8, and a corner piece
        // under it at row 10 (row 9 blank), in the same columns.
        for cx in 45..58 {
            fill(cx, 8);
        }
        fill(50, 10);
        let mut view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        let count = |view: &View| hud_elements(&hud, view).len();
        assert_eq!(count(&view), 1);
        view.hud_element_windows = 1 << FINE_ROWS;
        let split = hud_elements(&hud, &view);
        assert_eq!(split.len(), 2);
        // Both are in the right third: each goes out by 2 * pad.
        assert!(split.iter().all(|(_, s)| *s == (2.0 * view.pad).ceil() as usize));
    }

    /// A split far outside the screen is clamped, not indexed past the grid.
    #[test]
    fn split_outside_the_screen_is_clamped() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        hud[3 * WIDTH + 5] = Some([255, 255, 255]);
        let mut view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        view.hud_split = (WIDTH * 4, HEIGHT * 4);
        assert_eq!(hud_elements(&hud, &view).len(), 1);
    }

    /// A HUD split (the game's `hud_split` entry) keeps two pieces a
    /// cell or two apart in separate elements: `daytona`'s gauge stays in the
    /// middle and its POSITION box goes to the right edge, like the radar.
    #[test]
    fn split_column_anchors_position_right_and_leaves_the_gauge() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        // The gauge's end at cell columns 36..=42, the POSITION digits from
        // 44, two cells on: within reach, as in the game.
        for cx in 36..43 {
            fill(cx, 8);
        }
        for cx in 44..58 {
            fill(cx, 7);
            fill(cx, 8);
        }
        // A line of text lower down crossing the same column: not cut.
        for cx in 36..58 {
            fill(cx, 30);
        }
        let view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        assert_eq!(hud_elements(&hud, &view).len(), 2);
        let view = view.with_hud_windows(&[], &[romset::hud_split(344, 96)]);
        assert_eq!(view.hud_split, (344, 96));
        assert_eq!(view.hud_element_windows, 0);
        let els = hud_elements(&hud, &view);
        assert_eq!(els.len(), 3);
        let low = els.iter().find(|(m, _)| m.contains(&(30 * CELLS_X + 40))).unwrap();
        assert!(low.0.contains(&(30 * CELLS_X + 50)));
        let shift_of = |col: usize| els.iter().find(|(m, _)| m.contains(&(8 * CELLS_X + col))).unwrap().1;
        assert_eq!(shift_of(40), view.pad.round() as usize);
        assert_eq!(shift_of(50), (2.0 * view.pad).ceil() as usize);
        // Text that runs across the column (a title) is not cut: with a
        // cell of it in the column, the pieces stay one element.
        let mut crossing = hud.clone();
        for y in 56..64 {
            for x in 344..352 {
                crossing[y * WIDTH + x] = Some([255, 255, 255]);
            }
        }
        assert_eq!(hud_elements(&crossing, &view).len(), 2);
        // Other games name no column: nothing is split.
        let plain = View::new(1080, 16.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::HUD_SCREEN_POLYS]);
        assert_eq!(plain.hud_split, (0, 0));
    }

    /// A word beside a tall piece (Daytona's "(C)SEGA 1994" beside the SEGA
    /// logo) goes with the tall piece; it does not pull the piece away from
    /// its edge.
    #[test]
    fn a_word_beside_a_tall_piece_follows_it() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        // The logo: cells 46..=58, rows 40..=44 (right third); the word: one
        // row, cells 30..=43 (middle third), two blank cells before the logo.
        for cy in 40..=44 {
            for cx in 46..=58 {
                fill(cx, cy);
            }
        }
        for cx in 30..=43 {
            fill(cx, 43);
        }
        let view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        let els = hud_elements(&hud, &view);
        assert_eq!(els.len(), 1);
        assert_eq!(els[0].1, (2.0 * view.pad).ceil() as usize);
    }

    /// A table (Daytona's ranking: rank, name, time in columns) keeps its
    /// columns: when joining each row's rank and name would put one row's
    /// pair in another third than the next row's (a row's name narrower, or
    /// cut off while it scrolls in), no row is joined.
    #[test]
    fn a_table_keeps_its_columns() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize, colour: [u8; 3]| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some(colour);
                }
            }
        };
        // Rank at cells 16..=18 (left third), name two cells on from 21:
        // the row at 10 has a 4-cell name (joined centre in the middle
        // third), the row at 14 a 2-cell one (joined centre left). (Three
        // rows are a table, one piece: `a_table_is_centred_whole`.)
        for (cy, last) in [(10, 24), (14, 22)] {
            for cx in 16..=18 {
                fill(cx, cy, [255, 255, 255]);
            }
            for cx in 21..=last {
                fill(cx, cy, GOLD);
            }
        }
        let view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        let els = hud_elements(&hud, &view);
        let shift_of = |cx: usize, cy: usize| els.iter().find(|(m, _)| m.contains(&(cy * CELLS_X + cx))).unwrap().1;
        for cy in [10, 14] {
            assert_eq!(shift_of(17, cy), 0, "rank of row {cy}");
            assert_eq!(shift_of(22, cy), view.pad.round() as usize, "name of row {cy}");
        }
    }

    /// A line of text with wide gaps between its words ("CREDIT      0",
    /// slid across the screen by the game) moves as one piece by its
    /// centre; a line across the whole screen stays centred; pieces too far
    /// apart, on another row or taller than a line keep their own thirds.
    #[test]
    fn a_line_of_words_moves_as_one_piece() {
        let blank = || vec![None; WIDTH * HEIGHT];
        let fill = |hud: &mut Vec<Option<[u8; 3]>>, cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        let view = View::new(1080, 16.0 / 9.0, Hud::Edges);
        let (mid, far) = (view.pad.round() as usize, (2.0 * view.pad).ceil() as usize);
        let shifts = |hud: &Vec<Option<[u8; 3]>>, view: &View| -> Vec<usize> {
            let mut v: Vec<usize> = hud_elements(hud, view).iter().map(|e| e.1).collect();
            v.sort();
            v
        };
        // "CREDIT" (cells 30..36) and "0" (cell 39), three blank cells
        // between: the line's centre is in the middle third; both move by pad.
        let mut hud = blank();
        for cx in 30..36 {
            fill(&mut hud, cx, 40);
        }
        fill(&mut hud, 39, 40);
        assert_eq!(hud_elements(&hud, &view).len(), 1);
        assert_eq!(shifts(&hud, &view), vec![mid]);
        // A word gap wider than WORD_GAP: two pieces, each by its own third.
        let mut apart = blank();
        for cx in 30..36 {
            fill(&mut apart, cx, 40);
        }
        fill(&mut apart, 36 + WORD_GAP as usize + 1 + 10, 40);
        assert_eq!(shifts(&apart, &view), vec![mid, far]);
        // The same words on different rows are not a line.
        let mut rows = blank();
        for cx in 30..36 {
            fill(&mut rows, cx, 40);
        }
        for cx in 44..46 {
            fill(&mut rows, cx, 44);
        }
        assert_eq!(hud_elements(&rows, &view).len(), 2);
        // A line across the whole screen (words in all three thirds) stays
        // in the middle.
        let mut wide = blank();
        for start in [1, 10, 19, 28, 37] {
            for cx in start..start + 6 {
                fill(&mut wide, cx, 3);
            }
        }
        assert_eq!(hud_elements(&wide, &view).len(), 1);
        assert_eq!(shifts(&wide, &view), vec![mid]);
        // Two lines two cell rows apart are one piece already; a word on the
        // lower one, past a gap, still goes with it ("INSERT COIN(S)" over
        // "CREDIT      0").
        let mut stack = blank();
        for cx in 30..44 {
            fill(&mut stack, cx, 40);
        }
        for cx in 38..44 {
            fill(&mut stack, cx, 42);
        }
        fill(&mut stack, 47, 42);
        assert_eq!(hud_elements(&stack, &view).len(), 1);
        // A tall piece (a gauge, over LINE_ROWS rows) does not join a line beside it.
        let mut tall = blank();
        for cy in 20..20 + LINE_ROWS as usize + 1 {
            for cx in 4..8 {
                fill(&mut tall, cx, cy);
            }
        }
        for cx in 11..14 {
            fill(&mut tall, cx, 21);
        }
        assert_eq!(hud_elements(&tall, &view).len(), 2);
        // But a tall piece across the screen is centred anyway: a word beside
        // it joins it (topskatr's CREDIT line sits under an empty table).
        let mut table = blank();
        for cy in 20..26 {
            for cx in 0..46 {
                fill(&mut table, cx, cy);
            }
        }
        for cx in 49..53 {
            fill(&mut table, cx, 22);
        }
        assert_eq!(hud_elements(&table, &view).len(), 1);
        // The HUD split still parts a line's words: POSITION and the gauge.
        let split = view.with_hud_windows(&[], &[romset::hud_split(344, 96)]);
        let mut pos = blank();
        for cx in 36..43 {
            fill(&mut pos, cx, 8);
        }
        for cx in 44..58 {
            fill(&mut pos, cx, 8);
        }
        assert_eq!(hud_elements(&pos, &split).len(), 2);
        assert_eq!(hud_elements(&pos, &view).len(), 1);
    }

    /// A made-up HUD: per word its cells (first and last column, first and
    /// last row) and colour. Returns how far each moves at 21:9 (-1 to the
    /// left edge, 0 in the middle, 1 to the right).
    fn word_moves(words: &[([usize; 4], [u8; 3])]) -> Vec<i32> {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for &([x0, x1, y0, y1], colour) in words {
            for y in y0 * 8..(y1 + 1) * 8 {
                for x in x0 * 8..((x1 + 1) * 8).min(WIDTH) {
                    // (Letters have holes.)
                    if (x % 8, y % 8) != (3, 3) {
                        hud[y * WIDTH + x] = Some(colour);
                    }
                }
            }
        }
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let elements = hud_elements(&hud, &view);
        let pad = view.pad.round() as i32;
        words
            .iter()
            .map(|&([x0, _, y0, _], _)| {
                let e = elements.iter().find(|(m, _)| m.contains(&(y0 * CELLS_X + x0))).unwrap();
                (e.1 as i32 - pad) / pad
            })
            .collect()
    }

    const RED: [u8; 3] = [255, 16, 16];
    const BLUE: [u8; 3] = [0, 80, 255];
    const GOLD: [u8; 3] = [255, 200, 0];

    /// Tall words of one line in one style ("RING OUT", a clock whose 1
    /// leaves a gap) stay together, in the middle when the line is wider than
    /// a third. Other colours or a wide gap are other labels.
    #[test]
    fn a_line_in_one_style_stays_together() {
        let ring = ([10, 31, 20, 26], RED);
        assert_eq!(word_moves(&[ring, ([34, 52, 20, 26], RED)]), [0, 0]);
        // Alone, or beside another colour, OUT goes to the right.
        assert_eq!(word_moves(&[([34, 52, 20, 26], RED)]), [1]);
        assert_eq!(word_moves(&[([8, 16, 20, 26], RED), ([20, 46, 20, 26], BLUE)]), [-1, 0]);
        // A gap of seven cells (TIME, POSITION).
        assert_eq!(word_moves(&[([8, 16, 1, 7], RED), ([24, 34, 1, 7], RED)]), [-1, 0]);
    }

    /// A short line goes where its first word, the label, goes: `rchase2`'s
    /// "CREDIT      0", with or without the blinking INSERT over it.
    #[test]
    fn a_label_and_its_number_do_not_blink_apart() {
        let credit = [([32, 42, 45, 46], GOLD), ([49, 50, 45, 46], GOLD)];
        assert_eq!(word_moves(&credit), [0, 0]);
        assert_eq!(word_moves(&[credit[0], credit[1], ([32, 46, 43, 44], GOLD)]), [0, 0, 0]);
    }

    /// A line whose words stay together over small gaps anyway goes by its
    /// own centre, however wide it is (`zerogun`'s names at the edges).
    #[test]
    fn a_wide_line_with_small_gaps_keeps_its_edge() {
        assert_eq!(word_moves(&[([4, 11, 6, 7], BLUE), ([14, 29, 6, 7], BLUE)]), [-1, -1]);
    }

    /// Part of a line that is only near a block belongs to the line:
    /// `daytona`'s "INSERT COIN(S)" right above the SEGA logo.
    #[test]
    fn words_are_cut_from_the_block_beside_them() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |x: std::ops::Range<usize>, y: std::ops::Range<usize>, c| {
            y.for_each(|y| x.clone().for_each(|x| hud[y * WIDTH + x] = Some(c)));
        };
        fill(131..223, 304..327, GOLD);
        fill(264..350, 304..327, GOLD);
        fill(352..480, 330..372, BLUE);
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let elements = hud_elements(&hud, &view);
        let to = |x: usize, y: usize| elements.iter().find(|(m, _)| m.contains(&(y / 8 * CELLS_X + x / 8))).unwrap().1;
        let pad = view.pad.round() as usize;
        assert_eq!((to(140, 310), to(270, 310), to(400, 350)), (pad, pad, 2 * pad));
    }

    /// A number beside a tall block in other colours, on a line with a label
    /// further off, goes with the label (`desert`'s "SCORE       0", two
    /// cells from the compass).
    #[test]
    fn a_number_goes_with_its_label_not_the_block_beside_it() {
        let words = [([3, 7, 1, 2], GOLD), ([18, 18, 1, 2], GOLD), ([21, 40, 0, 10], BLUE)];
        let moves = word_moves(&words);
        assert_eq!((moves[0], moves[2]), (-1, 0));
        assert_eq!(moves[1], -1);
    }

    /// A ranking wider than a third is centred whole: columns with lines at
    /// the same heights, their heads, and a mark at the end of a row. What is
    /// under it (`vstriker`'s logo) is not part of it.
    #[test]
    fn a_table_is_centred_whole() {
        let mut words = Vec::new();
        for row in 0..4 {
            let y = 14 + 5 * row;
            words.push(([4, 7, y, y + 1], RED));
            words.push(([22, 28, y, y + 1], GOLD));
            words.push(([44, 52, y, y + 1], GOLD));
        }
        words.push(([4, 8, 11, 11], BLUE));
        words.push(([56, 57, 19, 20], BLUE));
        assert!(word_moves(&words).iter().all(|&m| m == 0));
        words.push(([48, 60, 34, 42], BLUE));
        assert_eq!(word_moves(&words).pop(), Some(1));
        // Two lines are no table: a race's labels on both sides.
        let two = [([2, 8, 2, 3], RED), ([2, 8, 8, 9], RED), ([50, 58, 2, 3], RED), ([50, 58, 8, 9], RED)];
        assert_eq!(word_moves(&two), [-1, -1, 1, 1]);
    }

    /// A label inside a panel, in its style, goes with it: `topskatr`'s
    /// "Total Score", four cells from a total in another colour that hangs
    /// under the rows above. One in other colours stays on its own.
    #[test]
    fn a_label_inside_a_panel_goes_with_it() {
        let panel = [([3, 40, 12, 17], RED), ([28, 40, 18, 23], GOLD)];
        let with = |c| word_moves(&[panel[0], panel[1], ([3, 23, 21, 22], c)]);
        assert_eq!(with(RED), [0, 0, 0]);
        assert_eq!(with(BLUE), [0, 0, -1]);
    }

    /// What stands at the screen's right side reaches the last column of a
    /// wide picture, at any shape: no line of the scene beside it.
    #[test]
    fn the_right_side_is_covered_at_every_shape() {
        for w in (1300..2600).step_by(7) {
            let view = View::new(720, w as f32 / 720.0, Hud::Edges);
            let last = view.hud_x((view.width as f32 - 0.5) / view.sx) as usize;
            assert!(last < WIDTH + third_offset(&view, 480.0), "{w}: column {last}");
        }
    }

    /// Two panels that mirror each other close to the middle are a pair
    /// (`manxtt`'s AT and MT); at the edges they are not.
    #[test]
    fn a_pair_of_panels_stays_together() {
        assert_eq!(word_moves(&[([8, 26, 13, 27], RED), ([35, 53, 13, 27], RED)]), [0, 0]);
        assert_eq!(word_moves(&[([1, 12, 44, 46], RED), ([49, 60, 44, 46], RED)]), [-1, 1]);
    }

    /// Life bars on both sides of a clock keep to their edges from full to
    /// nearly empty, whichever way they drain and whoever is losing: they
    /// don't jump as one starts to drain.
    #[test]
    fn life_bars_keep_their_edges_as_they_drain() {
        let clock = ([29, 32, 1, 4], GOLD);
        for (l, r) in [(18, 18), (18, 12), (9, 18), (5, 5), (1, 18), (18, 1)] {
            let to_the_edge = [([7, 7 + l - 1, 2, 3], RED), ([55 - r, 54, 2, 3], RED), clock];
            assert_eq!(word_moves(&to_the_edge)[..2], [-1, 1], "{l} {r}");
        }
        // Near the clock: full, both; then one drained towards its edge.
        assert_eq!(word_moves(&[([4, 25, 2, 3], RED), ([36, 57, 2, 3], RED), clock])[..2], [-1, 1]);
        assert_eq!(word_moves(&[([4, 11, 2, 3], RED), ([36, 57, 2, 3], RED), clock])[..2], [-1, 1]);
    }

    /// A HUD of hundreds of dots is laid out in bounded work (pairs of pieces
    /// are looked at once, not again after every cut), and every dot is in
    /// one element.
    #[test]
    fn a_dotted_map_has_every_dot_once() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for i in 0..21 * 16 {
            let (cx, cy) = (i % 21 * 3, i / 21 * 3);
            for y in cy * 8..cy * 8 + 7 {
                for x in (cx * 8..cx * 8 + 7).filter(|&x| x < WIDTH) {
                    hud[y * WIDTH + x] = Some(if i % 2 == 0 { RED } else { GOLD });
                }
            }
        }
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let mut cells: Vec<usize> = hud_elements(&hud, &view).into_iter().flat_map(|e| e.0).collect();
        cells.sort_unstable();
        let used = (0..CELLS_Y).flat_map(|y| (0..WIDTH / 8).map(move |x| y * CELLS_X + x));
        let used: Vec<usize> = used.filter(|c| hud[c / CELLS_X * 8 * WIDTH + c % CELLS_X * 8].is_some()).collect();
        assert_eq!(cells, used);
    }

    /// The colour numbers stay right as their table grows.
    #[test]
    fn colours_keep_their_numbers() {
        let mut n = Numbers::default();
        let colour = |i: u32| [i as u8, (i >> 8) as u8, (i * 7) as u8];
        let first: Vec<u32> = (0..5000).map(|i| n.of(colour(i))).collect();
        assert_eq!(first, (0..5000).collect::<Vec<_>>());
        assert!((0..5000).all(|i| n.of(colour(i)) == i && n.known[i as usize] == colour(i)));
    }

    /// Rows of a made-up HUD plane: the first, the last, and the colour at
    /// the left edge, in the middle and at the right edge.
    type CoverRows = (usize, usize, [Option<[u8; 3]>; 3]);

    /// The HUD layer of a made-up frame at 21:9.
    fn cover_layer(rows: &[CoverRows], view: &View, has_3d: bool) -> Vec<Option<[u8; 3]>> {
        let mut hud = vec![None; WIDTH * HEIGHT];
        for &(y0, y1, [l, m, r]) in rows {
            for y in y0..=y1 {
                hud[y * WIDTH..][..WIDTH].fill(m);
                hud[y * WIDTH..][..16].fill(l);
                hud[(y + 1) * WIDTH - 16..][..16].fill(r);
            }
        }
        let shift = Shifts::new(view, has_3d, || hud_elements(&hud, view).into(), None);
        place_hud(&hud, &shift, view, has_3d, &[], (&TileTable::default(), &[])).0
    }

    /// Bars, cards and fades that are flat at both side edges go on to a wide
    /// view's edges; artwork, slants, strips inside the picture and what does
    /// not reach across stay as the game drew them.
    #[test]
    fn flat_covers_reach_the_wide_edges() {
        const BLACK: Option<[u8; 3]> = Some([0; 3]);
        const WHITE: Option<[u8; 3]> = Some([255; 3]);
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let ext_w = WIDTH + (2.0 * view.pad).ceil() as usize;
        // What is at the far left and far right of a row.
        let ends = |rows: &[CoverRows], y: usize| {
            let l = cover_layer(rows, &view, true);
            (l[y * ext_w], l[(y + 1) * ext_w - 1])
        };
        let bars = [(0, 39, [BLACK; 3]), (344, 383, [BLACK, Some(GOLD), BLACK])];
        assert_eq!(ends(&bars, 10), (BLACK, BLACK));
        assert_eq!(ends(&bars, 383), (BLACK, BLACK));
        assert_eq!(ends(&bars, 200), (None, None));
        // A white card with a black foot, each row its own colour.
        let card = [(0, 324, [WHITE; 3]), (325, 383, [BLACK; 3])];
        assert_eq!(ends(&card, 100), (WHITE, WHITE));
        assert_eq!(ends(&card, 350), (BLACK, BLACK));
        // The outermost row, open at its ends, goes with the rest.
        assert_eq!(ends(&[(0, 0, [None, BLACK, None]), (1, 383, [BLACK; 3])], 0), (BLACK, BLACK));
        assert_eq!(ends(&[(0, 0, [None; 3]), (1, 383, [BLACK; 3])], 0), (None, None));
        // Artwork at an edge, in any row of the block.
        let art = [(0, 99, [BLACK; 3]), (100, 100, [BLACK, BLACK, WHITE]), (101, 383, [BLACK; 3])];
        assert_eq!(ends(&art, 10), (None, None));
        // A strip that touches neither the top nor the bottom.
        assert_eq!(ends(&[(24, 79, [BLACK; 3])], 40), (None, None));
        // A slant: the next row is mostly in the cover's colour still.
        assert_eq!(ends(&[(0, 39, [BLACK; 3]), (40, 40, [None, BLACK, BLACK])], 10), (None, None));
        // With the HUD centred too, but not on a page, without 3D, or at 4:3.
        assert_eq!(cover_layer(&bars, &View { hud: Hud::Page { black: false }, ..view }, true)[0], None);
        for hud in [Hud::Center, Hud::Edges] {
            assert_eq!(cover_layer(&bars, &View { hud, ..view }, true)[0], BLACK);
            assert_eq!(cover_layer(&bars, &View { hud, ..view }, false)[0], None);
        }
        let native = View::new(384, 4.0 / 3.0, Hud::Edges);
        assert_eq!(cover_layer(&bars, &native, true).len(), WIDTH * HEIGHT);
    }

    /// The HUD layer reaches both edges of any output size: no sliver of the
    /// scene beside a cover when the added sides are not whole game pixels.
    #[test]
    fn the_hud_layer_reaches_both_edges() {
        for (w, h) in [(3440, 1440), (2560, 1080), (1920, 1080), (1366, 768), (5120, 1440)] {
            let view = View::new(h, w as f32 / h as f32, Hud::Edges);
            let ext_w = WIDTH + (2.0 * view.pad).ceil() as usize;
            for ox in [0, view.width - 1] {
                let hx = view.hud_x((ox as f32 + 0.5) / view.sx);
                assert!(hx >= 0.0 && (hx as usize) < ext_w, "{w}x{h}: {hx}");
            }
        }
    }

    /// A checkered rectangle over the whole frame dims a wide view's sides
    /// too, wherever the HUD is; an opaque one and a smaller one do not, and
    /// it does not make a scene of what is behind it.
    #[test]
    fn a_dimmed_picture_is_dimmed_to_the_edges() {
        let left = |b: (f32, f32, f32, f32), checker: bool, hud: Hud| {
            let view = View::new(384, 21.0 / 9.0, hud);
            let mut p = [hud_quad(b, 3.0, 1, 0.0)];
            p[0].checker = checker;
            let cover = crate::raster::side_cover(&p, &view);
            let placed = crate::raster::place(&mut p, &view);
            (placed[0].points.iter().fold(f32::MAX, |a, v| a.min(v.x)).round(), cover)
        };
        let frame = (0.0, 0.0, 496.0, 384.0);
        let at_4_3 = (View::new(384, 21.0 / 9.0, Hud::Edges).pad * 384.0 * 4.0 / 3.0 / 496.0).round();
        assert_eq!(left(frame, true, Hud::Edges), (0.0, 0.0));
        assert_eq!(left((-83.0, -56.0, 579.0, 440.0), true, Hud::Edges), (0.0, 0.0));
        assert_eq!(left(frame, false, Hud::Edges).0, at_4_3);
        assert_eq!(left(frame, true, Hud::Center), (0.0, 0.0));
        assert_eq!(left((0.0, 100.0, 496.0, 300.0), true, Hud::Edges).0, at_4_3);
    }

    /// Beside a page the sides are black, not a bright backdrop colour.
    #[test]
    fn a_page_has_black_sides() {
        let (tiles, mut palette) = (vec![0u8; 0x10_0000], vec![0u8; 0x2_0000]);
        for ch in 0..3 {
            for c in 0..32 {
                palette[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = (c * 8) as u8;
            }
        }
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes());
        let base = vec![[9; 3]; WIDTH * HEIGHT];
        let at = |hud| widen_base(&tiles, &palette, false, &base, 20, hud, (None, &Pan::default()))[0];
        assert_ne!(at(Some(Hud::Edges)), [0; 3]);
        assert_eq!(at(Some(Hud::Center)), at(Some(Hud::Edges)));
        assert_eq!(at(Some(Hud::Page { black: false })), at(Some(Hud::Edges)));
        assert_eq!((at(Some(Hud::Page { black: true })), at(None)), ([0; 3], [0; 3]));
    }

    /// How much of a wide view's sides the 3D covers: none by a model in the
    /// middle, half by a floor or by one side, and only what a window shows.
    #[test]
    fn side_cover_counts_the_added_sides() {
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let cover =
            |b: (f32, f32, f32, f32), view: &View| crate::raster::side_cover(&[hud_quad(b, 1000.0, 1, 0.1)], view);
        assert_eq!(cover((100.0, 50.0, 400.0, 300.0), &view), 0.0);
        assert_eq!(cover((-300.0, -10.0, 800.0, 400.0), &view), 1.0);
        assert_eq!(cover((-300.0, 192.0, 800.0, 400.0), &view), 0.5);
        assert_eq!(cover((-300.0, -10.0, 200.0, 400.0), &view), 0.5);
        assert_eq!(cover((-300.0, -10.0, 800.0, 400.0), &View::native()), 0.0);
        let mut window = hud_quad((-300.0, -10.0, 800.0, 400.0), 1000.0, 1, 0.1);
        window.clip = (100.0, 0.0, 300.0, 384.0);
        assert_eq!(crate::raster::side_cover(&[window], &view), 0.0);
        // The same at any width: a floor that ends 100 pixels out covers all
        // of 16:9's sides and a quarter of 32:9's, and is a scene in both.
        for b in [(-100.0, -10.0, 596.0, 400.0), (-300.0, 200.0, 540.0, 400.0), (-50.0, -10.0, 520.0, 300.0)] {
            let at = [16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0].map(|a| cover(b, &View::new(384, a, Hud::Edges)));
            assert!(at[0] > 0.0 && at[0] == at[1] && at[1] == at[2], "{b:?}: {at:?}");
        }
    }

    /// The HUD of a page (tiles drawn to both side edges, no 3D at the sides)
    /// is centred; with a scene at the sides, on a backdrop, or with nothing
    /// drawn in 3D, the view stays as asked.
    #[test]
    fn a_page_centres_its_hud() {
        let mut palette = vec![0u8; 0x2_0000];
        let mut tiles = vec![0u8; 0x10_0000];
        for ch in 0..3 {
            for c in 0..32 {
                palette[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = (c * 8) as u8;
            }
        }
        let quad = |x0: f32, x1: f32| hud_quad((x0, 0.0, x1, 384.0), 1000.0, 1, 0.1);
        let view = View::new(384, 21.0 / 9.0, Hud::Edges);
        let hud = |tiles: &[u8], palette: &[u8], polys: &[crate::raster::Poly], view: &View| {
            frame_view(tiles, palette, polys, view).hud
        };
        // Every tile is pattern 0, pen 0: the backdrop, no page.
        assert_eq!(hud(&tiles, &palette, &[quad(200.0, 300.0)], &view), Hud::Edges);
        // Plane B's maps on palette bank 1, whose first colour is not the
        // backdrop's.
        for map in [2, 3] {
            for i in 0..0x1000 {
                tiles[map * 0x2000 + i * 2..][..2].copy_from_slice(&0x0080u16.to_le_bytes());
            }
        }
        palette[0x10 * 2..][..2].copy_from_slice(&0x7fffu16.to_le_bytes());
        assert_eq!(hud(&tiles, &palette, &[quad(200.0, 300.0)], &view), Hud::Page { black: false });
        assert_eq!(hud(&tiles, &palette, &[quad(-300.0, 800.0)], &view), Hud::Edges);
        // A bright backdrop colour would glare beside the page.
        let mut bright = palette.clone();
        bright[0..2].copy_from_slice(&0x7c00u16.to_le_bytes());
        assert_eq!(hud(&tiles, &bright, &[quad(200.0, 300.0)], &view), Hud::Page { black: true });
        assert_eq!(hud(&tiles, &palette, &[], &view), Hud::Edges);
        let narrow = View::new(384, 4.0 / 3.0, Hud::Edges);
        assert_eq!(hud(&tiles, &palette, &[quad(200.0, 300.0)], &narrow), Hud::Edges);
        // Nor at a height whose 4:3 width is rounded up a little.
        let rounded = View::new(512, 4.0 / 3.0, Hud::Edges);
        assert!(rounded.pad > 0.0 && !rounded.is_wide());
        assert_eq!(hud(&tiles, &palette, &[quad(200.0, 300.0)], &rounded), Hud::Edges);
        assert_eq!(crate::raster::side_cover(&[quad(-300.0, 800.0)], &rounded), 0.0);
        // With the HUD asked for in the middle it stays there; the bright
        // sides go black all the same.
        let centre = View { hud: Hud::Center, ..view };
        assert_eq!(hud(&tiles, &palette, &[quad(200.0, 300.0)], &centre), Hud::Page { black: false });
        assert_eq!(hud(&tiles, &bright, &[quad(200.0, 300.0)], &centre), Hud::Page { black: true });
        assert_eq!(hud(&tiles, &bright, &[quad(-300.0, 800.0)], &centre), Hud::Center);
        // A card over the whole frame is no page: it goes on to the edges.
        let planes = Planes {
            base: vec![[0; 3]; WIDTH * HEIGHT],
            hud: vec![Some([255; 3]); WIDTH * HEIGHT],
            slides: Default::default(),
            slid: None,
            elements: Default::default(),
        };
        assert_eq!(page_rows(&planes, &tiles, &palette, &view), 0);
        let mut art = planes;
        art.hud[WIDTH * HEIGHT / 2] = Some([9; 3]);
        assert_eq!(page_rows(&art, &tiles, &palette, &view), HEIGHT);
        // One with a picture on it is, with black sides, but not over a scene.
        let decided = |art: bool, no_scene: bool| {
            let mut hud = vec![Some([255; 3]); WIDTH * HEIGHT];
            hud[WIDTH * HEIGHT / 2 + WIDTH / 2] = Some(if art { BLUE } else { [255; 3] });
            let planes = Planes {
                base: vec![[0; 3]; WIDTH * HEIGHT],
                hud,
                slides: Default::default(),
                slid: None,
                elements: Default::default(),
            };
            frame_view_with(&tiles, &palette, &view, || planes.into(), || no_scene).hud
        };
        assert_eq!(decided(true, true), Hud::Page { black: true });
        assert_eq!((decided(false, true), decided(true, false)), (Hud::Edges, Hud::Edges));
    }

    /// A map being panned goes on past the sides in the frame it is at scroll
    /// zero too; one that stops there, or is redrawn there, is a page.
    #[test]
    fn a_pan_passes_zero_without_a_page() {
        let tiles = |scroll: u16, tile: u16| {
            let mut t = vec![0u8; 0x10_0000];
            for map in [2, 3] {
                t[HSCROLL + 2 * map..][..2].copy_from_slice(&scroll.to_le_bytes());
                for i in 0..0x1000 {
                    t[map * 0x2000 + i * 2..][..2].copy_from_slice(&tile.to_le_bytes());
                }
            }
            t
        };
        let none = Pan::default();
        // Per frame: its number, the scroll and the tile; then whether the
        // last one is still panning.
        let pans = |frames: &[(u64, u16, u16)]| {
            let mut t = PanTracker::default();
            frames.iter().map(|&(f, s, tile)| t.update(f, &tiles(s, tile))).last().unwrap() != none
        };
        assert!(!pans(&[(1, 0, 1)]));
        assert!(pans(&[(1, 2, 1), (2, 0, 1)]));
        // Drawn again, and with a frame left out.
        assert!(pans(&[(1, 2, 1), (2, 0, 1), (2, 0, 1)]));
        assert!(pans(&[(1, 2, 1), (3, 0, 1)]));
        // It stays at zero.
        assert!(!pans(&[(1, 2, 1), (2, 0, 1), (3, 0, 1), (4, 0, 1)]));
        // Another picture, a loaded state, an earlier frame.
        assert!(!pans(&[(1, 2, 1), (2, 0, 9)]));
        assert!(!pans(&[(1, 2, 1), (90, 0, 1)]));
        assert!(!pans(&[(5, 2, 1), (4, 0, 1)]));
        // What it says is what `goes_on` goes by.
        let mut t = PanTracker::default();
        t.update(1, &tiles(2, 1));
        let pan = t.update(2, &tiles(0, 1));
        assert!(goes_on(&tiles(0, 1), &pan, 0, 100) && goes_on(&tiles(0, 1), &pan, WIDTH - 1, 100));
        assert!(!goes_on(&tiles(0, 1), &none, 0, 100));
    }

    /// The HUD models at a game's depths are known by block and texture: flat
    /// ones, not scenery at the same depth, nor a model that would go with
    /// another and is on none.
    #[test]
    fn hud_models_are_known_by_depth() {
        let entries = [romset::hud_depth(10, 10), romset::hud_depth_on(20, 20)];
        let view = View::new(384, 16.0 / 9.0, Hud::Edges).with_hud_windows(&[], &entries);
        let bar = (300.0, 20.0, 400.0, 40.0);
        let polys = [
            hud_quad(bar, 0.01, 1, 0.0),
            hud_quad((310.0, 25.0, 390.0, 35.0), 0.02, 2, 0.0), // on the bar
            hud_quad((100.0, 200.0, 180.0, 210.0), 0.02, 3, 0.0), // on nothing
            hud_quad(bar, 0.01, 4, 0.5),                        // tilted
            hud_quad(bar, 0.5, 5, 0.0),                         // elsewhere
            hud_quad((0.0, 0.0, 496.0, 384.0), 0.01, 6, 0.0),   // a fade
        ];
        let mut blocks: Vec<u32> = hud_model_parts(&polys, &view).into_iter().map(|p| p.0).collect();
        blocks.sort_unstable();
        assert_eq!(blocks, [1, 2]);
    }

    /// With no depth listed: a map drawn flat with the radar beside it, and
    /// a needle alone in its window, but not what is large there.
    #[test]
    fn maps_and_needles_are_hud_models() {
        let blocks = |polys: &[crate::raster::Poly], entry| {
            let view = View::new(384, 16.0 / 9.0, Hud::Center).with_hud_windows(&[], &[entry]);
            let mut b: Vec<u32> = hud_model_parts(polys, &view).into_iter().map(|p| p.0).collect();
            b.sort_unstable();
            b
        };
        let untextured = |mut p: crate::raster::Poly| {
            p.texture = None;
            p
        };
        let map = (400.0, 200.0, 460.0, 300.0);
        let polys = [
            untextured(hud_quad(map, 0.0, 1, 0.0)),
            untextured(hud_quad((410.0, 100.0, 450.0, 140.0), RADAR_DEPTH, 2, 0.0)),
            untextured(hud_quad((50.0, 100.0, 90.0, 140.0), RADAR_DEPTH, 3, 0.0)), // not over the map
            untextured(hud_quad(map, 0.5, 4, 0.0)),                                // elsewhere
            untextured(hud_quad((242.0, 56.0, 246.0, 74.0), REV_NEEDLE_DEPTH, 7, 0.0)),
            untextured(hud_quad((242.0, 56.0, 246.0, 74.0), REV_NEEDLE_DEPTH, 8, 0.1)), // tilted
            untextured(hud_quad((0.0, 56.0, 400.0, 74.0), REV_NEEDLE_DEPTH, 9, 0.0)),   // large
        ];
        assert_eq!(blocks(&polys, romset::HUD_SCREEN_POLYS), [1, 2, 7]);
        let mut needle = hud_quad((400.0, 300.0, 430.0, 340.0), 0.5, 5, 0.0);
        needle.window = 2;
        let mut wide = hud_quad((0.0, 0.0, 400.0, 300.0), 0.5, 6, 0.0);
        wide.window = 3;
        // (The scene's own window doesn't count, whatever is in it.)
        let mut scene = polys[0].clone();
        scene.window = 0;
        assert_eq!(blocks(&[scene, needle, wide], romset::HUD_LONE_POLY_WINDOWS), [5]);
    }

    /// A gauge whose text grows over the split column (daytona in a crash)
    /// moves the split to the clear column beside it: POSITION keeps its edge.
    #[test]
    fn split_column_moves_to_a_clear_column_beside_it() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        for cx in 36..45 {
            fill(cx, 8);
        }
        for cx in 47..58 {
            fill(cx, 8);
        }
        let view =
            View::new(1080, 16.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::hud_split(344, 96), FINE_ROWS]);
        let els = hud_elements(&hud, &view);
        assert_eq!(els.len(), 2);
        let shift_of = |col: usize| els.iter().find(|(m, _)| m.contains(&(8 * CELLS_X + col))).unwrap().1;
        assert_eq!(shift_of(40), view.pad.round() as usize);
        assert_eq!(shift_of(50), (2.0 * view.pad).ceil() as usize);
    }

    /// Text that crosses the split column (a message under the gauge)
    /// joins only the rows it is in: POSITION keeps its edge while it is up.
    #[test]
    fn text_across_the_split_column_leaves_position_at_the_edge() {
        let mut hud = vec![None; WIDTH * HEIGHT];
        let mut fill = |cx: usize, cy: usize| {
            for y in cy * 8..cy * 8 + 8 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        };
        for cx in 36..43 {
            fill(cx, 5);
        }
        for cx in 44..58 {
            fill(cx, 5);
        }
        for cx in 39..57 {
            fill(cx, 9);
        }
        let view =
            View::new(1080, 16.0 / 9.0, Hud::Edges).with_hud_windows(&[], &[romset::hud_split(344, 96), FINE_ROWS]);
        let els = hud_elements(&hud, &view);
        let shift_of = |col: usize| els.iter().find(|(m, _)| m.contains(&(5 * CELLS_X + col))).unwrap().1;
        assert_eq!(shift_of(40), view.pad.round() as usize);
        assert_eq!(shift_of(50), (2.0 * view.pad).ceil() as usize);
    }

    /// The radar's polygons (the dark square, the map) move by exactly what
    /// the tile frame around them does, not a rounding off.
    #[test]
    fn radar_polygons_move_as_much_as_the_corner_tiles() {
        use crate::raster::{Poly, SVtx};
        let v = |x, y| SVtx { x, y, iz: 0.5, uz: 0.0, vz: 0.0 };
        let poly = |x: f32, key: f32| Poly {
            points: vec![v(x, 10.0), v(x + 10.0, 10.0), v(x + 10.0, 20.0)],
            key,
            window: 0,
            clip: (-1.0, 0.0, WIDTH as f32, HEIGHT as f32),
            texture: None,
            colour: [0; 3],
            luma: 0,
            checker: false,
            header: [0; 4],
            block: 0,
            at: 0,
            shadow: false,
            prev: Vec::new(),
            lit: Vec::new(),
            pixel: None,
            lit_range: [0, 255],
            fine: false,
            lamp: None,
        };
        // Bracket tiles at cell columns 48 and 57 (the square's corners).
        let mut hud = vec![None; WIDTH * HEIGHT];
        for cx in [48usize, 57] {
            for y in 80..104 {
                for x in cx * 8..cx * 8 + 8 {
                    hud[y * WIDTH + x] = Some([255, 255, 255]);
                }
            }
        }
        for aspect in [16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
            for height in [540, 1080, 1440] {
                let mut view = View::new(height, aspect, Hud::Edges);
                view.hud_element_windows = (1 << SCREEN_POLYS) | (1 << FINE_ROWS);
                // The tile elements' shift as the compose puts it (hud_x
                // samples the layer where the base layer is).
                let tiles: Vec<usize> = hud_elements(&hud, &view).iter().map(|e| e.1).collect();
                assert!(tiles.iter().all(|&s| s == tiles[0]));
                let tile_dx = tiles[0] as f32 - view.pad.round();
                let mut p = vec![poly(420.0, 0.0), poly(400.0, 1.5), poly(440.0, 1.5)];
                HudLayout::default().anchor(&mut p, &view);
                for (q, x) in p.iter().zip([420.0, 400.0, 440.0]) {
                    assert_eq!(q.points[0].x, x + tile_dx, "{height} {aspect}");
                }
            }
        }
    }

    /// A lone full-screen polygon window is anchored wherever the game
    /// numbers it; a many-polygon window and a clipped one are not.
    #[test]
    fn anchor_picks_lone_polygon_windows() {
        use crate::raster::{Poly, SVtx};
        let v = |x, y| SVtx { x, y, iz: 0.5, uz: 0.0, vz: 0.0 };
        let poly = |window, clip| Poly {
            points: vec![v(10.0, 10.0), v(20.0, 10.0), v(20.0, 20.0)],
            key: 1.0,
            window,
            clip,
            texture: None,
            colour: [0; 3],
            luma: 0,
            checker: false,
            header: [0; 4],
            block: 0,
            at: 0,
            shadow: false,
            prev: Vec::new(),
            lit: Vec::new(),
            pixel: None,
            lit_range: [0, 255],
            fine: false,
            lamp: None,
        };
        let full = (0.0, 0.0, 496.0, 384.0);
        let mut p = vec![poly(0, full), poly(1, full), poly(1, full), poly(2, full), poly(3, (5.0, 5.0, 50.0, 50.0))];
        let mut view = View::new(768, 16.0 / 9.0, Hud::Center);
        view.hud_element_windows = 1 << LONE_POLY_WINDOWS;
        HudLayout { boxes: vec![((0.0, 0.0, 100.0, 100.0), -7.0)] }.anchor(&mut p, &view);
        assert_eq!(p.iter().map(|p| p.points[0].x).collect::<Vec<_>>(), [10.0, 10.0, 10.0, 3.0, 10.0]);
        // The boxed rule takes the clipped lone polygon too, not the pair.
        let mut p = vec![poly(0, full), poly(1, full), poly(1, full), poly(2, full), poly(3, (5.0, 5.0, 50.0, 50.0))];
        view.hud_element_windows = 1 << LONE_BOXED_POLY_WINDOWS;
        HudLayout { boxes: vec![((0.0, 0.0, 100.0, 100.0), -7.0)] }.anchor(&mut p, &view);
        assert_eq!(p.iter().map(|p| p.points[0].x).collect::<Vec<_>>(), [10.0, 10.0, 10.0, 3.0, 3.0]);
        // A clip box goes with its polygon; a full-width one stays.
        assert_eq!((p[4].clip.0, p[4].clip.2), (-2.0, 43.0));
        assert_eq!((p[3].clip.0, p[3].clip.2), (0.0, 496.0));
    }

    #[test]
    fn supersampling_averages_blocks() {
        let base = View::new(768, 16.0 / 9.0, Hud::Center);
        let v = base.supersampled(2);
        assert_eq!((v.width, v.height, v.pad), (base.width * 2, 1536, base.pad));
        // Two by two blocks of 0, 100, 200 and 255 average to 139 (rounded).
        let img: Vec<u8> = [0u8, 100, 200, 255].iter().flat_map(|&c| [c; 3]).collect();
        assert_eq!(downsample(&img, 2, 2, 2), [139, 139, 139]);
        assert_eq!(downsample(&img, 2, 2, 1), img);
        let n = View::native().supersampled(3);
        assert_eq!((n.width, n.height, n.sx, n.pad), (WIDTH * 3, HEIGHT * 3, 3.0, 0.0));
    }

    use super::*;

    #[test]
    fn view_fractions_skip_the_added_sides() {
        let v = View::native();
        assert_eq!(v.to_view_fraction(248.0, 192.0), Some((0.5, 0.5)));
        assert_eq!(v.to_view_fraction(-1.0, 10.0), None);
        // 16:9 at 720 lines: the 4:3 picture is the middle 960 pixels.
        let w = View::new(720, 16.0 / 9.0, Hud::Center);
        assert_eq!(w.to_view_fraction(100.0, 360.0), None);
        let (fx, fy) = w.to_view_fraction(640.0, 360.0).unwrap();
        assert!((fx - 0.5).abs() < 1e-3 && (fy - 0.5).abs() < 1e-3);
        let (fx, _) = w.to_view_fraction(161.0, 0.0).unwrap();
        assert!(fx < 0.01);
    }

    #[test]
    fn pixel_order_within_a_row() {
        let mut tiles = vec![0u8; 0x10_0000];
        // Tile 1, row 0: pixels 0..7 = 1..8.
        let off = CHAR_BASE + 32;
        let lo: u16 = 0x1234;
        let hi: u16 = 0x5678;
        tiles[off..off + 2].copy_from_slice(&lo.to_le_bytes());
        tiles[off + 2..off + 4].copy_from_slice(&hi.to_le_bytes());
        let row: Vec<u8> = (0..8).map(|px| pen(&tiles, 1, 0, px)).collect();
        assert_eq!(row, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    /// Plane A's low-priority pixel hides plane B's high-priority one
    /// (Virtua Cop 2's stage select, Last Bronx's character select); every
    /// other order stays as it was.
    #[test]
    fn plane_a_low_over_plane_b_high() {
        let mut tiles = vec![0u8; 0x10_0000];
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x33); // tile 1: pen 3
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x55); // tile 2: pen 5
        let mut palette = vec![0u8; 0x2_0000];
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes()); // backdrop: blue
        palette[6..8].copy_from_slice(&0x03e0u16.to_le_bytes()); // pen 3: green
        palette[10..12].copy_from_slice(&0x001fu16.to_le_bytes()); // pen 5: red
        let (green, red) = ([0, 255, 0], [255, 0, 0]);
        // Plane A is map 0, plane B map 2. Cells: (A entry, B entry, shown).
        let cells: [(u16, u16, [u8; 3]); 6] = [
            (0x0001, 0x8002, green), // A low hides B high: A
            (0x0000, 0x8002, red),   // A transparent, B high: B
            (0x0001, 0x8000, green), // B high pen 0 is transparent: A (low) shows
            (0x8001, 0x8002, green), // both high: A over B, as before
            (0x0001, 0x0002, green), // both low: A over B, as before
            (0x0000, 0x0002, red),   // A transparent, B low
        ];
        for (i, (a, b, _)) in cells.iter().enumerate() {
            tiles[i * 2..i * 2 + 2].copy_from_slice(&a.to_le_bytes());
            tiles[0x4000 + i * 2..0x4000 + i * 2 + 2].copy_from_slice(&b.to_le_bytes());
        }
        let out = compose(&tiles, &palette, None, &View::native());
        for (i, (_, _, want)) in cells.iter().enumerate() {
            let o = (3 * WIDTH + i * 8 + 3) * 3;
            assert_eq!(&out[o..o + 3], want, "cell {i}");
        }
        // The same choice in the fast path, and in the texmap pixel map.
        assert_eq!(tile_planes_check(&tiles, &palette), 0);
        let px = tile_pixels(&tiles, &palette);
        let at = |i: usize| px.high[3 * WIDTH + i * 8 + 3];
        let tile_of = |h: TileHit| px.infos.get(h.info as usize).map(|t| t.tile);
        assert_eq!(tile_of(at(0)), None); // B's high pixel is hidden: only A's low one is left
        assert_eq!(tile_of(px.low[3 * WIDTH + 3]), Some(1));
        assert_eq!(tile_of(at(1)), Some(2));
        assert_eq!(tile_of(at(2)), None);
        // The probe has B's hidden pixel out of the list.
        let pr = probe_tiles(&tiles, &palette, 3, 3);
        assert_eq!(pr.iter().map(|t| t.plane).collect::<Vec<_>>(), [0]);
        let pr = probe_tiles(&tiles, &palette, 11, 3);
        assert_eq!((pr[0].plane, pr[1].plane), (1, 0));
    }

    /// Replaces tile 1 (green) and tile 2 (red) by solid images of their
    /// original colours, so the replaced-tile paths can be held to the plain one.
    struct Solid;

    impl Enhance for Solid {
        fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
        fn tile(&mut self, info: &TileInfo) -> Option<Arc<Rgba>> {
            let c = if info.tile == 1 { [0, 255, 0, 255] } else { [255, 0, 0, 255] };
            Some(Arc::new(Rgba { width: 16, height: 16, data: c.repeat(256) }))
        }
    }

    /// The six cells of `plane_a_low_over_plane_b_high` in every compositor:
    /// plain, with replaced tiles in software (`compose_enhanced`) and as the
    /// GPU's tile map (`compose_map`), without and with 3D over all of them.
    /// Plane A's low pixel hides plane B's high one and stays under 3D: the
    /// 3D shows where it covers (Last Bronx's fighter in front of the
    /// wallpaper, not in front of the block B would have drawn).
    #[test]
    fn plane_a_low_over_plane_b_high_in_every_compositor() {
        let mut tiles = vec![0u8; 0x10_0000];
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x33);
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x55);
        let mut palette = vec![0u8; 0x2_0000];
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes());
        palette[6..8].copy_from_slice(&0x03e0u16.to_le_bytes());
        palette[10..12].copy_from_slice(&0x001fu16.to_le_bytes());
        let (green, red, white) = ([0u8, 255, 0], [255u8, 0, 0], [255u8, 255, 255]);
        // (A entry, B entry, without 3D, with 3D over everything)
        let cells: [(u16, u16, [u8; 3], [u8; 3]); 6] = [
            (0x0001, 0x8002, green, white), // A low hides B high: A, under 3D
            (0x0000, 0x8002, red, red),     // B high alone: over 3D
            (0x0001, 0x8000, green, white), // B high is pen 0: A low under 3D
            (0x8001, 0x8002, green, green), // both high
            (0x0001, 0x0002, green, white), // both low: under 3D
            (0x0000, 0x0002, red, white),   // B low: under 3D
        ];
        for (i, (a, b, ..)) in cells.iter().enumerate() {
            tiles[i * 2..i * 2 + 2].copy_from_slice(&a.to_le_bytes());
            tiles[0x4000 + i * 2..0x4000 + i * 2 + 2].copy_from_slice(&b.to_le_bytes());
        }
        let view = View::native();
        for has_3d in [false, true] {
            let layer = (vec![255u8; WIDTH * HEIGHT * 3], vec![has_3d; WIDTH * HEIGHT]);
            let l3 = Some((&layer.0[..], &layer.1[..]));
            let mut images = Vec::new();
            let l = layers_2d_replaced(
                &tiles,
                &palette,
                &view,
                has_3d,
                &mut |info| {
                    Solid.tile(info).map(|img| {
                        images.push(img);
                        images.len() as u16 - 1
                    })
                },
                None,
            );
            let plain = compose(&tiles, &palette, l3, &view);
            let soft = compose_enhanced(&tiles, &palette, l3, &view, &mut Solid);
            let mapped = compose_map_3d(&l, &palette, &images, &view, has_3d, l3);
            for (name, out) in [("plain", &plain), ("enhanced", &soft), ("map", &mapped)] {
                for (i, (_, _, no3d, with3d)) in cells.iter().enumerate() {
                    let o = (3 * WIDTH + i * 8 + 3) * 3;
                    let want = if has_3d { with3d } else { no3d };
                    assert_eq!(&out[o..o + 3], want, "{name} cell {i} 3d {has_3d}");
                }
            }
        }
    }

    /// Replacements for the alpha cases: tile 1 (green) with a hole in its
    /// left half, tile 2 solid red, tile 3 solid green.
    struct Holes;

    impl Enhance for Holes {
        fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
        fn tile(&mut self, info: &TileInfo) -> Option<Arc<Rgba>> {
            let mut data = Vec::new();
            for _ in 0..16 {
                for x in 0..16 {
                    data.extend_from_slice(match info.tile {
                        1 if x < 8 => &[0, 255, 0, 0],
                        1 | 3 => &[0, 255, 0, 255],
                        _ => &[255, 0, 0, 255],
                    });
                }
            }
            Some(Arc::new(Rgba { width: 16, height: 16, data }))
        }
    }

    /// Whether plane A hides plane B's high-priority pixel follows what is
    /// drawn: a hole in A's replacement shows B, and a replacement covering
    /// A's pen 0 hides B.
    #[test]
    fn plane_a_replacement_alpha_decides_whether_it_hides_plane_b() {
        let mut tiles = vec![0u8; 0x10_0000];
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x33); // tile 1: pen 3
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x55); // tile 2: pen 5
        tiles[CHAR_BASE + 96..CHAR_BASE + 100].fill(0x33); // tile 3: row 0 pen 3, the rest pen 0
        let mut palette = vec![0u8; 0x2_0000];
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes());
        palette[6..8].copy_from_slice(&0x03e0u16.to_le_bytes());
        palette[10..12].copy_from_slice(&0x001fu16.to_le_bytes());
        // Cell 0: A tile 1 (hole in its left half) over B high. Cell 1: A tile 3 (pen 0 at row 3) over B high.
        for (i, a) in [0x0001u16, 0x0003].into_iter().enumerate() {
            tiles[i * 2..i * 2 + 2].copy_from_slice(&a.to_le_bytes());
            tiles[0x4000 + i * 2..0x4000 + i * 2 + 2].copy_from_slice(&0x8002u16.to_le_bytes());
        }
        let (green, red) = ([0u8, 255, 0], [255u8, 0, 0]);
        let view = View::native();
        let mut images = Vec::new();
        let l = layers_2d_replaced(
            &tiles,
            &palette,
            &view,
            false,
            &mut |info| {
                Holes.tile(info).map(|img| {
                    images.push(img);
                    images.len() as u16 - 1
                })
            },
            None,
        );
        let soft = compose_enhanced(&tiles, &palette, None, &view, &mut Holes);
        let mapped = compose_map(&l, &palette, &images, &view, false);
        for (name, out) in [("enhanced", &soft), ("map", &mapped)] {
            let at = |x: usize| &out[(3 * WIDTH + x) * 3..(3 * WIDTH + x) * 3 + 3];
            assert_eq!(at(3), red, "{name}: hole in A's replacement shows B");
            assert_eq!(at(6), green, "{name}: A's replacement hides B");
            assert_eq!(at(8 + 3), green, "{name}: A's replacement covers its pen 0 and hides B");
        }
    }

    struct Rep(Option<Arc<Rgba>>);

    impl Enhance for Rep {
        fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
        fn tile(&mut self, info: &TileInfo) -> Option<Arc<Rgba>> {
            assert_eq!(info.tile, 1);
            self.0.clone()
        }
    }

    #[test]
    fn tile_replacement_at_output_resolution() {
        // Plane A shows tile 1 (all pen 3) at the top left; plane B is blank.
        let mut tiles = vec![0u8; 0x10_0000];
        tiles[0..2].copy_from_slice(&1u16.to_le_bytes());
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x33);
        let mut palette = vec![0u8; 0x2_0000];
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes()); // backdrop / pen 0: blue
        palette[6..8].copy_from_slice(&0x03e0u16.to_le_bytes()); // pen 3: green
        let view = View { width: 2 * WIDTH, height: 2 * HEIGHT, sx: 2.0, sy: 2.0, ..View::native() };
        let native = compose(&tiles, &palette, None, &view);
        // No replacement: identical to the original path.
        assert_eq!(compose_enhanced(&tiles, &palette, None, &view, &mut Rep(None)), native);
        // A 4x replacement, red on the left half, transparent on the right.
        let mut data = Vec::new();
        for _ in 0..32 {
            for x in 0..32 {
                data.extend_from_slice(if x < 16 { &[255, 0, 0, 255] } else { &[0, 0, 0, 0] });
            }
        }
        let img = Arc::new(Rgba { width: 32, height: 32, data });
        let out = compose_enhanced(&tiles, &palette, None, &view, &mut Rep(Some(img)));
        let px = |x: usize, y: usize| &out[(y * view.width + x) * 3..(y * view.width + x) * 3 + 3];
        assert_eq!(px(0, 0), [255, 0, 0]);
        assert_eq!(px(6, 3), [255, 0, 0]);
        // Right half of the tile: plane B's pen 0 shows through.
        assert_eq!(px(12, 3), [0, 0, 255]);
        assert_eq!(&native[..3], [0, 255, 0]);
    }

    /// Tile RAM of pseudo-random words, with the scroll registers, plane
    /// modes and line scroll set as `seed` picks.
    fn random_tiles(seed: u64) -> Vec<u8> {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut tiles: Vec<u8> = (0..0x10_0000).map(|_| next() as u8).collect();
        // Fewer tiles, so patterns repeat; blank patterns too.
        for m in 0..4 {
            for c in 0..64 * 64 {
                let e = (next() as u16 & 0x8000) | (next() as u16 % 0x40) | (next() as u16 & 0x0380);
                tiles[m * 0x2000 + c * 2..m * 0x2000 + c * 2 + 2].copy_from_slice(&e.to_le_bytes());
            }
        }
        tiles[CHAR_BASE..CHAR_BASE + 32].fill(0);
        for m in 0..4 {
            let modes = [0x0000, 0x2000, 0x4000, if m == 3 { 0x8000 } else { 0 }];
            let vs = (next() as u16 & 0x1ff) | modes[(seed as usize + m) % 4];
            tiles[VSCROLL + 2 * m..VSCROLL + 2 * m + 2].copy_from_slice(&vs.to_le_bytes());
            let hs = (next() as u16 & 0x3ff) | if seed & 1 == 0 { 0x8000 } else { 0 };
            tiles[HSCROLL + 2 * m..HSCROLL + 2 * m + 2].copy_from_slice(&hs.to_le_bytes());
        }
        tiles
    }

    #[test]
    fn fast_hits_match_the_reference() {
        let palette: Vec<u8> = (0..0x2000).map(|i| (i * 7) as u8).collect();
        for seed in 0..4 {
            let tiles = random_tiles(seed);
            let (base0, hud0, hits0, _) = tile_planes(&tiles, &palette, false, true, None);
            let mut hits = Vec::new();
            let mut asked = HashMap::new();
            let (base1, hud1) = tile_planes_runs::<true>(
                &tiles,
                &palette,
                false,
                &mut hits,
                &mut |e| {
                    *asked.entry(e).or_insert(0) += 1;
                    (e % 0x800) as u16
                },
                &mut |_, _, _| NO_CELL,
                None,
            );
            assert!(base0 == base1 && hud0 == hud1, "seed {seed}");
            assert!(asked.values().all(|&n| n == 1));
            for (i, h0) in hits0.iter().enumerate() {
                for slot in 0..2 {
                    let w = hits[i * 2 + slot];
                    let expect = h0[slot].map(|h| {
                        let e = h.entry as usize;
                        let p = pen(&tiles, e, h.row as usize, h.col as usize) as u32;
                        HIT_PRESENT
                            | if e & 0x8000 != 0 { HIT_PRIORITY } else { 0 }
                            | (h.col as u32) << 27
                            | (h.row as u32) << 24
                            | (((e & 0x7fff) % 0x800) as u32) << 12
                            | ((e & 0x7f80) >> 3) as u32
                            | p
                    });
                    assert_eq!(expect.unwrap_or(0), w, "seed {seed} pixel {i} slot {slot}");
                }
            }
        }
    }

    /// The compositor's side of [`TileMap`], as compose.wgsl's `fs_tiles`
    /// does it, on the CPU: for checking the map against `compose_enhanced`.
    fn compose_map(l: &Layers2d, palette: &[u8], cells: &[Arc<Rgba>], view: &View, has_3d: bool) -> Vec<u8> {
        compose_map_3d(l, palette, cells, view, has_3d, None)
    }

    /// [`compose_map`] with a 3D layer (RGB and coverage at the view's size) between the layers.
    fn compose_map_3d(
        l: &Layers2d,
        palette: &[u8],
        cells: &[Arc<Rgba>],
        view: &View,
        has_3d: bool,
        layer3d: Option<(&[u8], &[bool])>,
    ) -> Vec<u8> {
        let map = l.tiles.as_ref().unwrap();
        let colour = |h: u32, fx: f32, fy: f32, opaque: bool| -> Option<[u8; 3]> {
            let cell = (h >> 12 & 0xfff) as usize;
            if let Some(img) = cells.get(cell) {
                let x = ((h >> 27 & 7) as f32 + fx) * img.width as f32 / 8.0;
                let y = ((h >> 24 & 7) as f32 + fy) * img.height as f32 / 8.0;
                let (c, a) = img.sample(x, y, Address::Clamp, Address::Clamp);
                if a >= 0.5 {
                    return Some(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
                }
                if !opaque {
                    return None;
                }
            }
            if h & 0xf == 0 && !opaque {
                return None;
            }
            let c = map.palette[(h & 0xfff) as usize].to_le_bytes();
            assert_eq!(c[..3], rgb(rd16(palette, (h & 0xfff) as usize * 2)));
            Some([c[0], c[1], c[2]])
        };
        let wide_w = WIDTH + 2 * l.side;
        let mut out = vec![0u8; view.width * view.height * 3];
        for oy in 0..view.height {
            let gyf = (oy as f32 + 0.5) / view.sy;
            let gy = gyf as usize;
            if gy >= HEIGHT {
                continue;
            }
            let fy = gyf - gy as f32;
            for ox in 0..view.width {
                let ex = (ox as f32 + 0.5) / view.sx;
                let gx = ex - view.pad;
                let bx = gx.floor() as isize + l.side as isize;
                let mut c = if gx >= 0.0 && (gx as usize) < WIDTH {
                    let i = gy * WIDTH + gx as usize;
                    let mut c = l.backdrop;
                    for slot in 0..2 {
                        let h = map.hits[i * 2 + slot];
                        if h & (HIT_PRESENT | HIT_PRIORITY) == HIT_PRESENT {
                            if let Some(col) = colour(h, gx - gx.floor(), fy, slot == 0) {
                                c = col;
                            }
                        }
                    }
                    c
                } else if (0..wide_w as isize).contains(&bx) {
                    let o = (gy * wide_w + bx as usize) * 4;
                    [l.base[o], l.base[o + 1], l.base[o + 2]]
                } else if has_3d {
                    l.backdrop
                } else {
                    [0; 3]
                };
                if let Some((rgb, cov)) = layer3d {
                    let i = oy * view.width + ox;
                    if cov[i] {
                        c = [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]];
                    }
                }
                let hx = view.hud_x(ex);
                let sx = if hx >= 0.0 {
                    map.hud_src.get(gy * l.ext_w + hx as usize).copied().unwrap_or(u32::MAX)
                } else {
                    u32::MAX
                };
                if sx != u32::MAX {
                    // Plane A's opaque low-priority pixel hides plane B's high-priority one.
                    let ha = map.hits[sx as usize * 2 + 1];
                    let a_hides = ha & (HIT_PRESENT | HIT_PRIORITY) == HIT_PRESENT
                        && colour(ha, hx - hx.floor(), fy, false).is_some();
                    for slot in 0..2 {
                        let h = map.hits[sx as usize * 2 + slot];
                        if h & (HIT_PRESENT | HIT_PRIORITY) == HIT_PRESENT | HIT_PRIORITY && !(slot == 0 && a_hides) {
                            if let Some(col) = colour(h, hx - hx.floor(), fy, false) {
                                c = col;
                            }
                        }
                    }
                }
                let o = (oy * view.width + ox) * 3;
                out[o..o + 3].copy_from_slice(&c);
            }
        }
        out
    }

    /// Replaces every third pattern (by key) with a 4x image: a gradient
    /// whose right quarter is transparent.
    struct Every3;

    impl Every3 {
        fn image(info: &TileInfo) -> Option<Arc<Rgba>> {
            if !info.key.is_multiple_of(3) {
                return None;
            }
            let mut data = Vec::new();
            for y in 0..32u8 {
                for x in 0..32u8 {
                    data.extend_from_slice(&[x * 8, y * 8, info.key as u8, if x < 24 { 255 } else { 0 }]);
                }
            }
            Some(Arc::new(Rgba { width: 32, height: 32, data }))
        }
    }

    impl Enhance for Every3 {
        fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
        fn tile(&mut self, info: &TileInfo) -> Option<Arc<Rgba>> {
            Every3::image(info)
        }
    }

    #[test]
    fn tile_map_composes_as_the_software_does() {
        let palette: Vec<u8> = (0..0x2000).map(|i| (i * 13 + 5) as u8).collect();
        for seed in 0..2 {
            let tiles = random_tiles(seed);
            let views = [View::new(600, 16.0 / 9.0, Hud::Edges), View::new(500, 4.0 / 3.0, Hud::Center)];
            for (view, has_3d) in views.into_iter().flat_map(|v| [(v, false), (v, true)]) {
                let mut cells = Vec::new();
                let l = layers_2d_replaced(
                    &tiles,
                    &palette,
                    &view,
                    has_3d,
                    &mut |info| {
                        Every3::image(info).map(|img| {
                            cells.push(img);
                            cells.len() as u16 - 1
                        })
                    },
                    None,
                );
                assert!(l.tiles.as_ref().is_some_and(|m| m.replaced > 0));
                // A 3D layer covering one corner pixel (has_3d), or nothing;
                // the compositors would draw it alike, so leave it out.
                let mut layer = (vec![0u8; view.width * view.height * 3], vec![false; view.width * view.height]);
                layer.1[0] = has_3d;
                let mut sw = compose_enhanced(&tiles, &palette, Some((&layer.0, &layer.1)), &view, &mut Every3);
                let mut mapped = compose_map(&l, &palette, &cells, &view, has_3d);
                sw[..3].fill(0);
                mapped[..3].fill(0);
                let differ = sw.chunks(3).zip(mapped.chunks(3)).filter(|(a, b)| a != b).count();
                assert_eq!(differ, 0, "seed {seed} view {}x{} 3d {has_3d}", view.width, view.height);
                // Nothing replaced: exactly `layers_2d`.
                let plain = layers_2d(&tiles, &palette, &view, has_3d);
                let none = layers_2d_replaced(&tiles, &palette, &view, has_3d, &mut |_| None, None);
                assert!(none.tiles.is_none() && none.base == plain.base && none.hud == plain.hud);
            }
        }
    }

    /// A letterbox bar of a replaced tile reaches a wide view's edges in
    /// both compositors that draw replacements.
    #[test]
    fn a_cover_of_replaced_tiles_reaches_the_wide_edges() {
        struct Solid;
        impl Enhance for Solid {
            fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
                None
            }
            fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
            fn tile(&mut self, _: &TileInfo) -> Option<Arc<Rgba>> {
                Some(Arc::new(Rgba { width: 16, height: 16, data: [10, 20, 30, 255].repeat(256) }))
            }
        }
        let palette: Vec<u8> = (0..0x2000).map(|i| (i * 13 + 5) as u8).collect();
        let mut tiles = vec![0u8; 0x10_0000];
        // Pattern 1, all pen 5, in the first five rows of every map.
        let at = CHAR_BASE + 32;
        tiles[at..at + 32].fill(0x55);
        for map in 0..4 {
            for i in 0..5 * 64 {
                tiles[map * 0x2000 + i * 2..][..2].copy_from_slice(&0x8001u16.to_le_bytes());
            }
        }
        for (w, h) in [(3440.0, 1440.0), (1920.0, 1080.0)] {
            let view = View::new(600, w / h, Hud::Edges);
            let layer = (vec![200u8; view.width * view.height * 3], vec![true; view.width * view.height]);
            let sw = compose_enhanced(&tiles, &palette, Some((&layer.0, &layer.1)), &view, &mut Solid);
            let l = layers_2d_replaced(&tiles, &palette, &view, true, &mut |_| Some(0), None);
            let map = l.tiles.as_ref().expect("replaced tiles");
            for x in [0, view.width / 2, view.width - 1] {
                let o = (10 * view.width + x) * 3;
                assert_eq!(sw[o..o + 3], [10, 20, 30], "software, column {x}");
                let hx = view.hud_x((x as f32 + 0.5) / view.sx) as usize;
                assert_ne!(map.hud_src[8 * l.ext_w + hx], u32::MAX, "map, column {x}");
            }
            let below = (view.height / 2) * view.width * 3;
            assert_eq!(sw[below..below + 3], [200; 3]);
        }
    }

    // ---- region overrides (docs/texture-packs.md, "Regions") ----

    use crate::regions::{CellKey, Layer, Plane, RegionDef};

    /// The key layout of `w` x `h` cells of `map` at (`cx`, `cy`), as a
    /// region would name it.
    fn layout_at(tiles: &[u8], palette: &[u8], map: usize, cx: usize, cy: usize, w: usize, h: usize) -> Vec<CellKey> {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let e = rd16(tiles, map * 0x2000 + (((cy + y) & 63) * 64 + ((cx + x) & 63)) * 2) as usize;
                out.push(tile_info(tiles, palette, e & 0x7fff).map_or(CellKey::Blank, |t| CellKey::Tile(t.key)));
            }
        }
        out
    }

    fn region(name: &str, w: usize, h: usize, cells: Vec<CellKey>, img: Arc<Rgba>) -> RegionSet {
        let def = RegionDef {
            name: name.into(),
            w,
            h,
            cells,
            plane: Plane::Any,
            layer: Layer::Any,
            at: None,
            unknown: vec![],
        };
        RegionSet::new(vec![def], |_| Some(img.clone()))
    }

    fn solid_halves(w: usize, h: usize) -> Arc<Rgba> {
        // Left half red, right half blue.
        let data = (0..w * h).flat_map(|i| if i % w < w / 2 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        Arc::new(Rgba { width: w, height: h, data })
    }

    /// Hooks that replace nothing but offer a region set.
    struct WithRegions(Option<Arc<RegionSet>>);

    impl Enhance for WithRegions {
        fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
        fn tile(&mut self, _: &TileInfo) -> Option<Arc<Rgba>> {
            None
        }
        fn regions(&mut self) -> Option<Arc<RegionSet>> {
            self.0.clone()
        }
    }

    /// Plane A (map 0) showing tiles 1 and 2 (pens 1 and 2: green, yellow)
    /// at map cells (10, 10) and (11, 10) and nothing else; plane B off.
    fn two_tile_ram(hscroll: u16) -> (Vec<u8>, Vec<u8>) {
        let mut tiles = vec![0u8; 0x10_0000];
        let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
        put(&mut tiles, (10 * 64 + 10) * 2, 1);
        put(&mut tiles, (10 * 64 + 11) * 2, 2);
        put(&mut tiles, VSCROLL + 4, 0x8000);
        put(&mut tiles, VSCROLL + 6, 0x8000);
        put(&mut tiles, VSCROLL + 2, 0x8000);
        put(&mut tiles, HSCROLL, hscroll);
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x11);
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x22);
        let mut palette = vec![0u8; 0x2_0000];
        palette[2..4].copy_from_slice(&0x03e0u16.to_le_bytes());
        palette[4..6].copy_from_slice(&0x03ffu16.to_le_bytes());
        (tiles, palette)
    }

    fn px(frame: &[u8], x: usize, y: usize) -> [u8; 3] {
        let o = (y * WIDTH + x) * 3;
        [frame[o], frame[o + 1], frame[o + 2]]
    }

    #[test]
    fn region_draws_over_its_cells_and_follows_scroll() {
        let (red, blue) = ([255, 0, 0], [0, 0, 255]);
        for hs in [0u16, 13, 0x1ff] {
            let (tiles, palette) = two_tile_ram(hs);
            let set = region("r", 2, 1, layout_at(&tiles, &palette, 0, 10, 10, 2, 1), solid_halves(16, 8));
            let plain = compose_enhanced(&tiles, &palette, None, &View::native(), &mut WithRegions(None));
            let drawn =
                compose_enhanced(&tiles, &palette, None, &View::native(), &mut WithRegions(Some(Arc::new(set))));
            // Screen x of map cell 10 under this scroll (the map is 512 wide).
            let x0 = (80 + hs as usize) % 512;
            assert_eq!(px(&plain, x0, 83), [0, 255, 0], "hs {hs}");
            if x0 + 16 <= WIDTH {
                assert_eq!(px(&drawn, x0, 83), red, "hs {hs}");
                assert_eq!(px(&drawn, x0 + 7, 83), red, "hs {hs}");
                assert_eq!(px(&drawn, x0 + 8, 83), blue, "hs {hs}");
                assert_eq!(px(&drawn, x0 + 15, 87), blue, "hs {hs}");
                assert_eq!(px(&drawn, x0 + 16, 83), px(&plain, x0 + 16, 83), "hs {hs}");
                assert_eq!(px(&drawn, x0 - 1, 83), px(&plain, x0 - 1, 83), "hs {hs}");
            }
        }
    }

    #[test]
    fn region_half_off_screen_still_draws_what_shows() {
        // Cell 10 scrolls to x = 488 (map scroll 408): its 8 pixels show,
        // cell 11 is off the right edge.
        let (tiles, palette) = two_tile_ram(488 - 80);
        let set = region("r", 2, 1, layout_at(&tiles, &palette, 0, 10, 10, 2, 1), solid_halves(16, 8));
        let drawn = compose_enhanced(&tiles, &palette, None, &View::native(), &mut WithRegions(Some(Arc::new(set))));
        assert_eq!(px(&drawn, 488, 83), [255, 0, 0]);
        assert_eq!(px(&drawn, 495, 83), [255, 0, 0]);
    }

    #[test]
    fn region_is_hidden_by_a_tile_drawn_over_it() {
        // The region's cells are on plane B (map 2); plane A has an opaque
        // tile over the first one.
        let (mut tiles, palette) = two_tile_ram(0);
        let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
        // Move the two tiles to map 2 (plane B) and put tile 2 over the first on map 0.
        put(&mut tiles, (10 * 64 + 10) * 2, 0);
        put(&mut tiles, (10 * 64 + 11) * 2, 0);
        put(&mut tiles, 2 * 0x2000 + (10 * 64 + 10) * 2, 1);
        put(&mut tiles, 2 * 0x2000 + (10 * 64 + 11) * 2, 2);
        put(&mut tiles, VSCROLL + 4, 0);
        put(&mut tiles, (10 * 64 + 10) * 2, 2);
        let set = region("r", 2, 1, layout_at(&tiles, &palette, 2, 10, 10, 2, 1), solid_halves(16, 8));
        let drawn = compose_enhanced(&tiles, &palette, None, &View::native(), &mut WithRegions(Some(Arc::new(set))));
        // First cell: plane A's yellow tile; second: the region's blue.
        assert_eq!(px(&drawn, 82, 83), [255, 255, 0]);
        assert_eq!(px(&drawn, 90, 83), [0, 0, 255]);
    }

    #[test]
    fn region_wildcard_cells_match_whatever_is_there() {
        let (tiles, palette) = two_tile_ram(0);
        let mut cells = layout_at(&tiles, &palette, 0, 10, 10, 2, 1);
        cells[1] = CellKey::Any;
        let set = Arc::new(region("r", 2, 1, cells, solid_halves(16, 8)));
        let g = match_regions(&tiles, &palette, &set);
        assert!(g.at(0, 10, 10).is_some() && g.at(0, 11, 10).is_some());
        // The same arrangement with another tile in the wildcard cell.
        let mut tiles2 = tiles.clone();
        tiles2[(10 * 64 + 11) * 2..(10 * 64 + 11) * 2 + 2].copy_from_slice(&1u16.to_le_bytes());
        let g = match_regions(&tiles2, &palette, &set);
        assert!(g.at(0, 11, 10).is_some());
        // Change the fixed cell instead: no match.
        tiles2[(10 * 64 + 10) * 2..(10 * 64 + 10) * 2 + 2].copy_from_slice(&2u16.to_le_bytes());
        tiles2[(10 * 64 + 11) * 2..(10 * 64 + 11) * 2 + 2].copy_from_slice(&2u16.to_le_bytes());
        assert!(!match_regions(&tiles2, &palette, &set).any);
    }

    #[test]
    fn no_regions_is_pixel_exact_and_an_empty_set_too() {
        let palette: Vec<u8> = (0..0x2000).map(|i| (i * 13 + 5) as u8).collect();
        let view = View::new(600, 16.0 / 9.0, Hud::Edges);
        for seed in 0..2 {
            let tiles = random_tiles(seed);
            let base = compose_enhanced(&tiles, &palette, None, &view, &mut Every3);
            // Regions that match nothing (or none) change nothing, with tile replacement on.
            struct E3(Option<Arc<RegionSet>>);
            impl Enhance for E3 {
                fn texture(&mut self, _: &crate::enhance::TexInfo) -> Option<Arc<Rgba>> {
                    None
                }
                fn texture_drawn(&mut self, _: &crate::enhance::TexInfo, _: &crate::raster::Sources, _: usize) {}
                fn tile(&mut self, i: &TileInfo) -> Option<Arc<Rgba>> {
                    Every3::image(i)
                }
                fn regions(&mut self) -> Option<Arc<RegionSet>> {
                    self.0.clone()
                }
            }
            let nomatch = region("r", 1, 1, vec![CellKey::Tile(0xdead_beef)], solid_halves(8, 8));
            assert_eq!(compose_enhanced(&tiles, &palette, None, &view, &mut E3(None)), base);
            assert_eq!(
                compose_enhanced(&tiles, &palette, None, &view, &mut E3(Some(Arc::new(RegionSet::default())))),
                base
            );
            assert_eq!(compose_enhanced(&tiles, &palette, None, &view, &mut E3(Some(Arc::new(nomatch.clone())))), base);
            // And the GPU-side layers carry no tile map for a set that matches nothing.
            let l =
                layers_2d_replaced(&tiles, &palette, &view, false, &mut |_| None, Some((&nomatch, &mut |_| Some(0))));
            assert!(l.tiles.is_none());
        }
    }

    #[test]
    fn region_map_composes_as_the_software_does() {
        let palette: Vec<u8> = (0..0x2000).map(|i| (i * 13 + 5) as u8).collect();
        for seed in 0..3 {
            let tiles = random_tiles(seed);
            // Two regions cut from the frame's own maps, one with a wildcard.
            let mut a = layout_at(&tiles, &palette, 1, 9, 12, 3, 2);
            let b = layout_at(&tiles, &palette, 2, 40, 3, 2, 2);
            a[4] = CellKey::Any;
            let defs = vec![
                RegionDef {
                    name: "a".into(),
                    w: 3,
                    h: 2,
                    cells: a,
                    plane: Plane::Any,
                    layer: Layer::Any,
                    at: None,
                    unknown: vec![],
                },
                RegionDef {
                    name: "b".into(),
                    w: 2,
                    h: 2,
                    cells: b,
                    plane: Plane::Any,
                    layer: Layer::Any,
                    at: None,
                    unknown: vec![],
                },
            ];
            let set = Arc::new(RegionSet::new(defs, |n| {
                Some(if n == "a" { solid_halves(48, 32) } else { solid_halves(32, 32) })
            }));
            let grid = match_regions(&tiles, &palette, &set);
            assert!(grid.any, "seed {seed}");
            let view = View::new(600, 16.0 / 9.0, Hud::Edges);
            for has_3d in [false, true] {
                let mut cells: Vec<Arc<Rgba>> = Vec::new();
                let mut by_key: HashMap<u64, u16> = HashMap::new();
                let l = layers_2d_replaced(
                    &tiles,
                    &palette,
                    &view,
                    has_3d,
                    &mut |_| None,
                    Some((&set, &mut |s: &Slice| {
                        Some(*by_key.entry(s.key).or_insert_with(|| {
                            cells.push(s.image.clone());
                            cells.len() as u16 - 1
                        }))
                    })),
                );
                assert!(l.tiles.as_ref().is_some_and(|m| m.replaced > 0));
                let mut layer = (vec![0u8; view.width * view.height * 3], vec![false; view.width * view.height]);
                layer.1[0] = has_3d;
                let mut sw = compose_enhanced(
                    &tiles,
                    &palette,
                    Some((&layer.0, &layer.1)),
                    &view,
                    &mut WithRegions(Some(set.clone())),
                );
                let mut mapped = compose_map(&l, &palette, &cells, &view, has_3d);
                sw[..3].fill(0);
                mapped[..3].fill(0);
                let differ = sw.chunks(3).zip(mapped.chunks(3)).filter(|(a, b)| a != b).count();
                assert_eq!(differ, 0, "seed {seed} 3d {has_3d}");
                // The regions changed the picture.
                let mut plain =
                    compose_enhanced(&tiles, &palette, Some((&layer.0, &layer.1)), &view, &mut WithRegions(None));
                plain[..3].fill(0);
                assert_ne!(plain, sw, "seed {seed}");
            }
        }
    }

    #[test]
    fn split_plane_scrolls_as_one_wide_surface() {
        let mut tiles = vec![0u8; 0x10_0000];
        let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
        // Plane A in left/right split mode, map 0 with line scroll; line 0
        // scrolls by 0x210: map 0 left of x = 16, map 1 from there.
        put(&mut tiles, VSCROLL, 0x4000);
        put(&mut tiles, HSCROLL, 0x8000);
        put(&mut tiles, LINE_SCROLL, 0x210);
        // Map 0's last column and map 1's first hold tiles 1 and 2 (pens 1, 2).
        put(&mut tiles, 63 * 2, 1);
        put(&mut tiles, 0x2000, 2);
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x11);
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x22);
        let at = |x| {
            let (map, scroll) = map_for(&tiles, 0, x, 0);
            sample(&tiles, map, scroll, x, 0, false).map(|s| s.0)
        };
        // The two maps meet at the split point with no gap: both scroll by
        // the line's value, not map 1 by its own HSCROLL.
        assert_eq!(at(8), Some(1));
        assert_eq!(at(15), Some(1));
        assert_eq!(at(16), Some(2));
        assert_eq!(at(23), Some(2));
        assert_eq!(at(24), None);
    }

    /// A centred HUD element (shifted by the whole `pad.round()`) lines up
    /// with the base layer (at the exact `pad`) at every output pixel, so
    /// no sliver of base shows at the picture's left edge (issue #29).
    #[test]
    fn centred_hud_lines_up_with_the_base() {
        for (h, aspect) in [(1080, 16.0 / 9.0), (1080, 1478.0 / 1080.0), (1080, 21.0 / 9.0), (720, 16.0 / 9.0)] {
            let view = View::new(h, aspect, Hud::Center);
            let centre = view.pad.round();
            for ox in 0..view.width {
                let ex = (ox as f32 + 0.5) / view.sx;
                let base_col = (ex - view.pad).floor();
                let hud_col = view.hud_x(ex).floor() - centre;
                assert_eq!(hud_col, base_col, "{h} {aspect} ox {ox}");
            }
        }
    }

    #[test]
    fn wide_sides_carry_on_a_scrolled_back_plane() {
        let mut tiles = vec![0u8; 0x10_0000];
        let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
        // Plane B (map 2, window mask clear) is tile 1 (pen 1) everywhere
        // except map columns 62-63, tile 2 (pen 2): the 16 pixels past the
        // frame's right edge when unscrolled. Plane A is disabled.
        put(&mut tiles, VSCROLL, 0x8000);
        put(&mut tiles, VSCROLL + 2, 0x8000);
        for cell in 0..64 * 64 {
            put(&mut tiles, 2 * 0x2000 + cell * 2, if cell % 64 >= 62 { 2 } else { 1 });
        }
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x11);
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x22);
        let mut palette = vec![0u8; 0x2_0000];
        palette[0..2].copy_from_slice(&0x7c00u16.to_le_bytes()); // backdrop: blue
        palette[2..4].copy_from_slice(&0x001fu16.to_le_bytes()); // pen 1: red
        palette[4..6].copy_from_slice(&0x03e0u16.to_le_bytes()); // pen 2: green
        let (blue, red, green) = ([0, 0, 255], [255, 0, 0], [0, 255, 0]);
        let side = 40;
        let w = WIDTH + 2 * side;
        let widen = |tiles: &[u8], has_3d: bool| {
            let (base, _) = tile_planes_fast(tiles, &palette, false);
            widen_base(tiles, &palette, false, &base, side, has_3d.then_some(Hud::Edges), (None, &Pan::default()))
        };
        // Unscrolled: a page laid out for the frame; the sides stay backdrop.
        let out = widen(&tiles, true);
        assert_eq!(out[side], red);
        assert_eq!((out[0], out[w - 1]), (blue, blue));
        // Scrolled down a line: the sides carry on round the map. Right of
        // the frame, columns 62-63 then column 0 again; left of it, the
        // same columns going back, then 61.
        put(&mut tiles, VSCROLL + 4, 1);
        let out = widen(&tiles, true);
        assert_eq!(out[side + WIDTH], green);
        assert_eq!(out[side + WIDTH + 15], green);
        assert_eq!(out[side + WIDTH + 16], red);
        assert_eq!(out[side - 1], green);
        assert_eq!(out[side - 16], green);
        assert_eq!(out[side - 17], red);
        // A 2D screen: pillarboxed.
        let out = widen(&tiles, false);
        assert_eq!((out[0], out[w - 1], out[side]), ([0; 3], [0; 3], red));
    }

    #[test]
    fn the_next_maps_scroll_does_not_move_a_panorama_that_ends_in_its_own() {
        static SPEC: romset::SkySpec = romset::SkySpec {
            map: 2,
            slots: &[],
            sectors: 4,
            first_row: 0,
            layout: romset::SkyLayout::Ram { at: 0, column: 4, row: 2, rows: 2 },
        };
        let sky = crate::sky::SkySource::from_rom(&SPEC, &|_, _| None).expect("a place for one");
        let e = |c: usize, r: usize| (0x100 + 2 * c + r) as u16;
        let ram: Vec<u8> = (0..128).flat_map(|c| [e(c, 0), e(c, 1)]).flat_map(u16::to_le_bytes).collect();
        sky.hold(&ram, 1);
        // Map 2 holds half of each lap: no clear shift at its own scroll of 0, one at map 3's.
        let mut tiles = vec![0u8; 0x20_0000];
        let mut put = |at: usize, v: u16| tiles[at..at + 2].copy_from_slice(&v.to_le_bytes());
        for (c, r) in (0..64usize).flat_map(|c| [(c, 0), (c, 1)]) {
            put(2 * 0x2000 + (r * 64 + c) * 2, e(if c < 32 { c } else { c + 64 }, r));
        }
        put(VSCROLL + 4, 8);
        put(HSCROLL + 6, 256);
        // The lower half of the screen is map 3's.
        (HEIGHT / 2..HEIGHT).for_each(|y| (0..4).for_each(|w| put(MASK[1] + y * 8 + w * 2, 0xffff)));
        let shift = |h| sky.probe(&tiles, h).expect("in the map").shift;
        assert_eq!(shift(0), None);
        let (palette, base) = (vec![0u8; 0x2_0000], vec![[0; 3]; WIDTH * HEIGHT]);
        widen_base(&tiles, &palette, false, &base, 100, Some(Hud::Edges), (Some(&sky), &Pan::default()));
        assert_eq!(shift(0), None, "map 3's scroll says nothing of the sky");
        assert_eq!(shift(256), Some(0), "(what it would have said)");
    }

    #[test]
    fn wide_sides_continue_a_split_pair_as_a_ring() {
        let mut tiles = vec![0u8; 0x10_0000];
        let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
        // Plane B is a left/right split (vscroll bits 13-14 = 2) of maps 2 (tile 1, red) and
        // 3 (tile 2, green), split at pixel 100, map 2 on the left (hscroll bit 9); plane A off.
        put(&mut tiles, VSCROLL, 0x8000);
        put(&mut tiles, VSCROLL + 2, 0x8000);
        put(&mut tiles, VSCROLL + 4, 0x4001);
        put(&mut tiles, HSCROLL + 4, 0x200 | 100);
        for cell in 0..64 * 64 {
            put(&mut tiles, 2 * 0x2000 + cell * 2, 1);
            put(&mut tiles, 3 * 0x2000 + cell * 2, 2);
        }
        tiles[CHAR_BASE + 32..CHAR_BASE + 64].fill(0x11);
        tiles[CHAR_BASE + 64..CHAR_BASE + 96].fill(0x22);
        let mut palette = vec![0u8; 0x2_0000];
        palette[2..4].copy_from_slice(&0x001fu16.to_le_bytes());
        palette[4..6].copy_from_slice(&0x03e0u16.to_le_bytes());
        let (red, green) = ([255, 0, 0], [0, 255, 0]);
        let side = 450;
        let (base, _) = tile_planes_fast(&tiles, &palette, false);
        let out = widen_base(&tiles, &palette, false, &base, side, Some(Hud::Edges), (None, &Pan::default()));
        // The frame itself: red left of the split, green right of it.
        assert_eq!((out[side + 99], out[side + 100]), (red, green));
        // The ring: u = x - 100 runs 512 pixels in each map in turn. Left of the frame, u from
        // -1 to -512 is map 2 (red), then map 3 again (green)...
        assert_eq!((out[side - 1], out[side - 412], out[side - 413]), (red, red, green));
        // ...and right of it u 0-511 is map 3, then map 2.
        assert_eq!((out[side + 611], out[side + 612]), (green, red));
    }

    #[test]
    fn colour_bank_shares_tile_bits() {
        let mut tiles = vec![0u8; 0x10_0000];
        // Map 0 entry (0,0) = tile 0x0080 (bank bits 7..14 = 1), pen 3 everywhere.
        tiles[0..2].copy_from_slice(&0x0080u16.to_le_bytes());
        let off = CHAR_BASE + 0x80 * 32;
        tiles[off..off + 32].fill(0x33);
        assert_eq!(sample(&tiles, 0, 0, 0, 0, false), Some((0x10 | 3, false)));
    }
}
