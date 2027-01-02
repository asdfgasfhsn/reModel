# `srally2`

## What's known about `srally2`

Sega Rally 2, on the later Model 3 board (`docs/hw/model3.md`, "The
later board"). It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line.
Everything here is from the game's code and from runs on the model.

- *Confirmed (by running it):* its music comes from a board of its own,
  a DSB2 (as `topskatr`'s), and plays in `m3-play` beside the rest
  (`docs/hw/model3.md`, "The music board"). *Unconfirmed:* how loud, and
  nobody has listened to it yet.
- *Confirmed (by running it):* it boots from a blank EEPROM through
  its logo into its attract mode: the course with its banners, fences
  and spectators, the cars driving it, and shots from behind and beside
  them, under `INSERT COIN(S)`.
- *Confirmed (by running it):* it plays a stage from a coin. With a
  coin, a start and the accelerator pressed now and then (below), the
  screens show SELECT GAME (CHAMPIONSHIP and PRACTICE), SELECT CAR, the
  choice of AUTOMATIC or MANUAL, NAME ENTRY, the DESERT stage's title
  with START!!, the starter with his flag and the count 3, 2, GO, and
  then the road from the driver's seat with the total and lap times,
  the time left, the position (16th of 16), the rev counter and the
  speed, the car creeping along at 17 to 37 km/h under the pulsed
  pedal until the time runs out 3,000 frames later. The menus say
  "select with wheel & confirm with pedal", and the pedal does confirm.

```
K=1250:coin1*4,1400:start1*4
for f in $(seq 1500 150 5900); do K="$K,$f:dial1=ff,$((f+20)):dial1=00"; done
make m3-boot SET=srally2 M3_STEPS=16670000000 M3_ARGS="--dials 80,00,00 --keys $K --frames out/scratch/srally2 --frames-from 1900 --frames-every 250 --frames-most 16"
```

- *Confirmed (by running it):* the pedal and the wheel drive the car.
  With the same menus, the pedal held from the count and the wheel
  turned at frame 3,000, the speed goes 76, 123, 163 km/h through
  gears 1 to 3 (the automatic box), and the turn takes the car off the
  road through a banner to a stop among the spectators:

```
K=1250:coin1*4,1400:start1*4
for f in $(seq 1500 150 2550); do K="$K,$f:dial1=ff,$((f+20)):dial1=00"; done
K="$K,2720:dial1=ff,3000:dial0=50,3080:dial0=80,3400:dial0=b0,3480:dial0=80"
make m3-boot SET=srally2 M3_STEPS=12000000000 M3_ARGS="--dials 80,00,00 --keys $K --frames out/scratch/srally2 --frames-from 2800 --frames-every 100 --frames-most 16"
```

  The speeds here and below (and the frames things happen at in a
  race) were read when the model ran this board at 100 million
  instructions a second, at which the game drew its races at 30 to 45
  pictures a second. At the present 166.7 million
  (`docs/hw/model3.md`, "The later board") the same keys start the
  same race and take the car off at the same turn; the speed reads
  90 km/h at frame 2,800 and 173 km/h in third gear at 3,000.

- *Confirmed (by running it):* the race starts in the driver's seat,
  with no car of the player's in the scene, and the view button
  (`c0`, below) pressed once the car is moving puts the eye behind the
  car: the Ford Escort chosen in the menu, its shadow under it and its
  dust behind. Add `,2800:c0*10` to the keys above. Pressed during the
  count it does nothing. The other fifteen switches of that port and
  the next, each pressed the same way, change nothing to see in the
  picture 100 frames on (with `c1` the speed reads 1 km/h less).
- *Confirmed (by running it):* the wheel chooses in the menus, and
  PRACTICE gives the four courses. Held right (`dial0=e0`) from before
  the start button until frame 1,490 it picks PRACTICE and then
  RIVIERA; until 1,540, SNOWY (DESERT and MOUNTAIN are the others on
  the SELECT COURSE screen; in SELECT CAR, right is the Stratos and
  left the 306). Both run from their `START!!` card through the count
  into the stage against one rival (`2nd/2`), 60 seconds on the clock:
  RIVIERA a town at night, lit windows and a crowd at the kerb; SNOWY
  a road through snow, fir trees and a timber rail. With the pedal
  held and no steering the car is against the barrier in ten seconds.
  A whole championship stage from a coin (the first block above, its
  pedal held from 2,720) goes on through `TIME IS UP`, `RETIRED...
  RANK 16th` and `GAME OVER`. Nothing wrong was seen in any of the
  pictures.

```
K=1250:coin1*4,1380:dial0=e0,1400:start1*4,1540:dial0=80
for f in $(seq 1700 150 2600); do K="$K,$f:dial1=ff,$((f+20)):dial1=00"; done
K="$K,2760:dial1=ff,2900:c0*10"
make m3-boot SET=srally2 M3_STEPS=9800000000 M3_ARGS="--dials 80,00,00 --keys $K --frames out/scratch/srally2 --frames-from 2930 --frames-every 45 --frames-most 12"
```

- *Confirmed (by the scene's words):* the other cars are in a view of
  their own. The scene's fourteenth view shares the road view's eye and
  angle and holds one car's models (556 polygons in 7 models in one
  frame), placed 135 units ahead at frame 2,700 and 200 ahead at frame
  3,000: a rival pulling away from the pulsed pedal, a dot at the
  road's vanishing point in the picture. Word 7 of that view is 0.6
  where the road view's is 1.0 (unknown).
- *Confirmed (by running it):* it sends its sound commands through the
  serial port as the first board's games do (68,823 bytes in that run),
  and its sound program runs on the sound board's model and plays them:
  `make m3-sound SET=srally2 M3_ARGS="--sent-log FILE --wav FILE"` with
  the run's `--sent-log`. Nobody has listened to the result against
  the game.
- *Confirmed (by the scene's words):* the dark bar from a car's front
  wing up past the windscreen to its roof, on one side only, is the
  car's own: an air intake pipe. On the Lancer of the attract mode's
  desert races it is polygons 32 to 65 of the model at `0x66314A`
  (frame 3,450), the same model as the bars in front of the bumper: a
  box on the wing, a beam up the windscreen's pillar and a piece along
  the roof, all on the left, wholly solid, with a dark, dusty picture
  that has an intake's slats drawn in it (512 by 128 at 0, 128 of the
  first sheet, colour `0x999999`). The Corolla has one as well. Seen
  side-on it lies across the top of the windscreen and reads as a black
  piece of glass. It has the most shine a polygon can (the board doc's
  "A shine"), and the pictures put a highlight along it.
  *Unconfirmed:* how the board draws that shine.

- *Confirmed (by the data):* a car's lamps are plain white. The
  Stratos's four (model `0x61AFEB`, 44 polygons, colour `0xFFFFFF`,
  not lit) and the other plain parts of the cars have bit 26 of word 6
  but not bit 10, and no texture (`docs/hw/model3.md`, "A texture
  takes both bits"); they were grey discs, the colour of a point of
  the stage's first picture. Three of the four are still grey in the
  picture, by the car's own glass over them (polygons of the body's
  models, a dark picture, 19 of 32 solid); the lit one has its glow
  in front.

- *Confirmed (by the scene's words; the reading of them by the
  pictures):* each stage has a haze of its own that grows with depth
  (`docs/hw/model3.md`, "A view's haze"): the desert white, 0.001 a
  unit; the mountain `0xCCCCE5`, 0.002; the town at night `0x333333`,
  0.00128; the snow `0xBCC4CC`, 0.0029 to 0.0085 from frame to frame.
  A unit is a metre (a car's model is 4.2 long). A polygon takes the
  share of it in bits 11 to 15 of its word 6, of 16: 14 on the
  courses and the cars, 3 on the sky of the desert and the night and
  on the headlamps and their glow, 11 on the sky of the mountain
  (which has the far ranges painted on it) and of the snow, 16 on the
  models the game writes. Polygons the light does not count on (most
  of the snow stage's trees, spectators and banks) are hazed like the
  rest. So the mountain's far ranges are pale behind the nearer rock,
  the snow falls from a grey sky, and the trees fade into it.
  *Unconfirmed:* how the board puts the number into the sum (the
  model: the share of what depth adds), and so how pale a sky is.
- It fades a scene out with the haze: black, the amount at no depth
  up to all of it over thirty frames (attract mode, frames 3,431 to
  3,462), with word 7 of the view and the second byte of word 36
  down to nothing in step.

- *From its code (2026-12-20; the menus not walked):* its link settings are LINK TYPE (STAND ALONE, MASTER (CAR 1), SLAVE (CAR 2) to (CAR 4), RELAY) and CABINET TYPE (DELUXE, TWIN): up to four linked cars. At start it writes `0xAAAA_0000` to the network board's program memory (`0xC002_0000`) and reads it back (*run*); the board's program is in its program ROM at `0xF_AB60`. The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* GAME ASSIGNMENTS is nine services down from EXIT; LINK TYPE cycles STAND ALONE (the default), MASTER (CAR 1), SLAVE (CAR 2), SLAVE (CAR 3), SLAVE (CAR 4), RELAY, and CABINET TYPE DELUXE (the default) or TWIN, which hides COCKPIT REACTION. As MASTER (CAR 1) with the network board modelled (`m3-boot --net-board`) and no other car, it shows `CHECKING NETWORK NOW` for ever: it never writes the board's reset register (the board must run from power on), it accepts the status, and it waits before its record exchange, *unconfirmed* on what (`docs/model3-link.md`, section 5).
- *Confirmed (by running two machines, 2026-12-20):* MASTER (CAR 1) and SLAVE (CAR 2) joined by the link hub (`make m3-link-run`) pass `CHECKING NETWORK`, which a master alone never does, and the attract says `LINK GAME OK`; a coin on each gives a race of two, the slave seeing the master's car (`docs/model3-link.md`, "Step 3: results").

## Play-through

`make m3-playthrough SET=srally2` (`tools/m3-playthrough.sh`),
2026-12-14: the first block's coin, start and pulsed pedal through the
menus, the pedal held from frame 2,720 and the wheel swung to `0x60`,
the middle, `0xA0` and the middle again every 90 frames to 7,400;
9,000 frames with `--ppc-jit`, a picture every 60 triggers.
*Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,262 | Black, the `SEGA` logo, the attract mode |
| 1,622-1,802 | `SELECT CAR`, AUTOMATIC or MANUAL |
| 1,862-2,042 | `NAME ENTRY` (the letters wheel), faded out by 2,102 |
| 2,162-2,462 | The DESERT stage's `START!!` card |
| 2,522 | The starter and the count |
| 2,580-5,800 | The stage: the car swung across the road, into the scrub and against the fences, 153 km/h at best, 16th of 16 |
| 5,882 | `TIME IS UP` |
| 6,302 | `GAME OVER` |
| 6,722-8,822 | The `SEGA` logo and the attract mode's replay (`INSERT COIN(S)`) |

So a stage runs from a coin to its time up and back to the attract
mode.

- Pictures: nothing wrong seen in the 150 pictures; 40 frames in a row
  from 3,400 (the stage) have no frame that differs from both its
  neighbours.
- Sound: the run's 76,300 bytes of commands through `m3-sound`, with
  the DSB2's music: 150 s, silent in the first 15 s (the start-up),
  then -27 to -38 dBFS a 15 s stretch, the loudest point 10,410,
  nothing clipped, no jumps. *Not listened to.*
- Speed (`tools/hidden-play 150 srally2 --stats`, the script's keys, on
  a quiet machine): 1.00 of the board's speed, 1.5 ms of the board
  model a frame, no frame over a frame's time (the longest 14 ms), the
  sound never dry.
- Open: nothing found to fix. The stage was not driven to its end.

## The prototype sets

`srally2p` and `srally2pa` are earlier programs (`ic17.17` to `ic20.20`
and `prog3.17` to `prog0.20`) in zips that also hold `srally2`'s chips.
Run with `srally2` named after them (`m3-boot srally2p srally2`) they
start on the same board, show nothing for two seconds and then stop for
good on a message of their own:

    MALLOC FAILED IN DupRamObjA2SDRAM();
    To ignore this loop
     undefine _INFINITE_LOOP_WHEN_ILLEGAL
      at file "effect.h".

*Confirmed (by running `srally2p`):* the routine that prints it
(`0x307A0`) copies an object out of the ROM: it reads a count of words
at the object's start and asks the program's heap for that many. Its
caller walks a table of `0x2B` pairs of such objects in RAM at
`0x100298`, all in the banked data ROM's window: `0xFF01_0000` twice,
then `0xFF02_F6C8`, `0xFF02_EFB4`, `0xFF03_50BC`... The third is the
one that fails: the word there is `0x0012_000B`, a count of 1.2
million words against a heap with 2.4 MB free. `srally2` has the same
kind of table (at `0x12D848`) and its entries are `0xFF01_4E54`,
`0xFF03_5428`, `0xFF01_4720`...: there the data chips do hold a small
count and a model's polygons (`0xD2C`, `0x1CC`). At the prototype's
addresses they hold the middle of other tables. So **the prototypes'
programs were built against other data chips** than the ones in their
zips, which are `srally2`'s own (same CRCs), and cannot get further
with these. `srally2pa` stops on the same message. Whether chips that
fit were ever dumped is not known here.

## Controls

The first board's ports, at `0xFE04_0000` on this board
(`docs/hw/model3.md`, "Inputs"). Seen to work, each by the picture 80
to 100 frames after it was pressed in a run at 123 km/h:

| Control | What it is | Seen |
|---|---|---|
| Coin 1, start 1 | The cabinet's switches | A credit; the game starts |
| Dial 0 | The wheel, `0x80` its middle | `0x20` turns the car left, `0xE0` right |
| Dial 1 | The accelerator, `0xFF` pressed | Let go, the speed falls to 43 km/h |
| Dial 2 | The brake, `0xFF` pressed | With the accelerator still down the speed falls to 25 km/h |
| `c0` (bit 0 of the port at `0xFE04_0008`, `scud`'s first view switch) | The view button | The eye goes from the driver's seat to behind the car |
| `c1` | The handbrake | `HAND BRAKE` in INPUT TEST |
| `c4` with `c6`, `c5` with `c6`, `c4`, `c5` | The gear lever in 1, 2, 3, 4 (as `scud`'s); none of them, neutral | `GEAR POSITION` in INPUT TEST; `MT` 1, 2, 3, 4 and `N` by the speed in a stage with the MANUAL box (the wheel right at that page, `1735:dial0=d0,1840:dial0=80`) |
| Dial 3 | The cockpit's position, the moving cabinet's | `COCKPIT POSITION` in INPUT TEST |

INPUT TEST prints the ranges it wants: the wheel `30-80-D0`, the pedals
`30-C0`, the cockpit `00-FF`. With the pedals kept to theirs the car
does 90 km/h at frame 2,800, as it does with `00-FF` (above). The other bits
of that port and all of the next light nothing.

## Drive board (force feedback)

The protocol is in docs/force-feedback.md, section 11.1. A pad plays
nothing of the force since 2027-01-02: it has the road's random shake in it
on every frame ("`Rally2`: nothing of the force" there). Its rumble is from
these words of the RAM:

- *Confirmed (by running it, the frames' pictures looked at, and from its
  code):* `0x22CF80` is the state of the race: 0 before it and in attract
  (16,000 frames with no input), 1 racing, 2 time up with the car still
  rolling, 3 the result. Championship and Practice alike, on all four
  courses.
- *Confirmed (the same way):* `0x1353D4` counts the frames since the game
  played a wall's sound: it starts again when a wall pushes the car by 0.02
  or more and it has passed 60. `0x2242FC` and `0x224310` are the push in
  the frame, floats, a side each by their sign: 0.02 to 0.06 along a wall,
  0.08 to 0.145 a hard hit, 0.217 one that took the car from 201 to 164
  km/h.
- *Confirmed (the car put in another's way):* `0x1353D0`, the same count
  for another car.
- *Confirmed (by the pictures):* `0x1B0C70`, `74`, `78`, `7C` are what each
  wheel is on, front left and right, rear left and right, the numbers
  `srallyc` has: 0 tarmac, 1 Mountain's cobbles, 2 sand and gravel (Desert's
  shoulder, Mountain's road), 3 dirt and verge, 6 grass, 11 and 12 Snowy's
  snow. The road's own are not felt, as in `srallyc`; only 6 and 7 are.
  *Unconfirmed:* 7, which the game's tables pair with 6.
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): its own force as it is, while `0x22CF80` is 1.
  *Confirmed (by running it with a random wheel):* it goes against the wheel, 20 of 63 on average half way out. No real
  wheel has played it.
- `srally2x` keeps all this elsewhere, not looked for: it has no rumble.

- *Confirmed (by running it):* one byte a frame to `0xFE04_0010`, from a
  routine that reads `0xFE04_000C` just before; `0xC1` in the attract
  mode, `0xC7` and then `0x00` from the coin, and in a stage a signed
  force: `0x01`-`0x3F` pushes the wheel left, `0x41`-`0x7F` right, six
  bits of level (`0x00`/`0x40` none). It does not wait for the board at
  start-up; nothing in a race reads the answer.
- *Confirmed (from its code):* the force is a number from -1 to 1 made
  into -126..126 and sent as the sign in bit 6 and half the size in the
  low six bits.
- *Confirmed (by the test menu):* STEERING REACTION TEST (`test`,
  `service` twice, `test`) checks the board first by sending `0xF0` to
  `0xFF` and wanting each back; the model answers `0xFF` and the test
  says `CONNECTION FAILED !!`. With an echo (as `eca`'s stand-in gives)
  it shows CENTERING, RIGHT, LEFT and FORCE 10/15: RIGHT sends a ramp
  from `0x41` up, LEFT from `0x01`, CENTERING `0x54` with the wheel left
  and `0x14` with it right, while the test button is held. Not done:
  giving `srally2` the echo (`rom::LOOPBACK_SETS`), which would only
  change the test menu.
- *Confirmed (by running it):* with the wheel held left the race sends
  `0x41`-`0x5C`, right `0x01`-`0x1F` (a centring force); straight on
  the road small levels to either side; off the road a regular shake,
  `0x4N`, `0x00`, `0x0N`, `0x00`, climbing to level 17 and back.
- COCKPIT REACTION TEST (the moving cabinet: MOTOR, LOCK, CLUTCH, SET
  MIN, SET MAX, COCKPIT POSITION) sends nothing to `+0x10`; its items
  change bits 4 to 6 of the lamps port `+0x14` (`0x30`, `0x20`, `0x40`
  seen). *Unconfirmed:* which bit is which.
- *Confirmed (by running it, 2026-12-19):* without the echo the test
  sends `0x00` and then `0xF0` on every frame (`srally2x` the same);
  the player reads `0xD1`, `0xD2` and `0xF0`-`0xFF` as no change, so a
  pad stays still in the test.
- *Unconfirmed:* the answers the real board gives to `0xD1` and `0xD2`
  (sent as the test opens), what FORCE N/15 does in a race, and which
  way a real wheel turns for `0x4N` (the test's label says right).

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/srally2.txt`
(`make m3-ram-pokes SET=srally2`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. `srally2x` and the prototypes have their own
programs, so none of them has these.

- **Time never runs out** (`hold-clock`): RAM `0x22cf88`, a 32-bit
  big-endian count of frames (60 a second), held at `0x0e10` (3,600
  frames, 60 s). *Confirmed (by running it, 2026-12-18).* It is the
  stage's time left. Found with `make m3-ram-search` on the play-through
  script's run (`tools/m3-playthrough.sh srally2`: a coin, the DESERT
  stage from about frame 4,100, the clock at 50 s): across frames 4400,
  4460, 4520 and 5000 it is the only long (and, as its lower half, the
  only halfword) that falls by exactly 60, 60 and 480 (`0xa8c`, `0xa50`,
  `0xa14`, `0x834`). The seconds the HUD draws are a long at `0x13ab7c`
  (`0x2d` at 4400, `0x23` at 5000), which follows it. Both are in the
  set's named values (`make m3-ram-values SET=srally2`).
  - Without the poke the clock reads `0x64` at frame 7000 and 0 at 7200,
    and the picture at 7600 is GAME OVER.
  - Held from power-on (`--poke 0x22cf88:0x0e10:l@0-`), the logo,
    attract, the coin, the menus and the count go as without it (the
    picture at 4400 is the same but for the HUD's 60), the HUD shows 60
    throughout, and the race goes on: at 7600 the car is on the stage
    with 0'58"31 on the total time, at 8600 with 1'14"98.
  - Run-ahead with it on (`make m3-run-ahead SET=srally2 CHEATS=hold-clock
    RUN_AHEAD_FRAMES=2`): 1,466 frames compared with a plain run, 0 differ.
  - Not tried: a stage driven to its end (the script's driving does not
    finish one), the stages after, and whether a checkpoint's time bonus
    or the result screens show anything odd with it held (the total time
    still runs).
- **Always first place** (`first-place`): RAM `0x22d018`, a 32-bit
  big-endian race position counted from 0, held at 0 (first). *Confirmed
  (by running it, 2026-12-18).* The script's car is 16th of 16 all
  stage (`POSITION 16th/16`, and `RANK 16th` on retiring), so the search
  was for a value that is not 15 (or 16) before the stage, at frames
  1,000 and 3,000, and is so at 4,400, 5,000, 6,000, 7,000 and 7,400, in
  `0x100000` to `0x300000`. Counted from 1 two longs were left
  (`0x1ada14`, `0x225a18`), and held at 1 neither changed the picture.
  Counted from 0 four were (`0x13ab74`, `0x225a14`, `0x22d010`,
  `0x22d018`); each held at 0 in turn, only `0x22d018` moved the HUD and
  the rank. `0x13ab74` (by the HUD's seconds) and `0x225a14` copy it,
  and held they change nothing; held at 0, `0x22d018` reads `0xa` or `0xb`
  as a frame starts (the game puts its own figure there in the frame,
  after the HUD's copy is taken).
  - Held from power-on, the pictures at frames 500 to 3,800 and 8,000
    and 8,500 (logo, attract, coin, menus, the GAME OVER after) are the
    same files as without it; the HUD shows `1st/16` from the count
    (4,100) to the end of the stage and the retiring page `RANK 1st`,
    where the plain run shows 16th.
  - Run-ahead with it on (`make m3-run-ahead SET=srally2
    CHEATS=first-place`): 1,466 frames compared, 0 differ.
  - Not tried: a stage finished (whether its results and the next
    stage's start take the held position), a car passed or overtaken,
    and the championship's end.

## Link play

Two machines race over the modelled network board (`make m3-link-run`,
`docs/model3-link.md`, steps 3 to 5). *Confirmed by running it
(2026-12-21)*: the node's block is `0x800` bytes, of which a race of two
uses `0x1C0`: the node's index at `0x00` and `0x04`, a count of its frames
at `0x14`, its car from `0xC8` (position three floats, the distance along
the stage a float at `0x11C`). No checksum was found. The slave leaving
mid-race: the master races on to the end and its attract, the leaver's car
parked.

**`srally2x` does not link** (*confirmed by running it, 2026-12-28*), so
the player does not offer it (no link play entry, no role, not in Play
together):

- Its GAME ASSIGNMENTS has no LINK TYPE, and as a new cabinet (STAND
  ALONE, the same `0x18`/`0x19` bytes as `srally2`'s) it never touches
  the network board: `m3-boot --net-board --trace c0000000-c0ffffff`, no
  access in 1,000 frames, where `srally2` writes and reads back the
  board's program memory.
- Its code still reads LINK TYPE where `srally2`'s does. With
  `srally2`'s MASTER (CAR 1) or SLAVE (CAR 2) bits patched in (the
  record sealed, nothing else changed) one cabinet alone stops on
  `CHECKING NETWORK NOW` and `initCommunication : mode = 0` for good
  (frames 900 to 1,500 and on), and its test menu, which still opens,
  has no line to put it back (BACKUP DATA CLEAR not tried). The role
  patch is harmful on it.
- Two of it so patched and joined by the hub (`m3-link-run`) pass the
  board's check (`link ready`, 2 nodes) but each plays its own race: the
  HUD says `16th/16` on both (a championship against the computer's
  cars) where `srally2`'s say `1st/2` and `2nd/2`, and mid-race their
  blocks hold a few header words and no car (6 and 7 bytes not zero in
  `0x200`, against 167 for `srally2`).

Whether a cabinet of it was ever sold with a network board is
*unconfirmed*.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/srally2.txt`, in the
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
from power-on, the play-through keys.

- *Confirmed (by running it):* the **gate** is the stage clock
  `0x22cf88:l` above 0 (0 before the stage and after time up): it, the
  speed, the revs and the place read 0 at all 200 samples of a
  20,000-frame run with no input.
- *Confirmed:* **speed** `0x22f3a8:l`, a float in metres a second
  (km/h = v × 3.6; 92, 74, 46, 51, 61 km/h at frames 4500 to 7000; a copy
  at `0x1b0c24`); MAX 56 from the top seen (55.4, 200 km/h).
- *Confirmed:* **revs** `0x22f368:l`, a float in revs a minute following
  the dial's needle (×100); `0x22f364` beside it runs a little ahead.
- *Confirmed:* **time left**, the clock above, `0xBB8` (50 s) at the
  first stage's start.
- *Confirmed:* the **place** `0x22d018:l` counts from 0 (0 first, 15
  for 16th, confirmed by the cheat); the line reads it with `field 16
  from0`, the format's place-from-0 mark.
- *Confirmed (OUTPUT TEST, five services from EXIT, test; the cursor
  moves between its two lines every 60 frames, lighting each):* START
  `0x04`, VIEW CHANGE `0x08` (as `lamp.view1`). Bit 5 is set through the
  test and attract; bits 4 to 7 move in a race with the moving cabinet's
  state (the COCKPIT REACTION TEST moves 4 to 6) and are left out.
- *Not found:* the gear (AT 1 all through the blind stage; a manual run
  not tried), the lap.
- *Confirmed (2026-12-29, by running them):* the prototypes `srally2p` and
  `srally2pa` (with `srally2` as parent) never write the lamps port (0 at
  every sample to frame 3,000, the test switch pressed at 700 and 1,000):
  they stop before the test menu (above, "The prototype sets"), so they
  have no table.

**`srally2x`** (its own program) has its own table,
`signals/model3/srally2x.txt` (2026-12-28): none of the words above hold
anything in it.

- *Confirmed (by running it):* the **gate** and **time left** are its
  stage clock `0x240dac:l` (the only long to fall by 500 and 500 over
  frames 4,500, 5,000, 5,500; 44.6 s with the HUD at 44 and 27.9 s with
  27). It counts up from 0 to `0xBB8` over frames 4,000 to 4,050 as the
  HUD's clock rolls up, then down; 0 at all 200 samples of a no-input run.
- *Confirmed:* **speed** `0x243150:l`, a float in metres a second (83 and
  49 km/h at 4,500 and 5,500 read 23.12 and 13.71; a copy at
  `0x1c5cf4`); **revs** `0x243110:l`, 0x40 before it as in `srally2`'s
  slot (5,161 and 3,026 with the needle near 52 and 30; `0x243108` reads
  8,500 as `srally2`'s `0x22f360` does).
- *Confirmed (by holding it):* the **place** `0x240e38:l`, from 0 (held
  at 0 from frame 4,300 the HUD says 1st/16 at 5,000; three other longs
  that read 15, held alike, left it at 16th). The places between are
  unconfirmed.
- *Confirmed (OUTPUT TEST, five services from EXIT):* START `0x04`, VIEW
  CHANGE `0x08`, as `srally2`'s.

## Wide views: the HUD

With the HUD at the edges (docs/hw/model3.md, "Wider pictures"):
the race's HUD goes by `romset`'s `WIDE_HUDS` (3D HUD in views of layer
3; the race is a picture with models in layer 1 and at least two in
layer 3: with one, the attract mode's and `SELECT CAR`'s pictures would
count).

How it was checked (2026-12-30, by running it): the game's scripted
play-through (`make m3-playthrough`, `tools/m3-playthrough.sh`) with
`m3-boot ... --frames-wide 83,186,413 --gpu-hud edges`, which draws each
picture also at 16:9, 21:9 and 32:9 with the HUD at the edges, every 30
triggers from boot to the attract mode after the game over, every
picture looked at; and runs of consecutive frames (`--frames-from F
--frames-most N`) at the race's start and end.

*Confirmed:*

- In the race (frames 2,489 to 5,722) `TOTAL TIME` / `LAP TIME` go to
  the left edge, `POSITION` and `STAGE TOP 3` to the right; the rev
  dial (its needle a view of its own), the gear and the speed to the
  bottom left, `FORD ESCORT DRIVER` to the bottom right; the countdown
  stays in the middle. The same at 16:9, 21:9 and 32:9.
- Not the race, centred: the attract mode, `SELECT GAME`, `SELECT CAR`,
  `NAME ENTRY`, `DESERT START!!`, `TIME IS UP`, `RETIRED...`, `GAME
  OVER`, the replay (with `REPLAY`), the `SEGA` logo.
- `srally2x`: the same, from its own play-through (`--frames-wide
  83,413`, every 90 triggers to 5,000).

*A known frame:* the race's first picture (2,489) has the race's 2D
layers over the 3D list of the frame before (nothing drawn: the bottom
half black at 4:3 too); it is no race by its models, so for that one
frame the HUD is in the middle, and from the next at the edges.

*Not checked:* the other stages, practice, the 2-player link.

## Unconfirmed

- No stage has been driven to its end: the wheel was turned once,
  blindly.
- In the stand-in picture the dust behind a car is the road's colour
  and soft along its top, but close to solid where it is thick: how the
  board mixes its see-through ribbons one over another is unknown. The
  sign that turns in a corner of the attract mode reads backwards on
  every other of its rests (`docs/hw/model3.md`).
- Seen in 16 frames of a desert race and 16 of the attract mode
  (2026-12-13), and not looked into:
  - Banners and fences seen nearly edge-on were a smear (race frames
    3,600 and 3,900 to 4,300, behind the car): the picture took a
    smaller size of a texture by the further of its two steps. It now
    goes by the short way of the patch a point covers
    (`docs/hw/model3.md`, "A texture seen on the slant"), and the
    banners' lettering and the fences' rails are sharp. The gravel
    verge far off is grainier than it was, and changes a quarter more
    from frame to frame. *Unconfirmed:* the rule is the model's own.
  - The car's shadow, seen from behind in a race, is a dark wedge
    from the car to the screen's corner. It is where the game puts
    it: the shadow is a plain car's body (model `0x69D96B`, 158
    polygons, black, 23 of 32 solid) laid flat by a matrix whose
    second column leans it 1.23 sideways for each unit of height, a
    sun 39 degrees up. Nothing in its words asks for a softer one: it
    has no texture (bit 26 of word 6 without bit 10, and no place, size
    or corners in one: `docs/hw/model3.md`, "A texture takes both
    bits"), one colour and one level, so its edge is a polygon's edge.
    It was taken as textured, and so its top and its underside were
    mixed one over the other, all but black; as a plain see-through
    polygon it goes over a point once and is an even 23 of 32, with
    the ground showing through (race frame 3,900). Whether the board
    shows it as dark is not known.
  - In the snow a car has a grey shape with straight edges either
    side of it (attract frame 8,450): its spray, as the game makes it.
    Each is a ribbon the game writes (models at `0x21E0`, `0x27A1` and
    so on, 123 polygons), three corners across: the outer edge on the
    ground, a ridge, and an inner edge, at 0, 44 and 62 points down a
    picture of 32 by 64 (at 832, 960 of the first sheet) whose points
    are four bits each with how solid: next to nothing in the first and
    last rows, wholly solid from row 13 to row 47. So the ridge is its most
    solid line, and from in front the ridge is its outline: a hard
    edge. Along its length the polygons' own level steps from 31 of 32
    by the wheel through 24, 14, 9, 5, 3, 2, 1 to 0 at the tail. Its
    colour is the game's too: `0x808080` on the road there,
    `0xDAE2EF` off it (frame 8,950), `0x6C550B` in the desert, where
    the levels are 1 to 10. Drawn with the full size of the picture
    throughout it is the same shape, so the smaller sizes are not what
    squares it. The picture's surround is not in it. What is unknown
    is what it was before: how the board mixes such polygons one over
    another.
  - The headlamps' glow (models `0x61DF15`, `0x61DF61`, `0x61DFAD`,
    `0x61DFF9`: four triangles to a point, word 6 `0x8483_1FF1` or
    `0x8483_1FE1`) is a picture of 64 by 64 (two of them) of four bits each with
    how solid: all but white, wholly solid at ten points in its middle and
    fading evenly to nothing at its rim (15 of 15 down to 12 across
    its middle third). The models are 0.42 across and the game's
    matrices make them 5.5 to 8 times that, bigger than the car's
    front in a close shot. So a white disc with a soft rim that hides
    what is behind its middle is what the words say (frames 8,200 and
    8,950). Nothing found says the board adds it to the picture
    instead of mixing it: the polygons are not lit, take 3 of 16 of
    the haze, and have bit 17 of word 6, which the dust, the spray and
    the car's glass have too, as has black smoke in `daytona2`. Bit 4
    of word 6 is on two of the four models and on nothing else with a
    texture in these frames: unknown. Their nodes have a matrix each and
    nothing else of their own.
  - A thin pale line lies across the road at the start (race frame
    2,800, at 275, 308).
- `srally2x` (the same board, its own program) shows the same logo
  and attract mode, and plays a stage with the keys above: `SELECT
  GAME` (a screen `srally2` does not show), the name entry, `DESERT
  START!!` and the stage in another car. Nothing else of it was
  tried.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* GAME ASSIGNMENTS and COIN
ASSIGNMENTS, each line changed and saved (the game writes its EEPROM when
the test menu is left by its own EXIT, not the page), diffed in the kept
file's `eeprom` section (offsets as the file holds it: 16-bit words, low
byte first). A save changes the line's bits, the CRC-16/GENIBUS of the
words `0x10`-`0x7F` at `0x0A`, and adds 1 to a save counter at `0x0E`
(outside the CRC); a file with a setting changed and the counter not is
taken. There is no second copy, in the EEPROM or the backup memory. The
Cabinet page's table is `crates/romset/src/games/opsettings.rs`.

| Line | Choices (stored) | Bits | In the table |
|---|---|---|---|
| ADVERTISE SOUND | ON, OFF | `0x19` `0x80` | yes |
| DIFFICULTY | VERY EASY `0x18`, EASY `0x20`, NORMAL 0, HARD `0x08`, VERY HARD `0x10` | `0x18` `0x38` | yes |
| GAME MODE | NORMAL 0, SPECIAL `0x20` | `0x1A` `0x20` | yes |
| DEFAULT VIEW | DRIVER 0, BEHIND `0x04` | `0x18` `0x04` | yes |
| SPEED | KM/H `0x20`, MPH 0 | `0x1B` `0x20` | yes |
| COCKPIT REACTION | ENABLE `0x10`, DISABLE 0 | `0x1A` `0x10` | no (the cabinet type's; TWIN hides it and turns it off) |
| DISPLAY URL | OFF 0, ON 1 | `0x1B` `0x01` | yes |
| CABINET TYPE | DELUXE: `0x19` `0x04` and `0x1B` `0x04` set; TWIN: both clear | | no |
| LINK TYPE (with a network board) | STAND ALONE 0, MASTER(CAR 1) 1, SLAVE (CAR 2-4) 2-4, RELAY 5 | bits 6-8 of the word at `0x18` | no (link play's) |

- COIN/CREDIT SETTING #1-#27: the number less one in bits 6-10 of the word
  at `0x10`, and the setting's coin bytes at `0x12`, `0x14` and `0x17`
  (a number written alone, the game puts #1 back at its next save). #27 is
  FREE PLAY: `0x10` = `A0`, `0x11` = `06`, the coin bytes #1's (`21`, `01`,
  `01`). The table's Coins row writes each number with its coin bytes,
  as the menu does (*confirmed by running it, 2026-12-29*: all 27 walked;
  (docs/games/scud.md, "The coin pages of the Model 3 tables")).
- `srally2x`: the same id (`RS2C`) and bytes; its page has no DISPLAY URL,
  CABINET TYPE or LINK TYPE, and shows COUNTRY EXPORT without letting it
  be chosen (its code still reads LINK TYPE's bits: "Link play"). `srally2p` and `srally2pa` have the same id with another
  layout, and stop at an assertion after boot: no table (a table is keyed
  by the set's name).
- What `0x1B` bit `0x04` does alone is *unconfirmed*. Not written by
  either page: `0x0C`, `0x0D`, `0x0F`, `0x18` bits 0-1, `0x19` bit `0x40`,
  `0x1A` bits 0-3, `0x1B` bits `0x80`, `0x10`, `0x02`, `0x1C`-`0x7F`.
