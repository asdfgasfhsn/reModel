# Pilot Kids (`pltkids`, Model 2B-CRX, 1998)

Status: **plays** (listed; the launcher's Model 2B group, with a poster and
bezel), checked in scripted runs: boot, the attract mode in 3D, textured
(the Psikyo logo, the story scenes in the toy room, the demo play, the
title and the score ranking), coin-start into stage 1 (Dad's Room) to its
boss, game over, the continue countdown, the ranking and back to the
attract mode, with sound. Not yet played by hand. Psikyo's horizontal
shooter for two players, "developed and distributed under licence by
SEGA" (title screen, ©1998). On the board model it needed nothing new
after `zerogun`: the i960 keeping the interrupt table it was initialised
with, and an answer from the keyed protection device, checked once at
boot.

`pltkids.zip` also holds its clone `pltkidsa`, the Model 2A version:
its own program pair `epr-21281.pr0/.pr1`, with the 2A board's TGP and
rasteriser ROMs (`opr-14742a`-`14747`, `mpr-16310`-`16312`). Only the
parent is supported; the clone isn't listed.

## What's known

- *Confirmed (ROM, then by running it):* the manifest verifies (21
  chips). The board is **Model 2B-CRX**: the program writes both SHARCs'
  host windows (`0x8C0000` and `0x840000`) and the 2B sound UART
  (`0x9C0000`), and boots, uploads and runs both SHARC programs on the 2B
  board model. The chips have Psikyo's names: program `epr-21285a.15/.16`
  (1 MB, the only 2B program pair); main data `.da0/.da1` at `0x2000000`;
  polygons `.tp0/.tp1`, `.tp2/.tp3`, `.tp4/.tp5`, `.tp6/.tp7` (even chip
  the low half: those pairings make by far the most sane floats, 0.88-0.89
  against 0.18-0.85 for any other, and `.tp6/.tp7` 0.55, against at most
  0.53); textures `.tx1/.tx0` and `.tx3/.tx2` (**the odd chip the low
  half**, as `dynamcop`'s higher-numbered chip is: with `.tx0` low the 3D
  draws in flat colours, with `.tx1` low it is fully textured); sound
  program `.sd0`; samples `.sd1` to `.sd4` (2 MB each). No copro data
  ROMs. The emulator's .dat was used only as a catalogue of which file
  names and CRCs belong to the parent and which to the clone.
- *Confirmed (from the game's own test menu):* Psikyo's test menu
  (Display Check, Input Check, Sound Check, Game Setting, Exit) has **no
  memory test**, so the layout is confirmed only by the game drawing and
  playing right: textured 3D, the 2D screens and the attract all as they
  should look.
- *Unconfirmed:* the sample order. It is the chips' numbering, and the
  data agrees: read as 8-bit samples (the bytes of each 16-bit word
  swapped, as the sound board reads them), the end of `.sd1` runs on
  smoothly into the start of `.sd2` (from -1, 1 to 3, 3, 3), `.sd2` into
  `.sd3` and `.sd3` into `.sd4`, and `.sd1` starts with silence. The
  sound program's sample table wasn't found to check it against.
- *Confirmed (from the code, then by running it):* the boot copies ROM
  `0x50000-0xFFFFF` to RAM at `0x550000` and runs it there (so the code
  at ROM *x* runs at *x* + `0x500000`), as `zerogun` does from `0x40000`.
  Before that it copies its PRCB to `0x500000`, reinitialises the i960
  with it (an IAC, ROM `0x62C`, the message at `0x570`) and then clears
  `0x500000-0x54FFFF`, the new PRCB included (ROM `0x708`). Before the
  i960 kept the interrupt table it was initialised with (`zerogun`'s
  change, `i960::Cpu::int_table`), the first vblank interrupt read a
  table address of 0 from the cleared PRCB and jumped to 0 (frame 120).
- *Confirmed (from the code, then by running it):* the **keyed protection
  device** `dynamcop` and `zerogun` use, checked **once, at boot**. The
  routines are in the program ROM (`0x15660` writes 0 to `0x1D9000A`,
  `0x156A0` sends a block, `0x15750` makes a request), called from the
  code in RAM at `0x5518A8`-`0x5518E8`: a 12-byte block from RAM
  `0x5822F0` (each halfword byte-swapped) to `0x1D80000`, then offset 0
  to `0x1D90008` and key `0x7140` to `0x1D9000C`, one discarded read of
  `0x1D9000E`, then four halfwords, polling bit 0 of `0x1D90000` (busy)
  clear after each. The 8 bytes are compared with RAM `0x5518C8` (ROM
  `0x518C8`), which reads `98-PILOT`. A mismatch sets `0x5092D4`, which
  four places in the game test (ROM `0x158B0`, `0x6DA44`, `0x6E4F4`,
  `0x6E8C8`), the middle two drawing a random number with it
  (*unconfirmed* what each spoils). Nothing else calls the request
  routine. What the device computes is *unknown*; the board model answers
  the key with the bytes the game expects
  (`romset::ProtectionInterface::Keyed`). In coin-start runs `0x5092D4`
  is written only with 0.
- *Confirmed (from the game's own Input Check, by running it):* port 0
  (`0x1C00002`) COIN 1 `0x01`, COIN 2 `0x02`, TEST `0x04`, SERVICE
  `0x08`, START 1 `0x10`, START 2 `0x20`; port 1 (`0x1C00004`) player 1
  and port 2 (`0x1C00006`) player 2: SW-1 `0x01`, SW-2 `0x02`, DOWN
  `0x10`, UP `0x20`, RIGHT `0x40`, LEFT `0x80`, each lit on the screen
  by its bit. Ports 1/2 `0x04` and `0x08` light nothing. SW-1 shoots;
  SW-2 drops a bomb (one of the stars under the score goes). The test
  menu: test enters, the stick moves, SW-1 picks; RIGHT+SW-1 leaves the
  Input Check.
- *Confirmed (by running it):* `coin-start` (one coin, start, then a shot
  every 4 frames and a bomb every 500) starts stage 1 at once (no
  character select for one player): over the desk,
  the bookshelves and cupboards, the brick wall with the toy train, the
  boss helicopter, then GAME OVER, CONTINUE?, the score ranking and the
  attract mode. Standing still, the boss wins.
- *Confirmed (by running it):* the attract draws in 3D, textured, and its
  demo plays.
- *Confirmed (by running it):* the copro and geometrizer SHARC programs
  are its own copro program and `zerogun`'s geometrizer code (code hash
  `8c502dffb7ce9a1e`), which the native geometrizer implements
  (`docs/hw/geometrizer-2b.md`, "Psikyo's version"): `make geo-check
  GAME=pltkids` is identical over 5,156 frames of a coin-start run (100.3M
  raster words), a frame 0.88 ms against the interpreted SHARC's 13.1.
  `make run` writes both programs to `out/pltkids/sharc-*.bin`; both run
  with no fault and no host error.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x55CF3C`-`0x55CF4F` (ROM `0x5CF3C`), a poll of the video
  status's frame bit (`0x98000C` bit 2) counting passes in r4: 82.1% of a
  coin-start run's instructions are skipped (`make bench GAME=pltkids`:
  state hash `9372c575ce6c52d6`, with an `eeprom.bin` from an earlier
  run; the same with `--no-idle-skip` and after a save and load, `make
  state-check GAME=pltkids`, whose audio matches too). Interpreted it
  runs at about 1.1x real time, the SHARC geometrizer being most of it.
- *Confirmed (by running it):* **recompiled** (`make recomp
  GAME=pltkids`): 2,013 of the copro's 4,096 uploaded words and 3,224 of
  the geometrizer's, but only 6,287 i960 instructions (1,845 blocks): as
  on `zerogun`, the recompiler reaches only the program ROM, and the game
  runs most of its code from the copy in RAM, which stays on the
  interpreter (`docs/recompiler.md`). `make lockstep GAME=pltkids
  RECOMP=1` runs 400M instructions of a coin-start run identical (both
  SHARCs recompiled), and the bench run gives the same state hash at
  4.17x real time.
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=pltkids`, up held from frame 2107 of a coin-start run; also from
  1807 and 2407): the picture changes in the first frame that can read
  it, so `input_lag` and `run_ahead_max` are 0. (The shot can't be
  measured that way: the coin-start script already fires every 4 frames.)
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board runs
  as on the other 2B games; a coin-start run recorded with `--audio` (72
  s) is silent for the first 15 s (the Psikyo logo and the first story
  scenes), then plays: -47 to -29 dBFS RMS in 5 s windows, -31.7 over
  the run (peak -13.4), so `volume_db` is 0. The attract alone sends few
  sound commands (18 bytes in its first 70 s); play sends many.
  *Unconfirmed:* by ear.

## The fourth polygon pair (2026-12-31)

`mpr-21267.tp6`/`21271.tp7` are read late in a game. *Confirmed (by
running it):* with the fighters held (`poke=0x532a74:3:b`) and the shot
button rapid, a run goes on through stages 1-7 and into a second round
(the HUD's `2 : 1` to `2 : 4`). The pair read nothing up to frame 56,000
(partway through stage 7) and 18,522 bytes between frames 56,000 and
84,000; nothing in the 16,000 or so frames after that. *Unconfirmed:*
which scene draws it, and so whether those models come out whole (the
snapshots, 4,000 frames apart, looked right but may not show them). To
pin it down, repeat that stretch from a save state with snapshots every
few hundred frames.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the title is a page. The picture is dimmed at
GAME OVER by a checkered rectangle a little wider than 4:3; it goes on to the wide
edges. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

Surveyed for the tile-sky seam (`docs/games/daytona.md`, "Wide views: the sky seam"): rendered at 32:9
(`--aspect fit --hud edges`) in play and the top half judged by eye. *Confirmed (by looking):* nothing to fix. The scenes are 3D (a room's walls, toys); in wide views the 3D scene ends in black at the sides (the 3D layer's own edge, not a tile sky). No tile backdrop in the frames seen.

## Next

1. Play it by hand, and player 2.
2. The sound by ear, and the sample order against the sound program.
3. Later stages: the coin-start script stands still and loses to stage 1's
   boss.
4. What the protection device computes, and what `0x5092D4` spoils.
5. (Built as a variant: `pltkidsa`, `docs/variants.md`. Its stall on the survey's manifest was the MB86234's register-count repeat; it plays stage 1 to game over. The brown banding in some frames is not checked against the 2A board.)

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/pltkids.txt`. Found by running the game in reModel's own tools (the `idle` tour in `crates/romset/src/games/tours/pltkids.txt`, `make ram-search`, `remodel ram show`, states at marks drawn with `run --load-state`), in stage 1 at the default settings; *unconfirmed* in the later stages.

- *Confirmed (by running it, 2026-12-22), in the table:* **fighters** (the lives), a byte at work RAM `0x532a74` for player 1: 3 at the start, one less when a fighter is lost, 0 at the game over. The `idle` tour reads 3 at frames 1300 to 3600, 2 at 3800 and 4000, 1 at 4200 to 4800 and 0 at 5200. The HUD under "1P" shows a row of spare planes one fewer than the word (two at 1600 to 3600, one at 4000, none at 4500, drawn from states at marks); the byte `0x532c98` is that spare count. The scale 0 to 3 is the game's FIGHTERS setting at its default; a changed setting would have another maximum (*unconfirmed*). The events `event.life_lost.p1` and `event.hit.p1` (no health bar: a hit is a fighter lost) are derived from it.
- *Confirmed (by running it, 2026-12-22), in the table:* the play gate `game.playing` and `.p1` is the byte `0x2001e5` (low work RAM) equal to 1. The first version of this table gated on the fighters word above 0, which is wrong: the fighters word reads 3 in the attract demo (frames 3050 to 4880, 13890 to 15720 and 19310 to 21140 of a no-input run), so that gate was open for about 1,800 frames of each demo cycle, and it also shuts on the frame the last fighter is lost.
  - *Attract evidence:* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples; five windows of about 1,800 frames where the attract shows the demo or other screens, three of them with the fighters word at 3): `0x2001e5` reads 2 at frames 40 to 90 (the boot), 255 at 100 to 170 and 0 at every other sample outside the windows, and 7 inside them (3090 to 4880, 8510 to 10300, 13930 to 15720, 19350 to 21140, 24770 to 26560): never 1.
  - *Play evidence:* the 14,000-frame idle tour (a coin at 1100, start at 1250), read every 20 frames: `0x2001e5` is 0 to 1300, 1 from 1320 to 6160 and 0 after (7 in the next demo, from 9420 to 11200); fighters 3 at 1260 to 3660, 2 at 3680, 1 at 4180, 0 from 5140 (read every frame at the end: 1 to 0 at 5139 with the byte 1). A run with the coin at 6000 and the start at 6150 (after the first demo): the byte 1 at 6240 to 8340, 0 to 11580, then 7 in the demo; the last fighter lost at 7340, inside the gate.
  - *Final loss:* the last fighter's loss (1 to 0) is inside the gate, so `event.life_lost.p1` and `event.hit.p1` fire and the bar reads 0 through the continue count, which reads as playing. There is no fighter select: the start press goes to the stage 1 intro (black, then "Emma's Room" in pictures at 6200 and 6250), and the gate opens about 70 to 90 frames after it. Siblings `0x2001a5` and `0x200225` read the same, but `0x2001a5` is 1 at frames 40 to 90 after power-on, so it is not used. `0x532464` was tried and rejected (0 through the idle tour's play, 2 from the first demo on, 3 only in a play after a demo). It is a byte found by search, not a named flag (*unconfirmed* what it counts). Stage 1 only.
- *Not in the table:* **player 2** (a `duo` run with two coins and both starts at the same frame read the same words as one player, so player 2's fighters were not seen and no `.p2` is given), and **ammo** (the shot does not run out; the bombs, the stars under the score, are not the gun's ammo and were not searched for), so there is no `event.shot`.

## Settings persistence

- *Confirmed (by running it, `remodel run` with scripted stick and button input, issue #19 audit):* the settings are in the **EEPROM only**. GAME SETTING (the test menu's fourth row; LEFT and RIGHT change a value; EXIT asks "Save Setting?" and SHOT on Yes writes) holds the coin and game settings together: FIGHTERS (4), DIFFICULT (Difficult) and COIN-1 (2 coins 1 credit) were changed, saved, and were back after a restart from `eeprom.bin` alone. The SRAM did not change when a setting did (only its boot-time write).
- *Confirmed (by running it):* no SRAM write in attract or over a `coin-start` game (0 bytes changed after frame 1250), so nothing a cabinet's battery would keep appears to be there. *Unconfirmed:* a game over was not reached, so high-score writes are not ruled out.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* the test menu (Display Check, Input Check, Sound Check, Game Setting, Exit). Result: has **no memory test**.
