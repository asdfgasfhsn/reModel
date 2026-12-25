# The i960KB's time: what is documented, and reModel's cost model

reModel charges every instruction `CYCLES_PER_INSN` = 3 clocks
(`crates/model2/src/lib.rs`). This page holds what Intel's manuals say, what
is not known about the boards, and the opt-in cost model that brackets it
(`remodel --i960-timing low|mid|high`, `crates/model2/src/timing.rs`; off by
default, interpreter only). Sources, both Intel, March 1988: **PRM** =
80960KB Programmer's Reference Manual; **HDR** = 80960KB Hardware
Designer's Reference Manual.

## The clock

25 MHz (`docs/hw/model2a.md`). *Unconfirmed* on a board: no crystal or chip
marking has been read. The 1988 manuals describe 16 and 20 MHz parts.

## Documented (the chip)

| What | Clocks | Source |
|---|---|---|
| Simple ALU, compare | 1 with a literal or the last result as an operand, else 2 | PRM C-7, C-9 to C-12 |
| Shifts with sign, bit operations | 2 or 3 | PRM C-10 |
| `scanbit`, `spanbit` | 8 / 11 / 14 | PRM C-11 |
| `mulo`, `muli` | 9 to 21 by the significant bits (typical 18) | PRM C-13 |
| `divo`, `divi`, `remo`, `remi`, `modi` | 37 | PRM C-13 |
| Branches | `b` 0-2; branch-if 0-3; `bx` 0-6; `bal` 2-8; compare-and-branch 3-5 | PRM C-14 |
| `call` / `ret` | 9 / 7; +24 (no wait states) when a register set spills or reloads (four quad-words) | PRM C-14 |
| Load | 4, or 5 with wait states, if the next instruction needs it; else overlapped (the register scoreboard) | PRM C-15, C-16 |
| Store | 2 to 3, posted; three bus requests may wait | PRM C-17, C-3 |
| `addr`/`subr`, `addrl` | 9-17 (typical 10), 12-20 (13) | PRM C-18 |
| `mulr`, `mulrl` | 11-22 (20), 14-43 (36) | PRM C-18 |
| `divr`, `divrl`, `cmpr`, `cmprl` | 35, 77, 10, 12 | PRM C-18 |
| Conversions, `roundr`, `scaler` | 25-46, 56-70, 28-30 | PRM C-18 |
| `sqrtr`, `atanr`, `cosr`, `logr`, `expr` | 104, 267, 406, 438, 300 (+/- 30-40%) | PRM C-19 |
| Instruction cache | 512 bytes, direct-mapped, filled by bursts of up to 16 bytes; a branch target's first word bypasses it | PRM C-3 |
| Bus | address, data (+ wait states), recovery; bursts of up to four words, one a clock | HDR chapter 3 (burst: 3-12 to 3-14) |

The manual does not give the cache's line size: 16 bytes is assumed. The
i960KB has no wait-state or bus-configuration register: `READY` comes from
board logic (HDR chapter 3), so the program cannot tell us the wait states,
and `srallyc` writes no unmapped register at boot that could set them (its
unmapped writes: `0x1A14000`, the link board, and `0x1C00200`, I/O).

## Unknown (the board), and the range the model takes

| What | low | mid | high |
|---|---|---|---|
| Work RAM wait states, first / later words | 0 / 0 | 1 / 0 | 2 / 1 |
| ROM | 1 / 1 | 3 / 2 | 5 / 4 |
| Everything else (I/O, video, buffer RAM, FIFO) | 0 / 0 | 2 / 2 | 4 / 4 |
| TGP instruction words per i960 clock (25, 16, 8 MHz) | 1.0 | 0.64 | 0.32 |

(For comparison, HDR's example DRAM design has 2 wait states and 1, p. 4-17.)
No photo of a board with readable speed grades has been used. The model
also leaves out: the TGP's input FIFO filling up, DRAM refresh, the
geometrizer and video hardware taking the bus. Each would slow the i960.

## The model's clocks on `srallyc` (by running it, 2026-12-25)

Race, player alone ahead of the pack: clocks an instruction 2.4 (low), 3.4
(mid), 4.7 (high); at GO 2.7, 3.8, 5.5. So the flat 3 is about the middle.
Waits for TGP results are up to 35,000 clocks a frame (mid). Race frames
without a logic pass, of 2,400 after GO: 0, 0, 4.

**One independent check.** The "DESERT START!" picture stays up while the
course loads. Two cabinet videos show it for about 31 board frames
(`a9kprDUdxxs`, `puOEfcaoOi8`); reModel shows it for 14 (flat 3), 14 (low),
20 (mid), 28 (high). So while loading the cabinet is at least as slow as
the high profile: 3 clocks an instruction is too fast there. It does not fix
the race's figure: loading reads ROM, the race runs from RAM, and the
picture's fixed share of that time is not known.

## Which games read a timer (by running them, 2026-12-25)

Reads counted in an attract run and a `coin-start` run of 900M instructions
each (about 6,200 frames), for every set in `tools/expected-hashes.txt`.
Counts only: the code around the reads has not been read but for `srallyc`,
and whether every `coin-start` run got into play was not checked. Vblank
counters in work RAM (as `srallyc`'s `0x202000`) were not surveyed.

| Games | Timer reads |
|---|---|
| `daytona`, `topskatr`, `vcop`, `manxtt`, `manxttc`, `motoraid`, `pltkids`, `rchase2`, `zerogun`, `gunblade`, `von`, `vstriker` | none |
| `srallyc` | timer 2, once a race frame (3,575 reads a run), none in attract: the frame budget |
| `vcop2`, `skytargt`, `bel`, `dynamcop` | 2,500 to 34,000 a run: a few a frame |
| `stcc` | timer 2, about 320,000 a run (about 50 a frame) |
| `lastbrnx` | timers 0 and 1, about 300,000 a run |
| `desert`, `hotd` | 2 to 17 million a run: polled, as a delay loop would |
| `vf2`, `fvipers`, `sfight`, `schamp` | 0.2 to 32 million a run: polled |

So a change to the i960's cost moves what many games see, not only
`srallyc`.
