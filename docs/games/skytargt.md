# Sky Target (`skytargt`, Model 2A-CRX, 1995)

Status: **plays** (listed; the launcher's Model 2A group, with a poster and bezel), checked in scripted runs:
boot, attract with its 3D flight demo and weapon screens, coin-start, the
fighter select, the carrier launch and mission 1 to its boss, continue and
game over, sound. Not yet played by hand. The fourth Model 2A game.

## What's known

- *Confirmed:* the manifest verifies (27 chips of `skytargt.zip`; the
  ramps `mpr-16310.15`, `-16311.16`, `-16312.14` are unused, as on every
  2A set).
- *Confirmed (by running it):* the program is the one pair `.12/.13`
  (1 MB). The boot record is at 0 (PRCB `0xB0`, first IP `0x5F0`,
  interrupt table `0x40BC0`).
- *Confirmed (by the pictures):* main data `.10/.11` and `.8/.9` (4 MB
  chips, a pair filling its 8 MB slot) from `0x2000000`; polygons
  `.16/.20` and `.17/.21` packed from `0x800000` as on the other 2A sets;
  textures the one pair `.25/.24`; the TGP's maths tables as every 2A
  set.
- *Confirmed (from the code and the data):* **`.6/.7` (two 512 KB EPROMs)
  are the second main data bank, at `0x6000000`** (`Role::MainDataHigh`,
  repeating through its slot), not after `.8/.9`: the game reads
  `0x6400000`-`0x646xxxx` (6,202 addresses unmapped in a 600M-instruction
  run before), and its palette code (`0x232D0`) copies the 3D polygon
  colours to palette RAM `0x1802000` from a count and list at `0x640FB5C`,
  which in `.6/.7` (offset `0xFB5C`) is a count of `0x112` and 15-bit
  colours (`0x8000`, `0xFC00`, `0x83E0`, ...). Without it every 3D polygon
  took colour 0 and drew black (the attract's flight and the weapon
  screens' fighter were missing on a black background). The other
  pairs hold `0xFFFF` and zeros there. `segawski` and `waverunr` (2C) use
  the same bank; this is the first 2A game seen to.
- *Confirmed (from the data, then by running it):* **the TGP's data ROM is
  `.28/.29` with `.28` the low half**, as `daytona`'s and unlike
  `srallyc`'s: so paired its first words are counts and floats (2, 6, 5.0,
  10.0, -10.0, -5.0, ..., 1.0, 10.0); the other way round they are float
  halves swapped. Paired as `srallyc`'s, the TGP's function `0x55` (a
  collision test over the ROM's polygon lists) read a count from garbage,
  ran a million words without waiting at every call (8,583 "stuck"
  accesses) and the attract slowed to a crawl from frame 1,362.
- *Confirmed (by running it):* the TGP program (2,859 words, hash
  `68f47ba0e7a7f9a8`) runs on the MB86234 interpreter with no unknown word
  once two encodings were added (`docs/hw/mb86234.md`): `38 imm` loads P
  (the product register) and ALU code 3 (a hypothesis: XOR). The game
  calls 27 functions in a coin-start run.
- *Confirmed (from the game's own input test, by running it):* port 0
  (`0x1C00002`) COIN #1 `0x01`, COIN #2 `0x02`, TEST `0x04`, SERVICE
  `0x08`, VIEW CHANGE `0x20`, START `0x40` (`srallyc`'s layout); port 1
  (`0x1C00004`) MACHINE GUN `0x10`, MISSILE `0x20`; STICK LR is analog
  channel 2 and STICK UD channel 0 (the screen shows the values given).
  Nothing else on the ports responds. The test menu (MEMORY TEST, T.G.P.
  TEST, INPUT TEST, OUTPUT TEST, SOUND TEST, C.R.T. TEST, GAME
  ASSIGNMENTS, COIN ASSIGNMENTS, VOLUME SETTING, BOOKKEEPING, BACKUP DATA
  CLEAR, EXIT): service moves the cursor, test selects.
- *Confirmed (by running it):* the stick at `0x80` is centred; below it
  moves the plane left (banking) and down the screen, above it right and
  up (`stickx`, and `sticky` with its pad axis and keys inverted so that
  up moves the plane up). Held left during the fighter select it picks
  another fighter. The machine gun fires while held (pulsed every ten
  frames it scored nothing; held, three hits and 4,760 points by frame
  2,500).
- *Confirmed (by running it):* two coins a credit by default ("2 CREDITS
  to 1PLAY"). `coin-start` (two coins, start, the machine gun held, a
  missile every second) reaches the fighter select, the carrier launch,
  "MISSION 1" (frame ~1,500) and its boss (a bomber, "DANGER", a time
  limit), then CONTINUE with the mission chart, game over and attract.
- *Confirmed (from the sound program's own table and the chips' contents):*
  the samples are `.31 .32 .36 .37` back to back from the sound 68000's
  `0x800000`, as `srallyc`'s and `vcop2`'s: the sample table at 68000
  `0x60AA02` (16-byte entries, 737 samples) puts samples in all four 2 MB
  slots, none crossing one, and 45 of its 121 loops repeat their first
  512 bytes after their end in this order, 28 in the next best. Sound runs
  on the SCSP board: a coin-start run's commands render (`make sound`) at
  a peak of -14.4 dBFS, RMS -29 to -36 dBFS a 5 s block, no clipping.
  *Unconfirmed:* by ear.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x379D4`-`0x379E7`, a poll of the video status's frame bit
  (`0x98000C` bit 2) counting passes in g0, as `hotd`'s: 56% of a
  coin-start run's instructions are skipped (`make bench GAME=skytargt`,
  5x real time interpreted, state hash `9a102fc85df71fbc`, the same with
  `--no-idle-skip` and after a save and load, `make state-check`). The
  game keeps settings in the EEPROM (44 words programmed), so a run's
  hash depends on `out/skytargt/eeprom.bin`.
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=skytargt`): the stick shows in the first frame that reads it (from
  frames 2207, 2507 and 2707 of a coin-start run), the machine gun a frame
  later (from frame 2507), so `input_lag` and `run_ahead_max` are 1.

## The second polygon pair (2026-12-31)

- *Confirmed (by running it):* `mpr-18414.17`/`18410.21` are read in the
  later stages: a 60,000-frame run with continues reached them (4.3% of
  the pair), and the pictures are right. Runs that stay in the first
  stages never read them.

## Frame rate (30 Hz mode)

- *Confirmed (the game's writes):* `skytargt` writes `1` to the video control register `0x98000C` (bit 0 = 30 Hz) and `0` to the render mode (bit 2 clear), as `vstriker` does (`docs/games/vstriker.md`, "Frame rate"). Before 2026-12-10 the model applied the mode on the 2B only, so the game stepped on every vblank, 57.5 times a second, twice its rate (issue #8: "almost double the speed"). Now the frame bit toggles, and the geometrizer starts, on every second vblank: 28.76 steps a second.
- *Confirmed (by running it, 2026-12-10):* the steps counted at `0x5259B8`
  (flipped by the wait routine at `0x379D4`) were 1,613 in a 1,725-frame
  coin-start run and are 809 with the mode on. Its time counters divide by
  30 (`divi 30` at `0x32204`, `0x56934`, `0x92270`, `0x92578`), as `vcop`'s do.
  *Unconfirmed:* which on-screen clock each is.
- *Checked against MAME 0.289 (2026-12-10, a black-box run: `-video none -nothrottle`, a Lua script reading RAM each frame, placeholder files for the I/O board ROM that is not in the set):* the step counter `0x5259B8` changed 812 times in the first 1,725 frames (0.47 a frame, 28 steps a second), as reModel does now (809); before the 30 Hz fix reModel had 1,613 (0.94 a frame). Controls in the same runs: `hotd` (60 Hz mode) 1,570 in MAME against 1,575 in reModel; `vstriker` (30 Hz mode) 0.49 steps a frame in MAME's match counter against 0.5. MAME's behaviour is evidence, not truth, but it agrees with the game's own writes and its `divi 30` clocks. The on-screen clock of `skytargt` was not found.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/skytargt.txt`. Found by running the game in reModel's own tools (the `idle` tour in `crates/romset/src/games/tours/skytargt.txt`, `make ram-search`, `remodel ram show`, states at marks drawn with `run --load-state`), in mission 1 at the default settings; *unconfirmed* in the later missions.

- *Confirmed (by running it, 2026-12-22), in the table:* **power** (the POWER gauge at the bottom right, the plane's health), a byte at work RAM `0x529434`, 100 full. The `idle` tour reads 100 at frames 2700 to 3800, 80 at 4000 to 4400, 20 at 4600 to 4900 and 0 at 5000; the pictures show the gauge at 100% (2700 to 3700), 80% (4200, a missile's burst) and 20% (4700), and the CONTINUE screen at 5000. It reads `0xF0` (out of range) in attract and at the fighter select, 0 through the continue count, and `0xF0` again by frame 7500. The table has it as `game.health.p1` with `valid 0 100` and derives `event.hit.p1` from its falls. A second word, `0x529430`, tracks it (0x91 and 0xFF out of play) and is not used.
- *Confirmed (by running it, 2026-12-22), in the table:* the play gate `game.playing` and `.p1` is the byte `0x527b5f` equal to 1. The first version gated on the power byte at 100 or under, which is wrong: the power byte reads 0 at frames 0 to 800 and for about 30 frames before each demo, and 60 in each demo (6710 to 7200, 13110 to 13600, 19510 to 20000, 25910 to 26400 of a no-input run), all under 100, so that gate was open at the start and for about 500 frames of each demo cycle.
  - *Attract evidence:* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples, four demo cycles): `0x527b5f` reads 0 at every sample.
  - *Play evidence:* the 9,000-frame idle tour (coins at 1100 and 1130, start at 1300), read every 10 frames: 0 to 2330 (attract, credit, the fighter select), 1 at 2340 to 6420 (the carrier launch, where the power byte reads 255 for 10 frames and then 100, through the mission, the loss and the continue count), 0 after. A run with the coins at 6000 and 6030 and the start at 6200: 1 at 7240 to 11320, the power byte 100 from 7250, 20 at 9380 to 9820, 0 from 9825 to 11750.
  - *Final loss:* the power byte falls from 20 to 0 at frame 9825 (read every frame) with `0x527b5f` at 1, inside the gate, so `event.hit.p1` fires for the fatal hit and the gauge reads 0 through the continue count (which reads as playing). The old gate also stayed open there (the byte at 0 is under 100); the new one is the right fix for the demos, not the final loss.
  - *Rejected:* `0x5245c0` (1 from the start press, but 1 in the first demo too, 3160 to 5380 of the attract run). Mission 1 only; the byte is a flag found by search, not a named one (*unconfirmed* what it counts).
- *Not in the table:* lives (the game has none) and ammo (the machine gun does not run out and the missiles' count was not found), so there is no `event.life_lost` or `event.shot`.

## Next

1. Play it by hand; listing, poster, recompiled and browser builds.
2. A mission flown to its end (the script flies straight and loses to
   mission 1's boss), and the other fighters.
3. The sound by ear; OUTPUT TEST (lamps); what VIEW CHANGE does in play.
4. ALU code 3 (XOR) checked against more of the program than the one
   use (`0xB09`).

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ACE PILOTS ranking is one table, in the
middle. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Confirmed (by running it, 32:9 and `--capture` tile RAM, coin-start to frame 6,900):* **no tile-map sky.** The sky and clouds are a 3D textured dome, the sea and islands 3D too; the tile maps are unscrolled (all scroll registers 0) and hold HUD and screen art. No hard seam seen in the sky; a faint vertical line in the clouds near the 4:3 frame's left part in one frame (a 3D texture seam, not a tile map) was not investigated. A survey only.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test` (about 3 billion instructions). Result: ROM IC6-13 and CPU board RAM GOOD. Video board RAM **IC30-33 and IC43 read BAD** until the 2A's two test-only RAMs were mapped (as `dynamcop`); with them every chip is GOOD.

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **the settings, game and coin, are in the EEPROM** (44 words programmed). TEST MENU rows: MEMORY, T.G.P., INPUT, OUTPUT, SOUND, C.R.T., GAME ASSIGNMENTS (7th), COIN ASSIGNMENTS (8th), VOLUME SETTING, BOOKKEEPING, BACKUP DATA CLEAR, EXIT. GAME DIFFICULTY NORMAL to HARD, ADVERTISE SOUND ON to OFF, CREDIT TO START 2 to 3 and COIN/CREDIT SETTING #1 to #2 were set and both pages left through EXIT. A second start with only `eeprom.bin` showed all four values, so the EEPROM alone keeps them, as the player does (no `Kept` entry).
- *Confirmed (by running it):* the backup SRAM is written constantly in its first 8 bytes (`0x5`-`0x7` nearly every frame, `0x0`-`0x7` every 16 frames or so: a counter or clock, *unconfirmed*) and, after a coin and start, a few dozen more bytes in the first 256 (bookkeeping, *unconfirmed*; a game over was not reached). The test menu's changes made no SRAM write beyond this. The player does not keep `sram.bin`, so it starts empty each launch.
