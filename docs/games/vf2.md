# Virtua Fighter 2 (`vf2`, Model 2A-CRX, 1995)

Status: **plays** (`make play GAME=vf2`; the launcher's Model 2A group): a
game starts, the player-select screen draws its fighter, and its fights
play out round after round.

- *Confirmed:* the manifest verifies (33 chips, program set 2.1:
  `epr-18385..18388`). The i960 boots and uploads a 3,802-word TGP program
  at frame 34, which now runs on the MB86234 interpreter with no word of
  an unknown form (`docs/hw/mb86234.md`, "What `vf2`'s program added").
  Attract shows the fighters and stages in 3D, then the warning, the SEGA
  logo and "INSERT COIN(S)". The default setting is two coins a credit
  ("CREDIT 1/2" after one): `coin-start` inserts two, starts, and its
  punches pick Akira, and a round against Lau begins (a coin-start run
  of 600M instructions: player select at frame ~1,650, "SET 1" ~1,750).
- *Confirmed (by running its functions with chosen arguments on the
  interpreter):* the TGP's functions that the game calls most do the
  expected mathematics: arithmetic, 1/sqrt, sqrt, sine and cosine,
  atan2 and asin, push, pop, identity, translate, scale, the three
  rotations, transforming points, distances, normalising. Its function
  numbers dispatch through a table at `0x3F` + F; the argument and reply
  counts of every function the game calls match its code.
- *Confirmed (by running it):* fights play out. A coin-start run of
  1.5G instructions (10,354 frames) plays round 1 against Lau to a K.O.
  (frame ~2,700), "WINNER", then the next opponents (Sarah, then Shun)
  through rounds 2 and 3, with no ring-out. Before, a fighter fell
  through the ring 1.7 s into round 1 ("RING OUT"). The cause was the
  TGP's functions `0x6C`-`0x6F`, which read the skeleton's rotation
  angles and translations from a 64-word ring the i960 fills in shared
  RAM at `0x3800` (buffer RAM `0x90E000`-`0x90E0FF`): the MB86234 steps
  their pointer round the ring (a circular operand,
  `docs/hw/mb86234.md`), and the interpreter let it run on past the ring
  into other data, so the bone matrices filled with denormals and NaNs
  (from frame 979, in attract too) and the game's floor and ring-edge
  tests, which use the bones, saw a fighter outside the ring. Unconfirmed
  for the floor work itself: functions `0x4A`, `0x3A`/`0x3B`/`0x3E` were
  not changed and now give finite results throughout (they had passed
  the NaNs on).
- *Confirmed (by the pictures):* the stages and fighters are textured
  (stone towers, trees, brick floor, clothes and faces). The grey was
  not the chip roles, the polygons' attributes or the renderer: the
  texture headers and point lists (the `.25/.24` pair) decoded all
  along, and the polygons drew as textured with sensible headers (5,700
  distinct textures in a 200M-instruction run), but their texel sheets
  were empty. The game's boot copy fills Model 2A's video RAM only in
  the upper half of each bank's window (bank 0 words `0x80000`-`0xFFFFF`
  from `0x12200000`, bank 1 the same from `0x12600000`), where
  `srallyc` fills the lower half. A bank is 512K words (the sheet's
  1 MB), so its window's 2 MB of 32-bit words repeat, and the board model
  kept the upper half at an address the rasteriser never reads.
  `model2::bus::mirror_video_2a` now folds each bank's words to its 512K.
  Whether the hardware repeats the window or `vf2` addresses the bank
  differently is not told apart (both draw the same).
- *Confirmed (by the pictures, 2026-11-13):* the second texture pair
  `.27` (even words) / `.26` (odd) sits in its own 8 MB slot, at 16-bit
  word `0x400000` of the texture ROM, not straight after the first pair:
  the manifest no longer lists `Role::Textures` as packed. The display
  lists address texture points and headers at `0`-`0x1FFFFF` and
  `0x400000`-`0x5FFFFF` and nowhere between (`docs/hw/model2a.md` §5).
  Packed, the bank ended at `0x3FFFFF` and every read of the second pair
  gave 0. That was the "odd 3D on faces, hair and things attached to
  fighters": a fighter's head is one model drawn with the textures of
  its expression, and the base expression's points are in the first
  pair but the blinking and shouting ones in the second, so in those
  frames every face polygon sampled texel (0, 0) of its sheet (a flat
  skin colour where the face should be, flickering as the expression
  changed; the polygons, matrices and sort order were the same in good
  and bad frames). Lau's vest embroidery and sash, Akira's chest, the
  floor beyond the ring and the shadows' headers were flat or missing
  the same way. With the slot, faces animate (blinks, open mouths) and
  those surfaces are textured.
- *Confirmed (by running it and from the game's code, 2026-11-13):* the
  "flickering hair" was the fighters' headband tails, hair and braids
  (Akira's headband, Lau's braid and sash: objects with second-pair
  textures) missing from the display list in 3 frames of 5, in every
  renderer and with every enhancement off: the game left them out.
  It draws them in a task per fighter that has a time budget: each frame
  it reads how long the frame has run (timer 2, started at vblank) and
  skips a fighter's task if that plus the task's measured cost would
  pass 17,000 us (`0x4268`), counting the skips in RAM `0x500164`. When a
  task runs, it appends its objects at the end of the list and links them
  in with a jump the fighter's own objects left (buffer RAM `0x1960` into
  the list, patched to the appended block), so a skipped frame has the
  fighter without them. The game reads timer counts one word above where
  it writes them (`docs/hw/peripherals.md`, "Timers"), and the board
  model returned the timer at the address read, so the elapsed time came
  from a timer just restarted or one not running and the budget looked
  spent: 1,308 skips by frame 2,250 of a coin-start run. With the read
  moved a word, none in a 10,354-frame run (fights, game over, attract),
  the tails and braid are drawn every frame, and the game plays as before
  (rounds against Lau and Sarah, K.O.s, "GAME OVER"). The fights differ
  from earlier runs from the first frame the game reads a timer, so the
  frame numbers of older notes here no longer match exactly.
- *Confirmed (by running it):* the player-select screen draws its 3D
  fighter (the chosen fighter's head turning in the box on the left).
  Its lists (frames ~1,265-1,463 of a coin-start run) have no window
  command at all, only objects, so the renderers, which took each
  frame's raster stream on its own, had no window for them and dropped
  every polygon (none was built from the 2,837-word stream). The
  rasteriser keeps its window from frame to frame, so these objects draw
  in the window the last frame that set one left it with (the full
  screen); `model2::geo::carry_window` puts that window at the start of
  a stream that doesn't begin with its own (*hypothesis* for the
  hardware: that the rasteriser's window registers are simply kept;
  the picture is what the screen is for). It was not the TGP: the
  i960's ring writes and the TGP's ring pointer agree on every frame of
  a coin-start run (the first slot the i960 writes in a frame is RAM0
  `0x3D` at the frame's first `0x6C`-`0x6F` call, 2,632 frames, select
  screen included), the ring holds the pose (translation about
  (-0.22, -0.07, 1.01), then the angles), and function `0x34` copies
  the posed matrix, RAM1 at `[0x3F]` after a push/pop around `0x29`, to
  the list (byte offsets `0x18050`/`0x18098`, `0x50`/`0x98`, ...; the
  lists rotate round four 32 KB buffers at `0x900000`, and the i960
  leaves 12 words for it after each `0xB` command). Earlier notes here
  that the matrices came out identity were wrong.
- *Unconfirmed:* chip roles are by analogy with `srallyc` (main data
  `.10/.11 .8/.9 .6/.7 .4/.5`, polygons `.16/.20 .17/.21 .18/.22`, textures
  `.25/.24 .27/.26`).
- *Confirmed (from the ROM data and the sound driver; not yet by ear):*
  the samples are `.31 .32 .36 .37`, 2 MB each, back to back at the sound
  68000's `0x800000-0xFFFFFF`, tested as for `srallyc`
  (docs/games/srallyc.md). The sound program `epr-17574.30` has the same
  kind of sample table, at 68000 `0x605B28` (20-byte entries, 400 samples
  among empty rows), with samples in all four 2 MB slots, none crossing a
  boundary. The loops' 512-byte repeats after their ends are found only
  with `.31` in the first slot (18 of 24 loops) and `.32` in the second
  (25 of 30), in no other chip; the third slot has 3 loops (one repeat,
  in `.36`) and the fourth none, so `.36` and `.37` are placed by where
  their data ends: exactly at the third slot's last sample for `.36`, one
  byte after the fourth's for `.37` (`.31` 0x66 bytes before the first's,
  `.32` exactly at the second's); swapped, four more samples would be
  blank and the end of `.37` unreferenced. All four chips are 8-bit PCM
  by their statistics. The driver runs in a coin-start run (363 bytes
  from the host in 120 s; `sound-render`: 5134 key-ons, 24.8 MB of sample
  reads, all inside table entries). The role rests on the sound program's
  table and the chips' contents.
- *Confirmed (by running it; not yet by ear):* the manifest adds no gain
  (`volume_db: 0.0`). The 6 dB it had before clipped: a 1.5G-step
  coin-start run with `--audio` (the player's mix) measured about -13
  LUFS after 30 s, peaks at 0 dBFS and 3265 clipped samples. With no gain
  the same run gives -19.0 LUFS, peaks -1.4 dBFS and nothing clipped,
  inside the other games' gameplay range (-16 to -28 LUFS, median about
  -21.5; `srallyc.md`).
- *Confirmed (by measurement; the pitch complaint, 2026-11-13):* "odd
  slow downs that sound like pitch changes" in the native player are the
  live playback pacing, not the emulated sound. The emulated sound is
  fixed in emulated time (the live path feeds each host byte at its exact
  sample, so host speed can't move it): in a 70 s coin-start run (fight
  included) the 68000's timer A interrupt, the driver's tempo clock, came
  every 49 samples (the manual's `0xFF - 0xCE`) 60,361 times of 60,886,
  50 to 52 samples 24 times, and the rest were the driver's boot, before
  3 s; timer B every 504 samples likewise. None of the 1,808 key-ons use
  the pitch LFO, FM or a non-looping/reverse mode (OCT -3 to 0 only), so
  no modulation can bend a note. In the player, on a quiet machine at
  default settings, the audio step stays within 0.5% of the display's
  (1.043 on a 60 Hz display) for a minute (0 underruns). With the
  settings the author's `out/play-settings.txt` has (8x MSAA, pixel
  shading, temporal 50%, smooth motion, run-ahead 1) a fight's draw alone
  takes 9-12 ms (3 ms in attract) on the development desktop, and with about
  7 ms of emulation (the i960 interpreter, the most of any game here)
  that is the 16.7 ms a refresh gives: the player drops from "synced to
  60 Hz" (104% speed) to "paced by the clock" (100%), a 70-cent slide,
  and frames come in bursts of two and three refreshes. The rate control
  (`model2::pacing::Pace`) then bent the pitch by up to 100 cents over a
  second with the game's true speed unchanged, and a single 0.2 s hitch
  (2 per 110 s here) pulled it down by up to 40% for seconds, since the
  clock's 11 frames due against 3 run read as a slow game. Fixed in the
  player (`docs/play.md`): hitches over 0.1 s aren't counted as slowness,
  and the queue's target deepens to 150 ms while redraws are uneven. On a
  replay of the measured frame timings that cut underruns (12 to 3 in
  one trace) and the worst pitch dip (1491 to 529 cents in another);
  steady slides from the player changing mode and a game truly below
  full speed are still followed, by design. What would help most is
  cheaper frames: `make play RECOMP=1` takes the i960 interpreter out,
  and the draw settings are the other half. Not confirmed by ear.

- *Confirmed (by the game's input test, driven by `make run` scripts):*
  the test menu (hold `test`; `service` moves the cursor, a fresh `test`
  press selects) lists "INPUT TEST" with every switch of both players.
  Each of the 19 inputs, held one at a time, lit exactly its own line:
  port `0x1C00002` bit 0 coin 1, 1 coin 2, 2 test, 3 service, 4 start 1,
  5 start 2; ports `0x1C00004` and `0x1C00006` (players 1 and 2): bit 0
  punch, 1 kick, 2 guard, 4 down, 5 up, 6 right, 7 left. The manifest's
  controls match (the same layout as `fvipers`; Z guard, X punch, V kick).
  The DIP-like settings (two coins a credit, "CREDIT 1/2") are the game's
  backup RAM defaults, not DIP switches; nothing needs setting.
- *Chosen, not a finding:* on an arcade stick the buttons are guard, punch,
  kick from the left (the manifest's roles `Button(1)` to `Button(3)`), as in
  `doa`, so one stick profile fits them, `lastbrnx` and `schamp`. The project's
  owner chose this order; the cabinet's own panel is *unconfirmed*. The port
  bits above and the bezel signals `input.p1.btn1` to `btn3` (punch, kick,
  guard) do not follow it.
- *Confirmed (by running it, 2026-11-13: a coin-start run of 3.5G
  instructions, 24,160 frames):* the whole game loop with no hang, crash
  or garbage frame: rounds against Lau, Sarah, Shun and Pai (stages 1-4,
  "SET 1"/"SET 2", K.O., "REPLAY", "WINNER", "TRY NEXT STAGE"), then the
  scripted player loses to Pai: "YOU LOSE", "CONTINUE?" counting down,
  "GAME OVER", the SEGA logo, and back to attract (fighters in 3D, title,
  the ranking screens, "INSERT COIN(S)"). From a save state at the
  continue screen, two coins and start continue into round 4 again with
  "CREDIT 0/2". With four coins, start and start 2 together: two-player
  "PLAYER SELECT" (Akira against Lion, picked by the scripted buttons)
  and a versus round in which both sides' buttons act. A second player
  joining mid-game (two coins, start 2) gets the challenger's player
  select, a "CHAMPION 1 WIN"/"CHALLENGER" fight and "WINNER", then
  "TRY NEXT STAGE" and the first player's next stage. The player-select
  fighter was missing in each (the window, above; with the window
  carried over it is checked on the one-player screen only).
- *Unconfirmed (not checked against the game):* in the close "REPLAY"
  views large black shapes lie on the floor near the camera. With the
  second texture pair read (above) they are the fighters' own shadows:
  their silhouettes (limbs, a falling fighter), drawn with a shadow
  matrix that flattens each body part onto the floor (the display list's
  matrices for those objects have determinant 0), large because the
  camera is low. The flat grey areas that crossed the floor beyond the
  ring in those views were second-pair textures and are now textured.
- *Input lag, measured (`make input-lag GAME=vf2`: frame 3707 of a
  two-coin coin-start run whose punches and kicks stop at 3400; earlier
  frames of that run are K.O. and round transitions that show nothing):*
  a punch shows a frame after the first that reads it: input lag 1;
  walking right shows in the first frame: 0 (as `lastbrnx`).
  `run_ahead_max` is 1.
- *Depth buffer (2026-11-13; 21 captured coin-start frames, 1440x1080,
  `make depth-check GAME=vf2`):* 15 differ, by at most 0.028% of the
  picture (a few pixels of limb and costume layers); nothing looks
  broken either way, so no depth buffer.
- *Lighting (`make lighting-capture lighting-check GAME=vf2`, 21
  frames):* the side channel is exact on all 63,029 polygons (L2 100%,
  no mismatch, hue kept, software and GPU the same); about 54% of the
  drawn polygons are lit. Smooth shading makes the fighters rounder with
  no seams (review pictures), so the Smooth modern style turns it on.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `vf2`, and why:
Temporal at full size; smooth shading on (the fighters are rounder, the
side channel is exact); no depth buffer (nothing recorded as fixed);
smooth motion; run-ahead up to 1 (punches lag a frame, the stick none).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x10F98-0x10FA3` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls a byte at `0x500000` (`ldob`) in work RAM, branching
  back while it equals the value it had before the loop. Nothing in the
  loop writes it, so something else must (an interrupt handler,
  *unconfirmed*: the writer was not traced), and between interrupts
  every pass is the same.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 60.6%
  of its instructions through it, and the state hash is unchanged.

## Cheats

Found 2026-11-27 with `ram search` on tours, then checked by holding each
as a poke from power-on and drawing frames of the held run (save-state
marks, drawn with `run --load-state`). The table is
`crates/romset/src/games/pokes/vf2.txt`; the tour `cheats` holds all three
(`make ram-pokes GAME=vf2`). All three are work-RAM values (RAM `0x500000`
bank). The same three apply to `vf2o`, `vf2a` and `vf2b` (below).

| Poke | Address | Width, value | What |
|---|---|---|---|
| `p1-health` | `0x510b2c` | byte, `0xb0` | Player 1's health; a round starts at `0xb0` (176) |
| `p2-health` | `0x512b2c` | byte, `0xb0` | Player 2's (the CPU opponent's) health, one player slot (`0x2000`) on |
| `round-timer` | `0x500028` | word, `0x76a` | the round clock in frames, counting down |

- *Confirmed (health, P1):* a tour that chooses Akira and then leaves P1
  idle against the CPU (`coin1@1100-1104,coin1@1130-1134,start@1250-1254,
  punch@1400-1404`) shows the bar at 100%, 80%, 31% and 0% at frames
  1950, 2100, 2500 and 2900, and the search for a byte that fell through
  exactly `0xb0, 0x8b, 0x37, 0` found this one (a second copy at
  `0x515b40` is derived: poking it alone does nothing to the bar). Held
  from power-on, attract and select run as usual, the fight starts, and
  frames drawn at 2900, 3050-3650 show the bar full where it was empty
  and "REPLAY" without the poke, Akira downed and hit with the bar full,
  the round count never moved by damage. Not covered: a ring-out is a
  lost round, not a health loss, so P1 still loses to being pushed off
  the stage (seen: "RING OUT", opponent's win mark, bar still full).
- *Confirmed (health, P2):* a coin-start run (P1 attacks) with `0xb0` at
  frame 1600 and 0x31, 0x7 at 2100 and 2400 gave `0x512b2c`, the twin of
  P1's slot. Held from power-on, Lau's bar stays full while knocked down
  and through round 1, and the next opponent (Sarah) starts and stays
  full too. Poking `0x510b40`, which looked like P2's twin of P1's
  neighbour, left the bar to empty: it is not health.
- *Confirmed (timer):* the only word that fell by the frames elapsed
  (150, 400, 266: it stands still in a replay, which a frame counter
  would not) while the on-screen clock fell with it; the display reads
  about (value - 120) / 60 seconds. Held at `0x76a` it stays at 29 s
  through a whole round (frames 3050-3650) and READY shows 30.00 as
  always. Time-over was therefore not exercised.
- Only fights mean anything: the values are set every frame from power-on,
  harmlessly outside one. Untested: other characters' health scaling
  (every fight seen starts at `0xb0`), two-player mode, a later stage.

### Variants (`vf2o`, `vf2a`, `vf2b`)

The pokes are shared by the three alternative versions (the table is
matched on their ids too). They have no tours of their own, so each was
checked with the parent's inputs from a scratch tours file (the same
frame counts, no changes; not shipped).

- *Confirmed (health, P1), all three:* the idle-P1 tour above, `ram show` of
  `0x510b2c` at frames 1500, 1950, 2100, 2500, 2900, 3300: `vf2o` and
  `vf2a` read `0xb0, 0x5b, 0x5b, 0, 0x98, 0x62` (the two are identical
  here), `vf2b` `0xb0, 0x7a, 0x7a, 0, 0, 0x92`: full at the start of the
  round, falling to 0 under the CPU's hits (the hits land at other frames
  than in `vf2`: `0xb0, 0xb0, 0x8b, 0x37, 0, 0xb0`). Held from power-on it
  reads `0xb0` at every one of those frames.
- *Confirmed (health, P2), all three:* the coin-start run (P1 attacks),
  `0x512b2c` at 1600, 2100, 2400, 2800: `vf2o`/`vf2a` `0xb0, 0x31, 0x7, 0`
  (the parent's values), `vf2b` `0x9e, 0x2c, 0x2, 0xb0`; held, `0xb0` at
  every frame including 3300.
- *Confirmed (timer), all three:* `0x500028` reads `0x60c` at 1950 and
  `0x576` at 2100 in each (150 frames, as in `vf2`), falling by the frames
  elapsed; held at `0x76a` it stays at `0x769`/`0x76a` through 3300.
- *Pictures, all three:* states saved from the held runs (idle P1 at frame
  2600, coin-start at 2400, `tour run` marks drawn with `run --load-state`)
  show both bars full, Akira on the floor in the idle run, the clock at
  29" and RING OUT in the attacking run with both bars still full.
- Untested as in the parent: other characters, two-player mode, later
  stages; the three versions' round timer at time-over.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* RING OUT is one line, wider than a third, in the
middle. The player select is a page drawn in the HUD's tiles; its sides are black, not
the bright blue backdrop. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Done (`model2::sky`, `SkyLayout::Table`; `Game::sky`, and `Variant::sky` for `vf2o`, `vf2a`, `vf2b`
  with their own record tables):* wide views draw the sides of map 2 from the stage panoramas in
  ROM: the 16 slots (record `+0x10`, program ROM) give a table, whose first halfword is the rows
  and whose 8 sector pointers from `+4` give headerless sectors of 32 columns (8 sectors, 256
  columns, `first_row` 0). The 11 distinct panoramas load in all four versions. `make sky-check`
  (`GAMES="vf2 vf2o vf2a vf2b"`, a coin-start run of 12,425 frames, counted from 1,500): the map
  held a panorama in 10,232 (`vf2`), 10,564 (`vf2o`), 10,543 (`vf2a`) and 10,579 (`vf2b`) of
  10,926 frames, and the carried view columns equal the ROM's in 629,360 of 632,648 (99.5%),
  651,774 of 653,604 (99.7%), 651,053 of 652,240 (99.8%) and 652,014 of 654,534 (99.6%); the
  misses are the lightning below (not in the panorama) and camera cuts. A bolt in the view
  (the view then agrees on under 3/4 of its columns) holds the shift of the last clear frame,
  carried by the scroll, while that shift still has the most columns and at least half the
  view (`model2::sky`): in the coin-start run above, 230 frames had a bolt in the map, and 192
  of them had lost the shift before (the sides fell back to the map's own columns and showed
  the bolt again 512 pixels away); now all 230 keep it, and a 32:9 render with every frame
  drawn shows the bolt only in the 4:3 picture. 32:9 before and after (`--aspect fit --hud
  edges`, frames 4,500 and 10,500): the hard vertical seam beside the frame is gone in the
  colosseum (red clouds) and the garden stage (clouds and hills run on across both edges), with
  no repeat of the map. 4:3 pictures and state hashes are unchanged. What follows is the
  investigation that found the layout.


All of this is *confirmed by running it* unless marked; the stage numbers are the game's own
(its stage byte), looks are what a 32:9 render shows. Addresses are the parent `vf2`'s unless
the versions are named.

- *Confirmed (32:9, `--aspect fit --hud edges`, frames 1,500-27,600 of a coin-start run, which
  loses to game over and then plays the attract fights, the same engine):* the backdrop is plane
  B's scrolled tile map, **map 2** (HSCROLL[2] `0x100A004`, VSCROLL[2] `0x100A00C`, vscroll
  mode bits `0x2000`, no line scroll), not polygons; the stage scenery (towers, walls, trees,
  floor, the bridge) is 3D. A hard vertical seam sits 0-16 game pixels outside each edge of the
  4:3 frame (the window below is 512 pixels, the frame 496), and beyond it a wide view repeats
  the 512-pixel map. How much shows depends on the stage: **idx 0** (stone towers, lavender
  gradient, the mountain band low and mostly behind 3D walls) shows next to nothing; **idx 1**
  (the colosseum, red clouds) shows a visible cloud seam in the dark sky next to each edge;
  **idx 2** (stone bridge over a river) and **idx 4** (the Great Wall) show white sky or
  mountain art ending at a hard edge beside the frame and the same art again further out.
  Measured over the tracked frames below, the share of map cells beside the frame (32:9, rows
  the panorama has) that differ from what the ROM panorama puts there: idx 0 26%, idx 1 92%,
  idx 2 91%, idx 3 64%, idx 4 76%, idx 5 68%.
- *Confirmed (watching writes to map 2, reading the code):* **the sky is streamed from a plain
  panorama in ROM, like `daytona`'s, by a different routine** (its own copy loops, not
  `daytona`'s `0x1DFD0`). At a stage's load (`0x24314`) the game copies its panorama
  into a staging area in work RAM (`0x579000`, row stride `0x480`: 18 sectors of 32 columns
  side by side) and fills the map's rows below the panorama's with a repeated row; each frame a
  routine (`0x24534`) keeps the 32 column *pairs* (64 columns) from the camera's yaw onward in
  map 2: for each of the 32 pairs it compares a source pair number with the byte table at
  `0x503100` (one byte per map pair) and, when it differs, calls `0x24F3C`, which copies that
  pair (two 16-bit entries wide) from the staging area to map column pair `g & 31`, rows 0 to
  `rows - 1` (33 to 37 by stage; `first_row` is 0), entries copied unchanged (tile number and
  palette bits). The wide-view fix does not need the staging area: **staging equals the ROM
  panorama exactly** (every entry, 19,008 of 19,008 for idx 0 and 20,160 of 20,160 for idx 1, at
  each 50-frame sample of the run; the other stages were checked through the map, below).
- *Confirmed (reading the code, checked against the map):* **how the view picks the columns.**
  The game keeps the camera's 16-bit yaw (`[0x500814] + 0x26`, a view block's word) two updates
  old; with `u = (-yaw) & 0xFFFF` the sky's scroll is `HSCROLL[2] = (-(u >> 4)) & 0x1FF` and
  the 64-column window starts at source pair `u >> 8` (0-255, wrapping at 256 pairs). So screen
  x 0 is panorama pixel `(u >> 4)` (a full turn of the yaw is 4,096 pixels, the panorama is
  2,048 round, so it is seen twice) and the window runs 0 to 15 pixels before it up to 512
  pixels on: the 4:3 frame always fits inside, nothing beyond it is streamed. The vertical
  scroll is `((-((pitch - 0x2E0) >> 4)) & 0x3FF) + 0x2000 + (v << 3)` with `v` the second
  halfword of the stage's header (0-12). Map column = panorama column mod 64, as in `daytona`.
- *Confirmed (ROM):* **the panoramas.** The stage byte (`0x500064`, 0-15) selects a record
  (16 records of `0x20` bytes from `0x2502C` in the program ROM; its word at `+0x10` points to
  a panorama table in the program ROM). A table is: a halfword `rows` (32-37), a halfword
  `v`, then 18 pointers (4 bytes each) to the sectors in the main data ROM (`0x2A7...-0x2AA...`).
  **A sector has no header**: from its first byte, `rows` rows of 32 entries (2 bytes, row-major,
  64 bytes a row). A panorama is **256 columns (8 sectors) that repeat**: its 18 sectors hold the same
  256 columns twice (the yaw's two turns) and then the first 64 again (the wrap), checked on
  the content of all 12 distinct tables (period 256 columns, columns 512-575 = 0-63). 16 records, 11 distinct
  panoramas: stage 6 is one sector repeated (32 rows of a single column, a flat colour); 10 and
  11, 12-14, and 5 and 15 are the same table. Rows: 33 (stages 0, 7), 35 (1, 3, 4, 8), 36 (2, 5,
  9), 32 (6), 37 (10, 11).
- *Confirmed (by running it, `vf2o`, `vf2a`, `vf2b`):* **every version has the same panoramas**
  (the same sector addresses in the data ROM, the same 12 distinct tables); only the record
  table moves: `vf2` `0x2502C`, `vf2o` `0x22740`, `vf2a` `0x22780`, `vf2b` `0x242B8` (so the
  slot words, record `+0x10`, are `0x2503C`, `0x22750`, `0x22790`, `0x242C8` + `0x20 k`).
  In 1,576 map dumps (every 10 frames from 1,500) of each clone, the map held a whole stage
  panorama in 1,505 (`vf2o`), 1,512 (`vf2a`) and 1,500 (`vf2b`) of them (stages 0-3; the others
  are menus, loads and the lightning below) and every map column equalled a ROM column of that
  panorama's, 100%. The RAM addresses (`0x500064`, `0x503100`, `0x579000`) and routines are
  the parent's; the versions' own are *unconfirmed* (the routines move with the table, e.g.
  `vf2o` by -0x28EC).
- *Confirmed (by running it):* **predicting from the ROM matches what the game streams.**
  Parent, 27,600 frames, a map dump every 10 frames (2,243 dumps in 6 stages, idx 0, 1, 3, 2, 4,
  5 in the order the run met them): carrying the position found at one frame forward by the
  unwrapped hscroll changes, and checking the view's 62 columns tile for tile (rows from 0),
  gives **100.00% in all six stages** (idx 0 259 dumps, 1 685, 3 964, 2 121, 4 135, 5 79),
  through the 2,048-pixel period. The position is lost 94 times in the run (one in 290 frames,
  58 of them in idx 3; a camera cut or a spin the 10-frame step cannot follow); each time the
  8 positions the map's scroll allows were tried and one matched fully, so the frame is
  re-anchored and not counted. 140 dumps hold no stage's panorama at all (a loading or a
  select/result scene in the same map) and are not counted. idx 1 excludes the lightning
  block below.
- *Confirmed (by running it):* **one overlay that is not in the panorama: lightning in idx 1.**
  In the colosseum the game now and then overwrites a 16-column by 18-row block of map 2 (map
  columns 48-63, rows 8-25) with consecutive tile numbers from `0x1C00` (a bolt, drawn by the
  generic tile-block writer at `0x8FA0`, 86 frames of it in bursts such as 4,401-4,409 and
  4,889-4,915). The panorama has the sky there; 288 of the view's 2,170 cells then differ. The
  map columns still equal the ROM's everywhere else.
- *Confirmed (by running a port of `model2::sky`'s `locate` and `shift`, 8 sectors):* the
  generic locator would work as it is on this map: 11 panoramas, and of the dumps where one is
  located, a clear shift (a 3/4 majority of the view's columns, no tie) in idx 0 278 of 278,
  idx 1 690 of 714 (the 24 are bolt frames: 46 of the 62 view columns match, just under the
  3/4), idx 2 123 of 123, idx 3 1,022 of 1,022, idx 4 136 of 136, idx 5 87 of 87.
- *What `SkySpec` needed for `vf2` (now done, above).* The layout differs from
  `daytona`'s as follows, the rest (map 2, 64-column wrap, map column = panorama column mod 64,
  entries copied unchanged) fits as is:
  1. **`first_row` 0** (daytona 6) and **`sectors` 8** (the 18 pointers repeat; 8 give 256
     columns, a multiple of 64, and the true period).
  2. **The structure is in the program ROM, not the data ROM**: `read_pano` reads only the
     main data ROM (`DATA_ROM` offset). The slots (record `+0x10`, 16 of them per version)
     and the tables they point to lie below `0x100000`, so the source needs the program ROM
     too (or the bus's own read), and `Variant::sky` for each of `vf2o`, `vf2a`, `vf2b` with
     its own slot addresses (above). The sectors are in the data ROM (`0x2A7xxxx`).
  3. **A different header**: the table is `{u16 rows, u16 v, u32 sector[..] from +4}` (not
     `+8`), and **a sector has no header** (rows from its first byte; rows and a stride of 32
     come from the table, and the check `stride == 32` has nothing to read). A layout field in
     `SkySpec` (e.g. `header: Daytona | VF2`), or the two reads as closures, is needed.
  4. Rows differ per panorama (32-37): `Pano` already takes `rows` from the header, here
     from the table's first halfword, the same for every sector.
  5. The 3/4-majority `shift` tolerates everything seen except a bolt right in the view (24
     of 714 idx 1 dumps); with the bolt in view the sides fall back to the stale map, as
     before, until it fades. (Since done: the last clear shift is held through it, above.)
  6. `widen_base` needs nothing else here: map 2's vscroll mode (`0x2000`) goes through
     `map_for`, and `(h, v) == (0, 0)` does not happen (v is `0x2000+`). Rows past the
     panorama's are one repeated row, which `entry` returns `None` for and the map's own
     repeat covers.
- Colour tables (issue #3; unconfirmed on hardware): the polygon tables are a ramp from a floor
  of 63.5 (`64 + 0.2246 c l`, rows 1-27), the tile column a line from 63.4 (to 202); reModel takes the
  3D floor off by default (`--table-black off` for the tables as they are; `docs/hw/model2.md` §6.1).
- Unconfirmed: which stage idx belongs to which fighter (idx 0 was met against Lau, idx 1 against
  Sarah; idx 3 is an indoor hall where the sky is hidden, idx 5 shows only the floor in the
  frames seen); the other records' look (6 to 15 were not met in play; 6 is flat by its table);
  why the game uses the yaw two updates old (the hscroll and the streamed window use the same
  value, so they never disagree). Crops of the
  seam before the fix are kept locally only (`out/scratch/keep/`).

## Difficulty and the cabinet's use

*Confirmed (by running the game, 2026-12-27).* The test menu's DIFFICULTY does
not alone decide how hard the computer fights. The game keeps an activity index,
0 to 7, and picks the level it fights at from a table by setting and index
(level 0 has the energies of Easy, 3 those of Hardest):

| Setting | Level at index 0 to 7 |
|---|---|
| Easy | 0 0 0 0 0 0 0 0 |
| Normal | 0 0 0 0 1 1 1 1 |
| Hard | 0 0 1 1 2 2 2 2 |
| Hardest | 0 0 2 2 3 3 3 3 |

The index is saved in backup SRAM: the byte at `0x3000`, shifted right by 5. It
rises with a count of frames spent in a game state that has not been identified.
The reference records hold 0 there, so on a fresh cabinet all four settings play
the same. With that byte set to `0xFF` they play differently.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass; settings audit, 2026-12):* the game keeps **both its GAME ASSIGNMENT and its COIN ASSIGNMENT settings in the backup SRAM**, in the block at `0x3000`-`0x34FF`; the EEPROM stays blank (0 of 64 words programmed) and nothing is written to an I/O board record. A setting is written the moment the row changes (MATCH COUNT(1P), COIN CHUTE TYPE and the credits rows were tried). A start with only the SRAM image loaded showed the changed values on both pages, so `sram.bin` alone keeps them.
- *Confirmed (by running it):* other SRAM writes: one byte near `0x3001` changes every frame in attract (a counter or clock); a coin-start game of about 8500 frames also wrote blocks `0x00`, `0x800`-`0x9FF`, `0x3300` and `0x3400` (bookkeeping; the `0x800` block may be a ranking, *unconfirmed*: no game over was reached).

## Free play, and a divide by zero

- *Confirmed (by running it):* with COIN/CREDIT SETTING #26 (FREE PLAY) the game divides by zero at `0x26DC` (`divo r6,r7,r7`): its own code gives a free-play coin setting of 0 and one caller does not ask first. It happens on leaving the test menu and at every later boot. The game's arithmetic fault handler (`0x09EC`, in the table at `0x3900`) writes `IP:... arithmetic` to RAM and returns, so the game goes on; reModel enters it (`docs/hw/model2a.md`, section 10). Attract, a single-player match and the test-menu path were run on free play.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC4-15 and RAM IC45-55, 79-89 all GOOD.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/vf2.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the byte at work RAM `0x50c191` (`ge 1`; it reads 1, and for a frame now and then another non-zero value). It opens the frame after the game sets both health bytes to 176 for a round (1468 of coin-start, as the round call starts), stays open through the fight and the decided moment, where the rounds won rise (2342 of coin-start, 2770 and 4112 of the idle-P1 tour below, read every 2 frames), shuts for each replay (2438 to 2608 of coin-start), opens again from the winner screen through the next round, and shuts at the continue screen (4516 of the idle-P1 tour). It is 0 at every second frame of a 10,000-frame run with no input, the demo fight included, and in the character select, where the health bytes still hold 220. Rejected: the phase byte at `0x500030` (the gate before this one) is 9 while a fight runs and goes through `0xa`, `0xb` or `0xc` to `0xd` (decided) as a round is won, but the attract demo fight runs in phases `0xa` to `0xe` (4220 to 6590 of the attract run, with 9 for about 10 frames before it), so a phase gate wide enough for `event.round_win` would open in attract; and the credit byte at `0x5000e4` (1 from the start press to the continue screen) opens in the character select, with the 220s showing. Other phases seen: `0xf` replay, `0x11` winner, `0x15` continue, 0, 3 and 5 in attract. Fighting Vipers (`0x50c111`) and Sonic Championship (`0x50c131`) keep a byte of the same kind.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** `0x510b2c` (player 1) and `0x512b2c` (player 2, one player slot of `0x2000` on), 176 full at each round's start and 0 at a knock-out. Read against the bars in rendered frames: P2 94 at frame 1800 of coin-start with the bar about half full; P1 140 at 3500 and 53 at 4000 of an idle-P1 tour (`coin1@1100-1104,coin1@1130-1134,start@1250-1254,punch@1400-1404`, the CPU hitting P1) with the bar about 80% and 30% full.
- *Confirmed (by running it, 2026-12-22), now in the table:* **rounds won** `0x50004f` (player 1) and `0x500051` (player 2), 2 to win the default match, back to 0 for the next opponent. Coin-start: P1's goes 0 to 1 at frame 2342 (a ring-out) and reaches 2 by 3900; the picture at 3000 shows one WIN box lit on P1's side. The idle-P1 tour: P2's is 1 by 3000 and 2 by 4500; the picture at 3500 shows one WIN box lit on P2's side. `event.round_win.pN` comes from these.
- *Unconfirmed:* a per-player play gate (`game.playing.p1`/`.p2`) for a two-player match; the match length at other settings (more rounds to win would read past 2 and clamp at full); a second human player's slots (only the CPU opponent was read).
- *Confirmed, not in the table:* the round clock `0x500028`. The seconds shown are v / 64 (1698 at frame 1800 of coin-start, where the clock shows 26.53), not the (v - 120) / 60 the pokes table says.
