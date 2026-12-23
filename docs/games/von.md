# Cyber Troopers Virtual-On (`von`, Model 2B-CRX, 1996)

Status: **plays** (listed; the launcher's Model 2B group, with a poster and
bezel), checked in scripted runs: boot, the attract mode in 3D, textured
(the anti-drug notice, the Sega logo, the title, the demo fights), coin-start
into the machine select, the first mission (a one-on-one fight on a
platform over the sea) to a draw at time-up, the continue countdown and
back to the boot notice, with sound. Not yet played by hand. Sega's
robot-versus-robot fighter, played with two sticks. On the board model it
needed one new thing: a **communication (link) board**, which the game
checks for on every boot and, without one, refuses to start a game on (a
minimal generic stub, `romset::LinkBoard::Idle`, answers it).

`von.zip` also holds its clone `vonj`, the Japanese version: its own
program pair `epr-18664b.15/epr-18665b.16` (the US pair is `vo-prog0.usa`
and `vo-prog1.usa`), the rest of the chips shared; it is a variant of this
title (`docs/variants.md`).

## What's known

- *Confirmed (ROM, then by running it):* the manifest verifies (22
  chips). The board is **Model 2B-CRX**: the screen at boot prints "MODEL2
  BCRX", downloads both SHARC programs ("Downloading COPRO prog", "GEO
  prog") and loads texture banks 0 and 1, and the program writes both
  SHARCs' host windows. The layout: program `vo-prog0.usa/.prog1.usa` (1
  MB) then `epr-18666.13/.14` (1 MB, which holds the copro SHARC program;
  both pairs are `Role::Program`, back to back); main data `.11/.12` then
  `.9/.10` at `0x2000000` and `0x2800000`; polygons `.17/.21`, `.18/.22`
  (4 MB chips fill their 8 MB slots); textures `.27/.25`, `.28/.26` (the
  pairings the other 2B games use; the 3D draws fully textured, other
  pairings weren't tried);
  copro data `.29/.30` (2 MB each) on the copro SHARC's bus; sound
  program `.31` and samples `.32`, `.34`. `epr-18643a.7` is the link
  board's Z80 program (below), never read by the i960. The emulator's .dat
  was used only as a catalogue of which names and CRCs belong to the
  parent and which to the clone.
- *Confirmed (by running it):* the geometrizer SHARC program (3,113 words,
  code hash `1ee99ebc8a458237`) is the one `indy500` and `fvipers` upload,
  so the native geometrizer implements it (`Program::Indy500`) and
  `make geo-check GAME=von` compares it with the chip; the copro program
  (3,679 words) is its own. Both run with no fault and no host error.
- *Confirmed (from the code, then by running it):* the **link board
  check**, a routine at ROM `0xC64A0` called each time the game's mode
  logic restarts (ROM `0x1898C`):
  - It writes 0 to `0x1A14000` and `0x1A14002`, waits a frame and reads
    `0x1A14000`: bit 0 set means **no board**. The game then prints "THERE
    IS NO COMMUNICATION BOARD!" and records `0xFF` at `0x5770B0`, and
    from then on neither the test switch nor a coin starts anything: the
    first coin blanks the screen for good (the sound goes on), and the
    test button does nothing. With the board absent the slot reads as all
    ones on the board model, which is that.
  - With bit 0 clear it waits 60 frames, writes 1 to `0x1A14000` and
    waits for bit 7 of `0x1A14002` to clear, clears two 1,792-byte
    buffers at `0x5024F0` and `0x5032F0`, and prints which site it is
    from the link ID setting (`0x5770B1`): 0 "THIS IS RELAY SITE", 1
    "MASTER", 2 "SLAVE", 3 "STANDALONE MACHINE". The setting is a byte
    in the battery-backed SRAM (`0x1D00028`): the game's own defaults
    (ROM `0x22C0`) set it to 2, which the check at ROM `0x18920` turns
    into 3, stand-alone (0 gives slave, 1 master). For **stand-alone**
    it stops there: no other register is touched and `0x5770B0` stays 0,
    the single-cabinet state (*confirmed by running it:* the game then
    runs as it did on a cabinet with no link).
  - For a linked ID it goes on: waits for bit 7 of `0x1A14002` to be set,
    writes the ID to `0x1A10001`, copies half of `0x1A10012` to
    `0x1A10014`, polls `0x1A10000` for the byte 1 ("Checking Network
    Now"), reads the node total at `0x1A10003` and succeeds only on 2
    ("Network Total Nodes: 2", then "Result : Node ID = ..."); any other
    count gives "Illegal Nodes". A second cabinet is the other node; a
    button (ROM `0xEBA28`) aborts the wait.
  - The model (`model2::link`, `romset::LinkBoard::Idle`): `0x1A14000`
    reads 0 (board fitted: bit 0 clear) and `0x1A14002` reads 0 (bit 7
    clear: not busy). That is all the stand-alone path reads. A game set to
    a linked ID would wait for the board's bit 7 and a partner that never
    come, as a real cabinet with nothing plugged in. *Unconfirmed:* what
    each register bit means beyond what the code tests; the board's own
    program is the Z80 chip `epr-18643a.7`, which no code here runs (the
    i960 program never reads it; `docs/games/sgt24h.md`).
  - Other games with a link slot (`overrev`, `stcc`, `sgt24h`) are
    stand-alone with the slot empty; `von` is the first that needs the
    board fitted.
- *Confirmed (from the game's own Input Test, by running it):* port 0
  (`0x1C00002`): COIN CHUTE #1 `0x01`, #2 `0x02`, TEST `0x04`, SERVICE
  `0x08`, START `0x10` (one start button: the test has no second); port 1
  (`0x1C00004`) the **left stick** and port 2 (`0x1C00006`) the **right
  stick**, each lit by its bit: SHOT `0x01`, DASH `0x02`, DOWN `0x10`, UP
  `0x20`, RIGHT `0x40`, LEFT `0x80` (bits `0x04` and `0x08` light nothing;
  port 3, `0x1C0000C`, is read and lights nothing). The sticks are
  **digital**: 8-way levers, not analogue (*unconfirmed:* the game also
  reads all eight analogue channels, `0x1C0001E`, into RAM at `0x502490`
  every frame, but its Input Test doesn't show them and no use was found).
  The test menu (TEST MENU: MEMORY TEST, T.G.P. TEST, INPUT TEST, OUTPUT
  TEST, SOUND TEST, C.R.T. TEST, GAME ASSIGNMENTS, COIN ASSIGNMENTS,
  BOOKKEEPING, BACKUP DATA CLEAR, EXIT) opens with TEST (a press in
  attract), "SELECT WITH SERVICE BUTTON AND PRESS TEST BUTTON": service
  steps the cursor, test enters.
- *Confirmed (by running it):* `coin-start` (one coin, start, then both
  levers forward, shots and a dash) goes through the machine select and
  the mission briefing (NEXT ENEMY) into the first fight, READY, the
  timer running down from 90 against a CPU opponent, a draw at time-up,
  CONTINUE?, and back to the boot notice. The attract mode's "GO AGAINST
  OTHER PLAYER!" banner is the game's challenge prompt for a cabinet
  that could be linked. *Unconfirmed:* the outcome of the fight (the
  script doesn't aim); head-to-head play needs a second cabinet on the
  link, which isn't modelled.
- *Confirmed (by running it):* the attract draws in 3D, textured. One
  frame of mission loading shows a screen of noise (a texture bank
  uploading; *unconfirmed*, one frame).
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x29A3C`-`0x29A4F`, a poll of the video status's frame bit
  (`0x98000C` bit 2) counting passes in g0 (the game stores the count in
  `0x504C80`): about 64-71% of a coin-start run's instructions are
  skipped (`make bench GAME=von`: state hash `e0e990f07a540fe0`, with an
  `eeprom.bin` from an earlier run; the same with `--no-idle-skip` and
  after a save and load, `make state-check GAME=von`, whose audio matches
  too).
- *Confirmed (by running it):* **recompiled** (`make recomp GAME=von`):
  158,115 i960 instructions in 27,894 blocks (all it found in the program
  ROM and a coin-start run), 3,580 of the copro's 3,679 uploaded words
  and 2,983 of the geometrizer's 3,113. `make lockstep GAME=von RECOMP=1`
  runs 400M instructions of a coin-start run identical (the i960 and the
  copro SHARC recompiled; the lockstep reports the geometrizer as
  interpreted, the native one standing in for it), and the bench run gives
  the same state hash at 3.97x real time. Interpreted it runs at about
  1.2x real time. `make jit-lockstep GAME=von` (the i960 JIT beside the
  interpreter, with the copro JITs) runs 120M instructions identical.
- *Confirmed (by running it):* **input lag** (`make input-lag GAME=von`,
  the left stick held left from frame 2507 of a coin-start run in the
  first fight; also from 2907): the picture changes in the first frame
  that can read it, so `input_lag` and `run_ahead_max` are 0.
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board runs as
  on the other 2B games; a coin-start run recorded with `--audio` (54 s)
  averages -26 dBFS RMS (peak -2.1), so `volume_db` is 0. The sound
  program `epr-18670.31` carries no driver version string (the CRX_drv
  string the later games have). *Unconfirmed:* by ear.

## Controls

On the keyboard the left stick is WASD and the right stick the arrow keys;
Q and E are the left stick's shot and dash, `.` and `/` the right
stick's; C is the coin and Enter the start. On a gamepad the left stick (or the d-pad) is the
left lever and the right stick the right lever, each read as an 8-way
lever (`docs/play.md`, "Sticks as levers"); the shoulders are the shots (LB,
RB) and the triggers the dashes (LT, RT), with the face buttons doubling
them (X and A the left lever's shot and dash, B and Y the right's); Select
is the coin and Start the start. The Controls page has no
cabinet picture for twin levers (its cabinet pictures are the wheel and
pedals and the light gun): it shows the pad or the keyboard with the 17
buttons labelled.

## Next

1. Play it by hand; the twin-stick controls on a pad (unchecked on a real one).
2. Head-to-head play is done (below, "Link play"): two linked machines, in
   `link-run`, on one screen and over a network. Open: what the block's fields
   mean, and the Z80 program `epr-18643a.7`, which nothing here runs.
3. The analogue channels the game reads, and whether anything uses them.
4. The sound program's version, and the sample order against it.
5. ~~The Japanese clone `vonj`~~ (a variant: `docs/variants.md`).

## Link play

Two machines of `von` play each other: `make link-run GAME=von`, `make play GAME=von PLAYERS=2` (split screen) and
`link-net` over a network (`docs/play.md`, "Link play" and "Network link play"). The details, all *confirmed (by running it)* unless marked, are
in `docs/hw/link-board.md` section 15; in short:

- **The setting** is NETWORK LINK ATTRIBUTE (GAME ASSIGNMENTS: NOLINK, SLAVE, MASTER in the order the TEST button steps it), a byte of the
  **backup SRAM**, `0x1D00028`: 0 SLAVE, 1 MASTER, 2 NOLINK (the default; a write watch on it saw 0, 1, 2 written by the three presses). The SRAM
  holds a 0x20C-byte record (`SEGA.AM#3.VRON.`, a length, a checksum at `0x14`, the settings from `0x16`) and a copy of it; the checksum is the game's
  table-driven CRC-16 (ROM `0x3120`, section 15.1 of the board doc), which a node's record must carry or the game writes its defaults back.
- **The handshake**: writes 0, 0 to `0x1A14000`/`0x1A14002`, waits for bit 7 of `0x1A14002` (the hub's per-frame flip serves it), writes 1 to
  `0x1A14000`, writes its ID (1 MASTER, 2 SLAVE) to `0x1A10001`, polls `0x1A10000`, reads the total (it must be 2: "Illegal Nodes" otherwise).
  It never writes `0x1A14002` as a master, so the hub warns "not exactly one master" and takes node 0.
- **The block** is 0x700 bytes (1,792) at `0x1A12000` every frame, the other node's block at `0x1A12700` (`tx 0x2000`, `rx 0x2700`).
- **The match**: coin and start on both machines (the attract says "GO AGAINST OTHER PLAYER"), the machine select, and a fight in which each
  machine's robot is the other's enemy: the health bars mirror, the robots seen from opposite sides, the countdowns within 0.06 s of each other.
  To see it: `make link-run GAME=von FRAMES=5000 SHOT_EVERY=500 INPUT=coin1@1000-1004,start@1100-1104,lshot@2700-99999/6` writes both screens side by side to `out/von/frames`.
- **Free play**: COIN ASSIGNMENTS, COIN/CREDIT SETTING #27 (the third row; 26 presses of TEST from #1), saved when the test menu is left: SRAM byte `0x2A`
  1 -> `0x1B` and the flags `0x34`, `0x36` 0 -> 1; the player's and `link-run`'s `--free-play` set it (`romset::games::link`).
- **The Japanese clone `vonj`** has the same SRAM record and the same link (`VariantLink::Parent`); a linked match runs from the same inputs
  (a prompt "乱入対戦しますか?" comes before it).
- **Checks**: `make link-net-test GAMES=von` (two processes over loopback: the hashes equal `link-run`'s at D 2 and under 5% loss at D 6, the delay changes, a player
  leaving mid-fight, settings and desync cases; the strict "adaptive delay does not move on a clean link" case is relaxed for von, whose scene loads take 36 to 50 ms a frame), `make link-free-play-test GAMES=von`, `make link-record-test GAMES=von`.
- *Unconfirmed*: the meaning of the block's fields (a u16 at `0x02` equal in both nodes and changing every frame, an identity byte at `0x04`, a flag at
  `0x554`, floats for the positions), and the Z80 link board program `epr-18643a.7`, which nothing here runs.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the time box, the PLAYER and
ENEMY bars and the three weapon bars are flat polygons at depth 1, in the last
window (4, 7 or 8). The labels are tiles; a weapon bar is longer than its label
and goes with it. The red
arrow towards the opponent is on no tile element and stays where the game puts
it. The distance to the opponent is a tile text at the left and moves to the edge.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the best pilots' ranking is one table, in the
middle. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

Investigated 2026-12 (findings only). *Confirmed (by running it, 32:9,
`coin-start` frames 2000-4800, the first stage): no sky seam or repeat.* The
cloud sky and sea are 3D, continuing across the widened view; the tile maps
hold only the HUD (map 0; the other three are a single tile). No `SkySpec`
needed.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* GAME ASSIGNMENTS (seventh row from EXIT: PLAY TIME 1P STAGE 1~5 and GAME DIFFICULTY changed) and COIN ASSIGNMENTS (eighth; CREDIT TO START changed) are written to **both** the EEPROM (48 words) and the SRAM record at `0x1D00000` (blocks `0x0` and `0x200` change). Each store alone restores the settings: a restart from `eeprom.bin` with no SRAM showed all three changed values, and so did a restart from the SRAM with a blank EEPROM. Under the player's rule (EEPROM and `sram.bin` kept) they survive.
- *Confirmed (by running it):* the SRAM also changes about a dozen bytes in attract and a few more over a `coin-start` game (counters, bookkeeping). *Unconfirmed:* what the SRAM bytes that change in play hold (not dumped), and whether a game over was reached in the 8,200-frame `coin-start` run.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC9-12 and RAM IC14-30, 79-98, 150 all GOOD.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/von.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the byte at work RAM `0x5006ec` (`ge 1`): 1 from the READY before the first fight, the frame the game sets both armour gauges full (1890 of the `coin-start` tour and of the "r1" tour below, 1608 of the idle-P1 tour `coin1@1100-1104,start@1250-1254,lshot@1400-1404`), through every fight, briefing and result of the credit, 0 from the CONTINUE? screen (6606 of coin-start, 6342 of the idle-P1 tour), and 1 again from the READY after a continue (8444 of the idle-P1 tour with `coin1@6500-6504,start@6600-6604` added). It is 0 at every second frame of a 14,000-frame attract run, demo fights included. The phase byte at `0x503a00` was the first choice and is not one: it is `0xa` while a fight runs, but the attract demo passes through `0xa` for one frame a cycle (3870 and 8056 of the attract run, after 576 frames in 9), so `game.playing` would blink in attract. Phases seen, for reference: 0 to 7 attract and machine select (4 the select), 8 the NEXT ENEMY briefing, 9 READY, 0xb for two frames after a knock-out, 0x15 the decided moment (YOU LOSE, DRAW or the knock-out), 0x14 the replay, 0xc the result, 0xe CONTINUE?, 0x10 game over.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** (the armour gauge, the PLAYER and ENEMY bars) as `game.health.p1` and `.p2`, each read `over` the robot's full armour (`docs/bezels-reference.md`, the `over` scale): `0x503ca0` (player 1) and `0x5042a0` (the CPU opponent, one robot slot of `0x600` on); the word two bytes on (`0x503ca2`, `0x5042a2`) is the bar's lagging copy, and the word eight bytes on (`0x503ca8`, `0x5042a8`) the robot's full value. The bars read health over that full value (P1 900 of 1000 at frame 3000 of an idle-P1 tour `coin1@1100-1104,start@1250-1254,lshot@1400-1404` with the bar 90% full, 524 at 4750 with it 52% full; the enemy 578 of 1000 at 3750 of r1 with it 57% full, 366 of 520 at 6800 with it 70% full; the bars blink when low, seen at 34% and 44%). The full value differs by machine and by opponent: Temjin (the default) 1000, Fei-Yen 830, Dorkas 1300 (picked with the levers at the machine select: `coin1@1100-1104,start@1150-1154`, then `lright`+`rright` once or twice from 1200), and the opponents 1000, 520, 900 and 1100 in these runs, so a fixed `LO HI` scale would be wrong for most (a full bar at 52% against the second opponent); the `over` scale reads it. Checked again with the `over` scale on Fei-Yen (830 full, the "fei" tour): 690 of 830 fills the PLAYER gauge to pixel 408 at frame 3000 and 544 of 830 to 367 at 4750, of a gauge from 215 to 447, the fractions 0.83 and 0.66 exactly. Between fights (the result and the next briefing) the gauges keep the finished fight's values, real ones, until the game refills them and their full values together at the next READY.
- *Confirmed, not in the table:* **who won the fight**: `0x503a6c` goes 0 to 1 when player 1 wins (frame 5948 of r1, a knock-out of the first opponent), `0x503a70` when the CPU wins (6048 of the idle-P1 tour, time-up with P1 behind; 8988 of r1, the second opponent), and `0x503a74` either way; they go back to 0 at the next NEXT ENEMY briefing (6398 of r1; 8240 after a continue). They are not `game.wins`: each opponent is a single fight (the knock-out at 5940 goes to the replay and the next opponent, a loss or draw to CONTINUE?), a time-up draw sets both (6332 of `coin-start`, where the game shows DRAW and asks to continue), and they rise in phase 0x15, outside the gate, so `event.round_win` would not fire; widening the gate to 0xb and 0x15 would also open it in the attract's 0xb frame (12262).
- *Unconfirmed:* a per-player play gate (`game.playing.p1`/`.p2`): the cabinet has one start button and the opponent is the CPU (or, in link play, the other cabinet), so none was looked for; the signals in link play.
