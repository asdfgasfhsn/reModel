# Finding a cheat in a Model 3 game

A recipe for finding a cheat in a Model 3 set by running it, confirming
it by its effect, and recording it so the player's Cheats page offers it
(docs/play.md, "Cheats"). Clean-room: everything comes from runs of the
game on the board model, never from another emulator's code or anyone's
cheat lists.

## How a cheat works on Model 3

A cheat is a line of the set's poke table,
`crates/romset/src/games/pokes/model3/SET.txt` (Model 2's are in the
folder above, so the two boards' names never meet), in Model 2's format
(`crates/romset/src/pokes.rs`):

```
NAME|ADDR:VALUE[:b|:w|:l]|what it does, how it was found|cheat: LABEL
```

A line without the last `cheat:` field is a poke for research runs only.
`ADDR` is in the board's RAM (0 to 0x7fffff) or the second RAM
(0xf00c0000 on); `VALUE` is big-endian, as the PowerPC loads it (`:w` is
the halfword as `lhz` reads it). The table is the set's own: add the set
to `romset::games::m3_pokes` (`crates/romset/src/games/mod.rs`). A
version of a title gets the table only if its program is the same (a
version with its own program, such as `srally2x`, has none until its own
cheats are found), as on Model 2.

The player holds each cheat that is on (`bus.holds`): it is written
before every frame, at the start of `Machine::run_frame`, through
`Bus::poke`, which does what a store does. Translated code over the
address is looked at again before it runs, so a poke over code is safe,
and the page is marked written for run-ahead's copy. A value that is
already there is left alone. Run-ahead's second machine is copied with
the holds and writes them in its frames too. Nothing is held in the first
ten frames from power-on (`model3::HOLD_FROM`): `lemans24` fills its RAM
with `0xffffffff` across frames 1 and 2 and reads it back after, and a
value held there failed that test and left the screen black for good.
So "held from power-on" (`--poke ...@0-`) means from frame 10.

## The tools

All of them run the set a frame at a time from reset (as the player does,
the JIT on), with the controls of its play-through script
(`tools/m3-playthrough.sh SET`, which reaches a game from a coin) unless
`KEYS=` gives another (`KEYS=` with nothing: no controls). Frames are
counted from power-on. A linked racer wants its cabinet set to stand
alone first: run `make m3-playthrough SET=...` once and pass
`KEPT=out/scratch/playthrough/SET/SET.kept`. A clone takes `PARENTS=`.

- `make m3-ram-search SET=srally2 RAM_ARGS="--at F1,F2,F3 --rule R1,R2 [--width b|w|l] [--first COND] [--region LO-HI] [--top N]"`:
  copies the RAM as each `--at` frame starts and keeps the addresses
  whose values follow each rule between one copy and the next: `same`,
  `diff`, `inc`, `dec`, `inc=N`, `dec=N`, and `eq=V`, `ne=V`, `lt=V`,
  `gt=V` on the later value, joined with `/` (`dec/gt=0`). `--first`
  holds of the first copy alone. The width is a byte by default.
- `make m3-ram-show SET=srally2 RAM_ARGS="--at F1,F2 ADDR:w ADDR:l ..."`:
  the values at those frames. `0xf0040014:b` is the byte last written
  to the lamps port (the cabinet's lamps and coin meters), read as the
  frame starts, so a lamp can be followed too (the bezel signal tables,
  `crates/romset/src/games/signals/model3/`, were found that way).
- `--poke NAME@F-T` (the table's line) or `--poke ADDR:VALUE[:w]@F-T`, on
  any of them: hold the value as a cheat does over frames F to T (`F-`:
  to the end; repeatable).
- `--shots F1,F2 --shot-dir DIR`: the picture as each of those frames
  starts, as PNGs (the stand-in drawing of `m3-boot --frames`, good
  enough to read a HUD). Put the folder under `out/scratch/`.
- `--save-state FILE --save-at F`: a save state at frame F, to start a
  later run there with `--load-state FILE` (marked with the pokes held, as
  the player marks one).
- `make m3-ram-values SET=srally2 [RAM_ARGS="--at F1,F2 [NAME...]"]`: the
  set's named values (`crates/romset/src/games/values/model3/SET.txt`,
  Model 2's `values/` format, big-endian), or their values at frames.
- `make m3-ram-pokes SET=srally2`: the table.
- `make m3-run-ahead SET=srally2 CHEATS=hold-clock`: run-ahead's check
  with the cheat held: 0 frames may differ.

Each run is a few seconds to a few thousand frames (`srally2` to frame
5,000 in about 4 s), so search freely.

## The recipe

1. **See where the game is.** Take pictures along the play-through to
   find the frames that show what the cheat is about (a race's clock, the
   lives, the credits):

   ```
   make m3-ram-show SET=srally2 RAM_ARGS="--at 100 0:l --shots 3000,4000,4400,5000 --shot-dir $PWD/out/scratch/look"
   ```

2. **Search.** Pick three or four frames where the value is changing the
   way you can see, and say how: a clock that counts frames down by 60 a
   second, a count of lives down by one, a score up. Try each width:

   ```
   make m3-ram-search SET=srally2 RAM_ARGS="--at 4400,4460,4520,5000 --rule dec=60,dec=60,dec=480 --width l"
   ```

   Too many candidates: add a frame and a rule, or a `--first eq=V` for
   what the screen shows. None: the value may be kept in another unit
   (try plain `dec`, `diff`, other widths), or change at other times. A
   float (`lemans24`'s time left is one) is found by its bit pattern's
   range: a positive float's bits grow with it, so 101.x s is
   `--first gt=0x42c80000/lt=0x42cc0000` with `--width l`. A figure that
   never changes in the run (a position) is found by a frame before it
   is set (`--first ne=16 --rule ne=16,eq=16,...`), counted from 0 or 1,
   and then by holding each candidate: the copies the HUD draws from do
   nothing held.

3. **Read it over time.** Check the candidate follows what the screen
   shows, and where it is outside the moment you searched:

   ```
   make m3-ram-show SET=srally2 RAM_ARGS="--at $(seq -s, 4200 200 6600) 0x22cf88:l"
   ```

4. **Hold it, and look.** Hold the value from power-on (as the player's
   cheat is, when a game is started with it on) and compare the pictures
   with a plain run's at the moment the cheat should matter:

   ```
   make m3-ram-show SET=srally2 RAM_ARGS="--at 7000,8600 0x22cf88:l --shots 4400,7600 --shot-dir $PWD/out/scratch/plain"
   make m3-ram-show SET=srally2 RAM_ARGS="--at 7000,8600 0x22cf88:l --poke 0x22cf88:0x0e10:l@0- --shots 4400,7600 --shot-dir $PWD/out/scratch/held"
   ```

   The held run must reach the same point by the same frames (the
   menus and attract unharmed) and then differ only by the cheat. A value
   read at an `--at` frame is the RAM as the frame starts, before that
   frame's holds: a held clock reads one frame under the value held.

5. **Record it.** Add the line to the set's poke table with `cheat:
   LABEL` (a short label, a sentence for the player; the note says what
   it is, how it was found, and how it was confirmed). Give the set's
   values table the value too if it helps. Write it up in the game's page,
   `docs/games/SET.md`, under "Cheats": the address and width, the search
   that found it, the frames and pictures that confirmed it, and what was
   not tried. Mark it *confirmed* only once step 4 showed it; otherwise
   *unconfirmed*.

6. **Check.** `make m3-ram-pokes SET=...` lists it; `make m3-run-ahead
   SET=... CHEATS=NAME` (with `KEPT=` for a linked racer, or it never
   reaches its race) says 0 frames differ; and the player offers it on
   its Cheats page (`make hidden-play M3=1 GAME=SET SECS=20
   PLAY_ARGS="--cheats NAME"` holds it from the start). The tests check
   every table parses.

## Found so far

| Set | Cheat | Address | Status |
|---|---|---|---|
| `srally2` | Time never runs out (`hold-clock`) | `0x22cf88:l`, held at 0x0e10 (60 s) | Confirmed (docs/games/srally2.md, "Cheats") |
| `srally2` | Always first place (`first-place`) | `0x22d018:l`, held at 0 | Confirmed (docs/games/srally2.md, "Cheats") |
| `lemans24` | Time never runs out (`hold-clock`) | `0x17fd70:l`, a float, held at 120.0 | Confirmed (docs/games/lemans24.md, "Cheats") |
| `harley` | Time never runs out (`hold-clock`) | `0x20c624:l`, held at 0x1518 (90 s) | Confirmed (docs/games/harley.md, "Cheats") |
| `harleyb` | Time never runs out (`hold-clock`) | `0x20c62c:l`, held at 0x12c0 (80 s) | Confirmed by running it (its poke table) |
| `scud`, `scuda` | Time never runs out (`hold-clock`) | `0x104010:l`, held at 0x0d6c (60 on the HUD) | Confirmed (docs/games/scud.md, "Cheats") |
| `scudj` | Time never runs out (`hold-clock`) | `0x102010:l`, held at 0x0d6c | Confirmed (docs/games/scud.md, "Cheats") |
| `scudplus`, `scudplusa` | Time never runs out (`hold-clock`) | `0x104010:l`, held at 0x11e0 (80 on the HUD) | Confirmed (docs/games/scud.md, "Cheats") |
| `daytona2`, `dayto2pe` | Time never runs out (`hold-clock`) | `0x105010:l`, held at 0x0d6c (60 on the HUD) | Confirmed (docs/games/daytona2.md, "Cheats") |
| `vf3a` (and `vf3`, `vf3c`, `vf3d`) | Round clock never runs down (`hold-clock`) | `0x106014:l`, held at 0x780 (30 s) | Confirmed (docs/games/vf3a.md, "Cheats") |
| `vf3a` (and `vf3`, `vf3c`, `vf3d`) | Player 1's health stays full (`p1-health`) | `0x1087d6:w`, held at 0xb5 | Confirmed (docs/games/vf3a.md, "Cheats") |
| `fvipers2` (and `fvipers2o`) | Round clock never runs down (`hold-clock`) | `0x581404:l`, held at 0x780 (30 on the HUD) | Confirmed (docs/games/fvipers2.md, "Cheats") |
| `fvipers2` (and `fvipers2o`) | Player 1's health stays full (`p1-health`) | `0x700566:w`, held at 0xd2 | Confirmed (docs/games/fvipers2.md, "Cheats") |
| `vs2` | Match clock never runs down (`hold-clock`) | `0xff4e0:l`, held at 0x1c20 (2:00) | Confirmed (docs/games/vs2.md, "Cheats") |
| `vs2` | Player 1 always has three goals (`p1-goals`) | `0x103f5b:b`, held at 3 | Confirmed (docs/games/vs2.md, "Cheats") |
| `vs2` | The other side's goals don't count (`no-goals-against`) | `0x103f6b:b`, held at 0 | Confirmed (docs/games/vs2.md, "Cheats") |
| `vs299a` | Match clock never runs down (`hold-clock`) | `0xfa798:l`, held at 0x1c20 (2:00) | Confirmed (docs/games/vs2.md, "Cheats") |
| `vs299a` | The other side's goals don't count (`no-goals-against`) | `0x105c72:b`, held at 0 | Confirmed (docs/games/vs2.md, "Cheats") |
| `bass` | Time never runs out (`hold-clock`) | `0x131740:l` (the clock's seconds), held at 0x1e (30) | Confirmed (docs/games/bass.md, "Cheats") |
| `getbass` | Time never runs out (`hold-clock`) | `0x131d78:l`, held at 0x1e | Confirmed (docs/games/bass.md, "Cheats") |
| `bassdx` | Time never runs out (`hold-clock`) | `0x131700:l`, held at 0x1e | Confirmed (docs/games/bass.md, "Cheats") |
| `eca`, `ecau`, `ecaj` | Patient's health never falls (`hold-health`) | `0x2ad140:l`, held at 0x1000 (70 on the first case's HUD; the newest of three copies; a value over a case's start turns its picture white) | Confirmed (docs/games/eca.md, "Cheats") |
| `ecap` | Patient's health never falls (`hold-health`) | `0x2d02a0:l`, held at 0x1000 (69) | Confirmed (docs/games/eca.md, "Cheats") |
| `oceanhun`, `oceanhuna` | Player 1's life stays full (`p1-life`) | `0x1fc9d0:l`, a float, held at 30.0 (three balls) | Confirmed (docs/games/oceanhun.md, "Cheats") |
| `oceanhun`, `oceanhuna` | Player 2's life stays full (`p2-life`) | `0x1fc9d4:l`, a float, held at 30.0 | Confirmed (docs/games/oceanhun.md, "Cheats") |
| `skichamp` | The clock stays full (`hold-clock`) | `0x61399c:l`, held at 0x0ce4 (55 s) | Confirmed (docs/games/skichamp.md, "Cheats") |
| `lostwsga` | Players 1 and 2 never lose a life (`p1-lives`, `p2-lives`) | `0x1a3720:l`, `0x1a377c:l`, held at 3 | Confirmed (its poke table) |
| `lostwsga` | Players 1 and 2 never reload (`p1-ammo`, `p2-ammo`) | `0x1a3680:l`, `0x1a3684:l`, held at 5 | Confirmed (its poke table) |
| `lostwsgo` | The same four | `0x19e8e4:l`, `0x19e940:l`, `0x19e840:l`, `0x19e844:l` | Confirmed (its poke table) |
| `swtrilgy`, `swtrilgya` | Shield never runs down (`hold-shield`) | `0x22159a:w`, held at 100 | Confirmed on each (its poke table) |
| `swtrilgyp` | Shield never runs down (`hold-shield`) | `0x1badf2:w`, held at 100 | Confirmed (its poke table) |
