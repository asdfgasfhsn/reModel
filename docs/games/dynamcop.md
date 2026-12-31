# Dynamite Cop (`dynamcop`, Model 2A-CRX, 1998)

Status: **plays** (listed; the launcher's Model 2A group, with a poster and
bezel), checked in scripted runs: boot, the attract mode in 3D (the story
scenes on the hijacked liner and the demo fights), coin-start through
PLAYER SELECT and MISSION SELECT into mission 1's fights on the ship's
deck, the continue screen, game over and back to the attract mode, with
sound. Not yet played by hand. The export release of Dynamite Deka 2; the
first game here to check the **keyed protection device** (below).

## What's known

- *Confirmed:* the manifest verifies (35 chips of `dynamcop.zip`). The
  emulator's .dat was used only as a catalogue of which file names and
  CRCs belong to the parent and which to its clones; the chips' roles come
  from the data and the run.
- *Confirmed (from the ROM):* the board is **Model 2A**: the set has the
  TGP's maths tables (`opr-14742a.45` ... `opr-14747.63`) that only
  TGP boards carry, the program uploads an MB86234 program (3,712 words)
  to the TGP's ports, and the program pair is `.12/.13` then `.14/.15` as
  on `vcop2` (PRCB `0xB0`, first IP `0x5F0`, interrupt table `0x8F4C0`).
  The ramps `mpr-16310.15`, `-16311.16`, `-16312.14` are in the zip and
  unused, as on every 2A set. The TGP program runs with no unknown word
  and no unknown external access.
- *Confirmed (from the program and the pictures):* **main data in two
  banks**, as `motoraid`: `.10/.11` and `.8/.9` (8 MB each) at
  `0x2000000`, `.6/.7` and `.4/.5` in the second bank at `0x6000000`
  (`Role::MainDataHigh`). The program holds about 4,100 words that point into
  `0x2000000-0x2FFFFFF` and 3,100 into `0x6000000-0x6FFFFFF`, against
  10-170 to each MB of `0x3000000-0x5FFFFFF` (floats and code words that
  happen to land there). With this layout everything draws textured.
- *Confirmed (by the pictures):* polygons `.16/.20 .17/.21 .18/.22
  .19/.23` (low half first, packed), textures `.25/.24` and `.27/.26` (the
  second pair in its own 8 MB slot, as `vf2`'s); no TGP data ROM.
  Each polygon pairing is the one whose 32-bit words read as sane floats
  most often (0.81-0.89, against 0.60-0.79 for the other pairings).
  Without `.27/.26` the attract and mission 1 draw differently from frame
  900 on; without `.19/.23` nothing changes in a 6,000-frame coin-start
  run, so that pair is used by later missions or not at all
  (*unconfirmed*).
- *Confirmed (from the code, `0x66A00`-`0x66BA8` and `0xB5EF0`-`0xB6080`,
  and by running it):* **a protection device at `0x1D80000`/`0x1D90000`**,
  checked twice at boot. Each check writes a 20-byte block from the
  program ROM (`0x1FFFC0`, then `0x1FFF80`) into the device's RAM at
  `0x1D80000` (halfwords, byte-swapped), its halfword offset (0) to
  `0x1D90008`, and a key to `0x1D9000C` (`0x1326`, then `0x7700`); it
  reads `0x1D9000E` once and discards it, then reads 8 halfwords from
  `0x1D9000E`, polling bit 0 of `0x1D90000` (busy) after each. The init
  writes `0x1D9000A` once (a reset, *unconfirmed*). The 16 bytes of each
  answer are compared with ROM `0xBC7F0` (binary) and `0xBC800` (an
  ASCII name). On a mismatch the game marks an error at `0x51F4B4`, fills
  64 KB of work RAM with `0xFF` and dies (an operation fault at IP 0 by
  frame 271). How the device turns a block and key into its answer is
  *not known*; the board model answers each key with the bytes the game
  compares it with (`romset::ProtectionInterface::Keyed`,
  `model2::protection`), as `doa`'s device is answered. Nothing else in
  the program touches the device. This is a different register layout
  from `doa`'s (`docs/hw/model2b.md`); whether it is the same chip is
  *unknown*.
- *Confirmed (from the game's own input test, by running it):* port 0
  (`0x1C00002`) COIN 1 `0x01`, COIN 2 `0x02`, TEST `0x04`, SERVICE `0x08`,
  1P START `0x10`, 2P START `0x20`; port 1 1P PUNCH `0x01`, KICK `0x02`,
  JUMP `0x04`, DOWN `0x10`, UP `0x20`, RIGHT `0x40`, LEFT `0x80`; port 2
  the same for player 2. Port 0 `0x40`/`0x80` and ports 1/2 `0x08` show
  nothing. The test menu (MEMORY TEST, T.G.P. TEST, INPUT TEST, SOUND
  TEST, C.R.T. TEST, GAME ASSIGNMENTS, COIN ASSIGNMENTS, BOOKKEEPING,
  BACKUP DATA CLEAR, EXIT): service moves the cursor, test selects. One
  coin a credit by default.
- *Confirmed (by running it):* `coin-start` (a coin, start, then punch
  every 20 frames and kick every 50) picks the first fighter (Bruno
  Delinger) on PLAYER SELECT, starts mission 1 ("parachute onto the ship
  from the air") and fights on the deck (score, POWER UP, enemies falling)
  until the lives run out, CONTINUE?, game over and the attract mode.
- *Confirmed (from the sound program's own table and the chips'
  contents):* **the samples are `.31 .32 .36 .37`, back to back** from the
  sound 68000's `0x800000`. The sound program `epr-20811.30` has a sample
  table at 68000 `0x60ECC0` of **12-byte** entries (start, length with
  flags in the top byte, loop start), 312 samples packed end to end
  across the 2 MB slots (three cross a slot boundary). Samples begin and
  end near silence: the mean absolute byte at the starts and ends that
  fall in each slot is 1.4-7.6 in this order's chip and 18-31 in any
  other chip, for all four slots.
- *Confirmed (by running it):* **sound**: a 180 s coin-start run renders
  with `make sound` (3,449 key-ons over all 32 slots, peak -14.4 dBFS,
  RMS -35 dBFS, no 5 s block below -47 dBFS, no clipping). *Unconfirmed:*
  by ear, and the level (`volume_db` 0).
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x71194`-`0x711A7`, a poll of the video status's frame bit
  (`0x98000C` bit 2) counting passes in g0, as `motoraid`'s:
  81% of a coin-start run's instructions are skipped (`make bench
  GAME=dynamcop`: 7.2x real time interpreted; state hash
  `4fc9232bb702240c`, the same with `--no-idle-skip` and after a save and
  load, `make state-check GAME=dynamcop`, whose audio matches too).
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=dynamcop`, held from frame 3507 of a fight): a punch shows in the
  first frame that can read it (0), a jump two frames later (2). So
  `input_lag` is 0 and `run_ahead_max` 1, as `schamp`'s and `lastbrnx`'s
  are set where one control lags and the main one doesn't.

## Where the later polygon pairs are used (2026-12-31)

All four pairs are used. *Confirmed (by running it):* the mission is the
word at `0x51F49C` (0-2), the stage `0x51F4A0` (0-3), the scene
`0x51F4A4`; the scene records hang off the table at `0xE9A70` (stage x 3
+ mission; 40 bytes a scene, 22 to 48 scenes a stage). With the three
held by `poke=`, scene by scene, the later pairs are read and the
pictures show whole models (cutscenes and fights):

| Pair | Mission / stage: scenes |
|---|---|
| `mpr-20801.18`/`20805.22` | 1/1: 30, 31; 1/2: 7; 1/3: 9, 11, 14-18; 1/4: 40; 2/2: 7, 8; 2/3: 13-17; 2/4: 13, 17, 36; 3/3: 17, 23, 24; 3/4: 40 |
| `mpr-20802.19`/`20806.23` | 1/1: 23, 25, 26; 1/2: 28-30; 1/4: 36; 2/1: 17, 19, 20; 2/2: 28, 30; 2/3: 22, 24; 2/4: 32, 47; 3/1: 21-24; 3/2: 28-30; 3/4: 36 |

Mission and stage count from 1 here, scenes from 0 as in memory; only
scenes where a run read more than 1,000 bytes of the pair are listed, and
a held scene can run on into the next.

## Clones

`dynamcop.zip` also holds its clones' program chips:

- `dyndeka2`: Dynamite Deka 2 (Japan, 2A), `epr-20922.12`/`epr-20923.13`
  in place of `.12/.13`: **supported, a variant** (`crates/romset/src/games/variants.rs`,
  docs/variants.md). *Confirmed (by running it):* its two protection answers
  (the 16-byte replies to commands `0x1326` and `0x7700`) are 0x10 lower in its
  program than the parent's, 0xBC7E0 and 0xBC7F0 (found by searching the program
  for their bytes): with the parent's addresses the game stops on "SCROLL
  ALLOCATION ERROR" with a black screen, with these it attracts and plays. Its idle
  loop is the parent's 0x10 lower (0x71184); 82.8% of a 600M coin-start run is
  skipped.
In the manifest but not playing (`plays: false`, not listed; `docs/variants.md`,
"Class C"):

- `dynmcopb`: Dynamite Cop (export, 2B), `progrom0.15`/`progrom1.16`.
- `dyndek2b`: Dynamite Deka 2 (Japan, 2B), `epr-20936.15`/`epr-20937.16`.
- `dynmcopc`: Dynamite Cop (2C), `epr-20952.15`/`epr-20953.16`.

They use the parent's data chips in the parent's roles and order and the same
keyed protection device (keys 0x1326 and 0x7700) with the replies at other ROM
addresses (0xC9220, 0xC9210 and 0xCD1C0 on); with those they boot, show their
title and reach the player select and a stage, but draw no 3D world (every object
gets the same matrix from the copro). The cause is not known.

## Next

1. Play it by hand (`make play GAME=dynamcop`), and a scripted run that
   walks and fights through mission 1 (the coin-start script stands
   still).
2. The sound by ear, and its level.
3. The other missions, two players, and the clones above.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the life bar's fill, its back and
a divider are at depth 0.05, in window 1 with the scene, and move with the
frame, which is tiles.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* INSERT COIN(S), top right, and HI SCORE with its
number, top left, are lines whose words fell in two thirds; each stays whole at its
side. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the flash of
frame 1684 of a coin-start run is a flat card for one frame, and goes on to the wide
edges.

## Wide views: the sky

- *Confirmed (by running it, 32:9, frames 2,000-8,000 of a coin-start run):* the sea and the
  sky are 3D (a textured sea, a cloud texture overhead) and continue across the 4:3 frame's
  edges; the tile maps hold only the score and power-up HUD, with no scroll. The data ROM holds
  no `daytona`-style panorama. Nothing to do.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`; the test runs for about 3 billion instructions (use 4G steps). Result: ROM board IC4-15 and CPU board IC12-17, 41-44, 65, 66 GOOD. Video board RAM **IC30-33 and IC43 read BAD** until the 2A's two test-only RAMs were mapped (`0x12810000`, 64 KB, and `0x12C00000`, 16 KB: the memory test writes and reads them, nothing else uses them); with them every chip is GOOD. See `docs/hw/model2a.md`.

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **the settings, game and coin, are in the EEPROM** (44 words programmed). The test menu does not open until about frame 1400 on this game (a test held at 1300 shows attract until then). Rows: MEMORY, T.G.P., INPUT, SOUND, C.R.T., GAME ASSIGNMENTS (6th), COIN ASSIGNMENTS (7th), BOOKKEEPING, BACKUP DATA CLEAR, EXIT. GAME DIFFICULTY 3 to 4, VIOLENCE MODE ON to OFF, CREDIT TO START 1 to 2 and COIN/CREDIT SETTING #1 to #2 were set. A second start with only `eeprom.bin` showed all four, so the EEPROM alone keeps them, as the player does (no `Kept` entry).
- *Confirmed (by running it):* the whole 16 KB SRAM is written at boot (initialisation); in attract its first 8 bytes change constantly (a counter or clock, *unconfirmed*), and after a coin and start a few bookkeeping-like writes in blocks 0 and 5 (*unconfirmed*; a game over was not reached). The player does not keep `sram.bin`.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"), from `crates/romset/src/games/signals/dynamcop.txt`. All found by running the game in reModel's own tools (2026-12-22), on the first mission with default settings; *unconfirmed* elsewhere.

- *Confirmed, in the table:* **each player's play gate**, two bytes that must both hold (a gate line of several words, `&`): the player's credit byte, `0x513a80` (P1) or `0x513a84` (P2), 0 while that player's credit is in play and 1 in attract, and the player's state byte, `0x51102e` or `0x51229a`, 12 while fighting (13 in the select screens). Neither does alone: the credit byte goes 0 at the start press with the attract demo's health still in the health word for about 400 frames (10552 to 10964 of a late-coin tour), opens for a moment for a player who is not in, and reads 0 for the first 236 frames after power-on; the state byte reads 12 in the attract demo's fights. Together they open with the health already 104: P1 at frame 1694 of coin-start (`coin1@1100-1104,start@1250-1254,punch@1400-99999/20,kick@1410-99999/50`), 10994 of the late-coin tour, 6702 after a continue; P2 at 3008 of a P2-only start and 3028 of a two-player start. They hold through the mission's second area (where the in-play words `0x555ac8`/`0x555acc` drop) and shut with the health at 0 on CONTINUE? (P1 6442). Never open at any second frame of a 30,000-frame attract run from power-on, in which the state byte reads 12 in 6,579 of the 15,000 samples, nor for a player who is not in. `game.playing` is either player's.
- *Confirmed, in the table:* **health** `0x510f74` (player 1) and `0x5121e0` (player 2) as `game.health.p1`/`.p2`, 16-bit words `0x126c` apart (the same field of each player's record): 104 (`0x68`) at a new game and after a continue, for Bruno, Eddie and Jean alike, falling with each hit, 0 when the bar is empty, which goes straight to CONTINUE? (no lives). Read against the top-left bar on coin-start: 104 full at frame 2000, 88 at 3000 with the bar about 85% full, 56 at 4000 with it about half, 34 at 5000 with about a third, 0 at 6318. While the gate is open it is never above 104 and never rises (the attract demo's words go to 116 and 112, outside the gate). `event.hit.p1`/`.p2` come from its falls, every one with the gate open.
- *Unconfirmed:* health at other difficulty settings; pickups that refill health in later missions (none seen on the first).
