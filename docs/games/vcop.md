# Virtua Cop (`vcop`, the original Model 2, 1994)

Status: **plays** (listed; the launcher's Model 2 group, with a poster and
bezel). The second game on the original Model 2 board
(`Board::Model2`, [`docs/hw/model2.md`](../hw/model2.md)) after
[`daytona`](daytona.md).

## What's known

- *Confirmed:* the manifest verifies (26 chips of `vcop.zip`: revision B's
  program `epr-17166b.12`/`-17167b.13`; `vcopa`'s revision A pair
  `epr-17166a.12`/`-17167a.13` is in the zip too, not added). The
  emulator's .dat was used only as a catalogue of which file names belong
  to which set; the chips' roles below come from the data and the run.
- *Confirmed (by running it):* **the program is 512 KB**, two pairs back
  to back: `.12/.13` at 0 and `.14/.15` at `0x40000` (code runs from both
  halves, `0x40000`-`0x7FFFF` included: the gun routines, the stage
  scripts). Unlike `daytona` its code is linked where it lies; nothing
  runs from the `0x220000` window (one stray constant). The boot record is
  at 0 (PRCB `0xB0`, first IP `0x5D0`, interrupt table `0xD00`, in the
  program ROM).
- *Confirmed (by the pictures):* main data `.10/.11`, `.8/.9`, `.6/.7`
  packed from `0x2000000` (as `daytona`'s; `.6/.7` carry the TGP program
  and the text), polygons the one pair `.16/.20`, textures the one pair
  `.25/.24`, the TGP's maths tables as every 2A set. There is no TGP data
  ROM (no `.28/.29`): the external bus's ROM is empty.
- *Confirmed (by running it):* the TGP program (2,024 words, uploaded at
  boot from `.6/.7`) runs on the MB86234 interpreter with **no unknown
  word or external access**; the game calls about 20 functions.
- *Confirmed (by the pictures):* boot shows the Japan warning, then
  attract: the AM2 logo, the demo play in 3D (the wharf, the lock-on
  sight tutorial "ロックオンサイトが敵を自動探知します。"), the title and
  rankings, textured and lit; "©SEGA 1994".
- *Confirmed (by running it):* the TGP program is `daytona`'s but for its
  last word (8,096 bytes, 4 bytes differ).
- *Confirmed (from the code, and by running it):* **the settings live on
  the I/O board** as in `daytona` (`docs/hw/model2.md` §2): a "SEGA"
  record of 128 bytes copied to SRAM `0x1D00000`. With an empty store the
  game takes its defaults, which run stand-alone (no link setting to
  change): ADVERTISE SOUND ON, COUNTRY JPN, CABINET DX, DIFFICULTY NORMAL,
  LIFE 6. Byte `0x19` (advertise sound, 0 on), `0x1B` (country, 1 JPN, 2
  EXP) and `0x21` (lives - 1) are GAME SYSTEM items, seen changing in the
  test menu; `0x1A` and `0x20` are the menu's other two (cabinet and
  difficulty by their order, *unconfirmed*); `0x24`-`0x33` the guns'
  calibration.
- *Confirmed (from the game's own input test, by running it):* register 8
  (port 0) coin 1 `0x01` (CHUTE #1), coin 2 `0x02`, test `0x04`, service
  `0x08`, START1 `0x10`, START2 `0x20`; register 9 (port 1) TRIGGER1
  `0x01`, TRIGGER2 `0x02`. The test menu: TEST MODE (BOOKKEEPING, GAME
  SYSTEM, COIN ASSIGNMENT, INPUT TEST, OUTPUT TEST, GUN SETTING, SOUND
  TEST, TGP TEST, MEMORY TEST, BACKUP RAM CLEAR, EXIT), service moves the
  cursor, test selects; test and service together leave the input test.
- *Confirmed (from the code, then GUN MARK CHECK):* **the guns** are read
  from their own registers at `0x1C00100` (`docs/hw/model2.md` §2, "The
  light gun registers"): player 1's Y and X, player 2's Y and X, 16 bits
  each, and a "sees no screen" bit a player, the layout of `hotd`'s gun
  counters, so the manifest uses the same `GunSource::Counters`. The game
  maps raw positions through the calibration in its settings to the
  496x384 view; the manifest's ranges are the defaults (player 1 X
  131-630, Y 36-425; player 2 X 128-627, Y 39-425): GUN MARK CHECK puts
  the two marks where the guns aim (raw `E8`/`7D` for player 1 at
  100, 80) and draws no mark for a gun off the screen.
- *Confirmed (from the code, by running it):* **a shot's aim is taken two
  frames after the trigger**: on the trigger the game counts four frames,
  the first of them white (the flash a light gun sees, below), and latches
  the guns' registers in the second (`0x585xx`, `0x151C`). A shot reloads when the
  "sees no screen" bit is set then, so a reload needs the gun kept off the
  screen for those frames (the coin-start script's aims and off-screen
  pulses come two frames after their triggers; a player's reload control
  holds it while pressed).
- *Confirmed (from the code, `0x25E0`, and the GAME SYSTEM screen):* the
  reload type and the enemies' look are **DIP switches** (I/O register 11,
  `0x1C00016`, bits 7 and 6), not settings: GAME SYSTEM shows them and
  skips them. Read as 0 (every switch on), the game reloads by itself
  ("AUTO RELOAD", bullets refilled about 15 frames after each shot) and
  shows "ROBOT"; the board model reads `0xFF` (every switch off, as idle
  inputs read), which gives manual reloading by shooting off the screen.
  *Unconfirmed:* how a cabinet leaves the factory.
- *Confirmed (by running it):* `coin-start` (one coin, start, a shot at
  STAGE 1 on STAGE SELECT, then shots every 20 frames at the middle and
  either side with an off-screen reload every seventh) plays stage 1: the
  bullets go down a shot at a time and come back on the off-screen shot,
  enemies fall, the score rises (8,200 by frame 2,700), the lives run out
  ("CONTINUE?", "GAME OVER") and attract carries on (the tutorial "サイト
  が赤に変わると敵に撃たれます。", the title, the ranking).
- *Confirmed (by running it):* **two players**: two coins, START1 and
  START2 put both in the game (two HUDs, each with its own cylinder and
  lives), and player 2's gun and trigger shoot and reload as player 1's.
- *Confirmed (by running it):* **sound** on the original board's sound
  board (`sound::PcmBoard`, `epr-17170.7`): the program runs as
  `daytona`'s, the first MultiPCM plays the music with bank 2 and the
  second the effects and voices with bank 1. The first MultiPCM's ROMs are
  two 1 MB chips in 2 MB sockets ([`multipcm.md`](../hw/multipcm.md),
  "Sockets"): packed back to back, bank 2 read past their end and the
  music's banked instruments were silent.
  - *Confirmed* (issue #60): `epr-17171.8` is the second program chip, at
    68000 `0x80000` ([`model2.md`](../hw/model2.md) §5). It holds the
    sequences of music tunes `08`-`10` (`ae 1f 08` to `ae 1f 10`),
    including stage 2's (`0c`). Without it that stage had no sound at all:
    the sequencer read the first chip's code as notes and, depending on
    when the game's next command arrived, crashed the sound CPU.
  *Unconfirmed:*
  checked by the key-ons and levels, not by ear against a cabinet.
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x9124`-`0x9137`, a poll of the video status's frame bit
  (`0x98000C` bit 2) as `hotd`'s: 77% of a coin-start run's instructions
  are skipped.
- *Confirmed (by running it):* **input lag** (`make input-lag GAME=vcop`,
  the trigger held from frames 1810, 2010 and 2510 of a coin-start run):
  the picture changes in the first frame that can read it (the flash, in
  the 2D layer), so `input_lag` and `run_ahead_max` are 0.
- *Clones:* `vcopa` (revision A: `epr-17166a.12`/`-17167a.13`, the rest
  shared) is in the zip; not added.

- *Confirmed (by running it):* **stages 2 and 3** (MEDIUM, a quarry, and
  EXPERT, a tower block with a car park) start from STAGE SELECT by shooting
  their panels (the panels' centres are about x 98, 250 and 400 at y 190 of
  the 496x384 view) and draw and play (enemies, the sights, hostages: "MISS!
  LIFE" for a shot hostage). Sound over a 6-minute run of several credits:
  never silent, peak 18,000 of 32,767, no clipping.
- *Confirmed (by running it):* the enemies carry the game's own sights, a
  circle around each that shrinks and goes green, yellow, orange, red and
  then the enemy fires (the glass cracks, a life goes). A throwaway script
  that read the sight's circle off each rendered frame and aimed at it (not
  in the tree) got through the first areas of stage 1 and kept the game
  progressing across continues; a blind sweep of aims does not.

## Sample ROM `mpr-17175.5` (2026-12-31)

- *Confirmed (by running it):* the second MultiPCM's second chip is read
  in stage 2 and stage 3 play, with the second sound program chip
  (`epr-17171.8`, issue #60) in place. No run was listened to.

## Frame rate (30 Hz mode)

- *Confirmed (the game's writes):* `vcop` writes `1` to the video control register `0x98000C` (bit 0 = 30 Hz) and `0` to the render mode (bit 2 clear), as `vstriker` does (`docs/games/vstriker.md`, "Frame rate"). Before 2026-12-10 the model applied the mode on the 2B only, so the game stepped on every vblank, 57.5 times a second, twice its rate (issue #8: "almost double the speed"). Now the frame bit toggles, and the geometrizer starts, on every second vblank: 28.76 steps a second.
- *Confirmed (by running it and from the code, 2026-12-10):* the stage-select
  countdown. `0x5016D0` is loaded with 300 (`0x12C`) and one comes off per step
  (`0x1D58`); the screen shows `counter / 30` (`divi 30` at `0x67168`), 10 down
  to 1. With the mode ignored a step took one vblank, so a digit lasted 30
  vblanks, 0.52 s (`vcop2`'s lasts 60: it is in 60 Hz mode); with the mode on
  a digit lasts 60 vblanks, 1.04 s, the 4.3% being the refresh
  (`docs/hw/peripherals.md`). Steps counted at `0x50EE10` (the buffer
  select the wait routine at `0x9124` flips): 1,577 in a 1,725-frame coin-start run
  before, 792 after.
- *Unconfirmed:* the continue countdown (`0x50EE24`, 600, one off a step,
  shown as `counter / 60`, and 30 off a trigger press at `0xA9C4`) lasts 600 steps: 10.4 s
  before, 20.9 s now (2.1 s a digit); it is the one clock here that reads as a
  60-step-a-second design. Not measured against a cabinet, nor against
  another emulator. The vblank interrupt (the game's input reads, `0x720`)
  is kept at every vblank.
- *Confirmed (by running it, 2026-12-10):* the game does not leave the 30 Hz
  mode for the continue screen. In a 13,805-frame run (coin, start, the
  stage picked, then no shots until the lives ran out; `REMODEL_WATCH=0x50EE24`,
  interpreter) `0x98000C` was written once, `1` at boot, and the countdown
  set to 600 at frame 2,880 (`0x99EC`) came down one at a time at `0xAAF4`,
  every second frame. So 20.9 s is what the program does in the mode it
  selects. Whether a cabinet's continue lasts that long stays unconfirmed.
- *Checked against MAME 0.289 (2026-12-10, a black-box run: `-video none -nothrottle`, a Lua script reading RAM each frame; its I/O board ROMs are not in the user's set, so placeholder files were used and `vcop` itself does not run there: no step counter could be read).* So the `vcop` timing is not checked against MAME. What was checked is the same pair of writes in `skytargt` and `vstriker` (`docs/games/skytargt.md`), which step at half the vblank rate there, and `vcop2` and `hotd` as 60 Hz controls (a step a vblank). The continue countdown's 20.9 s stays unconfirmed.

## Next

1. A whole stage shot through to its boss and end (the aimed script above
   was crude: it misses enemies on roofs and ducked behind cover); no fault
   was seen, but no stage has been cleared in a scripted run.
2. The sound by ear against a cabinet (as `daytona`'s).
3. The OUTPUT TEST (lamps, `0x1C0001E`) and the gun's recoil, if any.

## Cheats

Both are work-RAM bytes of player 1's state, found with `make ram-search`
on tours (`stand-still`, `fire` in `crates/romset/src/games/tours/vcop.txt`)
and listed in `crates/romset/src/games/pokes/vcop.txt`. The HUD shows 6
lives (hearts, and "06") and a six-chamber cylinder at the start of play.

| Poke | Address | Width | Value | Label |
|---|---|---|---|---|
| `p1-lives` | `0x50ee70` | byte | 6 | Player 1 never loses a life |
| `p1-ammo` | `0x50ee38` | byte | 6 | Player 1 infinite ammo |

- *Confirmed (by running it):* lives. Standing still in stage 1, the byte
  read 5, 3, 2, 1 at frames 1800, 1920, 2040, 2100, where the HUD showed
  5, 3, 2, 1 hearts (the only byte that did). Held at 6, `lives-held` (the
  poke from frame 0) keeps it at 6 from frame 1500 to 12000 (unpoked, the
  game is over by 2400 and attract resumes), the picture at 3000-9000 is
  stage 1 with the HUD at 06 and the enemy still aiming at the gun. Holding
  it from power-on does not disturb attract or the start.
- *Confirmed (by running it):* ammo. Firing every 40 frames, the byte read
  6, 5, 4, 3, 2 (the only byte); the cylinder shows the same, and with no
  reload a "RELOAD" prompt appears. `ammo-held` reads 6 at frames
  1590-6000 firing every 20 frames, and the picture at 2000 shows a full
  cylinder and no RELOAD. With both held together a render at frame 4500 is
  still stage 1, HUD 06, cylinder full.
- *Confirmed (by running it), `vcopa` (Rev A):* the same two addresses.
  With the parent's `stand-still` and `fire` inputs (a scratch tours
  file, the same frame counts, not shipped) `0x50ee70` reads
  6, 5, 3, 2, 1, 0 at frames 1500, 1800, 1920, 2040, 2100, 2400, the
  parent's sequence, and `0x50ee38` reads 6, 4, 3, 2, 1, 0 at
  1590-2000 where `vcop` reads the same. Held (`lives-held`, `ammo-held`)
  they read 6 at every frame sampled (1500-12000 and 1590-6000), and states
  from a run holding both (frames 2000 and 4500) and from `lives-held`
  (3000 and 9000), drawn with `run --load-state`, show stage 1 with the
  HUD at 06 and a full cylinder.
- Only meaningful in play (the values are the in-play HUD's). Player 2's
  copies were not looked for (*unconfirmed*; the struct's other player is
  probably a fixed distance away, not tested).

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame coin-start
run and every 150 of an attract run, and by eye at 21:9):* the ammo cylinder is
at depth 1168.75 (1170 in the cut scenes and attract mode), the back of the bar
over the score at 1201 and its fill at 1200, in window 2, 3 or 4. No tiles are
under them. The cylinder goes with the hearts beside it (which the tutorial card
keeps in the middle), else to the left; its sides are tilted, its face is not.
The bar goes to the left like the score. The flash of the player's shot is also at
1200, so the fill moves only when it is on the bar's back. Full-screen polygons
at depth 1 (fades, letterbox bars) are not listed.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table, in the middle; the
stage select and the name entry are pages. The dimming behind the instructions, and the
red tint when hit, are a checkered rectangle over the frame and go on to the wide edges.
(`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the white
flash of frame 1401 of a coin-start run is a flat card for one frame over the scene, and
goes on to the wide edges.

## The trigger flash

*Confirmed (by running it; `vcopa`, Rev A, in a coin-start run only):* a shot turns
the picture white for **one drawn frame**, the first that reads the trigger.
Taps, a held trigger, taps 3 and 7 frames apart and two players all gave one
frame a flash. It is plane A's window mask (`0x100C000`-`0x100CBFF`), filled
with ones for that frame, which uncovers plane A's second map: one white tile
everywhere. The routine sets a counter (`0x5B1E50`) to 4 with the fill and
clears the mask in each of the next four frames, which is where an earlier
"four frames" here came from. The HUD's map and the 3D scene are drawn as
usual underneath, so leaving the mask out of the picture shows that frame
whole, HUD included. The attract mode never fills the mask (12,000 frames),
and the game's wipes fill part of it with the counter at 0.

reModel's **Trigger flash** setting (`docs/play.md`) does that, only in what
is drawn: the flash is the mask full of ones while the counter is 4
(`romset::games::trigger_flash`). *Not checked:* the test menu's gun screens,
and a real light gun, which needs the flash.

## Wide views: the sky

Investigated 2026-12 (findings only). *Confirmed (by running it, 32:9,
`coin-start` frames 2000-4800):* sky clouds in the harbour stage are plane
B's map 3 (570 distinct tiles; vscroll `0x140`) and run a few hundred
pixels past the 4:3 frame before plain blue sky begins, with no hard seam
or repeated cloud block seen. *Unconfirmed:* nothing streamed was looked
for; the stage is on rails and the camera pan is small, so a seam may
show only in other stages. No fix is asked for on this evidence.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, GAME SYSTEM changes and EXIT; issue #19):* **the game never saves its settings to the I/O board's store.** From power-on it writes the board's command register (`0x1C00040`) with 3 once (load the record) and with 1 every frame, never with 2 (save), and nothing at the buffer `0x1C00200`; the changes appear only in the SRAM at `0x1D00000` (both record copies, "SEGA" at `0x00` and `0x80`). `desert` on the same board does issue 2 and fills the buffer (`daytona` is documented as doing so). The player's `io-settings.bin` for `vcop` was therefore never written (0.18.0-0.18.4) and the changes were lost; it keeps `sram.bin` now.
- *Confirmed (by running it):* a start with the SRAM loaded (the record from a run that changed COUNTRY and DIFFICULTY) and an empty I/O store shows the changed values in GAME SYSTEM, so the game takes its settings from the SRAM when the store holds none. *Unconfirmed:* what the real board's I/O store does with the game's command 1, and whether a cabinet's store ever holds a record for this game.

- *Confirmed (by running it, settings audit, 2026-12):* `vcopa` (Rev A) does the same: command 3 once and 1 every frame, never 2, and a test-menu change shows only in the SRAM (bytes `0x1A`/`0x1B`). Other SRAM writes: a few bytes in block `0x100` in attract, and blocks `0x100`, `0x200` and `0x800` in a coin-start game (counters and bookkeeping; no game over reached, so high scores are *unconfirmed*).

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 9 `service` presses and `test` (the TEST MODE list; MEMORY TEST is ninth). Result: ROM-board IC6-15 and CPU-board RAM IC12-IC59 all GOOD.

- *Fixed (2026-12-14, `docs/hw/model2.md` 6.2):* same as `daytona.md`: tile colours used to skip the tile column before the pedestal lift and now go through it; small here (1.4% of a play frame; *unconfirmed* on hardware).

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/vcop.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-21), now in the table:* **lives** `0x50ee70` and `0x50ee74` (0 to 6; 6, 5, 3, 2, 0 at frames 1500 to 3000 of the stand-still tour; the heart row shows 5 at 2110), **ammo** `0x50ee38` and `0x50ee3c` (0 to 6, one a shot, the fire and duo-fire tours) and the events derived from them: `event.life_lost.pN` and `event.hit.pN` (no health bar: a hit is a life lost; the game's own hit timer at `0x50ee80` is set to 60 in the same step) and `event.shot.pN`.
- *Confirmed (by running it):* the play gate is a byte per player at work RAM `0x50ee30` (player 1) and `0x50ee34` (player 2), 1 while that player's credit is in play and 2 through the continue count, 0 in attract and after. The table gives `game.playing.p1` and `.p2` from them, as the range 1 to 2.
  - *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), reads 0 for both bytes and both lives words at every sample, so the gate stays shut.
  - *Final loss (2026-12-22):* the last life goes two frames before the byte changes: in the stand-still tour (read every 2 frames) the byte is 1 from 1302, the lives go 1 to 0 at 2880, the byte becomes 2 at 2882 and 0 at 4082; in the duo-still tour player 2's last life goes at 2856 (byte 2 at 2858), player 1's at 2936 (byte 2 at 2938), and both bytes are 0 at 4138. A gate of the byte equal to 1 would shut two frames after the loss; the range 1 to 2 holds it open through the continue count, so `event.life_lost` and `event.hit` fire for the last life.
- *Confirmed (the lives are now in the table, above):* lives (`0x50ee70`, `0x50ee74`), the hit timer (`0x50ee80`, `0x50ee84`, 60 falling), ammo (`0x50ee38`, `0x50ee3c`, 6) and the start lamps (output register 15: start `0x04`, start 2 `0x08`).
