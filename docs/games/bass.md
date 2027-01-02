# `bass`

## What's known about `bass`

Sega Bass Fishing, on the first Model 3 board: `bass`, and `getbass`
(Get Bass, the Japanese release) and `bassdx` (Sega Bass Fishing
Deluxe), each run with `bass` named after it for the chips it lacks.
They run on the board model (`docs/hw/model3.md`) through `remodel
m3-boot` and the player; nothing has been played by hand. Everything
here is from the games' code and from runs on the model.

- *Confirmed (by running it):* `bass` runs as it is: the warning, the
  SEGA logo over water, and an attract mode by a lake under `INSERT
  COIN(S)`, 3,000 frames without a stop. From a coin and start it
  plays: its title, `AREA 1 CAPE` with the weight to catch, a cast,
  the lure in the water, a bass that bites (`Fish!!`) and the fight
  with the line's tension gauge, under a count down from 1'25".

```
make m3-boot SET=bass M3_STEPS=9500008000 M3_ARGS="--dials 80,80,0,0,80,80 --keys 2000:coin1*4,2100:start1*4,2200:c0*8,2230:c1*4,2260:c0*8,2290:c1*4 --frames out/scratch/bass --frames-from 2050 --frames-every 700 --frames-most 8"
```

- *By the data and the picture (2027-01-02):* the bright band across the
  water, level with the distance, was the sky of the 2D layer behind,
  seen where the scene has no polygon. The game covers it with the first
  view's backdrop (`docs/hw/model3.md`, "A view's backdrop"), which now
  goes over that layer. Wide, the area select (a yellow page that ends
  with the screen, its left side not plain and its right side plain) has
  black on both sides; before, only on the left. *Known:* at 21:9 the
  corners of the SEGA page's water are white, where its polygons end.
- *Confirmed (by its INPUT TEST, service pressed four times):* CAST is
  bit 0 of the first player's byte (`c`) and SELECT bit 1; ROD X is
  dial 1, ROD Y dial 0, REEL SPEED dial 3, STICK X dial 5 and STICK Y
  dial 4 (each dial set apart, `--dials 10,20,30,40,50,60`, and the
  test's rows read: 2026-12-14; dial 2 is none of them; this page said
  0 to 4 in the test's order before). These are its controls (`crates/model3/src/controls.rs`,
  for `getbass` and `bassdx` too, but for CAST and SELECT, below).
- *Confirmed (by `getbass`'s INPUT TEST and its code, 2026-12-30):* in
  `getbass` and `bassdx` CAST and SELECT are bits 4 and 5 of the first
  player's byte, read high when pressed (the test shows them ON with the
  bits high; the game reads the port without inverting it, from
  `0x0004_A860`). Their own I/O board's other inputs are there too: LINE
  SENSOR UP, DOWN, RIGHT and LEFT, SWING MECHA LIMIT RIGHT and LEFT, PULL
  MECHA LIMIT NEAR and FAR and VIBE MECHA SENSOR, each a bit of the first
  or the cabinet's byte. Read low at rest, as before, the game saw CAST
  held all the time and never took a press: the blind script never got
  past the lure's choice. The board model reads those two bits inverted
  for these sets (`inputs::ROD_HIGH`).
- *Confirmed (by the games' code and by running them, 2026-12-30): the
  controls' ranges* are a new cabinet's calibration, in the settings
  record (VOLUME SETTING; `bass` and `bassdx` from `0x0011_0126`,
  `getbass` from `0x0011_0122`, the same bytes in all three): ROD Y
  (pull) `0x7A`-`0xB1`-`0xE8`, ROD X (swing) `0x0C`-`0x52`-`0x98`, the
  reel `0x06`-`0x75`-`0xE4`, then `0x00`-`0x80`-`0xFF`, `0x22`-`0x85`-`0xDF`
  and `0x2A`-`0x7D`-`0xDE` (the stick's dials and a third, by the code).
  The rod high on dial 0 is up (the game says "lower the rod" there), low
  on dial 1 is right (its "rod to the right" eases there). A pull outside
  its range is taken as all the way down (`bass`, `0x0004_D954`). The
  reel's speed is 5/8 of how far dial 3 is past its neutral, every ten
  frames (`0x0000_E894` in `bass`, `0x0004_B2B0` in `getbass`): the
  neutral is `0x75` in `bass` and `0x80` in `getbass` and `bassdx`
  (another byte of the record, `0x0011_012C` and `0x0011_0130`); below it
  the reel turns backwards and the game says so (`リールが逆巻き!!`).
  The controls were centred on `0x80` with the reel at 0 at rest: the
  reel always turned backwards and the rod was out of its range, so no
  bass was ever landed. Now each rests where the calibration puts it
  (`crates/model3/src/controls.rs`), the reel held is a pace of 39 (by
  script, `bass` hooked and landed bass at 31 and 39, a bite at 22 was
  missed unless the rod was raised sharply as it bit, and at 46 and over
  none bit in eight casts each), and up on the arrows or the stick raises
  the rod.
- In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse
  and gamepad"): the arrows the rod (up raises it: raise it sharply as a
  bass bites to set the hook), W A S D the panel's stick, Space reels,
  X casts, Z selects; on a pad the left stick the rod, the right stick
  the panel's stick, RT reels (how far: how fast), A casts, B selects.
  *Not yet checked:* nobody has played them by hand; which way the
  panel's stick is up is unconfirmed (kept as it was).
- *Confirmed (by its code and by running it):* `getbass` and `bassdx`
  check an I/O board of their own at start-up (`NOW CHECKING`, code
  from `0x0001_06C4`), which `bass` does not. The game sends a byte
  to the port at `0xF004_0010` and wants a pattern back on the first
  player's port and the top four bits of the cabinet's, from a table
  of 30 entries at `0x0009_2008`: `0xF0` to `0xFE` light one bit each,
  0 to 7 and back down, `0x0F` to `0xEF` the same the other way round,
  and `0xFF` none. Without it they stop at `IO BOARD ERROR`. The board
  model gives that pattern for those bytes in these two sets
  (`rom::IO_LOOP_SETS`, `inputs::looped`): what the board is, and
  what it does with the game's other bytes, is not known.
- *Confirmed (by its code and by running it):* past the check,
  `getbass` says `NET WORK OK` and then `MACHINE INITIALIZE`: 0x78
  frames after its start it sends `0xC0` to the I/O board (code at
  `0x0001_09E8`, the message at `0x0009_99B8`), and from 0x12B frames
  on it waits for bit 4 of the cabinet's byte (the start button's) to
  read held (`0x0001_0A58`, through RAM at `0x0013_2410`) before it
  prints `[ COMPLETE ]` and goes on. The next bytes it sends are `0xD0`,
  `0xF0`, `0xC1`, `0xD0`, ... (a trace of the port, 7,000 frames), so
  `0xC0` is the last byte sent for as long as it waits. The board
  model's I/O board stand-in now reads that bit low while `0xC0` is
  the last byte sent (`inputs::MACHINE_INITIALIZE`, for
  `rom::IO_LOOP_SETS` only), and both sets go on without start held
  (2026-12-15); before, start had to be held through the wait. What
  the real board does there (the rod's motor, at a guess) and how long
  it takes is not known. Then its Japanese warning, the SEGA logo over
  water and its attract mode by a lake house under `INSERT COIN(S)`.
  `bassdx` does the same, to the same attract mode.

```
make m3-boot SET=getbass PARENTS=bass M3_STEPS=7000005600 M3_ARGS="--frames out/scratch/getbass --frames-from 900 --frames-every 150 --frames-most 24"
```

## Play-through

`make m3-playthrough SET=bass` (also `getbass`, `bassdx`;
`tools/m3-playthrough.sh`), 2026-12-30: a coin and start (`bassdx` two
coins), CAST to choose, then a cast every 500 frames and the reel turned
at a pace bass take until the next (held in `bass` and `getbass`, 40
frames in each 60 in `bassdx`), the rod and the stick at rest where the
calibration puts them, 12,000 frames with `--ppc-jit`, a picture every
60 triggers. *Confirmed (by running it; every fourth picture looked
at):* each lands bass.

| Set | What happens |
|---|---|
| `bass` | Warning (345), the SEGA logo over water, the attract mode by the lake, its title, the area and the lure's choice; at the lodge a bass bites at 1'14" (`Fish!!`, `HIT BONUS`), is reeled to the boat and landed, `MEDIUM 860 g`, `TIME BONUS`; a second at 0'58", landed, 2,450 g in all; a third hooked and lost; 0'00", `CONTINUE ?`, `GAME OVER`, `BIG BASS RANKING`, the attract mode again |
| `getbass` | Its I/O board's checks and `MACHINE INITIALIZE`, warning (1,350), title, area, lure; a bass hooked at 1'52", the line near breaking (`ラインが切れそう!!`) and eased, landed, `BIG ONE! 2,350 g`, `RANK IN!!`; more casts to 0'00", `TIME IS UP !!`, `CONTINUE ?` |
| `bassdx` | As `getbass` to the lure; a bass landed at 1'22" (`MEDIUM 900 g`), a second at 0'45" (`MEDIUM 1,860 g`, `RANK IN!!`), 2,760 g; casts to the end of the run. Reeled without the pauses, its bass broke the line (`LINE BREAK!! 1,950 g`) or got away (`LOST 1,890 g`); with pauses in `bass` they got away on the slack line (`LOST 860 g`) |

Before (2026-12-15), with the controls centred on `0x80`, the reel
turned backwards and no bass was landed in any set.

So a game runs from a coin to its end and back to the attract mode.

- Pictures: nothing wrong seen (the lavender trees are the game's own
  haze: below).
- Sound: -34 to -37 dBFS a 15 s stretch after the start-up (-55 in
  the stretch with `GAME OVER`), the loudest point 6,235, nothing
  clipped, no jumps. *Not listened to.*
- Speed: 1.00 of the board's speed, 2.7 ms a frame (2026-12-14,
  `docs/hw/model3.md`, "How fast each set plays"); `getbass` in the player, 150 s unseen
  from blank with nothing held but a coin, start and casts: 1.00, 2.2
  ms a frame, 5 frames over a frame's time (the longest 29 ms), the
  sound board 2.0 ms a frame, dry twice, into its lure's choice
  (2026-12-15).
- `getbass` and `bassdx` from blank, with nothing held: through
  `MACHINE INITIALIZE`, the warning and the attract mode to a coin, the
  area and the lure's choice, 6,000 frames (2026-12-15).
- Run-ahead (`make m3-run-ahead SET=...`, one frame ahead, 1,500 frames
  from 3,200 of the script): 0 frames differ in each of the three sets
  (2026-12-30).
- Long frames (`make m3-hitch SET=bass`, one run each way): a first
  session 1 frame over a frame's time (20.6 ms), none with the JIT's
  scout or in a later session (2026-12-30).
- The start-up cover waits for the first picture
  (`games/first_picture.rs`): the warning at frame 345 in `bass`, 1,350
  in `getbass` and `bassdx` (after their I/O board's checks and
  `MACHINE INITIALIZE`, some 23.5 seconds). Until 2026-12-31 the cover
  gave up at its 20 seconds and lifted on `MACHINE INITIALIZE`'s last
  seconds; now a game whose first picture comes past
  20 seconds is covered until that picture's time and 5 seconds more at
  most (`play::starting::limit`, both boards' one rule, from the same
  frame), so these two lift at their warning notice.
  The launcher's live preview starts at frame 2,880 (`bass`'s attract
  mode by the lake; the versions take their title's frame, where
  `getbass` and `bassdx` are some 1,000 frames behind, at the SEGA logo).
- Link play: none. Its test menu has no link setting (the cabinet's
  were all walked, "Cabinet settings"); what the `NET WORK OK` that
  `getbass` and `bassdx` print at start-up checks is unknown.
- So by script it is at the ready titles' bar, and it is a ready title
  since 2026-12-30.

## Rumble

The rod's motor, clutch and reel brake (docs/force-feedback.md, "9.3
The fishing rod"): `bass`'s clutch byte as a held level, `getbass`'s and
`bassdx`'s PULL_POWER as a held level and VIBE_LINE as pulses, so a pad
rumbles while a bass pulls on the line and stops when it is landed or
lost. *Confirmed (by the code and `m3-boot --ff-log` of the
play-through):* the bytes; *unconfirmed:* how it feels (no pad played),
what the rod's board does with each.

## Cabinet settings

*Confirmed (by running them, 2026-12-30):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"), id `19 A4 64 03` for `bass`,
`19 A4 61 03` for `getbass` and `19 A4 68 03` for `bassdx`, as the file
holds them. The test menu is the same in the three sets; GAME
ASSIGNMENTS is its ninth line, COIN ASSIGNMENTS its tenth. Each row was
found by changing it in the menu, leaving at EXIT (the game saves only a
change) and diffing the kept EEPROM; every save also moves the save
counter `0x0C` (and its copy) and the check at `0x06`.

| Byte | GAME ASSIGNMENTS line | Values | New cabinet |
|---|---|---|---|
| `0x1F` | GAME DIFFICULTY | VERY EASY 0, MEDIUM EASY 1, NORMAL 2, MEDIUM HARD 3, VERY HARD 4 | NORMAL (`getbass` MEDIUM HARD) |
| `0x23` | GAME TIME (`bass`, `bassdx`) | 0-17: 1M 0S to 3M 50S in steps of 10 s | 1M 30S (`bassdx` 2M 0S) |
| `0x22` | CONTINUE TIME (`bass`, `bassdx`) | the same list | 1M 20S |
| `0x21` | ADVERTISE SOUND | OFF 0, ON 1 | ON |
| `0x25` | TOURNAMENT MODE (`bass`, `bassdx`) | OFF 0, ON 1 | OFF |
| `0x19` | COUNTRY (shown below EXIT, not changed there) | JAPAN 0, USA 1, EXPORT 2, AUSTRALIA 3 | JAPAN |

- `getbass`'s page has GAME DIFFICULTY, GAME MODE and ADVERTISE SOUND
  only (no times, no tournament).
- COUNTRY: a record patched to USA boots with the game's text in English
  (the title, the warning, the lures' HOW TO USE screens) in all three
  sets, where JAPAN's is Japanese. EXPORT and AUSTRALIA were not booted:
  what they change is *unconfirmed*.
- GAME MODE NORMAL or EVENT: EVENT opens a page of its own (GAME MODE
  EVENT, a time of 1M 0S to 5M 0S in 30 s steps); the sequence used did
  not save a change, so the row is left to the test menu.
- The rod's, reel's and stick's VOLUME SETTING (the calibration) are
  `0x26`-`0x37` in `bass` and `bassdx` (earlier in `getbass`'s record):
  no row writes them.
- COIN ASSIGNMENTS (one coin chute): CREDIT TO START and CONTINUE, eleven
  pairs (1/1, 2/1, 3/1, 3/2, 4/1, 4/2, 4/3, 5/1, 5/2, 5/3, 5/4), start at
  `0x0E`, continue at `0x11`; a new `bass` or `getbass` cabinet is 1/1,
  `bassdx` 2/1. COIN/CREDIT SETTING has `oceanhun`'s fifteen (#1-#5, #11,
  #12, #15, #17, #18, #19, #21, #23, #25, #27) with the number at `0x16`
  and `harley`'s count bytes (`0x12`, `0x14`, `0x15`, `0x17`), walked
  through all fifteen; then MANUAL SETTING, left to the test menu.
- The tables are `crates/romset/src/games/opsettings.rs` (`BASS`,
  `GETBASS`, `BASSDX`); `make m3-operator-settings-test` boots each with
  its first row changed and every coin and credit choice.

## Cheats

*Confirmed (by running them, 2026-12-30):* **Time never runs out**
(`hold-clock`, `crates/romset/src/games/pokes/model3/bass.txt`,
`getbass.txt`, `bassdx.txt`). The fishing clock is two 32-bit words, the
minutes and then the seconds, set from GAME TIME when a game starts (the
routine that starts it reads that byte of the record) and counted down;
the cheat holds the seconds at 30, so the HUD stays at 1'30" or 1'29" in
`bass` (2'30" or 2'29" in `getbass` and `bassdx`, which start with more).

| Set | Minutes | Seconds (held) |
|---|---|---|
| `bass` | `0x13173C` | `0x131740` |
| `getbass` | `0x131D74` | `0x131D78` |
| `bassdx` | `0x1316FC` | `0x131700` |

On the play-through's keys the words follow the HUD (`bass`: 1 and 16,
then 1 and 15 at frames 4060 and 4120, the HUD's 1'16" and 1'15"). Held
from power-on, each set's attract mode is the same picture for picture,
and the fishing goes on past the plain run's end (`bass`: CONTINUE? at
frame 8500 in the plain run, still fishing at 11,900 with the cheat).
`bassdx`'s new cabinet takes two credits, so its run had two more coins.
Searches for a count of frames or seconds that falls with the clock
found nothing; the HUD follows these two words. Nothing for the
fish or the line yet.

## Bezel signals

*Confirmed (2026-12-30):* the three sets' tables
(`crates/romset/src/games/signals/model3/bass.txt`, `getbass.txt`,
`bassdx.txt`) say when the game is being played (`game.playing`): while
either clock word above is non-zero. Both read 0 through 18,000 frames of
attract with no keys, at the area select and once the time is up; the
play-through has them non-zero from its first cast.

- No `game.time_left`: the clock is two words, not one number.
- No lamps. `bass`'s OUTPUT TEST (five services from EXIT, test) has AC
  MOTOR, CLUCH and REEL BREAK, as it spells them; the lamps port's bits
  2-7 are the reel brake's level times 4 (`0xFC` with REEL BREAK on; the
  play-through writes `0x54`, `0xD8`, `0xF8`, `0xE0`). The format has no
  name for a reel's brake, motor or clutch. `getbass`'s and `bassdx`'s
  OUTPUT TEST has PULL MECHA FAR and NEAR, SWING MECHA RIGHT and LEFT,
  VIBE MECHA and REEL BRAKE, no lamp; with `getbass`'s REEL BRAKE on the
  lamps port stays 0.

## Wide views: the HUD

*Left in the middle (2026-12-31):* with the HUD at the edges by the
shared rules (always, to see it) the `HIT BONUS` banner, a line wider
than a third, holds `LINE OUT` and `TOTAL WEIGHT` with it in the middle
(the rule for labels over a wide line, as `harley`'s stage banner), and
they jump to the edges as it goes; the timer's seconds mark joins
`TOTAL WEIGHT` on the right, apart from its digits; and a weight's `g`
parts from its number.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9.

## What still looks wrong

- `bass` triggers its 3D hardware about five times a frame (not looked
  into).
- *Looked into (2026-12-30):* the trees by the lake are lavender in the
  attract mode of all three sets. Their textures are green: their points
  (four bits each of red, green, blue and how solid, as the polygons say,
  word 6 `0x0481_8781`) read straight off the sheets are a green tree
  line, a green fir and blue-green mountains, and the polygon a tree is
  painted with is an olive brown before the haze (`m3-boot --picture
  --probe`, 6,423 away). The lavender is the view's haze, which takes all
  of it at that distance: the attract mode's dusk scene, with a purple
  sky. In play by day the same trees are dark green and brown. So no
  fault found in the textures; whether the board hazes so is
  *unconfirmed* (a board's picture of the attract mode would say).
- *Looked into again (2026-12-31): the lavender is what the game asks
  for.* Confirmed by its data and its program; how the board mixes it
  is the model's confirmed rule (`docs/hw/model3.md`, "A view's haze"),
  not seen on a board. Each step, from a save state of the attract
  mode at frame 2,880 (`m3-boot --load-state --picture --probe --views`):
  - The texture. The fir the trees are drawn with (sheet 0, 256 by 256
    at 256, 256; four bits each) is a photograph of an olive fir, on
    average red 83, green 60, blue 21 of 255 at full size and darker at
    each smaller size (51, 31, 0 at the sixth). A wrong order of the
    four bits would not give a natural fir. The polygons' colour is
    white (word 4 `0xFFFF_FF24`) and the light does not count on them
    (bit 16 of word 6), so before the haze a tree 5,400 to 9,100 away
    is that olive, darker brown at the size used (`0x251400`,
    `0x2C1B00`, `0x483902`).
  - The haze. The trees' view (5) has the colour `0x9876DD` (lavender),
    5.1e-5 a unit of depth and `0x39` at no depth (0.2235), at most
    all of it; and the trees take all of it (16 in word 6). So a tree
    7,000 away is 0.2235 + 7,000 × 5.1e-5 = 58% lavender: the olive
    (70, 49, 10) becomes (118, 89, 132), and the picture has
    `0x7A5F8B` there. The other views have their own: the angler's
    `0xCD37FF` with 17% at no depth and next to nothing with depth (a
    magenta tint, his white sleeves a pale lilac), the lodge's and
    the sky's `0x6125A8` with 28%.
  - The game's own numbers. Its RAM holds these as records of red,
    green and blue as whole numbers, the rate a unit as a float and
    the amount at no depth as a float: `0x98`, `0x76`, `0xDD`,
    5.1e-5, 0.226 for the trees (the live one at `0x0011_03A8`, a
    table of the scene's at `0x0013_5AAC` onwards, a record each
    `0x94` bytes), and 0.226 × 255 is the `0x39` the view has. The
    program ROM has the same as constants: 152.0, 118.0 and 221.0 as
    floats beside 0.226 and 5.1e-5, and 1e-6, 9.1e-5, 0.171 and 0.285
    for the other views. So the lavender is written in the game, not
    made by the model from something else.
  - The day. In play by day the trees' view has a black haze, `0x35`
    (0.208) at no depth and -1e-4 a unit (less further off, none from
    2,080), at most `0xE6`: what is near is darkened a fifth and the
    far trees not at all, so they are dark green. The dusk's haze is
    a choice for the attract mode's evening, with its purple sky; its
    blue-lavender near the skyline is the haze colour's kind.
  - The renderers. `--gpu`'s picture is the software's at those points
    to a level (918 points of 190,464 differ by more than one, 12 by
    more than 16).
  - The rule. A colour red first is borne out by `oceanhun`'s teal sea
    and blue band; the amount at no depth by `harley`'s and `srally2`'s
    fades; the rate a unit by `daytona2`'s drums and `srally2`'s
    stages (`docs/hw/model3.md`). Nothing in `bass` asks for another
    reading.
  What would settle it: a picture or video of a board's attract mode
  by the lake at dusk. If its far trees are green there, the board
  takes the amount at no depth or the rate some other way, and that
  would show in other games' far scenery too.
  Pictures (not kept in the repository): the attract mode at the lodge
  and at the trees, the GPU's and the software's picture of the same
  frame, a day frame and the fir texture.
