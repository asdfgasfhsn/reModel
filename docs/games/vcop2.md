# Virtua Cop 2 (`vcop2`, Model 2A-CRX, 1995)

Status: **plays** (listed; the launcher's Model 2A group, with a poster and bezel), checked in scripted runs:
boot, attract, coin-start, the stage select and all three stages, light
guns with shots, hits and the off-screen reload, two players, sound. Not
yet played by hand. The third Model 2A game after
[`srallyc`](srallyc.md) and [`vf2`](vf2.md), and the second gun game on
the board model's gun interface after [`hotd`](hotd.md); it needed nothing
new from the board model.

## What's known

- *Confirmed:* the manifest verifies (27 chips of `vcop2.zip`; the ramps
  `mpr-16310.15`, `-16311.16`, `-16312.14` are in the zip and unused, as
  on every 2A set). The emulator's .dat was not needed; the chips' roles
  come from the numbering of the other 2A sets and were checked by
  running the game.
- *Confirmed (by running it):* the program is `.12/.13` (1 MB, the code)
  then `.14/.15` at `0x100000` (floats: data). The boot record is at 0
  (PRCB `0xC0`, first IP `0x860`, interrupt table `0x1A80`, in the program
  ROM).
- *Confirmed (by the pictures):* main data `.10/.11 .8/.9 .6/.7 .4/.5`
  packed from `0x2000000`, polygons the one pair `.16/.20`, textures the
  one pair `.25/.24`, the TGP's maths tables as every 2A set; no TGP data
  ROM. The attract (a street with buildings, trees and cars, "©SEGA 1995",
  the lock-on sight tutorial "ロックオンサイトが敵を自動探知します。")
  and the three stages draw in 3D, textured and lit.
- *Confirmed (by running it):* the TGP program (1,778 words, hash
  `36d89d4375697844`) runs on the MB86234 interpreter with **no unknown
  word**; its only unknown external address is port `0x2C`, read once, as
  in `vf2` (`docs/hw/mb86234.md`, "Not known"). The game calls 31
  functions in a coin-start run.
- *Confirmed (from the code, `0x97C`-`0x9B0`):* the program runs on either
  I/O board. At boot it writes 1 to `0x1C00024` (the original Model 2 I/O
  board's register 18, `docs/hw/model2.md` §2) and reads it back: if it
  reads 1 it takes the original board's register layout, else (flag
  `0x500F00` = 1) the 2A's 315-5649 layout, which is what the board model
  gives (the address is unmapped on 2A). It also writes "SEGA" to
  `0x1C00034`-`0x1C0003A` and commands to `0x1C00040`, which nothing on the
  2A answers; the game does not wait on them.
- *Confirmed (from the game's own input test, by running it):* port 0
  (`0x1C00002`) CHUTE #1 `0x01`, CHUTE #2 `0x02`, TEST-SW `0x04`,
  SERVICE-SW `0x08`, START1 `0x10`, START2 `0x20`; port 1 (`0x1C00004`)
  TRIGGER1 `0x01`, TRIGGER2 `0x02`. The test menu (MEMORY TEST, T.G.P.
  TEST, INPUT TEST, OUTPUT TEST, SOUND TEST, C.R.T. TEST, GAME
  ASSIGNMENTS, COIN ASSIGNMENTS, GUN SETTING, BOOKKEEPING, BACKUP DATA
  CLEAR, EXIT): service moves the cursor, test selects. One coin a credit
  by default.
- *Confirmed (from the code, `0x1380` and `0x37230`-`0x3741C`):* **the
  guns** are read through `hotd`'s gun interface on I/O registers 9-13
  (`docs/hw/model2c.md`, `model2::gun`): the game sets registers 1 and 8,
  streams a 5,120-byte configuration image from program ROM
  `0x5F050`-`0x6044F` through command `0x07`, then reads counters 0/1
  (player 1's Y), 2/3 (its X), 4-7 (player 2's) and 8 (the "sees no
  screen" bits) with command `0x87`. So the manifest uses
  `GunSource::Counters` as `hotd` does. This is the 2C gun interface
  answering on a 2A board's I/O chip (*confirmed* that the game needs it:
  without an answer it would spin at `0x135C`).
- *Confirmed (GUN SETTING, GUN MARK CHECK):* the defaults of a fresh
  backup RAM are player 1 X 137-630, Y 36-425 and player 2 X 134-627,
  Y 36-425 (the screen shows them as AD1/AD2 XMIN, YMIN, XMAX, YMAX), and
  the game maps them linearly onto the whole 496x384 view: with those
  ranges in the manifest the marks land on the aimed pixel at the corners
  and centre of the view (the mark's sprite centre half a pixel left and
  1.5 up), for both guns.
- *Confirmed (by running it):* **a shot's aim is taken two frames after
  the trigger**, as in `vcop`: an off-screen pulse on frames +1 and +2 or
  +2 and +3 after a trigger reloads, on frame +0 or +3 alone it does not.
  The game's default is manual reloading (shoot off the screen: the
  "RELOAD 画面外を撃て!" prompt when the cylinder is empty); the
  cylinder holds six.
- *Confirmed (by running it):* `coin-start` (one coin, start, a shot at
  BEGINNER on STAGE SELECT, then shots every 20 frames at the middle and
  either side with an off-screen reload every seventh) plays stage 1:
  hits (sparks on the enemies, score 1,649 by the continue), the lives
  running out, "CONTINUE?", game over, and attract carries on. MEDIUM
  (a pier, shot at the middle panel) and EXPERT (a subway station, shot at
  x 400, y 150) start and play.
- *Confirmed (by running it):* **two players**: two coins, START1 and
  START2 put both in (two cylinders and lives), and player 2's gun shoots
  and reloads off screen.
- *Confirmed (from the sound program's own table and the chips'
  contents):* **the samples are `.31 .32 .36 .37`, back to back** from the
  sound 68000's `0x800000`, as `srallyc`'s. The sound program
  `epr-18530.30` has a sample table at 68000 `0x609488` of **16-byte**
  entries (start, length, loop start, loop length; `srallyc`'s are 20
  bytes), 503 samples: every 2 MB slot starts a sample at its first byte,
  none crosses a slot, and each chip's data (to its trailing `0xFF` fill)
  ends 4-7 bytes before its slot's last sample does only in this order
  (`.31` slot 0, `.32` slot 1, `.36` slot 2, `.37` slot 3). Of the 91
  looped samples 24 repeat their loop's first 512 bytes after its end in
  this order, 19 in the next best.
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board runs
  as on `srallyc` and `vf2`, and a coin-start run's commands render with
  `make sound` (110 s: never silent after the first seconds, peak 3,190 of
  32,767, -20 dBFS, RMS -36 to -43 dBFS a 5 s block, no clipping).
  *Unconfirmed:* by ear, and the level: `volume_db` is 0 (a listening
  choice, `srallyc` has 10).
- *Confirmed (by running it, 2026-12, issue #30):* **stage 1's music was
  lost** (BEGINNER; the other stages' played). The i960 sends sound
  commands as 3-byte `A0 cc dd` messages from a 16-entry ring (message
  queue at `0x5D0610`, count `0x5D05FC`, head `0x5D05E4`, tail `0x5D0600`)
  drained by the UART's TxRDY interrupt (I/O request bit 10), as `bel`'s.
  The enqueue code (`0x5A4C0`) writes the interrupt enable (`0xE80004`),
  *then* stores the new count; the interrupt handler (`0x5A3B0`) resets the
  ring when it finds the count 0 and idle. reModel raised the interrupt in
  the very next instruction after the enable write, so the handler ran
  between the two stores, reset the tail, and the second message queued in
  a frame was read back from an empty slot: it left as `00 00 00` (the
  stray zero bytes in `sound-tx.txt`), every time. Stage 1's start queues
  the stop-note `A0 11 1E` and then the music `A0 10 04` (the stage's
  script, in the program ROM, pairs a time and a message); the music was
  the second. The same loss took `A0 12 5A` after the stage select's
  fade-out `A0 03 20` and `A0 13 2E` after the start's `A0 00 01`. With the
  TxRDY interrupt held back 9 clocks from the end of the enable write
  (`UART_IRQ_LATENCY`, `crates/model2/src/bus.rs`) the stream has every
  message and no stray zeros, `make sound` of a BEGINNER run plays the
  stage 1 music (1,964 key-ons in the run, 1,355 before, both on the flat
  timing of the time and not counted again since; `A0 10 04` alone renders
  music, 66 key-ons in 20 s).
  *Unconfirmed:* the 9 clocks (the game needs the next store to get in; the
  hardware's latency is not measured) and by ear.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x36FC`-`0x3707`, a poll of the work RAM byte `0x500000` until
  an interrupt handler changes it, as `vf2`'s: 84-85% of a coin-start
  run's instructions are skipped (`make bench GAME=vcop2`: 10x real time
  interpreted; state hash `e31f9a0f51649643`, the same with
  `--no-idle-skip` and after a save and load, `make state-check
  GAME=vcop2`).
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=vcop2`, the trigger held from frames 2010, 2210 and 2510 of a
  coin-start run): the picture changes in the first frame that can read
  it, so `input_lag` and `run_ahead_max` are 0.

## What the second program pair holds (2026-12-31)

- *Confirmed (by running it):* `.14/.15` (`epr-18518.14`, `18519.15`, at
  `0x100000`) hold the camera path and level data of FILE 3 (Expert).
  A table at `0xC9D08` is indexed by the stage variable at `0x502010`
  (FILE 1 = 0, FILE 2 = 2, FILE 3 = 1), the section within it by
  `0x5060EC`; the chips are read section by section as the stage goes on,
  and the pictures are right.

## Next

1. Play it by hand (`make play GAME=vcop2` once listed), then listing,
   poster, recompiled build and browser build.
2. The sound by ear, and its level (`volume_db`).
3. A stage shot through to its boss: the coin-start script is blind and
   loses its lives in the first areas.
4. The OUTPUT TEST (lamps) and GAME ASSIGNMENTS' settings (where they live
   in backup RAM).

## Stage select: "SHOOT TO SELECT" (issue #46)

Investigated 2026-12-17; fixed (issue #46; the rule is inferred from two screens, docs/hw/tilemap.md section 3).

- *Confirmed (by running it, `coin-start` frames 1320-1380):* the text
  "SHOOT TO SELECT" is hidden behind the grey city model under the three
  photos (only "10 SE" between buildings shows).
- *Confirmed (tile RAM at frame 1350):* the text is plane A (map 0, tiles
  `0x1F80`-`0x1FB4`, rows 37-38) with the **priority bit clear**; the grey
  city and the arrows are plane B (map 2, tiles from `0x9E28`, a grey ramp
  bank) with the priority bit **set**. The tile registers (scroll, mask,
  `0x01020000` area) are all zero in that scene. The city is not a 3D
  model: the same pixels carry plane B's pen. About 1,775 of 3,097 text
  pixels sit under a non-zero pen of that B image.
- Cause: reModel draws every priority-1 pixel (B, then A) after the 3D layer
  and after all priority-0 pixels, so plane B priority 1 lands over plane A
  priority 0. The game draws A (the text) in front of B whatever B's bit.
- *Unconfirmed:* the general rule on hardware. Frames where plane A's
  priority-0 pixel meets plane B's priority-1 pixel were seen only here and
  in Last Bronx's character select (zero such pixels in the sampled coin-start
  frames of the other 29 games with ROMs). reModel draws A's pixel at A's
  priority, under any 3D, so the text shows whole in front of the city; this
  is the #46 report of the real game's picture, not a general rule. What the
  rule is on hardware, and the Last Bronx inference, are in
  docs/hw/tilemap.md section 3.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame coin-start run
and every 150 of an attract run, and by eye at 21:9):* the ammo cylinder is at
depth 1168.75 (1170 in the cut scenes and attract mode), in window 2 or 3, with
no tiles under it. It goes with the hearts beside it (which the tutorial card
keeps in the middle), else to the left.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* GAME OVER is one line, in the middle; the message
about reloading stays on its panel. The dimming behind the instructions is a checkered
rectangle over the frame and goes on to the wide edges. (`--aspect 21:9 --hud edges`;
`docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the white
flash of frame 1401 of a coin-start run is a flat card for one frame over the scene, and
goes on to the wide edges.

## The trigger flash

*Confirmed (by running it):* as `vcop`'s (`vcop.md`, "The trigger flash"): one
white frame a shot, plane A's window mask full of ones over an untouched HUD
and scene, with the counter at `0x507200` at 4 in that frame alone. The red
tint over every other frame when a player is hit is a separate effect: it
comes with no shot fired too, and stays with **Trigger flash** off.

## Wide views: the sky

Investigated 2026-12 (findings only). *Confirmed (by running it, 32:9,
`coin-start` frames 2000-4800, the city street stage):* the buildings and
street are 3D; plane B (map 3, 1,010 distinct tiles, vscroll `0x2238` = a
vertical split; hscroll `0x8E` on map 2) shows a sky patch between buildings
with no seam or repeat seen. Not investigated further.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC4-15 and RAM IC45-55, 79-89 all GOOD.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/vcop2.txt`. All found by running the game in reModel's own tools (the tours in `crates/romset/src/games/tours/vcop2.txt`, `make ram-search` and `remodel ram show`, a state at a mark drawn with `run --load-state`), on the first stage chosen at the default settings; *unconfirmed* on the other stages and in a linked game.

- *Confirmed (by running it, 2026-12-22), in the table:* **lives** `0x502090` (player 1) and `0x502094` (player 2), 0 to 4. The `stand-still` tour reads 4 at frames 2100, 3 at 2400, 1 at 2700 and 0 at 3000, and the picture's heart row shows 4 hearts at 2100 and 1 at 2700. With player 2 not credited the word `0x502094` stays at 4 while player 1's falls; the `duo-fire` and `duo-still` tours (both credited) read 4, 3, 1, 0 for both, the two falling together in these runs. That 4 is the default setting's value is confirmed by the test menu: GAME ASSIGNMENTS reads LIFE 4 before it was changed to 5 (see Settings persistence below); at another LIFE setting the word would start at that number (a value above 4 reads full; *unconfirmed*, not run). The word reads 4 in attract too, from frame 700 (the gate hides it).
- *Confirmed (by running it), in the table:* **ammo** `0x507260` (player 1) and `0x507264` (player 2), 0 to 6, one less a shot. The `fire` tour (a shot every 40 frames from 1600) reads 6 at 1650, 5 at 1690, 4 at 1730, 3 at 1770, down to 0 at 1900, where the picture shows an empty cylinder; the `duo-fire` tour reads player 1's 6, 5, 4, 3, 2, 1, 0 at frames 1650 to 1850 and player 2's a step later, as its shots are 20 frames later.
- *Confirmed (by running it, 2026-12-22), in the table:* the play gate is two words ANDed. The credit byte `0x502088` (player 1) and `0x50208c` (player 2) is 1 while that player's credit is in play, 2 at the continue count after the lives run out, 0 after, and 0 in attract (`0x50208c` 0 with one player); the table reads it as `ge 1 le 2`. `0x50a2e8` is 1 from the stage start (1572 of the stand-still tour) to 3906, which is past the game over. Neither does it alone: the credit byte opens at the start press (1302) and so through the stage select, where `0x50a2e8` is still 0; `0x50a2e8` is still set 230 frames after the credit byte has closed.
  - *Attract evidence:* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples; the attract shows the title, the lock-on tutorial and demo play in three stages with the heart row and cylinder drawn, checked in pictures every 1,000 frames), reads 0 for `0x502088`, `0x50208c` and `0x50a2e8` at every sample. The lives word reads 4 and the cylinder word 6 from frame 700 of the run, so a gate from either would have been open through all of it.
  - *Play evidence:* the stand-still tour, read every 2 frames: `0x502088` 1 at 1302 to 2776, 2 at 2778 to 3676, 0 from 3678; lives 4 until 2244, 3 at 2246, 2 at 2424, 1 at 2600, 0 at 2778 (until 4216, then 4 again). The `duo-still` tour: `0x50208c` 1 at 1312 to 2776, 2 at 2778 to 3736, 0 from 3738; `0x50a2e8` 1 at 1572 to 3966.
  - *The final life:* player 1's last life is lost at frame 2778, the frame the credit byte goes from 1 to 2. A gate of the credit byte equal to 1 (the first version of this table) shut on that frame, so `event.life_lost.p1` and `event.hit.p1` could not fire for the last life and the heart row never showed 0. The gate now stays open through the continue count (2778 to 3676, the lives word 0), so the 1 to 0 drop is inside it. The continue count therefore reads as playing, with no hearts.
- *Derived events, in the table:* `event.life_lost.pN` (the lives word falling), `event.hit.pN` (the game has no health bar, so a hit is a life lost) and `event.shot.pN` (the ammo word falling). The game's own hit timer was not looked for.

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **all settings, game and coin, are in the backup SRAM at `0x1D00000`; the EEPROM stays empty** (0 words programmed). TEST MENU rows: MEMORY, T.G.P., INPUT, OUTPUT, SOUND, C.R.T., GAME ASSIGNMENTS (7th from the top; the cursor starts on EXIT), COIN ASSIGNMENTS (8th), GUN SETTING, BOOKKEEPING, BACKUP DATA CLEAR, EXIT. DIFFICULTY NORMAL to MEDIUM HARD and LIFE 4 to 5 (GAME ASSIGNMENTS), CREDIT TO START 1 to 2 and COIN/CREDIT SETTING #1 to #2 (COIN ASSIGNMENTS) were set. The record has two copies, "SEGA" at `0x00` and `0x80`: a changed value is written at once into the first copy (bytes `0x15`, `0x10`-`0x12`, `0x30`, `0x31`), and leaving each page rewrites the header, checksum and second copy (`0x08`-`0xFC`). No I/O board record is used. A start with only that `sram.bin` shows every changed value on both pages, so `sram.bin` keeps them (`SRAM_TITLES`: right).
- *Confirmed (by running it):* other SRAM writes: in attract a running counter in `0x104`-`0x189` (6 bytes every 16 frames; *unconfirmed* what it counts) and one 96-byte write at `0x400`-`0x45F` (*unconfirmed*: possibly a default ranking table); after a coin and start, bookkeeping-like bytes (about 24 more, `0x104`-`0x1DC`). A game over and a name entry were not reached.
