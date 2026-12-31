# `dynabb97`

## What's known about `dynabb97`

Eleventh game and the third on Model 2B, the first of Sega's own there:
Dynamite Baseball '97, a two-player baseball cabinet with a bat lever.

- *Confirmed (ROM, then the memory test):* program `epr-19833a.15/.16`
  then `.13/.14`; main data `.11/.12` at `0x2000000`, `.9/.10` at
  `0x2800000`, and a second bank `.7/.8` and `.5/.6` at `0x6000000`, as
  in `hotd`. The test menu's MEMORY TEST shows every ROM (IC 5-16) and
  RAM GOOD in that layout. Polygons `.17/.21` then `.18/.22` and
  textures `.27/.25` draw correctly. Four sample ROMs (`.32-.35`), no copro
  data, no music board. The boot warning says "used only in Japan"; the
  title screen says ©SEGA 1997.
- *Confirmed (by running it):* the board model runs it unchanged: the
  i960 uploads both SHARC programs as the Jaleco games do, the geometrizer
  code is theirs and the copro program is Sega's own (Model 2B above). No
  protection device: nothing is read outside the known map. Boot writes
  zeros once over `0x600000-0x62FFFF`, which reModel doesn't map and the
  game never reads back (*unconfirmed* what is there).
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bit 0 coin 1, 1 coin 2, 2 test, 3 service, 4 start 1, 5
  start 2 (one coin a credit); port `0x1C00004` player 1 and `0x1C00006`
  player 2, each bit 0 SW #1, 1 SW #2, 4 down, 5 up, 6 right, 7 left.
  SW #1 confirms the team and the starting pitcher. BAT VOLUME is analog
  channel 0 (player 1) and 1 (player 2): the input test shows 0 for
  `0x50` and below, `0xFF` from about `0xC0`, `0x6D` at `0x80`. Pulling
  the bat to `0xC0` and letting it back to `0x50` swings; holding it
  doesn't. *Unconfirmed:* that the lever rests at the low end (inferred
  from that), and what SW #2 does.
- *Confirmed (by running it):* `make run GAME=dynabb97 INPUT=coin-start`
  attracts, coins up, goes through team and pitcher select and plays
  innings (batting with strikes, balls and outs, then pitching and
  fielding). `make sound` of the run averages -34 dBFS RMS (peak -13),
  between `hotd`'s and `skisuprg`'s (same driver, CRX_drv 3.2.8), so the
  manifest adds no gain. `make state-check GAME=dynabb97` round-trips,
  `make lockstep GAME=dynabb97 RECOMP=1` runs 300M instructions of a
  coin-start run identical (i960 and both SHARCs recompiled), and a
  coin-start run of 600M instructions gives the same state hash
  (`69e50b78363de101`, with an `eeprom.bin` from an earlier run)
  recompiled and interpreted.
- *Speed (by running it):* that run plays at 2.74x real time recompiled
  natively with the SHARC block compiler (1.86x before it, when the
  geometrizer SHARC was the limit), and at about real time interpreted
  (slowest frame 32 ms).
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* it depends on the moment:
  pulling the bat (frame 3507 of a coin-start run) shows a frame later
  (input lag 1), from 3700 six; the stick up or left from 3507 two, right
  from 4507 six. Button 1 from 3507 showed nothing for 16 frames. The
  least, 1, is the manifest's.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* 13 of 21 frames differ, by up to 0.4%. The 2026-11-10 rules
  helped: slivers of polygons that showed through clothes and hands are
  gone. Wrong with it on: in the close-up of a batter the black
  undershirt's collar shows through the jersey (the jersey is 2.9% of 1/z
  behind it there; the two are sorted 0.4% apart but fall in different
  groups). Can't tell: home plate is whole with it on and clipped by the
  dirt drawn after it with it off (0.9%).

## The read of `0x15F2500` (2026-12-31)

The only thing the game reads that nothing on our bus answers, apart from
board probes. reModel gives 0.

- *Confirmed (from the program):* the handler at `0x2E5D8` (case 4 of the
  dispatch at `0x2E500` on the word at `0x510884`, called for a side no
  player controls) takes a player index from the halfword at `0x511286`
  and reads a 256-byte record of the table at `0x5F2600`. The index is
  reset to `0xFFFF` at `0x42490` and picked at `0x41728`; the handler
  does not test for `0xFFFF`, so it reads `0x5F2600 + 0xFFFF00` =
  `0x15F2500`. If bit 14 of that word is clear it calls `0x2E390`, which
  also loads `+0x34` and `+0x38` and discards them, then, only if the
  byte at `0x5F4067` is 0 to 15, writes a stick direction (the bits of
  `up`, `down`, `left`, `right`) into the computer side's input byte at
  `0x5B9560` + 24 x (2 or 3).
- *Confirmed (by running it):* a 30,000-frame game reads it about 2,600
  times, and `0x5F4067` was never below 31 there, so no stick byte was
  written. Answering `0xFFFFFFFF` instead skips the call: the run then
  drifts from about frame 5,500 (state, picture and sound commands),
  which by the code is the call's cycles and nothing it stores. Answering
  with work RAM at `0x5F2500` (a 24-bit wrap) reads 0 every time.
- *Unconfirmed:* what the hardware's bus returns, what phase 4 of
  `0x510884` is in a game, and whether `0x5F4067` can be 0 to 15 when it
  is read. Nothing in the code shows what its authors saw. No change: 0
  stays.

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6191 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 10,713,176 polygon records, the flat luma recomputed from the side channel is the stream's for 10,713,135 (100.00%), one level off for 41 and further off for 0 (the SHARC rounds toward zero).
- no specular lighting; normals computed from the vertices in 1.78% of blocks; zero (unlit) normals on 11.54% of polygons.
- models drawn from polygon RAM in 9,086 blocks (145,094 polygons, 1.78% of blocks); no direct data.
- the light vector changes within a frame in 1244 of 6191 frames (up to 3 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 4.032 (range 0.414-12.097); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 510,023 blocks, differ on 0.
- Smooth shading: the players' colour translation tables hold coloured entries in the dark columns (0-11) below a grey ramp, so most lit polygons (over 90% in the 21 captured frames) are shaded only within the levels of their own hue (docs/hw/geometrizer.md, "Colour tables are not always brightness ramps"); before that refinement 2,234 of 3,758 lit polygons were left flat.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `dynabb97`, and why:
Temporal at full size; no depth buffer (the batter's undershirt collar
shows through the jersey, above) and no smooth shading (over 90% of the lit
polygons are shaded only within their own levels, below); smooth motion;
run-ahead 1.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the team select is one table of logos with the
text scrolling under it, in the middle. (`--aspect 21:9 --hud edges`; `docs/play.md` has
the rules.)

*Confirmed (every frame of the same runs, at 16:9, 21:9 and 32:9):* the text under
the team select scrolls through zero once a second (1319, 1383, 1447 and 1639 of a
coin-start run), and the sides stay as they are in that frame.

## Wide views: the sky

- *Confirmed (by running it, 32:9 and `--capture` tile RAM over a coin-start game to frame 6,902):* the night sky behind the dome is **plane B's map 2** (tile RAM `0x4000`, 64 x 64 entries, all 4,096 non-blank, 94 distinct tiles): a flat navy field with a scatter of stars and one moon. It is **static**: the map is the same at every capture from frame 1,800 on (earlier captures hold the menus' screens), and the game only moves its scroll registers: hscroll takes values across the whole 0-511 range as the camera turns (for example `0x1ce` batting, `0x16` and `0x29` in the field) and vscroll stays between `0x3a` and `0x48` in play. The dome, stands, billboards, players and field are all 3D; the sky shows past the dome's edge, and in the field views it fills the top of the screen.
- *Confirmed (pixel check):* the map **wraps seamlessly**: column 511 equals column 0 pixel for pixel (difference 0, against 50-170 between neighbours), so the art was drawn to repeat at 512 pixels. A wide view's side sky therefore shows no seam; what repeats is the moon, once every 512 pixels (the 4:3 frame shows it once). A 32:9 view (about 1,365 game pixels) shows it two or three times where the sky is visible.
- *Unconfirmed:* what loads the map (the routine was not read). There is no wider panorama to read, no streaming, no second image: nothing in the game is bigger than this 512-px map, and the repeat is the game's own design for any scroll value. `SkySpec` does not apply; the per-run "remember columns" fallback would not help. Nothing is wrong here beyond the repeated moon, which only a render-side choice (blank the sides' moon) could change.
- `dynabb97` has no clones in the manifest.

## Idle loop

- *Confirmed (from the code):* the main program waits for the next frame
  at `0x82B18-0x82B2F`, a poll of the video status's frame bit
  (`ld 0x98000c`) like the other games', but each pass also calls
  `0x64C60` (which returns at once while the word at `0x5D4C08` is 0) and
  counts passes in `r5`, a local register. The call saves the caller's
  locals, the count among them, to its stack frame in work RAM, so every
  pass writes memory with a new value and none is the fixed point the
  idle skip needs (`docs/idle-skip.md`). The game is left without an
  idle loop: it runs every pass.

## Link play (survey)

- *Confirmed (by running it):* the GAME ASSIGNMENTS page (GAME DIFFICULTY, ADVERTISE SOUND, CABINET TYPE (VS), FAVORITE,
  INNINGS) has no link setting and a coin-start run never touches `0x1A10000`-`0x1A14002`: no link play. See `docs/hw/link-board.md` section 14.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* hold `test@1300-1330` in attract (the cursor starts on EXIT), then 1 `service` presses and `test`. Result: ROM IC5-16 and RAM IC14-19, 27-30, 58-98, 150 all GOOD.

## Settings persistence

Observed with `remodel run` and a scripted test-menu pass from a blank EEPROM (issue #19 audit, 2026-12-10), with temporary instrumentation that was reverted: the test menu is opened with `test@1300-1330` (the cursor starts on EXIT; the service button moves down and wraps), a setting is changed with a test press, the page and the menu left through EXIT; then a second run started from only what the player keeps for the title (`romset::Kept`) and the page was read back.

- *Confirmed (by running it):* **the settings are in the EEPROM** (32 words programmed at first boot; no change of the SRAM follows a setting). GAME ASSIGNMENTS (seventh row from EXIT) GAME DIFFICULTY HARD and COIN ASSIGNMENTS' (eighth) COIN CHUTE TYPE INDIVIDUAL survived a restart from the saved EEPROM alone. The title is not in `kept.rs`, so the player keeps `eeprom.bin` only: right.
- *Confirmed (by running it):* other SRAM writes: a counter byte at `0x38` that changes every frame, with a record rewritten once a second (`0x10`-`0x2c5`, about 7 bytes changed each time) that looks like a running clock or bookkeeping; in a game on coin-start, a further write at `0x10`-`0x2c6`. Nothing that looks like a setting. The player does not keep this SRAM. Not run to a game over.

## Surround signals

What the bezel surround reads while the game runs (`docs/bezels-reference.md`, "Surround layers"); the data is `crates/romset/src/games/signals/dynabb97.txt`. All found by running the game in reModel's own tools, on one course or stage with default settings; *unconfirmed* on the others and in a linked game.

- *Confirmed (by running it, 2026-12-22), now in the table:* the play gate is the game's mode byte at work RAM `0x5d4c58`, `eq 5`. Read every 2 frames: it is 0 at every frame of a 13,000-frame run with no input, both attract demo games included (about 1232 to 3654 and 7230 to 9652). On coin-start (the tour `coin1@1100-1104,start@1250-1254,sw1@1300-99999/60,bat=0xc0@2300-99999/40`) it is 4 from the start press (1256) through the team, starting-pitcher (TIME counter, 1500) and line-up (1640 to 1720) screens, 5 from 1724, the cut from the line-up screen to the black frame before the stadium and the starting pitcher's card (1760 to 1800), through the innings, and 7 at 19792, as the game ends (the 0-10 scoreboard at 19700, "1P GIANTS LOSE" at 19800), then 8, 9 (game over at 20000) and 9 through the attract demo games that follow (to frame 29000). A second credit (`coin1@22000-22004,start@22150-22154` after the first game) goes 0, 4 and 5 again at 22604. A second player joining mid-game (`coin1@3000-3004,start2@3100-3104`) takes it back to 4 for the select screens (3162 to 3512: team, starting pitcher, line-up) and 5 for the two-player game from 3514. There are no levels in the table, so nothing can be stale when it opens. Rejected: the bytes `0x5d4c6c` (1 for one frame at 1722, then from 1770, staying 1 through the second player's select screens) and `0x510df6` (from 1768, but shut only at 20612, after the title and the licence screen).
- *Why nothing else is there:* baseball has no health and no lives, and no play clock is on screen while a game is played (the TIME counters are on the select and line-up screens only). The score, the inning and the outs would need names the surround does not have (candidates for 0.22.x); they were seen on screen (the inning and the runs at the top, the SBO count) but their addresses were not searched.
- *Unconfirmed:* the gate's values at other settings (INNINGS on the GAME ASSIGNMENTS page) and at a game won; only one game, lost 0-10, was run to the end.
