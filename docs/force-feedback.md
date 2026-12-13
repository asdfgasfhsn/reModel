# Force feedback: design note (issue #25)

Status: sections 1 to 5 are research and design (2026-12-10); stage 1, pad
rumble, is built (section 6). Each claim carries a confidence marker: **[observed]** from our
own scripted runs, **[code]** read in our own code or docs, **[src]** read in
a dependency's source at the version in `Cargo.lock`, **[doc]** from an
official host-API page, **[unconfirmed]** a hypothesis or not checked.

## 1. What the games send

The CPU talks to the cabinet's drive board through the I/O chip: a command
byte is written to I/O register 4 (`0x1C00008`) on 2A/2B/2C boards, or
register 17 on the original Model 2 board, and a reply byte is read from
register 3 (`0x1C00006`) [code: `crates/model2/src/bus.rs`, `io_reg_write`
and `io_write32_m2`]. The existing `model2::drive` module already takes the
byte and answers as a healthy board [code: `crates/model2/src/drive.rs`];
only `stcc` and `indy500` use `DriveBoard::Wheel`, which keeps the last
eight commands [code: `crates/romset/src/games/{stcc,indy500}.rs`]. `daytona`
and `srallyc` have `drive_board: None`: the byte is written and dropped.

Method: a temporary `eprintln!` of (frame, command, steering, gas, brake) at
those two write sites (removed again; the tree has no code changes), and
scripted runs with `--input coin-start,gas/throttle=0xff@2300-9000` plus
steering held at `0xA0`, `0x70`, `0xB0`, `0x20` and `0xE0` over ranges of
frames (`0x80` centre, so `0x20` is a hard turn one way and `0xE0` the other).
About 1.5 G steps, 8,500-10,400 frames each. Counts below are from those
runs only; the car mostly drove into walls, so they say what is sent while
steering and crashing, not a clean-lap profile. What a byte does on the real
board is **[unconfirmed]** throughout: nothing here was measured on a cabinet.

| Set | Output | Rate | Observed |
|---|---|---|---|
| `stcc` | wheel board, reg 4 | exactly 1 write per frame (10,327 of 10,327 frames) [observed] | Boot `0x00`, then `0x30` attract/menus, `0x34` select screens, `0x38` racing and centred (about 40% of race frames). While racing `0x51`-`0x57` and `0x61`-`0x67` interleaved with `0x38`. |
| `indy500` | wheel board, reg 4 | 1 per frame (8,470 frames; one frame with 2) [observed] | Menus: a repeating cycle `0xA0`, `0x35`, `0xB0` every 4 frames (a calibration or self-test sequence, **[unconfirmed]**), `0x30`, `0x40`. Racing: `0x50`-`0x54` and `0x60`-`0x64`. |
| `srallyc` | reg 4, no board modelled | 1 per frame (10,275 writes) [observed] | Idle `0xC0` (most frequent in a centred race), `0x00` and `0x7E` in boot and menus, `0xC1`-`0xCF` and `0x80`-`0x91` while racing. |
| `daytona` | reg 17, no board modelled | sparse: 62 writes in 8,986 frames, 113 in a second run [observed] | `0x01` idle, `0x03` at boot, `0x38`-`0x3C`, `0x52`/`0x53`/`0x42` around race start, then slow staircases `0x20`-`0x27` in steps of one every 8-20 frames while the wheel was held over, and `0x39`/`0x3A`/`0x53` toggles. Not per-frame, so a different kind of protocol (a queue: `docs/games/daytona.md`) |
| `manxtt` | motion slider platform, reg 4 | 1 per frame (10,297 writes) [observed] | `0x3D` start-up check, then 1,500 changes over a run drawn from ~12 high-nibble values (`0xAB`, `0xC9`, `0xD7`, `0xDF`, `0xE?`...). This moves the cabin (lean), not a wheel. |
| `skisuprg` | ski platform | per frame | platform commands (`docs/games/skisuprg.md`), not force feedback [code] |
| `sgt24h`, `overrev` | none: no drive board; writes go to `0x1C0000A`/`0x1C00008` (lamps, **[unconfirmed]**) | | `sgt24h` has a STEERING FORCE setting that writes no command with type A [code: `docs/games/sgt24h.md`] |
| `motoraid`, `waverunr` | writes `0x1C00008`; target unknown | | [code] docs: lamps or valves, **[unconfirmed]** |

### The wheel protocol (`stcc`, `indy500`)

Steering held to one side in a race (frames 3,900-6,500 of the run, the
wheel counted as left, centre or right when written) gave, for `stcc`:

- wheel held left (`0x20`): `0x61`-`0x67` (`0x6x`) 601 writes, `0x38` 242;
- wheel held right (`0xE0`): `0x51`-`0x57` (`0x5x`) 601 writes, `0x38` 230;
- centred: mostly `0x38`, with `0x34` and a few `0x6x`/`0x5x`.

`indy500` is the same split: left gave `0x61`-`0x64`, right `0x51`-`0x54`
(the 4-bit high nibble tells the side, the low 3 bits a level 0-7).

Reading **[unconfirmed]**: high nibble `0x5` and `0x6` are a direction, the
low three bits a strength, `0x38` (bit 3 set) "enabled, no force", `0x30`
and `0x34` mode values for menus. Whether `0x5x` pushes left or right, and
whether the level is a constant force, a spring towards centre or a
slip/skid effect, was not determined: with the wheel held at the extreme the
level varied 1-7 from frame to frame and was not a function of the wheel
position alone (it also moved with the car's state: crashes and speed).
Counts at the extreme (`stcc`, left): level 1: 107, 2: 70, 7: 53, 4: 48,
3: 42, 6: 23, 5: 16 [observed]. The next experiment is steering plus a
read-back of the game's car state, or a run with the car held straight
against a wall.

`srallyc` looks like the same family with other numbers: left gave
`0x84`-`0x91`, right `0xC0`-`0xCF` (bit 6 the side, low bits a level),
`0xC0` idle [observed; interpretation **[unconfirmed]**].

Not seen in any run: a separate "collision" or "off-road" opcode that is
clearly distinct from the level. Rapid alternation `0x38`/`0x61` every 3-10
frames (`stcc` frames 4,072-4,302, wheel centred) looks like a pulsed effect,
**[unconfirmed]** whether that is road bumps or the start-line collision.

## 2. Proposed mapping

Keep the decode in `model2::drive` (generic, testable, saved with the
state), and give the player a small `Feedback` value per frame: `{ side:
-1/0/+1, level: 0..1, pulsed: bool }`.

1. Wheel-capable device: a **constant force** on the steering axis,
   direction from the side, magnitude `level/7 * gain`, plus a mild
   **spring** centring when the game is in `0x38`. The game is likely to be
   feeding force every frame, so the host effect is updated at 60 Hz.
2. Rumble-only pad: weak motor = `level`, strong motor = `level` when the
   value jumps by 3 or more in one frame (a bump/impact), none in menus.
   Decay 100 ms so a single-frame command is felt.
3. Menus/attract (`0x30`/`0x34`): off. A setting that makes the whole thing
   a no-op while the game is paused or in the Esc panel.

Which of these is "right" is **[unconfirmed]**: only a wheel plus the real
cabinet's behaviour can say whether a `0x6x` is a push or a damper.

## 3. Host side

- **gilrs 0.11.2 / gilrs-core 0.6.8** (already a dependency, `Cargo.lock`
  lines 1124-1145; used by `crates/play`). Its effect model is only
  `Weak { magnitude }` and `Strong { magnitude }` motors [src: gilrs
  `src/ff/base_effect.rs:12-20`]. Linux: the backend uploads one `FF_RUMBLE`
  effect and rewrites it [src: gilrs-core `src/platform/linux/ff.rs:27,57,124`];
  a device counts as FF-capable only if it advertises `FF_SQUARE`,
  `FF_TRIANGLE`, `FF_SINE` and `FF_GAIN` [src: `.../linux/gamepad.rs:703-716`]
  (so a wheel offering only constant/spring may be reported as unsupported,
  **[unconfirmed]**, needs a wheel). Windows: default feature is `wgi`
  [src: `Cargo.toml:40`], whose backend calls
  `GamepadVibration` via `SetVibration` [src: `.../windows_wgi/ff.rs:24`]; the
  `xinput` backend calls `XInput set_state(strong, weak)` [src:
  `.../windows_xinput/ff.rs:24`]. macOS: `set_ff_state` is an empty function
  [src: `.../macos/ff.rs:16`]. Verdict: rumble-only on Linux/Windows, none on
  macOS; no constant force or spring.
- **Linux evdev FF**: the kernel documents constant, periodic, rumble,
  spring, friction, damper, inertia and ramp effects, uploaded with
  `EVIOCSFF` and played by writing an `EV_FF` event, effects bound to the
  file descriptor that uploaded them [doc: kernel.org input/ff.html]. That is
  what a wheel needs and gilrs does not use; it would be a small extra
  backend on `/dev/input/event*` (via `libc`/`nix`, both already in gilrs-core's
  tree) or the `evdev` crate. [doc]
- **Windows**: XInput has two motors, 0-65535 each, via `XInputSetState`
  [doc: learn.microsoft.com/windows/win32/xinput/getting-started-with-xinput]:
  rumble-only. Wheels are exposed through `Windows.Gaming.Input.ForceFeedback`
  (`ForceFeedbackMotor`, with load/stop/pause and a master gain)
  [doc: learn.microsoft.com/uwp/api/windows.gaming.input.forcefeedback.forcefeedbackmotor];
  I did not verify the list of effect classes (constant, condition) from the
  official page, and DirectInput's pages returned 404 in this session:
  DirectInput FFB is **[unconfirmed]** here (from memory: it handles older
  wheels better than WGI).
- **SDL haptics**: SDL3 lists `SDL_HAPTIC_CONSTANT`, `SPRING`, `DAMPER` and
  `LEFTRIGHT` and a simple rumble path (`SDL_InitHapticRumble`,
  `SDL_PlayHapticRumble`) [doc: wiki.libsdl.org/SDL3/CategoryHaptic]. It
  covers all three desktop OSes with one API, but adds a C library (SDL) and a
  second gamepad stack beside gilrs. Dependency weight not measured.

### Recommendation

1. Stage 1: pad rumble through gilrs, which is already linked, on Linux and
   Windows. Small, no new dependency, testable by API-call success here.
2. Stage 2 (needs someone with a wheel): constant force and spring on
   Linux through evdev FF and on Windows through the WGI/DirectInput route,
   behind the same `Feedback` value. SDL is the alternative if one code path
   is wanted over two, at the cost of a C dependency. Decide after a tester
   confirms what their wheel exposes.

## 4. Settings (proposed)

`force_feedback`: `off` (default), `rumble` (pads), `wheel` (later);
`ff_gain` 0-100%; `ff_device` (auto: the pad driving the cabinet); `ff_menus`
off. Per-game override because the level scales differ by game. Off by
default: nothing is sent to a device unless asked.

## 5. What only a wheel can test

- Whether a wheel advertises constant/spring and gilrs rejects it (Linux
  `test_ff` above).
- Sign and scale of `0x5x`/`0x6x` and `srallyc`'s `0x8x`/`0xCx`.
- Whether `daytona`'s sparse stream is an effect list and what the
  `0x20`-`0x27` staircase does.
- Latency and feel of a 60 Hz updated constant force; clipping; the
  centring spring in menus.
- Whether DirectInput or WGI is better for common wheels.

Pad rumble can be checked here only to the extent that the API calls return
without error.

## 6. Stage 1: pad rumble (built)

Off by default; `force_feedback = rumble` and `ff_gain` in the settings
(per game or for all games), `--force-feedback`, `--ff-gain` and
`--ff-log FILE` on the command line; how to use it is in docs/play.md,
"Rumble". The pieces:

- `crates/romset/src/feedback.rs`: `Feedback { strength 0..1, side -1..1 or
  none, pulse }` and `FfProtocol::{Wheel, Rally, Daytona}` with each game's
  byte decoding (the per-game data: `Game::force_feedback` in
  `crates/romset/src/games/`). A byte not decoded makes no rumble.
- `Bus::ff_tap` (`crates/model2/src/bus.rs`): when a player switches it on,
  the command bytes written to the drive register (4, or 17 on the original
  board) are pushed to it, for games with a drive board model and those
  without. Not machine state: never saved or hashed, `None` outside the
  player's rumble, so emulation and the state hashes do not change.
- `crates/play/src/ff.rs`: `motors` (Feedback to two motor magnitudes: gain,
  side, clamping), `Driver` (per-frame state: levels held, pulses of 6
  frames, pause), `Output` (two long-lived infinite gilrs effects, strong
  and weak, driven by `set_gain` when the value changed) and `Run`.
  `FAMILY_GAINS` is the table of per-controller-family multipliers (one row
  per family by vendor/product id or name part; all 1.0 now).
- The player (`ff_start`, `ff_frame`, `ff_stop` in `crates/play/src/main.rs`):
  once per game frame after the frame ran; stopped in the paused branch (Esc
  menu, photo mode, launcher), in `leave_game` (which quitting calls) and on a
  pad disconnect event. The pad is seat 1's, else the last one used.

Decoding, all **[unconfirmed]** readings of the section 1 data:

| Protocol | Decoded | Not decoded (no rumble) |
|---|---|---|
| `Wheel` (`stcc`, `indy500`) | `0x5N`/`0x6N`, N = 1-7 (bit 3 clear): level N/7, side +1 for 5 and -1 for 6 (GUESS which is which; only seen that `0x6N` came with the wheel held left); `0x00`, `0x30`, `0x34`, `0x38`: none | everything else, e.g. `0xA0`, `0x35`, `0xB0`, `0x40`, `0x98` and the `indy500` `0x01`/`0x03` |
| `Rally` (`srallyc`) | `0xC0`-`0xCF`: right, level low nibble/15; `0x80`-`0x91`: left, level (cmd & 0x1F)/17 (GUESS that the low bits are the level; the `0x9x` scale is a guess); `0x00`, `0x7E`: none | `0xD0`-`0xDF` (seen, `0xDF` often), others |
| `Daytona` (`daytona`) | `0x20`-`0x27`: a pulse, strength (low 3 bits + 1)/8, no side (GUESS: a pulse); `0x01`, `0x03`: none | `0x38`-`0x3C`, `0x42`, `0x52`, `0x53`, `0x10`, `0x07` ... |

Motor mapping (a guess at what feels right): strength times gain, a
non-zero request raised to 25% (`MIN_LEVEL`, GUESS: small drive may not
start a motor and gilrs zeroes under 5%), both motors get it; a side turns
the motor of the other side down by half (left is the strong motor, right the
weak one). Pulses last 6 frames (about 100 ms, GUESS; gilrs updates every 50
ms). Gain: `ff_gain` (auto: 70 percent times the controller family's
multiplier; a judgement call, not from a source).

Scripted runs (no pad here, so `sink=none` or `off`; real rumble was not felt):
`--input coin-start,gas=0xff@2300-9000,...` and `--ff-log`, `--gpu-backend
vulkan` on a headless sway. In the `stcc` run, 6,472 command frames: `0x30`
2,839, `0x38` 2,056, `0x34` 734, `0x00` 610, `0x61` 183 ...; `daytona` sent a
single `0x27` pulse in a 9,500-frame run with the wheel held right from frame
4,500 (the staircase of section 1 did not repeat in the other runs: its
readings are the thinnest). Not tried with a real pad on Linux or Windows.

Built since: the menu rows (Rumble, Rumble strength, Test rumble on System
settings > Steering and rumble, docs/play.md "Rumble"). Not built: wheels (constant
force, spring), the trigger motors, slew limiting beyond the 6-frame pulse,
macOS rumble ("Later: macOS rumble", below).

### Host side, verified (2026-12-11, source reads of gilrs 0.11.2 / gilrs-core 0.6.8, the Linux kernel and SDL's public headers/drivers used as a hardware reference, Microsoft and Valve pages)

- gilrs' force feedback runs on a detached thread ticking every 50 ms: at
  most 20 updates a second, several `set_gain` calls in one tick collapse to
  the last, and a pulse set and cleared inside a tick is never played. A
  pulse is therefore at least 100 ms here. An effect's gain under 0.05 is
  zeroed (`effect_source.rs`). [src]
- There is no setter for a base effect's magnitude: the pattern is two
  long-lived effects (one strong, one weak, infinite) played once and driven
  by `set_gain`. Dropping an effect handle stops it. [src]
- gilrs' force feedback is on by default and the thread then sends zero
  rumble 20 times a second to every FF pad for the process's life. The player
  builds gilrs with `with_force_feedback(false)` unless some setting layer has
  `force_feedback = rumble`, so with the default nothing is sent. Once
  rumble has been used in a session the library's thread runs until the
  player quits: gilrs 0.11 has no way to stop it (`ff::server::run` is an
  unconditional loop and `Gilrs` has no `Drop`), so the second gilrs is built
  at most once per process and kept, and dropping it would only leak the
  thread, which keeps sending zero rumble, one more with each rebuild. A change of
  the setting applies at once: gilrs cannot switch it on later, so the first
  need (Rumble turned on in the menu, or Test rumble) builds a second gilrs
  with force feedback that only rumbles, leaving the player's own gilrs, pad
  ids and seats alone; the pad is found in it by name and UUID. A setting
  with rumble on at start-up builds the player's own gilrs with it. [src]
- Linux: gilrs uploads one `FF_RUMBLE` effect per pad and rewrites it each
  tick with a 100 ms length, so rumble stops within 100 ms of the process
  ending. `is_ff_supported` tests FF_SQUARE/TRIANGLE/SINE/GAIN, not
  FF_RUMBLE: a wheel offering only those could pass and then do nothing
  (inferred, not run). It opens the event node for writing: the seat's
  `uaccess` rule usually grants that, otherwise the `input` group
  (UNVERIFIED on a live pad). [src]
- Windows: the default gilrs backend is WGI (`SetVibration` on a
  `Windows.Gaming.Input.Gamepad`), the optional one XInput. WGI's
  `is_ff_supported` is a weak check, so the `ff` line logs what happened when
  the output was made, and a pad with no WGI gamepad object plays silent.
  Trigger motors are never driven. [src, doc]
- macOS: no rumble through gilrs; the setting is ignored and the `ff` line
  says so. [src]
- Strong is the left, low-frequency motor and weak the right, high-frequency
  one in the Linux drivers (xpad, hid-playstation, hid-nintendo), SDL's
  drivers and Microsoft's XInput page. 360 pads have 8-bit and Xbox One pads
  7-bit motor steps. [src, doc]
- Families: a DualSense on firmware before 2.24 may feel stronger than an
  Xbox pad at equal numbers (SDL halves it; 0.5 would match, opt-in, not the
  default; firmware is not visible through gilrs). Switch pads tested treat
  any non-zero level as on/off, and take writes at most every 30-50 ms.
  8BitDo pads in X-input mode go through xpad, in Switch mode have no rumble
  (UNVERIFIED for each model). [src]
- No source gives the smallest level or shortest pulse that is felt. The
  25% minimum level and 100 ms pulse are engineering guesses to tune on
  hardware. The 70% default gain is a judgement call. Xbox Accessibility
  Guideline 110 (off switch, strength slider) is why the feature is off by
  default with a range. [doc]
- Steam Input's handling of rumble from a non-Steam-API app is not in the
  pages read: UNVERIFIED, test with a Steam-launched build.

### Later: macOS rumble

The menu rows are greyed on macOS. gilrs-core 0.6.8's macOS `set_ff_state` is
empty, so nothing gilrs can do reaches the pad. A macOS route would bypass
gilrs: Apple's GameController framework has haptics (a controller's `haptics`
property, played through Core Haptics engines), driven from a macOS-only
module next to `ff::Output` with the same two-motor mapping. UNVERIFIED: not
read beyond the framework's public documentation, which pads expose haptics
there is not known, and it needs a Mac tester with a pad.

## Sources

Stage 1 host-side research: gilrs 0.11.2 (`ff/{mod,base_effect,effect_source,server,time}.rs`,
`gamepad.rs`), gilrs-core 0.6.8 (`platform/{linux,windows_wgi,windows_xinput,macos}`); kernel
`Documentation/input/ff.rst`, `drivers/input/ff-memless.c`, `drivers/input/joystick/xpad.c`,
`drivers/hid/hid-{playstation,sony,nintendo}.c`; SDL3's `include/SDL3/SDL_hints.h`,
`SDL_joystick.h` and `src/joystick/hidapi/SDL_hidapi_{ps4,ps5,switch,xbox360,xboxone}.c` as a
hardware reference; learn.microsoft.com pages for `XINPUT_VIBRATION`, `XInputSetState`,
`getting-started-with-xinput`, `Windows.Gaming.Input.GamepadVibration`, Xbox Accessibility
Guideline 110; partner.steamgames.com `ISteamInput`; local `/usr/lib/udev/rules.d/70-uaccess.rules`.


- gilrs 0.11.2 and gilrs-core 0.6.8, `~/.cargo/registry/src/index.crates.io-*`
  (files as cited above).
- https://www.kernel.org/doc/html/latest/input/ff.html
- https://learn.microsoft.com/en-us/windows/win32/xinput/getting-started-with-xinput
- https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.forcefeedback.forcefeedbackmotor
- https://wiki.libsdl.org/SDL3/CategoryHaptic
- Our runs: scripted `remodel --game G run` with a temporary log, scratch
  deleted.
