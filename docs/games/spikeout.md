# `spikeout`

## What's known about `spikeout`

SpikeOut (Digital Battle Online), on the later Model 3 board, and
`spikeofe` (SpikeOut Final Edition), a full set of its own.
Experimental: the launcher lists it only with System settings' "Show
experimental games" on. They run on the board model (`docs/hw/model3.md`).
Everything here is from the game's code and from runs on the model.

- *Confirmed (by running it):* `spikeout` stopped at `ILLEGAL ROM`
  until the stand-in for the block device at `0xFE18_0000` also took a
  kept answer with no padding after it: the game's copyright text is
  87 bytes, and it is compared with the device's answer as it is
  (number `0x8369`, the routine at `0x6FA54`, called from `0x12200`;
  `docs/hw/model3.md`, "The block device"). With that it shows the
  team's logo, attract fights, its title and the `BASIC OPERATION`
  demonstration, 3,000 frames without a stop.
- *Confirmed (by running it):* from a coin and start it plays: `SELECT
  A FIGHTER` (Spike), `HOW TO SEE THE MAP`, `FIGHT!!`, and the first
  stage with the score and the K.O. count going up as the buttons are
  pressed.

```
make m3-boot SET=spikeout M3_STEPS=9722230000 M3_ARGS="--keys 1300:coin1*4,1400:start1*4,1600:start1*4,1800:start1*4,2000:c0*5,2020:c1*5,2040:c0+c6*5,2060:c3*5,2080:c0+c5*5 --frames out/scratch/spikeout --frames-from 1300 --frames-every 150 --frames-most 24"
```

- *Confirmed (by its INPUT TEST):* the first player's byte (`c`) is
  BEAT (bit 0), CHARGE (1), SHIFT (2), JUMP (3), and the stick: DOWN
  (4), UP (5), RIGHT (6), LEFT (7). The second byte (`d`) lights
  nothing. These are its controls (`crates/model3/src/controls.rs`).
- In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse
  and gamepad"): the arrows, X beat, V charge, Z jump, A
  shift; on a pad the d-pad or the left stick, A beat, B charge, X
  jump, Y shift.
  *Not yet checked:* nobody has played them by hand.
- *Confirmed (by running it):* both sets have the DSB2 music board,
  and their own music plays: `m3-boot --sent-log`, then `m3-sound`,
  gives tracks that start at 0.98 s, 10.1 s and 53.2 s of `spikeout`'s
  attract mode and at 0.98 s and 11.8 s of `spikeofe`'s.
- *Confirmed (by running it and from the chips):* its sound board's
  samples are in two banks, 22 and 24 or 23 and 25, which the latch's
  bit 4 chooses (`docs/hw/model3.md`, "The sound board"); before that
  was modelled, 7 s of a 61 s run (a coin and a stage) read the wrong
  chips. *Not checked:* by ear.
- *Confirmed (by running it):* `spikeofe` runs its own attract mode
  (scenes in a house) as far as it was run, 3,000 frames.

- *Confirmed (by the pictures):* the fighters wear their own clothes.
  Every fighter's models have their textures in the first 512 by 256
  points of the second sheet, and each fighter's pictures are sent to a
  block of that size of its own; the node over a fighter's parts says
  which, in its word 2 (`0x8000` for Spike, `0x8008`, `0x8808`,
  `0x9008`: 0 and 0, 0 and 256, 512 and 256, 1,024 and 256;
  `docs/hw/model3.md`, "A node's word 2 moves its textures"). Before it
  was read every fighter but Spike wore pieces of Spike's pictures: a
  face on a knee, a tattooed arm on a thug's legs, and the "sequins",
  which are the right half of one picture of Spike's that is noise
  (frame 1,696 of the attract mode; 3,402 of the run above). Both sets
  alike: `spikeofe`'s attract mode (frames 900 to 2,400 and its `BASIC
  OPERATION`) shows its fighters whole.
- *By the data:* the numbers in the top bits of the nodes' word 0 (bit
  31, and bits 10 to 23) are not a place on the sheets, as was guessed:
  they go up by one from node to node in the order the nodes lie in the
  scene memory. What they are for is unknown.

- *From its code (2026-12-20; the menus not walked):* its link settings are MASTER or SLAVE SITE, or a single machine (`PLEASE WAIT... LINKING NOW`): four players linked, at a guess from its debug pages. The `scud` library's board check runs at start (*run*); the board's program is the first thing in its program ROM, as in `scud`. The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* GAME ASSIGNMENTS is eight services down from EXIT, and its link setting is COMM ID: SINGLE (the default), MASTER, SLAVE. As MASTER with the network board modelled (`m3-boot --net-board`) and no other cabinet, it passes `NETWORK CHECKING` (`THIS IS MASTER SITE`) and goes on to its attract; its first page then says `COMMUNICATION BOARD : DOWNLOADED.` (`docs/model3-link.md`, section 5).
- *Confirmed (by running two machines, 2026-12-20):* COMM ID MASTER and SLAVE joined by the link hub (`make m3-link-run`): `MASTER SITE` and `SLAVE SITE`, and from a coin and start on each SPIKE and WHITE fight in the same stage, each HUD showing the other's health (`docs/model3-link.md`, "Step 3: results").

## Play-through

`make m3-playthrough SET=spikeout` (`tools/m3-playthrough.sh`),
2026-12-15: a coin and start, then beat, beat, charge, jump and two
with the stick every 20 frames to frame 10,000; 12,000 frames with
`--ppc-jit`, a picture every 60 triggers. *Confirmed (by running it;
every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,508 | Black, the team's logo, the faces, `SELECT A FIGHTER` |
| 2,228-2,950 | Spike chosen, the map |
| 3,670-5,830 | The first stage: three down, `BREAK THE GATE!! IN 30 SECONDS!!` counted out |
| 6,550 | `TIME OVER`, `CONTINUE?` |
| 7,269-11,587 | `GAME OVER`, the logo, the attract mode, `BASIC OPERATION` |

So a game runs from a coin to its end and back to the attract mode.

- Pictures: the black shapes (below): the map's at the stage's start
  and the four domes in `BASIC OPERATION`.
- Sound: the music board and the sound board, -20 to -27 dBFS a 15 s
  stretch, the loudest point 19,943, nothing clipped, no jumps. *Not
  listened to.*
- Speed: 1.00 of the board's speed, 3.3 ms a frame (2026-12-14,
  `docs/hw/model3.md`, "How fast each set plays").
- So by script it is at the bar but for the black shapes.

## Link play

Two machines fight side by side over the modelled network board (`make
m3-link-run`, `docs/model3-link.md`, steps 3 to 5). *Confirmed by running
it (2026-12-21)*: the node's block is `0xC00` bytes: four entries of
`0x200` from `0x100`, a frame's each (the stamp at `+0xDC`), nearly the
same on both machines, with each node's own words at `+0x08`, `+0x0C` and
at `0x900`. *Unconfirmed*: those are the players' inputs and both machines
work the fight out alike. The slave leaving: the master plays on to the
end of its game and its attract.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/spikeout.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). Its addresses are as the PowerPC sees them and
its words are **big-endian**; a lamp's `REG` is `0x14`, the lamps port.
Found 2026-12-28 with `make m3-ram-search`, `m3-ram-show` and pictures
(`--shots`), frames counted from power-on.
The runs: the play-through keys and an
idle run (the same coin and starts, then nothing, so the thugs wear Spike
down). One player a cabinet: the second player's byte lights nothing.

- *Confirmed (by running it):* the **gate** and **time left** are the
  stage clock `0x140628:w`, in 64ths of a second (the HUD's TIME is
  v/64): 94, 89, then after BREAK THE GATE!! (which sets it to 30 s) 28,
  25, 17 and 0 against the HUD. It is 0 in attract (all 200 samples of a
  20,000-frame no-input run) and while the stage starts with TIME held at
  99, and 0 at TIME OVER; 6,336 is 99 s. Copies at `0x141228` to
  `0x141828` (the link's other players, *unconfirmed*).
- *Confirmed:* Spike's **health** `0x1a3f02:w`, 600 full, read against
  `0x1a3f04:w` beside it (600 all through: the full health, so `over`;
  *unconfirmed* for the other fighters). Against the green bar of the idle
  run at nine frames, 0.965, 0.81, 0.76 and 0.28 of full with the bar at
  0.964, 0.81, 0.75 and 0.27 of its length. It reads the demo fighters'
  450, 1,000 and 10,000 in attract (the gate hides it). `event.hit.p1`
  from it.
- *No lamps:* the lamps port read 0 at every sample of the play-through,
  attract included, and the test menu has no OUTPUT TEST.
- *Not found:* the K.O. count, the SUPER ATTACK charges.
- *Confirmed (2026-12-29, by running it):* **`spikeofe`** has its own
  table, `signals/model3/spikeofe.txt`. Its clock and Spike's health are at
  `spikeout`'s addresses (TIME 92, 78, 68, 39 against `0x1711`, `0x138D`,
  `0x1135`, `0x9C9` 64ths in the idle run; the bar at 0.89, 0.62, 0.52 and
  a sliver against 443, 311, 259 and 31 of 500), but Spike's full health is
  500, and when he goes down with no credit (7,500 of the idle run, GAME
  OVER at 8,100) the clock stops at `0x912` instead of falling to 0, so its
  gate also wants his health above 0 (two terms). The clock is 0 at all
  200 samples of a no-input run. No lamps (0 at every sample) and no OUTPUT
  TEST, as `spikeout`'s. *Unconfirmed:* whether `spikeout`'s clock also
  holds when Spike goes down (its idle run ran out of time first, so its
  table keeps the one-term gate).

## What still looks wrong

- *By the data (looked into, not settled):* the black shapes at the
  start of the first stage and by the `S` and `G` marks are polygons
  whose colour is a number and not a colour (bit 1 of word 1 clear,
  no texture; `docs/hw/model3.md`, the polygons' table, word 1): word 4
  holds `0x070` and `0x06F`, two numbers of 12 bits, one less than the
  other, as `daytona2`'s driver and `fvipers2`'s shadows have. They are
  the stage's map, in view 0 with the marks, 300 away: model `0x524310`
  (28 polygons, solid) at frame 3,102 and models `0x5308AA` and
  `0x5308FD` (26, 20 of 32 solid) at 3,402. The model draws such
  polygons black, a guess from `fvipers2`'s shadows. *By the data and
  its code:* the game writes a table of colours into the model memory's
  first words (words `0x100` to `0x3B5`, blocks of ten from a list in
  RAM at `0x000A_E1B4`, the code at `0x0006_19E0`), and word `0x200`
  plus the map's numbers is `0x003F2B` (a dark green) and white; but
  `fvipers2`, `vf3a` and `daytona2` keep theirs at word `0x400`, where
  `spikeout` has its data ROM's filler `0xDEAD_DEAD`, and what tells the
  board which is not found (`docs/hw/model3.md`, "A colour number's
  table"). `spikeofe` puts the same colours twelve words earlier (from
  word `0x1F4`) and its map has the same numbers, so its dark green is
  at `0x1F4` plus them: no one second place fits both sets, and
  nothing in the scene, the three words at `0x9C00_0000`, the
  configuration writes or the scan chain differs between the two (looked
  for 2026-12-14), nor in the copy device's registers or anything
  else the CPU sends the 3D side (a second pass, the same day). Not
  drawn so yet. *By the data:* the four black domes by the lever in
  `BASIC OPERATION` (attract frames 3,400 to 3,900; `spikeofe`'s 3,300
  to 4,400) are the same kind of polygon, numbered `0x029` and `0x02A`
  in both sets, which at each set's own place are a crimson and a pale
  blue, the first of a run of pairs that reads as the panel's buttons.
  The dark block in the middle of frame 3,102 is something
  else: a panel two units high 5 in front of the eye (model
  `0x5333DC`, view 10), drawn with its own texture, a dark rusty metal
  (sheet 0 at 256, 832); whether the board shows it there is unknown.
- *Looked at a third time (2026-12-29), and not settled:* both sets'
  model memory at their maps (`spikeout` frame 3,102, `spikeofe`
  3,420, the keys above; `m3-boot --dump13`). Their colour-number
  polygons there: `spikeout`'s map (`0x06F`), the arc at the top
  (`0x064`, `0x065`) and 46 textured pieces of rubbish on the ground in
  view 10 (`0x00A`); `spikeofe`'s map (`0x06F` to `0x071`), the arc,
  and a fireball, 54 textured polygons in view 14 numbered `0x000`.
  *By the data:*
  - No start fits both sets. Of every start from word 0 to `0x7FF`, the
    only ones where both sets have the same words, none of them the
    filler, at all the numbers either uses are four starts where every
    word is white (`0x223`, `0x224`, `0x22E`, `0x22F`).
  - The 256-word table the two sets send as a picture (bit 31 of its
    word, "Textures") is the same in both, word for word, as it is in
    `fvipers2` and `vf3a`: it is not what moves the colours.
  - The routine that writes words 0 and `0x400` (`0x0006_2D04`) is part
    of a debug page of the game's (the state at `0x0006_2B74`, named in
    a table of states at `0x000A_E978`). It reads the switches to raise
    and lower a number from 0 to 100, and a switch turns its colour
    from white to yellow. Nothing reached it in the 12,000 frames of
    the play-through: words 0 and `0x400` were still the filler at
    frames 2,500 to 12,000. It writes colour 0 at both places, which
    would fit a library that knows of two places for a table (0 and
    `0x400`), and neither of them is the game's own.
  - If both sets show their maps alike on a board, the board cannot
    take these colours from where either set puts them (`0x200`,
    `0x1F4`). The only places both fill alike are the filler and runs
    of white. So either one set's map is wrong on a board, or these
    polygons do not take their colour from the game's table there.
  *Unconfirmed:* which. Settling it still wants a picture of each set's
  map from a board. The model still draws them black.

## Cabinet settings

*Confirmed (by running them, 2026-12-28):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"), ids `10 A2 00 04` (`spikeout`)
and `10 A2 01 04` (`spikeofe`). A new cabinet has no copy in the backup
memory until its test menu first saves; the game boots from a record
written with it. GAME DIFFICULTY `0x20` (EASIEST 0 - HARDEST 4),
ADVERTISE SOUND `0x23`, COIN/CREDIT SETTING `0x16` (#27 FREE PLAY),
and (2026-12-29) CREDIT TO START and CONTINUE (`0x0E`, `0x11`)
(docs/games/scud.md, "The coin pages of the Model 3 tables"). Left
out: COMM ID (`0x1F`, the link's). The table is
`crates/romset/src/games/opsettings.rs`.
