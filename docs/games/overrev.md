# `overrev`

## What's known about `overrev`

Sixth game, 2C, and the first not by Sega: Jaleco's, with its own sound
driver. A sit-down driving cabinet; no extra boards are needed.

- *Confirmed (from the code):* `overrev.zip` holds two program pairs.
  `epr-20124a.15`/`epr-20125a.16` is the 2C one: it carries the MB86235
  geometrizer and copro code the other 2C programs share (17 of 37 and 22
  of 128 32-byte windows of `topskatr`'s uploaded programs match, as for
  the other 2C sets), while `epr-19992b`/`19993b` (the 2B clone
  `overrevb`'s) matches none. Both have the same strings and "Sep 10 1997"
  build dates. Boot record: PRCB `0xB0`, first IP `0x690`, interrupt table
  `0x1690`, system-procedure table `0x1C0`.
- *Confirmed (from the code):* main data is `.11/.12` at `0x2000000` and
  `.9/.10` at `0x2800000`: of the 2,826 program words pointing into
  `0x2000000-0x2FFFFFF`, 92 land on filler (`0xCC`/`0xFF` runs) in that
  order and 434 the other way round. No copro data ROMs, no second data
  bank. *Unconfirmed:* textures `.27/.25` and polygons `.17/.21` follow
  `topskatr`'s order; the game draws correctly with them.
- *Confirmed (from the code):* every boot runs a network check ("CHECKING
  NETWORK NOW"), whatever the link setting, as a state machine copied to
  work RAM (from program `0x6D6A0`). It reads the communication board at
  `0x1A14000`: bit 0 set means no board. With no board and the link
  setting stand-alone (the default: the setting byte at `0x590D16` is 0,
  from the EEPROM) it then waits for bit 7 of `0x1A14002` to be set and
  goes on "STAND ALONE"; with no board and a linked setting it stops on
  "Nothing communication board!". With a board it writes 1 to `0x1A14000`,
  waits for bit 7 of `0x1A14002` to clear, and starts the link. reModel
  reads the board's registers as all ones (no board), which the game takes
  as a stand-alone cabinet; reading 0 (as before) left it waiting at "Link
  check." forever. *Unconfirmed:* that an empty slot reads as all ones on
  the real board (pull-ups); it's the reading the game's code expects.
- *Confirmed (by running it):* no drive board: `0x1C00006` is never read.
  The game writes the byte at `0x1C0000A` every frame: a steering force in bits 4-7 (level) and 1
  (side), the lamps in the rest (*confirmed from the code, then by running it*, 2026-12-23;
  docs/force-feedback.md, section 7.5).
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bit 0 coin (one coin a credit by default), 2 test, 3
  service, 6 start; port `0x1C00004` bit 0 view (cycles chase, cockpit and
  bumper cameras), 4 shift up, 5 shift down (they change gear with the
  manual gearbox). VIEW2 is listed but unused ("---"). Analog channels: 0
  wheel (0x30 steers left, 0xD0 right; it also moves the menu selection),
  1 gas and 2 brake, both 0xFF released and 0x00 fully down (the input
  test shows the raw value). A gas press (release to down) confirms each
  menu: mode, car, gearbox (AT or MT, chosen with the wheel).
- *Confirmed (from the code, then by running it):* the sound program
  `epr-20002.31` is Jaleco's own 68000 driver, not CRX_drv; it needs
  nothing beyond what Sega's drivers use (`docs/hw/sound.md` §6). The
  i960 sends the same 3-byte `A0 xx yy` messages over the link, and one
  `0xFF` at init, which restarts the driver as it does CRX_drv. Music is
  streamed PCM from the sample ROMs like the effects; there is no music
  board.
- *Confirmed (by running it):* `make capture GAME=overrev` (coin-start:
  one coin, start, the gas pedal to confirm challenge cup, the first car
  and AT, then held down) races the first course until time runs out.
  `make sound GAME=overrev` plays the run's commands on all 32 slots,
  about -37 dBFS RMS through the race with the music and engine. `make
  state-check GAME=overrev` round-trips, `make lockstep GAME=overrev` runs
  300M instructions identical, and a coin-start run of 600M instructions
  gives the same state hash (`d41686f041683f4c`, with an `eeprom.bin` from
  an earlier run) recompiled and interpreted.
- *Unconfirmed:* steering, braking and the AI cars' behaviour were only
  checked as far as a scripted run shows; the car stays last when
  nothing steers it.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* the wheel (frames 3507 and 3907
  of a coin-start run) shows in the first frame that reads it: input lag
  0.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 18 of 21 frames differ, by up to 0.46%. Right with it on:
  crossed tree cards intersect. Can't tell: glass walkways against the
  building faces (11-52% of 1/z, frame 5700). The 2026-11-10 tolerance put
  one banner back to the game's look: a sponsor banner 0.02% in front of
  the wall drawn after it is half covered, as with the buffer off (the
  build before showed it whole).

## Wide views: the rev counter's needle

*Confirmed (by running it, `--aspect 16:9` and `21:9`, `--hud edges`, a coin-start race with
the view button pressed at frames 3,000 and 3,600, and by dumping each frame's 3D windows):*
the needle is one polygon in a 3D window of its own, clipped to a 128 by 128 box over the
dial (x 354-482, y 264-392), and the window's number was 3 in every frame seen with a
2D dial, but window 2 (the car, in one view) comes and goes, so the number is not relied on. In the
cockpit view the dash is 3D (one 39-polygon window across the bottom) and there is no
2D dial or needle to move. The window of 24 polygons clipped to the top middle (144-352 by
0-112) is the course map, in the middle third, which stays put. Before, the dial moved to the
edge and the needle stayed at its 4:3 place, over the road. Two things were needed: the manifest
names `HUD_LONE_BOXED_POLY_WINDOWS`, every window after the first made of one polygon (the
existing `HUD_LONE_POLY_WINDOWS`, for `srallyc`, wants it to cover the whole screen, which
this one's clip does not), which then moves with the 2D element (the dial) holding its centre;
and the window's clip box moves with the polygon, or the needle is clipped away where it was
(a full-width clip is widened to the view as before, so `srallyc` and `topskatr` render
identically at 16:9 and 21:9). *Unconfirmed:* `overrevb` (the 2B clone) at a wide view, and
the other courses.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table, in the middle; the car
and gear selects are pages. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

Surveyed for the tile-sky seam (`docs/games/daytona.md`, "Wide views: the sky seam"): rendered at 32:9
(`--aspect fit --hud edges`) in play and the top half judged by eye. *Checked again with the maps:* in 6,900 frames of a coin-start run with the gas held (a tile-RAM capture every 60 frames) maps 2 and 3 were never written and no scroll register was set (only map 0, the HUD, changed): the run did not reach a scrolling plane B, so *no streamed sky seen*; a race was probably not reached (*unconfirmed*). *Earlier, unconfirmed:* no obvious seam seen. The race's cloud sky across a 32:9 view reads as continuous, though cloud shapes might repeat; the map and its writes were not looked at, so a streamed panorama is neither confirmed nor ruled out.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6077 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 12,002,343 polygon records, the flat luma recomputed from the side channel is the stream's for 12,002,343 (100.00%), one level off for 0 and further off for 0.
- no specular lighting; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 22.54% of polygons.
- no models drawn from polygon RAM; no direct data.
- the light vector changes within a frame in 4207 of 6077 frames (up to 3 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 1.442 (range 0.706-2.734); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 388,760 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `overrev`, and why:
Temporal at full size; the depth buffer on (the crossed tree cards
intersect, and the one banner traded off is half covered as with the buffer
off: above); no smooth shading (no pictures recorded either way); smooth
motion; run-ahead 0 (input lag 0).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x12C44-0x12C57` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 79.7%
  of its instructions through it, and the state hash is unchanged.

## Link play

- *Confirmed (by running it):* GAME ASSIGNMENTS MENU, FOUNDATIONAL SETTING has **LINK MAX** (NOT LINK, 2 LINKS, 3 LINKS,
  4 LINKS) and **LINK TYPE** (MASTER CarNo.1, SLAVE CarNo.2, CarNo.3, ...; the default is MASTER CarNo.1 with LINK MAX NOT LINK,
  so LINK MAX is what turns linking on). Found by driving the test menu with scripted input (`test@1300-1330` held to open it, `service@A-B/20` to step the cursor, `test@F` to select or change a value) and diffing the `eeprom.bin` of runs that changed the value, the menu left through EXIT so the game saved it. The EEPROM is the `S32A` kind (copies `0x34` apart at `0x08` and
  `0x3C`): LINK MAX byte `0x36` (copy `0x6A`; 0 to 3), LINK TYPE byte `0x35` (copy `0x69`; 0, 1, 2 seen). The checksum is the shifting sum
  of `docs/hw/eeprom-records.md` section 2 (start value `0xDEBDEB00`, 50 bytes after the checksum word), confirmed against the game's own default
  record.
- *Confirmed (by running it):* LINK MAX 2 LINKS with a board fitted: the start check at boot and after the menu is
  0 to `0x1A14000`/`0x1A14002`, a read of `0x1A14000`, 1 to `0x1A14000` (no write to `0x1A14002` as the default
  CarNo.1 master), then a read of `0x1A14002` every frame. Jaleco's set has no link board ROM. See `docs/hw/link-board.md` section 14.
- *Confirmed (by running it):* in `link-run` with the `0x380` layout (as `sgt24h`) two, three and four machines race in one field (LINK MAX set to the
  number of machines minus one, LINK TYPE the node's index; POSITION 3/6 to 5/6 with four). The master writes nothing to `0x1A14002`, so no node is
  flagged as master: the hub takes node 0, the one given LINK TYPE MASTER, as the master and does not warn
  (it did before: "not exactly one master"). `docs/hw/link-board.md` section 14.5.
- *Confirmed (by running it):* **FREE PLAY** is the last entry of COIN ASSIGNMENTS' COIN/CREDIT SETTING list (15 entries, the default `1 COIN 1 CREDIT`;
  the screen reads FREEPLAY). Test menu: COIN ASSIGNMENTS is the seventh row from EXIT, one service press to the setting's row,
  **14 presses of the test button** from the default (one frame each, 40 frames apart: a longer press repeats), then EXIT, EXIT. The saved
  record differs in byte `0x10` (0 to `0x0E`), byte `0x11` (0 to 1), the counter and the checksum. `LinkPlay::free_play`; `--free-play` starts a race from a start press.
- *Built:* `romset::LinkPlay` for 2 to 4 machines in `link-run`, split screen and `link-net`; `make link-record-test`,
  `link-free-play-test` and `link-net-test GAMES=overrev`. Not played by hand.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM board IC8-16 (each shows its CRC) and RAM GOOD. `overrevb` the same.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the settings are in the EEPROM.** GAME ASSIGNMENTS is a sub-menu (FOUNDATIONAL SETTING, OPTIONAL GAME SETTING, EXIT; the cursor starts on the first row there, not on EXIT). OPTIONAL GAME SETTING's TIME DIFFICULTY (changed to 4) and GAME DIFFICULTY (HARD), and COIN ASSIGNMENTS' COIN/CREDIT SETTING # 2 (the attract screen then says 1 COIN TO 2 PLAY) set and the menu left; a start with only `eeprom.bin` shows them as set. FOUNDATIONAL SETTING (the link settings) was not touched. No SRAM change with any setting. The player keeps only the EEPROM, which is enough.
- *Confirmed:* SRAM writes outside the menu: block `0x0000` and, in play, block `0x1000` (20 bytes differ from frame 1250 after 5500 frames with a race): counters or bookkeeping. *Unconfirmed:* what the bytes are; no game over reached, no records seen.

## Contacts (for the rumble)

The player's car record is at `0x595A40` (car 0, `0x2BC` bytes a car). *Confirmed (code read in RAM, and by running it):*

- **Any blow** sets bit 1 of the byte at `0x595A45` for one frame: a wall (`0x503C80`) or another car (`0x501FD4`,
  looked at in pictures: into the back of one, 187 to 126 km/h, and three times into a rear corner at an angle,
  such as 192 to 157 km/h).
- **Walls** also set `0x595A96`, the frames the car shakes, from the angle of the hit and the speed: 6 to 24 seen (over 13 in
  slow hits too, so the count does not follow the speed alone),
  counted down to 0. A wall takes a quarter of the speed whatever its size. A car sets no shake.
- `0x595A94` is set to 30 with the hit's sound (one of four by speed) and counts down; a car makes no new sound before 0.
- *Correction (2026-12-24):* the demos do hit things, the first at frame 10,797 of a run with no input, and the rumble played it. The byte
  `0x595CA5` tells them from a race: 1 from the start of a race (2316 of `coin-start`) until the car stops rolling after time runs out
  (7263, the clock at 0 since 6036), 0 in the demos and menus (*confirmed* by running it, 30,000 frames of attract; `overrevb` the same).
- *Correction (2027-01-01, confirmed by running it):* `0x595CA5` stays 0 in Time Attack, for the whole run
  (`coin-start` with `wheel=0xd0@1380-1400` picks it), so it had no rumble and no wheel force. The clock `0x595CE0` runs there as
  in a race, and is 0 in the demos, so either of the two now says that the player drives.
- In 8,000 frames of the attract loop there was no shake and no sound; the byte at `0x595A45` does take the value 4, with the clock
  `0x595CE0` at 0. The clock is also 0 while the car rolls on after time runs out, and it still hits walls then.
- *Unconfirmed:* a car door to door (not reached in a run). `overrevb` has both values at the same
  addresses (one run each, the same three hits).

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/overrev.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, coin-start, first course, 2026-12-22):* **the speed** is the float at work RAM `0x595AB8`, metres a second: the km/h drawn is floor(v * 3.6), equal at several frames of two cars; 49.2 (177 km/h) was the top seen (the table's maximum, 55, is that rounded up). The gear is the byte at `0x595A5C`, not in the table.
- *Confirmed (by running it):* **the clock** is the byte `0x595CE0`, the seconds the TIME digits show: 62 at the start (frame 2100), 51 at 3000, 34 at 4000, 18 at 5000, 9 at 5500, 6 at 5700, 3 at 5900, 1 at 6000 and 0 at 6100, each equal to the picture. The digits are yellow at 11 and 10 (frames 5400 to 5480) and red from 9 (5500): `game.time_low` is the byte under 10 (an earlier note here said red from about 6 s; the pictures say 9). The table's `game.time_left` is 0 to 62, the start value on the one course read.
- *Derived, not a flag the game keeps:* **the play gate** is that byte above 0. It reads 0 at the credit and course screens, in the attract loop and in all four demo races of a 16000-frame run (frames 6200 to 15900, where the speed word reads up to 55 m/s: the demo moves the same words), and after time up. No cleaner play flag was looked for.
- *Left out, unconfirmed:* **the position**: the HUD's place digit draws as a garbled glyph here (a possible renderer fault; "?/8", a field of 8), so it cannot be read against the picture. The candidates `0x59634A` and `0x59634E` read 17160 at every sample of the race, so they are not it. Lap and the lamps were not looked at.
