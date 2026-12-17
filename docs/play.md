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
Esc, then the **Picture** page: its **Screen** rows adjust the finished
picture for the screen you play on. **Black level** (Game's, Deeper,
Deepest) is for screens that show the game's black as grey; **Gamma**
above 1.00 darkens the mid-tones; **Brightness** scales the whole
picture. A strip of grey steps under the rows shows the effect.
Set in System settings, they apply to every game; from a game's menu, to
that game alone. For one run: `--brightness N`, `--gamma X`,
`--black-level 0|32|64`. Bloom, if it was turned on, also brightens the
picture. Details: ["Screen"](#screen), below.

### The operator (test) menu

Choose **Operator menu** in the Esc menu, press **Select + X** twice on a
pad, or press **F2** (the cabinet's Test switch) in the attract screens.
A bar along the bottom says how to move in it: on a pad d-pad down is
Next, A is Choose and B is Done; on the keyboard F1 (Service) moves and
F2 (Test) selects in most games. What is changed there is kept between
sessions. Details, the games that differ, and what not to change:
["Operator (test) menu"](#operator-test-menu).

### Back to factory settings

**Factory settings**, the last row of the menu's More page (press it
twice), puts the game's own settings and records back to how it left the
factory and restarts it. Save slots, controls and reModel's settings are
kept. Details: ["Factory settings"](#factory-settings).

### Gamepad shortcuts (menu, photo mode, quick save)

Hold **Select** (Back, View) and press a second button: Start for the
menu, Y for photo mode, RB to quick save, LB to quick load, X (twice) for
the operator menu. Select tapped alone is still the coin. The full table:
["Gamepad shortcuts"](#gamepad-shortcuts).

<a id="reporting-a-problem"></a>
### Reporting a problem (a hang, a crash)

**Esc menu > Help > Report a problem** (in the launcher: System settings >
Report a problem, the last group) gathers what a report needs into one zip
and opens a pre-filled bug report. Three steps:

1. **What went wrong**: Crash or freeze, Slow or stuttering, Picture,
   Sound, Controls or input, Something else. The choice fills in "What kind
   of problem" on GitHub and decides which optional files start ticked
   (crash or freeze: the dumps; slow: the last perf log; picture: a picture
   of the game's frame; controls: the controller check, which it runs first).
2. **What goes in the report**: each file with its size, a **View** that
   shows the exact text that goes into the zip, and a switch. `play.log`
   and `system.txt` are always in. Files that do not exist on this machine
   are listed greyed.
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
| `eeprom.bin`, `sram.bin` (every game's backup SRAM: records where a game keeps them there, and for some games their settings) and `io-settings.bin` if the game keeps one | the game's own settings, from its folder in the data folder (with a game only, if it has saved any): the test menu's difficulty, credits and link type, and the high scores. Binary, not redacted (no paths in them), and **never ticked to begin with** |
| `frame.png` | the game's own frame (640x480, no menu or bezel) as it was when the report was opened; ticked for Picture, optional otherwise (with a game running only) |
| `pacing.txt` | how this session paced, without `--perf-log`: how long it has run and how much of that paused, frames emulated, the time between redraws and the host's emulation time per frame (median, p95, p99, worst, from fixed quarter-millisecond buckets, so nothing grows), frames emulated slower than the game's frame period, redraws over 25 and 50 ms, audio underruns; then how many redraws came late and why, the twelve worst and the twelve slowest frames to emulate ("Late redraws in a report", below) (with a game only) |
| `perf.log` | this run's `--perf-log` file, else the newest `GAME-YYYYMMDD-HHMMSS.log` of the report's game in `<data>/perf/` (with a game only; no other game's log) |
| `controllers.txt` | the controller check's summary, if it was run |
| `system.txt` | reModel version, game, the game's ROMs (the set and its parent, then each chip: its SHA-1 and CRC-32 (what ROM catalogues list a dump by), the file or `zip:member` it was read from, and whether it is the known-good dump, found under another name by its content, or a different dump used anyway; filled in once the game has been started in this run, also written to `play.log` as a `roms` line), OS and version (Windows 10 or 11 and build, macOS version, the Linux distribution and kernel; session type and desktop on Linux), CPU model, threads and cores, RAM, graphics card (name, backend, device type, driver name and version string, PCI ids), present mode, displays (name, size, refresh, scale, position), window (size, fullscreen), audio device (rate, channels, buffer), controllers (name, GUID, USB ids, how the system names it, mapping), the cheats on now and any that were on earlier in the session (by name), and the save states loaded this session (a slot, the quick save, or Continue; none means the game ran from power-on), how it was started (RecompLauncher, Steam, AppImage, portable, Flatpak, `--game`; a terminal or another front end cannot be told from the inside), data folder kind and path, the `WGPU_*` variables |

Every text file has the home folder and the user name replaced with `~`
before it is written (View shows the result and how many places changed;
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
button counts while it is open; Esc or B leaves. **Add to report** ticks
`controllers.txt` for the report.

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
value now and the number of changes. An element the system reports as an
axis but gilrs delivered as a button (a wheel's pedal arriving as
`LeftTrigger2`) is marked as such. This is what a wheel or other
non-standard device sends, before any binding for it exists: wheels do not
drive the game yet.

**`--joy-dump [SECS]`** (`make joy-dump JOY_SECS=N`) is the same without the
player: it opens no game and no window, lists the devices and prints every
raw event (time, device, native code, gilrs name, value) for SECS seconds
(default 20, up to 3600), then the raw table. It takes no other arguments.
Move and press everything on the device, steering to both ends, each pedal
fully, every button, and attach the output to an issue.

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
`vf2`, ...). Such a game has **Quit reModel** in its Esc menu, and is
stopped cleanly by Steam's Exit game or a front end, with its records and
settings kept. Steam Deck: [steam-deck.md](steam-deck.md). Details: ["One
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
[steam-deck.md](steam-deck.md) has the steps. A game
started this way has **Quit reModel** in its menu, above Back to games.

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
built into the binary and decoded with `remodel-png`. `--fullscreen`
starts fullscreen (remembered, as `--rom` is), and `--interp` runs the
i960 on the interpreter in a build with recompiled code. `--no-idle-skip`
runs the games' idle loops instruction by instruction instead of
fast-forwarding through them (`docs/idle-skip.md`): the game is the same
either way, only slower.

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
Screen section of the menu's Picture page (and of System settings' Picture
page, for the defaults) adjusts the finished picture, 3D, 2D layers and HUD,
for the screen you play on (issue #3, "too bright"). Brightness, -5 to 5,
multiplies the light by 1 + 0.06 b. Gamma, 0.80 to 1.40 in steps of 0.05, is
out = in^gamma on 0 to 1: above 1 darkens the mid-tones, and black and
white stay put. Black level (Game's, Deeper = 32, Deepest = 64) takes that
many output levels off the bottom, out = max(0, v - k) * 255 / (255 - k),
for screens that lift black. They apply in that order (black level, gamma,
brightness), then clamp, in the compose pass (`crates/gpu/src/compose.wgsl`,
after the game's own black-level stretch), so they work with the CRT look on
or off and in photos; at the defaults the pass changes nothing and every
pixel is as before. They are the player's, not a style's: they are not part
of any preset and changing them leaves the style as it is, while they layer
like the picture's settings (system default, then the game's own). Under
the rows a strip of 16 grey steps shows the adjustment (computed with
the same formula): turn the black level up until the two darkest steps just
merge. Compare shows the arcade original without the adjustment on its
left side.

"Game's" is the game's own black, as corrected: some games build their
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
style leaves it as it is. The menu's Advanced page has it as its first
row, "Render resolution", listing the choices from the most lines to the
fewest ("67%", "Board ×1"); the focused row's help gives the size on the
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
the game's. The launcher's previews never use it. Nothing the game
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
dropped, its EEPROM and drive board are never read). How much there is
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

*Measured (2026-12-10, a private headless sway, `vcop` for 30 s, the game's
frame counter; no VRR and `adaptive_sync on` alike):* with the display at 60,
75, 120, 144, 165, 180 and 240 Hz the player ran 1,690 to 1,706 game frames
in 30 s and 57.6 a second between a 20 s and a 50 s run (144 Hz): the
arcade's 57.5. A headless sway gives the player no monitor (`refresh rate
unknown`), so these runs are all on the clock; the display-following path
(a monitor reported near 60 or 120 Hz) is covered by `counts_refreshes_gone`
only. The follow rule is `per_refresh`: 0.95 to 1.1 of 57.524 Hz per frame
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
starts again after an underrun (or at the start, or after a state load) at
one queue target, not two (`Queue::prime`): the target already holds the
longest recent redraw gap with headroom and two device periods, and a
second target was an overfill that the rate control drained at 1%, seconds
at +17 cents. A lone 300 ms stall (`REMODEL_TEST_STALL=300@40`) gives one
underrun and no second one at one target as at two, the queue back to
45 to 53 ms in the next status line either way; the two differ only in
the gap before sound resumes. `REMODEL_TEST_PRIME=N` sets the number of
targets, for measuring. Photo mode is not changed: it draws a cached
picture and does no GPU work to keep up. *Unconfirmed:* that this is what the
reporter on a real display saw.

What it did (60 Hz display, 1280x720 window, RTX 2080 Super, interpreted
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
or `--overlay off|compact|full` for one run. The menu and F7 save the
choice (`overlay`, `overlay_corner` in the settings file; an older file
without them is Off); `--overlay` is not saved. It is player-wide, not a
game's setting. It is drawn with the menu's look, translucent, in a top
corner of the window. There is no gamepad combo: every Select chord is taken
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
  Run-ahead N frames.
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

### Variable refresh

For a G-Sync, FreeSync or HDMI VRR display. **Off** by default: Esc menu >
Display > Variable refresh (saved as `vrr = true` in the settings file, which
an older file without it loads as Off), or `--vrr [on|off]` for one run
(`--vrr` alone is on; the flag is not saved). It is player-wide.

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

### Rumble

Off by default. The games with a force feedback wheel send it commands; with
`force_feedback = rumble` the player turns those into the rumble motors of the
gamepad that drives the cabinet (seat 1's pad, else the one last used), on
Linux and Windows through gilrs; macOS has no rumble there and the setting is
ignored (the `ff` startup line says so). It is set on the **Rumble** tab of
the Steering and rumble page ("Steering and rumble", below): in the launcher's
System settings > Steering and rumble for every game, or in a game with the
**Steering and rumble ›** button on its Controls page (Esc menu > Controls,
beside Controller check, or the **Change ›** button of the summary card under
the picture) for that game only (its title heads the page, and B goes back to
Controls); or with the keys in the
settings file (`play-settings.txt` in the data folder, or a game's own file)
or on the command line:

- **Rumble** (`force_feedback = off|rumble`, `--force-feedback`). A change
  applies at once, in a running game too. Like the page's other rows, a
  game can keep its own value.
- **Rumble strength** (`ff_gain = auto|0..100`, `--ff-gain`), the strength in
  percent: Auto, then 10% to 100% in tens (a value between, from the file, is
  kept until the row is stepped). `auto` is 70 times the controller family's
  multiplier (`FAMILY_GAINS` in `crates/play/src/ff.rs`, all 1.0 for now).
  Greyed while Rumble is off.
- **Test rumble**: half a second at the chosen strength on the pad that would
  get the game's rumble (seat 1's, else the one last used), with Rumble off
  too, so a pad can be tried first. While it runs the row reads "Rumbling...".
  It is the one rumble that plays with the menu open, and it stops when it
  ends.

Under the rows a line says which pad gets the rumble ("Rumble goes to NAME
(player 1)"), or that no connected controller can rumble (a keyboard, or a pad
without motors), and whether the game sends force feedback the player decodes
(or has no wheel, "so there is nothing to rumble"); with no game it is the pad
alone. On macOS the rows are greyed and the line says rumble is not available
there yet.

A change made in the menu replaces the command line's value for the rest of
the run, as on the other pages (the page does not mark a value the command
line gave).

gilrs' force feedback thread sends zero rumble to every pad 20 times a second
and can only be started when gilrs is built, so it is started when it is first
needed. When some setting (all games, a game's file, the command line) has
rumble on at start-up the player's own gilrs is built with it. Otherwise the
first need (Rumble turned on in a game, or Test rumble) builds a second gilrs
with force feedback that does nothing but rumble: the player's input, pad ids
and seats stay on the first, and the rumble pad is found in the second by name
and UUID. Once built, the second is kept until the player quits: gilrs 0.11 has
no way to stop its force feedback thread, and dropping the instance leaves the
thread running, so a rebuild would leak another. When no game wants rumble and
no test runs, the rumble effects are stopped and dropped but the thread keeps
sending zero rumble at 20 Hz to each pad. A player that never uses rumble
never builds it, so nothing is sent to a pad.

Games decoded: `stcc` and `indy500` (a level and a side each frame), `srallyc`
(same idea, other numbers) and `daytona` (short pulses, about 100 ms). Others
with the setting on print an `ff` line saying their commands are not decoded.
What each byte means on the real board is not confirmed, so which side a
force is on and how it should feel are guesses: tune with `--ff-log FILE`, a
line per game frame with a command (`frame raw=61 decoded=[0.14@-1] now=...
motors=strong/weak sink=pad|none|off`; it works with no pad, and with the
setting off `sink=off`). Rumble stops in the Esc menu, photo mode and the
launcher, when the game ends, on quitting and when the pad is disconnected.
A pad with no force feedback gets one `ff` line and no rumble. Not tried with
a real pad yet (see docs/force-feedback.md).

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
took 158 to 525 ms to draw on an Iris Xe and 363 to 449 ms on an RTX
A2000, and 8 to 41 and 14 to 32 ms with it (four rounds each). There is no pipeline cache file: wgpu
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

What it costs (Top Skater in a race, an 1800x1350 window, Ryzen 7 3700X and
RTX 2080 Super under `REMODEL_PRESENT=immediate`; ms of the draw thread per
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
`crt=60`, `look=comic`), `hash=N` hashes every Nth picture to compare two
builds, `warm=off` leaves the pipelines to the first draw that needs them
and `csv=FILE` keeps every frame.

GPU milliseconds a frame, frames 2400 to 3000 of the scripted runs, 1080p,
Default settings, on a laptop's Intel Iris Xe (a shared machine, whose GPU
clock moves with its load: compare the two columns, not the games), before and after the texture filter stopped
reading each texel's word twice (the same pictures, bit for bit):

| Game | Before: median | p99 | After: median | p99 |
|---|---|---|---|---|
| `daytona` | 9.8 | 14.6 | 6.2 | 8.7 |
| `zerogun` | 15.6 | 18.9 | 9.6 | 11.3 |
| `fvipers` (two runs) | 5.0, 8.9 | 10.7, 12.4 | 5.6, 5.6 | 7.3, 7.3 |

And by setting, `daytona` at 1080p unless said (the medians of 24 frames
from 2400): Default 6.1 (720p 3.0, 1440p 10.4, 4K 14.6), 75% internal
resolution 2.4, 50% 1.6, Sharp 5.3, the CRT screen 8.5, Smooth modern 12 to 14, Comic
15.5. So on an integrated GPU of this kind Default holds 60 at 1080p, Smooth
modern and Comic are at the limit, and a lower internal resolution is
what buys room. An RTX A2000 laptop GPU takes 0.6 ms for Default and 2.0
for Smooth modern or Comic. `make perf-check` measures the same on another
machine (`docs/usage.md`, "Performance check").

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
same thread as the emulation (a `--run-ahead 0` player run on an RTX
2080 Super, default window; the figure includes waiting for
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

The start screen, when no game is given, and from the menu's "Back to
games". It lists the games found in the ROM folder (never the sets that
aren't there) in one of two views, switched by the Carousel | Grid switch
in the top bar or LB and RB (Q and E), and kept in `play-settings.txt`
(`view = grid`) for next time.

The **carousel**: at the right the selected game's poster large, the next
games' beside it (the strip wraps round), at the left its name, what kind of
game it is (`genre` in the game's manifest, `crates/romset/src/games/`),
its board and year, and one line about the player and the game ("You left off
2 hours ago", "Played before" or "Not played yet"; under it, dim, how many
versions it has and "Link play, 2 to 8 machines" where the title links). There
are no buttons on the card: A, Enter or a click on the selected poster opens
the game's page (below). The game's live attract mode (below) plays dimmed
behind everything, its poster blurred until it does. The neon wireframe
floor (`crates/play/src/backdrop.wgsl`) lies under the posters.

The **grid**: every game as a poster with its name and genre; above them
filter chips (All; Recent, once something was played; and Racing, Fighting,
Shooting or Sports for each kind there is a game of: the manifest's `kind`),
a sort (Recently played, which puts the games played first, latest first,
then the rest A to Z; or A to Z), and at the foot "N of M games". The grid
doesn't run the preview. The carousel isn't filtered.

Both have the same top bar and hint bar. The top bar is the logo, the
**quick resume** pill (Y: the last game played, at its latest state:
the resume state, the quick save or a slot, whichever was written last, or
from the start if it has none; the pill says which and how long ago; a card
in the carousel, one line beside the logo in the grid) and the view switch.
The hint bar along the foot shows what each button does, the pad's chips
(Choose, A Open, Y Continue, LB RB View, and in the grid LT RT Filter) or, once
the keyboard was used, its keys (arrows, Enter, C, Q E, [ ]). Each entry can be
clicked. S, L and V (the pad's X and View) still open the page at Saves, Play
together and Version, and Tab (the menu button) the player's settings, but the
bar does not list them.

**The game page.** A, Enter or a click on the selected poster opens a full
page for the game; double-clicking a poster plays at once, and Y (C) continues
the last game from either screen. At the left is the live attract mode of the
chosen version in a frame (its poster, blurred behind, while the preview
loads, with how far it has got or why there is none); at the right the game's
genre, its name in the display face, and its facts (board, year, "Links 2 to
8", the chosen version), then the menu:

- **Play** (focused when the page opens, so a game is two presses away; its
  right side says which version it starts) starts the chosen version from
  power-on.
- **Version** (only for a title with more than one): radio rows of every
  version, with its label, a tag ("Hack", "Prototype") and a line about it.
  Choosing one returns to the main menu with Play focused, and the preview
  switches to that version's own attract mode.
- **Players** (only for a game with a second player's controls: Virtua Fighter 2,
  Dead or Alive, the light-gun games, ...): the Players screen for one cabinet,
  where the controllers take P1 and P2 ("Players", below).
- **Play together** (only for a title that links, the Link play games below):
  "On this screen" with 2, 3 or 4 players (each opens the Players screen for that
  many machines, whose Start plays), "Over the network" with Host a game
  and Join a game (the network panel's flows, "Network link play"), and the
  player name. Greyed out, "Not for this version", when the chosen version has
  link play off (its program has no link play, or its settings record has not
  been checked against the title's).
- **Saves**: the game's states (where you left off, the quick save, slots 1 to
  4, each with its thumbnail when it has one); choosing one starts the game
  from it. The main menu's row says how many there are.
- **Game settings**: Picture, Controls, Display, Sound, Speed and latency and
  Free play (for the games that have it). They open the Esc menu's own pages
  over the game page (the code and settings are the menu's, "The menu"); B or
  Esc there return to the game page. What a page shows is this game's own
  settings against the system's ("Game settings and the system's", below).
- **About this version** (only if there is something to say): what kind of
  release the version is (the variant's `kind`, and whether it is confirmed),
  whether link play works for it, and whether a texture pack made for the
  title carries over to it.

A, Enter or a click chooses a row, B or Esc goes back one level (to the main
menu with the row that opened the level focused), and from the main menu to the
games. The hint bar says A Select (Choose in a level), B Back (Back to games on
the main menu) and, on the main menu, Y Continue. The wheel scrolls a long
list. The network banner at the top of the home screen ("Sam is hosting Daytona
USA · 1/4", **Join**, key J) opens the page of that game and version at **Play
together** with the join to that host focused.

**Versions.** A title has one card however many releases of it are in the ROM
folder (docs/variants.md): the parent set, and its variants (another
revision, region, prototype, hack or board, each a thin manifest over its
parent's in `crates/romset/src/games/variants.rs`) whose chips are there.
A variant whose ROMs are missing is not listed. The card says how many
versions it has, and the page's Version list names every one (the parent by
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
either view. The grid itself doesn't run it. The preview's picture is
drawn when its game runs a frame, not on every refresh between them. When
the window loses focus, or after a minute with no key, mouse, touch or
gamepad input, the launcher rests: the preview pauses and goes quiet and
the launcher stops redrawing (but for twice a second, for what loads in
the background), until input or focus wakes it and the sound fades back
in. The network panel's lobby never rests. With nothing moving but the
backdrop (the grid, settings over the launcher, a carousel with no
preview playing), the launcher redraws 30 times a second rather than at
every refresh; input brings it back to full rate at once. The preview starts
from a save state at the manifest's `attract_frame` (the frame `remodel
shot` takes for the browser's game list), so it's live almost at once:
the chips and the state load on a thread of their own, then the machine is
built and the state loaded on the main thread (about 100 ms, the one
pause). The state is made the first time a game is previewed, by running
it headless from power-on to that frame with its sound boards and a fresh
EEPROM (never the player's), while the poster stays and says how far it has
got; it's kept as `<data dir>/<set>/preview-native.save` (or
`preview-chip.save` with the chip geometrizer), in the save state format,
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

**Settings** (the menu button, Tab, on the home screen, or the hint bar's
**System settings**) open **System settings**, in the same side panel as the
Esc menu (below, "The menu"): an index of **Folders**, **Picture**,
**Display**, **Motion**, **Sound**, **More**, **Steering and rumble** and
**Players**, and **Quit reModel**. Esc (B on a pad, or the hint bar's **Quit**) on the
home screen opens it with Quit reModel chosen: Enter quits, Esc again backs
out. They belong to no
game: Picture, Display, Motion, Sound and More are the same pages a game has
(the picture styles, and the rows that apply as set), but what they change is
the defaults every game starts from (the all-games layer, `play-settings.txt`).
The footer of each says which games keep their own values for it ("Every game
uses these." or "Top Skater keeps its own values for this page."), so a
default that doesn't seem to apply has an explanation.

- **Folders**: the ROM folder (`--rom`, remembered; the only place to change
  it once games are found), the **texture packs** folder and the **photos**
  folder. A, or a click, opens a text field with the path (`~/` is your home
  folder): Enter saves it, B or Esc cancels; an empty packs or photos folder
  is the default again. With a packs folder set, a game's pack is
  `<folder>/<set>/texpack/` (and a clone's falls back to its parent's, as
  before); with a photos folder, photo mode saves to `<folder>/<set>/`
  (`--texture-pack` and `--photo-dir` still win for a run). Without them
  nothing has moved: `<data dir>/<set>/texpack/` and the pictures folder's
  `reModel/<set>/`. A folder is saved as `packs_root` and `photos_root` in
  `play-settings.txt`. Changing a folder doesn't move what is in it. Folders
  are system-only; they are never a game's setting.
- **Steering and rumble**: the pad-wide tuning in four tabs (LB and RB, or a
  click, switch): **Steering** (Feel first, then its rows), **Pedals**,
  **Sticks** and **Rumble** ("Steering and rumble", below, and "Rumble"). From
  here the page sets the defaults for every game (its footer names the games
  that keep their own); the same page from a game's Controls page sets that game's
  alone. They are the same keys (`steer_feel`, `steer_dead`, `stick_sens`,
  `force_feedback`, ...), so a game that has tuned its own keeps them; button
  layouts are each game's own.
- **Players**: where who plays is chosen (a placeholder row, "Seats: P1
  keyboard, pads join by pressing a button", until seats exist).

B, Start or Esc close it. The game page's Game settings rows open a game's
pages directly (going back from one returns to the page rather than showing
this menu). The preview doesn't show the picture settings (it draws flat,
without anti-aliasing and the rest); they show in the game.

Settings come in layers, lowest first, as in the
browser build: the built-in defaults, the defaults for all games, the
game's own, then the command line (`--mix`, `--hud`, `--aspect`, `--bezel`,
`--exact`, `--smooth`, `--run-ahead`, `--aa`, `--render`, `--temporal`, `--stipple`, `--depth`, `--shading`, `--crease`, `--shading-fine`, `--shading-balance`, `--pack`, `--texture-pack`, `--tex-filter`, `--materials`, `--materials-relief`, `--bloom`, `--brightness`, `--gamma`, `--black-level`, `--geo`), which applies to that run only and is
never saved, unless a setting it gave is changed in the launcher or menu
(that change is then kept as any other). A layer keeps only what it sets. **System settings write the all-games layer,
and a game's settings pages (its page's Game settings, the Esc menu in play)
write that game's own layer, only where its value differs from the system's.**
There is no scope switch anywhere: anything changed during play applies to
that game alone, and to change a default, open System settings from the
launcher. Files from before (a `scope = game` line, a game file holding a
value equal to the system's) still load; the first is ignored, the second
shows as the system's value (a value equal to the system's is not "its own").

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

The 2D HUD's elements are groups of 8x8 tile cells at most one blank cell apart
(two rows for the vertical). On top of that, a line of text moves as one piece:
pieces at most three cell rows tall that have cells on one cell row, with at most
three blank cells between them there (the spaces of `CREDIT      0` or
`INSERT        COIN(S)`, which a game slides across the screen), are joined, and
the joined line goes by the third its centre is in, so its words are not pulled
apart when they fall in different thirds. A line across the whole screen has its
centre in the middle and stays put. A taller piece (two stacked lines, a gauge,
a frame) takes a word beside it only across at most two blank cells, and two
tall pieces never join. A table keeps its columns: when joining would leave two
pieces of one column (one above the other, overlapping across, at most three
blank rows apart) in different thirds although each alone was in the same
third, as in `daytona`'s ranking where a row scrolling in is cut short, those
joins are undone. A game's HUD split column (`daytona`'s POSITION box and speed
gauge) still parts pieces on either side of it.

**Continue.** Leaving a game (quitting, "Back to games", or starting
another) keeps a resume state, `<data dir>/<set>/saves/resume.save` (the
F5/F9 save format, sound boards included), unless it was a scripted
`--input` run. The carousel's line for the game says when it was left
(and Saves lists it first, "Where you left off"); the quick resume pill
(Y) picks the last game played up at its latest state: this one, the quick
save or a slot, whichever was written last. Play always starts from
power-on. The state is replaced the next time the game is left.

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
(the grid),
or the menu over a game, left from the pad:
`remodel-play --game topskatr --no-splash --no-sound --seconds 10 --nav start+select@3,down@3.5:3,left@7,accept@7.5 --shot out/back.png`.
`--frames N` ends the run when the game reaches frame N (it stops there),
so `--shot` pictures that frame: with `--input coin-start` the same frame
the CLI's `--capture` saves, for `gpu-check` to draw beside it.
It's drawn with egui (`crates/play/src/launcher.rs`; what it lists, the
filters, the sort and the quick resume are in `library.rs`), its layout,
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
depth, shading, bloom, the CRT and ink looks) apply to each view as they do
to a single game. Two players are side by side or stacked, as the
`link_layout` setting (the menu's Display tab, `--link-layout auto|side|stacked`)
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
row on the Advanced page, then **Pack in link play**; `--link-pack all|none|N,N..`):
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

**Controls.** Seat N plays machine N ("Players", below): P1 is the keyboard at
first, and gamepads take the next free seats in the order of their first button
press (that press is the join, not the game's: the first pad plays P2, and so on
up to the player count; the Players screen, opened from Play together before the
start or from the Esc menu, moves, swaps and frees seats). A pad that unplugs
frees its seat, and the same pad (by name and UUID) takes its seat again when it
is back. Each pad has its own gate (the Start and
Select menu chord, buttons held in the menu), the bindings are the game's
(the Controls page edits them for everyone: every machine is "player 1" of
its own cabinet, so coin, start, pedals and wheel are all per player), and
the menu follows the pad used last. `--link-keyboard off` keeps the
keyboard out of the seats for the run (it is not forgotten), so pads take the
seats from P1 (four pads for four
players, where P1 would otherwise be the keyboard). A seat nobody holds has
neutral controls. Scripted runs: `--input` is every player's script unless
`--input2`, `--input3` or `--input4` say another for that player.

**Sound.** Each machine's sound board runs on its own thread and its own audio
stream, mixed by the system. The `link_audio` setting (the menu's Sound tab,
`--link-audio`): **Player 1 loudest** (the default: P1 full, the others
at 30%, so a pass is heard and engines are not a wall of sound), **All equal**,
**Spread** (left to right in player order) and **Player 1 only** (the
others' sound boards don't run, the cheapest). Changing mode changes
levels at once and stops boards the new mode leaves out; one it adds is
there from the next start.

**Menu and states.** The Esc menu pauses every machine. A save, quick or in a
slot, holds the whole set: every machine's state and sound board, the
hub's and the board flags (`started`, `master`, which the machines' own state doesn't
carry), as a normal save file whose tail is the other machines' (so
`remodel link-run --save-at` and the player agree about what the set is);
loading it resumes the race exactly: the same inputs from there give the same
combined hash as an unbroken run. Reset game and Back to games keep the
player count.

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

The `free_play` setting (the menu's More tab and the launcher's game
settings, shown only for games that have the choice), `--free-play` and
`--no-free-play`: **Link play only** (the default: on in split-screen and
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

### What link play costs

Measured on the development machine (16 threads, RTX 2080 Super; the machine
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
the CRT look 3.7 to 5 / 80 MB; 4x, bloom, CRT and depth together 5.2 / 166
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

Who plays which seat, whatever the game: the seats P1 to P4, each held by a
device (the keyboard, or a gamepad), kept by the player between runs
(`seats.txt` in the data folder; code in `crates/play/src/seats.rs`, the screen
in `crates/play/src/launcher/players.rs`, the one-cabinet routing in
`cabinet.rs`). A seat is only ever held by one device, and a device by one
seat.

- The keyboard starts in P1. A gamepad is told apart by its name and gilrs'
  UUID, and a **known pad returns to the seat it had** when it is connected
  again (if that is free). A seat that was left stays free: nothing puts a
  pad or the keyboard back by itself.
- **Joining.** On the Players screen, and in a link game, the first button press
  of a pad that holds no seat takes the next free one (the seat it had if it is
  free); that press is the join, never the game's or the screen's. The
  keyboard, once it has left, comes back with **J** (to the selected seat if free)
  or a click on an empty seat. **Leaving** (Y, Delete) frees the selected seat
  and forgets who held it; **moving** (LB RB, Q E) swaps the selected seat's
  device with its neighbour's (or moves it to an empty seat). An unplugged pad frees its seat,
  but it is remembered there.
- **One cabinet** (a game with a second player's controls: `vf2`, `doa`,
  `fvipers`, `vstriker`, `schamp`, `lastbrnx`, `dynabb97`, `zerogun`, `pltkids`, `rchase2`,
  the light-gun games ...): seat N drives the game's player-N controls. The
  bindings stay the game's, one set (a keyboard layout and a pad layout, as the
  Controls page shows them, made for player 1): a seat's device reads that
  layout for its player, so player 2's buttons (named `punch2`, `start2`,
  `coin2`, `sw1_2` ... in the manifest, `seats::counterpart`) take the keys and
  pad buttons of player 1's counterparts, and player 1's are let go. A binding
  the player gave a player-2 button on the Controls page is kept for the seat
  that plays it. Coin 2 and Start 2 go with the pad's Select and Start in P2
  like P1's. With the seats as they start (the keyboard in P1, nobody else), the
  game takes the usual path, unchanged: the keyboard, and the pad last used
  with it, play P1, and a pad that holds no seat plays P1 too. A game with one
  player's controls ignores the seats.
- **Light guns.** The mouse aims the keyboard's seat's gun, and a pad aims its
  own seat's gun with its sticks (a crosshair per seat), fires with its fire
  button (the right trigger or A) and reloads with the left trigger or B.
- **Play together** on one screen: seat N plays machine N (P1 top left, ...);
  seats past the count are not played, and a seat nobody holds has neutral
  controls, its machine staying on the grid. `--link-keyboard off` keeps the
  keyboard out of the seats for that run without forgetting its seat.
- **Network play**: each host's seats are its own (a network game is one
  machine here: the seats are not read, as before).

The **Players screen** has a card per seat: the number in the seat's colour (P1
cyan, P2 red, P3 yellow, P4 green), the side of the cabinet ("Left side",
"Right side") or the machine ("Car 3 · bottom left"), and the device holding
it: the keyboard (with the game's keys), or the pad with its name and how it is
connected ("Wired", "Wireless · 80%"), and a lamp that lights while that device
is used (press a button to find which pad is whose). An empty seat is dashed
and says "Press a button on a controller". Under them a line says
"Ready." (or "1 of 2 seats held. A seat with no controller plays nothing.";
"3 of 4 seats held. Empty seats' cars stay on the grid."), and the button
starts the game: **Play**, or **Start, N players** for Play together (always as
many machines as were chosen); from the Esc menu it is **Done**. The hint bar:
LB RB (Q E) move my seat, Y (Delete) leave seat, A (Enter) play, B (Esc) back.
Left and right choose a seat, down the button. It is opened from the game page
(**Players** for a cabinet; each count under **Play together**) and from the Esc menu while
a game runs (a **Players** row, to swap who is P1 without leaving), and from System settings → Players → Seats (for the game selected on the launcher).

*Not checked by hand:* pads of several makes at once (the seat model and the
routing are tested with stand-ins, the screen headless; the lamps, joins and
unplugs with real pads, and a real window, are not).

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
players). `--net-players N` starts by itself once N players are in. The host
is player 1: CAR 1, the master, and the one whose settings everyone runs
(its own settings file for the store the game keeps them in: `eeprom.bin`, `io-settings.bin`
or `sram.bin`; Super GT 24h's coin settings are in `sram.bin` as well, and are sent too; a file that is missing, of the wrong size, another set's or version's record or
with a bad checksum is not used, and the session starts from the game's default settings, with a
line in the log saying so; for the EEPROM games the file is exactly 128 bytes with the game's header and a record the game keeps: its checksum right in every copy, or for Super GT 24h, whose test menu saves a changed setting under a stale sum that the game keeps, the marker word in the first copy; Super GT 24h and Over Rev share a header, so there another game's record is refused by its marker and checksums; a file the game never saved, all ones, is the defaults without a line).

**Joining.** `remodel-play --game srallyc --join 192.168.1.20:47890`, or the
game page's **Play together**, **Join a game**: type the host's address
(the port may be left out) and press Enter, or pick a host the panel found on
the network. The list merges two ways of finding hosts (see **Finding hosts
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
choosing it opens the join page already connecting to the host. The join list shows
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
level, `--name NAME` for one run. It defaults to the OS login name, else
"Player"; it is trimmed to printable characters, at most 16. The host's lobby
lists the players by name, the join list shows the host's, and the status line
and the leave notices use them ("Sam left - racing on"). Two
players with one name are shown "Sam" and "Sam (2)". Names are only shown: they
are not part of any machine's state or hash, so the same inputs still give the
same state hashes.

**What must match.** The same game (a variant is its own game: the same version of the title), the same ROM files (a hash over every chip the game loads, not the program alone, so a set with one other data or sound chip is refused), the same reModel version (the crate version) and protocol (5). A joiner
that does not match is refused with the reason. The host picks D, the link
delay, from the measured round trip (about one frame per 17 ms of one-way
delay, plus one): on a wired LAN 1 or 2, over Wi-Fi 3 to 5. That is where it
starts, not where it stays: with the host's **Input delay** setting on
**Automatic** (the default; the game's settings, More tab, "Input delay
(hosting)", or the launcher's game settings), the host watches how often frames
are held, by itself and by the other players (each reports its share), and
raises D when more than about a tenth of the frames over four seconds are held,
and lowers it again, one frame at a time, after a long calm spell (25 s, at
most 0.5% held), never below 2, never above 8, and slower to lower again after a
lowering that had to be undone. The host announces each change in its own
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
network. A held frame is tried again every half millisecond (a timer in
the player's event loop, nothing spins), so it runs when the record lands
rather than at the next redraw. The audio is not slowed by a hold shorter than
about 100 ms (6 frames): the sound queue, kept 58 to 80 ms deep in a network game
(below), absorbs it as far as it is deep, and only a longer hold, or a game that is slow with nothing held,
slows the pitch as it does in a single-player game
(`model2::pacing::Pace`, `sound::net_feed`). That forgiveness is for hiccups:
once the frames run over the last five seconds are under 97% of those due
(a machine ahead of the others, held at every boundary) the audio follows the
frames really made (`sound::NetFeed`), so the queue does not drain.

The queue's floor in a network game is adaptive (`sound::NetFloor`): it starts
at 58 ms, so sound cues sit closer to the picture than at the old fixed 80 ms,
and goes to 80 ms on an audio underrun or on a lockstep hold of more than 3
frames (holds that end between two redraws count, by the length the lockstep
measured). Trouble in the first 10 s of a session is left out (the game start
makes the machines wait for each other, and the audio device is starting up).
At the 58 ms base the first hold of roughly 60 to 100 ms after a quiet stretch can
therefore run the queue dry once; the floor then rises, and the next such hold is
absorbed. The floor stays at 80 ms for 60 s after the last trouble, then steps down by 10 ms
after each 30 s without one, back to 58 ms; it never goes below 58 or above 80 ms
(the redraw-gap rule, which raises the target to 150 ms at most, applies on top). The floor only
moves the queue's target, which the target follows over about half a second and
the rate control then nudges the queue to, so a change is a slow drift of the
pitch (a fraction of a percent), not a step. `--perf-log` (and `REMODEL_NET_LOG=1`)
prints an `audio floor` line at each change, with its cause, and one for trouble
left out at the start. `REMODEL_TEST_NET_AUDIO_MS=N` (test
only) fixes the floor at N ms and turns the adaptation off, to measure the choice
(a value that is not a number above 0 is reported and ignored).
Single-player games keep their 50 ms floor.

The pitch in a network game is limited further. A hold of 100 ms or more
is fed to the rate control as frames not run, and the pace it follows then
stays down for a second or more after the queue has refilled, which was heard
as a tape slowing (down to 650 to 800 cents low, with the queue over 250 ms
against a target of 70 to 77 ms). In a network game the pace is not followed
down while the queue is at or above its target, and it never pulls the pitch
down by more than about 100 cents, a semitone, plus the queue's own 1% trim
(`sound::NET_PITCH_CAP_CENTS`; picked by ear against 150 and 200 under
`wifi-spiky`). A hold deeper than the queue drains it, and it re-primes after
a short gap instead of sliding lower. Neither rule applies while the game is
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
not followed. Upward correction is as in a
single-player game, and single-player and same-screen link audio does
not take this path (a network game is never also a same-screen one).
`REMODEL_TEST_NET_PITCH_CAP_CENTS=N` (test only) sets another cap; 0 or `off`
turns both rules off, for the old behaviour. `--perf-log`'s pitch range
shows the effect.

**One clock.** Every machine in a network game paces on the exact arcade clock
(57.52 Hz), whatever its display, as with variable refresh or `--exact`: the
machines must make frames at one rate, and a machine following a 60 Hz display
would make them 4% faster than one on the exact clock, so it would wait on the
other at every frame. The
Automatic delay does not count a hold that runs on boundary after boundary (a
machine ahead of the others) as network trouble unless the pings say D is too
short, and does not count the first 300 boundaries (about 5 seconds)
(`docs/hw/link-board.md` section 12.7). On a 60 Hz display the exact clock
repeats a frame about every 24 refreshes (the usual judder of exact speed),
which is inherent to one clock for every machine.
Two machines on one clock keep a fixed offset between their frame times, so
the earlier one can wait for the other's records for much the same time at
most boundaries, indefinitely (a "held 100%" on a healthy link). When a
quarter of 60 boundaries waited, the machine moves its frame schedule later (again in a later window, while waits persist),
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
  "F7 for detail" ("Venom ahead · check its display or pacing"). With the
  overlay up it is only the cause, and absent while the link is fine, since
  the overlay shows the delay and the held share: with Full in the top
  corner the overlay is not in, with Compact under the Compact line. A
  boundary held for over a quarter second shows "Waiting for Venom" in
  yellow.
- *The Network section* of the Full overlay: five rows. The **verdict**
  with its dot; **Delay** (auto or fixed), in frames and ms, "(limit)" at the
  Automatic range's top; **Held, 10 s**: the boundaries that waited 1 ms or
  more, as a count of the last 575 (ten seconds) and a percent (yellow over
  10%, red over 30%), with a strip of them below, one column per
  boundary, taller for a longer hold (0 to 4 ms; red past a frame);
  **Round trip** with the 95th percentile; and a last row that names the
  machine the verdict is about: **Slow** (this machine or a peer, with its
  speed), **Ahead** (held share and lead in frames), **Network**, or **Others**
  (level, with the largest held share among the others) while the link is fine.
  In a window too small for the panel the histogram is left out.

The verdict (`netverdict::decide`, a function of numbers this machine has):
**Slow** is looked for first: when the session runs under 98.5% of the
arcade clock, the machine the others wait for is the one held least (this
one, unless it is held on over 10% and a peer is held less). Otherwise, with a
machine held on over 10% of its boundaries: the **network** if the round
trip's 95th percentile asks for a longer delay than is set; else the
machine held most that is **ahead** of the others (by 0.5 frames or more; the
lead is each machine's newest frame, a peer's corrected by half the round
trip, against the slowest, smoothed); else, over 30%, the network again
("Held on 40% of frames"). Nothing is said under those lines. A verdict
shows once it has held for 2 seconds. Nothing is shown for the first 575
boundaries (10 seconds): the windows it reads (the held share's ten
seconds, the speed's five, the peers' four) and two machines that started
apart settle in that time, and they are started again when it ends. A
machine held for a steady offset is not "ahead" while the schedule slip
(below) is correcting it or has just; a slow session or a link that asks for
more delay is still reported. With the other players gone there is no verdict
("Racing on alone"). The speed is the frames made over the last five seconds. A peer's held
share is what it reports in every data packet; its pacing is not known
here, so a peer that is ahead is named without a reason, and this machine's
own reads "check its pacing" (or "60 Hz display" when it follows a display,
which a network game does not now). **Not confirmed:** the wording, and the
"slow" and "network" lines, have no measured case yet; "ahead" is the
#45 case (a machine held on 95% of frames, 7 frames ahead).

`net.txt`: Help > Report a problem adds it to the zip of a network game,
ticked for every kind of report: the verdict, each machine's role, held
share, lead and round trip, this machine's speed, the delay and its changes
with what was known of why, holds by length and the longest twelve, the
audio, and the traffic (the resend timer's count says little above a
12 ms round trip: every record is sent again before its acknowledgement). Other
players are written P1 to P8 by host (this machine marked), and there are no
addresses. The logs (`play.log`, `--perf-log`) write the other players as P1
to P8 too, in the verdict, `delay` and leave lines. The counters are kept in every network game, without
`--perf-log`.

*Test hooks.* `REMODEL_NET_FAULTS=latency=5,jitter=10,loss=1,dup=0,seed=7` adds
`remodel link-net`'s faults to what the player sends; `remodel link-net --faults SPEC`
takes the same text. A delayed datagram is sent when the session next polls, so in
the player a delay is rounded up to the next poll (up to about a frame, 16 ms),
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
| `wifi-good`, `wifi-busy`, `wifi-bad`, `wifi-spiky`, `clean` | presets; later items override a preset's fields (`wifi-busy,seed=3,loss=2`) |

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
(a scan or power-save wake). `make link-net-test ONLY="wifi-presets wifi-phases"`
runs two sessions under them and requires the hashes to equal `link-run`'s.
`REMODEL_NET_DELAY=N` makes the host's D
that, whatever the round trip (it also turns the Automatic rule off for the session);
`REMODEL_NET_LOG=1` prints a `net` line a second with
the frame, D, the held share, the lead, the round trip and its 95th percentile,
the queue, the audio step, the underruns, the boundaries and holds, the pacing
and D's step (`--perf-log` prints it too, into the log file), a `netpeer` line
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
moved" line says how much has been slipped in all.

**What is off.** Smooth motion and run-ahead (as in same-screen link play),
texture packs' temporal parts, the bezel and photo mode as there, and
**save states, quick save/load, Continue and Reset game**: the machines
cannot be saved or reset alone (the menu says so). The session's settings
are the master's and nothing of your own (EEPROM, resume state) is written.
**Esc** opens the menu over the game, but a network game doesn't pause:
the game runs on underneath (the menu says "Menu", not "Paused") with your
controls let go while it is open, so nobody else's race is held up.

**When a player leaves.** The game goes on for the players left. A player
who quits (the Esc menu, closing the window), whose machine crashes or whose
connection goes silent for 5 seconds is "gone" (a machine not heard from at all since the game began gets 30 seconds, so a slow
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
leaving costs nothing of that kind.

**When it ends.** Only for a real error: if the machines' state checks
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
starts at `--delay`, or from the round trip), `--delay-plan F:D,...` (host)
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
settings byte changed after agreeing: the host refuses to start), `--leave-at F` (say goodbye at frame F and stop: the others go on), `--starve H:F` (hold this host's records from frame F back from host H, so the others must relay them when it leaves); `--realtime` holds the machine to 60 frames a second, so the stall counts are what a
player would see (otherwise the hosts run as fast as they can and wait for each other).
`make link-net-test` runs the whole set over loopback for both games
(clean, 5% loss with 50 ms jitter, a settings mismatch, a damaged record,
and, mid-race with two and with three hosts, a polite leave, a kill and the
host leaving, the others running on to the last frame) and checks every hash
against `link-run` (for a leave, `link-run --leave NODE:F` with the drop frame
F the survivors logged); it needs the ROMs.

## Keys

The player's own keys are the same for every game:

| Key | |
|---|---|
| Esc | menu (the game pauses while it's open) |
| F5, F9 | quick save, quick load (in photo mode, F5 saves the frame shown, also one scrubbed back to: `docs/photo-mode.md`, "Time") |
| F6 | the steering feel, or Direct and back (A/B; "Steering feel", below): a notice says which is on; kept for the game being played, not saved |
| F7 | the performance overlay: Off, Compact, Full, Off ("Performance overlay", below); saved |
| F8 | photo mode (docs/photo-mode.md): a dock along the bottom edge (tabs Camera, Time, Focus, Look, Effects, Frame; LB and RB switch them, Y hides it, the red shutter takes the photo, B leaves), never a panel over the picture |
| F11 | fullscreen |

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

Pads: every connected gamepad that holds no seat plays player 1 together
(`crates/play/src/padhub.rs`). A press on any of them reaches the game, through that
pad's own gate: Start, Select and Mode timing, the hotkeys and what the menu keeps from
the game are per pad, so Start held on one pad is not dropped when another twitches, and
Start on one pad with Select on another is not the menu chord. A second device for one pad
(Steam Input can add a virtual pad beside the real one) no longer takes the controls from
the pad being played, and a press on either is the game's. A button held on two pads
stays held until both let go.

What one pad alone can give follows **the pad in use**: the pad with the last deliberate
input, a button press or a stick or trigger moved at least half way (drift and jitter
never count). Its sticks and triggers steer, work the pedals and aim the gun; the menu's
stick navigation and the rumble follow it too (rumble goes to that one pad, not to every
pad: a twin of it would shake twice or fail). Analog values are not merged across pads,
because a trigger that rests at -1 on one pad would beat a pedal pressed on another and a
noisy second device would add jitter to a stick. Any pad's buttons navigate the menu.
Seated pads (the Players screen, link play) keep their own seats as before.

### Gamepad shortcuts (menu, photo mode, quick save)

Hold **Select** (Back, View) and press a second button: Start for the
menu, Y for photo mode, RB to quick save, LB to quick load, X (twice) for
the operator menu. Select tapped alone is still the coin. The full table:
["Gamepad shortcuts"](#gamepad-shortcuts).

<a id="reporting-a-problem"></a>
### Reporting a problem (a hang, a crash)

**Esc menu > Help > Report a problem** (in the launcher: System settings >
Report a problem, the last group) gathers what a report needs into one zip
and opens a pre-filled bug report. Three steps:

1. **What went wrong**: Crash or freeze, Slow or stuttering, Picture,
   Sound, Controls or input, Something else. The choice fills in "What kind
   of problem" on GitHub and decides which optional files start ticked
   (crash or freeze: the dumps; slow: the last perf log; picture: a picture
   of the game's frame; controls: the controller check, which it runs first).
2. **What goes in the report**: each file with its size, a **View** that
   shows the exact text that goes into the zip, and a switch. `play.log`
   and `system.txt` are always in. Files that do not exist on this machine
   are listed greyed.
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
| `eeprom.bin`, `sram.bin` (every game's backup SRAM: records where a game keeps them there, and for some games their settings) and `io-settings.bin` if the game keeps one | the game's own settings, from its folder in the data folder (with a game only, if it has saved any): the test menu's difficulty, credits and link type, and the high scores. Binary, not redacted (no paths in them), and **never ticked to begin with** |
| `frame.png` | the game's own frame (640x480, no menu or bezel) as it was when the report was opened; ticked for Picture, optional otherwise (with a game running only) |
| `pacing.txt` | how this session paced, without `--perf-log`: how long it has run and how much of that paused, frames emulated, the time between redraws and the host's emulation time per frame (median, p95, p99, worst, from fixed quarter-millisecond buckets, so nothing grows), frames emulated slower than the game's frame period, redraws over 25 and 50 ms, audio underruns; then how many redraws came late and why, the twelve worst and the twelve slowest frames to emulate ("Late redraws in a report", below) (with a game only) |
| `perf.log` | this run's `--perf-log` file, else the newest `GAME-YYYYMMDD-HHMMSS.log` of the report's game in `<data>/perf/` (with a game only; no other game's log) |
| `controllers.txt` | the controller check's summary, if it was run |
| `system.txt` | reModel version, game, the game's ROMs (the set and its parent, then each chip: its SHA-1 and CRC-32 (what ROM catalogues list a dump by), the file or `zip:member` it was read from, and whether it is the known-good dump, found under another name by its content, or a different dump used anyway; filled in once the game has been started in this run, also written to `play.log` as a `roms` line), OS and version (Windows 10 or 11 and build, macOS version, the Linux distribution and kernel; session type and desktop on Linux), CPU model, threads and cores, RAM, graphics card (name, backend, device type, driver name and version string, PCI ids), present mode, displays (name, size, refresh, scale, position), window (size, fullscreen), audio device (rate, channels, buffer), controllers (name, GUID, USB ids, how the system names it, mapping), the cheats on now and any that were on earlier in the session (by name), and the save states loaded this session (a slot, the quick save, or Continue; none means the game ran from power-on), how it was started (RecompLauncher, Steam, AppImage, portable, Flatpak, `--game`; a terminal or another front end cannot be told from the inside), data folder kind and path, the `WGPU_*` variables |

Every text file has the home folder and the user name replaced with `~`
before it is written (View shows the result and how many places changed;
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
button counts while it is open; Esc or B leaves. **Add to report** ticks
`controllers.txt` for the report.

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
value now and the number of changes. An element the system reports as an
axis but gilrs delivered as a button (a wheel's pedal arriving as
`LeftTrigger2`) is marked as such. This is what a wheel or other
non-standard device sends, before any binding for it exists: wheels do not
drive the game yet.

**`--joy-dump [SECS]`** (`make joy-dump JOY_SECS=N`) is the same without the
player: it opens no game and no window, lists the devices and prints every
raw event (time, device, native code, gilrs name, value) for SECS seconds
(default 20, up to 3600), then the raw table. It takes no other arguments.
Move and press everything on the device, steering to both ends, each pedal
fully, every button, and attach the output to an issue.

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
`vf2`, ...). Such a game has **Quit reModel** in its Esc menu, and is
stopped cleanly by Steam's Exit game or a front end, with its records and
settings kept. Steam Deck: [steam-deck.md](steam-deck.md). Details: ["One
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
[steam-deck.md](steam-deck.md) has the steps. A game
started this way has **Quit reModel** in its menu, above Back to games.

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
built into the binary and decoded with `remodel-png`. `--fullscreen`
starts fullscreen (remembered, as `--rom` is), and `--interp` runs the
i960 on the interpreter in a build with recompiled code. `--no-idle-skip`
runs the games' idle loops instruction by instruction instead of
fast-forwarding through them (`docs/idle-skip.md`): the game is the same
either way, only slower.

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
Screen section of the menu's Picture page (and of System settings' Picture
page, for the defaults) adjusts the finished picture, 3D, 2D layers and HUD,
for the screen you play on (issue #3, "too bright"). Brightness, -5 to 5,
multiplies the light by 1 + 0.06 b. Gamma, 0.80 to 1.40 in steps of 0.05, is
out = in^gamma on 0 to 1: above 1 darkens the mid-tones, and black and
white stay put. Black level (Game's, Deeper = 32, Deepest = 64) takes that
many output levels off the bottom, out = max(0, v - k) * 255 / (255 - k),
for screens that lift black. They apply in that order (black level, gamma,
brightness), then clamp, in the compose pass (`crates/gpu/src/compose.wgsl`,
after the game's own black-level stretch), so they work with the CRT look on
or off and in photos; at the defaults the pass changes nothing and every
pixel is as before. They are the player's, not a style's: they are not part
of any preset and changing them leaves the style as it is, while they layer
like the picture's settings (system default, then the game's own). Under
the rows a strip of 16 grey steps shows the adjustment (computed with
the same formula): turn the black level up until the two darkest steps just
merge. Compare shows the arcade original without the adjustment on its
left side.

"Game's" is the game's own black, as corrected: some games build their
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
style leaves it as it is. The menu's Advanced page has it as its first
row, "Render resolution", listing the choices from the most lines to the
fewest ("67%", "Board ×1"); the focused row's help gives the size on the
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
the game's. The launcher's previews never use it. Nothing the game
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
dropped, its EEPROM and drive board are never read). How much there is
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

*Measured (2026-12-10, a private headless sway, `vcop` for 30 s, the game's
frame counter; no VRR and `adaptive_sync on` alike):* with the display at 60,
75, 120, 144, 165, 180 and 240 Hz the player ran 1,690 to 1,706 game frames
in 30 s and 57.6 a second between a 20 s and a 50 s run (144 Hz): the
arcade's 57.5. A headless sway gives the player no monitor (`refresh rate
unknown`), so these runs are all on the clock; the display-following path
(a monitor reported near 60 or 120 Hz) is covered by `counts_refreshes_gone`
only. The follow rule is `per_refresh`: 0.95 to 1.1 of 57.524 Hz per frame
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
starts again after an underrun (or at the start, or after a state load) at
one queue target, not two (`Queue::prime`): the target already holds the
longest recent redraw gap with headroom and two device periods, and a
second target was an overfill that the rate control drained at 1%, seconds
at +17 cents. A lone 300 ms stall (`REMODEL_TEST_STALL=300@40`) gives one
underrun and no second one at one target as at two, the queue back to
45 to 53 ms in the next status line either way; the two differ only in
the gap before sound resumes. `REMODEL_TEST_PRIME=N` sets the number of
targets, for measuring. Photo mode is not changed: it draws a cached
picture and does no GPU work to keep up. *Unconfirmed:* that this is what the
reporter on a real display saw.

What it did (60 Hz display, 1280x720 window, RTX 2080 Super, interpreted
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
or `--overlay off|compact|full` for one run. The menu and F7 save the
choice (`overlay`, `overlay_corner` in the settings file; an older file
without them is Off); `--overlay` is not saved. It is player-wide, not a
game's setting. It is drawn with the menu's look, translucent, in a top
corner of the window. There is no gamepad combo: every Select chord is taken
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
  Run-ahead N frames.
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

### Variable refresh

For a G-Sync, FreeSync or HDMI VRR display. **Off** by default: Esc menu >
Display > Variable refresh (saved as `vrr = true` in the settings file, which
an older file without it loads as Off), or `--vrr [on|off]` for one run
(`--vrr` alone is on; the flag is not saved). It is player-wide.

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

### Rumble

Off by default. The games with a force feedback wheel send it commands; with
`force_feedback = rumble` the player turns those into the rumble motors of the
gamepad that drives the cabinet (seat 1's pad, else the one last used), on
Linux and Windows through gilrs; macOS has no rumble there and the setting is
ignored (the `ff` startup line says so). It is set on the **Rumble** tab of
the Steering and rumble page ("Steering and rumble", below): in the launcher's
System settings > Steering and rumble for every game, or in a game with the
**Steering and rumble ›** button on its Controls page (Esc menu > Controls,
beside Controller check, or the **Change ›** button of the summary card under
the picture) for that game only (its title heads the page, and B goes back to
Controls); or with the keys in the
settings file (`play-settings.txt` in the data folder, or a game's own file)
or on the command line:

- **Rumble** (`force_feedback = off|rumble`, `--force-feedback`). A change
  applies at once, in a running game too. Like the page's other rows, a
  game can keep its own value.
- **Rumble strength** (`ff_gain = auto|0..100`, `--ff-gain`), the strength in
  percent: Auto, then 10% to 100% in tens (a value between, from the file, is
  kept until the row is stepped). `auto` is 70 times the controller family's
  multiplier (`FAMILY_GAINS` in `crates/play/src/ff.rs`, all 1.0 for now).
  Greyed while Rumble is off.
- **Test rumble**: half a second at the chosen strength on the pad that would
  get the game's rumble (seat 1's, else the one last used), with Rumble off
  too, so a pad can be tried first. While it runs the row reads "Rumbling...".
  It is the one rumble that plays with the menu open, and it stops when it
  ends.

Under the rows a line says which pad gets the rumble ("Rumble goes to NAME
(player 1)"), or that no connected controller can rumble (a keyboard, or a pad
without motors), and whether the game sends force feedback the player decodes
(or has no wheel, "so there is nothing to rumble"); with no game it is the pad
alone. On macOS the rows are greyed and the line says rumble is not available
there yet.

A change made in the menu replaces the command line's value for the rest of
the run, as on the other pages (the page does not mark a value the command
line gave).

gilrs' force feedback thread sends zero rumble to every pad 20 times a second
and can only be started when gilrs is built, so it is started when it is first
needed. When some setting (all games, a game's file, the command line) has
rumble on at start-up the player's own gilrs is built with it. Otherwise the
first need (Rumble turned on in a game, or Test rumble) builds a second gilrs
with force feedback that does nothing but rumble: the player's input, pad ids
and seats stay on the first, and the rumble pad is found in the second by name
and UUID. Once built, the second is kept until the player quits: gilrs 0.11 has
no way to stop its force feedback thread, and dropping the instance leaves the
thread running, so a rebuild would leak another. When no game wants rumble and
no test runs, the rumble effects are stopped and dropped but the thread keeps
sending zero rumble at 20 Hz to each pad. A player that never uses rumble
never builds it, so nothing is sent to a pad.

Games decoded: `stcc` and `indy500` (a level and a side each frame), `srallyc`
(same idea, other numbers) and `daytona` (short pulses, about 100 ms). Others
with the setting on print an `ff` line saying their commands are not decoded.
What each byte means on the real board is not confirmed, so which side a
force is on and how it should feel are guesses: tune with `--ff-log FILE`, a
line per game frame with a command (`frame raw=61 decoded=[0.14@-1] now=...
motors=strong/weak sink=pad|none|off`; it works with no pad, and with the
setting off `sink=off`). Rumble stops in the Esc menu, photo mode and the
launcher, when the game ends, on quitting and when the pad is disconnected.
A pad with no force feedback gets one `ff` line and no rumble. Not tried with
a real pad yet (see docs/force-feedback.md).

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
took 158 to 525 ms to draw on an Iris Xe and 363 to 449 ms on an RTX
A2000, and 8 to 41 and 14 to 32 ms with it (four rounds each). There is no pipeline cache file: wgpu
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

What it costs (Top Skater in a race, an 1800x1350 window, Ryzen 7 3700X and
RTX 2080 Super under `REMODEL_PRESENT=immediate`; ms of the draw thread per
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
`crt=60`, `look=comic`), `hash=N` hashes every Nth picture to compare two
builds, `warm=off` leaves the pipelines to the first draw that needs them
and `csv=FILE` keeps every frame.

GPU milliseconds a frame, frames 2400 to 3000 of the scripted runs, 1080p,
Default settings, on a laptop's Intel Iris Xe (a shared machine, whose GPU
clock moves with its load: compare the two columns, not the games), before and after the texture filter stopped
reading each texel's word twice (the same pictures, bit for bit):

| Game | Before: median | p99 | After: median | p99 |
|---|---|---|---|---|
| `daytona` | 9.8 | 14.6 | 6.2 | 8.7 |
| `zerogun` | 15.6 | 18.9 | 9.6 | 11.3 |
| `fvipers` (two runs) | 5.0, 8.9 | 10.7, 12.4 | 5.6, 5.6 | 7.3, 7.3 |

And by setting, `daytona` at 1080p unless said (the medians of 24 frames
from 2400): Default 6.1 (720p 3.0, 1440p 10.4, 4K 14.6), 75% internal
resolution 2.4, 50% 1.6, Sharp 5.3, the CRT screen 8.5, Smooth modern 12 to 14, Comic
15.5. So on an integrated GPU of this kind Default holds 60 at 1080p, Smooth
modern and Comic are at the limit, and a lower internal resolution is
what buys room. An RTX A2000 laptop GPU takes 0.6 ms for Default and 2.0
for Smooth modern or Comic. `make perf-check` measures the same on another
machine (`docs/usage.md`, "Performance check").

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
same thread as the emulation (a `--run-ahead 0` player run on an RTX
2080 Super, default window; the figure includes waiting for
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

The start screen, when no game is given, and from the menu's "Back to
games". It lists the games found in the ROM folder (never the sets that
aren't there) in one of two views, switched by the Carousel | Grid switch
in the top bar or LB and RB (Q and E), and kept in `play-settings.txt`
(`view = grid`) for next time.

The **carousel**: at the right the selected game's poster large, the next
games' beside it (the strip wraps round), at the left its name, what kind of
game it is (`genre` in the game's manifest, `crates/romset/src/games/`),
its board and year, and one line about the player and the game ("You left off
2 hours ago", "Played before" or "Not played yet"; under it, dim, how many
versions it has and "Link play, 2 to 8 machines" where the title links). There
are no buttons on the card: A, Enter or a click on the selected poster opens
the game's page (below). The game's live attract mode (below) plays dimmed
behind everything, its poster blurred until it does. The neon wireframe
floor (`crates/play/src/backdrop.wgsl`) lies under the posters.

The **grid**: every game as a poster with its name and genre; above them
filter chips (All; Recent, once something was played; and Racing, Fighting,
Shooting or Sports for each kind there is a game of: the manifest's `kind`),
a sort (Recently played, which puts the games played first, latest first,
then the rest A to Z; or A to Z), and at the foot "N of M games". The grid
doesn't run the preview. The carousel isn't filtered.

Both have the same top bar and hint bar. The top bar is the logo, the
**quick resume** pill (Y: the last game played, at its latest state:
the resume state, the quick save or a slot, whichever was written last, or
from the start if it has none; the pill says which and how long ago; a card
in the carousel, one line beside the logo in the grid) and the view switch.
The hint bar along the foot shows what each button does, the pad's chips
(Choose, A Open, Y Continue, LB RB View, and in the grid LT RT Filter) or, once
the keyboard was used, its keys (arrows, Enter, C, Q E, [ ]). Each entry can be
clicked. S, L and V (the pad's X and View) still open the page at Saves, Play
together and Version, and Tab (the menu button) the player's settings, but the
bar does not list them.

**The game page.** A, Enter or a click on the selected poster opens a full
page for the game; double-clicking a poster plays at once, and Y (C) continues
the last game from either screen. At the left is the live attract mode of the
chosen version in a frame (its poster, blurred behind, while the preview
loads, with how far it has got or why there is none); at the right the game's
genre, its name in the display face, and its facts (board, year, "Links 2 to
8", the chosen version), then the menu:

- **Play** (focused when the page opens, so a game is two presses away; its
  right side says which version it starts) starts the chosen version from
  power-on.
- **Version** (only for a title with more than one): radio rows of every
  version, with its label, a tag ("Hack", "Prototype") and a line about it.
  Choosing one returns to the main menu with Play focused, and the preview
  switches to that version's own attract mode.
- **Players** (only for a game with a second player's controls: Virtua Fighter 2,
  Dead or Alive, the light-gun games, ...): the Players screen for one cabinet,
  where the controllers take P1 and P2 ("Players", below).
- **Play together** (only for a title that links, the Link play games below):
  "On this screen" with 2, 3 or 4 players (each opens the Players screen for that
  many machines, whose Start plays), "Over the network" with Host a game
  and Join a game (the network panel's flows, "Network link play"), and the
  player name. Greyed out, "Not for this version", when the chosen version has
  link play off (its program has no link play, or its settings record has not
  been checked against the title's).
- **Saves**: the game's states (where you left off, the quick save, slots 1 to
  4, each with its thumbnail when it has one); choosing one starts the game
  from it. The main menu's row says how many there are.
- **Game settings**: Picture, Controls, Display, Sound, Speed and latency and
  Free play (for the games that have it). They open the Esc menu's own pages
  over the game page (the code and settings are the menu's, "The menu"); B or
  Esc there return to the game page. What a page shows is this game's own
  settings against the system's ("Game settings and the system's", below).
- **About this version** (only if there is something to say): what kind of
  release the version is (the variant's `kind`, and whether it is confirmed),
  whether link play works for it, and whether a texture pack made for the
  title carries over to it.

A, Enter or a click chooses a row, B or Esc goes back one level (to the main
menu with the row that opened the level focused), and from the main menu to the
games. The hint bar says A Select (Choose in a level), B Back (Back to games on
the main menu) and, on the main menu, Y Continue. The wheel scrolls a long
list. The network banner at the top of the home screen ("Sam is hosting Daytona
USA · 1/4", **Join**, key J) opens the page of that game and version at **Play
together** with the join to that host focused.

**Versions.** A title has one card however many releases of it are in the ROM
folder (docs/variants.md): the parent set, and its variants (another
revision, region, prototype, hack or board, each a thin manifest over its
parent's in `crates/romset/src/games/variants.rs`) whose chips are there.
A variant whose ROMs are missing is not listed. The card says how many
versions it has, and the page's Version list names every one (the parent by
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
either view. The grid itself doesn't run it. The preview's picture is
drawn when its game runs a frame, not on every refresh between them. When
the window loses focus, or after a minute with no key, mouse, touch or
gamepad input, the launcher rests: the preview pauses and goes quiet and
the launcher stops redrawing (but for twice a second, for what loads in
the background), until input or focus wakes it and the sound fades back
in. The network panel's lobby never rests. With nothing moving but the
backdrop (the grid, settings over the launcher, a carousel with no
preview playing), the launcher redraws 30 times a second rather than at
every refresh; input brings it back to full rate at once. The preview starts
from a save state at the manifest's `attract_frame` (the frame `remodel
shot` takes for the browser's game list), so it's live almost at once:
the chips and the state load on a thread of their own, then the machine is
built and the state loaded on the main thread (about 100 ms, the one
pause). The state is made the first time a game is previewed, by running
it headless from power-on to that frame with its sound boards and a fresh
EEPROM (never the player's), while the poster stays and says how far it has
got; it's kept as `<data dir>/<set>/preview-native.save` (or
`preview-chip.save` with the chip geometrizer), in the save state format,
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

**Settings** (the menu button, Tab, on the home screen, or the hint bar's
**System settings**) open **System settings**, in the same side panel as the
Esc menu (below, "The menu"): an index of **Folders**, **Picture**,
**Display**, **Motion**, **Sound**, **More**, **Steering and rumble** and
**Players**, and **Quit reModel**. Esc (B on a pad, or the hint bar's **Quit**) on the
home screen opens it with Quit reModel chosen: Enter quits, Esc again backs
out. They belong to no
game: Picture, Display, Motion, Sound and More are the same pages a game has
(the picture styles, and the rows that apply as set), but what they change is
the defaults every game starts from (the all-games layer, `play-settings.txt`).
The footer of each says which games keep their own values for it ("Every game
uses these." or "Top Skater keeps its own values for this page."), so a
default that doesn't seem to apply has an explanation.

- **Folders**: the ROM folder (`--rom`, remembered; the only place to change
  it once games are found), the **texture packs** folder and the **photos**
  folder. A, or a click, opens a text field with the path (`~/` is your home
  folder): Enter saves it, B or Esc cancels; an empty packs or photos folder
  is the default again. With a packs folder set, a game's pack is
  `<folder>/<set>/texpack/` (and a clone's falls back to its parent's, as
  before); with a photos folder, photo mode saves to `<folder>/<set>/`
  (`--texture-pack` and `--photo-dir` still win for a run). Without them
  nothing has moved: `<data dir>/<set>/texpack/` and the pictures folder's
  `reModel/<set>/`. A folder is saved as `packs_root` and `photos_root` in
  `play-settings.txt`. Changing a folder doesn't move what is in it. Folders
  are system-only; they are never a game's setting.
- **Steering and rumble**: the pad-wide tuning in four tabs (LB and RB, or a
  click, switch): **Steering** (Feel first, then its rows), **Pedals**,
  **Sticks** and **Rumble** ("Steering and rumble", below, and "Rumble"). From
  here the page sets the defaults for every game (its footer names the games
  that keep their own); the same page from a game's Controls page sets that game's
  alone. They are the same keys (`steer_feel`, `steer_dead`, `stick_sens`,
  `force_feedback`, ...), so a game that has tuned its own keeps them; button
  layouts are each game's own.
- **Players**: where who plays is chosen (a placeholder row, "Seats: P1
  keyboard, pads join by pressing a button", until seats exist).

B, Start or Esc close it. The game page's Game settings rows open a game's
pages directly (going back from one returns to the page rather than showing
this menu). The preview doesn't show the picture settings (it draws flat,
without anti-aliasing and the rest); they show in the game.

Settings come in layers, lowest first, as in the
browser build: the built-in defaults, the defaults for all games, the
game's own, then the command line (`--mix`, `--hud`, `--aspect`, `--bezel`,
`--exact`, `--smooth`, `--run-ahead`, `--aa`, `--render`, `--temporal`, `--stipple`, `--depth`, `--shading`, `--crease`, `--shading-fine`, `--shading-balance`, `--pack`, `--texture-pack`, `--tex-filter`, `--materials`, `--materials-relief`, `--bloom`, `--brightness`, `--gamma`, `--black-level`, `--geo`), which applies to that run only and is
never saved, unless a setting it gave is changed in the launcher or menu
(that change is then kept as any other). A layer keeps only what it sets. **System settings write the all-games layer,
and a game's settings pages (its page's Game settings, the Esc menu in play)
write that game's own layer, only where its value differs from the system's.**
There is no scope switch anywhere: anything changed during play applies to
that game alone, and to change a default, open System settings from the
launcher. Files from before (a `scope = game` line, a game file holding a
value equal to the system's) still load; the first is ignored, the second
shows as the system's value (a value equal to the system's is not "its own").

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

The 2D HUD's elements are groups of 8x8 tile cells at most one blank cell apart
(two rows for the vertical). On top of that, a line of text moves as one piece:
pieces at most three cell rows tall that have cells on one cell row, with at most
three blank cells between them there (the spaces of `CREDIT      0` or
`INSERT        COIN(S)`, which a game slides across the screen), are joined, and
the joined line goes by the third its centre is in, so its words are not pulled
apart when they fall in different thirds. A line across the whole screen has its
centre in the middle and stays put. A taller piece (two stacked lines, a gauge,
a frame) takes a word beside it only across at most two blank cells, and two
tall pieces never join. A table keeps its columns: when joining would leave two
pieces of one column (one above the other, overlapping across, at most three
blank rows apart) in different thirds although each alone was in the same
third, as in `daytona`'s ranking where a row scrolling in is cut short, those
joins are undone. A game's HUD split column (`daytona`'s POSITION box and speed
gauge) still parts pieces on either side of it.

**Continue.** Leaving a game (quitting, "Back to games", or starting
another) keeps a resume state, `<data dir>/<set>/saves/resume.save` (the
F5/F9 save format, sound boards included), unless it was a scripted
`--input` run. The carousel's line for the game says when it was left
(and Saves lists it first, "Where you left off"); the quick resume pill
(Y) picks the last game played up at its latest state: this one, the quick
save or a slot, whichever was written last. Play always starts from
power-on. The state is replaced the next time the game is left.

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
(the grid),
or the menu over a game, left from the pad:
`remodel-play --game topskatr --no-splash --no-sound --seconds 10 --nav start+select@3,down@3.5:3,left@7,accept@7.5 --shot out/back.png`.
`--frames N` ends the run when the game reaches frame N (it stops there),
so `--shot` pictures that frame: with `--input coin-start` the same frame
the CLI's `--capture` saves, for `gpu-check` to draw beside it.
It's drawn with egui (`crates/play/src/launcher.rs`; what it lists, the
filters, the sort and the quick resume are in `library.rs`), its layout,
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
depth, shading, bloom, the CRT and ink looks) apply to each view as they do
to a single game. Two players are side by side or stacked, as the
`link_layout` setting (the menu's Display tab, `--link-layout auto|side|stacked`)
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
row on the Advanced page, then **Pack in link play**; `--link-pack all|none|N,N..`):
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

**Controls.** Seat N plays machine N ("Players", below): P1 is the keyboard at
first, and gamepads take the next free seats in the order of their first button
press (that press is the join, not the game's: the first pad plays P2, and so on
up to the player count; the Players screen, opened from Play together before the
start or from the Esc menu, moves, swaps and frees seats). A pad that unplugs
frees its seat, and the same pad (by name and UUID) takes its seat again when it
is back. Each pad has its own gate (the Start and
Select menu chord, buttons held in the menu), the bindings are the game's
(the Controls page edits them for everyone: every machine is "player 1" of
its own cabinet, so coin, start, pedals and wheel are all per player), and
the menu follows the pad used last. `--link-keyboard off` keeps the
keyboard out of the seats for the run (it is not forgotten), so pads take the
seats from P1 (four pads for four
players, where P1 would otherwise be the keyboard). A seat nobody holds has
neutral controls. Scripted runs: `--input` is every player's script unless
`--input2`, `--input3` or `--input4` say another for that player.

**Sound.** Each machine's sound board runs on its own thread and its own audio
stream, mixed by the system. The `link_audio` setting (the menu's Sound tab,
`--link-audio`): **Player 1 loudest** (the default: P1 full, the others
at 30%, so a pass is heard and engines are not a wall of sound), **All equal**,
**Spread** (left to right in player order) and **Player 1 only** (the
others' sound boards don't run, the cheapest). Changing mode changes
levels at once and stops boards the new mode leaves out; one it adds is
there from the next start.

**Menu and states.** The Esc menu pauses every machine. A save, quick or in a
slot, holds the whole set: every machine's state and sound board, the
hub's and the board flags (`started`, `master`, which the machines' own state doesn't
carry), as a normal save file whose tail is the other machines' (so
`remodel link-run --save-at` and the player agree about what the set is);
loading it resumes the race exactly: the same inputs from there give the same
combined hash as an unbroken run. Reset game and Back to games keep the
player count.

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

The `free_play` setting (the menu's More tab and the launcher's game
settings, shown only for games that have the choice), `--free-play` and
`--no-free-play`: **Link play only** (the default: on in split-screen and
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

### What link play costs

Measured on the development machine (16 threads, RTX 2080 Super; the machine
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
the CRT look 3.7 to 5 / 80 MB; 4x, bloom, CRT and depth together 5.2 / 166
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

Who plays which seat, whatever the game: the seats P1 to P4, each held by a
device (the keyboard, or a gamepad), kept by the player between runs
(`seats.txt` in the data folder; code in `crates/play/src/seats.rs`, the screen
in `crates/play/src/launcher/players.rs`, the one-cabinet routing in
`cabinet.rs`). A seat is only ever held by one device, and a device by one
seat.

- The keyboard starts in P1. A gamepad is told apart by its name and gilrs'
  UUID, and a **known pad returns to the seat it had** when it is connected
  again (if that is free). A seat that was left stays free: nothing puts a
  pad or the keyboard back by itself.
- **Joining.** On the Players screen, and in a link game, the first button press
  of a pad that holds no seat takes the next free one (the seat it had if it is
  free); that press is the join, never the game's or the screen's. The
  keyboard, once it has left, comes back with **J** (to the selected seat if free)
  or a click on an empty seat. **Leaving** (Y, Delete) frees the selected seat
  and forgets who held it; **moving** (LB RB, Q E) swaps the selected seat's
  device with its neighbour's (or moves it to an empty seat). An unplugged pad frees its seat,
  but it is remembered there.
- **One cabinet** (a game with a second player's controls: `vf2`, `doa`,
  `fvipers`, `vstriker`, `schamp`, `lastbrnx`, `dynabb97`, `zerogun`, `pltkids`, `rchase2`,
  the light-gun games ...): seat N drives the game's player-N controls. The
  bindings stay the game's, one set (a keyboard layout and a pad layout, as the
  Controls page shows them, made for player 1): a seat's device reads that
  layout for its player, so player 2's buttons (named `punch2`, `start2`,
  `coin2`, `sw1_2` ... in the manifest, `seats::counterpart`) take the keys and
  pad buttons of player 1's counterparts, and player 1's are let go. A binding
  the player gave a player-2 button on the Controls page is kept for the seat
  that plays it. Coin 2 and Start 2 go with the pad's Select and Start in P2
  like P1's. With the seats as they start (the keyboard in P1, nobody else), the
  game takes the usual path, unchanged: the keyboard, and the pad last used
  with it, play P1, and a pad that holds no seat plays P1 too. A game with one
  player's controls ignores the seats.
- **Light guns.** The mouse aims the keyboard's seat's gun, and a pad aims its
  own seat's gun with its sticks (a crosshair per seat), fires with its fire
  button (the right trigger or A) and reloads with the left trigger or B.
- **Play together** on one screen: seat N plays machine N (P1 top left, ...);
  seats past the count are not played, and a seat nobody holds has neutral
  controls, its machine staying on the grid. `--link-keyboard off` keeps the
  keyboard out of the seats for that run without forgetting its seat.
- **Network play**: each host's seats are its own (a network game is one
  machine here: the seats are not read, as before).

The **Players screen** has a card per seat: the number in the seat's colour (P1
cyan, P2 red, P3 yellow, P4 green), the side of the cabinet ("Left side",
"Right side") or the machine ("Car 3 · bottom left"), and the device holding
it: the keyboard (with the game's keys), or the pad with its name and how it is
connected ("Wired", "Wireless · 80%"), and a lamp that lights while that device
is used (press a button to find which pad is whose). An empty seat is dashed
and says "Press a button on a controller". Under them a line says
"Ready." (or "1 of 2 seats held. A seat with no controller plays nothing.";
"3 of 4 seats held. Empty seats' cars stay on the grid."), and the button
starts the game: **Play**, or **Start, N players** for Play together (always as
many machines as were chosen); from the Esc menu it is **Done**. The hint bar:
LB RB (Q E) move my seat, Y (Delete) leave seat, A (Enter) play, B (Esc) back.
Left and right choose a seat, down the button. It is opened from the game page
(**Players** for a cabinet; each count under **Play together**) and from the Esc menu while
a game runs (a **Players** row, to swap who is P1 without leaving), and from System settings → Players → Seats (for the game selected on the launcher).

*Not checked by hand:* pads of several makes at once (the seat model and the
routing are tested with stand-ins, the screen headless; the lamps, joins and
unplugs with real pads, and a real window, are not).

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
players). `--net-players N` starts by itself once N players are in. The host
is player 1: CAR 1, the master, and the one whose settings everyone runs
(its own settings file for the store the game keeps them in: `eeprom.bin`, `io-settings.bin`
or `sram.bin`; Super GT 24h's coin settings are in `sram.bin` as well, and are sent too; a file that is missing, of the wrong size, another set's or version's record or
with a bad checksum is not used, and the session starts from the game's default settings, with a
line in the log saying so; for the EEPROM games the file is exactly 128 bytes with the game's header and a record the game keeps: its checksum right in every copy, or for Super GT 24h, whose test menu saves a changed setting under a stale sum that the game keeps, the marker word in the first copy; Super GT 24h and Over Rev share a header, so there another game's record is refused by its marker and checksums; a file the game never saved, all ones, is the defaults without a line).

**Joining.** `remodel-play --game srallyc --join 192.168.1.20:47890`, or the
game page's **Play together**, **Join a game**: type the host's address
(the port may be left out) and press Enter, or pick a host the panel found on
the network. The list merges two ways of finding hosts (see **Finding hosts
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
choosing it opens the join page already connecting to the host. The join list shows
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
level, `--name NAME` for one run. It defaults to the OS login name, else
"Player"; it is trimmed to printable characters, at most 16. The host's lobby
lists the players by name, the join list shows the host's, and the status line
and the leave notices use them ("Sam left - racing on"). Two
players with one name are shown "Sam" and "Sam (2)". Names are only shown: they
are not part of any machine's state or hash, so the same inputs still give the
same state hashes.

**What must match.** The same game (a variant is its own game: the same version of the title), the same ROM files (a hash over every chip the game loads, not the program alone, so a set with one other data or sound chip is refused), the same reModel version (the crate version) and protocol (5). A joiner
that does not match is refused with the reason. The host picks D, the link
delay, from the measured round trip (about one frame per 17 ms of one-way
delay, plus one): on a wired LAN 1 or 2, over Wi-Fi 3 to 5. That is where it
starts, not where it stays: with the host's **Input delay** setting on
**Automatic** (the default; the game's settings, More tab, "Input delay
(hosting)", or the launcher's game settings), the host watches how often frames
are held, by itself and by the other players (each reports its share), and
raises D when more than about a tenth of the frames over four seconds are held,
and lowers it again, one frame at a time, after a long calm spell (25 s, at
most 0.5% held), never below 2, never above 8, and slower to lower again after a
lowering that had to be undone. The host announces each change in its own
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
network. A held frame is tried again every half millisecond (a timer in
the player's event loop, nothing spins), so it runs when the record lands
rather than at the next redraw. The audio is not slowed by a hold shorter than
about 100 ms (6 frames): the sound queue, kept 58 to 80 ms deep in a network game
(below), absorbs it as far as it is deep, and only a longer hold, or a game that is slow with nothing held,
slows the pitch as it does in a single-player game
(`model2::pacing::Pace`, `sound::net_feed`). That forgiveness is for hiccups:
once the frames run over the last five seconds are under 97% of those due
(a machine ahead of the others, held at every boundary) the audio follows the
frames really made (`sound::NetFeed`), so the queue does not drain.

The queue's floor in a network game is adaptive (`sound::NetFloor`): it starts
at 58 ms, so sound cues sit closer to the picture than at the old fixed 80 ms,
and goes to 80 ms on an audio underrun or on a lockstep hold of more than 3
frames (holds that end between two redraws count, by the length the lockstep
measured). Trouble in the first 10 s of a session is left out (the game start
makes the machines wait for each other, and the audio device is starting up).
At the 58 ms base the first hold of roughly 60 to 100 ms after a quiet stretch can
therefore run the queue dry once; the floor then rises, and the next such hold is
absorbed. The floor stays at 80 ms for 60 s after the last trouble, then steps down by 10 ms
after each 30 s without one, back to 58 ms; it never goes below 58 or above 80 ms
(the redraw-gap rule, which raises the target to 150 ms at most, applies on top). The floor only
moves the queue's target, which the target follows over about half a second and
the rate control then nudges the queue to, so a change is a slow drift of the
pitch (a fraction of a percent), not a step. `--perf-log` (and `REMODEL_NET_LOG=1`)
prints an `audio floor` line at each change, with its cause, and one for trouble
left out at the start. `REMODEL_TEST_NET_AUDIO_MS=N` (test
only) fixes the floor at N ms and turns the adaptation off, to measure the choice
(a value that is not a number above 0 is reported and ignored).
Single-player games keep their 50 ms floor.

The pitch in a network game is limited further. A hold of 100 ms or more
is fed to the rate control as frames not run, and the pace it follows then
stays down for a second or more after the queue has refilled, which was heard
as a tape slowing (down to 650 to 800 cents low, with the queue over 250 ms
against a target of 70 to 77 ms). In a network game the pace is not followed
down while the queue is at or above its target, and it never pulls the pitch
down by more than about 100 cents, a semitone, plus the queue's own 1% trim
(`sound::NET_PITCH_CAP_CENTS`; picked by ear against 150 and 200 under
`wifi-spiky`). A hold deeper than the queue drains it, and it re-primes after
a short gap instead of sliding lower. Neither rule applies while the game is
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
not followed. Upward correction is as in a
single-player game, and single-player and same-screen link audio does
not take this path (a network game is never also a same-screen one).
`REMODEL_TEST_NET_PITCH_CAP_CENTS=N` (test only) sets another cap; 0 or `off`
turns both rules off, for the old behaviour. `--perf-log`'s pitch range
shows the effect.

**One clock.** Every machine in a network game paces on the exact arcade clock
(57.52 Hz), whatever its display, as with variable refresh or `--exact`: the
machines must make frames at one rate, and a machine following a 60 Hz display
would make them 4% faster than one on the exact clock, so it would wait on the
other at every frame. The
Automatic delay does not count a hold that runs on boundary after boundary (a
machine ahead of the others) as network trouble unless the pings say D is too
short, and does not count the first 300 boundaries (about 5 seconds)
(`docs/hw/link-board.md` section 12.7). On a 60 Hz display the exact clock
repeats a frame about every 24 refreshes (the usual judder of exact speed),
which is inherent to one clock for every machine.
Two machines on one clock keep a fixed offset between their frame times, so
the earlier one can wait for the other's records for much the same time at
most boundaries, indefinitely (a "held 100%" on a healthy link). When a
quarter of 60 boundaries waited, the machine moves its frame schedule later (again in a later window, while waits persist),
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
  "F7 for detail" ("Venom ahead · check its display or pacing"). With the
  overlay up it is only the cause, and absent while the link is fine, since
  the overlay shows the delay and the held share: with Full in the top
  corner the overlay is not in, with Compact under the Compact line. A
  boundary held for over a quarter second shows "Waiting for Venom" in
  yellow.
- *The Network section* of the Full overlay: five rows. The **verdict**
  with its dot; **Delay** (auto or fixed), in frames and ms, "(limit)" at the
  Automatic range's top; **Held, 10 s**: the boundaries that waited 1 ms or
  more, as a count of the last 575 (ten seconds) and a percent (yellow over
  10%, red over 30%), with a strip of them below, one column per
  boundary, taller for a longer hold (0 to 4 ms; red past a frame);
  **Round trip** with the 95th percentile; and a last row that names the
  machine the verdict is about: **Slow** (this machine or a peer, with its
  speed), **Ahead** (held share and lead in frames), **Network**, or **Others**
  (level, with the largest held share among the others) while the link is fine.
  In a window too small for the panel the histogram is left out.

The verdict (`netverdict::decide`, a function of numbers this machine has):
**Slow** is looked for first: when the session runs under 98.5% of the
arcade clock, the machine the others wait for is the one held least (this
one, unless it is held on over 10% and a peer is held less). Otherwise, with a
machine held on over 10% of its boundaries: the **network** if the round
trip's 95th percentile asks for a longer delay than is set; else the
machine held most that is **ahead** of the others (by 0.5 frames or more; the
lead is each machine's newest frame, a peer's corrected by half the round
trip, against the slowest, smoothed); else, over 30%, the network again
("Held on 40% of frames"). Nothing is said under those lines. A verdict
shows once it has held for 2 seconds. Nothing is shown for the first 575
boundaries (10 seconds): the windows it reads (the held share's ten
seconds, the speed's five, the peers' four) and two machines that started
apart settle in that time, and they are started again when it ends. A
machine held for a steady offset is not "ahead" while the schedule slip
(below) is correcting it or has just; a slow session or a link that asks for
more delay is still reported. With the other players gone there is no verdict
("Racing on alone"). The speed is the frames made over the last five seconds. A peer's held
share is what it reports in every data packet; its pacing is not known
here, so a peer that is ahead is named without a reason, and this machine's
own reads "check its pacing" (or "60 Hz display" when it follows a display,
which a network game does not now). **Not confirmed:** the wording, and the
"slow" and "network" lines, have no measured case yet; "ahead" is the
#45 case (a machine held on 95% of frames, 7 frames ahead).

`net.txt`: Help > Report a problem adds it to the zip of a network game,
ticked for every kind of report: the verdict, each machine's role, held
share, lead and round trip, this machine's speed, the delay and its changes
with what was known of why, holds by length and the longest twelve, the
audio, and the traffic (the resend timer's count says little above a
12 ms round trip: every record is sent again before its acknowledgement). Other
players are written P1 to P8 by host (this machine marked), and there are no
addresses. The logs (`play.log`, `--perf-log`) write the other players as P1
to P8 too, in the verdict, `delay` and leave lines. The counters are kept in every network game, without
`--perf-log`.

*Test hooks.* `REMODEL_NET_FAULTS=latency=5,jitter=10,loss=1,dup=0,seed=7` adds
`remodel link-net`'s faults to what the player sends; `remodel link-net --faults SPEC`
takes the same text. A delayed datagram is sent when the session next polls, so in
the player a delay is rounded up to the next poll (up to about a frame, 16 ms),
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
| `wifi-good`, `wifi-busy`, `wifi-bad`, `wifi-spiky`, `clean` | presets; later items override a preset's fields (`wifi-busy,seed=3,loss=2`) |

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
(a scan or power-save wake). `make link-net-test ONLY="wifi-presets wifi-phases"`
runs two sessions under them and requires the hashes to equal `link-run`'s.
`REMODEL_NET_DELAY=N` makes the host's D
that, whatever the round trip (it also turns the Automatic rule off for the session);
`REMODEL_NET_LOG=1` prints a `net` line a second with
the frame, D, the held share, the lead, the round trip and its 95th percentile,
the queue, the audio step, the underruns, the boundaries and holds, the pacing
and D's step (`--perf-log` prints it too, into the log file), a `netpeer` line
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
moved" line says how much has been slipped in all.

**What is off.** Smooth motion and run-ahead (as in same-screen link play),
texture packs' temporal parts, the bezel and photo mode as there, and
**save states, quick save/load, Continue and Reset game**: the machines
cannot be saved or reset alone (the menu says so). The session's settings
are the master's and nothing of your own (EEPROM, resume state) is written.
**Esc** opens the menu over the game, but a network game doesn't pause:
the game runs on underneath (the menu says "Menu", not "Paused") with your
controls let go while it is open, so nobody else's race is held up.

**When a player leaves.** The game goes on for the players left. A player
who quits (the Esc menu, closing the window), whose machine crashes or whose
connection goes silent for 5 seconds is "gone" (a machine not heard from at all since the game began gets 30 seconds, so a slow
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
leaving costs nothing of that kind.

**When it ends.** Only for a real error: if the machines' state checks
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
starts at `--delay`, or from the round trip), `--delay-plan F:D,...` (host)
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
settings byte changed after agreeing: the host refuses to start), `--leave-at F` (say goodbye at frame F and stop: the others go on), `--starve H:F` (hold this host's records from frame F back from host H, so the others must relay them when it leaves); `--realtime` holds the machine to 60 frames a second, so the stall counts are what a
player would see (otherwise the hosts run as fast as they can and wait for each other).
`make link-net-test` runs the whole set over loopback for both games
(clean, 5% loss with 50 ms jitter, a settings mismatch, a damaged record,
and, mid-race with two and with three hosts, a polite leave, a kill and the
host leaving, the others running on to the last frame) and checks every hash
against `link-run` (for a leave, `link-run --leave NODE:F` with the drop frame
F the survivors logged); it needs the ROMs.

## Keys

The player's own keys are the same for every game:

| Key | |
|---|---|
| Esc | menu (the game pauses while it's open) |
| F5, F9 | quick save, quick load (in photo mode, F5 saves the frame shown, also one scrubbed back to: `docs/photo-mode.md`, "Time") |
| F6 | the steering feel, or Direct and back (A/B; "Steering feel", below): a notice says which is on; kept for the game being played, not saved |
| F7 | the performance overlay: Off, Compact, Full, Off ("Performance overlay", below); saved |
| F8 | photo mode (docs/photo-mode.md): a dock along the bottom edge (tabs Camera, Time, Focus, Look, Effects, Frame; LB and RB switch them, Y hides it, the red shutter takes the photo, B leaves), never a panel over the picture |
| F11 | fullscreen |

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

Pads: the pad last used is the one the menu, the sticks and Start and Select follow. It
changes when another pad presses a button or moves a stick or trigger more than half way,
not on a stick that drifts or a motion sensor (a second, virtual device for the same pad,
which Steam Input can add, sent such events and took the controls from the pad being played).
The buttons of every other connected pad that holds no seat also play P1, beside the pad
in use, so a press on any of them reaches the game; their sticks do not steer.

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
| X | the operator menu: a toast says "Select+X again: operator menu (ends the game in progress)", and a second Select+X within about 3 seconds starts it (below, "Operator (test) menu") | the menu's Operator menu row |
| (nothing else) | Select tapped alone is the game's: the coin on most games' default bindings | |

A chord reaches the game as neither button: Select stays away from it until
it is released, so a chord never inserts a coin, however slowly the second
button follows (an extra second between them is fine). Select with Start is
the menu's chord and has always worked; the others are new. The same
shortcuts are listed on the Controls page's **Shortcuts** tab, after Pad and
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
Controls page. They show on the Controls
page like any other binding; a player who already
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
it from the Esc menu's **Operator menu** row (just after Reset game; select
it twice within four seconds), or hold Select and press X twice (the second
within about 3 seconds of the first). Either **ends the game in progress**:
the test menu is the cabinet's and the game stops being played. Greyed out
in a network game and in link play, where Select+X says so.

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
  their own test controls need (the table below).
- **B** ends the mode (so does **Esc**, on the keyboard). It also ends when the
  Esc menu opens, when the game is reset, and when the session ends (Back to
  games, a new game). The player does not try to detect the game leaving its
  test menu: B is the way out of the mode, and the test menu's own EXIT the
  way out of the menu.
- F1 and F2 work all the time, as before.

How each game's menu is moved, and what changes in operator mode (the data
is `crates/romset/src/operator.rs`):

| Games | Moves with | In operator mode |
|---|---|---|
| Most (33 of 34 open it with Test) | Service next, Test choose | d-pad down and A are Service and Test |
| `daytona`, `vcop`, `desert` | Service and Test, **and** their view buttons and Start | the same, and the pad's view buttons and Start pass through |
| `zerogun`, `pltkids` (the Psikyo program) | the stick and the fire button | no remap: the pad is the game's. The bar says "Move with the stick, choose with fire, B Done" |
| `bel` | Service and Test, but Test is only taken on some attract screens | as most; the bar adds "If nothing happens, try again from the title screen" |

*Unconfirmed:* that the other games behave as the first row says is from the
games' manifests and the operator-menu survey, not tested one by one: the
two checked in this player with scripted pad input are `topskatr` and
`daytona` (the test menu steps with d-pad down and A).

**What to leave alone** (it breaks the game for the player, and only a cabinet
needs it): GUN SETTING (calibration), LINK ID, LINK TYPE, NETWORK LINK
ATTRIBUTE and the cabinet type; the bar says so as its second line.

#### Factory settings

What the test menu changed is kept, so putting it back by hand means finding
each setting. **Factory settings** (the menu's More page, in a game and in the
launcher's game settings, last row; not in a network game) does it in one go.
Its help says: "Puts this game's own settings (its test menu: difficulty,
coins, calibration, records) back to as it left the factory and restarts it.
Save slots, controls and reModel's settings are kept; Continue for this game
is cleared." Select it, and "Press again: high scores and records are erased
too" shows; select it again within four seconds. The player then:

1. deletes the set's `eeprom.bin` and the file for settings kept outside the
   EEPROM (`io-settings.bin` for `daytona`, `desert`; `sram.bin`, the
   backup SRAM with the high scores, for every game), and the
   game's resume state (`saves/resume.save`). For link play it also deletes the
   linked sets' own files (`<set>-linkN/eeprom-I.bin` and their resume state);
2. with the game running, **drops the session without saving it** and starts
   the game from power-on, as Reset game does, so the new session reads no file
   and the game starts from its own defaults (and nothing writes the old
   settings back). The toast says "Factory settings restored";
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
it, for the native player and the browser alike; scripted `--input`
values are raw and not ramped. `daytona` has one (12 frames out, 6 back:
`docs/games/daytona.md`, "the handling"); the other games' keys are
switches.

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
remapped like any button: on the Controls page, move a stick to bind it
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
| view 1, view 2 | V, B | Y, A |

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
2's gun once the mouse has moved over the window, else player 1's. With seats taken on the
Players screen ("Players", above), each pad aims the gun of its own seat instead.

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

Esc opens the pause menu (and closes it again). The game stays on screen,
paused, with a small "Paused" pill at its top left, and the menu is a panel
docked on the right edge (380 points at 720p, scaled with the window like
the rest of the look), full height, over a soft shadow. Its header has the
game's name and the page's heading; its foot the button hints (A Select, B
Back, Esc Resume).

While the menu is open over a paused game the player keeps redrawing, a
frame per refresh like a game frame (the paused game frame drawn again with
the menu over it). It used to stop redrawing when nothing changed, and the
GPU rested: see "Frame pacing after a pause". Photo mode still stops
redrawing when nothing changes (`docs/photo-mode.md`).

The first page lists what to do: **Resume**, **Quick save** (F5), **Quick
load** (F9), **Save slots** (how many are used), **Photo mode** (F8:
`docs/photo-mode.md`; not in link play or a network game), **Cheats** (for a game whose poke table has cheats, saying how many are on: "1 on ›" or "off ›"; "Cheats", below; greyed in a network game, absent in link play), **Players** (for a game with more than one: the Players screen, to swap who is P1; not in a network game), **Reset game** (select it twice within four seconds:
the game starts again from power-on, keeping its EEPROM), **Operator menu**
(select it twice within four seconds: the pad walks the game's test menu, ending
the game in progress; "Operator (test) menu" above; greyed out in a network game and in link play) and **Back to
games** (above it, **Quit reModel** for a game started with `--game`). Under a small "SETTINGS" label come the settings, one level in,
each showing its value: **Picture** (the style), **Display** (the aspect,
"Fit the window" or "4:3"; opens the settings page on its Display tab, with
the HUD, bezel, fullscreen and performance overlay rows), **Controls** and **Sound and speed**
(the music level and run-ahead, exact speed or smooth; opens the settings
page on its Sound tab, with Speed and latency one tab along). The launcher's Settings aren't this page: they are System settings
(above). The version is at the foot of the list. The rows are 36 points high
and the page is built to fit 720 points with every optional row showing
(Photo mode, Cheats, Players, Quit reModel), so nothing scrolls at rest; a
unit test holds it to that.

Every list that can scroll keeps a little room round its rows, so the focus
ring is not cut at the edges, fades its top or bottom edge only where more of
it lies beyond, and scrolls the focused row fully into view. A settings page's
help line has up to four lines; its region is as tall as that page's longest
help, so it does not jump as the focus moves (a unit test holds every help line
to four lines at the panel's width, so detail belongs in this file). On a
game's pages the line about the system's settings has **Reset all to system**
beside it. The Advanced page's value column is as wide as its widest value.

From a gamepad: the d-pad or left stick moves between the buttons and rows
as they're laid out (repeating while held, as in the launcher), A presses
the one that glows cyan, left and right change a settings row, LB and RB
switch settings tabs, B or Select goes back one screen (from the pause menu
it resumes) and Start resumes from anywhere. The menu opens on Resume. The
keyboard does the same: the arrow keys, Enter or Space for A, Q and E
(or Tab and Shift+Tab) for the tabs, Backspace for B; Esc closes the whole
menu. The focus ring shows while the pad or those keys are in use, and the foot
shows the pad's buttons while the pad is. `crates/play/src/focus.rs` does
it for any egui page; the menu's tests (`menu.rs`) drive it with `Nav`s
headless. *Unconfirmed:* tested with synthetic and scripted (`--nav`)
events only, not yet with a real pad.

- **Save slots**: a page of its own with a card for the quick slot (F5/F9)
  and four more: a thumbnail of the game as it was (or "Empty"), the name,
  when it was saved ("Yesterday 21:08 · 14 h ago", in the computer's time
  zone where the platform tells it) and which reModel saved it and whether
  this version loads it. A click, or A, selects a card (the pad's focus
  then goes on to Load, or to Save here for an empty slot); **Load**,
  **Save here** and **Back** are at the foot. Quick save and Quick load on
  the first page, F5 and F9 do the same as the quick card. Saves and loads
  say so in a toast at the screen's bottom left. A save holds the whole
  machine, both sound boards included, so loading one resumes the sound
  exactly where it was. The one thing not saved is a replacement soundtrack
  voice that's playing (`docs/mods.md`). The thumbnails are described under
  "Files" below.
- **Cheats**: a page with one switch for each of the game's cheats, its
  name over a small line on what it does, and a note at the foot. Cheats
  come from the game's poke table (`crates/romset/src/games/pokes/GAME.txt`,
  a line with a last `|cheat: LABEL` field; the table's other lines are
  for tours only), found by running the game, and a game without such a
  line has no row. A cheat holds a value in the game's RAM, written before
  every frame as a tour's held `poke=` is; it never touches the game's
  settings or EEPROM, and nothing is shown over the game while one is on.
  Cheats are **off each time a game starts** (a new game, Reset game); the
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
- **Settings**, in tabs under the page's heading (the Motion tab's is
  "Speed and latency"; Picture, Display, Controls and Sound and speed are the
  pause page's own rows, and More is one tab away). Each row reads
  label over value, "◂ ▸" at its right: left and right
  change it (A or a click on the name steps on, round to the first), and a
  help line at the foot says what the row in focus, or under the
  pointer, does. A row that does nothing as things are set is left out, not
  greyed (anti-aliasing while temporal is on, temporal with the chip
  geometrizer or on a GPU that can't, the shading options with flat
  shading). For a game, every row says where its value comes from: the
  system's is dim with a **System** tag, the game's own is bright with its
  name beside it, a cyan dot at the row's left and "System: <value>" on the
  label's line. Changing a row makes it the game's own (and back to the
  system's value drops it again). **X** on the pad, or **Delete**, on an own
  row gives it back to the system ("Reset" in the foot's hints); the foot says
  "3 of Top Skater's settings differ from the system" (a picture style and
  what it sets count as one), with **Reset all to system** beside it on the
  same line, which drops them all.
  Under System settings the same rows are the defaults, and the foot says
  which games keep their own.
  - **Display**: the aspect (fit the window, the default, drawing the game
    wider than its frame from 4:3 to 32:9; or 4:3, `--aspect 4:3`), where
    the HUD goes on wide windows (shown for fit the window), the bezel
    (below; shown for 4:3, where there is art), fullscreen (as F11), and the
    performance overlay (Off, Compact, Full) with its corner ("Performance
    overlay", above; player-wide, as fullscreen is), and variable refresh
    ("Variable refresh", below; player-wide).
  - **Picture** is a page of its own, not a tab (below, "Picture styles").
  - **Motion**: exact arcade speed (57.524 frames per second) against the
    default of one game frame per display refresh at 60 or 120 Hz, which is
    4.3% fast but smooth; smooth motion (not with the chip); run-ahead
    (above; only up to the game's useful maximum, and not at all for a game
    with no lag to hide).
  - **Sound**: the effects (sound board) and music (DSB2 or DSB1) levels in
    dB; the default 8:-8 was set by ear (`docs/hw/sound.md`). Only a game
    with a separate music board has two levels: Top Skater (DSB2) and Sega
    Touring Car Championship (DSB1), with their clones. Every other game
    plays its music on the SCSP sound board along with its effects, where
    there is no separate music stream to scale, so its page has one
    **Volume** row (the effects level) and no Music row. The menu reads
    this from the game's manifest (`Game::has_music_board`: a music board
    CPU ROM), and the web settings panel does the same. The settings file
    and `--mix SFX:MUSIC` are unchanged; `music_db` is ignored by those games
    (issue #6).
  - **More**: the geometrizer (native or the game's chip, on the next
    start), texture filtering (of the texture pack's images, with the
    pack on) and, last, **Factory settings** (select it twice: the game's
    test-menu settings, records and Continue go back to how it left the
    factory; "Factory settings" above; not in a network game; the launcher's
    game settings have it too).

  **Picture styles.** The Picture page (the menu's Picture row) lists
  six cards, each a name, a small tag and one plain sentence: *Arcade
  original*, *Sharp*, *Smooth modern* (recommended), *CRT*, *Comic* and
  *Custom*.
  Choosing one applies it at once to the paused game beside the panel. The
  last line says where it is saved and what the system has ("Saved for Top
  Skater. The system uses Sharp."; in System settings "Saved as the default for
  every game", and which games keep their own style). A game's page has a
  **Use the system's picture** button above that line, to drop the game's own
  style and picture rows. *Compare* shows the paused picture twice, as the arcade
  original left of a vertical divider and as chosen right of it, with
  "Before" and "After" labels at the picture's top corners: drag the
  divider with the mouse, or move it with the pad's left and right (also
  from any card while Compare is on). The game is drawn twice (`draw::Compare`,
  `gpu::Renderer::with_quality` and `wipe`): the original into a kept
  picture, the chosen style into the window, and the original's part left
  of the divider copied over; the divider is limited to the part of the
  picture the panel doesn't cover. In the launcher there is no game picture, so
  the Compare row is dimmed, says "start a game to compare" and is no stop for the pad.
  Cost doubles while paused only; the
  texture pack, if on, shows on both sides. *Custom* is whatever Advanced
  made; choosing another style and then Custom again restores the last
  custom values (kept for the session, not in the files). *Advanced ›*
  opens a row for each picture setting, each "◀ value ▶" with a yellow dot
  where it differs from the style (or the style the Custom came from:
  "Custom (from Smooth modern)"), and only the focused row says what it does:
  Render resolution (always the first row; the picture's pixels, a share of
  them, or a multiple of the board's lines; no dot, as it is not a style's),
  Edge smoothing (multisampling; off while temporal smoothing is on),
  Temporal smoothing, Lighting (flat, smooth, per pixel), Glow (bloom),
  In-between frames (smooth motion; as before it does not make the style
  Custom), Wide screens (HUD placement, only a dot-free setting), Texture
  pack and CRT; under *More*: the depth buffer, see-through polygons,
  crease angle, brightness levels and balance, material maps and relief
  and texture filtering. Any picture row changed makes the style Custom;
  *Back to the style's values* returns to it. Some changes finish when the
  game runs again (smooth shading's exact lighting and temporal
  smoothing's motion data are recorded from frames the paused game does not
  run).

  **The Comic look** (`look` setting, off by default; the Comic style is
  Sharp with smooth lighting and the look on) draws ink outlines, the
  game's lighting in three flat bands and halftone dots in the shadows
  (docs/enhancements.md, "Looks"), with no pack on any game. With the pack
  on and a `look.txt` in it (or in the game's data folder) that file is the
  look: it is read again within half a second of an edit, so a person or an
  agent editing it sees the picture change in the running game. Advanced
  shows *Comic look* and, with it on, a row for each parameter; a change
  applies at once and is kept as `look_tuning` over the file's value
  (*Look tuning: Reset* goes back to the file). Needs the GPU path; the
  look is not in photo mode or the Compare "before" picture. For agents:
  `make look-render` draws captured frames with a look and parameters
  (docs/texture-packs.md, "Looks").

  **The CRT look** (`crt` setting, 0 to 100, off by default and in every
  other style; the CRT style is Sharp with 60) is a pass over the finished
  picture (`crates/gpu/src/crt.wgsl`), not the bezel or menu, and changes
  nothing the machine does. It draws one scanline for each of the game's
  384 lines at any output size (a line's brightness a gaussian across it,
  wider where brighter), a stripe mask staggered on alternate lines, a
  little glow from bright parts, a soft vignette and a very slight barrel
  curve, all scaling with the strength; the lines and mask fade out under
  about 2 output pixels a game line (a window under 770 pixels tall), where they
  would only beat against the pixel grid. `--crt off|N` sets it for a run.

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
- **Controls**: remap the game's keys and gamepad bindings, below.
- **Quit reModel** (only in a game started with `--game`, until the
  launcher has been shown): quit straight from the game, keeping its EEPROM
  and a resume state as Back to games does; for a shortcut or a Steam Deck
  entry, where the launcher would be a detour.
- **Back to games**: leave the game for the launcher (keeping a resume
  state for Continue). The launcher lists the supported sets in the ROM
  folder, read as MAME keeps them (`<set>.zip` or a `<set>/` folder; a game
  whose chips are there under other names or layouts is listed too,
  `docs/usage.md`, "ROM folder layouts"), one card
  a title, and a supported variant is a version of its parent's card when its
  chips are in the parent's (`overrevb` in `overrev.zip`, `topskatrj` in
  `topskatr.zip`'s `topskatrj/` folder). With none found, it says where
  it looked and a ROM folder can be typed in. The ROM folder defaults to
  `rom/` in the source tree (or wherever the current directory has a
  `rom/` folder), else to `roms/` beside the settings
  (`~/.local/share/remodel/roms` on Linux), created on first run; `--rom` changes
  it (and is remembered).

### The look

`crates/play/src/theme.rs` is the player's shared look, laid out at 1280x720
logical points and scaled by the window's height (`theme::scale`: 1.0 at
720, a floor of 0.85, so a 4K screen and a small laptop window share one
layout). It holds the palette (background `#04060b`, cyan `#22e5ff`, blue,
red, yellow, green), the type (Inter for text, body 16 and never under 14
points at 720p; Exo 2 Black Italic in capitals for headings), egui's style,
and the pieces screens are built from: the panel, the menu row, the
segmented control, the button-hint chips (coloured face-button circles, a
"≡" chip for Start, grey chips for keys), the focus ring (a 4 point cyan
outline with a faint fill, and a left bar on menu rows) and the toasts.

Toasts are the corner notices (bottom left): a short queue, each a card with
a status dot (green done, yellow warning, red error) that fades after 2.5 s.
Errors (`Menu::error`) stay until a click on them or the menu opening;
`Menu::notify` and `Menu::warn` are the other two levels.

The fonts are in `crates/play/assets/fonts/` with their licences: Inter 4.1
Regular, SemiBold and Bold (rsms/inter) and Exo 2 Black Italic
(NDISCOVER/Exo-2.0), static TrueType because egui doesn't instance variable
fonts. Both are SIL OFL 1.1, and `make dist` copies the licences into
`THIRD-PARTY-NOTICES.txt`.

### Catalogue

`--catalogue` (or the **Catalogue** setting: Esc menu, More page; off by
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

## Remapping

The Esc menu's **Controls** page (from the launcher's Settings too, for
the selected game) is a side panel with the game's actions, and over the
paused game beside it a picture of the device and, under it, a summary card:
the steering feel (for a game with a steering input) and rumble, with a
**Change** button that opens the Steering and rumble page. It is the Picture
page's layout.

**The actions.** Each row is one input of the game with its bindings as
chips, for the device chosen at the top: **Pad**, **Keyboard**, or for a
driving game **Wheel** and for a light-gun game **Gun** (the game's own
controls: both devices' bindings). LB and RB (or Q and E, or a click)
switch device. A (or a click on the row) waits for a key, a pad button or,
for an axis, a stick or trigger, and puts it in place of the row's first
binding on that device; a click on one chip replaces that one; **X** (or the
**+** on a hovered row) adds another (an input can have several); **Y** (or
**×**) clears the device's bindings from the row, and on an empty row that
differs from the game's own, brings them back (as a hovered row's **Reset**
does). "Reset to the game's defaults" (it asks twice) puts every binding
and the tuning back. Esc cancels waiting for a key, as does the pad's Guide
button, or waiting 10 seconds (a pad's other buttons all bind). A dot
marks a row changed from the game's own. Analog inputs (a wheel, pedals, a
ski angle) have three rows: the axis (move a stick the way that should read
as `+`, which binds it inverted if that's left or up, or press a trigger;
X or **Flip** inverts it, Y leaves it with none), and the keys or buttons
that hold it at full `−` and `+` (Left and Right for a wheel, as before).
Light-gun games keep the mouse as the gun; their trigger and reload keys
are rows like any other, and so are the buttons that fire and reload the
gamepad's crosshair (pad buttons only). Inputs the manifest leaves unbound
(the second coin slot, test, service, player 2 in `doa`) are behind "Show
unbound inputs".

**The picture.** The pad (drawn with its sticks offset, or side by side
and with PlayStation button names when gilrs's name or vendor for the
connected pad looks like Sony's; a button on the picture's corner chooses
by hand), the wheel and pedals, the gun, or the keyboard, with each part
this game uses labelled beside it with a leader line, and the focused
action's parts glowing (its bindings are in the line under the picture).
The art is `crates/play/assets/controls/` (original, with its prompts in
its README); the parts' places are in `menu/figure.rs`. Actions the
wheel or gun has no part for are listed under it, and keys off the
picture's main block (the numeric pad's) aren't pictured but are in the
action rows.

**Conflicts.** A key or button bound to two inputs is allowed (both get
it) but marked: its chip turns yellow and the row says "also Jump tail",
the footer says some are doubled, and binding one raises a notice ("Z is
also Jump tail"), except where the manifest itself binds it so
(`skisuprg`'s two ski angles share the arrows on purpose). The player's own
keys (Esc, F5, F6, F7, F8, F9, F11) can't be bound: pressing one while it waits
says so and waits for another.

**Steering and rumble.** The summary card under the picture says "Steering
feel Smooth" (only for a game with a steering input) and "Rumble On · Auto
(70%)" or "Rumble Off"; its **Change ›** button, and the **Steering and
rumble ›** button in the footer beside Controller check, open the page for
this game (B comes back to Controls). Its four tabs, LB and RB between them:

- **Steering**: **Feel** first (Direct, Smooth, Arcade, Custom; left and right
  step, A cycles), a line on what the chosen feel does, the live **Stick** (raw)
  and **Game gets** bars, then the rows the feel uses: Direct shows **Dead
  zone** (0 to 40%), **Sensitivity** (50 to 150%), **Curve** (Linear; Fine, a
  little finer than Linear around the middle; Gentle, which counts small
  movements for less; Quick, for more) and **Smoothing**; Custom adds **Turn
  in** and **Return**; Smooth and Arcade show none (their numbers are fixed).
- **Pedals**: **Pedal dead zone**, **sensitivity** and **curve**, with live
  bars for the game's pedals (Gas, Brake) after the tuning.
- **Sticks**: the same three rows for any other stick (aiming, flying).
- **Rumble**: Rumble, Rumble strength, Test rumble and the status line
  ("Rumble", above).

A game without that kind of input says so on its tab ("Daytona USA has no
sticks to tune") and the rows keep their values. The page edits the game's
settings; from System settings (no game) it edits the defaults every game
starts from, and its live bars read the left stick and the two triggers.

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
per-game keys, as the Picture page's settings are (for the game on its
Controls page's Change button; for every game in System settings, Steering and
rumble), and is kept with the settings as `steer_dead`, `steer_sens`, `steer_curve`,
`steer_smooth`, `stick_dead`, `stick_sens`, `stick_curve` and `pedal_dead`, `pedal_sens`,
`pedal_curve`; a settings file without the `steer_` keys gets the steering
defaults. **Steering smoothing.** A pad stick wanders by a percent or two when held
still, and a game that points its wheels at the wheel's position every frame
(`daytona`) turns that into car twitch. The Steering tab's fourth row,
**Smoothing** (Off, Light, Medium, Strong; Light by default; `steer_smooth`,
per game, with the system's as its default, like the rest), runs a One Euro filter (Casiez,
Roussel and Vogel, CHI 2012) on each steering stick past the tuning above: an
adaptive low-pass whose cutoff is `min_cutoff + beta * speed`, so a still stick
is smoothed hard and a fast move hardly at all. It runs once per emulated
frame with a fixed time step of one frame, so the same inputs give the same
output, and its state is dropped on starting a game, loading a state and
leaving the menu. It reads pad sticks only: keys and their ramps, scripted
`--input` (so the bench hashes) and the sticks of games that aim are not
touched. The Steering tab's "Game gets" bar is its output.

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

**Steering feel.** The Steering tab of the Steering and rumble page has a **Feel**
row at the top (the Controls page's summary card names the choice): **Direct**, **Smooth**, **Arcade** or
**Custom** (`steer_feel`, per game with the system's as its default, like the
rest; Smooth when the key is missing: the default from 0.20.0, chosen in a
playtest, so a settings file that never set it now reads as Smooth).
It shapes pad sticks only: a wheel, the keys and their ramps, and every other
analog input are not touched, and a scripted `--input`, a recording and the bench
hashes hold the game's final value, which the feel does not change.

- **Direct** is how steering read before 0.20.0: the rows below it (dead zone,
  sensitivity, curve, smoothing), nothing else.
- **Smooth** and **Arcade** fix the numbers (the rows are hidden): a 5% dead
  zone, the Fine curve, Light smoothing, a **rate limit** and the **skip of the
  game's dead band**. The rate limit moves the steering toward where the stick
  points by at most 1/N of the full travel a frame, separately turning in (away
  from centre) and returning; a move smaller than a step goes straight through,
  so there is no lag added to a small correction, and across the centre the way
  back is spent first. Smooth takes 10 frames to full lock and 6 back to
  centre (170 ms and 100 ms, near the key ramp Daytona already uses); Arcade
  16 and 8, a wheel that has to be turned.
- **Custom** shows the same rows as Direct (dead zone, sensitivity, curve,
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

Under Feel and its one-line description, the live bars show the **Stick** (raw)
and what the **Game gets** (past the filter, the rates and the skip) as the
stick moves, so the shaping is visible. A game with no steering input says so
there, and Feel changes nothing in it.

**A/B.** F6 (or **Select + B** on a pad) flips the game between its feel and
Direct, with a notice ("Steering: Smooth", "Steering: Direct"), to feel the
difference mid-game. It is a switch for the game being played: it does not
change the saved feel, and the next game, or the same one started again, starts
with the saved feel. With Direct saved there is nothing to flip to and the notice
says where to choose. The keys are listed on the Controls page's Shortcuts tab.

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
`--game` for a game) writes one CSV line per game frame while a gamepad is
used: `frame` and, for each of the four sticks (`lx`, `ly`, `rx`, `ry`), the
raw reading, the tuned one (the steering tuning on an axis that steers in
this game, else the stick one) and the smoothed one (empty on an axis that
doesn't steer). **Hold the stick still for 5 seconds, then steer**, then
quit. The summary printed at exit gives, per stick, the mean and standard
deviation of the raw reading while it is near rest (|raw| under 15%) and the
largest offset from zero seen there, and for a steering stick the rms of the
smoothed reading at those frames. A pad whose rest sd is under about 0.3%
doesn't need smoothing; 1% or more is shaky. Nothing is written while the menu
is open or for keys, and frames are counted from the game's start.

Bindings are always the game's own: a
different game has other actions, so there is nothing for the system to
share.

Changes apply at once and are kept per game in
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

## Bezels

With the 4:3 aspect in a wider window, the game's bezel fills the sides:
original cabinet-style artwork, one per game (`assets/bezels/README.md`;
a clone uses its parent's), as tall as the picture and centred on it. It's
on by default (Display, "Bezel", or `--bezel off`). A wide view draws the
game there instead, so it shows no bezel, nor does a window 4:3 or taller.
Every bezel is built into the binary (`crates/play/build.rs` embeds each
`assets/bezels/<set>.webp`, decoded with `image-webp`) and drawn with egui
under the menu (`crates/play/src/bezel.rs`). It's only drawn: emulation,
the HUD and the light guns don't see it, and the area beside the picture
still counts as off the screen.

`--shot FILE` (with `--seconds`) draws the last frame as a 1920x1080 window
would show it, bezel included, to a PNG: for checking without looking at
the window, e.g.
`remodel-play --game hotd --aspect 4:3 --no-sound --seconds 20 --input coin-start --shot out/hotd.png`.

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
hot-block list; `cache/rom-sha1.tsv`, the ROM hash cache, unless
`REMODEL_ROM_CACHE` says otherwise). With no ROM folder chosen it looks in
`<data>/roms`. Without the variable nothing changes. The player has no
update check, so there is nothing for `RECOMPLAUNCHER=1` to turn off.
Only the graphics driver's own shader cache is written elsewhere (by the
driver, under the user's cache folder).

- `play-settings.txt`: the settings, as `key = value` lines: the ROM
  folder, the texture packs and photos folders (`packs_root`, `photos_root`,
  when chosen in System settings), the games played (most recent first),
  fullscreen, the version chosen of each title
  (`version.<title> = <set>`), `show_hacks`, and the system's game settings
  (the defaults for all games). An old `scope` line is ignored.
- `<set>/settings.txt`: the game's own settings, only where they differ
  from those for all games.

  A game setting whose value doesn't parse, in either file, is ignored
  with a warning on the terminal (the setting falls back to the next
  layer down, or its default).

  Starting a game prints a `settings` line on the terminal: every game
  setting that isn't the built-in default, with where it came from (all
  games, this game, the command line), and the two files read; changing
  one in the launcher or menu prints what changed and where it was saved:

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
  copy the player's output on to where it was going. Each says what it is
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
  watchdog work, `REMODEL_TEST_HANG=main:5` (or `draw:5`, `audio:5`) makes
  that thread sleep 5 s once, a few seconds into a game.
- `reports/report-GAME-YYYYMMDD-HHMMSS.zip`: what Help > Report a problem saved (above, ["Reporting a problem"](#reporting-a-problem)); never deleted by the player.
- `<set>/controls.txt`: the game's remapped controls, only what differs
  from its manifest (above, "Remapping").
- `<set>/eeprom.bin`: the game's EEPROM (settings, records), written on quit or on switching games.
- `<set>/io-settings.bin` (`daytona`, `desert`: the 128-byte settings record on the I/O board) and `<set>/sram.bin` (every game: the 16 KB backup SRAM, with the high scores and best times of the games that keep them there, and for `vcop`, `vcop2`, `vf2`, `fvipers`, `schamp`, `vstriker`, `von`, `sgt24h` their settings): what those games keep outside the EEPROM, written at the same times and only if the game changed them, read at power-on (above, "Operator (test) menu"). Delete them with `eeprom.bin` to start from the defaults, or use **Factory settings** on the menu's More page, which does so and restarts the game.
- `<set>/saves/quick.save`, `slot1.save` ...: save states, zlib-compressed,
  about 1.2 MB each. They only load into the same program ROMs, and carry
  a format number and the reModel version that wrote them (docs/usage.md,
  "Versions and releases"): a state from a newer format is refused with a
  message in the menu.
  `resume.save` is the one Continue loads.
- `<set>/saves/quick.png`, `slot1.png` ...: the slot's thumbnail, beside its
  state: 224x168 (4:3), drawn from the machine as the state is saved (the
  game's own frame, without bezel or menu, anti-aliased by multisampling
  where temporal anti-aliasing is on), encoded on its own thread so a save
  doesn't wait for it. It is made only by the player, never read by the
  emulator: the state file and its hash are the same with or without it,
  and a state without one (saved by an older reModel, or a frame that
  couldn't be drawn) shows "No preview". The slots page reads them when it
  opens. Delete freely.
- `<set>/preview-native.save` (`-chip` with the chip geometrizer): the
  launcher's attract mode preview state.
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
  translated on background threads and interpreted until ready.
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
- One tile for each title in `romset`, starting
  `remodel-play --rom FOLDER --game ID`; a title's versions stay inside its
  tile (the player's version chooser picks the set). A title whose own set
  isn't in the folder but a version of it is starts that version (the one
  chosen, else the first).
- `{data}` is `RECOMPLAUNCHER_DATA` (see "Files"). Each set's saves, EEPROM,
  settings and controls are what the launcher backs up; `play-settings.txt`
  is its settings file (`fullscreen` is the one setting it shows), and
  `photos/` and the log are its folders.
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
  or `on`. (The player writes the file back as plain `key = value` lines
  when a setting changes; sections and comments are not kept.)

## Settings stress

A user reported that the player "can lock up when changing settings"
(2026-12), with nothing more to go on. `--stress-settings SEED[:MS]` and
`make settings-stress` are the hunt for it: every MS milliseconds (default
250), from 4 s into a run, the player makes one change the way the menu
would, from SEED so a run that hung can be repeated: one to three picture
and pacing settings at once (wide, bezel, HUD placement, exact, smooth
motion, run-ahead 0 to 3, anti-aliasing, render resolution, temporal, stipple, depth buffer,
shading, crease, finer levels, brightness balance, texture pack and
filtering, materials, bloom, CRT, look, the mix), a whole picture style,
the surface and views at a size (from 1x1 to 3440x1440), fullscreen on or
off, or the Esc menu open or closed. Each change is a `stress N at S s:`
line in the log, beside the `settings` line the menu would write, and the
changes are saved (in the run's own profile, never yours).
`tools/settings-stress.sh` runs each of `GAMES` (default srallyc daytona
topskatr vf2 vcop2 lastbrnx) with each of `SEEDS` for `SECS` seconds in a
clean profile, and calls a run that makes no change for `STALL` seconds
(20) a hang: it keeps the log and every thread's stack in `STRESS_OUT`
(default `out/scratch/settings-stress`), then stops the run. Windows open
briefly (and fullscreen on and off): it is not for a machine in use.
`GAMES=launcher` runs the game list instead, moved along by `--nav`, so
the previews draw with each change; `SOUND=1` keeps the sound on.

*Result (2026-12-06, an RTX 2080 SUPER on NVIDIA's Vulkan driver, Hyprland on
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
(Inter and Exo 2, SIL OFL 1.1). The version is the workspace's from Cargo plus
`git describe`. It runs the i960 on the interpreter only: recompiled code is
derived from the game's ROMs, so the target builds from the checkout's own
workspace (in its own `target/dist`), never the generated one in
`out/recomp/`, checks that it linked the empty `crates/recomp` stub, and
refuses `RECOMP=1`.

Unpacked anywhere outside the source tree, it keeps its files in the
data folder (above) and looks for sets in `roms/` there; with none
found it opens the launcher, where another ROM folder can be typed in.
