# `skichamp`

## What's known about `skichamp`

Ski Champ, on the later Model 3 board. It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here is
from the game's code and from runs on the model.

- *Confirmed (by its code):* the zip's two middle program chips are
  named the wrong way round. Loaded as named, the reset vector's code
  is nonsense; swapped, it reads `lis r13,0x1F; addi r13,r13,-0x8000`
  as the other games' do, and the game runs. The loader swaps them for
  this set (`rom::SWAPPED_SETS`).
- *Confirmed (by its code and by running it):* it checks a drive board
  (the motors under the skis) through the switch ports: it writes
  `0x5E` to the port at `+0x20`, reads `+0x0C` and sends commands at
  `+0x10` (code at `0xECB4`, the check from `0x52694`). It sends 0 and
  waits for `0xCE`, then sends a setting and waits for `0xFF`; given
  neither for `0x1E0` frames it says `DRIVE BOARD TROUBLE CODE: FF`.
  The board model gives those two answers (`inputs.rs`, the drive
  board stand-in): what the real board says to anything else is not
  known.
- *Confirmed (by running it):* it shows `CHECK DRIVE BOARD`, `NO
  DAUGHTER BOARD DETECTED`, `THIS MACHINE IS STAND-ALONE`, the warning
  and its attract mode (a mountain, skiers, `CREDIT 0 / 2`); from a
  coin and start, `SELECT PLAYER` with its four skiers and a count
  down, a warning that the foot controller is let loose, `READY`,
  `GO!` and the run down the first area with the time, the speed and
  the course map, 5,200 frames without a stop.

```
make m3-boot SET=skichamp M3_STEPS=14444456000 M3_ARGS="--dials 80,80 --keys 1800:coin1*4,1840:coin1*4,1900:start1*4,2000:start1*4,2020:c0*4,2040:start2*4 --frames out/scratch/skichamp --frames-from 1850 --frames-every 150 --frames-most 24"
```

- *Confirmed (by its INPUT TEST, service pressed three times):* the
  cabinet's byte (`a`) has SELECT 1 (bit 6), SELECT 2 (bit 7), SELECT
  3 (bit 4, the start button's) and POLE-LEFT (bit 5, the second start
  button's); POLE-RIGHT is bit 0 of `c`. INCLINING is dial 0 and SWING
  dial 1. These are its controls (`crates/model3/src/controls.rs`).
- FOOT SENSOR (R) and (L) read ON with nothing held, and no single bit
  of the switch bytes or the DIP switches changes them: they are likely
  the drive board's (*unconfirmed*), and the model has nothing for them.

## Controls

*Confirmed (its VOLUME SETTING, test menu, 2026-12-29):* a new cabinet
calibrates the foot controller's two potentiometers as SWING MIN `3C`,
MAX `D0`, NEUTRAL `88` and INCLINING MIN `5F`, MAX `A6`, NEUTRAL `88`
(the kept file's `0x28` to `0x2F`). The controls follow it
(`model3::controls::Sight::Span`): at rest both dials read `0x88`, and
each half of a control's travel reaches its end of the calibration.

*Confirmed (by running it, 2026-12-30):* both dials steer the skier, in
opposite senses. From a run at rest (`0x88` from frame 4,500), one dial
turned at 4,700 and the pictures compared by how far the scene slid
sideways: incline `A6` slid it 15 and 24 points left at 4,730 and 4,740
(the view turning right), `5F` 14 and 22 right; swing `A8` slid it 40
right (the view turning left), `68` 39 left. Swing turns harder; at
its ends the skier skids or falls (the `漕げ!!` prompt, the boot icons).
Whether inclining also changes the speed is not known (one run read
91 km/h with it at `A6` and 136 at `5F`, 123 at rest: too few to say). So the two are put together
as Model 2's `skisuprg`'s edge and swing are: right on the stick (or
the right arrow) is incline up and swing down, a right turn by both.
*Unconfirmed:* how a player stands on the real controller to do that,
and whether a carve wants the two apart (a second stick could take
swing; the bindings page can move it).

In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse
and gamepad"): left and right (the arrows, the pad's left stick) lean
the skis, Z and X the left and right pole, Q and W select 1 and 2
(start is select 3); on a pad LT or LB the left pole, RT or RB the
right, X and Y select 1 and 2. *Not yet checked:* nobody has played
them by hand.

## Play-through

`make m3-playthrough SET=skichamp` (`tools/m3-playthrough.sh`),
2026-12-15 and again 2026-12-30 (11,000 frames since): two coins,
start, a skier, then the inclining and the swing turned left and right
every 60 frames; with `--ppc-jit`, a picture every 60 triggers.
*Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,803 | Black, the checks, the warning, the attract mode |
| 2,345-2,887 | `SELECT PLAYER` |
| 3,480 | The foot controller's warning (in Japanese) |
| 3,886-4,248 | The helicopter, `AREA 1`, `READY` |
| 4,280-8,800 | Area 1 skied, the clock from 55 to 00 (the CheckPoint's 20 s at 6,700), 81 to 137 km/h; the sky reddens from about 8,000 and a fall wraps the skier in pink snow (8,348 to 8,500) |
| 8,800-9,150 | `TIME IS UP`, `4TH` |
| 9,200-9,900 | The rank (`RETIRED`), then `GAME OVER` |
| 10,300-11,000 | A white fade, then the attract mode again (`CREDIT 0/2`, `INSERT COIN(S)`) |

So a game runs from a coin to its end and back to the attract mode.

*The pink wash (looked at 2026-12-30):* the game's own scene, not a
fault of the picture. The software picture and the GPU's agree at
frame 8,400 (202 of 190,464 points over a level apart): the last
stretch of area 1 is lit red, its sky peach in both, and the wash is
the cloud of snow a fall throws up, the skier under it; the 2D layers
add nothing pink. The white at the end is a fade between `GAME OVER`
and the attract mode. *Unconfirmed* against a real cabinet.

- Sound: quiet: -42 to -47 dBFS a 15 s stretch, the loudest point
  2,136 (`vf3a` -26 to -32, 12,314). *Confirmed (by running it and from
  its sound program, 2026-12-15):* by the program's own levels
  (`docs/hw/model3.md`, "Why `oceanhun` and `skichamp` are quiet"): its
  slots have total levels of `0x35` to `0x48` and a direct send of 3
  (a sample at full scale comes out 44 to 51 dB down, where through
  `vf3a`'s slots it is some 22),
  and it sends no level offset nor master volume. Nothing missing in the
  board model was found. Its first chip also sends some parts out of
  its MIDI port (21,408 bytes in the run: note-ons and the like, as
  `eca` does), which nothing on the board model reads; its code queues
  them for its own chips as well. *Not listened to.*
  *Confirmed again (2026-12-29):* every byte sent reaches the program,
  its `VOLUME SETTING` menu is the foot controller's potentiometers,
  not a sound level, and it has no music board; -44.5 dBFS over the
  play-through where `vf3a` has -29.9 (`docs/hw/model3.md`, "Why
  `oceanhun` and `skichamp` are quiet", "Looked at again").
  *Its level in the player (2026-12-29, decided):* +15 dB
  (`romset::games::model3`, `SKICHAMP`'s `level`), added to the boards'
  mix as a Model 2 game's level is, under the player's Volume
  (`docs/hw/model3.md`, "The level each set plays at"). Measured with
  `m3-sound`: the play-through -44.4 to -29.4 dBFS, its loudest point
  2,136 to 12,012 of 32,767; the first 60 s of the attract mode -47.4
  to -32.4, 1,397 to 7,856; `vf3a`'s attract mode -27.8. Nothing clips.
  *Unconfirmed:* not listened to.
- Speed: 1.00 of the board's speed, 3.4 ms a frame, one list of 4.3 s
  at start-up (2026-12-14, `docs/hw/model3.md`, "How fast each set
  plays").
- *In the player (2026-12-30, unseen, `tools/hidden-play` 185 s with
  the play-through's keys and `--stats`):* 11,069 frames at 0.99 of
  the board's speed, 2.2 ms of the board model a frame, none over a
  frame's time. The sound ran dry every 15.5 s or so, as `vf3a`'s does
  in a hidden window (its 50 s run the same: the hidden workspace's
  redraws, not the game).
- Run-ahead (`m3-run-ahead`, 2 frames, `hold-clock` held): 1,450 frames
  compared with a plain run, 0 differ. The JIT's scout (`m3-hitch`,
  4,400 frames): a first session 2 frames over a frame's time (18.5 ms
  the longest, frame 1,013), with the scout none (9.7 ms).
- So by script and unseen in the player it plays from a coin to its end
  and back, its sound quiet by its own levels (made up by its level in
  the player, +15 dB).

## Cheats

The poke table is `crates/romset/src/games/pokes/model3/skichamp.txt`
(`make m3-ram-pokes SET=skichamp`; docs/cheats-model3.md).

- **The clock stays full** (`hold-clock`): RAM `0x61399c`, a 32-bit
  count of frames, held at `0xCE4` (3,300, 55 s: INITIAL TIME and
  AREA1's together). *Confirmed (by running it, 2026-12-30).* Found
  with `make m3-ram-search` on the play-through: three longs fell by
  one a frame through the run (`0x212254`, `0x612570`, `0x61399c`);
  held, the first two changed nothing (the game writes them from the
  third), the third held all three. Held from frame 4,000 the HUD
  shows 55 all run and the skier goes on past the CheckPoint into
  AREA2 (frame 10,000), where the plain run's time is up at 8,800;
  held from power-on the attract mode and the credit screens are the
  same pictures (frames 600 to 2,300). It reads 0 in the attract mode
  and `0xCE4` at the select screens.
- Not found: the place (the HUD's `4/4` stayed 4 in every run, so no
  value to search by).

## Rumble

None: its drive board moves the skis' platform, a motion like Model
2's `skisuprg`, with no motor in the player's hands to give a pad
(docs/force-feedback.md). DRIVE BOARD POWER (below) sets it.

## Link play

*Confirmed (by running it, 2026-12-30):* its NETWORK ASSIGNMENTS page
is `harley`'s: COMMUNICATION STAND-ALONE or NETWORK, and with NETWORK
PRIVILEGE MODE MASTER or SLAVE and CABINET ID NUMBER. In the kept
file's record (each changed once in the menu): COMMUNICATION NETWORK
sets `0x24` to 1, SLAVE `0x27` to 1 (MASTER 0), CABINET ID 2 `0x26` to
1 (the number less one).

Two cabinets set so (one MASTER with ID 1, one SLAVE with ID 2) ski
together over the modelled network board (`make m3-link-run
SET=skichamp KEPT0=... KEPT1=...`, 5,200 frames): both start the board
at frame 325 (`link ready: IDs [0, 1], 2 nodes`), and with the same
keys both reach `SELECT PLAYER` and the run, where each screen shows
the other's skier on the slope and the places differ (3/4 on the
master's, 4/4 on the slave's at 4,500). Its blocks are `0x400` bytes
(the board's word `0x404`, as `scud`'s): the node's number at `0x04`
(1, 2), the master's own fields at `0x18`-`0x58`, skier floats from
about `0xE8`.

Its link play entry (`romset::games::model3_link`, since 2026-12-30):
blocks of `0x400`, up to 4 cabinets (CABINET ID NUMBER 1-4, its menu
walked), the roles set in the kept file's record by the bytes above, as
`harley`'s are; a leaver keeps its number and from `0xE8` on
(*unconfirmed* where the skier's part starts). Two cabinets so set
from a new cabinet's kept file (`m3-link-run --roles`) ski together,
and with the slave leaving at frame 4,600 the master skis on to 6,000. So the player offers
linked sessions of it, as of the other linked sets (docs/model3-link.md).

*Confirmed (by running it, 2027-01-02):* that is with the others' blocks one
frame old (`--delay 1`, as on one screen). At 2, 3 and 4 both cabinets stay on
their role page (`THIS MACHINE IS MASTER CONTROLLER`, `THIS MACHINE IS SLAVE`)
to the end of a 4,700-frame run, the board's link up. Why is not known. A
network's delay is 2 or more, so the player refuses a network game of it and
says so (`m3::linked::config`).

## Bezel signals

The table is `crates/romset/src/games/signals/model3/skichamp.txt`
(found 2026-12-30, frames from power-on with the play-through's keys):

- `gate`: `0x1c31c6` (a halfword), `0x803F` from the frame the clock
  starts (4,280) to the end of `TIME IS UP` (9,150), 0 before and
  after; 0 at all 79 samples of a 20,000-frame run with no input while
  the speed word read the attract mode's demo skiers at 76 of them.
- `game.speed`: `0x20150c`, a float, km/h = floor(v × 216) (132, 123,
  115 km/h on the HUD at 4,760, 4,900, 5,100 read 0.6116, 0.5709,
  0.5358).
- `game.time_left`: the cheat's clock, 0 to 3,300 frames; the
  CheckPoint raises it (`event.checkpoint`).
- `lamp.start`: SELECT LAMP 3 (`0x40`), the start button's lamp.
  *Confirmed (OUTPUT TEST, four services from EXIT, test; service moves
  to a line, test turns it on and off):* SELECT LAMP 1 `0x10`, 2 `0x20`,
  3 `0x40`; FOOT CONTROLLER CLUTCH and MOTOR change nothing on the
  lamps port (the drive board's). In the play-through the lamps light
  at the credit and through `SELECT PLAYER` (1,920 to 3,180), never in
  the run. SELECT LAMP 1 and 2 have no name in the format.

## Cabinet settings

*Confirmed (by running it, 2026-12-30):* the `scud` library's record
(docs/games/scud.md, "Cabinet settings"), id `10 A1 82 01`. Each line
changed once in the test menu and the kept file read:

| Byte | Line | Stored | Shown |
|---|---|---|---|
| `0x1F` | INITIAL TIME | 0-6 | 30-60 s by 5 (new: 30) |
| `0x1E` | EXTEND TIME | 0-5 | 10-35 s by 5 (new: 20) |
| `0x21` | AREA1 (MOUNTAINTOP) | 0-4 | 15-35 s by 5 (new: 25) |
| `0x20` | AREA2 (LARGE FOREST / SNOWY WASTELAND) | 0-4 | 15-35 s (new: 25) |
| `0x23` | AREA3 (GIGATIC GLACIER / SNOWY CANYON) | 0-4 | 15-35 s (new: 30) |
| `0x29` | DRIVE BOARD POWER | 0-3 | 1-4 (new: 2) |
| `0x25` | ADVERTISE SOUND | 0, 1 | OFF, ON (new: ON) |
| `0x16` | COIN/CREDIT SETTING | 1-27 | #1-#27 (new: #12) |

The coin page is `harley`'s layout: the number at `0x16` and the
MANUAL SETTING's counts beside it (`0x12`, `0x14`, `0x15`, `0x17`; #13
wrote `0x15` 2, #27 FREE PLAY `0x12` 1), all 27 of the shared list
(the page shot through a full turn). COUNTRY (JAPAN) is shown under
EXIT and cannot be changed; the VOLUME SETTING's bytes (`0x28`-`0x2F`)
are the controller's calibration, not offered. The table is
`crates/romset/src/games/opsettings.rs`.

## Wide views: the HUD

*Left in the middle (2026-12-31):* the course map (3D, the line from
`START` to `NEXT` at the left) and the place tags over the other skiers
(`1st`, `2nd`, `4th`) are models of the same layer-3 view. Moved by their
own third, the tags leave their skiers for the edges; kept in place, the
map stays in the middle while the place (`3/4`) and `AREA1` beside it go
to the left edge (4,395 to 4,441, every 3rd picture). The map also comes
and goes (no models in layer 3 at 4,365 and 4,441), so a race told by it
would move the HUD back and forth.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9, and every 3rd picture from 4,380 to 4,480.

## What still looks wrong

- Nothing seen so far; only area 1 of the play-through and area 2's
  start (with the clock held) have been looked at.
- *Unconfirmed:* FOOT SENSOR (R) and (L), the drive board's answers
  beyond the start-up check, and the foot controller's feel.
