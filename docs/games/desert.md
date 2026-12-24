# Desert Tank (`desert`, the original Model 2, 1994)

Status: **plays** (listed; the launcher's Model 2 group, with a poster and
bezel). The third game on the original Model 2 board
(`Board::Model2`, [`docs/hw/model2.md`](../hw/model2.md)), after
[`daytona`](daytona.md) and [`vcop`](vcop.md). The title screen reads
"©1994 SEGA / MARTIN MARIETTA".

## What's known

- *Confirmed:* the manifest verifies (28 chips of `desert.zip`). The
  emulator's .dat was used only as a catalogue of the set's file names;
  the chips' roles come from the data and the run.
- *Confirmed (by running it):* the program is **512 KB** as `vcop`'s,
  `.12/.13` then `.14/.15` (the second pair holds 34 KB of code, run from
  `0x40000`); the boot record at 0 (PRCB `0xC0`, first IP `0x860`,
  interrupt table `0x3640`).
- *Confirmed (by running it):* main data `.10/.11`, `.8/.9`, `.6/.7`
  packed from `0x2000000` as `daytona`'s and `vcop`'s; the TGP program
  (2,024 words) is uploaded and runs with no unknown word or external
  access.
- *Confirmed (by running it):* boot shows the settings ("GAME SYSTEM":
  one coin a credit, COUNTRY JAPAN, ADVERTISE SOUND ON, DIFFICULTY DESERT
  EASY, CANYON EASY), then the title and attract.
- *Confirmed (from the data, then the pictures):* **the polygon ROMs pair
  `.16` with `.21` and `.17` with `.20`**, not as `daytona`'s (`.16/.20`,
  `.17/.21`). Joining two chips' 16-bit halves into 32-bit words, the share
  of words that read as floats of a sane size (exponent within 2^+-20) is
  0.89 for `.16/.21` and `.17/.20` against 0.74 and 0.30 for `daytona`'s
  pairing and about 0.1 for a pair the wrong way round (the same measure
  gives 0.90 for `daytona`'s own `.16/.20` and `.17/.21`, 0.89 for `vcop`'s
  `.16/.20`). With `daytona`'s pairing the attract and play drew the
  ground and sky but every model as slivers and streaks; paired so, the
  tank, the dunes, the pylons and buildings draw. The chips are as the
  catalogue names them; which pair holds the low 4 MB is *unconfirmed*
  beyond the pictures being right with `.16/.21` first.
- *Confirmed (from the data):* the TGP's data ROM is the two 512 KB
  EPROMs `epr-16981.28` (low half) and `epr-16980.29`: so paired it begins
  with a 4x4 identity matrix of floats, as `daytona`'s `.28/.29`.
- *Confirmed (from the game's own input test, by running it):* TEST MODE
  (BOOKKEEPING, GAME SYSTEM, INPUT TEST, OUTPUT TEST, SOUND TEST, TGP
  TEST, MEMORY TEST, BACKUP RAM CLEAR, EXIT: RED up, BLUE down, START
  selects; the service switch also moves down). INPUT TEST lists, and
  the scripts lit:
  - register 8 (port 0): CHUTE 1 `0x01`, CHUTE 2 `0x02`, TEST `0x04`,
    SERVICE `0x08`, START `0x10`, VR1 (BLUE) `0x20`, VR2 (GREEN) `0x40`,
    VR3 (RED) `0x80`;
  - register 9 (port 1): SHIFT `0x01`, MACHINE GUN `0x10`, CANNON `0x20`;
  - analog channel 0 HANDLE, 1 ACCEL, 2 TURRET (each shown raw, `80` at
    the model's rest).
  *Confirmed (by running it):* SELECT A MISSION takes the handle ("choose
  by steering": above `0x80` moves to EXPERT, the right) and the pedal
  selects ("SELECT!"); the start button, the triggers and the lever don't.
  **SHIFT is the drive lever**: with it clear the tank starts with
  "REVERSE" shown and makes no headway with the pedal down (the scene
  stays put); set, it drives forward along the track. The manifest gives it as a two-position latched lever
  (`Shifter`: Forward, and Reverse as neutral). In play the handle above
  `0x80` turns the tank right. *Unconfirmed:* the handle's and turret's
  travel, which way the turret turns, and the pedal's rest value (taken as
  0, as `daytona`'s).
- *Confirmed (by running it):* `coin-start` (one coin, start, the pedal on
  SELECT A MISSION, then the lever forward, the pedal down, the machine
  gun every 10 frames and the cannon every 60) plays the desert mission:
  the tank drives along the track, shoots, scores, reaches the first
  checkpoint ("TIME EXTENSION", 69,000 points by frame 4,500) and takes
  damage until its armour is low ("危険").
- *Confirmed (by running it):* the idle loop is the wait for the next
  frame at `0x2FC1C`-`0x2FC23` (a byte the vblank handler changes, polled
  until it differs). The game is busy: about a quarter of a run's
  instructions are skipped.
- *Confirmed (by running it):* **sound** on the original board's sound
  board (`sound::PcmBoard`, `epr-16985.7`, the same driver and addresses):
  the first MultiPCM, one 2 MB chip (`.32`), plays with bank 1 (its
  banked samples' loops fit `.32`'s second MB: a mean jump of 4.2 against
  12.5 in its first), the second (`.4`, `.5`) with banks 1 and 2. In a
  coin-start run the music starts at about 10 s and the effects follow
  the shooting. *Open:* at boot the host sends `F8 F8 FF` and then nine
  more bytes at once; `FF` restarts the sound program, which keeps its
  interrupts masked for about 93 ms while it clears its RAM, and eight of
  the nine bytes are overrun (`vcop`'s link has no overrun). Lost
  on the hardware too, or the UART or the restart is quicker than the
  model's: *unconfirmed*. Not checked by ear.
- *Confirmed (by running it):* **input lag** (`make input-lag GAME=desert`:
  the handle at `0xD0` from frames 2505 and 3505 of a coin-start run): the
  picture changes in the first frame that can read it, so `input_lag` and
  `run_ahead_max` are 0.

- *Confirmed (by running it):* **steering**: with the handle held at `0x40`,
  `0x60`, `0xA0` or `0xC0` from the first checkpoint the tank turns (the
  compass arrow in the HUD follows), keeps its armour up, and the score goes
  on from 69,000 to 91,000 with the time extensions. Held straight the
  tank runs into the track's wall and runs out the clock ("TIME OVER", the
  results screen, the victors' table, attract).
- *Confirmed (by running it):* **the canyon (EXPERT) mission**: holding the
  handle above `0x80` until the pedal selects (the select screen counts down
  and takes whichever is highlighted) starts it: canyon walls, a crane and
  a bridge, "WRONG WAY" when off the course, the armour and the clock run
  out, the tank is destroyed ("GAME OVER").
- *Confirmed (by running it):* sound over a 3-minute canyon run: never
  silent after the first 10 s, peak 32,767 once (2 samples clipped in 3 min),
  rms 1,200-5,400.
- *Unconfirmed:* the keyboard's feel for the handle (the keys snap it to
  full lock; `daytona`'s wheel has a key ramp, `AnalogInput::key_ramp`, not
  added here).

## Next

1. The whole desert mission to its end, and the canyon, with a script that
   steers along the track (neither mission has been driven to its last
   checkpoint).
2. The turret's direction and travel, the handle's travel.
3. The boot bytes the sound board overruns (above).
4. The OUTPUT TEST (lamps) and the motion cabinet (not needed to play).

## Link play (survey)

- *Confirmed (by running it):* the GAME SYSTEM page (COIN/CREDIT SETTING, COUNTRY, ADVERTISE SOUND, DIFFICULTY for the
  desert and canyon stages) has no link setting and a coin-start run never touches the link slot: no link play. See `docs/hw/link-board.md` section 14.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the armour and gun temperature
bars are at depth 0.2 and the map's markers at 0.552 (0.556 on the second map
seen), all in window 0 with the scene. The bars have no tiles under them and go
by their third, the side their labels go to; the markers move with the map,
which is tiles.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* SCORE and its number are one line on the left:
the number is two cells from the compass but far from its label. The VICTORS table is in
the middle, and the title is a page. The backdrop beside the title and the mission
select is a bright blue; their sides are black. (`--aspect 21:9 --hud edges`;
`docs/play.md` has the rules.)

## Wide views: the sky

- *Done (`model2::sky`, `SkyLayout::Sectors`; `Game::sky`):* `SkySpec { map: 2, slots:
  [0x2200000, 0x2300000, 0x2380000], sectors: 8, first_row: 6 }` loads the 3 panoramas found.
  `make sky-check GAMES=desert` (coin-start, frames from 1,500): the map held the 36-row
  panorama at `0x231E564` (index 1) in 6,245 of 6,784 frames, a shift was found in 6,238, and
  386,265 of 386,384 carried view columns (99.97%) equal the ROM's. The 18-row panorama loads
  (rows from its header; `first_row` 6 as for the others is *unconfirmed* for it: it was not
  met). 32:9: the cloud streaks beside the frame, which the map's repeat drew a second time,
  are now only where the panorama has them; the gradient is the same. A small change, as the
  seam was; 4:3 and hashes unchanged.


- *Confirmed (by running it, 32:9, frames 2,500-7,500 of a coin-start run):* the blue sky
  gradient and its small cloud streaks are plane B's scrolled tile map, **map 2** (HSCROLL[2]
  `0xB`-`0x167`, VSCROLL[2] `0x2009`), behind the 3D dunes and buildings. The map is streamed
  by the same library routine as `daytona`'s and `bel`'s (one column of 36 rows, map rows
  6-41, per update, from `0x3E76C`; the structure read with sector pointers at `+8`, rows at
  `+4`, stride 32, entries from `+12`), so beyond the 4:3 frame a wide view repeats the
  512-pixel map. *No seam is visible*: the gradient is the same in every column, and the
  only art that differs is the cloud streaks near the horizon, which the repeat shows again
  without a hard edge in the frames judged. Low priority.
- *Confirmed (scanning the data ROM for that structure, then by running it):* **three
  panoramas**, 8 sectors each: `0x2220C84` (18 rows, 64 distinct columns), `0x231E564` (36 rows,
  192 distinct) and `0x23A4508` (36 rows, 245 distinct), reached from words at `0x2200000`,
  `0x2300000` and `0x2380000` (`+0` in each). In 30 map dumps the map held `0x231E564` in 27,
  every map column equal to one of its columns (100%); the others were not met (3 dumps held
  no panorama: a load). `first_row` is 6 for the 36-row panorama; for the 18-row one it was not checked.
- *Fit with `SkySpec` (now done, above):* as is, `SkySpec { map: 2, slots: &[0x2200000, 0x2300000,
  0x2380000], sectors: 8, first_row: 6 }` (the 18-row panorama has `rows` 18, which `Pano`
  takes from its sector header). The `shift` majority was not run on it.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 7 `service` presses and `start`; this test menu is RED/BLUE, the service switch moves down. Result: ROM board IC6-15 and CPU board IC12-17, 45-50, 54, 55, 58, 59 all GOOD.

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **the settings are on the I/O board, and the game saves them there** (as `daytona`). The menu has no separate coin page: GAME SYSTEM (2nd row; cursor down with the service switch or the blue button, START selects and changes) holds COIN/CREDIT SETTING, COUNTRY, ADVERTISE SOUND and the DESERT and CANYON difficulties. COIN/CREDIT SETTING #1 to #2 and DESERT difficulty EASY to NORMAL were set and the page left through EXIT: the game issued the board's save command (2) and `0x1C00200` changed. The EEPROM is never written. A second start with only the I/O record shows both values on the boot screen, so `io-settings.bin` keeps them (`Kept::of`: I/O board, right).
- *Confirmed (by running it):* the game issues the save once at boot too (with its defaults), the load twice, and command 1 every frame. The backup SRAM at `0x1D00000` is written constantly at its top end (the last 768 bytes: one byte every frame, a few more every few frames; in attract 12 bytes in blocks `0x3D`-`0x3F` differ from frame 1250), and after a coin and start block `0x3C` as well (73 bytes in all). What they are is *unconfirmed* (counters and bookkeeping, by their pattern); a game over was not reached. The player does not keep `sram.bin` for this game.

- *Fixed (2026-12-14, `docs/hw/model2.md` 6.2):* same as `daytona.md`: tile colours (sky, HUD) used to skip the tile column and be lifted with the pedestal; they now go through the column, which gives a sky gradient instead of flat blue (*unconfirmed* on hardware).

## Rumble

- The controller plays every fall of the armour while the mode byte is 0 or 1 (both below), a fall of 30 or more harder: a shot takes 5 to 8, a heavy one 50 (*confirmed* by running it, Desert mission only). The game sends no drive board anything (`docs/force-feedback.md`, section 6).
- *Confirmed (by running it):* the mode byte is 0 until the player first moves. In a mission in which nothing is touched it stays 0 to the end, with six heavy hits.
- To feel it soon: start and do nothing. The first hit, a heavy one, comes about 25 seconds into the mission (frame 3643 of a run started at 1250), the next 11 seconds later.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/desert.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, coin-start, Desert mission, 2026-12-22):* **the play gate** is the mode byte at work RAM `0x521288` at 0 or 1, with the mission clock `0x521040` above 0 (which keeps it shut for the first 19 frames after power-on, when both are 0). *Correction (2026-12-24):* it asked for exactly 1, but the byte stays 0 until the player first moves, so in a mission with nothing touched the frame showed nothing. It now opens at the briefing. The byte is 3 in attract and at the mission select, 0 at the briefing (frames 1900 to 2000), 1 from frame 2100, when the mission clock starts to fall, to the tank's destruction (read every frame: 1 to frame 6323, 3 from 6324), and 3 again at the score bonus, the rankings and the attract loop's demo flythroughs (frames 6324 to 15900; the word reads 2307, 6915 and 6403 there, low byte 3). *Correction:* an earlier version of this table gated on the mission clock `0x521040` above 0, which does not close: it reads 1681 from frame 6400 to the end of the run, and the health word reads 250 (242 at frame 10900) in the demo, so the demo moved the same words (the pitfall) and the old gate stayed open through the attract loop.
- *Confirmed (by running it):* **the armour** is the word `0x500494`, full 400, equal to the ARMOR STRENGTH bar (395 full at frame 2800; 289 about 70% at 4600; 215 about 55% at 5000; 149 yellow at 5400; 83 red at 5800; the bar turns yellow near 37% and red near 20%); read every frame at the end it is 51 to frame 6203, 1 from 6204 to 6319 (the fatal hit) and 0 from 6320, four frames before the gate shuts at 6324 (the 6300 and 6400 of the earlier notes were coarser reads of this). The fatal hit therefore fires `event.hit.p1` (51 to 1 at 6204, inside the gate) and the bar reads 0 for four frames before the gate shuts. The table gives `game.health.p1`.
- *Confirmed (by running it):* **`event.hit.p1`** is a fall of that word: the picture flashes red at each hit. The word falls from 371 to 321 at frame 4090 and the red flash shows at 4100 (frames 4070, 4080 and 4085 show none) and again at 4160, where it falls to 313; it falls to 305 at 4180.
- *Confirmed (by running it), not in the table yet:* the view lamps (output register 15: view1 `0x08`, view2 `0x10`, view3 `0x20`, steady for the current view).
- *Confirmed (by running it, `make run` snapshots, 2026-12-23):* **each view button chooses its view.** View 1 looks from just behind the turret, view 2 is the chase view the mission starts in, view 3 looks down from high up. A press of two frames is enough. "Next view" presses them in turn (`romset::ViewCycle`, which also reads the lamps above).
- *Left out, unconfirmed:* the mission clock as `game.time_left` (it reads 2560, 80 s, at the briefing and 2463 at frame 2200 where the screen reads 76: it rises at TIME EXTENSION, 1413 to 2643 between frames 4300 and 4400, and does not read 0 after the mission); only the Desert mission was run, so the gate and the armour are *unconfirmed* on the Canyon mission.
