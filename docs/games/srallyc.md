# `srallyc`

## What's known about `srallyc`

Sega Rally Championship (Sega; revision C; ©SEGA 1994 on the attract
screens, and the boot warning "used only in Japan"), the seventeenth game
manifest and the first Model 2A one. `srallyc.zip` also holds the older
program revision `b` and two chips named `ic12.bin`/`ic13.bin` (the program
pair again); they aren't used. **It plays** (`make play GAME=srallyc`,
the launcher's Model 2A group, the browser's list when its chips are
loose in `rom/srallyc/`): attract, car and course select, and races.

- *Confirmed (by running it):* `make run GAME=srallyc INPUT=coin-start
  STEPS=700000000 SNAP=100` boots the i960 program through the memory
  setup, uploads the TGP program at frame 79, passes the load check
  (the program, running, answers it) and runs the attract mode: the
  "WARNING ... used only in Japan" screen (frame 500), the "SEGA RALLY
  CHAMPIONSHIP 1995" title logo (frame 1,000), and from frame 1,350 **the
  3D**: a rally car and its rival jumping a dirt road through a forest
  with a cloudy sky, a rally car head on over an "INSERT COIN(S)" sign, the
  same road at a distance with dust at the cars' wheels, all textured and
  lit, behind `CREDIT 0/2`, `©SEGA 1994` and the logo; then the
  "CHAMPIONSHIP TOP 16" ranking table (frame 3,000). The default setting
  asks for **two coins** per credit: `coin-start` pays twice, presses start
  and gets to the CAR SELECT screen (frame 1,800: "select with the wheel,
  confirm with the accelerator", four cars, AT or MT), then the course map,
  the start line (a gate, crowd, banners, "SEGA RALLY CHAMPIONSHIP" boards,
  the dashboard and a rear-view mirror) and the countdown (frames 1,900 to
  2,790), all drawn. **Then the car drives** (milestone 5): released it
  stays put; held, the accelerator pulls it through the automatic's gears
  to 214 km/h; the wheel steers it through the town's first right-hand
  bend at 200 km/h, over the hills and onto the dirt road through a
  checkpoint (30 s of race with three scripted turns, `docs/hw/model2a.md`
  §9 has the script); barriers slow and deflect it, a hard turn into one
  spins it round ("wrong way"), and in the air it falls at 10 m/s². The
  sound board boots from `epr-17890.30` and plays.
- *Confirmed (captures, 2026-11-11):* the race **fades in from white
  through the colour translation tables** (`0x1810000`), not the polygons'
  luma: in a coin-start capture, 6061 of the 6144 entries the renderer
  reads (3 channels x 32 components x 64 lumas) differ at frame 2700 from
  every other captured frame, which all agree. Texture keys do not include
  those tables, so the race textures were dumped in the fade, near white,
  until the dump kept the most drawn look (`docs/texture-packs.md`,
  "Looks").
- *Confirmed (by the pictures):* the 2A polygon ROM, texture ROM and
  texture RAM layouts that make this draw: see `docs/hw/model2a.md`, "Findings", and
  its §5, §7. The pictures are the evidence
  (a wrong pairing gave scattered polygons, a right one the road and the
  cars); no picture or ROM data is in the repository.
- *Confirmed (running the race):* the TGP has a **data ROM** on its
  external bus, from word address `0x800000` (`.29/.28`): the
  course's ground, as cells of polygons that functions `7`, `0x52` and
  `0x53` search for the polygon under each wheel (the car fell through the
  road without it); its address registers are 24 bits wide
  (`docs/hw/model2a.md` §9, `docs/hw/mb86234.md`).
- *Confirmed (milestone 5):* why the car ran away after the start in
  milestone 4: the search's loop word `BF 00` is a **loop on a counter**
  (register `0x0C`, loaded with the cell's polygon count), not "jump if
  the zero flag is clear". The old reading ran the search past each
  cell's polygons into other cells' (16 passes in a cell of 6) and gave
  the game the ground of other places. The ROM's cells pin the count
  (their polygons and attribute words lie exactly count x 16 words
  apart), `make tgp-check` tells the two readings apart on a made-up
  course, and with the counter the race drives (`docs/hw/mb86234.md`).
- *Confirmed (from the game's input test, by holding each bit):* coin 1
  and 2 are port 0 bits `0x01`, `0x02`, test and service `0x04`, `0x08`, VR
  (the view button) `0x20` and start `0x40`; the wheel, accelerator and
  brake are analog channels 0, 1 and 2.
- *Confirmed (by driving):* the wheel is centred at `0x80`, lower steers
  left and higher right; the pedals are `0x00` released and `0xFF`
  pressed. The default keys are stcc's: arrows to steer, accelerate and
  brake, Enter to start, C to coin, V for the view.
- *Confirmed (by running it, `make run` snapshots, 2026-12-23):* the one view
  button steps by itself between two views, from the driver's seat (with the
  mirror, the one the race starts in) to the chase view and back, a press
  each.
- *Confirmed (the game's input polling, and driving a manual car):* the
  **shift lever** is an H gate, port 1 bits 4-6 read as a code the game
  turns into a gear with a table: 1st is `0x40`+`0x10`, 2nd `0x40`+`0x20`,
  3rd `0x10`, 4th `0x20`, anything else neutral. That is why the input
  test's SHIFT1 and SHIFT2 answered to no single bit. The manifest has
  them as `gear1`-`gear4`; they matter only with an MT car, which the
  wheel picks on the car select screen. A scripted input holds the gear
  button for as long as the gear is in. The players **latch** the lever
  (`romset::Shifter`, `model2::input`): a gear key (Q, W, E, R) puts it
  in that gear until another is chosen, A and Z step up and down through
  the gate (down from first is neutral, up from neutral first) and X is
  neutral; the pad's right and left shoulder buttons (and X and B) step. The
  gear buttons' bits overlap (1st's include 3rd's), so the players write
  the released buttons to the port before the pressed ones (issue #15:
  otherwise 1st and 2nd read as 3rd and 4th). No other
  game's inputs or hashes change.
- *Confirmed:* the ROM chips' layout (`docs/hw/model2a.md` §5): the main
  data pairs are packed 4 MB apart (`.10/.11`, `.8/.9`, `.6/.7`), the
  texels the game copies to `0x12000000` come from `0x2200000`, the
  vertex data it reads from `0x2860000`.
- *Confirmed (by running it):* the game calls 33 of the TGP program's
  functions (numbers 1 to `0x5F`), each always with the same number of
  argument and result words. 3D calls begin at frame 1,352.
  `docs/hw/model2a.md` §4 lists them with call counts, §6 with what each
  does.
- *Confirmed:* the TGP's program has a 128-entry dispatch table, function
  F at word `0xAF + F` (`docs/hw/mb86234.md`; the first milestone's notes
  were one word off).
- *Confirmed (milestone 3):* the TGP **runs the uploaded program** on the
  MB86234 interpreter (`crates/mb86234`, `model2::tgp2a`): a 4,832-frame
  coin-start run executes 101 million TGP words, all of known forms. The
  functions: a matrix stack (push at depth under 7, pop, set, read, reset,
  identity), translate (`t += v M`), scale (rows), rotations about x, y, z
  by float angles and by 16-bit ones from the ROM table, transform a point,
  normalise, point along a direction, vector registers, a distance, a 2D
  cross product (`0x5C`), billboards, and function 5, which writes the
  current matrix into the geometrizer's display list. Milestone 2's model
  of them (`model2::tgp2a_hle`, `--tgp2a hle`) had the rotations' signs
  backwards and `0x5C` wrong, and didn't know `0x54`, `0x55` or the list
  output; `make tgp-check` compares it.
- *Unconfirmed:* the 2A geometrizer's own arithmetic, lighting and
  clipping (the 2C native geometrizer's stands in: the pictures look
  right); the cabinet's drive board (the game writes its command byte; it
  isn't modelled) and link; whether the car's quick acceleration and
  braking (100 km/h in 1.2 s, 2-3 g) are the cabinet's (the gravity and
  speedometer agree with the motion, so they are taken to be the game's
  tuning).
- *Confirmed (a scripted race):* `make run GAME=srallyc INPUT=coin-start,
  gas=0xff@2300-9000,wheel=0xa0@3085-3165,wheel=0x70@3360-3420,
  wheel=0xb0@3590-3640,wheel=0xa0@4760-4840 STEPS=1500000000 SNAP=250`
  (the accelerator held and five scripted turns, steering nothing else:
  the car crashes about its way) drives the Desert stage from the
  start line over the town, the hills and the dirt road to the goal:
  "DESERT STAGE CLEAR! RANK 15th" at 1'13"23, the car shown from behind
  on the result screen; then the Forest stage on tarmac and pines
  ("RETIRED" when the time runs out at
  about frame 9,500, then the stage table "DESERT 1'13"23, FOREST
  RETIRED"). The pictures hold up throughout: the HUD (time, lap time,
  position, speed, gear, tachometer, the rear-view mirror, the course
  bar), the turn-sign boards and the stage
  results; no drawing glitch was seen. *Not done:* the
  later stages, the second and third laps of a longer course and the
  finish of a whole championship, which a person has to steer.
- *Confirmed (by running it):* the audio of a race (`--audio`, the
  player's mix) was measured at -38 dBFS RMS (peak -21) with no gain while
  half the samples were missing (next item), so the manifest added 6 dB.
  With all four sample chips, a race at +6 dB mixes at -28 dBFS RMS, about
  -26 LUFS, peaks -10 to -11 dBFS, no clipping; the other games' gameplay
  sits at -16 to -28 LUFS (median about -21.5, measured the same way,
  coin-start runs), so the manifest now adds **10 dB**: about -22 LUFS,
  peaks about -7 dBFS. *Pending a listening check* (the 6 dB was tuned on
  the broken audio; `volume_db: 6.0` is the one to go back to).
- *Confirmed (by the sound program's own table, the chips' contents and
  running it; by ear, 2026-11-10):* **the samples are four 2 MB chips,
  `.31 .32 .36 .37`, back to back** at the sound 68000's
  `0x800000-0xFFFFFF`, each 16-bit chip word byte-swapped as the 68000
  sees it. The evidence, reproducible from the ROMs:
  - The sound program `epr-17890.30` has a **sample table** at 68000
    `0x609C26`: 20-byte entries (start, length, loop start, loop length,
    an envelope word), 304 samples. Every slot of the window begins a
    sample at its first byte and no sample crosses a 2 MB boundary: four
    separately packed chips. A coin-start run's driver (180 s captured,
    135 s rendered with `sound-render`) read 48.3 MB of sample ROM, all
    inside table entries (38.4 MB from `0x800000`, 2.6 MB from
    `0xA00000`, 0.4 MB from `0xC00000`, 7.0 MB from `0xE00000`), and read
    the same addresses whatever the chips held (logged with every order
    below and with all four blank): the addresses come from the table,
    the chips only supply data.
  - The driver streams in 512-byte copies and wraps a loop only after
    copying the whole 512 bytes, so the ROM must repeat each loop's start
    after its end. Of 110 looped samples, 78 carry that exact 512-byte
    repeat, all of them with `.31` in the first slot, `.32` the second,
    `.36` the third and `.37` the fourth, and **none** with any chip in
    any other slot (the other 32 repeat in no chip). Over the 24 orders,
    the next best explains 57.
  - Each chip's data (up to its trailing `0xFF` fill) ends where its
    slot's last sample does: `.31` 512 bytes after (that sample's loop
    repeat), `.32` 5 bytes before, `.36` and `.37` 1 byte after; every
    other chip and slot pair misses by 0x70B bytes to 61 KB.
  - The four chips are 8-bit PCM by their statistics (4-7% `0xFF`, mean
    step between bytes 5-8 in the 68000's byte order against 8-12
    swapped), unlike the TGP's `.29/.28` (53% `0xFF`, step 35 either way,
    both halves ending at the same offset, as one 32-bit bus).
  - `.31/.32` had been taken for a second bank of the TGP's data ROM (at
    its `0x900000`). The TGP never reads there: over a coin-start race
    (1.5G instructions) it reads only `0x800000-0x81FFFF` (2.5 million
    reads), and none in the attract mode, and the race's state hash is
    the same with either labelling. With only `.36/.37` (the old layout),
    174 of the 304 table samples were blank (18.9% of the bytes this run
    streams; 72% in an earlier, shorter capture), and the rest came from
    the wrong chips: most instruments and much of the music played
    silence, a DC level or other samples' data (wrong notes). With all
    four the music sounds right (by ear, 2026-11-10; not compared with a
    cabinet).
  - The driver uses no FM, no LFO depth and no DSP effects (its DSP
    program is all zeros, no EFSDL), only 8-bit PCM voices with loop
    modes 0 and 1 streamed through 8 KB buffers, which refill in time
    (0.07% of buffer reads overrun).
- *Confirmed (by running it, 2026-11-11; the cause is a sound chip
  fault, not this game's data):* **the co-driver's corner calls
  stuttered** (reported by ear) because the SCSP model restarted
  finished one-shot slots. A call is one table sample (e.g. entry 157,
  `0xC3DA24`, 12,806 bytes, 0.58 s at 22.05 kHz) streamed through an 8 KB
  buffer: LPCTL 1 and LEA `0x1FFF` while it streams, then LPCTL 0 with LEA
  at the sample's end in the buffer for the last part. The driver leaves
  KYONB set when the call ends and keys the slot off about 0.5-1 s later;
  in between, any other slot's KYONEX made the model key it on again, so
  it replayed from the buffer's start to that LEA: the call's last
  stretch (0.21 s for entry 157, 51 ms for entry 151, 2 to 10 times).
  Over a 108 s race with three scripted turns, all 20 complete calls
  were replayed (94 restarts); with key-on as an edge of the latched key
  (`docs/hw/sound.md` §2.1) there are none, and a soloed call's slot
  matches the ROM sample sample for sample to its end and then stays
  silent. Reproduce: `make run GAME=srallyc STEPS=900000000
  INPUT=coin-start,gas=0xff@2300-6000,wheel=0xa0@3085-3165,wheel=0x70@3360-3420,wheel=0xb0@3590-3640`,
  then `remodel --game srallyc sound-render` with `REMODEL_SOUND_TRACE=1`:
  the key trace lists each restart as a second `on` for a slot with no
  `off` between. *Not confirmed:* which syllable a listener hears
  repeated (the restarts replay each call's end), and a check by ear.
- *Speed (by running it):* **the game's code runs from work RAM**, not
  the program ROM: of the 14,584 distinct instructions a coin-start run
  executes, 14,502 are at `0x5A0000-0x5FCB3C` (put there at boot by the
  bootstrap in the ROM, `0x420-0x5E4`, which is the 82 others; where
  from was not traced).
  Two things follow. (1) The interpreter's decoded-instruction cache
  covered only the ROM, so every one of those instructions was decoded
  afresh and its result thrown away (about 290 cycles an instruction
  against about 90 for `stcc`, measured with the time stamp counter around
  `Cpu::step`). It now keeps decodes of code in writable memory too,
  checked against the words in memory on every use (so changed code is
  decoded again; a test covers it): a 600M-instruction coin-start run
  went from 1.42x to 2.3x real time, the state hash unchanged (7.3 ms
  a frame; the TGP interpreter and the geometrizer were not the
  cost, `--tgp2a hle` makes no difference). (2) The recompiler works
  from the program ROM image, so the recompiled `srallyc` has 839 blocks,
  all in that bootstrap, none of the game: recompiling gave the same speed
  as interpreting (1.41x vs 1.42x) because it covers no more than the
  82 instructions. Recompiling code that lives in RAM would need the
  code captured from a run, a guard that the RAM still holds it, and the
  block table over the RAM range; not done. Most of the instructions
  (86% of a 600M-instruction coin-start run's, 80% of each frame's
  in a race; an earlier note here said 18%, which is not what a
  coin-start run does) poll the video
  status register in a five-instruction loop at `0x5A379C`, which the
  idle skip now fast-forwards through ("Idle loop", below). The TGP interpreter is cheap: 1.2 s for the 4,141 frames (0.3 ms
  a frame) and 1.6 s for 6,212 frames of a race (21,000 TGP words a frame
  in the race, about 0.13 ms), the geometrizer thread 0.9 s of 31. The
  player needs 1.4x to hold 60 Hz and has 2.3x; run-ahead of 2 frames
  costs two more game frames per frame shown.
- *Input lag, measured (`make input-lag`):* the wheel, from frame 4007
  of a coin-start run with the accelerator held, shows after 1 frame
  (the same from frames 3907 and 4207), as `stcc`'s does.
- *State hash:* a 600M-instruction coin-start run gives `45fbec5e9d1215cf`
  (`2108cb7ccade31b3` before the timers' counts were read a word higher,
  2026-11-13, `docs/hw/peripherals.md`; the game reads timer 2 that way,
  and its pictures over the run look the same)
  with `--geo native` (before the fix, `56b5c12673c631b3` on the run that
  creates the EEPROM); the save state round trip (`make state-check GAME=srallyc`)
  and run-ahead (`make run-ahead-check GAME=srallyc`) keep it.
- *Not done:* the force feedback (drive board; its commands are worked out in
  docs/force-feedback.md, section 7.4); the meaning of the
  course polygons' attribute words and last four words; the later
  stages and championship; a browser build tried with the chips loose
  (`remodel web-index` lists it).
  *Confirmed (by running it, 2027-01-01):* the car and course screens take
  the accelerator only from between `0xB0` (nothing) and `0xC0` (chosen), about
  three quarters of the pedal, whatever the brake, gear or wheel do; the race
  takes any of it.

## Contacts (for the rumble)

*Confirmed (code read, and by running it: five 9,000-frame runs, the picture of every contact of one and of the
car hits of two looked at):*

- **Walls and banks** (routine `0x5D3CE0`, once a frame): `0x213870` counts the frames without a touch. A touch
  after more than 30 of them sets `0x2142C8` to 1 with a size (`0x2142D0`, signed, 0 to 358 seen) and a length
  (`0x2142CC`), and plays sound `0x47` or `0x49`; a touch sooner sets `0x21396C` (rubbing), cleared by
  the first frame without one.
- **Cars** (`0x5C17B0`): `0x20AFA4` counts frames; when the player's car touches another and the count is over 30,
  sound `0x48` plays and the count restarts, so leaning on a car gives one every 31 frames. It also
  restarts as a stage is set up, with the speed (`0x20B0B4`) at 0.
- **Ground:** the player's car record is at `0x213B80`; its 16-bit word at +0x12 (`0x213B92`) has 4 bits a wheel,
  from the lowest left, right, left, right (which pair is the front is not known). By the pictures of 18 places: 0
  tarmac, 2 sand, 3 dirt, 4 water, 6 grass. 6 under any wheel gives the drive board `0x15`, once: the word
  says so in 4,749 of 4,781 frames without rubbing, the others at a change. A splash (`0x2138C0` = 1) goes with 4. *Not seen:* 1, 5 and
  7 up, and the later stages.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6212 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 16,786,826 polygon records, the flat luma recomputed from the side channel is the stream's for 16,786,826 (100.00%), one level off for 0 and further off for 0.
- specular on in 100.00% of object blocks, 71.42% of polygons lit with a specular term; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 15.89% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): 36% of the textured polygons shown have a specular term (scale 255, 96 or 64, squared twice), 32% of the textured pixels, and it brightens none of them by even a level: under a level on 82% of those pixels, the surface already at 255 on the rest. *Unconfirmed:* this is the formula the 2A geometrizer is taken to share (above).
- models drawn from polygon RAM in 27,173 blocks (1,393,987 polygons, 3.86% of blocks); no direct data.
- the light vector changes within a frame in 1653 of 6212 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.625 (range 0.258-1.032); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 703,322 blocks, differ on 0.
- The exact match is reModel's 2A model against itself (`Program::Fixed`,
  the 2C shared program's maths): it confirms the side channel, not the 2A
  hardware's lighting, which stays *unconfirmed*.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `srallyc`, and why:
Temporal at full size; no depth buffer or smooth shading (little or no
change on mostly flat cars and scenery: `docs/play.md`); smooth motion;
run-ahead 1, which needs the machine to have twice the game's speed to
spare.

## Slow frames (`--perf-log`)

- *Confirmed (by running it, 2026-11-27):* the slow frame every 60 frames
  (1, 61, ..., 1381, 1441; 18 to 28 ms against a 0.4 ms median with the
  JIT) was **not** the geometry chip's program, and not the JIT. It was
  photo mode's history (`model2::photo::History`, on by default, `--photo-history`),
  which takes a save state of the machine every 60 frames on the game's
  thread. Sega Rally's state is 24 MB (its RAMs), and `save_state` grew a
  fresh buffer by doubling and faulted it in: 20.4 ms each (`photo
  history` line of `--perf-log`). `--photo-history 0` removed every slow
  redraw (0 of 1500); an earlier note here blamed the TGP's program
  because `--geo native` got rid of them (an unexplained side effect).
  Headless `run`, which has no history, shows no 60-frame period, and the
  TGP's own runs are 1 to 10 ms at worst, spread over the game (timed
  around each run of the chip). Fixed: the history reuses the buffers
  its compressing threads are done with (`Machine::save_state_into`), so
  a state costs a copy: 4.5 ms each, 0 slow redraws in 1500 frames, p99
  4.9 ms (from 19.4), worst 15.3 ms (from 28.2). The saved bytes are the
  same, so the state hash is unchanged. The same cause is behind the
  17.8 ms at frame 1381 (1381 = 23 x 60 + 1) with the interpreter.
  Games with smaller states paid less, so showed it less.

## Timing the game's logic (issue #36, opponents met too early; investigation, 2026-12-12)

- *Confirmed (by running it, `srallyc`, `INPUT=coin-start,gas=0xff@2300-9000`, 600M steps):* the main loop runs one iteration per vblank in the race: the vblank counter at work RAM `0x202008` rose by exactly 1 per frame over 4,062 frames (0 in 79 frames of boot), never 2. The wait is the loop at `0x5A3758` (polls the video status bit, leaves on its toggle); a frame counter at `0x213870` counts race frames from the load (2375). So reModel never gives the game a frame that overruns a vblank, and the idle skip does not change this.
- *Confirmed (from the code, run-time trace of every timer access):* timer 0 (`0xF00000`, reload `0xC350` = 2 ms, re-armed in its handler) only paces the sound-board UART queue (`0x5C4C68`). Timer 2 (`0xF00008`) is started at each vblank with `0x5E9AC` (15.5 ms) and its expiry sets a flag at `0x202004` that cuts a texture copy short (`0x5A2A50`; corrected 2026-12-26, see below: it was called the display-list copy); it expires every frame by design. The only timer read is one `ldl 0xF00008` per race frame at `0x5BADE0` (second word = timer 2's remaining count), giving `0x20AAC0` = 90000 + remaining ticks (0 + 90000 if the timer had expired), used as a time budget by the routine at `0x5BB2A0`. *Unconfirmed:* what that routine does with the budget (dynamic detail? AI?). Nothing found yet ties the AI step to a timer.
- *Confirmed (code read, and by forcing the value while logging the cars, 2026-12-25):* **the `0x20AAC0` budget sets how the rival cars are simulated, not only how they are drawn.** Routine `0x5BB2A0` computes a row `(budget / 10000 - 21) / 2`, clamped to 0..8, from a table at `0x5BB200` of how many cars may be at level 0, 1 and 2 (rows 0 to 8: `0 0 0`, `0 0 3`, `0 1 3`, `1 1 3`, `1 1 2`, `1 2 1`, `2 1 1`, `2 1 1`, `3 2 2`; the rest are level 3), and a car beyond 50, 100 or 200 m takes level 1, 2 or 3 at least. The level goes in bits 6-7 of the car record's byte `0x51`, is copied to byte `0x11` of the car's structure (`0x500000` + 0x100 a car; byte `0xE8` is the mode in use) and picks the update: levels 0 to 2 as three paths through `0x5CACF0`, level 3 the cheap one at `0x5CB440` (position plus velocity). The first two cars, starting from rest in levels 0 and 1, follow their own target speed (struct +0xB0), which takes about 7 s to reach 0.70-0.72 m a frame; a car at level 3 from GO has its cruising speed (0.741, 0.755, 0.764 and 0.787 m a frame for the four nearest) at once.
- *Confirmed (correction, 2026-12-25):* the earlier result here, that forcing the timer-2 read changed nothing for the opponents, was measured on the wrong word. `0x213974` is **not** a mask of opponents near the player: it is the four wheels' ground contacts (`0x5D4B84-0x5D4C48` calls `0x5D6200` once a wheel and packs the four answers). Its changes are the car leaving the ground. The car records are at `0x213B40`, 0x58 bytes each (the player first; count `0x2139C8`, 8 on the Desert stage): position at +0x00, velocity +0x0C, speed +0x28, level in byte +0x51, course segment +0x56. They are copies, written from the structures at `0x500000` by `0x5CAC00`. The MAME comparison made on `0x213974` (2026-12-12) therefore says nothing about the opponents. The HUD position is the byte `0x20AB40` ("Surround signals"); `0x213870` counts frames since the race began or the car last touched a wall.
- *Confirmed (by running it):* the lap/total clock is frame-counted at 1/60 s a frame, not wall-clock: HUD 0'03"50 at frame 3000 and 0'11"03 at frame 3451 both put GO at frame about 2790 at 60 per second (57.5 per second gives 2817 and 2790, inconsistent). Same in any emulator that runs the game's code at its own vblank rate; it is the game's tuning.
- *Confirmed (GAME DIFFICULTY):* a blank EEPROM boots to NORMAL (see "settings are in the EEPROM" above: the test was NORMAL to EASY).
- *Confirmed (by running it, 2026-12-25):* reModel reads timer 2 38,000-80,000 clocks after vblank in the race (it charges 3 clocks an instruction), so the row is always 8: full detail, and the nearest rivals are always simulated in full. A low row needs a late read: row 5 or 6 from 128,000 to 168,000 clocks, row 0 only past 247,000 (9.9 ms of the 17.4 ms frame). The same routine takes 400,000 off the budget if a vblank has passed since the frame began (`0x202000` is set to 1 after the wait and counted down by the handler), which also gives row 0.
- *Measured (footage of real cabinets against our runs, 2026-12-25, Desert, Championship):* **the cabinet's rivals are further up the road than ours** (issue #36). HUD total time when POSITION changes, from three videos: a filmed cabinet (`youtube.com/watch?v=nQAwhxnNuKo`) 14th at 9.3-9.6 s, 13th 21.3, 12th 23.7, 11th 33.8; a filmed cabinet (`puOEfcaoOi8`) 14th 9.1-9.3, 13th 20.8, 12th 23.2; a capture said to be from a 2A-CRX board (`a9kprDUdxxs`, a slower drive) 14th 9.35, 13th 30.85, 12th 34.55, 11th 42.70. Taking that capture's own progress (read off the course bar) against our rivals, its driver would pass our first four cars at 5.4, 8.0, 21.6 and 35.2 s, where it passes the cabinet's at 9.35, 30.85, 34.55 and 42.7.
- *Measured (2026-12-25):* **a model of the i960's timing does not close the gap** (`docs/hw/i960-timing.md`, not tuned to the footage). Our four passes with it: low and mid wait states, unchanged (row 8 throughout); high, 5.4, 17.5, 22.0, 37.9 (rows 5 and 6 at GO, so the second car starts in the cheap mode, then mostly row 8). The first car would need row 0, a read some 1.7 times later than the high profile's (*corrected 2026-12-26:* not at GO, where it gives a pass at about 12 s, but some 2 s later; below).
- *Confirmed (by running it, 2026-12-25), ruled out:* the car (Delta AT gives the same rival positions as Celica AT, to the metre); GAME DIFFICULTY (EASY, NORMAL and HARD give the same rival positions; HARDEST differs but starts the clock at 50 s, and all three videos start at 60). The linked two-player attract demo (`make link-run`) matches a cabinet's scene for scene, with and without the cost model, by eye at two pictures a second; it does not tell the rivals' simulation apart.
- *Confirmed (by running it, 2026-12-25), ruled out: being linked with one player racing.* Two linked boards (`make link-run`, only the first takes coins and drives, the second stays in attract) against one board, same course, car and autopilot. At the default flat 3 the eight cars' positions are identical to the metre for 40 s after GO; timer 2 is read about 500 clocks later (median 62,000 against 61,500 from GO to +3.5 s, 49,500 against 49,000 after), about 170 instructions more a frame, and the row stays 8. With the high profile the read at GO is 148,800 against 147,500, so more GO frames fall in row 5 than 6 (156 and 49, against 107 and 98); the detail levels at GO are unchanged; the rivals are passed at 5.4, 17.5, 22.0, 38.9 s against 5.4, 17.5, 22.0, 37.9 (the two runs part about 14 s after GO; medians after GO+3.5 s 101,800 and 103,700). The game takes no other path seen here: the same rival count (8), grid and levels, and `0x202230` stays 0. Not covered: two players racing, and any time the real link board holds the i960 off the bus (our link exchange costs nothing).
- *Observed (footage, 2026-12-25): which of the three videos are linked cabinets.* A linked cabinet shows "2 PLAYER RACING!!" over its attract (one board alone does not) and, after START, "Please wait for other racers" with a countdown before SELECT GAME (our linked runs always do; a single board goes straight on). `nQAwhxnNuKo` shows that screen: linked. `puOEfcaoOi8` shows the overlay and a second lit cabinet whose screen changes as START is pressed, but goes straight to SELECT GAME with no visible cut: unsettled. `a9kprDUdxxs` goes from the test menu's exit to the logo and SELECT GAME with no waiting screen: it looks like one board, but the video is edited, so not proven. Its 14th place comes at the same time as the other two (9.35 s against 9.1-9.6), so linking is not what separates the cabinets from our runs.
- *Measured (footage against a steered run, 2026-12-25): the player's launch is right*, so the first car (purple) is caught early because of its own movement. Speed shown on five cabinet clips / reModel: 64-79 / 66 km/h at 0.75 s, 179-189 / 183 at 2.7 s, 220 / 217 at 4.1 s; distance at 5.5 s 252-262 / 252 m. The start gap (126 m) looks the same too, to about 30%.
- *Confirmed (code read, checked by hand to 1e-5 km/h, 2026-12-25): how the first car speeds up.* In every motion state but the rail: `v = target - (target - v) * k`, k 0.995 below 100 km/h and 0.96 above (`0x5CAD10`-`0x5CAD78`, `0x5CFE00`), then the velocity times 0.998 (`0x2141EC`). Its target is 160 km/h. So it needs 4.6 s to reach 100 km/h and is passed at 5.5 s. There is no gear, torque or time step in it; the TGP only gives a length and a unit vector. The rule is steep: with 0.7% instead of 0.5% a frame it is passed at 8.4 s.
- *Confirmed (by poking the budget, 2026-12-25):* one drop to row 0 for two frames, 2.0 to 2.6 s after GO, puts the first car on the rail at 160 km/h, which it then keeps: passed at 8.1 to 9.0 s, as on the cabinets. With rows 5 to 7 otherwise, the second is passed at 18.1 s. *Not shown:* that the board does this. No setting of the cost model does.
- *Observed (cost model, 2026-12-25):* the timer is read latest in the first ten seconds at GO + 2.15 to 2.4 s in the low, mid and high profiles, about 7% above the frames before it. The high profile reaches 158,000 clocks there; row 0 needs 247,500, or a vblank missed since the frame began. The coincidence is noted, not explained.
- *Inferred (apparent width of the car in the clip `a9kprDUdxxs`, 2.4 to 6.8 s):* reModel's present curve does not fit. A drop to the rail at 2.4 to 2.8 s and a smooth but faster approach both fit within the reading error, so the clip cannot tell them apart.
- *Ruled out for the first car (by running it, 2026-12-25):* attract time before the coin and a second credit; the 50, 100 and 200 m limits (times 0.75 to 4: 5.5 to 5.9 s); its motion state on the grid; the flag at `0x202004` (only the texture copy at `0x5A2A50` reads it); car and gearbox.
- *Confirmed (by running it, 2026-12-25): the release does not explain the first car.* `srallycb` (Rev B) gives the same steered race as `srallyc` (Rev C) to the last logged digit, at the flat 3 and in the mid profile with a late frame bit. The rivals' motion code, speed rule and detail table (961 words compared) are the same in all three releases. `srallyp`'s race is not comparable: the same input meets another course direction and grid. Any earlier release than Rev B has not been seen.
- *Observed (forced rows and scaled runs, 2026-12-25): the detail table fits a board 1.5 to 3.4 times slower* before the timer read than reModel. At 1 to 1.25 only row 8 is used; from 3.5 frames begin to overrun; at 5 it stays at row 0. *Inferred* from what a nine-row table is for. With everything slowed 1.76 to 2.88 times the second car is passed at 17.9 to 18.1 s; the first stays at 5.5 s. No single factor gives both (row 0 comes by itself near GO + 2.2 s only at 3.96, and the second is then not passed).
- *Confirmed (by running it): a load meter in the test menu.* BOOKKEEPING, TEST once to the course page, then hold VIEW or SERVICE and press TEST: "Self Check Status Report", with CPU POWER HIGH and LOW, the wait loop's passes a frame in hex (`0x2020A0`, kept at `0x1D001CC` and `0x1D001D0`). reModel's HIGH is 6B46. It mostly measures one pass of that loop.
- *Confirmed (code read, by running it): the attract race is recorded poses*, 88 bytes every 4 frames, not inputs, and does not use the budget. It is no test of speed.
- *Confirmed (code read, then by moving the bit in the cost model, mid profile, 2026-12-25): the frame bit does not flip before the vblank interrupt.* The game waits for bit 2 of `0x98000C`, then sets `0x202000` to 1 (`0x5A2658`); the vblank handler takes 1 off it (`0x5A0498`); if it is not 1 after the timer is read (`0x5BAE14`), the budget loses 400,000. With the bit 100 clocks or more early nearly every frame is penalised and both cars leave on the rail, against the cabinets. At 50 clocks or less none is. Between, at 58 to 90, 370 to 558 of 601 frames are, from GO on: no isolated hits, so this does not explain the first car.
- *Confirmed (same runs):* a bit that flips **after** the interrupt makes every timer read later, with nothing slower: 41,000 clocks (about the 40 lines of blanking) moves the latest read from 89,700 to 114,300 in the mid profile, and the second car then leaves at full speed (passed at 16.4 s). In low it does not (93,200). *Unconfirmed:* where in the blanking the board flips it.
- *Confirmed (by running the prototype, 2026-12-25), now the default:* with Model 2A's own clocks (`docs/hw/i960-timing-design.md`) the timer is read as late as 119,296 clocks near GO, and the second car is passed at 16.4 s instead of 8.3 (a fixed recording of steering and full gas, moved to the run's GO) or at 17.2 s (a review's own steered run on the same build) (cabinets 20.8 to 23.5 on the filmed ones). The first is still passed at 5.5 s (cabinets 8.2 to 9.3): a known difference, its cause not found. The measurements above at "flat 3" are of the timing before.
- *Confirmed (by forcing the budget for two frames, 2026-12-26): row 0 AT GO does not give the cabinets' time for the first car.* With a drop at GO it is passed at 12.4 s, at GO + 1.0 s 10.6, 1.67 s 9.45, 2.0 s 9.0, 2.67 s 8.1, 4.0 s 6.55, and with none, or one before GO, 5.5 (a feedback autopilot; other drivers differ by some tenths). One run is odd: a drop at GO + 2.33 s gave 14.2 s, probably a collision, not checked.
- *Inferred, and only if the detail level is what delays the real car:* the drop comes about 1.6 to 2.0 s after GO, not at GO. *Measured, crude (car widths read by eye in the clip `a9kprDUdxxs`, our player's distance):* the clip leans the other way. A jump to 160 km/h at 1.6 to 2.0 s fits worst (0.43 to 0.32 points of error), at 2.4 to 2.8 s better (0.21 to 0.18, but passed at 8.0 to 7.5 s), and a smooth, faster approach best (0.14 with 0.697% a frame, 0.07 with a target of 180 km/h). So it is open whether the level is involved at all.
- *Confirmed (code read, 2026-12-26), correction: the copy that timer 2 cuts short (`0x5A2940` to `0x5A2B90`, the test at `0x5A2A50`) moves texels* from the data ROM at `0x2200000` to texture RAM at `0x12000000`. It is not the display-list copy. Its "active" word `0x20227C` is 0 in every frame logged from GO - 20 to GO + 317, so it does nothing there.
- *Confirmed (by holding the i960 in one frame, GO + 2.0 s, 2026-12-26): what a late read and a missed vblank look like.* 140,000 clocks more before the read: row 0 once, first car passed at 8.8 s, no picture held and no clock tick lost. 330,000 more, so that the frame overruns: the 400,000 penalty, passed at 9.1 s, **and the same picture is shown for two frames and the race clock loses one tick.** The 60 fps clip `a9kprDUdxxs` had no held picture (from an earlier check's saved script and log; the clip is gone, so not rerun) from about GO + 0.3 s to + 58 s (145 repeats, every 24 or 25 frames, which is 57.5 Hz in 60), and its first car is passed as late as the others': so an overrun frame is ruled out there, if it is a real board as its uploader says. A single late read is not.
- *Ruled out for the first car (by running it, 2026-12-26):* **one-off work after GO.** The writes outside work RAM, by region and frame, counted by i960 writes only, not reads, step down once at GO and then stay within 4% to GO + 130 (the TGP's window about 2,353 a frame before, 2,060 to 2,139 after; buffer RAM 242 before, 218 to 224 after; texture RAM up from 32 to 44); the only bursts are up to 9 sound bytes (GO + 103 to + 128) and 64 words to `0x1000000`-`0x100FFFF` (GO + 120). The clocks before the read are flat at 111,000 to 112,000 from GO + 6 to + 129 and 116,800 to 118,900 from + 130 to + 143, when the car comes inside 100 m and its nearer model is drawn. **Every writer of its structure** (`0x500100`, GO - 60 to the pass) lies in the motion code, `0x5CA160` to `0x5D05E0`; the ones that set its speed, target and level were read, not every one. **The settings** at `0x202018` to `0x202023` (each byte poked to 1 and to 2 before the race loads, not set through the menu) and the player standing still give the same car positions at GO + 2 s to the centimetre. An earlier run had GAME MODE (`0x20201D`) at 3 space the cars 3.4 times wider; whether HARDEST changes the rivals is unsettled (one run says so, above, another not). **The drag** (0.998) is the same for all four surfaces.
- *Measured (the read's time altered, 2026-12-26): how much is missing, if it is time.* Slowing only the work before the read: the first car is passed at 8.65 to 8.85 s when 131,000 to 133,000 clocks are added to every frame (or that work takes 2.38 to 2.45 times as long), because row 0 then comes by itself at GO + 130 frames, where the read is latest. With 127,000 to 130,000 or 134,000 and more it is about 12 s, with 125,000 or less 5.4 to 5.5. So a constant would fit, but only in a window some 3,000 clocks wide, and nothing is known that would take 131,000: **not a cause, and not to be used as a setting.** That work is 90,000 clocks now, already at 6 to 7 clocks an instruction; *inferred:* more than twice as slow again would not fit the "DESERT START!" picture (`docs/hw/i960-timing-design.md`), though that times other code. The second car can't confirm it: its pass depends too much on the driver (21 s or later with one, 13 s with another, same setting).
- *Measured (code read, and every i960 access counted over 40 race frames, 2026-12-26): the backup SRAM is the largest fixed cost before the read.* Each vblank the handler (`0x5A1DF0`, after it has started timer 2, so all of it is inside the timed part) sums the first record a byte at a time (326 `ldob`) and copies `0xC68` bytes from `0x1D00000` to `0x1D00C68`, 8 bytes at a time (397 `ldl`, 397 `stl`). Both sides of the copy are the SRAM: 1,588 words and 326 bytes a frame, about 19,000 clocks in our model.
- *Ruled out as the missing time (arithmetic on that count, and by running Manx TT, 2026-12-26):* to add the 131,000 clocks above, each access would need 68 more on a 32-bit SRAM, 37 on a 16-bit one, or 20 a byte on an 8-bit one (0.8 microseconds). Parts of that kind are sold at 55 to 120 ns, 2 to 3 clocks ([CY6264](https://www.farnell.com/datasheets/1449243.pdf), [6264, 120 ns](https://www.circuits-diy.com/6264-8kx8-120ns-cmos-ram-datasheet)); a data sheet does not give the board's wait states, and the board's part, width and wait states are *unconfirmed*. The second ground needs none of them: `manxtt` and `manxttc` do the same work every vblank, only more (1,451 words read, 1,451 written, 326 bytes summed). At any of the three widths the same cost would add 220,000 clocks or more to their frames, which have about 100,000 to spare in our model (331,000 to 336,000 of 434,600 busy, at two places in a `coin-start` run with the throttle held), so every frame would overrun and the game would run at half speed. *Inferred* that the real one does not. `vf2`, `vcop2`, `motoraid`, `skytargt` and `dynamcop` write 0 to 42 words a frame there, so they would not show it.
- *Observed (2026-12-26):* the game's timer constants are round at exactly 25 MHz (`0xC350` 2.0 ms, `0x5E9AC` 15.5 ms, `0x61A80` 16.0 ms), which supports that rate for the timers; it is not a measurement of the board.
- *Unconfirmed:* what else makes the cabinet's rivals quicker: an i960 slower than the model's high end (the course-load picture suggests slower than 3 clocks an instruction, `docs/hw/i960-timing.md`), a timer that does not count at 25 MHz (unlikely, above), or something not found yet.

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x5A379C-0x5A37B3` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit. The code is in work RAM,
  where the game copies it at boot, so it always runs on the
  interpreter.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 85.6%
  of its instructions through it, and the state hash is unchanged.

## Linked play (two to four real machines in one process; in the player as Link play)

In the player it is **Link play** (`make play GAME=srallyc PLAYERS=2`, the
launcher's Link play button; two to four machines on one split screen, one
controller each: `docs/play.md`, "Link play"). The game's side of it is its
`romset::LinkPlay` entry (`crates/romset/src/games/link.rs`): up to four
cabinets, LINK TYPE at EEPROM byte `0x0B` (CAR 1 to CAR 4), the settings
record's defaults and CRC.

The full account, with evidence, is in `docs/hw/link-board.md`; the
headless harness is `make link-run GAME=srallyc` (off by default: N machines
joined by a link hub, run in lockstep; section 9 of that document). The
first part of this list was *confirmed* against `make link-trace
GAME=srallyc LINK=fake,0,2` (a scripted partner), the second against the
two-machine spike:

- The game links only if the board is present (`0x1A14000` bit 0 clear; today
  the slot reads "none", and the game then resets its link and cabinet type
  to 0) **and** the EEPROM's LINK TYPE (test mode, GAME ASSIGNMENTS;
  image byte `0x0B` of the 128-byte `eeprom.bin`, work RAM `0x20201B`) is
  not NOTLINK: CAR 1 is the
  master, CAR 2-4 slaves, RELAY a relay. No DIP or input bit is involved.
- Handshake: write 1 to `0x1A14000` (the master first writes 1 to
  `0x1A14002`), poll `0x1A10000` for 1, then read the node ID
  (`0x1A10002`, **1-based**: the master is 1) and node count (`0x1A10003`); two barriers on the nodes'
  state words follow, then attract runs with the link on.
- Per frame, to the end of the race: one 448-byte block written at
  `0x1A12000` (state word, then the car's position, orientation, wheel
  floats, the race clock), and reads of the received blocks from `0x1A121C0`
  (**the game's own block, echoed back, is the last one**, `N - 1`; the
  others come first, a node's ring successor in block 0). Nothing
  waits on a partner's data once the barriers pass; with the partner's
  blocks 3 or 8 frames late the race still ran, a silent partner changed
  nothing visible, and the board's ready byte dropping (more than 10
  polls) leaves a race running alone (`POSITION 1/1`) and restarts the
  setup and attract modes.
- Run this way, a mirror partner (the game's own block, echoed as the
  other node's) takes it through attract, car select and a race with
  `POSITION 1/2`.
- **Two real copies of the game, joined by `LinkHub` (`make link-run`), run
  the whole link together**: the handshake (ready at frame 926, the board
  screens "THIS IS MASTER CONTROLLER" and "THIS IS SLAVE MACHINE", the two
  barriers at 1228 and 1351), the link attract (the "2 players can battle"
  screens, and its `0x18C` ring: 1 at 1360, go 2 at 1362, 0 at 1363), coin-up
  (frame 1560 in the run) to car select, the Desert race starting at frame
  **3103**, each car in the other's picture, `POSITION 1/2` and `2/2`, the
  results ("RETIRED RANK 1st" and "2nd"), and back to attract (frame 9982).
  Three and four machines do the same (`x / 4` on the screens). The slave
  copies the master's settings to its EEPROM at the first handshake.
- *Confirmed (by running it): FREE PLAY is the game's own COIN ASSIGNMENTS
  setting #26.* Test menu (`test@1300-1330`, then the service button moves the cursor and the test button selects):
  COIN ASSIGNMENTS shows "COIN/CREDIT SETTING #12" (2 coins 1 credit, both
  chutes) at the defaults; the test button on the setting line steps the
  number through #13 to #25 (the ladders of coins per credit), then #26, whose chutes both
  read FREE PLAY, then #1 to #11 again. Leaving the page, then the menu (the
  settings are written when the test menu is left), and diffing the 128-byte
  `eeprom.bin` of that run against one that entered and left the page without changing
  anything: byte `0x1E` 0x0B -> 0x19 (the setting number, 0-based: #12 -> #26), byte `0x04` 0x02 -> 0x03, byte `0x14` 0xF2 -> 0xFA
  and byte `0x1A` 0x02 -> 0x01 (what the game derives from it: not told apart
  further), then the header checksum at `0x00` (the same CRC-16 as above, which
  the game itself recomputed). With that image as the EEPROM, a boot shows "FREE PLAY"
  at the bottom of the attract screens (where it reads "INSERT COIN(S)"
  otherwise), and one start press, no coin, goes to CAR SELECT. In reModel
  that is `romset::LinkPlay::free_play` (the four bytes and the checksum fixed; a
  test builds the image and compares it with these values), applied with the
  linked play settings: `make link-run GAME=srallyc LINK_OPTS=--free-play
  INPUT=start@1560-1564,gas=0xff@3430-99999` races two machines with no
  coins (`make link-free-play-test`; "Free play" in `docs/play.md`).
- It needed two corrections to the first spike's guesses: the ID register
  is **1-based** and a node's own block is the **last** received one; with
  a 0-based ID and the own block first, two real machines hang the link
  attract for ever (a mirror partner could not show it).
- The other nodes' blocks may arrive 1 to 12 frames after they were sent
  (the delay D) without any reset or visible fault; the combined run is
  reproducible (the same combined hash on the interpreter, the JIT and
  with one thread) and a save of both machines **and the hub** resumes
  exactly. The board's flags are part of the state: save the machines
  without them and the link drops.

## Cheats

Pokes (`crates/romset/src/games/pokes/srallyc.txt`; `make ram-pokes
GAME=srallyc`), held by a tour with `poke=NAME@FROM-TO`, never applied
otherwise. Tours: `crates/romset/src/games/tours/srallyc.txt`.

- **Time never runs out** (`hold-clock`): work RAM `0x20b0b0`, a 32-bit
  big-endian long, held at `0x0e10` (3,600 frames, the 60 s the HUD shows).
  *Confirmed.* It is the stage clock in frames. Found with `make ram-search`
  on the `drive` tour (coin start, gas down, three scripted turns): across
  frames 3000, 3060, 3120, 3180 it is the only long that falls by exactly 60
  each 60 frames (`0xd3e`, `0xd02`, `0xcc6`, `0xc8a`). Two byte-wide
  counters beside it (`0x20aeb8`, `0x20d604`) fall by 1 a second and are
  probably the seconds the HUD draws (unconfirmed, not poked). The race
  starts the clock at `0xe10` (read `0xe06` at frame 2800), and checkpoints
  add to it (it climbed back to `0x31d` at frame 8500).
  - Without the poke, the `drive` tour's clock reaches 0 before frame 10000
    and the rendered frame at 10000 is GAME OVER.
  - With it (`clock-held`, held from power-on to frame 15000; the word read
    back as `0xe10` at frames 1000, 2000, 2800 and the later ones sampled),
    the same drive shows the HUD countdown at 60 and the race goes on: at
    frame 10000 the car is still on the stage, at 14000 the "FOREST STAGE
    CLEAR! TRY NEXT STAGE!" screen. Checked on rendered frames (`make run`
    with `poke=0x20b0b0:0xe10:l@0-15000` in `INPUT`, `SNAP=1000`) as well
    as by RAM. Holding it from power-on does not stop attract, the coins,
    car select or the countdown: the run reaches and drives the stage.
  - Only meaningful in a race: outside one the word is 0 (frames 1000 and
    2000 of the unpoked run); the poke writes it anyway, harmlessly.
  - Not tried: later stages (the scripted driving ends at the first
    stage's clear), and whether the clear time or rank screen changes
    (the HUD's total time still runs).

### The other releases (srallycb Rev B, srallyp Pro Drivin' prototype)

Both share `pokes/srallyc.txt` (`romset::games::pokes`), so `hold-clock` is
offered as a cheat for them too. *Confirmed* on each (2026-11-28), with the
`drive` tour's inputs run by hand (`--input`, no tour file is shipped for the
variants, as tours are frame counts of the parent):

- `ram search` at frames 3000, 3060, 3120, 3180 (`dec=60` each) gives exactly
  one long on each: `0x20b0b0`, `0xd3e -> 0xd02 -> 0xcc6 -> 0xc8a`, the same
  address and values as the parent (the prototype's different liveries and
  scenery do not move it).
- Rendered frame 10000 of the drive without the poke: srallycb shows GAME
  OVER; srallyp shows RETIRED (rank 1st, Forest RETIRED, the clock ran out).
  With `poke=0x20b0b0:0xe10:l@0-15000` both are still on the stage with the
  HUD clock at 60, and at frame 14000 both show "FOREST STAGE CLEAR! TRY NEXT
  STAGE!".
- Not tried: later stages on either; the prototype's other stages.

### HUD at the edges in wide views (the rev counter needle)

*Confirmed (2026-12-06, by running it at 3440x1440 and 5120x1440, frame 4000,
`--aspect fit --hud edges`, and by dumping each frame's 3D windows):* the
tachometer's needle is one flat polygon in a 3D window of its own, and the
window's number is not fixed. In the dash view (the game's default) the
windows are 0 the scenery, 1 the needle, 2 the rear-view mirror's frame and
3 its picture. In the view button's car views (close and far follow) the car
is drawn in a window between the scenery and the needle, so the needle is
window 2 and window 1 holds the car (about 290 polygons) and there is no
mirror. The per-game data named window 1, so in a car view the needle
(window 2) stayed where the dial was in the 4:3 picture, which in a wide view
is over the car, while every car polygon centred inside the dial's box (the
car's left-rear corner) moved to the edge with the dial. The data now
selects the needle by its shape, a window of one full-screen polygon after
window 0 (`hud_element_windows: &[HUD_LONE_POLY_WINDOWS]`), which is
the needle in all four views and not the mirror's frame (clipped to the
mirror's box). Checked at 16:9 (bit-identical to before), 21:9, 32:9.
*Unconfirmed:* the same one-polygon needle rule in `srallycb` and `srallyp`
(they share the data; not rendered in the car views).

### Wide views: sky shape

- *Confirmed (by running it, frame 4000):* the sky is 3D: a ring of textured quads (block 39/69,
  256x256 texture, far keys) with vertices clamped to the geometrizer's +-992 range, over a flat
  blue rectangle (-52..548 by -98..202 game pixels) that shows above the ring's top edge. The
  dark plain-blue region with diagonal edges at the top (before 2026-12-14) was that rectangle and the
  ring's sloping top edge: the geometry is the game's own and the 4:3 view has the same edges. It was
  not a widening seam, and no polygon is cut at the widened clip. The *colour* was the bug (next entry).
- *Confirmed (by running it, 2026-12-14, issue #44: scripted race as in the Desert section, save state
  at frame 8,100 in the Forest stage, a capture there, `make scene-probe` on pixels at the top):* the
  "blue shadow at the top of the screen" a macOS player reported on the second stage (Forest) was an arc
  about 50-100 px tall at 1440 lines above the START/GOAL bar, in the 4:3 picture too. The rectangle is
  the tile layer's backdrop (palette entry 0, plane B pen 0 under it), the ring is the 3D sky polygon
  (colour 1, luma 255, luma table 0). The game makes the two match: the ring's top texels go through the
  colour translation tables' 3D row for colour 1 (lowest level 102, 133, 217), and the backdrop colour
  (5-bit 6, 11, 24) goes through the tile column `0x40`, which is a curve here (96, 133, 214). reModel drew
  the tile layer from the palette's own 5-bit values (49, 90, 198), skipping the column, so the backdrop
  came out much darker than the ring's top: a seam the game never had. Now a tile colour goes through the
  column when the column is a curve (`video::TileTable`, `docs/hw/tilemap.md` 4.2, `docs/hw/model2.md`
  6.1), and the sky is one colour from the ring's top to the backdrop (checked at frame 8,100, before and
  after). Side effect, the same rule on every tile colour of this game and `stcc`: tile colours with low
  components are lifted like the 3D layer's (the tachometer's red band, the red HUD headings and the
  BEST TIME heading are orange-red instead of pure red); white, yellow and the digits are unchanged
  within a few levels. *Unconfirmed on hardware:* that the monitor shows the tables' values as they are
  (the 3D layer has long been drawn that way); a monitor black level that takes the low end off both
  layers would darken the sky and the backdrop together and keep the seam hidden, and would keep the HUD's
  reds red, but the games' tables for this board give no sign of a floor (`model2.md` 6.1).
  *Checked (2026-12-14, from the capture's palette RAM, nothing else):* the column is read as the 3D
  path reads the table (row = the 5-bit component, 256 words a row, column `0x40`); it is the same in
  all 35 captured frames (no fade), 0, 38, 54, 66 ... 255, a smooth gamma-like curve (close to
  `255 * (c/31)^0.55`), and past column 63 every row holds one constant, so the layout is right. The
  HUD reds in tile palette RAM include (31,0,0) and many (31,4-6,0): through the column the latter
  have green 78-96, orange. No mapping can keep both the backdrop (red 6 must become 96) and these
  reds pure (green 6 must stay about 49): the same input would need two outputs, and nothing the game
  writes separates them (one column, no per-plane or per-bank selector found; tile entries carry only
  bank and priority). So the orange is what the table says; whether the cabinet's monitor shows it
  so is *unconfirmed*.
- *Confirmed (by running it, 32:9 and `--capture` tile RAM, coin-start with gas to frame 6,900, the first stage reached):* no tile sky either: all four tile maps are blank or HUD-only and every scroll register is 0 through the race, so there is no tile-map seam and nothing for `SkySpec`. `srallycb` and `srallyp` were not run (they share the parent's scenery; *unconfirmed*).

- *Confirmed (by running it, 2026-12-23):* the windows of the grey stone building at the
  Desert start vanish for single frames while the car waits (issue #56): the window and its
  wall sort equal once rounded, and the wall is drawn over it. Windows of the building beside
  it never show for the same reason. Sorting at full precision, with keys that are nearly equal
  left to the list's order, shows them and keeps the lettering of the "SEGA SATURN" boards,
  which is a hair behind them. That rule fits the evidence; the board's own is unconfirmed:
  `docs/hw/geometrizer.md` 4.6 and 4.7.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC6-15, 45-50, 54, 55, 79-89 all GOOD. `srallyp` (the prototype) reads **IC12 and IC13 BAD** (*unconfirmed* cause: those are the program's RAM copy, and the prototype's program carries the parent's CRC table, so a dump of the prototype's own program would not match it; every other chip GOOD).

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, 2026-12-10):* **the settings are in the EEPROM**, and nothing else keeps them. TEST MENU rows: MEMORY, INPUT, SOUND, C.R.T., COIN ASSIGNMENTS (5th from the top; the cursor starts on EXIT and the service switch moves down), GAME ASSIGNMENTS (6th), OUTPUT, DRIVE BD, BOOKKEEPING, BACKUP DATA CLEAR, EXIT. COIN/CREDIT SETTING #12 to #13 and GAME DIFFICULTY NORMAL to EASY were set and the menu left through EXIT; `eeprom.bin` changed (17 words programmed). A second start with only that `eeprom.bin` (no SRAM) showed both values on their pages, so the EEPROM alone keeps them, which is what the player keeps for the game (it has no `Kept` entry).
- *Confirmed (by running it):* the backup SRAM at `0x1D00000` does not hold the settings. It is written all the time: about 4 KB at boot (initialisation), then in attract a few counters (about 40 bytes in the 256-byte blocks 0, 1, 0xC, 0xD, 0xE differ between frame 1250 and frame 6000) and, after a coin and a start, about 30 more (blocks 2 and 0xF too). What they are is *unconfirmed* (bookkeeping and running counters, by their size and how they change); a game over and a high-score entry were not reached, so whether high scores are kept here is *unconfirmed*. The player did not keep the SRAM for this game, so such data started empty on every launch (issue #43: Sega Rally's high scores reset each time).
- *Confirmed (by running it, `make run` scripted race as in the section above, 2026-12-14):* a finished Desert stage ("STAGE CLEAR", a ranked time) leaves `eeprom.bin` byte for byte unchanged, while the SRAM differs from a coin-start-only run in 66 bytes (blocks 0-2 and 0xC-0xF), among them a new 6-byte entry at `0x2F0` written again at `0xF58`, which is what a time record kept twice looks like. *Unconfirmed:* the record's layout, and that the best-time table itself is that entry (no ranking screen was read back). So the records are not in the EEPROM; they are, by the evidence, in the SRAM, and the player now keeps the whole SRAM of every game in `sram.bin` between sessions.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/srallyc.txt`. All found by running the game in reModel's own tools, on one course with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-21 and 22), places 15, 14, 13 and 12 on the first stage's default course only:* **the place** is the byte at work RAM `0x20AB40`, the HUD's POSITION (15/15 at frame 2500 of the Delta tour, 14/15 at 2640; 13/15 at 3450 and 12/15 at 8250 of the drive tour, the word reading the same). It gives `game.position` (field of 15) and the events **`event.overtake`** and **`event.overtaken`**; **`event.checkpoint`** is the stage clock rising (1990 to 2990 between frames 3800 and 4000 of the Delta tour). *Unconfirmed:* places 1 to 11, and that the field is 15 on other stages or courses (the `/15` was seen on one); 0 in attract and before GO.
- *Confirmed (pulse and blink seen; purpose unconfirmed; by running it, coin-start, output port 5 of the 315-5649 on the 2A board, 2026-12-15):* port 5 (`docs/hw/peripherals.md`, port F) bit 0 is a pulse of about 6 frames at each coin (frames 1108 and 1158); that it is a coin counter is *unconfirmed*. Bit 5 (`0x20`) blinks, 32 frames on and 32 off, from the start of the race (frame 2640) to the end of the run, and is not changed by the view button (pressed at frames 3000 and 3400). *Unconfirmed:* that it is the view lamp (by analogy with Daytona, where the blinking bit is the chosen view's lamp); the START lamp was never seen lit, and no lamp test was driven. `crates/romset/src/games/signals/srallyc.txt` has it as a commented-out `lamp.view1` (a table line would override the input fallback), until a lamp test confirms it.
- *Confirmed (by running it):* **the speed** is the float at work RAM `0x20B0B4`, metres a frame: km/h = floor(v * 216), equal to the speedometer over a run; about 1.04 (225 km/h) was the top seen, so the table's maximum is 1.05. **The clock** is the 32-bit word `0x20B0B0`: frames, 3600 at GO (60 s), the digits turn red or flash at 5 s (300). The table gives `game.time_left` (0 to 3600), `game.time_low` and a gate from it.
- *Derived, not a flag the game keeps:* the play gate is the clock above 0: speed, clock and position read 0 in attract (the demo race included) and before GO, and after time up they freeze with the clock at 0. No cleaner play flag was found (`0x2008C8`, `0x200A6A` vary). *Attract evidence (2026-12-22):* a 30,000-frame run from power-on with no input, read every 10 frames (3,000 samples), reads the clock `0x20B0B0` and the speed `0x20B0B4` as 0 at every sample, so the gate stays shut. There is no lives or health word, so no final-loss case: the events (overtake, overtaken, checkpoint) are not tied to one.
- *Unconfirmed:* gear `0x500078`, rpm and lap (none is in the table; the position `0x20AB40` is, above).

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the CHAMPIONSHIP TOP 16 ranking is one table with
its heads, in the middle; the game and car selects are pages. (`--aspect 21:9 --hud
edges`; `docs/play.md` has the rules.)
