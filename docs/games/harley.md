# `harley`

## What's known about `harley`

Harley-Davidson & L.A. Riders, on the later Model 3 board. It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line.
Everything here is from the game's code and from runs on the model.

- *Confirmed (by running it):* from a blank EEPROM it shows `THIS
  MACHINE IS STAND-ALONE.`, a bike and its rider turning in a
  showroom, `SINCE 1903`, the bar-and-shield logo, the title, and its
  attract mode's ride (`to Airport`, a time, a score, a map and a
  speedometer, `1st STAGE`, through streets with buildings, traffic
  and trees), under `INSERT COIN(S)` and `CREDIT 0 /
  2`: 6,852 triggers in 7,000 frames.

```
make m3-boot SET=harley M3_STEPS=19450000000 M3_ARGS="--frames out/scratch/harley --frames-from 300 --frames-every 280 --frames-most 24"
```

- Its data ROMs are two groups of 4 MB chips and, in sockets 13 to
  16, one of 2 MB chips, which holds the table of its 2D pictures
  (`docs/hw/model3.md`, "What the later board's other games ask").

- *Confirmed (by running them):* it plays from two coins: the choice
  of bike (20 seconds, then FAT BOY and the automatic box if nothing is
  touched), `1st STAGE`, `GO!`, and 85 seconds of riding through the
  streets, two junctions and onto the freeway, to `TIME IS UP!`, the
  `Los Angeles Map` with the route and the score, and the ranking.
  Nothing stopped. The checkpoint was not reached (`to Frwy 10` from
  2,343 m down to 1,170). `harleya` (run as `m3-boot harleya harley`)
  gives the same pictures frame for frame.

- *Confirmed (by running it and from the chips):* its sound board's
  samples are in two banks, 22 and 24 or 23 and 25, which the latch's
  bit 4 chooses (`docs/hw/model3.md`, "The sound board"); in a ride of
  4,800 frames the sound changed in 8 s of 83, where it reads the
  second. *Not checked:* by ear.

```
make m3-boot SET=harley M3_STEPS=24722242000 M3_ARGS="--dials 80,00,00 --keys 600:coin1*4,640:coin1*4,800:start1*4,3300:dial1=ff,3590:dial0=a0,3630:dial0=80,4160:dial0=50,4185:dial0=80 --frames out/scratch/harley --frames-from 3000 --frames-every 350 --frames-most 16"
```

- *Confirmed (by the data):* its railings, shop signs and birds are
  pictures of four bits of grey on a surround of 15, on polygons
  whose see-through bit counts, and 15 is see-through there
  (`docs/hw/model3.md`, "Textures of eight bits"). The railing beside
  the start of the ride was a dark wall a quarter of the screen wide
  (frame 3,300); it is a wire fence with the lawn behind it.
- *Confirmed (by the data):* its brick walls are pictures of four
  bits each of red, green and blue with nothing in the low four bits,
  on polygons that name no bits for how solid (word 6 `0x0480_8780`:
  2,194 polygons in 396 models in one frame of the ride). They are
  wholly solid (`docs/hw/model3.md`, "Bits 0 to 2 of word 6"). Read
  as how solid, the low four bits left them out: the buildings beside
  the road had no fronts, and their insides, the sky and a red shape
  far off showed through (frame 4,950: 40,299 points of the picture
  were other than they are now).
- *Confirmed (by the scene's words and by running it):* the rider
  who is not there when the bike is against a wall is behind the
  wall, and the game puts him there. With the grip held the bike
  rams the wall over and over; at each hit the game throws the rider
  forward over the bars (his models are all in the scene, the same 52
  of the bike's view as in a good frame, with matrices of their own),
  and it has no wall for him. In frame 7,260 his body (model
  `0x8602D3`) is 38.3 ahead of the eye and 5.7 beyond the bike's
  middle (32.6), where in frame 4,950 it is 0.9 nearer than that;
  the wall's face at that point of the picture is 31.3 away, so he
  is drawn and hidden by it. Frames 6,900 to 7,272, every twelfth, show him pitch
  forward and go into the wall, and sit back, more than once. In
  frame 7,590 the game sends 35 of the 52 models.

- Its haze is `0xFFFFDA`, a pale yellow, `1.0e-5` a unit and 19 of
  255 at no depth, the same in every view of the ride (the map and
  the speedometer too). The city is within 12,000 and takes a fifth
  of it at most. The sky, a shallow dome 600,000 across in the
  ride's own view, takes it as any polygon does: all of it near the
  skyline, a fifth overhead. *Unconfirmed (by the look only):* that
  the board hazes the sky. The model left it out until 2026-12-13,
  when `srally2`'s snow showed that the polygons the light does not
  count on are hazed like the rest; `harley` has nothing of its own
  to say which is right.

- *From its code (2026-12-20; the menus not walked):* its link settings are NETWORK ID# 1 to 4 and MASTER, SLAVE, LIVE MONITOR or STAND-ALONE: up to four linked bikes. The `scud` library's board check runs at start (*run*); the board's program is in its program ROM at `0xFFE0_0000`. The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* the link is on its own page, NETWORK ASSIGNMENTS (nine services down from EXIT; GAME ASSIGNMENTS is seven): COMMUNICATION STAND-ALONE (the default) or NETWORK, and with NETWORK, PRIVILEGE MODE MASTER (the default) or SLAVE and CABINET ID NUMBER 1 to 4. No LIVE MONITOR in the menu. As MASTER with the network board modelled (`m3-boot --net-board`) and no other bike, it passes `CHECKING NETWORK (MASTER)` (`THIS MACHINE IS MASTER CONTROLLER. NETWORK ID# 1 CABINET ID# 1`) and goes on to its attract (`docs/model3-link.md`, section 5).
- *Confirmed (by running two machines, 2026-12-20):* NETWORK MASTER and NETWORK SLAVE joined by the link hub (`make m3-link-run`): `NETWORK ID# 1` and `# 2`, and from two coins and start on each a race of two, `1st / 2` and `2nd / 2` changing hands (`docs/model3-link.md`, "Step 3: results").

## Revision B: `harleyb`

`epr-20393b.17` to `epr-20396b.20`, a program from other dumps of the sets, for
`harley` (`docs/hw/model3.md`, "Other dumps of the sets"), added
2026-12-29 as the set `harleyb`: its own four program chips, the rest
`harley`'s. The loader opens it from a `harleyb.zip` of the four chips
or from those dumps' `harley.zip` as it is. `harley` and `harleya`
are the same program (revision A); B differs from it in three quarters
of its bytes. Its program has `SEGA 1997` and `1998 H&D` among its text,
which A's has not.

- *Confirmed (by running it, 2026-12-29):* it boots as `harley` does
  (`THIS MACHINE IS STAND-ALONE.` from a blank backup, no test menu
  setting needed), its test menu is `harley`'s item for item (no
  revision text on it), and it plays from a coin by the play-through's
  script (`harley`'s keys): the choice of bike, `AUTOMATIC
  TRANSMISSION`, the ride, `TIME IS UP!`, the map and its total, the
  rankings and the attract mode, 9,500 frames with `--ppc-jit`.
- *Confirmed (by running it, the same keys):* **its first stage is
  another**: `1st STAGE` to `Beverly Hills`, 1,077 m away, with 65
  seconds on the clock, where `harley`'s is to `Frwy 10` (Santa Monica
  Frwy), 2,343 m, with 85. The ride is the same road (the same points
  at the same frames, 85,200 at frame 5,700), so the time runs out
  sooner: `TIME IS UP!` at frame 7,200 with 95,080 points (`harley`:
  8,400, 106,570).
- *Unconfirmed:* why (a later balance of the game, at a guess).

```
make m3-playthrough SET=harleyb ROM=DIR EVERY=300   # DIR holding harleyb.zip and harley.zip, or those dumps' harley.zip
```

- *Confirmed (2027-01-01):* its settings record is `harley`'s but for the game's id (`11 0A 54 00`, A's
  `11 0A 53 00`), so it has the same cabinet settings (`make m3-operator-settings-test SETS=harleyb`) and link play
  roles: two, three and four of it race over the network (`make m3-link-net-test SETS=harleyb`).
- *Confirmed (the same day):* its RAM words are `harley`'s **8 bytes on**: the clock at `0x20C62C`, the ride's
  gate `0x20C5CB`, speed `0x227B0A`, gear `0x22766E`, read against the HUD at five frames. It has tables of its own
  for the cheat, the bezel signals and the named values. Its lamps are taken to be `harley`'s (*unconfirmed*).
- Its rumble is `harley`'s ("Force feedback").

## Controls

| Control | What it is | Seen |
|---|---|---|
| Coin 1 twice, start 1 | The cabinet's switches | `CREDIT 2/2`; the game starts |
| Dial 0 | The handlebar, `0x80` its middle | `0x40` leans and turns left, `0xC0` right; it chooses the bike and the box in the menus |
| Dial 1 | The grip, `0xFF` twisted | The speed climbs to 100 to 160 km/h; it confirms in the menus |
| Dial 2 | The brake, `0xFF` pressed | The speed to 0 in a second, the brake light, smoke, feet down |
| `c0` | The music button | The song's name comes up |
| `c1` | The view button | The eye goes further back and higher, and stays |
| `c5`, `c4` | Up and down a gear, with the manual box | Gear 1, 2, 3 and back |
| Dial 3 | The rear brake | INPUT TEST names it, and the rest alike (dial 2 is `FRONT BRAKE`) |

`c2`, `c3`, `c6`, `c7` and `d0` to `d7` showed nothing. In the test
menu (`test` opens and chooses, `service` moves) GAME ASSIGNMENTS has
DIFFICULTY NORMAL, CABINET TYPE DELUXE, NUMBER OF STAGES 4.

## Force feedback

*Confirmed (by running it and from its code):* `harley` and `harleya`
send nothing to the port of another board (`0xFE04_0010`): not in a
ride, the attract mode or the test menu, and no store to it is among the
program's references to the I/O ports. Its test menu has no reaction
test; its OUTPUT TEST lists the START, VIEW CHANGE and MUSIC SELECT
lamps and CABINET LOCK, all on the lamps port. So a pad's
rumble is from the RAM (2027-01-02; docs/force-feedback.md, "Rumble from
the games' RAM").

- *Confirmed (by running `harleyb`, every frame of a ride traced):* the
  speed (`0x227B0A`, `harley`'s `0x227B02`) falls by 7 to 66 km/h in one
  frame when the bike hits a wall, a kerb or a car, and by 1 to 3 when it
  brakes. From 7 is a hit, from 25 a crash. A side swipe that only slows it
  over several frames is not felt.
- *Unconfirmed:* on `harley` and `harleya` themselves (their dumps are not
  on the machine this was done on); their words are the signal table's.

## Play-through

`make m3-playthrough SET=harley` (`tools/m3-playthrough.sh`),
2026-12-14: two coins and start, the throttle held from frame 3,300 and
the bars swung to `0xA0`, the middle, `0x60` and the middle every 120
frames to 8,000; 9,500 frames with `--ppc-jit`, a picture every 60
triggers. *Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-843 | Black, `INSERT COIN(S)`, `Welcome! Riders` |
| 1,263-2,103 | The choice of bike (FAT BOY when its time ran out) |
| 2,523 | `AUTOMATIC TRANSMISSION` |
| 2,943 | White (the change to the ride) |
| 3,362-8,330 | The ride, `1st STAGE`, `to Frwy 10`: along the road, across the verges in a spray of grass, a tunnel and the hillside, up to 159 km/h |
| 8,402 | `TIME IS UP!` |
| 8,822 | The `Los Angeles Map`, the total (106,570 points) |
| 9,242-9,482 | The FAT BOY ranking, 11th to 20th, over the attract mode |

So a ride runs from a coin to its time up, the map and the ranking.
106,570 points did not reach the table, so there was no name entry.

- Pictures: nothing wrong seen in the 158 pictures; 40 frames in a row
  from 5,000 have no frame that differs from both its neighbours.
- Sound: the run's 3,433 bytes of commands through `m3-sound`: -25 to
  -39 dBFS a 15 s stretch to 149 s, the loudest point 8,926, nothing
  clipped, no jumps. From frame 9,000 (the ranking) every sample is 0:
  at frame 8,972 the game sent commands that by their shape stop the
  channels (`a0 11 00`, `a0 11 01`, then `aN 70 00` for each of four),
  and after them only the same again at 9,150. Run on to 14,000
  frames, the attract mode after the game (the rankings, the
  instructions, the bikes, the logo) is sent nothing but the same stops
  (10,173, 10,476) and `a0 10 08` (10,520): the game asks for no sound,
  so it is not the sound board's model that is silent. A new cabinet's
  attract mode, from reset with no coin, plays its sound for all of its
  first 100 s (-28 to -35 dBFS). *Unconfirmed:* that a board's attract
  mode after a game is silent too (a setting for the attract mode's
  sound, or one played only so often, would do it).
- Speed (`tools/hidden-play 160 harley --stats`, the script's keys, a
  quiet machine): 1.00 of the board's speed, 2.2 ms of the board model a
  frame, no frame over a frame's time (the longest 14 ms), the sound
  never dry.
- Open: the silence from the ranking on (above), the game's own
  choice by its commands. The checkpoint was not reached.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/harley.txt`
(`make m3-ram-pokes SET=harley`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. `harleya` has not been checked against `harley`'s
program, so it has none.

- **Time never runs out** (`hold-clock`): RAM `0x20c624`, a 32-bit
  big-endian count of frames (60 a second), held at `0x1518` (5,400
  frames, 90 s, what a ride starts with). *Confirmed (by running it,
  2026-12-18).* Found with `make m3-ram-search` on the play-through
  script's ride (the HUD's 77 at frame 4,000, 60 at 5,000): across frames
  4,000, 4,060, 4,120 and 5,000 four longs fell by exactly 60, 60 and
  880, and no byte did: `0x20c624` (`0x1211` at 4,000), `0x20ce64`,
  `0x20ee64` and `0x20a5cc`, each a frame behind the one before. Held
  one at a time (at 60 s), `0x20c624` moved all four and the HUD;
  `0x20ce64` moved the two after it but was itself written back, and
  `0x20a5cc` nothing: they are copies. It reads `0x1518` from frame 1,000 or so (the
  attract mode) and counts down from the ride's start (3,300), and is 0
  once the time is up. Its seconds as the HUD shows them were not found
  as a separate value.
  - Without the poke the ride's time is up at 8,400 or so and the
    picture at 8,900 is the time-up wave.
  - Held from power-on at `0x1518`, the pictures of the attract mode and
    the bike choice (frames 300 to 3,000) are the same files as without
    it, and the ride's are the same but for the HUD's clock, which shows
    90 all ride; at 9,200 and 9,500 the bike is still riding (1,943 m to
    the airport, 118,660 points). Held at 60 s, the ride started at 60.
  - Run-ahead with it on (`make m3-run-ahead SET=harley
    CHEATS=hold-clock`): 1,478 frames compared, 0 differ.
  - Not tried: the airport reached (the checkpoint's extra time), the
    later stages, and the map and ranking after a ride ended by other
    means.
- Not found: the game has no race position to hold (a ride is scored
  by points), and nothing else was searched.

## Link play

Two machines race over the modelled network board (`make m3-link-run`,
`docs/model3-link.md`, steps 3 to 5). *Confirmed by running it
(2026-12-21)*: the node's block is `0x800` bytes: the node's number at
`0x04`, the master's own fields at `0x10`-`0x1F`, the shared frame stamp at
`0x24`, the rider and bike from about `0x180` on (much of it doubles).
Position and speed were not told apart, and no checksum was found. The
slave leaving mid-race: the master rides on, the leaver's bike parked.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/harley.txt`, in the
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

- *Confirmed (by running it):* the **gate** is `0x20c5c3:b` non-zero: 5
  from the ride's start (frame 3,000) to time up (8,650), 0 before and
  after; only 0 and 5 seen. Found by keeping the bytes non-zero and still
  through the ride and 0 after it, then those 0 through a no-input run.
  The clock is no gate here: it counts in the attract demo too.
- *Confirmed:* **speed** `0x227b02:w`, the HUD's km/h (56, 37, 115, 118,
  19, 9 at frames 3500 to 6000); MAX 140 from the top seen (135, a blind
  ride), likely low.
- *Confirmed:* **gear** `0x227666:w`, counted from 0 (the HUD's 1 is 0),
  against the HUD at the same frames.
- *Confirmed:* **time left**, the cheat's clock `0x20c624:l`, `0x1518`
  (90 s) at the start.
- *Confirmed (OUTPUT TEST, four services from EXIT; service picks a line,
  test turns it on):* START LAMP `0x04` (lit through the ride), VIEW
  CHANGE LAMP `0x10` (as `lamp.view1`), MUSIC SELECT LAMP `0x08` (no
  name for it in the format: a comment), CABINET LOCK clears bit 5.
  Bit 7 blinks in attract.
- *Confirmed (2026-12-28, by running it):* **`harleya`** shares the table:
  with the same play keys its gate, speed, gear, clock and lamps port read
  the same values at the same frames (3,500 to 8,000; the HUD 115 km/h in
  3rd at 4,500), the gate 0 at all 200 samples of a no-input run, and its
  OUTPUT TEST lights START LAMP (`0x24`) and VIEW CHANGE LAMP (`0x30`) as
  `harley`'s.
- *Confirmed (2026-12-29, against the needle):* the **revs** `0x227a88:l`, a
  float the rev counter's needle follows, in thousands of revs a minute at
  a guess (the dial has no figures). The needle's angle, measured in the
  pictures every 50 frames from 4,000 to 5,550, is 34 v - 63 degrees within
  about 4 (1.59 at 4,000 with the needle at -9, 4.18 at 4,300 at 81, 6.08 at
  4,750 at 143, 6.28 at 5,300 at 150, 4.90 at 5,400 at 105); found by
  searching the bike's words for those that moved as the needle did (the
  float at `0x227a8c` and the halfword `0x227646` follow the engine a little
  ahead). `game.rpm` is 0 to 7, the top seen (6.28) rounded up: the dial's
  end is *unconfirmed*. `harleya` read the same.

## Wide views: the HUD

*Left in the middle (2026-12-30):* with the HUD at the edges `harley`'s
HUD would go as the racers' does (its map views in layer 2, its speedo
in layer 3; the race a picture with models in layers 2 and 3), and in
the race it does: the distance and `to Frwy 10` to the left edge, the
points to the right, the map (3D) to the bottom left and the speedo to
the bottom right, at 16:9, 21:9 and 32:9 (play-through, every 30
triggers). But at a stage's start its `1st STAGE` banner, a line wider
than a third, holds the distance, time and points right above it in the
middle (the shared rules' labels over a wide line, as Model 2's
tables'), and when the banner goes they jump to the edges in one frame
(frames 2,960 to 3,008 one by one, 2,980 to 3,040 every 2). So it is not in `WIDE_HUDS` and its
HUD stays as the board draws it. *Unconfirmed:* other banners in a race
(`EXTENDED`, the checkpoints) would do the same.

## Unconfirmed

- The bike's shadow is an even grey with a ragged edge, holes and
  loose slivers (small flat pieces in the bike's view): a crude shadow
  or pieces left out, not known.
- The number plate's letters look mirrored and change from frame to
  frame (20 points wide: hard to say).
- A hydrant hit gives a fan of solid cyan streaks, which may be meant
  see-through.

- Seen in 16 frames of a ride and 12 of the attract mode
  (2026-12-13), and not looked into:
  - A hedge's leaves have blocky edges and thin dark lines run along
    the top of the wall under it (frames 5,940 to 8,250). The blocks
    are not from which size of the picture is drawn: with the size
    chosen any of six ways (`docs/hw/model3.md`, "A texture seen on
    the slant") the edges are the same. At a guess: the hedge is close, each point
    of its full size several points of the picture, and where the
    see-through bit counts a point is there or not.
  - A small red scribble at the top of the screen, left of the score
    (frames 4,950 to 5,610): gone from frame 4,950 now that the
    building in front of it has its wall; the others not looked at
    again.
- *Not a fault:* the tall letters and grey slabs that cross the screen
  as the showroom starts (attract frames 520 to 1,060) are one model the
  game writes, `HARLEY-DAVIDSON` in letters as high as the screen with a
  bar at each end (1,200 polygons at word `0x80_2025`), going by a
  stretch at a time. Their fronts are dark because their view's light
  comes from straight above or below.
- Software and GPU pictures of a frame of the ride differ in 8.7% of
  points by more than a level (the others compared are under 4%);
  one building's glass is dotted in the software picture and absent
  on the GPU. Not looked into.
  (2026-12-13, with the brick walls drawn: frames 4,950 and 7,260
  differ in 0.45% and 1.68%; that frame was not run again.)
  (2026-12-14, the ride run above to frames 4,400, 5,600, 6,300 and
  7,000, `--screen` against `--gpu`: 0.54%, 0.40%, 0.07% and 0.05% of
  points over a level apart, 25 to 130 over 16. Nothing as big as
  8.7% was found again.)
- Its other three bikes, a second stage, and its settings beyond
  reading them: not tried.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"), id `11 0A 53 00` for `harley`
and `harleya` alike. DIFFICULTY `0x1F` (seconds on the clock, signed:
-10 `F6` to +20 `14`), ADVERTISE SOUND `0x1E`, BGM VOLUME `0x25` and
ENGINE VOLUME `0x24` (1-8), NUMBER OF STAGES `0x27` (3-5). Patched
records boot with the values shown. Left out: CABINET TYPE and MANUAL
SETTING (below). The table is `crates/romset/src/games/opsettings.rs`.

*Confirmed (by running them, 2026-12-29):* TOURNAMENT MODE is `0x26`
(OFF 0, ON 1), in the table, on both sets. ON adds the lines START and
END (month, day, year, hour: a new cabinet's are JAN 1 1997 1) and
DURATION (WEEKLY), which stay the test menu's and are not offered
(their bytes, by a new cabinet's record, are near `0x28`-`0x30`:
*unconfirmed*). Turning it on in the menu writes `0x26`
alone in the EEPROM and starts the rankings in the backup memory again
(a byte in each of its entries from `0x825`, every `0x20` bytes, and
the block's check at `0x10`, `0x2F70`); off writes `0x26` alone and
leaves the rankings. A record patched with `0x26` 1 boots, is kept as
written, and the game starts the rankings itself at that start as the
menu does (the same bytes, but the entries' byte, which follows the
time); the attract mode then shows `Tournament taking place!`.

**Coin bytes** (*confirmed by running it, 2026-12-28*: COIN/CREDIT
SETTING walked through all 27, each saved and diffed; pictures of each
page; coins put in under patched records):

| Byte | What | #1 | #12 | #27 |
|---|---|---|---|---|
| `0x16` | COIN/CREDIT SETTING #n, n itself; #27 FREE PLAY | `01` | `0C` | `1B` |
| `0x12` | MANUAL SETTING's COIN TO CREDIT: coins a credit | 1 | 2 | 1 |
| `0x13` | the credits those give (1 in every setting) | 1 | 1 | 1 |
| `0x14` | COIN CHUTE #2 MULTIPLIER (a coin counts as N) | 1 | 1 | 1 |
| `0x15` | COIN CHUTE #1 MULTIPLIER | 1 | 1 | 1 |
| `0x17` | BONUS ADDER: N coins give one more (0 none) | 0 | 0 | 0 |

The menu writes the five manual bytes from the number chosen (#14, chute
1 1 coin 2 credits and chute 2 2 coins 1 credit: `02 01 01 04`, `0x17` 0;
#16, chute 1 1 coin 3 credits, chute 2 1 coin 1 credit and 2 coins 3
credits: `01 01 01 02`, `0x17` 2). Under a number the game goes by the
number alone: a new cabinet holds `01 01 02 02` and `00` there (#6's
bytes, 1 coin 2 credits) under #12, and plays #12 (the attract says
`CREDIT 0 / 2`, one coin makes it `1 / 2`); its MANUAL SETTING page
shows #12's values, not the bytes. Patched with `0x16` alone changed:
`1B` on a new cabinet shows `FREE PLAY` in the attract and #27 FREE PLAY
on the coin page; `0C` on a menu-saved #27 (its bytes `01 01 01 01`)
plays #12 (`0 / 2`, then `1 / 2`, the page #12, 2 COINS 1 CREDIT); `01`
with #11's bytes (`01 01 06 06`) shows #1 on the page. What value
`0x16` takes under MANUAL SETTING is *not measured* (the walk did not
save a manual change).

So the Coins row (2026-12-29: the whole list, which replaced the Free
play row) reads `0x16` alone and writes the number with the counts the
menu writes for it (docs/games/scud.md, "The coin pages of the Model 3 tables"). A new cabinet reads #12, 2 coins 1
credit.

## The map in a wide picture

*By the picture (21:9, 2027-01-02):* after `TIME IS UP!` the `Los Angeles Map`
goes to black beside the 4:3 screen, and a road's number is left at the
picture's left edge: a 3D sign past the screen, which a 4:3 picture does not
reach.
