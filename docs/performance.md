# Performance: the player's path, measured

Status: 2026-12-15. How fast the Model 2 games run on the path the player
takes, and what made it faster. The player runs the i960 and the copro
programs on their JITs (`docs/jit.md`), the geometrizer natively where
reModel implements the game's program (`docs/hw/geometrizer-2b.md`), and
skips idle loops (`docs/idle-skip.md`). The renderer and the player's
frame pacing are measured on their own (`docs/gpu.md`, `docs/play.md`).

## How it is measured

The CLI's equivalent of the player's emulation, without a window:

```
remodel --game GAME --rom rom --jit --geo native --no-diagnostics --fresh-eeprom \
    --input coin-start run 600000000
```

600M i960 instructions of a coin-start run (about 72 s of the game,
4,100 to 4,200 frames). `host time` is the whole run. `frame times` are host
milliseconds per emulated frame, one frame's end to the next's, the
geometrizer thread's wait included: the median, the 99th percentile and
the worst frame. A 60 Hz display has 16.7 ms a frame. Every run also prints
the `state hash`, which must not change.

The machine (20 threads) is shared with other work, so a comparison is
only trusted when the builds take turns: each round runs every build once,
alternating their order, under the build lock (`tools/lock build`). The
figures are medians over the rounds.

## Before and after

`a743da5` (0.20.0) against the three changes below, all games with ROMs
here, medians of 3 alternating rounds. Host seconds, then frame median,
p99 and worst in ms. State hashes are the same in every run.

| Game | before: host s / median / p99 / worst ms | after | host time |
|---|---|---|---|
| `fvipers` | 12.97 / 3.97 / 4.74 / 6.6 | 9.99 / 3.01 / 4.15 / 8.7 | 1.30x |
| `schamp` | 13.89 / 4.11 / 5.18 / 8.9 | 10.82 / 3.15 / 4.13 / 8.0 | 1.28x |
| `lastbrnx` | 11.47 / 3.09 / 4.85 / 20.9 | 9.42 / 2.63 / 4.59 / 21.8 | 1.22x |
| `zerogun` | 10.75 / 2.15 / 7.31 / 8.7 | 3.56 / 0.65 / 2.02 / 4.7 | 3.02x |
| `pltkids` | 15.82 / 3.94 / 6.98 / 8.1 | 4.63 / 1.12 / 1.87 / 5.0 | 3.42x |
| `gunblade` | 7.31 / 2.15 / 3.76 / 7.7 | 7.02 / 2.05 / 3.64 / 12.6 | 1.04x |
| `von` | 5.77 / 1.81 / 2.34 / 5.0 | 5.07 / 1.55 / 2.26 / 3.8 | 1.14x |
| `vstriker` | 6.11 / 0.10 / 4.41 / 14.2 | 5.42 / 0.09 / 3.95 / 14.4 | 1.13x |
| `dynamcop` | 2.57 / 0.74 / 1.83 / 6.6 | 2.45 / 0.70 / 1.75 / 4.0 | 1.05x |
| `rchase2` | 4.94 / 1.29 / 2.99 / 5.4 | 4.50 / 1.20 / 2.76 / 4.5 | 1.10x |
| `overrevb` | 4.72 / 1.35 / 2.35 / 3.8 | 4.20 / 1.17 / 2.18 / 4.4 | 1.12x |
| `topskatr` | 2.15 / 0.57 / 1.54 / 3.5 | 1.99 / 0.48 / 1.38 / 3.5 | 1.08x |
| `stcc` | 1.69 / 0.31 / 1.02 / 2.8 | 1.39 / 0.23 / 0.86 / 2.9 | 1.22x |
| `bel` | 3.02 / 0.64 / 1.70 / 3.9 | 2.31 / 0.47 / 1.25 / 3.6 | 1.31x |
| `hotd` | 4.16 / 1.09 / 1.87 / 4.9 | 3.28 / 0.86 / 1.47 / 4.8 | 1.27x |
| `waverunr` | 4.55 / 1.41 / 2.02 / 13.7 | 3.89 / 1.22 / 1.93 / 11.9 | 1.17x |
| `skisuprg` | 3.23 / 0.51 / 2.33 / 4.7 | 2.92 / 0.51 / 2.06 / 4.0 | 1.11x |
| `segawski` | 3.83 / 0.75 / 1.98 / 10.7 | 3.36 / 0.70 / 2.04 / 10.9 | 1.14x |
| `vf2` | 4.43 / 1.14 / 2.25 / 4.3 | 3.97 / 1.04 / 2.28 / 5.5 | 1.12x |
| `srallyc` | 1.97 / 0.46 / 1.23 / 5.3 | 1.86 / 0.45 / 1.13 / 3.7 | 1.06x |
| `daytona` | 2.55 / 0.66 / 1.38 / 5.0 | 2.41 / 0.63 / 1.09 / 4.4 | 1.06x |
| `vcop` | 1.85 / 0.21 / 1.82 / 3.9 | 1.72 / 0.21 / 1.76 / 4.4 | 1.08x |
| `vcop2` | 1.83 / 0.44 / 1.41 / 3.0 | 1.72 / 0.42 / 0.94 / 3.2 | 1.06x |
| `desert` | 3.16 / 0.61 / 1.54 / 3.9 | 2.27 / 0.33 / 1.42 / 4.1 | 1.39x |
| `skytargt` | 1.75 / 0.05 / 1.73 / 3.4 | 1.58 / 0.05 / 1.67 / 4.1 | 1.11x |
| `manxtt` | 1.58 / 0.24 / 1.09 / 4.7 | 1.46 / 0.24 / 0.98 / 5.3 | 1.08x |
| `motoraid` | 2.24 / 0.53 / 1.44 / 4.4 | 2.10 / 0.50 / 1.38 / 4.4 | 1.07x |
| `indy500` | 5.89 / 1.76 / 2.74 / 7.0 | 5.23 / 1.64 / 2.61 / 7.0 | 1.13x |
| `doa` | 7.32 / 2.13 / 2.83 / 4.9 | 7.07 / 2.03 / 2.77 / 3.6 | 1.04x |
| `dynabb97` | 12.11 / 3.35 / 4.38 / 13.0 | 10.22 / 2.91 / 3.87 / 7.7 | 1.18x |
| `sgt24h` | 5.83 / 1.56 / 2.91 / 9.1 | 5.52 / 1.54 / 2.81 / 5.8 | 1.06x |
| `sfight` | 12.74 / 4.12 / 4.90 / 7.9 | 9.91 / 3.18 / 4.06 / 11.5 | 1.29x |

The worst frame is one frame of a run, and moves by several ms between
runs of the same build on a shared machine (`lastbrnx`'s worst over five
runs of a build without these changes: 20.4 to 34.3 ms): the rises above (`gunblade`, `sfight`, `fvipers`) are within
that spread and their p99 went down. The p99 is the steadier figure.
(The sound board isn't run by these runs: `run` captures what the game
sends it.)

## What changed

**The sound board's and the DSB2's 68000s read words whole** (`crates/sound`,
`crates/dsb`): an instruction or sample fetch from ROM, or a DSB2 RAM word,
was two byte reads through the bus's address match. Renders are
byte-identical. Sound renders take 10-20% less time (`lastbrnx` 4.48 to
3.97 s, `srallyc` 2.05 to 1.63 s), the DSB2's music 16% (`topskatr` 1.70
to 1.42 s). The sound board runs on its own thread in the player, so this
saves CPU time and doesn't shorten frames.

**A copro that runs behind, and blocks that run on** (`crates/model2`,
`crates/jit`; `docs/jit.md`, "A copro that runs behind"): the 2B and 2C
copros run in one batch when something can see them, instead of on every
i960 retire. The i960 JIT goes from block to block without the
dispatcher where nothing can intervene. The SHARC JIT keeps each region's
code for every mode it runs in (`lastbrnx`'s copro used to throw away
about 1,900 translations a run, and now throws away none). Each step's
share, host seconds, medians of 5 alternating rounds:

| | `fvipers` (2B) | `lastbrnx` (2B) | `topskatr` (2C) | `vf2` (2A) |
|---|---|---|---|---|
| before | 13.03 | 11.51 | 2.18 | 4.44 |
| copro runs behind | 11.89 | 10.52 | 2.11 | 4.59 |
| SHARC JIT enters blocks around short loops | 10.54 | 10.65 | 2.10 | 4.63 |
| blocks run on, retires re-granted, SHARC code kept per mode | 10.10 | 9.51 | 2.03 | 4.05 |

The 2A game `vf2` does not run behind (its copro already ran only at
accesses); its 3% cost in the second row is the extra checks of the new
path, not looked into further, and the last step more than wins it back.

**Psikyo's geometrizer program, natively** (`crates/model2/src/geo_native.rs`):
`zerogun` and `pltkids` were the only supported games left on the
interpreted SHARC geometrizer, 8.8 and 13.1 ms a frame on its thread, which
made their frames' p99 (9 ms) and worst (11-19 ms). Native, it takes 0.56
and 0.88 ms, and both games run three times faster with their worst frames
halved.

## Where the worst frames are

- `lastbrnx`'s worst frame is always frame 135, the copro's program
  starting up: 12.9 ms on the interpreter (a median frame is 5.2), 20-40 ms
  with the SHARC JIT on. With a hot-block list from an earlier run (as the
  player has) the copro translates about twice as many regions as without
  (650 against 331, about 4 s of the workers' time), because the list is
  translated at the program's load in the mode the core has then, and the
  game runs those regions in another. The list doesn't record a region's
  mode. Not yet shown to be what makes the frame worse: cold runs reach
  21 ms on it too.
- Worst frames over 10 ms on the new build, besides `lastbrnx`: `vstriker`
  (14.4 ms; its median is 0.09 ms, so these are rare heavy frames),
  `gunblade` (12.6), `waverunr` (11.9), `sfight` (11.5) and `segawski`
  (10.9). Their p99 is 1.9-4.1 ms. Which frames, and why, isn't looked into.
