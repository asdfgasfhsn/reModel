# reModel: build, test and analysis entry points.
#
# Every target with a `## description` shows up in `make help`, which is the
# default goal. Keep descriptions current when adding targets.

GAME  ?= topskatr
ROM   ?= rom
OUT   ?= out/$(GAME)
ADDR  ?= 0x5c0
COUNT ?= 32
STEPS ?= 50000000
SNAP  ?= 0
INPUT ?=
# Snapshot view options for `run`, e.g. VIEW="--height 1080 --aspect 16:9 --hud edges".
VIEW  ?=
# Texture pack directory for `run` snapshots and gpu-check (docs/texture-packs.md), e.g. PACK=out/topskatr/texpack.
PACK  ?=
# How many emulator runs a target that starts several (materials-identity,
# web's screenshots) has going at once.
JOBS  ?= 3
# `make release-tag`: the version to tag (x.y.z); DRY_RUN=1 does the checks only.
VERSION ?=
DRY_RUN ?=
SKIP_BUILD ?=
# Fixed run for `make bench`: attract, coin-up, start, into a race.
# `coin-start` is the game's own coin-up and start script (its manifest's
# controls); for topskatr that is coin1@1100-1104,start@1250-1254.
BENCH_STEPS ?= 600000000
BENCH_INPUT ?= coin-start
# Capture sessions for `make assets` (topskatr only): menus stepping through every
# skater, then a Novice and an Expert race with some steering.
ASSET_MENUS ?= coin1@1100-1104,start@1250-1254,selright@2000-2004,selright@2070-2074,selright@2140-2144,selright@2210-2214,selright@2280-2284,selright@2350-2354,selright@2420-2424,selright@2490-2494,selright@2560-2564,selright@2630-2634
ASSET_STEER ?= curving=0x50@3000-3400,curving=0xb0@3600-3900,curving=0x60@4300-4700,curving=0xa0@5200-5500,curving=0x58@6200-6600,curving=0xa8@7300-7600
ASSET_RACE_STEPS ?= 1600000000

# Where `make m68k-tests` keeps the SingleStepTests 68000 suite.
M68K_TESTS     ?= out/m68k-tests
M68K_TESTS_API := https://api.github.com/repos/SingleStepTests/680x0/contents/68000/v1
M68K_TESTS_RAW := https://raw.githubusercontent.com/SingleStepTests/680x0/main/68000/v1

# ADSP-21062 (Model 2B SHARC) program images for `make sharc-test`, and the
# one `make sharc-disasm` lists. Captured from a 2B upload into out/ (never
# committed; docs/hw/adsp2106x.md says how).
SHARC_PROGRAMS ?= $(wildcard out/overrevb/sharc-copro.bin out/overrevb/sharc-geo.bin)
FILE ?= out/overrevb/sharc-copro.bin

# Where `make z80-test` looks for the zexdoc/zexall exercisers (never committed).
Z80_TESTS     ?= out/z80-tests
Z80_TESTS_URL := https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles

# With no `cargo` on PATH (no system Rust), fall back to the rustup below:
# its proxies then serve cargo, `cargo fmt` and clippy, here and in the
# scripts make runs.
ifeq ($(shell command -v cargo 2>/dev/null),)
export PATH := $(HOME)/.local/share/rustup-wasm/bin:$(PATH)
endif
CARGO   ?= cargo
# tools/lock (docs/uplift/agent-environment.md): builds, test runs and GPU
# renders each take their own lock, so a render does not queue behind a
# build. Nested takes are free. LOCK_WAIT: seconds to wait before giving up
# (exit 3, naming the holder; tools/lock status shows who). Hand-typed
# `flock out/heavy.lock` is still honoured by build and test.
LOCK        := $(CURDIR)/tools/lock
LOCK_WAIT   ?= 1800
LOCK_BUILD  := $(LOCK) build --wait $(LOCK_WAIT) --
LOCK_TEST   := $(LOCK) build,test --wait $(LOCK_WAIT) --
LOCK_RENDER := $(LOCK) render --wait $(LOCK_WAIT) --
# The browser build needs a toolchain with the wasm32 target and
# wasm-bindgen-cli matching Cargo.lock. Default: rustup's stable cargo, from
# ~/.local/share/rustup-wasm/bin (a rustup kept out of ~/.cargo/bin, where
# its proxies would shadow the system toolchain's `cargo fmt` and clippy)
# or ~/.cargo/bin.
WASM_RUSTUP  ?= $(firstword $(wildcard $(HOME)/.local/share/rustup-wasm/bin/rustup) $(HOME)/.cargo/bin/rustup)
WASM_CARGO   ?= RUSTC=$(shell $(WASM_RUSTUP) which rustc) $(shell $(WASM_RUSTUP) which cargo)
WASM_BINDGEN ?= $(HOME)/.cargo/bin/wasm-bindgen
WEB_OUT      ?= out/web
RECOMP_REMODEL := target/recomp/release/remodel
# RECOMP=1: use the build with recompiled i960 and TGP code (see `make recomp`).
RECOMP  ?=
ifneq ($(RECOMP),)
REMODEL := $(RECOMP_REMODEL)
PLAY    := target/recomp/release/remodel-play
# Built from the generated workspace in out/recomp, which links the
# registry of recompiled programs in place of the crates/recomp stub. No
# debug info: the generated code is large and only slows the build.
RECOMP_CARGO := $(LOCK_BUILD) env CARGO_TARGET_DIR=target/recomp CARGO_PROFILE_RELEASE_DEBUG=false $(CARGO) build --release --manifest-path out/recomp/Cargo.toml
# $(call release_build,PACKAGE): the program crates one at a time, each
# with every core (the largest take about 5 GB; docs/recompiler.md), then
# the rest.
release_build = @test -f out/recomp/Cargo.toml || { echo "no out/recomp/Cargo.toml: run make recomp (or make recomp-workspace) first"; exit 1; }; \
	for p in $$(cd out/recomp && ls -d i960_* tgp_* sharc_* 2>/dev/null); do \
		echo "recompiled program $$p"; \
		$(RECOMP_CARGO) --quiet -p remodel-recomp-$$(echo $$p | tr _ -) || exit 1; \
	done; \
	echo "$(RECOMP_CARGO) -p $(1)"; \
	$(RECOMP_CARGO) -p $(1)
else
REMODEL := target/release/remodel
PLAY    := target/release/remodel-play
release_build = $(LOCK_BUILD) $(CARGO) build --release -p $(1)
endif
# `make agent-setup` writes out/agent.env (CARGO_TARGET_DIR, REMODEL_ACTOR,
# a PATH to cargo, and with ART=1 REMODEL= a pinned prebuilt binary).
-include out/agent.env
# Exported only when set: an empty CARGO_TARGET_DIR stops cargo.
$(foreach v,CARGO_TARGET_DIR REMODEL_ACTOR REMODEL_SCRATCH,$(if $($(v)),$(eval export $(v))))
ifneq ($(CARGO_BIN_DIR),)
export PATH := $(CARGO_BIN_DIR):$(PATH)
endif
# A binary given as REMODEL= (or pinned by agent.env) is used as it is: the
# targets that need `release` do not build.
PINNED := $(or $(filter command line,$(origin REMODEL)),$(REMODEL_PINNED))
ifneq ($(PINNED),)
$(eval release_build_real = $(value release_build))
release_build = $(if $(filter remodel,$(1)),@echo "using the given binary $(REMODEL) (no build)",$(call release_build_real,$(1)))
endif
# JIT=1: run the CLI's i960 on the JIT, translated to machine code as it
# runs (docs/jit.md); needs no recompiled build. The player has the JIT on
# by default; JIT=0 turns it off there.
JIT     ?=
# Instructions `make jit-lockstep` compares.
JIT_STEPS ?= 300000000
# Every remodel and remodel-play run goes through tools/capped: its own
# memory cap (MEMCAP, systemd's MemoryMax, default 8G; empty: none), so a
# runaway run is stopped alone instead of starving the machine. On macOS a
# watcher stops it; no cap on Windows or without a systemd user session.
MEMCAP  ?= 8G
export MEMCAP
CAP     := $(CURDIR)/tools/capped
RUN     := $(CAP) $(REMODEL) --game $(GAME) --rom $(ROM) $(if $(JIT),--jit)

# $(call compare_hashes,A,B,WHAT): the state hash lines in files A and B must
# be the same, or fail showing both.
compare_hashes = @cmp -s $(1) $(2) && echo "state hash    $(3): $$(cut -c15- $(1))" || { echo "state hash DIFFERS:"; cat $(1) $(2); exit 1; }

.DEFAULT_GOAL := help
# Every target with a `## description` is phony (none of them makes a file).
.PHONY: $(shell sed -n 's/^\([a-zA-Z0-9_-]*\):.*## .*/\1/p' $(firstword $(MAKEFILE_LIST)))

##@ General

help: ## Show this help (the variables a target takes are in its description)
	@awk 'BEGIN {FS = ":.*## "} \
		/^##@/ {rows[n++] = "\n" substr($$0, 5)} \
		/^[a-zA-Z0-9_-]+:.*## / {rows[n++] = $$1 FS $$2; if (length($$1) > w) w = length($$1)} \
		END {printf "usage: make <target> [VAR=value]\n"; \
			for (i = 0; i < n; i++) {if (index(rows[i], FS)) {split(rows[i], f, FS); printf "  %-*s %s\n", w, f[1], f[2]} else print rows[i]}}' $(MAKEFILE_LIST)
	@printf "\ncurrent: GAME=%s ROM=%s OUT=%s\n" "$(GAME)" "$(ROM)" "$(OUT)"

##@ Build and test

build: ## Debug build of the whole workspace
	$(LOCK_BUILD) $(CARGO) build --workspace

release: ## Optimised build of the remodel CLI (RECOMP=1: with the recompiled game code)
	$(call release_build,remodel)

recomp: ## Recompile the game's i960 code and the TGP programs captured by `make run` into crates in out/recomp and build them (only what changed); then use RECOMP=1
	$(LOCK_BUILD) $(CARGO) build --release -p remodel
	$(CAP) target/release/remodel --game $(GAME) --rom $(ROM) recomp
	$(MAKE) release RECOMP=1

recomp-workspace: ## Rewrite out/recomp's Cargo workspace and program crate manifests from the programs there (after updating reModel or moving the checkout)
	$(LOCK_BUILD) $(CARGO) build --release -p remodel
	$(CAP) target/release/remodel recomp-workspace

# GPU_TESTS=0 skips the tests that need a GPU (they return early, as on a
# machine without one), for when the card's memory is full; never for a
# change to the GPU code, and run the full check before pushing.
GPU_TESTS ?= 1
# Each test binary gets TEST_LIMIT seconds (0: no limit), so one stuck in the
# GPU driver fails the run instead of holding the test lock for hours
# (tools/test-limit; cargo runs every test binary through it).
TEST_LIMIT ?= 900
# (Windows runners call it `python`: PYTHON=python.)
PYTHON ?= python3
TEST_RUNNER := --config "target.'cfg(all())'.runner = ['$(PYTHON)', '-I', '$(CURDIR)/tools/test-limit', '$(TEST_LIMIT)']"
test: ## Run all unit tests (no ROMs needed); TEST_ARGS adds to the cargo line; GPU_TESTS=0 skips the GPU ones, with a warning (for a busy GPU; run them before pushing); each test binary is stopped after TEST_LIMIT seconds (default 900, 0: none)
	$(LOCK_TEST) env REMODEL_GPU_TESTS=$(GPU_TESTS) $(CARGO) $(TEST_RUNNER) test --workspace $(TEST_ARGS)
	@if [ "$(GPU_TESTS)" = 0 ]; then echo "*** GPU tests SKIPPED (GPU_TESTS=0): this check is incomplete; run them before pushing ***"; fi

lint: ## Clippy across all crates and targets, warnings are errors
	$(LOCK_BUILD) $(CARGO) clippy --workspace --all-targets -- -D warnings

fmt: ## Format all Rust code
	$(CARGO) fmt --all

fmt-check: ## Fail if any Rust code is unformatted
	$(CARGO) fmt --all -- --check

check: fmt-check provenance-check kit-check link-judges-test bezel-art-test lint lock-test capped-test release-test test web-check ## Everything a change must pass before commit

provenance-check: ## Clean-room guard: fail if a file cites another emulator's source code (C++ file names, MAME's or Supermodel's source tree, Mednafen) beyond the baseline of old citations still being re-derived (tools/provenance-baseline.txt, only ever lowered)
	@tools/provenance-check.sh

kit-check: ## Fail if a page module draws for itself (painter, space, frames, colours, font sizes) instead of using the settings kit, beyond tools/kit-baseline.txt, which only ever shrinks (docs/ui-kit.md)
	@tools/kit-check.sh

# What differs from CHANGED_BASE (unpushed commits, uncommitted edits, new
# files) decides what check-changed and bench-changed run: tools/changed.py.
CHANGED_BASE ?= origin/main
CHANGED      := env CARGO="$(CARGO)" python3 -I tools/changed.py

changed: ## Say what a change since CHANGED_BASE (default origin/main) can affect: the crates to test (those touched and every crate depending on them), web-check, lock-test and whether the benchmarks can move
	@$(CHANGED) why $(CHANGED_BASE)

check-changed: fmt-check provenance-check kit-check link-judges-test bezel-art-test ## `make check` for what changed since CHANGED_BASE only: clippy and tests on the affected crates (`make changed`), lock-test and web-check when they apply; `make check` stays the full gate (releases, core changes)
	@$(CHANGED) why $(CHANGED_BASE)
	@set -e; crates=$$($(CHANGED) crates $(CHANGED_BASE)); \
	if [ "$$crates" = all ]; then sel=--workspace; else sel="$$crates"; fi; \
	if [ -z "$$sel" ]; then echo "check-changed: no crate affected, no lint or tests to run"; else \
		$(LOCK_BUILD) $(CARGO) clippy $$sel --all-targets -- -D warnings; \
		$(LOCK_TEST) env REMODEL_GPU_TESTS=$(GPU_TESTS) $(CARGO) $(TEST_RUNNER) test $$sel; \
		if [ "$(GPU_TESTS)" = 0 ]; then echo "*** GPU tests SKIPPED (GPU_TESTS=0): this check is incomplete; run them before pushing ***"; fi; \
	fi
	@if [ "$$($(CHANGED) lock $(CHANGED_BASE))" = yes ]; then $(MAKE) --no-print-directory lock-test; fi
	@if [ "$$($(CHANGED) web $(CHANGED_BASE))" = yes ]; then $(MAKE) --no-print-directory web-check; fi

bench-changed: ## bench-all and bench-variants when a change since CHANGED_BASE can move a state hash (the emulator, the CLI, the renderer, the recompiler or the benchmark files); skipped with a note otherwise (`make changed` says why)
	@if [ "$$($(CHANGED) bench $(CHANGED_BASE))" = yes ]; then \
		$(MAKE) --no-print-directory bench-all && $(MAKE) --no-print-directory bench-variants; \
	else echo "bench-changed: nothing changed that can move a state hash; benchmarks skipped"; fi

web-check: ## Type-check the browser build (remodel-web for wasm32: its wasm-only code, which `lint` and `test` don't compile); skipped with a note where the wasm toolchain isn't installed
	@if [ -x "$(WASM_RUSTUP)" ] && $(WASM_RUSTUP) target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then \
		mkdir -p target && \
		{ $(LOCK_BUILD) env $(WASM_CARGO) check --quiet --release --target wasm32-unknown-unknown --target-dir target/web -p remodel-web > target/web-check.log 2>&1; \
		  status=$$?; cat target/web-check.log; [ $$status -eq 0 ]; } && \
		! grep -qE '^(warning|error)' target/web-check.log; \
	else \
		echo "web-check: no wasm32 toolchain ($(WASM_RUSTUP)), skipped"; \
	fi

launcher-json: ## Rewrite recomplauncher.json's games (a tile for each title, from romset) and their saves, for RecompLauncher (docs/play.md, "RecompLauncher"); `make test` fails while it is stale
	$(LOCK_TEST) env UPDATE_LAUNCHER_JSON=1 $(CARGO) test -p remodel-play the_games_list_is_the_titles

steer-feel: ## Print the steering feel table: synthetic stick traces (flick, release, slalom, small nudges, hold with jitter) through Direct, Smooth and Arcade on Daytona's wheel (docs/play.md, "Steering feel")
	$(LOCK_TEST) $(CARGO) test -p remodel-play feel_on_synthetic_sticks -- --nocapture

launcher-check: ## Check recomplauncher.json against RecompLauncher's JSON schema (SCHEMA=FILE, else fetched from recomplauncher.com; needs `pip install jsonschema`)
	python3 -I tools/launcher-check.py $(SCHEMA)

ci: check ## Alias for check

pace-sim: ## The browser's audio rate control on synthetic frame timings (steady, phone jitter, 30 Hz, slowdowns): pitch movement and underruns, before and after (docs/web.md)
	$(LOCK_TEST) $(CARGO) test --release -p remodel-model2 --test pace_sim -- --ignored --nocapture

m68k-tests: $(M68K_TESTS)/.done ## Run the 68000 core against the SingleStepTests suite (downloaded to out/ on first use)
	$(LOCK_TEST) env M68K_TESTS=$(abspath $(M68K_TESTS)) $(CARGO) test --release -p m68k --test singlestep -- --ignored --nocapture

# Fetch the public SingleStepTests 68000 suite and decompress it; never committed.
$(M68K_TESTS)/.done:
	mkdir -p $(M68K_TESTS)/gz $(M68K_TESTS)/json
	curl -fsSL $(M68K_TESTS_API) | grep -o '"name": *"[^"]*\.json\.gz"' | sed 's/.*"\([^"]*\)"$$/\1/' \
		> $(M68K_TESTS)/files.txt
	while read -r f; do \
		curl -fsSL -o $(M68K_TESTS)/gz/$$f $(M68K_TESTS_RAW)/$$f || exit 1; \
		gzip -dc $(M68K_TESTS)/gz/$$f > $(M68K_TESTS)/json/$${f%.gz} || exit 1; \
	done < $(M68K_TESTS)/files.txt
	touch $@

z80-test: ## Run the Z80 core against the zexdoc and zexall exercisers in Z80_TESTS= (default out/z80-tests; see docs/hw/z80.md)
	@if [ -f $(Z80_TESTS)/zexdoc.com ] || [ -f $(Z80_TESTS)/zexall.com ]; then \
		$(LOCK_TEST) env Z80_TESTS=$(abspath $(Z80_TESTS)) $(CARGO) test --release -p remodel-z80 --test zex -- --ignored --nocapture --test-threads 2; \
	else \
		echo "no zexdoc.com or zexall.com in $(Z80_TESTS). They are Frank Cringle's freely redistributable"; \
		echo "Z80 exercisers (CP/M .com files); fetch them into $(Z80_TESTS), e.g.:"; \
		echo "  mkdir -p $(Z80_TESTS)"; \
		echo "  curl -fsSL -o $(Z80_TESTS)/zexdoc.com $(Z80_TESTS_URL)/zexdoc.com"; \
		echo "  curl -fsSL -o $(Z80_TESTS)/zexall.com $(Z80_TESTS_URL)/zexall.com"; \
		exit 1; \
	fi

jit-test: ## Unit tests of the JITs (crates/jit: the i960's, the copros' and the PowerPC's, each against its interpreter on hand-made and random programs; release build, as the random runs are long)
	$(LOCK_TEST) $(CARGO) test --release -p remodel-jit

sharc-test: ## ADSP-21062 (SHARC) unit tests; then decode, discovery and a boot of the 2B programs in SHARC_PROGRAMS= (default: those captured in out/overrevb)
	$(LOCK_TEST) $(CARGO) test -p adsp2106x
	@if [ -n "$(SHARC_PROGRAMS)" ]; then \
		$(MAKE) --no-print-directory release && $(CAP) $(REMODEL) sharc-check $(SHARC_PROGRAMS); \
	else \
		echo "no SHARC program images in out/overrevb (docs/hw/adsp2106x.md): unit tests only"; \
	fi

##@ Model 3 (docs/hw/model3.md)

# `make m3-boot`: the set (a zip in ROM or ROM/model3), the sets it borrows
# missing chips from, how long to run and further options.
SET      ?= vf3a
PARENTS  ?=
M3_STEPS ?= 100000000
M3_ARGS  ?=
# What m3-play's cabinet keeps with the power off, a file a set.
M3_KEPT  ?= out/model3/$(SET)/$(SET).kept

m3-test: ## PowerPC 603e core and Model 3 board model unit tests (with rom/model3/vf3a.zip, also vf3a's boot into its frames; with srally2.zip, srally2's on the later board); the golden save state and kept files in crates/model3/golden/ must still load (REMODEL_BLESS=1 writes this build's formats again, for a deliberate change: docs/hw/model3.md, "Save states")
	$(LOCK_TEST) $(CARGO) test -p ppc -p remodel-model3

m3-boot: release ## Run Model 3 set SET= (default vf3a; PARENTS="vf3a" for a clone's missing chips) from reset for M3_STEPS instructions on the board model: where it is, the game's own page tables, and every access outside the known memory map (M3_ARGS="--events 40 --trace ff000000-ff7fffff --dis 0x1100,40"; "--screen FILE.png" draws the 3D hardware's scene with its textures and the 2D layers; "--ppc-jit" runs the program translated to machine code, to the same state hash; "--list-times 50" times making the last scene's polygon list and prints its hash; "--list-each 0" (or scales, as 3,4) lists every picture as the player's lister does and says the times and the lists' hash (and the GPU's draws and sheets at those scales); "--styles aa=4,bloom=50,look" draws --gpu's picture and --list-each's with the player's picture styles and says the GPU memory held; "--frame-times MS" prints each frame that took longer than MS of the board model's time, with the JIT's part of it ("--pace" holds those frames to 60 a second, as the player does; "--scout" runs the JIT's scout ahead, with REMODEL_PPC_JIT_BG=1); "--save-state FILE [--save-at N]" and "--load-state FILE" write and start from a save state; "--ff-log FILE" writes the bytes sent to the drive board, a line each: frame, port, byte); the games themselves are played in the launcher or `make m3-play`
	$(CAP) $(REMODEL) --rom $(ROM) m3-boot $(SET) $(PARENTS) --steps $(M3_STEPS) $(M3_ARGS)

M3_LINK_OUT ?= out/scratch/m3-link-run/$(SET)
m3-link-run: release ## Model 3 link play, experimental (docs/model3-link.md, step 3): NODES (default 2, up to 8: scud and daytona2 race 8, the others 4) machines of SET= (scud, daytona2, srally2, harley, spikeout and their clones, skichamp: the `scud` library's; lemans24, dirtdvls, von2: version C's) in one process, each with a network board, joined by the link hub Model 2's link play uses, in lockstep with DELAY (default 1); KEPT every node's kept file and ROLES=1 each made node N (0 the master, N car N + 1) as the player sets a session's cabinets, or KEPT0, KEPT1 each node's own (one set MASTER, the others SLAVE: the menu keys are in docs/model3-link.md), KEYS every node's key script, KEYS0, KEYS1 a node's own, FRAMES (3000), SHOTS=F,F.. the screens side by side in M3_LINK_OUT; prints the handshake, each board's status and the state hashes; the blocks from the board, a leaver's rule from the set's link play entry; LINK_OPTS="--at F,F --watch ADDR,r13+OFF:b,.. --shots-wide N,.. --gpu-hud edges (SHOTS drawn wider on the GPU, the HUD at the edges) --save-kept DIR --dump DIR --dials 80,00,00 --layout L --no-jit --leave NODE:F --ghost freeze|mirror|down --ghost-keep A:B,.. --save-at F FILE --load FILE --setN SET (node N a clone or parent)"
	$(CAP) $(REMODEL) --rom $(ROM) m3-link-run $(SET) $(PARENTS) --nodes $(or $(NODES),2) --frames $(or $(FRAMES),3000) --delay $(or $(DELAY),1) \
		$(if $(KEPT),--kept $(KEPT)) $(if $(ROLES),--roles) \
		$(if $(KEPT0),--kept0 $(KEPT0)) $(if $(KEPT1),--kept1 $(KEPT1)) $(if $(KEYS),--keys "$(KEYS)") \
		$(if $(KEYS0),--keys0 "$(KEYS0)") $(if $(KEYS1),--keys1 "$(KEYS1)") \
		$(if $(SHOTS),--shots $(SHOTS) --shot-dir $(M3_LINK_OUT)) $(LINK_OPTS)

m3-link-test: release ## Model 3 link play's checks (docs/model3-link.md, steps 4 and 5), two `scud` machines from the set's link play entry: a race of two saved mid-race (the hub, both machines and their network boards) and loaded ends on the same pair of state hashes, with the link delay at 1 and at 12, where the race of two still happens; and node 2 leaving mid-race: node 1 races on with the link up and the leaver's car parked; four `scud` cabinets (roles set as the player sets them): saved and loaded to the same hashes, each node's slots the others' cars, three racing on when one leaves; and four `lemans24` and four `dirtdvls` cabinets set in their test menus, each with the count of 4 and its own number, and 2, 3 and 4 of each with their roles set as the player sets them, each with its own cabinet number too; and two cabinets each of the clones scuda, scudplus, scudplusa and dayto2pe racing, each node's slot holding the other's car where that car's machine has it (SCUD=scuda for a scud.zip that holds that version; tools/m3-link-test.sh; needs the ROMs; about 4 and a half minutes)
	@REMODEL=$(REMODEL) ROM=$(ROM) OUT=$(or $(REMODEL_SCRATCH),out/scratch)/m3-link-test tools/m3-link-test.sh

m3-alone-test: ## A new cabinet of each linked racer comes up stand-alone from `remodel-play --model3 SET` with no --kept (SETS=, default "scud daytona2"): on a private headless sway with its own data folder, the player sets it to stand alone, keeps it in model3/SET/SET.kept there, and its LINK ID is neither MASTER nor SLAVE (tools/m3-alone-check.sh; needs the ROMs; about 30 s a set)
	$(call release_build,remodel-play)
	$(LOCK_RENDER) tools/m3-alone-check.sh $(abspath $(PLAY)) $(abspath $(ROM)) $(or $(SETS),scud daytona2)

m3-link-net: release ## Model 3 link play over the network without a window, experimental (docs/model3-link.md, "Network, headless"): one machine of SET= (as m3-link-run's) here, the others in other processes or on other hosts, its network board's blocks over UDP in lockstep by link-net's session: NET="--host 47890 --nodes 2 --delay 3" on one, NET="--join HOST:PORT" on the others; KEPT the cabinet's kept file (node 1 MASTER, the others SLAVE), KEYS its key script, FRAMES (3000); LINK_OPTS="--dials 80,00,00 --no-jit --leave-at F --hash-every K --realtime" and link-net's fault injection (--loss --latency --jitter --dup --seed --faults); prints this node's state hash as m3-link-run does
	$(CAP) $(REMODEL) --rom $(ROM) m3-link-net $(SET) $(PARENTS) $(NET) --frames $(or $(FRAMES),3000) \
		$(if $(KEPT),--kept $(KEPT)) $(if $(KEYS),--keys "$(KEYS)") $(LINK_OPTS)

m3-link-net-test: release ## Model 3 network link play over loopback, two processes each of scud, daytona2, srally2, harley, spikeout, lemans24 and dirtdvls side by side (SETS= picks some, the clones scuda, scudplus, scudplusa, dayto2pe, harleya, harleyb, spikeofe, dirtdvlsa, dirtdvlsg and dirtdvlsj too; tools/m3-link-net-test.sh): the cabinets set up in their test menus, a race (a fight) of two, each process's state hash equal to m3-link-run's for its node with the same keys, kept files and delay; and with NODES (default "3 4") cabinets, a host and the joiners each on m3-link-run --nodes N's hash for its node; the race again with start presses for the coins, on free play and not, which must differ; for scud also under 5% loss with jitter, and node 2 leaving mid-race politely, node 1 running to the end on m3-link-run --leave's hash for the drop frame it logged (needs the ROMs; about 4 minutes)
	@REMODEL=$(REMODEL) ROM=$(ROM) OUT=$(or $(REMODEL_SCRATCH),out/scratch)/m3-link-net-test tools/m3-link-net-test.sh

M3_RUN_AHEAD_SETS ?= vf3a srally2
m3-run-ahead: release ## Model 3 run-ahead (docs/play.md, "Run-ahead") for M3_RUN_AHEAD_SETS (or SET=): each set's play-through script (tools/m3-playthrough.sh) to frame 1700 (vf3a) or 3200, then 1500 frames RUN_AHEAD_FRAMES ahead: the frames shown are a plain run's that many on, and the game's frame, the copy, the frames ahead and the second machine's memory; CHEATS=NAME,.. holds those of the set's cheats from the start (make m3-ram-pokes); KEPT= a linked racer's kept file, so it reaches its race (docs/cheats-model3.md)
	@for s in $(if $(filter command line,$(origin SET)),$(SET),$(M3_RUN_AHEAD_SETS)); do \
		keys=$$(PRINT_KEYS=1 tools/m3-playthrough.sh $$s out/scratch/m3-run-ahead) || exit 1; \
		warmup=$$(case $$s in vf3a) echo 1700;; *) echo 3200;; esac); \
		$(CAP) $(REMODEL) --rom $(ROM) m3-run-ahead $$s --warmup $$warmup --frames 1500 \
			--ahead $(RUN_AHEAD_FRAMES) --keys "$$keys" --check $(if $(CHEATS),--cheats $(CHEATS)) \
			$(if $(KEPT),--kept $(KEPT)) || exit 1; \
	done

# `make m3-ram-*`: a Model 3 set's RAM, a frame at a time (docs/cheats-model3.md).
# KEYS= is the controls' script (default: the set's play-through script,
# tools/m3-playthrough.sh; KEYS= with nothing for none); KEPT= a cabinet's
# kept file; PARENTS= a clone's parents.
comma := ,
M3_RAM = $(CAP) $(REMODEL) --rom $(ROM) m3-ram $(SET) $(foreach p,$(PARENTS),--parent $(p)) $(if $(KEPT),--kept $(KEPT))
M3_RAM_KEYS = keys="$${KEYS-$$(PRINT_KEYS=1 tools/m3-playthrough.sh $(SET) out/scratch/m3-ram/$(SET))}"

m3-ram-search: release ## Find a Model 3 game's RAM variable (docs/cheats-model3.md): run SET= a frame at a time with KEYS= (default its play-through script) and compare its RAM at frames, RAM_ARGS="--at F1,F2,F3 --rule dec,dec [--first eq=V] [--width b|w|l] [--region LO-HI] [--top N] [--poke NAME@F-T] [--load-state FILE]" (rules same, diff, inc[=N], dec[=N], eq/ne/lt/gt=V joined with /; big-endian values)
	@$(M3_RAM_KEYS); $(M3_RAM) search --keys "$$keys" $(RAM_ARGS)

m3-ram-show: release ## Read a Model 3 game's RAM at frames of a run of SET= (as m3-ram-search's): RAM_ARGS="--at F1,F2 ADDR[:b|:w|:l]... [--poke NAME@F-T | --poke ADDR:VALUE[:w]@F-T]... [--shots F1,F2 --shot-dir DIR] [--save-state FILE --save-at F]": a poke held over frames as a cheat holds it, and the pictures as those frames start, to confirm a cheat by its effect
	@$(M3_RAM_KEYS); $(M3_RAM) show --keys "$$keys" $(RAM_ARGS)

m3-ram-values: release ## List a Model 3 set's named values (crates/romset/src/games/values/model3/SET.txt), or with RAM_ARGS="--at F1,F2,.. [NAME...]" read them at those frames of a run of SET= (as m3-ram-search's)
	@$(M3_RAM_KEYS); $(M3_RAM) values $(if $(findstring --at,$(RAM_ARGS)),--keys "$$keys") $(RAM_ARGS)

m3-rumble-trace: release ## What a pad's rumble makes of a Model 3 race: run SET= with KEYS= (as m3-ram-show; KEPT=, PARENTS=) and play frames AT=FROM,TO through the set's rumble; says how much of it rumbles and each bump (docs/force-feedback.md, "Finding what a Model 3 game knows")
	@mkdir -p out/scratch/m3-ram
	@$(M3_RAM_KEYS); $(M3_RAM) trace --keys "$$keys" --at $(or $(AT),1,9000) --file $(abspath out/scratch/m3-ram)/$(SET).trace
	$(LOCK_TEST) $(CARGO) test --no-run -p remodel-play
	$(LOCK_TEST) env REMODEL_M3_TRACE=$(SET):$(firstword $(subst $(comma), ,$(or $(AT),1,9000))):$(abspath out/scratch/m3-ram)/$(SET).trace MEMCAP=4G $(CAP) timeout 300 $(CARGO) test -p remodel-play m3::rumble::tests::over_a_trace -- --ignored --nocapture

m3-wheel-trace: release ## What a wheel would get from a Model 3 race: SET=, KEYS= and AT= as m3-rumble-trace, through wheel force and a made-up wheel: the most and the mean force, with a light hand on it and held to either side (docs/force-feedback.md, 10.1)
	@mkdir -p out/scratch/m3-ram
	@$(M3_RAM_KEYS); $(M3_RAM) trace --keys "$$keys" --at $(or $(AT),1,9000) --file $(abspath out/scratch/m3-ram)/$(SET).trace
	$(LOCK_TEST) $(CARGO) test --no-run -p remodel-play
	$(LOCK_TEST) env REMODEL_M3_TRACE=$(SET):$(firstword $(subst $(comma), ,$(or $(AT),1,9000))):$(abspath out/scratch/m3-ram)/$(SET).trace MEMCAP=4G $(CAP) timeout 300 $(CARGO) test -p remodel-play replay_a_model_3_trace -- --ignored --nocapture

m3-ram-pokes: release ## List a Model 3 set's pokes and cheats (crates/romset/src/games/pokes/model3/SET.txt; no ROM needed)
	@$(M3_RAM) pokes

M3_FILES := crates/romset/src/games/model3_files.rs

M3_SMOOTH_SETS ?= vf3a srally2 daytona2
m3-smooth: release ## Model 3 smooth motion's in-betweens (docs/hw/model3.md, "Smooth motion") for M3_SMOOTH_SETS (or SET=): each set's play-through script (tools/m3-playthrough.sh) to FRAMES= (default 4500), every picture listed as the player's lister lists it and its in-between at BETWEEN_T= (0.5) made: how many of the scene's models were reached from the same node and by the same model as in the picture before, what matched, what recording and an in-between cost (its list, and its draw on the GPU at twice the board's size), and a check that the polygons that moved are apart from both ends at the in-between and between them (it fails under 97% and 99%); a few in-betweens with their two ends as PNGs in out/scratch/m3-smooth/SET/between (needs a GPU)
	@for s in $(if $(filter command line,$(origin SET)),$(SET),$(M3_SMOOTH_SETS)); do \
		out=out/scratch/m3-smooth/$$s; mkdir -p $$out; \
		$(LOCK_RENDER) env REMODEL=$(REMODEL) ROM=$(ROM) EVERY=1000000 FRAMES=$(or $(FRAMES),4500) \
			tools/m3-playthrough.sh $$s $$out --between $(or $(BETWEEN_T),0.5) --list-each 2 \
			--between-shots $$out/between > $$out/run.txt 2>&1; status=$$?; \
		echo "$$s:"; grep -E "^(  in-betweens|    (pictures|matched|cost|drawn|check|frame [0-9]+:) )|^Error|--between" $$out/run.txt; \
		[ $$status = 0 ] || { echo "m3-smooth: $$s failed (out/scratch/m3-smooth/$$s/run.txt)"; exit 1; }; \
	done

m3-manifest: release ## Write the list of each Model 3 set's chips (name, size, the CRC-32 its zip records, the zip it is in), which a set is checked against when it opens, to crates/romset/src/games/model3_files.rs, from the zips in ROM (and ROM/model3); each set is loaded as the board, sound and music models load it, with the sets it borrows from, and the chips read are listed; a set with no zip keeps the list it has (one with no list either is left out and named); `magtruck`'s known other dumps (OTHER_DUMPS) are listed as the dumps they stand in for
	$(CAP) $(REMODEL) --rom $(ROM) m3-manifest > $(M3_FILES).new
	mv $(M3_FILES).new $(M3_FILES)
	rustfmt --edition 2021 $(M3_FILES)

m3-sound: release ## Run Model 3 set SET='s sound program on its sound board model (a 68000 and two SCSPs), and the MPEG music board of a set that has one, and write a WAV (M3_ARGS="--seconds 10 --wav out/scratch/s.wav"; "--sent-log FILE" replays the bytes a m3-boot run sent, written with its own --sent-log FILE; "--banks" lists the latch's writes and where the samples were read in each bank, "--slots S" each chip's sounding slots and their levels every S seconds, "--dis ADDR,COUNT" (hex) lists the program; docs/hw/model3.md, "The sound board")
	$(CAP) $(REMODEL) --rom $(ROM) m3-sound $(SET) $(PARENTS) $(M3_ARGS)

m3-playthrough: release ## A Model 3 title (SET=vf3a, vs2, scud, srally2, srally2x, daytona2, lemans24, harley; or an experimental one: lostwsga, lostwsgo, fvipers2, fvipers2o, spikeout, swtrilgy, swtrilgya, swtrilgyp, oceanhun, lamachin, dirtdvls, eca, ecau, ecaj, ecap, von2, magtruck, skichamp, bass, getbass, bassdx) played by a blind script from a coin to its end screens, on the board model with --ppc-jit: a picture every EVERY= triggers (60) and the sound commands in out/scratch/playthrough/SET/ (FRAMES= to shorten it; M3_ARGS added to m3-boot's; a linked racer is set to stand alone first; tools/m3-playthrough.sh, each game's page, "Play-through")
	REMODEL=$(REMODEL) ROM=$(ROM) EVERY=$(or $(EVERY),60) tools/m3-playthrough.sh $(SET) out/scratch/playthrough/$(SET) $(M3_ARGS)

m3-eca-case: release ## `eca`'s first case driven from a coin to the hospital by a fixed script (tools/m3-eca-case.sh, its keys tools/m3-eca-case.keys; the hold-health cheat held so the script's crashes do not lose the patient): the distance to the hospital (0 on arrival), the case's gate and the health at frames, and pictures of the arrival and the score in out/scratch/m3-eca-case/ (needs the ROMs; about a minute; docs/games/eca.md, "Play-through")
	REMODEL=$(REMODEL) ROM=$(ROM) tools/m3-eca-case.sh out/scratch/m3-eca-case

m3-hitch: release ## A Model 3 set's long frames (SET=, default swtrilgy): the play-through's script for FRAMES (3400) frames held to 60 a second, the JIT on the workers as the player has it, RUNS (3) times each in a first session (no hot-block list) and a later one, each without and with the JIT's scout; the frames over 16.7 ms of the board model's time, the longest and the state hash of each run (tools/m3-hitch.sh, docs/jit.md "The scout"; about a minute a run)
	REMODEL=$(REMODEL) ROM=$(ROM) FRAMES=$(or $(FRAMES),3400) RUNS=$(or $(RUNS),3) tools/m3-hitch.sh $(or $(SET),swtrilgy) $(or $(REMODEL_SCRATCH),out/scratch)/m3-hitch/$(or $(SET),swtrilgy)

m3-play: ## Model 3 set SET= (PARENTS= as m3-boot) in a window of its own, as far as the board model goes: the picture on the GPU, live sound, keys, mouse and gamepads; its settings, rankings and clock are kept in M3_KEPT (out/model3/SET/SET.kept; delete it, or use the menu's Factory settings, for a new cabinet; an older out/model3/SET.kept moves there) and a linked racer is set to stand alone the first time; F5 and F9 quick save and load the machine and its sound boards in out/model3/SET/saves/quick.save, and leaving it keeps where it was in saves/resume.save (M3_ARGS="--load-state FILE" starts from a state) ; Esc (the pad's Guide) opens the player's menu: quick save and load, the aspect, resolution and sound levels, and remapping the controls, kept with remodel-play's settings under model3/SET/ (the launcher, `make play`, lists the Model 3 sets and plays one in its own window the same way; M3_ARGS="--scale 2 --aspect 16:9 --no-sound --sound-db 5 --music-db -5 --keys SCRIPT --seconds 60 --shot FILE.png --stats --nav guide@5 --overlay full"; the command line's settings are for its run; --stats prints a line a second of where the time goes; F7 or --overlay compact|full the performance overlay, as remodel-play's; --shot with the menu open, or with --overlay, writes the window; docs/hw/model3.md, "A window to play in"). JIT=0 runs without the JIT; M3_ARGS are remodel-play's options, one command line for both boards (remodel-play --help). Agents: make hidden-play SECS=N GAME=SET M3=1, or the launcher's path: make hidden-play SECS=N GAME=SET PLAY_ARGS="--frames 600"
	$(call release_build,remodel-play)
	$(CAP) $(dir $(PLAY))remodel-play-m3 $(SET) $(PARENTS) --rom $(ROM) --kept $(M3_KEPT) $(if $(filter 0,$(JIT)),--no-jit) $(M3_ARGS)

##@ Bezel art (docs/bezel-art.md; the art and the contact sheets stay in out/, the recipes and prompts are in tools/bezel-art/)

bezel-gen: ## Make a frame's source image from tools/bezel-art/prompts/NAME.prompt (PROMPT=FILE for another) into out/bezel-art/gen/NAME.png with BACKEND= codex (default), openai (any OpenAI-compatible images API: BEZEL_GEN_BASE_URL, BEZEL_GEN_API_KEY or OPENAI_API_KEY, BEZEL_GEN_MODEL), openrouter (OPENROUTER_API_KEY, BEZEL_GEN_MODEL), comfyui (BEZEL_GEN_COMFYUI_URL, BEZEL_GEN_COMFYUI_WORKFLOW) or one in tools/bezel-art/backends.txt; keys only from the environment; the backend and prompt are recorded in NAME.png.gen.txt; a hosted backend sends the prompt to that service
	@test -n "$(NAME)" || { echo "bezel-gen: NAME= is required (the prompt tools/bezel-art/prompts/NAME.prompt)"; exit 2; }
	python3 -I tools/bezel-art/gen.py $(NAME) $(if $(BACKEND),--backend $(BACKEND)) $(if $(PROMPT),--prompt $(PROMPT))

bezel-cut: ## Cut a generated image into a frame with the window and glass made see-through, as RECIPE= says (a name in tools/bezel-art/recipes/ or a file): out/bezel-art/frames/RECIPE/NAME.webp; needs ImageMagick (magick or convert)
	@test -n "$(RECIPE)" || { echo "bezel-cut: RECIPE= is required (tools/bezel-art/recipes/NAME.recipe or a file)"; exit 2; }
	python3 -I tools/bezel-art/cut.py $(RECIPE)

bezel-sidecar: release ## Write the frame's sidecar from RECIPE= in the final syntax, each lamp and the streaks on the game's real signal where its table has one, the controls where it has none (GAME= overrides the recipe's game), then run `remodel bezel check` on the result
	@test -n "$(RECIPE)" || { echo "bezel-sidecar: RECIPE= is required"; exit 2; }
	REMODEL=$(abspath $(REMODEL)) python3 -I tools/bezel-art/sidecar.py $(RECIPE) $(if $(filter command line environment,$(origin GAME)),--game $(GAME))

bezel-sheet: release ## Draw frames in the player on a headless sway (no window) at 1440x1080, 1920x1080 and 2560x1080, idle and in play, into an HTML contact sheet in out/scratch/bezel-sheet/: RECIPE= its cut frame, or DIR= every frame in a folder (GAME= for frames not named for a set; SHEET_OPTS="--frames 3000 --idle-frames 300 --sizes 1920x1080"); needs ROM
	@test -n "$(RECIPE)$(DIR)" || { echo "bezel-sheet: RECIPE= or DIR= is required"; exit 2; }
	$(call release_build,remodel-play)
	$(LOCK_RENDER) env PLAY=$(abspath $(PLAY)) REMODEL=$(abspath $(REMODEL)) ROM=$(abspath $(ROM)) python3 -I tools/bezel-art/sheet.py $(if $(DIR),--dir $(DIR),$(RECIPE)) $(if $(filter command line environment,$(origin GAME)),--game $(GAME)) $(SHEET_OPTS)

bezel-art-test: ## The bezel art tools' own tests, no network, ROM or GPU: recipe parsing and checks, the sidecar the recipes give, request building and response parsing of every generation backend on canned JSON (no key ever in an error), and a cut of a synthetic image (skipped without ImageMagick)
	python3 -I -m unittest discover -s tools/bezel-art/tests -t tools/bezel-art

##@ Agents and shared-machine locks (docs/uplift/agent-environment.md)

lock-status: ## Who holds the build, test, render and emulate locks, who waits and for how long (tools/lock status; --json: LOCK_STATUS_ARGS=--json); a hand-typed `flock out/heavy.lock` shows too
	@$(LOCK) status $(LOCK_STATUS_ARGS)

hidden-play: ## Agents: run the player unseen for SECS (required, at most 600) on a Hyprland special workspace and wait for it to end, so no window is left behind, from a folder of its own with its own data folder (never out/'s settings and saves; GAME=, PLAY_ARGS; M3=1 plays Model 3 set GAME= as `remodel-play --model3 GAME`; JIT=0 runs without the JIT; PLAY_ARGS the player's options, one command line for both boards, as "--smooth on --refresh 144"; prints the player's output); the only way agents open a hidden player window
	$(call release_build,remodel-play)
	@test -n "$(SECS)" || { echo "hidden-play: SECS= is required (1..600)"; exit 2; }
	PLAY=$(PLAY) tools/hidden-play $(SECS) $(if $(GAME),$(if $(M3),--model3,--game) $(GAME)) --rom $(abspath $(ROM)) $(if $(filter 0,$(JIT)),--no-jit) $(PLAY_ARGS)

m3-leak-check: ## Agents: what a Model 3 session leaves in the player: SET= (default vf3a) started from the launcher and ended CYCLES= times (default 16) in one hidden window (tools/hidden-play, at most 600 s), with each session's resident, heap and shared memory and the growth a session (tools/m3-leak-check.sh; FRAMES=, EVERY=, M3_ARGS="--run-ahead 2" for the sessions' player)
	$(call release_build,remodel-play)
	PLAY=$(PLAY) FRAMES=$(FRAMES) EVERY=$(EVERY) M3_ARGS="$(M3_ARGS)" tools/m3-leak-check.sh $(SET) $(or $(CYCLES),16)

perf-check: ## Unattended performance check of this machine, 7 to 8 minutes (macOS, Linux, Windows): a few games played by themselves in the real player and the picture settings timed without a window, into one file to send back (PERF_FILE=, default remodel-perf-check-DATE.txt here); AGAINST=PLAYER compares another build's remodel-play; PERF_ARGS="--secs 20 --games daytona,fvipers --no-sweep --windowed" Opens fullscreen player windows (agents: run it on a headless sway, and TMPDIR=out/scratch/... for its data folders, which go in the system temp dir otherwise); (docs/usage.md, "Performance check")
	$(call release_build,remodel-play)
	tools/capped $(PLAY) --perf-check $(PERF_FILE) $(if $(wildcard $(ROM)/.),--rom $(abspath $(ROM))) $(if $(AGAINST),--against $(AGAINST)) $(PERF_ARGS)

# The GPU's part of the same for one game: every frame of a scripted run.
COST_FRAMES ?= 4000
COST_OPTS   ?= from=2400
frame-cost: release ## What each frame of GAME='s scripted run costs with no window: emulation, the geometrizer, the draw on the CPU and the GPU's time, by blocks of frames, the worst frames, the pipelines built, and how often the game draws a new picture (COST_FRAMES, COST_OPTS="from=2400 block=600 aa=4 temporal=100 render=50 hash=20 draws=2 csv=FILE"; docs/play.md, "What a frame costs"; needs a GPU)
	$(LOCK_RENDER) $(RUN) $(VIEW) --jit --no-diagnostics --input $(BENCH_INPUT) frame-cost $(COST_FRAMES) $(COST_OPTS)

FF_FRAMES ?= 4000
FF_OPTS   ?=
ff-trace: release ## What GAME sends its drive board (force feedback, motion) in a scripted run INPUT (default coin-start), a CSV line a frame beside the analog inputs and any RAM values: FF_FRAMES=N, FF_OPTS="from=F csv=FILE shots=F,F.. writes=ADDR hold=ADDR:u8:VALUE NAME=ADDR:u8|i16|f32.." (docs/force-feedback.md, section 7)
	$(RUN) --jit --no-diagnostics --fresh-eeprom --input $(or $(INPUT),coin-start) ff-trace $(FF_FRAMES) $(FF_OPTS)

windows: ## List reModel player windows on Hyprland: workspace, hidden or shown, age and GPU memory (each holds about 300 MiB; forgotten hidden ones fill the card)
	@python3 tools/windows.py

windows-close: ## Close the reModel player windows on hidden (special) workspaces; ALL=1 closes the visible ones too
	@python3 tools/windows.py --close $(if $(ALL),--all)

release-test: ## Test tools/release.sh bench-all with a fake remodel and make: a full pass, a child eating its stdin, a failing child, a wrong hash, a missing ROM (fails unless ALLOW_MISSING_ROMS=1) and a set inside its parent's archive
	@sh tools/release-test.sh

lock-test: ## Test tools/lock in a private lock folder: two holders of a one-slot class, a bounded wait that expires (exit 3, naming the holder), a dead holder cleared, three renders at once and a fourth waiting, nesting, status, the hand-typed heavy.lock honoured and not deadlocked
	@sh tools/lock-test.sh

capped-test: ## Test tools/capped: exit code, input and arguments pass through, a command over the cap is killed with what it started (skipped where there is no cap: Linux without a systemd user session)
	@sh tools/capped-test.sh

agent-env-test: release ## Slice A's acceptance test (docs/uplift/agent-environment.md), no ROM or GPU: with a build and a test run holding their locks, a pinned binary answers img stats, diff and sheet in under 2 s without waiting, make builds nothing for a given REMODEL, and studio and img commands give parseable {ok, code, error, data, warnings, next} answers with the exit codes 0, 1, 2 and 3; AGENT_ENV_BIN=FILE tests another binary
	@sh tools/agent-env-test.sh $(or $(AGENT_ENV_BIN),$(CURDIR)/$(REMODEL))

agent-setup: ## Set up this checkout or worktree for an agent: link rom/, copy each game's EEPROM from the main checkout, make out/scratch/agent-ACTOR, write out/agent.env (its own target-agents/ACTOR/, REMODEL, a private output folder for run); ART=1 pins a prebuilt binary (agent-bin) so no build is needed; prints what is available as JSON
	@tools/agent-setup $(if $(ART),--art) $(if $(ACTOR),--actor $(ACTOR))

agent-bin: ## Build the remodel CLI once and keep a read-only copy in out/bin/COMMIT/ (never overwritten; a changed tree adds a hash to the folder name); art agents run it with REMODEL=out/bin/COMMIT/remodel and never build
	$(call release_build,remodel)
	@tools/agent-setup bin

##@ ROM tools (need a user-supplied dump in ROM=)

games: release ## List games with manifests
	$(CAP) $(REMODEL) games

inputs: release ## The game's inputs: names for INPUT=, ports and channels, default keys and pad bindings
	$(CAP) $(REMODEL) --game $(GAME) inputs

verify: release ## Check every chip in ROM= against known-good hashes
	$(RUN) verify

scan: release ## List the sets in ROM= (MAME zips or folders) and check the supported ones
	$(RUN) scan

colour-survey: release ## Each game's colour translation tables as it fills them (tile column 0x40: unfilled, identity, line from a floor, curve; the 3D tables' shape; whether they change between the checkpoints): a line a game from runs of coin-start to each of CHECKPOINTS="n n" (instruction counts, default 100000000 300000000 800000000); GAMES="a b" for some, JIT=1; (docs/hw/model2.md, "Colour")
	python3 -I tools/colour-survey.py --remodel $(REMODEL) --rom $(ROM) --capped $(CAP) $(if $(GAMES),--games "$(GAMES)") $(if $(CHECKPOINTS),--steps "$(CHECKPOINTS)") $(if $(JIT),--jit)

boot: release ## Print the i960 boot record and system-table entry points
	$(RUN) boot

link-run: release ## Experimental, off by default: NODES (default 2; up to 4 srallyc, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, skisuprg, 7 stcc, 8 daytona, 2 von) real machines of GAME (srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, von, stcc, skisuprg: games with an entry in crates/romset/src/games/link.rs) in one process joined by a link hub, run in lockstep, the game's link role setting patched per node (master first); writes side-by-side pictures and the handshake and block log to OUT (FRAMES, INPUT0, INPUT1 or INPUT, DELAY = frames the other nodes' blocks take, default 1, SHOT_EVERY, LINK_OPTS="--save-at F FILE --load FILE --drop-at F --freeze NODE:F --trace NODE --shot-at F,F"; docs/hw/link-board.md)
	$(RUN) --out $(OUT) $(if $(INPUT),--input $(INPUT)) link-run --nodes $(or $(NODES),2) --frames $(or $(FRAMES),6000) --delay $(or $(DELAY),1) $(if $(SHOT_EVERY),--shot-every $(SHOT_EVERY)) $(if $(INPUT0),--input0 $(INPUT0)) $(if $(INPUT1),--input1 $(INPUT1)) $(LINK_OPTS)

link-net: release ## Networked link play without a window: one machine of GAME (srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, von, stcc, skisuprg) here, the others on other hosts, the blocks over UDP in lockstep: NET="--host 47890 --nodes 2 --delay 3" on one host, NET="--join HOST:PORT" on the others (FRAMES, INPUT; fault injection --loss --latency --jitter --dup; prints this node's state hash as link-run does; docs/play.md, "Network link play")
	$(RUN) --out $(OUT) $(if $(INPUT),--input $(INPUT)) link-net $(NET) --frames $(or $(FRAMES),3000)

link-browse: release ## List the hosts of a network link game found on this network (mDNS and broadcast; SECS to look, default 3; GAME to judge which could be joined): name, game, players, address, version, ROM hash, delay and whether this machine can join each (docs/play.md, "Network link play")
	$(RUN) link-net --browse $(or $(SECS),3)

link-net-test: release ## Networked link play over loopback, two processes per case, srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h and overrev, and von, stcc and skisuprg (GAMES; also the variants daytonas, daytonase, indy500d, indy500to): each host's state hash equals link-run's for its node, clean, under 5% loss with 50 ms jitter and under Wi-Fi-like faults (bursts, reordering, stalls, conditions changing over the run: ONLY="wifi-presets wifi-phases"); player names in the lobby and the messages, the host found by mDNS (--browse) with its TXT record before it is joined; a polite leave, a kill, a settings byte that differs and a damaged record end cleanly with a message; a host's own settings file (made by `link-net --write-settings`, read by `--eeprom`) reaches the joiner in every game (the EEPROM games' 128-byte file checked for the game's header and checksums too), a damaged file is refused and with `--fallback` the defaults run; the delay D changing mid-session (a scripted plan under faults, and the adaptive rule paced at the arcade rate on the player's pacer with Wi-Fi-like faults, in both delay profiles, where D rises to no more than the profile's ceiling, and on a clean link does not, busy machine or not; each host's hash equals `link-run --delay-at` with the logged schedule), and players leaving mid-race with two and three hosts (also with a delay change in flight) (a polite leave, a kill, the host leaving; with the leaver's newest records held back from one survivor so the other must relay them): the survivors run to the last frame and end on the hashes of `link-run --leave NODE:F` for the drop frame they logged (needs the ROMs; about 5 minutes a game)
	tools/link-net-test.sh $(CURDIR)/$(REMODEL) $(ROM) out/link-net-test $(GAMES)

link-sim: ## The network link simulator (no ROMs, no network, a few seconds): whole sessions of the real session, boundary exchange, delay rule (both profiles, sharp and smooth, against the link review's delay scenarios ctl-1 to 6, Wi-Fi spikes, the Over Rev spike and a machine whose game stops a moment, #54) and (in the player) its holds, slip and verdict, on a made-up clock and network, the same every run; a line per machine and scenario (crates/linknet/tests/sim, crates/play/src/netsim.rs; docs/hw/link-board.md section 12.8)
	$(LOCK_TEST) $(CARGO) test -p remodel-linknet --test sim -- --nocapture --test-threads 1
	$(LOCK_TEST) $(CARGO) test -p remodel-play netsim -- --nocapture --test-threads 1

link-slow-redraw-test: ## Network link play (GAME, default srallyc) with the joiner's, then the host's, redraws held 50 ms apart (REMODEL_TEST_REDRAW_MS) in two real players on private headless sways: the late machine must keep 90% speed or more (rc6 made 68%); a real-time run of about 2 minutes
	$(call release_build,remodel-play)
	$(LOCK_RENDER) tools/link-slow-redraw-test.sh $(abspath $(PLAY)) $(abspath $(ROM)) out/link-slow-redraw-test $(if $(filter command line environment,$(origin GAME)),$(GAME),srallyc)

link-boot-matrix: ## Network link play's boot under real-player conditions, over loopback, every link game (GAMES, default all 11; SCENARIOS, default "a b c d e es f3 f4": clean, joiner 5 s late, host 5 s late, joiner redraws 50 ms apart, faults in the handshake window on the sharp delay profile and on smooth (es, run 80 s past link ready), 3 and 4 nodes; also d5 and d8, d with frames costing 5 or 8 ms more, and db, redraws holding the joiner's main thread 12 ms): real remodel-play players, each on its own headless sway, started with coin and start; judged per run: link ready in every player, speed from 5 s on and the lowest 5 s window, verdicts and drops; clean and slow-joiner cases: D never above its start, held share under 2%, no underrun clean (slow joiner: the clean run's + 1; d also the host's round-trip p95 within 5 ms of clean); spikes (e run 30 s past link ready): the lateness target never above D for 5 s, no raise more than 1 over it, the profile's ceiling, and back at 2 after the calm, timed by the change (sharp within 10 s, smooth within 60 s; a run too short after the calm is noted not judged); writes OUT/boot-matrix-report.md (about 6 minutes a game; needs the ROMs, the GPU and sway; at most 4 players at once, each capped at MEMCAP)
	$(call release_build,remodel-play)
	$(LOCK_RENDER) tools/link-boot-matrix.sh $(abspath $(PLAY)) $(abspath $(ROM)) $(abspath $(or $(REMODEL_SCRATCH),out/scratch))/link-boot-matrix $(GAMES)

link-race-check: ## Judge a network race between real machines from their --perf-log files, LOGS="HOST.log JOINER.log ..." (the host's first): per machine, from 60 s in (WARMUP=S), speed 99%+ with no 5 s window under 95%, held share under 2%, at most 2 underruns per 10 min (a pause, a second with no frame made or a gap in the lines at the frames a machine logged a pause at, is left out of the speed, the windows and the underruns with its partial edge seconds, and listed; any other freeze fails), at most 4 changes of D (smooth: in the race; sharp, built to come back down in seconds: 4 a spike episode), none more than 1 over the lateness target, the host's target never above D for 5 s, D back at the lobby's D within 10 s of a calm (smooth: 60 s), no Network lateness verdict while the target fits D and D is under the profile's ceiling (at sharp's 5, lateness beyond it is held by design); then each machine's verdicts with their times (docs/play.md, "Network link play")
	python3 -I tools/link-boot-matrix.py race $(LOGS)

link-judges-test: ## The judges of link-boot-matrix and link-race-check on made-up logs (pauses at every alignment, slowdowns, underruns, D's back-down, verdicts against the lateness), a second; part of check and check-changed
	@python3 -I tools/link-boot-matrix.py selftest

mutants: ## The link code's named mutants (tools/mutants.json: the link review's must-kills D1b D2 D4 S2 P7 P29 P33, the pacer's, the setup's and the judges'), each a small change a test must catch: per mutant the tests are built (`cargo test --no-run`), then run under MEMCAP=4G tools/capped and a 300 s timeout (a mutant killed by either counts as killed; one that does not build counts as neither); MUTANTS="ID..." runs those only; fails if any survives or no longer applies; not part of check (about ten minutes)
	$(LOCK_TEST) env CARGO="$(CARGO)" python3 tools/mutants.py $(MUTANTS)

link-free-play-test: release ## Free play in linked play, srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, overrevb, von, stcc and skisuprg (GAMES; also the variants daytonas, daytonase, indy500d, indy500to): a two-node race started with start presses only (no coins) on the game's own FREE PLAY setting: deterministic, differs from the same inputs without it, and over loopback a host with --free-play and a joiner without end on link-run's hashes; race pictures in out/link-free-play-test/GAME/captures (needs the ROMs; about a minute a game)
	tools/link-free-play-test.sh $(CURDIR)/$(REMODEL) $(ROM) out/link-free-play-test $(GAMES)

operator-settings-test: ## The cabinet settings tables against the record each game saves when it first boots: every row reads, and the checksums sealed again are the game's (needs the ROMs; a few minutes; docs/play.md, "Cabinet settings")
	$(LOCK_BUILD) $(CARGO) test --release -p remodel-model2 --test opsettings --no-run
	$(LOCK_TEST) env MEMCAP=4G $(CAP) timeout 900 $(CARGO) test --release -p remodel-model2 --test opsettings -- --ignored --nocapture

m3-operator-settings-test: ## The Model 3 cabinet settings tables (scud, srally2 ...) against the record each set saves as a new cabinet: every row reads, every choice writes a record the game's check takes, and a set started from a changed kept file keeps the change, for the first row and every choice of the coin rows (coins, credits, coin chutes; SETS="harleyb vf3d" those alone; needs the ROMs; about ten minutes, six sets at once; docs/play.md, "Cabinet settings")
	$(LOCK_BUILD) $(CARGO) test --release -p remodel-model3 --test opsettings --no-run
	$(LOCK_TEST) env MEMCAP=6G $(CAP) timeout 2400 $(CARGO) test --release -p remodel-model3 --test opsettings -- --ignored --nocapture

link-record-test: release ## The settings records linked play writes against what the games write, manxtt, indy500, motoraid, waverunr, sgt24h, overrev and overrevb, and von, stcc, stcca, stccb and skisuprg (GAMES; also the variants daytonas, daytonase, indy500d, indy500to): the checksum of each copy of the record the game saves from its test menu, the role bytes of a two-node link-run surviving in the game's own EEPROM, and a changed setting's save (docs/hw/eeprom-records.md; needs the ROMs; about 2 minutes)
	tools/link-record-test.sh $(CURDIR)/$(REMODEL) $(ROM) out/link-record-test $(GAMES)

link-pack-test: release ## Packs in linked play, daytona by default (GAMES; also srallyc, manxtt, indy500): the split-screen player's combined hash equals link-run's with no pack, a synthetic pack (the game's textures inverted, made here) on both views, on view 1 only, on view 2 only and on none (--link-pack), and the picture shows the pack in just the views asked for (opens a window briefly; needs a GPU and the ROMs; a few minutes a game; docs/play.md, "Link play")
	$(call release_build,remodel-play)
	tools/link-pack-test.sh $(CURDIR)/$(REMODEL) $(CURDIR)/$(PLAY) $(ROM) out/link-pack-test $(GAMES)

link-trace: release ## Experimental, off by default: run GAME with a link board fitted (LINK=idle, or LINK=fake,ID,TOTAL: a partner that mirrors the game's own block; LINK_DELAY, LINK_FREEZE, LINK_DROP: frames) and write every access to 0x1A00000-0x1A1FFFF to OUT/link-trace.txt (INPUT, STEPS, SNAP as `run`; docs/hw/link-board.md)
	REMODEL_LINK=$(or $(LINK),idle) REMODEL_LINK_DELAY=$(LINK_DELAY) REMODEL_LINK_FREEZE=$(LINK_FREEZE) REMODEL_LINK_DROP=$(LINK_DROP) $(RUN) $(if $(INPUT),--input $(INPUT)) run $(STEPS) $(SNAP)

disasm: release ## Linear disassembly: make disasm ADDR=0x6f0 COUNT=64
	$(RUN) disasm $(ADDR) $(COUNT)

analyze: release ## Recursive-descent code discovery; listing goes to OUT=
	$(RUN) analyze $(OUT)/program.lst

run: release ## Boot and report; PNG every SNAP frames; scripted INPUT (see remodel usage; INPUT=coin-start coins up and starts)
	$(RUN) $(VIEW) $(if $(PACK),--texture-pack $(PACK)) $(if $(INPUT),--input $(INPUT)) run $(STEPS) $(SNAP)

assets: release ## Extract topskatr's art for review: capture sessions, then distinct textures, screens and contact sheets in OUT/assets (about 15 min)
	rm -rf $(OUT)/assets && mkdir -p $(OUT)/assets/raw
	$(RUN) --out $(OUT) --dump-textures $(OUT)/assets/raw/attract run 900000000 20 > $(OUT)/assets/raw/attract.log
	cp -r $(OUT)/frames $(OUT)/assets/frames-attract
	$(RUN) --out $(OUT) --dump-textures $(OUT)/assets/raw/menus --input $(ASSET_MENUS) run 480000000 10 > $(OUT)/assets/raw/menus.log
	cp -r $(OUT)/frames $(OUT)/assets/frames-menus
	$(RUN) --dump-textures $(OUT)/assets/raw/novice --input coin1@1100-1104,start@1250-1254,$(ASSET_STEER) \
		run $(ASSET_RACE_STEPS) 15 > $(OUT)/assets/raw/novice.log & \
	$(RUN) --dump-textures $(OUT)/assets/raw/expert --input coin1@1100-1104,start@1250-1254,selright@1330-1336,$(ASSET_STEER) \
		run $(ASSET_RACE_STEPS) 15 > $(OUT)/assets/raw/expert.log & \
	wait
	python3 -I tools/asset-review.py $(OUT)/assets

dump-textures: release ## Coin-start-race run dumping every 3D texture and tile pattern drawn (each 60 frames) to OUT/texdump
	rm -rf $(OUT)/texdump
	$(RUN) $(VIEW) --dump-textures $(OUT)/texdump --input $(BENCH_INPUT) run $(BENCH_STEPS) 60

# Batch upscaling of OUT/texdump into a texture pack (docs/texture-packs.md,
# "Batch upscaling"). UPSCALER: an external tool's command with {in}, {out}
# and {scale} filled in, run once over the directory (empty: built-in
# bicubic), e.g.
#   UPSCALER='realesrgan-ncnn-vulkan -i {in} -o {out} -s {scale} -n realesrgan-x4plus -g 1 -f png'
# TILES: model | builtin | nearest | skip (how 8x8 tiles are scaled);
# COLOUR: match (put the dump's low-frequency colour back, keeping the
# upscaler's detail) | keep (the upscaler's colours as they come);
# MIN_USES: leave out dumps drawn fewer times; MAX_SIDE: largest pack image
# side; FORCE=1: redo everything (after changing settings).
SCALE    ?= 4
UPSCALER ?=
TILES    ?= model
COLOUR   ?= match
MIN_USES ?= 1
MAX_SIDE ?= 4096
FORCE    ?=
TEXDUMP  ?= $(OUT)/texdump
TEXPACK  ?= $(OUT)/texpack-$(SCALE)x
# Through the environment, so the template's quotes reach the tool as written.
upscale-textures: export UPSCALER_CMD = $(UPSCALER)
upscale-textures: release ## Upscale TEXDUMP (default OUT/texdump, from dump-textures) into texture pack TEXPACK (OUT/texpack-SCALEx) with UPSCALER= (empty: built-in); wrap-aware padding, colour matched to the dump (COLOUR=keep: off), hard alpha, only new or changed dumps
	$(CAP) $(REMODEL) --game $(GAME) texpack-upscale $(TEXDUMP) $(TEXPACK) --scale $(SCALE) --tiles $(TILES) --colour $(COLOUR) \
		--min-uses $(MIN_USES) --max-side $(MAX_SIDE) --work out/scratch/texpack-upscale-$(GAME) \
		$(if $(UPSCALER),--upscaler "$$UPSCALER_CMD") $(if $(FORCE),--force)

# Normal maps for texture pack TEXPACK (docs/texture-packs.md, "Material
# maps"). NORMALGEN: an external tool's command with {in} and {out} filled
# in, run once over the directory (empty: built-in, from luminance);
# NORMAL_Y: which way its green points (up|down); STRENGTH, DETAIL: the
# built-in's slope gain and the width in texels of brightness changes kept
# out of the relief (empty: the tool's defaults, 2 and 8). TEXDUMP= (empty: the
# pack's own images) gives wrap=, surf= and uses=.
NORMALGEN ?=
NORMAL_Y  ?= up
STRENGTH  ?=
DETAIL    ?=
pack-materials: export NORMALGEN_CMD = $(NORMALGEN)
pack-materials: release ## Make normal maps for texture pack TEXPACK from its images (or TEXDUMP's where it has none) with NORMALGEN= (empty: built-in, from luminance); STRENGTH (default 2), DETAIL (default 8), MIN_USES, FORCE; wrap-aware, neutral under cut-outs, one per surface, keeps hand-made and edited maps, skips the textures listed in the pack's materials-exclude.txt; a starting point to edit by hand
	$(CAP) $(REMODEL) --game $(GAME) texpack-materials $(TEXPACK) $(if $(TEXDUMP),--dump $(TEXDUMP)) \
		--min-uses $(MIN_USES) --work out/scratch/texpack-materials-$(GAME) \
		$(if $(STRENGTH),--strength $(STRENGTH)) $(if $(DETAIL),--detail $(DETAIL)) \
		$(if $(NORMALGEN),--normalgen "$$NORMALGEN_CMD" --normal-y $(NORMAL_Y)) $(if $(FORCE),--force)

# pack-lint checks against a dump only when TEXDUMP is given.
pack-lint: release ## Check texture pack PACK= against the pack format, no ROM or GPU: pack.txt, file names, index.txt, every PNG decodes within MAX_SIDE, image and map proportions, unit normals, maps under cut-outs, materials-exclude.txt entries, specular and gloss maps (a note: loaded, no effect yet), GPU memory against the budgets (TEXDUMP= adds mirror and repeat seams, never-drawn and image-or-surface checks); fails on errors
	$(if $(PACK),,$(error pack-lint needs PACK=DIR, a texture pack))
	$(CAP) $(REMODEL) pack-lint $(PACK) --max-side $(MAX_SIDE) \
		$(if $(filter command line environment,$(origin TEXDUMP)),--dump $(TEXDUMP))

play: ## Play in a native window: the launcher (the games one at a time or as a wall of posters, live attract previews, quick resume, saves, settings), or straight into GAME= if given; GPU, live sound, gamepads, Esc menu, save states (on the JITs; JIT=0: without them; RECOMP=1 JIT=0: recompiled code; PLAY_ARGS); PLAYERS=2..4 with GAME= (srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev): that many linked machines on one split screen, one controller each (docs/play.md, "Link play")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) $(if $(filter command line environment,$(origin GAME)),--game $(GAME)) $(if $(PLAYERS),--players $(PLAYERS)) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) $(PLAY_ARGS)

link-listen: ## A listening sample for the network sound trim: two Daytona players on loopback under spiky Wi-Fi faults, one with a window and sound (TRIM=0.03 the trim at its 3% limit, 0.01 the old 1%; 150 s; docs/play.md, network audio)
	$(call release_build,remodel-play)
	tools/link-listen.sh $(PLAY) $(or $(TRIM),0.03)

# `make joy-dump`: how long to listen (seconds).
JOY_SECS ?= 20
wheel-test: ## Steering wheel push test, in the terminal (experimental, Linux): the wheel that steers indy500 moves by itself, small pushes each way, and is asked about; needed once before --wheel-force gives any force (docs/wheel-force.md)
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --wheel-force-test

virtual-wheel-test: ## Wheel force's device tests on a virtual wheel made through uinput (Linux; makes an input device for a few seconds, never touches a real one; prints SKIPPED where it can't; not part of check)
	$(LOCK_TEST) $(CARGO) test --no-run -p remodel-play
	$(LOCK_TEST) env MEMCAP=4G $(CAP) timeout 600 $(CARGO) test -p remodel-play wheel_force::virtual_tests::v -- --ignored --test-threads=1 --nocapture

wheel-rom-test: ## Wheel force against the games themselves: indy500 silent in attract and the test menu, a race's forces, the same state hashes with it on; the previews' forces in a race (needs the ROMs; a few minutes)
	$(LOCK_TEST) $(CARGO) test --no-run -p remodel-play
	$(LOCK_TEST) env MEMCAP=4G $(CAP) timeout 900 $(CARGO) test -p remodel-play wheel_force::tests::t1 -- --ignored --nocapture

wheel-sim: ## Wheel force on made-up wheels let go, held, reversed and driven: how often it misses its limits (docs/force-feedback.md, 9.4; SET=last the held-back set, not to be tuned to)
	$(LOCK_TEST) $(CARGO) test --release --no-run -p remodel-play
	$(LOCK_TEST) env MEMCAP=4G $(CAP) timeout 900 $(CARGO) test --release -p remodel-play wheel_force::ride_tests -- $(or $(SET),long)_sweeps --ignored --nocapture

wheel-replay: ## Play an --ff-log of indy500 (LOG=FILE) through wheel force's mapping and a made-up wheel: the most force and how far it turned
	$(LOCK_TEST) $(CARGO) test --no-run -p remodel-play
	$(LOCK_TEST) env REMODEL_WHEEL_REPLAY=$(abspath $(LOG)) MEMCAP=4G $(CAP) timeout 300 $(CARGO) test -p remodel-play wheel_force::tests::replay_a_log -- --ignored --nocapture

joy-dump: ## Print every raw event of the connected controllers (wheels, pedals, anything gilrs sees) with its native code and value for JOY_SECS= seconds (default 20), no game and no window: what a device sends, for a bug report (docs/play.md, "Controller check")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --joy-dump $(JOY_SECS)

joy-replay: ## Play GAME= (default daytona) with the controllers of a `make joy-dump` output, DUMP=FILE, as if they were connected: to try a wheel nobody has at hand (default: the made-up Windows wheel the tests use; PLAY_ARGS; docs/play.md, "Wheels, pedals and other devices")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --game $(if $(filter command line environment,$(origin GAME)),$(GAME),daytona) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) --joy-replay $(or $(DUMP),crates/play/src/joy/fixtures/synthetic-windows.txt) $(PLAY_ARGS)

# `make gun-dump`: how long at most (seconds).
GUN_SECS ?= 180
gun-dump: ## Open a full-screen window that asks for a few shots with each light gun and write what every mouse-like device sends to gun-dump.txt (it says where), for GUN_SECS= seconds at most (default 180; Esc ends it), no game: for a bug report (docs/play.md, "Controller check")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --gun-dump $(GUN_SECS)

stick-log: ## Play with a log of the gamepad's sticks and triggers, to measure how noisy a pad is: hold the stick still for 5 s, then steer; a CSV line a frame to STICK_LOG (default out/stick-log.csv) and, on quitting, each stick's mean, spread and largest offset at rest (GAME= to pick the game, default daytona; docs/play.md, "Measuring a pad")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --game $(if $(filter command line environment,$(origin GAME)),$(GAME),daytona) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) --stick-log $(or $(STICK_LOG),out/stick-log.csv) $(PLAY_ARGS)

pad-test: ## Check a pad's sticks and triggers reach the game on both boards: a virtual pad on uinput (tools/vpad.py, a DualSense as Linux lists it) steers and presses both triggers in daytona (Model 2) and daytona2 (Model 3), played unseen (hidden-play), and each game's --stick-log must show them (PAD_GAMES="srallyc m3:srally2" for others; needs Hyprland and a writable /dev/uinput; tools/pad-test.sh)
	$(call release_build,remodel-play)
	PLAY=$(PLAY) PAD_GAMES="$(PAD_GAMES)" tools/pad-test.sh

named-device-test: ## Check a wheel's steering, pedals and buttons reach the game on both boards from one set-up: a virtual wheel on uinput (tools/vpad.py --wheel, a named device), set up once in a fresh data folder's devices.txt and controls/kind-driving.txt, turned and pressed in daytona (Model 2) and daytona2 (Model 3), played unseen (hidden-play); each game's --stick-log must show it in its named-device columns (WHEEL_GAMES="srallyc m3:srally2" for others; needs Hyprland and a writable /dev/uinput; tools/named-device-test.sh)
	$(call release_build,remodel-play)
	PLAY=$(PLAY) WHEEL_GAMES="$(WHEEL_GAMES)" tools/named-device-test.sh

# `make perf-log`: where its log goes (empty: the default name).
PERF_LOG ?=
perf-log: ## Run GAME= (default topskatr) in the player for SECS= (default 30) from power-on with the coin-start input and --perf-log, and print where the log is (PERF_LOG=FILE: write there; default <data>/perf/GAME-YYYYMMDD-HHMMSS.log, the last 20 kept); PLAY_ARGS; opens a window (agents: make hidden-play SECS=N PLAY_ARGS="--perf-log --input coin-start --seconds N")
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --game $(GAME) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) --input coin-start --seconds $(or $(SECS),30) --perf-log $(PERF_LOG) $(PLAY_ARGS)

# Recordings (docs/replay.md): a session as text, replayed headless.
RECORDING ?=
RECORD_NAME ?=
record: ## Play GAME= (default topskatr) and record it (from power-on, or START=resume|quick|slotN from the game's Continue, quick save or a slot: the state is kept beside the recording, and states you load while playing are kept too) to out/GAME/recordings/RECORD_NAME.rmrec, a Model 3 set to out/model3/SET/recordings/ (default name GAME-YYYYMMDD-HHMMSS; HASH_EVERY=N frames between state hashes, default 600): the input bytes each frame ran with, the hashes and your player events (menu, settings, window, saves, cheats), with the perf log beside it as NAME.perf.log and your EEPROM as NAME.eeprom if it is not the factory one; replay it with make replay RECORDING=. Not with run-ahead or link play; PLAY_ARGS (docs/replay.md; the recordings are your own play and never committed)
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --game $(GAME) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) $(if $(START),--start-from $(START)) --record $(RECORD_NAME) $(if $(HASH_EVERY),--hash-every $(HASH_EVERY)) $(PLAY_ARGS)

replay: release ## Replay RECORDING=FILE.rmrec exactly, without a window or GPU (the game is the recording's; JIT on): its input bytes frame by frame, every state hash in it checked; prints frames, final hash, speed and ok or diverged (exit 1, naming the frames it went wrong in; docs/replay.md)
	@test -n "$(RECORDING)" || { echo "replay: RECORDING=FILE.rmrec is required (make record GAME= makes one)"; exit 2; }
	$(CAP) $(REMODEL) --rom $(ROM) --jit replay $(RECORDING)

replay-check: release ## Replay every recording under out/GAME/recordings/ and out/model3/SET/recordings/ (RECORDINGS="files" to choose) and fail if any diverges: the regression check for emulation changes; skips with a note when there are none (they are your own play, never committed, so `make check` does not run it)
	@CAP=$(CAP) REMODEL=$(REMODEL) ROM=$(ROM) sh tools/replay-check.sh $(RECORDINGS)

m3-replay-test: release ## Record and replay of Model 3 sets (docs/replay.md, "Model 3 sets"; tools/m3-replay-test.sh): the hidden player records a scripted srally2 race, an oceanhuna game with a save, a load and a restart in it, and a srally2 race with a cheat on, each replayed headless and in the player to its state hashes, and a recording with one input changed must be seen to diverge (CASES="race gun cheat"; needs the ROMs and a GPU; about a minute)
	@REMODEL=$(REMODEL) PLAY=$(PLAY) ROM=$(ROM) OUT=$(or $(REMODEL_SCRATCH),out/scratch)/m3-replay-test $(LOCK_RENDER) tools/m3-replay-test.sh

replay-live: ## Replay RECORDING=FILE.rmrec in the real player at the arcade's speed on a private headless sway (tools/headless-sway: no window, its own data folder; SWAY_MODE=WxH@HZ, SECS= the time limit, default 300) with --perf-log (written beside the recording as NAME.live-STAMP.perf.log): EVENTS=frame (default; menu, settings and window events at their game frame, the menu's pause skipped) or wall (at their recorded time); every state hash is checked as it goes, a wrong one flagged diverged and exit 1; a real-time run, as long as the recording (docs/replay.md; PLAY_ARGS)
	$(call release_build,remodel-play)
	@test -n "$(RECORDING)" || { echo "replay-live: RECORDING=FILE.rmrec is required (make record GAME= makes one)"; exit 2; }
	$(LOCK_RENDER) tools/headless-sway -s $(if $(SWAY_MODE),-r $(SWAY_MODE)) -t $(or $(SECS),300) -- $(CAP) $(abspath $(PLAY)) --rom $(abspath $(ROM)) $(if $(filter 0,$(JIT)),--no-jit) --replay $(abspath $(RECORDING)) $(if $(EVENTS),--events $(EVENTS)) $(PLAY_ARGS)

# The launcher in the desktop's app menu, running this checkout's player
# (from the repo, so it finds rom/ and keeps its files in out/).
APPS_DIR ?= $(or $(XDG_DATA_HOME),$(HOME)/.local/share)/applications
ICONS_DIR ?= $(or $(XDG_DATA_HOME),$(HOME)/.local/share)/icons/hicolor/512x512/apps

install-desktop: ## Add reModel to the desktop's app menu: builds the player (RECOMP=1: recompiled) and writes a .desktop entry and icon that run it from this checkout
	$(call release_build,remodel-play)
	mkdir -p "$(APPS_DIR)" "$(ICONS_DIR)"
	cp assets/reModel-icon.png "$(ICONS_DIR)/remodel.png"
	printf '%s\n' '[Desktop Entry]' 'Type=Application' 'Name=reModel' \
		'GenericName=Arcade player' 'Comment=Sega Model 2 games, recompiled' \
		'Exec=$(CURDIR)/$(PLAY) --rom $(abspath $(ROM))' 'Path=$(CURDIR)' \
		'TryExec=$(CURDIR)/$(PLAY)' 'Icon=remodel' 'Terminal=false' \
		'Categories=Game;Emulator;' 'StartupWMClass=remodel' 'StartupNotify=true' \
		> "$(APPS_DIR)/remodel.desktop"
	@echo "install-desktop: $(APPS_DIR)/remodel.desktop runs $(CURDIR)/$(PLAY)"

uninstall-desktop: ## Remove the app-menu entry and icon that install-desktop wrote
	rm -f "$(APPS_DIR)/remodel.desktop" "$(ICONS_DIR)/remodel.png"

# `make dist`: interpreter only, so no game-derived recompiled code is
# linked in; a target dir of its own keeps the stripped profile apart.
# DIST_TARGET= builds for another target (x86_64-apple-darwin on an Apple
# silicon Mac, its std from `rustup target add`). Windows gets a .zip with
# remodel-play.exe (7-Zip packs it), everything else a .tar.gz.
DIST_TARGET_DIR := target/dist
DIST_OUT        ?= out/dist
DIST_TARGET     ?=

dist: ## Distributable player for this platform (interpreter only, stripped; DIST_TARGET= another target) -> out/dist/remodel-VERSION-TARGET.tar.gz (.zip on Windows)
	@test -z "$(RECOMP)" || { echo "make dist builds the interpreter only: recompiled code is derived from the game, so it isn't distributed (drop RECOMP=1)"; exit 1; }
	CARGO_TARGET_DIR=$(DIST_TARGET_DIR) CARGO_PROFILE_RELEASE_DEBUG=false CARGO_PROFILE_RELEASE_STRIP=true \
		$(CARGO) build --release --locked --manifest-path Cargo.toml -p remodel-play $(if $(DIST_TARGET),--target $(DIST_TARGET))
	@$(CARGO) tree --locked --manifest-path Cargo.toml -p remodel-play -i remodel-recomp --prefix none | head -1 | grep -q "crates[/\\]recomp)" \
		|| { echo "dist: remodel-recomp isn't the crates/recomp stub: recompiled code in the dist build"; exit 1; }
	@set -e; \
	version=$$($(CARGO) pkgid -p remodel-play | sed 's/.*[@#]//'); \
	rev=$$(git describe --tags --always --dirty 2>/dev/null || true); \
	[ "$$rev" != "v$$version" ] || rev=; \
	target=$(DIST_TARGET); target=$${target:-$$(rustc -vV | sed -n 's/^host: //p')}; \
	case $$target in *windows*) exe=.exe ;; *) exe= ;; esac; \
	name=remodel-$$version$${rev:+-$$rev}-$$target; \
	dir=$(DIST_OUT)/$$name; \
	rm -rf $$dir $$dir.tar.gz $$dir.zip; mkdir -p $$dir; \
	cp $(DIST_TARGET_DIR)/$(if $(DIST_TARGET),$(DIST_TARGET)/)release/remodel-play$$exe $$dir/; \
	cp recomplauncher.json $$dir/; \
	for l in $(wildcard LICENSE*); do cp $$l $$dir/; done; \
	$(PYTHON) -I tools/notices.py remodel-play $$target $$dir/THIRD-PARTY-NOTICES.txt; \
	sed -e "s|@VERSION@|$$version$${rev:+ ($$rev)}|" -e "s|@TARGET@|$$target|" crates/play/dist-README.txt > $$dir/README.txt; \
	case $$target in \
	*windows*) archive=$$dir.zip; (cd $(DIST_OUT) && 7z a -tzip -bso0 $$name.zip $$name) ;; \
	*) archive=$$dir.tar.gz; tar -C $(DIST_OUT) -czf $$archive $$name ;; \
	esac; \
	echo $$name > $(DIST_OUT)/$$target.name; \
	echo "built $$archive ($$(du -h $$archive | cut -f1))"

# `make appimage`'s tools, pinned and checked (fetched into out/tools once).
APPIMAGETOOL_VERSION := 1.9.1
APPIMAGETOOL_SHA256  := ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
APPIMAGE_RUNTIME_VERSION := 20251108
APPIMAGE_RUNTIME_SHA256  := 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
APPIMAGETOOL     := out/tools/appimagetool-$(APPIMAGETOOL_VERSION)-x86_64.AppImage
APPIMAGE_RUNTIME := out/tools/runtime-$(APPIMAGE_RUNTIME_VERSION)-x86_64

app: ## macOS: reModel.app, universal (Apple silicon and Intel; `rustup target add aarch64-apple-darwin x86_64-apple-darwin`), ad-hoc signed, in a .dmg and a .zip (the .zip holds recomplauncher.json too, for RecompLauncher) -> out/dist/remodel-VERSION-macos-universal.dmg and .zip
	@test "$$(uname -s)" = Darwin || { echo "make app needs macOS (lipo, iconutil, codesign, hdiutil)"; exit 1; }
	$(MAKE) dist DIST_TARGET=aarch64-apple-darwin
	$(MAKE) dist DIST_TARGET=x86_64-apple-darwin
	DIST_OUT=$(DIST_OUT) sh tools/package.sh app

appimage: dist $(APPIMAGETOOL) $(APPIMAGE_RUNTIME) ## Linux x86_64: the player as an AppImage (pinned appimagetool and runtime, fetched into out/tools) -> out/dist/remodel-VERSION-linux-x86_64.AppImage
	DIST_OUT=$(DIST_OUT) APPIMAGETOOL=$(APPIMAGETOOL) APPIMAGE_RUNTIME=$(APPIMAGE_RUNTIME) sh tools/package.sh appimage

$(APPIMAGETOOL):
	@mkdir -p $(@D)
	curl -fsSLo $@.part https://github.com/AppImage/appimagetool/releases/download/$(APPIMAGETOOL_VERSION)/appimagetool-x86_64.AppImage
	echo "$(APPIMAGETOOL_SHA256)  $@.part" | sha256sum -c --quiet
	chmod +x $@.part && mv $@.part $@

$(APPIMAGE_RUNTIME):
	@mkdir -p $(@D)
	curl -fsSLo $@.part https://github.com/AppImage/type2-runtime/releases/download/$(APPIMAGE_RUNTIME_VERSION)/runtime-x86_64
	echo "$(APPIMAGE_RUNTIME_SHA256)  $@.part" | sha256sum -c --quiet
	mv $@.part $@

web: ## Browser build into out/web: game list, a page per game (model2/SET/), screenshots (JOBS at once, default 3); RECOMP=1 gives each game its own module with its recompiled code; GAME= rebuilds just that game; unchanged modules are skipped (docs/web.md)
	CAP=$(CAP) WEB_GAME=$(if $(filter command line environment,$(origin GAME)),$(GAME)) WEB_OUT=$(WEB_OUT) ROM=$(ROM) RECOMP=$(RECOMP) CARGO="$(CARGO)" WASM_CARGO="$(WASM_CARGO)" WASM_BINDGEN=$(WASM_BINDGEN) JOBS=$(JOBS) sh tools/web.sh

capture: release ## Run into a race saving every 300th frame's renderer inputs to out/GAME/capture (~200 MB)
	rm -rf $(OUT)/capture
	$(RUN) --capture $(OUT)/capture --input $(BENCH_INPUT) run 900000000 300 >/dev/null

# Where texmap reads captures (default OUT/capture, made by `make capture` if missing) and writes.
CAPTURE     ?=
TEXMAP_OUT  ?= $(OUT)/texmap
TEXMAP_OPTS ?=
texmap: release ## Which texture is where: draw the captured frames (CAPTURE=DIR, default OUT/capture, captured first if missing) and write to TEXMAP_OUT (default OUT/texmap) per-frame ID images, texel-position images, contact sheets and inventories, run-wide inventory.tsv, groups.tsv, texmap.json and a static viewer index.html (VIEW="--height 1080 --aspect 16:9", TEXMAP_OPTS="--every N --viewer-frames N --group-cap N"; docs/uplift-studio.md)
	$(if $(CAPTURE),,@[ -d $(OUT)/capture ] || $(MAKE) capture)
	$(RUN) $(VIEW) texmap $(or $(CAPTURE),$(OUT)/capture) $(TEXMAP_OUT) $(TEXMAP_OPTS)

# The catalogue of everything a game shows (docs/uplift-studio.md,
# "Catalogue"): out/GAME/catalogue, grown by sessions.
CATALOGUE_DIR   ?= $(OUT)/catalogue
CATALOGUE_STEPS ?= $(BENCH_STEPS)
# Tours and the ROM read maps (docs/uplift-studio.md, "Tours and coverage").
TOUR_OPTS ?=
COVERAGE_OPTS ?=
RAM_ARGS ?=
FROM ?=
CRAWL_OPTS ?=
TOUR_FILE ?=
COVERAGE_GAMES ?= topskatr vf2 daytona
OUT_ROOT ?= out/scratch
# `make catalogue-runs`: a file of runs, one per line: LABEL|STEPS|INPUT
# (INPUT as for --input; `#` lines and blank lines are skipped).
RUNS ?=
catalogue: release ## Observe a scripted run into the catalogue (INPUT=script, default coin-start; CATALOGUE_STEPS=N, default BENCH_STEPS; LABEL=text; CATALOGUE_OPTS="--catalogue-every N"), then write the report and viewer; sessions add up, so run it again with another INPUT to grow the catalogue (docs/uplift-studio.md)
	$(RUN) --catalogue $(CATALOGUE_DIR) --catalogue-label "$(or $(LABEL),$(or $(INPUT),$(BENCH_INPUT)))" $(CATALOGUE_OPTS) --input "$(or $(INPUT),$(BENCH_INPUT))" run $(CATALOGUE_STEPS) 0 | grep -E '^catalogue'
	$(RUN) catalogue report --dir $(CATALOGUE_DIR) | head -30
	$(RUN) catalogue viewer --dir $(CATALOGUE_DIR)
catalogue-runs: release ## Observe every run listed in RUNS=FILE (lines LABEL|STEPS|INPUT) into the catalogue, one session each, then report and viewer: attract, every course, every character, the menus
	@test -n "$(RUNS)" || { echo "usage: make catalogue-runs RUNS=FILE (lines LABEL|STEPS|INPUT)"; exit 1; }
	@grep -vE '^[[:space:]]*(#|$$)' $(RUNS) | while IFS='|' read -r label steps input; do \
		echo "== $$label"; \
		$(RUN) --catalogue $(CATALOGUE_DIR) --catalogue-label "$$label" $(CATALOGUE_OPTS) --input "$$input" run $$steps 0 | grep -E '^catalogue' || exit 1; \
	done
	$(RUN) catalogue report --dir $(CATALOGUE_DIR) | head -30
	$(RUN) catalogue viewer --dir $(CATALOGUE_DIR)
tour-list: release ## List GAME's tours (input scripts from power-on, crates/romset/src/games/tours/; TOUR_OPTS="--tours FILE --json"): length, branch point, marks, whether each has a read map (docs/uplift-studio.md, "Tours and coverage")
	$(RUN) tour list $(TOUR_OPTS)
tour-run: release ## Run GAME's tours (TOUR=name, default all; TOUR_OPTS="--tours FILE --dir DIR --json") from power-on with the ROM read maps on, writing out/GAME/coverage/LABEL.map and a state at each mark; same state hashes as without maps (the default is the native geometrizer; --geo chip runs the game's own)
	$(RUN) tour run $(or $(TOUR),--all) $(TOUR_OPTS)
tour-record: ## Play GAME= and write the inputs you play as a tour line to TOUR_FILE (default out/GAME/tours/recorded.txt) when you quit: from power-on, exact, so `make tour-run TOUR=recorded TOUR_OPTS="--tours TOUR_FILE"` replays it to the same state hash; start a new game, not Continue (docs/uplift-studio.md, "Recording a tour")
	@mkdir -p $(dir $(or $(TOUR_FILE),$(OUT)/tours/recorded.txt))
	$(call release_build,remodel-play)
	$(CAP) $(PLAY) --game $(GAME) --rom $(ROM) $(if $(filter 0,$(JIT)),--no-jit) --record-tour $(or $(TOUR_FILE),$(OUT)/tours/recorded.txt) $(PLAY_ARGS)
ram-search: release ## Find a work-RAM variable by running TOUR= and comparing RAM at frames: RAM_ARGS="--at F1,F2,F3 --rule dec=300,dec=120 [--first eq=V] [--width b|w|l] [--region LO-HI] [--top N]" (rules same, diff, inc[=N], dec[=N], eq/ne/lt/gt=V joined with /); then `make ram-pokes` lists the game's pokes, and a tour holds one with poke=NAME@from-to (docs/uplift-studio.md, "Pokes")
	$(RUN) ram search $(or $(TOUR),coin-start) $(RAM_ARGS) $(TOUR_OPTS)
ram-values: release ## List GAME's named game values (crates/romset/src/games/values/), or with RAM_ARGS="--at F1,F2,.." read them (all, or NAMES="clock score") at those frames of TOUR= (a tour or a scene recipe such as race-go, default coin-start) from power-on; TOUR_OPTS="--tours FILE --json" (docs/uplift-studio.md, "Named values")
	$(RUN) ram values $(if $(findstring --at,$(RAM_ARGS)),$(or $(TOUR),coin-start)) $(RAM_ARGS) $(NAMES) $(TOUR_OPTS)
ram-pokes: release ## List GAME's pokes (named RAM writes found by running the game, crates/romset/src/games/pokes/; tours hold them with poke=NAME@from-to, and never apply them otherwise)
	$(RUN) ram pokes
crawl: release ## Explore GAME's menus from FROM=TOUR@FRAME for CRAWL_MINUTES (or CRAWL_TRIES=N): tries presses and waits from saved states, keeps the ones that read polygon or texture ROM no tour map had, writes them as branch tours to out/GAME/crawl/crawl.txt and their reads to crawl.map (`make coverage` counts it); CRAWL_OPTS="--seed N --poke NAME --tex-every N --keep-max N --tours FILE --json" (docs/uplift-studio.md, "The crawler"; run `make tour-run` first so what is new is counted against the tours)
	$(if $(FROM),,$(error crawl needs FROM=TOUR@FRAME, e.g. FROM=coin-start@1300))
	$(RUN) crawl --from $(FROM) $(if $(CRAWL_TRIES),--tries $(CRAWL_TRIES),--minutes $(or $(CRAWL_MINUTES),10)) $(CRAWL_OPTS)
crawl-verify: release ## Replay the deepest CRAWL_N (default 3) branches of GAME's last crawl with tour run's own code and compare the state hashes the crawler saw
	$(RUN) crawl verify --n $(or $(CRAWL_N),3) $(CRAWL_OPTS)
coverage: release ## How much of GAME's polygon and texture ROM its tours have read, by region, with the largest unread stretches by address (COVERAGE_OPTS="--top N --json"; needs no ROM, run `make tour-run` first)
	$(RUN) coverage $(COVERAGE_OPTS)
coverage-check: release ## Acceptance test for tours and coverage on COVERAGE_GAMES (default topskatr vf2 daytona): the bench tour's state hash with the maps on is a plain run's (BENCH_STEPS of coin-start), a tour run twice writes the same map, the answers have the six envelope fields, coverage with no maps exits 3
	sh tools/coverage-check.sh $(REMODEL) $(ROM) $(OUT_ROOT)/coverage-check $(BENCH_STEPS) $(COVERAGE_GAMES)
catalogue-report: release ## The catalogue's coverage report: what is seen, what is new since the last session, screens and how complete they look, loaded vs drawn (also CATALOGUE_DIR/report.txt)
	$(RUN) catalogue report --dir $(CATALOGUE_DIR)
catalogue-viewer: release ## Write CATALOGUE_DIR/index.html, the static browser of the catalogue (gallery by kind and screen, where each entry appears, what it appears with, loads)
	$(RUN) catalogue viewer --dir $(CATALOGUE_DIR)
catalogue-glyphs: release ## Infer which tile shows which glyph (digits) from a run's changing tile layer: INPUT=script, CATALOGUE_STEPS=N, GLYPH_OPTS="--glyph-counts up|down"; writes CATALOGUE_DIR/glyphs/glyphs.tsv (tile key, glyph, quarter) and glyphs.txt (docs/uplift-studio.md, "Glyph mapping")
	$(RUN) --glyphs $(CATALOGUE_DIR)/glyphs $(GLYPH_OPTS) --input "$(or $(INPUT),$(BENCH_INPUT))" run $(CATALOGUE_STEPS) 0 | grep -E '^glyphs'

# The uplift studio (docs/uplift-studio.md): a project is a directory
# (STUDIO, default OUT/studio/default); STUDIO_ARGS is the subcommand's
# options, e.g. STUDIO_ARGS="--key 2970 --category wall --reason 'big wall'".
STUDIO      ?= $(OUT)/studio/default
STUDIO_ARGS ?=
studio-init: release ## Start a studio project in STUDIO: folders, project.txt, selection.tsv, style.md; STUDIO_ARGS="--game G --map TEXMAP_DIR [--copy-map] --style FILE --name N --capture-dir DIR" (the map links or copies what `make texmap` wrote; give --map several times, NAME=DIR, for a project over several maps)
	$(RUN) studio init $(STUDIO) $(STUDIO_ARGS)
studio-region: release ## What a frame's region draws: textures and tile cells with sizes, groups, surfaces (STUDIO_ARGS="--frame 3000 --region X,Y,W,H [--scale S]")
	$(RUN) studio region $(STUDIO) $(STUDIO_ARGS)
studio-select: release ## Add textures or tiles to STUDIO's selection.tsv with a reason, idempotently, copying their originals (STUDIO_ARGS="--key K,.. | --group N | --surface S | --frame F --region X,Y,W,H | --all  --kind tex|tile --min-pixels N --category C --reason TEXT")
	$(RUN) studio select $(STUDIO) $(STUDIO_ARGS)
studio-status: release ## STUDIO's counts (original, drafted, approved) by category, what is missing, strays and unrecorded images (STUDIO_ARGS="--tsv [--missing]" for rows an agent reads)
	$(RUN) studio status $(STUDIO) $(STUDIO_ARGS)
studio-approve: release ## Copy drafts into STUDIO's pack/ (STUDIO_ARGS="NAME.. | --drafted | --group N | --category C", --undo removes them; --replace lets a changed draft replace an approved image)
	$(RUN) studio approve $(STUDIO) $(STUDIO_ARGS)
studio-pack: release ## Build STUDIO's pack/ manifest and index.txt from the approved images and run pack-lint (STUDIO_ARGS="--approve-all --no-lint")
	$(RUN) studio pack $(STUDIO) $(STUDIO_ARGS)
studio-draft: release ## Batch generation: run an external generator (default `codex exec {images} -`, the prompt on stdin) over selected rows with a brief and reference images, JOBS at once, retried, logged, resumable (STUDIO_ARGS="--brief FILE --group N|--all|NAME.. --cmd TEMPLATE --ref IMG --jobs N --retries N --scale N --keep-size --dry-run --replace"; every studio-* target takes --json in STUDIO_ARGS: one object, with exit codes 0 done, 1 a check failed, 2 wrong request, 3 missing, 4 internal)
	$(RUN) studio draft $(STUDIO) $(STUDIO_ARGS)
studio-style: release ## Local style processor: restyle selected originals with a recipe file (palette ramp, despeckle, edge ink, halftone; wrap-aware) into draft/ (STUDIO_ARGS="--recipe FILE --group N|--category C|--all|NAME..")
	$(RUN) studio style $(STUDIO) $(STUDIO_ARGS)
studio-variants: release ## One restyled image feeding every key of its surface, tinted per key from the originals' colours (STUDIO_ARGS="--of KEY --mode luma|ratio|mean --strength S")
	$(RUN) studio variants $(STUDIO) $(STUDIO_ARGS)
studio-artworks: release ## The artworks of STUDIO's maps (a surface key at a size, with every colouring seen of it): colourings, pixels drawn, share of the screen, colours, ramps recorded, and whether pack/ has its art_ image and in which mode (STUDIO_ARGS="--tsv --min-variants 2"; docs/uplift-studio.md, "Artworks")
	$(RUN) studio artworks $(STUDIO) $(STUDIO_ARGS)
studio-bake: release ## One art_ image for an artwork's colourings: write each colouring's tex_ image from STUDIO/pack/art_*.png through the catalogue's colour ramps (baked; a copy where the image is a restyle), or leave them to be drawn as the art_ image is (fixed); a rebuild keeps hand-made tex_ images (STUDIO_ARGS="ART.. | --all [--from DIR] [--mode baked|fixed] [--dry-run] [--replace]"; then make studio-pack)
	$(RUN) studio bake $(STUDIO) $(STUDIO_ARGS)
studio-text: release ## Text to tiles: typeset text (--image FILE, or --text/--font/--size/--colour/--stroke through ImageMagick) laid over a frame region and cut into the tile_*.png replacements (STUDIO_ARGS="--frame F --region X,Y,W,H --box X,Y,W,H --fit contain --alpha original")
	$(RUN) studio text $(STUDIO) $(STUDIO_ARGS)
studio-region-capture: release ## A 2D region override cut from a captured frame's tile maps into STUDIO/regions/NAME (STUDIO_ARGS="NAME --capture-dir DIR --frame F --region X,Y,W,H [--also F,..] [--wild X,Y;..] [--plane a|b] [--pin] [--image FILE]"): its tile layout and the original to redraw at Nx (docs/uplift-studio.md, "Regions")
	$(RUN) studio region-capture $(STUDIO) $(STUDIO_ARGS)
studio-regions: release ## STUDIO's regions and which have a replacement (STUDIO_ARGS="--tsv"); `make studio-pack` puts those into pack/
	$(RUN) studio regions $(STUDIO) $(STUDIO_ARGS)
studio-seam: release ## Seam check of STUDIO's pack/ (STUDIO_ARGS="--from draft", --strict fails on suspects): per wrap mode, repeat edges against each other and edge lines on mirrored ones, against the originals
	$(RUN) studio seam $(STUDIO) $(STUDIO_ARGS)
studio-sharing: release ## Who shares which texture and does the pack draw each owner consistently: reads every scene of STUDIO that has a local copy (no ROM, no GPU), groups the palettes drawn together into owners (STUDIO/owners.txt names them, `NAME|pal,pal`), compares what the pack draws for each (key, palette) with the original through that palette; writes STUDIO/sharing/sharing.tsv, exit 1 when a character has a flag (STUDIO_ARGS="--sheets DIR --write-map --refresh --skin-limit X --other-limit X --variant-limit X --scene A,B --json"; docs/uplift-studio.md, "Sharing and owners")
	$(RUN) studio sharing $(STUDIO) $(STUDIO_ARGS)
img: release ## Image tools, no ROM (docs/uplift-studio.md, "Image tools"): IMG_ARGS="sheet OUT.png A.png B.png --cols 2" (labelled contact sheet) | "diff A.png B.png [--max-changed PCT] [--out HEAT.png]" | "stats A.png [--region X,Y,W,H]"; add --json for one object; nothing is overwritten without --replace
	$(CAP) $(REMODEL) img $(IMG_ARGS)

studio-compare: release ## Before and after (without and with STUDIO's pack/), written as side-by-side sheets to STUDIO/compare: SCENES=all (or NAME,NAME) draws the project's named scenes from their captures in seconds, with no run and no ROM (make scene-make first); without SCENES it runs the game twice (BENCH_STEPS, INPUT default BENCH_INPUT, JOBS at once) and refuses a folder that already holds a run (STUDIO_ARGS="--into DIR --frames F,.. --run-args '--height 1080 --aspect 16:9' --pack DIR --force")
	$(RUN) studio compare $(STUDIO) $(if $(SCENES),--scene $(SCENES),--steps $(BENCH_STEPS) --snap 300 --input $(or $(INPUT),$(BENCH_INPUT)) --jobs $(JOBS)) $(STUDIO_ARGS)

GATE_ARGS ?=
BUNDLE_ARGS ?=
PROJECT_ARGS ?=
PACKS ?=
asset-check: release ## Asset gates (docs/uplift-studio.md, "Gates") on images of STUDIO: ASSET="NAME NAME" (a name, 16-digit key or file stem) or ASSET=--all; GATE_ARGS="--from pack|draft --json"; errors (file, alpha, stale) exit 1, warnings (seam, changed, noise) do not; each result states its number and limit; no ROM, no GPU, milliseconds each
	$(if $(ASSET),,$(error asset-check needs ASSET="NAME ..." or ASSET=--all))
	$(CAP) $(REMODEL) asset check --project $(STUDIO) $(ASSET) $(GATE_ARGS)
asset-bundle: release ## An agent's whole briefing for one asset of STUDIO (docs/uplift-studio.md, "Context bundles"): ASSET=NAME (a name, 16-digit key or slug; tex_, tile_ or art_), writes STUDIO/cache/bundles/NAME/ with bundle.json (identity, colourings and ramps, size, wrap, where it shows, status, gates), original.png, uv-mask.png and two context crops; BUNDLE_ARGS="--out DIR --json"; no ROM, no GPU, under a second
	$(if $(ASSET),,$(error asset-bundle needs ASSET=NAME))
	$(CAP) $(REMODEL) asset bundle --project $(STUDIO) $(ASSET) $(BUNDLE_ARGS)
asset-show: release ## The same answer as asset-bundle with no pictures: ASSET=NAME, BUNDLE_ARGS="--json"
	$(if $(ASSET),,$(error asset-show needs ASSET=NAME))
	$(CAP) $(REMODEL) asset show --project $(STUDIO) $(ASSET) $(BUNDLE_ARGS)
pack-gates: release ## Every gate level on STUDIO's pack/ and a report in STUDIO/reports/DATE-VERSION (report.json, gates.tsv, report.md): asset gates on each image, lint, budget, known, selected, and scene coverage when the scenes are made (a GPU, no ROM); GATE_ARGS="--level asset|pack|scene --asset NAME --release --json" (--release makes selected and coverage errors); limits are STUDIO/gates.txt; exit 1 when a gate is at error
	$(LOCK_RENDER) $(RUN) pack check --project $(STUDIO) $(GATE_ARGS)
project-init: release ## Make STUDIO a project (docs/uplift-studio.md, "Projects"), or import a workspace: PROJECT_ARGS="--from-studio WORKSPACE [--with-cache] --approver NAME --pack-version V"; writes assets.tsv, log.tsv, provenance/ and records the approved images' hashes; needs REMODEL_ACTOR (make agent-setup writes it); no ROM
	$(CAP) $(REMODEL) project init --project $(STUDIO) $(PROJECT_ARGS)
project-status: release ## Counts by status, what waits (checked, stale, rejected) and the log of STUDIO as one answer: PROJECT_ARGS="--status checked --category wall --limit 50 --json"; writes nothing
	$(CAP) $(REMODEL) project status --project $(STUDIO) $(PROJECT_ARGS)
project-approve: release ## Approve checked drafts of STUDIO after the asset gates: PROJECT_ARGS="NAME.. | --category C [--override 'REASON']"; a gate at error exits 1 unless overridden with a reason; needs REMODEL_ACTOR, in project.txt's approvers if it lists any
	$(CAP) $(REMODEL) project approve --project $(STUDIO) $(PROJECT_ARGS)
pack-build: release ## Build STUDIO's shippable pack from its approved images into STUDIO/build (stale images left out): PROJECT_ARGS="--out DIR --replace"; pack.txt carries the project's version, author, licence, ai, depends, conflicts, and its look.txt is copied
	$(CAP) $(REMODEL) pack build --project $(STUDIO) $(PROJECT_ARGS)
pack-resolve: release ## Which of several stacked packs wins each asset and the stack's memory against the native and browser budgets: PACKS="TOP BELOW" (highest first); exit 1 when a depends or conflicts is broken
	$(if $(PACKS),,$(error pack-resolve needs PACKS="TOP BELOW"))
	$(CAP) $(REMODEL) pack resolve $(PACKS) $(PROJECT_ARGS)

POSTERS = assets/posters
LOOK ?= default
.PHONY: poster-print poster-gen poster-keep ink-bezel-gen poster-titles poster-webp poster-sheets poster-record posters
poster-print: ## Print the prompt of LOOK=default|ink|bezel ID=GAME (or a bezel's kind) and make nothing (assets/posters/POSTERS.md)
	@python3 $(POSTERS)/tools/poster-gen.py --print $(LOOK) $(ID)
poster-gen: ## One try each for LOOK=default|ink IDS="GAME ..." with the Codex CLI (one image call each), into out/posters/gen/
	python3 $(POSTERS)/tools/poster-gen.py $(LOOK) $(IDS)
poster-keep: ## Keep try N of LOOK= ID= as out/posters/keep/LOOK/ID.png and note the number of tries
	python3 $(POSTERS)/tools/poster-gen.py --keep $(LOOK) $(ID) $(N)
ink-bezel-gen: ## One try each of the Three inks frames IDS="KIND ..."; cut with tools/bezel-cut.sh, feather with tools/bezel-feather.sh
	python3 $(POSTERS)/tools/poster-gen.py bezel $(IDS)
poster-titles: ## Write titles.json (and the ink look's titles.txt) from posters.json, checking the titles' contrast
	python3 $(POSTERS)/tools/titles.py
poster-webp: ## Convert every kept poster to 600x900 WebP, into assets/posters and the Three inks look
	@for f in out/posters/keep/default/*.png; do [ -e "$$f" ] || continue; $(POSTERS)/tools/poster-webp.sh "$$f" "$(POSTERS)/$$(basename $$f .png).webp"; done
	@for f in out/posters/keep/ink/*.png; do [ -e "$$f" ] || continue; $(POSTERS)/tools/poster-webp.sh "$$f" "assets/looks/three-inks/posters/$$(basename $$f .png).webp"; done
poster-sheets: poster-titles ## Every poster with its title at tile sizes and large: out/posters/sheet-default.html and sheet-ink.html
	@mkdir -p out/posters
	python3 $(POSTERS)/tools/poster-sheet.py default $(POSTERS) out/posters/sheet-default.html
	python3 $(POSTERS)/tools/poster-sheet.py ink assets/looks/three-inks/posters out/posters/sheet-ink.html
poster-record: ## Write PROMPTS.md (every picture's prompt) and POSTERS.md's table of ideas
	python3 $(POSTERS)/tools/poster-record.py
posters: poster-webp poster-sheets poster-record ## Everything after a poster is kept: WebP, titles, sheets, record

.PHONY: cabinets
cabinets: ## Redraw the launcher's cabinet drawings into assets/cabinets (tools/cabinets/CABINETS.md)
	python3 tools/cabinets/cabs.py assets/cabinets

LOOK      ?= comic
LOOK_OUT  ?= $(OUT)/look-render
LOOK_OPTS ?=
# Where `make kit-gallery` writes; KIT_SCENE=NAME draws only the scenes
# whose name holds NAME.
KIT_OUT   ?= out/scratch/kit-gallery
KIT_SCENE ?=
kit-gallery: ## Draw every part of the settings kit in every state at six window sizes to PNGs in KIT_OUT (default out/scratch/kit-gallery), a contact sheet per size; no window, no ROM, needs a GPU; KIT_SCENE=NAME for some
	$(LOCK_BUILD) $(CARGO) test -p remodel-play --no-run --quiet
	$(LOCK_RENDER) env KIT_OUT=$(abspath $(KIT_OUT)) KIT_SCENE=$(KIT_SCENE) $(CAP) $(CARGO) test -p remodel-play --quiet -- --ignored --exact kit::gallery::shot::write_gallery --nocapture

look-render: release ## Draw the captured frames (CAPTURE=DIR, default OUT/capture) on the GPU without and with a look: LOOK=comic (the built-in Comic defaults) or a look.txt or directory with one; PACK=DIR adds a texture pack, LOOK_SET="outline_weight=3 toon_steps=2" sets parameters, VIEW sets the view (default 1080p 16:9), LOOK_OPTS="--frames 2100,3300 --bench 20" selects frames and times the cost; writes FRAME-plain/-look/-sheet.png to LOOK_OUT (default OUT/look-render); for agents tuning a look (docs/texture-packs.md, "Looks"; needs a GPU)
	$(LOCK_RENDER) $(RUN) $(VIEW) $(if $(PACK),--texture-pack $(PACK)) $(GPU_OPTS) --look $(LOOK) $(foreach s,$(LOOK_SET),--look-set $(s)) look-render $(or $(CAPTURE),$(OUT)/capture) $(LOOK_OUT) $(LOOK_OPTS)

# Picture regression baseline (tools/look-baseline.sh, docs/usage.md).
LOOK_DIR  ?= out/look-baseline
LOOK_JOBS ?= 8
BASE     ?=
look-baseline: release ## Render a fixed set of pictures of every game in ROM (attract, credit and two play frames of its coin-start, software renderer, 496x384, each twice to spot a picture that differs run to run) into LOOK_DIR (default out/look-baseline) with a manifest of game, frame, settings, commit and hash; BASE=COMMIT builds and renders that commit instead; GAMES="a b" only those; LOOK_JOBS=N renders at once (default 8; CPU only: takes an `emulate` slot, no GPU); several minutes (docs/usage.md, "Picture regression baseline")
	@$(LOCK) emulate --wait $(LOCK_WAIT) -- env REMODEL=$(REMODEL) ROM=$(ROM) CAP=$(CAP) LOOK_DIR=$(LOOK_DIR) BASE=$(BASE) GAMES="$(GAMES)" JOBS=$(LOOK_JOBS) VERIFY=$(or $(VERIFY),1) sh tools/look-baseline.sh baseline

look-diff: release ## Did this tree change any game's picture? Render the baseline's set again, list the pictures that differ (moved pixels, differing pixels, largest and mean difference) by game, and write baseline | now | difference sheets and an overview to LOOK_DIR/diff; always exits 0 and says "no pictures changed" or how many did (a review aid, not a gate; run it before pushing renderer changes)
	@$(LOCK) emulate --wait $(LOCK_WAIT) -- env REMODEL=$(REMODEL) ROM=$(ROM) CAP=$(CAP) LOOK_DIR=$(LOOK_DIR) JOBS=$(LOOK_JOBS) VERIFY=$(or $(VERIFY),1) sh tools/look-baseline.sh diff

# Named scenes (docs/uplift-studio.md, "Scenes"): SCENE=NAME, SCENE_OPTS="--json --project DIR".
SCENE      ?=
SCENE_OPTS ?=
CAMERA     ?=
scene-list: release ## List GAME's scenes (the manifest's and a project's scenes.txt) and whether each has a local copy: SCENE_OPTS="--json --tag play --project DIR" (docs/uplift-studio.md, "Scenes")
	$(RUN) scene list $(SCENE_OPTS)
scene-make: release ## Make GAME's scene SCENE (default: every scene without a local copy): run its recipe from power-on and keep the capture, display list (for `scene-render CAMERA=`), state, hash and thumbnail in out/GAME/scenes/NAME; SCENE_OPTS="--replace --json" (needs the ROM)
	$(RUN) scene make $(or $(SCENE),--all) $(SCENE_OPTS)
scene-verify: release ## Run scenes' recipes again (SCENE=NAME, default all with a copy) and compare the state hash at their frames with the recorded one: a difference means the emulation changed and marks the scene stale (exit 1); run after a reModel update (needs the ROM)
	$(RUN) scene verify $(SCENE) $(SCENE_OPTS)
scene-probe: release ## What draws the game pixels AT=X,Y[,W,H] (496x384) of scene SCENE, top to bottom (2D plane, tile cell, tile_KEY, region; 3D texture key, palette variant, polygon) and which pack file supplies each: PACK=DIR the pack, PROJECT=DIR a studio project (its scenes.txt and pack/), SCENE_OPTS=--json; no GPU, no emulator
	$(RUN) scene probe $(SCENE) --at $(AT) $(if $(PACK),--pack $(PACK)) $(if $(PROJECT),--project $(PROJECT)) $(SCENE_OPTS)
scene-render: release ## Draw scene SCENE from its capture with no emulator, ROM or boot, about 2 s: PACK=DIR a texture pack, VIEW the view (default 1080p 16:9), CAMERA="orbit=30,tilt=-8,z=1" the scene from another camera (photo mode's words: orbit, tilt, yaw, pitch, roll, x, y, z, fov, near, hud; from the scene's display.bin, so scenes made before it need `make scene-make SCENE_OPTS=--replace`), SCENE_OPTS="--against original --crop X,Y,W,H --json --out DIR" (game pixels, 496x384); writes NAME[-pack/-original/-sheet].png to out/GAME/scene-render (needs a GPU)
	$(RUN) $(VIEW) scene render $(SCENE) $(if $(PACK),--pack $(PACK)) $(if $(CAMERA),--camera "$(CAMERA)") $(SCENE_OPTS)
# Games `make scene-check` tries, and where it keeps their scenes.
SCENE_CHECK_GAMES ?= topskatr vf2
SCENE_CHECK_OUT   ?= out/scratch/scene-check
scene-check: release ## The scene acceptance test, per SCENE_CHECK_GAMES (default topskatr vf2; JIT=1 runs the games on the JIT): make every scene from a fresh folder (SCENE_CHECK_OUT), verify them (the hashes must match), draw each from its capture against the original (under the Comic look) with a crop, and time the draw (needs the ROMs and a GPU); the folder is deleted after
	@rm -rf $(SCENE_CHECK_OUT)
	@set -e; for g in $(SCENE_CHECK_GAMES); do \
		echo "== $$g"; \
		export REMODEL_DATA=$(SCENE_CHECK_OUT); \
		$(CAP) $(REMODEL) --game $$g --rom $(ROM) $(if $(JIT),--jit) scene make --all; \
		$(CAP) $(REMODEL) --game $$g --rom $(ROM) $(if $(JIT),--jit) scene verify; \
		for n in $$($(CAP) $(REMODEL) --game $$g --rom $(ROM) $(if $(JIT),--jit) scene list --json | sed -n 's/.*"name": "\([a-z0-9-]*\)".*/\1/p'); do \
			$(CAP) $(REMODEL) --game $$g --rom $(ROM) $(if $(JIT),--jit) --look comic scene render $$n --against original --crop 0,0,248,192 | grep -E '^(scene|changed|time)'; \
		done; \
	done
	@rm -rf $(SCENE_CHECK_OUT)

# The live-session server (docs/uplift/scenes-and-server.md, "The live session").
SERVE_OPTS      ?= --no-stdio
SERVE_CHECK_OUT ?= out/scratch/serve-check
serve: release ## The live-session server for GAME on a Unix socket, out/serve/GAME.sock (SERVE_OPTS="--marks N --max-step N --sessions N --tours FILE --index-every K --checkpoint-every N --no-stdio"; an agent starts it itself over stdin/stdout, see docs/uplift-studio.md, "Live sessions"); call it with `remodel call session.open`
	$(RUN) serve --socket $(SERVE_OPTS)
SPINE ?=
SPINE_OPTS ?=
spine-index: release ## Replay a recording once (SPINE=LABEL, a tour from power-on; SPINE_OPTS="--tours FILE --every N --index-every K --dir DIR --json") and keep out/GAME/spines/LABEL/: a checkpoint every N frames (default 600; `session.open from: tour:LABEL@F` loads the nearest and steps the rest) and the game's named values every K frames (default 30); keyed by the tour line, so a changed recording drops them (docs/uplift-studio.md, "Spines")
	@test -n "$(SPINE)" || { echo "SPINE=LABEL is needed (a tour of GAME's or of SPINE_OPTS's --tours files)"; exit 2; }
	$(RUN) spine index $(SPINE) $(SPINE_OPTS)
spine-where: release ## Ask a spine's index (SPINE=LABEL; SPINE_OPTS="--near pos-x=12 --near pos-z=-4000 --where screen=7 --limit N --gap F --tours FILE --json"): the frames nearest a point, or the stretches that match; each says the `tour:LABEL@F` to open (needs the ROM only if the index is not made yet)
	@test -n "$(SPINE)" || { echo "SPINE=LABEL is needed"; exit 2; }
	$(RUN) spine where $(SPINE) $(SPINE_OPTS)
MOVES_OPTS ?=
moves-learn: release ## Learn GAME's moves from recordings (MOVES_OPTS="--tours FILE... [--label L] [--skip L] [--out FILE] [--samples FILE] [--min-samples N] [--screen NAME] [--tail N] --json"; --jit speeds it): cuts their race stretches into the input spans that recur, measures each by replaying a window with and without it, and writes the move table (default out/GAME/moves.txt; the shipped one is crates/romset/src/games/moves/GAME.txt); `remodel moves check` compares a table's predictions with other recordings (docs/uplift-studio.md, "Moves")
	@test -n "$(MOVES_OPTS)" || { echo "MOVES_OPTS=\"--tours FILE...\" is needed (tours from power-on with a length in frames)"; exit 2; }
	$(RUN) moves learn $(MOVES_OPTS)
serve-check: release ## The server acceptance test on GAME (needs the ROM; a GPU for the render): a real MCP client over stdin/stdout and the socket opens a session at power-on, steps a scene recipe's inputs to its frame (the scene's hash), opens from the scene, marks/steps/restores (the mark's hash), exports a tour that `tour run` replays to the same hash, reads, renders a PNG, calls over the socket and closes; MEASURE=1 also prints the speeds and memory
	@rm -rf $(SERVE_CHECK_OUT)
	python3 tools/serve-check.py "$(CAP) $(REMODEL)" $(GAME) $(ROM) $(SERVE_CHECK_OUT) $(if $(MEASURE),--measure)
	@rm -rf $(SERVE_CHECK_OUT)

# Options for gpu-check, depth-check and pack-check: --bloom N (gpu-check, temporal-probe: bloom), --aa N (multisampling;
# software supersamples to match), --depth, --tex-filter off|mip|2|4|8|16
# (gpu-check with PACK), --materials (the pack's material maps: gpu-check draws them from captures with light.bin;
# --materials-relief off|S), --light (gpu-check: shade with light.bin), and for depth-check and pack-check
# --height/--aspect/--hud; --shading flat|vertex|pixel, --crease auto|N and
# --shading-fine on|off (smooth shading, model2::light) for all of them.
GPU_OPTS ?=
gpu-check: release ## Draw the captured frames on the software and GPU rasterisers; time and compare them, and what GPU_OPTS="--aa 4 --depth" and PACK=DIR (a texture pack, both renderers) cost (needs a GPU)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) $(if $(PACK),--texture-pack $(PACK)) gpu-check

# Where pack-check writes its pictures.
PACK_CHECK_OUT ?= $(OUT)/pack-check
pack-check: release ## Draw the captured frames with texture pack PACK= on the GPU unfiltered, mipmapped and 16x anisotropic, in software trilinear and as a supersampled reference; write the pictures to PACK_CHECK_OUT (default OUT/pack-check) and compare them; GPU_OPTS="--materials --shading pixel" with LIGHT_IN= captures that have light.bin (make lighting-capture) adds the pack without and with its material maps on the GPU and in software, where they apply and a report, PROBE=X,Y@FRAME what a material does at a pixel (needs a GPU)
	$(if $(PACK),,$(error pack-check needs PACK=DIR, a texture pack))
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) --texture-pack $(PACK) pack-check $(or $(LIGHT_IN),$(OUT)/capture) $(PACK_CHECK_OUT) $(foreach p,$(PROBE),--probe $(p))

# Where pack-log writes its log.
PACK_LOG ?= $(OUT)/pack.log
pack-log: release ## Flicker report of texture pack PACK=: run INPUT (default coin-start) for STEPS, drawing every frame on the GPU with the pack at the arcade's pace (its background decoding, uploads and eviction), log what each frame's lookups gave to PACK_LOG (default OUT/pack.log) and report the textures, tiles and regions that alternate between replacement and original, ranked by pixels (PACK_FIXES=none|all|surface,hold,preload compares the stabilisations; PACK_LOG_OPTS="--pack-pace off" runs flat out; needs a GPU; docs/texture-packs.md, "Flicker")
	$(if $(PACK),,$(error pack-log needs PACK=DIR, a texture pack))
	$(RUN) --input $(or $(INPUT),coin-start) \
		--texture-pack $(PACK) --pack-log $(PACK_LOG) $(if $(PACK_FIXES),--pack-fixes $(PACK_FIXES)) $(PACK_LOG_OPTS) run $(STEPS) 0
	$(CAP) $(REMODEL) pack-flicker $(PACK_LOG)

# Where tile-check writes its pictures.
TILE_CHECK_OUT ?= $(OUT)/tile-check
tile-check: release ## Draw the captured frames with the tile images of texture pack PACK live on the GPU and as the software snapshots replace them; write FRAME-gpu, -sw and -orig.png to TILE_CHECK_OUT (default OUT/tile-check) and compare them (needs a GPU; VIEW= sets the view, default 1080p 16:9)
	$(if $(PACK),,$(error tile-check needs PACK=DIR, a texture pack))
	$(RUN) $(VIEW) --texture-pack $(PACK) tile-check $(OUT)/capture $(TILE_CHECK_OUT)

pack-identity: release ## Draw the captured frames with a pack standing for the original textures (PACK=DIR, normally the dump itself; empty: each frame's own textures) on the GPU and in software, unfiltered and mipmapped, against no pack; fails a frame on the differences that mean a fault (one texel value, another polygon), not on filter order up to a ceiling (needs a GPU)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) $(if $(PACK),--texture-pack $(PACK)) pack-check --identity $(OUT)/capture $(OUT)/pack-identity

# materials-identity: the coin-start run's length and snapshot interval,
# and the interval of its captures for the GPU checks (its 12 runs go JOBS
# at a time).
MAT_STEPS    ?= 900000000
MAT_SNAP     ?= 300
MAT_GPU_SNAP ?= 900
materials-identity: release ## Check that texture pack PACK with all its normal maps made flat draws with --materials exactly as with --light and no materials (the comparison to make: --materials records the side channel), under both rules (relief and --materials-relief off), in flat, vertex, pixel and mipmapped pixel shading, from coin-start run snapshots; and the same on the GPU (gpu-check of captures, unfiltered, mip, 16x and --aa 4 --depth; temporal-probe) (MAT_STEPS, MAT_SNAP, MAT_GPU_SNAP; JOBS runs at once, default 3; needs a GPU; scratch in out/scratch/materials-identity/GAME, deleted when it passes)
	@test -n "$(PACK)" || { echo "materials-identity wants PACK=DIR (a pack with normal maps)"; exit 1; }
	CAP=$(CAP) REMODEL=$(REMODEL) GAME=$(GAME) ROM=$(ROM) PACK=$(PACK) WORK=out/scratch/materials-identity/$(GAME) \
		STEPS=$(MAT_STEPS) SNAP=$(MAT_SNAP) GPU_SNAP=$(MAT_GPU_SNAP) JOBS=$(JOBS) sh tools/materials-identity.sh

# depth-check: PROBE="X,Y@FRAME ..." follows those output pixels through the
# depth buffer (only those frames are drawn); AGAINST=DIR compares the
# depth-on frames with an earlier run's pictures (docs/enhancements.md).
depth-check: release ## Draw the captured frames on the GPU with the depth buffer off and on, report and picture the differences into OUT/depth-check (GPU_OPTS: --aa N, --height, --aspect; PROBE=X,Y@FRAME, AGAINST=DIR; needs a GPU)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) depth-check $(OUT)/capture $(OUT)/depth-check $(foreach p,$(PROBE),--probe $(p)) $(if $(AGAINST),--against $(AGAINST))

# flicker-check: FLICKER_OPTS for the command ("--moving", "--pops",
# "--decals", "--rule f32-new", "--gpu"); SEQ_FROM, SEQ_FRAMES and INPUT pick
# the frames, as for temporal-capture.
FLICKER_OPTS ?=
FLICKER_SEQ  ?= out/scratch/flicker/$(GAME)
flicker-check: release ## Capture SEQ_FRAMES consecutive frames from SEQ_FROM (INPUT, default coin-start) and report what flickers and why, polygon by polygon, into FLICKER_SEQ/flicker (FLICKER_OPTS: --moving, --pops, --decals, --chains, --misdrawn, --rule NAME, --against NAME, --gpu, --range A,B; docs/hw/geometrizer.md 4.6-4.8)
	$(RUN) --fresh-eeprom --geo native --capture-seq $(FLICKER_SEQ) --seq $(SEQ_FROM),$(SEQ_FRAMES) --input $(or $(INPUT),$(BENCH_INPUT)) run 4000000000 0 >/dev/null
	$(RUN) flicker-check $(FLICKER_SEQ) $(FLICKER_OPTS)

# lighting-check: LIGHT_OPTS for the command, e.g. "--every 5" (pictures of
# every 5th frame), "--probe X,Y@FRAME" (repeatable), "--bench [N]";
# GPU_OPTS before it ("--crease N", "--height", "--aspect").
LIGHT_OPTS ?=
lighting-check: release ## Draw the captured frames flat and smooth-shaded (vertex, or GPU_OPTS="--shading pixel" for per pixel; "--shading-fine on" adds finer levels and K, against the game's levels; "--shading-balance off" checks without the brightness balance, -nobal pictures and reports, its mean brightness C report-only) on the software and GPU renderers; check the invariants (crease 0 is flat, unlit polygons unchanged, brightness of corners and pixels, software against GPU, hue kept, determinism; with LIGHT_IN=a lighting-capture: the side channel's self-check and list scan, L0 against it), report and pictures into out/scratch/lighting/GAME (LIGHT_OPTS: --every N, --probe X,Y@F, --bench [N], --no-side; GPU_OPTS: --crease N, --height/--aspect; needs a GPU)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) lighting-check $(or $(LIGHT_IN),$(OUT)/capture) out/scratch/lighting/$(GAME) $(LIGHT_OPTS)

spec-stats: release ## Count the game's own specular highlights on a lighting-capture (LIGHT_IN, default LIGHT_CAPTURE): textured polygons with a specular term, the pixels it brightens by 1 and 4 levels or more (face and smooth normals); spec-stats.txt and frame | flat term | smooth term pictures into out/scratch/lighting/GAME/spec (LIGHT_OPTS: --every N; GPU_OPTS: --height/--aspect; no GPU needed)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) lighting-check $(or $(LIGHT_IN),$(LIGHT_CAPTURE)) out/scratch/lighting/$(GAME)/spec --spec-stats $(LIGHT_OPTS)

# Where lighting-capture saves (a directory of its own: the regression
# baseline hashes out/GAME/capture).
LIGHT_CAPTURE ?= out/scratch/lighting/$(GAME)/capture
lighting-capture: release ## Save every 300th frame of a coin-start run with its lighting side channel (native geometrizer; light.bin, scan.bin) to LIGHT_CAPTURE (default out/scratch/lighting/GAME/capture), for lighting-check, spec-stats and pack-check with material maps (LIGHT_IN=); prints the side channel's self-check over every frame of the run
	rm -rf $(LIGHT_CAPTURE)
	$(RUN) --geo native --light --capture $(LIGHT_CAPTURE) --input $(BENCH_INPUT) run 900000000 300 | grep -E '^light'

temporal-probe: release ## Draw the captured frames with the GPU's temporal anti-aliasing (GPU_OPTS: --temporal, --stipple, --depth, --height, --aspect): its first frame against the frame with it off, jittered, blend and keep pictures into out/scratch/temporal-probe/GAME (needs a GPU)
	$(LOCK_RENDER) $(RUN) $(GPU_OPTS) temporal-probe $(OUT)/capture out/scratch/temporal-probe/$(GAME)

# Temporal anti-aliasing's test sequences: SEQ_FRAMES consecutive frames
# from frame SEQ_FROM of a run with INPUT (default coin-start; STATE=FILE
# starts from a save state), kept in TEMPORAL_SEQ (git-ignored scratch,
# about 0.3 MB a frame). TEMPORAL_OPTS for temporal-check: --every N,
# --gpu-only, --no-gpu, --crop X,Y,W,H, --at F,.., --tune K=V,.., --ref-cache DIR,
# --bench [N], --inspect (error by resolve rule), --dump X,Y,W,H (the
# resolve's decisions per pixel), --depth (before the command),
# --height/--aspect/--hud.
SEQ_FROM      ?= 3500
SEQ_FRAMES    ?= 300
STATE         ?=
TEMPORAL_SEQ  ?= out/scratch/temporal/$(GAME)/seq
TEMPORAL_OPTS ?=
temporal-capture: release ## Save SEQ_FRAMES consecutive frames from SEQ_FROM (INPUT, STATE) with their motion data to TEMPORAL_SEQ, for temporal-check (native geometrizer)
	$(RUN) --geo native --capture-seq $(TEMPORAL_SEQ) --seq $(SEQ_FROM),$(SEQ_FRAMES) $(if $(STATE),--load-state $(STATE)) --input $(or $(INPUT),$(BENCH_INPUT)) run 4000000000 0 >/dev/null

temporal-check: release ## Check TEMPORAL_SEQ's motion vectors (pose agreement, reprojection, the GPU's velocity target) and score plain, MSAA 4x, TAA and 67%/50% upscaled GPU frames against supersampled references over the sequence; report and pictures in TEMPORAL_SEQ/check (TEMPORAL_OPTS: --every N, --at F,.., --gpu-only, --no-gpu, --crop, --tune, --ref-cache DIR, --inspect, --dump X,Y,W,H, --depth, --bench [N]; needs a GPU)
	$(RUN) temporal-check $(TEMPORAL_SEQ) $(TEMPORAL_OPTS)

GEO_CHECK_STEPS ?= 750000000
GEO_CHECK_FROM  ?= 3000
FUZZ_FRAMES ?= 500
FUZZ_SEED   ?= 1
geo-check: release ## A coin-start run (GEO_CHECK_STEPS, INPUT) with the native geometrizer beside the chip (2B SHARC, 2C TGP), raster streams and state compared each frame; both timed (from frame GEO_CHECK_FROM too; RECOMP=1: the recompiled chip)
	$(RUN) --input $(or $(INPUT),$(BENCH_INPUT)) geo-check $(GEO_CHECK_STEPS) $(GEO_CHECK_FROM)

geo-fuzz: release ## Random display lists (FUZZ_FRAMES, FUZZ_SEED) through the game's geometrizer program on its chip (SHARC or TGP) and the native one, compared
	$(RUN) geo-fuzz $(FUZZ_FRAMES) $(FUZZ_SEED)

SMOOTH_T    ?= 0,0.25,0.5,0.75
SMOOTH_SNAP ?= 500
smooth-frames: release ## Smooth motion's in-betweens: a coin-start run (BENCH_STEPS, INPUT) on the native geometrizer; every SMOOTH_SNAP-th frame also drawn at SMOOTH_T of the way from the frame before (out/GAME/frames/FRAME-tTT.png, FRAME-prev.png), in-betweens timed
	$(RUN) --geo native --smooth $(SMOOTH_T) --input $(or $(INPUT),$(BENCH_INPUT)) run $(BENCH_STEPS) $(SMOOTH_SNAP)

lockstep: ## Run the recompiled code beside the interpreter (i960 by blocks and whole frames; the copro and Model 2B's geometrizer too) and stop at the first difference (RECOMP=1, STEPS, INPUT)
	$(MAKE) release RECOMP=1
	$(RECOMP_REMODEL) --game $(GAME) --rom $(ROM) $(if $(INPUT),--input $(INPUT)) lockstep $(STEPS)

state-check: release ## Save state round trip: a run saved at frame 2000 and resumed must match an uninterrupted one (state hash and audio)
	@$(RUN) --audio $(OUT)/state-a.wav --save-state $(OUT)/state-check.save@2000 --input $(BENCH_INPUT) run $(BENCH_STEPS) | grep '^state hash' > $(OUT)/state-a.txt
	@$(RUN) --audio $(OUT)/state-b.wav --load-state $(OUT)/state-check.save --input $(BENCH_INPUT) run $(BENCH_STEPS) | grep '^state hash' > $(OUT)/state-b.txt
	$(call compare_hashes,$(OUT)/state-a.txt,$(OUT)/state-b.txt,same after save and load)
	@python3 -I -c 'import sys, wave; a, b = (wave.open(f).readframes(1 << 30) for f in sys.argv[1:]); print("audio         " + ("resumed run matches the uninterrupted one" if a.endswith(b) else "DIFFERS")); sys.exit(not a.endswith(b))' $(OUT)/state-a.wav $(OUT)/state-b.wav

# `make state-roundtrip`: per set, the input that gets it into play (daytona
# needs the coin, start and gas of its selection screens).
STATE_RT_GAMES ?= topskatr daytona srallyc lastbrnx
STATE_RT_AT    ?= 700 1900 3300
STATE_RT_STEPS ?= 600000000
STATE_RT_INPUT_daytona ?= coin1@1100-1104,start@1300-1304,gas=0xff@1500-1510,gas=0xff@1700-1710,gas=0xff@2400-99999
state-roundtrip: release ## Save state round trips for several sets at several frames (STATE_RT_GAMES, STATE_RT_AT, STATE_RT_STEPS): each run saved at a frame and resumed must end on the uninterrupted run's state hash
	@set -e; mkdir -p $(OUT)/state-rt; bad=0; \
	for g in $(STATE_RT_GAMES); do \
	  folder=$$($(REMODEL) --game $$g --rom $(ROM) rom-folder 2>/dev/null) || folder=$$g; \
	  if [ ! -e $(ROM)/$$folder ] && [ ! -e $(ROM)/$$folder.zip ] && [ ! -e $(ROM)/$$folder.7z ]; then echo "state-rt      $$g: no ROMs (not checked)"; continue; fi; \
	  eval "in=\$${STATE_RT_INPUT_$$g:-$(BENCH_INPUT)}"; \
	  run="$(CAP) $(REMODEL) --game $$g --rom $(ROM) --out $(OUT)/state-rt --input $$in"; \
	  $$run run $(STATE_RT_STEPS) >/dev/null; \
	  want=$$($$run run $(STATE_RT_STEPS) | sed -n 's/^state hash *\([0-9a-f]*\).*/\1/p'); \
	  for f in $(STATE_RT_AT); do \
	    $$run --save-state $(OUT)/state-rt/$$g.save@$$f run $(STATE_RT_STEPS) >/dev/null; \
	    got=$$($$run --load-state $(OUT)/state-rt/$$g.save run $(STATE_RT_STEPS) | sed -n 's/^state hash *\([0-9a-f]*\).*/\1/p'); \
	    if [ "$$got" = "$$want" ]; then echo "state-rt      $$g saved at $$f: $$got ok"; else echo "state-rt      $$g saved at $$f: DIFFERS (got $$got, straight run $$want)"; bad=1; fi; \
	  done; \
	  rm -f $(OUT)/state-rt/$$g.save; \
	done; [ $$bad = 0 ]

LINK_STATE_GAME  ?= daytona
LINK_STATE_AT    ?= 1900 3100 3200 3300
LINK_STATE_INPUT ?= coin1@1100-1104,start@1300-1304,gas=0xff@1500-1510,gas=0xff@1700-1710,gas=0xff@2400-99999
link-state-check: release ## Experimental: save state round trips of linked machines (LINK_STATE_GAME daytona, NODES 2, FRAMES 4600, LINK_STATE_AT): a run saved at a frame and resumed must end on the straight run's combined hash (3200 and 3300 are in the 3D race)
	@set -e; mkdir -p $(OUT)/link-state; bad=0; \
	run="$(CAP) $(REMODEL) --game $(LINK_STATE_GAME) --rom $(ROM) --out $(OUT)/link-state --input $(LINK_STATE_INPUT) link-run --nodes $(or $(NODES),2) --frames $(or $(FRAMES),4600)"; \
	want=$$($$run | sed -n 's/^combined hash *//p'); \
	for f in $(LINK_STATE_AT); do \
	  $$run --save-at $$f $(OUT)/link-state/save >/dev/null; \
	  got=$$($$run --load $(OUT)/link-state/save | sed -n 's/^combined hash *//p'); \
	  if [ "$$got" = "$$want" ]; then echo "link-state    saved at $$f: $$got ok"; else echo "link-state    saved at $$f: DIFFERS (got $$got, straight run $$want)"; bad=1; fi; \
	done; rm -f $(OUT)/link-state/save; [ $$bad = 0 ]

LINK_RATE_AT ?= 4000
link-rate-check: release ## Experimental: a linked Daytona's game logic must tick once a frame, as a single machine's (link-run --changes-from; tick counter 0x5010B0 from frame LINK_RATE_AT; needs the ROMs; about a minute)
	@set -e; mkdir -p $(OUT)/link-rate; \
	run="$(CAP) $(REMODEL) --game daytona --rom $(ROM) --jit --out $(OUT)/link-rate --input $(LINK_STATE_INPUT) link-run --nodes 2 --frames 4600 --delay 1 --changes-from $(LINK_RATE_AT)"; \
	$$run >/dev/null; \
	for n in 0 1; do \
	  r=$$(sed -n 's/^005010b0 //p' $(OUT)/link-rate/counters-$$n.txt); \
	  if [ -n "$$r" ] && awk "BEGIN{exit !($$r >= 0.95)}"; then echo "link-rate     node $$n: $$r logic ticks a frame ok"; else echo "link-rate     node $$n: ticks a frame '$$r' (want 1.0): the linked game's logic runs slow (docs/hw/link-board.md section 10.2)"; exit 1; fi; \
	done

LATENCY_FRAME  ?= 3100
LATENCY_CHANGE ?= wheel=0xF0
latency: release ## Input latency: frames from a held input (LATENCY_CHANGE, from frame LATENCY_FRAME of a coin-start run) to the game's RAM, display list and polygons
	$(RUN) --input $(BENCH_INPUT) latency $(LATENCY_FRAME) $(LATENCY_CHANGE)

# `make input-lag`: per game, GAME+FRAME+CHANGE[+INPUT]: a frame in play of
# a run with INPUT (default coin-start), and a control held from there.
# The fighters' and gun games' runs stop their periodic buttons first, so
# the control isn't lost in a move already under way. Each game's
# docs/games/<set>.md gives what these measured (romset's
# `Game::input_lag`).
FIGHT_INPUT := coin1@1100-1104,start@1250-1254,punch@1400-3400/30,kick@1415-3400/30
INPUT_LAG ?= topskatr+3507+curving=0xF0 skisuprg+3507+swing=0xF0 \
	stcc+4507+wheel=0xD0+coin-start,gas=0xff@4100-99999 segawski+3507+slide=0xF0 \
	waverunr+3507+handlebar=0xF0 overrev+3507+wheel=0xF0 hotd+3510+trigger1 \
	bel+3507+trigger1+coin1@1100-1104,start@1250-1254,gun1=248:190@2200-9000,trigger1@2260-3400/8 \
	overrevb+3507+wheel=0xF0 sgt24h+3507+wheel=0xF0 dynabb97+3507+bat=0xc0 \
	doa+3507+punch+$(FIGHT_INPUT) indy500+3507+wheel=0xF0 fvipers+3707+punch+$(FIGHT_INPUT) \
	vf2+3707+punch+coin1@1100-1104,coin1@1130-1134,start@1250-1254,punch@1400-3400/30,kick@1415-3400/30 \
	schamp+3507+right+$(FIGHT_INPUT) vstriker+3507+right lastbrnx+3507+right+$(FIGHT_INPUT) \
	srallyc+4007+wheel=0xD0+coin-start,gas=0xff@2300-99999 \
	daytona+3300+wheel=0xD0+coin-start,gas=0xff@2300-99999 vcop+2010+trigger1 \
	desert+2505+handle=0xD0 vcop2+2010+trigger1 \
	skytargt+2507+stickx=0x10 skytargt+2507+gun+coin1@1100-1104,coin1@1130-1134,start@1300-1304 \
	manxtt+3300+bank=0x30+coin-start,throttle=0xe0@2300-99999 \
	motoraid+2900+bank=0x30+coin-start,throttle=0xe0@2200-99999 \
	gunblade+2407+trigger1+coin1@1100-1104,start@1250-1254,gun1=140:180@1260-1500,trigger1@1300-1400/20,gun1=248:190@1500-9000 \
	dynamcop+3507+punch+$(FIGHT_INPUT) dynamcop+3507+jump+$(FIGHT_INPUT) \
	zerogun+2107+left \
	pltkids+2107+up \
	rchase2+2400+stickx=0xc0 \
	von+2507+lleft+coin1@1100-1104,start@1250-1254,lshot@2000-99999/6
input-lag: release ## Each game's input lag (INPUT_LAG, or just GAME='s): frames from a control held in play to the first change in the picture, which is how many run-ahead can take away
	@for c in $(if $(filter command line,$(origin GAME)),$(filter $(GAME)+%,$(INPUT_LAG)),$(INPUT_LAG)); do \
		set -- $$(echo $$c | tr + ' '); \
		printf '%-10s %-16s ' $$1 "$$3 at $$2"; \
		$(CAP) $(REMODEL) --game $$1 --rom $(ROM) --geo native --input $${4:-coin-start} latency $$2 $$3 16 \
			| sed -n 's/^input lag *//p'; \
	done

RUN_AHEAD_GAMES  ?= topskatr stcc hotd overrevb vstriker
RUN_AHEAD_FRAMES ?= 2
RUN_AHEAD_STEPS  ?= 300000000
run-ahead-check: release ## Run-ahead against plain runs (RUN_AHEAD_GAMES, or GAME=): coin-start runs (RUN_AHEAD_STEPS, smooth motion on) RUN_AHEAD_FRAMES ahead keep the real state hash, and the frames shown are the plain run's that many later (pictures, hashes, in-betweens); times the copy
	@for g in $(if $(filter command line,$(origin GAME)),$(GAME),$(RUN_AHEAD_GAMES)); do \
		$(CAP) $(REMODEL) --game $$g --rom $(ROM) --geo native --smooth 0.5 --input $(BENCH_INPUT) \
			run-ahead-check $(RUN_AHEAD_STEPS) $(RUN_AHEAD_FRAMES) 25 || exit 1; \
	done

RUN_AHEAD_WARMUP ?= 3000
RUN_AHEAD_PROFILE_FRAMES ?= 1000
run-ahead-profile: release ## Host time per shown frame with run-ahead RUN_AHEAD_FRAMES (0: off) for GAME=: real frame, copy, frames ahead, memory copied, input change rate (docs/play.md, "Run-ahead cost")
	$(RUN) --geo native --input $(BENCH_INPUT) run-ahead-profile $(RUN_AHEAD_WARMUP) $(RUN_AHEAD_PROFILE_FRAMES) $(RUN_AHEAD_FRAMES)

DRAW_CHECK_FRAMES ?= 1500
DRAW_CHECK_OPTS   ?= --run-ahead 1 --aa 8 --shading pixel --bloom 50
DRAW_CHECK_OUT    ?= out/scratch/draw-overlap-check/$(GAME)
draw-overlap-check: ## The player with its draw thread and with --no-overlap (opens a window; needs a GPU): coin-start runs of GAME to frame DRAW_CHECK_FRAMES (DRAW_CHECK_OPTS, default run-ahead 1 and heavy settings; smooth motion and temporal anti-aliasing off whatever the game's saved settings, as both make a picture depend on when and how often frames were drawn) must end on the same state hash and present the same picture of every frame both drew (--frame-log, read back; DRAW_CHECK_OUT)
	$(call release_build,remodel-play)
	@mkdir -p $(DRAW_CHECK_OUT)
	@for m in overlap no-overlap; do \
		$(CAP) $(PLAY) --game $(GAME) --rom $(ROM) --no-splash --no-sound --smooth off --temporal off --bezel off --edge-glow off --lighting off \
			--input $(BENCH_INPUT) --frames $(DRAW_CHECK_FRAMES) $(DRAW_CHECK_OPTS) \
			--frame-log $(DRAW_CHECK_OUT)/$$m.log $$([ $$m = no-overlap ] && echo --no-overlap) \
			| grep '^frames' > $(DRAW_CHECK_OUT)/$$m.txt || exit 1; \
	done
	$(call compare_hashes,$(DRAW_CHECK_OUT)/overlap.txt,$(DRAW_CHECK_OUT)/no-overlap.txt,the same)
	@python3 -I tools/frame-log-diff.py $(DRAW_CHECK_OUT)/overlap.log $(DRAW_CHECK_OUT)/no-overlap.log

PHOTO_CHECK_FRAMES ?= 2400
PHOTO_CHECK_SPEC   ?= 2200:back=100,orbit=40,tilt=-12,z=0.2,dof=1,blur=8,hud=on,vignette=0.3,res=1080,name=photo-check
PHOTO_CHECK_OPTS   ?=
PHOTO_CHECK_OUT    ?= out/scratch/photo-check/$(GAME)
photo-check: ## Photo mode leaves the game alone (opens a window; needs a GPU): a coin-start run of GAME to frame PHOTO_CHECK_FRAMES with a scripted photo session (PHOTO_CHECK_SPEC: open at a frame, scrub back, move the camera, take a photo into PHOTO_CHECK_OUT) must end on the same state hash as one without, and photo mode's machine, run again from its history, must hold the game's frame (when it shows the game's own: not with run-ahead or --photo-history 0) (PHOTO_CHECK_OPTS; RECOMP=1: recompiled code)
	$(call release_build,remodel-play)
	@mkdir -p $(PHOTO_CHECK_OUT)
	@for m in plain photo; do \
		$(CAP) $(PLAY) --game $(GAME) --rom $(ROM) --no-splash --no-sound --bezel off --fast \
			--input $(BENCH_INPUT) --frames $(PHOTO_CHECK_FRAMES) $(PHOTO_CHECK_OPTS) \
			$$([ $$m = photo ] && echo --photo-dir $(PHOTO_CHECK_OUT) --photo "$(PHOTO_CHECK_SPEC)") \
			> $(PHOTO_CHECK_OUT)/$$m.log || exit 1; \
		grep '^frames' $(PHOTO_CHECK_OUT)/$$m.log > $(PHOTO_CHECK_OUT)/$$m.txt; \
	done
	@grep '^photo' $(PHOTO_CHECK_OUT)/photo.log
	@! grep -q 'studio state hash .* DIFFERS' $(PHOTO_CHECK_OUT)/photo.log || { echo "photo mode's frame is not the game's"; exit 1; }
	$(call compare_hashes,$(PHOTO_CHECK_OUT)/plain.txt,$(PHOTO_CHECK_OUT)/photo.txt,the same with and without photo mode)

CAMERA_FRAME ?= 3000
CAMERA_GAP   ?= 20
camera-scan: release ## Photo mode's true camera, a spike (docs/photo-mode.md): run a coin-start run (INPUT) to CAMERA_FRAME and CAMERA_GAP frames on, and list the rotations in the i960's RAM that turned as the scenery says the camera did (candidates for the game's camera)
	$(RUN) --input $(or $(INPUT),$(BENCH_INPUT)) camera-scan $(CAMERA_FRAME) $(CAMERA_GAP)

bench: release ## Timed fixed run into a race from a blank EEPROM: speed vs real time and the state hash (must not change with speed-ups, nor with what earlier runs saved; JIT=1: on the i960 JIT, with its counters)
	$(RUN) --no-diagnostics --fresh-eeprom --input $(BENCH_INPUT) run $(BENCH_STEPS) | grep -E '^(instructions|emulated|host time|frame times|idle skip|jit|state hash)'

jit-lockstep: release ## The i960 JIT beside the interpreter (registers, the copro's state, buffer RAM), by blocks, chains of blocks and whole frames in turn, through a coin-start run (JIT_STEPS, default 300M; INPUT), stopping at the first difference; no recompiled build needed (docs/jit.md)
	$(CAP) $(REMODEL) --game $(GAME) --rom $(ROM) --jit --input $(or $(INPUT),$(BENCH_INPUT)) lockstep $(JIT_STEPS)

jit-copro-lockstep: release ## The copro JITs (Model 2A's MB86234, 2C's MB86235 copro and geometrizer) each beside its interpreter through a coin-start run (JIT_STEPS i960 instructions, default 300M; INPUT), compared after every run of the chip, stopping at the first difference (docs/jit.md)
	$(CAP) $(REMODEL) --game $(GAME) --rom $(ROM) --jit --jit-copro check --input $(or $(INPUT),$(BENCH_INPUT)) run $(JIT_STEPS) | grep -E '^(instructions|jit copro|state hash)'

jit-translate: release ## Translate the game's whole i960 program on the JIT ahead of time, cut as `make recomp` cuts it (discovery plus `make run`'s trace), and time it
	$(RUN) jit-translate

# Where `make jit-warm` writes the hot-block list: the player's folder for
# it in a source tree (docs/jit.md, "Hot-block list").
JIT_CACHE      ?= out/$(GAME)/jit
JIT_WARM_STEPS ?= $(BENCH_STEPS)
jit-warm: release ## Warm the JITs' hot-block list without playing: a headless coin-start run (JIT_WARM_STEPS, default BENCH_STEPS) on the JITs, the blocks they translate written to JIT_CACHE/hot.txt (default out/GAME/jit, where the player looks), translated at the next boot; addresses only (docs/jit.md)
	$(CAP) $(REMODEL) --game $(GAME) --rom $(ROM) --jit --jit-cache $(JIT_CACHE) --input $(or $(INPUT),$(BENCH_INPUT)) run $(JIT_WARM_STEPS) | grep -E '^(frame times|jit list|state hash)'

# A scratch hot-block list for `make jit-hitch`.
JIT_HITCH_DIR  := out/scratch/jit-hitch/$(GAME)
JIT_HITCH_OPTS ?=
jit-hitch: release ## Frame-time hitches: the bench session (BENCH_STEPS; JIT_HITCH_OPTS, e.g. --geo native) on the interpreter, on the JIT translating where it runs (--jit-sync, as before the workers), on the JIT cold (no hot-block list) and warm (the list the cold run left); each run's host time per frame (median to worst, frames over 8, 16.7 and 33 ms) and state hash (scratch list in out/scratch/jit-hitch/GAME, deleted after)
	@rm -rf $(JIT_HITCH_DIR)
	@for run in "interpreter|" "jit inline|--jit --jit-sync" "jit cold|--jit --jit-cache $(JIT_HITCH_DIR)" "jit warm|--jit --jit-cache $(JIT_HITCH_DIR)"; do \
		echo "== $(GAME) $(JIT_HITCH_OPTS): $${run%%|*}"; \
		$(CAP) $(REMODEL) --game $(GAME) --rom $(ROM) $${run#*|} $(JIT_HITCH_OPTS) --input $(BENCH_INPUT) run $(BENCH_STEPS) | grep -E '^(host time|frame times|state hash)' || exit 1; \
	done
	@rm -rf $(JIT_HITCH_DIR)

bench-all: release ## `make bench` for every set in tools/expected-hashes.txt that has ROMs; report any state hash that differs
	@ROM=$(ROM) MAKE="$(MAKE)" REMODEL=$(REMODEL) sh tools/release.sh bench-all

chip-crcs: ## Regenerate crates/romset/src/games/chip_crcs.rs (each manifest chip's CRC-32 by SHA-1, metadata only) from the sets in ROM; run it when a game's chips are added or changed (scans match archive members by it, docs/roms.md)
	python3 -I tools/gen-chip-crcs.py $(ROM)

sevenz-bench: release ## Cold by-content scan through SEVENZ_ARCHIVES (default 20) solid 7z archives of synthetic 512 KB members, made with a 7z tool on PATH (7zz, 7z or 7za) in out/scratch and deleted again: wall time and true peak memory (MiB) of `remodel verify` on them, for reproducing the 7z memory/time figures (docs/roms.md)
	python3 -I tools/sevenz-bench.py $(REMODEL) $(CURDIR)/out/scratch $(or $(SEVENZ_ARCHIVES),20)

bench-variants: release ## `make bench` for every variant in tools/expected-variant-hashes.txt whose ROMs are there (the other releases of a title: `--game topskatrj`...; docs/variants.md); report any state hash that differs. Kept apart from bench-all, which release-tag gates on
	@ROM=$(ROM) MAKE="$(MAKE)" REMODEL=$(REMODEL) sh tools/release.sh bench-variants

daytona-wall-check: release ## Daytona's wall-hit regression: the `wall-throw` tour (a fuzzed wheel script) must leave the car on the course, not thrown out of it (docs/games/daytona.md; needs the ROMs; about 15 seconds)
	@sh tools/daytona-wall-check.sh $(abspath $(REMODEL)) $(abspath $(ROM)) $(abspath out/scratch)/daytona-wall-check

sky-check: release ## Daytona's sky panorama in every version (GAMES=, FROM=): does it load from the ROM, is it found in the tile map in race frames on each course, and do the columns the game streams equal the ROM's (`remodel run --sky-log`; docs/games/daytona.md, "Wide views: the sky seam"; needs the ROMs; about 5 minutes)
	@CAP="$(CAP)" REMODEL=$(abspath $(REMODEL)) ROM=$(abspath $(ROM)) $(if $(GAMES),GAMES="$(GAMES)") $(if $(FROM),FROM=$(FROM)) sh tools/sky-check.sh

release-tag: ## Cut a release: VERSION=x.y.z (or x.y.z-rcN, a release candidate published as a pre-release); check, release build, bench-all, clean tree, CHANGELOG and Cargo.toml versions, then an annotated tag vX.Y.Z (never pushes; DRY_RUN=1 only checks)
	@test -n "$(VERSION)" || { echo "usage: make release-tag VERSION=x.y.z"; exit 1; }
	@ROM=$(ROM) MAKE="$(MAKE)" REMODEL=$(REMODEL) DRY_RUN=$(DRY_RUN) SKIP_BUILD=$(SKIP_BUILD) sh tools/release.sh tag $(VERSION)

virustotal: ## Scan a published release's files with VirusTotal and add a VirusTotal section to its notes: TAG=vX.Y.Z, key in VT_API_KEY (the release workflow does this itself)
	@test -n "$(TAG)" || { echo "usage: make virustotal TAG=vX.Y.Z"; exit 1; }
	tools/virustotal.sh $(TAG)

copro-disasm: release ## Disassemble the geometry program captured by `make run`
	$(RUN) copro-disasm

tgp-disasm: release ## List a Model 2A TGP (MB86234) program with mnemonics: header, dispatch table, functions, from the upload `make run` captured (to out/GAME/tgp.lst)
	$(RUN) tgp-disasm

tgp-check: release ## Run a Model 2A TGP program's functions on the MB86234 interpreter with random arguments, against their maths and the old function model (needs `make run` first)
	$(RUN) tgp-check

sharc-disasm: release ## Disassemble an ADSP-21062 program image: make sharc-disasm FILE=out/overrevb/sharc-geo.bin (listing to FILE.lst)
	$(CAP) $(REMODEL) sharc-disasm $(FILE)

sound: release ## Boot the sound board, replay the sound bytes captured by `make run`, write OUT/sound.wav
	$(RUN) sound-render $(OUT)/sound.wav

sound-disasm: release ## Disassemble the sound 68000 program: make sound-disasm ADDR=0x600120 COUNT=64
	$(RUN) sound-disasm $(ADDR) $(COUNT)
SECONDS ?= 10
# Replacement soundtrack for `make music` (docs/mods.md): a name under
# soundtracks/, or a path when it contains a `/`.
SOUNDTRACK ?=
SRC        ?=
SOUNDTRACK_DIR = $(if $(findstring /,$(SOUNDTRACK)),$(SOUNDTRACK),soundtracks/$(SOUNDTRACK))

music: release ## Music board (DSB2 or DSB1) music from the stream `make run` captured -> OUT/music.wav; SOUNDTRACK=name replaces tracks (OUT/music-name.wav)
	$(RUN) music-render $(if $(SOUNDTRACK),--soundtrack "$(SOUNDTRACK_DIR)") \
		$(OUT)/music$(if $(SOUNDTRACK),-$(notdir $(SOUNDTRACK))).wav

soundtrack-import: release ## Make soundtracks/SOUNDTRACK from the audio files in SRC= (ffmpeg converts non-WAV/MP2)
	@test -n "$(SRC)" -a -n "$(SOUNDTRACK)" || { echo "usage: make soundtrack-import SRC=dir SOUNDTRACK=name"; exit 1; }
	$(CAP) $(REMODEL) soundtrack-import "$(SRC)" "$(SOUNDTRACK_DIR)"

mpeg-dump: release ## Decode MPEG ROM frames directly: make mpeg-dump ADDR=0x11000 SECONDS=10
	$(RUN) mpeg-dump $(ADDR) $(SECONDS)

mpeg-test: ## MPEG decoder test against the MPEG ROMs in ROM=
	REMODEL_ROM=$(abspath $(ROM)) $(CARGO) test --release -p remodel-mpeg -- --ignored

##@ Website (the promo site; site/README.md)

# The promo site: site/ holds the page and original art only; the game
# screenshots are made from your ROMs by `make site-shots` into
# SITE_SHOTS and joined with the page by `make site` into SITE_OUT, so
# nothing ROM-derived is ever committed.
SITE_SHOTS ?= out/site-shots
SITE_OUT   ?= out/site
SITE_PORT  ?= 8800

site-shots: ## Website screenshots from ROM=: every shot in tools/site-shots.sh's list, captured with the player's default settings (never your saved ones) into SITE_SHOTS (default out/site-shots); SHOT=NAME redoes one
	$(call release_build,remodel-play)
	CAP=$(CAP) PLAY=$(CURDIR)/$(PLAY) ROM=$(abspath $(ROM)) SITE_SHOTS=$(abspath $(SITE_SHOTS)) SHOT=$(SHOT) sh tools/site-shots.sh

settings-stress: ## Hunt for lock-ups when settings change: each of GAMES (default srallyc daytona topskatr vf2 vcop2 lastbrnx) x SEEDS (default 1 2 3) runs SECS (60) s with the player changing picture settings, styles, window size, fullscreen and the menu every MS (250) ms, as the menu would; a run whose changes stop for STALL (20) s is a hang, kept with every thread's stack in STRESS_OUT (default out/scratch/settings-stress); SOUND=1 with sound; opens windows briefly (docs/play.md, "Settings stress")
	$(call release_build,remodel-play)
	CAP=$(CAP) PLAY=$(CURDIR)/$(PLAY) ROM=$(abspath $(ROM)) $(if $(GAMES),GAMES="$(GAMES)") $(if $(SEEDS),SEEDS="$(SEEDS)") $(if $(SECS),SECS=$(SECS)) $(if $(MS),MS=$(MS)) $(if $(STALL),STALL=$(STALL)) $(if $(SOUND),SOUND=$(SOUND)) $(if $(STRESS_OUT),OUT=$(abspath $(STRESS_OUT))) PLAY_ARGS="$(PLAY_ARGS)" sh tools/settings-stress.sh

site: ## Assemble the website into SITE_OUT (default out/site): site/, the posters and the screenshots from `make site-shots`, as WebP
	SITE_SHOTS=$(SITE_SHOTS) SITE_OUT=$(SITE_OUT) sh tools/site-build.sh

site-serve: site ## Assemble the website and serve it on http://127.0.0.1:SITE_PORT (default 8800) until Ctrl-C
	@echo "http://127.0.0.1:$(SITE_PORT)/"
	cd $(SITE_OUT) && $(PYTHON) -m http.server $(SITE_PORT) --bind 127.0.0.1

site-deploy: site ## Publish the website: assemble it, then force-push SITE_OUT as the single commit of origin's gh-pages branch, which GitHub Pages serves (DRY_RUN=1: commit, don't push)
	SITE_OUT=$(SITE_OUT) DRY_RUN=$(DRY_RUN) sh tools/site-deploy.sh

##@ Housekeeping

CLEAN_DAYS ?= 2
clean-stale: ## Delete build output newer builds replaced: in target/, crate builds and incremental caches unused for CLEAN_DAYS days (default 2), always keeping each crate's newest build, so current builds aren't redone; waits for running builds (DRY_RUN=1: report the total only)
	$(if $(DRY_RUN),,$(LOCK_BUILD)) python3 -I tools/clean-stale.py target --days $(CLEAN_DAYS) $(if $(DRY_RUN),--dry-run)

clean: ## Remove build output and generated listings
	$(CARGO) clean
	rm -rf out
