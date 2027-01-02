# The native player

`make play` (or `make play RECOMP=1` with recompiled code from `make recomp`)
builds and runs `remodel-play`: the game in a window, rendered on the GPU
(`docs/gpu.md`), with both sound boards running live. `remodel-play --help`
lists its options.

With no game given (`make play`, or `remodel-play` alone) it opens the
launcher (below); `--game ID` (`make play GAME=ID`) starts that game
straight away; `--players N` (`make play GAME=srallyc PLAYERS=2`) starts it
as linked machines on one split screen ("Link play (same screen)", below); `--host` and `--join HOST:PORT` start it as one machine of a linked game whose others are on other machines ("Network link play", below).

## Common questions

Short answers; each links to the full description further down.

### The picture is too bright, or too dark

Some games build their colours over a floor of grey that an arcade
monitor was set up to show as black. reModel now takes that floor off by
default where the game's own colour tables show one (Virtua Fighter 2 and
Fighting Vipers, and the original Model 2 games), so blacks are black;
`--table-black off` shows the colours as they were. For your own screen:
Esc, then the **Picture** page: its **Light** rows adjust the finished
picture for the screen you play on. **Black level** (As the game,
Deeper, Deepest) is for screens that show the game's black as grey; **Gamma**
above 1.00 darkens the mid-tones; **Brightness** scales the whole
picture. They are in Settings, Picture. Set from the launcher at "Every
game", they apply to every game; set for one game, to that game alone. For one run: `--brightness N`, `--gamma X`,
`--black-level 0|32|64`. Bloom, if it was turned on, also brightens the
picture. Details: ["Screen"](#screen), below.

### The operator (test) menu

Choose **Test menu** (Esc menu > Game settings > Cabinet), press **Select + X** twice on a
pad, or press **F2** (the cabinet's Test switch) in the attract screens.
A bar along the bottom says how to move in it: on a pad d-pad down is
Next, A is Choose and B is Done; on the keyboard F1 (Service) moves and
F2 (Test) selects in most games. What is changed there is kept between
sessions. Details, the games that differ, and what not to change:
["Operator (test) menu"](#operator-test-menu).

### Back to factory settings

**Factory settings** (Esc menu > Game settings > Cabinet; it asks first) puts the game's own settings and records back to how it left the
factory and restarts it. Save slots, controls and reModel's settings are
kept. Details: ["Factory settings"](#factory-settings).

### Gamepad shortcuts (menu, photo mode, quick save)

Hold **Select** (Back, View) and press a second button: Start for the
menu, Y for photo mode, RB to quick save, LB to quick load, X (twice) for
the operator menu. Select tapped alone is still the coin. The full table:
["Gamepad shortcuts"](#gamepad-shortcuts).

<a id="reporting-a-problem"></a>
### Reporting a problem (a hang, a crash)

**Help > Report a problem** in the Esc menu (in a game), or **Settings >
System > Report a problem** (in the launcher or a game), gathers what a
report needs into one zip and opens a pre-filled bug report. Three steps:

1. **What went wrong**: Crash or freeze, Slow or stuttering, Picture,
   Sound, Controls or input, Something else; choosing one goes on. The choice
   fills in "What kind of problem" on GitHub and decides which optional files
   start in (crash or freeze: the dumps; slow: the last perf log; picture: a
   picture of the game's frame; controls: the controller check, which it runs
   first).
2. **What goes in the report**: a row for each file; A leaves an optional one
   out or puts it back. `play.log` and `system.txt` are always in, and files
   that do not exist on this machine say "None". **Read it all** shows the
   exact text that goes into the zip, file by file (Close comes back).
3. **Report saved**: `<data>/reports/report-GAME-YYYYMMDD-HHMMSS.zip`
   (`report-launcher-...` from the launcher). **Open GitHub issue** opens
   the browser on the bug form with `version`, `kind`, `game`, `os`,
   `hardware` and `started` filled in (short fields only, under 6 KB; the
   logs are never in the address); **Show the file** opens the reports
   folder; **Copy summary** puts `system.txt` on the clipboard; **Show the
   web address** is for a machine with no browser (a TV, Steam Deck's game
   mode): the player says so itself if no browser opens. There is no QR
   code: a QR encoder would be a new dependency for little gain. On GitHub
   write what happened and drag the zip into Logs.

**What is collected, where it goes.** Nothing is uploaded or sent: the
player writes the zip into the data folder and opens the browser, and the
person files the report and attaches the file. In the zip:

| File | What it is |
|---|---|
| `play.log`, `play.prev.log` | the last two sessions' logs (the last 3 MB of each) |
| `crash.dmp`, `hang.dmp` | Windows only, if present; binary and **not redacted**: a dump holds memory, paths and the user name |
| `settings.txt` | the game's settings in use, those it has of its own marked (with a game only) |
| `eeprom.bin`, `sram.bin` (every game's backup SRAM: records where a game keeps them there, and for some games their settings) and `io-settings.bin` if the game keeps one | the game's own settings, from its folder in the data folder (with a game only, if it has saved any): the test menu's difficulty, credits and link type, and the high scores. Binary, not redacted (no paths in them), and **never in to begin with** |
| `frame.png` | the game's own frame (640x480, no menu or bezel) as it was when the report was opened; ticked for Picture, optional otherwise (with a game running only) |
| `pacing.txt` | how this session paced, without `--perf-log`: how long it has run and how much of that paused, frames emulated, the time between redraws and the host's emulation time per frame (median, p95, p99, worst, from fixed quarter-millisecond buckets, so nothing grows), frames emulated slower than the game's frame period, redraws over 25 and 50 ms, audio underruns; then how many redraws came late and why, the twelve worst and the twelve slowest frames to emulate ("Late redraws in a report", below) (with a game only) |
| `perf.log` | this run's `--perf-log` file, else the newest `GAME-YYYYMMDD-HHMMSS.log` of the report's game in `<data>/perf/` (with a game only; no other game's log) |
| `controllers.txt` | the controller check's summary, if it was run |
| `system.txt` | reModel version, game, the game's ROMs (the set and its parent, then each chip: its SHA-1 and CRC-32 (what ROM catalogues list a dump by), the file or `zip:member` it was read from, and whether it is the known-good dump, found under another name by its content, or a different dump used anyway; filled in once the game has been started in this run, also written to `play.log` as a `roms` line), OS and version (Windows 10 or 11 and build, macOS version, the Linux distribution and kernel; session type and desktop on Linux), CPU model, threads and cores, RAM, graphics card (name, backend, device type, driver name and version string, PCI ids), present mode, displays (name, size, refresh, scale, position), window (size, fullscreen), audio device (rate, channels, buffer), controllers (name, GUID, USB ids, how the system names it, mapping), the cheats on now and any that were on earlier in the session (by name), and the save states loaded this session (a slot, the quick save, or Continue; none means the game ran from power-on), how it was started (RecompLauncher, Steam, AppImage, portable, Flatpak, `--game`; a terminal or another front end cannot be told from the inside), data folder kind and path, the `WGPU_*` variables |

Over a Model 3 set (its menu has Help > Report a problem too, since
2026-12-17) the pages, kinds, steps and zip are the same, with the set's
own: `settings.txt` is the set's settings; its own settings file is
`vf3a.kept` (`model3/SET/SET.kept`: the EEPROM, the backup memory and
the clock), never ticked to begin with; `frame.png` is the picture as the
window shows it without the menu or the screen filter; `pacing.txt` is the run
so far as the end of a run prints it (the frames run and the board
model's time, the pictures asked for and listed, the sound and its
underruns, the pacing, the presents, the acquires, the pictures' lateness;
`m3/report.rs`), then its late redraws; `perf.log` is the set's last
`--perf-log` run, as a Model 2 game's. `system.txt`'s ROMs are the set's chips as read, each with
its SHA-1, CRC-32 and `zip:member`, and whether it is the listed dump (the
Model 3 lists have each chip's CRC-32 and size, of the dumps the sets were
made from, and no SHA-1), found by content under another name, or not the
listed dump; worked out on a thread of their own when the set starts
(each chip is read again for its SHA-1). Its States line has the save
states loaded (a slot, the quick save, or Continue's `resume.save`), its
Cheats line which of the set's cheats are on and were on this session
(as a Model 2 game's), and its Settings line
the levels and the speed.

Every text file has the home folder and the user name replaced with `~`
before it is written (Read it all shows the result and how many places changed;
a user name under three letters is left to the path rule). The computer's
name is never read, and of the ROM folder only the chips the game loaded
are named (nothing else in it is listed); the ROM folder's path is
in the logs and goes through the same replacement. Not detectable, and
said so in `system.txt`: a terminal start, another front end, Quiver
Launcher; what Steam Input does is a guess from a device's name.

In network link play the other players' names (by default their login
names) never reach `play.log`, `perf.log` or `net.txt`: the session-start line
counts the players and says which one this machine is, and every other
line that would name one (verdict, delay, left, dropped, ended) writes
P1 to P8 instead. The lobby, the badge and the toasts still show names.

**The controller check** (from the report when the kind is Controls, or
Controls settings > Controller check) counts what the devices deliver
while the game stays paused: per button of the game, presses, presses held
a game frame (17 ms) or more, and presses *too short*, which ended within
one frame and so may fall between two reads of the inputs and never reach
the game. Per device (pad, keyboard) it counts events and events per
second (average and peak), and in **Raw events** lists every button and
axis it saw with its code and name, press length range and axis range. It
warns when two devices deliver the same press within 5 ms (a Steam Input
virtual pad beside the real pad) or a key and a pad button arrive together
(a pad sending keys), and when a device is named Steam. Every key and
button counts while it is open; Esc or B leaves. **Add to report** puts
`controllers.txt` in the report.

The **Raw events** view (and `controllers.txt`) ends with a raw table for
every connected device, whether it sent anything or not: name, USB id,
uuid, and where gilrs got its mapping (an SDL mapping, the driver's default,
or none). Then one line per element, axes first (an element is listed once
it has sent an event: the library holds no list of a device's elements
before that, so move and press everything): the
native code as the system numbers it (decimal and hex; on Windows
`kind << 16 | index` with kind 0 a button, 1 an axis, 2 half a hat; on Linux
the evdev type and code), what gilrs called it (`Unknown` when it has no
standard name), the range of values seen (axes -1..1, buttons 0..1), the
value now and the number of changes. (The settings pages show a button by number: on
Linux the codes 288 to 303 are Button 1 to 16, and 704 on continues at 17, unconfirmed on a
real wheel. Files such as `devices.txt` keep the codes.) An element the system reports as an
axis but gilrs delivered as a button (a wheel's pedal arriving as
`LeftTrigger2`) is marked as such. This is what a wheel or other
non-standard device sends, before any binding for it exists ("[Wheels,
pedals and other devices](#wheels)" has how they are bound).

**`--joy-dump [SECS]`** (`make joy-dump JOY_SECS=N`) is the same without the
player: it opens no game and no window, lists the devices and prints every
raw event (time, device, native code, gilrs name, value) for SECS seconds
(default 20, up to 3600), then the raw table. (On Linux, not the devices with
fewer than two axes or no button, which the player itself reads.) It takes no other arguments.
Small movements are not filtered out, and its `os = ` line says which
system's numbers these are. `--joy-replay FILE` (`make joy-replay DUMP=FILE
GAME=ID`) starts the player with the dump's devices as if they were
connected, sending what they sent, from the player's start. A dump from
before 0.23 has no `os = ` line: add `os = windows` (or `linux`, `macos`)
above its device lines. Two devices of one name can't be told apart in a
dump: the first gets the events of both. Nothing about controllers is saved in
such a run.
Move and press everything on the device, steering to both ends, each pedal
fully, every button, and attach the output to an issue.

**`--gun-dump [SECS]`** (`make gun-dump GUN_SECS=N`) is for light guns that
work as a mouse ([#22](https://github.com/asdfgasfhsn/reModel/issues/22)).
Playing with several guns is not possible yet; this shows what real ones
send. It opens a full-screen window and asks for a few shots with each gun:
at a mark in the middle and near each corner, one beside the screen, then
every other button. Enter skips a step. It ends with Esc, with Ctrl-C in the
terminal, or after SECS seconds (default 180), and writes `gun-dump.txt` in
the player's data folder, over the one before, and says where that is.

On Windows:

1. Plug in the guns. In the Explorer, open the folder with
   `remodel-play.exe`, click the address bar, type `powershell` and press
   Enter.
2. Type `.\remodel-play.exe --gun-dump` and press Enter. Do what the window
   asks, for each gun in turn, then press Esc.
3. Type `%APPDATA%\remodel` in the Explorer's address bar (in portable mode
   it is the `data` folder beside the player). The file is `gun-dump.txt`.
4. **Read it before you post it**, then attach it to the issue, with the
   guns' model, firmware and mode.

What is in it: the system, the window's size, each device that sent
something, its movements and buttons, and where the cursor was at each shot.
A device is "device 1", "device 2", with its connection and its model's
numbers (`VID`, `PID`, `MI`, `Col`). Its Windows path is not written, since
that can identify the device and may hold its Bluetooth address. The file
says only whether two devices of a run had the same path: to show whether a
gun keeps its path, unplug it during the "every other button" step, plug it
in again and move it. Keys are named in that step only, since some guns send
them, and only counted in the others: type nothing private there.

Windows and X11 tell one device from another; Wayland and macOS give all
pointers as one. A gun that works as a gamepad is for `--joy-dump`.
(`--gun-dump SECS --shot FILE` saves its first picture with a mark as a PNG,
drawn apart from the window, to check the drawing.)

By hand, attach `play.log` and `play.prev.log` (the session before), from the
player's data folder: `%APPDATA%\remodel` on Windows (paste it into the
Explorer address bar), `~/Library/Application Support/remodel` on macOS,
`~/.local/share/remodel` (or `$XDG_DATA_HOME/remodel`) on Linux. Beside
`portable.txt` it is the `data/` folder next to the player; started by
RecompLauncher it is the folder the launcher gave (`RECOMPLAUNCHER_DATA`);
the first line of the log says which. Open the report with the [bug
template](https://github.com/asdfgasfhsn/reModel/issues/new?template=bug.yml).
A front end's own log (RecompLauncher's, Steam's) holds only what the
player printed to it, and stops when the player stops answering; `play.log`
has all of it, and a frozen player writes `hang` lines there saying which
thread stopped and where. A log with no `exit` line at the end is a
session that crashed or was killed; its last `starting` line names the
startup step it died in (controllers, game, audio, window, graphics
instance, surface, adapter, device, surface setup, renderer), and on
Windows a hard crash (an access violation, say in a graphics driver)
leaves a `crash` line with the exception code, address, module and a
backtrace, and `crash.dmp` beside the log (attach it too). `starting`
lines go straight to the file, so they can sit a few lines ahead of the
player's own output, which comes through a pipe. If it dies in a `graphics`
step, see ["A crash while starting the graphics"](#startup-crash). Details: ["Files"](#files).

<a id="startup-crash"></a>
### A crash while starting the graphics

A graphics driver that crashes the whole player while it starts (issue #26:
an access violation in an Intel Vulkan driver on Windows) can't be caught
from inside, so the player works around it in two ways.

**Within one start.** When no API is known to work on this machine (a first
start, a start that died in a graphics step, or on Linux a change in the
PCI ids of the graphics hardware), the player probes the APIs before the
real start: DX12, Vulkan, GL on Windows, Vulkan then GL on Linux (macOS has
Metal only and is never probed). Each probe is the player's own executable
run as `remodel-play --gpu-probe API` (a hidden flag): it creates the
instance, an adapter and the device with nothing on screen and exits, so a
driver that crashes kills only the probe. The log says what each one did and
the first that passes is used:

    gpu           no graphics API is known to work on this machine yet: probing Vulkan, OpenGL in a child process each
    gpu           Vulkan: probe failed, crashed (killed by signal 6); trying OpenGL
    gpu           OpenGL: probe OK in 180 ms, NAME (DeviceType), driver "..." ...
    gpu           probing took 420 ms

On Windows a crashed probe reads `crashed (exit code 0xC0000005)`; a probe
that takes more than 10 seconds is killed and logged as timed out; that is
a slow machine (say, a virus scanner on every child), not a crash, so the API
stays a candidate, and nothing is recorded as known-good that start. The API that
passes is recorded in `gpu-start.txt` (`known`, with the GPU and driver) once
the first picture is on screen, and later starts use it without probing.

Failures that are errors and not crashes are handled in the same process:
an API with no adapter for the window, a surface it can't present to, or a
refused device is logged and the next API is tried, for example

    gpu           Vulkan: no adapter for this window (...); trying OpenGL

and when none works the start stops with a line listing every attempt. An
API that crashed a probe is tried last in the process; when every probe
crashed, all are tried anyway, since the list is never empty.

**On the next start.** Before the graphics steps the player writes
`gpu-start.txt` in the data folder (the one RecompLauncher gave, with
`RECOMPLAUNCHER_DATA`) saying which API it is trying, and marks it done when
the first picture has been presented. If the file still says `starting` at
the next launch, that start died in the driver (say, after a probe passed
but the real setup crashed); when the API was chosen automatically the
player logs

    gpu           the last start died in the graphics driver on Vulkan; trying OpenGL (set gpu_backend in play-settings.txt or --gpu-backend to choose)

and probes and tries the APIs that have not died. The API that gets a
picture on screen is saved as `gpu_backend` in `play-settings.txt`. If every
API died, the player goes back to the automatic choice, says so, and does
not try again until a start works. A crash or quit after the first picture
never triggers this, and neither does a clean exit before the first
picture (the window closed during a slow start, a `--seconds` or `--frames`
run that ended early): the marker is cleared on quitting.

When a fallback saves `gpu_backend`, `gpu-start.txt` also gets `saved = API`,
so that setting is not mistaken for one chosen by hand: if a start with it
dies, the player falls back again. A `gpu_backend` line that differs from
`saved`, or with no `saved` line, is the player's own word and is never
changed.

To choose by hand, put `gpu_backend = dx12`, `vulkan`, `gl` or `metal` in
`play-settings.txt` (`auto`, or no line, is the default), or start with
`--gpu-backend` or the `WGPU_BACKEND` variable, which come first and are
never changed by the fallback: neither is probed, and with the flag or the
variable no other API is tried. This is for a front end that can't pass
arguments (RecompLauncher). A start killed by hand during the graphics
steps looks the same as a crash and moves to the next API once; delete
`gpu-start.txt` to undo it and to probe again. There is no setting for it in
the menus yet. Report a problem's `system.txt` has a "Graphics start"
section: this start's attempts, `gpu-start.txt` before and after, the
known-good record and where `gpu_backend` came from.

For testing without a real crash, `REMODEL_TEST_CRASH_AT="graphics device:vulkan"`
aborts the player at that step on that API (steps: `graphics instance`,
`graphics surface`, `graphics adapter`, `graphics device`, and in a probe
`probe instance`, `probe adapter`, `probe device`; without `:API`, on any),
and `REMODEL_TEST_NO_ADAPTER=vulkan` makes the player's own start (not the
probe) find no adapter on that API.

### The Music slider does nothing

Only Top Skater and Sega Touring Car Championship have a separate music
board, so only they have both **Effects** and **Music** on the Sound
page. Every other game plays its music on the same sound chip as its
effects, and there is one level for both, **Volume**: the board mixes
them itself, so the player can't turn one down without the other.
Details: the menu's **Sound** page, under ["The menu"](#the-menu).

### One game from a shortcut, a front end or Steam

`remodel-play --game ID` (the ID is the set name: `daytona`, `srallyc`,
`vf2`, ...). To quit, choose **Quit** (the Esc menu's last row), or let
Steam's Exit game or a front end stop it: either way its records and settings
are kept. Steam Deck: [steam-deck.md](steam-deck.md). Details: ["One
game from a shortcut"](#one-game-from-a-shortcut), below.

### Everything in one folder (portable)

An empty `portable.txt` beside the player (beside `remodel-play.exe`, the
`.AppImage` file, or `reModel.app`) keeps settings, saves, ROMs, photos
and logs in a `data/` folder beside it. Details: ["Portable
mode"](#portable-mode).

## The player

<a id="one-game-from-a-shortcut"></a>
**One game from a shortcut.** A release download is the same player
without `make`: `remodel-play --game daytona` (the AppImage, the Windows
`remodel-play.exe` and macOS's `open -a reModel --args --game daytona` take
the same options). The ID is the set name, as in the README's games table.
A desktop shortcut, front-end entry or Steam Deck entry for one game is that
command, with `--fullscreen` and `--no-splash` if wanted and `--rom DIR` when
the ROM folder isn't the default one. On a Steam Deck the AppImage is added
as a non-Steam game, once per game, with the options as its Launch Options:
[steam-deck.md](steam-deck.md) has the steps.

**A game by its file.** `remodel-play roms/daytona.zip` starts that game: a
set's zip, 7z or folder, by its short name (either case; a version's too, as
`sfight.zip`). This is how many front ends start a game, and on Windows a zip
can be dropped on `remodel-play.exe`. The folder the file is in is the ROM
folder for that run only, so a set that needs its parent's chips finds them
there; the one in Settings stays. It goes without `--game` and `--rom`; other
options can go before or after it. A name that is no game's is refused.

**Stopped by a signal.** SIGTERM, SIGINT (Ctrl-C) and SIGHUP, and on
Windows Ctrl-C or the console closing, quit the player as Quit reModel
does: the game's EEPROM and its resume state are written, the settings
saved, and the log says `stop signal: quitting`. That is how Steam's Exit
game, a front-end or a terminal stops it. A second signal ends the process
at once. Caught with the `ctrlc` crate.

At startup the reModel logo shows for 1.5 s, then fades out
over 0.5 s over the launcher (or the game booting underneath). Any
key, click or gamepad button skips it; `--no-splash` leaves it out. The
logo (`assets/reModel-logo-1086.png`, half the size of the original) is
built into the binary and decoded with `remodel-png`. A new install
starts full screen (borderless); **F11** leaves it, as does Settings, Display,
Full screen, and the first start says so in the launcher's header, after the
[first look](#first-look).
`--windowed` starts in a window and `--fullscreen` full screen, each
remembered as `--rom` is; an existing settings file keeps what it says. A run
nobody sits at (`--shot`, `--frames`, `--seconds`, a replay) on a new data
folder stays in its window. `--interp` runs the
i960 on the interpreter in a build with recompiled code. `--no-idle-skip`
runs the games' idle loops instruction by instruction instead of
fast-forwarding through them (`docs/idle-skip.md`): the game is the same
either way, only slower.

### First look

A new install is told what reModel adds to the games, and asked three or four things, on
its way into the launcher, once, after the games are found: **which picture** (Clean, or Arcade monitor, which is the
Arcade CRT screen filter), **whether it wants a bezel** (On or Off) and
**which screen shape** (4:3, 16:9 or Fill the screen). On a display faster than
60 Hz it is also asked **whether that is a G-Sync or FreeSync one** (Not sure,
No or Yes): Yes turns Variable refresh on. One of your games runs
behind the questions at the window's size and changes as you choose: Top
Skater, Virtua Fighter 2, Daytona USA or Sega Rally if you have one, else the
first game found; **Other game** (Y, or T) shows it on another of yours. The shape question is left out where all three shapes would
draw the same picture in this window with that bezel choice.

Left and right choose, A or Enter takes the choice and goes on, B or Esc goes
back a step; on the welcome and the first step it skips the lot. LB and RB (Tab
and Shift+Tab, or a click on a step's name) go straight to a step. With a mouse, click a choice
to see it, then **Next** or **Done**. Nothing is saved until the end, and
skipping changes no setting. The choices are the ordinary settings for every
game (`shader`, `bezel`, `wide`), changed later in Settings, Picture, and
`vrr`, in Settings, Display.

It starts on Clean, On and Fill the screen. A run that starts a game directly
(`--game`, a ROM file, a RecompLauncher tile) never stops to ask: on a new
install it shows one notice saying where these are changed, and the launcher
asks the next time you start in it. A run nobody sits at (`--shot`,
`--frames`, `--seconds`, a replay) does neither. An install from before this
version is never asked.

**Geometrizer.** The geometrizer runs on the native implementation
(`docs/hw/geometrizer-2b.md` for Model 2B, `docs/hw/geometrizer-2c.md`
for 2C) instead of the game's uploaded program on its chip (the 2B SHARC,
the 2C TGP), where it implements that program (every 2B and 2C game so
far); the stream it draws is the same, word for word, and it takes under
a tenth of the interpreted chip's time (a quarter of the recompiled SHARC's,
a twentieth of the recompiled TGP's), so 2B games race at full speed
without recompiled code. The Geometrizer setting (or `--geo chip`, also
`sharc` or `tgp`, for one run) runs the game's own program instead; it
applies when the game starts. The `remodel` CLI keeps the chip
as its default, since its oracles (`lockstep`, `geo-check`) test that
program.

**Anti-aliasing and the depth buffer** (settings, below; `--aa off|4|8`
and `--depth on|off` for one run; both off by default, the original
look). Anti-aliasing multisamples the 3D layer (4x, or 8x where the GPU
has it, else 4x) and blends polygon edges by coverage; the depth buffer
draws polygons by their depth rather than the game's far-to-near order,
so crossing and mis-sorted ones come out right, keeping the game's order
for what depth can't settle (skies, shadows, translucent layers, large
floors). Neither changes what the game computes: state hashes are the
same. Costs 0.5-1 and 1.5-3 ms a frame at 1080p on the development GPU
(`docs/gpu.md`); what the depth buffer does is in `docs/enhancements.md`.

**Bloom** (setting `bloom`, below; `--bloom off|N` for one run, N a strength
from 1 to 100 percent; off by default). The bright parts of the 3D layer
glow: blurred through a chain of halvings and added back over the picture
before the HUD, so text and the HUD stay sharp and the tile layers don't
feed it. Works with anti-aliasing, temporal anti-aliasing and upscaling,
needs the same 16-bit float targets as temporal (a GPU without them has no
row), GPU only. The menu offers Off, Light (25), Medium (50) and Strong
(100). It is not part of any preset: it is taste, not fidelity. Costs about
0.25 ms a frame at 1080p and 0.7 ms at 4K (`docs/enhancements.md`, "Bloom").
There is no fog setting: the games send no fog to smooth (same place,
"Fog").

<a id="screen"></a>
**Screen** (settings `brightness`, `gamma` and `black_level`; `--brightness N`,
`--gamma X` and `--black-level 0|32|64` for one run; all off by default). The
Light rows of Settings, Picture adjust the finished picture, 3D, 2D layers and HUD,
for the screen you play on (issue #3, "too bright"). Brightness, -5 to 5,
multiplies the light by 1 + 0.06 b. Gamma, 0.80 to 1.40 in steps of 0.05, is
out = in^gamma on 0 to 1: above 1 darkens the mid-tones, and black and
white stay put. Black level (As the game, Deeper = 32, Deepest = 64) takes that
many output levels off the bottom, out = max(0, v - k) * 255 / (255 - k),
for screens that lift black. They apply in that order (black level, gamma,
brightness), then clamp, in the compose pass (`crates/gpu/src/compose.wgsl`,
after the game's own black-level stretch), so they work with a screen filter on
or off and in photos; at the defaults the pass changes nothing and every
pixel is as before. They are the player's, not a style's: they are not part
of any preset and changing them leaves the style as it is, while they layer
like the picture's settings (system default, then the game's own). Under
the rows a strip of 16 grey steps shows the adjustment (computed with
the same formula): turn the black level up until the two darkest steps just
merge. Compare shows the arcade original without the adjustment on its
left side.

"As the game" is the game's own black, as corrected: some games build their
colour tables over a floor that a monitor set up for them shows as black
(the original board's `daytona`, `vcop`, `desert`, and from the tables of
`vf2` and `fvipers` on the 2A and 2B, a floor of about 64 of 255; issue #3,
`docs/hw/model2.md` §6.1, *unconfirmed on hardware*). reModel finds that
floor in the game's own tables (only a clean ramp from one counts) and takes
it off the 3D colours, `max(0, v - floor)`, so their black is black; the 2D
layers have none to take off. Deeper and Deepest then take more off. The
setting `table_black` (`--table-black off` for one run; the browser build
always has it on) draws the tables as they are, as before. The browser build has the same three rows in its settings panel
(`brightness`, `gamma` and `blacklevel` in the URL).

**Side panels** (setting `side_panels`; `--side-panels on|off` for one run; On by
default) is in Behind Enemy Lines' Game settings, under Shape and bezel. That game draws a
gun sight's metal border round its 4:3 picture; in a wide picture the border goes on to both
sides, in place of the scenery that would show beside it. The panels are drawn with the
game's own 2D layer and at its pixel size, so a CRT filter and the brightness settings
treat them as the rest of the picture (`model2::panels`; the art is original,
`assets/panels/README.md`). The HUD stays in the middle, and Auto takes no built-in bezel
for the game. Off, the game is 4:3 whatever **Screen shape** all games have, until its own
Game settings say otherwise. A photo with the HUD left out has no panels either. The
browser build has none.

**Trigger flash** (setting `trigger_flash`; `--trigger-flash on|off` for one
run; On by default) is in the Game settings of Virtua Cop, Virtua Cop 2 and
The House of the Dead, in the Light group of Picture and sound. The Model 3
gun games have no such row, as in reModel they never flash: The Lost World
draws its flash only when its gun board answers, which the board model does
not do, and The Ocean Hunter and L.A. Machineguns aim by dials and have none
(`docs/games/lostwsga.md`, "The trigger flash"). The three Model 2 games show one white
frame on each shot, which the cabinet's light gun needs to see where it
points. Off shows the scene and HUD the game drew under it instead. Only the
picture changes: the game runs the same, so aiming, reloading, replays, save
states and network play are too, and the two sides of a network game can set
it differently. Other white frames (explosions, fades, cards) and red hit
tints stay. Leave it On for a light gun that reads the screen's light. The
browser build has no such setting and always shows the flash.

**Gun border** (setting `gun_border`; off by default) is for a light gun that
finds the screen with a camera looking for a white rectangle with black
outside it, such as a Sinden. It is in the Game settings of the light-gun
games of both boards, in the Light group of Picture and sound, and is set per game. On, the
picture is made smaller and stands, with square corners, inside an unbroken
white border. Outside the border is black: at least 3% of the window's height
on every side. There is no bezel, glow, lamps or art while it is on, and a
tube filter draws the picture flat with square corners. **Border width**
(`gun_border_width`, 1 to 5% of the window's height, 2 by default) and
**Border brightness** (`gun_border_light`, 20 to 100%, 100 by default) appear
under it. The mouse, and a gun that shows up as one, aims by the smaller
picture: its corners are the screen's corners, and the border and all outside
it are off the screen (in The Lost World too a shot there reloads). A gun program that takes the border for the edge of the
screen may need calibrating in the game. The Esc menu and notices may cover
the border while they show. `--shot` pictures the window, border included;
photo mode, its photos and the save slots' thumbnails show the picture
without it, and so do the launcher's previews. The browser build has no
border. **Nobody has tried this with a Sinden yet.**

**Render resolution** (setting `render`, below; `--render
screen|75|67|50|board1|board2|...` for one run; `screen` by default).
How many pixels the 3D layer is drawn with before it is scaled up to the
picture, for a mini PC or an older graphics card: `screen` is the
picture's own pixels, 75, 67 and 50 are those shares of its height and
width (two thirds for 67), scaled up smoothly (bilinear), and `board1`,
`board2`, ... are the board's 384 lines times 1 to 9 (the width follows
the picture's aspect: 683 by 384 for a 16:9 screen), scaled up with
square, sharp pixels: each pixel is enlarged by the smallest whole number
that reaches the screen, then scaled down smoothly, so a pixel is flat
across its middle and only a thin edge where it doesn't fit the screen's
grid is soft. A multiple is offered only while it is smaller than the
picture. Only the 3D layer is drawn smaller: the tiles, the HUD, text and
menus stay at the screen's size. Edge smoothing (`aa`) works at the
smaller size. Like brightness it is the player's, whatever the style: a
style leaves it as it is. Picture > Fine tuning > Rendering has it as its
first row, "Render resolution" (the dock's Rendering tab too), listing the
screen's own and its shares ("67%") and then the board's multiples ("Board
×1"), largest first; the focused row's help gives the size on the
picture ("Draws the 3D at 1280×720 ..."). Photos are drawn at their own size, and the launcher's previews at the
board's own lines ("Board ×1"). With temporal anti-aliasing the same row sets the temporal upscaler's size (below),
50% or more; the list leaves out anything smaller.

**Temporal anti-aliasing** (settings `temporal` and `stipple`, below;
`--temporal off|on|taa|75|67|50` and `--stipple blend|keep` for one run; off
and blend by default). Each frame's 3D layer is drawn at a slightly
different sub-pixel offset and blended into the picture so far, moved
along each polygon's motion, at the render resolution (above): the
picture's own size by default, a smaller one is upscaled by the temporal
resolve (50 to 100). Older settings files and flags gave both in one
value: `temporal = taa` or `100` is on at the screen's size, and
`temporal = 67` (or `--temporal 67`) is on at 67%: they are read as
`temporal = on` and `render = 67`, and saved that way. The motion comes from smooth motion's recording, so turning
temporal on turns that recording on (0.05-0.5 ms a game frame, plus one
geometrizer replay: 0.2-0.4 ms on 2C, 1.4-1.8 ms on 2B) whether or not
smooth motion's in-betweens are on; with them on, each in-between is
blended with its own motion. It needs the native geometrizer (with the
chip it is off: the menu leaves its row out), and it replaces
multisampling: `aa` is kept but off while temporal is on (the menu's
anti-aliasing row is left out). A GPU
without 16-bit float render targets (the OpenGL fallback, say) can't, and
says so. The games' checkerboard (screen door) see-through polygons are
drawn as an even 50% blend with `stipple = blend`, which stays steady at
any scale; `keep` keeps the pattern, where the 3D layer has at least 1.5
pixels a game pixel (else it blends anyway). The accumulation starts
again on a camera cut, a save state load, a game start, a resize, a
change of quality settings and a switch between run-ahead's machine and
the game's. While the game is paused the picture is held as it is after
48 redraws (about a second): the offsets would otherwise keep moving its
edges a little. The launcher's previews never use it. Nothing the game
computes changes. How it works and what was measured are in
`docs/enhancements.md`; the browser build doesn't have it.

What to expect. At `taa`, polygon edges are smooth whether the picture
moves or not, a still picture is cleaner than with 4x multisampling,
textures look about as sharp as a supersampled picture (the hard edges of
magnified texels, such as a skater's cut-out shadow, are kept), and it
costs about 1 ms a frame more than off at 1080p (4 at 4K) on the
development GPU. It is not perfect: objects animated without motion data
(waving flags; `vstriker`'s players, whose pose models change) look soft,
nearer the plain picture, a car bouncing with the camera loses some of its
smoothing, and on `vstriker`'s crowd a still picture shimmers slightly.
Fast driving softened distant scenery in earlier tests; not checked since
the fixes to the history's clip and resampling. At 67% and 50% the 3D
layer costs about the same as off, or less, and looks better than simply
enlarging a smaller picture. Thin things (overhead wires, rails, distant
poles) stay whole lines, a little softer than at `taa`, where they used
to break into dotted, speckled lines; at 50% close-set wires still show
some grain. Edges in fast motion look as coarse as the smaller
picture; 50% shows it more. Shadows and other checkerboard
polygons look like smooth see-through with `blend`, not the original
screen door. Something the game flickers on purpose (`topskatr`'s FINISH
sign) flickers the same, not averaged. The first frame after a camera cut,
a load or a resize is the plain picture, sharpening over the next few
frames. On the CPU it adds smooth motion's recording and a replay a game
frame (above), which an interpreted 2B game running ahead may not have to
spare (`sgt24h` with run-ahead 1 fell behind and the player dropped
run-ahead). Prefer 4x multisampling where the original's screen door
matters, with `--geo chip`, or when the CPU has no time to spare.
*Unconfirmed:* tried on one NVIDIA GPU (Vulkan) on a 60 Hz display;
in-betweens with it on were only forced there, not seen on a faster
display.

**Smooth shading** (opt-in; settings `shading`, `shading_fine` and
`shading_balance`, below, and `crease` in the settings file only;
`--shading flat|vertex|pixel`, `--crease auto|N`, `--shading-fine
on|off` and `--shading-balance on|off` for one run; `flat`, `auto`, fine
off and balance on by default; docs/enhancements.md, "Smooth
shading"). The games
light each polygon with one brightness, so curved surfaces show their
facets. `vertex` lights each polygon corner with the game's own lighting
for the mean of the normals of the faces around it that belong to the
same smooth surface, and blends it across the polygon; `pixel` works the
game's lighting out for every pixel, for the normal blended across the
polygon, so highlights (the games that use specular light: `topskatr`,
`srallyc`, `stcc`, `bel`, `lastbrnx`, `fvipers`, `schamp`) sit where the
surface faces them instead of being spread between corners. Faces
meeting at more than the crease angle keep a hard edge (`auto` is the
game's own angle: 40 degrees, 25 for `schamp`; 0 smooths nothing, the
original picture). The normals and lighting come from what the
native geometrizer recorded about each polygon (its side channel, on
whenever shading is); with the chip (`--geo chip`, not turned off by it)
only block facts are known, so `vertex` blends the polygons' own
brightnesses instead and `pixel` is drawn as `vertex` (the menu
says so, and the window title says what was drawn: `shading
pixel` or `shading vertex`). It works with temporal anti-aliasing (its
first frame after a reset is the shaded frame), multisampling, the depth
buffer and texture packs (a pack image's lighting follows the shaded
brightness). A pixel never changes hue, only brightness: where a game's
colour tables turn a colour into another one at other brightnesses
(`topskatr`'s ramp boards, `dynabb97`'s players, `lastbrnx`), the shading
stays within the brightnesses of the polygon's own colour. HUD windows,
shadows and polygons whose corners all keep their own normal are left as
the game drew them, pixel for pixel. Smooth motion's in-betweens are
replayed with their own side channel, frames drawn with the last frame's
polygons when the geometrizer is late use that frame's, and run-ahead's
machine records it too, so every image is shaded at the same level and
shading doesn't alternate between images; a frame drawn again reuses its
shading. The launcher's previews are always flat. Nothing the game
computes changes. On the CPU it costs about 1-2 ms each time a new frame
is drawn (up to 6 ms on busy frames on a loaded machine), and building
the lit polygons 0.1-2 ms more; repeats cost nothing. On the GPU it is
within the noise at 1080p and a little at 4K with `pixel`; with
`flat` (or a crease of 0) none of it runs.

What to expect (from the review pictures): clearly better on
fighters and curved bodies (`lastbrnx`'s and `fvipers`' fighters,
`doa`'s, `topskatr`'s skaters, `stcc`'s cars, `segawski`'s life vest);
little or no change on mostly flat cars and scenery (`sgt24h`, `srallyc`,
roads, buildings; `indy500` lights its cars evenly); worse on art drawn
to be faceted: `schamp`'s Sonic quills and Knuckles' dreadlocks melted
together at 40 degrees, so `schamp` uses 25, which keeps their ridges;
`vstriker`'s small low-poly players look a little rounder, not worse, at
40. Each limb of a fighter is shaded on its own, so joints keep a seam.
Gradients step through the game's 64 brightness levels, so large smooth
surfaces show bands; **Blend brightness levels** (`shading_fine`, the
menu's checkbox under Shading) blends
the two of the game's colours around each lit pixel's brightness
instead, which removes the bands and never leaves the polygon's colour
(only lit pixels; the rest stay the game's; pure black, such as ink
lines, stays black). **Balance brightness** (`shading_balance`, on by
default; the menu's checkbox under Shading) keeps each smooth surface as bright overall as the game drew
it; off, the game's lighting is worked out at the smoothed normals with
no correction, so bumpy surfaces (`skisuprg`'s snow) come out brighter
(on screen a small change). The window title says `unbalanced` when it
is off. *Unconfirmed:* tried on one NVIDIA
GPU (Vulkan) on a 60 Hz display (in-betweens forced, not seen on a
faster display).

**Starting from a scene** (`--game ID --scene NAME`): the game starts as it was kept by
`remodel scene make NAME` (docs/uplift-studio.md, "Scenes"), the state loaded as a save slot is, so a
picture can be checked or a pack edited in motion without playing to it; `scene list` names the scenes
(`out/<set>/scenes/NAME/state.save`; `REMODEL_DATA` moves them). A scene not made is a notice and the game plays
from power-on. With `--frames N` the game stops at frame N counted from power-on, so a scene at frame 3300
and `--frames 3400` is 100 frames on. Not in
network play (save states are off there).

**Texture packs** (settings `pack` and `tex_filter`, below; `--pack on|off`,
`--texture-pack DIR` and `--tex-filter off|mip|2|4|8|16` for one run; both
off by default). With `pack` on, replacement textures from the game's pack
(`docs/texture-packs.md`) are drawn on the GPU in place of the originals: 3D
textures, and tile patterns (HUD, text, 2D backgrounds) at the window's
resolution when the pack has tile images. The
pack is the folder `<data dir>/<set>/texpack/` (`out/<set>/texpack` in a
source tree; `make upscale-textures` makes one), and a clone with none uses
its parent's (checked: `overrevb` with only `overrev/texpack`). `--texture-pack DIR` names one for
every game that run and turns `pack` on; `--pack` alone means on. PNGs are
decoded on background threads from the start and uploaded ahead of
their first draw (a stand-in shows for a texture not ready; docs/texture-packs.md,
"Flicker", with `--pack-log FILE` and `--pack-fixes none|all|surface,hold,preload`
to find and compare what makes replacements flicker). **The pack is watched**: write, replace
or delete a `tex_`, `art_`, `tile_` or map PNG in the folder while the game runs and only that image is
swapped, with no restart: it shows about 0.15 s after the file is written (measured on Top Skater and
`vf2`, 128x128 to 512x256 images), the old image staying until the new one has decoded. A change to
`pack.txt` or the region files opens the pack again, and the console prints `pack reload` for each
swap. The watch (a thread looking at the folder ten times a second) reports a file once it has stayed the
same for a look, so an editor that writes in pieces is not read half way. An image that does not decode
shows the original until a good one is written. Draw only: the game never sees it.
The launcher's previews never use packs. The Esc
menu's line under the checkbox shows the folder, how many images it holds and
how many of the last frame's textured polygons (and tile patterns) were
replaced, or why there is no pack (a missing folder also gives a notice). `tex_filter` filters pack
images only: `off` (as they are), `mip` (mipmaps, no shimmer on distant
ground) or `2`, `4`, `8`, `16` (mipmaps plus anisotropic filtering up to that
many times, for ground at grazing angles); the menu offers only what the GPU
has (3D textures only; tiles are drawn bilinear). Neither changes what the
game computes. Checked on `topskatr` with a scripted run (tiles too:
`--shot` in a race, the HUD drawn from realesrgan-x4plus tiles). *Not verified:* smooth motion's in-betweens and F5/F9 save
slots with a pack, and decode stutter was not measured.

**Material maps** (settings `materials` and `materials_relief`, below;
`--materials on|off` and `--materials-relief off|S` for one run; off, and
relief 2, by default; docs/texture-packs.md, "Trying material maps"). With
`materials` on and a texture pack whose `pack.txt` says format 2 and that
holds normal maps (`make pack-materials` makes them), the maps tilt each
pixel's normal and the game's own lights shade the bumps: grooves in wood
and brick, rougher road. It needs the texture pack on and works with any
`shading` (with `flat` the polygons stay flat but carry the maps' detail;
the player then records the geometrizer's lighting side channel, as
shading does, for the lamps). `materials_relief` is the rule: relief at a
strength (the menu offers 1, 2, 4 and 8; the settings file and
command line 0.1 to 8; such a strength shows in the menu as one more
choice, "custom (1.5)", kept until another is picked), how strongly the bumps' light change scales the
surface's brightness, or `off`, the faithful rule (the map's normal in the
game's own lighting sum: subtler, and nothing where the game lights a
surface to full brightness). The menu's line under the checkbox (and the
window title) says what the last frame did, e.g. `relief 2: maps on 594 of 633
lit textured polygons (74 materials drawn, 194 held, 145 MB; 234 map
files)`, or why they have no effect: no texture pack, a pack without
maps, the chip geometrizer (`--geo chip`: no exact lighting layer, the
picture is as with them off), or no polygon in the frame lit by the exact
layer. The launcher's previews draw without them. Maps share the pack's
GPU memory budget with its images. Nothing the game computes changes.
Checked on `topskatr` (234 generated maps on the ESRGAN pack,
`--frames 3300` shots at 1920x1080): the player's frame with maps on,
relief or faithful, flat or pixel shading, changes exactly the pixels
`gpu-check` changes for the same captured frame (538,345 of 2,073,600 for
relief 2, pixel shading; the two pictures otherwise differ only where the
player draws the pack's tile images); turning them on in the menu gives
the same picture as `--materials` and is saved; with `--geo chip` the
picture is identical to materials off and the title says why; temporal's
plain frame changes the same pixels. *Not verified:* in-betweens on a
display over 60 Hz, run-ahead with maps.

**Smooth motion** (a setting, below; `--smooth on|off` for one run, a
bare `--smooth` meaning on; off by default). On a
display faster than the game's 57.5 Hz, the refreshes between two game
frames show the 3D geometry part way from the frame before to the newest
one, by the time since the newest was first shown, instead of repeating
it: at 120 Hz every other refresh is an in-between at the halfway point,
at 144 Hz they fall where the clock puts them. Each in-between runs the
newest frame's display list again through the native geometrizer with
every object's matrix interpolated (rotation on the arc, scale and
position in a straight line) between its value in the two frames;
`docs/hw/geometrizer.md`, "Smooth motion", has how objects are matched
and when a frame counts as a camera cut and isn't blended. The 2D layers
(HUD, text) stay on the game's frames, and the game itself runs exactly
as without. The cost is one game frame (about 17 ms) of latency, since
what shows is always between the last two frames, and an extra
geometrizer pass per in-between on the main thread: 0.2-0.4 ms for the
2C games tried, 1.4-1.8 ms for the 2B ones (`remodel --smooth`);
the title bar counts the in-betweens and their time. It needs the native
geometrizer: with `--geo chip` it is off. *Unconfirmed* in the player
itself: it builds and the in-betweens it draws are the ones checked with
`make smooth-frames`, but nobody has played with it on a fast display yet.
At 60 Hz (one game frame per refresh) there is nothing to draw between,
and none are drawn below 69 Hz or when the game is behind (paced by the
clock).

**Run-ahead** (a setting, below: off up to the game's useful maximum, 3 at
most; `--run-ahead N` for one run; off by default). A setting above the
game's maximum (one kept from another game, or the command line's) runs
as that maximum, and a game with none runs without it: more frames only
judder and cost a game frame of emulation each. Every game takes some frames from reading
a control to showing what it does: its own input lag, on top of the
display's. Run-ahead hides up to N frames of it: after each game frame a
second machine takes a copy of the game's state and runs N more frames
with the controls as they are, and that machine's last frame is what's
drawn (`model2::runahead`; RetroArch's idea, done here from scratch). The
game itself never runs those frames: its sound, save states, EEPROM and
state hash are exactly as without (`make run-ahead-check`), and nothing
the frames ahead do leaves the second machine (their sound commands are
dropped, its EEPROM and drive board are never read). Turned on in the
middle of a game, the second machine is built in the background (the
picture goes on without run-ahead for a moment), and it is kept while
run-ahead is off, so turning it on again is immediate. How much there is
to hide depends on the game (`make input-lag`, each game's `docs/games/<set>.md`):

| Game | Control | Input lag (frames) | Offered by the menu (`run_ahead_max`) |
|---|---|---|---|
| `topskatr`, `skisuprg`, `segawski`, `waverunr` | curving, swing, lean, handlebar | 0 | none: no row |
| `overrev`, `overrevb` | wheel | 0 | none |
| `vstriker` | stick, shoot | 0 | none |
| `hotd` | trigger | 0 (once 1) | none |
| `schamp` | stick 0, punch 1 | 0 | off or 1 (helps punches, the stick judders) |
| `lastbrnx` | stick 0, punch 1 | 0 | off or 1 (helps punches, the stick judders) |
| `stcc`, `indy500` | wheel | 1 | off or 1 |
| `srallyc` | wheel | 1 | off or 1, if the machine has 2x the game's speed (7 ms a frame interpreted) to spare |
| `doa` | punch, stick | 1 | off or 1 |
| `fvipers` | punch | 1 (8 once, mid-move) | off or 1 |
| `dynabb97` | bat, stick | 1 to 6, by the moment | off or 1 |
| `bel` | trigger | 3 (one measurement) | up to 3 |
| `sgt24h` | wheel | 4 | up to 3 (the most the player offers) |

Input lag here counts the frames after the first one that reads the
control, until the picture first differs from a run without it (`remodel
latency`, which `make input-lag` runs for every game: two machines from
the same frame of a run in play, one with the control held, their
renders compared pixel by pixel). 0 means that first frame already shows
it, which in the player is one frame from input to screen (the display
adds its own). The fighters were measured with no button already under
way; a move in progress can hold a control off for many frames (above,
the "once" values), which no run-ahead hides. Each game's least value is
in its manifest (`Game::input_lag`), and the most the menu offers is
`Game::run_ahead_max`: that lag, at most 3, or 1 for `schamp` and
`lastbrnx`, whose punches lag a frame (the help line says it helps them and
makes the stick judder). A game with nothing to hide (`run_ahead_max` 0)
has no run-ahead row; `--run-ahead N` still takes 0 to 3 for any game but
warns above the game's maximum. The help line says what the row does for
the game, and, when the player switched run-ahead off because the machine
could not keep up (below), that it did.

Once the game has run for a couple of seconds the help line also says how
much run-ahead this computer has time for: the player times the game's own
frames, the main thread's hand-over of each to drawing and the drawing
(without run-ahead, so the figure doesn't change when it is turned on),
and run-ahead N costs about N+1 emulated frames for each one shown, so it
counts how many fit in 85% of the display's frame time beside the
hand-over, with the drawing on its own thread (below, "The frame loop")
fitting in that time by itself (with `--no-overlap`, all of it on one
thread, the drawing is counted in with the frames), up to 3 ("this
computer has time for about 2", or "this computer is
too slow for run-ahead"). A choice above that is warned of ("3 is more
than it can keep up with"; the menu's hint turns amber): it still works,
and is switched off if the game falls behind, by the 3 s rule below, which
stays as the safety net. Before the game has been measured (just started,
or the launcher showing another game) the line says nothing extra. The
figure is an estimate: the first seconds of a game, a heavy scene or the
launcher's own drawing (it measures the preview there) can move it.

A game whose picture changes in the first frame that reads the control
(0 above) has nothing to hide: run-ahead then only shows the game N
frames further on than it is, and whenever a control changes, what's
shown jumps from the guessed future to the real one (a judder of up to N
frames). So run-ahead suits the games with lag above, by at most that
many frames; it stays off unless set, and is a per-game setting like the
others.

The cost is a copy of the game's state per frame shown and N more frames
of emulation, so a machine needs about N + 1 times the speed the game
takes alone (the title bar says what run-ahead takes of the emulate time,
and its copy). The copy moves only the memory either machine wrote since
the last one (`Model2Bus::copy_from`; tile RAM and buffer RAM most
frames, texture RAM when the game uploads) and the chips' state directly,
no save state in between, keeping what the copro and geometrizer cores
have decoded:

| Game | Board | A game frame | Geometrizer wait + copy | Run-ahead 1 | Run-ahead 2 | Save + load instead |
|---|---|---|---|---|---|---|
| `topskatr` | 2C | 6.1 ms | 0.1 + 0.8 ms | 7.4 ms | 13.0 ms | 3.6 + 4.2 ms |
| `skisuprg` | 2C | 6.0 ms | 0.2 + 0.7 ms | 7.4 ms | 12.8 ms | 5.3 + 1.8 ms |
| `stcc` | 2C | 6.5 ms | 0.2 + 0.8 ms | 7.9 ms | 13.9 ms | 3.8 + 1.7 ms |
| `segawski` | 2C | 5.8 ms | 0.2 + 0.8 ms | 7.2 ms | 12.5 ms | 3.6 + 2.2 ms |
| `waverunr` | 2C | 6.8 ms | 0.2 + 0.8 ms | 8.4 ms | 14.3 ms | 4.8 + 2.2 ms |
| `overrev` | 2C | 6.7 ms | 0.2 + 0.7 ms | 8.1 ms | 13.8 ms | 4.9 + 1.8 ms |
| `hotd` | 2C | 6.7 ms | 0.2 + 0.8 ms | 8.4 ms | 13.9 ms | 3.8 + 2.1 ms |
| `bel` | 2C | 5.3 ms | 0.2 + 0.8 ms | 6.7 ms | 11.6 ms | 3.9 + 1.9 ms |
| `overrevb` | 2B | 8.6 ms | 0.8 + 1.2 ms | 12.9 ms | 16.4 ms | 5.0 + 3.0 ms |
| `sgt24h` | 2B | 7.0 ms | 1.0 + 1.3 ms | 11.7 ms | 14.3 ms | 3.7 + 3.1 ms |
| `dynabb97` | 2B | 12.1 ms | 0.3 + 1.2 ms | 15.7 ms | 23.2 ms | 3.5 + 3.5 ms |
| `doa` | 2B | 8.2 ms | 0.9 + 1.2 ms | 12.6 ms | 16.6 ms | 4.3 + 3.7 ms |
| `indy500` | 2B | 6.1 ms | 0.4 + 1.0 ms | 7.8 ms | 14.1 ms | 4.7 + 3.3 ms |
| `fvipers` | 2B | 8.6 ms | 0.7 + 1.1 ms | 10.9 ms | 19.9 ms | 5.4 + 3.0 ms |
| `schamp` | 2B | 9.4 ms | 1.2 + 1.1 ms | 12.1 ms | 22.5 ms | 4.4 + 3.5 ms |
| `vstriker` | 2B | 9.1 ms | 1.0 + 0.9 ms | 11.1 ms | 21.1 ms | 3.1 + 2.9 ms |
| `lastbrnx` | 2B | 10.3 ms | 1.0 + 0.9 ms | 10.5 ms | 21.7 ms | 4.0 + 4.4 ms |
| `srallyc` | 2A | 12.2 ms | 0.2 + 0.6 ms | 12.2 ms | 24.2 ms | 6.7 + 2.9 ms |

Per shown frame, natively, the i960 interpreted and the native
geometrizer (`make run-ahead-check`, 2,071 frames of a coin-start run,
four games at a time on a 16-core desktop; run-ahead 1 with smooth
motion on, 2 without): a game frame as the game runs it alone (the
geometrizer on its thread not counted), the wait for the game's
geometrizer frame and the copy, then everything run-ahead adds to each
frame. A whole save state and load instead of the copy would cost the
last column (16 MB each way). Recompiled builds weren't measured:
run-ahead's frames run the recompiled code too, so they cost what the
game's frames do there, plus the same copy.

With the chip geometrizer (`--geo chip`) the copy also waits for the
game's own geometrizer frame, which otherwise runs alongside the next
frame: about one interpreted SHARC frame on 2B, so run-ahead there
needs the native geometrizer (the default). If the game falls behind
(paced by the clock) for 3 s with run-ahead on, the player turns it off
and says so; setting it again tries again. The second machine takes as
much memory again as the game's machine (50 MB for `topskatr`, 85 MB
for `vstriker`, measured). The launcher's previews never run ahead.

With smooth motion on too, the in-betweens blend the frames that are
*shown*, one run ahead from the last game frame with the next: the
second machine notes the transforms of the last frame of each run only
(`Geometrizer::set_smooth_shown`) and keeps them across copies, and the
game's own machine records none (`docs/hw/geometrizer.md`, "Smooth
motion"). `make run-ahead-check` compares them with a plain run's.

#### Smooth motion on Model 3

A Model 3 set has the same row, setting (`smooth`, per game), help line
and `--smooth [on|off]` as a Model 2 game, and draws in-betweens when a
Model 2 game would: a display over 72 Hz without variable refresh, the
board model keeping up, the menu and photo mode closed. What differs is
what is blended: the scene's placings (each model's 3x3 part and
translation, composed with its view's), matched first by the scene
graph's node that placed them and then by Model 2's rules, where Model 2
replays its geometrizer's display list; the scene is listed again with
them, on the window's thread, each refresh (`docs/hw/model3.md`,
"Smooth motion", has how and what it costs: 0.3-1.8 ms for the list and
2-4 ms for the draw at 2 points a pixel, medians, beside 0.4-0.9 ms of
recording a picture on the lister's thread). With run-ahead the pictures
blended are the ones shown, the frames ahead; a load, a reset, a
run-ahead change or a gap of over 4 frames between pictures blends
nothing. The end's report counts the in-betweens and their lists' time.
*Unconfirmed:* not yet seen on a display over 60 Hz (`make m3-smooth`
checks the in-betweens themselves).

#### Run-ahead on Model 3

A Model 3 set has the same row, setting (`run_ahead`, per game), help
line, `--run-ahead N`, 3 s rule and note as a Model 2 game
(`crates/play/src/m3.rs`, `model3::runahead`): on its board model's
thread, after each frame of the game's own machine (whose sound commands
go to the sound boards as without), a second board model takes a copy and
runs N frames with the controls as they are, and its picture is the one
listed and drawn. The game's state, saves, EEPROM and sound are exactly
as without: `vf3a` to frame 1200 with a quick save at 900 ends on
`7429cf8f52a00752` and `6ebf2216e533bcb9` with run-ahead off, 1 and 2
(hidden runs, `--fast`). What differs from Model 2:

- **The copy** (`Machine::copy_from`, `Bus::copy_from`,
  `pci13::Device::copy_from`): the processor and the timing through
  their state, RAM by 4 KB page written since the last copy (by either
  machine: the bus marks its own writes, and the JIT's stores straight
  to RAM mark a byte a page beside it, `jit::ppc::Plain::dirty`), the
  3D device's memories by page and its texture sheets by row written
  since, the 128 KB backup RAM and the 2D device's 1.2 MB whole, and
  the small devices (SCSI, DMA, EEPROM, the controls, the serial port)
  by their state. The ROMs (program, data, the model words) are shared
  (`Arc`), never copied. With `REMODEL_VERIFY_COPY=1` (and in tests)
  each copy is checked against the save state: the second machine's is
  then the game's own.
- **The JIT**: the second machine has its own, beside the game's
  machine's (`jit::ppc::PpcJit::beside`), and the two share their
  translations: a block's machine code depends only on where it starts
  and its instructions, so it is kept once, by those, and each JIT takes
  the other's translation of the very instructions its own machine has
  there (and translates only what neither has: the second machine, ahead,
  mostly meets new code first, and the game's machine then finds it
  made). Code the second machine wrote that the game's did not (with
  controls it guessed wrong) is never run on the game's machine, nor the
  other way round (`run_ahead_never_runs_one_machines_translation_of_the_others_code`).
  Each keeps its own blocks, pages watched for writes over code, and
  memory maps (whose entries are places in its own RAM; they are mostly
  untouched virtual memory, a few hundred KB resident); the copy tells it
  the segments and TLB may all have changed (`Cpu::retranslated`), and
  the pages of code it copied over are checked as after a write but not
  counted towards giving a page up (`PpcJit::copied`: each copy puts back
  what the second machine wrote over while ahead). The code is freed
  with the last of the two: a reset drops the second machine's JIT with
  the old machine, and gets it a new one beside the new machine's.
- **No sound boards**: the sound and music boards run on their own
  thread from the game's machine's serial bytes; the board model answers
  the serial port itself, so the frames ahead need no boards, and their
  bytes are dropped (`serial.log` off on the second machine).
- **No per-game lag table yet**: the row offers 0 to 3 for every set,
  with the Model 2 player's general help and the computer's room
  ("This computer has time for about N"). Measured with `remodel
  m3-run-ahead SET --lag SWITCH` (two machines from a frame in play, one
  with the switch held, the first picture that differs): `vf3a` in a
  fight shows punch and kick 2 frames after the first frame that reads
  them, guard and the stick 1, so run-ahead 2 shows a punch 2 frames
  (33 ms) sooner and 1 the stick's, as on Model 2 (*confirmed* by
  `--check` below, not by hand on a display).
- **Photo mode and the lister** take the pictures shown, the second
  machine's (the pictures it latches go to the lister, and photo
  history keeps the lister's scenes); the game's own machine latches no
  pictures while run-ahead is on. Turning it on, off or to another
  number restarts photo history, as a load does. Save states, quick
  save and load, Reset game, the operator menu and the report's files
  are the game's own machine's.

`make m3-run-ahead` (`remodel m3-run-ahead`) runs each set's play-through
script (`tools/m3-playthrough.sh`) to a frame in play, then 1500 frames
with run-ahead, checks that every frame shown is the state of a plain run
that many frames on (where the script holds the controls alike over
them) and times it, the JIT on, on a 16-core desktop:

| Set | Board | A game frame | The copy (copied a frame) | Run-ahead 1 | Run-ahead 2 | Memory |
|---|---|---|---|---|---|---|
| `vf3a` (a fight, from frame 1700) | first | 1.5 ms | 0.13 ms (1.8 MB) | 1.4 ms | 2.7 ms | 53 / 59 MB |
| `srally2` (a race, from frame 3200) | later | 1.0 ms | 0.11 ms (1.7 MB) | 1.0 ms | 1.8 ms | 62 / 64 MB |

The run-ahead columns are the frames ahead alone, beside the game's own
frame and the copy; every frame checked was the plain run's (1370 and
1240 for `vf3a`, 1483 and 1466 for `srally2`). Memory is what the
process grew by over the 1500 frames with the second machine, 1 and 2
frames ahead, measured without `--check` (whose plain run is a third
machine with a JIT of its own, not shared: `make m3-run-ahead`'s line
says 126 to 135 MB with it). Interpreted (`--no-jit`) it is 27 MB. Of
the rest, most is code new to both machines in those frames, which the
game's own JIT would have made anyway (the game's machine alone makes
about 10 MB of code in them), kept once; the second JIT's own blocks,
tables and maps are a few MB. Before the two shared their code (each
translating everything itself) it was 95 to 105 MB without `--check`
(175 MB with), the worst frame ahead 13 to 20 ms against 4 to 11 now,
and the first ten frames ahead up to 10 ms (now up to 5.5: what is left
there is not translating, which the second machine now mostly finds
done). A whole save state and load instead of the copy would move the
whole 6.5 MB state each frame. In the player, `vf3a` at `--fast`: 0.08
ms of copying a frame and 1.0 ms (1) or 1.6 ms (2) of frames ahead,
beside 2 ms of the game's frame. `daytona2` was not measured (its
linked cabinet wants setting to stand alone first, which the script's
`--kept` file does in a play-through, not here).

### The command line

`remodel-play` has one command line for both boards (since 2026-12-20;
`crates/play/src/args.rs`): every option is read once, by one parser,
whatever board the game is on, and means the same on both: `--game SET`
starts a Model 2 game or a Model 3 set alike, and the player's options
reach either (`--no-jit`, `--no-sound`, `--frames`, `--seconds`,
`--fast`, `--shot`, `--nav`, `--photo`, the picture styles, `--smooth`,
`--run-ahead`, `--exact`, `--vrr`, `--overlay`, `--mix`, rumble...).
`remodel-play --model3 SET [PARENT...]` (`remodel-play-m3`, `make
m3-play`) is the same command line with a Model 3 set named first and no
launcher behind it. Before, a Model 3 set had a parser of its own:
`--game SET` for a Model 3 set dropped the player's options (`make play
GAME=vf3a JIT=0` ran the JIT) and its `--frames` exited 1 ("no game
started"); now `--frames N` ends the run at the set's frame N, as on
Model 2, and the player quits with it.

Options the Model 3 player brought work on both boards where the
plumbing is there: `--load-state FILE` and `--cheats NAME,..` (with
`--game`; cheat names are checked against the set's poke table, and not
with `--record`, `--replay` or link play), `--sound-db N` and `--music-db
N` (one level of `--mix`), `--scale N` (`--render boardN`) and `--refresh
HZ`. An option for one board's games only is refused, saying which board
it is for and why, when `--game` or `--model3` names a set of the other
(exit 2: `error: --geo is for Model 2 games only, and vf3a is a Model 3
set: the geometrizer is a Model 2 board's`); with the launcher choosing,
the player notes them at startup (`note  --geo reach Model 2 games only`).
`remodel-play --help` lists them, from the tables in `args.rs`
(`MODEL2_ONLY`, `MODEL3_ONLY`), each with its reason. Model 2 only: link
and network play, `--scene`, the i960's `--interp`, `--jit-warm` and
`--no-idle-skip`, `--geo`, the Model 2 renderer's passes (`--temporal`,
`--shading`, `--depth`, `--materials`, ...), texture packs, `--catalogue`,
recordings and tours, `--input`, the frame loop's logs
(`--frame-log`, `--sound-log`), `--no-overlap`,
`--stress-settings`, `--shot-size`, free play, and `--render` at a share of
the screen. Model 3 only: `--kept`, `--eeprom`, `--home`, `--keys`,
`--stats` and `--aspect W:H` beyond 4:3. `--quick-save-at`,
`--quick-load-at` and `--reset-at` work on both boards (since 2026-12-22:
the Model 2 frame loop takes them between frames as Model 3's board model
does; in link play the log gives the combined state hash at the save and
the load). `REMODEL_M3_ARGS` gives every Model 3 set the player starts more
options, read by the same parser ("Model 3 sets" in "The launcher").

### The frame loop

Each redraw the main thread reads the controls, runs the frames that are
due (and run-ahead's), and hands the frame shown over to drawing; the
draw thread (`crates/play/src/draw.rs`) then draws it, the overlay over
it, and presents it, while the main thread goes back to the event loop
and on to the next frame. So emulating frame N+1 (and its frames ahead)
runs alongside drawing frame N, and a frame costs the busier of the two
threads rather than both added up. `--no-overlap` draws on the main
thread straight after emulating, as before (for comparison; the same
code, run in place).

Following the display, the frames due are the refreshes that went by
since the last redraw (one game frame each at 60 Hz, one per two at
120 Hz; the fraction of a refresh carried over), not one per redraw: a
redraw that comes late, after the surface's wait ran past a vblank, runs
the missed refreshes' frames too (up to `MAX_CATCH_UP`), so the game
keeps its speed and the audio its pitch. A gap over 0.1 s is a stall,
counted as one refresh and left to the audio queue.

A Model 3 set (`m3::Session`, in the same window: `docs/hw/model3.md`, "A
window to play in") paces the same way with the same code: `pacing::divisor` (the
follow rule above, for its 60 Hz games as for the Model 2 ones' 57.524),
`pacing::follow` (variable refresh and exact speed take the clock: its
menu's Speed and latency tab has Exact arcade speed, the same `exact`
setting, its help naming the board's 60 frames a second),
`pacing::refreshes_gone`, `sync::Sync` (the board model's frame time
against a refresh: too slow, and the clock paces) and the sound itself
(`sound::Sound`: the sound boards' thread, the audio queue and rate
control, pausing, levels and save states, since 2026-12-20; only the
boards' own emulation is each board family's, behind `sound::Board`), so
on a 59.95 Hz display the game runs 0.08% slow, a frame each refresh, and
its sound with it. Its board model is a
thread of its own: the window counts the refreshes at each redraw (a
redraw every refresh while it follows) and the board model runs a frame
for each; when the window has counted none for 0.1 s (a hitch, or a
window the desktop does not draw) the board model goes on by its clock
until the window counts again. Its `--stats` lines and the end's report
count the presents repeated and dropped (`pacing::Presents`, from when the
presents are made) and say which frames the display paced and which the
clock; `--refresh HZ` gives the display's rate where the window system
does not (a headless compositor, `tools/headless-sway`).

Two things keep its pictures steady where the Model 2 player draws each
frame in the redraw that ran it (2026-12-14, after a hand-played Daytona 2
run still repeated 277 pictures a minute and dropped 218). The surface's
wait for a texture paces its redraws, as the Model 2 player's does: it no
longer asks winit to hold each redraw for the compositor's frame callback
(`pre_present_notify`), which on Wayland left nothing queued ahead, so a
redraw a few milliseconds late missed its refresh (that run presented 570
times fewer than the refreshes that went by, and each miss made the next
redraw owe two frames, whose first picture was replaced unseen). And the
pictures listed wait in a queue of two (`m3/pictures.rs`), shown oldest
first, one a refresh (one every other refresh at 120 Hz), where a single
slot used to keep only the newest: a picture listed a little after the
redraw it was made for is shown a refresh late rather than its refresh
repeating the picture before and the next dropping it. On the board's
clock the newest is shown, as before. The cost is latency: a present
now waits in the swapchain up to a refresh before it is shown (as the
Model 2 player's), and a picture that came late keeps the ones after it a
refresh later until a frame without a picture (or a third in the queue,
the oldest then dropped) takes the queue back to one. A simulation of
the pipeline (`m3::pictures::tests`, ten minutes at 59.95 Hz, the
board model's and the lister's times with Daytona 2's tails, redraws
that come late and bunch; the screen as Fifo shows the presents) gives,
before, 1,345 refreshes without a new picture and 1,343 pictures lost
with the late pictures alone, 2,863 and 2,861 with the late redraws alone
and 3,925 and 3,923 with both; now 3 to 6 and 0 to 2. A picture reaches
the screen about 3 refreshes after its frame was due where it took 2 (4
once one has come late). Waiting in each redraw for its own picture
instead keeps the 2, but it spends the present queued ahead on the
picture, and late redraws then lose 850 pictures again, so it is not
done.

To tell the causes apart, `--stats` lines end with `acquires <8/8-25/>25 ms
a/b/c` (the intervals between the surface's textures: a refresh's 16.7 ms
when they come steadily) and `ready p50 x p99 y ms, z over a refresh` (from
a frame's being due to its picture's being listed); the end's report has
an `acquires` line (median and p1/p99 interval, how many under 8 and over
25 ms) and a `ready` line (the same latency, and how many pictures were
shown a refresh late from the queue), and its `presents` line ends with
the refreshes that had no new picture (by the presents' times summed, so
presents that bunch, as queued ones may, do not count as a repeat and a
drop). Its `ran` line leaves out the time the menu was open.

*Measured (2026-12-10, a private headless sway, `vcop` for 30 s, the game's
frame counter; no VRR and `adaptive_sync on` alike):* with the display at 60,
75, 120, 144, 165, 180 and 240 Hz the player ran 1,690 to 1,706 game frames
in 30 s and 57.6 a second between a 20 s and a 50 s run (144 Hz): the
arcade's 57.5. A headless sway gives the player no monitor (`refresh rate
unknown`), so these runs are all on the clock; the display-following path
(a monitor reported near 60 or 120 Hz) is covered by `counts_refreshes_gone`
only (`crates/play/src/pacing.rs`). The follow rule is `per_refresh`: 0.95 to 1.1 of 57.524 Hz per frame
per refresh (54.6 to 63.3 Hz), the same at half rate for 109 to 126.6 Hz; 75,
90, 100, 144, 165, 180 and 240 Hz are on the clock, so no refresh rate
gives a pacing double speed (a reported "double speed" at 120 or 144 Hz
isn't from this code). The speed some players see on `vcop` and
`skytargt` was the games' 30 Hz mode (`docs/games/vstriker.md`, "Frame
rate"), not the display.

The hand-over copies what the renderer reads from the machine shown
(`gpu::BoardFrame`): the geometrizer's raster stream and texture point
RAM, its smooth motion frame and lighting side channel (shared, not
copied), tile RAM (1 MB) and the 3D offsets every frame, and palette RAM
(128 KB) and render RAM (the 7 MB of texture RAM, luma tables and
framebuffers) only when their write counts changed since the last copy
(`Model2Bus::video_ram_versions`; forgotten on a switch between the
game's and run-ahead's machines, a new game, a loaded state). Texture ROM
is shared with the machine. Most frames move 2.3 to 3.5 MB in 0.2 to
0.3 ms; frames that upload textures add the 7 MB. The geometrizer's wait
(a frame drawn with the frame before's polygons if it is late) is part of
the hand-over too, as it was of the drawing. The overlay is laid out on
the main thread (egui's context and input stay there) and painted on the
draw thread. Nothing the machine computes changes: only when it is
drawn.

When to start the next frame: as soon as the draw thread is done with the
last one, as on one thread, or, if that would leave too little of the
refresh for the next frame's emulation (the time recent redraws' took,
plus a tenth and a millisecond), at the last moment that still makes the
next refresh, counted from when the draw thread got the surface's
texture (after any wait for vsync). The main thread waits in the event
loop, so key presses keep coming in and the controls read are as fresh
as on one thread: on a machine fast enough for both in one refresh
nothing changes, and on a slower one the frame's controls are read as
late as the refresh allows. The draw thread wakes the event loop when it
starts drawing and when it is done. A draw that panics (wgpu, egui's painter,
the renderer) is caught on whichever thread drew it (`draw::run_guarded`):
that picture is lost, the error printed and shown once, and the player
carries on; after 120 failed draws in a row it quits cleanly.

Costs are timed per thread: the status line's `draw` is the draw
thread's (`on its thread`), with the main thread's hand-over and any wait
for the draw before (`waited`, 0 while drawing is the quicker part). The
"behind" test (paced by the clock, run-ahead dropped after 3 s) uses the
busier thread's time per frame. The launcher draws on the main thread
(its previews are light).

The test has margins and patience both ways (`crates/play/src/sync.rs`),
because a game's frame cost wanders by several milliseconds with what is
on screen and a cost near the budget used to flip the player between
the display and the clock every few seconds (`vstriker`'s preview did it
at 16.0 ms against 16.7, and back at 13 ms, each flip a change of
rhythm and of in-betweens on and off): the clock paces only once the
smoothed cost has stayed over 103% of the frame time for 90 game
frames (1.5 s), and the display again only after 240 frames (4 s) under
80%; in between, whichever is on stays. A redraw that comes late runs at
most 2 frames to catch up (`CATCH_UP`), the rest of the lateness is
dropped, rather than sprinting several frames in one redraw. Up to 2 of the
frames it had no room for (`OWED_MAX`) are run by the next redraw instead of
lost, while emulation is cheap (under half a refresh): after a stall the
display presents the queued pictures a millisecond apart, and the gap's
third frame used to be dropped at each one (83% speed and a falling pitch
with a 50 ms stall every few refreshes; with a 50 ms stall injected after
every sixth present, 83-87% speed before, 104% after).
`--perf-log`'s `gap` lines say where a late redraw's time went, and a
`long draw` line gives the phases of a draw that delayed a redraw.

**Frame pacing after a pause.** `--perf-log` writes a `resume` line when the
game runs again after the Esc menu or photo mode, and a `resume +N s` line
a second for six seconds (redraws, frames run, redraws that ran none or
several, the audio step's and queue's range). Measured on an NVIDIA card
(Daytona USA, enhanced, exact speed, smooth motion, Fifo, 3840x2160
fullscreen on a headless sway, 5 s in the menu): the idle menu lets the GPU
drop to its lowest power state (P8, 300 MHz), so for the first ~0.4 s the
GPU takes 30 to 40 ms a frame (10 ms in steady play) and redraws come every
two refreshes (`gap` lines, `present` the longest part). The clock-paced
game runs the two frames it is allowed a redraw (`CATCH_UP`), drops the
rest, and the audio queue (26 to 39 ms at the pause, held as it was) runs dry
in the first gap, refills to twice its target, and the rate control bends
the pitch (0.90 to 0.96 of the game's, then +12 to +17 cents for the
seconds the queue takes to drain at 1%). A pause of 0.3 s showed none of
it (no underrun, `ran several` once).

*Fixed* in two parts. (1) The menu over a paused game redraws every refresh,
so the GPU stays at speed (`menu_idle`). The same run with a 5 s menu: GPU
P3 at 1200 MHz and 55 W during the pause (P8, 300 MHz, 20 W after it);
`resume +1 s` 61 redraws, 58 frames, 0 ran several, queue 27 to 52 ms, audio
step 0.9955 to 1.0000, no underrun; and the `resume +2 s` to `+6 s` lines
the same, step within 0.9978 to 0.9997. Before: queue 22 to 146 ms, step
0.904 to 1.002, then 1.0100 for five seconds, one underrun, 4 to 8 redraws
that ran several. The cost is the paused frame drawn again each refresh:
about 11 ms of GPU time at 3840x2160 (65% of a 60 Hz refresh) and 35 W more
than resting, for as long as the menu is open over a game. (2) Playing
starts again after an underrun (or at the start, or after a state load) once
one queue target of frames is queued (`Queue::prime`; the target already
holds the longest recent redraw gap with headroom and two device periods).
Until 2026-12-19 the check compared interleaved samples, so the player
started at half a target in frames. The commit that introduced
`Queue::prime` meant one target but measured at half, since its measurement
ran with the sample-count check; the value was never compared at the units
it names. Re-measured at frames (Daytona USA, 1920x1080 headless sway,
a lone 300 ms stall, `REMODEL_TEST_STALL=300@20`): `REMODEL_TEST_PRIME=0.5`,
`1.0` and `2.0` each give one underrun and no second one, the queue at 40 to
54 ms in the next status line at 0.5 and 1.0; the pitch trim stays within
1 cent at 0.5 and 1.0 and rises to +7 to +10 cents for the rest of the run
at 2.0, which is the overfill. 0.5 against 1.0 is not told apart by that
run (the two differ in the gap before sound resumes and in a few cents of
trim); one target is kept because it is the largest value that did not
overfill and refills the queue to what the longest recent gap needs. The
5 s menu pause (`--nav guide@15,guide@20`) held the queue (28 to 42 ms) and
re-primed at neither value: a headless sway's GPU does not drop to a low
power state, so the underrun after a pause is *unconfirmed* here and was
only seen on a real display. `REMODEL_TEST_PRIME=N` sets the number of
targets, for measuring. Photo mode is not changed: it draws a cached
picture and does no GPU work to keep up. *Unconfirmed:* that this is what the
reporter on a real display saw.

What it did (60 Hz display, 1280x720 window, the development desktop, interpreted
i960, native geometrizer, coin-start runs, mean of the status lines from
45 to 66 s, with a build that never drops run-ahead, for measuring; Original is the defaults,
heavy is `--temporal taa --shading pixel --shading-fine on --bloom 50`):

| Game | Settings | Run-ahead | Before: emulate + draw | fps | After: main thread (emulate + hand-over), draw thread | fps |
|---|---|---|---|---|---|---|
| `vf2` | Original | 0 | 3.8 + 4.5 = 8.3 | 60 | 3.8 + 0.8 = 4.6, 4.4 | 60 |
|  | Original | 1 | 9.0 + 4.5 = 13.4 | 60 (clock) | 8.9 + 0.8 = 9.7, 4.5 | 60 |
|  | Original | 2 | 13.3 + 4.7 = 18.0 | 49 (clock) | 13.8 + 0.5 = 14.3, 4.7 | 56 (clock) |
|  | Heavy | 0 | 3.8 + 9.4 = 13.2 | 60 | 3.9 + 1.6 = 5.5, 9.3 | 60 |
|  | Heavy | 1 | 9.2 + 10.6 = 19.8 | 44 (clock) | 9.6 + 1.5 = 11.1, 9.9 | 60 |
|  | Heavy | 2 | 11.3 + 9.9 = 21.2 | 36 (clock) | 14.1 + 0.5 = 14.6, 9.8 | 55 (clock) |
| `srallyc` | Original | 0 | 3.1 + 4.5 = 7.6 | 60 | 3.0 + 0.8 = 3.8, 4.5 | 60 |
|  | Original | 1 | 8.7 + 5.7 = 14.4 | 55 (clock) | 7.4 + 0.8 = 8.2, 4.4 | 60 |
|  | Original | 2 | 11.4 + 4.9 = 16.3 | 59 (clock) | 10.9 + 0.8 = 11.7, 4.5 | 60 |
|  | Heavy | 0 | 3.2 + 8.4 = 11.6 | 60 | 3.0 + 1.3 = 4.3, 8.4 | 60 |
|  | Heavy | 1 | 7.6 + 9.9 = 17.5 | 56 (clock) | 7.9 + 1.6 = 9.5, 8.5 | 60 |
|  | Heavy | 2 | 9.6 + 9.3 = 18.9 | 47 (clock) | 11.6 + 1.5 = 13.1, 8.8 | 60 |
| `lastbrnx` | Original | 0 | 8.7 + 3.3 = 12.0 | 60 | 8.7 + 2.0 = 10.7, 3.3 | 60 |
|  | Original | 1 | 15.2 + 3.3 = 18.5 | 37 (clock) | 17.0 + 0.2 = 17.2, 3.4 | 47 (clock) |
|  | Original | 2 | 16.1 + 3.4 = 19.5 | 22 (clock) | 17.3 + 0.2 = 17.5, 3.5 | 25 (clock) |
|  | Heavy | 0 | 8.3 + 11.6 = 19.9 | 44 (clock) | 8.4 + 2.6 = 11.0, 9.8 | 58 |
|  | Heavy | 1 | 13.1 + 9.4 = 22.5 | 26 (clock) | 17.0 + 0.4 = 17.4, 10.8 | 42 (clock) |
|  | Heavy | 2 | 16.0 + 9.9 = 25.9 | 18 (clock) | 17.2 + 0.3 = 17.5, 10.1 | 24 (clock) |

Milliseconds: `emulate` is the status line's per emulated frame, run-ahead
included; the draw is per picture; fps is pictures a second; "(clock)":
too slow to follow the display in at least one of the status lines, so
paced by the clock (where it catches up two frames to a redraw, the
emulate column is per frame, not per picture). Before is the build
without the draw thread. The hand-over is mostly the geometrizer's wait
(1.2 ms of `vf2`'s heavy 1.5) and 0.2 to 0.3 ms of copying; it shrinks
when the game is behind, since the late frame is drawn without waiting.

What the numbers say: everything whose emulation fits on its own now
keeps 60 fps. `vf2` run-ahead 1 heavy goes from 19.8 ms (44 fps, paced
by the clock, and the player would drop run-ahead) to 11.1 ms on the
main thread beside 9.9 on the draw thread; `srallyc` run-ahead 1 and 2
fit with heavy settings too, and `lastbrnx` with heavy settings and no
run-ahead goes from 44 to 58 fps. Run-ahead 2 on `vf2` (14.6 ms) is
close to the frame and runs a little behind; `lastbrnx` at run-ahead 1
or 2 doesn't fit by its emulation alone (17 ms: its copro SHARC, "Run-ahead
cost" below), which the draw thread can't help.

*Untested by eye*: smooth motion's in-betweens on a display over 60
Hz with the draw thread (they're computed on it, at the time it draws),
and how the hand-over feels in play; the frames presented were checked
headless (`make draw-overlap-check`: `--frame-log` reads every picture
back and hashes it; both ways must draw the same picture for every frame
both drew, and end on the same state hash). Checked on `vf2` (run-ahead
1, 8x multisampling, pixel shading, bloom; 840 frames compared),
`lastbrnx` (the same; 509) and `srallyc` (run-ahead 2, Original; 2,437):
the same pictures and state hashes. Pictures drawn late (the frame
before's polygons) are only reported: on run-ahead's machine which
polygons those are depends on timing whatever the drawing
(`Geometrizer::copy_from` copies the engine, not `last_frame`, so the
machine keeps its own from before the copy), and one boot frame of
`srallyc` differed that way. The check pins smooth motion and temporal
anti-aliasing off whatever the game's saved settings say: both make a
picture depend on when and how often frames were drawn, not only on the
frame (an in-between on the clock; a temporal image on the images before
it, a repeat adding a jittered sample), so the two ways legitimately
differ with them. A saved `temporal = taa` (it turns multisampling off
too) once made the check fail on `srallyc`: run-ahead pictures that
differed and frames drawn twice two ways, wherever the 3D layer showed.

`topskatr` once showed one picture differing at frame 7 (the draw thread
"ahead") in 1,494 frames with equal state hashes. Two later runs with the
same options (750 and 751 pictures, 749 and 377 frames drawn in both) found
no difference, so it did not reproduce. The first frames of a run are the
timing-dependent ones: frame 7 is drawn twice in the draw thread's log
(`overlap.log`) and once in `--no-overlap`'s, and the frames before it
(3 `ahead-late`, 4, 5) are not always drawn by both. *Unconfirmed:* the
difference was most likely a picture of the boot frames drawn before the
first texture upload had reached the draw thread's renderer; no cause was
found in the look or ID targets.

### Recording a session

`--record [NAME]` (`make record GAME=`) plays the game from power-on and
records it as a text file, `NAME.rmrec`, in `<data>/GAME/recordings/` (`out/GAME/recordings/` in a
source tree; default name `GAME-YYYYMMDD-HHMMSS`; a name with a `/` is
used as a path): the input bytes each emulated frame ran with, written when
they change, and the state hash every `--hash-every N` frames (default 600) and
at the end. `remodel replay NAME.rmrec` (`make replay RECORDING=`) then runs
the game again from the same inputs without a window and checks every hash, so
a change to the emulator that alters a person's real play shows as `diverged`
with the 600 frames it went wrong in. `--record` turns `--perf-log` on, to
`NAME.perf.log` beside it, and keeps the EEPROM the game started with as
`NAME.eeprom` unless it is the factory one (the recording then replays with
your coins and settings; delete that file to share the recording without them).
It is refused with run-ahead, link and network play. `--start-from
resume|quick|slotN` starts the game from Continue, the quick save or a slot, and
the recording keeps that state as `NAME.start.save`; a state loaded during the
session is kept as `NAME.loadN.save` and the recording goes on (about 1 MB each
for Top Skater). What you do outside the game's inputs is recorded as events: the menu, setting changes, the window and fullscreen, saves and loads, and cheats, which replay exactly (a cheat turned on is kept, not an end of the recording; a file with a cheat is format version 3). Run-ahead turned on mid-recording ends it. Details and what comes next: docs/replay.md.

`--replay FILE` (`make replay-live RECORDING=FILE`) plays a recording back in
the player itself, with its window, renderer, sound and pacing, so a stall that
happened in a session can be looked at again without playing it by hand. The
game, the EEPROM, the state it started from, the inputs, the cheats and the
states it loaded are the recording's (your controls are ignored), and the
menu, setting, window and fullscreen events it holds are made as the menu would
make them. `--events frame` (the default) makes them at the game frame they
happened at, so every run draws the same pictures, and leaves out the time
the Esc menu held the game paused; `--events wall` makes them at their recorded
time after the first frame, a 2 s menu lasting 2 s. `--perf-log` is on, to
`NAME.live-STAMP.perf.log` beside the recording. Every state hash in the
recording is checked as the replay goes: a wrong one is printed (`replay
diverged: frame F ...`, in `play.log` and the perf log) and the player exits
with 1 at the end, with a summary of the speed (as a share of the arcade's
57.5 frames a second; on a 60 Hz display the player follows the display unless
`--exact`), the hashes and the events. It changes and saves settings, so it
refuses to run in the data folder you play with: `make replay-live` runs it on a
private headless sway (`tools/headless-sway`) from a scratch folder with a data
folder of its own, and `--replay-here` allows your own. Not with run-ahead or link play.

### Performance overlay

An optional readout over the game, for seeing how it runs without reading
`--perf-log`. **Off** (the default), **Compact** or **Full**: Esc menu >
Display > Performance overlay (with **Overlay corner**, top left or top
right), F7 while playing (Off, Compact, Full, Off; a notice says which),
or `--overlay off|compact|full` for one run. While it is on, the window's
title carries the run's figures too (else the title is the game's name;
elsewhere here, "the title bar" means this). The menu and F7 save the
choice (`overlay`, `overlay_corner` in the settings file; an older file
without them is Off); `--overlay` is not saved. It is player-wide, not a
game's setting. It is drawn with the menu's look, translucent, in a top
corner of the window, under the notices; it is hidden only while the menu
is open (since 2026-12-20 on Model 2 too, where a notice hid it). Both
boards' players keep it in the same state (`overlay::State`). There is no gamepad combo: every Select chord is taken
or would collide with a game's buttons.

**Compact** is one line: a dot, `fps / target fps`, speed, mode, present mode
and refresh rate. **Full** adds the rest:

- **Dot.** Green; yellow when the speed is off 100% by more than 1.5%;
  red when it is under 90%, or a stall (a gap between new frames well past
  late, below: 1.5 times the late limit, and at least 2.5 frame times) or an
  audio underrun happened in the last five seconds. Grey until there is a
  speed reading (just started, or just back from the menu, which restarts
  the reading so the pause is not in it).
- **fps / target.** Game frames a second, counted over the last two seconds
  of redraws that showed new frames, against the board's 57.52. In smooth
  mode (one game frame per refresh) it reads the display's rate, so a 60 Hz
  screen shows 60 fps and 104%, in yellow. Not the draw rate: smooth
  motion's in-betweens are not counted.
- **Speed.** That rate over 57.52, the number `--perf-log`'s status line
  calls `% speed` (it averages five seconds, this a moving two).
- **Mode.** Exact, Smooth (the game follows the display's refresh), or
  Run-ahead N frames; "Exact (board slow)" when the game is on its clock
  only because a frame takes longer than a refresh. One row for both
  boards (`overlay::mode_text`).
- **Display.** The present mode (Vsync is the automatic one; Fifo,
  FifoRelaxed, Mailbox, Immediate when set with `--present`) and the
  refresh rate where the system reports one; with variable refresh on,
  also "VRR 57.5 Hz", the rate presents are made at ("Variable refresh").
- **Late / dropped.** Late: a picture with new game frames that came longer
  after the last than healthy pacing ever makes it: a game frame plus one
  display refresh (an Exact redraw on a faster display that ran nothing waits
  for the next), times 1.25; 1.5 frames times 1.25 when the display's rate is
  unknown (42.6 ms for Exact on a 60 Hz display). Dropped: game frames that
  fell due on the game's clock and never ran: the frames due so far (the exact
  rate, or in Smooth the display-locked rate it follows) less the frames run,
  the fraction carried to the next redraw, so catching up is not a drop and a
  redraw that ran nothing on a 60 or 75 Hz display is nothing. Frames a
  network game runs between redraws count as run. Counted from the start of
  the game; time in the menu, the launcher or photo mode is not in either.
  On a Model 3 set, a frame the game itself drew nothing in is not late:
  those are counted in a row of their own, "Not drawn by game".
- **Frame time.** The last 240 redraws with new frames. Stacked bars: host
  time emulating (cyan) and drawing (blue, the draw thread's time before
  its present, of the frame drawn before). Lines: the GPU's time for the
  latest frame (yellow) and the gap since the last new frame (white). Dashed
  lines at one and at two frame times. The scale is 0 to 45 ms.
- **Histogram.** The gaps of the last 10 seconds in 1 ms bins (50 ms and
  over in the last), on a log scale, with the 99th percentile; cyan near
  one frame time, yellow elsewhere, red from the late limit.
- **Audio.** Fill of the output queue (what the device holds and what is
  still being made) against its aim, which the bar marks in the middle
  (the aim moves with how unevenly frames come, 50 ms at least); the
  buffer in ms; underruns since the device started (the log's
  `underruns`); the resampler's step over the game's own pitch (1.0000: as
  recorded; the speed's ratio, plus the rate control's correction); the game's
  44.1 kHz and the device's rate.

- **Network** (network games only; "The network badge and panel", below):
  the verdict, the delay, the held share, the round trip and the machine the
  verdict is about. In a network game Compact also ends with `D 8 · held
  95%`, and Audio's Pitch reads "Pitch vs arcade clock", as measured and
  with its percent (the other readings are the arcade clock's).

The sources are `--perf-log`'s: the status line's emulate and draw times and
the GPU timestamps (`gputime`), and the audio queue (`Sound::overlay_facts`).
The GPU's time needs the adapter's timestamp queries, switched on when the
device opens: with `--perf-log`, or with the overlay not Off at start (not
for `--shot`). If the overlay is first turned on with F7 the GPU line is
absent and the legend says "GPU (n/a)" until the next start. The timestamps
are only taken while the overlay is up or `--perf-log` is on, so F7 to Off
stops their cost, and the GPU reading is dropped a second after results stop.

Samples are kept only while the overlay is on (a ring of 240 for the graph,
10 seconds for the histogram); `--perf-log`'s output is unchanged. The overlay
is laid out by egui on the redraw like the menu, so with it on every redraw
builds the overlay layer: a couple hundred rectangles and two lines (a
fraction of a millisecond). It does nothing to the game: no emulation
state is read or changed.

It is not in photo mode, in photo captures, in `--shot` or snapshot output
(those are drawn on their own paths), nor while the menu is open, nor in
link play (one window shows several machines; the overlay would belong to
none of them, so it is left out: F7 says so). The code is
`crates/play/src/overlay.rs`; the percentile, histogram, rate and status
colour are pure functions with tests.

**For a Model 3 set** (`crates/play/src/m3/perf.rs`)
the overlay is the same, with the same keys, option and setting (one
setting for both players), and these differences:

- The target is the board's 60 fps. Mode is the Model 2 game's row:
  **Smooth** when the board model follows the display a frame a refresh,
  else **Exact** (the board's clock: variable refresh, exact speed, a
  display at another rate; "Exact (board slow)" when it is only because
  the board model takes longer than a refresh), **Run-ahead N** while
  run-ahead runs, or **Fast** with `--fast`.
- A sample is a redraw after which the board model had run frames. The
  board model runs on a thread of its own, so **emulate** is its time on
  the frames run since the redraw before (from its counters, which the
  overlay only reads), and **draw** the window's time drawing the redraw
  before (from its surface texture to its present). The two are not one
  after the other as Model 2's are; the stacked bar is their sum.
- Full has a **Lister** row: the lister thread's time making a picture's
  list of polygons, the mean over about the last second.
- The GPU's time is the window's frame: the Model 3 renderer's picture,
  showing it and the menu layer. A picture is drawn once at a scale: a
  redraw that shows it again (a display faster than 60 Hz, the menu open,
  a refresh with no new picture) puts the picture already drawn in the
  window, so its **draw** and GPU time are only that. The timestamps are there when the
  player's device has them (it opened with the overlay not Off) and the set
  starts with the overlay on or with `--perf-log`, and are taken only
  while it is up or the log is on.
- It is drawn beneath the menu's notices (the F7 notice shows over it) and
  not while the menu is open. `--shot` writes the window with the overlay
  when `--overlay` asks for it on the command line (a saved overlay leaves
  `--shot` the picture alone), so it can be looked at without a window:
  `PLAY=.../remodel-play-m3 tools/hidden-play 15 vf3a --overlay full
  --shot out/scratch/overlay.png`.

### Keeping the GPU awake

Every game. A graphics card with little to do lowers its clocks, and
takes up to a second to raise them again. `vf3d` draws nothing in many frames
just before a round, so the round's first pictures, its heaviest, met a slow
card. In play the player therefore gives the card a small picture of its own
to draw each game frame, which is thrown away (`gpu::warm`,
`m3::Session::keep_gpu_awake`, `draw::Job::warm`): not in the menu (which redraws every refresh), in
photo mode, in a preview or with the window out of sight, and only on a
graphics card of its own, not one in the processor.

*Measured* (RTX 2080 Super, 3440x1440 at 120 Hz on a headless sway, `vf3d`
with a CRT filter at the board's resolution x2, no anti-aliasing, 42 s runs of
the same script, the GPU's time a picture over round 1, some 610 pictures):

| A frame | Runs | Over 16.7 ms | Over 8.3 ms | Longest | Mean power |
|---|---|---|---|---|---|
| nothing | 3 | 12, 13, 13 | 90 to 96% | 25 to 38 ms | 48 W |
| 15 times over | 1 | 7 | 66% | 23 ms | 58 W |
| 25 (`TIMES`) | 3 | 4, 8, 2 | 54 to 62% | 18 to 21 ms | 66 W |

40 and 60 times over did no better in the fight for 80 and 93 W. Work only
round the frames the game left undrawn did less for the fight, and 150 or 300
times over there gave one picture of about 100 ms each as it stopped. On a
desktop with an RTX 2080 Super, holding the card's clocks at 1,500 MHz or more by hand took
the stutter out of `vf3d`'s fights. `REMODEL_GPU_WARM=N` sets the times over;
0 turns it off.

Model 2 games, the same display, 30 s of attract mode, the card's clock at
mean and its power: `vf2` 772 MHz and 38 W without, 967 MHz and 48 W with;
`daytona` 686 MHz and 37 W without, 990 MHz and 49 W with. Neither way left a
late picture in `daytona` (four runs each, no other work on the machine), so
there it is a margin, not a cure. *Not measured:* other cards, Windows.

### Variable refresh

For a G-Sync, FreeSync or HDMI VRR display. **Off** by default: Settings >
Display > Variable refresh, or Game settings > Speed, where it still goes for
every game (saved as `vrr = true` in the settings file, which
an older file without it loads as Off), or `--vrr [on|off]` for one run
(`--vrr` alone is on; the flag is not saved). It is player-wide, and a
Model 3 set follows it too (the same `--vrr` for one run, "The command line"; its
menu's Display tab has the same row, the same setting, kept for both boards): the board's 60 Hz clock, each picture presented once, the
Fifo present mode.

Normally the player presents on every display refresh, repeating a game frame
when there is no new one (`--perf-log`'s status line counts them: "120 fps (63
repeats ...)" at 120 Hz), so a variable-refresh display, which follows the
rate frames arrive at, has nothing to follow and stays at its top rate. With
Variable refresh on the player:

- runs the game on its exact 57.524 Hz clock whatever the display's refresh
  rate (as `--exact`; the display's rate is not followed, and smooth motion's
  in-betweens are off);
- presents each game frame once, as soon as it is drawn, and does not redraw
  in between: the event loop sleeps until the next frame is due, so no repeats
  are presented (the overlay alone does not change this: it updates with each
  game frame). As in exact mode, a frame due more than one frame late is run
  without being shown;
- asks for the Fifo present mode at start (unless `--present` says otherwise;
  a change made in the menu applies at the next start).

The menu, the launcher, photo mode and fades redraw as before. Link, network
and preview sessions do not use the setting at all (machines that play
together must keep one speed whatever each player's display). On a display that is not variable refresh (or with
it not turned on) the picture judders: each game frame is held for a whole number of
refreshes, a few at 120 Hz and more on faster displays (the refresh rate
over 57.5, rounded either way), as 57.5 frames a second do not fit the refresh. That is
expected; turn the setting off there. Fullscreen is needed on most systems
for the compositor or driver to let the game's window set the refresh.

*Turning it on in the display:*

- **Windows**: Settings > System > Display > Graphics > "Variable refresh
  rate" (for windowed games on some versions); NVIDIA Control Panel > Set up
  G-SYNC, enabled for fullscreen (and windowed) mode; AMD Software > Display >
  AMD FreeSync. The monitor's own menu must have Adaptive-Sync/FreeSync on.
- **Linux**: Hyprland 0.57 and later is configured in Lua:
  `hl.config({ misc = { vrr = 2 } })` (1 always, 2 only for fullscreen
  windows; older versions: `misc { vrr = 2 }`); sway: `output * adaptive_sync
  on` (or one output's name); KDE Plasma: System Settings > Display &
  Monitor > Adaptive sync (Always or Automatic); GNOME: variable refresh
  rate is an experimental option (`gsettings set org.gnome.mutter
  experimental-features "['variable-refresh-rate']"`, then Settings >
  Displays). On Wayland it is the compositor that enables variable refresh
  (nvidia-settings' G-SYNC toggle is X11-only); the monitor's own
  Adaptive-Sync/FreeSync option must be on in every case.

*Confirming:* with the overlay on (Compact), the line ends with "VRR 57.5 Hz" (Full: in the Display row), which
shows the rate the player presents at (presents in the last second); it
follows the game, not the display. In `--perf-log`'s status line `fps` is
the present rate (one present per drawn picture), which with variable refresh
reads about 57.5 and ends with "variable refresh"; its repeats stay near 0. The monitor's own on-screen display (most have a
refresh-rate readout) should then show about 57 to 58 Hz, not its top rate.
If it stays at the top rate, the display or compositor has not enabled
variable refresh for the window, or the window is not fullscreen.

*Measured (2026-12-13, a private headless sway, `daytona`, 30 s, `--fullscreen
--perf-log`):* see the table below. A headless sway has no variable refresh and
paces its outputs on its own clock: the numbers show how often the player
presents, which is what a real variable-refresh display follows, not what a
monitor shows.

| Output | Setting | Presents a second (mean of the status lines) | Repeats in the last 5 s |
| --- | --- | --- | --- |
| 2560x1440 at 120 Hz | `--vrr on` | 57.5 | 0 |
| 2560x1440 at 120 Hz | `--vrr off --exact` | 110.6 | 51 |
| 2560x1440 at 60 Hz | `--vrr on` | 55.9 | 0 |
| 2560x1440 at 60 Hz | `--vrr off --exact` | 56.3 | 1 |

At 120 Hz the player presents the game's 57.5 frames a second with the
setting on and the refresh rate (less what the sway's own clock drops) with it
off, which is the difference a variable-refresh display follows. At 60 Hz both
are about 56 here: the headless output's frame callbacks come a little under
60 a second, so presents are limited by the output and not by the game, and
the speed stays 99 to 101%.

### Slowdowns

`--perf-log` also writes its lines (the `machine` header first, then
`slow`, `gap`, `long draw`, `draw phases`, `gpu memory`, `status`,
`underrun` and the summaries) to a file of their own, so a report is one
file and not the whole `play.log`: by default
`<data>/perf/GAME-YYYYMMDD-HHMMSS.log` (UTC, the last 20 kept), or the file
named in `--perf-log FILE` or `--perf-log=FILE` (a value only when the next
argument is not a flag). The path is printed when the run starts and when it
ends. `make perf-log GAME= SECS=` runs a game from power-on with the
coin-start input for SECS seconds and leaves such a log.

`--perf-log` (`make play PLAY_ARGS=--perf-log`) prints a `slow` line for
every redraw whose emulation took longer than its frames' share of real
time (17.4 ms a frame), and a `frame times` line on leaving the game. Every
line starts with the seconds since the player started (`[  123.4s]`), so a
stall can be matched to what was going on (the menu opened, a game loaded):

```
[  251.3s] slow          topskatr frame 4211: 1 frames in 23.8 ms (23.8 ms each, 17.4 due); i960 JIT: +41 blocks (0.90 ms installing), 18233 instructions interpreted, 0 dropped, 0 thrown away; copro JITs: +3 blocks, 120 words interpreted, 0 thrown away; 12 jobs on the workers; audio 61 ms queued
[  912.0s] frame times   topskatr: 21034 frames emulated, ms: median 4.10, p99 9.80, p99.9 18.20, worst 23.8; over 8 ms 310, over 16.7 ms 9; 9 slow redraws
```

It also times the redraws (`perf::spans`): one handed over to drawing more than 1.5 refreshes after the one before prints a
`gap` line with where the time between the two went, and leaving the game
a `redraw gaps` line:

```
[   84.2s] gap           topskatr frame 1335: redraw 23.8 ms after the last (2.9 refreshes); ms: surface 18.1, drawing 5.6, other 0.1; mostly surface
[   84.2s] long draw     9.4 ms (phases, ms): shade 0.0 build 1.2 place 1.1 layers 0.4 prep3d 1.7 res3d 0.2 (look_id 0.0) pass3d 0.0 rest 0.3 submit 0.5
[  912.0s] redraw gaps   topskatr: 22 of 4683 redraws came over 1.5 refreshes late, worst 80.0 ms; mostly: surface 16, drawing 3, event loop 2, emulation 1; ms in each: surface 8.5, drawing 4.7, event loop 4.1, emulation 1.9, geometrizer 0.1, other 0.3; QoS: game's thread user-interactive, draw thread default
```

The game's thread's time is split into: waiting for the draw thread
(still on the frame before, in `Drawer::finish` or deferred by
`next_start`, below "The frame loop"), as what the draw thread was doing
then: `surface` (`get_current_texture`, which waits for a free image,
so for the display), `present`, or `drawing`; `event loop` (idle until
it delivered the redraw); `emulation` (the frames due and run-ahead's);
`geometrizer` (waiting for its frame, at the hand-over and in emulation);
and `other` (the rest of the redraw: the overlay, the copy). With
`--no-overlap` the surface's wait and the present are the game thread's
own. On macOS the summary gives each thread's quality-of-service class.
Leaving the game also prints a `pipelines` line: the GPU pipelines built
while something waited for them, and those built ahead on their own thread.
The first redraw's gap is the game's start. While the event loop waits on
purpose (the Esc menu over the paused game redraws every 500 ms at most,
an idle launcher likewise) the wait is not a gap: the count starts at the
time the redraw was due, so a wake that came 40 ms late is a gap and the
500 ms before it is not. The `worst` list keeps one entry for redraws late
for the same reason at the same frame. A draw over 8 ms gets a `long draw`
line (the phases of that draw alone, ms) only if it ran longer than a
refresh, or if a redraw came late while it ran, in which case it follows
that `gap` line. The `status` lines of an idle launcher (nothing playing in
it) and the `display` line before the monitor is known are not printed. The `gpu` line at start-up
gives the surface's present mode (vsync: FIFO relaxed where offered, else
FIFO), the modes it offers and its frame latency, for a report.

(The numbers are an example.) A slowdown that is the JIT's shows as
blocks arriving and code interpreted while they are made, jobs queued on
the workers, or translations dropped (the game rewrote code it had) or
thrown away; one with none of those is the game, the geometrizer or the
machine. The sound slows with the game only when the game stays behind
for a while (`model2::pacing::Pace`); a single long redraw is taken up by
the audio queue.

**Late redraws in a report.** The times are taken whether or not
`--perf-log` is on; without it nothing is printed, and only the twelve
worst late redraws and the twelve slowest frames are kept. Report a problem
writes them into `pacing.txt` (the numbers are an example):

```
Late         31 of 41210 redraws came over 1.5 refreshes late
  mostly     surface 24, drawing 5, emulation 2
  by size    1.5-2 refreshes: 20, 2-3: 7, 3-5: 3, 5-10: 1, over 10: 0
The worst (time since the player started, the gap, where its ms went):
     312.4 s  frame 8124      96.0 ms  drawing 88.1, emulation 4.0; 2 GPU pipelines built, 80.2 ms; playing
The slowest frames to emulate (ms each):
     312.2 s  frame 8110      21.3 ms  214 blocks of code translated, 3.1 ms installing; 48211 instructions interpreted
```

How to read it: `surface` is a wait for a free image, so for the display,
or for a GPU still busy with earlier frames (it looks the same from here;
`GPU` ms are added only when they are measured, with the overlay or
`--perf-log` on); `drawing` with pipelines built is a first use of a
picture setting; `emulation` with many blocks translated is code the game
had not run before. It holds times, frame numbers and what the player was
doing ("the menu is up"), nothing about the person or the machine.

**A Model 3 set's log** has the same lines from the same code (`perf::PerfLog`), with what its
threads make different. The board model runs on a thread of its own, so a `slow` line is frames
that took it longer than 16.7 ms each and delays no redraw by itself: a picture that came late
shows as `repeated` in the `status` line (every five seconds of play: the speed, the presents, those
repeated and dropped, the lister's time a picture, the sound). The window draws on the game's
thread: `surface`, `present` and `drawing` are its own. When the board's clock paces and not the
display, a redraw is due once a frame of the board, and the wait for it is `waiting for the
frame`. The JITs' counts are not in it.

### Rumble

On by default, in the games that have it. The games with a force feedback wheel send
it commands; the player turns those into the rumble motors of the
gamepad that drives the cabinet (player 1's with players set; else the one chosen on the Players screen, else the one last used), on
Linux and Windows through gilrs. A device set up as a wheel or a stick is never made to
rumble. macOS has no rumble there and the setting is ignored (the `ff` startup line says so). It is set in
Settings > Controls > Pad > **Rumble**, for
every game of the same kind; or with the keys in the
settings file (`play-settings.txt` in the data folder, or a game's own file)
or on the command line:

- **Rumble** (`force_feedback = off|rumble`, `--force-feedback`), on by default
  since 0.23.0. A change
  applies at once, in a running game too. Like the page's other rows, a
  game can keep its own value.
- **Rumble strength** (`ff_gain = auto|0..100`, `--ff-gain`), the strength in
  percent: Auto, then 10% to 100% in tens (a value between, from the file, is
  kept until the row is stepped). `auto` is 100 times the controller family's
  multiplier (`FAMILY_GAINS` in `crates/play/src/ff.rs`, all 1.0 for now).
  Greyed while Rumble is off.
- **Test rumble**: half a second at the chosen strength on the pad that would
  get the game's rumble (the same one), with Rumble off
  too, so a pad can be tried first. While it runs the row reads "Rumbling...".
  It is the one rumble that plays with the menu open, and it stops when it
  ends.

Under the rows a **Status** row names the pad that gets the rumble, or reads
"No pad can rumble" (a keyboard, or a pad without motors), "Nothing to rumble"
(a game that has no rumble yet) or "Rumble is off"; its help says the
rest. With no game it is the pad alone. On macOS the page has that row only,
reading "Not on macOS".

A change made in the menu replaces the command line's value for the rest of
the run, as on the other pages (the page does not mark a value the command
line gave).

gilrs' force feedback thread sends zero rumble to every pad 20 times a second
and can only be started when gilrs is built, so it is started when it is first
needed. When some setting (all games, a game's file, the command line) asks for
rumble by name at start-up the player's own gilrs is built with it. Otherwise the
first need (a game that has rumble, or Test rumble) builds a second gilrs
with force feedback that does nothing but rumble: the player's input, pad ids
and players stay on the first, and the rumble pad is found in the second by name
and UUID. Once built, the second is kept until the player quits: gilrs 0.11 has
no way to stop its force feedback thread, and dropping the instance leaves the
thread running, so a rebuild would leak another. When no game wants rumble and
no test runs, the rumble effects are stopped and dropped but the thread keeps
sending zero rumble at 20 Hz to each pad. A player that never uses rumble
never builds it, so nothing is sent to a pad. With `REMODEL_NO_RUMBLE` set in the
environment no pad is driven at all (`tools/headless-sway` and `make hidden-play` set it).

Hits rumble: a wall, however light the touch, and another car. The steady
steering force does not, as it would only buzz. `daytona`, `srallyc`,
`indy500`, `stcc`, `overrev` and `sgt24h` have this; a long
scrape along a wall goes down after a second (`indy500`, `sgt24h`). Grass rumbles lightly for as
long as a wheel is on it (not in `overrev`; in `daytona` kerbs too).
Other revisions: `srallycb`, `srallyp` and `overrevb` do the same; the rest
play only what the game sends its wheel.
In `overrev` and `sgt24h` this is the same for every cabinet type (I/O TYPE). `srallyc`'s own
force setting scales what it sends: below its default the pad misses more
crashes, and at 0 nearly all. The rule and the numbers are in
docs/force-feedback.md, section 6.

The **ground rumble** (`daytona`, `indy500`, `srallyc`, `stcc`, `sgt24h`): while
the car moves on grass, or in `daytona` on a kerb, the small motor runs,
stronger with speed and lighter with one side's wheels than with both (`stcc`
and `sgt24h` do not tell the sides apart). It stops on the road (the road itself is
silent), with the car standing, and wherever the other rumble stops. Other games
print an `ff` line saying they have no rumble.
The levels were judged by one person with one pad: tune with `--ff-log FILE`, a
line per game frame with a command (`frame raw=df decoded=[kick:-1.00] now=1.00
motors=strong/weak sink=pad|none|off`, the sign being the push, - left; it works with no pad, and with the
setting off `sink=off`). Rumble stops in the Esc menu (in a network game it
goes on, as the game does), photo mode and the launcher, when a state is loaded,
when the game stands still for 150 ms, when the game ends, on quitting and when
the pad is disconnected.
A pad with no force feedback gets one `ff` line and no rumble. On Linux a pad
needs the rumble effect (`FF_RUMBLE`) and no other; the `ff` line, and the
`Pad` line of Help > Report a problem, end with what it lists (`; Linux lists
rumble, gain`: of rumble, periodic, constant and gain). Tried with one
pad, a DualShock 4 on Linux (see docs/force-feedback.md).

**On a Model 3 board.** The same rows, settings (per set under `model3/SET`
and for all games), `--force-feedback`, `--ff-gain` and `--ff-log FILE` (on
`remodel-play --model3 SET`, and the player's own in a set started from the
launcher), log lines, pad (seat 1's, else the one last used) and Test rumble.
The bytes are those the game writes its drive board at `0xF004_0010`, taken
from the real board model, never run-ahead's frames ahead: with run-ahead on
the rumble comes that many frames after the picture, and nothing is felt
twice. Rumble stops with the menu open, in photo mode and operator mode, on a
reset or a load, when the pad goes, and as the set is left. Sets decoded
(docs/force-feedback.md, "Stage 2 on Model 3"):

- `srally2` and `eca` (`ecau`, `ecaj`, `ecap` too): walls and other cars,
  harder with the blow, and in `srally2` the grass, on the small motor.
  They come from what the game itself knows of them: the force it sends
  the wheel has the road's shake in it on every frame and is not played.
- `dirtdvls`, `harley` (`harleya`, `harleyb`) and `magtruck`: what the
  buggy, bike or truck hits.
- `scud` (all five sets), `daytona2` (and `dayto2pe`) and `lemans24`: a
  vibration held while the game asks (a wall scrape, gravel, grass), and
  short kicks at hits and slides. A vibration that goes on for over a
  second drops to 0.6 of its level.

How these feel is a guess: nobody has tried them with a pad yet. Every
other set has no Rumble tab (the page is Steering and pedals), and with the
setting on an `ff` line says its commands are not decoded; with `--ff-log`
the log then has its bytes as they are (`123 raw=1f,93 not decoded`), to
read them by. A set gets the Rumble tab once it has a protocol
(`romset::games::m3_force_feedback`; docs/force-feedback.md, "Model 3").
`remodel m3-boot SET --ff-log FILE` writes the bytes a run sends (docs/usage.md).

### Wheel force

Experimental: force feedback to a steering wheel, in `indy500` and as previews in `stcc`, `daytona`, `srallyc`,
`sgt24h`, `overrev` and, on Model 3, `scud`, `daytona2`, `lemans24`, `srally2`, `dirtdvls` and `eca` (each turned on by
itself; no real wheel has tried the Model 3 ones), on Linux (with the
Steam Deck) and Windows, not on macOS. **Barely tried on real wheels: one player's G29 on
Windows, with earlier versions, and nobody on Linux.** A powered wheel moves hard enough to
hurt: keep your thumbs outside the spokes, and keep children and pets away from it.

It is off until you turn it on, and there is none
until two things are done: how far your wheel turns has been measured or read from its
driver ([wheels.md](wheels.md#turning-range)), and the wheel has passed a short push test.

- [wheels.md](wheels.md): first, setting the wheel up and measuring how far it turns.
- [wheel-force.md](wheel-force.md): then, for players: which wheels, the first try in order,
  the test, what you should feel, strength, stopping it, what to try when something is wrong, the terminal's options.
- [force-feedback.md](force-feedback.md): how it works inside, its limits and its tests.

`--sound-log FILE` writes every byte the game sends its sound boards, a
line each (`topskatr 3144 1234567890 ae`: set, game frame, bus cycle,
byte; `ctl` for control-register writes). When a sound or a music track
is missing, it shows whether the game sent the command (a DSB2 music
board's track is `ae 10 nn`, docs/hw/sound.md)
or the board lost it.

The translation workers run below the game's threads: a nice of 10 on
Linux, the "utility" quality-of-service class on macOS (which keeps them
off the performance cores the game wants), below-normal priority on
Windows (`jit::lower_priority`); so does `--jit-warm`'s background run.

### Telling the compositor from the GPU

A window that shows 21 fps with the GPU idle is usually waiting in the
surface acquire, for the compositor to hand a swapchain image back.
`--present fifo|mailbox|immediate|auto` (the `REMODEL_PRESENT` variable
does the same; the flag wins) picks the present mode where the surface
offers it: `fifo` is vsync and waits for the compositor, `mailbox` and
`immediate` do not, `auto` (the default) is vsync, relaxed where offered.
Run the same spot under `fifo` and `mailbox`: if `mailbox` runs at full
speed and `fifo` stalls, it is the compositor's buffer handling (try
windowed against fullscreen, which can change whether it scans the window
out directly), not the GPU. With `--perf-log`:

```
surface       Fifo, frame latency 2 (swapchain images: not reported by wgpu; Vulkan asks for 3, within the surface's range), 1280x720, windowed; GPU timing on
[    1.3s] surface       1916x1052, windowed (was 1280x720, windowed); frame latency 2
[    1.3s] gap           daytona frame 4: redraw 28.6 ms after the last (1.6 refreshes); ms: present 0.2, drawing 19.8, event loop 0.1, emulation 8.0, other 0.5, gpu 26.4; mostly drawing; while: the game is fading in, just started
[   10.4s] status        exact speed · 100% speed · 55 fps ... · acquire waits over a refresh: 0 (max 1.8 ms) · GPU 12.98 ms mean, 20.68 ms max
```

The `surface` line is printed at startup and whenever the window's size or
fullscreen state changes. `acquire waits over a refresh` counts, in each
status window, the redraws whose surface acquire took longer than one
refresh. `gpu N ms` in a `gap` line and the `GPU time per frame` of
`draw phases` and `status` are the GPU's own time from the frame's first
pass to its last (timestamp queries, read back a few frames later without
waiting; not the acquire or the present, and including any idle between the
frame's submissions). If the adapter has no timestamp queries, a
`gpu time      not available` line says so. A `gap` line's `gpu` figure is
of the frames drawn in the gap when their results are in, else the longest of the last
three measured, marked `the last frames measured`.

### The renderer's time and memory

With `--perf-log` the draw thread says where a draw's host time goes and
what the renderer holds on the GPU:

```
[  301.6s] draw phases   300 draws, ms each: draw 6.66 (shading 0.83, build 1.15, place 1.14, layers 0.41, 3d prep 1.69, 3d buffers 0.23, 3d pass 0.02, rest of the frame 0.28, submit 0.54); 2D layers reused in 132, the 3D layer in 0
[    2.1s] gpu memory    357.1 MB allocated, 371.6 MB reserved; 3d aux a 63.8 MB; 3d aux b 63.8 MB; history a 63.8 MB; history b 63.8 MB; 3d depth t 31.9 MB; 3d layer t 31.9 MB; bloom level 23.6 MB (x5); ...
```

`draw phases` (every 300 draws; the example is Sega Rally at 4K with
`--temporal taa --bloom 100 --depth on --shading pixel`): the whole draw,
then `shading` (smooth shading's lighting of the frame; nothing for a
repeat), `build` (the display list into polygons), `place` (the HUD's
polygons moved, the polygons sorted, clipped and placed on the screen; with
the HUD at the edges also the tile planes of a new frame, see below),
`layers` (the 2D tile layers on the CPU, or found the same as the draw
before's, then only compared; the counts say how often, and how often the
whole 3D layer was kept), `3d prep` (vertices and the polygon table), `3d
buffers` (their buffers and bind group, pipelines), `3d pass` (encoding the
render pass: draws are batched, so it is small), the rest of the frame
(temporal resolve, bloom, 2D uploads, the compose pass) and `submit`. They
are CPU time of the draw thread: the GPU's own time shows as `submit` or
the surface wait growing when it falls behind. `gpu memory` comes from the
driver allocator's own accounting (wgpu's `generate_allocator_report`, so
Vulkan and DX12; not the browser): bytes in live allocations by label, and
`reserved`, the memory blocks they sit in, which is what the process holds
(add some 50 MB of the driver's own: `nvidia-smi --query-compute-apps=pid,used_memory
--format=csv`). It is printed at the start and when the allocations move by
16 MB (or 5%, from 8 MB), or the set of named buffers of 4 MB or more changes (egui's textures and
wgpu's staging buffers come and go on their own and don't count), so after
a change of settings but not every few seconds.

**Drawing a repeat.** A display faster than the game shows each game frame
more than once. With the same frame, view and settings, and with none of
textures from a pack, a look, smooth shading, photo mode or temporal
anti-aliasing, the renderer keeps the 3D layer it drew and only composes
the picture again (`Drawn3d` in `crates/gpu/src/lib.rs`): on a 160 Hz display with smooth
motion off that is about two draws in three. The redraws and the presents
come as before. `3d pass` is then 0.

**Pipelines ahead of their use.** The renderer builds a GPU pipeline the
first time a setting needs it, and with a driver that has not seen it
before that can take over a tenth of a second. Where a draw would need it
only later (smooth shading's pipelines, at the first lit frame; a texture
pack's, at the first replaced texture) it is built on a thread of its own
when the setting changes or the game starts (`Renderer::warm`,
`crates/gpu/src/pipes.rs`); what the first frame needs starts at
once, side by side, and the rest at the draw after; a draw that needs one
sooner waits for that build and does not start a second. With a cold
driver cache `srallyc`'s first lit frame (1363 of the coin-start run)
took 158 to 525 ms to draw on a laptop's integrated GPU and 363 to 449 ms on its
NVIDIA one, and 8 to 41 and 14 to 32 ms with it (four rounds each). There is no pipeline cache file: wgpu
offers one only on Vulkan, whose drivers keep their own (a second start
builds everything in 1 to 7 ms here).

A hidden window gets a redraw a second under vsync (on Wayland with the
NVIDIA driver the compositor does not hand its swapchain images back at
all, so the acquire times out; the player skips those draws and configures
the surface again at most every 15 seconds, where it used to do so at each
miss, which left a swapchain's worth of shared memory behind each time:
about 100 MB a second until the kernel killed the player). A bounded run
(`--frames`) is for checks and measurements, not for watching, so it
presents in mailbox mode and does not wait for the compositor. To time
drawing without a visible window otherwise, `--present immediate` (or `mailbox`;
the `REMODEL_PRESENT` variable does the same) sets that present mode where the surface offers it: the game then runs at its
pace and redraws as fast as it can (most of those are repeats of a game
frame; see "Drawing a repeat"). The draw times
are then those of a draw with warm caches on an idle GPU: not what a
vsynced 4K window pays when the GPU is the slower side.

What it costs (Top Skater in a race, an 1800x1350 window, the development
desktop under `REMODEL_PRESENT=immediate`; ms of the draw thread per
draw, medians of a minute's `draw phases` lines, the machine shared with
other work, so a few tenths either way). About 87% of those draws repeat a
game frame, which is what a window drawing far faster than the game does,
and what smooth motion's in-betweens share with them: the same tiles and
palette, so the 2D layers are reused (the 2D layers changed on every new
game frame of the race: those draws cost what they did).

| settings | before | after |
|---|---|---|
| default | 2.9 (layers 1.4, build 0.7, 3d prep 0.3, rest 0.5) | 1.0 (layers 0.2, build 0.4, 3d prep 0.15) |
| `--temporal taa` | 3.5 (3d prep 0.9) | 1.5 (3d prep 0.5) |
| `--temporal 50` | 3.9 (3d prep 1.1) | 1.2 (3d prep 0.4) |
| `--shading pixel` | 4.5 (build 1.9) | about 2.9 (build 1.5) |
| Sega Rally, 4K (3840x2160), `--temporal taa --bloom 100 --depth on --shading pixel` | 7.7 (build and place 3.3, 3d prep 1.7, layers 1.55) | 6.7 (shading 0.8, build 1.15, place 1.15, 3d prep 1.7, layers 0.4) |

`layers` is `video::layers_2d`, a CPU rasteriser of the tile planes at the
game's 496x384 whatever the window: 1.4 ms a call (the planes 0.95, HUD
placement and shifts 0.3, widening 0.1, RGBA 0.15). `3d prep` is the vertex
and polygon table; temporal's is dearer for the previous positions and the
thin-polygon test. `3d pass` is nothing (the polygons are batched into a
few draws): the encoding is not where the time goes, and no draw waited
for the GPU at these sizes (`submit` 0.1 ms; `device.poll`, buffer maps and
read-backs aren't used while playing). Bind groups and buffers are
made each draw (`3d buffers`, 0.1 ms): not worth pooling.

What the process holds on the GPU (nvidia-smi; the allocator's reserved
memory in brackets), same window and race:

| settings | before | after |
|---|---|---|
| default | 249 MiB (192 MB) | 91 MiB (34 MB) |
| `--aa 8` | 505 MiB (448 MB) | 169 MiB (111 MB) |
| `--aa 4 --depth on` | 505 MiB (448 MB) | 169 MiB (111 MB) |
| `--temporal taa` | 507 MiB (448 MB) | 170 MiB (111 MB) |
| `--temporal 50` | 251 MiB (192 MB) | 138 MiB (79 MB) |
| Sega Rally, 4K, `--temporal taa --bloom 100 --depth on --shading pixel` | 555 MiB (448 MB) | 483 MiB (372 MB) |

(About 55 MB of each is the driver's own, which none of this reaches. The
rest scales with the window, as below: these windows are 2.4 million
pixels, a 4K one has 3.4 times that.)

Where memory goes, for a window of `W x H` pixels:

- the 3D layer: 4 bytes a pixel; with `--aa 4|8` also the multisampled
  image (16 or 32 bytes a pixel; cleared, resolved, never read back) and
  with `--depth on` the depth buffer (4 bytes a sample: 16 or 32 with
  multisampling);
- temporal anti-aliasing: the 3D layer and the aux target at the internal
  size (`--temporal 67` is 0.45 of the pixels) and two of each of aux (8
  bytes a pixel, internal size) and the history (8 bytes, output size):
  about 36 bytes a pixel at `taa` (4K: 300 MB); the multisampled targets
  are not allocated;
- bloom: its chain of half, quarter, ... sizes at 8 bytes a pixel: about
  2.7 bytes per pixel of the 3D layer;
- the game's render RAM, 7 MB, and the 2D layers (1 MB each);
- texture packs: images and material maps up to the budget
  (docs/texture-packs.md), tile atlas.

What was wasted, and is fixed:

- the allocator's blocks: wgpu's defaults hold 128 MB of device and 64 MB
  of host memory before the first texture and grow in blocks up to 256 MB;
  the player asks for blocks of 4 to 8 MB and a block of its own for a
  texture larger than that (192 MB reserved became 34 at the default
  settings, and the 448 MB of an 8x multisampled window 111);
- targets kept after the setting that wanted them was changed (the 3D layer
  and multisampled and depth targets after temporal anti-aliasing replaced
  them, temporal's after it was turned off, bloom's levels): a kept texture
  unused for 120 frames is dropped;
- the multisampled colour and depth targets are cleared at the start of
  their pass and discarded at its end: they are marked transient, which on
  Apple GPUs makes them memoryless (the 8x multisampled target of a 4K
  window is 265 MB there, and none now; elsewhere it changes nothing);
- the 2D layers (and their two uploads): the tiles and palette of the draw
  before's, the view and the 3D the same (a repeat, a smooth motion
  in-between, a HUD that didn't change) are not rasterised and uploaded
  again (`Renderer::layers_cached`). An in-between cost 1.4 ms of that on
  this machine, of the roughly 4 ms a draw costs on an M3 Max (not measured
  there);
- the tile planes were worked out twice a draw with the HUD at the edges in
  a game whose HUD has 3D parts (Sega Rally): once for the layout that moves
  the HUD's polygons (`HudLayout`), once for the 2D layers; they are shared
  now (`Planes`), and kept while the tiles and palette are the same. That
  was 0.95 ms of every draw of such a game at any window size.

Ideas not done:

- the history in a 4-byte format (R11G11B10 float) would halve temporal's
  history (4K: 66 MB) but rounds the colour, so the picture changes;
- aux and history ping-pong in place where the resolve reads each pixel
  once before writing it (it reads neighbours: needs a copy of a tile);
- `layers_2d` itself, 1.4 ms of the 2.9 of a draw of a new game frame
  (the planes 0.95), is a CPU rasteriser of the tile planes at the game's
  496x384; as a compute or fragment pass over the tile RAM on the GPU it
  would leave the draw thread (about half a core at 120 Hz with smooth
  motion, where every other draw is an in-between, which now reuse the
  layers), and cost the GPU a few microseconds; a change that can't alter
  the picture but needs the tile planes' rules (modes, splits, priorities)
  written in WGSL and checked against the CPU's (`tile_planes_check`);
- the vertex and polygon table of a repeated game frame kept (the stream,
  the RAM version and the view the same): `build` and `3d prep` (0.6 ms)
  would go for repeats; they are few at the display's rate with smooth
  motion off, and an in-between has geometry of its own;
- smooth motion's in-between is `geometrizer replay` plus `build` and
  `3d prep` of a whole frame: the polygons interpolated on the GPU from
  both frames' (a vertex shader, the vertices uploaded once a game frame)
  would take the in-between's CPU cost to about nothing, and is the
  largest saving there is for 120 Hz (`build` 0.7 + `3d prep` 0.3 + the
  replay);
- the hand-over copy (1 MB of tile RAM every frame, render RAM only when
  its version changed) is on the game's thread.

### What a frame costs

`make frame-cost GAME=` runs a game's scripted input with no window and
draws every frame at 1080p: emulation, the geometrizer, the draw on the
CPU and the GPU's own time, by blocks of frames and for the worst frames,
the pipelines each built, and how often the game drew a new picture.
`COST_OPTS` sets the picture (`render=50`, `aa=4`, `temporal=100`,
`shader=arcade-crt`, `look=comic`), `hash=N` hashes every Nth picture to compare two
builds, `warm=off` leaves the pipelines to the first draw that needs them
and `csv=FILE` keeps every frame.

GPU milliseconds a frame, frames 2400 to 3000 of the scripted runs, 1080p,
Default settings, on a laptop's integrated GPU (a shared machine, whose GPU
clock moves with its load: compare the two columns, not the games), before and after the texture filter stopped
reading each texel's word twice (the same pictures, bit for bit):

| Game | Before: median | p99 | After: median | p99 |
|---|---|---|---|---|
| `daytona` | 9.8 | 14.6 | 6.2 | 8.7 |
| `zerogun` | 15.6 | 18.9 | 9.6 | 11.3 |
| `fvipers` (two runs) | 5.0, 8.9 | 10.7, 12.4 | 5.6, 5.6 | 7.3, 7.3 |

And by setting, `daytona` at 1080p unless said (the medians of 24 frames
from 2400): Default 6.1 (720p 3.0, 1440p 10.4, 4K 14.6), 75% internal
resolution 2.4, 50% 1.6, Sharp 5.3, the former CRT style 8.5, Smooth modern 12 to 14, Comic
15.5. So on an integrated GPU of this kind Default holds 60 at 1080p, Smooth
modern and Comic are at the limit, and a lower internal resolution is
what buys room. An NVIDIA laptop GPU takes 0.6 ms for Default and 2.0
for Smooth modern or Comic. `make perf-check` measures the same on another
machine (`docs/usage.md`, "Performance check").

The screen filters on an NVIDIA desktop GPU, `daytona` frames 2400 to 2700 with
4x anti-aliasing and mipmaps, each picture drawn 10 times running
(`draws=10`, so the GPU does not drop its clock between), GPU milliseconds a
draw, the median of three runs:

| Picture | 1080p | 1440p | 4K |
|---|---|---|---|
| filter Off | 0.28 | 0.13 | 0.38 |
| the former CRT look at 60 | 0.43 | 0.62 | 0.93 |
| Arcade CRT | 0.98 | 0.58 | 0.84 |
| Studio CRT | 0.40 | 0.65 | 0.79 |
| Lines only | 0.33 | 0.56 | 0.65 |
| Game pixels | 0.46 | 0.57 | 1.22 |

At 1440p and 4K Arcade CRT costs no more than the former CRT look. The
1080p runs scatter with the GPU's clock (Arcade CRT 0.42, 0.99, 0.98; the
former look 0.38, 0.89, 0.43), so they settle nothing finer than that both
are under 1 ms. An integrated GPU's figures are in docs/enhancements.md, "Screen filters".

### Run-ahead cost

Measured with `make run-ahead-profile GAME=g RUN_AHEAD_FRAMES=n` (the
CLI's `run-ahead-profile`: the player's loop headless, 1,000 frames after
3,000 of a coin-start run, interpreted i960, native geometrizer on its
thread, 16-core desktop, each figure the mean of two runs; run-to-run
noise is about 10%, more for `lastbrnx`). Milliseconds per shown
frame:

| Game | Run-ahead | Real frame | Geometrizer wait | Copy | Frames ahead | Total |
|---|---|---|---|---|---|---|
| `srallyc` (2A) | 0 | 8.2 | 0 | 0 | 0 | 8.2 |
| | 1 | 8.4 | 0.5 | 0.9 | 8.6 | 18.4 |
| | 2 | 8.4 | 0.5 | 0.9 | 17.3 | 27.1 |
| `lastbrnx` (2B) | 0 | 14 | 0 | 0 | 0 | 14 |
| | 1 | 14.2 | 1.7 | 1.0 | 14.5 | 31.4 |
| | 2 | 14.3 | 1.7 | 1.0 | 30.7 | 47.7 |
| `vf2` (2A) | 0 | 6.8 | 0 | 0 | 0 | 6.8 |
| | 1 | 7.0 | 0.5 | 0.8 | 7.2 | 15.5 |
| | 2 | 6.8 | 0.5 | 0.8 | 14.3 | 22.4 |

Drawing is extra, once per shown frame whatever the run-ahead: 2 to 4.6
ms (Original, the three games) and 8 to 10.5 ms (4 to 8 sample
anti-aliasing 8, temporal anti-aliasing and fine pixel shading), on the
same thread as the emulation (a `--run-ahead 0` player run on an NVIDIA
desktop GPU, default window; the figure includes waiting for
the GPU). With the heavy settings `srallyc` needs 7.7 + 8 ms before
run-ahead adds anything, which is why the player drops run-ahead there.
(That was before the draw thread: now the drawing runs alongside the
emulation, above, "The frame loop".)

What the numbers say:

- **Run-ahead N costs N + 1 game frames plus the copy.** Copy and waits
  are 1.3 to 2.7 ms of it (3 to 9% at run-ahead 1); the frames dominate.
- **Nothing is thrown away except the frames themselves.** The shadow's
  frames are never drawn (only the last is), its sound commands are
  dropped before any board runs (the sound boards belong to the player and
  are fed from the real machine only) and the real machine's frames are
  not drawn. What the shadow does repeat is the geometrizer (worker busy
  0.4 ms `srallyc`/`vf2`, 1.6 ms `lastbrnx` per frame, on its thread; it
  shows as the wait columns).
- **The copy is already dirty-tracked** (per memory, `CopyMarks`): it
  moves 3.4 to 3.6 MB of a 24.3 MB (2A) or 16.5 MB (2B) save state, the
  same every frame (the buffer and tile RAMs the game rewrites each
  frame), in 0.8 to 1.0 ms. A save and load would be 6 to 9 ms and 2 to
  4 ms.
- **Most of a game frame is the i960 waiting.** The poll loops the games
  wait for the next frame in (`srallyc` 0x5A379C, five instructions;
  `lastbrnx` 0x73F4, four; `vf2` 0x10F98, two) were 105 to 126 thousand of
  each frame's 145 thousand i960 instructions over the 3,500 frames run
  (72 to 87%; a hot-spot sample of one frame says the same) and, timed
  per pass of the loop, 6.1 ms of `srallyc`'s 8.2 ms frame, 3.6 of
  `vf2`'s 6.7 and 4.6 of `lastbrnx`'s 13 (the 2B runs its SHARC per
  instruction in the loop too, so less of it is saved there).
  `docs/games/srallyc.md` says 18%: that was not what this build does in
  attract mode or a scripted race (frames 4,000 to 5,000).
- **Inputs change rarely, for digital controls.** The coin-start fighter
  script (a punch and kick pulse every 30 frames) changes the inputs on
  13.4% of frames (`lastbrnx`, `vf2`). A person at a fighter presses
  and releases a few buttons a second, so 7 to 15% is a fair estimate (not
  measured). The keyboard's wheel is a full-lock switch, so it changes
  only on presses; a gamepad's analogue stick changes on most frames while
  steering (estimate), where an unchanged-input path would not hold.

Ranking, by expected saving:

1. **Idle skip** (option 4): 35 to 75% of every frame, run-ahead's or
   not, for all three games, and it multiplies with everything below (the
   shadow's N + 1 frames shrink too). It must keep the instruction count,
   bus time, timers, the TGP and, on 2B, the SHARC running through the skipped
   passes to keep the state hash, so it is per loop, to the poll's own
   exit (vblank status). Expect `srallyc` run-ahead 1 from 18 ms to about
   7 and `vf2` from 15.5 to about 8; `lastbrnx` from 31 to about 20.
   **Done** (`docs/idle-skip.md`), and it came in as expected; below.
2. **Unchanged-input fast path on two threads** (option 1): with the
   inputs as the last frame's the shadow runs one frame and the real
   machine runs its own frame at the same time, so a frame costs about
   one game frame of wall time (and no copy) instead of N + 1. At 13%
   changes, run-ahead 1 on a fighter goes from 2.1 frames to about 1.2,
   run-ahead 2 from 3.1 to about 1.4. On analogue steering it saves
   nothing. Worth it for the fighters (the games that offer run-ahead 1
   with typically digital controls); needs two free cores, and a
   determinism test.
3. **Overlap drawing with the next emulated frame** (not on the list):
   2 to 10 ms a frame on the main thread, which the heavier presets make
   as large as the emulation; the GPU work of frame n can run alongside
   frame n + 1's emulation. Saves up to the draw time. **Done**: the
   drawing is on its own thread, above, "The frame loop".
4. **Skip work in the ahead frames** (option 2): drawing and sound are
   already skipped. The geometrizer can't be skipped without diverging
   the shadow (its output feeds polygon RAM and the lists), so what's left
   is the wait columns, 0.5 ms (1.7 on `lastbrnx`), by starting the copy
   earlier or keeping the geometrizer's frame off the copy's path: 3 to
   6% of run-ahead 1.
5. **Cheaper save and restore** (option 3): the copy is 0.8 to 1.0 ms of
   15 to 31, 3 to 5%, and already moves a seventh of the state. Not worth
   more.

**With the idle skip** (2026-11-13, the same runs, same machine;
milliseconds per shown frame, the total with the waits and the copy,
which didn't change; before: the build before the skip):

| Game | Run-ahead | Real frame before | after | Total before | after | Skipped |
|---|---|---|---|---|---|---|
| `srallyc` | 0 | 8.0 | 2.7 | 8.0 | 2.7 | 80% |
| | 1 | 8.3 | 2.8 | 18.1 | 6.9 | |
| | 2 | 8.3 | 2.8 | 26.7 | 10.1 | |
| `lastbrnx` | 0 | 13.8 | 8.6 | 13.8 | 8.6 | 78% |
| | 1 | 13.6 | 8.7 | 29.7 | 20.2 | |
| | 2 | 13.5 | 8.8 | 44.8 | 30.5 | |
| `vf2` | 0 | 6.7 | 3.5 | 6.7 | 3.5 | 72% |
| | 1 | 6.9 | 3.5 | 15.2 | 8.4 | |
| | 2 | 6.9 | 3.5 | 22.8 | 12.3 | |

Run-ahead 1 now fits a 17.4 ms frame on all three, and run-ahead 2 on
`srallyc` and `vf2`. Less is saved on `lastbrnx` (2B): its copro SHARC
still runs through the skipped passes, five steps for each i960
instruction credited.

## The launcher

**F11** (on a Mac also **Ctrl+Cmd+F**, which its texts name) switches full
screen and a window. The launcher and its Settings keep
a shape between 4:3 and 2.4: in a taller or wider window they stand in the
middle at the nearest of those, and the sky, the floor and the bars' fill run
on to the window's edges. A running game uses the whole window. The window is
not made smaller than 854x480 (a tiling window manager may still size it as it
likes).

The start screen, when no game is given, and from the menu's "Back to
games". It lists the games found in the ROM folder (never the sets that
aren't there), one card a title.

System > Launcher > **Launcher look** (`launcher_look = three-inks`): **reModel**
or **Three inks**, changed at once. Three inks draws the same launcher and
menus flat, in navy, red, yellow and cream, with its own posters. Its horizon
is a floor, hills and sun printed in halftone dots, in inks that change with the
kind of game; the other places and pages stand on the same scene printed faintly,
and it follows the **Horizon** setting below. A game with no
bezel of yours gets one printed in the same inks ([launcher-looks.md](launcher-looks.md)).


The launcher has four places, named on plates along the top: **Showcase**,
**Library**, **Together** and **Settings**. LB and RB (Q and E) go one along, as
does a click on a plate; only the place you are in shows, and the next one
slides in as you go. In Settings LB and RB change its tabs, and LB on the first tab goes
back to Together; B and Start return to where you came from. Which of Showcase
and Library you were in is kept (`view = wall` for the Library) for next
time.

**Together** says who is hosting on your network. Host or join there, or open a
game and choose Play together.

**The horizon.** Showcase and the Library stand on the wireframe floor and hills.
It slides a step with each game, takes the colour of the game's kind (racing
cyan, fighting red, shooting amber, sports green; the focus stays cyan) and,
7 seconds after the last press, eases to a stop, after which it asks for no
redraws. Settings > System > Launcher > **Horizon**: Moving (the default), Still
or Off (`horizon = still` in `play-settings.txt`); with Menu motion reduced it
is still.

### Starting a game, and coming back

A on a game grows its picture (the running preview, else its cover) to the
screen. A start from power-on then holds it under "Starting NAME" while the
board starts up (black and blue screens, its checks, its settings text) and
fades to the game at its first picture: a warning notice, a logo or a safety
screen already counts. This takes from half a second (`stcc`) to 13 seconds
(`desert`, `rchase2`). The horizon runs towards you behind the picture (still
with Menu motion reduced or Horizon Still, black with Horizon Off), and after 4
seconds a thin line says how much of the wait is over. In Three inks the picture
stands in its paper mount on Showcase's ground, in the game's inks, and the words
on a slip with the line along its foot. It is only drawing: the
game runs from its first frame, and its sound is as it is (the boards are
silent until the picture comes, but for a click in a few). A, Start, a click, a
touch or Enter lifts the cover at once, and that press does not reach the game;
every other press does. Opening the menu or the operator
test mode takes the cover away, and it never stays longer than 20 seconds,
but for a game whose first picture comes later (`getbass` and `bassdx`, at
some 23 seconds): that one is covered to its picture's time and 5 seconds
more at most (`starting::limit`, both boards' one rule).
Settings > System > Launcher > **Start-up screens**: Covered (the default) or
Shown (`startup = shown` in `play-settings.txt`). Continue and a loaded save
have no start-up to cover. The frame each game's first picture comes at is in
`crates/romset/src/games/first_picture.rs`; a network game is not covered.

A Model 3 set starts the same way, by the same code: the cover is the player's
(`starting`), drawn by `start_cover` over the set's picture with the horizon
behind it, laid out in the player's egui (whose textures the launcher's picture,
the set's still where the Showcase shows one, is in) and painted by the set's
session between its picture and its menu (`m3::Session::redraw`). One rule
(`starting::wait`) says what each board's start waits for, and one
(`starting::Lift`, `starting::lifts`) which presses lift it. The one part that
is the set's own: its session reads its own pads, so it is told whether a start
is held and tells the player when A or Start lifted it. Every ready set has its
first picture in the table (2026-12-28); the linked racers' are from a new
cabinet set to stand alone, as the player sets one. `scud` waits for its
licence notice at 390, its Japanese versions for their warning at 225.

Leaving a game shrinks its last picture back to where the launcher shows it,
and "Your place is kept" stands at the header's right to
say that Continue will come back to it, only when the state was written. With Menu motion reduced, both only fade.

### Together

Three bands. **On your network** has a card for each game hosted there: its
poster, who hosts it and the places left; A joins (the game's Play together
panel, on Join). A game with every place taken is listed and can't be joined;
nor can one hosted by another version of reModel or one you don't have, and
its card says which. While Together is open it looks by broadcast as well as
mDNS ("Finding hosts and names").
**Host a game** is a row of posters, the games that link over a network (A: its
lobby). **Two on this screen** is a row of the games for two here (one
cabinet: the Players screen; a linked game: the panel, on 2 players). Up and
down go between the bands, left and right along one; each keeps its place. The
row you are on is large and its heading names the game. The mouse
wheel goes along the row under the pointer; a click lights a card or poster
and brings it in, and a second one chooses it.

A host that appears doesn't move the focus (the first time Together opens with
a game to join, the focus starts on it). If the chosen host goes, the focus
goes to the nearest card, or to Host a game. With nobody hosting, the top band
is one line, and Up stops at Host a game.

### Menu sounds

The launcher and the menus answer presses with six short sounds (moving,
changing place, choosing, going back, a press with nowhere to go, starting a
game), made in code (`menusound.rs`), on a stream of their own to the default
output. A running game makes none; its menu does. Settings > Sound > **Menu
sounds**, in the launcher or over a game, turns them off (`menu_sounds = false`);
`--no-sound` and a machine with no output leave them unheard.

### Showcase

**Showcase** shows one game at a time. Its picture is in a screen under the plates, at
4:3, with a thin plain edge; no bezel is drawn here. The picture's own edges
light the space round it, the floor under it and the near sides of the
posters beside it (the picture itself is never tinted or covered, and the
light is eased and rate-limited as the surround's is, so it can't strobe).
The games before and after stand at its sides as posters, turned toward you:
two a side on a 16:9 or wider window, one on a narrower one. Until the
preview runs, the game's poster stands in the screen, and a thin line along
the screen's lower edge fills while a first preview is being made; the
picture then opens onto it. While it loads the screen is not still: a wire
mesh in the game's colour lies over the poster (in Three inks, a screen of
printed dots) and rings pass through it, from a quarter of a second in, so a
quick preview shows none; the title stays clean on top. The picture opens
from each square or dot, the middle first. A game with no preview keeps its
poster under the still pattern, labelled "No preview". The game page's
picture does the same. Under reduced motion the pattern is still and the
picture is swapped in; Horizon Still or Off leaves it moving, since it says
something is loading. Left and right hand over: the screen
turns away into its poster while the next swings round to the front (420 ms,
shorter when you press quickly). Under reduced motion nothing travels.

Under the screen are the title, the board, year, kind and controls, and, for
a game that has one, a drawing of its cabinet. At the right is where you left
off ("You left off 2 hours ago", with that save's picture) and the version,
with its arrows. The hint bar stays. The preview starts half a second
after you stop on a game, so stepping quickly through them starts none.

Posters can be replaced by your own, chosen on the game's page (the
**Cover** tab, see [covers](bezels-reference.md#covers)). A title is lettered onto
reModel's own posters, and onto yours only if you ask. reModel has a cabinet drawing for
every game (a general upright for Dead or Alive, Dynamite Baseball 97, Pilot
Kids and Zero Gunner, whose own cabinets have no confirmed source); a game
without one would have its title at the edge. `cabinets/<set>.cab.json` or `cabinets/<kind>.cab.json`
(`wheel`, `gun`, `stick`, `twin`, `bars`, `board`) in the data folder
replaces reModel's. The format is in `crates/play/src/drawing.rs`.

**The Library** is every game at once, as large as fits, in A to Z order, each
poster with its title. A tile is never narrower than 110 of the screen's own
pixels, so that the title can be read: where not every game fits, the Library
scrolls by rows, the next row's edge in view. Above are the filters
(All; Recent, once something was played; Racing, Fighting, Shooting and Sports
for each kind there is a game of). Where the games span two boards, **Filter**
at the right (View on a pad, F on a keyboard) opens a panel to tick boards in,
with how many of the games above each has; what is ticked stands beside the
button, and a click on it, or B with the panel closed, clears it. Under it, the chosen game's name, board, year, kind and versions. The
first time, before anything has been played, the launcher opens here.
The filter is the Library's alone: Showcase always has every game. Going to a
Library that leaves out the game you were on, the next one by title is chosen and
the header says which; go back without moving and Showcase has yours again.

| | Showcase | Library | Keys | Mouse |
|---|---|---|---|---|
| Move | left, right: the game; up, down: the version | D-pad: the tile | arrows | click a tile or a poster; wheel; the version's arrows |
| Play from the start | A | A | Enter | double-click the picture; click the chosen tile |
| The game's page | X | X | S | the hint bar |
| Continue the last game played | Y | Y | C | the hint bar |
| Places | LB, RB | LB, RB | Q, E | the plates |
| Filter | | LT, RT | [ ] | the sub-tabs |
| Settings | Start | Start | Tab | the hint bar |
| Back | B: quit (asks) | B: all games, then quit (asks) | Esc | the hint bar |

**Button names.** These pages name buttons as an Xbox pad does. With a
PlayStation pad the screen shows its own, by place: Cross for A, Circle for
B, Square for X, Triangle for Y, L1 R1 for LB RB, L2 R2 for LT RT, Options
for Start and Share for Back (View). The caps, and the pad drawn on the
Controls and game pages (sticks side by side), follow the pad used last.
Steam Input shows a PlayStation pad as an Xbox one, so under it they stay
Xbox's.

A always starts the **chosen version** from power-on (**Play** in the hint
bar), and keeps the place you had left as "Before that". To go on from it,
open the game's page (X, then A on **Continue**): the newest of where you left
off, the quick save and the slots of that version. A place this
version cannot load is never started over unasked: A opens the game's page
with the reason (the hint says **Game page**), on that save. Y continues the last game
played, from anywhere; its hint names the game.

The page is described below ("The game page"); from it, B
returns to the view, filter and game you came from. A game hosted on your
network is named at the right of the top bar: click it, or press J, to join.

**The game page.** X (S), **Game page** in the hint bar, opens
it from Showcase or the Library. The picture grows from Showcase (or the
tile) into the top left without starting the preview over, the horizon and the
picture's light stay behind it, and B takes it back where it came from. Beside
it: the title, board, year, kind and controls, then buttons: **Continue** (only
when there is a save of the chosen version to go back to; greyed when this
version cannot load it) and **Play from the start** (just **Play** without it),
so A after X always starts something; **Play together** as below, and
**Game settings**. Under them the **Version**, stepped left and right where the
title has more than one; the **Players** row ("Just you" and the device in
use, or "2 players"), which opens the Players page ("Players", below); when you left off, when you last played it and for how long (a line with
nothing behind it is left out); and the cabinet's drawing.

Below is a shelf with four tabs, turned with LB and RB (Q and E):

- **Saves**: a row of pictures, one per used state, with its time and version;
  A starts from it. One this version cannot load says which reModel made it.
  With none, it says how to make one.
- **Controls**: what a gamepad's buttons, sticks and triggers do as the game
  comes (on a drawing of the pad in a wide window, as a list in a narrow one),
  and **Change controls**.
- **About**: how long you have played it, then what it is, how many can play
  and how, and, for a version other than the title's main one, what sets it
  apart. How far each title is stays in [status.md](status.md).
- **Cover**: the covers to choose from, as pictures in one row: ours first,
  then the pictures in the covers folder, then your photos of the game, each
  with where it is from; the one in use says **In use** and has the focus. A
  puts the lit one on at once. **More, title and fit** (the last tile, or Y)
  opens the Cover page ([covers](bezels-reference.md#covers)). With none of
  your own it says where to put them; a chosen picture that is missing or
  cannot be read is named above the row, and ours shows. The picture style
  and the bezel are in Game settings.

The hint bar says A with what is focused, LB RB **Section** and B **Back to
games**, and Y continues only this game (on the Cover tab Y is **More, title
and fit**; C on a keyboard). A file that cannot be read is
named beside the picture and Play is greyed out.

**Your name**, under Play together and in the lobby of a game you host, is what others see in a network game, up
to 16 characters. With a keyboard or mouse you type it in its row (Enter
keeps it, Esc drops it). A on a pad brings up an on-screen keyboard: QWERTY
with a row of digits, a page of symbols and one of accented letters.

| Pad | On the on-screen keyboard |
|---|---|
| D-pad or left stick | move, round at the ends of rows and columns; holding repeats |
| A | type the lit key |
| B | leave, keeping the old name |
| X | delete |
| Y | space |
| LB | capitals (the other case than would come by itself) |
| RB | the next page of keys: letters, symbols, accents |
| Start | Done |

The old name starts selected: the first letter replaces it and Delete clears
it. The first letter, and one after a space, is a capital by itself. An empty
name is saved as the default name. While it is up, a real keyboard types
straight into it (Enter is Done, Esc leaves), and the keys take the mouse and
touch.

**Play together** is there only for some games. For a game with a second
player's controls on one cabinet (Virtua Fighter 2, Dead or Alive, the
light-gun games, ...) it opens the Players page, setting who plays. For a title that links (the
Link play games below) it opens a list:

- "On this screen" with 2, 3 or 4 players (each opens the Players screen for that
  many machines, whose Start plays), "Over the network" with Host a game
  and Join a game (the network panel's flows, "Network link play"), and the
  player name. Greyed out, "Not for this version", when the chosen version has
  link play off (its program has no link play, or its settings record has not
  been checked against the title's).

A game hosted on your network ("Sam is hosting Daytona USA · 1/4", **Join**,
key J) opens the page of that game and version at **Play together** with the
join to that host focused.

**Versions.** A title has one card however many releases of it are in the ROM
folder (docs/variants.md): the parent set, and its variants (another
revision, region, prototype, hack or board, each a thin manifest over its
parent's in `crates/romset/src/games/variants.rs`) whose chips are there.
A variant whose ROMs are missing is not listed. The page's Version row steps through every one (the parent by
its own label, "Export" or "Rev C", then revisions, regions, other boards,
prototypes, hacks), hacks and prototypes included and tagged; an older
`show_hacks` line in the settings file is ignored. The version chosen is the one
Play, Saves, Play together and the live
preview use: it has its own EEPROM, save states, resume state, settings and
bindings (all keyed by its set id, never the parent's: `out/topskatrj/` and
`out/topskatr/` don't touch; the settings and bindings of a variant that has
none of its own are read from its parent's until the player changes something
for the variant, which writes the variant's own files), its own title and its own attract frame. The
choice is kept per title in `play-settings.txt` (`version.topskatr =
topskatrj`) and Continue (Y) resumes the version last played. A version
chosen that is no longer installed falls back to the parent.
`--game topskatrj`, `make play GAME=topskatrj` and
`remodel --game topskatrj` take a variant like any set. A save state records
its variant and is refused by another with a message naming both ("this save
state is from another version of the game: it is for Top Skater (Japan), this
is Top Skater (USA)"). Texture packs fall back to the parent's
(`pack_sets`), except for `dayton93`, whose textures are its own. Link play works for a variant whose settings record is its
parent's (`srallycb`, `srallyp`, `daytonat`, `daytonata`, `manxttc`) and for the four with
records of their own (`daytonas`, `daytonase`, `indy500d`, `indy500to`; `dayton93` has none: its
program has no link code); network
sessions require the same variant on every machine (the set id is part of the
ROM hash).

L and V open the game's page at Play together and at the versions (View, on a
pad, does what L does). The focus ring (a cyan outline) shows while the pad or
the keyboard is in use, and the hint bar shows the pad's buttons until the
keyboard or the mouse is used. F11 toggles fullscreen, as in a game.
*Unconfirmed:* the gamepad navigation is tested with synthetic events only, not
yet with a pad.

Everything is drawn in the theme's look (`theme.rs`: Inter) on a 1280x720
design scaled to the window (and to the display's own scaling), so it reads the
same at 1080p, a 3440x1440 ultrawide and 4K.

**Live previews.** Once a game has been chosen in Showcase for half a
second, it starts in the background and its attract mode plays in the screen,
in place of the poster, its sound fading in 9 dB under the game's mix (the
texture is as large as the window holds at 4:3; on the game page it is the
window's shape at 0.6 of its size). On the game page the same preview, of the chosen version (choosing

**Model 3 sets.** The Model 3 sets in the ROM folder are listed beside the
Model 2 games as a Model 2 set is: a set whose zip is there (in the folder or
its `model3/` folder) is listed, and if a chip or the zip of a set it borrows
from is missing, Play says so (the player checks the set's chips,
`docs/hw/model3.md`, "The sets and their chips": "add vf3a.zip"); a version
with no zip of its own is listed when the zips it borrows from hold every chip
of its list (a merged set), as a Model 2 variant whose ROMs are missing is
not. Only a set without a zip has zips read for this, and then only their
lists of files. They are listed a card a title with the other sets as its versions
(`von2a`, `von2o` and `von254g` under Virtual-On Oratorio Tangram). Their
names, genres, kinds and versions are a table of their own,
`crates/romset/src/games/model3.rs` (`romset::catalogue`, the entry the
launcher lists of either board), from what `docs/games/` says of each; a year
shows only where the docs have seen it on the title screen (the facts line
then leaves it out: "Model 3 · Racing"). Their facts name the board, as a
Model 2 game's do ("Model 3", from `Entry::board_name`); their posters are
the title's (the fourteen ready titles have their own in `assets/posters/`,
Default and Three inks, a version wearing its title's; the experimental
titles the placeholder), and with games of both boards
the Library has its Filter panel (`library::boards`, by `Entry::family`). A
linked racer's page has Play together as a Model 2 racer's has (its
machines on one screen as far as its cabinets can be set up,
`link::on_screen`). They have the **live preview** a Model 2 game has
("Live previews", below), by the same rules and the same code
(`preview.rs`), but for what runs it (`m3/preview.rs`). Settings over the
launcher shows the chosen set beside its Picture and Screen pages as it
shows a Model 2 game (since 2026-12-30): its preview held still and silent
a few frames past its attract frame (the board model told the frame to wait
at, `m3::Session::preview_hold_at`, where a Model 2 preview's frames are run
on the main thread), one that has run on started again from its cached
state, and drawn with the settings every game starts from into the same
texture (`Play::draw_m3_sample`), whole or, beside Picture style, as the
style's close-up beside the arcade original (`m3::paint_closeup`: the
picture as large as fits at `CLOSEUP`'s size, no screen filter, the
original left of the middle by Compare's wipe). Their **Game
settings** are the Model 3 player's own pages ("The Model 3 player's
menu"), opened over the launcher as a Model 2 game's are, in the same sheet
(its poster, title and facts: `menu::View::set`, the entry of either
board): Controls (the
remapping of the manifest that player plays by, `m3::binds::controls_of`,
and the steering and pedals tuning), Display (the aspect, resolution, CRT
look and screen rows, the overlay), Picture (its Fine tuning without the
Materials tab, all of which is the texture pack's, which the Model 3
renderer has not) and Sound (two levels, or one for a set
with no music board, which the launcher tells from the set's zips' lists,
`model3::rom::has_music`) and Speed and latency (Exact arcade speed and
Run-ahead). They read and write the set's place in the
settings, `model3/SET/settings.txt` and `controls.txt` (`library::home`,
`library::bindings`), resolved as that player resolves them
(`m3::menu::resolve`: the boards' own levels where nothing has set them),
so what the launcher shows and changes is what the set plays with; a
version that has no remaps of its own reads those of the set it borrows
from, as the player does. Play (or a double click) starts the
chosen set in this window through the same start as a Model 2 game's (the
press's cover, "Starting ...", grown from the screen, then
`start_pending` hands the set to `m3::Session`, owned by
the player while the set runs: "A window to play in" in `docs/hw/model3.md`),
on the same GPU device, with the same fullscreen, size and monitor, and the
same gamepads, audio device and memory cap. It plays with the player's own
command line, as `remodel-play --model3` does ("The command line";
`args::model3`): the set's borrows (`m3::launch::names`) and the ROM folder
as `make m3-play` gives them, started from the launcher (its Esc
menu's way out is then Back to games: "The Model 3 player's menu"), its
cabinet kept in the data folder's `model3/SET/SET.kept` (`out/model3/` in
a source tree, as `make m3-play` keeps it; an older player's
`model3/SET.kept` is moved there the first time the set is played), and
its home there, `--home model3/SET` (`library::home`: the set's folder
beside its settings, `model3/SET/`), whose `saves/` holds its quick save
(`quick.save`), its slots and where it was left (`resume.save`, written
when the set is left as Model 2's is, `saves::replace_resume`: a run from
power-on keeps the place it replaced as `before.save`, listed as "Before
that"). The page's **Saves** list them
as a Model 2 game's do (`library::saves_of`, either board's), with their
thumbnails, and a card this build loads starts the set from that state. The quick resume (Y, the pill)
and the card's "You left off" line take a Model 3 game as they take a
Model 2 one: the game last played at its latest state, the resume state,
the quick save or a slot, whichever was written last; the launcher then
starts the set with `--load-state` and that file, and an
unreadable or refused state says why in the corner and starts
from power-on. `--game SET` starts a Model 3 set straight away as it does a
Model 2 one (a front end's shortcut), Back to games then going to the
launcher.
The set is made ready on the event loop's thread when Play is chosen (its
chips read and checked, its machine powered on), and if that fails (a chip
missing, a bad set) the launcher says why in a message and stays. Back to
games (or the end of a scripted run) closes the session: the board model
keeps where it was and the cabinet, the last picture is kept as the set's
still, its threads are joined, and its sound, GPU resources and machine are
dropped before the launcher draws again (the line `model 3       SET: ended
after N s (M MB resident: H MB heap, S MB shared)` says the process's memory
then: the heap glibc counts in use, and the part shared with others, where
the GPU driver keeps a swapchain's images). `make m3-leak-check` starts a
set from the launcher and ends it again, 16 times in one hidden window, and
says how much each session added. A Model 3 set's window, as a Model 2
game's, is not configured again at each image its swapchain fails to give
(a hidden window gets about one a second): on the NVIDIA driver each
configure left the old swapchain's images behind (about 25 MB at 1080p), so
a set used to keep one each time the launcher started it in a hidden
window, and more the longer it ran there. What the process keeps beyond
that is glibc's, not the sessions': the heap in use stays level (about 230
MB with the launcher, from the second session to the 90th), while the
resident memory climbs for about 30 sessions, by some 150 MB, and then
stays (2026-12-17, `vf3a`). Each session's threads take glibc's per-thread
arenas over again, and glibc keeps the free top of such an arena, up to
64 MB, rather than give it back (`malloc_trim` gives back only the main
arena's top). A fixed threshold for that (`mallopt`'s `M_MMAP_THRESHOLD`
at 8 MB, which also fixes the top's at 128 kB) holds it to about 30 MB
over 60 sessions, but made the photo history's packing a fifth slower;
the player leaves glibc as it is. A Model 2 game left (Back to games) and
started again from the launcher shows the same, larger: `topskatr`, 40
times in one hidden window, took the player from 665 MB to about 1,440 MB
by the 29th time, then level; with that threshold (`GLIBC_TUNABLES=
glibc.malloc.mmap_threshold=8388608`) from 550 MB to 810 MB by the 37th,
still climbing about 6 MB a time (*unconfirmed* what that is; 2026-12-17).
A board model
that stops on an error, or panics, ends the game with a message over the
launcher rather than taking the player down (its thread's panic is caught; a
panic on the window's thread is not, as for a Model 2 game). Quitting the
player, a stop signal or closing the window leaves the set as Back to games
does (its resume state kept). `REMODEL_M3_ARGS` adds options to every
set the player starts, read by the player's one parser (`REMODEL_M3_ARGS="--frames 600 --stats"`, for a
scripted run of the launcher, each session ending at its frame 600 and the
launcher coming back; `tools/hidden-play` passes it on, and the set plays in
the hidden window). The command line's own `--frames` goes to the set
`--game` names and ends the player with it.
The player's own `--nav` script reaches a Model 3 set as it reaches a
Model 2 game (the menu, the hotkeys and the operator mode, not the game's
buttons), so one script can go from the launcher into a set, out, and into
another game. A Model 3 set played is noted in the recently played, so its card
sorts first; `recomplauncher.json` lists the fourteen ready titles beside
the Model 2 games.

*Ready and experimental.* By default the launcher lists only the fourteen
ready Model 3 titles: Virtua Fighter 3 (`vf3a`), Scud
Race (`scud`), Sega Rally 2 (`srally2`), Daytona USA 2 (`daytona2`), Le Mans
24 (`lemans24`), Harley-Davidson & L.A. Riders (`harley`) and Virtua Striker 2
(`vs2`), and since 2026-12-30 Fighting Vipers 2 (`fvipers2`), Sega Bass Fishing (`bass`), The Lost
World (`lostwsga`), Star Wars Trilogy (`swtrilgy`), Emergency Call Ambulance
(`eca`), The Ocean Hunter (`oceanhun`) and Ski Champ (`skichamp`); each with
its versions but those known broken: `srally2p` and
`srally2pa` (they stop on a message of their own, `docs/games/srally2.md`)
and `vs298` (its program ROM file is thought a bad dump). Every other Model 3
set is experimental, listed only with System settings' **Show experimental
games** on (off by default; `experimental = true` in `play-settings.txt`),
and then marked "Experimental" in its facts (the Library's line, the
Showcase and its page) and on its page's About tab. With
the switch off an experimental set is as if its zip were not there: no card,
no version, and a recent play of one neither shows under Recent nor brings
its title's card forward. Which sets are ready is the catalogue's data
(`crates/romset/src/games/model3.rs`: a title is `READY` or `EXPERIMENTAL`,
a broken version of a ready title is wrapped in `experimental(...)`), so
promoting a title is changing that one word.

| | Keyboard | Gamepad | Mouse |
|---|---|---|---|
| choose a game, move over the controls | arrows | d-pad, left stick (repeat while held) | click a poster, wheel |
| open the game's page | Enter, Space | A | click the selected poster |
| play at once | | | double-click a poster |
| in the page: choose, back | Enter, Esc, Backspace | A, B | click, the hint bar's Back |
| saves, Play together, Version (the page at that level) | S, L, V | X, View | |
| player's settings | Tab | Start (the menu button) | |
| quick resume | C | Y | the pill |
| carousel or grid | Q, E, Page Up, Page Down | LB, RB | the switch |
| previous, next filter (grid) | [ and ] | LT, RT | the chips |

Every control, the top bar's, the page's rows, the chips, the sort and the hint
bar's entries, is reachable from the d-pad, which moves between them as
they're laid out; the focus ring (a cyan outline) shows while the pad or the
keyboard is in use, and the chips show the pad's buttons until the keyboard
or the mouse is used. Left and right on the carousel's selected poster step
through the games. F11 toggles fullscreen, as in a
game. *Unconfirmed:* the gamepad navigation is tested with synthetic events
only, not yet with a pad.

Everything is drawn in the theme's look (`theme.rs`: Inter and Exo 2) on a
1280x720 design scaled to the window (and to the display's own scaling), so
it reads the same at 1080p, a 3440x1440 ultrawide and 4K; no text is under
14 points at 720p.

**Live previews.** Once a game has been selected in the carousel for half a
second, it starts in the background and its attract mode plays dimmed behind
the carousel, in place of the blurred poster, fading in, its sound fading in
9 dB under the game's mix (the texture is the window's shape at 0.6 of its
size). On the game page the same preview, of the chosen version (choosing
another restarts it), plays at full brightness in the page's frame, from
either view. The Library itself doesn't run it. The preview's picture is
drawn when its game runs a frame, not on every refresh between them. When
the window loses focus, or after a minute with no key, mouse, touch or
gamepad input, the launcher rests: the preview pauses and goes quiet and
the launcher stops redrawing (but for twice a second, for what loads in
the background), until input or focus wakes it and the sound fades back
in. The network panel's lobby never rests. With nothing moving but the
backdrop (the Library, settings over the launcher, a game with no
preview playing), the launcher redraws 30 times a second rather than at
every refresh; input brings it back to full rate at once. The preview starts
from a save state at the set's `attract_frame` (`catalogue::Entry`: a
Model 2 game's from its manifest, the frame `remodel shot` takes for the
browser's game list; a Model 3 title's in `games/model3.rs`, chosen from
pictures of its attract mode, its versions taking it), so it's live almost at once:
the chips and the state load on a thread of their own, then the machine is
built and the state loaded on the main thread (about 100 ms, the one
pause). The state is made the first time a game is previewed, by running
it headless from power-on to that frame with its sound boards and a fresh
EEPROM (never the player's), while the poster stays and says how far it has
got; it's kept as `<data dir>/<set>/preview-native.save` (or
`preview-chip.save` with the chip geometrizer; a Model 3 set's
`<data dir>/model3/<set>/preview.save`), in the save state format,
and made again if it no longer loads. Previews are kept light so the menus
stay quick, whatever the game's settings: no run-ahead, no smooth motion,
and the picture at the board's own lines, flat shaded, with no
anti-aliasing, packs, looks or other enhancement. Previews run the i960 on the JIT as games do (with the game's hot-block
list, if it has one; interpreted, `vstriker`'s preview with smooth motion
took 21 to 44 ms a frame while the game's own is 3 to 8). Making it takes as long as running
the game that far as fast as it goes: recompiled, 2-4 s for `stcc`, `sgt24h`
and `topskatr`, 12 s for `hotd`, 19 s for `fvipers`; interpreted, 12 s for `topskatr` and 15 s for `doa`. Once cached, a preview shows about 0.6 s after its game is selected (the half second, 20-40 ms loading, 75-115 ms starting). One state
is made at a time, and it carries on if the selection moves to a game
whose state is ready; selecting another game that needs one stops it. Only
one preview runs: moving on fades it out over 0.2 s and drops it. A game
that can't start (chips missing from the ROM folder) keeps its poster and
says why. The preview never takes input, never saves its EEPROM, and is
emulated like the game would be (it costs what the game costs).

A Model 3 set's preview follows the same rules through the same jobs,
slot and fades; what differs is only what runs it, as its game differs
from a Model 2 one. Its state is made by a board model of its own on the
job's thread (the PowerPC on the JIT, its sound boards on a thread of
their own, a new cabinet's EEPROM and backup memory, the linked racers'
set to stand alone in their test menus as a new cabinet is, all in
memory: the set's `.kept` file and saves are never read or written). The
built session is the Model 3 player's own (`m3::Session`, `Args::preview`:
no resume, history, run-ahead, report, still or cabinet written), its
board model on its own thread as in a game, so the launcher's thread only
draws its pictures (flat, at the board's lines, as a Model 2 preview's).
It ends on a thread of its own too, so moving on never waits for it.
Measured on a laptop (2026-12-29, the sound off,
1080p): from the cache, `vf3a` shows 0.98 s after it is selected (the
half second, the load, 14 ms starting), `scud` 1.0 s, `daytona2` 1.8 s,
`lemans24` 0.7 s; made the first time, 3.3-5.8 s. Each runs at the
board's full speed, 1.5-3 ms of the board model a frame; the launcher's
own work a frame (the preview's managing, drawing and the launcher's
drawing) is 2-6 ms at the median and under 13 ms at worst after the
first second, against 4.5-5.7 ms with `daytona`'s Model 2 preview. The
player holds 0.6-1.6 GB while one runs (`vf3a` the most), as when the
set is played. Play on a previewed set takes its chips from the preview
as a Model 2 game's start does (`roms SET: held since the preview`).

**Settings** (the menu button, Tab, on the home screen, or the hint bar's
**System settings**) open Settings ("Settings and Game settings", below) for
every game: what it changes are the defaults every game starts from (the
all-games layer, `play-settings.txt`), and a note says which games keep their
own values. The preview doesn't show the picture settings (it draws flat, without
anti-aliasing and the rest); they show in the game.

**Quitting.** Esc (B on a pad) on the launcher's first page, or a click on
the hint bar's **Quit** there (the button of that name where no ROMs are
found), asks **Quit reModel?** with **Quit** and **Stay**. Focus is on Stay
and B or Esc closes the question, so pressing twice never quits; anywhere
deeper in the launcher they go back a level. In a game, choose **Back to
games** first. The window's close button, a desktop shortcut, a signal, and on a
Mac Cmd+Q, the Dock's Quit and logging out quit without asking; the place and
the game's saved memory are kept then too. The browser build has no quit: close the tab.

Settings come in layers, lowest first, as in the
browser build: the built-in defaults, the defaults for all games, the
game's own, then the command line (`--mix`, `--hud`, `--aspect`, `--bezel`,
`--bezel-wide`, `--bezel-fill`, `--edge-glow`, `--lighting`, `--exact`, `--smooth`, `--run-ahead`, `--aa`, `--render`, `--temporal`, `--stipple`, `--depth`, `--shading`, `--crease`, `--shading-fine`, `--shading-balance`, `--pack`, `--texture-pack`, `--tex-filter`, `--materials`, `--materials-relief`, `--bloom`, `--look` (on or off: the Comic look, since 2026-12-17), `--brightness`, `--gamma`, `--black-level`, `--geo`), which applies to that run only and is
never saved, unless a setting it gave is changed in the launcher or menu
(that change is then kept as any other). A layer keeps only what it sets. **The settings screen opened from the home screen writes the all-games layer;
Game settings (the game's page, or the Esc menu in play) writes that game's
own layer, only where its value differs from the system's.**
There is no scope switch anywhere: anything changed during play applies to
that game alone, and to change a default, open Settings from the home
screen. Files from before (a `scope = game` line, a game file holding a
value equal to the system's) still load; the first is ignored, the second
shows as the system's value (a value equal to the system's is not "its own").

The HUD's elements (the cells grouped, words and lines joined, tables,
the split column, the thirds) are found by the `hud` crate, which both
boards share; a Model 3 racer's HUD goes by it too (docs/hw/model3.md,
"Wider pictures").

With the HUD at the edges, 3D parts of the HUD move with it: a game's manifest lists the
3D windows that hold HUD (`hud_windows`: each polygon moves by its third of the
screen, `topskatr`'s speed gauge) or HUD among other 3D (`hud_element_windows`: a
polygon moves with the 2D HUD element whose box contains its centre and stays
put otherwise, `srallyc`'s rev counter needle, which is a polygon of its own,
with its dial a tile element; the game numbers its window by the camera, so
the manifest picks it as the window of one full-screen polygon). Two more
selections exist for games whose HUD parts are not in a window of their own:
`overrev`'s needle is the one polygon of a window clipped to a box over its
dial (the window is numbered 2 or 3 by the camera; any one-polygon window after
the first), and `daytona`'s mini map (the course outline and the car markers) is
the flat polygons the game draws at sort depth 0 in the scene's own window, which
move together by the third of the screen the map is in.

Ten more games draw HUD models flat to the screen at a sort depth of their own,
in a window whose number changes or that holds the scene too. The manifest names
the depth (`hud_depth` and its variants in `crates/romset/src/lib.rs`), and one
object block's polygons there are one model, moved whole. It is taken for HUD
only when a polygon of it is exactly flat to the screen (its 1/z the same at every
corner) and it is narrower than three quarters of the screen (a fade stays).
Scenery can be flat too, a sign facing the camera for one, but would have to pass
the exact depth, to a thousandth, in that frame: none did in ten games' runs
checked every 8 frames. With `hud_depth` it moves with the
2D HUD element its centre is in, or whose centre it covers (`von`'s weapon bars,
longer than their labels), and stays put on none. With `hud_depth_third`, for models
with no element under them (`desert`'s bars), it goes by its own third, and one
inside a larger one (a marker on `manxtt`'s course map) goes with that. With
`hud_depth_beside` it goes with the element at most a tile away from it, else by
its third (`vcop`'s ammo cylinder, beside its hearts), and with
`hud_depth_on` only with a model already placed that it lies on (the fill of
`vcop`'s bar: the flash of a shot is at the same depth and must stay). A model in a window clipped to a part of the screen (`motoraid`'s radar)
goes by that part. Each game's depths are in its `docs/games/` page, "Wide views:
the HUD".

The 2D HUD's elements are groups of 8x8 tile cells at most one blank cell apart
(two rows for the vertical). On top of that, a line of text moves as one piece:
pieces at most three cell rows tall that have cells on one cell row, with at most
three blank cells between them there (the spaces of `CREDIT      0` or
`INSERT        COIN(S)`, which a game slides across the screen), are joined, and
the joined line goes by the third its centre is in, so its words are not pulled
apart when they fall in different thirds. A line across the whole screen has its
centre in the middle and stays put. A taller piece (two stacked lines, a gauge,
a frame) takes a word beside it only across at most two blank cells, and two
tall pieces never join. A label in the space inside a taller panel, in the panel's
colours, goes with the panel (`topskatr`'s "Total Score"). A table keeps its columns: when joining would leave two
pieces of one column (one above the other, overlapping across, at most three
blank rows apart) in different thirds although each alone was in the same
third, as in `daytona`'s ranking where a row scrolling in is cut short, those
joins are undone. A game's HUD split column (`daytona`'s POSITION box and speed
gauge) still parts pieces on either side of it.

Text that is larger, or spaced wider, than those gaps is one line when it looks
like one: words at most six blank cells apart whose facing ends share their colours
and have the same top and bottom ("RING OUT", "TIME IS UP", a clock whose 1 leaves
a gap). A word that belongs to such a line is cut from a block it only stands near
(`daytona`'s INSERT COIN(S), right above the SEGA logo). If its words would
part, a line wider than a third of the screen is centred, with the labels right
above it, and a narrower one goes where its first word goes, which is its label mostly
("CREDIT      0"). The middle third is taken half a cell wider on each side, so
text a game puts right on its edge does not jump as it changes.

A table (a ranking, a results list) is one piece: columns with at least three lines at
the same heights, or three rows with a common edge, with the columns' heads and
the marks at the ends of its rows. One with columns, wider than a third, is centred; rows
held together only by their edge go by the third their own centre is in. Two panels
that mirror each other close to the middle (`manxtt`'s AT and MT, the two times of
`daytona`'s results) stay together; long bars don't count, so life bars keep to their
edges, full or drained.

A line that slides across the screen does not go by thirds, which would make it
jump at each boundary it passed (`daytona`'s ROLLING START!! banner, `topskatr`'s
CREDIT and INSERT COIN(S), the rows of `srallyc`'s and `skytargt`'s rankings).
Games slide such lines by the scroll of a tile plane, so a line of a plane whose
scroll moves (by at most 48 pixels a frame; a larger step is a jump) is known to be
sliding, and the high-priority tiles on it are taken out of the elements above and
moved as pieces of their own, whole, with what they carry past the screen's sides
counted in and drawn: a piece is cut by the wide picture's edge only, never where
the game's 4:3 screen ended. Only the piece's own extent shows out there (its
words, with gaps of at most 64 pixels), not what else the plane holds. On a
512-pixel surface nothing past the sides is drawn, since the piece's copy one
surface round would show beside it, so those lines (`dynabb97`'s ticker, part of
`stcc`'s help) end where the screen did.

- *On the way* a piece has the shift of the third its centre is in, but goes from
  one third's to the next over 124 pixels around the boundary. So it comes in at the
  wide picture's edge, and there it moves faster than in the game: 2.5 times at 21:9.
- *Starting* from where it stood on screen, it keeps the shift it had there for 16
  pixels (a shaken HUD moves as the game moves it) and goes over to the one above in
  the next 96. A row of a table so starts from where the table stood.
- *Stopping*, at any scroll, it goes in 20 frames to where it is drawn standing, by
  the rules above. For a piece that stops inside a third that is mostly no way at all.
  Once it has settled, what it had past the 4:3 screen's sides is no longer drawn.
- *Redrawn on the way* (a word added, or one cleared past the side), its centre goes
  over to the new one in steps, not at once.

What stands on other lines, or on the other plane, stays where it was, unless it was
in one element with what slid. Pieces taller than 96 lines (a page, a shake of the
whole plane), lines next to each other that move differently (a picture bent or
combed, `fvipers`' name cards), patterns that go on round the plane, and more than 16
pieces at once are left to the rules above, and so is text a game moves by drawing its
tiles anew. That a line moves takes the frame before to tell (`video::PanTracker`,
forgotten on a state load): a frame drawn on its own is placed by thirds
(`video::slide`).

A page (a title, a select screen, a briefing: a picture in the tiles from one side
edge of the 4:3 screen to the other, in at least half its height, with 3D models on
it but none across the sides) keeps its whole HUD in the middle, as `--hud
center` does; its parts belong to the picture, not to the screen's edges. The 3D counts as a
scene, and the HUD goes to the edges, from three eighths covered of a strip beside the
4:3 screen, on both sides: 80 game pixels wide, or the added side where that is less, so
that a frame is the same at 16:9, 21:9 and 32:9. A flat card or flash over the frame is
no part of a page; one with a picture on it (a logo) is, where there is no scene, and
its sides are black. Nor is a tile map being panned, in the two frames after it passes
scroll zero (`skisuprg`'s world map). (`video::frame_view`, `video::PanTracker`: decided
in each frame, from the game's own polygons, so in-between frames and a photo's moved
camera agree with it, and by every renderer.) When the
backdrop colour beside a page would be bright, the blue many games leave in palette
entry 0 and never show at 4:3, the sides are black instead, as beside a page without 3D
models. A dim one stays (`rchase2`'s grey, `motoraid`'s dark red).

Top Skater's titles and select screens are pages on plain white. There the sides take the
page's own edge, row by row: its plain colour, or that of a bar at least 16 lines tall that
touches the edge (the course names); an edge that is mostly neither is a picture, and its
side stays black. With the HUD at the edges its sliding lines (INSERT COIN(S), CREDIT) cross
the whole width too, in front of the page. A game has this by an entry in its manifest
(`romset::HUD_FLAT_SIDES`; `video::fill_flat_sides`).

What a game lays over its picture for 4:3 goes on to the wide edges: letterbox bars,
cards and fades drawn in tiles, if they are opaque from side to side, start at the top or
the bottom of the frame and have one flat colour at both side edges in every row; and a
checkered rectangle over the whole frame, which dims or tints the picture. A cover
with artwork at an edge, and a wipe with a slanted end, stay as the game drew them:
there is no telling how they would go on. (`video::cover_rows`, `raster::is_dimming`.)
A page's black sides, the covers and the dimming are the same with `--hud center`, where
no part of the HUD moves.

**Continue.** Leaving a game (quitting, "Back to games", or starting
another) keeps a resume state, `<data dir>/<set>/saves/resume.save` (the
F5/F9 save format, sound boards included), unless it was a scripted
`--input` run; leaving a Model 3 set keeps its own,
`model3/<set>/saves/resume.save`, unless it was a `--keys` run or the board
model stopped. Showcase and the game's page say when you left off
(and Saves lists it first, "Where you left off"); Y picks the last game played up at its latest state: this one, the quick
save or a slot, whichever was written last. Play always starts from
power-on. The state is replaced the next time the game is left. When the
run that is left was started from power-on, the state it replaces is kept
as `before.save`, one deep, and Saves offers it as "Before that", so a new
run doesn't lose the place an earlier one had got to. A short place (under
about five minutes of game from power-on) never takes a longer one's
there: after a long run and then two short ones, "Before that" is still the
long one. How far a state had got is noted beside it (`resume.played`,
`before.played`); a state with no note, from an older reModel, counts as a
long one.

`--shot FILE --seconds N` draws the launcher too when it's what shows (and
the menu, when it's open over a game), and `--nav` scripts gamepad input
for that: `--nav next@1,settings@2,right@3` names a pad button and the
second it's pressed (left, right, up, down for the d-pad; accept, back,
continue, saves for A, B, Y, X; settings (the menu button, as start), prev,
next for the shoulder buttons, lt, rt for the triggers; start, select,
guide). It's released 0.08 s later, or after `:H` seconds
(`down@3.5:2` holds it, repeating); `start+select@3` presses two at once.
E.g.
`remodel-play --no-sound --seconds 6 --shot-size 3840x2160@2 --nav next@3 --shot out/launcher.png`
(the Library),
or the menu over a game, left from the pad:
`remodel-play --game topskatr --no-splash --no-sound --seconds 10 --nav start+select@3,down@3.5:3,left@7,accept@7.5 --shot out/back.png`.
`--frames N` ends the run when the game reaches frame N (it stops there),
so `--shot` pictures that frame: with `--input coin-start` the same frame
the CLI's `--capture` saves, for `gpu-check` to draw beside it.
`--quick-save-at F` and `--quick-load-at F` press F5 and F9 at game frame F,
and `--reset-at F` chooses the menu's Start the game over there (each between
frames, once; `--frames` then counts from the reset); in link play the log
gives the combined state hash at the save and the load.
The launcher is drawn with egui (`crates/play/src/launcher.rs`; what it lists, the
filters and the quick resume are in `library.rs`), its layout,
navigation, filters and hints tested headless (`cargo test -p remodel-play`).

**In the app menu.** `make install-desktop` (`RECOMP=1` for the recompiled
build) builds the player and adds reModel to the desktop's app menu: a
`remodel.desktop` entry in `~/.local/share/applications` and the icon
(`assets/reModel-icon.png`, `assets/README.md`) in the hicolor theme.
The entry runs this checkout's player from the checkout's directory, so it
finds `rom/` and keeps its files in `out/` as `make play` does; rebuild
with `make play` (or rerun `install-desktop`) and the menu runs the new
build. The window's app id (Wayland) and class (X11) are `remodel`, which
the entry names, so the window gets the icon. `make uninstall-desktop`
removes both.

## Link play (same screen)

Two to four linked machines of one game in one window, split-screen, one
controller each, like a kart racer's split screen: each is a whole machine
with its own sound board, joined by the link board model
(`model2::link::LinkHub`, `docs/hw/link-board.md` section 9) the way
the cabinets' own network joined them. Only games with an entry in `crates/romset/src/games/link.rs`
(`romset::LinkPlay`: how many cabinets, where the game keeps the setting that
makes a cabinet CAR 1 to CAR N and what its checksum is, the link RAM layout)
can, and the player splits the screen for the ones it lists
(`link::SPLIT_GAMES`); today that is Sega Rally (`srallyc`), Daytona USA (`daytona`), Manx TT Super Bike (`manxtt` and its variant `manxttc`), Indianapolis 500 (`indy500`), Motor Raid (`motoraid`), Wave Runner (`waverunr`), Super GT 24h (`sgt24h`), Over Rev (`overrev` and its variant `overrevb`), Virtual-On (`von` and its variant `vonj`: two machines, the most the game takes), Sega Touring Car Championship (`stcc`, `stcca`, `stccb`: up to 7 machines, 4 on one screen) and Ski Super G (`skisuprg`, up to 4), up to 4 on one screen (`remodel link-run` runs Daytona with up to 8 and STCC with 7). In `link-run` and the split-screen player the linked machines start from the EEPROM games' own settings, and from the manifest's default record for the games that keep them elsewhere (Daytona's I/O board, Virtual-On's backup SRAM); in network play they start from the host's own settings for every store (see Hosting). The EEPROM games' role bytes go into the settings record with the checksum the game itself computes (`docs/hw/eeprom-records.md`); `indy500`, `motoraid` and `waverunr` also number each cabinet (CABINET ID), which must differ between the machines. `srallyc`, `daytona`, `manxtt` and `indy500` are also checked over the network and with free play (`make link-net-test`, `make link-free-play-test`); `motoraid` and `waverunr` were run in `link-run` only, and none of the new games has been played by hand (`docs/hw/link-board.md` section 14.7). `von`, `stcc` and `skisuprg` are checked the same way as `manxtt` and `indy500` (`link-net-test`, `link-free-play-test`, `link-record-test`; sections 15 to 17 of the board doc): `von` keeps its settings in the backup SRAM (`sram.bin`, which single play saves; a network host sends it) and takes exactly two machines; `stcc` numbers its machines CAR 1 to CAR 7 in its EEPROM record; `skisuprg` checks for its board by reading `0x1A14000` back, which its manifest board answers (`romset::LinkBoard::Latch`).

**Starting it.** `make play GAME=srallyc PLAYERS=2` (2 to 4), or
`remodel-play --game srallyc --players 2`. In the launcher a game that can
has **Play together** on its page (key L, or the pad's View/Select button, opens the page there):
**On this screen** asks for 2, 3 or 4 players. Each machine boots, does the board check,
passes the link barriers and shows the link attract ("3人まで対戦可能!!")
by itself; coin up and start per player as at a row of cabinets, and the
cars race each other (`POSITION 1/2`, the others' cars on the road).

**Machines and EEPROMs.** Each machine has its own EEPROM with LINK TYPE
set in memory (CAR 1 for player 1, which is the master, up to CAR N); the
settings the master sends to the others during the first handshake go into
their own images. They are kept in the linked set's own files, `out/srallyc-link2/eeprom-0.bin`
(`eeprom-1.bin`, ...; in the data folder anywhere else), so the single game's
`out/srallyc/eeprom.bin` is only read, to start the set from the player's
settings the first time, and is never written. The linked set's saves and
resume state are likewise its own (`out/srallyc-link2/saves/`).

**The screen.** Every machine draws into its own view of the window with
its own renderer on the one GPU device (`gpu::Renderer::from_device`), each
view 4:3 and letterboxed in its cell, so the picture styles (anti-aliasing,
depth, shading, bloom, screen filters, the ink looks) apply to each view as they do
to a single game. Two players are side by side or stacked, as the
`link_layout` setting (Game settings, Players; `--link-layout auto|side|stacked`)
says: Auto picks whichever gives each picture more room, which is side by side
in a 16:9 window (two pictures of about 957x717 in 1920x1080, against 717x537 stacked)
and stacked in a tall one. Three and four players are quadrants (957x537 cells
in 1080p, a 716x537 picture); the empty fourth quadrant of three shows a dim
panel with the game's name. A small tag by each view says who plays it and
on what ("P2 Controller name", yellow and "Press a button on a controller to
join" while nobody does), above the picture where the letterbox has room.
The render resolution is the view's own, so it follows the window.

What is off in link play: smooth motion and run-ahead (each would need
every machine to run its in-betweens or frames ahead, and the exchange
makes a machine's frame depend on the others), temporal anti-aliasing
(it needs smooth motion's recording; the setting is ignored, multisampling
as set applies), the bezel, Compare and photo mode (its menu
row is left out; F8 says so).

**Texture packs.** The texture pack setting applies to the split screen:
each view's renderer loads the game's pack (or `--texture-pack`) itself, and
the `link_pack` setting says which views draw it (the menu's Texture pack
row under Picture > Fine tuning, then **Pack in link play**; `--link-pack all|none|N,N..`):
**Every view** (the default), **View 1 only**, **View 2 only** and so on, or
`--link-pack 1,3` for any set. With the pack on view 2 only, view 1 is the
game as it was drawn and view 2 is the pack, live, side by side. A pack is
draw-only: the machines, the link records and every state hash are the same
whichever views draw it (`make link-pack-test` checks that against
`link-run`'s hash). Each packed view keeps its own images in GPU memory, so
a pack on four views holds four times what one view does. The menu's pack line
reports the first view that draws the pack; the pack's `look.txt`, with
the look setting on, applies to every view. Over a network each host draws
its own machine with its own settings, so the pack is already each
player's own there.

**Controls.** Player N plays machine N ("Players", below): everything is P1
until players join on the Players screen (opened from Play together before the
start, or from the Esc menu's settings). Each pad has its own gate (the Start
and Select menu chord, buttons held in the menu), the bindings are the game's
(the Controls section edits them for everyone: every machine is "player 1" of
its own cabinet, so coin, start, pedals and wheel are all per player), and
the menu follows the pad used last. `--link-keyboard off` keeps the keyboard
out for the run. A place nobody holds has neutral controls. Scripted runs: `--input` is every player's script unless
`--input2`, `--input3` or `--input4` say another for that player.

**Sound.** Each machine's sound board runs on its own thread and its own audio
stream, mixed by the system (a linked Model 3 set's too: its sound and music
boards, docs/model3-link.md step 6). The `link_audio` setting (Game settings, Players;
`--link-audio`): **Player 1 loudest** (the default: P1 full, the others
at 30%, so a pass is heard and engines are not a wall of sound), **All equal**,
**Spread** (left to right in player order) and **Player 1 only** (the
others' sound boards don't run, the cheapest). Changing mode changes
levels at once and stops boards the new mode leaves out; one it adds is
there from the next start, Reset game included, on both boards (Model 2's
Reset game in link play is a new session; a Model 3 set's window makes the
boards again and opens their streams, and its board model puts them in at
the reset, `m3::Session::reopen_link_sounds`, since 2026-12-22; a
`--reset-at` reset, which the window doesn't see, leaves them off).

**Menu and states.** The Esc menu pauses every machine. A save, quick or in a
slot, holds the whole set: every machine's state and sound board, the
hub's and the board flags (`started`, `master`, which the machines' own state doesn't
carry), as a normal save file whose tail is the other machines' (so
`remodel link-run --save-at` and the player agree about what the set is);
loading it resumes the race exactly: the same inputs from there give the same
combined hash as an unbroken run. Start the game over and Back to games keep the
player count. A linked Model 3 set does the same through the same `LinkSet`
(docs/model3-link.md, step 6); its saves are in `SET/link/saves-N/`. A load
keeps the session's own hub set-up (the game's link RAM geometry, the leaver's
ghost, a Model 3 board's slot order: `LinkHub::set_up_as`), which the saved hub
state leaves out; before 2026-12-22 a load fell back to the defaults
(`srallyc`'s geometry), so a linked `sgt24h`, `overrev`, `von`, `stcc` or
`skisuprg`, and every Model 3 set, went on wrongly after a quick load. The
menu's Effects and Music levels reach every machine's sound boards
(`LinkSet::set_mix`, since 2026-12-22; before, player 1's alone).

**Reproducible.** `--frames N` prints each machine's state hash and the
combined one (an FNV of the machines' hashes and the hub's state), which is
what `remodel link-run` prints too; the same scripted inputs give the same
value in both (4,400 frames, two machines: `bd3b0b5768e8d6ad`; it was `a7d468fcdccbfe99` before the hub's saved state changed for network play, `docs/hw/link-board.md` section 12: the machines' own hashes are unchanged).

### Free play

`srallyc`, `daytona`, `manxtt`, `indy500`, `motoraid`, `waverunr`, `sgt24h`, `overrev`, `von`, `stcc` (and its clones) and `skisuprg` have a FREE PLAY choice among the coin
settings in their own test menu (COIN ASSIGNMENTS, setting #26; COIN ASSIGNMENT,
setting #27 for the others (a FREEPLAY entry of the list in `overrev`; an ON/OFF row in `sgt24h`, kept in its backup SRAM): `docs/games/srallyc.md`, `docs/games/daytona.md`,
`docs/games/manxtt.md`, `docs/games/indy500.md`, `docs/games/motoraid.md`, `docs/games/waverunr.md`, `docs/games/sgt24h.md`, `docs/games/overrev.md`, `docs/games/von.md`, `docs/games/stcc.md`, `docs/games/skisuprg.md`). The player
uses it, so a start press begins a game with no coins (srallyc asks for two per
credit otherwise, and a linked race needs one credit a machine). The attract
screens say FREE PLAY, as on the cabinet.

The `free_play` setting (Game settings, Cabinet; the launcher's game
settings, shown only for games that have the choice), `--free-play` and
`--no-free-play`: **Only in linked games** (the default: on in split-screen and
network link play, off in a single game), **Always** or **Never**. It
applies when the game starts. The game's settings are patched in memory
(for srallyc, with its EEPROM checksum fixed): the player's own settings
file is never given free play, and a link set's own files that an
earlier session left on free play are put back when it is off. In a network game
the host's setting goes to every machine with the rest of the master's
settings (the settings hash the session agrees on covers it), whatever the
others have chosen. From the command line:
`make link-run GAME=srallyc LINK_OPTS=--free-play INPUT=start@1560-1564`
and `make link-net GAME=daytona NET="--host 47890 --nodes 2 --free-play"`
(`remodel link-run --free-play`, `link-net --free-play` on the host); `make
link-free-play-test` runs a two-node race of each game from start presses
only, in one process and over loopback.

**A Model 3 set that links** (`scud`, `daytona2`, `srally2`, `harley`,
`lemans24`, `skichamp`, `spikeout`, `dirtdvls` and their versions) has the row
**Free play in linked games**: **On** (the default) or **As its Coins
setting**. On, every linked cabinet is put on #27 of the game's own
COIN/CREDIT SETTING list as the session starts
(`romset::games::model3_link::set_free_play`, in the cabinet's file in
`SET/link/`); off, one left on free play by an earlier session gets the
player's own cabinet's coin setting back. One game alone is its Coins row's.
In a network game each player's own choice counts, as each cabinet's settings
are its own. `--free-play` and `--no-free-play` are the two. *Confirmed (by
running them, 2027-01-02):* two linked cabinets of each, `scuda` and `harleyb`
for their titles, start from a start press with no coin, and without free
play stay in their attract mode (`remodel m3-link-run --free-play`; `make
m3-link-net-test`, its `free` case).

### What link play costs

Measured on the development desktop (the machine
was shared with other work, load average 3 to 10, so read the milliseconds as
within about 1 ms), Sega Rally, JIT, coin-start script into a race, status
lines of the last 15 seconds of a 4,300 frame run (frames 3,100 on are the
race), presentation unpaced (`--frames` runs use mailbox, so the player
draws as fast as it can: the redraws a second below are the most it could
draw, against the 60 a real display wants), sound off:

| | Emulate, main thread (ms/frame) | Hand-over (ms) | Draw thread, 1280x720 window (ms/draw) | Most draws a second | GPU memory held: allocator, process |
|---|---|---|---|---|---|
| single game | 2.2 | 0.37 | 2.8 | 268 | 34 MB, 91 MiB |
| 2 players | 1.5 | 0.70 | 2.6 | 278 | 48 MB, 105 MiB |
| 3 players | 1.8 | 1.15 | 3.8 | 178 | 48 MB, 109 MiB |
| 4 players | 1.9 | 1.39 | 4.1 | 158 | 64 MB, 125 MiB |
| 4 players, 3840x2160 fullscreen | 1.9 | 1.42 | 4.1 | 159 | 80 MB, 189 MiB |
| 2 players, 3840x2160 fullscreen | 1.4 | 0.67 | 2.4 | 297 | 55 MB, 167 MiB |

Every count holds 60 Hz, with room: four machines take 1.9 ms of the
16.7 ms refresh to run (the machines run alongside each other, a thread
each, so it is the slowest one plus the hub) and the draw thread 4 ms, about
2.7 times as many draws as the display asks for; the machines' own cost does
not grow with the player count the way a single thread running them in turn
would (one machine is about 1.5 ms of a frame; four in turn would be 6).
Each machine but the session's own has a thread kept for the session
(`link::Runner`), lent the machine for each frame; until 2026-12-25 a
thread was made for each frame, and on a CPU with efficiency cores the
scheduler put most of those there, so the second machine's frames took
a third longer and the board waited for it (two linked `daytona2`
machines: docs/hw/model3.md, "Link play"). The end's `link step` line
says the machines' time and the step's (Model 2); `--stats` says them
each second (Model 3).
`--fast` (no drawing; 2,700 frames in the race, two runs each) gave the
emulation alone, every thread together, at 0.2 to 0.6 CPU cores at 60 Hz
for 2 to 4 players (a single game 0.3 to 0.4; these differ run to run more
than the players do, the JIT's translation of the race's code and the
other work on the machine); the full emulation speed is 900 frames a second
for two machines and 500 for four, 8 times real time. The sound boards cost
about 0.08 of a core each (a single game 0.4 against 0.3 cores without
sound; four players 0.9 with Player 1 loudest and 1.0 with All equal against
0.6 without; Player 1 only 0.7: one board), so **Player 1 loudest** costs the
four boards (0.3 core) and Player 1 only costs one. At 4 players
the whole player is about 1.3 cores of the 16 (emulation 0.6, the four
sound boards 0.3, drawing 0.3, the rest). Audio ran with four streams
without an underrun.

**The machines' threads.** Seat 0's machine runs on the main thread; each
other machine runs its frames on a thread of its own, kept for the session
(`link::Runner`: the machine is lent to it each frame and given back when
the frame is done, the frame a barrier). Up to 0.26.0 those threads were
made afresh every frame, and on a hybrid CPU (performance and efficiency
cores) the scheduler put most of them on an efficiency core: on a laptop
CPU with 6 performance cores and 8 efficiency cores, two machines, coin-start into the race,
4,400 frames at the arcade's pace on a headless sway (`tools/headless-sway`,
sound off, load average 0.7 to 1.8), 3 runs each alternating, the second
machine ended 71 to 88% of its frames on an efficiency core, and with its
kept thread 3 to 15% (counted by a measuring build, `sched_getcpu` after
each machine's frame). The end-of-session `link step` line (ms a frame, the
machines' slowest share in brackets) and the frame times, means of the 3:

| Game | Link step before → after (ms) | Slowest machine (ms) | Median frame (ms) | Second machine's frames on an efficiency core |
|---|---|---|---|---|
| `srallyc` | 0.76 → 0.58 | 0.60 → 0.53 | 0.80 → 0.63 | 88% → 9% |
| `daytona` | 1.28 → 0.92 | 1.10 → 0.88 | 1.31 → 0.97 | 82% → 7% |
| `sgt24h` | 1.68 → 1.54 | 1.56 → 1.52 | 1.67 → 1.51 | 74% → 4% |

The rest of the step, mostly the thread starts before, went from 0.10 to
0.18 ms a frame to 0.02 to 0.06. A Model 2 frame is short, so either way the
step is far inside the 17.4 ms frame. The longest frame of a run: `daytona`
5.8 to 8.5 ms before, 5.2 to 5.4 after; `sgt24h` 6.3 to 8.0 before, 6.3 to
7.4 after (no frame over 8 ms after in either). `srallyc` has one long frame
in every run, 10.6 to 14.5 ms before and 17.2 to 19.9 after, which with the
kept threads is frame 9 of the boot (the JIT's first blocks, under the
fade-in); none of its other frames went over 8 ms. Every run's combined
hash was the same before and after.

**GPU.** All the views share one device and queue; each machine has its
renderer (`gpu::Renderer::from_device`), its frame copy and its own
textures (the RAM of its game, its 3D layer, the 2D layers), so the memory
is per machine (`render ram` 7 MB and the 3D layer at the view's size, 10.7
MB at 480x360 views in a 1280x720 window and 25 MB at 1440x1080 views in
3840x2160): four machines hold about 60 to 80 MB where a single game holds
35 to 55. The draw thread draws the views on a thread each (one thread for
the view whose renderer it holds, scoped threads for the others), which
brought four views from 6 to 12 ms (drawn one after another) to about 4 (the
CPU work of each view, polygons, layers and encoding, is the cost, not the GPU). The render
resolution is the view's size, so a smaller cell draws fewer pixels.

What the picture styles cost with four views (1280x720 window, the same
race, draw ms a draw / GPU memory held by the allocator): original 4.1 / 64
MB; anti-aliasing 4x 4.3 / 111 MB; 8x 4.2 / 157 MB; bloom 50 4.4 / 68 MB;
the former CRT look 3.7 to 5 / 80 MB; 4x, bloom, CRT and depth together 5.2 / 166
MB (158 MB, 293 MiB in the process, at 3840x2160 with 4x anti-aliasing).
The costs are the same per view as a single game's (`docs/gpu.md`)
and the memory is the same times the players, so the multisampling
targets are what to watch on a small GPU: 8x with four views holds
about 90 MB more than none. None of them came near a refresh.

**Degrading.** Four machines hold 60 Hz here with room, so nothing degrades
by itself: the render size follows the window (a smaller window or fewer
players draws fewer pixels), and the options for a slower machine are the
sound mode (Player 1 only), anti-aliasing off, and a smaller window. A
machine that cannot keep up is paced by the clock as a single game is
(`sync`); there is no automatic reduction of the internal resolution, which
none of the measured runs needed. *Unmeasured:* a slower GPU or CPU; four
machines at 120 Hz; the pad's menu in link play beyond the checks above.

## Players

Who plays, whatever the game. The rules are in `crates/play/src/players.rs`
(tested without a controller or a window), the screen in
`crates/play/src/launcher/players.rs`, one cabinet's routing in `cabinet.rs`.

- **Just you** (how reModel starts). The mouse, keyboard and every controller
  play player 1. Buttons from all of them count. Sticks, triggers and pedals
  come from the controller last used on purpose: any button at once; a stick
  or trigger held past half its travel for a tenth of a second (a worn stick
  drifts to about a quarter and a knock is shorter). The keyboard and mouse
  never take them. What one controller still holds when another takes over
  stays until it is let go, or the other moves that same axis. A light gun is
  aimed by whichever was used last of a controller and the mouse (moved 40
  pixels over a tenth of a second or more, or clicked); a key takes nothing.
  Moving the mouse never makes a controller player 2. A second player exists
  only where a named device or key is bound to player 2's controls.
- **Players set.** On the Players screen, **both shoulder buttons** held
  together, a light gun's fire button (a gun is a device the game's controls
  name for a trigger), in a gun game **Start** held (for a gun read as a pad),
  a wheel's button, or **Space** or a click for the mouse and keyboard takes the lowest free place: two on one
  cabinet, four in split screen. Every other button works the screen. The mouse
  and keyboard are one player's; a wheel brings the pedals and shifter bound
  with it, and twin sticks bound together are one player's. Each player's coin
  and Start are on their own device; Service and Test on the keyboard always
  work. A device that is nobody's does nothing in the game and still works the
  menus. It lasts until reModel closes. Taking the last player out is Just you
  again. A game with fewer players looks only at its own places: with none of
  them taken it is Just you.
- **One controller seen twice** (joins within 50 ms, issue #32) joins one
  player, and they stay one until taken out: take them out and have each press
  again, a moment apart, to separate two people.
- **A lost controller.** When a set or kept player's device goes in play, the
  game pauses under a box saying whose (a Model 2 game or a Model 3 set
  alike, by one code: `lost.rs`). If it comes back, the box says so and
  the game stays paused until **Resume**. Another controller takes the place by
  its joining press (the two shoulder buttons held, Space for the keyboard, a
  gun's fire button, a wheel's button); a button held as the box closes is not
  the game's until let go; **Players** opens the page; **Play on
  without player N** goes on with the place empty (with nobody left, every
  device plays). Focus starts on Players, and no press counts for the first
  second. Under a menu or photo mode the box waits until that is closed. A
  network game cannot pause, so there it says so and every device plays. There
  is no box in Just you, or in a scripted or replayed run. A controller comes back by its serial number, or in the same port, or, in
  another port, when it is the only one of its model connected and no other
  lost controller could be it. A spare seen while the player's own was there is
  never taken for being one of its model; otherwise join with one, which fills the lost place first.
  When a game starts and none of its players' devices are there, everything
  plays, and a notice says so.
- **One player games.** The same page: nothing needs setting, and setting
  one player keeps the game to one device. The rumble controller is chosen on
  the card and remembered between runs; with players set, player 1's rumbles.
- **Kept** (in `players.txt` in the data folder): the same, saved for one kind
  of cabinet or for every game, the narrower winning. A controller is told apart
  by its name, gilrs' UUID, its serial number where it has one (Linux) and
  where it is plugged in. An earlier version's `seats.txt` is not read.
- **One cabinet** (a game with a second player's controls: `vf2`, `doa`,
  `fvipers`, `vstriker`, `schamp`, `lastbrnx`, `dynabb97`, `zerogun`,
  `pltkids`, `rchase2`, the light-gun games ...): player N drives the game's
  player-N controls with the layout made for player 1, so player 2's buttons
  (`punch2`, `start2`, `coin2` ...) take the keys and pad buttons of player 1's
  counterparts. A binding given to a player-2 button on the Controls section is
  kept for player 2.
- **Light guns.** The mouse aims the keyboard's player's gun, and a pad aims its
  player's gun with its sticks (a crosshair per player), fires with its fire
  button (the right trigger or A) and reloads with the left trigger or B (no
  crosshair from the player in the games that draw their own). A stick can
  instead point the gun ("Aiming a gun with a stick", below).
- **Play together** on one screen: player N plays machine N (P1 top left, ...);
  a place nobody holds has neutral controls, its machine staying on the grid.
  `--link-keyboard off` keeps the keyboard out for that run. A press during play
  joins nobody: open Players from the menu.
- **A Model 3 set** asks the same model, through the same code
  (`players::Players`, `cabinet::player_bindings` for its keys): player N plays
  the set's player-N controls (its bindings say whose each input is), and with
  just you every device plays player 1 ("The Model 3 player's menu", Players).
- **Network play**, recordings and scripts: everything is player 1, or what the
  script says, as before.

**Ways in.** The pause panel's **Players** row (second, under Resume; Back
returns to it with the game still paused), the **Players** row on a game's page,
**Play together** on a game's page, and the box over a lost controller. Play
together asks who plays: with nobody set the page opens setting. The other ways
show it as it is. On a
card, **Buttons** (**Wheel and pedals** for a wheel in a driving game) opens
Controls on that device's tab, and Back returns to the card.

**Notes.** A controller connected while reModel runs, and nobody's, is named
once (several at once: one note after another, eight seconds apart; a wheel
not set up yet is told of as that instead): in the launcher with a **Players** button (Ctrl+Z, or View on the home
screen where View has nothing else to do), in a game by a
corner notice (not in a one player game with just you). A game that starts with
players set or kept says who plays ("Player 1: mouse and keyboard.
Player 2: DualShock 4. Kept for light gun games.").

The **Players screen** has the settings screen's bar ("Players", the game at
the right), a line saying where things stand, a card per player, the devices
that are in none, and one press starts. It has three states:

- **Just you**: one card, the device in charge (the one you last used) and
  behind it the rest ("Also player 1"). **Set who plays** starts setting. In a
  one player game the card also chooses the **Rumble** controller ("The
  controller in use", or one kept to).
- **Setting**: a card per seat, filled in the order the joins come. An empty
  one says how each kind of device joins. **Start again** empties them;
  **Done** keeps what is in (nobody: just you). Leaving any other way (Back,
  closing the menu) puts the setup back as it was.
- **Set**: each card has **Swap with** or **Move to** the other player (with
  three or four, **Move…**, a list of the places) and **Take out**. **Keep
  this setup** is Not kept, this kind of game, or every game; **Set again**
  starts over (then **Done** with nobody in is just you); **Play** (**Start,
  N players** for Play together, **Done** from the pause menu) starts.

Devices in no card are listed below ("Not in yet", "Not playing": they work
the menus, not the game). Where a player's device is not connected the page
says so. The cards are P1 cyan, P2 red, P3 yellow and P4 green, two side by
side, three or four two by two where their pictures are. A device's picture
goes by its kind; a controller bound by name is drawn as the game's (gun,
wheel, twin sticks, arcade stick).

It is opened from the game page (**Players** for a cabinet; each count under
**Play together**) and over a running game (**Players** in the pause menu).
Opening it moves nobody.

Played by hand with a DualShock 4, the mouse and the keyboard on Linux and
macOS: swapping between them alone, two players, and a set controller keeping
the others out. *Not tried by hand:* two controllers of one model, two guns,
and set players in a network game (tested with stand-ins).

## Network link play (a LAN)

The same linked cabinets, each on its **own machine**: every player runs
reModel, one **hosts**, the others **join**, and each window shows its own
cabinet. The link board's blocks travel between the machines over UDP, in
lockstep (`remodel-linknet`, `docs/hw/link-board.md` section 12). Sega Rally
(`srallyc`, 2 to 4 machines), Daytona USA (`daytona`, 2 to 8), Manx TT (`manxtt`, `manxttc`) Indianapolis 500 (`indy500`), Motor Raid (`motoraid`), Wave Runner (`waverunr`), Super GT 24h (`sgt24h`) and Over Rev (`overrev`) can, and so can Virtual-On (`von`, `vonj`: 2), Sega Touring Car Championship (`stcc`, `stcca`, `stccb`: 2 to 7) and Ski Super G (`skisuprg`: 2 to 4).

**Hosting.** `make play GAME=srallyc PLAY_ARGS="--host"` (or `remodel-play
--game srallyc --host [PORT]`; the port defaults to 47890), or in the launcher
the game page's **Play together** (key L, or the pad's View button), then **Host a game**. The panel shows this
machine's LAN address and port ("192.168.1.20:47890"), lists the players as
they join with their round trip, and has **Start the game** (at least two
players). `--net-players N` starts by itself once N players are in, and
`--net-delay sharp|smooth` picks how the Automatic delay follows the network
(below, "What must match"). The host
is player 1: CAR 1, the master, and the one whose settings everyone runs
(its own settings file for the store the game keeps them in: `eeprom.bin`, `io-settings.bin`
or `sram.bin`; Super GT 24h's coin settings are in `sram.bin` as well, and are sent too; a file that is missing, of the wrong size, another set's or version's record or
with a bad checksum is not used, and the session starts from the game's default settings, with a
line in the log saying so; for the EEPROM games the file is exactly 128 bytes with the game's header and a record the game keeps: its checksum right in every copy, or for Super GT 24h, whose test menu saves a changed setting under a stale sum that the game keeps, the marker word in the first copy; Super GT 24h and Over Rev share a header, so there another game's record is refused by its marker and checksums; a file the game never saved, all ones, is the defaults without a line).

**Joining.** `remodel-play --game srallyc --join 192.168.1.20:47890`, or the
game page's **Play together**, **Join a game**: type the host's address
(the port may be left out) and press Enter, or pick a host the panel found on
the network. A host that does not answer yet is asked again for 30 seconds (the panel says "Waiting for the host at ..." with the seconds left; Back cancels), then it says no answer. The list merges two ways of finding hosts (see **Finding hosts
and names** below) and shows each host's name, game and players ("Alex   Sega Rally
1/4"); a host you cannot join is greyed out with the reason (another reModel
version, other ROMs, a game you don't have, full, already starting). Each joiner
is the next player. The window then shows the
game's boot, board check and link attract by itself, like the same-screen
set; coin up and start as at a row of cabinets.

**Games on your network.** While the launcher is open it listens for hosts
over mDNS; when one is hosting a game you have, on the same reModel, with a
seat free, a banner at the top says so ("Sam is hosting Daytona USA · 1/4")
with **Join** (click it, press J, or move up to it with the pad), which opens
that game's page at Play together, with **Join** that host the first row;
choosing it opens the join page already connecting to the host. On the join page an address is typed in its row (A on a pad: the on-screen keyboard) and joined when it is kept. The join list shows
each host on two lines: its name and game, then the players and address, or
why it can't be joined.

**Finding hosts and names.** A host in its lobby advertises itself two ways, and the
join list merges them (one entry per host, found either way):

* **mDNS / DNS-SD**: the service `_remodel._udp.local.` on the host's real
  port (any port, not only 47890), with a TXT record of the game set, the
  reModel version, a hash of every chip of the set and its id (what the session agreement
  compares), players and seats free, the delay D it would start with, the lobby
  state and the host's name. The record is updated as players join and leave;
  the advert is withdrawn when the lobby is full or the start is under way, put
  back if a seat frees up, and withdrawn with a goodbye when the host exits or
  closes the lobby. It uses the shared multicast port 5353 as other mDNS
  responders do, so Avahi or Bonjour on the same machine is fine.
* **Broadcast**: a datagram to 255.255.255.255:47890 that hosts on the default
  port answer, kept as the fallback. If mDNS cannot start (no multicast on the
  machine) reModel says so once on the console and carries on with the
  broadcast alone. Typing an address always works.

Each player has a **user name**, kept with the player's settings
(`player_name` in the settings file), edited on the game page's **Play together**
level or in the lobby while hosting (those who have joined see the change), `--name NAME` for one run. It is "Player" until you change it (never the
computer's or the account's name; a name already saved is kept); it is trimmed to printable characters, at most 16. The host's lobby
lists the players by name, the join list shows the host's, and the status line
and the leave notices use them ("Sam left - racing on"). Two
players with one name are shown "Sam" and "Sam (2)". Names are only shown: they
are not part of any machine's state or hash, so the same inputs still give the
same state hashes.

**What must match.** The same game (a variant is its own game: the same version of the title), the same ROM files (a hash over every chip the game loads, not the program alone, so a set with one other data or sound chip is refused), the same reModel version (the crate version) and protocol (9). A joiner
that does not match is refused with the reason. The host picks D, the link
delay, from the measured round trip (one frame per 17.4 ms, the arcade's frame,
of one-way delay, rounded up, plus one): on a wired LAN 1 or 2, over Wi-Fi 3 to 5;
on Automatic within its range (2 at least, sharp's 5 at most). That is where it
starts, not where it stays: with the host's **Input delay** setting on
**Automatic** (the default; Game settings, Players, "Input delay when hosting"), the host sets D from how late the
records arrive (below, "Lateness"): each pair of machines needs 1 + the
half-sum of their lateness of each other's records + a quarter frame, rounded
up, and D follows the largest need. It rises as soon as the need is above D,
and comes down a frame at a time once the need has stayed lower, never below 2.
How is the host's **delay profile**, `--net-delay sharp|smooth` on the host's
command line (there is no menu entry; the hosting page and the "Input delay
(hosting)" row name it; the joiners take the host's, it comes with the start):

- **sharp** (the default): the need covers 95 records in 100 over about the
  last 10 s, and comes down a frame at a time once the last 5 s fit a lower D
  and have for 2 s (about 7 s after a spike ends); D never goes above 5, and lateness beyond that is short holds. A
  spike costs a frame or two for as long as it lasts and is gone a few
  seconds after it ends: on the Over Rev spike below, D 2 to 4 and back to 2
  7 s after its end.
- **smooth**: 99 records in 100 over the last 512 frames (about 9 s), up to 8,
  and a frame lower only after 30 s at or below it: fewer holds through a
  spike, the extra frames kept longer (back within 60 s).

A slow or loaded machine, a schedule offset, a pause and a change of D cancel
out of the half-sum, so they do not move D (holds from a machine that makes
fewer frames than the others are that machine's, and no D cures them); the
held share is still shown and logged, and drives the schedule slip below.
The host announces each change in its own
record, a few frames ahead; every machine switches at the same frame, so the
picture and the state stay what they would be anywhere (`docs/hw/link-board.md`
section 12.7). The cost is felt as a frame later controls and the others' cars a
frame older for each frame of D; the game is not interrupted. **1 to 6 frames**
pins D at that value (and `REMODEL_NET_DELAY=N` does, for any value); the joiners
take whatever the host does. `remodel link-net` (below) has `--delay`,
`--auto-delay` and `--delay-plan`.

**Playing.** Controls are a single player's: the keyboard and the first
gamepad, the game's own bindings. A badge at the top of the window says how
the link is doing ("The network badge and panel", below). D follows the
host's changes, and the console says "delay 3 -> 5 frames from frame F"
(`--perf-log`'s `delay` line adds why). Lockstep never
guesses, so a late packet holds *every* machine's frame and a slow machine slows
everyone; the cure is a larger D (which Automatic applies by itself) or a better
network. A network game's frames run on a timer in the player's event loop
(`linknet::NetPacer`, docs/hw/link-board.md section 12.9; nothing spins), not on
redraws: each frame when it is due on the arcade clock, a held frame tried again every
half millisecond (so it runs when the record lands), the connection served every 2 ms,
and a redraw only shows the newest frame. So a window whose redraws come 50 ms apart,
or one that is hidden, still makes all its frames and answers the others on time (rc6:
redraws 50 ms apart on Sega Rally's boot made 2 frames of the 3 due, 62% speed; rc7
made them up but the others read a 50 ms link and D rose; why those redraws were 50 ms
apart is not confirmed, a display or compositor that slows on a still picture is
suspected; `REMODEL_TEST_REDRAW_MS=N`, test only, spaces redraws N ms apart, `make
link-slow-redraw-test`). A machine 8 frames behind its clock is slow, not late: its
clock starts again rather than sprint. A paused machine tells the others, and the waiting
it causes is not a hold: it moves neither D nor the verdict. No player action pauses a
network game (the menu runs it on, photo mode is refused, the launcher leaves the game):
the pause is there for the protocol and its tests, and `REMODEL_TEST_NET_PAUSE=SECS@AT[,SECS@AT...]`
(test only) pauses a player SECS seconds from AT seconds after it started, as the
owner's races and the simulator do. The audio is not slowed by a hold shorter than
about 100 ms (6 frames): the sound queue, kept about 100 ms deep in a network game
(below), absorbs it as far as it is deep, and only a longer hold, or a game that is slow with nothing held,
slows the pitch as it does in a single-player game
(`model2::pacing::Pace`, `sound::net_feed`). That forgiveness is for hiccups:
once the frames run over the last five seconds are under 97% of those due
(a machine ahead of the others, held at every boundary) the audio follows the
frames really made (`sound::NetFeed`), so the queue does not drain.

The queue's floor in a network game is set by the audio device (`sound::Device`,
`sound::net_floor`, `sound::Aim`). A device takes audio in pulls, not single
callbacks: PipeWire through ALSA asks for two 512-frame buffers back to back (21.3 ms
at 48 kHz), CoreAudio for 1024 frames at 44.1 kHz (23.2 ms). Callbacks under 2 ms
apart, each under half the one before's length, count as one pull; the largest pull
is kept, fading over a minute, and the stream's first second is left out. The floor
is that pull, a frame, a 3-frame hold and 10 ms: about 101 ms with PipeWire, 103 ms
with CoreAudio, 122 ms with a 2048-frame quantum. The rate control keeps the queue's
low point (the least left after a callback over the last half second to a second),
not its level just after a redraw, at 3 frames and 10 ms
(`NET_FLOOR_HOLD_FRAMES`, `NET_MARGIN`), so a 3-frame hold at any moment still
leaves 10 ms. The old floor (58 to 80 ms, read at the peak) left 20 to 30 ms at the
low point, and single short holds ran it dry in the owner's races on a Linux PC and a
Mac. The cost is latency: about 30 to 40 ms more queued with a 21 to 23 ms pull.
After a hold the low point reads low for up to a second after the queue refilled,
so the pitch trims down that long (`make link-listen` plays it).

During a spike the aim is 150 ms instead: more than 3% of the last second's
boundaries held, a hold longer than 3 frames, or an underrun. A machine's own stall
(a redraw gap with its frames caught up after) is not a spike. The aim goes back to
the floor 10 s after the last, through the rate control's trim, not a step. A
stretch of trouble still runs the queue dry, fewer times: each long hold takes more
audio than the trim gives back before the next. Trouble in a session's first 10 s is
left out. `--perf-log` prints an `audio device` line once the pull is known (and
again if it grows; on the console too) and an `audio floor` line at each change of
the floor, with its cause. `REMODEL_TEST_NET_AUDIO_MS=N` (test only) fixes the floor
at N ms and turns the spikes off.

The model tests in `sound.rs` run the real queue, device measures and rate control on
a made-up clock (three devices, 60 and 120 Hz redraws, 10 minutes of 1- to 3-frame
holds every 4 to 12 s and a 57 ms one a minute): no underrun in any case, where the
old rule gave 0 to 30. Two cases still run dry by design: a machine's own 57 ms stall
half a second after a 3-frame hold, and a stretch of 3- to 6-frame holds (2 to 4
underruns in 10 s). Not yet confirmed in a race between two machines.

Single-player games keep their 50 ms floor and their level read after a redraw;
their target now counts the device's whole pull and one callback over the redraw gap
(2.8 ms more queued with PipeWire at 60 Hz, the other devices unchanged).

The pitch in a network game is limited further. A hold of 100 ms or more
is fed to the rate control as frames not run, and the pace it follows then
stays down for a second or more after the queue has refilled, which was heard
as a tape slowing (down to 650 to 800 cents low, with the queue over 250 ms
against a target of 70 to 77 ms). In a network game the pace is not followed
down while the queue is at or above its target, and it never pulls the pitch
down by more than about 100 cents, a semitone, plus the queue's own trim
(`sound::NET_PITCH_CAP_CENTS`; picked by ear against 150 and 200 under
`wifi-spiky`). A hold deeper than the queue drains it, and it re-primes after
a short gap instead of sliding lower (it starts again once a full target of
frames is queued). Neither rule applies while the game is
steadily slow, and then the pitch follows the game down as in a single-player
game, since a capped pitch would let the queue run dry every second or two for
as long as it lasted. That is told from trouble on the link by the holds, not
the rate: at least 5 of the last 6 seconds ran under 95% of the frames due
with no hold of 1.5 frames or more in them, the longest of those still on at a
redraw and those that ended between two (`sound::NetFeed::steady`); a hold of 6
frames or more ends it at once, and it has to be seen again. A slow peer or
computer gives that (the other machine is held a frame at a time, the slow one
not at all; measured at 90%, where the cap alone drained the queue 68 times a
minute; at 95% the cap alone is enough). Below about 67% of the frames the
waiting machine's holds are 1.5 frames or more, so it is never taken for steady
and stays capped. Wi-Fi trouble holds for several frames at once: at the start
of a phased run the game made 70 to 90% of its frames, most seconds with holds
of 2 to 5 frames and now and then 6 or more, which is capped like the rest,
not followed. The queue's trim is 1% as in a
single-player game above its target, but up to 3% (about 50 cents) below it
(`Pace::NET_QUEUE`), so that holds the game forgave, which are never made up,
are refilled while up to 3% of the time is held, the share at which the game
is called slow; with the 1% trim the queue ran dry again and again from about
1% held. Below the target the trim is twice the queue's offset from it
(`Pace::NET_QUEUE_GAIN`), capped at that 3%, so it is full from a queue half
empty. The model test (`sound.rs`, periodic holds, 120 s) gives no underruns
with forgiven holds of 2, 3 and 4 frames at 0.5, 1 and 2% held against a 101 ms
target (the floor with PipeWire's 1024 quantum; the queue's lowest 28 ms or more, the
pitch 25 to 53 cents low), and with 2- and 3-frame holds against the 62 ms low point
that floor keeps (the level in that model; lowest 12 ms or more, 38 to 53 cents low),
and at 3% held with one-frame holds (81 to 101 cents low). 4-frame holds are deeper
than the floor covers and make a spike. (Measured against the floors before them, 80
and 58 ms: at 2.5% held the queue still stayed up, lowest 8 to 30 ms, but the pitch
sagged 66 to 92 cents; with a gain of 1, 4-frame holds at 80 ms ran dry from 2%
held: 15 underruns in 100 s.) The trim multiplies on top of the capped follow, so the pitch can
reach about 152 cents low (about 117 before), not the 100 of the cap alone: an
open decision for the owner, with the gain. Upward correction is as in a
single-player game, and single-player and same-screen link audio does
not take this path (a network game is never also a same-screen one).
`REMODEL_TEST_NET_PITCH_CAP_CENTS=N` (test only) sets another cap; 0 or `off`
turns both rules off, for the old behaviour. `REMODEL_TEST_NET_TRIM=F` (test
only) sets the trim below the target (0 to 0.1, default 0.03; 0.01 for the old 1%; other values are reported and the default is used). `--perf-log`'s pitch range
shows the effect.

**One clock.** Every machine in a network game paces on the exact arcade clock
(57.52 Hz), whatever its display, as with variable refresh or `--exact`: the
machines must make frames at one rate, and a machine following a 60 Hz display
would make them 4% faster than one on the exact clock, so it would wait on the
other at every frame. The
Automatic delay reads the records' lateness, in which such an offset cancels,
so a hold that runs on boundary after boundary (a machine ahead of the others)
does not move D (`docs/hw/link-board.md` section 12.10). On a 60 Hz display the exact clock
repeats a frame about every 24 refreshes (the usual judder of exact speed),
which is inherent to one clock for every machine.
Two machines on one clock keep a fixed offset between their frame times, so
the earlier one can wait for the other's records for much the same time at
most boundaries, indefinitely (a "held 100%" on a healthy link). When a
15% of 60 boundaries (9) waited, the machine moves its frame schedule later (again in a later window, while waits persist),
by the median of those waits (if it is 2 ms or more, under a frame) (`pacing::Slip`; the log says "schedule moved N ms
later"): no frame is dropped or repeated, the records and D are untouched. A
wait under 1 millisecond is not counted as held anywhere (the held frame is
tried every half millisecond, so shorter is timing noise). The service and test
switches are let go in a network game, whatever they are bound to; pressing
one shows a notice.

**The network badge and panel.** Two readouts say how the link is doing, and
neither has a setting or a flag.

- *The badge* replaces the old status line. With the performance overlay Off
  it is a pill at the top centre: "Link · 2 players · Delay 3 · 12 ms", dim
  while the link is fine, and when something is wrong the cause in red and
  "F7 for detail" ("Venom too slow · 92% speed"). With the
  overlay up it is only the cause, and absent while the link is fine, since
  the overlay shows the delay and the held share: with Full in the top
  corner the overlay is not in, with Compact under the Compact line. A
  boundary held for over a quarter second shows "Waiting for Venom" in
  yellow.
- *The Network section* of the Full overlay: five rows. The **verdict**
  with its dot; **Delay** (auto with the profile, or fixed), in frames and ms,
  "(limit)" at the top of the Automatic range (5 for sharp); **Held, 10 s**: the boundaries that waited 1 ms or
  more, as a count of the last 575 (ten seconds) and that count as a percent
  (yellow over 10%, red over 30%), with a strip of the same boundaries below,
  one column per boundary, taller for a longer hold (0 to 4 ms; red past a frame);
  **Round trip** with the 95th percentile; and a last row that names the
  machine the verdict is about: **Slow** (this machine with its speed and
  emulation time, or a peer with the speed and its frames made), **Paused** (the
  machine whose program did not run for a moment, and for how long), **Ahead** (held
  share and lead in frames), **Network** (what the records showed), or
  **Others** (level, or lining up, with the largest held share) while the link
  is fine.
  In a window too small for the panel the histogram is left out.

The verdict (`netverdict::decide`) reads facts that are the same measure on every
machine, so two machines say the same thing (docs/hw/link-board.md 12.10):

- every machine's **held share**: the boundaries that waited 1 ms or more over the
  last 4 s (the warm-up's 300 left out), this machine's own and each peer's as it
  sends it in every data packet;
- every machine's **frames made** against the frames its clock made due over the
  last 5 s, its waits for the others and its stops left out (a wait still going on too), also
  sent in every data packet: a slow machine reads 90% on every screen, a machine
  held by it 100%, one on a fast clock over 100%; a pause starts it again;
- the **lateness** of the records: the worst pair's half-sum and the D it needs, and
  the pair whose records of the last 5 s came latest beyond the least D of those
  seconds (a hold before a raise was still the network's), of every pair: each
  machine sends its largest half-sum of the last 5 s with each other one, so a third
  machine sees spikes between the other two;
- each machine's **schedule offset** against this one's (the median of the last 2 s),
  from which each machine's lead over the one furthest behind;
- the **wait in progress**.

In this order: **Network** ("No records") when a wait has gone on for a quarter second or
more, whoever's frames are made (first, so that figures gone stale, as on a machine the
others have dropped, never read as a slow machine). Then **Slow** when the session runs under 98.5% of the arcade clock and a
machine makes under 98.5% of its frames due: the one making fewest, named on every
machine (a peer slow by under a millisecond a frame holds the others on few
boundaries, and is still the one named): each machine's figure is compared as the
peers have it, in whole percent, and a tie goes to the lowest host. This machine's line gives its emulation
time; when that is under half a frame period it says its emulation is fast and to
look at its display or pacing (the main thread kept from its frames), with its
redraws a second; the other machine's line says the slow one's own screen says why.
Then **Paused** when a machine's program did not run for 60 ms or more
in the last 5 s (a PC that stalled; every machine waited for it, as lockstep requires):
"P3 paused for 1.1 s (its program didn't run; often background software): every machine
waited for it. Not counted as slowness", the longest pause named, on every machine, for
about 5 s; the stop is left out of that machine's frames made, so a one-off stop never
reads as too slow and does not move D, while a machine slow all the time is still Slow;
`net.txt` counts this machine's stops (issues #54 and #45). Then, with the session slow or a machine held on over
10%: **Network** when the worst pair's half-sum needs more D than is set (a fixed D,
or Automatic at its profile's ceiling); else **Network spikes** when records of any
pair of the last 5 s came later than D covered (with the latest and D, and with three
or more machines the pair: "records between P2 and P3 came up to 95 ms late"). Then,
with a machine held on over 10%: the machine held most is **ahead** when its schedule
is 0.5 frames or more ahead of the furthest behind ("check its pacing. Network
fine."; after spikes, since a machine waiting for two that wait for each other's late
records is ahead of them because of the network); else **lining up** (fine) when the
machine held most is ahead by 2 ms or more, the least offset the schedule slip
(above) acts on ("P2 is a little ahead (5 ms, held 22%); the machines are lining
up"; on the machine itself the line gives what the slip moved in the last 10 s, and
promises no move it has not made); else **Settling** (fine) when a machine is held,
with the same held share on the row and the line, or when the session is slow while
a machine's frames made are not known yet. Otherwise fine: a session a little under
speed with every machine making its frames and nothing held is a passing dip (four
players booting on one computer read 97 to 98% for a few seconds), not a cause. A network verdict always has
lateness evidence, a slow one a machine short of frames, an ahead or lining-up one
an offset. Each verdict and each fine one (fine, settling, lining up, alone) is its
own: a change between any two shows once the new one has held for 2 seconds, and is
logged. Nothing is shown for the first 575 boundaries (10 seconds): the windows it
reads and two machines that started apart settle in that time, and the speed starts
again when it ends. A pause on any machine starts the speed again, and the verdict
on show stays meanwhile. With the other players gone there is no verdict ("Racing
on alone"). The speed is the frames made over the last five seconds. In the
simulator (`make link-sim`, the player's `netsim`) the verdicts shown are checked
over whole sessions: fine throughout on clean links (two and four machines) and with
50 ms redraws; Slow about the slow machine on both for a peer at 90% and at 97%;
Ahead about the machine on a 10% fast clock, on both; Network spikes for the Over
Rev spike and for spikes past the sharp profile's D 5, then fine; with three
machines and spikes between two of them only, Network spikes on all three; "No
records" during a 4 s outage, then spikes, then fine. **Not confirmed:** the wording, and every line
but fine on two real machines (the owner's races).

`net.txt`: Help > Report a problem adds it to the zip of a network game,
ticked for every kind of report: the verdict, each machine's role, held
share (the 4 s one each sends), lead (frames, from the schedule offsets) and round trip, this machine's speed, the delay and its changes
with what was known of why, the lateness of the records (below), holds by
length and the longest twelve, the audio, and the traffic (the resend timer's count says little above a
12 ms round trip: every record is sent again before its acknowledgement). Other
players are written P1 to P8 by host (this machine marked), and there are no
addresses. The logs (`play.log`, `--perf-log`) write the other players as P1
to P8 too, in the verdict, `delay` and leave lines. The counters are kept in every network game, without
`--perf-log`.

**Lateness, which Automatic reads.** Each machine stamps its own
record of a frame when it makes it and each other machine's record of the same
frame when it arrives, from the moment the link is up (not while the games load);
the half-sum of the two machines' lateness of each other's records, frame by frame,
is the network's share of the time and nothing else (a
slow machine, a schedule offset, a change of D or a pause cancel out:
docs/hw/link-board.md section 12.10). Each machine sends everyone its
percentile of it (the profile's: 95th for sharp, 99th for smooth), rounded up
to the quarter frame, and the host sets D from the largest ("What must match",
above). `--perf-log` writes a `late` line a second, `late D 2 target 2
profile sharp pairs P1-P2 0.25 offset P2 +1.2`: the D in force, the D the pairs
need, the session's delay profile, each pair's half-sum (the profile's
percentile, frames, rounded up to the quarter) and this machine's offset
against each other one (ms, plus when this one is ahead); the `delay` line of a
change names the pair that asked for it. `net.txt` has the same under `lateness`, with each other machine's
half-sums counted by whole frames, and its `delay` line names the profile.

*Test hooks.* `REMODEL_NET_FAULTS=latency=5,jitter=10,loss=1,dup=0,seed=7` adds
`remodel link-net`'s faults to what the player sends; `remodel link-net --faults SPEC`
takes the same text. A delayed datagram is sent when the session next polls, so in
the player a delay is rounded up to the next poll (every 2 ms, every 0.5 ms while a frame is held),
and delays shorter than that mostly disappear: for realistic timing put a UDP proxy
between the machines instead. The faults are seeded, but a live run is not
repeatable (the clock is wall time and what is sent depends on timing): the same
seed and the same sends at the same times give the same faults, which is what the
unit tests feed the model. A spec that does not parse (a misspelt preset) is
reported on stderr and the run goes on with no faults; with faults in force
the session-start line in `play.log` is followed by a `net faults:` line. The text is comma-separated items, preset names among them:

| item | meaning |
|---|---|
| `latency=MS`, `jitter=MS` | added one-way delay, plus up to this much more, random |
| `loss=PCT`, `dup=PCT` | independent loss; a datagram sent twice |
| `burst=PCT`, `burstlen=N`, `burstloss=PCT` | burst loss, a good and a bad state: the chance per datagram of entering the bad state, the mean datagrams in it (default 5) and the loss in it (default 80); `loss` still applies in the good state |
| `reorder=PCT`, `reordms=MS` | a datagram is held back `reordms` (default 10, randomised 0.5 to 1.5 times) longer, so later ones pass it |
| `stall=MS`, `stallevery=S` | nothing is delivered for about `stall` ms (0.75 to 1.25 times), then all of it at once; a mean of `stallevery` seconds (default 10) between stalls, 0.5 to 1.5 times, from the seed |
| `seed=N` | the seed |
| `wifi-good`, `wifi-busy`, `wifi-bad`, `wifi-spiky`, `overrev-spike`, `clean` | presets; later items override a preset's fields (`wifi-busy,seed=3,loss=2`) |

Conditions that change over a run are `;`-separated phases: the first segment is
the base (the seed, `cycle=1` to start over after the last phase, and the
conditions each phase starts from), each later one is `SECONDS:ITEMS`, e.g.
`seed=3,cycle=1;20:clean;15:wifi-bad` is 20 s clean, 15 s bad, and again. A phase
that names a preset starts from it, not from the base; `seed` and `cycle` in a phase, and `--latency`, `--jitter`, `--loss` or `--dup` beside phases, are errors; the last phase stays in
force unless `cycle=1`. The presets are plausible numbers for a home network on
Wi-Fi, picked by hand, not measurements of one (the delays are on top of loopback's, and
apply to this machine's sends). Loss is given as the long-run share lost, bursts
included: `wifi-good` 2 ms + up to 4 ms, 0.1% loss; `wifi-busy` 4 + 12 ms, bursts
(0.5% a datagram, 4 long, 60% loss in them) with 0.3% between, about 1.5% lost in
all, and 0.5% of datagrams held back 8 ms; `wifi-bad` 8 + 30 ms, bursts (1.5%, 8
long, 80%) with 1.5% between, about 9.9% lost in all, 2% reordered by 20 ms and
0.5% duplicated; `wifi-spiky` is `wifi-busy` with a 150 ms stall about every 8 s
(a scan or power-save wake). `overrev-spike` is the one measured, not picked: a
two-machine Over Rev race whose round trip went from 25 ms to about 62 ms on
average (95th percentile about 93 ms) in bursts mid-race; it is 12.5 ms each way
for 40 s, then 20 s of eight bursts (2 s of 18.8 ms + up to 33.7 ms each way,
0.5 s calm between), and again every minute (it cycles). `make link-net-test ONLY="wifi-presets wifi-phases"`
runs two sessions under them and requires the hashes to equal `link-run`'s.
The same faults shape the links of `make link-sim`, a simulator of whole sessions (the
session, the delay rule, this player's pacer, holds, slip and verdict) on a made-up clock and
network: no ROMs, a few seconds, the same result every run (`docs/hw/link-board.md`
section 12.8).
`REMODEL_NET_DELAY=N` makes the host's D
that, whatever the round trip (it also turns the Automatic rule off for the session);
`REMODEL_NET_LOG=1` prints a `net` line a second with
the frame, D, the held share, the lead, the round trip and its 95th percentile,
the queue, the audio step, the underruns, the boundaries and holds, the pacing,
D's step, the redraws a second and this machine's stops so far, with their time (`--perf-log` prints it too, into the log file; `make link-race-check LOGS="HOST.log JOINER.log"` judges a race between real machines from those files: every machine's log, since a freeze is excused only at the frames where one of them logged a pause), a `netpeer` line
per other machine every five seconds, a `delay` line per change with its reason
and a `net verdict` line when the verdict changes and at the end. `REMODEL_TEST_REFRESH_HZ=N` (test only) makes
the player believe its display refreshes at N Hz, which a headless compositor
does not report, to exercise the display-following pacing.
`REMODEL_TEST_SLOW_EMU=F` (test only, 0.5 up to but not 1, wherever the game follows the clock rather than a
display: a network game, `--exact`, variable refresh, a headless run) makes this machine's clock
run at F of the arcade's, as a slow computer would (`0.9`: 90%), to measure the audio's pitch
against steady slowness. `REMODEL_TEST_NET_PHASE_MS=N` (test only) moves this machine's frame schedule in a
network game N milliseconds later once, at frame 600 (an offset, not a rate change; negative or
non-finite values are ignored), a steady offset from the others (past the delay's slack the other
machine then waits at every boundary, until it slips its schedule); nothing in the records, D
or a hash moves. `REMODEL_TEST_NO_SLIP=1` (test only) turns that slip off. The slip itself is
capped at one frame in any ten seconds and is skipped while a peer reports holds; the "schedule
moved" line says how much has been slipped in all. `REMODEL_TEST_EMU_MS=N` (test only) makes
every game frame cost N ms more (the main thread waits before it runs), as a slower computer's
would; `REMODEL_TEST_BLOCK_MS=N` (test only) holds the main thread N ms more at every redraw
that draws, as a draw hand-over waiting for the GPU would (`make link-boot-matrix
SCENARIOS="d5 d8 db"` runs a joiner with them).

**What is off.** Smooth motion and run-ahead (as in same-screen link play; their
rows in the menu are greyed during a game; the settings are saved for
single-player games, and stay off in network games),
temporal anti-aliasing (the row stays, but the game is drawn without it: there is
no motion recording, as in link play), texture packs' temporal parts, the bezel and photo mode as there, and
**save states, quick save/load, Continue and Start the game over**: the machines
cannot be saved or reset alone (the menu says so). The session's settings
are the master's and nothing of your own (EEPROM, resume state) is written.
**Esc** opens the menu over the game, but a network game doesn't pause:
the game runs on underneath (the menu says "Menu", not "Paused") with your
controls let go while it is open, so nobody else's race is held up.

**When a player leaves.** The game goes on for the players left. A player
who quits (the Esc menu, closing the window), whose machine crashes or whose
connection goes silent for 12 seconds is "gone" (the others show "Waiting for Sam · 7 s" meanwhile, the whole time; 12 s rides out a freeze of the other PC of 6 s, issue #45; a lobby keeps its own 5 s) (a machine not heard from at all since the game began gets 30 seconds, so a slow
start-up, with the game still loading when the others are running, is not a leave): a notice says so for a
few seconds ("Sam left - racing on", or "Sam's connection was lost - racing
on"; "racing on alone" when no one else is left), and the badge counts
the players left. The machines agree on the last frame they all have of the leaver's
data, share what one lacks, and from then on the leaver's car is held where
it was with the rest of its cabinet following the others, so the game's own
race clock, finish and next-game steps keep working (`docs/hw/link-board.md`
section 12.3). Nothing resets and no one is sent back to the launcher; leave
when you like from the Esc menu as usual. The last player left plays on
alone. **The host is no different** (the master's board role lives in the
games, the session is a mesh of equal hosts after the start), with one limit
seen in Sega Rally (Daytona did not end its race in the same test): when the *master* cabinet (the host) leaves, the others
finish the race and its results, but the next game's car select waits for
the master, so that is the end of the evening's racing; any other player
leaving costs nothing of that kind. When the master's machine leaves, a second notice
(and log line) says what that means for the game, where it is known (each game's
`LinkPlay::master_leaves`): Sega Rally's next race waits for it, and Daytona's race
can't finish without it (its lap count stops); other games say nothing more yet.

A machine that is dropped but still running (its game froze past the timeout and woke up)
is told, and ends: **"the other players carried on without this machine (nothing heard from
it for 12 s); they dropped it and this game cannot rejoin"** (when it was another player
that lost the connection: "(another player lost its connection to it)"; it ends once every
player it still has has said so; a machine with none left that has not was dropped by its own
timeout and races on alone). The others do not answer its pings meanwhile, so it cannot take
its own wait for a live session. Every machine should run the same version: a 0.21.2 machine
reads the notice as the others leaving ("racing on alone", it does not end), a 0.21.2 host
brings its own 5 s timeout to the session, and a 0.21.2 joiner does not send the notice.

**When it ends.** For a real error, or for a machine the others have dropped (above): if the machines' state checks
disagree (every 60 frames each host hashes the records it feeds its link,
the leavers' agreed last frames included; a damaged or misdelivered record
shows) the session stops on every machine with the frame and both hashes.
There is no rejoin: a player who left cannot come back into that session
(host a new one).

**Firewall and ports.** The host listens on UDP, default port 47890
(`--host PORT`), on all interfaces; its firewall must let that port in, and
for the mDNS list UDP 5353 as well (multicast 224.0.0.251; most desktop
firewalls allow it on a trusted network). Some Wi-Fi access points and
guest networks filter multicast or isolate clients: the host then does not
show up in the list (and the broadcast may be filtered too); type its address. The
joiner needs nothing opened. With three or more machines each machine's port
must be reachable by the others (the joiners' ports are random). Nothing is
opened or changed by reModel; there is no internet traversal: for play across
the internet use a VPN that makes the machines look like one LAN, or see
`docs/hw/link-board.md` section 13 for what it would take.

**Headless: `remodel link-net`.** The same session without a window, for
tests and tuning, scripted inputs and all:

```
remodel --game srallyc --input "coin1@1500-1504,coin1@1560-1564,gas=0xff@3430-99999" \
    link-net --host 47890 --nodes 2 --delay 3 --frames 4400          # on one machine
remodel --game srallyc --input "..." link-net --join 192.168.1.20:47890 --frames 4400
```

`--auto-delay [MIN:MAX]` (host) lets D follow the network as in the player (it
starts at `--delay`, or from the round trip), `--net-delay sharp|smooth` (host)
picks its profile as the player's does, `--delay-plan F:D,...` (host)
announces D becoming D at the host's frame F (a test: the change takes effect a
few frames later on every host). Each host logs `delay D -> D' from frame F` and
a last line `delay schedule (for link-run --delay-at): F:D,F:D`; `remodel
link-run --delay-at F:D,...` runs the same schedule in one process, and its
state hashes equal the hosts'. `--name NAME` sets the player name, `--no-mdns` turns mDNS off. `remodel link-net --browse [SECS]`
(`make link-browse`) lists the hosts found on the network over mDNS and broadcast
for SECS seconds (default 3) and exits: one line each with the name, game,
players, address, version, ROM hash, D, how it was found, and whether this
machine could join it.

Each prints its node's state hash (the same line `remodel link-run` prints for
that node with the same inputs and delay: they must be equal), the stalls and
the bandwidth. Fault injection for tests: `--latency MS --jitter MS --loss PCT
--dup PCT --seed N` (on what that host sends), `--corrupt-rx-at F` (damage a
received record: the state check must report it), `--tamper-byte OFF:V` (a
settings byte changed after agreeing: the host refuses to start), `--leave-at F` (say goodbye at frame F and stop: the others go on), `--starve H:F` (hold this host's records from frame F back from host H, so the others must relay them when it leaves); `--realtime` runs the machine at the arcade's 57.524 frames a second on the player's own pacer (`linknet::NetPacer`: frames when due, the session pumped every 2 ms between them), so the stall counts are those of
the player's pacing (otherwise the hosts run as fast as they can and wait for each other); it has no schedule slip
(`pacing::Slip`), so a host that starts ahead stays ahead, and its holds can read higher than a player's.
`make link-net-test` runs the whole set over loopback for every link game
(clean, 5% loss with 50 ms jitter, Wi-Fi-like faults, a settings mismatch, a damaged record,
a scripted change of D, the Automatic delay on a paced link in both profiles (on a clean
link it must not move; under Wi-Fi-like faults it rises, to no more than the profile's
ceiling), and, mid-race with two and with three hosts, a polite leave, a kill and the
host leaving, the others running on to the last frame) and checks every hash
against `link-run` (for a change of D, `link-run --delay-at` with the schedule logged; for a
leave, `link-run --leave NODE:F` with the drop frame F the survivors logged); it needs the ROMs.

## Keys

The player's own keys are the same for every game:

| Key | |
|---|---|
| Esc | menu (the game pauses while it's open) |
| F5, F9 | quick save, quick load (in photo mode, F5 saves the frame shown, also one scrubbed back to: `docs/photo-mode.md`, "Time") |
| F6 | the steering feel, or Direct and back (A/B; "Steering feel", below): a notice says which is on; kept for the game being played, not saved |
| F7 | the performance overlay: Off, Compact, Full, Off ("Performance overlay", below); saved |
| F8 | photo mode (docs/photo-mode.md): a dock along the bottom edge (tabs Camera, Time, Focus, Look, Effects, Frame; LB and RB switch them, Y hides it, Take photo or A takes the photo, B leaves), never a panel over the picture |
| F10 | wheel force off, while a wheel has it; the pause menu turns it on again ("Wheel force", above) |
| F11 | fullscreen; on a Mac also Ctrl+Cmd+F, as macOS keeps F11 for Show Desktop unless its settings say otherwise |

F1 and F2 are the cabinet's Service and Test switches, bound for every game (below).

### How the game reads the keys and buttons

The game reads its controls once a game frame (17 ms), as a level: what is held at that
moment. A key or pad button pressed and let go between two reads would never be seen, so
the player keeps every press since the last read and the next read sees it held, for one
frame; the read after it sees what is held then. A normal press is not made longer, and
the arcade's own timing is untouched (replays, recordings and `--input` scripts set the
game's inputs directly and do not go through this). Start, Select and Mode keep the
gate's own timing (Start and Select, "Gamepad shortcuts" below). One frame is enough for
Top Skater's jump (`docs/games/topskatr.md`).

Pads: with nobody set, every connected gamepad plays player 1 together
(`crates/play/src/padhub.rs`). A press on any of them reaches the game, through that
pad's own gate: Start, Select and Mode timing, the hotkeys and what the menu keeps from
the game are per pad, so Start held on one pad is not dropped when another twitches, and
Start on one pad with Select on another is not the menu chord. A second device for one pad
(Steam Input can add a virtual pad beside the real one) no longer takes the controls from
the pad being played, and a press on either is the game's. A button held on two pads
stays held until both let go. A button that is a hotkey's second half, or that the menu
keeps from the game, is not given to the game as a tap either.

What one pad alone can give follows **the pad in use**: the pad with the last deliberate
input, a button press or a stick or trigger moved at least half way (drift and jitter
never count). Its sticks and triggers steer, work the pedals and aim the gun; the menu's
stick navigation and the rumble follow it too (rumble goes to that one pad, not to every
pad: a twin of it would shake twice or fail). Analog values are not merged across pads,
because a trigger that rests at -1 on one pad would beat a pedal pressed on another and a
noisy second device would add jitter to a stick. So when another pad presses a button or
moves a stick or trigger half way, the sticks and pedals pass to it at once: a pedal held
on the first pad lets go. Any pad's buttons navigate the menu.

With players set, each player's sticks and pedals are their own device's
("Players", above), and a short tap is kept for every pad. A Model 3 set's pads go
through the same hub, gates and players, by the same code (`m3::Session::pad`,
`read_pads`). Its board model runs on a thread of its own and reads its inputs
there, so the player keeps a tap with what it gives the board model
(`m3::feel::Held::tapped`) and the board model's next read spends it. The
mouse buttons (a gun's trigger) and the browser's touch controls are read as they are,
without the short-press latch.

### Gamepad shortcuts

A gamepad has the same player's own functions, on **Select** (Back on an
Xbox pad, View on a Steam Deck, Share or Create elsewhere). **The rule: hold
Select, then press the second button.** Select held is a "hotkey layer":

| Hold Select and press | Does | The keyboard's |
|---|---|---|
| Start | opens the menu (also: Start and Select pressed together, or held together for half a second) | Esc |
| Y | photo mode, at once | F8 |
| RB (R1) | quick save, at once | F5 |
| LB (L1) | quick load, at once | F9 |
| B | the steering feel, or Direct and back, as F6 does ("Steering feel") | F6 |
| X | the operator menu: a toast says "Select+X again: operator menu (ends the game in progress)", and a second Select+X within about 3 seconds starts it (below, "Operator (test) menu") | the Test menu row |
| (nothing else) | Select tapped alone is the game's: the coin on most games' default bindings | |

A chord reaches the game as neither button: Select stays away from it until
it is released, so a chord never inserts a coin, however slowly the second
button follows (an extra second between them is fine). Select with Start is
the menu's chord and has always worked; the others are new. The same
shortcuts are listed on the Controls section's **Shortcuts** tab, after Pad and
Keyboard (read only: they can't be rebound; the keyboard's own keys are
there too). In a network game they do what the menu's rows and
the keys do there: photo mode and quick save say they are off in a network
game, and the operator menu is not started (it says so).

The Guide button (the logo button, often taken by Steam or the system) also
opens and closes the menu. Neither it nor a chord reaches the game, and
buttons pressed in the menu stay away from the game until they're released,
so the Start that resumed doesn't also start a game.

**Select alone, and Start alone, go to the game** (Start is the cabinet's start
button, Select the coin on most games' default bindings), with a short wait to
see whether a chord follows:

- Start waits 0.1 s (a tap shorter than that reaches the game for 0.1 s
  afterwards). While Start is held, Select waits until it is released or the
  two have been held long enough to open the menu.
- Select reaches the game **when it is released** (as a tap of 0.1 s), however
  long it was held, never while it is held: that is what lets a slow chord
  leave the game without a stray coin. The coin is a press, so on most
  games nothing is lost by it arriving at the release; a game that wants
  Select held down (none known) can bind another button.

The pad is `crates/play/src/pad.rs` (`Gate`, `Hotkey`), tested with synthetic
events: a tap, a slow chord and each hotkey.

Each game's controls, and their default keys and gamepad bindings, are in
its manifest (`crates/romset/src/games/<set>.rs`, `Controls`); the native
player, the browser build and scripted `--input` all read them.
`make inputs GAME=<set>` lists them. Gamepads use the standard layout
(A/B/X/Y named as on an Xbox pad); the one used last drives the game.
Players can remap them per game (below, "Remapping"); the tables here are
the defaults.

The cabinet's two operator switches are bound for every game the same way,
unless the game's own table says otherwise: **F1 is Service** and **F2 is
Test** on the keyboard. A gamepad has no default button for them (a stray click of a
stick would open the operator menu); the pad reaches them through
**Operator mode** (below), and a pad button can still be bound on the
Controls section. They show in the Controls
section like any other binding; a player who already
had a controls file keeps what they set and gets these only where they
hadn't bound Test or Service. (F1 and F2 are not among the player's own
keys.)

### Operator (test) menu

Every game has the cabinet's Test and Service switches, and with them its
operator menu: bookkeeping, game and coin settings, input and output
tests, and so on. Press **Test** (F2) while the game shows its attract
screens (not in a game in progress) and the menu opens, in 33 of the 34
games. **Service** moves the cursor and **Test** selects, and the menu's
EXIT leaves, as the on-screen help says. Exceptions: `daytona`, `vcop` and
`desert` also use their view buttons (as the red, green, yellow and blue
buttons) and Start; `zerogun` and `pltkids` use the stick and the fire
button. `make inputs GAME=<set>` lists a game's input names, which `--input`
takes too.

#### From the pad: operator mode

A pad has no Service or Test switch, so the player has a mode for it. Start
it from **Test menu** (Esc menu > Game settings > Cabinet; press it twice), or hold Select and press X twice (the second
within about 3 seconds of the first). Either **ends the game in progress**:
the test menu is the cabinet's and the game stops being played. Greyed out
in a network game and in link play, where Select+X says so; with two
players seated (Players) the row and Select+X say it is not started.
The same rule on both boards (`operator::allowed`).

Operator mode then closes the menu, lets the game run on, taps Test for
about five frames (which opens the test menu from the attract screens) and
puts a bar along the bottom of the game's picture:

```
OPERATOR MENU   Down  Next (Service)   A  Choose (Test)   B  Done
Avoid gun calibration, link and cabinet settings
```

(The bar says F1 Next (Service), F2 Choose (Test) and Esc Done if the
keyboard was used last.) While it is on:

- **d-pad down** is Service (next item) and **A** is Test (choose). These two
  inputs go to the switches only, not to the game's usual bindings for them.
- Everything else on the pad passes through unchanged, which the games with
  their own test controls need (the table below). Where Y is
  [Next view](#next-view), here it presses view 1's button.
- **B** ends the mode (so does **Esc**, on the keyboard). It also ends when the
  Esc menu opens, when the game is reset, and when the session ends (Back to
  games, a new game). The player does not try to detect the game leaving its
  test menu: B is the way out of the mode, and the test menu's own EXIT the
  way out of the menu.
- F1 and F2 work all the time, as before.

A Model 3 set has the same mode, from the same row and Select+X, moved
as the first row of the table below ("The Model 3 player's menu").

How each game's menu is moved, and what changes in operator mode (the data
is `crates/romset/src/operator.rs`):

| Games | Moves with | In operator mode |
|---|---|---|
| Most (33 of 34 open it with Test) | Service next, Test choose | d-pad down and A are Service and Test |
| `daytona`, `vcop`, `desert` | Service and Test, **and** their view buttons and Start | the same, and the pad's view buttons (Y as view 1) and Start pass through |
| `zerogun`, `pltkids` (the Psikyo program) | the stick and the fire button | no remap: the pad is the game's. The bar says "Move with the stick, choose with fire, B Done" |
| `bel` | Service and Test, but Test is only taken on some attract screens | as most; the bar adds "If nothing happens, try again from the title screen" |

*Unconfirmed:* that the other games behave as the first row says is from the
games' manifests and the operator-menu survey, not tested one by one: the
two checked in this player with scripted pad input are `topskatr` and
`daytona` (the test menu steps with d-pad down and A).

**What to leave alone** (it breaks the game for the player, and only a cabinet
needs it): GUN SETTING (calibration), LINK ID, LINK TYPE, NETWORK LINK
ATTRIBUTE and the cabinet type; the bar says so as its second line.

**Leave through EXIT to keep a change.** The games write their settings when
the test menu is left through its EXIT row. Close the game while the menu is
still open and the change is lost; the bar says this too. *Confirmed (by
running it) for `indy500`:* GAME DIFFICULTY HARD was lost from its page and
from the main test menu, and kept after EXIT.

#### Reset game

**Reset game** (the Esc menu, selected twice within four seconds) powers
the board off and on, on both boards, as a cabinet's power switch does:
what outlives it is what the board keeps unpowered. Over a Model 2 game
(`crates/play/src/power.rs`, since 2026-12-20) the player writes the
EEPROM and the settings kept outside it (`io-settings.bin`, `sram.bin`) as
leaving the game does, puts the machine back to the state a machine just
made from the same ROMs is in, puts what the cabinet kept back into it,
and sends the sound boards to their state at power-on (the shared sound
thread's Reset, `sound::Sound::reset`); a Model 3 set's board model does
the same with its kept file ("The Model 3 player's menu"). The cheats go
off, the rumble stops, and the toast says "Game reset"; the window, the
sound device, run-ahead and photo mode's history go on, as over a load.
Before 2026-12-20 a Model 2 game's Reset game started a new session of
the game instead. Link play still does (its machines, their own files and
the hub start again), and a network game refuses it, as before.

A run reset at frame N goes on as one started from what the reset wrote
(2026-12-20): `doa` with `--input` (so it keeps no backup SRAM), reset at
frame 2001 of a `--fast` run and then run 6000 frames, ends on state hash
9e5ffa97266f0dbc, as a fresh `--fast --frames 6000` run from the same
files does; with run-ahead (1 frame) reset at 1500 and run 4000 frames,
both end on 73e16add0196dfe6. (The reset came from a hook kept out of the
tree then; `--reset-at` is the same call now, on both boards.)

#### Factory settings

What the test menu changed is kept, so putting it back by hand means finding
each setting. **Factory settings** (Game settings, Cabinet, with the game running; not in a
network game) does it in one go.
Its help says: "Puts this game's own settings (its test menu: difficulty,
coins, calibration, records) back to as it left the factory and restarts it.
Save slots, controls and reModel's settings are kept; Continue for this game
is cleared." Select it, and "Press again: high scores and records are erased
too" shows; select it again within four seconds. The player then:

1. deletes the set's `eeprom.bin` and the file for settings kept outside the
   EEPROM (`io-settings.bin` for `daytona`, `desert`; `sram.bin`, the
   backup SRAM with the high scores, for every game), and the
   game's resume states (`saves/resume.save` and `before.save`, with their
   `.played` notes). For link play it also deletes the
   linked sets' own files (`<set>-linkN/eeprom-I.bin` and their resume state).
   A Model 3 set's (since 2026-12-20) are its kept file
   (`model3/<set>/<set>.kept`: the EEPROM, the backup memory and the clock;
   an older player's `model3/<set>.kept` too) and its resume state
   (`model3/<set>/saves/resume.save`): `factory::model3_files`. It
   drops the set's line from `play-times.txt`;
2. with the game running, **drops the session without saving it** and starts
   the game from power-on, as Start the game over does, so the new session reads no file
   and the game starts from its own defaults (and nothing writes the old
   settings back). Over a Model 3 set the board model deletes the files and
   powers the board on as a new cabinet between two frames, as its Reset
   game does but keeping nothing (a linked racer is set to stand alone
   again, as the first time). The toast says "Factory settings restored"
   on both boards;
3. from the launcher, with no game running, only deletes, and says the same.

Kept: the save slots (`saves/quick.save`, `slotN.save`), the game's controls
and tuning, reModel's settings, the texture pack and the hot-block list.
`crates/play/src/factory.rs` (tested on a scratch folder).

What was changed there is **kept between sessions**: the EEPROM games in
`eeprom.bin` as before, and the games that keep settings elsewhere in a
second file next to it (below, "Files"): `daytona` and `desert` (the
original Model 2 keeps them on its I/O board: `io-settings.bin`), and `vcop` (same board, but it only writes the SRAM), `vcop2`, `vf2`,
`fvipers`, `schamp` (and its clone `sfight`), `vstriker`, `von` and `sgt24h` (the
battery-backed SRAM: `sram.bin`; the SRAM holds `sgt24h`'s coin settings, its
FREE PLAY among them, `von`'s whole settings record and, as on a cabinet,
whatever else the game keeps there, such as bookkeeping). *Confirmed for every game, by a scripted test-menu pass (changing a game
and a coin setting, leaving the menu, starting again from only what the
player keeps):* `vcop`, `vcop2`, `vf2`, `fvipers`, `schamp`, `vstriker`,
`von` and `sgt24h` keep their settings in the SRAM, `daytona` and `desert`
on the I/O board, and every other game in its EEPROM. No game splits its
settings across stores (`von` writes both; either alone restores them). The
SRAM of the other games holds counters, bookkeeping and, where a game keeps
them there, its high scores and best times, which the cabinet's battery keeps:
the player keeps the whole SRAM of **every** game in `sram.bin` (read at power-on,
written where `eeprom.bin` is, only if the game changed it), beside the
settings file the game may already have (`daytona` and `desert` have
`io-settings.bin` and `sram.bin`).

In a network game the service and test switches are off, so nothing is changed there: every machine runs the host's own settings ("Network link play", Hosting). To race with other settings (Daytona's COUNTRY EXPORT, a difficulty), the host changes them in its test menu in a single game first, then hosts.

Where a game keeps its high scores decides whether they last: in the SRAM,
they are kept from 0.20.0 on; in the EEPROM, they always were; in ordinary
work RAM (some arcade games clear their tables at every power-on, as the
cabinet did), they are lost when the game closes, as on the hardware, and
reModel does not patch tables back in per game. *Confirmed for `srallyc`
only, and only in part:* a scripted race's result changed the SRAM and never
the EEPROM (`docs/games/srallyc.md`, "Settings persistence"), but which bytes
are the record table was not read back from the game's ranking screen.
*Unconfirmed for every other game*: none has been played to a score entry
and restarted yet. Link play, network games, scripted
(`--input`), recorded and replayed runs and the launcher's preview neither read nor
write it (link play's per-machine SRAM is not kept: only the EEPROMs are);
the command-line `run` and the benchmarks never read it, so their hashes
do not depend on what was played.

Leave alone what only a cabinet needs: the GUN SETTING (calibration, which
the player's own aiming does not use), the link role (LINK ID, LINK TYPE,
NETWORK LINK ATTRIBUTE) and the cabinet type: a changed link role stops a
game starting alone (Daytona USA waits for a network board that is not
there). BACKUP RAM CLEAR and ALL INITIALIZE put the game's own defaults back.
To start from the defaults again, use **Factory settings** (below), or
delete the set's `eeprom.bin` and the settings file next to it
(`<set>/io-settings.bin` and `<set>/sram.bin`: the SRAM holds the records too) with the player closed.

Link play, network games and the launcher's preview never write these
files ("Link play" and "Free play" above); a game on free play (the
`free_play` setting) starts from the settings file with only its FREE PLAY
choice patched in memory, and writes back neither the settings file nor
`eeprom.bin`'s free play bytes, but it does keep the SRAM's records (`sram.bin`
holds no free play patch). A recorded session (`--record`) neither reads nor
writes `sram.bin`, because the recording's header holds only the EEPROM and a
replay starts from a blank SRAM: it starts, and replays, from power-on fill.
A save state holds the whole machine, the SRAM included: saving one copies
the SRAM into the slot and leaves `sram.bin` alone, and loading an older save
slot replaces the SRAM with the slot's, which is then written to `sram.bin` on
exit, so records set since the slot was made are lost (the settings of the
games that keep them in SRAM behave the same way). Continue's resume state is
written when the game is left, so it holds the latest records. This is the
usual default elsewhere: RetroArch's battery saves (`.srm`) are also restored
with a state, unless its "Don't overwrite SaveRAM on loading savestate" option
is on, which its users report can break games that keep live data there.
reModel has no such option: on Model 2 the SRAM also holds settings and
bookkeeping, so mixing it with an older state could confuse a game. A file that is not the
size of the store, or (for `daytona` and `von`, whose record is described)
whose checksum is wrong, is ignored with a line in the log and the game
starts from its defaults.

### Next view

`daytona` has a button for each of its four views and `desert` one for each
of three. **Next view** presses them in turn: the pad's Y (or what it is
called on the pad) and G on the keyboard, in those two games. The views' own
buttons are rows too, on the keys (V, B, N, M) and with nothing on the pad
until you bind one; a View 1 you had bound yourself stays as you set it.
If you put Y or G on something else, for this game or for all driving games,
Next view gives it up, so one press never does both.

The next press goes to the view after the one last chosen by any of these.
`daytona` and `desert` light the chosen view's lamp, which reModel also goes
by, so the first press is right after a loaded state. It is an ordinary
press of the game's own view button, held four frames, so recordings,
replays and other machines in link or network play see nothing else. A
scripted `--input` can press `nextview@FRAMES` too, in a run of the machine;
a recording made from a script has no lamps to go by and wants the view's
own button. In the
[operator menu](#operator-test-menu) Y is view 1's button, as the test menu
reads it.

Over all driving games (Settings with no game open) the row is **Next view**
too, and in `controls/kind-driving.txt` it is `nextview` (below). Other games
with a view button have one that steps by itself (`srallyc`, `overrev`,
`sgt24h`), or two that step in and out (`indy500`, `stcc`).

### Digital steering

Keys and pad buttons on an analog input (Left and Right on a wheel, the
d-pad, the browser's touch arrows) hold it at full deflection while
they're down: a switch. That suits most games, whose own code eases the
wheel in. A game that steers straight from the wheel's position gets a
`KeyRamp` on that input in its manifest (`romset::AnalogInput`): the keys
then turn it out to full deflection over `attack` frames and let it back
to the centre over `release` (also on the way through to the other side),
as a hand on a wheel would. A stick or trigger is never ramped: its
position is the player's. `crates/model2/src/input.rs` (`KeyRamps`) does
it, for the native player and the browser alike, by `KeyRamp::step`;
scripted `--input` values are raw and not ramped. `daytona` has one (12
frames out, 6 back: `docs/games/daytona.md`, "the handling"); the other
Model 2 games' keys are switches. Every Model 3 wheel, dial and pedal
has one (8 frames each way, stepped by the same `KeyRamp::step`; "The
Model 3 player's menu").

### Sticks as levers

A game's digital stick or lever (the fighters, the shooters, `von`'s two
levers) can be played with an analog stick. Each stick reads as an 8-way
lever, as four more pad "buttons" (`romset::PadButton`: `LeftStickUp`,
`LeftStickDown`, `LeftStickLeft`, `LeftStickRight` and the right stick's;
`romset::StickDirs` does the reading, for the native player and the browser
alike). It takes a real push, half of full travel or the dead zone if
that's more, and holds the direction its angle is in: within 22.5 degrees
of an axis it's that direction alone, between them both (a diagonal), as a
lever's two switches. A held direction lets go a tenth of travel lower and
keeps to a wider angle, so a stick resting on an edge doesn't chatter.

Every game whose pad bindings use the d-pad for a button gets the left
stick's same direction as well, unless the game itself reads that stick's
axis (a wheel on the left stick's X, an analog bound to its Y) or has a gun
the sticks aim: the d-pad and the left stick are one lever, with no
per-game edit. The driving games, the light-gun games and the like keep
their stick as an axis. A manifest can name the directions itself
(`von` binds the right stick to its right lever), and they can be
remapped like any button: on the Controls section, move a stick to bind it
(the chips read "L stick ↑"). Older bindings files still load; a button
the player has remapped keeps exactly their list.

### Virtual-On (`von`)

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter, 1 | Start |
| left lever | W, A, S, D | left stick, d-pad |
| left shot, left dash | Q, E | LB, LT (also X, A) |
| right lever | arrow keys | right stick |
| right shot, right dash | `.`, `/` | RB, RT (also B, Y) |

### Top Skater (`topskatr`)

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`curving`) | Left, Right | left stick, d-pad |
| slide | Down, Space | right trigger, B |
| jump front, jump tail | Z (or Up), X | A, X |
| select left, right | Q, E | shoulder buttons |

### Sega Ski Super G (`skisuprg`)

One credit is two coins (the game's default setting). The skis' two angle
inputs (`edge`, `swing`) both follow the left stick, which is how the
game's own demo drives them; full deflection on the keyboard turns hard.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| blue panel button: starts a game, left choice | Enter, A | Start, X |
| red, green panel buttons: middle, right choice | S, D | B, A |
| turn (`edge` and `swing`) | Left, Right | left stick, d-pad |
| `push` (unconfirmed what it does) | Up, Down | right trigger minus left trigger |
| select left, right, decide | Q, E, W | shoulder buttons, Y |

The game needs its drive board (the platform motor); reModel answers its
boot check and commands as an idle board at rest (`crates/model2/src/drive.rs`).

### Sega Water Ski (`segawski`)

One credit is two coins. Slide the platform to steer; SET starts a game
and confirms on the select screens, the select buttons move the choice.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| set: start, confirm | Enter, S | Start, A |
| select up, down | W, X | d-pad up, down |
| steer (`slide`) | Left, Right | left stick, d-pad |
| pitch left, right (unconfirmed what they do) | Q, E | left, right shoulder |

### Sega Touring Car Championship (`stcc`)

Sound effects and music (the DSB1 music board, `docs/hw/dsb1.md`). One coin
is one credit. On the menus the wheel moves the selection and the gas
pedal confirms; hold the brake while confirming the car to get the manual
gearbox (MT), which the shift buttons step through.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`wheel`) | Left, Right | left stick, d-pad |
| gas, brake | Up, Down | right trigger, left trigger |
| shift up, shift down | A, Z | right shoulder or B, left shoulder or X |
| view in, view out (`view1`, `view2`) | V, B | Y, A |

The wheel's force feedback board is commanded every frame but the game
never checks its reply; reModel keeps the commands
(`crates/model2/src/drive.rs`) for a future gamepad rumble.

### Wave Runner (`waverunr`)

All its sound comes from the SCSP sound board (no music board). Three coins are
one credit. On the course select screen the handlebar moves the selection
and the throttle confirms. The ride-on cabinet's body (roll and pitch
sensors, compressor and valves) isn't needed: the game plays as if no
cabinet board were attached.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`handlebar`) | Left, Right | left stick, d-pad |
| throttle | Up, Z | right trigger, A |
| view (unconfirmed what it changes) | V | Y |
| body roll (`roll`, no effect seen yet) | A, D | right stick |

### Over Rev (`overrev`)

All its sound, music included, comes from the SCSP sound board, run by
Jaleco's own driver (no music board). One coin is one credit. On the
menus the wheel moves the selection and the gas pedal confirms: mode,
car, then the gearbox (AT or MT; the shift buttons step through MT's
gears).

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`wheel`) | Left, Right | left stick, d-pad |
| gas, brake | Up, Down | right trigger, left trigger |
| shift up, shift down | A, Z | right shoulder or B, left shoulder or X |
| view (chase, cockpit, bumper) | V | Y |

### Super GT 24h (`sgt24h`)

Model 2B, Jaleco, like `overrevb`: its sound is the SCSP's, run by
Jaleco's driver. One coin is one credit. On the menus the wheel moves the
selection and the gas pedal confirms: course, car, then the gearbox (AT
or MT; the shift buttons step through MT's gears). It needs the
recompiled build (`RECOMP=1`) for full speed in races, as `overrevb` does.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`wheel`) | Left, Right | left stick, d-pad |
| gas, brake | Up, Down | right trigger, left trigger |
| shift up, shift down | A, Z | right shoulder or B, left shoulder or X |
| view | V | Y |

### Dynamite Baseball '97 (`dynabb97`)

Model 2B, Sega's own: its sound is the SCSP's, run by CRX_drv. One coin
is one credit. Button 1 confirms on the menus (team, then starting
pitcher). At bat, the stick moves the hitting point and the bat lever
swings: hold Space (or the right trigger) to pull it back and let go to
swing. It needs the recompiled build (`RECOMP=1`) for full speed, as the
other 2B games do. A second controller plays player 2 from the Players screen ("Players", below),
on the same pad layout.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| button 1, button 2 (`sw1`, `sw2`; what 2 does is unconfirmed) | Z, X | A, B |
| bat (pull back, let go to swing) | Space | right trigger |

### Dead or Alive (`doa`)

Model 2B, Tecmo's: its sound is the SCSP's. One coin is one credit. The
stick picks the character and punch confirms. In a fight the three
buttons are hold, punch and kick. Its protection device is
answered by the board model, so nothing needs setting up. Like the other
2B games it needs the recompiled build (`RECOMP=1`) for full speed: a
headless coin-start run manages 2.7x real time recompiled, but only about
0.8x interpreted (the player then paces it by the clock, see "Display"
below). A second controller plays player 2 from the Players screen ("Players", below), on the same pad layout.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| hold, punch, kick | Z, X, V | X, A, B |

### Indianapolis 500 (`indy500`)

Model 2B, Sega's own, the Twin cabinet: its sound is the SCSP's. Two
coins are one credit. On the menus the wheel moves the selection and the
gas pedal confirms: course (the oval, the street course or the road
course), then the gearbox (AT or MT; the shift buttons step through MT's
gears). The two view buttons step the camera in and out through its four
views. It runs stand-alone (NETWORK TYPE in the test menu's game
assignments). Like the other 2B games it needs the recompiled build
(`RECOMP=1`) for full speed; interpreted, a headless coin-start run
manages about 1.1x real time with slow frames in races.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter | Start |
| steer (`wheel`) | Left, Right | left stick, d-pad |
| gas, brake | Up, Down | right trigger, left trigger |
| shift up, shift down | A, Z | right shoulder or B, left shoulder or X |
| view in, view out (`view1`, `view2`) | V, B | Y, A |

### Fighting Vipers (`fvipers`)

Model 2B, Sega's own: its sound is the SCSP's. One coin is one credit.
The stick picks the fighter and punch confirms. In a fight the three
buttons are punch, kick and guard. Like the other 2B games it needs the
recompiled build (`RECOMP=1`) for full speed: a
headless coin-start run manages 2.8x real time recompiled, but only about
0.8x interpreted (the player then paces it by the clock, see "Display"
below). Player 2's
controls are the same buttons on a second controller, taken on the Players screen.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| guard, punch, kick | Z, X, V | X, A, B |

### Sonic Championship (`schamp`)

Model 2B, Sega's own: its sound is the SCSP's. One coin is one credit.
The stick picks the fighter and punch confirms. In a fight the three
buttons are punch, kick and barrier. Like the other 2B games it needs the
recompiled build (`RECOMP=1`) for full speed: a
headless coin-start run manages 2.7x real time recompiled, but only about
0.8x interpreted. Player 2's
controls are the same buttons on a second controller, taken on the Players screen.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| barrier, punch, kick | Z, X, V | X, A, B |

### Virtua Striker (`vstriker`)

Model 2B, Sega's own: its sound is the SCSP's. One coin is one credit.
The stick picks the team and short pass confirms. In a match the stick
runs, and the three buttons are short pass (also the sliding tackle when
defending), long pass and shoot (held, shoot charges a power bar). Like
the other 2B games it needs the recompiled build (`RECOMP=1`) for full
speed: a headless coin-start run manages 1.8x real time
recompiled, but only about 0.7x interpreted. Player 2 plays with
the same buttons from a second controller, taken on the Players screen.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| short pass, long pass, shoot | Z, X, V | A, X, B |

### Last Bronx (`lastbrnx`)

Model 2B, Sega's own: its sound is the SCSP's. One coin is one credit.
The stick picks the fighter and punch confirms. In a fight the three
buttons are punch, kick and guard (the corner of the screen where a
second player would join offers "P+K+G start survival mode"). Like the
other 2B games it needs the
recompiled build (`RECOMP=1`) for full speed: a headless coin-start run
manages 2.9x real time recompiled, but only about 0.7x
interpreted. A second controller plays player 2 from the Players screen, on the same pad layout.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start (player 1, 2) | Enter or 1, 2 | Start |
| stick | arrow keys | d-pad |
| guard, punch, kick | Z, X, V | X, A, B |

### Sega Rally Championship (`srallyc`)

Model 2A, Sega's own: its sound is the SCSP's. Two coins are one credit
(the game's default setting; the scripted coin-start pays twice). On the
menus the wheel moves the selection and the gas pedal confirms; the car
select offers AT and MT, which the wheel picks. A manual (MT) car has an
H-gate shift lever, which the player **latches**: a gear key puts the
lever in that gear and leaves it there, and the shift keys step through
the gate (neutral, 1, 2, 3, 4; down from first is neutral, up from neutral
is first). The automatic needs none of them. The game runs at about 1.4x
real time interpreted, recompiled alike, so it needs no recompiled build.

| Control | Keys | Gamepad |
|---|---|---|
| coin | C, 5 | Back |
| start | Enter, 1 | Start |
| steer (`wheel`) | Left, Right | left stick, d-pad |
| gas, brake | Up, Down | right trigger, left trigger |
| gear 1, 2, 3, 4 (latched) | Q, W, E, R | |
| neutral | X | |
| shift up, shift down (latched) | A, Z | right shoulder or B, left shoulder or X |
| view | V | Y |

### The House of the Dead (`hotd`)

A light-gun game for two. Two coins are one credit. The mouse is player
1's gun: the window shows a crosshair pointer, the left button fires and
the right button reloads (the game reloads when you shoot off the screen;
moving the pointer off the picture and clicking does the same). With a
wide window (16:9 and up) the extra area at the sides counts as off the
screen. A gamepad's sticks move a crosshair drawn over the game: it's player
2's gun once the mouse has moved over the window, else player 1's. With players set on the
Players screen ("Players", above), each pad aims its own player's gun instead. A light
gun that shows up as a gamepad can point instead ("Aiming a gun with a stick", above).

| Control | Keys | Mouse | Gamepad |
|---|---|---|---|
| coin | C, 5 | | Back |
| start (player 1, 2) | Enter or 1, 2 | | Start |
| aim | | move | either stick |
| fire (`trigger1`) | Space | left button | right trigger, A |
| reload | R | right button, or fire off the picture | left trigger, B |

The game's own calibration (test menu, GUN SETTING) works on what
reModel reports; with a fresh EEPROM the shots land where the pointer is.

### Behind Enemy Lines (`bel`)

Two gunners on mounted guns while the vehicle drives itself. One coin is
one credit. The mouse is player 1's gun as in `hotd`, but the guns are
mounted (analog yaw and pitch), so they can't point off the screen: the
right button fires a missile instead of reloading, and leaving the
picture keeps the last aim. A gamepad's sticks aim as in `hotd`.

| Control | Keys | Mouse | Gamepad |
|---|---|---|---|
| coin | C, 5 | | Back |
| start (player 1, 2) | Enter or 1, 2 | | Start |
| aim | | move | either stick |
| fire (`trigger1`) | Space | left button | right trigger, A |
| missile (`missile1`) | X | right button | left trigger, B |

reModel starts the game with the guns calibrated for a pointer (the
game's own blank EEPROM leaves the crosshair stuck at the lower left), so
the crosshair follows the pointer from the first start, including a
`bel/eeprom.bin` saved by an earlier version. A calibration made in the
test menu (GUN CALIBRATION) is kept and changes that: to calibrate, push
each gun to the lower-left and upper-right corners of the picture and pull
the trigger; to go back, delete `eeprom.bin` (or use "Back to factory
settings").

### Rail Chase 2 (`rchase2`)

The ride is aimed with a stick, not a mounted gun. The mouse, touch or any
pointer that shows up as a mouse (a Wiimote on a DolphinBar) is player 1's
stick: the reticle goes where the pointer is, and the left button fires.
The pad's left stick and the arrow keys still steer it directly, and win
while they are held off centre; letting go leaves the reticle where the
pointer is. One coin is one credit and a one-player ride costs two.

| Control | Keys | Mouse | Gamepad |
|---|---|---|---|
| coin | C, 5 | | Back |
| start (player 1, 2) | Enter or 1, 2 | | Start |
| aim | arrows | move | left stick, D-pad |
| shot (`shot`) | X, Space | left button | A, right shoulder |

## The menu

Esc opens the pause menu (and closes it again): a side panel docked on the
right edge, over the paused game, with the game's name, the heading
("Paused"; "Menu" in a network game, which runs on underneath), the rows,
the version at the foot and under it the hints.

While the menu is open over a paused game the player keeps redrawing, a
frame per refresh like a game frame (the paused game frame drawn again with
the menu over it). It used to stop redrawing when nothing changed, and the
GPU rested: see "Frame pacing after a pause". Photo mode still stops
redrawing when nothing changes (`docs/photo-mode.md`).

The rows, in three blocks:

- **Resume** (Esc), **Quick save** (F5), **Quick load** (F9) and **Save
  slots** (how many are used).
- **Photo mode** (F8: `docs/photo-mode.md`; not in link play or a network
  game), **Volume** ("Effects" for a game with a music board), changed where
  it stands, and **Game settings** (this game's own). Opened over a game for
  the first time, Game settings starts on **Picture and sound**, whose first
  row is **Tune the picture**.
- **Settings** (for every game; marked while a device waits to be set up),
  **Help**, **Back to games** and **Quit**.

Under Game settings, **Cabinet** has the **Test menu**, **Factory settings**
and, last, **Start the game over** (press it twice: the game starts again from
power-on, keeping its records, settings and save slots; not in a network
game). **Cheats** is a chapter of Game settings too (for a game whose poke
table has cheats; not in a network or link game), and so is **Players** (a game
with more than one seat, not a network game). **Report a problem** is under
Help on the panel and under Settings, System. **Quit** asks first, then closes
reModel, keeping your place as Back to games does.

The rows name their keys while the keyboard was last used, and **Quick load**
is greyed ("None yet") with nothing quick saved.

On the panel, up and down move, left and right change Volume, A or Enter presses, B or Esc goes back a page and from the first page
resumes, and Start resumes from any of its pages. The menu opens on Resume.

- **Save slots**: a page of the panel with a card for the quick slot (F5/F9)
  and four more: a thumbnail of the game as it was (or "Empty"), the name,
  when it was saved ("Yesterday 21:08 · 14 h ago", in the computer's time
  zone where the platform tells it) and which reModel saved it and whether
  this version loads it (a file that is no save says "Not a reModel save";
  with a card that can't be loaded focused, the panel's foot says why, here
  and in Showcase's Saves). A or a click on a card lists **Load** and **Save
  over this slot** (saving over a slot does not ask); on an empty one it saves
  at once. Quick save and Quick load on the first page, F5 and F9 do the
  same as the quick card. Saves and loads say so in a toast at the screen's
  bottom left. A save holds the whole machine, both sound boards included, so
  loading one resumes the sound exactly where it was. The one thing not saved
  is a replacement soundtrack voice that's playing (`docs/mods.md`). The
  thumbnails are described under "Files" below.
- **Help**: a page of the panel with **Report a problem** (the game stays
  paused; a network game runs on), **Controls** (the Controls chapter of this
  game's Game settings) and the version. Back from either returns to Help.
- **Cheats**: a page of the panel with one
  switch for each of the game's cheats, under a line saying they are off each
  time a game starts. Cheats
  come from the game's poke table (`crates/romset/src/games/pokes/GAME.txt`,
  a line with a last `|cheat: LABEL` field; the table's other lines are
  for tours only), found by running the game, and a game without such a
  line has no row. A cheat holds a value in the game's RAM, written before
  every frame as a tour's held `poke=` is; it never touches the game's
  settings or EEPROM, and nothing is shown over the game while one is on.
  Cheats are **off each time a game starts** (a new game, Start the game over); the
  menu's state is not kept between runs. A save state made with one on is
  marked: its slot shows a "Cheats" tag and the cheats' names, and loading
  it (a slot, Quick load, Continue) turns exactly those back on, as loading
  an unmarked save turns every cheat off. The mark is a line in the save
  file's header (`cheats NAME,NAME`, format 4; saves made with none are
  still format 3, byte for byte as before: `docs/usage.md`, "Save states");
  the machine state in it is unchanged. Photo mode's time scrub and
  run-ahead run the frames again with the cheats that were on for each
  frame (they are recorded with the history's inputs), so the picture
  matches what was played. Not in a network game (every machine must run
  the same game: the row is greyed and says so) and not in link play (the
  row is hidden: its machines share one window; left out for now).
  A variant of a title (another ROM version) has no cheats: the addresses
  are the title's own program ROM's.
  A Model 3 set has the same row and page (since 2026-12-18), from its
  own table (`crates/romset/src/games/pokes/model3/SET.txt`, values
  big-endian as its PowerPC reads them; `srally2`'s "Time never runs
  out" so far), held before every frame by the board model
  (`model3::bus::Bus::apply_holds`, at the start of each frame, run-ahead's
  too; none in the first ten frames from power-on, the board's start-up,
  which `lemans24`'s RAM test would fail), off at each start and after Reset game, and marked in its save
  states as a `cheats` line (format 3; a state made with none is format 2
  as before: docs/hw/model3.md, "Save states"). Its photo mode's time
  scrub replays pictures, not frames, so they hold what was played.
  `--cheats NAME,..` turns them on from the start for a scripted run
  (`remodel-play-m3`). How Model 3 cheats are found: docs/cheats-model3.md.

<a id="the-settings-screen"></a>
### Settings and Game settings

There are two places, and they don't mix. **Settings** is reModel and this
machine: what every game starts from. It opens from the launcher's Settings
plate, and from the Esc menu's **Settings**. **Game settings** is one
game: it opens from the game's page and from the Esc menu's **Game settings**,
and what you change there is that game's alone.

Opened from the game's page, Game settings is a page of its own, "Games >
NAME > Game settings", with Cabinet, Picture and sound, Speed, Controls and Players
along the top. Under **Picture and sound** the game runs beside the rows in a
box of your window's shape, drawn as your screen would show it (picture style,
light, shape, bezel and filter), so a change shows and sounds at once. A filter
can't be judged that small: look at it in the game. Over a paused game, Game
settings is a sheet instead.

The pages run along the top (LB and RB, Q and E, or a click change page). The
focused row's description is in the panel beside the list. Left and right
change a row, and a list opens with A. A game's row whose value is set for that
game, its kind of cabinet or games like it is marked with that place. **X** on a
pad, **S** or **Del** on the keyboard, takes a marked row back. In Game
settings it only ever changes that game: a row the game has its own value for
goes back to what it follows, and a row set for its kind of cabinet ("Set for
driving games") gets Settings' value as the game's own, while the other
driving games keep theirs (a binding gets reModel's default, and its **Back
to default** does the same). After that the message has **Undo** (Ctrl+Z, a click, or View while
the message shows; View acts when let go, so View with Start only closes the
menu), which puts the settings files back as they were, until something else is
changed.

**"/"** on the keyboard finds a setting by its name, its help or a name it had
before ("smooth motion"), and goes to it.

A dragged
slider is saved when it is let go. Rows that can't apply are left out; in a
link game the sections that lose some say so. B or Esc goes back one level.

**Settings** has five pages:

- **Picture**: the picture style and screen filter; brightness, gamma and
  black level; screen shape, HUD position, bezel and bezel lighting; **Fine
  tuning** (tabs Rendering, Screen with the CRT filter's controls and the
  bezel's edge glow, fit and side fill, Materials and the comic look; the comic
  look's values only with a game running). Over a game, the panel beside the
  list shows the game as it is now.
- **Display**: exact arcade speed (57.524 frames per second) against one game
  frame per display refresh at 60 or 120 Hz, which is 4.3% fast; in-between
  frames (not with the chip geometrizer); variable refresh; run-ahead (only up
  to the game's useful maximum, and no row for a game with no lag to hide or
  in link play); fullscreen; the performance overlay and its corner.
- **Controls**: a tab each for wheels and other devices, the pad, the keyboard
  and the shortcuts, opening on what you have connected. From the home
  screen, with no game, it is for all driving games.
- **Sound**: effects and music levels in dB (the default 8:-8 was set by ear,
  `docs/hw/sound.md`), and the menu sounds. Only a game with a separate music
  board has two levels: Top Skater (DSB2) and Sega Touring Car Championship
  (DSB1), with their clones. Every other game plays its music on the SCSP
  sound board along with its effects, so it has one **Volume** row (the
  effects level). The menu reads this from the game's manifest
  (`Game::has_music_board`), and the web settings panel does the same.
  `music_db` is ignored by the other games (issue #6).
- A Model 3 set's sections (since 2026-12-24, the menu shared with Model 2's)
  leave out what its board has not got (`menu::Offers`, `m3::menu::offers`,
  `pages::offered`): Picture's Fine tuning is its renderer's (Render
  resolution at the window's or the board's ×1 to ×4, edge smoothing,
  glow, the comic look; no Materials tab, all of it the texture pack's; the screen filter is Style's
  row, as a Model 2 game's; Tune over the game, the Esc menu's Picture
  row and the dock's Compare are the shared ones, the dock's cells the
  rows offered), Screen has HUD position for the sets that have one
  (`romset`'s `WIDE_HUDS`) and the Bezel rows, Speed has run-ahead, exact speed (its 60 frames a second) and
  in-between frames whatever the geometrizer, Sound has one Volume row
  without a music board, Cabinet has the set's own operator settings
  (`romset::games::opsettings`), the operator menu, Start the game over
  and Factory settings,
  and Controls has the named devices', pad, keyboard and shortcuts tabs
  (a wheel set up for a kind of cabinet is the same on both boards: see
  [Wheels, pedals and other devices](#wheels)).
- **System**: the ROM folder (`--rom`, remembered), the texture packs folder
  and the photos folder (from the launcher, not over a game). A opens the
  folder chooser ([below](#choosing-the-rom-folder)); **Use the default**
  there puts the packs or photos folder back. With a packs folder set, a
  game's pack is `<folder>/<set>/texpack/` (a clone's falls back to its
  parent's); with a photos folder, photo mode saves to `<folder>/<set>/`
  (`--texture-pack` and `--photo-dir` still win for a run). They are saved as
  `packs_root` and `photos_root` in `play-settings.txt` and are never a game's
  setting. Changing a folder doesn't move what is in it. Then, under Launcher,
  the **Launcher**, **Horizon**, **Menu motion**: *As the system* (the
  default: reduced where the desktop's animations are off, asked once a run:
  GNOME's switch on Linux, Reduce motion on macOS, the client-area animation
  setting on Windows), *Full* or *Reduced* (nothing slides or grows, changes
  fade quickly), saved as `motion = system|full|reduced`, and **Start-up
  screens**, and **Show experimental games** (A turns it on or off): the
  launcher lists the Model 3 games not ready for release too ("Model 3 sets"
  above). A ROM folder holding only those, with this off, brings up the
  start page, not an empty launcher: it says how many there are, and its
  first row, **Show experimental games**, turns this on. Then **Report a problem**, the version, and for testing the
  geometrizer and the catalogue.

**Game settings** stands over the game's picture or page: its poster at the
left, and a sheet with its title, its colour on the top edge. Beside each
setting it says where the value comes from, **Follows Settings** or **Only for**
the game. Over a running game, brightness, gamma and black level are one row,
**Light**, which opens the tuning dock. The chapters are these, each only where
the game has a use for it:

- **Cabinet**: the game's own settings ([below](#cabinet-settings)), **Free
  play**, the **Test menu** and **Factory settings** (not in a network game;
  the last two need the game running, and say so from its page).
- **Picture and sound**: over a game, **Tune the picture**; the picture
  style, screen filter and texture pack; brightness, gamma and black level;
  the trigger flash (three light-gun games) and the gun border (light-gun
  games); screen shape and bezel; the
  sound levels.
- **Speed**: Exact arcade speed and In-between frames, for this game, and
  Variable refresh, which goes for every game.
- **Controls**: the pages above, for this game, on a sheet as wide as
  Settings' page, for its device picture and meters.
- **Cheats** (from the Esc menu; not in a network or link game).
- **Players**: the Players screen, the link play layout and sound, the texture
  pack in link play and the input delay when hosting.

  ### Cabinet settings

  The Cabinet chapter has the settings the arcade's operator would change in
  the game's test menu: difficulty, race length or rounds, lives, attract
  mode sound, country and free play, as far as each game has them. They are
  the game's own, kept in its record, and take effect when it starts.

  - From the game's page a change is written at once.
  - From the Esc menu it is kept, **Restart the game now** uses it, and it is
    written when the game is left otherwise.
  - Writing drops the place to **Continue** from, which would bring the old
    settings back; the first change asks. Save slots are kept, and loading
    one brings the settings it was saved with.

  The rows appear once the game has run and saved its record; Daytona USA,
  which saves it only from its test menu, shows the settings it starts from
  straight away. Cabinet type
  and the link settings are not offered (nor Sega Touring Car's country, whose
  effect on its coin settings is unchecked), and a version whose record hasn't
  been measured has the Test menu only. In Virtua Fighter 2 and Fighting Vipers the difficulty levels only
  differ once the cabinet has been played for a while (`docs/games/vf2.md`,
  "Difficulty and the cabinet's use"). **Factory settings** puts everything
  back. The layouts are data (`crates/romset/src/games/opsettings.rs`), one
  reader and writer changes only a setting's bytes and the checksums
  (`romset::opsettings`). Before a file's first change it is copied beside
  itself (`eeprom.bin.before-cabinet` and the like), and every write is a new
  file renamed into place. `make operator-settings-test` checks them
  against what each game saves.

  **Model 3.** A Model 3 set's Cabinet page is the same page, with the same
  rules, from either the launcher or the Esc menu over the game. Its record
  is the settings EEPROM in the cabinet's kept file
  (`model3/SET/SET.kept`, or the run's `--kept` file): one section of that
  file is replaced and every other byte, the backup memory and the clock
  included, stays as it was (`romset::m3kept`). Offsets in its tables are
  into the 128 bytes as the file holds them, 16-bit words low byte first.
  The `scud` library's records (Scud Race and the sets built on it) also
  write the game's own copy of the record in the backup memory. Virtua
  Fighter 3 keeps its settings in the backup memory alone, and its record
  is that section of the file (`SettingsStore::Model3Backup`). While the
  game runs, opening the menu first writes the kept file, so the page shows
  what the board holds, and a change waits: **Restart the game now** writes
  it into the file and into the EEPROM the board starts again with, and
  leaving the game writes it after the board's own last write. Model 2's
  Restart the game now does the same (until 2026-12-28 it started again
  from the records it held, so a change waited for the next start). Link
  play's roles (`m3::linked`) are written by the same reader and writer.
  Measured: `scud`, `scuda`, `scudj`, `scudplus`, `scudplusa`
  (difficulty, race length, motor power, attract sound, country, the
  `scudplus` sets' laps a course) and `srally2`, `srally2x` (difficulty, game mode, default
  view, speed unit, attract sound, `srally2`'s URL),
  `daytona2`, `dayto2pe` (difficulty, race length, Power Edition's laps,
  motor power, vocal, ranking mode, attract sound),
  `lemans24` (difficulty,
  default, continue and goal time, special car, motor power, attract
  sound), `harley`, `harleya` (difficulty, stages, music and
  engine volume, tournament mode, attract sound), `vf3a`, `vf3`, `vf3c` (rounds, difficulty,
  energy, ranking, replay cancel, command display, stage select, drink,
  naked, country, VS finish, attract sound), `vf3tb` (the
  same but replay cancel and command display, and sound balance, default
  mode and energy recovery), the nine `vs2`
  versions (difficulty, match length, V goal and PK for one player and
  versus, one match mode, virtual time, billboard, attract sound, country
  where it can change), `spikeout`, `spikeofe` and `oceanhun`
  (difficulty, `oceanhun`'s controller reaction, attract sound)
  and `lostwsga`, `lostwsgo` (difficulty, lives, `lostwsga`'s boss
  action, `lostwsgo`'s country, attract sound), `bass`, `getbass` and
  `bassdx` (difficulty, `bass`'s and `bassdx`'s game time, continue
  time and tournament mode, attract sound, country), `eca`, `ecau`,
  `ecaj` (difficulty, attract sound, mile or meter, game over colour,
  line and sound, siren volume, steering reaction, gear lever,
  tournament mode), `ecap` (the same but difficulty and steering reaction) and
  `fvipers2`, `fvipers2o` (rounds, round time, difficulty and energy for
  one player and versus, attract sound, survival mode, VS finish, super
  K.O., bike logo; kept in the backup memory as `vf3a`'s); see each
  game's page. Every one of them also has its coin page's rows: **Coins**,
  the test menu's COIN/CREDIT SETTING list (#1 to #26, coins and credits
  for each chute as the menu shows them, and #27 Free play; `oceanhun`'s
  and the Bass Fishing sets' 15 for their one chute), and where the page has them **Credits** (to
  start and to continue; the `vf3` sets one player and versus) and
  **Coin chutes** (common or individual: the `vs2`, `vf3` and `fvipers2` sets). A
  Model 2 game keeps its Free play row (Off is its first coin setting)
  until its own list has been walked; the Model 3 list is in
  docs/games/scud.md, "The coin pages of the Model 3 tables". A coin
  setting the test menu's MANUAL SETTING made hides the Coins row. A ranking or tournament mode's own lines (a campaign's
  schedule, a tournament's dates) stay the test menu's. Not yet:
  `srally2p` and `srally2pa` (they do not reach the test menu).
  `make m3-operator-settings-test` checks them against what each set
  saves.

  **Picture styles.** Picture style is *Arcade original*, *Sharp*,
  *Smooth modern* or *Comic*; choosing one
  applies it at once. *Custom* is whatever Fine tuning made, and is listed
  once there is one: a row changed
  there makes the style Custom, and choosing another style and then Custom
  again restores the last custom values of that game (kept while reModel
  runs, not in the files). Beside the row is a close-up of the game chosen in
  the launcher (or the one being played): the arcade original left of the
  line, the style right of it, both without the screen filter. The other rows
  show the whole picture with the settings as they are.

  **Tuning over the game.** **Tune the picture**, at the top of Game settings > Picture and sound over a
  game, opens a dock along the bottom of
  the picture. The search (below) opens it on the setting chosen. **B** (Esc)
  goes back to where it was opened from. Searching for one of a CRT filter's
  controls with the filter off opens the dock on Screen filter and says so. The game stays as the menu had it:
  paused, or running on in a network game.

  | tab | cells |
  |---|---|
  | Look | Picture style, Screen filter, and the filter's Scanlines, Mask, Curve and CRT glow |
  | Light | Brightness, Gamma, Black level, over a strip of 16 grey steps |
  | Shape | Screen shape, HUD position |
  | Bezel | Bezel, Bezel lighting, Edge glow, Bezel fit, Side fill (on a screen wider than the bezel) |
  | Rendering | Render resolution, Edge smoothing (Shimmer reduction is one of its choices), Shading, Bloom, Depth buffer |

  | what | gamepad | keyboard | mouse |
  |---|---|---|---|
  | Next or previous setting | d-pad left and right (they stop at the ends) | Left and Right | click a cell |
  | Change it: up for more or the next choice, down for less or the one before | d-pad up and down (they stop at the ends) | Up and Down | the cell's arrows |
  | Open a long list; step a short value round or flip On and Off | A | Enter | click the focused cell (a long list, On and Off) |
  | Tab | LB, RB | Tab, Shift+Tab | click its name |
  | Compare on or off; hold to move the divider | tap or hold LT or RT | PageUp, PageDown | click the hint; drag the divider |
  | Hand the cell back to what it follows | X | S, Del | click the hint |
  | Take the last change back | View | Ctrl+Z | click "Undo" |
  | Hide the dock, and show it | Y | T | click the hint |

  A cell with a value kept for this game has a small square. One **View**
  takes back everything done to a cell since you came to it, a held direction
  included.

  **Compare** (a trigger in the dock; not in link play, where
  the game would be drawn twice) shows the arcade original left of a vertical
  divider and the chosen picture right of it, labelled "Before" and "After".
  It stays up while you change cells and tabs, and ends with the dock. The
  game is drawn twice (`draw::Compare`, `gpu::Renderer::with_quality` and
  `wipe`): the original into a kept picture, the chosen style into the window,
  and the original's part left of the divider copied over. It costs double
  while it shows; the texture pack, if on, shows on both sides.

  **The Comic look** (`look` setting, off by default; the Comic style is
  Sharp with smooth lighting and the look on) draws ink outlines, the
  game's lighting in three flat bands and halftone dots in the shadows
  (docs/enhancements.md, "Looks"), with no pack on any game. With the pack
  on and a `look.txt` in it (or in the game's data folder) that file is the
  look: it is read again within half a second of an edit, so a person or an
  agent editing it sees the picture change in the running game. Fine tuning
  has *Comic look* and, with it on, a row for each parameter; a change
  applies at once and is kept as `look_tuning` over the file's value
  (*Look tuning: Reset* goes back to the file). Needs the GPU path; the
  look is not in photo mode or the Compare "before" picture. For agents:
  `make look-render` draws captured frames with a look and parameters
  (docs/texture-packs.md, "Looks").

  **Screen filter** (the row under Picture style; setting `shader`, off by
  default) is a last pass over the finished picture, on its own: no style
  turns it on or takes it off, and choosing one doesn't make the style
  *Custom*. The row opens the list:

  | filter (`shader`) | what it draws | Scanlines | Mask | Curve | CRT glow |
  |---|---|---|---|---|---|
  | Off (`off`) | nothing: every pixel as without filters | | | | |
  | Arcade CRT (`arcade-crt`) | a slot mask on a curved tube | 80% | Slot | 40% | 30% |
  | Studio CRT (`studio-crt`) | fine stripes on a flat tube | 85% | Grille | Flat | 10% |
  | Lines only (`lines-only`) | scanlines, no mask | 50% | None | Flat | Off |
  | Game pixels (`game-pixels`) | the game's own 496 x 384 grid as square pixels | | | | |

  The dock's *Look* tab has the filter and its four controls (Game pixels
  has none). A control changed by hand is kept
  with that filter (`shader.NAME.scanlines`, `.mask`, `.curve`, `.glow`;
  `auto` is the filter's own), so stepping to another filter and back keeps
  it. Handing the filter back takes its controls with it. The filter is
  drawn over the game's picture, its 2D layers and HUD, not over the bezel
  or the menus, and changes nothing the machine does. It needs the GPU
  path; photo mode and Compare's "before" picture have none.

  Scanlines follow the game's 384 lines where a line has over about 3 rows
  of the screen (a picture 1,150 rows tall or more); under that, where the
  lines can't be drawn evenly, every other row is darker instead, the same
  down the whole screen. Both, and the mask, fade out in a picture under
  about 720 rows. Game
  pixels takes each game pixel from the middle of it in the finished
  picture: 2D layers and HUD come out exactly, 3D as the average of four
  places in the pixel. In a light-gun game the curve is held flat, so the
  gun aims where the picture shows.

  **A filter too slow for the machine** (over a quarter of a refresh, 4.2
  ms at 60 Hz, and never under 4 ms, while frames are late, two windows of
  60 frames running; a gap of four refreshes or more is not a late frame),
  where that would help, the GPU's time for the whole picture being over a
  refresh with the filter and under one without it, is
  turned off for the run, with a line saying so; the setting is kept, the
  row reads "NAME: off" and choosing the filter again tries it again. This
  needs GPU timestamp queries; without them nothing is turned off.

  `--shader NAME` sets the filter for a run (`--shader off` starts without
  one); the older `--crt N` and `--crt off` mean `--shader arcade-crt` and
  `--shader off`. Settings files from before the filters: `preset = crt` is
  *Sharp* with Arcade CRT, `crt = N` is Arcade CRT (the strength is gone)
  and `crt = off` is Off. The old CRT look was part of a style, so a game (or
  a board's or cabinet's file) with a style of its own and no filter line
  has no filter while the one under it is the old look's. A `crt` line stays
  in its file to say so until a filter is chosen there.

  **Picture presets.** *Original* is the arcade look and every default:
  nothing that changes the picture (and no smooth motion or run-ahead).
  *Sharp* is 4x multisampling and mipmapped texture filtering, nothing
  else. *Enhanced* (shown as Smooth modern) is per game (`romset::Recommended` in the manifest, the
  evidence in each game's `docs/games/<set>.md`): temporal anti-aliasing
  at full size (4x multisampling where temporal misbehaves, `vstriker`; and
  kept as the fallback with the chip geometrizer or a GPU without temporal),
  the depth buffer only for the games whose depth-check pictures it fixed
  and none it broke, smooth shading (vertex, the game's crease) for the
  games it flatters, smooth motion, mipmapped filtering and run-ahead at
  the game's useful maximum (below; 0 for `schamp` and `lastbrnx`, whose
  stick has no lag to hide). Choosing a preset sets those rows; changing
  any picture row afterwards makes the preset *Custom* and keeps the values.
  The preset is kept in the settings files as itself (`preset = enhanced`)
  and its rows are worked out per game, so Enhanced kept for all games is
  each game's own; a file with rows and no preset (from before presets)
  shows as Custom.

  **On a Model 3 board** (since 2026-12-17) the Picture page is the same
  page, cards, Compare, Screen rows and settings, kept per set under
  `model3/SET` and over the system's as a Model 2 game's are, so a
  system-wide style applies to Model 3 sets too (but for its edge
  smoothing, below). Its renderer
  (`gpu::m3`, which draws the board's polygon list by the software
  picture's rules) has edge smoothing, glow and the Comic
  look (the screen filter is the window's pass, as below) (`gpu::m3::Styles`, given to it from the settings by
  `m3::picture::Styling`), and Advanced lists those rows alone
  (`menu::Offers::model3`; the render resolution stays a Display row):
  - **Edge smoothing** (4× or 8×) is supersampling, not multisampling.
    The board's see-through polygons are mixed by the shader with a copy
    of what is behind them, so each mix is the software picture's to the
    level; a multisampled picture would have to be copied and mixed a
    sample at a time. The picture is drawn 2 (4×) or 3 (8×: 9 samples)
    times as large each way, each pixel the mean of its points
    (`m3_post.wgsl`), and the 2D layer in front is drawn over that at
    the picture's size, sharp.
    A deliberate difference (2026-12-17): since that is 4 or 9 times the
    pixels, where Model 2's multisampling is cheap, a Model 3 set has
    edge smoothing only where it is set for that set: its own settings
    (`model3/SET/settings.txt`), its title's while it has none, the
    Model 3 sets' scope (`scopes/board-model3.txt`), or `--aa`. The
    system's settings, a system-wide style (every style but Original sets
    4×) and a cabinet kind's scope (which Model 2 games share) leave it
    off here; the row shows Off and says
    why, and choosing it there keeps it as the set's own
    (`m3::menu::resolve`, `m3::menu::edit`, by where the setting came
    from). Model 2 games are not changed.
  - **Glow** is the Model 2 renderer's bloom chain (`gpu::bloom`) over
    the picture before the 2D layer in front, so the HUD stays sharp.
    The 2D layer behind is in the picture the polygons are mixed with,
    so its bright parts glow too, where Model 2's tile layers never do.
  - **The Comic look**: the bands of light and the halftone dots are
    worked out in the shader from each point's share of light, and the
    ink is Model 2's pass (`look.wgsl`) over an ID pass of the polygons
    (a texture's place in the sheets or a flat colour, and the 1/z). The
    file is `look.txt` in the set's folder (`model3/SET/`, read again
    within half a second of an edit), else the built-in Comic look, with
    the tuning rows over it; there are no per-texture tags (no texture
    packs here).
  - **Smooth modern** is Sharp on this board, and its card says so: the
    board lights each corner itself, so there is no flat lighting to
    smooth, and the rest it adds on Model 2 is Model 2's.
  - **Not on this board**: temporal smoothing (it needs each vertex's
    motion since the frame before, which Model 2's smooth motion poses
    and the Model 3 lister does not pair up), Lighting and its crease and
    brightness rows (the board's own lighting is per corner, smooth
    already; per pixel would need each corner's normal, which the list
    does not keep), the depth buffer (the Model 3 renderer always draws
    with depths, as the board does), see-through polygons (Model 2's
    checkerboard), the texture pack, material maps and texture
    filtering (no packs for Model 3), in-between frames and the wide
    screen HUD rows.
  - **Compare** draws the paused picture again with no styles and no
    screen filter into a kept picture and copies the part left of the
    divider over the window's (`m3::paint_window`, with Model 2's
    `gpu::screen::Screen::wipe`): twice the drawing, while the menu is open.
  - **Photo mode** draws with the window's styles, without edge
    smoothing where the photo is drawn at twice its size or more (its
    supersampling is the better smoothing, as a Model 2 photo leaves out
    multisampling there). Unlike a Model 2 photo, the Comic look is in
    it.
  - None of it reaches the board model: `vf3a` at frame 1200 with a
    quick save ends on state 7429cf8f52a00752 and sound
    6ebf2216e533bcb9 with 8× edge smoothing, glow at 100, the Comic look
    and the CRT look on, as with none (2026-12-17).

  What they cost (2026-12-17; `make m3-boot ... M3_ARGS="--load-state
  FILE --list-each 3 --styles ..."`: every picture of about 550 frames
  drawn at 3 times the board's size, 1488x1152, as a window of about
  that size draws it; an NVIDIA laptop GPU, Vulkan, the machine
  shared with other work, so a few ms either way; ms to the GPU's end
  a picture, its median, and what the allocator holds, MB allocated):

  | styles | `vf3a`, a fight on the beach | `daytona2`, the attract race |
  |---|---|---|
  | none | 13.8 ms, 42 MB | 11.6 ms, 43 MB |
  | `aa=4` | 17.0 ms, 127 MB | 15.4 ms, 128 MB |
  | `aa=8` | 27.7 ms, 258 MB | 29.4 ms, 259 MB |
  | `bloom=100` | 17.2 ms, 54 MB | 20.0 ms, 55 MB |
  | `look` | 15.5 ms, 75 MB | 18.7 ms, 76 MB |
  | `aa=4,bloom=50,look` | 23.3 ms, 250 MB | 24.4 ms, 251 MB |

  The time to the GPU's end includes sending the sheets and waiting for
  the GPU, so it is the GPU's work, not the drawing thread's (the call
  itself took 3 to 6 ms for each). Edge smoothing pays for what it
  draws: 4x is 4 times the pixels, 8x 9 times, each with its depth and
  the copy of what is behind (about 26 bytes a drawn pixel), so 8x at a
  4K window would want about 2 GB, and the drawing is capped by the
  GPU's largest texture. Glow and the look add about 3 and 2 ms and 12
  and 33 MB at this size. The look's tinted glass in `daytona2` shows
  the cockpit inked behind it: the ID pass leaves out any point that is
  not wholly opaque (`fs_id`), so what is behind glass is outlined.
- **Below full speed** (a game frame taking longer than a refresh, as
  `overrevb`'s interpreted SHARC geometrizer does in races) the player
  doesn't let the game drop to half speed with the refresh rate: it paces
  by the clock instead, running frames as fast as they come (the title
  bar says "too slow to sync, paced by the clock"), and goes back to the
  display once frames fit again. When the geometrizer isn't done in time
  for a refresh, that frame is drawn with the previous frame's polygons
  (counted in the title bar), so the geometrizer runs alongside the next
  frame instead of after it: polygons then lag the 2D layers and inputs
  by a frame, as in the browser.
  The audio follows the frames the game actually runs
  (`model2::pacing::Pace`, described in `docs/web.md`, "Audio rate"): once
  the game has been below full speed for 0.15 s (three times the 50 ms
  queue) it slows with it, lower in pitch, instead of running dry; while
  it keeps up only the queue's drift correction (at most 1%, inaudible)
  moves the pitch, so a frame dropped now and then is absorbed by the
  queue rather than heard. Two things keep a game that sits near its
  frame budget from bending the pitch (found on `vf2` with the Enhanced
  picture settings, whose draw alone takes 9-12 ms in a fight on top of
  7 ms of emulation, `docs/games/vf2.md`): the queue's target grows from
  50 ms to at most 150 ms (1.25 times the longest gap between redraws in
  the last 8 s) when redraws come unevenly, and the rate control's
  patience grows with it; and a gap longer than 0.1 s between redraws is
  a hitch, a pause rather than a slow game, so it isn't counted as
  frames missed (a 0.2 s hitch used to count as 3 frames run of 11 due
  and pulled the pitch down by up to 40% for seconds). Before,
  only a 0.5% drift correction steered the 50 ms queue, so `sgt24h`'s race
  start (its geometrizer at 18.7 ms a frame natively then, before the
  SHARC blocks; 6.8 ms now) would run it dry
  every few seconds, modelled from its frame costs; the title bar counts
  underruns.
- **Back to games**: leave the game for the launcher (keeping a resume
  state for Continue). The launcher lists the supported sets in the ROM
  folder, read as MAME keeps them (`<set>.zip` or a `<set>/` folder; a game
  whose chips are there under other names or layouts is listed too,
  `docs/usage.md`, "ROM folder layouts"), one card
  a title, and a supported variant is a version of its parent's card when its
  chips are in the parent's (`overrevb` in `overrev.zip`, `topskatrj` in
  `topskatr.zip`'s `topskatrj/` folder). With none found, the start page
  comes up ([Choosing the ROM folder](#choosing-the-rom-folder)). The ROM folder defaults to
  `rom/` in the source tree (or wherever the current directory has a
  `rom/` folder), else to `roms/` beside the settings
  (`~/.local/share/remodel/roms` on Linux), created on first run; `--rom` changes
  it (and is remembered).
- **Quit** (the menu's last row): asks **Quit reModel?**, starting on
  **Stay**, then closes reModel, keeping the EEPROM, a resume state (Continue,
  in the launcher), recordings and settings. In the launcher, B asks the same.

### Choosing the ROM folder

With no games, the launcher's place is taken by a page that asks for them:
**Choose a folder**, **Look again** (after copying sets in) and **Quit**. After
a folder with nothing playable it says where it looked and what was there,
and adds **Which games work?**, the list of supported games.

The folder chooser is reModel's own, the same by pad, keyboard and mouse:

| Pad | Keys | Does |
|---|---|---|
| A | Enter | open the highlighted folder (a click too) |
| X | S | use the highlighted folder; on **Up**, the folder that is listed (the hint names it) |
| Y | T | type a path (`~/` is your home folder); it is listed, not yet used |
| B | Esc | back to where the chooser was opened |

The keys' and buttons' hints at the foot can be clicked. It lists the
folder's own folders (hidden ones left out), and **Places**: your home
folder, Downloads and mounted drives (the drive letters on Windows,
`/Volumes` on macOS). "Looks like 31 games" goes by the names of the zips,
7z files and folders there; the scan that follows looks inside them. Drives
are not counted until they are opened, nor on macOS are Desktop, Documents
and Downloads. A folder that can't be read changes nothing: the folder and
games stay as they were. Nothing in the folder is changed.

**The scan** runs beside the window. If it takes more than a moment, a page
shows the file being read and how many there are; **Stop** (B, Esc) leaves
the folder and the games as they were. `--game`, a replay and a `--frames`
run wait for the scan instead, and show no page.

### The look

`crates/play/src/theme.rs` is the player's shared look, laid out at 1280x720
logical points and scaled by the window's height (`theme::scale`: 1.0 at
720, a floor of 0.85, so a 4K screen and a small laptop window share one
layout). It holds the palette (background `#04060b`, cyan `#22e5ff`, blue,
red, yellow, green), the type (Inter for text, body 16 and never under 14
points at 720p; headings in Inter Bold and sentence case), egui's style,
and the pieces screens are built from: the panel, the menu row, the
segmented control, the button-hint chips (coloured face-button circles, a
"≡" chip for Start, grey chips for keys), the focus ring (a 4 point cyan
outline with a faint fill, and a left bar on menu rows) and the toasts.

Toasts are the corner notices (bottom left): a short queue, each a card with
a status dot (green done, yellow warning, red error) that fades after 2.5 s, or later with more to read.
Errors (`Menu::error`) stay until a click on them or the menu opening;
`Menu::notify` and `Menu::warn` are the other two levels.

The fonts are in `crates/play/assets/fonts/` with their licences: Inter 4.1
Regular, SemiBold and Bold (rsms/inter) and Saira
Semi Condensed Bold (Omnibus-Type, for game titles and the header's plates),
static TrueType because egui doesn't instance variable
fonts. All are SIL OFL 1.1, and `make dist` copies the licences into
`THIRD-PARTY-NOTICES.txt`.

### Catalogue

`--catalogue` (or the **Catalogue** setting: Settings, System; off by
default, applies when a game starts; `--catalogue off` overrides a saved
`on`) observes the game into its catalogue as you play: every distinct 3D
texture, 2D tile pattern, tile layout (logos, labels, number fields) and
object the game shows, each with how often, where and with what, and every
texture RAM upload (`out/GAME/catalogue`, or `--catalogue-dir DIR`; the
store, the report and the browser are in docs/uplift-studio.md,
"Catalogue"). Play every course, every character and the menus normally and
the catalogue fills; each run of the player is one session, and sessions
add up. `--catalogue-every N` sets the frames between samples (default 60,
about once a second; a sample is also taken, at most every 8 frames, when
the 2D layer is rewritten in bulk or textures are loaded).

What it costs: the game thread, once a frame, drains the texture watch (a
counter compare, 0.3 ms only on frames where the game wrote texture RAM), and
once a sample copies the frame's renderer inputs (about 4 MB) to a worker
thread, which identifies, draws and writes: the game thread never waits for
it (a sample the worker has no time for is dropped and counted). It turns the
geometrizer's lighting side channel on (for the models' addresses), which is
what `--shading` and `--materials` do too. `--frames N` with `--catalogue`
prints the cost at the end (`catalogue ... game thread X ms a frame`). The
emulation, its state hash and what is drawn are unchanged. A save state
loaded in the middle is handled (the watch starts from the loaded textures
and says so; the next sample is taken at once).

### The Model 3 player's menu

A Model 3 set (docs/hw/model3.md, "A window to
play in"; from the launcher, `--game`, or `remodel-play-m3`) has this menu too: the
Esc panel and the settings screen of a Model 2 game, drawn by the same code
(`menu::Menu::ui_with`, `pages/`; since 2026-12-24, with main's settings
screen) with what it offers (`menu::Offers`, `m3::menu::offers`,
"The settings screen" above): the Esc panel's Resume, Quick save, Quick load,
Save slots, Photo mode, Cheats, Picture style, Volume, Settings, Reset game
(below), Report a problem ("Reporting a problem"), Back to games (from the
launcher only) and Quit reModel; the settings screen's Picture (its
renderer's rows: Render resolution at the window's pixels or the board's one
to four times, edge smoothing, CRT, glow and the comic look; no Texture pack
tab), Screen (the shape, fullscreen, link play layout, HUD position where the
set has it, and the Bezel rows),
Controls (remapping the pad and the keyboard, below, with Steering, Response,
Rumble, the controller check, `crates/play/src/m3/check.rs`; and named devices, the player's own lent to the session,
`Session::lend_joy`), Sound (two levels, or one for a set with no music board), Speed and
input lag (Exact arcade speed, In-between frames and Run-ahead, "Run-ahead on
Model 3"; the overlay and Variable refresh) and Game (the operator menu,
Factory settings). The Screen shape is the shared setting (`settings::Aspect`:
fill the screen from 4:3 to 32:9, 4:3, or 16:9 at most), and `--aspect W:H`
draws a set that wide on any window while the setting is fill. Esc or
the pad's Guide, or Start and Select together, opens it; the game waits
while it is open. F5 and F9
work with it open, as over a Model 2 game. Its settings
and remaps are kept as a game's here are, under `model3/SET/` in the data
folder ("Files"), and the launcher's Game settings for the set are the same
pages over the same files ("Model 3 sets"); what is player-wide here (fullscreen, the overlay) is
player-wide for both players. A set whose Model 3 poke table has cheats
(`vf3a`, `scud`, `srally2`, `daytona2`, `lemans24`, `harley`, `vs2` and
the versions docs/cheats-model3.md lists) has the **Cheats** row and page too ("Cheats", above).

- **Steering and pedals** (the Controls page's button, or its summary
  card's Change): the Model 2 player's Steering and rumble page without its
  Rumble tab (with it, and named so, for a set whose force feedback is
  decoded: the racers, `srally2`, `srally2x`, the `eca` and `scud` sets,
  `daytona2`, `dayto2pe` and `lemans24`, "Rumble" above and the parity
  table below), the same settings with the same meaning (`tuning`, kept per
  set; System settings' tuning is the default). `crates/play/src/m3/feel.rs`
  applies them on the board model's thread once an emulated frame, as the
  Model 2 player steps its steering filter once a frame: a driving game's
  `wheel` (`daytona2`, `scud`, `srally2`, `lemans24`, `harley`, `dirtdvls`,
  `eca`) on a stick goes through the steering feel (Direct, Smooth, the
  default, Arcade or Custom: the response, the smoothing and the turn-in and
  return rates, `steer::SteerAxis`, the code Model 2's `SteerFilter` uses);
  any other dial on a stick takes the Sticks tab's response, a pedal (or a
  dial) on a trigger the Pedals tab's, and neither is ramped: a stick's or a
  trigger's position is the player's. Keys and buttons turn a wheel, a
  dial or a pedal out and back by the manifest's `KeyRamp` (8 frames each
  way, `romset::games::model3_controls::KEY_RAMP`), stepped by the same
  `KeyRamp::step` the Model 2 player steps `daytona`'s wheel by (since
  2026-12-20; before, the player's own 0.12 of the travel a frame, about
  8.3 frames); a gun's aim is unchanged. No Model 3 game's
  own dead band is known, so the feels' skip over it does nothing yet. F6
  flips the feel to Direct and back for the run, as on Model 2. Before
  this, every dial, stick and trigger alike, followed at 0.12 a frame. A
  `--keys` script leaves the dials to the script, so scripted runs and
  their hashes are unchanged.
- **Picture** (since 2026-12-17; before, the Display tab had the CRT and
  Screen rows alone): the Model 2 player's Picture page, its style
  cards, Compare, Screen rows and Advanced page, over the same settings
  kept per set, with the rows this board's renderer has ("Picture
  styles", "On a Model 3 board"). The screen filter (the Model 2
  player's Screen filter row and its controls, through the same pass,
  `gpu::screen`, since the 0.26.0 merge; before, the CRT look) and the
  Screen rows (**Brightness**, **Gamma**, **Black level**: the formula of
  `gpu::Quality::screen_adjust`) are a pass of the window's
  (`crates/play/src/m3/picture.rs`); edge smoothing, glow and the Comic
  look are drawn with the picture (`gpu::m3::Styles`). Each is used only
  when set: at the defaults the picture is shown as before. `--aa`,
  `--bloom`, `--look`, `--shader` (or `--crt`), `--brightness`, `--gamma` and
  `--black-level` set them for a run.
- **Save slots**: the Model 2 player's page, the quick save and slots 1 to
  4, each a state in the set's `saves/` (`quick.save`, `slotN.save`: the
  quick save's format, sound boards included) with its thumbnail beside it
  (`slotN.png`, the picture shown when it was saved, without the CRT
  look, at `saves::THUMB_SIZE`). A slot's Save asks the board model's thread for a
  state between frames, as F5 does; its Load loads it there and closes the
  menu. A slot's card says when it was saved, by which reModel and whether
  this one loads it, from the file's header (`model3::save::info`). F5 and
  F9 stay the quick save's, and the launcher's Saves list the same files
  ("Model 3 sets").
- **Photo mode** (F8, the menu's row, Select+Y; `--photo`,
  `--photo-history`, `--photo-dir`): the Model 2 player's photo mode, its
  dock, controls, scripts and files, over the board's picture: a free
  camera that lists the held scene again from another eye, a time scrub
  over the last seconds of pictures (a history of the scenes the lister
  took, not machine states), depth of field, the look, vignette, grain,
  aberration, letterbox, the HUD (the front tile layer) on or off, photos
  up to 8K. The board waits while it is open, and the game goes on as it
  was (`docs/photo-mode.md`, "Model 3": what it lacks beside Model 2).
  The window's F8 picture before this (a PNG of the window as shown) is
  gone; the shutter at live with the camera left alone takes the game's
  picture at the photo's size instead.
- **Players** (every set, second on the pause panel as over a Model 2
  game; since the 0.31.0 merge, 2026-12-31): the Model 2 player's Players
  page and model of who plays (`players::Players`, "Players"), over this
  menu; the launcher's game page has the same **Players** row for a Model 3
  set, and Play together on this screen asks who plays as for a Model 2
  game. Who plays is the same, kept in the same `players.txt` (the player
  lends its model to the session, `crates/play/src/m3/seated.rs`). A Model 3
  set's bindings say whose each input is (a pad's buttons are its own
  player's), so a player is a player number here (and machine N's in link
  play on one screen). The pads play as on a Model 2 game, by the same code
  (`Players::plays`, `pads_of`, `in_charge`; "How the game reads the keys
  and buttons"): just you, every pad plays player 1 together, each through
  its own gate, and the one used last on purpose gives the sticks and
  triggers; with players set each player's devices play that player, and a
  device of nobody's plays nothing. Every pad's Start and Select open the
  menu and its Select hotkeys work. The mouse and keyboard play their
  player, its player 2 keys (`start.p2`) staying player 2's and the
  cabinet's switches (coin, service, test) player 1's; set as nobody's they
  play nothing (the mouse then aims player 1's gun). The rumble goes to the
  controller `rumble_for` picks (player 1's with players set, else the one
  chosen on the page, else the pad in use), a new controller is told of in
  the corner, and a set starting says who plays it, as over a Model 2 game.
  A controller lost mid-game pauses the set under the Model 2 player's box
  ("A lost controller" above), by the same code (`lost::Watch`, since
  2026-12-31: `m3/seated.rs`): the same words, its first second deaf, the
  same joining presses, Players opening the page over the pause menu, Play
  on without the missing player, Resume, a held button kept from the game
  until let go; no box under the menu, photo mode or the Players page, in a
  scripted run, a run that ends by itself or the launcher's preview; in a
  network game every device plays on. Until then it paused under the set's
  menu, which said who was missing. Until 2026-12-31 the seats
  (`seats.txt`, no longer read) did this; until 2026-12-20 a second pad
  played player 2 with the seats as they start, and had no gate.
- **Reset game** (asked twice, as over a Model 2 game) powers the board
  off and on between two frames (`crates/play/src/m3/switches.rs`), as
  the Model 2 player's does (`crates/play/src/power.rs`, "Reset game"): a cabinet's reset is its power switch, and what outlives
  it is what the board keeps unpowered. The board model's thread writes
  that (the settings EEPROM, the backup memory, the clock: the set's
  `.kept` file) as the end of a run does, makes the machine at reset
  from the same chips, puts it back, and sends the sound boards to their
  state at power-on; RAM, CPU and the 2D and 3D devices start afresh, and
  the window's picture goes until the game draws one. So a run reset at
  frame N goes on as one started from the file the reset wrote: `vf3a`
  reset at frame 300 (`--reset-at 300 --frames 1200`) and a run from the
  `.kept` of a 300-frame run (`--frames 1200`) end on the same state and
  sound hashes, 1fda3c790be2ca8a and 6ebf2216e533bcb9 (2026-12-16). A
  soft reset of the CPU alone was not chosen: it would keep RAM and the
  devices as they were, which no cabinet switch does.
- **Operator menu** (the menu's row or Select+X, each asked twice, as
  over a Model 2 game: "Operator (test) menu") is the Model 2 player's
  operator mode, its code and its hint bar (`crate::operator`,
  `crates/play/src/m3/switches.rs`): the menu closes, the board model
  holds Test for the first five frames (a frame each, on its own thread),
  which opens the game's test menu, and the pad's d-pad down and A are
  Service and Test, kept from the game, until B, Esc, the Esc menu or a
  reset; F1 and F2 are Service and Test all the time. As over a Model 2
  game, seated players make no difference: every pad, seated or not, is
  remapped while it runs (`operator::allowed`, `operator::set_gates`;
  refused only in link play and network games, since 2026-12-20). A game in its test
  menu draws it on the 2D layers alone and asks for no 3D picture
  (`vf3a`: none in it), so once a game has asked for none for four
  frames (`m3::STILL`) the board model sends the 2D layers alone a frame
  each and the window shows them over the last 3D picture it had, as
  the board keeps showing its last picture (*unconfirmed* on a board:
  the window shows the layers over it; `vf3a`'s test menu covers it).
  Fewer than four is a game drawing at 30 or 20 frames a second, whose
  pictures bring the layers. *Confirmed* (2026-12-17, a hidden window,
  `vf3a`): Select+X twice by `--nav` opens the test menu with the bar
  over it, and d-pad down moves its arrow (EXIT to CPU MEMORY TEST to
  VIDEO MEMORY TEST); a plain run still ends on its hashes (frame 1200
  with a quick save: 7429cf8f52a00752, sound 6ebf2216e533bcb9). and options have, and the Model 3
player's (2026-12-15):

| Model 2 player | Model 3 player | Why not, where not |
|---|---|---|
| Resume, Quick save, Quick load, Quit / Back to games | Has | The same notices (`crate::saves`) at the same levels (`theme::Level`, since 2026-12-20: an empty slot and run-ahead too slow to keep up are warnings, not errors) and refusal of another set's state (`romset::catalogue::another_version`) |
| Save slots | Has | The same page and files, `model3/SET/saves/` |
| Photo mode (F8: free camera, time scrub, focus, effects) | Has (most) | Drawn with the window's picture styles; no shading, bloom or depth buffer rows of its own (the Model 2 renderer's), and Save this moment only at live: `docs/photo-mode.md`, "Model 3". `--photo` scripts run by the same runner (`photo::run_script`, since 2026-12-20): in frame order, with `stay=`. A failure returns to the game as on Model 2 (#52, since 2026-12-21): a draw that panics leaves photo mode with "Photo mode failed", a photo too large for the GPU's readback is refused with the reason, the readback is caught (`gpu::try_read_back`), and the picture styles come back whatever happens (`gpu::restoring`) |
| Cheats | Has (2026-12-18) | The same row, page, save marks, report line and rules, for a set with a Model 3 poke table (every first release candidate's, the versions in docs/cheats-model3.md, "Found so far"). Not in link play on either board (no Cheats row, as one window shows several machines), greyed in a network game |
| Players (who plays, the pause panel's row, the game page's row) | Has (2026-12-17; the Players model since 2026-12-31) | The same page, model (`players::Players`, `players.txt`) and pad hub (`padhub`), for every set (above): just you, every pad plays player 1, as on Model 2; the start line, new-controller notices, named pads and the rumble controller's choice are the same code, and so is the box over a lost controller (`lost::Watch`: the same pause, answers and joining presses, since 2026-12-31) |
| Reset game | Has | A power cycle in place keeping what the cabinet keeps, on both boards (above, and "Reset game"; Model 2's since 2026-12-20, before which it started a new session), the sound boards reset by the same sound thread's Reset (`sound::Sound::reset`). In link play on one screen both boards start the session again from power-on, every cabinet from what it keeps (written first) and a new hub, the resume state left alone (Model 3's on its board thread, `m3::switches::restart_link`, since 2026-12-22); refused in a network game with Model 2's words |
| Save, resume and kept files | Has | One set of slot names (`saves::slot_in`, `resume_in`) and one whole-file write (`saves::write_whole`: beside, then renamed) for every file the player keeps on either board, since 2026-12-20. A Model 3 set keeps its cabinet in its folder (`model3/SET/SET.kept`), its own one file where a Model 2 game has `eeprom.bin` and the rest: the board keeps EEPROM, backup memory and clock as one |
| Link play | Has (2026-12-21) | The same `LinkSet`, `NetPlay`, launcher Play together and network page for a linked Model 3 racer (`scud`, `daytona2`, `srally2`, `harley`, `lemans24`, `skichamp`, `spikeout`, `dirtdvls` and their versions but `scudj`, which has no link settings, and `srally2x`, which has no race of two; docs/model3-link.md, step 6), each cabinet's role and car number set in its own kept file in `SET/link/`. Every machine's sound, mixed by the same `link_audio` setting and the menu's levels. Since 2026-12-22 as Model 2's in every row: quick save and load, the slots and the resume state hold the whole set (`LinkSet::save`'s tail in the state file's sound part), in the link session's own folder (`SET/link/saves-N/`, as `SET-linkN/saves/`), `--start-from` with `--players`; Reset game and Factory settings restart the session; cheats, photo mode, run-ahead, smooth motion and the operator menu are off as on Model 2; a network game refuses saves, Reset game and Factory settings in Model 2's words |
| Link play's rows (Players page: layout for two, sound, input delay when hosting) | Has (2027-01-01) | The same rows, for a set that links; no texture pack row |
| Play time (last played, and for how long) | Has (2027-01-01) | The same file and rule (`playtime`): not while paused, in a preview or in a scripted run |
| Menu sounds | Has (2027-01-01) | The same sounds, setting and player (`menusound`) |
| Operator menu | Has | The same operator mode, hint bar and rule (`crate::operator`, below: allowed with players set, refused in link play and network games on either board); F1 and F2 as before |
| Report a problem | Has (Help) | The same pages and zip, with the set's own files ("Reporting a problem") |
| Picture page: the styles, Compare, Screen rows, Advanced | Has (2026-12-17) | The same page, cards and settings; Smooth modern is Sharp here (its card says why) |
| System settings over the game (the pause menu's Settings) | Has (2026-12-30) | The same pages, values and saving as over a Model 2 game: the system's values shown and kept for all games (`keep_system`, `system_view`, `system_choice`, shared with the Model 2 player), then the set's own read again (`m3::menu::keep_system`, `resolve`) and played with at once, a set with a style of its own keeping it. The look, horizon, start-up, menu sounds and motion are kept too; the player takes the session's changes on as it ends (`Ended::settings`, `Settings::take_system`). Its Controls page too (2026-12-31): the player's named devices and profiles are lent to the session with its pads (`Session::lend_joy`, given back in `Ended::joy`), so what it sets up for a kind of cabinet is the player's, and the set plays by it at once (`take_profile`). *Confirmed* (2026-12-30, `vf3a`, headless, `--nav`): Settings opens Picture, Display, Sound and System; Picture style Sharp and Brightness 4 are written to `play-settings.txt` and the game's picture follows at once |
| Settings' picture of the game beside Picture and Screen, and the style's close-up | Has (2026-12-30) | The same rules and texture slot (`live_slot`, `pages.has_game`, `live`, `wants_picture`, `closeup`, `own_style`): the game drawn for the page alone while it shows the picture, the window cleared under it and no surround (`m3::paint_game`, as Model 2's `draw::Live`), and beside Picture style the close-up at `CLOSEUP`'s size beside the arcade original (`m3::paint_closeup`, through Compare's wipe); not in link play on one screen. *Confirmed* (2026-12-30, `vf3a`, headless, `--nav`): System settings > Picture shows the close-up (Arcade original, then Sharp beside it) on Picture style and "The game as it is now" on the other rows. The launcher's Settings shows a Model 3 set's picture ("Model 3 sets" in "The launcher") |
| Edge smoothing (MSAA 4x, 8x) | Has (Advanced) | Supersampling, 4 or 9 samples a pixel: the board's see-through polygons are mixed by the shader, which multisampling can't feed. Deliberately only where set for the set (its own settings, its title's, `--aa`), never from the system's settings or style: it is 4 or 9 times the pixels ("On a Model 3 board") |
| Glow (bloom), Comic look and its tuning rows | Has (Advanced) | Glow takes in the 2D layer behind; the look is `look.txt` in the set's folder or the built-in one, with no per-texture tags |
| Temporal smoothing, Lighting (smooth, per pixel), depth buffer, see-through polygons, crease and brightness rows | Can't | The Model 2 renderer's: the board lights each corner itself and always draws with depth, and temporal smoothing needs motion vectors per vertex, and the Model 3 lister pairs only placings between frames (smooth motion's), not vertices ("On a Model 3 board") |
| Texture pack, material maps, texture filtering | Can't | No texture packs for Model 3 sets |
| Render resolution | Has (Display > Resolution) | The board's multiples or the window's, a Display row as before, not Advanced's |
| Screen filter (Arcade CRT, Studio CRT, Lines, Game pixels, and their controls) | Has (Picture, Style) | The Model 2 player's filters and pass (`gpu::screen`), over the board's picture (since the 0.26.0 merge; before, the old CRT look) |
| Tune over the game (the live dock) | Has (since the 0.26.0 merge) | The same dock, Esc Picture row and Compare (the shared `PictureState` wipe, which `m3::paint_window` draws); its cells are the rows this board offers (`pages::offered`): Rendering has Render resolution, Edge smoothing and Bloom |
| Screen: brightness, gamma, black level | Has (Picture) | |
| Aspect, fullscreen (F11) | Has | |
| Bezel: Frame, Edge glow, Frame lighting, Frame fit, Side fill | Has (2026-12-24) | The same rows, settings, `--bezel*`, `--edge-glow` and `--lighting`, frame lookup and surround pass (`surround::session`, `m3::surround`): a set's frames by its own name, its title's, its cabinet kind's and `board-model3` (docs/bezels-reference.md, "Which frame is used"), its lamps and streaks on the set's signal table through the board's signal port (`model3::signals`: the RAM big-endian, the lamps port as register 0x14). Kept apart: the board model reads the signals after each frame for the window (it runs on its own thread), and the built-in strips are Model 2 games' art, so a Model 3 set has none |
| HUD position on wide screens | Has (Screen, the racers and `fvipers2`) | The same setting, `--hud` and row, and the same code for the elements (the `hud` crate: Model 2's rules, moved there): the 2D HUD is the tile layers in front of the 3D picture, the 3D parts are the views over the scene from the layer `romset`'s `WIDE_HUDS` names (`daytona2`, `scud`, `srally2`, `lemans24`, `fvipers2` with no 3D parts, and their clones; the other titles stay in the middle, each for a reason in its docs: docs/hw/model3.md, "Wider pictures"); only over the race (a fight), line-scrolled banners kept in the middle, and a gauge's marks kept with it (docs/hw/model3.md, "Wider pictures"). Other sets have no row |
| Performance overlay (F7) and its corner | Has | The same state, F7, setting, sampling and Mode row (`overlay::State`, `overlay::mode_text`, since 2026-12-20); Full adds the lister's time a picture (this board's renderer lists on a thread of its own) |
| Variable refresh row | Has (Display) | The same row and player-wide setting (`vrr`); the board's clock paces with it on |
| Exact arcade speed | Has (Speed and latency) | The same row and setting (`exact`): on, the board's own 60 Hz clock paces; off, a frame a display refresh near 60 Hz |
| Run-ahead | Has (Speed and latency) | The same row, setting (`run_ahead`), help, `--run-ahead N` and 3 s rule; a second board model runs the frames ahead ("Run-ahead on Model 3"). No per-game lag table yet: 0 to 3 for every set |
| Smooth motion | Has (2026-12-18) | The same row, setting (`smooth`) and `--smooth`; placings matched by the scene's nodes first ("Smooth motion on Model 3") |
| Sound levels (effects and music, or one) | Has | The same sound code (`sound::Sound`, since 2026-12-20): one sound thread, queue, rate control, pausing and save-state hand-off; the boards' emulation alone is the board's (`sound::Board`) |
| Controls: remapping, shortcuts tab | Has | The same Shortcuts tab and lists (`menu::controls`, since 2026-12-20); each game's controls and default keys are a romset manifest of the Model 2 form (`romset::games::model3_controls`, since 2026-12-20; before, the player made one from its own tables), every set's defaults pinned (`crates/play/golden/model3-default-controls.txt`), and the remaps' files unchanged. The mouse's bindings stay the player's (`m3::binds::MOUSE`): a Model 3 gun's aim is two dials, not a Model 2 gun's place in the view |
| Key ramp (keys on a wheel, dial or pedal) | Has | The same `romset::KeyRamp` from the manifest and the same stepping (`KeyRamp::step`, since 2026-12-20). Kept apart: a Model 3 pedal's keys press it in over `model3_controls::KEY_RAMP` (a driving game's pedals are analogs as Model 2's since 2026-12-31, the others still buttons of its manifests), where Model 2's `daytona` puts its pedals down at once |
| Named devices (wheels, pedals, shifters, sticks by name) | Has (2026-12-31) | One `Joy`, one `devices.txt` and one profile of each kind of cabinet for both boards: the player lends its devices to a Model 3 session with its pads (`Session::lend_joy`, `Ended::joy`), whose pump gives every device's elements to `joy` and keeps named devices out of the pad hub and the menu, as `poll_pads` (`joy::source::pump`, `leave_pads`, `who_pad`, `claims`). A set's bindings have its kind's profile under its own lines (`romset::bindings::kind_of` finds a Model 3 title's kind; `Bindings::with_profile`), and its named devices' elements are inputs of its own (`m3::binds::Input::Joy`), read once a frame as a Model 2 game reads them (`Joy::axis`, `Joy::button`: `PadsRead::joy`), the H gate's buttons and the steps moving the lever (`lever_moved`, "Gear lever" a real gate too). Controls' tuning of a wheel is kept for the kind (`keep_for_kind`). Devices waiting are told of over its menu by the same function (`tell_devices`). Kept apart, for a reason: a Model 3 set's analogs go to its board model's thread (`feel::From::Device`: as they are, never the stick's feel), where Model 2's are written to its machine's ports at once. Checked with a virtual wheel (`make named-device-test`); no real wheel tried |
| Controller check | Has (Controls) | The same page and counters (`inputcheck`), fed the same way: the session's pad loop gives them every raw event, the keys are the check's while it is up (Esc is Done), and the game's buttons are read through its bindings by `inputcheck::sample`, against a 60 Hz frame |
| Steering feel, smoothing, rates; steering, stick and pedal response (dead zone, sensitivity, curve) | Has (Steering and pedals) | |
| F6 steering feel A/B | Has | F6 or Select+B, and the same Feel help |
| Rumble and force feedback | Has, for the racers (2026-12-19; hits from the games' RAM and wheel force as previews, 2027-01-02) | `srally2`, the four `eca` sets, `dirtdvls`, the `harley` sets, `magtruck`, the five `scud` sets, `daytona2`, `dayto2pe` and `lemans24` decoded, and the fishing rod of `bass`, `getbass` and `bassdx` (2026-12-30, docs/force-feedback.md 9.3), `swtrilgy` and `swtrilgya`'s lever and `oceanhun` and `oceanhuna`'s guns, with the same rumble, settings, Rumble tab and Test rumble as Model 2 ("Rumble", "On a Model 3 board"). Gaps: `lemans24`'s kicks have no side (`scud`'s and `daytona2`'s have, since 2026-12-19); the feel untried with a pad |
| Command line | Has (2026-12-20) | One parser and help for both boards (`args.rs`, "The command line"): `--game SET` and `--model3 SET` take every shared option; `--load-state`, `--cheats`, `--refresh`, `--sound-db`, `--music-db` and `--scale` came to Model 2 from Model 3. Each board-only option is refused for the other's games with its reason; left on Model 3 alone: `--kept`, `--eeprom`, `--home`, `--keys` (Model 2's script is `--input`), `--stats` and `--aspect W:H`; `--quick-save-at`, `--quick-load-at` and `--reset-at` reach both boards since 2026-12-22 |
| More: factory settings | Has (2026-12-20) | The same row, help and two presses (`menu`), from the game and the launcher's game settings; the files are the set's kept file and resume state (`factory::model3_files`), and in a game the board is powered on as a new cabinet between frames |
| More: geometrizer, catalogue, texture filtering | Can't | Model 2 only (the chip geometrizer, texture packs): the More page leaves them out for a Model 3 set (`menu::model2_more_rows`) |
| Free play row ("Only in linked games") | Has (2027-01-02) | The same setting (`free_play`), as On or As its Coins setting for linked games ("Free play"): one game alone has free play as a choice of its own Coins row (Game settings, Cabinet) |
| Record and replay (`--record`, `--replay`, `remodel replay`) | Has (2027-01-02) | The same format, recorder and live replay (docs/replay.md, "Model 3 sets"); the gun games too. Not link play, as on Model 2; no menu or settings events in it |
| Network panel: the badge, the overlay's Network section, a report's `net.txt`, the log's `net` lines | Has (2027-01-02) | The same panel, text and lines (`netplay::NetPlay`, `netverdict`): the session is on the board model's thread, which hands them to the window (`m3::net_tick`). Not seen in a game between two machines yet |
| Player tags in link play on one screen | Has (2027-01-02) | The same tags (`linktags`); the performance overlay is not shown there on either board |
| A screen filter too slow for the machine turned off | Has (2027-01-02) | The same rule and words (`tooslow`) |
| Gamepad shortcuts (Start and Select for the menu; Select with Y, RB, LB, B) | Has | The same code (`padhub`, `pad::Gate`, since 2026-12-20): every pad's own gate; short presses held for the game's next read; the pad in charge of each player gives their sticks (`Players::in_charge`), and the pad in use the menu's stick, the controller check and the Controls page. Select tapped alone is still the coin, at its release. Select+Y opens photo mode; Select+X twice the operator menu (above) |

## Remapping

**Settings > Controls** has four tabs:

- **The game's own controls**, named by its kind ("Wheel and pedals", "Light
  guns", "Twin sticks", ...): wheels, sticks and other devices
  ([below](#wheels)).
- **Pad** and **Keyboard**: what they do in the game.
- **Shortcuts**: the player's own keys and pad buttons, which are fixed.

LB and RB change the section, LT and RT the tab. It opens on the first tab if
a device there is in use for this kind of game, else on the Pad tab if a pad
is connected, else on the Keyboard tab; after a notice about a new device, on
that device. With no game (the
launcher's Settings) the page shows what is set for driving games.

**The rows.** Each row is one input of the game, what plays the game first
and Coin, Service and Test last, with what is bound to it at its right.

- **A**, Enter or a click waits for an input, which takes the place of what
  this tab has there. It waits 10 seconds; Esc, or B held, cancels.
- **Y** (O on the keyboard) opens the row's options, those that apply: Flip
  the direction, Add another, Clear, Back to default, No device for this.
- A square marks a row whose binding was changed. X on a pad or Del puts it
  back.
- **In Game settings** a change is that game's alone, and its row then says
  "Only for" and the game. Until then the game follows what its kind of cabinet
  has. X or **Back to default** gives up the game's own line; on a row that only
  the kind has changed, it gives this game reModel's default.
- **In Settings** a change is for every game of the same kind (an input no kind
  has, or one that game sets for itself, is for that game; the line under the
  help says which). **Controls for**, at the top of Settings > Controls, chooses
  the kind, among those you have games of. It starts on the kind last played.
- A game's keys and pad buttons for one input are kept together: a key set for
  one game keeps that input's pad button as it is, whatever is set for the kind
  later.
- On the Keyboard tab an analog input has a row for each end ("Wheel left",
  "Wheel right"; a pedal has one).
- In a light-gun game the mouse is the gun. The pad aims it with its sticks,
  and what fires and reloads it is in the group "The gun the pad aims".
- The last row, **Reset pad bindings** (key bindings, wheel and pedal
  bindings, ...), asks for a second press. In Settings it puts that tab's
  bindings back for every game of the kind. In Game settings it changes that
  game alone: its pad or key bindings become reModel's defaults, and its
  devices follow the kind's again. Tuning and calibration stay.

**The picture.** Beside the rows (Settings > Controls), at the top of the
panel: the pad, the keyboard, and on the first tab the game's own kind of
controls: a wheel and pedals, a light gun, twin sticks or an arcade stick.
There is no art of flight sticks, handlebars, boards or skis, so their tab
has no picture.

- Each part the game uses is labelled beside it, with a line to it; the
  labels follow the bindings. A part with several actions has one label: a
  stick used four ways is "Right stick", both players' triggers "Trigger".
- The focused row's part glows. While a row waits for an input, the part
  pressed glows too (on the keyboard, a key pressed is taken at once).
- The pad has its sticks offset, or side by side when gilrs's name or vendor
  for it looks like Sony's; button names in the rows follow.
- On the wheel and gun only parts placed by what they do are labelled (wheel,
  gas, brake, the two paddles; the trigger). What else is bound (views, a gear
  lever, Start) is listed under the picture: which button that is on your
  wheel is not known. A dim label has nothing bound.
- The twin sticks and the arcade stick show the game's actions, not where the
  buttons are on yours, and a line under them says so. On each twin stick the
  trigger is the shot and the top button the dash. On the arcade stick the
  game's buttons are the upper row from the left, in the order of the tab's
  rows, and the two small buttons are Coin and Start. The order is reModel's:
  guard (or hold, or barrier), punch, kick in Virtua Fighter 2, Fighting
  Vipers, Dead or Alive, Last Bronx and Sonic Championship, so one set-up
  stick fits all five. It is not confirmed from any cabinet's panel. Both players share one picture.
- Player 2's rows have player 1's names under their own heading; elsewhere
  (Start and Coin, messages, a device's card) "(player 2)" follows the name.
- Keys the drawing doesn't have (F1, the numeric pad) are listed under it.
- The live meters are under the help while the focused row is an axis.
- At 4:3 there is no panel and no picture: with it the list would show fewer
  than five rows. The meters are under the list there, but on the Pad tab
  only while a row waits for an input, or the pad is tried.

**Try the pad** (the Pad tab, and the Steering feel and Triggers and sticks
pages, while a pad is connected) shows what the pad sends without it moving
anything: the meters have every stick and trigger, and what is pressed glows
on the picture. Until it ends nothing from any controller moves the menu or
changes a tab, Start with Select included. Hold B (by the pad's own name:
Circle on a PlayStation pad) for about a second to end it; a short press only
shows. Guide ends it at once, for a pad whose B doesn't work, and it ends by
itself after 30 seconds with nothing pressed or moved. Esc on the keyboard
ends it too, as do unplugging the pad, leaving the window and leaving the
page. **Try the device** is the same for a
wheel or other named device, on the first tab and on Wheel tuning. (The
set-up steps need no such thing: what they measure is a named device, which
never moves the menu.)

The art is `crates/play/assets/controls/` (original, with its prompts in its
README); the parts' places are in `figure.rs`, what goes on them in
`pages/controls/picture.rs`.

**Conflicts.** A key or pad button bound to two inputs is allowed: both get
it. A notice says so when you bind it ("Shared:") and the row's help says
"Also ...: both get it", except where the game's own defaults share it
(`skisuprg`'s two ski angles share the arrows on purpose). An input of a
wheel or other device that already does something else is asked about first:
leave it, or use it here instead. The player's own keys (Esc, F5, F6, F7, F8,
F9, F11) can't be bound: pressing one while a row waits says so, and it waits
on.

**Steering and rumble.** The Pad tab's links, each there only if this
game has a use for it (B comes back):

- **Steering feel**: the choice (Direct, Smooth, Arcade, Custom), then
  **Steering dead zone** (0 to 40%), **sensitivity** (50 to 150%), **curve**
  (Linear; Fine, a little finer than Linear around the middle; Gentle, which
  counts small movements for less; Quick, for more), **Smoothing**, **Turn
  in** and **Return**. What the chosen feel fixes is grey and says so ("Set by
  Smooth").
- **Triggers and sticks**: dead zone, sensitivity and curve for the triggers
  (gas, brake), and the same for sticks that aim or fly. In the light-gun
  games it has **Stick aim** as well (below).
- **Rumble**: on or off, **Strength**, and **Test** with a pad connected
  ("Rumble", above). On macOS the page only says there is no rumble there.

The first two have live meters: what the pad sends, and what the game gets
of it. A wheel's own tuning is on the first tab ([below](#wheels)).

**Aiming Star Wars Trilogy.** A stick, the d-pad or the arrows move its
sight and it stays where you leave it, and the mouse puts it where the mouse
is. **Controls**, **Pad**, **Triggers and sticks**, **Stick aim** set to
**Points** has the sight go back to the middle as you let go, as the
cabinet's lever does. In the stage select and the duels the stick is always
the lever (docs/games/swtrilgy.md, "The sight").

**Aiming a gun with a stick.** For a light gun (or a Wii Remote through a
driver) that shows up as a gamepad and reports where it points as a stick.
**Controls**, **Pad**, **Triggers and sticks**, **Stick aim** (`stick_aim`):

- **Moves crosshair** (`move`, the default): pushing a stick moves the
  crosshair, and it stays where you leave it.
- **Points** (`point`): the crosshair is where the stick is. Full left, right,
  up or down is that edge of the game's 4:3 picture and the middle is the
  middle, each way on its own, so the corners are reached. There is no dead
  zone, curve or smoothing (the Stick rows are grey, and the controller
  library's own dead zone is off too).

Pointing reads one stick: the left one, until the other is moved clearly (a
quarter of its travel), so an idle stick's noise changes nothing. A stick at
an edge is aim at the edge of the picture, not off the screen: reload is its
button. With two guns, join each on the Players screen
("[Players](#players)"); until then all pads play player 1 together. Two
identical pads unplugged and plugged back in the other order can swap players
where the system does not say which port each is in: on the Players screen,
press **Move to the right side** on one, which swaps them.

While a game's guns are pointed, the left stick moves no menu (use the D-pad)
and can't be bound on the Controls pages, as a gun would bind itself; to bind
it, set Stick aim back to Moves crosshair first. The stick that is aiming
flies no photo camera. (The launcher, with no game running, still follows the
left stick.)

A crosshair is drawn where a pad's stick aims a gun, once that pad is used:
a stick pushed (with Points, moved), or its fire or reload pressed. It goes
when the mouse takes the gun, and after a new game, a reset or a loaded state,
until the pad is used again. With two players set
each has one, numbered 1 and 2; Behind Enemy Lines, Gunblade NY and the Model 3
gun games (The Lost World, The Ocean Hunter, L.A. Machineguns) draw
their own, so set players' guns get none from the player there. `rchase2`, whose gun is itself a stick, has no such row, and the
browser build only moves the crosshair.

How it looks is set by the **Crosshair** row, which is in a gun game's
settings on **Cabinet**, **Picture and sound** and **Controls** (the Light guns
and Pad tabs); in Settings, **Picture** > **Crosshair in gun games** is for all
of them. Over a game it opens the **Crosshair** tab of Tune the picture, with
both crosshairs at their real size on the game; elsewhere a page with the same
settings beside the game's picture. Back returns to the row. They are
**Crosshair** (`crosshair`, on by default; off suits aiming down the gun
itself), **Crosshair size** (`crosshair_size`, 75 to 300%, 100 by default) and
**Player 1 colour** and **Player 2 colour** (`crosshair_1`, `crosshair_2`:
`white`, the default, `cyan`, `yellow`, `pink`, `green` or `red`). The black
outline stays whatever the colour.

The mouse's pointer over a gun game is the same crosshair, without a number: in
the colour of the player the mouse aims for, and hidden with Crosshair off. In
the menus it is the usual pointer. These settings don't change the crosshairs
a game draws itself: with players set in Behind Enemy Lines, Gunblade NY or a
Model 3 gun game those are used, the settings say so, and the mouse has the system's crosshair,
as it always has in `rchase2`.

What steers is marked in the manifest, not guessed: `AnalogInput::steering`
is set on the wheel of `daytona`, `srallyc`, `indy500`, `stcc`, `overrev` and
`sgt24h`, the handlebar of `waverunr`, the handle of `desert`, the bank of
`manxtt` and `motoraid`, and the carving of `topskatr` (their variants follow
their parent). Aiming and flying axes (`rchase2`, `skytargt`, the other
`waverunr` axes, the ski axes, a bat) are bidirectional too but use the Stick
tuning. A steering input bound to a trigger (by remapping) uses the pedal
tuning, as any trigger does.

Past the dead zone the reading starts from none at its edge and rises to
full at the end of the travel, whatever the curve: `curve((a - dead) / (1 -
dead))` times the sensitivity. There is no step at the dead zone's edge (the
old reading jumped from none to the dead zone's size there, which flicked a
car that steers straight from the wheel's position, as `daytona` does). The
defaults: Steering an 8% dead zone, 100%, Fine; Stick a 15% dead zone, 100%,
Linear; Pedals none, 100%, Linear. Fine is `0.5u + 0.5u^3` on the travel
past the dead zone: half way along the travel it gives 0.31, where
Linear gives 0.5 and Gentle (`u^2`) 0.25. A stick used as d-pad directions
(`StickDirs`) still takes the dead zone as a threshold. Tuning follows the
per-game keys, as the picture's settings are, but is set for every game of
the same kind (Settings > Controls > Pad, **Steering feel** and **Triggers and
sticks**), and is kept with the settings as `steer_dead`, `steer_sens`, `steer_curve`,
`steer_smooth`, `stick_dead`, `stick_sens`, `stick_curve` and `pedal_dead`, `pedal_sens`,
`pedal_curve` (and `stick_aim` and the `crosshair` keys, above); a settings file without the `steer_` keys gets the steering
defaults. **Steering smoothing.** A pad stick wanders by a percent or two when held
still, and a game that points its wheels at the wheel's position every frame
(`daytona`) turns that into car twitch. The Steering feel page's row
**Smoothing** (Off, Light, Medium, Strong; Light by default; `steer_smooth`,
per game, with the system's as its default, like the rest), runs a One Euro filter (Casiez,
Roussel and Vogel, CHI 2012) on each steering stick past the tuning above: an
adaptive low-pass whose cutoff is `min_cutoff + beta * speed`, so a still stick
is smoothed hard and a fast move hardly at all. It runs once per emulated
frame with a fixed time step of one frame, so the same inputs give the same
output, and its state is dropped on starting a game, loading a state and
leaving the menu. It reads pad sticks only: keys and their ramps, scripted
`--input` (so the bench hashes) and the sticks of games that aim are not
touched. The page's "Game gets" meter is its output.

The levels come from a synthetic stick at 60 Hz (`steer::tests`,
`levels_on_a_synthetic_stick`): holding at 0.5 with uniform +-3% noise (the
spread 1.75% unfiltered), a flick from 0 to full in 4 frames (90% on the
third frame unfiltered) and a 5 s sweep. d-cutoff is 1 Hz throughout.

| Level  | min cutoff Hz | beta | jitter left (sd) | jitter cut | flick to 90% | added lag | sweep error (mean) |
| ------ | ------------- | ---- | ---------------- | ---------- | ------------ | --------- | ------------------ |
| Off    |               |      | 1.75%            |            | 3 frames     |           | 0.0%               |
| Light  | 1.5           | 2.0  | 0.54%            | 69%        | 4 frames     | 1 frame   | -1.0%              |
| Medium | 1.0           | 1.0  | 0.43%            | 75%        | 5 frames     | 2 frames  | -1.5%              |
| Strong | 0.5           | 0.5  | 0.29%            | 83%        | 6 frames     | 3 frames  | -2.4%              |

Light is chosen to cut the jitter by over half for at most a frame on a
flick; a lower min cutoff smooths more but trails a slow sweep further
(the sweep column), and a higher beta gives the lag back on a flick at the
price of letting more noise through when the stick moves. These are numbers
for a made-up signal: `--stick-log` below measures a real pad, and the
levels can be retuned from it.

**Steering feel.** Settings > Controls > Pad > **Steering feel** has the
choice at the top (the row on the Pad tab names the choice): **Direct**, **Smooth**, **Arcade** or
**Custom** (`steer_feel`, per game with the system's as its default, like the
rest; Smooth when the key is missing: the default from 0.20.0, chosen in a
playtest, so a settings file that never set it now reads as Smooth).
It shapes pad sticks only: a wheel, the keys and their ramps, and every other
analog input are not touched, and a scripted `--input`, a recording and the bench
hashes hold the game's final value, which the feel does not change.

- **Direct** is how steering read before 0.20.0: the rows below it (dead zone,
  sensitivity, curve, smoothing), nothing else.
- **Smooth** and **Arcade** fix the numbers (the rows are grey): a 5% dead
  zone, the Fine curve, Light smoothing, a **rate limit** and the **skip of the
  game's dead band**. The rate limit moves the steering toward where the stick
  points by at most 1/N of the full travel a frame, separately turning in (away
  from centre) and returning; a move smaller than a step goes straight through,
  so there is no lag added to a small correction, and across the centre the way
  back is spent first. Smooth takes 10 frames to full lock and 6 back to
  centre (170 ms and 100 ms, near the key ramp Daytona already uses); Arcade
  16 and 8, a wheel that has to be turned.
- **Custom** has the same rows as Direct (dead zone, sensitivity, curve,
  smoothing: the player's own, shared with Direct) plus **Turn in** and
  **Return** (frames to full lock and back, 0 for no limit; `steer_turn`,
  `steer_back`, defaults 10 and 6) and skips the game's dead band. Choosing it
  after Smooth or Arcade starts only the two rates from that preset's; the
  other rows are never rewritten by choosing a preset, so going back to Direct
  steers as it did.

The order, a frame at a time: dead zone and curve, the One Euro filter, the rate
limit, then the game input's skip. A game's own dead band is a manifest fact
(`AnalogInput::game_dead`): Daytona reads a wheel byte within 5 of the centre as
none (docs/games/daytona.md), so the first deflection the stick makes past the
player's dead zone is given as 6 steps from centre (steering 1 of 75) and full
lock stays full lock (`AnalogInput::value_past_dead`). Sega Rally's steering read
is untraced and has none, so there the skip does nothing; the rate limit does.
With a feel on, a stick let go into the dead zone is at rest once the filter's
tail is under 5%, so the tail does not show as a few steps of steering.

The live meters on that page show the stick as it is and what the **Game
gets** (past the filter, the rates and the skip) as the stick moves, so the
shaping is visible. A game with no steering input has no such page.

**A/B.** F6 (or **Select + B** on a pad) flips the game between its feel and
Direct, with a notice ("Steering: Smooth", "Steering: Direct"), to feel the
difference mid-game. It is a switch for the game being played: it does not
change the saved feel, and the next game, or the same one started again, starts
with the saved feel. With Direct saved there is nothing to flip to and the notice
says where to choose. The keys are listed on the Shortcuts tab.

Numbers from synthetic sticks at 60 Hz through Daytona's wheel, the game's
steering (past its own dead zone of 5, 75 at full lock) measured:
`make steer-feel` prints them (`steer::tests::feel_on_synthetic_sticks`): a flick
to full in 3 frames, held, and released in 3; a 1 Hz slalom at 80% of the stick;
10% nudges; 50% held with 3% noise; and a slow sweep for the dead band.

| Feel   | to 90% lock | to centre | overshoot | largest step | dead band | 10% nudge (lag) | slalom peak | slalom lag | hold jitter |
| ------ | ----------- | --------- | --------- | ------------ | --------- | --------------- | ----------- | ---------- | ----------- |
| Direct | 4 frames    | 3 frames  | 0%        | 52% of lock  | 21% stick | 0% (none)       | 60%         | 1 frame    | 0.61%       |
| Smooth | 9 frames    | 5 frames  | 0%        | 17% of lock  | 6.8%      | 4% (7 frames)   | 64%         | 1 frame    | 0.66%       |
| Arcade | 14 frames   | 7 frames  | 0%        | 13% of lock  | 6.8%      | 4% (7 frames)   | 64%         | 1 frame    | 0.66%       |

The dead band goes from 21% of the stick (Direct: our 8% and the Fine curve
stacked on the game's) to under 7%, and a 10% nudge, which Direct swallows, now
steers. The lag on that small nudge is the Light smoothing's (it trails a slow,
small move by several frames); the rate limit adds none, and Smoothing Off in
Custom removes it. The numbers are for a made-up signal and a playtest decides
the defaults; a Daytona playtest on a DualShock 4 chose Smooth as the default.

**Measuring a pad.** `make stick-log` (or `remodel-play --stick-log FILE`, with
`--game` for a game) writes one CSV line per game frame: `frame` and, while
a gamepad is used, for each of the four sticks (`lx`, `ly`, `rx`, `ry`), the
raw reading, the tuned one (the steering tuning on an axis that steers in
this game, else the stick one) and the smoothed one (empty on an axis that
doesn't steer). **Hold the stick still for 5 seconds, then steer**, then
quit. The summary printed at exit gives, per stick, the mean and standard
deviation of the raw reading while it is near rest (|raw| under 15%) and the
largest offset from zero seen there, and for a steering stick the rms of the
smoothed reading at those frames. A pad whose rest sd is under about 0.3%
doesn't need smoothing; 1% or more is shaky. Nothing is written while the menu
is open or for keys, and frames are counted from the game's start. Then the
two triggers' raw readings (`lt_raw`, `rt_raw`), all of the pad's fields
empty on a line with no pad. Each line ends with what the named devices
give the game (`steer_dev`, `gas_dev`, `brake_dev`: its steering,
accelerator and brake from a wheel or pedals, past their calibration and
the wheel tuning; `buttons_dev`: how many of its buttons a device holds;
empty where no device is bound, `sticklog::Devices`). A Model 3 set
(`--model3 SET`) writes the same log, a line a frame of its board model, with
the smoothed columns empty: its steering is smoothed on the board model's
thread (`m3::feel`), not where the pads are read. Its device columns are
what the session hands the board model.

**Checking a pad reaches the game.** `make pad-test` makes a virtual pad
(`tools/vpad.py`: a DualSense as Linux's driver lists it, on `/dev/uinput`),
plays `daytona` and `daytona2` unseen (`make hidden-play`'s way) with
`--stick-log`, and has the pad steer full left and right and press each
trigger: each game's log must show all four, or it fails. It caught the
Model 3 player reading the pads' buttons and not their sticks (its events
taken from gilrs straight, without the player's pump that keeps their
state). `PAD_GAMES="srallyc m3:srally2"` picks other games. It needs a
Hyprland desktop and write access to `/dev/uinput`, so it is not part of
`make check`.

**Checking a wheel reaches the game.** `make named-device-test` is the same for a
wheel: `tools/vpad.py --wheel` makes a virtual wheel with pedals (a
steering axis, two pedal axes and twelve buttons, `1209:0001`, the test id
of pid.codes; no gamepad's buttons, so the player takes it for a named
device), a fresh data folder gets its `devices.txt` and
`controls/kind-driving.txt` as its set-up would write them, and `daytona`
and `daytona2` are played unseen from that one folder. The wheel turns full
left and right, each pedal is pressed and a button held: each game's
`--stick-log` device columns must show all of it. One set-up driving both
boards' racers is the point. `WHEEL_GAMES="srallyc m3:srally2 m3:scud"`
picks others. Not tried with a real wheel.

Changes apply at once. What is for every game of a kind is kept in that
kind's file ([below](#wheels)); what is for one game in
`<data dir>/<set>/controls.txt` (`out/<set>/` in the source tree, else
`~/.local/share/remodel/<set>/`), beside its EEPROM and saves: only what
differs from the manifest, one line per changed input (`jumpfront =
KeyX pad:South`, `curving.axis = -RightStickX`, `slide+ =` for none;
`romset::bindings` describes the format). The file is removed when
everything is back to the defaults; a line that doesn't parse (an unknown
input, a bad or reserved key) is ignored. The browser build remaps through
the same code and keeps the same text in its settings. Scripted `--input`
ignores bindings: it names the cabinet's inputs, so runs, oracles and
state hashes don't change.

<a id="wheels"></a>
### Wheels, pedals and other devices

They are set up in **Settings > Controls**, on the first tab (its name goes
by the game: "Wheel and pedals", "Light guns", ...). **Set up** on a device's
card asks what it is, then measures it step by step; a device that is only
buttons goes to the rows, where you select a row and then press what should do
it. [Setting up a wheel](wheels.md) goes through it step by step, and says what
to do when a wheel is not recognised. Pedals with their own plug are a
device of their own: skip the pedals in the wheel's steps. Leaving in the
middle, or pulling the plug, keeps what was found. A wheel, pedals or stick is
part of your machine, so its first set-up is for every game of the same kind
wherever you start it, and the last screen says so. After that, a set-up from
Game settings is that game's alone. The same is kept in the files described
below. Model 3 sets are the same: a kind of cabinet is the same kind on
either board (Daytona USA 2, Scud Race, Sega Rally 2, Le Mans 24, Dirt
Devils and Emergency Call Ambulance are driving cabinets, Harley-Davidson a
handlebar one), so a wheel set up over `daytona` drives `daytona2` too, and
the other way round. The pause menu's Settings over a Model 3 set have the
Controls page, and its Game settings set up the set's own.

A controller is either a **gamepad** or a **named device**. A gamepad is one
with a real pad's layout: the controller library knows it (an SDL mapping),
or Windows itself offers it as a Gamepad, or on Linux the kernel gives it a
gamepad's own codes (the south button and both sticks). Anything else (a wheel, a pedal
set, a shifter, a handbrake) is a named device: it is read by the system's
own numbers for its axes and buttons, never as an imagined left stick or
trigger. It does nothing until something is bound to it (the player says so once
for each model [it knows](wheel-recognition.md), when a menu is open and not over a running game; the Esc
menu's Settings row and the launcher count the devices that wait), never moves the
menus, takes no seat, and plays for the player whose input it is bound to
(in link play, for this machine's first seat). It adds to the keys and the pad and does not replace them: of
a wheel and a stick, the one turned further steers.

- A device taken for the wrong kind can be set right, for its model, with
  `class = pad` or `class = device` in `devices.txt`.
- Some wheels are offered by Windows as a Gamepad. They are then read as
  one until they are set up as a wheel, and buttons a gamepad does not have can't be seen, whichever class
  is set.
- A mouse, keyboard or hub that shows up as a controller can be silenced
  with `ignored = yes` under its model in `devices.txt`. The player writes
  `seen = early` there once it has told you of a device (`yes` once a page
  to set it up on has shown it).
- An axis is listed once it has moved: until then its value is not known,
  and it counts as at rest.
- A pedal that has no line in `devices.txt` gives nothing, since nothing
  says at which end it rests. Binding one asks for it to be pressed and let
  go; it rests where it then lies. Take your feet off the pedals first.
  If the pedal was at its other end when the device was plugged in, it is
  asked for once more. A step of the set-up ends with the pedal let go: where
  it is then is its rest.
- A wheel or pedal axis that steers, accelerates or brakes can't be a button
  as well, and binding never replaces what a calibration measured.
- A wheel base that shows up as two devices with the same USB id looks like
  two of one model (`#2`), and the two share one section of `devices.txt`;
  the player then [asks which is which](#which-is-which) the first time.
  No such device has been seen here; `--joy-dump` notes devices that share
  an id.
- A wheel that worked as a "gamepad" before 0.23, without a layout of its
  own, is now a named device and has to be bound.

**`<data>/devices.txt`** holds what is known of each model, for every game
(this device and its numbers are made up; `--joy-dump` shows yours):

```text
os = windows

[1209:0001]
name = Example Wheel
rotation = 540
a0 = steer min=-1.000 max=1.000 centre=0.000 noise=0.0040
a2 = pedal rest=-1.000 full=0.960 noise=0.0060
```

`rotation` is the degrees the wheel turns from lock to lock, as the quarter
turn of the set-up measured it (then `rotation_measured = yes` follows), or as you write it
here, which steers but does not allow wheel force. With it, `steer_lock` degrees of the wheel
are the game's full lock; without it the wheel's whole turn is. `rest` and
`full` can be either way round, so a pedal that rests at `+1` is no
different from one that rests at `-1`; two pedals that share one axis are a
`shared` line. An axis bound but not calibrated is marked `provisional`.
(For a `pedal` or `lever` the line alone says which way it goes: `-a2`,
`a2+` and `a2-` read as `a2`.)

**`<data>/controls/kind-driving.txt`** binds by what an input is for, so a
wheel set up once drives every driving game:

```text
os = windows
steer.axis = joy:1209:0001/a0
gas.axis = joy:1209:0001/a2
shiftup = joy:1209:0001/b5
gear1 = joy:1209:0001/b12
```

Each kind of cabinet has such a file, for every game of that kind, with the
names that mean the same in all of them:

| File | Names |
|---|---|
| `kind-driving.txt` | `steer`, `gas`, `brake`, `shiftup`, `shiftdown`, `gear1` to `gear4`, `neutral`, `nextview`, `view1` to `view4` (a Model 3 racer's Gear up and Gear down are `shiftup` and `shiftdown`; its accelerator `gas`) |
| `kind-handlebar.txt` | `steer`, `gas`, `brake`, `shiftup`, `shiftdown`, `view1` |
| `kind-stick-and-buttons.txt` | `up`, `down`, `left`, `right`, `button1` to `button3`; the same with `p2.` before them for player 2 |
| `kind-twin-stick.txt` | `left.up`, `left.down`, `left.left`, `left.right`, `left.button1`, `left.button2`; the same with `right.` |
| `kind-flight-stick.txt` | `stickx`, `sticky`, `action1`, `action2`, `view1` |
| `kind-gun.txt` | `trigger`, `p2.trigger` (not the aim) |
| `kind-ride-on.txt` | none of its own: each of these games is ridden its own way |

All of them have `coin`, `start`, `service` and `test`, and those for two
players `p2.coin` and `p2.start`. Both boards' games read these files: a
Model 3 title's kind is its cabinet's, and its controls name the same
roles (`romset::games::model3_controls`).

On a Model 3 racer a named device plays as on a Model 2 one: the wheel and
pedals are where they are (past their calibration and the wheel tuning,
not the steering feel, which is a stick's), and of a wheel and a stick the
one turned further steers. Its accelerator and brake are analogs on the
triggers, as `daytona`'s gas and brake (they were buttons before 0.30: a
line for one in a set's own `controls.txt` still binds what presses it in,
and is written back as `accelerator+`). `daytona2`, `scud` and `srally2`
have Gear 1 to Gear 4 and Neutral as well as Gear up and Gear down, for an
H shifter: a gear's button (or Q, W, E, R and X on the keyboard) puts
the lever there, and with "Gear lever" set
to a real gate letting go of it is neutral, as on Model 2. The `eca` sets
have Gear 1 to Gear 4 and Neutral beside their own Gear up and Gear down
(since 2026-12-31), for the test menu's GEAR LEVER 4-SPEED: its shift
buttons stay buttons, as UP/DOWN reads them. None has a key or pad button
by default. `steer`, `gas`, `brake`, `stickx` and
`sticky` are written with `.axis`, or with `-` and `+` for what holds them at
an end. What only one game has is bound in that game's own `controls.txt`.

`button1` to `button3` are the game's switches in the order of its input
port, which is not always the order on the panel. That order is not recorded
for any of these games:

| Game | `button1` | `button2` | `button3` | Panel order |
|---|---|---|---|---|
| `doa` | hold | punch | kick | not recorded |
| `dynabb97` | switch 1 | switch 2 | | not recorded |
| `dynamcop` | punch | kick | jump | not recorded |
| `fvipers` | punch | kick | guard | not recorded |
| `lastbrnx` | punch | kick | guard | not recorded |
| `pltkids` | shot | bomb | | not recorded |
| `schamp` | punch | kick | barrier | not recorded |
| `vf2` | punch | kick | guard | not recorded |
| `vstriker` | short pass | shoot | long pass | not recorded |
| `zerogun` | shot | bomb | | not recorded |

A line in one game's `controls.txt` changes it for that game. Keys and pad
buttons are written as in a game's `controls.txt`. For each input, and for
the keyboard, the pad and named devices apart, a game's own line comes
first, then this file, then the game's defaults; `key:none`, `pad:none` and
`joy:none` bind nothing on purpose. (A line of keys and pad buttons in a
game's own `controls.txt` still decides both together, as before; telling
them apart there comes later.)

A device is `joy:VENDOR:PRODUCT`, with `#2` for a second one of the same
model ([which is which](#which-is-which)). After the slash:
`a0` an axis, `-a0` the same inverted, `a1+` and `a1-` the halves of an axis
two pedals share, `b8` a button, `h0u`, `h0d`, `h0l`, `h0r` a hat. The
numbers are the system's, so they differ between Windows, Linux and macOS:
`os = ` says whose the lines after it are. These files, and a game's own
`controls.txt`, can hold a section for each system; the player uses and
changes its own and keeps the others as they are. Lines for devices with no
`os = ` above them are kept and not used.

These files are read when the player starts, so a change made by hand needs a
restart. If one was changed while the player ran, what the player then saves
goes on top of that change. A save writes the player's own section anew:
comments, and lines it can't read, are dropped from it. An older version of
the player that saves a game's `controls.txt` drops that game's lines for
named devices; it does not touch the others.

#### Two arcade sticks

Two arcade sticks that each show up as a gamepad, one for each lever of
Virtual-On, are set up in the menu: Settings > Controls, **Twin sticks**,
**Set up two sticks** (greyed until two gamepads are connected). Push the
left stick up, then press its trigger (Left shot) and its top button (Left
dash); then the same on the right. The other directions come from the same
lever, whether the stick sends a d-pad or an analog stick. The left stick's
Back and Start become Coin and Start, beside whatever another device has bound
there (change them in their rows). What you skip on a stick you answer for is
left unbound. While it
asks, gamepads answer and don't move the page: the keyboard or mouse works
the buttons, and holding B stops. Nothing is written until the right stick
has been asked.

Afterwards both sticks are cards on the page and each input shows its
binding. **Swap the two** is under Devices there. **Reset twin stick
bindings** (in Settings) makes them ordinary gamepads again, and unbinds any
other device bound by name for twin stick games. The first set-up of two
sticks is for every twin stick game; a later one from a game's own settings is
that game's alone. Which of two sticks of one model is which [is
remembered](#which-is-which). Nobody here has tried this with real arcade sticks: it is
tested with simulated gamepads.

#### One particular gamepad

A gamepad can be bound by hand too, by the names of its buttons and axes.
The menu above writes this into
`<data>/controls/kind-twin-stick.txt` for two sticks that show up as Xbox 360
controllers:

```text
os = windows
left.up = joy:045e:028e/DPadUp
left.down = joy:045e:028e/DPadDown
left.left = joy:045e:028e/DPadLeft
left.right = joy:045e:028e/DPadRight
left.button1 = joy:045e:028e/South
left.button2 = joy:045e:028e/East
right.up = joy:045e:028e#2/DPadUp
right.down = joy:045e:028e#2/DPadDown
right.left = joy:045e:028e#2/DPadLeft
right.right = joy:045e:028e#2/DPadRight
right.button1 = joy:045e:028e#2/South
right.button2 = joy:045e:028e#2/East
coin = joy:045e:028e/Select
start = joy:045e:028e/Start
```

or, for this game alone and by its own names, in `<data>/von/controls.txt`:

```text
os = windows
lup = joy:045e:028e/DPadUp
ldown = joy:045e:028e/DPadDown
lleft = joy:045e:028e/DPadLeft
lright = joy:045e:028e/DPadRight
lshot = joy:045e:028e/South
ldash = joy:045e:028e/East
rup = joy:045e:028e#2/DPadUp
rdown = joy:045e:028e#2/DPadDown
rleft = joy:045e:028e#2/DPadLeft
rright = joy:045e:028e#2/DPadRight
rshot = joy:045e:028e#2/South
rdash = joy:045e:028e#2/East
coin1 = joy:045e:028e/Select
start = joy:045e:028e/Start
```

If the two sticks have different USB ids (Windows may give them different
ones; `--joy-dump` shows each), write each with its own id and no `#2`: they
are never mixed up then, and nothing is asked. `#2` is for two with the same
id. The names are those of `pad:` lines (`South`, `LeftShoulder`,
`DPadUp`, `LeftStickUp`...) and of the axes (`LeftStickX`, `-LeftStickY`,
`RightTrigger`, `Triggers`). It stays a gamepad, with these differences in a
game whose bindings name it:

- It does there only what names it. Its ordinary layout is off, coin and
  start with it: bind those by name as well, or use the keyboard. In a gun
  game its sticks then do not aim either, and no name brings that back.
- It joins on the Players screen as any controller does, and then plays that
  player, whichever player its binding names. With nobody set it plays the
  player its binding names.
- It still works the menus, and Start and Select together open them.
- Its sticks and triggers follow the pads' own tuning, but steering with it
  has no smoothing and no turn rate, and does not skip a game's dead zone.
- With nobody set, rumble goes to the controller chosen on the Players screen,
  else to the ordinary pad last used, else to one bound by name: the pad that
  steers by name may not be the one that rumbles. With players set it goes to
  player 1's.
- Steam Input adds a virtual pad that may have the same id as a real Xbox 360
  pad. If it has, the question below may come (unconfirmed: not
  tried here).

#### Which is which

Two devices of one model look alike to a game. So a game that binds them
differently (or binds one and not the other) asks the first time: press a
button on the one it names ("Left stick", "Player 1"). Until then neither
gives that game anything, and the press that answers is not the game's.

The answer is kept (`units` in `devices.txt`) and nothing is asked at the next
start, nor after a replug:

- Each is known by where it is plugged in: its USB port, or the id Windows or a
  Bluetooth pad gives. They may connect in any order.
- One in another port is the one that is left, once the others are known.
- If all were moved, they are taken in the order they connected last time, and
  the game says so once. Wrong way round? **Swap the two** (below).
- If the system tells no place, or says the same of both, they are taken in
  last time's order too, with nothing said. Of two such that were both
  unplugged in a game it asks again.
- It also asks when more or fewer of them are connected than last time and
  their places do not say which they are.

*Tested with simulated controllers only.* Whether Windows gives a real stick
the same id at every start is unconfirmed; the order is there for when it does
not.

- A pad's triggers answer too. Start and Select do not: they open the menu.
- A pedal set with no buttons answers by a calibrated pedal pressed; letting
  one go does not.
- A button that only the other one has bound is no answer, since it may be a
  wrong button on the right one: press another.
- The answer holds for every game.
- Nothing is asked while the menu is open, right after you bind them (it is
  known then), or where each has buttons and axes of its own, as one wheel
  that shows as two devices. Two like that which came the other way round do
  nothing: use the Swap row below.
- For the two sticks of a twin stick game the question reads "Which stick is
  which?".
- **Swap the two**, under Devices on the Controls page (Esc menu > Settings >
  Controls), exchanges them at any time.
  The row is there while the game has different uses for two of one model.
  With three or more, **Which is which** beside it has the game ask again.

**Tuning** (settings keys, for all games, all driving games or one):
`wheel_dead` (percent, 0) and `wheel_curve` (`linear`) are a wheel's own dead
zone and curve; a pad stick's steering feel and smoothing do not touch it.
`steer_lock` (90 to 1080 degrees, 270) is above. Pedals use `pedal_dead`,
`pedal_sens` and `pedal_curve`, as triggers do. `gear_lever = gate` is for a
real H shifter: no gear held is neutral. `latch`, the default, keeps the
last gear pressed. The last two can't be set for a board, only for a kind
of cabinet, a game or everything.

## Bezels

A bezel is artwork round the game's picture: a built-in frame, the built-in side panels beside
a 4:3 picture, a frame of your own (a PNG or WebP with a see-through window,
drawn at any picture shape), the game's own picture carried outwards as
light (Edge glow), lighting from the picture, and lamps and streaks that
follow the game's speed and cabinet lamps. Settings > Picture has their rows:
Screen shape, and under Frame the frame, its lighting, the edge glow, frame fit and side fill.
Screen shape is the one row that sets a shape (the same key as Settings, Picture's shape row) and the frame
follows it. Its row's line says when what is drawn differs (a frame with no extend spans stays 4:3,
a frame drawn smaller on a 16:9 display, a stored As made, a frame at its widening limit); Settings, Picture adds
that sentence to the row's help. Frames for Top Skater, Rail Chase 2, Virtua Fighter 2, driving cabinets and
light-gun games are built in and drawn by default, with a smaller picture inside them; Frame Off gives the
full-window picture.
Launcher covers are separate artwork. It is all drawn by one pass over the
window and never reaches the emulated machine: state hashes are the same
with it on or off.

- [Bezels guide](bezels.md): turn it on, make a first frame, light it from
  the game, covers, and why a frame is not showing.
- [Bezels reference](bezels-reference.md): the file lookup order, the text
  file's keys, picture shapes and ultra-wide displays, lighting, signals and
  binds, flash limits, costs and file limits.

## Files

Run from the reModel source tree (an `out/` directory in the current
directory), the player keeps its files in `out/`; anywhere else in the
platform's data folder: `$XDG_DATA_HOME/remodel` (normally
`~/.local/share/remodel`) on Linux, `~/Library/Application Support/remodel`
on macOS, `%APPDATA%\remodel` on Windows:

<a id="portable-mode"></a>
**Portable mode.** An empty file named `portable.txt` next to the player
makes the data folder a `data/` folder beside it, made on first use, so
the whole install can be copied or run from a USB stick. "Next to the
player" is: beside `remodel-play.exe` (Windows zip) or `remodel-play`
(Linux archive), resolved through symlinks; beside the `.AppImage` file
(the `APPIMAGE` variable; the executable itself sits in a read-only
mount); beside `reModel.app` on macOS (not inside the bundle). The photos
(`<data>/photos/<set>/`), caches (`<data>/cache`, ROM hashes included) and
the default ROM folder (`<data>/roms`) go in it too, as the files below.
The order is: `RECOMPLAUNCHER_DATA`, then `portable.txt`, then `out/` in
the current directory (source tree), then the platform's folder. If
`data/` can't be made or written (a read-only disk), the player says so
with a warning on the terminal, and uses the next in that order
instead. The startup line (`data PATH (REASON)`, also in `play.log`)
shows what was chosen, and says `PORTABLE MODE FAILED` and why then.
The release zips don't ship a `portable.txt`: the default stays the
platform folder. Only the graphics driver's own shader cache is written
elsewhere (by the driver).

Started by RecompLauncher (`RECOMPLAUNCHER_DATA` set, not empty), the
player keeps everything it writes in that folder instead, whether or not
the current directory has an `out/`: the files below, the log, the photos
(`<data>/photos/<set>/`, whatever `photos_root` says; `--photo-dir` still
wins), the texture packs (`<data>/<set>/texpack/`; `packs_root` is ignored),
and what can be made again in `<data>/cache` (`cache/jit/<set>/hot.txt`, the
hot-block list; `cache/rom-sha1.tsv`, the ROM hash cache, and
`cache/rom-sha1.tsv.index`, the ROM folder's index, unless
`REMODEL_ROM_CACHE` says otherwise). With no ROM folder chosen it looks in
`<data>/roms`. Without the variable nothing changes. The player has no
update check, so there is nothing for `RECOMPLAUNCHER=1` to turn off.
Only the graphics driver's own shader cache is written elsewhere (by the
driver, under the user's cache folder).

- `play-settings.txt`: the settings, as `key = value` lines: the ROM
  folder, the texture packs and photos folders (`packs_root`, `photos_root`,
  when chosen in Settings, System), the games played (most recent first),
  fullscreen, the version chosen of each title
  (`version.<title> = <set>`), `show_hacks`, and the system's game settings
  (the defaults for all games). An old `scope` line is ignored. Three lines
  are the player's bookkeeping: `written_by`, the version that last wrote the
  file; `created_by`, the one that made it (`recomplauncher` where
  RecompLauncher did, before the first run; a file without the line is from an
  older version); and `first_look` (`done` once the [first look](#first-look)
  has been shown, `told` after a direct start's notice). The log's first line
  and a report's `system.txt` give the two versions.
- `<set>/settings.txt`: the game's own settings, only where they differ
  from those for all games (and from the scope files below).
- `scopes/board-<family>.txt`, `scopes/board-<revision>.txt` and
  `scopes/kind-<cabinet>.txt`: settings for every game on a family of
  boards (`board-model2`, `board-model3`), on one revision
  (`board-model2-original`, `board-model2a`, `board-model2b`,
  `board-model2c`; a Model 3 set has no revision scope yet: the board
  model tells a first board's program from a later board's, but each is
  more than one revision) or with one kind of
  cabinet (`kind-driving`, `-handlebar`, `-ride-on`, `-gun`, `-twin-stick`,
  `-stick-and-buttons`, `-flight-stick`, `-special`). They are the same
  `key = value` lines as a game's file, with only the keys set there. Controls writes the
  cabinet kind's file; they can be written by hand too. A data folder without a `scopes` folder (every folder
  made so far) plays as before, and a player of an earlier version ignores
  the folder.

  How a value is found: for each game setting, the most specific scope that
  sets it wins. From widest to most specific: the built-in value, the
  defaults for all games (`play-settings.txt`), the board family, the board
  revision, the cabinet kind, the game's own file, the command line. (A
  variant with no file of its own reads its parent's, as before.) A
  Model 3 set (its own file under `model3/SET`) goes through the same
  chain: its cabinet kind (a title's versions take the title's, in
  `romset::games::model3`), then `board-model3`; so `kind-driving.txt`
  reaches `scud` as it reaches `daytona`. A scope
  file's player-wide keys (the ROM folder, fullscreen, the chosen versions
  and the like) are ignored, as is any key that is not a game setting, with
  a warning. A scope file is read once per run, when a game first needs it
  (rumble's, at start-up), so an edit takes a restart. What a game page's rows show as "the defaults" (and the
  "equal to the inherited value is not stored" rule) are the values from
  the widest scopes up to the cabinet kind.

  The player changes only the lines of what changed since it read a file,
  so comments, keys it does not know and other lines written by hand stay
  as they are (an older version writes `play-settings.txt` and a game's file
  anew). A value changed by hand while the player runs is kept, and used
  from the next start, unless the player changes the same setting. A file
  that can't be read (not UTF-8, say) is not written over.

  A game setting whose value doesn't parse, in any of these files, is
  ignored with a warning on the terminal (the setting falls back to the
  next layer down, or its default).

  Starting a game (a Model 3 set's too, as `model3/SET`) prints a
  `settings` line on the terminal: every game
  setting that isn't the built-in default, with where it came from (all
  games, a scope's name such as `kind-driving` or `board-model2a`, this
  game, the command line), and the files read (the scope files only if
  they exist); a report's `settings.txt` marks each value's origin the
  same way. Changing one in the launcher or menu prints what changed and
  where it was saved:

  ```
  settings      srallyc: temporal taa (this game), aa 8 (all games); the rest default; files out/play-settings.txt, out/srallyc/settings.txt
  settings      srallyc: temporal taa -> off (saved for this game)
  ```
- `play.log`: this session's log, everything the player printed on the
  terminal (it goes to both, on Windows too, whether or not there is a
  console), so a run started without a terminal, or by a front end that
  keeps only part of the output, can still be reported; the session
  before is kept as `play.prev.log`. A panic is written there with its
  backtrace. It starts with a `reModel` line (version, OS, CPU, JIT
  workers, whether the build has recompiled code, the data folder), then
  `gpu` and `gpu driver` (the adapter, the graphics API (Vulkan, Direct3D
  12 or Metal), the driver, the present mode), `display` (monitor, refresh
  rate, scale, window) and `audio` (the output device, its rate, channels
  and buffer). Then, as they happen: each game's `game` and `settings`
  lines, `save` and `load` (the file, the frame, whether it worked), every
  `notice` the screen shows, `pacing` (synced to the display, or paced by
  the clock, and the frame costs that decided it), `underrun` (the audio
  ran dry: frame, queue; once a second at most), `controller` connects and
  disconnects, and the `--perf-log` lines if on. A session that ends
  normally ends with `exit` and why (window closed, quit, stop signal,
  `--seconds`) and how long it ran; **a log without an `exit` line is a
  crash or a kill**.

  A watchdog thread looks at the threads that matter twice a second: the
  main thread (window, input, emulation, the launcher's drawing), the draw
  thread, the audio callback, the sound boards' thread, and the two that
  copy the player's output on to where it was going; a Model 3 set's
  board model and its lister (each picture's draw list) run on threads of
  their own and are watched too (`board`, `lister`), its sound boards'
  thread and its audio stream as a Model 2 game's are, and its drawing on
  the main thread is in stages of its own ("model 3: surface acquire", "model
  3: present"). A thread of a set that has closed is idle ("thread ended"),
  never a hang, and one that has never run is left out of the line. Each says what it is
  doing (a stage: "emulate", "waiting for the draw thread", "surface
  acquire", "gamepad poll", "present", "save state", and so on) as it goes,
  at no measurable cost. One that is meant to be working and says nothing for 3 s
  gets a line (a thread waiting for work by design, such as the draw thread
  with nothing to draw or the event loop of a window nobody is looking at,
  never does):

  ```
  hang          main has not moved for 3.1 s, in "waiting for the draw thread"; others: draw "surface acquire" 3.1 s ago, audio "waiting for the next audio callback" 0.0 s ago, sound idle ("waiting for a command"), stdout idle ("waiting for output"), stderr idle ("waiting for output")
  hang over     main moved again after 5.1 s (it was in "waiting for the draw thread")
  ```

  The line repeats every 5 s while it lasts, and `hang over` says when the
  thread moved again. The copy of the output to the terminal or front end
  that started the player runs on a thread of its own behind a queue (2 MB):
  if that stops reading, the copy falls behind and then loses lines (a `log`
  line in the file says when), but the player never waits for it and
  `play.log` keeps everything; the `stdout` and `stderr` threads then show
  "writing to the terminal or front end the player was started with". Before
  0.18.0 a front end that stopped reading stopped the player at its next
  print once the pipe was full, one possible cause of issue #9. On Windows the first hang of a session also writes
  `hang.dmp` beside the log (a minidump: every thread's stack and the module
  list, no game data beyond what is on those stacks; replaced by the next
  session's; it is written by `MiniDumpWriteDump`, and has not been measured
  yet, expect a few MB at most), and says so in the log. To see the
  watchdog work, `REMODEL_TEST_HANG=main:5` (or `draw:5`, `audio:5`, `sound:5`,
  and a Model 3 set's `board:5` or `lister:5`) makes that thread sleep 5 s
  once, at its first chance (`main`: a few seconds into a game).
- `reports/report-GAME-YYYYMMDD-HHMMSS.zip`: what Help > Report a problem saved (above, ["Reporting a problem"](#reporting-a-problem)); never deleted by the player.
- `play-times.txt`: for each set (so for each version) when it was last
  running and for how many seconds in all: `set last-played seconds`, the
  first in seconds since 1970. Only your own play counts, while the game runs:
  not the pause menu, the launcher, its previews or a replay. Written when a
  game starts, every 30 seconds of play, and on leaving it, so a crash loses
  little. It stays on this computer: nothing sends it and a problem report
  does not include it. A file that cannot be read is renamed
  `play-times.txt.bad` and a new one begun. Factory settings drops the game's
  line.
- `devices.txt` and `controls/kind-<kind>.txt`: wheels, pedals and other
  devices, and what they do in every game of a kind of cabinet
  ([above](#wheels))
- `<set>/controls.txt`: the game's remapped controls, only what differs
  from its manifest (above, "Remapping").
- `model3/<set>/settings.txt` and `model3/<set>/controls.txt`: the same
  for a Model 3 set, from its Esc menu ("The Model 3 player's
  menu") or the launcher's Game settings; its kept file is where `--kept`
  puts it (`model3/<set>/<set>.kept`, as the launcher and `make m3-play`
  keep it since 2026-12-20, and `remodel-play --model3 <set>` with no
  `--kept` or `--eeprom` since 2026-12-26: before, it kept none, and a
  new linked racer was never set to stand alone that way; an older player's `model3/<set>.kept` is moved
  there the first time the set is played, never over one already there,
  and used where it is if it can't be moved), and its save states in
  `model3/<set>/saves/` (`--home`), with the
  Model 2 player's names: `quick.save`, `slot1.save` ..., `resume.save`,
  each with its thumbnail (`.png`) beside it (`resume.png`: the last
  picture of its last session), and `model3/<set>/preview.save`, the
  launcher's preview state. (A `still.png` an older reModel kept there is
  no longer read: the launcher plays the set's preview instead. A
  quick save an older Model 3 player kept as `model3/<set>.save` is moved
  there the first time.) The kept file (the cabinet's
  settings, rankings and clock) loads in every later reModel; one that
  does not read is moved aside to `<set>.kept.unread`, not written over.
  A state loads only into a reModel of the same machine format, with
  a message otherwise (docs/hw/model3.md, "What a cabinet keeps" and
  "Save states").
- **Which files load in a later reModel.** A game's `settings.txt` and
  `controls.txt` (Model 2's and Model 3's) are `key = value` lines, and
  their first line names the set, the format (1) and the reModel that
  wrote them. Every later reModel reads every earlier one: a key never
  takes another meaning (an old form is read as it was), one it does not
  know is passed over, and bytes that are not UTF-8 lose only their own
  line. They are written beside the file first and renamed over it, so a
  crash never leaves half a file (`saves::write_whole`, as every file the
  player keeps on either board: states, thumbnails, EEPROMs, kept files). Golden copies in `crates/play/golden/`
  (Model 3's settings, and `vf3a`'s and `srally2`'s remaps) must still read
  as they did. Save states are the exception: they load only into the
  format they were saved in.
- `bezels/`: your own bezel frames, `<set>.png`, `kind-driving.webp`,
  `default.png` and so on, each with an optional `.txt` sidecar, and the
  wing, marquee and light mask pictures a sidecar names ([bezels reference](bezels-reference.md)).
- `covers/`: your own launcher covers, `<set>.png|webp|jpg|jpeg` ([covers](bezels-reference.md#covers)).
- `cabinets/`: cabinet drawings for Showcase, `<set or kind>.cab.json` (above, "Showcase").
- `<set>/eeprom.bin`: the game's EEPROM (settings, records), written on quit or on switching games.
- `<set>/io-settings.bin` (`daytona`, `desert`: the 128-byte settings record on the I/O board) and `<set>/sram.bin` (every game: the 16 KB backup SRAM, with the high scores and best times of the games that keep them there, and for `vcop`, `vcop2`, `vf2`, `fvipers`, `schamp`, `vstriker`, `von`, `sgt24h` their settings): what those games keep outside the EEPROM, written at the same times and only if the game changed them, read at power-on (above, "Operator (test) menu"). Delete them with `eeprom.bin` to start from the defaults, or use **Factory settings** (Game settings, Cabinet), which does so and restarts the game.
- `<set>/saves/quick.save`, `slot1.save` ...: save states, zlib-compressed,
  about 1.2 MB each. They only load into the same program ROMs, and carry
  a format number and the reModel version that wrote them (docs/usage.md,
  "Versions and releases"): a state from a newer format is refused with a
  message in the menu.
  `resume.save` is the one Continue loads. (A Model 3 set's are in
  `model3/<set>/saves/`, its own format: above.)
- `<set>/saves/quick.png`, `slot1.png` ...: the slot's thumbnail, beside its
  state: 224x168 (4:3), drawn from the machine as the state is saved (the
  game's own frame, without bezel or menu, anti-aliased by multisampling
  where temporal anti-aliasing is on), encoded on its own thread so a save
  doesn't wait for it. It is made only by the player, never read by the
  emulator: the state file and its hash are the same with or without it,
  and a state without one (saved by an older reModel, or a frame that
  couldn't be drawn) shows "No preview". The slots page reads them when it
  opens. Delete freely.
- `<set>/preview-native.save` (`-chip` with the chip geometrizer;
  `model3/<set>/preview.save` for a Model 3 set): the launcher's attract
  mode preview state.
- `<set>/texpack/`: the game's texture pack, if you make one (PNGs named
  as a dump's).
- `<set>/jit/hot.txt` (on the JITs, the default; outside a source tree in the
  cache folder instead, `~/.cache/remodel/jit/<set>/hot.txt`): the JITs'
  hot-block list, the addresses of the blocks they translated (no game
  code), handed to the translation workers at the next boot so the game
  runs translated from its first seconds. Written on leaving the game and
  every 30 s; safe to delete. `--jit-warm` makes one for a game that
  has none from a quiet coin-start run in the background (no window or
  sound), for the game's next boot; `make jit-warm GAME=<set>` does the
  same from the command line (docs/jit.md, "Hot-block list" and
  "Pre-flight"). The JIT never makes the game wait: blocks are
  translated on background threads and interpreted until ready. A
  Model 3 set keeps the PowerPC JIT's the same way, under the set's
  name (written on leaving it and every 30 s; `--jit-warm` is the
  i960's only), so a scene's new code is translated before the game
  first reaches it from the second session on.
- Photo mode's photos aren't here: they go to `reModel/<set>/` in your
  pictures folder (`docs/photo-mode.md`; `--photo-dir` puts them
  elsewhere).

## RecompLauncher

[RecompLauncher](https://recomplauncher.com) installs the player from its
GitHub releases and starts it. `recomplauncher.json` at the repo root says
how (the format is in the launcher's `DEVELOPERS.md`); every release carries
it ("A copy to hand out").

- One input, the player's ROM folder, passed as `--rom FOLDER`; the player
  finds sets in it by name and by SHA-1. Nothing is checked on the
  launcher's side, and there are no `dumps`: arcade sets aren't in Redump or
  No-Intro.
- One tile for each title in `romset`, Model 2 and Model 3 (the experimental ones
  left out; the launcher takes up to 512 in a release), starting
  `remodel-play --rom FOLDER --game ID`; a title's versions stay inside its
  tile (the player's version chooser picks the set). A title whose own set
  isn't in the folder but a version of it is starts that version (the one
  chosen, else the first).
- `{data}` is `RECOMPLAUNCHER_DATA` (see "Files"). Each set's saves, EEPROM,
  settings and controls are what the launcher backs up; `play-settings.txt`
  is its settings file, and `photos/` and the log are its folders. It shows
  four settings: Window (`fullscreen`), Picture (`shader`), Bezel (`bezel`)
  and Screen shape (`wide`). A file it creates holds `created_by =
  recomplauncher`, so the player takes it for a new install. Every tile says it
  opens the game itself: a tile's start asks nothing ([First
  look](#first-look)).
- The player has no update check and writes nothing outside `{data}` under
  the launcher, so `RECOMPLAUNCHER=1` changes nothing.
- The `games` list comes from the code: `make launcher-json` rewrites it
  (with each game's saves), and `make test` fails while it is stale.
  `make launcher-check` validates the file against the launcher's schema
  (`pip install jsonschema`). The launcher takes at most 32 games in a
  release; there are 31 titles (34 games count the three clones with
  sets of their own, which have no tile of their own).
- A launcher that rewrites `play-settings.txt` as an INI file is read the
  same: `[section]` headers and `;` or `#` comments are skipped, spaces
  around `=` are optional, CRLF line ends and a byte order mark are fine,
  a value may be in single or double quotes, `True` is `true`, a key given
  twice takes its last line, and `fullscreen` is on for `true`, `1`, `yes`
  or `on`. When a setting changes the player writes only that line: sections,
  comments and other keys stay, and a new key goes after the last one the
  player knows, or before the first section. The file may be a link, which
  stays one; one that is read-only is not changed, and the player says so.

## Settings stress

A user reported that the player "can lock up when changing settings"
(2026-12), with nothing more to go on. `--stress-settings SEED[:MS]` and
`make settings-stress` are the hunt for it: every MS milliseconds (default
250), from 4 s into a run, the player makes one change the way the menu
would, from SEED so a run that hung can be repeated: one to three picture
and pacing settings at once (wide, bezel, the frame pick, Bezel fit, Side fill, Edge glow, lighting, HUD placement, exact, smooth
motion, run-ahead 0 to 3, anti-aliasing, render resolution, temporal, stipple, depth buffer,
shading, crease, finer levels, brightness balance, texture pack and
filtering, materials, bloom, CRT, look, the mix), a whole picture style,
the surface and views at a size (from 1x1 to 3440x1440), fullscreen on or
off, or the Esc menu open or closed. Each change is a `stress N at S s:`
line in the log, beside the `settings` line the menu would write; the
changes (and fullscreen toggles) are kept in memory only, so nothing a stress
run does is written to a settings file, yours or the run's.
`tools/settings-stress.sh` runs each of `GAMES` (default srallyc daytona
topskatr vf2 vcop2 lastbrnx) with each of `SEEDS` for `SECS` seconds in a
clean profile, and calls a run that makes no change for `STALL` seconds
(20) a hang: it keeps the log and every thread's stack in `STRESS_OUT`
(default `out/scratch/settings-stress`), then stops the run. Windows open
briefly (and fullscreen on and off): it is not for a machine in use.
`GAMES=launcher` runs the game list instead, moved along by `--nav`, so
the previews draw with each change; `SOUND=1` keeps the sound on.

*Memory over a long run (2026-12-23, Linux, NVIDIA, 1920x1080 off screen):* no leak
found. Three 45-minute runs of vcop2, sampled every 5 s: private memory rises for
the first 8 to 15 minutes, as each setting is first used, then stays level.

| Run | Changes | at 8 min | at 25 min | at 43 min |
|---|---|---|---|---|
| 250 ms apart | 10,190 | 582 MiB | 586 MiB | 586 MiB |
| 60 ms apart | 38,212 | 590 MiB | 596 MiB | 595 MiB |
| 60 ms apart, `MALLOC_ARENA_MAX=1` | 38,216 | 531 MiB | 535 MiB | 534 MiB |

Nearly four times the changes end 9 MiB higher, so the growth does not follow the
changes. GPU memory, threads and open files go up and down without a trend. A run of a
few minutes sees only the rise. daytona was run for 15 minutes only, where its
growth was still slowing; other games and drivers were not measured.

*Result (2026-12-06, an NVIDIA desktop GPU on NVIDIA's Vulkan driver, Hyprland on
Wayland, the JIT on):* no hang, crash or panic. 40 runs and about 16,000
changes: 250 ms apart, 60 s each, three seeds of srallyc, daytona, topskatr,
vf2, vcop2 and lastbrnx (4,000 changes); 50 ms apart, 45 s each, two seeds of
the same (9,159); the carousel with previews, three seeds at 150 ms (1,085);
srallyc and daytona with sound, 100 ms (2,204). *Not covered:* a window the
compositor is not showing (another workspace; the surface then times out,
`draw::recover_surface`), the resize and fullscreen events a window manager
sends (the harness reconfigures the surface itself), a second monitor, other
GPUs and drivers, the macOS and Windows backends, and a player's real menu
clicks (the harness makes the same changes, not the clicks). The report that
started this (a lock-up while changing settings, not reproduced) is therefore
still open; if it comes back, `--perf-log`, the log's last `settings` and
`pacing` lines and the stacks of every thread (`eu-stack -p PID`) are what to
send.

## A copy to hand out

`make dist` builds the player for the machine it runs on (here
`x86_64-unknown-linux-gnu`) as `out/dist/remodel-<version>-<target>.tar.gz`,
about 6 MB: the stripped release binary, a `README.txt` (bring your own
ROMs, keys, where files go), `LICENSE`, `recomplauncher.json` (for
RecompLauncher; it is also at the top of the Windows zip and the macOS zip,
and at the root of the AppImage, which is named
`remodel-<version>-linux-x86_64.AppImage`), and `THIRD-PARTY-NOTICES.txt`, which
`tools/notices.py` writes from `cargo metadata`: every crate linked in, its
licence, and the licence texts it ships, plus the player's own bundled fonts
(Inter and Saira Semi Condensed, SIL OFL 1.1). The version is the workspace's from Cargo plus
`git describe`. It runs the i960 on the interpreter only: recompiled code is
derived from the game's ROMs, so the target builds from the checkout's own
workspace (in its own `target/dist`), never the generated one in
`out/recomp/`, checks that it linked the empty `crates/recomp` stub, and
refuses `RECOMP=1`.

Unpacked anywhere outside the source tree, it keeps its files in the
data folder (above) and looks for sets in `roms/` there; with none
found it opens the start page, where another ROM folder can be chosen.
