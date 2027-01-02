# `magtruck`

## What's known about `magtruck`

Magical Truck Adventure, on the later Model 3 board. Experimental: the launcher lists it only with System settings' "Show
experimental games" on. It
runs on the board model (`docs/hw/model3.md`). Everything here is from
the game's code and from runs on the model.

- *Run, 2026-12-21:* since the board model raises interrupt source
  `0x08` (the 3D hardware's geometry done, `docs/hw/model3.md`,
  "Interrupts"), its start-up and attract come some 270 frames sooner,
  the same pictures.

- *Confirmed (by its code and by running it):* at start-up it sends
  the sound board `A0 10 10` through the serial port (`0xFE08_0000` on its board)
  (`COUNTRY CHECKING NOW`, the routine at `0x14B244`) and waits for
  three bytes back. Its own sound program, run on the sound board model
  (`m3-sound`), answers `B0 01 00`. The board model has the port give
  that answer (`crates/model3/src/serial.rs`; `docs/hw/model3.md`, "The
  serial port"); before, it waited there for ever.
- *Confirmed (by running it):* with the answer it goes on to `Preparing
  to adventure`, the SEGA logo and an attract mode with its characters
  in 3D and a scrolling banner; and from a coin and start to `GO!`,
  `LET'S PUMP THE LEVER!` and the truck on its rails, the lever's gauge
  at the bottom.

```
make m3-boot SET=magtruck M3_STEPS=15833346000 M3_ARGS="--keys 2200:coin1*4,2300:start1*4,2400:c0*20 --frames out/scratch/magtruck --frames-from 2250 --frames-every 150 --frames-most 24"
```

- *Confirmed (by its INPUT TEST, service pressed twice):* two players,
  each with a FOOT PEDAL (bit 0 of `c`, of `d`) and a LEVER on a dial
  (dial 0 the left player's, dial 1 the right's; the test shows the
  dial's value as a number). Bit 3 of each player's byte starts the
  motor test (`INITIALIZING`). START is bit 4 of the cabinet's byte
  (`a`) for the left player and bit 5 for the right. These are its
  controls (`crates/model3/src/controls.rs`); the lever's range is not
  known.
- In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse
  and gamepad"): up the lever (held is pushed all the way:
  pump it by pressing again), Space the foot pedal; on a pad RT or the
  left stick up the lever and A the pedal, a second pad the right
  player's.
  *Not yet checked:* nobody has played them by hand.

## Play-through

`make m3-playthrough SET=magtruck` (`tools/m3-playthrough.sh`),
2026-12-15: a coin and start, then the lever (dial 0) pumped, up and
down every 10 frames, and the pedal every 200; 10,000 frames with
`--ppc-jit`. *Confirmed (by running it; every picture looked at):* the
pumped lever moves the truck: the first stage ridden (`LET'S PUMP THE
LEVER!`, `STEP ON THE LEFT PEDAL!`, the speed gauge full), `TRY THE NEXT
STAGE!`, `SAFARI` ridden over a river, `YOUR ACHIEVEMENTS` (91%), `GAME
OVER` and `HOW TO PLAY`: a whole game, every screen under the field of
dots (below). Sound -30 to -37 dBFS a 15 s stretch, the loudest point
6,660, nothing clipped. So it plays to its end by script; the dots are
what stand in its way.

## The two dumps of its program

Other dumps of the sets (`docs/hw/model3.md`, "Other dumps
of the sets") have `epr-21433.18` and `epr-21434.20` with other CRCs
(`b3b124fa`, `18f8626a`) than `rom/model3/magtruck.zip`'s (`60aa9d76`,
`e028d7ca`), the same names and sizes. They are 58 bytes and 1 byte
apart, each difference one bit: other dumps of the same chips, not a
revision.

- *Confirmed (from its code, 2026-12-29):* `rom/model3/`'s `.18` is the
  bad one. Every one of its 58 differences is bit 0 of a byte at a chip
  offset ending in `0x8A` or `0x8C` (one data line, read wrong at some
  addresses), and two land in code, at offsets `0x91A34` and `0x109A34`
  of the program ROM (`0xFF89_1A34`, `0xFF90_9A34`): an `int` turned into a `double` by storing two words at
  `r31+0x68` (`+0x90`) and loading them as one with `lfd` from `r31`.
  The other dump stores the second word at `r31`; ours at
  `r30`, where the load does not look. The rest fall in data (tables of
  small signed bytes).
- *Confirmed (by running both, 2026-12-29):* the bad dump shows. The
  play-through (`make m3-playthrough SET=magtruck`, a picture every 300
  triggers) gives the same pictures with either dump up to frame 9,318
  (`HOW TO PLAY`'s title card), and then the demonstration of how to
  play is black under its words with `rom/model3/`'s dumps, where the
  other dumps draw its scene (the track through the flowers, the
  truck, the hills) at frames 9,618 and 9,918.
- *Unconfirmed:* which `.20` is right: its one bit (`0x44` or `0x54`,
  at chip offset `0x173A3C`) is in data, with nothing to tell.
- The set's list (`model3_files.rs`) now names the other
  two dumps, so `rom/model3/`'s `magtruck.zip` opens with a warning for
  each (`has crc32 60aa9d76, not the listed b3b124fa ... using it
  anyway`) until it is replaced. The game's MEMORY TEST checks its data
  ROMs and RAM only (`IC 1` to `IC 4`, `IC17`, `IC18`, `IC94`: `GOOD`
  with either dump), not the program, so it cannot tell them apart.

## The byte port

*Confirmed (by running it, 2026-12-19; the frames looked at):* it writes
`0xFE04_0010` (the later board's `+0x10`) every frame: `0x00`; `0x03`
at start-up (from frame 270), for a frame at 2,208 and from the end of
the game (YOUR ACHIEVEMENTS) to 9,636; `0x01` through the stage's
opening scene (3,262 to 3,501, up to GO!) and for 5 to 8 frames at
crashes on the track (5 times in the play-through, the truck in a
fireball at 7,254). Its OUTPUT TEST (`test`, three `service`s, `test`)
has LEFT PLAYER and RIGHT PLAYER, which send nothing on this port. What
the board moves is unknown (docs/force-feedback.md, "`swtrilgy` and
`magtruck` surveyed"). A pad gets a tap each time the byte becomes `0x01`
(2027-01-02, from its copy in RAM, `0x7F8`): at each crash, and once as the
opening scene starts. *Confirmed (by running it):* in 20,000 frames of
attract it is never `0x01`.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/magtruck.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). It has lamps only so far: a lamp's `REG` is
`0x14`, the lamps port (`make m3-ram-show`'s `0xf0040014:b`, the byte last
written to it). Found 2026-12-29, frames counted from power-on.

- *Confirmed (OUTPUT TEST, three services from EXIT, test):* the line under
  the cursor is lit: LEFT PLAYER `0x04`, RIGHT PLAYER `0x08`.
- *Confirmed (by running the play-through):* both blink with the credit
  (`0x0C` at 2,240 to 2,340); the right one blinks all through player 1's
  game (player 2 may join). Bit 0 is the coin meter.
- The table has `lamp.start` and `lamp.start2`. *Unconfirmed:* that LEFT is
  player 1. The byte port above is not read by it.

## What still stops it

- Its 2D tiles are rubbish (a field of dots over everything) and its
  textures dotted: the game unpacks them through the block device at
  `0xFE18_0000` (number `0x4D33`, 134 calls from `0x10ED4C`), as
  `von2` does (`docs/games/von2.md`), and the stand-in has nothing to
  give it. Looked into on 2026-12-15 and not worked out: what the
  device does cannot be had from the games alone (`docs/hw/model3.md`,
  "What the device does: looked for and not found"). Looked into again
  on 2026-12-29 (the same page, "Looked for again"): its device turns
  words with a key of its own (not `von2`'s, though the number is the
  same); 7 of its pieces are stored, none with a known answer.
- Pumping the lever (dial 0 moved up and down) was not tried, so the
  truck was not seen moving under the player's hand.
