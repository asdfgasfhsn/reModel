# Model 2 tile layer (System 24 tilemap generator)

Research notes for drawing the 2D text/HUD/menu layer. Clean-room summary in
our own words; no source code was copied. Written 2026-11-05.

Confidence: **H** = confirmed by running games or a hardware write-up; **M** =
one credible source, consistent with others; **L** = single source or
inference. Facts marked *Unconfirmed* have not been seen in a game or a
manual. Check against what the game writes.

Provenance: this doc was first written from emulator source, before the
clean-room rule. Every fact below now cites a game, a test, a measurement or
CMD, or is marked *Unconfirmed* (with the code that depends on it, where there
is any), and unconfirmed facts nothing depends on were deleted.

| Tag | Source |
|---|---|
| GAME | Running the games: the checks at the end of this doc, `docs/games/*.md`, the colour survey (`make colour-survey`) |
| CMD | Charles MacDonald, "Sega System 24 hardware description" v0.3 (2003-03-27), `s24tech.txt` (via web.archive.org of cgfm2.emuviews.com). A 2013 revision exists on Sega Retro ("added ABSEL override mode, line scroll description") but the site blocks fetchers, so we have not read it. |

Chips: on System 24 the tilemap generator is the **315-5292** (CMD). The
mixer is the **315-5294** and the colour encoder the **315-5242** (CMD). The
315-5195 is a System 16/24 memory mapper, not a mixer. Model 2 reuses only the
tilemap generator. Its colour output goes through Model 2's own palette and
colour-translation logic. The Model 3 tile generator is a different, later
chip (4/8 bpp, different register layout), not a reference.

---

## 1. Character (pattern) RAM — i960 0x01080000–0x010FFFFF

| Fact | Value | Source / conf. |
|---|---|---|
| Size | 0x80000 bytes (512 KiB), fully populated on Model 2. System 24 has only 128 KiB. | CMD; GAME (topskatr boot text and logo render), **H** |
| Tile size | 8×8 pixels | CMD; GAME, **H** |
| Depth | 4 bpp, packed nibbles (no bitplanes) | CMD; GAME, **H** |
| Bytes per tile | 32 (4 bytes per row × 8 rows); rows top to bottom | CMD; GAME, **H** |
| Tile count | 0x80000 / 32 = **16384** (0x4000). Model 2 tile number mask is 0x3FFF. | CMD; GAME (tile numbers up to 0x3FFF used), **H** |
| Address of tile n | 0x01080000 + n·32 + row·4 | derived, **H** |

**Nibble order** (confirmed by topskatr's boot text and logo; consistent with
CMD's "8 nibbles per 4 bytes" wording for sprites). Each row is two 16-bit words. In each word the
**leftmost pixel is the most significant nibble**:

| row word | bits 15–12 | 11–8 | 7–4 | 3–0 |
|---|---|---|---|---|
| word 0 (byte offset +0) | px 0 | px 1 | px 2 | px 3 |
| word 1 (byte offset +2) | px 4 | px 5 | px 6 | px 7 |

The i960 is little-endian, so a 32-bit row read at the row address gives:
px0 = bits 15–12, px1 = 11–8, px2 = 7–4, px3 = 3–0, px4 = 31–28, px5 = 27–24,
px6 = 23–20, px7 = 19–16. In byte terms: byte +1 holds px0 (high nibble) and px1,
byte +0 holds px2 and px3, byte +3 holds px4 and px5, and byte +2 holds px6 and px7.
If text comes out as garbage, swapping the two words or the bytes is the first thing to try.

Pen 0 is transparent, except on the bottom layer (see §3) (CMD for System 24; *Unconfirmed* on Model 2, code depends on it: `crates/model2/src/video.rs`).

## 2. Tile ("name table") RAM — i960 0x01000000–0x0100FFFF

64 KiB of 16-bit words. Mirror at 0x01100000, **confirmed** for the whole 1 MB
(tile RAM, registers and character RAM at +0x80000) by `lastbrnx`: its gauge routine builds the
fill patterns of the life gauge by tile number `0x8080` and up, the map entry with its priority
bit, and writes them at `0x01080000 + (entry << 5)` = `0x01181000`; the map entries then draw
tile `0x80`. Only the low 20 address bits reach the RAM, so the 2 MB window repeats it (reModel
maps `0x01100000-0x011FFFFF` onto the lower megabyte; with separate RAM there the gauges drew
empty). Offsets below are **byte
offsets** from 0x01000000; a 16-bit word at byte offset 2k is word k.

### 2.1 Layout

| Byte offset | Contents | Source / conf. |
|---|---|---|
| 0x0000–0x1FFF | map 0: plane **A**, "scroll" map | CMD; GAME (Checks), **H** |
| 0x2000–0x3FFF | map 1: plane **A**, "window"/alternate map | CMD; GAME (Checks), **H** |
| 0x4000–0x5FFF | map 2: plane **B**, scroll map | CMD; GAME, **H** |
| 0x6000–0x7FFF | map 3: plane **B**, window/alternate map | CMD; GAME, **H** |
| 0x8000–0x8FFF | line-scroll tables, 0x400 bytes (512 words) per map n at 0x8000 + 0x400·n | CMD ("row/column scroll data"); GAME (line scroll, Checks) |
| 0xA000–0xA00F | scroll/control registers (§2.3). CMD says the first 16 words are used; the games use the first 8. | CMD; GAME, M |
| 0xC000–0xCBFF | plane A window mask (§2.4) | *Unconfirmed* (code depends on it: `video.rs`); CMD: "window control?" |
| 0xD000–0xDBFF | plane B window mask | *Unconfirmed* (code depends on it: `video.rs`) |
| rest | unused or unknown | CMD |

Each map is **64×64 tiles = 512×512 pixels**, row-major. Entry (col, row) is at
map_base + (row·64 + col)·2 (CMD; GAME, **H**). So there are 4 tilemaps arranged as
2 planes × 2 maps. Within a plane, the two maps are combined by the mask or by a
split; they never overlap, so each plane works as one 2D surface.

### 2.2 Entry format (16 bits)

| Bits | Meaning | Source / conf. |
|---|---|---|
| 13–0 | tile number (0–16383) | CMD; GAME (Checks: entry format), **H** |
| 14–7 | colour bank, 8 bits (256 banks × 16 colours) | CMD; GAME (Checks: entry format), **H** |
| 15 | priority: 1 = in front of 3D, 0 = behind (§3) | GAME (`topskatr.md`; HUD drawn in front of 3D); CMD: "unknown" |

**The fields overlap (bits 7–13).** The hardware does not have separate
fields. It simply uses bits 14–7 as the palette bank and bits 13–0 as the
pattern address. Pixel colour index = (entry bits 14–7) × 16 + pen, which is
the same as ((entry & 0x7F80) >> 3) | pen, a 12-bit index (0x000–0xFFF). As a
result, tile n is always drawn with palette bank (n >> 7) & 0x7F, plus 128 if
bit 14 is set. Games must place their character data so that each group of 128
consecutive tiles sits next to the palette bank it uses. On System 24 (mask 0xFFF,
CMD says bits 12–13 have no effect) bits 12–14 select the colour only. On Model 2,
only bit 14 is free.
An implementer just applies both formulas to the same word.

### 2.3 Scroll / control registers (byte offsets 0xA000+)

| Byte offset | Register |
|---|---|
| 0xA000 + 2n (n = 0..3) | **HSCROLL** of map n |
| 0xA008 + 2n (n = 0..3) | **VSCROLL** of map n |

HSCROLL bits: 0–8 = X scroll (0–511). Bit 9 = in split mode, which map is on the
left (see below). Bit 15 = use the line-scroll table instead of bits 0–8.

VSCROLL bits: 0–8 = Y scroll. **Bit 15 = map disabled** (not drawn;
*Unconfirmed*, code depends on it: `video.rs`). On map 0
and map 2 (the first map of each plane), **bits 14–13 = plane mode**, which
applies to the whole plane:

| mode | Behaviour |
|---|---|
| 0 | normal: the two maps of the plane are chosen per 8-pixel cell by the window mask (§2.4). Each map uses its own scroll registers. *Unconfirmed* (code depends on it: `video.rs`). |
| 1 | horizontal split (top/bottom). Both maps use the first map's H/V scroll. Split line = (−VSCROLL) & 0x1FF. Bit 9 of (−VSCROLL) set means the first map is on top. *Unconfirmed* (code depends on it: `video.rs`). |
| 2, 3 | vertical split (left/right) at x = HSCROLL & 0x1FF. HSCROLL bit 9 set means the first map is on the left. With line scroll on, each line's table entry gives both that line's scroll and its split point. Equivalently: map 0 and map 1 side by side as one 1024-pixel plane scrolled by the 10-bit value. **Confirmed** by schamp (see Checks below) |

**Scroll direction** (H confirmed by the schamp/topskatr line-scroll checks below; V direction and "H and V have opposite sign" *Unconfirmed*): for screen pixel (x, y), the map pixel is
mx = (x − HSCROLL) mod 512 and my = (y + VSCROLL) mod 512. H and V have
**opposite sign**. Both wrap at 512.

**Line scroll** (HSCROLL bit 15 set): word y of map n's table (at byte 0x8000 + 0x400·n + 2y) replaces
HSCROLL for screen line y. Its bits 0–8 are the X scroll. The table is indexed by
**screen** line (0–383), not map line. V scroll still applies normally (*Unconfirmed*;
CMD 2013 adds a "line scroll description" we could not read).

### 2.4 Window mask (plane A at 0xC000, plane B at 0xD000) [*Unconfirmed*, code depends on it: `video.rs`]

For each screen line y there are 4 words (8 bytes) at mask_base + 8y, covering
512 pixels. Word w covers screen x = 128w … 128w+127. Within a word, **bit 15 is the
leftmost 8-pixel cell** and bit 0 the rightmost. Bit = 0: the plane's first map
(0 or 2) shows in that cell. Bit = 1: the second map (1 or 3) shows. The mask is in
**screen** coordinates; it does not scroll. The used size is 384 lines × 8 bytes =
0xC00. The typical use is a fixed HUD map in the second map that does not scroll.
For a quick text viewer, it is reasonable to draw map 0 where the mask bit is 0 and
map 1 where it is 1.

### 2.5 Other registers

| i960 address | Name | Behaviour |
|---|---|---|
| 0x01040000 | H sync | 3D x offset = 84 + (signed 16-bit value). Confirmed by topskatr: it writes −84 and −2 and the 3D lands with xoff 0, yoff 128 (`geometrizer.md` §4.4, `docs/games/topskatr.md`). The tile layer is **not** moved (*Unconfirmed*). |
| 0x01060000 | V sync | 3D y offset = 130 + signed value; same evidence. |

All are also mirrored at +0x100000 (the 2 MB window repeats the 1 MB, §2).
Log what the games write here.

## 3. Layer order, mixing, transparency

The System 24 mixer (315-5294, mapped at 0x404000 on System 24) has per-layer
priority registers. Each is 3 bits; register 13 bit 0 blanks the screen (CMD).
**Model 2 has no mixer in its memory map**, and reModel uses a **fixed order**
(*Unconfirmed: to be re-derived (provenance review)*; code: `video.rs`). Game
evidence that would confirm it: a game that draws tiles of both priorities over
overlapping plane A and B content. From back to front:

1. Fill with palette entry 0.
2. Plane B (maps 3 and 2), drawn **opaque**: pen 0 shows bank·16 + 0. Every B tile
   is drawn in this pass, whatever its priority bit.
3. Plane A (maps 1 and 0), priority-0 tiles only, with pen 0 transparent.
4. **3D polygons** on top of the result.
5. All maps (B first, then A), **priority-1 tiles only**, with pen 0 transparent, on
   top of the 3D.

So bit 15 = 1 means "HUD in front of 3D" (confirmed in topskatr), and bit 15 = 0
means "background behind 3D". Within a pass, A is in front of B.

**Plane A (priority 0) against plane B (priority 1): a rule inferred from two
screens (vcop2, lastbrnx).** Where plane A has an opaque pixel with its priority bit
clear and plane B has a pixel with its bit set, reModel draws plane A's pixel, at A's
priority: it stays under the 3D layer, and B's pixel is not drawn at all. In other
words the two tile layers are stacked first (A above B, whatever the bits) and the
priority bit of the pixel that wins then decides against the 3D. Every other pairing
keeps the order above. The tile RAM facts below were seen by running the games in
reModel; what the real game shows comes from reports of its picture, as marked.

- vcop2's stage select (coin-start run, frames about 1310-1520): "SHOOT TO SELECT" is
  plane A (map 0, bit clear) and the grey city and arrows are plane B (map 2, bit
  set); the scroll and mask registers are zero, and no game write to an ABSEL
  register (0x01020000) has been seen in this scene (reModel does not model one). The
  real game shows the text whole in front of the city (the #46 report). No 3D is
  under those pixels, so only the A-over-B part shows.
- lastbrnx's character select (coin-start run, frames about 1270-1290): plane B
  (map 3, selected by the window mask) holds one tile, entry 0x80B6 (tile 0xB6, colour
  bank 1, bit set), repeated over a block of about 16,300 pixels at the lower left whose
  pens 4-8 are a green ramp; plane A (map 1 there) has the wallpaper and logo with
  the bit clear. The fighter model is in the 3D layer inside the block (the 3D layer
  alone has the head at the top left and the full-length fighter in the block). The
  project owner reports that the real game shows the fighter in front of the
  wallpaper and logo with no green (from the real game's picture, not seen by running
  it here). The first version of the rule (A over the 3D) hid the fighter; not drawing
  B shows him. The wallpaper around him is inferred. The block's purpose in the game
  is unknown.
- The two scenes share no flag: every palette word has bit 15 set in both (all 4096
  palette entries of lastbrnx, 4006 of vcop2), the banks differ (1 and 0x3B), vcop2's
  ramp is grey and lastbrnx's green. Only the priority bits are common, so no colour
  or colour-bank key was needed to separate them.
- In the sampled coin-start frames (every 10th frame of runs of about 6900 frames, 31
  games with ROMs here) the pairing appeared only in these two screens (vcop2: up to
  2,637 pixels a frame; lastbrnx: about 16,300 a frame, about 3,200 of them under the
  3D fighter), so those games' sampled pictures are unchanged.
- Unconfirmed: that A is above B for every priority pairing (only this one is
  seen); that a pixel where A is opaque and B's bit is set is always drawn at A's
  priority rather than depending on something else; that the arcade picture around
  the fighter is the wallpaper (the owner reports the fighter, not the rest).

Transparency: pen 0 of every tile is transparent, except in the bottom plane
(B), whose pen 0 is the backdrop (CMD for System 24; *Unconfirmed* on Model 2).

## 4. Palette and colour translation

### 4.1 Palette RAM — 0x01800000–0x01803FFF

0x4000 bytes = **8192 16-bit entries**.

| Entries | Bytes | Used by |
|---|---|---|
| 0x0000–0x0FFF | 0x01800000–0x01801FFF | **tiles**: index = bank·16 + pen (§2.2) |
| 0x1000–0x1FFF | 0x01802000–0x01803FFF | polygon base colours (polygon colour field + 0x1000; only 10 bits are used) |

Entry format on Model 2 is **xBGR555**: bits 4–0 R, 9–5 G, 14–10 B, bit 15
unused (confirmed: topskatr's tiles and the game-palette colour survey). This is
**not** the System 24 layout: System 24 puts each colour's LSB in bits 12–14 and
uses bit 15 as shade (CMD). On Model 2 the 5-bit values index the translation
table (§4.2) rather than driving a DAC directly.

### 4.2 Colour translation table — 0x01810000–0x0181BFFF

0xC000 bytes. There is one table per channel: **R at +0x0000, G at +0x4000, B at
+0x8000**, 0x4000 bytes each. Each channel table has 32 rows of 0x200 bytes (256
16-bit words), one row per 5-bit input level. The column is a brightness/"luma"
index, and the **low byte of the word** is the 8-bit output level.

- **Polygons** use column = luma 0–63. Luma comes from the per-texel lumaram
  lookup (2C: 0x11400000, byte-wide) scaled by the polygon's light level.
- **Tiles** use the fixed **column 0x40**, word 64, byte 0x80 within the row
  (confirmed by the srallyc sky check below and the colour survey).
  So tile output R = byte at 0x01810000 + R5·0x200 + 0x80. G uses base 0x01814000
  and B uses base 0x01818000.
- Tiles go through the translation table, but **not** through lumaram.
  Lumaram is used only by polygons.
- *Measured (game palette RAM; the reading is unconfirmed on hardware):* the column is a
  straight line from a floor in `vf2` and `fvipers` (63.4 at component 0, 68 at 1, 202 at 31),
  `doa` (63.6, to 255), `topskatr` (39.3) and `lastbrnx` (11.4); a curve in `srallyc` and
  `stcc`. Where it is a straight line from a floor, reModel's tiles don't read it (they use the
  palette's 5-bit values, so the 2D layers carry no floor, `model2.md` 6.1); where it is a curve
  (`srallyc`, `stcc`) tile colours go through it (`video::TileTable`), as the 3D layer's colours go
  through their rows. *Confirmed (by running it, 2026-12-14, issue #44):* in `srallyc`'s Forest stage the
  tile backdrop (5-bit 6, 11, 24) must come out as the column's 96, 133, 214 to continue the sky
  polygon ring's top (102, 133, 217); the palette's own values (49, 90, 198) left a dark arc. *Unconfirmed
  on hardware:* that the column is applied exactly so (no extra gamma is applied).

- *Applied (2026-12-14, `model2.md` 6.2):* on the original Model 2 board (`daytona`, `desert`, `vcop` and their
  variants), where the game builds its tables over a black pedestal and reModel lifts the whole frame by it, tile
  colours go through this column too (it carries the pedestal), so the lift makes them a straight ramp again instead
  of crushing every component under about 12 of 31 to 0 (`daytona`'s sky). Other boards' pedestal-like lines
  (`doa` and the rest) keep the palette's own values. *Unconfirmed:* the picture on hardware.
- *Measured (2026-12-14, `make colour-survey`, `model2.md` 6.2):* in 6 games the column is exactly the 3D tables' top
  column (63), in `daytona` and `desert` exactly their column 32; in `srallyc` within 3 levels of the top columns.
  The column is the colour of a polygon of that 5-bit colour at a fixed light.

If the game has not filled column 0x40 yet, fall back to pal5bit xBGR555.

## 5. Screen geometry

| Fact | Value | Source / conf. |
|---|---|---|
| Visible | **496 × 384** | SR (peripherals.md); GAME, **H** |
| Total | 57.524 Hz refresh (AC, **H**); 656 × 424 at a 16 MHz pixel clock *Unconfirmed* (code depends on it: `bus.rs`, `peripherals.md`) | AC |
| Tile plane | 512 × 512 per map. The screen shows a 496×384 window into it at (−HSCROLL, +VSCROLL), wrapping at 512. | GAME (Checks), **H** |
| Tile origin | Screen (0,0) = top-left of the visible area. The tile layer ignores the H/V sync registers (*Unconfirmed*). | GAME (attract text centred), M |
| 3D origin | Polygons are shifted by 84+H / 130+V (confirmed by topskatr, §2.5). The 2B manual gives 3D screen coordinates (8,90)–(504,474), Y up. | manual |

With zero scroll, tile column c and row r land at screen (8c, 8r). The visible area
shows 62 × 48 tiles; columns 62–63 and rows 48–63 are off-screen.

reModel's wide views (an enhancement) extend plane B past the frame's
sides, round the 512-pixel map, on rows where its map is scrolled and
3D is on screen; unscrolled rows and plane A stop at the frame. Games
that pan a backdrop on plane B (doa's skies) scroll it, while select
screens that lay out a page on it don't (docs/games/doa.md).

---

## Biggest uncertainties

1. Model 2 A/B/3D priority: there is no mixer, and the fixed order in §3 is
   *Unconfirmed: to be re-derived (provenance review)*. Bit 15 (front/behind 3D)
   is confirmed in topskatr.
2. Window mask and plane modes 0 and 1: unconfirmed; CMD's 2013 revision is
   unread.
3. The colour translation column 0x40 on hardware. Any colour error is cosmetic
   for reading game state.

---

## Checks against topskatr (empirical)

These come from rendering the game's own tile RAM (`make run SNAP=…`). They
outrank the sources above.

| Question | Result |
|---|---|
| Character format (8x8, 4bpp, leftmost pixel in each 16-bit half's top nibble, little-endian under i960 access) | **Confirmed**: boot text, logo and title render cleanly |
| Entry format, with tile and colour bank overlapping in bits 7-13 | **Confirmed**: logo and title colours are correct |
| Palette xBGR555, tiles use entries 0x000-0xFFF | **Confirmed** (plain xBGR555, no translation table) |
| Plane modes | The game uses mode 2 (left/right split) on plane A, with line scroll enabled on map 0 |
| Split mode: is the line-scroll entry also the X scroll? | **Yes**. In split mode the plane is one 1024-pixel-wide surface, map 0 then map 1, scrolled by the low 10 bits of the first map's value (line-scroll entry or HSCROLL): bits 0-8 are both maps' X scroll and the split point, bit 9 says which map is on the left. Confirmed from schamp's story captions ("REVENGE OF DR. ..."), a line longer than one map that scrolls 8 pixels a frame across both maps (the caption lines' entries run from 0x1FE0 down to 0x19F8); read as a split point only (our first reading, from topskatr), the split swept left over two still maps and cut letters out mid-word. topskatr's attract text ("INSERT COIN(S)", "CREDIT 0", lines 320-360, map 1 blank there) now scrolls out to the left and back in from the right every 200 frames, the second line a little behind the first. fvipers uses it for comb transitions (alternate lines scrolled +x and -x: the SEGA logo on plane B, the PLAYER SELECT header on plane A). topskatr's earlier "jumps sideways" probably came from looking at snapshots 20 frames apart. *Unconfirmed:* not compared with hardware footage. |
| Visible window | 496x384 starting at map (0,0) with zero scroll; attract text is centred |
