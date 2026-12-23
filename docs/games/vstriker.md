# `vstriker`

## What's known about `vstriker`

Virtua Striker (Sega; Rev A; the title screen says ©SEGA 1994, the boot
warning "used only in Japan"), the sixteenth game and the eighth on
Model 2B, and the earliest 2B code here. `vstriker.zip` also holds the
original revision's program and `.7/.8` chips (the names without the `a`
suffix), the clone `vstrikro`, which isn't supported.

- *Confirmed (from the code, then the memory test, which shows every
  ROM, IC 7-16, and RAM GOOD):* program `.15/.16` at `0x0` and `.13/.14`
  at `0x40000` (128 KB chips); main data **packed** from `0x2000000`:
  `.11/.12` and `.9/.10` (2 MB chips, 4 MB a pair), then the 1 MB pair
  `.7/.8` at `0x2800000`, where the program reads it (its SHARC uploads
  start at `0x2825F30`) and where the later Sega games have nothing
  (Model 2B above). Polygons `.17/.21`, `.18/.22`, packed every 4 MB:
  the game draws models from geometrizer address `0x900000` on (the
  second pair), and in 8 MB slots the stands, advertising boards, pitch
  lines and players' shadows were missing. Textures `.27/.25`; four
  sample ROMs `.32-.34`; no copro data ROMs.
- *Confirmed (from its programs, then by running it):* both SHARC
  programs are its own. The geometrizer's (2,910 words of code, 3,040
  uploaded) is an earlier version of `indy500`'s, which has 2,896 of its
  words in the same order; the copro's (2,199 words) is closest to the
  Jaleco games' (2,012 of its 2,283 uploaded words). It uploads them as
  `fvipers` does and doesn't write MSGR7, so the geometrizer checks every
  command word's tag; none failed in coin-start runs through a match
  (`docs/hw/model2b.md`, "Sega's earlier games").
- *Confirmed (from the render RAM, the raster stream and by running
  it):* the match scene was dark because its textures were blank. The
  game uploads its texels only to `0x11100000` and `0x11300000`, the upper
  half of each texture RAM bank's window, as `fvipers` and `schamp` do;
  with 2 MB banks the rasteriser read the empty lower halves. The pitch,
  for example, is a 256×256 texture at (1024, 0) in bank 0 with palette
  colour (5, 10, 0) and polygon luma 230: every texel read 0, and luma
  table 0's entry 0 is 0, so it drew black (the stands, untextured
  white). The geometrizer's luma words, the palette and the luma and
  colour tables were as the game wrote them. With `texture_ram_mirrored`
  everything draws textured and lit.
- *Confirmed (from the code):* the game builds its colour translation
  tables at boot (i960 `0x7F10`, then `0x93F0`): linear ramps, scaled,
  then rows 27-31 replaced by curves interpolated from ROM data at
  `0x282E340`. Rows 30 and 31 (colour components 30 and 31) come out 0 in
  every 3D column, from zeros in that data, so a fully saturated palette
  component draws black. That is the game's own table, and not what
  darkened the scene, which draws lit once its textures are there
  (*unconfirmed* what, if anything, uses those two rows).
- *Confirmed (by the input test, then by running it):* port `0x1C00002`
  bit 0 coin 1, 1 coin 2, 2 test, 3 service, 4 start 1, 5 start 2 (one
  coin a credit); ports `0x1C00004`/`0x1C00006` for players 1 and 2: bit
  0 switch 1, 1 switch 2, 2 switch 3, 4 down, 5 up, 6 right, 7 left. The
  input test also shows switch 3 for bit 3 (*unconfirmed* why; nothing
  else seen reads it). Which switch does what comes from the attract
  mode's how-to-play, which shows three buttons, green, cyan and magenta,
  for short pass (and the sliding tackle when defending), long pass and
  shoot (held, it charges a power bar), and from runs from save states:
  at the kick-off switch 1 passes to a team-mate and switch 2 fills the
  power bar and shoots; at a throw-in, where the on-screen key crosses
  out the third button, switch 2 does nothing while switches 1 and 3
  throw. So switch 1 is short pass, 2 shoot and 3 long pass.
- *Confirmed (by running it):* `make run GAME=vstriker INPUT=coin-start`
  boots (the warning, then the rankings), attracts (the
  stadium, players, the title and a how-to-play), coins up, takes the
  team under the cursor (Denmark) and plays a two-minute match against
  France with goals, a replay, the half-time score and loss time, with
  sound. `make sound` of that run averages -32 dBFS RMS (peak -13), so
  the manifest adds no gain; no driver version string in its sound
  program. A coin-start run of 600M instructions gives the state hash
  `a4af0c62acc656f3` recompiled and interpreted (before the 30 Hz mode below; now see `tools/expected-hashes.txt`) (the game never writes its EEPROM in it).
  `make state-check GAME=vstriker` round-trips, and `make lockstep
  GAME=vstriker RECOMP=1 INPUT=coin-start` runs 600M instructions
  identical (i960 and both SHARCs recompiled). Its geometrizer and copro
  programs each have a recompiled crate of their own (`docs/recompiler.md`).
- *Confirmed (by running it beside the SHARC, `make geo-check
  GAME=vstriker`, and the fuzzer):* the native geometrizer
  (`Program::Vstriker`, `docs/hw/geometrizer-2b.md`) gives the SHARC's
  stream and state word for word over a 5,177-frame coin-start run
  (172.7M raster words) on the interpreted and the recompiled SHARC, and
  the 600M-instruction run ends with the same state hash in native mode.
- *Speed (by running it):* that run plays at 1.8x real time
  recompiled natively (the geometrizer on its thread, slowest frame
  46.0 ms), and at 0.69x interpreted (slowest frame 137 ms). The
  geometrizer is the limit: 36 of the run's 40 s, about 1.9 billion
  SHARC instructions, against 0.34 billion for the copro. Remeasured on
  a quieter machine: 2.73x recompiled; with the native geometrizer (the
  player's default) 3.87x recompiled and 1.55x interpreted, a match
  frame's geometry 1.5 ms against 6.8 on the recompiled SHARC and 27.7
  interpreted.
- *Unconfirmed:* at boot it writes a byte 0 to `0x1400000` (i960
  `0x3B80`), which nothing reads back and the board model ignores.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* moving the player (right from
  frame 3507, left from 3907 of a coin-start run) and shooting show in the
  first frame that reads them: input lag 0.
- *Confirmed (`make temporal-check` on captured sequences, 2026-11-10):*
  two things defeat smooth motion's pairing for motion vectors. The
  players' bodies are pose models that change with the animation, and the
  ball intro (from about frame 1044 of a coin-start run) draws a trail of
  four balls, each copy a different model, that restarts every 8 frames
  (each restart is a camera cut to the cut test). The plan pairs these
  transforms across models; for in-betweens that is harmless, but frame
  N's model posed with frame N-1's transform gave wrong motion vectors on
  about 1% of 3D pixels (limbs, the front ball, up to 128 game pixels).
  Transforms paired across models now give no motion data: 1.7% of 3D
  pixels in a match, which temporal anti-aliasing draws nearer the plain
  frame (`docs/enhancements.md`). Its crowd textures also keep a still
  frame changing under temporal's jitter: 0.21 levels a frame in the
  attract sequence (frames 470-549) and 0.34 in a match (3300-3419),
  the one result over `temporal-check`'s 0.25 limit.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 10 of 21 frames differ, by at most 0.007%; the 2026-11-10
  rules brought back the edges of the shirt print of the close-up player
  (frame 5400).

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6212 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 25,234,925 polygon records, the flat luma recomputed from the side channel is the stream's for 25,234,849 (100.00%), one level off for 76 and further off for 0 (the SHARC rounds toward zero).
- no specular lighting; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 13.85% of polygons.
- no models drawn from polygon RAM; no direct data.
- the light vector changes within a frame in 4749 of 6212 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 2.018 (range 1.859-2.430); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 748,040 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `vstriker`, and why:
4x multisampling instead of temporal anti-aliasing: the players' pose
models change, so temporal draws their motion nearer the plain frame, the
crowd shimmers slightly in a still picture and `temporal-check` is over its
limit on the crowd (above, and `docs/play.md`, "Temporal anti-aliasing"). No
depth buffer (it changes at most 0.007% of the pixels) or smooth shading
(the players look a little rounder, not clearly better); smooth motion;
run-ahead 0 (input lag 0).

## Frame rate (30 Hz mode)

- *Confirmed (by running it, then from the code):* before 2026-11-18 the
  match ran twice too fast. The main loop (`0x11CC`) waits for the video
  frame bit (`0x98000C` bit 2, wait routine `0x3D18`, called through
  `0x84B0`) once per step, and the match clock (`0x10B20`) takes one off a
  counter at `0x50158C` per step and shows `ceil(counter / 30)` seconds
  (`divi 30`), so the game counts 30 steps a second. The model toggled the
  bit every vblank, so the loop stepped on every one of the 57.524 vblanks
  a second (measured in emulated frames from the counters at `0x5144BC`, one
  per step, and `0x50158C`: exactly 1 step per vblank over a 4,141-frame
  coin-start run, every frame, never an overrun; clock seconds 0.52 s
  long, a 120 s half in 62.6 s). The game's work is not what limits it: the
  i960 is busy about 46% of a vblank in a match.
- *Confirmed (the game's writes):* `vstriker` is the one 2B game of the 17
  checked that selects 30 Hz: it writes `1` to `0x98000C` (bit 0 = 30 Hz,
  `docs/hw/geometrizer.md`) and `0x4000` to the render mode register
  `0x10000000` (bit 2 clear), where `fvipers`, `dynabb97`, `schamp`,
  `doa`, `sgt24h`, `indy500`, `lastbrnx`, `von`, `zerogun`, `pltkids`,
  `rchase2`, `overrevb` write `0` and `0x4004` (the other 2 and 2A games, bar the three
  below, `0` and `0x4`). reModel ignored the write.
- *Model (unconfirmed in detail):* in 30 Hz mode the frame bit toggles, and
  the geometrizer starts a frame, only on every second vblank (the even
  ones); `Model2Bus::video_30hz`. The game's own protocol needs this (it
  hands the geometrizer one list per wait; a bit that toggled every vblank
  would have the hardware drop half of them), and with it the clock runs
  30 steps in 30 / 28.76 = 1.043 s, as designed (the 4.3% is the 57.524 Hz
  refresh, `docs/hw/peripherals.md`): a half of 3,600 steps is 7,200
  vblanks, 125 s. *Unconfirmed:* that the vblank interrupt (the game
  reads its inputs there, `0x4E0`) still comes on every vblank (kept so)
  and the even/odd phase. The game plays at 28.76 distinct pictures a
  second; the picture repeats on the odd vblanks (no new geometrizer
  frame), so smooth motion's in-betweens pair identical frames for it
  until it learns the mode (open).
- *Confirmed (2026-12-10, `vcop`, `skytargt`):* the lead was right. The
  same two writes are `vcop` and `skytargt`'s (2A), and both count
  their clocks in 30ths of a step like `vstriker` (`divi 30` on
  the stage-select countdown, `vcop` `0x5016D0`, loaded with 300 and shown
  as `counter / 30`, decremented once a step; `skytargt` has the same `divi 30` on counters at `0x524544` and `0x526F3C`, not yet followed to the screen),
  where `vcop2` (60 Hz mode, `0` written) counts 60 steps a digit. With the
  mode ignored they stepped on every vblank, 57.5 a second, so the digits
  ran twice as fast as a second; the mode is now applied on every board
  (`Model2Bus::video_30hz`) and a step takes two vblanks (`docs/games/vcop.md`,
  "Frame rate (30 Hz mode)"). `desert` (original Model 2) writes `1` as
  well, but waits on a byte its vblank handler counts, not on the frame bit
  (its state hash is the same either way); `dynamcop` writes `1` early and
  `0` at the end.
- Not measured: a real board, or a manual's game-time setting (none found
  online for this game). The 30 steps a second, the single selection of
  30 Hz and the clock's 1.043 s are the evidence.
- Hashes: `vstriker`'s changes (the game runs half as many steps); every
  other set in `tools/expected-hashes.txt` is unchanged. Save states
  keep their format (`frame_toggle`'s byte also carries the mode); a
  `vstriker` state saved before this keeps running at 60 Hz, as the mode
  was never recorded in it.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the ranking is one table with its heads, in the
middle; the logo and the copyright line, two cells under it, are not part of it and keep
their sides. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

## Wide views: the sky

- *Confirmed (by running it, 16:9, a coin-start match, the replay after a goal, issue #13):* the replay's black bars above and below the picture are not tiles: plane B's sky map shows at those rows. They are two black rectangles (a textured, black pair) of the geometrizer's window 0 (496 x 32 game pixels, at y 0 and y 352, sort key 1000, clip the whole frame), drawn over the 3D window below them. Drawn for 4:3 they end at the frame's edges, so a wide view showed the sky past them at the corners. `raster::place` now runs the side edges of such a band (axis-aligned, spanning the whole width against the top or bottom of the frame, at most a quarter of its height) out to the view's edges.

- *Confirmed (by running it, 32:9 and `--capture` tile RAM over a coin-start match, frames 600-5,522, `vstriker` and its `vstrikro` original):* the sky behind the stadium is **plane B's map 2** (tile RAM `0x4000`, 64 x 64 entries), a **static 512-pixel image**: no streaming. Its entries are written once and are the same at every capture from frame 600 to the end (a capture every 300 frames; `vstrikro` holds the same map; frame 300 and one mid-run attract frame hold another screen), hscroll of the plane is 0 throughout (the camera never moves it) and vscroll is a constant `0x48`. The art fills the map's first 32 rows (2,048 of 4,096 entries non-blank): a dark-to-pale blue gradient with a cloud bank at the right and a few small clouds at the left. The stadium, flags, pitch and players are all 3D, so the sky shows only past the ends of the stands (the top corners in a wide view when the camera looks along the pitch).
- *Confirmed (pixel check of the map):* the 512-pixel wrap is not seamless: the difference between map column 511 and column 0 is about 5 times that between neighbouring columns (the right cloud bank is cut at the edge), so a wide view's side sky shows that cloud bank cut off and repeated, a hard edge a few pixels past the 4:3 frame. Where it is visible at all (stands' ends in some camera angles) it is minor.
- *Unconfirmed:* where the map comes from (the routine that fills it was not read: nothing streams into it during play, so it is a one-off copy at match load, from the ROM's tile data). There is **no wider panorama to read**: the game itself only ever shows 496 of these 512 columns and never scrolls them, so the image is not a window onto a larger one. Daytona's `SkySpec` (map, slots, 32-column sectors, 64-column wrap) does not apply and nothing should be added to it for this game.
- Verdict: nothing is streamed and the "remember columns seen" fallback would not help (the whole image is always in the map). If the cloud bank's repeat is ever judged ugly, the only options are render-side ones (mirror the sides of the 512-px map, or fade them to the gradient's flat colour), not a ROM source.

## Wide views: bright line at the picture's left edge (issue #29)

- *Confirmed (by running it, 16:9 at 1920x1080, `remodel run` frames 1500 (the white SEGA screen) and 4500 (the title), before the fix):* output column 240, the picture's first column, was 255 white on every row while the columns after it were 247 (SEGA screen) and 25 (title, mean over the column), and the last column of the picture (1679) was the same as its neighbours. At 4:3 (1440x1080) column 0 was 247 and 25, like the rest. The 3D layer covers nothing on these screens (`REMODEL_PROBE` lists no polygon there); the base layer is white and the title is high-priority tiles over it.
- Cause: the HUD (high-priority tile) layer is placed on whole game pixels (`pad.round()`), the base layer at the exact `pad` (82.67 game pixels here), so the first third of a game pixel (output columns 240 to 241) had base and no HUD over it. It shows wherever the HUD covers the base with a different colour: on the title and on any pillarboxed 2D screen. At the right edge the HUD overshoots the base, so it is hidden. Which widths show it depends on the fraction of `pad` (the 4:3 view has `pad` 0, and 16:9 at 1080p has 82.67); 1478x1080 (`pad` 6.56) should be one of them (worked out, not run before the fix). Not a ROM or tile data matter.
- Fix: `View::hud_x` samples the HUD at `ex - (pad - pad.round())`, so a centred HUD element sits on the base exactly (software `compose`, `TileLayers::output`, the GPU's `fs` and `fs_tiles`). After: column 240 is 247 and 27 like its neighbours (1920x1080), and the same at 1478x1080 (first column 19) and 2560x1080 (first column 560).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x3D54-0x3D67` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 51.3%
  of its instructions through it, and the state hash is unchanged.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 7 `service` presses and `test` (the TEST MODE list; MEMORY TEST is seventh). Result: ROM IC6-15 and RAM IC45-55 all GOOD.

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **the settings are in the backup SRAM (`0x1D00000`), and the EEPROM stays blank** (0 words programmed). GAME SYSTEM (second row from EXIT, the list is BOOKKEEPING, GAME SYSTEM, COIN ASSIGNMENT, ...; DIFFICULTY is its fourth row) HARD and COIN ASSIGNMENT's COIN/CREDIT SETTING # 2 survived a restart that loaded only the saved SRAM. The title is in `kept.rs` (`sram.bin`): right. Confirmed here, which `docs/play.md` had as inferred.
- *Confirmed (by running it):* other SRAM writes: a 6-byte write at `0x104`-`0x188` every 16 frames from about the time the test menu is left (looks like a timer or counter block), and on coin-start two further writes at `0x104`-`0x189` near frame 7200. Not run to a game over.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"), from `crates/romset/src/games/signals/vstriker.txt`. All found by running the game in reModel's own tools (2026-12-22), default settings, the built-in coin-start (P1 loses 0-4 to the CPU's Japan) and a second credit after it; *unconfirmed* elsewhere.

- *Confirmed, in the table:* **the play gate**, three words that must all hold (a gate line of several words, `&`): the main state `0x5144b0` is 7 for a player's game (2 in attract and its demo matches), the game state `0x513c80` 3 for a match (1 team select, 2 roster, 4 TIME UP, and 3 in the demo matches too), and `0x513c84` is 0 while a match loads and 1, then 2, once it starts. The third word keeps out the 40 frames of loading (1552 to 1590) in which the clock word still holds the select screens' count (116). On coin-start the gate opens at frame 1592, the frame the clock is set to 3600, and shuts at 11186 (TIME UP); on a second credit (`coin1@14000-14004`, start from 14150) it opens at 14402 with the clock at 3600 and shuts at 23892. All three never hold at any second frame of a 30,000-frame attract run from power-on (three demo matches).
- *Confirmed, in the table:* **the match clock** `0x50158c` (32-bit) as `game.time_left`, counting down from 3600 at 2:00, 1 a game step (2 frames), the HUD showing ceil(v/30) seconds as MM:SS. Read against the HUD: 3524 at frame 2000 with 01:58, 3164 at 3000 with 01:46, 1796 at 6000 with 01:00, 559 at 9000 with 00:19, 59 at 10000 with 00:02; 0 at 10118, held through LOSS TIME to 11186, then TIME UP. Outside the gate the same word is the demo matches' clock, the team-select countdown (449 from 1278, shown 15, 14, 13 ...) and counters after TIME UP. The 3600 depends on a setting: the test menu's GAME SYSTEM page has TIME SET, 2:00 by default. Set to 2:15 (`test@1300-1330`, the service button twice and test to open GAME SYSTEM, the service button five times to TIME SET and test once; then EXIT on the page and in the menu), the clock starts at 4050 (frame 6600 of a game started after it), so the table's `0 3600` reads full for the first 15 seconds of such a match. No word holds the set time for an `over` scale: none of 16 or 32 bits holds 4050 through that match, and `0x513b60`, which holds 3600 through a default match, stays 3600 at 2:15. Shorter settings and the other TIME SET values are *unconfirmed*.
- *Confirmed, no `game.time_low`:* the last 11 seconds (frames 9500 to 10150 every 10 frames) keep the same yellow digits without flashing, then LOSS TIME; the game marks no low time.
- *Confirmed, not in the table (a 0.22.x candidate, a new name):* **score**, `0x501544` (32-bit) the right-hand (CPU) team's goals: 0 to 4 by frames 2710, 5180, 6140 and 7190, the HUD following after each goal's replay. `0x501540` is likely the left-hand team's (*unconfirmed*: P1 never scored).
- *Unconfirmed:* halves, a second match in one credit, extra time or penalties (one 3600 period was seen).
