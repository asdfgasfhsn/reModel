# `skisuprg`

## What's known about `skisuprg`

Second 2C game, added to find what is still `topskatr`-specific.

- *Confirmed:* the program is `epr-19489.15`/`epr-19490.16` at `0x0` (`.15`
  = low half) and `epr-19551.13`/`epr-19552.14` at `0x100000` (`.13` low;
  the code loads a table at `0x195900` that only makes sense in that order).
  Boot record: PRCB `0xB0`, first IP `0x5F0`, interrupt table `0x46E20`,
  system-procedure table `0x1C0`. Nothing executes above `0x100000`.
- *Confirmed:* main data is `.11/.12` at `0x2000000` and `.9/.10` at
  `0x2800000`, as in `topskatr`: a table at `0x2E783E0` holds pointers into
  `0x2E77xxx`. Both MB86235 programs are uploaded from the program ROM
  (copro from `0x8D480`, geometrizer from `0x90708`).
- *Confirmed:* the polygon ROM is 16 MB (`.17/.21` then `.18/.22`), four
  times `topskatr`'s, so the geometrizer now sizes its ROM window from the
  ROM. Copro data (`.29/.30`) fills the whole 8 MB window.
- *Confirmed:* init enables IRQ mask `0x19` (`topskatr`: `0x215`).
- *Confirmed:* `epr-19491.31` is CRX_drv Ver3.2.8 (96 10/28); the sound board
  plays the attract's commands (`make sound GAME=skisuprg`).
- *Confirmed (from the code):* the game needs its drive board. Its vblank
  handler reads the board's reply from the I/O byte at `0x1C00006` and then
  writes the frame's command to `0x1C00008`. At boot it sends `0x00`, waits
  for the reply `0xCE`, sends a byte from its settings (the swing channel's
  calibrated centre, `0x80` by default), waits for `0xFF`, then sends
  `0x00`; after 479 frames it gives up and shows "DRIVE BOARD TROUBLE
  CODE: xx" with the last reply in hex (`FF` with nothing attached).
  Replies `0xB0`-`0xB7` are faults; `0xB8`/`0xB9` start a 120-frame
  warning. In the test menu, after command `0xDC` each nibble of the reply
  shows a switch (`0x0`/`0xF`: off/on), and after `0xA3`/`0xA4` bit 4 is a
  status the drive test shows and follows.
- *Confirmed (from the code):* commands seen: during a run `0x10`-`0x1F`
  (picked from tables by the ski inputs), `0x40` and `0xD1` in turn, one a
  frame; `0x80` at rest; `0xC2`/`0xC3` around test mode and attract;
  `0xA0`-`0xA6` and `0xD0` in the drive tests. *Unconfirmed:* what each
  does on the board, and what a real board replies to them.
- *Confirmed (by running it):* a drive board that replies `0xCE` while told
  `0x00` and `0xFF` to anything else (`crates/model2/src/drive.rs`, chosen
  by the manifest's `drive_board`) passes the boot check; the game runs its
  attract, takes coins and plays a full run (`make capture GAME=skisuprg`
  reaches the results screen).
- *Confirmed (by running it):* `make recomp GAME=skisuprg` recompiles its
  i960 code (keyed by its program hash, beside `topskatr`'s) and both
  MB86235 programs; `make lockstep GAME=skisuprg` runs 300M instructions
  identical, and a coin-start run reaches the same state hash on both.
- *Confirmed (from the code):* the boot code calls the per-frame input
  read, which reads all eight analog channels and uses channels 0-2, each
  through a calibration table built from its settings (min, centre, max per
  channel; defaults `0x00`/`0x80`/`0xFF`). Digital inputs are read at
  `0x1C00002` (twice: with I/O register 0 bit 0 clear and set),
  `0x1C00004`, `0x1C00006` (the drive board's reply) and `0x1C0000C` (the
  last inverted).
- *Confirmed (by scripted runs):* coins are port `0x1C00002` bits 0 and 1
  as in `topskatr`, and one credit is two coins by default. The three
  panel buttons (blue, red, green) are bits 6, 7 and 4 of that port: on
  the select screens they pick the left, middle and right choice, and blue
  also starts a game. Channels 0 and 1 both turn the skier, in opposite
  senses (right: channel 0 up, channel 1 down); the game's demo drives
  them with equal calibrated values. reModel names them `edge` and
  `swing`; *unconfirmed* which ski angle each measures.
- *Unconfirmed:* channel 2 (`push`): the skier's physics adds its offset
  from `0x80` to the speed outside `0x70`-`0x8F`, the demo sets it at the
  start, but holding it had no visible effect in a run. Port `0x1C00002`
  bit 5 and `0x1C00004` bit 0 step a selection right and left, and
  `0x1C00004` bit 4 confirms, in a mode of the select screens the runs
  didn't reach (named `selright`, `selleft`, `decide`); which switches they
  are on the cabinet is unknown. The test menu uses port bits 2 and 3
  (test, service) and bits 6 and 7 of the second `0x1C00002` read.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* swinging (frames 3507 and 3907
  of a coin-start run) shows in the first frame that reads it: input lag
  0.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6166 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 18,711,622 polygon records, the flat luma recomputed from the side channel is the stream's for 18,711,622 (100.00%), one level off for 0 and further off for 0.
- specular on in 6.98% of object blocks, 0.00% of polygons lit with a specular term; normals computed from the vertices in 6.98% of blocks; zero (unlit) normals on 12.89% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): no textured polygon shown has a specular term.
- models drawn from polygon RAM in 38,656 blocks (444,557 polygons, 7.16% of blocks); no direct data.
- one light vector per frame; lighting entries not changed within a frame.
- True focal length over the window width: median 0.500 (range 0.500-248.000); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 539,604 blocks, differ on 0.
- Smooth shading: the snow terrain's faces scatter around the light (bumpy), so the normalised mean normals at its corners face the light more squarely than the faces the game lit: without the exact layer's per-surface brightness correction its lit pixels came out 23.6 levels brighter on average (docs/hw/geometrizer.md, "The exact layer").

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `skisuprg`, and why:
Temporal at full size; no depth buffer (its scenes are dithered layers
that keep the game's order, and nothing is recorded as fixed) and no smooth
shading (the snow's bumpy faces come out brighter, below); smooth motion;
run-ahead 0 (input lag 0).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x44864-0x44877` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 86.5%
  of its instructions through it, and the state hash is unchanged.

## Link play

Two to four machines of `skisuprg` ski down the slope together: `make link-run GAME=skisuprg NODES=4`, `make play GAME=skisuprg PLAYERS=2` and `link-net`.
*Confirmed (by running it)* unless marked; the board doc (`docs/hw/link-board.md` section 17) has the detail.

- **The settings** (GAME ASSIGNMENTS): **NETWORK TYPE** (NO LINK, MASTER, SLAVE: `S32A` record byte `0x20`, copy `0x48`) and **CABINET ID** (1 to 4, cycling: byte `0x21`,
  copy `0x49`; the nodes' IDs must differ, *inferred* from the game's check, below, not tried with equal ones). The record is the `S32A` kind with a 40-byte record at `0x08` (copy at `0x30`); its checksum is the shifting sum with the start
  value `0xDEBDEB00` (`docs/hw/eeprom-records.md`). Found by driving the test menu with scripted input (`test@1300-1330` held to open it, `service@A-B/20` to step the cursor,
  `test@F` to select or change a value) and diffing the `eeprom.bin` of runs that changed the value, the menu left through EXIT so the game saved it.
- **The board check is a read-back** (the survey's "NETWORK BOARD IS NOT EXIST !" was the failure of it): with NETWORK TYPE linked the game writes 0 to `0x1A14000` and
  `0x1A14002`, then 1 to `0x1A14000`, reads the byte back and wants **bit 0 set**, writes 0 and reads back **bit 0 clear** (code at ROM `0x6D720`). An empty slot (all ones) fails the
  second half and an idle board (0) the first; a board whose `0x1A14000` holds what was written passes (`romset::LinkBoard::Latch`, now this game's manifest board; its default
  NO LINK never reads the register, so single-player hashes are unchanged).
- **After the check** the start is the family's: 0, 0, the master writes 1 to `0x1A14002`, 1 to `0x1A14000`, waits for the hub's bit 7 flip, writes its network type to `0x1A10001` and
  `0x0380` to `0x1A10014`, polls `0x1A10000` and reads `0x1A10002`/`3`. It then shows "CHECK NETWORK (MASTER/SLAVE)" and its CABINET ID for 60 frames and (*inferred* from its code, ROM `0x6C430`: the screens and the timing were seen) waits up to
  300 frames for every node's block to carry its CABINET ID at offset 4, all different.
- **The block** is `0x380` bytes at `0x2000` (the game writes 41 bytes of it per frame in attract), the others' from `0x2380`.
- **The race**: coin and the selects' button presses on every machine; the skiers start in their own colours (yellow, violet, white, red), **1st/2 and 2nd/2** with two machines and
  **1st/4 and 4th/4** with four, the others on the slope. *Confirmed (by running it, 2026-12-18):* two, three (1st/3 to 3rd/3) and four machines race in `link-run`, and two and three over a network with the real player; three and four machines stayed on "ERROR: COPYING SETTING DATA" until the node numbering was fixed (`docs/hw/link-board.md` section 17.3a). The same screen with `--players 3` and `--players 4` races too (2026-12-18, headless player, pictures: 1st/3 to 3rd/3 and 1st/4 to 4th/4). Four machines over a network were not run.
- **Free play**: COIN ASSIGNMENTS #27 (the first row, 15 presses from the default #12): record bytes `0x10` 0x0B -> 0x1A, `0x11` 0 -> 1, `0x12` 2 -> 1.
- **Checks**: `make link-net-test GAMES=skisuprg`, `make link-free-play-test GAMES=skisuprg`, `make link-record-test GAMES=skisuprg`.
- *Unconfirmed*: the meaning of the block's fields beyond the CABINET ID at offset 4, a MASTER that is not node 0, a CABINET ID other than the node's index.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the skier's marker on the course
map is at depth 10, in window 2 with the scene, and moves with the map, which
is tiles.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table, in the middle; the
select's three buttons stay together in the middle, and CREDIT keeps its number.
(`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the world map
behind the course select is scrolled without a stop and is at scroll zero for one frame
in about 500 (1648, 2160 and 2590 of a coin-start run). Such a frame looks like a page
on its own; it is not taken for one.

## Wide views: the sky

Investigated 2026-12 (findings only). *Confirmed (by running it, 32:9,
frames 1500-4500 of a World Series race on White Forest, and the Time Attack
Standard and High Speed courses; the Technical course was not run):*
**no sky seam in play.** The near slopes are 3D. The sky and the far
mountains are tiles: plane B's maps 2 and 3, one above the other (a
top/bottom split, map 2's scroll for both), scrolled with the view and
written only up to frame about 2,820 (the course load), never in the race.
The picture is one map (512 pixels) round and meets itself without a join,
so wide views repeat it unnoticed. *Corrected:* this section called them 3D
scenery and plane B a fill. *Confirmed (White Forest, frames 3,000, 3,600
and 4,200):* drawn again with maps 2 and 3 emptied, a frame loses its sky
and far mountains and keeps the slopes; the other courses' maps were not
looked at this way. The select screens
(the world map behind the course choice) are tile art that wide views
repeat; they are not gameplay and no fix is asked for. No `SkySpec` needed.
No variants of `skisuprg` exist in the set list.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM board IC13-16 and CPU board RAM IC9-IC116 all GOOD.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the test menu's settings are in the EEPROM.** GAME ASSIGNMENTS (ADVERTISE SOUND OFF, COUNTRY USA) and COIN ASSIGNMENTS (COIN/CREDIT SETTING # changed) set and the menu left; a start with only `eeprom.bin` shows them as set. GAME ASSIGNMENTS is the 7th row from EXIT, COIN ASSIGNMENTS the 8th; the test menu also shows "EEPROM'S WRITING FREQUENCY" (a write counter). No SRAM change with any setting. The player keeps only the EEPROM, which is enough.
- *Confirmed:* SRAM writes outside the menu: block `0x0000` only (a handful of bytes a few times a second in attract and play: a counter or clock; 18 bytes differ from frame 1250 after a 5500-frame run with a race in progress). *Unconfirmed:* what the bytes are; no game over reached.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/skisuprg.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, coin-start, World Series, White Forest round 1, 2026-12-22):* **the speed** is the float at work RAM `0x58afc8`, units a frame: km/h = floor(v * 108), equal at several frames of two runs, 0 after the finish; 1.41 (152 km/h) was the top seen (the table's maximum, 1.5, is that rounded up). Outside the race the word holds other data (integers in the attract loop), which the gate hides.
- *Confirmed (by running it):* **the clock** is the word `0x519d98`, in 60ths of a second: v / 60 is the seconds on the screen (2700 reads 45.00 at frame 3000, 1824 reads 30.40 at 4000, 824 reads 13.73 at 5000 and 84 reads 1.40 at 5800), TIME IS UP at 0, 65535 after the finish. It is also the countdown of the other screens (600 at the mode select, 3600 and 4800 in the attract loop), so it cannot gate by itself. The table gives `game.time_left` (0 to 2700) and `game.time_low`: the digits are yellow at 624 and 604 and flash from 584 (blank in the pictures), orange at 524.
- *Confirmed (by running it):* **the play gate** is the mode word `0x58b462` equal to 4, found by comparing RAM at the race frames with the select, inspection and demo frames: 0 in attract, 88 at the credit and select screens, 4 from the round's inspection screen (frame 2820, read every 5 frames: 88 to 2815, 4 from 2820) to TIME IS UP (5900), 5 at the result screens (5950 to 6150), 0 again in the attract loop and its demo races (6200 to 15750 of a 16000-frame run: the demo moves the same words, the clock reads 3600 or 4800 there), 7 at a white transition at 15800. From the gate's opening at 2820 until the race starts at about 3000 the clock word holds 2700 (it read 600 until 2815 at the mode select, and falls from 2699 at 3005) and the speed float reads 0.0 (from 2820 to 2990), then 0.205 (22 km/h) at 2995 and 0.52 (56 km/h) at 3100; before 2820 it reads integers (235, 215, 185 at 2780 to 2815), which the gate hides. So the gate is open for about 180 frames of the inspection screen with the clock bar full and the speed bar empty. One course and mode only; the word may read differently in the other modes (Time Attack), not tried.
- *Left out, unconfirmed:* **the position** (the HUD reads 8th/8 at every frame of the run: the skier never passed anyone) and the gates-passed counter `0x58b438` (its end value equals the result screen, its live meaning is unconfirmed).
