# `fvipers2`

## What's known about `fvipers2`

Fighting Vipers 2, on the later Model 3 board. A ready title (it was
experimental until 2026-12-30: `docs/hw/model3.md`, "The experimental
titles: what stands in each's way"): it plays in the player and by
script from a coin to its end screens. Everything here is from the
game's code and from runs on the model.

- *Confirmed (by running it):* from a blank EEPROM it shows its
  warning, the SEGA logo, its title, and an attract mode in 3D: the
  fighters one by one with their names (`TOKIO`, `CHARLIE`, `JANE`,
  `GRACE`, `MAHLER`, `SANMAN`, ...) over a city at night and the
  credits, under `INSERT COIN(S)` and `CREDIT(S) 0`. 6,000 frames,
  nothing stopped.

```
make m3-boot SET=fvipers2 M3_STEPS=16670000000 M3_ARGS="--ppc-jit --frames out/scratch/fvipers2 --frames-from 400 --frames-every 240 --frames-most 24"
```

- *Confirmed (by running it):* it plays from a coin: `PRESS START
  BUTTON`, `SELECT YOUR VIPER` with its row of eleven faces and its
  count of seconds (start takes the first, `EMI`; the faces are one
  of four pictures the game names in one copy, `docs/hw/model3.md`,
  "A picture in the model ROM"), the
  emblem, `Cross River Damsite`, `ROUND 1`, and the fight against
  `CHARLIE` with the clock, the life bars and the armour figures, to
  `PERFECT`, the replay and round 2. 6,000 frames with the script
  below; nothing but start was pressed, so the fight is the
  computer's.

```
make m3-boot SET=fvipers2 M3_STEPS=16670000000 M3_ARGS="--ppc-jit --keys 800:coin1*4,1000:start1*4,1300:start1*4,1600:start1*4,1900:start1*4,2200:start1*4,2500:start1*4 --frames out/scratch/fvipers2 --frames-from 900 --frames-every 210 --frames-most 24"
```

- *Confirmed (from its code):* it checks that a device is on the
  board. It gives the device at `0xFE18_0000` 65 scrambled words and
  the number `0x0220` and compares the 64 it reads with a copyright
  line it keeps (`docs/hw/model3.md`, "A device that turns one block
  of words into another"). The model does not have the device and
  hands the kept line back; without that it stopped some 3,400 frames
  in.
- *Confirmed (from its code and by running it):* its nodes are the
  ten-word ones. Its program keeps its check of the chips' versions
  packed in ROM, where the model cannot read it; unpacked (at
  `0x0003_4A40` in RAM) it wants `daytona2`'s versions. A later
  board's program that names no version is taken to want those, and
  with them the scene is read as it is sent. Before, its views were
  read with `vf3a`'s eight-word nodes and showed nothing.
- `fvipers2o` (the older revision, with `fvipers2`'s other chips)
  runs the same attract mode and plays as `fvipers2` does (its
  play-through, below). Its first picture, its RAM's words (the cheats',
  the signals', the named values') and its test menu are `fvipers2`'s.

## Sound

- *Confirmed (by running it and from the chips):* it had no samples.
  Its four sample chips are named without a socket (`mpr-20576` to
  `mpr-20579`, where its data chips end `mpr-20575.16`), so the loader
  found none and the sound board played its notes from nothing: a
  play-through's commands through `m3-sound` peaked at 181 of 32,767
  (-53 to -62 dBFS) with 3,600 notes keyed on. They are now placed in
  sockets 22 to 25 in the order of their numbers (`rom::PLACED`; the
  set's chip list, `model3_files.rs`, made again with them), as seven
  of the nine sets with four sample chips number theirs (`spikeofe` and
  `magtruck` go 22, 24, 23, 25). *By the data:* bank 0 is sockets 22
  then 24, and read as 8-bit points the last of `mpr-20576` (9, 8, 7,
  5, -5, -25, -46) run on into the first of `mpr-20578` (-54, -46,
  -37, -33, -30): one wave across the join, where `mpr-20577` starts
  with silence. The same commands now give -34 to -38 dBFS a 15 s
  stretch, peak 4,130, nothing clipped (2026-12-15). Both orders sound
  alike to a measure of how noisy they are (0.185 and 0.187, the
  other games 0.14 to 0.24), as samples in the wrong bank would.
  *Not listened to.* `fvipers2o` takes the chips from `fvipers2`, and
  so has them too.

## Controls

From its INPUT TEST (`1250:test*5` opens the test menu, the service
button moves, the test button chooses), each switch held in turn:
`vf3a`'s without the fourth button.

| Control | What it is |
|---|---|
| `c0`, `c1`, `c2` | Player 1's punch, kick, guard |
| `c4`, `c5`, `c6`, `c7` | The stick: down, up, right, left |
| `d0` to `d7` | Player 2's, the same way round |

`c3` and `d3` light nothing.

The player's defaults are `vf3a`'s without its fourth button (one shared
table shape, `romset::games::model3_controls`): the arrows and X, V, Z
for punch, kick and guard on the keyboard, and the pad's stick or
d-pad and A, B, X. The cabinet seats two (the Players screen): a
second pad is player 2, as for `vf3a` and the Model 2 fighters.

- *Confirmed (by running it, 2026-12-30):* a second player joins in the
  middle of a game. With the play-through's keys, a second coin, and
  start 2 at frame 2,500 (in round 1), the fight stops for `SELECT YOUR
  VIPER` with both sides choosing (player 1 `EMI`, player 2 `CHARLIE`),
  then a versus match on its own stage: rounds of 45 seconds (the test
  menu's ROUND TIME(VS); the clock word `0xB40`), player 2's buttons
  (`d0`, `d1`, `d7`) winning a round with `PERFECT`, a round won on
  time, and `ROUND 3` (MATCH COUNT(VS) 3). *Not tried by hand with two
  pads.*

## Play-through

`make m3-playthrough SET=fvipers2` (`tools/m3-playthrough.sh`),
2026-12-15: a coin and start, then `vf3a`'s six blind buttons every 23
frames to frame 4,000 and nothing after, so that the computer wins;
12,000 frames with `--ppc-jit`, a picture every 60 triggers. *Confirmed
(by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,000 | Black, the warning, the title |
| 1,300 | `SELECT YOUR VIPER` (`EMI`) |
| 1,600-3,556 | `Cross River Damsite`, `ROUND 1` against `CHARLIE`, won (`K.O.`) |
| 4,156-7,756 | Rounds lost with nothing pressed, the replay |
| 8,356 | `YOU LOSE` |
| 8,956 | `YOU ARE F RANK VIPER`, `CONTINUE ?` |
| 9,556-11,897 | The SEGA logo, the attract mode, its ranking |

So a game runs from a coin to its end and back to the attract mode.
(The first run, with the buttons to frame 7,000, won stage 1 and was
in stage 2, `Old Armstone Town`, at 9,000.)

`fvipers2o`, the same script (`make m3-playthrough SET=fvipers2o`,
2026-12-30, 12,000 frames, every picture looked at): the warning, the
SEGA logo, `SELECT YOUR VIPER`, `Cross River Damsite`, round 1 won
(`K.O.`), the replay, rounds lost, `YOU LOSE`, `YOU ARE F RANK VIPER`,
`CONTINUE ?` counting down, `GAME OVER`, the SEGA logo, the title, an
attract fight in the city and its `RANKING`. The same faults as
`fvipers2` (the shadows), nothing more. Its sound commands through
`m3-sound`: -34 to -39 dBFS a 15 s stretch after the start-up, the
loudest point 4,077, as `fvipers2`'s. *Not listened to.*

- Pictures: the shadows (below); nothing else seen.
- Sound: with its samples loaded ("Sound", above), -33 to -39 dBFS a
  15 s stretch after the start-up, the loudest point 4,077, nothing
  clipped, no jumps. *Not listened to.*
- Speed (`tools/hidden-play 150 fvipers2 --stats` with the script's
  keys, the samples loaded): 1.00 of the board's speed, 3.1 ms of the board model a frame, 2 frames over a frame's time (the longest 20 ms), the sound board 2.1 ms a frame with its samples, dry once, at 3.0 s.
- Speed again, 2026-12-30, on a quiet machine (load 1 to 2), the
  script's keys in the player (`tools/hidden-play 150 --model3 fvipers2
  --keys ... --stats`): 0.99 of the board's speed, 2.0 ms of the board
  model a frame, no frame over a frame's time (the longest 9.4 ms), the
  sound board 1.6 ms a frame. `vf3a` run straight after the same way:
  0.99, 1.6 ms, none over (4.3 ms), 1.5 ms. Both ran dry 9 or 10 times,
  every 15.4 s, the same moments for both: the hidden window's pacing
  (it moves between the display's 59.95 Hz and the board's clock), not
  the game. `fvipers2o` (with `hold-clock` on, the machine busier, load
  15): 0.99, 3.9 ms, `CONTINUE ?` drawn at the end as `fvipers2`'s.
- Its long frames, `make m3-hitch SET=fvipers2` (the play-through's
  first 3,400 frames held to 60 a second, the JIT on the workers as in
  the player, three runs each way, 2026-12-30, load 3 to 6): a first
  session 0 to 3 frames over a frame's time (the longest 14.9 to 24.5
  ms, frame 1,381, at the choice of fighter: new code translated, at a guess);
  with the JIT's scout 0 in every run (11.4 to 13.3 ms); a later session
  (its hot-block list) 0 (12.5 to 13.8 ms), with the scout 0 (9.7 to 12.4
  ms). The state hash the same in all twelve. So the scout takes away
  the long frames the triage found (2 over, 20 ms). *Unconfirmed* by
  hand play.
- So by script it is at the ready titles' bar, with the shadows as
  `vf3a`'s Shun is.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/fvipers2.txt`
(`make m3-ram-pokes SET=fvipers2`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. `fvipers2o` gets the same table: its words are at
the same addresses (read at 25 frames of its play-through, the same
values as `fvipers2`'s), and with both cheats held it plays as
`fvipers2` does with them. The named values (`make m3-ram-values
SET=fvipers2`) are in `crates/romset/src/games/values/model3/fvipers2.txt`.

- **Round clock never runs down** (`hold-clock`): RAM `0x581404`, a
  32-bit big-endian count of frames (60 a second), held at `0x780`
  (1,920; the HUD shows 30). *Confirmed (by running it, 2026-12-30).*
  Found with `make m3-ram-search` on the play-through's fight: the only
  long between 1,300 and 1,600 at frame 2,600 that falls at 2,700, 2,800
  and 3,000 to between 900 and 1,100 (`0x5cc`, `0x568`, `0x504`,
  `0x43c`). It is `0x780` from a round's intro (`0xB40` in a versus
  round), stops at a K.O. and keeps its value to the next round. Held
  from power-on (`--poke 0x581404:0x780:l@0-`), the HUD reads 30 in
  every round and the rounds end by K.O. only (round 2, which the
  computer won on time, it now wins by K.O. at 5,700).
- **Player 1's health stays full** (`p1-health`): RAM `0x700566`, a
  halfword, held at `0xd2` (210, the test menu's ENERGY MAX(1P)).
  *Confirmed (by running it, 2026-12-30).* Found against the life bars
  measured in pictures every 40 frames (player 1's the same from 2,220
  to 2,540 and lower across hits either side): the only halfword that
  follows them, `0xd2`, `0xb4` with 150 of the bar's 176 points at
  2,300, `0x95` with 124 at 2,700, `0x5b` with 76 at 3,100. Player 2's
  is `0x7000` on (`0x707566`). Held from power-on, player 1's bar stays
  full through hits and knock-downs, stage 1 is won (a round that times
  out with both bars full goes to both), and stage 2 (`Old Armstone
  Town`) is played to `SUDDEN DEATH`.
- Both held from power-on with no controls, the attract mode is the same
  picture for picture every 600 frames to 12,000 (`fvipers2o` every
  1,200): in the attract mode's fights the health reads `0x2000` and the
  cheat's `0xd2` changes nothing seen.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/fvipers2.txt`
(`fvipers2o` reads it too), in the format of the Model 2 games' signal
tables (`docs/bezels-reference.md`), read through the Model 3 board's
signal port as `vf3a`'s is (big-endian words, as the PowerPC sees them).
It gives what `vf3a`'s gives: the gate, both players' health, the round
clock, the rounds won and the hit and round-won events. Found
2026-12-30 with `make m3-ram-search`, `m3-ram-show` and pictures, frames
from power-on, the play-through's keys or no input.

- *Confirmed (by running it):* the **gate** is the game's phase byte
  `0x58fd99` from `0xC` to `0x10`: `0xC` through each round's fight,
  `0xD` and `0xE` at the K.O., `0x10` for the replay. The other values
  seen: 3 and 5 at the coin and select screens, 1 and 2 at `SELECT YOUR
  VIPER`, 8 a round's intro, `0xA` ready, `0x12` `YOU LOSE`, `0x13`
  `CONTINUE ?` (and once between two rounds). A 20,000-frame run with no
  input read 0, 3, 5, `0xA` and `0xB` only, its attract fights
  included, so the gate never opens in attract. The rounds won rise in
  the frame the phase goes from `0xC` to `0xD` (3,384, 5,695 and 7,818 of
  the play-through), so the gate is open for a round's win, the
  match's last included: unlike `vf3a`'s, whose last round's event may
  not fire. (`0x58fd9b` is the same but at two moments; not used.)
- *Confirmed:* **health** `0x700566:w` and `0x707566:w` (the cheat's),
  210 full; `valid 0 210` hides the `0x2000` of the attract mode's
  fights.
- *Confirmed:* **rounds won** `0x581454:b` (player 1) and `0x581455:b`
  (player 2); 2 to win a one-player match, 3 a versus one (MATCH
  COUNT), read full from 2 as `vf3a`'s.
- *Confirmed:* the **round clock** `0x581404:l`, 1,920 full (a versus
  round's 2,880 reads full until it falls under 1,920, as `vf3a`'s).
- *Confirmed (by running the play-through, 2026-12-29 and 2026-12-30):*
  the lamps port read 0 at every sample, attract included: no lamps.
- *Unconfirmed:* how the bezel looks with them; not seen in a drawn
  window.

## Cabinet settings

In the player's Cabinet settings since 2026-12-31 (it
had been left out before). *Confirmed (by running them,
2026-12-31):* `fvipers2` and `fvipers2o` keep their test menu's settings
in the backup memory, the kept file's `backup` section from `0x0000`,
two bytes of each four used, with no check. The game takes the block
while "ES" `0x1000`, "AG" `0x1004`, `21 82` `0x1008` and `12 03`
`0x100C` are there (a second block's head, written with the first); with
any of those cleared it writes its defaults over the settings at its next
start. "ESAG" at `0x0000` is not looked at (cleared, the block is still
taken). The EEPROM is not used (all `FF`). Each line was changed by test
presses, saved by the page's EXIT (a line is not written before) and the
kept file diffed against a run that changed nothing (`m3-boot --kept`);
a block patched by hand (MATCH COUNT(1P) 4) boots with it on the page.
Both sets' new cabinets hold the same block.

| Line | Choices (stored) | Byte |
|---|---|---|
| MATCH COUNT(1P) | 2-5 | `0x59` |
| MATCH COUNT(VS) | 2-5; at 2 the menu sets SUPER K.O. to 0 and shows it as `--` (it stays 0 going back to 3) | `0x58` |
| ROUND TIME(1P), (VS) | 20-60 seconds in fives, stored as the seconds | `0x68`, `0x6D` |
| DIFFICULTY | VERY EASY 0, EASY 1, NORMAL 2, HARD 3, VERY HARD 4 | `0x5D` |
| ENERGY MAX(1P) | 160-360 in tens, 16-bit low byte first | `0x40` |
| ENERGY MAX(VS) | 180-400 in tens, the same | `0x44` |
| ADVERTISE SOUND | OFF 0, ON 1 | `0x5C` |
| SURVIVAL MODE | OFF 0, ON 1 | `0x61` |
| VS FINISH | OFF 0, ON 1 | `0x71` |
| SUPER K.O. | OFF 0, ON 1 | `0x69` |
| BIKE LOGO | OFF 0, ON 1 | `0x75` |
| COIN CHUTE TYPE | COMMON 0, INDIVIDUAL 1 | `0x09` |
| CREDIT TO START (and CONTINUE) | the pairs of `vs2`'s list, (1, 1) to (5, 4): start, continue, the pair's place | `0x08`, `0x0C`, `0x10` |
| COIN/CREDIT SETTING | #1-#27 as 1-`0x1B`, #27 FREE PLAY; nothing written beside it | `0x14` |

- COUNTRY (JAPAN) does not change on a test press, in either set: no
  row.
- CREDIT TO CONTINUE is not a stop of the cursor: CREDIT TO START steps
  through the pairs and the page shows both.
- The COIN/CREDIT SETTING list is the standard one (docs/games/scud.md,
  "The coin pages of the Model 3 tables"; the page shot at all 27) but
  for #25, whose chutes read `1 COIN 2 CREDITS, 2 COINS 2 CREDITS, 3
  COINS 3 CREDITS, 4 COINS 4 CREDITS, 5 COINS 6 CREDITS` (the others'
  #25 starts with 1 credit; #26's chute #2 here does too). Its row is
  labelled as the game shows it.
- Left out: MANUAL SETTING, INITIALIZE, and the bytes the page does not
  name (`0x18`-`0x27`, the manual setting's counts at a guess, and
  `0x48`-`0x54`, `0x60`).

The table is `crates/romset/src/games/opsettings.rs` (`FVIPERS2`),
checked by `make m3-operator-settings-test`.

## Other features, as the ready titles have them

- Rumble: none, as `vf3a`. *Confirmed (by running it, 2026-12-30;
  `m3-boot --ff-log`, the play-through to frame 5,000):* it does write
  the port the racers' drive boards are on (`0xFE04_0010`), but only in
  bursts at changes of scene (frames 232 to 236 at start-up, 1,018 at the
  logo, 1,678 after the choice of fighter, 1,839, 3,384 at the K.O., 3,834
  at the next round's intro), never in a fight: `0x1F`, `0x3F`, `0x5F`,
  `0x7F` (the top three bits counting) and then one or two of `0x8F`,
  `0x91`, `0x97`, `0x9F`, `0xA2`, `0xAA`, `0xF2`, `0xF9`. *From its
  code:* each byte is held by writing it 100,000 times in a loop (the
  routine at `0x0007_4750`, the callers just after it), so on the model
  a burst keeps the game busy for one to five frames (at the model's
  time for a write to the port, `--wait`; a board's is unconfirmed). Nothing is
  read back. What board is on the port in its cabinet, and what the
  bytes do (lamps or a show, at a guess), is *unconfirmed*: not a force
  stream, so no Rumble tab.
- Link play: none; it is a one-cabinet game for two, as `vf3a`.
- Start-up cover: its first picture is the warning notice at frame 255,
  after `ONE PROCESSOR DETECTED` from 165 (`games::first_picture`;
  `fvipers2o` the same, pictures every 15 frames).
- Live preview: its attract frame is 1,680 (a fighter's introduction
  on the night city), chosen 2026-12-29.
- Run-ahead: *confirmed (by running it, 2026-12-30)*, `make m3-run-ahead
  SET=fvipers2` (and `SET=fvipers2o`): 1,360 frames compared with a
  plain run two frames on, 0 differ; the same for `fvipers2` with
  `CHEATS=hold-clock,p1-health`. The game's own frame 3.2 ms, the copy
  0.2 ms, the two frames ahead 6.0 ms.
- Its test menu has no link line and its INPUT TEST no drive board's
  switches: nothing to set for a cabinet's network or wheel.

## Wide views: the HUD

With the HUD at the edges (docs/hw/model3.md, "Wider pictures"), `fvipers2`'s HUD goes by the shared rules, all
of it 2D (`NO_3D`: its layer 3 holds the hits' sparks, no HUD), during a
fight: a picture with 50 or more models drawn in layer 2, where its
fighters are (some 250 in a round, 99 under `YOU LOSE`). The round's card,
the replays (fighters in layer 1), the select screen, the continue and the
attract mode (whose demos have one or two models in layer 2 at times) stay
as the board draws them.

What goes where: the top HUD (the life bars, the time, the names, the
round marks and the `CREDIT(S)`/`INSERT COIN(S)` line over them) is one
element across the middle and stays there, as Model 2's `vf2`'s does;
`STAGE 1` goes to the bottom left edge and the fight's time to the bottom
right; `ROUND n`, `K.O.`, `PERFECT` and `YOU LOSE` stay in the middle.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 16:9, 21:9 and 32:9 (83, 186 and 413 points a side), from the
boot to the attract mode after the game over, and every 2nd picture from
2,040 to 4,000 (the first round's card to the fight, the K.O., the
replay, the second round's card).

*Confirmed:* the HUD comes in at the edges with the fight (2,066 the
card alone, 2,068 the fight's HUD at the edges, `ROUND 1` in the same
place in both; 3,906 to 3,908 likewise for round 2); from 3,834 to 3,840
the 3D changes with no 2D on the screen; the continue (8,538 on) and
`YOU LOSE` (8,268 to 8,508) keep their places; the attract mode's demos
stay in the middle throughout.
*Not checked:* a versus match (the play-through plays one player), the
later stages, `fvipers2o` (the same data, by its title).

## Unconfirmed

- The fighters' shadows are flat black shapes on the floor, the
  fighters' own outlines. Their polygons have no texture and no colour
  (`docs/hw/model3.md`, word 1's bit 1) and say they are wholly solid;
  the model draws such a polygon black, where it drew white before.
  Whether the board shows them black, or lets the floor through, is
  not known. What the data says of them (frames 3,750, 4,170 and 5,221
  of the fight, 1,862, 2,047 and 4,694 of the attract mode):
  - They are not in a view of their own. Each fighter is one view
    (layer 2, over the stage's layer 1, and the only views with no
    haze), and its shadow is in that view with it: 268 polygons with
    the first fighter (`EMI`), 373 with the second (`CHARLIE`), 641
    together.
  - A shadow is 16 to 19 models the game writes (in the memory at
    `0x9800_0000`), each a part of the body in few polygons (6 to 56)
    and nothing else: they are solid shapes as stored, a limb's size,
    and the matrices over them lay them flat (at one point of the
    floor six polygons of three models are all 4.322 away, the floor
    4.329).
  - Every one of them is the same in every frame looked at: word 4
    `0x0110_1000`, word 5 `0x0000_0F00` or `0x0000_0700`, word 6
    `0x0081_8000` (wholly solid, 32), bits 26-31 of word 0 nothing.
    Nothing in them changes from frame to frame or fighter to fighter.
  - The attract mode's fighters have the same models in their views
    (292 to 373 polygons), `CHARLIE`'s at the same addresses as in the
    fight.
  - The nodes over them are as the body's (`0x0000_0006` in word 0 of
    the node the view's list names; bit 15 of that node's word 2 is
    clear on 4 of `CHARLIE`'s 19 and set on the rest and on the whole
    body: unknown).
  So nothing in the polygons, their nodes or their view says they are
  less than solid, and the model is left as it was. What word 4's two
  numbers of 12 bits (`0x011`, `0x010`) pick is still unconfirmed.
  *By the data and its code:* each frame the game copies 32 colours to
  the model memory's word `0x400` (the code at `0x0002_2570`, from RAM
  at `0x003C_2D04`), and word `0x400` plus `0x010` is `0x051A26`, a
  blue all but black, plus `0x011` black: the shadows would look as
  they are drawn now. `vf3a`'s Shun and `daytona2`'s driver fit the
  same place; `spikeout` does not (`docs/hw/model3.md`, "A colour
  number's table").
- Faults seen in 48 frames at full size (24 of the attract mode, 24
  from a coin), software picture; the GPU's picture of six of them
  differs in under 1.5% of the points, at edges, and shows the same:
  - *Mended:* the foam at the head of the falls (`MAHLER`, frame 4,693
    of the attract mode) was a pale patch with square edges, and the
    falls had blue holes: the river, in a later view, was mixed over
    them (`docs/hw/model3.md`, "The order polygons that are not solid
    are mixed in").
  - The shadows, above.
  - *Not faults:* frames 1,861 (`CHARLIE`) and 2,046 (`JANE`) of the
    attract mode look washed pale because a searchlight's see-through
    beams are in front of the fighter (its views have no haze); and
    `ROUND 1` (frames 2,909 and 3,119 from a coin) has its emblem in
    every other point, the chequer the games use for see-through in the
    2D layers (`docs/hw/model3.md`, "A mesh for see-through"). Frame
    4,122 is all black: a cut between scenes, by its look.
  - A white fan beside a fighter on the floor (frames 3,749 and 4,169;
    polygons of word 6 `0x044B_0F81` in a view of their own, layer 1,
    15 to 56 of 255 solid). It is white by its own points: its picture
    (64 by 64 at 128, 512 of the first sheet in frame 3,749, models
    `0xB0F12E` and `0xB0F22E`) is four bits each with how solid, a
    white shape wholly solid along the bottom that breaks into ragged
    tongues and fades upward, on a dim blue surround that is not there
    at all. As five bits a colour, which is how `--sheets` shows a
    sheet, the same points are a mauve square with a pale shape. So: dust or a
    splash thrown up from the floor, drawn as the words say.
    *Unconfirmed:* what it is in the game.
  - Frame 5,220 (the replay): white dots and arcs on the bicycle's
    wheels; not looked into.
  - Frame 3,329: `INSERT COIN(S)` at the top is cut off at its last
    letter by the figure in the corner; one frame, not looked into.
  - The sky is black behind `SANMAN` (4,936) and over the city in
    2,215, where other scenes have a blue one; may be as meant.
    *By the data (2026-12-14, `SANMAN`):* it is a night: a full moon
    stands behind him and a dark blue lies along the horizon; all 13
    views have 0 for a backdrop (word 32) and no haze colour (word 34),
    and the 2D layer behind the 3D picture (layer 2) is black on every
    point. Taken as the game's own.
  Not looked for: flicker from one frame to the next (the frames were
  210 and 240 apart).
- Its settings: nothing tried.
