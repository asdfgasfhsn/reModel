# Gunblade NY (`gunblade`, Model 2B-CRX, 1995)

Status: **plays** (listed; the launcher's Model 2B group, with a poster and
bezel), checked in scripted runs: boot, attract, coin-start, the mission
select and the first area of the EASY mission with the mounted gun,
sound. Not yet played by hand. Sega's helicopter door-gun game for two
players; on the 2B board model it needed nothing new.

## What's known

- *Confirmed (ROM, then the memory test):* the manifest verifies (all 17
  chips of `gunblade.zip`, Rev A). The board is **Model 2B-CRX**: the
  program writes both SHARCs' host windows (`0x8C0000` and `0x840000`)
  and the 2B sound UART (`0x9C0000`), and boots, uploads and runs both
  SHARC programs on the 2B board model. Program `epr-18988a.15/.16`
  (1 MB, the only program pair); main data `.11/.12` at `0x2000000` and
  `.9/.10` at `0x2800000`; polygons `.17/.21` then `.18/.22`; textures
  `.27/.25`; copro data `.29/.30` on the copro SHARC's external bus, as
  `indy500`'s (32-bit floats so paired, `.29` low, e.g. 1.0, 500.0, -30.0,
  1000.0 at the start; *unconfirmed* that the copro program reads them);
  sound program `.31`; samples `.32` then `.34` (8 MB from the 68000's
  `0x800000`, as `topskatr`'s two 4 MB chips; *unconfirmed*: by analogy,
  not checked against the sound program's sample table). The test menu's MEMORY TEST shows IC 9-14,
  79-84, 88 and 89 all GOOD in this layout. The chips' roles came from the
  numbering of the other 2B sets and their contents; the emulator's .dat
  was used only as a list of file names.
  *Unconfirmed:* why IC 13 and 14 (the second program pair's sockets,
  empty in this set) test GOOD.
- *Confirmed (by running it):* the copro SHARC program is its own (6,958
  words as uploaded); the geometrizer's (3,117 words, code hash
  `15393321f266b9cf`) is the shared 2B one, so the native geometrizer
  runs it: `make geo-check GAME=gunblade` compares 5,164 frames of a
  coin-start run with the SHARC, 0 differ (native 1.6 ms a frame against
  23.2 ms interpreted). `make run` writes both programs to
  `out/gunblade/sharc-*.bin`; both run with no fault and no host error.
  The boot warning says "used only in Japan"; the title screen says
  ©SEGA 1995.
- *Confirmed (by running it):* the attract draws in 3D, textured: the
  New York streets, the S.A.A.F. helicopter on its pad, the harbour, the
  rankings over gameplay. Nothing is read outside the known map but one
  write and one read of `0x1C00200` at boot (the original Model 2 I/O
  board's buffer, `docs/hw/model2.md` §2; unmapped on 2B), which it
  doesn't wait on (*unconfirmed* what it is probing for).
- *Confirmed (from the game's own input test, by running it):* port 0
  (`0x1C00002`) COIN CHUTE #1 `0x01`, #2 `0x02`, TEST `0x04`, SERVICE
  `0x08`, START 1P `0x10`, START 2P `0x20`; port 1 (`0x1C00004`) TRIGGER
  1P `0x01`, 2P `0x02`. The guns are **potentiometers on the ADC**, as on
  `bel`: GUN X is analog channel 0 for 1P and 1 for 2P, GUN Y channel 2
  for 1P and 3 for 2P (the input test shows each channel's raw value). The test menu (MEMORY TEST, INPUT TEST, OUTPUT TEST, SOUND
  TEST, C.R.T. TEST, GAME ASSIGNMENTS, COIN ASSIGNMENTS, AIM SET,
  BOOKKEEPING, BACKUP DATA CLEAR, EXIT): service moves the cursor, test
  selects. One coin a credit by default.
- *Confirmed (by running it):* a shot shows **no white frame**, unlike `vcop`,
  `vcop2` and `hotd`: the guns are potentiometers and need none. Its
  full white frames (2480, 2585 and 3118 of a coin-start run) are 3D polygons,
  the game's explosions.
- *Confirmed (by running it):* **aiming.** With a fresh EEPROM's
  calibration the crosshair moves right as X grows and down as Y grows;
  its centre, measured from pictures with the gun at 17 positions, is
  linear in Y (about 2.87 pixels a step) and nearly so in X (about 4.0
  pixels a step near the left edge, 3.5 near the right). The manifest's
  ranges (X 113-242, Y 30-164 across the 496x384 view, a least-squares
  fit) put it within 4 pixels of the aimed point. Player 2's gun takes the
  same ranges (*unconfirmed*: not measured). AIM SET recalibrates (pull a
  trigger to start); not tried.
- *Confirmed (by running it):* there is **no reloading**: the gun fires
  while the trigger is pulsed, with no ammunition shown, so the manifest's
  reload controls only fire.
- *Confirmed (by running it):* `coin-start` (one coin, start, a shot at
  EASY on SHOOT TO SELECT YOUR MISSION, then shots every 4 frames at the
  middle and either side in turn) flies in by helicopter and plays the
  first area, Times Square: enemies hit and downed, the clock past 76
  seconds by frame 6,450 with all three lives. With the gun left at rest
  (aimed low left) the first area ends in "DAMAGED", CONTINUE? and game
  over, and attract carries on. Without a shot the mission select picks
  after its countdown.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x6A65C`-`0x6A673`, a poll of the video status's frame bit
  (`0x98000C` bit 2) counting passes in g0, as `hotd`'s and `indy500`'s:
  82.3% of a coin-start run's instructions are skipped (`make bench
  GAME=gunblade`: state hash `8f1a6b60319ffe13`, with an `eeprom.bin` from
  an earlier run; the same with `--no-idle-skip` and after a save and
  load, `make state-check GAME=gunblade`). Interpreted it runs at 0.8x
  real time on the SHARC geometrizer, 6.8x with the native one (the
  player's default).
- *Confirmed (by running it):* **recompiled** (`make recomp
  GAME=gunblade`): 96,146 i960 instructions in 15,529 blocks, 6,842 of the
  copro's 6,958 words and 2,987 of the geometrizer's 3,117. `make lockstep
  GAME=gunblade RECOMP=1` runs 400M instructions of a coin-start run
  identical (i960 and both SHARCs recompiled), and the bench run gives
  the same state hash at 2.36x real time on the SHARC geometrizer.
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=gunblade`, the trigger held from frames 2207, 2407 and 2807 of a
  coin-start run, the aim held still): the picture changes in the first
  frame that can read it, so `input_lag` and `run_ahead_max` are 0.
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board runs
  as on the other 2B games; a coin-start run recorded with `--audio` (114
  s) is silent through the boot and the first attract scenes (18 s), then
  never silent: mean -20.7 dBFS, peak -4.8 dBFS, so `volume_db` is 0.
  *Unconfirmed:* by ear.

## Next

1. Play it by hand, and player 2.
2. A mission played through to its end: the coin-start script is blind.
3. The sound by ear, and the sample order against the sound program's
   sample table.
4. AIM SET, and what `0x1C00200` is for.

## Wide views: the sky

- *Confirmed (by running it, 32:9, frames 2,000-8,000 of a coin-start run):* the sky between
  the buildings is 3D and continues across the 4:3 frame's edges; the tile maps hold only the
  HUD (map 0, a few rows) and a short band, with no scroll. The data ROM holds no
  `daytona`-style panorama. Nothing to do.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/gunblade.txt`. All found by running the game in reModel's own tools (the tours in `crates/romset/src/games/tours/gunblade.txt`, `make ram-search`, `remodel ram show`, a state at a mark drawn with `run --load-state`), in area 1 at the default settings; *unconfirmed* in the other areas and in a linked game.

- *Confirmed (by running it, 2026-12-22), in the table:* **player 1's lives** at work RAM `0x540114`, 0 to 3 (3 at the start at the default settings; the number may be a test-menu setting, *unconfirmed*: only ADVERTISE SOUND and GAME DIFFICULTY were changed there). The `still` tour (the gun left off the screen) reads 3 at frames 1500 to 2400, 2 at 2600, 1 at 2800 and 0 at 3000; the pictures show three hearts at 2000 to 2400, one at 2800 and the continue screen at 3000. The events `event.life_lost.p1` and `event.hit.p1` (no health bar: a hit is a life lost) are derived from it. A word at `0x53f9e8` is a copy set when the area starts (3, 1, 0 at 2000, 2800, 3000); it is not used.
- *Confirmed (by running it, 2026-12-22), in the table:* the play gate `game.playing.p1` is the byte `0x532d6c`, 1 or more, a count of player 1's games: 0 in attract, one more with each continue (2 at 3860 and 3 at 4460 of a run with continues, then 0 at 6345 after its game over; up to 11 seen; *correction, 2026-12-24:* the table asked for exactly 1, so the frame's signals stopped at the first continue), 1 from the start press (1260 of the `duo` tour, start at 1250; 6156 of a run with a coin at 6000 and the start at 6150) to the end of the continue count (9770 of that run, then 0), so it stays open through the last life's loss.
  - *Attract evidence:* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples; the first demo starts at 3960 and the loop repeats it), reads 0 for `0x532d6c` at every sample. The lives word reads 3 from 3960 to the end of that run, through every demo, so the gate this table first had (the lives word above 0) was open for all of it: that was the defect.
  - *Play evidence:* a run with a coin at 6000, start at 6150 and the gun off the screen from 6200, read every 4 frames from 5900 to 9500 and every 10 to 20000: the byte 1 from 6156 to 9770, then 0; lives 3 until 8168, 2 at 8172, 1 at 8532, 0 at 8724 (read every 2 frames: 1 to 0 at 8724 with the byte still 1). The `duo` tour: the byte 1 at 1260 to 4800, past player 1's last life (0 at 3310) and player 2's (0 at 3760).
  - *Final loss:* the 1 to 0 drop is inside the gate, so `event.life_lost.p1` and `event.hit.p1` fire for the last life and the heart row reads 0 through the continue count (which therefore reads as playing).
  - *Rejected:* `0x53faf0` and seven siblings in `0x53fcb5` to `0x53fd39` (1 from the start press but never cleared: they stay 1 in the demos after a first game) and `0x500947` (1 only to 7612, before the last life's loss at 8724). There is no select screen: the game goes from the start press to area 1. *Unconfirmed:* the byte in the other areas and with a changed setting.
- *Not in the table: player 2 (its lives word is known, its gate was not found), ammo and health.* Player 2's hearts are the right-hand row (a picture of the `duo` tour shows 3 and 3 at 2200, then 2 and 3 at 2450), and its lives word is `0x540154` (the `duo` tour reads 3 at frames 1500 to 3000, then 2, 1, 0 at 3300, 3600 and 4000, with player 1's at 3, 3, 2, 2, 1, 1, 0 at 1500, 2200, 2450, 2800, 3000, 3300, 3600), but with player 2 not credited it also reads 3 from the start press (the `still` tour), and no flag that is 1 only with player 2 credited was found, so it would show three hearts for a player who is not there: *left out, unconfirmed.* The game has no ammo counter on its HUD (a mounted gun; missiles were not followed) and no health bar, so `game.ammo` and `event.shot` have no source here.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* the operator settings are in the **EEPROM only**. GAME ASSIGNMENTS (sixth row from EXIT; ADVERTISE SOUND and GAME DIFFICULTY changed) and COIN ASSIGNMENTS (seventh; CREDIT TO START changed) both came back after a restart from `eeprom.bin` alone.
- *Confirmed (by running it):* the SRAM is working storage as well: from the end of the boot about 8 to 16 bytes in `0x0`-`0xDA4` change almost every frame in attract and play (with no input and no test mode, so not a setting). More bytes in blocks `0x0`-`0x2FF` and `0xC00`-`0xEFF` change during a `coin-start` game. The player does not keep it for this title; a cabinet's battery would. *Unconfirmed:* what the SRAM bytes that change in play hold (not dumped), and whether a game over was reached in the 8,200-frame `coin-start` run.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC9-14 and RAM IC79-89 all GOOD.
