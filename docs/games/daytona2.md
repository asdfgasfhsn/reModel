# `daytona2`

## What's known about `daytona2`

Daytona USA 2, on the later Model 3 board, as is `dayto2pe` (Power
Edition). It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here is from the game's code, its own
messages and runs on the model.

- *Confirmed (by running it):* its music comes from a board of its own,
  a DSB2 (as `topskatr`'s), and plays in `m3-play` beside the rest
  (`docs/hw/model3.md`, "The music board"). *Unconfirmed:* how loud, and
  nobody has listened to it yet.
- Its sound board has samples in sockets 22 to 25, in two banks that
  the latch's bit 4 chooses (`docs/hw/model3.md`, "The sound board").
  *Confirmed* from its program's addresses and the chips; *not yet seen
  run:* 12,000 frames (attract mode and two races) used only the first.
- *Confirmed (by running it):* its system program prints its checks as
  it makes them, which is how the model's faults were found one by
  one: `BACKUP RAM : UNREADABLE.. HALTED.` (the later board's backup
  memory did not read back), then `ERROR : (19) JUPITER ASIC HAS A
  DIFFERENT ID CODE` (the chips' versions), and with both right
  `COMMUNICATION BOARD : NO DEVICE.`, `BACKUP RAM : BROKEN DATA HAS
  DETECTED. CLEAR..`, `RTC : OK.`, `ASIC REVISION : 2.0, 00043434` and
  `VIDEO BOARD : ONE PROCESSOR.`
- *Confirmed (by running it):* it then asks for the clock to be set
  (`TIME ADJUST`): the service button moves along the fields, the test
  button changes one or goes on from `SET`.
- *Confirmed (by running it):* after that it loads its game from the
  data ROMs, and as its settings come from a blank EEPROM (`LINK ID
  MASTER`, `CAR NUMBER 1`, `CABINET TYPE TWIN`, `COUNTRY JAPAN`, ...)
  shows them with `CANCELLED / NETWORK BOARD NOT PRESENT` and starts
  again from its system program, over and over: a linked cabinet
  without its link board.
- *Confirmed (by running it, 2026-12-20):* with the network board modelled
  (`m3-boot --net-board`) and no other cabinet, it passes the check as
  MASTER from a blank EEPROM (after TIME ADJUST) and runs its attract; its
  first page says `COMMUNICATION BOARD : DOWNLOADED.` CAR NUMBER goes 1
  to 16 and wraps; CABINET TYPE is TWIN or DELUXE
  (`docs/model3-link.md`, section 5).
- *Confirmed (by running two machines, 2026-12-20):* MASTER car 1 and
  SLAVE car 2 joined by the link hub (`make m3-link-run`) pass the check
  and race each other; two cabinets with the same CAR NUMBER stop it with
  `ERROR: Multiple car_number (1)` (`docs/model3-link.md`, "Step 3:
  results").
- *Confirmed (by running it):* with `LINK ID SINGLE` it goes on: the
  warning, `SEGA PRESENTS`, its attract mode (the cars and courses,
  the title, `TIPS TO WIN`), and from a coin COURSE SELECT, CAR
  SELECT, AT/MT SELECT, `GENTLEMEN, START YOUR ENGINES` and the race
  with its clock running. 9,000 frames of attract and 6,000 with a
  race, nothing stopped. The setting is in the test menu (the test
  button once the clock is set): GAME ASSIGNMENTS, the service button
  to `LINK ID`, the test button three times (`MASTER`, `SLAVE`,
  `LIVE`, `SINGLE`), then `EXIT` twice. It is kept in the EEPROM, so
  it is set once with `--eeprom FILE`:

```
make m3-boot SET=daytona2 M3_STEPS=8400000000 M3_ARGS="--ppc-jit --eeprom out/scratch/daytona2.eeprom --keys 400:service*5,440:service*5,480:service*5,520:service*5,560:service*5,600:service*5,700:test*5,1400:test*5,1500:service*5,1530:service*5,1560:service*5,1590:service*5,1620:service*5,1650:service*5,1680:service*5,1710:service*5,1800:test*5,1900:service*5,1990:test*5,2080:test*5,2170:test*5,2260:service*5,2290:service*5,2320:service*5,2350:service*5,2380:service*5,2410:service*5,2440:service*5,2470:service*5,2530:test*5,2620:service*5,2650:service*5,2680:service*5,2710:service*5,2740:service*5,2800:test*5"
make m3-boot SET=daytona2 M3_STEPS=16670000000 M3_ARGS="--ppc-jit --eeprom out/scratch/daytona2.eeprom --keys 400:service*5,440:service*5,480:service*5,520:service*5,560:service*5,600:service*5,700:test*5,1500:coin1*4,1700:start1*4,1900:start1*4,2100:start1*4,2300:start1*4,2500:start1*4,2700:start1*4 --frames out/scratch/daytona2 --frames-from 1600 --frames-every 180"
```

  (The first sets it; the second sets the clock, which it asks for at
  every start, puts a coin in and presses start through the pages.)
- *Confirmed (from its code and by running it):* it runs a routine it
  does not hold. At `0x0063_D0C0` it gives the device at `0xFE18_0000`
  270 scrambled words and the number `0x6671`, reads 268 back to
  `0x0063_D800` and calls them once a frame as a routine
  (`docs/hw/model3.md`, "A device that turns one block of words into
  another"). The model has no such device and gives it a routine that
  only returns. With that it runs as above; with zeros there it fell
  back to its start.
- `dayto2pe` (Power Edition, its own set with 4 MB chips throughout,
  on the same board with its groups 32 MB apart) does all of the
  above the same way with a block of its own (its routine at
  `0x0055_D800`): the same restart as `MASTER`, and as `SINGLE` its
  attract mode (the pit crew, `THE HEAT IS`, the oval) and a race from
  a coin (a fourth course choice, `MIX`), 7,000 frames. Its test menu
  comes up by itself after the clock page and its settings page has
  more rows:

```
make m3-boot SET=dayto2pe M3_STEPS=9500000000 M3_ARGS="--ppc-jit --eeprom out/scratch/dayto2pe.eeprom --keys 400:service*5,440:service*5,480:service*5,520:service*5,560:service*5,600:service*5,700:test*5,1500:service*5,1530:service*5,1560:service*5,1590:service*5,1620:service*5,1650:service*5,1680:service*5,1710:service*5,1800:test*5,1900:service*5,1990:test*5,2080:test*5,2170:test*5,2260:service*5,2290:service*5,2320:service*5,2350:service*5,2380:service*5,2410:service*5,2440:service*5,2470:service*5,2500:service*5,2530:service*5,2560:service*5,2650:test*5,2750:service*5,2780:service*5,2810:service*5,2840:service*5,2870:service*5,2950:test*5"
```

  and from then `...,700:test*5,1500:test*5,3000:coin1*4,3200:start1*4`
  and start pressed on.

make m3-boot SET=daytona2 M3_STEPS=16670000000 M3_ARGS="--keys 400:service*5,440:service*5,480:service*5,520:service*5,560:service*5,600:service*5,700:test*5 --frames out/scratch/daytona2 --frames-from 300 --frames-every 240 --frames-most 24"
```

- Its data ROMs are the biggest seen: 8 MB chips in sockets 1 to 8,
  so two groups of 32 MB and two of 16 (`docs/hw/model3.md`, "What the
  later board's other games ask").

- **CAR SELECT's cars** (2026-12-15). *Confirmed (by the pictures):*
  the middle car wore patches of stripes, numbers and noise, the arrow
  of a road sign on its door, and the two beside it were dark and
  patchy (CAR SELECT and AT/MT SELECT; `dayto2pe`'s four the same),
  where the middle car is the race's car (red, `SCORPIO`, 41) and the
  others whole cars in their own colours. The cars are models the game
  writes (`0x0186F9`, `0x012A50`, `0x01C9FD`) whose textures are where
  the race's car has its colours, on the second sheet, under nodes
  (`0xF800`, `0xF808`, `0xF810`) whose bit 14 takes them to the first
  sheet, where the cars' colours are; the model kept them on the
  second (`docs/hw/model3.md`, "A node's word 2 moves its textures").
  The race's car is not moved and was always right. Of 123 pictures of
  the play-through (`EVERY=120`, from the same kept file), the 7 of
  CAR SELECT and AT/MT SELECT changed and nothing else. Seen with `make
  m3-playthrough SET=daytona2` and, for one frame, `m3-boot` with the
  script's keys (`PRINT_KEYS=1 tools/m3-playthrough.sh daytona2 DIR`)
  to 2,474 frames with `--picture`, `--probe X,Y`, `--view N` and
  `--sheets`.

## Controls

From its INPUT TEST (in the test menu, below `BOUNDARY SCAN TEST`), each
switch held in turn:

| Control | What it is |
|---|---|
| `c0` to `c3` | View 1 to 4 |
| `c4` with `c6`, `c5` with `c6`, `c4`, `c5` | The gear lever in 1, 2, 3, 4, as `scud`'s; none of them, neutral |
| Dials 0, 1, 2 | `HANDLE`, `ACCEL`, `BRAKE` (`0x80` the wheel's middle) |

`c7` and `d0` to `d7` light nothing.

## Play-through

`make m3-playthrough SET=daytona2` (`tools/m3-playthrough.sh`),
2026-12-14: the cabinet first set to `SINGLE` by `kept::alone`'s
presses (3,000 frames, kept in a file), then from it a coin, start
pressed every 200 frames from 1,700 to 2,700 and the accelerator held
from 3,000, the wheel left alone; 14,000 frames with `--ppc-jit`, a
picture every 60 triggers. *Confirmed (by running it; every picture
looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,263 | Black, `SEGA PRESENTS`, the attract mode |
| 1,898-3,156 | COURSE SELECT (the beginner's), CAR SELECT, AT/MT SELECT |
| 3,776 | The rolling start under `AUTO DRIVE` |
| 3,800-9,014 | The race on the beginner's course: along the wall, the clock running down |
| 9,074-9,183 | `RESULTS`, `40th`, the total time and the best lap |
| 9,239-9,407 | `GAME OVER` |
| 9,409-9,414 | One frame all blue, then five a dark grey (below) |
| 9,415-9,440 | The `SEGA` logo fading in on white |
| 9,478-10,091 | `NAME ENTRY` on the trophy's turntable, its clock running down from 28 |
| 10,643 | `CONGRATULATIONS!!`, 1st (the best lap's table, empty in a new cabinet) |
| 11,281-13,777 | Black, then the attract mode |

So a race runs from a coin to its time up, the results, the name entry
and back to the attract mode.

- Pictures: nothing wrong seen in the 234 pictures beyond what is
  above (the black map and dotted panels, as the game draws them).
  Frames 9,405 to 9,440 one by one: between `GAME OVER` and the logo
  the screen is one frame wholly blue (9,409) and five a flat dark grey
  (9,410 to 9,414, no trigger in 9,411). *Unconfirmed:* what a board
  shows there; it looks like the game clearing the screen while it
  loads, and it is no flicker in play. 40 frames in a row in a race
  have no frame that differs from both its neighbours.
- Sound: the run's 17,610 bytes of commands through `m3-sound`, with
  the DSB2's music: 233 s, -22 to -28 dBFS every 15 s stretch, the
  loudest point 19,994, nothing clipped, no jumps. *Not listened to.*
- Speed, and the stutter reported: `tools/hidden-play 235 daytona2
  --kept FILE --stats` with the script's keys, the whole of the above.
  On a quiet machine (the build lock held for it): 1.00 of the board's
  speed, 3.7 ms of the board model a frame, 3 frames of 14,100 over a
  frame's time (the longest 20 ms, near frame 1,080 in the attract
  mode), the sound never dry; the lister's longest list 256 ms, at
  frames 240 to 300 (the start-up's leftovers, as `vf3a`'s:
  `docs/hw/model3.md`, "A window to play in"). With other
  builds on the machine (load 8 to 19) the same run made 0.87 and 0.99
  of the board's speed, with 331 to 2,819 frames over and the longest
  88 to 127 ms, the sound dry 26 to 286 times. Its heavy stretches were
  near the same frames in both runs (about 1,080, 3,400 to 4,200, 5,000
  to 5,500) and in a third, `--fast`, but `m3-boot` runs 300 frames
  from a save state at 4,400 and at 5,040 (the board model alone, the
  scene latched or not) in the same time (2.8 s and 2.9 s; 3.6 s and
  3.5 s), so what is heavier there is not the board model's own work.
  The translated code after the whole run is 19,630 blocks (75 MB),
  none dropped or made again, each made as its code first runs (11.4 s
  of the run's 164, in a run that shared the machine); 300 frames of
  the race from a save state make 4,257 of them again. *Unconfirmed:* whether a
  slower machine stutters where a new stretch of code is translated
  (a new page of the game); the stutter was not seen here.
- The stutter again, 2026-12-14, on a quiet machine: the same keys to
  frame 10,000 with the player held to two cores (`taskset -c 2,3
  tools/hidden-play 170 daytona2 --kept FILE --stats`), as a slower
  machine with its translation workers competing with the board model:
  1.00 of the board's speed, 3.9 ms of the board model a frame, 1 frame
  of 10,000 over a frame's time (22 ms, at 1,080 in the attract mode
  again), every scene listed (3.0 ms each), the sound never dry. The
  game asks for 60 pictures a second all through the race (57 to 59 in
  a few seconds of the menus and the rolling start). The player's
  memory stays at about 1.0 GB from 15 s to the end (sampled every
  10 s): nothing grows. So neither the board model, the translation
  nor the lister drops a frame of the race on this machine.
  *Unconfirmed, a lead for `crates/play`:* the board model's thread is
  paced by its own clock, a frame every sixtieth of a second, while the
  window presents with the display's (`PresentMode::AutoVsync`); this
  machine's display runs at 59.95 Hz, so one picture in 1,200 (one
  every 20 s) has to be dropped, and while the two clocks are near in
  phase, the board model's frame-to-frame jitter (Daytona 2's 2 to
  5 ms a frame is the most of the six) shows some pictures twice and
  drops others for some seconds. That would be seen most in a fast
  racer, and was not looked at in a visible window (the runs were
  unseen); pacing the board model by the display, or the sound device's
  clock, would remove it.
- The pacing changed, 2026-12-14 (`docs/hw/model3.md`, "A window to play
  in", "Pacing"). The board model now runs a frame for each display
  refresh, at 59.95 a second on this display, with the sound following
  it. A simulation of the old pacing with Daytona 2's jitter gives 704
  pictures shown twice and 733 dropped in 10 minutes, and following the
  display gives none. `tools/hidden-play 600` runs before and after
  measure nothing of it: Hyprland drew the hidden window twice in each.
  After the change the board model went by its clock there, as it does
  when the window draws nothing, at 1.00 of its speed, with the sound
  dry 4 times. *Unconfirmed until played by hand:* that the stutter is
  gone. `--stats` in a visible window should show `repeated 0, dropped
  0` and `paced by the display` 59 or 60 a second through a race.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/daytona2.txt`
(`make m3-ram-pokes SET=daytona2`), for `daytona2` and `dayto2pe` (Power
Edition, its own program, searched and confirmed by its own runs); its
labelled lines are the player's Cheats page's (docs/play.md, "Cheats").
How they are found: docs/cheats-model3.md. The runs (2026-12-18) are
the play-through script's keys from a kept file set to stand alone
(`KEPT=`, made by `make m3-playthrough` or `model3::kept::alone`'s
presses).

- **Time never runs out** (`hold-clock`): RAM `0x105010`, a 32-bit
  big-endian count of frames, held at `0x0d6c` (60 on the HUD).
  *Confirmed (by running it).* It is `0x0d5c` when the race starts (60
  on the HUD), 0 outside a race and `0xffffffff` once the time is up.
  Found with `make m3-ram-search SET=daytona2 KEPT=... RAM_ARGS="--at
  5000,5060,5120,5600 --rule dec=60,dec=60,dec=480 --width l"`: the only
  long (`0x98c`, `0x950`, `0x914`, `0x734`); `dayto2pe`'s is at the same
  address (`0x97d` to `0x725`).
  - Held from power-on: the attract mode with no keys is the same picture
    for picture as a plain run's (every 600th frame to 12,000), the
    COURSE SELECT, CAR SELECT and AT/MT SELECT pictures are the same, the
    HUD shows 60 through the race, and the race goes on where the plain
    run shows RESULTS 40th: in `daytona2` lap 2 of 8 by frame 9,300, the
    car into the pits for PIT WORK at 9,400 to 9,700 and out under AUTO
    DRIVE, still racing at 12,000; in `dayto2pe` still racing at 11,000.
  - Run-ahead with it on (`make m3-run-ahead SET=daytona2
    CHEATS=hold-clock KEPT=...`): 1,500 frames compared with a plain
    run, 0 differ; `dayto2pe` the same.
  - Not tried: the other courses, a race driven to its end.
- Tried and left out: the car's damage, which a pit stop repairs. What
  is cleared by the pit stop is a table of a few dozen bytes from
  `0x198004` counting up to 100 (`0x64`) as the body is dented, and
  floats near `0x5171a0`: no single value, so not one poke. The
  position: the HUD showed 10 for a frame at 9,100 (crossing the line)
  and 40 either side, and no byte, word or long searched reads 10 (or 9)
  there and 40 (or 39) either side, so it was not found.

## Drive board

How the game talks to the wheel's drive board, and what a pad's rumble
could make of it: `docs/force-feedback.md`, section 11 (2026-12-19).

- *Confirmed (by running it):* the commands go to `0xFE04_0010` (the
  later board's I/O, the first board's `0xF004_0010`), one byte a frame at
  most and only when they change: 642 bytes in the 14,000 frames of the
  play-through. The answer is read at `0xFE04_000C`; the game does not wait
  for the board. Its states are `scud`'s (`0xCB`, `0xC1`, `0xC2`, `0xC4`,
  `0xC6`, `0xC7`, `0xC9`, `0xC8`; `0xCA` the test menu), and its driver is
  `scud`'s rebuilt (*from the code*: the same queue that drops a repeat,
  the same test of the answer for `0xE1` to `0xE3`, whose branch here does
  nothing).
- *Confirmed (by running it):* the test menu's DRIVE BOARD TEST (the test
  button once the clock is kept, seven services from EXIT, test) has four
  rows: STOP MOTOR `0x80`, ROLL RIGHT `0x81`, ROLL LEFT `0x82`, and SET
  CENTER OF STEER, which shows the answer (`FFH (80H)`) and sends nothing
  with it; the page asks `0xD5` every frame.
- *Confirmed (by running it):* while the car scrapes a wall the game
  sends `0x3B` to `0x3F`, `0x5A` (or `0x6A`), then `0x50` and `0x54` (or
  `0x60` and `0x64`) in turn every 8 frames for as long as it scrapes; a
  hit is `0x4F` (or `0x47`), `0x5E` and `0x52` (or `0x6E`, `0x62`). With the
  wheel held hard left 53 of 62 such bytes were 5s; hard right, 15 of 22
  were 6s; a little left, 17 of 21 were 6s: the side comes from the car,
  not the wheel. `0x08` to `0x0F` climb and fall in steps (a level of the
  car's, 0 to 7, plus 8; *from the code*).
- *From the code:* a setting at `0x0010_6204` swaps 5 and 6 in every kick
  it sends (0 in these runs; what sets it is not known: a mirrored course
  would be a reason).
- *From the drive board's program (2026-12-19; `epr-20985.bin`, a Z80
  program in the set that the model does not run):* `scud`'s board's
  program rebuilt: ROLL RIGHT `0x81` drives the motor below its middle,
  ROLL LEFT `0x82` above, `0x5N` below and `0x6N` above (N 8-15 much
  harder than 0-7), so **`0x5N` pushes the wheel right and `0x6N`
  left**; `0x47`/`0x4F` swing it both ways (docs/force-feedback.md,
  "Which side 5 and 6 push").
- *Unconfirmed:* what any byte does to a real wheel (nothing measured);
  the meaning of `0x0N`, `0x1N`, `0x2N`, `0x9F`, `0xAF`.
- *Confirmed (by running it, 2026-12-19):* `dayto2pe` sends the same
  (628 bytes in 14,000 frames: the same states, `0x3B` at a wall, the
  even kick levels `0x50`-`0x5E`/`0x60`-`0x6E`), so both sets get the same
  rumble.
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): as `scud`'s, its pushes of 14 levels, while the
  race clock `0x105010` runs (`dayto2pe` too: run). No real wheel has played it.
- Pad rumble (`FfProtocol::Nibble` with kicks out of 14, built
  2026-12-19; docs/play.md "Rumble", docs/force-feedback.md "Stage 2 on
  Model 3"): a wall scrape's `0x3N` is a held vibration until `0x30`, the
  kicks pulses of 100 ms, `0x5N` on the right and `0x6N` on the left
  (since 2026-12-19, from the board's program). The
  blind car scrapes the wall for most of its race, so 62% of the
  play-through's race frames rumble (mostly the scrape's level), 42% of
  a race with the wheel held left then right; after the race 6 frames
  (one kick before the result), the menus and the attract mode none.

## Link play

Two machines race over the modelled network board (`make m3-link-run`,
`docs/model3-link.md`, steps 3 to 5). *Confirmed by running it
(2026-12-21)*:

- The node's block is `0x350` bytes: a record `0x04`-`0x63` whose
  checksum at `0x3C` is the sum of its other words, the frame stamp at
  `0x38`; then the player's car from `0x64` (position two floats at `0x6C`,
  speed a float at `0x7C`, times 207 the HUD's km/h) to `0xD3`, and an
  entry of `0x18` bytes per computer car from `0xD4`.
- The slave leaving mid-race: the master races on to the time-up, the
  attract and a second race, the leaver's car parked. **The master
  leaving stops the slave's race**: its lap count stays and its clock runs
  on (as Model 2's `daytona`).
- At a link delay of 12 frames the race of two goes as at 1.
- *Confirmed (by running it and reading its code, 2026-12-29):* with a
  `dayto2pe` both stay on their network page for ever. Each node sends a
  word about itself at its block's `0x4C` (`0x9A9D4`): `daytona2`'s
  program version in its top 4 bits is 3, `dayto2pe`'s 4. The page
  (`0x99E54`) waits for every node's word, then stops for ever if a version
  or the country differs from the master's. In the pair the master never
  takes the slave's word (*unconfirmed* where it is refused); the blocks
  themselves cross whole and their checksums hold, so it is the two
  programs', not the link's (`docs/model3-link.md`, "The clones").

## Bezel signals

The table is `crates/romset/src/games/signals/model3/daytona2.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`).
**Wired** (2026-12-24): the player reads it through the Model 3 board's
signal port (`model3::signals`, `games::m3_signals_text`) for the frame's
lamps, streaks and gate. Its addresses are as the PowerPC sees them and its
words are **big-endian** (the port says so and the reader turns each
word, floats too); a lamp's `REG` is `0x14`, the offset of Model 3's one
lamps port (`0xF004_0014`, a byte) from the control latch, not a Model 2
output register (it fits the Model 2 limits). Found 2026-12-22 with
`make m3-ram-search`, `m3-ram-show` (whose `0xf0040014:b` reads the byte
last written to the lamps port) and pictures (`--shots`), frames counted
from power-on, the play-through keys from a kept file set to stand alone.

- *Confirmed (by running it):* the **gate** is the race clock
  `0x105010:l` between 1 and `0xFFFFFFFE`: 0 at all 200 samples of a
  20,000-frame run with no input, while the speed read up to 333 in the
  demo races.
- *Confirmed:* **speed** `0x50109a:w`, the HUD's km/h (296, 48, 94, 158, 0
  at frames 4000 to 6000); MAX 340 (319 seen racing, 333 in the demo).
- *Confirmed:* **time left**, the clock above (`0xD5C` at the start,
  shown as 60).
- *Confirmed (with the clock held):* **laps finished** `0x501118:w`, 0 on
  lap 1, 1 from frame 9,250 where the HUD goes to LAP 2/8; `event.lap`
  from it. The halfword after it is `0xFFFF` on the rolling start.
- *Confirmed (OUTPUT TEST, four services from EXIT, test; each line lit
  in turn):* START `0x04`, VIEW1 `0x08`, VIEW2 `0x10`, VIEW3 `0x20`,
  VIEW4 `0x40`, LEADER `0x80`, as `scud`'s. START was never seen lit
  outside the test and is left out.
- *Confirmed (2026-12-28, against the POSITION reels):* the **place**
  `0x501149:b` counts the cars ahead (0 first, 39 last of 40; `field 40
  from0`). The script's own run stays 40th, so the wheel was set to `0x78`
  from frame 3,300 instead: `0x25` from 4,150 with the reels at 38, `0x26`
  at 4,275, `0x27` from 4,325 with them at 40; `event.overtake` and
  `event.overtaken` from it.
- *Confirmed (2026-12-28, by running it):* **`dayto2pe`** shares the table.
  With its own stand-alone kept file (`model3::kept::alone`'s presses) and
  the same play keys, the clock, speed, laps and place hold the same things
  at the same moments (speed 147 km/h at 5,500 against the HUD, laps 0 to 1
  between 7,500 and 8,000 with the clock held and the HUD at LAP 2/8, the
  place `0x25` at 4,150 with the reels at 38), the gate reads 0 at all 200
  samples of a no-input run, and its OUTPUT TEST (its menu has TIME ADJUST
  as well) lights the same bits in the same order.
- *Confirmed (2026-12-29, against the needle):* the **revs** `0x5011e2:w`,
  the rev counter's revs a minute (`0x5011de` beside it is the engine's,
  a moment ahead; the float `0x5012c8` the same in radians a second). The
  dial's 6, 7 and 8 are thousands: 6,285, 6,851, 5,957 and 6,394 at 4,250,
  4,500, 4,550 and 4,900 of the manual run (below) with the needle at about
  6.6, 7.0, 6.2 and 6.8, 9,854 at 4,100 with it at the red end. In the
  automatic play-through it is the needle's angle byte (`0x1054d0`) times
  about 69 at every sample; that byte stops at 127, the dial's end, from
  about 8,800, so `game.rpm` is 0 to 9,000.
- *Confirmed (2026-12-29, against the HUD):* the **gear** `0x52f202:b`, with
  the manual gearbox. The manual run: the play-through's keys but the
  NORMAL car (the wheel at `0xC0` from 2,300 to 2,450) and MANUAL-4 at
  AT/MT SELECT (the wheel at `0xC0` from 2,950, the accelerator at 3,000 and
  3,100; the confirmation is the accelerator, not start), then the lever
  in first from 3,600, second 3,900, third 4,200, fourth 4,500 to 4,900.
  The HUD's (N), (1), (3), (4), (N) at 3,500, 3,700, 4,300, 4,700, 5,000
  read 0, 1, 3, 4, 0, and 2 at 4,000; the only such byte. With the
  automatic it reads 0 all through, so `game.gear` (`valid 1 4`) is absent
  then, and in neutral. `dayto2pe` read the same gear against its HUD at
  the same frames, and its revs alike (6,348 in fourth at 255 km/h); its
  needle byte is elsewhere.
- *Not found:* the automatic's gear (none on its HUD).

## Wide views: the HUD

With the HUD at the edges (docs/hw/model3.md, "Wider pictures"):
the race's HUD goes by `romset`'s `WIDE_HUDS` (3D HUD in views of layer
3; the race is a picture with models in layers 0 and 3).

How it was checked (2026-12-30, by running it): the game's scripted
play-through (`make m3-playthrough`, `tools/m3-playthrough.sh`) with
`m3-boot ... --frames-wide 83,186,413 --gpu-hud edges`, which draws each
picture also at 16:9, 21:9 and 32:9 with the HUD at the edges, every 30
triggers from boot to the attract mode after the game over, every
picture looked at; and runs of consecutive frames (`--frames-from F
--frames-most N`) at the race's start and end.

*Confirmed:*

- In the race (frames 3,403 to 9,002 of the play-through) `LAP` and the
  times go to the left edge, `POSITION` (its box, the 3D digits in their
  own view and `/40`) and `CONDITION`, the radar (a view of its own) and
  the course map (models in a view as wide as the screen) to the right
  edge; the tacho and speed stay in the middle. `MAX SPEED RECORD` /
  `CURRENT SPEED` (bottom left) go to the left edge. The same at all
  three widths, and the 3D digits, radar dot and map stay on their
  boxes in every frame of the runs looked at.
- `ROLLING START!!` slides across by line on layer 1, as the `POSITION`
  box's lines do not: it stays with the middle and fades out over the
  last 20 points inside the board's 4:3 edges (at 32:9 it leaves the
  picture a quarter in from each side), with no bar carried on beside
  it (frames 3,700 to 3,820, every 6, at 16:9, 21:9 and 32:9; the fade
  2026-12-31, decided before it was cut there).
- Not the race, as the board drew it (centred): the boot, `SEGA
  PRESENTS`, the attract mode, `COURSE SELECT`, `CAR SELECT`, `AT/MT
  SELECT`, `GENTLEMEN, START YOUR ENGINES`, `RESULTS`, `GAME OVER`, the
  name entry and the title.
- The attract mode's `TIPS TO WIN` demo is a race by its pictures: its
  heading goes left and its pedal gauges right, the same in each of 109
  frames from 13,700 (every 3).
- Consecutive frames (3,380 to 3,430; 8,980 to 9,030): nothing moves
  between thirds as the race starts and ends; the HUD's elements leave
  the screen where they stood.

Linked (2026-12-31, *run*): two `dayto2pe` cabinets racing each other
(the cabinets and keys of `make m3-link-net-test`, link delay 1), drawn
at 21:9 with the HUD at the edges by `m3-link-run --shots-wide 186
--gpu-hud edges`, every 30th frame from 2,400 to 9,600 and every frame
of 3,360 to 3,420 and 9,100 to 9,170: the HUD as above on both nodes
(`2`/`1` of `02`), from the first frame it shows (3,385) at the edges;
at the end (9,121) it leaves the screen from the edges, then `RESULTS`
with `2nd` and `1st`; the `2nd` sliding in (two of it, as at 4:3)
stays in the middle, cut at the board's 4:3 edges (*unconfirmed* that
it is a layer scrolled by line, as `ROLLING START!!` is). The parent's
linked race was not drawn so.

*Not checked:* the medium and expert courses, the time extension and
lap messages beyond the few in the play-through.

## Unconfirmed

- What the routine it gets from the device does is not known, so
  what is missing with one that only returns is not known either.
  Nothing was seen to be missing in the attract mode or a race's
  first half minute; a whole race, its end, the other courses and the
  ranking were not tried.
- The pictures were looked at as sheets and six frames at full size:
  the courses, cars, crowd, sky and the 2D pages look right. A
  crashed car's smoke was a pile of grey squares, and its fire a
  white square between two black ones, until the low bits of a
  polygon's word 6 were read (`docs/hw/model3.md`, "Bits 0 to 2 of
  word 6"): they are puffs of smoke and a ball of fire in a glow now.
  The two drums that show the car's place in the race were all blue
  until the view's haze was read with its depth (`docs/hw/model3.md`,
  "A view's haze"): they show the number now. The course's own haze
  (`0xDCFFFF`, 0.0005 a unit) is over the polygons the light does not
  count on too since 2026-12-13, the dome's glass and girders among
  them: its far side is a little paler (up to three in ten of a frame's points
  change, most by under 16 levels). *Unconfirmed (by the look only).*
- *Confirmed (from what it writes):* the `CONDITION` panel under the
  drums is a square of dots because the game draws it so. It is two
  things, one over the other. In front, on the 2D device's layer 0, are
  ten tiles by ten (the screen's 400 to 479 across, 120 to 199 down) of
  one tile, a chequer of single points, black and clear turn about
  (`docs/hw/model3.md`, "A mesh for see-through"), with the round marks
  at its corners, the ticks at its sides and the white disc with a red
  arrow at its middle as tiles of the same layer. Behind it is a view
  of the 3D scene of the panel's size (view 1 of 22 in a frame of the
  rolling start: 80 points by 80 with its corner at 398, 118, in layer
  3 as the map, the dial and the drums are), and in that frame the view
  holds one model (`0xBC4F09` in the model ROM) placed three times: one
  four-cornered polygon with no texture, the colour `0xFF00FF`, wholly
  solid and not lit (word 6 `0x0081_8000`), 39 away. They are three
  upright magenta oblongs ahead of the arrow, seen through the mesh.
  The same mesh is the blue box of `ROLLING START!!` and the inside of
  the letters of `GENTLEMEN, START YOUR ENGINES`. So nothing was
  changed in how it is drawn.
  *Unconfirmed:* that the oblongs are the cars near the player's (the
  arrow), as the frame suggests (three cars are just ahead on the
  road); that magenta is the colour they are meant to have; and that
  the 2D layer is in front of that view on the board, as the model has
  every layer "in front" over all the 3D picture.
- *Confirmed (from what it writes):* three more things in its race
  start are the game's own, and nothing was changed for them
  (`m3-boot --dump13` at frames 3,300, 3,524, 3,639 and 3,660, and the
  screen every 5 frames from 3,500 to 3,700).
  - **The chequer behind `GENTLEMEN, START YOUR ENGINES`** is part of
    that picture. The page is one layer of the 2D device (layer 2,
    8-bit points, `+0x20` is `0x3F00` and every line's word
    `0xFFFF_FFFF`; the other three layers are empty and the 3D scene has
    no polygon), and its tiles hold the flames, the letters and the
    chequer together: squares 24 points a side of colour `0x11`
    (`0x7FFF`, white) and colour `0x0F` (`0x6F7B`, a grey of 222 in
    255), neither with the see-through bit, with a line of a colour
    between (`0x10`, `0x77BD`) where two meet and paler squares in the
    top row. Its squares are not the tiles' (24 points, not 8 or 16) and
    its edges are smoothed, so it is drawn art: a chequered flag in
    white and pale grey. It comes up out of white with the rest of the
    page.
  - **The course map** is a view of the 3D scene with nothing behind
    it: view 0 of 22, the whole screen, in layer 3. It holds three
    models of the model ROM for the course (`0xBA0DC1`, `0xBA0EAF`,
    `0xBA10C0`: 14, 35 and 23 polygons under one node placed by matrix
    33), every polygon with no texture, the colour `0x000000`, wholly
    solid and not lit (word 6 `0x0081_8000`), and two more for the marks
    on it (`0xBC4A8B`, reds and a yellow; `0xBC4F20`, the white disc
    with the red arrow). A point of the line has that one polygon under
    it (`--probe 343,310 --view 0`: 4,133 away, puts `000000`). No 2D
    layer has a solid point in the map's area but the banner's own, and
    the nodes above the models have nothing the course's nodes do not.
    So the black line over the road is what the game sends.
  - **The `ROLLING START!!` banner** does not change: it crosses the
    screen from right to left, 5 points a frame, and comes in again
    from the right (its box's edge is at 332 across in frame 3,524 and
    going off to the left, back in at the right by 3,596, at 277 in
    3,638, 162 in 3,661 and all on by 3,689). Its box is a chequer of
    single points in every one of the 41 frames looked at, blue
    (`0x7C00`) and clear (`0x83C0`) turn about, as art in the banner's
    tiles; which of the two a point has turns about from frame to frame
    as the banner moves an odd number of points, and a picture made
    smaller shows that as a box now solid and now dotted. The banner is
    on layer 1 (8-bit points), lines 224 to 279, moved by the table of
    a scroll for each line and let in by the words that say which layer
    shows (`docs/hw/model3.md`, "The 2D device": the first run seen to
    use the table).
  *Unconfirmed:* that the board shows the chequers point for point, as
  above for the `CONDITION` panel.
- `dayto2pe` through a race (frames 3,000 to 8,650, one in a hundred
  as a sheet and twelve at full size): its pages, its blue-flamed
  `GENTLEMEN, START YOUR ENGINES` (the same chequer), the rolling
  start, the countdown, a lap and a half along the wall and a roll onto
  its roof look right, with the same black map and dotted panels as
  `daytona2`. The lettering on the wall (`SEGA INTERNATIONAL
  SPEEDWAY`) was coarse with the car against it (frame 6,641). Where
  the wall runs away from the car a smaller size of its picture was
  chosen by the further of the texture's two steps; the picture now
  goes by the short way (`docs/hw/model3.md`, "A texture seen on the
  slant"), and the far letters and the lane lines are sharper, and the
  crowd in the grandstand is specks where it was a brown blur (seen at
  frame 6,560 of another run; the model's own rule, unconfirmed). The
  letters next to the car are as they were: each point of the
  picture's full size is several points of the screen there.
  *Unconfirmed, seen and not looked into:* the wall beside the rolled car is a flat pale
  grey with no pattern (7,121); in the attract mode a flat green
  triangle and a plain yellow box with a figure in blue stand by the
  pit wall (3,000: a flag and a marshal's stand, at a guess); and the
  small black window at the bottom left of the choosing pages holds a
  small grey model (the pedals, at a guess) with nothing round it.
- Its steering and pedals: start alone was pressed, which chose the
  first course, car and gearbox and left the car to roll.
- The link board, and so `MASTER`, `SLAVE` and `LIVE`: nothing. From
  its code (2026-12-20): the board check is the `scud` library's
  (`0x5555_5555` at `0xC000_0000`, *run*), and its board program, a
  version of its own (`0x2440` bytes), is at `0xFFFF_8004` in its
  program ROM (docs/model3-link.md).
- It asks for the clock at every start (the model's clock always
  reads the first of January 1998): whether a clock that had been set
  would be asked about is not known.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"): ids `10 A2 43 01` (`daytona2`),
`10 A2 44 01` (`dayto2pe`); DIFFICULTY `0x20` (EASY 0 - HARDEST 3),
ADVERTISE SOUND `0x23`, VOCAL `0x26` (DENNIS 0, MITSUYOSHI 1), GAME MODE
`0x22` (NORMAL (SPRINT) 0, GRAND PRIX 1, 100-500 MILES 2-6; a change
starts the rankings again, the game does it itself at its next start),
MOTOR POWER `0x27` (50%-100% as 0-5), COIN/CREDIT SETTING `0x16` (#27
FREE PLAY `0x1B`; the whole list is the Coins row, 2026-12-29: (docs/games/scud.md, "The coin pages of the Model 3 tables")). `dayto2pe`, in a sprint, has BEGINNER 8-16 (`0x2A`),
ADVANCED 4-12 (`0x2D`) and EXPERT 2-8 (`0x2C`) laps. Patched records
boot with the values shown in GAME ASSIGNMENTS. Left out: LINK ID, CAR
NUMBER, CABINET TYPE, COUNTRY (shown, not chosen). The table is
`crates/romset/src/games/opsettings.rs`.

*Confirmed (by running them, 2026-12-29):* RANKING MODE is `0x29`
(NORMAL 0, CAMPAIGN 1), in the table. CAMPAIGN adds the lines LOCATION
NAME ENTRY, CAMPAIGN SCHEDULE and POINT CLEAR, which stay the test
menu's; a new campaign's schedule starts and ends on the day it is set
(START and END both today's date). Turning it on in the menu writes
`0x29` alone in `daytona2` (beside the first save's `0x0E`/`0x11`, which
any first save makes) and nothing in the backup memory. In `dayto2pe`
it also sets `0x11` to 1, which a visit of COIN ASSIGNMENTS sets too and
NORMAL leaves at 1 (so not the ranking's; its meaning is *unconfirmed*),
and fills a table in the backup memory from `0x4000`. A record patched
with `0x29` alone (sealed, `0x11` left at 0) boots with CAMPAIGN in the
menu, is kept as written, and `dayto2pe` fills the same `0x4000` table
itself at that start, byte for byte as the menu does. What CAMPAIGN
changes in play was not looked at (*unconfirmed*; the attract's first
3,700 frames are as under NORMAL).
