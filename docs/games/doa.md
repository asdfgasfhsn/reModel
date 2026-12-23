# `doa`

## What's known about `doa`

Dead or Alive (Tecmo, 2B, Japan), the twelfth game and the fourth on
Model 2B. It boots, attracts with 3D, coins up and fights on the board
model as it is, once the i960 returns keep PFP's address bits 4 and 5
(Model 2B above), and plays on once its protection device is answered:

- *Confirmed (from the code, then by running it):* at boot (i960
  `0x5A0`) the game polls `0x1D8400C` up to 10,000 times for `0xFFF0`.
  If it sees it, it sends a command, a block of data and two tables to
  the device at `0x1D80000` to `0x1D87FFF` (i960 `0x29F0`, its only code
  that touches the device), reads an answer back from `0x1D87FF8` and
  compares it with the 48 bytes at ROM `0x2810` (its copyright and
  version line), keeping the result at `0x54FABC`. With no device the
  result is 0, and starting a game (i960 `0x3558`) then arms a random
  countdown at `0x54F3B0` (300 to 1,199 frames; 892 in a coin-start
  run). When it runs out (i960 `0x2FA4`) the game kills its own tasks:
  the fight freezes with only the background drawn. A checksum of the
  boot code that makes the check (i960 `0x520`, result at `0x54FAB0`)
  arms the same countdown when it fails. The interface, step by step, is
  in `docs/hw/model2b.md`, "The protection device".
- *Confirmed (from the ROM data):* the two tables are a canonical Huffman
  code whose symbols are the characters of that ROM line, sorted by how
  often they occur in it; but the block isn't that code as it stands, so
  the device does something more to it first. *Unconfirmed* what: one
  request is all there is to go on. The board model therefore doesn't
  compute the answer. The manifest names the ROM bytes the game compares
  it with (command 6: 48 bytes at `0x2810`), read from the ROM at run
  time, and the device streams those back. That answers the game's check
  without patching it; it doesn't model the device for any other input.
- *Confirmed (by running it):* with the check answered `0x54FABC` is 1,
  the countdown never arms, and a coin-start run (`make run GAME=doa
  INPUT=coin-start`, punch and kick every half second) plays 6,200
  frames: character select, a won bout against the first opponent over
  several rounds with K.O.s, replays and "GET READY", then the next
  opponent, 4,700 frames past where it used to freeze. Sound plays
  throughout; `make sound` of that run averages -30 dBFS RMS (peak -11),
  louder than the games at 0 dB, so the manifest takes 3 dB off. `make
  state-check GAME=doa` round-trips, and a coin-start run of 600M
  instructions gives the state hash `78f308b4da95cefb` (with an
  `eeprom.bin` from an earlier run; `ba5d806c8790a9a2` before the
  polygon ROM repair below) recompiled and interpreted. `make
  lockstep GAME=doa RECOMP=1 INPUT=coin-start` runs 600M instructions
  identical (i960 and both SHARCs recompiled). Its geometrizer code is
  the other 2B games' (2,987 words, the same crate); its copro program is
  its own (3,261 words, a crate of its own).
- *Speed (by running it):* that run plays at 2.69x real time recompiled
  natively (the geometrizer on its thread, slowest frame 14.3 ms), and at
  0.82x interpreted (slowest frame 50.3 ms).
- *Confirmed (by running it):* the input test gives port `0x1C00002` bit
  0 coin 1, 1 coin 2, 2 test, 3 service, 4 start 1, 5 start 2 (one coin a
  credit), and ports `0x1C00004`/`0x1C00006` for players 1 and 2: bit 0
  hold, 1 punch, 2 kick, 4 down, 5 up, 6 right, 7 left. Laid out as
  `dynabb97`'s (program `.15/.16`; main data `.11/.12`, `.9/.10`; a
  second bank `.7/.8`, `.5/.6`; polygons `.17/.21`, `.18/.22`,
  `.19/.23`; textures `.27/.25`; four sample ROMs) its attract demo and
  fights draw correctly; the memory test wasn't run. The Model 2A chips
  also in `doa.zip` belong to the 2A clone `doaa`.
- *Confirmed (from the ROM data):* the set's dump of `mpr-19324.19`, the
  low half of the third polygon pair (`0xC00000-0xDFFFFF` to the
  geometrizer: Kasumi's models, and others'), is bad on data line 9: it
  reads about 60% of that bit's 1s as 0. Its last quarter holds the
  same data as the last quarters of `.22` and `.23`, and differs from
  them in 138,737 of 524,288 words, every one of them bit 9 read 0
  where the others have 1 (none the other way, no address pattern); in
  its first three quarters bit 9 is set in 38-45% of nonzero words,
  its other bits in 58-71%. Floats lose a
  mantissa bit (at most 2^-14 relative), but in a polygon's attribute
  word bit 9 is the link type's high bit: Kasumi drew as scattered
  shards with holes, in fights and on the character select screen (the
  "dark blocks over the face and hair" seen there before), while the
  geometrizer transformed every vertex as the ROM gives it (checked
  against a transform of the ROM data, object by object) and Zack, from
  the first pair, drew right. Bits 23-24 of an attribute word copy bits
  8-9 (`docs/hw/geometrizer.md` §3.3) and come from the intact `.23`:
  linked by them, her meshes are coherent (every polygon's stored normal
  agrees with its vertices' winding, 199 of 199 in her largest head
  model, against 145 of 197 linked by the dump's bits 8-9). The manifest
  declares the bad line (`romset::Dropout`) and loading restores bit 9
  of attribute-shaped words from bit 24 (45,916 words); Kasumi then
  draws whole in fights and on the character select screen. The chip on
  a real board is presumably good (*unconfirmed*: no other dump to
  compare). Hairline cracks of background pixels along some polygon
  edges remain on the large character select models, Jann Lee's from the
  intact first pair too, so they are the rasteriser's, not the dump's
  (*unconfirmed* why; not the near plane below: they stay with it at
  10^-6, on polygons well beyond it).
- *Confirmed (by running it):* the camera's close-ups (attract mode, the
  character select screen) put fighters' arms, heads and bodies less
  than one unit in front of the eye. reModel's rasteriser clipped at z =
  1, so those parts vanished as if the camera had cut them away. It now
  clips to the view volume with a near plane at 10^-6
  (`docs/hw/geometrizer.md`, reModel status), and they draw whole.
- *Confirmed (from the raster stream):* fighters' shadows are flat
  (untextured) black polygons, header `00C0 0000 0000 0000` (palette
  entry 0), checker bit clear, so they draw solid black, as sent.
  *Unconfirmed:* how they look on the hardware.
- *Confirmed (from tile RAM; enhancement):* the stage skies (sunset,
  clouds) are tiles on plane B (map 2), not 3D, so wide views first
  drew them only across the original 4:3 frame. The map is a 512-pixel
  panorama the game pans with the camera, streaming new columns in
  ahead of the scroll (a seam moves across it), and holds a constant
  vertical scroll (`0x40`). Wide views now carry scrolled plane-B rows
  on past the frame's edges, round the map, which fills the sides; the
  sky repeated beyond the 16 columns the game keeps off screen
  (`model2::video` `widen_base`), until it was drawn from the panorama
  ("Wide views: the sky", below). The same fills fvipers', dynabb97's,
  vstriker's and bel's skies and waverunr's water. Unscrolled rows are
  left alone: on select screens (topskatr, skisuprg, segawski, overrev)
  plane B is a page laid out for the frame and would repeat its titles.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* a punch, and walking right
  (frame 3507 of a run whose punches and kicks stop at 3400), show a frame
  after the first that reads them: input lag 1. While coin-start's punches
  carry on, walking showed nothing for 16 frames (the moves under way take
  it).

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames):* the fade to black between attract scenes is a card of black tiles over the
scene; it covers the added sides too. (`--aspect 21:9 --hud edges`; `docs/play.md` has
the rules.)

## Wide views: the sky

Found for the generic tile-sky fix (`model2::sky`, `docs/games/daytona.md`, "Wide views: the sky
seam"). Addresses are the i960's; "frame" is a coin-start run's frame count (`--jit`, blank EEPROM).

- *Done (`model2::sky`, `SkyLayout::Ram`; `doaa` too, at the same address):* the sides are drawn from
  the stage's whole panorama, which the game keeps in work RAM at `0x5A7670` (below), tile bases
  added. It is read with each frame's tile RAM and used where it matches the map. *Confirmed (by
  running it, 32:9):* one sun on the beach, no cut beside the frame on the temple; the panorama is
  found in 4,681 of 4,713 frames of a coin-start run (from 1,500), and every view column checked in
  them equals the map's. 4:3 pictures and state hashes are unchanged.
- *Corrected:* this section called the sky fixed when only part of it was. The panorama was then read
  from the ROM and each block's tile base learned from the map, so blocks the map had not shown kept
  the repeat: the beach showed three suns, the temple a cut at both edges, and a panorama was found
  in 1,897 of those 4,713 frames.
- *Confirmed (by forcing the stage byte `0x5555BE` from frame 1,200, 0 to 12, and by eye at 32:9):*
  stages 0-3, 8, 10 and 11 have a tile sky, all whole and without a join; 4-7 and 9 have none (indoors
  or black); 12 is an empty red room. In the seven, the characters of the whole panorama are in tile
  RAM from the first frame it is found, and stay through the stage, so the unseen part never draws
  unloaded tiles; the next stage's are loaded behind a full-screen page (every frame of
  4,280-4,311). The attract and a two-player match are whole too. *Not seen:* the ending.
- Saved captures (`--capture`) hold no work RAM: drawn from one (`gpu-check`, `scene`), the sides
  repeat the map.

- *Confirmed (by watching writes to `0x1004000`-`0x1006000`):* map 2 is scrolled with a per-line scroll
  on some stages (scroll register bit 15 set: the sunset's lines differ by a few pixels, parallax) and
  a plain scroll on others (the temple), with a constant vertical scroll. The map is 64 columns by 64
  rows and the sky fills rows 0-47 (`first_row` 0). New columns are streamed one or two at a time as
  the scroll moves, ahead of it only as far as the frame's right edge (a camera pan of about 50 frames
  at a round's start writes 49 columns, then it rests).
- *Confirmed (by reading the writer's code, the i960 routine at `0x6FF00`-`0x70080`, its stores at
  `0x70020`, `0x70048`, `0x70060`):* the streamer copies 16-bit entries from a **work RAM buffer** at
  `0x5A7670` (256 columns by 48 rows, row stride `0x200` bytes) into the map: source column
  `(g + i) & 0xFF`, map column `(h + i) & 0x3F`. The panorama is 256 columns of 8 pixels, **2048
  pixels round**, and map column `c` holds panorama column `P` with `P mod 64 = c`, as on Daytona.
- *Confirmed (by watching writes to the buffer and by comparing, below):* the buffer is filled once at
  the start of a stage (`0x6F9B0`-`0x6FAFC`, the copy loop at `0x6FBE0`) from the main data ROM: **4
  blocks of 64 columns by 48 rows**, row-major, 64 entries (`0x80` bytes) a row. A block is a header word
  (low half 64 columns, high half 48 rows) at its pointer, then the entries from pointer + 4. The copy
  **adds one tile base to every entry** of a block and masks the entry with `0x3FFF`. The four
  pointers come from the stage's four ids: a table in the program ROM at `0xC7660`, 8 bytes (four
  16-bit ids) a stage, and each id's pointer is the third word of the 12-byte record `0x20C0000 + 12 *
  id`. The stage number is the byte at `0x5555BE`. The temple is the stage with ids `0x79-0x7C` (blocks at
  `0x23275D0`, `0x23329D0`, `0x23406D0`, `0x234BD50`); the sunset's ids are `0x86, 0x87, 0x88, 0x85`
  (blocks at `0x23F0920`, `0x23FC930`, `0x24093C0`, `0x23E4CD0`).
- *Confirmed (by comparing):* the **tile base is per block and not in the ROM block**: the sunset's
  blocks 0 and 1 are based at `0x1180` and `0x1800`; the temple's blocks 0, 1 and 3 at `0x1180`,
  `0x1700` and `0x2380`. The game takes them from a work RAM table (`0x5AF680`, `value << 7`);
  *unconfirmed:* how that table is derived from the character data's sizes. Reading the finished
  panorama from the RAM needs neither.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6149 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 18,038,390 polygon records, the flat luma recomputed from the side channel is the stream's for 18,038,385 (100.00%), one level off for 5 and further off for 0 (the SHARC rounds toward zero).
- specular on in 99.14% of object blocks, 0.00% of polygons lit with a specular term; normals computed from the vertices in 99.14% of blocks; zero (unlit) normals on 0.07% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): no textured polygon shown has a specular term (the lighting entries have none, as above).
- no models drawn from polygon RAM; no direct data.
- one light vector per frame; lighting entries not changed within a frame.
- True focal length over the window width: median 0.960 (range 0.960-1.921); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 525,081 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `doa`, and why:
Temporal at full size; smooth shading on (the fighters are clearly better
in the review pictures); no depth buffer (nothing recorded as fixed);
smooth motion; run-ahead 1 (the lag measured above).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x27E0-0x27F3` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls a word at `0x54B150` in work RAM, branching back while
  it is 0. Nothing in the loop writes it, so something else must (an
  interrupt handler, *unconfirmed*: the writer was not traced), and
  between interrupts every pass is the same. It counts passes in `g0` as
  the vblank polls do.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 78.9%
  of its instructions through it, and the state hash is unchanged.

## `doaa`, the Model 2A clone

`doa.zip` also holds the 2A set's program pair (`e19310aa.12`, `e19311aa.13`) and
the six 2A geometry programs (`opr-14742a.45` ...): **supported, a variant** of `doa`
with the board changed to 2A (`crates/romset/src/games/variants.rs`, docs/variants.md);
the data, polygon, texture and sound chips are the parent's. *Confirmed (by running
it):* the protection check's reply, which the 2B program compares against 48 bytes
at ROM 0x2810, is at 0x2830 in the 2A program; with the parent's address the 3D
fighters never draw and the fight freezes, with it Kasumi and Zack fight (the
`coin-start` run reaches a fight and a winner screen). Its frame-wait loop is the
parent's, 0x20 higher (0x2800; found by its instructions, 79% of a 600M-instruction
run skipped, the state hash unchanged).

- Colour tables (issue #3; unconfirmed on hardware): the polygon tables start at 0, so the 3D layer has
  no floor to take off; the tile column is a line from 63.6 (70 to 255), which reModel's tiles do not
  read (they use the palette's 5-bit values), so the select screen is drawn as it was
  (`docs/hw/model2.md` §6.1).

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test` (the first row is IC TEST). Result: ROM IC, RAM IC, VIDEO IC and TGP IC (IC37, IC31) all GOOD.

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **the settings are in the EEPROM** (40 words at first boot; the SRAM is written only by bookkeeping, below). GAME MODE SETTINGS (sixth row from EXIT) V:COM DIFFICULTY EASY and COIN MODE SETTINGS (seventh) FREE PLAY ON each survived a restart from the saved EEPROM alone. Both pages save when they are left through EXIT (or the menu is left); the title is not in `kept.rs`, so the player keeps `eeprom.bin` only: right.
- *Confirmed (by running it):* other SRAM writes: a few bytes at `0x0`-`0x350` at power-on and sporadically in attract (a counter byte at `0x0` once a second in the test menu), and in a game on coin-start single writes at `0x8`-`0x3cc` (looks like bookkeeping: play counts and times). Nothing that looks like a setting. Not run to a game over.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/doa.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game (`doaa` has no table: its program differs and was not run for this).

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the phase byte at work RAM `0x55558c`: 2 while a round is fought, through its K.O. or TIME UP, then 6 (replay), 3 (WINNER or YOU LOSE on screen), 8 or 7 (the next round's or bout's intro, GET READY), 4 (continue), `0xfe` (character select); `0x21` to `0x2d` in attract, its demo fights included (2 never seen there: frames 5964 to 9000 of the idle-P1 tour below, every 2 frames). The table opens the gate at 2 only: the rounds won rise while the phase is still 2, the frame after the loser's health reaches 0 (2435 to 2436 of the coin-start tour, read frame by frame) or within two frames (coin-start 3774 and 6832, idle-P1 3118 and 4652, read every 2 frames), and the phase moves to 6 about 120 frames later (2558), so `event.round_win` fires inside the gate.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** `0x54fc00` (player 1) and `0x54fc58` (player 2, one player slot of `0x58` on), 160 (`0xa0`) full at each round's start against the CPU (Zack's and Lei-Fang's alike) and 0 at a K.O.; not refilled during a round. The table reads each `over` the round's full health, which the game keeps in one byte for both players at `0x5555c6`: 160 against the CPU and 200 (`0xc8`) in a two-player match (from frame 2650 of the two-player run), so a two-player bar reads right too. The health is full when the gate opens: 160 already at frame 1638 of the fight tour (`coin1@1100-1104,start@1250-1254,punch@1400-1404`), the frame the phase byte turns 2. In the two-player run, after the rounds stand at 1-1, a deciding round (9 seconds on the clock) starts both players at 50 of 200 (frame 6910), and its bars are drawn at a quarter (48 of the 192 pixels each at frame 7000), so the 0.25 the table reads there is right. Confirmed against the bar in a two-player fight (`coin1@1100-1104,start@1250-1254,punch@1400-1404,coin1@2000-2004,start2@2100-2104,punch2@2300-2304,punch2@3000-6000/10,kick2@3005-6000/10`): P1's 140, 100 and 40 at frames 3100, 3200 and 3300 fill 134, 96 and 38 of the 192 pixels (0.70, 0.50 and 0.20, the fractions of 200, not of 160). Read pixel for pixel against the bars (192 pixels of green full, row 26 of the 496x384 frame): an idle-P1 tour (`coin1@1100-1104,start@1250-1254,punch@1400-1404`: Kasumi, then no input, the CPU hitting P1) gives P1 100 at frame 2500 with 120 pixels green, 60 at 2700 with 72, 70 at 4200 with 84, 25 at 4500 with 30; the coin-start tour gives P1 53 at 2000 with 63, and P2 133 at 2000 with 159, 93 at 2200 with 111, 60 at 3400 with 72.
- *Confirmed (by running it, 2026-12-22), now in the table:* **rounds won** `0x54fbe3` (player 1) and `0x54fc3b` (player 2), 2 to win the default match, back to 0 for the next opponent (coin-start frame 4284, on the WINNER screen with the gate shut). Coin-start (Kasumi wins 2-0 against Zack and 2-1 against Lei-Fang by frame 8590): P1's goes 0 to 1 at frame 2436 (a K.O.) and 1 to 2 at 3774; the picture at 3000 shows the first of the two win boxes under P1's bar lit. Idle-P1 (Kasumi loses 0-2 to Zack): P2's goes 0 to 1 at 3118 and 1 to 2 at 4652, with YOU LOSE at 3500 and 5000. `event.round_win.pN` comes from these. A TIME UP draw counts a round for both: in a two-player run (the idle-P1 inputs, then `coin1@2000-2004,start2@2100-2104,punch2@2300-2304`: a challenger, Kasumi against Jann Lee, nobody fighting) both bytes go 0 to 1 at frame 4652 with the phase at 2 (DRAW on screen at 4800), so both events fire together there.
- *Unconfirmed:* the match length at other settings (more rounds to win would read past 2 and clamp at full); why a second draw in the two-player run (DRAW on screen at 6900) left both rounds-won bytes at 1; what the health of 50 that both players have from frame 6910 of that run is (a deciding round, perhaps).
- *Confirmed, not in the table:* A per-player flag at `0x54fbe0` (player 1) and `0x54fc38` (player 2): 1 from that player's start (frames 1260 and 2110 of the two-player run) through character select, the fights, replays and continue, 0 in attract (idle-P1 frame 6200, after game over). It is not in the table as `gate.p1`/`.p2`: any gate line holding opens `game.playing`, so with them the levels would also show on the select screen, in replays and at the continue, which the phase gate keeps shut.
