# Model 2 geometrizer and 3D rasteriser (2C-CRX, Top Skater)

Research notes for building (a) a display-list decoder/dumper and (b) a software
rasteriser. Everything here is a clean-room summary in our own words. Written 2026-11-05.

Confidence: **H** = confirmed by the game's own code or data (or by recognisable
output); **M** = one source that is consistent with the rest; **L** = inference or a
guess. *Unconfirmed* = not seen in a game or a manual; where reModel's code depends on
it, the code is named.

Provenance: this doc was first written from emulator source, before the clean-room
rule. Every fact now cites the topskatr evidence below, another game doc, or is marked
*Unconfirmed* (with the code that depends on it); facts nothing depended on were deleted.

| Tag | Source |
|---|---|
| TSG | **topskatr's own geometrizer program**: 4,096 TGPx4 words that the i960 uploads from program ROM 0x3FE40. Disassembled with `remodel copro-disasm` (see §1.4) |
| TSI | topskatr i960 code (`out/topskatr/program.lst`) |
| TR | Port-write trace of one gameplay frame, `out/topskatr/geo-4500.txt` (1,566 writes) |
| ROM | Our decode of the polygon ROM (.17/.21) and texture ROM (.27/.25) at addresses taken from TR |

There is no public copy of the Model 2B-CRX manual. The rasteriser side below is
therefore known from what the games send and from recognisable output, and the rest is
marked unconfirmed.

---

## 0. Architecture (read first)

```
i960 --geo ports--> buffer RAM display list --(list DMA, jumps)--> GEOMETRIZER (2nd MB86235,
      0x800000-                0x900000-0x91FFFF                    program uploaded by the i960)
      0x807FFF                                                                 | FO0: 24-bit floats + command words
                                                                               v
                                                  Z-sort/clip + rasteriser (fixed function) --> framebuffer --> mixer with tiles
```

- On 2B and 2C the geometrizer is a DSP that runs **code uploaded by the game** (topskatr's
  upload, below; the 2B games' SHARC programs, `model2b.md`). **H**
- **topskatr uploads its own geometrizer program** (TSI 0x47EC0-0x47F00). It sets bit 31 of
  0x00980008, writes 0x2000 dwords from ROM 0x3FE40 to 0x00804000, then clears bit 31. The
  result is a 4,096-word MB86235 program. It is not the copro program (that one comes from
  ROM 0x2262C), and it decodes cleanly with no invalid words. **H**
  - So 2C has a second TGPx4 after all.
  - Implementation consequence: reModel can run TSG on a second instance of our MB86235
    interpreter (LLE). Then only the fixed-function raster side (§4-§6) has to be written
    from what the games send.
- **On 2B** the geometrizer is an ADSP-21062 SHARC, also running a program the game uploads,
  fed the same lists through the same ports and frame protocol; its program emits this same
  rasteriser stream (§4.2), so everything from §4 on applies to 2B unchanged. Its external
  map and the comparison with a 2C program are in `model2b.md`, and what its program does
  (and reModel's native implementation of it) in `geometrizer-2b.md`. **H** (`overrevb`)
- topskatr uses a slightly different geometry program with a secondary transformation
  matrix; TSG shows what is different (§2.3, §3.2). **H**

---

## 1. How the i960 hands over a display list

### 1.1 Geo port registers (i960 addresses)

| Address | R/W | Meaning | Source / conf. |
|---|---|---|---|
| 0x00800000 + fn·0x10 (offsets < 0x1000) | W | **Command port.** A write with value bit 31 = 0 to an offset whose low nibble is 0 appends one word to the list: `(value & 0x000FFFFF) \| (fn << 23)`, where fn = (offset >> 4) & 0x3F. | TR (decodes cleanly), **H** |
| same, value bit 31 = 1 | W | Appends a **jump** word: `(value & 0x800FFFFF) \| (fn << 23)`. When the list DMA sees bit 31, it continues at buffer byte offset `word & 0x1FFFF`. | topskatr doesn't use it. **stcc does** (`0x80004000`: continue at `0x4000`), linking each frame's list from pieces; its geometrizer program has no jump handling either, so the DMA resolves them (**H**). Data words with bit 31 set are not jumps, and stcc's copro overwrites old jump words directly; reModel follows only words written through this port as jumps or fn 0 commands, keeps them through the i960's own writes to buffer RAM (fvipers patches placeholders into jumps that way, `model2b.md`) and drops them when the port appends over them or a copro stores there (how the hardware decides is unconfirmed). |
| offset bits 10-11 (0x400/0x800/0xC00) | W | **Eye mode** (centre select 1-3). reModel puts these bits into list-word bits 29-30 for every fn. | TSG passes word bits 28-30 straight to the raster command, so the same mapping is probable for every fn (§9); *Unconfirmed* for fn != 0x11 |
| 0x00801008 | W | **Write pointer**: buffer RAM byte offset (data & 0xFFFFF) where appends go. | TSI, **H** |
| 0x00802008 | R | Returns the current write pointer. | *Unconfirmed* |
| 0x00803008 | R/W | **Read pointer**: byte offset where the geometrizer starts the next frame. | TSI, **H** |
| 0x00804000-0x00807FFF | W | **Data append**: any offset appends the dword at the write pointer, then adds 4. topskatr uses `stq` (4 words to +0..+C), and these land in order. With 0x00980008 bit 31 set, the same port is the geometrizer program upload. | TR, **H** |
| 0x00980008 | W | Geometrizer control. Bit 31 0→1 starts an upload; 1→0 ends it ("boot geo"). | TSI, **H** |
| 0x0098000C | R/W | Video control. Write bit 0 = 30 Hz (geometrizer starts only on even frames). Read bit 2 = frame parity (toggles every frame in 60 Hz render mode). | TSI, M |
| 0x10000000 | R/W (16-bit) | Render mode. Bit 0 = test mode (host access to the framebuffer, no 3D), bit 2 = 60 Hz (else 30 Hz), bit 14 unknown. topskatr writes **0x4004**; one routine sets and clears bit 0. | TSI, M |
| 0x0181C000 | W (byte) | Master Z-clip. 0xFF = disabled. topskatr writes 0xFF. | TSI, M |
| 0x10A00000-0x10A0FFFF, 0x10C00000-0x10C0FFFF | R/W (8-bit) | RAMs **IC55** and **IC54**, 64 KB each, 4 bits wide (the memory test compares bits 0-3 only). Only the memory test of segawski, skisuprg and waverunr touches them, after setting render mode bit 0; their purpose is unknown. reModel maps them as plain RAM. | The games' memory-test tables, **H** for address and size; function unknown |

**Command word check (TSG, H):** for every command word, the geometrizer compares fn =
(word >> 23) & 0x1F with (word >> 8) & 0x1F and with word & 0x1F. If they differ, it
falls into an error loop that toggles its PDR output bits. That is why the game always
writes the value `fn | fn << 8` (for example `0x0B0B` to 0x008000B0). A decoder should
flag words that fail this check.

### 1.2 Frame protocol and double buffering (TSI + TR, H for the game's side)

- At init (TSI 0x47E60), the game fills all 32K words of buffer RAM with `0x07800F0F`, a
  valid END command. It uploads the geometrizer
  program, then (0x48110) writes END at buffer offsets 0x00000 and 0x10000.
- **Two lists**, at buffer byte offsets **0x00000** and **0x10000** (i960 0x00900000 and
  0x00910000), 64 KB each. Index `b` is kept at RAM 0x583180.
- Each frame (TSI 0x481B8):
  1. The game builds the list at `b << 16` and ends it with END (fn 0x0F).
  2. It writes the read pointer: `b << 16`, the list just finished. If flag 0x5CDDCC is set,
     it writes the other buffer instead (presumably to re-show the previous list).
  3. It busy-waits until bit 2 of 0x0098000C changes, i.e. a frame boundary.
  4. It flips `b` and writes `b << 16` to the write pointer.
- **When processing starts:** reModel runs the whole list at the start of vblank, from the
  read pointer, if 60 Hz mode is on or the frame number is even (*Unconfirmed*, code depends
  on it: `crates/model2/src/geo.rs`; consistent with the game's protocol). The rendered image appears
  when the screen is next updated, so 3D lags input by about one frame. In TSG, handlers
  poll flag input F0 and abort to the end-of-frame path when it is set. That looks like a
  hardware "frame time over" signal (L).
- **List DMA (L):** something in hardware walks buffer RAM from the read pointer, follows
  jump words (only those written through the command port, or patched
  there by the i960; stcc, fvipers, see the port table), and feeds the geometrizer's input FIFO. TSG only ever reads FI and has
  no jump handling, so jumps must be resolved before the FIFO. reModel stops after 0x8000
  commands or at the end of buffer RAM (*Unconfirmed*, code depends on it: `geo.rs`).

### 1.3 Buffer RAM

128 KB at i960 0x00900000-0x0091FFFF, mirrored through 0x0097FFFF (**H**, the games use it; in
`bus.rs`). The copro (1st TGPx4) also sees it at ext 0x400000 (see `mb86235.md` §3.3).

### 1.4 Getting the program and listing

`remodel copro-disasm FILE` disassembles any 32 KB image. **Caution:** it writes the
listing to `out/topskatr/copro.lst`, overwriting the copro listing. Extract bytes
0x3FE40-0x47E3F of the joined program ROM (low half from `.15`). The handler addresses
below refer to that listing.

---

## 2. Command set (the list as the geometrizer reads it)

Each command is one command word (fn in bits 23-27; bits 28-30 carry fn bit 5 and the eye
mode; bit 31 = jump), followed by operands. "TS" is the handler in topskatr's program.
"f" is an IEEE single.

| fn | Name | Operands after the command word | Output to rasteriser | TS | Notes |
|---|---|---|---|---|---|
| 0x00 | NOP | none | the command | 0x008 | **H** |
| 0x01 | Object data (standard format) | tpa, tha, oba, obc (4) | polygon stream (§4.2) | 0x00B | model format §3.1, **H** |
| 0x02 | Direct data | tpa, tha, then 6 f (P0, P1); then repeated: attr, luma, dist, 3 f [+3 f if quad]; ends with attr & 3 = 0 | raster cmd 1 + values >> 8 | 0x1A0 | **H** |
| 0x03 | Window data | 6 words: start, end, centre 0-3, each X in bits 27-16 and Y in bits 11-0 | repacks each as `0x00XXXYYY` | 0x1D4 | **H** (TR) |
| 0x04 | Texture/point RAM write | addr, count, count words | passed through | 0x1FD | **H** |
| 0x05 | Polygon RAM write | addr, count, count words | none | 0x206 | addr must be < 0x01000000 and count < 0x8000, else error; words go to geometrizer ext address `addr`. **H** |
| 0x06 | Texture (lighting) parameters | index, count, then count × (param, coef f) | none | 0x214 | param: bits 0-7 diffuse, 8-15 ambient, 16-23 specular scale, 24-31 specular control; coef = LOD distance coefficient. 32 entries. TS uses the index as is (TR always sends 0); the field meanings are *Unconfirmed* (`geometrizer-2c.md`). |
| 0x07 | Mode | 1 word | none | 0x22B | bit 0 = specular on; bit 1 = no normals stored (computed). topskatr: 3. **H** |
| 0x08 | Z-sort mode | 1 f | cmd + (f >> 8) | 0x233 | **H** (topskatr 8.0156) |
| 0x09 | Focal distance | 2 f (focus x, y) | none | 0x238 | **H** (topskatr 600/600, 250/250) |
| 0x0A | Light vector | 3 f | none | 0x23C | **H** |
| 0x0B | Matrix | 12 f: 3×3 rotation, then translation | none | 0x241 | **H** |
| 0x0C | Translation | 3 f | none | 0x250 | **H** |
| 0x0D | Data memory push | addr, count | count words from ext `addr`, raw | 0x255 | TS implements a raw copy. M |
| 0x0E | Test | 32 words (1 << i), nblocks, then nblocks × (addr, count, checksum) | none | 0x262 | FIFO test plus polygon-ROM checksums (sums of the even/odd 16-bit halves). **H** |
| 0x0F | End | none | END marker | 0x2CA | **H** |
| 0x10 | Dummy | 1 word (discarded) | none | 0x2B2 | **H** |
| 0x11 | **TS:** object data, skinned compact format | tpa, tha, oba, obc | polygon stream | 0x379 | the 10-word standard format does not fit it (§3.2). **H** |
| 0x14 | Log data write | addr, count, count words (4 bytes each) | cmd, addr, count·4, then one byte per word | 0x2B5 | **H** |
| 0x16 | LOD | 1 f | none | 0x2C7 | **H** (topskatr 65536.0) |
| 0x1A | **TS: invalid** | — | — | error | |
| 0x1B | **TS:** secondary matrix | 12 f: rotation to the matrix-1 slot, translation to the T1 slot | none | 0x480 | **H** |
| 0x1C | **TS:** copy matrix 0 to matrix 1 | none | none | 0x488 | **H** |
| 0x12, 0x13, 0x15, 0x17-0x19, 0x1D-0x1F | **TS: invalid** | — | — | error (0x2E9 → 0x377 hang) | |

Commands topskatr sends in TR: 0x16, 0x07, 0x08, 0x03, 0x09, 0x06, 0x0A, 0x0B, 0x1B, 0x11
(at offset 0x110, and at 0x510, i.e. eye 1), and 0x0F. In TSI it also writes fn 0x04, 0x05
and 0x14. A typical frame: LOD, mode, z-sort, window, focus, parameters, then per object a
matrix (0x0B, plus 0x1B for skinned parts) and object data (0x11), then END. **H**

### 2.1 Object-data operands
- **tpa**: texture point (UV list) address, in 16-bit units. Bit 23 set means texture
  point RAM (64K × u16, written by raster cmd 4), otherwise the texture ROM region (§5.1).
  It is sent to the rasteriser masked to 24 bits. **H**
- **tha**: texture header address, in the same space. **H**
- **oba**: model address in geometrizer ext space, in words. Addresses from 0x800000 up are
  the **polygon ROM** (word index = oba & 0xFFFFF for topskatr's 1M words). Lower addresses
  are polygon RAM written by fn 0x05. TS checks `oba & 0xFFFF8000`. **H**
- **obc**: polygon count. 0 means "until terminator". topskatr
  always sends 0. **H**

### 2.2 Matrix layout (TSG, H)
12 floats: m0-m8 are the rotation and m9-m11 the translation. A point transforms as
x' = x·m0 + y·m3 + z·m6 + m9, y' = x·m1 + y·m4 + z·m7 + m10, z' = x·m2 + y·m5 + z·m8 + m11.
In other words, m0-m2 is the image of the X axis, and so on. Normals use the rotation only.

### 2.3 Secondary matrix (TSG, H)
TSG keeps two rotation slots (PR offsets 0 and 9) and two translations (B-RAM 0x30 and
0x33). fn 0x0B writes slot 0, fn 0x1B writes slot 1, and fn 0x1C copies 0 to 1. In the
fn 0x11 path, **bit 0 of each vertex's X word** picks the slot: TSG computes `(x & 1) · 9`
and `(x & 1) · 3` as the slot offsets. Vertices with that bit set sit at limb joints
(object 0x80177B: the flagged vertices are the x ≈ 4.5 ring, the rest are at x ≈ 3.95).
This is two-bone skinning of the skater's body.

---

## 3. Polygon model format (polygons ROM, 32-bit LE words; `.17` = low half)

All coordinates and normals are **IEEE single floats** in model space (ROM, **H**).
A model is two start vertices followed by a chain of polygon records.

### 3.1 Standard format (fn 0x01) — **H** (the other games' ROM meshes decode with it)
```
P0 (x,y,z)  P1 (x,y,z)                       6 words: the first edge
repeat:  attr | normal (x,y,z) | Pa (x,y,z) | Pb (x,y,z)    10 words per polygon,
                                                             always (a triangle pads Pb)
until attr & 3 == 0, or obc polygons
```
With mode bit 1 set, the normal words are present but skipped, and the normal is computed
from the vertices (cross product, normalised).

### 3.2 topskatr compact format (fn 0x11) — ROM + TSG, **H**
```
P0 (3 words)  P1 (3 words)
repeat:  attr | Pa (3) [| Pb (3) if quad]    7 words per quad, 4 per triangle; no normal words
terminator: a word with low 2 bits = 0
```
Verified on three objects from TR (0x81BAA0, 0x846CCC sky dome of radius about 12,500,
0x802442 skater part): the meshes are coherent and terminate cleanly. Normals are always
computed (TSG uses FRSQ to normalise). Bit 0 of each X word is the matrix select (§2.3).
It is a mantissa LSB, so using the value unmasked costs only 1 ulp.

### 3.3 Attribute word (field use confirmed by TSG masks 3, 0x3FFFF, 0x7C0000, 27-bit shift)
| Bits | Meaning | conf. |
|---|---|---|
| 0-1 | 0 = end of model; 1 = quad; 2 = triangle; 3 = quad? | H |
| 2-7 | unused (always 0 in the ROM samples) | M |
| 8-9 | **Link type**: how the next polygon's "previous edge" is formed (§3.4). Type 0 polygons are never drawn (culled), so they only advance the strip. | H (recognisable textured output; `docs/games/topskatr.md`) |
| 10-11 | Z-sort key: 0 = previous polygon's z, 1 = min z, 2 = max z, 3 = error | *Unconfirmed* (code depends on it: `raster.rs`) |
| 12-16 | Texture header step, signed 5-bit: after this polygon, tha += step·4 (one header = 4 u16) | *Unconfirmed* |
| 17 | Double-sided (no backface cull) | *Unconfirmed* (code depends on it: `raster.rs`) |
| 0-17 | sent to the rasteriser as is (`& 0x3FFFF`) | H |
| 18-22 | Lighting parameter index (fn 0x06 entry) | H |
| 23-24 | A copy of the link bits 8-9: in topskatr's data, and in `doa`'s intact polygon pairs (the second pair: all but 10 of 153,126 words shaped like an attribute word; the first: all but about 3,000 of 121,000, words that only look like one). The 2B geometrizer program doesn't read them (it sends `attr & 0x3FFFF` and links on bits 8-9); reModel uses the copy to repair `doa`'s bad dump of `mpr-19324.19` (docs/games/doa.md) | L (observation) |
| 27-31 | Distance-coefficient index (fn 0x06 coef) | H |

### 3.4 Vertex linking (confirmed by recognisable textured output of the ROM meshes)
The rasteriser holds the previous edge (P0', P1'). Each polygon adds Pa, and Pb for a quad.
For a triangle, Pb := Pa. The polygon drawn is **[P1', P0', Pa, Pb]**, or [P1', P0', Pa] for
a triangle. The texture points (§5.2) are assigned in that order. Then the edge for the
next polygon is:

| link | new P0' | new P1' |
|---|---|---|
| 0 or 2 | Pa | Pb |
| 1 | P0' (kept) | Pa |
| 3 | Pb | P1' (kept) |

The tpa pointer advances by 2·nverts u16 after every polygon, drawn or not. A dumper should
print each record with its resolved 3-4 vertices.

---

## 4. Transform, lighting, projection, clipping, sort

### 4.1 Geometrizer per vertex and per polygon (the TS transform is in TSG)
1. v' = M·v (+T). **H**
2. Lighting uses the view-space normal n and the polygon's new vertex Pa:
   - dotl = n·L, dotp = n·Pa.
   - Front face if dotp ≥ 0, else back face (adds 0x100 to the luma).
   - Diffuse term: 0 if dotl·dotp < 0, else |dotl|.
   - luma = clamp(diffuse_term·diffuse + ambient [+ specular], 0, 255).
   - Specular: s = 2·dotl·n.z − L.z, clamped ≥ 0. It is squared 1-3 times depending on the
     control value (0 = off), then scaled by the specular scale.
   - *Unconfirmed* for the 2B-style path; the 2C programs' lighting, back-face test and
     distance, exactly, are in `geometrizer-2c.md` (from running TSG).
3. LOD distance = coef[attr >> 27] · |dotp| · lod. *Unconfirmed*
4. Focus: x ·= fx, y ·= fy (z unchanged), for every vertex. **H** (TSG: FMUL by A[0x33], A[0x34], and z by 1.0)
5. Output to the rasteriser as **24-bit floats: IEEE bits >> 8** (sign, 8-bit exponent,
   15-bit mantissa). TSG does an `LSR #8` before each FO0 write. **H**

### 4.2 Rasteriser input stream (TSG framing)
- **Command words:** TSG sends `0xFF000000 | (list word >> 23)`: bits 0-4 = fn, bit 5 =
  fn bit 5, bits 6-7 = eye. The raster
  reads cmd = bits 0-3, "reverse" = bit 4 (stored, unused), centre select = bits 6-7. Data
  words always have top byte 0. **H** (TSG's stream)
- **Polygon data** (cmd 1) buffer: [0] tpa, [1] tha, [2-4] P0', [5-7] P1', then per
  polygon: [8] attr, [9] luma word (luma 8 bits at 15-22, backface at bit 23), [10]
  distance, [11-13] Pa, [14-16] Pb (quads only). After each polygon, slots 2-7 are
  relinked and parsing continues at [8]. The 2B-style stream ends on attr & 3 == 0, but **TSG sends no
  terminator** (it returns to dispatch silently), so our rasteriser must also end on a
  command word (top byte 0xFF). **M** (inferred from TSG)
- **Window** (cmd 3): 6 words `0x00XXXYYY` with 12-bit signed fields: viewport start,
  viewport end, centres 0-3. Each window command **increments the window number**. **H** for the format.
  The window is kept from frame to frame: `vf2`'s player-select lists set none, and their
  objects draw in the window of the last frame that set one (`model2::geo::carry_window`
  puts it at the start of such a frame's stream). **M** (`vf2`: the fighter draws in its box; `docs/games/vf2.md`;
  how the hardware keeps it, registers or otherwise, is not known)
- cmd 4: addr, count, data. addr bit 23 → texture point RAM (u16[64K]), else log RAM
  (u8[32K]). cmd 8: z-adjust. cmd 0 / END: no-op / end of frame.

### 4.3 Culling and clipping (what `raster.rs` does)
A polygon is culled if its link type is 0, if it is not double-sided and has the
backface bit set (both confirmed by recognisable output, see the status section and
`docs/games/topskatr.md`), or if its max z is not above 0 (*Unconfirmed*). The master
Z-clip register is not used.

Survivors are clipped (reModel's own design) to the volume that projects inside a
guard band of 992 pixels round the screen (four side planes through the eye, derived
from the window and the selected centre), plus a near plane at z = 1e-6 that only
keeps 1/z finite. u and v are interpolated linearly in view space. Polygons are
clipped, not dropped, so geometry crossing in front of the camera keeps its visible
part.

### 4.4 Projection to screen (topskatr values from TSI)
- sx = xoff + c_x + x/z
- sy = (384 − c_y) + yoff − y/z

Here xoff = 84 + (int16)H_sync and yoff = 130 + (int16)V_sync. topskatr writes H = 0xFFAC
(−84) and V = 0xFFFE (−2) (TSI 0xA8F40), so **xoff = 0, yoff = 128** (**H** for the
values written, **M** for the formula). The window is (0,128)-(498,512), centre (248,320),
so screen centre = (248,192) and the viewport covers the whole 496×384 screen.
Window-space Y runs upward: sy = 512 − wy.

### 4.5 Z-sort, not a z-buffer (*Unconfirmed*, code depends on it: `raster.rs`)
- The polygon's z (per attr bits 10-11) has the z-adjust exponent subtracted, then converts
  to a **16-bit 4.12 pseudo-float** key:
  - exponent+1 in the top 4 bits and 12 mantissa bits, rounded;
  - denormals for small values; 0 if negative; 0xFFFF on overflow.
- Each key has a bucket. Each new polygon goes to the head of its bucket's list.
- **Order:** windows from last to first; within a window, keys from small (near) to large
  (far); within a bucket, newest first. reModel draws back to front (painter), with later
  windows always on top. *Unconfirmed: to be re-derived (provenance review)*; code:
  `raster.rs`. A game that overlaps windows or polygons of equal key would confirm it.
- Translucency is not blending (§5.4), so painter order is enough. The "previous z" start
  value is a large constant (*Unconfirmed: to be re-derived (provenance review)*; a
  list whose first polygon uses the "previous z" key would confirm it).

### 4.6 Equal and nearly equal sort keys: what the games show (2026-12-23)
Found with `remodel flicker-check` on the games, reModel's current rule being the
stream's 24-bit z, the later polygon on top of an equal key (still so on every board but 2A: §4.7). "Step" is one step of a
32-bit float; the stream's 24-bit float drops 8 bits, so its step is 256 of them.

- *Confirmed (by running it):* `srallyc`'s flickering windows (issue #56) are **two
  polygons of one model whose keys tie**, not a depth fight. Both sort by max z. The
  window comes before its wall in the list, and its key is nearer by about 0.0009 at 47.17,
  240 steps: less than one step of the stream. The car's idle movement makes them round to
  one value in 16 of 490 frames, and by the stream's keys the wall, later in the list, covers the window. Two of
  those frames follow each other, so it goes 15 times. The same frames and polygons on the
  software renderer, an NVIDIA and an Intel GPU, with the depth buffer on or off (the pair
  is one group, which keeps the sort's order). Before the stream's truncation the wall is
  farther in all 490 frames. Four more such decals, on another model there, tie in every frame
  looked at, so they never show. Reproduce: `make flicker-check GAME=srallyc SEQ_FROM=2850
  SEQ_FRAMES=490 FLICKER_OPTS='--rule f24-new'`.
- *Confirmed (by running them):* **a polygon with the "previous z" key is meant to show
  over the one before it.** Counted over coin-start runs, decals inside a larger opaque
  polygon of their model: 451 of 451 such pairs come after their surface in the list
  (28 on 2A, 24 on 2B, 399 on 2C; eight games), none before it. So of equal keys the later polygon shows, at least there.
- *Confirmed (by running it):* the earlier polygon on top of every equal key is wrong in
  `srallyc` too: it brings the windows back and loses the lettering of a trackside board.
- *Not evidence either way:* pairs with keys of their own that are equal at full precision
  split evenly (796 with the decal later, 709 earlier); most only share a far edge.
- *Confirmed (by running them):* **sorting on the full 32-bit z is worse.** Polygons that
  share their farthest corner differ by a step or so of rounding, which 24 bits hide:
  order flips under a moving camera went from 2,834 to 253,949 pixels in `dynamcop` and from
  4,328 to 15,463 in `motoraid` (200 frames each), both 2A like `srallyc`. None of the
  nine key widths tried from 10 to 23 bits suits all three.
- *Confirmed (by running them):* taking keys as equal when they are **less than 32 steps
  apart at full precision** (the later on top, otherwise the farther first) has no flips in
  `srallyc`'s 490 frames, shows the seven decals that tie there, and over 250 frames of each
  of 31 games removes `sgt24h`'s (39,897 to 0 pixels, moving), most of `waverunr`'s, `vcop2`'s
  and `indy500`'s, with the rest level or better (`vf2`, `von`, `rchase2` up by less than 1%).
  64 flips as little but ties two of the seven windows again. **Flips alone were not enough
  to judge it by:** it also hides the lettering of `srallyc`'s trackside boards, steadily, once
  they are nearer than about 16 units. §4.7 has the rule that came of that.
- *Unconfirmed:* what the boards do. On 2B and 2C the uploaded geometrizer program itself
  drops the 8 bits, so their rasteriser never sees them, and `sgt24h` (2B) may flicker on
  the cabinet or be sorted by a rule not known yet. The original Model 2's and 2A's
  geometrizer is fixed function, and what it passes on is not known.
- *Confirmed (by running it):* a second kind of flip is **not** about precision:
  `daytona`'s car shadow goes under the road for a frame when the road piece's farthest
  corner passes the shadow's (keys 3.30 to 2.45 against 2.64, frame 4170 with the gas held).
  Every rule tried draws it so. *Unconfirmed:* whether the cabinet does.
- *Confirmed (by running them):* **pop-in is the games' own.** In 400 frames of each of 31
  games no polygon with a new corner in the middle of the picture was in the stream and not
  drawn. In `srallyc`'s Desert (the scripted race of `docs/games/srallyc.md`) five models of
  the far hillside leave together at frame 3098 and return at 3117; the list the game wrote
  at frame 3100 does not name the one searched for. *Unconfirmed:* whether the cabinet leaves
  them out at the same place.

A 2A game's capture holds the bits the stream drops (`zlow.bin`). For the other boards'
counts above, a one-off build kept them (`emit` in `geo_native.rs` and `geo_native_2c.rs`);
without them `f32` and `gapN` equal `f24`.

### 4.7 The sort on Model 2A: a rule that fits, not the board's confirmed behaviour (2026-12-23)
On 2A, and only there, reModel sorts by the z its geometrizer had before the stream dropped
the low 8 bits. The rule (`raster::group_keys`), in each window:

1. Put the polygons in order of their full-precision key, far to near.
2. Cut that order into groups wherever a key is **both 32 steps or more and 0.0001 or more in
   depth** from the one before it.
3. Draw group after group. Inside a group the list decides: the later polygon on top.

- **It is always one consistent order.** "Closer than N is equal" by itself is not: a = b and
  b = c, yet a before c. Here every polygon is in exactly one group and the groups follow
  the keys.
- **A long chain of close keys is one group**, so its ends may be further apart than the
  limits and are still drawn in list order. Measured over 15 stretches of 324 to 490 frames
  of the seven 2A games and `manxttc`: 4,427 of
  201,590 groups of different keys (2.2%) are such chains, most in `vf2`; the longest runs over 3,469 steps
  at z 0.72, 0.03% of its depth. See them: `FLICKER_OPTS=--chains`.
- **So any polygon that passes can join two for a frame, and the farther of them then shows if it
  is later in the list**, the symptom of issue #56 again. *Confirmed (by running it)* to be rare: over
  the same 15 stretches a polygon covered one nearer than it by both limits in 23 frames of some 5,900, 145 pixels
  in all, 32 at most in a frame (`vf2` 19 frames, `vcop2` 2, `dynamcop` 2, the others none); in three more stretches (frames
  5000-5399 of `vf2`, `dynamcop`, `skytargt`) 15 frames, all `vf2`, 82 pixels. See them:
  `FLICKER_OPTS=--misdrawn`. Joining only polygons that overlap on the screen was tried: it left 1 pixel in all 18.
  Not adopted, as the effect is so small; it is what to do should a game show it.
- **Nearer than about z 4 the 0.0001 is coarser than a step of the stream's 24 bits**, so layers
  that the old sort told apart go by the list there. Compared with it (`--against f24-new`) over frames 3000-3399,
  4000-4399 and 5000-5399 of `vf2`, `dynamcop` and `skytargt`: nearer than 4, 51 pairs of polygons change, 665 pixels in all,
  none in `skytargt`, 58 pixels at most for a pair in a frame. Every one was looked at: they are where a character's own parts meet
  (elbow, neck, hair, fist), and none is plainly wrong. The two that show most: `vf2`'s neck covers the edge of the
  collar behind it in frame 4091 alone (26 and 13 pixels), and a pale sliver at an elbow of `dynamcop` is larger in 4286 (15).
  Which is the board's picture is *unconfirmed*. None of them is in the HUD.
- *Confirmed (by running it):* why the second limit. The red lettering of `srallyc`'s
  "SEGA SATURN" boards (`80fc38/80f062`, drawn from RAM) is 0.000034 to 0.000038 **behind** its
  board (`09ce76/09d806`) and comes later in the list, at any distance: 9 steps at 42 units,
  37 at 12, over 4,000 beside the car. So it can only be meant to show by its place in the
  list, and no number of steps fits. The windows of issue #56 are 0.0009 in front of their
  wall, the closest of the decals beside them 0.0007 on the grid, and come earlier.
  From 0.00005 to 0.0002 the pixels that change there and in `vcop2` differ by 49
  at most (of 17,000 in each, over all frames); at 0.0004 by some 1,500.
- *Confirmed (by running them), against the stream's 24 bits:* the windows show in all 490
  frames; the board's lettering no longer drops out (parts of it did, for single frames
  between 2856 and 2898 of the drive off the grid); a house keeps its corner (it went flat in 3 frames,
  2955-2963); `vcop2`'s scaffold railing keeps its bars (it alternated with slats, frames
  4084-4112). Elsewhere what changed is where limbs, track pieces or a shore
  meet, at most 135 pixels a frame. Every pair of polygons that changed 10 pixels or more in a frame
  was looked at, before and after: none looked wrong. Order flips with the camera moving:
  `vcop2` 3,148 to 502 pixels, `srallyc` 16,368 to 712, `dynamcop` 10,644 to 8,114, the others level
  or a little better, but for one stretch of `vf2` (3,624 to 3,686; the other 12,039 to 11,754).
- *Confirmed (by running it):* the decals beside those of issue #56 that never showed are
  windows, and sort in front of their walls now. `0a9a50/0aa110` +108 is a window of the timbered house, now
  partly in view; +180 and +234 are two rows of four windows, +306 and +324 a pair of
  yellow ones on one wall, of which only +306 used to be drawn. Those stay behind nearer
  buildings from the grid; drawn without what hides them, all sit on their walls as windows should.
- The same on the GPU at 1080p 16:9, plain, 4x MSAA, temporal anti-aliasing at 100% and 67%, the
  depth buffer on, per-pixel shading, and smooth motion's in-betweens (alone, and with temporal
  anti-aliasing, MSAA and the depth buffer): in 26 frames of the grid, the pixels round the window that went away and came back
  fell from 770 to 9 without temporal, and from 102-192 to 13-47 with it. What is left is in the same
  frames before and after; it was not traced.
- **Cost:** `skytargt` (2,355 polygons a frame, the most of the stretches): about 0.08 ms more
  CPU time per draw (1.28 to 1.36 ms), none on the GPU.

**Where the bits go.** Beside the stream, never in it: `Engine::z_low`, one byte per stream
word. The stream, the state hashes and save states are the same as without (streams compared word
for word over those stretches). A loaded state has none until its next frame, which until then is
sorted by the stream's z. So is a scene saved before this. The web player's geometry worker sends
the bits with each stream (docs/web.md).

**No 2A frame goes without.** 2A's geometrizer is a fixed function with no program to run, so its
frames always go through the native one, which keeps the bits: the chip paths (`Engine::process`,
`process_check_tgp`), which don't, are never used for it (`Engine::set_mode` does nothing there).

**Which boards.** Only 2A. The original Model 2 has a fixed-function geometrizer as well, and
could; 2B's and 2C's program drops the bits itself, so there the chip and
the native geometrizer both keep the order by the stream's 24 bits.

- *Unconfirmed:* all of it, as to the board. What 2A's geometrizer hands its rasteriser and how
  that orders close polygons is not known. The constants were chosen on `srallyc` and checked on the other
  games. A film of a real cabinet's grid and of those boards would test it.

### 4.8 Open questions left by the flicker hunt
Not fixed, each with a way to see it:

- **A shadow under the road** (*Unconfirmed:* the cabinet's behaviour). `daytona`'s car shadow
  `168a56/1099c8+45` goes under road piece `05335a/001328+2316` for frame 4170: their keys
  cross, 3.30 to 2.45 against 2.64, far more than rounding. See it:
  `make flicker-check GAME=daytona INPUT='coin-start,gas=0xff@2300-9000' SEQ_FROM=4000 SEQ_FRAMES=250 FLICKER_OPTS=--moving`.
- **Scenery that pops in** (*Unconfirmed:* whether the cabinet drops it at the same place). The game
  itself leaves the models out: `srallyc`'s `0adcc4`, `0ae152`, `0ae81c`, `0aeba0` and `0af0ba` are gone in
  frames 3098-3116. See it: the same command with `GAME=srallyc SEQ_FROM=3050 SEQ_FRAMES=100
  FLICKER_OPTS=--pops` and the input
  `coin-start,gas=0xff@2300-9000,wheel=0xa0@3085-3165,wheel=0x70@3360-3420,wheel=0xb0@3590-3640`.
- **Black dashes in the sky**, a separate fault, in **the software renderer only**: gaps between
  neighbouring polygons of `srallyc`'s sky, in the same run at frames 3097 and 3116, where the GPU's
  picture is whole (those two frames compared). See it: add `--shots 3097,3116` to those options, then
  `--gpu` too.

---

## 5. Texturing and colour

### 5.1 Where things live on 2C
| Data | Location | Source / conf. |
|---|---|---|
| **Texel sheets** | Texture RAM bank 0 at i960 0x11000000 and bank 1 at 0x11200000 (the texel addressing uses 1 MB each). **The i960 copies them from the main data ROM** (0x02000000+, chips .11/.12/.9/.10; TSI 0x3F9E0 sets the source to 0x2000000 + n·1 MB and the destinations, then copies incrementally across frames). | TSI, **M** |
| Texture **point lists (UVs) and headers** | The "textures" ROM region = **.27/.25** (`.27` = low half, 8 MB, read as u16), or texture point RAM (tpa/tha bit 23). | ROM, **M** (headers and UVs decode sensibly, checks below) |
| Luma tables | 32 KB (256 × 128 bytes) at 0x11400000; byte data on the low half of 16-bit words. topskatr writes linear ramps 0..64 into tables 0-1 and copies 0x2080 bytes from ROM 0xB7D84 to table 32 onward (TSI 0x47F38). | TSI, **M** |
| Colour translation | 0x01810000-0x0181BFFF: three 16 KB tables (R at +0, G at +0x4000, B at +0x8000). Each is 32 rows (5-bit colour component) × 256 u16, low byte used. Column 0x40 = tile layer, columns 0-63 = 3D luma. | colour survey (`model2.md` 6.2), **H** |
| Polygon colours | Palette RAM entries **0x1000-0x13FF** (xBGR555), at i960 0x01802000+ | game palette RAM (colour survey), **H** |

**Sheet addressing.** Logically 2048×1024 texels, 4 bpp. Each u16 holds a 2×2 block:
| Bits | Texel |
|---|---|
| 15-12 | (x even, y even) |
| 11-8 | (x odd, y even) |
| 7-4 | (x even, y odd) |
| 3-0 | (x odd, y odd) |

The word index is (y/2)·512 + x/2. For x ≥ 1024, use x − 1024 and y ^ 1024 (the RAM is
1024 wide × 2048 tall). Within a 32-bit RAM word, even word indices are the low half.

### 5.2 Texture points
4 or 3 pairs per polygon, as u16 **13.3 fixed point**, stored **V first, then U**, for
vertices [P1', P0', Pa, Pb] in that order. **H** (recognisable textured output)

### 5.3 Texture header (4 × u16 at tha)
| Word | Bits | Meaning | conf. |
|---|---|---|---|
| h0 | 0-2 / 3-5 | width = 32 << n, height = 32 << n | M |
| h0 | 6 / 7 | smooth wrap X / Y (only affects filtering at the seam; coordinates always repeat because sizes are powers of two) | M |
| h0 | 8 / 9 | mirror X / Y (mirrored repeat) | M |
| h0 | 10-11 / 12 | microtexture min-LOD (L; values 0-2 with bit 12, and 1 on plain polygons of three games: meaning unconfirmed) / microtexture enable (**H** as a flag naming a second texture: `hotd`, `segawski`, `topskatr`, `waverunr`; see `texture-lod.md`) | L / H |
| h0 | 13 | translucent (texel 15 = transparent) | M |
| h0 | 14 | textured (else flat) | M |
| h0 | 15 | checker: draw every other pixel (x ^ y parity), used as a screen-door translucency. Applies to flat polygons too: waverunr's arch shadow is a flat checker polygon over the water (**H**, from the stream; drawn solid it hides the water); sgt24h's car shadow is flat checker polygons too (**H**, from the stream) | M |
| h1 | 0-7 | luma table number (× 128 bytes) | M |
| h2 | 0-5 / 6-10 | X / 32, Y / 32 position in the sheet | M |
| h2 | 12 | swap banks (level 0 from bank 1) | M |
| h2 | 11 | set on every textured polygon of all 18 games; purpose unknown | — |
| h2 | 13 / 14-15 | microtexture X (×128) / Y (×128), 128×128 in the other bank | **H** (by content, `texture-lod.md`) |
| h3 | 6-15 | colour: palette entry 0x1000 + n | M |
| h1 8-15, h3 0-5 | | unknown | — |

**Mipmaps.** Level k sits at ((x − 2048) >> k) & 2047, ((y − 1024) >> k) & 1023, in bank
(k & 1) (bank-swapped if h2 bit 12). Level 1 is therefore at (1024 + x/2, 512 + y/2) in
the other bank, and so on down to 2×2. **H** for levels 1 and 2: 16 of the 18 games' texture
RAM holds them there (`texture-lod.md`).

**LOD per pixel.** The polygon's lod = 128·(exponent of distance − 127) + logram[the 15
mantissa bits]. The log table is uploaded by fn 0x14. The pixel's mip value is
2·log2(z)·128 − lod; the level is that >> 7, with fractional blending between levels.
Negative values blend in the microtexture. *Unconfirmed*

Since checked against the games (`texture-lod.md`): the log table is `128·log2(1 + i/32768)`
(exactly, in three games; a straight-line stand-in in most), and the games author the
distance word as the per-polygon half of `2·log2(z) − log2(distance)` (**H**). The constant
in the level, the filtering between levels and the microtexture's blend stay unconfirmed.

### 5.4 Pixel colour
- **Textured:**
  1. Fetch the texel bilinearly (*Unconfirmed: to be re-derived (provenance review)*; the
     hardware filter is not known; code: `raster.rs`): t = 8-bit filtered value.
  2. If translucent: texel 15 is transparent (*Unconfirmed*; code: `raster.rs`). reModel
     lets transparent texels borrow a neighbour's value and discards a pixel with less than
     50 % coverage (*Unconfirmed: to be re-derived (provenance review)*; a textured
     translucent polygon on a hardware photo would confirm it). No alpha blending.
  3. lum = lumaram[table·128 + t/2] · polygon_luma / 256, capped at 63.
  4. RGB = (xlatR[c.r][lum], xlatG[c.g][lum], xlatB[c.b][lum]), where c = the 5-bit
     components of the palette colour.
- **Flat:** lum = polygon_luma >> 2; same lookup.
- **Shadows** (from the raster streams, **H** for what is sent): no separate shadow mode
  shows in the data. Games send shadows as ordinary polygons in a dark palette colour,
  drawn after the floor. A see-through shadow sets the checker bit (h0 bit 15:
  waverunr, sgt24h), and the renderers honour it. Sega's indy500, fvipers and schamp, and
  Tecmo's doa, leave it clear, and their shadows carry nothing that other polygons don't:
  - indy500: a translucent texture, silhouette texel 0, luma table 100, grey;
  - fvipers: translucent textures of texels 14 and 15, palette black;
  - schamp: the characters' own texture header, palette black;
  - doa: flat, palette entry 0.

  The attribute word, luma word, window and command words show nothing either. So these
  shadows draw solid, as sent. Whether the hardware darkens them some other way (a register
  outside the stream, for example) is **unconfirmed**. fvipers and schamp write a 128-entry
  luma-table-shaped map at `0x12800000` that a test menu calls "TRANS MAP", but leave it
  at its boot ramp in play (`model2b.md`).
- **Fog, depth cue:** none is known. Nothing in what the games send carries
  a fog colour, density or distance table: the command set (§2) has no fn
  for it, a polygon's record is its attribute word, luma word, distance
  word (the texture LOD, §5.3) and vertices, and the texture header's
  unidentified bits (h1 8-15, h2 11, h3 0-5) are fixed per texture, not
  per distance. Distant haze in the games is made of the polygons
  themselves (sky and far scenery in pale colours, `srallyc`'s fade in and
  out of white through its colour tables). reModel's two renderers apply
  no fog, and a game's colour for one isn't read anywhere. **M**: a
  register outside the stream, or an unidentified header bit, could still
  carry one; none is among the registers and fields documented here (found
  by reading these tables and reModel's renderers, not by a hunt through
  each game's code).
  Re-checked 2026-12-14 (colour-path audit, `model2.md` 6.2): reModel has no fog code; the 12 outdoor games' pictures (`daytona`,
  `sgt24h`, `indy500`, `manxtt`, `srallyc` first stage, `stcc`, `topskatr`, `motoraid`, `waverunr`, `skisuprg`, `desert`, `von`) show no
  seam between distant scenery and a mismatched haze. One frame each; the other `srallyc` stages were not looked at.
- **Gamma:** none is applied. The games' tables carry their own calibration: on the original
  Model 2 they are built over a black pedestal (`daytona` 100.5 or 69.5 by cabinet, `vcop`
  69.5, `desert` 115.5), which reModel shows as black there (`model2.md` §6). `vf2` and
  `fvipers` build their polygon tables over a floor of about 64 (a straight ramp to 255),
  which reModel takes off the 3D layer by default where the tables are such a ramp
  (`model2.md` §6.1, *unconfirmed on hardware*); other boards' tables are drawn as they are.

---

## 6. Final output and mixing

- **Framebuffer:** two banks at 0x11600000 / 0x11680000, 16-bit, 512 wide. The host only
  uses them in test mode. Not modelled; unconfirmed.
- **Mixing order, back to front** (see `tilemap.md` §3, *Unconfirmed: to be re-derived
  (provenance review)*):
  1. palette pen 0;
  2. tile layers B (opaque) then A, **low-priority** half;
  3. the 3D image;
  4. all tile layers, **high-priority** half (see `tilemap.md` for the priority bit).

  3D coverage is a mask, not a colour key.
- **Coordinates:** 3D covers the 496×384 visible area. Tiles ignore the sync registers;
  only 3D is offset (§4.4). If no new frame came from the geometrizer, the previous 3D
  image is shown again.

---

## 7. Implementation notes

**(a) Display-list decoder/dumper**
1. Model the geo ports: write pointer, read pointer, appends, and the `fn | fn << 8` check.
   Optionally keep the eye bits for any fn (§8).
2. At each frame boundary, walk buffer RAM from the read pointer: follow bit-31 jumps, stop
   at END, and cap at 0x8000 commands.
3. Decode operands per the §2 table. For 0x01/0x11, resolve the model (§3.1 or §3.2),
   printing linked vertices, attr fields, texture header and UV pairs (§5).
4. Validate against TSG. Run the uploaded program on a second MB86235 interpreter, feed it
   the list words as FI, and diff its FO0 stream against the HLE output. TR plus
   `make run --geo-trace` give test vectors.

**(b) Software rasteriser**

Take the FO0 stream (from TSG or an HLE) through §4.2 → §4.3 cull/clip → §4.5 buckets →
§4.4 project → scan-convert with perspective-correct u/z, v/z, 1/z → §5.4 shade → coverage
mask → mix (§6).

- Start with point-sampled level-0 textures and no mipmaps. That is enough to see the game.
- Buffer RAM writes from the geo ports must actually land in RAM. Currently `bus.rs` only
  counts them, and `buffer-4500.bin` is still all `0x07800F0F`.

---

## 8. Eye mode for other functions

topskatr sends object data as fn 0x11 at port offset 0x510 (eye 1), right after a window
whose centre 1 differs: (48,167) vs (248,320). TSG passes word bits 28-30 straight to the
raster command, so the interface probably maps address bits 4-11 to word bits 23-30 for
every fn (*Unconfirmed* for fn != 0x11).

(The earlier §8 and §9, notes on another emulator's TODO markers and candidate defects,
were removed in the provenance review; the confirmed topskatr facts in them are in §2,
§2.3 and §3.2.)

---

## Checks against topskatr (empirical)

| Question | Result |
|---|---|
| Does TR fit the port packing (fn << 23, low 20 bits kept)? | Yes. All 1,566 writes decode into well-formed commands with the expected operand counts. |
| Floats on the list and in the model ROM? | IEEE single (matrices are orthonormal and coordinates coherent). |
| Raster input encoding | float >> 8 (TSG `LSR #8` before FO0) |
| Command dispatch | TSG jump table at A-RAM 0x40-0x5F (TSG init 0x2EF-0x30E); 0x2E9 = invalid |
| Model format of fn 0x11 | Compact, no normals, 7/4 words; matrix select in the X LSB |
| Texture headers at TR's tha (e.g. ROM16 0x1AE88, 0x2001C0) | Decode with the §5.3 layout: 32-512 texel sizes, positions on 32-texel boundaries, colours 0x040-0x1F0 |
| Double buffer | List halves at 0x00000 / 0x10000; read pointer = the list just finished; flip on the parity bit |
| 3D screen offsets | H = −84, V = −2 → xoff 0, yoff 128 |

## Top uncertainties

1. The raster-side semantics (culling, z-key, clip planes, LOD) are unconfirmed apart from
   what recognisable output shows. There is no hardware document we can read; the 2B-CRX
   manual is not public.
2. How the list DMA feeds the geometrizer FIFO (jumps, timing, F0 abort), and whether
   processing really starts at vblank.
3. Whether the rasteriser ends polygon data on the 0xFF command marker (TSG sends no
   terminator).
4. Texture filtering (bilinear?), translucency rules, and mipmap/microtexture details.
5. Eye/centre-select mapping for functions other than 0x11 (§8).
6. TS lighting and backface rule: read the TSG fn 0x11 handler (0x3AD-0x47F) or run it.

## reModel status (running TSG)

reModel runs the uploaded geometrizer program on a second MB86235 interpreter (`crates/model2/src/geo.rs`), or by
default in the player and the browser the native implementation of it (`geometrizer-2c.md`), which gives the same
stream:
- The geo ports build the list in buffer RAM. Command words are `(v & 0xFFFFF) | fn << 23 | eye << 29`, and data appends at the write pointer.
- At each vblank, F0 is pulsed and the list at the read pointer is streamed into the input FIFO, kept full to depth 8, until the program goes idle.
- Result for a topskatr gameplay frame: a 1,644-word list becomes 33,376 rasteriser words (z-sort, 5 windows and 87 object blocks), with no command-check errors.

Rasteriser checks (reModel `crates/model2/src/raster.rs`, gameplay frame 4555), **confirmed** by recognisable textured output:
- Raster stream framing (§4.2): the polygon buffer layout, quads with 9 words and triangles with 6, ending at the next command word.
- Vertex linking table (§3.4), cull on link type 0, and the backface bit in the luma word.
- Projection (§4.4) with the window centre and sync offsets.
- Texture header fields for size, position, mirror and luma table (§5.3); 13.3 V-then-U texture points; sheet addressing with 2x2 nibble packing and bank selection (§5.1).
- Shading path: texel, then luma table times polygon luma, then the colour translation tables (§5.4).
- topskatr's FINISH gantry sign blinks: the game toggles its polygon colour (palette
  0x1009) between 0xD3FF and black on alternate frames (i960 0x20C58). Snapshots taken
  on even frames show it black; that is the game, not a rasteriser fault. Found with
  `REMODEL_PROBE` and `REMODEL_WATCH`.
- reModel filters textures bilinearly (section 5.4's rule for translucent texels). The
  hardware's exact filter is still unconfirmed, but it removes the blockiness of point
  sampling and looks like Model 2 footage.
- topskatr uploads no mipmaps: both texture banks hold only full-size textures (the
  first 1 MB of each bank is used), and the level-1 positions of its textures are empty
  or hold other textures. So mip selection can't matter for this game; its microtextured
  floors, roads and walls are another matter (`texture-lod.md`: not drawn yet).
- Clipping (§4.3): reModel clips each polygon in view space against four side planes through
  the eye and a near plane at z = 10^-6, which only keeps 1/z finite. The side planes bound a
  guard band 992 pixels (twice the screen width) beyond each screen edge, not the window, so
  widened views still get the 3D past the original frame; the window rectangle is applied when
  filling. Until 2026-11 reModel clipped at z = 1 instead, an arbitrary plane in the game's view
  units: `doa`'s close-ups (attract camera, character select) have fighters' arms, heads and
  bodies at z below 1, which vanished whole; `stcc`'s attract left a black band where the
  road comes nearer than 1; and `sgt24h` lost its course map and tachometer needle, 3D HUD
  polygons drawn nearer than 1. **Confirmed** by running them: with the near plane at 10^-6 they draw
  whole. What the hardware does with geometry this close is *unconfirmed*; dropping the near
  plane altogether (z near 0 with x, y unbounded) gives projected coordinates too large for f32
  spans (floor polygons running under the camera smeared), which the side planes prevent.
- Not drawn: mip levels and microtextures (what the games send is in `texture-lod.md`). Not yet checked: translucency/checker details, and the z-sort key format (reModel sorts on float z).

## Smooth motion (reModel's in-between frames)

Not hardware: an option of reModel's front ends (`remodel-play --smooth`,
the browser's `?smooth=1`, off by default) for displays faster than the
game's 57.5 Hz. The game runs as always; refreshes between two of its
frames show the 3D geometry part way from frame N-1 to frame N, frame N
being the newest. That is interpolation, never a guess at frame N+1, and
it costs one game frame (about 17 ms) of latency: what shows is always
somewhere between the last two frames. The 2D tile layers stay on the
game's frames. Code: `crates/model2/src/smooth.rs`, the hooks in
`geo_native.rs` and `geo_native_2c.rs`, `Engine::set_smooth` in `geo.rs`;
the matching and blending (`Plan`) are in the `motion` crate
(`crates/motion`), which the Model 3 player's smooth motion uses too
(`docs/hw/model3.md`, "Smooth motion"): it hints `Plan::hinted` with the
matches its scene graph already gives, which are taken first; `Plan::new`
is that with no hints, so Model 2's plans are as before.

**Only with the native geometrizer** (`geometrizer-2b.md`,
`geometrizer-2c.md`): it runs a frame's list again, which the chip
emulations could too but at many times the cost; with `--geo chip` the
option is off.

**Recording.** While the native geometrizer runs frame N for real, each
transform command's operands are noted as read (`Io::xform`): the matrix
(fn 0x0B, 12 floats: rotation column by column, then translation; on 2B
fn 0x1B too), the translation (fn 0x0C; 2B's 0x1C), the focal lengths
(fn 0x09) and `topskatr`'s second matrix (fn 0x1B on its program, which
its skinned skaters use). Each is keyed by the model address (`oba`) of
the next object drawn (`Io::object`). The real frame's stream and state
are untouched: the recording only reads.

**Matching** (`Plan::new`). Frame N's transforms are matched with frame
N-1's of the same kind, cheapest first, each once. The cost is the
distance between their translations, doubled between different keys,
plus a tenth of the distance from the eye times how much the 3x3 parts
differ (relative Frobenius norm: of two parts drawn at one place, the one
turned the same way). Candidates:

- the same key, at most 32 places apart among that key's transforms and
  moved by at most its distance from the eye. Games draw identical models
  in an order that changes (`vstriker` sorts its players and their
  shadows), so the k-th of a model in one frame isn't always the k-th in
  the other: matching by order alone slid a shadow from one player to
  another across the pitch;
- another key, moved by at most 0.2 of its distance and its 3x3 part
  changed by at most half, found by depth whatever its place in the list.
  A character's part in a new pose is often a model of its own
  (`vstriker`'s players are four matrices each, the body's model
  changing with the pose, and their order in the list shifts by dozens of
  places from frame to frame), and characters share pose models: with
  the key only a preference, a player keeps his own previous transform
  rather than another's who was in that pose;
- focal lengths under another key, by order.

What doesn't match (an object that appears, one that jumped) is drawn
with frame N's values throughout. Models themselves aren't blended: a
part in a new pose shows the new pose for the whole in-between, at the
blended place.

**Blending** (`pair`, `Pair::at`). A matrix whose 3x3 part is a rotation
(possibly mirrored) times a scale per axis, within 2% (column dot
products) and 5% (determinant), is split into a unit quaternion, the
three column lengths and the translation; in between, the quaternions
are interpolated spherically (on the short arc), the scales and the
translation linearly, and the matrix rebuilt. The games' matrices are
only nearly rotations, so what the rebuilt 3x3 part misses of each end
is interpolated and added back too: otherwise the "nearest rotation" at
t = 0 shifted `topskatr`'s fence by sub-pixel amounts from frame N-1's,
which showed as shimmer on its fine mesh. Anything else (shear,
degenerate scales such as flattened shadows) blends element by element,
as do translation-only commands and focal lengths. A rotation of more
than 2 radians between frames (a spinning wheel: which way it turned
can't be told) switches at the halfway point while its translation still
blends. A mirror that comes or goes snaps. At t = 0 the in-between has
frame N-1's values (to rounding); at t = 1 it is frame N's stream word
for word (a unit test checks that through the 2B native code).

**Cuts.** When at least half of a frame's matched matrices turned by more
than 0.8 radians or moved by more than half their distance (a matrix
whose model was in frame N-1 but that matched nothing counts too), or the
focal lengths changed by more than a quarter, the frame is a camera cut
and no in-between is drawn: frame N shows at once.

**Render-only.** An in-between (`smooth::Frame::render`) runs a copy of
the native geometrizer in its state from before frame N on a copy of
frame N's list (buffer RAM, jumps, read pointer, the 2B address latch),
reading polygon RAM as it was before frame N (a copy, refreshed only after
a frame that wrote polygon RAM) through an overlay that takes the list's
writes. The transform commands get the blended values (`Tap::Replay`);
nothing else changes, so the stream has the frame's shape. Nothing goes
back into the machine or the engine: coin-start runs of 600M
instructions with an in-between drawn after every frame (`remodel
--geo native --smooth 0.5`) end with the same state hashes as without:
`topskatr` `400275251269648e`, `sgt24h` `282c8d6fd5151c21`, `vstriker`
`a4af0c62acc656f3`, `doa` `78f308b4da95cefb` (*confirmed*).

**Seeing it.** `make smooth-frames GAME=...` (or `remodel --geo native
--smooth 0,0.25,0.5,0.75 ... run STEPS SNAP`) writes, at every snapshot,
the in-betweens at those fractions (`FRAME-t025.png` ...) and the frame
before (`FRAME-prev.png`) beside the frame, and prints how many
transforms matched.

What they showed (coin-start runs, every 400th frame, t = 0, 0.25, 0.5,
0.75; `topskatr`, `stcc`, `sgt24h`, `doa`, `fvipers`, `vstriker`):
racers' cars, scenery and 3D HUD parts (`sgt24h`'s tachometer needle),
`topskatr`'s skinned skater and the fighters' characters move evenly from
frame N-1 towards frame N, with no parts torn off, swapped or exploding;
the image difference from step to step is even across the four steps.
All but a handful of each frame's transforms match: at most 4 of a
frame's go unmatched (`vstriker`, 168 of 172; `fvipers` 119 of 122; most
frames all), where matching by key and order alone had left up to 24 of
`vstriker`'s 213 unmatched and slid a shadow between players. Two things stay on frame N's from
the first in-between: models that change with the animation (a pose that
is a model of its own, `vstriker`'s waving flags), and the windows (fn
0x03), whose centres the games move by whole pixels (`topskatr`'s camera
bob), which can't be split. No cuts came up in these runs. Since then
(2026-11-10, `make temporal-check` sequences) the cut test has flagged
real camera cuts: `topskatr`'s attract montage every 27 frames (each a
different shot, *confirmed* by looking), and `vstriker`'s ball trail
restarting every 8 frames; no missed cut showed in the frames looked at
(`topskatr`, `srallyc`, `lastbrnx`, `vstriker`).

A third thing stays on frame N's (2026-11-11, measured): the vertices of
models the list rewrites in polygon RAM every frame under an unchanged
transform (`lastbrnx`'s fighters' joint pieces, `docs/games/lastbrnx.md`).
They are drawn under the blended transforms, so they lead the limbs
around them by (1 - t) of their own motion: on `lastbrnx`'s frames
3300-3599 that motion is 0.35 native pixels at the median, 4.9 at p90
and up to 27 on a kick (frames 3391-3395). Looked at on frame
3393 (t = 0.25, 0.5, 0.75): thin slivers of the sleeve pieces at
Yusaku's elbow, seen at 4x zoom; nothing torn off.

**Motion vectors** (temporal anti-aliasing, `docs/enhancements.md`):
`Frame::motion` replays frame N's list once with frame N-1's matched
transforms, giving each vertex's previous position. For that, a
transform matched under another key (a model swapped in with a pose:
`vstriker`'s players and ball trail) counts as unknown, like one not
matched (`Plan::unknown`; focal lengths, matched across keys by order,
don't count), so its object has no motion data. In-betweens are
unchanged by this.

The motion replay also reads polygon RAM **as frame N-1 left it**,
whatever frame N's list writes there (`GeoExt::before`). A game can
animate a model by rewriting its vertices through the list (fn 0x05)
every frame and drawing it under an unchanged transform: `lastbrnx`'s
fighters' joint pieces (`docs/games/lastbrnx.md`). Replayed with frame
N's vertices, such a model was frame N's shape under frame N-1's
transform, not where frame N-1 drew it: 3% of `lastbrnx`'s position
words in valid blocks (96.93% agreement in `make temporal-check`; up to
27 native pixels off on a kick). Only the list writes polygon RAM, so a
word the list writes once in a frame, before anything reads it, holds
before frame N what frame N-1's objects read, if frame N-1's list wrote
it the same way. An object that reads a word frame N's list writes more
than once, or before writing it, gets no motion data
(`smooth::unsure_blocks`; frame N's pattern stands in for frame N-1's).
*Confirmed* by running it: `lastbrnx` 3300-3599 100.00% with no block
lost (its list writes 2,707 words a frame, each once, before they are
read); the sequences of `topskatr`, `srallyc`, `sgt24h`, `doa` and
`vstriker` write no polygon RAM through the list and their motion data
is byte for byte what it was. In-betweens still read the list's writes
back (frame N's vertices under blended transforms), so they are
unchanged too; see "Seeing it" for what that leaves on `lastbrnx`.

**Cost** (natively, an in-between drawn after every frame of those runs,
six runs sharing a 16-core desktop): about 0.2 ms (`stcc`) and 0.4 ms
(`topskatr`) for 2C games, 1.4-1.8 ms for the 2B ones (slowest single
in-betweens 2-10 ms on the busy machine); recording and matching add
0.05-0.5 ms a game frame (`fvipers` the most, many transforms of the
same few models). In-betweens per game frame: one at 120 Hz, about 1.5
at 144 Hz.

**With run-ahead** (`model2::runahead`, `docs/play.md`): what's shown
comes from a second machine that copies the game's state after each
frame and runs N frames ahead; the in-betweens must go from one *shown*
frame to the next, never from the game's own frame to one run ahead of
it (when a control changes, those two differ by more than a frame's
motion). So the second machine records transforms only in the last
frame of each run (`Geometrizer::set_smooth_shown`; the frames before
it mark the polygon RAM copy stale instead), and the copy of the game's
engine leaves its record alone (`Engine::copy_from`): the next shown
frame is matched with the last shown one. The game's own machine has
smooth motion off meanwhile. Checked against a plain run (`make
run-ahead-check`): where the controls held, the in-between shown after
frame F is the plain run's in-between at frame F + N byte for byte.

## Lighting side channel (reModel's smooth shading)

Not hardware: what smooth shading (`model2::light`, `--shading`, off by
default) gets from the geometrizer beside the raster stream, which carries
only each polygon's luma. Code: `crates/model2/src/light/side.rs` (the
record, the formula, the self-check), `light/scan.rs` (the list scan), the
two hooks per program in `geo_native.rs` / `geo_native_2c.rs`
(`Io::light`), `Engine::set_light` / `light_frame` in `geo.rs`, `light.bin`
and `scan.bin` in captures.

- **Per object block** (each raster `0x1` command, object data or direct
  data): model address, the focal lengths and light vector in effect, and
  flags: direct data, normals computed, specular on, compact model, and the
  program's two lighting conventions as generic facts: *back faces sent
  unlit* (2C: a single-sided back face gets luma 0) and *truncating
  arithmetic* (2B: results rounded toward zero).
- **Per polygon record** (native geometrizers only): the view-space normal
  the program lit it with (a culled 2C back face in computed mode never
  has its normal normalised: the raw cross product, normalised in f32),
  the program's facing, the specular base (`d`; `max(d, 0)` for a 2C
  given-normal front triangle and everything `overrev` lights; `n·L` on
  2B), the lighting entry and its ambient, diffuse, specular scale and
  number of squarings as resolved for that polygon, and a *flip* flag: on
  2B the diffuse factor follows the sign of the product `n·L × n·P`, so a
  polygon edge-on to the eye (`n·P = -0`, a front face by the back-face
  test) is lit from the other side than it faces.
- **The list scan** (`--geo chip`): a table of operand counts walks the
  words the chip was fed and tracks fn 0x07, 0x09 and 0x0A, giving the
  block facts without the faces. It knows the shared command set, the 2B
  aliases 0x11-0x1C and `topskatr`'s and `lastbrnx`'s own commands; any
  other command gives up (the frame is shaded from the stream alone).

**Self-check, all 18 games** (`remodel --light run`, every frame of a
900M-instruction coin-start run with the native geometrizer; 6,000-6,200
frames and 9-25 million polygon records a game): each polygon's flat luma
recomputed in IEEE single precision from its record (`light::Lamp::eval`,
`quantise`) against the stream's.

| Board | Programs | Exact | Within one level | Off further |
|---|---|---|---|---|
| 2C | shared, `stcc`, `overrev`, `topskatr` (8 games) | 100% | 0 | 0 |
| 2B | shared, `indy500`/`fvipers`, `vstriker`, `lastbrnx` (9 games) | 99.996-100% | 0.0000-0.0038% (581 of `sgt24h`'s 637 on back faces) | 0 |
| 2A | `Program::Fixed` (`srallyc`) | 100% | 0 | 0 |

- 2C: the side channel and the formula reproduce the TGP programs' lumas
  bit for bit (*confirmed*, and the native code is bit-exact against the
  TGP, `geometrizer-2c.md`).
- 2B: reading the SHARC's 32-bit values as IEEE singles is *confirmed*:
  apart from the polygons one level off, which the SHARC's rounding toward
  zero explains (an IEEE round-to-nearest product or sum lands on the
  other side of an integer), every luma is the IEEE recomputation's. The
  edge-on rule above was found by this check (`sgt24h` and `doa`: 259
  polygons off by 75-230 levels before it), and agrees with the program's
  description in `geometrizer-2b.md` ("the sign of the product: −0
  counts").
- 2A: the check only shows that the side channel matches reModel's model
  of the fixed-function geometrizer, which *is* the 2C program's maths.
  Whether the 2A hardware lights that way stays *unconfirmed*: no 2A
  stream other than reModel's own exists to compare with.

**The list scan against the native hooks**: equal block facts on every
block whose focal lengths the scan knew, in every frame of all 18 games'
runs (native path, the list scanned beside the hooks: 9.95 million
blocks; `lastbrnx`'s first 3 came before its list first set the focal
lengths), and on the chip path (`geo-check --light`: the chip's list
scanned, the native hooks beside it; `topskatr`, `stcc`, `lastbrnx`, 2,700
frames each): none differing.

**Colour tables are not always brightness ramps.** A game's colour
translation tables may map a colour's levels to other hues: `topskatr`'s
ramp boards (colour component 11) hold unrelated colours in columns 40-63
(white at 45-47, then a pink, a red, black), so the polygon's luma in
effect picks its colour and the board is white at luma 255 and red a few
levels below. Interpolating such a luma paints the other colour across the
polygon. `raster::build_with` therefore clamps a lit pixel's luma to the
levels around the polygon's own over which its colour keeps its hue, for
every level its texels can reach (the luma table between its darkest and
brightest opaque texel; bilinear filtering blends between them), and
`lighting-check` fails a frame whose shaded pixels change hue (J). It is
common: of the lit polygons in the 21 captured frames per game, `lastbrnx`
clamps about 58%, `dynabb97` over 90% (its players' tables hold coloured
entries in the dark columns below a grey ramp), `doa` 35%, `schamp` 34%,
`vstriker` 29%, `bel` 36%, `topskatr` 15%; `sgt24h` and `indy500` none.
Finer levels (`shading_fine`, `raster::fine_level`) blend only between
two adjacent columns inside that range. The tables' steps between
adjacent columns are not even: a colour on `fvipers`' fighters (frame
1500 of the capture) goes from black straight to (70, 65, 60) in the
next column; a blended pixel would be any shade between, so finer
levels never blend with a pure black column (`raster::fine_columns`).

**The exact layer** (`--shading vertex`, `pixel`, level L2): a corner is
lit with its polygon's own record (`light::PixelLight`: `Lamp::eval` plus
an offset that is 0 where the recomputation is exact and makes a 2B
polygon one level off give its own luma) for the normalised,
angle-weighted mean of the game normals around it; `pixel` evaluates it
per pixel for the interpolated normal (raster.wgsl `lamp_eval` is the
same formula). Where a surface's normals scatter around the light (bumpy
terrain: `skisuprg`'s snow), normalised mean normals face the light more
squarely than the facets the game lit, so each smooth surface (faces
joined through shared smooth corners: one material, no crease) is moved
back by one offset to the brightness the game gave it, area-weighted
(without it `skisuprg`'s lit pixels came out 23.6 levels brighter on
average, with it within one level on every game).
