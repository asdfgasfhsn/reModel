# `scud`

## What's known about `scud`

Scud Race, on the first Model 3 board; `scuda` is the same game for
another region, `scudj` the Japanese set with its own program, and
`scudplus` and `scudplusa` the later version. They play in the Model 3 player (a ready title: `docs/status.md`);
`remodel m3-boot` runs them on the board model (`docs/hw/model3.md`)
from the command line. Everything here is
from the games' code and from runs on the model.

- *Confirmed (by running it):* its music comes from a board of its own,
  a DSB1 (as `stcc`'s), and plays in `m3-play` beside the rest
  (`docs/hw/model3.md`, "The music board"). *Unconfirmed:* how loud, and
  nobody has listened to it yet.
- *Confirmed (by running them):* `scudj` boots from a blank EEPROM into
  its attract mode. `scud`, `scuda` and the `scudplus` sets stop at a
  network check and start again, for ever: their default settings have
  LINK ID at MASTER and CABINET TYPE at TWIN, the check finds no network
  board, and a linked game whose check fails restarts (`scud`: the
  setting is the byte at `0x0010_011E`, read at `0x13B34`; the check is
  at `0x4C110`). `scudj` has no link setting in its menus (corrected
  2026-12-29: its GAME ASSIGNMENTS is COUNTRY, DIFFICULTY, ADVERTISE
  SOUND, GAME MODE and MOTOR POWER), so it does not link
  (`docs/model3-link.md`, "The clones").
- *Confirmed (by running it, 2026-12-20):* with the network board modelled
  (`m3-boot --net-board`), `scud`, `scuda` and the `scudplus` sets pass
  `NETWORK CHECKING` from a blank EEPROM (MASTER, TWIN) on their own and
  run their attract mode, which then says `Up to 1 Players may race at
  once.` CAR NUMBER is 1 to 8 (it wraps). It needs its own record back in
  its slot, or it waits at the check for ever (`docs/model3-link.md`,
  section 2.6).
- *Confirmed (by running two machines, 2026-12-20):* two `scud`s joined
  by the link hub (`make m3-link-run`), one MASTER car 1 and one SLAVE
  car 2, pass `NETWORK CHECKING` (2 nodes, numbers 1 and 2) and the
  settings sync, the slave taking the master's settings bytes; the
  attract says `Up to 2 Players may race at once.`, and a coin on each
  gives a race of two in which each sees the other's car. The slots are
  the library's own order: the node's own block last
  (`docs/model3-link.md`, "Step 3: results").
- *Confirmed (by running it):* with LINK ID set to SINGLE in the test
  menu's GAME ASSIGNMENTS, `scud` saves its settings and from then on
  runs its attract mode. The run below does it with the switches, and
  leaves the EEPROM in a file later runs start from:

```
K=300:test*4
K=$K,400:service,420:service,440:service,460:service,480:service,500:service,520:service,540:service,560:test
K=$K,620:service,640:test,660:test
K=$K,680:service,700:service,720:service,740:service,760:service,780:service,800:service,820:service,840:test
K=$K,900:service,920:service,940:service,960:service,990:test
make m3-boot SET=scud M3_STEPS=4500000000 M3_ARGS="--eeprom out/scud.eeprom --keys $K --screen out/scratch/scud.png"
```

  (Test during the check opens the menu; eight services reach GAME
  ASSIGNMENTS; one more is LINK ID, and two tests take it from MASTER
  through SLAVE to SINGLE; eight services and a test leave the page,
  four services and a test leave the menu.)
- *Confirmed (by running it):* `scudplus` does the same and then runs
  its attract mode, on a course laid out indoors. Its GAME ASSIGNMENTS
  page has one more line than `scud`'s (MULTI DISPLAY, before EXIT), so
  it takes nine services to leave it, not eight: the script above with
  one more `service` in its fourth line and the keys after it 20 frames
  later, `SET=scudplus PARENTS=scud`. (Eight land on MULTI DISPLAY and
  the test turns it ON; the views then ask for a picture 636 points
  wide, which the model's 2D device does not have: unconfirmed what
  that mode is.)
- *Confirmed (by running them):* set to SINGLE so, `scud`, `scuda`,
  `scudplus` and `scudplusa` each play a race from a coin with
  `scudj`'s keys below (and `--eeprom` on the file the setting was
  saved in): the course, the car and the gearbox chosen, the rolling
  start and `GO!`. `scuda`'s GAME ASSIGNMENTS page has a COUNTRY line
  (`JAPAN`) that `scud`'s has not, and `scudplusa`'s is as
  `scudplus`'s, so those three take the nine services. `scud`'s
  screens are in English, the other three's in Japanese; the
  `scudplus` sets offer five courses, the first a small oval.
- *Confirmed (by running it):* `scudj` plays from a coin. With one
  coin and the accelerator pressed now and then (below), the screens
  show SELECT A COURSE, SELECT A CAR, the choice of gearbox, the
  rolling start under AUTO DRIVE and then the race, the car running
  along the wall with nobody steering, for 2,000 frames, with its lap,
  time, speed, position and map panels over the picture. (Those panels
  were grey boxes until the model's accesses to the ROM and the 2D
  device took time: "The time an access takes" in `docs/hw/model3.md`.)
- *From the code and the data ROM (read from the code, checked
  by drawing the race's panels from it):* the game's 2D pictures are in
  its data ROM's bank 1, a table at `0xFF00_0010` of pairs of addresses
  (colours and patterns; map), counted at `0xFF00_0000`, read by the
  library's loader at `0x39FC`. A picture starts with its kind and a
  count of blocks. Kind `0x0010`: a block is 16 colours, a count of
  4-bit tiles, two unused bytes and the tiles' 32 bytes each; block k
  goes to tile X + 16k and its colours to colour (X + 16k) & `0x7FF0`.
  Kind `0x0100`: a count of colours, the colours (padded to an even
  count), a count of 8-bit tiles and their 64 bytes each; block k goes
  to tile X + 128k (X rounded up to 256). The map is a width, a height
  and the entries.

```
K=2450:coin1*4,2650:dial1=c0,2670:dial1=30,2850:dial1=c0,2870:dial1=30,3050:dial1=c0,3070:dial1=30,3250:dial1=c0,3270:dial1=30,3450:dial1=c0
make m3-boot SET=scudj PARENTS=scud M3_STEPS=9000000000 M3_ARGS="--dials 80,30,30 --keys $K --frames out/scratch/scudj --frames-from 2440 --frames-every 140 --frames-most 20"
```

- *Confirmed (by running it, `--trace c0000000-c003ffff`):* at start it
  writes `0` to `0xC001_0180` (the board's 68000 held in reset) and
  `0x5555_5555` to `0xC000_0000`, reads back `0`, and goes no further
  with the board.
- *From the code (2026-12-20, read with Ghidra), not run:* the network
  board has a 68000 whose program the game carries at the start of its
  own program ROM (`0xFFE0_0000`: a length, `0x22FC`, then the
  program) and uploads to `0xC002_0000` (`0xB1C8`); 64 KB of shared
  memory at `0xC000_0000`; commands at `0xC001_0110` and a status at
  `0xC001_0114`. Its network check is `0x4C110`; in a race each
  cabinet sends a 64-byte record a frame (`0x4AE28`) and reads up to
  eight (`0x4AF60`). LINK ID MASTER is role 0 and SLAVE role 1 for the
  board. Not modelled: docs/model3-link.md has the interface and the
  plan.

- *Confirmed (from the scene's data and the 2D device's):* the 3D
  picture and the 2D layers line up to the point. The view the
  CONDITION panel's markers are drawn in is the rectangle from (400,
  112), 80 by 80 (words 20 and 26), and the panel's mesh on layer 0
  is 80 by 80 from (400, 112) with the layer's scroll at nothing. In
  a race the game moves layers 0 and 1 a few points left and right
  (the scroll registers `+0x60` and `+0x64` are 0, 4, 8, `0x1FC` or
  `0x1FF` across from frame to frame while the car rubs the wall):
  the panels shake, the views do not.

## Controls

From the games' INPUT TEST (`scudj`: `0x4BF5C`) and the library's own
(`0xA670`). The switches read 0 while held.

| Port | Bit | What |
|---|---|---|
| `0xF004_0004`, the cabinet's set | 0-4 | Coin 1, coin 2, test, service, start |
| `0xF004_0008` | 0-3 | View 1 to 4 |
| | 4-6 | The gear lever: `0x20` first, `0x10` second, `0x60` third, `0x50` fourth, `0x70` or `0x30` neutral (as read, before the game inverts it) |
| `0xF004_000C` | all | Not switches: the drive board's answer to the bytes sent at `0xF004_0010`, read as it is. `0xFF` and `0x00` both read as no board |
| `0xF004_0018` | 7-0 | DIP switches 1 to 8 |
| Dial 0 | | Steering, `0x80` at the centre |
| Dials 1, 2 | | Accelerator and brake, more for further down; the game finds their range as it goes, from `0x48` to `0x70` |

`m3-boot` starts with the dials at 0, which is the wheel hard over:
`--dials 80` centres it.

*Confirmed (by running `scudj`'s race, each by the screen 80 frames
on):* with nobody steering the car runs along the right-hand wall at
138 km/h. Dial 0 at `0x40` takes it off the wall into the road, at
323 km/h and two places up; at `0xC0` it turns nose-on into the wall.
So below `0x80` is left. Dial 2 at `0xFF`, the accelerator still down,
slows it to 100 km/h. Add `,4320:dial0=40` (or `dial2=ff`) to the keys
above and look at frame 4,400. The sixteen switches of the ports at
`0xF004_0008` and `0xF004_000C` (`c0` to `d7` in a key script), each
pressed for ten frames at frame 4,300, change nothing
in that screen, the four view switches among them (the eye is beside
the car while it is on the wall). In later runs `c0` to `c3`, pressed
at frames 4,300 to 4,900, did change the view (above).

- *Confirmed (by running them):* the wheel's place chooses the course
  and the car, not turns of it. In `scudj`, held from the course
  screen, dial 0 at `20` to `80` is the beginner's course by day, `90`
  and `a0` by night, `a8` and `b0` the medium one and `b8` up the
  expert's; then `20` the 911, `a0` the F40, `c0` the Viper, `e0` the
  McLaren. All four courses run from their start to time up, the
  result and GAME OVER (along the wall: nothing steers). The view
  switches do work in a race: `c0` is the driver's seat and `c1` to
  `c3` views from further and further behind. `scudplus` races four of
  its five courses the same way (its screens some 60 frames later),
  among them the indoor oval with its panel of bowling pins, and
  `scudplusa` the expert's.

## Play-through

`make m3-playthrough SET=scud` (`tools/m3-playthrough.sh`: `scudj` on
`scud`'s chips, which stands alone from new), 2026-12-14: a coin, the
wheel at `0x40` for the beginner's course and the 911, the
accelerator pulsed through the menus and held from frame 3,600, the
wheel at `0x60` from 4,000; 9,000 frames with `--ppc-jit`, a picture
every 60 triggers. *Confirmed (by running it; every picture looked
at):*

| Frames | What is on the screen |
|---|---|
| 0-2,105 | Black, the warning, the attract mode (`INSERT COIN(S)`) |
| 2,525 | `SELECT A COURSE!!` |
| 2,920 | `SELECT A CAR!!` |
| 3,339 | `ROLLING START` |
| 3,400-7,360 | The race, lap 1 of 4, the time counting down from 60: with the wheel a little left the car runs along one wall and the other, sparks at each, never off the course |
| 7,419-7,599 | `RESULT 40th`, the total time and the best lap |
| 7,659-7,899 | `GAME OVER` |
| 7,959-8,799 | The title, the BPR page, the attract mode |

So a race runs from a coin to its time up and its end pages and back
to the attract mode.

- Pictures: nothing wrong seen in the 150 pictures; 40 frames in a row
  from 5,000 (in the race) have no frame that differs from both its
  neighbours.
- Sound: the run's 21,538 bytes of commands through `m3-sound`, the
  DSB1's music with them: 150 s, -22 to -40 dBFS a 15 s stretch, the
  loudest point 15,580, nothing clipped, no jumps. *Not listened to.*
- Speed (`tools/hidden-play 150 scudj scud --stats`, the script's
  keys): 1.00 of the board's speed through it all. On a quiet machine
  (the build lock held for it): 1.6 ms of the board model a frame, no
  frame over a frame's time (the longest 13 ms), the sound never dry.
  With other builds on the machine: 4.7 ms, 123 frames of 9,000
  over a frame's time, the longest 40 ms.
- `SELECT A CAR!!`'s turning car (2026-12-15): the 911 under the
  cards turned in white, blue and pink with `elf` and 22 on it; it is
  yellow and gold with a red stripe now, the race's 911 yellow and
  red. Its node's word 2 is `0xE800` (512 across, and bit 14), and bit
  14 is read as a move to the other sheet since `daytona2`'s cars to
  choose from showed it (`docs/hw/model3.md`, "A node's word 2 moves
  its textures"). Of the 76 pictures of the play-through (`EVERY=120`)
  the two of `SELECT A CAR!!` changed and nothing else. *Unconfirmed:*
  that gold is the colour it has on a board (the race's car is a
  plainer yellow, as its card is).
- Open: nothing found to fix. A script that steers round the course
  (to see a lap's end and the checkpoints) is still to be written: the
  wheel is held, not turned with the road.

## Cheats

The poke tables are `crates/romset/src/games/pokes/model3/scud.txt`
(`scud`, `scuda`), `scudj.txt` and `scudplus.txt` (`scudplus`,
`scudplusa`) (`make m3-ram-pokes SET=...`); their labelled lines are the
player's Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. Each of the five has its own program chips, so
each was searched and confirmed by its own runs (2026-12-18), with
`scud`'s play-through keys (`tools/m3-playthrough.sh scud`) and, for the
four that are linked from new, a kept file set to stand alone by
`model3::kept::alone`'s presses (`KEPT=`).

- **Time never runs out** (`hold-clock`): the race clock, a 32-bit
  big-endian count of frames. *Confirmed (by running it).*
  - `scud`, `scuda`: RAM `0x104010`, held at `0x0d6c`. It is `0x0d5c`
    (3,420) when the race starts and the HUD shows 60, so the HUD counts
    57 of it to a second; 0 outside a race, `0xffffffff` once the time is
    up. Found with `make m3-ram-search SET=scud KEPT=...
    RAM_ARGS="--at 5000,5060,5120,5600 --rule dec=60,dec=60,dec=480
    --width l"`: the only long (`0xac9`, `0xa8d`, `0xa51`, `0x871`).
    Held at `0x0d5c` the HUD shows 59 (the game takes one off in the
    frame); `0x0d6c` shows 60.
  - `scudj`: RAM `0x102010`, the same clock (`0x957` to `0x6ff` over
    the same frames, `0x0d5c` at the start), held at `0x0d6c`.
  - `scudplus`, `scudplusa`: RAM `0x104010`, as `scud`'s, but the first
    course starts at `0x11d0` (80 on the HUD) and a checkpoint adds time
    (`0x77a` to `0x98b` near frame 7,200, TIME EXTENSION); held at
    `0x11e0` (80).
  - Held from power-on, each: the attract mode with no keys is the same
    picture for picture as a plain run's (every 600th frame to 12,000),
    the pictures of the menus are the same (frame 3,000), the HUD shows
    60 (80) through the race, and the race goes on where the plain run's
    is over: `scud` at lap 2 of 4 by frame 11,000 where the plain run
    shows GAME OVER at 7,500 and the title at 8,000; `scudplus` still
    racing at 11,000 where the plain run's is GAME OVER at 10,000.
  - Run-ahead with it on (`make m3-run-ahead SET=scud CHEATS=hold-clock
    KEPT=...`, and `remodel m3-run-ahead` likewise for the others): 1,488
    frames compared with a plain run, 0 differ, on all five.
  - Not tried: the other courses' start times (a course that starts with
    more than 60 s starts with 60 held), a race driven to its end.
- Tried and left out: the position (40th in these runs). The words and
  longs that read 40 or 39 through the race, each held at 1 or 0, change
  nothing on the HUD, and the two beside the clock (`0x104018`,
  `0x10401c`: 40 and 39 in a race, 20 and 19 in the attract mode) are a
  count of cars, which held at 1 or 0 stops the game with a DATA ACCESS
  EXCEPTION. The place seems worked out again each frame, so a hold does
  not make it.

## Drive board

How the game talks to the wheel's drive board, and what a pad's rumble
could make of it: `docs/force-feedback.md`, section 11 (2026-12-19). In
short, from `scudj`'s runs and program:

- *Confirmed (by running it):* the commands go to `0xF004_0010`, one byte
  a frame at most and only when they change: 36 bytes in the 9,000 frames
  of the play-through. The game reads `0xF004_000C` three times a frame and
  does not wait for the board at start-up; the model's `0xFF` is taken as
  no error. Its states: `0xCB` at boot, `0xC1` attract, `0xC2` and `0xC4`
  from a coin, `0x73` at the choice of car, `0xC7` the rolling start,
  `0xC9` the result, `0xC8` game over, `0xCA` the test menu.
- *Confirmed (by running it):* the test menu's DRIVE BOARD TEST (seven
  services from EXIT, then test) sends `0x80` STOP MOTOR, `0x81` ROLL
  RIGHT, `0x82` ROLL LEFT, `0x83` CLUTCH ON, `0x84` CLUTCH OFF and `0x87`
  LAMP, and asks `0xD5` and `0xD6` in turn every frame while it is up: the
  `FFH` in its SET CENTER OF STEER and SET CENTER OF CABINET rows is the
  answer as read (`FAH` with two of the second byte's switches held). Those
  two rows send nothing with that answer.
- *From the code:* a queued byte is dropped when it equals the last one
  queued; the board's answers `0xE1` to `0xE3` call an error routine. In a
  race the bytes are a class in the high nibble and a level in the low:
  `0x1N` the resting state, `0x3N` a vibration while a wheel is on the
  grass (`0x31` to `0x39` seen there, `0x30` off), `0x5N`/`0x6N` a kick to
  one side for a hit (level 0, 3 or 7), `0x47`/`0x4F` a big slide, `0x2N`
  a level for a slide or crash with `0x2F` normal, `0x0N` the surface.
- *Confirmed (by running it):* with the wheel held left into the left-hand
  barrier and onto the sand, `0x67` every 60 frames or so; held right along
  the tunnel's wall, no byte at all for 600 frames (the same command,
  held); on the grass at the end, `0x31` and `0x67` in turn.
- *From the drive board's program (2026-12-19; `epr-19338a.bin`, and
  `scudplus`'s `epr-19338.bin` alike, a Z80 program in the set that the
  model does not run):* `0x81` ROLL RIGHT drives the motor below its
  `0x80` middle, `0x82` ROLL LEFT above it, `0x5N` below (more with N)
  and `0x6N` above: so **`0x5N` pushes the wheel right and `0x6N`
  left**, as the labelled rows do. `0x47`/`0x4F` swing it one way and
  back the other (bit 3 which way first). The test rows' labels were
  read on the rendered DRIVE BOARD TEST (docs/force-feedback.md, "Which
  side 5 and 6 push").
- *Unconfirmed:* what any byte does to a real wheel (nothing measured);
  `0x7N`, `0x9C`, `0x90`; whether `0xD5` and `0xD6` are the wheel's and
  the cabinet's positions.
- *Confirmed (by running them, 2026-12-19):* `scud`, `scuda`, `scudplus`
  and `scudplusa`, set to stand alone and raced with `scudj`'s keys, send
  the same states and classes (`0xCB`, `0xC1`, `0xC2`/`0xC4`, `0x73`,
  `0xC7`, `0x90`, `0x15`-`0x17`, `0x50`/`0x53`, `0xC9`, `0xC8`), so all
  five sets get the same rumble.
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): `0x1N` the pull to the middle, `0x5N` and
  `0x6N` pushes, `0x3N` a shake, by the board's program above, while the race clock `0x104010` runs (`scudj`
  `0x102010`). Which way and what rises with the level are from the program; the strengths are ours. No real wheel has
  played it.
- Pad rumble (`FfProtocol::Nibble`, built 2026-12-19; docs/play.md
  "Rumble", docs/force-feedback.md "Stage 2 on Model 3"): `0x3N` a held
  vibration, `0x5N`/`0x6N` kicks of 100 ms on the right and left
  (since 2026-12-19, from the board's program) and `0x47`/`0x4F` on both
  motors, the states stopping everything.
  `scud` is the quietest of the racers: 0.3% of a blind race's frames
  rumble (one kick), 3% of a race with the wheel held left then right
  (kicks at the walls, `0x57` every 80 frames along one). After the
  race and in the attract mode, none.

## Link play

Two machines race over the modelled network board (`make m3-link-run`,
`docs/model3-link.md`, steps 3 to 5). *Confirmed by running it
(2026-12-21)*:

- The node's block is `0x400` bytes from shared `0x100`: its 60-byte
  record from `0x04` (the frame stamp at `0x38`, the car number less one at
  `0x34`), the record's checksum at `0x40` (the sum of the 15 words before
  it), then the player's car object `0x44`-`0x107`: its index at `0x48`,
  its position three floats at `0x60`, its speed a float at `0x78` (times
  207 is the HUD's km/h).
- A player who leaves mid-race: the other races on with the leaver's car
  parked where it left, through the time-up, the attract, the course
  select and a second race, whichever of the two left (the master
  included). With the leaver's last block frozen instead, the next game
  stops at `SELECTION UNDERWAY. Please Wait!`.
- A linked race saved and loaded mid-race ends on the same state hashes as
  an unbroken one, and a link delay of 1 to 12 frames gives the same race
  (`make m3-link-test`).
- Up to eight cabinets race (`m3-link-run --nodes 8`, CAR NUMBERs 1 to 8:
  positions `01` to `08` of `08`), and three and four race over the network
  as in one process (`make m3-link-net-test`); with three or four, one
  leaving mid-race leaves the others racing on to the attract
  (`docs/model3-link.md`, "Three to eight cabinets"). `scuda`, `scudplus`
  and `scudplusa` link as `scud` does, each with its own chips.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/scud.txt`, in the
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
from power-on, `scud`'s play-through keys from a kept file set to stand alone.

- *Confirmed (by running it):* the **gate** is the race clock
  `0x104010:l` between 1 and `0xFFFFFFFE` (0 outside a race, `0xFFFFFFFF`
  after time up), as Model 2 Daytona's: 0 at all 200 samples of a
  20,000-frame run with no input, while the speed read up to 254 in the
  demo races.
- *Confirmed:* **speed** `0x18111a:w`, the HUD's km/h (265, 139, 101 at
  frames 4100, 4500, 5000; eight more frames to 5500 alike); MAX 310 from
  the top seen (305).
- *Confirmed:* **time left**, the clock above, `0xD5C` (3,420) at the
  start, shown as v/57.
- *Confirmed (with the clock held):* **laps finished** `0x181198:b`, 0 on
  lap 1, 1 from frame 9,910 where the HUD goes to LAP 2/4; `event.lap`
  from it.
- *Confirmed (OUTPUT TEST, four services from EXIT, test: it lights each
  line in turn, about 32 frames each):* the lamps port bits START `0x04`,
  VIEW1 `0x08`, VIEW2 `0x10`, VIEW3 `0x20`, VIEW4 `0x40`, LEADER `0x80`.
  VIEW3 blinks through a race with the default view; LEADER blinks in
  attract. START was never seen lit outside the test, so it is left out
  (as Model 2 Daytona's).
- *Confirmed (2026-12-28, against the HUD):* the **place** `0x1811d4:b`
  counts the cars ahead (0 first, 39 last of 40; `field 40 from0`). The
  script's own run stays 40th, so the wheel was set to `0x80` from frame
  4,000 instead of `0x60`: `0x27`, `0x26`, `0x25`, `0x24`, `0x26` at frames
  4,300, 4,440, 4,520, 4,750, 5,000 with POSITION at 40th, 39th, 38th,
  37th, 39th (the HUD a frame or two behind as it changes); `scuda` read
  the same. `event.overtake` and `event.overtaken` from it.
- *Confirmed (2026-12-29, against the needle):* the **revs** `0x18124a:w`,
  the engine's revs a minute in the car's slot (`0x130` after the speed).
  The dial's marks are 0, then 4 at the top (a dot), 5, 6, 7, each figure
  beside its mark: 3,830 at 5,000 with the needle just short of the 4 mark,
  3,283 at 7,200 further left, 6,464 at 4,000 between 6 and 7. Found by
  searching for the halfwords that fell, rose, fell, fell, rose at 4,100,
  4,200, 4,360, 4,400, 4,460, 4,480 as the needle did; its ratio to the
  speed steps with the gears (38, 25.4 and 20.3 revs per km/h). It holds at
  7,200 (`0x1C20`), the limiter, in neutral with the accelerator down:
  `game.rpm` is 0 to 7,200. The byte `0x1044d0` is the needle's own angle,
  not used. (`0x181134`, the earlier candidate, does not follow it.)
- *Confirmed (2026-12-29, against the HUD):* the **gear** `0x18123f:b`. With
  the manual gearbox (MANUAL MT4 chosen at CHOOSE ONE by the wheel at
  `0xC0` from 3,100 to 3,300; then the lever, docs above, in first from
  4,000, second 4,200, third 4,400, fourth 4,600 to 5,000) the HUD shows
  (1), (2), (3), (4) and (N) beside the speed at 4,100, 4,300, 4,500, 4,800
  and 5,100, and it reads 1, 2, 3, 4, 0. `game.gear` is it from 1 to 4
  (`valid 1 4`: absent in neutral). With the automatic it reads the
  automatic's gears, 2, 3, 4 (no gear on the HUD). `scuda` read the same
  revs and gear at the same frames.

**The other versions** (2026-12-28, each run with `scud`'s play-through
keys; `scudplus` and `scudplusa` from a kept file set to stand alone,
`scudj` from new, as it stands alone):

- *Confirmed:* **`scuda`** reads `scud`'s table: the same values at the
  same frames (clock, speed, laps, place, lamps).
- *Confirmed:* **`scudplus` and `scudplusa`** read their own table,
  `signals/model3/scudplus.txt`, the same for both. The clock is `scud`'s
  word but starts at `0x11D0` (80 s), and the first lap adds time
  (`0x716` to `0x98B` between frames 7,100 and 7,200 of the plain run:
  `event.checkpoint`). The car's slot is `0x100` on from `scud`'s: speed
  `0x18121a:w` (247, 142, 101 km/h at 4,100, 4,500, 5,000, the only
  halfword), laps `0x181298:b` (LAP 2/6 from 7,500, 3/6 from 10,500 with
  the clock held), place `0x1812d4:b` (40th, 39th, 40th, 39th at 4,500 to
  6,500 of the script's own run). The OUTPUT TEST lights START to LEADER
  as `scud`'s (VIEW1 ON with `0x08`). The gate reads 0 at all 200 samples
  of a no-input run on each.
- *Confirmed:* **`scudj`** reads its own table, `signals/model3/scudj.txt`.
  The clock is `0x102010:l` (the cheat's), the speed `0x180e1a:w` (154,
  101, 99 km/h at 4,100, 4,500, 5,000), the laps `0x180eaa:b` (LAP 2/4 from
  9,600, 3/4 at 15,000 with the clock held) and the place `0x180ea8:b`
  (with the wheel at `0x88` from 3,700: 40th, 39th, 38th, 39th, 39th, 40th
  at 3,900 to 4,900, the only byte). Its OUTPUT TEST shows only LAMP ON and
  blinks bits 2 to 7 together, so the view lamps were told apart in a race
  instead: VIEW1, VIEW2, VIEW3 and VIEW4 pressed in a race lit `0x08`,
  `0x10`, `0x20` and `0x40`, as the same presses do in `scud`. Bit 7 (LEADER in `scud`) was not seen lit and is
  left out (*unconfirmed*). Its gear is `0x180f43:b` (`0x129` after the
  speed, not `0x125`): in a manual run (the wheel at `0xFF` from 3,000 to
  3,240, the lever through first to fourth from 3,500 to 4,500) the HUD's
  (N), (1), (2), (3), (4), (N) at 3,300 to 4,600 read 0, 1, 2, 3, 4, 0. Its
  revs are `0x180f4a:w`, `0x130` after the speed as `scud`'s, by the same
  ratios to the speed and the same limiter (not checked against its needle).
- *Confirmed (2026-12-29):* `scudplus` and `scudplusa`'s gear is
  `0x18133f:b` and revs `0x18134a:w` (`scud`'s offsets from their speed):
  the HUD's (1) to (4) and (N) in `scud`'s manual run read 1 to 4 and 0 on
  both, the revs alike, 7,200 in neutral.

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
--frames-most N`) at the race's start and end. The play-through runs `scudj`.

*Confirmed:*

- In the race (frames 3,289 to 7,389) `LAP` and the time go to the left
  edge; `POSITION` (with its 3D digits' view), `RETIRE` and `CONDITION`
  (the radar) and the course map (a view of its own) to the right edge;
  the tacho (a view of its own, 112 to 384 across) stays in the middle
  with its 2D marks, the `0` at its left end included: that mark is
  alone in the left third, so the tacho's view is a gauge and the marks
  in it go with it (`hud::with_gauges`).
- `ROLLING START` slides across by line: it stays with the middle,
  fading out over the last 20 points inside the board's 4:3 edges,
  with no bar carried on (frames 3,300 to 3,420, every 6, at 16:9,
  21:9 and 32:9, the HUD at the edges and in the middle; 3,334 to
  3,345 at 16:9; the fade 2026-12-31, decided before it was
  cut there).
- Not the race, centred: the attract mode, `SELECT A COURSE!`, `SELECT
  A CAR!!`, `CHOOSE ONE!!`, `RESULT`, `GAME OVER`, the title and the
  `BPR` page.
- Consecutive frames (3,270 to 3,320; 7,370 to 7,420): no element moves
  between thirds as the race starts and ends.

Linked (2026-12-31, *run*): two cabinets of each of `scud`, `scuda`,
`scudplus` and `scudplusa` (the cabinets and keys of `make
m3-link-net-test`, link delay 1), drawn at 21:9 with the HUD at the
edges by `m3-link-run --shots-wide 186 --gpu-hud edges`: every 30th
frame from 3,000 to 8,400, every frame of 3,640 to 3,720 (the start)
and of the end (8,000 to 8,300 in `scud` and `scuda`, 9,850 to 9,910 in
`scudplus` and `scudplusa`).

*Confirmed:*

- Each node's HUD goes as `scudj`'s above: `LAP` and the times left,
  `POSITION` (`02`/`01` of `02`, each node its own), `CONDITION` and the
  course map right, the tacho in the middle, `ROLLING START` sliding in
  the middle. `scudplus`' and `scudplusa`'s indoor course the same, and
  a mixed `scudplus` and `scudplusa` pair (`--set1 scudplusa`).
- The start: the first race frame (3,658 in `scud` and `scuda`) is the
  2D HUD over a black 3D picture, in the middle for that frame, then at
  the edges (the same as `srally2`'s first race frame: docs/hw/model3.md,
  "Wider pictures", question 4); `scudplus`' race opens on a whole
  picture (3,670) and its HUD is at the edges from it.
- The end: the tacho, its needle and `POSITION`'s box (layer 3) go two
  frames before the 2D HUD (8,014 and 8,015 at the time-up in `scud`
  and `scuda`; 9,899 and 9,900 at the finish in `scudplus` and
  `scudplusa`), then the 2D HUD goes and `RESULT` comes. The parent
  and the clones the same: the game's own order (at 4:3 too the 2D HUD
  stands two frames with no dial). Unheld, the 2D HUD was in the middle
  for those two frames; the race's end is held since (decided
  2026-12-31: docs/hw/model3.md, "Wider pictures", question 4), so it
  stays at the edges and `RESULT` is in the middle from its first frame
  (*run*, `scud` linked, 8,013 to 8,017).

*Not checked:* the medium and expert courses.

## Unconfirmed

- On the night course the 3D picture's right half is red for a few
  frames each time the eye passes a red lamp on the fence it is
  rubbing along (`scudj`, the night course with `2500:dial0=a0` added
  to the keys above: frames 7,150 to 7,152, 7,197 to 7,202 and 7,235
  among others, every frame of 3,300 to 7,420 looked at). Found, and
  it is the game's own data drawn as the model draws everything else:
  a lamp's glow is two models of one square each on the same spot
  (`0x950351` and `0x950368`, words 6 `0x0481_8781` and
  `0x0455_8781`: wholly solid and 21 of 32), 2.98 across, standing
  across the road and not turned to the eye, with a round glow of 32
  by 32 points of four bits each and how solid (sheet 0 at 1,024,
  32). The lamps stand 8 apart along the fence, and the eye, on the
  wall, goes through each square 0.04 inside its left edge: 1.5 short
  of one, the square reaches from the middle of the screen off its
  right side, top to bottom. Its picture is not clear at its edges
  (how solid is 0 at the corners and 2 or 3 of 15 half way along a
  side), so the square's left edge is a line down the screen. The
  view has no haze then (word 35 is 0), and the 2D fades are 0. What
  a board would show of a square that close is not known; nothing in
  the data says the model is wrong, so it is left.
- On the night course the game washes its views with a colour, and
  the model draws that as a haze at no depth (`docs/hw/model3.md`, "A
  view's haze"): word 34 and the low byte of word 37 of the course's
  views go from `0xEFFFD4` and 2 (frame 5,000) through `0xDBFF9F` and
  9 (6,600) and `0xD0FF80` and `0x0C` (6,616) to `0xA0FF00` and
  `0x2C` in one frame (6,617), then up to `0x48` (6,674), and are
  `0xFFFF00` and `0x33` near the start (4,400); the view of the sparks
  has the colour and 0. So by the airport the whole picture, sky and
  car and all but the sparks, is 28 parts in 100 yellow green, and it
  comes on in one frame. It is lamplight, by what it follows: the
  colour is yellow by the yellow lamps of the start and green by the
  green-white ones of the airport, and the number swells and sinks as
  lamps go by (between 23 and 54 every 34 frames or so at 4,300; up to
  71 at 6,672, 6,804, 6,936 and 7,068). The device mixes such a number
  over everything in the view, which `harley`'s and `srally2`'s fades
  confirm (`docs/hw/model3.md`, "A view's haze"), so it is drawn so.
  *Unconfirmed:* that a board's picture is as green as that.
- No race has been driven round its course: the wheel was turned once.
- The two switches the library's
  test calls SW #1 and #2; what the drive board does with its commands
  ("Drive board", above).
- Eight moves of `0x2AAB0` bytes to `0x9400_0000` in `scudj`'s frames
  2,656 to 2,683 are not placed on the sheets or counted as pictures;
  what they are is unknown.
- `scud`'s code has a second, wider mode for the 2D device
  (`docs/hw/model3.md`), which the model does not have.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* the test menu's GAME
ASSIGNMENTS and COIN ASSIGNMENTS lines, each changed and saved, diffed in
the kept file's `eeprom` section (offsets as the file holds it: 16-bit
words, low byte first). A save writes the line's byte, its copy at
`+0x3A`, the CRC-16/XMODEM of the words `0x0C`-`0x45` at `0x06`, and adds
1 to a save counter, the word at `0x0C` (and its copy); a file with a
setting changed and the counter not is taken (the game shows the setting
and does not write the record again). The Cabinet page's table is
`crates/romset/src/games/opsettings.rs`.

| Line | Choices (stored) | Byte | In the table |
|---|---|---|---|
| LINK ID | SINGLE 0, MASTER 1, SLAVE 2 | `0x1F` | no (link play's) |
| CAR NUMBER | 1-8 as 0-7 | `0x1E` | no (link play's) |
| CABINET TYPE | TWIN 1, DELUXE 0 | `0x21` | no |
| DIFFICULTY | EASY 0, NORMAL 1, HARD 2, HARDEST 3 | `0x20` | yes |
| ADVERTISE SOUND | OFF 0, ON 1 | `0x23` | yes |
| GAME MODE | NORMAL(SPRINT) 0, GRAND PRIX 1, ENDURANCE 2 | `0x22` | yes, Race length |
| MOTOR POWER | 50%-100% as 0-5 (80% the default) | `0x27` | yes |
| MULTI DISPLAY | OFF 0, ON 1 | `0x26` | no (ON asks for a picture the model does not draw) |
| COUNTRY (not `scud`'s page) | JAPAN 0, USA 1, EXPORT 2 | `0x19` | `scuda`, `scudj`, `scudplus` |
| COIN/CREDIT SETTING | #1-#27 as 1-0x1B, #27 FREE PLAY; MANUAL SETTING 0 | `0x16` | yes, Coins (below) |

- MANUAL SETTING's lines are COIN TO CREDIT (`0x12`), BONUS ADDER
  (`0x17`), the chutes' multipliers (`0x15`, `0x14`); not offered.
- `scud` has no COUNTRY line and keeps `0x19` at 2 (EXPORT); whether it
  reads it is *unconfirmed*.
- The sets' ids at `0x08`: `scud` `18 A2 04 01`, `scuda` `18 A2 03 01`,
  `scudj` `18 A2 01 01`, `scudplus` and `scudplusa` `18 A2 05 01`.
  `scuda` has scud's lines and COUNTRY; `scudj` only COUNTRY, DIFFICULTY,
  ADVERTISE SOUND, GAME MODE and MOTOR POWER. `scudplus`, with COUNTRY not
  JAPAN and a sprint, has five lap lines after GAME MODE: SUPER BEGINNER
  6-9 (`0x2D`), BEGINNER(DAY) 4-9 (`0x29`), BEGINNER(NIGHT) 4-9 (`0x2B`),
  MEDIUM 3-9 (`0x28`), EXPERT 3-9 (`0x2A`), N laps stored as N.
  `scudplusa`'s page is `scudplus`'s: every line measured again on it
  (2026-12-29: COUNTRY, which changes there as in `scudplus`, the five
  lap lines and their ranges, DIFFICULTY, ADVERTISE SOUND, GAME MODE,
  MOTOR POWER, FREE PLAY), the same bytes; it has `scudplus`'s table. A
  record patched with HARDEST and FREE PLAY boots with them (the attract
  says `FREE PLAY`) and is kept.
- Not written by either page, and left alone: `0x0E`, `0x10`-`0x11`,
  `0x13`, `0x18`, `0x1A`-`0x1D`, `0x24`-`0x25` (`80 80`), `0x2C`,
  `0x2E`-`0x45`.
- The page above's notes on `scudplus` are older than this: `scud`'s
  GAME ASSIGNMENTS already has MULTI DISPLAY; the line `scuda` and the
  `scudplus` sets add is COUNTRY.

### The coin pages of the Model 3 tables

*Confirmed (by running them, 2026-12-29):* every set with a Cabinet table
(the `scud` sets, `srally2`, `srally2x`, `daytona2`, `dayto2pe`,
`lemans24`, `harley`, `harleya`, the four `vf3` sets, the ten `vs2`
versions, `spikeout`, `spikeofe`, `oceanhun`, `lostwsga`, `lostwsgo`) had
its COIN ASSIGNMENTS page walked: from a new cabinet (stood alone first,
as the player does), each line set to each of its values by test presses,
the page and the menu left by EXIT (the game saves then), and the kept
file diffed against a run that changed nothing; the page shot at every
value for its labels. `daytona2`'s page answers too slowly for the walk,
so it was booted from records patched to each number instead (all 27 are
kept and shown on its page). `make m3-operator-settings-test` boots every
table's set from a record changed to every value of these rows.

**COIN/CREDIT SETTING** is the same list in every game, chute #1's coins
and credits, then chute #2's:

| # | Chute #1 | Chute #2 |
|---|---|---|
| 1 | 1 coin 1 credit | the same |
| 2-5 | 1 coin 2, 3, 4, 5 credits | 1 coin 1 credit |
| 6 | 1 coin 2 credits | the same |
| 7 | 1 coin 5 credits | 1 coin 2 credits |
| 8-11 | 1 coin 3, 4, 5, 6 credits | the same |
| 12 | 2 coins 1 credit | the same |
| 13 | 1 coin 1 credit | 2 coins 1 credit |
| 14 | 1 coin 2 credits | 2 coins 1 credit |
| 15 | 1 coin 1 credit, 2 coins 3 credits | the same |
| 16 | 1 coin 3 credits | 1 coin 1 credit, 2 coins 3 credits |
| 17, 18 | 3, 4 coins 1 credit | the same |
| 19 | 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 5 credits | the same |
| 20 | 1 coin 5 credits | #19's |
| 21 | 5 coins 1 credit | the same |
| 22 | 1 coin 2 credits | 3 coins 1 credit, 5 coins 2 credits |
| 23 | 2 coins 1 credit, 4 coins 2 credits, 5 coins 3 credits | the same |
| 24 | 1 coin 3 credits | #23's |
| 25 | 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 4 credits, 5 coins 6 credits | the same |
| 26 | 1 coin 6 credits | #25's |
| 27 | FREE PLAY | FREE PLAY |

`oceanhun` has one chute (COIN CHUTE) and offers 15 of them: 1-5, 11, 12,
15, 17-19, 21, 23, 25 and 27, each with chute #1's coins. With FREE PLAY
`lemans24`'s, `lostwsga`'s and `srally2`'s pages drop their MANUAL
SETTING line.

Beside the number some menus write the four counts of the MANUAL SETTING
page for it (COIN TO CREDIT, the chute #2 and chute #1 multipliers, BONUS
ADDER: docs/games/harley.md, "Cabinet settings"), the same counts in every
game that writes them. Where each game keeps them:

| Sets | Number | Counts |
|---|---|---|
| `scud` sets, `daytona2`, `dayto2pe`, `vs2` versions, `spikeout`, `spikeofe` | `0x16`, n | not written by the menu |
| `harley`, `harleya`, `oceanhun` | `0x16`, n | `0x12`, `0x14`, `0x15`, `0x17` |
| `lemans24`, `lostwsga`, `lostwsgo` | `0x16`, n - 1 | `0x12`, `0x14`, `0x15`, `0x17` |
| `srally2`, `srally2x` | n - 1 in bits 6-10 of the word at `0x10`; `0x10` bit `0x20` for FREE PLAY | packed: `0x12` COIN TO CREDIT in bits 5-7 and twice BONUS ADDER plus one below, `0x14` chute #1's, `0x17` chute #2's |
| the `vf3` sets | backup `0x1E030`, n | `0x1E035`, `0x1E039`, `0x1E034`, `0x1E038` (1 for FREE PLAY) |

The Cabinet page's **Coins** row writes what the menu writes. It reads
the number with the counts, but the number alone in `harley` and
`oceanhun`: both go by the number (a new `oceanhun` holds 2 and 2 at
`0x14`-`0x15` under #1, which its menu would write as 1 and 1, and one
coin gives it one credit; `harley`'s in its own page). A record set to
MANUAL SETTING holds none of the row's choices, so the row is hidden
until the test menu picks a number again.

**CREDIT TO START and CONTINUE** (one line, stepping through pairs) and
**COIN CHUTE TYPE** (COMMON 0, INDIVIDUAL 1), where a page has them:

| Sets | Pairs offered | Bytes |
|---|---|---|
| `vs2` versions | 1/1, 2/1, 3/1, 3/2, 4/1-4/3, 5/1-5/4 | start `0x0E` and `0x10`, continue `0x11` and `0x13`, the pair's place in that list `0x22`; COIN CHUTE TYPE `0x0F` |
| `lemans24`, `lostwsga`, `lostwsgo` | the same pairs | start `0x0E`, continue `0x11`, twice each at `0x10` and `0x13` (a new cabinet holds 1 and 1 there; the row reads the first two) |
| `spikeout`, `spikeofe` | every pair to 5, continue no more than start | start `0x0E`, continue `0x11` |
| `oceanhun` | 1/1, 2/1, 3/1, 3/2 ("2 CREDITS TO START 1 CREDIT TO CONTINUE") | start `0x0E`, continue `0x11` |
| the `vf3` sets | `spikeout`'s pairs, for 1P and for VS | 1P start `0x1E029`, continue `0x1E02D`; VS start `0x1E028`, continue `0x1E02C`; COIN CHUTE TYPE `0x1E024` |

The `scud` sets, `srally2`, `daytona2`, `dayto2pe` and `harley` have no
credits line on the page (`dayto2pe`'s ADDITIONAL SETTING page, with
CREDIT TO START and extra laps, is not measured; the MANUAL SETTING pages
are left to the test menu).

