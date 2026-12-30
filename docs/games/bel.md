# `bel`

## What's known about `bel`

Behind Enemy Lines, a two-player game on 2C by EPL Productions for Sega:
each player works a gun mounted on a vehicle that drives itself through
the mission. The title screen says ©1996, 1997 SEGA / REAL 3D (the dat
says 1998). The sound program is EPL's (`docs/hw/sound.md` §7).

- *Confirmed (from the code, then the memory test):* program `.15/.16` at
  `0x0` and `.13/.14` at `0x40000` (128 KB chips; the code's pointers run
  straight on); main data `.11/.12`, `.9/.10`, `.7/.8`, `.5/.6` packed at
  `0x2000000`, `0x2400000`, `0x2800000` and `0x2C00000` (tilemaps at
  `0x28xxxxx` and a pointer table at `0x2C00000` show it). With 8 MB slots
  boot read garbage tilemap sizes and copied 13 MB past texture RAM. The
  memory test then passes IC5-16 and every CPU board RAM.
- *Confirmed (by running it):* polygons are four pairs (`.17/.21`,
  `.18/.22`, `.19/.23`, `.20/.24`, low halves `.17`-`.20` by their float
  exponents), packed every 4 MB like the main data; with 8 MB slots
  enemies and buildings came out as huge flat shards. Textures are two
  pairs (`.27/.25`, `.28/.26`) in 8 MB slots (texture addresses reach
  `0x46xxxx` half-words, the second slot); copro data the 4 MB `.29/.30`;
  samples `.32`-`.35`; `.31` the sound program.
- *Confirmed (from the code):* the routine at `0x27030` uploads the copro
  program from program ROM `0x27090`, only when the status at `0x980010` or
  `0x980014` shows bit 0 (see `docs/hw/model2c.md`).
  The geometrizer program is the same 4,096 words as `hotd`'s, `skisuprg`'s,
  `segawski`'s and `waverunr`'s.
- *Confirmed (from the code):* sound commands go out a byte per UART
  transmit interrupt (`0x6F930`); with no such interrupt the game ran
  silent.
- *Confirmed (from the input test, then by scripted runs):* port
  `0x1C00002` bits 0/1 coin chutes, 2 **service**, 3 **test** (the other
  way round from most games here), 4/5 START 1/2; port `0x1C00004` bits
  0/1 the guns' triggers, 4/5 their missile buttons ("launch button
  located at front of gun"). The guns are potentiometers on the ADC:
  channel 0 player 1's yaw, 1 player 2's yaw, 2 player 1's pitch, 3
  player 2's pitch (`GunSource::Analog`). One coin a credit by default.
- *Confirmed (by running it):* a shot shows **no white frame**, unlike `vcop`,
  `vcop2` and `hotd`: the guns are potentiometers and need none.
- *Confirmed (from the test menu):* GUN CALIBRATION asks for each gun at
  its lower-left then upper-right stops: yaw grows to the right and pitch
  upwards. With the stops calibrated to the ADC's whole range (0 to 255)
  the manifest's ranges (X −19 to 273, Y 273 to −18, clamped to 0-255) put
  the crosshair on the aimed pixel to within a few pixels, measured from
  the crosshair lines at three aims, and again by eye (2026-12-11, issue
  #34) at (60, 60), (430, 60), (60, 260), (430, 260) and (248, 160): the
  ring and its lines land on each, the lower aims stopping at the bottom of
  the picture's frame.
- *Confirmed (by running it, 2026-12-11, issue #34):* **a blank EEPROM
  leaves the crosshair stuck.** The game's first boot writes its default
  record with the guns' four lower stops (record bytes `0x17`-`0x1A`) at
  `0xFF` and no calibration of its own, and then draws its crosshair (a
  green ring with full-width lines) pinned at the lower-left corner of the
  picture whatever the guns read: with a fresh EEPROM, and with the one the
  player had saved from it, a script aiming at (60, 60) and at (430, 320)
  gives pictures identical to the pixel for 3,000 frames while the game's
  RAM does read the two aims (the test menu shows the raw values: 0x11/0xE3
  and 0xEA/0x1E). A cabinet's operator calibrates the guns in the test
  menu; a player with a mouse never would. With the four stops at 0 (what
  GUN CALIBRATION saves when both guns are pushed to the corners) the
  crosshair follows the aim. The game takes no other mark of calibration
  into account (the flag byte at `0x26` the menu sets made no difference).
  The game's record, copy A at `0x00` and copy B at `0x40`: the checksum
  word (the 16-bit little-endian words from `0x02` to `0x27` summed, which
  gives `0x819D` for the blank record and `0x81A0` after calibrating, as
  the game wrote them), a counter, `LMC!`, then the settings. The player
  therefore starts `bel` from the game's default record with the stops at 0
  when there is no `eeprom.bin`, and sets them to 0 (checksums fixed, both
  copies) in a saved one that still has `0xFF` there; a record the game
  itself would reject is replaced, and a calibration made in the test menu
  is never touched (`romset::gun_cal`; the CLI's `run` and the benchmarks
  still start from a blank EEPROM, so their hashes do not move).
  *Unconfirmed:* that bytes `0x19`-`0x1A` are gun 2's lower stops (the
  menu shows four MIN values and the game saved all four as 0; gun 2 was
  not aimed in play), and where the game keeps the upper stops (not found:
  their default `0xFF` is what the ranges assume).
- *Seen, unconfirmed:* an `eeprom.bin` written while probing the test
  menu left the guns not moving in game (consistent with stops left at
  odd values by an abandoned calibration: delete `eeprom.bin`, or
  calibrate to the corners). Small blue specks show through some terrain
  seams.
- *Confirmed (by running it):* the coin-start script plays the first
  mission to the game over, scoring hits; `make sound GAME=bel` renders
  the commands with music throughout. `make state-check GAME=bel`
  round-trips, `make lockstep GAME=bel` runs 300M instructions identical,
  and a coin-start run of 600M instructions gives the same state hash
  (`a634c029241973eb`, with an `eeprom.bin` from an earlier run; `25f923c57d7362eb` before the timers' counts were read a word higher, 2026-11-13, `docs/hw/peripherals.md`)
  recompiled and interpreted.
- Players aim with the generic gun controls; the right mouse button (or
  the pad's left trigger / B) fires a missile, as the manifest makes the
  missile button stand in for reloading (`Reload::Button`).
- *Input lag, measured (`make input-lag`: pictures with and without the
  control compared pixel by pixel, frames counted after the first that
  reads it; `docs/play.md`, "Run-ahead"):* a shot (the trigger from frame
  3507 of a run whose shooting stops at 3400) reaches the display list two
  frames after the first that reads it and the picture three: input lag 3.
  From 3907 the list changed but nothing visible for 16 frames; the
  missile button and the aim alone (frames 2810-4010) never showed (the
  aim shows only through hits). *Unconfirmed* beyond the one frame.
- *Depth buffer (2026-11-11; captured coin-start frames drawn with it off
  and on at 1440x1080 and 1920x1080 (`make depth-check`), compared with
  the build before the 2026-11-10 rules (`docs/enhancements.md`, "Depth
  buffer")):* the 2026-11-10 GPU 1/z brings back the ivy on the cliff that
  the build before drew the rock face over (frames 5100-6212). Right with
  it on: a hanging soldier's legs in front of a beam (the beam is 3.6% of
  1/z behind them).

## Lighting (smooth shading's side channel)

Measured with `remodel --geo native --light --input coin-start run 900000000` (6155 frames; `make lighting-capture` runs the same), reModel's smooth-shading side channel (docs/hw/geometrizer.md, "Lighting side channel"):

- Self-check: of 16,248,589 polygon records, the flat luma recomputed from the side channel is the stream's for 16,248,589 (100.00%), one level off for 0 and further off for 0.
- specular on in 100.00% of object blocks, 36.17% of polygons lit with a specular term; normals computed from the vertices in 0.00% of blocks; zero (unlit) normals on 18.18% of polygons.
- Specular highlights as drawn (`make spec-stats`, the 21 frames of a `make lighting-capture`, 960x720, 2026-11-12): 30% of the textured polygons shown have a specular term (scales 255, 43, 16, not squared), 21% of the textured pixels; it brightens 6.1% of the textured pixels by a level or more and 5.9% by 4 or more, 25 levels on average, up to 111: large faces of props and vehicles (a boxcar's side, a gun turret), each face brightened evenly as the game lights per polygon.
- no models drawn from polygon RAM; no direct data.
- the light vector changes within a frame in 4204 of 6155 frames (up to 2 vectors a frame); lighting entries not changed within a frame.
- True focal length over the window width: median 0.664 (range 0.664-0.805); the stream-only layer guesses 1.0.
- The list scan's block facts equal the native geometrizer's on 312,574 blocks, differ on 0.

## Enhanced preset

What the player's Smooth modern picture style (the `enhanced` preset; `romset::Recommended` in the
manifest, `run_ahead_max` for run-ahead) turns on for `bel`, and why:
Temporal at full size; the depth buffer on (the ivy on the cliff and a
hanging soldier's legs in front of a beam come out right, above); no
smooth shading (no pictures recorded as better); smooth motion; run-ahead 3,
the lag measured above (one measurement).

## Idle loop

- *Confirmed (from the code, then by running it):* the main program
  waits for the next frame in the loop at `0xE28-0xE33` (the manifest's
  `idle_loops`; found as the hottest code of a coin-start run). It polls
  a byte at `0x5B48A0` (`ldob`) in work RAM, branching back while it
  equals the value it had before the loop. Nothing in the loop writes
  it, so something else must (an interrupt handler, *unconfirmed*: the
  writer was not traced), and between interrupts every pass is the same.
- *Confirmed (by running it):* with the idle skip (`docs/idle-skip.md`)
  a 600M-instruction coin-start run (`make bench`) fast-forwards 65.5%
  of its instructions through it, and the state hash is unchanged.

## Wide views: text and tables with the HUD at the edges

*Confirmed (by eye at 21:9, every 150 frames of an attract and a played run of 6,212
frames, or of the one that shows it):* the title and the mission briefings are pages:
tiles over the whole 4:3 screen with a model turning on them. Their INSERT COIN(S),
CREDIT and briefing text stay in the picture. The backdrop beside the pages is a bright
blue; their sides are black. The checkered dimming behind the CHAMPIONS table goes on to
the wide edges. (`--aspect 21:9 --hud edges`; `docs/play.md` has the rules.)

*Confirmed (by running it, 4:3, a coin-start run, ten frames from 2,100 to 4,800, play and
a briefing):* the game draws a gun sight's metal housing round its 4:3 picture, in tiles, and
the pixels along the screen's four sides never change. In the attract demo (ten frames from
1,500 to 4,800) the MISSILE box and the keys along the bottom are not there; the left and
right sides are nearly the same. A wider picture shows the scene beside the housing, so
panels carry it on there (`model2::panels`; `docs/play.md`, "Side panels").

## Wide views: the sky

- *Done (`model2::sky`, `SkyLayout::Sectors`; `Game::sky`):* wide views draw the sides of map 2
  from `bel`'s panoramas in ROM with `SkySpec { map: 2, slots: [0x2300000, 0x2300014,
  0x2380000, 0x2380014], sectors: 8, first_row: 6 }`: the four slots load the 4 distinct
  panoramas the scan found, in `daytona`'s layout. `make sky-check GAMES=bel` (coin-start,
  frames from 1,500): the map held a panorama (the one at `0x238A52C`, index 3; the others are
  not met in a coin-start run) in 6,277 of 6,784 frames, the view agreed on a shift in 6,276,
  and 389,019 of 389,050 carried view columns (99.99%) equal the ROM's. The worry about ties
  was right (a panorama of 256 columns that repeats, so a view fits several shifts): the locator
  now takes tied shifts that draw the same columns in the sides (`Located::shift`), which is
  why a shift is found. 32:9 before and after (frame 4,000, the helicopter scene): the hard
  cloud edge about 20 pixels beyond the frame is gone and the sky continues on the left; 4:3
  and hashes unchanged. Which mission picks which panorama stays unconfirmed.


- *Confirmed (by running it, 32:9, frames 2,000-8,000 of a coin-start run):* the clouds, sky
  and mountain band are plane B's scrolled tile map, **map 2** (HSCROLL[2] varies, VSCROLL[2]
  `0x20xx`), with the 3D scenery in front; plane A's map 0 is the HUD frame. A hard vertical
  edge sits about 20 game pixels beyond each edge of the 4:3 frame (cloud art on one side and
  open blue on the other), as in `daytona`: the game streams the sky into the 512-pixel map one
  column at a time and the sides repeat the map.
- *Confirmed (watching writes to map 2, reading the code):* the streaming is **the same
  library routine as `daytona`'s**, not a new layout: the routine at `0x65FD0` (copy loops at
  `0x660C0`-`0x66208`, the single-column writer at `0x661C8`) copies one column of 36 rows
  (map rows 6-41, from `0x1004300`) per update, a column every 3-7 frames while the camera
  turns, from a panorama whose structure pointer the game keeps in the RAM word `0x5FA454`
  (a stage record's word at `+0` or `+0x14`, via `0x5B4AB4`, written at the stage's start,
  `0x58C4C`/`0x58E24`). The structure is read as `daytona`'s is: sector pointers at `+8`
  (8 sectors, index masked with 7), each sector's rows at `+4`, stride at `+8` (32) and entries
  from `+12`.
- *Confirmed (by scanning the data ROM for that structure, then by running it):* **four
  panoramas**, each 8 sectors of 36 rows (256 columns): `0x2311F9C`, `0x2316848`, `0x238A52C`,
  `0x238EDC0` (192, 64, 125, 128 distinct columns), reached from the two records at
  `0x2300000` (`+0` and `+0x14`: `0x2311F9C`, `0x2316848`) and `0x2380000` (`+0`: `0x238EDC0`;
  `+0x14`: `0x238A52C`). In 46 map dumps (a coin-start run, every 100 and 500 frames from
  2,000) the map held `0x238A52C` in 44, every map column
  equal to a column of it (100%; the two others are loads); the other three were not met in
  play, and which record and mission picks which panorama is unconfirmed.
- *Fit with `SkySpec` (now done, above):* as is, `SkySpec { map: 2, slots: &[0x2300000, 0x2300014,
  0x2380000, 0x2380014], sectors: 8, first_row: 6 }`: the layout, the first row, the 64-column
  wrap and the column-per-sector split are `daytona`'s. The play's `shift` matching was not
  run (only the column-set check above), so whether the 3/4 majority holds on `bel`'s
  panoramas is unconfirmed; one of them has only 64 distinct columns of 256, so its ties
  (`rivals == 1`) may leave the sides as they are.

## Memory test

- *Confirmed (by running it, `remodel run` with a scripted input):* test@600-700 held from early in the boot (at 1300 the game is already in attract and the switch is not seen), then 8 `service` presses and `test`. Result: ROM board IC5-16 and the CPU board's RAM (IC9-IC116) all GOOD.

## Settings persistence

- *Confirmed (by running it, `remodel run` with a scripted test-menu pass, issue #19 audit):* **the test menu's settings are in the EEPROM.** Test has to be held from early in the boot (`test@600-700`); the menu is TEST MODE (BOOKKEEPING, GAME SYSTEM, GUN CALIBRATION, ..., EXIT; the cursor starts on EXIT). GAME SYSTEM holds the coin settings too: COIN/CREDIT SETTING # (changed to 2), START CREDITS (2), CONTINUE CREDITS, COUNTRY, ADVERTISE SOUND and DIFFICULTY (7), set and the menu left through its EXIT; a start with only `eeprom.bin` shows them as set. They were lost when the run ended with the test menu still open, so the game writes them when the menu is left.
- *Confirmed:* `bel` is the one 2C game seen to write the backup SRAM outside block `0x0000`: blocks `0x3E00` and `0x3F00`, a few bytes at a steady beat from about frame 1495 of the coin-start run (not seen in plain attract with no coin), bursts of about 19 bytes during play (26 bytes differ from frame 1250 after 5500 frames), and a 4-byte write when the test menu is left. Not settings: they survived without it. *Unconfirmed:* whether it is counters, bookkeeping or records (no game over reached).
