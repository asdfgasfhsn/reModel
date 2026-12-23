# `waverunr`

## What's known about `waverunr`

Fifth game, 2C: a ride-on personal watercraft cabinet, SCSP sound only.

- *Confirmed:* one program pair, `epr-19282a.15`/`epr-19283a.16` (`.15`
  low half: the i960 fault strings read in order). Boot record: PRCB
  `0xB0`, first IP `0x5F0`, interrupt table `0x44C70`, system-procedure
  table `0x1C0`. `epr-19284.31` is CRX_drv Ver3.2.7 (96 9/10).
- *Confirmed (from the code):* main data is `.11/.12` at `0x2000000` and
  `.9/.10` at `0x2800000` (8 MB slots, as in `stcc`): the course tables
  at program `0x8E1B0` point into `0x2C00000-0x2C1FFFF`, and the record
  chains there (a count, that many 32-byte records, until a zero count)
  parse 4 MB into `.9/.10` and nowhere else.
- *Confirmed (from the code):* `.7/.8` (1 MB) is read through a window at
  **`0x06000000`**, the same second data bank as `segawski`'s. The tables at
  program `0x90940` point into `0x6480000-0x64EFFFF`; the pair is blank
  below `0x80000` and holds data at `0x80000-0xEFFFF`, and the same record
  chains parse there with the pair repeating in an 8 MB slot from
  `0x6000000` (as `stcc`'s 1 MB pairs do in theirs). Without it the game
  read nothing there (unmapped) and still ran. reModel calls these chips
  `Role::MainDataHigh`. *Unconfirmed:* how the board decodes the rest of
  `0x04000000-0x07FFFFFF`; nothing else there was read in our runs.
- *Unconfirmed:* the polygon pairs are `.17/.21`, `.18/.22` and the 1 MB
  `.19/.23`; textures `.27/.25` and the 1 MB `.28/.26`; copro data the
  1 MB `.29/.30`. Roles and slot order follow the other 2C sets; the game
  draws correctly with them, but byte order within the 1 MB pairs is by
  analogy only.
- *Confirmed (from the code):* the game copies routines from program ROM
  `0xC0000-0xC7FFF` to work RAM `0x210000` and runs them there (calls to
  `0x217090`, `0x21E1F0`, ...). The recompiler leaves them to the
  interpreter.
- *Confirmed (from the code):* the cabinet board (the body's air
  compressor, valves and motion; boot messages "now cabinet initialize",
  "compressor starting", "marine jet home position", ...) is optional. At
  boot the game reads its status byte from `0x1C00006` and switches on
  `0xC6-0xCF`, `0xE0`, `0xE1`; `0xFF` (nothing attached) skips the whole
  sequence and marks the board absent. With the board absent the input
  test shows "SAFETY SENSOR ERROR" and "EMERGENCY" isn't checked (with a
  board, they'd be `0x1C00006` bits 4 and 6). Nothing is modelled.
  The game writes `0x1C00008` all the same, every bit inverted: commands
  for the cabinet's valves (its output test names PITCH and ROLL), among
  them hits and landings, which the controller rumble plays
  (`docs/force-feedback.md`, section 7.5). *Unconfirmed:* what each does
  to a real cabinet.
- *Confirmed (by running it):* no link reads in a default-settings run
  (two writes to `0x1A14000`). The program has a "net check command"
  string; whether a link setting exists is unconfirmed.
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bit 0 coin (three coins a credit by default), 2 test, 3
  service, 6 start, 7 view (the camera seemed to move closer once;
  unconfirmed). Analog channels: 0 handlebar (0x30 steers left, 0xD0
  right; it also moves the course selection), 2 throttle lever (0xFF
  released, 0x00 fully open, about 100 km/h; it also confirms the
  course), 1 the body's roll and 3 its pitch. The handlebar, roll and
  throttle go through calibration tables built from the test menu's
  settings (`0x45668` on). Pitch is read only by the test menus. Roll is
  read in play (a lean more than `0x20` from centre sets a state in the
  craft's physics), but scripted runs leaning both ways showed no
  effect. *Unconfirmed:* what roll does.
- *Confirmed (by running it):* `make capture GAME=waverunr` (coin-start:
  three coins, start, the throttle to pick the first course and held
  open) races the beginner course through a checkpoint until time runs
  out and "GAME OVER". `make sound GAME=waverunr` plays the run's sound
  commands on all 32 SCSP slots, about -30 dBFS through the race. `make
  state-check GAME=waverunr` round-trips, `make lockstep GAME=waverunr`
  runs 300M instructions identical, and a coin-start run of 600M
  instructions gives the same state hash (`97d498bed77503a6`, with an
  `eeprom.bin` from an earlier run) recompiled and interpreted.
- *Confirmed (from the raster stream):* under the rock arch on the
  beginner course the game draws its shadow as one flat dark-blue polygon
  (palette colour 5-bit (0, 0, 6), full luma) over the water and behind
  the craft, with texture header bit 15, the checker (screen-door) flag,
  set. Both renderers applied the checker only to textured polygons, so
  the shadow came out solid and the water flat dark blue; it now drops
  every other pixel and the water shows through. *Unconfirmed:* how it
  looks on the hardware's display (a half-tone, or blended by the
  monitor).
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* the handlebar (frames 3507 and
  3907 of a coin-start run) shows in the first frame that reads it: input
  lag 0.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 15 of 21 frames differ, by up to 1.1%. The 2026-11-10 rules
  helped: a distant banner's lettering and a tree's branches under its
  foliage, which the depth buffer had covered, draw in the game's order
  again. Can't tell: on a cliff-hugging stretch (frame 3300) a tree on the
  cliff top is hidden by the cliff face, which is 3.3x nearer there; the
  rider's body parts move by a few pixels (1.5-2% of 1/z).

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6067 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 17,257,546 polygon records, the flat luma recomputed from the side channel is the stream's for 17,257,546 (100.00%), one level off for 0 and further off for 0.
- no specular lighting; normals computed from the vertices in 92.04% of blocks; zero (unlit) normals on 0.00% of polygons.
- models drawn from polygon RAM in 37,069 blocks (2,224,140 polygons, 7.77% of blocks); 37,973 blocks of direct data (7.96%).
- one light vector per frame; a lighting entry's values change between objects in 103 frames (206 polygons).
- True focal length over the window width: median 0.602 (range 0.000-0.886); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 477,012 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `waverunr`, and why:
Temporal at full size; no depth buffer (a tree on a cliff top is hidden
by the cliff face, which is 3.3x nearer: can't tell, above) and no smooth
shading (no pictures recorded as better); smooth motion; run-ahead 0
(input lag 0).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x353C4-0x353D7` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 71.9%
  of its instructions through it, and the state hash is unchanged.

## Link play (survey)

- *Confirmed (by running it):* GAME ASSIGNMENTS has **NETWORK TYPE** (STAND ALONE, MASTER, SLAVE) and **CABINET ID**.
  Found by driving the test menu with scripted input (`test@1300-1330` held to open it, `service@A-B/20` to step the cursor, `test@F` to select or change a value) and diffing the `eeprom.bin` of runs that changed the value, the menu left through EXIT so the game saved it. The EEPROM record is `motoraid`'s `S32A` kind with the same offsets: NETWORK TYPE byte `0x1E`
  (copy `0x42`; 0 / 1 / 2), CABINET ID byte `0x1F` (copy `0x43`, 0-based; one press gave 2).
- *Confirmed (by running it):* NETWORK TYPE MASTER with a board fitted gives `srallyc`'s start, then a read of
  `0x1A14002` every frame. See `docs/hw/link-board.md` section 14.
- *Confirmed (by running it):* two machines with the game's own MASTER / SLAVE (CABINET ID 1 / 2) images link in `link-run` (the HUD shows 1st/2 and 2nd/2 under the position). `docs/hw/link-board.md` section 14.5.
- *Confirmed (by running it):* **FREE PLAY** is COIN ASSIGNMENTS' COIN/CREDIT SETTING #27 as in `motoraid`: the eighth row from EXIT, the setting starts at #17
  (3 coins 1 credit), **6 presses of the test button** (one frame each, 40 frames apart) reach it. The saved record differs from the default in byte `0x10`
  `0x10` to `0x1A`, byte `0x11` `0x03` to `0x01`, byte `0x15` `0x00` to `0x01`, the counter and the checksum. In `romset::LinkPlay::free_play`.
- *Built:* `romset::LinkPlay` as `indy500`'s (`docs/hw/eeprom-records.md`: the same routine and start value, 36-byte records), with free play. Two and four
  machines link in `link-run` and race (the link pair's 1st/4 to 4th/4 with four), in the split-screen player and over the network
  (`make link-net-test GAMES=waverunr`, `link-free-play-test`, `link-record-test`). Not played by hand.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the map's two markers are at
depth 0.1 and the rev needle at 0.5, in window 2 with the scene. The map and
the dial are tiles, and they move with them.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* TIME IS UP is one line and stays in one place.
The transition after the course select is made of tiles with artwork at the edges and
still covers only the middle. (`--aspect 21:9 --hud edges`; `docs/play.md` has the
rules.)

## Wide views: the sky

- *Done (`widen_base`, `crates/model2/src/video.rs`; no per-game data):* when plane B's vscroll
  register selects the left/right split (bits 13-14 = 2 or 3), the extended pixels choose their
  map by the ring rule (`u = x - h`; `floor(u / 512)` odd is the left-of-split map, even the
  right one, swapped by hscroll bit 9; `x = u mod 512`), so the sides continue into the other
  map. The 4:3 frame is the same pixels (its own pixels follow the same rule; a unit test checks
  both). 32:9 before and after (Beginner course, frames 3,000 and 3,600): the hard seam about
  270 pixels left of the frame and the block of other art on the right are gone and the cloud
  sky runs across. The rule is not per game: it applies to every game whose plane B is a split
  pair with 3D on screen. Over 26 games' 32:9 pictures (coin-start, frame 1,500 and the run's
  end, before and after the change) only `motoraid` changed (its red sky now runs on across
  both sides instead of ending in a hard edge); `skisuprg` and the others did not, at those
  frames.


Investigated 2026-12 (phase 1 of the wide-view sky work; findings only, no
code kept). Compare `docs/games/daytona.md`, "Wide views: the sky seam".

- *Confirmed (by running it, `--aspect fit`/32:9, 5120x1440 and 2560x720, the
  Beginner course frames 2400-3900 with the handlebar turned both ways):*
  **wide views show a hard sky seam and a repeat.** The cloud sky is
  not 3D: it is plane B's tile map. A vertical edge sits about 270 game
  pixels left of the 4:3 frame (a different cloud image on each side) and a
  rectangular block of other art on the right. Seen in every frame of the
  Beginner course; the same renderer path would do it on every course.
- *Confirmed (by running it):* **plane B is a 1024-pixel ring of two maps,
  not one 512-pixel map.** In a race the registers are map 2 (vscroll
  register `0x100A010`, bits 13-14 = 2: a left/right split, vscroll low bits
  the vertical scroll; hscroll register `0x100A004` low 9 bits = the split
  column, bit 9 = which map is on the left). The 4:3 frame is drawn by
  `map_for`/`locate_cell`: left of the split column map 2 at map x =
  `x - h + 512`, right of it map 3 at `x - h`. Maps 2 and 3 (`0x1004000`,
  `0x1006000`; 64 x 64 entries each) are two halves of one 1024 x 512 sky:
  the whole 1024 columns are the panorama. `widen_base` picks the map once
  per row at the frame's edge pixel and wraps inside that one map (512), so
  beyond the 4:3 frame it repeats the near map instead of continuing into the
  other: that is the seam (at the map boundary, `x - h = 0` or `-512`) and
  the repeat.
- *Confirmed (by running it, a write watch on `0x1004000-0x1007FFF` over a
  coin-start race, frames 0-4,300, on the JIT):* **nothing streams the sky.**
  Maps 2 and 3 are written only while the course loads (67,254 halfword/word
  writes in all, by i960 code at `0x216DD4` (clear, 4,096 entries a call),
  `0x217BB4` (fill/copy), `0x217C18`, `0x217CC4` and `0x8E174` (a 1,984-entry
  copy at frame 1254 into `0x1004900`)); the last write is frame 1,584 on the
  first course, 1,584 on the middle one and 1,601 on the Advanced one,
  before the race starts (about frame 1,640). During the race the maps are
  untouched while the scroll moves. So no ROM panorama is needed: the maps
  already hold the whole 1024-pixel sky. *Unconfirmed:* where the art is
  copied from (the writers above were not followed to a ROM address).
- *Confirmed (by running it, a throwaway change, reverted):* **treating the
  split as a 1024-pixel ring in `widen_base` removes the seam.** For an
  extended pixel `u = x - h` (x relative to the frame's left edge, negative
  or past 496 in the sides), the map is the left-of-split one if
  `floor(u / 512)` is odd and the right-of-split one if even (swapped when
  hscroll bit 9 is clear), map x = `u mod 512`. At 32:9 on the Beginner
  course (frames 2400-3900), the middle course and the Advanced (stadium)
  course (frames 1800-3300) the clouds continue across the 4:3 edge on both
  sides with no seam, and the 4:3 picture is unchanged (the rule only
  applies outside it). Not checked numerically (junction column against its
  neighbours); the pictures are the evidence.
- *Fit with `SkySpec` (not used; done as above):* **it does not apply and needs no ROM source.**
  Needed instead, in `widen_base` (`crates/model2/src/video.rs`): when the
  plane's vscroll register selects the left/right split (bits 13-14 = 2),
  choose the map for each extended pixel by the ring rule above instead of
  the edge pixel's map. The vertical split (mode 1) has no sides problem.
  Per-game data: none (the rule follows the registers; it should be generic
  to every game whose plane B is a split pair, which Daytona's is not:
  mode 0 there). Fallback "remember columns seen" is not needed.
- Before-state crops (32:9, top band): `out/scratch/keep/waverunr-course0-before-3000.png`,
  `waverunr-course0-before-3900.png` (local, not committed).

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC7-16 and CPU board RAM all GOOD.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the test menu's settings are in the EEPROM.** GAME ASSIGNMENTS (GAME DIFFICULTY HARD, HANDICAP OFF; the page also has RACE MODE, ADVERTISE SOUND, COUNTRY, NETWORK TYPE and CABINET ID, the last two the link settings the player leaves alone) and COIN ASSIGNMENTS (COIN/CREDIT SETTING # 18) set and the menu left; a start with only `eeprom.bin` shows them as set. GAME ASSIGNMENTS is the 7th row from EXIT, COIN ASSIGNMENTS the 8th. No SRAM change with any setting. The player keeps only the EEPROM, which is enough.
- *Confirmed:* SRAM writes outside the menu: block `0x0000` only (31 bytes differ from frame 1250 after a 5500-frame run that included a race): a few bytes at a steady beat plus bursts of a dozen or so during play; counters or bookkeeping. *Unconfirmed:* what the bytes are; no race ended, no records seen.

## Rumble

- *Confirmed (from the code and by running it):* the contact flag is the byte `0x51E048`, what the craft is over the word `0x51DFF8` (-1 and 1 water, 2 sand and banks, 3 the wooden ramp). The commands, the levels and the runs are in `docs/force-feedback.md`, sections 6 and 7.5.
- To feel it soon: start a race and hold the throttle without steering. The barrier comes about 10 seconds into the race; the wooden ramp and its landing at about 48.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/waverunr.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it):* **the speed** is the float at work RAM `0x51df64`, units a frame: km/h is about v * 153.6 (within 1 of the digits at several frames of two runs); 0.66 (101 km/h) was the top seen (the table's maximum, 0.7, is that rounded up). **The clock** is the word `0x511fc0`, frames, HUD seconds = floor(v / 60), 0 at time up and outside a race.
- *Derived, not a flag the game keeps:* the play gate is the clock above 0 **and** the word `0x511e30` equal to 0, not the clock alone. The attract's demo race holds the clock at 1200 (from frame 1320 of a no-input run, the speed moving), so a clock-only gate was open through it: *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), the clock read 1200 at 2,869 of them and `0x511e30` read 3 at all of those, so the combined gate never opens. In a coin-start race with the throttle held (read every 10 frames to 9,000) the clock was above 0 at the 270 samples of the race (2459 at the start to 0 at time up, frames 1590 to 4290) and `0x511e30` read 0 at all of them. `0x511e30` was found by a search between the demo and a race of one run.
- *Unconfirmed:* the trick score word `0x50085a`; the position word `0x51205c` is confirmed (1 to 10) but not in the table yet.
