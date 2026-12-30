# `schamp`

## What's known about `schamp`

Sonic Championship (Sega; the title screen says ©SEGA 1996), the
fifteenth game and the seventh on Model 2B. `schamp.zip` also holds the
program and `.7/.8` chips of its clone `sfight` (Sonic The Fighters, the
Japanese release), which is supported too ("`sfight`" below).

- *Confirmed (ROM, then the memory test: every ROM, IC 7-16, and RAM
  GOOD):* program `.15/.16`; main data `.11/.12` and `.9/.10`; the 1 MB
  pair `.7/.8` in the second data bank, repeating (read at `0x64xxxxx`);
  polygons `.17/.21`, `.18/.22` and textures `.27/.25`, `.28/.26` (4 MB
  chips) in 8 MB slots; copro data `.29/.30`, the same chips as
  `fvipers`'s.
- *Confirmed (from its programs, then by running it):* the geometrizer
  SHARC program is the code the Jaleco games, `dynabb97` and `doa`
  share (2,987 words; the same crate); the copro program is its own
  (4,870 words), built like `fvipers`'s: it reads and writes buffer RAM
  through bank 2 at the same places. Like `fvipers` it doesn't write
  MSGR7, relies on the i960's list jump patches, and uploads its textures
  to the upper half of each texture RAM bank (Model 2B above).
- *Confirmed (from its copro program):* the program clears its internal
  memory early on and then stores a debug word through an index register
  it hasn't set yet, into IOP register `0x20`, which the ADSP-21062
  manual marks reserved; the SHARC core now ignores writes there
  (`docs/hw/adsp2106x.md`).
- *Confirmed (by the input test, then by running it):* the same ports as
  `fvipers`: bit 0 punch, 1 kick, 2 barrier; directions, coins and starts
  as there (one coin a credit).
- *Chosen, not a finding:* on an arcade stick the buttons are barrier, punch,
  kick from the left (the manifest's roles `Button(1)` to `Button(3)`), as in
  `doa`, so one stick profile fits all five fighting games (`docs/play.md`,
  "The picture"). The project's owner chose this order; the cabinet's own
  panel is *unconfirmed*. The port bits above and the bezel signals
  `input.p1.btn1` to `btn3` (punch, kick, barrier) do not follow it.
- *Confirmed (by running it):* `make run GAME=schamp INPUT=coin-start`
  boots, attracts (the story, the character line-up and a fight demo),
  coins up, takes Sonic and fights Knuckles through rounds and replays
  with sound. `make sound` of that run averages -28 dBFS RMS (peak -8),
  louder than the games at 0 dB, so the manifest takes 4 dB off. A
  coin-start run of 600M instructions gives the state hash
  `0dd9ca5f3388771f` (`8d2b7b4cd55d64a0` before the timers' counts were read a word higher, 2026-11-13, `docs/hw/peripherals.md`) recompiled and interpreted (the game never writes
  its EEPROM in it).
  `make state-check GAME=schamp` round-trips, and `make lockstep
  GAME=schamp RECOMP=1 INPUT=coin-start` runs 600M instructions identical
  (i960 and both SHARCs recompiled). Its geometrizer runs the shared
  crate, its copro program a crate of its own. The recompiled build first
  faulted at boot: code discovery had made an i960 block at `0x20E`, an
  odd address, which took the slot of the buffer RAM clear at `0x20C`;
  `remodel recomp` now drops unaligned instructions
  (`docs/recompiler.md`).
- *Speed (by running it):* that run plays at 2.71x real time recompiled
  natively (the geometrizer on its thread, slowest frame 10.1 ms), and at
  0.78x interpreted (slowest frame 59.1 ms).
- *Confirmed (from the raster stream):* character shadows are opaque
  black polygons that share the characters' own texture header (`4009
  0000 1A00`, an all-15 64×64 texture that the palette colour tints),
  with palette entry 1 (`0x8000`, black) and a fixed luma (205); the
  checker bit is clear and nothing else sets them apart, so they draw
  solid black, as sent. *Unconfirmed:* how they look on the hardware.
- *Confirmed (from its tile RAM):* the story's white captions ("REVENGE
  OF DR. ...") are one line of text longer than a tile map, on plane A in
  left/right split mode with line scroll: the game scrolls the line-scroll
  entries 8 pixels a frame across both maps. They drew with gaps
  ("REVENG...ONIC") because we took the entry as the split point only;
  the tile chip scrolls both maps by it too, as one 1024-pixel plane
  (`docs/hw/tilemap.md`). *Unconfirmed:* not compared with hardware.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* walking right (frame 3507 of a
  run whose punches and kicks stop at 3400) shows in the first frame that
  reads it (input lag 0), a punch a frame later (1, also from 3907).

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6196 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 19,574,803 polygon records, the flat luma recomputed from the side channel is the stream's for 19,574,684 (100.00%), one level off for 119 and further off for 0 (the SHARC rounds toward zero).
- specular on in 71.28% of object blocks, 53.64% of polygons lit with a specular term; normals computed from the vertices in 62.65% of blocks; zero (unlit) normals on 5.21% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): 48% of the textured polygons shown have a specular term (scales 96, 255, 144, squared one to three times), 17% of the textured pixels; it brightens 5.8% of the textured pixels by a level or more and 4.5% by 4 or more, 28 levels on average, up to 199: the fighters (heads, chests, gloves, shoes) and, in attract, the mecha and the space station's hull.
- models drawn from polygon RAM in 2,798 blocks (62,927 polygons, 0.53% of blocks); no direct data.
- the light vector changes within a frame in 258 of 6196 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.565 (range 0.565-2.667); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 530,910 blocks, differ on 0.

## Smooth shading

The manifest sets a crease angle of 25 degrees instead of the default 40
(`romset::Shading`; docs/enhancements.md, "Smooth shading"). Evidence
(*observed* in reModel's own pictures, `lighting-check --shading pixel
--crease 20/25/30/40/50` on frames 1200 and 2400 of a coin-start capture,
1440x1080): Sonic's quills and Knuckles' dreadlocks are spikes of a few
faces whose ridges meet at roughly 25-40 degrees. At 40 the ridges are
smoothed away and each spike reads as one blob of blue or red; at 30 the
larger ridges start to go; at 25 the ridges stay while the heads, cheeks,
gloves and shoes still shade smoothly; at 20 the faces look nearly flat
again. The angle is a choice by eye, not a property of the data.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `schamp`, and why:
Temporal at full size; the depth buffer on (the tangled feet come out
right, nothing broken: `docs/enhancements.md`, "Depth buffer"); smooth
shading with the crease of 25 degrees chosen above; smooth motion;
run-ahead 0 (the stick has no lag; the menu offers 1 for the punches, with
a help line that it makes the stick judder).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x1163C-0x11647` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls a byte at `0x500000` (`ldob`) in work RAM, branching
  back while it equals the value it had before the loop. Nothing in the
  loop writes it, so something else must (an interrupt handler,
  *unconfirmed*: the writer was not traced), and between interrupts
  every pass is the same.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 65.7%
  of its instructions through it, and the state hash is unchanged.

## `sfight`

Sonic The Fighters, the Japanese release, a clone of `schamp` (`parent:
Some("schamp")`, as `overrevb` is of `overrev`): it shares the card's
poster and bezel and finds its other chips in `schamp.zip` or `schamp/`.

- *Confirmed (by running it):* the game's own warning screen reads "THIS
  GAME IS TO BE USED ONLY IN JAPAN" (SEGA ENTERPRISES, LTD.), and its
  title and attract show "SONIC THE FIGHTERS". `make run GAME=sfight
  INPUT=coin-start` boots, attracts, coins up, starts and fights
  Knuckles with Sonic, as `schamp` does.
- *Confirmed (by the chip list and by running it):* four chips differ,
  each of `schamp`'s name pattern and size and placed in the same slot:
  the program pair `epr-19001.15/.16` in place of `epr-19141.15/.16`
  (512 KB), and the 1 MB pair `epr-19003.7/.8` in place of
  `epr-19143.7/.8` (`.7` is `epr-19003`, `.8` is `epr-19004`). Every other
  chip (main data, polygons, textures, copro data, sound) is `schamp`'s;
  with them in those places it runs, so the board work is `schamp`'s.
  The catalogue dat lists only these four under `sfight` (the rest are
  `schamp`'s, as a merged set).
- *Confirmed (by running it):* the same ports and the same controls as
  `schamp` (it shares its `CONTROLS`), and a coin-start run reaches the
  same fight.
- *Idle loop, confirmed (disassembly, then by running it):* the program
  differs, but the frame wait is the same two instructions (`ldob
  0x500000` and `cmpibe` back) at `0x11610-0x1161B`, 0x2C lower than
  `schamp`'s; the manifest's `idle_loops` holds it. It was found as the
  hottest code of a coin-start run (with the loops empty), and with it
  the idle skip fast-forwards 66.6% of a 600M-instruction run.
- *Confirmed (by running it):* a coin-start run of 600M instructions
  gives the state hash `2a0a5a5d0d957997` (`make bench GAME=sfight`).
  Without input the attract is on the title screen with the logo at frame
  3500, which the manifest keeps as `attract_frame` (`schamp`'s is a fight
  demo there; the programs' attract timings differ).
- *Unconfirmed:* the other differences between the two programs (text,
  balance), the clone's EEPROM defaults, and how it looks on the
  hardware. Not run on a real cabinet, and `make state-check`,
  `make lockstep` and the recompiled build haven't been run for it.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* STAGE 1 CLEAR is one line of large letters, wider
than a third, in the middle. The first card and the story's letterbox bars (rows 0 to 55
and 328 to 383) are tiles and go on to the wide edges. The emerald and character
pictures of the story are pages drawn in the HUD's tiles; their sides are black.
(`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the wipe before NEXT MATCH

Two panels, black at the left and white at the right, close over the scene in
about 16 frames, 8 pixels a frame each. The game writes them a column of
cells at a time into both planes' maps, over the text there (`STAGE 1 CLEAR`,
the times), so no scroll or window moves. Closed, they are the ground of the
NEXT MATCH card, with a black line 4 pixels wide at the right and along the
top and bottom.

In a wide view the panels are placed by themselves
(`crates/model2/src/video/wipe.rs`): they come in at the wide picture's
sides, reach the game's own place within 80 pixels, and go on to the sides.
The text keeps the place it had before the wipe. The card's plain edges go on
to the sides as `topskatr`'s pages do (`HUD_FLAT_SIDES`), without the line at
the right. The line along the bottom shows a step at the 4:3 picture's right
edge on the card: the game draws white over it in the middle only.

## Wide views: the sky

- *Confirmed (by running it, 32:9 and `--capture` tile RAM, coin-start to frame 6,900: the Green Hill and the Pyramid rings):* **no tile-map sky.** The sky, scenery and ring are 3D; the tile maps hold the round and HUD cards and some leftover art, not a backdrop (plane B's scroll registers are 0 or the line-scroll flag in fights). No seam or repeat in the top half. A survey only; not investigated further.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC7-16 and RAM IC18-19, 79-98, 150 all GOOD.

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **the settings are in the backup SRAM (`0x1D00000`, block `0x3300`), and the EEPROM stays blank.** GAME ASSIGNMENTS (seventh row from EXIT; ENEMY RANK is its third row) HARD and COIN ASSIGNMENTS' (eighth) COIN/CREDIT SETTING # 2 each wrote a few bytes of `0x3302`-`0x3342` and survived a restart that loaded only the saved SRAM. The title is in `kept.rs` (`sram.bin`): right (the clone `sfight` is the same title; checked only by its SRAM and blank-EEPROM behaviour in attract and play, its settings pages were not changed).
- *Confirmed (by running it):* other SRAM writes: a counter byte at `0x3318` every frame in attract (carry into `0x3319`), a 3-byte write at `0x3000`-`0x3319` when a game starts, and one 7-byte write at `0x3304`-`0x3429` later in a game on coin-start (about frame 4800; looks like a record or bookkeeping update). Not run to a game over.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/schamp.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is a byte at work RAM `0x50c131`, found by search (what else it does is unknown): 1 while a round is fought, from the frame the phase byte `0x500030` reaches 9 (frame 1841 of the coin-start tour) through the decided phase `0xd`, then 0 from the replay or the next intro on (2730); it read 2 for one frame (5239). It is 0 at every frame of a 14,000-frame attract with no input, the demo fights included, and in character select, the stage and round intros, replays, the continue and game over. When it opens the health is already its real value: the game refills both bars from 0 by 4 a frame in the round intro (1714 to 1748 of coin-start; 140 left over from attract before that, at 1514), about 90 frames before the gate opens. The rounds won rise at phase `0xd` with it still 1 on both sides (2602, 4073, 7034, 9197, 11302 and 12835 of coin-start; 4821 and 7223 of the idle-P1 tour `coin1@1100-1104,start@1250-1254,punch@1400-1404`, read frame by frame).
- *Confirmed, not used as the gate:* the phase byte `0x500030` (as on VF2: 9 fight, `0xa`-`0xc` for a frame each, `0xd` decided, `0x10`/`0x11` replay, `0xf`/`0x15` continue) runs its own sequence in attract, where the demo fight is `0xa` (frames 3229 to 5110 of attract) and 9 and `0xd` pass for a frame or two, so a `ge 9 le 0xd` gate would open through each attract demo. The mode byte `0x50002a` (3 attract, 7 select, 9 from the end of select to the continue, then `0xa`/`0xb`) opens at 1514 of coin-start, while the health still holds the 140 left from attract, before the game clears and refills it.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** `0x5113d2` (player 1) and `0x5147d2` (player 2, one player slot of `0x3400` on), 140 full at each round's start and 0 at a knock-out. Read against the bars in rendered frames: P1 85 at frame 3600 and 27 at 4300 of the idle-P1 tour with the bar about 60% and 19% (yellow) full; P2 103 at 2000 and 45 at 2300 of coin-start with about 73% and 32%; on stage 2 (Amy, coin-start) P1 92 and 35, P2 97 and 39 at 5700 and 6700, with the bars about 66%, 25%, 69% and 28%. `0x5142ac` and `0x510eac` are the bars' drawn copies (they lag and blip in the replay), not used.
- *Confirmed (by running it, 2026-12-22), now in the table:* **rounds won** `0x50004f` (player 1) and `0x500051` (player 2), the same addresses as VF2's, 2 to win the default match, back to 0 for the next opponent (4780 of coin-start, gate shut). Coin-start: P1's goes 0 to 1 at 2602 and 1 to 2 at 4073; the pictures at 2500, 3500 and 4200 show none, one and two stars lit under P1's bar. The idle-P1 tour: P2's goes 0 to 1 at 4821 and 1 to 2 at 7223 (YOU LOSE at 7400); the picture at 5400 shows one star lit under P2's bar. Both stay 0 through the attract (the attract demo's stars on screen are not these bytes). `event.round_win.pN` comes from these.
- *Unconfirmed:* a per-player play gate (`game.playing.p1`/`.p2`) for a two-player match, and whether the gate byte opens the same way in one (`0x500089` and `0x5000e4` read 1 from the start press, but open in character select, with leftover health); the gate and the rounds after a continue (no continue was taken); a time-up draw; the match length at other settings; a second human player's slots (only the CPU opponent was read).
- *Confirmed, not in the table:* the round clock `0x500028`, 30 seconds 1920; the seconds shown are v / 64, hundredths cut (1761 at frame 2000 of coin-start, the clock showing 27.51; 1461 at 2300, 22.82; 1250 at 3600 of the idle-P1 tour, 19.53).
