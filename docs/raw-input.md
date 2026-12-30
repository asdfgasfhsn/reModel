# Raw input for several light guns (design note, issue #22)

Status: research and design only. Nothing here is built. Nobody on the project
can test on Windows or with real light guns.

Every claim carries a confidence marker:

- **[src]** read in source code or a first-party document we fetched, cited in
  the Sources section (S-numbers).
- **[run]** observed by running something on this Linux machine.
- **[inf]** an inference from the above, not tested.
- **[unc]** unconfirmed: from a search summary, a second-hand page, or not found.

Paths under `winit/` are relative to `winit-0.30.13/src/` in the cargo registry
(the version in `Cargo.lock`).

## The problem

On Windows every mouse-like gun feeds the one system cursor, so two guns fight
over it. A program that reads Raw Input gets each device separately, with a
per-device handle [src S10, S11]. Linux and macOS also have one pointer, with
per-device readers underneath (evdev, IOKit HID).

## How guns work in the player today [src: this repo]

(Written before `seats.rs` became `players.rs`: the routing described here is the
older one. See docs/play.md, "Players".)

- Gun games are those whose `controls.guns` is non-empty in
  `crates/romset/src/games/`: `hotd`, `vcop`, `vcop2` (screen guns), `bel` and
  `gunblade` (mounted guns). The other games have `guns: &[]`.
- `crates/play/src/main.rs` keeps one mouse: `mouse: Option<(f64, f64)>` (window
  position from `WindowEvent::CursorMoved`, cleared on `CursorLeft`),
  `mouse_used`, `mouse_buttons: [bool; 2]`. `mouse_aim()` turns it into view
  fractions with `g.view.to_view_fraction`, which is None off the picture; the
  game reads that as an offscreen shot.
- `cabinet.rs` (the seats path) takes a `Mouse { aim, buttons, used }` in
  `Frame`. Per gun `g < players`: a seat held by a pad aims with that pad's
  sticks (`StickCursor`); the keyboard's seat (or seat 0 when the keyboard is
  out) gets the mouse (left = trigger, right = reload); with no mouse the loose
  pad's sticks aim. The older single-seat path in `main.rs` (around line 3470)
  does the same: mouse on gun 0, stick on gun 1.
- Output goes through `model2::input::apply_gun(bus, g, GunState { at, trigger,
  reload })`, `at: Option<(f32, f32)>` in view fractions. The game's own GUN
  SETTING calibration then works on what the board reports.
- Seats (`seats.rs`) are `Who::Keyboard | Who::Pad(id)`; pads are remembered by
  `PadKey { name, uuid }`. This is the model to extend.
- Input scripts express guns as `gun1=x:y@from-to` / `off@...`; no game-side
  change is needed.
- The player does not use winit `DeviceEvent`s today: no `DeviceEvent`,
  `device_event` or `listen_device_events` in `crates/` (grep). egui-winit
  0.37.0 only offers a helper that takes a mouse-motion value and a description
  function (`egui-winit-0.37.0/src/lib.rs:831,2629`), it does not consume
  device events itself [src].

So the work is on the player side: produce a per-gun `(aim, trigger, reload)`
from a device that is not the system cursor.

## 1. winit 0.30.13 [src, all from the registry source]

### What device events exist

`winit/event.rs:471-505`: `DeviceEvent::{Added, Removed, MouseMotion { delta },
MouseWheel, Motion { axis, value }, Button { button, state }, Key}`.
`MouseMotion` is documented as "raw, unfiltered physical motion ... in
unspecified units. Different devices may use different units" (`event.rs:475-484`).
`Motion` is "motion on some analog axis ... reported for all arbitrary input
devices ... If the device is a mouse device then this will be reported
alongside the MouseMotion event" (`event.rs:491-497`). The `DeviceId` is an
opaque, hashable, ordered newtype (`event.rs:447`).

Device events are controlled by `DeviceEvents::{Always, WhenFocused (default),
Never}` (`event_loop.rs:597-607`, `#[default]` on `WhenFocused`). The default is
enough for a focused player window.

### Per platform: is the DeviceId per physical device?

| Platform | Answer | Evidence |
|---|---|---|
| Windows | **Yes**: the id is the Raw Input `hDevice` of the event, truncated to `u32` | `windows/event_loop.rs:2552` (`wrap_device_id(data.header.hDevice as _)`), `windows/mod.rs:67,88` |
| Linux X11 | **Partly**: the id is the XInput2 device id, but winit selects raw events only on `ALL_MASTER_DEVICES`, so with a normal setup all mice are one master pointer [inf] | `x11/mod.rs:63,671`; `x11/event_processor.rs:1405-1423,1429-1473` use `xev.deviceid` |
| Linux Wayland | **No**: `DeviceId` is a unit struct ("Dummy device id, since Wayland doesn't have device events"); the only events are relative-pointer motion, with that dummy id. `listen_device_events` is a no-op | `wayland/mod.rs:65-71`; `wayland/seat/pointer/relative_pointer.rs:60-77`; `wayland/event_loop/mod.rs:688` |
| macOS | **No**: a single constant `DEVICE_ID` | `macos/mod.rs:37-46` |

The Wayland protocol itself gives clients no per-physical-device identity:
`wl_seat` reports a seat name and capability classes only, and `wl_pointer`
events carry no device id [src S14]. So on Wayland the winit route cannot work
and only evdev (below) can separate mice.

### Windows: how winit uses Raw Input

- winit registers by itself, at event-loop creation, for the **mouse and
  keyboard** usages (generic desktop page 0x01, usages mouse and keyboard):
  `windows/event_loop.rs:208` calls
  `register_all_mice_and_keyboards_for_raw_input(thread_msg_target, Default::default())`;
  the function is `windows/raw_input.rs:133-162`.
- Flags: `WhenFocused` (default) = `RIDEV_DEVNOTIFY`; `Always` = `RIDEV_DEVNOTIFY |
  RIDEV_INPUTSINK`; `Never` = `RIDEV_REMOVE` (`raw_input.rs:139-147`). Not
  `RIDEV_NOLEGACY`, so the normal `WM_MOUSEMOVE` and cursor still work.
- The target is winit's own hidden **thread message window**
  (`create_event_target_window`, `windows/event_loop.rs:~930-945`, a
  `WS_EX_TOOLWINDOW | WS_EX_LAYERED | ...` window), not the player's visible
  window. Its HWND is not exposed publicly [inf].
- Hotplug: `WM_INPUT_DEVICE_CHANGE` becomes `DeviceEvent::Added/Removed` with the
  handle as the id (`windows/event_loop.rs:2512-2523`).
- **Absolute data is not dropped, and not flagged.** The code reads
  `has_flag(mouse.usFlags, MOUSE_MOVE_RELATIVE)` (`event_loop.rs:2569`).
  `MOUSE_MOVE_RELATIVE` is `0` (`windows-sys-0.52.0/.../HumanInterfaceDevice/mod.rs:2668`;
  Microsoft: "MOUSE_MOVE_RELATIVE 0x00" [S11]) and `has_flag` is
  `bitset & flag == flag` (`windows/util.rs:41-46`), which is always true for
  flag 0. So `lLastX/lLastY` of an **absolute** device (0..65535 normalised
  coordinates [S11]) are emitted as `Motion` and `MouseMotion { delta }` with the
  raw absolute values (`event_loop.rs:2570-2596`). Consequences [inf, not run]:
  no flag says it was absolute, nor whether `MOUSE_VIRTUAL_DESKTOP` was set;
  an axis equal to 0 is skipped (`if x != 0.0`), so a gun at the exact left or
  top edge sends nothing on that axis; the player would have to be told per
  device that it is absolute.
- Buttons: `DeviceEvent::Button { button: 0..4 }` from the `RI_MOUSE_BUTTON_n`
  flags (`raw_input.rs:198-206`; button 0 = left).
- **Device name or path from a DeviceId: yes, on Windows only.**
  `winit::platform::windows::DeviceIdExtWindows::persistent_identifier()`
  (`platform/windows.rs:648-660`, implemented at `windows/mod.rs:75-83`) calls
  `GetRawInputDeviceInfoW(RIDI_DEVICENAME)` (`windows/raw_input.rs:98-123`) and
  returns the device interface path string, or None if the device is gone.
  There is no equivalent on X11, Wayland or macOS.

## 2. Windows Raw Input details and `windows-sys`

### What Microsoft documents [src S10-S13]

- `RAWMOUSE.usFlags`: `MOUSE_MOVE_RELATIVE` 0x00, `MOUSE_MOVE_ABSOLUTE` 0x01,
  `MOUSE_VIRTUAL_DESKTOP` 0x02, `MOUSE_ATTRIBUTES_CHANGED` 0x04,
  `MOUSE_MOVE_NOCOALESCE` 0x08. For absolute, `lLastX/Y` are "normalized
  absolute coordinates between 0 and 65,535 ... In a multimonitor system, the
  coordinates map to the primary monitor"; with `MOUSE_VIRTUAL_DESKTOP` "the
  coordinates map to the entire virtual desktop" [S11]. Microsoft's own sample
  maps these with `GetSystemMetrics` and `MulDiv`.
- `GetRawInputDeviceInfo(RIDI_DEVICENAME)` returns "the device interface name"
  (a HID path); for this command only `pcbSize` counts characters, not bytes
  [S12]. `RIDI_DEVICEINFO` returns `RID_DEVICE_INFO` (vendor and product ids for HID
  devices) [S12].
- `RIDEV_DEVNOTIFY` gives `WM_INPUT_DEVICE_CHANGE` (`GIDC_ARRIVAL` = 1,
  `GIDC_REMOVAL` = 2, lParam = device handle) [S13]. `RIDEV_INPUTSINK` receives
  input when not in the foreground and needs a `hwndTarget` [S10]. With
  `hwndTarget` NULL, input "follows the keyboard focus" [S10].
- Microsoft's "Using Raw Input" page notes that `GetRawInputBuffer` is the way
  to drain a 1000 Hz mouse; and that with the buffered pattern `RIDEV_DEVNOTIFY`
  must not be combined with range-filtered `PeekMessage` [S15].

### The registration conflict (confirmed)

Microsoft: "Only one window per raw input device class may be registered to
receive raw input within a process (the window passed in the last call to
RegisterRawInputDevices). Because of this, RegisterRawInputDevices should not
be used from a library, as it may interfere with any raw input processing logic
already present in applications that load it." [S16, src]

winit has already registered the mouse class for its hidden window
(section 1), so our own `RegisterRawInputDevices(mouse -> our window)` replaces
winit's: winit's `DeviceEvent`s for mice and its `Added/Removed` stop. The
player does not use them, and neither does egui-winit (above), so this is
harmless today [src]. If we ever need both, the options are: use winit's events
only (section 1), or register ours and treat winit's as gone. winit's keyboard
registration is a separate usage and is unaffected [src: separate array
entries, `raw_input.rs:149-161`]. A later `listen_device_events` call by winit
would re-register and take the class back [src: `event_loop.rs:491`]; the player
never calls it.

### What `windows-sys` already exposes at our locked version [src, registry]

`crates/play/Cargo.toml:37` uses `windows-sys = "0.61"`, locked at 0.61.2, with
`Win32_Foundation, Win32_Security, Win32_Storage_FileSystem, Win32_System_Console,
Win32_System_Diagnostics_Debug, Win32_System_Kernel, Win32_System_Memory,
Win32_System_Pipes, Win32_System_Threading`. (winit pulls its own windows-sys
0.52 separately; the two coexist.) In 0.61.2 the raw input items sit in
`Windows/Win32/UI/Input/mod.rs`: `RegisterRawInputDevices`, `GetRawInputData`,
`GetRawInputBuffer`, `GetRawInputDeviceInfoW`, `GetRawInputDeviceList`,
`RAWINPUTDEVICE`, `RAWINPUTHEADER`, `RAWMOUSE`, `RIDEV_*`, `RIDI_DEVICENAME`,
`RIM_TYPEMOUSE`, `MOUSE_MOVE_ABSOLUTE`, `MOUSE_VIRTUAL_DESKTOP`. The `RI_MOUSE_*`
button flags, `WM_INPUT`, `WM_INPUT_DEVICE_CHANGE`, `HWND_MESSAGE`,
`CreateWindowExW`, `RegisterClassW/ExW`, `DefWindowProcW`, `GetMessageW`,
`PeekMessageW`, `ClipCursor` are in `.../UI/WindowsAndMessaging/mod.rs`, and
`GetModuleHandleW` in `.../System/LibraryLoader/mod.rs`.

Features to add: `Win32_UI_Input` (the Raw Input API; module gate seen in
`UI/Input/mod.rs`), `Win32_UI_WindowsAndMessaging` (window, messages, button
flags), `Win32_System_LibraryLoader` (module handle). `Win32_Foundation` is
already enabled. I did not compile this on Windows, so a missing transitive
feature (for example `Win32_Graphics_Gdi` for some window structs) is possible
[unc]; the first build will say.

## 3. Linux

### Without evdev

- **Wayland**: no per-device identity in the protocol [src S14]; winit gives a
  dummy id and relative-pointer motion only [src, section 1]. Nothing to
  separate two mice.
- **X11**: XInput2 has per-device raw events, but winit selects master devices
  only (`x11/mod.rs:63,671`), merging mice [inf]. A custom XInput2 selection of
  slave devices (`XIAllDevices`) would work on X11 but not under Wayland [inf,
  not tested; XWayland would not expose physical devices either [unc]].
- So evdev is the only route that works on both.

### evdev crate [src S17, S18: docs.rs and crates.io]

- Version 0.13.2, released 2025-09-15; earlier 0.13.1 (2025-04), 0.13.0
  (2025-01), 0.12.2 (2024-05); first published 2015. About 2.9 million downloads
  total, 1.2 million recent. Repository `github.com/cmr/evdev`. Dependencies:
  `bitvec`, `cfg-if`, `libc`, `nix 0.29`; optional `tokio`, `serde`,
  `futures-core`. Unix only. Maintenance looks healthy, release cadence about
  every few months [src].
- API [src S17]: `evdev::enumerate()` ("crawls `/dev/input`"); `Device::open(path)`,
  `Device::from_fd(fd)`; `name()`, `physical_path()`, `unique_name()`,
  `input_id()` (bus, vendor, product, version); `supported_relative_axes()`,
  `supported_absolute_axes()`; `get_absinfo()` (min, max, value per absolute
  axis, from `EVIOCGABS`); `supported_keys()`; `grab()` / `ungrab()`;
  `fetch_events()` and `as_raw_fd()` for polling; optional tokio `EventStream`.
  So ABS versus REL is a capability query, and the axis range is available. The
  crate docs say opening a device "typically requires running as root" and that
  `Device::from_fd` takes an fd opened by a privileged helper such as logind.
- Stable identity on Linux: `/dev/input/by-id` and `/dev/input/by-path` names,
  and `physical_path()` [run: both seen on this machine, below].

### Permissions [run + src]

On this machine: `/dev/input/event*` are `crw-rw---- root input`, and the user
is in groups `asdfgasfhsn, docker, wheel`, not `input`. Opening
`/dev/input/event3` (Keychron's mouse interface) and `/dev/input/event7`
(Logitech G304) both fail with "Permission denied"; so do `/dev/input/mouse0/1`.
`getfacl /dev/input/event7` shows no user ACL [run].

The shipped udev rule `/usr/lib/udev/rules.d/70-uaccess.rules:61` tags only
`ID_INPUT_JOYSTICK` devices with `uaccess` (so the logged-in user gets an ACL on
them) [run: read from this machine's file]. So a **joystick-mode gun** is readable
without extra setup on a distro that ships this rule, a **mouse-mode gun is not**:
it needs the `input` group (`usermod -aG input`), or a local udev rule giving
`uaccess` to the specific VID/PID [inf]. The same limits apply to flatpak and
sandboxed installs [unc]. A throwaway evdev program would just report EACCES
here; I did not write one. `/dev/uinput` does carry a user ACL for this user
here (`getfacl`), so a virtual-device test could be possible locally, but the
virtual device's own event node would again be `root:input` by default [inf,
untested].

### Proof that two mice enumerate separately [run]

`/proc/bus/input/devices` lists two pointer-class devices from different USB
ports with different `Phys` strings: "Logitech G304" (`Phys=usb-0000:03:00.0-3/input2:1`,
handlers `event7 mouse1`) and "Keychron Keychron K8 Pro Mouse"
(`Phys=usb-0000:28:00.3-2/input2`, handlers `event3 mouse0`).
`/dev/input/by-id` has `usb-Logitech_USB_Receiver-if02-event-mouse` and
`usb-Keychron_Keychron_K8_Pro-if02-event-mouse`, and `by-path` has
`pci-0000:03:00.0-usb-0:3:1.2-event-mouse`. So the kernel presents each mouse as
its own node with a stable id and path. Reading them was not possible without
the `input` group.

## 4. Real gun hardware (manufacturers' own documents where reachable)

None of this includes emulator code. The Ultimarc manual contains an emulator
configuration chapter; only its description of device ids was read.

| Gun | Presents as | Configurable? | Two identical units distinguishable? | Confidence |
|---|---|---|---|---|
| **AimTrak** (Ultimarc) | "Your PC sees the AimTrak Light Gun as an ordinary mouse input device", and buttons as mouse or joystick buttons [S3]; Windows Device Manager lists "Mouse and Game Controller device" [S3]. Whether the mouse is absolute is not stated; the manual's "air mouse" tilt-off mode and "cursor follows the gun's aim" imply it positions the cursor [inf] | Per button: mouse left/right or gamepad button, on-screen and off-screen assignments; Trigger Off Screen = Mouse Right by default [S3] | **Yes**: the config utility's "Change Device ID" tab sets ID 1 to 4; each needs a unique ID; the device re-enumerates; the mouse function then has USB PID 1601, 1602 ... and the gamepad function appears as "ATRAK Device #n" [S3] | src (S3) except absolute = inf |
| **GUN4IR** (JB) | "standard HID mouse, gamepad and bluetooth"; input mode setting "Mouse/Keyboard, Gamepad, or Hybrid", default Mouse/Keyboard [S4, S5] | Yes, by serial command, button combo or GUI, also "Offscreen shot: Disabled / Lower left corner shot / Reload button" [S4] | The installer asks for a player (P1 to P4) per gun; the manual says this parameter "is only useful for Mame to have a fixed gun assignment" [S4], which suggests the player number is visible to the OS (USB identity or name) [inf]. A third-party note quotes a name like "GUN4IR ... P1 Mouse" [unc, second hand] | src for modes, unc for identity; **absolute vs relative not stated** in S4 or S5 |
| **Sinden** | Defaults to mouse emulation, which makes two guns conflict; a "Joystick Movement" option (firmware 1.9 and software 2.05 beta or later) presents the aim as a joystick instead [S6, search summaries of the Sinden wiki, official site pages returned 403] | Yes: Main tab option, plus a "Joystick Device" option per gun in the Firmware Upgrade tab | The wiki says two guns with the same camera ID can conflict and that software 2.07 runs two guns in one instance; whether each unit has a distinct USB serial is not stated [unc] | **unc**: the wiki pages could not be fetched, only search summaries; Sinden's own pages (support, drivers) say nothing on modes [S7] |
| **Blamcon** | "a USB device emulating a HID mouse or a gamepad"; no keyboard mention [S8] | Mouse or gamepad mode | "up to four players at the same time with selectable hardware ID", or several guns sharing one ID [S8] | src for these statements; absolute not stated |
| **Retro Shooter** (RS3 Reaper) | The 2025 manual's table of contents (seen in a search summary only; the PDF exceeded the fetch size limit) lists "switches mouse + keyboard to joystick (Game controller)", and the product page offers player 1 to 4 selection [S9] | Mouse/keyboard or game controller | Player 1 to 4 setting [S9] | **unc**: PDF not read |

Reading across the table: all five can present as a mouse, and all but possibly
the Retro Shooter's USB mode advertise a gamepad/joystick alternative. Where the
manual speaks of two guns, the supported way to tell them apart is a per-gun
player or hardware ID that changes the USB identity (AimTrak, Blamcon, GUN4IR,
Retro Shooter) or a separate software instance and joystick mode (Sinden). That
fits a design keyed on the OS-visible device path, which includes VID/PID and
(for AimTrak and probably the others) a per-ID PID, with a "pull the trigger"
fallback. Whether those guns report absolute coordinates over their mouse
interface is the one thing no first-party document we reached states, and it is
the first thing the testers should dump.

## Design

### Layer

A new module `crates/play/src/guns.rs`, no game knowledge, a trait the platform
backends implement:

```
trait GunSource {
    fn poll(&mut self, out: &mut Vec<GunEvent>);   // non-blocking
    fn devices(&self) -> Vec<DeviceInfo>;           // for the settings screen
}
struct DeviceInfo { key: GunKey, name: String, kind: Relative | Absolute | Unknown, connected: bool }
enum GunEvent { Motion{dev,dx,dy}, Abs{dev,x,y,range}, Button{dev,n,down}, Added(dev), Removed(dev) }
```

A pure per-device state (no I/O, unit-testable) turns events into `GunState`.
Relative devices accumulate into a clamped crosshair in view fractions with a
sensitivity setting; absolute ones map through the existing `to_view_fraction`.
`Mouse` in `cabinet.rs` becomes one entry per gun, and `Who` gains `Gun(GunId)`
so a seat can be held by a gun the way a pad holds it.

### Enumeration and stable assignment

- Key: Windows `persistent_identifier()` / raw-input device path; Linux the
  `by-id` name plus `physical_path()`; macOS vendor, product and location ID.
  Saved as `(name, vid:pid, path)`.
- **Assignment by trigger pull**: the Players screen offers "pull a gun's
  trigger" for a seat, as pads claim seats now. Names are shown, not relied on.
  The mapping `GunKey -> seat` is stored beside the pad seat memory
  (`Vec<(PadKey, usize)>`), global rather than per game.
- Identical guns with identical paths (for instance two guns left on the same
  ID) cannot be told apart; the UI should say "give each gun its own ID in its
  own tool" [inf, from section 4].
- Unassigned devices are ignored while a gun seat exists. The system mouse stays
  gun 1 by default, so nothing changes for existing users.

### Absolute versus relative, and calibration

- Relative: the crosshair starts at the centre; a sensitivity setting; a
  recentre button.
- Absolute (Windows raw: 0..65535 over the primary monitor or the virtual
  desktop [S11]; evdev: the axis min/max from `get_absinfo`): map to desktop
  pixels, then window client position, then `to_view_fraction`, so bezels,
  aspect and wide windows stay correct. A gun that moves the OS cursor is then
  the mouse path with a device id attached.
- On the winit route the device kind is **not** known (section 1), so the
  settings entry per device has a manual "absolute / relative" choice, with
  auto-detect as a hint (values over a few hundred, or a stream that never goes
  negative, point to absolute) [inf]. With our own raw-input window the flags
  tell us exactly.
- The game's GUN SETTING calibration still applies to board values. A
  reModel-side two-point calibration is only needed for guns that report their
  own range rather than the window (joystick mode). Skip in a first version.

### The offscreen trigger

The game reads a shot off the picture as `at: None` with the trigger = reload.

1. An absolute gun aimed outside the picture gives `at: None` through
   `to_view_fraction`, as the mouse does now.
2. A relative gun's crosshair is clamped to the picture. The second button is
   reload, plus an option "pushing past the edge counts as offscreen".
3. The guns' own offscreen behaviour is documented for two of them: AimTrak
   sends a different button (default Mouse Right) when off screen [S3];
   GUN4IR has "Offscreen shot: Disabled / Lower left corner / Reload button"
   [S4]. Mapping that button to reload covers both. What Sinden, Blamcon and
   Retro Shooter send is unconfirmed [unc].

### Fit with the controls code and settings UI

- `cabinet.rs` already takes a `Mouse` in `Frame`: make it per gun and let the
  gun loop prefer `Who::Gun(id)` seats before the keyboard rule. The older
  single-seat path in `main.rs` can then call the same code.
- `seats.rs`: `Who<I>` gets `Gun`, remembered by `GunKey`.
- Players screen: a "Light guns" list (name, kind, assigned seat, "pull trigger
  to assign", sensitivity, forget). Gun buttons are not rebindable at first
  (first button trigger, second reload).
- The plain mouse keeps the system crosshair cursor. Assigned guns get a
  crosshair drawn over the game like the pad's (`stick_crosshair`), since the OS
  has one cursor.
- Settings: a `[guns]` table of key to seat, sensitivity, kind override,
  offscreen options. Off until a gun is assigned.
- Scripts and recordings are unaffected (`gun1=` names).

## Testing without hardware

- The pure part (events to `GunState`, assignment memory, calibration math,
  edge offscreen) is unit-testable with fake event lists.
- **Two ordinary USB mice** exercise the whole path. On Windows via winit
  events, two mice give distinct `DeviceId`s [src, section 1] and
  `persistent_identifier()` paths; a touch digitiser or pen tablet is an
  absolute device that does not need a light gun [inf]. On Linux the evdev
  backend needs the `input` group (section 3); this machine cannot read its two
  mice without it [run]. A `--watch` dump (device id, path, kind, raw values,
  buttons) lets testers paste output.
- A local `uinput` test (virtual relative and absolute devices) may work here
  because `/dev/uinput` has a user ACL [run: ACL seen], but the resulting event
  node's permissions were not tested [unc]. Not suitable for `make check`.
- Wayland and macOS: the winit route gives nothing there (section 1), so those
  need the evdev and IOKit backends before any test.
- What testers with real guns can help with: the `--watch` output with the gun
  on screen, off screen and with every button; whether the mouse interface is
  absolute (the question no manual we reached answers); the device path with
  two guns, and whether two units with different IDs show different paths;
  whether the OS cursor moves; and which button the gun sends for an off-screen
  shot.

## Effort, order and recommendation

The facts change the plan: winit already gives per-device ids, a stable device
path and hotplug on Windows, and passes absolute coordinates through (unflagged).
That makes a Windows first step far cheaper than the first version of this note
assumed (own Raw Input window).

| Step | Platform | Effort |
|---|---|---|
| 1. `guns.rs` core: events, relative/absolute state, seat memory, tests; fold the two mouse paths into one | all | medium |
| 2. Windows via winit `DeviceEvent`s plus `persistent_identifier()`, with the `--watch` dump and a per-device absolute/relative setting | Windows | small (no unsafe code, no new dependency) |
| 3. Players screen: list, trigger-pull assignment, sensitivity | all | medium |
| 4. Own Raw Input window (new `windows-sys` features) only if testers show we need the flags: exact absolute detection, virtual-desktop mapping, no zero-skip. It replaces winit's mouse registration (S16) | Windows | medium |
| 5. Linux evdev backend, `input` group or udev note in docs; the only Wayland route | Linux | small to medium |
| 6. macOS IOKit HID | macOS | large, low demand; last, only if asked |

Recommended order: 1, 2 (ship the `--watch` dump to Windows testers early),
3, then 4 and 5 as the test results demand. The earlier recommendation of own
Raw Input first is withdrawn; own Raw Input becomes the fallback. winit's
absolute passthrough is read from source, not run, so step 2 must start with a
test on real Windows before anything depends on it.

## Sources

- S1 winit 0.30.13 source, `~/.cargo/registry/src/*/winit-0.30.13/src/` (version
  from `Cargo.lock`): files and lines cited inline.
- S2 windows-sys 0.52.0 and 0.61.2 source in the same registry.
- S3 Ultimarc, *AimTrak Setup Guide* (PDF), https://ultimarc.com/AimTrak%20Setup%20Guide.pdf
  (read in full text; sections "Change Device ID Tab", the PC-sees-a-mouse
  paragraph, troubleshooting).
- S4 JB, *GUN4IR User Guide v1.2* (a third-party copy of the manufacturer's
  PDF, read through a summarising fetch, not the PDF itself; not linked).
- S5 GUN4IR project README, https://github.com/gobozgz/GUN4IR ("standard HID
  mouse, gamepad and bluetooth").
- S6 Sinden wiki pages (PCSX2, Duckstation, Visual Setup Guide),
  https://www.sindenwiki.org/wiki/PCSX2 and related: **only reached as search
  summaries**; the site returned HTTP 403 to the fetch tool.
- S7 Sinden official pages, https://www.sindenlightgun.com/support/ and
  /drivers/: no mode information.
- S8 Blamcon, https://www.blamcon.com/ (front page text).
- S9 Retro Shooter, product page https://retroshooter.com/?p=22789 and manual
  https://retroshooter.com/wp-content/uploads/2025/01/Retro-Shooter-User-Manual-2025.pdf:
  **search summary only**, the PDF exceeded the fetch size limit.
- S10 Microsoft, RAWINPUTDEVICE,
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice
- S11 Microsoft, RAWMOUSE,
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawmouse
- S12 Microsoft, GetRawInputDeviceInfoW,
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getrawinputdeviceinfow
- S13 Microsoft, WM_INPUT_DEVICE_CHANGE,
  https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-input-device-change
- S14 Wayland protocol specification (wl_seat, wl_pointer),
  https://wayland.freedesktop.org/docs/html/apa.html (first 100,000 of about
  139,000 characters read).
- S15 Microsoft, Using Raw Input,
  https://learn.microsoft.com/en-us/windows/win32/inputdev/using-raw-input
- S16 Microsoft, RegisterRawInputDevices,
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerrawinputdevices
- S17 docs.rs, evdev 0.13.2, https://docs.rs/evdev/0.13.2/evdev/ and
  https://docs.rs/evdev/0.13.2/evdev/struct.Device.html
- S18 crates.io API, https://crates.io/api/v1/crates/evdev (versions, dates,
  downloads).
- Local observations: `/proc/bus/input/devices`, `/dev/input/by-id`, `ls -l`,
  `getfacl`, `id`, `/usr/lib/udev/rules.d/70-uaccess.rules:61`, all on this
  machine on 2026-12-10.
