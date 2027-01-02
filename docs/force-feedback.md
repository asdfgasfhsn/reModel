# Force feedback: design note (issue #25)

Status: sections 1 to 5 are research and design (2026-12-10); stage 1, pad
rumble, is built (section 6), and wheel force for `indy500` on Linux (section 8,
2026-12-25, untested on any real wheel). What the commands do was worked out from the games' code and
test menus on 2026-12-23, and the steering board is modelled since 2026-12-28 (section 9): **section 7 replaces section 1's readings and corrects the guesses in 2
and 6**. Section 11, Model 3's drive boards, is research (2026-12-19). Each claim carries a
confidence marker: **[observed]** from our own scripted runs, **[code]** read in our own code or
docs (in section 11: in the game's own program, through `m3-boot --dis`), **[src]** read in
a dependency's source at the version in `Cargo.lock`, **[doc]** from an
official host-API page, **[unconfirmed]** a hypothesis or not checked.

## 1. What the games send

(First survey, 2026-12-10. Its counts stand; for what the bytes mean, and for `overrev` and
`sgt24h`, which do send a force, read section 7.)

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
| `indy500` | wheel board, reg 4 | 1 per frame (8,470 frames; one frame with 2) [observed] | Racing: a cycle of 4 frames, `0xB0`, `0xA0`, `0x35`, `0x35`, broken by `0x50`-`0x54` and `0x60`-`0x64` at walls and cars (corrected 2026-12-28: this was taken for the menus'; they send `0x01`, `0x03`, `0x07`, `0x10`, `0x30`, `0x71`). |
| `srallyc` | reg 4, no board modelled | 1 per frame (10,275 writes) [observed] | Idle `0xC0` (most frequent in a centred race), `0x00` and `0x7E` in boot and menus, `0xC1`-`0xCF` and `0x80`-`0x91` while racing. |
| `daytona` | reg 17, no board modelled | sparse: 62 writes in 8,986 frames, 113 in a second run [observed] | `0x01` idle, `0x03` at boot, `0x38`-`0x3C`, `0x52`/`0x53`/`0x42` around race start, then slow staircases `0x20`-`0x27` in steps of one every 8-20 frames while the wheel was held over, and `0x39`/`0x3A`/`0x53` toggles. Not per-frame, so a different kind of protocol (a queue: `docs/games/daytona.md`) |
| `manxtt` | motion slider platform, reg 4 | 1 per frame (10,297 writes) [observed] | `0x3D` start-up check, then 1,500 changes over a run drawn from ~12 high-nibble values (`0xAB`, `0xC9`, `0xD7`, `0xDF`, `0xE?`...). This moves the cabin (lean), not a wheel. |
| `skisuprg` | ski platform | per frame | platform commands (`docs/games/skisuprg.md`), not force feedback [code] |
| `sgt24h`, `overrev` | none: no drive board; writes go to `0x1C0000A`/`0x1C00008` (lamps, **[unconfirmed]**, and a steering force: section 7.5) | | `sgt24h` has a STEERING FORCE setting that writes no command with type A [code: `docs/games/sgt24h.md`] |
| `motoraid`, `waverunr` | writes `0x1C00008`; target unknown | | [code] docs: lamps or valves, **[unconfirmed]** |

### The wheel protocol (`stcc`, `indy500`)

Steering held to one side in a race (frames 3,900-6,500 of the run, the
wheel counted as left, centre or right when written) gave, for `stcc`:

- wheel held left (`0x20`): `0x61`-`0x67` (`0x6x`) 601 writes, `0x38` 242;
- wheel held right (`0xE0`): `0x51`-`0x57` (`0x5x`) 601 writes, `0x38` 230;
- centred: mostly `0x38`, with `0x34` and a few `0x6x`/`0x5x`.

`indy500` was read the same way here, wrongly: held at 11 positions of the wheel it sends no
`0x5x` or `0x6x` until the car touches something (2026-12-28). The side is the wall's or the
other car's, not the wheel's (section 7.3).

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
  0.6.8 as released counts a device as FF-capable only if it advertises
  `FF_SQUARE`, `FF_TRIANGLE`, `FF_SINE` and `FF_GAIN`; the build here has
  upstream's fix, which tests `FF_RUMBLE` (below, "Which Linux pads rumble").
  Windows: default feature is `wgi`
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

`force_feedback`: `off` (the default until 0.23.0, now `rumble`), `rumble` (pads), `wheel` (later);
`ff_gain` 0-100%; `ff_device` (auto: the pad driving the cabinet); `ff_menus`
off. Per-game override because the level scales differ by game.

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

On by default since 0.23.0, for gamepads (a wheel or stick set up as such is
never made to rumble); `force_feedback = off|rumble` and `ff_gain` in the settings
(per game or for all games), `--force-feedback`, `--ff-gain` and
`--ff-log FILE` on the command line; how to use it is in docs/play.md,
"Rumble". The pieces:

- `crates/romset/src/feedback.rs`: what the game asks for. `Feedback { kind,
  strength 0..1, push -1..1 or none }` and `FfProtocol::{Stcc, Indy500, Rally,
  Daytona, LampByte}` with each game's byte decoding (the per-game data:
  `Game::force_feedback` in `crates/romset/src/games/`; Model 3's `Rally2` and
  `Nibble`, whose `Vibrate` is a vibration held until told, are "Stage 2 on
  Model 3", below). It knows nothing of
  pads, so a wheel can use it as it is. A byte not decoded makes no rumble.
- `Bus::ff_tap` (`crates/model2/src/bus.rs`): when a player switches it on,
  the command bytes written to the drive register (4, or 17 on the original
  board) are pushed to it, for games with a drive board model and those
  without. Not machine state: never saved or hashed, `None` outside the
  player's rumble, so emulation and the state hashes do not change.
- `crates/play/src/ff.rs`: which of it a pad plays. `Driver` (the rule below,
  per-frame state, pause), `motors` (strength to motor magnitude: gain,
  clamping), `Output` (two long-lived infinite gilrs effects, strong
  and weak, driven by `set_gain` when the value changed) and `Run`.
  `FAMILY_GAINS` is the table of per-controller-family multipliers (one row
  per family by vendor/product id or name part; all 1.0 now). `overrev` and
  `sgt24h` have no command register: `Bus::lamp_latch` is read once a frame, if the
  cabinet type in the game's RAM is one that sends the force there.
- The player (`ff_start`, `ff_frame`, `ff_stop` in `crates/play/src/main.rs`):
  once per game frame after the frame ran; stopped in the paused branch (Esc
  menu, photo mode, launcher), when a state is loaded, in `leave_game` (which quitting
  calls) and on a pad disconnect event. The event loop's timer stops the motors when no game
  frame has come for 150 ms (`Run::watch`: a network game that waits, a hidden window). The pad is player 1's with players set; else the one chosen on the Players screen, else the one last used (`Players::rumble_for`).

- `crates/romset/src/bumps.rs` and `games/bumps.rs`: *bumps* the game knows of but does not
  send as an event, read from its RAM once a frame while the rumble or `--ff-log` is on. A `Bump` is an address, what its
  value does (`Becomes` a value, `Starts` from 0, `Restarts` a count of frames, `Reaches` a size), an optional value
  that must not be 0, and a strength (`LIGHT` is `daytona`'s car). Read-only, so no state or hash changes.
  `Jolts` says what a jolt in the game's force (below) is then: a `Hit` (a game without a list), the `Grade` of the
  bump just played (`stcc`), or `Silent` (the list covers its contacts).

**The rule (2026-12-23): events rumble, levels do not.** A steady force holds a
wheel; on a pad it would only buzz. So:

- A *kick* (and `daytona`'s UNCENTERING) is an event: played at the level the game
  gives, for as long as the game sends it, 12 frames (0.2 s) at least. `daytona` sends each
  once, so there it is 12 frames, and a hard one (a wall) fades out over 12 more; a weaker
  one that follows (`0x57`, then `0x53`) does not cut its first 12 short.
- *What is felt* (one person, one DualShock 4 over USB on Linux, 2026-12-23): of 0.43 for
  0.1 s, what a car's hit was until then, almost nothing. So a level is mapped to 0.65 to 1
  (`FELT_MIN`): a car's 0.43 plays at 0.8. Other pads are not tried.
- *Centring, spring, clutch* are states of a wheel: nothing.
- A *steering force* is a level: nothing, however strong. Only a **jolt** in it plays: the
  signed force (full left to full right is 2) moves by 0.4 or more one way and then as much
  back within 10 frames; its strength is the smaller of the two moves. Steering moves the
  force one way at a time; a bump throws it there and back. A plain "it changed a lot" test
  was tried first and rejected: on `sgt24h` nearly all it found was the driver steering.
  The numbers were chosen on the runs below, not felt on a pad.
- *Not while the wheel is turned fast.* A tap of the wheel throws the force there and back
  just as a bump does, so a jolt is ignored when the wheel moved by a tenth of its way (centre
  to lock) or more within 5 frames, until 20 frames after. An event is played whatever the
  wheel does. See the taps below.

| Protocol | Events | Levels (silent, but for a jolt in a force) | Not decoded |
|---|---|---|---|
| `Daytona` | Kick `0x5n` (pushes left), `0x6n` (right), `0x4n`: n/7. So walls 1.0 or 0.43, cars 0.29 | `0x1n`, `0x2n` (the slow-speed level), `0x3n` | the rest |
| `Rally` (`srallyc`) | Kick `0x9F` (right), `0xDF` (left): 1.0. The full level comes only from crashes, at every operator setting; how many reach it depends on the setting (section 7.4) | Force `0x80`-`0x9E` (right), `0xC0`-`0xDE` (left): 1/32 to 31/32; `0x00`, `0x7E`: 0 | `0x15`, `0x10` (rubbing: which ground is not known) |
| `Indy500` | Kick `0x5n`, `0x6n`: n/7, so 0.57 fading, or held during contact | `0x3n` | `0xAn`, `0xBn`, `0x40` |
| `Stcc` | none (the game has no crash command) | Force `0x5n` (left), `0x6n` (right): n/7; `0x38`, `0x34`, `0x30`, `0x00`: 0 | the rest |
| `LampByte` (`overrev`, `sgt24h`) | none known | Force: bits 4-7 /15, bit 1 pushes right | the other cabinet types (section 7.5): silent |
| `WaveRunner` (`waverunr`, bytes inverted) | Kick `0x6B`, `0x6D`, `0x68` (hits): 0.71; `0x54` (landing): 0.57. The game grades neither: our levels | none | the rest: handlebar and rocking (often), the top of a jump, and the ground (`0x57`, `0x52`), which the ground rumble plays |
| `Ram` (`rchase2`, `motoraid`, `desert`) | none: their rumble is in their RAM tables | none | all |

The push is the direction of the force; the obstacle is on the other side. A pad does not use it: both
motors get the same strength (before 2026-12-23 the "other side" was turned down by half, with the sides of
`srallyc` the wrong way round). Strength times gain, a non-zero request raised to 25%
(`MIN_LEVEL`, GUESS: small drive may not start a motor and gilrs zeroes under 5%). Gain: `ff_gain` (auto: 100 percent
times the controller family's multiplier).

**What is felt, by game** (bumps; "not reported": the game has no value for it that was found):

| Game | Wall, hard | Wall, brushed | Car | Off the road | Silent |
|---|---|---|---|---|---|
| `srallyc` | Crash command, 1.0, as long as sent | `0x2142C8` becomes 1, 0.43; touching again within half a second: `0x21396C` | `0x20AFA4` restarts, 0.43, again every 31 frames while they touch | Grass: the ground rumble below | Steering, the stage's own ground (sand, dirt, tarmac), water, stage loads |
| `indy500` | The kick commands, 0.57 fading over 8 frames, held while it touches | The same: the game makes no difference | `0x5440B0` leaves 0, 0.43 | Grass: the ground rumble below | Steering (no command for it), road |
| `stcc` | 0.43 at the hit (`0x20ACC8` leaves 0), then the jolt in the force, 0.57 to 0.86 seen | The same timer, 0.43 | `0x20ACCC` leaves 0, 0.43 | Grass: the ground rumble below; kerbs are not reported and not felt | Steering, kerbs, attract loop |
| `overrev` | `0x595A96` reaches 10: 1.0; 8: 0.7 | `0x595A45` becomes 2, 0.43 | The same flag, 0.43 | Not reported; the default course has none | Steering, clean driving, attract loop (its demos crash too: `0x595CA5` must be 1, a race) |
| `sgt24h` | `0x52BB74` becomes `0xA01208` (a wall at over 200 km/h), 1.0 | `0x52C078` becomes 3 or 4, 0.43 | `0x52C078` becomes 5, 0.43 | Grass (`0x52C078` is 2): the ground rumble below | Steering, clean driving, attract loop |
| `waverunr` | The hit commands, 0.71, at most one a second: the game's own limit | The same: the game makes no difference | Not told apart; the command `0x68` was never seen | Sand, banks and the ramp: the ground rumble below. A landing on the water: 0.57 | Steering, waves, take-off, attract loop, operator menu |
| `rchase2` (a ride and a gun, no wheel) | Damage to player 1: the health byte `0x501E70` falls, 0.71 | - | - | The cart thrown about: `0x501EC8` becomes 1 (a jolt, by a blast or with some of the damage) or 5 (shaken), 0.43 | The track's bends and drops, player 2's damage (the pad is player 1's), attract loop, operator menu |
| `motoraid` | `0x57BB6C` bit 0 is set, 0.57 | The same: the game makes no difference | Another bike: `0x57BB6C` bits 1 to 4, 0.43 | Not looked for; nor are landings and the fights between riders | Steering, clean riding, choosing a bike, attract loop, operator menu |
| `desert` (a tank) | Being shot: the armour `0x500494` falls, 0.43; by 30 or more at once, 0.71 | - | - | Not looked for; nor are the gun's own recoil and collisions | Driving, attract loop (its demo loses armour too), operator menu |

`srallyc`, five runs of 9,000 frames (scripts in section 7.8) that hit a lot, and two driven by a search
for a line that touches nothing (gas at `0x60` and `0x80`), the same commands before and after:

| Run | Touches the game counts (wall / rub / car) | Rumbles before | After |
|---|---|---|---|
| Five clumsy ones | 32/23/3, 29/19/4, 27/20/0, 28/21/2, 31/18/7 | 32, 30, 28, 26, 30 | 41, 42, 35, 37, 45 |
| Careful, `0x60`, 4,608 frames | 2/0/0 | 2, both at the first touch | 2, one a touch; the 53 s between them silent |
| Careful, `0x80`, 3,552 frames | 8/5/0 | 5 | 10, each at a touch |

(Touches close together make one rumble.) The levels were played with a DualShock 4 by the owner on 2026-12-23 and kept; not every case was tried on its own.

*Other sets:* `srallycb` and `srallyp` share `srallyc`'s list. `srallycb`'s program differs in a few words, and the run at gas `0xB8` hits
the same cars at the same frames. `srallyp` has the same bump code at the same addresses, and
its walls were counted in a run (28); none of eleven runs hit a car, so that is from the code only.
`indy500d` and `indy500to` have no list: they are other builds with other addresses, not looked for. Their wall kicks
are commands, and are played as before.

`indy500`, *a long scrape*: along a wall the kicks come for 24 frames of about every 28, which was an almost unbroken
rumble at 0.7 to 0.85 of the motors for up to 16 s. After a second of it (`SCRAPE_FRAMES`) the motors go down to 0.6 of that,
0.42 to 0.51, until there have been 20 frames without a kick; a GUESS. Four runs of 9,000 frames that scrape a lot
(gas and wheel `0xFF`/`0x80`, `0xC0`/`0x7C`, `0x90`/`0x78`, `0xD8`/`0x70`): rumbles 102, 88, 87, 167 before the car bump and
103, 88, 87, 168 after; of the time 27, 24, 15, 32% rumbles, now 5, 8, 6, 7% of it at the full level. No frame of
them rumbles more than 12 frames after a touch. One search for cars, 690 frames: 6 car contacts, rumbles 4 before, 6 after.
A car hit during a scrape is not felt apart from it.

The same rule holds for the bumps read from RAM since 0.23.0-rc2: `sgt24h` has a new touch every 2 to 4 frames along a wall,
which was an unbroken 0.8. Left wall, `coin-start,wheel=0x60@2700-2760`: 0.8 from 2893, 0.48 from 2953 until it ends at 3037.
A hard hit (from 0.8, `HARD_HIT`) in a scrape plays whole. A car leant on in `srallyc` pulses every 31 frames and stays as it was.

`stcc`, `overrev` and `sgt24h`, contacts in scripted runs, by the games' own values (the drives without a
contact and the car hits come from a search over the wheel and gas):

| Run | Contacts | No rumble within 20 frames before | Now |
|---|---|---|---|
| `stcc`, full gas, no steering (qualifying) | 48 walls | 42, all light or repeated ones | all |
| `stcc`, leaning on a car from the side at 280-310 km/h | 9 | 9 | all |
| `stcc`, no contact, 600 frames | 0 | - | none (3 jolts before, from a kerb and grass) |
| `overrev`, gas and no steering | 43 walls | 2, but most were felt 3 to 10 frames late, by the shaking after the hit | all, on the next frame |
| `overrev`, into the back of a car, 187 to 126 km/h | 1 | 1 (jolts ignored: the wheel had just turned) | 1 |
| `overrev`, 950 frames without a contact, up to 259 km/h | 0 | - | none |
| `sgt24h`, along the left wall at 165-180 km/h | 45 touches | 17, the first ones | all: one long light rumble |
| `sgt24h`, straight and wheel taps, no contact | 0 | - | none |

Jolts were still played then. Since, away from a contact they turned out to be steering (`overrev` 2502 and 2803, `sgt24h` 2904, each
within 4 frames of a wheel change under the limit for a fast turn), grass, or `sgt24h`'s power-on test of the lamp byte
(frame 74), so for `overrev` and `sgt24h` they are silent, and in `stcc` one counts only while a bump plays. In 20 runs of the three games
(3,200 to 9,500 frames each, three of them attract) no rumble starts more than 12 frames after a contact, and attract is silent.

`overrevb` shares `overrev`'s list: full gas gives the same three hits with the same sizes, within a frame. `stcca` and `stccb` have none: those
addresses hold something else there; their jolts play as before.

The levels were played with a DualShock 4 by the owner on 2026-12-23 and kept; not every case was tried on its own.

Before and after the rule of events, on the same recorded commands (frames 2300-8000 of two runs each, full gas and
a wheel turned at random but smoothly, so a clumsy driver who hits a lot):

| Game | Before: rumbles, share of the time | After | What sets it off now |
|---|---|---|---|
| `daytona` | 17 / 16, 2% (the car's speed) | 54 / 40, 5-6% | Walls, cars, and rough ground (`0x42`, about every 40 frames while on it: 38 of the commands in the two runs) |
| `srallyc` | 153 / 151, 38-40% (cornering) | 28 / 25, 5% | 36 of 47 crashes (39 without the rule for a turned wheel), and jolts outside a crash, causes not looked at |
| `indy500` | 54 / 49, 26-29% | the same | Wall contact; long because the car was held against walls |
| `stcc` | 251 / 301, 27-29% (cornering) | 46 / 67, 8-9% | Jolts of the front tyres |
| `overrev` | none | 29 / 36, 3-4% | Jolts of the force |
| `sgt24h` | none | 6 / 3, under 1% | Jolts of the force; its force is smooth, so rumble is rare. Whether wall hits go unfelt was not checked |

Taps of the wheel: 3 to 5 frames to one side and the other, one every 30 frames, on the first
straight at full gas. Jolts found without the rule for a turned wheel, by how far the tap goes
(of centre to lock); with it, none in any of these runs:

| Game | Taps | No taps | 0.1 | 0.2 | 0.3 | 0.4 | 0.75 | 1 |
|---|---|---|---|---|---|---|---|---|
| `overrev` | 18 | 3 | 25 | 37 | 42 | 33 | 27 | 25 |
| `sgt24h` | 18 | 0 | 18 | 18 | 18 | 18 | 18 | 18 |
| `srallyc` | 18 | 0 | 44 | 54 | 57 | 48 | 66 | 66 |
| `srallyc`, car select | 30 | - | - | - | - | - | - | 160 |
| `stcc` | 19 | 1 | - | - | - | 22 | 21 | 21 |

(The jolts of "No taps" stay with the rule.) Its cost: bumps while the wheel is turned fast are not
felt either. In the runs above, whose wheel is turned over 14 frames, about a third of the jolts go.

**No pad was used: how any of this feels is untested.**

`waverunr`, runs recorded with `make ff-trace` and put through the player's own rumble code (not played, not felt on a pad yet):

| Run (section 7.8) | Contacts | Hits felt | Landings felt | Frames on sand or ramp | Rumbles with no cause |
|---|---|---|---|---|---|
| Full throttle, 6,500 frames | 21 | 8 | 1 of 1 | 228 | 0 |
| The same, handlebar left twice | 19 | 7 | none | 266 | 0 |
| The same, handlebar right twice | 12 | 7 | 1 of 1 | 321 | 0 |
| Attract, 9,900 frames; operator menu, 6,400 | not racing | 0 | none | 0 | 0 |

Every contact was within a second of a hit felt, but for two in mid-jump over a boat: the game takes no hit from 1.5 above the water on.
The longest stretch over 50 km/h with no contact and no ground was 543 frames, silent. Contacts are counted in the race only (outside
it the flag's memory holds other things).

`rchase2`, the same way: 7,000 frames of a ride left alone had 33 falls of the health, all felt, and jolts in between, 32 rumbles in all; attract (9,900 frames) and the operator menu (6,400) none. The game asks for a jolt again while a blast lasts, so one can go on for a while: 78 frames (1.3 s) was the longest here, 180 (3 s, going down after 60) in a run of 24,000 frames.
With a shot every 8 frames all the way the longest silent stretch was the same 764 frames: firing is not felt.

`motoraid`, in the player (`--ff-log`): a run at full throttle without steering (9,000 frames) had 85 bumps with walls and bikes; a slow one that touched nothing (6,500) and the operator menu (6,400) had none.

`desert`, the same way: a mission with nothing touched had 6 hits, all heavy. One that drives and shoots (`coin-start`, 7,500 frames) had 25 falls of the armour, 5 to 8 or 50 at a time, five of them heavy, all felt. The operator menu (6,400) had none.

### The ground (`daytona`, `indy500`, `sgt24h`, `srallyc`, `stcc`, `waverunr`)

Rough ground is a state of the car, not an event, but it is one a driver feels, so it
rumbles beside the events. It is read from the game's RAM, not from the commands: the
drive board is told of grass only as a tap of UNCENTERING every 40 frames, and of the
kerb with level 0, which plays nothing (section 7.2).

- A game states its ground in `crates/romset/src/games/ground.rs` (`romset::Ground`):
  how it names a ground (`Kinds`: a bit each, a number, or two wheels' numbers in a byte),
  the ground words of the left and of the right wheels, the grounds that are felt (a
  name, the word's bits, a level), the speed word, the speeds from which the car moves
  and from which the rumble grows no more, the word and range that say the game is
  being driven, and whether the game's UNCENTERING taps say the same thing
  (`covers_uncenter`). A game whose ground is not listed has no ground rumble.
- **Motors** (`crates/play/src/ff.rs`): the small motor alone, 0.45 just moving to 0.8
  at `fast` (`GROUND_SLOW`, `GROUND_FAST`), times the ground's level (`daytona`: grass
  1, kerb 0.8), times 0.8 with one side only (`GROUND_ONE_SIDE`), at the gain. A hit
  plays over it as before: the big motor is the hit's alone, the small one takes the
  higher of the two.
- A touch lasts 6 frames at least (`GROUND_LEAST_FRAMES`, 0.1 s), so a kerb crossed at
  speed reaches the motor; a longer stretch ends with the frame the wheels leave it.
  It stops with the car standing (under 5 km/h), the game not driven, and wherever the
  event rumble stops (paused, state load, 150 ms without a frame).
- While it plays, `daytona`'s UNCENTERING is not (the taps would be a hit every 40
  frames over it). On the road it plays as before (after a car contact).
- `--ff-log` writes a line for every frame with ground, ending
  `ground=LEFT/RIGHT level=N`.

**The check for silence: 45,000 frames of attract, with the player's own `--ff-log` and no input**
(`remodel-play --game GAME --force-feedback rumble --ff-log FILE --fast --frames 45000`), for every game and set
that rumbles, and no line may have a motor on. A reading of `ff-trace` is not enough, nor is a shorter run:
`motoraid` was called silent from a trace that showed whole numbers read as `f32` as 0, and `overrev` from 9,900
frames, when its demos crash from frame 10,797 on (7 bumps in 12,000 frames, 20 in 45,000; fixed 2026-12-24).
On 2026-12-24 all ten games and the sets `srallycb`, `srallyp` and `overrevb` were silent in it.

Measured (`remodel-play --ff-log`, Beginner course, a scripted driver's inputs, 2026-12-23):
a lap kept on the road (3,400 frames, frames 2400-5800, 225 km/h) had no ground rumble; one
driven 8 units further to the inside had 258 frames of it (7.6%) in three stretches, exactly
the frames on which a wheel's word had grass or kerb. Played with a DualShock 4 on 2026-12-23 and kept.

`srallyc` and `indy500` list grass only, at level 1. In `srallyc` sand, dirt and tarmac are what the stages are made of,
and water sends the drive board nothing, so they are silent. The share of frames (2791 on, 9,000-frame runs of section 7.8's kind) with a
wheel on grass, counted from the game's words and not from motors:

| Run | On grass | Stretches, longest |
|---|---|---|
| `srallyc`, careful line, gas `0x60`, 4,830 frames, one touch of a wall | 3.6% | 2, 110 frames |
| `srallyc`, gas `0xA0`, `0xFF`, clumsy | 13.1%, 17.5% | 6, 9; 493, 445 frames |
| `indy500`, full gas, along the outer wall | 0 | |
| `indy500`, wheel held a little left (`0x7C`, `0x78`, `0x70`): drives on the infield | 17.5%, 32.2%, 65.9% | 5, 6, 16; 1,328 frames |

`stcc` and `sgt24h` have one ground value for the whole car, so there is no lighter one-sided rumble. On grass in runs that leave the road
often: `stcc` 1,447 to 1,613 of 9,500 frames; `sgt24h` 39 of 6,500. `overrev`'s default course is a bridge with nothing beside the road; no
ground value was looked for.

`srallycb` and `srallyp` have the same word at the same address (runs). `indy500d` and `indy500to` have no table.

Built since: the menu rows (Rumble, Rumble strength, Test rumble: Settings >
Controls > Pad > Rumble, docs/play.md "Rumble"). Not built: wheels (constant
force, spring), the trigger motors, slew limiting beyond the 6-frame pulse,
macOS rumble ("Later: macOS rumble", below).

### Model 3 (plumbing built; the decoders are "Stage 2 on Model 3", below)

The same stage 1 on the Model 3 board, sharing everything after the bytes
(docs/play.md, "Rumble", "On a Model 3 board"):

- `Bus::ff_tap` (`crates/model3/src/bus.rs`): when switched on, each byte
  written to a port in `FF_PORTS` (now `0xF004_0010`, the byte for another
  board, docs/hw/model3.md "I/O ports"; a list to extend) is pushed with the
  instruction count it was written at and its port. Not machine state:
  never saved, hashed or copied, `None` outside the player's rumble and
  `m3-boot --ff-log`. The later board's port (`daytona2`: `0xFE04_0010`) is
  the same entry: `Board::place` moves the later board's registers down to
  the first board's before the tap looks; the tap keeps the address the
  game wrote, so the log names `fe040010` for the later board (since
  2026-12-19; the runs in section 11 were logged as `f0040010`).
- Run-ahead: the bytes are the real machine's (`crates/play/src/m3/rumble.rs`:
  the board model's thread turns the tap on before each real frame and hands
  that frame's bytes to the window after it); the shadow has no tap. Rumble
  is therefore run-ahead's frames behind the picture, and a frame ahead that
  is thrown away never rumbles.
- Per set: `romset::games::m3_force_feedback(SET)` gives a set's
  `FfProtocol` (the racers: "Stage 2 on Model 3", below). Some Model 3
  games send a byte only when it changes, with other classes of command
  between, so a protocol answers four ways (`FfProtocol::read`,
  `Decoded`): a request, not decoded (the force stops: the Model 2
  protocols and `Rally2`, which restate it every frame, but for
  `Rally2`'s few bytes that are not forces), no change (the
  force goes on; logged `=`) or stop everything (logged `x`). State
  across frames is `ff::Driver`'s; a protocol whose bytes come in pairs
  or depend on the port would keep its state there too.
- The game's RAM: the board model's thread reads the words the set's bump
  and ground tables name (`romset::games::m3_feedback_words`) after each
  real frame and hands them on with its bytes (`m3::rumble::Frame`), and
  the window reads them as the Model 2 player reads its bus.
- The player: `Play::m3_ff` (main.rs) drives the same `ff::Run` from each
  wake's frames, one game frame at a time; the Controls page's Rumble says
  whether the set's commands are decoded.
- The research tool: `remodel m3-boot SET --ff-log FILE` writes a line a
  byte, `FRAME PORT BYTE` (`123 f0040010 5e`), from the same tap. The
  player's `--ff-log` on a set with no decoder writes each frame's bytes
  as they are (`123 raw=1f,93 not decoded`), so a set can be read while
  played by hand.

To decode a set: run it with `m3-boot --ff-log` (with `--keys` for a race),
read what the bytes do, add an `FfProtocol` variant (or reuse one) with the
readings and GUESSes marked (its requests in `decode`, its "no change" bytes
in `read`), point the set at it in `m3_force_feedback`, and
record the findings in the game's page.

### Stage 2 on Model 3: the racers decoded (2026-12-19)

Section 9's readings turned into pad rumble for the Model 3 racers. As
in stage 1, nothing was felt: no pad here, and every choice of feel below
is a **GUESS** to tune by hand. The code: `FfProtocol::{Rally2, Nibble}`
(`crates/romset/src/feedback.rs`), `ff::Driver`
(`crates/play/src/ff.rs`), `m3_force_feedback`
(`crates/romset/src/games/mod.rs`).

| Protocol | Sets (each logged through a race with `m3-boot --ff-log`) | Bytes |
|---|---|---|
| `Rally2` | `srally2`, `eca`, `ecau`, `ecaj`, `ecap` | `0x01`-`0x3F` left N/63, `0x41`-`0x7F` right; `0x00`, `0x40` and the state bytes `0xC1`, `0xC4`, `0xC7`, `0xC8`, `0xC9` (the last two `eca`'s, after its race) no force; no change (`Decoded::Keep`): the test menu's `0xD1`, `0xD2`, the echo check's `0xF0`-`0xFF` and `ecap`'s `0x90` ("the same again"). Nothing of it is played on a pad (below) |
| `Nibble { side_full: 7, sided: true, from: 1 }` | `scud`, `scuda`, `scudj`, `scudplus`, `scudplusa` | `0x31`-`0x3F` a vibration N/15 held until `0x30`; `0x5N`/`0x6N` (N > 0) a kick, a pulse of N/7, `0x5N` on the right and `0x6N` on the left (since 2026-12-19, section 11.2, "Which side 5 and 6 push"); `0x47`/`0x4F` a kick at full strength, both sides; `0x8N` and `0xCN` stop everything; every other byte no change |
| `Nibble { side_full: 7, sided: false, from: 4 }` | `lemans24` | the same, the kicks on both sides; kicks below level 4 are no change: `0x51`, `0x53`, `0x61` and `0x63` come over and over for as long as a corner lasts (docs/games/lemans24.md) |
| `Nibble { side_full: 14, sided: true, from: 1 }` | `daytona2`, `dayto2pe` | as `scud`'s, kicks N/14 (its kicks are even levels to 14) |
| `Kicks` | `dirtdvls` | `Nibble`'s classes, without its vibration: the game sends `0x31`-`0x3D` for as long as the wheels turn on dirt and rock, which its courses are made of |
| `LampPulse { bit: 0x40 }` | `oceanhun`, `oceanhuna` | Not a drive board's byte: the lamps port's, read a frame at a time (`m3::rumble`'s feed takes `inputs.lamps` in place of the tapped bytes). Bit 6, player 1's CONTROLLER REACTION pulsing with the shots, a kick of 4/7 while it is set (since 2026-12-30, section 11.1) |

Not wired: the other Model 3 sets (section 11.1: nothing a pad should
feel).

#### `Rally2`: nothing of the force (2027-01-02)

Until 2027-01-02 a pad played the *change* of this force over two frames.
On a race of `srally2` that was a rumble all the way round (96% of its
frames), and so it was reported. Why, from the program's code (read with
Ghidra) and its RAM over a race:

- `0x3B694` makes the force of every frame of a stage, a float at
  `0x224490`: centring, a drag against the wheel's turning, a shake in
  step with the speed, and a **random** road noise scaled by the
  suspension and the surface (the table at `0x1354CC`). `0x3164` puts a
  `0x00` between two forces of opposite sign, and `0x78DE4` sends it.
- So it changes on every frame, on a straight tarmac road too. No dead
  zone tells a hit from it, and it has none of its own for a hit.

A pad now plays nothing of it, as it plays none of a Model 2 game's
steering force (section 6, "events rumble, levels do not"). The hits and
the ground come from the game's RAM, as `srallyc`'s do, by the same tables
(`games/bumps.rs`, `games/ground.rs`; what each word is:
docs/games/srally2.md and eca.md, "Drive board").

- `ecap` has `eca`'s words `0x23160` on (its gate there was read by
  running it, its blow is **unconfirmed**).
- `srally2x` has its own program and nobody has looked for its words
  (its dump is not on the machine this was done on), so it has no rumble.
- `ecap` sends `0x90` where the force is the one before (never the same
  byte on both sides of a run of them): `Rally2` reads it as no change.
  What the real board does with it is **unconfirmed**.

#### Rumble from the games' RAM (2027-01-02)

| Set | Bump (strength) | Where |
|---|---|---|
| `srally2` | wall, car (3/7), once in 61 frames along one; a hit (0.7), a crash (1) by the push; grass on the small motor | its own counts and pushes |
| `eca`, `ecau`, `ecaj`, `ecap` | scrape (3/7), hit (0.7), crash (1) | the size of the blow |
| `dirtdvls` | anything touched (4/7); another car's blow by its level, from the board's `0x5N`, `0x6N` | the frames since a touch |
| `harley`, `harleya`, `harleyb` | hit (0.6), crash (1) | the speed lost in one frame: brakes take 1 to 3 km/h |
| `magtruck` | crash (5/7) | the byte it sends its board |

How much of a race rumbles (`make m3-rumble-trace`, a blind script or a
random wheel, the gas held; the strong motor is a hit's, the small one
alone the grass):

| Run | Frames | A motor on | Strong motor | What |
|---|--:|--:|--:|---|
| `srally2`, play-through (the script leaves the road) | 9,000 (3,001 of them raced) | 2,668 | 432 (14% of the race) | 36 wall taps, 61 frames apart; the rest is grass. The same with memory kept from a race before |
| `srally2`, Practice on Mountain | 7,000 (3,601) | 847 | 847 | wall taps |
| `srally2`, Practice on Snowy | 7,000 (3,601) | 648 | 648 | wall taps |
| `srally2`, no input | 16,000 | 0 | 0 | |
| `eca`, two drives | 12,000 (4,064; 4,332) | 232; 316 | the same | the first: 6 crashes, 9 hits, 12 scrapes |
| `dirtdvls` | 12,000 | 746 | 746 | 81 touches |
| `harleyb` | 9,500 (5,049) | 252 | 252 | 3 crashes, 18 hits |
| `magtruck` | 12,000 | 72 | 72 | 6 crashes |
| `scuda` | 8,520 | 24 | 24 | 2 kicks |
| `daytona2`, no steering (it leans on the wall) | 11,088 | 3,549 | 3,549 | the scrape, and 222 kicks |
| `lemans24`, no steering; random steering | 11,243; 6,301 | 2,087; 1,159 | the same | gravel and grass, 228; 103 kicks |

With no input `eca`, `dirtdvls` and `harleyb` rumble on no frame either.

#### Finding what a Model 3 game knows

`remodel m3-ram SET trace --at F,T --region LO-HI[,LO-HI] --file FILE`
writes the RAM between the addresses after every frame, and what the game
sends its drive board to `FILE.ff`. Two ways in that worked:

- From the board: find the routine that writes `0xF004_0010` (a write
  trace, then the code that calls it). What it tests before each command is
  what the game knows: `scud`, `daytona2`, `dirtdvls` and `srally2` were
  read so.
- From the picture: list the frames the speed falls at once, and look for
  words of the car's record that leave 0, or count up from 0, at those
  frames and few others. `eca`'s blow was found so.

Then gate it (a word that is 0 in attract, checked over a long run with no
input), and put it in the tables. `make m3-rumble-trace SET=... AT=F,T`
plays the run through the rumble and lists each bump and how much of the
run a motor runs.

#### `Nibble`: what changed from section 11.2's proposal

- `0x30` ends the vibration only, not a running kick: `lemans24`'s ring
  restates `0x30` every few frames, and with it stopping everything its
  kicks would last a frame or two. `0x8N` and `0xCN` stop both
  (`Decoded::Stop`).
- `0x50`/`0x60` (a kick of level 0) are no change: they come a few
  frames after a kick in `scud` and would cut its 100 ms short.
- The kicks had no side (both motors) at first; since 2026-12-19
  `scud`'s and `daytona2`'s have one, from their drive boards' programs
  (`0x5N` right, `0x6N` left: section 11.2, "Which side 5 and 6 push"),
  and `lemans24`'s stay on both. `0x47`/`0x4F` are full strength on
  both motors: the board swings the wheel both ways. Since section 6's
  rule of 2026-12-23 a pad plays every kick on both motors alike, as the
  Model 2 games' (`Feedback::push` keeps the side, for a wheel).
- A kick is a pulse (stage 1's `PULSE_FRAMES`: 6 frames then, 12 since
  2026-12-23, with its tail); `scud` sent
  `0x53` at frame 4,409 and nothing more of that class for 2,400 frames,
  so as a level it would have stuck.

Runs of 2026-12-19, before the changes of 2027-01-02 above (a scratch Python mirror of `Driver`, not kept, over `m3-boot
--ff-log` logs, checked against the player's own `--ff-log` in the smoke
runs below; the `Rally2` table above was made the same way; motor values
at the default gain):

| Run | Race frames rumbling | Levels | After the race; menus; attract |
|---|---|---|---|
| `scudj` play-through | 0.3% (one kick, 12 frames) | 0.30 | none; none; none |
| `scudj`, wheel held left 4,000-5,500 then right to 7,000 | 3.2% (133 frames, all kicks) | 0.70 (full) mostly | none; none; none |
| `scud`, `scuda`, `scudplus`, `scudplusa` (`scudj`'s keys) | 0.2-0.3% | 0.30 | none; none; none |
| `daytona2` play-through (the car scrapes the wall most of the race) | 62% (3,401 vibration, 66 kick frames) | 0.51 (the scrape's `0x3B`) mostly, 0.70 | none (2,079 frames); none; none |
| `daytona2`, wheel held left 4,500-6,000 then right | 42% (1,356 vibration, 332 kick) | 0.25-0.70 | 6 frames (a kick before the result); none; none (3,806 frames) |
| `dayto2pe` play-through | 57% | 0.51 mostly | 6 frames; none; none |
| `lemans24` play-through | 30% (1,198 vibration, 644 kick) | 0.33, 0.47, 0.50 | none (1,280 frames); none; none |
| `lemans24`, wheel held left 6,000-7,500 then right | 51% (858 vibration, 2,487 kick: its ring renews them) | 0.25-0.50 | none; none; none |

Nothing stays on at a race's end or into the attract mode: each game
sends a state byte (`0xC7`/`0xC8`/`0xC9`), which stops everything.

The player itself (hidden windows, `make hidden-play M3=1`, the
play-through's keys, `--force-feedback rumble --ff-log`; no pad, so
`sink=none`): `srally2`, 7,440 frames logged, its `now`/`motors` the
same as the Python mirror's on every frame; the race (2,673-5,732) 96%
on at a mean of 0.47, nothing before it or in the 1,713 frames after.
`scud` (set to stand alone, `--kept`; the wheel held left then right):
142 frames with bytes, 22 kicks (`0x67` 15 times, `0x57`, `0x47`,
`0x53`), each over within its 6 frames; `0xC9`, `0xC8`, `0xC1` after
the race, motors off.

Since 2027-01-02 a vibration held for over a second settles at 0.6 of its
level until it stops, as a Model 2 game's long scrape does
(`SCRAPE_FRAMES`, `SCRAPE_LEVEL`).

#### What someone with a pad should try first

1. `srally2`: the road should be still, the grass a light buzz, a wall a
   tap a second while you lean on it and a hard hit a thump.
2. `daytona2` against a wall: the scrape's vibration should run while it
   scrapes and stop when the car leaves the wall.
3. `scud` into a barrier: one short kick per hit, on the pad's side
   the board would push the wheel (`0x6N` left). Whether 100 ms is
   enough to feel, and whether a side is felt on a pad at all (the
   other motor runs at half).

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
  `force_feedback = rumble` by name; with the default, the first game that has
  rumble builds the second gilrs below, so other games send a pad nothing. Once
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
  ending. `is_ff_supported` tests FF_RUMBLE (see "Which Linux pads rumble"
  below). It opens the event node for writing: the seat's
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
- No source gives the smallest level or shortest pulse that is felt. On
  a DualShock 4 43% for 100 ms was almost not felt (section 6). The 25%
  minimum level is an engineering guess. Xbox Accessibility
  Guideline 110 (off switch, strength slider) is why there is an off switch
  and a strength range. [doc]
- Steam Input's handling of rumble from a non-Steam-API app is not in the
  pages read: UNVERIFIED, test with a Steam-launched build.

### Which Linux pads rumble (2026-12-24, issue #25)

A Steam Deck player with a DualShock 4 by Bluetooth through Steam logged
`Steam Virtual Gamepad (28de:11ff, force feedback false)`. gilrs-core 0.6.8
called a Linux device FF-capable only if it listed `FF_SQUARE`,
`FF_TRIANGLE`, `FF_SINE` and `FF_GAIN`, while the only effect it uploads is
`FF_RUMBLE` [src]. That Steam's virtual pad lists `FF_RUMBLE` without those
is **likely, not proven**: the log has no bits. From this build the `ff` line
and the report's `Pad` line say which of rumble, periodic, constant and gain
a pad lists (`; Linux lists rumble`, read from
`/sys/class/input/eventN/device/capabilities/ff`, so the device is not
opened), and the next report settles it.

The fix is upstream's (gilrs merge request 178, merged 2026-10-25, in no
release as of 2026-12-24): the root `Cargo.toml` takes gilrs-core from that
commit, which is 0.6.8 plus this change alone (Linux files only). A test
fails if an update drops it. Go back to crates.io when a release has it.

- A pad with no motors lists no `FF_RUMBLE` and is refused, as before.
- A wheel with `FF_CONSTANT` and no `FF_RUMBLE` is now refused (before, it
  passed if it listed the four others, and then the upload failed). A device
  set up as a wheel or stick is never given the game's rumble either way.
- What is sent with no game rumbling: a device that lists `FF_RUMBLE` but
  not all of the old four is new to gilrs' force feedback thread. Once that
  thread runs (a game with rumble, Test rumble, or a setting that names
  rumble) it gets one rumble effect uploaded and zero rumble 20 times a
  second, as other pads already did. This holds for any such device, a wheel
  included. Later gilrs code (unreleased) stops the repeated zeros.
- Not tried: a Steam Deck, or any pad that lists `FF_RUMBLE` alone.

### Later: macOS rumble

The menu rows are greyed on macOS. gilrs-core 0.6.8's macOS `set_ff_state` is
empty, so nothing gilrs can do reaches the pad. A macOS route would bypass
gilrs: Apple's GameController framework has haptics (a controller's `haptics`
property, played through Core Haptics engines), driven from a macOS-only
module next to `ff::Output` with the same two-motor mapping. UNVERIFIED: not
read beyond the framework's public documentation, which pads expose haptics
there is not known, and it needs a Mac tester with a pad.

## 7. What the commands do (2026-12-23)

Research for wheel output (section 8). It replaces section 1's readings where they
differ. Method: `make ff-trace` (`crates/cli/src/ff_trace.rs`) writes each frame's command bytes
beside the inputs and named RAM values, finds the RAM byte a game keeps its command in
(`source=1`) and the code that writes it (`writes=ADDR`; `hold=ADDR:TYPE:VALUE` keeps a setting in RAM at a value); that code was then read, its inputs
logged, and its commands predicted from them. The games' own test menus name some commands.

Confidence: **[named]** the game's test menu names it, and sending it from there was recorded;
**[code]** read in the game's code and matched by a run; **[seen]** runs only; **[unconfirmed]**
a reading. No line says what a real board or motor *does* with a byte: that is section 7.6.

### 7.1 The command families

`daytona`'s test menu has a DRIVE BD TEST page. Each item sends its family's byte plus the level
picked, 0 upwards (table at `0x3CD60`; all six recorded):

| Byte | Name in the test | Also |
|---|---|---|
| `0x1n` | SPRING [named] | |
| `0x2n` | CLUTCH [named] | |
| `0x3n` | CENTERING [named] | `stcc`'s output test: CENTERING LEVEL 1-8 sends `0x30`-`0x37`; `indy500`'s: level 0 sends `0x10`, 1-8 `0x38`-`0x3F` [named] |
| `0x4n` | UNCENTERING [named] | |
| `0x5n` | ROLL LEFT [named] | |
| `0x6n` | ROLL RIGHT [named] | |

`daytona`, `stcc` and `indy500` share these families: in all three `0x5n` comes with something on
the car's right and `0x6n` with something on its left. For `stcc` and `indy500` the
names of `0x5n` and `0x6n` are carried over from `daytona` [unconfirmed], though all three agree.

**The direction is a push away from the obstacle, or back to the centre**: the right-hand wall
sends ROLL LEFT. A force that follows the side the wheel is held to (section 1) is therefore
pushing *against* the hand.

### 7.2 Daytona USA (register 17; a queue, one byte a frame at most, repeats left out)

The sender (`0x1BD5C`, once a frame in play) takes the first line that applies. Predicted from the car's record
(pointer at `0x501220`), every speed command in four runs matched [code]:

| When | Sends | Confidence |
|---|---|---|
| Contact with another car (byte `+0x281` is 0 or more) | `0x52` (car on the right) or `0x62` (left), then `0x42` | [code]; sides [seen] in pictures of two contacts |
| `+0xD2` set (up to 80) | `0x10` | [code]; what it counts is [unconfirmed] |
| `+0xD8` is -112 or 400 | `0x27` | [code], never seen |
| Hard hit on a wall (`+0xF0` is 32 or 10) | `0x57` (wall on the right), `0x67` (left) | [code]; pictures |
| Scrape along a wall (`+0x9D` is 16 or 10) | `0x53` (right), `0x63` (left) | [code]; pictures |
| Bit 8 of the left wheels' ground word (`+0x1BE`), of the right's (`+0x1C0`) | `0x60`, `0x50`, at most every 32 frames | [code]; the ground is the kerb (pictures; docs/games/daytona.md, "The ground") |
| Bits 2-3 of either (rough ground) | `0x42`, 20 frames later `0x32`, over and over; standing still `0x10` | [code] |
| Otherwise, speed `v` (`+0x18`, km/h) under 64 | `0x20 + (63 - v) / 8`: CLUTCH 7 standing, 0 at 56-63 | [code], all matched |
| Otherwise | `0x38 + (v - 63) / 64`: CENTERING 8 and up with speed | [code], all matched |

So section 1's "staircase" `0x20`-`0x27` is the car slowing down or pulling away, not an effect of holding the wheel.
Other bytes: `0x01`, `0x03`, `0x07`, `0x08`, `0x09` once each at a change of game mode; `0x07`, `0x70 + a + b`
(from two settings), `0x10` together before a race [code; meaning unconfirmed]; `0x82` and
`0x83` in the test, which then read back the board's switches and the "HANDLE VOL" [code].

### 7.3 Sega Touring Car Championship and Indy 500 (register 4, every frame)

**`stcc`** works out one signed force (`0x5DE00`; sent by `0x5F770`) [code]:

| Force | Sends |
|---|---|
| under 1 either way | `0x38` |
| to one side, n = 1-7 (7 from 7 up) | `0x50 + n` with the wheel held right, `0x60 + n` left |
| not driving (`0x20A8B0` is not 0) | `0x34`; `0x30` in menus and attract |

The force is 1.5 x the front tyres' sideways force x an angle that is zero with the tyres
running straight (their slip angle, as read), x (1 - how far they are past their grip). So it is steering weight:
it grows with cornering, falls away when the front slides, and turns up with the wheel centred
while the car slides. There is no command for a crash or for the ground: those only show through the tyre forces. In a run at speed, `0x60`
(a quarter of the way over) already gave level 7.

**`indy500`** shares its frames out between layers (`0xE730`; a two-frame queue). Predicting them gave
10,731 of 11,011 race frames; nearly all of the rest are the first frame of a new kick [code]:

| When | Sends |
|---|---|
| Touching a wall (`0x544150`: 1 right, 0 left; pictures) | `0x5n` (right wall), `0x6n` (left), n = 4, 3, 3, 2, 2, 1, 1, 0 over 8 frames, held at 4 while the contact lasts |
| A hit on another car (`0x5440B0` is 1), from the next frame | `0x5n` or `0x6n` fading by the same steps from a strength of the hit's own, 2 to 6 seen; or a single `0x50`, or nothing, for a light touch (2026-12-28, six drives; docs/games/indy500.md) |
| Otherwise frame 0 of each 4 | `0xB0`, or `0xB7` with a front wheel on the grass |
| frame 1 | `0xA0`, or `0xA3` on the grass |
| frames 2 and 3 | `0x35` on the road, `0x40` on the grass, `0x30` standing still |

The cycle `0xA0`, `0x35`, `0xB0` that section 1 took for a menu's self-test is normal driving.
There is no cornering force: only the centring and the kicks. The sides of the kicks also swap with the sign of `0x53C708`
(always positive in these runs) [code; unconfirmed what it is]. `0xAn` and `0xBn`
have no name anywhere; that they are a second and third layer (friction, vibration?) set beside the centring
is [unconfirmed]. `0x73` is sent for 40 frames
before the rolling start, `0x71` for one frame as the selection starts, `0x07` around it, and
`0x0A`, `0x98`, `0xC0`, `0x10` once each at boot (frames 593 to 603). What the steering board makes of them all is
section 9.

### 7.4 Sega Rally Championship (register 4, every frame)

A signed level of 1-32 steps, its own family [code]: `0x80 + (n - 1)` pushes **right**,
`0xC0 + (n - 1)` pushes **left** (`0x80`-`0x9F`, `0xC0`-`0xDF`). The direction is the game's own: on the car
select screen it runs the wheel as a servo towards the centre, and a wheel held left gets a steady `0x94`, one held
right a steady `0xD4`. The decoder has the sides this way since 2026-12-23.

| When | Sends |
|---|---|
| Nearly standing still (`0x20B0B4` under 0.023) and on the selection screens | The servo (`0x5D8750`): towards a target angle, against the wheel's speed |
| Racing | (`0x5D8C40`) the front tyres' force and slip, less a part of the wheel's change when it moves fast; through a 64-step curve |
| Level 0 | Never silent: the smallest push, three frames left (`0xC0`), one right (`0x80`; `0x7E` in a race, where the sum comes out one lower, which looks like a slip in the game's code) |
| A crash (`0x2142C8` = 1) | Full level (`0x9F` or `0xDF` in most) to one side for as many frames as the blow is hard (its size / 8: 1 to 49 seen) |
| Rubbing along something: a wall touched again within 30 frames (`0x21396C` = 1); or a wheel on grass, kind 6 (= 2) | `0x15` once, the steering force again from the next frame; `0x10` when it ends (= 3). Grass by the pictures (docs/games/srallyc.md, "Contacts") [seen]; water, which this said at first, sends nothing |
| A light touch: also `0x2142C8` = 1 | The same rule, but the level is the blow's size times about 0.6 and it lasts size / 8 frames: for a brush 1 to 6 frames under full level, which in the bytes looks like steering |
| Another car | Nothing. The game plays its bump sound and restarts `0x20AFA4` |
| Boot, attract | `0x00`: the wheel is free, whatever it is turned to |

All levels are scaled by a setting (`0x20201F` / 8; 4 by default) [code], taken to be the game's STEERING FORCE [unconfirmed].
Held at other values in two scripted runs (47 crashes) the full level still came from nothing but a crash
[seen], and from this many of them: none at 0 (the highest level is 31), 7 at 1, 14 at 2, 23 at 4, 28 at 6, 30 at 8.
So below 4 the pad misses more crashes; the rumble does not allow for it. The DRIVE BD TEST page sends `0x07`
and waits for a reply: with no board modelled it stays empty, so what it names is not known.

### 7.5 The others

**`overrev`, `sgt24h`** do send a force (section 1 and their pages said not): in the byte at
`0x1C0000A`, shared with the lamps [code]. Bit 1 is the side (set with the wheel left), bits 4-7 the level
0-15. The rest are lamps. Both every frame, only while racing. Average level at speed, wheel left / right of the centre by:

| | 6 | 16 | 32 | 64 | 112 (of 128) |
|---|---|---|---|---|---|
| `overrev` | 5.0 / 0.1 | 6.4 / 5.4 | 8.2 / 8.0 | 13.4 / 13.1 | 13.4 / 10.7 |
| `sgt24h` | 1.0 / 1.0 | 7.9 / 7.8 | 8.7 / 8.8 | 10.5 / 10.7 | 11.5 / 11.8 |

`sgt24h` looks it up by wheel angle and speed (`0x58BB0`), lets it change by 4 levels a frame at most, and shakes it by a
16-frame table for some grounds (`0x5922C` on). `overrev` adds up a car force, a table for the ground and a setting
(`0xDD2A4`), and is noisier. Both have a STEERING FORCE setting or test. That depends on the cabinet
type (`sgt24h`: the word at `0x510E4C`, I/O types A to E = 0 to 4; `overrev` and `overrevb`: the byte at
`0x590D07`). Held at each value in a scripted run [seen]: `overrev` 0 and 1 send the force here, 2 to 4 only lamps here and
bytes on register 4 (`0xA0`, `0xB0`); `sgt24h` A as described, B and D nothing here and bytes on register 4 (`0x33`, `0xC0`),
C and E a byte here with another layout (it stays under `0xB0`, not decoded). The rumble plays only the types described.

**Ride cabinets** (a moving seat, not a wheel). `manxtt` and `waverunr` send every byte inverted (`0xFF - n`); n below:

| Set | Seen | Confidence |
|---|---|---|
| `manxtt` | `0x10`-`0x19` most of a race: 1-3 riding straight, 4-8 leaning, the same both ways | [seen]; what else sets it is [unconfirmed] |
| | `0x50` on a gear up, `0x51` down | [code]; up [seen] while accelerating |
| | `0x20`, `0x27`/`0x28` around 109 km/h, `0x36`, `0x54`, `0x60`/`0x6C`, `0xC0`-`0xC2` | sent through a chooser that keeps the frame's highest priority (`0x5F940`) [code]; causes [unconfirmed] |
| | The output test's MOTOR TEST (CLUTCH, CENTERING: FREE, BRAKE, MOTOR) sends `0xA3`-`0xA6` | [named], which is which not separated |
| `waverunr` | One command at a time from a 16-byte queue (pushed at `0xD800`, sent at `0xD7A0`), chosen by one function in work RAM (`0x204130`-`0x204B70`): | [code] |
| | `0x6B`, `0x6D`: a hit, by the contact flag at `0x51E048` (bit 0) and a sign for the side; then none for 60 frames (`0x51B6BC` counts down) | [seen] in every run: walls, barriers; which side is which [unconfirmed] |
| | `0x68`: a hit, for the flag's bits 1 to 4 | [code]; never seen, so what is hit [unconfirmed] |
| | `0x53` at the top of a jump, `0x54` back on the water | [seen] off the wooden ramp |
| | `0x57` onto sand or a bank, `0x52` onto the ramp and other hard ground (`0x51DFF8`: 2, and 3 to 5; the water is -1 and 1) | [seen] for 2 and 3 |
| | `0x2n`: the handlebar's angle, `0x20` none; `0x40`, `0x47`, `0x4F`: the craft rocking | [seen] for the angle; the others [code]. Its test is of valves: PITCH, ROLL |
| `rchase2` | A byte a frame, from numbered motion scripts: `0x501EC8` is 2n - 1 as script n is asked for, 2n while it plays, through a table at `0x2C268` | [code] |
| | Script 1: `0xAF` and `0xF4` in turn, 10 to 40 frames, at blasts and at some of the damage: the cart's own jolt. Script 3: `0xAF`, `0x9F`, 115 frames, seen once | [seen] |
| | The others (`0x96`, `0xF0`, `0xF3`, `0xFB`): the track's bends and drops | [seen] for 8, 9, 13, 24, 28; what the bytes do to a real cabinet [unconfirmed] |
| `skisuprg` | Three layers in turn (`0x4F9E0`): `0x1n`, `0x40`/`0x7n`, `0xD1`; `0x71`-`0x77` with the skis swung one way, `0x78`-`0x7F` the other | [code] for the layers, [seen] for the sides |
| `motoraid` | `0xFE`, always | [seen]: no signal here. Its contacts are in RAM (`docs/games/motoraid.md`, "Rumble") |
| `desert` | Nothing: no byte on register 4 in any run | [seen] |
| `topskatr` | A light chase, bit by bit | [code]: lamps |

### 7.6 What only a wheel or a cabinet can settle

- What each family feels like, above all SPRING beside CENTERING, whether CLUTCH is friction, and what UNCENTERING does.
- Whether a family stays on until the next byte of the *same* family (layers, as `indy500`'s turns
  suggest) or any byte replaces the last.
- How long a kick lasts when `daytona` sends it once; how strong a level is; whether levels 8-15 of CENTERING are a
  second range (`daytona` uses them for speed, `stcc` 8 for "no force").
- That `0x5n`/`0x6n` turn the wheel left/right on `stcc` and `indy500` too, and the sides of
  `overrev` and `sgt24h`: taken from "back to the centre", which a stable wheel needs.
- What a real board answers, and whether `srallyc`, given one, behaves differently.

### 7.7 What this meant for the rumble

Corrected on 2026-12-23 (section 6): `daytona` played the slow-speed level as jolts and ignored the real
ones, `srallyc` ignored crashes and had the sides swapped, `stcc` buzzed through every corner, and
`overrev` and `sgt24h` had none.

### 7.8 Reproducing it

`make ff-trace GAME=... FF_FRAMES=... INPUT=... FF_OPTS="..."` writes `OUT/ff-trace.csv`. With
`G=gas=0xff@2300-9000`:

| For | GAME, INPUT, FF_FRAMES, FF_OPTS |
|---|---|
| Daytona, driving into walls and cars | `daytona`, `coin-start,$G,wheel=0x20@3600-3900,wheel=0xe0@4200-4500`, 9000, `v=0x505198:i32 wall=0x50521d:i8 hit=0x505270:i8 car=0x505401:i8 left=0x50533e:u16 right=0x505340:u16` |
| Daytona's test, ROLL RIGHT 1-3 | `daytona`, `test@1300-1330`, `view4@` at 1400, 1420, 1440, 1460, 1480 (3 frames each), `start@1520-1523,view4@1600-1612,view3@1900-1912,view3@1940-1952,view3@1980-1992`, 2300; one more `view4` of 13 frames, 40 apart, per item up |
| Sega Rally's servo | `srallyc`, `coin-start,wheel=0x20@1500-1700,wheel=0xe0@1800-2000`, 3000 |
| Sega Rally's crashes | `srallyc`, `coin-start,$G`, 9000, `fx=0x2142c8:u32 frames=0x2142cc:i32 size=0x2142d0:i32 rub=0x21396c:u32 car=0x20afa4:u32 water=0x2138c0:u32` |
| Sega Rally, cars | the same with `coin-start,gas=0xb8@2300-9000,wheel=0x7a@2800-3400`: hits at 4069, 4192-4285 (leaning on one), 6040, 6940 |
| STCC, a slalom | `stcc`, `coin-start,$G,wheel=0x60@3940-4000,wheel=0xa0@4060-4120`, 5000, `slide=0x20ac74:f32` |
| Indy 500's layers | `indy500`, `coin-start,$G,wheel=0x20@3600-3900`, 9000, `turn=0x53c2b0:u32 ground=0x53c600:u32 wall=0x544150:u8 kick=0x521b90:i32` |
| OverRev, Super GT 24h | `overrev` or `sgt24h`, `coin-start,wheel=0x40@3720-3780,wheel=0xc0@3840-3900`, 4300; the `lamps` column |
| STCC's walls | `stcc`, `coin-start,$G`, 6100, `wall=0x20acc8:i32 car=0x20accc:i32 v=0x204634:i16` |
| OverRev's walls | `overrev`, `coin-start`, 6200, `hit=0x595a45:u8 shake=0x595a96:u8 v=0x595ab8:f32` |
| Super GT 24h's walls | `sgt24h`, `coin-start` (right, from 3210) or `coin-start,wheel=0x60@2700-2760` (left, from 2892), 3500, `touch=0x52c078:i32 sound=0x52bb74:u32 v=0x51119c:u16` |
| Super GT 24h, cars | `sgt24h`, `coin-start,gas=0xff@2300-9000`, 5000, the same columns: cars touch the player's at 4523, 4565, 4662, 4809 |
| Wave Runner | `waverunr`, `coin-start,throttle=0x00@1300-1700,throttle=0x00@1900-99999` (then `handlebar=0x20` or `0xe0` `@2700-3000` and `@4200-4500`), 6500, `contact=0x51e048:u8 type=0x51dff8:i32 v=0x51df64:f32 clock=0x511fc0:u16`: hits from 2430, the ramp at 4715, the landing at 4862 |
| Rail Chase 2 | `rchase2`, `coin-start`, 7000, `m=0x501ec8:u32 hp=0x501e70:u8 on=0x501f38:u32`: jolts from 2864, damage from 3036 |
| Motor Raid | `motoraid`, `coin-start,throttle=0xe0@2300-99999`, 7500, `flag=0x57bb6c:u8 v=0x57b930:f32 clock=0x517bc0:u32`: walls from 2934, a bike at 3875; with `throttle=0x60@2500-99999` none |
| Desert Tank | `desert`, `coin-start`, 7500, `armour=0x500494:u32 mode=0x521288:u32`: hits from 2767, a heavy one at 4085 |
| Manx TT, leaning | `manxtt`, `coin-start,throttle=0xff@2300-9000,bank=0x30@3300-3450,bank=0xd0@3600-3750`, 5500 |

The drives of `stcc` and `overrev` in section 6 that need a steered line. The wheel is `FRAME:TARGET` in hex: from that
frame it moves 4 a frame towards the target, from `0x80` (`w += max(-4, min(4, goal - w))` once a frame, written out as
`wheel=W@A-B`). With plain steps the `overrev` ones hit walls. Two machines gave the same contacts (frames within one,
by how the trace counts):

- `stcc`, `coin-start,gas=0xff@2300-99999`:
  - No contact, 4,400 frames: `4015:8c 4040:9c 4190:8c 4340:9c 4365:8c`. No hit rumble; the ground rumble for 8 frames
    from 4131.
  - A car from the side, 7,900 frames, with `gas=0@7820-7859,gas=0@7880-7899`: `7740:74 7780:64 7800:48 7840:64`. Nine car
    bumps, every 11 frames from 7805; the walls before are from qualifying.
- `overrev`:
  - No contact, 3,270 frames (a wall follows at 3277), `coin-start,gas=0@2100-99999,gas=0xff@2910-2959,gas=0xff@3210-3259`:
    `2335:48 2360:64 2385:48 2410:80 2435:64 2460:48 2485:80 2585:8c 2610:9c 2710:80 2760:9c 2785:b8 2985:80 3085:48 3110:80
    3210:b8`. Silent.
  - Into the back of a car, 2,720 frames, `coin-start,gas=0@2200-99999`: `2340:48 2360:64 2380:48 2400:64 2420:48 2440:80
    2460:64 2520:48 2540:80 2620:9c 2640:b8 2660:80`. One bump, at 2557.

*Open:* `overrev`'s wall strength follows `0x595A96`, which is also high (14 to 24) in some slow hits, so those play at 1.0.
Whether that is too strong needs a pad.

## 8. Wheel force (built 2026-12-25, experimental)

**Tried on one real wheel**, a G29 on Windows [the player's words, issue #25, 2026-12-30]: with the board model (section 9),
25% Strength was barely felt and the 60% that was the most then was "soft but better". The pull to the middle, hits on cars
and the grass were felt, and the wheel did not swing when let go. Walls were felt least: at 60% a wall's push (21.0%) is
less than the road's pull (24.7%, table in 9.2), and towards a wall both go the same way. Strength goes to 100% since;
at 80, 90 and 100% [2026-12-31, the same player] the force
felt "more balanced" and 100% "was enough", though a second and third wall hit were hardly felt. Releases before the board model sent a wall at 34.3%, which was called good, and the pull
as the wheel's own spring effect, which was not felt at all, even at 100%. That player's log: about 5 minutes of force at 60%, writes under
0.1 ms on average, and one stop as a runaway in a race, on a wheel that was the right way round; what the wheel did then is not in it. What else was tested used a recorder, made-up
wheels and a virtual device made through uinput. For players: [wheel-force.md](wheel-force.md).

**Since 2026-12-28 the force itself is the steering board's**, section 9: one signed motor
force, played as a constant force, the pull to the middle included. This section is what is
around it: which wheels, the test, the limits and stops, the two systems.

**Clean room.** A separate reader took facts from the **source code** of the projects below
and wrote [force-feedback-spec.md](force-feedback-spec.md); the implementer saw only the
spec (with our repo, official documents and the source of the `evdev` and `windows`
crates); a third agent checked for copying.

The projects in this table are those read for the **first build** (2026-12-25), not for section 9:

| Project | Version | Licence |
|---|---|---|
| Linux kernel (input and HID drivers, uapi headers, documentation) | commit 569b416e5104 | GPL-2.0, most files or-later; uapi headers with the syscall note |
| berarma/new-lg4ff | 2092db19f7b4 | GPL-2.0-or-later (file headers) |
| gotzl/hid-fanatecff | 426b20fa841d | GPL-2.0 |
| Kimplul/hid-tmff2 | 431d0b63e2b7 | GPL-3.0 as a repository; the two `.c` files read say GPL-2.0-or-later |
| JacKeTUs/universal-pidff | efd9b4af075d | GPL-2.0-or-later (file headers) |
| JacKeTUs/simagic-ff | 6fa8c4bc6e9a | GPL-2.0-or-later (`hid-simagic.c`); its header with the device ids says GPL-2.0 only |
| libsdl-org/SDL | release-3.4.22 | Zlib |
| Boomslangnz/FFBArcadePlugin | 85bdf2a56ff0 | GPL-3.0 |

The 4 ms output tick is our own choice (8 until the pull to the middle came to be played by
it).

**Scope**: `indy500`; Linux (evdev) and, since 2026-12-25, Windows (DirectInput, little run
on Windows, below). Settings > Controls > Wheel force, and on Linux the command line.
Other games and macOS get no wheel force; pad rumble is as before. Nothing touches
emulation: the state hashes are the same with it on (`make wheel-rom-test`).

**Pieces** (`crates/play/src/wheel_force/`): `feel.rs` (the board's motor to a
force, section 9.2), `engine.rs` (limits and stops), `guard.rs` (sections 9.3 and 9.4), `sender.rs` (what is written and when),
`output.rs` (a thread of its own makes every call on the device), `evdev.rs` (Linux, the
`evdev` crate), `device.rs` (which wheels, and their settings), `push_test.rs` and
`cli.rs`.

**Safety**, our own numbers unless said:

- Off by default; per wheel; only after the push test. Starting a new test clears the
  pass (once its first push is asked for; leaving its first screen changes nothing), and
  it only passes on what the player felt. It is passed once both directions are found:
  force is saved as on, with F10 to stop it, and only "Turn it off" turns it off. The stop
  input is chosen after that, or not; on those screens F10 and the stop button end a push
  without holding the force off.
- A push that moved the axis under 5 degrees is followed by the next strength, on "Push
  again", a wheel button or "I felt nothing": the one G29 reported moved 0 to 2.7 degrees
  at 15% of full (its friction) and 68 to 94 at 25%.
- **The floor** (`wheel_min`): where the test saw the wheel still (under 5 degrees) at one
  strength and move at the next, a force of size x of the board's most is sent as floor +
  (Strength - floor) x, floor the strength it stayed still at, 15% and a third of Strength at
  most, with the lowest of x fading from nothing (section 9.2). A "minimum force" like
  this is what simulator guides advise for these wheels (below); theirs are opinions, not
  measurements. It is never over Strength and is ramped with it. A wheel that
  moved at the first push (15%), was never read, or answered inconsistently gets none.
  A wheel passed before this has none until it is tested again.
- A push counts as sent once it reached its strength without the wheel being lost, and is
  asked about once it has ended. One that did not is repeated, three times at most. At the
  strongest push a second wheel button with nothing seen to move counts as "I felt
  nothing". Never over 35%.
- Every push (level, peak written, uploads, how far the axis moved), input and result of
  the test is in `play.log`; on Windows also the force feedback state, gain and each
  effect's status (read only).
- Only the G29, G27, G25, DFGT and DFP. An id a wheel has only until its driver wakes it
  (046d:c294, c261, c26d; 044f:b65d, b664, b691) gets none: it could be any model. Direct drive is refused,
  and so is any wheel not on the list, since it may be direct drive. The G920 and G923
  are refused for now: their commands queue, and it is not proven that rumble stays out
  of the way.
- The device opened must have the vendor and product it was taken to have. Two connected
  wheels of one model get no force.
- Strength 50% of full to start, 100% at most (60% until 2026-12-30: a player who drove at 60% called it soft); that is of everything together,
  the pull to the middle and its damping included. (Until 2026-12-28
  it started at 30 to 50% by the push the wheel first moved at.) A strength the player
  set is kept (`wheel_strength_auto` marks reModel's own).
  Force rises at 8 full forces a second at most, falls at once.
- **The pass is for one way round**: `wheel_tested_reversed` keeps whether the steering was
  reversed in reModel when the wheel was tested. The other way round it counts as not
  tested. That is for files changed outside the player; a change of the steering's axis or
  direction in it cancels the pass for good. Both are `joy/pass.rs`. A pass without that
  line, from an earlier release, counts for steering that is not reversed. A runaway (9.4)
  stops the force and leaves the pass as it is.
- Nobody there: no pedal held (16 of 255 off its rest) or moved and no button changed for a
  minute of game frames: out over a second, back over a second once there is
  (`wheel_force::Presence`). The steering does not count: our own force can turn it.
- No force until the window has the focus, the wheel has been turned 5 degrees since the
  game started and the race clock runs.
- Ramped in over a second after any stop, jump, loaded state, reset or replug, the board's
  movement (`Motion`) from its start; its commands come from the state.
- Stops: pause, menu, photo mode, state load, leaving, quitting, lost focus, 150 ms
  without a game frame (judged by the output thread's clock), F10 or the stop key (until
  turned on again from the pause menu) and an upload error (until restart). No force in
  link, network or `--fast` runs.
- The screens' own pushes are the test's only: pulses of 35% at most, warned 3 s ahead,
  and the stop step's steady push, at the strength the directions were found at (35% at
  most, 10 s at most), which needs renewing every 300 ms (a hung screen lets go).
- Effects last 300 ms and are uploaded and played again every 100 ms: a hung player
  leaves the wheel free. A killed one has its effects erased by the kernel (Linux; on
  Windows this is unconfirmed, below).
- A panic anywhere in reModel stops the force before anything else is done, puts
  autocentre back, and no force can be turned on again until reModel is restarted.
- A wheel that will not open is said on screen with the reason, and tried again once the
  game has been paused (armed by a turn and faded in, as at any start).
- The wheel's own autocentre is off while we play. A marker file (`wheel-autocentre` in the
  data folder), left before that, has the next start put it back for a killed player.
- The guard against a wheel that takes left for right: sections 9.3 and 9.4. A let go wheel that swings has only
  the damping (9.4).
- A wheel with force gets no pad rumble. Gain is never written.

**Our own choices**, beyond or short of the spec (its own list is at its top):

- A wheel whose old autocentre could be read (new-lg4ff's sysfs) is not read: the
  value put back is the plug-in one, off.
- No force until the wheel's turning range was measured or read from its driver:
  `wheel_force/range_gate.rs`, asked for a game (`allowed`), by the page and the test
  (`Force::offer`, `poll_run`) and by the terminal's test. A number typed into `devices.txt` or set with the slider does not
  count (`joy/range.rs`). `wheel_force = on` and `wheel_tested` are kept, so force is back
  after that one step.
  The code behind the gate still has an answer for an unknown range (270 degrees for
  arming, 900 in the test, the game's lock for the board), which nothing now reaches.
- The board's steps go by the same scale as the steering (`joy::range::scale`), so that the
  force's full lock is the game's.
- The stop key or wheel button is the player's (F10 always works too). Esc stops like
  the menu does, not until restart.
- The direction question is answered by turning 45 degrees and holding for 0.7 s (not on
  Windows: there only the keys and buttons). The 45 degrees are from where the wheel was
  before the push, on that side of the centre, with 20 degrees of it turned since the
  question; a turn against what the axis saw during the push repeats the push. After a turn that does
  not count (that one, or a wheel held over from before the question) the screen says to
  bring it back to the middle first.
- `devices.txt` has `wheel_tested` and `wheel_stop` beside the spec's keys. The
  `wheel_centring` of releases up to 0.26 is read over.

**Testing**: `make test` (recorder and made-up wheel), `make virtual-wheel-test` (a
virtual device: profiles, unplugging, a hung and a killed player, `gilrs` beside it),
`make wheel-rom-test` (the game itself), `make wheel-sim` (9.4), `make wheel-replay LOG=FILE`.

**Not done**: other games, and everything only a wheel can settle.

### Windows (experimental)

Written from the spec and Microsoft's documentation, checked by clippy for the Windows
target and by tests against a stand-in for the calls. One report on #25 (0.25.0, Windows
10, a G29 with its switch at PS4, shown as 046d:c24f): the wheel is found and taken, the
steering keeps arriving, pushes go both ways; 10% of full was not felt and 15% barely. `directinput.rs` holds the logic (and builds with the tests on any
system), `directinput/win.rs` the calls (`windows` crate, DirectInput 8).

- One game controller with the steering's vendor and product (`DIPROP_VIDPID`); two get no
  force. Same list of wheels as on Linux, except that a G29 at PS4 (046d:c260), which has
  no driver on Linux, is allowed.
- One axis, direction 0; magnitude = -push x strength. Effects are 300 ms long, never
  infinite; renewed every 100 ms (`SetParameters`, then `Start`); stopped and unloaded
  before the wheel is given back.
- Exclusive and foreground. In a game it is taken once a force is to play and kept through
  a short silence or a wait; a pause, a lost focus, a stop or leaving gives it back. The
  test's screens keep it from their start to their end (not without the focus), so the
  wheel's own centring cannot move it between pushes; turning the wheel answers nothing
  there, only the arrows and the buttons. Lost (input lost, not acquired, another program has it):
  stop, release, arm and fade in again. Refused for 2 s: off with the code on screen,
  tried again after a pause.
- **A crash or a kill:** the effect is started once for a
  finite 300 ms and started again while wanted, and Microsoft documents that such an effect
  "stops playing when the time has elapsed" ([Effect
  Playback](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee417540(v=vs.85))).
  So a push should end within about a third of a second. **Not tried on a real wheel**, and
  a wheel maker's driver could behave otherwise.
- COM is initialised (multithreaded) on each thread that opens the wheel, before
  DirectInput and until its last interface is let go. `DirectInput8Create` does not ask
  for it; the effect driver it loads is a COM object, our threads are our own (no other
  kind of apartment to clash with) and pump no messages, which the multithreaded one does
  not need.
- On quit the test and the game's output are closed and every device thread waited for
  (1.2 s at most) while the window is still there.
- Strength 50% to start and 100% at most, as on Linux. Set in `engine::Limits`. A wheel never
  passed starts from these, whatever an earlier release wrote in its file.
- A constant force is the only effect ever made. The driver's spring is not used: how a driver
  applies one is not known, and it cannot be the board's.
- `DIPROP_AUTOCENTER` is set off before acquiring if it was on, and on again only when the
  wheel is closed (leaving the game, the end of the test, quitting): it is on or off, so
  it cannot be eased back. A marker file has the next start set it on after a killed run.
  Asking is all this is: a maker's software may not follow, and the wheel may need
  plugging in again or its centring slider moved in G HUB. If it cannot be read or turned
  off, the page says the wheel may pull by itself and that Strength is of what reModel
  sends.
- If DirectInput cannot read the wheel's position for 1 s, off until restart.
- Only its X axis is read, so a wheel that steers by another axis than its first gets no force. That the first
  axis reModel numbers is X on every wheel is unconfirmed: the one Windows listing of a real wheel we have, a Moza's, fits; there is none
  of a G29.
- Steering check: DirectInput's own reading of the axis is compared with the steering
  reModel reads (`gilrs`, Windows.Gaming.Input). If the first turns a tenth of its half
  range while the second stays exactly where it was for half a second, the wheel is
  released and force is off until restart.

**For a tester** (`play.log`, the lines starting `wheel force`), with a hand on the power
switch:

1. Which ids the wheel shows with the switch at PS4, with and without Logitech's software,
   and that "force feedback listed" is yes, and constant force.
2. Does `SetCooperativeLevel` succeed from the force thread, and `Acquire` with the player
   in front (no `0x80070005` or `0x80040205` that stays)?
3. Is autocentre reported, turned off, and back on after the game, the test and quitting?
   Does `SetProperty` succeed before `Acquire`?
4. The direction test: does each push go the way said, at a gentle strength?
5. Does steering still arrive while the wheel is taken (the log says so)? Does force stop
   falsely with "the steering stayed" while it works?
6. Renewal: any tick, gap or weakening every 100 ms under a steady push?
7. Alt-Tab, Windows key, a notification, the pause menu: free at once, back after a turn
   of the wheel?
8. F10 and the stop button; then end the process in Task Manager while pushed: free
   within a moment? Is autocentre on after the next start?
9. Unplug while pushed, plug in again.
10. The pull to the middle: towards it and never away from it, no shaking there, and hands
    off it comes to rest.

### Public guidance on minimum force and centring (read 2026-12-26)

No maker publishes values. The minimum force figures are **guide writers' opinions, not
measurements**, for the G29 and G920:

- 12%: [Coach Dave Academy, ACC](https://coachdaveacademy.com/tutorials/how-to-set-up-your-logitech-g29-for-acc/)
  (8 to 12%, the wheel is "dead" in the centre without it); [Brian Koponen,
  iRacing](https://www.briankoponen.com/iracing-logitech-g29-g920-settings/).
- 5 to 20% for entry-level wheels: [Driver61,
  iRacing](https://driver61.com/sim-racing/iracing-force-feedback-setup/).

The one G29 reported to us felt nothing at 15%. Centring: Logitech says a game with force
feedback "takes full control of the wheel" and G HUB's centring spring then has no effect
([support](https://support.logi.com/hc/en-ca/articles/15583220063255-The-force-feedback-on-my-wheel-has-changed-and-I-can-no-longer-use-the-center-spring-force-setting-in-G-HUB-to-adjust-the-strength)),
so ours has to be felt by itself.

## 9. The steering board, modelled (EPR-18261: `indy500`, `stcc`)

Since 2026-12-28 the steering board itself is modelled in our own code
(`crates/model2/src/wheel_board.rs`): the game's bytes go in, one signed motor force comes
out. No chip file is needed or read.

**Where the figures come from.** Which bytes a game sends, when and for how long is from
our own recordings. What the board makes of a byte is **second-hand and unconfirmed**: it
comes from a checked list of facts that a separate reader found in other people's programs, not
from a manual, and nobody has measured a board with us. Where our recordings support a reading, the table says so; for strengths, curves
and times they are silent.

**Units.** Motor power runs from -63 to +63, plus is right (clockwise). A *step* is one
unit of the 0 to 255 wheel reading, centre `0x80`; at our 135 degrees of lock (`0x10` to
`0xF0`) it is 1.2 degrees. n is a command's low three bits.

**Two halves.** `Commands` is what the game last told the board: the chosen effect, the
offset, the centre, the vibration's settings. It changes only with the game's bytes.
`Motion` is what follows the rim: the vibration's clock, the look at the rim's speed. It is
stepped 500 times for each emulated second and belongs to whoever plays the force, so
nothing a real wheel does can reach the emulated machine.

`Commands` is kept by the machine's drive board (`model2::drive`), wheel or no wheel, and is
in the save state of `stcc` and `indy500` (`REMODEL-STATE-4`, docs/usage.md). States of
those games from before are still read: they have no commands, so the model takes the offset
the game races at (3 in `indy500`, 1 in `stcc`) and waits for the next command, which comes a
frame later. The board's reply to the game is still always `0xFF`; the state hash does not
cover the board and is the same as before. `Motion` is in no save state.

A push, an outward force and a spring have the power **P = 2 x (2n + offset)**.

| Bytes | What the model does (second-hand, unconfirmed) | Our recordings |
|---|---|---|
| `0x50`-`0x57`, `0x60`-`0x67` | push left, right at P | support the sides: `stcc` sends `0x6n` with the wheel left and `0x5n` with it right, which centres only this way round |
| `0x30`-`0x37` | centring: 128 x sin(180 x d / 256 degrees) at d steps out, cut off at P. A rim exactly on the centre keeps the force there was | support "centring": the games' test pages call it that. Silent on the curve |
| `0x38`-`0x3F` | the same with 512 for 256: half as steep | as above |
| `0x40`-`0x47` | outwards at P; from the exact centre, right | `indy500` on grass only; silent |
| `0x20`-`0x27` | a brake, half P | never sent |
| `0xAn`, `0xBn` | a square vibration on top: left first, 32 ms x n (`0xAn`) a side, n + 1 strong (`0xBn`) and 1 more for each 8 steps from the centre. None if either n is 0. Sending it again does not restart it | silent |
| `0x10`-`0x1F` | no force and no vibration | support "no centring": the test page's level 0 |
| `0x01`, `0x08`-`0x0F` | everything back to its start but the centre; offset 2 | silent |
| `0x70`-`0x7F` | offset = 2 + half the low digit | silent |
| `0x00`, `0x02`-`0x05` | weak centring, 2 at most; the offset is 1 afterwards | silent |
| `0x9x`, `0xCx` | the centre's high and low digit; a centre of `0xFF` is taken as `0x80` | silent |
| `0x06`, `0x07`, `0x80`-`0x8F`, the rest | nothing | silent |

- A command holds until another replaces it, never less for its age.
- `0x70` and up never replace the running effect.
- **Damping**: every 36 ms the model looks how far the rim has moved, and takes 1 of 63
  against it for each step. With `0x3n` and the weak centring only. While a vibration runs,
  one side only; which one is our choice, and no game we run sends the two together.
- So in `indy500` the offset is 1 in the selection (`0x03`) and 3 in the race (`0x73`,
  sent for 40 frames before the rolling start): `0x35` is a spring up to 26 of 63 (41%),
  whole 17 steps (20 degrees) out; `0x30` up to 6; grass (`B7 A3 40 40`) is 6 outwards with 8 either way,
  changing every 96 ms: about five times a second.

Tests: `make test` (`wheel_board`): every row above, the road without a dip, the grass.

### 9.1 Where the rim is

The byte the game reads is too coarse and a frame old for a force that follows the rim, so
the output thread reads the axis itself in every tick (`wheel_force::Axis`, `output::Rim`): on
Linux the kernel's present value (`EVIOCGABS`, which takes no event from anyone), on Windows
DirectInput's state of the taken wheel. It is read by the wheel's own calibration (ends,
centre, inversion), without the noise band and the player's dead zone and curve. If it
differs from the player's reading by more than 15% of the turn for a second, it is another
axis (a mapping between the two, say): the thread then goes by the player's until the wheel
is opened again, and the log says so. The game never sees this reading; its own byte is made
as before. `--ff-log` has it as `rim=`.

With a reading of its own, Linux now has Windows' two stops as well: steering that no longer
arrives while the wheel turns, and a wheel that cannot be read for a second.

### 9.2 From motor power to the wheel

`wheel_force::feel`. All of it in parts of the wheel's full force; the numbers are our own.

1. The board model's force, -1 to 1 of its motor.
2. The **curve**: `floor x ease + (strength - floor) x power`. Ease rises in a straight line from
   0 at 2% of the motor to 1 at 10%: a force too weak for the wheel's own friction is lifted over
   it, and one next to nothing stays that. The floor is the friction the push test measured, at
   most 15% and at most a third of the strength.
3. The board's **brake**, at most a third of the motor at half a turn a second (neither game
   sends it).
4. **Damping**, only while the board pulls to the centre: 10% of the strength for each 100 steps
   a second (120 degrees), the board's own 5.7% included. A push is never damped, so a hit stays
   whole.
5. Never over the strength. It rises by 8 full forces a second at most, falls at once, and passes
   through nothing to change sides.

**Why 10%.** A spring that answers late drives a wheel on. A made-up rim (0.02, 0.04 and 0.08 kg m2,
nothing but friction to slow it) is let go 45 degrees off the centre on the road's spring; the table
has the damping, in 5% steps, from which all three are at rest within 2 s (0: the board's own
is enough; -: not up to 25%), at 50% strength, by the friction as a part of 2.2 Nm.

| Floor | Delay | 0% | 2% | 5% | 10% | 15% | 20% |
|--:|--:|--:|--:|--:|--:|--:|--:|
| 0 | 30 ms | - | - | 20 | 0 | 0 | never moves far |
| 0 | 60 ms | - | - | 25 | 0 | 0 | never moves far |
| 8% | 30 ms | - | - | 25 | 10 | 0 | 0 |
| 8% | 60 ms | - | - | - | 20 | 0 | 0 |
| 15% | 30 ms | - | - | - | 15 | 0 | 0 |
| 15% | 60 ms | - | - | - | - | 10 | 0 |

A G29 whose owner reported to us stood still at 15% of its force and moved at 25%, so gear
drives are taken to be at the right end [one wheel; the delays are guesses, no wheel has been
measured]. A floor is only as high as the friction it stands for, which is what
makes it safe. Wheels with less friction than 10% may swing when let go (9.4). A floor of a
sixth of the strength behaves as 8% does; a rise of the whole strength in 30 ms changes nothing.

**The pull to the middle in numbers**, on the road (`0x35`), wheel held still, parts of the wheel's full force. It goes
out through the same constant force as the kicks, on Linux and on Windows; nothing depends on a spring effect or on the
wheel's autocentre.

| Strength | Smallest force | 5 degrees out | 10 | 20 and more | A wall's hit (`0x54`) |
|--:|--:|--:|--:|--:|--:|
| 30% | 0 | 3.1% | 6.2% | 12.3% | 10.5% |
| 30% | 15% (10% used) | 12.1% | 14.1% | 18.2% | 17.0% |
| 50% | 0 | 5.2% | 10.3% | 20.5% | 17.5% |
| 50% | 15% | 18.6% | 22.2% | 29.4% | 27.2% |
| 60% | 0 | 6.2% | 12.4% | 24.7% | 21.0% |
| 60% | 15% | 19.7% | 24.3% | 33.5% | 30.7% |
| 100% | 0 | 10.3% | 20.7% | 41.2% | 34.9% |
| 100% | 15% | 23.8% | 32.6% | 50.1% | 44.7% |

**Kicks are weaker than in the releases before the board model**, which sent 4/7 of the strength for `0x54`: 34.3% at 60% strength
(now 21.0%), 40.7% with a smallest force of 15% (now 30.7%). What was felt as good was that.

A wheel that stands still at 15% therefore feels no pull at 30% strength until some 10 degrees out, and without
the smallest force none at all there. Standing (`0x30`) it is 4.8% at 50% strength, 17.4% with the smallest force.

Tests: `feel::tests` (the curve; `t09_...` prints the whole table, for `0x30` and the strengths 60 and 100%
too).

### 9.3 The guard

`wheel_force::guard`, for a wheel that takes left for right, so that the pull to the middle drives it out: **if the wheel
runs away outwards while the force pushes it outwards, or lies still far out under force, the force fades out and
the player is told why.** It goes by the rim's movement and the force. It does not try to tell a hand from the
motor and never turns the force round to find something out.

| Cut | When | Back |
|---|---|---|
| Runs | outwards against the pull over 4 stretches of 17 steps, each at least 1.12 times quicker than the one before | slower than 40 steps a second for 1 s, and no longer beyond the lock or near the end |
| Lies still | under 5% of force or more: beyond the game's lock by 8 steps, within 2 steps for 1 s; in the last tenth of the axis, within 2 steps for 6 s | the same |

Out over 0.03 s, back in over 1 s. After a **second** run within 20 seconds of force the force stays off until the player turns it on again
(pause, Wheel force) or the next game starts. (Until 2027-01-01 any second run in a game did that. The one player with a real
wheel, the right way round, had a run on 2026-12-31 and another on 2027-01-01, the second by their account in a big crash [issue #25]:
a driver's runs are now and then, a reversed wheel's come as soon as it is let go.) 

**A wheel the push test measured** (since 2027-01-01) is another matter. The test passes only if the axis and the player agree
which way it went, so once the axis was seen to move 5 degrees the wheel is known not to take left for right
(`wheel_known` in `devices.txt`; a pass of before that is known by its floor, `wheel_min`, which is only learnt from an axis that
moved). For it a run counts only if it reaches the last tenth of the axis, the cut for lying still beyond the lock is left out (the one
near the axis' end stays), and no number of runs ends the force for good. The G29 of issue #25 was cut three times in one evening
of driving: two runs (`daytona`, `sgt24h`) and one lying still (`sgt24h`). What is given up: if the wheel's own
driver is set to reverse its forces after the test, it runs to its end before it is cut, and again each time it is brought back.
On the made-up wheels (`make wheel-sim`, 240 minutes a driver, first and second set): hard driving on a 900 degree wheel was cut 25 and 32
times for runs and is now never; on a 270 degree one, whose end is the game's lock, 42 and 32 times and now 18 and 18. No driver is stopped for good,
nor is a known wheel let go (0 of 600 on each; 3 and 4 before). Turned the wrong way round after its test, it was pushed outwards at its end for 6.0 s at
most (0 of 600 over the limit).

The push test's pass stays; the message suggests the test if the
wheel pulls away from the middle. A middle that the board moves starts the counts again.

What the player sees: "Wheel force faded out: the wheel ran out to one side. It comes back once it is turned back." once for
each kind in a game, "Faded out: ..." on the Wheel force page while it lasts, and a notice when it stays off.
`play.log` has every cut, `--ff-log` has `cuts=RUNS/STILL`.

**A wheel that really is the wrong way round**, let go 10 degrees off the middle (made-up 2.2 Nm wheel, 50% strength, friction and
smallest force 15%): it goes outwards by itself; after 0.6 s, 83 degrees out and at 300 degrees a second, the force is cut, and
it coasts on to 220 degrees, or to its end. Brought back and calm for a second, it has its force back, outwards again. Let go
again, the same, and the force stays off. Turned on again, or in the next game, all of this repeats: two runs each time,
until the test is done again. A wheel whose friction holds against the outward push (some 10 degrees out, say) does not run and
is not cut: it only pulls the wrong way.

Around it: a tick counts for the time it took, up to 30 ms; ticks further apart than that on average over about a second
give no force until a pause, since the guard's times would be wrong. (Until 2026-12-28 it was 10 ms, which writes of
6 ms, each tick waiting for its own, already passed; how long a G29's take on Windows is not known. Writes of 16 ms are in
the sweeps of 9.4. `play.log` has the times: `wheel force   pace: N writes, .. ms each, .. at most; ticks .. ms
apart, .. at most`, each time force ends.) Also: inputs from `--input`, `--replay`, `--joy-replay` or `--nav` open no wheel; the cap is held once more
in the last step before the device (`sender.rs`), where a force that is no number is none.

**There is no swing cut** (there was one until 2026-12-28): it could not tell a weaving driver from a wheel that swings.

### 9.4 How it does, and what it misses

`ride_tests.rs`, `make wheel-sim`: the whole engine on made-up wheels (0.012 to 0.12 kg m2, 1.2 to 8 Nm, 10 to
100 ms late, friction 0 to 15%, drag, a dead zone, fine and coarse readings, 270 and 900
degrees). **Made-up wheels and made-up drivers only: none of this was tried on a real one.** The limits were set
first and were not moved; "near the end" was "anywhere but beyond the lock" while the guard also cut a reading that did not change. The rule's numbers were settled on the first set; the second has other seeds, strengths and floors.

| | Limit | First set | Second set |
|---|---|---|---|
| Wrong way round: how far it runs with nothing to slow it | 100 steps | 0 of 673, 98 at most | 0 of 669, 97 |
| Wrong way round: pushed outwards at rest beyond the lock | 1.5 s | 0 of 2035, 1.0 s | 0 of 2035, 1.0 s |
| The same near the end of the axis | 6.5 s | 0 of 2035, 6.0 s | 0 of 2035, 6.0 s |
| Wrong way round, brought back again and again: runs in two minutes | 2 | **4 of 300**, 4 | **1 of 300**, 3 |
| ... and not stopped | none | 0 of 300 | 0 of 300 |
| Pushed outwards at a clamped reading | never | 0 of 600 | 0 of 600 |
| Corners held 1 to 4.5 s, at full lock too: cuts | none | 0 of 600 | 0 of 600 |
| The right way round, let go for a minute: stopped as a runaway | never | **3 of 600** | **6 of 600** |

What driving loses, 240 minutes each, on a 900 and a 270 degree wheel:

| Driver | Runs + lying still, first set | Second set | Stopped as a runaway, first set | Second set | Time without its pull, second set |
|---|---|---|---|---|---|
| Gentle: corners, now and then 3 to 8 degrees of correction | 2, 10 | 0, 5 | 0, **1** | 0, 0 | 0.2, 0.2% |
| Normal: 8 to 30 degrees, 1 to 3 s at a time | 6, 14 | 7, 9 | 0, 0 | **1, 1** | 0.5, 0.5% |
| Hard: 30 to 90 degrees, 2 to 10 s at a time | 25, 43 | 32, 32 | **3, 5** | **4, 4** | 3.3, 3.8% |
| Weaving without a pause | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 1.6, 1.6% |
| Corrections without a pause | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0.2, 0.2% |

A driver the right way round should never be stopped for a runaway, and is: on the second set twice in 16 hours of gentle and
normal driving, eight times in 8 hours of hard weaving. Turning the force on again is then enough. **With the 20 seconds** (2027-01-01, both sets
together, 16 hours a driver) hard weaving is stopped 5 times, not 16, normal driving once, not twice, gentle driving never, not once; every row
about a reversed wheel is as it was. 45 seconds gave 10, 1 and 1; 120 changed nothing. A drive here is two minutes long, so what
a longer one gains is not in this. The table is from before.

**With slow writes**, 16 ms each, so 20 ms from tick to tick (`slow_writes_...`; "reversed" is in the sweeps both ways, the
rest was run so once): the force stays on, and a wall's push is at nine tenths after 55 ms at most, not 39. A wheel the
wrong way round is still cut each time and stopped for good after its second run or soon after; the free run is over the 100 steps in
7 of 673 and 7 of 669, 149 (180 degrees) at most, and 6 of 300 on each set run more than twice. Worse, both sets together: hard driving is cut two
to three times as often (55 stops as a runaway in 16 hours, not 16), corners held are cut in 40 of 1200 (none), a wheel the right way round
let go is stopped in 25 of 1200 (9), and of the settings below 260 of 648 still swing after a minute (168).

**At 80 and 100% Strength** (2026-12-30; the first set's wheels with only the strengths changed, against 25 to 60%): every wheel the wrong way
round was still stopped for good, in no more runs than before. Its free run before the force ends is longer: over the 100 steps
in 36 of 673 (7 at 25 to 60%), 154 (185 degrees) at most, not 117. With slow writes 6 of 673 were over (none). Of the wheels the right way round and let go, 8 of 600
were stopped as a runaway (3). The test's pushes stay at 35%, and it is what finds a wheel that is the wrong way round.

**Let go**, nothing but the damping stills the wheel; force ends after a minute with no pedal or button, and Strength is what to turn
down. Let go at 45 degrees on a 2.2 Nm wheel of 900 degrees, of 18
settings each (0.02 to 0.08 kg m2, 30 and 60 ms late, floor 0 to 15%), how many still swing over 5 degrees after 6 / 20 / 60 s,
and how wide the worst swings after a minute, degrees each side:

| Friction, part of 2.2 Nm | Drag | 30% strength | 50% | 60% |
|---|---|---|---|---|
| 0 | 0 | 18 / 17 / 15, 68 | 18 / 16 / 15, 77 | 18 / 16 / 15, 78 |
| 0 | 0.1 | 17 / 15 / 15, 49 | 17 / 15 / 15, 61 | 17 / 15 / 15, 64 |
| 0 | 0.4 | 15 / 12 / 11, 25 | 15 / 13 / 12, 36 | 15 / 15 / 13, 39 |
| 0.05 | 0 | 3 / 1 / 1, 25 | 7 / 6 / 6, 49 | 8 / 7 / 7, 54 |
| 0.05 | 0.1 | 1 / 1 / 1, 15 | 6 / 4 / 4, 39 | 7 / 6 / 6, 45 |
| 0.05 | 0.4 | none | 3 / 2 / 2, 24 | 4 / 3 / 3, 28 |
| 0.08 | 0 | none | 3 / 2 / 2, 35 | 4 / 3 / 3, 42 |
| 0.08 | 0.1 | none | 2 / 1 / 1, 29 | 3 / 3 / 3, 35 |
| 0.08 | 0.4 | none | 1 / 1 / 1, 12 | 1 / 1 / 1, 20 |
| 0.12 | 0 | none | none | 1 / 1 / 1, 27 |
| 0.12 | 0.1 | none | none | 1 / 1 / 0, 32 s at most |
| 0.12 | 0.4 | none | none | none |


**Not protected:**

- **A wheel let go may swing until it is held** (the table above). F10 or a pause ends it, and a minute with no
  pedal or button.
- On a wheel that ends at the game's lock (270 degrees), a pull that is the wrong way round holds it at its end for up to
  6 s: a hand in a long corner looks the same.
- A wheel the wrong way round that lies still anywhere else, held by a hand or its friction, keeps its outward push
  (144 and 168 of 2035 on the two sets lay so for over 6.5 s; it was 6 and 0 with the cut for an unchanged reading).
- A run too slow or too even to quicken from stretch to stretch is only seen once it lies still at the end.
- **A reading that freezes** keeps its force: the last pull stays, until a pause, F10 or the minute without a pedal. A reading that
  fails, or a steering that stops arriving while the wheel turns, still stops it (9.1).
- **A reading that is mirrored** or stands still, but stays within 15% of the turn of the player's, is gone by.
- **Waking from sleep on Linux**: the clock that is used stands still meanwhile, so neither the 150 ms stop nor the fade-in
  sees the sleep. If the window kept the focus, the game was not paused and the wheel was not plugged in anew by the
  system, the force goes on as it was, with no turn of the wheel first. A wheel that comes back as a new device has to be turned
  and fades in; so it is after a pause or a lost focus, without the turn. On Windows the clock is taken to go on: the tick
  after the sleep comes late, and the force fades in. [By reading; no computer was put to sleep.]

## 10. The previews (2027-01-01: `stcc`, `daytona`, `srallyc`, `sgt24h`, `overrev`)

`wheel_force::games`. One G29 has played them (issue #25, 2027-01-01): `stcc`, `daytona`, `srallyc` and `sgt24h` "felt really good, very similar" to `indy500` at 100% Strength and nothing was felt at 25%; `overrev` gave none, as it was played in a mode that never drove it (Time Attack, fixed since), and then worked like the others. How strong each is meant to be is not known. Each is off until
turned on for the wheel (Wheel force > Previews; `wheel_games` in `devices.txt`), on top of the push test.

| Game | How its force is made |
|---|---|
| `stcc` | the steering board of section 9, which the machine has. Its `0x5n`/`0x6n` are its steering force and not blows |
| `daytona` | the same model, fed the game's bytes by the player. That `daytona`'s board does the same with them is *unconfirmed*; the families have the same names (7.1). It sends a push once and takes it back later, up to 352 frames (6 s) along a wall in a recording, so a push ends here after 17 frames (0.3 s) and the last pull to the middle is back. Our choice |
| `srallyc` | the game's own signed level of 32, as even steps |
| `sgt24h`, `overrev` | the level of 15 and the side in the lamp byte, as even steps, for the cabinet types of 7.5 |

- The highest level is **half the motor** for the last three: `stcc`'s strongest push comes to 30 of 63 and `daytona`'s to 32, so one
  Strength does for all. A level not said again for 9 frames is over.
- **Driven**: the race clock or state of the game's ground table (section 6); `overrev` the byte at `0x595CA5`, or its clock `0x595CE0` above 0 (Time Attack never sets the first).
- **The guard** (9.3) watches for runs away against any force of the last three and of `stcc`, not only against a pull to the middle.
- **Three times our damping** for those four: their force follows the wheel of two frames ago, so a let go wheel swings on it.

On made-up wheels (`ride_tests/previews.rs`, `make wheel-sim`; the games' curves are rough readings of our recordings). Let go at 45
degrees on a 2.2 Nm wheel, 27 settings each with 5 to 12% friction: how many still swing over 5 degrees after 20 s, and the widest, degrees each side.

| | our damping once, 50 / 100% Strength | three times |
|---|---|---|
| `stcc` | 9, 82 / 15, 93 | 5, 22 / 4, 14 |
| `overrev` | 13, 66 / 17, 74 | 7, 20 / 9, 18 |
| `sgt24h` | 7, 62 / 12, 63 | 0 / 0 |
| `srallyc` | 1, 32 / 0 | 0 / 0 |
| `daytona` (the board's own pull: no change) | 1, 30 / 3, 39 | |

A wheel the wrong way round, let go and brought back again and again for two minutes, 300 wheels a game, 25 to 100% Strength: every one that
ran twice had its force ended for good, after two runs, or three in 4 (`srallyc`) and 1 (`stcc`). Driven hard, 5 hours a game: 18 to 29 fades and one
stop for good each.

`make wheel-rom-test` runs each game itself: with the wheel held to a side none pushes it further out on the whole.

**Left out** of the Model 2 games: `manxtt`, `waverunr`, `motoraid` and `skisuprg` have no steering wheel. `daytona`'s other sets and `srallycb`, `srallyp` and `overrevb` have none yet.

### 10.1 Model 3's (2027-01-02: `scud`, `daytona2`, `lemans24`, `srally2`, `dirtdvls`, `eca`)

Previews as the five above, each off until turned on for the wheel. **No real wheel has played any of them.** Their
session (`m3::Session`) has the player's own `wheel_force::Force` lent while it runs, so the push test, the guard, the
stop key, the fades and the strength are the Model 2 games'; `Force::game_frame` takes a frame of either board.

| Game | How its force is made | What it rests on |
|---|---|---|
| `scud`, `scuda`, `scudj`, `scudplus` | its drive board's commands put in the words of section 9's (`wheel_force::drive_board`, below) | the board's own program, EPR-19338 [code] |
| `daytona2`, `dayto2pe` | the same, its pushes of 14 levels | EPR-20985 [code] |
| `dirtdvls` | the same as `scud`, a byte every third frame | its zip has `scud`'s program, EPR-19338A [code] |
| `lemans24` | section 9's model, fed the game's bytes | its board is that one, EPR-18261: confirmed by the chip |
| `srally2` | the game's own signed level of 63, as even steps, at most half the motor | the game's code; its board's program gives each step one step of the motor [code] |
| `eca`, `ecau`, `ecaj`, `ecap` | as `srally2` | the same bytes; no program of its board is in the zip |

What `drive_board` makes of each class. Which way, what rises with the level and that each holds until the next is from
the programs; **how strong each was on the rim is not, and the strengths are ours**:

| Byte | Board | Here |
|---|---|---|
| `0x1N` | a pull to the middle, stiffer with N | the spring of section 9, up to `indy500`'s on the road (26 of 63) at 7 |
| `0x2N` | the wheel's weight, 16 levels | a brake |
| `0x3N` | a vibration until `0x30` | a shake of 32 ms a side, 2 to 8 of 63 |
| `0x4N` | a swing one way, then the other | nothing: the wheel is let go. How fast it swung is not known |
| `0x5N`, `0x6N` | a push right, a push left | the same, 6 to 34 of 63, for 17 frames at most as `daytona`'s |
| `0x8N`, `0xCN` | the test menu's rows; a new state of the game | everything off |
| `0x0N`, `0x9N`, `0xAN` | the road, a gear change's and a landing's jolt | left out: shapes of a few per cent |

- **Driven**: the race clock of `scud` (`0x104010`; `scudj` `0x102010`), `daytona2` and `dayto2pe` (`0x105010`) and
  `lemans24` (`0x17FD70`, an `f32`), `srally2`'s stage (`0x22CF80` is 1), `dirtdvls`' halfword `0x21B048` (1) and `eca`'s
  `0x2AC0C8` (6). In every run each came on and went off within 6 frames of the game's own `0xC7` and `0xC8` or
  `0xC9`, and never in 9,000 to 12,000 frames of attract. (`ecau`'s and `ecaj`'s are taken to be `eca`'s: **unconfirmed**.)
- **Which way** `srally2` and `eca` push was checked against the wheel, a race with a random wheel each: the force goes against
  the wheel of two frames ago (correlation -0.86 and -0.73), 20 of 63 on average half way out (`srally2`), 17 (`eca`).

Races through the engine and a made-up wheel (`make m3-wheel-trace SET=...`), 50% Strength, a 2.2 Nm wheel; of full force:

| Race | Driven | Most | Mean, a light hand | Held 25 degrees left; right |
|---|--:|--:|--:|---|
| `scuda`, random wheel | 4,111 frames | 0.27 | 0.075 | +0.130; -0.138 |
| `scudplus`, the same keys | 4,937 | 0.27 | 0.072 | +0.123; -0.131 |
| `daytona2`, random wheel | 5,615 | 0.29 | 0.079 | +0.043; -0.117 (the wall it leans on pushes left) |
| `lemans24`, random wheel | 6,801 | 0.17 | 0.016 | +0.012; -0.015 |
| `dirtdvls`, its play-through | 6,998 | 0.18 | 0.054 | +0.036; -0.037 |
| `srally2`, random wheel | 3,601 | 0.16 | 0.054 | its force follows the game's wheel, not the made-up one |
| `eca`, random wheel | 4,525 | 0.09 | 0.054 | the same |

None came after a race's end but for the fall of its last 15 ms, none was cut by the guard, and the light hand's wheel went
17 degrees out at most. `lemans24` is the faintest: its ring sends each command for one frame in two to five.

On made-up wheels as above (`make wheel-sim`, 300 wheels a game). The curves of `srally2` and `eca` are those of the races with a random
wheel, `lemans24`'s a rough one, and `scud`, `daytona2` and `dirtdvls` have the centring at its hardest.

| | Let go at 45 degrees, still swinging after 20 s, of 27: 25 / 50 / 100% Strength | Widest then, degrees | The wrong way round: over two runs, most runs, **not ended for good in two minutes** |
|---|---|---|---|
| `scud`, `daytona2`, `dirtdvls` | 0 / 6 / 10 | 49 at 50%, 70 at 100% | 0, 2, 0 |
| `srally2` | 0 / 0 / 0 | | 2, 3, 0 |
| `eca` | 0 / 0 / 0 | | 11, 4, **3** |
| `lemans24` | 6 / 10 / 9 | 44 (let go at 45: it may only tremble there, which the test does not tell apart) | 5, 4, **4** |

So the guard ends the two faintest forces for good a little less surely than the others on a wheel the wrong way round; no run of any was held
out too long (each was faded). Driven hard, 5 hours a game: 22 to 25 fades and one stop for good each, as the Model 2 previews.

**Left out**: `harley` sends its motors nothing, so there is no force to play; `scudplusa` and `srally2x` send the same bytes
but nobody has looked when they are driven (their dumps are not on this machine); `srally2p`, `dirtdvlsa` and the others that steer are not
decoded; `magtruck`, `skichamp` and the rest have no steering wheel.

## 11. Model 3

The Model 3 games talk to a drive or feedback board through the byte
port at `0xF004_0010` (written; `0xFE04_0010` on the later board) and
read its answer at `0xF004_000C` [code: `crates/model3/src/inputs.rs`,
`SENT` and `SECOND`; docs/hw/model3.md, "Inputs"]. Nothing in the board
model answers but the stand-ins listed there.

### 11.1 `srally2`, `harley`, `vf3a`, `vs2` and the experimental titles (2026-12-19)

Method as in section 1: a temporary `eprintln!` of (frame, port, byte,
PC) at the bus's writes to `+0x10`, `+0x14` and `+0x20` and its reads of
`+0x0C` (removed again; the tree has no code changes), the play-through
scripts (`tools/m3-playthrough.sh`) and `m3-boot --keys` runs of the test
menus. What a byte does on a real board is **[unconfirmed]** throughout:
nothing was measured on a cabinet.

| Set | Output | Rate | Observed |
|---|---|---|---|
| `srally2` | drive board, `+0x10` | exactly 1 write per frame (8,996 of 8,996 frames), all but one from one routine that reads `+0x0C` just before [observed] | `0x00` from frame 2, `0xC1` from 400 (attract and test menu), one `0xC7` at the coin and again before the stage's title card, then `0x00` in the menus; in a stage `0x00`-`0x3F` and `0x40`-`0x7F` (below); `0x00` at the time-up, `0xC1` again in the attract mode. Test menu only: `0xF0`-`0xFF`, `0xD1`, `0xD2` |
| `harley`, `harleya` | none | never writes `+0x10` (a 9,500-frame play-through, a 5,000-frame `harleya` ride, and no store to it among the program's 120 references to the I/O ports) [observed, code] | Writes `+0x14` only: its OUTPUT TEST lists START, VIEW CHANGE and MUSIC SELECT lamps and CABINET LOCK. Its test menu has no reaction or feedback test |
| `vf3a` | another board, `+0x10` | sparse: 264 writes in 9,000 frames, at most one a frame (a queue) [observed] | `0x1F`, `0x3F`, `0x5F`, `0x7F`, `0x97`, `0x9F`, `0x8F` (its OUTPUT TEST's CLEAR CHECK sends exactly these), `0xF0` `0x93` (1P SIDE CHECK), `0xF9` `0x9B` (2P SIDE CHECK); in a fight pairs `0x21`-`0x23` then `0x00`-`0x09` every 70-350 frames, and `0x90`, `0x92`, `0xA0`, `0xA6`, `0xA8` at scene changes |
| `vs2` | the same kind of board, `+0x10` | a burst of ~700,000 writes of the clear sequence in frames 126-131 (start-up), then 60 in 12,000 frames; **none** from the kick-off (frame 1,954) to the time-up (9,943) [observed] | The same vocabulary as `vf3a`'s clear sequence, `0x90`, `0xA1` |
| `eca` (experimental) | drive board, `+0x10` | 1 per frame (7,927 of 7,927) [observed] | Its start-up echo check `0xF0`-`0xFF` (frames 224-239), `0xC1` and `0x00` in turn in the attract mode, `0xC7` from the coin, `0xC4` (frames 3,389-4,265, before the drive), then `0x00`-`0x7F` as `srally2`'s |
| `skichamp` (experimental) | ski platform's drive board, `+0x10` (with `0x5E` at `+0x20`) | 1 per frame [observed] | `0x00`, `0x88`, `0xC2` at start-up, `0xC1`, then a three-frame cycle `0x40`, `0xD1`, `0x10` and `0x43`-`0x4C` in the run: moves the skis, not a force on the hands |
| `swtrilgy` (experimental) | feedback lever's board, `+0x10` | 1 per frame [observed] | Polls `0x13` and `0x03` in turn; set-up `0xFF`, `0x80`, `0xC0`; sparse pushes: `0x61`/`0x71`, `0x40` `0x88` `0x47`, `0x4F` `0x87` `0x48`, `0xC8`, and in play pairs `0x75` `0x65` then ~60 frames later `0x70` `0x60` (three times in 8,000 frames) |
| `magtruck` (experimental) | `+0x10`, a board unknown | 1 per frame [observed] | `0x00`; `0x03` at start-up and once at 2,208 (its motor test is `INITIALIZING`, docs/games/magtruck.md); `0x01` for 5-8 frames, six times in the race |
| `bass` (experimental) | the I/O board, `+0x10` | 4 per frame, always `0x80`, `0x40`, `0x3F`, `0x00` in the run (after the start-up check, docs/games/bass.md) [observed] | Nothing that changed with casting or reeling in the blind script |
| `lostwsga`, `oceanhun` (experimental) | none | one `0x00` (`lostwsga`) and nothing (`oceanhun`) in 8,000 frames of shooting [observed] | `lostwsga`'s lamps port does not follow the shots: no recoil or feedback source found. `oceanhun`'s does (below: its mounts' CONTROLLER REACTION bits, read again 2026-12-29) |

#### `srally2`'s protocol (`eca` speaks it too)

*Confirmed (from the game's code):* the force is a number from -1 to 1
scaled to -126..126 and sent as a sign and a six-bit level: a negative
force as `0x40` plus half its size, a positive one as half its size,
with the halved-off bit added when a flag of the game's is set (every
other frame, going by the flicker of the test's ramps, e.g. `0x52`,
`0x53`, `0x52`: seven bits over two frames, **[unconfirmed]** that
this is the flag's purpose). The connection test is the board
echoing: the game sends `0xF0`, `0xF1` ... `0xFF`, four frames each,
and wants back on `+0x0C` the byte it sent; the stored answer is read
nowhere else but the test menu.

*Confirmed (by the test menu, `test`, `service` twice, `test`; with
an echoing answer, as `eca`'s stand-in gives):* STEERING REACTION TEST
has CENTERING, RIGHT, LEFT (each sends while the test button is held)
and FORCE 10/15. Without an echo it says `CONNECTION FAILED !!`.

- RIGHT: `0xC7`, then `0x41` rising by one every two frames (`0x65`
  after 90 frames held); LEFT the same from `0x01`; `0xC1` on release.
- CENTERING: `0xC7`, then a force from the wheel's dial: `0x00` with
  the wheel in the middle, `0x54` with it at `0x40` (left), `0x14` at
  `0xC0` (right). So it pushes towards the middle.
- Opening the test: `0xD1`, then `0xD2` with the answer stored (a query
  of the board, **[unconfirmed]** what).

*Observed (play-through and a run with the pedal held and no steering):*
- wheel held left (`0x60`): `0x41`-`0x5C` (mean level 17), i.e. RIGHT;
  held right (`0xA0`): `0x01`-`0x1F` (mean 12.5), i.e. LEFT. The steady
  part is a centring force that grows with the angle (and with speed,
  **[unconfirmed]**).
- driving straight on the gravel road (170-202 km/h, frames 2,680-3,220):
  small random levels 1-8 to either side, a road texture;
- off the road onto the verge and grass (from frame 3,222): a regular
  four-frame cycle `0x4N`, `0x00`, `0x0N`, `0x00` (a 15 Hz shake) whose
  level climbs from 1 to `0x11`-`0x12` and drops back, again and again;
- the wheel swung in one frame: one frame of level 32-40 (`0x68`,
  `0x62`, `0x25`), else at most `0x29` in a race;
- no separate crash or off-road opcode: everything is the signed level.

Proposed decoding (`FfProtocol::Rally2`, built since: "Stage 2 on Model 3") [code for the
encoding, observed for the sides; the scale a GUESS]:

| Byte | Feedback |
|---|---|
| `0x00`, `0x40` | none (`Feedback::NONE`) |
| `0x01`-`0x3F` | push left, strength `n / 63` |
| `0x41`-`0x7F` | push right, strength `(n & 0x3F) / 63` |
| `0xC1` (off), `0xC4`, `0xC7` (on) | none |
| `0xD1`, `0xD2`, `0xF0`-`0xFF` (test menu, the echo check) | not decoded (since built: no change) |

`side` is the way the wheel is pushed (the test's RIGHT is `0x4N`),
-1 left, +1 right. Levels in a race are mostly 0-29 of 63, so a gain
of about 2x (`n / 31`, clamped) would use a pad's range: a judgement
call for the player. For a pad, the steady centring part would rumble
all through a corner; the parts that change (the off-road shake, the
road's texture, the jolt of a swing) are what a rumble motor can say.
A pad-only filter such as "strength from the change of the signed level
over two frames" would keep those and drop the steady part
**[unconfirmed]**: it needs a person with a pad to judge.

Comparison with Model 2: not `srallyc`'s `Rally` (`0xC0`-`0xCF` and
`0x80`-`0x91`, `0xC0` idle) nor the `Wheel` or `Daytona` protocols.
Model 2's protocols carry a level of 3 or 4 bits per side; this one a
signed level of 6 bits (7 with the dither), plus a few `0xC_`/`0xD_`
mode bytes. The other drive-board games (`scud`, `daytona2`,
`lemans24`) are in the other subsection.

#### The others

- `harley`: nothing to decode. Its rumble is from its RAM (2027-01-02,
  "Rumble from the games' RAM").
- `vf3a`, `vs2`: the board is an output board with a light (or
  display) for each player's side, by the OUTPUT TEST's names
  (1P SIDE CHECK, 2P SIDE CHECK, CLEAR CHECK), the bytes a register in
  the top three bits and data in the low five (`0x1F`/`0x3F`/`0x5F`/
  `0x7F`/`0x9F`/`0x97`/`0x8F` all off, at a guess) **[unconfirmed]**.
  `vs2` sends nothing during a match, and `vf3a`'s bytes in a fight come
  every few seconds, not with the hits. Not rumble-worthy: the player
  gives them no rumble.
- `eca`: `srally2`'s decoding as it stands. Its stand-in already echoes
  `0xF0`-`0xFF`, so its board check passes.
- `swtrilgy`: by its test (docs/games/swtrilgy.md) `0x0N`/`0x1N` are
  the X and Y force (N of 7), `0x2_`/`0x3_` the directions. In play only
  `0x75`+`0x65` and, a second later, `0x70`+`0x60` were seen: since
  2026-12-19 tied to the player's ship being hit (below, "`swtrilgy` and
  `magtruck` surveyed"). Not wired.
- `magtruck`: `0x01` held 5-8 frames, a handful of times in a race, at
  crashes (below). A tap at each since 2027-01-02. What the board moves
  is unknown **[unconfirmed]**.
- `skichamp`: the skis' platform, a motion like Model 2's `skisuprg`,
  not a force on the hands: no rumble proposed.
- `bass`, `lostwsga`: nothing that changes with play. No rumble.
- `oceanhun`'s mounts: its drive board's port stays quiet, but the
  lamps port does follow the shots (2026-12-29, which the first survey
  missed by reading it in the scenes between): each mount's CONTROLLER
  REACTION is a held bit (`0x10`, `0x20`) and a bit pulsing with the
  shots (`0x40`, `0x80`, a few frames on and off), and the game's
  CONTROLLER REACTION OFF lights neither. Wired 2026-12-30 as
  `LampPulse` (above): player 1's pulse is a kick of 4/7 on the pad.
  **[unconfirmed]** the strength (a guess), and player 2's on a
  second pad (the player rumbles player 1's alone).

What only a cabinet or a person can check: which way `0x4N` turns a
real wheel (the test's RIGHT label is the evidence here), the
real board's answers to `0xD1`/`0xD2`, what FORCE N/15 does to the
race's levels, and how a pad feels with the steady part kept or dropped.

#### `swtrilgy` and `magtruck` surveyed (2026-12-19)

Both write the byte port (`0xFE04_0010`, the later board's `+0x10`,
which `FF_PORTS` already covers: `m3-boot --ff-log` logs them), one byte
every frame. Runs: each play-through script (`tools/m3-playthrough.sh`,
12,000 and 10,000 frames, `--ff-log`), the frames where the bytes change
captured with `m3-boot --frames` and looked at, and `magtruck`'s test
menu walked. [observed throughout]

`swtrilgy` (11,997 bytes):

- every frame `0x13` and `0x03` in turn (by the test's pattern the Y and
  X force at 3 of 7, restated, **[unconfirmed]**); `0x00` from frame 1
  to 44, `0xFF` `0x80`, then `0xC0` for 200 frames, `0x17`;
- in the attract mode (frames 1,057-1,508 and again from 10,694 after
  the game): `0x61` `0x71`, then `0x40` `0x88` `0x00` `0x47`, `0x4F`
  `0x87` `0x00` `0x48`, `0x50` `0x98` `0x10` `0x57`, `0xC8`: by the
  test's pattern classes in X/Y pairs (even X, odd Y: `0x4_`/`0x5_`,
  `0x8_`/`0x9_`), 7 and 8 the two ways; what they do is not known;
- in play, five times: `0x75` `0x65`, and 58-62 frames later `0x70`
  `0x60`. Each came as the player's ship was hit: the screen flashes
  white and SHIELD drops (frames 3,637: 100 to 76; 4,887: 76 to 54;
  7,895: 54 to 32; 8,038: 32 to 12, by the gauge; 9,571: 12 to 0).
  Nothing else in a stage sent a byte.

So the hit is a clear rumble event, a second long. Not wired: `0x6_`
and `0x7_` are not in the test menu, and the attract mode sends `0x61`
`0x71` and leaves them until the first hit's `0x70` `0x60` (2,600
frames), so a reading of N as a vibration's level would rumble at 1/7
through the attract mode and the menus. A decoder that fits the runs
(**GUESS**): `0x6N`/`0x7N` with N of 2 or more a level N/7 on both
motors, anything else of those classes off, every other byte no
change; `swtrilgya` and `swtrilgyp` to be logged first. (Settled 2026-12-30 from the lever board's own program and wired:
below, "The lever's board's program".)

`magtruck` (9,732 bytes): `0x00` from frame 11; `0x03` from 270 (its
start-up), again at 2,208 for a frame and from 8,641 (the end: YOUR
ACHIEVEMENTS) to 9,636; `0x01` from 3,262 to 3,501 (the stage's
opening scene, the truck setting off, up to GO!), and for 5-8 frames at
4,003, 4,154, 7,254, 7,756 and 8,126, at crashes on the track (debris
flying, the truck in a fireball at 7,254). Its OUTPUT TEST has LEFT
PLAYER and RIGHT PLAYER only, which send nothing on this port when
chosen; its motor test (bit 3 of a player's byte, `INITIALIZING`) is
the only test of the board. `0x01` looks like a shake at a crash, but
with a long `0x01` in a scene and `0x03` at the start and the end, and
nothing to say what the board moves (a seat, the truck?), it is not
wired **[unconfirmed]**.

#### The lever's board's program (`swtrilgy`, 2026-12-30)

The deluxe cabinet's lever board runs a Z80 program; the set's zip in
other dumps of the sets holds two (`docs/hw/model3.md`, "Other dumps
of the sets"). Read statically from its own code (Ghidra, the project
deleted after; no listing kept) [read from the code unless marked]:

- `epr-21119.ic8` is the one that fits the game: its state table takes
  `0xC8`. In `dvctbd.bin` `0xC8` indexes past the end of the table, so
  it is an older program the game's start-up would not work with; the
  two decode every other class alike (they differ in the setting
  `0x61`/`0x71` makes). Addresses are `epr-21119.ic8`'s.
- A byte comes in on its timer interrupt (`0x37AA`, `0x3864`): port
  `0x28` read until three reads agree, and taken only when it differs
  from the last one taken (so the game's `0x13` `0x03` in turn are each
  taken). The main loop (`0x08DD`) sorts it by class (`0x094F`).
- Its answer on port `0x29` (`0x38C2`): a status byte, `0xF_` while
  well; `0xDN` picks another (the X and Y centres, targets and lever
  positions); `0xCF` to `0xCB` while it sets itself up; `0xF0`-`0xFF`
  echoed; `0xE_` a fault, after which it stops.
- States (`0x0B20`, table at `0x0B81`): `0xC0` idle (both motors at
  rest; an effect byte is kept but not run); `0xC1` and `0xC8` the servo
  on (`0x0C30`: set up again, the shake's strength zeroed on both axes,
  then the lever held at its target with the last effect run once);
  `0xC9` calibrate again (answers `0xCE`..`0xCB`) and back to idle.
  The other `0xC_`, `0xA_`, `0xB_` and `0xE_` bytes do nothing.
- Classes, X then Y (motors on ports `0x2A` and `0x2D`, a control byte
  on `0x2E`): `0x0N`/`0x1N` the axis's stiffness, a holding force's
  curve N of 0-7 (`0x08`-`0x0F`/`0x18`-`0x1F` its dead band and slew),
  the servo on for that axis; `0x2N`/`0x3N` the target creeping a step
  at a time one way (N 1-7) or the other (8-14), 0 stopping it;
  `0x4N`/`0x5N` the target set to a place (7 and 8 the middle);
  `0x6N`/`0x7N` four values written to another device on the axis, two
  parameters: one in five steps within each group of five N, the other
  by the group; N 0 writes zeros. Latched, with no timer: it lasts until
  `0x60`/`0x70` or a new state. `0x8N`/`0x9N` the motor driven raw
  (until the next frame's `0x0N`/`0x1N` puts the servo back).
- So the game's bytes: `0x13` `0x03` every frame are the stiffness at 3
  restated (as the test's FORCEX and FORCEY); the test's RIGHT, LEFT, UP
  and DOWN are creeps and their stops; the attract mode's `0x61` `0x71`
  come while the board is idle after `0xC0` and do nothing, and the
  `0xC8` after them zeroes them; in play `0x75` `0x65` at a hit latch the
  highest step of the first group on both axes and `0x70` `0x60` end it
  a second later. That `0x6N`/`0x7N` is a shake of the lever (the
  steps its strength, the group how fast) is **[inferred]**: the code
  only writes the device's registers.

Wired (2026-12-30, `FfProtocol::Lever`, `swtrilgy` and `swtrilgya`):
`0x6N`/`0x7N` with N above 0 a held vibration at the step's fifth
(N 5, the hit, full), `0x60`/`0x70` and every state byte the end of it,
and nothing while the board is idle (`FfProtocol::gates_on`: `0xC0` and
`0xC9` off, `0xC1` and `0xC8` on; on at the start, so a state loaded in
play still shakes). The two axes are one pad vibration: the hit always
sends both. The scale is a **GUESS**; *unconfirmed* on a pad by hand.

### 11.2 `scud`, `daytona2` and `lemans24` (2026-12-19)

Research (2026-12-19; built since: "Stage 2 on Model 3"). The racers on
the Model 3 board talk to their drive board through the I/O ports after
the control latch
(`docs/hw/model3.md`, "Inputs"): a command byte written to `+0x10` and an
answer byte read from `+0x0C`, at `0xF004_0010`/`0xF004_000C` on the first
board and `0xFE04_0010`/`0xFE04_000C` on the later one (`daytona2`)
[observed: `m3-boot --trace`]. The model keeps the byte written and answers
`0xFF` (the second byte of switches, nothing held); none of these three
games waits for the board at start-up or complains of that answer, in play
or in the attract mode [observed].

Method, as section 1: a temporary `eprintln!` of (frame, port, byte, wheel)
at the port write in `model3::inputs` (removed again; no code changes), the
play-through scripts (`tools/m3-playthrough.sh`) and the same with the wheel
held at `0x20`, `0x80`, `0xE0`, `0x40`/`0x30` and `0xC0` over ranges of
frames in the race (`0x80` centre, below it left), each test menu's DRIVE
BOARD TEST stepped through with the switches, and the games' send routines
and their callers read with `m3-boot --dis` (no listing kept). What a byte
does on a real board is **[unconfirmed]** throughout: nothing was measured
on a cabinet.

| Set | Ports | Rate | Seen |
|---|---|---|---|
| `scud` (`scudj` run; the other four sets not) | `0xF004_0010` written, `+0x0C` read 3 times a frame | sparse: 36 bytes in a 9,000-frame play-through, 121 in a 7,500-frame run with the wheel turned; at most one a frame [observed] | `0xCB` at boot, `0xC1` attract, `0xC2`/`0xC4` on a coin, `0x73` at the car's choice, `0xC7` the rolling start, `0xC9` the result, `0xC8` game over, `0xCA` the test menu. Racing: `0x10`-`0x17`, `0x00`, `0x20`/`0x27`/`0x2F`, `0x31`-`0x39` and `0x30`, `0x47`/`0x4F`, `0x50`/`0x53`/`0x57`, `0x60`/`0x63`/`0x67`, `0x90`, `0x9C` |
| `daytona2` (`dayto2pe` not run) | `0xFE04_0010`, `+0x0C` | sparse: 642 bytes in 14,000 frames, at most one a frame; long runs of a byte every 8 frames while the car scrapes a wall [observed] | The same `0xCx` states (`0xC6` before `0xC7`). Racing: `0x00`/`0x03`-`0x05`, `0x08`-`0x0F` (staircases, from the rolling start on), `0x10`-`0x17`, `0x20`/`0x2F`, `0x30`-`0x3F`, `0x47`/`0x4F`, `0x50`-`0x5E` and `0x60`-`0x6E` (even levels), `0x90`/`0x9F`, `0xAF` |
| `lemans24` | `0xF004_0010`, `+0x0C` | one byte every frame of a race (5,764 frames from the start to time up), almost none outside it [observed] | `0xC7`/`0xC8` around the race, then a 10-frame cycle such as `00 30 00 30 12 30 12 2B 12 2B` on the road; `0x01`/`0x04`/`0x05` and `0x37`/`0x3A` off it, `0x51`-`0x55` and `0x61`-`0x65`, `0x41`, `0x0A`, `0x09` |

#### One protocol for the three

All three speak the same language: a high nibble that says what and a low
nibble that says how much [code: the callers build bytes as a constant
class plus a computed level, e.g. `0x10 | value >> 5`, `0x31 | value >> 4`,
`0x20 | (15 - value >> 7)`; `lemans24`'s queue routine takes the class and
the level as two arguments and adds them].

- *Sending* [code]: `scud` and `daytona2` share a driver (the same routine,
  rebuilt). A byte is queued only if it differs from the last one queued,
  and one byte a frame is taken off the queue and written. So a command
  stays in force on the board until another replaces it, and a held state
  sends nothing (`scud` scraping a wall for 600 frames wrote no byte).
  `lemans24` has its own C driver: a 10-entry ring, a byte dropped only if
  it equals the entry before it, one written a frame, so its classes are
  restated round the ring all race long.
- *Answers* [code]: `scud` and `daytona2` store the `+0x0C` byte every
  frame; `scud` calls an error routine when it reads `0xE1`, `0xE2` or
  `0xE3` (`daytona2` has the same test with the branch doing nothing). The
  test menus read it as the answer to a query (below). `lemans24` has a
  second routine that writes a byte, spins, and reads the answer, for its
  test menu.

The test menus (each has a DRIVE BOARD TEST; [observed], each row chosen
with the test button and the byte logged):

| Row | `scud` | `daytona2` | `lemans24` |
|---|---|---|---|
| (entering the test menu) | `0xCA` | `0xCA` | `0xCA` |
| STOP MOTOR | `0x80` | `0x80` | `0x80` |
| ROLL RIGHT | `0x81` | `0x81` | `0x81` (the row reads ON) |
| ROLL LEFT | `0x82` | `0x82` | `0x82` (ON, and ROLL RIGHT back to OFF) |
| CLUTCH ON, CLUTCH OFF | `0x83`, `0x84` | (no row) | (no row) |
| SET CENTER OF STEER | no byte; the row shows `FFH (80H)` | no byte; `FFH (80H)` | `0x85` then `0xD3`, and `SET CENTER OF STEER(80) ERROR` |
| SET CENTER OF CABINET | no byte; `FFH (80H)` | (no row) | (no row) |
| LAMP | `0x87` (`0x86` is the other state in the code) | (no row) | (no row) |
| while the page is up | `0xD5`, `0xD6` alternately, a frame each | `0xD5` every frame | |

`0xDx` are queries: the `FFH` on `scud`'s page is the `+0x0C` byte as read
(holding two of the second byte's switches made both rows show `FAH`)
[observed]; so `0xD5` asks for the wheel's position and `0xD6` the
cabinet's, at a guess from the rows' names [unconfirmed]. `80H` is the
centre the game keeps [unconfirmed].

Reading by class (what in the game sets each is [code], from the callers;
the field names are guesses at what the car's values are):

| Class | Seen | Set from | Reading |
|---|---|---|---|
| `0x0N`, N < 8 | `0x00`, `0x01`, `0x03`-`0x05` | `scud`, `daytona2`: bits of a car field, when it changes; `lemans24`: `0x00` on tarmac, `0x01` in a gravel trap, `0x05` on grass [observed] | the surface under the car [unconfirmed] |
| `0x08`-`0x0F` | `daytona2` | 8 + a float of the car's clamped to 0-7 (4 while a start flag is set) | a level of something (the engine?) [unconfirmed] |
| `0x1N` | `0x10`-`0x17` | `scud`: `0x10` plus a car value 0-255 over 32 (`0x17` when it is 0), sent when no event is running and after each event's timer (14 to 57 frames) | the resting state: a centring level [unconfirmed]. Ends a `0x5N`/`0x6N` |
| `0x2N` | `0x20`-`0x27`, `0x2B`, `0x2F` | `scud`: `0x20` on a crash flag, `0x2(15 - slip / 128)` for a slide, `0x2F` to end it | a level where `F` is normal and 0 the least (the wheel going light in a slide or a crash?) [unconfirmed] |
| `0x3N` | `0x30`-`0x3F` | `scud`: `0x31` or'd with the speed over 16 while a wheel-surface flag is set, `0x30` when it clears; `daytona2`: `0x3B` or'd with a speed level as a wall scrape begins, `0x31` or'd with one for a surface flag | a vibration, level N, `0x30` off. `scud` sent `0x31`-`0x39` on the grass, `lemans24` `0x37` in the gravel [observed] |
| `0x4N` | `0x47`, `0x4F`; `0x41` (`lemans24`) | `scud`, `daytona2`: a slide past a limit, `0x47` or `0x4F` by its sign | `scud`'s and `daytona2`'s boards: a swing of the wheel one way and back the other, bit 3 which way first, the low bits the size [code: the board's program, below]; `lemans24`'s board: a push towards its centre [code] |
| `0x5N`, `0x6N` | 0-7 (`scud`), even 0-14 (`daytona2`), 1-5 (`lemans24`) | a hit, a wall scraped or a wheel off the road on one side; the side from the sign or a bit of a car value. `daytona2` swaps 5 and 6 when a setting at `0x0010_6204` is non-zero (0 in the runs) | a force or kick to one side, level N; 5 and 6 are the two sides [code]: `0x5N` the way of the test's ROLL RIGHT on `scud`'s and `daytona2`'s boards (below). `daytona2` judders along a wall as `0x3B`-`0x3F`, `0x5A`, then `0x50`/`0x54` every 8 frames (`0x6A`, `0x60`/`0x64` the other side) for as long as it scrapes [observed] |
| `0x7N` | `0x73` | `scud`: `0x70` + a number at the car's choice | a setting (the car? the steering's weight?) [unconfirmed] |
| `0x8N` | `0x80`-`0x87` | the test menus | motor stop, roll right, roll left, clutch on, clutch off, set the centre, lamp [observed] |
| `0x9N`, `0xAN` | `0x90`, `0x9C`, `0x9F`, `0xAF` | `scud`: `0x90` when a car value reaches its end (`0x1F`), `0x9C` on another car's contact (a guess at the field) | unknown |
| `0xCN` | `0xC1`-`0xCB` | the game's state | attract, coin, select, race, result, game over, test [observed] |
| `0xDN` | `0xD3`, `0xD5`, `0xD6` | test menus | queries, answered on `+0x0C` [observed] |

What in the game decides 5 or 6 differs from game to game. With the wheel held over [observed]: `lemans24` sent 5 for 403
of its 417 side bytes with the wheel right (`0x51`, `0x53`), and with it
left 50 of 6 (`0x61`, `0x63`) against 57 of `0x55` (a byte it also sends
with the wheel centred); its code picks 5 when a byte it keeps is above
`0x80` and 6 otherwise, which reads like the wheel. `daytona2` sent 5 for
53 of 62 with the wheel hard left, but 6 for 15 of 22 with it hard right
and for 17 of 21 with it a little left: its code takes the side from a car
value, not the wheel. `scud` sent `0x67` with the wheel left (into the
left-hand barrier, and off the road on the left) and `0x63`/`0x57` with
it centred. Which way each pushes was settled since from
the drive boards' own programs (next subsection): on `scud`'s and
`daytona2`'s, `0x5N` pushes right and `0x6N` left.

#### Which side 5 and 6 push: the drive boards' programs (2026-12-19)

Each racer's set holds its drive board's program, a 64 KB chip the
Model 3 board does not run: `epr-19338a.bin` (`scud`, `scuda`, `scudj`),
`epr-19338.bin` (`scudplus`, `scudplusa`), `epr-20985.bin` (`daytona2`,
`dayto2pe`), `epr-20512.bin` (`srally2`; its text is `RALLY CHAMP. 2`,
`SEGA V19980128 by HIDE.YAMADA`) and `epr-18261.ic9` (`lemans24`). They are Z80 programs
(`scud`'s and `daytona2`'s start `DI`, `IM 1`, and carry the string
`SEGA V19970223 by HIDE.YAMADA`). Read with a scratch Z80 disassembler
(not kept; no listing kept) [code throughout; nothing measured on a
board]:

- *The port, the board's side:* the command is read at the Z80's I/O
  port `0x28`, taken once it has read the same for a few reads and
  differs from the last command, and the answer the game reads at `+0x0C` is
  written at port `0x29` (`scud`, `daytona2`). The main loop dispatches
  on the command's high nibble, as the game's side was read (section
  7.2's classes).
- *The motor:* a list of (register, value) pairs is handed to the
  motor's driver; register `0xFE` is the motor's drive, `0x80` none,
  below `0x80` one way and above it the other.
- *The test menu's rows* (after `0xCA`): `0x80` STOP MOTOR writes `0xFE`
  = `0x80`; `0x81` ROLL RIGHT `0xFE` = `0x69`; `0x82` ROLL LEFT `0xFE` =
  `0x97` (`scud` and `daytona2` alike; `scudplus`'s older program the
  same). The rows' labels were read from the rendered screen
  (`scud`: the cursor on ROLL RIGHT as `0x81` went out, frame 1,003 of
  a `m3-boot --keys` run of the DRIVE BOARD TEST).
- *The kicks:* `0x5N` writes `0xFE` from a table below `0x80`
  (`scud`: `0x6B`, `0x69` ... `0x5D` for N = 0-7, about the ROLL rows'
  size and up), `0x6N` from its mirror above (`0x95` ... `0xA3`);
  `daytona2` the same for N 0-7, stronger for N 8-15 (to `0x00`/`0xFF`,
  or to `0x49`/`0xB7` with a setting of the board's), the same sides.
  So **`0x5N` drives the motor the way of ROLL RIGHT and `0x6N` the way
  of ROLL LEFT**: on a pad, 5 is the right (+1), 6 the left (-1).
  `0x50`/`0x60` are kicks too, the smallest (still about the ROLL rows'
  size); the player leaves them as no change (the note's "Stage 2").
- *The slide, `0x4N`:* not a push to one side: `0xFE` follows a
  half-sine of 180 steps (from a table per level, N = 7 the largest,
  39 at its peak) on one side and then the same on the other, bit 3
  choosing which first (`0x47` the ROLL RIGHT way first, `0x4F` the
  ROLL LEFT way). One swing each way: no side for a pad.
- *`0x3N`* writes another register (`0xFB`) from a table by N: the
  vibration, as the game's side suggested.
- `daytona2`'s game swaps 5 and 6 itself under its setting at
  `0x0010_6204` (above), so what the board is sent already says the
  side.

`lemans24`'s board runs another program (compiled C, no string), and
it does not settle the side:

- the test rows do not drive the motor: `0x81` and `0x82` set the
  answer byte only (`0xFF` for ROLL RIGHT, an input's value for ROLL
  LEFT); nothing in the program ties a direction to them;
- `0x5N` and `0x6N` set two opposite drive outputs, one each, at a
  level from N, whatever the wheel's place: a fixed push each way;
- `0x4N` picks one output or the other by whether the wheel's place
  (as the board reads it) is below or above its centre: a centring
  push, which only says the two outputs are the two ways, not which is
  right;
- *the game's side* [code]: in its loop over the four wheels it sends
  `0x65` for wheels 1 and 3 and `0x55` for wheels 2 and 4 when one is on
  one of four surfaces (numbers `0x13`, `0x19`, `0x1A`, `0x1B`, or one
  below 0), and
  from a signed car value `0x63` (above 0) or `0x53`. With the wheel
  held right the runs saw 5s (403 of 417), so wheels 2 and 4 are, it
  seems, the right-hand pair: **5 is an event on the car's right**.

So `scud` and `daytona2` get sided kicks (`FfProtocol::Nibble { sided:
true }`): `0x5N` right, `0x6N` left; `0x47`/`0x4F` both sides.
`lemans24` keeps its kicks on both motors (`sided: false`): its 5 is the
right-hand wheels' event, but which way its board pushes for it is not
in its program, only the convention of the other two boards, where `scud`
also sends 6 at the left-hand barrier and sand (section 11.2, runs). To
give `lemans24` sides is one word in `m3_force_feedback`; confidence:
the event's side good, the push's direction a **GUESS**.

#### Proposed decoding to pad rumble

Built since as `FfProtocol::Nibble` ("Stage 2 on Model 3", with the
changes made there). It fits `Feedback { strength, side, pulse }` with one change,
and a new `FfProtocol` (say `Model3`) shared by the three:

| Bytes | Feedback | Confidence |
|---|---|---|
| `0x31`-`0x3F` | a level, strength N/15, no side, held until `0x30` | good: seen on grass and gravel in two games |
| `0x30` | the level off | good |
| `0x5N`, `0x6N`, N > 0 | a pulse, strength N/7 (`scud`, `lemans24`) or N/14 (`daytona2`), clamped to 1; side 5 = +1, 6 = -1 (`scud`, `daytona2`: their boards' programs, above; `lemans24` `None`) | the class and (two games) the side are sure, the scale a guess |
| `0x47`, `0x4F` | a pulse, strength 1, no side (the board swings the wheel both ways, above) | the event is sure (a slide), the feel a guess |
| `0xC0`-`0xCF`, `0x80`-`0x87` | everything off (a new game state; test rows) | good |
| every other byte | **leave the level and any pulse as they are** | needed: see below |

The one change: `Driver::frame` now makes the level nothing for a byte it
cannot decode (section 6), which suits Model 2's wheel, where the game
restates the level every frame. Here the classes are interleaved and only
sent on change, so a `0x1N`, `0x0N` or `0x2B` after `0x37` would stop the
vibration at once (`lemans24`'s ring would stop it every other frame).
`decode` needs a third answer, "no change", for the classes that are not
rumble (`0x0N`, `0x1N`, `0x2N`, `0x7N`, `0x9N`-`0xBN`, `0xDN`), or the
protocol keeps its own registers (vibration, side kick) and the player
takes the larger. Making `0x5N`/`0x6N` pulses rather than levels keeps a
kick from sticking when the game goes quiet (`scud` sends nothing more
while it scrapes a wall): a scrape is felt as one kick, and `lemans24`'s
ring and `daytona2`'s 8-frame judder renew it.

Compared with Model 2 (section 1): the shape is that of the `Wheel`
protocol (`stcc`, `indy500`: `0x5N`/`0x6N` a side and a level, `0x3x`
states), and its `0x5N`/`0x6N` decoding carries over with a larger level
range; but the rate is not (Model 2's wheel restates a byte every frame,
here a byte is sent on change), so `Wheel` cannot be reused as it is.
`Rally` (`srallyc`) and `Daytona` (the original board's staircases) are
other languages. Model 2's `daytona` is the one also sent sparsely.

#### What a wheel or pad owner would need to check

- With a pad: whether a `0x3N` level held through a grass verge, and
  `0x5N`/`0x6N` pulses at hits, feel right, and the scales above (N/15,
  N/7, N/14).
- With a wheel (and ideally a cabinet's memory): the side of
  `lemans24`'s 5 and 6 (`scud`'s and `daytona2`'s are in their boards'
  programs, above); whether `0x1N` is a centring spring and `0x2N` its weight; what `0x0N`,
  `0x08`-`0x0F`, `0x4N` and `0x9N` do; which answers the board gives to
  `0xD5`/`0xD6` (and so what the test menu's SET CENTER rows want), and
  when it sends `0xE1`-`0xE3`.
- `scuda`, `scudplus`, `dayto2pe`: run since (2026-12-19, "Stage 2 on
  Model 3"): the same bytes as `scudj` and `daytona2`.

### 11.3 The fishing rod: `bass`, `getbass`, `bassdx` (2026-12-30)

The rod of Sega Bass Fishing has a motor that pulls on the line, a clutch
and a reel brake (the OUTPUT TEST's AC MOTOR, CLUTCH and REEL BREAK rows).
Read from the games' code and from `m3-boot --ff-log` runs of the
play-through's script, which hooks and lands a bass in each set
(`make m3-playthrough SET=bass`, docs/games/bass.md). Decoded as
`FfProtocol::RodClutch` (`bass`) and `FfProtocol::RodBoard` (the other
two), each with a test in `crates/romset/src/feedback.rs`. Nothing felt:
no pad here, and the readings as a pad's rumble are **GUESSES**.

- *`bass` (confirmed by its code and the run):* it writes port `0x10`
  every frame, four bytes in play: the motor's (bits 6 and 7, active low,
  code at `0x0004_DF48`; `0x40`, `0x80`) and then the clutch's (bits 6
  and 7 clear, the low six bits 63 less the clutch's level, `0x0004_DFC8`).
  The reel brake is in the lamps' byte (bits 2-7), not on this port.
  In attract and between fights the clutch byte is `0x3F` (free). From
  the bite to the bass in the boat it is `0x37` to `0x00`, changing every
  few frames as the fish pulls (one fight: `0x00`, `0x20` and `0x17`, the
  first second; `0x17` for most of the rest). The pad's held level is
  the clutch's (63 less the low bits, over 63); the motor's bytes change
  nothing. The board model reads 0 back from the port, so each
  read-modify-write byte has the other field clear (unconfirmed what a
  board reads back; the clutch byte comes last in every frame logged).
- *`getbass`, `bassdx` (confirmed by their code and the runs):* a byte
  goes only when it changes (`0x0004_A824` in `getbass`), commands from a
  table whose names the program keeps: `0x10`-`0x1D` PULL_LINE00-13,
  `0x1E` PULL_STRAIGHT, `0x1F` PULL_LINE_STOP, `0x20`-`0x2E`
  SWING_LINE00-14, `0x30`-`0x3D` VIBE_LINE00-13, `0x3E` VIBE_RANDOM,
  `0x3F` the vibration's stop, `0x40`-`0x4F` and `0x80`-`0x8F` REEL_BRAKE
  levels, `0x50`-`0x5F` PULL_POWER00-15, `0x60`-`0x6E` SWING_MOVEPOS,
  `0x6F` SWING_POS_CLEAR, `0x70` PULL_MECHA_HOME, `0x71` SLACK_MOVE,
  `0xA0`-`0xAF` the test's, `0xC0` MACHINE INITIALIZE and the other
  `0xCN` the game's state, `0xD0` and `0xF0`-`0xFF` the board's checks
  (docs/games/bass.md). A fight in `getbass` (frames 3,786-4,960 of the
  play-through): `0x4F 0x58 0x1E 0x34` at the bite, then PULL_POWER `0x5B`
  (with `0x56` and `0x59` at times), `0x30` and `0x3F` a frame apart every
  five frames or so, REEL_BRAKE `0x8A`, SWING_MOVEPOS `0x69`-`0x6D`;
  at the end `0xF0 0xD0 0xC2 0xD0 0x70 0x67`. `bassdx` the same (frames
  6,942-7,200). Read so: PULL_POWER a level held at N/15, VIBE_LINE a
  pulse of (N + 1)/14 (VIBE_RANDOM one of half), PULL_MECHA_HOME and
  `0xCN` stop everything, the rest no change.
- *Unconfirmed:* what the board does with each (how the motor and the
  clutch share the pull, what VIBE_LINE feels like on a rod), and so the
  scales; the rod's swing (SWING_*) has no rumble.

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
