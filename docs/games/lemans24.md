# `lemans24`

## What's known about `lemans24`

Le Mans 24, on the first Model 3 board (a 2 MB program, the SCSI chip,
CPU version `0x0006_0100`). It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here comes from the
game's code, its own messages and runs on the model (2026-12-13 and on).

- *Confirmed (by running it):* from a blank EEPROM it shows `COMM MODE
  : SLAVE`, `NODE ID`, `RECV STAT` and `EEPROM ST` at the top of the
  screen and `CHECKING NETWORK` blinking under them, for as long as it
  was run (3,000 frames). Its settings say it is one of a linked pair
  (`CABINET TYPE TWIN-LEMANS`, `COMMUNICATION MODE SLAVE`), and there
  is no link board.
- *Confirmed (by running it, 2026-12-20):* with the network board modelled
  (`m3-boot --net-board`) and no other cabinet, it passes `CHECKING
  NETWORK` as SLAVE (its default) and as MASTER, and runs its whole
  attract. It needs the board's beat (the half-word at shared memory
  `+4`) to move on, or it starts again after its first attract pages.
  CABINET TYPE is TWIN-LEMANS (the default) or TWIN-NORMAL
  (`docs/model3-link.md`, section 5).
- *Confirmed (by running two machines, 2026-12-20):* a MASTER and a
  SLAVE joined by the link hub (`make m3-link-run`) both pass and run
  their attract, but from a coin each plays a single game: the board's
  version C blocks are not carried yet (`docs/model3-link.md`, "Step 3:
  results").
- *Confirmed (by running two machines, 2026-12-21):* with version C's
  blocks carried (`docs/model3-link.md`, section 2.7 and "Step 7"), a
  MASTER and a SLAVE race each other: the course select offers the
  24-hour race as link play (`通信プレイ`), and in the race each sees the
  other's car (a `1P` marker over it). Status `0x0100` and `0x0101`;
  blocks of `0xCC0` (its COMM SIZE), its record `0xB20` bytes, sent at
  shared memory `0x100` and read from `0x100 + 0xCC0 × k`.
- *Confirmed (by running it, 2026-12-21):* as MASTER with no other cabinet
  it now waits at `CHECKING NETWORK` (its debug page: COMM NODE 0001,
  NODE ID 0001): its board program reports a ring of one as status 0,
  which the game takes for still looking (*code*, `docs/model3-link.md`
  section 2.7). The pass alone above was the model's `0x7400`.
- *Confirmed (by running it and reading its code, 2026-12-29):* its
  EEPROM keeps COMMUNICATION MODE at `0x18` (RAM `0x1227`: 0 MASTER, 1
  SLAVE, 2 SATELLITE, 3 NO LINK) and its Cabinet Number less one at `0x32`
  (RAM `0x1241`: 0-3 for `1`-`4`, 4 SATELITE). The Cabinet Number is a
  row of its test menu's tables, after CABINET TYPE, but no page walked
  showed it (*unconfirmed* what does). The game sends it in its record
  (`0x860`) and marks each other car with the sender's (`1P`-`4P`), so with
  every cabinet new (number 1) every marker said `1P`. Link play now sets
  both (node K Cabinet Number K + 1): two to four race in one window and
  over the network, each car with its own marker (`docs/model3-link.md`,
  "Version C's roles").
- *Confirmed (by running it):* its test menu (the test button) has
  GAME ASSIGNMENTS seventh. There, COMMUNICATION MODE goes `SLAVE`, `NO
  LINK`, `MASTER` with the test button. With `NO LINK` the page shows
  more rows (MOTOR DRIVE, SPECIAL CAR, DEFAULT TIME, CONTINUE TIME, GOAL
  TIME); EXIT is seven service presses on from COMMUNICATION MODE.
  `kept::alone` has those presses, so `m3-play` sets a new cabinet to
  stand alone once and keeps it.
- *Confirmed (by running it):* set so, it shows `Initializing Lemans
  System now.` for some 1,500 frames, the warning, a page of six cars,
  the title (`LE MANS 24`, `INSERT COIN(S)`, `© SEGA 1997`), a car in a
  showroom with its data, a race queen and the `A.C.O.` page with a
  `LIVE` race. From two coins and start it goes through SELECT COURSE,
  SELECT CAR and SELECT TRANSMISSION (the wheel chooses and the
  accelerator decides), a briefing, the pit crew at work, a count with
  `GO!`, and the race (frames 5,700 to 9,000): the clock, the laps,
  `Total Position 20th / 40`, the map, speeds up to 166 km/h, steering
  and the brake. Nothing stopped in 9,000 frames.

```
make m3-boot SET=lemans24 M3_STEPS=11666676000 M3_ARGS="--ppc-jit --eeprom out/scratch/lemans24.eeprom --keys 300:test*4,500:service*4,530:service*4,560:service*4,590:service*4,620:service*4,650:service*4,680:service*4,740:test*4,800:service*4,830:service*4,900:test*4,1000:service*4,1030:service*4,1060:service*4,1090:service*4,1120:service*4,1150:service*4,1180:service*4,1250:test*4,1350:service*4,1380:service*4,1410:service*4,1440:service*4,1500:test*4 --frames out/scratch/lemans24 --frames-from 1600 --frames-every 180"
make m3-boot SET=lemans24 M3_STEPS=11666676000 M3_ARGS="--ppc-jit --eeprom out/scratch/lemans24.eeprom --dials 80,00,00 --keys 2400:coin1*4,2500:coin1*4,2700:start1*4,2900:start1*4,4300:dial1=ff,6000:dial0=30,6080:dial0=80 --frames out/scratch/lemans24 --frames-from 4300 --frames-every 190"
```

  (The first sets it and keeps the EEPROM; the second plays.)

- Its chips: the program in sockets 17 to 20 (512 KB each), the data
  ROM in sockets 1 to 12 (three groups of 4 MB chips, none in 13 to
  16), the model ROM in 26 to 41 (2 MB chips, 32 MB), the sound
  board's in 21, 22 and 24, and a 64 KB chip `epr-18261.ic9` that the
  model does not use (a drive board's program, going by its name and
  size: unconfirmed). Nothing in the model was changed for it but the
  script and the controls.

## Controls

From its INPUT TEST, each switch held in turn, and in a race:

| Control | What it is | Seen |
|---|---|---|
| `c0` to `c3` | `BUTTON 1` to `4` | The program has `VIEW1` to `VIEW4`; their use in a race was not tried |
| `c4`, `c5` | `UP`, `DOWN` | Shift up and down at a guess (the automatic box was chosen) |
| Dial 0 | The wheel, `0x80` its middle | `0x30` turns left in a race and moves the choice in the menus |
| Dial 1 | The accelerator, `0xFF` pressed | Decides in the menus; the speed climbs |
| Dial 2 | The brake | 111 km/h to 58 in 13 frames |

The input test names the dials `AD-1` to `AD-3` only.

## Play-through

`make m3-playthrough SET=lemans24` (`tools/m3-playthrough.sh`),
2026-12-14: the cabinet first set to `NO LINK` by `kept::alone`'s
presses (1,600 frames, kept in a file), then from it two coins, start
twice and the accelerator held from frame 4,300, the wheel left alone;
14,000 frames with `--ppc-jit`, a picture every 60 triggers.
*Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,571 | `Initializing Lemans System now.`, the warning |
| 1,818-2,806 | The six cars, the title |
| 3,103-4,655 | SELECT COURSE, SELECT CAR, SELECT TRANSMISSION, each chosen when its clock ran out |
| 4,900-5,550 | The briefing, the pit crew at work |
| 6,008-11,614 | The race: across the gravel, the wrong way (`逆走!`), `LOST TIME`, 20th then 23rd of 40, up to 235 km/h, until the time left is 0 |
| 11,655-12,517 | `CONTINUE?` counting 9 to 0 over a run along the course by night |
| 12,558-12,760 | `RESULT`: 4 hours, 23rd, 74.3 km, `RETIRE` |
| 12,801-13,268 | Night running, `YOUR RANK` (E), `GAME OVER` |
| 13,478 | The title again |

So a race runs from a coin to its retirement, the result and rank
pages and back to the attract mode.

- Pictures: nothing wrong seen in the 233 pictures. The race's picture
  is pale with the course's haze, near the car too; the GPU's picture
  of frame 7,488 differs from the software's in 0.5% of its points, so
  that is the scene's haze as both draw it. *Unconfirmed:* whether the
  board's is as strong. 40 frames in a row from 8,000 have no frame that
  differs from both its neighbours.
- Sound: the run's 17,521 bytes of commands through `m3-sound`: 233 s,
  silent for its start-up (the first 25 s), then -25 to -34 dBFS a 15 s
  stretch, the loudest point 9,078, nothing clipped, no jumps. *Not
  listened to.*
- Speed (`tools/hidden-play 235 lemans24 --kept FILE --stats`, the
  script's keys, a quiet machine): 1.00 of the board's speed, 2.0 ms of
  the board model a frame, no frame over a frame's time (the longest
  12 ms), the sound never dry.
- Open: nothing found to fix. The manual box, a lap's end and the views
  were not tried.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/lemans24.txt`
(`make m3-ram-pokes SET=lemans24`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. The runs below are `make m3-ram-*` with the
play-through script's keys and `KEPT=` the cabinet it set to `NO LINK`
(`make m3-playthrough SET=lemans24` makes it); this run's race starts at
frame 5,600 or so and its time is up at 12,500 or so.

- **Time never runs out** (`hold-clock`): RAM `0x17fd70`, a 32-bit
  big-endian float, the time left in seconds, held at `0x42f00000`
  (120.0, what a race starts with). *Confirmed (by running it,
  2026-12-18).* The HUD's TIME LEFT read 101 at frame 7,000 and 67 at
  9,000, but no byte, halfword or long fell by 60 a second or by 1 a
  second. Searched as a float, by its bits' range (101.x s is
  `0x42c80000` to `0x42cc0000`, 67.x s `0x42840000` to `0x42880000`)
  across frames 7,000, 7,060 and 9,000, it was the only long: 101.05,
  100.05, 67.7. It is 0 before the race, 120.0 at its start (5,600),
  and below 0 when the time is up.
  - Without the poke the picture at 12,600 is CONTINUE? and at 13,500
    the RESULT page (21st, 43.1 km, RETIRE).
  - Held from power-on, the start-up, attract mode and menus go as
    without it (the pictures at 3,500 and 5,000 are the same files), the
    HUD shows 119 all race, and at 12,600 and 14,000 the car is still
    racing (5 and 6 HOURS on the gauge).
  - Held from frames 0 to 2, it stopped the game for good before the
    board model held nothing in the first ten frames: the program fills
    its RAM with `0xffffffff` across frames 1 and 2 and reads it back,
    and the held value failed that (a black screen from frame 1,000 on).
    From frame 5 a hold was safe. So the player holds no cheat in the
    first ten frames (`model3::HOLD_FROM`; docs/cheats-model3.md).
  - Run-ahead with it on: `make m3-run-ahead SET=lemans24
    CHEATS=hold-clock` (from a new cabinet, which stays at its start-up
    with no kept file) 1,498 frames compared, 0 differ; and from a state
    saved at frame 6,000 of the race (`remodel m3-run-ahead lemans24
    --load-state FILE --dials 80,ff,00 --check --cheats hold-clock`),
    1,500 frames, 0 differ.
  - Not tried: a race run to 24 hours (what the game does at its goal).
- *Unconfirmed, not a cheat:* the race position, a long at `0x17fe60`
  (`position-first`, a research poke with no label), 1 for first: `0x14`
  (20th of 40) from the start of the script's race, `0x15` from 11,800.
  Found as the only long that read 20, 20 and 21 at frames 7,000, 9,000
  and 12,000. Held at 1, the RESULT page says 1st (the rank page's
  letter, E, is the same: it goes by the distance). But the HUD draws a
  copy (`0x1799d4`, a halfword) that the game moves when a car passes,
  within the frame: held, the HUD showed 1st until the car was passed at
  11,800 and 2nd from then on, and an overtake would at a guess show
  0th (the script does not overtake). Held alone, the HUD's copy shows
  1st and the RESULT page the true position.

## Drive board

How the game talks to the wheel's drive board, and what a pad's rumble
could make of it: `docs/force-feedback.md`, section 11 (2026-12-19).

- *Confirmed (by running it):* the commands go to `0xF004_0010`, one
  byte every frame of a race (5,764 frames from the start to time up) and
  almost none outside it; the answer is read at `0xF004_000C`, and the
  game does not wait for the board. `0xC7` and `0xC8` around the race,
  `0xCA` the test menu.
- *From the code:* the game's own driver, not `scud`'s: a ring of ten
  bytes, each a class plus a level, a byte dropped only if it equals the
  one before it; one written a frame. So the same few bytes go round all
  race long: on the road `00 30 00 30 12 30 12 2B 12 2B`.
- *Confirmed (by running it):* the class's low nibble follows the ground:
  `0x00` and `0x30` on tarmac, `0x01` with `0x37` in a gravel trap
  against the tyres, `0x05` (with `0x3A` now and then) on grass. With the
  wheel held right the side bytes were `0x51` and `0x53` (403 of 417); held
  left, `0x61`/`0x63` (50) and `0x55` (57, also sent with the wheel
  centred). *From the code:* one of its choices of side is 5 when a byte
  it keeps is above `0x80`, 6 when not, as a wheel's place would be.
- *Confirmed (by running it):* the test menu's DRIVE BOARD TEST (six
  services from EXIT, then test) sends STOP MOTOR `0x80`, ROLL RIGHT
  `0x81`, ROLL LEFT `0x82` (each row then reads ON, the other OFF), and
  SET CENTER OF STEER `0x85` then `0xD3`, after which the row reads
  `SET CENTER OF STEER(80) ERROR`: the model's `0xFF` is not the answer
  it wants. In play nothing was seen to fail.
- *From the code (2026-12-19):* the game sends `0x65` when wheel 1 or 3
  is on one of a few surfaces and `0x55` for wheel 2 or 4, and `0x63` or
  `0x53` by the sign of a car value; with the runs (5 with the wheel held
  right), 5 is an event on the car's right. Its drive board's program
  (`epr-18261.ic9`, a Z80 program the model does not run; not `scud`'s)
  drives two opposite outputs for `0x5N` and `0x6N`, but its ROLL RIGHT
  and ROLL LEFT rows only set the answer byte, so which way 5 pushes is
  not in it (docs/force-feedback.md, "Which side 5 and 6 push"). Its
  `0x4N` is a push towards the centre, not `scud`'s swing.
- *Unconfirmed:* what any byte does to a wheel, and which way its 5
  and 6 push; `0x04`, `0x41`, `0x2B`, `0x09`, `0x0A`; the `0xA0`/`0xB0`
  pairs in the code (not seen sent).
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): its board is `indy500`'s (EPR-18261), so that
  model plays its bytes, while `0x17FD70` (the seconds left, an `f32`) is above 0. `0x51` is a push left there, against the wheel held
  right. It comes to 17% of a wheel at most and 2% on average. No real wheel has played it.
- Pad rumble (`FfProtocol::Nibble`, built 2026-12-19; docs/play.md
  "Rumble", docs/force-feedback.md "Stage 2 on Model 3"): `0x3N` a held
  vibration (the gravel's `0x37`, the grass's `0x3A`), the kicks
  `0x5N`/`0x6N` pulses of 100 ms on both motors (the side left out:
  `scud`'s and `daytona2`'s have one since 2026-12-19, this game's
  board does not say). Its ring restates `0x30` every few frames, which ends the
  vibration but not a kick. 30% of the play-through's race frames
  rumble, 51% of a race with the wheel held left then right (mostly
  kicks, renewed by the ring); the menus, the end of the race and the
  attract mode none.
- *Confirmed (2027-01-02, a race with a random wheel, 5,300-11,600):*
  `0x51` and `0x61` are the pull of a corner, not a hit: `0x51` comes with
  the wheel to the right or just back from it (190 of 215), `0x61` with it
  to the left (73 of 78), again and again while the corner lasts, and the
  sign of the word at `0x17FA66` agrees with the class (all but 2 of 293).
  So a pad leaves kicks below level 4 out (`from: 4`); `0x55` and `0x65`,
  a wheel on a kerb or off the road, stay: 19% of the play-through's
  frames and 18% of that race's rumble.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/lemans24.txt`, in the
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
from power-on, the play-through keys from a kept file set to NO LINK.

- *Confirmed (by running it):* the **gate** is the time left
  `0x17fd70:l`, a float, above 0 (0 before the race, a little under 0
  after time up): 0 at all 200 samples of a 20,000-frame run with no
  input.
- *Confirmed:* **speed** `0x1ad5da:w`, the HUD's km/h (36, 17, 115, 1,
  18, 37 at frames 5500 to 10000; a copy at `0x1b5ac6`); MAX 210 from the
  top seen (206, the wheel left alone from the start), likely low.
- *Confirmed:* **gear** `0x1ad5e0:w`, counted from 0 (the HUD's AT 1 is
  0), against the HUD at the same frames; 0 to 3 seen.
- *Confirmed:* **time left**, the float above, 120.0 at the start.
- *Confirmed:* **place** `0x17fe60:l`, 1 first, in a field of 40 (HUD
  20th/40), rising as cars pass the stalled car: 20th, 21st, 22nd (and to
  24th with the clock held); `event.overtaken` from it.
- *Confirmed (OUTPUT TEST, three services from EXIT, test; each line is
  lit while test is held on it):* START `0x04`, VIEW1 `0x08`, VIEW2
  `0x10`, VIEW3 `0x20`, VIEW4 `0x40`, LEADER `0x80`. VIEW3 is lit
  through the race; START blinks at the title after the race with a
  credit left.
- *Confirmed (2026-12-29, against the HUD):* the **revs** `0x1ad5dc:w`,
  between the speed and the gear: the rev counter is the band of segments
  over the speed (white, yellow, red), which lights from about 4,400, about
  240 revs a segment. 5,779, 9,990, 3,772, 6,639, 7,816, 74, 7,585 and 4,924
  at frames 5,340 to 5,900 of the play-through with 6, 23 (into the red), 0,
  9, 16, 0, 13 and 2 segments; found by searching for the words that moved
  as the band did (the float `0x17f224` follows it too). `game.rpm` is 0 to
  10,000, the top seen (9,990) rounded up.
- *Not found:* the lap (no lap finished in the blind runs).

## Wide views: the HUD

With the HUD at the edges (docs/hw/model3.md, "Wider pictures"):
the race's HUD goes by `romset`'s `WIDE_HUDS` (3D HUD in views of layer
3; the race is a picture with at least three models in views of layer
3, its views all being as wide as the screen).

How it was checked (2026-12-30, by running it): the game's scripted
play-through (`make m3-playthrough`, `tools/m3-playthrough.sh`) with
`m3-boot ... --frames-wide 83,186,413 --gpu-hud edges`, which draws each
picture also at 16:9, 21:9 and 32:9 with the HUD at the edges, every 30
triggers from boot to the attract mode after the game over, every
picture looked at; and runs of consecutive frames (`--frames-from F
--frames-most N`) at the race's start and end.

*Confirmed:*

- In the race (frames 5,290 to 11,229) `Course Record` / `Lap Time` go to
  the left edge, `Total Position` and the course map (3D) to the right,
  the speedometer to the bottom right; the hours dial and `TIME LEFT`
  stay in the middle, as do the countdown, `GO!` and `逆走!`. The same at
  all three widths.
- Not the race, centred: the attract mode (its `LIVE` race included),
  `SELECT COURSE`, `SELECT CAR`, `SELECT TRANSMISSION`, `CONTINUE?`,
  `RESULT`, `YOUR RANK`, `GAME OVER`, the title.

- Consecutive frames: the race's start (5,288 to 5,304, the HUD
  coming on at the edges) and 136 frames from 11,240 (every 2): nothing
  moves between thirds.

*Not checked:* the frames where the race ends (its time running out,
one by one), a whole 24-hour race, the sprint courses, link play.
`CONTINUE?`'s ticker has a one-colour line carried on beside it at the
left at 16:9; that is the 2D layers' widening, with the HUD in the
middle too (not the HUD's).

## Unconfirmed

- The link board, and so `SLAVE` and `MASTER`: nothing. From its code
  (2026-12-20): it writes `0xDEB0_0BED` to `0xC000_0000` and reads it
  back (`0xF9028`, *run*) before it uploads the board's program; its
  `CHECKING NETWORK` loop (`0xF8C68`) reads the status at
  `0xC001_0114` (`0xE000` initialising, `0xEEEE` a fault, `0xC000` no
  carrier, else the count of nodes and its own number), and the model's
  0 keeps it there (docs/model3-link.md). *Since confirmed* for MASTER
  and SLAVE (above); its SATELLITE (in the code, not the menu) was not
  tried.
- The pictures were looked at as sheets only: the menus, the pits and
  the first stretch of the course look right. A whole lap, the end of
  a race and the manual box were not tried.
- The drive board's errors (`ENCODER ERROR`, `DRIVE BOARD ERROR`) were
  not seen; `SET CENTER OF STEER` says ERROR with the model's answer
  ("Drive board", above), and a race goes on without one.

## Cabinet settings

*Confirmed (by running it, 2026-12-28):* its own record: "3MESAG", id
`19 A3 5F 01` at `0x08`, a CRC-16 of its words `0x0C`-`0x43` at `0x06`
from `0x5A81` (the start every image the game wrote fits, and the game
takes records sealed so; its code not read: *unconfirmed* as its own
start value), no copy and no image in the backup memory; `0x44`-`0x7F`
are not the record's. GAME DIFFICULTY `0x1E` (a bar of 16, the level in
the high nibble), ADVERTISE SOUND `0x21`, MOTOR DRIVE `0x26` (50%-100% as
0-5), DEFAULT TIME `0x2E` and CONTINUE TIME `0x34` (EASY 0 - HARDEST 3),
GOAL TIME `0x30` (SHORT 0 - LONGEST 3), SPECIAL CAR `0x2C` (McLAREN 0,
SKYLINE 1, FERRARI 2, PORSCHE 3, MAZDA 4, ZAUBER 5, NONE 6, named as the
menu names them), and COIN/CREDIT SETTING (#n as n - 1 at `0x16`, with
the MANUAL SETTING counts the menu writes beside it; #27 FREE PLAY) and
CREDIT TO START and CONTINUE (`0x0E` and `0x11`, twice each at `0x10`
and `0x13`), measured through every value 2026-12-29 (docs/games/scud.md, "The coin pages of the Model 3 tables"). Left out: CABINET TYPE,
COMMUNICATION MODE, COUNTRY (shown, not
chosen). The table is `crates/romset/src/games/opsettings.rs`.
