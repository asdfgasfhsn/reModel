# MAME defects found while building reModel

A record of places where MAME's behaviour may differ from what the game or the
hardware does, kept so they can be turned into upstream patches. MAME marks
`topskatr` as `MACHINE_NOT_WORKING`; several entries below are plausible
reasons why.

**Scope and method.** MAME is only ever run, never read: reModel copies no MAME
code and consults none. Each entry says what the game does (with our
evidence: a trace, a count, a screenshot, a manual page) against what MAME does
when run. Where we have not yet run MAME to see it, the entry says so; running
MAME as a black box needs the project owner's go-ahead. Entries that rested only
on reading MAME's code (an earlier practice, before the clean-room rule) are
withdrawn at the end, each with the black-box check that would settle it. A
patch to MAME would be written fresh against MAME's tree and licence, using the
evidence here.

**Status levels**

| Status | Meaning |
|---|---|
| Confirmed (game) | The game's own code or output demonstrates what is correct. What MAME does is still to be checked by a run, unless the entry says it was. |
| Withdrawn pending a black-box check | Written from reading MAME's code; no evidence from a game or a run. Not a claim until a run shows it. |

To add an entry: give it the next ID, say how to reproduce it with reModel, and
keep the evidence concrete (addresses, counts, outputs).

---

## Confirmed by the game

### MD-1. MB86235: absolute addressing mode (0xC)
- **Game:** the 4,096-word program `topskatr` uploads contains 8 transfers in addressing mode 0xC, an absolute address (the displacement field is the address): program addresses 0xAC7, 0xAE1, 0xB08, 0xB1E, 0xBFB, 0xC00, 0xC18, 0xCE5. All 8 execute during boot and attract (reModel's TGP coverage), and the game runs with reModel treating the mode as absolute with no post-modify.
- **MAME when run:** not checked. Black-box check: run topskatr in MAME and see whether it stops or misbehaves when the copro reaches the first of these transfers (a blocker for topskatr if so).
- **Reproduce:** `make run STEPS=300000000`, then check `out/topskatr/copro-coverage.txt` for those addresses.
- **Open:** the exact displacement width and sign for mode 0xC deserve a check against more games.

### MD-2. (Withdrawn) System 24 tile chip: split mode and the line-scroll entry
- **Was:** we claimed the line-scroll entry should not serve as both the split point and the X scroll in left/right split mode, from topskatr's attract text.
- **Withdrawn 2026-11-07:** the entry is both. schamp's story captions scroll one line of text longer than a map across both maps of the split plane, 8 pixels a frame; with the entry as the split point only, letters went missing mid-word ("REVENG...ONIC"). Used as scroll as well, the captions are whole, and topskatr's text scrolls out and back in, which probably looked like jumping in snapshots 20 frames apart. See `docs/hw/tilemap.md`, "Checks against topskatr". Nothing to patch.

### MD-9. topskatr inputs overlap the EEPROM read-mode bits (resolved: not a defect)
- **Game:** four buttons sit on IN0 bits 4-7, the bits that show EEPROM DO and fixed 1s when port A control mode is on. Every button is confirmed in reModel from the game's response to a scripted press:
  - coin 1 (IN0 bit 0) gives "CREDIT 1";
  - start (IN0 bit 6) leads to course select;
  - select right and left (IN0 bits 4 and 7) move the course highlight;
  - jump front (IN0 bit 5) and jump tail (IN1 bit 0) press the nose and the tail;
  - the two analog channels steer and slide.
- **Resolved: not a defect.** The overlap with the EEPROM bits is harmless because the game reads buttons outside control mode. Kept here so nobody re-investigates it.

### MD-10. Model 2B/2C geometrizer program is uploaded by the game
- **Game:** topskatr uploads a second 4,096-word MB86235 program through 0x00804000 with 0x00980008 bit 31 set (i960 0x47EC0). That program is the geometrizer; running it in reModel produces the full rasteriser stream, and the 3D renders with the game's textures (`docs/hw/geometrizer.md`). Confirmed by running it:
  1. Command 0x11 is a compact skinned model format (attr, then 1-2 points, no stored normals; bit 0 of X selects a second matrix).
  2. Command 0x1B writes a secondary matrix.
  3. Command 0x1C copies matrix 0 into matrix 1.
  4. Commands 0x12, 0x13, 0x15, 0x17-0x1A and 0x1D-0x1F are invalid in this program and trap to its error loop.
- **Also observed:** the program's frame handshake is driven by flag input F0, and it emits a NOP to the rasteriser on every pass of its idle loop (a delay-slot write).
- **The other 2C programs (2026-11-08):** all eight 2C games' programs (four versions, `docs/hw/geometrizer-2c.md`) light and cull in their own way, **confirmed** by running them beside reModel's native implementation (`make geo-check`, 0 differences over 5,000-frame runs).
- **MAME when run:** not checked. MAME marks topskatr `MACHINE_NOT_WORKING`; whether its 3D shows garbled models, and whether it runs the uploaded program at all, is for a black-box run to show.
- **Reproduce:** `make run STEPS=660000000 INPUT=coin1@1100-1104,start@1250-1254`. The report's geometrizer line shows list words turning into raster words, and `out/topskatr/raster-last.txt` holds the stream.

### MD-13. SCSP: MIDI input FIFO depth
- **Manual:** the SCSP manual (MIDI register page, p04_2a) gives the MIDI-in buffer as 4 bytes; MIFULL is set at 4 and MIOVF on the 5th byte.
- **Game:** reModel's sound board runs the 68000 in one-sample (256-cycle) slices, delivers link bytes no faster than 31.25 kbaud and uses a 4-byte FIFO. topskatr's driver reads all 6,253 bytes of a boot-to-race capture with **0 overflows**. Reproduce: `make run STEPS=600000000 INPUT=coin1@1100-1104,start@1250-1254`, then `make sound` and read the `midi in` line.
- **MAME when run:** not checked. A deeper FIFO would show as no MIOVF/MIFULL when the SCSP's MIDI input is fed faster than the 68000 reads it. Not a topskatr blocker either way.

### MD-14. DSB2: looping tracks
- **Game (DSB2 firmware):** 8 of the 12 tracks loop. For them the firmware sends `64`, `74` (play), then about 8 × 80 ticks later a new `14` start address while playing: the loop point. Track 5 (the race music) is 15.7 s long and loops from 6 frames in, at `0x7AD144`. Evidence: `docs/hw/sound.md` §3.4 and §3.7 (firmware `0x848–0x8A0` and `0xAB6–0xAFE`, track table at `0x8000`).
- **MAME when run:** not checked. If it stops at the end address, the race music would go silent after 15.7 s and the other looping tracks after one pass.
- **Reproduce:** `make music` (after a `make run` into a race). The log shows `play 0x7ac3c4-0x7e9b04 ..., looping`, `loop point 0x7ad144`, then `end reached, loop to 0x7ad144` at about 37.5 s.

### MD-15. DSB2: gain commands
- **Game (DSB2 firmware):** the firmware writes `A0`, `A1`, `A4`, `A5` with gains derived from each track's volume, the host's master volume (`AE 02 vv`, sent before every track) and its fade-out (`AE 03 vv`, which steps the gains down to 0 over about 1.8 s before `84`). The best fit is a 2×2 L/R matrix (`docs/hw/sound.md` §3.4; the matrix layout is unconfirmed). The gain bytes vary with the master volume and each fade step, so an argument byte can equal a command opcode (`14`/`24`/`74`/`84`).
- **MAME when run:** not checked. If the gains are ignored, music would sit at a fixed level regardless of the game's volume and fade-outs would cut off abruptly.
- **Reproduce:** `make music`: the log lists every gain write (`gain A0 L<-L = ...`).

---

## Withdrawn pending a black-box check

These rested on reading MAME's code, which the project no longer does. Each is
a claim about what MAME does; none is made until a run shows it (a run of MAME
needs the project owner's go-ahead).

- **MD-4** (MB86235 MVD1 register-to-register moves): topskatr's program has 44 non-trivial SD = 0 moves, all at 0xFBE and above, none reached in boot or attract. Check: run topskatr in MAME to gameplay and see whether the moves take effect (the program's output would differ).
- **MD-5** (MB86235 EBL write): topskatr never writes EBL. Check: needs a program that writes EBL; none known, so nothing to run.
- **MD-6** (MB86235 FEA/FES/FLOG arithmetic): topskatr doesn't use these ops. Check: needs a program using them; none known.
- **MD-3** (MB86235 relative branch targets): the game side is in `docs/hw/mb86235.md` §6 (branch address + 1: all 4 DBLP loops in topskatr's program land 1-2 words after their SETL with +1, none with +0). Check: whether MAME's debugger disassembly of topskatr's program labels relative targets at that address or one word early.
- **MD-7** (MB86235 MOV4/ICDTR, MOVI, MVD2 register field): topskatr's copro program uses no MOV4 or MOVI (no format-4 words); the geometrizer program does use MVD2 memory-to-register moves, and its decoded code is coherent with the register coming from the source field (`docs/hw/mb86235.md` §6). Check: a MAME run of topskatr's geometrizer program, comparing those moves' results with reModel's.
- **MD-8** (one TGPx4 emulated, two on the board): topskatr uploads a second program (MD-10). Check: whether a MAME run of topskatr acts on the second upload at all (the debugger's CPU list, or output that depends on the geometrizer's program).
- **MD-11** (DSB2 68000 clock): `docs/hw/sound.md` §3.1 leaves the clock unconfirmed. Check: nothing in a run shows a clock; withdrawn unless a board photo or manual gives it.
- **MD-12** (DSB2 decoder port 0xE00001, boot upload and busy flag): the firmware writes byte pairs to `0xE00001`/`0xE00003`, streams a 256-byte block from `0xF28`, and polls `0xE80001` bit 1 (`docs/hw/sound.md` §3.2, §3.4). No effect seen. Check: whether a MAME run of topskatr hangs or misbehaves at the DSB2's boot.
- **MH-1** (315-5649 serial status register 0x0D): topskatr does not read it. Check: none from a run.
- **MH-2** (UART clock and baud rate): the SCSP manual's MIDI rate is 31.25 kbaud. Check: the byte rate on the sound link in a MAME run.
- **MH-3** (colour gamma): the games build their colour tables over a black pedestal of their own (`daytona` 100.5 or 69.5 by cabinet setting, i960 `0xA74`-`0xB40`, `docs/hw/model2.md` §6; `vcop` 69, `desert` 115.5, `vf2` 63.5, `topskatr` 39). Reproduce on our side: a `daytona` run's `0x1810000` tables (column `0x40` is `(10c + 201) >> 1`). Check: compare a MAME screenshot of `daytona` (TWIN) and `desert` against ours for washed-out blacks.
- **MH-4** (sound 68000 reset vector): topskatr's driver installs its own vector table in RAM (`docs/hw/sound.md` §1) and reads no RAM below `0xC04` before that, so only SSP/PC at reset matter. Check: none from a run; how the hardware provides the vector is unknown.
- **MH-5** (DSB2 output chained to the SCSP): the DSB2 has its own DACs (`docs/hw/sound.md` §3.6). Check: whether the music in a MAME topskatr run passes through the SCSP's effects (an A/B recording).
