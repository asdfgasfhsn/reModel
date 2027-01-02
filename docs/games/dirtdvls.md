# `dirtdvls`

## What's known about `dirtdvls`

Dirt Devils, on the later Model 3 board (an 8 MB program). Experimental: the launcher lists it only with System settings' "Show
experimental games" on. It
runs its attract mode and races from a coin; its 2D pictures are wrong
because it unpacks them through the block device the model only stands
in for (below). Everything here comes from the game's code, its own
screens and runs on the model (2026-12-13 and on).

- *Confirmed (by running it):* from a blank EEPROM it runs through its
  start-up (a red screen with a faint pattern of dashes, frames 400 to
  1,900), a white page with a blue box of dashes, its title picture (a
  Toyota truck and a buggy), and an attract mode in 3D: buggies on a
  sunlit canyon course with its banners (`VISA`, `TV Asahi`, `Gillette`,
  `TOYOTA`). It does not ask about a link.
- *Run, 2026-12-21:* since the board model raises interrupt source
  `0x08` (the 3D hardware's geometry done, `docs/hw/model3.md`,
  "Interrupts"), the same start-up and attract come some 870 frames
  sooner (frame 1,216 draws what frame 2,090 drew before).
- *Confirmed (by running it):* from two coins and start, SELECT CAR
  (`DESERT BUGGY`), the course's page (`CANYON / NOVICE / BOULDER
  CANYON RACEWAY`) and a race: the count, the buggy driven with the gas
  held, steering left and back, crashes with sparks and smoke, the
  `BONUS` gauge, the cars' row and the map. Nothing stopped in 8,000
  frames.

```
make m3-boot SET=dirtdvls M3_STEPS=19444460000 M3_ARGS="--ppc-jit --dials 80,00,00 --keys 4000:coin1*4,4100:coin1*4,4300:start1*4,4500:start1*4,4700:start1*4,5000:dial1=ff,6000:dial0=30,6100:dial0=80 --frames out/scratch/dirtdvls --frames-from 3000 --frames-every 100"
```

- *Confirmed (by running them):* its MEMORY TEST says `GOOD` for every
  ROM (`IC 1` to `IC 8`, `IC17` to `IC20`) and RAM (`IC17`, `IC18`,
  `IC94`): the loader reads its chips right.
- *Confirmed (from its code and by running it):* it gives the block
  device at `0xFE18_0000` (`docs/hw/model3.md`, "A device that turns
  one block of words into another") blocks of 23 to 23,198 words, all
  with the number `0x4D33` (the routine at `0x4F18`), and reads back
  more words than it gave (1,298 in, 1,473 read): the device unpacks as
  well. 78 such calls in 8,000 frames, the same ones over again as the
  attract mode goes round. The stand-in has no answer for them (the
  game keeps none), so what it reads is `blr` and zeros. The screens
  that are wrong are its 2D pictures: the dashes on the red and white
  start-up screens, and some of the numbers and words over the race,
  missing or dotted. The 3D pictures and their textures come from the
  data ROM and look right. The model does not have the device.
  Looked into on 2026-12-15 and not
  worked out: what the device does cannot be had from the games alone
  (`docs/hw/model3.md`, "What the device does: looked for and not
  found"; looked into again on 2026-12-29, "Looked for again": its
  key is its own, and none of its pieces is stored). What a
  picture's record says, and that the answer is tile patterns as they
  are, is there too.
- The clones run as it does: `dirtdvlsa` (whose zip holds all its
  chips, its program's four with no socket in their names:
  `rom::PLACED` has them), and `dirtdvlsg` and `dirtdvlsj`, which take
  the rest from `dirtdvls` (`m3-boot dirtdvlsj dirtdvls`). In 4,000
  frames from blank each was in its attract mode's race; their
  pictures were looked at once each.

- *Confirmed (by the data and the pictures):* its race was dark (the
  course and its banners nearly black under a black sky, frames 5,100
  to 6,900) because the model read its colours wrong, not for want of
  light: its views there have a bright light (`0xA0` all round, 1.0
  from the sun) and almost no haze, and the 2D layers are not over it.
  The course's polygons have bits 27 to 30 of word 6 all set and
  colours of no more than 16 a part (`0x101010` on most), which count
  sixteenths (`docs/hw/model3.md`, "A colour in sixteenths"). Read so
  the race is a sunlit stadium of dirt, its stands and banners clear,
  and the buggy in the attract mode has its yellow body and spare
  wheel (2026-12-14).

- *From its code (2026-12-20; the menus not walked):* its link settings are COMMUNICATION MODE (MASTER, SLAVE, SATELLITE, NO LINK) and MACHINE ID. The `lemans24` library's board check (`0xDEB0_0BED`) runs at start (*run*). The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* GAME ASSIGNMENTS is seven services down from EXIT; COMMUNICATION MODE cycles SLAVE (the default), SATELLITE, NO LINK, MASTER, and MACHINE ID is 1 to 4. With the network board modelled (`m3-boot --net-board`) and no other cabinet it passes `CHECKING NETWORK` as SLAVE and as MASTER once the board's status reads `0x74xx`: its check names the other codes (no carrier, no master, two masters, starting) (`docs/model3-link.md`, section 2.2).
- *Confirmed (by running two machines, 2026-12-20):* a MASTER and a SLAVE joined by the link hub (`make m3-link-run`) pass and run their attract, but each then races alone: the board's version C blocks are not carried yet (`docs/model3-link.md`, "Step 3: results").
- *Confirmed (by running two machines, 2026-12-21):* with version C's blocks carried (`docs/model3-link.md`, section 2.7 and "Step 7"), a MASTER and a SLAVE race together: RAM `0x2257AC` (count) 2, `0x2257B0` (number) 0 and 1, and each holds the other's record of the frame before; the slave sees the master's buggy beside it with a `1P` arrow. Its board program is its own version C: status `0x7400 | (count - 1) << 4 | (number - 1)` once up (`0x7410`, `0x7411`), `0x4004` starting, `0x4040` synchronising, `0x8008` no carrier, `0x8085` two masters; blocks of `0xE00` (its PACKET SIZE), its record `0xDA0` bytes with a 16-bit sum at `+0xD9C` and a frame count at `+0x20`. The game links with 2 to 4 nodes (`0x2F548`).

- *Confirmed (by running it, 2026-12-29):* its EEPROM keeps COMMUNICATION MODE at `0x18` (0 MASTER, 1 SLAVE, 2 SATELLITE, 3 NO LINK) and MACHINE ID less one at `0x2F` (RAM `0x1227` and `0x123C`), in `lemans24`'s kind of record (CRC-16 of `0x0C`-`0x43` from `0x5A81` at `0x06`; every image its menu wrote fits it). Link play sets them (node K MACHINE ID K + 1): four cabinets made so from a menu-made master hold EEPROMs byte for byte the menu's, and race; two to four race in one window and over the network, its clones `dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj` too (`docs/model3-link.md`, "Version C's roles").

- *Confirmed (by running it, 2027-01-02):* its coin setting is `lemans24`'s bytes (COIN/CREDIT SETTING's number less one at `0x16`, the counts at `0x12`, `0x14`, `0x15`, `0x17`): with #27, FREE PLAY, written there two linked cabinets race from a start press with no coin; without it they stay in the attract mode. The other numbers were not tried.

## Play-through

`make m3-playthrough SET=dirtdvls` (`tools/m3-playthrough.sh`),
2026-12-15: two coins, start through the choices, the gas held from
frame 5,000 and the wheel swung on a timetable; 12,000 frames with
`--ppc-jit`. *Confirmed (by running it; every picture looked at):*
`SELECT COURSE` (`NOVICE CANYON`), the race (`8 LAPS TO GO`, crashes
into the walls and their sparks, the `BONUS` gauge), `CANYON TIME
RANKING` and `$ BONUS RANKING` with no names in them, the rocks
between, and the attract mode again. Its start-up's red screens, a
mesh of dots over the title, and the rankings' names are the block
device's (above). Sound -29 to -42 dBFS a 15 s stretch, the loudest
point 6,561. So it plays to its end by script; its 2D pictures are what
stand in its way.

## Controls

From its INPUT TEST, each switch held in turn:

| Control | What it is |
|---|---|
| `c0` | `VIEW` |
| `c4`, `c5` | `UP`, `DOWN` (shift) |
| Dials 0, 1, 2 | `STEERING`, `GAS`, `BRAKE` |

`c1` to `c3`, `c6`, `c7` and `d0` to `d3` light nothing. Dial 0 below
`0x80` steers left in a race; dial 1 at `0xFF` drives. The test menu also
has CALIBRATE CONTROL DEVICE, which was not run.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/dirtdvls.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). It has lamps only so far: a lamp's `REG` is
`0x14`, the lamps port (`make m3-ram-show`'s `0xf0040014:b`, the byte last
written to it). Found 2026-12-29, frames counted from power-on.

- *Confirmed (OUTPUT TEST, three services from EXIT, test):* the test
  lights each line by itself in turn, 60 frames each, and says which: HEAD
  LAMP LEFT `0x10`, CENTER `0x20`, RIGHT `0x40`, START BUTTON LAMP `0x04`,
  VIEW CHANGE BUTTON LAMP `0x08`. `dirtdvlsa`, `dirtdvlsg` and `dirtdvlsj`
  light the same bits in the same order at the same frames, so all four
  read the one table.
- *Confirmed (by running the play-through):* the start lamp blinks with a
  credit to start (from the coins at 4,000 to the start); the view change
  lamp is lit all through the race (from 5,030); the three head lamps light
  one at a time in turn in the race, all three now and then, and blink
  together in attract (`0x70`). Bit 0 is the coin meter.
- The table has `lamp.start` and `lamp.view1`; the head lamps have no name
  in the format and are left out. *Not found yet:* any RAM word (no gate,
  speed or place).

## Unconfirmed

- What its 2D pictures should be: the device is not modelled.
- The link with another cabinet (`COMMUNICATION MODE`): MASTER and SLAVE race together, and three and four cabinets with MACHINE IDs 1 to 4 (above); SATELLITE was not tried.

## Drive board and rumble

Read with Ghidra from a race's RAM, and from a run with every byte logged
(2027-01-02).

- *Confirmed (by running it):* it writes `0xFE04_0010` one byte in three
  frames, from a queue, in the classes of `scud`'s and `daytona2`'s boards
  (docs/force-feedback.md, section 11.2). `0xC7`, `0xC4` the state of the
  game; in a race `0x10`-`0x13` in turn with `0x27`/`0x2F` and `0x30`-`0x3D`,
  and `0x9F` at a gear.
- *From its code:* `0x1752C` sends `0x1N` by the speed (0 to 3 over 40, 70
  and 110) and by which way the car slides. `0x2EF38` sends `0x3N` by the
  ground (three kinds) and how rough it is: on the first course, dirt all
  round, it runs for the whole race. `0x2B5D8` sends a blow from another
  car, `0x5N` or `0x6N` by its side, N 0, 1, 3, 5 or 7 by its force, and
  holds the other commands back for 6 to 10 frames. `0x17064` and `0x17114`
  send `0x9F` at a gear change.
- *Confirmed (by running it):* the byte at `0x261E50` counts the frames
  since the buggy touched anything (it blinks the head lamps with it): 1 in
  the frame it does, in the race only. The car's record has why (`+0x542`:
  1 another car, 2 a wall, 4 something on the track), but the record moves
  with the car's place on the grid, so the rumble does not use it.
- Wheel force, a preview (2027-01-02, docs/force-feedback.md, 10.1): as `scud`'s, whose board program its zip has,
  while the halfword `0x21B048` is 1. *Confirmed (by running it):* that is from the board's `0xC7` at GO! to its `0xC9` at time
  up (frames 4,301 to 11,298 of the play-through), and it is 3 in the menus and attract. No real wheel has played it.
- The rumble: a touch is 4/7, another car's blow N/7, and the vibration is
  not played. *Unconfirmed:* how hard a wall was hit is not told apart; a
  car's blow was not met in the runs (the code says it).
- The other dumps (`dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj`) have their own
  programs, not read: no rumble.
