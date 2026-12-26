# `fvipers`

## What's known about `fvipers`

Fighting Vipers (Sega; the title screen says ©SEGA 1995, the boot
warning "used only in Japan"), the fourteenth game and the sixth on
Model 2B, with early Sega 2B SHARC programs.

- *Confirmed (ROM, then the memory test, which shows every ROM, IC 5-16,
  and RAM GOOD):* program `.15/.16` at `0x0` and `.13/.14` at
  `0x40000` (128 KB chips); main data `.11/.12` and `.9/.10`; the 1 MB
  pairs `.7/.8` and `.5/.6` in the second data bank, each repeating
  through its 8 MB slot (the program reads them at `0x64xxxxx` and
  `0x6Cxxxxx`, 4 MB in, as `indy500` does; *unconfirmed* where they
  really sit). The SHARC programs are uploaded from `.7/.8` like any data.
  Polygons are three pairs of 2 MB chips, `.17/.21`, `.18/.22`,
  `.19/.23`, **packed** back to back every 4 MB (in 8 MB slots the
  fighters from the second and third pairs drew as large dark shards);
  textures `.27/.25` and `.28/.26` in 8 MB slots (packed, Bahn's coat drew
  with the wrong texture). The copro data ROMs `.29/.30` are the same
  chips as `schamp`'s.
- *Confirmed (from its programs, then by running it):* the geometrizer
  SHARC program is `indy500`'s, word for word (2,983 words of code; the
  same recompiled crate); the copro program is its own (4,267 words). The
  i960 doesn't write MSGR7, so the geometrizer checks every command
  word's tag, and both things that stopped it are now in the board model
  (Model 2B above): the copro writes parts of the display list into
  buffer RAM (fn `0x78`), and the i960 patches list jumps in buffer RAM.
- *Confirmed (from the code and the memory test):* its textures go to
  the upper half of each texture RAM bank (`0x11100000`, `0x11300000`);
  the manifest's `texture_ram_mirrored` makes each bank 1 MB, repeating
  through its window, and everything draws textured (Model 2B above).
- *Confirmed (by the input test, then by running it):* port `0x1C00002`
  bit 0 coin 1, 1 coin 2, 2 test, 3 service, 4 start 1, 5 start 2 (one
  coin a credit); ports `0x1C00004`/`0x1C00006` for players 1 and 2: bit
  0 punch, 1 kick, 2 guard, 4 down, 5 up, 6 right, 7 left.
- *Chosen, not a finding:* on an arcade stick the buttons are guard, punch,
  kick from the left (the manifest's roles `Button(1)` to `Button(3)`), as in
  `doa`, so one stick profile fits them, `lastbrnx` and `schamp`. The project's
  owner chose this order; the cabinet's own panel is *unconfirmed*. The port
  bits above and the bezel signals `input.p1.btn1` to `btn3` (punch, kick,
  guard) do not follow it.
- *Confirmed (by running it):* `make run GAME=fvipers INPUT=coin-start`
  boots, attracts (character introductions and a fight demo), coins up,
  takes Grace at the character select and fights Bahn in the first stage
  through rounds with sound. `make sound` of that run averages -32 dBFS
  RMS (peak -12), so the manifest adds no gain. A coin-start run of 600M
  instructions gives the state hash `f2da97d89774d706` (`96bd74a28b0455b6` before the timers' counts were read a word higher, 2026-11-13, `docs/hw/peripherals.md`) recompiled and
  interpreted (the game never writes its EEPROM in it). `make
  state-check GAME=fvipers` round-trips, and `make lockstep GAME=fvipers
  RECOMP=1 INPUT=coin-start` runs 600M instructions identical (i960 and
  both SHARCs recompiled). Its geometrizer runs `indy500`'s crate, its
  copro program a crate of its own.
- *Confirmed (by running it, 2026-11-13):* Grace's ponytail flickered
  before the timers' counts were read a word higher
  (`docs/hw/peripherals.md`, "Timers"): in consecutive frames of a
  coin-start run (1,700-1,709) it was missing or short in most and whole in
  a few, and now it is whole in every frame, as `vf2`'s hair was
  (`docs/games/vf2.md`). Same time-budget skip, misreading the frame's
  elapsed time.
- *Speed (by running it):* that run plays at 2.83x real time recompiled
  natively (the geometrizer on its thread, slowest frame 10.1 ms), and at
  0.82x interpreted (slowest frame 34.7 ms).
- *Confirmed (from the raster stream):* character shadows are opaque
  black polygons. On the floor they are translucent 32×32 and 32×64
  textures (headers `6000`/`6008`, palette entry 247 = `0x8000`, black)
  whose texels are only 14 (the shadow) and 15 (transparent); the large
  silhouettes on the walls in the introductions use the plain texture
  `4009 0000 1818` with palette entry 1, black. Nothing in their attribute
  words, luma words or headers sets them apart, and the checker bit
  (which the game does set, on the arena fences) is clear, so they draw
  solid black, as sent. *Unconfirmed:* how they look on the hardware.
- *Confirmed (from the game's code):* the 128 halfwords at `0x12800000`
  are written at boot as the ramp (i + 1) / 2 (i960 `0x474`), and
  otherwise only by a test menu's "TRANS MAP" / "TRANS NUM" items (i960
  `0x57544`), which copy there one of the seven 128-byte luma tables in
  ROM at `0x064266E0` (the same tables the game copies to luma RAM at
  `0x11400000`, i960 `0x12024`). So it is a luma-table-shaped map, left
  at its boot value in play. *Unconfirmed* what the hardware does with
  it; the board model has nothing there, and frames look right without
  it.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* a punch (frame 3707 of a run
  whose punches and kicks stop at 3400) shows a frame after the first that
  reads it: input lag 1; from 3307 (they stop at 3000) eight, mid-move.
  Walking showed nothing for 16 frames while coin-start's punches carried
  on.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 18 of 21 frames differ, by at most 0.05%: costume layers and
  limbs of the fighters by a few pixels (1-3% of 1/z), a wall base going
  under the arena floor (9%). Can't tell which is right; none looks
  broken. The 2026-11-10 rules changed at most 900 pixels a frame, nearly
  all back to the game's order.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table with its heads (RANK,
TIME, NAME, CHARACTER), in the middle, and the title is a page. The black card after the
title goes on to the wide edges. (`--aspect 21:9 --hud edges`; `docs/play.md` has the
rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the black card
of three frames before the player select (1484-1486 of a coin-start run) goes on to the
wide edges too. Known: when the title comes up (2837 of attract) the game shows its
picture for one frame before it changes to a split map; that frame is a page, and CREDIT
is in the middle for it.

## Wide views: the sky

Found for the generic tile-sky fix (`model2::sky`, `docs/games/daytona.md`, "Wide views: the sky
seam"), and now fixed (first bullet). Addresses are the i960's; "frame" is a coin-start run's
frame count (`--jit`, blank EEPROM).

- *Done (`model2::sky`, `SkyLayout::Stages`; `Game::sky`):* `SkySpec { map: 2, sectors: 16,
  first_row: 0, layout: Stages { records: 0x6CE3600, count: 16, ids: 0x6450300 } }` reads the 16
  stage records and the id table from the second data bank (the sky source reads the ROMs
  through the CPU's own address map, so the `0x6000000` bank needs no special case) and builds
  each stage's 16 sectors; 8 distinct panoramas load, and the locator picks the one in the
  map, as for `daytona`'s courses. The panorama repeats itself but for a sector or two (two
  laps of 8 sectors), so a view often fits both laps: when they draw the same sides the locator
  takes either, else the lap nearest to where the last clear frame had the sky (`SkySource`
  keeps that position; render-only). `make sky-check GAMES=fvipers` (coin-start, frames from
  1,500): found in 6,557 of 6,784 frames, a shift in 6,520 (2,648 without the lap rule),
  403,120 of 403,992 carried view columns (99.8%) equal the ROM's. 32:9 before and after
  (frames 2,800 to 5,200, the Western town): the clouds run on past both edges with no hard
  edge and no repeat; 4:3 and hashes unchanged. Stages 1-8 were not reached (a fight each):
  their records load but are *unconfirmed* in play.

- *Confirmed (by running it, `--aspect 32:9 --hud edges`, a coin-start run, the Western town stage):*
  **the seam is there.** The blue sky with clouds is plane B's map 2, scrolled, not 3D. In wide views
  the clouds stop at the 4:3 frame's edge on one side at times (empty blue beyond: columns the game
  has not streamed yet), and the sky repeats the 512-pixel map elsewhere.
- *Confirmed (by watching writes to `0x1004000`-`0x1006000`):* the map is 64 columns by 64 rows, the sky
  in rows 0 on (32 rows on this stage); the streamer writes **two columns at a time** (the changed
  columns come in pairs: 20-21, 22-23, ...) as the scroll moves, through the routine at
  `0x29B50`-`0x29BA0` (its store at `0x29B8C`: one 32-bit word, a column pair, a row), called from
  `0x298C8` and `0x29AC0`.
- *Confirmed (by reading the code and watching the buffer):* the source is a **work RAM buffer** at
  `0x579000`, 18 sectors wide (576 columns, row stride `0x480` bytes), filled once at the start of a
  stage by the routine at `0x29728` (its copy at `0x297AC`-`0x297E8`). The streamer takes pair `g2`
  (`g2 & 0xFF`, columns `2 * g2`) into map pair `g2 & 31`, so map column `c` holds panorama column `P`
  with `P mod 64 = c`: a window onto a **panorama of 16 sectors = 512 columns = 4,096 pixels round**
  (the buffer's last two sectors repeat the first two, for the wrap).
- *Confirmed (by reading the code and the tables):* **the source is plain data in ROM, entries copied
  unchanged (no tile base, no mask).** The stage byte at `0x500064` selects a 32-byte record at
  `0x6CE3600 + 32 * stage` (the high bank, `0x6000000`; stages 0-15, several sharing one record); its word
  at `+0x14` points to a list: two 16-bit values (scroll constants stored at `0x503040`/`0x50303E`),
  then 18 32-bit **sector ids**; each id's sector pointer is the word at `0x6450300 + 4 * id`. A sector
  is Daytona's: a flag word (`0x18000`), **rows at +4, row stride 32 at +8, entries from +12**,
  row-major, 32 columns. Rows by stage: 32 (stage 0, the Western stage: sectors in
  `0x2A79FF0`-`0x2A7E050`, `0x80C` bytes each), 33 (1), 39 (2), 26 (3, 9), 43 (4), 32 (5), 44 (6, 7, 10,
  14), 47 (8). The first 16 ids are the panorama; ids 8-15 repeat ids 0-7 except for a variant sector
  or two (stage 0's sector 1 is `0x2A7C020` in the first lap and `0x2A7B814` in the second), so the
  panorama is 4,096 pixels, not 2,048.
- *Confirmed (by running it, stage 0, frames 2,050-3,500, a map dump every frame, checked every 100-150):*
  **every one of the map's 64 columns equals the ROM's column `c + 64k`** for some k (two neighbouring
  laps of the panorama round the scroll) in every frame checked (100%, rows 0-31). Stages 1-8 were not
  reached (a fight each); their records are *unconfirmed*, though none of their panoramas matches
  stage 0's map.
- **Fit with `SkySpec` (now done, above): nearly as is.** Same sector layout (+4 rows, +8 stride 32, entries from +12), the
  64-column wrap, map 2. Different:
  1. **16 sectors** (`sectors: 16`), not 8 (512 is still a multiple of 64);
  2. **`first_row` 0**, and **rows vary by stage** (26-47; the reader already takes the rows from the
     sector header and wants equal heights);
  3. the slots: a **two-step indirection**. A stage record (`0x6CE3600 + 32 * stage`, `+0x14` to a list:
     4 bytes, then the sector ids) and an id table (`0x6450300 + 4 * id`), instead of "a word pointing
     at a structure with 8 sector pointers at +8". Either a SkySpec field for the id table and the list
     offset, or the manifest lists each stage's 16 sector pointers directly (the data says which);
  4. **high-bank addresses**: the stage records and the id table lie in the `0x6000000` bank
     (`MainDataHigh`), which `SkySource::from_rom` does not read (it takes the main data ROM from
     `0x2000000`); the sectors themselves are in the main data ROM.
  No tile base or mask is needed.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6205 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 19,948,488 polygon records, the flat luma recomputed from the side channel is the stream's for 19,948,391 (100.00%), one level off for 97 and further off for 0 (the SHARC rounds toward zero).
- specular on in 72.27% of object blocks, 64.17% of polygons lit with a specular term; normals computed from the vertices in 29.63% of blocks; zero (unlit) normals on 9.20% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): 61% of the textured polygons shown have a specular term (scales 255 and 144, squared one to three times), 29% of the textured pixels; it brightens 4.8% of the textured pixels by a level or more and 3.6% by 4 or more, 38 levels on average, up to 187: the fighters' bodies, armour and clothes; the arena shows none.
- models drawn from polygon RAM in 9,450 blocks (179,550 polygons, 1.90% of blocks); no direct data.
- the light vector changes within a frame in 109 of 6205 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.968 (range 0.968-0.968); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 496,220 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `fvipers`, and why:
Temporal at full size; smooth shading on (the fighters are clearly better
in the review pictures); no depth buffer (18 of 21 frames differ by a few
pixels and "can't tell which is right", above); smooth motion; run-ahead 1.

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x118DC-0x118E7` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls a byte at `0x500000` (`ldob`) in work RAM, branching
  back while it equals the value it had before the loop. Nothing in the
  loop writes it, so something else must (an interrupt handler,
  *unconfirmed*: the writer was not traced), and between interrupts
  every pass is the same.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 60.3%
  of its instructions through it, and the state hash is unchanged.

- Colour tables (issue #3; unconfirmed on hardware): the polygon tables are a ramp from a floor
  of 63.5 in R, 59 in G and 54 in B (`p + 0.2246 c l`), the tile column the same line as `vf2`'s;
  reModel takes the 3D floor off by default (`--table-black off` for the tables as they are;
  `docs/hw/model2.md` §6.1).

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC5-16 and RAM IC18, 19, 79-98, 150 all GOOD.

## Difficulty and the cabinet's use

*Confirmed (by running the game, 2026-12-27).* The test menu's DIFFICULTY does
not alone decide how hard the computer fights. The game keeps an activity index,
0 to 7, and picks the level it fights at from a table by setting and index
(level 0 has the energies of Easy, 3 those of Hardest):

| Setting | Level at index 0 to 7 |
|---|---|
| Easy | 0 0 0 0 0 0 0 0 |
| Normal | 0 0 0 0 1 1 1 1 |
| Hard | 0 0 1 1 2 2 2 2 |
| Hardest | 0 0 2 2 3 3 3 3 |

The index is saved in backup SRAM: the byte at `0x3000`, shifted right by 5. It
rises with a count of frames spent in a game state that has not been identified.
The reference records hold 0 there, so on a fresh cabinet all four settings play
the same. With that byte set to `0xFF` they play differently.

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **the settings are in the backup SRAM (`0x1D00000`, block `0x3300`), and the EEPROM stays blank** (0 words programmed in the whole pass). GAME ASSIGNMENT (seventh row from EXIT) DIFFICULTY HARD and COIN ASSIGNMENT's (eighth) COIN/CREDIT SETTING # 2 each wrote a few bytes of `0x3302`-`0x3354` as the value changed, and survived a restart that loaded only the saved SRAM. The title is in `kept.rs` (`sram.bin`): right. Confirmed here for this game, which `docs/play.md` had as inferred.
- *Confirmed (by running it):* other SRAM writes: a counter byte at `0x3318` that changes every frame in attract (carry into `0x3319`), and a 3-byte bookkeeping-like write (`0x3000`-`0x3319`) when a credit is taken or a game starts. Not run to a game over.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/fvipers.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the byte at work RAM `0x50c111`: 1 from the first frame of each round's fight (1686 of the coin-start tour, Grace against Bahn) through the decided moment, 0 from the replay on (3468), in the round intros, the character select, the winner and continue screens and in attract, including the attract demo fight; 2 for a frame now and then mid-fight (3710 of an idle-P1 tour, `coin1@1100-1104,start@1250-1254,punch@1400-1404`, the CPU hitting P1), so the gate is `ge 1` (Virtua Fighter 2's byte of the same kind reads other non-zero values for a frame now and then; none was seen here). Only the values 0, 1 and 2 were seen. Read frame by frame at each opening (1686, 3859, 5878 of coin-start; 5007, 9296 of a mash tour; 3707 of idle-P1): both healths already read 220, refilled while the gate was shut, and the rounds won the match's own, so nothing left over from attract or the last match shows. It is also shut for about 70 frames mid-round (6604 to 6672 of coin-start): the pictures show a close-up with pieces flying, the HUD hidden and the elapsed counter held at 1'00"40 (*unconfirmed*: an armour break, as it looks); it reopens with the health where it was.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** `0x510dac` (player 1) and `0x512dac` (player 2, one player slot of `0x2000` on), 220 (`0xdc`) full at each round's start and 0 at a knock-out. Read against the bars' green pixels in rendered frames: P1 124 at frame 2000 of coin-start with the bar 56% full, 91 at 2650 of idle-P1 (41%), 115 at 2650 of the mash tour (`coin1@1100-1104,start@1250-1254,punch@1400-99999/8,kick@1404-99999/8`, 52%); P2 120 at 2300 of coin-start (56%), 0 at the knock-out from 3336.
- *Confirmed (by running it, 2026-12-22), now in the table:* **rounds won** `0x50004f` (player 1) and `0x500051` (player 2), as in `vf2`, 2 to win the default match, back to 0 for the next opponent while the gate is shut (4676 of mash). Mash, where P1 wins 2-0 and goes on to the next stage: P1's goes 0 to 1 at frame 2723 and 1 to 2 at 4071; the picture at 3300 shows one medal lit under P1's bar. Idle-P1, where the CPU wins 2-0: P2's goes 0 to 1 at 3187 and 1 to 2 at 4855, then the continue screen; the picture at 3750 shows one medal lit under P2's bar and none under P1's. `event.round_win.pN` comes from these; every rise seen (2723, 4071, 6315, 8354 of mash; 3187, 4855 of idle-P1; 3339, 5358, 7774 of coin-start) was read frame by frame with the gate 1 on every frame either side.
- *Unconfirmed:* a per-player play gate (`game.playing.p1`/`.p2`) for a two-player match (only one credit was run); a round decided on time (none was run, so whether the rounds won rise inside the gate there is untested); the match length at other settings (the byte at `0x500052` holds 2 throughout and may be the rounds to win, not checked); a second human player's slots (only the CPU opponent was read); what the words at `0x515cc4`/`0x515cc6` are (they follow the two healths a frame or so behind).
- *Confirmed, not in the table:* the phase byte at `0x500030`, at the same address as `vf2`'s: 9 while a fight runs, then `0xa`, `0xc`, `0xd` (or `0xb`, `0xd`) as a round is decided (3336 to 3339 of coin-start), `0xe`/`0xf` replay, `0x11` winner, `0x14`/`0x15` continue, `0x16`/`0x17` the mid-round close-up above, 0 to 8 in attract and the intros. Unlike `vf2`, the attract demo fight runs in phases `0xa` to `0xd` (11180 to 13148 of coin-start, the picture at 12000 showing the fight with CREDIT 0 and the AM2 logo), so `ge 9 le 0xd` here would light the surround in attract; `0x50c111` is 0 there.
