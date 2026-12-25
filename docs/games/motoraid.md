# Motor Raid (`motoraid`, Model 2A-CRX, 1997)

Status: **plays** (listed; the launcher's Model 2A group, with a poster and
bezel). It boots to its attract mode in 3D,
textured, and a coin-start Championship rides stage 1 to the finish
(9th) and into stage 2, to the end of the clock, the ranking and back to
the attract mode, with sound. Not yet played by hand.

## What's known

- *Confirmed:* the manifest verifies (31 chips of `motoraid.zip`). The
  emulator's .dat was used only as a catalogue of the set's file names;
  the chips' roles come from the data and the run.
- *Confirmed (by running it):* the program is `.12/.13`, 1 MB. The TGP
  program (3,147 words) is uploaded and runs on the MB86234 interpreter;
  it uses **ALU code 3**, which no other program here does, 7,142 times in
  the first 1,346 frames (`docs/hw/mb86234.md`: taken as XOR, a
  hypothesis). With it, no unknown word or external access over a
  16,566-frame run.
- *Confirmed (from the program, the data and the pictures):* **the main
  data is in two banks.** `.10/.11` and `.8/.9` (8 MB each) are at
  `0x2000000`; `.6/.7` and then `.4/.5` (1 MB, repeating in its 8 MB slot)
  are in the second bank at `0x6000000` (`Role::MainDataHigh`, as
  `segawski` and `waverunr` on 2C). The evidence: the program holds
  pointers into `0x2000000-0x2FFFFFF` and `0x6000000-0x6CFFFFF` (fewer
  than 20 to any MB of `0x3000000-0x3FFFFFF`); `.6/.7` begins with floats
  (model data) and holds about 2,600 pointers into
  `0x6000000-0x66FFFFF`; the game copies textures into video RAM from
  `0x2000000`, `0x2100000`, `0x2300000`, `0x2700000` and `0x6700000`
  (routine `0x2F990`). `.6/.7` is model data (0.05-0.08 of its bytes have
  equal nibbles, a mark of 4-bit texels) except its last MB (0.56), which
  is `0x6700000` only with `.6/.7` at `0x6000000`; the other sources, in
  `.10/.11`, score 0.39-0.89. With the
  pairs packed after `.8/.9` (`srallyc`'s layout) the game's reads there
  were unmapped (278,859 addresses in a 10,354-frame attract), and the
  canyon walls, the tunnels, the tutorial's rider and the sky drew flat or
  not at all; in the second bank all of them draw textured, and nothing
  reads unmapped memory.
- *Confirmed (from the data):* the polygon ROMs pair `.16/.20`, `.17/.21`,
  `.18/.22` (sane floats 0.89, 0.90, 0.88 against at most 0.80 for the
  others). The TGP's data ROM is `.28` (low half) with `.29`, as
  `manxtt`'s: so its first words are increasing offsets (`0xD260`,
  `0x16850`, `0x1F130`, ...), the other way round they would be
  `0xD2600000`-like. Textures `.25` (even words) / `.24`.
- *Confirmed (from the game's own input test):* TEST MENU (`test` held;
  SERVICE moves, TEST chooses: MEMORY TEST, T.G.P. TEST, INPUT TEST,
  OUTPUT TEST, SOUND TEST, C.R.T. TEST, GAME ASSIGNMENTS, COIN
  ASSIGNMENTS, VOLUME SETTING, BOOKKEEPING, BACKUP DATA CLEAR, EXIT).
  INPUT TEST lists BANK, ACCELE, BRAKE, START/VIEW, PUNCH, KICK, COIN
  CHUTE, SERVICE, TEST; holding one port bit at a time lit port 0 `0x01`
  COIN CHUTE, `0x08` SERVICE, `0x40` START/VIEW, port 1 `0x10` PUNCH,
  `0x20` KICK, and nothing else of ports 0-2 (TEST, port 0 `0x04`, leaves
  the screen). ACCELE, BRAKE and BANK are analog channels 0, 1 and 2, as
  `manxtt`'s.
- *Confirmed (by riding):* BANK below `0x80` leans the bike and turns it
  right, above it left (as `manxtt`); the accelerator at `0xE0` reaches
  360 km/h on stage 1. The keys move the bank through a `KeyRamp` (12
  frames over, 8 back), as for `manxtt`.
- *Confirmed (by running it):* two coins a credit ("CREDIT 0/2");
  `coin-start` pays two and presses START: SELECT PLAYER (Robin), SELECT
  GAME (CHAMPIONSHIP, PRACTICE: the timers run out to the first), then
  CHAMPIONSHIP stage 1 (YENDAS). With the accelerator held from frame
  2,200 the bike rides stage 1 through a checkpoint ("CHECK") to
  "FINISH 9th" (01'13"75, 60 points), then stage 2 until the time runs
  out, the championship ranking and the attract mode (16,566 frames; no
  hang).
- *Confirmed (by running it; not yet by ear):* the sound board runs the
  game's driver: 7,599 host bytes delivered, 8,479 key-ons over all 32
  slots, about -31 dBFS RMS; the player's live mix over a 288 s run
  measures -21.0 LUFS, peak -5.5 dBFS, inside the other games' range, so
  the manifest adds no gain. The samples `.31 .32 .36 .37` back to back
  are **by analogy** with `srallyc`: this sound program (CRX_drv 3.2.8)
  has no table of `srallyc`'s form, so the order is *unconfirmed*.
- *Unknown:* the game writes 64 KB at `0x12810000-0x1281FFFF` (23,040
  writes at boot), just past the luma tables at `0x12800000`, which the
  board model doesn't map (`docs/hw/model2a.md` §2). A luma table
  number is 8 bits, so the rasteriser as modelled reads only the first
  64 KB; what the second block is for is not known. `manxtt` writes a
  few words there too.

## Wide views: the HUD

*Confirmed (from the polygon lists every 8 frames of a 6,212-frame played run
and every 150 of an attract run, and by eye at 21:9):* the road lines and rider marks on
the radar are at depth 0.5, in a window clipped to the radar's frame; the rev
needle is four flat polygons at 0.552, 0.554, 0.555 and 0.557, in the scene's
window; the turbo bar's fill is at 280, in window 2 or 3. Their frames are
tiles. Each moves with its frame.
(`hud_element_windows`; `docs/play.md` has the rule.)

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* HOW TO PLAY is one line, in the middle; the
player select and the championship map are pages. The title's backdrop is white; its
sides are black. The player select's dark red stays. (`--aspect 21:9 --hud edges`;
`docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the planets of the
championship map cover up to 0.35 of the strip beside the screen as they turn, just
under a scene's 0.375, so the map is a page throughout.

## Wide views: the sky

Surveyed for the tile-sky seam (`docs/games/daytona.md`, "Wide views: the sky seam"): rendered at 32:9
(`--aspect fit --hud edges`) in play and the top half judged by eye. *Fixed in passing by the waverunr ring rule* (`docs/games/waverunr.md`, "Wide views: the sky"): its plane B is a left/right split pair too, and at 32:9 (stage 1, frame 3,000 of a coin-start run) the red clouds now run on across both sides where they ended in a plain red edge on the right before; nothing else was checked. *Earlier, unconfirmed:* no seam seen. Stage 1's red sky reads as continuous across a 32:9 view; much of it is covered by 3D. Not investigated further.

## Idle loop

*Confirmed (from the code, by running it):* the frame wait at
`0x30204-0x30217` polls the video status's frame bit (`0x98000C` bit 2)
until vblank toggles it, counting passes in g0, as `srallyc`'s and
`manxtt`'s loops do. Over a 5,522-frame coin-start race it skips 78.8% of
the instructions (7.5x real time against 2.6x), the state hash the same as
with `--no-idle-skip`.

## Input lag

`make input-lag GAME=motoraid`: **0 frames** for the bank (`0x30` from
frame 2,900 of a race) and the brake; the punch shows 1 frame. As for
`schamp` (punches 1, the stick 0), `input_lag` is 0 and `run_ahead_max`
1. Save states round-trip (`make state-check`).

## Open

- Play by hand; a whole Championship.
- The sample ROM order, by the sound program and by ear.
- The `0x12810000` block.
- The ride-on cabinet's moving parts: no drive board is checked at boot
  and none is modelled; the I/O chip's register 4 is written
  (`0x1C00008`), what it drives is *unknown*.

## Link play (survey)

- *Confirmed (by running it):* GAME ASSIGNMENTS has **NETWORK TYPE** (STAND ALONE, MASTER, SLAVE) and **CABINET ID**
  (1 to 4, cycling). Found by driving the test menu with scripted input (`test@1300-1330` held to open it, `service@A-B/20` to step the cursor, `test@F` to select or change a value) and diffing the `eeprom.bin` of runs that changed the value, the menu left through EXIT so the game saved it. Both are in the EEPROM's `S32A` record
  (magic `53 33 32 41`; two copies of a 36-byte record at `0x08` and `0x2C`: a 16-bit checksum, a write counter at `0x0C`,
  then the settings from `0x10`): NETWORK TYPE is byte `0x1E` (copy `0x42`), 0 / 1 / 2 in that order, and CABINET ID
  byte `0x1F` (copy `0x43`), 0-based. The checksum algorithm was not found by black box (it is not a plain CRC-16 or
  sum of the record).
- *Confirmed (by running it):* NETWORK TYPE MASTER with a board fitted gives `srallyc`'s start (0, 0, read, master 1 to
  `0x1A14002`, 1 to `0x1A14000`) and then a read of `0x1A14002` every frame. See `docs/hw/link-board.md` section 14.
- *Confirmed (by running it):* two machines with the game's own MASTER / SLAVE (CABINET ID 1 / 2) images link in `link-run` (the HUD shows the rival); a race was not checked. `docs/hw/link-board.md` section 14.5.
- *Confirmed (by running it):* **FREE PLAY** is COIN ASSIGNMENTS' COIN/CREDIT SETTING #27, as in `indy500`. Test menu: COIN ASSIGNMENTS is the eighth row
  (eight service presses from EXIT), the setting starts at #12 (2 coins 1 credit), one service press to the setting's row, and **8 presses of the test button**
  (one frame each, 40 frames apart: a longer press repeats, and the numbers it steps through are not consecutive: #15, #17, #18, #19, #21, #23, #25, #27)
  reach #27. Leaving through EXIT (the game saves) and comparing with a run that did not change it: byte `0x10` `0x0B` to `0x1A` (the setting, 0-based), byte `0x11`
  `0x02` to `0x01` and byte `0x15` `0x00` to `0x01`, the counter and the checksum, in both copies. In `romset::LinkPlay::free_play`.
- *Built:* `romset::LinkPlay` as `indy500`'s (`docs/hw/eeprom-records.md`: the same routine and start value, 36-byte records), with free play.
  Two and four machines link in `link-run` and race (the RIVAL marker, POSITION 10 to 7 of 10 with four), in the split-screen player and over the network
  (`make link-net-test GAMES=motoraid`, `link-free-play-test`, `link-record-test`). Not played by hand.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test` (about 3 billion instructions). Result: ROM IC4-13 and CPU board RAM all GOOD. Video board RAM **IC30-33 and IC43 read BAD** until the 2A's two test-only RAMs were mapped (as `dynamcop`); with them every chip is GOOD.

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **the settings, game and coin, are in the EEPROM** (40 words programmed). TEST MENU rows as `skytargt`'s: GAME ASSIGNMENTS is the 7th, COIN ASSIGNMENTS the 8th. GAME DIFFICULTY NORMAL to HARD, ENGINE VOLUME STANDARD to HALF and COIN/CREDIT SETTING #12 to #15 were set. A second start with only `eeprom.bin` showed all three, so the EEPROM alone keeps them, as the player does (no `Kept` entry).
- *Confirmed (by running it):* the backup SRAM's first 8 bytes change constantly (a counter or clock, *unconfirmed*), and after a coin and start a few dozen more in blocks 0 and 1 (bookkeeping, *unconfirmed*; a game over was not reached). The test menu's changes made no SRAM write of their own. The player does not keep `sram.bin`.

## Sound commands

- *Confirmed (by running it):* **the game can lose a sound message by itself.** Its queue's count is loaded at `0x91980` and stored at `0x919B8`, and the vblank handler queues too: a vblank in between has its message overwritten, and a blank `00 00 00` goes out later. In reModel the race start came within 14 clocks of that at one tried timing (no interrupt cost), and the race sounds were gone every time. With the interrupt clocks Intel documents, none of 135 timings around the one used loses a message (`docs/hw/i960-timing-design.md`, section 10). Whether a real board ever loses one is *unconfirmed*.

## Rumble

- *Confirmed (from the code and by running it):* the player's bike has a record at `0x57B89C`; its byte `+0x2D0` (`0x57BB6C`) is the contact: bit 0 set in a frame that hits a wall, bits 1 to 4 the number of a bike it touches. The word after it (`+0x2D4`) counts down from 7 after a wall. Found by comparing the whole record with the sharp drops of the speed in two races (29 of 30 and 35 of 38 of them); pictures show the sparks and the other bike.
- The attract race uses the same memory for its own bikes, with the clock (`0x517BC0`) standing at 1200, and the byte is set once while the bike is chosen, with the clock at 0. So the rumble asks for the mode word `0x517A80` to be 1 (4 in attract) and for the clock. The first version asked for the speed `0x57B930` in place of the mode and rumbled all through the attract race: that word holds small whole numbers there, which read as an `f32` look like 0.
- To feel it soon: hold the throttle and do not steer. The first wall comes about 5 seconds after the bikes set off.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/motoraid.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it):* **the speed** is the float at work RAM `0x57b930`, units a frame: km/h = floor(v * 216), equal at several frames of two runs; 2.01 (435 km/h) was the top seen (the table's maximum, 2.1, is that rounded up). **The clock** is the word `0x517bc0`, frames, HUD seconds = floor(v / 60), 0 outside a race; it rises by 1620 (27 s) at the checkpoint.
- *Derived, not a flag the game keeps:* the play gate is the clock above 0 **and** the mode word `0x517a80` equal to 1, not the clock alone. The attract's demo race holds the clock at 1200 (from frame 1350 of a no-input run, the speed moving), so a clock-only gate was open through it: *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), the clock read 1200 at 2,866 of them and `0x517a80` read 4 at all of those (0 on the first screens), so the combined gate never opens. In a coin-start race with the throttle held (read every 10 frames to 12,000) the clock was above 0 at 738 samples (2759 at the start, the checkpoint's extra 27 s, 0 at time up, then a second race from 7700) and `0x517a80` read 1 at every one; it also reads 1 after a game over, where the clock is 0, so both are needed. `0x517a80` was found by a search between the demo and a race of one run.
- *Unconfirmed:* the points word `0x57baa8`; the lamp bits (START/VIEW, BRAKE, RACE LEADER are named on the lamp page).
