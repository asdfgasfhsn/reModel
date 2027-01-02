# PowerPC 603e core (`crates/ppc`)

Status: 2026-12-10. A decoder, disassembler and reference interpreter for
the 32-bit PowerPC as the MPC603e implements it: the main CPU of the Model 3
boards (`docs/hw/model3.md`). The crate knows nothing about any board. It
has run a billion instructions of `vf3a`'s boot on the board model
(`crates/model3`), including the game's own TLB miss handlers, and the
boots of the `scud` and `srally2` sets as far as they go. Since then the
Model 3 games play on it in the Model 3 player, through a PowerPC JIT
(`crates/jit`, `docs/jit.md`) checked against this interpreter.

**Clean room.** Written from the public PowerPC manuals, from memory of
them: no copy of either was at hand, so section and page numbers are not
cited, and **nothing below has been checked against the manuals' text or a
chip since**. No emulator's source code or notes were read. What the
manuals leave undefined, and what I am unsure they say, is listed under
"Choices and unconfirmed points".

## Sources

| Tag | Source |
|---|---|
| [PEM] | *PowerPC Microprocessor Family: The Programming Environments for 32-Bit Microprocessors* (Motorola/IBM, MPCFPE32B): the instruction set, registers, exceptions, BATs, segments, the floating-point model. |
| [UM] | *MPC603e & EC603e RISC Microprocessors User's Manual* (Motorola): which instructions and registers the 603e has, its two software-loaded TLBs and their miss exceptions, `tlbld`/`tlbli`, MSR[TGPR], HID0, the power-saving modes. |
| run | Found by running a game on the core (`docs/hw/model3.md` says how). |

Fetching both manuals into `out/scratch/` and checking this page against
them is still to do.

## Layout

| File | Contents |
|---|---|
| `src/lib.rs` | `decode` (word to `Insn`/`Op`), `field` (operand fields and rotate masks), the disassembler (`Display`, with the common simplified mnemonics), `Flow` for code discovery, `spr_name` |
| `src/cpu.rs` | `Cpu`: registers, exceptions, the time base and decrementer, BATs and TLBs, the interpreter, save states |
| `src/fp.rs` | Floating-point arithmetic on bit patterns: NaN rules, single rounding, conversions, compares, result classes |

## Interface

```rust
pub trait Bus {                      // physical addresses, values as the CPU has them (big-endian)
    fn read8(&mut self, addr: u32) -> u8;    // and read16, read32, read64
    fn write8(&mut self, addr: u32, v: u8);  // and write16, write32, write64
    fn fetch(&self, addr: u32) -> Option<u32>; // side-effect free; None: no code here
}
```

- `Cpu::new()` is a processor after hard reset: MSR = IP, PC = `0xFFF0_0100`.
- `Cpu::step(&mut bus)` takes a pending interrupt if MSR[EE] allows, then
  runs one instruction; `run(&mut bus, n)` does that `n` times. Both return
  `Err(Stop)` for what is not modelled, with the PC unchanged.
- `set_irq(level)` drives the external interrupt line (level-sensitive).
- `icount` is the clock. The time base and the decrementer tick once every
  `set_timebase_period(n)` instructions (one by default; on the chip, once
  every four bus clocks, so the board sets this).
- `pvr` is the board's to set. The default is version 6 (603e), revision
  `0x0100`. `vf3` reads it: with version 6 and a revision below `0x0103` it
  loads TLB entries with one more attribute bit (run). Which revision the
  boards carry is unconfirmed.
- `diag` counts what ran that the model only approximates (below) and
  records unknown SPR numbers. It is not machine state.
- Save states: `state::State`, everything but `diag` and `illegal_traps`.

## What is modelled

- **Instructions:** all of the 32-bit user and supervisor set the 603e has,
  plus `tlbld` and `tlbli`: 186 opcodes. `fsqrt`, `fsqrts`, `tlbia`, the
  64-bit instructions and AltiVec decode as invalid. Reserved bits are not
  checked.
- **Exceptions:** DSI, ISI, external, program (illegal, privileged, trap),
  floating-point unavailable, decrementer, system call, and the 603e's three
  TLB misses; entry (SRR0, SRR1, the MSR, the vector prefix from MSR[IP])
  and `rfi`. Instructions are privileged as [PEM] says, SPRs by bit 4 of
  their number.
- **Time base and decrementer:** counted from `icount`. The decrementer
  exception is raised when its top bit goes from 0 to 1 (by counting or by
  a write) and waits for MSR[EE].
- **Address translation:** off (MSR[IR]/[DR] clear), the four instruction
  and four data BATs (block size, valid bits by privilege, PP), then the
  segment register and the TLB. Each TLB is 32 sets of two entries, set by
  bits 15-19 of the address. A miss fills IMISS/DMISS, ICMP/DCMP, HASH1 and
  HASH2, puts CR0, the key, instruction/data, the way to replace and
  load/store in SRR1, sets MSR[TGPR] (r0-r3 become the four temporary
  registers) and vectors to `0x1000`, `0x1100` or `0x1200`. `tlbld`/`tlbli`
  load an entry from the compare register's VSID, the address in rB and
  RPA, into the way SRR1 names. A store to a page whose entry has C clear
  takes the store miss. `tlbie` empties a set in both TLBs. Protection is
  the key (Ks/Kp) against PP; a no-execute segment gives an ISI. There is
  no hardware table walk on a 603e, so none here.
- **Power saving:** with DOZE, NAP or SLEEP set in HID0, setting MSR[POW]
  stops execution until an interrupt is taken (`Cpu::waiting`); `icount`
  keeps counting.
- **Floating point:** see the next section.
- `lwarx`/`stwcx.` (a reservation flag), the string and multiple-word
  moves, the byte-reversed loads and stores, `dcbz` (clears its 32 bytes).

## Floating point

Registers are bit patterns, and NaNs never reach the host's arithmetic, so
results are the same on every host:

- An operand NaN is passed on (frA first, then frB, then frC), made quiet.
  An invalid operation makes `0x7FF8_0000_0000_0000`.
- Double-precision results are the host's IEEE operations (`fmadd` is a
  true fused multiply-add).
- Single-precision results are rounded once: the double result is made
  round-to-odd with the operation's exact error (two-sum, or the residual
  from a fused multiply-add), then rounded to single. For the fused
  operations this is done only when all three operands are singles, which
  is the case in compiled code; otherwise the double result is rounded
  again and can be one unit off.
- `lfs` and `stfs` convert by the architecture's bit rules (a signalling
  NaN stays one; `stfs` truncates, never rounds).
- FPSCR: the rounding mode, FPRF, FPCC, and the exception bits ZX, VXSNAN,
  VXISI, VXIDI, VXZDZ, VXIMZ, VXVC, VXSQRT, VXCVI with FX; FEX and VX are
  worked out on read. `mffs`, `mtfsf`, `mtfsfi`, `mtfsb0`, `mtfsb1`,
  `mcrfs`, and CR1 from the record forms.

Not modelled:

| What | Instead | Noticed how |
|---|---|---|
| OX, UX, XX, FR, FI | never set | not |
| Rounding modes other than nearest, in arithmetic | computed to nearest (`frsp` and `fctiw` do honour the mode) | `diag.directed_rounding` |
| Enabled exceptions (VE, ZE... with MSR[FE0/FE1]): the withheld result and the program exception | the disabled-case result | `diag.fp_enabled_exceptions` |
| `fres`, `frsqrte`: the chip's table estimates | the correctly rounded value | `diag.estimates` |

## What stops the run

`Stop::Illegal` (not a 603e instruction; the chip's program exception
instead with `Cpu::illegal_traps`), `Stop::Fetch` (no memory at the PC) and
`Stop::Unimplemented` for little-endian mode (MSR[LE]), a direct-store
segment (SR[T]) and `eciwx`/`ecowx`.

Silently absent: alignment, machine check, trace and instruction
breakpoint exceptions; the caches (the cache instructions other than `dcbz`
do nothing, and HID0's cache bits are only stored); the reservation's
address.

## Choices and unconfirmed points

- **`divw`/`divwu` with no quotient** (division by zero, the most negative
  number by -1): the architecture leaves rD undefined. Here `divw` gives
  the dividend's sign in every bit and `divwu` zero. Not checked on a chip.
- **`fctiw`, `fctiwz`, `mffs`:** the upper half of frD is undefined; here
  `0xFFF8_0000`.
- **`stfs` of a value too small for a single:** undefined; here a signed
  zero.
- **A NaN result of a single-precision instruction** keeps only a single's
  fraction bits (the low 29 are cleared). I believe [PEM] says so; not
  re-read.
- **`rfi` clears MSR[TGPR]**, and restores MSR bits 16-23, 25-27 and 30-31
  from SRR1. SRR1's bit 14 holds a TLB miss's WAY, so it cannot be TGPR's
  source; I believe [UM] says `rfi` clears it. `vf3`'s handlers end in a
  bare `rfi` and its failure path clears TGPR with `mtmsr` (run), which
  fits either reading.
- **The store miss for a clear C bit names the matching entry's way** in
  SRR1, so the handler's `tlbld` replaces it. If it named the other way the
  set would hold two entries for one page. From reasoning, not from [UM].
- **Protection before the C bit:** a store the page forbids gives a DSI
  even if C is clear. Order assumed.
- **The LRU bit** is updated by every hit and every `tlbld`/`tlbli`.
- **Unknown SPR numbers** read as zero and ignore writes (recorded in
  `diag.unknown_spr`); the chip may take a program exception.
- **Hard reset** leaves the TLBs and most registers as they were, and makes
  the BATs invalid; the chip leaves all of these undefined.
- **Instruction timing:** every instruction is one tick of `icount`.

## Tests

`make test` (55 tests in this crate, no ROMs):

- The decoder: 84 known encodings against their assembler text, every
  opcode reachable from some word, the instructions the 603e lacks, `Flow`
  for each kind of branch, the field and mask helpers.
- The interpreter: hand-assembled programs for each instruction group, the
  exceptions, the SPRs, the BATs and TLBs (with a miss handler written the
  way [UM] outlines one), power saving and a save-state round trip.
- Floating point: 300,000 random single-precision operations against the
  host's single arithmetic, a case where rounding twice would differ, the
  NaN and invalid-operation rules, conversions and classes.

Expected values in these tests come from the same reading of the manuals
as the code, so they catch slips, not misreadings. The independent check
so far is the games' boot code (`docs/hw/model3.md`): 0 invalid words
among the instructions reached in any set, the `vf3` and `scud` sets' TLB
handlers ran as written, and their memory tests and the unpacking of
their data passed through without a fault. `srally2` uses SPR 268, which
the core does not know.
