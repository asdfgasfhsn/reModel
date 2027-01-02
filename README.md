<p align="center"><img src="assets/reModel-logo.png" alt="reModel" width="640"></p>

<p align="center">
  <a href="https://github.com/asdfgasfhsn/reModel/releases/latest"><img src="https://img.shields.io/github/v/release/asdfgasfhsn/reModel?label=release" alt="Latest release"></a>
  <a href="https://github.com/asdfgasfhsn/reModel/actions/workflows/ci.yml"><img src="https://github.com/asdfgasfhsn/reModel/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <a href="https://asdfgasfhsn.github.io/reModel/"><img src="https://img.shields.io/badge/website-reModel-22e5ff" alt="Website"></a>
  <a href="https://github.com/sponsors/asdfgasfhsn"><img src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-ea4aaa" alt="Sponsor"></a>
</p>

<p align="center">
  <a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>
</p>

# reModel

**A player and toolkit for Sega Model 2 and Model 3 arcade games.**

reModel runs Model 2 and Model 3 arcade games on a modern PC. It translates each game's own
program code into native code as it runs (a just-in-time compiler, with an
interpreter behind it; building from source, you can also recompile a game
ahead of time from your own ROMs) and replaces the custom hardware, the geometry processors, the renderer and the
sound boards, with reimplementations, so the games run at full speed with the
original behaviour intact. There is a native player (`make play`) and a
browser build (WebAssembly and WebGPU, `make web`). On top of the faithful
picture it can add what the hardware never had: any resolution and widescreen
views with the HUD moved to the edges, smooth motion for fast displays,
run-ahead to cut input lag, anti-aliasing and an optional depth buffer, smooth
shading, bezels whose lights follow the game, and texture packs with material
maps. Everything that is not specific to one game is
built to be reused across the Model 2 family and Model 3.

> **Bring your own ROMs.** reModel contains no game code or data. See
> [Provenance and legal](#provenance-and-legal).

reModel is free. If you'd like to support its development, there's
[GitHub Sponsors](https://github.com/sponsors/asdfgasfhsn)
([more on that](#supporting-remodel)).

## Games

Thirty-four Model 2 games run (31 titles and three clones with sets of their own), on the original Model 2 and the 2A, 2B and 2C boards, and fourteen Model 3 titles. "Plays" means playable with
sound in the native player; the details, and what each game needed, are in
[docs/games/](docs/games/README.md).

| Game | Set | Board | Status |
|---|---|---|---|
| Top Skater | `topskatr` | 2C | plays; the first target, with its DSB2 music board |
| Sega Ski Super G | `skisuprg` | 2C | plays (its drive board answered) |
| Sega Touring Car Championship | `stcc` | 2C | plays, sound and DSB1 music |
| Sega Water Ski | `segawski` | 2C | plays |
| Wave Runner | `waverunr` | 2C | plays |
| Over Rev | `overrev` | 2C | plays |
| The House of the Dead | `hotd` | 2C | plays, with light guns |
| Behind Enemy Lines | `bel` | 2C | plays, with mounted guns |
| Over Rev (2B version) | `overrevb` | 2B | plays |
| Super GT 24h | `sgt24h` | 2B | plays |
| Dynamite Baseball '97 | `dynabb97` | 2B | plays |
| Dead or Alive | `doa` | 2B | plays, protection device answered from the ROM |
| Indianapolis 500 | `indy500` | 2B | plays |
| Fighting Vipers | `fvipers` | 2B | plays |
| Sonic Championship | `schamp` | 2B | plays |
| Sonic The Fighters (Sonic Championship, Japan) | `sfight` | 2B | plays |
| Virtua Striker | `vstriker` | 2B | plays |
| Last Bronx | `lastbrnx` | 2B | plays |
| Sega Rally Championship | `srallyc` | 2A | plays; its program runs on an MB86234 interpreter |
| Virtua Fighter 2 | `vf2` | 2A | plays; its program runs on an MB86234 interpreter |
| Daytona USA | `daytona` | Model 2 | plays; the first original Model 2 game, its program runs on an MB86234 interpreter |
| Virtua Cop | `vcop` | Model 2 | plays, with light guns; stages 1 to 3 start and play, whole stages not yet shot through to their bosses |
| Desert Tank | `desert` | Model 2 | plays; the desert mission and the canyon (EXPERT) mission, steered by handle and pedal |
| Virtua Cop 2 | `vcop2` | 2A | plays, with light guns; all three stages start and play, no stage shot through to its end |
| Sky Target | `skytargt` | 2A | plays, with a flight stick; mission 1 to its boss, no mission finished |
| Manx TT Superbike | `manxtt` | 2A | plays; both courses, automatic or manual gearbox, to the end of the clock; no race steered to a finished lap |
| Manx TT Superbike (twin cabinet) | `manxttc` | 2A | plays; the twin-cabinet release, a clone of `manxtt` |
| Motor Raid | `motoraid` | 2A | plays; a Championship rides stage 1 to the finish and into stage 2 |
| Gunblade NY | `gunblade` | 2B | plays, with mounted guns; the first mission to game over, none finished |
| Dynamite Cop | `dynamcop` | 2A | plays; mission 1 on the ship's deck to game over, standing and punching; no mission finished |
| Zero Gunner | `zerogun` | 2B | plays; the first mission (Asia) to game over, none finished |
| Pilot Kids | `pltkids` | 2B | plays; stage 1 to its boss and game over, none finished |
| Rail Chase 2 | `rchase2` | 2B | plays, with the riders' sticks; the first stage, none finished |
| Cyber Troopers Virtual-On | `von` | 2B | plays, with twin sticks; its link board answered; the first fight to a draw, none won |

Fourteen Model 3 titles play, on the first and the later Model 3 boards,
each with its versions ([docs/roms.md](docs/roms.md#model-3) lists the
sets). Put their zips in the ROM folder or a `model3/` folder inside it
(`rom/model3/scud.zip`); merged and split zips both work.

| Game | Set | Board | Status |
|---|---|---|---|
| Virtua Fighter 3 | `vf3a` | Model 3 | plays, one player or two |
| Scud Race | `scud` | Model 3 | plays; link play up to 8 cabinets |
| Sega Rally 2 | `srally2` | Model 3 (later) | plays; link play up to 4 |
| Daytona USA 2 | `daytona2` | Model 3 (later) | plays, with the Power Edition; link play up to 8 |
| Le Mans 24 | `lemans24` | Model 3 | plays; link play up to 4 |
| Harley-Davidson & L.A. Riders | `harley` | Model 3 (later) | plays; link play up to 4 |
| Virtua Striker 2 | `vs2` | Model 3 (both) | plays, with the '98 and '99 versions |
| Fighting Vipers 2 | `fvipers2` | Model 3 (later) | plays, one player or two |
| Sega Bass Fishing | `bass` | Model 3 | plays, with Get Bass and the Deluxe |
| The Lost World | `lostwsga` | Model 3 | plays, with gun keys and pad buttons |
| Star Wars Trilogy | `swtrilgy` | Model 3 (later) | plays, with a flight stick |
| Emergency Call Ambulance | `eca` | Model 3 (later) | plays |
| The Ocean Hunter | `oceanhun` | Model 3 (later) | plays, with mounted guns |
| Ski Champ | `skichamp` | Model 3 (later) | plays; link play up to 4, on one screen only |

Five more Model 3 titles (Dirt Devils, L.A. Machineguns, SpikeOut,
Virtual-On Oratorio Tangram, Magical Truck Adventure) are experimental:
the launcher lists them only with System settings' **Show experimental
games** on. Their state and what is still open: [docs/status.md](docs/status.md);
link play: [docs/model3-link.md](docs/model3-link.md).

## Highlights

- **Whole games, not demos:** attract mode, coin-up, menus and full play
  through to game over, with sound and music, controls (keyboard, gamepad,
  touch, light guns), and save states.
- **Fast:** the games' code runs through just-in-time compilers, and
  native geometrizers replace the geometry programs (see [docs/performance.md](docs/performance.md),
  [docs/jit.md](docs/jit.md), [docs/gpu.md](docs/gpu.md)).
- **Enhancements:** widescreen views, smooth motion, run-ahead, anti-aliasing
  (multisampled, or temporal with upscaling in the native player), a lower
  render resolution for slower graphics cards, a depth buffer, smooth shading, bezels and texture packs
  ([docs/enhancements.md](docs/enhancements.md)).
- **In the browser:** the Model 2 games on WebGPU, with a settings panel, gamepad
  and touch controls ([docs/web.md](docs/web.md)).
- **Documented hardware:** what the games' own code shows about the boards,
  chips and protocols is written down in [docs/hw/](docs/hw/), with
  confirmed and unconfirmed findings marked apart.

## Quick start

From a [release](https://github.com/asdfgasfhsn/reModel/releases): run
`remodel-play` and choose the folder that holds your ROM sets (**Choose
folder**, by pad, keyboard or mouse), or put them in the ROM folder its
`README.txt` names. `remodel-play --game daytona` goes straight into one
game, for a shortcut; a Steam Deck has its own guide,
[docs/steam-deck.md](docs/steam-deck.md).

From source: requires a Rust toolchain (stable) and `make`.

```sh
make help                          # every target, always current
make check                         # format, clippy, tools/lock test, unit tests, browser-build type-check (no ROMs needed)
# put your ROM sets in ./rom, as MAME keeps them (rom/topskatr.zip, rom/topskatr.7z or rom/topskatr/)
make verify                        # check the chips against known-good hashes
make scan                          # list the sets found in rom/
make play                          # the launcher: pick a game, then play (on the JITs, docs/jit.md)
make play GAME=hotd                # straight into a game (Esc menu, F8 photo mode)
make play GAME=srallyc PLAYERS=2   # two to four linked machines on one split screen, a controller each (docs/play.md)
make play GAME=srallyc PLAY_ARGS=--host   # linked play over a LAN, a machine each: host here, `--join IP:PORT` there (docs/play.md)
make play GAME=srallyc JIT=0       # without the JITs: the interpreters (RECOMP=1 JIT=0: recompiled code)
make web RECOMP=1                  # browser build -> out/web (needs unzipped rom/<set>/ folders; serve over HTTPS)
```

`make recomp` builds the recompiled code once a game has been run; `RECOMP=1`
then uses it. Every target takes `GAME=<set>`. `make help` is the authority;
the worked examples (runs, snapshots, sound, benchmarks, capture) are in
[docs/usage.md](docs/usage.md).

## Documentation

Guides:

- [docs/usage.md](docs/usage.md): the full command catalogue with examples.
- [docs/play.md](docs/play.md): the native player, its launcher and settings, with common questions (picture too bright, the operator menu, portable mode) first.
- [docs/wheels.md](docs/wheels.md): setting up a wheel, pedals, a shifter or a handbrake, and what to do when one is not recognised. [docs/wheel-recognition.md](docs/wheel-recognition.md) is for contributors: the table of known wheels, its sources, and how to add one.
- [docs/cheats-model3.md](docs/cheats-model3.md): finding a cheat in a Model 3 game by running it (`make m3-ram-search`), confirming it and recording it for the player's Cheats page.
- [docs/bezels.md](docs/bezels.md): bezels: turning them on, making your own frame, lighting it from the game, covers, and why a frame is not showing. [docs/bezels-reference.md](docs/bezels-reference.md) has every rule, key, signal and limit. [docs/bezel-art.md](docs/bezel-art.md) is for making frames: prompts, image generators, cutting, lamps, the sidecar, `remodel bezel check` and a contact sheet.
- [docs/steam-deck.md](docs/steam-deck.md): the player on a Steam Deck, with a Steam entry for each game (untested on a Deck).
- [docs/photo-mode.md](docs/photo-mode.md): the player's photo mode (free camera, time scrub, depth of field, captures).
- [docs/ui-kit.md](docs/ui-kit.md): for contributors, the kit settings screens and in-game menus are built from.
- [docs/launcher-looks.md](docs/launcher-looks.md): for contributors, the specification for the launcher's looks (not all built). [tools/cabinets/CABINETS.md](tools/cabinets/CABINETS.md) is how the cabinet drawings are made.
- [assets/posters/POSTERS.md](assets/posters/POSTERS.md): for contributors, how a game's posters are made, with every prompt in [PROMPTS.md](assets/posters/PROMPTS.md).
- [docs/replay.md](docs/replay.md): recording a played session (`make record`) and replaying it exactly without a window (`make replay`), to check that emulation changes leave real play alone.
- [docs/web.md](docs/web.md): the browser build.
- [site/README.md](site/README.md): the promo website, how it is built from your ROMs and published.
- [docs/roms.md](docs/roms.md): the ROM sets, their boards and what each game needs.
- [docs/variants.md](docs/variants.md): a survey of every clone (revision, region, hack) of the supported games, what each needs, and how they could show as versions of a title.
- [docs/status.md](docs/status.md): the status table; what is done, in progress and planned.
- [docs/wheel-force.md](docs/wheel-force.md): force feedback on a steering wheel, for players: what to feel, strength, stopping it, troubleshooting (experimental).
- [docs/force-feedback.md](docs/force-feedback.md): force feedback and rumble: what the games send, pad rumble and steering wheel force.
- [docs/force-feedback-spec.md](docs/force-feedback-spec.md): the clean-room specification wheel force was built from, and where the build departs from it.
- [docs/raw-input.md](docs/raw-input.md): design note on raw input for several light guns (research, not implemented).
- [docs/design/board-interface.md](docs/design/board-interface.md): how both boards keep the same features, and the plan for one player over every board.
- [CHANGELOG.md](CHANGELOG.md): the tagged versions and what each one brought.
- [docs/architecture.md](docs/architecture.md): the crate layout and what is shared across Model 2.
- [docs/recompiler.md](docs/recompiler.md): the static recompiler.
- [docs/jit.md](docs/jit.md): the JITs (a spike): the i960's and the copro programs' code translated at run time, opt-in.
- [docs/idle-skip.md](docs/idle-skip.md): fast-forwarding exactly through the games' idle loops.
- [docs/performance.md](docs/performance.md): how fast the games run on the player's path, per game (median, p99 and worst frame), and what made it faster.
- [docs/gpu.md](docs/gpu.md): the GPU renderer.
- [docs/enhancements.md](docs/enhancements.md): visual enhancements, done and planned (smooth shading, material maps, temporal anti-aliasing, ...).
- [docs/texture-packs.md](docs/texture-packs.md): texture dumps and packs, the pack format and material maps.
- [docs/uplift-studio.md](docs/uplift-studio.md): the uplift studio: restyling a game's art through texture packs (concept, texture map, select, restyle, check, show); `make texmap` says which texture is where, and the `make studio-*` targets (`remodel studio`) select, restyle, generate, check and compare a project of textures. `make catalogue` (and `remodel-play --catalogue`) build a catalogue of every texture, tile, layout and object a game shows, and the textures it loads, by observing it; `make tour-run` and `make coverage` run a game's tours and say how much of its polygon and texture ROM they have read.
- [docs/uplift-vision.md](docs/uplift-vision.md): where uplift is going: the vision, a map of capabilities and a ranked roadmap, with one spec per capability in [docs/uplift/](docs/uplift/README.md) (a design; not built).
- [docs/mods.md](docs/mods.md): custom soundtracks, for music rendered with the command-line tool (the player does not load them).
- [docs/mame-defects.md](docs/mame-defects.md): where MAME differs from the hardware, written up for upstream.
- [CONTRIBUTING.md](CONTRIBUTING.md): reporting bugs, the clean-room and no-game-data rules, and what a pull request needs.

Games: [docs/games/](docs/games/README.md) has one page per game with its findings.

Hardware notes ([docs/hw/](docs/hw/)):

- [model2.md](docs/hw/model2.md), [model2a.md](docs/hw/model2a.md), [model2b.md](docs/hw/model2b.md), [model2c.md](docs/hw/model2c.md): the original board and its three successors.
- [peripherals.md](docs/hw/peripherals.md): the 2C board's I/O and peripherals.
- [link-board.md](docs/hw/link-board.md): the link (network) board as the games use it, `srallyc` in detail, a design sketch for linked play, and linked play between machines over a LAN; [eeprom-records.md](docs/hw/eeprom-records.md): the Sega settings records in the EEPROM and their checksums.
- [geometrizer.md](docs/hw/geometrizer.md): the geometrizer and 3D rasteriser; [geometrizer-2c.md](docs/hw/geometrizer-2c.md) and [geometrizer-2b.md](docs/hw/geometrizer-2b.md): the native geometrizers.
- [texture-lod.md](docs/hw/texture-lod.md): mipmaps, the log table and microtextures, as the games send them.
- [mb86235.md](docs/hw/mb86235.md) (2C geometry chip), [mb86234.md](docs/hw/mb86234.md) (2A), [adsp2106x.md](docs/hw/adsp2106x.md) (2B SHARC).
- [i960-timing.md](docs/hw/i960-timing.md): the i960KB's clocks, what is unknown about the boards' wait states, and the opt-in cost model.
- [i960-timing-design.md](docs/hw/i960-timing-design.md): the slower timing the Model 2A games run with: the setting, why, and what was checked.
- [tilemap.md](docs/hw/tilemap.md): the 2D tile layer.
- [sound.md](docs/hw/sound.md): 68000 + SCSP and the DSB2 music board; [dsb1.md](docs/hw/dsb1.md): the DSB1; [multipcm.md](docs/hw/multipcm.md): the original Model 2's MultiPCM sample chips; [z80.md](docs/hw/z80.md): the Z80 core.
- [ppc603e.md](docs/hw/ppc603e.md): the PowerPC 603e core (Model 3's main CPU); [model3.md](docs/hw/model3.md): Model 3 findings and the board model its games play on; [model3-link.md](docs/model3-link.md): Model 3's network board as the games use it, its firmware, and link play between cabinets.

Asset conventions: [logo and app icon](assets/README.md), [posters](assets/posters/README.md), [bezels](assets/bezels/README.md).

## Provenance and legal

- **No ROMs are included.** reModel contains no game code or data. You need
  your own dumps of games you own (bring your own ROMs); it checks them
  against known-good hashes. Never commit ROM files or generated listings:
  `rom/` and `out/` are git-ignored.
- **Not affiliated.** reModel is not affiliated with, endorsed by or
  connected to Sega or any game's other publishers (Tecmo, Jaleco, EPL and
  others). Game titles are used only to identify what it runs.
- **How the hardware notes were made.** They started from public information,
  including reading MAME's and Supermodel's source code for facts (some early
  notes in `docs/hw/` cited them). No emulator code was copied. Those notes
  have since been reviewed: each fact now cites a game, a manual or a
  measurement, or is marked unconfirmed (and is being re-derived), and no note
  cites another emulator's source. MAME is only ever run, never read. Later work (Model 2B, Model 2A, the MB86234,
  the native geometrizers and the rest) is strictly clean-room: written from
  the games' own code and data and public chip manuals.

## Supporting reModel

reModel is free and stays free. If you'd like to support its development,
there's [GitHub Sponsors](https://github.com/sponsors/asdfgasfhsn). Sponsoring
doesn't buy anything extra: there are no paid builds or perks.

## License

MIT for reModel's own code ([LICENSE](LICENSE)). `make dist` and `make web`
also ship `THIRD-PARTY-NOTICES.txt` for the crates they link and the
player's bundled fonts, Inter and Saira Semi Condensed under the SIL OFL (`tools/notices.py`). Game software and data remain the property of their
respective owners.
