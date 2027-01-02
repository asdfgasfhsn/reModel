# Using reModel: commands

The full command catalogue. `make help` is always current and is the authority; this page keeps the worked examples.

## Commands

Requires a Rust toolchain (stable) and `make`.

```sh
make                  # list every target
make check            # format check, clippy, unit tests, the browser build type-checked (no ROMs needed); `make ci` is the same
make changed          # what a change since origin/main (CHANGED_BASE=...) can affect: crates to test, web-check, lock-test, benchmarks (tools/changed.py)
make check-changed    # make check on the affected crates only (those touched and every crate depending on them); make check stays the full gate
make provenance-check # clean-room guard, part of check and check-changed: fails if a file cites another emulator's source code beyond tools/provenance-baseline.txt (old citations being re-derived; only ever lowered)
make kit-check         # settings kit guard, part of check and check-changed: fails if a page module draws for itself beyond tools/kit-baseline.txt lists (docs/ui-kit.md; lines only leave it)
make kit-gallery       # every part of the settings kit in every state at six window sizes, as PNGs in out/scratch/kit-gallery (KIT_OUT=, KIT_SCENE=NAME; needs a GPU, no window, no ROM; docs/ui-kit.md)
make web-check         # type-check the browser build (remodel-web for wasm32, which lint and test do not compile); part of make check, skipped with a note without the wasm toolchain
make bench-changed    # bench-all and bench-variants, only when the change can move a state hash (emulator, CLI, renderer, recompiler, benchmark files)
make build            # debug build of the whole workspace
make release          # optimised build of the remodel CLI (RECOMP=1: with the recompiled code)
make lock-status      # who holds the build, test, render and emulate locks and who waits (tools/lock status; docs/usage.md, "Shared machine")
make windows          # list reModel player windows (Hyprland): workspace, hidden or shown, age, GPU memory
make windows-close    # close the player windows on hidden (special) workspaces; ALL=1 the visible ones too
make hidden-play SECS=30 GAME=vf2   # agents: run the player unseen for a fixed time and wait for it to end
make hidden-play SECS=30 GAME=vf3a M3=1 PLAY_ARGS="--smooth on"   # the same with a Model 3 set (remodel-play --model3 SET); GAME=vf3a without M3=1 starts it as --game does, with the launcher behind it; JIT=0 for either; PLAY_ARGS is the player's one command line for both boards (remodel-play --help; docs/play.md, "The command line")
make m3-leak-check SET=vf3a   # agents: a Model 3 set started from the launcher and ended 16 times in one hidden window, and the memory each session added (docs/play.md, "The launcher", Model 3 sets)
make perf-check       # unattended performance check of this machine, 7 to 8 minutes, one file to send back ("Performance check" below); AGAINST=PLAYER compares two builds
make frame-cost GAME=daytona   # what each frame of a scripted run costs with no window, and the worst of them (docs/play.md, "What a frame costs")
make ff-trace GAME=srallyc FF_OPTS="from=2400 source=1"   # what a game sends its drive board, a CSV line a frame beside the inputs and named RAM values (docs/force-feedback.md, section 7)
make agent-setup      # a new worktree: link rom/, copy the EEPROMs, make out/scratch/agent-NAME, write out/agent.env (ART=1: pinned binary); prints what is available as JSON
make agent-bin        # build once and keep a read-only remodel in out/bin/COMMIT/ for agents that never build
make lock-test        # tools/lock's own tests (a private lock folder; part of make check)
make capped-test      # the memory cap's own tests (tools/capped; part of make check)
make agent-env-test   # slice A's acceptance test: beside a build and a test run holding their locks, img and studio answer in under 2 s, parseable, with the right exit codes (no ROM)
remodel img sheet OUT.png IMG.. | diff A.png B.png | stats IMG.png   # contact sheet, pixel difference, image numbers, with --json (no ROM; docs/uplift-studio.md, "Image tools")
remodel bezel check FRAME [--game SET]   # a bezel frame and its .txt read by the player's own code (no ROM, no GPU): the window, lamps, binds against SET's signal table, layers, size limits, and whether the file name is looked up; exit 1 on errors (docs/bezel-art.md, "Check it"); `remodel bezel check FRAME --placement WxH [--aspect fit|4:3|16:9|N] [--wide follow|made|frame|hide (`stretch` reads as follow)] [--fill auto|dark|spill|wings]` prints instead, as JSON, where the player draws the frame, picture, lamps and images in a window of that size, and whether wings and a marquee are drawn (the player's own layout code); `remodel bezel signals SET` lists the signals a game's table provides
remodel bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run] [--fit-4x3] [--screen WxH] [--viewport X,Y,W,H]   # turn a RetroArch overlay you have (overlay .cfg, game .cfg or PNG) into a frame and sidecar, then check it; never overwrites without --force (docs/bezels.md, "Bring a RetroArch overlay")
make bezel-gen NAME=topskatr-park [BACKEND=codex|openai|openrouter|comfyui]   # a frame's source image from tools/bezel-art/prompts/NAME.prompt into out/bezel-art/gen/ (docs/bezel-art.md; BEZEL_GEN_* variables, keys from the environment only)
make bezel-cut RECIPE=topskatr-park      # cut it into a frame with a see-through window and glass, as the recipe says (tools/bezel-art/recipes/)
make bezel-sidecar RECIPE=topskatr-park  # write its sidecar on the game's real signals, then remodel bezel check
make bezel-sheet RECIPE=topskatr-park    # draw it in the player on a headless sway at 1440x1080, 1920x1080 and 2560x1080, idle and in play, into an HTML sheet in out/scratch/bezel-sheet/ (DIR= for a folder of frames)
make bezel-art-test   # the frame tools' tests (recipes, sidecars, backends on canned JSON, a cut); part of make check
remodel games         # the titles, then each variant (the other releases of a title: `--game topskatrj`, `make play GAME=srallycb`; a variant id works wherever a set id does; docs/variants.md)
make test             # unit tests only (each test binary stopped after TEST_LIMIT=900 s: a stuck GPU test fails instead of holding the lock); make lint (clippy, warnings are errors); make fmt / make fmt-check
make pace-sim         # the browser's audio rate control on synthetic frame timings (docs/web.md)
make clean            # remove build output and everything in out/ (scratch included)
make clean-stale      # delete old crate builds Cargo leaves in target/ (unused 2 days; CLEAN_DAYS=, DRY_RUN=1); current builds kept
make m68k-tests       # 68000 core vs the SingleStepTests suite (fetches ~200 MB, 1.1 GB unpacked, into out/)
make z80-test         # Z80 core vs the zexdoc/zexall exercisers in out/z80-tests (docs/hw/z80.md)
make sharc-test       # ADSP-21062 (SHARC) tests, plus the 2B programs if captured (docs/hw/adsp2106x.md)
make m3-test          # PowerPC 603e core and Model 3 board model tests (docs/hw/model3.md); the golden save state and kept files must still load (REMODEL_BLESS=1 make m3-test remakes this build's formats, for a deliberate change)

# With ROM sets in ./rom, as MAME keeps them (rom/topskatr.zip or rom/topskatr.7z, or unpacked in rom/topskatr/):
make games            # the games with manifests
make verify           # check every chip
make scan             # list the sets in rom/ (MAME zips, 7z archives or folders) and check the supported ones
make colour-survey     # each game's colour translation tables (tile column shape, 3D tables, fades), one line a game
make boot             # boot record and system-table entry points
make analyze          # code discovery -> out/topskatr/program.lst
make disasm ADDR=0x6f0 COUNT=64
make link-trace GAME=srallyc LINK=fake,0,2   # experimental: a link board fitted, every access to the link RAM traced (docs/hw/link-board.md)
make link-run GAME=srallyc NODES=2 FRAMES=6000 SHOT_EVERY=100 INPUT0=coin1@1500-1504,coin1@1560-1564   # experimental: two to four real machines in one process joined by a link hub, pictures side by side and the handshake log in OUT (docs/hw/link-board.md, section 9)
make run STEPS=50000000   # boot on the interpreter, report hardware use
make run SNAP=60          # also write the tile layer every 60 frames
make run STEPS=900000000 SNAP=115 INPUT=coin-start   # coin-start: the game's own coin-up and start
make inputs               # the game's input names for INPUT=, and their keys and pad bindings
                          # light guns: gun1=x:y@from-to aims (view pixels), gun1=off@... off screen;
                          # name@from-to/n holds an input for 2 frames every n (e.g. trigger1@2000-3000/20)
make sound                # render the sound commands of the last run -> out/topskatr/sound.wav
make sound-disasm ADDR=0x6004ea   # disassemble the sound 68000 program
make copro-disasm         # disassemble the geometry program the last `run` captured (MB86235)
make tgp-disasm GAME=srallyc   # Model 2A: the TGP (MB86234) program the last `run` captured -> out/srallyc/tgp.lst
make tgp-check GAME=srallyc    # its functions on the MB86234 interpreter with random arguments, against their maths
make sharc-disasm FILE=out/overrevb/sharc-geo.bin   # Model 2B: an ADSP-21062 program image -> FILE.lst
make m3-boot SET=vf3a M3_STEPS=1000000000   # Model 3 board model: run a set in rom/model3/ (SET.zip or SET.7z, as a Model 2 set) from reset and report where it is, its page tables, the scene it sends the 3D hardware and what it touched outside the known map; M3_ARGS="--screen out/scratch/vf3a.png" draws that scene with its textures and the 2D layers, "--list-times 50" times making its polygon list, "--list-each 0" every picture's (the lister's time a picture, its tail and the lists' hash), "--gpu FILE --gpu-scale 3 --styles aa=4,bloom=50,look" the picture on the GPU with the player's picture styles (docs/hw/model3.md; docs/play.md, "Picture styles")
make m3-boot SET=scud M3_STEPS=6000000000 M3_ARGS="--ppc-jit --ff-log out/scratch/scud.ff"   # Model 3: write each byte the game sends its drive board (0xF004_0010), a line each: the frame, the port and the byte, from the tap the player's rumble reads (docs/force-feedback.md, "Model 3"); with --keys a race can be driven
make m3-sound SET=vf3a M3_ARGS="--sent-log out/scratch/vf3a.tx --wav out/scratch/vf3a.wav"   # Model 3: replay the sound commands a m3-boot run sent (its --sent-log FILE) into the sound board model, and the music board's of a set that has one, and write a WAV
make m3-manifest   # Model 3: write the list of each set's chips (name, size, the CRC-32 its zip records, the zip it is in) that a set is checked against when it opens, crates/romset/src/games/model3_files.rs, from the zips in rom/ (docs/hw/model3.md, "The sets and their chips")
make m3-boot SET=vf3a M3_STEPS=6200000000 M3_ARGS="--ppc-jit"   # Model 3: the same run with the PowerPC program translated to machine code (docs/jit.md, "The PowerPC"): the same state hash, sooner; "--ppc-jit-check" runs each block again on the interpreter
make m3-boot SET=vf3a M3_STEPS=200000000 M3_ARGS="--ppc-jit --save-at 100000000 --save-state out/scratch/vf3a.save"   # Model 3: write the machine's save state after 100 million instructions' time (or at the end, without --save-at), the run going on; "--load-state FILE" starts a run from one, and the two runs end in the same state hash (docs/hw/model3.md, "Save states")
make m3-boot SET=scud M3_STEPS=8000000000 M3_ARGS="--ppc-jit --net-board --screen out/scratch/scud.png"   # Model 3: run with the network board present (off unless asked): one node on its own, answering as up, so a linked set set to MASTER or SLAVE passes its network check alone; "--net-ring COUNT,NODE" makes the scud library's status report COUNT nodes and this one NODE (the board on); the report ends with the commands it answered and its status; a save state of it is format 4 and loads only with the board on (docs/model3-link.md, section 5)
make m3-playthrough SET=daytona2   # Model 3: a first-release candidate (vf3a, vs2, scud, srally2, srally2x, daytona2, lemans24, harley) or an experimental title (lostwsga, fvipers2, spikeout, swtrilgy, oceanhun, lamachin, dirtdvls, eca, ecau, ecaj, ecap, von2, magtruck, skichamp, bass) played by a blind script from a coin to its end screens and back to attract, with a picture every EVERY= triggers and the sound commands in out/scratch/playthrough/SET/ (for m3-sound --sent-log); tools/m3-playthrough.sh, each game's page, "Play-through"
make m3-play SET=scudj PARENTS=scud   # Model 3: a set in a window of its own (picture on the GPU, live sound, keys, mouse and gamepads), as far as the board model goes; what its cabinet keeps is in out/model3/SET/SET.kept (M3_KEPT; delete it, or use the menu's Factory settings, for a new cabinet; an older out/model3/SET.kept moves there), and a linked racer is set to stand alone the first time; F5 and F9 quick save and load the machine and its sound boards (out/model3/SET/saves/quick.save; leaving keeps where it was in resume.save, and M3_ARGS="--load-state FILE" starts from a state; docs/hw/model3.md, "Save states"; M3_ARGS takes remodel-play's options, one command line for both boards, and JIT=0 runs without the JIT); Esc (the pad's Guide) opens the player's menu: quick save and load, the Picture page (the picture styles: edge smoothing, glow, the CRT and Comic looks, brightness, gamma, black level), the aspect, resolution and sound levels, remapping the controls and the steering and pedals tuning (F6 compares the steering feel with Direct; F8 saves a photo of the picture; M3_ARGS="--aa 4 --bloom 50 --look on --crt 60" and the like for a run), kept under out/model3/SET/ (docs/play.md, "The Model 3 player's menu"); the launcher (`make play`) lists the Model 3 sets too and starts this player for one (docs/play.md, "Model 3 sets"); M3_ARGS=--stats prints a line a second of where the time goes (docs/hw/model3.md, "A window to play in"); F7 (or M3_ARGS="--overlay compact|full" for a run) shows the performance overlay, as remodel-play's (docs/play.md, "Performance overlay") The picture is as wide as the window, 4:3 to 32:9 (M3_ARGS="--aspect 4:3" keeps the board's own; docs/hw/model3.md, "Wider pictures")
make mpeg-dump ADDR=0x11000 SECONDS=10   # decode MPEG ROM frames directly -> out/topskatr/mpeg-ADDR.wav
make mpeg-test            # MPEG decoder test against the MPEG ROMs in rom/
                          # coin up, start, and play into a race
make run STEPS=485000000 INPUT=coin1@1100-1104,start@1250-1254 \
    VIEW="--height 1080 --aspect 21:9 --hud edges"   # enhanced snapshot
make dump-textures        # race run: every 3D texture and tile drawn -> out/topskatr/texdump/
make upscale-textures     # dump -> texture pack out/topskatr/texpack-4x (built-in resampler; only new dumps)
make upscale-textures UPSCALER='realesrgan-ncnn-vulkan -i {in} -o {out} -s {scale} -n realesrgan-x4plus -g 1 -f png' \
    TEXPACK=out/topskatr/texpack-esrgan   # through an external upscaler (docs/texture-packs.md, Batch upscaling);
                                          # its colour drift is matched back to the dump (COLOUR=keep: off)
make run STEPS=600000000 INPUT=coin1@1100-1104,start@1250-1254 \
    PACK=out/topskatr/texpack VIEW="--height 1080"   # snapshots with a texture pack (docs/texture-packs.md)
make run STEPS=600000000 INPUT=coin1@1100-1104,start@1250-1254 PACK=out/topskatr/texpack \
    VIEW="--height 1080 --tex-filter mip"   # mipmapped pack images (--tex-filter off|mip|2|4|8|16; snapshots draw 2..16 as mip)
make pack-materials TEXPACK=out/topskatr/texpack-4x   # normal maps for a pack from its images, built-in from brightness (STRENGTH 2, DETAIL 8) or NORMALGEN=CMD; a starting point to edit by hand, edits kept on reruns, textures listed in the pack's materials-exclude.txt skipped (docs/texture-packs.md, Material maps)
make pack-log PACK=DIR INPUT=coin-start STEPS=1400000000   # flicker report: draw every frame with the pack at the arcade's pace, log hit or miss and why per texture, tile and region (PACK_LOG, PACK_FIXES=none|all|surface,hold,preload; the player's --pack-log FILE; docs/texture-packs.md, "Flicker"); `remodel pack-flicker LOG` reads one
make pack-lint PACK=out/topskatr/texpack-4x   # check a pack against the pack format, no ROM or GPU: pack.txt, names, index.txt, decoding, sizes, normal maps (specular and gloss maps: a note, no effect yet), memory (TEXDUMP=DIR: also against a dump; docs/texture-packs.md, Pack format)
make play PLAY_ARGS="--pack on --tex-filter 16"   # live in the player: pack from out/GAME/texpack (the browser: ?pack=1&texfilter=16, docs/web.md)
make play PLAY_ARGS="--texture-pack DIR --materials --shading pixel"   # with the pack's material maps (relief 2; --materials-relief off|S; the menu's "Material maps"; browser ?materials=1&relief=S; docs/texture-packs.md, Trying material maps; docs/enhancements.md, Material maps)
make assets               # extract the game's art for review -> out/topskatr/assets (needs ImageMagick)
make bench                # timed run into a race: speed, state hash and frame times (host ms per emulated frame: median, p90, p99, p99.9, worst; a JIT hitch shows here)
make latency              # frames from a wheel change to the game reacting and its polygons (LATENCY_CHANGE, LATENCY_FRAME)
make recomp               # recompile the game's i960 code and TGP or SHARC programs (after a `run`; builds only what changed)
make recomp-workspace     # rewrite out/recomp's Cargo workspace and crate manifests (after updating reModel or moving the checkout)
make chip-crcs            # regenerate the manifests' chip CRC-32 table from the sets in rom/ (after adding or changing a game's chips)
make sevenz-bench        # time and peak memory of a cold scan through 20 large solid 7z archives (synthetic, made with a 7z tool on PATH in out/scratch; SEVENZ_ARCHIVES=N; docs/roms.md)
make bench RECOMP=1       # same run on the recompiled build: same hash, about twice as fast
make bench JIT=1          # same run with the i960 and the copro programs on their JITs (no recompiled build needed): same hash, the JITs' counters (docs/jit.md; --jit-copro off: the i960's alone)
make jit-translate        # the whole i960 program translated by the JIT ahead of time (on its workers), as `make recomp` cuts it, timed
make jit-warm             # warm the JITs' hot-block list without playing: a headless coin-start run writes out/topskatr/jit/hot.txt (addresses only), translated at the next boot (JIT_CACHE=DIR, JIT_WARM_STEPS)
make jit-hitch JIT_HITCH_OPTS="--geo native"   # frame-time hitches of the bench session: interpreter, JIT inline (--jit-sync), JIT cold and warm (docs/jit.md, Pre-flight)
./target/release/remodel --game srallyc --jit --jit-cache out/srallyc/jit --input coin-start run 600000000   # a run on the JITs with the hot-block list in out/srallyc/jit/hot.txt: its blocks translated at boot, the ones it translates added at the end (`jit list` line)
REMODEL_PPC_JIT_BG=1 ./target/release/remodel --jit-cache out/swtrilgy/jit m3-boot swtrilgy --ppc-jit --steps 9444000000 --frame-times 8   # a Model 3 set on the PowerPC JIT with its hot-block list, translating on the workers as the player does: the frames over 8 ms of the board model's time, with the JIT's part (docs/hw/model3.md, "Performance")
make m3-eca-case   # Model 3 `eca`'s first case driven from a coin to the hospital by a fixed script (the route's wheel found by running it, the hold-health cheat held): the distance to the hospital, 0 on arrival, and pictures of the arrival in out/scratch/m3-eca-case/ (tools/m3-eca-case.sh; docs/games/eca.md, "Play-through")
make m3-hitch SET=swtrilgy   # a Model 3 set's long frames in a first session (no hot-block list) and a later one, each without and with the JIT's scout, the play-through's script held to 60 frames a second (FRAMES=3400, RUNS=3; docs/jit.md, "The scout"); m3-boot's --pace and --scout by hand
./target/release/remodel --game topskatr --jit --jit-sync --input coin-start run 600000000   # the JIT translating on the thread that needs it, as before the workers (frame times: the hitches it caused)
make state-check          # save state round trip: saved at frame 2000 and resumed must match an uninterrupted run (state hash and audio)
make state-roundtrip      # save state round trips for several sets (topskatr, daytona, srallyc, lastbrnx) saved at frames 700, 1900 and 3300: each must end on the uninterrupted run's state hash
make link-net NET="--host 47890 --nodes 2" GAME=srallyc   # networked link play without a window: this host runs one machine, `NET="--join HOST:PORT"` on the other host (docs/play.md, "Network link play")
make link-browse          # list the network link hosts found on this network (mDNS and broadcast; SECS=3): name, game, players, address, version, whether this machine could join
make link-free-play-test  # free play in linked play (srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, overrevb, von, stcc, skisuprg): a two-node race started with start presses only, on the game's own FREE PLAY coin setting, in link-run and over loopback (docs/play.md, "Free play"); `link-run --free-play`, `link-net --free-play`, the player's `--free-play`
make link-record-test     # the settings records linked play writes against what manxtt, indy500, motoraid, waverunr, sgt24h, overrev, overrevb, von, stcc (and stcca, stccb) and skisuprg save themselves (docs/hw/eeprom-records.md); `remodel --game G link-settings FILE` checks one image
make link-pack-test       # packs in linked play (daytona; GAMES=): the split-screen player's combined hash equals link-run's with a synthetic pack on both views, on one and on none (`--link-pack`), and the picture shows it only where asked (opens a window briefly; docs/play.md, "Link play")
make link-net-test        # two processes over loopback, srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, von, stcc and skisuprg: each host's state hash equals link-run's, under 5% loss and 50 ms jitter too, and under Wi-Fi-like presets (`--faults wifi-busy`: bursts, reordering, stalls, phases), and across mid-session changes of the delay D (scripted, and the Automatic delay on a link paced at the arcade rate, sharp and smooth, under Wi-Fi-like faults within the profile's ceiling: `link-run --delay-at` with the logged schedule); a named host is found by `--browse` over mDNS and joined; leave, kill, settings and desync cases end with a message
make link-sim               # the network link simulator: whole sessions of the real session, delay rule, slip and verdict on a made-up clock and network, a few seconds, no ROMs; the link review's scenarios, which now pass, for both delay profiles (docs/hw/link-board.md section 12.8)
make link-listen            # a listening sample for the network sound trim: two Daytona players on loopback under spiky Wi-Fi faults, one with sound; TRIM=0.03 (3% limit) or 0.01 (old) (docs/play.md, network audio)
make link-slow-redraw-test  # two real players on headless sways, the joiner's then the host's redraws held 50 ms apart: the late machine keeps 90% speed or more (docs/play.md, "Network link play")
make link-boot-matrix       # every link game's boot over loopback in real players (clean, joiner 5 s late, slow redraws, faults on the sharp and the smooth delay profile, 3 and 4 nodes; SCENARIOS="d5 d8 db" adds slow frames and a blocked main thread), judged: link ready frame, speed, verdicts, drops; D, held share and underruns on clean links; D following the lateness and coming back down under faults; into out/scratch/.../link-boot-matrix/boot-matrix-report.md (GAMES=, SCENARIOS=; about an hour for all 11 games)
make link-race-check LOGS="host.log joiner.log"  # a race between real machines judged from their --perf-log files: speed, held share, underruns (logged pauses left out with their edge seconds; any other freeze fails), changes of D against the lateness (sharp: 4 a spike episode), D back at the lobby's D after a calm, no Network lateness verdict while the lateness fits D below the profile's ceiling, each machine's verdicts
make link-judges-test     # the judges of link-boot-matrix and link-race-check on made-up logs (a second; in make check)
make mutants               # the link code's named mutants (tools/mutants.json), each built, then run capped (MEMCAP 4G, 300 s): every one must be caught by a test; MUTANTS="D1b P29" for some (about ten minutes; not in make check)
make link-state-check     # experimental: the same for two linked Daytonas (link-run), saved at 1900, 3100, 3200 and 3300
make link-rate-check      # experimental: a linked Daytona's game logic ticks once a frame, as a single machine's (link-run --changes-from)
make bench-all            # `make bench` for every set in tools/expected-hashes.txt; fails if a set is unchecked (no ROMs: ALLOW_MISSING_ROMS=1 skips them) or a state hash differs
make bench-variants       # the same for every variant in tools/expected-variant-hashes.txt (`--game topskatrj`, `GAME=srallycb`...: the other releases of a title, docs/variants.md) (same rules); kept apart from bench-all
make daytona-wall-check   # Daytona's wall-hit regression: the `wall-throw` tour must leave the car on the course (needs the ROMs; about 15 seconds)
make sky-check            # the sky panorama of Daytona (every version and course) and, with GAMES=all or named (vf2 vf2o vf2a vf2b bel desert fvipers doa doaa lastbrnx lastbrnxj lastbrnxu), of the other games that have one: loaded from the ROM or work RAM, found in the tile map in play, equal to what the game streams (GAMES=, FROM=; `remodel run --sky-log FROM`; needs the ROMs; about 20 minutes for all, a few minutes a game)
make release-tag VERSION=0.8.0   # cut a release (below, "Versions and releases"); DRY_RUN=1 checks without tagging
make geo-check GAME=sgt24h   # native geometrizer beside the chip (2B SHARC, 2C TGP) on a coin-start run, raster streams compared each frame, both timed
make geo-fuzz GAME=sgt24h    # random display lists through the chip's program and the native geometrizer, compared (FUZZ_FRAMES, FUZZ_SEED)
make play                 # the launcher: pick a game (live attract previews, settings, Continue), then play; on the JITs (JIT=0: without them); a Model 3 set plays in the same window, as a Model 2 game does (docs/play.md, "Model 3 sets")
make play GAME=hotd       # straight into a game (Esc or pad Guide or Start+Select menu, F5/F9 quick save/load, F6 steering feel, F7 overlay, F8 photo mode, F11 fullscreen; docs/play.md, "Keys")
make play GAME=srallyc PLAYERS=2   # link play: 2 to 4 linked machines of the game on one split screen, one controller each (keyboard P1, gamepads join with a button press; --players N, the launcher's Link play button; docs/play.md, "Link play")
make play GAME=srallyc PLAYERS=3 PLAY_ARGS="--input coin-start --input2 coin-start --input3 coin-start"   # a scripted run of the link-play seats: --input is every seat's script unless --input2, --input3 or --input4 give that seat its own (docs/play.md, "Link play")
make play GAME=srallyc PLAY_ARGS="--host"   # network link play: host (the lobby shows this machine's address; --net-players N starts by itself; --net-delay sharp|smooth, how the Automatic delay follows the network: sharp, the default, recovers in seconds and stays at 5 or under, smooth covers more and comes down after 30 s); PLAY_ARGS="--join HOST:PORT" on the other machines, or the launcher's Link play, Host or Join a network game (docs/play.md, "Network link play")
make wheel-test            # steering wheel push test (experimental, Linux only): the wheel moves by itself; needed before --wheel-force (docs/wheel-force.md)
make virtual-wheel-test    # wheel force's device tests on a virtual wheel made through uinput (never a real one)
make wheel-rom-test        # wheel force against indy500 and the previews themselves (needs the ROMs)
make wheel-sim             # wheel force on made-up wheels let go, held, reversed and driven, against its limits (docs/force-feedback.md, 9.4)
make wheel-replay LOG=FILE # an --ff-log of indy500 through the mapping and a made-up wheel
make joy-dump              # print every raw event of the connected controllers (wheels and pedals included) with native code and value for JOY_SECS= seconds (default 20), no game and no window (docs/play.md, "Controller check")
make joy-replay DUMP=FILE GAME=daytona  # play with a joy-dump's controllers as if they were connected (docs/play.md, "Wheels, pedals and other devices")
make gun-dump              # a full-screen window that asks for a few shots with each light gun and writes what every mouse-like device sends to gun-dump.txt (GUN_SECS=, default 180; docs/play.md, "Controller check")
make stick-log             # play Daytona with a log of the gamepad's sticks (out/stick-log.csv), and a summary of how noisy each is at rest on quitting (docs/play.md, "Measuring a pad")
make pad-test              # a virtual pad steers and brakes in a Model 2 and a Model 3 racer, unseen: their stick logs must show it (docs/play.md, "Checking a pad reaches the game")
make named-device-test     # a virtual wheel set up once (devices.txt, kind-driving.txt) steers and works both pedals and a button in a Model 2 and a Model 3 racer, unseen (docs/play.md, "Checking a wheel reaches the game")
make steer-feel            # the steering feel table: synthetic stick traces through Direct, Smooth and Arcade on Daytona's wheel (docs/play.md, "Steering feel")
make play PLAY_ARGS=--smooth   # with in-between frames on a display over 60 Hz (a frame more latency)
make play GAME=sgt24h PLAY_ARGS="--run-ahead 3"   # show the game 3 frames ahead: less input lag, 4x the emulation
make play PLAY_ARGS="--bloom 50"   # bloom on the 3D layer's bright parts, 1 to 100 percent (off by default; docs/play.md)
make play PLAY_ARGS="--force-feedback rumble --ff-gain 60"   # controller rumble from the games' force feedback commands (on by default; docs/play.md, "Rumble"; --ff-log FILE for the decoded commands)
make play PLAY_ARGS="--render 67"   # render resolution: the 3D drawn at 67% of the screen and scaled up smoothly (screen, 75, 67, 50; board1, board2, ...: the board's 384 lines times N, scaled up with sharp pixels; docs/play.md)
make play PLAY_ARGS="--temporal on --render 67"   # temporal anti-aliasing, its upscaler drawing at 67% (on alone: full size; --stipple keep; docs/play.md)
make play PLAY_ARGS="--gpu-backend vulkan"   # pick the graphics API (dx12, vulkan, gl, metal; same as the WGPU_BACKEND variable): for a driver that crashes or misbehaves on the default one, mostly on Windows (docs/play.md, "Reporting a problem"); `gpu_backend = gl` in `play-settings.txt` does the same without arguments, and a start that died in the driver saves the API that worked (docs/play.md, "A crash while starting the graphics")
make input-lag            # each game's own input lag: frames from a control to the picture changing
make run-ahead-check      # run-ahead keeps the real state hash and shows the plain run's later frames
make run-ahead-profile GAME=srallyc RUN_AHEAD_FRAMES=1   # host time per shown frame: real frame, copy, frames ahead
make m3-smooth SET=vf3a                 # Model 3 smooth motion (vf3a, srally2, daytona2; SET= one): each picture's in-between as the player makes it, how many placings came from the same node, the costs and a check that what moved lies between its two ends (m3-boot --between 0.5; --between-shots DIR writes some as PNGs)
make m3-link-run SET=scud KEPT0=master.kept KEPT1=slave.kept FRAMES=4600 SHOTS=3500,3800   # Model 3 link play, experimental: two machines of SET, each with a network board, joined by the link hub Model 2's link play uses, in lockstep, the blocks and the leaver's rule from the set's link play entry (KEYS, KEYS0, KEYS1, DELAY, NODES; LINK_OPTS="--at F --watch ADDR,r13+OFF:b --shots-wide 186 --gpu-hud edges --save-kept DIR --leave NODE:F --ghost freeze|mirror|down --ghost-keep A:B --save-at F FILE --load FILE"; docs/model3-link.md, step 3, has the menu keys that set a cabinet MASTER or SLAVE, steps 4 and 5 the leaver and the saves)
make hidden-play SECS=300 M3=1 GAME=scud PLAY_ARGS="--players 2"   # Model 3 link play in the player: N cabinets of a linked set on one screen (--game SET --host PORT / --join HOST:PORT for a network game, through the launcher's lobby); docs/model3-link.md, step 6
make m3-link-test   # Model 3 link play's checks on two scud machines: a race of two saved mid-race and loaded ends on the same hashes (D 1 and 12), and a player leaving mid-race; four of scud, two to four of lemans24 and dirtdvls, and a race of two of each of scuda, scudplus, scudplusa and dayto2pe, in step; about 4 and a half minutes, needs the ROMs
make m3-alone-test  # a new cabinet of a linked racer (SETS="scud daytona2") comes up stand-alone from remodel-play --model3 SET with no --kept: set alone, kept in the data folder, LINK ID SINGLE; headless sway, about 10 s a set, needs the ROMs
make m3-link-net SET=scud KEPT=master.kept NET="--host 47890 --nodes 2 --delay 3"   # Model 3 link play over the network, experimental, headless: one machine of SET here (NET="--join HOST:PORT" on the others), its network board's blocks over UDP in lockstep by link-net's session; KEYS, FRAMES; LINK_OPTS="--dials 80,00,00 --leave-at F --hash-every K --realtime --loss PCT --jitter MS --latency MS --dup PCT --faults SPEC"; prints this node's state hash as m3-link-run does (docs/model3-link.md, "Network, headless")
make m3-link-net-test   # Model 3 network link play over loopback, two processes each of scud, daytona2, srally2, harley, spikeout, lemans24 and dirtdvls (SETS= picks some), then 3 and 4 (NODES=): each node's state hash equals m3-link-run's; for scud also under 5% loss with jitter, and a player leaving mid-race leaves the other on m3-link-run --leave's hash; about a minute and a half, needs the ROMs
make m3-run-ahead RUN_AHEAD_FRAMES=1   # Model 3 run-ahead (vf3a, srally2; SET= one): the frames shown are a plain run's that many on; the game's frame, the copy, the frames ahead, the memory (remodel m3-run-ahead SET --lag c0: a switch's input lag); CHEATS=NAME,.. holds the set's cheats
make m3-ram-search SET=srally2 RAM_ARGS="--at 4400,4460,4520 --rule dec=60,dec=60 --width l"   # Model 3: find a RAM variable by comparing the RAM at frames of a run (the set's play-through keys, or KEYS=; KEPT=, PARENTS=), ram-search's rules, big-endian values (docs/cheats-model3.md)
make m3-ram-show SET=srally2 RAM_ARGS="--at 7000,8600 0x22cf88:l --poke hold-clock@0- --shots 7600 --shot-dir $PWD/out/scratch/held"   # Model 3: values at frames, with a poke held over frames as a cheat holds it and the pictures as frames start (--save-state FILE --save-at F); make m3-ram-values lists or reads the set's named values, make m3-ram-pokes its pokes and cheats (remodel m3-ram SET search|show|trace|values|pokes|run)
make m3-rumble-trace SET=eca AT=1,12000   # Model 3: play a set's RAM and drive board bytes over a run (KEYS=, default its play-through's) through the rumble, and list each bump and how long the motors run (docs/force-feedback.md)
make m3-wheel-trace SET=srally2 AT=1,9000   # Model 3: the same race through wheel force and a made-up wheel: how much force, and which way
make play GAME=topskatr PLAY_ARGS=--perf-log   # slow redraws (what the JITs did) and late ones (where the time went: surface, drawing, event loop, emulation, geometrizer), summaries on leaving the game (docs/play.md, Slowdowns); every 300 draws where a draw's CPU time went and what the renderer holds on the GPU (docs/play.md, "The renderer's time and memory"); every line is stamped with the seconds since start (`[  123.4s]`)
make record GAME=topskatr   # play and record it (START=resume|quick|slotN starts from Continue, the quick save or a slot; the state and any state you load are kept beside it as NAME.start.save, NAME.loadN.save) to out/topskatr/recordings/GAME-YYYYMMDD-HHMMSS.rmrec (RECORD_NAME=, HASH_EVERY=N; --record NAME in the player): the input bytes each frame ran with and a state hash every 600 frames, NAME.perf.log beside it, your EEPROM as NAME.eeprom; player events (menu, settings, window, saves, cheats) as `e` lines; not with run-ahead or link play; your own play, never committed (docs/replay.md)
make replay RECORDING=out/topskatr/recordings/NAME.rmrec   # replay it headless with the same inputs and check every state hash: frames, final hash, speed, ok or diverged (exit 1, naming the frames it went wrong in)
make replay-check   # every recording under out/GAME/recordings/ replayed: the regression check for emulation changes (skipped with a note when there are none)
make replay-live RECORDING=out/topskatr/recordings/NAME.rmrec   # play it back in the real player at real speed on a private headless sway (tools/headless-sway: no window, its own data folder) with --perf-log beside it as NAME.live-STAMP.perf.log; EVENTS=frame (default) or wall times the menu, setting and window events, SWAY_MODE=1920x1080@60Hz, SECS= the time limit; every hash is checked, exit 1 on divergence
tools/headless-sway [-r WxH@HZ] [-t SECONDS] [-s] -- COMMAND   # any command on a private headless sway, in a scratch folder with its own XDG_DATA_HOME, without this machine's gamepads or sound (-s: with sound); sway stopped when it ends
remodel --game topskatr recording from-tour bench --hash 7f0275251269648e --file bench.rmrec   # a tour (or --input SCRIPT --frames N|--steps N) as a recording; `recording to-tour FILE` the other way, `recording info FILE` for its header and counts
make play PLAY_ARGS="--overlay full"   # the performance overlay for this run (off, compact or full; F7 cycles it while playing, Settings, Display, sets and saves it): fps against the game's, speed, present mode, and with full a frame-time graph, a histogram and the audio queue (docs/play.md, "Performance overlay")
make perf-log GAME=topskatr SECS=60   # the same from power-on with the coin-start input for 60 s; the lines are also written to <data>/perf/GAME-YYYYMMDD-HHMMSS.log (the last 20 kept; --perf-log FILE picks the file; PERF_LOG=FILE)
make play PLAY_ARGS="--vrr on --fullscreen"   # variable refresh (G-Sync, FreeSync): the game on its exact clock, one present per game frame so the display follows it; for this run, Settings, Display, saves it (docs/play.md, "Variable refresh"); the overlay and `--perf-log`'s status line (its `fps` is the present rate) show the present rate
make play PLAY_ARGS="--present mailbox --perf-log"   # the present mode (fifo, mailbox, immediate, auto; same as REMODEL_PRESENT, the flag wins): fifo waits for the compositor, mailbox does not, which tells a stalling compositor from a slow GPU (docs/play.md, Slowdowns)
make play GAME=vf2 PLAY_ARGS="--no-overlap"   # draw on the main thread after each frame instead of on the draw thread alongside the next (for comparison; docs/play.md, The frame loop)
make draw-overlap-check GAME=vf2   # the player with and without its draw thread (opens a window): same state hash, same picture for every frame both drew (--frame-log; DRAW_CHECK_FRAMES, DRAW_CHECK_OPTS)
make play PLAY_ARGS="--photo-history 30"   # photo mode (F8, docs/photo-mode.md) with a 30 s time scrub (default 10; 0: none); --photo-dir DIR for where photos go
make play GAME=stcc PLAY_ARGS='--input coin-start --frames 3000 --photo "2800:back=60,orbit=30,dof=1,res=4k"'   # a scripted photo session (keys in docs/photo-mode.md, "Scripted")
make camera-scan GAME=srallyc CAMERA_FRAME=3000 CAMERA_GAP=20   # a spike for photo mode's true camera: rotations in the i960's RAM that turned as the scenery says the camera did (docs/photo-mode.md, A true camera)
make photo-check GAME=stcc   # photo mode leaves the game alone (opens a window): the same state hash with and without a photo session, and photo mode's machine holds the game's frame (PHOTO_CHECK_FRAMES, PHOTO_CHECK_SPEC, PHOTO_CHECK_OPTS; RECOMP=1)
make install-desktop RECOMP=1   # reModel in the desktop's app menu, running this checkout's player
make uninstall-desktop    # remove that app-menu entry and its icon
make smooth-frames GAME=doa    # coin-start run drawing in-between frames beside the real ones -> out/doa/frames
make web RECOMP=1         # browser build -> out/web: game list, a page and module per game (WebGPU; serve over HTTPS, docs/web.md); missing screenshots made JOBS at a time (default 3)
make settings-stress     # hunt for lock-ups: the player changes picture settings, styles, window size, fullscreen and the menu every 250 ms in each of six games for a minute, a watchdog calls a run that stops changing a hang and keeps every thread's stack (GAMES, SEEDS, SECS, MS; docs/play.md, "Settings stress")
make site-shots           # the promo website's screenshots, from your ROMs with default settings -> out/site-shots (site/README.md)
make site-serve           # assemble the website (site/ + posters + screenshots) into out/site and serve it on http://127.0.0.1:8800
make site-deploy          # publish it: out/site force-pushed as the single commit of origin's gh-pages branch (DRY_RUN=1: don't push)
make dist                 # player to hand out (interpreter and JIT, no recompiled code, no ROMs) -> out/dist/remodel-VERSION-TARGET.tar.gz (.zip on Windows; DIST_TARGET= another target)
make app                  # macOS: universal reModel.app, ad-hoc signed, in a .dmg and a .zip (with recomplauncher.json) -> out/dist/remodel-VERSION-macos-universal.dmg, .zip
make appimage             # Linux x86_64: the player as an AppImage (pinned appimagetool, fetched once into out/tools) -> out/dist/remodel-VERSION-linux-x86_64.AppImage
make look-baseline         # the picture set of every game in rom/ into out/look-baseline (the baseline for look-diff; BASE=COMMIT for another commit; "Picture regression baseline" below)
make look-diff             # render it again and list the games whose pictures moved, with sheets in out/look-baseline/diff (always exits 0)
make launcher-json        # rewrite recomplauncher.json's games (a tile for each title, from romset) and their saves; `make test` fails while it is stale
make launcher-check       # validate recomplauncher.json against RecompLauncher's schema (SCHEMA=FILE, else fetched; pip install jsonschema)
make capture              # save renderer inputs from a run into a race -> out/topskatr/capture
make gpu-check            # draw them on the software and GPU rasterisers, time and compare (GPU_OPTS="--aa 4 --depth": with them on; "--bloom 50": bloom at 50% on the GPU frames, which the software renderer has none of, so the comparison then includes it; the cost table always adds bloom columns, at --bloom's strength or 50)
make look-render           # draw captured frames without and with a look (LOOK=comic or a look.txt, PACK=, LOOK_SET="outline_weight=3 toon_steps=2"; LOOK_OPTS="--overlay miss" with PACK= paints textured polygons with no pack image magenta; docs/texture-packs.md, "Looks" and "Draw rules and overlays")
make scene-make GAME=topskatr   # named scenes (docs/uplift-studio.md, "Scenes"): run each recipe once and keep its capture, state and hash in out/GAME/scenes (needs the ROM); make scene-list shows them, make scene-verify runs the recipes again and flags drift (exit 1)
make scene-probe GAME=topskatr SCENE=p13-sel-keith AT=95,95,40,16 PACK=out/topskatr/texpack   # what draws those game pixels (496x384), top to bottom: 2D plane, tile cell, tile_KEY, region; 3D texture key, palette variant, polygon; and which pack file supplies each (docs/texture-packs.md, "Probing a pixel"); no GPU, no ROM; PROJECT=DIR takes the scenes and pack/ of a studio project; --json for the full answer
make scene-render GAME=topskatr SCENE=race-course PACK=out/topskatr/texpack SCENE_OPTS="--against original --crop 0,0,248,192 --json"   # CAMERA="orbit=30,tilt=-8" sees the scene from another camera (photo mode's words, from the scene's display.bin; scenes made before it need scene-make SCENE_OPTS=--replace)   # --overlay miss: textured polygons with no pack image in magenta, with miss_share and miss_pixels in --json   # draw a scene from its capture in about 2 s: no boot, ROM, build or lock; every scene command's --json answer has ok, code, error, data, warnings, next and exits 0 done, 1 check failed, 2 bad request, 3 missing, 4 internal
make play GAME=topskatr PLAY_ARGS="--scene race-course --texture-pack DIR"   # start the player at a scene made with scene-make (a save state's way in), the pack watched: write a PNG in DIR and that image swaps in under 0.2 s (docs/play.md)
make scene-check          # the scene acceptance test on topskatr and vf2: make, verify, render against the original, time it (needs the ROMs and a GPU)
make serve GAME=topskatr   # the live-session server on a socket, out/serve/GAME.sock (an MCP client starts it over stdin/stdout itself; docs/uplift-studio.md, "Live sessions"); `remodel call session.open`, `session.step frames=60 inputs=start`, `session.render` ... run its verbs
make moves-learn MOVES_OPTS="--tours out/topskatr/tours/novice-full.txt out/topskatr/tours/expert-full.txt --out out/topskatr/moves.txt"   # learn a game's moves (recurring input spans and what each does) from recordings, written as a move table; `session.moves` and `session.step move=NAME` use it (docs/uplift-studio.md, "Moves")
make spine-index SPINE=novice-full SPINE_OPTS="--tours out/topskatr/tours/novice-full.txt"   # a recording (a tour from power-on) opens fast at any frame and can be searched: a machine state every 600 frames and the named values every 30, in out/GAME/spines/LABEL; then make spine-where SPINE=... SPINE_OPTS="--near pos-x=12 --near pos-z=-4000" or "--where screen=7" says which tour:LABEL@FRAME to open (docs/uplift-studio.md, "Spines")
make serve-check          # the server acceptance test: an MCP client opens a session, steps a scene's recipe to its hash, marks/restores, exports a tour that replays to the same hash, reads, renders (needs the ROM, a GPU for the picture); MEASURE=1 prints speeds and memory
make gpu-check PACK=out/topskatr/texpack-4x GPU_OPTS="--tex-filter mip"   # the same with a texture pack on both renderers (docs/texture-packs.md)
make gpu-check PACK=DIR GPU_OPTS="--materials --shading pixel"   # also draw the pack's normal maps, GPU against software, from captures with light.bin (made with --geo native); counts and memory per frame; --light instead of --materials for the frame to compare with
# `run --texture-pack DIR --materials --geo native` snapshots draw its normal maps in software (a line per snapshot: polygons with a lamp, with a material, pixels changed)
make pack-check PACK=DIR LIGHT_IN=out/scratch/lighting/topskatr/capture GPU_OPTS="--materials --shading pixel"   # also the pack without and with its maps, on captures with light.bin (make lighting-capture): FRAME-mat-off/-mat-on (GPU), -mat-sw (software), -mat-diff (off | on | x8), -mat-cover (green applied, orange no lamp, red degenerate frame, grey none); share of pixels with a material and a lamp, mean and largest change, frame mean (flagged over 2 levels), GPU against software, ms, memory; PROBE=X,Y@FRAME explains a pixel
# --materials also records the side channel (as --light), so compare its snapshots with a run with --light, not a bare one: without either, vertex and pixel shading have no side channel and draw from the stream's lumas
make materials-identity PACK=DIR   # the pack with every normal map made flat must draw with --materials exactly as with --light, under both rules, in flat, vertex, pixel and mipmapped pixel shading (coin-start snapshots, JOBS runs at a time, default 3; MAT_STEPS, MAT_SNAP), and on the GPU (gpu-check and temporal-probe of captures; MAT_GPU_SNAP)
# `--table-black on|off` (snapshots, the player; default on): take the floor off the 3D colours where the game's tables are a clean ramp over one (vf2, fvipers); off draws the tables as they are (docs/hw/model2.md, 6.1)
# `--side-panels on|off` (the player; default on): off leaves out the panels beside bel's own border, which makes it 4:3 unless a shape is chosen (docs/play.md, "Side panels")
# `--trigger-flash on|off` (snapshots and captures, the player; default on): off leaves out the white frame vcop, vcop2 and hotd show on a shot (docs/games/vcop.md, "The trigger flash"); the game runs the same
# `--materials-relief off|S` with --materials: how a normal map changes brightness: relief at strength S (default 2, 0.1 to 8; relative to how the flat surface is drawn, so it shows on fully lit scenery too; a quarter to 4 times) or off, the faithful rule (the map's normal in the game's own lighting sum)
make pack-check PACK=out/topskatr/texpack-4x   # draw them with the pack on the GPU unfiltered, mipmapped and 16x, in software and as a supersampled reference; compare -> out/topskatr/pack-check
make tile-check PACK=out/topskatr/texpack-4x   # the pack's tile images live on the GPU against the software snapshots' (1080p 16:9) -> out/topskatr/tile-check
make studio-init STUDIO=out/topskatr/studio/demo STUDIO_ARGS="--game topskatr --map out/topskatr/texmap"   # the uplift studio (docs/uplift-studio.md): a project of plain files
make studio-select STUDIO=... STUDIO_ARGS="--key 3356,3455 --category ground --reason 'track'"           # also --group, --surface, --frame F --region X,Y,W,H (make studio-region lists a region)
make studio-style STUDIO=... STUDIO_ARGS="--recipe recipes.txt --category ground"                         # local style processor: palette, despeckle, ink, halftone, wrap-aware
make studio-draft STUDIO=... STUDIO_ARGS="--brief briefs/b.md --group 4 --jobs 3"                         # batch generation through an external command (default Codex), resumable
make studio-artworks / studio-bake STUDIO=... STUDIO_ARGS="--all"   # the artworks (one surface key, many colourings) and one art_ image baked to every colouring through the colour ramps, or drawn as it is (docs/uplift-studio.md, "Artworks")
make studio-variants / studio-text / studio-seam / studio-status / studio-approve / studio-pack          # surface variants, text to tiles, seam check, status counts, approve drafts, build and lint pack/
make studio-region-capture STUDIO=... STUDIO_ARGS="logo --capture-dir out/topskatr/capture --frame 2100 --region 336,280,332,96"   # a 2D region override: tile layout and the original to redraw (the pack draws an image over the tiles' rectangle, wherever it scrolls to); make studio-regions lists them
make project-init STUDIO=out/GAME/studio/NAME PROJECT_ARGS="--from-studio OLD_WORKSPACE --approver lead"   # a workspace as a project that survives hand-over: assets.tsv, log.tsv, provenance/, hashes of what is approved, no private binaries or scratch (needs REMODEL_ACTOR; docs/uplift-studio.md, "Projects")
make project-status STUDIO=...   # counts by status, what waits, stale and rejected, the log; make project-approve STUDIO=... PROJECT_ARGS="NAME.. | --category C [--override 'REASON']" approves checked drafts after the asset gates
make pack-build STUDIO=...   # the pack to ship from the approved images, with the project's version, author, licence and look.txt; make pack-resolve PACKS="TOP BELOW" says which stacked pack wins each asset and what the stack costs
make asset-check STUDIO=... ASSET="tex_..._64x64"   # the asset gates on one image in under a second: file, alpha, stale (errors), seam, changed, noise (warnings), each with its number and limit; ASSET=--all for every image (docs/uplift-studio.md, "Gates")
make asset-bundle STUDIO=... ASSET=NAME   # an agent's whole briefing for one asset in cache/bundles/NAME/: bundle.json (identity, colourings and ramps, size, wrap, where it shows, status, gates), the original, a mask of the texels that ever show, two context crops; make asset-show is the same answer with no pictures; no ROM, no GPU (docs/uplift-studio.md, "Context bundles")
make pack-gates STUDIO=... GATE_ARGS="--release"      # every gate level on the project's pack/: asset gates, lint, budget, known, selected, scene coverage; writes STUDIO/reports/DATE-VERSION/ (report.json, gates.tsv, report.md); exit 1 at an error; `remodel pack-flicker LOG --limit PX` is the clip gate
make studio-compare STUDIO=... SCENES=all   # the same before and after from the project's named scenes in seconds, with no run (make scene-make first)
make studio-compare STUDIO=... STUDIO_ARGS="--run-args '--height 1080 --aspect 16:9'"                    # the game with and without the pack: side-by-side sheets in STUDIO/compare (remodel --out DIR run: frames and eeprom elsewhere than out/GAME)
make catalogue INPUT=coin-start LABEL=race   # observe a scripted run into out/GAME/catalogue (every distinct texture, tile, 2D layout and object, and the texture RAM loads), then the report and viewer; sessions add up (docs/uplift-studio.md, "Catalogue")
make catalogue-runs RUNS=FILE               # a file of runs (LABEL|STEPS|INPUT per line): attract, courses, characters, menus; each one session
make catalogue-report / catalogue-viewer    # coverage, new since last time, screens, loaded vs drawn -> report.txt; index.html: the gallery by kind and screen, where each entry appears
make catalogue-glyphs INPUT=coin-start      # which tile shows which digit, from the changing tile layer -> out/GAME/catalogue/glyphs/glyphs.tsv (remodel catalogue glyphs --counts down: again from the trace)
remodel catalogue merge SRC | export-map | captures | tsv   # merge another catalogue in; the catalogue as a studio map (studio init --map catalogue=DIR); tile data for studio region-capture; one row per entry
make tour-list / tour-run / coverage            # a game's tours (named input scripts from power-on) run with the polygon and texture ROM read maps on, and how much of each ROM they have read, by region, with the unread stretches by address (docs/uplift-studio.md, "Tours and coverage"); TOUR=name, TOUR_OPTS="--tours FILE --json", COVERAGE_OPTS="--top N --json"
make coverage-check                             # acceptance test: the bench tour's state hash with maps on equals the bench's, a tour run twice writes the same map, the answers have the six envelope fields
make tour-record GAME=topskatr TOUR_FILE=FILE   # play and write what you played as a tour line (remodel-play --record-tour FILE; from power-on, exact: it replays to the same state hash)
make ram-search GAME=topskatr TOUR=T RAM_ARGS="--at F1,F2,F3 --rule dec=300,dec=120 --width w"   # find a work-RAM variable by comparing RAM at frames of a tour (rules same, diff, inc[=N], dec[=N], eq/ne/lt/gt=V); make ram-values lists the game's named values, or with RAM_ARGS="--at F1,F2" reads them at those frames; make ram-pokes lists the game's pokes (poke=NAME@from-to in a tour holds one; never applied otherwise)
make crawl GAME=topskatr FROM=coin-start@1300 CRAWL_MINUTES=10   # explore menus from a point in a tour: tries from saved states, keeps what reads polygon or texture ROM no tour map had, writes branch tours to out/GAME/crawl/crawl.txt (CRAWL_TRIES=N, CRAWL_OPTS="--seed N --poke NAME"); make crawl-verify replays the deepest branches with tour run and compares state hashes (docs/uplift-studio.md, "The crawler")
remodel [--game G] tour list | tour run NAME|--all | coverage | ram search|show|pokes | crawl | crawl verify   # the same by hand; --json prints one {ok, code, error, data, warnings, next} object, exit 0 done, 2 bad request, 3 missing (no map yet)
make texmap                 # which texture is where: the captured frames drawn with an ID image, texel positions, contact sheet and inventory per frame, groups of textures that belong together, and a static viewer -> out/topskatr/texmap/index.html (CAPTURE=DIR, VIEW=, TEXMAP_OPTS="--every N --viewer-frames N --group-cap N"; docs/texture-packs.md, "Texture map")
make pack-identity PACK=out/topskatr/texdump   # a pack of the dump itself must draw the captured frames as without one (no PACK: each frame's own textures); splits the differing pixels by cause and fails a frame over 0.003% one-texel/other-polygon pixels, not on filter order (up to 5%) -> out/topskatr/pack-identity
                          # known open item: it exits non-zero on topskatr and sgt24h, where single frames go over the 1% per-frame limit though the means are within it
make depth-check          # draw them on the GPU with the depth buffer off and on, picture the differences -> out/topskatr/depth-check
make depth-check PROBE="672,666@3600" AGAINST=DIR   # follow a pixel through the depth buffer; compare depth-on with an earlier run's (docs/enhancements.md)
make flicker-check GAME=srallyc SEQ_FROM=2850 SEQ_FRAMES=490   # what flickers in consecutive frames, polygon by polygon, and why (FLICKER_OPTS="--moving", "--pops", "--decals", "--rule f24-new", "--against f24-new"; docs/hw/geometrizer.md 4.6-4.8)
make lighting-check       # smooth shading (vertex; GPU_OPTS="--shading pixel": per pixel; add "--shading-fine on" for finer levels, K; "--shading-balance off" without the brightness balance, -nobal, C report-only) on the captured frames: invariants, flat | vertex or pixel | differences and layer pictures -> out/scratch/lighting/topskatr (LIGHT_OPTS="--crease 30 --probe X,Y@F --bench"; GPU_OPTS="--shading vertex" turns it on in gpu-check, depth-check, pack-check; LIGHT_IN=DIR: a lighting-capture, checked with its side channel)
make lighting-capture     # every 300th frame of a native coin-start run with smooth shading's side channel (light.bin, scan.bin) -> out/scratch/lighting/topskatr/capture, and the side channel's self-check over every frame (LIGHT_CAPTURE=DIR)
make spec-stats           # how much specular highlight the game casts, on a lighting-capture (no GPU): textured polygons with a specular term, pixels it brightens by 1 and 4 levels or more, frame | flat term | smooth term pictures -> out/scratch/lighting/topskatr/spec (LIGHT_IN=DIR, LIGHT_OPTS="--every N")
make temporal-probe GPU_OPTS="--temporal 67"   # the GPU's temporal path on the captured frames: the first frame at 100% (stipple keep) must equal the frame with it off, byte for byte; jittered, blend and keep pictures -> out/scratch/temporal-probe/topskatr (default --temporal taa)
./target/release/remodel --game sgt24h --input coin-start temporal-probe live 3000 6 DIR   # live run: the motion vectors from smooth motion, per frame
make temporal-capture GAME=sgt24h SEQ_FROM=2850   # SEQ_FRAMES (300) consecutive frames with their motion data -> out/scratch/temporal/sgt24h/seq (TEMPORAL_SEQ; native geometrizer; INPUT, default coin-start; STATE=FILE to start from a save state; about 0.3 MB a frame)
make temporal-check GAME=sgt24h   # motion vectors (CPU and the GPU's velocity target), then plain, MSAA 4x, TAA and 67%/50% upscaled frames through the sequence against supersampled references (software and the GPU's own), with frame-to-frame change and a still frame -> SEQ/check (report.txt, pictures); fails if the vectors miss or temporal loses to plain/naive (default 1080p 16:9, every 10th frame sampled after a 16-frame warm-up)
make temporal-check GAME=sgt24h TEMPORAL_OPTS="--every 20 --gpu-only --crop 800,400,200,120 --at 3001,3002 --ref-cache DIR --tune fast=0.5"   # every 20th frame; GPU columns only; enlarged crops (gref off msaa4 taa / up67 up50 naive67 naive50, and each column's mean difference from gref inside the crop over the sampled frames in the report); frames 3001 and 3002 sampled too; references kept between runs; resolve constants (gpu::TemporalTuning) for tuning (--no-gpu: CPU half only; --height/--aspect/--hud: another view)
make temporal-check GAME=sgt24h TEMPORAL_OPTS="--inspect --tune cubic=0.5,sharpen=0.3"   # also the error above the plain frame (TAA) or naive (67%/50%) split by the resolve's rule and by whether the clip moved the history, with FRAME-COL-rules.png and FRAME-COL-excess.png (red worse, green better); here with Catmull-Rom history resampling and the optional sharpening (both off the defaults). The report also scores texture interiors ("inside polygons") and their sharpness ("detail": 1 as sharp as the reference, below 1 softer)
make temporal-check GAME=sgt24h TEMPORAL_OPTS="--dump 770,842,16,4"   # the resolve's decisions per pixel in that rectangle on every frame (rules, whether a thin polygon's motion was taken, this frame's share, clip, trust, motion, the colours and the history written, the nearest sample and whether it is on a thin polygon) -> SEQ/check/dump.txt; a fifth number, 67 or 50, dumps that column instead of TAA
./target/release/remodel --game sgt24h --depth temporal-check SEQ   # with the depth buffer in every GPU column and the reference (--depth goes before the command)
./target/release/remodel --game sgt24h [--height 2160] temporal-check SEQ --bench 30   # GPU time a frame: plain, MSAA 4x, TAA, 67%, 50%, and the temporal targets' memory
make lockstep RECOMP=1    # recompiled vs interpreted i960 (and 2B SHARCs), block by block, until they differ
make jit-lockstep GAME=srallyc   # the i960 JIT vs the interpreter, by blocks, chains of them and whole frames, through a coin-start run (JIT_STEPS, default 300M)
make jit-copro-lockstep GAME=vf2 # the copro JITs (MB86234, MB86235) vs their interpreters, run by run, through a coin-start run
make jit-test                    # the JITs' unit tests: hand-made and random programs on each JIT and its interpreter
make music                # after a `run` into a race: the music board's music -> out/topskatr/music.wav (GAME=stcc too)
make soundtrack-import SRC=~/my-mix SOUNDTRACK=my-mix   # your own music (ffmpeg converts)
make music SOUNDTRACK=my-mix      # same, with your tracks -> out/topskatr/music-my-mix.wav
```

Custom soundtracks, their `tracks.txt` format and how the game still drives
them are described in `docs/mods.md`.

One debugging command has no `make` target:
`remodel --game ID geo-trace-words WORD...` boots the Model 2C geometrizer
program the last `run` captured (`out/GAME/geo.bin`) on the MB86235
interpreter, raises and drops its flag 0, feeds the hex WORDs into its
input FIFO, and prints the next 60 instructions with the AA0, AA1, AA3,
AR0 and AR1 registers and the FIFO's length after each, to follow how the
program reads a command.

`make bench` prints a hash of all RAM and the last rasteriser stream, and
an `idle skip` line: how many of the instructions the game's idle loops
were fast-forwarded through (`docs/idle-skip.md`). Skipping is exact, so
`--no-idle-skip` (an option of every `remodel` command, and of
`remodel-play`), which runs every pass of those loops, gives the same
hash, more slowly: `./target/release/remodel --game srallyc --no-idle-skip
--input coin-start run 600000000`. `m3-boot` skips its games' waits the
same way and prints its own state hash and `idle skip` line.

The hash covers all RAM and the last rasteriser stream. A change
meant only to make things faster must leave it unchanged. The hash depends on
`out/GAME/eeprom.bin`, which `run` creates on first boot: a run in a
directory where an earlier run left one loads it (`eeprom loaded` in the
output) and boots differently, so compare runs from the same starting
EEPROM (an empty working directory for a fresh one). For example a
600M-step `topskatr` coin-start run gives `7f0275251269648e` (ip 0x48210)
from a fresh EEPROM and `400275251269648e` (ip 0x48218) when repeated in the
same directory. The geometrizer's thread doesn't change the hash: it runs
each frame on its own copy of the inputs and nothing reads its results
before `sync()`, so the default run and `--single-thread` agree.

Every target takes `GAME=<set>` for any of the thirty-four games (`make games`
lists them; the sets are in the README's table and [games/](games/README.md)),
e.g. `make play GAME=stcc`, `make capture GAME=skisuprg`. `GAME=overrevb` is
Over Rev's Model 2B version, its chips in `overrev.zip` as MAME merges them.
The exceptions: `make assets` is `topskatr`'s; `make music` needs a music
board (`topskatr`'s DSB2 or `stcc`'s DSB1); `make tgp-disasm` and
`make tgp-check` are for the Model 2A game (`srallyc`), `make geo-check` and
`make geo-fuzz` for the 2B and 2C games with a native geometrizer.

Variables: `GAME` (manifest id, default `topskatr`), `ROM` (chip directory,
default `rom`), `OUT` (default `out/GAME`), `ADDR`, `COUNT`, `STEPS`, and the
per-target ones `make help` lists (`VIEW`, `PACK`, `GPU_OPTS`, `PLAY_ARGS`,
...). The `Makefile` is the supported interface for humans and agents alike;
`make help` is always current.

**GPU tests.** Some unit tests need a GPU. `make check GPU_TESTS=0`
skips them (they return early, as on a machine without one, and the check
prints that it is incomplete), for when the card's memory is taken by other
programs; run them before pushing a change.

**Memory cap.** Every `remodel` and `remodel-play` run the Makefile starts
goes through `tools/capped`: on Linux with a systemd user session it runs in
its own scope with `MemoryMax=$MEMCAP` (default `8G`) and no swap, so a
runaway run is killed alone rather than the kernel's out-of-memory killer
picking something else on the machine. `MEMCAP=16G` raises it for one
command, `MEMCAP=` turns it off. On macOS a watcher (`tools/capped-mac.py`) looks at the run's
memory ten times a second and kills it past the cap; on Windows runs aren't
capped. For a direct run: `tools/capped target/release/remodel ...`.

## ROM folder layouts

`--rom` (the player's ROM folder setting) names a folder of sets "as MAME
keeps them", but a chip is found by what it is, not by what it is called.
The loader takes each chip of a game by its SHA-1 (the manifest's), looking
first where the chip's name says (`<set>/NAME`, `<set>.zip`, then the
parent's, then loose in the folder) and, if that holds nothing or another
dump, in every file and zip member under the folder (subfolders down to four
levels; zips are indexed by their member list, only the members of the right
size are read). So merged, split and non-merged sets, a zip under any name, loose
chips in any folders and renamed members all work, and the launcher lists a
game when files with every chip's SHA-1 are anywhere in the folder.

- A chip found by name that is not the known-good dump is named: the player
  prints `warning: CHIP: FILE has sha1 X, not the known-good Y, and no file
  in ROM_FOLDER has it; using it anyway` once and plays (as before); `verify`
  and `scan` (checks on) fail with the same facts. If the right dump is
  anywhere else in the folder it is used and nothing is said.
- A manifest chip without a SHA-1 is taken by name only.
- Zips over 128 MB (an emulator's download bundling whole sets) are not
  searched.
- A Model 3 set is found by name only (`SET.zip` or `SET.7z` in the folder
  or its `model3/`), and its chips by size and CRC-32 (its list has no
  SHA-1): in its own zip and those it borrows from, then in the zips of the
  other sets of its title, so a zip named for another version of the game
  works as it is (another dump's `vf3.zip` holding `vf3d`'s program,
  its `scud.zip` holding `scuda`'s; docs/hw/model3.md, "Other dumps
  of the sets").
- Hashes are cached, so a start does not decompress the folder again: in
  `$XDG_CACHE_HOME/remodel/rom-sha1.tsv` (`~/.cache/remodel/` by default),
  keyed by path, size and modification time (and a zip member's CRC-32).
  `REMODEL_ROM_CACHE=FILE` puts it elsewhere, `REMODEL_ROM_CACHE=off` keeps
  it in memory. It is only a speed-up: delete it any time. A cached hash for
  a zip member is shared with other members of the same CRC-32 and size; a
  chip picked by content is read and hashed again before it is used.
- The folder's index is cached too (a folder with thousands of archives took
  tens of seconds to start when a game was not found under its set name,
  #53): `rom-sha1.tsv.index` beside the hash cache lists each zip's or 7z's
  members (name, size, CRC-32), keyed by the archive's path, size and
  modification time, with a format version. A start opens only the archives
  that are new or changed. A file of another version, or one that is damaged
  in any line (or cut off before its last newline), is ignored and the folder
  is scanned as before; delete it any time. An archive that fails to open is
  not remembered (it is tried again next start), and the keys are absolute
  paths, so a relative ROM folder shares them. A chip whose directory CRC-32
  is not the manifest's is no longer unpacked and hashed to see whether it
  matches. The launcher scans on a thread of its own and shows its progress
  (`--game`, `--frames`, `--nav` and a replay scan before the window opens),
  and logs `scan: N sets in T`. The folder is walked only when a game is not
  there by name; a scan stopped part way keeps the archives it read.

## Picture regression baseline

`make check`'s GPU tests compare renderers with each other, not a picture
with last week's, so a change to how colours, tiles or polygons are drawn can
move several games' pictures and pass (the colour-table fix of issue #44 did).
Two targets answer "did this change any game's picture?" in a few minutes:

```sh
make look-baseline            # before the change: the picture set of every game in rom/ -> out/look-baseline/
make look-diff                # after it: render again, list what moved, write sheets to out/look-baseline/diff/
make look-baseline BASE=COMMIT   # the baseline of another commit (built in a throwaway worktree under out/scratch/look-base/)
make look-baseline GAMES="srallyc stcc" LOOK_JOBS=4   # only some games, 4 renders at once (look-diff renders the baseline's games)
```

The set is four pictures a game from the CLI's `shot`: the manifest's attract
frame with no input, and frames 1200, 2000 and 3000 of the game's
`coin-start` script (credit, then what the game shows by then: menus, a race,
a fight, with their HUDs and tiles). They are the software renderer's at the
board's native 496x384 with the default picture settings, from power-on with
no EEPROM read or kept, so they do not depend on earlier runs or saves. A baseline
picture is rendered twice, and in a diff so is each that differs from the
baseline's; one that differs between the two (none found so far) is
marked unstable in `manifest.tsv` and left out of the comparison. The manifest
holds the game, picture, frame, input, settings, commit (a `+dirty` suffix for
uncommitted changes) and SHA-256 of each PNG. The pictures are made from your
ROMs and stay in `out/`, git-ignored; never commit them. A game with no ROM set
is skipped with a note.

`look-diff` re-renders into `out/look-baseline/now/`, skips pictures with the
same hash, and for the others prints the pixels that moved (a channel off by
more than 8), the pixels that differ at all, the largest and the mean
difference, sorted by how much moved, and ends with "no pictures changed" or
"N pictures in M games changed". Each changed picture gets a sheet
`diff/GAME-PICTURE.png` (baseline, now, difference times 8 with any difference
at least dim), and `diff/overview.png` shows them as rows at half size. It
always exits 0: a review aid, not a gate. It sees what the software renderer
draws from the machine's state, so changes that only touch the GPU renderer, the
player or the menus need `make gpu-check` and a look at the player. The
renders take an `emulate` lock slot and run `LOOK_JOBS` (default 8) at once.

Run `make look-diff` before pushing a change to the renderer, the colour or
palette code, the tile or sky layers, the geometrizers or the game
manifests, and say in the commit which games it moved on purpose; an
intended change gets a fresh `make look-baseline` after it.

## Performance check

```sh
make perf-check                                  # or, with only the player's program:
remodel-play --perf-check --rom /path/to/roms
```

Runs by itself for 7 to 8 minutes and leaves one text file,
`remodel-perf-check-DATE.txt`, in the folder it was started from: the file
to send back. Start it, leave the machine alone (no other windows over the
game; on a laptop, plugged in) and wait for `Done`. The games open and
close fullscreen by themselves, without sound.

What it does, the player running itself:

- Without a window, for two of the games: the same 24 frames drawn at each
  picture setting, at 720p to 2160p, at the lower 3D resolutions (75%, 50%,
  the board's own lines) and with each preset: the GPU's time (by pass where
  it has timestamp queries; the whole frame by the clock otherwise, as on
  Apple GPUs), the CPU's, and how long the GPU pipelines take to build,
  both new to the driver and known to it.
- In the player, 40 seconds each with vsync: three games (one for each kind
  of board, the first found in the ROM folder of Daytona USA, Virtua Fighter
  2, ...; Fighting Vipers, Zero Gunner, ...; Top Skater, The House of the
  Dead, ...) at the default settings, the first once more (its code
  translated before), at 67% and 50% 3D resolution and with Smooth modern's
  settings. Each with `--perf-log`: the backend, the present mode, the
  display's rate, late redraws by cause and the worst ones, the slowest
  frames with the code translated in them, the pipelines built.

The games run in data folders of their own in the system's temporary
folder (`TMPDIR` on Linux and macOS moves it): with `make perf-check` or
`--rom`, your settings, saves and EEPROMs are neither read nor changed. A
direct `remodel-play --perf-check` without `--rom` reads your saved settings
for the ROM folder, and only that. The
file has no names and no paths, and nothing from the ROMs. A check that is
stopped early leaves what it had found by then.

Options: `PERF_FILE=` the file, `PERF_ARGS="--secs 20"` the seconds a game
is played, `--games daytona,fvipers` which ones, `--no-sweep` only the
games, `--windowed`. To compare two builds, `AGAINST=/path/to/the/other/remodel-play`
(`--against`): each game is played 20 seconds with one build and then the
other, with the default settings and Smooth modern's, about as long in all.
The other build needs nothing new in it (any from 0.19 has the
`--perf-log` this reads).

Tried on Linux only (Vulkan, an NVIDIA and an Intel integrated GPU).
Nothing in it is Linux's own (no shell, Python or `tools/` script takes part
but `make`'s), but it has not been run on macOS or Windows yet.

## Shared machine: locks, worktrees, a pinned binary

Several agents (or an agent and a person) share one machine. `tools/lock`
gives each kind of shared resource its own lock, so work that needs
different things does not queue:

| Class | At once | Taken by |
|---|---|---|
| `build` | 1 | `make build`, `release`, `lint`, `web-check`, `recomp`, `agent-bin`: memory and the cargo target directory |
| `test` | 1 | `make test` and `check`, `jit-test`, `sharc-test`, ...: the GPU tests and long runs (with `build`) |
| `render` | 3 | the GPU render targets (`look-render`, `gpu-check`, `pack-check`, `depth-check`, `lighting-check`, `temporal-probe`) |
| `emulate` | 3 | `look-baseline` and `look-diff` (CPU renders of every game, several at once); other callers that want it (`tools/lock emulate -- ...`) |

`tools/lock CLASS[,CLASS] [--wait SECS] -- COMMAND` runs the command holding
a slot (a class already held by an ancestor is not taken again, so targets
nest); `tools/lock status [--json]` lists holders (process, how long, the
command) and waiters; `make lock-status` is the same. `--wait` (make:
`LOCK_WAIT`, default 1800) bounds the wait: it gives up with exit code 3
and names the holder. A holder that dies releases its lock by itself, the
locks being `flock(2)` files in `out/locks/` of the main checkout (shared by
its worktrees; `REMODEL_LOCK_DIR` moves them; `REMODEL_LOCK_<CLASS>_SLOTS`
sets a class's slots). Not set up for macOS or Windows: a released build has
no locks to take.

Until nobody types it any more, `flock out/heavy.lock COMMAND` is honoured:
`build` and `test` also take `out/heavy.lock` (first, so the order is always
heavy, build, test) unless a process above has it already, so
`flock out/heavy.lock make check` does not deadlock on itself, and a hand-typed
holder shows in `status` as "by hand". `REMODEL_LEGACY_LOCK=0` turns this
off, and the day it is not needed this goes.

`make agent-setup` (in a new worktree) links `rom/` to the main checkout's,
copies each game's `out/GAME/eeprom.bin` (a missing one gives false
benchmark mismatches), makes `out/scratch/agent-NAME` (`ACTOR=NAME`, default
the folder's name) and writes `out/agent.env`, which the Makefile reads:
`CARGO_TARGET_DIR` (the agent's own `target-agents/NAME/`), `REMODEL` and `PLAY`
pointing into it, `REMODEL_ACTOR`, `REMODEL_SCRATCH` and, where cargo is not
on the path, where it is. With `REMODEL_SCRATCH` set, `remodel run` with no
`--out` writes to `$REMODEL_SCRATCH/run/GAME/` instead of `out/GAME/`, with
a fresh copy of `out/GAME/eeprom.bin` to start from (the shared one stays
untouched), so two agents never write one output. It prints, as one JSON
object, the binary, the ROM sets, free GPU memory (where `nvidia-smi` is),
free disk and the scratch folder.

`make agent-bin` builds the CLI under the `build` lock and keeps a
read-only copy in `out/bin/COMMIT/remodel` (with a hash added when the tree
has changes; a folder is never overwritten). `make agent-setup ART=1`
then points `REMODEL` at it and marks it pinned: `make` targets that would
build `release` use it as it is. Art work (renders, `studio`, `img`) needs
nothing else. A fresh worktree with no build of its own takes the main
checkout's copy for its commit, so `make agent-bin` once in the main
checkout serves every worktree at that commit; with none for its commit
yet, it takes the newest one pinned for an earlier commit and says so.

## Versions and releases

`remodel --version` and `remodel-play --version` print the build's version:
`git describe --tags --dirty --always` (`v0.6.0-42-gabc1234`: 42 commits
after the tag, `-dirty` for uncommitted changes as of the last rebuild), or
the crate version where git or the history is missing (a source tarball).
The player shows it in the launcher's corner and at the foot of the Esc
menu; the browser's landing page footer and settings panel show it (`make
web` writes the build's version into the pages). It is display only: it
never enters emulation or a state hash. `REMODEL_VERSION=...` in the
environment overrides it at build time.

**Save states** carry a format number (`REMODEL-SAVE-<n>` at the head of
the file; the machine state inside has its own, `REMODEL-STATE-<n>`),
bumped when the layout changes, plus, from format 2, the version of the
reModel that wrote it and, from format 3, the set it was saved from (a
variant's own id: `game topskatrj`). Format 1 and 2 files are read as
before. Format 4 adds a `cheats NAME,NAME` line after `game`, written only
for a state made with one of the player's cheats on (docs/play.md,
"Cheats"); every other state is still written as format 3, and a build
that knows only 3 refuses a marked one as newer. A format 3 or 4 file saved from another variant than the one loading it is
refused with a message naming both ("this save state is from another version
of the game: it is for Top Skater (Japan), this is Top Skater (USA)"). A file with a newer format is refused with a message
("this save state was made by reModel X with format N; this build reads
format M"), not loaded. The machine state is format 3 on Model 2A, whose
timing changed (docs/hw/i960-timing-design.md), and 2 on the other boards: an
older Model 2A save is refused, and has no converter. In `stcc` and `indy500` it is
format 4, which adds what their steering board was last told (docs/force-feedback.md,
section 9); their format 2 states are still read. States only load into the same program ROMs (and the same variant). A state carries everything the
machine holds that later behaviour depends on, including the native
geometrizer's halt (a command it loops on for ever) when it is in one;
that is a trailing record, present only then, so a state without one reads
as before and the format number did not change. `make state-roundtrip`
checks that a save and load at several frames ends on the straight run's
hash.
Texture packs have had a `format` in their manifest since pack format 2
(docs/texture-packs.md, "Pack format"): a pack without one is format 1, and a
pack of a newer format than the build reads is refused with a message.

**Cutting a release** (the maintainer):

1. Move `CHANGELOG.md`'s entries under a `## x.y.z (date): title` heading
   and set `version` in the root `Cargo.toml`'s `[workspace.package]`.
   Commit.
2. `make release-tag VERSION=x.y.z` (`ROM=` if the ROMs aren't in `rom/`).
   It checks the tree is clean, the Cargo version and the CHANGELOG heading,
   runs `make check` and `make release`, benches every set in
   `tools/expected-hashes.txt` that has ROMs (`make bench-all`) and requires
   each state hash to match, then creates the annotated tag `vx.y.z` with
   the CHANGELOG section as its message. `DRY_RUN=1` does everything but
   create the tag.
3. It never pushes; it prints the command: `git push origin HEAD vx.y.z`.
4. Pushing the tag starts `.github/workflows/release.yml`: on Linux
   (x86_64, built on Ubuntu 22.04 for an older glibc) `make appimage`, the
   tarball and the AppImage; on Windows (x86_64) `make dist`, a zip; on
   macOS `make app`, one universal `reModel.app` (Apple silicon and Intel,
   bundle id `io.github.asdfgasfhsn.remodel`) in a `.dmg` and a `.zip`; then a
   published GitHub release named after the tag's subject and marked the
   latest, with its notes, the five files and `SHA256SUMS.txt`, once all
   three builds pass (a failed build makes no release; fix it and tag the
   next patch version). The releases page is where people get builds.
   A release candidate, `make release-tag VERSION=x.y.z-rcN` with a
   `## x.y.z-rcN (date): title` section and that version in `Cargo.toml`,
   is published the same way but as a pre-release, never marked the latest,
   so the download links stay on the last release while it is tried; the
   macOS bundle's version drops the `-rcN`. Linked play only links equal
   versions, so a candidate links with the same candidate.
   The workflow can
   also be run by hand (Actions, release, Run workflow): it then builds
   the archives as workflow artifacts and makes no release, a way to try a
   build before tagging.
5. Once the release is out, its `virustotal` job
   (`.github/workflows/virustotal.yml`, `tools/virustotal.sh`) uploads each
   file to [VirusTotal](https://www.virustotal.com) with the free API key
   in the repository secret `VT_API_KEY`, waits for the scans and appends a
   "VirusTotal" section to the release notes: each file, its detections
   (engines that flagged it / engines that answered) and a link to its
   report. RecompLauncher asks for these scans. It never changes the release's files,
   and a detection does not fail it: unsigned builds draw the odd false
   positive, so a person reads the counts. The free API allows 4 requests a
   minute and 500 a day and is for workflows that contribute new files, so
   it always uploads (calls 16 s apart, a few minutes a release). Run it by
   hand for an existing tag from Actions (virustotal, Run workflow) or
   `make virustotal TAG=vx.y.z` with `VT_API_KEY` set; a rerun replaces the
   section.

**Continuous integration.** `.github/workflows/ci.yml` runs what `make
check` runs (fmt-check, lint, test, web-check) on Ubuntu for every push to
main and every pull request, except those that only change `docs/`, `site/`
or Markdown files. A second job beside it runs lint, the unit tests (without the
GPU ones), `lock-test` and `capped-test` on macOS (about 11 minutes with an
empty cache). A third runs lint and the unit tests on Windows. The runners have no GPU, so the GPU tests
skip (they print "no GPU adapter: skipped"); run `make check` here as
before. The runner is small (4 CPUs, 16 GB): CI builds without debug info
and gives up after 40 minutes. A test must never signal anything but its
own children: one that ran `kill -KILL -PID` on a process group took the
runner's agent down with it on CI, so the run died with no log (it now
calls `killpg` itself). The release builds aren't signed with a developer certificate (the
macOS app is ad-hoc signed, which Apple silicon requires, and not
notarised): the archives' README says how to open them past macOS's
Gatekeeper and Windows's SmartScreen.

When emulation changes on purpose, update that set's line in
`tools/expected-hashes.txt` in the same commit. `make bench` runs from a blank EEPROM
(`--fresh-eeprom`), so the hashes don't depend on what earlier runs saved in
`out/GAME/eeprom.bin`. It also passes `--no-diagnostics`: `run` otherwise keeps a
log of every register access and, on Model 2A, of the TGP's calls (for its
report, `io.txt` and `tgp-calls.txt`), which costs 4-7% of a JIT run.

