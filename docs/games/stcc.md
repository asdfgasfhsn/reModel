# `stcc`

## What's known about `stcc`

Third 2C game: the first with a DSB1 music board, a wheel and a gearbox.

- *Confirmed:* the set's three program pairs (`epr-19272a/19273a`,
  `epr-19272b/19273b`, `epr-19570/19571`) are revisions of the same program;
  the manifest uses `epr-19570.15`/`epr-19571.16` (`.15` low half), the one
  with the most added. Boot record: PRCB `0xB0`, first IP `0xD00`, interrupt
  table `0x689E0`, system-procedure table `0x1C0`.
- *Confirmed:* ROM banks are 8 MB slots and a pair smaller than its slot
  repeats through it. Main data `.11/.12` (8 MB) is at `0x2000000` and the
  1 MB `.9/.10` pair at `0x2800000`, but the game reads it at `0x2C4B210`
  ("Not CGM Data" until it mirrors; a CGM header sits at `0x4B210` of the
  pair). The 1 MB second polygon pair `.18/.22` is likewise read 4 MB into
  the second polygon slot (a model in the same format as the first pair's
  starts there), and the 1 MB second texture pair `.28/.26` at the start of
  the second texture slot. Byte order within each pair is confirmed by
  strings and headers, except `.28/.26` (low half `.28` by analogy with
  `.27/.25`; unconfirmed). Copro data `.29/.30` is 4 MB, repeated through
  its 8 MB window (unconfirmed whether the program reads past 4 MB).
- *Confirmed:* `epr-19274.31` is CRX_drv Ver3.2.5 (96 8/1); `make sound
  GAME=stcc` plays a run's commands, and the 68000 never touches anything
  outside the sound board.
- *Confirmed (from the code and by running it):* the geometrizer list uses
  **jump words**: the game builds each frame's list in pieces (buffer RAM
  `0x00000`/`0x10000` banks, pieces at `+0x4000`, `+0xC000`, ...) and links
  them with command-port writes with bit 31 set (`0x80004000`: continue at
  `0x4000`). The geometrizer program has no jump handling, so the list DMA
  must follow them. Data words with bit 31 set (negative floats) are not
  jumps, and the game also overwrites old jump words directly (the copro
  stores matrices into the list), so reModel follows only jump words written
  through the command port and not stored over by the copro since
  (`fvipers` patches jumps in with the i960, which they survive; Model 2B
  above). *How the hardware tells them apart is unconfirmed.* Without this the
  geometrizer stops at its command-check error on the first linked list
  and no 3D is drawn.
- *Confirmed (from the code):* the wheel board is commanded like
  `skisuprg`'s drive board (reply read from `0x1C00006`, then a command
  written to `0x1C00008`, every frame), but the game only stores the reply
  and never reads it back: no handshake, no fault check, and it runs the
  same with nothing attached. Commands seen: `0x00` through boot, `0x98`,
  `0x30` (attract, menus), `0x34` (select screens), `0x38` (racing), and
  `0x5x`/`0x6x` while racing with steering and collisions. What they
  mean (a signed force from the front tyres; `0x3n` is centring): docs/force-feedback.md,
  section 7.3. The model (`Drive::Wheel`)
  replies `0xFF` and keeps the last commands.
- *Confirmed (from the code):* the link is decided by the settings: the
  network check runs only if the "LINK TYPE" setting isn't stand-alone
  (the default). It then reads the link board at `0x1A14000`, bit 0 set
  meaning "NO COMMUNICATION BOARD". Nothing needs answering for a single
  cabinet.
- *Confirmed (from the code):* the DSB1 needs nothing for the game to run.
  The i960 never reads the sound link's receive register, and its link
  bytes reach the sound board as in `topskatr`. The Z80 program
  (`epr-19275.2s`, "MPEG SOUND DRIVER Z80 VERSION 0.26 - 96/08/29") takes
  each byte in its interrupt handler (mode 1, `0x38`) from UART data port
  `0xF0`, waits for bit 0 of status port `0xF1` (transmitter ready),
  echoes the byte out of `0xF0`, and stores it in a 4 KB ring at
  `0x8000-0x8FFF` (write pointer at `0x9002`). So the DSB1 takes the same
  link bytes as the sound board and needs no reply path.
- *Confirmed (from the Z80 program, then by running it):* the DSB1 plays
  the music (`docs/hw/dsb1.md`). ROM `0000-7FFF` (8 KB used), RAM
  `8000-FFFF`, no banking. The decoder sits on ports `E0` (play mode: 0
  stop, 2 play and continue into the next queued segment, 1 play to the
  end), `E2-E4` start (read back: current address), `E5-E7` end (the
  last byte; confirmed by all 23 segments ending one frame short of
  end + 1), `E8` attenuation (`00` loud to `7F` silent). Channel 15
  commands: `AF 6F n` plays track `n` (0 stops), `AF 01 v` scales later
  volumes, `AF 02 v` sets the volume, `AF 03 r` fades out. The 17 tracks
  are lists of segments (start and end in the 8 MB MPEG space) that the
  program queues one ahead while the decoder plays. A coin-start session
  plays track 1, then track 11 looping until the race's fade-out.
  *Unconfirmed:* the Z80 clock (4 MHz used; it sets only the fade speed),
  the attenuation curve (linear used), and what ports `E9`, `EB` and `E8`
  values above `7F` set (ignored).
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bits 0/1 coins (one coin a credit by default), 2 test, 3
  service, 6 start; port `0x1C00004` bit 0 view 1 (zoom in), bit 1 view 2
  (zoom out), bits 4/5 shift up/down; analog channel 0 the
  wheel (0x30 steers left, 0xD0 right), 1 gas and 2 brake (0x00 released,
  0xFF down). The gas pedal also confirms on the menus and the wheel moves
  the selection. Holding the brake while confirming the car picks the
  manual gearbox (MT), which the shift buttons then step through (1-4 and
  back in a scripted run).
- *Confirmed (by running it, `make run` snapshots of the qualifying lap,
  2026-12-23):* the two view buttons step in and out between two views, as
  `indy500`'s do: the chase view it starts in, and one from the car. View 1
  goes in (a second press does nothing), view 2 comes back out (held 60
  frames). *Unconfirmed:* how short a press view 2 takes: a 13-frame one
  late in the lap did nothing. So the game has no "Next view".
- *Confirmed (by running it):* `make capture GAME=stcc` (coin-start)
  reaches the qualifying lap, where the car waits for gas; with gas held
  it laps, and the attract demos race in 3D. `make state-check GAME=stcc`
  round-trips, `make lockstep GAME=stcc` runs 300M instructions identical,
  and a coin-start run of 600M instructions gives the same state hash
  (`b42ea11201ac75c4`; `bbde4ebfb8d918d8` before the timers' counts were read a word higher, 2026-11-13, `docs/hw/peripherals.md`) recompiled and interpreted.
- *Unconfirmed:* `epr-18643a.7` (also in `sgt24h` and `von`) is Z80 code
  whose header names Sega part 837-10074; it belongs to another cabinet
  board, most likely the link board (see `docs/games/sgt24h.md`).
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* steering (frames 4507 and 4907,
  the gas held from 4100 of a coin-start run) shows a frame after the
  first that reads it: input lag 1.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 12 of 21 frames differ, by up to 0.08% of the pixels. Right
  with it on: the roof struts go behind a sign's pillar
  (they are 73-84% of 1/z behind it; the game draws them over it). Wrong
  with it on: the pennants in the grandstands stand in the crowd's flat
  card, 7.5% of 1/z behind it at the pixel probed, and lose their lower
  halves (the game shows them whole); no generic fix. The 2026-11-10 rules
  changed only edge pixels here.

## The hidden OMAKE course (2026-12-31)

A seventh course, a tunnel oval, that the game calls OMAKE. It is what
the second polygon pair `epr-19266.18`/`epr-19267.22` and the second
texture pair `epr-19269.28`/`epr-19268.26` hold: a run of it reads
286,484 bytes of the first and 119,372 of the second, and runs poked to
the six other courses read nothing from the texture pair. 617 records of
the model table (from program ROM `0x3B970`) use texture slot 2.

- *Confirmed (by running it):* **the input, on the car select screen.**
  Tap, one after the other: gear down, down, up, up, view 1, view 2,
  view 1, view 2, brake, accelerator. The course select screen then
  opens; one gear up wraps from NOVICE round to OMAKE, and start takes
  it. A button held across two steps resets the code. As a script:
  `coin-start,shiftdown@1350-1352,shiftdown@1360-1362,shiftup@1370-1372,shiftup@1380-1382,view1@1390-1392,view2@1400-1402,view1@1410-1412,view2@1420-1422,brake=0xff@1430-1432,gas=0xff@1440-1442,shiftup@1560-1562,start@1620-1624,gas=0xff@2000-99999`
- *Confirmed (from the program):* the code table is at `0x13104`, checked
  at `0x13130`; passing it clears the flag at `0x204348`. The course is
  the variable at `0x204460`: 0-2 NOVICE, INTERMEDIATE, EXPERT, 3-5 their
  SS versions, 6 OMAKE (names at `0x16C80`, a 12-byte entry per course at
  `0x588A0`).
- *Unconfirmed:* which of `.28` and `.26` is the even half, taken by
  analogy with the first pair (the pictures look right).

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6209 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 10,683,455 polygon records, the flat luma recomputed from the side channel is the stream's for 10,683,455 (100.00%), one level off for 0 and further off for 0.
- specular on in 100.00% of object blocks, 39.22% of polygons lit with a specular term; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 10.59% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): 43% of the textured polygons shown have a specular term (scales 255, 160, 96, 64, 32, squared twice), 62% of the textured pixels; it brightens 4.6% of the textured pixels by a level or more and 3.8% by 4 or more, 28 levels on average where it shows, up to 103. Nearly all of it is the cars' bodywork (the car ahead of the camera, the car select's car); the track and stands have the term but it adds nothing.
- no models drawn from polygon RAM; no direct data.
- the light vector changes within a frame in 2633 of 6209 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.806 (range 0.484-6.667); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 682,939 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `stcc`, and why:
Temporal at full size; smooth shading on (the cars are clearly better in
the review pictures); no depth buffer (it cuts the grandstand pennants in
half, above); smooth motion; run-ahead 1.

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x763D4-0x763EB` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `r4` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 74.6%
  of its instructions through it, and the state hash is unchanged.

## Link play

Two to seven machines of `stcc` race each other: `make link-run GAME=stcc NODES=7`, `make play GAME=stcc PLAYERS=4` (split screen, four
at most on one screen) and `link-net` over a network. Everything below is *confirmed (by running it)* unless marked; the board doc
(`docs/hw/link-board.md` section 16) and `docs/hw/eeprom-records.md` section 4 have the detail.

- **The setting**: GAME ASSIGNMENTS has **LINK TYPE** (the fifth row: STAND ALONE, CAR 1 to CAR 7). The EEPROM record starts `SEGASTCb` (`stcca` and
  `stccb`: `SEGASTCa`, four settings bytes shorter): a **checksum at `0x08`** (low byte first), a write counter at `0x0C`, the settings from `0x10`, LINK TYPE in
  **bits 5-7 of byte `0x10`** (`0x01` stand-alone, `0x21` CAR 1, `0x41` CAR 2, ... `0xE1` CAR 7; the low bits are other settings, COUNTRY among them).
  **The checksum is a CRC-16**, CCITT polynomial `0x1021` taken high bit first, start value `0xFFFF`, result complemented, over bytes `0x10`-`0x7F` of the
  128-byte image, stored low byte first (`srallyc`'s kind with another range). Found by running the game and trying the known algorithms over every range of a
  first-boot record, then confirmed against five records the game wrote (its defaults, CAR 1, CAR 3, CAR 7 and FREE PLAY).
- **The handshake** is `von`'s wording ("THIS IS MASTER SITE") on `srallyc`'s start: writes 0, 0 to `0x1A14000`/`0x1A14002`, reads `0x1A14000`, writes 1, waits for the hub's bit 7
  flip on `0x1A14002`, writes its ID to `0x1A10001` and `0x0E00` and `0x01C0` to `0x1A10012`/`0x1A10014` (*inferred*: the receive area's and a block's sizes), polls
  `0x1A10000`. It does not write `0x1A14002` as a master, so the hub warns and takes node 0.
- **The block** is `srallyc`'s geometry (`0x1C0` bytes at `0x2000`, the others' from `0x21C0`).
- **The race**: coin, start and the select screens' start presses on every machine: each qualifies alone (CAR 1 an Alfa Romeo, CAR 2 an AMG, ...), then
  Round 1 starts with every machine's car on the grid and on the road (POSITION n of 8). Run with 2, 4 and 7 machines.
- **Free play**: COIN ASSIGNMENTS has one row, COIN/CREDIT SETTING; #27 is FREE PLAY (26 presses from #1); the game's save changes the word at `0x18`-`0x19`
  (`02 00` -> `8A 06`).
- **The clones** `stcca` and `stccb` have their own `LinkPlay` entries (`VariantLink::Own`: the record differs, the checksum rule and the link are the same).
- **Checks**: `make link-net-test GAMES=stcc`, `make link-free-play-test GAMES=stcc`, `make link-record-test GAMES="stcc stcca stccb"`.
- *Unconfirmed*: the meaning of the block's fields; an eighth machine (the menu offers CAR 1-7 only); the Z80 link board program
  `epr-18643a.7`, which nothing here runs.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the race clock is one line whatever its digits
are: a 1 leaves a wider gap beside it, which used to part the clock (frame 4,500 of a
coin-start run). (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Confirmed (by running it, 32:9 and `--capture` tile RAM, coin-start with gas held to frame 6,900, Qualifying):* **no tile-map sky.** The sky (sunset clouds), grandstands and scenery are 3D; during the race the tile maps are blank except the HUD's plane and the scroll registers are 0 (the `0x8000` line-scroll flag shows only in a menu screen). No seam or repeat. Only `stcc` (the parent) was run; `stcca` and `stccb` (revisions) were not. A survey only.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC9-12, 15, 16, 29, 30 and CPU board RAM all GOOD. IC29 and IC30 (the copro data ROMs, read through the TGP: function 15 of the uploaded TGP program, `REP` over a count the i960 sends) read **BAD** until the MB86235's `REP ARx` register field was decoded from bits 15..13 (see `docs/hw/mb86235.md`): the TGP repeated half of each 256-word chunk, and the i960's CRC (over the first 512 K halfwords of each chip, the stored values at ROM `0xC80`) did not match. With it both are GOOD. `stcca` the same.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the test menu's settings are in the EEPROM.** GAME ASSIGNMENTS (ADVERTISE SOUND OFF, URL ADDRESS OFF; the page has ten settings, LINK TYPE the fifth, not touched) and COIN ASSIGNMENTS (COIN/CREDIT SETTING # 2) set and the menu left; a start with only `eeprom.bin` shows them as set. No SRAM change with any setting. The player keeps only the EEPROM, which is enough.
- *Confirmed (by running it, a scripted test-menu pass):* **GAME ASSIGNMENTS has ten rows: ADVERTISE SOUND, URL ADDRESS, COUNTRY (JAPAN, USA, ...), CABINET TYPE (TWIN), LINK TYPE, DIFFICULTY, GAME MODE, DEFAULT CAR, NAME ENTRY, DEFAULT VIEW** (the cursor starts on EXIT; Service moves down and wraps; Test changes a value). COUNTRY set from JAPAN to USA once and the test menu left through EXIT: the EEPROM changed (and only the EEPROM) at `0x10` (`01` -> `03`), `0x18`, `0x28`, the write counter and the checksum. So COUNTRY shares **byte `0x10`** with LINK TYPE (bits 5-7): COUNTRY is in the low bits (USA set bit 1, from one data point, JAPAN to USA). *Unconfirmed:* the full layout of the low bits, the value for EXPORT, and what the `0x18` and `0x28` changes are. The settings are written when the test menu is left, not when the row changes.
- *Confirmed (by running it, a joiner's settings from a host's file, issue #45):* a network game used to set the whole of byte `0x10` to the role value (`0x21` CAR 1, ...), so the host's COUNTRY ran as JAPAN on every machine; the role now replaces bits 5-7 only (`LinkSettings::role_mask`). What was run: `make link-net-test` (`hostbase`: a host's file with its byte `0x10` low bits changed, the joiner's state hash equals `link-run`'s from the same file and differs from the defaults'), which shows the host's low bits reach the joiner's machine, not COUNTRY on screen. *Unconfirmed:* that `stcca` and `stccb` keep COUNTRY in the same byte `0x10` (their records are assumed to follow `stcc`'s).
- *Confirmed:* SRAM writes outside the menu: blocks `0x0000` and `0x0400`, a few bytes at a steady beat in attract and in qualifying (counters or a clock; 12 bytes differ from frame 1250 after 5500 frames). *Unconfirmed:* what the bytes are; no race finished in the run, so no records were seen.

## Contacts (for the rumble)

*Confirmed (code read, and by running it: a qualifying run, a race, and a drive into a rival looked at in pictures):*

- **Walls** (routine `0x5EED0`): the blow is the largest of the car's four corners. Over 4.0 the game plays one of eight
  sounds from `0x43` and sets `0x20ACC8` to 10, which counts down a frame at a time; no new one starts before 0. The size
  is not kept in RAM.
- **Cars** (`0x5EC40`): the same with sound `0x3F`, a limit of 3.0 and the timer `0x20ACCC`. Leaning on a car gives one
  every 11 frames.
- **Ground:** `0x20AC70` is the ground whose noise the game plays (`0x5FAD0`), from the four wheels' kinds (4 bits each in the word at +6 of the
  record it is given) through a table at `0x5FAB0`: 0 the road, 1 grass and dirt (13 places looked at). The table also has a 2 (kinds 0
  and 5), not seen in six drives. 0 when standing or not driving.
- A blow under the limit leaves nothing. Both timers stayed 0 in 8,000 frames of the attract loop.
- Seen in pictures from the side, and into the back of a car (324 to 309 km/h); both set the same timer.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/stcc.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it):* **the speed** is the 16-bit word at work RAM `0x204634`, the speedometer's km/h: equal to the digits at several frames of a qualifying run and a race, 0 at rest and in attract; 269 was the top seen (the table's maximum, 280, is that rounded up). **The clock** is the word at `0x2022EC`, seconds times 64; its digits turn red at 5 s, which the table uses for `game.time_low`.
- *Derived, not a flag the game keeps:* the play gate is the clock above 0 (it reads 0 in attract and before the race). *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), `0x2022EC` read 0 at every sample, as did the speed word `0x204634` (no race was seen in that attract loop), so the gate stayed shut.
- *Unconfirmed:* the position word `0x208854` (equal to the HUD by a poke, never seen to change in a pass), gear `0x20462C`, rpm and laps; none is in the table. The lamps (output port 5: start `0x04`, view1 `0x10`, view2 `0x20`, leader `0x80`) were read off the lamp test but are not in the table yet.
