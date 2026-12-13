# Contributing to reModel

Bug reports, fixes, ports and documentation are welcome. This page covers
what a contribution has to meet, mostly because of how reModel is made:
clean-room, with no game code or data in the repository.

## Reporting a bug or asking for a feature

Use the [issue forms](https://github.com/asdfgasfhsn/reModel/issues/new/choose).
For a bug in the player, use Esc menu > Help > Report a problem (in the
launcher: System settings > Report a problem): it saves one zip with the
logs and system details and opens the issue form with some fields filled
in; attach the zip. Without it, attach `play.log` and `play.prev.log`
([where they are](docs/play.md#reporting-a-problem)): for a crash or a hang
they are what lets it be found. Check the [common questions](docs/play.md#common-questions)
first; some settings people ask for are already in the Esc menu.

## Before writing code

For anything larger than a fix (a new platform, a renderer feature, a new
game, a port to another platform), open an issue first and say what you
plan. It has to fit the rest of the project and be maintainable here, so
it's worth agreeing on the approach before the work.

## The rules

These are not negotiable; a pull request that breaks them can't be merged.

- **Clean-room.** Don't copy or consult other emulators' code: MAME,
  Supermodel, ElSemi's Model 2 emulator, FPGA cores' HDL or any other. Facts
  come from running the games, from the hardware, and from public chip
  manuals. Say in the pull request where a hardware fact came from.
- **No game code or data.** Never commit ROMs, listings or disassembly of
  game code, dumped textures or models, EEPROM or backup RAM images, save
  states or screenshots of the games. Short addresses and descriptions of
  what the code does are fine (the docs in `docs/games/` are the model).
- **Generic and per-game code stay apart.** The CPUs, ROM loading, sound,
  renderer and board models are shared by every game; what is particular to
  a game lives in `crates/romset/src/games/`.
- **Findings are written down.** A confirmed hardware or game fact goes in
  `docs/hw/` (the board docs) or `docs/games/<set>.md`, with what is still
  unconfirmed marked as such. Where a game's behaviour contradicts MAME,
  add an entry to `docs/mame-defects.md` with the evidence.

## Building and checking

You need a stable Rust toolchain and `make`. `make help` lists every
target; [docs/usage.md](docs/usage.md) has worked examples.

- `make check` (format check, clippy, the `tools/lock` test, unit tests and
  the browser build's type-check) needs no ROMs and must pass.
- With your own ROM sets in `rom/`, `make bench-all` and `make
  bench-variants` run each game for a fixed time and compare a hash of its
  state. A change meant to keep behaviour the same must keep them; a change
  that alters them needs the reason in the pull request (what the game does
  differently and why the new behaviour is right).
- A user-visible change gets a line in `CHANGELOG.md` under `## Unreleased`.
- A new build, test or tool entry point gets a `make` target with a `##
  description` comment.

## Pull requests

Keep them small and on one subject. Say what changed, how you tested it
(which games, which runs), and for picture changes include before-and-after
renders described in words or as renders of your own scenes, not game
screenshots committed to the repository. By contributing you agree that
your work is released under the [MIT License](LICENSE).
