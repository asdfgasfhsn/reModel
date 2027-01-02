# `vf3a`

## What's known about `vf3a`

Virtua Fighter 3, on the first Model 3 board. It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here is
from the game's code and from runs on the model.

- *Confirmed (by running it):* it boots from a blank EEPROM through its
  warning and logo screens into its attract mode, takes coins and a
  start, and shows its character select. Two coins make a credit pair
  (`Credit 2/2`) with the defaults a blank backup memory gets.
- *Confirmed (by running it):* a credited game plays. With a punch to
  pick the first character and the buttons worked blindly from then
  on, the screens show the stage, `Round 1`, both life bars and the
  clock running down, hits landing, `K.O.`, the replay and the next
  round, for 2,500 frames. Which character and opponent it is, and how
  the rounds go, changes with the model's timing, the buttons being
  worked blindly: the same keys have given an Akira mirror match won
  in Round 1 and a first match against Jacky that goes to Round 2.
  (The black slabs the first pictures of it
  had in the ring were stage models on nodes that reach nowhere:
  `docs/hw/model3.md`, "A node's last word".)
- *Confirmed (by running it):* `vf3`, the set with its own program
  chips (added 2026-12-13), runs as `vf3a` does with nothing more: the
  warning, the logo, attract fights with `Credit 0/2`, and from two
  coins, a start and the first player's buttons (`c0`, `c1`, `c0+c6`)
  pressed in turn every 23 frames up to frame 4,300 (the line below
  has the first six) a fight against Jacky through
  `K.O.`, the replay, Round 2 and `You Win!` (4,400 frames). Its
  controls are `vf3a`'s (`controls.rs` names the family by `vf3`).

```
make m3-boot SET=vf3 M3_STEPS=7333339200 M3_ARGS="--keys 1300:coin1*4,1340:coin1*4,1400:start1*4,1500:c0*5,1523:c1*5,1546:c0*5,1569:c0+c6*5,1592:c1*5,1615:c0*5 --frames out/scratch/vf3 --frames-from 1350 --frames-every 130 --frames-most 24"
```

- *Confirmed (by running it):* the test switch opens its test menu
  (CPU MEMORY TEST, VIDEO MEMORY TEST, BOUNDARY SCAN TEST, INPUT TEST,
  OUTPUT TEST, SOUND TEST, C.R.T. TEST, TIMER TEST, GAME ASSIGNMENTS,
  COIN ASSIGNMENTS, BOOKKEEPING, VS DIAGRAM, BACKUP DATA CLEAR, ALL
  INITIALIZE, EXIT). Service moves down the list, test selects; the
  cursor starts on EXIT.

## Revision D: `vf3d`

`epr-19227d.17` to `epr-19230d.20`, a program from other dumps of the sets, for
`vf3` (`docs/hw/model3.md`, "Other dumps of the sets"), added
2026-12-29 as the set `vf3d`: its own four program chips, the rest
`vf3a`'s (the same chips as `vf3`'s and `vf3c`'s). The loader opens it
from a `vf3d.zip` of the four chips or from those dumps' `vf3.zip`
as it is. Its program differs from `vf3`'s (revision C) in about a third
of its bytes.

- *Confirmed (by running it, 2026-12-29):* it boots as `vf3` does: the
  warning, `SEGA Presents`, attract fights, and its test menu is `vf3`'s
  item for item (no revision text on it). It plays from two coins by
  the play-through's script (`vf3a`'s keys): `FIRST MATCH`, a fight
  through `K.O.`, `You Win!`, stage 2 and its rounds, 9,000 frames with
  `--ppc-jit`. With the same keys `vf3` and `vf3a` met Jacky first and
  `vf3d` Akira (an Akira mirror match won, then Sarah); the opponent
  moves with the timing of the blind keys (above), so that is not
  shown to be the revision's.
- *Confirmed (2027-01-01):* it keeps `vf3a`'s words: both players' health, the round clock, the rounds won and the
  fight's gate read as they should through the play-through's first fights, and its settings record is `vf3a`'s
  (`make m3-operator-settings-test SETS=vf3d`). So it shares the cheats, bezel signals, named values and cabinet
  settings.
- *Unconfirmed:* what revision D changes.

```
make m3-playthrough SET=vf3d ROM=DIR EVERY=300   # DIR holding vf3d.zip, or those dumps' vf3.zip, and vf3a.zip
make m3-boot SET=vf3d ROM=DIR M3_ARGS="--keys 900:test*4 --frames out/scratch/vf3d --frames-from 1000 --frames-every 100 --frames-most 4" M3_STEPS=2500000000
```

- Its per-program tables are not given it yet: no bezel signals, cheats,
  cabinet settings are mapped to it (each title's are by RAM or
  backup addresses of its own program, unchecked on this one), so it
  plays without them. *Unconfirmed:* whether those addresses moved.
## Controls

From the game's INPUT TEST table (bit list at `0x30E6C`, labels at
`0x30DD4`) and the routines that use the bits. All read 0 while held.

| Port | Bit | Switch |
|---|---|---|
| `0xF004_0004`, the cabinet's set | 0-5 | Coin 1, coin 2, test, service, start 1P, start 2P |
| `0xF004_0008` (1P) | 0, 1, 2, 3 | Punch, kick, guard, escape |
| | 4, 5, 6, 7 | Down, up, right, left |
| `0xF004_000C` (2P) | 0-7 | As 1P |
| `0xF004_0018` (DIP switches) | 7, 6 | Both on, and a 13-press code with service held, turn a debug mode on (code at `0x284D4`, not tried) |

In `m3-boot --keys` these are `c0`-`c7` (1P) and `d0`-`d7` (2P):

```
make m3-boot SET=vf3a M3_STEPS=3400000000 M3_ARGS="--keys 1300:coin1*4,1340:coin1*4,1400:start1*4 --screen out/scratch/vf3a.png"
make m3-boot SET=vf3a M3_STEPS=2000000000 M3_ARGS="--keys 900:test*4 --screen out/scratch/vf3a.png"
```

A fight to watch, the buttons worked blindly (a punch, a kick, a
punch, a punch with right, a kick, a punch, every 23 frames): it gives
Akira against Jacky, a round that Jacky wins (the replay near frame
3,400, `K.O.`) and `Round 2` by frame 3,900.

```
K=1300:coin1*4,1340:coin1*4,1400:start1*4
K=$K$(i=0; for f in $(seq 1500 23 4299); do set -- c0 c1 c0 c0+c6 c1 c0; shift $((i % 6)); printf ',%s:%s*5' $f $1; i=$((i + 1)); done)
make m3-boot SET=vf3a M3_STEPS=6200000000 M3_ARGS="--keys $K --frames out/scratch/vf3a --frames-from 2000 --frames-every 210 --frames-most 8"
```

The same keys play `vf3c` (`SET=vf3c PARENTS=vf3a`: `FIRST MATCH`, `VS
JACKY`, the fight, `K.O.`) and `vf3tb` (teams of three, in a hall).

`--frames DIR` with a script that goes on to `1560:c0*4` (a punch at
the character select) and then presses buttons draws a fight.

- *Confirmed (by running them):* a game goes on from match to match.
  Blind attacks every 23 frames win: Jeffry reached stage 6 (Jacky,
  Wolf, Sarah, Jeffry, Lau, Taka-Arashi), on ten stages in all, with
  K.O., the replay, the win pose, `You Win!` and NEXT MATCH, and losing
  gives `You Lose`, `Continue? 9..0`, the score, `Game Over` and the
  attract mode. In the choice of fighter `c6` and `c7` move right and
  left, `c4` down a row and `c0` chooses; start 2 in a fight brings a
  second player (`d4`, `d6`, `d0`) and a match of three rounds in a
  cave. `vf3c` and `vf3tb` (each with `vf3a`) fight the same way,
  `vf3tb` in teams of three.

## Play-through

`make m3-playthrough SET=vf3a` (`tools/m3-playthrough.sh`), 2026-12-14:
two coins, start, a punch to choose, then the six blind buttons every 23
frames to frame 7,000, 9,000 frames with `--ppc-jit`, a picture every 60
triggers. *Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,260 | Black, the warning, the attract mode |
| 1,671 | `FIRST MATCH`, `VS JACKY` |
| 2,091-5,451 | Akira against Jacky on stage 1: Round 1, `K.O.`, the replay, `Round 2` `Ready` (3,351), `K.O.` (4,191), `Round 3` (4,611), `K.O.` |
| 5,871 | `You Lose` |
| 6,291 | `Continue?` counting to 0 |
| 6,711 | The score page (35,900, the rank) |
| 7,131 | `Game Over` |
| 7,551-8,811 | The attract mode again, `Credit 0/2` |

So a game runs from a coin to its end and back to the attract mode.
The blind buttons lost this time in three rounds; which way it goes
changes with the model's timing (above).

- Pictures: nothing wrong seen in the 150 pictures (fighters, stage,
  life bars, the clock, the pages). 40 frames in a row from 2,500 have
  no frame that differs from both its neighbours (no flicker).
- Sound: `m3-sound --sent-log` of the run's commands (1,126 bytes):
  150 s, silent only in the first 15 s (the start-up), then -26 to -32
  dBFS a 15 s stretch, the loudest point 12,314 of 32,767, nothing
  clipped and no jumps between neighbouring samples over 20,000. *Not
  listened to.*
- Speed (`tools/hidden-play 150 vf3a --stats` with the script's keys):
  1.00 of the board's speed through the whole game. On a quiet machine
  (the build lock held for it): 1.9 ms of the board model a frame, no
  frame over a frame's time (the longest 16 ms), the sound never dry;
  the lister's longest lists 448 and 552 ms at frames 240 and 300 (the
  start-up's leftovers, `docs/hw/model3.md`, "A window to play in").
  With other builds sharing the machine (load 8 to 19): 5.5 ms,
  242 frames of 8,999 over a frame's time, the longest 43 ms.
- Open: nothing found to fix.

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/vf3a.txt`
(`make m3-ram-pokes SET=vf3a`); its labelled lines are the player's
Cheats page's (docs/play.md, "Cheats"). How they are found:
docs/cheats-model3.md. `vf3` and `vf3c` have the same program (the rev C
chips, the same in both) and get the table: run as `vf3` with the
play-through script's keys, both cheats hold as on `vf3a` (30"00 and
player 1's bar full through a round won with `Excellent`, the attract
mode the same picture for picture). `vf3tb` has its own program and has
none.

- **Round clock never runs down** (`hold-clock`): RAM `0x106014`, a
  32-bit big-endian count of frames (60 a second), held at `0x780`
  (1,920 frames, which the HUD shows as 30"00). *Confirmed (by running
  it, 2026-12-18).* Found with `make m3-ram-search` on the play-through
  script's fight (`tools/m3-playthrough.sh vf3a`): across frames 2100,
  2160, 2220, 2280 and 2400, the only long that falls each time and is
  between 1,600 and 2,800 at the first (`0x6e4`, `0x6a8`, `0x66c`,
  `0x630`, `0x5b8`: 60 a second). It is `0x780` as each round starts,
  stops at a K.O., and is 0 through the attract mode. The HUD's
  hundredths run a little apart from it (27"59 at frame 2100 against
  `0x6e4`); not looked into.
  - Held from power-on (`--poke 0x106014:0x780:l@0-`), the logo, attract
    mode, coin, choice of fighter and every round go as without it (the
    round count at `0x106018` reads the same at every 300 frames to frame
    9,000); the pictures differ from a plain run's only in the clock's
    box (30"00) and, from frame 5,200, in specks of the stand-in drawing.
  - The attract mode, with no controls, is the same picture for picture
    every 600 frames to 9,000.
  - Run-ahead with it on (`make m3-run-ahead SET=vf3a CHEATS=hold-clock`, 2 frames ahead):
    1,240 frames compared, 0 differ.
- **Player 1's health stays full** (`p1-health`): RAM `0x1087d6`, a
  big-endian halfword, held at `0xb5` (181, a round's start). *Confirmed
  (by running it, 2026-12-18).* Player 2's is `0x2000` on (`0x10a7d6`);
  `0x10a408` and `0x10c408` are copies that follow a few frames late.
  Found by measuring both life bars in pictures every 10 frames
  (`--shots`), which drain over a few frames after a hit, and searching
  over frames on either side of the hits seen: same over 2000-2400 (no
  hit), lower at 2600, back up at 3000 (Round 2), same to 3200, lower at
  3600 and 4000; of the halfwords only it and `0x10a408` (`0xb5`,
  `0xa3`, `0xb5`, `0x67`, `0x17`: the bar then 23 points of 191). It
  reads `0xc9` through the attract mode.
  - Held from power-on (`--poke 0x1087d6:0xb5:w@0-`), the bar stays full
    through hits and knock-downs while player 2's goes down; player 1
    wins Round 1 and 2 and the first match (`You Win!`, NEXT MATCH), and
    the next; a round of stage 2 timed out with both full goes to player
    1; a ring-out still loses a round (the health has nothing to do with
    it); to frame 13,200 nothing stopped.
  - The attract mode, with no controls, is the same picture for picture
    every 600 frames to 9,000.
  - Run-ahead with it on (`make m3-run-ahead SET=vf3a CHEATS=p1-health`, 2 frames ahead):
    1,240 frames compared, 0 differ.
  - Not tried: a game of two players, the test menu's settings (whether
    another setting gives a round more health than 181), and Dural.
- Not found: a hidden fighter or stage unlocked from RAM (not looked
  for).

## Bezel signals

The table is `crates/romset/src/games/signals/model3/vf3a.txt`, in the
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
from power-on, the play-through keys, an idle player 1 (coins and start only), or two players.

- *Confirmed (by running it):* the **gate** is `0x108003:b` equal to
  `0xA`: from the first round's intro through every round, break and
  match, with one player or two, and 0 in attract (two demo fights in a
  20,000-frame run with no input) and from the losing knock-out (5 at the
  credit screen, `0xB` at the select). Not the round clock, which keeps
  its value after the game, nor the health, which reads `0xB5` in attract
  after a game.
- *Confirmed:* **health** `0x1087d6:w` and `0x10a7d6:w` (the cheat's),
  181 full; `valid 0 181` hides the `0xC9` they read in attract and at the
  select. `event.hit.p1` and `.p2` from them.
- *Confirmed:* **rounds won** `0x10601a:b` (player 1) and `0x10601b:b`
  (player 2), against the WIN boxes: player 1's 1 at frame 2,550 and 2 at
  4,150 of the play-through, player 2's 1 at 3,500 and 2 at 5,600 of an
  idle player 1's run. `event.round_win.p1` and `.p2` from them; the
  deciding round of a lost game falls in the frame the gate shuts, so its
  event may not fire.
- *Confirmed:* **time left**, the round clock `0x106014:l`, `0x780` at a
  round's start.
- No lamps: the lamps port read 0 throughout.
- *Not checked:* `vf3tb` (its own set, no table): its lamps port read 0 at
  every sample of `vf3a`'s play-through keys (every 50 frames to 12,000)
  but the coin meter's bit once (2026-12-29); its RAM words were not
  looked for.

## Wide views: the HUD

*Left in the middle (2026-12-31):* `vf3a`'s HUD is all 2D (its layer
3 holds two far models in every picture, none of the HUD); a fight is a
picture with models in layer 2 and none in layer 1 (the attract mode
fights in layer 1 too). With the HUD at the edges by the shared rules the
top HUD (bars, time, names, round marks) stays in the middle as one
element, as Model 2's `vf2`'s does, the `CREDIT`/ticker line at the top
right slides by line and stays with it, and the bottom right's time and
`STAGE 1` go to the right edge. But each match opens on the fighter's
portrait, drawn in the 2D layer in front over the fight, which wipes
away over some 15 pictures (2D in front 100% at 1,907, 77% at 1,912, 8%
at 1,924, every 2nd picture from 1,870): the HUD is drawn over it from
1,912, and the time and `STAGE 1` are part of the portrait's element
while it lasts and jump to the right edge in one picture when it goes.
Kept out by the 2D's cover instead, the jump comes at whichever picture
of the wipe crosses the line. The score page between matches (6,321 to
6,951, a 2D page over the fight) would also need keeping out.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9, every 2nd picture from 1,870 to 4,420.

## Unconfirmed

- Shun's face and hair are drawn with their textures alone: their
  polygons have bit 1 of word 1 clear and a number, not a colour, in
  word 4 (`docs/hw/model3.md`, the polygons' table). Whether his skin
  should be darker, or redder as he drinks, is not known. *By the
  data:* in a fight 1,800 frames in the game has written `0xFFE8E8`, a
  pale skin, to the model memory's words `0x401` and `0x402` and nothing
  else near: word `0x400` plus his numbers (1, and 2 and 1), as
  `fvipers2`'s and `daytona2`'s tables are placed
  (`docs/hw/model3.md`, "A colour number's table"). Not drawn so yet.
  *By its code:* the two words are written once, from the CPU, as a
  constant (the routine at `0x0005_5ADC`, which makes each address from
  `0x401` and `0x402`): nothing seen changes them as he drinks. A fight
  with Shun drinking was not run.
- No fight has been played by hand, to its end or past the first
  opponent.
- Of its own tests, CPU MEMORY TEST and TIMER TEST pass on the model;
  BOUNDARY SCAN TEST and the VIDEO BOARD ROM TEST fail, for want of
  more of the chips' scan chain (`docs/hw/model3.md`, "Inputs").
- What the bytes it writes to `0xF004_0010` light. *Confirmed (by
  running it, 2026-12-19):* they go to a board its OUTPUT TEST checks as
  1P SIDE CHECK (`0xF0`, `0x93`), 2P SIDE CHECK (`0xF9`, `0x9B`) and
  CLEAR CHECK (`0x1F`, `0x3F`, `0x5F`, `0x7F`, `0x97`, `0x9F`, `0x8F`),
  at most one a frame from a queue: 264 in a 9,000-frame play-through,
  in a fight a pair (`0x21`-`0x23`, then `0x00`-`0x09`) every few
  seconds, not with the hits. A light or display per player's side,
  at a guess; not force feedback, so no rumble
  (docs/force-feedback.md, section 11.1).

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* `vf3a`, `vf3` and `vf3c` keep
their test menu's settings in the backup memory, `0x1E000`-`0x1E05F` of
the kept file's `backup` section (two bytes of each four used), with no
check: the game takes the block while "ESAGAGES" is at `0x1E050` and
writes its defaults if not. The EEPROM does not hold them. MATCH
COUNT(1P) `0x1E001` and (VS) `0x1E000` (1-5), DIFFICULTY `0x1E005` (EASY
0 - HARDEST 3), ENERGY MAX(1P) `0x1E008` (100-360) and (VS) `0x1E00C`
(100-400), 16-bit low byte first, steps of 10, ADVERTISE SOUND `0x1E004`,
RANKING MODE `0x1E011`, REPLAY CANCEL `0x1E010` and COMMAND DISP
`0x1E015` (0 ON, 1 OFF), STAGE SELECT `0x1E014` (1 OFF, 0 CHALLENGER),
DRINK `0x1E019` and NAKED `0x1E018` (0 OK, 1 NG), COUNTRY `0x1E01D`
(JAPAN 0, U.S.A. 1, EXPORT 2), VS FINISH `0x1E01C` (0-10), and
COIN/CREDIT SETTING `0x1E030` (#27 FREE PLAY, with `0x1E038` 1). A value
out of the menu's list is kept as written (no range check). Left out:
manual setting. *Confirmed (by running them, 2026-12-29):* COIN CHUTE
TYPE `0x1E024` (COMMON 0, INDIVIDUAL 1), CREDIT TO 1P START and CONTINUE
`0x1E029` and `0x1E02D`, CREDIT TO VS START and CONTINUE `0x1E028` and
`0x1E02C` (each the count), and every COIN/CREDIT SETTING with the
counts written beside it, the same in `vf3tb` (docs/games/scud.md, "The coin pages of the Model 3 tables"). The table is
`crates/romset/src/games/opsettings.rs`.

*Confirmed (by running it, 2026-12-29):* **`vf3tb`** keeps the same
block (ESAGAGES at `0x1E050`, no check) with its own page and bytes:
MATCH COUNT(1P) `0x1E001` and (VS) `0x1E000` (2-5), DIFFICULTY
`0x1E005`, ENERGY MAX(1P) `0x1E008` (160-360) and (VS) `0x1E00C`
(180-400), ADVERTISE SOUND `0x1E004` (0 ON), SOUND BALANCE `0x1E011`
(B.G.M. 0, S.E. 1), RANKING MODE `0x1E015` (0 ON, 1 OFF), STAGE SELECT
`0x1E014` (CHALLENGER 0, the default, OFF 1), DRINK `0x1E019`, NAKED
`0x1E018`, COUNTRY `0x1E01D` (JAPAN 0, U.S.A. 1, EXPORT 2, ASIA 3), VS
FINISH `0x1E01C` (0-10), DEFAULT MODE `0x1E020` (TEAM 0, NORMAL 1),
ENERGY RECOVERY `0x1E021` (VARIABLE 0, FULL 1); no REPLAY CANCEL or
COMMAND DISP. The ranges are where each line wraps in the menu (MATCH
COUNT goes 5 to 2, ENERGY MAX(1P) 360 to 160, (VS) 400 to 180). FREE
PLAY is `vf3a`'s bytes. The menu writes the block as a line changes,
not on leaving. A block patched with SOUND BALANCE S.E., RANKING MODE
OFF, STAGE SELECT OFF, DRINK and NAKED NG, EXPORT, DEFAULT MODE NORMAL
and ENERGY RECOVERY FULL boots with them in the menu and is kept;
U.S.A. and ASIA read so; FREE PLAY shows in the attract. It has its
own table.

## Frames it draws nothing in

`vf3d` asks for no picture in some frames, in bursts: measured in the
player with the play-through's keys, mostly at frames 900 to 1,100
(attract) and 1,700 to 1,900 (before the first round); a fight is 60
pictures a second. To frame 1,900 it asked for 1,511 pictures. With the
CPU model run three times as fast (a throwaway build) it asked for 1,698,
so about half of the frames missing by then are the CPU model running out
of time, whose speed is nominal (docs/hw/model3.md). Unconfirmed: whether
the board misses the same ones.
