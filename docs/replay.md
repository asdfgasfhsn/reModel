# Record and replay

**Stages 1 to 7 are built** (see "Staged build plan": the perf-log file, the
recording format and reader, exact headless replay, recording in the player
with inputs and hashes only, start states and loads, player events, and live
replay). Stages 8 and 9 (the matrix, bisect and pack) are still design. File:line references are as of 0.18.7, from before the build. Open
questions are at the end.

What is built, in short:

```
make record GAME=topskatr                       # play from power-on; out/GAME/recordings/GAME-STAMP.rmrec
remodel-play --game G [--start-from resume|quick|slotN] --record NAME [--hash-every N]
remodel replay FILE.rmrec                       # headless, checks every hash; exit 1 on divergence
make replay RECORDING=FILE   make replay-check  # one / every recording under out/GAME/recordings/
remodel recording info FILE | from-tour TOUR | to-tour FILE
remodel-play --perf-log [FILE]                  # also writes <data>/perf/GAME-STAMP.log
make replay-live RECORDING=FILE [EVENTS=frame|wall]   # in the real player, at real speed, on a private headless sway
remodel-play --replay FILE [--events frame|wall]      # the same without the sway and its own data folder
```

Code: `crates/model2/src/recording.rs` (format, reader, tour conversion),
`crates/cli/src/recording_cmd.rs` and `replay.rs`, `crates/play/src/rec.rs`
(the player's recorder), `crates/play/src/live.rs` (the player's live replay,
its glue is `Play::live_*` in `main.rs`), `tools/headless-sway`,
`crates/play/src/perf.rs` (`emit`, the file).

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
text only for now. Sidecars (built): the starting state and every state
loaded mid-session as side files `NAME.start.save`, `NAME.load1.save`,
`NAME.load2.save`, ... (so listing recordings never reads a state), the
EEPROM `NAME.eeprom`, and `NAME.perf.log`. Text, not
binary: greppable, diffable, an agent can cut it, the tours are text, and it is
small beside the state file. The first line carries the version: 1 for what stages 1 to 4 wrote
(power-on, no loads), 2 when a start state or an `l` line is in the file, 3
when a `cheat` event is. The writer says the lowest version that holds the
file (the player patches the digit in place the moment the first state is
loaded or the first cheat event is written), so a power-on recording with no
cheat made now still reads in 0.19.0; one with a start state or a load says 2
and 0.19.0 refuses it with its "this build reads version 1" message; one with a
cheat says 3 and a stage 5 build refuses it the same way (it would otherwise
replay without the cheat and report a divergence). This build reads 1 to 3; a
`start state` or an `l` line in a version 1 file, a `cheat` event below version
3, or a version 4, is an error naming the versions it reads. Every other event is
in any version, since an older reader carries it and an exact replay ignores it.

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
e 12.412 f 701 menu open                   # wall s since the player started, game frame, event
e 12.900 f 701 set exact=true
e 14.001 f 701 menu close
e 40.2 f 2310 save slot=3
e 55.0 f 2310 load                         # the event; the state itself is the `l` line
l 2310 NAME.load1.save frame 1800 hash 7f02...   # a state loaded as frame 2310 was to run
e 55.1 f 1800 cheat hold-clock=on          # the cheats the loaded state has on, at its frame
e 61.8 f 3550 window 1280x720
e 70.0 f 4000 cheat hold-clock=off
h 600 7f0275251269648e                     # state hash as frame F starts
x 34500 7f.. wall 600.3                    # end: last frame, hash, wall seconds
```

As built:

- `timing N` in the header: the revision of the game's timing, for boards
  where it has changed (Model 2A: 1). A recording whose revision isn't this
  build's is refused with the reason, not replayed to a divergence.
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

- **Start state** (built): `start state FILE frame F hash H`, FILE a plain
  file name beside the recording (a `/`, a `\`, or a leading `.` is an error,
  so a recording cannot point a replay at another folder), F the game frame
  the machine is at after loading it, H its `Bus::state_hash` then. The file is
  a normal save file (`model2::save_session`, no sound boards: a replay has
  none), written by the recorder from the machine as the first frame is about
  to run, not copied from the player's slot: so a recording is self-contained
  whatever happens to `quick.save` or `resume.save`, and it is the same format
  the save slots use, not a second one. Start from Continue, the quick save, a
  slot or `--scene` gives the same thing, since they all end as a loaded
  machine. A state with cheats on is refused (a recording holds no pokes).
  Replay loads it, checks F and H (an error naming the file otherwise: a
  damaged file, or a state this build's loading reads differently) and counts
  that as one hash checked.
- **`l AT FILE frame F hash H`** (built): a state was loaded while playing, as
  frame AT was about to run. FILE, F and H are as for the start state. The
  player detects it two ways: `load_file` notes it, and a game frame that does
  not follow the one before does too, so a load to the very frame it was at, or
  by some other path, is still caught. The recorder writes the machine as it
  is at that moment (the same `save_session`), not the slot file. A load starts
  a new part: the frame numbers of the `i`, `h` and `e` lines after it are the
  loaded game's own and may be lower than before, so they only have to
  increase within a part, never reach below F, and the lines before an `l`
  never reach past AT. The first line after an `l` is an `i` line (the bytes it
  ran with are written again whatever they were). The part before has no `h`
  line for AT. Replay runs a part until the machine is about to run AT, loads
  FILE, checks F and H, and goes on; `x`'s frame is the last part's.
  Cost: one state file, about 1 MB for Top Skater, per load: a session that
  quick-loads a hundred times is 100 MB. (Reuse of identical states is a later
  optimisation, if it is ever needed.)
- **`i` lines** are the bytes the machine ran frame F with, written when they
  differ from the frame before (`Recorder` already tracks this, input.rs:209).
  Raw bytes, not the tour's `name@from-to` terms: no controls table is
  needed and a changed control map cannot alter meaning. Device tuning
  (deadzones, steering smoothing) acts before `bus.inputs`, so it is already
  inside the bytes and replay needs none of it. An analog-read gun's aim is two
  analog channels, so it is recorded too (a counter-read gun's is not: see
  above). `remodel recording to-tour` writes a tour
  line (spines, scenes); `from-tour` makes a recording from one.
- **`e` lines** (built, stage 6): `e WALL f FRAME TEXT`, the wall seconds since
  the player started (for live replay) and the game frame the machine was about to
  run (for exact replay). The header's `first-frame-wall SECS` (stage 7) says
  when the first frame ran on that clock, so a live replay can start its own at
  the first frame: an event is due `WALL - first-frame-wall` seconds after it
  (a recording made before stage 7 has none, and counts from 0, so its events
  come late by the player's start-up time). The text is one event, in a small vocabulary shared
  with `stress::Action` (`Action::events`, `Action::from_event`), and is safe
  inside a line: values are percent-escaped (whitespace, `#`, `%` and control
  characters as `%XX`), so a ` #` never starts a comment in one.

  | Event | Meaning | Exact replay |
  |---|---|---|
  | `cheat NAME=on` / `=off` | a cheat of the game's poke table, by its name | **applied** |
  | `menu open` / `menu close` | the Esc menu (the game pauses) | carried, ignored |
  | `set KEY=VALUE` | a setting of the running game changed (one line a key that came out different, so a preset is its keys) | carried, ignored |
  | `fullscreen on` / `off`, `window WxH` | the window | carried, ignored |
  | `save slot=N` | a state saved (0 is the quick save) | carried, ignored |
  | `load` | a state loaded; the state is the `l` line | carried, ignored |
  | `reset` | the game started again from power-on (the next frame is an `l` line) | carried, ignored |
  | a name this build does not know | from a newer build | carried, ignored, counted |

  **Machine or host.** Only a cheat changes the machine: its value is written
  into RAM before each frame, after the frame's hash is taken (`Bus::apply_holds`),
  so an exact replay applies each `cheat` line when the machine reaches its frame
  and holds the set until the next one. Everything else leaves the machine's state
  alone, which is why exact replay ignores it: the menu pauses the game, and frames
  are keyed by the game's frame; the game's controls settings (deadzones, steering
  smoothing, ...) act before `bus.inputs`, so they are in the `i` bytes already;
  picture, sound and window settings never reach the machine; and a save or load is
  the `l` line's business. `run_ahead` is a setting that would matter, and is the
  one a recording refuses: turning it on (above 0) ends the recording, since a replay
  does not reproduce it. A part (the start, and each load) begins with the cheats
  its state has on as `cheat NAME=on` events at its frame, and replay clears the
  cheats at each part start, so a cheat survives a load only if the state had it.
  A reader rejects a known event that is malformed (`cheat NAME`, `window 1280`,
  `set exact`), and an event whose frame is before its part's start, goes back
  within a part, or is later than the load that ends the part.
- **`h` lines** every 600 frames (about 10 s; `--hash-every N`) and at `x`: 58 lines for 10 minutes.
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
- *Settings that change emulation* (settled in stage 6): the game `version`
  (clone) and `free_play` and the geometrizer (`geo`) act when a game starts, so
  a session never changes them; `run_ahead` is refused (turning it on ends the
  recording); cheats/pokes are `cheat` events, which exact replay applies;
  operator menu and factory reset are inputs and a restart (`reset`, then an
  `l` line). Every other setting is picture, sound, window or control tuning
  that acts before `bus.inputs`, so it is carried as a `set` event and ignored
  by exact replay. No per-key flag was needed: a new key that reached the
  machine would have to be a new event kind, which is a format version.
- *Slots.* A slot load is kept in the recording as the machine's own state
  (the user's slot file may change; built). A state saved by another build fails to load: replay says so.
- *Host-dependent, never compared*: audio output, wall times, GPU, refresh.
  Only live and matrix measure them.

**Divergence detection.** Replay checks each `h` as it reaches the frame and
the `x` line. A mismatch prints `diverged: frame F expected H got H2 (last
good G)`; exact mode exits 1; live mode flags the run `diverged` in its
summary and carries on. `remodel recording bisect` (later) replays from the
last good point with finer hashes.

## Recording in the player

**Built: inputs and hashes, from power-on or a saved state, loads included.** `remodel-play --record
[NAME] [--hash-every N]` (resolved into `<data>/GAME/recordings/`, which is
`out/GAME/recordings/` in a source tree; default name `GAME-YYYYMMDD-HHMMSS`;
a name with a `/` is used as a path) turns `--perf-log` on and writes its
lines to the sidecar `NAME.perf.log`. The sampler is `rec::Rec::before_frame`
at the `before_frame` hook (`Player::emulate`, next to `--record-tour`'s), and
the file is written as it goes and flushed every 300 frames. It is refused
when the game would start with run-ahead above 0, or in link or network play. Stage 6 adds the events above: the player writes them from the places the menu, the settings
path (`use_values`, which the stress runner and the menu share), `set_prefs`, `resize`, the cheat toggle,
`save_slot`, `load_file` and the resets already act (`Rec::event`); an event
that comes after a state was loaded, before the frame that writes its `l`
line, waits for the line and belongs to the new part. A cheat is
no longer an end: the cheats on at the first frame (a start state that had them) and after each load are
written as events, and turning run-ahead on ends the recording instead. Stage 5: `--start-from resume|quick|slotN` (Continue, the quick
save, a slot; `make record START=`) starts the game from a state and the recording
keeps that state as `NAME.start.save`; a state loaded mid-session (F9, the menu,
the pad's quick load) is kept as `NAME.loadN.save` with an `l` line and the
recording goes on, so a session with many loads replays as it was played.
The launcher's Continue is the same start; a recording needs `--game` for now. EEPROM: the one the machine has at the first frame is stored as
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

1. **Exact** (built): `remodel replay FILE`, no window, no GPU. From `start`
   (power-on, or the state file loaded and checked), runs frame
   by frame applying `i` lines, loading each `l` line's state where the
   recording loaded it, and machine-affecting `e` lines (cheats),
   checks every `h`, prints frames, final hash, host speed and `ok` or
   `diverged`; exit 1 on divergence. Used as the regression check across
   builds, like `scene-verify` but from a person's play.
2. **Live** (built, stage 7): `remodel-play --replay FILE [--events frame|wall]`
   (`make replay-live RECORDING=FILE`) plays the recording in the real player,
   with its window, renderer, sound, pacing and menu, so a perf problem is
   reproduced without playing. `--replay` takes the game from the recording,
   starts it with the recording's EEPROM (none of the player's own settings,
   free play or calibration), loads its start state and the states it loaded,
   and checks each against the recording; turns `--perf-log` on, to
   `NAME.live-STAMP.perf.log` beside the recording; and refuses run-ahead, link
   play and a recording that ends after a number of instructions (a bench
   tour: `remodel replay` runs those). It replaces `apply_inputs` at the same
   call site (`Play::live_step`), so the pacer and menu pause behave as in
   play: the frame's hash is checked, then its cheats and (frame timing) host
   events, then its input bytes written to the bus. Real keys and pads are
   ignored. The player's pacing is the player's own: on a 60 Hz output it
   follows the display and runs the game at 60 frames a second, about 104% of
   the arcade (`--exact` paces at 57.5; the recording's own settings events
   are replayed, so a recording made with `exact` on keeps it).

   Host events go through `stress::Action` (`Play::apply_action`, the same code
   `--stress-settings` uses), so a replayed `set exact=true` is the menu's. Two
   timings, `--events` (also `--replay-timing`):

   - **frame** (default): each event happens as the machine reaches the game
     frame it was recorded at, whatever the speed: the same pictures every run.
     The pause of an open menu is skipped: `menu open` and `menu close` are not
     replayed (counted in the summary), so the settings changed inside the menu
     still land and the run is shorter than the session was.
   - **wall**: each event happens its recorded time after the first frame (a
     redraw looks at the clock), so a 2 s menu is 2 s with the game paused and
     the load on the machine is the session's. Each event is printed and goes
     in the perf log as `replay event f FRAME TEXT (recorded S s, applied S s,
     +N ms)`, and the summary gives the average and worst lateness.

   Cheats are the machine's, so both timings apply them at their frame. Saves,
   loads (the `l` line is the load), resets and events this build does not know
   are carried and counted. A load is made where the recording made it (the
   part is run out, the state loaded through the player's own `load_file`, its
   frame and hash checked: a state that does not match ends the replay as
   failed).

   Divergence: every `h` is checked as the machine reaches its frame, and `x`
   at the end. A wrong hash prints `replay diverged: frame F expected H got H2;
   last good frame G, so it went wrong in frames G..F` (to `play.log` and the
   perf log), the run goes on, and the summary says `result diverged: ...` and
   the player exits with 1 (`make` then says `Error 1`). A clean run ends
   `result ok`. Summary lines, in the perf log too: frames and time (and how
   much was spent with the menu open), the speed as a share of the arcade's
   while running, the final state hash and hashes checked, events applied,
   cheats, carried, menu events skipped, and the wall-timed lateness.

   **Where it runs.** `--replay` changes and saves settings, so it refuses to run
   in the data folder you play with (`out/` in a source tree, or the platform's
   with no `XDG_DATA_HOME`) unless told with `--replay-here`. `make replay-live`
   runs it through `tools/headless-sway`: a private headless sway (`WLR_BACKENDS=headless`, one
   1920x1080@60 output, `SWAY_MODE=WxH@HZ` changes it), the player started from a
   scratch folder with an `XDG_DATA_HOME` of its own, under `timeout` (`SECS`,
   default 300) and `tools/capped`, and sway stopped by its PID when the command
   ends; nothing is left on the desktop and no Hyprland workspace is touched. The
   run is as long as the recording (a 10 minute one is 10 minutes), takes the
   `render` lock, and is a real-time GPU run, so keep agent runs short.
   A direct run: `XDG_DATA_HOME=DIR remodel-play --rom rom --replay FILE`
   from a folder with no `out/`.
   The headless sway has no input devices, and the player sees none of the
   machine's gamepads (`bwrap`, from bubblewrap, hides them), so a pad in
   somebody's hands cannot join in; `make replay-live` keeps the sound devices
   (`-s`), whose clock is part of what it times. To drive a player's mouse there,
   `tools/headless-pointer` makes a virtual pointer and plays a timed script
   of moves, presses and wheel notches (`--help`); it refuses any display
   headless-sway did not make:
   `tools/headless-sway -- $PWD/tools/headless-pointer "4:abs 960 540;4.5:down;5:up" $PWD/tools/capped PLAYER ARGS`.

3. **Matrix (design, not built)**: `remodel recording matrix FILE --vary KEY=A,B ...` runs live replay
   once per cell of the cross product (default cap 24), as separate processes
   one at a time under `tools/capped` and the `render` lock. Variants:
   `REMODEL_PRESENT` (fifo, mailbox, immediate), `--preset`, `--exact`,
   `--smooth`, `--run-ahead 0`, `--gpu-backend`, and refresh rate (headless
   sway output mode; on a real display only the current rate, other cells
   skipped with a note).

## Model 3 sets

Built 2027-01-02. `make record GAME=srally2`, `make replay`, `make
replay-check` and `make replay-live` take a Model 3 set as they take a Model 2
game; its recordings are in `out/model3/SET/recordings/`. The recorder
(`rec.rs`, its `Subject`) and the live replay (`live.rs`) are the same code;
`crates/play/src/m3/taped.rs` has the board's part, and
`crates/cli/src/m3_replay.rs` the headless replay. What differs:

- The first line says version 4 and the header has `board model3`.
- An `i` line has 13 bytes: the four bytes of switches (the cabinet's, the
  board's, the two players'), the DIP switches, and the eight dials. A gun's
  aim is two dials, so the gun games are recorded too.
- It always starts from a state, one made at power-on too (`start state
  NAME.start.save frame 0 ...`): the state holds the EEPROM, the backup memory
  and the clock, so there is no `eeprom` line and the cabinet's own settings
  are always the recording's. A replay writes nothing of the cabinet's.
- The states kept have the sound boards in them, so a replay in the player
  sounds as the game did.
- Start the game over is an `l` line: the new machine's state at frame 0.
- Only cheats are in the `e` lines. The menu's, settings' and window's events
  are not recorded, so `--events` is refused.
- Not with run-ahead or in link play (refused), as on Model 2.

The board reads nothing of the computer's own clock (*from the code*), which is
what lets a replay be exact. `make m3-replay-test` records three scripted games
in the hidden player (a race; a gun game with a save, a load and a restart; a
race with a cheat on) and replays each headless and in the player to the same
hashes, and checks that a recording with one input changed is caught.
*Confirmed (by running it, 2027-01-02).* No recording of a game played by hand
has been replayed yet.

## Matrix output (design, not built)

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
record: ## Play GAME= and record it to out/GAME/recordings/NAME.rmrec (RECORD_NAME=, HASH_EVERY=, START=resume|quick|slotN): inputs per frame, state hashes, player events and the perf log; not committed
replay: release ## Replay RECORDING= exactly, no window, checking its state hashes (exit 1 on divergence)
replay-live: ## Replay RECORDING= in the real player at real speed on a private headless sway with --perf-log (EVENTS=frame|wall, SWAY_MODE=WxH@HZ, SECS=, PLAY_ARGS); every hash checked, exit 1 on divergence (built)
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
remodel-play --start-from resume|quick|slotN | --record NAME | --hash-every N | --replay FILE
             --events frame|wall (or --replay-timing) | --replay-here | --perf-log [FILE]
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

`--replay` (built) ignores the real controls and the launcher's resume, and refuses
`--run-ahead N` > 0 and link play for now.

## Staged build plan

Stages 1 to 7 are **built**; the "Check" of each was run:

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
5. A quick save made with `--nav select+next@3 --frames 600` (the pad's quick
   save; frame 139). `--start-from quick --input coin1@200-204,start@300-304
   --frames 1200 --fast --record chk` wrote a recording starting `start state
   chk.start.save frame 139 hash 36f37ec6eb743ac6` (954 KB), and `remodel replay`
   ran its 1061 frames in 0.61 s (34x real time), checked 3 hashes (the state,
   the `h 600`, the end) and ended on the player's own final hash
   `ebb9d029bb2da24d`. A paced run with a mid-session save and two quick loads
   (`--nav select+next@3,select+prev@7,select+prev@9 --frames 1500 --record`)
   wrote two `l` lines and two state files, ended at frame 1500 and 1857
   frames run; it replayed in 1.4 s to the same final hash `6d33e9c76d0494e3`
   with 6 hashes checked. Changing the coin press at frame 900 (after both
   loads) reported `diverged: frame 1200 ... last good frame 600`; removing a
   state file is an error naming it. Unit tests cover a start state and loads
   round trip, version 1 files unchanged, malformed starts and loads and every
   prefix of such a file.

6. A `--stress-settings 7:300 --input coin-start --fast --record s6` run of 50 s
   (`make hidden-play`; Top Skater, 154 changes made) wrote 280 events (249 `set`, 16
   `window`, 8 `menu`, 7 `fullscreen`) and ended at frame 35675; `remodel replay`
   ran it in 31 s (20x real time) and checked 120 hashes to the player's own final hash
   `0f4aecdd0c0b84c7`: `ok`, with "0 applied (cheats), 280 carried and ignored".
   A cheat cannot be turned on by the stress runner, so cheats were checked against a
   tour that pokes: `ck|7000f|coin-start,poke=0x5830b0:0x0e10:w@5000-6499` ends on
   `42024fb3df9c2551` (the same tour without the poke on `292fe5b251a39f51`); the
   `from-tour` recording of the input with `cheat hold-clock=on` at frame 5000 and `=off` at
   6500 (version 3) replays to `42024fb3df9c2551`: `ok`, 2 applied. The settings half of
   the live replay Check, done without a live replay: a unit test replays the recorded
   `set` events of 4000 seeded stress steps (presets included) onto the settings the
   run began with and finds the same settings after each step
   (`recorded_set_events_reproduce_the_settings`). Unit tests also cover
   every event kind round trip, malformed `e` lines, percent-escaping against the
   comment rule, events across loads, the version rules (1, 2, 3, and 4 refused),
   every prefix of a file with events, and the recorder's event plumbing. Not run for
   real: a cheat toggled from the player's own menu (headless pad nav did not open it).

7. Live replay, on the headless sway helper, Top Skater, `make replay-live`
   (the numbers are one run each). *Bench input to the same hash at 100% speed:*
   the bench tour's input as frames (`--input coin-start recording from-tour
   --frames 3000 --hash 268f98db844ab7bd`, which is what `remodel replay` ends
   on) with `PLAY_ARGS=--exact`: 3000 frames in 52.13 s, `100.1% of the
   arcade's speed while running`, final hash `268f98db844ab7bd`, 1 hash checked,
   `result ok` (the same on the default pacing is the display's: on the sway's
   60 Hz output the game ran at 60 frames a second, 103% in the next run). *Wall
   timing:* a 40 s `--stress-settings 7:700` session (1025 frames, 99 events, the
   Esc menu open for 21.9 s of it) replayed with `--events wall` in 39.2 s with
   21.9 s of it the menu open, applied all 99 events with an average of 6.1 ms
   and at worst 14.7 ms after their recorded time (a refresh is 16.7 ms), and ended on
   the player's own final hash `b76f5d3477455cc9`; with `--events frame` it
   applied 97 and skipped the 2 menu events and ran in 17.8 s to the same hash.
   *A diverged run is flagged:* the bench recording with a wrong `h 1400` line and
   a 1500 frame end printed `replay diverged: frame 1400: expected
   0000000000000bad, got a6d201556c92c2be; last good frame 0` in `play.log` and
   the perf log, finished its frames, said `result diverged` and exited 1. *Loads
   and cheats:* a recording with a mid-session save and two quick loads (3 parts,
   1837 frames) replayed live in 32.05 s (99.6%) through its loads with 6 hashes
   checked, 0 wrong, to the player's own `11d2908bf8dc2d3a`; a recording with
   `cheat hold-clock` on at frame 1400 and off at 1600 ran live to the hash `remodel
   replay` gives, `485c875110144f5a`, with its 2 cheats applied. Unit tests in
   `live.rs` cover the frame and wall event selection, the menu skip, the
   cursor over parts and loads, hash flagging and the refusals.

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
5. **Start states and loads** (built). Continue, quick resume, slots, mid-session load.
   Built; check: record from a quick save made with `--frames`; one with a
   mid-session load replays exactly.
6. **Player events** (built). `e` lines, replay through `stress::Action`. Check:
   `--stress-settings 7 --record` replays exactly, and its live replay ends with
   the same settings dump (live replay is stage 7: its half is the unit test
   `recorded_set_events_reproduce_the_settings`, above).
7. **Live replay** (built; frame and wall timing, headless-sway helper). Check: a bench
   recording runs at 100% speed to the same final hash; wall-timed events land
   within a refresh of their recorded time; a diverged run is flagged.
8. **Matrix** (`recording matrix`, TSV, sound counters line). Check: a 2x2 matrix
   on a 20 s recording gives four rows with four logs, equal hashes, and a
   repeat spread printed.
9. **Later**: `recording bisect`; `recording pack` (header, events, hashes and
   perf log, no state) for an issue.

## Open questions

- A load costs a state file (about 1 MB for Top Skater, more for 2B games). A
  session of many quick loads is large; states could be shared by hash, or
  stored as a delta from the previous one. Not done: ask when a real session
  needs it.
- Photo mode (which pauses the game and steps it) is not recorded as events, and
  the operator menu is inputs. A `load` event does not say which slot (the state is
  in the `l` line); `load slot=N` is in the vocabulary for when a slot is worth naming.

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
  (frame)? **Decided: both are offered**, `--events frame|wall`; frame is the
  default (and the matrix's, for comparability).
- Refresh-rate variants: only a headless sway can change the rate. Enough, or
  does the player need a flag feeding the pacer a stated refresh?
- Sound on a headless sway: a null sink with a fixed clock, or read the sound
  code's counters with no device? Pitch and underruns need one of them.
- Is replaying photo mode worth it (it pauses the game, only wall timing)?
- Should `make check` run `replay-check` on a user's recordings when present?
  Default proposed: report, do not fail.
