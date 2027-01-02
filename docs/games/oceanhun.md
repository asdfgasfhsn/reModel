# `oceanhun`

## What's known about `oceanhun`

The Ocean Hunter, on the later Model 3 board: two guns on mounts.
It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here is from the game's code and from runs on the
model.

- *Confirmed (by running it):* from a blank EEPROM it shows its
  warning, SEGA's logo among fish, and an attract mode in 3D: the
  seven seas, the hunter's ship, the monsters' bounties on posters
  (`Leviathan`, `Kraken`, `Charybdis`), a shark's jaws, a diver, under
  `INSERT COIN(S)` and `2 CREDITS TO START`: 8,273 triggers in 4,800
  frames.

```
make m3-boot SET=oceanhun M3_STEPS=13333344000 M3_ARGS="--frames out/scratch/oceanhun --frames-from 300 --frames-every 230 --frames-most 20"
```

- Its data ROMs are 8 MB chips in sockets 5 to 16, none in 1 to 4; the
  model reads them as it reads `daytona2`'s bigger chips, and the game
  runs, which is all that bears it out.

- What it needed: the block device's memory to read back what is
  written to it, and the stand-in to find the copyright text it keeps
  right before its scrambled block (`docs/hw/model3.md`, "The block
  device's text, kept without lengths"). Without them its text layer
  filled with random letters and it wrote random words over its RAM
  until it faulted, 340 frames in.

- *Confirmed (by running it):* it plays from two coins. Four coins 40
  frames apart from frame 1,500, `start1` at 1,700 and 1,760, both
  shots (`c0+c1`) every 8 frames from 1,800 and `start1` every 300
  from 2,000, the guns at `80` on all four dials: the title, the
  balloon over the sea, the dive, a reef with sharks, a moray, the
  `White Death` with its life bar, `CONTINUE?` counting down, and on
  with the coins left.

```
K=1500:coin1*5,1540:coin1*5,1580:coin1*5,1620:coin1*5,1700:start1*5,1760:start1*5
for f in $(seq 1800 8 5400); do K=$K,$f:c0+c1*3; done
for f in $(seq 2000 300 5400); do K=$K,$f:start1*4; done
make m3-boot SET=oceanhun M3_STEPS=15000012000 M3_ARGS="--dials 80,80,80,80 --keys $K --frames out/scratch/oceanhun --frames-from 1650 --frames-every 150"
```

- *Confirmed (by running it, 2026-12-20):* no link setting in its menus:
  GAME ASSIGNMENTS (seven services down from EXIT) has CABINET TYPE DELUXE
  or STANDARD, COUNTRY, DIFFICULTY, ADVERTISE and CONTROLLER REACTION
  (NORMAL, OFF, STRONG). With the network board modelled (`m3-boot
  --net-board`) it runs and never starts the board.

## Revision A: `oceanhuna`

`epr-21114a.17` to `epr-21117a.20`, a program from other dumps of the sets, for
`oceanhun` (`docs/hw/model3.md`, "Other dumps of the sets"),
added 2026-12-29 as the set `oceanhuna`: its own four program chips,
the rest `oceanhun`'s. The loader opens it from an `oceanhuna.zip` of
the four chips or from those dumps' `oceanhun.zip` as it is. Its
program differs from `oceanhun`'s in about a sixth of its bytes.

- *Confirmed (by running it, 2026-12-29):* it runs and plays as
  `oceanhun` does by the play-through's script (`oceanhun`'s keys, 12,000
  frames with `--ppc-jit`): the warning, the attract mode, the dive
  (sharks, the reef, the `White Death`), `CONTINUE?`, `GAME OVER`,
  `RANKING` and the attract mode again, each within a few frames of
  `oceanhun`'s; its test menu is `oceanhun`'s item for item (no revision
  text on it). Nothing different was seen.
- *Unconfirmed:* what revision A changes.

```
make m3-playthrough SET=oceanhuna ROM=DIR EVERY=300   # DIR holding oceanhuna.zip and oceanhun.zip, or those dumps' oceanhun.zip
```

- *Confirmed (by running it, 2026-12-30):* `oceanhun`'s tables fit
  its program, so it shares them: the life words and the players'
  gates at the same addresses in the same two-player run (and 0 at
  every sample of a run with no input), the same lamp bits (the start
  lamps `0x0C` with a credit, the reactions `0x10`, `0x20`, `0x40`,
  `0x80`), the cheats' attract pictures the same with them held, and
  its kept file's record the same id and bytes (`10 A1 60 03`; a new
  cabinet's record matches `oceanhun`'s byte for byte). Its bezel
  signals, cheats, rumble and cabinet settings are `oceanhun`'s.
## Controls

Seen in the test menu's INPUT TEST (`test` opens it at EXIT, `service`
three times to INPUT TEST):

| Control | What it is |
|---|---|
| Dials 0 and 2 | Player 1's mount, yaw and pitch (`aimx`, `aimy`) |
| Dials 1 and 3 | Player 2's |
| `c0`, `c1` | Player 1's left and right shot |
| `d0`, `d1` | Player 2's |
| Coin, start 1 and 2, service, test | The cabinet's |

In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse and
gamepad"): the mouse aims player 1's mount, its left and right buttons
(or Z and X) the left and right shots; on a pad the sticks aim,
LT or X the left shot, RT or B the right, a second pad player 2's.

**Where the sight goes** (*confirmed by running it, 2026-12-30*). The
test menu's VOLUME ADJUSTMENTS calibrates each mount (1P and 2P PITCH
and YAW, MIN, MAX and NOW). A new cabinet is uncalibrated, and the game
then takes the dials from `0x40` to `0xC0`, holding the sight at the
picture's edge past them. Within that, the sight does not move in step
with the dial: player 1's sight was found across the picture at each
dial value 8 apart (two runs differing in the other dial only, the
sight's pixels the difference), from 34 points at `0x40` through 205 at
`0x80` to 443 at `0xC0`, and down from 342 at `0x40` to 47 at `0xC0`
(higher is up). Player 2's mount looks from the other side: its sight
across is player 1's mirrored (`0x50` at 125, `0x80` at 290), down the
same. Calibrated over `00` to `FF` the curve keeps its shape over the
whole range. The sight follows a dial with some lag (it eases in over
30 frames or more).

So the controls (`model3::controls::OCEAN_ACROSS`, `OCEAN_DOWN`,
`Sight::Curve`) give each mount's dial by those curves, 17 points from
edge to edge: where the mouse (or the stick) points, the sight comes
to rest, on a new cabinet's calibration. At rest both mounts point at
the picture's middle (dials `8F`, `71` across and `88` down). A
cabinet calibrated otherwise in the test menu moves the sight off the
pointer; *Not yet checked:* nobody has played them by hand.

## Play-through

`make m3-playthrough SET=oceanhun` (`tools/m3-playthrough.sh`),
2026-12-15: two coins (one credit), start, both shots every 8 frames,
the mounts at the middle; 12,000 frames with `--ppc-jit`, a picture
every 60 triggers. *Confirmed (by running it; every picture looked
at):*

| Frames | What is on the screen |
|---|---|
| 0-1,548 | Black, the warning, the attract mode |
| 2,344-4,517 | The dive: sharks, the reef, a moray, the `White Death` and its life bar |
| 5,387 | `CONTINUE?` counting down |
| 6,286 | `RANKING` |
| 7,088-11,234 | The attract mode again (the bounties, the seas, the title, how to play) |

So a game runs from a coin to its end and back to the attract mode.

- Pictures: the sea's backdrop (below) is a reading; nothing else seen.
- Sound: quiet (below): -47 to -53 dBFS a 15 s stretch, the loudest
  point 1,409; by the program's own levels (below, 2026-12-15). Since
  2026-12-29 the player raises it 20 dB (below).
- Speed: 0.98 of the board's speed, under load (2026-12-14,
  `docs/hw/model3.md`, "How fast each set plays"); not run again on a
  quiet machine.
- *In the player (2026-12-30, unseen, `tools/hidden-play` 150 s with
  the play-through's keys and `--stats`):* 8,920 frames at 0.99 of the
  board's speed, 1.4 ms of the board model a frame, none over a frame's
  time. The sound ran dry every 15.5 s or so, as `vf3a`'s does in a
  hidden window (the hidden workspace's redraws, not the game).
- Run-ahead (`m3-run-ahead`, 2 frames, both life cheats held; and
  `oceanhuna` with `p1-life`): 750 frames compared with a plain run, 0
  differ, each. The JIT's scout (`m3-hitch`, 4,400 frames): no frame
  over a frame's time in any session; the longest 16.2 ms in a first
  session, 9.9 ms with the scout.
- So by script and unseen in the player it plays from a coin to its
  end and back; its sound is quiet by its own levels, which its level
  in the player (+20 dB) makes up.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/oceanhun.txt`
(`make m3-ram-pokes SET=oceanhun`; docs/cheats-model3.md), for
`oceanhuna` too.

- **Player 1's life stays full** (`p1-life`): RAM `0x1fc9d0`, an IEEE
  single, held at 30.0, what a game starts with: the three balls of the
  HUD's LIFE are 10 each (20.0 with two, 10.0 with one, 29.0 after a
  graze). *Confirmed (by running it, 2026-12-30).* Found with `make
  m3-ram-search` on the play-through's dive: the only words that stood
  still between hits and fell as the HUD lost a ball (30.0, 20.0, 20.0,
  10.0, 10.0 at frames 2,800 to 5,000); `0x21161c` is a copy the game
  makes from it. Held from power-on (`oceanhun` and `oceanhuna`) the
  warning and the attract mode are the same pictures (frames 700 to
  1,650), and player 1 keeps three balls through the dive, the `White
  Death` and on into the sunken ship (frames 8,000 and 10,000), where
  the plain run's game is over by 5,400.
- **Player 2's life stays full** (`p2-life`): `0x1fc9d4`, the next word
  (copy `0x2116f8`). *Confirmed* in a two-player run (four coins, both
  starts, both shooting): without it player 2's game is over at 3,800,
  with both held both play on past 6,000.

## Rumble

*Confirmed (by running it, 2026-12-29 and 2026-12-30):* each mount's
CONTROLLER REACTION is two bits of the lamps port (below): one held
through the player's game (`0x10`, `0x20`) and one that pulses with the
shots (`0x40`, `0x80`), a few frames on, a few off. GAME ASSIGNMENTS'
CONTROLLER REACTION OFF lights neither in play; STRONG lights the same
bits as NORMAL. So the player's rumble (`romset::feedback::FfProtocol::
LampPulse`, bit `0x40`, `games::m3_force_feedback`) reads the lamps
byte a frame at a time and gives player 1's pulse as a kick of 4/7 on
the pad. *Unconfirmed:* the kick's strength (a guess), what the mount's
motor does with the held bit, and player 2's on a second pad (the
player's rumble is player 1's).

## Link play

None: the test menu has no network page, and the game runs no link.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/oceanhun.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`), for `oceanhuna` too. It has the players'
gates and life (2026-12-30), lamps and gun outputs: a lamp's `REG` is
`0x14`, the lamps port (`make m3-ram-show`'s `0xf0040014:b`, the byte last
written to it). Found 2026-12-29, frames counted from power-on.

- *Confirmed (OUTPUT TEST, four services from EXIT, test; service moves to
  a line, test turns it on and off):* 1P START LAMP `0x04`, 2P START LAMP
  `0x08`; 1P CONTROLLER REACTION holds `0x10` and pulses `0x40` (`0x50` and
  `0x10` by turns), 2P CONTROLLER REACTION holds `0x20` and pulses `0x80`.
- *Confirmed (by running the play-through, read every 6 frames):* both
  start lamps blink with the credit (`0x0C`, 1,592 to 1,688); `0x10` is held
  all through player 1's game (2,084 to 5,090) and `0x40` pulses every 24
  frames while the gun is worked, not in the scenes between.
- *Confirmed (by running it, 2026-12-30):* `gate.p1` is `0x1fc986` (a
  halfword), 1 from the start press (1,760) through the dive, the last
  life's loss (5,090) and the `CONTINUE?` count, 0 once it is over and
  at all 79 samples of a 20,000-frame run with no input; `gate.p2` is
  `0x1fc98a`, as player 1's (1 to 3,800 in the two-player run).
  `game.health.p1` and `.p2` are the cheats' life words (0 to 30), and
  `event.hit.p1`/`.p2` fire as they fall, the last hit inside the gate.
- The table has `lamp.start`, `lamp.start2`, and `out.motor1`/`out.motor2`
  on the pulsing bits `0x40` and `0x80`. *Unconfirmed:* which of a
  reaction's two bits drives the gun's motor (the pulsing one follows the
  shots), and player 2's in play (the run had one player).

## No trigger flash

*Confirmed (by running it, 2026-12-29):* a shot shows no white or
light frame. Every frame of the play-through's dive was drawn (`m3-ram
show --shots`, frames 2,400 to 2,700, both shots held 3 frames in
every 8) and their mean brightness compared frame to frame: no jump of
a frame. The aim comes from the mounts' dials, and the game touches no
gun board's port (no access outside the model's map besides the ones
every later-board set makes), so it has nothing for the player's
Trigger flash setting (`docs/play.md`) to hide.

## Wide views: the HUD

*Left in the middle (2026-12-31):* with the HUD at the edges the
bottom line (the lives, the shots, `CREDIT(S)`) is one line across the
screen, which the shared rules keep in the middle, and the boss's name
stays with the top; what moves is a cut-scene's subtitle by the right
side (4,429). Nothing gained, so its HUD stays as the board draws it.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9 (play: models in layers 1 and 3).

## Unconfirmed

- Under water the picture was black between the surface and the sea
  bed (frame 2,550 of the run above: no polygon at 248, 200, all four
  2D layers clear there), and over the sea a black band lay between
  the sea's far edge and the sky (frame 1,300). Every view has `0xFF`
  in the low byte of word 32, which the model now reads as how much
  of the view's haze colour is where it has no polygon (the sea's
  teal under water, the haze's blue over it): `docs/hw/model3.md`, "A
  view's backdrop". The rule fits these scenes and `harley`'s fade;
  that the board does it so is not confirmed.
- Its sound board has two more sample chips than the two-chip sets,
  in sockets 23 and 25 (`mpr-21095`, `mpr-21097`). *Confirmed (by
  running it, 2026-12-15):* they are loaded, as the second bank the
  latch's bit 4 chooses (`docs/hw/model3.md`, "The sound board"; the
  loader took 22 and 24 only when this was first written): 16 MB of
  samples, 110.9 million reads of them in a 200 s play-through.
- Its sound is quiet: the play-through's 17,489 bytes of commands
  through `m3-sound` give -47 to -53 dBFS a 15 s stretch, the loudest
  point 1,409 of 32,767, where `vf3a` has -26 to -32 and 12,314. Only
  the first sound chip keys notes on (3,278; the second none).
  *Confirmed (by running it and from its sound program, 2026-12-15):*
  the program's own levels make it so (`docs/hw/model3.md`, "Why
  `oceanhun` and `skichamp` are quiet"): its slots have total levels of
  `0x21` to `0x5C` (most `0x44`, 25.5 dB down) and direct sends of 2 and
  3 (30 and 24 dB down), it loads no effect program (its table of them
  at `0x60_8000` is empty) and sends nothing into one, and its songs name
  the first chip only. It sends the full master volume (`A0 01 7F`) and
  no level offset. Nothing missing in the board model was found. *Not
  listened to;* whether a cabinet is as quiet is the amplifier's.
  *Confirmed again (2026-12-29):* its sound program is `eca`'s driver
  byte for byte with its own data, every byte sent reaches it, its
  four scenes load no effect program, and its menus have no sound
  level; -49.8 dBFS over the play-through where `vf3a` has -29.9
  (`docs/hw/model3.md`, "Why `oceanhun` and `skichamp` are quiet",
  "Looked at again").
- *Its level in the player (2026-12-29, decided):* +20 dB
  (`romset::games::model3`, `OCEANHUN`'s `level`), added to the boards'
  mix as a Model 2 game's level is, under the player's Volume
  (`docs/hw/model3.md`, "Why `oceanhun` and `skichamp` are quiet", "The
  level each set plays at"). Measured with `m3-sound`: the play-through
  -49.8 to -29.8 dBFS, its loudest point 1,409 to 14,090 of 32,767; the
  first 60 s of the attract mode -51.4 to -31.4, 982 to 9,820; `vf3a`'s
  attract mode -27.8 and the play-through -29.9. Nothing clips.
  *Unconfirmed:* not listened to.

## Cabinet settings

*Confirmed (by running it, 2026-12-28):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"), id `10 A1 60 03`. DIFFICULTY
`0x1F` (EASY 0 - HARDEST 3), ADVERTISE SOUND `0x1E`, CONTROLLER REACTION
`0x25` (OFF 2, NORMAL 1, STRONG 0), COIN/CREDIT SETTING `0x16` (#27 FREE
PLAY). Left out: CABINET TYPE (`0x0C`, with `0x14` and `0x15`).
*Confirmed (by running it, 2026-12-29):* its coin page offers 15
settings for one chute, written with the MANUAL SETTING counts beside
them (`0x12`, `0x14`, `0x15`, `0x17`, which the menu sets on any save, a
new cabinet holding 2 and 2 at `0x14`-`0x15`: the game goes by the number,
one coin giving one credit under #1), and "2 CREDITS TO START 1 CREDIT
TO CONTINUE" (`0x0E`, `0x11`: 1/1, 2/1, 3/1, 3/2) (docs/games/scud.md, "The coin pages of the Model 3 tables"). The
table is `crates/romset/src/games/opsettings.rs`.

*Confirmed (by running it, 2026-12-30):* `oceanhuna` keeps the same
record, id and bytes (a new cabinet's is `oceanhun`'s byte for byte),
so it has the same table; `make m3-operator-settings-test` boots it
with each row patched.

## The painted story in a wide picture

*Confirmed (by running it at 21:9, 2027-01-02, frames 1,400 to 1,650):* the
story's painting is made of polygons that end a little past the 4:3 screen,
with white beside them, and thin lines run along the edges of the poster's
see-through pieces, inside the 4:3 screen too. *Not looked into:* whether
the board shows the lines.
