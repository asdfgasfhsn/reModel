# `sgt24h`

## What's known about `sgt24h`

Tenth game and the second on Model 2B: Jaleco's Super GT 24h, a sit-down
driving cabinet. Its i960 program is its own; its two SHARC programs are
`overrevb`'s code, and so are its board's needs, with two exceptions
below (the register cache and the I/O type).

- *Confirmed (ROM):* program `epr-19155.15`/`epr-19156.16` (`.15` low),
  build dates "Jul 5 1996" and "Jul 6 1996"; the title screen shows no
  copyright line, so the manifest's year 1996 is the build's. Main data
  `.11/.12` at `0x2000000` and `.9/.10` at `0x2800000`: of the 1,737
  program words pointing into `0x2000000-0x2FFFFFF`, 238 land on filler in
  that order and 1,394 the other way round. Textures `.27/.25` and
  polygons `.17/.21` (4 MB chips, a pair to a slot) draw correctly in that
  order. One sample ROM (`.32`), no copro data, no music board. The
  memory test passes ("ROM GOOD", "RAM GOOD").
- *Confirmed (ROM):* the sound program `epr-19157.31` is Jaleco's driver:
  its first 32 KB are byte for byte `overrev`'s `epr-20002.31`. It runs
  unchanged; a coin-start race's `make sound` averages -37.7 dBFS RMS
  (peak -19.1), as `overrev`'s does, so the manifest gives it the same
  +6 dB.
- *Seen in captures (2026-11-11):* the game rewrites part of its colour
  translation tables during the race: 384 of the 6144 entries the renderer
  reads differ in the coin-start captures from frame 2400 to 5400 against
  frames 600-2100 and 5700-6212, and the sky is drawn warmer then. What it stands for (a time of
  day, a lighting change) is *unconfirmed*. It is why texture dumps keep the
  most drawn look (`docs/texture-packs.md`, "Looks").
- *Confirmed (by running it):* the i960 uploads the copro and geometrizer
  SHARC programs exactly as `overrevb` does, and they reach the same code
  (2,111 and 2,987 words, `remodel sharc-check` on both games' images). The
  images differ past the code (see Model 2B), so the recompiled crates
  aren't shared: `sgt24h` gets its own two `sharc_<hash>` crates with the
  same code in them.
- *Confirmed (from the code):* boot needs the i960's local-register cache
  (Model 2B above); with it the game boots to "CHECKING NETWORK NOW",
  "STAND ALONE" and attract. The network check is `overrev`'s: it probes
  the communication board at `0x1A14000` (bit 0 set: no board) and with
  the default link setting ("NOT LINK") runs stand-alone.
- *Confirmed (from the code, then by running it):* the GAME ASSIGNMENTS
  menu's I/O TYPE (A to E) is a 16-bit word at backup SRAM `0x1D0000A`.
  Unlike the other settings, which the game resets when the SRAM's
  `0xAD85` signature is missing, it's never initialised, and the I/O code
  uses it unchecked as an index into an 8-byte-entry table of pedal
  scalings (program `0x5EB80`): type A (0) passes the gas and brake
  through, B-E (1-4) take `0x100 - raw`. Types B and D also list a VIEW 2
  button and send an output byte to I/O `0x1C00008` (in place of
  `0x1C0000A`). With the SRAM's power-on `0xFFFF` the index runs past the
  table into code and the pedals come out as `raw × 12 + 2` (the input test
  showed `00F6H` for a released pedal), so the gas never registered. The
  menu shows any value above 4 as A, so a fresh board looks set to A but
  isn't; the manifest's new `backup_ram` field puts 0 there at power-on,
  as an operator saving type A would. *Unconfirmed:* which cabinet each
  type is for, and that A is the standard one (it's the one whose pedals
  read as `overrev`'s do).
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bit 0 coin (one coin a credit), 2 test, 3 service, 6 start;
  port `0x1C00004` bit 0 view (cycles the camera), 4 shift up and 5 shift
  down (sequential: 1-2-3-4 and back with the manual gearbox). The game
  reads bits 4-7 of that port as a lever position (`0x10`, `0x20`,
  `0x40`, `0x80`, none: 0-4); the input test shows only the first two.
  Analog channels: 0 wheel (0x30 left, 0xD0 right; it moves the menu
  selection), 1 gas and 2 brake, 0xFF released and 0x00 down with type A.
  The game calibrates the pedals and wheel from the extremes it sees
  (and has a calibration screen, "MAX MIN CENTER"). A gas press confirms
  the course, car and gearbox (AT or MT, chosen with the wheel).
- *Confirmed (from the code, then by running it, 2026-12-23):* the game reads no drive board, but
  sends a steering force: with type A in bits 4-7 (level) and 1 (side) of the byte it writes to
  `0x1C0000A` each frame, the lamps in the other bits (docs/force-feedback.md, section 7.5; an
  earlier note here took the whole byte for lamps).
- *Unconfirmed (ROM):* `epr-18643a.7`, on another board, is a Z80
  program (it starts with a jump, uses IN/OUT ports `0x00`-`0x70` and RAM
  at `0x8000` up; 1.8 KB of 128 KB used) whose header reads "Copyright
  SEGA ENTERPRISES, LTD. 1995", "$Id: 837-10074.s ...", "AM Hardware
  R&D". The same chip is in `stcc` and `von`, both linkable games, and
  the i960 program never reads it, so it's most likely the
  communication (link) board's firmware. The game needs nothing from it:
  with no board it runs stand-alone.
- *Confirmed (by running it):* `make run GAME=sgt24h INPUT=coin-start`
  attracts, coins up, goes through the course, car and gear menus and
  races until time runs out, then shows GAME OVER and returns to attract.
  `make state-check GAME=sgt24h` round-trips, `make lockstep GAME=sgt24h
  RECOMP=1` runs 300M instructions of a coin-start run identical (i960
  and both SHARCs recompiled), and a coin-start run of 600M instructions
  gives the same state hash (`282c8d6fd5151c21`, with or without an
  `eeprom.bin` from an earlier run) recompiled and interpreted.
- *Speed (by running it):* recompiled, `make bench GAME=sgt24h RECOMP=1`
  runs at 1.6x real time natively (the geometrizer SHARC is the limit,
  slowest frame 24.5 ms), so it plays at full speed as `overrevb` does;
  interpreted it races below real time.
- *Unconfirmed:* steering and braking were only checked as far as a
  scripted run shows (the unsteered car ends against the wall).
- *Confirmed (from the raster stream):* the shadow under the player's
  car in a race is a set of flat dark-grey polygons (palette colour
  (2, 2, 2)) with the checker bit set (header `80C0`), so they draw as a
  screen-door half-tone over the track, as `waverunr`'s arch shadow does.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* the wheel (frames 3507 and 3907
  of a coin-start run) shows four frames after the first that reads it:
  input lag 4, the most of the sixteen games; run-ahead of 3 frames hides
  three of them.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6163 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 16,714,724 polygon records, the flat luma recomputed from the side channel is the stream's for 16,714,087 (100.00%), one level off for 637 and further off for 0 (the SHARC rounds toward zero).
- no specular lighting; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 17.91% of polygons.
- no models drawn from polygon RAM; no direct data.
- the light vector changes within a frame in 139 of 6163 frames (up to 3 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.605 (range 0.605-1.210); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 279,408 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `sgt24h`, and why:
Temporal at full size; no depth buffer or smooth shading (little or no
change); smooth motion; run-ahead 3: the lag measured above is 4, the player
offers 3 at most. With temporal and run-ahead 1 on an interpreted
machine it fell behind once (`docs/play.md`, "Temporal anti-aliasing"); the
player then drops run-ahead and says so.

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x5B3E0-0x5B3EB` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls a word at `0x532F30` in work RAM, branching back while
  it is 0. Nothing in the loop writes it, so something else must (an
  interrupt handler, *unconfirmed*: the writer was not traced), and
  between interrupts every pass is the same.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 56.1%
  of its instructions through it, and the state hash is unchanged.

## Link play

- *Confirmed (by running it):* GAME ASSIGNMENTS has **LINK TYPE** (NOT LINK, CAR NO1 Master, CAR NO2 Slave, CAR NO3 Slave,
  CAR NO4 Slave) and **LINK MAX** (NOT LINK while the type is NOT LINK; 2, 3 or 4 once a type is chosen, one press stepping
  2 to 3 to 4 and back to 2). Found by driving the test menu with scripted input (`test@1300-1330` held to open it, `service@A-B/20` to step the cursor, `test@F` to select or change a value) and diffing the `eeprom.bin` of runs that changed the value, the menu left through EXIT so the game saved it. The EEPROM is the `S32A` kind (copies at `0x08` and `0x28`, `docs/hw/eeprom-records.md` section 3). The game changes bytes `0x19`-`0x1C`
  of the record (and the copies `0x20` later): NOT LINK `01 01 01 00`, CAR NO1 `02 00 01 00`, CAR NO2 `02 00 00 01`, CAR NO3 `02 00 00 02`,
  CAR NO4 `02 00 00 03`; LINK MAX at 3 and 4 makes byte `0x19` 3 and 4. So **`0x19` is LINK MAX** (the number; 1 with NOT LINK) and
  `0x1C` the car number minus one; `0x1A` (0 once linked, 1 NOT LINK) and `0x1B` (1 for CAR NO1 the master, 0 for a slave) are *inferred*
  from their values only.
- *Confirmed (by running it):* **LINK MAX must equal the number of machines.** Four machines with LINK MAX 2, and two with LINK MAX 4,
  stay on "CHECKING NETWORK NOW, Network Checking!"; with LINK MAX 2, 3 and 4 for 2, 3 and 4 machines the race comes up (POSITION 7/8 and 8/8;
  5/6, 4/6 and 6/6; 1/4 to 4/4). `LinkPlay::node_bytes` sets it from the number of machines in the session.
- *Confirmed (by running it):* LINK TYPE CAR NO1 Master with a board fitted gives `srallyc`'s start (the master's 1 to
  `0x1A14002`, then 1 to `0x1A14000`) and then a read of `0x1A14002` every frame (the same at boot even when not linked: the
  start check runs whatever the setting). The Z80 link board ROM `epr-18643a.7` (the one in `von` and `stcc`) is in
  this set. See `docs/hw/link-board.md` section 14.
- *Confirmed (by running it):* in `link-run` with the game's own CAR NO1 / NO2 images and blocks of `0x380` bytes (own at `0x2000`, received from `0x2380`) two machines race in one field; with the `0x1C0` layout both stay on "CHECKING NETWORK NOW, LINKED, CAR No.1 MASTER / CAR No.2 SLAVE". It writes its ID to `0x1A10001`. `docs/hw/link-board.md` section 14.5.
- *Confirmed (by running it):* **the checksum.** The record's byte sum covers the 30 bytes after it; the second copy has the marker word zeroed and its own sum. The game keeps a record whose sum is wrong, and its test menu leaves the sum of the defaults in the record after a change (`docs/hw/eeprom-records.md` section 3). A host's `eeprom.bin` the menu saved is therefore checked by the marker, not the sum (`RecordCrc::accepted`). `romset::RecordCrc::byte_sum`.
- *Confirmed (by running it):* **FREE PLAY is in the backup SRAM, not the EEPROM.** COIN ASSIGNMENTS (seventh row from EXIT) has COIN CHUTE 1, COIN CHUTE 2 and
  FREE PLAY ON/OFF (the third row, three service presses from EXIT, one test press to turn it on). The EEPROM does not change with it; the
  backup SRAM (`0x1D00000`, which reModel starts from the manifest's bytes and does not keep) differs in one byte, `0x1D00012`, 0 to 1 (the
  game's SRAM record is marked `0xAD85` at its start; a coin chute change moves other bytes of the EEPROM instead). A link session seeds the
  SRAM with the game's own first-boot image and that byte set (`romset::LinkPlay::free_play`, `EEPROM_BYTES`). With free play a *first* start press takes the credit (the
  screen goes from the ranking to PUSH START BUTTON) and the second starts, so the scripted run presses start twice; without free play
  and no coin it stays in attract.
- *Built:* `romset::LinkPlay` for 2 to 4 machines in `link-run`, split screen and `link-net`; `make link-record-test`,
  `link-free-play-test` and `link-net-test GAMES=sgt24h`. Not played by hand.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the rev needle is at depth 0.01,
in window 0 or 1 with the scene, and moves with its dial, which is tiles. The
mirror's frame is at the same depth, on no tile element, and stays in the
middle.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* TIME IS UP and 14TH are lines of large letters in
shades that change along the line; they are told by their outline and height, and stay
in the middle. The ranking is one table; the course, car and gear selects are pages.
(`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Confirmed (by running it, 32:9 and `--capture` tile RAM, coin-start to frame 6,900, the course reached):* **no seam: the sky is 3D** (textured cloud polygons). Plane B's map 2 holds a flat blue fill over the top three quarters, unscrolled (hscroll and vscroll 0, which `widen_base` skips), so the sides are the backdrop colour; the 3D clouds continue across the wide view. Only one course was seen. A survey only.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM GOOD, RAM GOOD (one line each, no per-chip list).

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **both the game settings and the coin settings are in the backup SRAM (`0x1D00000`), not in the EEPROM.** GAME ASSIGNMENTS (eighth row from EXIT; GAME DIFFICULTY is its fourth row) set to EASY and COIN ASSIGNMENTS' FREE PLAY (third row of the seventh) set to ON survived a restart that loaded the saved SRAM alone, and were back to NORMAL and OFF with the saved EEPROM alone. SRAM bytes `0x12` (free play) and `0x14` change when the settings change. The player keeps `sram.bin` for the title (`kept.rs`), so the setting survives as it is.
- *Confirmed:* the EEPROM holds a 36-word record the game writes at its first boot; this audit did not find which of its bytes a settings change moves, if any (`docs/hw/eeprom-records.md` has the record).
- *Confirmed (by running it):* other SRAM writes: a counter byte at `0x68` that changes every frame in attract (with its carry into `0x69`), and, in a game on coin-start, a few bytes at `0x58`-`0x135` and `0x68`-`0x6c` when a play ends or a coin goes in (looks like bookkeeping and the ranking). Not run to a game over with a high score. *Unconfirmed:* which bytes are which.

## Contacts (for the rumble)

The cars' records are `0x1728` bytes apart; the player's is number 13 (`0x510E60`) when racing alone. The driving
part starts at `0x518408` (the player's: `0x52B110`), a second part at `0x518BC0` (`0x52B8C8`), whose first `0x7B0`
bytes copy the first. *Confirmed (code read, and by running it):*

- **What the car touches** is the word at `0x52C078`, which the game's own steering force picks its shake from
  (`0x59000`): 0 the road, 2 grass (held), 3 a wall on the left, 4 on the right (one frame a touch, again every 2 to 4 frames
  along a wall), 5 another car (6 frames).
- **The sound** the car starts is at `0x52BB74`, for one frame: for a wall `0xA01208` at over 200 km/h, else
  `0xA0120B`; not again for 16 frames. Every touch takes a few percent of the speed.
- **Cars** (`0x4DE60` finds the contact, `0x4CFC0` answers it): `0xA01213` when one touches the player's side or tail, `0xA01207`
  when the player drives into the back of one (186 km/h; a run in which the rival was held in place by its AI state).
  Two cars are only compared when their way round the track (`+0x24`) is within 4.5.
- **Damage points** are at `0x52C038`, one or two for a wall, more for a car; the bar shown follows them.
- Neither word left 0 in 6,000 frames of the attract loop.
- *Unconfirmed:* the value 1 of the word; a linked race would make the player another record.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/sgt24h.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, coin-start, default course, 2026-12-22):* **the speed** is the 16-bit word at work RAM `0x51119C`, km/h, equal to the digits at several frames of two runs and 0 at rest; 235 was the top seen (the table's maximum, 260, is that rounded up).
- *Confirmed (by running it):* **the clock** is the signed 16-bit word `0x51124C`, in frames: 2400 (40 s) at the start line and 1 a frame down from about frame 2600, `floor(v / 60)` the TIME digits (pictures at frames 4360 to 4640 every 20: 641 and 601 read 10, 561 9, 521 and 481 8, 461 and 441 7, 401 and 361 6). It runs negative after time up (-458 held to the demo). The table gives `game.time_left` (0 to 2400) and `game.time_low`: the digits turn from yellow to red under 10 s (601 yellow 10, 581 red 9; the frame between was not pinned). *Correction:* an earlier note here put the red at 8 s; the pictures say 9.
- *Confirmed (by running it):* **the play gate** is the mode word `0x511232` equal to 3: 1 in attract and in the demo race (frames 6050 to 15900 of coin-start, where the speed word reads up to 391 and the clock up to 11984: the pitfall, the demo moves the same words), 7 and 2 at the credit and course select (the clock reads 2287 and the speed 44 there), 3 from the pre-race screen to the finish, 4 at TIME IS UP (frames 5200 to 5450), 1 again at GAME OVER. A second run with the course select steered did not change the course, so the gate was read on the default course only. *Unconfirmed:* whether a finish (the goal reached with time left, not a time-up) also gives mode 4: no finish was reached (the scripted car runs straight, reads 298 km/h at frame 3200 and is stopped by 3400, the clock then runs out; a poke of the clock word, tried to hold the clock, did not hold it), so mode 4 is known only at TIME IS UP.
- *Left out, unconfirmed:* **the position** (the HUD reads 14/14 at every frame of the run, the player never passes or is passed), the damage bar `0x5111B8` (read 21 to 41 over the run, not matched to the picture) and the lamps (no output test in the test menu).
