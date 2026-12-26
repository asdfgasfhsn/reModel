# Model 2A timing in normal play

**Status (2026-12-25): built for every Model 2A game, on by default, on a
branch; not released.** Section 10 says what was built and checked, and what
is still open. Sections 1 to 8 are the design it was built from, section 9 the
prototype before it. Why:
Sega Rally's second rival is passed too early (issue #36,
`docs/games/srallyc.md`) because reModel ran the i960 at 3 clocks an
instruction and gave it the TGP's results at once. The cost model in
[i960-timing.md](i960-timing.md) shows a slower board fixes that, but it is
interpreter only and far too slow to play with. This page says how a cheap
form could ship.

Figures marked *measured* come from an uncommitted prototype inside the cost
model (interpreter, 2,200 frames a run, scripted `coin-start`; `srallyc` a
steered race). The rest is design or estimate and says so.

## 1. The setting

Terms as in `REMODEL_TIMING`: wait states for RAM, ROM and I/O, and the TGP's
rate in million words a second. All candidates use the `high` CPU timings,
`ram=2/1` and `io=4/4`. A stopwatch from arcade footage (the "DESERT START!"
picture, by another session, blind to these results) asks for slow memory
and I/O and says nothing about the TGP. *Measured*, each game's missed frames:

| | rom=5/4, tgp=16 | rom=6/5, tgp=16 | rom=5/4, tgp=13 | rom=6/5, tgp=13 |
|---|---|---|---|---|
| `vf2`, its own CPU_FAIL counter, of 3,500 | 43 (1.2%) | 114 (3.3%) | 198 (5.7%) | 447 (12.8%) |
| `dynamcop`, frames 2000 to 3700, no idle time | 0 | 106 | 0 | 107 |
| `skytargt` (30 Hz), of 4,700 | 7 | 51 | 16 | 57 |
| `manxtt`, `motoraid`, `vcop2` | as at faster settings | same | same | same |
| `srallyc`, latest timer read near GO (107,500 fixes the second rival) | 118,958 | 119,593 | 121,008 | 121,609 |

**Proposed: `rom=5/4, tgp=16`.** `srallyc` hardly cares; the others miss least.
What this rests on, and how firmly:

- **The stopwatch**: the picture lasts 28 frames at this setting (*measured*,
  14 at flat 3). A filmed cabinet gives 29 +/- 2: it fits. A capture gives
  30.7 +/- 1: about 2 frames too quick, unless the board's frame bit flips
  late (41,000 clocks would bring that target to about 27.7). So it's
  acceptable, **at the quick edge**. It's one stopwatch; a second that disagrees
  changes the setting.
- **`tgp=16` is chosen for `vf2`'s sake; it isn't a fact about the chip.** The
  datasheet of a relative (MB86232, 75 ns a cycle) suggests 13, *inferred* for
  the MB86234.
- **Missed frames are a soft argument**: a real board may have slowed down in
  these places too.
- **The first rival isn't fixed** (section 6), and was not used to choose.

The delay of the frame bit after the vblank interrupt stays unknown and 0.
With `rom=6/5`, `skytargt` reaches a
480-step countdown scene earlier than in the other runs (its own wait loop at
`0x32954`): the run took another course; it is not a hang.

## 2. The cheap form

What must stay, *measured* by leaving terms out:

| Form | Result against the full model |
|---|---|
| No wait for TGP results | `srallyc`'s latest read 15% low, `vf2`'s median load 45% low: **the wait must stay** |
| Fixed clocks an instruction and a load | fits at the `mid` CPU timings, not here: with 2 an instruction and 6 a load `srallyc`'s latest read is 18% high while `vcop2`'s load is 21% low |
| **Cache tags kept, fixed clocks a miss and a load** | one set of numbers for all seven games, below |

Clocks a busy instruction (outside the idle loop, the TGP wait included),
which compares runs that take different courses better than load a frame does:

| Game | full | 6 clocks a load | 8 clocks a load |
|---|---|---|---|
| `manxtt` | 7.38 | +1% | +6% |
| `srallyc` | 6.96 | -2% | +4% |
| `vcop2` | 8.33 | -6% | -2% |
| `vf2` | 11.08 | -8% | -4% |
| `skytargt` | 11.27 | -7% | -3% |
| `dynamcop` | 12.36 | -7% | -1% |
| `motoraid` | 10.06 | -3% | +2% |
| `srallyc`'s latest read (118,958) | | 116,502 (-2%) | 127,170 (+7%) |

(`dynamcop`'s median load a frame is 33% high at 8: that run stayed in a
heavier scene from frame 2700, it isn't dearer work.) The constant lies
between 6 and 8; 7 was not run. So the cheap form is:

- **A constant per basic block**, worked out at translation: each
  instruction's documented clocks, multi-word moves, 6 to 8 clocks a load.
  `mulo`/`muli` get a typical 14, so no cost depends on data.
- **The instruction cache's 32 tags**, checked once per 16-byte line a block
  enters: a compare, and on a miss a fixed cost by where the line is.
- **I/O wait states** in the I/O access itself, already a helper call.
- **The TGP's clock**: when it will be done. A FIFO read runs it, as now, and
  moves time to when the result is ready.
- **Interrupts**: 85 clocks to take one (99 in the "interrupted" state,
  which `vf2` and `vcop2` never leave), 78 for its
  `ret` (`docs/hw/i960-timing.md`). First left out by oversight; it matters
  (section 10, `motoraid`).

Dropped: the scoreboard, the bus queue, posted stores, prefetch overlap, the
last-result rule, multiply by operand size, a full input FIFO, register-set
spills and reloads (24 clocks or more each; under 1% of the load), and where a
load reads: 7 clocks from work RAM, ROM and video RAM alike.

## 3. Keeping the engines identical

Today "3 clocks an instruction" sits in `retire_insn`, `quiet_retires`,
`retire_quiet` and `idle_advance` (`crates/model2/src/bus.rs`) and in the
recompiled code. One instruction's cost must have **one definition**, a
function in a shared crate that the interpreter, the JIT and the recompiler
all call; no engine has its own table.

- **Charge per instruction, not per block.** The interpreter has no blocks, and
  a frame may end inside one. The engines may add costs up ahead only while
  no event can fall between, as "quiet" retires do now.
- **Quiet counts become clocks.** `quiet_retires` answers in instructions; it
  has to answer in clocks left to the next event, and a block's inline step
  subtracts its cost. The instruction count and the budget stay in
  instructions, so recordings that stop mid-frame still work.
- **Cache tags are machine state**, updated at the same instruction by every
  engine, and cleared at reset.
- **Idle skip**: a pass must also leave the tags as it found them and cost
  the same every time. The first pass after an interrupt may miss the cache,
  so it is run, and the next one is the probe. Time is credited as passes
  times a pass's clocks.

Tests: the existing lockstep tests and `state_hash` in all three engines;
new random programs that straddle cache lines, evict each other and end a
frame at every offset in a block; idle skip on against off; and the cheap
model against the full one, per game, with a limit (10% on clocks a busy instruction) that
fails when it drifts. Compare clocks a busy instruction, not load a frame.

## 4. Speed

*Measured* on the prototype, section 9: a frame costs about the same with
the timing on as off, on the JIT, the interpreter and in WebAssembly. A
block's constant costs nothing new and the tag checks a compare a line; and a
slower board runs fewer instructions a second where it is busy, while idle
time was skipped already.

## 5. Scope

- **Model 2A only**, as a property of the board, the others exactly as now. No
  original Model 2, 2B or 2C game has been priced, and their copros run on a
  fixed number of steps an instruction. *Unknown:* whether their memory is
  as slow; it is likely that some is.
- **No setting for players.** Two timings would mean two sets of hashes, saves
  and link behaviour. A hidden switch back to flat 3 is worth having for one
  release, for comparing reports.
- The clones of the 2A games come along.

## 6. What changes for users

| | Effect |
|---|---|
| Play | Sega Rally's second rival is met later (about 17.5 s, not 8.3; cabinets 20 to 23.5). The first stays too early (5.5 s, cabinets 8.2 to 9.3): **a known gap**. Other games may slow down in heavy scenes. Every 2A game needs playing by hand |
| Save states | The tags and the TGP's clock are new state, so 2A needs a new format. **Old 2A saves stop loading** (owner's decision, 2026-12-25): the refusal says why, and the release notes say so. Other boards' saves are unaffected |
| Recordings and replays | Made before, a 2A recording diverges and says so. It needs a timing revision in the header, so that replay says "older timing" instead of blaming the game. Other boards' are unaffected |
| Link play | Joining already needs the same reModel version on both sides, so timings can't mix. Linked 2A games (`srallyc`, `manxtt`, `motoraid`) need their link tests and a real session |
| Hashes | Every 2A entry in `tools/expected-hashes.txt`, `tools/expected-variant-hashes.txt` and `docs/games/` changes; no other may |
| Practice, tours, moves | Input scripts for 2A games are timed to frames: each has to be checked, some redone |

### Old saves

**Decided (owner, 2026-12-25): old 2A saves are not read, and we are clear
about it.** The project is young and free; if people ask, a loader can come
later (about 20 lines, 60 to 80 of tests, and a version branch to keep).

- **2A machines write machine state format 3; every other board goes on
  writing and reading format 2**, byte for byte as now, so only 2A saves are
  lost.
- A 2A machine refuses format 2 with a message a player understands: this
  save was made before the game's timing changed and can't be loaded; start
  the game again. Not today's "machine state format 2 is older than ...".
- The release notes name the games whose saves stop working, before the
  download, not in a footnote.
- The new part goes before the geometrizer's halt, which has to stay last: it
  is optional and found by there being bytes left.
- Tests: a 2A format 2 state is refused with that message and leaves the
  game running; other boards' states compared byte for byte with the build
  before.

## 7. Test plan

1. **Other boards**: `make bench-all` and `make bench-variants` unchanged for
   every game that isn't 2A.
2. **Engines agree**: each 2A game interpreted, on the JIT, recompiled, with
   and without idle skip, and across a save and load: the same new hash.
3. **Against the full model**: clocks a busy instruction and missed frames of all seven
   games within the limit in section 3.
4. **Missed frames**: `vf2`'s CPU_FAIL under 2% in play, attract and a longer
   match; `dynamcop` and `skytargt` no more than in section 1.
5. **Sega Rally**: the timer read above 107,500 near GO; the second rival at 16
   to 19 s; the first and the others written down, not tuned.
6. **Each game**: boot, attract, a coin-start run, sound, test menu, pictures
   compared at matching scenes (frames shift, so not by frame number).
7. **Speed**: `docs/performance.md`'s comparison before and after, and
   the web build on a slow device.
8. **By hand**: the owner plays each 2A game, then a release candidate.

## 8. Order, with places to stop

1. The JIT prototype on `srallyc` and `vf2`: speed and match. Stop if either fails.
2. The shared cost function, the interpreter, the new save format. Off by default.
3. JIT, recompiler, idle skip, with their tests.
4. On for 2A: hashes, scripts, documents.
5. Playing by hand, a release candidate. Not in 0.24.0.

## 9. The prototype, measured (2026-12-25)

`REMODEL_COSTS=1 remodel --game srallyc|vf2 [--jit] ...`: the interpreter and
the JIT, no recompiled code, saves or run-ahead. `crates/i960/src/cost.rs` is
the one cost function. 7 clocks a load. Off by default.

**The engines agree.** The state hash is the same interpreted and on the JIT,
with and without idle skip (`srallyc` 1,388 frames, `vf2` 2,143), and
interpreted against JIT over 9,504 frames of `vf2`; logged values of a steered
`srallyc` race (3,700 frames) and 5,000 frames of `vf2` are identical too.
Off, both games keep their expected hashes. No unit test covered it then.

**It matches the full model** (`high`, `tgp=16`):

| | full model | prototype | flat 3 |
|---|---|---|---|
| `srallyc`, latest timer read near GO | 118,958 | 118,905 | |
| First / second rival passed | 5.5 / 16.4 s | 5.5 / 16.4 s | 5.5 / 8.3 s |
| `vf2` CPU_FAIL, of 3,500 frames | 43 | 4 | |

(Another steered line gave 17.4 s for the second rival in the full model.)

**Speed**, one laptop (20 threads), one run at a time in alternating order,
about 4,140 frames of `coin-start`, median of the runs (range):

| ms a frame | | off | on |
|---|---|---|---|
| JIT, 8 rounds | `srallyc` | 0.478 (0.473-0.502) | 0.498 (0.491-0.503) |
| | `vf2` | 0.984 (0.971-1.024) | 0.899 (0.895-0.912) |
| JIT, 99th percentile / worst frame | `srallyc` | 1.15 / 3.8 | 1.27 / 3.0 |
| | `vf2` | 2.04 / 3.8 | 1.73 / 3.7 |
| Interpreter, 4 rounds | `srallyc` | 0.957 (0.944-0.973) | 1.110 (1.087-1.123) |
| | `vf2` | 2.160 (2.118-2.198) | 1.959 (1.940-2.005) |

The build before the prototype takes 0.477 and 0.955: carrying the code, off,
costs `vf2` 3%. The timing changes how a game plays out, so on and off don't
run the same scenes; host time an instruction really run (idle skip taken
out) on the JIT is 13% up in `vf2` and 13% down in `srallyc`, on the
interpreter 11% up and 2% down.

**WebAssembly** (the shared interpreter module, Node 26, frames 2000 to 4100,
3 runs, with the geometrizer): `srallyc` median 2.25 to 2.38 ms off, 2.54 to
2.67 on (+12%); `vf2` 2.99 to 3.03 off, 3.06 to 3.15 on (+2%). Worst frame
7.5 off, 6.7 on; none over the 17.4 a frame has. No phone or browser was
tested.

## 10. As built (2026-12-25)

`crates/i960/src/cost.rs` (`Costs`) holds the one cost function; a board's
numbers are `costs_of` in `crates/model2/src/bus.rs`. Model 2A: a cache miss
23 clocks in ROM and 11 in RAM, 7 a load, 4 an I/O register read, 400/256 a
TGP word, and the documented interrupt clocks. The others: `Costs::FLAT`, 3 an instruction. `Host::retire` is given
the clocks, so recompiled code from before does not compile and has to be made
again (`make recomp`); code made with other costs is not taken
(`Costs::key`, a hash of every kind of instruction's clocks). No setting and no switch back.

- **States**: 2A writes and reads `REMODEL-STATE-3` (the cache's tags after the
  CPU, the TGP's clock after the TGP). An older one is refused before anything
  is loaded, and a running game plays on.
- **Recordings**: a 2A recording has a `timing 1` header line; one without it
  is refused with the reason.

Checked:

- **Engines**: the interpreter, the JIT, and the JIT without idle skip end on
  the same hash after 250M instructions in all 18 2A sets. Recompiled code,
  with and without idle skip, does too in `srallyc`, `motoraid`, `vf2` and
  `zeroguna` after 150M (the others were not recompiled).
- **Random programs** (`native::fast_tests`): random costs, cache misses and
  I/O waits on the JIT against the interpreter, clocks and tags compared after
  every block.
- **Other boards**: every hash in `tools/expected-hashes.txt` and
  `tools/expected-variant-hashes.txt` that isn't 2A is unchanged; all 18 that
  are changed.
- **Saves and run-ahead**: a save and load at frames 611 and 1403 ends on the
  straight run's hash in eight 2A games; run-ahead keeps it in seven.
- **Speed**, JIT, 5 alternating rounds, median ms a frame before and after:
  `topskatr` 0.169 / 0.169, `daytona` 0.420 / 0.420, `zerogun` 0.787 / 0.792.
  The prototype's 3% is gone. 2A frames differ in content, so they don't
  compare.

- **Missed frames** (scripted `coin-start` runs, one stage or fight each).
  `vf2`'s own counter, this build, frames 1000 to 12000: 15 rises,
  `vf2o` 12, `vf2a` 11, `vf2b` 20 (0.2% at most); in attract 23, before
  interrupts were charged. `doaa`'s counter at `0x54B158` misses 5 of 6,000
  vblanks, all single, and none on the old timing. For sets not
  priced before, the full model (`high rom=5/4 tgp=16`), frames 1000 to 3500,
  vblanks with no idle time, at the `low` profile and at this setting:

  | Set | low | this setting | Where |
  |---|---|---|---|
  | `doaa` | 0 | 61 | single frames (29 before interrupts were charged), in the fight where looked at |
  | `zeroguna` | 91 | 212 | black loading screens where looked at |
  | `dyndeka2` | 39 | 85 | mostly runs on black loading screens |
  | `pltkidsa` | 14 | 36 | 26 on a black screen, 6 as stage 1 wipes in |
  | `manxttc` | 1 | 5 | not looked at |

  Loading takes about twice as long in vblanks. No game needed an exception.

- **Longer runs**, the same way, before interrupts were charged, frames 1000 to 7000, low / this setting:
  `vcop2` 39 / 69, `motoraid` 32 / 78, `manxtt` 1 / 5, `dynamcop` 36 / 90
  vblanks with no idle time. Every stretch of 10 or more is at the low profile
  too, shorter. `skytargt` (30 Hz): 6 / 10 stretches of two or more.
- **Link play** (two machines in one process, `coin-start`, 5,000 frames):
  `srallyc`, `manxtt` and `motoraid` reach their linked race, with the same
  combined hash interpreted and on the JIT; linked saves made at frames 1900
  and 3900 end on the straight run's. Not tried over a network.
- **Tours**: `srallyc`, `vf2`, `vcop2` and `skytargt` tours reach the same
  stages as before by picture (`bench`, `coin-start`, and the two that poke
  RAM not looked at). None was redone. Only `topskatr` has moves.

- **Sound**. A lost message leaves the state hashes of the engines equal, so
  `sound-tx.txt` was compared with the old timing's in all 18 sets, about
  3,000 to 4,800 frames each: no blank messages and none cut short beyond the
  old ones.
  - `vcop2` first lost its stage 1 music again: a cache miss on the write that
    enables the UART's interrupt used up the interrupt's delay. The delay now
    counts from the end of that instruction.
  - `motoraid` first lost its race sounds, by a race in the game's own queue
    (`docs/games/motoraid.md`): the missing interrupt clocks put a vblank
    inside it. With them, none of 135 settings loses a message (ROM miss 19 to
    27, RAM miss 9 to 13, load 6 to 8), nor `vcop2` in 45 of them; without,
    1 of 135 did: this one.
  - `motoraid` sends the same messages as before, `vcop2` all but one the
    same. The other games' differ, since the game plays out differently: `dynamcop`'s work
    RAM, 102 frames on (the longer boot) with the same input, differs from the
    old timing's in 13 words at frame 1290, before the start, and in about 860
    at 1802, among them moving positions, just before the first different
    message at 1808. `vf2o`'s (46 frames on) differs in about 200 at 1240 and
    2,400 to 2,700 at 1760, before its first at 1769.

Open: by ear, the games whose sounds differ; slowdown in later stages, link play over a network, the browser build's
speed, and playing by hand.
