# `lastbrnx`

## What's known about `lastbrnx`

Last Bronx (Sega; Export, Rev A; the title screen says ©SEGA 1996), the
seventeenth game and the ninth on Model 2B. `lastbrnx.zip` also holds the
program pairs of its Japanese and US revisions (`lastbrnxj`, `lastbrnxu`),
which aren't supported as sets of their own.

- *Confirmed (by running each pair; the names are the catalogue's):* the
  Export revision's program is `epr-19061a/19062a`; `epr-19046a/19047a`
  (Japan) shows its boot warning in Japanese ("このゲームはフィクションです",
  "this game is fiction", and a caution about weapons), the other two in
  English ("INSERT COIN(S)", "WAITING FOR A CHALLENGER"). The three
  differ in program only: every other chip is shared, so the manifest
  lists the Export pair.
- *Confirmed (from the code, then by running it):* program `.15/.16`
  (512 KB chips) at `0x0`; main data `.11/.12` at `0x2000000` and `.9/.10`
  at `0x2800000` (4 MB chips, 8 MB a pair); the character-pattern loader
  reads a table of (offset, tile) pairs at `0x2A00000` and the patterns
  after it; polygons `.17/.21` and textures `.27/.25` (2 MB chips); sound
  program `.31`, samples `.32` and `.34` (there is no `.33`). There is no
  `.7/.8` pair and no copro data ROM: **both SHARC programs are in the
  program ROM**, the geometrizer's (3,442 words) at `0x1B10` and the copro's
  (6,566 words) at `0x99F8`, uploaded by the code at `0x6BC8` and `0x98D0`
  (`docs/hw/model2b.md`, "Last Bronx"). Its textures go to the lower
  halves of the texture RAM banks (`0x11000000`, `0x11200000`), as
  `indy500`'s: the banks stay 2 MB. (The memory test wasn't run.)
- *Confirmed (by running it):* four things stopped it, none of them a
  ROM layout, and each was found from the game's own code
  (`docs/hw/model2b.md`):
  - its copro upload sets II6 = 0 (the geometrizer's sets `0x20000`):
    the host DMA's index is decoded by its low 17 bits, and the SHARC
    core now takes an index below `0x20000` as `0x20000 +` it; before,
    the program went nowhere and the copro faulted at its vector;
  - its interrupt dispatcher loads `0xE80000` and `0xE80004` as a pair
    (`ldl`) and services the bits of the second word, so that word holds
    the pending requests, not the enable mask reModel returned: the vblank
    handler ran 100 times a frame, never returned, and the program never
    got past its start (a black screen, 3,115 distinct instructions run in
    600M);
  - the copro program sets the secondary register file (`BIT SET MODE1
    0x400`) and uses the old R0 and R7 in the next instruction: a MODE1
    write takes effect a cycle late on the chip (UM §E.2.1), which the core
    now models (`docs/hw/adsp2106x.md`); without it the copro read random
    external addresses (703 distinct ones in 300M instructions, none now);
  - its life gauges drew empty: the gauge routine writes the fill
    patterns at `0x1181000` and the map draws them from tile `0x80`
    (`0x1081000`): tile RAM is 1 MB, repeating through its 2 MB window
    (`docs/hw/tilemap.md`).
  The 16 other games' 600M coin-start state hashes are unchanged by
  all of these (checked by running each: `topskatr` `400275251269648e`,
  `overrevb` `ee2bcd89e419e428`, `doa` `78f308b4da95cefb`, `vstriker`
  `a4af0c62acc656f3` and the other twelve, each the value its section or
  `docs/hw/geometrizer*.md` gives).
- *Confirmed (from its programs, then by running it):* the geometrizer
  program is the shared one (the one `overrevb`, `schamp` and the others
  upload) with three commands of its own, fn 0x1A-0x1C: a ring of 16-bit
  texture points it flushes into the rasteriser's texture point RAM at
  the end of every frame's list (`docs/hw/geometrizer-2b.md`, "Last
  Bronx's program"). It uploads like `fvipers` (SYSCON and WAIT first,
  C6 the length) and doesn't write MSGR7, so it checks every command
  word's tag; none failed. The copro program (6,566 words) is its own and
  the heaviest of the 2B copros: 425M instructions in a 600M run
  against the geometrizer's 1,618M (`vstriker`'s: 340M and 1,900M).
- *Confirmed (by running it beside the SHARC, `make geo-check
  GAME=lastbrnx`, and the fuzzer):* the native geometrizer
  (`Program::Lastbrnx`) gives the SHARC's stream and state word for word
  over a 4,101-frame coin-start run (108.7M raster words), and over 4,300
  frames of 5 fuzzer seeds; **fn 0x1B**, which transforms a polygon into
  the ring and continues into object drawing, is not implemented (the
  native geometrizer stops at it as at fn 0x1D), because no run of the
  game sends it. *Unconfirmed:* what the texture-point commands are for
  (dynamic texture coordinates for an effect, perhaps); the ring is empty
  in every frame seen, so they change state and emit nothing.
- *Confirmed (by the input test, then by running it):* the same ports as
  `fvipers`: `0x1C00002` bit 0 coin 1, 1 coin 2, 2 test, 3 service, 4
  start 1, 5 start 2 (one coin a credit); ports `0x1C00004` and
  `0x1C00006` for the players: bit 0 punch, 1 kick, 2 guard, 4 down, 5
  up, 6 right, 7 left. The input test showed player 1's up, left, punch,
  kick and guard, player 2's punch, down and right, coin 1, start 1 and
  test; *unconfirmed:* coin 2, start 2, service and player 2's other
  bits (assumed from the layout).
- *Chosen, not a finding:* on an arcade stick the buttons are guard, punch,
  kick from the left (the manifest's roles `Button(1)` to `Button(3)`), as in
  `doa`, so one stick profile fits all five fighting games (`docs/play.md`,
  "The picture"). The project's owner chose this order; the cabinet's own
  panel is *unconfirmed*. The port bits above and the bezel signals
  `input.p1.btn1` to `btn3` (punch, kick, guard) do not follow it.
- *Confirmed (by running it):* `make run GAME=lastbrnx INPUT=coin-start`
  boots (the warning, the SEGA logo, "INSERT COIN(S)"), attracts (a fight
  demo in Cross Street with the title), coins up, takes the first fighter
  (Yusaku) and fights Tommy through round 1 (the "FIGHT" call, weapons,
  the life gauges filling, a K.O.) with sound. The audio of that run
  (`--audio`) averages -32.7 dBFS RMS (peak -13), like the games at 0
  dB, so the manifest adds no gain; the sound program's own string reads
  "CRX_drv Ver3.1.1". A coin-start
  run of 600M instructions gives the state hash `c3ec82727bacd608`
  (`38e1f20d016dd508` before the timers' counts were read a word higher,
  2026-11-13, `docs/hw/peripherals.md`; the first
  run, which creates the EEPROM, gives `700e5666e46dd508`). `make state-check
  GAME=lastbrnx` round-trips (state hash and audio), and `make lockstep GAME=lastbrnx RECOMP=1
  INPUT=coin-start` runs 600M instructions identical (i960 and both SHARCs recompiled). Its i960 program and both SHARC programs have crates of their own (`docs/recompiler.md`), and the recompiled run, with or without the native geometrizer, gives the same hash.
- *Speed (by running it):* that run plays at 2.88x real time recompiled natively (the
  geometrizer on its thread, slowest frame 10.0 ms), 3.34x with the native
  geometrizer, and at 0.77x interpreted (slowest frame 53 ms; 1.51x with
  the native geometrizer). The native geometrizer takes 1.20 ms a frame
  (worst 4.5) against the SHARC's 21.4 ms interpreted (worst 37.8) and
  5.5 ms recompiled (worst 10.1; `make geo-check`, also identical on the
  recompiled SHARC). The geometrizer is the limit, as on the other 2B
  games, but the copro is no light load.
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* walking right (frame 3507 of a run whose punches and
  kicks stop at 3400) shows in the first frame that reads it (input lag
  0), a punch a frame later (1, also from 3907).
- *Unconfirmed:* the clones aren't supported: their program pairs run on
  the same data, but the manifest lists the Export pair. Which of the two
  halves of a gauge is which player's, and the details of the survival
  mode, haven't been looked at.
- *Confirmed (by running it: `make temporal-check` on frames 3300-3599 of
  a run with coin, start and punches and kicks to 3400, and the
  geometrizer's polygon RAM accesses counted, 2026-11-11):* part of each
  fighter is a model in **polygon RAM that the list rewrites every
  frame**. Every frame's list writes 2,707 words of polygon RAM (fn
  0x05, addresses `0x0`-`0x24EF`), each once and before any object reads
  it; about 70 of the frame's ~190 object blocks draw models from there
  (`0x0`-`0x588` and `0x2000`-`0x23C7`, small models of 1 to 7
  polygons), several under one transform shared with others (the same
  matrix words), and their vertices move from frame to frame under it.
  On screen they are pieces at the fighters' joints (shoulders, upper
  arms, Tommy's sleeves: frame 3393 drawn with only those blocks marked
  as having no motion data). That is why smooth motion's motion data
  missed there (`docs/hw/geometrizer.md`, "Motion vectors"): frame N's
  model posed with frame N-1's transform. Every one of the 144,753 words
  that disagreed (in 15,137 blocks the plan called valid, 96.93%
  agreement) was in such a block; the 4.46M words of models in ROM all
  agreed. Off by 0.35 native pixels at the median, 4.9 at p90 and up to
  27 (frames 3391-3395, a kick). The motion replay now reads polygon RAM
  as frame N-1 left it: 100.00%, no block lost.
  *Unconfirmed:* what the game computes for those vertices (skinning
  between the limbs' transforms, presumably), and which range is which
  fighter's.

## Character select: the fighter's window

*Confirmed (by running it, `coin-start` frames about 1270-1290):* a green block
(a ramp, pens 4-8 of one tile) of plane B (priority bit set) covers the lower-left wallpaper and logo of
the character select, and the selected fighter's 3D model is drawn in the same
area (the 3D layer alone has him there). *Reported by the project's owner from
the real game's picture:* the fighter is visible in front of the wallpaper, with no
green block. reModel draws it so since the plane A / plane B rule of
docs/hw/tilemap.md section 3 (A's low-priority pixel hides B's high-priority one;
the 3D layer then shows over A). *Inferred, not confirmed:* the wallpaper around
him; the block's purpose in the game (unknown).

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the TIMEATTACK RANKING is one table of two
halves, in the middle; the player select is a page. (`--aspect 21:9 --hud edges`;
`docs/play.md` has the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the SEGA logo is
a card on the HUD plane, mostly in frames without 3D, with black sides. In a few (145 of
attract) three polygons are drawn behind it; the sides stay black.

## Wide views: the sky

- *Done (`model2::sky`, `SkyLayout::Ram`; `lastbrnxj` and `lastbrnxu` too, at the same address):* the
  sides are drawn from the stage's whole panorama in work RAM, read with each frame's tile RAM and used
  where it matches the map (`docs/games/daytona.md`, "Wide views: the sky seam", has the method).
- *Corrected:* this section said that no hard seam shows beside the frame. It does: at 32:9 the day
  stage's clouds were cut at both edges of the 4:3 frame.
- *Confirmed (by watching the writes and comparing RAM and maps):* the panorama is at `0x56DDC0`, 256
  columns of 8 pixels (2,048 pixels round) by 128 rows, column by column (`0x100` bytes a column), tile
  bases added. The routine at `0x44DE0` copies columns of it into map 2 (rows 0-63) and map 3 (rows
  64-127), which plane B shows as a top/bottom split. All 64 map columns were found in it in every dump
  compared, in all three versions.
- *Confirmed (by running it, 32:9):* found in 4,603 of 4,713 frames of a coin-start run (from 1,500);
  all 285,076 view columns checked equal the map's. 4:3 pictures and state hashes are unchanged.
- *Confirmed (by forcing the stage word `0x57DEC0`, 0 to 8, and by eye at 32:9):* Dark Rooftop, Radical
  Parking Lot, Cross Street, Lust Subway, Naked Airport, Nightmare Island, Tears Bridge, Moonlight Garden
  and Brilliant Room draw without a join (the subway's and the room's panorama is blank). The characters
  of the whole panorama are in tile RAM from the first frame it is found, and stay through the stage. The
  attract and a two-player match are whole too. *Not seen:* the ending.
- *Confirmed (every frame of a round's end, 3,262-3,281):* the game writes the panorama again there, over
  four frames, while the last picture stands. The one before is used until the RAM has stood still for a
  frame (`SkySource::hold`); without that the sides fell back to the repeat for two frames.
- The day sky repeats after 128 columns; that is the game's own picture.
- Saved captures (`--capture`) hold no work RAM: drawn from one, the sides repeat the map.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6173 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 19,573,461 polygon records, the flat luma recomputed from the side channel is the stream's for 19,573,415 (100.00%), one level off for 46 and further off for 0 (the SHARC rounds toward zero).
- specular on in 99.51% of object blocks, 90.64% of polygons lit with a specular term; normals computed from the vertices in 64.15% of blocks; zero (unlit) normals on 9.29% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): lighting entries have a specular control on almost every polygon (the 90.64% above) but a zero scale, so the term adds nothing: 14 of 33,176 textured polygons shown have a non-zero scale (64, squared twice), and they brighten no pixel by 4 levels (35 pixels by one, smooth-shaded).
- models drawn from polygon RAM in 356,492 blocks (1,209,732 polygons, 37.07% of blocks); 4,699 blocks of direct data (0.49%).
- the light vector changes within a frame in 186 of 6173 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 1.017 (range 1.002-4.303); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 961,794 blocks, differ on 0 (3 before the list first set the focal lengths).
- Smooth shading: about 58% of the lit polygons in the 21 captured frames are shaded only within the levels of their own hue (the colour tables change hue at some levels).
- Over a third of its object blocks draw models from polygon RAM (the
  fighters' joint pieces the list rewrites every frame): smooth shading
  derives everything per frame from the frame's own polygons and keeps no
  per-model data.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `lastbrnx`, and why:
Temporal at full size; smooth shading on (the fighters are clearly better
in the review pictures; about 58% of the lit polygons are shaded only within
their hue, below); no depth buffer (nothing recorded as fixed); smooth
motion; run-ahead 0: the stick has no lag, so the menu's 1 (for the
punches) is left to the player.

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0x73F4-0x7407` (the
  manifest's `idle_loops`; found as the hottest code of a coin-start
  run). It polls the video status register for vblank: `ld 0x98000c`,
  its frame bit (bit 2) compared with the one it read before the loop,
  branching back while they are equal, and `g0` added to on every pass (a
  count of passes nothing in the loop reads). It leaves the loop on the
  first read after vblank toggles the bit.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 74.4%
  of its instructions through it, and the state hash is unchanged.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* the operator settings are in the **EEPROM only**. GAME ASSIGNMENTS (seventh row from EXIT; GAME DIFFICULTY and ADVERTISE SOUND changed) and COIN ASSIGNMENTS (eighth; CREDIT TO START changed) were both back after a restart from `eeprom.bin` alone, with no SRAM and no I/O store. The SRAM at `0x1D00000` did not change when a setting did.
- *Confirmed (by running it):* the SRAM is written outside the test menu: two bytes at about `0x68` and `0x38C` change every 57 frames or so in attract (a counter or clock), and a few dozen more bytes, in several blocks of the 16 KB, change during a `coin-start` game (bookkeeping or records). The player does not keep it for this title. *Unconfirmed:* what the SRAM bytes that change in play hold (not dumped), and whether a game over was reached in the 8,200-frame `coin-start` run.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC9-16 and RAM IC14-IC89 all GOOD.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/lastbrnx.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the round number at work RAM `0x56bc04` (`ge 1`) while the credit bits at `0x56cd10` are set (`ne 0`, two words joined by `&`). The round number: 0 in attract (every 20th frame of an 8,000-frame run with no input, demo fights included) and in the first character select, 1 from the round call (frame 1460 of coin-start), 2 and 3 for the later rounds, 1 again at the next stage, and 0 again after game over (frame 6700 of the idle-P1 tour below; the game-over screen before it still has the gate open, with P1's health at 0). It never drops to 0 between rounds, so a round's end, where the rounds won rise, is always inside it. As the round number rises the game refills both health words from 4 to 176 over frames 1464 to 1500 (the bars filling on screen), so the attract demo's leftover health shows for 2 frames (1460, 1462) at most. Two other candidates were rejected alone. The credit bits at `0x56cd10` (1 player 1, 2 player 2, 3 both; 0 in attract and from game over at 6364) open at the start press (frame 1250), so the whole character select would show the demo's leftover health (117 and 100), and so would a challenger's select. The phase byte at `0x532908` (8 while a fight runs, then 9, `0xa`, `0xc`, `0xe` after a round is decided, 2 and 4 in the select and the round call) runs the same 8 to `0x12` cycle in the attract demo, so it is no gate. With a gate line of several words, the credit bits join the round number instead: they clear at game over 300 frames before it (frame 6364 against 6664 of the idle-P1 tour; 6544 against 6844 of a P2-only start, `coin1@1100-1104,start2@1250-1254,punch2@1400-1404`), so the gate now shuts on the game-over screen, and they never clear while a game runs (every second frame of the coin-start, two-player and P2-only runs). Through a continue (`coin1@6000-6004` and start presses from 6050 on the idle-P1 tour) they stay set, and the continue screen keeps the gate open with the lost player's health at 0 until the game refills it (6202), as before. The phase byte joins nothing: the round number already marks the fights.
- *Confirmed (by running it, 2026-12-22), now in the table:* **health** `0x56db74` (player 1) and `0x56db90` (player 2, `0x1c` on), 16-bit words, 176 full at each round's start and 0 at a knock-out: the words the life gauges draw from. Read against the bars in rendered frames: P2 50 at frame 2600 of coin-start with the bar about 29% full (28% by the word), 163 at 1700; P1 127 at 4200 of coin-start with it about 72% full; and on an idle-P1 tour (`coin1@1100-1104,start@1250-1254,punch@1400-1404`, the CPU hitting P1) P1 91 at 2300 with the bar about half full and 15 at 2900 with a sliver left.
- *Confirmed (by running it, 2026-12-22), now in the table:* **rounds won** `0x56bc18` (player 1) and `0x56bc1c` (player 2), 2 to win the default match, back to 0 for the next opponent. Coin-start: P1's goes 0 to 1 at frame 2666, as the phase byte goes 8 to 9 (P2's health 0 in the same frames), and 1 to 2 at about 4350; 0 again at stage 2 (5100). The pictures at 3000 and 4200 show one WIN box lit on P1's side (the box lights a little after the count: at 2800, in the knock-out replay, it is still dark). The idle-P1 tour: P2's goes 0 to 1 at 3236 and to 2 by 5160; the pictures at 3300, 4000 and 5000 show one WIN box lit on P2's side, 5800 two. All three bytes stay 0 through the attract run. `event.round_win.pN` comes from these.
- *Unconfirmed:* the match length at other settings (more rounds to win would read past 2 and clamp at full); the survival mode ("P+K+G START SURVIVAL MODE"), not played; a draw or time-out round.
- *Confirmed, not in the table:* the per-player gates. The credit bits of `0x56cd10` would give them (player 1 `ne 0 ne 2`, player 2 `ge 2`), but a player's levels are hidden while that player's own gate is shut, and in a one-credit game the other side is the CPU: its health, rounds won and `event.round_win` would vanish. So the table has the one shared gate. Beside each health word: `0x56db70`/`0x56db8c` the same health scaled to 144 (the gauge's width), and `0x56db7c`/`0x56db98` a copy that follows it down a little later (the gauge's red drain); `0x56bc08` the round clock in frames (1800 at 30 seconds), `0x56bc00` the stage. `0x56b9c0` is 1 only while player 1 has a credit in (0 in the player-2 game).
