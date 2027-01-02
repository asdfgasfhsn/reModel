# `vs2`

## What's known about `vs2`

Virtua Striker 2, in two versions for two boards: `vs215` for the
first Model 3 board and `vs2` for the later one, with the same data
and model ROMs. Both run on the board model (`docs/hw/model3.md`)
through `remodel m3-boot` and in the Model 3 player
(`remodel-play-m3`, `make m3-play`, the launcher), where every set but
`vs298` plays a whole match from a coin ("In the player", below).
Everything here is from the games' code and from runs on the model;
nobody has yet played it by hand or listened to it.

- *Confirmed (by running it):* `vs215` ran with the model as it was
  for `vf3a` and `scud`: its attract mode with the scoreboard (JAPAN,
  COLOMBIA), the stadium and a match.
- *Confirmed (by running it):* `vs2` shows `system initialize...`, its
  name, the scoreboard, a match from several cameras (free kicks, a
  goalkeeper, the stands with their hoardings), the title, the
  ranking over a match, and `EXPLANATION FOR OPERATING` with its
  three buttons, under `INSERT COIN` and `CREDIT 0`: 6,000 frames
  without a stop.

```
make m3-boot SET=vs2 M3_STEPS=16670000000 M3_ARGS="--frames out/scratch/vs2 --frames-from 300 --frames-every 240 --frames-most 24"
```

- `vs2` is the first board's game moved to the later board: its tables
  for the 3D hardware are still words low byte first, and it has the
  later board's copy device send them as they are and interrupt when
  done (`docs/hw/model3.md`, "What the later board's other games
  ask").
- `vs299a`, `vs299b` and `vs2v991` (Virtua Striker 2 '99, each with
  the '99 data; `vs299` and `vs29915` are only programs and take that
  data from `vs2v991`) run their attract mode
  on and on: a scoreboard in a stadium at night, a match, the title,
  the ranking, EXPLANATION FOR OPERATING. They ask a device the model
  does not have to turn a scrambled block into the teams' names, and
  go wrong on purpose when the answer is not the text they keep; the
  model gives them that text (`docs/hw/model3.md`, "A device that turns
  one block of words into another"). `vs299a`, `vs299b` and `vs2v991`
  take a coin and play a match the way `vs2` does (TEAM SELECT, the
  roster, Japan against the Netherlands, a goal and its replay) with
  the script below (`vs299b` with the later one: it shows the Japan
  warning first), nothing stopped. `vs299` with `vs2`'s data, which the
  launcher gave it until 2026-12-14, shows nothing but black for 6,000
  frames; with `vs2v991`'s it plays a match as they do.

- *Confirmed (by running them):* `vs2`, `vs215`, `vs215o` (with
  `vs215`), `vs29815` and `vs29915` (with `vs2v991`: `vs299`'s zip has
  only programs) each play a whole match from a coin: TEAM SELECT, the
  kick-off, two minutes and LOSS TIME, replays, TIME UP, CONTINUE?,
  GAME OVER and the attract mode again, with nothing stopped. `vs215`
  scored (1-1 with Colombia). A match runs at about 130 frames a second
  on the model against 500 in the menus.

```
make m3-boot SET=vs2 M3_STEPS=11111120000 M3_ARGS="--keys 800:coin1*4,1000:start1*4,1200:c0*4 --frames out/scratch/vs2 --frames-from 1900 --frames-every 130 --frames-most 16"
```

  `vs215o`, `vs29815` and `vs299b` show a warning first and take the
  coin later: `1500:coin1*4,1700:start1*4,1950:c0*4`.

  A state hash for later runs to compare with: `vs2` from reset, 2,400
  frames of the later board (`m3-boot vs2 --steps 6666672000
  --ppc-jit`), ends in `7ca8e8e435d542d4` (2026-12-14, twice the same).

## In the player

Each set in the player, unseen (`tools/hidden-play`, `remodel-play-m3`
with `--stats`, `--shot` and a `--keys` script: the coin, start and
`c0` as above, then from frame 1,900 the stick held right 50 frames in
90 and the three buttons in turn), 2026-12-14, on a
laptop:

| Set | Run | Speed | Board model a frame | Frames over a frame's time, the longest | Sound | The last picture |
|---|---|---|---|---|---|---|
| `vs2` | 200 s | 1.00 | 3.1 ms | 12, 29 ms | never dry | A whole match and back to the attract mode's EXPLANATION FOR OPERATING |
| `vs215` | 80 s | 1.00 | 1.9 ms | 1, 18 ms | never dry | A match, Colombia, 1:14 |
| `vs215o` (with `vs215`) | 95 s | 1.00 | 1.7 ms | 1, 18 ms | never dry | A match, Saudi Arabia, 1:13 |
| `vs29815` | 95 s | 1.00 | 1.9 ms | 0, 14 ms | never dry | A match, Saudi Arabia, 1:17 |
| `vs29915` (with `vs2v991`) | 80 s | 1.00 | 2.0 ms | 1, 20 ms | never dry | A match, Spain, 1:23 |
| `vs299a` | 100 s | 1.00 | 2.5 ms | 2, 26 ms | never dry | A match, the Netherlands, 1:05 |
| `vs299b` | 95 s | 1.00 | 2.0 ms | 2, 25 ms | never dry | A replay in a match against the Netherlands |
| `vs2v991` | 80 s | 1.00 | 2.1 ms | 2, 30 ms | never dry | A match, the Netherlands, 1:25 |
| `vs299` (with `vs2v991`) | 80 s | 1.00 | 2.1 ms | 2, 25 ms | never dry | A match, South Africa, 1:15 |
| `vs298` | | | | | | Stops at frame 1,567, as on `m3-boot` (`Illegal` at `0x0000_9270`; above) |

The "about 130 frames a second" of a match on `m3-boot` above is the
model's speed with nothing to wait for; a match needs 60, and the
board model's 2 to 9 ms a frame (the most in `vs2`'s TEAM SELECT and
kick-off, 2 to 4 ms through the rest of the match) leaves room. A hidden
window is hardly drawn, so this is the board model's and the lister's
time, not drawing's (`docs/hw/model3.md`, "How fast each set plays").

- *Confirmed (by running it):* the controls the player binds are the
  game's manifest (`crates/romset/src/games/model3_controls.rs`,
  `VS2`), the names the game's INPUT TEST gives (table below): the
  arrows, Z short pass, X long pass, V shoot; on a pad the d-pad or the
  left stick, A short pass, B shoot, X long pass; a second pad is player 2's, and start 2
  is the 2 key. Coin and start are C or 5 and Enter or 1. Remapped on
  the Esc menu's Controls page.
- *Confirmed (by running it):* the sound board plays all through a
  match, both SCSPs (304 and 753 key-ons in 60 s), with no music board
  (the set has none: the player has one level, `--sound-db`, 0 dB by
  default). The bytes `vs2`'s match sent, replayed with `m3-sound
  --sent-log`, make 150 s at -37 dBFS RMS (peaks -18 to -23) in every
  ten seconds; `vf3a`'s attract mode the same way is -27 dBFS RMS,
  peaks -9. *Unconfirmed:* whether `vs2` is meant to be ten dB quieter
  than `vf3a` (the sound settings of its test menu were not looked at);
  the model's volume is the board's.

### Faults seen in a match

Twenty-four pictures of `vs2`'s match above, five seconds apart
(`m3-boot --frames`, the software picture), and the player's shots
of the other sets:

- None new that is clearly a fault: the pitch, its lines, the players
  and their shadows, the ball, the hoardings, the stands and their
  flags, the floodlights, the `1P` and `COM` markers, the clock, the
  scores, the radar and the formation panels all look as they should.
- The radar (2D) is see-through: a goalkeeper close to the camera shows
  through it at a goal kick. May be right.
- At a goal kick with the players off the right of the screen, `1P`
  and `COM` are at the edge and a small black shape (a shadow?) at
  (480, 213). May be right.
- The strip of pitch under `CREDIT` in a replay (Unconfirmed, below)
  shows in `vs299b`'s too.
- `vs298`: its program ROM file's byte (below).

## Controls

| Control | What it is | Seen |
|---|---|---|
| Coin 1, start 1 | The cabinet's switches | A credit; TEAM SELECT |
| `c4`, `c5`, `c6`, `c7` | The stick: down, up, right, left | The cursor in TEAM SELECT; which goal the play goes to |
| `c0` | Long pass; chooses the team | `LONG PASS` in INPUT TEST |
| `c2` | Short pass; chooses the team | `SHORT PASS` in INPUT TEST |
| `c1` | Shoot; chooses | `SHOOT` in INPUT TEST, and over the tactics panel |
| `d0` to `d7` | Player 2's, the same way round | INPUT TEST; nothing in a match of one player |

`c3` and `d3` light nothing. INPUT TEST: `1250:test*5`, the service
button three times, the test button.

- *Confirmed (by running it, and from the scene's data):* over
  `SHOOT`, at the right of the tactics panel, a match has a gauge: a
  black box 64 by 16 points with a light blue bar in it, 12 high and
  36, 27 or 18 long in the kicks seen (`vs2` frame 3,040 of the match
  above; `vs215` frames 3,180 to 3,320). The two are 3D polygons as
  far off as each other, the box drawn first, and the model showed
  the box alone with specks of the bar until it let what is as far
  off as what is there go over it (`docs/hw/model3.md`, "Of two
  polygons as far off as each other"). What the bar measures (how
  long the button is held, at a guess) has not been tried.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/vs2.txt`
(`make m3-ram-pokes SET=vs2`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. They are `vs2`'s alone: every other version
(`vs215`, `vs215o`, `vs298`, `vs29815`, the `vs299` sets) has its own
program. `vs299a` has been looked at (below); the others have not.

The runs are `vs2`'s play-through script (`tools/m3-playthrough.sh vs2`,
added for this, `make m3-playthrough SET=vs2`): a coin, start, Japan,
then from the kick-off (frame 1,900 or so) the stick held right 50
frames in 90 and the three buttons in turn every 30 frames. It plays
Japan against Nigeria, 0-0, TIME UP near frame 9,900, CONTINUE?, GAME
OVER and the attract mode by frame 10,800. *Confirmed (by running it,
2026-12-18).*

- **Match clock never runs down** (`hold-clock`): RAM `0xff4e0`, a
  32-bit big-endian count of frames (60 a second), held at `0x1c20`
  (7,200 frames, 2:00). *Confirmed (by running it, 2026-12-18).* Found
  with `make m3-ram-search`: across frames 2400, 2460, 2520 and 3000 the
  only long that falls by exactly 60, 60 and 480 (`0x1aa1`, the HUD's
  1:54, at 2400). It is `0x1c20` from the kick-off and through the
  attract mode, stands still when play stops, and is -1 from TIME UP.
  - Held from power-on, the menus and the kick-off are the same picture
    for picture, the HUD shows 02:00 throughout and the match goes on
    past the plain run's TIME UP (to frame 13,000 seen). From frame 3,600
    the play differs from a plain run's: the computer's team plays by
    the clock, and in this run it scores twice.
  - The attract mode, with no controls, is the same picture for picture
    every 600 frames to 9,000 (with all three cheats held).
  - Run-ahead with it on (`make m3-run-ahead SET=vs2 CHEATS=hold-clock`, 2 frames ahead):
    1,266 frames compared, 0 differ.
- **Player 1 always has three goals** (`p1-goals`): RAM `0x103f5b`, a
  byte, held at 3. *Confirmed (by running it, 2026-12-18).* The goals
  are kept by side: the left-hand side's at `0x103f5b`, the right-hand
  side's at `0x103f6b`, and the byte after each (`0x103f5c`,
  `0x103f6c`) is the copy the HUD draws, made a while after a goal; the
  HUD redraws a side's number only when that side scores. Found by
  running: with the clock held, the computer (on the right) scores
  between frames 6,040 and 6,060, and a search for bytes that go up by
  one at each of its goals gives `0x103f6b`, its copy, `0x100782` and
  `0x10c770` (a long). Set to 3 just before the goal, only `0x103f6b`
  makes the HUD show 04, and set to 1 in a 0-0 run only it turns TIME
  UP's DRAW into a loss. Their neighbours (`0x103f6a`, `0x100781`,
  `0x10c76c`) held at 3 change nothing (DRAW). Started with start 2
  instead (the computer on the left), the computer's goals count at
  `0x103f5b`, 0x10 before.
  - Held from power-on (`--poke 0x103f5b:3:b@0-`), the HUD shows 03 from
    the kick-off, TIME UP shows 3-0, then the Tournament Roster and the
    next match (Russia), which starts at 03.
  - Player 1's own goals do not add to it, the byte being held. It is
    the left-hand side's: player 1's in a game started with start 1.
  - The attract mode is the same picture for picture (above).
  - Run-ahead with it on (`make m3-run-ahead SET=vs2 CHEATS=p1-goals`, 2 frames ahead):
    1,266 frames compared, 0 differ.
- **The other side's goals don't count** (`no-goals-against`): RAM
  `0x103f6b` (above), held at 0. *Confirmed (by running it,
  2026-12-18).* With the clock held to frame 9,000 so that the computer
  scores twice, held from power-on its goals do not count: the HUD shows
  00 (at a later goal its copy shows 01 for a moment, then 00 again) and
  the match ends 0-0. A draw is still CONTINUE?, so this keeps player 1
  from losing by goals, not from a draw.
  - The attract mode is the same picture for picture (above).
  - Run-ahead with it on (`make m3-run-ahead SET=vs2
    CHEATS=no-goals-against`, 2 frames ahead): 1,266 frames compared, 0
    differ.
- Not tried: a game of two players (the cheats go by side), a game
  started with start 2, a penalty shoot-out, and the later rounds of
  the tournament.

### `vs299a`

*Confirmed (by running it, 2027-01-02)*, with `vs2`'s play-through keys,
which play Japan against the Netherlands, 0-0, TIME UP near frame 10,000
(`crates/romset/src/games/pokes/model3/vs299a.txt`):

- **Match clock never runs down**: RAM `0xfa798`, as `vs2`'s. The only
  long that follows the HUD at frames 2400, 3000 and 4000. Held from
  power-on, the menus and the kick-off are the same picture for picture,
  the HUD shows 02:00 and the match goes on to frame 28,000, the computer
  scoring five times.
- **The other side's goals don't count**: RAM `0x105c72`, a byte, held at 0.
  The HUD shows 00 past frame 23,000 where five goals stood without it.
- The attract mode, with no controls, is the same picture for picture
  every 600 frames to 9,000 with both held. Run-ahead with both on
  (`m3-run-ahead vs299a --ahead 2 --check`): 1,266 frames compared, 0 differ.
- Player 1's own count of goals was not found: held at 3, `0x105c70`,
  `0x105c71` and `0x105c62` change nothing.

## The other board

*Confirmed (by running the play-through, 2026-12-19):* `vs2` writes to
`0xFE04_0010` the same bytes as `vf3a`'s OUTPUT TEST's CLEAR CHECK
(`0x1F`, `0x3F`, `0x5F`, `0x7F`, `0x97`, `0x9F`, `0x8F`), about 700,000
times over frames 126 to 131 of its start-up and 60 times more in
12,000 frames, with `0x90` and `0xA1`; nothing at all from the kick-off
to the time-up, goals included. So nothing a pad's rumble could follow
(docs/force-feedback.md, section 11.1). What the board is: unknown.

## Bezel signals

- *Confirmed (by running the play-through, 2026-12-29):* the lamps port
  read 0 at every sample (every 50 frames to 12,000), attract included: no
  lamps to show.
- *Confirmed (by running it, 2027-01-02):* the match clock (the cheat's
  word, `0xff4e0`; `vs299a`'s `0xfa798`) says when a match is on: it stands
  at `0x1c20` until the kick-off and is -1 from TIME UP. In 20,000 frames
  of attract, read every 50, both sets' read 0 and `0x1c20` only. The
  signal tables (`signals/model3/vs2.txt`, `vs299a.txt`) have that gate and
  the time left. The other versions have none.

## Wide views: the stands

*Confirmed (2027-01-02, by running `vs2`):* the stands are in 20 parts
round the pitch, and each frame the game sends the board only the parts
its 4:3 view can see. The flags are 20 bytes at `0x1037e4` (and 20 more
at `0x1037f8` for a second set of parts), written by the loop at
`0x53d74`; the routine at `0x52014` tests a part's spheres against the
view (left, right, bottom, top, then in front), and ten places call it.
In a wider picture whole parts came and went at the old 4:3 edges,
through most of the attract mode. With the branches for the left and the
right edge (`0x52140`, `0x52154`) taken out, the stands go on to both
edges: a picture every 12 frames over frames 780 to 2,050, and every 30
over the first 40 seconds of a match, both 210 points wider a side. The
player does that while the picture is wider than 4:3
(docs/hw/model3.md, "Wider pictures").

`vs215` and `vs215o` have the same routine at other addresses (the two
branches at `0x51574` and `0x51588`, and at `0x511d8` and `0x511ec`), the
same fault and the same change. The '98 and '99 programs have other code
and draw their stands to the edges as they are (`vs29815`, `vs299`,
`vs299a`, `vs29915`, `vs2v991`: a picture every 40 or 50 frames over the
start of the attract mode). *Not checked:* `vs298`, which stops before its
attract mode's match, and `vs299b` past its first scene.

## Wide views: the HUD

*Left in the middle (2026-12-31;
docs/hw/model3.md, "Wider pictures"):* a match has the pitch in layer 0
and the HUD's 3D parts in layer 1: the minimap's dots, the power gauge
by `SHOOT`, and the `1P`/`COM` tags over the players. With the HUD at
the edges from layer 1 (play: models in layers 0 and 1) the scores and
flags go to the top edges, the clock and the minimap stay in the
middle, the `Offensive`/`Normal`/`Defensive` strips go to both bottom
edges, mirrored, and `INSERT COIN` to the right. The tags: moved by
their own third they leave their players (2,130 to 2,250); kept in
place they stay on them, but a tag drawn at the 4:3 picture's edge for a
player beyond it goes with what lies there to the wide picture's edge
(5,333; 7,733), and would jump back to its player as he comes into the
4:3 picture.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9.

## Unconfirmed

- In a replay a strip of the pitch two lines high shows in the black
  bar along the bottom, at lines 374 and 375, where `INSERT COIN` has
  blinked off (columns 44 to 55). Looked into, and it is what the
  game's data gives on the model as it is: the bars are layer 0 of the
  2D device, black tiles in rows 0 to 2 and 44 to 47 with every line's
  word `0xFFFF_FFFF`; the text's cells in rows 45 and 46 (lines 360 to
  375) are rubbed out with the see-through tile; and behind them the
  game draws a black polygon in a view of layer 1, 4,960 by 160 at
  (0, -1740, -8175.5) where ten units are a line, so on lines 358 to
  373, the same through both replays seen. A strip sixteen lines high
  under two rows of text two lines lower looks meant to lie under them,
  which would have the 3D picture two lines lower against the 2D
  layers than the model has it. Nothing else found says so (`lostwsga`'s
  black bars, 3D, are 58 lines top and bottom as they are), so the
  model is left alone.
  Looked into again, with more of the data, and it still reads as the
  game's own. The 2D device's registers have nothing in them for it
  (layer 0's scroll is 0 down and across; only layer 2, the sky's,
  is scrolled), and the view's rectangle is the whole screen, 496 by
  384 from (0, 0), its centre at a half. The polygon is exact across
  (0 to 496) and two lines up from the cells down (358 to 374 against
  360 to 376). The text's own tiles show how the rows are made: a
  letter's cell is see-through in its top four lines and black behind
  the letter in the twelve below, a blank's cell (tile `0x0020`, the
  one the game clears the rest of the screen with) is see-through
  throughout, and so are single points at the letters' corners; so
  the strip shows only where a cell is blank, and as green specks
  at the letters' corners. `vs215` on the first board and `vs299a` have the
  same strip on the same two lines (`vs299a`'s letters are other
  tiles, the polygon is the same). Against a 3D picture two lines
  lower: at the kick-off the arrows of `1P` and `COM` (3D, layer 1)
  point at the two teams' panels (2D): the first arrow's middle is at
  line 147.0 and its panel's at 148, the second's at 228.0 and its
  panel's at 228, so one pair is a line off the same way and the
  other is exact as the model has it; and in `scudj` the view its
  CONDITION panel's markers are drawn in is the rectangle from (400,
  112), 80 by 80, and the panel's mesh on the 2D layer is 80 by 80
  from line 112 exactly (`docs/games/scud.md`). So the two pictures
  line up where a game is exact about it, and the strip is two lines
  the game leaves; whether a cabinet's monitor shows the screen's
  last lines at all is another matter, and not known.
- In a replay from above each player has several long shadows (four
  floodlights?), and in a goal kick the keeper's shadow lies well to
  one side of him. May be right.

- *Confirmed (from its code and by running it):* `vs298` stops 1,567
  frames in for one byte of the program ROM the model was given. The
  instruction at `0xFFEA_FC1C` (RAM `0x000A_FC1C`) is `4BF6005D`, a
  call to `0x0000_FC78`, the middle of the routine that checks the
  chips' IDs; that reads through a register that is not its own, calls
  the error routine, which takes a text for an address, and the fault
  handler runs over the low RAM. The five other places that pass the
  same two numbers (`0x2BD`, `0x2F`) call `0x0001_6F78`, which from
  there is `4BF6735D`, and `vs29815`, the same program for the first
  board, calls one routine from all six. The byte is at `0xABF07` of
  `epr-20917.17`: `0x00` where the code wants `0x73`. With that byte
  changed in a scratch copy `vs298` runs its attract mode (the
  line-ups, the title `VERSION '98`, the ranking, a match, the how-to-
  play page), 6,000 frames, nothing stopped; a match from a coin was
  not tried. Whether the chip itself reads so or only this file is
  not known: the model loads what it is given and changes nothing.
- Its settings: nothing tried. A match of two players: not tried.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"). Ids at `0x08`: `vs2` `19 A2 83
01`, `vs215` and `vs215o` `19 A2 80 01`, `vs29815` `19 A2 86 01`,
`vs298` `19 A2 87 01`, `vs29915` `11 AA 62 03`, `vs299` and `vs299a` `11
AA 63 03`, `vs299b` `11 AA 65 03`, `vs2v991` `11 AA 67 03`. The same
bytes in every version: DIFFICULTY `0x1E` (EASY 0 - HARDEST 3), ADVERTISE
SOUND `0x1F`, BILLBOARD `0x20`, VIRTUAL TIME `0x21` (REAL 2, 2 HOURS 0, 4
HOURS 1), ONE MATCH MODE `0x23`, TIME SET 1P `0x27` and VS `0x26`
(1'15" 0 - 3'00" 7), V GOAL SYSTEM 1P `0x29` and VS `0x28` (OFF 0, 0'15"
- 1'00" 1-5, FREE 6), PK SYSTEM 1P `0x2B` and VS `0x2A` (OFF 0, 3, 4, 5
MEMBERS 1-3, REAL PK 4), COIN/CREDIT SETTING `0x16` (#27 FREE PLAY),
and (2026-12-29) COIN CHUTE TYPE `0x0F` and CREDIT TO START and CONTINUE
(`0x0E`/`0x10`, `0x11`/`0x13`, the pair's place at `0x22`) (docs/games/scud.md, "The coin pages of the Model 3 tables").
COUNTRY `0x19`: '98 versions EXPORT 0, U.S.A. 1; '99 versions U.S.A. 1,
EXPORT 2; no row where it is JAPAN and never changes (`vs215o`,
`vs29815`, `vs298`, `vs299b`). The table is
`crates/romset/src/games/opsettings.rs`.
