# Wheel force feedback: specification (issue #25)

Written 2026-12-25 for a clean-room build. A separate reader took facts from the **source code** of the
projects in section 0 and wrote this file; the implementer worked from it, our own repo and the official
documents it names, and did not open those projects; a third agent then checked for copying. Nothing here was
tried on a wheel. What is built is described in [force-feedback.md](force-feedback.md), section 8.

## Where the build departs from this

The text below is the specification as written. **Since 2026-12-28 the force comes from a model of the
steering board and is a constant force only: [force-feedback.md](force-feedback.md), section 9. Where the list below
speaks of a spring, autocentre as the centring, damping, swings or strengths, that section and section 8 hold.**
As first built:

- Direct drive wheels are refused (not 6%), and so is every wheel not on the list: listed Logitech gear and
  belt wheels only, no Thrustmaster (no ids here).
- The G920 and G923 are refused for now: their commands queue, and it is not proven that rumble stays out of
  the way. So nothing uses the HID++ upload limit yet.
- No damper (the `evdev` crate gives a damper effect no conditions). One is needed before any game whose
  force follows the wheel's angle (E13).
- Force and centring together are capped at 60% of full on Linux, 30% on Windows (default strength 20% there).
- No "my wheel is weak" override.
- Esc stops like the menu does, not until turned on again. The stop key is F10, not bindable yet.
- Autocentre is not read back from a driver; the plug-in value is put back.
- Windows has a DirectInput backend that has never run on Windows; macOS says it is not supported. There:
  the wheel is taken only while a force is to play; a G29 at PS4 (046d:c260) is allowed; autocentre is on or
  off only, so it is never the centring (no spring, no centring) and a killed run's is set on; the terminal
  test is refused; reading the axis through DirectInput checks that the steering still arrives. In a game
  it is kept through a short silence and given back on a pause, a lost focus, a stop or leaving; the test
  keeps it throughout; autocentre comes back when it is closed. Strength starts at 5% and centring at 0.
- A swing while no pedal is pressed fades the force out until the wheel is calm or a pedal is pressed; a run
  outwards or a wheel that lies still fades it out too. With a pedal pressed nothing but the damping stills a swing
  ([force-feedback.md](force-feedback.md), 9.3 and 9.4, with what it misses). Arming takes a wheel of unset rotation as 270 degrees.
- Two connected wheels of one model: neither gets force.
- The push test never passes on the axis alone: a push that moved the axis and was not felt is repeated.
- The virtual wheel carries a G29's ids where the player checks them (its name says it is a test).

**Markers.** `D` documented (official page or public header). `R` read in a source. `I` inferred from D/R facts.
`U` unknown. `G` our own design choice or number, to be tuned; no source behind it.
A source key in brackets follows each fact. Facts about our games come from `docs/force-feedback.md` ("our doc").

## 0. Sources

Licences are each file's or repository's own. Nothing of these projects is in our code.

| Key | What | Version | Licence |
|---|---|---|---|
| K | Linux kernel: `drivers/hid/{hid-lg.c, hid-lg4ff.c, hid-logitech-hidpp.c, hid-ids.h, hid-universal-pidff.c, hid-thrustmaster.c, usbhid/hid-pidff.c, Kconfig}`, `drivers/input/{ff-core.c, ff-memless.c, evdev.c, misc/uinput.c}`, `include/uapi/linux/{input.h, uinput.h}`, `Documentation/input/{ff.rst, uinput.rst}`, `Documentation/ABI/testing/sysfs-driver-hid-logitech-lg4ff` | commit 569b416e5104 | GPL-2.0 (most files or-later); uapi headers with the syscall note |
| LG | berarma/new-lg4ff (`README.md`, `hid-lg4ff.c`) | 2092db19f7b4 (v0.5.0 era) | GPL-2.0-or-later (file headers) |
| FT | gotzl/hid-fanatecff (`README.md`, `hid-ftecff.c`, `hid-ftec.c`, udev rules) | 426b20fa841d | GPL-2.0 |
| TM | Kimplul/hid-tmff2 (`README.md`, docs, `src/hid-tmff2.c`, `src/tmt300rs`, udev rules) | 431d0b63e2b7 | GPL-3.0 (repository); the two `.c` files read say GPL-2.0-or-later |
| UP | JacKeTUs/universal-pidff (`README.md`) | efd9b4af075d | GPL-2.0-or-later (file headers) |
| SM | JacKeTUs/simagic-ff (`README.md`, part of `hid-simagic.c`) | 6fa8c4bc6e9a | GPL-2.0-or-later (file headers) |
| SDL | libsdl-org/SDL: `SDL_haptic.h`, `SDL_hints.h`, `src/haptic/**`, wheel id list in `SDL_joystick.c`, open calls in the Linux joystick file, `README-linux.md` | release-3.4.22 | Zlib |
| FFB | Boomslangnz/FFBArcadePlugin: `DllMain.cpp` (device set-up and effect functions only), `Common Files/Game.h`, `README.md` | 85bdf2a56ff0 | GPL-3.0 |
| MS-x | learn.microsoft.com, DirectInput: MS-dir (Effect Direction, ee417536), MS-eff (DIEFFECT, ee416616), MS-set (SetParameters, ee417952), MS-coop (Cooperative Levels, ee416848), MS-prop (SetProperty, ee417929), MS-load (Downloading and Unloading Effects, ee416813), MS-cmd (SendForceFeedbackCommand, ee417918) | read 2026-12-25 | docs |
| WGI | learn.microsoft.com: Racing Wheel and Force Feedback; `ForceFeedbackMotor`; `ConstantForceEffect.SetParameters`; `RawGameController`; `ConditionForceEffect.SetParameters` (search summary only) | read 2026-12-25 | docs |
| PID | usb.org, Device Class Definition for Physical Interface Devices | 1.0 (`pid1_01.pdf`) | docs |
| LOGI | support.logi.com: G29 platform switch; G29 specifications. logitechg.com: G29/G920 product page | read 2026-12-25 | docs |
| MOZA, SIMU | support.mozaracing.com R9 page; docs.simucube.com Warnings and Driving pages | read 2026-12-25 | docs |
| STEAM | partner.steamgames.com, Steam Input Gamepad Emulation Best Practices; ValveSoftware/steam-for-linux issue 9303 | read 2026-12-25 | docs / issue |
| CR | crates.io and docs.rs pages (not source) of `evdev` 0.13.2, `sdl3-sys` 0.7.4, `windows` | read 2026-12-25 | MIT or Apache-2.0; Zlib; MIT or Apache-2.0 |

Downloaded, nothing used: the kernel's `hid-tmff.c`; new-lg4ff's `hid-lg.c`; hid-fanatecff's `hid-ftec.h`;
universal-pidff's `.c` file and install script; SDL's `CMakeLists.txt`; FFB Arcade Plugin's
`Common Files/Game.cpp`.

## A. Library or own backends

**Recommendation: own thin backends behind one trait. Linux: evdev force feedback, first. Windows: DirectInput, later.
macOS: none for now. No SDL.**

| | SDL3 | Own backends |
|---|---|---|
| Licence | Zlib, fine for us `R[SDL]` | none needed; `evdev` crate MIT/Apache `D[CR]` |
| Build | C library; the Rust binding can build it from source with a feature `D[CR]`; needs CMake and a C compiler `I`. A trimmed build (haptic, joystick, hidapi only) looks possible from the feature list, not tried `U` | Rust only. `nix`, `libc` and `windows` 0.62.2 are already in our `Cargo.lock` |
| Size | full shared library 3.3 MB (3.4.22, Linux); a trimmed static one `U` | small |
| Beside gilrs, Linux | SDL opens its own descriptor on `/dev/input/event*` read-write and does not grab `R[SDL]`; evdev lets several programs open a device `R[K]`. So it would work, with a second device list to match to ours | same descriptor scheme, and gilrs already gives us the device path (`LinuxGamepadExt::devpath`) |
| Beside gilrs, Windows | SDL's haptics are DirectInput, taken exclusive + background `R[SDL]`. Whether that disturbs reading through WGI: `U` | same question, but we choose the mode |
| Old Logitech wheels | SDL has its own user-space driver for them over raw HID (DF, DFP, DFGT, G25, G27, G29), stepped by a thread every 2 ms `R[SDL]`. It gives spring and damper without a kernel driver, but it needs raw HID access, competes with the kernel driver for the same wheel `I`, and the kernel does not stop its forces when the process is killed `I` | not available: stock kernel gives constant force and autocentre only (section D) |
| Side effects | opening a haptic device sets gain to 100% and autocentre to 0 with no restore `R[SDL]`; its docs say the subsystem is not thread-safe `D[SDL]` | ours to decide |
| Gaps | pause and effect status unsupported on Linux `R[SDL]`; under DirectInput the effect count is not known `R[SDL]`; Linux result is no better than evdev, since it calls the same ioctls `R[SDL]` | ours to write and maintain |

Reasons, in order: safety (we want finite effects, our own watchdog, and the kernel's clean-up on death, sections B and E);
one device list, not two; the first tester is on Linux, where SDL adds nothing over the ioctls; no C build in three CI targets.
What we give up: SDL's list of driver workarounds on Windows, and macOS for free.

**Windows: DirectInput over WGI.** Both are reachable from the `windows` crate. SDL and FFB both drive wheels on Windows through
DirectInput `R[SDL, FFB]` (FFB through SDL2), so that is the road with evidence. WGI has motors on any raw controller
(`RawGameController.ForceFeedbackMotors`, Windows 10 1703+) `D[WGI]`, needs no exclusive access as far as the pages say `U`,
and gilrs already uses it, so matching devices would be easier; but which wheels it drives well is `U` and
its page's wheel examples are written for UWP and Xbox `D[WGI]`. Keep the trait narrow so WGI can be tried if a tester's wheel fails.

**The trait** (words, not a signature): open by device path or id; say what it can do (constant, spring, damper, friction,
gain, autocentre, number of effects); set the constant force (signed fraction); set a condition (kind, strength); set autocentre;
stop all; close. Every call returns an error the caller logs. Two implementations from day one: evdev, and a recorder for tests.

## B. Effects, updates, rates

1. **Constant force is the one effect every wheel needs.** All wheel drivers read here offer `FF_CONSTANT`
   `R[K, LG, FT, TM, SM]`; for PID wheels it depends on the device's own descriptor `R[K]`. A wheel without it: refuse, one log line.
2. **Spring** (`FF_SPRING`) for centring, **damper** (`FF_DAMPER`) for calm, **friction** (`FF_FRICTION`) for a heavy wheel at
   low speed. Condition effects are computed in the device or driver from wheel position and speed, so they have no game-loop delay `D[MS-load, WGI]`.
3. **When some are missing** (the G29 on a stock kernel has constant and autocentre only, section D):
   - spring: use `FF_AUTOCENTER`, scaled by us. It is a device-wide setting, not an effect: it is not removed when the descriptor closes `I[K]`, and
     the emulated gain does not scale it on `hid-lg4ff` `R[K]`. If neither exists: no centring in the first stages. Do not
     make a spring from constant force at the game's rate: the delay makes it swing `I` (simulate before ever trying, section G).
   - damper: leave out at first; later a small software damper in the output thread, reading the wheel's axis from the same
     evdev descriptor at the wheel's own report rate `G`.
   - friction: leave out, or use a damper of the same strength. LG itself replaces inertia (and friction on wheels without it) by a damper `R[LG]`.
4. **One long-lived effect per kind, updated in place**, never create-and-destroy: creating one can take many USB round trips on PID wheels
   `R[K]`. Update by uploading with the same effect id; the kernel's document says it normally keeps playing `D[K ff.rst]`.
   Keep the direction field fixed and put the sign in the level: updating direction may restart an effect
   `D[K ff.rst, SDL]`, and FFB carries a user option for wheels (it names Thrustmaster ones) that ignore a direction change `R[FFB]`.
5. **Not infinite: a lease.** Give each effect a length of **300 ms** and renew it every **100 ms** `G`. If our process hangs, the wheel goes free
   by itself. Renewing needs an upload *and* a play event, because drivers differ:

   | Driver | A re-upload while playing | Consequence |
   |---|---|---|
   | `ff-memless` (G29 stock) | restarts the length; once expired the effect is stopped and uploads alone do not revive it `R[K]` | play again after any gap |
   | LG, FT | restarts the length `R[LG, FT]` | fine |
   | TM | does not restart the length `R[TM]` | play is what renews |
   | `hid-pidff` | sends only the reports whose values changed, so a level change does not touch the duration `R[K]` | play is what renews |
   | HID++ (G920, G923 Xbox) | sends the whole effect with its length each time `R[K]`; whether the wheel restarts it `U` | play as well |

   Whether a renewing play is felt as a tick on any wheel: `U`, tester item. If it is, lengthen the lease to 1 s with renewal at 400 ms.
   FFB does the same in spirit: effects of 120 ms by default, updated and run again on a loop of about 16 ms `R[FFB]`.
6. **Rate.** The game gives one value per frame: 57.5 Hz, 17.4 ms. A dedicated output thread ticks every **8 ms** `G` (our own choice, not taken from any source above),
   moves the output towards the target within the slew limit, and sends only when the value to send changed.
   At most one constant-force upload per tick; conditions and autocentre at most 10 a second.
   Reference points: LG and FT step their devices every 2 ms by default, TM every 8 ms `R`.
   HID++ wheels: the driver queues each command, waits for the reply, and warns when 20 are waiting `R[K]`: limit these to one upload per game frame.
7. **Latency** to expect, `I`: up to one frame for the game to react, up to 8 ms for our tick, 1 to a few ms in the kernel (`ff-memless`
   defers an update to its timer, about one jiffy `R[K]`), then the USB transfer. The G29 is a USB full-speed device `D[LOGI]`; its polling interval is `U`.
   Ours is well under one frame; the game's own frame dominates.
8. **Resolution.** On `hid-lg4ff` the force ends as 8 bits, about 127 steps a side; an input level under 256 of 32767 is nothing `R[K]`.
   LG's README says force under about 7.5% is normally less than the wheel's own friction `D[LG]`. So a small non-zero request may be
   unfelt. Offer a "smallest force" setting, default 0; do not raise small forces by default (srallyc never sends zero, section F).
9. **All calls on the output thread, never the game or window thread.** An upload can block: PID creation retries up to 60 times, and a uinput
   device whose owner stalls holds an upload for up to 30 s `R[K]`.

## C. Direction and sign

Our convention: `push` +1 is right (clockwise), -1 left. Everything below is for the constant force.

| API | Convention |
|---|---|
| Linux `ff_effect.direction` | 0x4000 is "left", 0xC000 "right" `D[K input.h]`. With direction 0x4000 a **positive level pushes left**, by the header `I` |
| DirectInput | direction is where the force comes *from*; 9000 (polar) or +x is from the right, and the user must push right to resist, so it **pushes left** `D[MS-dir]`. For one axis: Cartesian, a single 0, sign in the magnitude `D[MS-dir]` |
| SDL | also "where the force comes from"; its steering-axis direction is 0x4000 on Linux and the single 0 on DirectInput `R[SDL]` |
| WGI | a signed vector, -1 to 1 an axis; a negative value "reverses" `D[WGI]`; which way is positive on a wheel `U` |
| FFB | states the same: from the left turns the wheel right `R[FFB]` |

**So: Linux direction 0x4000 always, level = -push x strength. DirectInput: one axis, direction 0, magnitude = -push x strength.**
On `hid-lg4ff`, LG, FT, HID++ and PID the direction is used through its sine (or passed on), so 0x4000 is full and unflipped `R[K, LG, FT]`.
Whether the G29's motor then really turns left: `U`.

Conditions: positive coefficients on both sides resist; negative ones drive the wheel away and Microsoft warns of a feedback loop `D[WGI]`.
Never send a negative coefficient; assert it. Condition centre 0, dead band 0, both sides equal, saturation = our cap.
FFB notes the G920 needs the saturation set, not only the coefficient `R[FFB]`.

**Known inversions.** FT's game list has titles that need their force inverted or set negative `D[FT README]`; so a per-device invert is normal.
Some Moza bases need a fixed direction for conditions; the kernel handles it `R[K]`.

**Settling it with the user** (once per device model, stored with the device, must pass before any game force):
1. Say: hold the wheel lightly at the centre, hands on the rim, fingers and thumbs outside the spokes.
2. Ramp to 10% (gear or belt wheel) or 3% (direct drive or unknown) over 300 ms, hold 500 ms, ramp down `G`.
3. Read the wheel's axis during it. Moved over 2 degrees: that is the answer (moved right though left was asked: invert).
   Not moved: ask "Left / Right / Nothing". "Nothing": up one step (15%, 20%; direct drive 5%, 8%), then stop and report.
4. Repeat to the other side. The two must be opposite; if both go the same way, say so and refuse: this wheel needs work from us.
5. If the axis and the answer disagree, trust neither: refuse and log. The axis itself must be known first
   (steering bound and calibrated, right = +): `AxisCal`, `Joy::axis`.

## D. Devices

### Which device
The wheel is the named device that has the running game's *steering* role bound (`crates/play/src/joy`), and only a device classed as named, never a pad.
Pedal sets and shifters are separate devices. Needed from `joy`: "the device and gilrs id that hold steering for player 1". On Linux take `devpath()`
of that gamepad and open it ourselves, read-write, close-on-exec. On Windows match by vendor and product id; with two alike, ask as `joy::which` does.
Rotation is `DeviceInfo::rotation` / `Joy::set_rotation` (90 to 2520) and `WheelTuning::lock` (270 by default). We never change the wheel's own range.

### Logitech on Linux
| Wheel | Ids (046d:) | Stock kernel | Effects |
|---|---|---|---|
| G29 | c24f (PS3 position / PC mode), c260 (PS4 position), c294 (compatibility, first seen) `R[SDL, K]` | `hid-logitech` binds c24f and c294, **not c260** `R[K]` | constant, autocentre, and gain done in software. **No spring, damper or friction** `R[K]` |
| G27, G25, DFGT, DFP | c29b, c299, c29a, c298 | same driver | same |
| G920 | c262 (c261 before its mode switch) `R[SDL, K]` | `hid-logitech-hidpp` | constant, periodic, spring, damper, autocentre, gain; friction and inertia only on later firmware `R[K]` |
| G923 Xbox/PC | c26e (c26d before) `R[LG, SDL]` | c26e, same as G920 `R[K]` | same |
| G923 PS/PC | c266, c267 | no support in the files read `R[K]`; LG has it `D[LG]` | with LG as below |

- With **LG** (out of tree) a G29 also has spring, damper, friction, periodic, ramp, inertia (as damper) `R[LG]`, with springs, dampers and friction at 30% by default `R[LG]`.
- A compatibility-mode wheel re-connects under its native id when the driver switches it `R[K]`: treat as unplug and plug.
- Range: 40 to 900 degrees on G25/G27/G29/DFGT/DFP `R[K]`, 180 to 900 on HID++ `R[K]`. G29 maximum 900 `D[LOGI]`. The driver sets the maximum at plug-in `R[K]`. sysfs `range` is writable by root only by default `R[K]`.
- Torque: G29/G920 2.3 Nm `D[LOGI]`.
- **The G29's switch.** Logitech says PS4 for a PC, with its Windows software `D[LOGI]`; LG says PS3 for Linux `D[LG]`, and the kernel table agrees. So: **Linux and Steam Deck: PS3. Windows: PS4.**
  Seeing 046d:c260 on Linux, say exactly that instead of "no force feedback".

### Others
| Family | Linux | Notes |
|---|---|---|
| Thrustmaster | Force feedback for T300RS, T248 and, as experimental, TX, T128, T598, TS-PC, TS-XW, T-GT II through TM, out of tree `D[TM]`. Stock `hid-thrustmaster` only wakes the wheel into its real mode `I[K]` | Some need `hidraw` udev rules on Steam Deck `D[TM]`. TM starts forces when the device is opened; its README tells users to turn Steam Input off if a game gets no input `D[TM]` |
| Fanatec | FT, out of tree; base in PC mode. CSL Elite, CSL DD/DD Pro/ClubSport DD; others experimental `D[FT]` | constant, spring, damper, inertia, friction, periodic `R[FT]`; range 90 to 1080 or 2520 by base `R[FT]`; its sysfs writes need group `games` `D[FT]` |
| Moza R3 to R21 | in the kernel from 6.15, and 6.12.24+, 6.13.12+, 6.14.3+ `D[UP]`; vendor 346e `R[K]` | PID: effects by descriptor. R9: 9 Nm peak, no rotation stop `D[MOZA]` |
| Simagic | old firmware: PID on kernels over 6.12; firmware v159 on: SM, out of tree `D[SM]` | base ignores a spring's centre offset; force can vanish if range is changed while outside it `D[SM]` |
| Cammus, Asetek, VRS, FFBeast, PXN | kernel `hid-universal-pidff` `R[K]` | Asetek needs "high torque mode" turned on by its owner `D[UP]`; VRS needs a setting for game springs and dampers `D[UP]` |

### Autocentre: default, off, restore
| Driver | At plug-in | Can we read it back? |
|---|---|---|
| `hid-lg4ff`, LG | off `R` | stock: no. LG: sysfs `autocenter`, in the driver's device folder `D[LG]` |
| HID++ | off `R[K]` | no |
| `hid-pidff` | **full on**, when the device has a built-in one (then `FF_AUTOCENTER` is listed) `R[K]` | no |
| DirectInput | `DIPROP_AUTOCENTER`, on or off only; Microsoft: turn it off before playing effects; can be read `D[MS-prop]`. Property changes other than gain are refused while acquired `I[MS-prop]` | yes |

Rule: read the old value where that is possible. When force starts and autocentre is listed, set 0. On stop, return the value read; where it cannot be read,
the driver's plug-in value from this table; for a driver not in the table, 0. Returning to a strong value ramps over 500 ms.
Autocentre and gain both outlive our process (`ff.rst` says so of gain `D[K]`; of autocentre `I`: closing removes effects only). **Never write gain**: scale in software, so there is nothing to restore.

### Permissions (Linux)
- `/dev/input/event*` needs read-write. systemd's `70-uaccess.rules` gives the logged-in user access to anything marked `ID_INPUT_JOYSTICK` (read on a Linux desktop). Over SSH or without a seat: group `input`.
- We ship no udev rule. On "permission denied" say which file and that logging in at the machine normally grants it.
- A kernel may lack the option: check `CONFIG_LOGIWHEELS_FF`, `CONFIG_HID_PID`. **SteamOS's setting is `U`: ask the tester** (H).

### Steam and the Steam Deck
- Steam says it cannot remap wheels and that games with wheel support should not opt into its generic-controller handling `D[STEAM]`. So a wheel should reach us as itself, not as `28de:11ff` `I`.
- Steam hides real pads from SDL games by an environment setting; a maintainer suspected it hid a wheel too, not settled `D[STEAM]`. gilrs does not use SDL, so this should not touch us `I`.
- Whether Steam opens the wheel, writes to it, or sets autocentre: `U`. Tester runs once from Steam, once from Desktop Mode.
- A Deck needs a powered USB hub for a G29 `I`; the G29 has its own power supply and without it has no force `I`.

### gilrs and wheels
The kernel adds `FF_RUMBLE` to any device with periodic effects `R[K]`, so gilrs' rumble thread, once running, may upload a zero rumble effect to a G920 or a PID wheel 20 times a second (our doc,
"Which Linux pads rumble"). It is silent but costs queue time on HID++. Measure on the virtual wheel; if it shows, do not start that thread while a wheel has the force.

## E. Safety

All numbers `G`. "Full" is the device's maximum at the gain its owner has set.

1. **Off by default.** Turned on per device, after the push test. Never by `ff_gain` or by the rumble setting. The command line can force it off.
2. **Torque class** by vendor and product id: *gear/belt* (Logitech G-series, listed Thrustmaster T-series), *direct drive* (Fanatec DD, Moza, Simagic, Asetek, Simucube, VRS, Cammus C12), *unknown* = treated as direct drive.

   | | Gear/belt | Direct drive or unknown |
   |---|---|---|
   | Default strength (of full) | 30% | 6% |
   | Highest the slider goes | 60% | 15%; past it only with "My wheel is weak at this" confirmed, then 40% |
   | Slew limit, rising | 8 of full per second (0 to 30% in 38 ms) | 1.5 per second (0 to 6% in 40 ms) |
   | Autocentre or spring at most | 25% | 5% |

   Why: 30% of a G29 is about 0.7 Nm; 6% of a 9 Nm base about 0.5 Nm. Simucube's guide says set no more than one hand can hold, and keep hands clear when a
   simulator starts, as some cause a sudden spike `D[SIMU]`; its own hands-off detection exists `D[SIMU]`. The base's own limit is the owner's and stays in force.
3. **The cap is applied last**, after every sum and curve, in the output thread. Non-finite numbers become 0 and are logged.
4. **Ramp-in**: after start, resume, state load or re-plug the force is scaled from 0 to 1 over 1 s.
5. **Arming**: no force until, since the game was entered, the player has turned the wheel by 5 degrees *and* the game says it is being driven (for indy500 the condition its `Ground` table already uses,
   `only_while`). Attract mode must leave the wheel free: indy500's centring bytes are also sent outside a race (our doc, 1 and 7.3).
6. **Stop** means: target 0, constant force 0 within 50 ms (no slew limit downward), then the effects stopped, autocentre at 0. It happens on:
   pause and Esc menu, photo mode, launcher, state load, leaving the game, quit, **focus loss**, fast-forward or frame stepping, network game (no wheel force there at first),
   the binding of steering changing, and a frame-count jump.
7. **No game frame for 150 ms** (`SILENCE`, as rumble has): stop. Checked by the output thread's own clock, not the event loop.
8. **Watchdogs, three deep**: the output thread (7); the 300 ms lease, if the thread or whole process hangs; the operating system, if the process dies.
9. **Stop key**: one bindable action, "Wheel force off", with a keyboard default, usable while playing; also any time Esc is pressed. It holds until turned on again in the menu. Handled before anything else in the frame.
10. **Unplug**: the write fails (`ENODEV`); drop the output, one log line, no retry loop. Plugged in again: ramp-in and arming start anew; the push test does not repeat for the same model.
11. **Any upload error**: stop all and turn off for the session, with a notice. Not a silent retry.
12. **What happens when the process ends:**

    | How | Linux | Windows |
    |---|---|---|
    | Normal quit | we stop and restore | same |
    | Panic, SIGTERM, crash, SIGKILL | the kernel closes the descriptor, and closing stops and erases every effect that descriptor owned `R[K]`. **Autocentre and gain stay** `I` | effects are unloaded when the device is unacquired `D[MS-load]`; that a killed process is unacquired cleanly by every wheel driver is `U`. So is whether an effect's duration still ends after a kill or a hard crash: Microsoft does not say, and the effect driver may run inside our process `U` |
    | Process alive but stuck | lease | lease |
    | Descriptor copied to a child process | the close does not come until the child ends too `I`: so close-on-exec is required, and tested | - |

    A panic hook and the existing `ctrlc` handler also ask for a stop, best effort. After a kill with centring on, the next start sets autocentre before anything else.
    Windows: take the device exclusive (needed for force `D[MS-coop]`) and **foreground**: Windows then releases it and unloads the effects itself when the window loses focus `D[MS-coop, MS-load]`.
13. **Oscillation with hands off.** Cause: a force that depends on the wheel's angle, one to two frames late. Measures: prefer device-side spring and damper; no software spring;
    a light damper whenever the wheel has one (10% gear, 3% direct drive) while any angle-dependent force plays; and a detector: if the wheel swings over 10 degrees, reversing 4 times within 1.5 s with the force
    changing sign along with it, halve the force; if it goes on for another second, stop with a notice. indy500 has no angle-dependent force of its own (F), so it is the right first game.

## F. From `Feedback` to forces

General rules (`G` unless marked): target = sum of layers, each -1..1, times strength, then cap.
*Force* is a level held until the next one. *Kick* adds to it. *Center*, *Spring*, *Clutch* are conditions. Whether a family holds until the next byte of its own family or any byte replaces it is unknown (our doc 7.6).

### indy500 (first)
| Bytes | `Feedback` | Wheel | Certainty |
|---|---|---|---|
| `0x5n`, `0x6n` | Kick, n/7, push left/right | Constant force n/7 in the push's direction, following the byte each frame. The game shapes it itself: 4,3,3,2,2,1,1,0 over 8 frames (139 ms), held at 4 while touching | Sides: carried over from Daytona's test names, agree with the walls. That it is a turning force of this size: guess |
| `0x35` (road), `0x30` (standing) | Center 5/7, 0 | Spring, else autocentre: level x the class's centring maximum. Sent on 2 frames of 4, so hold it. Drop after 8 frames without one, **not counting frames that have a kick** | Named CENTERING. Strength: guess |
| `0x40` (grass) | not decoded | nothing to do: centring runs out in 8 frames, so grass feels loose, which fits the name UNCENTERING in Daytona's test. Do not change the decoder for this | guess |
| `0xAn`, `0xBn` | not decoded | nothing. Log them | meaning unknown |
| `0x38`-`0x3F` | Center by the low three bits | not seen in a race; the test menu sends levels 1-7 as `0x38`-`0x3E`, so the decoder reads those one step low. Leave, note it | open |

A long scrape kicks 24 frames of every 28 (our doc 6). After 1 s of that, take the kick to 60%, as the rumble does.
There is no cornering force in this game: outside contact the wheel only centres. Say so in the docs, or testers will report it as a fault.

### The rest, in this order
| Game | Mapping | Guesses and risks |
|---|---|---|
| `stcc` | Force (signed, 7 levels) to constant force. Smooth over 2 frames, as the steps are 14% | Good first cornering force. Steering weight from the tyres, so the loop closes through the car: needs the damper |
| `srallyc` | Force 1/32 to 31/32; Kick at 32/32 for as long as sent | At "zero" it sends the smallest push, three frames left, one right: treat 1/32 as 0. On the select screen the game runs the wheel as a **servo** to the centre: arming keeps that off at first. Highest force of all games: check the crash at the lowest strength |
| `overrev`, `sgt24h` | Force from the lamp byte, 15 levels | Sides are taken from "back to the centre". Strongly angle-dependent: highest swing risk; last of the force games. overrev is noisy: smooth over 2 to 3 frames |
| `daytona` | Each byte sent once. Center n/15 as spring; Clutch as friction, else damper; Spring as spring at n/7; the three replace one another. Kick: 8 frames at level, then fade over 4. Uncenter: centring off until the next Center | Most guesses of any game: what Clutch, Spring and Uncenter do on the cabinet is unknown |
| `waverunr`, `manxtt`, `skisuprg`, `rchase2`, `motoraid`, `desert`, `topskatr` | nothing | No wheel, or no signal for one |

The RAM bumps and the ground rumble stay the pads' only. A wheel device gets no rumble.

**A tester must judge**: that a right-hand wall pushes left; whether a kick is a shove or a slap; how strong against the road; whether centring is too stiff or absent;
whether grass feels loose; any buzz, tick or swing; whether anything moves in attract mode or menus.

## G. Testing without a wheel

**1. Recorder backend** (all systems): stores each call with a time. Unit tests of mapping, caps, slew, lease, stops.

**2. Virtual wheel through uinput** (Linux). A test process makes a device with an X axis, pedals, buttons and chosen force feedback bits, answers uploads and erases, and records them with play, gain and autocentre events.
`evdev` 0.13.2 has the calls for it `D[CR]`. Facts to build on `R[K]`: it must set the number of effects or creation fails; it sees `EV_UINPUT` upload/erase requests and must answer each, or the caller waits up to 30 s;
closing the player's descriptor produces erase requests. uinput does *not* expire effects by itself, so the recorder keeps the lease clocks, in two kinds: "upload renews" and "only play renews".
`/dev/uinput` is writable where a udev rule grants it; where it is not (CI), the tests skip **with a printed line**. Use a test vendor id, never a real wheel's; let tests inject the driver class.
Profiles: *G29 stock* (constant, autocentre, gain), *G920* (all conditions), *PID* (autocentre full on at start), *constant only*, *no constant*.

**3. Simulated wheel** in the recorder: inertia x acceleration = motor + hand - damping x speed - friction, plus end stops and a delay. Starting values, all `G`: inertia 0.04 kg m2, 2.3 Nm full,
friction 0.17 Nm (7.5% of full, from LG's remark), damping 0.02 Nm s/rad, delay 10 to 50 ms; second set at 9 Nm, friction 0.05. Hands: off, light (spring to a target), firm.
For angle-dependent games a small stand-in (force from angle and speed, as our doc's table 7.5) closes the loop.

**4. Replay.** `--ff-log` lines carry frame, raw bytes and decoded values, but no wheel position. Extend the line (new fields at the end): wheel -1..1, driven yes/no, target, sent level, centring, state (off, waiting, ramping, on, stopped: why), upload time in us.
A test tool plays a log through mapping and simulated wheel. Old logs still work with the wheel at 0.

| # | Test | Pass |
|---|---|---|
| 1 | Mode off; no push test done; no steering bound | not one write to the device; it is not opened for writing |
| 2 | Kick `0x54`, then `0x64` | direction field 0x4000 both times; levels opposite; `0x54` positive (left) |
| 3 | Invert on | exactly the negative of 2 |
| 4 | Every byte 0-255, any strength, NaN and infinity put in | output within the cap; never a negative coefficient |
| 5 | Random targets for 60 s | rise per tick within the slew limit; at most 125 uploads/s; on the HID++ class at most 58/s |
| 6 | Each stop cause in E6 | level 0 within 50 ms, then stopped, autocentre 0; resuming ramps over 1 s |
| 7 | Frames cease, thread alive | 0 within 210 ms (150 ms wait, 50 ms stop, one tick) |
| 8 | Output thread frozen (test hook), and SIGSTOP of the player | recorder's lease shows the effect over within 300 ms of the last renewal, for both kinds of renewal |
| 9 | SIGKILL, SIGTERM, panic while a force plays | an erase for every effect within 100 ms; the same with a child process running |
| 10 | Device destroyed mid-force; made again | one log line, no panic, no busy loop; force only after arming |
| 11 | Recorder stops answering uploads | game frames keep their pace (none over 25 ms because of it); quit still ends within 1 s |
| 12 | Profiles without spring, without autocentre, without constant | falls back as in B3; refuses the last with one line |
| 13 | Autocentre: PID profile | 0 while playing, back to its starting value after |
| 14 | indy500 replay: a recorded wall hit, a scrape, a lap | kick sides right; 8-frame shape kept; centring never flickers between frames; scrape falls to 60% after 1 s |
| 15 | indy500 attract and test menu, 45,000 frames | not one non-zero command |
| 16 | Simulated wheel, hands off, all delays, each game's mapping | after a 20-degree push: at rest (under 2 degrees) within 3 s, or the detector stops it. No growing swing |
| 17 | The same with the sign deliberately wrong | the push test refuses it; the simulation shows it run to the stop. Proves the test can fail |
| 18 | Hands light, steady corner | wheel moves less than 5 degrees in one frame |
| 19 | State hashes of a scripted run, wheel on and off | the same |
| 20 | Real gilrs beside us on the virtual wheel | input events unchanged; count of rumble uploads noted |

**Windows and macOS.** Without a device: 1, 3, 4 and the recorder tests run everywhere; the DirectInput code compiles and handles "no device". Its calls can only be judged by a tester. macOS has no backend; the rows are greyed.
Not testable at all here: real sign, strength, feel, ticks at renewal, real latency.

## H. Settings, first run, tester, plan

**Settings** (words only), in the wheel's own settings beside its rotation, shown only for a named device that steers:
- *Wheel force*: Off / On. Off by default. Under it, why it cannot be on ("This wheel offers no force", "Set the switch behind the lights to PS3", "Not on macOS").
- *Strength*: percent, to the class's limit. Kept per device; a game may have its own.
- *Centring*: percent of what the game asks, 0 to 100, default 100.
- *Smallest force*: 0 to 15%, default 0.
- *Test the direction*: the push test. *Reverse direction*: set by the test, can be changed.
- *Stop key*: which one it is.
- *Status*: device, driver, effects it offers, what is being sent.

Keep these apart from `force_feedback` and `ff_gain`, which are the pads'. Suggested keys: in `devices.txt` per model, `wheel_force`, `wheel_strength`, `wheel_invert`, `wheel_min`; on the command line `--wheel-force off|on`.

**First run**: 1. The wheel will move by itself; hands on the rim, thumbs out of the spokes, nothing hanging from it, children and pets clear. 2. Push left, answer. 3. Push right, answer. 4. "Which key stops it", press it once. 5. Strength, with a "try it" push. Only then On.
For direct drive add: set your base's own limit low first; keep its emergency stop in reach.

**Tester's script, G29** (about 20 minutes; do it on a desktop Linux first if there is one, then the Deck):
1. Wheel's power supply in; switch at PS3; plug in; let it finish turning by itself.
2. Send the output of: `lsusb | grep 046d`; `uname -r`; `cat /sys/class/input/event*/device/name`; `zgrep -E "LOGIWHEELS_FF|HID_PID=" /proc/config.gz`; `lsmod | grep -i logitech`. Is new-lg4ff installed? Which kernel module is it?
3. Desktop Mode, reModel started directly, `--game indy500 --ff-log wheel.txt`. Do the first-run screens. Did left go left?
4. Leave it on the attract screen for two minutes, hands off. Did it move?
5. Drive a clean lap at 30%. Is it centring? Then touch the right wall, the left wall, scrape along one, cross the grass. For each: which way, how strong 1-5, shove or slap, any ticking.
6. On a straight, take your hands off for 5 seconds. Does it swing?
7. While pushed against a wall: Esc. Again: the stop key. Again: switch to another window. Again: `kill -9` from another terminal. Again: pull the USB cable. Free at once each time? After `kill -9`, is it still centring?
8. The same from Steam in Game Mode: does it still show as a G29, and does step 5 feel the same?
9. Strength up to 50% if 30% felt weak.
10. Attach `wheel.txt`, `play.log`, and Help > Report a problem.

**Stages** (each its own review; the first four need no hardware):
1. **Core, no device**: mapping for indy500, limits, slew, arming, stops, lease; recorder; simulated wheel; log fields; tests 1-7, 14-18.
2. **Linux backend and virtual wheel**: evdev output thread; tests 8-13, 19, 20. Kicks only. Reached by the command line only.
3. **Centring**: spring, or autocentre with restore; tests 12, 13 again.
4. **Screens**: push test, settings, stop key, status, docs marked "experimental". Then a release candidate for the tester with **indy500 only**.
5. **After the G29 report**: tune; then stcc; then srallyc.
6. **Damper and swing detector on real wheels**, then overrev, sgt24h, daytona.
7. **Windows, DirectInput**, once somebody with a wheel there will test. Direct drive leaves "experimental" only after a report from such an owner.

## I. Decisions

1. Centring on a stock-kernel G29 uses the wheel's own autocentre (at most 25%), though it stays on if the
   player is killed outright, until the next start or replug.
2. Direct drive wheels are refused until somebody with one offers to test.
3. The `evdev` crate is used, checked to open close-on-exec.

## Main unknowns, in one place
Real direction and strength on any wheel; what the cabinet's own board did with each byte; whether renewal is felt; SteamOS's kernel option for Logitech wheels; what Steam does to a wheel;
whether exclusive DirectInput disturbs gilrs' reading; what Windows drivers do when a process is killed; WGI's coverage; macOS (Apple's Force Feedback framework exists `D`; its state on current systems, and which wheels it reaches, not established).
