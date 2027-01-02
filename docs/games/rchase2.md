# Rail Chase 2 (`rchase2`, Model 2B-CRX, 1995)

Status: **plays** (listed; the launcher's Model 2B group, with a poster and
bezel), checked in scripted runs: boot, the "checking network" screen
(main board and drive board), the attract mode in 3D, textured, the mode
select, and coin-start into the first stage (the Ekkel empire's secret
weapons factory, then the mines) with the lock-on reticle, damage and
explosions, with sound. Not yet played by hand. Sega's on-rails mine-cart
shooter for one or two riders on a motion cabinet. On the board model it
needed one new device: a minimal model of its ride drive board, answering
the wire test the game runs at boot.

## What's known

- *Confirmed (ROM, then the memory test):* the manifest verifies (all 21
  chips of `rchase2.zip`). The board is **Model 2B-CRX**: the program
  writes both SHARCs' host windows (`0x8C0000`, `0x840000`) and the 2B
  sound UART (`0x9C0000`). Program `epr-18045a.15/.16` then
  `epr-18074a.13/.14` (1 MB each, 2 MB in all); main data (2 MB chips)
  `.11/.12`, `.9/.10`, `.7/.8`, `.5/.6` **packed** back to back from
  `0x2000000`, so the pairs sit at `0x2000000`, `0x2400000`, `0x2800000`,
  `0x2C00000` (the program's pointers, e.g. `0x2600000` and `0x2664540`,
  land inside the second pair and need that; in 8 MB slots they would read
  repeats of the first); polygons `.17/.21` then `.18/.22`, packed;
  textures `.27/.25`; sound program `epr-18047.31`; samples `.32` then
  `.34`. The test menu's MEMORY TEST shows IC 5-16 and IC 79-89 all GOOD in
  this layout (it doesn't tell layouts apart much: gunblade passes it with
  empty sockets). The chips' roles came from the numbering of the other 2B
  sets and their contents; the emulator's .dat was used only as a list of
  file names. *Confirmed (by running it, 2027-01-02):*
  the samples are packed too, with no gap for an empty socket 33: a
  play-through's sound commands and a run of 384 made-up ones read both
  megabytes of `.34` at `0xA00000` and nothing past `0xBFFFFF`.
- *Confirmed (by running it):* it has **no copro data ROMs** and no
  protection device. Both SHARC programs are its own uploads: the copro
  program (3,112 words) and a geometrizer program (3,040 words, code hash
  `9b6fb0e1100bf66e`) the native geometrizer runs (it is the Virtua
  Striker variant): `make geo-check GAME=rchase2` compares 5,164 frames of
  a coin-start run, 0 differ (native 1.2 ms a frame against 14.9 ms
  interpreted).
- *Confirmed (by running it):* boot shows a warning ("used only in
  Japan"), the Sega logo, then a **"CHECKING NET_WORK NOW"** screen: MAIN
  BD and DRIVE BD boxes with arrows between them, ending NET_GOOD or
  NET_BAD. With nothing answering the drive board it ends NET_BAD and the
  game stays on that screen for good.
- *Confirmed (from the game's code, by running it):* **the drive board**
  ("by network"). The vblank I/O routine (i960 `0x1B68`) writes a command
  byte from RAM `0x501D8C` to `0x1C00008` and keeps the low nibble of
  `0x1C00006`, inverted, in RAM `0x501D8D`. The check (i960 `0x16610`)
  sends eight commands in turn, three frames apart (`0x07 0x0B 0x0D 0x0E
  0x70 0xB0 0xD0 0xE0`: one nibble with a single clear bit, the other
  nibble 0) and compares each reply with `08 04 02 01 08 04 02 01`, the
  low nibble of the reply read back being the lit nibble of the command;
  it repeats this twelve times and any miss makes NET_BAD. The board model
  (`DriveBoard::RideLink`, `model2::drive::RideLink`) answers
  `(cmd | cmd >> 4) & 0x0F`; with it the check passes (NET_GOOD, about
  frame 700) and the game goes on with `0x3B`, then a command byte each
  frame (`0x2F`, `0xAF`, `0xB8`, `0xC0`, `0xC8`, `0xF8` seen in the attract
  and in play, so presumably the ride's motion state). The output test
  shows reply bits 0 and 3 as ON/OFF (i960 `0x10404`, `0x10484`).
  *Unknown:* what the real board replies to anything but the wire test
  and what the commands mean; nothing but this check was seen to read the
  reply.
- *Confirmed (by running it):* the game probes for the original Model 2 I/O
  board's buffer at boot (writes `0x4D` to `0x1C00202`, reads it back; i960
  `0x6F8`) and, if it isn't there, for a four-word ID at `0x980030`
  (`HAT`, `OKA`, `KAZ`, `KTM`, i960 `0x6A0`); neither is present here and it
  uses the 2B I/O chip path (type 2 in RAM `0x501D80`); the game runs
  the same either way.
- *Confirmed (from the game's own input test, by running it):* port 0
  (`0x1C00002`) COIN CHUTE #1 `0x01`, #2 `0x02`, TEST `0x04`, SERVICE
  `0x08`, START 1P `0x10`, START 2P `0x20`; port 1 (`0x1C00004`) SHOT 1P
  `0x01`, SHOT 2P `0x02`; bits `0x40` and `0x80` of port 0 light nothing.
  **Not a mounted gun**: each rider has a **stick** on the ADC: 1P X is
  channel 1 and Y channel 3, 2P X channel 0 and Y channel 2 (the input
  test shows each raw value, 80H at rest; it lists LEFT/RIGHT/UP/DOWN MAX as
  C0H/40H/40H/C0H). In play the lock-on reticle follows the stick: X
  high is **left**, X low right, Y high **up** (the test screen's UP MAX
  label notwithstanding), reaching the screen corners at 40H and C0H. The
  test menu (MEMORY TEST, INPUT TEST, SOUND TEST, C.R.T. TEST, GAME
  ASSIGNMENTS, COIN ASSIGNMENTS, BOOKKEEPING, BACKUP DATA CLEAR, OUTPUT
  TEST): test enters, service moves the cursor (it starts below the
  last item), test selects. A one-player ride costs 2 credits and a
  two-player ride 4 at one credit a coin, so the coin-start script puts
  in two coins. (Holding ports 0's bits 0, 1, 4, 5, 6 and 7 all at once in
  the input test left the screen frozen on the last values in one run; each
  alone is fine. *Unconfirmed* why; not looked into.)
- *Confirmed (by running it):* a shot shows **no white frame**, unlike `vcop`,
  `vcop2` and `hotd`: the sticks are potentiometers and need none.
- *Confirmed (by running it):* `coin-start` (two coins, start, then a shot
  every 20 frames, stick centred) goes through the mode select into the
  first stage: the factory yard, the mine tunnels and the collapsing
  girders, taking damage as it stands still, with FLINT's health bar; a
  second rider can join ("COMRADE WANTED" in Japanese). The attract draws
  in 3D, textured, demos and the title over the cliff-side track.
- *Confirmed (by running it):* the idle loop is the wait for the next frame
  at `0xD798`-`0xD7AF`, a poll of the video status's frame bit
  (`0x98000C` bit 2) counting passes in g0: 80.8% of a coin-start run's
  instructions are skipped (`make bench GAME=rchase2`: state hash
  `d7abe9d43f16ed78`, with an `eeprom.bin` from an earlier run; the same
  with `--no-idle-skip`, on the JIT, and after a save and load, `make
  state-check GAME=rchase2`, whose audio matches too).
- *Confirmed (by running it):* **input lag** (`make input-lag
  GAME=rchase2`, the stick held from frame 2400 of a coin-start run): the
  picture changes in the first frame that can read it, so `input_lag` and
  `run_ahead_max` are 0.
- *Confirmed (by running it):* **sound**: the 68000 and SCSP board run as
  on the other 2B games; `make sound` averages -28.5 dBFS RMS (peak -6,
  none clipped), so `volume_db` is -4 (as `schamp`). *Unconfirmed:* by ear.
- *Confirmed (by running it):* **recompiled** (`make recomp GAME=rchase2`;
  both SHARC programs too): `make lockstep GAME=rchase2 RECOMP=1` runs
  400M instructions of a coin-start run identical, and the recompiled
  bench gives the same state hash at 4.6x real time. `make jit-lockstep`
  is not needed: the JIT bench gives the same hash too.

## Aiming with a pointer

- *Confirmed (by running it, 2026-12-11, issue #34):* before this, the
  manifest had no gun for `rchase2`, so a mouse, touch or a pointer that
  shows up as a mouse (a Wiimote on a DolphinBar) did nothing, and the
  reticle stayed where the stick rest put it: the player could only steer
  it with the pad's left stick or the arrow keys. A pointer now drives
  player 1's stick channels (X channel 1, Y channel 3: `GunSource::Analog`,
  the shot button as the trigger, no reloading), and a stick or key held off
  centre wins over it for as long as it is held.
- *Confirmed (by running it):* the reticle's mapping, measured on the
  first stage with the stick held at 0xC0, 0xB0, ... 0x40 in turn for 60
  frames and the reticle's centre read from the picture (496x384 view):
  **X** 0xC0 is the left edge, 0x80 (rest) is **x = 185**, not the
  middle, and 0x40 the right edge; the left half is 2.9 pixels a step
  and the right half 4.8, so the range bends at the rest value (`Gun::
  x_knee`). **Y**: 0xC0 is the top, 0x80 is y = 191.5 (the middle) at 3.0
  pixels a step up, and 2.25 pixels a step down, which would reach y = 336
  at 0x40 (extrapolated from 0x50, which reads 299.5; the reticle shows no
  lower than about y = 320). Aimed at a
  grid of 30 points (x 20 to 450, y 30 to 330, 30 frames each) the reticle's
  centre landed within 2 pixels of the aim in the readings not spoiled by
  explosions in the same yellow, except at the left edge (an aim at x = 20
  reads 24 to 26: the bracket is clipped by the view's edge) and below
  about y = 320, where the reticle stops (aims at y = 330 read 311 to 320).
  The manifest's ranges (X 0xC0 to 0x40 with the knee at
  0.374 of the width, Y 0xC0 to 43 with the knee at 0.499) are those.
- *Unconfirmed:* player 2's stick (channels 0 and 2) with the same
  mapping; a real pointer (a Wiimote's, a light gun's) rather than the
  scripted `gun1=X:Y`; whether the in-game lock-on, which follows the
  reticle, aims correctly with a pointer in later stages (the first stage
  only was run).

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* CREDIT and its number are one line and go with
the first word, in the middle, whether or not INSERT COIN blinks right above them
(before, the line changed its third with every blink). The title is a page. (`--aspect
21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

Surveyed for the tile-sky seam (`docs/games/daytona.md`, "Wide views: the sky seam"): rendered at 32:9
(`--aspect fit --hud edges`) in play and the top half judged by eye. *Confirmed (by looking):* no tile sky. The scenery is 3D to the frame's edges (a quarry, tunnels, pipe halls), with a sliver of sky in the first scene; nothing seams or repeats at 32:9.

## Next

1. Play it by hand, and player 2.
2. The sound by ear.
3. Later stages: the coin-start script stands still and takes damage.
4. What the real drive board answers, and what the command bytes mean
   (the motion).
5. Player 2's pointer (player 2's stick has the same mapping, channels 0
   and 2, *unmeasured*); a real light gun or Wiimote through a pointer.

## Rumble

- *Confirmed (from the code and by running it):* the word `0x501EC8` runs the cart's motion scripts, which make the drive board's bytes; script 1 is a jolt, 3 a shake. The controller plays those two, lighter, and every fall of player 1's health, firmer (`docs/force-feedback.md`, sections 6 and 7.5).
- To feel it soon: start and do nothing. The first blast comes about 27 seconds after the start button, the first damage 3 seconds later.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/rchase2.txt`. All found by running the game in reModel's own tools (the tours in `crates/romset/src/games/tours/rchase2.txt`, `make ram-search`, `remodel ram show`, states at marks drawn with `run --load-state`), in the first stage at the default settings; *unconfirmed* in the other stages, at other difficulties and in a linked game.

- *Confirmed (by running it, 2026-12-22), in the table:* **health**, a byte per rider at work RAM `0x501e70` (player 1, FLINT) and `0x501e72` (player 2, MARY), 208 when full, down with each hit. The `idle` tour reads 208, 184, 164, 129, 99, 75, 25 at frames 3000, 3250, 3750, 4250, 4750, 5000, 5250, and the bar in the pictures at those frames is 1.00, 0.88, 0.79, 0.62, 0.47, 0.36 and 0.12 of its length, the same ratios; the game's DAMAGE! flash shows where it falls. Player 2's byte is 0 in a one-player ride and 208 in the `duo` tour (four coins, both starts), 202, 128, 26 at 3000, 4000, 5000 with player 2's bar nearly full, then about an eighth. After death player 1's byte reads out of range (`0xFF`, `0xFD`), so the level has `valid 0 208`. `event.hit.pN` is derived from the fall (there are no lives).
- *Confirmed (by running it, 2026-12-22), in the table:* the play gate is a byte per rider, `0x501f38` (player 1) and `0x501f3c` (player 2), 1 or more: each counts that player's rides, 0 in attract, 1 from the stage start, one more with each continue, 0 after the continue count. *Correction (2026-12-24):* the table asked for exactly 1, so the frame's signals stopped at the first continue. Their neighbours `0x501f30` and `0x501f34` open 20 frames earlier and close 790 frames earlier (7150), `0x501d95` is a third copy for player 1; `0x501f38` and `0x501f3c` are the pair used. The first version gated on the health byte in 1 to 208, which has no evidence against the attract and is shut from the moment the byte leaves its range.
  - *Attract evidence:* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples; pictures every 1,000 frames show the title, the SEGA logo and a ride through the first stage's scenery with the CREDIT line), reads 0 for `0x501f38`, `0x501f3c`, `0x501d95`, `0x501f30` and `0x501f34` at every sample. The health bytes read 0 there too (this attract does not draw the HUD).
  - *Continues (read every frame, 2026-12-24):* a two-player ride with continues reads 1, 2, 3, 4 for player 1 (frames 1273, 6060, 8760, 10260) and 1, 2, 3 for player 2 (6370, 9370, 10270). With credits left after game over the counts are not cleared at the credit screen (2 from 6100 to the end of a 13,500-frame run), so the gate also asks for the phase byte `0x501d84` equal to 9: 9 from the start of the ride through continues and players joining (1271 to 10086 of that run, 1271 to 13041 of the two-player one), 12 at game over, 8 at the credit screen, 11 as the ride is chosen, 0 to 7 and 13 in attract (every frame of a 30,000-frame run). *Unconfirmed:* the phase at the ending; only the first stages were run.
  - *Play evidence:* the 16,000-frame idle tour (coins at 1100 and 1150, start at 1250), read every 20 frames: `0x501f38` is 0 to 1270, 1 at 1280 to 7940 and 0 after; the health byte fills from 14 at 1280 to 208 at 1380. The `duo` tour (four coins, both starts at 1250), read every 10 frames: `0x501f38` and `0x501f3c` both 1 at 1280 to 7940, 0 after; `0x501f3c` reads 0 at frame 3000 of the one-player tour and 1 at frame 3000 of the duo's (found by comparing the bytes `0x501d00` to `0x501fff` of the two).
  - *Final loss:* the killing hit does not read as a drop to 0 for player 1: the health byte goes 11, 5, then `0xFF` at 5727 of the idle tour (frames read one at a time), and 3 then `0xFD` at 5720 of the duo tour. That is outside `valid 0 208`, so `game.health.p1` is absent from that frame and no `event.hit.p1` is seen for the killing blow (the last value read is 5 of 208). A gate that stays open does not change that: it is a property of the word, so the final hit of player 1 is *not* shown, and the bar disappears instead of reading 0. Player 2's byte does reach a real 0 (14 to 0 at 5044 of the duo tour) with its gate still 1, so `event.hit.p2` does fire for its last hit, and the bar reads 0 through the continue count (which reads as playing).
  - *Unconfirmed:* the bytes' meaning (found by search, not named) and the gate in the other stages.
- *Not in the table:* **lives** and **ammo** (the game has neither: a bar, and a shot that does not run out), so there is no `event.life_lost` or `event.shot`. *Unconfirmed:* the maximum 208 at other difficulties (the game's setting was left at its default).

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* the operator settings are in the **EEPROM only**. GAME ASSIGNMENTS (fifth row from EXIT; ADVERTISE SOUND and GAME DIFFICULTY changed) and COIN ASSIGNMENTS (sixth; 1PLAYER START CREDIT changed) both came back after a restart from `eeprom.bin` alone. The SRAM did not change when a setting did.
- *Confirmed (by running it):* the SRAM changes a little in attract (a few bytes in blocks `0x0`-`0x2FF`, `0xB00`, `0xD00`) and about 36 bytes over a `coin-start` game: counters or records. The player does not keep it for this title. *Unconfirmed:* what the SRAM bytes that change in play hold (not dumped), and whether a game over was reached in the 8,200-frame `coin-start` run.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC5-16 and RAM IC79-89, 14-19, 27-30, 98, 150 all GOOD.
