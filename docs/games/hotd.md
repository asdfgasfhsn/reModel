# `hotd`

## What's known about `hotd`

The House of the Dead, a two-player light-gun game on 2C. The set is the
Japanese release (the boot warning says "used only in Japan"); the title
screen says ©SEGA 1996.

- *Confirmed (from the game's memory test):* program `.15/.16` at `0x0`
  (`.15` low) and `.13/.14` at `0x100000`; main data `.11/.12` at
  `0x2000000` and `.9/.10` at `0x2800000`; the second data bank, `.7/.8`
  at `0x6000000` and the 1 MB pair `.5/.6` at `0x6800000` (as in
  `segawski`). The memory test checks IC15, 16, 13, 14, 11, 12, 9, 10, 7,
  8, 5 and 6 in that order and passes them all. Its RAM IC54 and IC55
  are the 64 KB RAMs the board model now maps (see `docs/hw/model2c.md`; it reported them BAD before they were mapped).
- *Confirmed (from the code):* both MB86235 programs come from `.9/.10`,
  not the program ROM: the boot uploads the geometrizer's from
  `0x2F40000` (code at `0xA1C34`) and the copro's from `0x2F48000`
  (`0xA36B8`), 4 MB into that pair. Nothing about the boot path is
  special beyond that; the shared upload code just reads a different
  address.
- *Confirmed (by running it):* polygons are four pairs (`.17/.21`,
  `.18/.22`, `.19/.23`, `.20/.24`), textures two (`.27/.25`, `.28/.26`),
  copro data the 512 KB `.29/.30`, samples `.32/.34`; `epr-19720.31` is
  the sound program (CRX_drv 3.2.8 per `docs/roms.md`). The game draws
  correctly and `make sound GAME=hotd` plays a run's commands on the SCSP.
  No music board.
- *Confirmed (from the code):* boot waits on a **gun interface** behind
  I/O registers 9-13 (the upper byte lanes of `0x1C00010`-`0x1C0001C`):
  the game writes a parameter to `0x1C00014`, a command to `0x1C00012`,
  waits for `0x1C0001A` bits 2 and 3, then reads the reply from
  `0x1C00018` (and reads `0x1C00016`, unused). Commands below `0x80` write
  a device register (low bits), `0x80` and up read one back; register 0
  selects a counter, command `0x87` reads it. At boot (`0xA3750`) the game
  sets registers 1 and 8, toggles bit 0 of register 1, then streams 5 KB
  from program ROM `0xA3A00-0xA4DFF` through command `0x07`: a
  configuration image, presumably for programmable logic that times the
  guns (*unconfirmed* what the part is). Without a device answering, boot
  spins at `0xA3728` forever. reModel models only this (`model2::gun`),
  for games with guns in their manifest.
- *Confirmed (from the code, then the GUN SETTING test screen):* each frame
  `0xA38C0` reads counters 0-7 as four 10-bit values (a low byte, then two
  bits from the next counter): player 1's **Y** in 0/1 and **X** in 2/3,
  player 2's Y in 4/5 and X in 6/7 (the GUN MARK CHECK screen shows them as
  IP1X/IP1Y and IP2X/IP2Y). Counter 8 holds one bit a player (bit 0
  player 1, bit 1 player 2), read inverted into `0x51EF08` and `0x51EF24`:
  **1 means the gun sees no screen**. Reloading needs that bit: with the
  coordinates zeroed but the bit clear, an off-screen shot doesn't reload
  and the game shows its "shoot outside the screen" hint. *Unconfirmed:*
  what the real board does with the counters while a gun sees nothing
  (reModel reports 0).
- *Confirmed (from the test screens):* the game calibrates the guns
  itself (GUN SETTING: adjustment, default adjustment, manual
  adjustment). The defaults in a fresh EEPROM are X 173-596 (player 2:
  163-596) and Y 87-380, which the game maps to points about 32 pixels in
  from the view's edges. Measured on GUN MARK CHECK, the raw ranges that
  put the mark on the aimed pixel (to within a pixel) are X 141-629
  (player 2: 131-630) and Y 56-410 over the whole 496x384 view; these are
  in the manifest. A cabinet recalibrated in the test menu would want
  other values.
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bits 0/1 coin chutes, 2 test, 3 service, 4 START1, 5
  START2; port `0x1C00004` bit 0 TRIGGER1, bit 1 TRIGGER2. Nothing else
  on the ports or analog channels is used (the shared input routine reads
  the analog channels but the game ignores them). Two coins a credit by
  default ("2 CREDITS TO START").
- *Confirmed (by running it):* the coin-start script plays: it aims at
  the middle and either side in turn, fires every 20 frames and reloads
  off screen every seventh shot; shots land where aimed (impact sparks at
  the aim point, zombies hit), and the run gets through the first two
  areas before the game over. `make state-check GAME=hotd` round-trips,
  `make lockstep GAME=hotd` runs 300M instructions identical, and a
  coin-start run of 600M instructions gives the same state hash
  (`38c08a3e3591af45`, with an `eeprom.bin` from an earlier run; `0473295c9891af45` before the timers' counts were read a word higher, 2026-11-13, `docs/hw/peripherals.md`)
  recompiled and interpreted.
- Light gun input is generic (`romset::Gun`): a gun is a position in the
  view (or off screen) plus a trigger button; the manifest says where the
  board reads it (`GunSource::Counters` for this interface), its
  calibration and how it reloads. Players, the browser and `--input`
  (`gun1=x:y@from-to`, `gun1=off@...`) produce positions; see
  `docs/play.md` and `docs/web.md`.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* a shot (the trigger from frame
  3510 of a coin-start run) shows in the first frame that reads it, in the
  2D layers only (input lag 0); from frame 3907 of a run whose trigger
  stops at 3400, a frame later (1). From 3910 and 4510 nothing changed for
  16 frames (between scenes).

## The third polygon pair (2026-12-31)

`mpr-19713.19`/`19709.23`: **not reached, unconfirmed**. Scripted play
(random aim, life and ammunition held) stops at the first chapter's boss,
and no chapter variable has been found. What would reach it: the variable
(a RAM comparison across a chapter change), or aimed play that beats the
boss and goes on. That its models belong to later chapters is a guess.

## The trigger flash

*Confirmed (by running it):* as `vcop`'s (`vcop.md`, "The trigger flash"): one
white frame a shot, plane A's window mask full of ones over an untouched HUD
and scene, with the counter (a byte, `0x51EF6C`) at 4 in that frame alone.
With two guns fired close together the second one's flash can come up to three
frames after its trigger. The game fills the same mask for its story card
(frames 1259-1260 of a coin-start run, white) with the counter not at 4, so
the **Trigger flash** setting leaves that card as it is.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6129 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 9,359,810 polygon records, the flat luma recomputed from the side channel is the stream's for 9,359,810 (100.00%), one level off for 0 and further off for 0.
- no specular lighting; normals computed from the vertices in 100.00% of blocks; zero (unlit) normals on 0.00% of polygons.
- models drawn from polygon RAM in 6,322 blocks (95,438 polygons, 1.58% of blocks); no direct data.
- the light vector changes within a frame in 3157 of 6129 frames (up to 3 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 1.000 (range 1.000-1.000); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 399,028 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `hotd`, and why:
Temporal at full size; no depth buffer or smooth shading (nothing
recorded as better); smooth motion; run-ahead 0 (input lag 0, once 1).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x18D4-0x18E7` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 76.4%
  of its instructions through it, and the state hash is unchanged.

## Cheats

Found by running the game (`make ram-search GAME=hotd TOUR=idle`/`fire`, tours in `crates/romset/src/games/tours/hotd.txt`), listed in `crates/romset/src/games/pokes/hotd.txt`:

- *Confirmed:* **player 1 life**, byte `0x51ec10`, 3 at the start of a credit, one less per hit, 0 is game over. Searched in the `idle` tour (coin, start, gun held still, never fired): torches drawn 3 at frame 2300, 1 at 2700; the byte read 3, 3, 3, 2, 2, 1, 0 over frames 2250-2800. Poke `hold-life-p1` writes 3; tour `life-held` holds it from power-on: the attract loop and chapter 1 run as usual, RAM still reads 3 at frame 12000, and a rendered frame at 4000 and one near 9000 show 3 torches with a zombie in front of the player for thousands of frames (unpoked, game over by frame 3000). `0x51ec14` (also 3 to 1) follows it a little behind (likely what the HUD draws); `0x51ee12` counts 7 down to 0 under attack and is not held (*unconfirmed* meaning). Only meaningful in play.
- *Confirmed:* **player 1 bullets**, byte `0x51ec41`, 6 when full. In the `fire` tour (a shot every 20 frames, on screen) the only byte reading 6, 4, 2, 0 at frames 2250, 2290, 2330, 2370. Poke `hold-ammo-p1` writes 6; tour `ammo-held` (with life held too) shows 6 bullets and 3 torches at frame 3000 and later, shots landing and the game advancing to the street, with no reload. Only meaningful in play.
- Player 2's counterparts were not looked for.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table, in the middle, and
stays there while the credits message covers its last rows as it blinks. The letterbox
bars (rows 0 to 39 and 344 to 383, sliding in and out) and the black cards are tiles and
go on to the wide edges. The chapter card has artwork at its edges and stays. (`--aspect
21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Confirmed (by running it, 32:9, frames 2,000-8,000 of a coin-start run):* the clouds and the
  snow mountains continue across the 4:3 frame's edges; the sky is 3D, no tile sky seam. The
  tile maps hold the HUD, the title and menu screens and, at the top of the frame early in the
  attract, a black band that covers the 3D sky inside the 4:3 frame only (unconfirmed what it
  is for). The data ROM holds no `daytona`-style panorama. Nothing to do for the sky.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test` (about 3 billion instructions). Result: ROM board IC5-16 and CPU board RAM IC9-IC116 all GOOD.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the test menu's settings are in the EEPROM, and the game writes them when the test menu is left.** GAME ASSIGNMENTS (GAME DIFFICULTY MEDIUM HARD, BLOOD COLOR BLUE) set and only the page left: a restart with that `eeprom.bin` showed the defaults (NORMAL, GREEN); with the whole test menu left through its EXIT row the restart shows them as set. COIN ASSIGNMENTS (COIN CHUTE TYPE COMMON) also survived. GAME ASSIGNMENTS is the 7th row from EXIT, COIN ASSIGNMENTS the 8th. No SRAM change with any setting. The player keeps only the EEPROM, which is enough; a session ended while still inside the test menu loses the pending changes, as the cabinet would.
- *Confirmed:* SRAM writes outside the menu: block `0x0000` only, a few bytes at a steady beat (22 bytes differ from frame 1250 after 5500 frames): counters or a clock. *Unconfirmed:* what the bytes are; no game was started (it asks 2 credits, the script gave one coin), so nothing about play or high scores.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/hotd.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-21), now in the table:* **lives** `0x51ec10` and `0x51ecdc` (0 to 3; the duo-idle tour sampled every 20 frames drops player 1 from 3 to 2 between 2360 and 2380 and from 2 to 1 between 2860 and 2880, and the picture at 2400 shows two lit torches for player 1 and three for player 2), **ammo** `0x51ec41` and `0x51ed0d` (0 to 6, duo-fire) and the events from them: `event.life_lost.pN`, `event.hit.pN` (a life lost; the game's hit timer at `0x51ef60` is set at the same steps) and `event.shot.pN`.
- *Confirmed (by running it):* the play gate is a byte per player at work RAM `0x51ec04` (player 1) and `0x51ecd0` (player 2), 5 while that player's credit is in play and 4 through the continue count, then 6 (the game-over screen) and 9 or 0 in attract. The table gives `game.playing.p1` and `.p2` from them, as the range 4 to 5.
  - *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), reads only 9 (2,984 samples) and 0 (16) for both bytes, so the gate stays shut (the lives words read 1 to 3 through the demos, which is why no lives gate is used).
  - *Final loss (2026-12-22):* the last life goes two frames before the byte changes: in a two-player tour (read every 2 frames; player 2 joins with a start press at 1400) player 2's lives go 1 to 0 at 3302 and its byte 5 to 4 at 3304, player 1's lives 1 to 0 at 3548 and its byte at 3550; the bytes read 4 to 4462, 6 to 5106, then 9. A gate of 5 would shut two frames after the loss; the range 4 to 5 holds it open through the continue count, so `event.life_lost` and `event.hit` fire for the last life.
- *Confirmed (the lives and ammo are now in the table, above):* lives (`0x51ec10`, `0x51ecdc`), the hit timer (`0x51ef60`, `0x51ef64`, 89 falling), ammo (`0x51ec41`, `0x51ed0d`) and the start lamps (output port 5: start `0x04`, start 2 `0x08`).
