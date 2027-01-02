# `swtrilgy`

## What's known about `swtrilgy`

Star Wars Trilogy, on the later Model 3 board, with a lever that
pushes back and the DSB2 music board. It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Everything here is from
the game's code and from runs on the model.

- *Confirmed (by running it):* from a blank EEPROM it shows the SEGA
  and LucasArts logos and an attract mode in 3D: the duel with Vader
  under `STAR` and `WARS` bars, the title over a picture of the films,
  an X-wing and TIE fighters over the Death Star, under `CREDIT 0` and
  `INSERT COIN(S)`: 7,324 triggers in 4,800 frames.

```
make m3-boot SET=swtrilgy M3_STEPS=13333344000 M3_ARGS="--frames out/scratch/swtrilgy --frames-from 300 --frames-every 230 --frames-most 20"
```

- What it needed of the model (`docs/hw/model3.md`): its music chips
  told from the program's chips and the samples, which have the same
  socket numbers ("The music board"); the board of its feedback lever
  answering at start-up, without which it stops on `FAILED FEEDBACK
  LEVER INITIALIZE.` ("The lever that pushes back"); and the block
  device's stand-in finding the copyright text it keeps right after
  the scrambled block, without which it covers the screen with letters
  and plays on under them ("The block device's text, kept without
  lengths").

- *Confirmed (by running it):* it plays from a coin. Four coins 40
  frames apart from frame 1,500, `start1` at 1,700 and 1,760, `c5`
  (FIRE0) every 8 frames from 1,800 and `start1` every 300 from 2,000:
  `SELECT STAGE` (YAVIN, HOTH, ENDOR), `EPISODE IV YAVIN`, the X-wing,
  `DESTROY THE DEATH STAR`, then the stage flown with the lever at
  rest and the trigger held: TIE fighters, a Star Destroyer, the
  score to 900 and the shield down to 34 by frame 5,400.

```
K=1500:coin1*5,1540:coin1*5,1580:coin1*5,1620:coin1*5,1700:start1*5,1760:start1*5
for f in $(seq 1800 8 5400); do K=$K,$f:c5*3; done
for f in $(seq 2000 300 5400); do K=$K,$f:start1*4; done
make m3-boot SET=swtrilgy M3_STEPS=15000012000 M3_ARGS="--keys $K --sent-log out/scratch/sw.tx --frames out/scratch/swtrilgy --frames-from 1650 --frames-every 150"
make m3-sound SET=swtrilgy M3_ARGS="--sent-log out/scratch/sw.tx --wav out/scratch/sw.wav"
```

- *Confirmed (by the data and that run):* its music board plays.
  The game sends `AE 10 02` as the stage starts (38 s in) and the
  board plays track 2 looped, frames that chain from its start to its
  end address exactly (`docs/hw/model3.md`, "The music board"). The
  attract mode asks for none. *Not yet checked:* any of it by ear.

- `swtrilgya` (program `epr-21379` to `21382` without the `a`) runs and
  plays the same way. `swtrilgyp`, a prototype with chips of its own
  and no music board, ran as the model was: it shows `WAIT SETUP THE
  FEEDBACK STICK.` and goes on without an answer, never calls the
  block device, and plays a stage from a coin with the same keys (its
  stage select is in Japanese, with HOTH shown done).

- *From its code (2026-12-20; the menus not walked):* its link settings are LINK TYPE (STAND ALONE, CAR 1 to 4, RELAY), the same list as `srally2`'s; no access to the board was seen in 2.4 billion instructions, so when it checks is not known. The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* no link setting in its menus: GAME ASSIGNMENTS (nine services down from EXIT) has CABINET TYPE DX or U/R, COUNTRY, ADVERTISE, DIFFICULTY and FEEDBACK LEVER. With the network board modelled (`m3-boot --net-board`) it runs and sends the board no command.

## Controls

Seen in the test menu's INPUT TEST (`test` opens the menu at EXIT,
`service` four times to INPUT TEST, `test` to choose):

| Control | What it is |
|---|---|
| Dial 1, dial 0 | The lever's X and Y (`stickx`, `sticky`) |
| `c0`, `c1` | EVENT0 and EVENT1 |
| `c5`, `c4` | FIRE0 and FIRE1 (FIRE0 fires in play) |
| Coin 1 and 2, service, test | The cabinet's |

In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse and
gamepad"): the arrows the lever, X or Space FIRE0, Z FIRE1, A and S
EVENT0 and EVENT1; on a pad the left stick or the d-pad, A or RT FIRE0,
B or LT FIRE1, X EVENT0, Y EVENT1, as Model 2's `skytargt` (the arrows
and the d-pad move the lever at once, with no ramp: since 2026-12-30).

- *Confirmed (by running it, 2026-12-30; pictures):* the lever's
  directions. In play, with the dials set from frame 4,000 of the
  play-through, the sight goes to the top of the picture with dial 0
  (`sticky`) at `0x10` and to the bottom at `0xF0`, to the left with
  dial 1 (`stickx`) at `0x10` and to the right at `0xF0`. So low is up
  and left, as the arrows and the pad's stick (up is the axis's low end)
  have it: not a flight stick's pulled-back-is-up.
- *Confirmed (by running it, 2027-01-01; pictures):* EVENT0 and EVENT1
  are for the moments that say `PRESS THE EVENT BUTTON` (the proton
  torpedoes at the exhaust port; the duel with Boba Fett).
- *Played by hand (2027-01-01):* the sight snapping back to the middle as
  the stick was let go, and moving in jumps, felt wrong: "The sight".

### The sight

*Confirmed (by running it, 2027-01-01):* the lever held at 77 values each
way in the first stage, the sight's middle read from the pictures.

- The sight is where the lever is, at once: a throw from `0x90` to `0x30`
  is drawn there in one move, with no easing of the game's own.
- It goes from 34.5 to 462.5 of the picture's 496 points across and about
  30 to 353 of its 384 down, two points a step of the lever (1.5 down),
  less near the ends. Past a step that is as fine as it can go.
- From about 123 to 133 the sight stays in the middle: the game's own dead
  zone. A stick's on top of it made the first move a jump.
- The byte at `0x23b7e2` says what the lever is for: `0xEF` all through a
  stage (the two space stages, Hoth and the base on foot), `0xCF` in the
  duel (and the attract mode's), `0xBF` in SELECT STAGE and the
  briefings, `0xAF` after MISSION FAILED, `0xFF` in a stage's
  introductions. Read every 20 frames over two runs, and at points of a
  third to frame 38,300. *Not checked:* in `swtrilgya` (no dump here; its
  other words are `swtrilgy`'s), or in the Endor stages and the duel with
  Vader.
- *Correction (2027-01-01, confirmed by running it):* those are its values
  on a first start, with no kept memory. Started with the memory a session
  kept (`--kept`), the same script has bits `0x88` clear throughout: `0x67`
  in a stage, `0x37` in SELECT STAGE, `0x77` in an introduction, `0x27`
  after MISSION FAILED, `0x32` or `0x12` in the attract mode. Bits `0x70`
  tell them apart both ways: `0x60` a stage, `0x40` the duel. (The duel's
  `0x47` on a later start is expected from this, *not seen*.)
- SELECT STAGE and the duel want the lever thrown one way or another (the
  duel shows arrows).

So the player (`crates/play/src/m3/lever.rs`) aims as a gun's stick does:
in a stage the stick, the d-pad and the arrows move the sight and it stays
(**Stick aim**, *Moves the sight*), through the measured curve, which skips
the dead zone; a small push is slower than its share. *Points* has the
stick as the lever, through the same curve. The mouse puts the sight under
it, its left and right buttons FIRE0 and FIRE1, its middle one EVENT0. In
SELECT STAGE and the duel the stick is the lever as it stands. A flight
stick set up under Controls always is.

## Play-through

`make m3-playthrough SET=swtrilgy` (`tools/m3-playthrough.sh`),
2026-12-15: one coin, start, FIRE0 every 8 frames to frame 11,000, the
lever at rest; 12,000 frames with `--ppc-jit`, a picture every 60
triggers. *Confirmed (by running it; every picture looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,502 | Black, the logos, the duel with Vader |
| 2,281-3,061 | `SELECT STAGE`, `EPISODE IV YAVIN`, `DESTROY THE DEATH STAR` |
| 3,840-9,300 | The stage: TIE fighters, a Star Destroyer, the Death Star's surface, the score to 45,400 and the shield to 12 |
| 10,080 | `MISSION FAILED...`, `TOTAL SCORE 00046600` |
| 10,799-11,800 | The attract mode again |

(With four coins, as the first run had, the held trigger takes the
`CONTINUE?` on the credits left.) So a game runs from a coin to its end
and back to the attract mode.

- Pictures: nothing wrong seen but the introduction's black lower third
  (below).
- Sound: the music board's track and the sound board, -26 to -38 dBFS
  a 15 s stretch after the start-up, the loudest point 14,137, nothing
  clipped, no jumps. *Not listened to.*
- Speed: 1.00 of the board's speed but 48 frames over a frame's time,
  the longest 70 ms (2026-12-14, `docs/hw/model3.md`, "How fast each set
  plays"). *Confirmed (by running it, 2026-12-15):* they are the
  program translated the first time it runs, not the board model.
  `m3-boot --frame-times 16` over the play-through's script (12,000
  frames, `--ppc-jit`, translating on the one thread) has 15 frames over
  a frame's time, and in each most of it is translating: frames 1 and 2
  (20 and 17 ms of 25 and 22), 641 (70.6 ms of 79.7, 259 blocks: the
  attract mode's 3D starts), 649 to 652 (18 to 27 ms each, 75 to 128
  blocks), 3,216 to 3,219 (the stage starts: 48 ms of 51 at the most,
  286 blocks), 3,317, 9,290 and 10,687; some 0.25 ms a block. No page
  was given up and no block thrown away for being written over: it is
  new code, not code the game rewrites. In the player, which translates
  on other threads, the same frames are the long ones (unseen, 75 s
  under a load of 14: 14 frames over, the longest 128 ms at frame 660,
  others near frames 60, 120, 1,560, 1,920 and 2,460), the
  interpreter running the new code meanwhile; between them the board
  model takes 1 to 2 ms a frame. So nothing for this game in the
  board model: the time to translate is the JIT's (`docs/hw/model3.md`,
  "Performance", item 7).
- So by script it is near the bar: its long frames are the JIT's
  warm-up, shared with every set.
- **`swtrilgya` and `swtrilgyp`**, *confirmed (by running them,
  2026-12-30; every fourth picture looked at):* `make m3-playthrough`
  with their title's script. `swtrilgya`: the logos, the duel, `SELECT
  STAGE`, Yavin flown to the trench, `MISSION FAILED...` and its score,
  the attract mode again; sound and music -26 to -38 dBFS a 15 s
  stretch, peak 13,872. `swtrilgyp`: `WAIT SETUP THE FEEDBACK STICK.`,
  the warning, its Japanese stage select, Yavin to 14,200, `CONTINUE?`,
  `MISSION FAILED...`, the attract mode (the title and the opening
  crawl); sound -32 to -44 dBFS, peak 7,280, its sound board told of 22
  MIDI bytes lost of 123,100 (why, and that it is not heard: "The
  sound board's lost bytes", below).
- *Measured again 2026-12-22, with the PowerPC JIT's hot-block list
  (docs/jit.md, "Hot-block list"):* from the second session on, the
  blocks a session translated are translated again at boot, ahead of
  the game. `REMODEL_PPC_JIT_BG=1 m3-boot --ppc-jit --frame-times` over
  the script's first 3,400 frames, three runs each (a load of 2 to 5):
  frame 641 17.3 to 17.4 ms of the board model's time without the list,
  10.1 to 10.9 with it (all of its blocks ready; 2 ms of it putting them
  in, the rest the frame's own work, about what it takes the second
  time); the stage's start (3,216 to 3,219) at most 4 to 7 ms, 2.6 to
  2.8 with it. In the player (unseen, `--stats`, sessions without and
  with a list in turn, a load of 2 to 4): the longest frame near 660
  was 15 to 38 ms without one (six sessions, 19 to 34 the middle four)
  and 10 to 26 with it (five sessions, 10 to 16 the middle three). What
  is left at frame 641 in a first session is the workers' pace: its 250
  new blocks keep eight of them busy for most of the frame.
- *Measured again 2026-12-29, with the JIT's scout* (docs/jit.md, "The
  scout"): a copy of the machine runs ahead of the game on a thread of
  its own, and the game takes what it translated. `make m3-hitch
  SET=swtrilgy` (the play-through's first 3,400 frames held to 60 a
  second, three runs each way in turn, a load under 1 to 5): the longest
  frame of a first session (frame 641 each time) 15.3, 15.6 and 18.6 ms
  of the board's time without the scout (one frame over a frame's time
  in three runs), 7.2 to 8.2 ms with it (none over; frame 641 7.2 and
  7.5); of a later session (the list made) 11.9 to 14.2 without, 7.8 to
  10.3 with. The state hash `5d68a9035e19c951` in every run. Unpaced,
  with the processor's time-stamp counter in the machine's loop (a
  measuring change not kept), frame 641's 15 to 17 ms in a first session
  without the scout were 7.4 to 8.5 ms in blocks, 1.2 to 1.7 getting to
  them and 5.1 to 7.1 ms interpreting 220,000 to 280,000 instructions;
  with the scout, 6,200 interpreted. So its long frames by `m3-boot`
  are gone in a first session too. In the player (unseen, `make
  hidden-play SECS=70 GAME=swtrilgy M3=1` with the script's keys and
  `--stats`, each a first session with a cache folder of its own,
  `REMODEL_SCOUT=0` and the default in turn, three each, a load under
  2): the longest frame of a session (in the second that ends at frame
  660, the attract mode's 3D) 14.9, 15.1 and 16.8 ms of the board's time
  without the scout, and 7.1, 7.1 and 8.4 (that one in the boot's first
  second) with it; the mean 0.70 to 0.72 ms a frame either way. *Unconfirmed* by hand play.

### The sound board's lost bytes

Looked into 2026-12-31 (`swtrilgyp`'s 22 of 123,100).
`make m3-playthrough` for both sets, then `m3-sound` on each run's
bytes with a print, not kept, of every byte the first SCSP's MIDI
input took or dropped, with the 68000's PC and SR; the sound programs
read with Ghidra (68000; the project deleted after, no listing kept).

- *Confirmed (by running it):* the parent loses bytes too: `swtrilgy`
  100 of 165,417. Every byte is lost the same way: it comes while the
  sound program is starting over with interrupts masked (SR `0x2704`,
  the PC in its RAM-clearing loop), so the SCSP's 4-byte MIDI FIFO
  fills and the rest overflow. Nothing is lost in play.
- *By its code (`swtrilgyp`'s program; the parent's has the same
  vectors and stops at the same places):* the MIDI input's
  interrupt (level 3, by the program's interrupt levels `0x88`, `0x48`,
  `0`) reads one byte at a time; a status byte `0xFF` jumps to the
  program's start (`0x6006CA` marks a restart and goes to `0x600120`),
  which masks interrupts, waits, clears both SCSPs' RAM a long at a
  time (229,376 `clr.l`/`dbf` turns), sets the chips up, reads the
  FIFO four times to empty it and only then unmasks them. On the model
  that takes 8.44 million cycles, 0.75 s at the 68000's clock taken from
  Model 2 (11.29 MHz), 0.61 s of it the clearing; the cycles are the
  68000's own instruction times, and wait states on a real board could
  only add to them (30 cycles a turn measured, as the 68000's manual
  times `clr.l (An)+` and a taken `dbf`).
- *Confirmed (by running it):* the game sends `FF FF FF` (a restart) at
  frame 1 and at scene changes, and the next commands sooner than that:
  - `swtrilgyp`: frame 8's `AE 10 00` (3 bytes, 0.13 s after frame 1's
    restart; the same commands are sent again at 1,273 and taken), and
    19 bytes of frames 1,289 to 1,291 (0.27 s after frame 1,273's
    restart), whose last three are a restart again: what they would
    have set is wiped by it, and nothing more comes until frame 1,506.
  - `swtrilgy`: frame 8's same 3 bytes, and 97 of frames 273 to 275
    (0.27 s after frame 257's restart): a restart, a channel setup and
    `A0 11 02`, sent only that once. Delivered after the restart
    instead (frame 273 dropped, 274 and 275 sent at 310 and 311), the
    run has the same 1,708 key-ons and the same level within 0.3 dB in
    every 10 s window to the end; the first sound (12.4 s) comes 25
    samples (0.6 ms) later and is otherwise the same sample for sample,
    and later sounds differ only by such timing. So not heard.
- So it is not the model's timing as far as it can be told: a board
  would drop them unless its 68000 ran about three times faster than
  Model 2's (0.27 s against 0.75 s), and they are not heard. Nothing
  changed. *Unconfirmed:* the Model 3 sound board's 68000 clock (taken
  from Model 2), and whether the main board waits for an answer from the
  sound board that the model does not give (the programs have a switch
  that sends `0xF0` back every tenth timer tick and `0xF1` from its
  sequencer; the runs never turn it on, and the game sends on without one).

## Bezel signals

- *Confirmed (OUTPUT TEST, five services from EXIT, test, 2026-12-29):*
  its lines are EVENT0, EVENT1 and PANEL, and it lights each in turn by itself,
  the cursor with it, 60 frames each: `0x04`, `0x08`, `0x10` on the lamps
  port. In the play-through
  `0x10` is lit through play and `0x1C` from 7,200. None of them has a name
  in the bezel signal format (`docs/bezels-reference.md`): left out.
- *Confirmed (by running it, 2026-12-30):* a table of the SHIELD,
  `crates/romset/src/games/signals/model3/swtrilgy.txt` (`swtrilgy` and
  `swtrilgya`). `make m3-ram-search` over the play-through script's stage
  found three words reading 100, 76, 76, 52 at frames 3,500, 3,700, 4,800
  and 5,000 (the hits at about 3,637 and 4,887, the gauge's 076 with them):
  the halfwords `0x22159A` and `0x2215A0` and the long `0x1BC974`. The
  long is the HUD's copy, 0 outside a stage (0 at all 47 samples, every
  250 frames, of a 12,000-frame run with no input; 100 from the stage's
  start at 3,250 to 0 at MISSION FAILED, about 8,250), so it is the
  **gate** (1 or more) and **`game.health.p1`** (0 to 100), and
  `event.hit.p1` follows it. `swtrilgya` reads the same words at every
  sample. **`swtrilgyp`** has its own (`swtrilgyp.txt`): the long
  `0x158434`, 100, 84, 68, 52, 36, 18, 2 over its play-through (the
  gauge's 084, 036, 018, 002 in pictures), 0 in a no-input run.

## Cheats

The poke tables are `crates/romset/src/games/pokes/model3/swtrilgy.txt`
(`swtrilgy` and `swtrilgya`) and `swtrilgyp.txt`; their labelled lines
are the player's Cheats page's (docs/play.md, "Cheats"; docs/cheats-model3.md).

- **Shield never runs down** (`hold-shield`): the halfword `0x22159A`
  (`swtrilgyp`: `0x1BADF2`) held at 100. Of the three words above only
  this one, held, moves the others (held, the long is written over each
  frame; `0x2215A0` held leaves the shield falling). *Confirmed (by
  running it, 2026-12-30):* held from frame 10 the HUD shows 100 through
  every hit and the stage plays on into the Death Star's trench past
  frame 11,500, where without it MISSION FAILED comes at about 8,250;
  a no-input run's pictures (frames 1,500 to 5,500) are the same with
  it as without, picture for picture; the same in `swtrilgya` and, at
  its own word, `swtrilgyp`.

## Cabinet settings

*Confirmed (by running it, 2026-12-30):* `srally2`'s kind of record
(docs/games/srally2.md): "3MESAG", the id `WSAT` at `0x06`-`0x09`, a
CRC-16 of its words `0x10`-`0x7F` at `0x0A` from `0xFFFF` complemented
(it fits every image the game wrote), no copy; `0x0E` counts the saves.
Each line of GAME ASSIGNMENTS (nine services from EXIT, test; COUNTRY
is shown, not chosen; service from EXIT goes to ADVERTISE SOUND) and
COIN ASSIGNMENTS (eight services) was set to each value by test presses,
the menus left by EXIT, and the kept file diffed against a run that
changed nothing, the page pictured at each value:

- DIFFICULTY bits 3-5 of `0x18`: VERY EASY `0x00`, EASY `0x08`, NORMAL
  `0x10` (a new cabinet's), HARD `0x18`, VERY HARD `0x20` (`srally2`'s
  bits, other levels).
- ADVERTISE SOUND bit 7 of `0x19` (ON set), as `srally2`'s.
- FEEDBACK LEVER `0x1A`: ENABLE 1, DISABLE 0. *Confirmed:* with it
  DISABLE the game sends the lever's board `0x00` every frame and
  nothing else through a whole play-through (`m3-boot --ff-log`), so it
  turns the player's rumble off too.
- CABINET TYPE: a test press there changed nothing saved: left out.
- CREDIT TO START and CONTINUE: eleven pairs (1/1, 2/1, 3/1, 3/2, 4/1 to
  4/3, 5/1 to 5/4, `vs2`'s list), the pair's place in the list doubled
  in bits 1-4 of `0x10`, and the start and continue doubled in the high
  and low nibbles of `0x13` (1/1 `0x22`, 3/2 `0x64`, 5/4 `0xA8`).
- COIN/CREDIT SETTING: `srally2`'s bytes (#2 `0x10` `0x40` with `0x14`
  2; #5 `0x11` 1; #12 `0x10` `0xC0`, `0x11` 2, `0x12` `0x41`; #22; #27
  FREE PLAY `0x10` `0xA0`, `0x11` 6), but `0x10`'s low bits are the line
  above's, so the table writes the number as bits.

`swtrilgya`'s record is `swtrilgy`'s byte for byte. **`swtrilgyp`**: the
same record and bytes (its new cabinet's `0x19` is `0x84`, JAPAN, and
`0x1A` `0x10`), no FEEDBACK LEVER line, and its COUNTRY is chosen
(`0x19`, which changes `0x15` with it: left out); its DIFFICULTY,
ADVERTISE SOUND and coin page measured the same. Its DIFFICULTY's labels
were not pictured (taken to be `swtrilgy`'s: *unconfirmed*). The table
is `crates/romset/src/games/opsettings.rs`.

## Rumble

*From the lever board's own program (2026-12-30; docs/force-feedback.md,
"The lever's board's program"):* the deluxe cabinet's lever board takes
`0x6N`/`0x7N` as a setting of the X and Y axes that lasts until
`0x60`/`0x70` or a new state, and runs it only with its servo on
(`0xC1`, `0xC8`). The game sends `0x75` `0x65` at each hit on the ship
and `0x70` `0x60` a second later (five times in a play-through,
*confirmed* by running it 2026-12-19). The player plays that as a pad
rumble at full strength for the second (`FfProtocol::Lever`,
`swtrilgy` and `swtrilgya`: their logs are the same byte for byte);
the attract mode's `0x61` `0x71`, sent with the servo off, are not
played. *Unconfirmed:* that the setting is a shake (the code only writes
the lever's motor device), the level, and all of it on a pad by hand.
`swtrilgyp` sends the board `0x00` every frame through a play-through
(no hit, no state byte): no rumble.

## Wide views: the HUD

*Left in the middle (2026-12-31):* the score goes to the top left
edge and the side's level (`DARK Lv.`/`LIGHT Lv.`) to the top right, the
sight (layer 3, view 0, at the picture's middle) staying where it is;
but the shield's count and ring at the bottom right go to the right edge
only when no message box is under them: with one (`Hey, you'll be
charged with treason!`, 3,356; the continue's, 9,656) they are one
element with it and stay in the middle, so they jump as messages come
and go (5,246 at the edge).

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9 (play: models in layers 2 and 3).

## Unconfirmed

- The lever's middle and its reach (taken as 0x80 and 127), and which
  of EVENT and FIRE are which buttons on the yoke.
- What the lever's board does with what it is sent in play (the
  pushes), and what its answers mean beyond the start-up. *Confirmed
  (by running it, 2026-12-15):* the test menu's FEEDBACK LEVER TEST
  (`test`, `service` three times, `test`) is FEEDBACK LEVER REACTION
  TEST: CENTERING, RIGHT, LEFT, UP and DOWN, each OFF or ON, and FORCEX
  and FORCEY, 0 to 7. Chosen with `test`, each sends the lever's board
  `0xC8` and a byte, and some frames later `0xC0` and a byte, between
  the `0x03` and `0x13` it sends in turn every frame: RIGHT `0x28` then
  `0x20`, LEFT `0x27` and `0x20`, UP `0x38` and `0x30`, DOWN `0x37` and
  `0x30`, FORCEX at 1, 2, 3 `0x01`, `0x02`, `0x03` (after both), FORCEY
  at 1, 2 `0x11`, `0x12`. CENTERING's byte is `0x03` or not told from
  the poll. So, by the test: `0x2_` the lever's X and `0x3_` its Y, 8
  and 7 the two ways and 0 none; `0x0N` and `0x1N` the X and Y force,
  N of 7. Each line stayed OFF with the model's answer (`0xCB` always);
  that the board's answer turns it ON is a guess. The pushes are not
  modelled (nothing in the player pushes back; a pad's rumble could
  stand in, as for Model 2's wheels, `crates/play/src/ff.rs`).
  In a play-through (2026-12-19) the lever's board was sent, besides
  the polls `0x13` and `0x03`, only pairs `0x75` `0x65` and about 60
  frames later `0x70` `0x60`, three times in 8,000 frames: by the test's
  pattern a shake on both axes at 5 of 7 and then off, at a guess
  (docs/force-feedback.md, section 11.1).
  *Confirmed (by running it, 2026-12-19; the frames looked at):* each
  `0x75` `0x65` comes as the player's ship is hit (the screen flashes
  white and SHIELD drops: five hits in a 12,000-frame play-through,
  five pairs), and `0x70` `0x60` 58-62 frames later. The attract mode
  sends `0x61` `0x71` and leaves them until the first hit's end, so
  what N means was not settled then; since 2026-12-30 the lever
  board's own program says (below, "Rumble"), and the hit is wired as a
  pad rumble.
- In the stage's introduction (frames 2,280 to 2,713 of the run
  above, both `swtrilgy` and `swtrilgyp`) the lower third of the
  picture is black. *By the data:* the game asks for it. The views
  that show the scene (0 to 3, layers 0 to 3) are 496 by 248 at the
  top of the screen (word 20 `0x03E0_07BF`, word 26 0), and their
  angles and edges' normals (words 8, 9 and 12 to 19) are for 248
  lines too, with square points: they are not a full screen squeezed.
  The other 28 views are the whole screen and hold one empty model
  each (`0x000800`); all four 2D layers are clear on every point
  (colour 0 is `0xBDEF`, see-through); and every view has 0 for a
  backdrop (word 32). In none of 30 frames of the scene is anything
  below line 250. So the model draws what it is sent; whether the
  board puts something there (a letterbox, the radio's pictures the
  program names, `patch_talk_vader_cgm` and the like) is unknown.
- Its CALIBRATION TEST: not run.
