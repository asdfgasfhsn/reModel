# Zero Gunner (`zerogun`, Model 2B-CRX, 1997)

Status: **plays** (listed; the launcher's Model 2B group, with a poster and
bezel), checked in scripted runs: boot, attract, coin-start, the fighter
select and the first mission (Asia) to game over, with sound. Not yet
played by hand. Psikyo's vertical helicopter shooter for two players,
"developed and distributed under licence by SEGA" (title screen, ©1997).
It needed two things from the board and CPU models: the i960 keeping the
interrupt table and stack it was initialised with, and an answer from the
protection device it checks in play.

`zerogun.zip` also holds the clones: `zerogunj` (the Japanese 2B program,
`epr-20290.15/.16`) and the 2A versions `zeroguna` (`epr-20437.12/.13`)
and `zerogunaj` (`epr-20288.12/.13`), with the 2A board's TGP and
rasteriser ROMs (`opr-14742a`-`14747`, `mpr-16310`-`16312`). The
Japanese 2B clone `zerogunj` and the two 2A ones are supported as variants
(`docs/variants.md`); the 2A ones needed the MB86234's repeat with a register
count (`3C04 8034`, `docs/hw/mb86234.md`) and the board's six `opr-*` chips,
and play (mission 1 to game over; hashes in `tools/expected-variant-hashes.txt`).

## What's known

- *Confirmed (ROM, then by running it):* the manifest verifies (13
  chips). The board is **Model 2B-CRX**: the program writes both SHARCs'
  host windows (`0x8C0000` and `0x840000`) and the 2B sound UART
  (`0x9C0000`), and boots, uploads and runs both SHARC programs on the 2B
  board model. Program `epr-20439.15/.16` (1 MB, the only program pair);
  main data `.11/.12` at `0x2000000` and `.9/.10` at `0x2800000`;
  polygons `.17/.21`; textures `.27/.25` (2 MB each); sound program `.31`;
  samples `.32` then `.33` (2 MB each, *unconfirmed*: by analogy with the
  other 2B sets, not checked against the sound program's sample table).
  No copro data ROMs. The chips' roles came from the numbering of the
  other 2B sets and their contents; the emulator's .dat was used only as
  a list of file names. The test menu (Psikyo's own: DISPLAY CHECK, I/O
  CHECK, SOUND CHECK, CONFIGURING, BOOKKEEPING, SCROLL CHECK, POLYGON
  CHECK, BG CHECK, STAGE SELECT) has **no memory test**, so the layout is
  confirmed only by the game drawing right: textured 3D, the 2D screens
  and the attract's pictures all as they should look.
- *Confirmed (from the code, then by running it):* the boot copies ROM
  `0x40000-0xFFFFF` to RAM at `0x540000` and runs it there (so the code
  at ROM *x* runs at *x* + `0x500000`). Before that it copies its PRCB to
  `0x500000`, reinitialises the i960 with it (an IAC, ROM `0x63C`), and
  then clears `0x500000-0x53FFFF`, the new PRCB included, and enables
  interrupts. So the i960 **must keep the interrupt table and interrupt
  stack pointers it read at initialisation**: read live from the cleared
  PRCB, the first vblank interrupt jumped to 0 and faulted (frame 86).
  reModel's i960 now reads both at reset and at an IAC reinit and keeps
  them (`i960::Cpu::int_table`, `int_stack`), which changes no other
  game's state hash. The save state layout grew by those two words
  (`STATE_FORMAT` 2).
- *Confirmed (from the code, then by running it):* a **keyed protection
  device** on the expansion bus. At boot the game writes 0 to
  `0x1D9000A` and sends a 192-byte block (from ROM `0x6EA80`, each
  halfword byte-swapped) to the device's RAM at `0x1D80000`. In play (eleven
  places, ROM `0x4442C` the first), it picks one of sixteen requests at
  random: it writes the halfword offset of a 12-byte piece of the block
  (0, 6, ... `0x5A`) to `0x1D90008` and a 16-bit key (table at ROM
  `0x27A44`) to `0x1D9000C`, reads `0x1D9000E` once (discarded), then
  four halfwords, polling bit 0 of `0x1D90000` (busy) clear after each,
  and compares the 8 bytes with ROM `0x279A4` + 8 × the request's index.
  Two requests share a key (`0x234D`, offsets `0x18` and `0x4E`, with
  different answers), so the device is told them apart by the offset too.
  A mismatch adds 1 to a count (`0x513000`); with more than 10, the main
  loop counts on and after about 3,600 more frames calls `0x4B660`
  (*unconfirmed* what that does). What the device computes is
  *unknown*; the board model answers each (key, offset) with the bytes the
  game expects (`romset::ProtectionInterface::Keyed`,
  `docs/hw/model2b.md`). In a coin-start run the count stays 0.
- *Confirmed (by running it):* the copro and geometrizer SHARC programs
  are both its own: the geometrizer's code hash is `8c502dffb7ce9a1e`, a
  version of the family the native geometrizer implements
  (`docs/hw/geometrizer-2b.md`, "Psikyo's version"), so it runs natively:
  `make geo-check GAME=zerogun` is identical over 5,146 frames of a
  coin-start run (61.7M raster words), a frame 0.56 ms against the
  interpreted SHARC's 8.8. `make run` writes both programs to
  `out/zerogun/sharc-*.bin`; both run with no fault and no host error.
- *Confirmed (by running it):* the attract draws in 3D, textured: the
  Psikyo logo, the title, the staff roll over a city and a hangar, the
  briefing screens (USA, Europe, Asia), helicopter fights over the sea and
  a city, and the score ranking.
- *Confirmed (from the game's own I/O CHECK, by running it):* port 0
  (`0x1C00002`) COIN-1 `0x01`, COIN-2 `0x02`, TEST `0x04`, SERVICE `0x08`,
  START 1P `0x10`, START 2P `0x20`; port 1 (`0x1C00004`) player 1 and
  port 2 (`0x1C00006`) player 2: SW1 `0x01`, SW2 `0x02`, DOWN `0x10`, UP
  `0x20`, RIGHT `0x40`, LEFT `0x80`, all active low; eight DIP switches
  at `0x1C0000C` (all OFF). SW1 shoots; SW2 is the bomb (the game's tips:
  "Use a bomb when it comes to a pinch"). The test menu: test enters, the
  stick moves, SW1 picks; RIGHT+SW1 leaves the I/O check.
- *Confirmed (by running it):* `coin-start` (one coin, start, then shot
  every 8 frames and a bomb every 400) picks the gunship on the fighter
  select (APACHE, GUNSHIP, COBRA) and plays mission 1, Asia: enemies hit,
  power-ups taken, then GAME OVER, CONTINUE? and back to attract.
  *Unconfirmed:* the fighter select's TIME counts down about one a
  hundred frames, slower than a second; whether that is the game's own
  pace isn't known.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x549050`-`0x549063` (ROM `0x49050`), a poll of the video
  status's frame bit (`0x98000C` bit 2) counting passes in r4:
  78.0% of a coin-start run's instructions are skipped (`make bench
  GAME=zerogun`: state hash `8dcba7059288171d`, with an `eeprom.bin` from an
  earlier run; the same with `--no-idle-skip` and after a save and load,
  `make state-check GAME=zerogun`). Interpreted it runs at 1.64x real
  time (on the SHARC geometrizer).
- *Confirmed (by running it):* **recompiled** (`make recomp
  GAME=zerogun`): 3,371 of the copro's 4,096 uploaded words and 3,224 of
  the geometrizer's, but only 3,213 i960 instructions (898 blocks): as on
  `srallyc`, the recompiler reaches only the program ROM, and the game
  runs its code from the copy in RAM, which stays on the interpreter
  (`docs/recompiler.md`). `make lockstep GAME=zerogun RECOMP=1` runs 400M
  instructions of a coin-start run identical (both SHARCs recompiled),
  and the bench run gives the same state hash at 5.07x real time, the
  SHARCs being most of the time. On the i960 JIT (`make bench
  GAME=zerogun JIT=1`) the code in RAM is translated too (2,545 of its
  2,557 blocks) and the hash is the same, at 1.74x real time with the
  SHARCs interpreted.
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=zerogun`, left held from frame 2107 of a coin-start run): the
  picture changes in the first frame that can read it, so `input_lag` and
  `run_ahead_max` are 0 (also from 1807, 2407 and 2507; from 2207 the
  picture doesn't change within 16 frames, *unconfirmed* why: the
  helicopter may not be under control then).
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board runs
  as on the other 2B games; a coin-up and start run with shots only,
  recorded with `--audio` (72 s), is silent for the first 6 s, then plays: about -37 dBFS RMS in the
  attract, -28 in play, -29.7 over the run (peak -12.2), so `volume_db`
  is 0. *Unconfirmed:* by ear.

## Next

1. Play it by hand, and player 2.
2. The sound by ear, and the sample order against the sound program's
   sample table.
3. What the protection device computes, and what `0x4B660` does.
4. The 2A and Japanese clones.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the craft select is a page. The black bars that
open and close between scenes go on to the wide edges. (`--aspect 21:9 --hud edges`;
`docs/play.md` has the rules.)

## Wide views: the sky

Investigated 2026-12 (findings only). *Confirmed (by running it, 32:9,
`coin-start` frames 2000-4800, mission 1):* there is no sky; the missions
are a top-down 3D view. In wide views the terrain ends in black triangles
at the sides (the game sends terrain for the 4:3 frame only; *unconfirmed*:
whether that is its geometry culling), which is not a tile-map seam
(plane A's map 0 and map 2 hold only HUD and a fill). Not a `SkySpec` case.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/zerogun.txt`. Found by running the game in reModel's own tools (the `idle` and `duo` runs, `make ram-search`, `remodel ram show`, states at marks drawn with `run --load-state`), in mission 1 at the default settings. **This table is the play gate only**: nothing else was confirmed cleanly.

- *Confirmed (by running it, 2026-12-22), in the table:* the play gate (`game.playing`) is two bytes ANDed, the phase `0x5000d4` equal to 4 and `0x5024f4` equal to 1. *Correction (2026-12-24, read every frame):* until then it was the credit byte `0x5023c5` equal to 1, but that byte turns 17 as the continue screen comes up (4668 of a run with continues) and stays there, the value it has in the demos, so the signals stopped at the first continue. `0x5000d4` is 4 from the briefing to the end of the continue count, continues and two-player games included, 8 in attract from frame 145, demos included (0 and 1 before that; every frame of a 30,000-frame run with no input), 16 with a credit in, 32 at the fighter select and 64 at the course select. The gate shuts between missions (9713 to 9920 of that run). About the older gate: `0x5023c5` is 0 in attract before the first demo and 0 or `0x11` after, 1 from the start press (1260 of the `idle` tour) to 5080, and `0x11` after a two-player game over (shut). It was the whole gate in the first version, which opened at the start press and so for the fighter select (1300 to 1700), the course select (1750 to about 2700) and the mission briefing (2800): about 1,650 frames before the mission. `0x5024f4` is 1 from the mission start (2910, a black frame, the mission by 3000) to 5070, but also in the attract demos, so it is not used alone.
  - *Attract evidence:* a 30,000-frame run from power-on with no input: `0x5023c5` read every 2 frames (15,000 samples) is 0 to frame 1630 and afterwards only 0 and `0x11` (17), through every demo (15 windows of about 780 frames in which `0x5024f4` reads 1, read every 10 frames: 2420 to 3200, 3570 to 4350, 4720 to 5500, 8140 to 8920, and so on), and never 1.
  - *Play evidence:* the `idle` tour (a coin at 1100, start at 1250), read every 10 frames: `0x5023c5` 0 to 1250, 1 at 1260 to 5080, 0 from 5090; `0x5024f4` 0 to 2900, 1 at 2910 to 5070, 0 from 5080. Pictures every 50 to 100 frames of the same run: the fighter select from 1300, the course select from 1750 to about 2700, the mission 1 briefing at 2800, black at 2900, the mission from 3000 to about 4000, GAME OVER with CONTINUE? from 4400 to 4800 and the attract again at 5200. (A small "GAME OVER" in the top right corner of the mission pictures is the empty player 2 slot, not the end of the game; the CONTINUE? screen is the full-screen one from 4400.)
  - *Final loss:* none to see: this game's table has no level or event, so the gate only decides `game.playing`, and it shuts when the continue count ends. *Unconfirmed:* the same bytes in the other missions and for player 2: with both starts pressed at the same frame only one helicopter was in play, so no per-player gate was found.
- *Not in the table:* **health, lives and ammo.** The HUD has none of the three: a hit brings the helicopter down at once (the game over shows by frame 3400 of the `idle` run, about 2,100 frames after the start), the stock shown is the bombs (two icons at the bottom left) and the Lock-on Time gauge, and neither is a gun's ammo or a health bar. The bomb count was not searched for, and a bomb is not the gun's ammo, so `game.ammo` stays out; `event.hit` and `event.life_lost` have no source. *Unconfirmed:* whether a player 2 who joins later has a flag that could give `.p2`.

## Settings persistence

- *Confirmed (by running it, `remodel run` with scripted stick and button input, issue #19 audit):* the settings are in the **EEPROM only**. The CONFIGURING page (the test menu's fifth row: four DOWN presses from the top, SW1 opens it; SW1 or SW2 change a value; SAVE SETTING & EXIT writes) holds the coin and game settings together. DIFFICULTY (EASY), CREDIT MODE (Individual), COIN SLOT 1 (2 coins 1 credit) and DEMO SOUND (OFF) were changed, saved, and were back after a restart from `eeprom.bin` alone. The SRAM did not change when a setting did.
- *Confirmed (by running it):* SW1 changed DIFFICULTY but did not change CREDIT MODE or COIN SLOT 1 here; SW2 (`bomb`) did. *Unconfirmed:* why.
- *Confirmed (by running it):* the SRAM (320 bytes written at boot) is used in play: about 40 bytes in its first 256 change over a `coin-start` game (scores, bookkeeping or a ranking table). The player does not keep it for this title. *Unconfirmed:* what the SRAM bytes that change in play hold (not dumped), and whether a game over was reached in the 8,200-frame `coin-start` run.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* the test menu (Exit, Display Check, I/O Check, Sound Check, Configuring, Bookkeeping). Result: has **no memory test**.
