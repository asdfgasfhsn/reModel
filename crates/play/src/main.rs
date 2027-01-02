//! remodel-play: Model 2 games in a native window.
//!
//! The main thread runs the window (winit), input, the board model and the
//! menu (egui, over the game). Drawing (the GPU renderer, presented with
//! vsync) runs on the draw thread, from a copy of the frame, alongside the
//! next frame's emulation (`draw`; on the main thread with
//! `--no-overlap`). The geometrizer runs on its own thread (the board
//! model's default) and the sound boards on another (`sound`), playing
//! through the system's audio API.
//!
//! Pacing: with a display near the game's 57.524 Hz (60 Hz, or 120 Hz at
//! one game frame per two refreshes) the game runs exactly one frame per
//! refresh, so motion is perfectly even; that's 4.3% fast at 60 Hz, and the
//! audio is resampled to match. With exact speed, or other refresh rates,
//! frames follow a steady clock at 57.524 per second instead. Either way
//! the audio queue corrects the drift between the clocks by stretching the
//! audio by at most 1% (inaudible), never by stalling the game. When the
//! game persistently runs below full speed the audio follows the frames it
//! actually runs (`model2::pacing::Pace`), so it slows with it instead of
//! running dry.
//!
//! The logo shows for two seconds at startup, fading out over the game
//! booting underneath (`splash`). With no game given, the launcher opens
//! (`launcher`): the games one at a time or as a wall of posters, the
//! selected one's attract mode live (`preview`) over a wireframe backdrop
//! (`backdrop`), its settings and saves, and a quick resume of the game last
//! played. Esc opens the menu (and pauses): save
//! states, sound mix, display, back to the games. Settings persist
//! (`settings`). Beside a 4:3 picture in a wider window, the game's bezel
//! (`bezel`). With the texture pack setting on, replacement textures come
//! from the game's pack directory, decoded in the background (`pack`).

mod ahead;
mod args;
mod art;
mod backdrop;
mod bezel_frame;
mod bezel_light;
mod cabinet;
mod cabset;
mod cheats;
mod controls;
mod draw;
mod drawing;
mod factory;
mod ff;
mod figure;
mod first_walk;
mod focus;
mod folders;
mod glow;
mod gpustart;
mod gputime;
mod gunborder;
mod gundump;
mod hints;
mod horizon;
mod inputcheck;
mod jitlist;
mod joy;
mod joydump;
mod kit;
mod launcher;
mod library;
mod link;
mod linktags;
mod live;
mod log;
mod look;
mod lost;
mod m3;
mod menu;
mod menusound;
mod netpage;
mod netplay;
#[cfg(test)]
mod netsim;
mod netverdict;
mod opened;
mod operator;
mod overlay;
mod own_cover;
mod pacing;
mod pack;
mod pad;
mod padhub;
mod pages;
mod perf;
mod perfcheck;
mod photo;
mod players;
mod playtime;
mod power;
mod preview;
mod preview_window;
mod rec;
#[cfg(test)]
mod recomplauncher;
mod report;
mod saves;
mod settings;
mod shortcuts;
mod sight;
mod sound;
mod splash;
mod stage;
mod starting;
mod steer;
mod sticklog;
mod stress;
mod surround;
mod surround_gpu;
mod sync;
mod theme;
mod thumbs;
mod titled;
mod tooslow;
mod watch;
mod wheel_force;

use crate::shortcuts::Shortcut;
use gilrs::Gilrs;
use model2::pacing::{FPS, MAX_CATCH_UP};
use settings::{GameSettings, Settings, Source, KEYS};
use sound::Sound;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

const USAGE: &str = "\
usage: remodel-play [options] [FILE]
       remodel-play --model3 SET [PARENT...] [options]   (remodel-play-m3)

  FILE               a set's zip, 7z or folder (roms/daytona.zip): start
                     that game, with the folder it is in as the ROM
                     folder for this run only
  -V, --version      print the version and exit
  --game ID          start this set straight away (default: the launcher,
                     to choose one)
  --scene NAME       with --game: start from the saved scene NAME (`remodel
                     scene make NAME` keeps it; `scene list` names them), as
                     loading a save state does (docs/play.md, \"Scenes\")
  --rom DIR          ROM folder: MAME sets as zips or folders (default: the
                     last one used; else rom in the reModel source tree,
                     or roms in the data folder anywhere else: see
                     README.txt)
  --mix SFX:MUSIC    sound board and music board gains in dB (default 8:-8)
  --no-sound         don't run the sound boards
  --hud center|edges wide windows: keep the HUD centred, or move each HUD
                     element to the nearest screen edge (default edges)
  --aspect fit|4:3|16:9
                     fit the window, drawing the game wider than its frame
                     (the default), keep its 4:3 picture, or draw it at 16:9
                     (up to the window's shape, centred in a wider one, with
                     the bezel and the glow beside it)
  --bezel auto|off|FILE
                     the game's bezel: your frame from the bezels folder
                     (by set, kind, board), else the built-in art beside a
                     4:3 picture; off; one file in that folder; or a
                     built-in frame ('built-in: NAME')
                     (default auto; on is auto)
  --bezel-wide follow|made|frame|hide
                     a frame for a picture shaped unlike its window: the
                     window widened to the picture by the frame's marked
                     spans (follow; a frame without them is as made),
                     the art as made, a plain frame, or none
                     (default follow; stretch is read as follow)
  --bezel-fill auto|dark|spill|wings
                     what fills the sides of a display wider than the frame
                     can widen to: dark, the game's spill,
                     or the frame's wing pictures (default auto: the frame's own `wide`)
  --edge-glow auto|on|off the game's own picture carried outwards as light behind
                     any frame (default auto: the layers
                     a frame itself asks for)
  --lighting auto|off|subtle|cabinet|showroom
                     how strongly the frame is lit
                     by the game's picture: glow, room light, shadow;
                     Cabinet adds reflection and glare (default: the
                     frame's own suggestion, else subtle)
  --overlay off|compact|full
                     the performance overlay over the game: frame rate,
                     speed, display mode; full adds a frame-time graph,
                     a histogram and the audio's state. F7 cycles it
                     (docs/play.md, \"Performance overlay\")
  --players N        link play: N machines of the game (2 to 4, where the
                     game can) linked on one screen; everything plays P1
                     until players join on the Players screen (the menu;
                     docs/play.md, \"Players\")
  --input2 S .. --input4 S
                     link play: scripted inputs for players 2 to 4
                     (--input is player 1's, and everyone's without their own)
  --link-layout auto|side|stacked
                     link play: two players side by side or stacked (default
                     auto: whichever gives each picture more room)
  --link-pack all|none|N,N..
                     link play: which views draw the texture pack (default all;
                     2 is the second view only; docs/play.md, \"Link play\")
  --free-play        start with the game's own FREE PLAY coin setting (games that
  --no-free-play     have one; the default is on in link play, off in a single
                     game, where a Model 3 game's is its Coins setting;
                     docs/play.md, \"Free play\")
  --link-audio p1|mix|pan|p1only
                     link play: whose sound you hear: player 1's machine
                     loudest (default), all equal, spread left to right,
                     or player 1's only (the others' sound boards off)
  --link-keyboard on|off
                     link play: whether the keyboard plays P1 (default on);
                     off, the keyboard does not play
  --host [PORT]      network link play with --game: host a session on this
                     machine (default port 47890; the lobby shows its
                     address) and wait for the other machines
                     (docs/play.md, \"Network link play\")
  --join HOST:PORT   network link play with --game: join the host there
  --net-players N    with --host: start when N players (this one included)
                     have joined, without pressing Start
  --net-delay sharp|smooth
                     with --host, the input delay Automatic: how D follows
                     the network. sharp (default): D covers the lateness of
                     95 records in 100 over about 10 s, never above 5, and
                     comes down once the last 5 s have fitted a lower D
                     for 2 s; spikes beyond
                     are short holds. smooth: 99 in 100, up to 8, and comes
                     down after 30 s calm. Every player uses the host's
                     (docs/play.md, \"Network link play\")
  --name NAME        network link play: the name the other players see, for
                     this run (default: the one set on the launcher's Link
                     play page, \"Player\" until changed); at most 16 characters
  --interp           run the i960 on the interpreter even if this build
                     has recompiled code
  --no-jit           don't use the JIT (the default runs the game's code
                     translated to this machine's as it runs, docs/jit.md,
                     on background workers, with the blocks it translated
                     kept per game and translated again at boot); the
                     recompiled code if this build has it, else the
                     interpreter (--jit is accepted and changes nothing)
  --jit-warm         a game with no hot-block list yet gets
                     one from a quiet run in the background (coin and
                     start, no window or sound), for its next boot
  --catalogue [on|off]
                     observe the game into the catalogue as it is played
                     (the Catalogue setting): every distinct texture, tile
                     pattern, 2D layout and object it shows, and the
                     texture RAM it loads, sampled every 60 frames and when
                     the screen changes, the work done off the game's
                     thread (docs/play.md, \"Catalogue\")
  --catalogue-dir D  where (default out/GAME/catalogue, or the data
                     folder's GAME/catalogue)
  --catalogue-every N  frames between samples (default 60)
  --gpu-backend B    the graphics API: dx12, vulkan, gl or metal (default:
                     the system's best; the WGPU_BACKEND variable does the
                     same). Try another if the player dies at startup
  --joy-dump [SECS]  open no game: list the controllers (name, usb id, uuid,
                     mapping) and print every raw event with its native
                     code and value for SECS seconds (default 20), for a
                     wheel or other device that cannot be bound. It must
                     be the only argument (docs/play.md, \"Controller
                     check\")
  --joy-replay FILE  play a --joy-dump's output as if its controllers were
                     connected here, from the start of the player: to try
                     a wheel nobody has at hand. A dump from another
                     system works; its bindings are this one's to make
  --gun-dump [SECS]  open no game: a full-screen window that asks for a few
                     shots with each light gun and writes what every
                     mouse-like device sends to gun-dump.txt in the data
                     folder, for SECS seconds at most (default 180). It
                     must be the only argument, but for `--shot FILE`
                     after it: save its first frame with a mark as a PNG
                     (docs/play.md, \"Controller check\")
  --perf-log [FILE]  print a line for each redraw that took longer to
                     emulate than its frames' share of real time, with
                     what the JITs did in it, and for each that came over
                     1.5 refreshes after the one before, where the time
                     went; frame times and the late redraws summed up on
                     leaving the game (docs/play.md, Slowdowns). The
                     lines are also written to FILE, by default
                     <data>/perf/GAME-YYYYMMDD-HHMMSS.log (the last 20
                     kept); the path is printed at the start and the end
  --perf-check [FILE] an unattended performance check of this machine, about
                     seven minutes: a few games played by themselves and
                     the picture settings timed, in one file to send back.
                     It must be the first argument; --perf-check --help
                     lists its options (docs/usage.md, \"Performance
                     check\")
  --start-from W     with --game, start from where the game was left
                     (`resume`, Continue), the quick save (`quick`) or save
                     slot N (`slot3`) instead of power-on; the default is
                     power-on. Recordings (--record) keep that state
  --record [NAME]    record the game, played from power-on or --start-from
                     a state, as a text file
                     NAME.rmrec in <data>/GAME/recordings/ (default name
                     GAME-YYYYMMDD-HHMMSS; a path with a / is used as it is):
                     the input bytes each frame ran with and a state hash
                     every --hash-every N frames (default 600), so `remodel
                     replay NAME.rmrec` can check the game plays out the same.
                     Turns --perf-log on, to NAME.perf.log; keeps your EEPROM
                     as NAME.eeprom if it is not the factory one. Not with
                     run-ahead or link play (refused); a Model 3 set's are in
                     <data>/model3/SET/recordings/; the states it starts
                     from and loads are kept beside it (docs/replay.md)
  --replay FILE      play a recording (--record) back in the player, with its
                     presentation and pacing, so a stall can be reproduced
                     without playing by hand: the game, EEPROM, start state,
                     inputs, cheats and loaded states are the recording's,
                     your controls are ignored, and the menu, settings and
                     window events it holds are made as the menu would. Turns
                     --perf-log on, to NAME.live-STAMP.perf.log beside it.
                     Every state hash in it is checked as the replay goes:
                     a wrong one is printed and the run exits 1 at its end.
                     Changes settings, so it wants a data folder of its own
                     (`make replay-live` makes one; XDG_DATA_HOME=DIR, or
                     --replay-here for this folder). Not with run-ahead or
                     link play (docs/replay.md)
  --events frame|wall  with --replay, when the recorded menu, settings and
                     window events happen: at the game frame they were
                     recorded at (default; the pause of an open menu is
                     skipped), or at the same time after the first frame
                     (wall: a 2 s menu is 2 s; --replay-timing is the same)
  --present M        the present mode: fifo (vsync, waits for the
                     compositor), mailbox or immediate (do not wait; for
                     telling a slow compositor from a slow GPU), or auto
                     (default: vsync). Where the surface offers it; the
                     REMODEL_PRESENT variable does the same, this wins
                     (docs/play.md, Slowdowns)
  --no-idle-skip     run the game's idle loops instruction by instruction
                     instead of skipping through them (same game, slower;
                     docs/idle-skip.md)
  --no-overlap       draw each frame on the main thread after emulating
                     it, instead of on the draw thread alongside the next
                     frame's emulation (for comparison; docs/play.md, \"The
                     frame loop\")
  --geo native|chip  the geometrizer: the native implementation where there
                     is one for the program the game uploads (the default;
                     docs/hw/geometrizer-2b.md, geometrizer-2c.md), or the
                     game's program on its chip, the 2B SHARC or 2C TGP
                     (`sharc` and `tgp` name it too)
  --smooth on|off    smooth motion: on a display faster than the game's
                     57.5 Hz, draw in-between frames, the 3D geometry
                     interpolated between the last two game frames (one
                     game frame, about 17 ms, of extra latency; the native
                     geometrizer only; docs/play.md). Default off
  --run-ahead N      run-ahead: show the game N frames (0 to 3) ahead of
                     where it is, which takes up to N frames of the game's
                     own input lag away (each game's is in docs/games/),
                     for N more emulated frames each frame; dropped if
                     the machine can't keep up (docs/play.md). Default 0
  --aa off|4|8       anti-aliasing: multisample the 3D layer (4 or 8 samples
                     a pixel, 8 where the GPU has it; docs/enhancements.md).
                     Default off, the original look
  --temporal off|on|taa|75|67|50
                     temporal anti-aliasing: each frame's 3D layer drawn
                     at a slightly different sub-pixel offset and blended
                     with the frames before along the motion; on (or taa)
                     at the render resolution (--render), a percentage to
                     draw it at that share and upscale (50 to 100, as
                     --render does). Turns multisampling (--aa) off and
                     smooth motion's recording on (not its in-betweens);
                     the native geometrizer only (docs/play.md). Default
                     off
  --render screen|75|67|50|board1|board2|...
                     how many pixels the 3D layer is drawn with, scaled up
                     to the picture (the HUD, text and menus stay at the
                     screen's size): the screen's own, a share of it
                     (scaled up smoothly), or the board's 384 lines times
                     1 to 9 (scaled up with square, sharp pixels). With
                     --temporal, the temporal upscaler does the scaling
                     (50% or more). Default screen (docs/play.md)
  --stipple blend|keep
                     with --temporal: draw the games' checkerboard (screen
                     door) translucency as an even 50% blend, or keep the
                     pattern (where the picture is big enough to hold it).
                     Default blend
  --depth on|off     a depth buffer for the 3D layer, from each vertex's
                     1/z, instead of the game's draw order: intersecting
                     and mis-sorted polygons come out right (HUD windows
                     stay on top; docs/enhancements.md). Default off
  --shading flat|vertex|pixel
                     smooth shading: flat is the game's own, one
                     brightness a polygon; vertex blends brightness across
                     curved surfaces (the game's own lighting worked out
                     at each corner, faces meeting at more than the
                     crease angle keep their edge); pixel works the
                     game's lighting out for every pixel (with --geo
                     chip: drawn as vertex; docs/play.md). Default flat
  --crease auto|N    smooth shading's crease angle in degrees, 0 to 180
                     (0: nothing smoothed); auto is the game's own
                     (40 unless its rules say otherwise). Default auto
  --shading-fine on|off
                     with --shading: blend the two colour levels around
                     each lit pixel's brightness instead of the game's 64
                     levels, so large smooth surfaces don't band (never
                     outside the polygon's colour). Default off
  --shading-balance on|off
                     with --shading: keep each smooth surface's mean
                     brightness the game's (one offset per surface); off
                     uses the game's formula at the smoothed normals
                     alone, so bumpy surfaces come out brighter. Default on
  --pack on|off      the game's texture pack: replacement textures from
                     texpack/ in the game's folder beside its saves (a
                     version of a game uses its parent's if it has none;
                     docs/texture-packs.md). Default off
  --texture-pack DIR use the texture pack in DIR, for every game this run
                     (turns --pack on)
  --tex-filter off|mip|2|4|8|16
                     filtering of texture pack images: off (as they are),
                     mipmaps, or mipmaps and anisotropic filtering up to 2
                     to 16 times where the GPU has it. Default off
  --materials on|off the texture pack's material maps (normal maps): the
                     surfaces' bumps and grooves lit by the game's own
                     lights. Needs --pack, a pack with maps and the native
                     geometrizer (no effect with --geo chip); works with
                     any --shading (docs/texture-packs.md). Default off
  --materials-relief off|S
                     with --materials: relief at strength S (0.1 to 8),
                     the bumps' light change relative to the surface's
                     brightness (shows on fully lit scenery too), or off
                     for the faithful rule (the map's normal in the game's
                     own lighting sum: little shows where the game lights
                     to full). Default 2
  --bloom off|N      bloom: the 3D layer's bright parts glow, N percent
                     strong (1 to 100; 25 light, 50 medium, 100 strong).
                     The HUD and tile layers are left out, it works with
                     any anti-aliasing and is GPU only. Default off
  --look on|off      the Comic look: ink outlines, bands of light and
                     halftone dots (the look.txt of the pack or the game's
                     data folder, else the built-in one). Default off
  --brightness N     screen brightness, -5 to 5: light times 1 + 0.06 N.
                     Over the whole picture, whatever the style. Default 0
  --gamma X          screen gamma, 0.80 to 1.40 in steps of 0.05: above 1
                     darkens the mid-tones, black and white stay. Default 1
  --black-level 0|32|64
                     takes that many output levels off the bottom for
                     deeper blacks (0 the game's, 32 deeper, 64 deepest)
  --table-black on|off
                     take the floor off the 3D colours where the game's own
                     colour tables are a clean ramp over one (vf2, fvipers:
                     about 64 of 255), so their black is black. Default on;
                     off draws the tables as they are
  --trigger-flash on|off
                     the white frame Virtua Cop, Virtua Cop 2 and The House
                     of the Dead show on a shot. Off shows the scene instead;
                     the game runs the same. Default on
  --side-panels on|off
                     Behind Enemy Lines' metal border carried on to the sides
                     of a wide picture. Off is 4:3 unless a shape is chosen.
                     Default on
  --shader NAME      the screen filter over the finished picture: off,
                     arcade-crt, studio-crt, lines-only or game-pixels
  --crt off|N        older form of --shader: any strength is arcade-crt
  --exact            run at the arcade's exact 57.524 frames per second
                     (default: one frame per display refresh when the
                     refresh is 60 or 120 Hz, which is 4.3% fast but smooth)
  --fullscreen       start full screen (a new install does)
  --windowed         start in a window
  --vrr [on|off]     variable refresh (G-Sync, FreeSync): present each game
                     frame once, as it is made, at the exact speed, so the
                     display follows the game; for this run, and the
                     Display tab saves it (docs/play.md, \"Variable refresh\")
  --seconds N        quit after N seconds (for timing runs)
  --frames N         quit when the game reaches frame N (the game stops
                     there; with --shot, a picture of that frame, to set
                     beside the CLI's of the same frame; exits 1 when
                     the game can't start)
  --no-splash        don't show the logo at startup
  --input SCRIPT     scripted inputs, as for `remodel run` (for timing runs),
                     e.g. coin-start (the game's own coin-up and start)
  --shot FILE        with --seconds or --frames: at the end, draw the last
                     frame (the game, bezel included, or the launcher) as
                     a window would show it to a PNG
  --shot-frames DIR[:FROM]
                     with --fast and --frames: a --shot of every game frame
                     from FROM (default 0) to DIR/NNNNNN.png, the surround
                     easing by the game's time; for clips (ffmpeg -framerate
                     57.5 -i DIR/%06d.png ...)
  --shot-size WxH[@S] the --shot window's size in pixels (default 1920x1080)
                     and its display scaling (e.g. 3840x2160@2)
  --stress-settings SEED[:MS]
                     for a hunt for lock-ups: every MS milliseconds (default
                     250) change picture settings, picture styles, the
                     window's size, fullscreen and the menu as the menu
                     would, from SEED (docs/play.md, \"Settings stress\")
  --nav LIST         scripted gamepad input, for checking with --shot:
                     NAME@SECONDS, comma separated; names left, right, up,
                     down (the d-pad), accept (A), back (B), continue (Y),
                     saves (X), settings (the menu button), prev, next
                     (shoulders), lt, rt (triggers), start, select, guide; a+b
                     presses both, @S:H holds them H seconds
  --photo-history N  photo mode's time scrub keeps the last N seconds of
                     the game to go back through (save states every
                     second and the inputs between, compressed on another
                     thread; 0: none, photo mode then freezes two frames
                     on). Default 10
  --photo LIST       scripted photo mode, for checking: at game frame F,
                     open it, set KEY=VALUE..., take a photo, close it:
                     F[:KEY=VALUE,...], sessions separated by ; (keys in
                     docs/photo-mode.md, e.g. 1500:orbit=30,dof=1,res=4k)
  --photo-dir DIR    where photos go (default: reModel/<set>/ in your
                     pictures folder)
  --fast             for checking (with --frames, --input, --photo): run
                     the game as fast as it goes, drawing nothing (a
                     hidden window gets about a redraw a second)
  --record-tour FILE write the inputs you play as a tour line (LABEL|LENGTH|INPUT,
                     docs/uplift-studio.md, \"Tours\") when you quit: LABEL is the
                     file's name; play from power-on (not Continue) so it
                     replays; with `remodel tour run --tours FILE`
  --stick-log FILE   what the gamepad's sticks read, a CSV line a game
                     frame (raw, tuned, smoothed; then the triggers), a
                     Model 3 set's too, and at exit how noisy
                     each stick is at rest: hold it still for 5 s, then
                     steer (docs/play.md, Measuring a pad)
  --sound-log FILE   every byte the game sends its sound boards, a line
                     each: the set, the game frame, the bus cycle and
                     the byte in hex (control-register writes marked
                     ctl), to see whether a sound or music command was
                     sent when one is missing (docs/play.md, Slowdowns)
  --force-feedback off|rumble
                     controller rumble from the game's force feedback
                     commands (off by default; docs/force-feedback.md)
  --ff-gain auto|N   the rumble's strength in percent (auto: by the
                     controller's family)
  --ff-log FILE      a line a game frame that has a force feedback
                     command: the bytes, what they decode to and the
                     motor magnitudes (for tuning; works with no pad)
  --wheel-force off|on
                     force feedback to a steering wheel in indy500 (and
                     the previews turned on in Settings),
                     over the wheel's own setting (off by default; needs
                     its turning range and the push test; experimental;
                     F10 stops it; docs/wheel-force.md)
  --wheel-force-test
                     the push test of the wheel that steers indy500, from
                     the terminal (first argument; no game, no window)
  --pack-log FILE    for checking a texture pack: for each frame drawn,
                     every texture, tile pattern and region looked up in
                     the pack and whether its replacement or the original
                     was drawn, and why (`remodel pack-flicker FILE`
                     reports what alternates; docs/texture-packs.md,
                     \"Flicker\")
  --pack-fixes LIST  which stabilisations of the pack's replacements are on:
                     all (default), none, or surface, hold, regions,
                     preload separated by commas (to compare runs)
  --frame-log FILE   for checking: each picture presented, read back and
                     hashed, a line each: the shown machine's frame, game
                     or ahead (run-ahead's machine), -late if drawn with
                     the frame before's polygons, the hash. Slow; keeps
                     run-ahead on when the game falls behind

The on|off options (--smooth, --depth, --shading-fine, --shading-balance,
--pack, --materials) also work bare, as on.

The game's settings (mix, HUD, aspect, bezel, speed, smooth motion,
run-ahead, anti-aliasing, temporal anti-aliasing and stipple, depth buffer,
shading, crease, finer levels and brightness balance, texture pack and
filtering, material maps and their rule, bloom, geometrizer) given here are for this run only, over the
defaults for all games and the game's own, which the menu (from the launcher
too) keeps.
--rom, --fullscreen and --windowed are remembered.

keys: Esc menu (pause), F5 quick save, F9 quick load, F8 photo mode, F11
fullscreen. The
game's controls depend on the game (docs/play.md); C coins up and arrows
steer. Gamepads work too: Guide, or Start and Select together, opens the
menu. Settings, Controls remaps them per game.
";

/// The game's HUD windows, a bit each: smooth shading leaves them flat
/// (`gpu::Renderer::set_light_rules`).
fn hud_mask(game: &romset::Game) -> u64 {
    model2::light::window_mask(game.hud_windows)
}

/// How long print's ground takes to step aside and back, in seconds.
const PRINT_STEP: f64 = 0.18;

/// What is left of a fade `total` long, `elapsed` into it: 1 falling to 0
/// (and below, once it is over).
fn fade_left(elapsed: Duration, total: Duration) -> f32 {
    1.0 - elapsed.as_secs_f32() / total.as_secs_f32()
}
use surround::session::ASPECTS;
/// The launcher's preview plays this much quieter than the game.
const PREVIEW_DB: f32 = -9.0;
/// The preview's sound fades in over this, its picture out over `FADE_OUT`.
const SOUND_FADE: Duration = Duration::from_millis(1200);
/// The launcher rests (its preview pauses and goes quiet, and it stops
/// redrawing but for `MENU_HEARTBEAT`) after this long with no input, or as
/// soon as the window loses focus; input or focus wakes it.
const LAUNCHER_REST: Duration = Duration::from_secs(60);
/// The launcher with nothing moving but its backdrop (the Library, settings
/// over it, or a game with no preview playing) redraws this often
/// rather than at every refresh; input wakes it at once.
const LAUNCHER_CALM: Duration = Duration::from_micros(33_333);
/// How long until the launcher's next redraw while it is idle: the heartbeat
/// at rest; else when egui asks (`repaint`), and no later than the backdrop's
/// next step, which a horizon that has stopped (`still`) does not take.
fn idle_gap(rested: bool, still: bool, repaint: Duration) -> Duration {
    match (rested, still) {
        (true, _) => MENU_HEARTBEAT,
        (false, true) => repaint.min(MENU_HEARTBEAT),
        (false, false) => repaint.min(LAUNCHER_CALM),
    }
}

/// Frames run in one redraw to catch up with the game's time (the least
/// the player's pacing allows; `model2::pacing::MAX_CATCH_UP` bounds it).
const CATCH_UP: u32 = 2;

// A network game's frames are not run here but by its pacer (`linknet::NetPacer`), on a timer
// from the event loop (`about_to_wait`): rc6's joiner, whose redraws came 50 ms apart, ran at
// 62% when frames ran only on redraws.

/// `REMODEL_TEST_REDRAW_MS=N` (test only): redraws come at least N ms apart, as a display or
/// compositor that slows down on a still picture would make them.
fn test_redraw_gap() -> Option<Duration> {
    test_ms("REMODEL_TEST_REDRAW_MS")
}

/// A test hook's milliseconds (a number above 0), once read.
fn test_ms(var: &'static str) -> Option<Duration> {
    static MS: std::sync::Mutex<Vec<(&str, Option<Duration>)>> = std::sync::Mutex::new(Vec::new());
    let mut m = MS.lock().unwrap();
    if let Some(v) = m.iter().find(|v| v.0 == var) {
        return v.1;
    }
    let d = std::env::var(var)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|ms| Duration::from_secs_f64(ms / 1000.0));
    m.push((var, d));
    d
}

/// `REMODEL_TEST_NET_PAUSE=SECS@AT[,SECS@AT...]` (test only): a network game is paused SECS
/// seconds from AT seconds after the player started (`net_paused_now`), as if a player had
/// paused it; the races' way to pause, since no player action pauses a network game.
fn test_net_pauses() -> &'static [(f64, f64)] {
    static P: std::sync::OnceLock<Vec<(f64, f64)>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let v = std::env::var("REMODEL_TEST_NET_PAUSE").unwrap_or_default();
        parse_net_pauses(&v).unwrap_or_else(|| {
            eprintln!("REMODEL_TEST_NET_PAUSE={v}: want SECS@AT[,SECS@AT...]; no pause");
            Vec::new()
        })
    })
}

/// `SECS@AT[,SECS@AT...]` as (from, to) seconds; None if malformed (empty: no pause).
fn parse_net_pauses(v: &str) -> Option<Vec<(f64, f64)>> {
    v.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (secs, at) = p.trim().split_once('@')?;
            let (secs, at) = (secs.parse::<f64>().ok()?, at.parse::<f64>().ok()?);
            (secs.is_finite() && at.is_finite() && secs > 0.0 && at >= 0.0).then_some((at, at + secs))
        })
        .collect()
}

/// `t` s falls within one of the pauses.
fn in_net_pause(pauses: &[(f64, f64)], t: f64) -> bool {
    pauses.iter().any(|&(from, to)| from <= t && t < to)
}

/// `REMODEL_TEST_EMU_MS=N` (test only): every game frame costs N ms more to emulate (the main
/// thread waits that long before it runs), as a slower computer's would.
fn test_emu_cost() -> Option<Duration> {
    test_ms("REMODEL_TEST_EMU_MS")
}

/// `REMODEL_TEST_BLOCK_MS=N` (test only): every redraw that draws holds the main thread N ms
/// more, as a draw hand-over that waits for the GPU would.
fn test_block() -> Option<Duration> {
    test_ms("REMODEL_TEST_BLOCK_MS")
}

/// Frames due but not run (`CATCH_UP`) that the next redraw runs on top of
/// its own. The display's presents come in bursts after a stall (a late
/// one, then the ones queued behind it a millisecond apart), and dropping
/// the frames of a three-refresh gap cost a frame each time: 83% speed
/// and a falling pitch with a stall every few refreshes.
const OWED_MAX: u64 = 2;

/// Draws in a row that panicked before the player gives up and quits
/// (rather than show a frozen window).
const DRAW_FAILURES_TO_QUIT: u32 = 120;
/// An idle menu over a paused game redraws this often anyway, to show
/// what finished in the background (a texture pack loading, a look built).
const MENU_HEARTBEAT: Duration = Duration::from_millis(500);

/// How long the launcher waits before it tries to draw again after `misses`
/// redraws in a row found the window hidden; None: at once (a miss or two may
/// be a hitch of a window that shows). A few times a second at most, but for
/// one that is `working` (the network panel, a game being started), whose
/// work runs on its redraws.
fn unseen_gap(misses: u32, working: bool) -> Option<Duration> {
    (misses >= photo::QUIET_REDRAWS).then_some(if working { photo::IDLE_POLL } else { MENU_HEARTBEAT })
}

/// When the redraw after one at `now` may run, `period` apart: from the time
/// `last` was to run and not from `now`, so timers that fire late don't add
/// up; from `now` once a whole period behind.
fn next_try(last: Option<Instant>, now: Instant, period: Duration) -> Instant {
    last.map(|l| l + period).filter(|at| now < *at).unwrap_or(now + period)
}

/// The key that switches full screen, as the player's texts name it. A Mac's
/// F11 is macOS's own (Show Desktop) unless its settings say otherwise.
pub const FULLSCREEN_KEY: &str = if cfg!(target_os = "macos") { "Ctrl+Cmd+F" } else { "F11" };

/// `code` pressed with `held` switches full screen: F11 with anything, and on
/// a Mac the shortcut its apps share, Ctrl+Cmd+F.
fn fullscreen_key(code: KeyCode, held: ModifiersState, mac: bool) -> bool {
    code == KeyCode::F11 || (mac && code == KeyCode::KeyF && held == ModifiersState::CONTROL | ModifiersState::SUPER)
}
const FADE_OUT: Duration = Duration::from_millis(200);
/// Seconds of game the player may run behind before run-ahead is turned
/// off.
const RUN_AHEAD_GRACE: f64 = 3.0;

/// Redraws of the game to measure before saying how much run-ahead the
/// computer has time for.
const COST_FRAMES: u32 = 120;
/// A game started from the launcher fades in from black.
const GAME_FADE: Duration = Duration::from_millis(400);

/// Whether the games must be known before the window opens: a game is named,
/// or the run is scripted (`--frames`, `--nav`) or a replay.
fn waits_for_games(opts: &Options, replay: bool) -> bool {
    opts.game.is_some() || opts.frames.is_some() || !opts.nav.is_empty() || replay
}

/// Options for this run only (the game settings go into the settings'
/// command-line layer).
struct Options {
    sound: bool,
    interp: bool,
    /// The CPUs on the JITs (the game's own sessions); on unless
    /// `--no-jit` or `--interp`.
    jit: bool,
    /// `--jit-warm`: warm a game's missing hot-block list in the
    /// background.
    jit_warm: bool,
    /// `--perf-log`: slow redraws and frame times (`perf`).
    perf_log: bool,
    /// `--perf-log FILE`: where the perf lines are also written (default:
    /// `<data>/perf/GAME-YYYYMMDD-HHMMSS.log`).
    perf_log_file: Option<PathBuf>,
    /// `--start-from`: where `--game` starts (default power-on).
    start_from: library::Start,
    /// `--record [NAME]`: record the game (`rec`); the name, if given.
    record: Option<Option<String>>,
    /// `--hash-every N`: frames between the recording's state hashes.
    hash_every: u64,
    /// `--replay FILE`: a recording played back live (`live`).
    replay: Option<PathBuf>,
    /// `--events frame|wall`: when its host events happen.
    events: live::Timing,
    /// `--replay-here`: a replay may change this data folder's settings.
    replay_here: bool,
    /// `--present`: the present mode asked for (None: automatic).
    present: Option<String>,
    /// `--catalogue-dir`, `--catalogue-every`.
    catalogue_dir: Option<PathBuf>,
    catalogue_every: u64,
    seconds: Option<f64>,
    /// `--frames`: quit at this game frame.
    frames: Option<u64>,
    /// `--input`, parsed against the game's inputs when it starts.
    input: Option<String>,
    /// `--game`: start it straight away.
    game: Option<String>,
    /// `--scene`: then load this scene's saved state.
    scene: Option<String>,
    splash: bool,
    shot: Option<PathBuf>,
    /// `--shot-frames DIR[:FROM]`: a `--shot` of every game frame from
    /// FROM (default 0) into DIR, one game frame per draw.
    shot_frames: Option<(PathBuf, u64)>,
    /// `--overlay`: the performance overlay for this run (never saved).
    overlay: Option<overlay::Mode>,
    /// `--vrr`: variable refresh for this run (never saved by the flag).
    vrr: Option<bool>,
    /// `--shot-size`: pixels and display scaling.
    shot_size: ([u32; 2], f32),
    /// `--nav`: gamepad presses and releases at times since the start
    /// (seconds), in order.
    nav: std::collections::VecDeque<(f64, pad::Event)>,
    /// `--joy-replay`: a `--joy-dump` played as if its devices were here.
    joy_replay: Option<joy::source::Replay>,
    /// `--stress-settings`: changes made as the menu would, for a hunt for lock-ups.
    stress: Option<String>,
    /// `--texture-pack`: the pack for every game this run, in place of
    /// each game's own.
    texture_pack: Option<PathBuf>,
    /// Draw on the draw thread alongside the next frame's emulation (not
    /// `--no-overlap`).
    overlap: bool,
    /// `--frame-log`: where to log each presented picture's hash.
    frame_log: Option<PathBuf>,
    /// `--pack-log`: where to log what the texture pack's lookups gave in
    /// each frame drawn (`remodel pack-flicker` reports on it), and
    /// `--pack-fixes`: which stabilisations of the pack's replacements are
    /// on.
    pack_log: Option<PathBuf>,
    pack_fixes: model2::packlog::Fixes,
    /// `--sound-log`: where to log the sound link's bytes.
    sound_log: Option<PathBuf>,
    /// `--ff-log`: where to log the force feedback commands.
    ff_log: Option<PathBuf>,
    /// `--wheel-force off|on`, over the wheel's own setting.
    wheel_force: Option<bool>,
    /// `--stick-log`: write what the pad's sticks read, a line a frame.
    stick_log: Option<PathBuf>,
    /// `--record-tour`: where to write the played inputs as a tour line.
    record_tour: Option<PathBuf>,
    /// `--photo`: scripted photo mode sessions, in frame order.
    photo: std::collections::VecDeque<photo::Script>,
    /// `--photo-dir`: where photos go.
    photo_dir: Option<PathBuf>,
    /// `--photo-history`: seconds of the game kept for the time scrub.
    photo_history: f64,
    /// `--fast`: run as fast as the game goes, drawing nothing.
    fast: bool,
    /// `--players`: link play with this many machines (0: a single game).
    players: usize,
    /// `--input2` to `--input4`, by player (index 0 and 1 unused).
    link_inputs: Vec<Option<String>>,
    /// `--link-keyboard`: the keyboard plays player 1.
    link_keyboard: bool,
    /// `--host [PORT]` / `--join ADDR`: network link play.
    net: Option<NetMode>,
    /// `--net-players`.
    net_players: usize,
    /// `--net-delay`: how a hosted session's D follows the network.
    net_profile: linknet::Profile,
    /// `--name`: the player's name for this run.
    name: Option<String>,
    /// The options the Model 3 player brought (`args::More`).
    more: args::More,
}

/// Network link play from the command line.
#[derive(Clone, Debug)]
enum NetMode {
    Host(u16),
    Join(String),
}

/// `--start-from`'s value: `resume`, `quick` or `slotN`.
fn parse_start_from(v: &str) -> Result<library::Start, String> {
    match v {
        "resume" => Ok(library::Start::Resume),
        "quick" => Ok(library::Start::Slot(0)),
        "new" | "power-on" => Ok(library::Start::New),
        _ => v
            .strip_prefix("slot")
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|&n| (1..menu::SLOTS).contains(&n))
            .map(library::Start::Slot)
            .ok_or_else(|| format!("--start-from {v}: resume, quick, slot1 to slot{} or new", menu::SLOTS - 1)),
    }
}

/// `--nav`'s list: NAME[+NAME]@SECONDS[:HELD], pad buttons pressed together
/// at SECONDS and released HELD seconds later (default 0.08).
fn parse_nav(list: &str) -> Result<std::collections::VecDeque<(f64, pad::Event)>, String> {
    use gilrs::Button;
    let mut out: Vec<(f64, pad::Event)> = Vec::new();
    for item in list.split(',').filter(|s| !s.is_empty()) {
        let (names, at) = item.split_once('@').ok_or("--nav wants NAME@SECONDS")?;
        let (at, held) = at.split_once(':').unwrap_or((at, "0.08"));
        let at: f64 = at.parse().map_err(|_| format!("--nav: bad time {at}"))?;
        let held: f64 = held.parse().map_err(|_| format!("--nav: bad hold {held}"))?;
        for name in names.split('+') {
            let b = match name {
                "left" => Button::DPadLeft,
                "right" => Button::DPadRight,
                "up" => Button::DPadUp,
                "down" => Button::DPadDown,
                "accept" => Button::South,
                "back" => Button::East,
                "continue" => Button::North,
                "saves" => Button::West,
                "settings" => Button::Start,
                "prev" => Button::LeftTrigger,
                "next" => Button::RightTrigger,
                "lt" => Button::LeftTrigger2,
                "rt" => Button::RightTrigger2,
                "start" => Button::Start,
                "select" => Button::Select,
                "guide" => Button::Mode,
                _ => return Err(format!("--nav: unknown {name}")),
            };
            out.push((at, pad::Event::Pressed(b)));
            out.push((at + held, pad::Event::Released(b)));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out.into())
}

/// An on/off option's value: `on` or `off` if that comes next, else the
/// bare flag, which means on (as before the options took a value).
fn opt_bool(args: &mut std::iter::Peekable<impl Iterator<Item = String>>) -> bool {
    match args.peek().map(String::as_str) {
        Some("on") => {
            args.next();
            true
        }
        Some("off") => {
            args.next();
            false
        }
        _ => true,
    }
}

/// `--shot-frames` shoots each game frame the `--fast` loop runs; a window
/// draws on its own schedule and would shoot none or many, so it is refused.
fn shot_frames_need_fast(shot_frames: bool, fast: bool) -> Result<(), String> {
    if shot_frames && !fast {
        return Err("--shot-frames needs --fast (and --frames): it shoots each frame the fast loop runs".into());
    }
    Ok(())
}

/// `--bezel VALUE`: whether the bezel is on, and the frame it picks. `on` or `auto`: Auto;
/// `off`: none; else a file in the bezels folder, or a built-in frame (`built-in: NAME`).
fn bezel_arg(v: &str) -> Result<(bool, Option<&str>), String> {
    match v {
        "on" | "auto" => Ok((true, None)),
        "off" => Ok((false, None)),
        v if bezel_frame::pick_ok(v) => Ok((true, Some(v))),
        v => Err(format!(
            "--bezel wants off, auto, a file name in the bezels folder or a built-in frame's name, not {v}"
        )),
    }
}

/// What a run does with no command line.
fn default_options() -> Options {
    Options {
        sound: true,
        interp: false,
        jit: true,
        jit_warm: false,
        perf_log: false,
        perf_log_file: None,
        record: None,
        hash_every: rec::HASH_EVERY,
        replay: None,
        events: live::Timing::Frame,
        replay_here: false,
        start_from: library::Start::New,
        present: None,
        catalogue_dir: None,
        catalogue_every: 60,
        seconds: None,
        frames: None,
        input: None,
        game: None,
        scene: None,
        splash: true,
        shot: None,
        shot_frames: None,
        overlay: None,
        vrr: None,
        shot_size: ([1920, 1080], 1.0),
        nav: Default::default(),
        joy_replay: None,
        stress: None,
        texture_pack: None,
        overlap: true,
        frame_log: None,
        pack_log: None,
        pack_fixes: Default::default(),
        sound_log: None,
        ff_log: None,
        wheel_force: None,
        stick_log: None,
        record_tour: None,
        photo: Default::default(),
        photo_dir: None,
        photo_history: 10.0,
        fast: false,
        players: 0,
        link_inputs: vec![None; 4],
        link_keyboard: true,
        net: None,
        net_players: 0,
        net_profile: linknet::Profile::default(),
        name: None,
        more: Default::default(),
    }
}

/// Whether `o` is a run no player sits at.
fn unattended(o: &Options) -> bool {
    o.shot.is_some()
        || o.shot_frames.is_some()
        || o.seconds.is_some()
        || o.frames.is_some()
        || o.replay.is_some()
        || o.joy_replay.is_some()
        || o.stress.is_some()
}

/// A set's file named on the command line (`remodel-play roms/daytona.zip`,
/// `opened`): the one name given without `--model3` (whose names are its
/// set and parents, `args::check`), taken out of the names. Its game is
/// started and its folder is the ROM folder for this run.
fn opened_file(o: &mut Options, s: &mut Settings, given: &[String]) -> Result<(), String> {
    if o.more.names.len() != 1 {
        return Ok(());
    }
    let file = PathBuf::from(o.more.names.remove(0));
    if given.iter().any(|a| a == "--rom" || a.starts_with("--rom=")) || o.game.is_some() {
        return Err(format!("{}: a game's file goes without --rom and --game", file.display()));
    }
    let (folder, set) = opened::set(&file)?;
    o.game = Some(set);
    s.open_rom(folder);
    Ok(())
}

fn options(s: &mut Settings, given: Vec<String>) -> Result<Options, String> {
    let mut o = default_options();
    let mut args = given.into_iter().peekable();
    let mut cli = |k: &str, v: &str| s.cli.insert(k.to_string(), v.to_string());
    let mut rom = None;
    let mut fullscreen = None;
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--game" => o.game = Some(value()?),
            "--scene" => o.scene = Some(value()?),
            "--rom" => rom = Some(PathBuf::from(value()?)),
            "--mix" => {
                let v = value()?;
                let (x, y) = v.split_once(':').ok_or("--mix wants SFX:MUSIC")?;
                let (x, y): (f32, f32) = (x.parse().map_err(|_| "bad --mix")?, y.parse().map_err(|_| "bad --mix")?);
                cli("sfx_db", &x.to_string());
                cli("music_db", &y.to_string());
            }
            "--no-sound" => o.sound = false,
            "--hud" => {
                let edges = match value()?.as_str() {
                    "center" => false,
                    "edges" => true,
                    v => return Err(format!("--hud wants center or edges, not {v}")),
                };
                cli("hud_edges", &edges.to_string());
            }
            "--aspect" => {
                let aspect = match value()?.as_str() {
                    "fit" => settings::Aspect::Fit,
                    "4:3" => settings::Aspect::Four3,
                    "16:9" => settings::Aspect::Wide169,
                    // A Model 3 set's own width and height (`args::aspect`).
                    v => args::aspect(v, &mut o.more)?,
                };
                cli("wide", aspect.name());
            }
            "--bezel" => {
                let v = value()?;
                let (on, frame) = bezel_arg(&v)?;
                cli("bezel", if on { "true" } else { "false" });
                if let Some(f) = frame {
                    cli("bezel_frame", f);
                }
            }
            "--bezel-wide" => {
                let v = value()?;
                if bezel_frame::Wide::parse(&v).is_none() {
                    return Err(format!(
                        "--bezel-wide wants follow, made, frame or hide (stretch reads as follow), not {v}"
                    ));
                }
                cli("bezel_wide", &v);
            }
            "--bezel-fill" => {
                let v = value()?;
                if v != "auto" && !bezel_frame::Fill::parse(&v).is_some() {
                    return Err(format!("--bezel-fill wants auto, dark, spill or wings, not {v}"));
                }
                cli("bezel_fill", &v);
            }
            "--edge-glow" => {
                let v = value()?;
                match surround::Glow::parse(&v) {
                    Some(g) => cli("edge_glow", g.name()),
                    None => return Err(format!("--edge-glow wants auto, on or off, not {v}")),
                };
            }
            "--lighting" => {
                let v = value()?;
                if v != "auto" && bezel_frame::Lighting::parse(&v).is_none() {
                    return Err(format!("--lighting wants auto, off, subtle, cabinet or showroom, not {v}"));
                }
                cli("lighting", &v);
            }
            "--overlay" => {
                let v = value()?;
                o.overlay = Some(
                    overlay::Mode::parse(&v).ok_or_else(|| format!("--overlay wants off, compact or full, not {v}"))?,
                );
            }
            "--shot" => o.shot = Some(value()?.into()),
            "--shot-frames" => {
                let v = value()?;
                let (dir, from) = match v.rsplit_once(':') {
                    Some((d, f)) if !d.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) && !f.is_empty() => {
                        (d.to_string(), f.parse().map_err(|_| "bad --shot-frames FROM")?)
                    }
                    _ => (v, 0),
                };
                o.shot_frames = Some((dir.into(), from));
            }
            "--shot-size" => {
                let v = value()?;
                let (size, scale) = v.split_once('@').unwrap_or((&v, "1"));
                let (w, h) = size.split_once('x').ok_or("--shot-size wants WxH[@S]")?;
                let px = |n: &str| n.parse::<u32>().ok().filter(|n| (64..=8192).contains(n)).ok_or("bad --shot-size");
                let scale: f32 =
                    scale.parse().ok().filter(|s: &f32| (0.5..=4.0).contains(s)).ok_or("bad --shot-size scale")?;
                o.shot_size = ([px(w)?, px(h)?], scale);
            }
            "--nav" => o.nav = parse_nav(&value()?)?,
            "--joy-replay" => {
                let file = value()?;
                let text = std::fs::read_to_string(&file).map_err(|e| format!("--joy-replay {file}: {e}"))?;
                o.joy_replay =
                    Some(joy::source::Replay::parse(&text).map_err(|e| format!("--joy-replay {file}: {e}"))?);
            }
            "--stress-settings" => {
                let v = value()?;
                stress::Stress::parse(&v)?;
                o.stress = Some(v);
            }
            "--interp" => o.interp = true,
            "--jit" => o.jit = true,
            "--no-jit" => o.jit = false,
            "--jit-warm" => o.jit_warm = true,
            "--perf-log" => {
                o.perf_log = true;
                // A file name, if the next argument is not a flag.
                if let Some(f) = args.next_if(|n| !n.starts_with('-')) {
                    o.perf_log_file = Some(PathBuf::from(f));
                }
            }
            "--start-from" => o.start_from = parse_start_from(&value()?)?,
            "--record" => o.record = Some(args.next_if(|n| !n.starts_with('-'))),
            f if f.starts_with("--record=") => o.record = Some(Some(f["--record=".len()..].to_string())),
            "--replay" => o.replay = Some(PathBuf::from(value()?)),
            f if f.starts_with("--replay=") => o.replay = Some(PathBuf::from(&f["--replay=".len()..])),
            "--events" | "--replay-timing" => {
                o.events = live::Timing::parse(&value()?).ok_or("--events takes frame or wall")?
            }
            "--replay-here" => o.replay_here = true,
            "--hash-every" => {
                o.hash_every =
                    value()?.parse().ok().filter(|&n| n > 0).ok_or("--hash-every wants a number of frames")?
            }
            f if f.starts_with("--perf-log=") => {
                o.perf_log = true;
                o.perf_log_file = Some(PathBuf::from(&f["--perf-log=".len()..]));
            }
            "--present" => {
                let v = value()?.to_ascii_lowercase();
                if !["auto", "fifo", "mailbox", "immediate"].contains(&v.as_str()) {
                    return Err("--present takes fifo, mailbox, immediate or auto".into());
                }
                o.present = (v != "auto").then_some(v);
            }
            "--gpu-backend" => {
                let v = value()?.to_ascii_lowercase();
                let v = match v.as_str() {
                    "dx12" | "d3d12" => "dx12",
                    "vulkan" | "vk" => "vulkan",
                    "gl" | "opengl" => "gl",
                    "metal" => "metal",
                    _ => return Err("--gpu-backend wants dx12, vulkan, gl or metal".into()),
                };
                // Still single-threaded here; wgpu reads it when the
                // window opens.
                std::env::set_var("WGPU_BACKEND", v);
            }
            "--catalogue" => {
                let on = opt_bool(&mut args);
                cli("catalogue", &on.to_string());
            }
            "--catalogue-dir" => o.catalogue_dir = Some(value()?.into()),
            "--catalogue-every" => {
                o.catalogue_every =
                    value()?.parse().ok().filter(|&n| n > 0).ok_or("--catalogue-every wants a number above 0")?
            }
            "--no-idle-skip" => model2::idle::set_default(false),
            "--smooth" => {
                let on = opt_bool(&mut args);
                cli("smooth", &on.to_string());
            }
            "--geo" => match model2::geo::GeoMode::parse(&value()?) {
                Some(model2::geo::GeoMode::Check) | None => return Err("--geo wants native or chip".into()),
                Some(mode) => {
                    cli("geo", if mode == model2::geo::GeoMode::Chip { "chip" } else { "native" });
                }
            },
            "--run-ahead" => {
                let n = value()?;
                match n.parse::<u32>() {
                    Ok(n) if n <= settings::MAX_RUN_AHEAD => cli("run_ahead", &n.to_string()),
                    _ => {
                        return Err(format!(
                            "--run-ahead wants 0 to {} (a game may take fewer: it warns above its own)",
                            settings::MAX_RUN_AHEAD
                        ))
                    }
                };
            }
            "--aa" => {
                let v = value()?;
                let n = match v.as_str() {
                    "off" => Some(0),
                    "4x" | "4" => Some(4),
                    "8x" | "8" => Some(8),
                    _ => None,
                };
                let Some(n) = n else { return Err("--aa wants off, 4 or 8".into()) };
                cli("aa", &n.to_string());
            }
            "--temporal" => {
                let v = value()?;
                if gpu::Quality::parse_temporal(&v).is_none() {
                    return Err("--temporal wants off, on, taa or a percentage from 50 to 100 (75, 67, 50)".into());
                }
                cli("temporal", &v);
            }
            "--render" => {
                let v = value()?;
                if gpu::RenderRes::parse(&v).is_none() {
                    return Err(
                        "--render wants screen, a percentage from 50 to 99 (75, 67, 50) or board1 to board9".into()
                    );
                }
                cli("render", &v);
            }
            "--stipple" => {
                let v = value()?;
                if gpu::Stipple::parse(&v).is_none() {
                    return Err("--stipple wants blend or keep".into());
                }
                cli("stipple", &v);
            }
            "--depth" => {
                let on = opt_bool(&mut args);
                cli("depth", &on.to_string());
            }
            "--table-black" => {
                let v = value()?;
                match v.as_str() {
                    "on" | "off" => {
                        cli("table_black", if v == "on" { "true" } else { "false" });
                    }
                    _ => return Err("--table-black wants on or off".into()),
                }
            }
            "--trigger-flash" => {
                let v = value()?;
                match v.as_str() {
                    "on" | "off" => {
                        cli("trigger_flash", if v == "on" { "true" } else { "false" });
                    }
                    _ => return Err("--trigger-flash wants on or off".into()),
                }
            }
            "--side-panels" => {
                let v = value()?;
                match v.as_str() {
                    "on" | "off" => {
                        cli("side_panels", if v == "on" { "true" } else { "false" });
                    }
                    _ => return Err("--side-panels wants on or off".into()),
                }
            }
            "--shading" => {
                let Some(shading) = gpu::Shading::parse(&value()?) else {
                    return Err("--shading wants flat, vertex or pixel".into());
                };
                cli("shading", shading.name());
            }
            "--crease" => {
                let v = value()?;
                if model2::light::parse_crease(&v).is_none() {
                    return Err("--crease wants auto or degrees from 0 to 180".into());
                }
                cli("crease", &v);
            }
            "--shading-fine" => {
                let on = opt_bool(&mut args);
                cli("shading_fine", &on.to_string());
            }
            "--shading-balance" => {
                let on = opt_bool(&mut args);
                cli("shading_balance", &on.to_string());
            }
            "--pack" => {
                let on = opt_bool(&mut args);
                cli("pack", &on.to_string());
            }
            "--texture-pack" => {
                o.texture_pack = Some(value()?.into());
                cli("pack", "true");
            }
            "--tex-filter" => {
                let v = value()?;
                let Some(f) = model2::enhance::TexFilter::parse(&v) else {
                    return Err("--tex-filter wants off, mip, 2, 4, 8 or 16".into());
                };
                cli("tex_filter", &f.to_string());
            }
            "--materials" => {
                let on = opt_bool(&mut args);
                cli("materials", &on.to_string());
            }
            "--materials-relief" => {
                let Some(r) = gpu::Relief::parse(&value()?) else {
                    return Err("--materials-relief wants off or a strength from 0.1 to 8".into());
                };
                cli("materials_relief", &r.name());
            }
            "--bloom" => {
                let v = value()?;
                if gpu::Quality::parse_bloom(&v).is_none() {
                    return Err("--bloom wants off or a strength from 1 to 100".into());
                }
                cli("bloom", &v);
            }
            "--look" => {
                let v = value()?;
                let Some(on) = settings::parse_bool(&v) else {
                    return Err("--look wants on or off".into());
                };
                cli("look", &on.to_string());
            }
            "--brightness" => {
                let v = value()?;
                if !v.trim().parse::<i8>().is_ok_and(|n| (-5..=5).contains(&n)) {
                    return Err("--brightness wants a number from -5 to 5".into());
                }
                cli("brightness", &v);
            }
            "--gamma" => {
                let v = value()?;
                if settings::parse_gamma(&v).is_none() {
                    return Err("--gamma wants a number from 0.80 to 1.40 in steps of 0.05".into());
                }
                cli("gamma", &v);
            }
            "--black-level" => {
                let v = value()?;
                if !v.trim().parse::<u8>().is_ok_and(|n| gpu::BLACK_LEVELS.contains(&n)) {
                    return Err("--black-level wants 0, 32 or 64".into());
                }
                cli("black_level", &v);
            }
            "--shader" => {
                let v = value()?;
                if gpu::Filter::parse(&v).is_none() {
                    let names = gpu::Filter::ALL.map(gpu::Filter::name).join(", ");
                    return Err(format!("--shader wants one of {names}"));
                }
                cli("shader", &v);
            }
            // The older flag: any strength is the Arcade CRT filter.
            "--crt" => {
                let v = value()?;
                let Some(n) = gpu::Quality::parse_bloom(&v) else {
                    return Err("--crt wants off or a strength from 1 to 100".into());
                };
                cli("shader", if n > 0 { gpu::Filter::ArcadeCrt.name() } else { gpu::Filter::Off.name() });
            }
            "--no-splash" => o.splash = false,
            "--no-overlap" => o.overlap = false,
            "--fast" => o.fast = true,
            "--frame-log" => o.frame_log = Some(PathBuf::from(value()?)),
            "--pack-log" => o.pack_log = Some(PathBuf::from(value()?)),
            "--pack-fixes" => o.pack_fixes = model2::packlog::Fixes::parse(&value()?)?,
            "--sound-log" => o.sound_log = Some(PathBuf::from(value()?)),
            "--ff-log" => o.ff_log = Some(PathBuf::from(value()?)),
            "--wheel-force" => {
                o.wheel_force = match value()?.as_str() {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => return Err("--wheel-force wants off or on".into()),
                };
            }
            "--force-feedback" => {
                let v = value()?;
                if ff::Mode::parse(&v).is_none() {
                    return Err("--force-feedback wants off or rumble".into());
                }
                cli("force_feedback", &v);
            }
            "--ff-gain" => {
                let v = value()?;
                if !v.eq_ignore_ascii_case("auto") && !v.parse::<u8>().is_ok_and(|n| n <= 100) {
                    return Err("--ff-gain wants auto or 0 to 100".into());
                }
                cli("ff_gain", &v);
            }
            "--stick-log" => o.stick_log = Some(PathBuf::from(value()?)),
            "--record-tour" => o.record_tour = Some(PathBuf::from(value()?)),
            "--photo" => {
                let mut v: Vec<photo::Script> = photo::parse_scripts(&value()?)?;
                v.sort_by_key(|p| p.at);
                o.photo = v.into();
            }
            "--photo-dir" => o.photo_dir = Some(PathBuf::from(value()?)),
            "--photo-history" => {
                o.photo_history = value()?
                    .parse::<f64>()
                    .ok()
                    .filter(|s| (0.0..=120.0).contains(s))
                    .ok_or("--photo-history wants seconds, 0 to 120")?
            }
            "--fullscreen" => fullscreen = Some(true),
            "--windowed" => fullscreen = Some(false),
            "--vrr" => {
                o.vrr = Some(match args.next_if(|v| !v.starts_with("--")).as_deref() {
                    None | Some("on") => true,
                    Some("off") => false,
                    Some(v) => return Err(format!("--vrr wants on or off, not {v}")),
                })
            }
            "--exact" => {
                cli("exact", "true");
            }
            "--input" => o.input = Some(value()?),
            "--input2" | "--input3" | "--input4" => {
                let n = (a.as_bytes()[7] - b'0') as usize - 1;
                o.link_inputs[n] = Some(value()?);
            }
            "--players" => {
                o.players = value()?.parse().ok().filter(|n| (2..=4).contains(n)).ok_or("--players wants 2 to 4")?
            }
            "--link-keyboard" => o.link_keyboard = opt_bool(&mut args),
            "--host" => {
                let port = match args.peek().and_then(|p| p.trim_start_matches(':').parse::<u16>().ok()) {
                    Some(p) => {
                        args.next();
                        p
                    }
                    None => linknet::DEFAULT_PORT,
                };
                o.net = Some(NetMode::Host(port));
            }
            "--join" => o.net = Some(NetMode::Join(value()?)),
            "--name" => {
                let n = linknet::sanitize_name(&value()?);
                if n.is_empty() {
                    return Err("--name wants a name (printable characters, at most 16)".into());
                }
                o.name = Some(n);
            }
            "--net-players" => {
                o.net_players =
                    value()?.parse().ok().filter(|n| (2..=8).contains(n)).ok_or("--net-players wants 2 to 8")?
            }
            "--net-delay" => {
                o.net_profile = linknet::Profile::parse(&value()?).ok_or("--net-delay wants sharp or smooth")?
            }
            "--link-layout" => {
                let v = value()?;
                if link::Layout::parse(&v).is_none() {
                    return Err("--link-layout wants auto, side or stacked".into());
                }
                cli("link_layout", &v);
            }
            "--link-pack" => {
                let v = value()?;
                if link::PackViews::parse(&v).is_none() {
                    return Err("--link-pack wants all, none, or view numbers such as 2 or 1,3".into());
                }
                cli("link_pack", &v);
            }
            "--link-audio" => {
                let v = value()?;
                if link::Audio::parse(&v).is_none() {
                    return Err("--link-audio wants p1, mix, pan or p1only".into());
                }
                cli("link_audio", &v);
            }
            "--free-play" => {
                cli("free_play", "on");
            }
            "--no-free-play" => {
                cli("free_play", "off");
            }
            "--seconds" => o.seconds = Some(value()?.parse().map_err(|_| "bad --seconds")?),
            "--frames" => o.frames = Some(value()?.parse().map_err(|_| "bad --frames")?),
            "-h" | "--help" => return Err(String::new()),
            "-V" | "--version" => {
                println!("remodel-play {}", remodel_version::VERSION);
                std::process::exit(0);
            }
            _ => args::more(&a, &mut args, &mut o.more, &mut cli)?,
        }
    }
    if let Some(rom) = rom {
        s.rom = rom;
    }
    match fullscreen {
        Some(asked) => s.fullscreen = asked,
        // A run nobody sits at (a picture, a replay, a measurement) keeps the
        // window it asks for: a new data folder's full screen is for players.
        None if s.fresh && unattended(&o) => s.fullscreen = false,
        None => {}
    }
    if s.cli.get("smooth").is_some_and(|v| v == "true") && s.cli.get("geo").is_some_and(|v| v == "chip") {
        eprintln!("--smooth: off with --geo chip (in-betweens come from the native geometrizer)");
    }
    // `--temporal 67`: on, drawn at 67% (unless --render says otherwise).
    settings::migrate_temporal(&mut s.cli);
    if s.cli.get("temporal").is_some_and(|v| gpu::Quality::parse_temporal(v) != Some(0))
        && s.cli.get("geo").is_some_and(|v| v == "chip")
    {
        eprintln!("--temporal: off with --geo chip (its motion data comes from the native geometrizer)");
    }
    if s.cli.get("materials").is_some_and(|v| v == "true") && s.cli.get("geo").is_some_and(|v| v == "chip") {
        eprintln!("--materials: no effect with --geo chip (the lighting they need comes from the native geometrizer)");
    }
    shot_frames_need_fast(o.shot_frames.is_some(), o.fast)?;
    if o.scene.is_some() && o.game.is_none() {
        return Err("--scene needs --game: a scene belongs to one game".into());
    }
    if let Some(n) = &o.scene {
        if n.is_empty() || !n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("--scene {n}: a scene name is lower-case letters, digits and `-`"));
        }
    }
    Ok(o)
}

/// Where scene `name` of `game` keeps its saved state: the local copy
/// `remodel scene make` writes (`<data dir>/<set>/scenes/<name>/state.save`;
/// `REMODEL_DATA` moves the data dir, as for `remodel scene`).
fn scene_state(game: &str, name: &str) -> Result<PathBuf, String> {
    let data = std::env::var_os("REMODEL_DATA").map(PathBuf::from).unwrap_or_else(settings::data_dir);
    let dir = data.join(game).join("scenes").join(name);
    let state = dir.join("state.save");
    if state.is_file() {
        Ok(state)
    } else {
        Err(format!(
            "scene {name} has no saved state for {game} ({} not found): `remodel --game {game} scene make {name}` keeps it (`scene list` names the scenes)",
            state.display()
        ))
    }
}

/// The chips held in `kept`, if they are `set`'s as `rom` has it now.
fn kept_for<T>(
    kept: Option<(PathBuf, preview::Files, &'static str, T)>,
    rom: &std::path::Path,
    set: &str,
) -> Option<T> {
    kept.filter(|(from, stamp, id, _)| from == rom && *id == set && *stamp == preview::files(rom, set))
        .map(|(.., chips)| chips)
}

/// The game being played, or previewed in the launcher.
struct Session {
    game: &'static romset::Game,
    machine: model2::Machine,
    sound: Option<Sound>,
    /// `--input`, if given: replaces the player's controls.
    script: Option<model2::input::InputScript>,
    /// The EEPROM the machine was made with, before the game's own was loaded
    /// (`--record` stores the one in use only when it differs).
    eeprom_factory: Vec<u8>,
    /// The player's bindings: the manifest's, remapped in the menu's
    /// Controls page (`settings::load_bindings`).
    bindings: romset::Bindings,
    /// The launcher's attract mode preview: no input, quieter, never saved
    /// (its EEPROM isn't the player's).
    preview: bool,
    /// A preview drawn as the screen would show the game: a game's settings
    /// stand beside it.
    presented: bool,
    /// A preview drawn for Settings' picture of a game, with the settings
    /// every game starts from (`Play::draw_sample`). It stands still.
    sample: bool,
    /// Run-ahead, when it's on: what's drawn is its frames ahead of
    /// `machine`, which stays on the game's real timeline (sound, saves).
    run_ahead: Option<model2::runahead::RunAhead>,
    /// Its machine while it is off or being built.
    ahead: ahead::Ahead,
    /// Run-ahead was turned off because the machine couldn't keep up.
    run_ahead_dropped: bool,
    /// The last frame drawn was run-ahead's (so the renderer's copy of
    /// video RAM is that machine's).
    drew_ahead: bool,
    /// Started on the geometrizer's chip (the setting applies on starting).
    geo_chip: bool,
    /// Photo mode's time scrub: the game's last seconds (None: off, or the
    /// launcher's preview).
    history: Option<model2::photo::History>,
    /// Photo mode's machine, made the first time it opens.
    studio: Option<model2::photo::Studio>,
    /// `--perf-log`'s counters (the game's own sessions).
    perf: Option<perf::PerfLog>,
    /// The JITs' hot-block list (`--jit`).
    jit_list: Option<jitlist::JitList>,
    /// Started from power-on: leaving it keeps the resume state it replaces.
    fresh: bool,
    /// Observing into the catalogue (the Catalogue setting): the worker
    /// finishes its session when this is dropped.
    catalogue: Option<model2::catalogue::Catalogue>,
    /// Link play: the other machines and the hub (`machine` is player 1's).
    link: Option<link::LinkSet>,
    /// Network link play: this machine is one cabinet of a session whose
    /// others are on other machines.
    net: Option<netplay::NetPlay>,
    /// The game was started on free play (its settings image carries the free
    /// play bytes in memory only: saving the EEPROM takes them out again).
    free_play: bool,
    /// Where the game keeps settings outside its EEPROM, and what that store held at power-on
    /// (the file saved only if the game changed it; none in link or network play).
    kept: Option<(romset::Kept, Vec<u8>)>,
    /// The backup SRAM as the cabinet's battery keeps it (high scores and best times), for a
    /// game whose settings store isn't the SRAM already: what it held at power-on (`sram.bin`
    /// saved only if the game changed it; none in link, network, scripted or replayed play).
    backup: Option<Vec<u8>>,
    /// The game's cheats: its poke table's labelled lines. Which are on is
    /// `machine.bus.holds` (none when a game starts).
    cheat_defs: Vec<romset::pokes::Poke>,
    /// Every cheat that has been on at some point this session, by label
    /// (for a report: a cheat turned off again may still have changed the game).
    cheats_ever: Vec<String>,
    /// The save states loaded this session (file names, in order; Continue
    /// is `resume.save`), for a report.
    states_loaded: Vec<String>,
    /// How the session paced (`pacing`), for a report.
    pacing: pacing::Pacing,
}

/// Where `set`'s JIT hot-block list is kept (docs/jit.md, "Hot-block
/// list"): beside its other files in a source tree (`out/SET/jit`), else
/// in the user's cache folder (it can always be made again). Under
/// RecompLauncher: `<data>/cache/jit/SET`.
fn jit_list_path(set: &str) -> PathBuf {
    let dir = if let Some(cache) = settings::launcher_cache() {
        cache.join("jit").join(set)
    } else if Path::new("out").is_dir() {
        settings::data_dir().join(set).join("jit")
    } else {
        dirs::cache_dir().unwrap_or_else(settings::data_dir).join("remodel").join("jit").join(set)
    };
    dir.join(model2::jit::hotlist::FILE)
}

/// `--jit-warm`: make `game`'s hot-block list from a quiet coin-start run
/// on a thread of its own (no window, sound or saves; its translations
/// are the workers'), written to `path` when it is done, for the next
/// boot. The game being played isn't touched.
fn jit_warm(
    game: &'static romset::Game,
    rom: PathBuf,
    geo: model2::geo::GeoMode,
    list: Arc<model2::jit::HotList>,
    path: PathBuf,
) {
    let spawned = std::thread::Builder::new().name("jit-warm".into()).spawn(move || {
        // A whole second machine: it must not take cores from the game.
        model2::jit::lower_priority();
        let t = Instant::now();
        let run = romset::RomSet::load(game, &rom, false)
            .map_err(|e| e.to_string())
            .and_then(|roms| model2::jit_warm::run(&roms, list.clone(), model2::jit_warm::STEPS, geo));
        match run.and_then(|_| list.save(&path).map_err(|e| e.to_string())) {
            Ok(_) => println!(
                "jit warm      {}: {} blocks listed in {:.1} s -> {}",
                game.id,
                list.len(),
                t.elapsed().as_secs_f64(),
                path.display()
            ),
            Err(e) => eprintln!("jit warm      {}: {e}", game.id),
        }
    });
    if let Err(e) = spawned {
        eprintln!("jit warm: {e}");
    }
}

/// Where a game's resume state goes: written on leaving it, offered by
/// the launcher as Continue.
fn resume_path(set: &str) -> PathBuf {
    saves::resume_file(set)
}

/// Whether a machine runs on its own: no same-screen link, no network game.
/// Only then may the player change what the machine runs (run-ahead, the
/// picture's recording, photo history): in the others every machine's frame
/// depends on the rest, so the choice is fixed at the start.
fn runs_alone(link: bool, net: bool) -> bool {
    !link && !net
}

/// What `apply_values` does to the machine's run-ahead and motion recording
/// when the settings change: `Some((frames, smooth))` to apply, `None` to
/// leave the machine alone (a network or link game's is fixed for the
/// session; nothing changed; previews have no recording).
fn motion_change(
    alone: bool,
    preview: bool,
    dropped: bool,
    old: &GameSettings,
    new: &GameSettings,
) -> Option<(u32, bool)> {
    let motion = |v: &GameSettings| !preview && v.motion_on();
    if !alone || (motion(old), old.run_ahead) == (motion(new), new.run_ahead) {
        return None;
    }
    let dropped = dropped && old.run_ahead == new.run_ahead;
    Some((if dropped { 0 } else { new.run_ahead }, motion(new)))
}

/// The surround session's view of the app (`surround::session::Scene`): the
/// settings and the plain facts the surround reads, borrowed field by field
/// so the app's `surround` can be borrowed mutably beside it.
macro_rules! scene {
    ($app:expr) => {{
        let net_game = $app.session.as_ref().is_some_and(|s| s.net.is_some() && !s.preview);
        surround::session::Scene {
            values: &$app.values,
            game: $app.session.as_ref().filter(|s| s.draws_surround()).map(|s| romset::scopes::GameKey::of(s.game)),
            photo: $app.photo.is_some(),
            // The streaks and bound values stand still while the game is (the menu
            // over it, photo mode); a network game runs on under its menu.
            paused: (($app.menu.open && !net_game) || $app.paused_at.is_some() || $app.photo.is_some())
                && !$app.session.as_ref().is_some_and(|s| s.presented),
            shot_frames: $app.opts.shot_frames.is_some(),
            still: $app.opts.shot.is_some() || $app.opts.shot_frames.is_some(),
            copy_offered: $app.gpu.as_ref().is_some_and(|g| g.copy_src_offered),
            fps: FPS as f32,
        }
    }};
}

/// Whether the frame and the glow are drawn for a session: not the
/// launcher's preview and not a same-screen link (a window a machine). A game
/// played alone and one played over the network both draw them: each machine
/// reads its own copy of the game's state, and nothing is sent.
fn draws_surround(preview: bool, same_screen_link: bool) -> bool {
    !preview && !same_screen_link
}

/// The launcher's preview as its channels show it, flat with nothing round
/// it: a `preview` not `presented` beside its game's settings (where it is
/// drawn as the screen would show the game, its bezel included). Either
/// board's preview, by this one rule.
fn plain_preview(preview: bool, presented: bool) -> bool {
    preview && !presented
}

impl Session {
    /// `draws_surround` for this session.
    fn draws_surround(&self) -> bool {
        draws_surround(self.plain_preview(), self.link.is_some())
    }

    /// The launcher's preview as its channels show it: flat, with nothing
    /// round it.
    fn plain_preview(&self) -> bool {
        plain_preview(self.preview, self.presented)
    }

    /// A preview that runs with the menu open: a game's settings stand
    /// beside it, or it is yet to reach the frame Settings holds (`from`: the
    /// one it started at).
    fn runs_beside(&self, from: u64) -> bool {
        self.presented || self.sample && self.machine.frames < from + SAMPLE_FRAMES
    }

    /// `runs_alone` for this session.
    fn alone(&self) -> bool {
        runs_alone(self.link.is_some(), self.net.is_some())
    }

    /// A session of `game` on `machine` with everything else off: the
    /// starting points of a game and of a launcher preview.
    fn new(
        game: &'static romset::Game,
        machine: model2::Machine,
        sound: Option<Sound>,
        geo_chip: bool,
        profile: &romset::bindings::profile::Profile,
    ) -> Session {
        Session {
            game,
            machine,
            sound,
            script: None,
            eeprom_factory: Vec::new(),
            bindings: settings::load_bindings(game, profile),
            preview: false,
            presented: false,
            sample: false,
            run_ahead: None,
            ahead: Default::default(),
            run_ahead_dropped: false,
            drew_ahead: false,
            geo_chip,
            history: None,
            studio: None,
            perf: None,
            jit_list: None,
            fresh: false,
            catalogue: None,
            link: None,
            free_play: false,
            kept: None,
            backup: None,
            net: None,
            cheat_defs: romset::pokes::cheats(game),
            cheats_ever: Vec::new(),
            states_loaded: Vec::new(),
            pacing: pacing::Pacing::new(Instant::now()),
        }
    }

    /// The Cheats page's rows: none for the launcher's preview or link play
    /// (several machines in one window), whose menu has no Cheats row.
    fn cheat_rows(&self) -> Vec<menu::CheatRow> {
        if self.preview || self.link.is_some() {
            return Vec::new();
        }
        cheats::rows(&self.cheat_defs, &self.machine.bus.holds)
    }

    /// Hold exactly the cheats named `names` (the table's, in its order; a
    /// name it does not have is ignored): they are written into RAM before
    /// every frame, here, run-ahead's and photo mode's alike.
    fn set_cheats(&mut self, names: &[String]) {
        self.machine.bus.holds = cheats::holds(&self.cheat_defs, names);
        for row in cheats::rows(&self.cheat_defs, &self.machine.bus.holds).into_iter().filter(|r| r.on) {
            if !self.cheats_ever.contains(&row.label) {
                self.cheats_ever.push(row.label);
            }
        }
    }

    /// Turn the `i`th cheat on or off; its new state. Not in a network
    /// game or link play, nor for the preview.
    fn toggle_cheat(&mut self, i: usize) -> Option<bool> {
        if self.preview || self.link.is_some() || self.net.is_some() {
            return None;
        }
        let name = self.cheat_defs.get(i)?.name.clone();
        let held: Vec<String> = self.machine.bus.holds.iter().map(|h| h.name.clone()).collect();
        let (names, on) = cheats::toggled(&held, &name);
        self.set_cheats(&names);
        Some(on)
    }

    fn dir(&self) -> PathBuf {
        settings::data_dir().join(self.game.id)
    }

    fn slot_path(&self, slot: u8) -> PathBuf {
        saves::slot_file(&self.key(), slot)
    }

    /// The name its saves and resume state go under: the game's, or for
    /// linked machines the linked set's own, so link play never touches
    /// the single game's.
    fn key(&self) -> String {
        match (&self.link, &self.net) {
            (Some(l), _) => format!("{}-link{}", self.game.id, l.n()),
            (_, Some(_)) => format!("{}-net", self.game.id),
            _ => self.game.id.to_string(),
        }
    }

    /// Write the hot-block list if it grew (docs/jit.md, "Hot-block
    /// list"): on leaving the game and every half a minute.
    fn save_jit_list(&mut self) {
        if let Some(l) = &mut self.jit_list {
            l.save();
        }
    }

    /// `save_resume`, with the picture beside it; whether it was kept.
    fn save_resume_with(&mut self, picture: Option<(u32, u32, Vec<u8>)>) -> bool {
        let kept = self.save_resume();
        if let (Some(path), Some((w, h, rgba))) = (&kept, picture) {
            saves::write_thumb_now(&saves::thumb_path(path), w, h, &rgba);
        }
        kept.is_some()
    }

    /// Keep the place for Continue, unless it's the launcher's preview, a
    /// scripted run or network play.
    /// Returns where it was written; its picture is the caller's to add.
    fn save_resume(&mut self) -> Option<PathBuf> {
        if self.preview || self.script.is_some() || self.net.is_some() {
            return None;
        }
        let data = self.save_state();
        let path = resume_path(&self.key());
        let (keep, frames) = (std::mem::take(&mut self.fresh), self.machine.frames);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| saves::replace_resume(&path, &data, keep, frames));
        if let Err(e) = &written {
            eprintln!("{}: can't keep the resume state: {e}", path.display());
            return None;
        }
        // (An older state's picture is not this one's.)
        let _ = std::fs::remove_file(saves::thumb_path(&path));
        Some(path)
    }

    fn save_eeprom(&self) {
        if self.net.is_some() {
            // The session's settings are the master's: nothing of the player's own is touched.
            return;
        }
        if let Some(l) = &self.link {
            // The linked set's own files, one for each machine.
            let buses = std::iter::once(&self.machine).chain(&l.machines).map(|m| &m.bus);
            for (i, bus) in buses.enumerate().filter(|(_, b)| b.eeprom.dirty) {
                let _ = saves::write_whole(&l.dir.join(format!("eeprom-{i}.bin")), &bus.eeprom.save());
            }
            return;
        }
        let bus = &self.machine.bus;
        if bus.eeprom.dirty && !self.preview {
            let mut image = bus.eeprom.save();
            if let (true, Some(play)) = (self.free_play, link::play_for(self.game.id)) {
                play.unset_free_play(&mut image);
            }
            if let Err(e) = saves::write_whole(&self.dir().join("eeprom.bin"), &image) {
                eprintln!("eeprom.bin: can't keep the game's settings: {e}");
            }
        }
        self.save_kept();
        self.save_backup();
    }

    /// Keep the backup SRAM (`sram.bin`) if the game changed it, as a cabinet's battery keeps
    /// it between sessions. Not for the preview; a free play session still keeps its records
    /// (the free play bytes patch the EEPROM or the I/O board's record, never the SRAM).
    fn save_backup(&self) {
        let Some(loaded) = &self.backup else { return };
        if self.preview {
            return;
        }
        if let Err(e) = write_backup(&self.dir(), loaded, self.machine.bus.backup_ram()) {
            eprintln!("sram.bin: can't keep the game's records: {e}");
        }
    }

    /// Keep the settings the game holds outside its EEPROM (the I/O board's
    /// record, the backup SRAM) if the game changed them: a file beside
    /// `eeprom.bin`. Not for the preview, and not in a session on free play
    /// (those settings are patched in memory, and the player's own are
    /// never given free play).
    fn save_kept(&self) {
        let Some((kept, loaded)) = &self.kept else { return };
        if self.preview || self.free_play {
            return;
        }
        let image = self.machine.bus.settings_dump(kept.store(), kept.size());
        if image.len() != kept.size() || image == *loaded {
            return;
        }
        if let Err(e) = saves::write_whole(&self.dir().join(kept.file()), &image) {
            eprintln!("{}: can't keep the game's settings: {e}", kept.file());
        }
    }

    /// Run-ahead of `frames` (0: off; never for the preview) and smooth
    /// motion's recording `smooth` (for in-betweens or temporal
    /// anti-aliasing), where it goes: the machine drawn, the frames run
    /// ahead while they are. `roms` if at hand; else the kept second machine,
    /// or one built from `rom` in the background ([`Session::poll_run_ahead`]).
    fn set_run_ahead(&mut self, frames: u32, smooth: bool, roms: Option<&romset::RomSet>, rom: &Path) {
        // More than the game's lag can use only judders and costs a frame's
        // emulation each: never more than the game takes.
        let frames = frames.min(self.game.run_ahead_max as u32);
        if frames == 0 || self.preview {
            self.ahead.park(self.run_ahead.take());
        } else if let Some(ra) = &mut self.run_ahead {
            ra.set_frames(frames);
        } else if let Some(roms) = roms {
            self.run_ahead = Some(model2::runahead::RunAhead::new(roms, &mut self.machine, frames));
        } else {
            self.run_ahead = self.ahead.resume(&mut self.machine, frames, smooth, self.game, rom);
        }
        self.machine.bus.geo.set_smooth(smooth && self.run_ahead.is_none());
        if let Some(ra) = &mut self.run_ahead {
            ra.set_smooth(smooth);
        }
    }

    /// Run-ahead, once the machine it waited for is built.
    fn poll_run_ahead(&mut self) {
        if let Some((mut ra, smooth)) = self.ahead.ready(&mut self.machine) {
            self.machine.bus.geo.set_smooth(false);
            ra.set_smooth(smooth);
            self.run_ahead = Some(ra);
        }
    }

    /// Smooth shading's side channel on or off, for the game and
    /// run-ahead's machine alike (the frames drawn from either are shaded
    /// at the same level).
    fn set_light(&mut self, on: bool) {
        self.machine.bus.geo.set_light(on);
        for m in self.link.iter_mut().flat_map(|l| l.machines.iter_mut()) {
            m.bus.geo.set_light(on);
        }
        if let Some(ra) = &mut self.run_ahead {
            ra.shadow().bus.geo.set_light(on);
        }
    }

    /// The trigger flash shown or left out, on every machine that is drawn.
    fn set_trigger_flash(&mut self, shown: bool) {
        self.machine.bus.hide_trigger_flash = !shown;
        for m in self.link.iter_mut().flat_map(|l| l.machines.iter_mut()) {
            m.bus.hide_trigger_flash = !shown;
        }
        if let Some(ra) = &mut self.run_ahead {
            ra.shadow().bus.hide_trigger_flash = !shown;
        }
    }

    /// The machine to draw: run-ahead's frames ahead, while they're of the
    /// game as it is now, else the game.
    fn shown(&mut self) -> &mut model2::Machine {
        match &mut self.run_ahead {
            Some(ra) => ra.shown(&mut self.machine),
            None => &mut self.machine,
        }
    }

    /// Link play's sound: the mode's levels, and the sound boards it leaves
    /// out stopped. A mode that wants a board that isn't running gets it when
    /// the game next starts.
    fn set_link_audio(&mut self, audio: link::Audio) {
        if let Some(l) = &mut self.link {
            l.set_audio(audio, self.sound.as_ref());
        }
    }

    /// The whole machine, sound boards included, as a save file.
    fn save_state(&mut self) -> Vec<u8> {
        watch::run!(watch::MAIN, "save state");
        let live = self.sound.as_ref().map(|snd| snd.save());
        let live = match &mut self.link {
            // The other machines, the hub and the board flags go in the tail.
            Some(l) => Some(l.save(&mut self.machine, live)),
            None => live,
        };
        model2::save_session_parts(&mut self.machine, live)
    }
}

/// egui over the game: its context and window input (its renderer is
/// the drawer's, `draw::Core::egui`).
struct Overlay {
    ctx: egui::Context,
    state: egui_winit::State,
    /// When the last pass asked to be run again (egui's repaint delay:
    /// zero for at once, an animation or a hover; long for never).
    repaint: Duration,
    /// The launcher is up: it is laid out on the stage (`stage`), not the
    /// whole window.
    stage: bool,
}

/// What the launcher's preview draws with: the attract loop at the board's
/// own resolution, flat shaded, with no anti-aliasing or other enhancement,
/// so browsing the menus costs the machine little.
fn preview_quality() -> gpu::Quality {
    gpu::Quality { render: gpu::RenderRes::Board(1), ..gpu::Quality::default() }
}

/// The size the style's close-up is drawn at; the middle of it is shown
/// larger, so that edges and textures can be told apart.
const CLOSEUP: [u32; 2] = [960, 720];

/// The frames a preview runs before Settings holds it: enough for what the
/// styles draw with to have been recorded.
const SAMPLE_FRAMES: u64 = 4;

/// Keep System settings' choice `a` over a game in `settings`, and show
/// it in `ctx` (the look, how much the menus move); false if `a` is not
/// one of them. Both boards' players do it (`m3::menu`).
pub(crate) fn system_choice(settings: &mut settings::Settings, a: &menu::Action, ctx: Option<&egui::Context>) -> bool {
    match *a {
        menu::Action::Look(look) => {
            settings.look = look;
            if let Some(ctx) = ctx {
                theme::set_look(ctx, look);
            }
        }
        menu::Action::Horizon(floor) => settings.horizon = floor,
        menu::Action::Motion(c) => {
            settings.motion = c;
            if let Some(ctx) = ctx {
                kit::motion::set_reduced(ctx, c.reduced(kit::motion::system_reduced));
            }
        }
        menu::Action::Startup(startup) => settings.startup = startup,
        menu::Action::MenuSounds(on) => settings.menu_sounds = on,
        _ => return false,
    }
    settings.save();
    true
}

/// What System settings show: `system`, the defaults for all games, with what
/// Controls sets as the kind of cabinet its page is about has it, as that
/// kind's bindings are. Both boards' players show it ([`keep_system`] takes
/// it back out).
pub(crate) fn system_shown(
    settings: &mut settings::Settings,
    pages: &pages::Pages,
    system: &GameSettings,
) -> GameSettings {
    let mut values = system.clone();
    pages::controls::lend(&settings.kind_values(pages.controls_kind()), &mut values);
    values
}

/// Keep what System settings changed from `before`, the defaults for all
/// games, in `settings` (`menu`: its pages, and where a failure is told).
/// What Controls changed is for the kind its page is about
/// ([`pages::Pages::controls_kind`]), and its other values, which are that
/// kind's too, are no change to the defaults. Both boards' players keep
/// Say which named devices wait to be set up, while a menu is open: once
/// in a notice, and their count on the menu's ways to Controls (which it
/// returns, and sets in `menu`). `own`: the bindings of the game Controls
/// would open on (None: a stand-in of the kind it opens on). Both boards'
/// players say it so (`Play::tell_devices`, `m3::Session::pad`).
pub(crate) fn tell_devices(
    menu: &mut menu::Menu,
    joy: &mut joy::Joy,
    own: Option<&romset::Bindings>,
    photo: bool,
) -> Option<u32> {
    menu.waiting = None;
    let named = |d: &joy::DeviceInfo| d.connected && d.likely && (d.class == joy::Class::Named || d.poses);
    if !joy.devices(None).iter().any(named) {
        return None;
    }
    let stand_in;
    let b = match own {
        Some(b) => b,
        None => {
            stand_in = pages::controls::stand_in_for(joy, menu.pages.controls_game());
            &stand_in
        }
    };
    let waiting = pages::controls::Controls::attention(joy, b);
    let mut said = Vec::new();
    if !photo {
        while let Some(n) = joy.notice(Some(b)) {
            said.push(n);
        }
    }
    menu.waiting = waiting;
    let shown = menu.on_pages() && menu.pages.panel().is_none();
    if let Some(text) = menu.pages.notice(&said, waiting.unwrap_or(0), shown) {
        // (While devices wait, Settings opens on Controls.)
        let them = if waiting.unwrap_or(0) > 1 { "them" } else { "it" };
        menu.notify(format!("{text}: open Settings to set {them} up"));
    }
    waiting
}

/// System settings with it (`m3::menu`).
pub(crate) fn keep_system(
    settings: &mut settings::Settings,
    menu: &mut menu::Menu,
    mut values: GameSettings,
    before: &GameSettings,
) {
    settings.hold_writes(menu.pages.dragging());
    // What was saved or taken out is in the files: the values shown are
    // read again, not written back.
    if menu.pages.commit(settings, None) {
        return;
    }
    let keys = std::mem::take(&mut menu.pages.kept);
    if !keys.is_empty() {
        let kind = romset::scopes::Scope::Cabinet(menu.pages.controls_kind());
        match settings.save_at(None, kind, &keys, &values, false) {
            Ok(saved) => println!("settings      {}: {} (saved for the kind)", kind.name(), saved.written.join(", ")),
            Err(e) => menu.error(format!("Settings not saved: {e}")),
        }
    }
    pages::controls::lend(before, &mut values);
    if values != *before {
        println!("settings      system: changed (saved for all games)");
        settings.edit_system(&values);
    }
}

/// Put `window` in the full screen or out of it, for either board's player.
/// Out of the full screen it started in (`was_windowed` false), there is no
/// earlier window to go back to: 1280x720 in the screen's middle. (Where the
/// system places windows itself, only the size is taken.)
pub(crate) fn set_fullscreen(window: &Window, on: bool, was_windowed: &mut bool) {
    window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    if on || std::mem::replace(was_windowed, true) {
        return;
    }
    let size = winit::dpi::LogicalSize::new(1280.0, 720.0);
    let _ = window.request_inner_size(size);
    if let Some(monitor) = window.current_monitor() {
        let (at, room) = (monitor.position(), monitor.size());
        let size = size.to_physical(monitor.scale_factor());
        window.set_outer_position(middle((at.x, at.y), (room.width, room.height), size));
    }
}

/// Where a window of `size` stands in the middle of a screen at `at` of `room`.
fn middle(at: (i32, i32), room: (u32, u32), size: winit::dpi::PhysicalSize<u32>) -> winit::dpi::PhysicalPosition<i32> {
    let x = at.0 + (room.0.saturating_sub(size.width) / 2) as i32;
    let y = at.1 + (room.1.saturating_sub(size.height) / 2) as i32;
    winit::dpi::PhysicalPosition::new(x, y)
}

/// The window's title while `game` plays, on either board.
fn title_of(game: &str) -> String {
    format!("{game} - reModel")
}

/// What a game's settings pages say about the system's, for `set` of either
/// board, whose values come from `sources` (`Settings::resolve`).
pub(crate) fn inherit_for(
    settings: &mut settings::Settings,
    set: &str,
    sources: &[settings::Source; KEYS.len()],
) -> menu::Inherit {
    let system = settings.system_for(set);
    let own = std::array::from_fn(|i| sources[i] == settings::Source::Game && settings.removal_changes(set, KEYS[i]));
    let scopes = settings::scope_chain(set);
    let wider = std::array::from_fn(|i| {
        use romset::scopes::Scope;
        let at = *scopes.iter().find(|s| match s {
            Scope::Cabinet(_) => sources[i] == settings::Source::Cabinet,
            Scope::BoardRevision(_) => sources[i] == settings::Source::BoardRevision,
            Scope::BoardFamily(_) => sources[i] == settings::Source::BoardFamily,
            _ => false,
        })?;
        settings.says_at(at, KEYS[i]).then_some(at)
    });
    let plain = settings.system_for("");
    menu::Inherit { system, plain, own, origins: *sources, wider }
}

/// What System settings' pages say besides the settings: the folders, and
/// the games that keep their own values; `ids` the Model 2 games found,
/// `cards` the launcher's count of games. Both boards' players show it
/// (`m3::menu`).
pub(crate) fn system_view(settings: &mut settings::Settings, ids: &[&'static str], cards: usize) -> menu::SystemView {
    let keepers = std::array::from_fn(|page| {
        let kept = settings.games_keeping(ids, &menu::page_keys(page));
        let mut named: Vec<String> =
            kept.iter().filter_map(|id| romset::games::find(id).ok()).map(|g| g.title.to_string()).collect();
        named.sort();
        named.dedup();
        named
    });
    let packs_found = match &settings.packs_root {
        Some(root) => ids.iter().filter(|id| root.join(id).join("texpack").is_dir()).count(),
        None => 0,
    };
    let shown = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string());
    menu::SystemView {
        rom: settings.rom.display().to_string(),
        look: settings.look,
        horizon: settings.horizon,
        startup: settings.startup,
        motion: settings.motion,
        games: cards,
        packs: shown(&settings.packs_root),
        packs_default: format!("{}", settings::data_dir().join("<game>").join("texpack").display()),
        packs_found,
        photos: shown(&settings.photos_root),
        photos_default: match (settings::confined_data(), dirs::picture_dir()) {
            (Some(d), _) => d.join("photos").join("<game>").display().to_string(),
            (None, Some(p)) => p.join("reModel").join("<game>").display().to_string(),
            (None, None) => settings::data_dir().join("<game>").join("photos").display().to_string(),
        },
        keepers,
        experimental: settings.experimental,
    }
}

/// Make `job` the style's close-up: the arcade original in its left half,
/// and no screen filter, which is no part of a style.
fn closeup(job: &mut draw::GameJob, values: &GameSettings, temporal: bool) {
    job.quality.filter = gpu::ScreenFilter::OFF;
    let [w, h] = CLOSEUP;
    job.compare = (values.preset != settings::Preset::Original).then(|| draw::Compare {
        before: GameSettings::default().quality(temporal),
        rect: (0, 0, w / 2, h),
        size: (w, h),
    });
}

/// The settings screen's picture of the running game: a texture of the
/// window's `size`, the game in it at `view` and `origin` as in the window,
/// so it is what the window would show. None wanted (`size` None): the
/// texture goes.
fn live_picture(
    g: &mut Gpu,
    size: Option<[u32; 2]>,
    view: &model2::video::View,
    origin: (u32, u32),
    around: Option<gunborder::Border>,
) -> Option<pages::Live> {
    live_picture_at(g, size, picture_rect(view, origin, around))
}

/// [`live_picture`] with the picture at `pic` in the texture (left, top,
/// width, height in pixels): a Model 3 set's, which has no Model 2 view.
fn live_picture_at(g: &mut Gpu, size: Option<[u32; 2]>, pic: [f32; 4]) -> Option<pages::Live> {
    let format = g.config.format;
    let core = g.drawer.core();
    live_slot(&mut g.live, core.renderer.device(), &mut core.egui, format, size, pic)
}

/// Where a Model 2 `view` drawn at `origin` is: left, top, width and height
/// in pixels.
#[cfg(test)]
fn view_rect(view: &model2::video::View, origin: (u32, u32)) -> [f32; 4] {
    picture_rect(view, origin, None)
}

/// What the settings' preview shows of a Model 2 `view` drawn at `origin`:
/// the picture, with the gun border round it when it has one (left, top,
/// width, height in pixels).
fn picture_rect(view: &model2::video::View, origin: (u32, u32), around: Option<gunborder::Border>) -> [f32; 4] {
    let picture = [origin.0, origin.1, view.width as u32, view.height as u32];
    around.map_or(picture, |b| b.outer()).map(|v| v as f32)
}

/// The part of a `size` texture the settings' preview shows, and its width
/// over its height: the picture, with the gun border round it when it has one.
#[cfg(test)]
fn live_part(
    size: [u32; 2],
    view: &model2::video::View,
    origin: (u32, u32),
    around: Option<gunborder::Border>,
) -> (egui::Rect, f32) {
    part_of(size, picture_rect(view, origin, around))
}

/// The part `pic` (left, top, width, height in pixels) of a `size` texture,
/// and its width over its height.
fn part_of(size: [u32; 2], pic: [f32; 4]) -> (egui::Rect, f32) {
    let (sw, sh) = (size[0] as f32, size[1] as f32);
    let [x, y, w, h] = pic;
    (egui::Rect::from_min_size(egui::pos2(x / sw, y / sh), egui::vec2(w / sw, h / sh)), w / h.max(1.0))
}

/// [`live_picture`]'s texture, kept in `slot` (either board's: the Model 3
/// player's menu keeps its own, `m3::menu`), the picture at `pic` in it
/// (left, top, width, height in pixels).
fn live_slot(
    slot: &mut Option<PreviewTarget>,
    device: &wgpu::Device,
    egui: &mut egui_wgpu::Renderer,
    format: wgpu::TextureFormat,
    size: Option<[u32; 2]>,
    pic: [f32; 4],
) -> Option<pages::Live> {
    if slot.as_ref().is_some_and(|t| Some(t.size) != size) {
        if let Some(old) = slot.take() {
            egui.free_texture(&old.id);
        }
    }
    let size = size?;
    if slot.is_none() {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("settings preview"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let tv = texture.create_view(&Default::default());
        let id = egui.register_native_texture(device, &tv, wgpu::FilterMode::Linear);
        *slot = Some(PreviewTarget { texture, view: tv, id, size });
    }
    let (uv, aspect) = part_of(size, pic);
    Some(pages::Live { texture: slot.as_ref()?.id, uv, aspect })
}

/// The launcher's preview: the game drawn into a texture egui shows.
struct PreviewTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    id: egui::TextureId,
    size: [u32; 2],
}

/// The launcher's preview texture, `size` (made again at another size),
/// in the surface's format, for either board's preview: its view and egui's
/// id of it.
fn preview_target(g: &mut Gpu, [pw, ph]: [u32; 2]) -> (wgpu::TextureView, egui::TextureId) {
    let format = g.config.format;
    let core = g.drawer.core();
    if g.preview.as_ref().is_none_or(|p| p.size != [pw, ph]) {
        let texture = core.renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("preview"),
            size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // (Copied from, as the window is, for what spills beside
            // the picture.)
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let device = core.renderer.device();
        let id = match &g.preview {
            Some(p) => {
                core.egui.update_egui_texture_from_wgpu_texture(device, &view, wgpu::FilterMode::Linear, p.id);
                p.id
            }
            None => core.egui.register_native_texture(device, &view, wgpu::FilterMode::Linear),
        };
        g.preview = Some(PreviewTarget { texture, view, id, size: [pw, ph] });
    }
    let pt = g.preview.as_ref().expect("made");
    (pt.view.clone(), pt.id)
}

struct Gpu {
    window: Arc<Window>,
    config: wgpu::SurfaceConfiguration,
    view: model2::video::View,
    origin: (u32, u32),
    /// The display's refresh rate (Hz), if known.
    refresh: Option<f64>,
    overlay: Overlay,
    preview: Option<PreviewTarget>,
    preview_window: Option<PreviewWindow>,
    /// The small copy of it that the launcher's light comes from.
    glow: Option<glow::Glow>,
    /// The settings screen's preview of the running game, while it is up.
    live: Option<PreviewTarget>,
    /// The horizon behind a start, while one is held.
    ground: Option<PreviewTarget>,
    /// Print's quiet ground under the menu's pages, and what it was drawn
    /// from: drawn again only when that changes.
    scene: Option<(PreviewTarget, Vec<u8>)>,
    /// The surface, renderer and the frame drawn: on the draw thread while
    /// a draw is in flight (`draw::Drawer::core` waits for it).
    drawer: draw::Drawer,
    /// The texture pack counters of the last frame drawn.
    pack_stats: gpu::PackStats,
    /// Link play: each machine's view and where it is in the window.
    link: Option<LinkView>,
    /// The surface can be copied from (the surround's spill needs it).
    copy_src_offered: bool,
    /// `--perf-log`: the window size and fullscreen state last logged.
    noted: (u32, u32, bool),
}

/// Link play's layout of the window (`Play::link_views`).
struct LinkView {
    /// Each machine's view and its top-left corner in the window.
    views: Vec<(model2::video::View, (u32, u32))>,
    /// The cell of the window each has, and the fourth quadrant, empty,
    /// of three.
    cells: Vec<link::Cell>,
    empty: Option<link::Cell>,
}

/// Status line counters for the current one-second window.
struct Stats {
    start: Instant,
    emulated: u32,
    drawn: u32,
    emulating: Duration,
    /// Host time drawing (not waiting for vsync), on the draw thread or
    /// the main thread.
    drawing: Duration,
    /// Main thread time copying the frame for drawing and laying out the
    /// overlay, and waiting for the draw thread to finish the frame before.
    capturing: Duration,
    waiting: Duration,
    /// Bytes the frame copies moved.
    copied: usize,
    /// Redraws that showed no new game frame, and the longest time between
    /// new frames.
    repeats: u32,
    longest_gap: Duration,
    last_new: Instant,
    reports: u64,
    surface_misses: u64,
    /// `--perf-log`: surface acquires that waited over a refresh, the
    /// longest acquire, and the GPU's time per frame (number measured, sum
    /// and longest, milliseconds).
    acquire_over: u32,
    acquire_max: Duration,
    gpu_n: u32,
    gpu_sum: f64,
    gpu_max: f32,
    /// Frames drawn with the previous frame's polygons (the geometrizer
    /// wasn't done in time).
    geo_late: u32,
    /// Smooth motion: in-betweens drawn, and the host time computing them.
    smooth: u32,
    smoothing: Duration,
    /// Run-ahead: times it ran (once a redraw with new frames), and the
    /// host time copying the game and running the frames ahead.
    ahead: u32,
    run_ahead: Duration,
    /// Smooth shading: draws shaded, the host time it took (repeats
    /// none), and the last one's level as drawn, lit and drawn polygons.
    shaded: u32,
    shading: Duration,
    shading_as: Option<(gpu::Shading, u32, u32)>,
}

impl Stats {
    /// `--perf-log`: count a surface acquire that waited over a refresh
    /// (`refresh`: the display's rate in Hz, if known).
    fn note_acquire(&mut self, wait: Duration, refresh: Option<f64>) {
        if wait.as_secs_f64() > refresh.map_or(1.0 / FPS, |hz| 1.0 / hz) {
            self.acquire_over += 1;
        }
        self.acquire_max = self.acquire_max.max(wait);
    }

    fn new() -> Self {
        Stats {
            start: Instant::now(),
            emulated: 0,
            drawn: 0,
            emulating: Duration::ZERO,
            drawing: Duration::ZERO,
            capturing: Duration::ZERO,
            waiting: Duration::ZERO,
            copied: 0,
            repeats: 0,
            longest_gap: Duration::ZERO,
            last_new: Instant::now(),
            reports: 0,
            surface_misses: 0,
            acquire_over: 0,
            acquire_max: Duration::ZERO,
            gpu_n: 0,
            gpu_sum: 0.0,
            gpu_max: 0.0,
            geo_late: 0,
            smooth: 0,
            smoothing: Duration::ZERO,
            ahead: 0,
            run_ahead: Duration::ZERO,
            shaded: 0,
            shading: Duration::ZERO,
            shading_as: None,
        }
    }
}

/// `--perf-log`: how the game runs in the seconds after a pause, a line
/// each second (redraws, frames run, redraws that ran none or several, the
/// audio's step and queue), so a pacing oddity at resume can be told from
/// the steady state.
struct ResumeWatch {
    at: Instant,
    second: u32,
    redraws: u32,
    frames: u32,
    none: u32,
    several: u32,
    step: (f64, f64),
    queue: (f64, f64),
}

impl ResumeWatch {
    const SECONDS: u32 = 6;

    fn new(at: Instant) -> Self {
        ResumeWatch {
            at,
            second: 0,
            redraws: 0,
            frames: 0,
            none: 0,
            several: 0,
            step: (f64::MAX, 0.0),
            queue: (f64::MAX, 0.0),
        }
    }

    /// One redraw ran `ran` frames, with the audio at `step` and `queued`
    /// seconds if there is sound. A line when a second is over; true when
    /// the watch is.
    fn redraw(&mut self, now: Instant, ran: u32, sound: Option<(f64, f64)>) -> bool {
        self.redraws += 1;
        self.frames += ran;
        self.none += (ran == 0) as u32;
        self.several += (ran > 1) as u32;
        if let Some((step, q)) = sound {
            self.step = (self.step.0.min(step), self.step.1.max(step));
            self.queue = (self.queue.0.min(q), self.queue.1.max(q));
        }
        if (now - self.at).as_secs_f64() < (self.second + 1) as f64 {
            return false;
        }
        self.second += 1;
        let audio = if self.queue.0 <= self.queue.1 {
            format!(
                "; audio step {:.4} to {:.4}, queue {:.0} to {:.0} ms",
                self.step.0,
                self.step.1,
                self.queue.0 * 1000.0,
                self.queue.1 * 1000.0
            )
        } else {
            String::new()
        };
        perf::emit(&format!(
            "{}resume +{} s   {} redraws, {} frames run, {} redraws ran none, {} ran several{audio}",
            perf::stamp(),
            self.second,
            self.redraws,
            self.frames,
            self.none,
            self.several
        ));
        *self = ResumeWatch { at: self.at, second: self.second, ..ResumeWatch::new(self.at) };
        self.second >= Self::SECONDS
    }
}

/// The launcher's preview as it runs: when it first showed, and since when
/// it's fading out (the selection moved).
#[derive(Default)]
struct PreviewState {
    shown: Option<Instant>,
    /// When the launcher last woke from resting (its sound fades in again).
    woke: Option<Instant>,
    /// The preview texture's size when the game was last drawn into it.
    drawn_size: Option<[u32; 2]>,
    leaving: Option<Instant>,
    /// The frame it started at, the one that shows the game well.
    from: u64,
    /// What Settings' picture of it was last drawn with.
    sampled: Option<([u32; 2], GameSettings)>,
    /// Games that can't be previewed, and why.
    failed: preview::Failed,
    /// The game whose preview is wanted (the selected card's).
    wanted: Option<String>,
    /// The preview window's clocks while its preview is on the way.
    window: preview_window::Clock,
}

/// The preview window drawn while its preview is on the way.
struct PreviewWindow {
    pass: preview_window::Pass,
    target: Option<PreviewTarget>,
    /// What is in the target.
    drawn: Option<(preview_window::State, &'static str, [egui::TextureId; 2], look::Look)>,
}

/// A named device's button, for wheel force: its stop button, and what the
/// first run takes.
pub(crate) fn wheel_input(wheel: &mut wheel_force::Force, e: &joy::source::SrcEvent, now: Instant) {
    if let joy::source::SrcEvent::Value(id, element, value) = e {
        wheel.input(*id, *element, *value, now);
    }
}

/// One thing a controller said, as `poll_pads` hears it from gilrs.
struct Heard {
    id: gilrs::GamepadId,
    /// What it says of who plays, and what of it the menus and game take.
    said: Option<players::wiring::PadEv>,
    input: Option<pad::Event>,
    /// Read as a named device (a wheel, a gun set up).
    named: bool,
    at: Instant,
    name: String,
    vendor: Option<u16>,
    /// Its key and line of detail, where it is new.
    key: Option<(players::PadKey, String)>,
}

struct Play {
    opts: Options,
    settings: Settings,
    /// The settings of the game playing (or selected in the launcher),
    /// where each came from, and as last applied to its machine.
    values: GameSettings,
    sources: [Source; KEYS.len()],
    applied: GameSettings,
    values_for: String,
    session: Option<Session>,
    /// Playable games in the ROM folder.
    games: Vec<&'static romset::Game>,
    /// Those games and the Model 3 sets there, every one.
    found: Vec<romset::catalogue::Entry>,
    /// What the launcher lists of them: the ready ones, and the
    /// experimental ones too with "Show experimental games" on
    /// (`library::shown`).
    entries: Vec<romset::catalogue::Entry>,
    /// A Model 3 set playing (`m3::Session`), in this window and on this
    /// GPU device; the count of sessions started, which tags their wakes
    /// (a wake of one that has closed is dropped); one made ready before
    /// the window opened (`--game`, `--model3`), started as it opens; and
    /// whether the player is only that set (`--model3`), so it quits when
    /// the set ends rather than go back to the launcher.
    m3: Option<m3::Session>,
    m3_count: u64,
    m3_pending: Option<m3::Prepared>,
    /// The launcher's start cover for the Model 3 set made ready (`start_m3_with`),
    /// the player's `starting` once its session starts (`open_m3`).
    m3_cover: Option<starting::Starting>,
    m3_only: bool,
    /// Whether each Model 3 set looked at has a music board (its Sound
    /// page's levels and its default mix), by its zips' lists.
    m3_music: HashMap<&'static str, bool>,
    /// The start page, the folder chooser and the scan in flight.
    start: pages::start::Start,
    menu: menu::Menu,
    /// The save slots as the menu lists them, read when it opens and
    /// after a save (None: read again).
    slot_cache: Option<Vec<Option<saves::SlotInfo>>>,
    launcher: launcher::Launcher,
    previews: preview::Previews,
    /// The last preview's chips, for the start that follows it: the folder
    /// they were read from and its files as they were, the set and the chips.
    preview_roms: Option<(PathBuf, preview::Files, &'static str, preview::Chips)>,
    preview: PreviewState,
    /// The launcher's preview of a Model 3 set: its session (`m3::Session`
    /// with `Args::preview`), as `session` holds a Model 2 game's preview.
    /// (A field of its own: `session` is a Model 2 machine's, and `m3` the
    /// Model 3 set being played, which takes the window's input and redraws.)
    m3_preview: Option<m3::Session>,
    /// The bindings the launcher's Controls page edits (its game's).
    launcher_bindings: Option<romset::Bindings>,
    splash: splash::Splash,
    /// The game's bezel art: decoded when the game starts, a texture once
    /// it's first drawn.
    /// The player's frame for the game and the surround's lookups and state
    /// (`surround::session`).
    surround: surround::session::Surround,
    /// Redraws left in which the surface is still copyable after a surround
    /// job last read the picture (so it is not reconfigured at each flicker).
    copy_hold: u32,
    gpu: Option<Gpu>,
    keys: HashSet<KeyCode>,
    /// Presses since the game last read its inputs (`controls::Taps`): a tap shorter than a
    /// frame still reaches it.
    taps: controls::Taps,
    /// Every pad's buttons, each with its own gate (`padhub`).
    hub: padhub::PadHub<gilrs::GamepadId>,
    gilrs: Option<Gilrs>,
    /// What controllers say in a test, heard by `poll_pads` as gilrs's own.
    #[cfg(test)]
    fake_pads: Vec<Heard>,
    /// Wheels, pedals and other devices that are not pads (`joy`), and a
    /// dump played as if its devices were here (`--joy-replay`).
    joy: joy::Joy,
    joy_replay: Option<joy::source::Replay>,
    /// `gilrs` was built with its force feedback thread (a setting asked for
    /// rumble at start-up).
    ff_main: bool,
    /// The second gilrs, built with force feedback the first time rumble is
    /// wanted without `ff_main` (`ff::Host`); dropped when nothing wants it.
    ff_own: Option<Gilrs>,
    /// Test rumble, while it runs.
    ff_test: Option<FfTest>,
    /// The gamepad last used (a button or stick moved): keyboards' media-key
    /// interfaces show up as gamepads too, so wait to see which one plays.
    pad: Option<gilrs::GamepadId>,
    /// The gamepad driving the launcher or menu, and what it asked for
    /// this frame.
    pad_nav: pad::PadNav,
    /// Sticks pointed guns at the last pad poll ([`Play::pointing_guns`]).
    pointing: bool,
    view_tap: pages::ViewTap,
    /// LT and RT down in the scripted presses (`--nav`), which no gamepad's
    /// state shows.
    triggers: pad::Triggers,
    /// The pad's presses for the menu and the launcher, each with whether it
    /// is a held direction repeating.
    navs: Vec<(launcher::Nav, bool)>,
    /// Between the pad and the game: the menu's buttons, and buttons kept
    /// from the game.
    gate: pad::Gate,
    /// Operator mode (the pad walks the game's test menu), while it is on.
    operator: Option<operator::Mode>,
    /// Select+X was pressed once, and wants a second (`operator::CONFIRM`).
    operator_armed: Option<Instant>,
    /// Light guns: the mouse (window position, None outside the window; left
    /// and right buttons), and whether it has been over the window.
    mouse: Option<(f64, f64)>,
    mouse_there: bool,
    /// The mouse's pointer, a crosshair over gun games.
    pointer: sight::Shown,
    mouse_buttons: [bool; 2],
    /// Who plays (`players`), and what each player's controls keep between
    /// frames (`cabinet`).
    who: players::Players<gilrs::GamepadId>,
    cabinet: cabinet::Cabinet<gilrs::GamepadId>,
    /// Both shoulder buttons held, on the Players screen.
    shoulders: players::Shoulders<gilrs::GamepadId>,
    /// The Players screen, while it is open (over the launcher or the menu), and the
    /// keys it names for the keyboard's line.
    players: Option<launcher::PlayersScreen>,
    /// That page while its card's Buttons has Controls up.
    players_held: Option<launcher::PlayersScreen>,
    /// The box over a game that has lost a player's controller, and those
    /// played on without (`lost::Watch`, a Model 3 set's too).
    lost: lost::Watch,
    /// Keys pressed under that box: not the game's until let go.
    held_back: std::collections::HashSet<KeyCode>,
    /// The controls of the Players screen's game, as it was opened with.
    players_bindings: Option<romset::Bindings>,
    /// Real time that emulated frame 0 corresponds to.
    epoch: Instant,
    /// Smooth motion: when the newest game frame was first drawn.
    smooth_at: Instant,
    /// A game started from the launcher: since when (fading in).
    game_fade: Option<Instant>,
    redraws: u64,
    /// Draws that panicked (`draw::run_guarded`), in all and in a row: at
    /// `DRAW_FAILURES_TO_QUIT` in a row the player quits.
    draw_failures: u64,
    draw_failures_in_row: u32,
    /// The display as last logged (`describe_display`).
    display: String,
    /// Audio underruns as last logged, and when.
    underruns_logged: u64,
    /// The launcher has been shown this run (for the problem report).
    launcher_seen: bool,
    underrun_logged_at: Option<Instant>,
    /// Following the display: refreshes counted since the game started
    /// following it, and the fraction of one carried over (see `emulate`).
    refreshes: u64,
    refresh_part: f64,
    /// Frames due at the display's pace that a redraw had no room to run
    /// (`CATCH_UP`): run by the next one (`OWED_MAX`), so a late redraw and
    /// the burst after it keep the game's speed.
    owed: u64,
    /// When `emulate` last ran (for the audio rate control).
    last_emulate: Option<Instant>,
    /// The report pages were open at the last poll (its frame is taken when they open).
    report_was_open: bool,
    /// Since when the game has been paused (the menu, photo mode), and the
    /// first seconds after it ran again, for `--perf-log` (`ResumeWatch`).
    paused_at: Option<Instant>,
    resume_watch: Option<ResumeWatch>,
    /// A network game: when its frames run (woken from `about_to_wait`; the redraws only show
    /// them), and the audio rate's view of its holds.
    net_pacer: linknet::NetPacer,
    net_wake_at: Option<Instant>,
    net_feed: sound::NetFeed,
    /// The service or test input was pressed last frame of a network game (the toast says so once).
    net_op_toast: bool,
    /// Host time per game frame (emulating, waiting for the geometrizer and
    /// drawing, not waiting for vsync; with the drawing on the draw thread,
    /// the busier of the two threads), smoothed, in seconds; and whether
    /// that is too slow to follow the display (then the clock paces).
    sync: sync::Sync,
    /// What a displayed frame costs without run-ahead, smoothed: emulating
    /// a frame, the main thread's copy of it and overlay, and drawing, in
    /// seconds, and the redraws they come from (for `run_ahead_room`).
    emulate_cost: f64,
    overhead_cost: f64,
    draw_cost: f64,
    cost_frames: u32,
    /// The performance overlay, as the Model 3 player keeps it too
    /// (`overlay::State`: the setting shown, its samples, the last draw's
    /// host and GPU time and the present rate, which `--perf-log` reads
    /// as well), and whether the GPU's time is measured at all (the device
    /// was opened with `--perf-log` or an overlay on).
    perf_overlay: overlay::State,
    gpu_timed: bool,
    /// The too-slow rule of the screen filters, and the filter the last
    /// captured frame is drawn with.
    filter_watch: tooslow::Watch,
    drawn_filter: gpu::Filter,
    /// Overlap: emulate the next frame while the draw thread draws, when
    /// the draw is done or at this time, whichever comes first
    /// (`next_start`); waiting for it now.
    waiting: Option<Instant>,
    /// Smoothed host time of a redraw's emulation with frames, run-ahead
    /// included, in seconds (`next_start`).
    emulate_redraw: f64,
    /// `--frame-log`: the file, and what the picture in flight is (the
    /// shown machine's frame, whether that is run-ahead's, whether its
    /// polygons are the frame before's).
    frame_log: Option<std::io::BufWriter<std::fs::File>>,
    /// `--sound-log`: the file.
    sound_log: Option<std::io::BufWriter<std::fs::File>>,
    /// Controller rumble for the running game (`ff`), and `--ff-log`'s file.
    ff: Option<ff::Run>,
    ff_log: Option<std::io::BufWriter<std::fs::File>>,
    /// A Model 3 set's rumble (`m3_ff`): the settings it was started with,
    /// and whether `ff_log` is the set's `--ff-log` (closed as it ends).
    m3_ff_values: Option<(ff::Mode, Option<u8>)>,
    ff_log_m3: bool,
    /// A Model 3 set with no decoder and a `--ff-log`: its bytes are
    /// logged as they are (`ff::raw_line`), for reading them.
    m3_ff_raw: bool,
    /// `--stick-log`: the log.
    stick_log: Option<sticklog::StickLog>,
    /// `--record`: the recording of the game being played, and whether
    /// one was made (only the first game of a run is recorded).
    rec: Option<rec::Rec>,
    rec_used: bool,
    /// `--replay`: the recording being played back (`live`).
    live: Option<live::Live>,
    /// The replay's end was reported: the exit code (1 if it diverged).
    live_exit: Option<i32>,
    /// [`Play::quit`] ran, and [`Play::shut_down`].
    quitting: bool,
    /// `exiting` has saved the place and the memory: not a second time.
    kept: bool,
    shut: bool,
    /// `--record-tour`: the inputs played so far, from power-on.
    tour_rec: Option<model2::input::Recorder>,
    /// `--record-tour` ended early (see where it is sampled).
    tour_rec_stopped: bool,
    /// The quick A/B toggle (F6, Select+B): the steering feel is set aside
    /// for Direct. Not saved; a new game starts without it.
    steer_ab: bool,
    drawing: Option<(u64, bool, bool)>,
    /// For the draw thread to wake the event loop.
    proxy: Option<winit::event_loop::EventLoopProxy<Wake>>,
    /// The host time the last `emulate` spent on the game's own frames,
    /// not the run-ahead.
    real_emulate: Duration,
    stats: Stats,
    started: Instant,
    /// `--stress-settings`.
    stress: Option<stress::Stress>,
    /// The texture pack set on the renderer.
    pack: PackState,
    /// The packs of the views beyond the first in link play (`link_pack`).
    view_packs: Vec<PackState>,
    look: LookState,
    /// Anisotropic filtering the GPU has (`gpu::max_anisotropy`).
    max_anisotropy: u8,
    /// The GPU can do temporal anti-aliasing (`gpu::temporal_supported`).
    temporal_supported: bool,
    /// Photo mode, while it's open.
    photo: Option<photo::Mode>,
    /// Photo mode, or the menu over a paused game, with nothing changing:
    /// gamepads are read then, and the next redraw waits for input, a pad
    /// event or `idle_redraw_at` (`photo::Play::photo_idle`,
    /// `Play::menu_idle`).
    idle_wake: Option<Instant>,
    /// With `idle_wake`: when to redraw anyway (egui's time, `stay=`'s, the
    /// menu's heartbeat).
    idle_redraw_at: Option<Instant>,
    /// Gamepad events read so far (an idle photo mode or menu reads them
    /// between redraws, and redraws when there were any).
    pad_events: u64,
    /// Redraws in a row of the menu over a paused game with nothing
    /// changing (`Play::menu_idle`), or of the launcher resting.
    menu_quiet: u32,
    /// The window has the keyboard focus (as winit last said).
    focused: bool,
    /// The last key, mouse, touch or gamepad input, or the window gaining
    /// focus (`LAUNCHER_REST`).
    last_input: Instant,
    /// The launcher is resting (`Play::launcher_should_rest`).
    launcher_rested: bool,
    /// The launcher is calm: only its backdrop moves, redrawn every
    /// `LAUNCHER_CALM` (`Play::launcher_idle`).
    launcher_calm: bool,
    /// The modifier keys held (`fullscreen_key`).
    modifiers: ModifiersState,
    /// The horizon under Channels and the Wall.
    horizon: horizon::Horizon,
    /// Print's side step on a change of game: the game's place, when it came
    /// and from which side.
    print_step: (usize, f64, f32),
    /// A start from the launcher under way, a return to it, and where the
    /// launcher last showed its chosen game.
    starting: Option<starting::Starting>,
    /// Asked for in the launcher, to be loaded once its picture is up.
    pending: Option<(String, library::Start, usize)>,
    /// What the launcher showed last ([`launcher::Launcher::in_front`]).
    in_front: Option<(launcher::Section, bool, Option<&'static str>)>,
    /// The frame just drawn showed its picture whole: load after presenting.
    load_now: bool,
    returning: Option<starting::Returning>,
    shown_at: Option<starting::Shown>,
    /// The menus' sounds.
    cues: menusound::Player,
    /// The sounds of the menu over a Model 2 game (a Model 3 session has its own).
    menu_sound: menusound::OverGame,
    /// Buttons kept from the game for lifting a start, until they are let go.
    lift: starting::Lift,
    /// The game just left kept its place.
    place_kept: bool,
    /// The first look is owed: a new install, and this run is on the way into
    /// the launcher (no game named, somebody there).
    ask_first_look: bool,
    /// The first look, while it is up (`first_walk`).
    walk: Option<first_walk::Walk>,
    /// A direct start on a new install is to say where the picture, bezel and
    /// screen shape are changed, once its game shows.
    tell_picture: bool,
    /// A first start opened full screen: the launcher is to say the way out.
    tell_fullscreen: bool,
    /// The window has been a window: its size and place are the player's.
    was_windowed: bool,
    /// When each game was last played, and for how long.
    playtime: playtime::Records,
    /// The launcher's redraws in a row that got no picture because the window
    /// isn't being shown (`Play::launcher_missed`).
    launcher_unseen: u32,
    /// A game's draws in a row refused at once because the window is hidden
    /// (`draw::Report::occluded`).
    game_unseen: u32,
    /// While they are: when the next redraw may run (`Play::unseen_wait`).
    unseen_next: Option<Instant>,
}

/// The texture pack the renderer draws with (`Play::sync_pack`).
#[derive(Default)]
struct PackState {
    /// The directory wanted (None: no pack).
    dir: Option<PathBuf>,
    /// Images and material map files in it, or why it can't be used.
    loaded: Option<Result<(usize, usize), String>>,
}

/// The look the renderer draws with (`Play::look_current`): the base look
/// from its file (watched for changes) or the built-in Comic defaults.
struct LookState {
    path: Option<PathBuf>,
    mtime: Option<std::time::SystemTime>,
    base: Arc<model2::look::Look>,
    /// Bumped when the base changes.
    generation: u64,
    checked: Option<Instant>,
    /// The look built from `base` and the tuning, and what it was built
    /// from.
    built: Option<LookBuilt>,
}

/// A look built from (base generation, look on, tuning), and the result.
type LookBuilt = (u64, bool, std::collections::BTreeMap<String, String>, Option<Arc<model2::look::Look>>);

impl Default for LookState {
    fn default() -> Self {
        LookState {
            path: None,
            mtime: None,
            base: Arc::new(model2::look::Look::comic()),
            generation: 0,
            checked: None,
            built: None,
        }
    }
}

/// Host time one game frame may take: a refresh when following the
/// display (two at about 120 Hz), else the game's frame period.
fn frame_budget(refresh: Option<f64>, exact: bool) -> Duration {
    let per_refresh = refresh.filter(|_| !exact).and_then(|hz| refresh_divisor(hz).map(|k| 1.0 / (hz * k)));
    Duration::from_secs_f64(per_refresh.unwrap_or(1.0 / FPS))
}

/// `REMODEL_TEST_NET_PHASE_MS=N` (test only): at frame `NET_PHASE_FRAME` of a network game this
/// machine's frame schedule moves N milliseconds later, a steady offset from the others made on
/// purpose (after the start-up, which would absorb it). Nothing in the records, D or a hash
/// moves, only when a frame runs.
const NET_PHASE_FRAME: u64 = 600;

/// `REMODEL_TEST_SLOW_EMU=F` (test only; 0.5 up to but not 1): this machine's own clock
/// runs at F of the arcade's, as a slow computer would make F of the frames a
/// second, to measure the audio's rate control against steady slowness
/// (docs/play.md, "Test hooks"). It applies wherever the game follows the
/// clock, not a display (a network game, `--exact`, variable refresh, a
/// headless run), and every conversion between frames and the clock's time.
fn slow_emu() -> f64 {
    static F: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *F.get_or_init(|| {
        let f = std::env::var("REMODEL_TEST_SLOW_EMU").ok().and_then(|v| v.parse::<f64>().ok());
        f.filter(|f| (0.5..1.0).contains(f)).unwrap_or(1.0)
    })
}

/// The frames a second this machine's clock makes (`FPS`, but for the test hook).
fn clock_fps() -> f64 {
    FPS * slow_emu()
}

fn net_phase() -> Duration {
    static PHASE: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *PHASE.get_or_init(|| {
        let ms = std::env::var("REMODEL_TEST_NET_PHASE_MS")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0);
        Duration::from_secs_f64(ms.unwrap_or(0.0) / 1000.0)
    })
}

/// Game frames per display refresh when the game can follow a display of
/// `hz`: 1 within about 5% below to 10% above the game's rate (60 Hz), 1/2
/// at about twice that (120 Hz); None for any other rate (the game then
/// follows the clock, or the in-between frames fill the gap).
fn refresh_divisor(hz: f64) -> Option<f64> {
    pacing::divisor(hz, FPS)
}

/// The refresh rate (Hz) of the monitor `window` is on, if known (the
/// Model 3 player's too).
pub(crate) fn refresh_hz(window: &Window) -> Option<f64> {
    // Test only (docs/play.md, network play): a headless compositor reports no rate.
    if let Some(hz) = std::env::var("REMODEL_TEST_REFRESH_HZ").ok().and_then(|v| v.parse::<f64>().ok()) {
        return Some(hz);
    }
    known_hz(window.current_monitor()?.refresh_rate_millihertz())
}

/// A monitor's refresh rate in Hz from its millihertz; one that says 0 (a
/// virtual or headless display) has not said, and nothing may divide by it.
fn known_hz(millihertz: Option<u32>) -> Option<f64> {
    millihertz.filter(|&m| m > 0).map(|m| f64::from(m) / 1000.0)
}

#[cfg(test)]
mod refresh_tests {
    #[test]
    fn a_display_of_0_hz_has_no_known_rate() {
        assert_eq!(super::known_hz(Some(0)), None);
        assert_eq!(super::known_hz(None), None);
        assert_eq!(super::known_hz(Some(59_950)), Some(59.95));
    }
}

/// A controller for the system summary: name, GUID, ids, how gilrs maps it.
fn describe_pad(p: &gilrs::Gamepad) -> String {
    let ids = match (p.vendor_id(), p.product_id()) {
        (Some(v), Some(d)) => format!(", usb {v:04x}:{d:04x}"),
        _ => String::new(),
    };
    let steam = if p.name().to_lowercase().contains("steam") {
        "; named Steam: Steam Input may be translating it (a guess from the name)"
    } else {
        ""
    };
    format!(
        "{} (guid {}{ids}, system name \"{}\", mapping {:?}, force feedback {}{}, {}{steam})",
        p.name(),
        inputcheck::pad_guid(p),
        p.os_name(),
        p.mapping_source(),
        p.is_ff_supported(),
        ff::listed_note(p),
        if p.is_connected() { "connected" } else { "not connected" }
    )
}

/// For the log: the monitor the window is on, its refresh rate and scale.
fn describe_display(window: &Window) -> String {
    let m = window.current_monitor();
    let name = m.as_ref().and_then(|m| m.name()).unwrap_or_else(|| "an unknown monitor".into());
    let size = m.as_ref().map(|m| m.size());
    format!(
        "{name}{}, {}, scale {}",
        size.map_or(String::new(), |s| format!(" ({}x{})", s.width, s.height)),
        refresh_hz(window).map_or("refresh rate unknown".to_string(), |hz| format!("{hz:.2} Hz")),
        window.scale_factor()
    )
}

/// A gain in dB for a linear fade `f` (0..1).
fn fade_db(f: f32) -> f32 {
    20.0 * f.clamp(0.001, 1.0).log10()
}

/// Test rumble (Steering and rumble page): the motors on, until `until`.
struct FfTest {
    /// Stops the motors when dropped.
    _out: ff::Output,
    until: Instant,
}

impl Play {
    /// Find the playable games in the ROM folder, here and now.
    fn scan(&mut self) {
        if let Some(found) = folders::scan_now(&self.settings.rom, &mut |_| true) {
            self.start.scanned(&found);
            self.apply_found(found);
        }
    }

    /// Use what a scan found, and its folder from now on.
    fn apply_found(&mut self, found: folders::Found) {
        if found.root != self.settings.rom {
            self.settings.rom = found.root;
            self.settings.save();
        }
        self.games = found.sets.iter().filter_map(|s| romset::games::playable(s)).collect();
        // Model 3 sets: as a Model 2 set is listed (`m3::launch::listed`).
        let rom = &self.settings.rom;
        let m3: Vec<romset::catalogue::Entry> =
            romset::games::model3::SETS.iter().filter(|e| m3::launch::listed(e, rom)).copied().collect();
        self.found = self.games.iter().map(|g| romset::catalogue::Entry::model2(g)).chain(m3).collect();
        self.entries = library::shown(&self.found, self.settings.experimental);
        // What could not be previewed may have been repaired; and what was
        // read or being read may no longer be what is there.
        self.preview.failed.clear();
        self.preview_roms = None;
        self.previews.cancel_all();
        self.close_m3_preview();
        self.launcher.player_name = self.opts.name.clone().unwrap_or_else(|| self.settings.player_name.clone());
        self.launcher.photo_dir = self.opts.photo_dir.clone();
        self.launcher.set_versions(&self.settings.versions);
        self.launcher.set_games(&self.entries, &self.settings.recent);
        self.launcher.rescanned();
        self.launcher.read_places(saves::dir);
    }

    /// Whether the Model 3 set `entry` has a music board (false if its
    /// zips don't open: its Sound page then has one level).
    fn m3_music(&mut self, entry: &romset::catalogue::Entry) -> bool {
        if let Some(&music) = self.m3_music.get(entry.id) {
            return music;
        }
        let borrows: Vec<String> = entry.borrows.iter().map(|b| b.to_string()).collect();
        let music =
            model3::rom::Set::open_with(&self.settings.rom, entry.id, &borrows, romset::games::model3::files(entry.id))
                .is_ok_and(|set| model3::rom::has_music(&set));
        self.m3_music.insert(entry.id, music);
        music
    }

    /// The settings of `set` (a set's place in the settings,
    /// `library::home`) and where each came from: a Model 3 set's as its
    /// player reads them (`m3::menu::resolve`), so what the launcher shows
    /// and writes is what that player plays with.
    fn resolve_for(&mut self, set: &str) -> (GameSettings, [Source; KEYS.len()]) {
        let m3 = set.strip_prefix("model3/").and_then(romset::catalogue::model3);
        match m3 {
            Some(entry) => {
                let music = self.m3_music(entry);
                m3::menu::resolve(&mut self.settings, entry.id, music)
            }
            None => self.settings.resolve(set),
        }
    }

    /// Take what the scan's thread has found, wherever the player is.
    fn poll_scan(&mut self) {
        match self.start.poll(&self.settings.rom, !self.found.is_empty()) {
            Some(Ok(found)) => {
                self.apply_found(found);
                self.redraw();
            }
            Some(Err(why)) => {
                match self.found.is_empty() {
                    true => self.start.why = Some(format!("Couldn't look for games: {why}.")),
                    // (Nothing was lost: it need not stay as an error does.)
                    false => self.menu.warn(format!("Couldn't look for games: {why}")),
                }
                self.redraw();
            }
            None => {}
        }
    }

    /// Do what the start page or the folder chooser asked for.
    fn folder_chosen(&mut self, out: pages::start::Out) {
        use menu::Folder;
        use pages::start::Out;
        match out {
            Out::Use(Folder::Roms, path) => {
                if let Some(p) = path {
                    self.settings.keep_opened(&p);
                    self.start.scan(p);
                }
                return;
            }
            Out::Use(Folder::Packs, path) => self.settings.packs_root = path,
            Out::Use(Folder::Photos, path) => self.settings.photos_root = path,
            Out::ShowExperimental => return self.show_experimental(true),
            Out::Quit => return,
        }
        self.settings.use_folders();
        self.settings.save();
    }

    /// Use `set`'s settings (resolved from the layers) from now on.
    fn use_values(&mut self, set: &str) {
        let (v, src) = self.resolve_for(set);
        // `--record`: each setting of the running game that is not what it was.
        if self.rec.is_some() && self.values_for == set && self.session.as_ref().is_some_and(|s| s.game.id == set) {
            let changed: Vec<String> = KEYS
                .iter()
                .filter(|k| v.get(k) != self.values.get(k))
                .map(|k| format!("set {k}={}", model2::recording::escape_value(&v.get(k))))
                .collect();
            for e in changed {
                self.rec_event(e);
            }
        }
        // The A/B flip belongs to the feel it was made on: a changed saved
        // feel (the Controls page, a settings reload) ends it.
        if v.tuning.feel != self.values.tuning.feel {
            self.steer_ab = false;
        }
        self.values = v;
        self.sources = src;
        if self.values_for != set {
            self.values_for = set.to_string();
            self.applied = self.values.clone();
        }
        self.apply_values();
    }

    /// Put the first look up once the games are known and nothing else has
    /// the window; it is asked once, so it counts as shown from here.
    fn start_walk(&mut self) {
        let clear = self.launcher.open && !self.menu.open && self.players.is_none() && !self.start.busy();
        let covered = self.start.covers(self.games.is_empty(), self.menu.open);
        // (It comes up under the splash, so the launcher is not seen first:
        // the splash takes the presses until it has gone.)
        if !self.ask_first_look || !clear || covered {
            return;
        }
        self.ask_first_look = false;
        let failed = |id: &str| self.preview.failed.why(id).is_some();
        let game = first_walk::preview_game(&self.games, failed);
        let values = self.settings.system_for(game.map_or("", |g| g.id));
        let mut walk = first_walk::Walk::new(game, &values);
        walk.page.kit.set_source(self.start.kit.source());
        self.walk = Some(walk);
        self.settings.first_look = Some(settings::FIRST_LOOK_DONE.into());
        self.settings.save();
    }

    /// The preview's settings under the first look: every game's, with what
    /// is chosen so far.
    fn use_walk_values(&mut self) {
        let failed = |id: &str| self.preview.failed.why(id).is_some();
        let Some(walk) = &mut self.walk else { return };
        // (One that can't be previewed: another, or the background.)
        if walk.game.is_some_and(|g| failed(g.id)) {
            let next = first_walk::preview_game(&self.games, failed);
            let values = self.settings.system_for(next.map_or("", |g| g.id));
            walk.show(next, &values);
        }
        let Some(set) = walk.game.map(|g| g.id) else { return };
        let mut values = self.settings.system_for(set);
        walk.page.choices.put(&mut values, true);
        if values != self.values {
            self.preview.drawn_size = None;
        }
        self.values = values;
        if self.values_for != set {
            self.values_for = set.to_string();
            self.applied = self.values.clone();
        }
        self.apply_values();
    }

    /// The first look is over.
    fn end_walk(&mut self, out: pages::first_look::Out) {
        first_walk::finish(&mut self.settings, out);
        self.walk = None;
        self.preview.drawn_size = None;
    }

    /// The notice a direct start gives a new install, once, when its game
    /// shows.
    fn tell_picture(&mut self) {
        let shows = self.session.as_ref().is_some_and(|s| !s.preview) && self.starting.is_none();
        if !self.tell_picture || !shows || !self.splash.done() {
            return;
        }
        self.tell_picture = false;
        self.menu.notify(first_walk::told());
        self.settings.first_look = Some(settings::FIRST_LOOK_TOLD.into());
        self.settings.save();
    }

    /// Say which devices wait to be set up: once in a notice, and their count
    /// on the menus' ways to Controls. Not over a game being played
    /// (`away`: it is not): then at the next pause.
    fn tell_devices(&mut self, away: bool) {
        self.offer_kinds();
        (self.menu.waiting, self.launcher.waiting) = (None, None);
        if !away {
            return;
        }
        // For the game that Controls would open on: what is counted here is
        // what it shows. (Not the one the launcher plays behind its list.)
        let own = if !self.launcher.open {
            self.launcher_bindings.as_ref().or(self.session.as_ref().map(|s| &s.bindings))
        } else {
            self.launcher_bindings.as_ref().filter(|_| !self.menu.system)
        };
        let photo = self.photo.is_some();
        self.launcher.waiting = tell_devices(&mut self.menu, &mut self.joy, own, photo);
    }

    /// A game that has lost the controller of a player who was set or kept
    /// is paused under a box, once it is in play (not under a menu). A network
    /// game can't be, and a script or a replay has no controllers.
    fn watch_players(&mut self, now: Instant) {
        let live = |s: &&Session| !s.preview && s.net.is_none() && s.script.is_none();
        let playing = self.session.as_ref().filter(live).is_some() && !self.launcher.open && self.live.is_none();
        let aside = self.menu.open || self.photo.is_some() || self.players.is_some() || self.players_held.is_some();
        let on = playing && !aside && !unattended(&self.opts);
        let seating = self.seating();
        if self.lost.watch(on, &self.who, &seating.ctx(), now) {
            // (What is held stays out of the game until let go.)
            self.hold_back_inputs();
            self.shoulders.clear();
        }
    }

    /// What was said to the box over a game that lost a controller
    /// (`lost::Watch::answer`, a Model 3 set's too).
    fn lost_answer(&mut self, answer: lost::Answer) {
        let seating = self.seating();
        let Some(answer) = self.lost.answer(answer, &mut self.who, &seating.ctx()) else { return };
        self.hold_back_inputs();
        self.joy.keep_down();
        if answer == lost::Answer::Players {
            self.set_menu(true);
            self.menu.pad_used = true;
            self.open_players_in_game();
        }
    }

    /// Say that a controller came: over the launcher with a button to
    /// Players, in a game in the corner. Never while Players is up (it shows
    /// there), and a device that needs setting up is told of as that.
    fn announce_controllers(&mut self) {
        if !self.who.has_arrivals() {
            return;
        }
        if self.players.is_some() || self.players_held.is_some() {
            self.who.settle_arrivals();
            return;
        }
        // (Under Settings or photo mode it waits.)
        if self.photo.is_some() || self.launcher.open && self.menu.open {
            return;
        }
        // (Before one is picked: a wheel not set up takes nobody's turn.)
        let (joy, devices) = (&self.joy, std::cell::OnceCell::new());
        self.who.pass_over(|id| {
            let devices: &Vec<_> = devices.get_or_init(|| joy.devices(None));
            let own = devices.iter().find(|d| joy.id_of(d.key) == Some(id.into()));
            own.is_some_and(|d| d.setup == joy::Setup::NotSetUp)
        });
        for d in self.who.arrivals(Instant::now()) {
            if self.launcher.open {
                self.launcher.new_controller(&d.name);
            } else if self.session.as_ref().is_some_and(|s| !s.preview) {
                let seating = self.seating();
                if let Some(text) = self.who.arrival_note(&d.name, &seating.ctx()) {
                    self.menu.notify(text);
                }
            }
        }
    }

    /// Tell the pages what Settings > Controls chooses from: the games found,
    /// starting on the kind of the one running, else the last one played.
    fn offer_kinds(&mut self) {
        let running = self.session.as_ref().filter(|s| !s.preview).map(|s| s.game);
        let recent = self.settings.recent.first().and_then(|id| romset::games::playable(id));
        let last = running.or(recent).map(|g| g.cabinet);
        self.menu.pages.offer_kinds(&self.games, last);
    }

    /// Keep what the launcher's Settings changed from `before`, the defaults
    /// for all games ([`keep_system`]).
    fn keep_system_values(&mut self, values: GameSettings, before: &GameSettings) {
        keep_system(&mut self.settings, &mut self.menu, values, before);
    }

    /// [`Play::edit_values`], but what Controls changed is for every game of
    /// the kind, as its bindings are; a game that has its own line for it
    /// keeps its own.
    fn keep_values(&mut self, set: &str, mut v: GameSettings) {
        self.settings.hold_writes(self.menu.pages.dragging());
        if self.menu.pages.commit(&mut self.settings, Some(set)) {
            self.use_values(set);
            return;
        }
        let mut keys = std::mem::take(&mut self.menu.pages.kept);
        // (The kind by the catalogue's entry: a Model 3 set's too.)
        if let Some(kept) = self.settings.keep_for_kind(set, &mut keys, &self.sources, &v) {
            if let Err(e) = kept {
                self.menu.error(format!("Settings not saved: {e}"));
                for k in &keys {
                    v.set(k, &self.values.get(k));
                }
            }
            self.use_values(set);
        }
        self.edit_values(set, v);
    }

    /// Keep what the launcher or menu changed in `set`'s settings, and
    /// apply it.
    fn edit_values(&mut self, set: &str, v: GameSettings) {
        if v != self.values {
            // For the log: what the launcher or menu changed.
            let changed: Vec<String> = KEYS
                .iter()
                .filter(|k| v.get(k) != self.values.get(k))
                .map(|k| format!("{k} {} -> {}", self.values.get(k), v.get(k)))
                .collect();
            // `--stress-settings`: the changes are not the player's.
            let kept = if self.stress.is_some() { "not saved: stress run" } else { "saved for this game" };
            println!("settings      {set}: {} ({kept})", changed.join(", "));
            // A Model 3 set's edge smoothing is its own (`m3::menu::edit`).
            match set.strip_prefix("model3/").and_then(romset::catalogue::model3) {
                Some(entry) => {
                    let music = self.m3_music(entry);
                    m3::menu::edit(&mut self.settings, set, music, &self.values, &v)
                }
                None => self.settings.edit(set, &v),
            }
        }
        self.use_values(set);
    }

    /// What a game's settings pages say about the system's: the system's
    /// settings as the game has them, and which of the game's are its own
    /// (from `use_values`, so for the game the values are for).
    fn inherit_for(&mut self, set: &str) -> menu::Inherit {
        match set.strip_prefix("model3/").and_then(romset::catalogue::model3) {
            Some(entry) => {
                let music = self.m3_music(entry);
                m3::menu::inherit(&mut self.settings, entry.id, music)
            }
            None => inherit_for(&mut self.settings, set, &self.sources),
        }
    }

    /// What System settings' pages say besides the settings ([`system_view`]).
    fn system_view(&mut self) -> menu::SystemView {
        let ids: Vec<&'static str> = self.games.iter().map(|g| g.id).collect();
        // (As the launcher counts them: a game's versions are one.)
        system_view(&mut self.settings, &ids, library::cards(&self.entries).len())
    }

    /// System settings' "Show experimental games": the launcher lists the
    /// games not ready for release too (or no longer), at once.
    fn show_experimental(&mut self, on: bool) {
        if on == self.settings.experimental {
            return;
        }
        self.settings.experimental = on;
        self.settings.save();
        println!("launcher      experimental games {}", if on { "shown" } else { "hidden" });
        self.entries = library::shown(&self.found, on);
        self.launcher.set_games(&self.entries, &self.settings.recent);
    }

    /// Open the launcher, leaving the game (if any) where it was.
    fn open_launcher(&mut self) {
        let set = self.session.as_ref().map(|s| s.game.id);
        let left = self.left_picture();
        self.leave_game();
        self.say_place_kept();
        self.returning = left.map(|(from, picture)| {
            let back = starting::Back::new(self.started.elapsed().as_secs_f64(), self.reduced_motion());
            starting::Returning { back, from, picture }
        });
        self.back_to_launcher(set);
    }

    /// The place of the game just left, of either board, is kept: say so, in
    /// the launcher's header, where it covers nothing.
    fn say_place_kept(&mut self) {
        if std::mem::take(&mut self.place_kept) {
            println!("notice        {PLACE_KEPT}");
            self.launcher.say(PLACE_KEPT);
        }
    }

    /// The launcher up again after a game of either board (`set`: the one
    /// left, selected and its place read again).
    fn back_to_launcher(&mut self, set: Option<&str>) {
        self.launcher.set_versions(&self.settings.versions);
        self.launcher.set_games(&self.entries, &self.settings.recent);
        self.launcher.read_places(saves::dir);
        if let Some(set) = set {
            self.launcher.select_set(set);
            self.launcher.back_from_game();
        }
        self.launcher.open = true;
        self.launcher_seen = true;
        // Left from the pad: the launcher's hints say its buttons.
        self.launcher.pad_used |= self.menu.pad_used;
        self.set_menu(false);
        self.pointer.set(None, self.gpu.as_ref().map(|g| &*g.window), sight::Pointer::Arrow);
    }

    fn reduced_motion(&self) -> bool {
        self.settings.motion.reduced(kit::motion::system_reduced)
    }

    fn sound(&mut self, cue: menusound::Cue) {
        if self.settings.menu_sounds && self.opts.sound {
            self.cues.play(cue);
        }
    }

    /// The menu's sounds, after a redraw that drew it with `navs` and the
    /// keys `typed`: opening, closing and moving about. A running game makes
    /// none: only the menu over it does.
    fn menu_cue(&mut self, typed: Option<menusound::Cue>) {
        if let Some(cue) = self.menu_sound.redrawn(self.menu.open, typed) {
            self.sound(cue);
        }
    }

    /// Where the player's own game is on screen, in points, and its picture
    /// as it is now.
    fn left_picture(&mut self) -> Option<(egui::Rect, starting::Picture)> {
        if self.launcher.open || self.session.as_ref().is_none_or(|s| s.preview) {
            return None;
        }
        let rect = self.gpu.as_ref().map(|g| game_rect(g.origin, g.view, g.overlay.ctx.pixels_per_point()))?;
        let (w, h, rgba) = self.game_frame((960, 720))?;
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let keep = self.gpu.as_ref()?.overlay.ctx.load_texture("left game", image, egui::TextureOptions::LINEAR);
        let art = kit::cover::Art { texture: keep.id(), uv: whole_uv(), aspect: w as f32 / h as f32 };
        Some((rect, starting::Picture { art, keep: Some(keep) }))
    }

    /// Stop the game: keep its EEPROM and a resume state (for Continue),
    /// unless it's the launcher's preview or a scripted run.
    fn leave_game(&mut self) {
        self.end_session(true);
    }

    /// Drop the game just started, as if it had not been: nothing of the
    /// player's is written, and the launcher says why.
    fn abandon_start(&mut self) {
        self.end_session(false);
        self.launcher.open = true;
        self.launcher_seen = true;
        self.launcher.read_places(saves::dir);
    }

    /// The end of the game running, keeping what it had if `keep`.
    fn end_session(&mut self, keep: bool) {
        self.underruns_logged = 0;
        self.operator = None;
        self.operator_armed = None;
        self.leave_photo();
        if let Some(f) = &mut self.ff {
            f.release();
        }
        self.ff = None;
        self.menu.pages.wheel.leave();
        let picture = if keep { self.place_picture() } else { None };
        self.playtime.stop();
        self.place_kept = false;
        self.starting = None;
        self.who.end_game();
        self.lost.end();
        let Some(mut s) = self.session.take() else { return };
        if let Some(r) = &mut self.rec {
            if !s.preview && keep {
                r.finish(Some(&mut s), None);
            }
        }
        if s.link.is_some() {
            // (`--link-keyboard off` was for that run.)
            self.who.set_desk(true);
            // The renderers of the other machines go, and the frames are drawn into
            // a cleared target again.
            if let Some(g) = &mut self.gpu {
                let core = g.drawer.core();
                core.ensure_views(1, 1, true);
                core.renderer.set_keep_target(false);
                core.forget_frame();
            }
        }
        if let Some(p) = &s.perf {
            p.finish();
        }
        if keep && !self.kept {
            s.save_eeprom();
        }
        s.save_jit_list();
        if let Some(n) = &mut s.net {
            println!("{}", n.summary());
            if let Some(p) = &n.panel {
                let line = format!("net verdict   {}", n.anon(&p.verdict.line));
                if s.perf.as_ref().is_some_and(|p| p.logs()) {
                    perf::emit(&format!("{}{line}", perf::stamp()));
                } else {
                    println!("{line}");
                }
            }
            // The other players go on without us, at once rather than after their timeout.
            n.link.sess.bye("left");
        }
        if keep && !self.kept {
            // (A linked game's place has no Continue to say it for.)
            self.place_kept = s.save_resume_with(picture) && s.link.is_none();
        }
        // (Now the game has written what it had, and nothing writes after.)
        drop(s);
        if keep && self.write_cabinet() {
            self.place_kept = false;
        }
    }

    /// Write the cabinet settings chosen while a game ran, now that it does
    /// not. True if any waited and was written.
    fn write_cabinet(&mut self) -> bool {
        if !self.menu.pages.cabinet.waits() {
            return false;
        }
        match self.menu.pages.cabinet.write() {
            Ok(()) => true,
            Err(e) => {
                self.menu.error(format!("Cabinet settings: {e}"));
                false
            }
        }
    }

    /// A choice made on one of the cabinet's own rows: kept for the next
    /// start while the game runs, written at once otherwise.
    fn cabinet_setting(&mut self, id: &'static str, n: usize) {
        let set = self.menu.pages.cabinet.set();
        let playing = self.session.as_ref().is_some_and(|s| !s.preview && Some(s.game.id) == set);
        if playing && !self.launcher.open {
            self.menu.pages.cabinet.keep(id, n);
        } else if let Err(e) = self.menu.pages.cabinet.set_now(id, n) {
            self.menu.error(format!("Cabinet settings: {e}"));
        } else {
            // (Continue may have gone.)
            self.launcher.read_places(saves::dir);
        }
    }

    /// The picture of the place about to be kept, while the game can still be
    /// drawn: none if it has been kept already or this run keeps none.
    fn place_picture(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        let keeps = self.session.as_ref().is_some_and(|s| !s.preview && s.script.is_none() && s.net.is_none());
        if keeps && !self.kept {
            self.thumbnail()
        } else {
            None
        }
    }

    /// Set the i960 up on `machine` the way the options say: the
    /// interpreter (`--interp`), the JIT with the game's hot-block list
    /// (the default; `warm`: a game with no list yet gets one from a quiet
    /// run, `--jit-warm`), or the recompiled code. Games and the
    /// launcher's previews both start this way. Returns the list and where
    /// it is kept, if the JIT is on. `shared`: a link session's list (its
    /// first machine's), which its other machines share, as a Model 3 link
    /// session's do (`m3::linked::machine`): one list a set, kept by the
    /// session; none is returned then.
    fn setup_cpu(
        &self,
        machine: &mut model2::Machine,
        game: &'static romset::Game,
        geo: model2::geo::GeoMode,
        warm: bool,
        shared: Option<&Arc<model2::jit::HotList>>,
    ) -> Option<jitlist::JitList> {
        if self.opts.interp {
            machine.disable_native();
            return None;
        }
        if !self.opts.jit {
            return None;
        }
        if let Some(list) = shared {
            if let Err(e) = machine.enable_jit_with(model2::jit::Config::default(), Some(list.clone())) {
                eprintln!("warning: no JIT: {e}; the i960 runs without it");
            }
            return None;
        }
        let l = jitlist::JitList::open(game.id);
        if warm && l.list().is_empty() && self.opts.jit_warm {
            jit_warm(game, self.settings.rom.clone(), geo, l.list().clone(), l.path().clone());
        }
        match machine.enable_jit_with(model2::jit::Config::default(), Some(l.list().clone())) {
            Ok(()) => Some(l),
            Err(e) => {
                eprintln!("warning: no JIT: {e}; the i960 runs without it");
                None
            }
        }
    }

    /// A machine of `game` set up the way the game's settings say: the CPU
    /// (`setup_cpu`), the geometrizer, and the lighting side channel.
    /// Linked machines have no smooth motion (nor run-ahead).
    fn new_machine(
        &self,
        roms: &romset::RomSet,
        game: &'static romset::Game,
        values: &GameSettings,
        warm: bool,
        linked: bool,
        shared: Option<&Arc<model2::jit::HotList>>,
    ) -> (model2::Machine, Option<jitlist::JitList>) {
        let mut machine = model2::Machine::new(roms);
        let jit_list = self.setup_cpu(&mut machine, game, values.geo_mode(), warm, shared);
        machine.bus.geo.set_mode(values.geo_mode());
        machine.bus.geo.set_smooth(values.motion_on() && !linked);
        // Smooth shading and material maps light from what the
        // geometrizer knew (run-ahead's machine is made like this one).
        machine.bus.geo.set_light(values.side_channel_on());
        machine.bus.hide_trigger_flash = !values.trigger_flash;
        // Drawing can go ahead with the last frame's polygons when the
        // geometrizer is late (`frame`).
        machine.bus.geo.set_keep_last(true);
        (machine, jit_list)
    }

    /// Start `set` from power-on, or from a saved state (`from`), leaving
    /// the current game first.
    /// `start_game` for `players` machines linked on one screen (0 or 1: a
    /// single game).
    fn start_game_n(&mut self, set: &str, from: library::Start, players: usize) {
        self.start_game_inner(set, from, players, None)
    }

    /// Start `set` as one cabinet of an agreed network session.
    fn start_net_game(&mut self, set: &str, session: linknet::Session, params: linknet::Params) {
        self.start_game_inner(set, library::Start::New, 0, Some((session, params)))
    }

    fn start_game_inner(
        &mut self,
        set: &str,
        from: library::Start,
        players: usize,
        net: Option<(linknet::Session, linknet::Params)>,
    ) {
        self.hide_sights();
        // The session stays here until the game is up: if the start fails, the others are told at
        // once (BYE) instead of waiting out the start grace for a machine that never speaks.
        let mut net = net;
        log::step(&format!("game {set}"));
        self.leave_game();
        self.cabinet.steer = Default::default();
        self.steer_ab = false;
        self.perf_overlay.data.reset();
        self.previews.cancel_all();
        self.close_m3_preview();
        // (Taken for any start: it is not held while a game runs.)
        // (A network game's hash is agreed from the files as they are.)
        let kept_roms = kept_for(self.preview_roms.take(), &self.settings.rom, set).filter(|_| net.is_none()).and_then(
            |c| match c {
                preview::Chips::Model2(roms) => Some(roms),
                preview::Chips::Model3(_) => None,
            },
        );
        self.use_values(set);
        let values = self.values.clone();
        let started = romset::games::find(set).map_err(|e| e.to_string()).and_then(|game| {
            let script = match &self.opts.input {
                Some(spec) => {
                    Some(model2::input::InputScript::parse(spec, &game.controls).map_err(|e| format!("--input: {e}"))?)
                }
                None => None,
            };
            let held = if kept_roms.is_some() { " (held since the preview)" } else { "" };
            let roms = match kept_roms {
                Some(roms) => roms,
                None => romset::RomSet::load(game, &self.settings.rom, false).map_err(|e| e.to_string())?,
            };
            println!("roms          {}: {}{held}", game.id, roms.sources_summary());
            let linked = match players {
                0 | 1 => None,
                n => Some(
                    link::play_for(game.id)
                        .filter(|lp| n <= link::max_players(lp))
                        .ok_or_else(|| format!("{} can't link {n} cabinets on one screen", game.title))?,
                ),
            };
            let net_play = match &net {
                Some(_) => {
                    Some(link::play_for(game.id).ok_or_else(|| format!("{} can't link over a network", game.title))?)
                }
                None => None,
            };
            // `--record`: only a single game, and not on run-ahead.
            let recording = self.opts.record.is_some() && !self.rec_used;
            if recording {
                if linked.is_some() || net_play.is_some() {
                    return Err("--record: link play is not recorded yet".into());
                }
                if values.run_ahead.min(game.run_ahead_max as u32) > 0 {
                    return Err(
                        "--record: run-ahead is on, and a replay does not reproduce it (turn it off: --run-ahead 0)"
                            .into(),
                    );
                }
                if game.controls.guns.iter().any(|g| !matches!(g.source, romset::GunSource::Analog { .. })) {
                    // The same refusal `remodel replay` makes.
                    return Err(format!(
                        "--record: {}: its gun aim is not in the input bytes, so its recordings are not supported yet",
                        game.id
                    ));
                }
            }
            let replaying = self.live.is_some();
            if replaying {
                if linked.is_some() || net_play.is_some() {
                    return Err("--replay: link play is not replayed yet".into());
                }
                if values.run_ahead.min(game.run_ahead_max as u32) > 0 {
                    return Err(
                        "--replay: run-ahead is on, and a recording does not reproduce it (turn it off: --run-ahead 0)"
                            .into(),
                    );
                }
            }
            let (mut machine, jit_list) =
                self.new_machine(&roms, game, &values, true, linked.is_some() || net_play.is_some(), None);
            let eeprom_factory = machine.bus.eeprom.save();
            // The game's own EEPROM, or in link play the linked set's own (the
            // player's single-player settings are only where it starts from,
            // never written): each cabinet has its own, with its LINK TYPE set.
            let dir = settings::data_dir().join(game.id);
            let link_dir = settings::data_dir().join(format!("{}-link{players}", game.id));
            let mine = std::fs::read(dir.join("eeprom.bin")).ok();
            // Settings kept outside the EEPROM (single games only): the file is
            // taken only if the store can use it.
            let kept = romset::Kept::of(game).filter(|_| linked.is_none() && net.is_none());
            let kept_file = kept.and_then(|k| {
                let image = std::fs::read(dir.join(k.file())).ok()?;
                match k.check(game, &image) {
                    Ok(()) => Some(image),
                    Err(e) => {
                        eprintln!("{}: ignored, the game would not take it ({e})", dir.join(k.file()).display());
                        None
                    }
                }
            });
            // The backup SRAM's records (high scores, best times) for a game whose settings
            // store isn't the SRAM (that one's whole SRAM is `kept_file` already): single play
            // only, never a replay, a recording (its header holds the EEPROM only: the replay
            // would start from a blank SRAM) or a scripted run.
            let keeps_backup = backup_kept(
                kept != Some(romset::Kept::BackupRam),
                linked.is_some(),
                net.is_some(),
                replaying,
                script.is_some(),
                recording,
            );
            let backup_file = keeps_backup.then(|| read_backup(&dir)).flatten();
            if backup_file.is_some() {
                println!("kept          sram.bin loaded ({} KB)", romset::kept::SRAM_BYTES / 1024);
            }
            // Free play: the game's own coin setting (for a network session, in the master's settings).
            let free_play = !replaying && values.free_play.on(linked.is_some() || net_play.is_some());
            match linked {
                None if net.is_some() => {
                    // A network session's settings are the master's, never the player's own.
                    let (sess, p) = net.as_ref().unwrap();
                    let node = p.hosts[sess.me].nodes[0] as usize;
                    link::load_settings(&mut machine, net_play.unwrap(), p.base.as_deref(), node, p.nodes());
                }
                // A replay's machine is the recording's: its EEPROM (the factory one, or the
                // file kept with it), none of this player's settings, free play or calibration.
                None if replaying => {
                    if let Some(p) = self.live.as_ref().and_then(|l| l.eeprom_file()) {
                        let bytes = std::fs::read(&p).map_err(|e| format!("--replay: {}: {e}", p.display()))?;
                        machine.bus.eeprom.load(&bytes);
                    }
                }
                None => {
                    match link::play_for(game.id).filter(|_| free_play) {
                        // The game's own settings with its FREE PLAY coin setting, in memory only.
                        Some(play) => {
                            // (A game whose settings aren't in the EEPROM starts from its own file.)
                            let own = match play.settings.store {
                                romset::SettingsStore::Eeprom => mine.as_deref(),
                                _ => kept_file.as_deref().map(|f| &f[..f.len().min(play.settings.size)]),
                            };
                            let base = play.with_free_play(own, true);
                            let role = base.as_ref().map_or(play.settings.record[play.role_off], |b| b[play.role_off]);
                            let image = play.settings.image(base.as_deref(), play.role_off, role, &[]);
                            machine.bus.settings_load(play.settings.store, &image);
                        }
                        None => {
                            // A game whose guns the cabinet's operator calibrates (`bel`) starts
                            // calibrated for a pointer unless the player's own file is (gun_cal).
                            match romset::gun_cal::start_image(game.id, mine.as_deref()) {
                                Some(image) => machine.bus.eeprom.load(&image),
                                None => {
                                    if let Some(bytes) = &mine {
                                        machine.bus.eeprom.load(bytes);
                                    }
                                }
                            }
                            if let (Some(k), Some(image)) = (kept, &kept_file) {
                                machine.bus.settings_load(k.store(), image);
                            }
                        }
                    }
                }
                Some(lp) => {
                    let own = std::fs::read(link_dir.join("eeprom-0.bin")).ok().or(mine.clone());
                    let base = lp.base_with_free_play(own.as_deref(), free_play);
                    link::load_settings(&mut machine, lp, base.as_deref(), 0, players);
                }
            }
            let sound = if self.opts.sound {
                Sound::new(&roms, (values.sfx_db, values.music_db))
                    .inspect_err(|e| eprintln!("{e}; playing without sound"))
                    .ok()
                    .map(|mut snd| {
                        if net_play.is_some() {
                            snd.set_net_play();
                        }
                        snd
                    })
            } else {
                None
            };
            println!(
                "game          {} ({}), i960 {}{}",
                game.title,
                game.id,
                if machine.jit_on() {
                    "on the JIT"
                } else if machine.is_native() {
                    "recompiled"
                } else {
                    "interpreted"
                },
                sound.as_ref().map_or(String::new(), |s| format!(", audio {} Hz", s.rate))
            );
            println!("settings      {}", settings::describe(game.id, &values, &self.sources));
            // What the store holds at power-on (after the file or free play), to see
            // whether the game changed it.
            let kept_base = kept.map(|k| (k, machine.bus.settings_dump(k.store(), k.size())));
            if let Some(image) = &backup_file {
                machine.bus.settings_load(romset::SettingsStore::BackupRam, image);
            }
            let backup = keeps_backup.then(|| machine.bus.backup_ram().to_vec());
            let mut s = Session {
                script,
                jit_list,
                kept: kept_base,
                backup,
                free_play: free_play && net_play.is_none() && linked.is_none(),
                eeprom_factory,
                ..Session::new(game, machine, sound, values.geo_chip, self.joy.profile(game.cabinet))
            };
            if recording {
                let name = self.opts.record.clone().flatten();
                let (dir, name) = rec::target(name.as_deref(), game.id, &settings::data_dir().join(game.id));
                let keys = ["preset", "exact", "run_ahead", "smooth", "aa", "temporal", "render", "depth", "shading"];
                let settings_line = keys.iter().map(|k| format!("{k} {}", values.get(k))).collect::<Vec<_>>().join(" ");
                self.rec = Some(rec::Rec::new(dir, name, self.opts.hash_every, settings_line));
                self.rec_used = true;
            }
            if let Some((sess, params)) = net.take() {
                let np = netplay::NetPlay::new(sess, &params, net_play.unwrap());
                println!("{}", np.start_line(game.title));
                s.net = Some(np);
                // A fresh session: nothing of an earlier one's pacing history carries over.
                self.net_pacer = linknet::NetPacer::new(clock_fps());
                self.net_pacer.fast = self.opts.fast;
                self.net_pacer.stop_at = self.opts.frames;
                self.net_wake_at = None;
                self.net_feed = Default::default();
                self.last_emulate = None;
            }
            if let Some(lp) = linked {
                s.link = Some(self.link_set(
                    &roms,
                    game,
                    &values,
                    lp,
                    players,
                    link_dir,
                    mine.as_deref(),
                    free_play,
                    s.sound.as_ref(),
                    s.machine.jit_list(),
                )?);
            }
            if values.catalogue {
                let mut st = model2::catalogue::Settings::new(
                    self.opts.catalogue_dir.clone().unwrap_or_else(|| dir.join("catalogue")),
                    game.id,
                );
                st.every = self.opts.catalogue_every;
                st.label = "played".into();
                st.windows = (game.hud_windows.to_vec(), game.hud_element_windows.to_vec());
                match model2::catalogue::Catalogue::start(st.clone(), &mut s.machine.bus) {
                    Ok(c) => {
                        println!(
                            "catalogue     observing into {} (session {}, a sample every {} frames)",
                            st.dir.display(),
                            c.session,
                            st.every
                        );
                        s.catalogue = Some(c);
                    }
                    Err(e) => eprintln!("catalogue: {}: {e}; not observing", st.dir.display()),
                }
            }
            self.menu.pages.wheel.next_game();
            self.ff_start(&mut s, &values);
            if self.opts.perf_log || self.rec.is_some() {
                // The perf lines also go to a file: the run's own, or the one asked for.
                let file = self.rec.as_ref().map(|r| r.perf_log()).or_else(|| self.opts.perf_log_file.clone());
                perf::start(game.id, file, &values);
            }
            s.perf = Some(perf::PerfLog::new(game.id, &s.machine, FPS, self.opts.perf_log || self.rec.is_some()));
            // Photo mode's time scrub: the game's last seconds.
            if self.opts.photo_history > 0.0 && s.alone() {
                let mut h = model2::photo::History::new(self.opts.photo_history, 60);
                if s.run_ahead.is_none() {
                    h.copy_through(&roms, &mut s.machine);
                }
                s.history = Some(h);
            }
            // A run-ahead the command line asked for beyond what the game's
            // lag can use only judders: it's cut to the most (`set_run_ahead`),
            // and said.
            if self.settings.cli.contains_key("run_ahead") && values.run_ahead > game.run_ahead_max as u32 {
                eprintln!(
                    "warning: --run-ahead {} is more than {} can use (at most {}: docs/play.md, \"Run-ahead\"); \
                     using that",
                    values.run_ahead, game.id, game.run_ahead_max
                );
            }
            if s.alone() {
                s.set_run_ahead(values.run_ahead, values.motion_on(), Some(&roms), &self.settings.rom);
            }
            // The report's ROM sources, once nothing can fail the start any more.
            report::facts().roms = Some((game.id.to_string(), roms.sources_text()));
            Ok(s)
        });
        match started {
            Ok(mut s) => {
                self.reset_cost();
                if let Some(g) = &mut self.gpu {
                    let core = g.drawer.core();
                    core.forget_frame();
                }
                s.fresh = from == library::Start::New;
                self.session = Some(s);
                let seating = self.seating();
                if let Some(name) = self.who.begin_game(&seating.ctx()) {
                    println!("players       {name} is not connected, so anything plays this time");
                    let kept = if self.who.is_from_kept(&seating.ctx()) { "Kept setup: " } else { "" };
                    self.menu.warn(format!("{kept}{name} is not connected, so anything plays this time"));
                } else if let Some(line) = self.who.start_line(&seating.ctx()) {
                    self.menu.notify(line);
                }
                self.epoch = Instant::now();
                self.refresh_frame();
                self.refit();
                let key = self.session.as_ref().map_or(set.to_string(), |s| s.key());
                let from_file = match from {
                    library::Start::New => None,
                    library::Start::Resume => Some((resume_path(&key), "Continued".to_string())),
                    library::Start::Before => Some((saves::before_file(&key), "Continued from before that".into())),
                    library::Start::Slot(n) => Some((saves::slot_file(&key, n), saves::slot_said(n, false))),
                };
                // A place that does not load starts nothing: a game run on
                // from power-on would be kept over it on the way out.
                if let Some((path, done)) = from_file {
                    if !self.load_file_at(&path, &done, true) {
                        return self.abandon_start();
                    }
                }
                self.settings.played(set);
                self.settings.save();
            }
            Err(e) => {
                if let Some((sess, _)) = net.as_mut() {
                    sess.bye("could not start the game");
                }
                eprintln!("{set}: {e}");
                // By its title, and the file without the folder the player chose.
                let title = romset::games::find(set).map_or(set, |g| g.title);
                let folder = format!("{}{}", self.settings.rom.display(), std::path::MAIN_SEPARATOR);
                let why = e.to_string().replace(&folder, "");
                self.menu.error(match launcher::broken_file(&why) {
                    Some(broken) if broken.ends_with("missing files") => {
                        format!("{title} can't start: {broken}. Get the complete set.")
                    }
                    Some(broken) => format!("Can't start {title}. {broken}."),
                    None => format!("Can't start {title}: {why}"),
                });
                self.launcher.open = true;
                self.launcher_seen = true;
            }
        }
    }

    /// The other machines of a one-screen link game of `players` cabinets
    /// (player 1's is the session's own), joined by a hub: each with its own
    /// EEPROM from `link_dir` (else `mine`, the player's own settings), its
    /// sound if the link audio setting gives it a share, and its `--input`;
    /// their JITs share the session's hot-block list (`list`).
    #[allow(clippy::too_many_arguments)]
    fn link_set(
        &mut self,
        roms: &romset::RomSet,
        game: &'static romset::Game,
        values: &GameSettings,
        lp: &'static romset::LinkPlay,
        players: usize,
        link_dir: PathBuf,
        mine: Option<&[u8]>,
        free_play: bool,
        sound: Option<&Sound>,
        list: Option<&Arc<model2::jit::HotList>>,
    ) -> Result<link::LinkSet, String> {
        let mut machines = Vec::new();
        let mut sounds = Vec::new();
        for i in 1..players {
            let (mut m, _) = self.new_machine(roms, game, values, false, true, list);
            let own = std::fs::read(link_dir.join(format!("eeprom-{i}.bin"))).ok().or(mine.map(<[u8]>::to_vec));
            let base = lp.base_with_free_play(own.as_deref(), free_play);
            link::load_settings(&mut m, lp, base.as_deref(), i, players);
            machines.push(m);
            sounds.push(if self.opts.sound && values.link_audio.gains(i, players).is_some() {
                Sound::new(roms, (values.sfx_db, values.music_db)).ok()
            } else {
                None
            });
        }
        let mut set = link::LinkSet::new(machines, model2::link::LinkHub::for_game(players, 1, lp), sounds, link_dir);
        set.audio = values.link_audio;
        // `--link-keyboard off`: the keyboard does not play this session.
        self.who.set_desk(self.opts.link_keyboard);
        for i in 1..players {
            let spec = self.opts.link_inputs.get(i).cloned().flatten().or_else(|| self.opts.input.clone());
            if let Some(spec) = spec {
                set.scripts[i - 1] = Some(
                    model2::input::InputScript::parse(&spec, &game.controls)
                        .map_err(|e| format!("--input{}: {e}", i + 1))?,
                );
            }
        }
        set.apply_audio(sound);
        println!(
            "link play     {players} cabinets of {}, one thread each; EEPROMs in {}; keyboard {}",
            game.title,
            set.dir.display(),
            if self.opts.link_keyboard { "with its player (player 1 unless set otherwise)" } else { "off" }
        );
        Ok(set)
    }

    /// Start the launcher's preview from what a preview job got ready.
    fn start_preview(&mut self, r: preview::Ready) {
        let t = Instant::now();
        let preview::Ready { set, chips, rom, stamp, built, made, took, building, loaded, .. } = r;
        self.preview_roms = Some((rom, stamp, set, chips));
        let title = match built {
            preview::Built::Model2 { game, machine, live, .. } => {
                self.start_preview_model2(game, machine, live.map(|l| *l));
                game.title
            }
            preview::Built::Model3(p) => {
                if !self.start_preview_model3(*p) {
                    return;
                }
                romset::catalogue::model3(set).map_or(set, |e| e.title)
            }
        };
        self.preview.shown = None;
        self.preview.drawn_size = None;
        self.preview.leaving = None;
        println!(
            "preview       {title} ({set}): {} in {:.0} ms off the main thread (machine {:.0} ms, state {:.0} ms), \
             started in {:.0} ms",
            if made { "made the attract state" } else { "loaded" },
            took.as_secs_f64() * 1000.0,
            building.as_secs_f64() * 1000.0,
            loaded.as_secs_f64() * 1000.0,
            t.elapsed().as_secs_f64() * 1000.0,
        );
    }

    /// A Model 2 game's preview: its machine and sound boards as a session.
    fn start_preview_model2(
        &mut self,
        game: &'static romset::Game,
        machine: model2::Built,
        live: Option<model2::audio::Live>,
    ) {
        let mut machine = machine.take();
        // The i960 as in a game (previews were interpreted: with smooth
        // motion on, that was 2 to 3 times the game's emulation time).
        self.setup_cpu(&mut machine, game, self.values.geo_mode(), false, None);
        let sound = live.and_then(|mut live| {
            let mix = (self.values.sfx_db + PREVIEW_DB - 60.0, self.values.music_db + PREVIEW_DB - 60.0);
            live.set_mix(mix.0, mix.1);
            let mut snd = Sound::start(live).inspect_err(|e| eprintln!("{e}; previews without sound")).ok()?;
            snd.at(&machine.bus);
            Some(snd)
        });
        if let Some(g) = &mut self.gpu {
            let core = g.drawer.core();
            core.forget_frame();
        }
        self.epoch = Instant::now() - Duration::from_secs_f64(machine.frames as f64 / clock_fps());
        self.session = Some(Session {
            preview: true,
            ..Session::new(game, machine, sound, self.values.geo_chip, self.joy.profile(game.cabinet))
        });
        self.preview.from = self.session.as_ref().map_or(0, |s| s.machine.frames);
        self.sync.reset();
        self.reset_cost();
    }

    /// A Model 3 set's preview: its session started on this window's GPU
    /// device, its board model on a thread of its own as in play; the
    /// launcher draws its pictures (`m3::Session::preview_draw`). False if
    /// it could not start (remembered as failed).
    fn start_preview_model3(&mut self, p: m3::Prepared) -> bool {
        let Some(g) = &mut self.gpu else { return false };
        let set = p.set().to_string();
        let core = g.drawer.core();
        let host = m3::Host {
            window: g.window.clone(),
            device: core.renderer.device().clone(),
            queue: core.renderer.queue().clone(),
            config: g.config.clone(),
            copy_offered: false,
            was_windowed: true,
        };
        // (Nothing to wake: the launcher redraws at the display's rate
        // while a preview plays, and takes the newest picture each time.)
        let wake: m3::Waker = Arc::new(|_| {});
        match m3::Session::start(p, host, wake) {
            Ok(s) => {
                // (Its attract frame, which Settings' picture is held a few
                // frames past, as a Model 2 preview's.)
                self.preview.from = s.preview_frame();
                self.m3_preview = Some(s);
                true
            }
            Err(e) => {
                eprintln!("preview       {set}: {e}");
                self.preview.failed.insert(&set, e, &self.settings.rom);
                false
            }
        }
    }

    /// The Model 3 set's preview ends, nothing kept, the launcher's frames
    /// not held up (`m3::Session::end_preview`).
    fn close_m3_preview(&mut self) {
        if let Some(s) = self.m3_preview.take() {
            let (t, set) = (Instant::now(), s.set().to_string());
            // (Its memory goes back to the system as the next preview job
            // starts, off this thread: `preview::give_back`.)
            s.end_preview();
            println!("preview       {set}: closed in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// The set the launcher's preview shows (either board's).
    fn previewing(&self) -> Option<&str> {
        match (&self.session, &self.m3_preview) {
            (Some(s), _) if s.preview => Some(s.game.id),
            (_, Some(m)) => Some(m.set()),
            _ => None,
        }
    }

    /// Draw the preview as the screen would show the game (its settings
    /// stand beside it), or as the launcher shows it again.
    fn present_preview(&mut self, on: bool) {
        // A Model 3 set's: drawn again with its settings, or plain.
        if let Some(m) = self.m3_preview.as_mut().filter(|m| m.presented != on) {
            m.presented = on;
            self.preview.drawn_size = None;
        }
        let light = on && self.values.side_channel_on();
        let Some(s) = self.session.as_mut().filter(|s| s.preview && s.presented != on) else { return };
        s.presented = on;
        s.set_light(light);
        self.preview.drawn_size = None;
        if let Some(g) = &mut self.gpu {
            g.drawer.core().forget_frame();
        }
        self.refresh_frame();
    }

    /// Settings (every game's) is on Picture, over the launcher: it shows the
    /// chosen game with the settings as they are.
    fn wants_sample(&self) -> bool {
        self.launcher.open
            && self.menu.open
            && self.menu.system
            && !self.menu.quitting()
            && self.menu.on_pages()
            && self.menu.pages.shows_screen()
    }

    /// Set the launcher's preview up for Settings' picture, or back. The
    /// picture is the game at its attract frame, held still: a preview that
    /// has run on is started again there. Either board's preview, by the
    /// same rules: a Model 3 set's board model runs on its own thread, so it
    /// is told the frame to hold at (`m3::Session::preview_hold_at`) where
    /// a Model 2 preview's frames are run here (`Session::runs_beside`).
    fn prepare_sample(&mut self) {
        let on = self.wants_sample();
        if let Some(m) = self.m3_preview.as_mut().filter(|m| m.sample != on) {
            self.preview.drawn_size = None;
            self.preview.sampled = None;
            if on && m.preview_frame() > self.preview.from + SAMPLE_FRAMES {
                self.close_m3_preview();
                return;
            }
            m.sample = on;
            m.preview_hold_at(on.then_some(self.preview.from + SAMPLE_FRAMES));
            return;
        }
        let Some(s) = self.session.as_mut().filter(|s| s.preview && s.sample != on) else { return };
        self.preview.drawn_size = None;
        self.preview.sampled = None;
        if on && s.machine.frames > self.preview.from + SAMPLE_FRAMES {
            self.session = None;
            return;
        }
        s.sample = on;
        s.set_light(on);
        if let Some(g) = &mut self.gpu {
            g.drawer.core().forget_frame();
        }
    }

    /// Draw Settings' picture of the game: the launcher's preview with the
    /// settings every game starts from, whole in the `size` window's shape or
    /// as the style's close-up.
    fn draw_sample(&mut self, size: [u32; 2], t0: Instant) {
        let on = self.wants_sample();
        let game = self.launcher.selected().filter(|g| on && self.preview.failed.why(g.id).is_none());
        self.menu.pages.has_game = game.is_some();
        self.menu.pages.own_style = false;
        self.menu.pages.shown_game = game.map(|g| g.title);
        let of = match (&self.session, &self.m3_preview) {
            (Some(s), _) if s.sample => Some(s.game.id),
            (_, Some(m)) if m.sample => Some(m.set()),
            _ => None,
        };
        let shown = game.filter(|g| of == Some(g.id));
        let Some(entry) = shown.filter(|_| self.menu.pages.wants_picture()) else {
            if let Some(g) = self.gpu.as_mut().filter(|g| g.live.is_some()) {
                let (view, origin) = (g.view, g.origin);
                live_picture(g, None, &view, origin, None);
            }
            self.menu.pages.live = None;
            return;
        };
        // (Its place in the settings, either board's: `model3/SET` for a Model 3 set.)
        let values = self.settings.system_for(&library::home(&entry));
        if self.m3_preview.as_ref().is_some_and(|m| m.sample) {
            return self.draw_m3_sample(size, values);
        }
        // (What the launcher's game has of its own stays out of it.)
        let kept = std::mem::replace(&mut self.values, values);
        let close = self.menu.pages.closeup();
        let (size, (view, origin)) = match close {
            true => (CLOSEUP, (self.closeup_view(), (0, 0))),
            false => (size, self.fit(size[0], size[1])),
        };
        let g = self.gpu.as_mut().unwrap();
        self.menu.pages.live = live_picture(g, Some(size), &view, origin, None);
        // (Now and then without a change: a texture pack loads meanwhile.)
        let running = self.session.as_ref().is_some_and(|s| s.runs_beside(self.preview.from));
        let same = self.preview.sampled.as_ref().is_some_and(|(at, v)| *at == size && *v == self.values);
        if running || !same || self.redraws.is_multiple_of(30) {
            self.preview.sampled = Some((size, self.values.clone()));
            if let Some(mut job) = self.capture_game(t0) {
                if close {
                    closeup(&mut job, &self.values, self.temporal_supported);
                }
                let g = self.gpu.as_mut().unwrap();
                let format = g.config.format;
                if let Some(target) = g.live.as_ref().map(|l| l.view.clone()) {
                    draw::draw_game(g.drawer.core(), &job, &target, &view, origin, format);
                }
                self.drawing = None;
            }
        }
        self.values = kept;
    }

    /// [`Play::draw_sample`] for a Model 3 set: its preview's newest picture
    /// drawn by its session (`m3::Session::preview_draw`) into the same
    /// texture, as the window would show it with `values`.
    fn draw_m3_sample(&mut self, size: [u32; 2], values: GameSettings) {
        let close = self.menu.pages.closeup();
        let size = if close { CLOSEUP } else { size };
        let g = self.gpu.as_mut().unwrap();
        // (The texture, made at `size`; where the picture is in it comes after.)
        let [w, h] = size;
        live_picture_at(g, Some(size), [0.0, 0.0, w as f32, h as f32]);
        let Some(texture) = g.live.as_ref().map(|l| l.texture.clone()) else { return };
        let same = self.preview.sampled.as_ref().is_some_and(|(at, v)| *at == size && *v == values);
        let again = !same || self.redraws.is_multiple_of(30);
        self.preview.sampled = Some((size, values.clone()));
        let Some(m) = self.m3_preview.as_mut() else { return };
        m.preview_draw(&texture, (w, h), m3::preview::PreviewAs::Sample(&values, close), again);
        let place = m.preview_place((w, h));
        let g = self.gpu.as_mut().unwrap();
        self.menu.pages.live = place.and_then(|p| {
            live_picture_at(g, Some(size), [p[0] * w as f32, p[1] * h as f32, p[2] * w as f32, p[3] * h as f32])
        });
    }

    /// The view the style's close-up is drawn in: the cabinet's shape, filling
    /// [`CLOSEUP`].
    fn closeup_view(&self) -> model2::video::View {
        let view = model2::video::View::new(CLOSEUP[1] as usize, 4.0 / 3.0, model2::video::Hud::Center);
        match &self.session {
            Some(s) => view.with_hud_windows(s.game.hud_windows, s.game.hud_element_windows).with_sky(s.machine.sky()),
            None => view,
        }
    }

    fn save_slot(&mut self, slot: u8) {
        if self.session.as_ref().is_some_and(|s| s.net.is_some()) {
            return self.menu.error(saves::NET_SAVES.to_string());
        }
        let Some(s) = self.session.as_mut().filter(|s| !s.preview) else { return };
        let data = s.save_state();
        let path = s.slot_path(slot);
        let result = saves::write_whole(&path, &data);
        println!(
            "save          {} frame {}: {} ({})",
            s.game.id,
            s.machine.frames,
            path.display(),
            result.as_ref().map_or_else(|e| format!("failed: {e}"), |_| "ok".into())
        );
        if let Some(l) = &mut s.link {
            println!("{}", saves::link_hash_line(l.combined_hash(&mut s.machine), s.machine.frames, "saved"));
        }
        let name = saves::slot_said(slot, true);
        match result {
            Ok(()) => {
                self.rec_event(format!("save slot={slot}"));
                self.keep_thumbnail(&path, slot);
                self.menu.notify(name);
            }
            Err(e) => self.menu.error(format!("Save failed: {e}")),
        }
        self.slot_cache = None;
    }

    /// The thumbnail of the state just saved to `save`: the game's frame
    /// as it is, drawn small, handed to the menu for the slots page and
    /// encoded to a PNG beside the state on another thread. A game that
    /// can't be drawn now leaves no thumbnail (and drops an older one).
    fn keep_thumbnail(&mut self, save: &Path, slot: u8) {
        let thumb = saves::thumb_path(save);
        match self.thumbnail() {
            Some((w, h, rgba)) => {
                let game = self.session.as_ref().map_or("", |s| s.game.id);
                self.menu.fresh_thumb(game, slot, [w as usize, h as usize], rgba.clone());
                saves::write_thumb(thumb, w, h, rgba);
            }
            None => {
                let _ = std::fs::remove_file(thumb);
            }
        }
    }

    /// The game's frame as a `saves::THUMB_SIZE` picture (4:3, bezel and
    /// menu left out), RGBA. Drawn from the machine as `--shot` is, in a
    /// small texture of its own with temporal anti-aliasing off, so the
    /// frame being shown is left alone but for a fresh start of its
    /// anti-aliasing history on the next redraw.
    fn thumbnail(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        self.game_frame(saves::THUMB_SIZE)
    }

    /// The game's frame in at most `size` (4:3, menu and bezel left out),
    /// RGBA: what `thumbnail` draws, at another size (a report's picture).
    fn game_frame(&mut self, size: (u32, u32)) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h) = size;
        if self.photo.is_some() || self.launcher.open {
            return None;
        }
        let (Some(g), Some(s)) = (&mut self.gpu, &mut self.session) else { return None };
        if s.preview {
            return None;
        }
        let format = g.config.format;
        let hud = if self.values.hud_edges { model2::video::Hud::Edges } else { model2::video::Hud::Center };
        let view = model2::video::View::new(h as usize, ASPECTS.0, hud)
            .with_hud_windows(s.game.hud_windows, s.game.hud_element_windows)
            .with_sky(s.machine.sky());
        let (w, h) = (w.min(view.width as u32).max(1), h.min(view.height as u32).max(1));
        let core = g.drawer.core();
        let texture = core.renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("thumbnail"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        let r = &mut core.renderer;
        r.set_keep_target(false);
        r.forget_ram();
        r.reset_history();
        r.set_light_rules(&s.game.shading, hud_mask(s.game));
        let mut quality = game_quality(&self.values, self.temporal_supported, &self.menu.pages, s.game);
        // A small picture: drawn at its own size.
        quality.render = gpu::RenderRes::Screen;
        if quality.temporal > 0 {
            quality.temporal = 0;
            quality.msaa = quality.msaa.max(4);
        }
        r.set_quality(quality);
        r.present_bus(&mut s.shown().bus, None, &view, &target, format, (0, 0));
        let mut rgba = r.read_texture(&texture, w, h);
        // The next redraw starts from scratch (its frame copy, RAM and
        // anti-aliasing history), as after a load.
        core.forget_frame();
        s.drew_ahead = s.run_ahead.as_ref().is_some_and(|ra| ra.is_ahead_of(&s.machine));
        if format == wgpu::TextureFormat::Bgra8Unorm || format == wgpu::TextureFormat::Bgra8UnormSrgb {
            rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        }
        Some((w, h, rgba))
    }

    /// Load slot `slot`; whether the game took it.
    fn load_slot(&mut self, slot: u8) -> bool {
        let Some(path) = self.session.as_ref().filter(|s| !s.preview).map(|s| s.slot_path(slot)) else {
            return false;
        };
        if !path.is_file() {
            self.menu.warn(saves::empty_said(slot));
            return false;
        }
        let done = saves::slot_said(slot, false);
        self.load_file(&path, &done)
    }

    /// `--scene`: load scene `name`'s saved state into the game just
    /// started, as a save slot is loaded (a scene's state is a save file).
    /// A scene that isn't kept, or a game that didn't start, says so and
    /// the game plays from power-on.
    fn load_scene(&mut self, set: &str, name: &str) {
        if self.session.is_none() {
            return;
        }
        match scene_state(set, name) {
            Ok(path) => {
                self.load_file(&path, &format!("Scene {name} loaded"));
            }
            Err(e) => {
                eprintln!("--scene: {e} (`remodel scene make {name}` makes it)");
                self.menu.error(format!("Scene {name} isn't there: the game starts from power-on."));
            }
        }
    }

    /// Load the save file at `path` into the game, saying `done` if it did
    /// (and whether it did).
    fn load_file(&mut self, path: &Path, done: &str) -> bool {
        self.load_file_at(path, done, false)
    }

    /// [`Self::load_file`]; `at_start`: the game was started for this file,
    /// so a failure is left to the caller, which drops it.
    fn load_file_at(&mut self, path: &Path, done: &str, at_start: bool) -> bool {
        if self.session.as_ref().is_some_and(|s| s.net.is_some()) {
            self.menu.error(saves::NET_SAVES.to_string());
            return false;
        }
        self.cabinet.steer = Default::default();
        self.ff_stop();
        let Some(s) = &mut self.session else { return false };
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("can't read {}: {e}", path.display());
                self.menu.error(saves::UNREADABLE.to_string());
                return false;
            }
        };
        let (before, loads) = (s.machine.frames, s.machine.loads());
        // The cheats the state was made with on, which a load turns back on.
        let cheats = model2::save_info(&data[..data.len().min(512)]).map(|i| i.cheats).unwrap_or_default();
        let result = model2::load_session_parts(&mut s.machine, &data).and_then(|live| {
            // Link play: the tail holds the other machines, the hub and the board flags.
            let live = match &mut s.link {
                Some(l) => l.load(&mut s.machine, &live)?,
                None => live,
            };
            match &mut s.sound {
                Some(snd) if !live.is_empty() => snd.load(live, &s.machine.bus),
                _ => Ok(()),
            }
        });
        println!(
            "load          {} {}: {}",
            s.game.id,
            path.display(),
            result.as_ref().map_or_else(|e| format!("failed: {e}"), |_| format!("ok, at frame {}", s.machine.frames))
        );
        let ok = result.is_ok();
        match result {
            Ok(()) => {
                // (`self.hide_sights`, while `s` is held.)
                self.cabinet.hide_sights();
                if let Some(l) = &mut s.link {
                    println!("{}", saves::link_hash_line(l.combined_hash(&mut s.machine), s.machine.frames, "loaded"));
                }
                // Exactly the cheats the save was made with: none for one made with none.
                s.set_cheats(&cheats);
                if let Some(r) = &mut self.rec {
                    // (The event is the old part's, at the frame it was at; the state is the `l` line.)
                    if !s.preview && s.link.is_none() {
                        r.event(self.started.elapsed().as_secs_f64(), before, "load".to_string());
                    }
                    r.note_load();
                }
                s.states_loaded.push(path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
                let marked = !s.machine.bus.holds.is_empty();
                self.epoch = Instant::now() - Duration::from_secs_f64(s.machine.frames as f64 / clock_fps());
                // A jump the motion data doesn't know of; memory the
                // frame copy's versions don't describe.
                if let Some(g) = &mut self.gpu {
                    let core = g.drawer.core();
                    core.renderer.reset_history();
                    core.frame.forget();
                    core.views.iter_mut().for_each(|v| v.frame.forget());
                }
                self.menu.notify(saves::loaded_said(done, marked));
            }
            // Refused before anything was loaded: play on.
            Err(e) if s.machine.loads() == loads || at_start => self.menu.error(format!("Not loaded: {e}")),
            Err(e) => {
                // The machine may be half loaded: start the game afresh.
                let set = s.game.id.to_string();
                let players = s.link.as_ref().map_or(0, |l| l.n());
                self.session = None;
                self.start_game_n(&set, library::Start::New, players);
                self.menu.error(format!("Load failed: {e}"));
            }
        }
        ok
    }

    /// The save slots (quick save first): when and by what each was saved,
    /// its thumbnail. Read from disk when the menu opens and after a save.
    fn slot_infos(&mut self) -> Vec<Option<saves::SlotInfo>> {
        let Some(s) = &self.session else { return Vec::new() };
        let cache = self
            .slot_cache
            .get_or_insert_with(|| (0..menu::SLOTS).map(|n| saves::read_info(&s.slot_path(n))).collect());
        cache.clone()
    }

    /// Apply what changed in the game's settings to its machine.
    fn apply_values(&mut self) {
        if self.values == self.applied {
            return;
        }
        let (old, new) = (self.applied.clone(), self.values.clone());
        self.applied = new.clone();
        let preview = self.session.as_ref().is_some_and(|s| s.preview);
        let plain = self.session.as_ref().is_some_and(|s| s.plain_preview());
        if preview && !plain {
            // (Beside its settings the preview answers at once.)
            self.preview.drawn_size = None;
            if let Some(snd) = self.session.as_ref().and_then(|s| s.sound.as_ref()) {
                snd.set_mix(new.sfx_db + PREVIEW_DB, new.music_db + PREVIEW_DB);
            }
        }
        // A Model 3 set's beside its settings, the same.
        if let Some(m) = self.m3_preview.as_ref().filter(|m| m.presented) {
            self.preview.drawn_size = None;
            m.preview_mix(new.sfx_db + PREVIEW_DB, new.music_db + PREVIEW_DB);
        }
        if (old.sfx_db, old.music_db) != (new.sfx_db, new.music_db) && !preview {
            if let Some(snd) = self.session.as_ref().and_then(|s| s.sound.as_ref()) {
                snd.set_mix(new.sfx_db, new.music_db);
            }
            // Link play: every machine's sound boards, not just seat 0's.
            if let Some(l) = self.session.as_ref().and_then(|s| s.link.as_ref()) {
                l.set_mix(new.sfx_db, new.music_db);
            }
        }
        let dropped = self.session.as_ref().is_some_and(|s| s.run_ahead_dropped);
        let alone = self.session.as_ref().is_some_and(|s| s.alone());
        if let Some((frames, smooth)) = motion_change(alone, preview, dropped, &old, &new) {
            let rom = self.settings.rom.clone();
            if let Some(s) = self.session.as_mut() {
                // Setting it again tries again after it was dropped.
                s.run_ahead_dropped &= old.run_ahead == new.run_ahead;
                s.set_run_ahead(frames, smooth, None, &rom);
            }
        }
        if old.side_channel_on() != new.side_channel_on() && !plain {
            if let Some(s) = &mut self.session {
                s.set_light(new.side_channel_on());
            }
        }
        if old.trigger_flash != new.trigger_flash {
            if let Some(s) = &mut self.session {
                s.set_trigger_flash(new.trigger_flash);
            }
        }
        if old.geo_chip != new.geo_chip {
            if preview {
                // The preview starts again on the other geometrizer.
                self.session = None;
                self.preview.wanted = None;
            } else if self.session.is_some() {
                self.menu.notify("The geometrizer changes when the game next starts");
            }
        }
        let frame_changed = !plain && self.refresh_frame();
        self.sync_surface_copy();
        if frame_changed
            || old.hud_edges != new.hud_edges
            || old.aspect != new.aspect
            || old.side_panels != new.side_panels
            || old.bezel_wide != new.bezel_wide
            || old.bezel_fill != new.bezel_fill
            || old.bezel != new.bezel
            || old.edge_glow != new.edge_glow
            || old.lighting != new.lighting
            || old.link_layout != new.link_layout
            || (old.gun_border, old.gun_border_width) != (new.gun_border, new.gun_border_width)
        {
            self.refit();
        }
        if old.link_audio != new.link_audio && !preview {
            if let Some(s) = &mut self.session {
                s.set_link_audio(new.link_audio);
            }
        }
        // Rumble turned on, off or re-tuned takes effect at once.
        if (old.force_feedback, old.ff_gain) != (new.force_feedback, new.ff_gain) {
            self.ff_restart();
        }
    }

    /// Fit a view into `w` x `h` pixels: full size between `ASPECTS`
    /// (just 4:3 unless wide), else letterboxed. Returns it and its
    /// top-left corner.
    fn fit(&self, w: u32, h: u32) -> (model2::video::View, (u32, u32)) {
        let aspect = w as f32 / h.max(1) as f32;
        let hud = if self.values.hud_edges { model2::video::Hud::Edges } else { model2::video::Hud::Center };
        let dressed = |view: model2::video::View| match &self.session {
            Some(s) => view
                .with_hud_windows(s.game.hud_windows, s.game.hud_element_windows)
                .with_sky(s.machine.sky())
                .with_panels(panels_for(s.game, &self.values)),
            None => view,
        };
        if let Some(percent) = self.gun_border() {
            // The picture's shape is the room's, so a wide one fills it.
            let (rw, rh) = gunborder::room(w, h, percent);
            let a = self.values.aspect.picture(rw as f32 / rh as f32, ASPECTS.0, ASPECTS.1);
            return gunborder::fit((w, h), a, percent, |vh| dressed(model2::video::View::new(vh, a, hud)));
        }
        if let Some((f, plan)) = self.frame_plan(w, h) {
            // The player's frame decides where the picture goes.
            let [px, py, _, ph] = f.picture(plan, w, h);
            return (dressed(model2::video::View::new(ph as usize, plan.aspect, hud)), (px, py));
        }
        let a = self.values.aspect.picture(aspect, ASPECTS.0, ASPECTS.1);
        let vh = if a < aspect { h } else { (w as f32 / a) as u32 };
        let view = dressed(model2::video::View::new(vh.max(1) as usize, a, hud));
        let origin = ((w - (view.width as u32).min(w)) / 2, (h - (view.height as u32).min(h)) / 2);
        (view, origin)
    }

    /// The gun border's width while the window shows it: a light-gun game
    /// being played with it on. Not in the launcher's previews, nor in
    /// photo mode.
    fn gun_border(&self) -> Option<u8> {
        let s = self.session.as_ref().filter(|s| !s.preview && self.photo.is_none())?;
        (self.values.gun_border && settings::light_guns(s.game)).then_some(self.values.gun_border_width)
    }

    /// The border round the picture at `origin` in a window `h` high.
    fn border_round(&self, view: &model2::video::View, origin: (u32, u32), h: u32) -> Option<gunborder::Border> {
        let percent = self.gun_border()?;
        let size = (view.width as u32, view.height as u32);
        Some(gunborder::Border::around(origin, size, h, percent, self.values.gun_border_light))
    }

    /// What is drawn round the picture (`surround::session::Surround::mode`).
    fn surround_mode(&self) -> surround::Mode {
        self.surround.mode(&self.values)
    }

    /// The player's frame and how it is drawn in a `w` x `h` window, when it is.
    fn frame_plan(&self, w: u32, h: u32) -> Option<(&bezel_frame::Frame, bezel_frame::Plan)> {
        self.surround.frame_plan(&scene!(self), w, h).filter(|_| self.gun_border().is_none())
    }

    /// What the surround pass draws for a `w` x `h` window with the picture
    /// at `pic` (None: nothing).
    /// `snap`: a still, which takes the picture at once.
    fn surround_job(&mut self, w: u32, h: u32, pic: [u32; 4], snap: bool) -> Option<surround_gpu::Job> {
        // (Nothing but black round a gun border.)
        let s = self.session.as_ref().filter(|s| s.draws_surround() && self.gun_border().is_none())?;
        let quality = game_quality(&self.values, self.temporal_supported, &self.menu.pages, s.game);
        let tube = quality.filter.curve_and_corner();
        let target = surround::session::Target { w, h, pic, snap, tube };
        let signals = |k: &romset::scopes::GameKey| surround::session::Surround::signals(&s.machine, k);
        self.surround.job(signals, &scene!(self), &target)
    }

    /// The surface is copyable (`COPY_SRC`) just while a surround job reads
    /// the picture back (the spill, the lighting; `copy_hold` keeps it a
    /// little after the last one) or `--frame-log` does; reconfigured when
    /// that changes. A picture that fills the window, a hidden frame and Off
    /// never ask.
    fn sync_surface_copy(&mut self) {
        let want_log = self.opts.frame_log.is_some();
        let hold = self.copy_hold > 0;
        let Some(g) = &mut self.gpu else { return };
        let want = want_log || (g.copy_src_offered && hold);
        if want == g.config.usage.contains(wgpu::TextureUsages::COPY_SRC) {
            return;
        }
        g.config.usage.set(wgpu::TextureUsages::COPY_SRC, want);
        let core = g.drawer.core();
        core.surface.configure(core.renderer.device(), &g.config);
    }

    /// Look the player's frame up again if the game or the Bezel settings
    /// it depends on are not what it was looked up for. True if it changed.
    fn refresh_frame(&mut self) -> bool {
        let window = self.gpu.as_ref().map(|g| g.window.clone());
        let wake = move || window.map(|w| Arc::new(move || w.request_redraw()) as bezel_frame::Wake);
        self.surround.refresh_frame(&scene!(self), wake)
    }

    /// What the menu's Bezel rows show of the frame in a `w` x `h` window
    /// (`surround::session::Surround::menu_facts`): the frames that apply
    /// to the game, the one in use and what it does.
    fn bezel_facts(&mut self, w: u32, h: u32) -> surround::session::MenuFacts {
        let game = self.session.as_ref().map(|s| romset::scopes::GameKey::of(s.game));
        let shown = self.menu.visible();
        let scene = scene!(self);
        self.surround.menu_facts(&scene, w, h, game, shown)
    }

    /// The game's current frame as a PNG for a report (`frame.png`): 640x480,
    /// the game's own picture without the menu or bezel. None in the
    /// launcher, photo mode, or when it can't be drawn.
    fn report_frame_png(&mut self) -> Option<Vec<u8>> {
        if let Some(m) = &mut self.m3 {
            return m.report_frame_png();
        }
        let (w, h, rgba) = self.game_frame((640, 480))?;
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        Some(png::encode_rgb(w as usize, h as usize, &rgb))
    }

    /// `--shot`: what the window shows now (the game's current frame,
    /// bezel included, or the launcher) as a window of `--shot-size` would,
    /// to a PNG.
    fn shot(&mut self, path: &Path) -> Result<(), String> {
        self.refresh_report_facts();
        let ([w, h], ppp) = self.opts.shot_size;
        let Some(g) = &mut self.gpu else { return Err("no window".into()) };
        let format = g.config.format;
        let texture = g.drawer.core().renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("shot"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        if self.photo.is_some() {
            // Photo mode as the window shows it: the photo and its dock.
            let (view, origin) = self.fit(w, h);
            let job = self.photo_job(1, 4);
            let g = self.gpu.as_mut().unwrap();
            if let Some(job) = &job {
                photo::draw(g.drawer.core(), job, &target, &view, origin, format);
            }
            let menu = &mut self.menu;
            if let Some(m) = &mut self.photo {
                let line = photo::status(m, (view.width as u32, view.height as u32));
                let picture = photo::picture_rect(origin, &view, ppp);
                draw_overlay(g, &target, false, [w, h], Some(ppp), |ctx| {
                    menu.photo_notices(ctx);
                    m.ui(ctx, picture, &line);
                });
            }
        } else if self.launcher.open {
            self.draw_launcher(&target, [w, h], ppp, Instant::now());
        } else {
            self.sync_pack();
            let (view, origin) = self.fit(w, h);
            let link_views = self.link_views(w, h);
            let border = self.border_round(&view, origin, h);
            let bordered = self.gun_border().is_some();
            // `--shot-frames` eases from frame to frame, as a window does.
            let sjob = self
                .surround_job(w, h, [origin.0, origin.1, view.width as u32, view.height as u32], true)
                .map(|j| surround_gpu::Job { snap: self.opts.shot_frames.is_none(), ..j });
            let slots = self.slot_infos();
            let rumble = self.rumble_view(self.session.as_ref().map(|s| s.game));
            let pack_text = self.pack_text();
            let materials_text = self.materials_text();
            let look_now = self.look_current();
            let facts = self.bezel_facts(w, h);
            let room = self.session.as_ref().and_then(|s| self.run_ahead_room(s.game.id));
            let inherit = self.session.as_ref().map(|s| s.game.id).map(|id| self.inherit_for(id));
            // A network game's badge (the F7 overlay is not in a `--shot`).
            let net_panel = self.session.as_ref().and_then(|s| s.net.as_ref()).and_then(|n| n.panel.clone());
            let overlay_off = overlay::Setting { mode: overlay::Mode::Off, ..self.perf_overlay.set };
            let close_view = self.closeup_view();
            let system_view = self.menu.system.then(|| self.system_view());
            let system_values = self.menu.system.then(|| self.settings.system_for(""));
            self.menu.pages.own_style = system_values.as_ref().is_some_and(|v| v.preset != self.values.preset);
            let (Some(g), Some(s)) = (&mut self.gpu, &mut self.session) else { return Err("no game".into()) };
            let alone = s.link.is_none() && !s.preview;
            self.menu.pages.has_game = self.menu.on_pages() && alone;
            let close = self.menu.pages.closeup();
            let (lsize, lview, lorigin) = if close { (CLOSEUP, close_view, (0, 0)) } else { ([w, h], view, origin) };
            let size = self.menu.pages.wants_picture().then_some(lsize);
            let around = border.filter(|_| !close);
            self.menu.pages.live = live_picture(g, size, &lview, lorigin, around);
            let live = g.live.as_ref().filter(|_| self.menu.pages.shows_picture()).map(|t| t.view.clone());
            let core = g.drawer.core();
            let mut quality = game_quality(&self.values, self.temporal_supported, &self.menu.pages, s.game);
            quality.filter.square |= bordered;
            if let (Some(l), Some(lv)) = (&mut s.link, &link_views) {
                // Link play: each machine in its own view of one target.
                quality.temporal = 0;
                core.ensure_views(l.n(), self.max_anisotropy, self.temporal_supported);
                core.renderer.clear(&target);
                let machines = std::iter::once(&mut s.machine).chain(l.machines.iter_mut());
                let renderers =
                    std::iter::once(&mut core.renderer).chain(core.views.iter_mut().map(|v| &mut v.renderer));
                let mut pack_stats = None;
                for (i, ((m, r), (view, origin))) in machines.zip(renderers).zip(&lv.views).enumerate() {
                    r.set_keep_target(true);
                    r.forget_ram();
                    r.reset_history();
                    r.set_light_rules(&s.game.shading, hud_mask(s.game));
                    r.set_quality(quality);
                    r.set_look(look_now.clone());
                    m.bus.geo.sync();
                    r.present_bus(&mut m.bus, None, view, &target, format, *origin);
                    // The menu's pack line reports the first view that draws one.
                    if pack_stats.is_none() && self.values.pack && self.values.link_pack.has(i) {
                        pack_stats = Some(r.pack_stats());
                    }
                }
                g.pack_stats = pack_stats.unwrap_or_default();
                // The next redraw starts these renderers from scratch.
                core.forget_frame();
                core.views.iter_mut().for_each(|v| v.frame.forget());
            } else {
                let r = &mut core.renderer;
                r.set_keep_target(false);
                r.forget_ram();
                // A one-off frame: with temporal on, the plain (unjittered) one.
                r.reset_temporal();
                r.set_light_rules(&s.game.shading, hud_mask(s.game));
                r.set_quality(quality);
                r.set_look(look_now.clone());
                match &live {
                    // The page covers the window: the game is drawn for its
                    // preview alone.
                    Some(texture) => {
                        r.clear(&target);
                        if close {
                            r.set_quality(gpu::Quality { filter: gpu::ScreenFilter::OFF, ..quality });
                        }
                        r.present_bus(&mut s.shown().bus, None, &lview, texture, format, lorigin);
                        if close && self.values.preset != settings::Preset::Original {
                            let before = r.wipe_source(CLOSEUP[0], CLOSEUP[1], format);
                            let original = GameSettings::default().quality(self.temporal_supported);
                            let bus = &mut s.shown().bus;
                            r.with_quality(original, |r| r.present_bus(bus, None, &lview, &before, format, lorigin));
                            r.wipe(texture, format, (0, 0, CLOSEUP[0] / 2, CLOSEUP[1]));
                        }
                    }
                    None => r.present_bus(&mut s.shown().bus, None, &view, &target, format, origin),
                }
            }
            s.drew_ahead = s.run_ahead.as_ref().is_some_and(|ra| ra.is_ahead_of(&s.machine));
            let seating = Seating::of(s, self.gilrs.as_ref(), &self.joy, self.hub.claimed());
            let who_plays = players::words(self.who.count_in(&seating.ctx()));
            let players_set = self.who.is_set(&seating.ctx());
            let (menu, joy) = (&mut self.menu, &mut self.joy);
            let cheats = s.cheat_rows();
            let mut values = match &system_values {
                Some(system) => system_shown(&mut self.settings, &menu.pages, system),
                None => self.values.clone(),
            };
            let mut fullscreen = self.settings.fullscreen;
            let keeps = menu::Keeps { all_games: self.settings.all_games_preset(s.game.id) };
            let menu_view = menu::View {
                playing: Some(s.game.title),
                saves: &slots,
                game: system_view.is_none().then_some(s.game),
                set: None,
                offers: menu.offers,
                picture: Some([origin.0 as f32, origin.1 as f32, view.width as f32, view.height as f32]),
                keeps,
                bezel_files: &facts.files,
                frame_name: facts.frame_name.as_deref(),
                frame_loading: facts.frame_loading,
                light_hint: facts.light_hint,
                no_surface_copy: false,
                has_frame: facts.has_frame,
                fill_hint: facts.fill_hint,
                has_wings: facts.has_wings,
                shape: facts.shape,
                inherit: inherit.as_ref().filter(|_| system_view.is_none()),
                system: system_view.as_ref(),
                players: &who_plays,
                players_set,
                menu_sounds: self.settings.menu_sounds,
                run_ahead_dropped: s.run_ahead_dropped,
                run_ahead_room: room,
                max_anisotropy: self.max_anisotropy,
                temporal_supported: self.temporal_supported,
                pack: pack_text.as_deref(),
                materials: materials_text.as_deref(),
                look: look_now.as_deref(),
                pad: controls::PadLive::default(),
                link: None,
                running: false,
                cheats: &cheats,
                rumble,
            };
            let lui = link_ui(Some(&*s), &self.who, &seating, link_views.as_ref());
            let operator_bar = self.operator.clone();
            if let Some(border) = border {
                let core = g.drawer.core();
                let (device, queue) = (core.renderer.device(), core.renderer.queue());
                gunborder::Fill::draw(&mut core.border_fill, (device, queue), &target, format, (w, h), border);
                if let Some(t) = live.as_ref().filter(|_| !close) {
                    gunborder::Fill::draw(&mut core.border_fill, (device, queue), t, format, (w, h), border);
                }
            }
            if let Some(sj) = &sjob {
                let core = g.drawer.core();
                core.surround.draw(core.renderer.device(), core.renderer.queue(), &texture, sj);
            }
            draw_overlay(g, &target, false, [w, h], Some(ppp), |ctx| {
                if let Some(tags) = &lui {
                    tags.paint(ctx, ctx.pixels_per_point());
                }
                if let Some(mode) = operator_bar.as_ref().filter(|_| !menu.open) {
                    operator::paint(
                        ctx,
                        mode,
                        Some([origin.0 as f32, origin.1 as f32, view.width as f32, view.height as f32]),
                    );
                }
                if let Some(panel) = &net_panel {
                    overlay::paint_badge(ctx, overlay_off, panel);
                }
                // The menu as it is (drawing it changes nothing).
                if menu.open {
                    let prefs = menu::Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
                    menu.pages.still = true;
                    menu.ui_with(ctx, &mut values, prefs, &menu_view, Some(&mut s.bindings), Some(joy), &[]);
                    menu.pages.still = false;
                }
            });
        }
        let g = self.gpu.as_mut().unwrap();
        let mut rgba = g.drawer.core().renderer.read_texture(&texture, w, h);
        if format == wgpu::TextureFormat::Bgra8Unorm {
            rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        }
        std::fs::write(path, png::encode_rgba(w as usize, h as usize, &rgba))
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The look to draw with: None with the setting off (or for the
    /// launcher's preview). Its file is the texture pack's `look.txt` (pack
    /// on), else `<data dir>/<set>/look.txt`, else the built-in Comic
    /// defaults; the file is watched (every 0.4 s) and read again when it
    /// changes, so an edit shows at once, and the player's tuning
    /// (`GameSettings::look_tuning`) goes over it.
    fn look_current(&mut self) -> Option<Arc<model2::look::Look>> {
        let s = self.session.as_ref().filter(|s| !s.plain_preview() || s.sample)?;
        if !self.values.look {
            return None;
        }
        let now = Instant::now();
        if self.look.checked.is_none_or(|t| now.duration_since(t) > Duration::from_millis(400)) {
            self.look.checked = Some(now);
            let pack_dir =
                self.values.pack.then(|| self.opts.texture_pack.clone().unwrap_or_else(|| pack::game_dir(s.game)));
            let own = settings::data_dir().join(s.game.id);
            let path = pack_dir.into_iter().chain([own]).map(|d| d.join(model2::look::FILE)).find(|p| p.is_file());
            let mtime = path.as_ref().and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
            if path != self.look.path || mtime != self.look.mtime {
                let loaded = match &path {
                    Some(p) => model2::look::Look::load(p),
                    None => Ok(None),
                };
                match loaded {
                    Ok(l) => {
                        if let Some(l) = &l {
                            println!(
                                "look          {}",
                                path.as_ref().map_or(String::new(), |p| p.display().to_string())
                            );
                            if let Some(n) = l.notice() {
                                println!("look          {n}");
                            }
                        }
                        self.look.base = Arc::new(l.unwrap_or_else(model2::look::Look::comic));
                    }
                    Err(e) => {
                        // Keep what was drawn, and say why.
                        eprintln!("look: {e}");
                        self.menu.warn(format!("Look: {e}"));
                    }
                }
                self.look.path = path;
                self.look.mtime = mtime;
                self.look.generation += 1;
            }
        }
        let key = (self.look.generation, true, self.values.look_tuning.clone());
        let fresh = self.look.built.as_ref().is_some_and(|b| (b.0, b.1, &b.2) == (key.0, key.1, &key.2));
        if !fresh {
            let l = self.values.effective_look(&self.look.base).map(Arc::new);
            self.look.built = Some((key.0, key.1, key.2, l));
        }
        self.look.built.as_ref().and_then(|b| b.3.clone())
    }

    /// Set the texture pack the settings ask for on each renderer, when
    /// that changed: the game's (or `--texture-pack`'s) with the setting
    /// on, none for the launcher's preview. In link play each view has a
    /// renderer of its own, and `link_pack` says which of them draw the
    /// pack: nothing a pack does reaches the machines (docs/play.md).
    fn sync_pack(&mut self) {
        let linked = self.session.as_ref().filter(|s| !s.preview).and_then(|s| s.link.as_ref()).map(|l| l.n());
        let dir = match &self.session {
            Some(s) if (!s.plain_preview() || s.sample) && self.values.pack => {
                Some(self.opts.texture_pack.clone().unwrap_or_else(|| pack::game_dir(s.game)))
            }
            _ => None,
        };
        let n = linked.unwrap_or(1);
        let wants: Vec<Option<PathBuf>> =
            (0..n).map(|i| dir.clone().filter(|_| linked.is_none() || self.values.link_pack.has(i))).collect();
        self.view_packs.resize_with(n - 1, PackState::default);
        let Some(g) = &mut self.gpu else { return };
        let core = g.drawer.core();
        if n > 1 || !core.views.is_empty() {
            core.ensure_views(n, self.max_anisotropy, self.temporal_supported);
        }
        for (i, wanted) in wants.into_iter().enumerate() {
            let state = if i == 0 { &mut self.pack } else { &mut self.view_packs[i - 1] };
            // The pack watch: images swap in the renderer by themselves; a
            // changed manifest or region file opens the pack again.
            {
                let r = if i == 0 { &mut core.renderer } else { &mut core.views[i - 1].renderer };
                for (stem, ms) in r.take_reloaded() {
                    println!("pack reload   {stem}: {ms:.0} ms from its write to the new image");
                }
                if r.take_pack_reopen() && state.dir.is_some() {
                    println!("pack reload   the manifest or regions changed: opening the pack again");
                    state.dir = None;
                }
            }
            if wanted == state.dir {
                continue;
            }
            let renderer = if i == 0 { &mut core.renderer } else { &mut core.views[i - 1].renderer };
            *state = PackState { dir: wanted.clone(), loaded: None };
            let Some(dir) = wanted else {
                renderer.set_pack(None);
                continue;
            };
            let opened = if dir.is_dir() {
                pack::DirPack::open(&dir)
            } else {
                Err(format!("no texture pack: {} not found", dir.display()))
            };
            match opened {
                Ok(p) => {
                    renderer.set_pack_fixes(self.opts.pack_fixes);
                    if let (0, Some(path)) = (i, &self.opts.pack_log) {
                        match model2::packlog::PackLog::create(path) {
                            Ok(l) => renderer.set_pack_log(Some(l)),
                            Err(e) => eprintln!("--pack-log: {}: {e}", path.display()),
                        }
                    }
                    let maps = if p.maps() > 0 { format!(", {} material maps", p.maps()) } else { String::new() };
                    let view = if linked.is_some() { format!(" (view {})", i + 1) } else { String::new() };
                    println!("texture pack  {}: {} images{maps}{view}", dir.display(), p.len());
                    state.loaded = Some(Ok((p.len(), p.maps())));
                    renderer.set_pack(Some(Box::new(p)));
                }
                Err(e) => {
                    eprintln!("{e}");
                    self.menu.warn(format!("{}{}", e[..1].to_uppercase(), &e[1..]));
                    state.loaded = Some(Err(e));
                    renderer.set_pack(None);
                }
            }
        }
    }

    /// The pack the menu's lines speak of: the first view's, or in link
    /// play the first view that draws one.
    fn pack_state(&self) -> Option<&PackState> {
        std::iter::once(&self.pack).chain(&self.view_packs).find(|p| p.dir.is_some())
    }

    /// The menu's line on the texture pack: where it is and what it
    /// replaced in the last frame, or why there is none.
    fn pack_text(&self) -> Option<String> {
        let g = self.gpu.as_ref()?;
        let ps = self.pack_state()?;
        let dir = ps.dir.as_ref()?;
        Some(match ps.loaded.as_ref()? {
            Ok((images, _)) => {
                let st = g.pack_stats;
                let tiles = if st.tiles_held > 0 {
                    format!("; {} tile patterns ({} held)", st.tiles, st.tiles_held)
                } else {
                    String::new()
                };
                format!(
                    "{}: {images} images; replacing {} of {} textured polygons ({} images, {} MB held){tiles}",
                    dir.display(),
                    st.replaced,
                    st.textured,
                    st.held,
                    st.bytes >> 20
                )
            }
            Err(e) => e.clone(),
        })
    }

    /// The menu's line on material maps while the setting is on: what they
    /// changed in the last frame, or why they have no effect (no pack, a
    /// pack without maps, the chip, no polygon lit by the exact layer).
    fn materials_text(&self) -> Option<String> {
        let v = &self.values;
        if !v.materials {
            return None;
        }
        let s = self.session.as_ref()?;
        if s.preview {
            return None;
        }
        let rule = match v.materials_relief.strength() {
            Some(_) => format!("relief {}", v.materials_relief.name()),
            None => "faithful".to_string(),
        };
        Some(match (&self.pack_state().and_then(|p| p.loaded.as_ref()), &self.gpu) {
            _ if !v.pack => "No effect: needs the texture pack on".to_string(),
            (Some(Err(_)), _) | (None, _) => "No effect: no texture pack loaded".to_string(),
            (Some(Ok((_, 0))), _) => "No effect: this texture pack has no material maps".to_string(),
            _ if s.geo_chip => {
                "No effect with the game's chip: material maps need the native geometrizer's lighting".to_string()
            }
            (Some(Ok((_, maps))), Some(g)) => {
                let st = g.pack_stats;
                if st.textured > 0 && st.lamped == 0 {
                    "No effect in this frame: no textured polygon had the game's exact lighting \
                     (unlit, or the lighting check fell back)"
                        .to_string()
                } else {
                    format!(
                        "{rule}: maps on {} of {} lit textured polygons ({} materials drawn, {} held, {} MB; \
                         {maps} map files)",
                        st.material_polys,
                        st.lamped,
                        st.materials,
                        st.material_held,
                        st.material_bytes >> 20
                    )
                }
            }
            _ => return None,
        })
    }

    fn refit(&mut self) {
        if let Some((w, h)) = self.gpu.as_ref().map(|g| (g.config.width, g.config.height)) {
            let (mut view, mut origin) = self.fit(w, h);
            let link = self.link_views(w, h);
            // The menu's picture and the pointer follow player 1's view.
            if let Some(l) = &link {
                (view, origin) = l.views[0];
            }
            let g = self.gpu.as_mut().unwrap();
            (g.view, g.origin) = (view, origin);
            g.link = link;
        }
    }

    /// Link play's views in a window of `w` x `h` pixels (None: a single
    /// game): a cell each, a 4:3 view fitted in it
    /// ([`link::cells`], [`link::fit`]); each view's height is its render
    /// resolution, so the internal resolution follows the viewport.
    fn link_views(&self, w: u32, h: u32) -> Option<LinkView> {
        let s = self.session.as_ref()?;
        let l = s.link.as_ref()?;
        let (cells, empty) = link::cells(l.n(), (w, h), self.values.link_layout);
        let hud = if self.values.hud_edges { model2::video::Hud::Edges } else { model2::video::Hud::Center };
        let views = cells
            .iter()
            .map(|c| {
                let (vh, origin) = link::fit(*c);
                let view = model2::video::View::new(vh as usize, ASPECTS.0, hud)
                    .with_hud_windows(s.game.hud_windows, s.game.hud_element_windows)
                    .with_sky(s.machine.sky());
                (view, origin)
            })
            .collect();
        Some(LinkView { views, cells, empty })
    }

    /// `--replay`: the game has started; load the state the recording starts from.
    fn live_begin(&mut self) {
        let Some(l) = &self.live else { return };
        if self.session.is_none() {
            return;
        }
        perf::emit(&format!("{}replay        {}", perf::stamp(), l.describe()));
        if let Some((path, frame, hash)) = l.state_to_load() {
            self.live_load(&path, frame, hash);
        }
        // (A recording's cheats are its events', at their frames.)
        if let Some(s) = &mut self.session {
            s.set_cheats(&[]);
        }
    }

    /// Load a state of the recording and check it is the recording's.
    fn live_load(&mut self, path: &Path, frame: u64, hash: u64) {
        self.load_file(path, "Replay: state loaded");
        let at = self.session.as_mut().map(|s| (s.machine.frames, s.machine.bus.state_hash()));
        let Some(l) = &mut self.live else { return };
        if let Err(e) = at.ok_or("no game".to_string()).and_then(|(f, h)| l.loaded(f, h, frame, hash)) {
            eprintln!("replay        {}: {e}", path.display());
            perf::emit(&format!("{}replay        failed: {}: {e}", perf::stamp(), path.display()));
            l.failed = true;
            l.done = true;
        }
    }

    /// `--replay`, once an emulate: the part is run out, so load the next.
    fn live_boundary(&mut self) {
        let Some(frames) = self.session.as_ref().filter(|s| !s.preview).map(|s| s.machine.frames) else { return };
        let Some(l) = self.live.as_mut().filter(|l| !l.done && l.at_load(frames)) else { return };
        let due = l.next_part();
        for (text, action) in due {
            self.live_apply(&text, action);
        }
        let Some((path, frame, hash)) = self.live.as_ref().and_then(|l| l.state_to_load()) else { return };
        self.live_load(&path, frame, hash);
        if let Some(s) = &mut self.session {
            // Only the cheats the new part's events turn on.
            s.set_cheats(&[]);
        }
    }

    /// `--replay`, before each frame: the recording's hash for it (checked),
    /// its cheats and (frame timing) host events, and its input bytes, where
    /// `apply_inputs` would read the real controls.
    fn live_step(&mut self) {
        let (Some(l), Some(s)) = (self.live.as_mut(), self.session.as_mut()) else { return };
        l.start_clock(Instant::now());
        let frames = s.machine.frames;
        if let Some(m) = l.check(frames, || s.machine.bus.state_hash()) {
            eprintln!("replay        diverged: {m}");
            perf::emit(&format!("{}replay        diverged: {m}", perf::stamp()));
        }
        let (cheats, actions) = l.due_frame(frames);
        let (inputs, analog) = l.inputs(frames, &s.game.controls);
        s.machine.bus.inputs = inputs;
        s.machine.bus.analog = analog;
        if let Some(names) = cheats {
            s.set_cheats(&names);
        }
        for (text, action) in actions {
            self.live_apply(&text, action);
        }
    }

    /// `--replay`, once a redraw: the clock of a paused menu, and (wall timing)
    /// the host events whose time has come.
    fn live_tick(&mut self, now: Instant) {
        let menu = self.menu.open;
        let Some(l) = self.live.as_mut() else { return };
        l.tick(now, menu);
        if !l.started() || l.done {
            return;
        }
        let due = l.due_wall(l.elapsed(now));
        for (text, action) in due {
            self.live_apply(&text, action);
        }
    }

    /// One recorded event, made as the menu would, and said.
    fn live_apply(&mut self, text: &str, action: stress::Action) {
        perf::emit(&format!(
            "{}replay        event f {} {text}",
            perf::stamp(),
            self.session.as_ref().map_or(0, |s| s.machine.frames)
        ));
        self.apply_action(action);
    }

    /// `--replay`, at its end: the last hash, the summary and the exit code.
    fn live_finish(&mut self) {
        let Some(s) = &mut self.session else { return };
        let (frames, hash) = (s.machine.frames, s.machine.bus.state_hash());
        let Some(l) = &mut self.live else { return };
        let (lines, ok) = l.finish(frames, hash, Instant::now());
        for line in lines {
            perf::emit(&format!("{}{line}", perf::stamp()));
        }
        l.done = true;
        self.live_exit = Some(if ok { 0 } else { 1 });
    }

    /// `--stress-settings`: make the change that is due, as the menu would.
    fn stress_tick(&mut self, now: Instant) {
        let secs = (now - self.started).as_secs_f64();
        let Some(action) = self.stress.as_mut().and_then(|s| s.due(secs)) else { return };
        let n = self.stress.as_ref().map_or(0, |s| s.count);
        println!("stress        {n} at {secs:.1} s: {action:?}");
        self.apply_action(action);
    }

    /// One change as the menu would make it: `--stress-settings`', and a live
    /// replay's recorded events (`live`).
    fn apply_action(&mut self, action: stress::Action) {
        match action {
            stress::Action::Menu(open) => self.set_menu(open),
            stress::Action::Fullscreen(on) => self.set_prefs(on),
            stress::Action::Resize(w, h) => self.resize(w, h),
            stress::Action::Preset(p) => {
                // The game running, else the launcher's selection (whose
                // preview then draws with the new settings).
                let Some(game) = self.session.as_ref().map(|s| s.game).or_else(|| self.launcher.selected_game()) else {
                    return;
                };
                self.use_values(game.id);
                let mut v = self.values.clone();
                v.apply_preset(p, Some(game));
                self.edit_values(game.id, v);
            }
            stress::Action::Set(changes) => {
                let Some(id) =
                    self.session.as_ref().map(|s| s.game.id).or_else(|| self.launcher.selected_game().map(|g| g.id))
                else {
                    return;
                };
                self.use_values(id);
                let mut v = self.values.clone();
                for (k, x) in changes {
                    v.set(k, &x);
                }
                self.edit_values(id, v);
            }
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        self.rec_event(format!("window {}x{}", w.max(1), h.max(1)));
        if let Some(g) = &mut self.gpu {
            g.config.width = w.max(1);
            g.config.height = h.max(1);
            let core = g.drawer.core();
            core.surface.configure(core.renderer.device(), &g.config);
            // A resize can mean the window moved to another monitor.
            g.refresh = refresh_hz(&g.window).or(self.opts.more.refresh);
            let display = describe_display(&g.window);
            if g.window.current_monitor().is_some() && display != self.display {
                println!("display       {display}; window {}x{}", g.config.width, g.config.height);
                self.display = display;
            }
            // The temporal targets are made again at the new size.
            core.renderer.reset_history();
        }
        self.note_surface();
        self.refit();
    }

    /// `--perf-log`: a `surface` line when the window's size or its
    /// fullscreen state is not what the last one said (a compositor that
    /// scans a fullscreen window out directly, or not, can change what a
    /// vsynced present waits for).
    fn note_surface(&mut self) {
        if !self.opts.perf_log {
            return;
        }
        let Some(g) = &mut self.gpu else { return };
        let now = (g.config.width, g.config.height, g.window.fullscreen().is_some());
        if now != g.noted {
            perf::emit(&format!(
                "{}surface       {}x{}, {} (was {}x{}, {}); frame latency {}",
                perf::stamp(),
                now.0,
                now.1,
                if now.2 { "fullscreen" } else { "windowed" },
                g.noted.0,
                g.noted.1,
                if g.noted.2 { "fullscreen" } else { "windowed" },
                g.config.desired_maximum_frame_latency,
            ));
            g.noted = now;
        }
    }

    /// Game frames per display refresh when the game follows the display
    /// (1 at about 60 Hz, 1/2 at about 120 Hz), or None to follow the clock.
    fn per_refresh(&self) -> Option<f64> {
        let hz = self.gpu.as_ref()?.refresh?;
        let net = self.session.as_ref().is_some_and(|s| s.net.is_some());
        pacing::follow(self.vrr_active(), net, self.values.exact, self.sync.behind, refresh_divisor(hz))
    }

    /// Variable refresh is on (`--vrr` over the saved setting): the game
    /// runs on its exact clock and each game frame is presented once.
    fn vrr_on(&self) -> bool {
        self.opts.vrr.unwrap_or(self.settings.vrr)
    }

    /// Variable refresh applies: it is on and a plain game is running (not
    /// link or network play, where the machines must keep one speed, nor a
    /// launcher preview).
    fn vrr_active(&self) -> bool {
        self.vrr_on() && self.session.as_ref().is_some_and(|s| !s.preview && s.link.is_none() && s.net.is_none())
    }

    /// The Display tab's variable refresh, as the menu left it: it replaces
    /// `--vrr`, and is saved.
    fn set_vrr(&mut self, on: bool) {
        if on == self.vrr_on() {
            return;
        }
        self.opts.vrr = None;
        self.settings.vrr = on;
        self.perf_overlay.presents.clear();
        self.settings.save();
    }

    /// With variable refresh, when the next game frame is due, if it is not
    /// yet: a redraw before then would present a repeat (and keep the
    /// display at its top rate). None when not playing plainly (a menu, the
    /// launcher, photo mode or a fade needs redraws without a new frame;
    /// link, network and preview sessions keep their own pacing).
    fn vrr_wait(&self, now: Instant) -> Option<Instant> {
        let s = self.session.as_ref().filter(|s| !s.preview && s.link.is_none() && s.net.is_none())?;
        if !self.vrr_active()
            || self.opts.fast
            || self.launcher.open
            || self.menu.open
            || self.menu.visible()
            || self.photo.is_some()
            || self.splash.active()
            || self.game_fade.is_some()
        {
            return None;
        }
        pacing::next_frame_at(now, self.epoch, s.machine.frames, clock_fps())
    }

    /// The controller check: what each of the game's buttons holds now,
    /// read through its bindings from the devices as they are (not the
    /// menu's gate), for the check's counters.
    fn check_sample(&mut self) {
        let Some(s) = self.session.as_ref().filter(|s| !s.preview) else { return };
        let pad = self.gilrs.as_ref().and_then(|g| self.pad.map(|id| g.gamepad(id)));
        let tuning = self.values.tuning.with_feel_bypassed(self.steer_ab);
        inputcheck::sample(
            &s.bindings,
            &self.keys,
            pad,
            tuning,
            (Some(&self.joy), self.values.wheel),
            inputcheck::FRAME,
        );
    }

    /// While the report pages are open (the menu's, or a Model 3 set's),
    /// the facts only the player has kept fresh: the game's frame when they
    /// open, the rest once a second.
    fn report_tick(&mut self) {
        if self.menu.reporting() || self.m3.as_ref().is_some_and(m3::Session::reporting) {
            // The report was just opened: the game's own frame now, before the
            // menu has covered it (the menu is drawn over it, not into it).
            if !self.report_was_open {
                self.report_was_open = true;
                self.refresh_report_facts();
                let png = self.report_frame_png();
                if let Some(p) = report::facts().played.as_mut() {
                    p.frame = png;
                }
            }
            if report::due() {
                self.refresh_report_facts();
            }
        } else if self.report_was_open {
            self.report_was_open = false;
            report::facts().played = None;
        }
    }

    /// What only the player can see, for a report (`report::Facts`): the
    /// window and the displays, the controllers, whether the launcher was shown.
    fn refresh_report_facts(&self) {
        let mut f = report::facts();
        f.launcher_seen = self.launcher_seen;
        let before = f.played.take();
        // A Model 3 set's session says its own (`m3/report.rs`).
        if let Some(m) = &self.m3 {
            drop(f);
            let played = m.played(before.clone());
            f = report::facts();
            f.played = Some(played);
        }
        f.played = f.played.take().or_else(|| {
            self.session.as_ref().filter(|s| !s.preview).map(|s| report::Played {
                game: s.game.id.to_string(),
                title: s.game.title.to_string(),
                cheats_on: cheats::rows(&s.cheat_defs, &s.machine.bus.holds)
                    .into_iter()
                    .filter(|r| r.on)
                    .map(|r| r.label)
                    .collect(),
                cheats_ever: s.cheats_ever.clone(),
                states: s.states_loaded.clone(),
                pacing: s.pacing.text(Instant::now(), s.sound.as_ref().map(|snd| snd.queue.lock().unwrap().underruns))
                    + "\n"
                    + &s.perf.as_ref().map_or(String::new(), perf::PerfLog::late_text),
                net: s.net.as_ref().map(|n| {
                    let audio = s.sound.as_ref().map(|snd| snd.overlay_facts().into());
                    n.report_text(s.game.id, s.machine.frames, audio)
                }),
                frame: before.filter(|p| p.game == s.game.id).and_then(|p| p.frame),
                kept: None,
            })
        });
        f.pads = self.gilrs.as_ref().map_or_else(Vec::new, |g| g.gamepads().map(|(_, p)| describe_pad(&p)).collect());
        f.axes = self.joy.axes_report();
        if let Some(g) = &self.gpu {
            let w = &g.window;
            let size = w.inner_size();
            f.window = format!(
                "{}x{} px, {}, scale {}, on {}",
                size.width,
                size.height,
                if w.fullscreen().is_some() { "fullscreen" } else { "windowed" },
                w.scale_factor(),
                describe_display(w)
            );
            f.displays = w
                .available_monitors()
                .map(|m| {
                    let sz = m.size();
                    let pos = m.position();
                    format!(
                        "{}: {}x{} @ {}, scale {}, at {},{}",
                        m.name().unwrap_or_else(|| "unnamed".into()),
                        sz.width,
                        sz.height,
                        m.refresh_rate_millihertz()
                            .map_or("unknown refresh".to_string(), |mhz| format!("{:.2} Hz", mhz as f64 / 1000.0)),
                        m.scale_factor(),
                        pos.x,
                        pos.y
                    )
                })
                .collect();
            f.displays.dedup();
        }
    }

    /// Take the gamepads' events (the last used one's) and `--nav`'s due
    /// now: see `pad_event`. Then the held direction's repeat, and Start
    /// and Select held long enough to open the menu.
    fn poll_pads(&mut self) {
        let now = Instant::now();
        let mut events: Vec<(pad::Event, bool, Src)> = Vec::new();
        self.claim_pads();
        let playing = !self.launcher.open && !self.menu.open && self.photo.is_none();
        watch::run!(watch::MAIN, "gamepad poll");
        self.return_from_buttons();
        let seating = self.seating();
        let screen_seating = self.players_seating();
        self.who.tick(now);
        self.ff_housekeeping();
        // Sticks that point a gun are read past gilrs' own filters, and are
        // not the menu's.
        let guns = self.pointing_guns();
        let pointing = guns > 0;
        if pointing && !self.pointing {
            self.pad_nav.release_stick();
        }
        let unpointed = self.pointing && !pointing;
        self.pointing = pointing;
        // (Out of `self` while it is read, so what is heard can be acted on.)
        let mut gilrs = self.gilrs.take();
        if let Some(g) = &mut gilrs {
            // What was read past the dead zone while pointing is put behind it.
            if unpointed {
                joy::source::rest_sticks(g);
            }
            // The controller check lists every connected device, with its elements' state.
            inputcheck::see_pads(g);
            // A device that is not (or no more) a pad is not the pad in use.
            for (id, _) in g.gamepads().filter(|(id, _)| self.joy.is_named(usize::from(*id))) {
                joy::source::leave_pads(id, &mut self.pad, &mut self.hub);
            }
            let mut raw = Vec::new();
            loop {
                let next = joy::source::pump(g, |g, id| self.joy.names(id, &g.gamepad(id)), pointing, &mut raw);
                // A wheel being set up keeps the launcher awake, as a pad's presses do.
                if !raw.is_empty() && self.menu.on_pages() {
                    self.last_input = now;
                    self.pad_events += 1;
                }
                raw.iter().for_each(|e| wheel_input(&mut self.menu.pages.wheel, e, now));
                raw.drain(..).for_each(|e| self.joy.event(e, now));
                let Some((ev, named)) = next else { break };
                inputcheck::see_pad_event(g, &ev, now);
                // When it happened, which a stall can leave well before now.
                let at = now.checked_sub(ev.time.elapsed().unwrap_or_default()).unwrap_or(now);
                let p = g.gamepad(ev.id);
                let said = players::wiring::PadEv::of(&ev.event);
                let new = matches!(said, Some(players::wiring::PadEv::Here)) || !self.who.knows(ev.id);
                let heard = Heard {
                    id: ev.id,
                    said,
                    input: pad::Event::from_gilrs(&ev.event),
                    named,
                    at,
                    name: p.name().to_string(),
                    vendor: p.vendor_id(),
                    key: (new && said.is_some()).then(|| (players::pad_key(&p), players::pad_detail(&p))),
                };
                self.heard(heard, &mut events, playing, &seating, &screen_seating, now);
            }
            // Before any is used, the first pad there stands in (the first
            // notice of a direct start may name its buttons).
            if !controls::pad_in_use_known() {
                if let Some((id, p)) = g.gamepads().find(|(id, _)| !self.joy.is_named(usize::from(*id))) {
                    controls::pad_stands_in(id.into(), p.name(), p.vendor_id());
                }
            }
        }
        self.gilrs = gilrs;
        #[cfg(test)]
        for heard in std::mem::take(&mut self.fake_pads) {
            self.heard(heard, &mut events, playing, &seating, &screen_seating, now);
        }
        // Both shoulder buttons held long enough on the Players screen.
        match &mut self.players {
            Some(screen) => {
                let ctx = screen_seating.ctx();
                let done = players::wiring::screen_tick(screen, &mut self.shoulders, &mut self.who, &ctx, now);
                for (id, done) in done {
                    let name = self.gilrs.as_ref().map_or_else(String::new, |g| g.gamepad(id).name().to_string());
                    say_joined(&name, done);
                }
            }
            // Under the box, both shoulders held take a lost place.
            None => {
                let under = !self.menu.open;
                for (id, p) in self.lost.shoulders_tick(under, &mut self.shoulders, &mut self.who, &seating.ctx(), now)
                {
                    let name = self.gilrs.as_ref().map_or_else(String::new, |g| g.gamepad(id).name().to_string());
                    say_joined(&name, p);
                }
            }
        }
        let secs = (now - self.started).as_secs_f64();
        if let Some(r) = &mut self.joy_replay {
            r.at = secs;
            let evs = joy::source::JoySource::events(r);
            evs.iter().for_each(|e| wheel_input(&mut self.menu.pages.wheel, e, now));
            evs.into_iter().for_each(|e| self.joy.event(e, now));
        }
        // A press in the launcher, the menu or photo mode is not the game's.
        let playing = self.session.as_ref().is_some_and(|s| !s.preview);
        let away = !playing || self.launcher.open || self.menu.open || self.lost.is_up();
        if away || self.photo.is_some() {
            self.joy.end_read();
        }
        self.joy.tick(now);
        self.tell_devices(away);
        self.announce_controllers();
        self.watch_players(now);
        if let Some(s) = self.session.as_ref().filter(|s| !away && !s.preview && s.script.is_none()) {
            self.joy.watch_sticks(&s.bindings);
        }
        if let Some(text) = self.joy.who_said(now) {
            self.menu.warn(text);
        }
        events.extend(self.due_nav().into_iter().map(|e| (e, true, Src::Player)));
        self.stress_tick(now);
        self.live_tick(now);
        if self.menu.checking() {
            self.check_sample();
        }
        self.report_tick();
        self.pad_events += events.len() as u64;
        if !events.is_empty() {
            self.last_input = now;
        }
        for (ev, scripted, src) in events {
            if scripted {
                self.triggers.scripted(ev);
            }
            // The pad's own gate stands in for the player's for this event.
            let swap = |app: &mut Self| {
                if let Src::Pad(id) = src {
                    std::mem::swap(&mut app.gate, app.hub.gate_mut(id));
                }
            };
            // The player whose gun its stick may be.
            let at = match src {
                Src::Pad(id) if !self.hub.is_claimed(id) => self.who.plays(players::Who::Pad(id), &seating.ctx()),
                // Not a gun's: a pad bound by name, a scripted event.
                _ => None,
            };
            let guns_stick = pad::gun_stick(&ev, Some(at.unwrap_or(usize::MAX)), guns);
            swap(self);
            if !guns_stick && !self.pages_input(ev, src, now) {
                self.pad_event(ev, scripted, now);
            }
            // A press over before the game reads still lasts a frame, unless
            // the gate keeps it from the game (a hotkey's second half, a menu's, the operator's).
            let press = match ev {
                pad::Event::Pressed(b) if !scripted && pad::tappable(b) => Some(b),
                _ => None,
            };
            let playing = !self.menu.open
                && !self.lost.is_up()
                && !self.launcher.open
                && self.photo.is_none()
                && self.session.as_ref().is_some_and(|s| !s.preview);
            swap(self);
            if let (Some(b), true, Src::Pad(id)) = (press, playing, src) {
                self.hub.tap(id, b);
            }
        }
        if (self.launcher.open || self.menu.open || self.lost.is_up()) && !self.menu.pages_listen() {
            // A held direction's repeat is an event too (it wakes an idle menu).
            if let Some(nav) = self.pad_nav.repeat(now) {
                self.navs.push((nav, true));
                self.pad_events += 1;
            }
        }
        if !self.launcher.open && !self.menu.open && self.photo.is_none() {
            let mut open = self.gate.tick(now);
            open |= self.hub.tick(now);
            if open {
                self.set_menu(true);
                self.menu.pad_used = true;
            }
        }
        // (A rumble chosen by a press is kept.)
        self.who.save();
    }

    /// What one controller said, told to whoever it is for: who plays, the
    /// Players page, the box over a lost controller, and what it gives the
    /// menus and the game (`events`).
    #[allow(clippy::too_many_arguments)]
    fn heard(
        &mut self,
        h: Heard,
        events: &mut Vec<(pad::Event, bool, Src)>,
        playing: bool,
        seating: &Seating,
        screen_seating: &Seating,
        now: Instant,
    ) {
        let (at, named) = (h.at, h.named);
        // What is pressed under the box is not the game's until let go.
        // (Start and Select are `hold_back_inputs`'.)
        if let Some(pad::Event::Pressed(b)) = h.input.filter(|_| self.lost.is_up()) {
            if self.lost.holds_back(b) {
                self.hub.gate_mut(h.id).keep(b);
            }
        }
        // Whose it is, and what it says about who is in charge.
        if let Some(said) = h.said {
            let key = h.key.clone();
            let describe = || key.expect("asked of a new one only");
            let lost = players::wiring::seen(&mut self.who, h.id, said, named, describe, &seating.ctx(), at);
            // A network game can't be paused for it (`lost::said_gone`).
            let net = self.session.as_ref().is_some_and(|s| s.net.is_some() && !s.preview);
            let alone = unattended(&self.opts);
            if let Some(text) = lost::said_gone(&lost, net, alone, &mut self.who, &seating.ctx()) {
                self.menu.warn(text);
            }
            // Under the box, a press that joins takes the lost place, and a
            // wheel, which the menus don't read, works it (`lost::Watch::heard`).
            let under = !self.menu.open && self.players.is_none();
            let (joy, bindings) = (&self.joy, self.session.as_ref().map(|s| &s.bindings));
            let mine = |t: &romset::bindings::joy::JoyToken| joy.id_of(t.device) == Some(h.id.into());
            let gun = |b| bindings.and_then(|s| players::wiring::gun_fire(s, b, mine, |t| joy.button(t)));
            let turn = |b| bindings.and_then(|s| players::wiring::wheel_move(s, b, mine, |t| joy.button(t)));
            let ctx = seating.ctx();
            let heard =
                self.lost.heard(under, &mut self.shoulders, &mut self.who, h.id, said, named, gun, turn, &ctx, at, now);
            if let Some(p) = heard.joined {
                say_joined(&h.name, p);
            }
            self.navs.extend(heard.nav.map(|n| (n, false)));
            if heard.all {
                return;
            }
            if let Some(screen) = &mut self.players {
                let ctx = screen_seating.ctx();
                // Whether it is set up as this gun game's gun.
                // (Not `screen_bindings`: the screen is borrowed.)
                let running = self.session.as_ref().filter(|s| !s.preview && s.game.id == screen.game.id);
                let bindings = running.map(|s| &s.bindings).or(self.players_bindings.as_ref());
                let gun = bindings.filter(|_| ctx.kind == romset::Cabinet::Gun).and_then(|b| {
                    let players::wiring::PadEv::Down(button) = said else { return None };
                    let mine = |t: &romset::bindings::joy::JoyToken| self.joy.id_of(t.device) == Some(h.id.into());
                    players::wiring::gun_fire(b, button, mine, |t| self.joy.button(t))
                });
                let (all, done) = players::wiring::on_screen(
                    screen,
                    &mut self.shoulders,
                    &mut self.who,
                    h.id,
                    said,
                    named,
                    gun,
                    &ctx,
                    at,
                );
                if let Some(done) = done {
                    say_joined(&h.name, done);
                }
                if all {
                    return;
                }
            }
        }
        // Named devices (wheels, pedals) are read by `joy` alone: no menu.
        if named {
            match h.said {
                Some(players::wiring::PadEv::Here) => {
                    println!("controller    connected: {} (not a gamepad: bind it)", h.name)
                }
                Some(players::wiring::PadEv::Gone) => {
                    println!("controller    disconnected: {}", h.name);
                    self.hub.forget(h.id);
                }
                _ => {}
            }
            return;
        }
        // Caps and sentences follow the pad last pressed or pushed well over.
        if let Some(e) = h.input {
            controls::note_pad_use(h.id.into(), e, &h.name, h.vendor);
        }
        match h.said {
            Some(players::wiring::PadEv::Here) => println!("controller    connected: {}", h.name),
            Some(players::wiring::PadEv::Gone) => {
                println!("controller    disconnected: {}", h.name);
                if let Some(f) = &mut self.ff {
                    f.stop();
                }
                self.hub.forget(h.id);
                controls::pad_gone(h.id.into());
                if self.pad == Some(h.id) {
                    self.pad = None;
                }
            }
            _ => {}
        }
        // Its press answers which of two it is: neither the game's nor the menu's.
        if h.input.is_some_and(|e| self.joy.who_pad(h.id.into(), e)) {
            return;
        }
        // A pad the game's bindings name: its ordinary layout is off.
        if self.hub.is_claimed(h.id) {
            if let Some(e) = h.input {
                let r = self.hub.claimed_event(h.id, e, self.pad, playing);
                if r.took_over {
                    self.pad = Some(h.id);
                }
                events.extend(r.forward.map(|e| (e, false, Src::Pad(h.id))));
            }
            return;
        }
        // Each pad has its own gate, and its buttons reach whoever's it
        // is; the menus' sticks follow the pad in use (`padhub`).
        if let Some(e) = h.input {
            let r = self.hub.event(h.id, e, self.pad);
            if r.took_over {
                self.pad = Some(h.id);
            }
            events.extend(r.forward.map(|e| (e, false, Src::Pad(h.id))));
        }
    }

    /// A pad's event while the settings screen waits for an input to bind:
    /// the input wanted, and no move in the menu. False if it does not wait
    /// for a pad's.
    fn pages_input(&mut self, ev: pad::Event, src: Src, now: Instant) -> bool {
        use pad::Event;
        if !self.menu.pages_listen_pad() {
            return false;
        }
        let id = match src {
            Src::Pad(id) => Some(usize::from(id)),
            Src::Player => None,
        };
        // Guide ends a try, for a pad whose B doesn't work.
        if ev == Event::Pressed(gilrs::Button::Mode) && self.menu.pages_tries() {
            self.gate.keep(gilrs::Button::Mode);
            self.menu.pages.end_try();
            return true;
        }
        let pages = &mut self.menu.pages;
        match ev {
            // B held cancels: it is the input wanted once let go.
            Event::Pressed(gilrs::Button::East) => {
                self.gate.keep(gilrs::Button::East);
                pages.back_button(true, now);
            }
            Event::Released(b) => {
                self.gate.release(b, now);
                // (A direction held when the wait began is let go.)
                self.pad_nav.event(ev, now);
                if b == gilrs::Button::East && pages.back_button(false, now) {
                    pages.caught(id, romset::bindings::Capture::Button(romset::PadButton::East));
                }
            }
            ev => {
                if let Event::Pressed(b) = ev {
                    self.gate.keep(b);
                }
                // (The stick goes on being pushed after it is bound.)
                self.pad_nav.swallow(ev, now);
                if let Some(c) = controls::captured(ev) {
                    pages.caught(id, c);
                }
            }
        }
        true
    }

    /// A gamepad event: a press skips the splash (and does nothing else,
    /// unless `scripted`); else it's for the Controls page waiting for a
    /// binding (Guide cancels), the launcher, or the game: through the gate
    /// (`pad::Gate`), which opens and closes the menu, to the menu while
    /// it's open.
    fn pad_event(&mut self, ev: pad::Event, scripted: bool, now: Instant) {
        use pad::Event;
        if let Event::Released(b) = ev {
            self.gate.release(b, now);
        }
        if let (Event::Pressed(b), true, false) = (ev, self.splash.active(), scripted) {
            self.gate.keep(b);
            return self.splash.skip();
        }
        // A or Start lifts a held start, and the game never sees that press
        // (`starting::Lift`, a Model 3 set's pads' too).
        match self.lift.event(ev, self.start_held()) {
            starting::Press::LetGo(b) => self.pad_gates().for_each(|g| g.release(b, now)),
            starting::Press::Lifts(b) => {
                self.skip_start();
                self.pad_gates().for_each(|g| g.keep(b));
                return;
            }
            starting::Press::Other => {}
        }
        if self.launcher.open {
            self.menu_nav(ev, now);
            return;
        }
        if self.photo.is_some() {
            if let Event::Pressed(b) = ev {
                self.gate.keep(b);
                self.photo_button(b);
            }
            return;
        }
        if self.operator.is_some() && self.operator_event(ev) {
            return;
        }
        if let (Event::Pressed(b), false) = (ev, self.menu.open) {
            if let Some(hotkey) = self.gate.hotkey(b) {
                return self.hotkey(hotkey, now);
            }
        }
        if let Event::Pressed(b) = ev {
            if self.gate.press(b, now, self.menu.open) {
                // The whole menu, from any of its pages.
                self.set_menu(!self.menu.open);
                self.menu.pad_used = true;
                return;
            }
        }
        if self.menu.open || self.lost.is_up() {
            self.menu_nav(ev, now);
        }
    }

    /// Every gate a pad's button can reach the game through.
    fn pad_gates(&mut self) -> impl Iterator<Item = &mut pad::Gate> {
        std::iter::once(&mut self.gate).chain(self.hub.gates_mut())
    }

    /// A start is being held, with nothing over it: a press may lift it.
    fn start_held(&self) -> bool {
        let over = self.menu.open || self.launcher.open || self.m3.as_ref().is_some_and(m3::Session::over_the_game);
        !over && self.starting.as_ref().is_some_and(|w| w.cover.held())
    }

    /// Lift a start that is being held. True if one was.
    fn skip_start(&mut self) -> bool {
        if !self.start_held() {
            return false;
        }
        let (now, reduced) = (self.started.elapsed().as_secs_f64(), self.reduced_motion());
        let Some(w) = self.starting.as_mut() else { return false };
        w.cover.skip(now, reduced);
        true
    }

    /// A pad's event as the menu's and the launcher's move. On the settings
    /// screen View is Undo ([`pages::ViewTap`]).
    fn menu_nav(&mut self, ev: pad::Event, now: Instant) {
        let nav = self.view_tap.nav(&mut self.pad_nav, ev, now, self.menu.on_pages());
        self.navs.extend(nav.into_iter().map(|n| (n, false)));
    }

    /// A pad event in operator mode: d-pad down is `service` and A is
    /// `test` (kept from the game's bindings, `Gate::operator`), B ends the
    /// mode. True if the event is used up.
    fn operator_event(&mut self, ev: pad::Event) -> bool {
        let Some(op) = &mut self.operator else { return false };
        if op.pad_event(ev) {
            self.gate.keep(gilrs::Button::East);
            self.end_operator();
            return true;
        }
        false
    }

    /// Operator mode is over: the game has its buttons back.
    fn end_operator(&mut self) {
        self.operator = None;
        self.operator_armed = None;
        self.operator_gates();
    }

    /// Operator mode's pad remap, as it is now, on every gate
    /// (`operator::set_gates`): the player's and each of the hub's pads'.
    fn operator_gates(&mut self) {
        let gates = std::iter::once(&mut self.gate).chain(self.hub.gates_mut());
        operator::set_gates(self.operator.as_ref(), gates);
    }

    /// What Select and a button do with the menu closed (`pad::Hotkey`):
    /// photo mode, quick save and load act at once, as the keyboard's F8,
    /// F5 and F9 do; the operator menu asks for a second press.
    fn hotkey(&mut self, hotkey: pad::Hotkey, now: Instant) {
        use pad::Hotkey;
        match hotkey {
            Hotkey::QuickSave => self.save_slot(0),
            Hotkey::QuickLoad => {
                self.load_slot(0);
            }
            Hotkey::Steering => self.toggle_steering_feel(),
            Hotkey::Photo => {
                if self.session.as_ref().is_some_and(|s| !s.preview) {
                    self.set_menu(false);
                    if let Err(e) = self.enter_photo() {
                        self.menu.error(format!("Photo mode: {e}"));
                    }
                }
            }
            Hotkey::Operator => {
                if let Err(why) = self.operator_allowed() {
                    return self.menu.warn(format!("Operator menu: {why}"));
                }
                if operator::waiting(self.operator_armed, now) {
                    self.operator_armed = None;
                    self.start_operator(true);
                } else {
                    self.operator_armed = Some(now);
                    self.menu.warn(operator::again(controls::pad_in_use()));
                }
            }
        }
    }

    /// F6 and Select+B: flip between the game's steering feel and Direct, to
    /// hear the difference mid-game. Not saved (the Controls page's choice
    /// stays); a new game starts with the choice. With Direct chosen there
    /// is nothing to flip to, and the notice says where to choose.
    fn toggle_steering_feel(&mut self) {
        let Some(s) = self.session.as_ref().filter(|s| !s.preview) else { return };
        let b = &s.bindings;
        let steers = (0..b.controls().analogs.len())
            .any(|i| b.controls().analogs[i].steering && controls::is_stick(b.axis(i).axis));
        if !steers {
            return self.menu.notify("Steering feel: no steering stick in this game");
        }
        let feel = self.values.tuning.feel;
        if feel == steer::Feel::Direct {
            return self.menu.notify("Steering: Direct (choose a feel in Settings, Controls)");
        }
        self.steer_ab = !self.steer_ab;
        let now = if self.steer_ab { steer::Feel::Direct } else { feel };
        self.menu.notify(format!("Steering: {}", now.label()));
    }

    /// Whether the GPU's time per frame is wanted now: `--perf-log`, or the
    /// overlay up. (The timestamp feature can be on without it.)
    fn want_gpu_time(&self) -> bool {
        self.opts.perf_log || self.perf_overlay.on()
    }

    /// F7: the performance overlay Off, Compact, Full, Off. Kept (it is the
    /// Display tab's setting too).
    fn cycle_overlay(&mut self) {
        if self.launcher.open || self.session.as_ref().is_none_or(|s| s.preview) {
            return;
        }
        let linked = self.session.as_ref().is_some_and(|s| s.link.is_some());
        let note = self.perf_overlay.cycle(&mut self.settings, linked);
        self.menu.notify(note);
    }

    /// The overlay's setting, as the menu or F7 left it (`overlay::State::change`).
    fn set_overlay(&mut self, o: overlay::Setting) {
        self.perf_overlay.change(o, &mut self.settings);
    }

    /// One redraw's sample for the overlay (only while it is on), and the
    /// audio's state beside it; none while the game isn't what the window
    /// shows (a preview, link play, the menu open).
    fn overlay_sample(&mut self, ran: u32, emulate: Duration) {
        let pacing = self.overlay_pacing();
        let s = self.session.as_ref().filter(|s| !s.preview && s.link.is_none() && !self.menu.open);
        let audio = || s.and_then(|s| s.sound.as_ref()).map(|snd| snd.overlay_facts());
        self.perf_overlay.sample(s.is_some(), ran, emulate, pacing, audio);
    }

    /// How the game is paced now (`overlay::pacing`).
    fn overlay_pacing(&self) -> overlay::Pacing {
        overlay::pacing(self.per_refresh(), self.gpu.as_ref().and_then(|g| g.refresh), FPS)
    }

    /// What the overlay shows besides its samples: None when it isn't up (off,
    /// the menu open over it, link play, which draws a window a machine).
    fn overlay_facts(&self) -> Option<overlay::Facts> {
        let s = self.session.as_ref().filter(|s| !s.preview && s.link.is_none())?;
        if !self.perf_overlay.shown(self.menu.open) {
            return None;
        }
        let g = self.gpu.as_ref()?;
        let run_ahead = s.run_ahead.as_ref().map_or(0, |ra| ra.frames());
        let mode = overlay::mode_text(run_ahead, self.per_refresh().is_some(), self.opts.fast, self.sync.behind);
        let present = overlay::present_text(g.config.present_mode, g.refresh);
        let mut f = self.perf_overlay.facts(FPS, self.overlay_pacing(), mode, present, self.vrr_on(), self.gpu_timed);
        f.net = s.net.as_ref().and_then(|n| n.panel.clone());
        Some(f)
    }

    /// Why the operator menu can't be started now, if it can't.
    fn operator_allowed(&self) -> Result<(), &'static str> {
        let s = self.session.as_ref().filter(|s| !s.preview);
        operator::allowed(operator::Playing {
            game: s.is_some(),
            network: s.is_some_and(|s| s.net.is_some()),
            link: s.is_some_and(|s| s.link.is_some()),
        })
    }

    /// Start operator mode: the menu is closed, the game runs on, `test` is
    /// tapped for a few frames (that opens its test menu), and the pad's d-pad
    /// down and A are `service` and `test` until B, the Esc menu, a reset
    /// or the game's end.
    fn start_operator(&mut self, pad_used: bool) {
        let Some(set) = self.session.as_ref().filter(|s| !s.preview).map(|s| s.game.id) else { return };
        self.set_menu(false);
        self.operator = Some(operator::Mode::new(set, pad_used));
        self.menu.notify("Operator menu");
    }

    /// Keyboard and the last used gamepad onto the cabinet's controls, by
    /// the game's bindings (`romset::Controls`), or the `--input` script.
    fn apply_inputs(&mut self) {
        self.apply_inputs_read();
        // What was pressed since the last read has been read.
        self.taps.clear();
        self.hub.end_read();
        self.joy.end_read();
        // A network game has no service or test switch (`operator_allowed`): whatever they are
        // bound to, on either path, they are let go.
        if let Some(s) = self.session.as_mut().filter(|s| s.net.is_some() && !s.preview) {
            let bus = &mut s.machine.bus;
            let pressed = ["service", "test"]
                .iter()
                .any(|n| bus.controls.button(n).is_some_and(|b| bus.inputs[b.port as usize] & b.bit == 0));
            for n in ["service", "test"] {
                model2::input::set_button(bus, n, false);
            }
            if pressed && !self.net_op_toast {
                self.menu.warn("Service and test switches: not in a network game");
            }
            self.net_op_toast = pressed;
        }
    }

    /// The pads the running game's bindings name are theirs alone in it (`Joy::claims`).
    fn claim_pads(&mut self) {
        // (A scripted run reads no device: it has nothing to ask.)
        let real = |s: &&Session| !s.preview && s.script.is_none() && !self.launcher.open;
        let running = self.session.as_ref().filter(real);
        let ask = !self.menu.open && self.photo.is_none();
        let ids = self.joy.playing(running.map(|s| &s.bindings), ask);
        let pads = self.gilrs.iter().flat_map(|g| g.gamepads()).map(|(id, _)| id);
        self.hub.claim(pads.filter(|id| ids.contains(&usize::from(*id))).collect());
    }

    /// What `who` is asked about now: the running game's, else a game of one
    /// player (the launcher's).
    fn seating(&self) -> Seating {
        match self.session.as_ref().filter(|s| !s.preview) {
            Some(s) => Seating::of(s, self.gilrs.as_ref(), &self.joy, self.hub.claimed()),
            // (No game: nobody's controls, and nothing to fall back from.)
            None => Seating {
                kind: romset::Cabinet::Driving,
                players: 1,
                rigs: Vec::new(),
                claimed: Vec::new(),
                applies: false,
            },
        }
    }

    /// And of `game`, running or not (the Players screen's).
    fn seating_for(&self, game: romset::catalogue::Entry, machines: Option<usize>) -> Seating {
        let running = self.session.as_ref().filter(|s| !s.preview && s.game.id == game.id);
        if let Some(s) = running.filter(|s| s.net.is_some()) {
            return Seating::of(s, self.gilrs.as_ref(), &self.joy, self.hub.claimed());
        }
        let machines = machines.or_else(|| running?.link.as_ref().map(|l| l.n()));
        let bindings = self.screen_bindings(game);
        Seating::new(game, machines, bindings, self.gilrs.as_ref(), &self.joy, self.hub.claimed())
    }

    /// The controls of `game` that the Players screen goes by.
    fn screen_bindings(&self, game: romset::catalogue::Entry) -> Option<&romset::Bindings> {
        let running = self.session.as_ref().filter(|s| !s.preview && s.game.id == game.id);
        running.map(|s| &s.bindings).or(self.players_bindings.as_ref())
    }

    /// The Players screen's (the running game's when it is closed: nothing
    /// asks it then).
    fn players_seating(&self) -> Seating {
        match &self.players {
            Some(p) => self.seating_for(p.game, p.link.then_some(p.n)),
            None => self.seating(),
        }
    }

    /// How many players the running game has: those set on one cabinet, else one.
    fn seated(&self) -> usize {
        let seating = self.seating();
        let ctx = seating.ctx();
        let in_ = |p: &usize| self.who.describe(*p, &ctx).is_some();
        (0..ctx.players).filter(in_).count()
    }

    fn apply_inputs_read(&mut self) {
        self.poll_pads();
        // Operator mode: every pad's d-pad down and A are service and test, not the game's
        // (a pad that came since too, as on Model 3).
        self.operator_gates();
        let dead = self.values.tuning.stick.dead as f32 / 100.0;
        for &id in self.hub.claimed() {
            let Some(p) = self.gilrs.as_ref().map(|g| g.gamepad(id)) else { continue };
            let held = |b| self.hub.pad_button(id, controls::button(b));
            self.joy.feed_pad(id.into(), controls::raw_axes(&p), held, dead);
        }
        let mouse_aim = self.mouse_aim();
        // The keys held, and those pressed and let go since the last read.
        let keys_now = self.taps.keys(&self.keys);
        // Named devices are not read while the menu is open.
        let (joy, wheel) = ((!self.menu.open).then_some(&self.joy), self.values.wheel);
        let seating = self.seating();
        let Some(s) = &mut self.session else { return };
        s.machine.bus.gear.gate = self.values.gear_gate;
        s.machine.bus.view.plain = self.operator.is_some();
        // (Under a network game the menu is over a running game: the controls are
        // the menu's, the game's let go. A linked machine's gates see to that.)
        let in_menu = self.menu.open && s.link.is_none();
        let gilrs = self.gilrs.as_ref();
        let axes = |id| gilrs.map(|g| controls::raw_axes(&g.gamepad(id)));
        let frame = cabinet::Frame {
            keys: &keys_now,
            hub: &self.hub,
            axes: &axes,
            players: &self.who,
            ctx: seating.ctx(),
            joy,
            wheel,
            tuning: self.values.tuning.with_feel_bypassed(self.steer_ab),
            point: self.values.stick_point,
            in_menu,
            mouse: cabinet::Mouse { aim: mouse_aim, buttons: self.mouse_buttons, there: self.mouse_there },
        };
        if let Some(l) = s.link.as_mut() {
            // Link play: each player drives their machine.
            let machines = std::iter::once(&mut s.machine).chain(l.machines.iter_mut());
            for (i, m) in machines.enumerate().take(players::MAX) {
                let script = if i == 0 { s.script.as_ref() } else { l.scripts[i - 1].as_ref() };
                match script {
                    Some(script) => script.apply(m.frames, &mut m.bus),
                    None => self.cabinet.apply_machine(i, &mut m.bus, &s.bindings, &frame),
                }
            }
            return;
        }
        match &s.script {
            Some(script) => script.apply(s.machine.frames, &mut s.machine.bus),
            None => {
                let read = self.cabinet.apply(&mut s.machine.bus, &s.bindings, &frame);
                // Every frame is logged, a pad read or not: a named device's
                // readings are logged with none (`make named-device-test`).
                if let Some(log) = &mut self.stick_log {
                    let b = &s.bindings;
                    log.game(|a| {
                        (0..b.controls().analogs.len()).any(|i| b.controls().analogs[i].steering && b.axis(i).axis == a)
                    });
                    let devices = sticklog::Devices::of(joy, b, wheel, frame.tuning);
                    let (raw, steer) = read.map_or((None, None), |(r, s)| (Some(r), Some(s)));
                    log.frame(s.machine.frames, raw.as_ref(), steer.as_ref(), frame.tuning, devices);
                }
                if let Some(op) = &mut self.operator {
                    // (The keyboard's F1 and F2 were read above; these are added.)
                    let (service, test) = op.switches();
                    for (name, on) in [("service", service), ("test", test)] {
                        if on {
                            model2::input::set_button(&mut s.machine.bus, name, true);
                        }
                    }
                }
            }
        }
    }

    /// No stick crosshair until its pad is used again: a game starting, being
    /// reset or loading a state.
    fn hide_sights(&mut self) {
        self.cabinet.hide_sights();
    }

    /// The guns gamepad sticks point in the running game (`stick_aim =
    /// point`); 0 when none do.
    fn pointing_guns(&self) -> usize {
        let game = self.session.as_ref().filter(|_| self.values.stick_point && !self.launcher.open).map(|s| s.game);
        game.filter(|g| g.controls.stick_aims_gun()).map_or(0, |g| g.controls.guns.len())
    }

    /// While guns are pointed: whether the pad in use points with its right
    /// stick.
    fn pointing_right(&self) -> Option<bool> {
        let guns = self.pointing_guns();
        self.session.as_ref().filter(|_| guns > 0)?;
        let at = self.pad.and_then(|id| self.who.plays(players::Who::Pad(id), &self.seating().ctx()));
        Some(self.cabinet.points_right(at.unwrap_or(0)))
    }

    /// What the pad reads now, for the Controls page.
    fn pad_live(&self) -> controls::PadLive {
        let pad = self.gilrs.as_ref().and_then(|g| self.pad.map(|id| g.gamepad(id)));
        // (Its picture and words follow the pad last used, seated or not.)
        controls::PadLive { style: controls::pad_in_use(), ..controls::PadLive::of(pad.as_ref()) }
    }

    /// Where the mouse points in the game's view (fractions), None off it.
    fn mouse_aim(&self) -> Option<(f32, f32)> {
        let (g, (x, y)) = (self.gpu.as_ref()?, self.mouse?);
        g.view.to_view_fraction(x as f32 - g.origin.0 as f32, y as f32 - g.origin.1 as f32)
    }

    /// Where gamepad sticks aim guns, in view fractions, each with the
    /// player and whether its number is said beside its crosshair (not the
    /// one pad's).
    fn stick_sights(&self) -> Vec<((f32, f32), (usize, bool))> {
        let Some(s) = self.session.as_ref() else { return Vec::new() };
        let c = &s.game.controls;
        if c.guns.is_empty() || s.script.is_some() || s.preview {
            return Vec::new();
        }
        let seating = self.seating();
        let ctx = seating.ctx();
        let aims: Vec<_> = (0..ctx.players).map(|p| self.who.aim(p, &ctx)).collect();
        let players = self.who.is_set(&ctx).then(|| self.seated());
        self.values.sights.shown(self.cabinet.sights(c, &aims), c.guns, players)
    }

    /// What the mouse's pointer is over the game now: in a gun game the
    /// crosshair of the player it aims for.
    fn pointer_now(&self) -> sight::Pointer {
        let aside = self.menu.visible() || self.launcher.open || self.players.is_some() || self.photo.is_some();
        if let Some(m) = &self.m3 {
            return m.pointer();
        }
        let Some(s) = self.session.as_ref().filter(|s| !s.preview && !aside) else { return sight::Pointer::Arrow };
        let c = &s.game.controls;
        let seating = self.seating();
        let ctx = seating.ctx();
        let player = self.who.plays(players::Who::Desk, &ctx);
        self.values.sights.pointer(c, player.unwrap_or(0), self.who.is_set(&ctx))
    }

    /// (After egui has had the frame: it sets the pointer too.)
    fn show_pointer(&mut self, el: &ActiveEventLoop) {
        let want = self.pointer_now();
        self.pointer.set(Some(el), self.gpu.as_ref().map(|g| &*g.window), want);
    }

    /// [`Self::stick_sights`] in window pixels.
    fn stick_crosshairs(&self) -> Vec<((f32, f32), (usize, bool))> {
        let Some(g) = self.gpu.as_ref() else { return Vec::new() };
        let place = |((x, y), player): ((f32, f32), (usize, bool))| {
            let (ox, oy) = g.view.to_output(x * model2::video::WIDTH as f32, y * model2::video::HEIGHT as f32);
            ((ox + g.origin.0 as f32, oy + g.origin.1 as f32), player)
        };
        self.stick_sights().into_iter().map(place).collect()
    }

    /// Start the game's controller rumble if the setting is on (or
    /// `--ff-log` asks for the log), and say so in the startup log.
    fn ff_start(&mut self, s: &mut Session, values: &GameSettings) {
        self.ff = None;
        s.machine.bus.ff_tap = None;
        self.menu.pages.wheel.leave();
        let wheel = wheel_force::games::find(s.game.id).filter(|_| {
            !s.preview
            && s.link.is_none()
            && s.net.is_none()
            && !self.opts.fast
            // (Turned on in the menu, it starts in the game being played.)
            && self.menu.pages.wheel.cli != Some(false)
        });
        let want = values.force_feedback == ff::Mode::Rumble;
        if want && cfg!(target_os = "macos") {
            println!("ff            no rumble on macOS (gilrs has none there)");
            return;
        }
        if s.preview || s.link.is_some() {
            return;
        }
        let Some(run) =
            self.ff_begin(s.game.id, s.game.force_feedback, values.force_feedback, values.ff_gain, wheel.is_some())
        else {
            return;
        };
        s.machine.bus.ff_tap = Some(Vec::new());
        self.ff = Some(run);
        if let Some(game) = wheel {
            self.menu.pages.wheel.start(game);
        }
    }

    /// A game's rumble, Model 2's or Model 3's (`id` its name, `proto` how
    /// its bytes decode, if they do; `mode` and `gain` its settings;
    /// `wheel`: wheel force is to play it): the `ff::Run` if the setting is
    /// on, wheel force is or `--ff-log` wants the log, and the game's bytes
    /// decode; the startup log says which.
    fn ff_begin(
        &mut self,
        id: &str,
        proto: Option<romset::FfProtocol>,
        mode: ff::Mode,
        gain: Option<u8>,
        wheel: bool,
    ) -> Option<ff::Run> {
        let want = mode == ff::Mode::Rumble;
        if !(want || wheel || self.ff_log.is_some()) {
            return None;
        }
        let Some(proto) = proto else {
            if want {
                println!("ff            {id}: no rumble in this game (its commands are not decoded)");
            }
            return None;
        };
        let mut run = ff::Run::new(proto, romset::games::bumps::bumps(id), mode, gain);
        run.set_ground(romset::games::ground::ground(id));
        println!("ff            {}", run.describe(id));
        if want {
            self.ff_ensure_host();
        }
        Some(run)
    }

    /// Start a Model 3 set's rumble as `ff_start` does a Model 2 game's,
    /// or again with its settings changed: the session's tap on while
    /// there is a `ff::Run` (`m3::rumble`).
    fn m3_ff_start(&mut self) {
        if let Some(f) = &mut self.ff {
            f.release();
        }
        self.ff = None;
        let Some(m) = &mut self.m3 else { return };
        let (mode, gain) = m.ff_settings();
        let (set, proto) = (m.set().to_string(), m.ff_protocol());
        let may = m.ff_wheel_may() && m.wheel_ref().cli != Some(false);
        m.wheel().leave();
        let wheel = wheel_force::games::find(&set).filter(|_| may);
        self.m3_ff_values = Some((mode, gain));
        // (As a Model 2 game's: on macOS the setting is said and ignored.)
        let run = if mode == ff::Mode::Rumble && cfg!(target_os = "macos") {
            println!(
                "ff            force_feedback = rumble: this platform has no rumble through gilrs; setting ignored"
            );
            None
        } else {
            self.ff_begin(&set, proto, mode, gain, wheel.is_some())
        };
        // Not decoded, but `--ff-log` asked: the bytes as they are.
        self.m3_ff_raw = proto.is_none() && self.ff_log.is_some();
        if self.m3_ff_raw {
            println!("ff            {set}: its commands are not decoded; --ff-log has them as they are");
        }
        if let Some(m) = &self.m3 {
            m.ff_tap(run.is_some() || self.m3_ff_raw);
        }
        if let (Some(m), Some(game), true) = (&mut self.m3, wheel, run.is_some()) {
            m.wheel().start(game);
        }
        self.ff = run;
    }

    /// At a Model 3 session's wake: the frames its board model ran since
    /// the last become rumble (and `--ff-log` lines), as `ff_frame` does a
    /// Model 2 game's; stopped while the game is held for the player, and
    /// on a reset or a load; Test rumble; the Rumble tab's line; and the
    /// rumble started again when its settings changed.
    fn m3_ff(&mut self) {
        let Some(m) = self.m3.as_mut() else { return };
        let poll = m.ff_poll();
        if poll.stop {
            m.wheel().pause();
        }
        // (A reset or a load goes on at once: the fade in is anew.)
        if poll.restarted {
            m.wheel().restarted();
        }
        if self.m3_ff_values != Some(m.ff_settings()) {
            self.m3_ff_start();
        }
        if let Some(gain) = poll.test {
            self.ff_test_start(gain);
        }
        if self.m3.as_ref().is_some_and(m3::Session::ff_menu_open) {
            let view = self.m3_rumble_view();
            if let Some(m) = self.m3.as_mut() {
                m.set_rumble_view(view);
            }
        }
        if self.ff.is_none() {
            if let (true, Some(log)) = (self.m3_ff_raw, &mut self.ff_log) {
                use std::io::Write;
                for f in poll.frames.iter().filter(|f| !f.bytes.is_empty()) {
                    let _ = writeln!(log, "{}", ff::raw_line(f.number, &f.bytes));
                }
            }
            return;
        }
        let fields = self.m3_wheel(&poll.frames);
        let pad = self.ff_pad().and_then(|id| self.ff_host_id(id));
        let Some(run) = &mut self.ff else { return };
        let host = if self.ff_own.is_some() { self.ff_own.as_mut() } else { self.gilrs.as_mut() };
        let log = &mut self.ff_log;
        m3::rumble::drive(run, &poll, host, pad, |frame, step, sink, ground| {
            if let Some(log) = log {
                use std::io::Write;
                let wheel = fields.iter().find(|f| f.0 == frame.number).map_or("", |f| f.1.as_str());
                let _ = writeln!(log, "{}{ground}{wheel}", ff::log_line(frame.number, step, sink));
            }
        });
    }

    /// A Model 3 session's frames to the wheel, as `ff_frame` gives it a
    /// Model 2 game's; what the log has of each.
    fn m3_wheel(&mut self, frames: &[m3::rumble::Frame]) -> Vec<(u64, String)> {
        let (Some(run), Some(m)) = (&self.ff, self.m3.as_mut()) else { return Vec::new() };
        if frames.is_empty() || !m.wheel_ref().active() {
            return Vec::new();
        }
        let steering = m.ff_steering(self.gilrs.as_ref());
        let (set, proto) = (m.set().to_string(), run.protocol());
        let mut fields = Vec::new();
        for f in frames {
            let pedals = m.ff_pedals(f);
            let frame = wheel_force::GameFrame {
                set: &set,
                number: f.number,
                proto,
                sent: &f.bytes,
                machine: None,
                pedals: &pedals,
                buttons: f.buttons,
            };
            let said = m.wheel().game_frame(&frame, |at, n| f.peek(at, n), steering.as_ref());
            fields.extend(said.map(|s| (f.number, s)));
        }
        if let Some(notice) = m.wheel().take_notice() {
            m.ff_warn(notice);
        }
        let asks = wheel_force::supported() && m.wheel_ref().cli != Some(false);
        if let Some(ask) = steering.filter(|_| asks).and_then(|s| m.ff_ask_range(&s)) {
            m.ff_warn(ask);
        }
        fields
    }

    /// The player's wheel force: lent to a Model 3 session while it plays.
    fn wheel(&mut self) -> &mut wheel_force::Force {
        match &mut self.m3 {
            Some(m) => m.wheel(),
            None => &mut self.menu.pages.wheel,
        }
    }

    /// The Rumble tab's line for a Model 3 set: where its rumble goes.
    fn m3_rumble_view(&self) -> menu::RumbleView {
        let Some(m) = &self.m3 else { return Default::default() };
        let pad = self.ff_pad().and_then(|id| {
            let p = self.gilrs.as_ref()?.connected_gamepad(id)?;
            p.is_ff_supported()
                .then(|| menu::RumblePad { name: p.name().to_string(), player: m.ff_seat_of(id).map(|n| n + 1) })
        });
        let title = romset::catalogue::display_name(m.set());
        menu::RumbleView { pad, game: Some((title, m.ff_protocol().is_some())), testing: self.ff_test.is_some() }
    }

    /// The Model 3 set has ended: its rumble with it.
    fn m3_ff_end(&mut self) {
        if let Some(f) = &mut self.ff {
            f.release();
        }
        self.ff = None;
        self.m3_ff_values = None;
        self.m3_ff_raw = false;
        if std::mem::take(&mut self.ff_log_m3) {
            self.ff_log = None;
        }
    }

    /// After a game frame: the commands the game wrote to its drive board
    /// become rumble (and a `--ff-log` line), once a frame.
    fn ff_frame(&mut self) {
        if self.ff.is_none() {
            return;
        }
        let pad = self.ff_pad().and_then(|id| self.ff_host_id(id));
        let Some(run) = &mut self.ff else { return };
        let Some(s) = self.session.as_mut() else { return };
        let bus = &mut s.machine.bus;
        let tapped = bus.ff_tap.as_mut().map(std::mem::take).unwrap_or_default();
        let cmds = run.protocol().commands(tapped, bus.lamp_latch(), |at| bus.peek(at, 1));
        let mut wheel_fields = String::new();
        if self.menu.pages.wheel.active() {
            let mut found = self.gilrs.as_ref().and_then(|g| wheel_force::find(&self.joy, &s.bindings, g));
            if let Some((_, steering)) = &mut found {
                steering.lock = self.values.wheel.lock;
            }
            let board = bus.drive.as_ref().and_then(|d| d.wheel());
            let pedals = s.game.controls.analogs.iter().filter(|a| !a.steering);
            let pedals: Vec<_> = pedals.map(|a| (bus.analog[a.channel as usize], a.centre)).collect();
            let frame = wheel_force::GameFrame {
                set: s.game.id,
                number: s.machine.frames,
                proto: run.protocol(),
                sent: &cmds,
                machine: board,
                pedals: &pedals,
                buttons: bus.inputs,
            };
            let steering = found.as_ref().map(|w| &w.1);
            wheel_fields =
                self.menu.pages.wheel.game_frame(&frame, |at, n| bus.peek(at, n), steering).unwrap_or_default();
            if let Some(notice) = self.menu.pages.wheel.take_notice() {
                self.menu.warn(notice);
            }
            // (Not where it was turned off for the run, or can't be had.)
            let asks = wheel_force::supported() && self.menu.pages.wheel.cli != Some(false);
            if let Some(ask) = found.filter(|_| asks).and_then(|(_, s)| self.joy.ask_range(&s)) {
                self.menu.warn(ask);
            }
        }
        run.read_ground(|at, n| bus.peek(at, n));
        let bump = run.bump(|at, n| bus.peek(at, n));
        let wheel = s.game.controls.analogs.iter().find(|a| a.steering);
        let wheel = wheel.map_or(0.0, |a| (bus.analog[a.channel as usize] as f32 - a.centre as f32) / 127.5);
        let host = if self.ff_own.is_some() { self.ff_own.as_mut() } else { self.gilrs.as_mut() };
        let (step, sink) = run.frame(host, pad, &cmds, bump, wheel);
        let ground = run.ground_note();
        if let (Some(log), false) = (&mut self.ff_log, cmds.is_empty() && bump.is_none() && ground.is_empty()) {
            use std::io::Write;
            let _ = writeln!(log, "{}{ground}{wheel_fields}", ff::log_line(s.machine.frames, &step, sink));
        }
    }

    /// The pad that drives the cabinet, and so gets its rumble: player 1's own
    /// with players set, else the chosen one, else the one last used.
    fn ff_pad(&self) -> Option<gilrs::GamepadId> {
        // A Model 3 set's players and pads are its session's while it plays.
        if let Some(m) = &self.m3 {
            return m.ff_pad().filter(|&id| !self.is_force_wheel(id));
        }
        let seating = self.seating();
        let ctx = seating.ctx();
        let claimed = || self.hub.claimed().first().copied().filter(|_| !self.who.is_set(&ctx));
        let pad = self.who.rumble_for(&ctx, self.pad).or_else(claimed);
        pad.filter(|&id| !self.is_force_wheel(id))
    }

    /// Whether pad `id` is a wheel that has wheel force: no rumble for it.
    fn is_force_wheel(&self, id: gilrs::GamepadId) -> bool {
        let Some(p) = self.gilrs.as_ref().and_then(|g| g.connected_gamepad(id)) else { return false };
        let (joy, force) = match &self.m3 {
            Some(m) => (m.ff_joy(), m.wheel_ref()),
            None => (&self.joy, &self.menu.pages.wheel),
        };
        let on = joy.wheel_on((p.vendor_id(), p.product_id()), p.os_name());
        p.vendor_id().zip(p.product_id()).is_some_and(|usb| force.has_wheel(usb, on))
    }

    /// A pad of the player's gilrs as the gilrs that rumbles knows it (the
    /// second one, when there is one).
    fn ff_host_id(&self, id: gilrs::GamepadId) -> Option<gilrs::GamepadId> {
        let Some(own) = &self.ff_own else { return Some(id) };
        let main = self.gilrs.as_ref()?;
        let list = |g: &Gilrs| {
            g.gamepads()
                .map(|(i, p)| {
                    let k = players::pad_key(&p);
                    (i, (k.name, k.uuid))
                })
                .collect::<Vec<_>>()
        };
        ff::translate(&list(main), id, &list(own))
    }

    /// Make sure some gilrs has the force feedback thread (`ff::host`):
    /// the second one is built the first time it is wanted.
    fn ff_ensure_host(&mut self) -> bool {
        if ff::silenced() {
            return false;
        }
        match ff::host(self.ff_main, self.ff_own.is_some()) {
            ff::Host::Main => self.gilrs.is_some(),
            ff::Host::Own => true,
            ff::Host::Build => match gilrs::GilrsBuilder::new().with_force_feedback(true).build() {
                Ok(g) => {
                    println!("ff            rumble wanted: started a gilrs with force feedback (for rumble only)");
                    self.ff_own = Some(g);
                    true
                }
                Err(e) => {
                    println!("ff            could not start gilrs' force feedback: {e}; no rumble");
                    false
                }
            },
        }
    }

    /// Each redraw: Test rumble ends when its time is up and the second
    /// gilrs is kept up to date (its events dropped). It is never dropped:
    /// its force feedback thread would outlive it (see `ff::Host`).
    fn ff_housekeeping(&mut self) {
        if let Some(g) = self.gilrs.as_ref().filter(|_| wheel_force::supported()) {
            let (on_pages, wheel) = match &mut self.m3 {
                Some(m) => (m.ff_on_pages(), m.wheel()),
                None => (self.menu.on_pages(), &mut self.menu.pages.wheel),
            };
            if on_pages {
                let paths =
                    g.gamepads().filter_map(|p| Some((usize::from(p.0), wheel_force::path_of(&p.1)?))).collect();
                wheel.set_paths(paths);
            }
            wheel.restore(|usb| {
                let mut pads = g.gamepads().filter(|p| p.1.vendor_id().zip(p.1.product_id()) == Some(usb));
                pads.next().and_then(|p| wheel_force::path_of(&p.1))
            });
        }
        // The first run ends with its screen.
        if !self.m3.as_ref().map_or_else(|| self.menu.on_pages(), m3::Session::ff_on_pages) {
            self.wheel().end_run();
        }
        if self.ff_test.as_ref().is_some_and(|t| Instant::now() >= t.until) {
            self.ff_test = None;
        }
        if let Some(g) = &mut self.ff_own {
            while g.next_event().is_some() {}
        }
    }

    /// The rumble setting or gain changed under a running game: start its
    /// rumble again with them.
    fn ff_restart(&mut self) {
        let Some(mut s) = self.session.take() else { return };
        let values = self.values.clone();
        self.ff_start(&mut s, &values);
        self.session = Some(s);
    }

    /// Test rumble: half a second at the chosen strength (`gain`, `None`:
    /// auto) on the pad that would get the game's rumble. The one rumble
    /// that plays with the menu open.
    fn ff_test_start(&mut self, gain: Option<u8>) {
        if cfg!(target_os = "macos") {
            return;
        }
        self.ff_test = None;
        let Some(id) = self.ff_pad().filter(|_| self.ff_ensure_host()) else {
            println!("ff            test rumble: no controller to rumble");
            return;
        };
        let Some(id) = self.ff_host_id(id) else {
            println!("ff            test rumble: the controller is not known to the rumble gilrs");
            return;
        };
        let host = if self.ff_own.is_some() { self.ff_own.as_mut() } else { self.gilrs.as_mut() };
        let Some(g) = host else { return };
        let (name, vendor, product) = {
            let p = g.gamepad(id);
            (p.name().to_string(), p.vendor_id(), p.product_id())
        };
        let gain = ff::gain_for(gain, &name, vendor, product);
        match ff::Output::new(g, id) {
            Ok(mut out) => {
                out.set(ff::test_motors(gain));
                println!("ff            test rumble on {name}, gain {gain}%");
                let until = Instant::now() + Duration::from_millis(ff::TEST_MS);
                self.ff_test = Some(FfTest { _out: out, until });
            }
            Err(e) => println!("ff            test rumble on {name}: {e}"),
        }
    }

    /// What the Steering and rumble page says about rumble: where it goes and what
    /// the game sends (nothing while the menu is closed).
    fn rumble_view(&self, game: Option<&'static romset::Game>) -> menu::RumbleView {
        if !self.menu.open {
            return menu::RumbleView::default();
        }
        let pad = self.ff_pad().and_then(|id| {
            let p = self.gilrs.as_ref()?.connected_gamepad(id)?;
            p.is_ff_supported().then(|| menu::RumblePad {
                name: p.name().to_string(),
                player: {
                    let seating = self.seating();
                    let ctx = seating.ctx();
                    self.who.plays(players::Who::Pad(id), &ctx).filter(|_| self.who.is_set(&ctx)).map(|n| n + 1)
                },
            })
        });
        menu::RumbleView {
            pad,
            game: game.map(|g| (g.title.to_string(), g.force_feedback.is_some())),
            testing: self.ff_test.is_some(),
        }
    }

    /// A key, before anything else has it: the wheel's stop key, and Esc.
    /// True: it was F10 stopping the force, and is done with.
    fn wheel_key(&mut self, code: KeyCode) -> bool {
        let wheel = self.wheel();
        if !(wheel.live() || wheel.run().is_some()) {
            return false;
        }
        if code == KeyCode::Escape {
            wheel.pause();
        }
        if !wheel.stops(code) {
            return false;
        }
        let by = if code == wheel_force::STOP_KEY { wheel_force::Stop::F10 } else { wheel_force::Stop::Key(code) };
        wheel.stop_pressed(by);
        if let Some(notice) = wheel.take_notice() {
            match &mut self.m3 {
                Some(m) => m.ff_warn(notice),
                None => self.menu.warn(notice),
            }
        }
        code == wheel_force::STOP_KEY
    }

    /// Stop all rumble (paused, in the menu, quitting).
    fn ff_stop(&mut self) {
        self.wheel().pause();
        if let Some(f) = &mut self.ff {
            f.stop();
        }
    }

    /// Hold the sound output while the game is paused (`Sound::pause`).
    fn pause_sound(&mut self, paused: bool) {
        if let Some(s) = self.session.as_mut() {
            let others = s.link.iter_mut().flat_map(|l| l.sounds.iter_mut().flatten());
            for snd in s.sound.iter_mut().chain(others) {
                snd.pause(paused);
            }
        }
    }

    /// Run the frames that are due (unless paused in the menu). A network game's frames run
    /// on its pacer's timer (`net_wake`), not here: a redraw takes the frames run since the
    /// last one for its bookkeeping (the audio rate, the panel).
    fn emulate(&mut self) -> Result<u32, i960::cpu::Stop> {
        let now = Instant::now();
        self.redraws += 1;
        // A network session that ended (a player left, the connection was lost, the
        // states differ): back to the launcher with the reason, unless this is a
        // scripted run, which reports it as it stops.
        if self.opts.frames.is_none() {
            let over = self
                .session
                .as_mut()
                .and_then(|s| s.net.as_mut())
                .and_then(|n| Some((n.anon(n.ended.as_ref()?), n.ended.take()?)));
            if let Some((logged, why)) = over {
                println!("net link play ended: {logged}");
                self.leave_game();
                self.set_menu(false);
                self.launcher.open = true;
                self.launcher_seen = true;
                self.menu.error(format!("The network game ended: {why}"));
                return Ok(0);
            }
        }
        // A network game doesn't pause for the menu: the others would wait for
        // it. The game runs on underneath with this player's controls let go.
        let net_game = self.session.as_ref().is_some_and(|s| s.net.is_some() && !s.preview);
        let presented = self.session.as_ref().is_some_and(|s| s.runs_beside(self.preview.from));
        let waits = self.menu.open && !net_game && !presented || self.lost.is_up();
        if waits || self.session.is_none() || self.net_paused_now() {
            // A network game keeps its link alive while paused (the others wait for it): its
            // pacer, paused, does that on its timer.
            if net_game {
                self.net_wake();
            }
            self.owed = 0;
            if let Some(s) = &mut self.session {
                s.pacing.pause(now);
            }
            self.paused_at.get_or_insert(now);
            self.resume_watch = None;
            self.pause_sound(true);
            self.ff_stop();
            // Paused: keep the clock with the game for when it resumes.
            if let Some(s) = &self.session {
                self.epoch = now - Duration::from_secs_f64(s.machine.frames as f64 / clock_fps());
            }
            return Ok(0);
        }
        self.pause_sound(false);
        // Test hook: `REMODEL_TEST_STALL=MS@SECONDS` stops this thread once, MS
        // milliseconds, SECONDS into the run (an audio underrun not from a pause).
        {
            static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if let Some((ms, at)) = std::env::var("REMODEL_TEST_STALL").ok().and_then(|v| {
                let (a, b) = v.split_once('@')?;
                Some((a.parse::<u64>().ok()?, b.parse::<f64>().ok()?))
            }) {
                if self.started.elapsed().as_secs_f64() >= at && !DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(ms));
                }
            }
        }
        if let Some(t) = self.paused_at.take().filter(|_| self.opts.perf_log) {
            let snd = self.session.as_ref().and_then(|s| s.sound.as_ref());
            perf::emit(&format!(
                "{}resume        paused {:.1} s; clock reset (epoch at frame {}, owed {}, {} since the last redraw){}",
                perf::stamp(),
                t.elapsed().as_secs_f64(),
                self.session.as_ref().map_or(0, |s| s.machine.frames),
                self.owed,
                self.last_emulate.map_or("no redraw".to_string(), |l| format!("{:.1} s", l.elapsed().as_secs_f64())),
                snd.map_or(String::new(), |s| format!(
                    "; audio queue {:.0} ms, step {:.4}",
                    s.queued() * 1000.0,
                    s.step()
                ))
            ));
            self.resume_watch = Some(ResumeWatch::new(now));
        }
        // A live replay: the next part's state is loaded where the recording loaded it.
        self.live_boundary();
        let frames = self.session.as_ref().map_or(0, |s| s.machine.frames);
        // Follow the display (one frame per refresh, or per two) or the clock.
        let (due, speed) = match self.per_refresh() {
            // A network game: its pacer's (below).
            _ if net_game => (frames, 1.0),
            // `--fast`: as fast as it goes.
            // `--shot-frames`: one frame per draw, each one shot.
            _ if self.opts.fast && self.opts.shot_frames.is_some() => (frames + 1, 1.0),
            _ if self.opts.fast => (frames + MAX_CATCH_UP as u64, 1.0),
            // A frame per refresh gone by since the last redraw, not per
            // redraw: a redraw that comes late (the surface waited past a
            // vblank) runs the frames of the refreshes it missed, so the
            // game keeps its speed and the audio its pitch.
            Some(k) => {
                let hz = self.gpu.as_ref().and_then(|g| g.refresh).unwrap_or(60.0);
                let dt = self.last_emulate.map_or(0.0, |l| (now - l).as_secs_f64());
                let n = pacing::refreshes_gone(&mut self.refresh_part, dt, hz);
                let before = self.refreshes;
                self.refreshes += n;
                let f = if k == 1.0 { n } else { self.refreshes / 2 - before / 2 };
                (frames + f + std::mem::take(&mut self.owed), hz * k / FPS)
            }
            None => (((now - self.epoch).as_secs_f64() * clock_fps()) as u64, 1.0),
        };
        // `--frames`: the game stops at that frame.
        let due =
            self.opts.frames.filter(|_| self.session.as_ref().is_some_and(|s| !s.preview)).map_or(due, |n| due.min(n));
        // A live replay stops where its part does (a load, or the end).
        let due = match &self.live {
            Some(l) if self.session.as_ref().is_some_and(|s| !s.preview) => due.min(l.until()),
            _ => due,
        };
        // Late: a single game makes up to `CATCH_UP` frames to catch up, the rest
        // of the lateness dropped (the clock moves on below), rather than a
        // sprint of several frames in one redraw that shows as the game
        // running fast.
        let catch_up = if self.opts.fast { MAX_CATCH_UP } else { MAX_CATCH_UP.min(CATCH_UP) };
        let mut ran = 0;
        let t_real = Instant::now();
        let net_emulate = if net_game {
            // What is due now runs before the picture is taken, and the frames run since the
            // last redraw are this one's.
            self.net_wake();
            let (n, emu) = self.net_pacer.take_ran();
            ran = n;
            Some(emu)
        } else {
            None
        };
        while !net_game && self.session.as_ref().is_some_and(|s| s.machine.frames < due) && ran < catch_up {
            // `--quick-save-at` and the rest, between frames as Model 3's: a
            // load or a reset ends this redraw's frames (the game is elsewhere).
            if self.scripted_due() {
                break;
            }
            if self.session.as_ref().is_some_and(|s| !s.preview) {
                if self.live.is_some() {
                    self.live_step();
                } else {
                    self.apply_inputs();
                }
                // The pad opened the menu: pause now.
                if self.menu.open {
                    break;
                }
            }
            let s = self.session.as_mut().unwrap();
            if let Some(r) = &mut self.tour_rec {
                // The tour recorder: the inputs this frame runs with. A
                // jump in the frame count (a state loaded, another game)
                // ends it: the line would not replay from power-on.
                if !self.tour_rec_stopped
                    && !s.preview
                    && s.link.is_none()
                    && s.net.is_none()
                    && s.machine.frames >= r.frames()
                {
                    if s.machine.frames == r.frames() {
                        let (c, b) = (s.machine.bus.controls, &s.machine.bus);
                        r.sample(s.machine.frames, c, &b.inputs, &b.analog);
                    } else {
                        eprintln!(
                            "--record-tour: stopped at frame {}: the game did not run on from there (a state loaded, or not started from power-on)",
                            r.frames()
                        );
                        self.tour_rec_stopped = true;
                    }
                }
            }
            // `--record`: the inputs this frame runs with, and now and then its hash.
            if let Some(r) = &mut self.rec {
                if !s.preview && s.link.is_none() && s.net.is_none() {
                    r.before_frame(s, self.started.elapsed().as_secs_f64());
                }
            }
            Self::before_frame(s);
            match &mut s.link {
                // Every machine a frame, alongside each other, then the link blocks across.
                Some(l) => l.step(&mut s.machine)?,
                None => {
                    s.machine.run_slice(u64::MAX)?;
                }
            }
            self.after_frame();
            ran += 1;
        }
        self.count_play(now, ran);
        if let Some(w) = &mut self.resume_watch {
            let snd = self.session.as_ref().and_then(|s| s.sound.as_ref()).map(|s| (s.step(), s.queued()));
            if w.redraw(now, ran, snd) {
                self.resume_watch = None;
            }
        }
        self.real_emulate = net_emulate.unwrap_or_else(|| t_real.elapsed());
        // Frames the display's pace asked for that there was no room for,
        // when the game is not itself too slow to follow it.
        let still_due = due.saturating_sub(self.session.as_ref().map_or(due, |s| s.machine.frames));
        let hz = self.gpu.as_ref().and_then(|g| g.refresh).unwrap_or(60.0);
        self.owed = if self.per_refresh().is_some() && self.real_emulate.as_secs_f64() * hz < 0.5 {
            still_due.min(OWED_MAX)
        } else {
            0
        };
        // Run-ahead: from the newest real frame, the frames shown.
        if let Some(s) = self.session.as_mut().filter(|_| ran > 0) {
            if let Some(ra) = &mut s.run_ahead {
                let t = Instant::now();
                let r = ra.run(&mut s.machine);
                self.stats.run_ahead += t.elapsed();
                self.stats.ahead += 1;
                if let Err(e) = r {
                    // The game will stop there itself, that many frames on.
                    eprintln!("run-ahead stopped: {e:?}");
                    s.run_ahead = None;
                    s.machine.bus.geo.set_smooth(self.values.motion_on());
                }
            }
        }
        // The audio rate for the next frames: the game's speed, scaled by
        // how well it kept it since the last redraw (a geometrizer slower
        // than real time holds it back), so the audio slows with the game
        // instead of running dry.
        let dt = self.last_emulate.map_or(0.0, |l| (now - l).as_secs_f64());
        self.last_emulate = Some(now);
        if let Some(s) = self.session.as_mut().filter(|s| !s.preview) {
            s.pacing.redraw(now, ran, self.real_emulate, 1000.0 / FPS);
        }
        // Frames that fell due and were not run (the time dropped below, by the
        // clock or by the refreshes missed), not the frames that were: see
        // `sound::kept_feed`. Those owed to the next redraw (`owed`) still run,
        // so they are not dropped.
        let late = match self.session.as_ref().map(|s| s.machine.frames) {
            Some(f) if f < due && self.per_refresh().is_some() => (due - f).saturating_sub(self.owed) as f64,
            Some(f) if f < due => (now - self.epoch).as_secs_f64() * clock_fps() - f as f64,
            _ => 0.0,
        };
        if let Some(s) = self.session.as_mut() {
            if dt > 0.0 {
                let others = s.link.iter_mut().flat_map(|l| l.sounds.iter_mut().flatten());
                // A network game: a short hold is not slowness (`sound::net_feed`).
                let held = s.net.as_ref().and_then(|n| n.held_for());
                let due_f = dt * FPS * speed;
                // The hold now, or the longest that ended since the last redraw (one that
                // cleared through the retry timer is never seen as held).
                let ended = s.net.as_mut().map(|n| n.take_longest_hold()).unwrap_or_default();
                let held_frames =
                    held.into_iter().chain(Some(ended).filter(|d| !d.is_zero())).max().map(|h| h.as_secs_f64() * FPS);
                let ran_f = match &s.net {
                    // The forgiveness is for the hold still on; what kind of slowness this
                    // is, for the longest of them (`NetFeed::feed_longest`).
                    Some(_) => self.net_feed.feed_longest(
                        dt,
                        ran as f64,
                        due_f,
                        held.map(|h| h.as_secs_f64() * FPS),
                        held_frames,
                    ),
                    None => sound::kept_feed(due_f, late),
                };
                if s.net.is_some() {
                    if let Some(snd) = s.sound.as_mut() {
                        snd.set_net_slow(self.net_feed.steady());
                    }
                }
                for snd in s.sound.iter_mut().chain(others) {
                    snd.set_speed(speed, dt, ran_f, due_f);
                }
                let holds = s.net.as_ref().map(|n| n.held_boundaries());
                let floor_change = s.sound.as_mut().zip(holds).and_then(|(snd, h)| snd.net_tick(dt, held_frames, h));
                if let Some((pull, calls, floor)) = s.sound.as_mut().and_then(|snd| snd.take_device_news()) {
                    // Known about a second after the stream starts, and again if it grows.
                    let line = format!(
                        "audio device  pulls {:.1} ms at once ({calls} callback{} back to back){}",
                        pull * 1000.0,
                        if calls == 1 { "" } else { "s" },
                        floor.map_or(String::new(), |f| format!(
                            "; the network game's sound queue floor is {:.0} ms",
                            f * 1000.0
                        ))
                    );
                    if self.opts.perf_log {
                        perf::emit(&format!("{}{line}", perf::stamp()));
                    } else {
                        println!("{line}");
                    }
                }
                if self.opts.perf_log || std::env::var_os("REMODEL_NET_LOG").is_some() {
                    for (at, why) in s.sound.as_mut().map(|snd| snd.take_ignored_trouble()).unwrap_or_default() {
                        perf::emit(&format!(
                            "{}audio floor  frame {}: {why} at {at:.1} s into the session, left out (start-up)",
                            perf::stamp(),
                            s.machine.frames
                        ));
                    }
                }
                if let Some((floor, why)) = floor_change {
                    if self.opts.perf_log || std::env::var_os("REMODEL_NET_LOG").is_some() {
                        perf::emit(&format!(
                            "{}audio floor  frame {}: the network game's sound queue floor is now {:.0} ms ({why})",
                            perf::stamp(),
                            s.machine.frames,
                            floor * 1000.0
                        ));
                    }
                }
            }
        }
        self.net_tick(ran);
        // For the log: the audio running dry, as it happens (once a
        // second at most), with what the game was doing.
        if let Some(s) = self.session.as_mut().filter(|s| !s.preview) {
            let (id, frames) = (s.game.id, s.machine.frames);
            if let Some(snd) = &mut s.sound {
                let underruns = snd.queue.lock().unwrap().underruns;
                if underruns > self.underruns_logged
                    && self.underrun_logged_at.is_none_or(|t| t.elapsed().as_secs_f64() >= 1.0)
                {
                    // The queue now is after this redraw's audio went in: the
                    // dry-out was earlier (`ago`), after the gap that caused it
                    // (`worst`, the longest since the last line).
                    let (in_queue, ago, worst) = snd.dry_report();
                    perf::emit(&format!(
                        "{}underrun      {} frame {}: the audio ran dry ({} so far; last {} ago; {:.0} ms in the device queue now, longest redraw gap since the last line {:.1} ms)",
                        perf::stamp(),
                        id,
                        frames,
                        underruns,
                        ago.map_or("?".to_string(), |a| format!("{:.0} ms", a * 1000.0)),
                        in_queue * 1000.0,
                        worst * 1000.0
                    ));
                    self.underruns_logged = underruns;
                    self.underrun_logged_at = Some(Instant::now());
                }
            }
        }
        let frames = self.session.as_ref().map_or(0, |s| s.machine.frames);
        if net_game {
            // (The pacer keeps the clock.)
        } else if self.per_refresh().is_some() || frames < due {
            // Following the display (or fell behind): keep the clock current.
            self.epoch = now - Duration::from_secs_f64(frames as f64 / clock_fps());
        }
        Ok(ran)
    }

    /// What a frame of the session runs with, before it runs: photo mode's history and the
    /// cheats that are on.
    fn before_frame(s: &mut Session) {
        if let Some(d) = test_emu_cost().filter(|_| !s.preview) {
            std::thread::sleep(d);
        }
        // Photo mode's history: the inputs this frame runs with, and a
        // save state now and then (nothing in the machine changes).
        if let Some(h) = &mut s.history {
            if s.run_ahead.is_some() && h.copies() {
                h.stop_copying();
            }
            h.before_frame(&mut s.machine);
        }
        // The cheats that are on, held as a tour's pokes are (after the
        // history noted them: its replays hold them too).
        s.machine.bus.apply_holds();
    }

    /// `--quick-save-at F`, `--quick-load-at F`, `--reset-at F`: F5, F9 or
    /// the menu's Start the game over at frame F, between frames, each once, as a
    /// Model 3 set's board model takes them (`m3::emulate`). True if the
    /// game is now elsewhere (a load or a reset).
    fn scripted_due(&mut self) -> bool {
        let Some(f) = self.session.as_ref().filter(|s| !s.preview).map(|s| s.machine.frames) else { return false };
        let m = &mut self.opts.more;
        let (save, load, reset) = (m.quick_at.0 == Some(f), m.quick_at.1 == Some(f), m.reset_at == Some(f));
        if save {
            m.quick_at.0 = None;
        }
        if load {
            m.quick_at.1 = None;
        }
        if reset {
            m.reset_at = None;
        }
        if save {
            self.save_slot(0);
        }
        if load {
            self.load_slot(0);
        }
        if reset {
            self.reset_game();
        }
        load || reset
    }

    /// After a frame of the session has run (and, in a network game, passed its boundary):
    /// the catalogue, the sound, the fast-forward count.
    fn after_frame(&mut self) {
        let Some(s) = self.session.as_mut() else { return };
        if let Some(c) = &mut s.catalogue {
            c.tick(&mut s.machine.bus);
        }
        if let Some(log) = &mut self.sound_log {
            use std::io::Write;
            for &(cycle, control, byte) in &s.machine.bus.uart_log {
                let ctl = if control { " ctl" } else { "" };
                let _ = writeln!(log, "{} {} {cycle} {byte:02x}{ctl}", s.game.id, s.machine.frames);
            }
            let _ = log.flush();
        }
        match &mut s.sound {
            Some(snd) => snd.send(&mut s.machine.bus),
            None => s.machine.bus.uart_log.clear(),
        }
        if let Some(l) = &mut s.link {
            l.send_sound();
        }
        self.ff_frame();
    }

    /// A network game is paused: its pacer runs nothing and keeps the session alive, and the
    /// others wait without counting it a hold. No player action does it: the menu is no pause
    /// (the game runs on under it), photo mode is refused (`photo::refused`) and the launcher
    /// leaves the game (`open_launcher`). Only the test hook `REMODEL_TEST_NET_PAUSE` pauses
    /// (the races' 20 s pauses); photo mode is kept here in case it is ever allowed.
    fn net_paused_now(&self) -> bool {
        self.photo.is_some() || in_net_pause(test_net_pauses(), self.started.elapsed().as_secs_f64())
    }

    /// A network game's frames: what its pacer says is due now (`linknet::NetPacer`), and when
    /// it wants to be woken next (None: no network game).
    fn net_wake(&mut self) -> Option<Instant> {
        self.session.as_ref().filter(|s| !s.preview && s.net.is_some())?;
        let paused = self.net_paused_now();
        if paused != self.net_pacer.paused() {
            self.net_pacer.set_paused(paused);
        }
        let mut p = std::mem::take(&mut self.net_pacer);
        let r = p.wake(&mut NetFrames(self));
        self.net_pacer = p;
        let (at, ended) = match r {
            Ok(w) => (w.at, w.end.is_some()),
            Err(e) => {
                self.game_stopped(e);
                return None;
            }
        };
        if let Some(e) = self.net_pacer.epoch() {
            self.epoch = e;
        }
        if ended {
            // The next redraw goes back to the launcher with the reason.
            self.redraw();
        }
        self.net_wake_at = Some(at);
        Some(at)
    }

    /// A network game's panel for this redraw (the verdict, the badge and the Network
    /// section read it), and its lines in the log: the verdict when it changes, and with
    /// `--perf-log` (or `REMODEL_NET_LOG=1` for these lines alone) a `net` line a second, a
    /// `netpeer` line per other machine every five seconds, and a `delay` line per change.
    fn net_tick(&mut self, ran: u32) {
        static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let logging = self.opts.perf_log || *ENV.get_or_init(|| std::env::var_os("REMODEL_NET_LOG").is_some());
        let display_hz = match (self.per_refresh(), self.gpu.as_ref().and_then(|g| g.refresh)) {
            (Some(_), Some(hz)) => Some(hz),
            _ => None,
        };
        let pacing = display_hz.map_or("exact".to_string(), |hz| format!("display {hz:.0} Hz"));
        let emulate_ms = self.real_emulate.as_secs_f64() * 1000.0;
        let Some(s) = self.session.as_mut().filter(|s| !s.preview) else { return };
        let frames = s.machine.frames;
        let audio = s.sound.as_ref().map(|snd| (snd.step(), snd.queued() * 1000.0));
        let Some(n) = s.net.as_mut() else { return };
        let at = n.secs();
        if ran > 0 {
            n.feed_emulate(emulate_ms / ran as f64, at);
        }
        n.tick(at, frames);
        if let Some(line) = n.verdict_change() {
            let line = n.anon(&line);
            if logging {
                perf::emit(&format!("{}net verdict   {line}", perf::stamp()));
            } else {
                println!("net verdict   {line}");
            }
        }
        let underruns = || s.sound.as_ref().map_or(0, |snd| snd.queue.lock().unwrap().underruns);
        n.log_lines(logging, frames, &pacing, || audio.map(|(step, queued)| (step, queued, underruns())));
    }

    /// Emulate what's due and keep the stats; false if the game stopped.
    fn run_due(&mut self) -> (u32, Duration) {
        let t0 = Instant::now();
        let span = perf::spans::begin();
        watch::run!(watch::MAIN, "emulate");
        let result = self.emulate();
        watch::run!(watch::MAIN, "after emulate");
        perf::spans::end(perf::spans::Kind::Emulate, span);
        if let (Ok(1..), Some(s)) = (&result, &self.session) {
            // When the newest frame was due: on the clock, or now when
            // following the display (which sets the clock to now).
            self.smooth_at = self.epoch + Duration::from_secs_f64(s.machine.frames as f64 / clock_fps());
        }
        let emulate_time = t0.elapsed();
        if let (Ok(ran), Some(s)) = (&result, &mut self.session) {
            if let Some(p) = &mut s.perf {
                p.redraw(&s.machine, *ran, emulate_time, s.sound.as_ref().map(|snd| snd.queued()));
            }
        }
        match result {
            Ok(ran) => {
                let st = &mut self.stats;
                st.emulating += emulate_time;
                st.emulated += ran;
                if ran == 0 && !self.menu.open && self.photo.is_none() {
                    st.repeats += 1;
                } else if ran > 0 {
                    st.longest_gap = st.longest_gap.max(st.last_new.elapsed());
                    st.last_new = Instant::now();
                }
                (ran, emulate_time)
            }
            Err(e) => {
                self.game_stopped(e);
                (0, emulate_time)
            }
        }
    }

    /// The game's CPU stopped: the session ends, with the reason in the menu (or in the
    /// launcher's preview).
    fn game_stopped(&mut self, e: i960::cpu::Stop) {
        eprintln!("stopped: {e:?}");
        let preview = self.session.as_ref().filter(|s| s.preview).map(|s| s.game.id.to_string());
        self.session = None;
        match preview {
            Some(set) => {
                self.preview.failed.insert(&set, "the game stopped".to_string(), &self.settings.rom);
            }
            None => {
                self.menu.error(saves::GAME_STOPPED.to_string());
                self.open_launcher();
            }
        }
    }

    /// Copy the session's current frame for drawing (into the drawer's
    /// `draw::Core::frame`, so the drawer must be idle) and say how to draw
    /// it: this frame's polygons if the geometrizer has them in time for
    /// this refresh (`t0`, when the redraw started), else the previous
    /// frame's; with smooth motion, in-betweens. None without a session.
    ///
    /// The game's machine or run-ahead's, whichever is shown: a switch
    /// between them starts the renderer's video RAM and temporal
    /// accumulation afresh, as their versions and frames are each
    /// machine's own.
    fn capture_game(&mut self, t0: Instant) -> Option<draw::GameJob> {
        self.sync_pack();
        let look = self.look_current();
        let bordered = self.gun_border().is_some();
        let paused = scene!(self).paused;
        // (Network play runs on the exact clock, like variable refresh.)
        let vrr = self.vrr_active() || self.session.as_ref().is_some_and(|s| s.net.is_some());
        let (Some(g), Some(s)) = (&mut self.gpu, &mut self.session) else { return None };
        // When the geometrizer is the slowest part, drawing the previous
        // frame's polygons lets it run alongside the next frame instead of
        // after it, at the cost of the polygons lagging a frame.
        let budget = frame_budget(g.refresh, self.values.exact || vrr);
        let period = frame_budget(g.refresh, self.values.exact || vrr || self.sync.behind).as_secs_f64();
        let ahead = s.run_ahead.as_ref().is_some_and(|ra| ra.is_ahead_of(&s.machine));
        let switched = ahead != s.drew_ahead;
        s.drew_ahead = ahead;
        let core = g.drawer.core();
        if switched {
            core.frame.forget();
        }
        // Anti-aliasing, the depth buffer and smooth shading (by the game's
        // rules): the game's settings, not the launcher preview's (flat).
        // Every image (game frame, in-between, late, run-ahead) is shaded
        // by the renderer from the polygons it draws.
        let mut quality = if s.plain_preview() && !s.sample {
            preview_quality()
        } else {
            game_quality(&self.values, self.temporal_supported, &self.menu.pages, s.game)
        };
        quality.filter.square |= bordered;
        self.drawn_filter = quality.filter.filter;
        // Linked and network machines draw without temporal anti-aliasing (no
        // motion data: their recording is never on) and smooth motion.
        let linked = s.link.is_some();
        if !s.alone() || s.preview {
            quality.temporal = 0;
        }
        let preview = s.preview;
        let bus = &mut s.shown().bus;
        let span = perf::spans::begin();
        let late = !bus.geo.wait_until(t0 + budget.mul_f64(0.8));
        perf::spans::end(perf::spans::Kind::Geometry, span);
        core.frame.capture(bus, late);
        self.stats.copied += core.frame.bytes;
        if late {
            self.stats.geo_late += 1;
        }
        // Smooth motion's in-betweens: by its setting, not just its
        // recording (which temporal anti-aliasing turns on too); only on a
        // display faster than the game, and not when it's already behind.
        // (Not `refresh_divisor`: that finds the displays the game follows, 60 and
        // 120 Hz; this is every display with room for in-betweens, 75 Hz up.)
        let fast = pacing::in_betweens(vrr, self.values.smooth_on(), g.refresh, FPS)
            && !self.sync.behind
            && !self.menu.open
            && !linked
            && !preview;
        // With smooth shading or material maps, an in-between gets its own
        // lighting side channel (its replay records it as the game frame's
        // was), so it is shaded at the level of the frames around it.
        // (In-betweens are of the geometrizer's newest frame: not when late.)
        let lit = (quality.shading != gpu::Shading::Flat || quality.materials)
            && !late
            && !linked
            && bus.geo.engine().light_on();
        // Link play: the other machines' frames, each in its own copy and renderer.
        if let Some(l) = &mut s.link {
            core.ensure_views(l.n(), self.max_anisotropy, self.temporal_supported);
            for (m, v) in l.machines.iter_mut().zip(core.views.iter_mut()) {
                let late = !m.bus.geo.wait_until(t0 + budget.mul_f64(0.8));
                v.frame.capture(&mut m.bus, late);
                self.stats.copied += v.frame.bytes;
                self.stats.geo_late += late as u32;
            }
        }
        // For the frame log: what this picture is.
        self.drawing = Some((s.shown().frames, ahead, late));
        Some(draw::GameJob {
            forget_ram: switched,
            reset_history: switched,
            // (A linked set's views share no history worth holding.)
            still: paused && !linked,
            quality,
            look,
            rules: (&s.game.shading, hud_mask(s.game)),
            smooth: fast.then_some((self.smooth_at, period)),
            lit,
            compare: None,
            live: None,
            link: g.link.as_ref().map(|l| l.views.clone()),
        })
    }

    /// Account for the draw just done (`draw::Drawer::take_report`): the
    /// status line's counters, the frame log.
    fn take_report(&mut self) {
        let Some(g) = &mut self.gpu else { return };
        let Some(r) = g.drawer.take_report() else { return };
        let drawing = self.drawing.take();
        if let Some(msg) = r.failed {
            // In photo mode every draw is the photo's: a fault there drops
            // out of photo mode (the game goes on) instead of failing at
            // every redraw until the player quits.
            if self.photo.is_some() {
                eprintln!("photo         draw failed: {msg}");
                self.leave_photo();
                self.menu.error(format!("Photo mode failed: {msg}"));
                self.draw_failures_in_row = 0;
                return;
            }
            // A draw that panicked (draw::run_guarded): say so once, carry
            // on, and give up cleanly if every draw fails.
            if self.draw_failures == 0 {
                eprintln!("draw failed: {msg} (the player carries on; please report it)");
                eprintln!("draw failed: {msg}");
                self.menu.error("The picture could not be drawn. The log has the details.".to_string());
            }
            self.draw_failures += 1;
            self.draw_failures_in_row += 1;
            return;
        }
        self.draw_failures_in_row = 0;
        self.game_unseen = if r.occluded { self.game_unseen.saturating_add(1) } else { 0 };
        if r.missed {
            self.stats.surface_misses += 1;
            return;
        }
        self.stats.drawn += 1;
        self.perf_overlay.presents.note(Instant::now());
        self.stats.drawing += r.draw;
        self.stats.note_acquire(r.acquire, g.refresh);
        self.filter_watch.times(&r.filter_ms);
        self.filter_watch.whole(&r.gpu);
        for &ms in &r.gpu {
            self.stats.gpu_n += 1;
            self.stats.gpu_sum += ms as f64;
            self.stats.gpu_max = self.stats.gpu_max.max(ms);
        }
        self.perf_overlay.last_draw = r.draw;
        // Results stopped arriving (timing off): the last is not shown as current.
        self.perf_overlay.gpu.note(&r.gpu, Instant::now());
        if let Some(gr) = r.game {
            if let Some(t) = gr.smooth {
                self.stats.smooth += 1;
                self.stats.smoothing += t;
            }
            // Smooth shading: what the frame was drawn as, and its cost (a
            // repeat of a frame costs nothing: the renderer keeps its
            // shading).
            if let Some((st, eff)) = gr.shading {
                self.stats.shaded += 1;
                self.stats.shading += Duration::from_secs_f32(st.ms.max(0.0) / 1000.0);
                self.stats.shading_as = Some((eff, st.lit, st.polys - st.hidden));
            }
            g.pack_stats = gr.pack;
        }
        if let (Some(log), Some(hash)) = (&mut self.frame_log, r.hash) {
            use std::io::Write;
            let line = match drawing {
                Some((frame, ahead, late)) => format!(
                    "{frame} {}{} {hash:016x}",
                    if ahead { "ahead" } else { "game" },
                    if late { "-late" } else { "" }
                ),
                None => format!("- - {hash:016x}"),
            };
            let _ = writeln!(log, "{line}");
        }
    }

    /// Smooth the frame cost (`ran` frames emulated in `emulate`, the frame
    /// copied and the overlay laid out in `overhead`, drawn in `draw`):
    /// below full speed when following the display, pace by the clock
    /// instead, running frames as fast as they can be (dropping to half the
    /// refresh rate otherwise). With the drawing on the draw thread, a
    /// frame costs the busier thread's time, not the sum.
    fn note_cost(&mut self, ran: u32, emulate: Duration, overhead: Duration, draw: Duration) {
        let Some(g) = &self.gpu else { return };
        // (The launcher draws on this thread.)
        let overlap = g.drawer.overlaps() && !self.launcher.open;
        if ran > 0 {
            // What run-ahead would add to: the game's own frames, the rest
            // of the main thread's work and the drawing, as measured with
            // or without it.
            let e = self.real_emulate.as_secs_f64() / ran as f64;
            let (o, d) = (overhead.as_secs_f64(), draw.as_secs_f64());
            let k = if self.cost_frames == 0 { 1.0 } else { 0.05 };
            self.emulate_cost += (e - self.emulate_cost) * k;
            self.overhead_cost += (o - self.overhead_cost) * k;
            self.draw_cost += (d - self.draw_cost) * k;
            self.cost_frames = self.cost_frames.saturating_add(1);
            let main = emulate + overhead;
            let busy = if overlap { main.max(draw) } else { main + draw };
            let cost = busy.as_secs_f64() / ran as f64;
            let budget = frame_budget(g.refresh, false).as_secs_f64();
            if let Some(change) = self.sync.note(cost, ran, budget) {
                let frame = self.session.as_ref().map_or(0, |s| s.machine.frames);
                println!(
                    "pacing        frame {frame}: {} ({:.2} ms a frame against {:.2})",
                    match change {
                        sync::Change::Behind => "too slow to sync, paced by the clock",
                        sync::Change::Synced => "synced to the display again",
                    },
                    self.sync.cost * 1000.0,
                    budget * 1000.0
                );
            }
            // For `next_start`: a redraw's emulation, run-ahead included.
            let k = if self.emulate_redraw == 0.0 { 1.0 } else { 0.1 };
            self.emulate_redraw += (emulate.as_secs_f64() - self.emulate_redraw) * k;
        }
        // Run-ahead the machine can't keep up with: off (until it's set
        // again), rather than the game running slow. Counted in frames
        // run, so time in the menu doesn't count.
        // (Not while `--frame-log` reads every picture back.)
        let keep = self.frame_log.is_some();
        if self.sync.behind_frames as f64 > RUN_AHEAD_GRACE * FPS && !keep {
            if let Some(s) = self.session.as_mut().filter(|s| s.run_ahead.is_some()) {
                s.run_ahead = None;
                s.run_ahead_dropped = true;
                s.machine.bus.geo.set_smooth(self.values.motion_on());
                self.sync.reset();
                self.menu.warn("Run-ahead is off: this computer can't keep up with it");
                println!("run-ahead     off: too slow to keep up");
            }
        }
    }

    /// Forget the frame costs (a new game is running).
    fn reset_cost(&mut self) {
        (self.emulate_cost, self.overhead_cost, self.draw_cost, self.cost_frames) = (0.0, 0.0, 0.0, 0);
        self.emulate_redraw = 0.0;
    }

    /// The frames of run-ahead this computer has time for, once the game
    /// has run long enough to tell (`hints::FrameCost`); None for a game
    /// other than `set`.
    fn run_ahead_room(&self, set: &str) -> Option<u32> {
        let (g, s) = (self.gpu.as_ref()?, self.session.as_ref()?);
        if s.game.id != set || self.cost_frames < COST_FRAMES {
            return None;
        }
        let cost = hints::FrameCost {
            emulate: self.emulate_cost,
            overhead: self.overhead_cost,
            draw: self.draw_cost,
            budget: frame_budget(g.refresh, false).as_secs_f64(),
            // The launcher draws its preview on the main thread.
            overlap: g.drawer.overlaps() && !self.launcher.open,
        };
        Some(cost.run_ahead_room())
    }

    /// With the draw thread still drawing the frame before: when to start
    /// this redraw anyway (None: now). The next frame's emulation starts
    /// once that draw is done, as it would after it on one thread, or, if
    /// that leaves too little of the refresh for it, when waiting longer
    /// would miss the next one (its emulation, at the time the last ones
    /// took, and a margin, before a refresh after the draw started, which
    /// is after the surface gave it a texture, past any wait for vsync):
    /// then they overlap. The event loop runs in between, so the controls
    /// read are as fresh as without the draw thread; the draw thread wakes
    /// it when it starts drawing and when it's done.
    fn next_start(&mut self) -> Option<Instant> {
        let g = self.gpu.as_mut()?;
        g.drawer.busy_since()?;
        if g.drawer.done() {
            return None;
        }
        let Some(since) = g.drawer.drawing_since() else {
            // Still waiting for the surface: it wakes the loop.
            return Some(Instant::now() + Duration::from_secs(1));
        };
        // A refresh (one game frame or none at 120 Hz), or a game frame.
        let budget = g.refresh.filter(|_| !self.vrr_active()).map_or(1.0 / FPS, |hz| 1.0 / hz);
        let e = self.emulate_redraw;
        let margin = 0.001 + 0.1 * e;
        let at = since + Duration::from_secs_f64((budget - e - margin).max(0.0));
        (Instant::now() < at).then_some(at)
    }

    /// `--fast`: the frames due and `--photo`'s sessions, nothing drawn.
    fn fast_frame(&mut self) {
        self.poll_pads();
        if self.launcher.open {
            return;
        }
        let before = self.session.as_ref().map(|s| s.machine.frames);
        self.run_due();
        self.shot_frame(before);
        self.photo_script();
        self.status();
    }

    /// `--shot-frames`: a shot of the frame just run, if one was.
    fn shot_frame(&mut self, before: Option<u64>) {
        let Some((dir, from)) = self.opts.shot_frames.clone() else { return };
        let Some(n) = self.session.as_ref().filter(|s| !s.preview).map(|s| s.machine.frames) else { return };
        if before == Some(n) || n < from {
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("--shot-frames: {}: {e}", dir.display());
            self.opts.shot_frames = None;
            return;
        }
        let path = dir.join(format!("{n:06}.png"));
        if let Err(e) = self.shot(&path) {
            eprintln!("--shot-frames: {e}");
            self.opts.shot_frames = None;
        }
    }

    /// One redraw: run the game, draw it and the menu, report status.
    fn frame(&mut self, el: &ActiveEventLoop) {
        watch::run!(watch::MAIN, "frame");
        watch::test_hang(&watch::MAIN);
        // Also while the game isn't reading them (the menu's open, or the
        // launcher), and before it runs (the pad may open the menu).
        self.poll_pads();
        if self.launcher.open {
            self.perf_overlay.skipped();
            return self.launcher_frame(el);
        }
        // (A game has the window: the launcher's kept backdrop goes.)
        if let Some(g) = &mut self.gpu {
            g.drawer.core().backdrop.release();
        }
        if let Some(gap) = test_redraw_gap() {
            static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
            let mut last = LAST.lock().unwrap();
            let now = Instant::now();
            match *last {
                Some(t) if now < t + gap => {
                    self.waiting = Some(t + gap);
                    return;
                }
                _ => *last = Some(now),
            }
        }
        self.waiting = self.next_start();
        if self.waiting.is_some() {
            perf::spans::mark(perf::spans::Kind::Defer);
            return;
        }
        if let Some(d) = test_block() {
            std::thread::sleep(d);
        }
        // Variable refresh: no redraw (so no present) before the next game frame is due.
        self.waiting = self.vrr_wait(Instant::now());
        if self.waiting.is_some() {
            perf::spans::mark(perf::spans::Kind::FrameWait);
            return;
        }
        // Hidden, with no display to wait for: a redraw a game frame.
        self.waiting = self.unseen_wait(Instant::now());
        if self.waiting.is_some() {
            perf::spans::mark(perf::spans::Kind::FrameWait);
            return;
        }
        // The redraw before took no overlay sample (the launcher, photo mode,
        // the menu, an early return): the time since isn't the game's.
        self.perf_overlay.redraw_begins();
        let t0 = Instant::now();
        let (ran, emulate_time) = self.run_due();
        self.tell_picture();
        if self.launcher.open {
            // No surround job reads the picture here: leaving a game gives the copy up.
            self.copy_hold = 0;
            self.sync_surface_copy();
            return;
        }
        if let Some(l) = self.session.as_mut().and_then(|s| s.jit_list.as_mut()) {
            l.now_and_then();
        }
        if let Some(s) = &mut self.session {
            s.poll_run_ahead();
        }
        // `--photo`: a scripted photo session once its frame is reached.
        self.photo_script();
        if self.photo.is_some() {
            self.show_pointer(el);
            return self.photo_frame();
        }
        self.overlay_sample(ran, emulate_time);
        let overlay_facts = self.overlay_facts();
        let slots = if self.menu.open { self.slot_infos() } else { Vec::new() };
        let crosshairs = if self.menu.visible() { Vec::new() } else { self.stick_crosshairs() };
        let sights = self.values.sights;
        // With the gun border on, they stay inside the picture.
        let bordered = self.gun_border().is_some();
        if self.refresh_frame() {
            self.refit();
        }
        self.sync_surface_copy();
        let pic_rect = self.gpu.as_ref().map(|g| {
            (g.config.width, g.config.height, [g.origin.0, g.origin.1, g.view.width as u32, g.view.height as u32])
        });
        let surround_job = pic_rect.and_then(|(w, h, pic)| self.surround_job(w, h, pic, false));
        let border = self.gpu.as_ref().and_then(|g| self.border_round(&g.view, g.origin, g.config.height));
        // A job that reads the picture keeps the surface copyable for a while (about 2 s).
        let wants = pic_rect.zip(surround_job.as_ref()).is_some_and(|((w, h, ..), j)| j.wants_copy([w, h]));
        self.copy_hold = if wants { 120 } else { self.copy_hold.saturating_sub(1) };
        if wants {
            self.sync_surface_copy();
        }
        // (The too-slow rule needs the whole picture's time too.)
        let time_gpu = self.want_gpu_time() || self.drawn_filter != gpu::Filter::Off;
        let vrr_now = self.vrr_on();
        let Some(g) = &mut self.gpu else { return };
        // The layout all of this redraw is for: a setting changed in the menu
        // below lays the picture out again, for the next redraw.
        let laid = (g.view, g.origin);
        // The frame before, if it is still being drawn: its core (and the
        // copy of its frame) is needed for this one.
        let t_wait = Instant::now();
        g.drawer.finish();
        self.stats.waiting += t_wait.elapsed();
        self.take_report();
        let t_capture = Instant::now();
        let game = self.capture_game(t0);
        let mut actions = Vec::new();
        let fade = self.game_fade.map(|t| fade_left(t.elapsed(), GAME_FADE)).filter(|f| *f > 0.0);
        if fade.is_none() {
            self.game_fade = None;
        }
        let mut overlay = None;
        let mut cue = None;
        let mut compare = None;
        // Where the settings' picture of the game is drawn, and whether it is
        // the style's close-up.
        let mut live_at = None;
        let close_view = self.closeup_view();
        let linked = self.session.as_ref().is_some_and(|s| s.link.is_some());
        let netted = self.session.as_ref().is_some_and(|s| s.net.is_some());
        if self.menu.visible()
            || self.lost.is_up()
            || self.session.is_none()
            || self.splash.active()
            || !crosshairs.is_empty()
            || fade.is_some()
            || self.starting.is_some()
            || linked
            || netted
            || overlay_facts.is_some()
        {
            let rumble = self.rumble_view(self.session.as_ref().map(|s| s.game));
            let pack_text = self.pack_text();
            let pad_live = self.pad_live();
            let materials_text = self.materials_text();
            let look_now = self.look_current();
            let (fw, fh) = self.gpu.as_ref().map_or((0, 0), |g| (g.config.width, g.config.height));
            let facts = self.bezel_facts(fw, fh);
            let no_surface_copy = self.gpu.as_ref().is_some_and(|g| !g.copy_src_offered);
            let room = self.session.as_ref().and_then(|s| self.run_ahead_room(s.game.id));
            // Only the menu shows these, and working them out reads every
            // layer of the settings again: not for a strip or a crosshair.
            let of_menu = self.session.as_ref().map(|s| s.game.id).filter(|_| self.menu.open);
            let keeps = match of_menu {
                Some(id) => menu::Keeps { all_games: self.settings.all_games_preset(id) },
                None => menu::Keeps::default(),
            };
            let playing = self.session.as_ref().map(|s| s.game);
            let seating = self.seating();
            let screen_seating = self.players_seating();
            match self.session.as_ref().filter(|s| !s.preview) {
                Some(s) if self.menu.open && !self.menu.system => {
                    if !self.menu.pages.cabinet.looked(s.game.id) {
                        // (What the game has saved since it started: a first
                        // run's record is not on disk yet.)
                        if s.script.is_none() && self.live.is_none() && romset::opsettings::table(s.game.id).is_some() {
                            s.save_eeprom();
                        }
                        let entry = romset::catalogue::Entry::model2(s.game);
                        self.menu.pages.cabinet.open(&settings::data_dir(), &entry);
                    }
                }
                _ if !self.menu.open => self.menu.pages.cabinet.close(),
                _ => {}
            }
            self.menu.pages.opened_from = None;
            self.menu.pages.sheet_art = match (&self.gpu, playing.filter(|_| self.menu.open && !self.menu.system)) {
                (Some(gpu), Some(g)) => {
                    Some(self.launcher.game_poster(&gpu.overlay.ctx, romset::catalogue::Entry::model2(g)))
                }
                _ => None,
            };
            // (Settings, opened from the pause menu, are the system's.)
            let system_mode = self.menu.system;
            let inherit = of_menu.filter(|_| !system_mode).map(|id| self.inherit_for(id));
            let system_view = (system_mode && self.menu.open).then(|| self.system_view());
            let system_values = system_mode.then(|| self.settings.system_for(""));
            self.menu.pages.own_style = system_values.as_ref().is_some_and(|v| v.preset != self.values.preset);
            self.offer_kinds();
            if self.menu.on_pages() {
                let set = self.session.as_ref().filter(|_| !system_mode).map(|s| s.game.id);
                self.menu.pages.refresh(&mut self.settings, set);
            }
            let cheats = self.session.as_ref().map(|s| s.cheat_rows()).unwrap_or_default();
            let who_plays = players::words(self.who.count_in(&seating.ctx()));
            let players_set = self.who.is_set(&seating.ctx());
            let g = self.gpu.as_mut().unwrap();
            let picture = self
                .session
                .as_ref()
                .filter(|s| !s.preview)
                .map(|_| [g.origin.0 as f32, g.origin.1 as f32, g.view.width as f32, g.view.height as f32]);
            let view = menu::View {
                playing: self.session.as_ref().map(|s| s.game.title),
                saves: &slots,
                game: self.session.as_ref().map(|s| s.game),
                set: None,
                offers: self.menu.offers,
                picture,
                keeps,
                bezel_files: &facts.files,
                frame_name: facts.frame_name.as_deref(),
                frame_loading: facts.frame_loading,
                light_hint: facts.light_hint,
                no_surface_copy,
                has_frame: facts.has_frame,
                fill_hint: facts.fill_hint,
                has_wings: facts.has_wings,
                shape: facts.shape,
                inherit: inherit.as_ref(),
                system: system_view.as_ref(),
                players: &who_plays,
                players_set,
                menu_sounds: self.settings.menu_sounds,
                run_ahead_dropped: self.session.as_ref().is_some_and(|s| s.run_ahead_dropped),
                run_ahead_room: room,
                max_anisotropy: self.max_anisotropy,
                temporal_supported: self.temporal_supported,
                pack: pack_text.as_deref(),
                materials: materials_text.as_deref(),
                look: look_now.as_deref(),
                pad: pad_live,
                link: self.session.as_ref().and_then(|s| s.link.as_ref()).map(|l| l.n()),
                running: self.session.as_ref().is_some_and(|s| s.net.is_some() && !s.preview),
                cheats: &cheats,
                rumble,
            };
            let link_ui = link_ui(self.session.as_ref(), &self.who, &seating, g.link.as_ref());
            for t in self.session.as_mut().and_then(|s| s.net.as_mut()).map(|n| n.take_toasts()).unwrap_or_default() {
                self.menu.warn(t);
            }
            let net_panel =
                self.session.as_ref().filter(|s| !s.preview).and_then(|s| s.net.as_ref()).and_then(|n| n.panel.clone());
            let operator_bar = self.operator.clone().filter(|_| !self.menu.open);
            let operator_picture = view.picture;
            let pad = std::mem::take(&mut self.navs);
            let pad_cue = menu_cue_of(&presses(&pad));
            let mut key_cue = None;
            // LT and RT down: the tuning dock tells a tap from a hold.
            let gamepad = self.gilrs.as_ref().and_then(|g| self.pad.map(|id| g.gamepad(id)));
            self.menu.pages.triggers = self.triggers.held(gamepad);
            // The start's cover: gone at once for the menu or the test mode.
            if self.menu.visible() || self.operator.is_some() {
                self.starting = None;
            }
            let reduced = self.settings.motion.reduced(kit::motion::system_reduced);
            let secs = self.started.elapsed().as_secs_f64();
            let frames = self.session.as_ref().map_or(0, |s| s.machine.frames);
            let ppp = g.window.scale_factor() as f32;
            let window = egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(g.config.width as f32, g.config.height as f32) / ppp,
            );
            let picture_at = game_rect(g.origin, g.view, ppp);
            let on = (secs, frames, reduced);
            let cover = start_cover(g, &mut self.starting, &self.horizon, self.settings.horizon, on, picture_at);
            // Print's menu pages and pause menu stand on the quiet ground.
            let scene = ((self.menu.open || self.players.is_some()) && look::variants().floor_dots).then(|| {
                let playing = self.session.as_ref().filter(|s| !s.preview).map(|s| s.game.kind);
                let kind = playing.or_else(|| self.launcher.selected().map(|g| g.kind));
                let params = backdrop::Params {
                    size: [g.config.width as f32, g.config.height as f32],
                    horizon: 0.661,
                    scale: ppp * launcher::layout(window).u,
                    phase: self.horizon.phase,
                    drift: self.horizon.drift,
                    offset: self.horizon.offset,
                    level: f32::from(u8::from(self.settings.horizon != horizon::Setting::Off)),
                    ink: Some(backdrop::Ink {
                        colours: if self.launcher.open {
                            self.horizon.roles
                        } else {
                            horizon::roles(&look::pal(), kind, true)
                        },
                        shift: 0.0,
                    }),
                    ..Default::default()
                };
                scene_ground(g, &params)
            });
            if scene.is_none() {
                if let Some((t, _)) = g.scene.take() {
                    g.drawer.core().egui.free_texture(&t.id);
                }
            }
            look::set_scene(scene);
            let (menu, joy, splash) = (&mut self.menu, &mut self.joy, &mut self.splash);
            let stacked = link::stacked((g.config.width, g.config.height), self.values.link_layout);
            let (players, held, theirs) = (&mut self.players, &mut self.who, self.players_bindings.as_ref());
            let mut players_out = None;
            let lost = &mut self.lost.up;
            let mut lost_out = None;
            let mut values = match &system_values {
                Some(system) => system_shown(&mut self.settings, &menu.pages, system),
                None => self.values.clone(),
            };
            let mut fullscreen = self.settings.fullscreen;
            let mut overlay_pref = self.perf_overlay.set;
            let mut vrr_pref = vrr_now;
            let (overlay_now, overlay_data) = (self.perf_overlay.set, &self.perf_overlay.data);
            let no_game = self.session.is_none();
            let alone =
                game.as_ref().is_some_and(|j| j.link.is_none()) && self.session.as_ref().is_some_and(|s| !s.preview);
            let mut bindings = self.session.as_mut().filter(|_| !system_mode).map(|s| &mut s.bindings);
            let scale = g.window.scale_factor() as f32;
            let size = [g.config.width, g.config.height];
            menu.pages.has_game = menu.on_pages() && alone;
            let (gview, gorigin) = (g.view, g.origin);
            let close = menu.pages.closeup();
            let (lsize, lview, lorigin) = if close { (CLOSEUP, close_view, (0, 0)) } else { (size, gview, gorigin) };
            live_at = Some((lview, lorigin, close));
            // (The close-up is pixels of the picture alone.)
            let around = border.filter(|_| !close);
            menu.pages.live = live_picture(g, menu.pages.wants_picture().then_some(lsize), &lview, lorigin, around);
            let paint;
            (paint, actions) = run_overlay(g, no_game, size, None, |ctx| {
                let inside = bordered.then(|| {
                    let at = egui::pos2(gorigin.0 as f32, gorigin.1 as f32) / scale;
                    egui::Rect::from_min_size(at, egui::vec2(gview.width as f32, gview.height as f32) / scale)
                });
                for &((x, y), player) in &crosshairs {
                    draw_crosshair(ctx, &sights, egui::pos2(x / scale, y / scale), player, inside);
                }
                if let Some(tags) = &link_ui {
                    tags.paint(ctx, scale);
                }
                if let Some(panel) = &net_panel {
                    overlay::paint_badge(ctx, overlay_now.drawn(overlay_facts.is_some()), panel);
                }
                if let Some(facts) = &overlay_facts {
                    overlay::paint(ctx, overlay_now, overlay_data, facts);
                }
                if let Some(mode) = &operator_bar {
                    operator::paint(ctx, mode, operator_picture);
                }
                // The Players screen over the menu takes the input first.
                let pad = if let Some(screen) = players.as_mut() {
                    let navs = launcher::Nav::view_as_back(&presses(&pad));
                    players_out = screen.ui(
                        ctx,
                        &navs,
                        held,
                        &launcher::PlayersView { bindings: theirs, stacked, ctx: screen_seating.ctx() },
                    );
                    Vec::new()
                } else {
                    pad.clone()
                };
                let prefs = menu::Prefs {
                    fullscreen: &mut fullscreen,
                    overlay: Some(&mut overlay_pref),
                    vrr: Some(&mut vrr_pref),
                };
                if let Some(c) = &cover {
                    paint_start_cover(ctx, c);
                }
                key_cue = typed_cue(ctx);
                let actions = menu_frame(menu, joy, ctx, &mut values, prefs, &view, bindings.as_deref_mut(), &pad);
                if let Some(lost) = lost.as_mut().filter(|_| !menu.open) {
                    lost_out = lost.frame(held, ctx, &presses(&pad), &screen_seating.ctx(), Instant::now());
                }
                if let Some(f) = fade {
                    let painter =
                        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("game fade")));
                    painter.rect_filled(ctx.content_rect(), 0.0, egui::Color32::from_black_alpha((f * 255.0) as u8));
                    ctx.request_repaint();
                }
                // Over the game or the menu, fading to show it.
                splash.ui(ctx);
                actions
            });
            overlay = Some(paint);
            cue = pad_cue.or(key_cue);
            if let Some(launcher::PlayersOutcome::Buttons(tab)) = players_out {
                self.open_buttons(tab);
            } else if let Some(out) = &players_out {
                // Back returns to the row that opened the page, the game still
                // paused; its button goes on to the game.
                if matches!(out, launcher::PlayersOutcome::Go(launcher::PlayersGoes::Resume)) {
                    actions.push(menu::Action::Resume);
                }
                self.players = None;
                self.who.save();
            }
            if let Some(answer) = lost_out {
                self.lost_answer(answer);
            }
            compare = self.menu.wipe_rect().map(|rect| draw::Compare {
                before: GameSettings::default().quality(self.temporal_supported),
                rect,
                size: (size[0], size[1]),
            });
            self.set_prefs(fullscreen);
            self.set_overlay(overlay_pref);
            self.set_vrr(vrr_pref);
            if let Some(set) = self.session.as_ref().map(|s| s.game.id) {
                match &system_values {
                    Some(before) => {
                        self.keep_system_values(values, before);
                        self.use_values(set);
                    }
                    None => self.keep_values(set, values),
                }
            }
        }
        self.menu_cue(cue);
        self.show_pointer(el);
        let overhead = t_capture.elapsed();
        self.stats.capturing += overhead;
        // Draw it: on the draw thread, while the next redraw emulates, or
        // here and now.
        let vrr = self.vrr_active();
        let warm =
            ran > 0 && self.photo.is_none() && !self.menu_paused() && self.session.as_ref().is_some_and(|s| !s.preview);
        let g = self.gpu.as_mut().unwrap();
        let mut game = game;
        let shows = self.menu.on_pages() && self.menu.pages.shows_picture();
        if !self.menu.on_pages() && g.live.is_some() {
            let (view, origin) = (g.view, g.origin);
            live_picture(g, None, &view, origin, None);
        }
        if let Some(gj) = game.as_mut().filter(|g| g.link.is_none()) {
            gj.compare = compare;
            if let (true, Some(t), Some((view, origin, close))) = (shows, &g.live, live_at) {
                gj.live = Some(draw::Live { texture: t.view.clone(), view, origin });
                if close {
                    closeup(gj, &self.values, self.temporal_supported);
                }
            }
        }
        if (g.origin, g.view.width, g.view.height) != (laid.1, laid.0.width, laid.0.height) {
            g.window.request_redraw();
        }
        let job = draw::Job {
            game,
            photo: None,
            view: laid.0,
            origin: laid.1,
            config: g.config.clone(),
            overlay,
            surround: surround_job,
            border,
            hash: self.frame_log.is_some(),
            time_gpu,
            warm,
        };
        g.drawer.submit(job);
        // `--perf-log`: a gap line if this redraw came late (by the
        // display's refresh, or the game's frame if that isn't known).
        let (refresh, inline) = (Duration::from_secs_f64(1.0 / g.refresh.unwrap_or(FPS)), !g.drawer.overlaps());
        let (menu_up, operator_up, fading) =
            (self.menu.visible(), self.operator.is_some(), self.game_fade.is_some() || self.splash.active());
        if let Some(s) = &mut self.session {
            if let Some(p) = &mut s.perf {
                let mut ctx = Vec::new();
                if s.preview {
                    ctx.push("a launcher preview");
                }
                if menu_up {
                    ctx.push("the menu is up");
                }
                if operator_up {
                    ctx.push("the operator bar is up");
                }
                if fading {
                    ctx.push("the game is fading in");
                }
                if s.machine.frames < 400 {
                    ctx.push("just started");
                }
                if s.run_ahead.is_some() {
                    ctx.push("run-ahead on");
                }
                if ctx.is_empty() {
                    ctx.push("playing");
                }
                p.submitted(&s.machine, refresh, Duration::from_secs_f64(1.0 / FPS), vrr, inline, &ctx.join(", "));
            }
        }
        // A screen filter too slow for this GPU is turned off for the run.
        let running = self.session.as_ref().is_some_and(|s| !s.preview && s.machine.frames >= 400)
            && !(menu_up || operator_up || fading);
        let frame = Duration::from_secs_f64(1.0 / FPS);
        let late_after = perf::gap_limit(refresh, frame, vrr);
        if let Some(slow) = self.filter_watch.drawn(running, self.drawn_filter, refresh, late_after, Instant::now()) {
            let said = slow.said();
            eprintln!("screen filter {said}");
            self.menu.pages.turn_off_slow(slow);
            self.menu.warn(said);
        }
        if !g.drawer.overlaps() {
            self.take_report();
        }
        self.note_cost(ran, emulate_time, overhead, self.perf_overlay.last_draw);
        let acted = !actions.is_empty() || fade.is_some();
        for action in actions {
            match action {
                menu::Action::Resume => self.set_menu(false),
                menu::Action::Save(n) => self.save_slot(n),
                // (A load that failed leaves the menu up, its reason over it.)
                menu::Action::Load(n) => {
                    if self.load_slot(n) {
                        self.set_menu(false);
                    }
                }
                menu::Action::Games => self.open_launcher(),
                menu::Action::Reset => self.reset_game(),
                menu::Action::Operator => {
                    let pad_used = self.menu.pad_used;
                    match self.operator_allowed() {
                        Ok(()) => self.start_operator(pad_used),
                        Err(why) => self.menu.warn(format!("Operator menu: {why}")),
                    }
                }
                menu::Action::Factory => self.factory_settings(),
                menu::Action::Cabinet(id, n) => self.cabinet_setting(id, n),
                menu::Action::Photo => {
                    // (Its hints name what opened it.)
                    let pad = self.menu.pad_used;
                    self.set_menu(false);
                    if let Err(e) = self.enter_photo() {
                        self.menu.error(format!("Photo mode: {e}"));
                    }
                    if let Some(m) = &mut self.photo {
                        (m.pad_used, m.from_menu) = (pad, true);
                    }
                }
                menu::Action::Bindings => {
                    if let Some(s) = &mut self.session {
                        // (What Settings set for its kind of cabinet is under
                        // its own lines from now.)
                        let profile = self.joy.profile(s.game.cabinet);
                        s.bindings.set_profile(profile, romset::bindings::RESERVED_KEYS);
                        self.joy.save_game(s.game, &s.bindings);
                    }
                }
                menu::Action::Players => self.open_players_in_game(),
                menu::Action::Cheat(i) => {
                    let changed = self.session.as_mut().and_then(|s| {
                        let on = s.toggle_cheat(i)?;
                        Some(format!("cheat {}={}", s.cheat_defs.get(i)?.name, if on { "on" } else { "off" }))
                    });
                    if let Some(e) = changed {
                        self.rec_event(e);
                    }
                }
                menu::Action::Quit => self.quit(el),
                // The folders and the place before are the launcher's.
                menu::Action::ChooseFolder(..) | menu::Action::PreviousPlace | menu::Action::ShowExperimental(_) => {}
                a @ (menu::Action::Look(_)
                | menu::Action::Horizon(_)
                | menu::Action::Motion(_)
                | menu::Action::Startup(_)
                | menu::Action::MenuSounds(_)) => {
                    system_choice(&mut self.settings, &a, self.gpu.as_ref().map(|g| &g.overlay.ctx));
                    self.launcher.set_look(self.settings.look);
                }
                menu::Action::TestRumble(gain) => self.ff_test_start(gain),
            }
        }
        self.menu_idle(acted);
        self.note_idle();
        self.status();
    }

    /// `--perf-log`: tell it the event loop now waits on purpose (the
    /// menu's heartbeat), so the wait isn't counted as a redraw gap.
    fn note_idle(&mut self) {
        let until = self.idle_wake.and(self.idle_redraw_at);
        if let Some(p) = self.session.as_mut().and_then(|s| s.perf.as_mut()) {
            p.idling(until);
        }
    }

    /// The menu's Start the game over: the board powered off and on in place,
    /// keeping what the cabinet keeps (`power::power_cycle`, as a Model 3
    /// set's). Link play starts the game again from power-on as a new
    /// session (its machines, their files and the hub with it), keeping
    /// the EEPROMs but not the resume state.
    fn reset_game(&mut self) {
        if self.session.as_ref().is_some_and(|s| s.net.is_some()) {
            return self.menu.error(saves::NET_RESET.to_string());
        }
        let Some(s) = self.session.as_ref().filter(|s| !s.preview) else { return };
        if s.link.is_none() {
            self.rec_event("reset".to_string());
            self.set_menu(false);
            return self.power_cycle();
        }
        s.save_eeprom();
        let set = s.game.id.to_string();
        let players = s.link.as_ref().map_or(0, |l| l.n());
        self.rec_event("reset".to_string());
        self.session = None;
        self.write_cabinet();
        self.set_menu(false);
        self.start_game_n(&set, library::Start::New, players);
        self.menu.notify(saves::GAME_RESET);
    }

    /// Factory settings (the menu's More page): delete the game's settings
    /// and resume state (`factory::restore`), and, with the game running,
    /// start it again from power-on. The files go first and the session is
    /// dropped without saving, so nothing writes the old EEPROM or kept
    /// settings back; the new session starts from the ROM's own defaults.
    fn factory_settings(&mut self) {
        if self.session.as_ref().is_some_and(|s| s.net.is_some()) {
            return self.menu.error(saves::NET_FACTORY.to_string());
        }
        let playing = self.session.as_ref().filter(|s| !s.preview && !self.launcher.open);
        let set = match playing {
            Some(s) => s.game.id.to_string(),
            // (A Model 3 set's too: `factory::restore` knows its files.)
            None => match self.launcher.selected() {
                Some(e) => e.id.to_string(),
                None => return,
            },
        };
        let players = playing.map_or(0, |s| s.link.as_ref().map_or(0, |l| l.n()));
        let was_playing = playing.is_some();
        match factory::restore(&settings::data_dir(), &set) {
            Ok(gone) => {
                for f in &gone {
                    println!("factory       {set}: deleted {}", f.display());
                }
            }
            Err(e) => return self.menu.error(format!("Factory settings: {e}")),
        }
        self.playtime.forget(&set);
        self.menu.pages.cabinet.forget();
        if !was_playing {
            self.launcher.read_places(saves::dir);
            self.menu.notify(saves::FACTORY_RESTORED);
            return;
        }
        // (Dropped, not left: leaving a game writes its EEPROM, its settings and a resume state.)
        self.rec_event("reset".to_string());
        self.session = None;
        self.set_menu(false);
        self.start_game_n(&set, library::Start::New, players);
        self.menu.notify(saves::FACTORY_RESTORED);
    }

    /// The play-time records' clock: it runs while the player's own game
    /// does (`ran` frames of it in this redraw), not the launcher's preview,
    /// a script, a replay, or a game that is paused.
    fn count_play(&mut self, now: Instant, ran: u32) {
        let own = self.session.as_ref().filter(|s| !s.preview && s.script.is_none());
        match own.filter(|_| self.live.is_none() && !self.launcher.open) {
            Some(s) if ran > 0 => self.playtime.ran(s.game.id, now),
            // (A redraw between two of the game's frames is not a pause.)
            Some(_) if !self.menu_paused() && self.photo.is_none() => {}
            _ => self.playtime.stop(),
        }
    }

    /// The player-wide settings, as the launcher or menu left them.
    fn set_prefs(&mut self, fullscreen: bool) {
        if fullscreen == self.settings.fullscreen {
            return;
        }
        self.rec_event(format!("fullscreen {}", if fullscreen { "on" } else { "off" }));
        if let Some(g) = &self.gpu {
            set_fullscreen(&g.window, fullscreen, &mut self.was_windowed);
        }
        self.settings.fullscreen = fullscreen;
        self.settings.save();
    }

    /// The launcher's preview: drop it when the selection has moved (after
    /// fading it out), start getting the selected game's ready once it has
    /// been selected for `launcher::SETTLE`, and start it when it is.
    fn manage_preview(&mut self, now: Instant) {
        // Either board's set: the same rules (`preview`). The first look
        // shows its own game.
        let selected = match &self.walk {
            Some(walk) => walk.game.map(romset::catalogue::Entry::model2),
            None => self.launcher.selected().filter(|_| self.launcher.wants_preview() || self.wants_sample()),
        };
        let wanted = selected.map(|g| g.id.to_string());
        if wanted != self.preview.wanted {
            self.preview.wanted = wanted.clone();
            self.previews.select(wanted.as_deref());
        }
        // A Model 3 preview whose board model stopped can't be previewed.
        if let Some((set, why)) = self.m3_preview.as_ref().and_then(|m| Some((m.set().to_string(), m.stopped()?))) {
            eprintln!("preview       {set}: {why}");
            self.preview.failed.insert(&set, why, &self.settings.rom);
            self.close_m3_preview();
        }
        let showing = self.previewing().map(str::to_string);
        if showing.is_some() && showing != wanted {
            let since = *self.preview.leaving.get_or_insert(now);
            if now - since >= FADE_OUT {
                self.session = None;
                self.close_m3_preview();
                self.preview.leaving = None;
            }
        } else {
            self.preview.leaving = None;
        }
        let settled = self.walk.is_some() || now - self.launcher.selected_at >= launcher::SETTLE;
        if let Some(entry) = selected.filter(|g| settled && !self.preview.failed.still(g.id, &self.settings.rom)) {
            if self.previewing().is_none() && !self.previews.pending(entry.id) {
                let setup =
                    preview::Setup { geo: self.values.geo_mode(), interp: self.opts.interp, sound: self.opts.sound };
                let job = match entry.game {
                    Some(game) => preview::Job::Model2(game),
                    None => preview::Job::Model3(Box::new(self.m3_preview_args(&entry))),
                };
                self.previews.request(&entry, job, &self.settings.rom, setup);
            }
        }
        for ev in self.previews.poll() {
            match ev {
                preview::Event::Ready(r) => {
                    // (A machine set up for the other geometrizer is dropped.)
                    let geo = match &r.built {
                        preview::Built::Model2 { geo, .. } => *geo == self.values.geo_mode(),
                        preview::Built::Model3(_) => true,
                    };
                    if self.previewing().is_none() && wanted.as_deref() == Some(r.set) && geo {
                        self.start_preview(*r);
                    }
                }
                preview::Event::Made(set, took) => {
                    println!("preview       {set}: made the attract state in {:.0} ms", took.as_secs_f64() * 1000.0);
                }
                preview::Event::Failed(set, e) => {
                    eprintln!("preview       {set}: {e}");
                    self.preview.failed.insert(&set, e, &self.settings.rom);
                }
            }
        }
        // A Model 3 preview's board model holds while the launcher rests or
        // its menu is over it, as a Model 2 preview's machine does (`emulate`).
        // (Beside Settings it runs on to the frame it is held at,
        // `prepare_sample`, as a Model 2 preview runs beside it.)
        let presented = self.session.as_ref().is_some_and(|s| s.presented)
            || self.m3_preview.as_ref().is_some_and(|m| m.presented || m.sample);
        let hold = self.launcher_rested || (self.menu.open && !presented);
        if let Some(m) = &self.m3_preview {
            m.preview_pause(hold);
        }
        // The sound fades in once the preview shows.
        if let Some(shown) = self.preview.shown.filter(|_| self.previewing().is_some()) {
            let leaving = self.preview.leaving.map(|t| fade_left(now - t, FADE_OUT));
            // Resting: silent; woken: fading in again.
            let since = self.preview.woke.map_or(shown, |w| w.max(shown));
            let f = ((now - since).as_secs_f32() / SOUND_FADE.as_secs_f32()).min(1.0) * leaving.unwrap_or(1.0);
            // (Settings' picture is silent, `wants_sample`: either board's.)
            let sample =
                self.session.as_ref().is_some_and(|s| s.sample) || self.m3_preview.as_ref().is_some_and(|m| m.sample);
            let f = if self.launcher_rested || sample { 0.0 } else { f };
            if f < 1.0 || leaving.is_some() || self.redraws.is_multiple_of(30) {
                let db = PREVIEW_DB + fade_db(f);
                let (sfx, music) = (self.values.sfx_db + db, self.values.music_db + db);
                if let Some(snd) = self.session.as_ref().and_then(|s| s.sound.as_ref()) {
                    snd.set_mix(sfx, music);
                }
                if let Some(m) = &self.m3_preview {
                    m.preview_mix(sfx, music);
                }
            }
        }
    }

    /// How a Model 3 set's preview session is set up: the player's options
    /// as a start from the launcher has them (`args::model3`, none of the
    /// command line's own for a set it names), with no kept file, EEPROM or
    /// state of the player's (its cabinet is a new one, `m3::preview`), no
    /// photo history, run-ahead or overlay, as a Model 2 preview has none.
    fn m3_preview_args(&self, entry: &romset::catalogue::Entry) -> m3::Args {
        let data = settings::data_dir();
        let launch = args::Launch {
            names: m3::launch::names(entry),
            kept: None,
            home: Some(m3::launch::home_dir(&data, entry)),
            load: None,
            from_launcher: true,
            cli_set: false,
        };
        let mut a = args::model3(&self.opts, &self.settings, launch);
        a.preview = true;
        a.sound = self.opts.sound;
        a.photo_history = 0.0;
        a.overlay = Some(overlay::Mode::Off);
        a.fast = false;
        a
    }

    /// The launcher's preview's opacity now (fading in from its first
    /// picture, unless a window opening onto it does that, and out as the
    /// selection moves), and its light (`glow`), for either board's preview.
    fn preview_fade(&mut self, set: &str, now: Instant) -> (f32, Option<egui::TextureId>) {
        let shown = *self.preview.shown.get_or_insert(now);
        // (A window that opens onto the picture does the fading in.)
        let windowed = self.launcher.window_art().is_some();
        let fade_in = ((now - shown).as_secs_f32() / launcher::FADE_IN.as_secs_f32()).min(1.0);
        let fade_in = if windowed { 1.0 } else { fade_in };
        let fade_out = self.preview.leaving.map_or(1.0, |t| fade_left(now - t, FADE_OUT));
        let light = self.gpu.as_ref().and_then(|g| g.glow.as_ref()).and_then(|g| g.of(set));
        ((fade_in * fade_out).clamp(0.0, 1.0), light)
    }

    /// A Model 3 set's preview drawn into the launcher's preview texture,
    /// as `draw_launcher_at` draws a Model 2 game's: when a new picture has
    /// come (or the texture is new), lit from a small copy of it, faded in
    /// and out; `presented`, as the screen would show it with the set's
    /// settings (beside them). Nothing until its first picture: the
    /// preview window waits for it, as for a Model 2 game's.
    fn draw_m3_preview(&mut self, size: [u32; 2], presented: bool, now: Instant) -> Option<launcher::PreviewView> {
        let set = romset::catalogue::model3(self.m3_preview.as_ref()?.set())?.id;
        let values = presented.then(|| self.values.clone());
        let how = values.as_ref().map_or(m3::preview::PreviewAs::Plain, m3::preview::PreviewAs::Presented);
        // (Under Settings nothing of it is seen: its pictures are Settings'
        // own, `draw_m3_sample`, as a Model 2 preview's are.)
        let sample = self.m3_preview.as_ref().is_some_and(|m| m.sample);
        let again = self.preview.drawn_size != Some(size);
        let g = self.gpu.as_mut()?;
        let (pview, id) = preview_target(g, size);
        let texture = g.preview.as_ref()?.texture.clone();
        let m = self.m3_preview.as_mut()?;
        let drew = !sample && m.preview_draw(&texture, (size[0], size[1]), how, again);
        let place = m.preview_place((size[0], size[1]))?;
        if drew {
            self.preview.drawn_size = Some(size);
            // Its light, from a small copy of what was just drawn.
            if !presented && self.launcher.lights_the_picture() {
                let g = self.gpu.as_mut()?;
                let core = g.drawer.core();
                let (device, queue) = (core.renderer.device(), core.renderer.queue());
                let glow = g.glow.get_or_insert_with(|| glow::Glow::new(device, &mut core.egui));
                glow.take(device, queue, set, &pview, place);
            }
        }
        let (alpha, light) = self.preview_fade(set, now);
        // (Beside its settings the texture is the window's shape, the picture
        // in it as the window would place it, its bezel surround drawn round
        // it there by its session, as in its window.)
        let picture = if presented { [0.0, 0.0, 1.0, 1.0] } else { place };
        Some(launcher::PreviewView { light, set, texture: id, alpha, picture })
    }

    /// The preview window's own picture for this redraw, while the chosen
    /// game's preview (`live`) is on the way or `failed`.
    fn preview_window(
        &mut self,
        live: Option<&launcher::PreviewView>,
        failed: bool,
        fallback: egui::Vec2,
        ppp: f32,
    ) -> Option<kit::front::Window> {
        let art = self.launcher.window_art();
        let set = art.map(|a| a.0.id);
        // (A picture only once the game has been drawn into it.)
        let live = live.filter(|p| Some(p.set) == set && self.preview.drawn_size.is_some());
        let now = self.started.elapsed().as_secs_f64();
        let reduced = self.reduced_motion();
        let shown = live.is_some();
        let state = self.preview.window.step(now, set, shown, failed, reduced)?;
        let (game, poster, lettered) = art?;
        let g = self.gpu.as_mut()?;
        let ctx = g.overlay.ctx.clone();
        let points: egui::Vec2 = ctx.data(|d| d.get_temp(kit::front::window_size_id())).unwrap_or(fallback);
        let size = [(points.x * ppp).round().max(16.0) as u32, (points.y * ppp).round().max(16.0) as u32];
        let scale = theme::scale(&ctx) * ppp;
        let core = g.drawer.core();
        let device = core.renderer.device();
        let view_of = |id| Some(core.egui.texture(&id)?.texture.as_ref()?.create_view(&Default::default()));
        let (poster_view, lettered_view) = (view_of(poster)?, view_of(lettered)?);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let w = g.preview_window.get_or_insert_with(|| PreviewWindow {
            pass: preview_window::Pass::new(device, format),
            target: None,
            drawn: None,
        });
        if w.target.as_ref().is_none_or(|t| t.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("preview window"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let id = match &w.target {
                Some(t) => {
                    core.egui.update_egui_texture_from_wgpu_texture(device, &view, wgpu::FilterMode::Linear, t.id);
                    t.id
                }
                None => core.egui.register_native_texture(device, &view, wgpu::FilterMode::Linear),
            };
            w.target = Some(PreviewTarget { texture, view, id, size });
            w.drawn = None;
        }
        let target = w.target.as_ref()?;
        let chosen = look::chosen();
        let key = (state, game.id, [poster, lettered], chosen);
        let picture = live.and_then(|p| Some((&g.preview.as_ref()?.view, p.picture)));
        // (Still dots are drawn once; a picture arriving changes each time.)
        if picture.is_some() || w.drawn != Some(key) {
            let how = preview_window::Drawing::of(chosen, game.kind);
            let from = preview_window::Sources { poster: &poster_view, lettered: &lettered_view, picture };
            let size = size.map(|v| v as f32);
            w.pass.draw(device, core.renderer.queue(), &target.view, (size, scale), &state, &how, &from);
            w.drawn = Some(key);
        }
        Some(kit::front::Window { set: game.id, texture: target.id })
    }

    /// One redraw with the launcher open.
    fn launcher_frame(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        let rest = self.launcher_should_rest(now);
        if self.launcher_rested && !rest {
            self.preview.woke = Some(now);
        }
        self.launcher_rested = rest;
        // The selected game's settings, either board's (its place in them);
        // the first look's own while it is up.
        self.start_walk();
        if self.walk.is_some() {
            self.use_walk_values();
        } else if let Some(home) = self.launcher.selected().map(|e| library::home(&e)) {
            self.use_values(&home);
        }
        self.prepare_sample();
        self.manage_preview(now);
        self.prepare_sample();
        let t0 = Instant::now();
        let (ran, emulate_time) = self.run_due();
        let Some(g) = &mut self.gpu else { return };
        // The launcher draws on this thread: the game's last frame first.
        g.drawer.finish();
        self.take_report();
        let g = self.gpu.as_mut().unwrap();
        let core = g.drawer.core();
        watch::run!(watch::MAIN, "launcher: surface acquire");
        let t_acquire = Instant::now();
        let frame = match core.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            outcome => {
                draw::recover_surface(core, &g.config, &outcome);
                self.stats.surface_misses += 1;
                self.launcher_missed(draw::unseen(&outcome));
                return;
            }
        };
        let acquire = t_acquire.elapsed();
        watch::run!(watch::MAIN, "launcher: draw");
        let t_draw = Instant::now();
        let target = frame.texture.create_view(&Default::default());
        let size = [g.config.width, g.config.height];
        let ppp = g.window.scale_factor() as f32;
        let actions = self.draw_launcher_at(&target, size, ppp, t0, ran > 0);
        let acted = !actions.is_empty();
        let draw_time = t_draw.elapsed();
        watch::run!(watch::MAIN, "launcher: present");
        self.gpu.as_mut().unwrap().drawer.core().renderer.queue().present(frame);
        gpustart::presented();
        watch::run!(watch::MAIN, "launcher: after present");
        self.stats.drawn += 1;
        self.stats.drawing += draw_time;
        let refresh = self.gpu.as_ref().and_then(|g| g.refresh);
        self.stats.note_acquire(acquire, refresh);
        self.note_cost(ran, emulate_time, Duration::ZERO, draw_time);
        let in_front = Some(self.launcher.in_front());
        if self.launcher.open && std::mem::replace(&mut self.in_front, in_front).is_some_and(|w| Some(w) != in_front) {
            self.menu.dismiss_errors();
        }
        if std::mem::take(&mut self.load_now) {
            self.start_pending();
        }
        for action in actions {
            match action {
                // (Either board's: `start_pending` hands a Model 3 set to its session.)
                launcher::Action::Play { set, from } => self.play_from_launcher(&set, from, 0),
                launcher::Action::PlayLink { set, players } => {
                    self.play_from_launcher(&set, library::Start::New, players)
                }
                launcher::Action::SetPlayerName(name) => {
                    // An edit on the Link play page replaces `--name` and is kept.
                    self.opts.name = None;
                    let name = linknet::name_or_default(&name);
                    if name != self.settings.player_name {
                        self.settings.player_name = name;
                        self.settings.save();
                    }
                }
                launcher::Action::Players { set, link, asks } => self.open_players(&set, link, asks),
                launcher::Action::NetHost { set } => self.net_lobby(&set, true),
                launcher::Action::NetJoin { set } => self.net_lobby(&set, false),
                launcher::Action::NetJoinAt { set, addr } => self.net_lobby_for(&set, None, Some(addr)),
                launcher::Action::PlayNet { set, session, params } if romset::catalogue::model3(&set).is_some() => {
                    self.launcher.open = false;
                    self.launcher_bindings = None;
                    self.start_m3_with(
                        &set,
                        library::Start::New,
                        Some(m3::LinkAsk::Net(Box::new((*session, *params)))),
                        None,
                    );
                }
                launcher::Action::PlayNet { set, session, params } => {
                    self.launcher.open = false;
                    self.launcher_bindings = None;
                    self.set_menu(false);
                    self.session = None;
                    self.preview =
                        PreviewState { failed: std::mem::take(&mut self.preview.failed), ..Default::default() };
                    self.start_net_game(&set, *session, *params);
                    if self.session.is_some() {
                        self.game_fade = Some(Instant::now());
                    }
                }
                launcher::Action::Version { title, set } => {
                    self.settings.versions.insert(title, set);
                    self.settings.save();
                }
                launcher::Action::Settings => {
                    self.set_menu(true);
                    self.menu.offers = menu::Offers::ALL;
                    self.menu.system = true;
                    self.menu.pad_used = self.launcher.pad_used;
                    self.menu.open_pages();
                }
                launcher::Action::AskQuit => {
                    self.set_menu(true);
                    self.menu.offers = menu::Offers::ALL;
                    self.menu.system = true;
                    self.menu.pad_used = self.launcher.pad_used;
                    self.menu.ask_quit();
                }
                launcher::Action::GameSettings => {
                    self.set_menu(true);
                    // A Model 3 set's pages are its player's (`m3::menu::offers`).
                    self.menu.offers = match self.launcher.selected().filter(|e| e.game.is_none()) {
                        Some(e) => m3::menu::offers_for(e.id, self.m3_music(&e), false),
                        None => menu::Offers::ALL,
                    };
                    self.menu.pad_used = self.launcher.pad_used;
                    self.menu.open_pages();
                }
                launcher::Action::GameControls => {
                    self.set_menu(true);
                    self.menu.pad_used = self.launcher.pad_used;
                    self.menu.open_controls();
                }
                launcher::Action::CloseSettings => self.set_menu(false),
                launcher::Action::Quit => self.quit(el),
            }
        }
        // The view is kept for next time.
        if self.launcher.has_games() && self.settings.launcher_view != Some(self.launcher.mode) {
            self.settings.launcher_view = Some(self.launcher.mode);
            self.settings.save();
        }
        self.status();
        self.launcher_seen();
        // (A Model 3 preview's board model runs on its own thread: while it
        // plays, the launcher redraws for its pictures, as for a Model 2
        // preview's frames.)
        let previewing = self.m3_preview.is_some() && !self.launcher_rested;
        self.launcher_idle(ran > 0 || acted || previewing);
        self.note_idle();
    }

    /// Open the Players screen for `set` from the launcher: one cabinet (`link` None), or this
    /// many machines on this screen; its Start plays.
    fn open_players(&mut self, set: &str, link: Option<usize>, asks: bool) {
        let Some(game) = romset::catalogue::find(set) else { return };
        let goes = match link {
            Some(n) => launcher::PlayersGoes::Link(set.to_string(), n),
            None => launcher::PlayersGoes::Play(set.to_string()),
        };
        self.show_players(game, link, goes);
        // Play together asks who plays: just you opens setting, its places
        // waiting.
        let seating = self.players_seating();
        if let Some(screen) = self.players.as_mut().filter(|_| asks && !self.who.is_set(&seating.ctx())) {
            self.who.start_setting();
            screen.opened_setting = true;
        }
    }

    /// Open it over the menu of the running game (to swap who plays P1, say).
    fn open_players_in_game(&mut self) {
        let Some(s) = &self.session else { return };
        // (A network game seats this machine's own player, one.)
        let link = s.link.as_ref().filter(|_| s.net.is_none()).map(|l| l.n());
        let (game, n) = (romset::catalogue::Entry::model2(s.game), s.net.is_some().then_some(1));
        self.show_players(game, link, launcher::PlayersGoes::Resume);
        if let (Some(n), Some(screen)) = (n, &mut self.players) {
            screen.n = n;
        }
    }

    /// A card's Buttons: the Players page steps aside for Controls on the
    /// device's tab, and is there again when Controls is left.
    fn open_buttons(&mut self, tab: pages::controls::DeviceTab) {
        let Some(screen) = self.players.take() else { return };
        let game = screen.game;
        let pad_used = self.launcher.pad_used || self.menu.pad_used;
        self.players_held = Some(screen);
        self.who.save();
        if self.menu.open && !self.launcher.open {
            self.menu.controls_over_pause();
        } else {
            // The game's own where its page led here, else Settings'.
            let own = self.launcher.page_open() && self.launcher.selected().is_some_and(|g| g.id == game.id);
            self.set_menu(true);
            self.menu.pad_used = pad_used;
            self.menu.system = !own;
            if !own {
                self.menu.pages.set_controls_kind(game.cabinet);
            }
            self.menu.open_controls();
        }
        self.menu.pages.show_device_tab(tab);
    }

    /// Controls left: the Players page again, with what was changed there.
    fn return_from_buttons(&mut self) {
        if self.menu.on_settings() {
            return;
        }
        let Some(screen) = self.players_held.take() else { return };
        self.players_bindings = Some(library::bindings(&screen.game, &self.joy));
        self.players = Some(screen);
    }

    /// The Players page for `game`, either board's (a Model 3 set's from the
    /// launcher; over a running set its session opens its own, `m3::Session`).
    fn show_players(&mut self, game: romset::catalogue::Entry, link: Option<usize>, goes: launcher::PlayersGoes) {
        let n = link.unwrap_or_else(|| library::offers(&game).players);
        let bindings = match &self.session {
            Some(s) if s.game.id == game.id => s.bindings.clone(),
            _ => library::bindings(&game, &self.joy),
        };
        self.players_bindings = Some(bindings);
        self.who.cancel_setting();
        let pad_used = self.launcher.pad_used || self.menu.pad_used;
        self.players = Some(launcher::PlayersScreen::new(game, n, link.is_some(), goes, pad_used));
    }

    /// Open the launcher's network panel for `set`: the host's lobby (`host`) or the
    /// joiner's page. `--host`/`--join` open it at start with their address.
    fn net_lobby(&mut self, set: &str, host: bool) {
        self.net_lobby_for(set, if host { Some(NetMode::Host(linknet::DEFAULT_PORT)) } else { None }, None)
    }

    fn net_lobby_for(&mut self, set: &str, host: Option<NetMode>, join: Option<String>) {
        // (From the command line, or a host of another version: its game lies behind.)
        self.launcher.select_set(set);
        let result: Result<netpage::NetPage, String> = (|| {
            let name = self.opts.name.clone().unwrap_or_else(|| self.settings.player_name.clone());
            // The same page and session for either board's game; a Model 3 set's machine is its
            // own (`m3::linked`).
            let (game, cfg) = match romset::catalogue::model3(set) {
                Some(entry) => (
                    netpage::NetGame::of(entry),
                    m3::linked::config(entry.id, entry.borrows, &self.settings.rom, name)?,
                ),
                None => {
                    let game = romset::games::find(set).map_err(|e| e.to_string())?;
                    let play =
                        link::play_for(game.id).ok_or_else(|| format!("{} can't link over a network", game.title))?;
                    let roms = romset::RomSet::load(game, &self.settings.rom, false).map_err(|e| e.to_string())?;
                    (netpage::NetGame::model2(game), netplay::config::<model2::Machine>(game, &roms, play, name))
                }
            };
            let (values, _) = self.settings.resolve(set);
            let free_play = values.free_play.on(true);
            let mut page = match (host, join) {
                (Some(NetMode::Host(port)), _) => {
                    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
                    let mut h = linknet::Host::bind(cfg.clone(), addr).map_err(|e| {
                        format!("Can't listen on UDP port {port}: {e} (is another game already hosting on it?)")
                    })?;
                    h.set_delay_profile(self.opts.net_profile);
                    println!("net link play hosting {} on port {port}", game.id);
                    netpage::NetPage::host(game, cfg, h, self.opts.net_players)
                }
                (_, Some(addr)) => netpage::NetPage::join(game, cfg, &addr),
                _ => netpage::NetPage::pick(
                    game,
                    cfg,
                    String::new(),
                    self.games.iter().map(|g| g.id.to_string()).collect(),
                ),
            };
            page.free_play = free_play;
            page.net_delay = values.net_delay;
            Ok(page)
        })();
        match result {
            Ok(page) => self.launcher.show_net(page),
            Err(e) => {
                eprintln!("{set}: {e}");
                self.menu.error(e);
            }
        }
        self.launcher.open = true;
        self.launcher_seen = true;
    }

    /// Start the Model 3 set `set` in this window (`m3::Session`), from
    /// power-on or the state `from`, as a Model 2 game starts: the
    /// launcher's preview goes, and the launcher comes back when the set
    /// is left. It plays with the player's command line, as `remodel-play
    /// --model3` does (`args::model3`), with `REMODEL_M3_ARGS`'s options
    /// over it for a scripted run (`"--frames 600 --stats"`).
    fn start_m3(&mut self, set: &str, from: library::Start) {
        self.start_m3_with(set, from, None, None)
    }

    /// The same, linked (`link`: on one screen, or this window's cabinet of
    /// a network session; None: as the command line asks).
    /// `cover`: the launcher's start cover, which goes on over the set's start-up.
    fn start_m3_with(
        &mut self,
        set: &str,
        from: library::Start,
        link: Option<m3::LinkAsk>,
        cover: Option<starting::Starting>,
    ) {
        let Some(entry) = romset::catalogue::model3(set) else { return };
        // A start from power-on (no state to load) is covered until the set's first
        // picture, by the one rule a Model 2 game's is (`start_pending`).
        let power_on = library::state_file(entry, from).is_none();
        let wait = starting::wait(entry.id, entry.parent, power_on, self.settings.startup);
        self.m3_cover = cover.map(|mut w| {
            w.cover.loaded(wait);
            w
        });
        if self.m3.is_some() || self.m3_pending.is_some() {
            if let Some(m3::LinkAsk::Net(b)) = link {
                let (mut sess, _) = *b;
                sess.bye("could not start the game");
            }
            return;
        }
        self.set_menu(false);
        self.session = None;
        self.previews.cancel_all();
        // Its preview ends first (one Model 3 machine at a time), its chips
        // kept for this start, as a Model 2 game's start takes its preview's.
        self.close_m3_preview();
        self.preview = PreviewState { failed: std::mem::take(&mut self.preview.failed), ..Default::default() };
        let chips = kept_for(self.preview_roms.take(), &self.settings.rom, set).and_then(|c| match c {
            preview::Chips::Model3(roms) => Some(roms),
            preview::Chips::Model2(_) => None,
        });
        let load = library::state_file(entry, from);
        if let Some(file) = load.as_ref().filter(|f| !f.is_file()) {
            eprintln!("model 3       {set}: no {} to start from", file.display());
            return self.menu.error(format!("{} has no {} to start from", entry.title, from.label()));
        }
        // Played now, and kept before the session reads the settings.
        self.settings.played(set);
        self.settings.save();
        self.launcher.set_games(&self.entries, &self.settings.recent);
        let from = load.as_ref().map_or(String::new(), |f| format!(" from {}", f.display()));
        println!("model 3       {}{from}", entry.id);
        let launched = self.m3_launch(entry, load).map(|mut a| {
            if link.is_some() {
                a.link = link;
            }
            a
        });
        if chips.is_some() {
            println!("roms          {set}: held since the preview");
        }
        match launched.and_then(|a| m3::prepare_with(a, chips)) {
            Ok(p) => {
                self.m3_pending = Some(p);
                self.open_m3();
            }
            Err(e) => {
                eprintln!("model 3       {set}: {e}");
                self.menu.error(format!("Couldn't start {}: {e}", romset::catalogue::display_name(set)));
                self.launcher.open = true;
            }
        }
        self.redraw();
    }

    /// Start the Model 3 set made ready (`m3_pending`) in this window, on
    /// this GPU device, once there is one.
    fn open_m3(&mut self) {
        let Some(g) = &mut self.gpu else { return };
        let Some(p) = self.m3_pending.take() else { return };
        g.drawer.finish();
        let core = g.drawer.core();
        let host = m3::Host {
            window: g.window.clone(),
            device: core.renderer.device().clone(),
            queue: core.renderer.queue().clone(),
            config: g.config.clone(),
            copy_offered: g.copy_src_offered,
            was_windowed: self.was_windowed,
        };
        // (The launcher's own title comes back with it: `status`.)
        g.window.set_title(&title_of(&romset::catalogue::display_name(p.set())));
        self.m3_count += 1;
        let (n, proxy) = (self.m3_count, self.proxy.clone().map(std::sync::Mutex::new));
        let wake: m3::Waker = Arc::new(move |w| {
            if let Some(p) = &proxy {
                let _ = p.lock().unwrap_or_else(|e| e.into_inner()).send_event(Wake::M3(n, w));
            }
        });
        let set = p.set().to_string();
        match m3::Session::start(p, host, wake) {
            Ok(mut s) => {
                // Who plays, and the pads: the player's model of who plays
                // (`players::Players`), pad hub and pad in use, lent to the
                // session and given back as it ends (`m3_closed`), so both
                // boards' players and pads are one.
                s.lend_pads(std::mem::take(&mut self.who), std::mem::take(&mut self.hub), self.pad.take());
                // The named devices too, so both boards' wheels are one
                // (`devices.txt`, each kind's profile): what its Controls
                // page sets up comes back with them.
                s.lend_joy(std::mem::replace(&mut self.joy, joy::Joy::lent()));
                s.lend_wheel(std::mem::take(&mut self.menu.pages.wheel));
                // A game starting says who plays it, as a Model 2 game's.
                s.begin_players(self.gilrs.as_ref());
                // A run nobody sits at has no box over a lost controller, on
                // either board (`unattended`).
                s.unattended = unattended(&self.opts) || self.opts.replay.is_some();
                // `--stick-log`, lent as the pads are: one log of both boards' games.
                s.stick_log = self.stick_log.take();
                // What its System settings say of the games found.
                s.lend_library(self.games.iter().map(|g| g.id).collect(), library::cards(&self.entries).len());
                // The set's `--ff-log`, unless the player's own is open.
                if let Some(file) = s.ff_log_file().filter(|_| self.ff_log.is_none()) {
                    match std::fs::File::create(file) {
                        Ok(f) => (self.ff_log, self.ff_log_m3) = (Some(std::io::BufWriter::new(f)), true),
                        Err(e) => eprintln!("--ff-log: {}: {e}", file.display()),
                    }
                }
                self.launcher.open = false;
                // The launcher's cover goes on over the set's start-up as over a Model 2
                // game's: the player's own (`starting`), drawn over the set's picture
                // (`m3_redraw`), its picture still the launcher's.
                self.starting = self.m3_cover.take();
                s.read_poster(self.launcher.covers_dir());
                self.m3 = Some(s);
                self.m3_ff_start();
            }
            Err(e) => {
                eprintln!("model 3       {set}: {e}");
                if self.m3_ends_run() {
                    eprintln!("error: {e}");
                    std::process::exit(2);
                }
                self.menu.error(format!("Couldn't start {}: {e}", romset::catalogue::display_name(&set)));
                self.launcher.open = true;
            }
        }
    }

    /// The Model 3 set has been left (Back to games, its run over, its
    /// board model stopped): its session closed, then the launcher again,
    /// or the end of a player that was only that set (`--model3`).
    fn end_m3(&mut self, el: &ActiveEventLoop) {
        let Some(s) = self.m3.take() else { return };
        let set = s.set().to_string();
        let quit = self.m3_closed(s);
        if quit {
            log::reason("Quit reModel");
            return self.quit(el);
        }
        if self.m3_ends_run() {
            log::reason("the Model 3 set ended");
            return self.quit(el);
        }
        // As a Model 2 game's Back to games (`open_launcher`): the set
        // selected, its place read again, and the focus on it. (No picture
        // shrinks back into the launcher: `left_picture` reads a Model 2
        // machine's frame; the Showcase starts the set's preview again.)
        self.say_place_kept();
        self.back_to_launcher(Some(&set));
        self.last_input = Instant::now();
        self.launcher_rested = false;
        // The launcher's own pacing starts again (nothing from before the
        // set is waited for).
        self.waiting = None;
        self.idle_wake = None;
        self.launcher_calm = false;
        self.redraw();
    }

    /// Close the Model 3 session `s` (its threads joined, its last picture
    /// kept, its memory and GPU resources freed), say how it ended, and
    /// take on what its menu changed of the player's settings (fullscreen,
    /// the overlay, variable refresh, the set's own settings); true if its menu's Quit reModel
    /// was chosen.
    fn m3_closed(&mut self, mut s: m3::Session) -> bool {
        // (Before its threads are waited for.)
        s.wheel().leave();
        self.m3_ff_end();
        self.playtime.stop();
        // (Its start's cover with it, as a Model 2 game's: `end_session`.)
        self.starting = None;
        let mut ended = s.close();
        give_back_memory();
        self.who = std::mem::take(&mut ended.who);
        self.hub = std::mem::take(&mut ended.hub);
        self.pad = ended.pad.take();
        self.stick_log = ended.stick_log.take();
        self.joy = std::mem::replace(&mut ended.joy, joy::Joy::lent());
        self.menu.pages.wheel = std::mem::take(&mut ended.wheel);
        self.settings.fullscreen = ended.fullscreen;
        self.was_windowed = ended.was_windowed;
        self.settings.overlay = ended.overlay;
        self.perf_overlay.set = ended.overlay;
        if ended.vrr != self.settings.vrr {
            self.set_vrr(ended.vrr);
        }
        // What its System settings changed: the defaults for all games and
        // the launcher's own (its look and motion shown here too).
        self.settings.take_system(&ended.settings);
        if let Some(g) = &self.gpu {
            theme::set_look(&g.overlay.ctx, self.settings.look);
            kit::motion::set_reduced(&g.overlay.ctx, self.settings.motion.reduced(kit::motion::system_reduced));
        }
        self.launcher.set_look(self.settings.look);
        self.settings.forget_game(&m3::menu::id_of(&ended.set));
        // (What `back_to_launcher` reads of a Model 2 game's menu.)
        self.place_kept = ended.place_kept;
        self.live_exit = ended.replayed.or(self.live_exit);
        self.menu.pad_used |= ended.pad_used;
        if let Some(e) = ended.cabinet.take() {
            self.menu.error(format!("Cabinet settings: {e}"));
        }
        let rss = memory_said();
        match &ended.stopped {
            None => println!("model 3       {}: ended after {:.0} s{rss}", ended.set, ended.secs),
            Some(why) => {
                eprintln!("model 3       {}: stopped after {:.0} s: {}{rss}", ended.set, ended.secs, why.why());
                self.menu.error(why.said());
            }
        }
        ended.quit
    }

    /// The player's own `--nav` events due now (seconds from its start).
    fn due_nav(&mut self) -> Vec<pad::Event> {
        let secs = self.started.elapsed().as_secs_f64();
        let mut due = Vec::new();
        while self.opts.nav.front().is_some_and(|n| n.0 <= secs) {
            due.extend(self.opts.nav.pop_front().map(|n| n.1));
        }
        due
    }

    /// An event of the window while a Model 3 set plays: its own, but for
    /// the window closing (the player quits), its size (the player's
    /// surface first) and its redraws (into the player's surface).
    fn m3_window_event(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                log::reason("window closed");
                self.quit(el)
            }
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                if let (Some(m), Some(g)) = (&mut self.m3, &self.gpu) {
                    m.resized(&g.config);
                }
            }
            WindowEvent::RedrawRequested => {
                // The surround reads the picture back: the surface copyable
                // while it does, as for a Model 2 game (`sync_surface_copy`).
                if let Some(m) = &self.m3 {
                    self.copy_hold = if m.wants_surface_copy() { 120 } else { self.copy_hold.saturating_sub(1) };
                    let before = self.gpu.as_ref().map(|g| g.config.usage);
                    self.sync_surface_copy();
                    if let (Some(m), Some(g)) = (&mut self.m3, &self.gpu) {
                        if before != Some(g.config.usage) {
                            m.surface_config(&g.config);
                        }
                    }
                }
                self.m3_redraw();
                self.show_pointer(el);
            }
            // A click, a touch or Enter lifts a held start, and goes no further, as over a
            // Model 2 game (`window_event`).
            event if starting::lifts(&event) && self.skip_start() => {}
            event => {
                if let Some(m) = &mut self.m3 {
                    // The controller check takes the keys (as a Model 2 game's).
                    if !m.check_event(&event, self.gilrs.as_ref()) {
                        m.window_event(&event, self.modifiers);
                    }
                }
            }
        }
    }

    /// Draw the Model 3 set's picture, and over it the start's cover as over a Model 2
    /// game's (`start_cover`, the same drawing, horizon and lift): laid out in the
    /// player's own egui, whose textures the launcher's picture is in, and painted by
    /// the session between its picture and its menu (`m3::Session::redraw`).
    fn m3_redraw(&mut self) {
        let (Some(m), Some(g)) = (&mut self.m3, &mut self.gpu) else { return };
        g.drawer.finish();
        // Gone at once for the set's menu, its test mode or photo mode, as over a Model 2 game.
        if m.over_the_game() {
            self.starting = None;
        }
        let cover = self.starting.is_some().then(|| {
            let ppp = g.window.scale_factor() as f32;
            let size = [g.config.width, g.config.height];
            let at = m.picture_place(ppp);
            let on = (
                self.started.elapsed().as_secs_f64(),
                m.frames(),
                self.settings.motion.reduced(kit::motion::system_reduced),
            );
            let c = start_cover(g, &mut self.starting, &self.horizon, self.settings.horizon, on, at)?;
            let (paint, ()) = run_overlay(g, false, size, None, |ctx| paint_start_cover(ctx, &c));
            Some(paint)
        });
        let cover = cover.flatten();
        m.redraw(g.drawer.core(), cover.as_ref());
        // The menu's sounds, by the session's own copy of the setting.
        let cue = m.cue.take().filter(|_| m.menu_sounds() && self.opts.sound);
        // (A cover moves on its own: the next redraw is asked for, as the menu asks.)
        if cover.is_some() {
            g.window.request_redraw();
        }
        if let Some(cue) = cue {
            self.cues.play(cue);
        }
    }

    /// Why the save `from` would not load, if one was asked for.
    /// (Either board's: from the set's place in the settings, `library::state_file`.)
    fn cannot_start(&self, set: &str, from: library::Start) -> Option<String> {
        let entry = romset::catalogue::find(set)?;
        let path = library::state_file(&entry, from)?;
        saves::cannot_load_at(&path).map(String::from)
    }

    /// Start `set` from the launcher (`players` machines linked on one
    /// screen, or 0 for a single game).
    fn play_from_launcher(&mut self, set: &str, from: library::Start, players: usize) {
        // A place that can't be loaded is never started over unasked: stay,
        // and say why.
        if let Some(why) = self.cannot_start(set, from) {
            self.launcher.read_places(saves::dir);
            return self.menu.error(why);
        }
        // The press is answered at once: the picture grows under the game's
        // name, and the load, which holds the screen still, comes after.
        // (Either board's: a Model 3 set's start is covered the same way.)
        let Some(game) = romset::catalogue::find(set) else { return };
        let shown = self.shown_at.take().filter(|w| w.set == set);
        let now = self.started.elapsed().as_secs_f64();
        self.returning = None;
        self.starting = Some(starting::Starting {
            cover: starting::Cover::press(now, self.reduced_motion()),
            words: format!("Starting {}", game.title),
            kind: game.kind,
            from: shown.as_ref().map_or(egui::Rect::ZERO, |w| w.rect),
            picture: shown.and_then(|w| w.picture),
        });
        self.pending = Some((set.to_string(), from, players));
    }

    /// Load what [`Self::play_from_launcher`] was asked for.
    fn start_pending(&mut self) {
        let Some((set, from, players)) = self.pending.take() else { return };
        // (Leaving the launcher's preview would take the cover with it.)
        let cover = self.starting.take();
        if romset::catalogue::model3(&set).is_some() {
            // A Model 3 set: its own session (`m3::Session`), which covers its start-up as a
            // Model 2 game's is (`m3::Session::cover`), with the cover the launcher grew.
            let link = (players > 0).then_some(m3::LinkAsk::Screen(players));
            return self.start_m3_with(&set, from, link, cover);
        }
        self.launcher.open = false;
        self.launcher_bindings = None;
        self.set_menu(false);
        self.session = None;
        self.preview = PreviewState { failed: std::mem::take(&mut self.preview.failed), ..Default::default() };
        let asked = Instant::now();
        self.start_game_n(&set, from, players);
        let Some(s) = &self.session else { return };
        // (How long the player waited on the load, for a report of a slow one.)
        println!("start         {set}: ready in {} ms", asked.elapsed().as_millis());
        self.preview.failed.remove(&set);
        // (A state loaded has no start-up to cover; Continue with nothing
        // saved starts from power-on, and has.)
        let wait = starting::wait(s.game.id, s.game.parent, s.machine.frames == 0, self.settings.startup);
        self.starting = cover.map(|mut w| {
            w.cover.loaded(wait);
            w
        });
    }

    /// Draw the launcher into `target` (`size` pixels at `ppp` pixels per
    /// point): the backdrop, the preview, and the launcher over them.
    fn draw_launcher(&mut self, target: &wgpu::TextureView, size: [u32; 2], ppp: f32, t0: Instant) {
        self.draw_launcher_at(target, size, ppp, t0, true);
    }

    fn draw_launcher_at(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        ppp: f32,
        t0: Instant,
        fresh: bool,
    ) -> Vec<launcher::Action> {
        let now = Instant::now();
        let secs = (now - self.started).as_secs_f64();
        let window = egui::vec2(size[0] as f32, size[1] as f32) / ppp;
        let screen = stage::of(window);
        let l = launcher::layout(screen);
        // The horizon follows the games.
        let (horizon, level) = launcher::Layout::BACKDROP;
        let (at, of, kind) = self.launcher.horizon();
        let flat = look::variants();
        // (Behind the other places and a game's page the printed ground is
        // the same scene barely printed: words stand on it.)
        let quiet = self.launcher.page_open() || self.launcher.section() != launcher::Section::Channels;
        let target_floor = horizon::Target {
            roles: flat.floor_dots.then(|| horizon::roles(&look::pal(), kind, quiet)),
            setting: self.settings.horizon,
            // (The printed scene is there or it isn't; no page dims it.)
            level: if flat.floor_dots { 1.0 } else { level },
            kind,
            at: Some((at, of)),
            idle: now.saturating_duration_since(self.last_input).as_secs_f32(),
            reduced: self.settings.motion.reduced(kit::motion::system_reduced),
        };
        look::set_red_ground(
            !quiet && flat.floor_dots && self.launcher.selected().is_some_and(|g| g.kind == romset::Kind::Fighting),
        );
        self.launcher.played = self.launcher.selected().and_then(|g| self.playtime.get(g.id));
        self.launcher.pad_style = controls::pad_in_use();
        // Print's ground steps aside and back on a change of game.
        if at != self.print_step.0 {
            let side = if at > self.print_step.0 { 1.0 } else { -1.0 };
            self.print_step = (at, secs, side);
        }
        let back = ((secs - self.print_step.1) / PRINT_STEP).clamp(0.0, 1.0) as f32;
        let moves = self.settings.horizon == horizon::Setting::Moving && !self.reduced_motion();
        let shift = if !moves { 0.0 } else { 16.0 * self.print_step.2 * (1.0 - back).powi(3) };
        self.horizon.step(secs, &target_floor);
        let floor = self.horizon;
        let g = self.gpu.as_mut().unwrap();
        let core = g.drawer.core();
        let params = backdrop::Params {
            size: [size[0] as f32, size[1] as f32],
            // (On the stage; the floor and sky run on to the window's edges.)
            // (The printed ground's horizon passes between the pictures and
            // the words under them.)
            horizon: (screen.top() + if flat.floor_dots { 0.661 } else { horizon } * screen.height()) / window.y,
            scale: ppp * l.u,
            phase: floor.phase,
            drift: floor.drift,
            level: floor.level,
            offset: floor.offset,
            tint: floor.tint,
            flash: 0.0,
            ink: flat.floor_dots.then_some(backdrop::Ink { colours: floor.roles, shift }),
        };
        core.backdrop.draw_kept(core.renderer.device(), core.renderer.queue(), target, &params);
        // Print's Settings stands on the quiet ground, as the other places do,
        // and so do the screens before there are games.
        let scene =
            ((self.menu.open || self.players.is_some() || self.games.is_empty()) && flat.floor_dots).then(|| {
                let kind = self.launcher.selected().map(|g| g.kind);
                let colours = horizon::roles(&look::pal(), kind, true);
                let ink = Some(backdrop::Ink { colours, shift: 0.0 });
                scene_ground(g, &backdrop::Params { ink, ..params })
            });
        if scene.is_none() {
            if let Some((t, _)) = g.scene.take() {
                g.drawer.core().egui.free_texture(&t.id);
            }
        }
        look::set_scene(scene);
        // The preview: the game drawn as the window would show it, at the
        // preview's size.
        // A channel's preview is as large as the window holds at 4:3; the
        // page's is drawn smaller.
        let hero = self.launcher.hero(&l);
        // (A game's settings show it in a box of the window's own shape.)
        let box_ = (self.menu.open && !self.menu.system && !self.menu.quitting() && self.menu.on_pages())
            .then(|| self.menu.pages.shows_screen())
            .filter(|&shows| shows)
            .and_then(|_| {
                self.gpu.as_ref()?.overlay.ctx.data(|d| d.get_temp::<egui::Vec2>(kit::stand::screen_box_id()))
            });
        // (The first look shows it over the whole window.)
        let box_ = if self.walk.is_some() { Some(window) } else { box_ };
        self.present_preview(box_.is_some());
        // The bezel is decoded on a thread: taken here once it is there.
        if box_.is_some() && self.refresh_frame() {
            self.preview.drawn_size = None;
        }
        let shown_in = box_.unwrap_or(hero.size());
        let pw = (shown_in.x * ppp).round().max(16.0) as u32;
        let ph = (shown_in.y * ppp).round().max(16.0) as u32;
        let presented = self.session.as_ref().is_some_and(|s| s.presented);
        let mut preview_view = None;
        // (Either board's preview: a Model 3 set's is drawn by its session,
        // `draw_m3_preview`, into the same texture.)
        if self.m3_preview.is_some() {
            preview_view = self.draw_m3_preview([pw, ph], box_.is_some(), now);
        }
        if self.session.as_ref().is_some_and(|s| s.preview) {
            let (view, origin) = self.fit(pw, ph);
            let g = self.gpu.as_mut().unwrap();
            let format = g.config.format;
            let (pview, id) = preview_target(g, [pw, ph]);
            // Drawn only when the preview ran a frame (or its texture is
            // new): the texture keeps the last picture, and a redraw between
            // the game's frames would draw the same one again.
            // (Under Settings nothing of it is seen.)
            let sample = self.session.as_ref().is_some_and(|s| s.sample);
            let draw_now = !sample && (fresh || self.preview.drawn_size != Some([pw, ph]));
            if let Some(job) = if draw_now { self.capture_game(t0) } else { None } {
                self.preview.drawn_size = Some([pw, ph]);
                let core = self.gpu.as_mut().unwrap().drawer.core();
                let r = draw::draw_game(core, &job, &pview, &view, origin, format);
                self.drawing = None;
                if let Some(t) = r.smooth {
                    self.stats.smooth += 1;
                    self.stats.smoothing += t;
                }
                if presented {
                    let pic = [origin.0, origin.1, view.width as u32, view.height as u32];
                    if let Some(sj) = self.surround_job(pw, ph, pic, false) {
                        let g = self.gpu.as_mut().unwrap();
                        let texture = &g.preview.as_ref().unwrap().texture;
                        let core = g.drawer.core();
                        core.surround.draw(core.renderer.device(), core.renderer.queue(), texture, &sj);
                    }
                }
                // Its light, from a small copy of what was just drawn.
                if !presented && self.launcher.lights_the_picture() {
                    let set = self.session.as_ref().map_or("", |s| s.game.id);
                    let pic = [
                        origin.0 as f32 / pw as f32,
                        origin.1 as f32 / ph as f32,
                        view.width as f32 / pw as f32,
                        view.height as f32 / ph as f32,
                    ];
                    let g = self.gpu.as_mut().unwrap();
                    let core = g.drawer.core();
                    let (device, queue) = (core.renderer.device(), core.renderer.queue());
                    let glow = g.glow.get_or_insert_with(|| glow::Glow::new(device, &mut core.egui));
                    glow.take(device, queue, set, &pview, pic);
                }
            }
            let set = self.session.as_ref().map_or("", |s| s.game.id);
            let (alpha, light) = self.preview_fade(set, now);
            preview_view = Some(launcher::PreviewView {
                light,
                set,
                texture: id,
                alpha,
                picture: if presented {
                    [0.0, 0.0, 1.0, 1.0]
                } else {
                    [
                        origin.0 as f32 / pw as f32,
                        origin.1 as f32 / ph as f32,
                        view.width as f32 / pw as f32,
                        view.height as f32 / ph as f32,
                    ]
                },
            });
        }
        self.draw_sample(size, t0);
        let selected = self.launcher.selected();
        // (From what was read when the saves last changed: no file per redraw.)
        let progress = selected.and_then(|g| self.previews.progress(g.id));
        let folder = format!("{}{}", self.settings.rom.display(), std::path::MAIN_SEPARATOR);
        let failed = selected.and_then(|g| self.preview.failed.why(g.id)).map(|e| e.replace(&folder, ""));
        let cont = library::quick_resume(&self.entries, &self.settings.recent, |e| self.launcher.saved(e.id));
        let fallback = [pw as f32 / ppp, ph as f32 / ppp].into();
        let window = self.preview_window(preview_view.as_ref(), failed.is_some(), fallback, ppp);
        // What the box beside the settings shows: the window's loading
        // picture, then the game.
        let screen_shot = box_.and_then(|_| {
            let state = match (&window, preview_view.filter(|_| self.preview.drawn_size.is_some())) {
                _ if failed.is_some() => kit::stand::ShotState::NoPreview,
                (Some(_), _) | (None, None) => kit::stand::ShotState::Loading,
                (None, Some(_)) => kit::stand::ShotState::Running,
            };
            let texture = window.as_ref().map(|w| w.texture).or_else(|| preview_view.map(|p| p.texture))?;
            Some(kit::stand::Shot { texture, state })
        });
        let view = launcher::View {
            window,
            preview: preview_view,
            progress: progress.filter(|_| preview_view.is_none_or(|p| Some(p.set) != selected.map(|g| g.id))),
            no_preview: failed.as_deref(),
            cont,
            menu_open: self.menu.open || self.pending.is_some(),
            capturing: self.menu.pages_listen(),
            menu_owns_keys: self.menu.on_pages(),
            resting: self.launcher_rested,
            players: selected.map_or_else(Default::default, |g| {
                let seating = Seating::new(g, None, None, self.gilrs.as_ref(), &self.joy, self.hub.claimed());
                self.who.summary(&seating.ctx())
            }),
        };
        // Settings is the menu's side panel over the launcher, for the
        // selected game (its Controls page edits that game's bindings),
        // either board's: `entry` and its place in the settings.
        let on_pages = self.menu.on_pages();
        let entry = self.launcher.selected();
        let home = entry.map(|e| library::home(&e));
        let wants_bindings = self.menu.open && on_pages && !self.menu.system;
        if wants_bindings && self.launcher_bindings.is_none() {
            self.launcher_bindings = entry.map(|e| library::bindings(&e, &self.joy));
        }
        if !wants_bindings {
            self.launcher_bindings = None;
        }
        // The launcher's Settings are the system's; a game's own come from
        // its page (`GameSettings`).
        let system_mode = self.menu.system;
        self.offer_kinds();
        if on_pages {
            self.menu.pages.refresh(&mut self.settings, home.as_deref().filter(|_| !system_mode));
        }
        let keeps = match &home {
            Some(set) => menu::Keeps { all_games: self.settings.all_games_preset(set) },
            None => menu::Keeps::default(),
        };
        let inherit = home.as_deref().filter(|_| !system_mode && self.menu.open).map(|set| self.inherit_for(set));
        let system_view = (system_mode && self.menu.open).then(|| self.system_view());
        let pad_live = self.pad_live();
        // (What runs or reads a Model 2 machine takes its game; the sheet, its
        // poster and the box beside take the set, either board's.)
        let selected = self.launcher.selected_game();
        let mut rumble = self.rumble_view(selected);
        // A Model 3 set's line names it as its in-game line does.
        if let Some(e) = entry.filter(|e| e.system == romset::catalogue::System::Model3 && self.menu.open) {
            rumble.game = Some(menu::m3_rumble_game(e.id));
        }
        let game = selected.filter(|_| !system_mode);
        // (The frames the game would take, so its settings name the same one.)
        let shown = self.menu.visible();
        let bezel_files = self.surround.files(game.map(romset::scopes::GameKey::of), shown);
        let menu_view = menu::View {
            playing: None,
            game,
            set: entry.filter(|_| !system_mode),
            offers: self.menu.offers,
            saves: &[],
            max_anisotropy: self.max_anisotropy,
            temporal_supported: self.temporal_supported,
            bezel_files: &bezel_files,
            frame_name: None,
            frame_loading: false,
            light_hint: None,
            no_surface_copy: false,
            has_frame: false,
            fill_hint: None,
            has_wings: false,
            shape: Default::default(),
            inherit: inherit.as_ref(),
            system: system_view.as_ref(),
            players: "Just you",
            players_set: entry
                .filter(|_| !system_mode)
                .is_some_and(|e| self.who.is_set(&self.seating_for(e, None).ctx())),
            menu_sounds: self.settings.menu_sounds,
            run_ahead_dropped: game
                .is_some_and(|g| self.session.as_ref().is_some_and(|s| s.game.id == g.id && s.run_ahead_dropped)),
            run_ahead_room: game.and_then(|g| self.run_ahead_room(g.id)),
            picture: None,
            keeps,
            pack: None,
            materials: None,
            look: None,
            pad: pad_live,
            link: None,
            running: false,
            cheats: &[],
            rumble,
        };
        let vrr_now = self.vrr_on();
        // (Either board's set: a Model 3 set's records are its kept file.)
        match entry.filter(|_| self.menu.open && !system_mode) {
            Some(e) => self.menu.pages.cabinet.open(&settings::data_dir(), &e),
            None => self.menu.pages.cabinet.close(),
        }
        let set = entry.filter(|_| self.menu.open && !system_mode);
        self.menu.pages.sheet_art = match (&self.gpu, set) {
            (Some(gpu), Some(e)) => Some(self.launcher.game_poster(&gpu.overlay.ctx, e)),
            _ => None,
        };
        self.menu.pages.opened_from = match (&self.gpu, set) {
            (Some(gpu), Some(e)) => {
                let mut opened = self.launcher.opened_from(&gpu.overlay.ctx, e);
                opened.screen = screen_shot;
                let seating = self.seating_for(e, None);
                let held = |n| self.who.describe(n, &seating.ctx()).map_or_else(String::new, |d| d.0);
                opened.seats = (0..library::offers(&e).players).map(held).collect();
                Some(opened)
            }
            _ => None,
        };
        // What the first look is told: whether the shapes differ here, and the
        // game's picture or that it is on the way.
        let walk_picture = preview_view
            .filter(|p| self.preview.drawn_size.is_some() && Some(p.set) == self.walk_set())
            .map(|p| p.texture);
        let walk_busy = self
            .walk
            .as_ref()
            .and_then(|w| w.game)
            .filter(|_| walk_picture.is_none())
            .map(|g| format!("Loading {}", g.title));
        let walk_fast = first_walk::fast(self.gpu.as_ref().and_then(|g| g.refresh));
        let walk_shapes = {
            let values = &self.values;
            self.walk.as_mut().is_some_and(|w| w.shapes(values, size[0], size[1]))
        };
        let mut pad = std::mem::take(&mut self.navs);
        // (A start on its way takes no second press.)
        if self.pending.is_some() {
            pad.clear();
        }
        // System settings edit the system's values, a game's page the game's.
        let before = if system_mode { self.settings.system_for("") } else { self.values.clone() };
        let mut values = match system_mode {
            true => system_shown(&mut self.settings, &self.menu.pages, &before),
            false => before.clone(),
        };
        let mut fullscreen = self.settings.fullscreen;
        let reduced = self.reduced_motion();
        let back = self.returning.as_ref().and_then(|r| {
            let (shrunk, art, dark) = r.back.at(secs, reduced)?;
            let at = kit::cover::between(r.from, self.launcher.picture_at(&l), shrunk);
            Some((r.picture.art, at, art, dark))
        });
        if back.is_none() {
            self.returning = None;
        }
        // A start not yet loaded: its cover over the launcher.
        let mut load_now = false;
        let screen_now = l.screen;
        let opening = self.starting.as_mut().filter(|_| self.pending.is_some()).and_then(|w| {
            let look = w.cover.at(secs, 0, reduced)?;
            load_now = w.cover.grown(secs);
            let aspect = w.picture.as_ref().map_or(4.0 / 3.0, |p| p.art.aspect);
            let to = kit::cover::rest(screen_now, aspect);
            let from = if w.from == egui::Rect::ZERO { to } else { w.from };
            let at = kit::cover::between(from, to, look.grow);
            let art = w.picture.as_ref().map(|p| (p.art, at, look.art));
            Some((look, art, w.words.clone(), w.kind))
        });
        let print_ground = opening.as_ref().filter(|_| flat.floor_dots).map(|(.., kind)| {
            let on = self.settings.horizon != horizon::Setting::Off;
            let g = self.gpu.as_mut().unwrap();
            start_ground(g, &print_start(size, ppp, *kind, on, (floor.phase, floor.drift, floor.offset)))
        });
        self.load_now = load_now;
        // (Nothing listed, not nothing found: a folder of experimental sets
        // alone, with them hidden, would else be an empty launcher.)
        let no_games = self.entries.is_empty();
        let hidden = self.found.len() - self.entries.len();
        let covered = self.start.covers(no_games, self.menu.open);
        // Once, on a first start: the way out of full screen, in the header.
        if self.tell_fullscreen && !covered && self.splash.done() && self.walk.is_none() && !self.ask_first_look {
            self.tell_fullscreen = false;
            self.launcher.say(format!("Full screen. {FULLSCREEN_KEY} leaves it."));
        }
        let rom = self.settings.rom.clone();
        let default_rom = covered && rom == settings::default_rom();
        // (A preview paused under a menu draws nothing new: only the one
        // that runs on asks for redraws.)
        let running = self.session.as_ref().is_some_and(|s| !self.menu.open || s.runs_beside(self.preview.from));
        let screen_seating = self.players_seating();
        let (launcher, menu, splash) = (&mut self.launcher, &mut self.menu, &mut self.splash);
        let start = &mut self.start;
        let joy = &mut self.joy;
        let stacked = link::stacked((size[0], size[1]), self.values.link_layout);
        let (players, held, theirs) = (&mut self.players, &mut self.who, self.players_bindings.as_ref());
        let mut players_out = None;
        let bindings = &mut self.launcher_bindings;
        let animating = launcher.animating() || running || progress.is_some() || self.preview.window.moving();
        let g = self.gpu.as_mut().unwrap();
        let mut changed = false;
        let mut overlay_pref = self.perf_overlay.set;
        let mut vrr_pref = vrr_now;
        let mut choose = None;
        let mut look = None;
        let mut floor = None;
        let mut startup = None;
        let mut menu_sounds = None;
        let mut motion = None;
        let mut chosen = Vec::new();
        let mut experimental = None;
        let mut factory = false;
        let mut rumble_test = None;
        let mut cabinet = None;
        let mut key_cue = None;
        g.overlay.stage = true;
        let walk_games = match &self.walk {
            Some(walk) => first_walk::choices(&self.games, walk.game, |id| self.preview.failed.why(id).is_some()),
            None => Vec::new(),
        };
        let walk = &mut self.walk;
        let mut walked = None;
        let mut actions = draw_overlay(g, target, false, size, Some(ppp), |ctx| {
            // The Players screen over everything: it takes the input (and draws first, so
            // it takes the keys before the launcher reads them).
            let pad = if let Some(screen) = players.as_mut() {
                let navs = launcher::Nav::view_as_back(&presses(&pad));
                players_out = screen.ui(
                    ctx,
                    &navs,
                    held,
                    &launcher::PlayersView { bindings: theirs, stacked, ctx: screen_seating.ctx() },
                );
                Vec::new()
            } else {
                pad.clone()
            };
            // The start page and the folder chooser have the window while they are up.
            if covered {
                let logo = launcher.logo(ctx);
                let facts = pages::start::Facts { rom: &rom, default_rom, open: no_games, logo: logo.as_ref(), hidden };
                chosen = start.ui(ctx, &pad, &facts);
                launcher.pad_used = start.kit.source() == kit::Source::Pad;
                splash.ui(ctx);
                if animating {
                    ctx.request_repaint();
                }
                let quit = chosen.contains(&pages::start::Out::Quit);
                return Vec::from_iter(quit.then_some(launcher::Action::Quit));
            }
            // The first look stands in for the launcher.
            if let Some(walk) = walk.as_mut() {
                key_cue = typed_cue(ctx).or_else(|| menu_cue_of(&presses(&pad)));
                let picture = walk_picture;
                let facts = pages::first_look::Facts {
                    shapes: walk_shapes,
                    fast: walk_fast,
                    picture,
                    busy: walk_busy.as_deref(),
                    games: &walk_games,
                    game: walk.game.map(|g| g.id),
                };
                walked = walk.page.ui(ctx, &pad, &facts);
                launcher.pad_used = walk.page.kit.source() == kit::Source::Pad;
                splash.ui(ctx);
                ctx.request_repaint();
                return Vec::new();
            }
            // (While a scan has not yet shown, nothing is started under it.)
            let pad = if start.busy() { Vec::new() } else { pad };
            let navs = presses(&pad);
            launcher.settings_open = menu.open && menu.system && !menu.quitting();
            // (Start on a game's page opens Settings over that page, which
            // must not be drawn through it either.)
            let on_page = launcher.on_game_page();
            launcher.beneath_settings = menu.open && !menu.quitting() && (!menu.system || on_page);
            key_cue = typed_cue(ctx).or_else(|| menu_cue_of(&navs));
            let mut actions = launcher.ui(ctx, navs.clone(), &view);
            // Settings is the fourth place: its page stands under the header
            // and slides in.
            let under = launcher.settings_open && !on_page;
            menu.pages.set_below_header(under.then(|| launcher.settings_offset(ctx)));
            menu.toasts_high = true;
            let prefs =
                menu::Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay_pref), vrr: Some(&mut vrr_pref) };
            for action in menu_frame(menu, joy, ctx, &mut values, prefs, &menu_view, bindings.as_mut(), &pad) {
                match action {
                    menu::Action::Resume => actions.push(launcher::Action::CloseSettings),
                    menu::Action::ChooseFolder(folder) => choose = Some(folder),
                    menu::Action::ShowExperimental(on) => experimental = Some(on),
                    menu::Action::Look(l) => look = Some(l),
                    menu::Action::Horizon(s) => floor = Some(s),
                    menu::Action::Startup(s) => startup = Some(s),
                    menu::Action::MenuSounds(on) => menu_sounds = Some(on),
                    menu::Action::Motion(c) => motion = Some(c),
                    menu::Action::PreviousPlace => {
                        launcher.settings_open = false;
                        launcher.open_together();
                        actions.push(launcher::Action::CloseSettings);
                    }
                    menu::Action::Bindings => changed = true,
                    menu::Action::Players => actions.extend(selected.map(|g| launcher::Action::Players {
                        set: g.id.to_string(),
                        link: None,
                        asks: false,
                    })),
                    menu::Action::Quit => actions.push(launcher::Action::Quit),
                    menu::Action::Factory => factory = true,
                    menu::Action::TestRumble(gain) => rumble_test = Some(gain),
                    menu::Action::Cabinet(id, n) => cabinet = Some((id, n)),
                    // Nothing's running to save, load, reset or photograph.
                    _ => {}
                }
            }
            if under || !launcher.settings_leaving(ctx) {
                if !under {
                    menu.pages.drop_leaving();
                }
            } else {
                menu.pages.show_leaving(ctx, launcher.settings_offset(ctx));
            }
            if let Some((art, at, strength, dark)) = back {
                kit::cover::paint(ctx, None, dark, Some((art, at, strength)), None);
                ctx.request_repaint();
            }
            if let Some((look, art, words, _)) = &opening {
                let words = kit::cover::Words { text: words, strength: look.words, line: None };
                kit::cover::paint(ctx, print_ground, look.veil, *art, Some(words));
                ctx.request_repaint();
            }
            splash.ui(ctx);
            if animating {
                ctx.request_repaint();
            }
            actions
        });
        if let Some(gain) = rumble_test {
            self.ff_test_start(gain);
        }
        if let Some((id, n)) = cabinet {
            self.cabinet_setting(id, n);
        }
        if changed {
            if let (Some(e), Some(b)) = (entry, &self.launcher_bindings) {
                match e.game {
                    Some(game) => self.joy.save_game(game, b),
                    None => {
                        self.joy.game_changed(b);
                        library::save_bindings(&e, b)
                    }
                }
            }
        }
        if factory {
            self.factory_settings();
        }
        self.set_prefs(fullscreen);
        self.set_overlay(overlay_pref);
        self.set_vrr(vrr_pref);
        if let Some(c) = motion {
            self.settings.motion = c;
            self.settings.save();
            if let Some(g) = &self.gpu {
                kit::motion::set_reduced(&g.overlay.ctx, c.reduced(kit::motion::system_reduced));
            }
        }
        if let Some(look) = look {
            self.settings.look = look;
            self.settings.save();
            if let Some(g) = &self.gpu {
                theme::set_look(&g.overlay.ctx, look);
            }
            self.launcher.set_look(look);
        }
        if let Some(on) = menu_sounds {
            self.settings.menu_sounds = on;
            self.settings.save();
        }
        if let Some(startup) = startup {
            self.settings.startup = startup;
            self.settings.save();
        }
        if let Some(floor) = floor {
            self.settings.horizon = floor;
            self.settings.save();
        }
        if let Some(folder) = choose {
            let now = match folder {
                menu::Folder::Roms => Some(self.settings.rom.clone()).filter(|r| *r != settings::default_rom()),
                menu::Folder::Packs => self.settings.packs_root.clone(),
                menu::Folder::Photos => self.settings.photos_root.clone(),
            };
            self.start.choose(folder, now.as_deref(), self.launcher.pad_used || self.menu.pad_used);
        }
        for out in chosen {
            self.folder_chosen(out);
        }
        if let Some(on) = experimental {
            self.show_experimental(on);
        }
        if self.walk.is_some() {
            // (Its values are previews: nothing of them is kept until the end.)
        } else if system_mode {
            self.keep_system_values(values, &before);
        } else if let Some(set) = home.as_deref() {
            // (In this order, as in a game: what the menu changed, then
            // what it takes out.)
            self.keep_values(set, values);
        }
        if let Some(walk) = &mut self.walk {
            if let Some(game) = walk.page.show.take() {
                let values = self.settings.system_for(game.id);
                walk.show(Some(game), &values);
                self.preview.drawn_size = None;
            }
        }
        if let Some(out) = walked {
            self.end_walk(out);
        }
        // The Players screen's way out: Start plays the game it was opened for.
        if let Some(launcher::PlayersOutcome::Buttons(tab)) = players_out {
            self.open_buttons(tab);
        } else if let Some(out) = players_out {
            self.players = None;
            if let launcher::PlayersOutcome::Go(goes) = out {
                match goes {
                    launcher::PlayersGoes::Play(set) => {
                        actions.push(launcher::Action::Play { set, from: library::Start::New })
                    }
                    launcher::PlayersGoes::Link(set, players) => {
                        actions.push(launcher::Action::PlayLink { set, players })
                    }
                    launcher::PlayersGoes::Resume => {}
                }
            }
            self.who.save();
        }
        // The launcher's own sound; over it, the Settings menu's.
        match self.launcher.take_cue() {
            Some(cue) if !self.menu.open => self.sound(cue),
            _ => {}
        }
        self.menu_cue(key_cue);
        if self.launcher.open {
            // What a start would grow from: the preview where it is up, else the cover.
            let live = preview_view.filter(|p| Some(p.set) == selected.map(|g| g.id) && p.alpha > 0.5);
            let picture = match live {
                Some(p) => {
                    let [x, y, w, h] = p.picture;
                    let uv = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
                    let aspect = pw as f32 * w / (ph as f32 * h).max(1.0);
                    Some(starting::Picture { art: kit::cover::Art { texture: p.texture, uv, aspect }, keep: None })
                }
                None => self.launcher.cover_art().map(|keep| {
                    let [w, h] = keep.size();
                    let art =
                        kit::cover::Art { texture: keep.id(), uv: whole_uv(), aspect: w as f32 / h.max(1) as f32 };
                    starting::Picture { art, keep: Some(keep) }
                }),
            };
            let rect = self.launcher.picture_at(&l);
            // (Either board's set: a start grows from it the same way.)
            let set = self.launcher.selected().map(|e| e.id);
            self.shown_at = set.map(|set| starting::Shown { set, rect, picture });
        }
        actions
    }

    /// The game behind the first look, while it is up.
    fn walk_set(&self) -> Option<&'static str> {
        self.walk.as_ref()?.game.map(|g| g.id)
    }

    fn status(&mut self) {
        let secs = self.stats.start.elapsed().as_secs_f64();
        if secs < 1.0 {
            return;
        }
        let materials = self.materials_text().map_or(String::new(), |t| format!(" · material maps: {t}"));
        let st = &self.stats;
        let snd = self.session.as_mut().and_then(|s| s.sound.as_mut());
        let audio = snd.map_or(String::new(), |s| {
            let underruns = s.queue.lock().unwrap().underruns;
            // The pitch the rate control set (issue #24): shown only once it
            // has moved by a cent either way.
            let pitch = s
                .take_pitch()
                .filter(|(lo, hi)| lo.abs() >= 1.0 || hi.abs() >= 1.0)
                .map_or(String::new(), |(lo, hi)| format!(", pitch {lo:+.0} to {hi:+.0} cents"));
            format!(" · audio {:.0} ms queued, {underruns} underruns{pitch}", s.queued() * 1000.0)
        });
        let mode = match (self.per_refresh(), self.gpu.as_ref().and_then(|g| g.refresh)) {
            (Some(_), Some(hz)) => format!("synced to {hz:.0} Hz"),
            _ if self.sync.behind => "too slow to sync, paced by the clock".into(),
            _ => "exact speed".into(),
        };
        // Handing each frame over to drawing on the main thread (waiting
        // for the geometrizer, copying the frame, the overlay), and with the
        // draw thread, waiting for it to finish the frame before.
        let overlap = self.gpu.as_ref().is_some_and(|g| g.drawer.overlaps()) && !self.launcher.open;
        let per_draw = |d: Duration| d.as_secs_f64() * 1000.0 / st.drawn.max(1) as f64;
        let copied = st.copied as f64 / st.drawn.max(1) as f64 / (1 << 20) as f64;
        let thread = if overlap {
            format!(
                " on its thread (hand-over {:.2} ms, {copied:.1} MB; waited {:.2} ms)",
                per_draw(st.capturing),
                per_draw(st.waiting)
            )
        } else {
            format!(" (hand-over {:.2} ms, {copied:.1} MB)", per_draw(st.capturing))
        };
        let status = format!(
            "{mode} · {:.0}% speed · {:.0} fps ({} repeats, longest gap {:.0} ms) · emulate {:.1} ms/frame · draw {:.2} ms{thread}{audio}{}",
            st.emulated as f64 / secs / FPS * 100.0,
            st.drawn as f64 / secs,
            st.repeats,
            st.longest_gap.as_secs_f64() * 1000.0,
            st.emulating.as_secs_f64() * 1000.0 / st.emulated.max(1) as f64,
            per_draw(st.drawing),
            if st.surface_misses > 0 { format!(" · {} draws skipped", st.surface_misses) } else { String::new() },
        ) + &if st.geo_late > 0 {
            format!(" · {} drawn with the last frame's polygons", st.geo_late)
        } else {
            String::new()
        } + &if st.smooth > 0 {
            format!(
                " · {} in-betweens, {:.2} ms each",
                st.smooth,
                st.smoothing.as_secs_f64() * 1000.0 / st.smooth as f64
            )
        } else {
            String::new()
        } + &match st.shading_as {
            Some((level, lit, polys)) => format!(
                " · shading {}{}{}, {lit}/{polys} polygons lit, {:.2} ms a draw",
                level.name(),
                if self.applied.shading_fine { " fine" } else { "" },
                if self.applied.shading_balance { "" } else { " unbalanced" },
                st.shading.as_secs_f64() * 1000.0 / st.shaded.max(1) as f64
            ),
            None => String::new(),
        } + &materials
            + &match self.session.as_ref().map(|s| (&s.run_ahead, s.run_ahead_dropped)) {
            // Of the emulate time above: copying the game, and its frames ahead.
            Some((Some(ra), _)) if st.ahead > 0 => format!(
                " · run-ahead {} ({:.1} ms of that, copy {:.2} ms)",
                ra.frames(),
                st.run_ahead.as_secs_f64() * 1000.0 / st.ahead as f64,
                ra.stats.copying.as_secs_f64() * 1000.0 / ra.stats.forks.max(1) as f64,
            ),
            Some((None, true)) => " · run-ahead off (too slow)".to_string(),
            _ => String::new(),
        };
        // The title is the game's name; the run's figures go with the overlay,
        // for those who ask to see them.
        let figures = self.perf_overlay.set.mode != overlay::Mode::Off;
        if let Some(g) = &self.gpu {
            let title = match &self.session {
                Some(s) if !figures && !s.preview => title_of(s.game.title),
                Some(s) if figures && s.preview => format!("reModel · preview: {} · {status}", s.game.title),
                Some(s) if figures => {
                    format!("reModel: {} · {}x{} · {status}", s.game.title, g.view.width, g.view.height)
                }
                None if figures && !self.launcher.open => format!("reModel: no game · {status}"),
                _ => "reModel".to_string(),
            };
            g.window.set_title(&title);
        }
        let reports = self.stats.reports + 1;
        // Not the launcher's while nothing plays in it (a preview does).
        let idle_launcher = self.launcher.open && !self.session.as_ref().is_some_and(|s| s.preview);
        if reports.is_multiple_of(5) && !self.menu.open && !idle_launcher {
            // `--perf-log`: stalls in the surface acquire (the compositor
            // holding the swapchain's images) and the GPU's own time.
            let perf = if self.opts.perf_log {
                let gpu = if st.gpu_n > 0 {
                    format!(" · GPU {:.2} ms mean, {:.2} ms max", st.gpu_sum / st.gpu_n as f64, st.gpu_max)
                } else {
                    String::new()
                };
                format!(
                    " · acquire waits over a refresh: {} (max {:.1} ms){gpu}",
                    st.acquire_over,
                    st.acquire_max.as_secs_f64() * 1000.0
                )
            } else {
                String::new()
            };
            // With variable refresh the `fps` above is the rate presents are made at.
            let presents = if self.vrr_active() { " · variable refresh" } else { "" };
            perf::emit(&format!(
                "{}status        {}{status}{perf}{presents}",
                perf::stamp(),
                if self.launcher.open { "launcher · " } else { "" }
            ));
        }
        let misses = self.stats.surface_misses;
        self.stats = Stats { reports, surface_misses: misses, ..Stats::new() };
    }

    /// Open or close the menu; the game pauses while it's open.
    /// The menu over a paused game (not a network game, which runs on, nor
    /// the launcher's previews): its picture changes only when something
    /// in the menu does.
    fn menu_paused(&self) -> bool {
        self.menu.open
            && !self.launcher.open
            && self.photo.is_none()
            && self.players.is_none()
            && self.session.as_ref().is_some_and(|s| !s.preview && s.net.is_none())
    }

    /// Photo mode, the launcher resting or calm: may stop redrawing while
    /// nothing changes (`idle_wake`). The menu over a paused game does only
    /// while the window is hidden (`menu_idle`).
    fn can_idle(&self) -> bool {
        self.photo.is_some()
            || (self.menu_paused() && self.game_hidden())
            || (self.launcher.open && (self.launcher_rested || self.launcher_calm || self.launcher_hidden()))
    }

    /// The launcher rests when the window has lost focus or isn't being
    /// shown, or there has been no input for `LAUNCHER_REST`, unless the
    /// network panel is open.
    fn launcher_should_rest(&self, now: Instant) -> bool {
        self.launcher.open
            && self.walk.is_none()
            && !self.launcher.net_open()
            && !self.start.busy()
            && (!self.focused
                || self.launcher_hidden()
                || now.saturating_duration_since(self.last_input) >= LAUNCHER_REST)
    }

    /// A game is up and its window is hidden, and the system refuses its
    /// pictures at once.
    fn game_hidden(&self) -> bool {
        unseen_gap(self.game_unseen, false).is_some()
    }

    /// With the game's window hidden and its pictures refused at once, when
    /// the next redraw may run, if not yet: one each game frame, at the rate
    /// the game follows (the display's, or the clock's). The frames run are
    /// those due by the time gone, so the game keeps its speed. Where a hidden
    /// window's acquire waits instead (Linux, Windows) this doesn't apply.
    fn unseen_wait(&mut self, now: Instant) -> Option<Instant> {
        if !self.game_hidden() || self.opts.fast {
            self.unseen_next = None;
            return None;
        }
        if let Some(at) = self.unseen_next.filter(|at| now < *at) {
            return Some(at);
        }
        let hz = self.gpu.as_ref().and_then(|g| g.refresh);
        let fps = self.per_refresh().zip(hz).map_or_else(clock_fps, |(k, hz)| k * hz);
        self.unseen_next = Some(next_try(self.unseen_next, now, Duration::from_secs_f64(1.0 / fps)));
        None
    }

    /// The launcher's window isn't being shown.
    fn launcher_hidden(&self) -> bool {
        unseen_gap(self.launcher_unseen, false).is_some()
    }

    /// A redraw of the launcher got no picture. With the window hidden
    /// (`unseen`) nothing holds the redraws back (macOS refuses the picture at
    /// once, with no wait for the display), so the next one waits
    /// (`unseen_gap`), or comes with input, focus or the window showing again.
    /// A surface that is lost or out of date is drawn again at once.
    fn launcher_missed(&mut self, unseen: bool) {
        self.launcher_unseen = if unseen { self.launcher_unseen.saturating_add(1) } else { 0 };
        let working = self.launcher.net_open() || self.start.busy();
        let now = Instant::now();
        let gap = unseen_gap(self.launcher_unseen, working);
        self.idle_wake = gap.map(|g| now + photo::IDLE_POLL.min(g));
        self.idle_redraw_at = gap.map(|g| now + g);
    }

    /// A redraw of the launcher got its picture: after hidden ones it goes on
    /// at the display's rate, and not at the rest's next heartbeat.
    fn launcher_seen(&mut self) {
        if std::mem::take(&mut self.launcher_unseen) > 0 {
            self.menu_quiet = 0;
        }
    }

    /// After a redraw of the launcher: resting, after `QUIET_REDRAWS` stop
    /// redrawing until input, focus, a gamepad event or `MENU_HEARTBEAT`
    /// (previews and posters load in the background), and its animations
    /// stop with it. Calm (`busy` false: no preview frame ran and nothing
    /// was done; nothing animating, no key held, egui still): redraw every
    /// `LAUNCHER_CALM` for the backdrop, or sooner when egui asks.
    fn launcher_idle(&mut self, busy: bool) {
        let repaint = self.gpu.as_ref().map_or(Duration::ZERO, |g| g.overlay.repaint);
        let calm = self.launcher.open
            && !self.launcher_rested
            && !busy
            && !self.launcher.animating()
            && !self.preview.window.moving()
            && !self.horizon.easing(self.started.elapsed().as_secs_f64())
            && self.players.is_none()
            && self.keys.is_empty()
            && !repaint.is_zero()
            && !self.splash.active()
            && self.game_fade.is_none()
            && self.returning.is_none()
            && self.preview.leaving.is_none();
        if !self.launcher.open || !(self.launcher_rested || calm) {
            self.launcher_calm = false;
            if self.photo.is_none() && !self.menu_paused() {
                self.idle_wake = None;
            }
            self.menu_quiet = 0;
            return;
        }
        self.menu_quiet += 1;
        let now = Instant::now();
        let idle = self.menu_quiet >= photo::QUIET_REDRAWS;
        self.launcher_calm = calm && idle;
        // (A horizon at rest asks for nothing.)
        let secs = self.started.elapsed().as_secs_f64();
        let still = self.horizon.at_rest(secs) && secs - self.print_step.1 > PRINT_STEP;
        let next = idle_gap(self.launcher_rested, still, repaint);
        self.idle_wake = idle.then(|| now + photo::IDLE_POLL.min(next));
        self.idle_redraw_at = idle.then(|| now + next);
    }

    /// After a redraw of the menu over a paused game: the next one comes at
    /// the next refresh, as a game frame's would, and the paused game frame
    /// is drawn again with it. It is not left to idle: a GPU that rests for
    /// seconds (NVIDIA drops to its lowest power state) takes a few hundred
    /// ms to ramp up at resume, and the frames drawn meanwhile run late, drop
    /// game time and run the audio dry (docs/play.md, "Frame pacing after a
    /// pause"). With the window hidden and nothing holding the redraws back
    /// (`game_hidden`) they come every `MENU_HEARTBEAT`, or at once on input,
    /// focus or the window showing again. The launcher's idling is
    /// `launcher_idle`.
    fn menu_idle(&mut self, _acted: bool) {
        if self.photo.is_some() {
            return;
        }
        let gap = unseen_gap(self.game_unseen, false).filter(|_| self.menu_paused());
        let now = Instant::now();
        self.idle_wake = gap.map(|g| now + photo::IDLE_POLL.min(g));
        self.idle_redraw_at = gap.map(|g| now + g);
        if !self.menu_paused() {
            self.menu_quiet = 0;
        }
    }

    /// `--record`: tell the recording a player event (`model2::recording::PlayerEvent`'s
    /// text) at the game frame the machine is at. Nothing for a preview, link or
    /// network play (not recorded), or with no `--record`.
    fn rec_event(&mut self, text: String) {
        let frame = self.session.as_ref().filter(|s| !s.preview && s.link.is_none() && s.net.is_none());
        let (Some(r), Some(frame)) = (&mut self.rec, frame.map(|s| s.machine.frames)) else { return };
        r.event(self.started.elapsed().as_secs_f64(), frame, text);
    }

    /// Save what the settings screen still holds for a slider being dragged.
    fn let_slider_go(&mut self) {
        let system = self.menu.system;
        let before = if system { self.settings.system_for("") } else { self.values.clone() };
        let mut values = before.clone();
        if !self.menu.pages.let_go(&mut values, &mut self.joy) {
            return;
        }
        // (The screen is closing: nothing is being dragged any more.)
        self.menu.pages.hide();
        if system {
            self.keep_system_values(values, &before);
        } else if let Some(set) = self.session.as_ref().map(|s| s.game.id) {
            self.keep_values(set, values);
        }
    }

    /// Photo mode's share of a window event: the mouse moves the camera,
    /// but for what is the dock's (`ctx`: the one the dock is drawn in).
    fn photo_pointer(&mut self, event: &WindowEvent, ctx: &egui::Context) {
        if let WindowEvent::CursorMoved { position, .. } = event {
            self.mouse = Some((position.x, position.y));
        }
        // (The dock takes no space of egui's: its rectangle says what is
        // over it, between the cells too.)
        let ppp = f64::from(ctx.pixels_per_point());
        let at = self.mouse.map(|(x, y)| egui::pos2((x / ppp) as f32, (y / ppp) as f32));
        let dock = self.photo.as_ref().map(|m| [m.dock.rect, m.dock.foot]);
        let on_dock = dock.zip(at).is_some_and(|(d, p)| d.iter().flatten().any(|r| r.contains(p)));
        let over_panel = ctx.egui_wants_pointer_input() || on_dock;
        let mine = match event {
            WindowEvent::CursorMoved { .. } => true,
            // A button let go ends its drag wherever the pointer is.
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Released || !over_panel,
            WindowEvent::MouseWheel { .. } => !over_panel,
            _ => false,
        };
        if mine {
            self.photo_mouse(event);
        }
    }

    fn set_menu(&mut self, open: bool) {
        // Closed under the Players page (a pad's Start): the page goes too.
        if !open && self.menu.open {
            if self.players.take().is_some() {
                self.who.cancel_setting();
                self.who.save();
            }
            // (Over a game, closing it all from Controls leaves Players too;
            // over the launcher it is how Controls is left.)
            if !self.launcher.open {
                self.players_held = None;
            }
        }
        if open != self.menu.open {
            self.rec_event(format!("menu {}", if open { "open" } else { "close" }));
        }
        self.menu.open = open;
        // (The next frame is an opening, even if none was drawn while closed.)
        self.menu.closed();
        // A Controls slider closed in the middle of its drag is kept.
        self.let_slider_go();
        // Whatever opens or closes the menu, the settings screen starts afresh.
        self.menu.pages.hide();
        self.menu.pages.close_devices(&mut self.joy);
        // A drag it was closed in the middle of has ended.
        self.settings.hold_writes(false);
        // The Esc menu opening, or a game reset, ends operator mode.
        self.operator = None;
        self.operator_armed = None;
        if !open {
            // (System settings are the launcher's; a Model 3 set's pages
            // its own.)
            self.menu.system = false;
            self.menu.offers = menu::Offers::ALL;
        }
        self.slot_cache = None;
        self.hold_back_inputs();
        self.menu.pad_used = false;
    }

    /// A key the menus and shortcuts left: the game's.
    fn game_key(&mut self, code: KeyCode, pressed: bool, repeat: bool, to_menu: bool) {
        // Pressed under the box over a lost controller, it is not the game's
        // until let go, repeats and all.
        if lost::key_held_back(&mut self.held_back, code, pressed, repeat, self.lost.is_up()) {
            return;
        }
        if self.menu.open || to_menu {
            return;
        }
        if pressed {
            if !repeat {
                self.who.press(players::Who::Desk, Instant::now());
            }
            self.keys.insert(code);
            self.taps.key_press(code);
        } else {
            self.keys.remove(&code);
        }
    }

    /// A mouse button the menus left (0 left, 1 right): the game's.
    fn game_button(&mut self, i: usize, pressed: bool) {
        if pressed && self.lost.is_up() {
            return;
        }
        self.mouse_buttons[i] = pressed;
        if pressed {
            self.who.click(Instant::now());
        }
    }

    /// Keys held would stay pressed otherwise; the pad's Start and Select are
    /// kept from the game until released.
    fn hold_back_inputs(&mut self) {
        self.keys.clear();
        self.taps.clear();
        self.cabinet.steer = Default::default();
        self.gate.menu_changed();
        self.hub.gates_mut().for_each(|g| g.menu_changed());
        self.hub.end_read();
        self.joy.end_read();
        self.pad_nav = pad::PadNav::default();
        self.view_tap = Default::default();
        self.navs.clear();
    }

    /// `--record-tour`: write the tour line the game was played with.
    fn write_tour(&mut self) {
        let (Some(path), Some(r)) = (self.opts.record_tour.clone(), self.tour_rec.take()) else { return };
        if r.frames() == 0 {
            eprintln!("--record-tour: nothing was played, no tour written");
            return;
        }
        let label: String = path
            .file_stem()
            .map_or("recorded".into(), |s| s.to_string_lossy().into_owned())
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect();
        let game = self.session.as_ref().map_or(String::new(), |s| s.game.id.to_string());
        let text = format!(
            "# Recorded by `remodel-play --record-tour` from power-on ({game}); run with\n# remodel --game {game} tour run {label} --tours {}\n{}\n",
            path.display(),
            r.tour(&label)
        );
        match std::fs::write(&path, text) {
            Ok(()) => println!("tour          {} ({} frames, label {label})", path.display(), r.frames()),
            Err(e) => eprintln!("--record-tour: {}: {e}", path.display()),
        }
        if r.missed_gun_aim() {
            eprintln!("--record-tour: this game has a light gun: its aim is not recorded (the trigger is)");
        }
    }

    /// Quit if `--seconds` has run out, reporting the run; true if so.
    fn time_up(&mut self, el: &ActiveEventLoop) -> bool {
        let at_frame = self.opts.frames.is_some_and(|n| {
            self.session
                .as_ref()
                .is_some_and(|s| !s.preview && s.machine.frames >= n && !(s.net.is_some() && self.net_pacer.held()))
        });
        // A scripted network run also stops when its session ends.
        let net_over = self.opts.frames.is_some()
            && self.session.as_ref().is_some_and(|s| s.net.as_ref().is_some_and(|n| n.ended.is_some()));
        let replay_over = self
            .live
            .as_ref()
            .is_some_and(|l| l.done || self.session.as_ref().is_some_and(|s| !s.preview && l.over(s.machine.frames)));
        if !at_frame
            && !net_over
            && !replay_over
            && !self.opts.seconds.is_some_and(|s| self.started.elapsed().as_secs_f64() >= s)
        {
            return false;
        }
        if replay_over {
            self.live_finish();
        }
        log::reason(if replay_over {
            "replay finished"
        } else if at_frame {
            "--frames reached"
        } else if net_over {
            "network session ended"
        } else {
            "--seconds reached"
        });
        // A Model 3 set playing writes the shot as it is left (`quit`).
        if let (Some(path), Some(m)) = (self.opts.shot.clone(), self.m3.as_mut()) {
            m.shoot_at_end(path);
        } else if let Some(path) = self.opts.shot.clone() {
            match self.shot(&path) {
                Ok(()) => println!("shot          {}", path.display()),
                Err(e) => eprintln!("--shot: {e}"),
            }
        }
        if let Some(s) = &mut self.session {
            let hash = s.machine.bus.state_hash();
            let what = if s.preview { "preview" } else { "frames" };
            println!("{what:<14}{}, state hash {hash:016x}", s.machine.frames);
            if let Some(n) = &mut s.net {
                // Where the session stands, as `remodel link-net` prints it, so two players'
                // runs can be compared with `link-run`'s hash for each node.
                println!("node {}        state hash {hash:016x} ({} frames)", n.node, s.machine.frames);
                match n.ended.clone() {
                    Some(e) => println!("net link play ended: {}", n.anon(&e)),
                    None => n.link.linger(s.machine.frames, Duration::from_secs(3)),
                }
                let (st, ss) = (&n.link.stalls, &n.link.sess.stats);
                println!(
                    "net link play stalls {} of {} boundaries ({:.1} ms in all, longest {:.1} ms), D {}, round trip {}, sent {:.1} KB, received {:.1} KB",
                    st.stalls,
                    st.boundaries,
                    st.stall_time.as_secs_f64() * 1e3,
                    st.longest.as_secs_f64() * 1e3,
                    n.delay,
                    n.link.sess.worst_rtt().map_or("?".into(), |r| format!("{r:.2} ms")),
                    ss.bytes_tx as f64 / 1024.0,
                    ss.bytes_rx as f64 / 1024.0
                );
            }
            if let Some(l) = &mut s.link {
                let h = l.combined_hash(&mut s.machine);
                println!("link play     {} machines, combined hash {h:016x} (as `remodel link-run` prints it)", l.n());
                if l.steps > 0 {
                    let ms = |d: Duration| d.as_secs_f64() * 1e3 / l.steps as f64;
                    println!(
                        "link step     {:.2} ms a frame (the machines {:.2} ms at the slowest, the rest the hand-over to their threads, the hub and waiting), {} frames",
                        ms(l.step_total),
                        ms(l.busiest_total),
                        l.steps
                    );
                }
            }
            if let Some(h) = s.history.as_mut().filter(|h| h.taken > 0) {
                let held = h.bytes();
                println!(
                    "photo history {} save states, {:.2} ms each on the game's thread and {:.2} ms to write and pack on its own, {:.1} MB held (a save state is {:.1} MB)",
                    h.taken,
                    h.cost.as_secs_f64() * 1000.0 / h.taken as f64,
                    h.pack_cost().as_secs_f64() * 1000.0 / h.taken as f64,
                    held as f64 / (1 << 20) as f64,
                    h.raw_len() as f64 / (1 << 20) as f64
                );
            }
            if let Some(d) = &s.machine.bus.drive {
                println!("drive board   {}", d.describe());
            }
            if let Some(c) = s.catalogue.take() {
                let ran = s.machine.frames.max(1) as f64;
                let sm = c.finish(&mut s.machine.bus);
                println!(
                    "catalogue     session {}: {} samples ({} dropped), {} entries, {} texture loads; game thread {:.3} ms a frame \
                     (texture watch {:.3}), worker {:.0} ms in all",
                    sm.session,
                    sm.samples,
                    sm.dropped,
                    sm.entries,
                    sm.loads,
                    sm.tick_ms / ran,
                    sm.watch_ms / ran,
                    sm.worker_ms
                );
            }
        }
        self.quit(el);
        true
    }

    /// Ask for the next redraw.
    fn redraw(&mut self) {
        self.waiting = None;
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
    }

    fn quit(&mut self, el: &ActiveEventLoop) {
        self.quitting = true;
        watch::run!(watch::MAIN, "quit: saving and leaving the game");
        log::reason("quit");
        self.settings.hold_writes(false);
        let rumbled = self.ff_test.take().is_some() | self.ff.as_ref().is_some_and(|f| f.is_on());
        self.ff_stop();
        // Wheel force is done with before the window goes (Windows).
        self.wheel().shutdown();
        let stopped = Instant::now();
        self.leave_photo();
        // The picture in flight: drawn, and logged.
        if let Some(g) = &mut self.gpu {
            g.drawer.finish();
        }
        self.take_report();
        self.previews.cancel_all();
        self.close_m3_preview();
        // A Model 3 set playing is left as Back to games leaves it.
        if let Some(m) = self.m3.take() {
            println!("model 3       {}: leaving it, the player is quitting", m.set());
            self.m3_closed(m);
        }
        self.write_tour();
        self.leave_game();
        if let Some(l) = &mut self.stick_log {
            print!("{}", l.summary());
        }
        self.settings.save();
        // gilrs' thread passes the stop on at its next tick (50 ms); on
        // Windows a motor left on would stay on without the player.
        if rumbled {
            std::thread::sleep(ff::STOP_REACHES_PAD.saturating_sub(stopped.elapsed()));
        }
        el.exit();
    }

    /// The last of the run, after the event loop, once: the graphics go, the
    /// logs end.
    fn shut_down(&mut self) {
        if std::mem::replace(&mut self.shut, true) {
            return;
        }
        gpustart::quit();
        watch::run!(watch::MAIN, "shutting down");
        // The draw thread's last picture, the frame log's last lines.
        drop(self.gpu.take());
        if let Some(mut log) = self.frame_log.take() {
            use std::io::Write;
            let _ = log.flush();
        }
        log::finish();
    }
}

/// Give the system back what a closed Model 3 session freed: glibc keeps
/// the memory the session's threads freed in their arenas otherwise, so
/// the launcher after a game held up to twice its own memory.
fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        // SAFETY: glibc's own call, with nothing of ours to check.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// What the process has allocated and not freed, MB (glibc's count of
/// its heap in use, mapped blocks included), to tell memory a session
/// kept from pages the system has not taken back.
fn heap_mb() -> Option<f64> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: glibc's own call (2.33 on), returning a plain struct.
        let m = unsafe { libc::mallinfo2() };
        return Some((m.uordblks + m.hblkhd) as f64 / (1024.0 * 1024.0));
    }
    #[allow(unreachable_code)]
    None
}

/// The process's resident memory (MB), where the system says it (Linux):
/// in all, and the part shared with others (the GPU driver's swapchain
/// images are there).
fn resident_mb() -> Option<(f64, f64)> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let mb = |key: &str| -> Option<f64> {
        let kb: f64 =
            status.lines().find_map(|l| l.strip_prefix(key))?.trim().trim_end_matches("kB").trim().parse().ok()?;
        Some(kb / 1024.0)
    };
    Some((mb("VmRSS:")?, mb("RssShmem:").unwrap_or(0.0)))
}

/// The memory after a Model 3 session for its "ended" line: resident (of
/// it shared, and the heap in use), or nothing where it isn't known.
/// `make m3-leak-check` reads it.
fn memory_said() -> String {
    match (resident_mb(), heap_mb()) {
        (Some((all, shared)), Some(heap)) => {
            format!(" ({all:.0} MB resident: {heap:.1} MB heap, {shared:.0} MB shared)")
        }
        (Some((all, _)), None) => format!(" ({all:.0} MB resident)"),
        _ => String::new(),
    }
}

/// Who plays as kept between runs, with the controllers that are connected now
/// sighted (a kept one is its player's again).
fn known_players(gil: Option<&Gilrs>, joy: &joy::Joy) -> players::Players<gilrs::GamepadId> {
    let mut who = players::Players::load();
    let pads = gil.into_iter().flat_map(|g| g.gamepads());
    who.sight_all(pads.map(|(id, p)| (id, players::pad_key(&p), players::pad_detail(&p), joy.names(id, &p))).collect());
    who.settle_arrivals();
    who
}

/// Say on the Players screen (and in the log) what a controller's press did.
fn say_joined(name: &str, player: usize) {
    println!("players       {name} is player {}", player + 1);
}

/// Where a pad event comes from: the player's own (scripted `--nav`), or a pad.
#[derive(Clone, Copy)]
enum Src {
    Player,
    Pad(gilrs::GamepadId),
}

/// What `players::Players` is asked about (`players::Ctx`), held.
#[derive(Clone)]
struct Seating {
    kind: romset::Cabinet,
    players: usize,
    rigs: Vec<Vec<gilrs::GamepadId>>,
    claimed: Vec<gilrs::GamepadId>,
    applies: bool,
}

impl Seating {
    fn ctx(&self) -> players::Ctx<'_, gilrs::GamepadId> {
        players::Ctx {
            kind: self.kind,
            players: self.players,
            rigs: &self.rigs,
            claimed: &self.claimed,
            applies: self.applies,
        }
    }

    /// `game` (either board's) with `bindings`, on `machines` linked ones or
    /// its own cabinet.
    fn new(
        game: romset::catalogue::Entry,
        machines: Option<usize>,
        bindings: Option<&romset::Bindings>,
        gil: Option<&Gilrs>,
        joy: &joy::Joy,
        claimed: &[gilrs::GamepadId],
    ) -> Seating {
        let ids: Vec<gilrs::GamepadId> = gil.into_iter().flat_map(|g| g.gamepads()).map(|g| g.0).collect();
        let pad = |i: &joy::source::Id| ids.iter().copied().find(|&id| usize::from(id) == *i);
        let rigs = bindings.map_or_else(Vec::new, |b| joy.rigs(b));
        Seating {
            kind: game.cabinet,
            players: machines.unwrap_or_else(|| library::offers(&game).players),
            rigs: rigs.iter().map(|r| r.iter().filter_map(pad).collect()).collect(),
            claimed: claimed.to_vec(),
            applies: true,
        }
    }

    /// The running session's. A network game has one player here, this
    /// machine's; in a preview or a scripted run everything is player 1.
    fn of(s: &Session, gil: Option<&Gilrs>, joy: &joy::Joy, claimed: &[gilrs::GamepadId]) -> Seating {
        let machines = s.link.as_ref().map(|l| l.n());
        let game = romset::catalogue::Entry::model2(s.game);
        let mut seating = Seating::new(game, machines, Some(&s.bindings), gil, joy, claimed);
        if s.net.is_some() {
            seating.players = 1;
        }
        seating.applies = !(s.preview || s.script.is_some() && (s.link.is_none() || s.net.is_some()));
        seating
    }
}

/// Link play's tags for `session` laid out as `lv` (None without link play).
fn link_ui(
    session: Option<&Session>,
    who: &players::Players<gilrs::GamepadId>,
    seating: &Seating,
    lv: Option<&LinkView>,
) -> Option<linktags::Tags> {
    let s = session?;
    let (l, v) = (s.link.as_ref()?, lv?);
    let at = |&(v, o): &(model2::video::View, (u32, u32))| [o.0 as f32, o.1 as f32, v.width as f32, v.height as f32];
    Some(linktags::Tags {
        cells: v.cells.clone(),
        pictures: v.views.iter().map(at).collect(),
        empty: v.empty,
        seats: linktags::seats(l.n(), who, &seating.ctx()),
        title: s.game.title.to_string(),
    })
}

/// `player`'s crosshair, with its number when `numbered`. Nothing is painted
/// outside `inside` (the picture, with a gun border round it).
fn draw_crosshair(
    ctx: &egui::Context,
    sights: &sight::Sights,
    at: egui::Pos2,
    (player, numbered): (usize, bool),
    inside: Option<egui::Rect>,
) {
    let mut painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("crosshair")));
    if let Some(inside) = inside {
        painter.set_clip_rect(inside);
    }
    sights.paint(&painter, at, player, numbered, inside);
}

/// Draw egui over `target` (`size` pixels, at `ppp` pixels per point, else
/// the window's scaling), building the UI with `ui`; returns what it
/// returned. `clear` clears to black first (no game under it).
/// Print's ground behind a start: the one its Showcase stands on, in the inks
/// of the game's `kind`, `floor` its phase, drift and offset.
fn print_start(
    size: [u32; 2],
    ppp: f32,
    kind: romset::Kind,
    on: bool,
    (phase, drift, offset): (f32, f32, f32),
) -> backdrop::Params {
    let window = egui::vec2(size[0] as f32, size[1] as f32) / ppp;
    let screen = stage::of(window);
    backdrop::Params {
        size: size.map(|v| v as f32),
        horizon: (screen.top() + 0.661 * screen.height()) / window.y,
        scale: ppp * launcher::layout(screen).u,
        phase,
        drift,
        offset,
        level: f32::from(u8::from(on)),
        ink: Some(backdrop::Ink { colours: horizon::roles(&look::pal(), Some(kind), false), shift: 0.0 }),
        ..Default::default()
    }
}

/// A start's cover at one redraw ([`start_cover`]): how it looks, its picture
/// (the art, where it is, its strength), its words, and the horizon behind it.
struct StartCover {
    look: starting::Look,
    art: Option<(kit::cover::Art, egui::Rect, f32)>,
    words: String,
    ground: Option<egui::TextureId>,
}

/// The start's cover for this redraw, either board's (over a Model 2 game's start, in
/// the game's redraw; over a Model 3 set's, `Play::m3_redraw`): at `(secs, frames,
/// reduced)`, the game `frames` in, `picture_at` where the game's picture is; the
/// horizon behind a held one drawn into `g.ground` (freed when not wanted). None, and
/// `starting` emptied, once it has lifted.
fn start_cover(
    g: &mut Gpu,
    starting: &mut Option<starting::Starting>,
    floor: &horizon::Horizon,
    setting: horizon::Setting,
    (secs, frames, reduced): (f64, u64, bool),
    picture_at: egui::Rect,
) -> Option<StartCover> {
    let ppp = g.window.scale_factor() as f32;
    let window =
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(g.config.width as f32, g.config.height as f32) / ppp);
    let cover = starting.as_mut().and_then(|w| {
        let look = w.cover.at(secs, frames, reduced)?;
        let aspect = w.picture.as_ref().map_or(4.0 / 3.0, |p| p.art.aspect);
        // A held start stands clear of its words, and one from the
        // launcher is there already; any other goes to where the game is.
        let to = if w.cover.rests() { kit::cover::rest(window, aspect) } else { picture_at };
        // (With nothing to grow from, it is simply there.)
        let from = if w.from == egui::Rect::ZERO { to } else { w.from };
        let at = kit::cover::between(from, to, look.grow);
        let art = w.picture.as_ref().map(|p| (p.art, at, look.art));
        Some((look, art, w.words.clone(), w.kind, w.cover.age(secs)))
    });
    if cover.is_none() {
        *starting = None;
    }
    // The horizon behind a held start, rushing towards the player.
    let held = starting.as_ref().is_some_and(|w| w.cover.holds_back());
    let printed = look::variants().floor_dots;
    let wanted = printed || (held && setting != horizon::Setting::Off);
    let ground = cover.as_ref().filter(|_| wanted).map(|(look, _, _, kind, age)| {
        let moves = !reduced && setting == horizon::Setting::Moving;
        if printed {
            // Print's goes on from the launcher's, in the game's inks.
            let size = [g.config.width, g.config.height];
            let (phase, drift) = floor.on(secs, moves);
            let on = setting != horizon::Setting::Off;
            return start_ground(g, &print_start(size, ppp, *kind, on, (phase, drift, floor.offset)));
        }
        let (phase, flash) = if moves {
            let rush = age * 2.2 + 3.0 * f64::from(look.grow);
            (rush.fract() as f32, 0.45 * (look.grow * std::f32::consts::PI).sin())
        } else {
            (0.0, 0.0)
        };
        let params = backdrop::Params {
            size: [g.config.width as f32, g.config.height as f32],
            horizon: 0.72,
            scale: ppp * launcher::layout(window).u,
            phase,
            level: 1.0,
            tint: horizon::tint_of(Some(*kind)),
            flash,
            ..Default::default()
        };
        start_ground(g, &params)
    });
    if ground.is_none() {
        if let Some(t) = g.ground.take() {
            g.drawer.core().egui.free_texture(&t.id);
        }
    }
    cover.map(|(look, art, words, ..)| StartCover { look, art, words, ground })
}

/// Paint the start's cover ([`start_cover`]) over the game, under the menu.
fn paint_start_cover(ctx: &egui::Context, c: &StartCover) {
    let words = kit::cover::Words { text: &c.words, strength: c.look.words, line: c.look.line };
    kit::cover::paint(ctx, c.ground, c.look.veil, c.art, Some(words));
    ctx.request_repaint();
}

/// The backdrop drawn into a window-sized picture, for egui to lay over the
/// game (kept in `g.ground` while it is wanted).
fn start_ground(g: &mut Gpu, params: &backdrop::Params) -> egui::TextureId {
    let kept = g.ground.take();
    let t = ground_target(g, kept, "start horizon");
    let core = g.drawer.core();
    core.backdrop.draw(core.renderer.device(), core.renderer.queue(), &t.view, params);
    let id = t.id;
    g.ground = Some(t);
    id
}

/// The quiet printed ground as a window-sized picture, drawn only when what
/// it is drawn from changes (kept in `g.scene`).
fn scene_ground(g: &mut Gpu, params: &backdrop::Params) -> egui::TextureId {
    let of = params.bytes();
    let (kept, was) = match g.scene.take() {
        Some((t, was)) => (Some(t), was),
        None => (None, Vec::new()),
    };
    let same = kept.as_ref().is_some_and(|t| t.size == [g.config.width, g.config.height]) && was == of;
    let t = ground_target(g, kept, "quiet ground");
    if !same {
        let core = g.drawer.core();
        core.backdrop.draw(core.renderer.device(), core.renderer.queue(), &t.view, params);
    }
    let id = t.id;
    g.scene = Some((t, of));
    id
}

/// `kept` if it is the window's size, else a new picture that size for egui.
fn ground_target(g: &mut Gpu, kept: Option<PreviewTarget>, label: &str) -> PreviewTarget {
    let [w, h] = [g.config.width, g.config.height];
    let format = g.config.format;
    let core = g.drawer.core();
    if let Some(t) = kept {
        if t.size == [w, h] {
            return t;
        }
        core.egui.free_texture(&t.id);
    }
    let texture = core.renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let id = core.egui.register_native_texture(core.renderer.device(), &view, wgpu::FilterMode::Linear);
    PreviewTarget { texture, view, id, size: [w, h] }
}

/// The menu's sound for a press.
fn menu_cue_of(navs: &[launcher::Nav]) -> Option<menusound::Cue> {
    use launcher::Nav;
    use menusound::Cue;
    navs.iter().find_map(|n| match n {
        Nav::Left | Nav::Right | Nav::Up | Nav::Down => Some(Cue::Move),
        Nav::PrevGroup | Nav::NextGroup | Nav::PrevFilter | Nav::NextFilter => Some(Cue::Section),
        Nav::Accept => Some(Cue::Select),
        Nav::Back | Nav::View => Some(Cue::Back),
        _ => None,
    })
}

/// The same for the keys pressed this frame.
fn typed_cue(ctx: &egui::Context) -> Option<menusound::Cue> {
    use egui::Key;
    let keys = [
        (Key::ArrowUp, launcher::Nav::Up),
        (Key::ArrowDown, launcher::Nav::Down),
        (Key::ArrowLeft, launcher::Nav::Left),
        (Key::ArrowRight, launcher::Nav::Right),
        (Key::Enter, launcher::Nav::Accept),
        (Key::Escape, launcher::Nav::Back),
        (Key::Q, launcher::Nav::PrevGroup),
        (Key::E, launcher::Nav::NextGroup),
    ];
    let navs: Vec<_> = ctx.input(|i| keys.iter().filter(|(k, _)| i.key_pressed(*k)).map(|(_, n)| *n).collect());
    menu_cue_of(&navs)
}

const PLACE_KEPT: &str = "Your place is kept";

/// The whole of a texture.
fn whole_uv() -> egui::Rect {
    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0))
}

/// Where the game's picture lies in the window, in points.
fn game_rect(origin: (u32, u32), view: model2::video::View, ppp: f32) -> egui::Rect {
    let at = egui::pos2(origin.0 as f32, origin.1 as f32) / ppp;
    egui::Rect::from_min_size(at, egui::vec2(view.width as f32, view.height as f32) / ppp)
}

fn draw_overlay<T: Default>(
    g: &mut Gpu,
    target: &wgpu::TextureView,
    clear: bool,
    size: [u32; 2],
    ppp: Option<f32>,
    ui: impl FnMut(&egui::Context) -> T,
) -> T {
    let (paint, result) = run_overlay(g, clear, size, ppp, ui);
    draw::paint_overlay(g.drawer.core(), &paint, target);
    result
}

/// Lay the overlay out (`ui`) for a `size` pixel target at `ppp` pixels a
/// point (None: the window's) and tessellate it, to paint with
/// `draw::paint_overlay` (`clear`: over nothing).
fn run_overlay<T: Default>(
    g: &mut Gpu,
    clear: bool,
    size: [u32; 2],
    ppp: Option<f32>,
    mut ui: impl FnMut(&egui::Context) -> T,
) -> (draw::OverlayPaint, T) {
    let o = &mut g.overlay;
    let ppp = ppp.unwrap_or(g.window.scale_factor() as f32);
    let (paint, result, repaint) =
        draw::lay_out(&o.ctx, &mut o.state, &g.window, clear, size, ppp, o.stage, |ctx| ui(ctx));
    o.repaint = repaint;
    (paint, result)
}

/// A network game's machine as its pacer (`linknet::NetPacer`) drives it: this player's
/// inputs and the frame, then the boundary and what follows a frame (the sound).
struct NetFrames<'a>(&'a mut Play);

impl NetFrames<'_> {
    fn net(&mut self) -> &mut netplay::NetPlay {
        self.0.session.as_mut().and_then(|s| s.net.as_mut()).expect("a network game")
    }
}

impl linknet::Runner for NetFrames<'_> {
    type Error = i960::cpu::Stop;

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn frames(&self) -> u64 {
        self.0.session.as_ref().map_or(0, |s| s.machine.frames)
    }

    fn run_frame(&mut self) -> Result<(), Self::Error> {
        let app = &mut *self.0;
        app.apply_inputs();
        let s = app.session.as_mut().expect("a network game");
        Play::before_frame(s);
        s.machine.run_slice(u64::MAX)?;
        Ok(())
    }

    fn boundary(&mut self) -> linknet::Pass {
        let s = self.0.session.as_mut().expect("a network game");
        let n = s.net.as_mut().expect("a network game");
        if !n.boundary(&mut s.machine) {
            return match n.link.sess.end.clone() {
                Some(e) => linknet::Pass::End(e),
                None => linknet::Pass::Held,
            };
        }
        self.0.after_frame();
        linknet::Pass::Done
    }

    fn pump(&mut self) {
        self.net().pump();
    }

    fn keepalive(&mut self) {
        self.net().keepalive();
    }

    fn take_slip(&mut self) -> Option<Duration> {
        let frames = self.frames();
        let n = self.net();
        // (`net_phase`: test only, the schedule moves that much later once.)
        let phase = Some(net_phase()).filter(|p| frames == NET_PHASE_FRAME && !p.is_zero());
        // Early by a steady amount: move the schedule later by it, so the machine stops
        // waiting at every boundary (`pacing::Slip`; no frame is dropped).
        let slip = n.take_slip().inspect(|d| {
            println!(
                "net link play: schedule moved {:.1} ms later (a steady wait at the boundaries; {:.1} ms in all)",
                d.as_secs_f64() * 1000.0,
                n.slipped_total().as_secs_f64() * 1000.0
            );
        });
        match (phase, slip) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or_default() + b.unwrap_or_default()),
        }
    }
}

/// A call to the event loop: the draw thread's (`next_start`), a stop
/// signal's, or a Model 3 session's threads' (with the session's count,
/// `Play::m3_count`).
#[derive(Debug, Clone, Copy)]
enum Wake {
    Draw,
    M3(u64, m3::Wake),
}

/// Asked to stop by a signal (SIGTERM, SIGINT, SIGHUP; on Windows Ctrl-C or
/// the console closing): Steam's Exit game, a front-end, a terminal's
/// Ctrl-C. The event loop then quits as Quit reModel does, keeping the
/// EEPROM and a resume state; a second signal ends the process at once.
static STOP_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Install the stop handler: it sets [`STOP_ASKED`] and wakes the loop.
fn on_stop_signal(proxy: winit::event_loop::EventLoopProxy<Wake>) {
    let set = ctrlc::set_handler(move || {
        if STOP_ASKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            wheel_force::stop_all();
            std::process::exit(130);
        }
        let _ = proxy.send_event(Wake::Draw);
    });
    if let Err(e) = set {
        eprintln!("can't catch stop signals ({e}): stopping by signal won't save");
    }
}

/// What a graphics start brings up.
struct Opened {
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
    /// The timestamp-query features switched on (`--perf-log`).
    timing: wgpu::Features,
}

/// What `game` is drawn with: the settings', without a screen filter that
/// was too slow (`tooslow`).
fn game_quality(values: &GameSettings, temporal: bool, pages: &pages::Pages, game: &romset::Game) -> gpu::Quality {
    let mut q = values.quality_for(temporal, game);
    if pages.is_slow(q.filter.filter) {
        q.filter = gpu::ScreenFilter::OFF;
    }
    q
}

/// Bring up the graphics: for each candidate API in turn (`gpustart`),
/// the instance, the surface, an adapter that can present to it, and the
/// device. An error at any step (no adapter, a refused device) is logged
/// with what is tried next, and the next API is tried in this process; a
/// crash is for `gpustart`'s probe and its next-start fallback. Stops the
/// player with every attempt listed when none works.
fn open_gpu(el: &ActiveEventLoop, window: &Arc<Window>, perf_log: bool) -> Opened {
    try_open_gpu(el, window, perf_log).unwrap_or_else(|msg| panic!("{msg}"))
}

/// [`open_gpu`], with every attempt listed as the error.
fn try_open_gpu(el: &ActiveEventLoop, window: &Arc<Window>, perf_log: bool) -> Result<Opened, String> {
    // None: `--gpu-backend` or `WGPU_BACKEND` names the API, which is then
    // the only one.
    let list: Vec<Option<gpustart::Backend>> = match gpustart::candidates() {
        Some(v) => v.into_iter().map(Some).collect(),
        None => vec![None],
    };
    for (i, &api) in list.iter().enumerate() {
        let next = list.get(i + 1).copied().flatten();
        let fail = |why: String| gpustart::failed(api, &why, next);
        gpustart::step("graphics instance", api);
        log::step(&format!(
            "graphics instance (backends {})",
            api.map_or_else(
                || std::env::var("WGPU_BACKEND").unwrap_or_else(|_| "default for this system".into()),
                |b| b.name().to_string()
            )
        ));
        let instance = gpustart::instance(api, Box::new(el.owned_display_handle()));
        gpustart::step("graphics surface", api);
        log::step("graphics surface");
        let surface = match instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                fail(format!("can't make a surface for this window ({e})"));
                continue;
            }
        };
        gpustart::step("graphics adapter", api);
        log::step("graphics adapter");
        let found = if gpustart::test_no_adapter(api) {
            Err("no adapter (REMODEL_TEST_NO_ADAPTER)".to_string())
        } else {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            }))
            .map_err(|e| format!("no adapter for this window ({e})"))
        };
        let adapter = match found {
            Ok(a) => a,
            Err(e) => {
                fail(e);
                continue;
            }
        };
        if surface.get_default_config(&adapter, 1, 1).is_none() {
            fail(format!("{} can't present to this window (no surface configuration)", gpu::adapter_name(&adapter)));
            continue;
        }
        let name = gpu::adapter_name(&adapter);
        gpustart::step("graphics device", gpustart::Backend::from_wgpu(adapter.get_info().backend));
        log::step(&format!("graphics device ({name}, {:?} backend)", adapter.get_info().backend));
        // `--perf-log`: timestamp queries for the GPU's time per frame
        // (`gputime`), where the adapter has them.
        // The screen filters' own time is measured too (the too-slow rule,
        // `tooslow`), so the queries are asked for whether or not the
        // whole frame's time is wanted.
        let timing = {
            let have = gputime::available(&adapter);
            if have.is_empty() && perf_log {
                perf::emit_setup("gpu time      not available: the adapter lacks timestamp queries (inside encoders)");
            }
            have
        };
        let request = |timing: wgpu::Features| {
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("remodel"),
                required_limits: gpu::limits(&adapter),
                required_features: gpu::features(&adapter) | timing,
                // Blocks of 4 to 8 MB for the small things; a larger texture
                // gets a block of its own, its size exactly. (The default holds
                // 192 MB in blocks of 128 and 64 MB before the first texture,
                // and `MemoryUsage`'s 8 to 64 MB blocks hold up to one more
                // each of what doesn't fill them.)
                memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: (4 << 20)..(8 << 20) },
                ..Default::default()
            }))
        };
        // (A driver may list the queries and not open a device with them.)
        let mut timing = timing;
        let device = request(timing).or_else(|e| {
            if timing.is_empty() {
                return Err(e);
            }
            eprintln!("warning: no device with timestamp queries ({e}); trying without");
            timing = wgpu::Features::empty();
            request(timing)
        });
        match device {
            Ok((device, queue)) => {
                gpustart::worked(&adapter.get_info());
                return Ok(Opened { surface, adapter, device, queue, name, timing });
            }
            Err(e) => fail(format!("{name}: the device was refused ({e})")),
        }
    }
    Err(gpustart::exhausted())
}

impl ApplicationHandler<Wake> for Play {
    /// `--seconds` is checked here as well as on redraws, and the loop set
    /// to wake at the limit: a hidden window may get almost no redraws
    /// (about one a second on Wayland). Without `--seconds` the loop keeps
    /// winit's default (wait for events), so pacing is unchanged.
    /// Waiting for the draw thread (`next_start`): redraw at the time set,
    /// unless it wakes the loop first.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        watch::run!(watch::MAIN, "event loop housekeeping");
        self.poll_scan();
        // A fallback API got a picture on screen: keep it.
        if let Some(b) = gpustart::take_save() {
            println!("gpu           {} works; saved as gpu_backend in play-settings.txt", b.name());
            self.settings.gpu_backend = Some(b);
            self.settings.save();
        }
        if let Some(e) = self.settings.save_failure() {
            self.menu.error(format!("Settings not saved: {e}"));
        }
        // However this returns, the loop waits next: a hang if a game or the
        // launcher is up and focused and the wait goes on.
        struct Park(bool);
        impl Drop for Park {
            fn drop(&mut self) {
                watch::main_parked(self.0);
            }
        }
        let _park = Park(self.focused && !self.launcher_rested && self.idle_wake.is_none() && self.gpu.is_some());
        static STOPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if STOP_ASKED.load(std::sync::atomic::Ordering::SeqCst)
            && !STOPPED.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            println!("stop signal: quitting");
            log::reason("stop signal");
            self.quit(el);
            return;
        }
        if self.draw_failures_in_row >= DRAW_FAILURES_TO_QUIT {
            eprintln!("draw failed {} times in a row: quitting", self.draw_failures_in_row);
            log::reason("drawing failed repeatedly");
            self.draw_failures_in_row = 0;
            self.quit(el);
            return;
        }
        // `--fast`: run the game here, not on redraws (a hidden window gets
        // about one a second), and draw nothing.
        if self.opts.fast && self.gpu.is_some() && self.m3.is_none() {
            if !self.time_up(el) {
                self.fast_frame();
                el.set_control_flow(ControlFlow::Poll);
            }
            return;
        }
        if let Some(s) = self.opts.seconds {
            if self.time_up(el) {
                return;
            }
            el.set_control_flow(ControlFlow::WaitUntil(self.started + Duration::from_secs_f64(s)));
        } else {
            el.set_control_flow(ControlFlow::Wait);
        }
        // A Model 3 set: its threads wake the loop (`user_event`).
        if self.m3.is_some() {
            return;
        }
        if let Some(at) = self.waiting {
            if Instant::now() >= at {
                self.redraw();
            } else if self.opts.seconds.is_none_or(|s| at < self.started + Duration::from_secs_f64(s)) {
                el.set_control_flow(ControlFlow::WaitUntil(at));
            }
        }
        // Photo mode or the menu, idle: the next redraw at its time
        // (gamepads are read on redraws), or at once if it has closed.
        if let Some(at) = self.idle_wake {
            let now = Instant::now();
            if !self.can_idle() || self.idle_redraw_at.is_some_and(|t| now >= t) {
                self.idle_wake = None;
                self.redraw();
            } else if now >= at {
                let before = self.pad_events;
                self.poll_pads();
                if self.pad_events != before || !self.can_idle() {
                    self.idle_wake = None;
                    self.redraw();
                } else {
                    self.idle_wake = Some(now + photo::IDLE_POLL);
                }
            }
        }
        if let Some(at) = self.idle_wake.map(|w| self.idle_redraw_at.map_or(w, |t| w.min(t))) {
            if match el.control_flow() {
                ControlFlow::WaitUntil(t) => at < t,
                ControlFlow::Wait => true,
                ControlFlow::Poll => false,
            } {
                el.set_control_flow(ControlFlow::WaitUntil(at));
            }
        }
        // A network game's frames run here, on its pacer's timer, not on redraws: a held
        // boundary is tried again within a millisecond, the session is pumped every 2 ms
        // (acknowledgements and pings on time), and a window that redraws seldom (a hidden one,
        // a compositor that slows down) still makes its frames. (A timer, not a spin: the loop
        // sleeps between.)
        if self.session.as_ref().is_some_and(|s| !s.preview && s.net.is_some()) {
            let at = match self.net_wake_at {
                Some(at) if Instant::now() < at => Some(at),
                _ => {
                    let t0 = Instant::now();
                    let at = self.net_wake();
                    self.stats.emulating += t0.elapsed();
                    at
                }
            };
            if let Some(at) = at {
                let at = at.max(Instant::now());
                let sooner = match el.control_flow() {
                    ControlFlow::WaitUntil(t) => at < t,
                    ControlFlow::Wait => true,
                    ControlFlow::Poll => false,
                };
                if sooner {
                    el.set_control_flow(ControlFlow::WaitUntil(at));
                }
            }
        }
        // Rumble with no game frame to end it (a network game that waits, a hidden window)
        // stops on this timer.
        if let Some(at) = self.ff.as_mut().and_then(|f| f.watch(Instant::now())) {
            let sooner = match el.control_flow() {
                ControlFlow::WaitUntil(t) => at < t,
                ControlFlow::Wait => true,
                ControlFlow::Poll => false,
            };
            if sooner {
                el.set_control_flow(ControlFlow::WaitUntil(at));
            }
        }
    }

    /// The loop ends: after [`Play::quit`], with nothing left to do, or
    /// because the system ends it. On macOS that is Cmd+Q, the Dock's Quit
    /// and logging out: the process ends when this returns, not after the
    /// event loop in `main`. The game first, as there may be little time.
    fn exiting(&mut self, el: &ActiveEventLoop) {
        if self.quitting {
            return;
        }
        log::reason("ended by the system");
        // (Before the picture, which waits for the GPU.)
        self.ff_stop();
        let picture = self.place_picture();
        self.playtime.stop();
        if let Some(s) = &mut self.session {
            s.save_eeprom();
            self.place_kept = s.save_resume_with(picture);
            self.kept = true;
        }
        self.quit(el);
        self.shut_down();
    }

    fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
        match wake {
            Wake::Draw => {
                watch::run!(watch::MAIN, "draw thread wake");
                if self.waiting.is_some() {
                    self.redraw();
                }
            }
            // A Model 3 session's frame (a wake of one closed is dropped).
            Wake::M3(n, w) if n == self.m3_count && self.m3.is_some() => {
                watch::run!(watch::MAIN, "model 3 wake");
                let nav = self.due_nav();
                self.ff_housekeeping();
                let held = self.start_held();
                let Some(m) = self.m3.as_mut() else { return };
                // The set reads its own pads: told whether a press would lift the start,
                // and asked whether one did (`starting::Lift`).
                m.start_held = held;
                let done = m.user_event(w, self.gilrs.as_mut(), nav);
                let lifted = std::mem::take(&mut m.start_lifted);
                let forget = std::mem::take(&mut m.forget_played);
                let (set, ran, paused) = (m.set().to_string(), m.ran_on(), m.over_a_pause());
                if forget {
                    self.playtime.forget(&set);
                }
                // As a Model 2 game's (`count_play`).
                match ran {
                    Some(true) => self.playtime.ran(&set, Instant::now()),
                    Some(false) if !paused => {}
                    _ => self.playtime.stop(),
                }
                if lifted {
                    self.skip_start();
                }
                self.report_tick();
                if done {
                    self.end_m3(el);
                } else {
                    self.m3_ff();
                }
            }
            Wake::M3(..) => {}
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("reModel")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(stage::SMALLEST.0, stage::SMALLEST.1))
            .with_fullscreen(self.settings.fullscreen.then_some(Fullscreen::Borderless(None)));
        // The app id (Wayland) and class (X11) the desktop entry names
        // (`make install-desktop`), so the window gets its icon.
        #[cfg(all(unix, not(target_os = "macos")))]
        let attrs = {
            use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
            let attrs = WindowAttributesExtWayland::with_name(attrs, "remodel", "remodel");
            WindowAttributesExtX11::with_name(attrs, "remodel", "remodel")
        };
        log::step("window");
        let window = Arc::new(el.create_window(attrs).expect("create window"));
        wheel_force::set_window(&window);
        let Opened { surface, adapter, device, queue, name, timing } = open_gpu(el, &window, self.opts.perf_log);
        let max_msaa = gpu::max_msaa(&adapter);
        let size = window.inner_size();
        let mut config =
            surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).expect("surface config");
        // Colours are already display values: present without sRGB encoding.
        let caps = surface.get_capabilities(&adapter);
        let formats = caps.formats;
        config.format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|f| formats.contains(f))
            .unwrap_or(config.format.remove_srgb_suffix());
        config.present_mode = wgpu::PresentMode::AutoVsync;
        // For profiling a window nobody sees (the compositor sends a hidden
        // window one redraw a second under vsync), or telling a slow
        // compositor from a slow GPU: `--present fifo|mailbox|immediate`
        // (or REMODEL_PRESENT, which the flag overrides), where offered
        // (docs/play.md, "Profiling").
        let asked = self.opts.present.clone().or_else(|| std::env::var("REMODEL_PRESENT").ok());
        let wanted = match asked.as_deref() {
            Some("immediate") => Some(wgpu::PresentMode::Immediate),
            Some("mailbox") => Some(wgpu::PresentMode::Mailbox),
            Some("fifo") => Some(wgpu::PresentMode::Fifo),
            // A bounded run (`--frames`) is a check or a measurement, not
            // for watching: mailbox, which a window nobody sees can't stall
            // (vsynced, it gets about a frame a second).
            _ if self.opts.frames.is_some() => Some(wgpu::PresentMode::Mailbox),
            // Variable refresh: plain vsync, which the display's refresh follows.
            _ if self.vrr_on() => Some(wgpu::PresentMode::Fifo),
            _ => None,
        };
        let unpaced = wanted.filter(|m| caps.present_modes.contains(m));
        if let (Some(w), None) = (wanted, unpaced) {
            perf::emit_setup(&format!(
                "present       {w:?} is not offered ({:?}); using the automatic mode",
                caps.present_modes
            ));
        }
        if let Some(m) = unpaced {
            config.present_mode = m;
        }
        // `--frame-log` reads each picture back.
        // The surround pass copies the picture out of the surface.
        // (Only with a spill on: Art, Off and a plain window do not copy.)
        let copy_src_offered = caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
        if self.opts.frame_log.is_some() || (copy_src_offered && self.surround_mode().spill()) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
            // Held as a job that reads the picture holds it, so the first frame's
            // sync does not take it off to put it back on a moment later.
            self.copy_hold = 120;
        }
        log::step("graphics surface setup");
        surface.configure(&device, &config);
        // What AutoVsync resolves to (wgpu: FIFO relaxed if the surface
        // offers it, else FIFO), with the modes on offer, for slowdown
        // reports (docs/play.md).
        let mode = if let Some(m) = unpaced {
            m
        } else if caps.present_modes.contains(&wgpu::PresentMode::FifoRelaxed) {
            wgpu::PresentMode::FifoRelaxed
        } else {
            wgpu::PresentMode::Fifo
        };
        println!(
            "gpu           {name}; present {mode:?} (offered {:?}), frame latency {}, {:?}",
            caps.present_modes, config.desired_maximum_frame_latency, config.format
        );
        if self.opts.perf_log {
            // wgpu 30 doesn't say how many images the swapchain got; on
            // Vulkan it asks for frame latency + 1, within the surface's range.
            perf::emit_setup(&format!(
                "surface       {mode:?}, frame latency {} (swapchain images: not reported by wgpu; Vulkan asks for {}, \
                 within the surface's range), {}x{}, {}{}",
                config.desired_maximum_frame_latency,
                config.desired_maximum_frame_latency + 1,
                config.width,
                config.height,
                if window.fullscreen().is_some() { "fullscreen" } else { "windowed" },
                if timing.is_empty() { "; no GPU timing" } else { "; GPU timing on" },
            ));
        }
        let info = adapter.get_info();
        {
            let mut f = report::facts();
            f.gpu_name = info.name.clone();
            f.gpu_backend = format!("{:?}", info.backend);
            f.gpu_type = format!("{:?}", info.device_type);
            f.gpu_driver = info.driver.clone();
            f.gpu_driver_info = info.driver_info.clone();
            f.gpu_ids = format!("vendor {:#06x}, device {:#06x}", info.vendor, info.device);
            f.present = format!(
                "{mode:?} (offered {:?}), frame latency {}, {:?}",
                caps.present_modes, config.desired_maximum_frame_latency, config.format
            );
        }
        println!(
            "gpu driver    {:?} backend, {:?}, driver \"{}\" {}{}",
            info.backend,
            info.device_type,
            info.driver,
            info.driver_info,
            if info.device_type == wgpu::DeviceType::Cpu { " (software renderer)" } else { "" }
        );
        log::step("graphics renderer");
        let ctx = egui::Context::default();
        theme::install(&ctx);
        theme::set_look(&ctx, self.settings.look);
        self.launcher.set_look(self.settings.look);
        kit::motion::set_reduced(&ctx, self.settings.motion.reduced(kit::motion::system_reduced));
        let state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui = egui_wgpu::Renderer::new(&device, config.format, Default::default());
        let backdrop = backdrop::Backdrop::new(&device, config.format);
        let surround = surround_gpu::Surround::new(&device, config.format);
        let mut renderer = gpu::Renderer::from_device(device, queue, name);
        renderer.set_max_msaa(max_msaa);
        self.max_anisotropy = gpu::max_anisotropy(&adapter);
        renderer.set_max_anisotropy(self.max_anisotropy);
        // `from_device` assumes it; the GL fallback may not have it.
        self.temporal_supported = gpu::temporal_supported(&adapter);
        renderer.set_temporal_supported(self.temporal_supported);
        if !self.temporal_supported {
            println!("temporal AA   not on this GPU (no 16-bit float targets)");
        }
        let (view, origin) = self.fit(config.width, config.height);
        // Redraws drive everything; Wayland sends none until asked.
        window.request_redraw();
        let refresh = refresh_hz(&window).or(self.opts.more.refresh);
        // Not before the monitor is known (Wayland says only after the first
        // resize): `resize` prints it then.
        if window.current_monitor().is_some() {
            self.display = describe_display(&window);
            println!(
                "display       {}; window {}x{}{}",
                self.display,
                config.width,
                config.height,
                if window.fullscreen().is_some() { ", fullscreen" } else { "" }
            );
        }
        let overlay = Overlay { ctx, state, repaint: Duration::ZERO, stage: false };
        let gpu_timer = gputime::GpuTimer::new(renderer.device(), renderer.queue());
        self.gpu_timed = gpu_timer.is_some();
        let warm = gpu::warm::Warm::for_game(renderer.device());
        let mut core = draw::Core {
            surface,
            renderer,
            egui,
            backdrop,
            surround,
            frame: gpu::BoardFrame::default(),
            photo_shots: None,
            photo_drawn: None,
            border_fill: None,
            log: self.opts.perf_log.then(Default::default),
            gpu_timer,
            recovered: None,
            views: Vec::new(),
            warm,
        };
        core.renderer.set_profile(self.opts.perf_log);
        // The draw thread wakes the event loop as it starts drawing and when
        // it's done (`next_start`).
        let wake = self.opts.overlap.then(|| self.proxy.clone()).flatten().map(|p| {
            Box::new(move || {
                let _ = p.send_event(Wake::Draw);
            }) as Box<dyn Fn() + Send>
        });
        let drawer = draw::Drawer::new(core, wake);
        let (config_size, config_fullscreen) = ((config.width, config.height), window.fullscreen().is_some());
        self.gpu = Some(Gpu {
            window,
            config,
            view,
            origin,
            refresh,
            overlay,
            preview: None,
            preview_window: None,
            glow: None,
            live: None,
            ground: None,
            scene: None,
            drawer,
            pack_stats: gpu::PackStats::default(),
            link: None,
            copy_src_offered,
            noted: (config_size.0, config_size.1, config_fullscreen),
        });
        // A Model 3 set made ready before the window (`--game`, `--model3`).
        self.open_m3();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        watch::run!(watch::MAIN, "window event");
        // Before anything else: the wheel's stop key, and Esc.
        if let WindowEvent::KeyboardInput { event: k, .. } = &event {
            if let (ElementState::Pressed, false, PhysicalKey::Code(code)) = (k.state, k.repeat, k.physical_key) {
                if self.wheel_key(code) {
                    return;
                }
            }
        }
        // For the launcher's rest (`LAUNCHER_REST`): focus, and the last input.
        match &event {
            WindowEvent::Focused(f) => {
                self.focused = *f;
                self.wheel().focus(*f);
                // (A button let go elsewhere is never heard of.)
                if let (false, Some(m)) = (*f, &mut self.photo) {
                    m.drag = None;
                }
                if let (false, Some(m)) = (*f, &mut self.m3) {
                    m.unfocused();
                }
                if !*f {
                    self.menu.pages.end_try();
                }
                if *f {
                    self.last_input = Instant::now();
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::Touch(_) => self.last_input = Instant::now(),
            _ => {}
        }
        if self.m3.is_some() {
            return self.m3_window_event(el, event);
        }
        // Any key, click or touch skips the splash, and does nothing else.
        if self.splash.active() {
            let press = match &event {
                WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
                WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
                WindowEvent::Touch(t) => t.phase == winit::event::TouchPhase::Started,
                _ => false,
            };
            if press {
                return self.splash.skip();
            }
        }
        // A click, a touch or Enter lifts a held start, and goes no further.
        if starting::lifts(&event) && self.skip_start() {
            return;
        }
        // Input, or the window changing, wakes photo mode or the menu from idle.
        if self.idle_wake.is_some()
            && matches!(
                event,
                WindowEvent::KeyboardInput { .. }
                    | WindowEvent::ModifiersChanged(_)
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::Touch(_)
                    | WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Focused(_)
                    | WindowEvent::Occluded(false)
            )
        {
            self.idle_wake = None;
            self.redraw();
        }
        // The window shows again: the game's redraws go at the display's rate from here.
        if matches!(event, WindowEvent::Occluded(false)) && self.game_unseen > 0 {
            self.game_unseen = 0;
            self.waiting = None;
            self.redraw();
        }
        // Remapping: the next key binds (Esc cancels), and doesn't reach the
        // menu.
        if self.menu.pages_listen() && !self.menu.pages_tries() && !self.menu.pages_asks_pads() {
            let event_copy = event.clone();
            if let WindowEvent::KeyboardInput { event, .. } = &event {
                if event.state == ElementState::Pressed && !event.repeat {
                    match event.physical_key {
                        // (The settings screen cancels its own wait.)
                        PhysicalKey::Code(KeyCode::Escape) => {}
                        PhysicalKey::Code(k) => match controls::code_name(k) {
                            Some(name) => {
                                self.menu.pages.caught(None, romset::bindings::Capture::Key(name.to_string()))
                            }
                            None => self.menu.warn("That key can't be bound: pick another"),
                        },
                        _ => self.menu.warn("That key can't be bound: pick another"),
                    }
                }
                // Releases go on to egui: a key it saw go down (the Enter
                // that started this) would otherwise stay down there.
                if event.state == ElementState::Pressed {
                    // The settings screen ignores a key while it listens, but
                    // must see it go down, or its repeats look like new presses.
                    if self.menu.on_pages() {
                        if let Some(g) = &mut self.gpu {
                            let _ = g.overlay.state.on_window_event(&g.window, &event_copy);
                        }
                    }
                    return;
                }
            }
        }
        let to_menu = match &mut self.gpu {
            Some(g) => {
                let r = g.overlay.state.on_window_event(&g.window, &event);
                self.menu.open && r.consumed
            }
            None => false,
        };
        if self.photo.is_some() {
            if let Some(ctx) = self.gpu.as_ref().map(|g| g.overlay.ctx.clone()) {
                self.photo_pointer(&event, &ctx);
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                log::reason("window closed");
                self.quit(el)
            }
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let pressed = event.state == ElementState::Pressed;
                // The settings screen has every key: none of the player's own
                // shortcuts act.
                if self.menu.holds_keys() {
                    return;
                }
                let over = shortcuts::Over {
                    menu: self.menu.open,
                    pages: self.menu.on_pages(),
                    players: self.players.is_some(),
                    operator: self.operator.is_some(),
                };
                let fresh = pressed && !event.repeat;
                let does =
                    fresh.then(|| shortcuts::of(code, self.modifiers, cfg!(target_os = "macos"), over)).flatten();
                if does == Some(Shortcut::Fullscreen) {
                    let fullscreen = !self.settings.fullscreen;
                    return self.set_prefs(fullscreen);
                }
                // The controller check counts every key: Esc leaves it.
                if self.menu.checking() {
                    if pressed && !event.repeat && code == KeyCode::Escape {
                        return self.menu.check_back();
                    }
                    if pressed {
                        self.keys.insert(code);
                    } else {
                        self.keys.remove(&code);
                    }
                    let name = controls::code_name(code).map_or_else(|| format!("{code:?}"), str::to_string);
                    inputcheck::with(|l| l.key_event(&name, pressed, event.repeat, Instant::now()));
                    return self.check_sample();
                }
                // The launcher reads its keys from egui.
                if self.launcher.open {
                    return;
                }
                if self.photo.is_some() {
                    return self.photo_key(code, pressed, event.repeat);
                }
                if let Some(op) = self.operator.as_mut().filter(|_| pressed) {
                    op.pad_used = false;
                }
                match does {
                    Some(Shortcut::EndOperator) => return self.end_operator(),
                    Some(Shortcut::Menu) => return self.set_menu(!self.menu.open),
                    Some(Shortcut::QuickSave) => return self.save_slot(0),
                    Some(Shortcut::QuickLoad) => {
                        // (As the menu's own row: the game goes on from there.)
                        if self.load_slot(0) && self.menu.open {
                            self.set_menu(false);
                        }
                        return;
                    }
                    Some(Shortcut::Steering) => return self.toggle_steering_feel(),
                    Some(Shortcut::Overlay) => return self.cycle_overlay(),
                    Some(Shortcut::Photo) if self.session.as_ref().is_some_and(|s| !s.preview) => {
                        self.set_menu(false);
                        if let Err(e) = self.enter_photo() {
                            self.menu.error(format!("Photo mode: {e}"));
                        }
                        return;
                    }
                    Some(Shortcut::Theirs | Shortcut::Fullscreen) => return,
                    Some(Shortcut::Photo) | None => {}
                }
                self.game_key(code, pressed, event.repeat, to_menu);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = Some((position.x, position.y));
                self.mouse_there = true;
                if !self.menu.open && !self.launcher.open && self.photo.is_none() {
                    self.who.mouse_moved((position.x, position.y), Instant::now());
                }
            }
            WindowEvent::CursorLeft { .. } => self.mouse = None,
            WindowEvent::MouseInput { state, button, .. }
                if !self.menu.open && !to_menu && !self.launcher.open && self.photo.is_none() =>
            {
                let i = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    _ => return,
                };
                self.game_button(i, state == ElementState::Pressed);
            }
            WindowEvent::RedrawRequested if self.opts.fast => {}
            WindowEvent::RedrawRequested => {
                if self.time_up(el) {
                    return;
                }
                perf::spans::mark(perf::spans::Kind::RedrawStart);
                self.frame(el);
                perf::spans::mark(perf::spans::Kind::RedrawEnd);
                // Unless waiting for the draw thread (`next_start`), or photo
                // mode or the menu is idle (`idle_wake`).
                if !self.can_idle() {
                    self.idle_wake = None;
                }
                if self.waiting.is_none() && self.idle_wake.is_none() {
                    self.redraw();
                }
            }
            _ => {}
        }
    }
}

impl Play {
    /// The player before its window: what `main` found (the settings, the
    /// controllers, a replay) and nothing running.
    fn new(
        mut opts: Options,
        mut settings: Settings,
        gilrs: Option<Gilrs>,
        mut joy: joy::Joy,
        ff_main: bool,
        live: Option<live::Live>,
    ) -> Play {
        let who = known_players(gilrs.as_ref(), &joy);
        let splash = splash::Splash::new(opts.splash);
        let launcher_view = settings.launcher_view;
        let stress = opts.stress.as_deref().map(|v| stress::Stress::parse(v).expect("checked when parsed"));
        // A stress run's changes are not the player's: no path writes them.
        settings.no_write |= stress.is_some();
        let overlay_set =
            overlay::Setting { mode: opts.overlay.unwrap_or(settings.overlay.mode), corner: settings.overlay.corner };
        let joy_replay = opts.joy_replay.take();
        // (Nor are a replay's devices.)
        joy.no_write |= stress.is_some() || joy_replay.is_some();
        let tell_fullscreen = settings.fresh && settings.fullscreen;
        let attended = !unattended(&opts) && live.is_none();
        let direct = opts.game.is_some() || opts.net.is_some();
        let (ask_first_look, tell_picture) = first_walk::owed(&settings, attended, direct);
        let was_windowed = !settings.fullscreen;
        Play {
            opts,
            settings,
            values: GameSettings::default(),
            sources: [Source::Default; KEYS.len()],
            applied: GameSettings::default(),
            values_for: String::new(),
            session: None,
            games: Vec::new(),
            found: Vec::new(),
            entries: Vec::new(),
            m3: None,
            m3_count: 0,
            m3_pending: None,
            m3_cover: None,
            m3_only: false,
            m3_music: HashMap::new(),
            start: Default::default(),
            menu: menu::Menu::default(),
            slot_cache: None,
            launcher: {
                let mut l = launcher::Launcher::default();
                l.mode = launcher_view.unwrap_or_default();
                l.view_kept = launcher_view.is_some();
                l
            },
            previews: preview::Previews::default(),
            preview_roms: None,
            preview: PreviewState::default(),
            m3_preview: None,
            launcher_bindings: None,
            splash,
            surround: Default::default(),
            copy_hold: 0,
            gpu: None,
            keys: HashSet::new(),
            taps: controls::Taps::default(),
            hub: padhub::PadHub::default(),
            gilrs,
            #[cfg(test)]
            fake_pads: Vec::new(),
            joy,
            joy_replay,
            ff_main,
            ff_own: None,
            ff_test: None,
            pad: None,
            pad_nav: pad::PadNav::default(),
            pointing: false,
            view_tap: Default::default(),
            navs: Vec::new(),
            triggers: Default::default(),
            gate: pad::Gate::default(),
            operator: None,
            operator_armed: None,
            mouse: None,
            mouse_there: false,
            mouse_buttons: [false; 2],
            who,
            pointer: Default::default(),
            cabinet: cabinet::Cabinet::default(),
            shoulders: Default::default(),
            players: None,
            players_held: None,
            lost: Default::default(),
            held_back: Default::default(),
            players_bindings: None,
            epoch: Instant::now(),
            smooth_at: Instant::now(),
            game_fade: None,
            redraws: 0,
            draw_failures: 0,
            draw_failures_in_row: 0,
            display: String::new(),
            underruns_logged: 0,
            launcher_seen: false,
            underrun_logged_at: None,
            refreshes: 0,
            refresh_part: 0.0,
            owed: 0,
            last_emulate: None,
            report_was_open: false,
            paused_at: None,
            resume_watch: None,
            net_pacer: Default::default(),
            net_wake_at: None,
            net_feed: Default::default(),
            net_op_toast: false,
            sync: sync::Sync::default(),
            emulate_cost: 0.0,
            overhead_cost: 0.0,
            draw_cost: 0.0,
            cost_frames: 0,
            perf_overlay: overlay::State::new(overlay_set),
            gpu_timed: false,
            filter_watch: Default::default(),
            drawn_filter: Default::default(),
            waiting: None,
            emulate_redraw: 0.0,
            frame_log: None,
            sound_log: None,
            ff: None,
            ff_log: None,
            m3_ff_values: None,
            ff_log_m3: false,
            m3_ff_raw: false,
            stick_log: None,
            rec: None,
            rec_used: false,
            live,
            live_exit: None,
            quitting: false,
            kept: false,
            shut: false,
            tour_rec: None,
            tour_rec_stopped: false,
            steer_ab: false,
            drawing: None,
            proxy: None,
            real_emulate: Duration::ZERO,
            stats: Stats::new(),
            started: Instant::now(),
            stress,
            pack: PackState::default(),
            view_packs: Vec::new(),
            look: LookState::default(),
            max_anisotropy: 16,
            temporal_supported: true,
            photo: None,
            idle_wake: None,
            idle_redraw_at: None,
            pad_events: 0,
            menu_quiet: 0,
            focused: true,
            last_input: Instant::now(),
            launcher_rested: false,
            horizon: Default::default(),
            print_step: (0, f64::NEG_INFINITY, 0.0),
            playtime: playtime::Records::load(&settings::data_dir()),
            starting: None,
            returning: None,
            pending: None,
            in_front: None,
            load_now: false,
            shown_at: None,
            place_kept: false,
            tell_fullscreen,
            ask_first_look,
            walk: None,
            tell_picture,
            was_windowed,
            lift: Default::default(),
            cues: Default::default(),
            menu_sound: Default::default(),
            launcher_calm: false,
            launcher_unseen: 0,
            game_unseen: 0,
            unseen_next: None,
            modifiers: ModifiersState::empty(),
        }
    }
}

/// The presses alone.
fn presses(pad: &[(launcher::Nav, bool)]) -> Vec<launcher::Nav> {
    pad.iter().map(|p| p.0).collect()
}

/// The menu's frame, for a game's and the launcher's: the settings screen
/// takes the pad's presses as they come, the menu's other pages take View as
/// Back.
#[allow(clippy::too_many_arguments)]
fn menu_frame(
    menu: &mut menu::Menu,
    joy: &mut joy::Joy,
    ctx: &egui::Context,
    values: &mut GameSettings,
    prefs: menu::Prefs,
    view: &menu::View,
    bindings: Option<&mut romset::bindings::Bindings>,
    pad: &[(launcher::Nav, bool)],
) -> Vec<menu::Action> {
    menu.pages.feed(pad);
    menu.ui_with(ctx, values, prefs, view, bindings, Some(joy), &launcher::Nav::view_as_back(&presses(pad)))
}

/// The devices and kind profiles kept in `dir` (the data folder), as the
/// player starts with them; says which files it could not use.
fn start_joy(dir: std::path::PathBuf) -> joy::Joy {
    let joy = joy::Joy::load(dir);
    for (file, state) in joy.files() {
        match state {
            joy::FileState::Ok => {}
            joy::FileState::OtherSystem(os) => {
                let os = if os.is_empty() { "another system" } else { &os };
                println!("controller    {file} was made on {os}: its devices are not used here")
            }
            joy::FileState::Unreadable(e) => println!("controller    {file} could not be read: {e}"),
        }
    }
    joy
}

fn main() {
    preview::keep_memory_down();
    // Hidden: a graphics probe in a child process (`gpustart`).
    {
        let mut a = std::env::args().skip(1);
        if a.next().as_deref() == Some("--gpu-probe") {
            gpustart::probe_main(&a.next().unwrap_or_default());
        }
    }
    model3::save::set_made_by(remodel_version::VERSION);
    // `--model3 SET ...`: the player with that Model 3 set and nothing else
    // (`remodel-play-m3` runs this), its options the player's (`args`).
    let model3_cli = std::env::args().nth(1).as_deref() == Some("--model3");
    // `--joy-dump [SECS]`: no game, no window, no settings.
    {
        let mut a = std::env::args().skip(1);
        if a.next().as_deref() == Some("--joy-dump") {
            let secs = match a.next() {
                None => joydump::DEFAULT_SECS,
                Some(v) => joydump::parse_secs(&v).unwrap_or_else(|e| {
                    eprintln!("error: {e}");
                    std::process::exit(2)
                }),
            };
            std::process::exit(joydump::run(secs));
        }
    }
    // `--gun-dump [SECS]`: a window of its own; no game, no settings.
    {
        let mut a = std::env::args().skip(1);
        if a.next().as_deref() == Some("--gun-dump") {
            std::process::exit(match gundump::args(&a.collect::<Vec<_>>()) {
                Ok((secs, shot)) => gundump::run(secs, shot),
                Err(e) => {
                    eprintln!("error: {e}");
                    2
                }
            });
        }
    }
    // `--perf-check`: the player runs itself (`perfcheck`); `--perf-sweep`
    // is its part without a window.
    {
        let a: Vec<String> = std::env::args().skip(1).collect();
        match a.first().map(String::as_str) {
            Some("--perf-check") => std::process::exit(perfcheck::run(&a[1..])),
            Some("--perf-sweep") if a.len() == 3 => std::process::exit(perfcheck::sweep(&a[1], &a[2])),
            _ => {}
        }
    }
    // `--wheel-force-test`: the push test, no game and no window.
    if std::env::args().nth(1).as_deref() == Some(wheel_force::TEST_FLAG) {
        std::process::exit(wheel_force::run_cli());
    }
    // A panic stops the wheel before it unwinds.
    let panicked = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        wheel_force::stop_all();
        panicked(info);
    }));
    watch::start();
    recomp::register();
    model2::set_app_version(remodel_version::VERSION);
    // Portable mode keeps the ROM hash cache in the data folder too (the
    // romset crate reads this variable); still single-threaded here.
    if let Some(cache) = settings::launcher_cache().filter(|_| settings::portable()) {
        if std::env::var_os("REMODEL_ROM_CACHE").is_none() {
            std::env::set_var("REMODEL_ROM_CACHE", cache.join("rom-sha1.tsv"));
        }
    }
    let mut settings = Settings::load();
    // One command line for both boards, checked against the game's board
    // (`args`).
    let given: Vec<String> = std::env::args().skip(1 + usize::from(model3_cli)).collect();
    let opts = match options(&mut settings, given.clone()).and_then(|mut o| {
        if !model3_cli {
            opened_file(&mut o, &mut settings, &given)?;
        }
        args::check(&given, &o, &settings, model3_cli)?;
        Ok(o)
    }) {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("error: {e}\n");
            }
            eprint!("{}", args::usage(USAGE));
            std::process::exit(2);
        }
    };
    let m3_args = model3_cli.then(|| args::model3(&opts, &settings, args::model3_launch(&opts)));
    let mut opts = opts;
    let live = match opts.replay.clone() {
        None => None,
        Some(path) => {
            let r = live::Live::open(&path, opts.events).and_then(|l| {
                if !l.is_model3() && !opts.replay_here && settings::is_users_data() {
                    return Err("--replay changes and saves settings, and this is the data folder you play with; \
                                run it with a folder of its own (make replay-live, or XDG_DATA_HOME=DIR from a folder with no out/) \
                                or pass --replay-here"
                        .to_string());
                }
                Ok(l)
            });
            match r {
                Ok(l) => {
                    opts.game = Some(l.game().to_string());
                    opts.start_from = library::Start::New;
                    opts.perf_log = true;
                    if opts.perf_log_file.is_none() {
                        let stamp = perf::utc_name("live", std::time::SystemTime::now());
                        opts.perf_log_file = Some(l.dir().join(format!("{}.{stamp}.perf.log", l.name())));
                    }
                    // (A Model 3 set's is its session's: `m3::taped`.)
                    Some(l).filter(|l| !l.is_model3())
                }
                Err(e) => {
                    eprintln!("error: --replay {}: {e}", path.display());
                    std::process::exit(2);
                }
            }
        }
    };
    let log_path = log::start(&settings::data_dir());
    gpustart::begin(settings.gpu_backend);
    perf::start_clock();
    println!(
        "reModel       {} on {}; JIT workers {}; {}; data {} ({}){}; settings {}",
        remodel_version::VERSION,
        log::host(),
        model2::jit::workers(),
        match model2::recomp::count() {
            0 => "no recompiled code in this build".to_string(),
            n => format!("{n} recompiled programs in this build"),
        },
        settings::data_dir().display(),
        settings::data_why().text(),
        log_path.map_or(String::new(), |p| format!(", log {}", p.display())),
        settings.made_by()
    );
    // `--model3`: the set made ready now (an error is the command line's),
    // its window and pacing options the player's.
    let m3_prepared = m3_args.map(|a| {
        m3::prepare(a).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            log::finish();
            std::process::exit(2)
        })
    });
    if let Some(p) = &m3_prepared {
        opts.splash = false;
        opts.vrr = p.vrr();
        opts.overlay = p.overlay();
    }
    report::facts().settings_made = settings.made_by();
    log::step("controllers");
    // gilrs' force feedback thread refreshes zero rumble 20 times a second on
    // every pad that has it, so it is only built in when some setting asks
    // for rumble by name. Else (the default) the first game with rumble
    // builds a second gilrs (`ff::Host`).
    let ff_main = settings.any_rumble() && !ff::silenced();
    let gilrs = joy::source::builder().with_force_feedback(ff_main).build().ok();
    let mut joy = start_joy(settings::data_dir());
    joy.dropped = joy::dropped::system();
    joy.ranges.root = joy::range::system();
    if let Some(g) = &gilrs {
        for (id, p) in g.gamepads() {
            joy.event(joy::source::SrcEvent::Connected(joy::source::seen(id, &p)), Instant::now());
            let how = if joy.names(id, &p) { "not a gamepad: bind it" } else { "used once a button or stick moves" };
            println!("controller    {} ({how})", p.name());
        }
    }
    report::facts().cli_game = opts.game.is_some();
    let mut play = Play::new(opts, settings, gilrs, joy, ff_main, live);
    play.menu.pages.wheel.cli = play.opts.wheel_force;
    play.menu.pages.wheel.keep_in(settings::data_dir());
    if play.opts.input.is_some() || play.opts.replay.is_some() || play.joy_replay.is_some() || !play.opts.nav.is_empty()
    {
        play.menu.pages.wheel.scripted();
    }
    if play.settings.rom == Settings::default().rom {
        // So there's an obvious place to put sets.
        let _ = std::fs::create_dir_all(&play.settings.rom);
    }
    play.start.kit.set_source(kit::Source::Pad);
    // (`--model3` plays its set and quits: no launcher to list games for.)
    // A named game, a scripted run or a replay waits for the games; else the
    // window opens and the scan shows its progress.
    if m3_prepared.is_none() {
        if waits_for_games(&play.opts, play.live.is_some()) {
            play.scan();
        } else {
            play.start.scan(play.settings.rom.clone());
        }
    }
    // `--game`: straight into it (an in-progress game too, which the
    // launcher doesn't list); else the launcher.
    let in_progress = |set: &str| {
        romset::games::IN_PROGRESS.iter().any(|g| g.id == set)
            && romset::sets_with_clones(&play.settings.rom).iter().any(|s| s == set)
    };
    // A title the ROM folder only has versions of (`--game topskatr` with
    // just a clone there, as a RecompLauncher tile passes): the version
    // chosen in the launcher, else the first there is.
    if let Some(card) =
        play.opts.game.as_deref().filter(|s| !play.games.iter().any(|g| g.id == *s)).and_then(romset::games::title)
    {
        let card = romset::catalogue::Entry::model2(card);
        let versions = library::versions(&card, &play.entries);
        if !versions.is_empty() {
            play.opts.game = Some(library::chosen_version(card, &versions, &play.settings.versions).id.to_string());
        }
    }
    match play.opts.game.clone() {
        Some(set) if play.games.iter().any(|g| g.id == set) || in_progress(&set) => {
            let players = play.opts.players;
            match play.opts.net.clone() {
                // Network link play: the lobby (or the connecting page) opens over the launcher.
                Some(NetMode::Join(addr)) => play.net_lobby_for(&set, None, Some(addr)),
                Some(host) => play.net_lobby_for(&set, Some(host), None),
                None => {
                    play.start_game_n(&set, play.opts.start_from, players);
                    play.live_begin();
                    play.cli_game_started();
                    if let Some(name) = play.opts.scene.clone() {
                        play.load_scene(&set, &name);
                    }
                }
            }
        }
        // A Model 3 set: in this window once it opens (`open_m3`); a network
        // session's lobby first, as a Model 2 game's.
        Some(set) if play.found.iter().any(|e| e.id == set && romset::catalogue::model3(&set).is_some()) => {
            match play.opts.net.clone() {
                Some(NetMode::Join(addr)) => play.net_lobby_for(&set, None, Some(addr)),
                Some(host) => play.net_lobby_for(&set, Some(host), None),
                None => play.start_m3(&set, play.opts.start_from),
            }
        }
        Some(set) => {
            println!("no {set} in {}: choose a game", play.settings.rom.display());
            let why = format!("No {set} in {}", play.settings.rom.display());
            // (With no games the start page is up: it says so there.)
            match play.found.is_empty() {
                true => play.start.why = Some(format!("{why}.")),
                false => play.menu.error(why),
            }
            play.launcher.open = true;
            play.launcher_seen = true;
        }
        None => play.launcher.open = true,
    }
    if let Some(p) = m3_prepared {
        play.m3_pending = Some(p);
        play.m3_only = true;
        report::facts().cli_game = true;
        play.launcher.open = false;
    }
    // A scripted run (`--frames`) ends on a game frame: with no game started
    // (a set that isn't there, a bad `--input`) it would wait for ever.
    if (play.opts.frames.is_some() || play.live.is_some())
        && play.opts.net.is_none()
        && play.session.is_none()
        && play.m3_pending.is_none()
    {
        eprintln!("--frames/--replay: no game started, nothing to run");
        log::finish();
        std::process::exit(1);
    }
    let event_loop = EventLoop::<Wake>::with_user_event().build().expect("event loop");
    play.proxy = Some(event_loop.create_proxy());
    on_stop_signal(event_loop.create_proxy());
    if play.opts.record_tour.is_some() {
        play.tour_rec = Some(Default::default());
    }
    if let Some(path) = &play.opts.stick_log {
        match sticklog::StickLog::create(path) {
            Ok(l) => play.stick_log = Some(l),
            Err(e) => {
                eprintln!("--stick-log: {}: {e}", path.display());
                log::finish();
                std::process::exit(1)
            }
        }
    }
    if let Some(path) = &play.opts.ff_log {
        match std::fs::File::create(path) {
            Ok(f) => play.ff_log = Some(std::io::BufWriter::new(f)),
            Err(e) => {
                eprintln!("--ff-log: {}: {e}", path.display());
                log::finish();
                std::process::exit(1)
            }
        }
    }
    if let Some(path) = &play.opts.sound_log {
        match std::fs::File::create(path) {
            Ok(f) => play.sound_log = Some(std::io::BufWriter::new(f)),
            Err(e) => {
                eprintln!("--sound-log: {}: {e}", path.display());
                {
                    log::finish();
                    std::process::exit(1)
                }
            }
        }
    }
    if let Some(path) = &play.opts.frame_log {
        match std::fs::File::create(path) {
            Ok(f) => play.frame_log = Some(std::io::BufWriter::new(f)),
            Err(e) => {
                eprintln!("--frame-log: {}: {e}", path.display());
                {
                    log::finish();
                    std::process::exit(1)
                }
            }
        }
    }
    event_loop.run_app(&mut play).expect("event loop");
    play.shut_down();
    if let Some(code) = play.live_exit.filter(|c| *c != 0) {
        std::process::exit(code);
    }
}

/// Whether a session keeps the backup SRAM in `sram.bin` (`other_store`: the game's settings
/// aren't in the SRAM already): single play only, never a link, network, replayed, recorded
/// or scripted session, whose machine must start the way the recording or script says.
fn backup_kept(other_store: bool, linked: bool, net: bool, replaying: bool, script: bool, recording: bool) -> bool {
    other_store && !(linked || net || replaying || script || recording)
}

/// The backup SRAM file in `dir` (`sram.bin`), if there is one of the SRAM's size.
fn read_backup(dir: &Path) -> Option<Vec<u8>> {
    let path = dir.join(romset::kept::Kept::BackupRam.file());
    let image = std::fs::read(&path).ok()?;
    if image.len() != romset::kept::SRAM_BYTES {
        eprintln!("{}: ignored, not {} bytes", path.display(), romset::kept::SRAM_BYTES);
        return None;
    }
    Some(image)
}

/// Write `now` as `dir`'s `sram.bin` unless it is what the game started with (`loaded`).
fn write_backup(dir: &Path, loaded: &[u8], now: &[u8]) -> std::io::Result<()> {
    if now == loaded || now.len() != romset::kept::SRAM_BYTES {
        return Ok(());
    }
    saves::write_whole(&dir.join(romset::kept::Kept::BackupRam.file()), now)
}

#[cfg(test)]
mod gun_border_overlay_tests {
    use super::{draw_crosshair, live_part};

    /// With the border on, a crosshair at any edge paints nothing outside the
    /// picture.
    #[test]
    fn a_crosshair_at_the_edge_is_cut_at_the_picture() {
        let picture = egui::Rect::from_min_max(egui::pos2(50.0, 50.0), egui::pos2(750.0, 550.0));
        for at in [picture.left_top(), picture.right_bottom(), picture.center()] {
            let ctx = egui::Context::default();
            let sights = crate::sight::Sights { size: 300, ..Default::default() };
            let mut out =
                ctx.run_ui(Default::default(), |ui| draw_crosshair(ui.ctx(), &sights, at, (1, true), Some(picture)));
            out.textures_delta.clear();
            assert!(!out.shapes.is_empty());
            assert!(out.shapes.iter().all(|s| picture.contains_rect(s.clip_rect)), "{at:?}");
        }
    }

    /// The settings' preview shows the border round the picture.
    #[test]
    fn the_preview_takes_in_the_border() {
        let view = model2::video::View::new(960, 4.0 / 3.0, model2::video::Hud::Edges);
        let origin = (320, 60);
        let border = crate::gunborder::Border::around(origin, (1280, 960), 1080, 2, 100);
        let (bare, _) = live_part([1920, 1080], &view, origin, None);
        let (with, aspect) = live_part([1920, 1080], &view, origin, Some(border));
        assert!(with.contains_rect(bare) && with != bare);
        assert_eq!(border.outer(), [298, 38, 1324, 1004]);
        assert!((aspect - 1324.0 / 1004.0).abs() < 1e-4);
    }
}

#[cfg(test)]
mod shot_option_tests {
    #[test]
    fn shot_frames_without_fast_is_refused_with_a_reason() {
        assert!(super::shot_frames_need_fast(false, false).is_ok());
        assert!(super::shot_frames_need_fast(false, true).is_ok());
        assert!(super::shot_frames_need_fast(true, true).is_ok());
        let e = super::shot_frames_need_fast(true, false).unwrap_err();
        assert!(e.contains("--shot-frames needs --fast"), "{e}");
    }
}

#[cfg(test)]
mod scan_wait_tests {
    use super::*;

    #[test]
    fn a_named_game_and_a_scripted_run_wait_for_the_games() {
        assert!(!waits_for_games(&default_options(), false));
        assert!(waits_for_games(&default_options(), true));
        let mut o = default_options();
        o.nav.push_back((1.0, pad::Event::Pressed(gilrs::Button::South)));
        assert!(waits_for_games(&o, false), "--nav");
        let mut o = default_options();
        o.frames = Some(1);
        assert!(waits_for_games(&o, false), "--frames");
        let mut o = default_options();
        o.game = Some("daytona".into());
        assert!(waits_for_games(&o, false), "--game");
    }
}

#[cfg(test)]
mod backup_tests {
    use super::*;

    #[test]
    fn it_leaves_the_sram_alone_in_recorded_replayed_and_scripted_sessions() {
        assert!(backup_kept(true, false, false, false, false, false));
        assert!(!backup_kept(false, false, false, false, false, false));
        for i in 0..5 {
            let mut f = [false; 5];
            f[i] = true;
            assert!(!backup_kept(true, f[0], f[1], f[2], f[3], f[4]), "flag {i}");
        }
    }

    #[test]
    fn it_keeps_the_sram_only_when_changed_and_reads_only_the_right_size() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/backup-test");
        let _ = std::fs::remove_dir_all(&dir);
        let start = vec![0u8; romset::kept::SRAM_BYTES];
        assert_eq!(read_backup(&dir), None);
        write_backup(&dir, &start, &start).unwrap();
        assert!(!dir.join("sram.bin").exists(), "unchanged: no file");
        let mut now = start.clone();
        now[0x2f0] = 0x7f;
        write_backup(&dir, &start, &now).unwrap();
        assert_eq!(read_backup(&dir), Some(now.clone()));
        write_backup(&dir, &start, &now[..100]).unwrap();
        assert_eq!(read_backup(&dir), Some(now), "a wrong size is never written");
        std::fs::write(dir.join("sram.bin"), [0u8; 100]).unwrap();
        assert_eq!(read_backup(&dir), None, "a wrong size is ignored");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The side panels `game` is drawn with (`model2::panels`): none turned off.
fn panels_for(game: &romset::Game, values: &GameSettings) -> Option<&'static model2::panels::SidePanels> {
    values.side_panels.then(|| model2::panels::for_game(game.id)).flatten()
}

#[cfg(test)]
mod tests {
    use crate::{settings, ASPECTS};
    /// Aspect 16:9 on a 21:9 window: the picture is 16:9 and centred, and the
    /// mouse maps through it (the sides are off the game, as with a gun pointed
    /// off the screen).
    #[test]
    fn the_mouse_aims_through_a_16_9_picture_in_a_21_9_window() {
        let (w, h) = (2560u32, 1080u32);
        let window = w as f32 / h as f32;
        let a = settings::Aspect::Wide169.picture(window, ASPECTS.0, ASPECTS.1);
        let vh = if a < window { h } else { (w as f32 / a) as u32 };
        let view = model2::video::View::new(vh as usize, a, model2::video::Hud::Edges);
        let origin = ((w - view.width as u32) / 2, (h - view.height as u32) / 2);
        assert_eq!((view.width, view.height, origin), (1920, 1080, (320, 0)));
        let aim = |x: f32, y: f32| view.to_view_fraction(x - origin.0 as f32, y - origin.1 as f32);
        let (fx, fy) = aim(1280.0, 540.0).expect("the window's centre is on the game");
        assert!((fx - 0.5).abs() < 0.01 && (fy - 0.5).abs() < 0.01, "{fx} {fy}");
        // The 4:3 game is centred in the 16:9 view: its edges are where the view's pad ends.
        let left = view.pad * view.sx;
        assert!(aim(origin.0 as f32 + left - 2.0, 540.0).is_none(), "the widened area is off the screen");
        assert!(aim(origin.0 as f32 + left + 2.0, 540.0).is_some());
        assert!(aim(100.0, 540.0).is_none(), "the bars beside the 16:9 picture are off it");
        // Fit would have drawn the window's whole width; both centre the same point.
        let fit = settings::Aspect::Fit.picture(window, ASPECTS.0, ASPECTS.1);
        assert!(fit > a);
    }

    use super::{motion_change, refresh_divisor, runs_alone, ResumeWatch};

    #[test]
    fn the_bezel_flag_takes_off_auto_a_file_or_a_built_in_frame() {
        use super::bezel_arg;
        assert_eq!(bezel_arg("auto"), Ok((true, None)));
        assert_eq!(bezel_arg("off"), Ok((false, None)));
        assert_eq!(bezel_arg("a.png"), Ok((true, Some("a.png"))));
        assert_eq!(bezel_arg("built-in: topskatr"), Ok((true, Some("built-in: topskatr"))));
        for bad in ["built-in: nothing", "../a.png", "c:a.png"] {
            assert!(bezel_arg(bad).is_err(), "{bad}");
        }
    }

    /// `REMODEL_TEST_NET_PAUSE` (the races' pauses): each SECS@AT is a pause from AT s for
    /// SECS s; a malformed spec is refused whole.
    #[test]
    fn test_net_pauses_are_read_and_timed() {
        use super::{in_net_pause, parse_net_pauses};
        let p = parse_net_pauses("20@300, 20@600").unwrap();
        assert_eq!(p, vec![(300.0, 320.0), (600.0, 620.0)]);
        for (t, paused) in [(299.9, false), (300.0, true), (319.9, true), (320.0, false), (610.0, true), (700.0, false)]
        {
            assert_eq!(in_net_pause(&p, t), paused, "at {t} s");
        }
        assert_eq!(parse_net_pauses(""), Some(vec![]));
        for bad in ["20", "x@300", "20@300,5", "0@10", "-5@10", "5@-1"] {
            assert_eq!(parse_net_pauses(bad), None, "{bad}");
        }
    }

    /// Turning temporal anti-aliasing or run-ahead on mid-game changes the
    /// machine of a lone game only; a network or link game's stays as started.
    #[test]
    fn motion_changes_reach_only_a_lone_machine() {
        let old = super::GameSettings::default();
        let mut taa = old.clone();
        taa.temporal = true;
        let mut ra = old.clone();
        ra.run_ahead = 1;
        for new in [&taa, &ra] {
            let lone = runs_alone(false, false);
            assert!(motion_change(lone, false, false, &old, new).is_some(), "lone game applies it");
            assert_eq!(motion_change(runs_alone(false, true), false, false, &old, new), None, "network");
            assert_eq!(motion_change(runs_alone(true, false), false, false, &old, new), None, "link");
        }
        assert_eq!(motion_change(true, false, false, &old, &taa), Some((0, true)));
        assert_eq!(motion_change(true, false, false, &old, &ra), Some((1, false)));
        assert_eq!(motion_change(true, true, false, &old, &taa), None, "previews have no recording");
        assert_eq!(motion_change(true, false, false, &old, &old), None);
    }

    /// Frames and glow are drawn for a game played alone and for a network
    /// game (each machine reads its own game, nothing is sent), not for a launcher
    /// preview or a same-screen link.
    #[test]
    fn the_surround_is_drawn_in_network_play_not_in_same_screen_link() {
        use super::draws_surround;
        assert!(draws_surround(false, false), "alone, or over the network (it has no same-screen link)");
        assert!(!draws_surround(false, true), "same-screen link");
        assert!(!draws_surround(true, false), "launcher preview");
        // A network game has no same-screen link: `Session::draws_surround` passes `link.is_some()` only.
        assert!(!runs_alone(false, true) && draws_surround(false, false), "a network game is drawn for");
    }

    /// A launcher preview has its bezel (frame, strips, glow) only beside its
    /// game's settings, as the screen would show the game: either board's
    /// preview, by the one rule (`Session::plain_preview`, and the Model 3
    /// session's surround scene, `m3::surround`).
    #[test]
    fn a_preview_has_its_bezel_beside_its_settings_only() {
        use super::{draws_surround, plain_preview};
        assert!(!draws_surround(plain_preview(true, false), false), "a channel's preview: flat");
        assert!(draws_surround(plain_preview(true, true), false), "beside its settings");
        assert!(draws_surround(plain_preview(false, false), false), "a game played");
        assert!(!draws_surround(plain_preview(true, true), true), "a same-screen link never");
    }

    /// With no surface copy the spill beside a frame goes dark (only where the
    /// spill is not drawn for the glow), and nothing is lit.
    #[test]
    fn without_a_surface_copy_the_spill_fill_is_dark_and_nothing_is_lit() {
        use crate::bezel_frame::{Fill, Lighting};
        use crate::surround::session::fill_for_copy;
        use crate::surround::Mode;
        assert_eq!(fill_for_copy(Fill::Spill, Mode::Art, false), Fill::Dark);
        assert_eq!(fill_for_copy(Fill::Spill, Mode::Art, true), Fill::Spill);
        assert_eq!(fill_for_copy(Fill::Spill, Mode::Both, false), Fill::Spill, "the glow's own copy is the pass's");
        assert_eq!(fill_for_copy(Fill::Wings, Mode::Art, false), Fill::Wings);
        assert_eq!(crate::bezel_light::effective(Some(Lighting::Showroom), None, false), Lighting::Off);
    }

    /// A network or same-screen link game's machine is never changed by a
    /// menu setting (run-ahead, smooth motion): `apply_values` and the
    /// session start both go through this.
    #[test]
    fn only_a_lone_machine_takes_motion_changes() {
        assert!(runs_alone(false, false));
        assert!(!runs_alone(true, false), "same-screen link");
        assert!(!runs_alone(false, true), "network game");
        assert!(!runs_alone(true, true));
    }

    /// The game follows 60 Hz displays a frame a refresh, 120 Hz ones a frame
    /// every other refresh, and nothing else.
    #[test]
    fn refresh_divisor_follows_60_and_120_only() {
        for (hz, want) in [
            (50.0, None),
            (57.5, Some(1.0)),
            (60.0, Some(1.0)),
            (75.0, None),
            (100.0, None),
            (120.0, Some(0.5)),
            (144.0, None),
            (240.0, None),
        ] {
            assert_eq!(refresh_divisor(hz), want, "{hz} Hz");
        }
    }

    #[test]
    fn resume_watch_counts_a_second_at_a_time_and_ends() {
        let t0 = std::time::Instant::now();
        let mut w = ResumeWatch::new(t0);
        let mut ended_at = None;
        // 60 redraws a second, one of them running no frame, one two.
        for i in 0..(ResumeWatch::SECONDS * 60 + 5) {
            let at = t0 + std::time::Duration::from_secs_f64(i as f64 / 60.0 + 0.001);
            let ran = match i % 60 {
                0 => 0,
                1 => 2,
                _ => 1,
            };
            if w.redraw(at, ran, Some((1.0, 0.05))) {
                ended_at = Some(i);
                break;
            }
        }
        // The last of the seconds ends it, at the first redraw past it.
        assert_eq!(ended_at, Some(ResumeWatch::SECONDS * 60));
        assert_eq!(w.second, ResumeWatch::SECONDS);
    }
}

/// The audio device's underruns so far (0 without sound).
/// Every way out of the settings screen, through the player's own handlers:
/// the pad's (`Play::pad_event`, Guide included), Esc's (`Play::escape`) and
/// the menu's frame. A field that is open closes first.
#[cfg(test)]
mod menu_close_tests {
    use super::*;
    use gilrs::Button;

    struct Rig {
        play: Play,
        ctx: egui::Context,
        values: GameSettings,
        fullscreen: bool,
        game: Option<&'static romset::Game>,
        /// That game's, lent to the menu.
        bindings: Option<romset::bindings::Bindings>,
        /// The textures the last frame drew with.
        drawn: std::collections::HashSet<egui::TextureId>,
    }

    impl Rig {
        fn new() -> Rig {
            let mut settings = Settings::default();
            settings.no_write = true;
            // (Never the player's own folder: nothing is there to read, and nothing is written.)
            let mut joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
            joy.no_write = true;
            let play = Play::new(default_options(), settings, None, joy, false, None);
            assert!(play.joy.no_write && play.settings.no_write);
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let values = GameSettings::default();
            Rig { play, ctx, values, fullscreen: false, game: None, bindings: None, drawn: Default::default() }
        }

        fn frame(&mut self, key: Option<egui::Key>) {
            let events = key.into_iter().flat_map(|key| {
                [true, false].map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                })
            });
            self.events(events.collect());
        }

        fn events(&mut self, events: Vec<egui::Event>) {
            // (As the player does before each frame.)
            self.play.menu.pages.refresh(&mut self.play.settings, self.game.map(|g| g.id));
            // A game's settings or Settings, as the player lends them.
            let system = self.game.is_none().then(|| self.play.system_view());
            let inherit = self.game.map(|g| self.play.inherit_for(g.id));
            let view = menu::View {
                playing: None,
                game: self.game,
                set: None,
                offers: menu::Offers::ALL,
                saves: &[],
                max_anisotropy: 16,
                temporal_supported: true,
                bezel_files: &[],
                frame_name: None,
                frame_loading: false,
                light_hint: None,
                no_surface_copy: false,
                has_frame: false,
                fill_hint: None,
                has_wings: false,
                shape: Default::default(),
                inherit: inherit.as_ref(),
                system: system.as_ref(),
                players: "Just you",
                players_set: false,
                menu_sounds: true,
                run_ahead_dropped: false,
                run_ahead_room: None,
                picture: None,
                keeps: Default::default(),
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                cheats: &[],
                rumble: Default::default(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                events,
                ..Default::default()
            };
            let pad = std::mem::take(&mut self.play.navs);
            let (play, values, fullscreen) = (&mut self.play, &mut self.values, &mut self.fullscreen);
            let mut bindings = self.bindings.as_mut();
            let mut actions = Vec::new();
            let mut out = self.ctx.run_ui(input, |ui| {
                let prefs = menu::Prefs { fullscreen, overlay: None, vrr: None };
                let b = bindings.as_deref_mut();
                actions = menu_frame(&mut play.menu, &mut play.joy, ui.ctx(), values, prefs, &view, b, &pad);
            });
            out.textures_delta.clear();
            let of = |p: egui::ClippedPrimitive| match p.primitive {
                egui::epaint::Primitive::Mesh(m) => Some(m.texture_id),
                _ => None,
            };
            self.drawn = self.ctx.tessellate(out.shapes, 1.0).into_iter().filter_map(of).collect();
            if actions.iter().any(|a| matches!(a, menu::Action::Resume)) {
                play.set_menu(false);
            }
        }

        /// The settings screen, on System's first row.
        fn open(&mut self) {
            self.play.set_menu(true);
            self.play.menu.system = true;
            self.play.menu.open_pages();
            self.play.menu.pages.open(pages::Section::System, false);
            self.frame(None);
            assert!(self.play.menu.on_pages());
        }

        fn open_field(&mut self) {
            self.open();
            self.frame(Some(egui::Key::Slash));
            self.frame(None);
            assert!(self.play.menu.holds_keys(), "the search's field is open");
        }

        fn pad(&mut self, b: Button) {
            let now = Instant::now();
            self.play.pad_event(pad::Event::Pressed(b), true, now);
            self.play.pad_event(pad::Event::Released(b), true, now);
            self.frame(None);
            self.frame(None);
        }

        /// Esc as `window_event` takes it: egui gets the key too.
        fn esc(&mut self) {
            if !self.play.menu.holds_keys() {
                let over = shortcuts::Over {
                    menu: self.play.menu.open,
                    pages: self.play.menu.on_pages(),
                    ..Default::default()
                };
                let held = ModifiersState::empty();
                if shortcuts::of(KeyCode::Escape, held, false, over) == Some(Shortcut::Menu) {
                    self.play.set_menu(!self.play.menu.open);
                }
            }
            self.frame(Some(egui::Key::Escape));
            self.frame(None);
        }
    }

    /// A made-up wheel, as the player's own loop would give it to `joy`.
    fn plug(r: &mut Rig) {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let mut values = vec![(Element::axis(0), 0.0), (Element::axis(1), -1.0), (Element::axis(2), -1.0)];
        values.push((Element::button(0x120), 0.0));
        let auto = joy::Class::Named;
        let seen = Seen {
            id: 90,
            name: "Sample wheel".into(),
            usb: Some((0x0583, 0xb005)),
            place: None,
            auto,
            values,
            has: Vec::new(),
        };
        r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
        r.play.joy.event(SrcEvent::Value(90, Element::button(0x120), 1.0), Instant::now());
        r.play.joy.event(SrcEvent::Value(90, Element::button(0x120), 0.0), Instant::now());
    }

    fn open_settings(r: &mut Rig) {
        r.play.set_menu(true);
        r.play.menu.system = true;
        r.play.menu.open_pages();
        r.frame(None);
        r.frame(None);
    }

    /// A wheel we know, as it is on a desk with nobody at it: it has said
    /// where each axis is. `poses`: it shows up as a gamepad.
    fn plug_known(r: &mut Rig, poses: bool) {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let (auto, usb, name) = match poses {
            true => (joy::Class::Pad, (0x046d, 0xc262), "Xbox controller"),
            false => (joy::Class::Named, (0x046d, 0xc24f), "G29"),
        };
        let rest = [(Element::axis(0), 0.0), (Element::axis(1), -1.0), (Element::axis(2), 1.0)];
        let values: Vec<_> = rest.into_iter().chain([(Element::button(0x120), 0.0)]).collect();
        let seen = Seen { id: 90, name: name.into(), usb: Some(usb), place: None, auto, values, has: Vec::new() };
        r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
        // (Its button is pressed: used, so it is told of.)
        for v in [1.0, 0.0] {
            r.play.joy.event(SrcEvent::Value(90, Element::button(0x120), v), Instant::now());
        }
        rest.into_iter().for_each(|(e, v)| r.play.joy.event(SrcEvent::Value(90, e, v), Instant::now()));
    }

    /// A made-up pedal set on its own plug, used.
    fn plug_pedals(r: &mut Rig) {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let values = vec![(Element::axis(0), -1.0), (Element::button(0x120), 0.0)];
        let (name, auto) = ("Sample pedals".into(), joy::Class::Named);
        let seen = Seen { id: 91, name, usb: Some((0x1209, 7)), place: None, auto, values, has: Vec::new() };
        r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
        for v in [1.0, 0.0] {
            r.play.joy.event(SrcEvent::Value(91, Element::button(0x120), v), Instant::now());
        }
    }

    /// An axis of it goes from `a` to `b`, by hand.
    fn turn(r: &mut Rig, axis: u16, a: f32, b: f32) {
        use joy::source::SrcEvent;
        for n in 1..=10 {
            let v = a + (b - a) * n as f32 / 10.0;
            let e = romset::bindings::joy::Element::axis(axis);
            r.play.joy.event(SrcEvent::Value(90, e, v), Instant::now());
        }
        r.frame(None);
    }

    /// Nobody moves for so long.
    fn hold(r: &mut Rig, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
            r.frame(None);
        }
    }

    /// The next page is there, and takes a press (a frame is a sixtieth).
    fn settle(r: &mut Rig) {
        (0..30).for_each(|_| r.frame(None));
    }

    /// Both ends and back to the middle, from the step that asks for it
    /// straight; `next` presses what has the focus.
    fn both_ends(r: &mut Rig, next: &impl Fn(&mut Rig)) {
        next(r);
        turn(r, 0, 0.0, -1.0);
        hold(r, 800);
        turn(r, 0, -1.0, 1.0);
        hold(r, 800);
        turn(r, 0, 1.0, 0.0);
        next(r);
    }

    fn both_pedals(r: &mut Rig, next: &impl Fn(&mut Rig)) {
        for (axis, rest) in [(1, -1.0), (2, 1.0)] {
            turn(r, axis, rest, -rest);
            turn(r, axis, -rest, rest);
            next(r);
        }
    }

    /// What the driving games' steering, gas and brake are set to, and what
    /// is known of the wheel's turn.
    fn drives_by(r: &Rig) -> (usize, Option<u16>) {
        let b = pages::controls::stand_in(&r.play.joy);
        let axes = 0..b.controls().analogs.len();
        let all = axes.filter(|i| !b.joy_for(romset::bindings::Slot::Axis(*i)).is_empty());
        (all.count(), r.play.joy.devices(None).iter().find(|d| d.connected).and_then(|d| d.rotation))
    }

    /// From a wheel plugged in at the launcher to driving, and to a finished
    /// set-up: by the keyboard, by a gamepad, and by a wheel that shows up as
    /// a gamepad for as long as it is one. The wheel itself never presses Next.
    #[test]
    fn a_new_player_gets_from_the_launcher_to_a_set_up_wheel() {
        fn key(r: &mut Rig) {
            r.frame(Some(egui::Key::Enter));
            settle(r);
        }
        fn pad(r: &mut Rig) {
            r.pad(Button::South);
            settle(r);
        }
        let start = |poses: bool| {
            let mut r = Rig::new();
            r.play.launcher.open = true;
            plug_known(&mut r, poses);
            r.play.menu.system = true;
            r.play.tell_devices(true);
            assert_eq!(r.play.launcher.waiting, Some(1), "the launcher's bar counts it");
            let said = r.play.menu.notice_texts().join(" ");
            assert!(said.contains("Logitech G"), "{said}");
            assert_eq!(drives_by(&r), (0, None));
            open_settings(&mut r);
            r
        };
        // Play now, by the keyboard: Set up, Play now, the steps.
        let mut r = start(false);
        key(&mut r);
        key(&mut r);
        both_ends(&mut r, &key);
        both_pedals(&mut r, &key);
        assert_eq!(drives_by(&r), (3, None));
        key(&mut r);
        assert!(!r.play.joy.busy() && r.play.menu.on_pages(), "Done leaves the steps");
        // All of it, by a gamepad: down once to Set up fully.
        let mut r = start(false);
        pad(&mut r);
        r.pad(Button::DPadDown);
        settle(&mut r);
        pad(&mut r);
        both_ends(&mut r, &pad);
        turn(&mut r, 0, 0.0, -0.2);
        hold(&mut r, 400);
        pad(&mut r);
        turn(&mut r, 0, -0.2, 0.0);
        // (Use the middle 270.)
        pad(&mut r);
        both_pedals(&mut r, &pad);
        for _ in 0..12 {
            if !r.play.joy.busy() {
                break;
            }
            // (A button for each thing asked for: skipped.)
            pad(&mut r);
        }
        assert_eq!(drives_by(&r), (3, Some(900)));
        // A wheel that shows up as a gamepad opens its set-up by itself. From
        // there on it is a wheel, and the keyboard goes on.
        let mut r = start(true);
        pad(&mut r);
        assert!(!r.play.joy.is_named(90));
        pad(&mut r);
        assert!(r.play.joy.is_named(90) && r.play.joy.busy());
        both_ends(&mut r, &key);
        both_pedals(&mut r, &key);
        assert_eq!(drives_by(&r).0, 3);
    }

    /// After a gun game Settings > Controls is about guns: the notice of a
    /// wheel leads to the driving games all the same.
    #[test]
    fn a_new_wheel_is_shown_where_it_is_of_use() {
        for alone in [true, false] {
            let mut r = Rig::new();
            let of = |k| romset::games::ALL.iter().find(|g| g.cabinet == k).unwrap();
            let (gun, car) = (of(romset::Cabinet::Gun), of(romset::Cabinet::Driving));
            r.play.launcher.open = true;
            plug_known(&mut r, false);
            if !alone {
                // (Two at once: neither is named.)
                plug_pedals(&mut r);
            }
            r.play.menu.system = true;
            r.play.tell_devices(true);
            r.play.menu.pages.offer_kinds(&[gun, car], Some(gun.cabinet));
            assert_eq!(r.play.menu.pages.controls_kind(), gun.cabinet);
            open_settings(&mut r);
            r.frame(None);
            assert_eq!(r.play.menu.pages.controls_kind(), car.cabinet);
            assert!(!r.play.menu.pages.has_noticed());
            // Its card has the focus: Set up, Play now.
            for _ in 0..2 {
                r.frame(Some(egui::Key::Enter));
                r.frame(None);
            }
            assert!(r.play.joy.busy() || !alone);
        }
    }

    #[test]
    fn a_or_start_lifts_a_held_start_and_the_game_never_sees_it() {
        use pad::Event::{Pressed, Released};
        let now = Instant::now();
        let held = || starting::Starting {
            cover: starting::Cover::new(0.0, Some(600), false),
            words: String::new(),
            from: egui::Rect::ZERO,
            picture: None,
            kind: romset::Kind::Racing,
        };
        let mut r = Rig::new();
        r.play.launcher.open = false;
        // (The logo at start-up takes the first press, as it should.)
        r.play.splash = splash::Splash::new(false);
        for button in [Button::South, Button::Start] {
            r.play.starting = Some(held());
            r.play.pad_event(Pressed(button), false, now);
            assert!(r.play.gate.keeps(button), "{button:?}: kept from the game");
            assert!(!r.play.starting.as_ref().unwrap().cover.held(), "and the start is lifted");
            assert!(!r.play.menu.open);
            r.play.pad_event(Released(button), false, now);
            assert!(!r.play.gate.keeps(button), "the next press is the game's");
        }
        // Another button goes to the game, and the start stays.
        r.play.starting = Some(held());
        r.play.pad_event(Pressed(Button::East), false, now);
        assert!(!r.play.gate.keeps(Button::East));
        assert!(r.play.starting.as_ref().unwrap().cover.held());
        // A loaded state is not held: A is the game's.
        let mut loaded = held();
        loaded.cover = starting::Cover::new(0.0, None, false);
        r.play.starting = Some(loaded);
        r.play.pad_event(Pressed(Button::South), false, now);
        assert!(!r.play.gate.keeps(Button::South));
    }

    /// View with Start is the menu's chord: View, which undoes on the
    /// settings screen, acts only when let go with nothing else pressed.
    #[test]
    fn view_then_start_closes_without_undoing() {
        let now = std::time::Instant::now();
        let mut r = Rig::new();
        r.open();
        let pad = |r: &mut Rig, ev| {
            r.play.pad_event(ev, true, now);
            std::mem::take(&mut r.play.navs).into_iter().map(|n| n.0).collect::<Vec<_>>()
        };
        use pad::Event::{Pressed, Released};
        assert_eq!(pad(&mut r, Pressed(Button::Select)), []);
        assert_eq!(pad(&mut r, Released(Button::Select)), [launcher::Nav::View]);
        assert_eq!(pad(&mut r, Pressed(Button::Select)), []);
        assert!(!pad(&mut r, Pressed(Button::Start)).contains(&launcher::Nav::View));
        assert!(!pad(&mut r, Released(Button::Select)).contains(&launcher::Nav::View));
    }

    /// The Controls page draws its picture in the player: the wheel's, then
    /// the pad's, and nothing once another section shows.
    #[test]
    fn the_controls_page_draws_its_pictures() {
        use figure::Art;
        let mut r = Rig::new();
        let has = |r: &Rig, a| r.play.menu.pages.texture(a).is_some_and(|t| r.drawn.contains(&t));
        r.open();
        r.play.menu.pages.open(pages::Section::Controls, false);
        let mut seen = Vec::new();
        for _ in 0..4 {
            r.frame(None);
            r.frame(None);
            seen.push([has(&r, Art::Wheel), has(&r, Art::PadOffset)]);
            r.pad(Button::RightTrigger2);
        }
        assert!(seen.contains(&[false, true]), "the pad's tab: {seen:?}");
        assert!(seen.contains(&[false, false]), "no art on the keyboard's or the shortcuts: {seen:?}");
        r.play.menu.pages.open(pages::Section::System, false);
        r.frame(None);
        assert!(!has(&r, Art::PadOffset) && !has(&r, Art::Wheel));
    }

    /// Full screen: F11 everywhere, Ctrl+Cmd+F on a Mac only, and no other F.
    #[test]
    fn the_full_screen_keys() {
        const NONE: ModifiersState = ModifiersState::empty();
        let both = ModifiersState::CONTROL | ModifiersState::SUPER;
        for mac in [false, true] {
            assert!(
                fullscreen_key(KeyCode::F11, NONE, mac) && fullscreen_key(KeyCode::F11, ModifiersState::SUPER, mac)
            );
            assert_eq!(fullscreen_key(KeyCode::KeyF, both, mac), mac);
            for held in [NONE, ModifiersState::CONTROL, ModifiersState::SUPER, both | ModifiersState::SHIFT] {
                assert!(!fullscreen_key(KeyCode::KeyF, held, mac), "{held:?}");
            }
        }
    }

    /// Left alone, the launcher rests under Settings as it does without it.
    #[test]
    fn the_launcher_rests_under_settings() {
        let mut r = Rig::new();
        open_settings(&mut r);
        (r.play.launcher.open, r.play.focused) = (true, true);
        let now = Instant::now();
        r.play.last_input = now;
        assert!(!r.play.launcher_should_rest(now));
        assert!(r.play.launcher_should_rest(now + LAUNCHER_REST));
        r.play.focused = false;
        assert!(r.play.launcher_should_rest(now));
    }

    #[test]
    fn a_still_horizon_asks_for_no_redraws() {
        let never = Duration::MAX;
        assert_eq!(idle_gap(false, false, never), LAUNCHER_CALM);
        assert_eq!(idle_gap(false, true, never), MENU_HEARTBEAT);
        assert_eq!(idle_gap(true, false, never), MENU_HEARTBEAT);
        // What egui wants sooner is not put off.
        assert_eq!(idle_gap(false, true, Duration::from_millis(5)), Duration::from_millis(5));
    }

    /// A hidden window is tried again a few times a second, not in a loop:
    /// a miss or two are tried again at once.
    #[test]
    fn a_hidden_launcher_waits_between_tries() {
        assert_eq!([0, 1, 2].map(|n| unseen_gap(n, false)), [None; 3]);
        assert_eq!(unseen_gap(3, false), Some(MENU_HEARTBEAT));
        assert_eq!(unseen_gap(u32::MAX, false), Some(MENU_HEARTBEAT));
        assert_eq!(unseen_gap(3, true), Some(photo::IDLE_POLL));
        use wgpu::CurrentSurfaceTexture as T;
        assert!(draw::unseen(&T::Occluded) && draw::unseen(&T::Timeout));
        assert!(!draw::unseen(&T::Lost) && !draw::unseen(&T::Outdated));
    }

    /// The launcher hidden: it rests though it has the focus and was just
    /// used, and goes on at once when it shows. A lost surface never waits.
    #[test]
    fn the_launcher_rests_while_hidden_and_wakes_when_shown() {
        let mut r = Rig::new();
        (r.play.launcher.open, r.play.focused) = (true, true);
        let now = Instant::now();
        r.play.last_input = now;
        r.play.launcher_missed(true);
        r.play.launcher_missed(true);
        assert!(r.play.idle_wake.is_none() && !r.play.can_idle(), "a hitch waits for nothing");
        r.play.launcher_missed(true);
        assert!(r.play.idle_wake.is_some() && r.play.can_idle() && r.play.launcher_should_rest(now));
        let at = r.play.idle_redraw_at.unwrap();
        assert!(at >= now + MENU_HEARTBEAT, "the next try is a heartbeat away");
        // Lost or out of date: at once.
        r.play.launcher_missed(false);
        assert!(r.play.idle_wake.is_none() && !r.play.can_idle() && !r.play.launcher_should_rest(now));
        // Shown again: no longer resting, and the quiet redraws are counted afresh.
        (0..5).for_each(|_| r.play.launcher_missed(true));
        r.play.menu_quiet = 9;
        r.play.launcher_seen();
        assert!(!r.play.can_idle() && !r.play.launcher_should_rest(now) && r.play.menu_quiet == 0);
        // A picture as usual leaves the count alone.
        r.play.menu_quiet = 2;
        r.play.launcher_seen();
        assert_eq!(r.play.menu_quiet, 2);
    }

    /// A hidden game's redraws keep to a grid of its frames, whatever the
    /// timers' lateness, and start afresh after a stall.
    #[test]
    fn a_hidden_games_redraws_do_not_drift() {
        let (t0, p) = (Instant::now(), Duration::from_millis(16));
        let mut at = next_try(None, t0, p);
        assert_eq!(at, t0 + p);
        for n in 2..100u32 {
            at = next_try(Some(at), at + Duration::from_millis(3), p);
            assert_eq!(at, t0 + p * n);
        }
        let late = at + Duration::from_millis(40);
        assert_eq!(next_try(Some(at), late, p), late + p);
    }

    /// The wait is for a window known to be hidden: not after a hitch, and
    /// over once it shows.
    #[test]
    fn a_hidden_game_waits_for_its_next_frame() {
        let mut r = Rig::new();
        r.play.launcher.open = false;
        let now = Instant::now();
        r.play.game_unseen = 2;
        assert_eq!((r.play.unseen_wait(now), r.play.unseen_next), (None, None));
        r.play.game_unseen = 3;
        assert_eq!(r.play.unseen_wait(now), None, "the first runs");
        let at = r.play.unseen_wait(now).expect("the next waits");
        assert!(at > now && at <= now + Duration::from_millis(20), "a game frame");
        assert_eq!(r.play.unseen_wait(at), None, "and runs when it is due");
        r.play.game_unseen = 0;
        assert_eq!((r.play.unseen_wait(now), r.play.unseen_next), (None, None));
    }

    /// The preview's texture: the window's size while a page wants it, freed
    /// once none does.
    #[test]
    fn the_previews_texture_goes_when_no_page_wants_it() {
        let Some((device, _)) = surround_gpu::tests::gpu(false) else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut egui = egui_wgpu::Renderer::new(&device, format, Default::default());
        let view = model2::video::View::new(384, 4.0 / 3.0, model2::video::Hud::Center);
        let mut slot = None;
        let mut frame = |size| {
            let live = live_slot(&mut slot, &device, &mut egui, format, size, view_rect(&view, (64, 0)));
            let held = slot.as_ref().map(|t| (t.id, t.size));
            (live, held, held.is_some_and(|(id, _)| egui.texture(&id).is_some()))
        };
        let (live, held, known) = frame(Some([640, 384]));
        let (live, id) = (live.unwrap(), held.unwrap().0);
        assert!(known && held.unwrap().1 == [640, 384] && live.texture == id);
        assert_eq!(live.uv.min, egui::pos2(0.1, 0.0));
        // The same size keeps it; a new one takes its place.
        assert_eq!(frame(Some([640, 384])).1.unwrap().0, id);
        let second = frame(Some([800, 384])).1.unwrap().0;
        assert_ne!(second, id);
        let (live, held, _) = frame(None);
        assert!(live.is_none() && held.is_none());
        assert!(egui.texture(&id).is_none() && egui.texture(&second).is_none());
    }

    /// The notice of a device leads to its card, and that to its set-up;
    /// leaving at any point leaves nothing measuring.
    #[test]
    fn a_new_device_is_set_up_from_its_notice() {
        let mut r = Rig::new();
        plug(&mut r);
        let n = r.play.joy.notice(None).expect("used, and nothing is bound to it");
        let said = r.play.menu.pages.notice(&[n], 1, false).unwrap();
        assert!(said.contains("Padix wheel"), "{said}");
        open_settings(&mut r);
        // "Set up", then "Play now": it is a wheel we know.
        let set_up = |r: &mut Rig| {
            for _ in 0..2 {
                r.frame(Some(egui::Key::Enter));
                r.frame(None);
            }
        };
        set_up(&mut r);
        assert!(r.play.joy.busy(), "Set up had the focus, and measures");
        r.esc();
        assert!(!r.play.joy.busy() && r.play.menu.on_pages(), "Esc leaves the set-up, not the screen");
        set_up(&mut r);
        assert!(r.play.joy.busy());
        r.play.set_menu(false);
        assert!(!r.play.joy.busy(), "closed from outside");
        // Looked at: the next time the screen opens where it always does.
        open_settings(&mut r);
        r.frame(Some(egui::Key::Enter));
        r.frame(None);
        assert!(!r.play.joy.busy());
    }

    /// The Players screen opened from the launcher has its game's controls,
    /// though no settings page is open.
    #[test]
    fn the_players_screen_keeps_its_games_controls() {
        let mut r = Rig::new();
        r.play.open_players("vcop2", None, true);
        r.frame(None);
        let game = romset::catalogue::find("vcop2").unwrap();
        assert!(r.play.screen_bindings(game).is_some());
    }

    /// A card's Buttons opens Controls on that device's tab; leaving them is
    /// the Players page again, over the launcher or over the pause panel.
    #[test]
    fn a_cards_buttons_opens_controls_and_leaving_them_comes_back() {
        use pages::controls::DeviceTab;
        for (tab, at) in [(DeviceTab::Devices, 0), (DeviceTab::Pad, 1), (DeviceTab::Keys, 2)] {
            for over_game in [false, true] {
                let mut r = Rig::new();
                r.play.launcher.open = true;
                if over_game {
                    r.play.launcher.open = false;
                    r.play.set_menu(true);
                    r.frame(None);
                }
                r.play.open_players("vcop2", None, true);
                r.play.open_buttons(tab);
                assert!(r.play.players.is_none() && r.play.menu.on_settings());
                r.frame(None);
                r.frame(None);
                assert_eq!(r.play.menu.pages.on_controls_tab(), at, "{over_game}");
                r.play.return_from_buttons();
                assert!(r.play.players.is_none(), "still on Controls");
                r.frame(Some(egui::Key::Escape));
                r.frame(None);
                r.play.return_from_buttons();
                assert!(r.play.players.is_some(), "{tab:?} {over_game}");
                assert_eq!(r.play.menu.open, over_game, "{tab:?}");
            }
        }
    }

    /// Closing the whole menu from those Controls over a game leaves Players
    /// too.
    #[test]
    fn closing_the_menu_over_a_game_from_buttons_leaves_players() {
        let mut r = Rig::new();
        r.play.launcher.open = false;
        r.play.set_menu(true);
        r.play.open_players("vcop2", None, true);
        r.play.open_buttons(pages::controls::DeviceTab::Pad);
        r.play.set_menu(false);
        r.play.return_from_buttons();
        assert!(r.play.players.is_none() && r.play.players_held.is_none());
    }

    /// Closing the menu under the Players page (a pad's Start) takes the page
    /// with it and ends a setting of players.
    #[test]
    fn the_players_page_goes_with_the_menu_under_it() {
        let mut r = Rig::new();
        r.play.set_menu(true);
        r.play.open_players("vcop2", None, true);
        r.play.who.start_setting();
        r.play.set_menu(false);
        assert!(r.play.players.is_none() && !r.play.who.setting());
    }

    /// Devices that wait are said once, together, and not over a game being
    /// played; the menus and the page count the same.
    #[test]
    fn devices_are_told_of_at_the_pause_once_and_counted_alike() {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let mut r = Rig::new();
        let press = |r: &mut Rig, id: usize| {
            let auto = joy::Class::Named;
            let values = vec![(Element::axis(0), 0.0), (Element::button(0x120), 0.0)];
            let name = format!("Sample {id}");
            let usb = Some([(0x346e, 2), (0x346e, 4), (0x346e, 5), (0x346e, 6)][id - 81]);
            let seen = Seen { id, name, usb, place: None, auto, values, has: Vec::new() };
            r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
            r.play.joy.event(SrcEvent::Value(id, Element::button(0x120), 1.0), Instant::now());
            r.play.joy.event(SrcEvent::Value(id, Element::button(0x120), 0.0), Instant::now());
        };
        (81..84).for_each(|id| press(&mut r, id));
        r.play.launcher.open = false;
        r.play.tell_devices(false);
        assert!(r.play.menu.notice_texts().is_empty() && !r.play.menu.pages.has_noticed(), "playing: silent");
        assert_eq!((r.play.menu.waiting, r.play.launcher.waiting), (None, None));
        let game = &romset::games::DAYTONA;
        r.play.launcher_bindings = Some(settings::load_bindings(game, r.play.joy.profile(game.cabinet)));
        for _ in 0..3 {
            r.play.tell_devices(true);
            assert_eq!(r.play.menu.notice_texts(), ["3 devices are not set up: open Settings to set them up"]);
            assert_eq!(r.play.menu.waiting, Some(3));
        }
        // The launcher, with whatever plays behind it, counts as its Settings do.
        r.play.launcher.open = true;
        r.play.menu.system = true;
        r.play.tell_devices(true);
        assert_eq!(r.play.launcher.waiting, Some(3));
        let b = pages::controls::stand_in(&r.play.joy);
        assert_eq!(pages::controls::Controls::attention(&r.play.joy, &b), Some(3));
        // One more: the count goes on, and a name is only for one alone.
        press(&mut r, 84);
        r.play.tell_devices(true);
        assert_eq!(r.play.menu.notice_texts().last(), Some(&"4 devices are not set up: open Settings to set them up"));
    }

    /// The notice leads to Controls once, onto the first card; from then on
    /// the screen opens where it always does. On Controls nothing covers the
    /// tabs.
    #[test]
    fn a_notice_leads_to_controls_once_and_never_lies_over_it() {
        use pages::Section;
        let mut r = Rig::new();
        r.play.launcher.open = true;
        plug(&mut r);
        r.play.menu.system = true;
        r.play.tell_devices(true);
        open_settings(&mut r);
        let (section, toast, _) = r.play.menu.pages.on();
        assert_eq!((section, toast), (Section::Controls, false));
        r.play.set_menu(false);
        for _ in 0..2 {
            open_settings(&mut r);
            assert_eq!(r.play.menu.pages.on().0, Section::Picture);
        }
        // Another one, while the screen is up elsewhere: a toast, until
        // Controls is opened.
        let n = joy::Notice {
            device: r.play.joy.devices(None)[0].key,
            name: "Sample wheel".into(),
            setup: joy::Setup::NotSetUp,
        };
        r.play.menu.pages.notice(std::slice::from_ref(&n), 1, true);
        r.frame(None);
        assert!(r.play.menu.pages.on().1);
        r.pad(Button::RightTrigger);
        r.pad(Button::RightTrigger);
        r.frame(None);
        assert_eq!((r.play.menu.pages.on().0, r.play.menu.pages.on().1), (Section::Controls, false));
        // And while Controls is up, its card is enough.
        r.play.menu.pages.notice(&[n], 1, true);
        r.frame(None);
        assert!(!r.play.menu.pages.on().1 && !r.play.menu.pages.has_noticed());
    }

    /// Controls opens on what the player has, however it is come to: a press
    /// on the devices' tab would bind a pad by its name.
    #[test]
    fn controls_opens_on_what_the_player_has() {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::Element;
        let connect = |r: &mut Rig, id: usize, name: &str, auto| {
            let values = vec![(Element::button(0x120), 0.0), (Element::axis(0), 0.0)];
            let seen = Seen {
                id,
                name: name.into(),
                usb: Some((0x1209, id as u16)),
                place: None,
                auto,
                values,
                has: Vec::new(),
            };
            r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
        };
        for direct in [true, false] {
            for (pad, wheel, tab) in [(false, false, 2), (true, false, 1), (true, true, 1), (false, true, 2)] {
                let mut r = Rig::new();
                if pad {
                    connect(&mut r, 80, "Sample pad", joy::Class::Pad);
                }
                if wheel {
                    connect(&mut r, 81, "Sample wheel", joy::Class::Named);
                }
                r.play.set_menu(true);
                r.play.menu.system = true;
                r.play.menu.open_pages();
                if direct {
                    r.play.menu.pages.open(pages::Section::Controls, true);
                }
                r.frame(None);
                if !direct {
                    r.pad(Button::RightTrigger);
                    r.pad(Button::RightTrigger);
                }
                assert_eq!(r.play.menu.pages.on_controls_tab(), tab, "pad {pad}, wheel {wheel}, direct {direct}");
                // It is chosen once: the player's own choice stays.
                r.play.menu.pages.controls_tab(3);
                r.frame(None);
                assert_eq!(r.play.menu.pages.on_controls_tab(), 3);
            }
        }
    }

    /// With no game Controls is about driving games: that is what it shows
    /// and what a change is saved for. The defaults for all games stay.
    #[test]
    fn a_tuning_changed_with_no_game_is_for_driving_games() {
        let mut r = Rig::new();
        let dead = |r: &mut Rig, set: &str| r.play.settings.resolve(set).0.wheel.dead;
        let driving = romset::scopes::Scope::Cabinet(romset::Cabinet::Driving);
        let mut v = GameSettings::default();
        v.wheel.dead = 5;
        r.play.settings.save_at(None, driving, &["wheel_dead"], &v, false).unwrap();
        // A game's own value is none of the page's.
        v.wheel.dead = 9;
        r.play
            .settings
            .save_at(Some("daytona"), romset::scopes::Scope::Game("daytona"), &["wheel_dead"], &v, false)
            .unwrap();
        let shown = |r: &mut Rig| {
            let before = r.play.settings.system_for("");
            let mut v = before.clone();
            pages::controls::lend(&r.play.settings.kind_values(pages::controls::STAND_IN), &mut v);
            (before, v)
        };
        let (before, mut v) = shown(&mut r);
        assert_eq!((before.wheel.dead, v.wheel.dead), (0, 5), "what the kind plays with");
        // Another section's change takes none of it along.
        v.sfx_db += 1.0;
        let db = v.sfx_db;
        r.play.keep_system_values(v, &before);
        assert_eq!((dead(&mut r, "vf2"), dead(&mut r, "srallyc")), (0, 5));
        assert_eq!(r.play.settings.resolve("vf2").0.sfx_db, db);
        // Its own does something, for the kind alone.
        let (before, mut v) = shown(&mut r);
        v.wheel.dead = 7;
        r.play.menu.pages.kept = vec!["wheel_dead"];
        r.play.keep_system_values(v, &before);
        assert_eq!(shown(&mut r).1.wheel.dead, 7);
        assert_eq!((dead(&mut r, "srallyc"), dead(&mut r, "vf2"), dead(&mut r, "daytona")), (7, 0, 9));
        assert_eq!(r.play.settings.system_for("").wheel.dead, 0);
        // And the row says where it is set.
        let at = r.play.settings.winner(None, pages::controls::STAND_IN, "wheel_dead").unwrap();
        assert_eq!(at.scope, driving);
        assert!(r.play.settings.winner(None, pages::controls::STAND_IN, "steer_lock").is_none());
    }

    /// The wheel's tuning is for every driving game; one with its own keeps it.
    #[test]
    fn a_tuning_changed_in_one_game_is_for_its_kind() {
        let mut r = Rig::new();
        let dead = |r: &mut Rig, set: &str| r.play.settings.resolve(set).0.wheel.dead;
        r.play.use_values("daytona");
        r.game = Some(&romset::games::DAYTONA);
        r.play.set_menu(true);
        r.play.menu.open_pages();
        r.play.menu.pages.open(pages::Section::Controls, false);
        r.play.menu.pages.controls_tab(0);
        plug(&mut r);
        r.frame(None);
        use egui::Key::{ArrowDown, ArrowRight, Enter};
        let step = |r: &mut Rig| {
            r.play.menu.pages.focus("tuning");
            r.frame(None);
            for key in [Enter, ArrowDown, ArrowRight] {
                r.frame(Some(key));
                r.frame(None);
            }
            let v = r.values.clone();
            assert!(v.wheel.dead > 0 && r.play.menu.pages.kept.contains(&"wheel_dead"));
            r.play.keep_values("daytona", v);
        };
        step(&mut r);
        let n = r.values.wheel.dead;
        assert_eq!((dead(&mut r, "daytona"), dead(&mut r, "srallyc"), dead(&mut r, "vf2")), (n, n, 0));
        let at = KEYS.iter().position(|k| *k == "wheel_dead").unwrap();
        assert!(r.play.sources[at] != settings::Source::Game, "no line of its own");
        // Its own line: what is changed there stays there.
        let mut own = r.values.clone();
        own.wheel.dead = n + 3;
        r.play.edit_values("daytona", own.clone());
        own.wheel.dead = n + 4;
        r.play.menu.pages.kept = vec!["wheel_dead"];
        r.play.keep_values("daytona", own);
        assert_eq!((dead(&mut r, "daytona"), dead(&mut r, "srallyc")), (n + 4, n));
    }

    /// From the launcher, a Model 3 set's tuning is for its kind too, as a
    /// Model 2 game's: the kind by the catalogue's entry (a Model 3 set's
    /// place, `model3/SET`, is no Model 2 game), as in a Model 3 game.
    #[test]
    fn a_tuning_changed_from_the_launcher_is_for_the_kind_on_both_boards() {
        for (set, other) in [("model3/scud", "daytona"), ("daytona", "model3/scud")] {
            let mut r = Rig::new();
            let dead = |r: &mut Rig, set: &str| r.play.settings.resolve(set).0.wheel.dead;
            r.play.use_values(set);
            let mut v = r.play.values.clone();
            v.wheel.dead = 7;
            r.play.menu.pages.kept = vec!["wheel_dead"];
            r.play.keep_values(set, v);
            assert_eq!((dead(&mut r, set), dead(&mut r, other), dead(&mut r, "vf2")), (7, 7, 0), "{set}");
            let at = KEYS.iter().position(|k| *k == "wheel_dead").unwrap();
            assert_eq!(r.play.sources[at], settings::Source::Cabinet, "{set}: no line of its own");
        }
    }

    /// Taken back where it was set, the kind's first, it is gone there, and
    /// not saved again for the game.
    #[test]
    fn a_tuning_is_taken_back_where_it_was_set() {
        use romset::scopes::Scope;
        let driving = Scope::Cabinet(romset::Cabinet::Driving);
        let mut r = Rig::new();
        let dead = |r: &mut Rig, set: &str| r.play.settings.resolve(set).0.wheel.dead;
        let mut v = GameSettings::default();
        for (scope, n) in [(driving, 5), (Scope::Game("daytona"), 9)] {
            v.wheel.dead = n;
            r.play.settings.save_at(Some("daytona"), scope, &["wheel_dead"], &v, false).unwrap();
        }
        for (scope, daytona, srallyc) in [(Scope::Game("daytona"), 5, 5), (driving, 0, 0)] {
            r.play.use_values("daytona");
            let shown = r.play.values.clone();
            let at = r.play.settings.winner(Some("daytona"), pages::controls::STAND_IN, "wheel_dead").unwrap();
            assert_eq!(at.scope, scope);
            r.play.menu.pages.dropped = vec![(scope, "wheel_dead")];
            r.play.keep_values("daytona", shown);
            assert_eq!((dead(&mut r, "daytona"), dead(&mut r, "srallyc")), (daytona, srallyc), "{scope:?}");
            assert_eq!(r.play.values.wheel.dead, daytona);
        }
        assert!(r.play.settings.winner(Some("daytona"), pages::controls::STAND_IN, "wheel_dead").is_none());
        // With no game, the kind's.
        v.wheel.dead = 6;
        r.play.settings.save_at(None, driving, &["wheel_dead"], &v, false).unwrap();
        let before = r.play.settings.system_for("");
        r.play.menu.pages.dropped = vec![(driving, "wheel_dead")];
        r.play.keep_system_values(before.clone(), &before);
        assert_eq!(dead(&mut r, "srallyc"), 0);
    }

    /// The Del key on the row, all the way to the settings: with a game and
    /// with none.
    #[test]
    fn del_on_a_tuning_row_takes_it_back_from_the_kind() {
        use romset::scopes::Scope;
        let driving = Scope::Cabinet(romset::Cabinet::Driving);
        let daytona = Some(&romset::games::DAYTONA);
        for (game, pad) in [(daytona, false), (None, false), (daytona, true), (None, true)] {
            let mut r = Rig::new();
            let mut v = GameSettings::default();
            v.wheel.dead = 5;
            r.play.settings.save_at(Some("daytona"), driving, &["wheel_dead"], &v, false).unwrap();
            r.game = game;
            r.play.set_menu(true);
            r.play.menu.system = game.is_none();
            let before = match game {
                Some(_) => {
                    r.play.use_values("daytona");
                    r.play.values.clone()
                }
                None => r.play.settings.system_for(""),
            };
            r.values = before.clone();
            r.play.menu.open_pages();
            r.play.menu.pages.open(pages::Section::Controls, false);
            r.play.menu.pages.controls_tab(0);
            plug(&mut r);
            r.frame(None);
            r.play.menu.pages.focus("tuning");
            r.frame(None);
            r.frame(Some(egui::Key::Enter));
            r.frame(None);
            r.play.menu.pages.focus("wheel_dead");
            r.frame(None);
            let keep = |r: &mut Rig| {
                let v = r.values.clone();
                match game {
                    Some(_) => r.play.keep_values("daytona", v),
                    None => r.play.keep_system_values(v, &before),
                }
            };
            // Del; or on a pad X.
            if pad {
                r.play.navs = vec![(launcher::Nav::Saves, false)];
                r.frame(None);
            } else {
                r.frame(Some(egui::Key::Delete));
            }
            keep(&mut r);
            // In Settings the kind's value goes. Over a game only that game
            // changes: it gets Settings' value as its own, and the other
            // driving games keep the kind's.
            let at = format!("with a game: {}, by pad: {pad}", game.is_some());
            let left = r.play.settings.winner(Some("daytona"), pages::controls::STAND_IN, "wheel_dead");
            assert_eq!(left.is_some(), game.is_some(), "{at}");
            assert_eq!(r.play.settings.resolve("daytona").0.wheel.dead, 0, "{at}");
            assert_eq!(r.play.settings.resolve("srallyc").0.wheel.dead != 0, game.is_some(), "{at}");
        }
    }

    /// The player starts with the devices of the folder it is given.
    #[test]
    fn the_start_up_load_reads_the_folder_it_is_given() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/start-joy");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let name = start_joy(d.clone()).files()[0].0.clone();
        // (Not text: it can't be read, which only a look in there finds out.)
        std::fs::write(d.join(&name), [0xff, 0xfe]).unwrap();
        let state = start_joy(d.clone()).files()[0].1.clone();
        assert!(matches!(state, joy::FileState::Unreadable(_)), "{state:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Out of the full screen the player started in, the window stands in the
    /// middle of its screen, and at its corner where it is no smaller.
    #[test]
    fn a_window_out_of_the_full_screen_is_in_the_middle() {
        let size = |w, h| winit::dpi::PhysicalSize::new(w, h);
        let at = |x, y| winit::dpi::PhysicalPosition::new(x, y);
        assert_eq!(middle((1920, 0), (2560, 1440), size(1280, 720)), at(2560, 360));
        assert_eq!(middle((0, 0), (1280, 800), size(1920, 1080)), at(0, 0));
        assert_eq!(title_of("Daytona USA 2 (Power Edition)"), "Daytona USA 2 (Power Edition) - reModel");
    }

    /// Settings closed in the middle of a drag holds nothing back.
    #[test]
    fn closing_the_menu_ends_a_held_write() {
        let mut r = Rig::new();
        r.play.set_menu(true);
        r.play.settings.hold_writes(true);
        r.play.set_menu(false);
        assert!(!r.play.settings.holds_writes());
    }

    /// A slider being dragged is the caller's once it is let go: no file and
    /// no look through every game for each step on the way.
    #[test]
    fn a_dragged_slider_is_kept_when_it_is_let_go() {
        let mut r = Rig::new();
        r.play.set_menu(true);
        r.play.menu.system = true;
        r.play.menu.open_pages();
        r.play.menu.pages.open(pages::Section::Controls, false);
        r.play.menu.pages.controls_tab(0);
        plug(&mut r);
        r.frame(None);
        r.play.menu.pages.focus("tuning");
        r.frame(None);
        r.frame(Some(egui::Key::Enter));
        r.frame(None);
        let at = |x: f32, down: bool| {
            let pos = egui::pos2(x, 400.0);
            let press = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: down,
                modifiers: Default::default(),
            };
            vec![egui::Event::PointerMoved(pos), press]
        };
        r.events(at(0.0, true));
        for x in [900.0, 0.0, 1000.0] {
            r.play.menu.pages.hold_slider("wheel_dead");
            r.events(at(x, true)[..1].to_vec());
            assert!(r.play.menu.pages.kept.is_empty() && r.values.wheel.dead == 0, "not yet");
        }
        r.events(at(1000.0, false));
        r.frame(None);
        assert_eq!(r.play.menu.pages.kept, ["wheel_dead"]);
        assert!(r.values.wheel.dead > 0);
    }

    /// A stick pushed to bind it is still pushed afterwards, and moves
    /// nothing until it has been back in the middle.
    #[test]
    fn a_stick_that_was_bound_moves_nothing_until_it_is_let_go() {
        use pad::Event;
        let mut r = listen(1);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        give(&mut r, Event::Axis(gilrs::Axis::LeftStickY, -1.0), at(0));
        r.frame(None);
        r.frame(None);
        assert!(!r.play.menu.pages_listen(), "bound");
        assert!(r.play.pad_nav.repeat(at(2000)).is_none(), "held on");
        give(&mut r, Event::Axis(gilrs::Axis::LeftStickY, -0.9), at(2100));
        assert!(r.play.navs.is_empty() && r.play.pad_nav.repeat(at(4000)).is_none());
        // Back in the middle, it is the menu's again.
        give(&mut r, Event::Axis(gilrs::Axis::LeftStickY, 0.0), at(4100));
        assert!(r.play.navs.is_empty());
        give(&mut r, Event::Axis(gilrs::Axis::LeftStickY, -1.0), at(4200));
        assert_eq!(r.play.navs, [(launcher::Nav::Down, false)]);
    }

    /// A picture of the screen changes nothing on it: not what was pressed,
    /// not a wait, not a set-up.
    #[test]
    fn a_still_screen_reads_nothing() {
        let mut r = listen(2);
        r.play.menu.pages.caught(None, romset::bindings::Capture::Key("KeyP".into()));
        r.play.menu.pages.still = true;
        r.frame(None);
        r.play.menu.pages.still = false;
        assert!(r.play.menu.pages_listen(), "the key still waits to be taken");
        r.frame(None);
        assert!(!r.play.menu.pages_listen());
    }

    /// Controls, on the pad's (`sub` 1) or the keyboard's (2) first binding,
    /// waiting for an input.
    fn listen(sub: usize) -> Rig {
        let mut r = Rig::new();
        r.play.set_menu(true);
        r.play.menu.system = true;
        r.play.menu.open_pages();
        r.play.menu.pages.open(pages::Section::Controls, true);
        r.play.menu.pages.controls_tab(0);
        r.frame(None);
        for _ in 0..sub {
            r.pad(Button::RightTrigger2);
        }
        assert!(!r.play.menu.pages_listen());
        r.pad(Button::South);
        assert!(r.play.menu.pages_listen(), "a binding was chosen");
        assert_eq!(r.play.menu.pages_listen_pad(), sub == 1);
        r
    }

    fn give(r: &mut Rig, ev: pad::Event, at: Instant) {
        if !r.play.pages_input(ev, Src::Player, at) {
            r.play.pad_event(ev, true, at);
        }
    }

    /// A controller being tried moves nothing: not the menu, not its tabs.
    /// B held ends it, B let go soon does not.
    #[test]
    fn a_tried_controller_moves_nothing_until_b_is_held() {
        use gilrs::{Axis, Button};
        use pad::Event::{Axis as Moved, Pressed, Released};
        let mut r = Rig::new();
        plug(&mut r);
        open_settings(&mut r);
        r.play.menu.pages.open(pages::Section::Controls, true);
        r.play.menu.pages.controls_tab(0);
        r.frame(None);
        r.play.menu.pages.focus("try-device");
        r.frame(None);
        r.pad(Button::South);
        assert!(r.play.menu.pages_tries() && r.play.menu.pages_listen_pad());
        let now = Instant::now();
        let at = r.play.menu.pages.on().2.map(String::from);
        for b in [Button::LeftTrigger2, Button::RightTrigger, Button::DPadDown, Button::South] {
            give(&mut r, Pressed(b), now);
            give(&mut r, Released(b), now);
        }
        give(&mut r, Moved(Axis::LeftStickY, -1.0), now);
        give(&mut r, Pressed(Button::East), now);
        r.frame(None);
        give(&mut r, Released(Button::East), now);
        r.frame(None);
        assert!(r.play.navs.is_empty() && r.play.pad_nav.repeat(now + Duration::from_secs(2)).is_none());
        assert!(r.play.menu.open && r.play.menu.pages_tries());
        assert_eq!(r.play.menu.pages.on().2.map(String::from), at);
        assert_eq!(r.play.menu.pages.on_controls_tab(), 0);
        let long = now.checked_sub(Duration::from_secs(2)).unwrap();
        give(&mut r, Pressed(Button::East), long);
        r.frame(None);
        assert!(!r.play.menu.pages_tries(), "ended");
        give(&mut r, Released(Button::East), now);
        r.frame(None);
        assert!(r.play.menu.on_pages(), "letting go of it is no Back");
        // Guide ends it too, and doesn't close the menu.
        r.pad(Button::South);
        assert!(r.play.menu.pages_tries(), "again");
        give(&mut r, Pressed(Button::Mode), now);
        r.frame(None);
        give(&mut r, Released(Button::Mode), now);
        r.frame(None);
        assert!(!r.play.menu.pages_tries() && r.play.menu.on_pages());
    }

    /// While the two sticks are asked for, gamepads answer and move nothing;
    /// keys work the buttons, and B held stops.
    #[test]
    fn the_two_stick_steps_hear_pads_and_keys_still_work_them() {
        use joy::source::{Seen, SrcEvent};
        use pad::Event::{Pressed, Released};
        let mut r = Rig::new();
        for id in [0, 1] {
            let (name, usb) = ("Example Arcade Stick".into(), Some((0x045e, 0x028e)));
            let seen = Seen { id, name, usb, place: None, auto: joy::Class::Pad, values: Vec::new(), has: Vec::new() };
            r.play.joy.event(SrcEvent::Connected(seen), Instant::now());
        }
        let von = romset::games::find("von").unwrap();
        r.game = Some(von);
        r.bindings = Some(romset::bindings::Bindings::defaults(&von.controls));
        r.play.set_menu(true);
        r.play.menu.open_pages();
        r.play.menu.pages.open(pages::Section::Controls, true);
        r.play.menu.pages.controls_tab(0);
        r.frame(None);
        r.play.menu.pages.focus("sticks");
        r.frame(None);
        r.pad(Button::South);
        assert!(r.play.menu.pages_asks_pads() && r.play.menu.pages_listen_pad());
        let now = Instant::now();
        // Nothing of a pad moves the page or its buttons.
        for b in [Button::DPadRight, Button::LeftTrigger2, Button::South, Button::East] {
            give(&mut r, Pressed(b), now);
            r.frame(None);
            give(&mut r, Released(b), now);
            r.frame(None);
        }
        assert!(r.play.navs.is_empty() && r.play.menu.pages_asks_pads());
        assert!(r.play.menu.open && r.play.menu.on_pages());
        // Right and Enter: Start again, then Esc leaves.
        r.frame(Some(egui::Key::ArrowRight));
        r.frame(Some(egui::Key::Enter));
        r.frame(None);
        assert!(r.play.menu.pages_asks_pads(), "started again");
        r.frame(Some(egui::Key::Escape));
        r.frame(None);
        assert!(!r.play.menu.pages_listen() && r.play.menu.on_pages(), "left");
        r.play.menu.pages.focus("sticks");
        r.frame(None);
        r.frame(Some(egui::Key::Enter));
        r.frame(None);
        assert!(r.play.menu.pages_asks_pads(), "again");
        let long = now.checked_sub(Duration::from_secs(2)).unwrap();
        give(&mut r, Pressed(Button::East), long);
        r.frame(None);
        assert!(!r.play.menu.pages_listen(), "B held stops");
        give(&mut r, Released(Button::East), now);
        r.frame(None);
        assert!(r.play.menu.on_pages(), "letting go of it is no Back");
    }

    #[test]
    fn a_key_is_caught_for_a_binding_and_moves_nothing() {
        let mut r = listen(2);
        r.play.menu.pages.caught(None, romset::bindings::Capture::Key("KeyP".into()));
        // (egui has the key as well.)
        r.frame(Some(egui::Key::P));
        assert!(!r.play.menu.pages_listen(), "bound");
        r.frame(None);
        assert!(r.play.menu.on_pages() && !r.play.menu.holds_keys());
        // The pad's B is no key: it cancels.
        let mut r = listen(2);
        r.pad(Button::East);
        assert!(!r.play.menu.pages_listen() && r.play.menu.on_pages());
    }

    #[test]
    fn b_is_an_input_when_let_go_and_cancels_when_held() {
        let mut r = listen(1);
        let now = Instant::now();
        // The wheel's row takes a stick: a button says so, and B did not cancel.
        give(&mut r, pad::Event::Pressed(Button::East), now);
        r.frame(None);
        assert!(r.play.menu.pages_listen(), "not yet known which");
        // Held for longer than the kit's wait.
        let mut r = listen(1);
        let long = Instant::now().checked_sub(Duration::from_secs(2)).unwrap();
        give(&mut r, pad::Event::Pressed(Button::East), long);
        r.frame(None);
        assert!(!r.play.menu.pages_listen(), "cancelled");
        give(&mut r, pad::Event::Released(Button::East), Instant::now());
        r.frame(None);
        assert!(r.play.menu.on_pages(), "letting go of it is no Back");
        // A stick is what it wants.
        let mut r = listen(1);
        give(&mut r, pad::Event::Axis(gilrs::Axis::RightStickX, 1.0), Instant::now());
        r.frame(None);
        r.frame(None);
        assert!(!r.play.menu.pages_listen() && r.play.menu.on_pages(), "bound");
        assert!(r.play.navs.is_empty());
    }

    /// Guide closes the whole menu from wherever it is: the panel, one of its
    /// pages, the settings, a field being typed into.
    #[test]
    fn guide_closes_the_whole_menu_from_any_page() {
        for place in 0..3 {
            let mut r = Rig::new();
            match place {
                0 => r.open(),
                1 => {
                    r.open();
                    r.play.menu.pages.open(pages::Section::Sound, true);
                    r.play.menu.open_pages();
                    r.frame(None);
                    r.frame(None);
                }
                _ => r.open_field(),
            }
            r.pad(Button::Mode);
            assert!(!r.play.menu.open, "{place}");
            // Opened again, it is the panel.
            r.play.set_menu(true);
            r.frame(None);
            assert!(r.play.menu.pages.panel() == Some(pages::Panel::Esc), "{place}");
        }
    }

    /// Photo mode's mouse as the window gives it: what is over the dock is
    /// the dock's (between its cells too, and with it hidden), a drag ends
    /// wherever the button is let go.
    #[test]
    fn the_mouse_over_the_photo_dock_leaves_the_camera_alone() {
        use winit::dpi::PhysicalPosition;
        use winit::event::{DeviceId, MouseButton, MouseScrollDelta, TouchPhase};
        let mut r = Rig::new();
        let opts = photo::Options {
            hud: false,
            hide_base: false,
            shading: None,
            bloom: 0,
            depth: true,
            blur: 1,
            shutter: 0.5,
            res: photo::Res::H(720),
        };
        r.play.photo = Some(photo::Mode::new(opts));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        r.play.photo.as_mut().unwrap().free = true;
        // An event, to the dock (egui) and to the player, then a frame.
        fn draw(r: &mut Rig, screen: egui::Rect, events: Vec<egui::Event>) {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let m = r.play.photo.as_mut().unwrap();
            let mut out = r.ctx.run_ui(input, |ui| drop(m.ui(ui.ctx(), screen, "")));
            out.textures_delta.clear();
        }
        let id = DeviceId::dummy();
        let go = |r: &mut Rig, at: egui::Pos2| {
            let position = PhysicalPosition::new(f64::from(at.x), f64::from(at.y));
            r.play.photo_pointer(&WindowEvent::CursorMoved { device_id: id, position }, &r.ctx.clone());
            draw(r, screen, vec![egui::Event::PointerMoved(at)]);
            draw(r, screen, Vec::new());
        };
        let button = |r: &mut Rig, at: egui::Pos2, down: bool| {
            let state = if down { ElementState::Pressed } else { ElementState::Released };
            let event = WindowEvent::MouseInput { device_id: id, state, button: MouseButton::Left };
            r.play.photo_pointer(&event, &r.ctx.clone());
            let button = egui::PointerButton::Primary;
            let e = egui::Event::PointerButton { pos: at, button, pressed: down, modifiers: Default::default() };
            draw(r, screen, vec![e]);
        };
        let wheel = |r: &mut Rig| {
            let delta = MouseScrollDelta::LineDelta(0.0, 1.0);
            let event = WindowEvent::MouseWheel { device_id: id, delta, phase: TouchPhase::Moved };
            r.play.photo_pointer(&event, &r.ctx.clone());
        };
        let camera = |r: &Rig| format!("{:?}", r.play.photo.as_ref().unwrap().camera);
        let dragging = |r: &Rig| r.play.photo.as_ref().unwrap().drag.is_some();
        draw(&mut r, screen, Vec::new());
        draw(&mut r, screen, Vec::new());
        for hidden in [false, true] {
            r.play.photo.as_mut().unwrap().ui = !hidden;
            draw(&mut r, screen, Vec::new());
            draw(&mut r, screen, Vec::new());
            let d = &r.play.photo.as_ref().unwrap().dock;
            let dock = d.rect.or(d.foot).expect("the dock, or its hint bar");
            // Its top left corner: the dock, and no button of it.
            let at = dock.min + egui::vec2(2.0, 4.0);
            let was = camera(&r);
            go(&mut r, at);
            button(&mut r, at, true);
            assert!(!dragging(&r), "hidden {hidden}: a press on the dock drags nothing");
            go(&mut r, at + egui::vec2(40.0, 0.0));
            button(&mut r, at + egui::vec2(40.0, 0.0), false);
            button(&mut r, at + egui::vec2(40.0, 0.0), true);
            button(&mut r, at + egui::vec2(40.0, 0.0), false);
            wheel(&mut r);
            assert_eq!(camera(&r), was, "hidden {hidden}");
            assert!(r.play.photo.as_ref().unwrap().pick.is_none(), "two clicks set no focus point");
        }
        // On the picture it is the camera's, and let go over the dock it ends.
        let above = egui::pos2(640.0, 200.0);
        let was = camera(&r);
        go(&mut r, above);
        button(&mut r, above, true);
        assert!(dragging(&r));
        go(&mut r, above + egui::vec2(60.0, 0.0));
        assert_ne!(camera(&r), was, "a drag orbits");
        r.play.photo.as_mut().unwrap().ui = true;
        draw(&mut r, screen, Vec::new());
        draw(&mut r, screen, Vec::new());
        let dock = r.play.photo.as_ref().unwrap().dock.rect.unwrap();
        go(&mut r, dock.center());
        button(&mut r, dock.center(), false);
        assert!(!dragging(&r), "let go over the dock");
        let was = camera(&r);
        go(&mut r, above);
        assert_eq!(camera(&r), was, "nothing goes on");
        wheel(&mut r);
        assert_ne!(camera(&r), was, "the wheel over the picture");
    }

    #[test]
    fn a_field_closes_first_then_the_screen() {
        for button in [Some(Button::East), Some(Button::Start), None] {
            let mut r = Rig::new();
            r.open_field();
            let press = |r: &mut Rig| match button {
                Some(b) => r.pad(b),
                None => r.esc(),
            };
            press(&mut r);
            assert!(r.play.menu.open && r.play.menu.on_pages(), "{button:?} left with the field open");
            assert!(!r.play.menu.holds_keys(), "{button:?} kept the field open");
            press(&mut r);
            assert!(!r.play.menu.open, "{button:?} did not close the screen");
            // And it opens again, with nothing left of the last time.
            r.open();
            assert!(!r.play.menu.holds_keys(), "{button:?}");
        }
    }
}

/// The launcher's side of a scan and of coming back to it, on a player with
/// no window.
#[cfg(test)]
mod launcher_call_tests {
    use super::*;

    #[test]
    fn a_scan_retries_previews_and_reads_the_places_and_so_does_coming_back() {
        // (A set no other test keeps saves for, and nothing of the tree's is touched.)
        let dir = saves::dir("manxtt");
        let file = dir.join("quick.save");
        if file.exists() {
            return eprintln!("skipped: {} is there", file.display());
        }
        let joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
        let mut play = Play::new(default_options(), Settings::for_test(), None, joy, false, None);
        let rom = play.settings.rom.clone();
        play.preview.failed.insert("manxtt", "not a zip archive".into(), &rom);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "REMODEL-SAVE-3\n").unwrap();
        let found = folders::Found {
            root: rom,
            sets: vec!["manxtt".into()],
            files: 1,
            readable: true,
            empty: false,
            denied: false,
        };
        play.apply_found(found);
        assert!(play.preview.failed.why("manxtt").is_none(), "tried again after a scan");
        assert_eq!(play.launcher.place().map(|p| p.from), Some(library::Start::Slot(0)));
        std::fs::remove_file(&file).unwrap();
        play.open_launcher();
        assert_eq!(play.launcher.place(), None, "read again on the way back");
    }
}

#[cfg(test)]
mod kept_tests {
    use super::{kept_for, preview};
    use std::path::{Path, PathBuf};

    #[test]
    fn a_start_takes_the_preview_s_chips_only_for_the_same_set_and_files() {
        let dir = std::env::temp_dir().join(format!("remodel-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("daytona.zip"), "one").unwrap();
        let stamp = preview::files(&dir, "daytona");
        let kept = || Some((dir.clone(), stamp.clone(), "daytona", 1));
        assert_eq!(kept_for(kept(), &dir, "daytona"), Some(1));
        assert_eq!(kept_for(kept(), &dir, "daytonas"), None);
        assert_eq!(kept_for(kept(), Path::new("/b"), "daytona"), None);
        assert_eq!(kept_for(None::<(PathBuf, preview::Files, &str, u8)>, &dir, "daytona"), None);
        // Replaced since.
        std::fs::write(dir.join("daytona.zip"), "another").unwrap();
        assert_eq!(kept_for(kept(), &dir, "daytona"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod failed_start_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A 2A game, whose states from before its timing changed are refused.
    const SET: &str = "srallyc";

    /// Every file under `dir` and what it holds (or that it can't be read).
    fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Result<Vec<u8>, u64>> {
        let mut out = BTreeMap::new();
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(snapshot(&path));
            } else {
                let len = entry.metadata().map_or(0, |m| m.len());
                out.insert(path.clone(), std::fs::read(&path).map_err(|_| len));
            }
        }
        out
    }

    /// A save of `SET` with its machine state said to be the older format's.
    fn old(save: &[u8]) -> Vec<u8> {
        let at = save.windows(2).position(|w| w[0] == b'\n' && w[1] == 0x78).expect("the compressed body") + 1;
        let mut raw = png::zlib::decompress(&save[at..]).unwrap();
        let n = 8 + b"REMODEL-STATE-".len();
        assert_eq!(raw[n], b'3', "a 2A state");
        raw[n] = b'2';
        [&save[..at], &png::zlib::compress(&raw)].concat()
    }

    #[test]
    fn a_start_from_a_save_that_does_not_load_writes_nothing() {
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        if !rom.join(SET).exists() && !rom.join(format!("{SET}.zip")).exists() {
            return eprintln!("skipped: no {SET} in {}", rom.display());
        }
        let joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
        let mut settings = Settings::for_test();
        settings.rom = rom;
        let mut opts = default_options();
        opts.sound = false;
        let mut play = Play::new(opts, settings, None, joy, false, None);
        let (data, dir) = (settings::data_dir().join(SET), saves::dir(SET));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&dir).unwrap();
        play.start_game_n(SET, library::Start::New, 0);
        let s = play.session.as_mut().expect("it starts");
        let good = model2::save_session_parts(&mut s.machine, None);
        play.session = None;
        let damaged = {
            let mut bytes = good.clone();
            let n = bytes.len();
            bytes[n - 64..].fill(0);
            bytes
        };
        let bad = [("old", Some(old(&good))), ("damaged", Some(damaged)), ("unreadable", None)];
        for (what, bytes) in &bad {
            // Load: a slot. Continue: the place kept.
            for from in [library::Start::Slot(1), library::Start::Resume] {
                let _ = std::fs::remove_dir_all(&data);
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(dir.join("resume.save"), "the good place, kept").unwrap();
                let file = saves::place_file(&dir, from);
                std::fs::write(&file, bytes.as_deref().unwrap_or(&good)).unwrap();
                if bytes.is_none() {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
                    }
                    if std::fs::read(&file).is_ok() {
                        continue; // (Run as root, or not Unix: nothing is unreadable.)
                    }
                }
                let before = snapshot(&data);
                play.menu.dismiss_errors();
                play.launcher.open = true;
                play.play_from_launcher(SET, from, 0);
                play.start_pending();
                assert!(play.session.is_none(), "{what} {from:?}: nothing is started");
                assert!(play.launcher.open, "{what} {from:?}");
                assert!(!play.menu.notice_texts().is_empty(), "{what} {from:?}: the reason is said");
                // Back to games, and out.
                play.leave_game();
                assert!(snapshot(&data) == before, "{what} {from:?}: the files changed");
            }
        }
        let _ = std::fs::remove_dir_all(&data);
    }
}

#[cfg(test)]
mod preview_volume_tests {
    use super::*;

    /// A change on a game's settings page is heard at once: the preview that
    /// runs beside the rows is sent the new mix, at the preview's level.
    #[test]
    fn the_volume_reaches_the_presented_previews_mix() {
        let game = romset::games::playable("daytona").unwrap();
        let roms = romset::RomSet {
            game,
            program: vec![0; 0x1000],
            chips: vec![Vec::new(); game.files.len()],
            sources: Vec::new(),
        };
        let mut settings = Settings::default();
        settings.no_write = true;
        let mut joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
        joy.no_write = true;
        let mut play = Play::new(default_options(), settings, None, joy, false, None);
        let (sound, mixes) = sound::Sound::deaf();
        let profile = play.joy.profile(game.cabinet);
        play.session = Some(Session {
            preview: true,
            presented: true,
            ..Session::new(game, model2::Machine::new(&roms), Some(sound), false, profile)
        });
        (play.values.sfx_db, play.values.music_db) = (-4.0, 2.0);
        play.apply_values();
        assert_eq!(mixes(), [(-4.0 + PREVIEW_DB, 2.0 + PREVIEW_DB)]);
        // As the channels show it, the preview's mix is left to its fades.
        play.session.as_mut().unwrap().presented = false;
        play.values.sfx_db = -6.0;
        play.apply_values();
        assert_eq!(mixes(), []);
    }
}

#[cfg(test)]
mod lost_controller_tests {
    use super::*;
    use players::wiring::{seen, PadEv};
    use players::{PadKey, Who};

    /// A two-player cabinet.
    const SET: &str = "vf2";

    fn pad(n: usize) -> gilrs::GamepadId {
        // SAFETY: an id is a `usize` alone (the size is checked as it is
        // compiled), and gilrs, which hands them out, is not here.
        unsafe { std::mem::transmute::<usize, gilrs::GamepadId>(n) }
    }

    fn says(play: &mut Play, n: usize, ev: PadEv) {
        let ctx = play.seating();
        let key = || {
            let name = format!("Pad {n}");
            (PadKey { uuid: name.clone(), name, serial: None, place: None }, "Wired".to_string())
        };
        seen(&mut play.who, pad(n), ev, false, key, &ctx.ctx(), Instant::now());
    }

    /// `SET` running with pads 1 and 2 set as its players; None without the
    /// game.
    fn playing() -> Option<Play> {
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        if !rom.join(SET).exists() && !rom.join(format!("{SET}.zip")).exists() {
            eprintln!("skipped: no {SET} in {}", rom.display());
            return None;
        }
        let mut joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
        joy.no_write = true;
        let mut settings = Settings::for_test();
        settings.rom = rom;
        let mut opts = default_options();
        opts.sound = false;
        let mut play = Play::new(opts, settings, None, joy, false, None);
        play.who = players::Players::default();
        play.launcher.open = false;
        play.start_game_n(SET, library::Start::New, 0);
        assert!(play.session.is_some(), "it starts");
        for n in [1, 2] {
            says(&mut play, n, PadEv::Here);
            let seating = play.seating();
            // (Apart: two that press together are one pad seen twice.)
            let at = Instant::now() + Duration::from_secs(n as u64);
            play.who.join(Who::Pad(pad(n)), players::presses::SHOULDERS, &seating.ctx(), at);
        }
        play.watch_players(Instant::now());
        assert!(!play.lost.is_up(), "everyone is here");
        Some(play)
    }

    fn gone(play: &Play) -> Option<Vec<usize>> {
        play.lost.up.as_ref().map(|l| l.players.clone())
    }

    /// Controller `n` says `said`, heard by `poll_pads`; `ago`: how long since.
    fn hears(play: &mut Play, n: usize, said: PadEv, named: bool, ago: Duration) {
        let name = format!("Pad {n}");
        let new = said == PadEv::Here || !play.who.knows(pad(n));
        let input = match said {
            PadEv::Down(b) => Some(pad::Event::Pressed(b)),
            PadEv::Up(b) => Some(pad::Event::Released(b)),
            _ => None,
        };
        let key = PadKey { uuid: name.clone(), name: name.clone(), serial: None, place: None };
        play.fake_pads.push(Heard {
            id: pad(n),
            said: Some(said),
            input,
            named,
            at: Instant::now().checked_sub(ago).unwrap(),
            name,
            vendor: None,
            key: new.then(|| (key, "Wired".to_string())),
        });
        play.poll_pads();
    }

    fn hear(play: &mut Play, n: usize, said: PadEv) {
        hears(play, n, said, false, Duration::ZERO);
    }

    fn press(play: &mut Play, n: usize, b: gilrs::Button) {
        hear(play, n, PadEv::Down(b));
    }

    fn lift(play: &mut Play, n: usize, b: gilrs::Button) {
        hear(play, n, PadEv::Up(b));
    }

    /// Both shoulders of controller `n` held long enough to join.
    fn shoulders(play: &mut Play, n: usize) {
        let ago = Duration::from_secs(2) + Duration::from_millis(200 * n as u64);
        // (A box takes no join in its first second.)
        if let Some(lost) = &mut play.lost.up {
            lost.age();
        }
        for b in [gilrs::Button::LeftTrigger, gilrs::Button::RightTrigger] {
            hears(play, n, PadEv::Down(b), false, ago);
        }
        play.poll_pads();
        for b in [gilrs::Button::LeftTrigger, gilrs::Button::RightTrigger] {
            lift(play, n, b);
        }
    }

    /// `set` running, with these pads there and set as players in this order.
    fn running(set: &str, pads: &[usize], change: impl FnOnce(&mut Options)) -> Option<Play> {
        let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
        if !rom.join(set).exists() && !rom.join(format!("{set}.zip")).exists() {
            eprintln!("skipped: no {set} in {}", rom.display());
            return None;
        }
        let mut joy = joy::Joy::load(std::env::temp_dir().join("remodel-no-such-folder"));
        joy.no_write = true;
        let mut settings = Settings::for_test();
        settings.rom = rom;
        let mut opts = default_options();
        opts.sound = false;
        change(&mut opts);
        let mut play = Play::new(opts, settings, None, joy, false, None);
        play.who = players::Players::default();
        play.launcher.open = false;
        play.start_game_n(set, library::Start::New, 0);
        assert!(play.session.is_some(), "it starts");
        // (A first press would only skip it.)
        play.splash.skip();
        play.who.start_setting();
        for &n in pads {
            hear(&mut play, n, PadEv::Here);
        }
        for &n in pads {
            let seating = play.seating();
            let at = Instant::now() + Duration::from_secs(n as u64);
            play.who.join(Who::Pad(pad(n)), players::presses::SHOULDERS, &seating.ctx(), at);
        }
        play.who.end_setting();
        play.poll_pads();
        assert!(!play.lost.is_up(), "everyone is here");
        Some(play)
    }

    /// Past the box's deaf second, a frame of it with what the pads gave the
    /// menus, and what was answered done.
    fn answers(play: &mut Play, ctx: &egui::Context) -> Option<lost::Answer> {
        let seating = play.seating();
        let later = Instant::now() + Duration::from_secs(2);
        let navs = presses(&std::mem::take(&mut play.navs));
        let mut out = None;
        // (A move and a press a frame apart, as they are pressed.)
        let each = navs.chunks(1).flat_map(|n| [n, &[]]);
        for navs in std::iter::once(&[][..]).chain(each) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let lost = play.lost.up.as_mut()?;
            let who = &mut play.who;
            let mut full = ctx.run_ui(input, |ui| {
                out = out.or(lost.frame(who, ui.ctx(), navs, &seating.ctx(), later));
            });
            full.textures_delta.clear();
        }
        if let Some(out) = out {
            play.lost_answer(out);
        }
        out
    }

    /// Frames run as the window's redraws would, to `to` or past it.
    fn run_to(play: &mut Play, to: u64) {
        for _ in 0..to {
            play.poll_pads();
            if play.session.as_ref().unwrap().machine.frames >= to {
                return;
            }
            play.emulate().expect("it runs");
        }
        panic!("stuck at frame {}", play.session.as_ref().unwrap().machine.frames);
    }

    fn at(play: &mut Play) -> (u64, u64) {
        let s = play.session.as_mut().unwrap();
        (s.machine.frames, s.machine.bus.state_hash())
    }

    /// A recorded run in which a controller is lost under the box and another
    /// takes its place plays back to the same state.
    #[test]
    fn a_recording_with_a_controller_lost_and_replaced_plays_back_the_same() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../out/scratch/lost-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = dir.join("lost").display().to_string();
        let Some(mut p) = running("vf2", &[1], |o| {
            o.record = Some(Some(name.clone()));
            o.fast = true;
        }) else {
            return;
        };
        let ctx = crate::kit::gallery::context(egui::vec2(1280.0, 720.0));
        // The keyboard is player 1, so its keys are in the recording, and the
        // pad player 2.
        p.who.start_setting();
        let seating = p.seating();
        p.who.join(Who::Desk, players::presses::SPACE, &seating.ctx(), Instant::now() + Duration::from_secs(9));
        p.who.join(
            Who::Pad(pad(1)),
            players::presses::SHOULDERS,
            &seating.ctx(),
            Instant::now() + Duration::from_secs(11),
        );
        p.who.end_setting();
        let coins = |p: &mut Play, from: u64| {
            for (i, key) in [KeyCode::Digit5, KeyCode::Digit1].into_iter().enumerate() {
                p.game_key(key, true, false, false);
                run_to(p, from + 60 * (i as u64 + 1));
                p.game_key(key, false, false, false);
            }
        };
        coins(&mut p, 0);
        hear(&mut p, 1, PadEv::Gone);
        assert_eq!(gone(&p), Some(vec![1]));
        let stopped = at(&mut p);
        for _ in 0..20 {
            p.emulate().expect("it waits");
        }
        assert_eq!(at(&mut p), stopped, "no frames under the box");
        hear(&mut p, 3, PadEv::Here);
        shoulders(&mut p, 3);
        press(&mut p, 3, gilrs::Button::South);
        lift(&mut p, 3, gilrs::Button::South);
        p.navs.clear();
        press(&mut p, 3, gilrs::Button::South);
        assert_eq!(answers(&mut p, &ctx), Some(lost::Answer::Resume));
        lift(&mut p, 3, gilrs::Button::South);
        coins(&mut p, stopped.0);
        run_to(&mut p, 400);
        let end = at(&mut p);
        let path = p.rec.as_ref().expect("recording").path();
        p.leave_game();

        let mut q = running("vf2", &[], |o| o.fast = true).unwrap();
        q.leave_game();
        q.launcher.open = false;
        q.live = Some(live::Live::open(&path, live::Timing::Frame).unwrap_or_else(|e| panic!("{e}")));
        q.start_game_n("vf2", library::Start::New, 0);
        q.live_begin();
        run_to(&mut q, end.0);
        assert!(!q.live.as_ref().unwrap().failed, "a hash on the way differs");
        assert_eq!(at(&mut q), end);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_one_player_game_shows_the_box_too() {
        let Some(mut p) = running("daytona", &[1], |_| {}) else { return };
        hear(&mut p, 1, PadEv::Gone);
        assert_eq!(gone(&p), Some(vec![0]));
    }

    #[test]
    fn what_answers_the_box_never_reaches_the_game() {
        use gilrs::Button as B;
        let Some(mut p) = running("vf2", &[1, 2], |_| {}) else { return };
        let ctx = crate::kit::gallery::context(egui::vec2(1280.0, 720.0));
        hear(&mut p, 2, PadEv::Gone);
        for b in [B::DPadRight, B::South] {
            press(&mut p, 1, b);
        }
        assert_eq!(answers(&mut p, &ctx), Some(lost::Answer::PlayOn));
        assert!(p.hub.gate_mut(pad(1)).keeps(B::South), "A is kept until let go");
        lift(&mut p, 1, B::South);
        assert!(!p.hub.gate_mut(pad(1)).keeps(B::South));

        // Keys and clicks, held over the answer and repeating after it.
        hear(&mut p, 2, PadEv::Here);
        p.lost.waived.clear();
        p.who.start_setting();
        for n in [1, 2] {
            let seating = p.seating();
            let at = Instant::now() + Duration::from_secs(n as u64);
            p.who.join(Who::Pad(pad(n)), players::presses::SHOULDERS, &seating.ctx(), at);
        }
        p.who.end_setting();
        p.watch_players(Instant::now());
        hear(&mut p, 2, PadEv::Gone);
        assert!(p.lost.is_up());
        p.game_key(KeyCode::Enter, true, false, false);
        p.game_button(0, true);
        assert!(p.keys.is_empty() && p.mouse_buttons == [false; 2], "nothing under the box");
        p.lost_answer(lost::Answer::PlayOn);
        p.game_key(KeyCode::Enter, true, true, false);
        assert!(p.keys.is_empty(), "a held key's repeat");
        p.game_key(KeyCode::Enter, false, false, false);
        p.game_key(KeyCode::Enter, true, false, false);
        assert!(p.keys.contains(&KeyCode::Enter), "pressed afresh it is the game's");
    }

    #[test]
    fn a_run_nobody_sits_at_has_no_box() {
        let Some(mut p) = running("vf2", &[1, 2], |o| o.frames = Some(100)) else { return };
        hear(&mut p, 2, PadEv::Gone);
        assert!(!p.lost.is_up());
    }

    #[test]
    fn leaving_setting_any_way_but_done_puts_the_setup_back() {
        let Some(mut p) = running("vf2", &[1, 2], |_| {}) else { return };
        p.set_menu(true);
        p.open_players_in_game();
        p.who.start_setting();
        p.who.start_again();
        shoulders(&mut p, 1);
        assert_eq!(p.who.count_in(&p.seating().ctx()), 1, "one joined");
        // Guide closes it all, halfway.
        press(&mut p, 1, gilrs::Button::Mode);
        assert!(!p.menu.open && p.players.is_none());
        assert_eq!(p.who.count_in(&p.seating().ctx()), 2, "as before");
    }

    #[test]
    fn play_together_opens_players_setting() {
        let Some(mut p) = running("vf2", &[], |_| {}) else { return };
        p.leave_game();
        p.launcher.open = true;
        p.open_players("vf2", None, true);
        assert!(p.who.setting());
        assert_eq!(p.players.as_ref().map(|s| s.n), Some(2), "two places waiting");
    }

    #[test]
    fn a_join_on_the_box_counts_only_while_somebody_is_missing() {
        let Some(mut p) = running("vf2", &[1], |_| {}) else { return };
        hear(&mut p, 1, PadEv::Gone);
        hear(&mut p, 1, PadEv::Here);
        assert_eq!(gone(&p), Some(vec![]), "back, the box still up");
        hear(&mut p, 3, PadEv::Here);
        shoulders(&mut p, 3);
        assert_eq!(p.who.seat(Who::Pad(pad(3)), &p.seating().ctx()), None);
    }

    #[test]
    fn a_wheel_answers_the_box() {
        use gilrs::Button as B;
        let Some(mut p) = running("daytona", &[1], |_| {}) else { return };
        let ctx = crate::kit::gallery::context(egui::vec2(1280.0, 720.0));
        hear(&mut p, 1, PadEv::Gone);
        hear(&mut p, 1, PadEv::Here);
        // A wheel (read as a named device) that is nobody's: any button.
        hears(&mut p, 5, PadEv::Here, true, Duration::ZERO);
        hears(&mut p, 5, PadEv::Down(B::South), true, Duration::ZERO);
        assert_eq!(answers(&mut p, &ctx), Some(lost::Answer::Resume));
        // Its paddle moves to the other button.
        hear(&mut p, 1, PadEv::Gone);
        hears(&mut p, 1, PadEv::Here, false, Duration::ZERO);
        p.watch_players(Instant::now());
        hears(&mut p, 5, PadEv::Down(B::LeftTrigger), true, Duration::ZERO);
        hears(&mut p, 5, PadEv::Down(B::South), true, Duration::ZERO);
        assert_eq!(answers(&mut p, &ctx), Some(lost::Answer::Players));
    }

    /// Controllers 1 and 2 playing, the page up with setting under way.
    fn set_again() -> Option<Play> {
        let mut p = running("vf2", &[1, 2], |_| {})?;
        p.set_menu(true);
        p.open_players_in_game();
        p.who.start_setting();
        Some(p)
    }

    #[test]
    fn a_controller_unplugged_while_setting_is_gone_after_back() {
        let Some(mut p) = set_again() else { return };
        hear(&mut p, 2, PadEv::Gone);
        p.set_menu(false);
        p.watch_players(Instant::now());
        assert_eq!(gone(&p), Some(vec![1]));
    }

    #[test]
    fn a_controller_that_returns_while_setting_is_there_after_back() {
        let Some(mut p) = running("vf2", &[1, 2], |_| {}) else { return };
        hear(&mut p, 2, PadEv::Gone);
        p.lost_answer(lost::Answer::Players);
        p.who.start_setting();
        hear(&mut p, 2, PadEv::Here);
        p.set_menu(false);
        p.watch_players(Instant::now());
        assert!(!p.lost.is_up(), "it is back: {:?}", gone(&p));
    }

    #[test]
    fn a_wheel_button_held_as_the_box_closes_is_not_the_games() {
        use joy::source::{Seen, SrcEvent};
        use romset::bindings::joy::{Element, JoyToken, Part};
        let Some(mut p) = running("daytona", &[1], |_| {}) else { return };
        let element = Element::button(0x120);
        let seen = Seen {
            id: 90,
            name: "Sample wheel".into(),
            usb: Some((0x1209, 77)),
            place: None,
            auto: joy::Class::Named,
            values: vec![(element, 0.0)],
            has: Vec::new(),
        };
        p.joy.event(SrcEvent::Connected(seen), Instant::now());
        let device = p.joy.devices(None).iter().map(|d| d.key).find(|&k| p.joy.id_of(k) == Some(90)).unwrap();
        let token = JoyToken { device, element, part: Part::Whole };
        let value = |p: &mut Play, v| p.joy.event(SrcEvent::Value(90, element, v), Instant::now());
        hear(&mut p, 1, PadEv::Gone);
        value(&mut p, 1.0);
        p.lost_answer(lost::Answer::Resume);
        assert!(!p.joy.button(&token), "held over the answer");
        value(&mut p, 0.0);
        value(&mut p, 1.0);
        assert!(p.joy.button(&token), "pressed afresh it is the game's");
    }

    #[test]
    fn the_game_pages_row_opens_players_as_it_is() {
        let Some(mut p) = running("vf2", &[], |_| {}) else { return };
        p.leave_game();
        p.launcher.open = true;
        p.open_players("vf2", None, false);
        assert!(p.players.is_some());
        assert!(!p.who.setting(), "only Play together asks who plays");
    }

    /// The launcher up, no controller told of.
    fn at_home() -> Option<Play> {
        let mut p = running("vf2", &[], |_| {})?;
        p.leave_game();
        p.launcher.open = true;
        p.who.settle_arrivals();
        Some(p)
    }

    /// Controllers that come at the same moment; `named`: read as a wheel is.
    fn arrive(play: &mut Play, pads: &[(usize, bool)]) {
        for &(n, named) in pads {
            let name = format!("Pad {n}");
            let key = PadKey { uuid: name.clone(), name: name.clone(), serial: None, place: None };
            play.fake_pads.push(Heard {
                id: pad(n),
                said: Some(PadEv::Here),
                input: None,
                named,
                at: Instant::now(),
                name,
                vendor: None,
                key: Some((key, "Wired".to_string())),
            });
        }
        play.poll_pads();
    }

    #[test]
    fn two_controllers_arriving_together_are_told_of_one_after_the_other() {
        let Some(mut p) = at_home() else { return };
        arrive(&mut p, &[(5, false), (6, false)]);
        assert_eq!(p.launcher.told_of(), Some("Pad 5"));
        p.poll_pads();
        assert_eq!(p.launcher.told_of(), Some("Pad 5"), "it has its time");
        p.who.age_note(Duration::from_secs(9));
        p.poll_pads();
        assert_eq!(p.launcher.told_of(), Some("Pad 6"));
    }

    #[test]
    fn a_wheel_not_set_up_takes_nobodys_note() {
        use joy::source::{Seen, SrcEvent};
        let Some(mut p) = at_home() else { return };
        let seen = Seen {
            id: 90,
            name: "Sample wheel".into(),
            usb: Some((0x1209, 77)),
            place: None,
            auto: joy::Class::Named,
            values: Vec::new(),
            has: Vec::new(),
        };
        p.joy.event(SrcEvent::Connected(seen), Instant::now());
        arrive(&mut p, &[(90, true), (6, false)]);
        assert_eq!(p.launcher.told_of(), Some("Pad 6"));
    }

    /// One scenario after another on one game, which takes a while to start.
    #[test]
    fn a_lost_controller_pauses_the_game_under_a_box() {
        let Some(mut p) = playing() else { return };
        let now = Instant::now();

        // Lost in play: the box, and keys held are let go of.
        p.keys.insert(KeyCode::KeyZ);
        says(&mut p, 2, PadEv::Gone);
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![1]));
        assert!(p.keys.is_empty(), "a held key does not reach the game");
        // It comes back by itself: the box stays, to be answered.
        says(&mut p, 2, PadEv::Here);
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![]));
        p.lost_answer(lost::Answer::Resume);
        p.watch_players(now);
        assert!(!p.lost.is_up());

        // Lost under a menu: the box once the menu is closed, both at once.
        p.set_menu(true);
        says(&mut p, 1, PadEv::Gone);
        says(&mut p, 2, PadEv::Gone);
        p.watch_players(now);
        assert!(!p.lost.is_up(), "not under the menu");
        p.set_menu(false);
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![0, 1]));

        // Lost in photo mode: the box once it is left.
        p.lost_answer(lost::Answer::PlayOn);
        p.leave_game();
        p.launcher.open = false;
        for n in [1, 2] {
            says(&mut p, n, PadEv::Here);
        }
        p.start_game_n(SET, library::Start::New, 0);
        p.watch_players(now);
        p.enter_photo().expect("photo mode");
        says(&mut p, 1, PadEv::Gone);
        says(&mut p, 2, PadEv::Gone);
        p.watch_players(now);
        assert!(!p.lost.is_up(), "not over photo mode");
        p.photo = None;
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![0, 1]));

        // A state loaded under it changes nothing of who is there.
        p.save_slot(1);
        assert!(p.load_slot(1));
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![0, 1]));

        // Playing on without them: not asked again, everything plays.
        p.lost_answer(lost::Answer::PlayOn);
        p.watch_players(now);
        assert!(!p.lost.is_up());
        let seating = p.seating();
        assert_eq!(p.who.plays(Who::Desk, &seating.ctx()), Some(0), "nobody whole: every device plays");

        // A new game: asked again. Players opens the page over the menu, and
        // Back and Resume come to the box again while the controller is away.
        for n in [1, 2] {
            says(&mut p, n, PadEv::Here);
        }
        p.leave_game();
        p.launcher.open = false;
        p.start_game_n(SET, library::Start::New, 0);
        p.watch_players(now);
        assert!(!p.lost.is_up());
        says(&mut p, 2, PadEv::Gone);
        p.watch_players(now);
        p.lost_answer(lost::Answer::Players);
        assert!(p.menu.open && p.players.is_some());
        p.watch_players(now);
        assert!(!p.lost.is_up(), "not over the page");
        p.set_menu(false);
        p.watch_players(now);
        assert_eq!(gone(&p), Some(vec![1]));

        // Play on without one: the other stays theirs alone.
        p.lost_answer(lost::Answer::PlayOn);
        p.watch_players(now);
        assert!(!p.lost.is_up());
        let seating = p.seating();
        assert_eq!(p.who.plays(Who::Desk, &seating.ctx()), None);
        assert_eq!(p.who.plays(Who::Pad(pad(1)), &seating.ctx()), Some(0));

        // A scripted or replayed run has no controllers to lose.
        says(&mut p, 2, PadEv::Here);
        p.watch_players(now);
        p.session.as_mut().unwrap().script = Some(Default::default());
        says(&mut p, 2, PadEv::Gone);
        p.watch_players(now);
        assert!(!p.lost.is_up());
    }
}
