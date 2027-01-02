# `eca`

## What's known about `eca`

Emergency Call Ambulance, on the later Model 3 board (an 8 MB program).
It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. All four sets play their cases from a coin (since
2026-12-15 also `eca`, `ecau` and `ecaj`, which before showed a
screen of random letters and stopped). Everything here comes from the
game's code, its own messages and runs on the model (2026-12-13 and
on).

- Its zip holds two programs: `epr-22903` to `22906` and, for sockets
  17 to 20 again, `epr-22895` to `22898`. `ecau` has `22895` and
  `22898` of its own and `ecaj` `22891` and `22894`, and both lack the
  middle two. So the zip's second program is `ecau`'s, and `eca`'s own
  is the first; `ecau` and `ecaj` take `22896` and `22897`
  (`rom::CHOSEN`). `ecap`'s chips are named `qq.ic13` to `qq.ic21`;
  `qq.ic13` to `qq.ic20` are placed by those numbers (`rom::PLACED`),
  and it takes the rest from `eca` (`m3-boot ecap eca`), its sound
  program too (below).
  *Unconfirmed:* that this is how the sets are made up (a reading of
  the names, borne out only in that each runs).

- *Confirmed (from its code and by running it):* at start it checks a
  board of the cabinet's: `Checking Now. / Don't Touch This Cabinet.`
  The routine at `0x0002_4440` sends a byte through the port at
  `0xFE04_0010` and wants `0xCC` back at `0xFE04_000C` (`0xCD` to `0xCF`
  are "wait"); then the one at `0x0002_456C` sends `0xF0` to `0xFF`, one
  a frame, and wants each frame the byte it sent the frame before.
  Without them it prints `Can't Check Cabinet.` and `Cabinet Network
  Error !` and goes on 3,600 frames later. The cabinet's drive or
  motion board is not modelled. The model answers for it with a
  loopback (`inputs::Inputs::loopback`, only for the sets in
  `rom::LOOPBACK_SETS`): `0xCC`, or the last byte sent when that is
  `0xF0` or more. Then it prints `Cabinet Check OK. / Network Check OK.
  / Check All OK !` and goes on at once. What the board does past this
  check is unknown, and the stand-in answers nothing else.
- *Confirmed (from its code):* in its start-up and test menu it checks
  the block device at `0xFE18_0000` (`docs/hw/model3.md`, "A device
  that turns one block of words into another"). The routine at
  `0x0009_AE1C` writes `0x1234_FFFF` to the device's block memory and
  reads it back. It then gives the device 50 words with the number
  `0x4641` (`0x0009_AC98`) and compares the answer with 48 words it
  keeps. On either failure it fills layer 0 with random letters
  (`0x0009_AD60`, through its `printf`) and keeps a flag.
- *Confirmed (by running them, 2026-12-15):* that check now passes. The
  stand-in's memory reads back and it finds the text `eca` keeps
  (`m3-boot`: "the answer the game keeps at `0013ce3e`"), as it does
  for `oceanhun`, which uses the same number (`docs/hw/model3.md`, "The
  block device's text, kept without lengths"). With it `eca`, `ecau`
  and `ecaj` show no letters and no longer stop: each runs its title,
  attract mode, and from a coin chooses an ambulance and drives the
  first case to its end (`tools/m3-playthrough.sh eca`; "Play-through"
  below), 9,000 to 12,000 frames. The fault at `0x0003_6AA4` and
  `ecaj`'s jump to 0 went with the letters; that the failed check
  caused them is likely, not shown (`oceanhun`, failing the same
  check, writes random words over its RAM). `ecaj` is in
  Japanese (`救急車` over the title).
- *Confirmed (from their code and by running them, 2026-12-30):* the
  stand-in holds over a whole play-through and in every set. The check
  (`0x0009_AE1C`, the same address in `eca`, `ecau` and `ecaj`) is
  called from six places (start-up, the game's flow and the test menu)
  and keeps its result in the word at `0x001F_0460` (1: failed). A
  12,000-frame play-through from power-on to the attract mode after a
  game gave the device the same 50 words (number `0x4641`) 10 times in
  `eca` and 9 times in `ecau` and `ecaj` (`m3-boot --blocks`), and the
  word read 0 at every sample (each 500 or 1,000 frames, `make
  m3-ram-show`), with no letters in any picture. `ecap` gave the device
  nothing in its 12,000 frames. What the real device answers is still
  not known; the stand-in gives back the text the game keeps.
- *Confirmed (by running it):* `ecap` makes no call to the block
  device. From a blank EEPROM it shows the check, its title and a clean
  attract mode, and from two coins and start: `Please Select An
  Ambulance`, `1st CASE / TRAFFIC ACCIDENT`, a briefing with its
  subtitles, `Go! "Hurry to the Hospital!"`, and the drive through
  Chicago (frames 4,400 to 9,000): `HEALTH` from 98 down as the
  ambulance is driven, the patient's window (`Condition stable`,
  `Losing consciousness`), turns called (`Next turn right.`), the
  distance to the hospital, a hit (`DAMAGE`), and the ambulance stuck
  against a yellow stall with health 4 and `CAUTION`. Nothing stopped
  in 9,000 frames.

```
make m3-boot SET=ecap PARENTS=eca M3_STEPS=25000020000 M3_ARGS="--ppc-jit --dials 80,00,00 --keys 3000:coin1*4,3100:coin1*4,3300:start1*4,3600:start1*4,3900:start1*4,4200:start1*4,4500:dial1=ff,4500:start1*4,4800:start1*4,6000:dial0=40,6100:dial0=80 --frames out/scratch/ecap --frames-from 3200 --frames-every 300"
```

- *From its code (2026-12-20; the menus not walked):* its link settings are NETWORK ID# 1 to 4 and MASTER, SLAVE or LIVE: up to four linked cabinets. The `scud` library's board check runs at start (*run*); the board's program is in its program ROM at `0xFFE0_0000`. The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* no link setting in its menus: GAME ASSIGNMENTS is seven services down from EXIT, and neither it nor the export page (difficulty, advertise, mile or meter, game over colour, line and sound, siren, steering, gear lever, tournament) has one. With the network board modelled (`m3-boot --net-board`) it runs as before.
- *Confirmed (by running them, 2026-12-30):* the cabinet settings walk ("Cabinet settings") found every byte its pages write, and none is a link setting: so no link play for it. Its `CHECKING NETWORK (MASTER)`, `(SLAVE)` and `(LIVE)` texts are the `scud` library's, unreached.
- *Confirmed (by running them, 2026-12-30):* the start-up cover lifts at its first picture: the title at frame 555 in `eca` and `ecau` (`ecaj`'s warning notice at the same frame), 375 in `ecap`; the board check's text from frame 165 and the stray polygons at 120 are not one (`romset::games::first_picture`, pictures every 15 frames, a new cabinet, no input).

## Sound

- *Confirmed (by the chip and by running it):* `ecap` was silent. Its
  `qq.ic21`, which was taken for the sound board's program (socket
  21), is no 68000 program: its first words, the reset vectors, are
  `0x9045_D642` and `0xCF40_CEB7` where every set's program has
  `0x0000_2000` and `0x0060_0120`, and its bytes look like noise. The
  sound board ran from nowhere: no note keyed on in 200 s. `eca`'s
  program (`epr-22886.21`) given the same run's 386,627 bytes of
  commands keys on 7,289 notes, at -29 to -32 dBFS a 15 s stretch, the
  loudest point 7,138 of 32,767, nothing clipped. So `ecap` now takes
  its sound program from `eca` (`qq.ic21` is no longer placed;
  2026-12-15). What `qq.ic21` holds is not known. *Not listened to.*
- `eca`'s own play-through (one coin, a case; below) gives -28 to -33
  dBFS, the loudest point 7,470.

## Controls

From `eca`'s INPUT TEST (`PRESS SERVICE+TEST BUTTON TO EXIT`), each
switch held in turn:

| Control | What it is |
|---|---|
| `c0` to `c3` | Each lights `VIEW CHANGE` |
| `c4`, `c5` | `SHIFT UP`, `SHIFT DOWN` (GEAR LEVER UP/DOWN) |
| `c4`+`c6`, `c5`+`c6`, `c4`, `c5` | Gears 1 to 4 (GEAR LEVER 4-SPEED); none, or `c6` or `c7` alone, is neutral |
| Dials 0, 1, 2 | `STEERING`, `GAS`, `BRAKE` |

- *Confirmed (by running it, 2026-12-30):* the INPUT TEST shows the
  three dials as they are, in hex: `80`, `00`, `00` at rest, `C0`, `A0`,
  `60` and `40`, `FF`, `FF` as they were set (an earlier note here, that
  it shows `00` whatever the dials are, was wrong). There is no siren
  button: the siren is the game's (SIREN VOLUME is a setting).
- *Confirmed (by running it, 2026-12-31):* GEAR LEVER (a setting) is
  UP/DOWN or 4-SPEED. With 4-SPEED the INPUT TEST's `SHIFT` row reads an
  H gate's places on `daytona2`'s switches: `c4`+`c6` 1, `c5`+`c6` 2,
  `c4` 3, `c5` 4, and NEUTRAL with none held, `c6` or `c7` alone (`c4`+`c7`
  3, `c5`+`c7` 4). So the 3rd and 4th places are SHIFT UP's and SHIFT
  DOWN's switches. In a case, with 4-SPEED set in the test menu and
  `4-SPEED MANUAL TRANSMISSION` (MT) chosen by the wheel at `Please
  Select An Ambulance`, holding each place in turn put the HUD's gear at
  `MT 1`, `2`, `3`, `4` and `N` when let go, and the gear word
  `0x2AC770` at 1 to 4 and `0x3E8` for neutral (`m3-ram show`, the
  play-through's keys after the menu's change). The player has Gear 1
  to 4 and Neutral for it since 2026-12-31 (`romset`'s `H_GATE`: the
  places alone, the shift buttons staying buttons the game reads as
  pressed), with no key or pad button, as `daytona2`'s: a wheel's
  shifter is bound to them (its kind's profile), the Controls page binds
  them to anything else, and "Between gears" (a real gate) applies.
  Looked at in `eca` only; `ecau`, `ecaj` and `ecap` have the same line
  and are given the same controls (*unconfirmed* in them).
- *Confirmed (from its code and by running it, 2026-12-30):* the game
  reads the eight dials each frame and scales the first three through a
  calibration it keeps (`eca` `0x000A_F10C` and on; `ecap` the same code
  at `0x000A_4C7C`, its bytes two lower): the wheel is 0 (full left) at
  or below its MIN, 255 (full right) at or above its MAX, and 128 at its
  NEUTRAL; a pedal is 0 at or below its MIN and 255 at or above its MAX.
  A new cabinet's calibration is MIN `0x40`, MAX `0xC0`, NEUTRAL `0x80`
  for the wheel and MIN `0x40`, MAX `0xC0` for both pedals, in all four
  sets. The test menu's VOLUME ADJUSTMENTS page (nine services from
  EXIT, test) is where an operator sets them, by moving each and EXIT
  WITH SAVE. So the player's ranges for this game are those
  (`model3::controls`, 2026-12-30): the wheel `0x40` either side of
  `0x80`, the pedals `0x40` let go and `0xC0` down, and a pad's stick
  or trigger uses its whole travel; until then a stick reached full lock
  at half its travel and a trigger's first and last quarters did
  nothing. Keyboard and pad defaults are the shared racers' (arrows to
  steer, the gas and brake keys and triggers, a view key and the shift
  keys, as `lemans24`'s). *Not yet checked by hand* with a pad or a
  wheel.

## Play-through

`make m3-playthrough SET=eca` (and `SET=ecap`; `tools/m3-playthrough.sh`),
2026-12-15: a coin (`ecap` two), start through the choices, the gas held
from frame 4,500 and the wheel swung on a timetable; 12,000 frames with
`--ppc-jit`, a picture every 60 triggers. *Confirmed (by running them;
every picture looked at):*

| Frames (`eca`) | What is on the screen |
|---|---|
| 0-2,944 | Black, the title, the attract mode's drive |
| 3,300 | `Please Select An Ambulance` |
| 3,596 | The case's film (`Trailer truck vs. car, accident on Cermak Street`) |
| 4,251-8,209 | The drive: health from 99 down, the patient's window, walls hit, `DAMAGE`, health 6 |
| 8,867 | `1st CASE`, the route and `TOTAL 0pts` |
| 9,526-10,186 | `BEST OFFICERS` |
| 10,842-11,498 | The attract mode again |

`ecap` the same, to `1st CASE` and the attract mode with its
`CREDIT(S) 0/2`. *Confirmed (by running them again, 2026-12-30, every
picture looked at on contact sheets):* all four the whole 12,000 frames
with the same keys, each to its case's end, its score, `BEST OFFICERS`
(`ecap` has none: its attract mode's how-to-play instead) and back to
the attract mode; `ecau` and `ecap` show a `Parental Advisory Warning`
page in theirs, `ecaj` a Japanese warning notice at start-up. Nothing
wrong seen.

- Pictures: nothing wrong seen.
- Sound: `eca` -28 to -33 dBFS a 15 s stretch after the start-up, the
  loudest point 7,470; `ecap` -29 to -32 with `eca`'s sound program
  ("Sound"); nothing clipped, no jumps (2026-12-15). *Not listened to.*
- Speed (`tools/hidden-play 150`, `--stats`, the script's keys,
  2026-12-15): 1.00 of the board's speed in the player, 150 s unseen
  (`eca` 2.1 ms of the board model a frame, 3 frames over a frame's
  time, the longest 24 ms; `ecap` 2.5 ms, 5, 24 ms, its sound board
  now 1.8 ms a frame where it was 0.2), the sound dry once, at 1.7 s.
  Run again 2026-12-30 on a machine shared with other work (load 16 to
  30 on 20 threads): 0.99 of the speed over 160 s, 4.3 ms a frame and
  235 frames over a frame's time, the sound dry 13 times; `make m3-hitch
  SET=eca FRAMES=6000` gave 40 to 240 frames over in every way (first
  session or later, with the scout or without), the same state hash in
  all, so the load and not the game or the scout is what those runs
  measured. To measure again on a quiet machine.
- Run-ahead (`make m3-run-ahead SET=eca`, and `SET=ecap`, 2026-12-30):
  1,480 frames compared with a plain run 2 frames on, 0 differ, through
  the choice of ambulance and the case's start.
- So by script all four are at the ready titles' bar.

### A case driven to the hospital

*Confirmed (by running it, 2026-12-30):* `make m3-eca-case`
(`tools/m3-eca-case.sh`, its keys `tools/m3-eca-case.keys`) drives
`eca`'s first case from a coin to the hospital: the distance word falls
from 2,498 m soon after GO! (frame 4,300) to 0 by frame 9,400, `Arrival!`, the patient carried
in, `1st CASE` and its points counted up; with start pressed through the
count, the second case's film (`County Center`, a policeman shot) and
its drive (`Officer Edward's losing blood fast.`, `Turn left here!`)
follow. The route: up the expressway, right at `Turn right here!`, left
at `Turn left here!`, left at the junction by the `CHICAGO FOODS
FESTIVAL` sign, along the lake, through the park and left on to the road
past it, right at the T-junction, and on into the city. The wheel was
steered by hand from pictures to frame 7,060, then each 60 frames by
whichever of seven positions left the ambulance nearest the hospital 60
frames on (the game's own distance word, `0x3B44C8`). The gas, the brake
(slowing for the junction) and the wheel both ways all did what the
pictures and the distance asked. The script holds the hold-health cheat:
without it the same keys reach 391 m from the hospital with the patient
at 8 on the HUD at frame 8,700, and lose the patient. *Not done:* a
case completed without the cheat (a better route, or hand play).

## Cabinet settings

*Confirmed (by running them, 2026-12-30):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"). Each GAME ASSIGNMENTS and COIN
ASSIGNMENTS line was changed, saved by the test menu's own EXIT, and
diffed in the kept file's `eeprom` section (16-bit words, low byte
first). A save writes the line's byte and its copy at `+0x3A`, the
CRC-16/XMODEM of the words `0x0C`-`0x45` at `0x06`, adds 1 to the save
counter at `0x0C`, and writes the backup memory's image from `0x1E020`
(a word every 4 bytes); a save that changes nothing writes nothing. The
id at `0x08` is `11 A1 30 06` for `eca`, `ecau` and `ecaj` and `11 A1 4E
06` for `ecap`. `0x19` holds the program's own region (EXPORT VERSION
3, U.S.A. 2, JAPAN 1), not a line of the page. `ecau`'s new cabinet
starts at MILE; otherwise the three sets' lines write the same bytes.
The Cabinet page's tables are `crates/romset/src/games/opsettings.rs`,
checked by `make m3-operator-settings-test`.

| Line | Choices (stored) | Byte | In the table |
|---|---|---|---|
| DIFFICULTY | VERY EASY 0, EASY 1, NORMAL 2, HARD 3, VERY HARD 4 | `0x28` | yes |
| ADVERTISE SOUND | OFF 0, ON 1 | `0x20` | yes |
| MILE/METER | METER 0, MILE 1 | `0x27` | yes |
| GAME OVER COLOR | BLACK 0, BLUE 1, GREEN 2, CYAN 3, RED 4, PURPLE 5, YELLOW 6, WHITE 7 | `0x22` | yes |
| GAME OVER LINE | OFF 0, ON 1 | `0x25` | yes |
| GAME OVER SOUND | OFF 0, ON 1 | `0x24` | yes |
| SIREN VOLUME | 1-8, shown as MIN, then 1-7 (a new cabinet's 8, shown 7) | `0x26` | yes |
| STEERING REACTION | OFF 0, then 1-7 (a new cabinet's 4) | `0x29` | yes |
| GEAR LEVER | UP/DOWN 0, 4-SPEED 1 | `0x23` | yes (since 2026-12-31: 4-SPEED is played with Gear 1 to 4 and Neutral, "Controls") |
| TOURNAMENT MODE | OFF 0, ON 1 | `0x2F` | yes |
| COIN/CREDIT SETTING | #1-#27 as 1-`0x1B`, #27 FREE PLAY | `0x16` | yes, Coins |

- TOURNAMENT MODE ON adds START, END (month, day, year 1999-2098,
  hour) and DURATION lines, which stay the test menu's. Saving ON
  resets the rankings in the backup memory; a record with only `0x2F`
  set to 1 is taken, and the game resets the rankings at its next
  start, as the menu does.
- The coin page is COIN CHUTE #1 and #2 for each setting, then MANUAL
  SETTING, with no credit-to-start line. All 27 were walked: the
  standard list (docs/games/scud.md, "The coin pages of the Model 3
  tables") with `harley`'s bytes, the number at `0x16` and the counts at
  `0x12`, `0x14`, `0x15`, `0x17`.
- Not written by any page: `0x38`-`0x3F` (`C0 80 C0 40 C0 40 00 40` in
  a new cabinet), the wheel's and pedals' calibration ("Controls"; in
  RAM `0x1E0148`-`0x1E014E`), which VOLUME ADJUSTMENTS sets. Left alone.
- `ecap` has its own page: ADVERTISE SOUND, GEAR LEVER, GAME OVER
  COLOR, LINE and SOUND, MILE/METER, SIREN VOLUME (shown as stored, 1-8),
  four STAGE TIME RATE lines and TOURNAMENT MODE (`0x2D`); no DIFFICULTY
  or STEERING REACTION. Its shared lines use `eca`'s bytes. STAGE TIME
  RATE 1st to 4th are `0x29`, `0x28`, `0x2B`, `0x2A` (97, 70, 75, 96
  "/99" in a new cabinet, +1 a press), left out: their range is not
  known (the first went past 99 to 100). Its new cabinet holds #12 with
  #6's counts, as `harley`'s, and its 27 settings write the standard
  list's bytes (its coin labels not looked at).
- *Unconfirmed:* what GAME OVER COLOR, LINE and SOUND do in play, the
  siren's level and STEERING REACTION's effect in the player (it sets
  the drive board's force), and whether the game goes by the coin
  number or by the counts.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/eca.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). It has lamps only so far: a lamp's `REG` is
`0x14`, the lamps port (`make m3-ram-show`'s `0xf0040014:b`, the byte last
written to it). Found 2026-12-29, frames counted from power-on.

- *Confirmed (OUTPUT TEST, four services from EXIT, test; service moves to
  a line, test turns it ON and OFF):* START LAMP `0x04`, VIEW CHANGE LAMP
  `0x78` (four bits at once), PATROL LAMP `0x80`. `ecau`, `ecaj` and `ecap`
  (each with `eca` as parent) light the same bits for the same lines, so
  all four read the one table.
- *Confirmed (by running the play-through):* the start lamp is lit with a
  credit (from the coin at 3,000) and through the case; the patrol lamp is
  lit all through the case (from 4,270) and the view change lamp blinks
  through it (`0xFC` and `0x84` by turns). Bit 0 is the coin meter.
- The table has `lamp.start` and `lamp.view1` (mask `0x78`); PATROL LAMP has
  no name in the format and is left out.
- *Confirmed (by running the play-through, 2026-12-30; frames from
  power-on, each read against the HUD's pictures):* the HUD draws from one
  block from `0x2AC000`, which the game copies each frame from the last of
  three copies of its state, `0x1020` apart. The table has the gate
  `0x2AC0C8` (6 while a case is driven, frames 4,300 to 8,600; 0 in the
  attract mode, through a 20,000-frame run with no input, in the menus and
  after the patient is lost), the speed `0x2AC21C` (a float, about 21.6
  km/h a unit), the revs `0x2AC768` (a float; the scale to 6,000 is from
  the dial's marks, *unconfirmed*), the automatic's gear `0x2AC770` (1 to
  4; the manual gearbox not checked: two tries to choose MT by script came
  out AT) and the patient's health `0x2AC120` (about 58.7 a HUD point,
  5,751 = 98 at GO!, 0 when lost). `ecau` and `ecaj` read the same words
  at the same frames (`ecau`'s HUD shows feet and mph from them). `ecap`
  has its own program and its own table (`signals/model3/ecap.txt`), the
  same words `0x23160` on, checked against its HUD. The distance to the
  hospital (`0x3B44C8`, metres; feet in `ecau`; in the values file
  `values/model3/eca.txt`) has no signal: in the attract mode it holds
  other numbers. There is no clock on the HUD and no events (the health
  falls every frame, so a crash is not told from it).

## Cheats

*Confirmed (by running them, 2026-12-30):* **Patient's health never
falls** (`hold-health`, `crates/romset/src/games/pokes/model3/eca.txt`,
`ecap.txt`). The HUD's health word is written every frame from three
older copies of the game's state, so only a hold on the newest copy
sticks: `0x2AD140` in `eca`, `ecau` and `ecaj`, `0x2D02A0` in `ecap`.
Held from power-on, the attract mode and menus look as they do without
it, the HUD's health stays put through crashes, and the case is still
being driven past the plain run's lost patient (frame 8,700): `eca`
1,588 m from the hospital at frame 12,000, `ecap` 4,850 ft at 11,500.
It holds `0x1000` (4,096: 70 on the first case's HUD, 69 on `ecap`'s),
not the first case's start (5,751, 98): a value above a case's own
starting health, held into it, leaves that case's picture white with
its HUD stopped. The second case starts at 4,440 (99 on its HUD); with
`0x1677` held from the first case's arrival its drive never showed, and
with `0x1000` it plays (91 on the HUD). Later cases were not reached, so
one that starts under `0x1000` may do the same (*unconfirmed*). `make
m3-run-ahead SET=eca CHEATS=hold-health`: 0 frames differ. Not found: a
clock (the HUD has none).

## Wide views: the HUD

*Left in the middle (2026-12-31):* `eca` is drawn as a racer: its
patient's window (layer 2, a view at 333,16), the heart monitor and the
speedometer's needle (layer 3) are 3D gauges in views of their own; a
drive has models in layers 1, 2 and 3 (the attract mode's drives none
in 3, the case films none in 2). With the HUD at the edges from layer 2,
the health goes to the top left edge, the distance to the bottom left,
the speedometer to the bottom right and the monitor and patient's window,
one element, stay in the middle. But when the patient is lost the game
cuts to a red-on-black copy of the HUD in 2D over a black page (8,420 to
8,480, every 4th picture from 8,380), one element over the whole screen:
the health and distance move back to the middle in one picture (8,380 at
the edges, 8,420 in the middle).

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9, every 4th picture from 8,380 to 8,560.

## Unconfirmed

- The drive board beyond its start-up check. *Confirmed (by running
  the play-through, 2026-12-19):* it sends a byte a frame in
  `srally2`'s protocol (docs/force-feedback.md, section 11.1): the
  check's `0xF0`-`0xFF`, `0xC1`, `0xC7`, `0xC4`, and in the drive
  `0x01`-`0x3F` (left) and `0x41`-`0x7F` (right), the wheel held left
  giving `0x4N`. Its test menu has no steering test (2026-12-19: its
  rows are memory, boundary scan, input, output, sound, C.R.T. and the
  settings; it sends `0xC1` throughout). All four versions
  are wired (2026-12-19): `ecau` and `ecaj` send the same byte as `eca` on
  every frame from the coin on; `ecap` sends `0x90` in place of a byte that
  would repeat the last one, read as no change. *Unconfirmed:* what the
  real board does with `0x90`.
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): its own force as it is, while `0x2AC0C8` is 6.
  *Confirmed (by running it with a random wheel):* it goes against the wheel, 17 of 63 on average half way out. No real
  wheel has played it.
- Pad rumble is from the RAM, not from that force (2027-01-02;
  docs/force-feedback.md, "Rumble from the games' RAM"). *Confirmed (by
  running it, two drives, every frame traced):* `0x2AC150` is a float, the
  size of a blow to the ambulance for the 2 or 3 frames it lasts and 0
  otherwise: to 0.2 a scrape that takes nothing off the speed, 0.5 to 1
  about 10 to 30 km/h, 2.8 at 50. Felt only while the gate (`0x2AC0C8`) is
  6. The health falls by itself, so it is not used. *Unconfirmed:* `ecap`'s
  (`0x2CF2B0`, from its block's shift).
- The siren (`SIREN VOLUME` is a setting).
- What the device's answer is: not in the game's code, and not
  modelled.
- `ecap`'s pictures were looked at as sheets only.
