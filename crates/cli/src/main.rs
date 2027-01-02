mod answer;
mod artwork;
mod bezel_cmd;
mod camera_scan;
mod catalogue;
mod catalogue_viewer;
mod coverage;
mod crawl;
mod depth_check;
mod ff_trace;
mod flicker_check;
mod gates;
mod geo_check;
mod glyphs;
mod gpu_check;
mod img_cmd;
mod light_report;
mod lighting_check;
mod link_net;
mod link_run;
mod look_render;
mod m3;
mod m3_between;
mod m3_link_net;
mod m3_link_run;
mod m3_manifest;
mod m3_ram;
mod m3_replay;
mod m3_run_ahead;
mod m3_sound;
#[cfg(all(feature = "serve", unix))]
mod moves;
mod music;
mod pack_check;
mod pack_gates;
mod pack_layers;
mod pack_lint;
mod pack_log_run;
mod probe;
mod ram;
mod recomp_crates;
mod recording_cmd;
mod replay;
mod run_ahead;
mod scene;
#[cfg(all(feature = "serve", unix))]
mod serve;
#[cfg(all(feature = "serve", unix))]
mod session;
mod sharc;
mod sharing;
mod sharing_cmd;
mod sharing_collect;
mod sound_render;
mod soundtrack;
mod spec_stats;
#[cfg(all(feature = "serve", unix))]
mod spine;
mod studio;
mod studio_answer;
mod studio_img;
mod studio_text;
mod temporal_check;
mod temporal_probe;
mod texmap;
mod texmap_viewer;
mod texpack;
mod texpack_materials;
mod texpack_upscale;
mod tgp2a;
mod tgp_check;
mod tgp_disasm;
mod tour;

use analyze::{explore, read_boot, Image, Trace};
use romset::{games, RomSet};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: remodel [--game ID] [--rom DIR] <command>

options:
  -V, --version        print the version and exit
  --game ID            game manifest to use (default topskatr)
  --rom DIR            directory of unpacked chips (default rom)
  --geo-trace FRAME    record geometrizer port writes during FRAME of `run`
                       to out/GAME/geo-FRAME.txt (plus buffer RAM dump)
  --height N           snapshot height in pixels (enhancement; default 384)
  --aspect W:H         snapshot aspect ratio, e.g. 16:9 or 21:9 (default 4:3);
                       wider than 4:3 shows more of the 3D scene at the sides
  --hud center|edges   wide views: keep the HUD centred, or move each HUD
                       element to the nearest screen edge
  --aa N               snapshots and the GPU checks (gpu-check, depth-check,
                       pack-check): anti-aliasing with N samples a
                       pixel (4, 8, ...; default off). The software renderer
                       supersamples (draws ceil(sqrt(N)) times larger in each
                       direction and averages); gpu-check turns on the GPU's
                       multisampling to match (4 or 8)
  --depth              snapshots, gpu-check, pack-check, temporal-probe,
                       temporal-check: a depth buffer from each
                       vertex's 1/z, per window, instead of drawing in the
                       game's order (model2::raster::depth_value; default off)
  --input SCRIPT       scripted inputs for `run`, by the game's input names
                       (`remodel --game ID inputs` lists them), e.g. for
                       topskatr coin1@1100-1105,start@1300-1305,curving=0x40@1400-1500;
                       coin-start is the game's own coin-up and start
  --dump-textures DIR  at each `run` snapshot, write every distinct 3D texture
                       and tile pattern drawn to DIR as PNG, plus DIR/index.txt
  --sky-log FROM       `run`: from frame FROM, whether the game's sky panorama
                       (the ROM data wide views draw the sides from) is found
                       in its tile map each frame, and whether the columns the
                       game streams are the ROM's where the scroll puts them
                       (a summary at the end; `make sky-check`)
  --no-diagnostics     leave out `run`'s register access log and TGP call statistics (faster)
  --fresh-eeprom       `run` starts from a blank EEPROM and saves none
                       (`make bench`: hashes independent of earlier runs)
  --out DIR            where `run` writes its files (frames/, eeprom.bin, the
                       original Model 2's I/O board record iostore.bin, the
                       captured programs): default out/GAME relative to the
                       working directory
  --interp             run the i960 on the interpreter even when this build
                       has recompiled code for the game
  --jit                run the i960 on the JIT: its code translated to this
                       machine's code as it runs (docs/jit.md), no
                       recompiled build needed; --jit-hot N translates a
                       block after N interpreted visits (default 2),
                       --jit-opt speed runs Cranelift's optimiser (default none);
                       the copro programs (Model 2A's MB86234, 2C's MB86235s)
                       run on their JITs too unless --jit-copro off, and with
                       --jit-copro check beside their interpreters, compared
                       after every run (a lockstep: stops at a difference);
                       blocks are translated on background workers and
                       interpreted until ready, --jit-sync translates them
                       at once on the thread that runs them (the game waits);
                       --jit-cache DIR keeps the hot-block list in DIR/hot.txt
                       (read at the start, its blocks translated at boot;
                       written at the end of a `run`, and of an `m3-boot`
                       with --ppc-jit: docs/jit.md)
  --no-idle-skip       run the game's idle loops instruction by instruction
                       instead of skipping through them (same results;
                       docs/idle-skip.md)
  --i960-timing low|mid|high
                       measure with a model of the i960's own time (clocks,
                       cache, bus, TGP waits) instead of 3 cycles an
                       instruction; interpreter only, slow
                       (docs/hw/i960-timing.md)
  --i960-timing-probe HEX, --i960-timing-log FILE
                       with it: log each frame, and each pass of an address
  --single-thread      run the geometrizer inline instead of on a second
                       thread (as a browser build must); same results
  --audio WAV          `run`: play the sound and music boards live, fed as
                       the game sends, and record the mix to WAV
  --save-state FILE@FRAME
                       `run`: save the machine (and with --audio the sound
                       boards) to FILE when FRAME starts
  --load-state FILE    `run`: start from a save state instead of booting
  --capture DIR        at each `run` snapshot, save what the renderers read
                       (raster stream, video RAMs) to DIR/FRAME/, for
                       `gpu-check`
  --capture-seq DIR    `run` with --geo native: save consecutive frames
                       (--seq FROM,COUNT: COUNT frames from FROM, default
                       0,300) with their motion data to DIR, as a sequence
                       for `temporal-check` (and `gpu-check`); the run stops
                       after the last
  --texture-pack DIR   draw snapshots and gpu-check with the replacement PNGs
                       in DIR (same names as a dump; any size); see
                       docs/texture-packs.md
  --overlay miss       `scene render`, `look-render`, `gpu-check` and snapshots:
                       with a pack, draw every textured polygon that has no
                       pack image flat magenta, as painted (docs/texture-packs.md,
                       \"Draw rules and overlays\")
  --pack-log FILE      `run` with --texture-pack: also draw every frame on the
                       GPU as the player does (its background decoding,
                       uploads and eviction), at the arcade's pace, and write
                       the texture pack diagnostic to FILE: per frame, each
                       texture, tile pattern and region looked up and whether
                       its replacement or the original was drawn, and why;
                       `pack-flicker` reports on it (docs/texture-packs.md,
                       \"Flicker\")
  --pack-fixes LIST    the render-side stabilisations of a pack's replacements
                       in --pack-log runs (the player's `--pack-fixes`): all
                       (default), none, or names separated by commas: surface,
                       hold, regions, preload
  --pack-pace on|off   --pack-log runs wait for the arcade's frame time
                       (default on; off draws as fast as the machine runs)
  --table-black on|off
                       take the floor off the 3D colours where the game's own
                       colour tables are a clean ramp over one (vf2, fvipers:
                       about 64 of 255), in snapshots (default on; off draws
                       the tables as they are)
  --trigger-flash on|off
                       the white frame vcop, vcop2 and hotd show on a shot,
                       in snapshots and captures (default on; off draws the
                       scene and HUD under it; the game runs the same)
  --tex-filter off|mip|2|4|8|16
                       filtering of texture pack images in snapshots and
                       gpu-check: off (default; bilinear), mipmaps
                       (trilinear), or mipmaps with up to N-times
                       anisotropic filtering (GPU only: software snapshots
                       draw it as mip)
  --materials          the texture pack's material maps (format 2 packs;
                       docs/texture-packs.md): `run` snapshots draw normal
                       maps in software where the exact lighting layer is
                       (records the side channel, as --light; reports per
                       snapshot what had a lamp and a material), pack-check
                       adds GPU and software pictures without and with
                       them, where they apply and a report (--probe);
                       gpu-check draws them on the GPU and in software
                       from each capture's light.bin (captures made with
                       --geo native); depth-check and pack-check load them
                       onto the GPU (gpu::Quality::materials)
  --materials-relief off|S
                       with --materials, how a normal map changes
                       brightness: relief at strength S (default 2; 0.1 to
                       8): the brightness drawn times 1 + S x the change in
                       diffuse light, so it shows on fully lit scenery too;
                       or off: the faithful rule, the map's normal in the
                       game's own lighting sum (nothing shows where the game
                       lights a surface fully)
  --temporal off|taa|N temporal-probe: temporal anti-aliasing (taa) or
                       upscaling from N% (50 to 99) for the GPU's 3D layer
                       (gpu::Quality::temporal; snapshots are software and
                       ignore it)
  --bloom off|N        gpu-check, temporal-probe: bloom on the GPU's 3D layer at
                       strength N percent (1 to 100; gpu::Quality::bloom;
                       gpu-check's cost table adds bloom columns at N, 50
                       by default; snapshots are software and ignore it)
  --look FILE|comic    look-render: the look (docs/texture-packs.md, \"Looks\"): a
                       look.txt, a directory holding one, or `comic` for the
                       built-in defaults of the Comic picture style
  --look-set NAME=VALUE
                       look-render: set one look parameter over the look
                       (repeat for more; see docs/texture-packs.md)
  --stipple blend|keep with --temporal: checkerboard translucency as a 50%
                       blend (default) or the pattern kept
  --shading flat|vertex|pixel
                       smooth shading (model2::light; docs/enhancements.md)
                       for snapshots, gpu-check, depth-check, pack-check,
                       temporal-probe and lighting-check: flat (default, the
                       original), vertex (brightness interpolated from
                       values at the corners: the game's formula with
                       smoothed normals where the side channel allows, else
                       means of the stream's lumas) or pixel (the game's
                       formula per pixel where the side channel allows,
                       else drawn as vertex)
  --crease auto|N      the crease angle for --shading in degrees, 0 to 180
                       (0: nothing smoothed; auto, the default: the game's)
  --shading-fine on|off
                       with --shading: blend the two colour columns around
                       a lit pixel's brightness instead of the game's 64
                       levels (no banding on large smooth surfaces; never
                       outside the polygon's hue). Default off
  --shading-balance on|off
                       with --shading: one brightness offset per smooth
                       surface keeps its mean the game's (default on); off
                       leaves the formula at the smoothed normals alone, so
                       bumpy surfaces come out brighter
  --light              record smooth shading's side channel each frame (the
                       native geometrizer's light hooks, or a scan of the
                       list on the chip): snapshots shade with it, `run`
                       reports its self-check over every frame, geo-check
                       compares the list scan with the native hooks; on
                       with --capture and --capture-seq (light.bin);
                       gpu-check shades captures with their light.bin
  --geo chip|native|check
                       the geometrizer: the uploaded program on its chip,
                       the 2B SHARC or 2C TGP (default; `sharc` and `tgp`
                       name it too), the native implementation where it
                       implements the program (docs/hw/geometrizer-2b.md,
                       docs/hw/geometrizer-2c.md), or both, compared frame
                       by frame (see geo-check)
  --tgp2a chip|hle     Model 2A's TGP: the uploaded program on the MB86234
                       interpreter (default), or the function model of
                       srallyc's program it replaced (docs/hw/model2a.md)
  --smooth T,T...      `run` with --geo native: smooth motion's in-between
                       frames (docs/hw/geometrizer.md, Smooth motion); at
                       each snapshot also draw the in-betweens at these
                       fractions (0 to 1) of the way from the frame before
                       to FRAME-tTT.png (and the frame before to
                       FRAME-prev.png), and time one in-between of every
                       frame (the state hash is the same as without)

commands:
  games                list supported games
  inputs               the game's inputs for --input (ports, channels, keys)
  scan                 list the sets in the ROM directory (zips or folders,
                       as MAME keeps them) and check the supported ones
  verify               check every chip against known-good hashes
  boot                 print the boot record and system table seeds
  disasm ADDR [COUNT]  linear disassembly of the program ROM
  analyze [OUT]        recursive-descent listing (default out/GAME/program.lst)
  copro-disasm [FILE]  disassemble an MB86235 program image to FILE.lst
                       (default out/GAME/copro.bin; `run` also writes geo.bin)
  sharc-disasm FILE [OUT]
                       disassemble an ADSP-21062 (Model 2B SHARC) program
                       image (48-bit words, 6 little-endian bytes each,
                       loaded at 0x20000) to OUT (default FILE.lst)
  tgp-disasm [FILE [OUT]]
                       list a Model 2A TGP (MB86234) program image (32-bit
                       little-endian words; default out/GAME/tgp.bin, which
                       `run` writes) with mnemonics, its header, dispatch
                       table and function entry points, to OUT (default
                       FILE.lst)
  tgp-check [FILE]     run a Model 2A TGP program image's functions on the
                       MB86234 interpreter with random arguments and compare
                       them with their maths and with the function model
                       (docs/hw/mb86234.md); fails on a mismatch
  sharc-check FILE...  for each SHARC image: undefined encodings, code
                       discovery from the vectors, loop sanity, and a host
                       boot and run to the first external access
  m3-sound SET [PARENT...] [--seconds S] [--sent-log FILE] [--wav FILE]
                       Model 3: run the set's sound program on its sound
                       board model (a 68000 and two SCSPs), replay the bytes
                       a m3-boot run sent (m3-boot --sent-log FILE) and
                       write a WAV (out/scratch/m3-sound.wav)
  m3-manifest          Model 3: list the chips each set of the launcher's
                       table is loaded from (name, size, the CRC-32 its zip
                       records, the zip it is in), as Rust for
                       crates/romset/src/games/model3_files.rs
  m3-ram SET search|show|trace|values|pokes|run [--at F1,F2,..] [--rule R1,..] [--keys SCRIPT]
          [--poke NAME@F-T]... [--shots F,.. --shot-dir DIR] ...
                       Model 3: find the game's RAM variables by running it
                       a frame at a time and comparing the RAM at frames, as
                       `ram search` does; read them at frames, hold a poke
                       over frames and draw the pictures, to find and confirm
                       a cheat (docs/cheats-model3.md)
  m3-link-run SET [PARENT...] [--nodes N] [--frames F] [--delay D] [--keysN SCRIPT] [--keptN FILE]
          [--at F,.. --watch ADDR[:b|:w|:l],..] [--shots F,.. --shot-dir DIR] [--save-kept DIR] [--dump DIR] [--no-jit]
                       Model 3 link play, experimental: N machines of SET
                       (2), each with a network board, joined by the link
                       hub in lockstep (docs/model3-link.md, step 3); logs
                       the handshake and each board's status, prints the
                       watched values at frames and draws the screens side
                       by side
  m3-link-net SET [PARENT...] (--host [PORT] --nodes N --delay D | --join HOST:PORT) [--frames F] [--keys SCRIPT]
          [--kept FILE] [--dials HEX,..] [--no-jit] [--leave-at F] [--hash-every K] [--loss PCT --jitter MS ..]
                       Model 3 link play over the network, experimental: one
                       machine of SET here, the others in other processes or
                       on other hosts, its network board's blocks over UDP in
                       lockstep (link-net's session); prints its state hash
                       as m3-link-run does for the node
  m3-run-ahead SET [PARENT...] [--warmup FRAMES] [--frames N] [--ahead N] [--keys SCRIPT]
          [--dials HEX,...] [--kept FILE] [--load-state FILE] [--check] [--lag SWITCH] [--no-jit]
          [--cheats NAME,..]
                       Model 3 run-ahead (docs/play.md, \"Run-ahead\"): run SET
                       to frame --warmup (600) with the --keys script, then N
                       frames (1200) with run-ahead --ahead (1) and say what
                       the game's frame, the copy and the frames ahead cost
                       and the memory the second machine takes; --check: each
                       frame shown is a plain run's that many on (where the
                       script holds the controls alike over them); --lag:
                       the frames from a switch held to the first picture
                       that shows it; --kept: the cabinet's kept file (a
                       linked racer set to stand alone); --cheats: the set's
                       cheats held from the start
  m3-boot SET [PARENT...] [--steps N] [--events N] [--trace FIRST-LAST]
          [--trace-from N] [--dis ADDR[,COUNT]] [--scans N] [--chain 6|9] [--pvr HEX]
          [--wait N] [--until ADDR] [--code] [--ppc-jit] [--ppc-jit-check] [--gpu FILE] [--gpu-scale N] [--gpu-wide N] [--kept FILE] [--eeprom FILE] [--keys SCRIPT] [--dips HEX] [--dials HEX,...]
          [--sent N] [--blocks FILE] [--list-times N] [--list-each SCALES] [--between T] [--between-shots DIR]
          [--styles LIST] [--load-state FILE] [--save-state FILE] [--save-at N]
          [--dump13 DIR] [--ram FILE] [--moves N] [--points FILE]
          [--polygons FILE] [--shown FILE]
          [--picture FILE] [--view N] [--probe X,Y] [--sheets FILE]
          [--screen FILE] [--layers FILE]
          [--frames DIR] [--frames-from N] [--frames-every N]
          [--frames-most N] [--frames-wide N,..] [--gpu-hud edges|center]
          [--views]
                       Model 3 (docs/hw/model3.md; the games are played
                       in remodel-play-m3): run SET's PowerPC program from reset for N
                       instructions (default 100000000) on the board model
                       and report where it is, the game's own page tables
                       and every access outside the known memory map by
                       64 KB page. SET.zip is looked for in --rom and its
                       model3/ folder; PARENTs supply chips it lacks.
                       --events: list the first N unknown accesses;
                       --trace: list accesses to an address range
                       (--trace-from: from N instructions in);
                       --dis: disassemble COUNT instructions at ADDR;
                       --scans: list the first N values loaded into the
                       chips over the scan chain (default 8);
                       --pvr: the CPU's version register, if not the board's;
                       --probe: with --picture, list the polygons over
                       the picture's point X,Y, the nearest first;
                       --shown: with --picture, list in FILE the polygons
                       that show in it, a line each: its points, which way
                       its normal is, view, model, index, seven words;
                       --wait: the time an access outside the RAM takes,
                       in instructions (default 16);
                       --until: stop when the program reaches ADDR, to
                       read the registers and the stack there (slower);
                       --gpu FILE: the screen as the GPU draws it
                       (--gpu-scale N pixels a point, 1 to 8; --gpu-wide N
                       points more at each side: 83 for 16 to 9), and how
                       it differs from --screen's;
                       --gpu-hud edges: --gpu's and --frames-wide's HUD at
                       the wide picture's edges, a racer's (docs/hw/
                       model3.md, \"Wider pictures\"; default center);
                       --frames-wide N,..: each --frames picture also
                       drawn on the GPU N points wider at each side
                       (83,186,413: 16:9, 21:9, 32:9) as FRAME-wN.png;
                       --views: list the 2D layers (in front or behind,
                       scroll) and each 3D view (its box, layer, models),
                       and with --frames a line a picture (models by
                       layer, the 2D layers' cover, and with --gpu-hud
                       edges whether it is a race);
                       --list-times N: make the last scene's polygon
                       list once with no model kept and N times more, and
                       say how long each took and the list's hash
                       (with --gpu, also draw it N times and time that);
                       --list-each SCALES: list every picture the game
                       asks for as the player's lister does (the models
                       kept), and say how long that took (median, p99,
                       the longest and the slowest pictures) and the
                       lists' hash; SCALES 0 for that alone, else (as
                       2,4) each list is also drawn on the GPU at those
                       pixels a point, and the draw's own time, the
                       GPU's and the sheets' sending are said, with a
                       hash of every 60th picture;
                       --between T: smooth motion's in-betweens (as
                       --list-each, docs/hw/model3.md, \"Smooth motion\"):
                       each picture's at T (0 to 1) from the one before,
                       how many models were reached from the same node
                       as before, what matched, the costs (with
                       --list-each's GPU, the in-between's draw too) and
                       a check that what moved is apart from both ends
                       and between them (an error under 97% and 99%);
                       --between-shots DIR, with the GPU: a few of them
                       with their ends as PNGs (FRAME-0, -tTT, -1);
                       --styles aa=4,bloom=50,look: --gpu's picture (at
                       --gpu-scale, after the software comparison) and
                       --list-each's drawings with the player's picture
                       styles (edge smoothing's samples, 1, 4 or 8; the
                       glow's strength; the built-in Comic look), and the
                       GPU memory they hold;
                       --code: keep what code runs and where its register
                       branches go, and say how much a walk of it finds and
                       where most of the instructions were run (counted
                       from --trace-from, if given);
                       --ppc-jit: run the program translated to machine
                       code (docs/jit.md, \"The PowerPC\"; the state hash
                       is the interpreter's); --ppc-jit-check: and run
                       each block that reached only memory again on the
                       interpreter, stopping where they differ (slow);
                       --eeprom: start with the settings EEPROM as FILE has
                       it (128 bytes, blank if FILE is not there) and
                       write it there at the end;
                       --keys: work the switches, FRAME:NAME[+NAME][*FRAMES]
                       with commas between (coin1 coin2 test service
                       start1 start2 btest bservice, or a byte's letter
                       and a bit: a0-a7 cabinet, b0-b7 board, c0-c7 and
                       d0-d7 the two further bytes, dip0-dip7; held 3
                       frames unless *FRAMES), or FRAME:dialN=HEX;
                       --dips: the DIP switches that are on; --dials: the
                       dials' values from the start; --sent: list the last
                       N bytes sent to the serial port; --sent-log: write
                       them all to FILE with their frames, for m3-sound;
                       --ff-log: write the bytes sent to the drive board
                       to FILE, a line each: frame, port, byte (the
                       player's rumble reads the same, docs/force-feedback.md);
                       --blocks: write the blocks given the block device
                       at 0xFE18_0000 to FILE, a line each (game data:
                       keep it under out/);
                       --chain: the chain with 6 chip IDs (default) or 9;
                       --dump13: write PCI device 13's memories to DIR
                       (and the 2D device's memory and registers),
                       --ram: the RAM to FILE (game data: keep both
                       under out/); --moves: list the SCSI chip's last N
                       memory moves; --points: draw the corners of the
                       models in PCI device 13's scene as dots, a row of
                       three side-on panels for each view, in FILE (a PNG);
                       --polygons: list the scene's polygons in FILE, a
                       line each: view, model, number, seven words and
                       its corners (place, normal bytes, texture word);
                       --picture: draw the scene as its views see it,
                       polygons in their colours and textures (a stand-in
                       to check the scene by, not the hardware's picture;
                       --view N: only its view N);
                       --sheets: draw the two sheets its pictures are on
                       (FILE.raw: their points as they are, 16 bits each);
                       --screen: the same picture with the 2D device's
                       layers behind and in front of it; --layers: that
                       device's four layers, two by two; --frames: draw
                       the screen in DIR each time the scene's trigger is
                       written (from frame --frames-from, one in
                       --frames-every, at most --frames-most: 120);
                       --load-state: start from the save state in FILE
                       (one of this set's, from --save-state or
                       remodel-play-m3's F5) in place of reset, after
                       --kept and --eeprom; --save-state: write the
                       machine's save state to FILE at the end of the run,
                       or with --save-at after N instructions' time, the
                       run going on (docs/hw/model3.md, \"Save states\")
  recomp               recompile the i960 program (code found by `analyze`
                       plus everything `run` executed) and the copro and
                       geometrizer programs `run` captured (MB86235, or
                       ADSP-21062 on Model 2B) into crates in
                       out/recomp/, and the workspace there that builds
                       them in (`make release RECOMP=1`)
  recomp-files         list the program crates in out/recomp/ that belong to
                       the game: its i960 program and the copro and
                       geometrizer programs `run` captured (for per-game
                       builds)
  recomp-workspace [--web DIR PROGRAM...]
                       rewrite out/recomp/'s Cargo workspace (the native
                       recompiled build, with every program there); with
                       --web, a workspace at DIR for the browser module with
                       just the PROGRAMs named (crates in out/recomp/)
  shot FILE [FRAME]    boot, run to FRAME (default: the manifest's attract
                       mode frame) and save the screen to FILE as PNG,
                       touching nothing in out/GAME (--input, --height and
                       --aspect apply)
  web-index [DIR]      list the supported games whose chips are all loose in
                       ROM/<set>/ (as the browser build fetches them; a
                       clone's may be in its parent's); with DIR, also
                       write DIR/games.json for its landing page
  rom-folder           the set folder in ROM with all the game's chips
                       loose: its own, or for a clone its parent's
  gpu-check [DIR]      draw the frames captured with --capture (or a
                       --capture-seq sequence) in DIR
                       (default out/GAME/capture) with the software and GPU
                       rasterisers; time both and report how they differ
  look-render [DIR] [OUT]
                       draw the frames captured in DIR (default
                       out/GAME/capture) on the GPU without and with the look
                       given by --look and --look-set (docs/texture-packs.md,
                       \"Looks\"; with --texture-pack the pack too; default view
                       1920x1080; --height, --aspect, --hud, --aa, --depth,
                       --shading as elsewhere) and write FRAME-plain.png,
                       FRAME-look.png and FRAME-sheet.png (both side by side)
                       to OUT (default out/GAME/look-render). --frames A,B
                       draws only those captured frames; --bench N also
                       times N draws of each without and with the look
  flicker-check SEQ [OUT]
                       what flickers in consecutive frames (--capture-seq):
                       pixels that change and are back within --hold N frames
                       (default 8) while the camera stands still, with the
                       polygon shown before and instead and why (order
                       flipped, not sent, culled, moved, same polygon in
                       another colour), ranked; toggles.png marks them in OUT
                       (default SEQ/flicker). Software colours, or --gpu.
                       --range A,B frames, --rect X0,Y0,X1,Y1, --threshold N,
                       --top N, --shots F,.. (save frames), --probe X,Y@F
                       (the polygons there). --moving: order flips while the
                       camera moves too; --pops: models that come and go
                       inside the picture; --rule NAME: another sort rule
                       (gap32-100, the renderer's on Model 2A; f24-new, its on
                       the other boards; f24-old, f32-new, f32-old, mN-new,
                       mN-old, gapN, gapN-D: keys closer than N steps, or
                       D millionths in depth, are equal); --against NAME:
                       what shows by --rule's rule and not by this one, with
                       crops; --chains: how far the groups of close keys
                       reach (2A); --misdrawn: where a polygon covers one
                       that is nearer by the rule's own limits (2A);
                       --decals (any capture): windows
                       and signs on their walls, and which rules hide them
                       (docs/hw/geometrizer.md 4.6)
  depth-check [DIR] [OUT]
                       draw the frames captured in DIR on the GPU with the
                       depth buffer off and on (default view 1440x1080; with
                       --height, --aspect, --hud that one; --aa for
                       multisampling), report where they differ and write
                       pictures of the differences (off | on | differences)
                       to OUT (default out/GAME/depth-check), and each
                       changed frame's depth-on picture (depth-FRAME-on.png).
                       --probe X,Y@FRAME (repeatable; only those frames):
                       every polygon at that pixel with its draw order,
                       group, object block, 1/z, depth and pass or fail
                       (docs/enhancements.md, Depth buffer); --against
                       DIR: compare the depth-on frames with an earlier
                       run's OUT, pictures in against-FRAME.png
  temporal-check SEQ [OUT]
                       check the motion data of a sequence from --capture-seq
                       without the GPU: whether frame N's list posed with
                       frame N-1's transforms gives frame N-1's positions,
                       and per pixel whether the motion vectors point at the
                       same surface in frame N-1's picture (software
                       renderer); draws a supersampled reference and the
                       baselines temporal anti-aliasing and upscaling are
                       measured against (default view 1080p 16:9; --height,
                       --aspect, --hud that one) every --every N frames
                       (default 10), pictures and report.txt to OUT (default
                       SEQ/check). With the GPU (unless --no-gpu): its
                       velocity target against those vectors, and the plain,
                       MSAA 4x, temporal (taa) and upscaled (67%, 50%)
                       frames drawn through the sequence, scored against the
                       reference with their frame-to-frame change, plus one
                       frame repeated (--tune NAME=V,..: the resolve's
                       constants, gpu::TemporalTuning::parse; --crop
                       X,Y,W,H: enlarged crops of every column; --ref-cache
                       DIR: keep the references between runs; --at F,..:
                       sample those frames too; --gpu-only:
                       skip the CPU checks; --inspect: the error above the
                       plain frame's by the resolve's rule, with
                       FRAME-COL-rules.png and -excess.png; --dump
                       X,Y,W,H[,SCALE]: the resolve's decisions at those
                       pixels on every frame, into OUT/dump.txt (TAA, or
                       the 67/50 column); --depth before the
                       command: the depth buffer in every column). Fails if the
                       motion data misses its marks or temporal scores worse
                       than the plain frame / naive upscale.
                       --bench [N]: time the GPU instead (plain, MSAA 4x,
                       taa, 67, 50) on the first N frames with 3D (default
                       30), and the temporal targets' memory
  pack-flicker LOG..   report on --pack-log files: what alternates between
                       its replacement and the original over the run, ranked
                       by the pixels involved, with frames, positions and
                       reasons (--top N rows, default 30). Exits 1 when the
                       pixels involved per 100 frames pass --limit PX (default
                       5000; docs/uplift-studio.md, \"Gates\")
  pack-check [DIR] [OUT]
                       with --texture-pack: draw the frames captured in DIR
                       (default out/GAME/capture) on the GPU with the pack
                       images unfiltered, mipmapped and 16x anisotropic, in
                       software trilinear and as a supersampled software
                       reference (4x4; --aa N: N GPU samples and at least
                       that many for the reference); write them to OUT
                       (default out/GAME/pack-check) as FRAME-off, -mip,
                       -aniso16, -swmip and -ref.png, and report how far each
                       is from the reference and what they cost.
                       --materials (captures with light.bin, made with
                       --geo native): also, per frame, the pack without and
                       with its material maps under the frame's own light
                       at the given --shading, unfiltered: -mat-off and
                       -mat-on.png (GPU), -mat-sw.png (software),
                       -mat-diff.png (GPU off | on | difference x8),
                       -mat-cover.png (green: a material the exact layer
                       lit; orange: a material, no lamp; red: a lamp,
                       degenerate texture frame; grey: none); reports the
                       share of textured pixels with a material and of
                       those with a lamp, the brightness change (the
                       frame's mean over 2 levels is flagged), GPU against
                       software where applied, GPU ms off and on, and the
                       material memory held. --probe X,Y@FRAME (repeatable):
                       for that output pixel the texture, its map files,
                       lamp, N, T, h, base luma, sampled normal and luma out
                       --identity (no --texture-pack needed): a pack
                       standing for the original textures (--texture-pack
                       DIR, normally the dump itself; none: each frame's own
                       textures) drawn on the GPU and in software, unfiltered
                       and mipmapped, against no pack, to OUT (default
                       out/GAME/pack-identity); splits the software's
                       differing pixels by cause and fails a frame on the
                       ones that mean a fault (one texel value, another
                       polygon), not on filter order (up to a ceiling)
  texmap [DIR] [OUT]   which texture is where: draw the frames captured in
                       DIR (default out/GAME/capture) with the software
                       renderer and write to OUT (default
                       out/GAME/texmap) per frame an ID image (FRAME-ids.png:
                       a pixel's RGB is the id of the texture or tile that
                       draws it, id = r + 256 g + 65536 b; 0 none, 1 flat), a
                       texel-position image (-uv.png), a contact sheet
                       (-contact.png) and an inventory (FRAME.tsv: coverage,
                       box, polygons, the part of the texture that shows,
                       wrap); and for the run ids.tsv, inventory.tsv,
                       groups.tsv (textures drawn touching in one object
                       block, at most --group-cap N, default 24, per group),
                       texmap.json, textures/ (the pack's file names) and
                       index.html, a static viewer. --every N: every Nth
                       frame; --viewer-frames N: frames in the viewer
                       (default 10); --height, --aspect set the view
                       (default 1024x768). Render side only
                       (docs/uplift-studio.md)
  tile-check [DIR] [OUT]
                       with --texture-pack: draw the frames captured in DIR
                       (default out/GAME/capture) with the pack's tile images
                       live on the GPU (default view 1080p 16:9, HUD at the
                       edges; --height, --aspect, --hud) and with the
                       software snapshots' tile replacement over the same 3D
                       layer; write FRAME-gpu, -sw and -orig.png (no pack) to
                       OUT (default out/GAME/tile-check) and report where
                       they differ and what the 2D layers cost
  lighting-check [DIR] [OUT]
                       smooth shading (model2::light) on the frames
                       captured in DIR (default out/GAME/capture): each
                       drawn flat and vertex-shaded (--crease, default the
                       game's) on the software and GPU renderers (default
                       view 1440x1080; --height, --aspect, --hud that one);
                       checks that crease 0 draws the flat frame exactly,
                       that polygons left flat draw as flat, the brightness
                       of lit polygons and software against GPU, and with
                       a side channel (light.bin: `make lighting-capture`)
                       its self-check and the L0 pass against it
                       (--no-side: the stream alone); report.txt
                       and pictures (flat | vertex | differences, false-
                       colour layers) in OUT (default
                       out/scratch/lighting/GAME). --probe X,Y@FRAME
                       (repeatable): the polygons at that output pixel with
                       their corner values; --every N: pictures of every
                       Nth frame only; --bench [N]: GPU frame times flat
                       and vertex at 1080p and 4K over N frames (default
                       8). --shading pixel checks the per-pixel level;
                       --shading-fine on adds finer levels (pictures
                       -fine, -pixel-fine; K: against the game's levels);
                       --shading-balance off checks without the brightness
                       balance (pictures and reports -nobal; C report-only).
                       Fails if an invariant does. --spec-stats instead
                       counts the game's own specular highlights (no GPU;
                       needs light.bin): textured polygons with a specular
                       term, the pixels it brightens by 1 and 4 levels or
                       more (face and smooth normals), spec-stats.txt and
                       FRAME-spec.png pictures (default view 960x720)
  temporal-probe [DIR] [OUT]
                       the GPU's temporal path (--temporal, default taa;
                       --stipple, --depth, --height, --aspect) on the frames
                       captured in DIR (default out/GAME/capture): the first
                       frame at 100% with the pattern kept must be the frame
                       without, byte for byte; writes off, jittered, blend
                       and keep pictures to OUT (default
                       out/scratch/temporal-probe)
  temporal-probe live FROM COUNT OUT
                       run (with --input) to frame FROM with the native
                       geometrizer and smooth motion's recording, then draw
                       COUNT frames with temporal on: the picture, a picture
                       of the motion vectors and the aux target's statistics
                       per frame, in OUT
  geo-check [STEPS] [FROM]
                       run (with --input, --load-state) with the geometrizer
                       chip (SHARC or TGP) and the native geometrizer fed the
                       same lists, compare their raster streams word by word
                       each frame and report the first difference; time both
                       (mean and worst, overall and from frame FROM)
  geo-fuzz [FRAMES] [SEED]
                       random display lists (every command, model paths no
                       game reaches) through the game's uploaded geometrizer
                       program on its chip and the native one; report the
                       first difference
  geo-trace-words WORD...
                       boot the Model 2C geometrizer program the last `run`
                       captured (out/GAME/geo.bin) on the MB86235
                       interpreter, feed the hex WORDs into its input FIFO
                       and print the next 60 instructions with the registers
                       the command reading uses
  latency FRAME CHANGE [FRAMES]
                       input latency: two runs from FRAME (with --input,
                       or --load-state), one with CHANGE (an --input item
                       without frames, e.g. wheel=0xF0) held from FRAME;
                       for each frame after, when the game read it and
                       when its RAM, display list, polygons and picture
                       differ; the frames to the first picture difference
                       are the game's input lag (`make input-lag`)
  run-ahead-profile [WARMUP] [FRAMES] [AHEAD]
                      host time per shown frame with run-ahead AHEAD (0: off):
                      the real frame, copy, frames ahead, memory copied,
                      how often the inputs change (docs/run-ahead.md)
  ff-trace FRAMES [from=F] [csv=FILE] [shots=F,F..] [writes=ADDR]
           [hold=ADDR:TYPE:VALUE].. [NAME=ADDR:TYPE]..
                      the bytes a game sends its drive board in a scripted run
                      (--input), a CSV line a frame beside the inputs and the
                      RAM values named (u8 i8 u16 i16 u32 i32 f32); writes=ADDR:
                      which code writes that word; hold: that RAM is kept at
                      VALUE (u8 u16 u32) from frame F on; source=1: which RAM
                      bytes hold the command (docs/force-feedback.md)
  frame-cost FRAMES [from=F] [block=N] [draws=N] [csv=FILE] [aa=4|8]
             [temporal=50..100] [render=50|1x..] [depth=on] [bloom=N] [shader=NAME]
             [shading=vertex|pixel] [look=comic] [tex=mip|2..16]
                      what each frame of a scripted run (--input) costs with
                      no window: emulation, the geometrizer's wait, the draw
                      on the CPU and the GPU, by blocks of N frames, the worst
                      frames and the pipelines built, and how often the game
                      draws a new picture (docs/play.md); --height,
                      --aspect choose the size, --jit as the player runs
  camera-scan FRAME GAP
                       photo mode's true camera (docs/photo-mode.md): run to
                       FRAME and GAP frames on (with --input) on the native
                       geometrizer, and list rotations in the i960's RAM
                       that turned as the scenery's transforms say the
                       camera did: candidates for where the game keeps it
  run-ahead-check [STEPS] [FRAMES] [EVERY]
                       run-ahead (docs/play.md): a plain run (default 450M
                       instructions, with --input, --load-state, --geo,
                       --smooth) beside one running FRAMES (default 1)
                       ahead; the real timeline's state hash must be the
                       same, and every EVERY-th frame (default 50) whose
                       inputs hold, the frame shown must be the plain run's
                       FRAMES later (picture, state hash, in-betweens);
                       times the copy and the frames ahead
  lockstep [STEPS]     run the recompiled i960 code (with --jit: the JIT's)
                       and the interpreter side by side, block by block;
                       report the first difference
                       (Model 2B: also the SHARCs, the copro after every
                       block, both whole after every frame)
  jit-translate        translate the whole i960 program on the JIT ahead of
                       time, cut into blocks as `recomp` cuts it (from code
                       discovery and `make run`'s trace), and time it
  recording info FILE | from-tour TOUR | to-tour FILE
                       a session as a text recording (.rmrec, docs/replay.md):
                       its header and counts; a tour (or --input SCRIPT with
                       --frames N or --steps N) as a recording; a recording
                       as a tour line. --file FILE, --hash HEX, --label NAME
  replay FILE          run a recording from power-on or its start state, no window, with
                       its input bytes frame by frame, loading the states it loaded, checking every state
                       hash in it; prints frames, final hash, speed and ok or
                       diverged (exit 1). The game is the recording's
  run [STEPS] [SNAP]   boot on the reference interpreter and report what
                       the game did (default 50M instructions); writes the
                       tile layer to out/GAME/frames/ every SNAP frames
                       (0 = final frame only), and the uploaded copro and
                       geometrizer programs (copro.bin, geo.bin; on Model
                       2B sharc-copro.bin, sharc-geo.bin for sharc-disasm)
  link-run [--nodes N] [--frames F] [--input0 S --input1 S] [--delay D] ...
                       experimental (docs/hw/link-board.md): N real machines
                       of the game (srallyc, daytona, manxtt, indy500, motoraid,
                       waverunr, sgt24h, overrev) in one process joined by a
                       link hub, run in lockstep; the game's link role setting
                       patched per node (master first); side-by-side pictures every
                       --shot-every frames and the handshake and block log
                       in --out DIR (default out/link-run)
  link-net (--host [PORT] | --join HOST:PORT | --browse [SECS]) [--nodes N] [--frames F] [--input S] [--delay D] ...
                       linked play between hosts (docs/play.md, Network link
                       play): this host runs one node of the game (srallyc,
                       daytona, manxtt, indy500, ..), the others run theirs on other machines, the
                       link blocks travelling over UDP in lockstep; headless,
                       scripted, with fault injection (--loss, --latency ..)
                       for tests; the same inputs and delay give each node
                       link-run's state hash; `remodel link-net` prints its options
  link-settings FILE   check a settings image the game wrote (a run's eeprom.bin,
                       a link-run's eeprom-N.bin) against the game's link data:
                       each copy's checksum, the role bytes (docs/hw/eeprom-records.md)
  studio SUB DIR ...   the uplift studio (docs/uplift-studio.md): init, select,
                       region, status, approve, pack, draft, style, variants,
                       text, seam, compare over a project directory; `remodel
                       studio` lists them (no ROM needed except for compare)
  scene SUB [NAME]     named scenes (docs/uplift-studio.md, \"Scenes\"): list,
                       make, verify (these run the game) and render (draws a
                       scene's capture with no emulator: --pack DIR, --crop
                       X,Y,W,H, --against original); --json prints one object
                       (ok, code, error, data, warnings, next); exit 0 done,
                       1 a check failed, 2 bad request, 3 missing, 4 internal;
                       `remodel scene` lists the options
  serve [--socket [PATH]] [--marks N] [--max-step N] [--sessions N]
                       live game sessions over MCP (JSON-RPC on stdin/stdout
                       and a Unix socket; docs/uplift-studio.md, \"Live
                       sessions\"); call VERB name=value runs one verb on a
                       running server; `remodel call` lists them
  asset check [ID..|--all] [--project DIR] [--from draft|pack]
                       the asset gates on images of a studio project: file,
                       alpha, stale (errors), seam, changed, noise (warnings),
                       each with its number and limit; --json prints one
                       object; exit 1 when a gate is at error
                       (docs/uplift-studio.md, \"Gates\")
  asset bundle ID [--project DIR] [--out DIR] | asset show ID
                       an asset's whole briefing from a project's texture map:
                       bundle.json (identity, colourings, ramps, size, wrap,
                       where it shows, status, gates), the original, a mask of
                       the texels that show and two context crops (show: no
                       pictures); no ROM or GPU (docs/uplift-studio.md,
                       \"Context bundles\")
  pack check [--project DIR] [--level asset|pack|scene|clip] [--release]
                       every gate level on a project's pack/ and a report in
                       reports/DATE-VERSION/ (report.json, gates.tsv,
                       report.md); scene coverage needs the scenes made and a
                       GPU; --out DIR chooses where the report goes
  project init|status|approve|reject [--project DIR]
                       a studio workspace as a project that survives hand-over:
                       assets.tsv, log.tsv, provenance, approval after the asset
                       gates (--override REASON); init --from-studio DIR imports
                       a workspace (docs/uplift-studio.md, \"Projects\")
  pack build [--project DIR] [--out DIR]
                       the pack to ship from a project's approved images
  pack resolve DIR..   which of several stacked packs (highest first) wins each
                       asset, and the stack's GPU memory
  sound-disasm ADDR [COUNT]
                       disassemble the sound board's 68000 program (its own
                       address space: ROM at 0x600000; at 0 on the original
                       Model 2)
  sound-render [WAV] [SECONDS]
                       boot the sound board, replay the host bytes captured
                       by `run` (out/GAME/sound-tx.txt) and render the SCSP
                       output, or the MultiPCMs' and FM chip's on the original
                       Model 2 (default out/GAME/sound.wav; length: until 3 s
                       after the last byte). REMODEL_SOUND_TRACE=1 also writes
                       the key-ons to WAV's .keys.txt
  music-render [--soundtrack DIR] [WAV] [SECONDS]
                       replay out/GAME/sound-tx.txt (from `run`) into the
                       DSB2 MPEG music board; writes WAV (default
                       out/GAME/music.wav, 44.1 kHz stereo). With
                       --soundtrack, tracks listed in DIR/tracks.txt play
                       from their files (docs/mods.md)
  soundtrack-import SRC_DIR NAME
                       copy the audio files in SRC_DIR into soundtracks/NAME
                       (NAME with a `/` is used as a path), converting
                       anything but WAV and MP2 to WAV with ffmpeg, and
                       write a tracks.txt numbered from the file names
  texpack-upscale SRC DEST [--scale N] [--upscaler CMD] [--tiles MODE]
                  [--colour match|keep] [--min-uses N] [--max-side N]
                  [--drift N] [--work DIR] [--force] [--keep-work]
                       make texture pack DEST from dump SRC (from
                       --dump-textures; no ROM needed): transparent pixels
                       filled, borders padded as the texture wraps, run
                       through CMD (`{in}`, `{out}`, `{scale}` filled in;
                       default: built-in bicubic), cropped, the dump's
                       low-frequency colour put back (--colour keep: off),
                       alpha cut at 0.5.
                       Tiles (MODE): model, builtin, nearest or skip. Only
                       new or changed dumps; DEST/index.txt lists the pack
                       (docs/texture-packs.md)
  texpack-materials PACK [--dump DIR] [--normalgen CMD] [--normal-y up|down]
                  [--strength X] [--detail X] [--min-uses N] [--work DIR]
                  [--force] [--keep-work]
                       make normal maps (.n) for texture pack PACK from its
                       images, or dump DIR's where it has none (no ROM
                       needed): per surface (surf=) or image, wrap-aware,
                       neutral under cut-outs; built-in from luminance
                       (strength, detail in texels) or CMD (`{in}`, `{out}`
                       filled in; --normal-y: its green). Only new or
                       changed sources; hand-made or edited maps are kept.
                       A starting point to edit by hand
                       (docs/texture-packs.md, Material maps)
  pack-lint PACK [--dump DIR] [--max-side N]
                       check texture pack PACK against the pack format (no
                       ROM, no GPU): pack.txt, file names, index.txt, that
                       every PNG decodes within N pixels a side (default
                       8192), proportions of images and material maps, GPU
                       memory against the budgets; with --dump, files whose
                       key the dump never drew. Exits non-zero on errors
                       (docs/texture-packs.md, Pack format)
  bezel check PATH [--game SET] [--placement WxH [--aspect fit|4:3|16:9|N] [--wide follow|made|frame|hide] [--fill auto|dark|spill|wings]]
                       check a bezel frame (PNG or WebP) and its .txt beside
                       it with the player's own reader (no ROM, no GPU): the
                       window, lamps, binds (against SET's signal table),
                       layers, size limits, and whether the file name is one
                       the player looks up. Exits 1 on errors, 2 if misused
                       (docs/bezel-art.md, \"Check it\"). With --placement
                       WxH it prints JSON instead: where the player draws
                       the frame, picture, lamps and images in a window of
                       that size, whether wings and a marquee are drawn
                       (--fill is the Side fill row), and the marquee's
                       offset (docs/bezel-art.md, \"Placement\"); one
                       frame, exit 1 if it cannot be read
  bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run]
                       [--fit-4x3] [--screen WxH] [--viewport X,Y,W,H]
                       turn a RetroArch overlay you have (an overlay .cfg, a
                       game .cfg naming one, or a PNG) into a bezel frame
                       and sidecar in the bezels folder (or DIR), then
                       check it. Never overwrites without --force; reads
                       only your files (docs/bezels.md, \"Bring a
                       RetroArch overlay\")
  bezel signals SET    list the signals SET's table provides, one a line
                       (the controls' input.* are in every game); what the
                       frame tools (make bezel-sidecar) follow
  mpeg-dump ADDR [SECONDS]
                       decode MPEG ROM frames from ADDR directly to
                       out/GAME/mpeg-ADDR.{wav,f32,mp2} (default 10 s)

debugging (environment variables for `run`):
  REMODEL_PROBE=X,Y    at each snapshot, list the 3D polygons covering
                       pixel (X, Y) with their texture header and texels
  REMODEL_WATCH=ADDR   log every memory write to ADDR's 32-bit word
  REMODEL_LINK=idle|latch|fake,ID,TOTAL
                       experimental (docs/hw/link-board.md): fit a link
                       board whatever the game's manifest says, and write
                       every access to 0x1A00000-0x1A1FFFF to
                       DIR/link-trace.txt. latch: a board whose 0x1A14000
                       reads back what was written (skisuprg's board check).
                       fake: also a partner that
                       reports node ID and TOTAL nodes once the game starts
                       the board and mirrors the game's own block;
                       REMODEL_LINK_DELAY=N frames late, REMODEL_LINK_FREEZE=F
                       silent from frame F, REMODEL_LINK_DROP=F board not
                       ready from frame F
  REMODEL_RAM_DUMP=ADDR:FILE
                       at the end of `run`, write the memory ADDR is in
                       (0x500000: the game's code and data)
  REMODEL_DISASM_IMAGE=FILE:BASE
                       with disasm: read FILE (a RAM dump) at BASE in place
                       of the program ROM
  REMODEL_FUZZ_DUMP=FILE
                       with geo-fuzz: at the first frame that differs, write
                       its list to FILE and the native stream to FILE.stream
  REMODEL_FUZZ_TRACE=1 with geo-fuzz: print each frame's list, read and
                       stream sizes and the chip's PC and step count
";

/// A number written in decimal or as `0x` hex.
pub(crate) fn parse_u64(s: &str) -> Option<u64> {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

fn parse_num(s: &str) -> Option<u32> {
    parse_u64(s).and_then(|v| u32::try_from(v).ok())
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn numbers_are_decimal_or_0x_hex() {
        assert_eq!(parse_u64("1234"), Some(1234));
        assert_eq!(parse_u64("0x1F"), Some(31));
        assert_eq!(parse_u64("0x"), None);
        assert_eq!(parse_u64("-1"), None);
        assert_eq!(parse_num("0xFFFFFFFF"), Some(u32::MAX));
        assert_eq!(parse_num("4294967296"), None);
    }

    #[test]
    fn a_flag_of_bezel_check_before_the_command_is_refused_by_name() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for flag in ["--out", "--aspect"] {
            let a = v(&[flag, "16:9", "bezel", "check", "x.png"]);
            assert!(bezel_misplaced(&a, 2).is_some_and(|m| m.contains(flag)), "{flag}");
            assert_eq!(bezel_misplaced(&v(&["bezel", "check", "x.png", flag, "16:9"]), 0), None);
        }
        assert_eq!(bezel_misplaced(&v(&["--game", "daytona", "bezel", "check", "x.png"]), 2), None);
    }

    #[test]
    fn the_bezel_command_is_found_after_global_flags() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(bezel_command_at(&v(&["bezel", "import", "x.png", "--out", "d"])), Some(0));
        assert_eq!(bezel_command_at(&v(&["--out", "d", "bezel", "import", "x.png"])), Some(2));
        assert_eq!(bezel_command_at(&v(&["--game", "daytona", "bezel", "check", "x.png"])), Some(2));
        assert_eq!(bezel_command_at(&v(&["--fast", "bezel", "check"])), Some(1));
        // `bezel` as a value, or after another command, is not the command.
        assert_eq!(bezel_command_at(&v(&["run", "bezel"])), None);
        assert_eq!(bezel_command_at(&v(&["moves", "learn", "--out", "bezel"])), None);
        assert_eq!(bezel_command_at(&v(&["run"])), None);
    }
}

/// What the command line says, parsed once by `parse_opts`; the options that
/// are process-wide settings are also stored in the statics above.
struct Opts {
    game_id: String,
    /// `--game` was on the command line (`game_id` is topskatr otherwise).
    game_given: bool,
    rom_dir: PathBuf,
    input: Option<String>,
    geo_frame: Option<String>,
    pack_dir: Option<PathBuf>,
    soundtrack: Option<String>,
    interp: bool,
    single_thread: bool,
    /// The command and its arguments, flags taken out.
    args: Vec<String>,
}

/// Parse the command line; `Err` is the exit code to leave with at once.
/// `--out DIR`: where `run` writes its files (default out/GAME).
static OUT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// `--fresh-eeprom`: `run` starts from a blank EEPROM and keeps none
/// (`make bench`: a state hash that doesn't depend on an earlier run).
static FRESH_EEPROM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--overlay miss`: textured polygons drawn from no pack image are drawn flat
/// magenta (docs/uplift/renderer-controls.md), in snapshots and on the GPU.
pub static OVERLAY_MISS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where the command `bezel` is in `args`: the first word that is not a
/// flag, or a value of a flag before it (`--game SET bezel ...`, `--out DIR
/// bezel ...`). Words before it are flags and their values only.
fn bezel_command_at(args: &[String]) -> Option<usize> {
    let at = args.iter().position(|a| a == "bezel")?;
    // Everything before `bezel` must be a flag or the value of one.
    let mut i = 0;
    while i < at {
        if !args[i].starts_with("--") {
            return None;
        }
        // A flag's value is the next word, when it is not a flag itself.
        if i + 1 < at && !args[i + 1].starts_with("--") {
            i += 1;
        }
        i += 1;
    }
    Some(at)
}

/// Why a flag of a `bezel` command is wrong where it is, before the command at `at`: there
/// it would be read as another command's.
fn bezel_misplaced(args: &[String], at: usize) -> Option<&'static str> {
    let before = |f: &str| args[..at].iter().any(|a| a == f);
    if before("--out") {
        return Some("--out goes after `bezel import` (remodel bezel import PATH --out DIR); before the command it would name the output folder of another command, so nothing is written");
    }
    if before("--aspect") {
        return Some("--aspect goes after `bezel check` (remodel bezel check PATH --placement WxH --aspect RULE); before the command it is the render view's, which `bezel` has no use for");
    }
    None
}

fn parse_opts() -> Result<Opts, ExitCode> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `call VERB --help` and `spine --help` have help of their own.
    let own_help = args.iter().any(|a| a == "call" || a == "session" || a == "spine" || a == "moves");
    if !own_help && args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return Err(ExitCode::SUCCESS);
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("remodel {}", remodel_version::VERSION);
        return Err(ExitCode::SUCCESS);
    }
    if args.is_empty() {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    }
    if let Some(i) = args.iter().position(|a| a == "--fresh-eeprom") {
        args.remove(i);
        FRESH_EEPROM.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // `moves learn --out FILE` names its table, not the output folder.
    // `bezel import ... --out DIR` likewise names the bezels folder to write.
    let bezel_at = bezel_command_at(&args);
    if let Some(at) = bezel_at {
        if let Some(why) = bezel_misplaced(&args, at) {
            eprintln!("error: {why}");
            return Err(ExitCode::from(2));
        }
    }
    let moves = args.iter().any(|a| a == "moves") || bezel_at.is_some();
    let m3_boot = args
        .iter()
        .any(|a| a == "m3-boot" || a == "m3-run-ahead" || a == "m3-ram" || a == "m3-link-run" || a == "m3-link-net");
    let mut opt = |flag: &str| -> Result<Option<String>, ()> {
        let Some(i) = args.iter().position(|a| a == flag) else { return Ok(None) };
        if i + 1 >= args.len() {
            return Err(());
        }
        let v = args.remove(i + 1);
        args.remove(i);
        Ok(Some(v))
    };
    let (Ok(game_id), Ok(rom_dir), Ok(input), Ok(geo_frame)) =
        (opt("--game"), opt("--rom"), opt("--input"), opt("--geo-trace"))
    else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let (Ok(height), Ok(aspect), Ok(hud)) = (
        opt("--height"),
        // `bezel check --placement WxH --aspect RULE` names the Aspect row's rule, not the render view's.
        if bezel_at.is_some() { Ok(None) } else { opt("--aspect") },
        opt("--hud"),
    ) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if height.is_some() || aspect.is_some() || hud.is_some() {
        let height = height.and_then(|h| h.parse().ok()).unwrap_or(model2::video::HEIGHT);
        let aspect = match aspect.as_deref().map(|a| a.split_once(':').unwrap_or((a, "1"))) {
            Some((w, h)) => w.parse::<f32>().unwrap_or(4.0) / h.parse::<f32>().unwrap_or(3.0),
            None => 4.0 / 3.0,
        };
        let hud = if hud.as_deref() == Some("edges") { model2::video::Hud::Edges } else { model2::video::Hud::Center };
        let mut view = model2::video::View::new(height, aspect, hud);
        if let Ok(g) = games::find(game_id.as_deref().unwrap_or("topskatr")) {
            view = view.with_hud_windows(g.hud_windows, g.hud_element_windows);
        }
        let _ = VIEW.set(view);
    }
    let Ok(aa) = opt("--aa") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(a) = aa {
        let Some(n) = a.parse::<u32>().ok().filter(|n| (1..=64).contains(n)) else {
            eprintln!("error: --aa wants a number of samples a pixel, 1 to 64");
            return Err(ExitCode::FAILURE);
        };
        let _ = AA.set(n);
    }
    let Ok(out_dir) = (if moves { Ok(None) } else { opt("--out") }) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(d) = out_dir {
        let _ = OUT_DIR.set(PathBuf::from(d));
    }
    let (Ok(dump_textures), Ok(texture_pack)) = (opt("--dump-textures"), opt("--texture-pack")) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let pack_dir = texture_pack.clone().map(PathBuf::from);
    let (Ok(pack_log), Ok(pack_fixes), Ok(pack_pace)) = (opt("--pack-log"), opt("--pack-fixes"), opt("--pack-pace"))
    else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(l) = pack_log {
        let Some(dir) = pack_dir.clone() else {
            eprintln!("error: --pack-log needs --texture-pack");
            return Err(ExitCode::FAILURE);
        };
        let fixes = match pack_fixes.as_deref().map(model2::packlog::Fixes::parse).transpose() {
            Ok(f) => f.unwrap_or_default(),
            Err(e) => {
                eprintln!("error: --pack-fixes: {e}");
                return Err(ExitCode::FAILURE);
            }
        };
        let pace = pack_pace.as_deref() != Some("off");
        let _ = PACK_LOG.set((PathBuf::from(l), dir, fixes, pace));
    }
    let Ok(tex_filter_opt) = opt("--tex-filter") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(f) = tex_filter_opt {
        let Some(f) = model2::enhance::TexFilter::parse(&f) else {
            eprintln!("error: --tex-filter wants off, mip, 2, 4, 8 or 16");
            return Err(ExitCode::FAILURE);
        };
        let _ = TEX_FILTER.set(f);
    }
    let (Ok(temporal), Ok(stipple)) = (opt("--temporal"), opt("--stipple")) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(t) = temporal {
        let Some(t) = gpu::Quality::parse_temporal(&t) else {
            eprintln!("error: --temporal wants off, taa or a render scale from 50 to 100");
            return Err(ExitCode::FAILURE);
        };
        let _ = TEMPORAL.set(t);
    }
    let Ok(bloom) = opt("--bloom") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(b) = bloom {
        let Some(b) = gpu::Quality::parse_bloom(&b) else {
            eprintln!("error: --bloom wants off or a strength from 1 to 100");
            return Err(ExitCode::FAILURE);
        };
        let _ = BLOOM.set(b);
    }
    if let Some(s) = stipple {
        let Some(s) = gpu::Stipple::parse(&s) else {
            eprintln!("error: --stipple wants blend or keep");
            return Err(ExitCode::FAILURE);
        };
        let _ = STIPPLE.set(s);
    }
    let Ok(table_black) = opt("--table-black") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    match table_black.as_deref() {
        None | Some("on") => {}
        Some("off") => TABLE_BLACK_OFF.store(true, std::sync::atomic::Ordering::Relaxed),
        Some(_) => {
            eprintln!("error: --table-black wants on or off");
            return Err(ExitCode::FAILURE);
        }
    }
    let Ok(trigger_flash) = opt("--trigger-flash") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    match trigger_flash.as_deref() {
        None | Some("on") => {}
        Some("off") => TRIGGER_FLASH_OFF.store(true, std::sync::atomic::Ordering::Relaxed),
        Some(_) => {
            eprintln!("error: --trigger-flash wants on or off");
            return Err(ExitCode::FAILURE);
        }
    }
    let Ok(overlay) = opt("--overlay") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    match overlay.as_deref() {
        None => {}
        Some("miss") => OVERLAY_MISS.store(true, std::sync::atomic::Ordering::Relaxed),
        Some(o) => {
            eprintln!("error: --overlay `{o}`: only `miss` exists (docs/uplift/renderer-controls.md)");
            return Err(ExitCode::FAILURE);
        }
    }
    let Ok(look) = opt("--look") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let mut look_sets = Vec::new();
    while let Ok(Some(v)) = opt("--look-set") {
        look_sets.push(v);
    }
    if look.is_some() || !look_sets.is_empty() {
        let mut l = match look.as_deref() {
            None | Some("comic") => model2::look::Look::comic(),
            Some(path) => match model2::look::Look::load(Path::new(path)) {
                Ok(Some(l)) => l,
                Ok(None) => {
                    eprintln!("error: --look: no look at {path}");
                    return Err(ExitCode::FAILURE);
                }
                Err(e) => {
                    eprintln!("error: --look: {e}");
                    return Err(ExitCode::FAILURE);
                }
            },
        };
        if let Some(n) = l.notice() {
            eprintln!("{n}");
        }
        if let Err(e) = l.set_all(&look_sets) {
            eprintln!("error: --look-set: {e}");
            return Err(ExitCode::FAILURE);
        }
        let _ = LOOK.set(l);
    }
    let Ok(relief) = opt("--materials-relief") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(r) = relief {
        let Some(r) = model2::raster::Relief::parse(&r) else {
            eprintln!("error: --materials-relief wants off or a strength from 0.1 to 8");
            return Err(ExitCode::FAILURE);
        };
        let _ = MATERIALS_RELIEF.set(r);
    }
    let (Ok(shading), Ok(crease), Ok(fine), Ok(balance)) =
        (opt("--shading"), opt("--crease"), opt("--shading-fine"), opt("--shading-balance"))
    else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let fine = match fine.as_deref() {
        None | Some("off") => false,
        Some("on") => true,
        Some(_) => {
            eprintln!("error: --shading-fine wants on or off");
            return Err(ExitCode::FAILURE);
        }
    };
    let _ = SHADING_FINE.set(fine);
    let balance = match balance.as_deref() {
        None | Some("on") => true,
        Some("off") => false,
        Some(_) => {
            eprintln!("error: --shading-balance wants on or off");
            return Err(ExitCode::FAILURE);
        }
    };
    let _ = SHADING_BALANCE.set(balance);
    if shading.is_some() || crease.is_some() {
        let Some(s) = model2::light::Shading::parse(shading.as_deref().unwrap_or("vertex")) else {
            eprintln!("error: --shading wants flat, vertex or pixel");
            return Err(ExitCode::FAILURE);
        };
        let Some(c) = model2::light::parse_crease(crease.as_deref().unwrap_or("auto")) else {
            eprintln!("error: --crease wants auto or degrees from 0 to 180");
            return Err(ExitCode::FAILURE);
        };
        let _ = SHADING.set((if shading.is_some() { s } else { model2::light::Shading::Flat }, c));
    }
    let _ = GAME_ID.set(game_id.clone().unwrap_or_else(|| "topskatr".into()));
    if let Err(e) = texpack::configure(dump_textures, texture_pack) {
        eprintln!("error: {e}");
        return Err(ExitCode::FAILURE);
    }
    let game_given = game_id.is_some();
    let game_id = game_id.unwrap_or_else(|| "topskatr".into());
    let rom_dir = PathBuf::from(rom_dir.unwrap_or_else(|| "rom".into()));
    let Ok(audio) = opt("--audio") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(a) = audio {
        let _ = AUDIO.set(PathBuf::from(a));
    }
    // `m3-boot --save-state FILE` and `--load-state FILE` are its own.
    let states = if m3_boot { (Ok(None), Ok(None)) } else { (opt("--save-state"), opt("--load-state")) };
    let (Ok(save_state), Ok(load_state)) = states else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(v) = save_state {
        let Some((file, frame)) = v.rsplit_once('@').and_then(|(f, n)| Some((f, n.parse::<u64>().ok()?))) else {
            eprintln!("error: --save-state wants FILE@FRAME");
            return Err(ExitCode::FAILURE);
        };
        let _ = SAVE_STATE.set((PathBuf::from(file), frame));
    }
    if let Some(f) = load_state {
        let _ = LOAD_STATE.set(PathBuf::from(f));
    }
    let Ok(capture) = opt("--capture") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(c) = capture {
        let _ = CAPTURE.set(PathBuf::from(c));
    }
    let (Ok(cat), Ok(cat_every), Ok(cat_label)) =
        (opt("--catalogue"), opt("--catalogue-every"), opt("--catalogue-label"))
    else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(d) = cat {
        let every = cat_every.and_then(|v| v.parse::<u64>().ok()).filter(|&n| n > 0).unwrap_or(30);
        let _ = CATALOGUE.set((PathBuf::from(d), every, cat_label.unwrap_or_default()));
    }
    let Ok(sky_log) = opt("--sky-log") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(v) = sky_log {
        let Some(from) = v.parse::<u64>().ok() else {
            eprintln!("error: --sky-log wants a frame number");
            return Err(ExitCode::FAILURE);
        };
        let _ = SKY_LOG.set(from);
    }
    let Ok(counts) = opt("--glyph-counts") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    match counts.as_deref() {
        None | Some("up") => {}
        Some("down") => {
            let _ = GLYPH_COUNTS.set(glyphs::Counts::Down);
        }
        Some(_) => {
            eprintln!("error: --glyph-counts wants up or down");
            return Err(ExitCode::FAILURE);
        }
    }
    let Ok(glyphs) = opt("--glyphs") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(d) = glyphs {
        let _ = GLYPHS.set(PathBuf::from(d));
    }
    let (Ok(capture_seq), Ok(seq)) = (opt("--capture-seq"), opt("--seq")) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(c) = capture_seq {
        let range = match seq.as_deref().map(|v| v.split_once(',').map(|(a, b)| (a.parse::<u64>(), b.parse::<u64>()))) {
            None => (0, 300),
            Some(Some((Ok(a), Ok(b)))) => (a, b),
            _ => {
                eprintln!("error: --seq wants FROM,COUNT (frames)");
                return Err(ExitCode::FAILURE);
            }
        };
        let _ = CAPTURE_SEQ.set((PathBuf::from(c), range.0, range.1));
    }
    let Ok(geo_mode) = opt("--geo") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(g) = geo_mode {
        let Some(mode) = model2::geo::GeoMode::parse(&g) else {
            eprintln!("error: --geo wants chip, native or check");
            return Err(ExitCode::FAILURE);
        };
        let _ = GEO_MODE.set(mode);
    }
    let (Ok(jit_hot), Ok(jit_opt), Ok(jit_copro)) = (opt("--jit-hot"), opt("--jit-opt"), opt("--jit-copro")) else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let Ok(jit_cache) = opt("--jit-cache") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(dir) = jit_cache {
        let path = PathBuf::from(dir).join(model2::jit::hotlist::FILE);
        let list = model2::jit::HotList::load(&path);
        let _ = JIT_LIST.set((path, std::sync::Arc::new(list)));
    }
    let Ok(tgp2a_mode) = opt("--tgp2a") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    match tgp2a_mode.as_deref() {
        None | Some("chip") => {}
        Some("hle") => {
            let _ = TGP2A_HLE.set(true);
        }
        Some(_) => {
            eprintln!("error: --tgp2a wants chip or hle");
            return Err(ExitCode::FAILURE);
        }
    }
    let Ok(smooth) = opt("--smooth") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(v) = smooth {
        let ts: Option<Vec<f32>> =
            v.split(',').map(|t| t.trim().parse::<f32>().ok().filter(|t| (0.0..=1.0).contains(t))).collect();
        let Some(ts) = ts else {
            eprintln!("error: --smooth wants fractions from 0 to 1, e.g. 0.25,0.5,0.75");
            return Err(ExitCode::FAILURE);
        };
        if GEO_MODE.get() != Some(&model2::geo::GeoMode::Native) {
            eprintln!("error: --smooth needs --geo native (in-betweens come from the native geometrizer)");
            return Err(ExitCode::FAILURE);
        }
        let _ = SMOOTH.set(ts);
    }
    if CAPTURE_SEQ.get().is_some() && GEO_MODE.get() != Some(&model2::geo::GeoMode::Native) {
        eprintln!("error: --capture-seq needs --geo native (motion data comes from the native geometrizer)");
        return Err(ExitCode::FAILURE);
    }
    let (Ok(timing), Ok(timing_probe), Ok(timing_log)) =
        (opt("--i960-timing"), opt("--i960-timing-probe"), opt("--i960-timing-log"))
    else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    if let Some(v) = timing {
        use model2::timing::Level;
        let level = match v.as_str() {
            "low" => Level::Low,
            "mid" => Level::Mid,
            "high" => Level::High,
            _ => {
                eprintln!("error: --i960-timing wants low, mid or high");
                return Err(ExitCode::FAILURE);
            }
        };
        let probe = match timing_probe.map(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16)) {
            Some(Err(_)) => {
                eprintln!("error: --i960-timing-probe wants a hex address");
                return Err(ExitCode::FAILURE);
            }
            a => a.map(Result::unwrap),
        };
        model2::timing::set_default(model2::timing::Config { level, probe, log: timing_log.map(Into::into) });
    }
    let Ok(soundtrack) = opt("--soundtrack") else {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    };
    let mut flag = |name: &str| match args.iter().position(|a| a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let (interp, single_thread) = (flag("--interp"), flag("--single-thread"));
    NO_DIAGNOSTICS.store(flag("--no-diagnostics"), std::sync::atomic::Ordering::Relaxed);
    let jit_sync = flag("--jit-sync");
    if flag("--jit")
        || jit_sync
        || jit_hot.is_some()
        || jit_opt.is_some()
        || jit_copro.is_some()
        || JIT_LIST.get().is_some()
    {
        let mut c = model2::jit::Config { background: !jit_sync, ..model2::jit::Config::default() };
        match jit_copro.as_deref() {
            None | Some("on") => {}
            Some("off") => c.copro = false,
            Some("check") => c.copro_check = true,
            Some(_) => {
                eprintln!("error: --jit-copro wants on, off or check");
                return Err(ExitCode::FAILURE);
            }
        }
        if let Some(n) = jit_hot {
            match n.parse() {
                Ok(n) => c.hot = n,
                Err(_) => {
                    eprintln!("error: --jit-hot wants a number");
                    return Err(ExitCode::FAILURE);
                }
            }
        }
        match jit_opt.as_deref() {
            None | Some("none") => {}
            Some("speed") => c.optimise = true,
            Some(_) => {
                eprintln!("error: --jit-opt wants speed or none");
                return Err(ExitCode::FAILURE);
            }
        }
        let _ = JIT.set(c);
    }
    if flag("--no-idle-skip") {
        model2::idle::set_default(false);
    }
    if flag("--depth") {
        let _ = DEPTH.set(true);
    }
    if flag("--materials") {
        let _ = MATERIALS.set(true);
    }
    if flag("--light") || CAPTURE.get().is_some() || CAPTURE_SEQ.get().is_some() {
        let _ = LIGHT.set(true);
    }

    if args.is_empty() {
        eprint!("{USAGE}");
        return Err(ExitCode::FAILURE);
    }
    Ok(Opts { game_id, game_given, rom_dir, input, geo_frame, pack_dir, soundtrack, interp, single_thread, args })
}

/// The commands that need no ROMs; `None` if the command is not one of them.
fn dispatch_no_roms(o: &Opts) -> Option<ExitCode> {
    Some(match o.args[0].as_str() {
        "soundtrack-import" => cmd_soundtrack_import(o),
        "texpack-upscale" => cmd_texpack_upscale(o),
        "texpack-materials" => cmd_texpack_materials(o),
        "pack-lint" => cmd_pack_lint(o),
        "bezel" => bezel_cmd::main(o.game_given.then_some(o.game_id.as_str()), &o.args[1..]),
        "pack-flicker" => cmd_pack_flicker(o),
        "studio" => cmd_studio(o),
        "recording" => recording_cmd::main(o),
        "scene" => scene::main(o),
        #[cfg(all(feature = "serve", unix))]
        "call" | "session" => serve::call(o),
        #[cfg(all(feature = "serve", unix))]
        "spine" => serve::spine_main(o),
        #[cfg(all(feature = "serve", unix))]
        "moves" => moves::main(o),
        "asset" => studio::asset_main(o),
        "pack" => pack_gates::main(o),
        "project" => studio::project_main(o),
        "img" => cmd_img(o),
        "catalogue" => cmd_catalogue(o),
        "tour" if o.args.get(1).map(String::as_str) != Some("run") => tour::list(o),
        "ram" if o.args.get(1).map(String::as_str) == Some("pokes") => ram::pokes(o),
        // The table alone needs no ROM; reading values at frames does.
        "ram" if o.args.get(1).map(String::as_str) == Some("values") && !o.args.iter().any(|a| a == "--at") => {
            ram::values(o, None)
        }
        "coverage" => coverage::main(o),
        "sharc-disasm" | "sharc-check" => cmd_sharc(o),
        "m3-sound" => match m3_sound::main(&o.rom_dir, &o.args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "m3-manifest" => match m3_manifest::main(&o.rom_dir, &o.args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "m3-ram" => match m3_ram::main(&o.rom_dir, &o.args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "m3-link-net" => m3_link_net::main(&o.rom_dir, &o.args[1..]),
        "m3-link-run" => match m3_link_run::main(&o.rom_dir, &o.args[1..]) {
            Ok(()) => {
                jit_list_save();
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "m3-run-ahead" => match m3_run_ahead::main(&o.rom_dir, &o.args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "m3-boot" => match m3::boot(&o.rom_dir, &o.args[1..]) {
            Ok(()) => {
                jit_list_save();
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "temporal-check" => cmd_temporal_check(o),
        "tgp-disasm" => cmd_tgp_disasm(o),
        "scan" => cmd_scan(o),
        "web-index" => cmd_web_index(o),
        "recomp-workspace" => cmd_recomp_workspace(o),
        "rom-folder" => cmd_rom_folder(o),
        "games" => cmd_games(o),
        "inputs" => cmd_inputs(o),
        _ => return None,
    })
}

fn main() -> ExitCode {
    recomp::register();
    // The tool's loads and scans may unpack a 7z set on several threads (the player's stay on one).
    romset::set_decode_threads(4);
    model2::set_app_version(remodel_version::VERSION);
    let o = match parse_opts() {
        Ok(o) => o,
        Err(code) => return code,
    };
    if let Some(code) = dispatch_no_roms(&o) {
        return code;
    }
    // The recording names its game.
    if o.args[0] == "replay" {
        return replay::run(&o);
    }
    let cmd = o.args[0].as_str();
    let roms = match games::find(&o.game_id).and_then(|g| RomSet::load(g, &o.rom_dir, cmd == "verify")) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let roms = &roms;
    match cmd {
        "verify" => cmd_verify(&o, roms),
        "boot" => cmd_boot(&o, roms),
        "tgp-check" => cmd_tgp_check(&o, roms),
        "disasm" => cmd_disasm(&o, roms),
        "analyze" => cmd_analyze(&o, roms),
        "copro-disasm" => cmd_copro_disasm(&o, roms),
        "jit-translate" => cmd_jit_translate(&o, roms),
        "recomp" => cmd_recomp(&o, roms),
        "recomp-files" => cmd_recomp_files(&o, roms),
        "shot" => cmd_shot(&o, roms),
        "gpu-check" => cmd_gpu_check(&o, roms),
        "temporal-probe" => cmd_temporal_probe(&o, roms),
        "pack-check" if o.args.iter().any(|a| a == "--identity") => cmd_pack_check_identity(&o, roms),
        "pack-check" => cmd_pack_check(&o, roms),
        "tile-check" => cmd_tile_check(&o, roms),
        "texmap" => cmd_texmap(&o, roms),
        "depth-check" => cmd_depth_check(&o, roms),
        "flicker-check" => cmd_flicker_check(&o, roms),
        "look-render" => cmd_look_render(&o, roms),
        "lighting-check" => cmd_lighting_check(&o, roms),
        "lockstep" => cmd_lockstep(&o, roms),
        "geo-trace-words" => cmd_geo_trace_words(&o, roms),
        "geo-check" => cmd_geo_check(&o, roms),
        "geo-fuzz" => cmd_geo_fuzz(&o, roms),
        "run-ahead-check" => cmd_run_ahead_check(&o, roms),
        "camera-scan" => cmd_camera_scan(&o, roms),
        "run-ahead-profile" => cmd_run_ahead_profile(&o, roms),
        "ff-trace" => ff_trace::run(&o, roms),
        "frame-cost" => cmd_frame_cost(&o, roms),
        "latency" => cmd_latency(&o, roms),
        "run" => cmd_run(&o, roms),
        "tour" => tour::run(&o, roms),
        #[cfg(all(feature = "serve", unix))]
        "serve" => serve::run(&o, roms),
        "ram" => ram::run(&o, roms),
        "crawl" => crawl::run(&o, roms),
        "link-run" => link_run::run(&o, roms),
        "link-net" => link_net::run(&o, roms),
        "link-settings" => link_run::settings(&o, roms),
        "sound-disasm" => cmd_sound_disasm(&o, roms),
        "sound-render" => cmd_sound_render(&o, roms),
        "music-render" | "mpeg-dump" => cmd_music_render_mpeg_dump(&o, roms),
        _ => {
            eprint!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_soundtrack_import(o: &Opts) -> ExitCode {
    let args = &o.args;
    let (Some(src), Some(name)) = (args.get(1), args.get(2)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let dest = if name.contains('/') { PathBuf::from(name) } else { PathBuf::from("soundtracks").join(name) };
    match soundtrack::import(Path::new(src), &dest) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_texpack_upscale(o: &Opts) -> ExitCode {
    let game_id = &o.game_id;
    let args = &o.args;
    match texpack_upscale::main(&args[1..], game_id) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_texpack_materials(o: &Opts) -> ExitCode {
    let game_id = &o.game_id;
    let args = &o.args;
    match texpack_materials::main(&args[1..], game_id) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Where `run` writes with no `--out`: `out/GAME`, or, when `REMODEL_SCRATCH`
/// names an agent's own scratch folder (`make agent-setup` sets it), a
/// private `run/GAME` inside it, so two agents never write one output.
/// The EEPROM that private run starts from is a fresh copy of the shared
/// `out/GAME/eeprom.bin` (which stays read-only), so its state hashes are
/// the ones a run in `out/GAME` gives.
fn default_run_dir(game: &str) -> PathBuf {
    let shared = PathBuf::from("out").join(game);
    let Some(scratch) = std::env::var_os("REMODEL_SCRATCH").filter(|s| !s.is_empty()) else {
        return shared;
    };
    let dir = PathBuf::from(scratch).join("run").join(game);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::remove_file(dir.join("eeprom.bin"));
    if shared.join("eeprom.bin").is_file() {
        let _ = std::fs::copy(shared.join("eeprom.bin"), dir.join("eeprom.bin"));
    }
    println!("output        {} (private: REMODEL_SCRATCH)", dir.display());
    dir
}

fn cmd_studio(o: &Opts) -> ExitCode {
    // `studio sharing` answers with its own data (sharing_cmd.rs).
    if o.args.get(1).map(String::as_str) == Some("sharing") {
        return sharing_cmd::main(o);
    }
    let ctx = studio::Ctx {
        game: o.game_id.clone(),
        rom: o.rom_dir.clone(),
        jit: std::env::args().any(|a| a == "--jit"),
        input: o.input.clone(),
    };
    // The answer of a studio command (studio_answer.rs): with `--json` the
    // run is repeated without it and made into one object (the place where
    // the shared answer module takes over); without, the text, with the
    // exit codes 0 done, 1 a check failed, 2 a wrong request, 3 something
    // missing, 4 internal. Errors are `error: ` lines, warnings `warning: `
    // lines and a suggested next command a `next: ` line, on stderr.
    if o.args.iter().any(|a| a == "--json") {
        let argv: Vec<String> = std::env::args().skip(1).filter(|a| a != "--json").collect();
        let ans = studio_answer::run_as_answer(&argv);
        ans.print_json();
        return ans.exit_code();
    }
    match studio::main(&o.args[1..], &ctx) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(studio_answer::Code::GateFailed as u8),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(studio_answer::classify(&e) as u8)
        }
    }
}

/// `remodel img VERB`: sheet, diff and stats of images (img_cmd.rs).
fn cmd_img(o: &Opts) -> ExitCode {
    let (answer, json) = img_cmd::run(&o.args[1..]);
    img_cmd::finish(answer, json)
}

fn cmd_catalogue(o: &Opts) -> ExitCode {
    match catalogue::main(&o.args[1..], &o.game_id) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_pack_lint(o: &Opts) -> ExitCode {
    let args = &o.args;
    match pack_lint::main(&args[1..]) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_pack_flicker(o: &Opts) -> ExitCode {
    let mut top = 30;
    let mut limit = gates::FLICKER_PX_PER_100_FRAMES;
    let mut files = Vec::new();
    let mut it = o.args[1..].iter();
    while let Some(a) = it.next() {
        if a == "--top" {
            top = it.next().and_then(|v| v.parse().ok()).unwrap_or(top);
        } else if a == "--limit" {
            match it.next().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v >= 0.0) {
                Some(v) => limit = v,
                None => {
                    eprintln!("error: --limit wants a number of pixels per 100 frames");
                    return ExitCode::from(2);
                }
            }
        } else {
            files.push(Path::new(a));
        }
    }
    if files.is_empty() {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    }
    match model2::packlog::report(&files, top) {
        Ok(r) => {
            print!("{r}");
            // The `flicker` gate: pixels involved in changes per 100 frames, on each log.
            let mut over = 0;
            for f in &files {
                let fl = model2::packlog::flicker(&std::fs::read_to_string(f).unwrap_or_default());
                let v = fl.px_per_100_frames();
                println!(
                    "flicker gate  {}: {v:.0} px per 100 frames over {} frames, {} changes (pass: at most {limit:.0}): {}",
                    f.display(),
                    fl.blocks,
                    fl.changes,
                    if v > limit { "ERROR" } else { "pass" }
                );
                over += (v > limit) as usize;
            }
            if over > 0 {
                eprintln!("error: flicker over the limit in {over} log(s)");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_sharc(o: &Opts) -> ExitCode {
    let args = &o.args;
    let cmd = &o.args[0];
    let r = match (cmd.as_str(), args.get(1)) {
        ("sharc-disasm", Some(file)) => {
            let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{file}.lst")));
            sharc::disasm(Path::new(file), &out)
        }
        ("sharc-check", Some(_)) => sharc::check(&args[1..], 10_000_000),
        _ => {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_temporal_check(o: &Opts) -> ExitCode {
    let mut args = o.args.clone();
    let Some(root) = args.get(1).map(PathBuf::from) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let every = match args.iter().position(|a| a == "--every") {
        Some(i) => match args.get(i + 1).and_then(|v| v.parse::<usize>().ok()).filter(|&n| n > 0) {
            Some(n) => {
                args.drain(i..i + 2);
                n
            }
            None => {
                eprintln!("error: --every wants a number of frames");
                return ExitCode::FAILURE;
            }
        },
        None => 10,
    };
    // Flags: --no-gpu, --gpu-only, --bench [FRAMES], --tune K=V,..., --crop X,Y,W,H
    // (repeatable), --ref-cache DIR.
    let mut take = |name: &str| -> Option<Option<String>> {
        let i = args.iter().position(|a| a == name)?;
        let v = args.get(i + 1).filter(|v| !v.starts_with("--")).cloned();
        args.drain(i..i + 1 + v.is_some() as usize);
        Some(v)
    };
    let no_gpu = take("--no-gpu").is_some();
    let gpu_only = take("--gpu-only").is_some();
    let bench = take("--bench");
    let tune = take("--tune").flatten();
    let ref_cache = take("--ref-cache").flatten().map(PathBuf::from);
    let at: Vec<u64> = take("--at").flatten().unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
    let inspect = take("--inspect").is_some();
    let dump = match take("--dump")
        .map(|d| d.unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect::<Vec<usize>>())
    {
        None => None,
        Some(v) => match v[..] {
            [x, y, w, h] => Some((x, y, w, h, 100)),
            [x, y, w, h, s @ (100 | 67 | 50)] => Some((x, y, w, h, s)),
            _ => {
                eprintln!("error: --dump wants X,Y,W,H[,SCALE] in output pixels (scale 100, 67 or 50)");
                return ExitCode::FAILURE;
            }
        },
    };
    let mut crops = Vec::new();
    while let Some(c) = take("--crop") {
        let v: Vec<usize> = c.unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
        let [x, y, w, h] = v[..] else {
            eprintln!("error: --crop wants X,Y,W,H in output pixels");
            return ExitCode::FAILURE;
        };
        crops.push((x, y, w, h));
    }
    let tuning = match tune.map(|t| gpu::TemporalTuning::parse(&t)).transpose() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: --tune: {e}");
            return ExitCode::FAILURE;
        }
    };
    let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| root.join("check"));
    let view =
        VIEW.get().copied().unwrap_or_else(|| model2::video::View::new(1080, 16.0 / 9.0, model2::video::Hud::Edges));
    if let Some(n) = bench {
        let frames = n.and_then(|n| n.parse().ok()).unwrap_or(30);
        return match temporal_check::bench(&root, &view, frames, 8) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let depth = DEPTH.get().copied().unwrap_or(false);
    let opts = temporal_check::Options {
        view,
        every,
        out,
        gpu: !no_gpu,
        gpu_only,
        tuning,
        crops,
        ref_cache,
        at,
        depth,
        inspect,
        dump,
    };
    match temporal_check::run(&root, &opts) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_tgp_disasm(o: &Opts) -> ExitCode {
    let game_id = &o.game_id;
    let args = &o.args;
    // A 2A game's uploaded TGP program (`run` writes out/GAME/tgp.bin).
    let file = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(game_id).join("tgp.bin"));
    let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| file.with_extension("lst"));
    match tgp_disasm::disasm(&file, &out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_scan(o: &Opts) -> ExitCode {
    let rom_dir = &o.rom_dir;
    // The loads below share what the 7z blocks decoded for the one before (a game, then its variants).
    let _blocks = romset::keep_blocks(rom_dir);
    let started = std::time::Instant::now();
    let sets = romset::sets_with_clones(rom_dir);
    eprintln!("scan: {} sets in {:.2?} ({})", sets.len(), started.elapsed(), rom_dir.display());
    if sets.is_empty() {
        eprintln!("no sets in {} (expected <set>.zip, <set>.7z or <set>/)", rom_dir.display());
        return ExitCode::FAILURE;
    }
    let mut supported = 0;
    for set in &sets {
        match games::find(set) {
            Ok(g) => {
                supported += 1;
                let state = match RomSet::load(g, rom_dir, true) {
                    Ok(_) => "ok".to_string(),
                    Err(e) => format!("bad: {e}"),
                };
                println!("{set:<12} {:<34} {state}", g.title);
            }
            Err(_) => println!("{set:<12} {:<34} not supported yet", "-"),
        }
    }
    println!("{} sets, {supported} supported", sets.len());
    ExitCode::SUCCESS
}

fn cmd_web_index(o: &Opts) -> ExitCode {
    let rom_dir = &o.rom_dir;
    let args = &o.args;
    let games = web_index(rom_dir);
    if let Some(dir) = args.get(1).map(PathBuf::from) {
        let path = dir.join("games.json");
        if let Err(e) = std::fs::write(&path, games_json(&games, &dir)) {
            eprintln!("error: {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
        eprintln!("wrote {} ({} games)", path.display(), games.len());
    }
    for g in games {
        println!("{}", g.id);
    }
    ExitCode::SUCCESS
}

fn cmd_recomp_workspace(o: &Opts) -> ExitCode {
    let args = &o.args;
    let out = Path::new(recomp_crates::DIR);
    let r = match args.get(1).map(String::as_str) {
        None => recomp_crates::programs(out)
            .and_then(|names| recomp_crates::write_workspace(out, out, &names, recomp_crates::Front::Native)),
        Some("--web") if args.len() > 2 => {
            recomp_crates::write_workspace(Path::new(&args[2]), out, &args[3..], recomp_crates::Front::Web)
        }
        _ => {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = r {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_rom_folder(o: &Opts) -> ExitCode {
    let game_id = &o.game_id;
    let rom_dir = &o.rom_dir;
    // The set folder in --rom with all of the game's chips (its own or
    // its parent's), for the browser build's pages.
    let Ok(g) = games::find(game_id) else {
        eprintln!("error: unknown game '{game_id}'");
        return ExitCode::FAILURE;
    };
    match romset::rom_folder(g, rom_dir) {
        Some(set) => {
            println!("{set}");
            ExitCode::SUCCESS
        }
        None => ExitCode::FAILURE,
    }
}

fn cmd_games(_o: &Opts) -> ExitCode {
    // Titles, then each variant (`--game` takes either); last, the set it is a
    // version of ("-" for none) and, for a variant, its label and kind.
    for g in games::ALL {
        println!("{:<10} {:<20} {:<12} {}", g.id, g.title, format!("{:?}", g.board), g.parent.unwrap_or("-"));
    }
    for v in romset::variants::all() {
        let Some(g) = romset::variants::resolve(v) else { continue };
        let kind = format!(
            "{}{}{}",
            v.kind.label(),
            if v.kind_confirmed { "" } else { ", unconfirmed" },
            if v.plays { "" } else { ", does not play yet" }
        );
        println!("{:<10} {:<20} {:<12} {}  ({}; {kind})", g.id, g.title, format!("{:?}", g.board), v.parent, v.label);
    }
    ExitCode::SUCCESS
}

fn cmd_inputs(o: &Opts) -> ExitCode {
    let game_id = &o.game_id;
    let Ok(g) = games::find(game_id) else {
        eprintln!("error: unknown game '{game_id}'");
        return ExitCode::FAILURE;
    };
    let c = &g.controls;
    println!("{} inputs (name: port bit / channel centre):", g.id);
    for b in c.buttons {
        println!("  {:<10} port {} bit 0x{:02x}", b.name, b.port, b.bit);
    }
    for a in c.analogs {
        println!("  {:<10} analog channel {}, centre 0x{:02x}", a.name, a.channel, a.centre);
    }
    println!("coin-start = {}", c.coin_start);
    println!("player bindings (keys / pad):\n{}", romset::Bindings::defaults(c).describe().trim_end());
    ExitCode::SUCCESS
}

fn cmd_verify(_o: &Opts, roms: &RomSet) -> ExitCode {
    for r in roms.game.files {
        println!("ok  {:<14} {:>8x}  {:?}", r.name, r.size, r.role);
    }
    println!("{}: all {} chips match", roms.game.id, roms.game.files.len());
    ExitCode::SUCCESS
}

fn cmd_boot(_o: &Opts, roms: &RomSet) -> ExitCode {
    let img = Image { base: 0, bytes: &roms.program };
    let Some(b) = read_boot(&img) else {
        eprintln!("error: boot record out of range");
        return ExitCode::FAILURE;
    };
    println!("prcb        {:#x}", b.prcb);
    println!("reset ip    {:#x}", b.reset_ip);
    println!("int table   {:#x}", b.int_table);
    println!("sysproc     {:#x}", b.sysproc_table);
    println!("fault table {:#x}", b.fault_table);
    let mut by_target: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (k, a) in &b.seeds {
        by_target.entry(*a).or_default().push(format!("{k:?}"));
    }
    for (a, ks) in by_target {
        let shown = if ks.len() > 4 {
            format!("{} .. {} ({} entries)", ks[0], ks[ks.len() - 1], ks.len())
        } else {
            ks.join(", ")
        };
        println!("  {a:#08x}  {shown}");
    }
    ExitCode::SUCCESS
}

fn cmd_tgp_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let game_id = &o.game_id;
    let args = &o.args;
    // A 2A game's uploaded TGP program on the interpreter, with the
    // board's function ROM.
    let file = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(game_id).join("tgp.bin"));
    let bytes = match std::fs::read(&file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: {}: {e} (`make run GAME={game_id}` writes it)", file.display());
            return ExitCode::FAILURE;
        }
    };
    let program: Vec<u32> = bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    let tables: Vec<u32> = roms
        .bank(romset::Role::CoproData)
        .as_chunks::<4>()
        .0
        .iter()
        .take(0x1_0000)
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    match tgp_check::check(&program, tables) {
        Ok(true) => {}
        Ok(false) => return ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn cmd_disasm(o: &Opts, roms: &RomSet) -> ExitCode {
    // REMODEL_DISASM_IMAGE=FILE:BASE disassembles a memory dump (written by
    // REMODEL_RAM_DUMP) in place of the program ROM, FILE loaded at BASE.
    let dump = std::env::var("REMODEL_DISASM_IMAGE").ok().and_then(|v| {
        let (f, b) = v.split_once(':')?;
        Some((std::fs::read(f).ok()?, parse_num(b)?))
    });
    let img = match &dump {
        Some((bytes, base)) => Image { base: *base, bytes },
        None => Image { base: 0, bytes: &roms.program },
    };
    let args = &o.args;
    let Some(mut pc) = args.get(1).and_then(|s| parse_num(s)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let count = args.get(2).and_then(|s| parse_num(s)).unwrap_or(32);
    for _ in 0..count {
        let i = img.decode(pc);
        println!("{:08x}  {:08x}  {i}", i.addr, i.word);
        pc = i.next();
    }
    ExitCode::SUCCESS
}

fn cmd_analyze(o: &Opts, roms: &RomSet) -> ExitCode {
    let img = Image { base: 0, bytes: &roms.program };
    let args = &o.args;
    let default_out = format!("out/{}/program.lst", roms.game.id);
    let out = PathBuf::from(args.get(1).map(String::as_str).unwrap_or(&default_out));
    let Some(b) = read_boot(&img) else {
        eprintln!("error: boot record out of range");
        return ExitCode::FAILURE;
    };
    let seeds: Vec<u32> = b.seeds.iter().map(|s| s.1).collect();
    // Use the interpreter's trace from `remodel run`, when present.
    let dir = PathBuf::from("out").join(roms.game.id);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let trace = Trace::parse(&read("coverage.txt"), &read("indirect.txt"));
    let a = explore(&img, &seeds, &trace);

    let mut text = String::new();
    for (addr, i) in &a.insns {
        if a.functions.contains(addr) {
            let _ = writeln!(text, "\nsub_{addr:x}:");
        } else if a.labels.contains(addr) {
            let _ = writeln!(text, "loc_{addr:x}:");
        }
        let _ = writeln!(text, "  {addr:08x}  {i}");
    }
    if let Some(dir) = out.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&out, text) {
        eprintln!("error: {}: {e}", out.display());
        return ExitCode::FAILURE;
    }

    let code_bytes: u32 = a.insns.values().map(|i| i.size).sum();
    println!("instructions  {}", a.insns.len());
    println!(
        "code bytes    {code_bytes:#x} ({:.1}% of {:#x})",
        100.0 * code_bytes as f64 / roms.program.len() as f64,
        roms.program.len()
    );
    println!("functions     {} ({} via lda code pointers)", a.functions.len(), a.speculative.len());
    println!("indirect      {} (jump tables / function pointers to resolve)", a.indirect.len());
    if !trace.executed.is_empty() {
        let confirmed = trace.executed.iter().filter(|e| a.insns.contains_key(e)).count();
        let spec_hit = a.speculative.iter().filter(|p| trace.executed.contains(p)).count();
        println!(
            "trace         {} executed, {} in listing; {} indirect pairs; {} of {} pointer guesses ran",
            trace.executed.len(),
            confirmed,
            trace.indirect.len(),
            spec_hit,
            a.speculative.len()
        );
    }
    println!("invalid stops {}", a.invalid.len());
    for &p in a.invalid.iter().take(8) {
        println!("  invalid at {p:#x}");
    }

    // Bucket static data references by 1MB region: a first, empirical
    // memory map of what the game touches.
    let mut regions: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for (&t, &n) in &a.data_refs {
        let e = regions.entry(t >> 20).or_default();
        e.0 += 1;
        e.1 += n;
    }
    println!("static data references by 1MB region:");
    for (r, (addrs, refs)) in regions {
        println!("  {:#010x}  {addrs:>5} addrs  {refs:>6} refs", r << 20);
    }
    println!("listing written to {}", out.display());
    ExitCode::SUCCESS
}

fn cmd_copro_disasm(o: &Opts, roms: &RomSet) -> ExitCode {
    let args = &o.args;
    let dir = PathBuf::from("out").join(roms.game.id);
    let input = args.get(1).map(PathBuf::from).unwrap_or_else(|| dir.join("copro.bin"));
    let Ok(bin) = std::fs::read(&input) else {
        eprintln!("error: {}: not found (run `make run` first)", input.display());
        return ExitCode::FAILURE;
    };
    copro_disasm(&bin, &input.with_extension("lst"));
    ExitCode::SUCCESS
}

fn cmd_jit_translate(_o: &Opts, roms: &RomSet) -> ExitCode {
    let img = Image { base: 0, bytes: &roms.program };
    // The whole program as `recomp` would compile it, on the JIT.
    let dir = PathBuf::from("out").join(roms.game.id);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let trace = Trace::parse(&read("coverage.txt"), &read("indirect.txt"));
    let Some(b) = read_boot(&img) else {
        eprintln!("error: boot record out of range");
        return ExitCode::FAILURE;
    };
    let seeds: Vec<u32> = b.seeds.iter().map(|s| s.1).collect();
    let t0 = std::time::Instant::now();
    let a = explore(&img, &seeds, &trace);
    let mut insns = a.insns;
    insns.retain(|addr, _| (!a.speculative.contains(addr) || trace.executed.contains(addr)) && addr & 3 == 0);
    for &addr in trace.executed.iter().filter(|&&a| img.contains(a)) {
        insns.entry(addr).or_insert_with(|| img.decode(addr));
    }
    let mut entries: BTreeSet<u32> = a.functions.iter().copied().collect();
    entries.extend(trace.indirect.iter().map(|&(_, t)| t).filter(|&t| img.contains(t)));
    entries.extend(seeds);
    let found = t0.elapsed();
    let mut m = model2::Machine::new(roms);
    if let Err(e) = m.enable_jit(JIT.get().copied().unwrap_or_default()) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    let t1 = std::time::Instant::now();
    let blocks = m.jit_translate_program(&insns, &entries).unwrap_or(0);
    println!(
        "discovery     {} instructions ({} executed in coverage.txt) in {:.1} ms",
        insns.len(),
        trace.executed.len(),
        found.as_secs_f64() * 1e3
    );
    println!("translated    {blocks} blocks in {:.1} ms", t1.elapsed().as_secs_f64() * 1e3);
    jit_report(&m);
    ExitCode::SUCCESS
}

fn cmd_recomp(_o: &Opts, roms: &RomSet) -> ExitCode {
    let img = Image { base: 0, bytes: &roms.program };
    let dir = PathBuf::from("out").join(roms.game.id);
    let out = PathBuf::from(recomp_crates::DIR);
    let _ = std::fs::create_dir_all(&out);
    let mut made = 0;
    {
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
        let trace = Trace::parse(&read("coverage.txt"), &read("indirect.txt"));
        if trace.executed.is_empty() {
            eprintln!("i960: no coverage.txt in {} (run `make run` first)", dir.display());
        }
        let Some(b) = read_boot(&img) else {
            eprintln!("error: boot record out of range");
            return ExitCode::FAILURE;
        };
        let seeds: Vec<u32> = b.seeds.iter().map(|s| s.1).collect();
        let a = explore(&img, &seeds, &trace);
        // Only code the interpreter ran or control flow reaches for
        // certain; `lda` pointer guesses may be data.
        let mut insns = a.insns;
        insns.retain(|addr, _| !a.speculative.contains(addr) || trace.executed.contains(addr));
        // Instructions are word aligned: discovery can decode data
        // at an odd address (schamp's 0x20E), and a block there
        // would take the table slot of the word it sits in.
        insns.retain(|addr, _| addr & 3 == 0);
        // Code run from RAM (waverunr copies routines to work RAM)
        // stays on the interpreter: only program ROM is compiled.
        for &addr in trace.executed.iter().filter(|&&a| img.contains(a)) {
            insns.entry(addr).or_insert_with(|| img.decode(addr));
        }
        let mut entries: BTreeSet<u32> = a.functions.iter().copied().collect();
        entries.extend(trace.indirect.iter().map(|&(_, t)| t).filter(|&t| img.contains(t)));
        entries.extend(seeds);
        let hash = model2::program_hash(roms);
        let code = i960::codegen::program_module(&insns, &entries, hash, model2::bus::costs_of(roms.game.board));
        let path = match recomp_crates::write_program(&out, &format!("i960_{hash:016x}"), &code) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        let blocks = code.matches("\nfn b").count();
        println!("i960: {} instructions in {blocks} blocks -> {}", insns.len(), path.display());
        made += 1;
    }
    // Model 2B's copro and geometrizer are SHARCs: their programs
    // are ADSP-21062 code.
    let sharc = model2::geo::Core::of(roms.game.board) == model2::geo::Core::Sharc;
    let tgp_programs: &[&str] = if sharc { &[] } else { &["copro", "geo"] };
    for name in ["copro", "geo"].into_iter().filter(|_| sharc) {
        let p = match sharc_program(&dir, name) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{name}: {e} (run `make run` first)");
                continue;
            }
        };
        let (prog, words, found, ran) = (&p.image, &p.words, &p.found, &p.ran);
        let extra = ran.difference(found).count();
        for note in adsp2106x::codegen::check(prog, words) {
            println!("{name}: {note}");
        }
        let code = adsp2106x::codegen::program_module(prog, words);
        let krate = p.krate();
        // Crates were named after the whole image before they were
        // named after their code: that one is out of date.
        let old = out.join(format!("sharc_{:016x}", adsp2106x::cpu::program_hash(prog)));
        if old != out.join(&krate) && old.is_dir() {
            let _ = std::fs::remove_dir_all(&old);
        }
        let path = match recomp_crates::add_role(&out, &krate, name)
            .and_then(|()| recomp_crates::write_program(&out, &krate, &code))
        {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!(
            "{name}: SHARC, {} of {} words recompiled ({} found statically, {extra} more from {} executed) -> {}",
            words.len(),
            prog.len(),
            found.len(),
            ran.len(),
            path.display()
        );
        made += 1;
    }
    for &name in tgp_programs {
        let (Ok(bin), Ok(cov)) = (
            std::fs::read(dir.join(format!("{name}.bin"))),
            std::fs::read_to_string(dir.join(format!("{name}-coverage.txt"))),
        ) else {
            eprintln!("{name}: no {name}.bin / {name}-coverage.txt in {} (run `make run` first)", dir.display());
            continue;
        };
        let prog: Vec<u64> = bin.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
        let words: Vec<u32> = cov.lines().filter_map(|l| u32::from_str_radix(l.trim(), 16).ok()).collect();
        let hash = mb86235::cpu::program_hash(&prog);
        let code = mb86235::codegen::program_module(&prog, &words);
        let path = match recomp_crates::write_program(&out, &format!("tgp_{hash:016x}"), &code) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!("{name}: {} of {} words recompiled -> {}", words.len(), prog.len(), path.display());
        made += 1;
    }
    if made == 0 {
        return ExitCode::FAILURE;
    }
    // Every game's programs, not just this one's: the native build
    // has them all.
    if let Err(e) = recomp_crates::programs(&out)
        .and_then(|names| recomp_crates::write_workspace(&out, &out, &names, recomp_crates::Front::Native))
    {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    println!("workspace: {}/Cargo.toml", out.display());
    ExitCode::SUCCESS
}

fn cmd_recomp_files(_o: &Opts, roms: &RomSet) -> ExitCode {
    let dir = PathBuf::from("out").join(roms.game.id);
    let mut hashes = vec![format!("i960_{:016x}", model2::program_hash(roms))];
    let sharc = model2::geo::Core::of(roms.game.board) == model2::geo::Core::Sharc;
    for name in ["copro", "geo"] {
        if sharc {
            if let Ok(p) = sharc_program(&dir, name) {
                hashes.push(p.krate());
            }
        } else if let Ok(bin) = std::fs::read(dir.join(format!("{name}.bin"))) {
            let prog: Vec<u64> = bin.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
            hashes.push(format!("tgp_{:016x}", mb86235::cpu::program_hash(&prog)));
        }
    }
    hashes.dedup();
    let out = Path::new(recomp_crates::DIR);
    // Moves loose files from the older layout into crates.
    let have = recomp_crates::programs(out).unwrap_or_default();
    for f in hashes.iter().filter(|f| have.contains(f)) {
        println!("{f}");
    }
    ExitCode::SUCCESS
}

fn cmd_shot(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let Some(path) = args.get(1).map(PathBuf::from) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let frame = args.get(2).and_then(|s| parse_num(s)).map_or(roms.game.attract_frame, u64::from);
    let script = match model2::input::InputScript::parse(input.as_deref().unwrap_or(""), &roms.game.controls) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: --input: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut m = machine(roms);
    if interp {
        m.disable_native();
    }
    m.bus.geo.set_threaded(!single_thread);
    while m.frames < frame {
        let last = m.frames;
        if let Err(s) = m.run_slice(u64::MAX) {
            eprintln!("error: stopped at frame {}: {s:?}", m.frames);
            return ExitCode::FAILURE;
        }
        if m.frames != last {
            script.apply(m.frames, &mut m.bus);
        }
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    snapshot(&mut m, &path);
    println!("frame {frame} -> {}", path.display());
    ExitCode::SUCCESS
}

fn cmd_gpu_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let pack_dir = &o.pack_dir;
    let args = &o.args;
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let (aa, depth) = (AA.get().copied().unwrap_or(1), DEPTH.get().copied().unwrap_or(false));
    // With --materials: lamps for the pack's maps, from each
    // capture's side channel (also with --light, for the frame to
    // compare with).
    let light = light_options_lamps(roms.game, materials_on() && pack_dir.is_some());
    let side = LIGHT.get().is_some() || materials_on();
    let pack = pack_dir.as_deref();
    if let Err(e) = gpu_check::run(
        &root,
        windows,
        aa,
        depth,
        BLOOM.get().copied().unwrap_or(0),
        pack,
        tex_filter(),
        light.as_ref(),
        side,
    ) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_temporal_probe(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let pack_dir = &o.pack_dir;
    let single_thread = o.single_thread;
    let args = &o.args;
    let quality = gpu::Quality {
        depth: DEPTH.get().copied().unwrap_or(false),
        temporal: TEMPORAL.get().copied().unwrap_or(100),
        stipple: STIPPLE.get().copied().unwrap_or_default(),
        bloom: BLOOM.get().copied().unwrap_or(0),
        ..Default::default()
    };
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let view = VIEW.get().copied();
    let result = if args.get(1).map(String::as_str) == Some("live") {
        let (Some(from), Some(count), Some(out)) =
            (args.get(2).and_then(|s| parse_num(s)), args.get(3).and_then(|s| parse_num(s)), args.get(4))
        else {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        };
        match model2::input::InputScript::parse(input.as_deref().unwrap_or(""), &roms.game.controls) {
            Ok(script) => {
                let mut m = machine(roms);
                m.bus.geo.set_threaded(!single_thread);
                temporal_probe::live(&mut m, &script, from.into(), count.into(), windows, view, quality, Path::new(out))
            }
            Err(e) => Err(format!("--input: {e}")),
        }
    } else {
        let default = PathBuf::from("out").join(roms.game.id).join("capture");
        let root = args.get(1).map(PathBuf::from).unwrap_or(default);
        let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out/scratch/temporal-probe"));
        // With a pack and --materials: its maps, lit from each
        // capture's side channel (also with --light).
        let light = light_options_lamps(roms.game, materials_on() && pack_dir.is_some());
        let side = LIGHT.get().is_some() || materials_on();
        let lq = gpu_light(light.as_ref());
        let quality = gpu::Quality {
            shading: lq.shading,
            shading_fine: lq.shading_fine,
            shading_balance: lq.shading_balance,
            tex_filter: tex_filter(),
            ..quality
        };
        let pack = pack_dir.as_deref();
        temporal_probe::captures(&root, windows, view, quality, &out, light.as_ref(), pack, side)
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_pack_check_identity(o: &Opts, roms: &RomSet) -> ExitCode {
    let pack_dir = &o.pack_dir;
    let mut args = o.args.clone();
    args.retain(|a| a != "--identity");
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("pack-identity"));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let (aa, depth) = (AA.get().copied().unwrap_or(1), DEPTH.get().copied().unwrap_or(false));
    if let Err(e) = pack_check::identity(&root, windows, VIEW.get().copied(), aa, depth, pack_dir.as_deref(), &out) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_pack_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let pack_dir = &o.pack_dir;
    let mut args = o.args.clone();
    let Some(pack) = &pack_dir else {
        eprintln!("error: pack-check needs --texture-pack DIR");
        return ExitCode::FAILURE;
    };
    let mut probes = Vec::new();
    while let Some(i) = args.iter().position(|a| a == "--probe") {
        let Some(p) = args.get(i + 1).and_then(|v| depth_check::Probe::parse(v)) else {
            eprintln!("error: --probe wants X,Y@FRAME (output pixel, captured frame)");
            return ExitCode::FAILURE;
        };
        probes.push(p);
        args.drain(i..i + 2);
    }
    if !probes.is_empty() && !materials_on() {
        eprintln!("error: pack-check --probe is for --materials");
        return ExitCode::FAILURE;
    }
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("pack-check"));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let (aa, depth) = (AA.get().copied().unwrap_or(1), DEPTH.get().copied().unwrap_or(false));
    let light = light_options(roms.game);
    let materials = light_options_lamps(roms.game, materials_on());
    let materials = materials.filter(|o| o.lamps);
    if let Err(e) = pack_check::run(
        &root,
        windows,
        VIEW.get().copied(),
        aa,
        depth,
        pack,
        &out,
        light.as_ref(),
        materials.as_ref(),
        &probes,
    ) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_tile_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let pack_dir = &o.pack_dir;
    let args = &o.args;
    let Some(pack) = &pack_dir else {
        eprintln!("error: tile-check needs --texture-pack DIR");
        return ExitCode::FAILURE;
    };
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("tile-check"));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let light = light_options(roms.game);
    if let Err(e) = pack_check::run_tiles(&root, windows, VIEW.get().copied(), pack, &out, light.as_ref()) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_texmap(o: &Opts, roms: &RomSet) -> ExitCode {
    let mut args = o.args.clone();
    let mut num = |flag: &str, default: usize| -> Result<usize, String> {
        match args.iter().position(|a| a == flag) {
            None => Ok(default),
            Some(i) => {
                let v = args.get(i + 1).and_then(|v| v.parse::<usize>().ok()).filter(|&v| v > 0);
                let v = v.ok_or(format!("{flag} wants a number above 0"))?;
                args.drain(i..i + 2);
                Ok(v)
            }
        }
    };
    let (every, viewer_frames, group_cap) =
        match (num("--every", 1), num("--viewer-frames", 10), num("--group-cap", 24)) {
            (Ok(a), Ok(b), Ok(c)) => (a, b, c),
            (a, b, c) => {
                eprintln!("error: {}", [a.err(), b.err(), c.err()].into_iter().flatten().next().unwrap_or_default());
                return ExitCode::FAILURE;
            }
        };
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("texmap"));
    let light = light_options(roms.game);
    let view =
        VIEW.get().copied().unwrap_or_else(|| model2::video::View::new(768, 4.0 / 3.0, model2::video::Hud::Center));
    let opts = texmap::Options {
        view,
        windows: (roms.game.hud_windows, roms.game.hud_element_windows),
        light: light.as_ref(),
        viewer_frames,
        group_cap,
        every,
    };
    if let Err(e) = texmap::run(&root, &out, roms.game.id, &opts) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_look_render(o: &Opts, roms: &RomSet) -> ExitCode {
    let mut args = o.args.clone();
    let mut frames = Vec::new();
    let mut bench = 0usize;
    for flag in ["--frames", "--bench"] {
        if let Some(i) = args.iter().position(|a| a == flag) {
            let Some(v) = args.get(i + 1).cloned() else {
                eprintln!("error: {flag} wants a value");
                return ExitCode::FAILURE;
            };
            args.drain(i..i + 2);
            if flag == "--bench" {
                let Ok(n) = v.parse::<usize>() else {
                    eprintln!("error: --bench wants a number of draws");
                    return ExitCode::FAILURE;
                };
                bench = n;
            } else {
                match v.split(',').map(|f| f.trim().parse::<u64>()).collect::<Result<Vec<_>, _>>() {
                    Ok(f) => frames = f,
                    Err(_) => {
                        eprintln!("error: --frames wants captured frame numbers, e.g. 2100,3300");
                        return ExitCode::FAILURE;
                    }
                }
            }
        }
    }
    let Some(look) = LOOK.get().cloned() else {
        eprintln!("error: look-render needs --look FILE (or `--look comic`), and takes --look-set NAME=VALUE");
        return ExitCode::FAILURE;
    };
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("look-render"));
    // A look with toon bands lights smooth-shaded polygons: vertex shading
    // unless asked otherwise.
    let mut light = light_options(roms.game);
    if light.is_none() && look.params.toon_steps() >= 2 {
        light = Some(model2::light::Options::new(
            model2::light::Shading::Vertex,
            model2::light::CREASE_AUTO,
            &roms.game.shading,
            roms.game.hud_windows,
        ));
    }
    let view =
        VIEW.get().copied().unwrap_or_else(|| model2::video::View::new(1080, 16.0 / 9.0, model2::video::Hud::Edges));
    let quality = gpu::Quality {
        msaa: AA.get().copied().unwrap_or(1),
        depth: DEPTH.get().copied().unwrap_or(false),
        tex_filter: TEX_FILTER.get().copied().unwrap_or_default(),
        ..gpu_light(light.as_ref())
    };
    let opts = look_render::Options {
        view,
        windows: (roms.game.hud_windows, roms.game.hud_element_windows),
        light: light.as_ref(),
        look,
        pack: o.pack_dir.as_deref(),
        quality,
        frames,
        bench,
    };
    if let Err(e) = look_render::run(&root, &out, &opts) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_depth_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let mut args = o.args.clone();
    let (mut probes, mut against) = (Vec::new(), None);
    while let Some(i) = args.iter().position(|a| a == "--probe" || a == "--against") {
        let (Some(v), true) = (args.get(i + 1).cloned(), args[i] == "--probe") else {
            against = args.get(i + 1).map(PathBuf::from);
            args.drain(i..(i + 2).min(args.len()));
            continue;
        };
        let Some(p) = depth_check::Probe::parse(&v) else {
            eprintln!("error: --probe wants X,Y@FRAME (output pixel, captured frame)");
            return ExitCode::FAILURE;
        };
        probes.push(p);
        args.drain(i..i + 2);
    }
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out").join(roms.game.id).join("depth-check"));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let (aa, against) = (AA.get().copied().unwrap_or(1), against.as_deref());
    let light = light_options(roms.game);
    if let Err(e) = depth_check::run(&root, windows, VIEW.get().copied(), aa, &out, &probes, against, light.as_ref()) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_flicker_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let mut args = o.args.clone();
    let mut opts = flicker_check::Options {
        view: VIEW.get().copied(),
        gpu: false,
        depth: DEPTH.get().copied().unwrap_or(false),
        rule: None,
        against: None,
        range: (0, u64::MAX),
        threshold: 24,
        hold: 8,
        top: 30,
        still: true,
        rect: None,
        shots: Vec::new(),
        probes: Vec::new(),
    };
    let (mut decals, mut pops, mut chains, mut misdrawn) = (false, false, false, false);
    let mut i = 1;
    while i < args.len() {
        let (flag, value) = (args[i].clone(), args.get(i + 1).cloned().unwrap_or_default());
        let rule = flicker_check::Rule::parse(&value);
        let list: Vec<usize> = value.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let used = match (flag.as_str(), list.as_slice()) {
            ("--gpu", _) => {
                opts.gpu = true;
                1
            }
            ("--decals", _) => {
                decals = true;
                1
            }
            ("--misdrawn", _) => {
                misdrawn = true;
                1
            }
            ("--chains", _) => {
                chains = true;
                1
            }
            ("--pops", _) => {
                pops = true;
                1
            }
            ("--probe", _) if depth_check::Probe::parse(&value).is_some() => {
                opts.probes.extend(depth_check::Probe::parse(&value));
                2
            }
            ("--rule", _) if rule.is_some() => {
                opts.rule = rule;
                2
            }
            ("--against", _) if rule.is_some() => {
                opts.against = rule;
                2
            }
            ("--moving", _) => {
                opts.still = false;
                1
            }
            ("--range", &[a, b]) => {
                opts.range = (a as u64, b as u64);
                2
            }
            ("--rect", &[x0, y0, x1, y1]) => {
                opts.rect = Some([x0, y0, x1, y1]);
                2
            }
            ("--shots", frames) if !frames.is_empty() => {
                opts.shots = frames.iter().map(|&f| f as u64).collect();
                2
            }
            ("--threshold", &[n]) if n < 256 => {
                opts.threshold = n as u8;
                2
            }
            ("--hold", &[n]) if n > 0 => {
                opts.hold = n;
                2
            }
            ("--top", &[n]) => {
                opts.top = n;
                2
            }
            (f, _) if f.starts_with("--") => {
                eprintln!("error: flicker-check: bad option or value: {f} {value}");
                return ExitCode::FAILURE;
            }
            _ => {
                i += 1;
                continue;
            }
        };
        args.drain(i..i + used);
    }
    let Some(root) = args.get(1).map(PathBuf::from) else {
        eprintln!("error: flicker-check needs a --capture-seq directory");
        return ExitCode::FAILURE;
    };
    let out = args.get(2).map(PathBuf::from).unwrap_or_else(|| root.join("flicker"));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let done = if decals {
        flicker_check::decals(&root, roms.game.id, &opts)
    } else if let Some(other) = opts.against {
        flicker_check::against(&root, windows, &out, other, &opts)
    } else if misdrawn {
        flicker_check::misdrawn_all(&root, windows, roms.game.id, &opts)
    } else if chains {
        flicker_check::chains(&root, roms.game.id, &opts)
    } else if pops {
        flicker_check::pops(&root, windows, &opts)
    } else {
        flicker_check::run(&root, windows, &out, &opts)
    };
    if let Err(e) = done {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_lighting_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let mut args = o.args.clone();
    let mut probes = Vec::new();
    while let Some(i) = args.iter().position(|a| a == "--probe") {
        let Some(p) = args.get(i + 1).and_then(|v| depth_check::Probe::parse(v)) else {
            eprintln!("error: --probe wants X,Y@FRAME (output pixel, captured frame)");
            return ExitCode::FAILURE;
        };
        probes.push(p);
        args.drain(i..i + 2);
    }
    let bench = match args.iter().position(|a| a == "--bench") {
        Some(i) => {
            let n = args.get(i + 1).and_then(|v| v.parse::<usize>().ok());
            args.drain(i..i + 1 + n.is_some() as usize);
            Some(n.unwrap_or(8))
        }
        None => None,
    };
    let every = match args.iter().position(|a| a == "--every") {
        Some(i) => match args.get(i + 1).and_then(|v| v.parse::<usize>().ok()).filter(|&n| n > 0) {
            Some(n) => {
                args.drain(i..i + 2);
                n
            }
            None => {
                eprintln!("error: --every wants a number of frames");
                return ExitCode::FAILURE;
            }
        },
        None => 1,
    };
    let side = match args.iter().position(|a| a == "--no-side") {
        Some(i) => {
            args.remove(i);
            false
        }
        None => true,
    };
    let spec = match args.iter().position(|a| a == "--spec-stats") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let default = PathBuf::from("out").join(roms.game.id).join("capture");
    let root = args.get(1).map(PathBuf::from).unwrap_or(default);
    let out =
        args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("out/scratch/lighting").join(roms.game.id));
    let crease = SHADING.get().map_or(model2::light::CREASE_AUTO, |s| s.1);
    // `--shading pixel` checks the per-pixel level; anything else vertex.
    let level = match SHADING.get() {
        Some((model2::light::Shading::Pixel, _)) => model2::light::Shading::Pixel,
        _ => model2::light::Shading::Vertex,
    };
    let opts = model2::light::Options::new(level, crease, &roms.game.shading, roms.game.hud_windows)
        .with_fine(SHADING_FINE.get().copied().unwrap_or(false))
        .with_balance(SHADING_BALANCE.get().copied().unwrap_or(true));
    let windows = (roms.game.hud_windows, roms.game.hud_element_windows);
    let result = if spec {
        spec_stats::run(&root, windows, VIEW.get().copied(), opts, &out, every)
    } else {
        lighting_check::run(&root, windows, VIEW.get().copied(), opts, &out, &probes, bench, every, side)
    };
    match result {
        Ok(true) => {}
        Ok(false) => return ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn cmd_lockstep(o: &Opts, roms: &RomSet) -> ExitCode {
    let img = Image { base: 0, bytes: &roms.program };
    let input = &o.input;
    let args = &o.args;
    let steps = args.get(1).and_then(|s| parse_num(s)).map(u64::from).unwrap_or(50_000_000);
    let mut native = model2::Machine::new(roms);
    jit_if_asked(&mut native);
    let mut reference = model2::Machine::new(roms);
    reference.disable_native();
    reference.disable_native_sharc();
    reference.bus.run_copro_every_retire();
    if !native.is_native() {
        eprintln!("error: this build has no recompiled i960 code for {} (try --jit)", roms.game.id);
        return ExitCode::FAILURE;
    }
    // The copro too (2B's and 2C's), after every comparison of the i960, and
    // 2B's geometrizer (inline, so its frame has run) every frame. The
    // reference runs its copro on every retire, so the copro running behind
    // (docs/jit.md) is under test as well.
    native.bus.geo.set_threaded(false);
    reference.bus.geo.set_threaded(false);
    // --input: the same inputs into both, at each new frame.
    let script = match model2::input::InputScript::parse(input.as_deref().unwrap_or(""), &roms.game.controls) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: --input: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (mut sharcs_reported, mut checked_frame) = (false, 0);
    while native.cpu.icount < steps {
        let ip = native.cpu.ip;
        let before = native.cpu.r;
        let frame = native.frames;
        // Three ways of running, a frame each in turn: block by block (a
        // difference is pinned to its block), as many blocks as run on from
        // one another, and the whole frame as the player runs it, with the
        // idle loops skipped and the copro as far behind as it gets.
        let (a, how) = match frame % 3 {
            0 => (native.run_block(), "block"),
            1 => (native.run_chain(), "blocks run on"),
            _ => (native.run_slice(u64::MAX), "frame"),
        };
        if native.frames != frame {
            script.apply(native.frames, &mut native.bus);
        }
        let mut b = Ok(());
        while b.is_ok() && reference.cpu.icount < native.cpu.icount {
            let frame = reference.frames;
            b = reference.step();
            if reference.frames != frame {
                script.apply(reference.frames, &mut reference.bus);
            }
        }
        let (n, r) = (&native.cpu, &reference.cpu);
        if a.is_err()
            || b.is_err()
            || n.r != r.r
            || n.ip != r.ip
            || n.ac != r.ac
            || n.pc != r.pc
            || n.locals != r.locals
            || native.clocks() != reference.clocks()
        {
            println!("diverged after {} instructions, in the {how} from {ip:#x}:", r.icount);
            if how == "block" {
                let mut pc = ip;
                for _ in 0..a.as_ref().map_or(1, |&n| n) {
                    let i = img.decode(pc);
                    println!("  {pc:08x}  {i}");
                    pc = i.next();
                }
            }
            println!("  results: recompiled {a:?}, interpreter {b:?}");
            println!("  ip {:#x} / {:#x}  ac {:#x} / {:#x}  pc {:#x} / {:#x}", n.ip, r.ip, n.ac, r.ac, n.pc, r.pc);
            if native.clocks() != reference.clocks() {
                let ((t, tags, busy), (u, want, done)) = (native.clocks(), reference.clocks());
                println!("  clocks {t} / {u}  tgp done {busy:?} / {done:?}  cached lines equal: {}", tags == want);
            }
            if n.locals != r.locals {
                println!("  cached frames: recompiled {:x?}", n.locals.sets());
                println!("               interpreter {:x?}", r.locals.sets());
            }
            for (i, ((&was, &got), &want)) in before.iter().zip(&n.r).zip(&r.r).enumerate() {
                if got != want || was != want {
                    let name = i960::reg_name(i as u8);
                    println!("  {name:>4}: before {was:#010x}  recompiled {got:#010x}  interpreter {want:#010x}");
                }
            }
            return ExitCode::FAILURE;
        }
        if let Err(e) = copro_lockstep(&native, &reference, native.frames != frame)
            .and_then(|()| sharc_lockstep(&native, &reference, &mut sharcs_reported, &mut checked_frame))
        {
            println!(
                "diverged after {} i960 instructions (frame {}, {how} from {ip:#x}): {e}",
                r.icount, native.frames
            );
            return ExitCode::FAILURE;
        }
    }
    println!("{} instructions identical", native.cpu.icount);
    jit_report(&native);
    ExitCode::SUCCESS
}

fn cmd_geo_trace_words(o: &Opts, roms: &RomSet) -> ExitCode {
    let args = &o.args;
    let dir = PathBuf::from("out").join(roms.game.id);
    let bin = std::fs::read(dir.join("geo.bin")).unwrap_or_default();
    let prog: Vec<u64> = bin.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
    let words: Vec<u32> = args[1..].iter().filter_map(|s| u32::from_str_radix(s, 16).ok()).collect();
    geo_trace_words(&prog, &words);
    ExitCode::SUCCESS
}

fn cmd_geo_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let steps = args.get(1).and_then(|s| parse_num(s)).map(u64::from).unwrap_or(750_000_000);
    let from = args.get(2).and_then(|s| parse_num(s)).map_or(0, u64::from);
    let script = match model2::input::InputScript::parse(input.as_deref().unwrap_or(""), &roms.game.controls) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: --input: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut m = model2::Machine::new(roms);
    if interp {
        m.disable_native();
    }
    m.bus.geo.set_threaded(!single_thread);
    m.bus.geo.set_mode(model2::geo::GeoMode::Check);
    m.bus.geo.set_light(LIGHT.get().is_some());
    if let Err(e) = geo_check::run(&mut m, roms, steps, from, &script, LOAD_STATE.get()) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_geo_fuzz(o: &Opts, roms: &RomSet) -> ExitCode {
    let args = &o.args;
    let frames = args.get(1).and_then(|s| parse_num(s)).map_or(200, u64::from);
    let seed = args.get(2).and_then(|s| parse_num(s)).map_or(1, u64::from);
    if let Err(e) = geo_check::fuzz(roms, frames, seed) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_run_ahead_check(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let steps = args.get(1).and_then(|s| parse_num(s)).map_or(450_000_000, u64::from);
    let frames = args.get(2).and_then(|s| parse_num(s)).unwrap_or(1);
    let every = args.get(3).and_then(|s| parse_num(s)).map_or(50, u64::from).max(1);
    match run_ahead::check(roms, steps, frames, every, input.as_deref().unwrap_or(""), interp, single_thread) {
        Ok(true) => {}
        Ok(false) => return ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn cmd_camera_scan(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let args = &o.args;
    let (Some(at), Some(gap)) = (args.get(1).and_then(|s| parse_num(s)), args.get(2).and_then(|s| parse_num(s))) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if let Err(e) = camera_scan::scan(roms, at as u64, gap as u64, input.as_deref().unwrap_or(""), interp) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_run_ahead_profile(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let warmup = args.get(1).and_then(|s| parse_num(s)).map_or(1500, u64::from);
    let frames = args.get(2).and_then(|s| parse_num(s)).map_or(1500, u64::from);
    let ahead = args.get(3).and_then(|s| parse_num(s)).unwrap_or(1);
    if let Err(e) =
        run_ahead::profile(roms, warmup, frames, ahead, input.as_deref().unwrap_or(""), interp, single_thread)
    {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_frame_cost(o: &Opts, roms: &RomSet) -> ExitCode {
    match gpu::cost::options(&o.args, o.input.as_deref().unwrap_or(""), VIEW.get().copied(), roms).and_then(
        |(script, opts)| {
            let mut m = machine(roms);
            if o.interp {
                m.disable_native();
            }
            m.bus.geo.set_threaded(!o.single_thread);
            if let Some(path) = LOAD_STATE.get() {
                let d = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
                model2::load_session(&mut m, None, &d)?;
            }
            gpu::cost::run(roms, &mut m, &script, &opts)
        },
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_latency(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let (Some(at), Some(change)) = (args.get(1).and_then(|s| parse_num(s)), args.get(2)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let frames = args.get(3).and_then(|s| parse_num(s)).map_or(12, u64::from);
    if let Err(e) = latency(roms, at as u64, change, frames, input.as_deref().unwrap_or(""), interp, single_thread) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_run(o: &Opts, roms: &RomSet) -> ExitCode {
    let input = &o.input;
    let geo_frame = o.geo_frame.clone();
    let interp = o.interp;
    let single_thread = o.single_thread;
    let args = &o.args;
    let steps = args.get(1).and_then(|s| parse_num(s)).map(u64::from).unwrap_or(50_000_000);
    let snap = args.get(2).and_then(|s| parse_num(s)).map(u64::from).unwrap_or(0);
    let script = match model2::input::InputScript::parse(input.as_deref().unwrap_or(""), &roms.game.controls) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: --input: {e}");
            return ExitCode::FAILURE;
        }
    };
    let geo_frame = geo_frame.and_then(|s| parse_num(&s)).map(u64::from);
    run(roms, steps, snap, &script, geo_frame, interp, single_thread);
    ExitCode::SUCCESS
}

fn cmd_sound_disasm(o: &Opts, roms: &RomSet) -> ExitCode {
    let args = &o.args;
    let Some(mut pc) = args.get(1).and_then(|s| parse_num(s)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let count = args.get(2).and_then(|s| parse_num(s)).unwrap_or(32);
    let rom = roms.sound_program();
    // The original Model 2's sound 68000 runs its program from 0.
    let base = if roms.game.board == romset::Board::Model2 { 0 } else { 0x60_0000 };
    let fetch = |a: u32| {
        let o = a.wrapping_sub(base) as usize;
        rom.get(o..o + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
    };
    for _ in 0..count {
        let (text, len) = m68k::disasm(pc, fetch);
        let words: Vec<String> = (0..len / 2).map(|i| format!("{:04x}", fetch(pc + 2 * i))).collect();
        println!("{pc:06x}  {:<20}  {text}", words.join(" "));
        pc += len;
    }
    ExitCode::SUCCESS
}

fn cmd_sound_render(o: &Opts, roms: &RomSet) -> ExitCode {
    let args = &o.args;
    let dir = PathBuf::from("out").join(roms.game.id);
    let tx_path = dir.join("sound-tx.txt");
    let tx = match std::fs::read_to_string(&tx_path) {
        Ok(t) => sound_render::parse_tx(&t),
        Err(e) => {
            eprintln!("error: {}: {e} (run `make run` first)", tx_path.display());
            return ExitCode::FAILURE;
        }
    };
    let wav = args.get(1).map(PathBuf::from).unwrap_or_else(|| dir.join("sound.wav"));
    let seconds = args.get(2).and_then(|s| s.parse::<f64>().ok());
    println!("host bytes    {} from {}", tx.len(), tx_path.display());
    if let Err(e) = sound_render::render(roms, &tx, seconds, &wav) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_music_render_mpeg_dump(o: &Opts, roms: &RomSet) -> ExitCode {
    let soundtrack = &o.soundtrack;
    let args = &o.args;
    let cmd = &o.args[0];
    let dir = PathBuf::from("out").join(roms.game.id);
    let r = if cmd == "music-render" {
        let wav = args.get(1).map(PathBuf::from).unwrap_or_else(|| dir.join("music.wav"));
        let secs = args.get(2).and_then(|s| s.parse().ok());
        music::music_render(roms, &dir.join("sound-tx.txt"), &wav, secs, soundtrack.as_deref().map(Path::new))
    } else {
        let Some(addr) = args.get(1).and_then(|s| parse_num(s)) else {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        };
        let secs = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
        music::mpeg_dump(roms, addr, secs, &dir)
    };
    if let Err(e) = r {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The supported games whose chips are all in `rom_dir/<set>/` with the
/// right sizes: what the browser build can serve, one file per chip.
fn web_index(rom_dir: &Path) -> Vec<&'static romset::Game> {
    // The titles, and the variants whose chips sit unpacked in a folder (the
    // browser fetches one file per chip).
    let variants = romset::variants::all().iter().filter_map(romset::variants::resolve);
    games::ALL
        .iter()
        .copied()
        .chain(variants.filter(|g| {
            romset::variants::get(g.id).is_some_and(|v| v.plays) && romset::rom_folder(g, rom_dir).is_some()
        }))
        .filter(|g| {
            if romset::rom_folder(g, rom_dir).is_some() {
                return true;
            }
            let missing: Vec<_> = g
                .files
                .iter()
                .filter(|f| {
                    std::fs::metadata(rom_dir.join(g.id).join(f.name)).map_or(true, |m| m.len() != f.size as u64)
                })
                .map(|f| f.name)
                .collect();
            if missing.len() < g.files.len() {
                eprintln!("{}: left out, {}/{}/ lacks {}", g.id, rom_dir.display(), g.id, missing.join(", "));
            }
            false
        })
        .collect()
}

/// `s` as a JSON string.
fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// The browser build's game list (`web-index DIR`): for each game its
/// title, year, board, page, poster (`DIR/posters/<set>.webp`, else its
/// parent set's, else `posters/placeholder.webp`, if there), bezel
/// (`DIR/bezels/<set>.webp`, else its parent set's, else null), screenshot
/// (if `DIR/model2/<set>/shot.png` exists) and controls summary.
fn games_json(games: &[&romset::Game], dir: &Path) -> String {
    let mut out = String::from("{\"games\": [");
    for (i, g) in games.iter().enumerate() {
        let page = format!("model2/{}/", g.id);
        let shot = format!("{page}shot.png");
        let shot = if dir.join(&shot).is_file() { json_str(&shot) } else { "null".into() };
        // A clone shows its parent's poster (the same game).
        let poster = std::iter::once(g.id)
            .chain(g.parent)
            .map(|set| format!("posters/{set}.webp"))
            .chain(["posters/placeholder.webp".into()])
            .find(|p| dir.join(p).is_file())
            .map_or("null".into(), |p| json_str(&p));
        let bezel = std::iter::once(g.id)
            .chain(g.parent)
            .map(|set| format!("bezels/{set}.webp"))
            .find(|p| dir.join(p).is_file())
            .map_or("null".into(), |p| json_str(&p));
        let controls: Vec<String> = g
            .controls
            .summary()
            .iter()
            .map(|(keys, label)| {
                let keys: Vec<String> = keys.iter().map(|k| json_str(k)).collect();
                format!("{{\"keys\": [{}], \"label\": {}}}", keys.join(", "), json_str(label))
            })
            .collect();
        let _ = write!(
            out,
            "{}\n  {{\"id\": {}, \"title\": {}, \"year\": {}, \"board\": {}, \"page\": {}, \"poster\": {}, \"bezel\": {}, \"shot\": {}, \"controls\": [{}]}}",
            if i > 0 { "," } else { "" },
            json_str(g.id),
            json_str(g.title),
            g.year,
            json_str(g.board.name()),
            json_str(&page),
            poster,
            bezel,
            shot,
            controls.join(", ")
        );
    }
    out + "\n]}\n"
}

/// Output view for snapshots (`--height`, `--aspect`, `--hud`); native when unset.
static VIEW: std::sync::OnceLock<model2::video::View> = std::sync::OnceLock::new();
/// The rows of the last frame `run` ran that pan past scroll zero
/// and the HUD's sliding lines (`video::PanTracker`), for its snapshots.
static PAN: std::sync::LazyLock<std::sync::Mutex<(model2::video::Pan, model2::video::Slides)>> =
    std::sync::LazyLock::new(Default::default);
/// `--aa`: samples a pixel for snapshots (supersampled) and gpu-check.
static AA: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// `--table-black off`: snapshots draw the 3D colours with the floor of the
/// game's tables (default on: it comes off, `video::solid_floor`).
static TABLE_BLACK_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--trigger-flash off`: snapshots leave a light-gun game's flash out
/// (`Model2Bus::shown_tiles`).
static TRIGGER_FLASH_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--tex-filter`: filtering of texture pack images.
static TEX_FILTER: std::sync::OnceLock<model2::enhance::TexFilter> = std::sync::OnceLock::new();

fn tex_filter() -> model2::enhance::TexFilter {
    TEX_FILTER.get().copied().unwrap_or_default()
}

/// `--materials`: the texture pack's material maps on the GPU.
static MATERIALS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// `--materials-relief`: how material maps change brightness (default:
/// relief at strength 2).
static MATERIALS_RELIEF: std::sync::OnceLock<model2::raster::Relief> = std::sync::OnceLock::new();

/// `--depth`: the depth buffer for snapshots and gpu-check.
static DEPTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// `--shading`, `--crease`: smooth shading for snapshots and the GPU
/// tools (shading, crease in degrees or `light::CREASE_AUTO`).
static SHADING: std::sync::OnceLock<(model2::light::Shading, u8)> = std::sync::OnceLock::new();
/// `--shading-fine`: finer levels for `--shading`.
static SHADING_FINE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// `--shading-balance`: the brightness balance for `--shading`.
static SHADING_BALANCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// `--game`, for snapshots' shading rules.
static GAME_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
/// `--light` (or a capture): record smooth shading's side channel.
static LIGHT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Smooth shading's options for `game` from `--shading` and `--crease`
/// (None: off).
fn light_options(game: &romset::Game) -> Option<model2::light::Options> {
    light_options_lamps(game, false)
}

/// [`light_options`], also handing over lamps for material maps when
/// `lamps` (`--materials` with a pack that has maps: the software
/// renderer draws them), then Some whatever the shading.
fn light_options_lamps(game: &romset::Game, lamps: bool) -> Option<model2::light::Options> {
    let (shading, crease) =
        SHADING.get().copied().unwrap_or((model2::light::Shading::Flat, model2::light::CREASE_AUTO));
    let o = model2::light::Options::new(shading, crease, &game.shading, game.hud_windows)
        .with_fine(SHADING_FINE.get().copied().unwrap_or(false))
        .with_balance(SHADING_BALANCE.get().copied().unwrap_or(true))
        .with_lamps(lamps)
        .with_relief(MATERIALS_RELIEF.get().copied().unwrap_or_default());
    (SHADING.get().is_some() && o.on() || o.lamps).then_some(o)
}

/// `--materials` given: material maps drawn by the software renderer
/// (snapshots, pack-check) where the exact lighting layer is.
fn materials_on() -> bool {
    MATERIALS.get().copied().unwrap_or(false)
}

/// The GPU's quality for drawing polygons built with `light`: shading on
/// (whatever `Poly::lit` holds is drawn) or off; and `--materials`.
fn gpu_light(light: Option<&model2::light::Options>) -> gpu::Quality {
    let materials = MATERIALS.get().copied().unwrap_or(false);
    let q = match light {
        Some(o) => gpu::Quality {
            shading: o.shading,
            crease: o.crease,
            shading_fine: o.fine,
            shading_balance: o.balance,
            ..Default::default()
        },
        None => gpu::Quality::default(),
    };
    gpu::Quality { materials, materials_relief: MATERIALS_RELIEF.get().copied().unwrap_or_default(), ..q }
}

/// `--temporal`, `--stipple`: temporal anti-aliasing on the GPU.
static TEMPORAL: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
/// `--look`, `--look-set`: the look `look-render` draws with.
static LOOK: std::sync::OnceLock<model2::look::Look> = std::sync::OnceLock::new();
static BLOOM: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
static STIPPLE: std::sync::OnceLock<gpu::Stipple> = std::sync::OnceLock::new();

/// Linear supersampling factor for `samples` a pixel: the smallest k
/// with k * k >= samples (1 for off).
fn supersample_factor(samples: u32) -> usize {
    (1..).find(|k| k * k >= samples.max(1)).unwrap_or(1) as usize
}
/// `--geo`: how the 2B geometrizer runs.
static GEO_MODE: std::sync::OnceLock<model2::geo::GeoMode> = std::sync::OnceLock::new();
/// `--jit`: run the i960 on the JIT, so configured.
static JIT: std::sync::OnceLock<model2::jit::Config> = std::sync::OnceLock::new();

/// `--jit-cache DIR`: the hot-block list's file and the list.
static JIT_LIST: std::sync::OnceLock<(PathBuf, std::sync::Arc<model2::jit::HotList>)> = std::sync::OnceLock::new();

/// Write the hot-block list back if `--jit-cache` gave one and it grew.
fn jit_list_save() {
    let Some((path, list)) = JIT_LIST.get() else { return };
    let counts: Vec<String> = list.counts().iter().map(|(c, n)| format!("{} {n}", c.name())).collect();
    match list.save(path) {
        Ok(true) => println!("jit list      {} starts ({}) -> {}", list.len(), counts.join(", "), path.display()),
        Ok(false) => {
            println!("jit list      {} starts ({}), unchanged: {}", list.len(), counts.join(", "), path.display())
        }
        Err(e) => eprintln!("warning: {}: {e}", path.display()),
    }
}

/// Turn the JIT on in `m` if the command line asked for it.
fn jit_if_asked(m: &mut model2::Machine) {
    if let Some(&c) = JIT.get() {
        if let Err(e) = m.enable_jit_with(c, JIT_LIST.get().map(|l| l.1.clone())) {
            eprintln!("warning: --jit: {e}; the i960 runs on the interpreter");
        }
    }
}

/// The JIT's report lines, if it ran.
fn jit_report(m: &model2::Machine) {
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
    for (chip, s, checked) in m.copro_jit_stats() {
        if s.blocks == 0 && s.runs == 0 && s.interpreted == 0 {
            continue;
        }
        println!(
            "jit copro     {chip}: {} blocks, {} words ({} left to the interpreter), {} KB of code, translated in {:.1} ms \
             (slowest block {:.2} ms); {} blocks run{}, {} words interpreted outside blocks; {} translations thrown away{}",
            s.blocks,
            s.words,
            s.fallbacks,
            s.code_bytes / 1024,
            ms(s.time),
            ms(s.slowest),
            s.runs,
            if s.block_words > 0 {
                format!(
                    " ({} words, {:.1}% of them on the interpreter's step)",
                    s.block_words,
                    s.helper_words as f64 * 100.0 / s.block_words as f64
                )
            } else {
                String::new()
            },
            s.interpreted,
            s.discarded,
            if checked > 0 { format!("; lockstep: {checked} runs compared, identical") } else { String::new() }
        );
    }
    let Some(s) = m.jit_stats() else { return };
    println!(
        "jit           {} blocks, {} instructions ({} left to the interpreter), {} KB of code, translated in {:.1} ms \
         ({:.1} us a block, slowest {:.2} ms; {:.1} ms compiling, {:.1} ms linking); {} blocks run, {} instructions interpreted outside blocks; \
         {} blocks from RAM, {} rechecked, {} dropped as overwritten, {} translations thrown away; {} translation workers{}",
        s.blocks,
        s.insns,
        s.fallbacks,
        s.code_bytes / 1024,
        ms(s.time),
        ms(s.time) * 1e3 / s.blocks.max(1) as f64,
        ms(s.slowest),
        ms(s.compile),
        ms(s.link),
        s.runs,
        s.interpreted,
        s.ram_blocks,
        s.rechecked,
        s.dropped,
        s.discarded,
        model2::jit::workers(),
        if m.jit_config().is_some_and(|c| !c.background) { " (not used: --jit-sync)" } else { "" }
    );
    let kinds: Vec<String> = m.jit_fallbacks().iter().take(10).map(|(k, n)| format!("{k} {n}")).collect();
    if !kinds.is_empty() {
        println!("jit fallbacks {}", kinds.join(", "));
    }
}
/// The `frame times` line of a run: the distribution of host milliseconds
/// per emulated frame (from one frame's end to the next's, everything the
/// run does in between), and the frames that would miss a 60 Hz display.
fn frame_times_report(ms: &[f64]) -> String {
    if ms.is_empty() {
        return "frame times   no frames".into();
    }
    let mut v = ms.to_vec();
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    let (worst, frame) = ms.iter().enumerate().fold((0.0, 0), |w, (i, &t)| if t > w.0 { (t, i) } else { w });
    let over = |limit: f64| ms.iter().filter(|&&t| t > limit).count();
    format!(
        "frame times   {} frames, ms: median {:.2}, p90 {:.2}, p99 {:.2}, p99.9 {:.2}, worst {worst:.1} (frame {}); \
         over 8 ms {}, over 16.7 ms {}, over 33 ms {}",
        ms.len(),
        at(0.5),
        at(0.9),
        at(0.99),
        at(0.999),
        frame + 1,
        over(8.0),
        over(1e3 / 60.0),
        over(33.3)
    )
}

/// `--tgp2a hle`: Model 2A's TGP answered by the function model.
/// `--no-diagnostics`: leave out the register access log and the TGP call
/// statistics (faster; `run`'s report then lists none).
static NO_DIAGNOSTICS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TGP2A_HLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// `--smooth`: the in-betweens to draw at each snapshot.
static SMOOTH: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
/// Smooth motion's in-betweens drawn in a run: how many, host time in all
/// and the slowest (seconds).
static SMOOTH_TIME: std::sync::Mutex<(u64, f64, f64)> = std::sync::Mutex::new((0, 0.0, 0.0));

/// A machine for `roms` with the command line's geometrizer mode.
fn machine(roms: &RomSet) -> model2::Machine {
    let mut m = model2::Machine::new(roms);
    m.bus.hide_trigger_flash = TRIGGER_FLASH_OFF.load(std::sync::atomic::Ordering::Relaxed);
    m.bus.geo.set_mode(GEO_MODE.get().copied().unwrap_or_default());
    m.bus.set_diagnostics(!NO_DIAGNOSTICS.load(std::sync::atomic::Ordering::Relaxed));
    // Coverage is `run`'s report and trace files: with diagnostics off, not kept.
    m.coverage.enable(!NO_DIAGNOSTICS.load(std::sync::atomic::Ordering::Relaxed));
    if let Some(t) = m.bus.tgp2a.as_deref_mut() {
        t.use_hle = TGP2A_HLE.get().copied().unwrap_or(false);
    }
    m.bus.geo.set_smooth(SMOOTH.get().is_some() || CAPTURE_SEQ.get().is_some());
    // Material maps need the side channel (the exact lighting layer).
    m.bus.geo.set_light(LIGHT.get().is_some() || materials_on() || CATALOGUE.get().is_some());
    // For the frame before each snapshot (`snapshot`).
    m.bus.geo.set_keep_last(SMOOTH.get().is_some());
    jit_if_asked(&mut m);
    m
}

/// The last frame's in-between at `t`, timed (None: the frame's own
/// stream is what shows then).
fn in_between(m: &mut model2::Machine, t: f32) -> Option<model2::smooth::Drawing> {
    m.bus.geo.sync();
    let frame = m.bus.geo.engine().smooth_frame()?;
    let start = std::time::Instant::now();
    let stream = frame.render(t);
    if stream.is_some() {
        let secs = start.elapsed().as_secs_f64();
        let mut st = SMOOTH_TIME.lock().unwrap();
        *st = (st.0 + 1, st.1 + secs, st.2.max(secs));
    }
    stream
}
/// `--save-state`: where, and at which frame.
static SAVE_STATE: std::sync::OnceLock<(PathBuf, u64)> = std::sync::OnceLock::new();
/// `--load-state`: the state to start from.
static LOAD_STATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Where `--audio` records the live sound.
static AUDIO: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// `--pack-log FILE` with `--texture-pack DIR`: the log, the pack, which
/// fixes are on and whether to keep the arcade's pace.
static PACK_LOG: std::sync::OnceLock<(PathBuf, PathBuf, model2::packlog::Fixes, bool)> = std::sync::OnceLock::new();
/// `--catalogue DIR [--catalogue-every N] [--catalogue-label TEXT]`: observe
/// the run into the catalogue in DIR (docs/uplift-studio.md, "Catalogue").
static CATALOGUE: std::sync::OnceLock<(PathBuf, u64, String)> = std::sync::OnceLock::new();
/// `--sky-log FROM`: from frame FROM of `run`, whether the game's sky
/// panorama (`model2::sky`) is found in the map each frame, and whether
/// the columns the game streams are the ROM's where the scroll says.
static SKY_LOG: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// What `--sky-log` counts over a run.
#[derive(Default)]
struct SkyLog {
    frames: u64,
    located: u64,
    shifted: u64,
    panoramas: std::collections::BTreeMap<usize, u64>,
    anchor: Option<(usize, i64, usize)>,
    agree: (u64, u64),
    agree_frames: u64,
    agree_full: u64,
    jumps: u64,
}

impl SkyLog {
    fn frame(&mut self, m: &model2::Machine) {
        let Some(sky) = m.sky_now() else { return };
        let tiles = m.bus.tile_ram();
        let (map, h) = model2::video::sky_scroll(tiles);
        self.frames += 1;
        let probe = (map == sky.map()).then(|| sky.probe(tiles, h)).flatten();
        let Some(p) = probe else {
            self.anchor = None;
            return;
        };
        self.located += 1;
        *self.panoramas.entry(p.panorama).or_default() += 1;
        // Carry the first found position on by the scroll's own changes (the
        // scroll register wraps at 512): what the ROM then puts in the 62
        // columns of the view against the columns the game has streamed.
        if let Some((pano, a, last_h)) = self.anchor.filter(|a| a.0 == p.panorama) {
            let dh = (h as i64 - last_h as i64 + 256).rem_euclid(512) - 256;
            let a = a - dh;
            let (ok, n) = sky.agree(tiles, pano, h, a);
            // Less than half the view where the carried position puts it: the
            // game moved the sky without scrolling (a camera cut). Count it,
            // and carry on from where the map now says it is.
            if ok * 2 < n {
                self.jumps += 1;
                self.anchor = p.position.map(|pos| (pano, pos, h));
                return;
            }
            self.agree.0 += ok as u64;
            self.agree.1 += n as u64;
            self.agree_frames += 1;
            self.agree_full += (ok == n) as u64;
            self.anchor = Some((pano, a, h));
        } else if let Some(pos) = p.position {
            self.shifted += 1;
            self.anchor = Some((p.panorama, pos, h));
            return;
        }
        self.shifted += p.shift.is_some() as u64;
    }

    fn report(&self, m: &model2::Machine) {
        let n = m.sky().map_or(0, |s| s.panoramas());
        println!(
            "sky           {n} panoramas; frames from {}: {} checked, panorama found in {}, view agrees on a shift in {}; found per panorama {:?}",
            SKY_LOG.get().copied().unwrap_or(0),
            self.frames,
            self.located,
            self.shifted,
            self.panoramas
        );
        println!(
            "sky           carried forward from the first found position: {} of {} view columns match the panorama ({} of {} frames in full); {} jumps (the sky moved with no scroll: re-anchored, not counted)",
            self.agree.0, self.agree.1, self.agree_full, self.agree_frames, self.jumps
        );
    }
}

/// `--glyph-counts up|down`: which way the run's counters count.
static GLYPH_COUNTS: std::sync::OnceLock<glyphs::Counts> = std::sync::OnceLock::new();
/// `--glyphs DIR`: watch the 2D layer's tile changes every frame and write
/// the tile-font mapping into DIR when the run ends.
static GLYPHS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Where `--capture` saves snapshot frames.
static CAPTURE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// `--capture-seq DIR` with `--seq FROM,COUNT`: where to save a sequence,
/// its first frame and how many.
static CAPTURE_SEQ: std::sync::OnceLock<(PathBuf, u64, u64)> = std::sync::OnceLock::new();

fn snapshot(m: &mut model2::Machine, path: &std::path::Path) {
    m.bus.geo.sync();
    if let Some(root) = CAPTURE.get() {
        let frame = model2::capture::Frame::grab(&mut m.bus);
        if let Err(e) = frame.save(root, &m.bus.texture_rom) {
            eprintln!("capture: {}: {e}", root.display());
        }
    }
    draw_png(m, None, path);
    let Some(ts) = SMOOTH.get() else { return };
    let Some(frame) = m.bus.geo.engine().smooth_frame() else {
        println!("smooth        {}: no in-betweens (the native geometrizer didn't run the frame)", path.display());
        return;
    };
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let p = &frame.plan;
    println!(
        "smooth        {}: {} transforms, {} matched, {} drawn at this frame's{}",
        path.display(),
        p.transforms().len(),
        p.matched,
        p.snapped,
        if p.cut { ", a cut: nothing blended" } else { "" }
    );
    for &t in ts {
        let stream = in_between(m, t);
        draw_png(m, stream.as_ref(), &path.with_file_name(format!("{stem}-t{:03.0}.png", t * 100.0)));
    }
    // The frame before as it was drawn, to compare with t = 0.
    let geo = &m.bus.geo;
    let prev = model2::smooth::Drawing { stream: geo.last_frame().0.to_vec(), z_low: geo.last_z_low().to_vec() };
    draw_png(m, Some(&prev), &path.with_file_name(format!("{stem}-prev.png")));
}

/// `--capture-seq`: add the machine's current frame and its motion data
/// to the sequence (started on first use).
fn capture_seq(
    m: &mut model2::Machine,
    seq: &mut Option<model2::capture::SeqWriter>,
    root: &Path,
    game: &str,
) -> std::io::Result<()> {
    let frame = model2::capture::Frame::grab(&mut m.bus);
    if seq.is_none() {
        *seq = Some(model2::capture::SeqWriter::new(root, game, &m.bus.texture_rom)?);
    }
    let smooth = m.bus.geo.engine().smooth_frame();
    seq.as_mut().unwrap().push(&frame, smooth.as_deref())
}

/// Draw the machine's current frame to a PNG at `path`, with `stream` for
/// its polygons if given, else the geometrizer's last frame's.
fn draw_png(m: &model2::Machine, stream: Option<&model2::smooth::Drawing>, path: &std::path::Path) {
    let (view, rgb) = render(m, stream, path);
    let png = png::encode_rgb(view.width, view.height, &rgb);
    let _ = std::fs::write(path, png);
}

/// The machine's current frame as `draw_png` draws it (`path` names it
/// for `REMODEL_PROBE`'s report): the view, and its RGB pixels.
fn render(
    m: &model2::Machine,
    stream: Option<&model2::smooth::Drawing>,
    path: &std::path::Path,
) -> (model2::video::View, Vec<u8>) {
    let (pan, slides) = *PAN.lock().unwrap();
    let out_view = VIEW.get().copied().unwrap_or_else(model2::video::View::native).with_sky(m.sky_now());
    let out_view = out_view.with_pan(pan).with_slides(slides);
    // Anti-aliasing: draw and compose larger, average down at the end.
    let k = supersample_factor(AA.get().copied().unwrap_or(1));
    let view = out_view.supersampled(k);
    let depth = DEPTH.get().copied().unwrap_or(false);
    let b = &m.bus;
    let tiles = b.shown_tiles();
    let geo = b.geo.engine();
    let (stream, z_low) = stream.map_or((&geo.stream, &geo.z_low), |d| (&d.stream, &d.z_low));
    let (xoff, yoff) = b.sync_offsets();
    let src = model2::raster::Sources {
        z_low,
        texture_rom: &b.texture_rom,
        texture_point_ram: &geo.texture_point_ram,
        render_ram: b.render_ram(),
        palette: b.palette_ram(),
        xoff,
        yoff,
    };
    let mut packs = texpack::PACKS.lock().unwrap();
    let lamps = materials_on() && packs.as_ref().is_some_and(model2::enhance::TexturePack::has_materials);
    let game = games::find(GAME_ID.get().map_or("topskatr", |s| s.as_str())).ok();
    let light = game.and_then(|g| light_options_lamps(g, lamps));
    // The side channel goes with the engine's own stream.
    let side = if std::ptr::eq(stream, &geo.stream) { geo.light_frame() } else { None };
    let mut polys = model2::raster::build_shaded_with(stream, &src, side.as_deref(), light.as_ref());
    // (An in-between's place for the HUD is the frame's own, as in the player.)
    let own = (!std::ptr::eq(stream, &geo.stream))
        .then(|| model2::raster::build(&geo.stream, &model2::raster::Sources { z_low: &geo.z_low, ..src }));
    let own = own.as_ref().unwrap_or(&polys);
    let view = model2::video::frame_view(&tiles, b.palette_ram(), own, &view);
    model2::video::HudLayout::new(&tiles, b.palette_ram(), &view).anchor(&mut polys, &view);
    let (mut rgb3d, covered) = match packs.as_mut() {
        Some(p) => {
            p.frame = m.frames;
            model2::raster::draw_enhanced_filtered(&mut polys, &src, &view, p, depth, tex_filter())
        }
        None => model2::raster::draw_view_depth(&mut polys, &src, &view, depth),
    };
    if lamps {
        let [drawn, changed] = packs.as_mut().map_or([0; 2], |p| p.take_material_counts());
        let textured = polys.iter().filter(|p| p.texture.is_some()).count();
        let lamped = polys.iter().filter(|p| p.lamp.is_some()).count();
        let framed = polys.iter().filter(|p| p.lamp.as_ref().is_some_and(|l| l.tangent.is_some())).count();
        // Lit to full luma whatever the normal (ambient alone 255 or more):
        // no map can change them.
        let saturated = polys.iter().filter(|p| p.lamp.as_ref().is_some_and(|l| l.light.lamp.ambient >= 255.0)).count();
        println!(
            "materials     {}: {} polygons, {textured} textured, {lamped} of them with a lamp ({framed} with a tangent frame, {saturated} saturated: ambient 255), {drawn} drawn with a material, {changed} pixels changed{}",
            path.display(),
            polys.len(),
            if side.is_none() { " (no side channel: nothing to light)" } else { "" }
        );
    }
    if let Some((x, y)) = std::env::var("REMODEL_PROBE").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
    }) {
        println!("probe {x},{y} in {}:", path.display());
        for line in model2::raster::probe(&polys, &src, x, y) {
            println!("  {line}");
        }
    }
    // The floor of the game's 3D colour tables, off the 3D layer (not on the
    // original board, which lifts the whole picture below).
    if b.black_level() <= 0.0 && !TABLE_BLACK_OFF.load(std::sync::atomic::Ordering::Relaxed) {
        let floor = model2::video::solid_floor(b.palette_ram()).unwrap_or([0.0; 3]);
        model2::video::lower_floor(&mut rgb3d, &covered, floor);
    }
    let layer3d = Some((&rgb3d[..], &covered[..]));
    // Tiles through the tile column where the frame is lifted below.
    let view = view.with_black_lift(b.black_level() > 0.0);
    let mut rgb = match packs.as_mut() {
        Some(p) => {
            let rgb = model2::video::compose_enhanced(&tiles, b.palette_ram(), layer3d, &view, p);
            p.finish_snapshot();
            rgb
        }
        None => model2::video::compose(&tiles, b.palette_ram(), layer3d, &view),
    };
    model2::video::lift_black(&mut rgb, b.black_level());
    (out_view, model2::video::downsample(&rgb, view.width, view.height, k))
}

/// `latency`: run to frame `at`, then on as two machines, one with
/// `change` held from there on, and report per frame where they differ.
/// Frame i is the i-th after the change took effect: the game reads its
/// inputs, then at the vblank that ends it the display list goes to the
/// geometrizer, whose polygons a player sees drawn next (native player;
/// the browser's geometry worker adds about a frame).
fn latency(
    roms: &RomSet,
    at: u64,
    change: &str,
    frames: u64,
    spec: &str,
    interp: bool,
    single_thread: bool,
) -> Result<(), String> {
    use model2::input::InputScript;
    let controls = &roms.game.controls;
    let base = InputScript::parse(spec, controls).map_err(|e| format!("--input: {e}"))?;
    let changed = InputScript::parse(&format!("{spec},{change}@{at}-{}", u32::MAX), controls)?;
    let channel = change.split_once('=').and_then(|(n, _)| controls.analog(n)).map(|a| a.channel as usize);
    let new = |roms| {
        let mut m = machine(roms);
        if interp {
            m.disable_native();
        }
        m.bus.geo.set_threaded(!single_thread);
        m
    };
    let mut a = new(roms);
    if let Ok(bytes) = std::fs::read(PathBuf::from("out").join(roms.game.id).join("eeprom.bin")) {
        a.bus.eeprom.load(&bytes);
    }
    if let Some(path) = LOAD_STATE.get() {
        let d = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        model2::load_session(&mut a, None, &d)?;
    }
    base.apply(a.frames, &mut a.bus);
    if a.frames > at {
        return Err(format!("the run starts at frame {}, after {at}", a.frames));
    }
    while a.frames < at {
        let f = a.frames;
        a.run_slice(u64::MAX).map_err(|s| format!("stopped: {s:?}"))?;
        if a.frames != f {
            base.apply(a.frames, &mut a.bus);
        }
    }
    let mut b = new(roms);
    b.load_state(&a.save_state())?;
    base.apply(at, &mut a.bus);
    changed.apply(at, &mut b.bus);
    println!("{} from frame {at}: {change}", roms.game.id);
    println!(
        "frame  read{}  RAM  list  polygons (words differing)  picture (pixels differing)",
        if channel.is_some() { " (at, value)" } else { "" }
    );
    let (mut first_ram, mut first_list, mut first_poly, mut first_picture) = (None, None, None, None);
    for i in 0..frames {
        let start = b.bus.now;
        a.run_slice(u64::MAX).map_err(|s| format!("stopped: {s:?}"))?;
        b.run_slice(u64::MAX).map_err(|s| format!("stopped: {s:?}"))?;
        a.bus.geo.sync();
        b.bus.geo.sync();
        let read = channel.map_or(String::new(), |c| {
            let (when, v) = b.bus.analog_reads[c];
            if when >= start {
                let into = (when - start) as f64 / (b.bus.now - start).max(1) as f64;
                format!("  {:3.0}% {v:#04x}", into * 100.0)
            } else {
                "  -         ".into()
            }
        });
        let ((ra, la), (rb, lb)) = (a.bus.ram_hashes(), b.bus.ram_hashes());
        let (sa, sb) = (&a.bus.geo.engine().stream, &b.bus.geo.engine().stream);
        let poly = sa.iter().zip(sb).filter(|(x, y)| x != y).count() + sa.len().abs_diff(sb.len());
        let mark = |d: bool, first: &mut Option<u64>| {
            if d && first.is_none() {
                *first = Some(i);
            }
            if d {
                "yes"
            } else {
                "-"
            }
        };
        // The whole picture as drawn (tiles and polygons), pixel by pixel.
        let (pa, pb) = (render(&a, None, Path::new("a")).1, render(&b, None, Path::new("b")).1);
        let pixels = pa.chunks(3).zip(pb.chunks(3)).filter(|(x, y)| x != y).count();
        let polygons = format!("{} ({poly})", mark(poly > 0, &mut first_poly));
        println!(
            "{i:5}{read}  {:>3}  {:>4}  {polygons:>17}  {:>7} ({pixels})",
            mark(ra != rb, &mut first_ram),
            mark(la != lb, &mut first_list),
            mark(pixels > 0, &mut first_picture)
        );
        let f = a.frames;
        base.apply(f, &mut a.bus);
        changed.apply(f, &mut b.bus);
    }
    let show = |f: Option<u64>| f.map_or("not within the run".into(), |f| format!("frame {f}"));
    println!(
        "first difference: RAM {}, display list {}, polygons {}, picture {}",
        show(first_ram),
        show(first_list),
        show(first_poly),
        show(first_picture)
    );
    if let Some(f) = first_poly {
        println!("drawn after {} frames from the input (native player; browser: about one more)", f + 1);
    }
    match first_picture {
        Some(f) => println!(
            "input lag     {f} frame{}: the picture first changes {}; run-ahead of up to {f} hides that many",
            if f == 1 { "" } else { "s" },
            if f == 0 {
                "in the first frame that can read it"
            } else {
                "that many frames after the first that can read it"
            }
        ),
        None => println!("input lag     not seen within {frames} frames"),
    }
    Ok(())
}

fn run(
    roms: &RomSet,
    steps: u64,
    snap: u64,
    script: &model2::input::InputScript,
    geo_frame: Option<u64>,
    interp: bool,
    single_thread: bool,
) {
    let mut m = machine(roms);
    if interp {
        m.disable_native();
    }
    m.bus.geo.set_threaded(!single_thread);
    println!(
        "i960          {}",
        if m.jit_on() {
            "JIT"
        } else if m.is_native() {
            "recompiled"
        } else {
            "interpreter"
        }
    );
    let dir = OUT_DIR.get().cloned().unwrap_or_else(|| default_run_dir(roms.game.id));
    let _ = std::fs::create_dir_all(&dir);
    let eeprom_path = dir.join("eeprom.bin");
    let fresh = FRESH_EEPROM.load(std::sync::atomic::Ordering::Relaxed);
    if fresh {
        println!("eeprom        fresh (--fresh-eeprom: none loaded or kept)");
    } else if let Ok(bytes) = std::fs::read(&eeprom_path) {
        m.bus.eeprom.load(&bytes);
        println!("eeprom        loaded {}", eeprom_path.display());
    }
    let frames_dir = dir.join("frames");
    let _ = std::fs::remove_dir_all(&frames_dir);
    let _ = std::fs::create_dir_all(&frames_dir);
    if let Some(a) = std::env::var("REMODEL_WATCH").ok().and_then(|v| parse_num(&v)) {
        m.bus.watch = Some(Box::new(model2::bus::Watch::word(a)));
    }
    // Experimental (docs/hw/link-board.md): REMODEL_LINK=idle fits an idle
    // link board whatever the game's manifest says and traces every access
    // to 0x1A00000-0x1A1FFFF into DIR/link-trace.txt. Off by default.
    if let Ok(spec) = std::env::var("REMODEL_LINK") {
        // REMODEL_LINK=latch: a board whose 0x1A14000 reads back what was written (skisuprg's check).
        let kind = if spec == "latch" { romset::LinkBoard::Latch } else { romset::LinkBoard::Idle };
        let mut link = model2::link::Link::new(kind);
        // REMODEL_LINK=fake,ID,TOTAL: also answers the start of the board.
        if let Some(rest) = spec.strip_prefix("fake,") {
            let n: Vec<u8> = rest.split(',').filter_map(|x| x.parse().ok()).collect();
            if let [id, total] = n[..] {
                let var = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                link = link
                    .with_fake(id, total)
                    .with_timing(var("REMODEL_LINK_DELAY") as usize, var("REMODEL_LINK_FREEZE"));
                link.drop_at = var("REMODEL_LINK_DROP");
            }
        }
        m.bus.link = Some(link);
        m.bus.link_trace = Some(Vec::new());
    }
    let mut live = AUDIO.get().map(|_| model2::audio::Live::new(roms));
    if let Some(path) = LOAD_STATE.get() {
        let loaded = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|d| model2::load_session(&mut m, live.as_mut(), &d));
        match loaded {
            // A state is saved as its frame starts, before that frame's
            // scripted inputs are applied: apply them now, as the
            // uninterrupted run did.
            Ok(()) => {
                script.apply(m.frames, &mut m.bus);
                println!("state         loaded {} (frame {})", path.display(), m.frames)
            }
            Err(e) => {
                eprintln!("error: {}: {e}", path.display());
                return;
            }
        }
    }
    let mut cat = match CATALOGUE.get() {
        Some((cdir, every, label)) => {
            let mut st = model2::catalogue::Settings::new(cdir.clone(), roms.game.id);
            st.every = *every;
            st.label = label.clone();
            st.block = true;
            st.windows = (roms.game.hud_windows.to_vec(), roms.game.hud_element_windows.to_vec());
            match model2::catalogue::Catalogue::start(st, &mut m.bus) {
                Ok(c) => {
                    println!("catalogue     observing into {} (session {})", cdir.display(), c.session);
                    Some(c)
                }
                Err(e) => {
                    eprintln!("error: --catalogue: {}: {e}", cdir.display());
                    return;
                }
            }
        }
        None => None,
    };
    let mut glyph_watch = GLYPHS.get().map(|_| glyphs::Watch::default());
    let (mut pcm, mut link, mut audio_secs) = (Vec::new(), Vec::new(), 0.0);
    let started = std::time::Instant::now();
    let mut stop = None;
    let mut last_frame = 0;
    let mut seq = None;
    let mut light = light_report::Acc::default();
    let mut pack_log = PACK_LOG.get().and_then(|(log, pack, fixes, pace)| {
        let view = VIEW.get().copied().unwrap_or_else(model2::video::View::native);
        match pack_log_run::Run::new(pack, log, *fixes, view, *pace, tex_filter()) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("error: --pack-log: {e}");
                None
            }
        }
    });
    // Host time of each emulated frame (`frame times`, a hitch shows as
    // one long frame).
    let (mut frame_times, mut frame_start) = (Vec::new(), std::time::Instant::now());
    let mut sky_log = SKY_LOG.get().map(|_| SkyLog::default());
    let mut pan = model2::video::PanTracker::default();
    while m.cpu.icount < steps {
        if let Err(s) = m.run_slice(steps - m.cpu.icount) {
            stop = Some(s);
            break;
        }
        if let Some(live) = &mut live {
            // `Live` consumes the link log; keep it for sound-tx.txt.
            link.extend_from_slice(&m.bus.uart_log);
            let t = std::time::Instant::now();
            live.run(&mut m.bus, &mut pcm);
            audio_secs += t.elapsed().as_secs_f64();
        }
        if m.frames != last_frame {
            let now = std::time::Instant::now();
            frame_times.push((now - frame_start).as_secs_f64() * 1e3);
            frame_start = now;
            if LIGHT.get().is_some() {
                light.frame(&mut m);
            }
            if let Some(c) = &mut cat {
                c.tick(&mut m.bus);
            }
            if let Some(g) = &mut glyph_watch {
                g.frame(m.frames, m.bus.tile_ram(), m.bus.palette_ram());
            }
            if let Some((path, frame)) = SAVE_STATE.get().filter(|s| s.1 == m.frames) {
                let data = model2::save_session(&mut m, live.as_ref());
                match std::fs::write(path, &data) {
                    Ok(()) => {
                        println!("state         saved {} at frame {frame} ({} KB)", path.display(), data.len() / 1024)
                    }
                    Err(e) => eprintln!("error: {}: {e}", path.display()),
                }
            }
            if let (Some(l), Some(&from)) = (sky_log.as_mut(), SKY_LOG.get()) {
                if m.frames >= from {
                    l.frame(&m);
                }
            }
            script.apply(m.frames, &mut m.bus);
            if let Some(view) = VIEW.get().filter(|v| v.is_wide()) {
                let (tiles, palette) = (m.bus.shown_tiles(), m.bus.palette_ram());
                *PAN.lock().unwrap() = (pan.update(m.frames, &tiles), pan.slides(m.frames, &tiles, palette, view));
            }
            if let Some(p) = pack_log.as_mut() {
                p.frame(&mut m);
            }
            if geo_frame == Some(m.frames) {
                m.bus.geo_trace = Some(Vec::new());
            } else if let Some(t) = m.bus.geo_trace.take() {
                let text: String = t.iter().map(|(a, v)| format!("{a:08x} {v:08x}\n")).collect();
                let _ = std::fs::write(dir.join(format!("geo-{}.txt", m.frames - 1)), text);
                let _ = std::fs::write(dir.join(format!("buffer-{}.bin", m.frames - 1)), m.bus.buffer_ram());
                println!("geo trace     frame {}: {} writes", m.frames - 1, t.len());
            }
        }
        if let Some((root, from, count)) = CAPTURE_SEQ.get().filter(|s| m.frames != last_frame && m.frames >= s.1) {
            if m.frames >= from + count {
                println!("sequence      {count} frames from {from} -> {}", root.display());
                break;
            }
            if let Err(e) = capture_seq(&mut m, &mut seq, root, roms.game.id) {
                eprintln!("error: --capture-seq: {}: {e}", root.display());
                return;
            }
        }
        if snap > 0 && m.frames != last_frame && m.frames.is_multiple_of(snap) {
            let path = frames_dir.join(format!("{:06}.png", m.frames));
            snapshot(&mut m, &path);
        } else if SMOOTH.get().is_some() && m.frames != last_frame {
            // Time an in-between of every frame (drawn nowhere): what a
            // front end adds per display refresh.
            in_between(&mut m, 0.5);
        }
        last_frame = m.frames;
    }
    if let Some(p) = pack_log.as_mut() {
        println!("pack log      {}", p.summary());
    }
    drop(pack_log);
    if let Some(c) = cat.take() {
        let wall = started.elapsed().as_secs_f64();
        let s = c.finish(&mut m.bus);
        println!(
            "catalogue     session {}: {} samples ({} dropped), {} entries, {} texture loads; host time: game thread {:.1} ms \
             ({:.3}% of the run), texture watch {:.1} ms, worker {:.0} ms",
            s.session,
            s.samples,
            s.dropped,
            s.entries,
            s.loads,
            s.tick_ms,
            s.tick_ms / 10.0 / wall.max(1e-9),
            s.watch_ms,
            s.worker_ms
        );
    }
    if let (Some(g), Some(d)) = (glyph_watch.take(), GLYPHS.get()) {
        if let Err(e) = g.finish(d, roms.game.id) {
            eprintln!("error: --glyphs: {e}");
        }
    }
    snapshot(&mut m, &frames_dir.join("final.png"));
    if LIGHT.get().is_some() {
        print!("{}", light.report());
        m.bus.geo.sync();
        print!("{}", light_report::scan_report(&m.bus.geo.engine().check.light));
    }
    if let Some(p) = texpack::PACKS.lock().unwrap().as_ref() {
        println!("textures      {}", p.summary());
    }
    let secs = started.elapsed().as_secs_f64();
    if let (Some(path), Some(_)) = (AUDIO.get(), &live) {
        m.bus.uart_log = link;
        let len = pcm.len() as f64 / 2.0 / model2::audio::RATE as f64;
        match music::write_wav(path, model2::audio::RATE, 2, &pcm) {
            Ok(()) => println!(
                "audio         {len:.1}s live mix -> {} ({audio_secs:.2}s host: {:.1}x real time)",
                path.display(),
                len / audio_secs.max(1e-9)
            ),
            Err(e) => eprintln!("audio: {}: {e}", path.display()),
        }
    }
    let state_hash = m.bus.state_hash();
    if let Some(t) = m.bus.tgp2a.as_deref_mut() {
        t.finish();
    }
    let b = &m.bus;
    let geo = b.geo.engine();

    match stop {
        Some(s) => println!("stopped       {s:?}"),
        None => println!("stopped       step limit"),
    }
    println!("instructions  {} ({:.1} M/s)", m.cpu.icount, m.cpu.icount as f64 / secs / 1e6);
    let emulated = m.frames as f64 / 57.524;
    println!("emulated      {} frames ({emulated:.2}s)", m.frames);
    println!(
        "host time     {secs:.2}s ({:.2}x real time), geometrizer {:.2}s {} (slowest frame {:.1} ms), {:.2}s waited for",
        emulated / secs,
        geo.busy.as_secs_f64(),
        if single_thread { "inline" } else { "on its thread" },
        geo.slowest.as_secs_f64() * 1e3,
        b.geo.waited.as_secs_f64()
    );
    println!("{}", frame_times_report(&frame_times));
    if let Some(l) = &sky_log {
        l.report(&m);
    }
    let idle = m.idle_stats();
    match (m.idle_skip_on(), roms.game.idle_loops.len()) {
        (_, 0) => println!("idle skip     none (no idle loops in the manifest)"),
        (false, _) => println!("idle skip     off"),
        (true, n) => println!(
            "idle skip     {} instructions ({:.1}%) in {} skips, {} loop{}; {} of {} probes refused",
            idle.skipped,
            idle.skipped as f64 * 100.0 / m.cpu.icount.max(1) as f64,
            idle.skips,
            n,
            if n == 1 { "" } else { "s" },
            idle.refused,
            idle.probes
        ),
    }
    jit_report(&m);
    jit_list_save();
    println!("ip            {:#x}  priority {}  icr {:#010x}", m.cpu.ip, m.cpu.priority(), m.cpu.icr);
    println!("irq           request {:#x} enable {:#x}", b.irq_request, b.irq_enable);
    if m.coverage.is_enabled() {
        println!("coverage      {} distinct instructions", m.coverage.len());
    }
    println!("indirect      {} distinct (source, target) pairs", m.indirect.len());
    if SMOOTH.get().is_some() {
        let (n, total, worst) = *SMOOTH_TIME.lock().unwrap();
        println!(
            "smooth        {n} in-betweens, {:.2} ms each (slowest {:.2} ms); recording and matching {:.3} ms a frame",
            total * 1e3 / n.max(1) as f64,
            worst * 1e3,
            geo.smooth_busy().as_secs_f64() * 1e3 / m.frames.max(1) as f64
        );
    }
    println!("copro results hash {:016x}", b.copro_result_hash);
    println!("state hash    {:016x} (ip {:#x})", state_hash, m.cpu.ip);
    println!("geo           {} data words", b.geo_words);
    match &b.sharc {
        Some(c) => report_2b(&dir, c, &b.geo, geo),
        None if b.tgp2a.is_some() => tgp2a::report(&dir, b),
        None => report_2c(&dir, b, geo),
    }
    let fed: String = geo.fed.iter().map(|w| format!("{w:08x}\n")).collect();
    let _ = std::fs::write(dir.join("geo-last-list.txt"), fed);
    let raster: String = geo.stream.iter().map(|w| format!("{w:08x}\n")).collect();
    let _ = std::fs::write(dir.join("raster-last.txt"), raster);
    if !b.copro_empty_by_ip.is_empty() {
        let first = b.copro_empty_by_ip.keys().next();
        println!(
            "copro waits   {} sites read results that don't exist yet (lowest {first:x?}):",
            b.copro_empty_by_ip.len()
        );
        let mut v: Vec<_> = b.copro_empty_by_ip.iter().collect();
        v.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for (ip, n) in v.into_iter().take(6) {
            println!("  {ip:08x} {n:>9}");
        }
    }
    if !m.cpu.unhandled_iac.is_empty() {
        println!("unhandled IAC {:x?}", m.cpu.unhandled_iac);
    }
    println!("hot spots (current frame):");
    for (a, n) in m.hot_spots(8) {
        let insn = i960::decode(a, |x| i960::cpu::Bus::fetch(&m.bus, x));
        println!("  {a:08x} {n:>9}  {insn}");
    }
    let top = |log: &mut dyn Iterator<Item = (&u32, &model2::bus::Access)>, n: usize| {
        let mut v: Vec<_> = log.collect();
        v.sort_by_key(|&(&k, a)| (std::cmp::Reverse(a.reads + a.writes), k));
        v.into_iter().take(n).map(|(&k, &a)| (k, a)).collect::<Vec<_>>()
    };
    let tx = b.uart_log.iter().filter(|e| !e.1).count();
    println!(
        "sound link    {tx} data bytes, {} control writes (out/{}/sound-tx.txt)",
        b.uart_log.len() - tx,
        roms.game.id
    );
    let text: String = b
        .uart_log
        .iter()
        .map(|&(t, c, v)| format!("{:>6} {} {v:02x}\n", t / model2::bus::FRAME_CYCLES, if c { "ctl " } else { "data" }))
        .collect();
    let _ = std::fs::write(dir.join("sound-tx.txt"), text);
    // REMODEL_RAM_DUMP=ADDR:FILE writes the memory ADDR is in, at the end.
    if let Some((a, f)) = std::env::var("REMODEL_RAM_DUMP").ok().as_deref().and_then(|v| v.split_once(':')) {
        if let (Some(a), Some(mem)) = (parse_num(a), parse_num(a).and_then(|a| b.memory_at(a))) {
            let _ = std::fs::write(f, mem);
            println!("ram dump      {a:#x}: {} bytes to {f}", mem.len());
        }
    }
    if let Some(t) = &b.link_trace {
        let text: String = t
            .iter()
            .map(|h| {
                format!(
                    "{:>6} ip {:08x} {} {:08x} {} {:0w$x}\n",
                    h.cycle / model2::bus::FRAME_CYCLES,
                    h.ip,
                    if h.write { "W" } else { "R" },
                    h.addr,
                    h.size,
                    h.value,
                    w = h.size as usize * 2
                )
            })
            .collect();
        let _ = std::fs::write(dir.join("link-trace.txt"), text);
        println!("link trace    {} accesses ({}/link-trace.txt)", t.len(), dir.display());
    }
    if let Some(w) = &b.watch {
        let (a, log) = (w.ranges.first().map_or(0, |r| r.0), &w.hits);
        println!("watch {a:#010x}: {} writes", log.len());
        for &(t, ip, addr, v, n, _) in log.iter().take(64) {
            println!("  frame {:>6} ip {ip:#08x} {addr:#010x} <- {v:#x} ({n} bytes)", t / model2::bus::FRAME_CYCLES);
        }
    }
    // Every register and unmapped address, not just the busiest.
    let _ = std::fs::create_dir_all(&dir);
    let all: String = b
        .io_log
        .iter()
        .map(|(a, e)| (a, e, ""))
        .chain(b.unmapped.iter().map(|(a, e)| (a, e, " unmapped")))
        .map(|(a, e, u)| format!("{a:08x}  r {:>9}  w {:>9}  last {:#x}{u}\n", e.reads, e.writes, e.last_write))
        .collect();
    let _ = std::fs::write(dir.join("io.txt"), all);
    println!("hardware registers ({} touched, all in {}/io.txt):", b.io_log.len(), dir.display());
    for (a, e) in top(&mut b.io_log.iter(), 16) {
        println!("  {a:08x}  r {:>9}  w {:>9}  last {:#x}", e.reads, e.writes, e.last_write);
    }
    if !b.unmapped.is_empty() {
        println!("unmapped ({} addresses):", b.unmapped.len());
        for (a, e) in top(&mut b.unmapped.iter(), 12) {
            println!("  {a:08x}  r {:>9}  w {:>9}  last {:#x}", e.reads, e.writes, e.last_write);
        }
    }

    let _ = std::fs::create_dir_all(&dir);
    let blank = b.eeprom.data.iter().filter(|&&w| w == 0xffff).count();
    println!("eeprom        {} of 64 words programmed, changed this run: {}", 64 - blank, b.eeprom.dirty);
    if let Some(d) = &b.drive {
        println!("drive board   {}", d.describe());
    }
    if let Some(g) = &b.gun {
        println!("gun interface {} configuration bytes, counters {:02x?}", g.config_bytes, &g.counters[..9]);
    }
    if b.eeprom.dirty && !fresh {
        let _ = std::fs::write(&eeprom_path, b.eeprom.save());
    }
    // The original Model 2's settings live on the I/O board: its 128-byte record, as the game
    // left it (to find a program's own defaults and layout; game-derived: stays in out/).
    // The backup SRAM as it ends (to see which games keep records there; game-derived: stays in out/).
    let _ = std::fs::write(dir.join("sram-end.bin"), b.backup_ram());
    let io_store = b.io_store_dump(128);
    if !io_store.is_empty() {
        let _ = std::fs::write(dir.join("iostore.bin"), io_store);
    }
    // Raw video memory for offline inspection (game-derived: stays in out/).
    let vram = dir.join("vram");
    let _ = std::fs::create_dir_all(&vram);
    let _ = std::fs::write(vram.join("tiles.bin"), b.tile_ram());
    let _ = std::fs::write(vram.join("palette.bin"), b.palette_ram());
    {
        let fmt =
            |f: Option<[f32; 3]>| f.map_or("none".to_string(), |f| format!("{:.1} {:.1} {:.1}", f[0], f[1], f[2]));
        let tile = model2::video::tile_floor(b.palette_ram()).map_or("none".to_string(), |f| format!("{f:.1}"));
        let off = TABLE_BLACK_OFF.load(std::sync::atomic::Ordering::Relaxed);
        let applied = if b.black_level() > 0.0 {
            "not taken off: this board lifts its pedestal from the whole picture"
        } else if off {
            "not taken off: --table-black off"
        } else {
            "taken off"
        };
        println!(
            "colour floors 3D {} ({applied}), tile column {tile} ({})",
            fmt(model2::video::solid_floor(b.palette_ram())),
            if model2::video::TileTable::of(b.palette_ram(), b.black_level() > 0.0).is_pedestal() {
                "tiles go through the column: the board lifts its pedestal from the whole picture"
            } else if model2::video::TileTable::of(b.palette_ram(), false).is_curve() {
                "tiles go through the column: it is a curve"
            } else {
                "tiles read the palette's 5 bits: no floor to take off"
            },
        );
    }
    let _ = std::fs::write(vram.join("render.bin"), b.render_ram());
    let cov: String = m.coverage.iter().map(|a| format!("{a:08x}\n")).collect();
    let ind: String = m.indirect.iter().map(|(s, t)| format!("{s:08x} {t:08x}\n")).collect();
    // Recompiled runs only see the interpreter's share of the code: keep the
    // full trace the recompiler was built from.
    if !m.is_native() && m.coverage.is_enabled() {
        let _ = std::fs::write(dir.join("coverage.txt"), cov);
        let _ = std::fs::write(dir.join("indirect.txt"), ind);
        println!("trace written to {}/{{coverage,indirect}}.txt", dir.display());
    }
    println!("frames written to {}", frames_dir.display());
    if !b.copro_program.is_empty() {
        // Little-endian 64-bit words, in upload order.
        let bin: Vec<u8> = b.copro_program.iter().flat_map(|w| w.to_le_bytes()).collect();
        let _ = std::fs::write(dir.join("copro.bin"), &bin);
        println!("copro program written to {}/copro.bin ({} words)", dir.display(), b.copro_program.len());
    }
}

fn copro_disasm(bin: &[u8], out: &std::path::Path) {
    use mb86235::Flow;
    let words: Vec<u64> = bin.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
    let insns: Vec<mb86235::Insn> = words.iter().enumerate().map(|(a, &w)| mb86235::decode(a as u32, w)).collect();
    let mut subs = std::collections::BTreeSet::from([0u32]);
    let mut locs = std::collections::BTreeSet::new();
    let (mut unresolved, mut invalid) = (0, 0);
    for i in &insns {
        match i.flow() {
            Flow::Call(Some(t)) => {
                subs.insert(t);
            }
            Flow::Jump(Some(t)) | Flow::Branch(Some(t)) => {
                locs.insert(t);
            }
            Flow::Call(None) | Flow::Jump(None) | Flow::Branch(None) => unresolved += 1,
            Flow::Invalid => invalid += 1,
            _ => {}
        }
    }
    let mut text = String::new();
    for i in &insns {
        if subs.contains(&i.addr) {
            let _ = writeln!(text, "\nsub_{:03x}:", i.addr);
        } else if locs.contains(&i.addr) {
            let _ = writeln!(text, "loc_{:03x}:", i.addr);
        }
        let _ = writeln!(text, "  {:03x}  {:016x}  {i}", i.addr, i.word);
    }
    let _ = std::fs::write(out, text);
    let unsupported = insns.iter().filter(|i| matches!(i.transfer, mb86235::Transfer::Unsupported(_))).count();
    println!("words         {}", insns.len());
    println!("subroutines   {}", subs.len());
    println!("branch labels {}", locs.len());
    println!("computed      {unresolved} branches/calls with register or memory targets");
    println!("invalid       {invalid}   unsupported transfers {unsupported}");
    println!("listing written to {}", out.display());
}

fn geo_trace_words(prog: &[u64], words: &[u32]) {
    use mb86235::cpu::{External, Tgp};
    struct Nul;
    impl External for Nul {
        fn read(&mut self, _: u32) -> u32 {
            0
        }
        fn write(&mut self, _: u32, _: u32) {}
    }
    let mut t = Tgp::new();
    t.boot(prog);
    t.run(&mut Nul, 100_000);
    t.ext_flags = 1;
    t.run(&mut Nul, 256);
    t.ext_flags = 0;
    t.fifo_in.extend(words.iter().copied());
    for _ in 0..60 {
        let pc = t.pc;
        let i = mb86235::decode(pc, t.program[pc as usize]);
        t.step(&mut Nul);
        println!(
            "{pc:03x} {:<60} AA0={:08x} AA1={:08x} AA3={:08x} AR0={:x} AR1={:x} fifo={}",
            i.to_string(),
            t.aa[0],
            t.aa[1],
            t.aa[3],
            t.ar[0],
            t.ar[1],
            t.fifo_in.len()
        );
    }
}

/// The MB86235 copro and geometrizer in a `run` report (Model 2C).
fn report_2c(dir: &std::path::Path, b: &model2::Model2Bus, geo: &model2::geo::Engine) {
    println!(
        "copro         program {} words, booted {}, fifo in {} out {}, empty reads {}",
        b.copro_program.len(),
        b.copro_booted,
        b.tgp.fifo_in.len(),
        b.tgp.fifo_out.len(),
        b.copro_empty_reads
    );
    println!("tgp           {} words executed, pc {:#05x}, fault {:x?}", b.tgp.steps, b.tgp.pc, b.tgp_fault);
    let tgp_cov: Vec<u32> = (0..4096).filter(|&a| b.tgp.counts[a as usize] > 0).collect();
    println!("tgp coverage  {} of 4096 words executed", tgp_cov.len());
    let tgp_txt: String = tgp_cov.iter().map(|a| format!("{a:03x}\n")).collect();
    let _ = std::fs::write(dir.join("copro-coverage.txt"), tgp_txt);
    println!(
        "geometrizer   program {} words, booted {}, frames {}, last list {} words -> {} raster words, bad cmds {}, fault {:x?}, steps {}, pc {:#05x}",
        b.geo.program.len(),
        b.geo.booted,
        geo.frames,
        geo.list_words,
        geo.stream.len(),
        b.geo.bad_commands,
        geo.fault,
        geo.tgp.steps,
        geo.tgp.pc
    );
    match (geo.mode, &geo.native_tgp) {
        (model2::geo::GeoMode::Chip, _) => {}
        (mode, Some(n)) => println!("geometrizer   {mode:?}: native {:?}, stopped {:?}", n.program, n.stop),
        (mode, None) => println!("geometrizer   {mode:?}: no native implementation of the program, on the TGP"),
    }
    let mut geo_hot: Vec<(usize, u64)> = geo.tgp.counts.iter().copied().enumerate().filter(|c| c.1 > 0).collect();
    geo_hot.sort_by_key(|&(a, c)| (std::cmp::Reverse(c), a));
    println!("geometrizer   hot spots (whole run):");
    for &(a, c) in geo_hot.iter().take(8) {
        println!("  {a:03x} {c:>12} ({:.1}%)", c as f64 * 100.0 / geo.tgp.steps.max(1) as f64);
    }
    if let Some((frame, fed)) = &geo.first_error {
        let text: String = fed.iter().map(|w| format!("{w:08x}\n")).collect();
        let _ = std::fs::write(dir.join("geo-error-list.txt"), text);
        let tr: String = geo.first_error_trace.iter().map(|(pc, f)| format!("{pc:03x} {f}\n")).collect();
        let _ = std::fs::write(dir.join("geo-error-pcs.txt"), tr);
        println!("geometrizer   first command-check error at geo frame {frame} ({} words fed)", fed.len());
    }
    if !b.geo.program.is_empty() {
        let bin: Vec<u8> = b.geo.program.iter().flat_map(|w| w.to_le_bytes()).collect();
        let _ = std::fs::write(dir.join("geo.bin"), &bin);
        let cov: String = (0..4096).filter(|&a| geo.tgp.counts[a] > 0).map(|a| format!("{a:03x}\n")).collect();
        let _ = std::fs::write(dir.join("geo-coverage.txt"), cov);
    }
}

/// `lockstep`: the FIFOs of the copro (2B's SHARC, 2C's MB86235) and 2C's
/// registers must match whenever the i960s are compared, and at a frame's
/// end (`frame_end`) 2C's whole state and buffer RAM, which the copro writes.
fn copro_lockstep(native: &model2::Machine, reference: &model2::Machine, frame_end: bool) -> Result<(), String> {
    let (n, r) = (&native.bus, &reference.bus);
    if let (Some(a), Some(b)) = (n.sharc.as_deref(), r.sharc.as_deref()) {
        if a.fifo_in != b.fifo_in || a.fifo_out != b.fifo_out {
            return Err(format!(
                "copro SHARC's FIFOs: recompiled {} in, {} out; interpreter {} in, {} out",
                a.fifo_in.len(),
                a.fifo_out.len(),
                b.fifo_in.len(),
                b.fifo_out.len()
            ));
        }
    }
    let (a, b) = (&n.tgp, &r.tgp);
    if a.steps != b.steps || a.pc != b.pc || a.fifo_in != b.fifo_in || a.fifo_out != b.fifo_out {
        return Err(format!(
            "copro MB86235: recompiled {} steps at pc {:#x}, {} in, {} out; interpreter {} steps at pc {:#x}, {} in, {} out",
            a.steps,
            a.pc,
            a.fifo_in.len(),
            a.fifo_out.len(),
            b.steps,
            b.pc,
            b.fifo_in.len(),
            b.fifo_out.len()
        ));
    }
    if frame_end && state::to_bytes(a) != state::to_bytes(b) {
        return Err(format!("copro MB86235 state differs at the frame's end (pc {:#x}, {} steps)", a.pc, a.steps));
    }
    if frame_end && n.buffer_ram() != r.buffer_ram() {
        let at = n.buffer_ram().iter().zip(r.buffer_ram()).position(|(a, b)| a != b).unwrap_or(0);
        return Err(format!("buffer RAM differs at the frame's end, from byte {at:#x}"));
    }
    Ok(())
}

/// `lockstep` on Model 2B: the copro SHARCs' registers, pipeline and
/// counters must match after every i960 block, and after each frame both
/// SHARCs' whole state (memory included) and the geometrizer's output.
/// `reported`: whether the SHARCs' recompiled code has been announced;
/// `checked`: the last frame compared.
fn sharc_lockstep(
    native: &model2::Machine,
    reference: &model2::Machine,
    reported: &mut bool,
    checked: &mut u64,
) -> Result<(), String> {
    let (Some(n), Some(r)) = (native.bus.sharc.as_deref(), reference.bus.sharc.as_deref()) else { return Ok(()) };
    let (nc, rc) = (&n.cpu, &r.cpu);
    if nc.steps != rc.steps || nc.pc != rc.pc || nc.r != rc.r || n.fault != r.fault {
        return Err(format!(
            "copro SHARC: recompiled {} steps at pc {:#x}, interpreter {} steps at pc {:#x}; faults {:x?} / {:x?}",
            nc.steps, nc.pc, rc.steps, rc.pc, n.fault, r.fault
        ));
    }
    if !*reported && n.booted && native.bus.geo.booted {
        *reported = true;
        let geo = native.bus.geo.engine().sharc_is_native();
        println!("SHARCs: copro {}, geometrizer {}", native_name(n.is_native()), native_name(geo));
    }
    if native.frames == *checked {
        return Ok(());
    }
    *checked = native.frames;
    if nc.digest() != rc.digest() || state::to_bytes(nc) != state::to_bytes(rc) {
        return Err(format!("copro SHARC state differs at the frame's end (pc {:#x}, {} steps)", nc.pc, nc.steps));
    }
    let (ng, rg) = (native.bus.geo.engine(), reference.bus.geo.engine());
    if let (Some(a), Some(b)) = (ng.sharc.as_deref(), rg.sharc.as_deref()) {
        if a.digest() != b.digest() || state::to_bytes(a) != state::to_bytes(b) || ng.stream != rg.stream {
            return Err(format!(
                "geometrizer SHARC state or output differs after frame {}: recompiled {} steps at pc {:#x}, interpreter {} at {:#x}",
                ng.frames, a.steps, a.pc, b.steps, b.pc
            ));
        }
    }
    Ok(())
}

fn native_name(native: bool) -> &'static str {
    if native {
        "recompiled"
    } else {
        "interpreted (no recompiled code in this build)"
    }
}

/// A captured SHARC program (`run` writes `sharc-ROLE.bin` and its
/// coverage) and the words `recomp` compiles of it: what static discovery
/// finds plus everything `run` executed.
struct SharcProgram {
    image: Vec<u64>,
    words: BTreeSet<u32>,
    found: BTreeSet<u32>,
    ran: BTreeSet<u32>,
}

impl SharcProgram {
    /// Its crate in out/recomp, named after the compiled words
    /// (`adsp2106x::cpu::code_hash`): uploads with the same code and
    /// different data share it.
    fn krate(&self) -> String {
        let words: Vec<u32> = self.words.iter().copied().collect();
        format!("sharc_{:016x}", adsp2106x::cpu::code_hash(&self.image, &words))
    }
}

fn sharc_program(dir: &Path, role: &str) -> Result<SharcProgram, String> {
    let image = sharc::load(&dir.join(format!("sharc-{role}.bin")))?;
    let found = sharc::discover(&image).code;
    let cov = std::fs::read_to_string(dir.join(format!("sharc-{role}-coverage.txt"))).unwrap_or_default();
    let ran: BTreeSet<u32> = cov.lines().filter_map(|l| u32::from_str_radix(l.trim(), 16).ok()).collect();
    let words = found
        .union(&ran)
        .copied()
        .filter(|&a| a.checked_sub(0x2_0000).is_some_and(|k| (k as usize) < image.len()))
        .collect();
    Ok(SharcProgram { image, words, found, ran })
}

/// The SHARC copro and geometrizer in a `run` report (Model 2B), and
/// their uploaded programs as images for `sharc-disasm`.
fn report_2b(
    dir: &std::path::Path,
    c: &model2::sharc::Copro,
    front: &model2::geo::Geometrizer,
    geo: &model2::geo::Engine,
) {
    println!(
        "copro         SHARC, booted {}, fifo in {} out {}, {} instructions, pc {:#x}, fault {:x?}, host errors {}, empty reads {}",
        c.booted,
        c.fifo_in.len(),
        c.fifo_out.len(),
        c.cpu.steps,
        c.cpu.pc,
        c.fault,
        c.host_errors,
        c.empty_reads
    );
    for (a, n) in &c.other {
        println!("copro         unknown external access {a:#x}: {n}");
    }
    let hot = |name: &str, cpu: &adsp2106x::cpu::Sharc| {
        let total = cpu.steps.max(1) as f64;
        let spots: Vec<String> = model2::sharc::hot_spots(cpu, 8)
            .iter()
            .map(|&(a, n)| format!("{a:05x} {:.1}%", n as f64 * 100.0 / total))
            .collect();
        println!("{name:<13} hot spots: {}", spots.join(", "));
        // REMODEL_SHARC_PROFILE=1: what it ran, by kind of word (for the
        // JIT's lowering: docs/jit.md, "The SHARC").
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("REMODEL_SHARC_PROFILE").is_some() {
            let p = model2::jit::adsp2106x::profile(cpu);
            let all: u64 = p.iter().map(|e| e.2).sum::<u64>().max(1);
            let blocks: u64 = p.iter().filter(|e| e.1).map(|e| e.2).sum();
            println!(
                "{name:<13} profile: {:.1}% of executed words can be in a block",
                blocks as f64 * 100.0 / all as f64
            );
            for (k, b, n) in p.iter().take(40) {
                println!(
                    "{name:<13} profile {:5.2}% {}{k}",
                    *n as f64 * 100.0 / all as f64,
                    if *b { "" } else { "(single step) " }
                );
            }
        }
        let misses: u64 = cpu.misses.values().sum();
        if !cpu.misses.is_empty() {
            let mut top: Vec<_> = cpu.misses.iter().collect();
            top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            let top: Vec<String> = top.iter().take(8).map(|(a, n)| format!("{a:05x} x{n}")).collect();
            println!(
                "{name:<13} recompiled code missed {misses} instructions at {} addresses: {}",
                cpu.misses.len(),
                top.join(", ")
            );
        }
        let overwritten = cpu.overwritten_code();
        if !overwritten.is_empty() {
            println!("{name:<13} {} compiled words overwritten (interpreted): {overwritten:05x?}", overwritten.len());
        }
        // Every word executed, for `remodel recomp`.
        let cov: String = (0x2_0000..0x4_0000u32)
            .filter(|&a| cpu.count_at(a).is_some_and(|n| n > 0))
            .map(|a| format!("{a:05x}\n"))
            .collect();
        let file = if name == "copro" { "sharc-copro-coverage.txt" } else { "sharc-geo-coverage.txt" };
        let _ = std::fs::write(dir.join(file), cov);
    };
    println!("copro         {}", if c.is_native() { "recompiled" } else { "interpreter" });
    hot("copro", &c.cpu);
    match (geo.mode, &geo.native) {
        (model2::geo::GeoMode::Chip, _) => {}
        (mode, Some(n)) => println!("geometrizer   {mode:?}: native {:?}, stopped {:?}", n.program, n.stop),
        (mode, None) => println!("geometrizer   {mode:?}: no native implementation of the program, on the SHARC"),
    }
    match &geo.sharc {
        Some(s) => {
            println!(
                "geometrizer   SHARC, booted {}, frames {}, last list {} words -> {} raster words, bad cmds {}, fault {:x?}, {} instructions, pc {:#x}",
                front.booted,
                geo.frames,
                geo.list_words,
                geo.stream.len(),
                front.bad_commands,
                geo.fault,
                s.steps,
                s.pc
            );
            for (a, n) in &geo.sharc_other {
                println!("geometrizer   unknown external access {a:#x}: {n}");
            }
            println!("geometrizer   {}", if geo.sharc_is_native() { "recompiled" } else { "interpreter" });
            hot("geometrizer", s);
        }
        None => println!("geometrizer   SHARC (on another worker)"),
    }
    for (name, program) in [("sharc-copro.bin", &c.program), ("sharc-geo.bin", &front.program)] {
        if !program.is_empty() {
            let bin: Vec<u8> =
                model2::sharc::image(program).iter().flat_map(|w| w.to_le_bytes().into_iter().take(6)).collect();
            let _ = std::fs::write(dir.join(name), &bin);
            println!("program       {} ({} words)", dir.join(name).display(), bin.len() / 6);
        }
    }
}
