//! What the games leave in PCI device 13's memories for it to draw: a
//! list of views, each with a tree of nodes that ends in models.
//!
//! All of this is read off the data `vf3a` sends (docs/hw/model3.md has
//! how). The links between the records are what is known: following them
//! from the first record reaches records of the same few shapes and
//! nothing else. What a view sees and where a polygon's corners go are
//! known too (`draw` makes a picture from them); what most
//! of the other words mean is not.
//!
//! A model is a run of polygons, in the memory at `MEMORIES[3]` or in
//! the model ROM (`rom::model_words`). How long a polygon is and which
//! is a model's last are known; what it looks like is not.
//!
//! Two of the memories hold the records, as 32-bit little-endian words,
//! and a link is a word's address in them: the memory at `pci13::MEMORIES[0]`
//! is words 0 to 0x7F_FFFF, the one at `MEMORIES[1]` words 0x80_0000 up.
//! The top byte of a link says what it leads to.

use crate::pci13::Device;
use crate::tiles;
use std::collections::BTreeSet;

/// The low 24 bits of a link: an address.
pub const ADDRESS: u32 = 0x00ff_ffff;
/// The first word of the second memory, where the first view is.
pub const HIGH: u32 = 0x0080_0000;
/// In a link to a view or a node: there is none. In a node's link down:
/// it leads to a model, in another space of addresses (`MODEL_ROM`).
pub const LINK_NONE_OR_MODEL: u32 = 0x0100_0000;
/// In a list: this entry is the last.
pub const LINK_LAST: u32 = 0x0200_0000;
/// In a node's link down: it leads to a list of links.
pub const LINK_LIST: u32 = 0x0400_0000;
/// A link of all ones leads nowhere: `srally2` has some ninety under
/// the nodes of a stage's start (`0x0FFF_FFFF`). Read as a list it is
/// one at the last word of the memory that runs on round into the
/// first, a quarter of a million empty entries each time.
pub const LINK_NOTHING: u32 = 0x07ff_ffff;
/// Model addresses below this are words of the memory at
/// `pci13::MEMORIES[3]`, the ones from here up words of the model ROM
/// (`rom::model_words`).
pub const MODEL_ROM: u32 = 0x0080_0000;
/// `srally2`'s model ROM is twice as big and has the whole 24 bits of
/// model addresses, from 0. There the addresses below this are taken
/// to be the memory's: a guess between the most the game writes of the
/// memory (0x05_9D77 words) and the lowest model its scenes name in
/// the ROM (0x30_0000 or so). Where the board draws the line is
/// unknown.
pub const MODEL_MEMORY: u32 = 0x0010_0000;

/// The first model address that is the model ROM's, and the address of
/// the ROM's first word.
pub fn rom_from(rom: Option<&[u32]>) -> (u32, u32) {
    match rom {
        Some(r) if r.len() > MODEL_ROM as usize => (MODEL_MEMORY, 0),
        _ => (MODEL_ROM, MODEL_ROM),
    }
}

/// A view's record: 48 words. Word 1 links to the next view, word 2 to
/// its first node.
pub const VIEW_WORDS: u32 = 48;
pub const VIEW_NEXT: u32 = 1;
pub const VIEW_NODE: u32 = 2;
/// In a view's word 0: it goes on with the picture of the view before it
/// in its layer. `bass` has it on every view of a layer but the first
/// (docs/hw/model3.md, "A view's backdrop"); seen in no other game yet.
pub const VIEW_GOES_ON: u32 = 0x100;
/// A node's record, which the boards do not agree on: where its words
/// are. One word links down (to a node, a list or a model) and one to
/// the next node beside it; the low bits of another number a matrix of
/// the view's table (0: none), and three are an offset, as floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub node_words: u32,
    pub matrix: u32,
    pub offset: u32,
    pub down: u32,
    pub next: u32,
    /// Which word says where its textures are moved to
    /// (`texture_moved`), where a node has one.
    pub textures: Option<u32>,
    /// How many bits of a corner's coordinates are below the point.
    pub corner_bits: u32,
}

impl Layout {
    /// `vf3a`'s: 8 words. With 15 bits below a corner's point the parts
    /// of its fighters meet.
    pub const EIGHT: Layout =
        Layout { node_words: 8, matrix: 1, offset: 2, down: 5, next: 6, textures: None, corner_bits: 15 };
    /// `scudj`'s: 10 words, the same but for two more after the first.
    /// With 19 bits below a corner's point the parts of its cars meet.
    pub const TEN: Layout =
        Layout { node_words: 10, matrix: 3, offset: 4, down: 7, next: 8, textures: Some(2), corner_bits: 19 };

    /// Where a node keeps how far its models reach: its last word.
    pub fn radius(&self) -> u32 {
        self.node_words - 1
    }

    /// What a corner's coordinates count in.
    pub fn corner_unit(&self) -> f32 {
        (1u32 << self.corner_bits) as f32
    }

    /// The layout a board with these chip versions has (`scan::Versions`):
    /// `EIGHT` with `vf3a`'s chips, `TEN` with any newer, as `scud`'s all
    /// are. Which chip it really goes by is unconfirmed.
    pub fn of(versions: &crate::scan::Versions) -> Layout {
        let newer = versions.iter().zip(crate::scan::VERSIONS).any(|(v, old)| *v > old);
        if newer {
            Layout::TEN
        } else {
            Layout::EIGHT
        }
    }
}

/// How far from a node's origin its models reach, from the low half of
/// its last word: a number of 16 bits, six of signed exponent over ten
/// of mantissa. (1.05 times the furthest corner of the model, in most
/// nodes that link to one.)
pub fn radius(word: u32) -> f32 {
    let exponent = ((word as u16 as i16) >> 10) as i32;
    (1.0 + (word & 0x3ff) as f32 / 1024.0) * 2f32.powi(exponent)
}

/// A node that reaches less far than this is not drawn, nor what is
/// under it: `vf3a`'s stages have nodes of radius 1e-7 that would put a
/// second copy of a wall or the floor in the middle of the ring. (Any
/// number from 1e-10 to 1e-3 does; the least real radius seen is 0.1.
/// What the board goes by is a guess: how big the node looks, against
/// a table the view has, would fit.)
pub const RADIUS_OF_NOTHING: f32 = 1e-4;

/// A polygon: seven words, then four for each corner it does not share
/// with the polygon before it.
pub const POLYGON_WORDS: u32 = 7;
pub const CORNER_WORDS: u32 = 4;
/// In a polygon's word 0: it has four corners, not three; and the
/// corners of the polygon before it that it uses again, a bit each.
pub const POLYGON_FOUR: u32 = 0x40;
pub const POLYGON_SHARED: u32 = 0x0f;
/// In a polygon's word 1: it is its model's last.
pub const POLYGON_LAST: u32 = 0x04;

/// In a view: word 22 links to its table of matrices, 12 floats each.
pub const VIEW_MATRICES: u32 = 22;
pub const MATRIX_WORDS: u32 = 12;
/// The bits of a node's matrix word that are the number. How many there
/// are is unconfirmed.
pub const NODE_MATRIX_NUMBER: u32 = 0x0fff;
/// How far a walk goes before it gives up on data that is not a scene.
const MOST_RECORDS: u32 = 1 << 20;
const DEEPEST: u32 = 64;

/// The word at a link's address; 0 where nothing has been written.
pub fn word(d: &Device, addr: u32) -> u32 {
    let addr = addr & ADDRESS;
    let (memory, index) = if addr >= HIGH { (&d.memories[1], addr - HIGH) } else { (&d.memories[0], addr) };
    let at = index as usize * 4;
    memory.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A corner of a polygon. Each of its first three words is a coordinate
/// in its top 24 bits and a part of the corner's own normal in its low
/// byte (signed, 127 or so long; on polygons that do not ask for one,
/// `Polygon::smooth`, it is a filler). The fourth is its place in the
/// polygon's texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    /// Where it is, in `Layout::corner_unit`s: the words with their low
    /// bytes cleared.
    pub at: [i32; 3],
    pub normal: [i8; 3],
    pub texture: u32,
}

impl Corner {
    /// From its four words.
    pub fn of(words: [u32; 4]) -> Corner {
        let [x, y, z, texture] = words;
        Corner { at: [x, y, z].map(|w| (w & !0xff) as i32), normal: [x, y, z].map(|w| w as i8), texture }
    }
}

/// What the points of a polygon's texture are, which the polygon and
/// not the picture says (bits 7 to 9 of its word 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Points {
    /// 0: a see-through bit and five bits each of red, green and blue.
    Fives,
    /// 7 with a number in bits 0 to 2 of word 6 (1, wherever seen): four
    /// bits each of red, green, blue and how solid. And 7 with no
    /// number but `FOURS_SOLID`.
    Fours,
    /// 7 with nothing in bits 0 to 2: four bits each of red, green and
    /// blue, and the low four bits are not how solid. `harley`'s brick
    /// walls are such pictures with nothing at all in the low four bits
    /// (2,000 polygons of a frame of its ride), and were not drawn.
    Threes,
    /// 1 to 4: four bits of grey, from this bit of the point up: a point
    /// holds four such pictures. Code 3 is bits 8 to 11 (confirmed by a
    /// picture), code 1 probably bits 0 to 3; 2 and 4 are taken to
    /// follow.
    Grey(u32),
    /// 1 to 4 with a number from 1 to 4 in bits 0 to 2 of word 6: the
    /// same four bits of grey, from the first bit, and another of the
    /// point's four pictures, from the second, is how solid the point
    /// is. `daytona2`'s smoke is code 1 with 2 there: a cloud in bits 0
    /// to 3 and a soft round blob in bits 4 to 7. Its fire's glow is
    /// code 3 with 4, `lostwsga`'s shadows code 4 (nothing, so black)
    /// with 3, each with a blob where the number says.
    GreySolid(u32, u32),
    /// 5 and 6: eight bits of grey, from this bit of the point up: a
    /// point holds two such pictures (`harley`'s sheets, seen a byte
    /// at a time, are pictures in each). Code 5 is the low byte and 6
    /// the high: the other way round `harley`'s wheel and its traffic
    /// light are noise.
    Grey8(u32),
}

/// In a polygon's word 6: it has a texture. Bits 26 and 10, which go
/// together in `vf3a`, `scudj`, `fvipers2` and `lostwsga`. Every polygon
/// of `srally2` has bit 26, and the ones without bit 10 (769 in a frame
/// of its snow: the lamps, the black parts of the cars, their shadows)
/// have no place, no size and nothing in their corners' texture words:
/// taken as textured they were the colour of the one point at the first
/// sheet's corner, a grey from the stage's first picture. With bit 10
/// alone (32 polygons of `harley`, a place and a size and a colour all
/// but black) no texture is drawn either, as before: unknown.
pub const TEXTURED: u32 = 0x0400_0400;
/// In a polygon's word 6, bit 17: with points of four bits each
/// (code 7) and no number in bits 0 to 2, the low four bits are how
/// solid all the same. Only `srally2`'s car windows are such polygons
/// (models the game writes, word 6 `0x045B_87C0`): their picture is a
/// reflection of trees and sky with a made picture in its low four
/// bits, faint over the trees and stronger along the sky, and read so
/// they were as before. A guess that keeps them so: the bit is on
/// plenty of polygons it says nothing of this for (thousands of solid
/// ones of `scudj`'s course, plain see-through ones of `daytona2`),
/// and what it is for is unknown.
pub const FOURS_SOLID: u32 = 0x0002_0000;
/// What `Polygon::solid` gives for a polygon that is wholly solid.
pub const SOLID: u32 = 32;
/// What `Polygon::haze` gives for a polygon that takes all of its
/// view's haze.
pub const HAZE: u32 = 16;
/// The most a polygon shines (`Polygon::shine`).
pub const MOST_SHINE: u32 = 15;

/// The part of a sheet (`pci13::SHEETS`) a polygon is covered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    pub sheet: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    /// What a corner's texture word counts in: a point of the sheet
    /// is this many.
    pub unit: u32,
    pub points: Points,
    /// Every other repeat of it is turned round, across and down (bits
    /// 1 and 0 of word 2): the odd ones, counting from 0.
    pub mirror: [bool; 2],
    /// The see-through bit counts (it is set here and there in pictures
    /// whose polygons do not ask for it).
    pub cut_out: bool,
}

impl Texture {
    /// The texture moved on the sheets by `by` points, across and down
    /// (down through the second sheet after the first), as a node says
    /// (`texture_moved`); round to the start where it would go off.
    pub fn moved(mut self, by: [usize; 2]) -> Texture {
        let (width, height) = (crate::pci13::SHEET_WIDTH, crate::pci13::SHEET_HEIGHT);
        let down = (self.sheet * height + self.y + by[1]) % (crate::pci13::SHEETS * height);
        self.x = (self.x + by[0]) % width;
        (self.sheet, self.y) = (down / height, down % height);
        self
    }

    /// The smallest of its sizes: how many times halved. A picture
    /// comes with its sizes down to the one whose shorter side is 2.
    pub fn smallest(&self) -> u32 {
        (self.width.min(self.height).max(2).ilog2() - 1).min(crate::pci13::LEVELS as u32 - 1)
    }

    /// Which of its sizes to draw it with where one point of the
    /// picture is `span` points of its full size across: the size whose
    /// points are nearest a point of the picture. (The model's own
    /// rule: the board's is unknown.)
    pub fn level(&self, span: f32) -> u32 {
        if span > 1.0 {
            ((span.log2() + 0.5) as u32).min(self.smallest())
        } else {
            0
        }
    }
}

impl Corner {
    /// Where in its polygon's texture it is: across (the top 16 bits)
    /// and down, in the texture's `unit`s.
    pub fn texture_at(&self) -> [f32; 2] {
        [(self.texture >> 16) as f32, (self.texture & 0xffff) as f32]
    }

    /// Where it is, in the units matrices and offsets are in.
    pub fn place(&self, unit: f32) -> [f32; 3] {
        self.at.map(|v| v as f32 / unit)
    }
}

/// A polygon of a model: its seven words, and its corners in order
/// round its outline, the ones it shares with the polygon before it
/// among them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Polygon {
    pub header: [u32; 7],
    pub corners: Vec<Corner>,
}

impl Polygon {
    /// Its normal, from the top 24 bits of words 1 to 3: a unit long in
    /// the model ROM's models, two in those the games rewrite.
    pub fn normal(&self) -> [f32; 3] {
        [1, 2, 3].map(|k| ((self.header[k] as i32) >> 8) as f32 / 4_194_304.0)
    }

    /// Its texture, if it has one (bits 26 and 10 of word 6, both:
    /// `TEXTURED`). Its place is in units of 32 points: across in five
    /// bits of word 4 and a low bit in word 5, down in five bits of word
    /// 5, the sheet in bit 6 of word 4; its size in two fields of word 3.
    pub fn texture(&self) -> Option<Texture> {
        let [_, w1, w2, w3, w4, w5, w6] = self.header;
        let place = crate::pci13::PLACE;
        (w6 & TEXTURED == TEXTURED).then(|| Texture {
            sheet: (w4 >> 6 & 1) as usize,
            x: ((w4 & 0x1f) << 1 | w5 >> 7 & 1) as usize * place,
            y: (w5 & 0x1f) as usize * place,
            width: place << (w3 >> 3 & 7),
            height: place << (w3 & 7),
            unit: if w1 & 0x40 != 0 { 1 } else { 8 },
            points: match w6 >> 7 & 7 {
                7 if w6 & 7 != 0 || w6 & FOURS_SOLID != 0 => Points::Fours,
                7 => Points::Threes,
                code @ 1..=4 if (1..=4).contains(&(w6 & 7)) => Points::GreySolid(4 * (code - 1), 4 * ((w6 & 7) - 1)),
                code @ 1..=4 => Points::Grey(4 * (code - 1)),
                code @ 5..=6 => Points::Grey8(8 * (code - 5)),
                _ => Points::Fives,
            },
            mirror: [w2 & 2 != 0, w2 & 1 != 0],
            cut_out: w6 & 0x8000_0000 != 0,
        })
    }

    /// Whether it is drawn from behind as well: bit 4 of word 1. One
    /// without it whose normal is away from the eye is not drawn. By
    /// what the games' models have (docs/hw/model3.md, "Which side is
    /// drawn"): in `srally2` 3,655 polygons without the bit have a twin
    /// on the same corners with the opposite normal and 8 with it have,
    /// and its trees, drawn from both sides, have two trunks each;
    /// `scudj`'s sea, without it, covers the sky from below.
    pub fn both_sides(&self) -> bool {
        self.header[1] & 0x10 != 0
    }

    /// How solid it is, out of `SOLID`: bits 18 to 23 of word 6. A
    /// reading of the bits by what has less than 32 there (the black
    /// shapes under fighters and cars, the sea's surface, cars' glass,
    /// the copies of a leg that trail a kick in `vf3a`, each with less
    /// than the one before, and a white box with 0 that would otherwise
    /// be in every one of `scudj`'s views). How the board mixes such a
    /// polygon with what is behind it is unknown.
    pub fn solid(&self) -> u32 {
        (self.header[6] >> 18 & 63).min(SOLID)
    }

    /// How much it shines, out of `MOST_SHINE`: bits 26 to 29 of word 0.
    /// A reading of the bits by where they are (docs/hw/model3.md, "A
    /// shine"): nothing on nine polygons in ten, the most on `scudj`'s
    /// own car and on the bars and pipes of `srally2`'s, less on its
    /// wheels, next to nothing on a rally car's body, and
    /// nothing on `srally2`'s road, which has bit 31 alone. What bits
    /// 30 and 31 say, and what the board does with any of them, is
    /// unknown.
    pub fn shine(&self) -> u32 {
        self.header[0] >> 26 & MOST_SHINE
    }

    /// It is not drawn: bits 8 and 9 of word 0. Only the polygons of
    /// `srally2`'s dust that the game is not using have them (their
    /// corners are rubbish and their colour 0, and drawn they black out
    /// the sky); no polygon of six frames of three games has just one.
    pub fn hidden(&self) -> bool {
        self.header[0] & 0x300 == 0x300
    }

    /// Its corners have normals of their own (bit 3 of word 1).
    pub fn smooth(&self) -> bool {
        self.header[1] & 0x08 != 0
    }

    /// The light does not count on it: it shows its colour as it is.
    /// Bit 16 of word 6, by what has it: `srally2`'s sky, 64 flat
    /// panels each with its own normal, which the light would shade one
    /// by one; a third of `scudj`'s course, nearly all of it coloured
    /// `0xAAAAAA` where the rest is white; a quarter of a `vf3a` fight,
    /// with greys of its own (`0x7F7F7F`, `0x4C4C4C`, `0x262626`). And
    /// bit 5 of word 1, which those polygons of `scudj`'s have too and
    /// `srally2`'s dust has alone, with one made-up normal on every
    /// polygon.
    pub fn unlit(&self) -> bool {
        self.header[1] & 0x20 != 0 || self.header[6] & 0x1_0000 != 0
    }

    /// How much of what depth adds to its view's haze it takes, out of
    /// `HAZE`: bits 11 to 15 of word 6 (`Haze::taking`). By what has
    /// less than all of it in `srally2`, the one game seen to use the
    /// number with a haze that grows with depth: its skies (3 over the
    /// desert and the town at night, 11 over the mountain, whose sky
    /// has the far ranges painted on it, and over the snow), its cars'
    /// headlamps and their glow (3), and the whole of its courses (14);
    /// what the game makes itself, and every polygon of `harley`,
    /// `daytona2` and `scudj`, has 16. (docs/hw/model3.md, "A view's
    /// haze".)
    pub fn haze(&self) -> u32 {
        (self.header[6] >> 11 & 31).min(HAZE)
    }

    /// Its colour, red first: the top three bytes of word 4. The order
    /// is probable, not confirmed. With bit 1 of word 1 clear the bytes
    /// are no colour (`vf3a`'s Shun: `0x001001` on his face, `0x002001`
    /// on his hair; `daytona2`'s driver: `0x033032`; they read as two
    /// numbers of 12 bits, often one more and one less). With a texture
    /// white is given, the texture as it is; with none, black
    /// (`fvipers2`'s shadows, 641 flat pieces under two fighters, all
    /// `0x011010`, were white shapes). What the numbers pick is unknown,
    /// and the black is a guess that fits one game.
    ///
    /// With bits 27 to 30 of word 6 all set (`COLOUR_SIXTEENTHS`) the
    /// bytes count sixteenths: 16 is the whole of a part, more is held
    /// to the whole (docs/hw/model3.md, "A colour in sixteenths").
    pub fn colour(&self) -> [u8; 3] {
        if self.header[1] & 2 == 0 {
            return if self.texture().is_some() { [255; 3] } else { [0; 3] };
        }
        let bytes = [24, 16, 8].map(|shift| (self.header[4] >> shift) as u8);
        if self.header[6] & COLOUR_SIXTEENTHS == COLOUR_SIXTEENTHS {
            bytes.map(|b| (u32::from(b) * 16).min(255) as u8)
        } else {
            bytes
        }
    }
}

/// Word 6, bits 27 to 30: with all four set, a polygon's colour counts
/// sixteenths (`Polygon::colour`). *By the data:* in `dirtdvls`'s
/// race 7,432 polygons have them (word 6 `0x7F80_8460`, `0xFF80_8460`),
/// every one with no part of its colour over 16 (`0x101010` on 6,400 of
/// them, the course's textures), where the 4,706 with none of them run
/// up to 255; `eca` and `harley` the same (545 and 2 polygons, no part
/// over 21). Read as they were, the race was all but black. Nine of
/// `harley`'s with 2 there have colours up to 236 and are read as before.
/// What the bits say one by one is unknown.
pub const COLOUR_SIXTEENTHS: u32 = 0x7800_0000;

/// How many words a polygon with this word 0 takes.
pub fn polygon_words(word0: u32) -> u32 {
    let corners = if word0 & POLYGON_FOUR != 0 { 4 } else { 3 };
    POLYGON_WORDS + CORNER_WORDS * (corners - (word0 & POLYGON_SHARED).count_ones().min(corners))
}

/// Where models are: the memory the games write, and the model ROM.
#[derive(Clone, Copy)]
pub struct Models<'a> {
    pub written: &'a [u8],
    pub rom: Option<&'a [u32]>,
}

impl Models<'_> {
    /// The word at a model address; 0 where there is nothing.
    pub fn word(&self, addr: u32) -> u32 {
        let addr = addr & ADDRESS;
        let (from, first) = rom_from(self.rom);
        if addr >= from {
            return self.rom.and_then(|r| r.get((addr - first) as usize)).copied().unwrap_or(0);
        }
        let at = addr as usize * 4;
        self.written.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The corners of the model at `addr`, each once: those a polygon
    /// does not share with the one before it. Empty if the model has no
    /// last polygon to be found.
    pub fn corners(&self, addr: u32) -> Vec<[i32; 3]> {
        let Some((_, words)) = self.model(addr) else { return Vec::new() };
        let (mut corners, mut at) = (Vec::new(), addr & ADDRESS);
        let end = at + words;
        while at < end {
            let next = at + polygon_words(self.word(at));
            for corner in (at + POLYGON_WORDS..next).step_by(CORNER_WORDS as usize) {
                corners.push(Corner::of([0, 1, 2, 3].map(|k| self.word(corner + k))).at);
            }
            at = next;
        }
        corners
    }

    /// The polygons of the model at `addr`. A polygon's corners are those
    /// it shares with the one before it, in the order that one had them
    /// (bit `k` of `POLYGON_SHARED`: its corner `k`), then its own new
    /// ones as stored. Empty if the model has no last polygon to be found.
    pub fn polygons(&self, addr: u32) -> Vec<Polygon> {
        let Some((_, words)) = self.model(addr) else { return Vec::new() };
        let (mut polygons, mut at) = (Vec::<Polygon>::new(), addr & ADDRESS);
        let end = at + words;
        while at < end {
            let header = [0, 1, 2, 3, 4, 5, 6].map(|k| self.word(at + k));
            let next = at + polygon_words(header[0]);
            let before = polygons.last().map_or(&[][..], |p| &p.corners[..]);
            let shared = (0..4).filter(|k| header[0] & 1 << k != 0).filter_map(|k| before.get(k).copied());
            let mut corners: Vec<Corner> = shared.collect();
            for c in (at + POLYGON_WORDS..next).step_by(CORNER_WORDS as usize) {
                corners.push(Corner::of([0, 1, 2, 3].map(|k| self.word(c + k))));
            }
            polygons.push(Polygon { header, corners });
            at = next;
        }
        polygons
    }

    /// How many polygons the model at `addr` has and how many words it
    /// takes; None if no last polygon is found.
    pub fn model(&self, addr: u32) -> Option<(u32, u32)> {
        let start = addr & ADDRESS;
        // The words of the memory written; past them the words are 0 up
        // to the ROM's. A walk that cannot reach the ROM's goes over
        // nothing but 0s once it is past them, and no 0 is a last
        // polygon: none is found. (What a start-up test leaves in the
        // scene's memory leads to thousands of such "models".)
        let (written, from) = ((self.written.len() / 4) as u32, rom_from(self.rom).0);
        let none_past = start + MOST_RECORDS + POLYGON_WORDS + 3 * CORNER_WORDS < from;
        let in_memory = |at: u32| {
            let b = &self.written[at as usize * 4..at as usize * 4 + 8];
            [u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u32::from_le_bytes([b[4], b[5], b[6], b[7]])]
        };
        let (mut polygons, mut words) = (0, 0);
        while words < MOST_RECORDS {
            let at = start + words;
            let [first, second] = if at + 2 <= written && at + 2 <= from {
                in_memory(at)
            } else if at >= written && none_past {
                return None;
            } else {
                [self.word(at), self.word(at + 1)]
            };
            polygons += 1;
            words += polygon_words(first);
            if second & POLYGON_LAST != 0 {
                return Some((polygons, words));
            }
        }
        None
    }
}

/// What following the links from the first view reaches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub views: u32,
    /// Nodes met, counting one again each time another link leads to it.
    pub nodes: u32,
    pub lists: u32,
    /// The addresses of the models the nodes lead to.
    pub models: BTreeSet<u32>,
    /// The polygons of those models, and how many of the models have no
    /// last polygon to be found.
    pub polygons: u64,
    pub endless: u32,
    /// The walk gave up: too many records or too deep.
    pub gave_up: bool,
    /// How many of the models are in the memory the games write (`walk`
    /// counts them, knowing the model ROM).
    pub written: usize,
    /// Nodes met that move their textures (`texture_moved`).
    pub textures_moved: u32,
}

impl Summary {
    /// How many of the models are in the memory the games write.
    pub fn models_written(&self) -> usize {
        self.written
    }
}

/// Follow the links from the first view, and count the polygons of the
/// models they reach (`rom`: the model ROM's words, if the set has one).
pub fn walk(d: &Device, rom: Option<&[u32]>, layout: Layout) -> Summary {
    let mut s = each_model(d, layout, &mut |_, _, _| {});
    let models = Models { written: &d.memories[3], rom };
    s.written = s.models.range(..rom_from(rom).0).count();
    for &m in &s.models {
        match models.model(m) {
            Some((polygons, _)) => s.polygons += u64::from(polygons),
            None => s.endless += 1,
        }
    }
    s
}

/// Where a model is put: a point `p` of it goes to `r p + t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    pub r: [[f32; 3]; 3],
    pub t: [f32; 3],
    /// Where the textures of what it places are moved to on the sheets,
    /// in points, across and down (down through both sheets, the second
    /// under the first): `texture_moved`, from the nearest node above
    /// that says.
    pub textures: [usize; 2],
}

impl Placing {
    pub const NONE: Placing =
        Placing { r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3], textures: [0; 2] };

    pub fn offset(t: [f32; 3]) -> Placing {
        Placing { t, ..Placing::NONE }
    }

    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|i| self.r[i][0] * p[0] + self.r[i][1] * p[1] + self.r[i][2] * p[2] + self.t[i])
    }

    /// This placing of what `inner` has placed.
    pub fn of(&self, inner: &Placing) -> Placing {
        let column = |j: usize| [0, 1, 2].map(|i| (0..3).map(|k| self.r[i][k] * inner.r[k][j]).sum::<f32>());
        let (c0, c1, c2) = (column(0), column(1), column(2));
        Placing { r: [0, 1, 2].map(|i| [c0[i], c1[i], c2[i]]), t: self.apply(inner.t), textures: self.textures }
    }
}

/// Matrix `number` of the table at `table`: three floats of offset, then
/// the rotation's three rows. That reading, and the order nodes' matrices
/// combine in (`each_model`), make one figure of the parts of `vf3a`'s
/// fighters; neither is confirmed beyond that.
pub fn matrix(d: &Device, table: u32, number: u32) -> Placing {
    let f = |k: u32| f32::from_bits(word(d, (table & ADDRESS) + MATRIX_WORDS * number + k));
    Placing {
        t: [f(0), f(1), f(2)],
        r: [[f(3), f(4), f(5)], [f(6), f(7), f(8)], [f(9), f(10), f(11)]],
        textures: [0; 2],
    }
}

/// The eye's axes, from matrix 0 of a view's table, which no node
/// numbers: its rows are which way is ahead, right and down. In
/// `vf3a` and `scudj` it is (-z, x, -y) and in `srally2` (z, x, -y),
/// whose camera has what it looks at at +z. Given here as the placing
/// that turns what the nodes have placed to the axes `View::project`
/// takes (x right, y up, -z ahead); nothing where no matrix is written.
/// That the board goes by this matrix is a reading of those two cases.
pub fn eye(d: &Device, table: u32) -> Placing {
    let m = matrix(d, table, 0);
    if m.r == [[0.0; 3]; 3] {
        return Placing::NONE;
    }
    let back = |v: [f32; 3]| v.map(|x| -x);
    Placing { r: [m.r[1], back(m.r[2]), back(m.r[0])], t: [m.t[1], -m.t[2], -m.t[0]], textures: [0; 2] }
}

/// In a view: the words that say what it sees. Words 8 and 9 are half
/// the cotangent of half the angle it sees across and down, words 11 and
/// 10 where on its rectangle straight ahead is (as a share of its width
/// and height), word 20 the rectangle's size (in quarters of a point:
/// width less one in the low 12 bits, height from bit 16), word 26 its
/// corner (in sixteenths, 14 bits each, down from bit 16). Words 4 to 6
/// are the way to the light, as (ahead, right, down).
pub const VIEW_LIGHT: u32 = 4;
/// How strong a view's light is, a float, and how much light there is
/// all round, in bits 8 to 15 (docs/hw/model3.md, "How much light").
pub const VIEW_SUN: u32 = 7;
pub const VIEW_AMBIENT: u32 = 36;
pub const VIEW_ACROSS: u32 = 8;
pub const VIEW_DOWN: u32 = 9;
pub const VIEW_CENTRE_DOWN: u32 = 10;
pub const VIEW_CENTRE_ACROSS: u32 = 11;
pub const VIEW_SIZE: u32 = 20;
pub const VIEW_CORNER: u32 = 26;
/// A view's haze (docs/hw/model3.md, "A view's haze"): its colour in
/// the low three bytes of word 34, red first; in word 35, a float, how
/// much more of it there is for each unit of depth; and in word 37 how
/// much there is at no depth (its low half, signed, of 255) and the
/// most there can be (the byte above, of 255).
pub const VIEW_HAZE_COLOUR: u32 = 34;
pub const VIEW_HAZE_DEPTH: u32 = 35;
pub const VIEW_HAZE_SHARE: u32 = 37;
/// A view's backdrop: in the low byte of word 32, of 255, how much of
/// its haze's colour is where none of its polygons is (`View::backdrop`).
pub const VIEW_BACKDROP: u32 = 32;

/// A view's haze: a colour mixed into what the view draws, more of it
/// the further off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Haze {
    /// Red, green and blue, 0 to 255.
    pub colour: [f32; 3],
    /// The share of it at no depth (1 is all of it; it can be less
    /// than nothing, and then the haze starts some way off).
    pub from: f32,
    /// How much more for each unit of depth.
    pub by: f32,
    /// The most there can be, 0 to 1.
    pub most: f32,
}

impl Haze {
    /// The share of the colour over a point `depth` away, 0 to 1.
    pub fn share(&self, depth: f32) -> f32 {
        (self.from + self.by * depth).clamp(0.0, self.most.max(0.0))
    }

    /// Whether it is over nothing at any depth.
    pub fn none(&self) -> bool {
        self.most <= 0.0 || (self.from <= 0.0 && self.by <= 0.0)
    }

    /// The haze over a polygon that takes `share` (0 to 1) of what
    /// depth adds (`Polygon::haze`): what there is at no depth is as it
    /// was, and what is over that, at any depth, is `share` of what it
    /// was. A haze that starts some way off (`from` below nothing) has
    /// nothing at no depth, and is `share` of itself throughout.
    pub fn taking(&self, share: f32) -> Haze {
        let share = share.clamp(0.0, 1.0);
        let kept = self.from.clamp(0.0, self.most.max(0.0)) * (1.0 - share);
        Haze { from: self.from * share + kept, by: self.by * share, most: self.most * share + kept, ..*self }
    }

    /// Its numbers in a row: the colour, `from`, `by` and `most`.
    pub fn floats(&self) -> [f32; 6] {
        [self.colour[0], self.colour[1], self.colour[2], self.from, self.by, self.most]
    }
}
/// A node's first word, bit 4: its three words of offset count. In
/// `vf3a`, `scud` and `scudj` every node without the bit has zeros
/// there; `srally2` leaves the last offset it used in nodes without it
/// (its car's, which a matrix places). A node with the bit is placed
/// by its offset alone, whatever matrix its word numbers: `vf3a`'s
/// code that makes one (`0x0002_0668`, flags `0x16`) gives it the
/// number the next matrix will have and writes no matrix, so the number
/// is of whatever node comes after or of nothing (its desert's ground,
/// 28 such nodes, numbers a matrix the game never writes); and in
/// `srally2` such nodes keep a car's number.
pub const NODE_OFFSET: u32 = 0x10;

/// A node's first word, bit 3: its link down is to four links, not to
/// what the link's top bits say, which is what each of the four leads
/// to (a model or a node). `srally2`'s ground is all such nodes, with
/// the same model four times; `scudj` has one with a model and another
/// three times, `scud` one whose four are nodes. Taken to be the same
/// thing at four levels of detail, the first the nearest (unconfirmed:
/// what picks one, and the bit `0x0100_0000` on the last of the four
/// and on some of the first).
pub const NODE_FOUR_LEVELS: u32 = 0x08;

/// A node's word 2, in the later layout (`Layout::TEN`): with bit 15
/// set, the textures of everything under the node are moved on the
/// sheets (`texture_moved`): across by bits 7 to 12 and down by bits 0
/// to 4, in units of 32 points, and to the other sheet by bit 6.
/// *Confirmed (by the pictures of three games):* `spikeout`'s fighters'
/// models all have their textures in the first 512 by 256 points of the
/// second sheet, and each fighter's pictures are sent to a block of that
/// size of its own; the nodes over a fighter's parts have `0x8000`
/// (Spike, whose pictures are in the corner), `0x8008`, `0x8808` or
/// `0x9008`, and moved so every fighter wears his own clothes. `vs2`'s
/// flags in the crowd (`0x8820`) have the second team's flag 512 across
/// from the first's, and `srally2`'s strip over a car's windscreen
/// (`0xAE78`, from the first sheet's corner) is the CIBIE banner on the
/// second sheet. Bit 14 takes them to the other sheet too
/// (`NODE_OTHER_SHEET`). *Unconfirmed:* bit 5 (set in those two, and
/// taken for a move to the other sheet `vs2`'s flags were noise), bit 13
/// (set in `srally2`'s), and whether a move adds to one above it: the
/// model takes the nearest node's.
pub const NODE_MOVES_TEXTURES: u32 = 0x8000;

/// In a node's word 2 that moves its textures, the two bits that each
/// take them to the other sheet: 6 and 14. *Confirmed (by the pictures
/// of two games):* bit 6 by `srally2`'s banner (`0xAE78`) and
/// `daytona2`'s traffic cones (`0xAD7F`, 832 across from 1,280 on the
/// sheet, round to 64 on the other, orange and white; taken back to
/// their own sheet they were white and pink), bit 14 by `daytona2`'s
/// cars to choose from (`0xF800`, `0xF808`, `0xF810`): their models'
/// textures are on the second sheet at 512 to 1,024 across, where the
/// race's car has its colours, and the cars' colours are on the first
/// at 0 to 512, one car every 256 down. Moved 1,536 across and 0, 256
/// and 512 down on the second sheet the middle car wore the stripes,
/// the numbers and the noise at 320 across there; on the first it is
/// the race's car (red, `SCORPIO`, 41). `scudj`'s turning 911 under
/// `SELECT A CAR!!` (`0xE800`) is yellow and gold so, where it was
/// white, blue and pink. *Unconfirmed:* whether a word with both stays
/// on its sheet, as the model has it (none seen).
pub const NODE_OTHER_SHEET: [u32; 2] = [0x0040, 0x4000];

/// Where a node's word 2 (`NODE_MOVES_TEXTURES`) moves its textures to,
/// across and down, in points (down past the first sheet onto the
/// second, `NODE_OTHER_SHEET`); None for a word without the bit.
pub fn texture_moved(word: u32) -> Option<[usize; 2]> {
    let place = crate::pci13::PLACE;
    let other = NODE_OTHER_SHEET.iter().filter(|&&bit| word & bit != 0).count() % 2;
    let down = (word & 0x1f) as usize * place + other * crate::pci13::SHEET_HEIGHT;
    (word & NODE_MOVES_TEXTURES != 0).then(|| [(word >> 7 & 0x3f) as usize * place, down])
}

/// The most views `views` follows.
const MOST_VIEWS: usize = 4096;

/// What a view sees: the eye is where the placings put the origin,
/// looking along -z with y up and x to the right (the last unconfirmed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Its record's address.
    pub at: u32,
    /// Its rectangle on the screen, in points.
    pub x0: f32,
    pub y0: f32,
    pub width: f32,
    pub height: f32,
    pub across: f32,
    pub down: f32,
    pub centre: [f32; 2],
    /// The way to its light, in the eye's axes.
    pub light: [f32; 3],
    /// How much of its colour a polygon shows that the light misses, 0
    /// to 1: the second byte of word 36 (`VIEW_AMBIENT`).
    pub ambient: f32,
    /// How much more one shows that faces the light: word 7, a float.
    pub sun: f32,
    /// Which layer of the picture it is in, 0 to 7: bits 3 to 5 of
    /// word 0. What is in a view of a higher number is in front of what
    /// is in one of a lower, however far off (docs/hw/model3.md, "The
    /// views' layers").
    pub layer: u32,
    /// Its haze (`VIEW_HAZE_COLOUR`).
    pub haze: Haze,
    /// How much of its haze's colour, 0 to 1, is over what is behind the
    /// 3D picture in its rectangle, where none of its polygons is: the low
    /// byte of word 32 (`VIEW_BACKDROP`); none for a view that goes on
    /// with the one before it (`VIEW_GOES_ON`). *By the data and the pictures of three games*
    /// (docs/hw/model3.md, "A view's backdrop"): `oceanhun` under water
    /// has `0xFF` there in every view, with a haze that is whole some
    /// way off, and was black between the surface and the sea bed;
    /// over the sea it has a blue haze that adds nothing (word 35 and
    /// word 37's low half 0) and was black at the horizon. Unconfirmed.
    pub backdrop: f32,
}

impl View {
    pub fn read(d: &Device, at: u32) -> View {
        let f = |k: u32| f32::from_bits(word(d, at + k));
        let (size, corner) = (word(d, at + VIEW_SIZE), word(d, at + VIEW_CORNER));
        View {
            at,
            x0: (corner & 0x3fff) as f32 / 16.0,
            y0: (corner >> 16 & 0x3fff) as f32 / 16.0,
            width: ((size & 0xfff) + 1) as f32 / 4.0,
            height: (size >> 16 & 0xfff) as f32 / 4.0,
            across: f(VIEW_ACROSS),
            down: f(VIEW_DOWN),
            centre: [f(VIEW_CENTRE_ACROSS), f(VIEW_CENTRE_DOWN)],
            light: [f(VIEW_LIGHT + 1), -f(VIEW_LIGHT + 2), -f(VIEW_LIGHT)],
            ambient: (word(d, at + VIEW_AMBIENT) >> 8 & 255) as f32 / 255.0,
            sun: Some(f(VIEW_SUN)).filter(|sun| sun.is_finite()).unwrap_or(0.0),
            layer: word(d, at) >> 3 & 7,
            haze: {
                let (colour, share) = (word(d, at + VIEW_HAZE_COLOUR), word(d, at + VIEW_HAZE_SHARE));
                let by = f(VIEW_HAZE_DEPTH);
                Haze {
                    colour: [16, 8, 0].map(|shift| (colour >> shift & 255) as f32),
                    from: f32::from(share as u16 as i16) / 255.0,
                    by: if by.is_finite() { by } else { 0.0 },
                    most: (share >> 16 & 255) as f32 / 255.0,
                }
            },
            backdrop: match word(d, at) & VIEW_GOES_ON {
                0 => (word(d, at + VIEW_BACKDROP) & 255) as f32 / 255.0,
                _ => 0.0,
            },
        }
    }

    /// Whether its words give a picture: the games leave views whose
    /// angle is nothing, and their words are not numbers.
    pub fn sees(&self) -> bool {
        let numbers = [self.across, self.down, self.centre[0], self.centre[1]].iter().all(|f| f.is_finite());
        numbers && self.across > 0.0 && self.down > 0.0 && self.height > 0.0
    }

    /// The view in a picture `more` points wider on each side. One as
    /// wide as the screen goes on to the picture's new edges, and shows
    /// more at the same size; any other stays as it is, where it was
    /// beside the middle.
    pub fn widened(mut self, more: f32) -> View {
        if more > 0.0 && self.x0 < 1.0 && self.x0 + self.width > tiles::WIDTH as f32 - 1.0 {
            let width = self.width + 2.0 * more;
            self.centre[0] = (self.centre[0] * self.width + more) / width;
            self.across *= self.width / width;
            self.width = width;
        } else {
            self.x0 += more;
        }
        self
    }

    /// Where on the screen a placed point is: across, down, and one
    /// over how far ahead of the eye it is. None for a point not ahead.
    pub fn project(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        let ahead = -p[2];
        (ahead > 0.0).then(|| {
            let x = self.centre[0] + self.across * p[0] / ahead;
            let y = self.centre[1] - self.down * p[1] / ahead;
            [self.x0 + x * self.width, self.y0 + y * self.height, 1.0 / ahead]
        })
    }
}

/// The views, in the order their links give (`each_model`'s numbers).
pub fn views(d: &Device) -> Vec<View> {
    let (mut views, mut at) = (Vec::new(), HIGH);
    loop {
        views.push(View::read(d, at));
        let next = word(d, at + VIEW_NEXT);
        if next & LINK_NONE_OR_MODEL != 0 || next & ADDRESS == 0 || views.len() >= MOST_VIEWS {
            return views;
        }
        at = next & ADDRESS;
    }
}

/// A model a view shows, and where.
type Shown<'a> = &'a mut dyn FnMut(u32, u32, &Placing);

/// A model a view shows, as the walk reaches it ([`each_reached`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reached {
    /// The view's number, in the order their links give.
    pub view: u32,
    /// The address of the node whose link down led to the model (of the
    /// view's record where the view's own link did).
    pub node: u32,
    /// The model's address.
    pub model: u32,
    pub placing: Placing,
}

type ShownAt<'a> = &'a mut dyn FnMut(&Reached);

struct Walk<'a> {
    d: &'a Device,
    s: Summary,
    view: u32,
    matrices: u32,
    layout: Layout,
    shown: ShownAt<'a>,
}

/// Follow the links from the first view, calling `shown` with the view's
/// number, the model's address and its placing for every model a link
/// leads to (a model once for each way to it). The summary's polygons
/// are not counted.
pub fn each_model(d: &Device, layout: Layout, shown: Shown) -> Summary {
    each_reached(d, layout, &mut |r: &Reached| shown(r.view, r.model, &r.placing))
}

/// [`each_model`], with the node each model was reached from.
pub fn each_reached(d: &Device, layout: Layout, shown: ShownAt) -> Summary {
    let mut w = Walk { d, s: Summary::default(), view: 0, matrices: 0, layout, shown };
    let mut view = HIGH;
    loop {
        w.s.views += 1;
        w.matrices = word(d, view + VIEW_MATRICES);
        w.down(word(d, view + VIEW_NODE), 0, &eye(d, w.matrices), view);
        let next = word(d, view + VIEW_NEXT);
        if next & LINK_NONE_OR_MODEL != 0 || next & ADDRESS == 0 || w.s.views >= MOST_RECORDS || w.s.gave_up {
            return w.s;
        }
        view = next & ADDRESS;
        w.view += 1;
    }
}

impl Walk<'_> {
    /// A view's or a node's link down (`from`: the record's address).
    fn down(&mut self, link: u32, depth: u32, placing: &Placing, from: u32) {
        if depth > DEEPEST || self.s.nodes + self.s.lists > MOST_RECORDS {
            self.s.gave_up = true;
        } else if link & LINK_NOTHING == LINK_NOTHING {
        } else if link & LINK_LIST != 0 {
            self.s.lists += 1;
            for k in 0..MOST_RECORDS {
                let entry = word(self.d, (link & ADDRESS) + k);
                if entry & LINK_NONE_OR_MODEL == 0 {
                    self.nodes(entry, depth + 1, placing, false);
                }
                if entry & LINK_LAST != 0 || self.s.gave_up {
                    return;
                }
            }
            self.s.gave_up = true;
        } else if link & LINK_NONE_OR_MODEL != 0 {
            self.s.models.insert(link & ADDRESS);
            (self.shown)(&Reached { view: self.view, node: from, model: link & ADDRESS, placing: *placing });
        } else {
            self.nodes(link, depth, placing, true);
        }
    }

    /// A node and, if `beside`, the nodes beside it. A list's entry is
    /// one node: in `vf3a`, `scudj`, `srally2`, `vs2` and `vs215` no
    /// node a list names has a link on, and in `harley` some have one
    /// back to an earlier entry of the same list, whose own link down
    /// is that list (followed, the walk would never end).
    fn nodes(&mut self, mut link: u32, depth: u32, placing: &Placing, beside: bool) {
        while link & ADDRESS != 0 && !self.s.gave_up {
            self.s.nodes += 1;
            let node = link & ADDRESS;
            let mut here = *placing;
            let flags = word(self.d, node);
            if let Some(moved) = self.layout.textures.map(|at| word(self.d, node + at)).and_then(texture_moved) {
                here.textures = moved;
                self.s.textures_moved += 1;
            }
            let number = word(self.d, node + self.layout.matrix) & NODE_MATRIX_NUMBER;
            if flags & NODE_OFFSET == 0 {
                if number != 0 {
                    here = here.of(&matrix(self.d, self.matrices, number));
                }
            } else {
                let offset = [0, 1, 2].map(|k| word(self.d, node + self.layout.offset + k));
                if offset != [0; 3] {
                    here = here.of(&Placing::offset(offset.map(f32::from_bits)));
                }
            }
            if radius(word(self.d, node + self.layout.radius())) >= RADIUS_OF_NOTHING {
                let mut down = word(self.d, node + self.layout.down);
                if word(self.d, node) & NODE_FOUR_LEVELS != 0 && down & ADDRESS != 0 {
                    // The first of the four, as the kind the link says.
                    down = down & !ADDRESS | word(self.d, down) & ADDRESS;
                }
                self.down(down, depth + 1, &here, node);
            }
            link = word(self.d, node + self.layout.next);
            if link & LINK_NONE_OR_MODEL != 0 || !beside {
                return;
            }
        }
    }
}

/// A corner of a model as a view shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub view: u32,
    pub model: u32,
    pub at: [f32; 3],
}

/// Every corner of every model the views show, placed; at most `most`.
pub fn points(d: &Device, rom: Option<&[u32]>, layout: Layout, most: usize) -> Vec<Point> {
    let models = Models { written: &d.memories[3], rom };
    let mut points = Vec::new();
    each_model(d, layout, &mut |view, model, placing| {
        for c in models.corners(model) {
            if points.len() < most {
                points.push(Point { view, model, at: placing.apply(c.map(|v| v as f32 / layout.corner_unit())) });
            }
        }
    });
    points
}
