//! The 2D device at 0xF100_0000: four layers of tiles, some shown in
//! front of the 3D picture and some behind it.
//!
//! What is here is read out of the games' own code and writes
//! (docs/hw/model3.md): one memory of little-endian words holding the
//! tiles' patterns, a word for each line of the screen that says which
//! layers show, the layers' maps and the colours; and registers, of
//! which the layers' scroll and one word of layer settings are
//! understood. The memory reads back what was written, which `scud`
//! relies on. Putting a layer "in front" or "behind" is by the games'
//! use of the bits, not by anything seen on a board.

use crate::sky::{self, Painting};
use std::sync::Arc;

/// Where the device's memory is, and how much of it the games use.
pub const BASE: u32 = 0xf100_0000;
pub const MEMORY: usize = 0x12_0000;
/// Its registers: little-endian words.
pub const REGISTERS: u32 = 0xf118_0000;
pub const REGISTER_BYTES: u32 = 0x100;

/// In the memory: a word for each line of the screen. Of layers 0 and 1
/// one shows in each column of 32 points, and of layers 2 and 3 one:
/// bit `31 - column` set for layer 0, bit `15 - column` set for layer 2
/// (the low half's order is taken to be the high half's).
pub const LINES: usize = 0x0f_7000;
/// Four tables of a scroll across for each line, 16 bits each, used
/// when a layer's scroll register has `SCROLL_BY_LINE` (in `vf3a`'s
/// code; `daytona2` moves its `ROLLING START!!` banner with it).
pub const LINE_SCROLLS: usize = 0x0f_6000;
pub const LINE_SCROLL_BYTES: usize = 0x400;
/// The layers' maps: 64 by 64 entries of 16 bits, two to a word, the
/// even one in the high half.
pub const MAPS: usize = 0x0f_8000;
pub const MAP_BYTES: usize = 0x2000;
pub const MAP_SIDE: usize = 64;
/// 32,768 colours, a word each: `SEE_THROUGH`, then five bits each of
/// blue, green and red.
pub const COLOURS: usize = 0x10_0000;
pub const SEE_THROUGH: u16 = 0x8000;

/// The register of layer settings: bit `8 + n` puts layer `n` in front
/// of the 3D picture, bit `12 + n` gives it points of four bits, not
/// eight.
pub const SETTINGS: u32 = 0x20;
/// Two registers of three signed bytes, the first for layers 0 and 1
/// and the second for 2 and 3: a fade of the layers' red (the low
/// byte), green and blue. -128 is black whatever the colour and 124
/// white (the games count to those and stop; `lostwsga` goes to 127).
/// Below 0 a colour keeps `128 + byte` parts in 128 of itself, and
/// above 0 it goes `byte` parts in 124 of the way to white (`faded`):
/// `lostwsga` writes -64, -64, -56 for the sky behind its T. rex in
/// the rain, and taken off the colour as so many levels that left the
/// clouds flat blue shapes, no red in them at all.
pub const FADE: u32 = 0x40;
/// The first layer's scroll register, the others after it: down from
/// bit 16, across from bit 0.
pub const SCROLL: u32 = 0x60;
pub const SCROLL_BY_LINE: u32 = 0x8000;

/// The points past the screen's edge in which a picture drawn for the
/// screen goes to black in a wider one (`Device::layers_widened`). `vs2`'s
/// title begins 48 points in from the left and the boxes of its roster 6:
/// mirrored, they would show from there on.
const ENDING: usize = 24;

pub const LAYERS: usize = 4;
/// What of a layer is on the screen.
pub const WIDTH: usize = 496;
pub const HEIGHT: usize = 384;
/// A tile's side, and how many points a layer's map is across and down.
const TILE: usize = 8;
const SIDE: usize = MAP_SIDE * TILE;
/// How many points of one colour at a line's end make it plain there
/// (`Device::layers_widened`).
const PLAIN: usize = 8;
/// How many points in from the screen's sides writing that slides
/// across by line fades in a wider picture (`Device::layers_widened`).
pub const SLIDE_FADE: usize = 20;

#[derive(Clone)]
pub struct Device {
    /// The memory's bytes as they were written.
    memory: Vec<u8>,
    /// The registers' words.
    registers: [u32; (REGISTER_BYTES / 4) as usize],
    /// The whole of the painting layer `sky::LAYER` shows a part of, if
    /// the game has one (`Machine::hold_sky`). Not the device's.
    pub painting: Option<Arc<Painting>>,
}

impl Device {
    /// Become a copy of `from`, in the memory this one has (a clone
    /// without a new allocation, for a copy made every frame).
    pub fn copy_from(&mut self, from: &Device) {
        self.memory.clone_from(&from.memory);
        self.registers = from.registers;
        self.painting.clone_from(&from.painting);
    }
}

impl Default for Device {
    fn default() -> Device {
        Device { memory: vec![0; MEMORY], registers: [0; (REGISTER_BYTES / 4) as usize], painting: None }
    }
}

impl Device {
    fn memory_at(addr: u32, len: usize) -> Option<usize> {
        let at = addr.checked_sub(BASE)? as usize;
        (at + len <= MEMORY).then_some(at)
    }

    /// Write `len` bytes at `addr`, the most significant byte of `value`
    /// first; false if `addr` is not the device's.
    pub fn write(&mut self, addr: u32, len: usize, value: u32) -> bool {
        if let Some(at) = Device::memory_at(addr, len) {
            for (k, b) in self.memory[at..at + len].iter_mut().enumerate() {
                *b = (value >> (8 * (len - 1 - k))) as u8;
            }
            return true;
        }
        match addr.checked_sub(REGISTERS).filter(|&r| r < REGISTER_BYTES && r % 4 == 0 && len == 4) {
            Some(r) => self.registers[r as usize / 4] = value.swap_bytes(),
            None => return false,
        }
        true
    }

    /// The memory's bytes and the registers' words, as they are.
    pub fn contents(&self) -> (&[u8], &[u32]) {
        (&self.memory, &self.registers)
    }

    /// What the memory holds at `addr`. The registers are not read back
    /// here: what the board gives for them is unknown.
    pub fn read(&self, addr: u32, len: usize) -> Option<u32> {
        let at = Device::memory_at(addr, len)?;
        Some(self.memory[at..at + len].iter().fold(0, |v, &b| v << 8 | u32::from(b)))
    }

    /// The register at `offset` from `REGISTERS`, as last written.
    pub fn register(&self, offset: u32) -> u32 {
        self.registers.get(offset as usize / 4).copied().unwrap_or(0)
    }

    /// The memory's word `at` bytes in.
    fn word(&self, at: usize) -> u32 {
        self.memory.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Layer `layer` is in front of the 3D picture.
    pub fn in_front(&self, layer: usize) -> bool {
        self.register(SETTINGS) >> (8 + layer) & 1 != 0
    }

    /// Layer `layer`'s points are four bits, not eight.
    pub fn four_bits(&self, layer: usize) -> bool {
        self.register(SETTINGS) >> (12 + layer) & 1 != 0
    }

    /// The colour (with `SEE_THROUGH`) of layer `layer`'s map at the
    /// point `x`, `y` of the map, before any scroll.
    pub fn map_point(&self, layer: usize, x: usize, y: usize) -> u16 {
        let (x, y) = (x % SIDE, y % SIDE);
        let (column, row) = (x / TILE, y / TILE);
        let pair = self.word(MAPS + layer * MAP_BYTES + 4 * (row * MAP_SIDE / 2 + column / 2));
        self.entry_point(layer, (if column.is_multiple_of(2) { pair >> 16 } else { pair }) as u16, x % TILE, y % TILE)
    }

    /// The colour at the point `inside`, `down` of the tile map entry
    /// `entry` of layer `layer` names.
    fn entry_point(&self, layer: usize, entry: u16, inside: usize, down: usize) -> u16 {
        let entry = usize::from(entry);
        // A tile number names 64 bytes of patterns: one tile of 8-bit
        // points, the leftmost in a row's first word's top byte; or two
        // of 4-bit points, the entry's top bit choosing the second.
        let tile = (entry & 0x3fff) * 64;
        let colour = if self.four_bits(layer) {
            let row = self.word(tile + (entry >> 15) * 32 + 4 * down);
            entry & 0x7ff0 | (row >> (28 - 4 * inside) & 15) as usize
        } else {
            let half = self.word(tile + 8 * down + 4 * (inside / 4));
            entry & 0x7f00 | (half >> (24 - 8 * (inside % 4)) & 255) as usize
        };
        self.word(COLOURS + 4 * colour) as u16
    }

    /// The colour (with `SEE_THROUGH`) layer `layer` has at the screen's
    /// point `x`, `y`, by its scroll.
    pub fn point(&self, layer: usize, x: usize, y: usize) -> u16 {
        let (across, down) = self.scroll(layer, y);
        self.map_point(layer, x + across, y + down)
    }

    /// How far into its map layer `layer` is at the screen's line `y`:
    /// across and down.
    fn scroll(&self, layer: usize, y: usize) -> (usize, usize) {
        let scroll = self.register(SCROLL + 4 * layer as u32);
        let across = if scroll & SCROLL_BY_LINE != 0 {
            let pair = self.word(LINE_SCROLLS + layer * LINE_SCROLL_BYTES + 4 * (y / 2 % (LINE_SCROLL_BYTES / 4)));
            if y.is_multiple_of(2) {
                pair >> 16
            } else {
                pair
            }
        } else {
            scroll
        };
        ((across & 0x1ff) as usize, (scroll >> 16 & 0x1ff) as usize)
    }

    /// What [`Device::point`] gives for the points from `x` on of line
    /// `y`, a tile at a time.
    fn points(&self, layer: usize, x: usize, y: usize, out: &mut [u16]) {
        let (across, down) = self.scroll(layer, y);
        let four_bits = self.four_bits(layer);
        let (mut x, y) = (x + across, (y + down) % SIDE);
        let row = MAPS + layer * MAP_BYTES + 4 * (y / TILE * MAP_SIDE / 2);
        let mut done = 0;
        while done < out.len() {
            let (column, inside) = (x % SIDE / TILE, x % TILE);
            let pair = self.word(row + 4 * (column / 2));
            let entry = (if column.is_multiple_of(2) { pair >> 16 } else { pair & 0xffff }) as usize;
            let tile = (entry & 0x3fff) * 64;
            let n = (TILE - inside).min(out.len() - done);
            let out = &mut out[done..done + n];
            let colour = |colour: usize| self.word(COLOURS + 4 * colour) as u16;
            if four_bits {
                let points = self.word(tile + (entry >> 15) * 32 + 4 * (y % TILE));
                for (k, out) in (inside..).zip(out) {
                    *out = colour(entry & 0x7ff0 | (points >> (28 - 4 * k) & 15) as usize);
                }
            } else {
                let at = tile + 8 * (y % TILE);
                let points = u64::from(self.word(at)) << 32 | u64::from(self.word(at + 4));
                for (k, out) in (inside..).zip(out) {
                    *out = colour(entry & 0x7f00 | (points >> (56 - 8 * k) & 255) as usize);
                }
            }
            (x, done) = (x + n, done + n);
        }
    }

    /// The screen's points of the layers behind the 3D picture and of
    /// those in front of it, four bytes a point (red, green, blue, and
    /// 255, or all 0 where there is nothing): [`Device::colour`] of
    /// every point both ways.
    pub fn layers(&self) -> [Vec<u8>; 2] {
        const COLUMN: usize = 32;
        let mut out = [(); 2].map(|()| vec![0; 4 * WIDTH * HEIGHT]);
        let front = [0, 1, 2, 3].map(|layer| usize::from(self.in_front(layer)));
        // Each five bits of a colour under the fade of each pair.
        let faded = [0, 2].map(|layer| {
            self.fade(layer).map(|fade| {
                let mut levels = [0u8; 32];
                for (five, level) in levels.iter_mut().enumerate() {
                    *level = self::faded((five << 3 | five >> 2) as u8, fade);
                }
                levels
            })
        });
        for y in 0..HEIGHT {
            for x in (0..WIDTH).step_by(COLUMN) {
                let n = COLUMN.min(WIDTH - x);
                let shown = self.showing(x, y);
                let mut points = [[0u16; COLUMN]; 2];
                for (layer, points) in shown.into_iter().zip(&mut points) {
                    self.points(layer, x, y, &mut points[..n]);
                }
                // The layer underneath first, so that the one over it is
                // what is left where both have a point on one side.
                for pair in [1, 0] {
                    let out = &mut out[front[shown[pair]]][4 * (y * WIDTH + x)..][..4 * n];
                    for (here, &c) in out.as_chunks_mut::<4>().0.iter_mut().zip(&points[pair]) {
                        if c & SEE_THROUGH == 0 {
                            let of = |part: usize| faded[pair][part][usize::from(c >> (5 * part) & 31)];
                            *here = [of(0), of(1), of(2), 255];
                        }
                    }
                }
            }
        }
        out
    }

    /// [`Device::layers`] for a picture `more` points wider than the
    /// screen on each side. The board has nothing there, so this is made
    /// up, a line at a time, from what is at the screen's edge:
    ///
    /// - one colour for `PLAIN` points (a bar, a fade, an empty ground):
    ///   the colour goes on, but in front for a layer sliding across on
    ///   that line ([`Device::sliding`]: a banner's edge is no bar), which
    ///   fades out towards the screen's sides instead (`fade_sliding`);
    /// - else, behind the 3D picture, a layer that shows a part of a
    ///   painting (`sky`) goes on as the painting does;
    /// - else, behind it, the layer goes on as its map does
    ///   to the end of its picture, and from there is mirrored, unless
    ///   the map joins up with itself (`ends`). What other layers have
    ///   over it, writing say, is not repeated. A picture drawn for the
    ///   screen may have writing of its own (`srally2`'s `NAME ENTRY`,
    ///   the title in `vs2`'s), and goes to black within `ENDING` points,
    ///   before that comes round backwards: all its lines, those of one
    ///   colour too, unless both sides are, all the way down. A ground
    ///   of one colour that stands still goes on as that colour;
    /// - else nothing: what is in front is writing and dials.
    ///
    /// But a page drawn for the screen ([`page`]) has black beside it, all
    /// the way down, over the 3D picture too.
    pub fn layers_widened(&self, more: usize) -> [Vec<u8>; 2] {
        self.widened(self.layers(), more)
    }

    /// [`Device::layers_widened`] of the screen's layers as
    /// [`Device::layers`] made them.
    pub fn widened(&self, layers: [Vec<u8>; 2], more: usize) -> [Vec<u8>; 2] {
        self.widen(layers, more, None)
    }

    /// [`Device::layers_widened`] with what is in front of the 3D picture
    /// placed a point at a time: the screen's point `x`, `y` goes
    /// `shift(x, y)` points into the wider layer (`more` for one that
    /// stays in the middle; the HUD at the edges, `hud_edges`). The
    /// screen's layers (`layers`) are given, as [`Device::layers`] made
    /// them.
    pub fn widened_with(
        &self,
        layers: [Vec<u8>; 2],
        more: usize,
        shift: &dyn Fn(usize, usize) -> usize,
    ) -> [Vec<u8>; 2] {
        self.widen(layers, more, Some(shift))
    }

    /// Whether layer `layer` is moved across by line (`SCROLL_BY_LINE`)
    /// at the screen's line `y` to somewhere else than its own scroll: a
    /// banner sliding across (`daytona2`'s and `scud`'s `ROLLING
    /// START`). The layer's other lines (`daytona2`'s `POSITION` box
    /// shares the layer) stay where its scroll puts them.
    pub fn sliding(&self, layer: usize, y: usize) -> bool {
        let scroll = self.register(SCROLL + 4 * layer as u32);
        scroll & SCROLL_BY_LINE != 0 && self.scroll(layer, y).0 != (scroll & 0x1ff) as usize
    }

    /// Which of the screen's points in front of the 3D picture are of a
    /// layer [`Device::sliding`] on their line, a point each, row by row;
    /// empty when none of the layers in front is moved by line.
    pub fn front_sliding(&self) -> Vec<bool> {
        let by_line = |l: usize| self.in_front(l) && self.register(SCROLL + 4 * l as u32) & SCROLL_BY_LINE != 0;
        if !(0..LAYERS).any(by_line) {
            return Vec::new();
        }
        let mut out = vec![false; WIDTH * HEIGHT];
        for y in 0..HEIGHT {
            let slides = [0, 1, 2, 3].map(|l| by_line(l) && self.sliding(l, y));
            if !slides.iter().any(|&s| s) {
                continue;
            }
            for x in 0..WIDTH {
                out[y * WIDTH + x] = self.of_sliding(&slides, x, y);
            }
        }
        out
    }

    /// Whether the screen's point `x`, `y` in front of the 3D picture is
    /// of a layer that `slides` (by layer, on line `y`).
    fn of_sliding(&self, slides: &[bool; LAYERS], x: usize, y: usize) -> bool {
        let shown = self.showing(x, y).into_iter().filter(|&l| self.in_front(l));
        let of = shown.into_iter().find(|&l| self.point(l, x, y) & SEE_THROUGH == 0);
        of.is_some_and(|l| slides[l])
    }

    /// Fade out the points of `front` (the layer in front, RGBA, as
    /// [`Device::layers`] made it) that slide across by line
    /// ([`Device::sliding`]: `daytona2`'s and `scud`'s `ROLLING START`)
    /// towards the screen's sides, over the last [`SLIDE_FADE`] points,
    /// by their alpha (the GPU mixes them with what is under them,
    /// `gpu::m3`'s layer in front). For a wider picture: the board has
    /// nothing past its sides, and such writing stays in the middle, so
    /// it would be cut there, a hard edge in the picture; faded, it comes
    /// and goes softly. Carried on past the sides it would show the other
    /// end of the layer coming round (its map joins up with itself).
    /// Model 3's own: Model 2's sliding pieces with the HUD at the edges
    /// are read past the screen's sides from its tile planes, which go on
    /// there (`model2::video::slide`), so they are not cut.
    fn fade_sliding(&self, front: &mut [u8]) {
        let by_line = |l: usize| self.in_front(l) && self.register(SCROLL + 4 * l as u32) & SCROLL_BY_LINE != 0;
        if !(0..LAYERS).any(by_line) {
            return;
        }
        for y in 0..HEIGHT {
            let slides = [0, 1, 2, 3].map(|l| by_line(l) && self.sliding(l, y));
            if !slides.iter().any(|&s| s) {
                continue;
            }
            for k in 0..SLIDE_FADE {
                // Smooth at both ends of the ramp, from just over 0
                // (0 is no point at all) to just under whole.
                let t = (k + 1) as f32 / (SLIDE_FADE + 1) as f32;
                let alpha = ((t * t * (3.0 - 2.0 * t)) * 255.0).round().clamp(1.0, 255.0) as u8;
                for x in [k, WIDTH - 1 - k] {
                    let at = 4 * (y * WIDTH + x) + 3;
                    if front[at] != 0 && self.of_sliding(&slides, x, y) {
                        front[at] = alpha;
                    }
                }
            }
        }
    }

    fn widen(&self, screen: [Vec<u8>; 2], more: usize, shifts: Option<&dyn Fn(usize, usize) -> usize>) -> [Vec<u8>; 2] {
        if more == 0 {
            return screen;
        }
        let mut screen = screen;
        self.fade_sliding(&mut screen[1]);
        let wide = WIDTH + 2 * more;
        let ends = [0, 1, 2, 3].map(|layer| if self.in_front(layer) { None } else { self.ends(layer) });
        let page = page(&screen[1]);
        // Where in its painting the layer that has one is, in tiles.
        let painting = self.painting.as_deref().filter(|_| !page && !self.in_front(sky::LAYER));
        let painting = painting.and_then(|p| Some((p, p.locate(sky::shown(|at| self.word(at)))?)));
        let mut side = 0;
        screen.map(|screen| {
            let front = side == 1;
            side += 1;
            let mut out = vec![0; 4 * wide * HEIGHT];
            // Whether both sides are of one colour a line, all the way down
            // (a picture that ends goes to black past both or neither),
            // and the one colour of both, if there is one: a ground.
            let sides = || {
                let lines = screen.as_chunks::<{ 4 * WIDTH }>().0.iter().map(|l| l.as_chunks::<4>().0);
                lines.map(|l| [&l[..PLAIN], &l[WIDTH - PLAIN..]])
            };
            let flat = sides().flatten().all(|side| side.iter().all(|p| *p == side[0]));
            let first = screen.as_chunks::<4>().0[0];
            let ground = flat && first[3] != 0 && sides().flatten().all(|side| side[0] == first);
            for (y, (line, out)) in
                screen.as_chunks::<{ 4 * WIDTH }>().0.iter().zip(out.chunks_exact_mut(4 * wide)).enumerate()
            {
                let (line, out) = (line.as_chunks::<4>().0, out.as_chunks_mut::<4>().0);
                // The shift of the cell at column `x`, in front.
                let shift = |x: usize| shifts.filter(|_| front).map_or(more, |s| s(x, y));
                match shifts.filter(|_| front) {
                    None => out[more..more + WIDTH].copy_from_slice(line),
                    Some(_) => {
                        for (x, &p) in line.iter().enumerate().filter(|(_, p)| p[3] != 0) {
                            out[x + shift(x)] = p;
                        }
                    }
                }
                if page {
                    if front {
                        let (left, right) = out.split_at_mut(more + WIDTH);
                        left[..more].fill([0, 0, 0, 255]);
                        right.fill([0, 0, 0, 255]);
                    }
                    continue;
                }
                for right in [false, true] {
                    // The `k`th point from the edge, inwards.
                    let inside = |k: usize| line[if right { WIDTH - 1 - k } else { k }];
                    let edge = inside(0);
                    // (What is at the edge and went to it, the HUD at the
                    // edges, has nothing to carry on.)
                    if edge[3] == 0 || shift(if right { WIDTH - 1 } else { 0 }) != more {
                        continue;
                    }
                    let even = (1..PLAIN).all(|k| inside(k) == edge);
                    // The layer the edge's point is of.
                    let x = if right { WIDTH - 1 } else { 0 };
                    let Some(of) = self
                        .showing(x, y)
                        .into_iter()
                        .find(|&l| self.in_front(l) == front && self.point(l, x, y) & SEE_THROUGH == 0)
                        .filter(|_| even || !front)
                        // (Writing that slides across by line fades out
                        // at the screen's edge, not drawn on as a bar.)
                        .filter(|&l| !front || !self.sliding(l, y))
                    else {
                        continue;
                    };
                    // One colour at the edge of a picture that goes on past
                    // it (a cloud's white) is no bar.
                    // Nor is it but in a ground that stands still, a logo's
                    // (`eca`'s and its round again beside it).
                    let still = || ground && self.scroll(of, y).0 == 0;
                    let plain = even && (front || (flat && ends[of] == Some(WIDTH)) || still());
                    let painted = painting.filter(|_| of == sky::LAYER);
                    for k in 0..more {
                        let here = if let Some((p, (column, row))) = painted {
                            let (from, down) = self.scroll(of, y);
                            // (A little before the map's first is its last.)
                            let near = |n: usize| if n >= SIDE / 2 { n as i32 - SIDE as i32 } else { n as i32 };
                            let side = TILE as i32;
                            let x = column * side + near(from) + if right { (WIDTH + k) as i32 } else { -1 - k as i32 };
                            let y = row * side + near(down) + y as i32;
                            let entry = p.entry(x.div_euclid(side), y.div_euclid(side));
                            let c =
                                self.entry_point(of, entry, x.rem_euclid(side) as usize, y.rem_euclid(side) as usize);
                            if c & SEE_THROUGH != 0 {
                                continue;
                            }
                            let [r, g, b] = self.shown(of, c);
                            [r, g, b, 255]
                        } else if plain {
                            edge
                        } else {
                            // The layer's own point: what another has
                            // over it, writing say, is not repeated.
                            let (from, down) = self.scroll(of, y);
                            let x = beyond(ends[of], from, k, right);
                            let c = self.map_point(of, x, y + down);
                            if c & SEE_THROUGH != 0 {
                                continue;
                            }
                            let mut colour = self.shown(of, c);
                            if ends[of] == Some(WIDTH) {
                                let over = more.min(ENDING);
                                colour = colour.map(|c| (usize::from(c) * over.saturating_sub(k) / over) as u8);
                            }
                            let [r, g, b] = colour;
                            [r, g, b, 255]
                        };
                        out[if right { more + WIDTH + k } else { more - 1 - k }] = here;
                    }
                }
            }
            out
        })
    }

    /// How far across its map layer `layer`'s picture goes, if it ends:
    /// where the screen does, or at the map's end (`vf3a`'s sky is a
    /// painting, of which the map has the part on the screen);
    /// None for a map that joins up with itself. It ends where the
    /// points either side of a line are less alike than points side by
    /// side usually are.
    fn ends(&self, layer: usize) -> Option<usize> {
        let apart = |x: usize| -> u32 {
            let lines = (0..SIDE).step_by(4);
            lines
                .map(|y| {
                    let (a, b) = (self.map_point(layer, x, y), self.map_point(layer, x + 1, y));
                    if (a | b) & SEE_THROUGH != 0 {
                        return if a & b & SEE_THROUGH != 0 { 0 } else { 31 };
                    }
                    let part = |c: u16, part: u32| u32::from(c >> (5 * part) & 31);
                    (0..3).map(|p| part(a, p).abs_diff(part(b, p))).sum()
                })
                .sum()
        };
        let usual = (0..8).map(|k| apart(64 * k + 31)).sum::<u32>() / 8;
        let most = 2 * usual + 64;
        if apart(WIDTH - 1) > most {
            Some(WIDTH)
        } else {
            (apart(SIDE - 1) > most).then_some(SIDE)
        }
    }

    /// The two layers that show at the screen's point `x`, `y`: one of 0
    /// and 1, then one of 2 and 3.
    pub fn showing(&self, x: usize, y: usize) -> [usize; 2] {
        let (line, column) = (self.word(LINES + 4 * y), x / 32);
        [if line >> (31 - column) & 1 != 0 { 0 } else { 1 }, if line >> (15 - column) & 1 != 0 { 2 } else { 3 }]
    }

    /// The solid colour the layers in front of the 3D picture
    /// (`front`), or those behind it, have at the screen's point `x`,
    /// `y`: red, green, blue. Layer 0 or 1 is taken to be over 2 or 3.
    pub fn colour(&self, x: usize, y: usize, front: bool) -> Option<[u8; 3]> {
        let shown = self.showing(x, y).into_iter().filter(|&layer| self.in_front(layer) == front);
        shown
            .map(|layer| (layer, self.point(layer, x, y)))
            .find(|(_, c)| c & SEE_THROUGH == 0)
            .map(|(layer, c)| self.shown(layer, c))
    }

    /// A colour of layer `layer` as it is shown: under the layer's fade.
    fn shown(&self, layer: usize, c: u16) -> [u8; 3] {
        let fade = self.fade(layer);
        let mut colour = rgb(c);
        for (c, fade) in colour.iter_mut().zip(fade) {
            *c = faded(*c, fade);
        }
        colour
    }

    /// Layer `layer`'s fade of red, green and blue (`FADE`): three
    /// signed bytes.
    pub fn fade(&self, layer: usize) -> [i32; 3] {
        let word = self.register(FADE + 4 * (layer as u32 / 2));
        [0, 8, 16].map(|shift| i32::from((word >> shift) as u8 as i8))
    }
}

/// Whether `front`, the screen's layer in front of the 3D picture, is a
/// page drawn for the 4:3 screen: solid all the way down one of the
/// screen's sides, and not in plain colours alone (a fade, a wipe), which
/// go on. Such a page can be in pieces, some behind the 3D picture
/// (`vf3a`'s character select: its one wooden board is on three layers),
/// or have a scene going on behind it (its card for the next fight), so
/// made up a line at a time its sides do not match.
fn page(front: &[u8]) -> bool {
    let lines = front.as_chunks::<{ 4 * WIDTH }>().0;
    [false, true].into_iter().any(|right| {
        let inside = |line: &[u8; 4 * WIDTH], k: usize| {
            let x = if right { WIDTH - 1 - k } else { k };
            line.as_chunks::<4>().0[x]
        };
        let plain = |line: &[u8; 4 * WIDTH]| (1..PLAIN).all(|k| inside(line, k) == inside(line, 0));
        lines.iter().all(|l| inside(l, 0)[3] == 255) && !lines.iter().all(plain)
    })
}

/// Where in a map the point `k` beyond the screen's left or `right` edge
/// is, for a picture that ends at `end` (`Device::ends`) with the screen
/// starting `from` points into it.
fn beyond(end: Option<usize>, from: usize, k: usize, right: bool) -> usize {
    match (end, right) {
        // The screen starts in the picture: its first point is an end.
        (Some(end), false) if k >= from && from < end => k - from,
        (_, false) => from + 2 * SIDE - 1 - k,
        // The screen ends in the picture: its last point is one.
        (Some(end), true) if from + WIDTH <= end && from + WIDTH + k >= end => 2 * end - 1 - (from + WIDTH + k),
        (_, true) => from + WIDTH + k,
    }
}

/// The most a fade's byte is counted as: white.
const FADE_WHITE: i32 = 124;

/// A part of a colour under a fade's byte (`FADE`): below 0 so much of
/// it less, to nothing at -128; above 0 so much of the way to 255,
/// there at `FADE_WHITE`.
pub fn faded(colour: u8, fade: i32) -> u8 {
    let colour = i32::from(colour);
    let to = if fade < 0 {
        colour * (128 + fade.max(-128)) / 128
    } else {
        colour + (255 - colour) * fade.min(FADE_WHITE) / FADE_WHITE
    };
    to as u8
}

/// A colour's red, green and blue.
pub fn rgb(colour: u16) -> [u8; 3] {
    [0, 5, 10].map(|shift| {
        let five = (colour >> shift & 31) as u8;
        five << 3 | five >> 2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wider_picture_goes_on_to_its_backdrops_end_and_back() {
        let at = |end, from, right| [0, 1, 4, 5].map(|k| beyond(end, from, k, right) % SIDE);
        // A picture as wide as the screen is mirrored at once.
        assert_eq!(at(Some(WIDTH), 0, false), [0, 1, 4, 5]);
        assert_eq!(at(Some(WIDTH), 0, true), [495, 494, 491, 490]);
        // One as wide as the map, with the screen 12 points into it,
        // has 4 more on the right and 12 on the left.
        assert_eq!(at(Some(SIDE), 12, true), [508, 509, 511, 510]);
        assert_eq!(at(Some(SIDE), 12, false), [11, 10, 7, 6]);
        assert_eq!(at(Some(SIDE), 2, false), [1, 0, 2, 3]);
        // One that joins up goes round.
        assert_eq!(at(None, 0, false), [511, 510, 507, 506]);
        assert_eq!(at(None, 12, true), [508, 509, 0, 1]);
    }

    /// A picture drawn for the screen, behind the 3D picture, goes to black
    /// past both sides if either is not plain, its plain lines too; a
    /// ground of one colour goes on as it is.
    #[test]
    fn a_picture_that_ends_with_the_screen_goes_to_black_beside_it() {
        let mut d = Device::default();
        let mut put = |at: usize, w: u32| d.memory[at..at + 4].copy_from_slice(&w.to_le_bytes());
        // Layer 1: grey as far as the screen goes, see-through past it,
        // and one black point near the left edge of the top lines.
        put(COLOURS, u32::from(SEE_THROUGH));
        put(COLOURS + 4 * 0x100, 0x4210);
        for row in 0..MAP_SIDE {
            for pair in 0..WIDTH / TILE / 2 {
                put(MAPS + MAP_BYTES + 4 * (row * MAP_SIDE / 2 + pair), 0x0100_0100);
            }
        }
        put(MAPS + MAP_BYTES, 0x0101_0100);
        put(0x101 * 64, 1);
        // A ground all of one colour, a logo in the middle, and its map
        // joining up with itself: the colour goes on.
        let mut logo = d.clone();
        logo.memory[MAPS + MAP_BYTES..MAPS + 2 * MAP_BYTES].fill(0);
        for at in (MAPS + MAP_BYTES..MAPS + 2 * MAP_BYTES).step_by(4) {
            logo.memory[at..at + 4].copy_from_slice(&0x0100_0100u32.to_le_bytes());
        }
        // (Past the screen it has the logo's black point again.)
        for row in 0..MAP_SIDE {
            let at = MAPS + MAP_BYTES + 4 * (row * MAP_SIDE / 2 + WIDTH / TILE / 2);
            logo.memory[at..at + 4].copy_from_slice(&0x0101_0101u32.to_le_bytes());
        }
        assert_eq!(d.ends(1), Some(WIDTH));
        let more = 60;
        let wide = d.layers_widened(more);
        let (all, white) = (logo.layers_widened(more), logo.layers()[0].as_chunks::<4>().0[0]);
        assert!(all[0].as_chunks::<4>().0.iter().all(|&p| p == white), "a ground goes on");
        for y in [0, 200] {
            let line = &wide[0].as_chunks::<4>().0[y * (WIDTH + 2 * more)..][..WIDTH + 2 * more];
            let grey = line[more];
            assert!(grey[0] > 100 && grey[3] == 255, "{grey:?}");
            let left: Vec<u8> = (0..more).map(|k| line[more - 1 - k][0]).collect();
            assert!(left[10] < grey[0] && left[20] < left[10], "line {y} goes down: {left:?}");
            assert!(left[ENDING..].iter().all(|&c| c == 0), "line {y} is black from there: {left:?}");
            let right = &line[more + WIDTH..];
            assert!(right[ENDING..].iter().all(|p| p[0] == 0), "and so is the other side, plain or not");
        }
    }

    /// A page in front, solid down one side, has black beside it on both;
    /// one plain colour all over goes on, and one with a gap is no page.
    #[test]
    fn a_page_for_the_screen_has_black_beside_it() {
        let mut picture = vec![255u8; 4 * WIDTH * HEIGHT];
        assert!(!page(&picture), "plain: a fade");
        // Not plain by the left edge, on one line.
        picture[4 * (200 * WIDTH + 3)] = 0;
        assert!(page(&picture));
        // See-through down the right: still a page by its left.
        (0..HEIGHT).for_each(|y| picture[4 * (y * WIDTH + WIDTH - 1) + 3] = 0);
        assert!(page(&picture));
        picture[4 * (300 * WIDTH) + 3] = 0;
        assert!(!page(&picture), "a gap on either side");

        let (more, mut front) = (10, vec![200u8; 4 * WIDTH * HEIGHT]);
        front.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        front[4 * (200 * WIDTH + 3)] = 0;
        let wide = Device::default().widened([vec![0; 4 * WIDTH * HEIGHT], front], more);
        for y in [0, 200, HEIGHT - 1] {
            let line = &wide[1].as_chunks::<4>().0[y * (WIDTH + 2 * more)..][..WIDTH + 2 * more];
            assert!(line[..more].iter().chain(&line[more + WIDTH..]).all(|&p| p == [0, 0, 0, 255]), "{y}");
            assert_eq!(line[more], [200, 200, 200, 255]);
        }
    }

    /// Writing in front that slides across by line fades out over the
    /// last `SLIDE_FADE` points at the screen's sides in a wider picture,
    /// never to nothing; the same line standing, or the board's own
    /// picture, is whole.
    #[test]
    fn writing_sliding_across_fades_at_the_screen_s_sides() {
        let mut t = Device::default();
        let register = |t: &mut Device, at: u32, v: u32| assert!(t.write(REGISTERS + at, 4, v.swap_bytes()));
        // Layer 3 (each line's second) in front, all of it a solid black,
        // scrolled 5 across by its register and 0 by its lines: sliding.
        register(&mut t, SETTINGS, 1 << (8 + 3));
        register(&mut t, SCROLL + 12, SCROLL_BY_LINE | 5);
        let more = 10;
        let alpha = |layers: &[Vec<u8>; 2], x: usize| layers[1][4 * x + 3];
        let wide = t.layers_widened(more);
        let ramp: Vec<u8> = (0..SLIDE_FADE).map(|k| alpha(&wide, more + k)).collect();
        assert!(ramp[0] > 0 && ramp.is_sorted() && ramp[SLIDE_FADE - 1] < 255, "{ramp:?}");
        assert_eq!(alpha(&wide, more + SLIDE_FADE), 255);
        assert_eq!(alpha(&wide, more + WIDTH - 1), ramp[0], "the same at the right");
        assert_eq!((alpha(&wide, more - 1), alpha(&wide, more + WIDTH)), (0, 0), "not carried on");
        assert!(t.layers()[1].as_chunks::<4>().0.iter().all(|p| p[3] == 255), "the board's own: whole");
        // Standing: the register's scroll is the lines'.
        register(&mut t, SCROLL + 12, SCROLL_BY_LINE);
        let wide = t.layers_widened(more);
        assert_eq!((alpha(&wide, more), alpha(&wide, more + WIDTH - 1)), (255, 255));
    }
}

// Save states: the memory and the registers.
impl Device {
    /// The memory itself, for a state's size to be put right.
    pub(crate) fn memory_mut(&mut self) -> &mut Vec<u8> {
        &mut self.memory
    }
}

state::fields!(Device { memory, registers });
