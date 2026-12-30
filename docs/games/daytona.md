# Daytona USA (`daytona`, the original Model 2, 1994)

Status: **plays** (`make play GAME=daytona`; the launcher's Model 2
group): it boots to its attract mode, draws it in 3D, textured, and
`coin-start` reaches a race on each course that drives (and runs out its
clock), with music and effects (the sound board model, not yet checked by
ear against a cabinet). The keys steer
through a ramp, as the game wants a wheel that can't jump to full lock
(below, "the handling"). Known issues: no whole 8-lap race has been
steered to the flag, and the clones are not added. The
first game on the original Model 2 board (`Board::Model2`,
[`docs/hw/model2.md`](../hw/model2.md)); `vcop` and `desert` are on the
same board.

## What's known

- *Confirmed:* the manifest verifies (34 chips of the merged
  `daytona.zip`: revision A's program `epr-16722a.12`/`-16723a.13` and
  main data `epr-16724a.6`/`-16725a.7`, the rest shared with the clones).
  The chips' roles were worked out from the data (`docs/hw/model2.md` §3);
  the emulator's .dat was used only as a catalogue of which file names
  belong to which set.
- *Confirmed (by running it):* the i960 boots on the 2A board model with
  three changes (`docs/hw/model2.md` §2): the program ROM's second half at
  `0x220000`, where the code runs; the I/O registers at `0x1C00000 + 2N`;
  and the I/O board's command register and 128-byte buffer at
  `0x1C00040`/`0x1C00042`/`0x1C00200`. Without the last the boot waits
  forever for status `0x40` (`0x228D6C`).
- *Confirmed (from the code and the run):* **the settings live on the I/O
  board**: at boot the game asks the board for its 128-byte record (command
  3), copies it to the SRAM at `0x1D00000`, checks it (a "SEGA" header, a
  version, a CRC-16) and otherwise takes the program's defaults, which
  are a **linked** cabinet (link ID MASTER, cabinet TWIN). With no
  network board (`0x1A14000` bit 0 set) a MASTER shows "NETWORK BOARD NOT
  PRESENT", "CANCELLED" and restarts, over and over. The manifest's
  `backup_ram` is the defaults with the link ID at byte `0x0B` set to
  SINGLE and the CRC to match; with it the network check is skipped and
  attract runs. (The settings screen at boot then reads LINK ID SINGLE,
  CAR NUMBER 1, COUNTRY JPN, DIFFICULTY NORMAL, ADVERTISE SOUND ON, GAME
  MODE NORMAL, RIVAL ARROW ON, one coin a credit.)
- *Confirmed (by running it):* the TGP program (2,024 words, in main data
  `.6/.7`) is uploaded at frame 14 and runs on the MB86234 interpreter
  with **no word of an unknown form** and no unknown external access, in
  attract and a race (a 500M-instruction coin-start run, 92 million TGP
  words); the game calls about 40 functions, all through the command
  ports (the load check only polls the status register, `0x980004` bit 0,
  then writes command port 8: no answer is read). Three findings made it
  run (`docs/hw/mb86234.md`): its data ROM pair is `.28` low, `.29` high
  (it starts with an identity matrix); it reads that ROM by putting the
  address in the bus register (`docs/hw/model2.md` §4), so the
  interpreter now takes the external address's high bits from there; and
  its function `0x36` calls routines through addresses it keeps in RAM0
  (`BF66 0035`), which the interpreter took as registers: the TGP jumped
  to 0, restarted, and attract froze on its first 3D frame. A function
  unit port `0x22` (read after an angle is written) is taken to be -sin
  (*hypothesis*, which its one use supports: below).
- *Confirmed (by running it):* `coin-start` (one coin, start, the
  accelerator on the CIRCUIT SELECT screen and again on MISSION SELECT)
  starts a Beginner race with an automatic: the rolling start, then with
  the accelerator held the car pulls away (206 km/h on the speedometer
  under the rev gauge at frame 2,780; the big number above the gauge is
  the time left, which an earlier note here took for the speed; the lap
  timer running, "POSITION 40/40"), runs into the wall on the first
  bend with the wheel centred, and turned (`wheel=0x40` for a second)
  spins round to face the wrong way ("逆走"). Without the RAM0 call fix
  the race stayed in its rolling start at 50 km/h.
- *Confirmed (by the pictures):* attract draws the AM2 logo, "©SEGA
  1994", the attract races in 3D (the oval's banking and stands, a
  mountain pass with rock walls, a forest road, cars with their liveries,
  sky with clouds), the "V.R." view-button screen and the ranking tables,
  textured and lit, with the 2A layouts of polygon and texture ROM and
  video RAM.
- *Confirmed (from the code, and by running it):* the test menu's **MEMORY
  TEST** (cursor to MEMORY TEST, START; it says PLEASE WAIT for roughly 1,000
  frames of the test) lists two groups. The first, **IC 6-13**, is a
  ROM checksum: a table in the program (`0x22F980`) gives each IC's number,
  the address of its first byte, a stride of 2 and a byte count; the routine
  at `0x292D8` runs a CRC-16 (CCITT polynomial `0x1021`, start 0, the table
  at `0x239DE0`) over that many bytes and compares it with a 16-bit value
  from the table at ROM `0x180`. Each IC is one byte lane of a 16-bit bus:
  IC 6 the even bytes and IC 7 the odd bytes of `0x2800000`, 8/9 of
  `0x2400000`, 10/11 of `0x2000000`, 12/13 of the program's RAM copy at
  `0x200400`. The counts are `0x100000` for 6-9, `0x200000` for 10/11 and
  `0x1FE00` for 12/13. The bytes seen are the halves of the chip pairs as
  the loader builds the bus (the CRCs of 8-13 come out as the table's
  values). The second group, **IC 45-50, 54, 55**, is RAM read and write
  tests (tile RAM at `0x1000000`, the palette at `0x1800000` and others; a
  table at `0x22FA10`, a pseudo-random pattern from `0x1234ABCD`), which
  the board model passes (not decoded chip by chip).
  *Before:* **IC 6 and IC 7 BAD**, everything else GOOD. *Cause:* the test
  reads `0x100000` bytes at stride 2 of `0x2800000`, which is a 2 MB window,
  but `epr-16724a.6`/`-16725a.7` are two 512 KB chips (1 MB as a pair) and
  the packed bank ended there, so the second megabyte read as zero. The
  table's values are the CRC of the pair **repeated**: the CRC of the 1 MB
  twice over matches both (`0xD499`, `0xB85C`), a zero or `0xFF` fill does
  not. The board decodes one address line fewer than the window has, as with
  `stcc`'s main data pair in its slot (`model2c.md`). *After:* the pair
  repeats through its 2 MB window (`Game::last_main_pair_window`); IC 6-13,
  45-50, 54, 55 all read GOOD.
  *Confirmed (by running it, a temporary read counter):* the game does read
  the second megabyte in play, and the coin-start benchmark's state hash
  changes with it (`e15632c50ca3f9f2` to `164e7e2f726ef9f2`). Exactly one
  routine does, at i960 `0x16D0`-`0x1728`, once, at frames 164-184 (the
  boot, before attract): 22 passes of 2,048 words from `0x28F5000` to
  `0x290B000` (88 KB), each stored through the geometrizer-side port
  window to `0x805000`; the last 44 KB of the 88 KB (`0x2900000`-`0x290AFFF`,
  22,528 halfword reads in a loop at `0x1700`/`0x1704`) lie in the mirrored
  megabyte and, mirrored, are the first 44 KB of the pair (`0x2800000`+),
  where before they were zeros. That the game's own loader runs past the
  pair's end is itself the evidence that the hardware has data there: the
  memory test's stored CRCs agree. What the upload is for is *unconfirmed*;
  the pictures do not depend on it: eight snapshots of the coin-start run
  (frames 300, 900, 1500, 2100, 2700, 3300, 3900 and the end of the run,
  attract through the race) are pixel-identical before and after.
- *Confirmed (from the game's own input test, test menu, by running it):*
  hold the test switch in attract (`test@1300-1330`) for the **TEST MODE**
  menu (BOOKKEEPING, GAME SYSTEM, COIN ASSIGNMENT, INPUT TEST, OUTPUT TEST,
  DRIVE BD TEST, SOUND TEST, TGP TEST, MEMORY TEST, BACKUP RAM CLEAR,
  EXIT; the screen says GREEN cursor up, RED cursor down, START select;
  with the model, the service switch moved the cursor down and the fourth
  view button up). INPUT TEST lists CHUTE1/2, SHIFT1-4, VR1-4, START,
  TEST-SW, SERVICE-SW and the raw bytes of HANDLE, ACCEL and BRAKE (a 0
  prints as a bare `H`). Driven from the scripts it showed:
  - register 8 (port 0): coin 1 `0x01` (CHUTE1), coin 2 `0x02` (CHUTE2),
    test `0x04`, service `0x08`, start `0x10`, VR1 `0x20`, VR2 `0x40`,
    VR3 `0x80`; register 9 bit 0 (port 1 `0x01`) VR4;
  - analog channel 0 = HANDLE, 1 = ACCEL, 2 = BRAKE, each read raw: the
    wheel reads `80H` at rest, the pedals `0`; `wheel=0x40` read `40H`,
    `gas=0x80`/`0xFF`, `brake=0x80`/`0xFF` read back the same.
  *Confirmed (from the code, `0x57A8`-`0x582C`):* the wheel is an
  **absolute position**: `v` is the byte, `d = v - 128`; `|d| <= 5` is a
  dead zone (steering 0), otherwise steering = `(|d| - 5)`, clamped to 75,
  times 255/150, signed: **below `0x80` is left, above is right**, full
  lock at `0x30`/`0xD0`. (A step of one unit past the dead zone is a
  steering value of 1 of 127; `0x7C` and `0x84` drive exactly as the
  centre.) The same value picks the course on CIRCUIT SELECT ("select
  course by steer"; the accelerator chooses): centre and left Beginner
  (8 laps), about `0x98`-`0xB4` Advanced (4 laps), `0xC8` and more Expert
  (2 laps), as a position that has to be held when the accelerator is
  pressed; MISSION SELECT takes the wheel the same way (Automatic at the
  centre, Manual-4 to the right).
  *Confirmed (from the code, `0x1D950`, `0x10830`):* the gear lever is
  register 9 bits 4-6 (port 1, as `srallyc`'s): a table at `0x230D1C` turns
  the pressed bits into a gear (bits 4+6 gear 1, 5+6 gear 2, 4 gear 3,
  5 gear 4; none, 4+5 and 6 alone neutral), the same bit patterns as
  `srallyc`, so the manifest gives it the same `Shifter`. *Confirmed by
  running it:* with the gear buttons held, the input test's SHIFT1, SHIFT2,
  SHIFT3 and SHIFT4 light for gears 1 to 4. *Not driven:* a Manual-4 race.
- *Confirmed (from the sound program, and by running it):* the sound
  board is not the 2A/2B/2C one: a 68000 (program `epr-16720.7`, RAM at
  `0xF00000`) taking the i960's MIDI-style bytes on a UART in its level-2
  interrupt, two MultiPCMs (`.32`+`.33` the music's samples, `.4`+`.5`
  the effects'; banked by MB) and an OPN2 FM chip that the program uses
  only for timer B, its tempo (`docs/hw/model2.md` §5,
  [`docs/hw/multipcm.md`](../hw/multipcm.md)). Modelled as
  `sound::PcmBoard`: `make sound` renders the captured link, and the
  player and the browser play it live. In a coin-start run the music
  starts 3.3 s after boot; the attract tune is about 100 beats a minute
  and the Beginner race's about 139 (with the FM chip's clock *assumed* 8
  MHz), in tune with A440 within about 5 cents; attract plays at a lower
  level than the race (the host sets it). *Unconfirmed:* the clocks, the
  envelope and LFO timings, the board's mix.
- *Confirmed* (issue #60): `epr-16721.8` is the sound board's second
  program chip, at 68000 `0x80000` (`docs/hw/model2.md` §5), with the
  sequences of tunes `09`-`0E`, `10`-`1E`, `20`-`2A` and `2C`-`2F`.
  Without it those were silent or noise. When the game sends them
  (`ae 10 nn`; course order Beginner, Expert, Advanced, from i960
  `0x501A98`):
  - race music, table `0x28050F0`: `07`, `09`, `04`: **Expert had no
    music** (seen in a run);
  - the finish (state 23), table `0x280EEB8`: `06`, `0A`, `03`: Expert's
    was missing (seen by forcing the state with a poke);
  - the name entry (state 27), table `0x2810D58`: `0C`, `0D`, `0B`: all
    three courses' were missing (Expert's seen by forcing the state);
  - after the initials are typed, table `0x2399E0` picks `16` or, for
    particular initials, another tune, most of them in the second chip
    (*read from the code, not seen in a run*).
  Attract (`08`), course select (`01`) and the game-over tune (`02`) are
  in the first chip and were always right. *Not run:* a race driven to
  the finish, and link play.
- *Inferred (from the game's samples):* **the MultiPCM plays a sample at
  its stored rate at octave 1**, not 0: the model played every sample an
  octave high and twice as fast ("too fast, pitch too high" in play).
  The announcer's "GENTLEMEN, START YOUR ENGINES" (second chip, sample
  47, keyed at octave -1 at frame 1852 of a coin-start run) now lasts 2.6
  s, the time the game shows its title card (frames 1852-2012), at a
  man's pitch (185-200 Hz; it was 1.3 s at 370-400 Hz), and 77 of the
  samples the game plays are keyed mostly at exactly octave 1, F 0
  ([`multipcm.md`](../hw/multipcm.md), "Base rate").
- *Confirmed (by running it):* the idle loops are the waits on the
  frame counter byte at work RAM `0x500000`, in the main loop
  (`0x1394`-`0x13A0`) and the boot screens' (`0x1B8B8`-`0x1B8C4`): 74 to
  78% of the i960's instructions are skipped in coin-start runs.

- *Confirmed (by running it):* **a race ends and returns to attract.**
  Driven with the accelerator held and the wheel centred (the car runs into
  the wall at the first bend and sits there), Beginner counts its clock
  (the number above the rev gauge, about 99 seconds) down in about 6,000 frames,
  shows "RESULTS 40th", "GAME OVER" and goes through the title and the
  attract races again: no hang, crash or misdraw on that path. (40th, so
  no name entry.) Advanced (20 cars by the HUD's POSITION, `wheel=0xA4` held through the
  accelerator at CIRCUIT SELECT) and Expert (`0xE8`) end the same way
  (RESULTS 20th and 30th). Not done: a whole
  8-lap Beginner race to the flag; the car wants steering through the
  bends (a steering script, below).
- *Confirmed (by running it):* **the Advanced and Expert races draw**
  (fixed; they used to show only sky and sea, with the HUD, lap and time
  running and the marker moving on the mini map, from the start lights
  on). The cause was the TGP model's special values: the car code at
  i960 `0xFFE8` divides (function 3, `a * 1/b` through the reciprocal
  port) by the sine of an angle difference that is sometimes 0, and then
  multiplies the result by the cosine of a quarter turn, 0. With IEEE
  rules that was infinity times 0, a NaN (from frame 2,170 of an
  Advanced coin-start run), which reached the position of the car the
  view follows (`0x170`/`0x174` of the object at `0x511400`, i960
  `0x102A4`-`0x102AC`) when the race started at frame 2,400; the view
  was then lost. The MB86234 model now takes exponent 255 as an ordinary
  binade and saturates beyond it (no infinities or NaNs: a *hypothesis*
  for the chip, [`mb86234.md`](../hw/mb86234.md), "Special values"), and
  both courses draw road, scenery, cars and the player's car all race
  (coin-start runs with `wheel=0xa4@1450-1520` or `wheel=0xe8@1450-1520`
  and the accelerator held, to frame 6,200). Beginner met the same
  infinity but drew. *Unconfirmed:* what the hardware does with a
  division by 0 (the reciprocal port's output for 0 is this model's).
- *Confirmed (by running it):* **the V.R. screen's view preview draws**
  (fixed; it used to show only the sky, mountains and grass after the
  first view, from frame 2,247 of attract). The camera eases toward each
  view's distances from the view table in backup SRAM (`0x1D00220`, 20
  bytes a view, copied from the program's defaults) at i960
  `0x99B0`-`0x9A38`: `(target - now)` scaled by 2^-3 with `scaler` (opcode
  `0x677`, a single real). The interpreter ran `scaler` as `scalerl`, the
  long-real form: it scaled the register pair as a double, changing the
  next register (the next distance) instead, so on the switch to view 1
  the camera's height went to -148,000 and then off in millions. No TGP
  special value was involved (no NaN or infinity reached memory in the
  segment). The i960 interpreter's `scaler` is now single precision (a
  CPU fix: any game's `scaler` was wrong). *Not checked:* whether the
  race's handling (below) went through it too.
- *Confirmed (from the code):* **the colours sit on a black pedestal the
  game sets for its cabinet's monitor** (CABINET TWIN: 100.5 of 255,
  DELUXE: 69.5; `docs/hw/model2.md` §6). Drawn as they were, every colour
  was lifted onto a grey floor: the Hornet's red came out pink, its blue
  pale and the road nearly white. The renderers now show the pedestal as
  black on this board, in software snapshots and on the GPU alike.
- *Confirmed (from the code and by running it):* **the handling**: why
  the car was twitchy from the keyboard ("very jerky", snapping left and
  right). The wheel's path, traced per frame (logs of work RAM and of the
  TGP calls from a local debugging build, in a coin-start race with the
  accelerator held, steering from frame 2,780 at 206 km/h):
  - The ADC is read sanely: the four samples the game averages (I/O
    registers 0-7, `docs/hw/model2.md`) give the scripted byte every
    frame, with one in-between value on the frame it changes (`0xD0`
    pressed: steering 25, then 127). No noise, spikes or jumps.
  - `0x57A8`: steering -127..127 (above) into `0x501050`. The car's
    routine (`0xF048`, object `0x505180` for the player's car in these
    runs) keeps `(steering * 256 + last) / 2` at `0xBC`: a one-pole
    filter that **halves the gap each frame**, the game's only smoothing.
    `0xFD50` makes the front wheels' angle from it, `-(it >> 3)` at
    `0x128` (in 1/65536 turns): full lock is `0xFE0`, 22 degrees.
  - `0xFFE8`-`0x10214` turns that into yaw through the TGP: a bicycle
    model, the turning radius from the wheelbase (2.75) by the law of
    sines over the front and rear angles (functions 29, 27, 3, 30, 10:
    `x sin a`, `sin a`, `a / b`, `x cos a`, an atan2), then the yaw step
    as speed (`0x34`, 0.895 a frame) over the radius times 10430.4
    (65536 / 2π) (functions 36, 41, 40, 37), added to the heading at
    `0x58`/`0x48`. The values check by hand: at frame 2,781 the angle
    difference is -10.6 degrees, the radius 2.75 / sin 10.6° = 14.9, and
    0.8965 / 14.75 radians is the 634 units (3.5 degrees) the heading
    moves; the speed byte at `0x18` (206) is the speedometer's km/h and
    0.895 m a frame is 54 m/s, the same speed. Nothing out of range, no
    saturated values on this path while turning (the 2^128 of a straight
    line only gives a yaw step of 0, as it should).
  So the emulation does what the code says; the cause is the input. A
  key holds the wheel at full lock (`0xD0`) from one frame to the next,
  which a cabinet's wheel can't do; the game's filter gets the front
  wheels to 22 degrees in two frames, and at 200 km/h the heading moves
  7.5 degrees in one frame, swings back past where it started when the
  key is let go (+2.9 degrees the other way) and settles over 20 frames:
  a 6-frame tap moved the heading 30 degrees all told for a net 2. The
  fix (`KeyRamp` in the manifest, docs/play.md "Digital steering"): the
  keys and d-pad turn the wheel to full lock over 12 frames and let it
  back in 6; a stick goes straight through. The same tap then peaks at
  1.5 degrees a frame with no swing back (heading 0 to -3.7 degrees,
  30 degrees of movement down to 11); four alternating 6-frame taps
  (left, right, ...) went from 107 degrees of heading movement and 7.7
  a frame to 42 and 1.6. (Measured with scripts holding the values the
  ramp gives, frames 2,780-2,850 of `coin-start,gas=0xff@2300-99999`.)
  *Unconfirmed:* how fast the cabinet's wheel can really be turned (the
  12 and 6 frames are chosen to feel right, not measured), and the
  slip terms at `0x18C`/`0x18E` (the heading rebounds by about half
  within 3 frames of a step, with the wheel still held), which look
  like the game's own tyre model. `srallyc` handles the keys' switch
  well (span 112) without a ramp; its steering code was not traced.
  The wheel's own dead band (|d| <= 5) is in the manifest as `game_dead: Some(5)`;
  a pad stick with a steering feel on skips it (docs/play.md, "Steering feel"),
  so the first deflection past the player's dead zone reads 6 (steering 1).
  *Not measured on the car yet:* the heading per frame with the rate limit; a
  playtest decides which feel is the default.
- *Confirmed (by running it):* **input lag** (`make input-lag GAME=daytona`,
  `wheel=0xD0` held from frame 3300 of a coin-start run with the
  accelerator held, and from 2900): the picture changes in the first frame
  that can read it, so `input_lag` and `run_ahead_max` are 0.
- *Clones:* the merged `daytona.zip` carries the chips of `dayton93`
  ('93 Edition: `epr-16530a/16531a.12/.13`, `epr-16534a.6`/`16535.7`, other
  main-data chips), `daytonas` (Saturn Ads: `epr-17965/17966`,
  `epr17967/17968`), `daytonase` (Special Edition: `epr-17369a/17370a`,
  `epr-13731/13732`), `daytonat` and `daytonata` (Turbo: `turbo1/2.12/.13`,
  `dayturbo.12/.13`), `daytonagtx` (GTX2004: `gtx.12/.13`, `bank0/1.bin`)
  and `daytonam` (To The Maxx: `maxx.12/.13/.14`), by the emulator's
  catalogue. None added: most replace the program and part of the data,
  so each needs a layout check and the Turbo, GTX and Maxx sets are
  patches on other hardware revisions (unconfirmed).
- *Confirmed (by running it; the cause and the fix are a hypothesis for the
  chip):* **a car thrown off the course for good** (found from a playtest:
  a collision on the Beginner straight flipped the car onto the grass, where
  it stayed with the speedometer at 0%). The collision response (i960
  `0x16698`, from the wall check at `0x16574`) asks the TGP's function `0x2B`
  with the course polygon the car touched, the car's x, y, z, its heading and
  a frame count (21); the reply is a per-frame step toward that polygon's
  centre, which the game adds to the position for the 21 frames of the hit
  (`0x1E4`-`0x1EC` of the car object, added by `0xF2DC`). The TGP program
  works the centre out as the sum of the polygon's four corner coordinates
  times a constant it makes with `ctrl 0 = 0x10; acc.e = 0x7D`, 0.25 if the
  control write clears the accumulator. The model kept the accumulator's
  old mantissa (the heading, as a float, from the line before), so the
  constant was the heading's turn fraction (0.33 at heading `0x53E0`) and
  the step aimed at a point up to 30% beyond the centre of the sum, 55 and
  65 units from a car that was 1 and 20 from it: the car was thrown over the
  barrier at 4 units a frame, to a spot outside the course's
  ground cells (the cell grid at `0x2008584` of the main data has no polygon
  there), where the ground query (i960 `0x11C28`) finds nothing, gives
  surface type 1 on all four wheels, and the wall check hits again every
  frame (halving the speed and re-arming the 21-frame timer at
  `0x5010C4`): no way back, since nothing moves the car. Reproduced from
  boot: the `wall-throw` tour (`crates/romset/src/games/tours/daytona.txt`, a
  fixed fuzzed wheel script of a coin-start race with the gas down) hits the
  wall at frame 6,447 near (199, 146) and ended at (399, 286) with no ground
  under it; `make daytona-wall-check` runs it and checks the car stays on the
  course. Fixed in the chip model: an exponent immediate straight after
  `ctrl 0 = 0x10` loads the whole register (mantissa and sign 0), for the
  next word only. The rules that describe a chip better were tried against
  every TGP program (daytona and its variants, `vcop`, `desert`, `srallyc`,
  `vf2`, `vcop2`, `skytargt`, `manxtt`, `motoraid`, `dynamcop`, `zerogun`,
  `pltkids`: 11 distinct programs, 298 exponent immediates, 71 on the
  accumulator): an exponent
  immediate that always clears the mantissa (all registers, or only the
  accumulator) changes the hashes of `srallyc` and, for all registers, of
  every other game too: the programs normalise values with `acc.e = 0x7F` and
  `r10.e = 0x7F` and need the mantissa kept; control 0 bit 4 as a mode that
  stays on does too, because `srallyc` leaves control 0 at 0x10 (from its
  `0x078`) for its whole run and executes 217,000 exponent immediates on
  mantissas it uses (`0x663`, `0x31B`, `0x1AE`...) in the 600M-instruction
  coin-start run; and daytona's main loop (`0x04E`) sets control 0 to 0x14, so
  bit 4 is set almost always there. Only the next-word rule keeps every
  hash. *Unconfirmed:* that the hardware's control 0 does this (an
  immediate write that loads a whole register is the nearest reading); the
  game's use only needs the 0.25. *Unconfirmed:* what the hardware does when
  a car does leave the ground cells some other way.

## Views

*Confirmed (by running it, `make run` snapshots of a race, 2026-12-23):* each
of the four V.R. buttons chooses its view: view 1 from the front of the car
(none of it drawn), view 2 over the bonnet, view 3 the close chase view the
race starts in, view 4 the far chase view. A press of two frames is enough.
"Next view" presses them in turn (`romset::ViewCycle`) and follows the view
lamps ("Surround signals").

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround
layers"); the data is `crates/romset/src/games/signals/daytona.txt`.

- *Confirmed (by running it):* **the speed** is the 16-bit word at work RAM
  `0x505198`, the speedometer's km/h. It equalled the digits read off the
  rendered frames at six frames of the coin-start race with the accelerator
  held from frame 2100 (frame 2300 287, 2400 293, 2500 304, 2600 311, 2700 318,
  2800 270; the gauge's "%" is the km/h glyph). A fixed address in that run
  (Beginner, automatic); *unconfirmed* on the other courses, with a manual
  gearbox, or in a linked race. The surround's maximum is not a game
  limit: it is chosen from the top speed seen (next item).
- *Confirmed (by running it, 2026-12-22):* the speed word kept matching the
  speedometer to the top: it read 304 at frame 2500 and 320 (0x140) from about
  frame 2730 to 2760 of a coin-start run with the accelerator held, the digits
  the same. The surround's maximum is 360 (320 is 0.89 of it) because the
  frames' streaks bind maps 0.1 to 0.9 of the range: with a maximum of 320
  the streaks reached their top rate at 288 km/h and did not speed up above.
- *Confirmed (by running it, 2026-12-22):* **the place** is the 16-bit word at
  work RAM `0x5051EC`, the number of cars ahead (0 first, 39 last of 40; the
  POSITION digits show it plus one). It read 39 at frames 2285, 2700 and 2760
  (digits 40/40), 38 from 2770 to 2910 (39/40: a car passed on the grass) and
  39 again from 2920 (40/40), and 39 at five later frames of the same run. It
  is 0 in attract and before the race, switching to 39 together with the race
  clock (between frames 2050 and 2100), which the play gate covers. The table
  reads it as `field 40 from0` and gets `event.overtake` (the word falling) and
  `event.overtaken` (rising) from it; a unit test fires both on these words.
  *Unconfirmed:* the field of 40 on the other courses and modes, and places
  above 39th.
- *Confirmed (by running it):* **the race clock** is the 16-bit word at work
  RAM `0x5010D0`: the digits show floor(v / 64), it falls by 1 a frame, and
  it read 0xC80 (50 s) at the start of the race on the course run. It is 0 in
  attract, in the demo race (the speed word above reads 262 to 320 there), at
  the credit and selection screens, and 0xFFFF after time up. The table
  derives the play gate from it (1 to 0xFFFE): a gate the game does not keep
  as a flag. A 30,000-frame run from power-on with no input, read every 10 frames
  (3,000 samples), reads the clock 0 at every sample while the speed word reads 1 to 320
  at 2,981 of them (the demo races), so the gate stays shut through the whole attract
  loop; at thirteen frames of a coin-start run it reads 0 at the credit and selection
  screens and above 0 to the end of its race; *unconfirmed* on the other courses. Another course may start the clock higher than 3200
  (`game.time_left` then reads 1 until it falls below that).
- *Confirmed (OUTPUT TEST, LAMP, by running it):* **the lamps** are output
  register 15 (`0x1C0001E`), one bit each: bit 0 (a pulse of
  about 6 frames at each coin, not a lamp; that it is the coin counter is
  *unconfirmed*), START `0x04`, VR1 `0x08`, VR2
  `0x10`, VR3 `0x20`, VR4 `0x40`, LEADER `0x80`. The test menu reaches the
  page with OUTPUT TEST (five service presses from the top), the view 4 button
  once (cursor up from EXIT) and start; it steps the six lamps every 21
  frames in the order the screen lists them, and the register read
  `0x04`, `0x08`, ... `0x80` as the highlighted name moved.
- *Confirmed (by running it):* in a race the view lamp of the chosen view
  blinks (8 frames on, 8 off): `0x20` from the rolling start before any
  press, then `0x08`, `0x10`, `0x20`, `0x40` after view buttons 1 to 4
  (checked at frames 2400, 2600, 2800 and 3000 of a tour pressing them in
  turn). The game also blinks `0x20` in the race the attract mode runs
  after a credit.
- *Unconfirmed:* when START lights. In attract with and without a credit,
  the circuit and mission selects and the race it stayed 0 in every run
  tried (to frame 8400), so the table leaves `lamp.start` out (a table line would make the signal always exist and always read 0, and the surround would never fall back to the Start button). LEADER `0x80`
  blinks (32 frames on, 32 off) in parts of attract with no credit and stops
  once a coin is in; its purpose there is not known.

## The ground

What the wheels are on, read for the controller's ground rumble
(`crates/romset/src/games/ground.rs`; docs/force-feedback.md, section 6). The car's
record is at `0x505180` (the pointer at `0x501220` read that in every run, all three
courses).

- *Confirmed (from the code, `0x11CD8` and `0x11C28`, and by running it):* a ground
  word a wheel, +0x1BE front left, +0x1C0 front right, +0x1C2 rear left, +0x1C4 rear
  right (16 bits): one bit, `1 << type`, the type being the low nibble of the byte of
  the course polygon under the wheel. The wheels' world positions are at +0xF8,
  +0x104, +0x110, +0x11C (x, y, z floats), which is how left and front were told.
- *Confirmed (by running it):* the types on the three courses, found by putting the car
  at a grid of places over each and reading the words, and by pictures at some:

| Bit | Ground | How sure |
|---|---|---|
| 0 | No polygon: beyond the walls | seen on the maps |
| 1 | The road, the pit lane among it | pictures |
| 2 | Grass (infield and verges); the only rough ground | pictures on Beginner |
| 5 | The band under a wall or barrier: the game's collision takes it | maps and the code (`0x16574`) |
| 8 | The kerb: a thin raised strip between road and grass | picture on Beginner; the other courses have it in the same place on the maps |
| 10 | Pale paved run-off at junctions and crossings (Advanced, Expert); the game gives it the road's grip (`0xF908`) | pictures |

  Bit 3, which the code treats as bit 2, is on no course.
- *Confirmed (by running it):* in the attract demo the words stay 0.
- What else a driver might feel: the car's roll (+0x2C) and pitch (+0x28) follow
  banking and slopes, smoothly; the road has one type, so no seams or bumps are in the
  ground data. *Unconfirmed:* whether the game has a jump (none seen); a word that says
  the tyres are sliding (none found: +0x26A, a timer set in hard road cornering by the
  code at `0x10CB0`, stayed 0 in scripted hard cornering); +0xD2 (the drive board gets
  SPRING while it is set, taken to be damage) read 0 in every run.

## Cheats

Pokes in `crates/romset/src/games/pokes/daytona.txt` (`make ram-pokes
GAME=daytona`); a tour holds one with `poke=NAME@from-to`.

- **`hold-clock`** (*confirmed by running it*): the race clock is the word
  at `0x5010d0`, a countdown that falls by 1 a frame and shows as value/64
  seconds (0x0f00 = 60). Found with `make ram-search GAME=daytona
  TOUR=coin-start RAM_ARGS="--at 3100,3300,3600,3900 --rule dec,dec,dec
  --width w"`: the clock read 42, 39, 35 on screen at 3100, 3300, 3600 and
  this word read 0xaba, 0x9f2, 0x8c6 (2746, 2546, 2246; /64 = 42.9, 39.8,
  35.1). Held at 0x0f00 from power-on (tour `clock-held`) the game still
  reaches mission select and a race; at frame 6600 the race is on with 59 on
  the clock and the lap time counting, while the unpoked `coin-start` has run
  the clock out (the word reads 0xffff from about frame 5850) and is back in
  attract by then. Only meaningful in a race. Unconfirmed: what the word
  does at an extended-time checkpoint (the held value overwrites any added
  time, which does no harm), and that the held clock leaves a finished
  8-lap race's result unchanged (no race was steered to the flag).
- **The Turbo and Saturn Ads variants** (`daytonat`, `daytonata`, `daytonas`, `daytonase`; the
  Turbo and Saturn Ads sets) take the same poke at the same address
  (*confirmed by running each*). The `coin-start` input reaches a race in
  all four with the parent's timing, and the same `ram-search` (frames 3100,
  3300, 3600, 3900, `dec` rules, scoped to `0x501000-0x5011ff`) finds
  `0x5010d0` falling a frame at a time: 0xaba, 0x9f2, 0x8c6, 0x79a on the
  Turbo sets (the parent's values) and 0xab8, 0x9f0, 0x8c4, 0x798 on the Saturn
  Ads ones (two frames' difference in when the race starts). Held at 0x0f00 from
  power-on (a `run` with `--input coin-start,poke=0x5010d0:0x0f00:w@0-8999`,
  snapshot at frame 7000) each is still in its race, 59 on the clock, lap 1/8
  with the lap time at 0'34", and the word reads 0xeff at frames 4500, 6000 and
  6600; unheld, the word is the same at frames 4500-6600 in the sense of the
  search finding no change between them (it sits at its 0xffff end, as the
  parent's; I did not print the value). Variants have no tours of their own
  (tours are frame counts); the ones above were run from a scratch tours file
  with the parent's `coin-start` and `clock-held` lines.
- **`dayton93`** ('93 Edition: its own program, data, polygon and texture
  chips) takes the same poke at the same address (*confirmed by running
  it*). `coin-start` reaches a race with the parent's timing; the same
  search finds `0x5010d0` falling at 0xabb, 0x9f3, 0x8c7, 0x79b (frames
  3100 to 3900, one count above the parent's). Held at 0x0f00 from power-on
  (`clock-held`, and a `run` snapshot at frame 7000) the word reads 0xeff at
  4500, 6000 and 6600 and the race is still on at frame 7000, 59 on the
  clock, lap 1/8, lap time 0'34". Same untested points as above.
- Not run: `daytonagtx`
  and `daytonam` (no ROMs here, and neither plays: docs/variants.md).
- Not found: a credit or continue cheat. Not looked for (the brief was the
  clock and anything cheap).

## Linked play (experimental)

Up to **eight** cabinets (`docs/hw/link-board.md` section 10; run them with
`make link-run GAME=daytona NODES=8`, headless, in one process). Settings
live on the I/O board's record: link ID at byte `0x0B` (0 SINGLE, 1
MASTER, 2 SLAVE), CAR NUMBER at `0x0C` (0-based), CRC-16 at `0x08` (CCITT,
start 0, not complemented, over `0x0A`-`0x7F`). The handshake is the
network check at `0x1B5F4`: board start, the master's `0x1A14002` write,
**bit 7 of `0x1A14002` flipping every frame**, a thirty-second of a frame after
the vblank, between the vblank handler's read and the main loop's poll (the game
waits 320 flips with a non-zero node count; with the flip at the frame boundary
the logic ran at half rate, `0x5010B0` 0.50 a frame, link-board.md 10.2), then the ready byte, the 1-based ID and the node
count. Each node sends a 448-byte block a frame at `0x1A12000` and reads
eight at `0x1A121C0 + 0x1C0 * k`, own block last (as `srallyc`); the header's
`+0x3C` checksum lets a node drop a torn block, and the master's block
carries the grid and the roster.

- *Confirmed (by running it):* two, four and eight machines reach the
  link attract (frame 528 on), Circuit Select, Mission Select, the "decided"
  line, the start movie (about 3000), the race with every node seeing the
  others (`POSITION x/8` and eight cars) and the results (by frame 13500),
  at delays of 1 to 16 frames, with the same combined hash on the
  interpreter and the JIT.
- *Confirmed:* the linked race draws its 3D scene in a straight run. It
  did not: the geometrizer hung for good on a list the game was half way
  through rewriting at a vblank (frames 525 and 3137), and a save state did
  not carry the hang (`docs/hw/link-board.md` section 10.5). The fixed-function
  geometrizer now ends the list at a word that is no command (*unconfirmed*
  as hardware behaviour).
- *Confirmed (by running it): FREE PLAY is the game's own COIN ASSIGNMENT
  setting #27.* In the test menu (`test@1300-1330`; the service button is
  cursor down, view 4 cursor up, view 2 and view 3 the value down and up,
  start selects) the COIN ASSIGNMENT page shows CREDIT TO START 1 and
  "COIN/CREDIT SETTING # 1" (both chutes 1 coin 1 credit) at the defaults;
  stepping the value down from #1 wraps to **#27, whose chutes read FREE PLAY**
  (#2 to #26 are the other ladders). Leaving the page and the menu and diffing
  the I/O record dumped by `link-run` (`--nodes 1 --link-types 0`, which has the
  game run as a single cabinet and keep the store) against a run that did the
  same without changing it: byte `0x10` 0x00 -> 0x1A (the setting number,
  0-based), byte `0x14` 0x00 -> 0x01 and byte `0x7C` 0x00 -> 0x01 (derived from it, not
  told apart further), then the CRC at `0x08` (the same CCITT as above, recomputed
  by the game). With that record loaded, attract shows "FREEPLAY" at the bottom
  and one start press with no coin goes to Circuit Select. This is
  `romset::LinkPlay::free_play`, applied with the linked play settings:
  `remodel link-run --free-play` and the player's `--free-play`
  (`make link-free-play-test`; `docs/play.md`, "Free play").
- *Confirmed (by running it, 2026-12-17):* **COUNTRY is byte `0x1B` of the I/O record: 1 JPN
  (the default), 2 EXPORT.** In the test menu's GAME SYSTEM page (rows LINK ID, CAR NUMBER, CABINET,
  COUNTRY, DIFFICULTY, ADVERTISE SOUND, GAME MODE, RIVAL ARROW, EXIT; the cursor starts on EXIT, so
  `view4` five times reaches COUNTRY, `view3` steps the value up) a `link-run --nodes 1 --link-types 0`
  run that changed COUNTRY JPN to EXPORT and left the page changed byte `0x1B` 1 to 2, the CRC at 8 and
  the save counter `0x7C` 0 to 1, nothing else. `link-net --write-settings F --base-byte 0x1b:2` makes the
  same record; as the host's `--eeprom F` (or a record saved from the test menu in single play), the
  joiner's boot settings screen reads LINK ID SLAVE, CAR NUMBER 2, COUNTRY EXPORT (JPN without the file),
  and its state hash equals `link-run --eeprom F`'s (issue #45). Value 0 was not tried.
- *Unconfirmed:* what the real board's `0x1A14002` bit 7 is, what CAR
  NUMBER does beyond display, a late-starting node, a lost link.

## Next

1. A steering script for a whole Beginner race (a tracking script; the
   car's position, `0x170`/`0x174` of the object at `0x511400` by the
   above, is not read from the game yet).
2. A Manual-4 race, to try the gears in play.
3. The sound board by ear against a recording of the cabinet: tempo (the
   FM chip's clock), envelopes, the level of attract against the race.
4. `vcop` and `desert` on the same board model (`vcop`'s chips have
   daytona's layout, sound board included).
5. The drive board (register 17's queue; its commands are worked out in
   docs/force-feedback.md, section 7.2); then a player view of linked
   cabinets.

## Clones that are variants

`dayton93` ('93 Edition), `daytonas` (Saturn Ads) and `daytonase` (Special Edition) are
supported variants (docs/variants.md); the Turbo hacks `daytonat`/`daytonata` were already.

- *Confirmed (by running it):* `daytonas` and `daytonase` reject the manifest's preset
  record (the parent's version and CRC) and, with a MASTER link ID, stop on "NETWORK BOARD
  NOT PRESENT". Each program's own defaults were read from the record the game left in the
  I/O board's store (`remodel run` writes it as `iostore.bin`): the header's version byte is
  4 (Saturn Ads) and 3 (Special Edition) where the parent's is 2, the record has an extra
  item (a PROMOTE SATURN page) and its byte 0x7C is 1 by default (the parent's 0), and the
  CRC-16 is the parent's rule. Their `backup_ram` is that record with the link ID (0x0B)
  set to SINGLE and the CRC recomputed.
- *Confirmed (by running it):* **link play and free play of `daytonas` and `daytonase`.** Their
  GAME SYSTEM pages (test menu: `test@1300-1330`, then `view4` up to the page's first row,
  `view3`/`view2` value up/down) have LINK ID as the first row (SINGLE, MASTER, SLAVE) and CAR NUMBER
  as the second, and changing them changes the I/O record exactly as in the parent: byte 0x0B
  0 to 1 (MASTER; 2 for SLAVE), byte 0x0C 0 to 1 (CAR NUMBER 2), the CRC at 8 (the parent's rule).
  The Saturn Ads page has nine rows (a PROMOTE SATURN row), the Special Edition eight (and its
  COUNTRY and CABINET read JPN and SPECIAL). COIN ASSIGNMENT is the parent's page: stepping
  COIN/CREDIT SETTING down from #1 wraps to #27 FREE PLAY and the record gets 0x10 0 to 0x1A and
  0x14 0 to 1, as the parent's; **byte 0x7C is not a free-play byte**: it goes 1 to 2 with any
  saved change (the LINK ID change alone did it, and a run that changed nothing left it at 1), so it
  is the record's save counter (the parent's goes 0 to 1 for the same reason, which the parent's
  free-play table lists as a derived byte). Free play shows "FREEPLAY" in attract and a start press
  with no coin goes to Circuit Select. `romset::LinkPlay` entries `DAYTONAS` and `DAYTONASE`
  (`games/link_variants.rs`) carry the program's own default record (versions 4 and 3) and the
  free-play bytes with 0x7C counting 1 to 2, so the record equals what the game saves
  (`make link-record-test GAMES="daytonas daytonase"`: a role save and a free-play save from the
  game's menu against `link-run`'s images; the free-play one byte for byte). Two, and eight, machines
  reach a race with every node in it (POSITION 1/8 to 8/8), `make link-net-test` and
  `link-free-play-test` pass (split screen goes through the same `LinkPlay`: not run by hand).
- `dayton93` has ten chips of its own at other sizes and its own textures; of the parent's
  two idle loops only the first exists in its program (0x12B0); the second is a function
  this older program lacks (its instructions are not in the chips). With an empty store its
  program writes its own record (version 1, link ID already 0 SINGLE); with the parent's
  preset it rewrites it to version 1 keeping the parent's settings bytes (the manifest
  keeps the preset; whether it is accepted or only migrated was not separated).
- *Confirmed (by running it):* **`dayton93` has no link play.** Its GAME SYSTEM page has four rows
  (ADVERTISE SOUND, COUNTRY, CABINET, DIFFICULTY): no LINK ID, no CAR NUMBER. With the link board
  fitted and idle (`make link-trace LINK=idle`) a coin-start run makes no access at all to the
  board's range, and two `link-run` nodes with link IDs 1 and 2 in their records each ran a solo
  race (the hub never saw "starts the board"; both screens show POSITION 40/40). Its COIN
  ASSIGNMENT page has the parent's FREE PLAY at #27 (bytes 0x10, 0x14; 0x7C is the counter again),
  but free play is only built into link play, so there is none. The program was not read through
  for link code, only run.

## Wide views: the mini map

*Confirmed (by running it, `--aspect 16:9` and `21:9`, `--hud edges`, frame 3,000 of a
Beginner coin-start run, and frames 1,300 to 4,900 with the view buttons):* the course
map, with its car markers, is 3D: untextured polygons in window 0, the scene's own
window (the only 3D window of a race; no window of its own to name), drawn as the
frame's first three object blocks (the outline 24 polygons, the markers 6 and 13) at a sort
depth of 0 (under 0.0005; scene polygons sort from 0.04 up). Their 4:3 place is under the
CONDITION box, in the right third; with the HUD at the edges the tile HUD moved out and the
map stayed behind, between the radar box and the scene. It was the same window and blocks in the
four V.R. views (view 2 and view 4 pressed in the race) and on the Advanced course
(`wheel=0xA4`, a larger map). The manifest's `hud_element_windows` names
`HUD_SCREEN_POLYS`: untextured polygons with a depth under 0.001 (any window) move together
by the third of the screen their group's box is in, so the outline and the markers keep
their layout, with the CONDITION box. The radar's inner square (the dark dithered box above CONDITION: one polygon at depth 1.5, in
the frame's block 3, and its car marker, blocks 4 and 5) is drawn at 1.5, not 0. *Confirmed (by
running it, frame 3,000 of a Beginner coin-start run at 16:9 with the HUD at the edges):* the
box stayed in the middle while the CONDITION box and the map went to the edge, and the
radar's top corners (tiles) stayed with the POSITION box and the speed gauge above, which the
tile HUD's grouping joins across the one blank cell row between them, so the radar frame came
apart: the top corners and the box one `pad` from the left of where they started, the bottom
corners, CONDITION and the map two. (This was in every release since the map was moved with the
HUD, 0.18.1, commit cb1c7c7; before it the map stayed beside the box and away from CONDITION.) The manifest now
also names `HUD_FINE_ROWS` (cells join an element only one row apart, not two, for this game),
which makes the top corners an element of their own that goes out with CONDITION, and the
selection moves the untextured depth-1.5 polygons over the map's columns (the box and its
marker) with the map as part of its group. *Confirmed (by running it, same frame, the user's
look at the result):* that was not enough. POSITION (the label and 40/40) was still joined to
the speed gauge by the tile grouping (the gauge's `10` and the digits' first cell are one
blank cell apart in the row of the `km/h` text) and so sat only in the middle offset, one `pad`
in from where the radar and CONDITION column was, and the box and map were moved by `pad`
exactly while the tiles went by `round(2 * pad)` less the rounding that keeps the centred
layer on the base layer (`View::hud_x`), a pixel or so apart. Now the manifest also names
`hud_split(344, 96)`: the 2D HUD's elements never cross game pixel column 344 in the rows
above 96, so POSITION is an element of its own that goes to the right edge with the radar
and CONDITION, and the gauge stays centred (`99`, the arc and the km/h readout are one
element). The split holds only while that column of cells is clear in those rows, so text that
runs across it (the circuit and mission titles, `RESULTS`) is not cut. The map, square and
marker take their shift from the same function as the tiles (`third_offset`), so the square
sits inside the corner brackets exactly as in 4:3 at every size. The right-hand HUD keeps its
4:3 margin from the right edge (about 24 game pixels, as the left HUD keeps its 48).
*Confirmed (by running it, the `wall-throw` tour at 16:9 with the HUD at the edges, a frame every 10):* in
13 frames of 1000 (2790 to 5910, while the car scrapes and spins at the wall) POSITION went back to the
middle offset. The `km/h` readout's cells grow over column 344 (cells 43 and 44 in the readout's row, with
POSITION's digits from cell 46), so the split was switched off for the frame and the gauge's cell next to
the digits joined them. Now the split moves to the nearest clear column within three cells (here 45), and
text across the column that has no clear column beside it joins only its own rows; the 13 frames keep POSITION at the right edge.
*Unconfirmed:* a scene polygon nearer than 1.5 that lies over the box's new place (the ground
at the right of a low view, such as view 2) hides it as it would in 4:3.
*Unconfirmed:* Expert; the clones (`daytonas`, `daytonase`, ...) share the manifest but
were not rendered at a wide view; a depth under 0.001 could in principle meet a scene
polygon right at the camera, none was seen in the attract, menus, races or results tried.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* INSERT COIN(S) in attract is one line above the
SEGA logo and CREDIT and its 0/1, six blank cells apart, are one line; both stay whole
in the middle, CREDIT too, since the line is wider than a third (24 cells), so it is not
at the left edge as its first word was. The ranking's rank, name, time and its TA and R
marks are one table, in the middle. The circuit and mission selects are pages. The
result's total time and best lap stay together. The backdrop beside the selects is a
bright blue; their sides are black. (`--aspect 21:9 --hud edges`; `docs/play.md` has the
rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the result's two
times mirror each other about the middle of the screen, and stay under their labels for
it.

## Wide views: the sky seam

- *Generalised:* the method here (find the panorama in the map by comparing columns, take the shift most of the 4:3 view's columns agree on, read the sides from the ROM) is `model2::sky` for six more games in four layouts (`romset::SkyLayout`): `bel` and `desert` as this, `vf2` (and its versions), `fvipers` and `doa`/`doaa` in their own docs, "Wide views: the sky". Two additions apply here too: a view that fits several shifts takes one when they draw the same sides, or else the one nearest to where the last clear frame had the sky. `make sky-check` for every Daytona version is unchanged (the same panorama and column counts as below).

- *Confirmed (by running it, `--aspect fit`/32:9, frame 3600 of a race):* the cloud sky is **not**
  3D. No polygon covers the sky pixels (the polygon list has only horizon scenery there); it is
  plane B's scrolled tile map (map 2, hscroll 299, vscroll 23 at that frame), which `widen_base`
  already extends. The hard vertical seam sits at map column 26/27, 5 game pixels left of the
  4:3 frame's edge: the map's cloud art left of it is a different image from the one right of
  it. The map is 512 pixels wide and the game streams its sky into it only a few columns ahead
  of the scroll, so beyond the frame the columns hold stale art from the other end of the
  panorama, and the rest of a wide view repeats the map. *(Source confirmed below.)* Earlier unconfirmed: that the game's source
  panorama (in ROM) continues the sky there; the frame does not carry it. A render-only fix
  would need either the game's own streaming source or a per-run history of columns seen,
  neither done.
- *Confirmed (by running it, watching writes to plane B's map 2 over a Beginner race with
  steering, and reading the routine's own code):* **the source is a plain, uncompressed
  panorama in the main data ROM.** The i960 routine at `0x1DFD0` (its copy loops at
  `0x1E07C`-`0x1E250`) takes a start and end column in `g0`/`g1` (bits 8-12 the column in a
  sector, bits 13-15 the sector, 0-7) and copies 16-bit tile entries from the ROM into map 2
  (`0x1004000`, 64 x 64 entries of 2 bytes, row stride `0x80`), starting at map row 6. The
  panorama is 8 sectors of 32 columns: 256 columns of 8 pixels, **2048 pixels round**. Panorama
  column `P` goes to map column `P mod 64`, so the 64-column map is a window onto it. A sector
  is a header (word at +4: rows, +8: row stride in entries, 32) and from +12 its rows of
  entries (row-major); the sectors' pointers are the 8 words from +8 of the panorama
  structure; the structure is the word at slot `0x2600020 + 0x20 * k` in the data ROM (the RAM
  word at `0x5FE5E4` holds the slot address in use). Entries are the map's own entries (tile
  number, palette bits), copied unchanged. Rows differ by course: Beginner (slot 1, structure
  `0x2074240`) 49, Expert (slot 2, `0x2074268`) 54, Advanced (slot 3, `0x2081180`) 43; slot 4
  (`0x20811A8`) is another structure 0x28 further on, not seen in use. It writes one or two
  columns at a time as the scroll moves (98 writes in a frame for 2 columns of 49 rows), 62-63
  columns held ahead of and behind the scroll: the window is always the 64 columns round the
  view, the other 192 are only in the ROM.
- *Confirmed (by running it):* **predicting from the ROM matches what the game streams.**
  Beginner race, steering both ways (frames 2,500-4,100, a map dump every 5 frames): the
  alignment found from the map's columns at one frame (which panorama column is at screen x 0)
  and carried forward by the unwrapped hscroll changes predicts the view's 62 columns 400 frames
  later at 99.5% (99.7% over 5-100 frames; tile for tile, rows 6 on), through the panorama's
  wrap at 2,048 px. The misses are one frame in 290 (a boot or scene change). Frame-for-frame
  the map's columns equal the ROM's columns for all 64 columns on Beginner, Advanced and
  Expert. (The matching is the check that the game's stream is the ROM's; what it adds is that
  the position follows the scroll without a jump.)
- *Done:* wide views draw the sides of plane B's map 2 from this panorama where the map holds
  it (`model2::sky`, `Game::sky`, `View::with_sky`): the renderer compares the map's columns
  with each course's panorama, takes the shift most of the 4:3 view's columns agree on, and
  reads the side columns from the ROM; with no clear match (another scene in that map) the
  sides are as before. Checked at 16:9, 21:9 and 32:9 on all three courses and the attract
  races; 4:3 pictures and state hashes are identical. Games without a `sky` entry are
  unchanged.
- *Confirmed (by running it, `make sky-check`):* **every Daytona version has the same
  panoramas.** The structures sit at the same ROM addresses (`0x2074240`, `0x2074268`,
  `0x2081180`) in all six sets; only the table of pointers to them moves, to `0x2800020` in
  `dayton93` (its `.6/.7` main data chips are 1 MB, so the later data sits 1 MB further on;
  the manifest's `Variant::sky`). `daytonat`, `daytonata`, `daytonas` and `daytonase` use the
  parent's table. `remodel run --sky-log FROM` says per run how many panoramas loaded, in how
  many frames from FROM the map held one, and, carrying the first found position forward by the
  scroll's changes, how many of the view's columns equal the ROM's where that puts them. From
  frame 2,600 of a coin-start race (`gas`, `gear1`, a left wheel turn at 2,600-2,900): every
  version loads 3 panoramas, finds the course's one in 1,414-1,458 of 1,542 frames (the rest are
  after the race clock runs out) and all 87,544-90,272 carried view columns match, on Beginner,
  Advanced (the third panorama) and Expert (the second). One jump a run on some courses (the
  game moves the sky with no scroll, a camera cut at the start; re-anchored, not counted).

- *Confirmed (by running it, frame 3,000 of a coin-start race):* the rev counter's needle is one
  flat, untextured polygon at sort depth 0.3 in window 0, under the tile gauge. A photo without
  the HUD leaves it out with the map and the radar (`video::hud_model_parts`).

## Settings persistence

- *Confirmed (by running it, 2026-12-10):* **the settings are on the I/O board, and the game saves them there.** TEST MODE moves with the service switch (down) and START (selects, and changes a value; the on-screen help names the view buttons as green, red, yellow and blue); rows: BOOKKEEPING, GAME SYSTEM (2nd), COIN ASSIGNMENT (3rd), INPUT TEST, ..., EXIT. DIFFICULTY NORMAL to HARD, RIVAL ARROW ON to OFF, CREDIT TO START 1 to 2 and COIN/CREDIT SETTING #1 to #2 were changed. At boot the game issues the I/O board's load command (3) twice; leaving the GAME SYSTEM page and the COIN ASSIGNMENT page each issues the save command (2) and rewrites the 128-byte buffer at `0x1C00200` (5 and 6 bytes changed); in attract and play it issues command 1 every frame and nothing else. The EEPROM is never written. A second start with only the I/O record (what `io-settings.bin` holds) shows all four values on the boot settings screen, so the player's `io-settings.bin` keeps them, matching `Kept::of`.
- *Confirmed (by running it):* the game also copies the record into the SRAM at `0x1D00000` (a 512-byte block at boot, then about 1.9 KB at `0x200`-`0xC27`, the view tables); that is not the persistent copy, as the I/O record is reloaded at every boot. In attract a few bytes of block 1 (`0x104`-`0x189`) change every 16 frames (a running counter or clock, *unconfirmed*), and after a coin and start about 28 bytes of the same block change (bookkeeping, *unconfirmed*; a game over was not reached). None of it reaches the I/O buffer, and the player does not keep `sram.bin` for this game, so it starts empty on every launch.

- *Fixed (2026-12-14, colour audit, `docs/hw/model2.md` 6.2):* tile colours (the sky panorama, the HUD) were drawn from the palette's own 5-bit values and then lifted with the whole frame by the pedestal, which the game's own tile column (exactly the 3D tables' column 32) already carries: sky blues with a component under about 12 of 31 came out as 0 in that channel, the flat (0, 0, 255) sky. Tile colours now go through the column on this board, so the sky is a gradient. Also `daytona` variants, `dayton93`, `desert`, `vcop`, `vcop2`. *Unconfirmed:* that the real machine's sky looks so.
