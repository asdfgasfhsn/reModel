# Record and replay

**Stages 1 to 4 are built** (see "Staged build plan": the perf-log file, the
recording format and reader, exact headless replay, and recording in the
player from power-on, inputs and hashes only). Stages 5 to 9 (start states and
loads, player events, live replay, the matrix, bisect and pack) are still
design. File:line references are as of 0.18.7, from before the build. Open
questions are at the end.

What is built, in short:

```
make record GAME=topskatr                       # play from power-on; out/GAME/recordings/GAME-STAMP.rmrec
remodel-play --game G --record NAME [--hash-every N]
remodel replay FILE.rmrec                       # headless, checks every hash; exit 1 on divergence
make replay RECORDING=FILE   make replay-check  # one / every recording under out/GAME/recordings/
remodel recording info FILE | from-tour TOUR | to-tour FILE
remodel-play --perf-log [FILE]                  # also writes <data>/perf/GAME-STAMP.log
```

Code: `crates/model2/src/recording.rs` (format, reader, tour conversion),
`crates/cli/src/recording_cmd.rs` and `replay.rs`, `crates/play/src/rec.rs`
(the player's recorder), `crates/play/src/perf.rs` (`emit`, the file).

The aim: the user plays a game once in the real player, and we replay that
session many ways without them: exactly and headless (a regression check),
live at real speed with `--perf-log` (stalls, gaps, pitch), and as a matrix
over variants (present mode, presets, refresh rates, smooth and run-ahead
off). Recordings are user data in `out/GAME/recordings/`, never committed.
Run-ahead and linked play are out of scope at first.

## What exists and what is reused

- **Input reaches the machine per emulated frame.** `Player::emulate`
  (crates/play/src/main.rs:3546) loops `while machine.frames < due`: each
  frame calls `apply_inputs()` (main.rs:3394; keys, pad, mouse into
  `bus.inputs`/`bus.analog`), then `run_slice` (main.rs:3677). The pacer
  (`per_refresh` 3062, `refreshes_gone` 3598, `owed`, `CATCH_UP` 3613) only
  decides how many frames run per redraw, never which frame an input lands
  on. So a frame's inputs depend on the frame number and the devices at that
  instant, not on redraw pacing. Smooth motion and temporal AA are renderer
  side channels and do not feed the machine.
- **`--record-tour FILE`** (main.rs:873, sampling at 3633-3650) samples
  `bus.inputs`/`bus.analog` once a frame through `model2::input::Recorder`
  (crates/model2/src/input.rs:197) and writes a `LABEL|LENGTH|INPUT` tour line
  on quit (docs/uplift-studio.md "Recording a tour"). It stops when the frame
  count jumps (a state loaded) and does not record light-gun aim.
- **Tours / `remodel tour run`** replay a tour from power-on with the factory
  EEPROM to the same state hash (docs/uplift-studio.md "Tours"; shipped ones in
  crates/romset/src/games/tours/). `--input SCRIPT` (main.rs:891) feeds the
  same syntax to the player.
- **State hash**: `Bus::state_hash` (crates/model2/src/bus.rs:1803), FNV over
  writable RAM, the raster stream and copro results; the divergence check of
  scenes, spines and `tools/expected-hashes.txt`.
- **Save states**: `model2::save_session`/`load_session` (crates/model2/src/lib.rs:513,
  581; about 1 MB compressed for topskatr). Slots, quick save, resume:
  crates/play/src/saves.rs:16-24.
- **Photo history** (`model2::photo::History`, crates/model2/src/photo.rs:374)
  keeps a save state every N frames plus per-frame inputs and replays any
  frame exactly: "state plus inputs since" is proven. Its `before_frame` call
  (main.rs:3652) is where the recorder samples too.
- **Scenes and spines**: `scene-verify` (Makefile:665), `spine-index`
  (Makefile:694), `serve` opening from `tour:LABEL@F` (docs/uplift-studio.md
  "Spines"). A recording from power-on is a tour; one from a state is a tour
  with a state in place of `from=LABEL@F`.
- **Scripted driving**: `--nav LIST` (main.rs:681, pad presses at wall
  seconds), `--stress-settings SEED[:MS]` (stress.rs; main.rs:3004 applies
  each change "as the menu would"), `--frames`, `--fast` (no pacing,
  main.rs:3604), `--shot`. The stress `Action` path is how replayed events
  should be applied, not synthesised key presses.
- **Perf output**: `--perf-log` (main.rs:691, `PerfLog` in perf.rs) prints a
  `machine` header (main.rs:2150: version, OS, host, `preset exact run_ahead
  smooth aa temporal render depth shading`), `slow`, `gap`, `long draw` lines,
  and at exit `frame times` and `redraw gaps` (perf.rs:180-250). Everything
  the player prints is also teed into `<data>/play.log` (log.rs:35-60, the
  last one kept as `play.prev.log`). `REMODEL_PRESENT=immediate|mailbox`
  picks the present mode (main.rs:5768).

## Recording format

A text file `out/GAME/recordings/NAME.rmrec` (in a source tree; otherwise
`<data folder>/GAME/recordings/`, as the player resolves its data folder,
`crates/play/src/settings.rs`). Gzip (`.rmrec.gz`) is **not built**: no gzip
crate is among the workspace's own dependencies, so the reader takes plain
text only for now. Sidecars: the starting state and any loaded
slots as side files `NAME.start.save`, `NAME.load3.save` (so listing
recordings never reads a state), and the sidecar `NAME.perf.log`. Text, not
binary: greppable, diffable, an agent can cut it, the tours are text, and it is
small beside the state file. The first line carries the version.

```
remodel-recording 1
game topskatr
build remodel 0.18.7 set topskatr   # romset-id (names+sizes, no data) is not written yet
start power-on                  # or: start state NAME.start.save frame 18234 hash 7f02...
eeprom factory                  # or: eeprom file NAME.eeprom
settings preset original exact false smooth true aa 4 ...   # resolved values at the start
display 3840x2160 refresh 60.00 present fifo gpu "..."      # informational, not replayed
epoch 2026-12-11T14:02:11Z
---
i 0 ff ff ff ff 80 80 80 80 00 00 00 00   # game frame, bus.inputs[4], bus.analog[8]; on change only
i 311 ef ff ff ff 80 80 ...
e 12.412 f 701 menu open                   # wall s since first redraw, game frame, event
e 12.900 f 701 set exact=true
e 14.001 f 701 menu close
e 40.2 f 2310 save slot=3
e 55.0 f 2310 load slot=3 file NAME.load3.save   # a load resets the frame: new keyframe
e 61.8 f 3550 window 1280x720 fullscreen=false
e 70.0 f 4000 cheat NAME=on
h 600 7f0275251269648e                     # state hash as frame F starts
x 34500 7f.. wall 600.3                    # end: last frame, hash, wall seconds
```

As built:

- `x FRAME HASH [steps N] [wall S]`; FRAME or HASH may be `-` (a recording cut
  by a state load has no hash; one made from a benchmark tour has `steps`, the
  count of i960 instructions the run stopped after, mid-frame, which is how
  `make bench` ends, so its hash is the line in `tools/expected-hashes.txt`).
- The hash on an `h` line (and on `x`) is `Bus::state_hash` as frame F starts,
  before F's inputs are applied; `h 0` is the machine at power-on.
- `settings` is `key value` pairs separated by spaces and is informational.
  `display` and `romset-id` are not written yet.
- A `#` after a space starts a comment. Hashes are exactly 16 hex digits and
  bytes two, so a line cut in two is an error and never a short value.
- The reader is strict: unknown line kinds, frames that do not increase, lines
  after `x`, and a header with no `game` or no `---` are errors. No `x` line is
  accepted (a crash; its end is the last `h`).
- Light-gun aim read through counters (Model 2C's gun interface, and `vcop`'s
  registers) is not in `bus.inputs`/`bus.analog`; `--record` and `remodel
  replay` both refuse those games (`hotd`, `gunblade`, `vcop`, ...) for now.
  Analog-read guns (`bel`) are in the bytes.

- **`i` lines** are the bytes the machine ran frame F with, written when they
  differ from the frame before (`Recorder` already tracks this, input.rs:209).
  Raw bytes, not the tour's `name@from-to` terms: no controls table is
  needed and a changed control map cannot alter meaning. Device tuning
  (deadzones, steering smoothing) acts before `bus.inputs`, so it is already
  inside the bytes and replay needs none of it. An analog-read gun's aim is two
  analog channels, so it is recorded too (a counter-read gun's is not: see
  above). `remodel recording to-tour` writes a tour
  line (spines, scenes); `from-tour` makes a recording from one.
- **`e` lines**: the wall offset (for live replay) and the game frame (for
  exact replay). Names are the stress runner's actions plus `save`, `load`,
  `window`, `fullscreen`, `photo open|close`, `cheat`.
- **`h` lines** every 600 frames (about 10 s; `--hash-every N`) and at `x`
  (a load ends the recording, with its `x` line, rather than getting an `h`): 58 lines for 10 minutes.
- **Size, 10 min (34 500 frames).** A steering stick that moves every frame
  gives about 35 000 `i` lines of ~40 bytes: ~1.4 MB text, ~150 KB gzipped;
  button-only games a few KB. Plus the start state (about 1 MB; more for 2B
  games). Events and hashes are noise. Total a few MB: fine on disk, too big
  to attach to an issue (the perf log alone, next to it, is the attachment).

## Determinism

**Guaranteed** (same build, ROM set, game version): the machine's state at
each frame follows from the start state and the per-frame bytes. Therefore
these never change it: redraw pacing, `--exact` (pacing only,
`per_refresh`, main.rs:3062), catch-up and `owed` bursts, `--fast`, window
size and fullscreen, present mode, smooth motion, temporal AA, AA, render
resolution, shading, bloom, texture packs, and the native vs chip geometrizer
and interpreter vs JIT (same hashes, docs/uplift-studio.md "Tours").

**Not free, handled:**
- *Menu pause.* While the menu is open `emulate` returns before running frames
  (main.rs:3566-3580) and `epoch` follows the game; a pad press that opens the
  menu mid-loop stops before the frame runs (3631). Inputs are keyed by
  frame, so exact replay is unaffected; only wall offsets in live replay are.
- *EEPROM.* A power-on start with a kept `eeprom.bin` differs from factory.
  The recorder writes `eeprom factory` (and says so when the game's EEPROM
  is not factory, offering to store it as `NAME.eeprom`); `tour run` already
  forces factory. Operator-menu changes are inputs and land in EEPROM and
  hash deterministically.
- *Settings that change emulation*: the game `version` (clone), `run_ahead`
  (out of scope: the recorder warns and marks the recording not exact),
  cheats/pokes (`apply_holds`, main.rs:3667: events), operator menu and
  factory reset (inputs/events). The settings table gets a per-key
  `affects_machine` flag, default true for unknown keys so a new key is safe
  until reviewed; a change to a flagged key without an event is a recorder
  bug and aborts the recording.
- *Slots.* A slot load is copied into the recording (the user's slot file may
  change). A state saved by another build fails to load: replay says so.
- *Host-dependent, never compared*: audio output, wall times, GPU, refresh.
  Only live and matrix measure them.

**Divergence detection.** Replay checks each `h` as it reaches the frame and
the `x` line. A mismatch prints `diverged: frame F expected H got H2 (last
good G)`; exact mode exits 1; live mode flags the run `diverged` in its
summary and carries on. `remodel recording bisect` (later) replays from the
last good point with finer hashes.

## Recording in the player

**Built for power-on starts, inputs and hashes only.** `remodel-play --record
[NAME] [--hash-every N]` (resolved into `<data>/GAME/recordings/`, which is
`out/GAME/recordings/` in a source tree; default name `GAME-YYYYMMDD-HHMMSS`;
a name with a `/` is used as a path) turns `--perf-log` on and writes its
lines to the sidecar `NAME.perf.log`. The sampler is `rec::Rec::before_frame`
at the `before_frame` hook (`Player::emulate`, next to `--record-tour`'s), and
the file is written as it goes and flushed every 300 frames. It is refused
when the game would start with run-ahead above 0, in link or network play, or
from Continue or a slot (the run does not start, with the message). A state
loaded mid-session, or a cheat turned on, ends the recording there (`x FRAME -`)
with a message. EEPROM: the one the machine has at the first frame is stored as
`NAME.eeprom` and the header says `eeprom file NAME.eeprom`, unless it equals
the board's factory one (then `eeprom factory`, which also lets `to-tour` work);
`remodel replay` loads the file. Settings a game keeps outside the EEPROM
(`romset::Kept`, Daytona's among them) are not stored: the player warns, and a
replay of such a game starts from the factory ones.

The design as written before the build follows. The start: power-on factory writes `start power-on`; any other
start (Continue, quick resume, a slot) writes the state at the moment the
first recorded frame is about to run (`save_session`, once). The sampler sits at
`before_frame` (main.rs:3652), flushing every few seconds. Events are written
where the menu, settings, `saves.rs` and window handlers already act
(`set_menu`, the settings apply path). The header holds no names or paths
(as the `machine` line, main.rs:2152). A crash leaves a recording with no
`x`; the reader accepts it (last `h` is the end).

## Replay

1. **Exact** (built): `remodel replay FILE`, no window, no GPU. From `start`, runs frame
   by frame applying `i` lines and machine-affecting `e` lines (cheats),
   checks every `h`, prints frames, final hash, host speed and `ok` or
   `diverged`; exit 1 on divergence. Used as the regression check across
   builds, like `scene-verify` but from a person's play.
2. **Live**: `remodel-play --replay FILE --perf-log` in the real player at real
   speed. Inputs replace `apply_inputs` at the same call site, so the pacer and
   menu pause behave as in play. Events fire at their game frame
   (`--events frame`, default: comparable pictures) or at their recorded wall
   offset from the replay start (`--events wall`: comparable load, a 2 s
   menu is 2 s). Window, or a private headless sway with its own data dir
   (never the user's); exits after the last frame with the perf summary.
   Setting events go through the stress `Action` path (main.rs:3004), so a
   replayed "exact on" is the menu's.
3. **Matrix**: `remodel recording matrix FILE --vary KEY=A,B ...` runs live replay
   once per cell of the cross product (default cap 24), as separate processes
   one at a time under `tools/capped` and the `render` lock. Variants:
   `REMODEL_PRESENT` (fifo, mailbox, immediate), `--preset`, `--exact`,
   `--smooth`, `--run-ahead 0`, `--gpu-backend`, and refresh rate (headless
   sway output mode; on a real display only the current rate, other cells
   skipped with a note).

## Matrix output

A table to stdout, `out/GAME/recordings/NAME.matrix.tsv` (a row a cell) and
each cell's perf log in `NAME.matrix/CELL.perf.log`:

```
cell                       speed%  frames  gaps>1.5  worst gap ms  underruns  pitch min/mean  slow  diverged
present=fifo preset=orig    99.8   34500     3         41           0         0.99/1.00       2     no
```

Columns come from the existing `frame times` and `redraw gaps` summaries and
from the sound code's buffer counters, once printed as one line (`sound
underruns N, pitch min/mean/max`; new). Parsing is a small script in `tools/`
tested against a saved log. A diverged cell is a harness or determinism bug
and fails the matrix (exit 1) rather than being measured. Repeats of one cell
(`--repeat 3`) print the spread, so a difference can be told from noise.

## The perf-log file option

**Built.** (Before: `--perf-log` only printed, and the lines landed in
`play.log` with everything else.) One file of just the perf lines, unique per
run. Every perf line goes through `perf::emit`, which prints and writes the
file; the `perf log      PATH` line is printed when the file is opened and
again after the summaries.

- `--perf-log` (bare): as now, plus a copy of the perf lines in
  `<data>/perf/GAME-YYYYMMDD-HHMMSS.log` (UTC; `machine` header first; the
  path printed at start and exit; the last 20 kept).
- `--perf-log FILE` / `--perf-log=FILE`: that file (a value only if the next
  argument is not a flag).
- Recordings write `NAME.perf.log` (built); replays `NAME.live-STAMP.perf.log`.
- Only the default-named files are rotated; the 20 newest `*.log` in `<data>/perf/` are kept.
- Mechanism: perf.rs prints through a few `println!` sites; route them
  through one function that also writes the file. `log.rs` (whole session)
  is untouched.

## Makefile targets

```
record: ## Play GAME= and record it to out/GAME/recordings/NAME.rmrec (RECORD_NAME=, HASH_EVERY=; START=resume|slotN comes with stage 5): inputs per frame, state hashes and the perf log (player events come with stage 6); not committed
replay: release ## Replay RECORDING= exactly, no window, checking its state hashes (exit 1 on divergence)
replay-live: release ## Replay RECORDING= in the player at real speed with --perf-log (EVENTS=frame|wall; HEADLESS=1 on a private sway)
replay-matrix: release ## Replay RECORDING= over VARY="present=fifo,mailbox preset=original,fast" and print speed, gaps, underruns and pitch per cell (REPEAT=N)
replay-check: release ## Every recording under out/GAME/recordings/ replayed exactly: the regression check for emulation changes (skips with a note when there are none)
recordings: ## List out/GAME/recordings/: game, length, build, start, and whether the hashes still hold
perf-log: release ## Run GAME= for SECS= from a coin-start snapshot with --perf-log and print the log's path
```

`make check` does not need a user's recordings. A small committed fixture
(a `from-tour` recording of the bench input, hashes only, no ROM data) in
`crates/play/tests/` covers the reader, divergence check and matrix parser.

## CLI flags

```
remodel-play --record NAME | --hash-every N | --replay FILE
             --events frame|wall | --perf-log [FILE]
remodel replay FILE
remodel recording info|from-tour|to-tour|matrix|bisect FILE
```

Built: `remodel recording info FILE`; `remodel --game G recording from-tour TOUR
[--tours FILE] [--file OUT] [--hash HEX]` (or `--input SCRIPT recording
from-tour --frames N|--steps N --name NAME`: `--out` is taken by `run`'s
output folder, so the file option is `--file`); `remodel recording to-tour FILE
[--label NAME] [--file OUT]`. A tour with `from=` is expanded, its marks are
dropped with a note, and one that pokes is refused (a recording holds input
bytes only).

`--replay` ignores the real controls and the launcher's resume, and refuses
`--run-ahead N` > 0 and link play for now.

## Staged build plan

Stages 1 to 4 are **built**; the "Check" of each was run:

1. `--frames 600` left one file with a `machine` and a `frame times` line, two
   runs two files, `play.log` unchanged.
2. Tour to recording to tour is the identity for `bench`, `expert` and
   `characters` (Top Skater): the line `remodel recording to-tour` writes is the
   tour's inputs in the order of their first frame, as `--record-tour` writes
   them (`bench|600000000|coin-start` becomes
   `bench|600000000|coin1@1100-1104,start@1250-1254`), and doing it again
   changes nothing. Every prefix of a recording, and a set of malformed ones,
   read or give an error (unit tests in `recording.rs`).
3. The bench recording (`from-tour bench --hash 7f0275251269648e`) replays to
   `7f0275251269648e`, the topskatr line of `tools/expected-hashes.txt`, in 2.4
   s; a recording flipped at one `i` line reports `diverged` with the window
   (`last good frame 1200, so it went wrong in frames 1200..1800` for a change
   at frame 1250).
4. `--input coin-start --frames 3000 --fast --record x --record-tour t` replays
   to the same final hash, and `recording to-tour` gives the line
   `--record-tour` wrote (`y|3000f|coin1@1100-1104,start@1250-1254`).

1. **Perf-log file.** `--perf-log [FILE]`, timestamped default, `make perf-log`.
   Check: a `--frames 600` run leaves one file with a `machine` and a `frame
   times` line; two runs, two files; `play.log` unchanged.
2. **Format and reader** (a `recording` module, `recording info/from-tour/to-tour`).
   Check: tour -> recording -> tour is the identity for the bench and Top Skater
   tours; truncated and malformed files give errors, not panics.
3. **Exact replay** (`remodel replay`, `make replay`, `replay-check`). Check: the
   bench recording ends on its line in `tools/expected-hashes.txt`; one flipped
   `i` line gives `diverged` with the right 600-frame window.
4. **Recording in the player**, power-on, inputs and hashes only. Check: `--input
   coin-start --frames 3000 --record x` replays (stage 3) to the same hash and
   its inputs equal `--record-tour`'s for the same run.
5. **Start states and loads.** Continue, quick resume, slots, mid-session load.
   Check: record from a quick save made with `--frames`; one with a mid-session
   load replays exactly.
6. **Player events** (`e` lines, replay through `stress::Action`). Check:
   `--stress-settings 7 --record` replays exactly, and its live replay ends with
   the same settings dump.
7. **Live replay** (frame and wall timing, headless-sway helper). Check: a bench
   recording runs at 100% speed to the same final hash; wall-timed events land
   within a refresh of their recorded time; a diverged run is flagged.
8. **Matrix** (`recording matrix`, TSV, sound counters line). Check: a 2x2 matrix
   on a 20 s recording gives four rows with four logs, equal hashes, and a
   repeat spread printed.
9. **Later**: `recording bisect`; `recording pack` (header, events, hashes and
   perf log, no state) for an issue.

## Open questions

- Text with raw bytes per changed frame (1.4 MB per 10 min of steering) or a
  binary delta form (~100 KB)? **Decided: text** for readability; revisit for
  hour-long sessions. Gzip when a gzip crate is a dependency anyway.
- ROM-set identity in the header: reuse what the saves carry, or a hash of file
  names and sizes?
- EEPROM: refuse a non-factory power-on start, or store the EEPROM with the
  recording (replays the user's coins, bigger and less comparable)? **Decided:
  keep the user's EEPROM** as `NAME.eeprom` (only when it differs from factory);
  a replay loads it.
- Settings a game keeps outside the EEPROM (Daytona's kept file) are not stored
  with a recording yet: store them as a sidecar like the EEPROM, or refuse?
- Live replay when the menu was open: replay the pause (wall) or skip it
  (frame)? Both are offered; frame is the matrix default for comparability.
- Refresh-rate variants: only a headless sway can change the rate. Enough, or
  does the player need a flag feeding the pacer a stated refresh?
- Sound on a headless sway: a null sink with a fixed clock, or read the sound
  code's counters with no device? Pitch and underruns need one of them.
- Is replaying photo mode worth it (it pauses the game, only wall timing)?
- Should `make check` run `replay-check` on a user's recordings when present?
  Default proposed: report, do not fail.
