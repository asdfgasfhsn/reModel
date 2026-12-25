# Model 2A timing in normal play: a design proposal

**Status: a proposal (2026-12-25). Nothing here is built or decided.** Why:
Sega Rally's second rival is passed too early (issue #36,
`docs/games/srallyc.md`) because reModel runs the i960 at 3 clocks an
instruction and gives it the TGP's results at once. The cost model in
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
Missed frames are only a soft argument: a real board may have slowed down in
these places too. The TGP's datasheet relative (MB86232, 75 ns a cycle)
suggests 13, *inferred* for the MB86234. The delay of the frame bit after the
vblank interrupt stays unknown and 0. With `rom=6/5`, `skytargt` reaches a
480-step countdown scene earlier than in the other runs (its own wait loop at
`0x32954`): the run took another course; it is not a hang.

## 2. The cheap form

What must stay, *measured* by leaving terms out:

| Form | Result against the full model |
|---|---|
| No wait for TGP results | `srallyc`'s latest read 15% low, `vf2`'s median load 45% low: **the wait must stay** |
| Fixed clocks an instruction and a load | fits at the `mid` CPU timings, not here: with 2 an instruction and 6 a load `srallyc`'s latest read is 18% high while `vcop2`'s load is 21% low |
| **Cache tags kept, fixed clocks a miss and a load (6)** | one set of numbers for all, below |

| Game | median load, full | cheap | |
|---|---|---|---|
| `manxtt` | 301,190 | 297,116 | -1% |
| `srallyc` | 200,091 | 206,139 | +3% (latest read 116,502 for 118,958, -2%) |
| `vcop2` | 196,009 | 185,502 | -5% |
| `vf2` | 406,799 | 378,634 | -7% |
| `skytargt` | 294,789 | 269,008 | -9% |

`dynamcop` and `motoraid` were not run in this form. 7 a load may fit better;
not tried. So the cheap form is:

- **A constant per basic block**, worked out at translation: each
  instruction's documented clocks, multi-word moves, 6 clocks a load.
  `mulo`/`muli` get a typical 14, so no cost depends on data.
- **The instruction cache's 32 tags**, checked once per 16-byte line a block
  enters: a compare, and on a miss a fixed cost by where the line is.
- **I/O wait states** in the I/O access itself, already a helper call.
- **The TGP's clock**: when it will be done. A FIFO read runs it, as now, and
  moves time to when the result is ready.
- **Register-set spills** in the `call` and `ret` helpers. Barely measurable
  (under 1%); keep only if free.

Dropped: the scoreboard, the bus queue, posted stores, prefetch overlap, the
last-result rule, multiply by operand size, a full input FIFO.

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
model against the full one, per game, with a limit (10% on median load) that
fails when it drifts.

## 4. Speed

**Estimate, not measured: 5 to 15% more i960 time on the JIT.** A block's
constant costs nothing new; the tag checks are the cost, roughly one or two
loads and compares a block. The amount of emulated work a frame doesn't
change: a slower board idles less, and idle time was skipped already. Where a
game misses frames there is less work a second, not more.

The seven 2A games' median frame on the JIT is 0.05 to 1.04 ms, the worst 5.5
(`docs/performance.md`, laptop with 20 threads), against 16.7 allowed, so even
a tenfold slower machine keeps `vf2` near 11 ms. The browser build has no JIT:
its shared interpreter module pays the check on more instructions; **that has
to be measured first**, on a phone too. If the 2A games lose more than 10%
there, stop and think again.

A JIT prototype of `srallyc` and `vf2` should replace this estimate before the
rest is built.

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
| Save states | The tags and the TGP's clock are new state. A machine state of an older format is **refused** today (`Machine::load_state`), for every board: the change must read the old format with empty tags and an idle TGP, or everyone loses their saves |
| Recordings and replays | Made before, a 2A recording diverges and says so. It needs a timing revision in the header, so that replay says "older timing" instead of blaming the game. Other boards' are unaffected |
| Link play | Joining already needs the same reModel version on both sides, so timings can't mix. Linked 2A games (`srallyc`, `manxtt`, `motoraid`) need their link tests and a real session |
| Hashes | Every 2A entry in `tools/expected-hashes.txt`, `tools/expected-variant-hashes.txt` and `docs/games/` changes; no other may |
| Practice, tours, moves | Input scripts for 2A games are timed to frames: each has to be checked, some redone |

## 7. Test plan

1. **Other boards**: `make bench-all` and `make bench-variants` unchanged for
   every game that isn't 2A.
2. **Engines agree**: each 2A game interpreted, on the JIT, recompiled, with
   and without idle skip, and across a save and load: the same new hash.
3. **Against the full model**: median load and missed frames of all seven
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
2. The shared cost function, the interpreter, old saves readable. Off by default.
3. JIT, recompiler, idle skip, with their tests.
4. On for 2A: hashes, scripts, documents.
5. Playing by hand, a release candidate. Not in 0.24.0.
