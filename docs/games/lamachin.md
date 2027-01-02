# `lamachin`

## What's known about `lamachin`

L.A. Machineguns, on the later Model 3 board: two guns on mounts.
Experimental: the launcher lists it only with System settings' "Show
experimental games" on. It runs on the board model (`docs/hw/model3.md`).
Everything here is from the game's code and from runs on the model.

- *Confirmed (by running it):* it ran as the model was. From a blank
  EEPROM it shows its warning, its own start-up checks (`GB2 System
  Initializing`, `Phase #3 Execute`, columns of `completed`), SEGA's
  logo, `PRESENTED BY SEGA ENTERPRISES,LTD.` and an attract mode in 3D
  (robots in a city at night) under `INSERT COIN(S)`.

```
make m3-boot SET=lamachin M3_STEPS=8333340000 M3_ARGS="--frames out/scratch/lamachin --frames-from 100 --frames-every 200 --frames-most 15"
```

- *Confirmed (by running it):* it plays from a coin. Four coins 40
  frames apart from frame 1,500, `start1` at 1,700 and 1,760, `c0`
  every 8 frames from 1,800 and `start1` every 300 from 2,000, the
  guns at `80` on all four dials: `WESTERN U.S.A.`, `ALERT` and the
  briefing, `LAS VEGAS THE STRIP`, and the stage shot through: robots
  and people in the street, points, `CHAIN COMBOS`, a bigger robot
  with a ring of red sights, 4,798 triggers in 5,400 frames.

```
K=1500:coin1*5,1540:coin1*5,1580:coin1*5,1620:coin1*5,1700:start1*5,1760:start1*5
for f in $(seq 1800 8 5400); do K=$K,$f:c0*3; done
for f in $(seq 2000 300 5400); do K=$K,$f:start1*4; done
make m3-boot SET=lamachin M3_STEPS=15000012000 M3_ARGS="--dials 80,80,80,80 --keys $K --frames out/scratch/lamachin --frames-from 1650 --frames-every 150"
```

- Two screens of its attract mode, after SEGA's logo, are blocks of
  noise in blue, tan and white with `INSERT COIN(S)` over them. It
  gives the block device packed blocks (number `0x4D33`) and reads back
  about twice as much, which the stand-in cannot give
  (`docs/hw/model3.md`, "The block device's other use"); that this is
  the noise is likely and unconfirmed. What the device does was looked
  for on 2026-12-15 and cannot be had from the games alone (the same
  page, "What the device does: looked for and not found"). Looked
  into again on 2026-12-29 ("Looked for again"): 30 of its packed
  pictures were thought to have a twin kept as it lies. A third pass
  the same day ("Third pass") found otherwise: the full-screen
  pictures' palettes differ from their look-alikes', and of the
  pictures with a tile map nine packed ones share size, tile count and
  map with an unpacked one, none shown to be the same picture.
- *Confirmed (from its code, 2026-12-29):* its stage select
  (`0x0005_3EF8`) keeps two cards for each of its four levels, a packed
  one and an unpacked one of 15 × 37 tiles, and draws the packed one in
  one state of the level (`0x0005_445C`). The unpacked ones (LA,
  ALCATRAZ, LAS VEGAS, a fourth) draw right; the packed ones would be
  noise. Three of the four pairs differ in tile count, so the packed
  cards are a second look of each card, not copies.

- *From its code (2026-12-20; the menus not walked):* its link settings are COMMUNICATION MODE (MASTER, SLAVE, SATELLITE, NO LINK). The `lemans24` library's board check (`0xDEB0_0BED`) runs at start (*run*). The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* no link setting in its menus: GAME ASSIGNMENTS (six services down from EXIT) has CABINET TYPE STANDERD (sic) or DELUXE, which adds BASE SHAKER. With the network board modelled (`m3-boot --net-board`) it runs and never starts the board.

## Play-through

`make m3-playthrough SET=lamachin` (`tools/m3-playthrough.sh`),
2026-12-15: two coins, start, the trigger every 8 frames, the guns at
the middle; 12,000 frames with `--ppc-jit`. *Confirmed (by running it;
every picture looked at):* `ALERT` and the briefing, `LAS VEGAS THE
STRIP` shot through (`CHAIN COMBOS`, explosions), `GAME OVER`, and the
attract mode again (the helicopters, the President, the SIFAT ship).
The screen of noise in blue, tan and white with `© SEGA 1998` comes
where its title would (after the game and in the attract mode), the
block device's unpacking (below). Sound -30 to -35 dBFS a 15 s stretch,
the loudest point 8,155. So it plays to its end by script; the noise
is what stands in its way.

## Controls

Seen in the test menu's INPUT TEST (`test` opens it at EXIT, `service`
twice to INPUT TEST):

| Control | What it is |
|---|---|
| Dials 0 and 2 | Player 1's gun, across and down (`PLAYER1_X`, `PLAYER1_Y`) |
| Dials 1 and 3 | Player 2's |
| `c0`, `d0` | Player 1's and 2's trigger |
| Coin 1 and 2, start, service, test | The cabinet's |

## Bezel signals

The table is `crates/romset/src/games/signals/model3/lamachin.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). It has lamps and gun outputs only so far: a lamp's `REG` is
`0x14`, the lamps port (`make m3-ram-show`'s `0xf0040014:b`, the byte last
written to it). Found 2026-12-29, frames counted from power-on.

- *Confirmed (OUTPUT TEST, three services from EXIT, test; service moves
  to a line, test runs it and the screen says Done):* START LAMP LEFT
  `0x04`, START LAMP RIGHT `0x08`, GUN ACTION LEFT `0x10`, GUN ACTION RIGHT
  `0x20`, each blinked twice.
- *Confirmed (by running the play-through):* the left start lamp is lit with
  a credit and both blink at the continue; the right one blinks all through
  player 1's game (player 2 may join); GUN ACTION LEFT was seen for moments
  while player 1 shoots (`0x10`, `0x18` at 3,250 and 3,450). Bit 7 is lit in
  attract and at the title, not named by the test; bit 0 is the coin meter.
- The table has `lamp.start`, `lamp.start2`, `out.motor1`, `out.motor2`.
  *Unconfirmed:* that LEFT is player 1 (no two-player run), GUN ACTION
  RIGHT in play.

## No trigger flash

*Confirmed (by running it, 2026-12-29):* a shot shows no white or
light frame. Every frame of the play-through's Las Vegas stage was
drawn (`m3-ram show --shots`, frames 3,400 to 3,800, the trigger held
3 frames in every 8) and their mean brightness compared frame to frame:
the one-frame jumps every 8 frames are a hit's sparks, 3D shards over
part of the picture, not the whole screen. The aim comes from the
mounts' dials and the game touches no gun board's port, so it has
nothing for the player's Trigger flash setting (`docs/play.md`) to hide.

## Unconfirmed

- The guns' middle and reach (taken as 0x80 and 127); its AIM SET
  screen was not run.
- Its streets are dark and flat-coloured in the model's pictures;
  whether that is the game's night or something missing was not looked
  into.
- Its sound board has two more sample chips, in 23 and 25, as
  `oceanhun`'s. *Confirmed (by running it, 2026-12-15):* they are
  loaded as the second bank (16 MB of samples, 88.6 million reads in a
  200 s play-through); this page said not looked into.
