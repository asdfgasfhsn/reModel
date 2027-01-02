# Sega Model 3: findings and the board model

Status: 2027-01-01. A supported board: fourteen titles are ready and
listed by the launcher, and five more are experimental ("Release
status", below; the table in `docs/status.md`). The games play in the
Model 3 player (`remodel-play-m3`, the launcher), drawn on the GPU;
their sets' chips are listed ("The sets and their chips"). The rest of
this page is the findings in the order they were made, the first from
2026-12-10, when nothing played yet. `crates/model3` is a
PowerPC 603e (`crates/ppc`, `docs/hw/ppc603e.md`) with the ROMs, RAM, the
data ROM's bank register, the settings EEPROM, a frame interrupt, the
chips' scan chain, the PCI configuration ports and the SCSI chip the
games copy memory with, and a log of every access to anything else.
`vf3a` runs three billion instructions (30 seconds of the model's time)
on it without a fault: it writes its settings to the EEPROM, serves an
interrupt a frame, finds the chips it checks for, fills the memories of
the device at `0x8000_0000` through the SCSI chip, and then runs its
frames, sending that device new data and a trigger in nearly every one.
That device is the 3D hardware, and what the game sends it is a scene
that can be followed, placed and drawn with its textures (PCI device
13, below). `srally2`, which is for a later board, runs its frames too:
it reaches the same 3D hardware through another PCI device that copies
words for it, and its scene and pictures come out the same way (The
later board, below).

**Clean room.** Everything tagged **run** was seen by running the games'
own code on this model, or read out of their data by following that code.
Nothing here comes from another emulator's code or notes. Chip names,
sizes and set names are metadata from the zips. Where a public chip manual
is the source it is named, and anything inferred is marked unconfirmed.

## Running it

```
make m3-boot SET=vf3a M3_STEPS=1000000000
make m3-boot SET=vf3c PARENTS=vf3a M3_ARGS="--events 40 --dis 0x1100,40"
make m3-test
```

The games' waits for the next frame are skipped, exactly ("The wait for
the next frame is skipped", below); `--no-idle-skip` runs every pass,
and the report's `state hash` is the same either way.

`m3-boot` (`remodel m3-boot`, `crates/cli/src/m3.rs`) runs a set from
reset and reports where the CPU is and whether it is in a loop, the
game's own page tables, and every access outside the known map by 64 KB
page with the instruction that first made it. `--events N` lists the
first N such accesses in order (`--trace-from N` starts that list N
instructions in), `--moves N` lists the SCSI chip's last N copies with
the first two words of each, `--ram FILE` writes the RAM out at the end, `--points FILE` draws the
corners of the models in PCI device 13's scene as dots in a PNG and
`--picture FILE` the scene as its views see it, with its textures
(`--sheets FILE`: the two sheets the textures are on) and
`--screen FILE` that picture with the 2D device's layers behind and in
front of it,
`--trace FIRST-LAST` lists accesses to a
range of addresses whether known or not (`--events` also raises how many
it keeps), and `--dis ADDR[,COUNT]` disassembles what is in memory at the
end (the program runs from RAM, so this is how its code is read; it can
be given more than once). For a set on the later board it counts the
copies its PCI device 13 made and lists the first of them (`--moves N`:
the last N too, each with the frame it was made in), and what the game
asked of the 3D hardware through that device. It also
prints the scan chain's chips and the first values the game loaded into
them (`--scans N`, 8 by default; `--chain 9` gives the board the longer
of the two chains, below), the SCSI chip's first memory moves, how much
of PCI device 13's memories has been written (`--dump13 DIR` writes them
out as files, one a memory, and with them the 2D device's memory as
`f1000000.bin` and its registers as `f1180000.bin`), the registers and
the return addresses up the stack, and the PCI configuration registers written of devices the
model lacks. `--keys`, `--dips`, `--dials` and `--eeprom FILE` work the
cabinet's controls and keep its settings ("Inputs", below), and
`--frames DIR` draws a run of screens. `--probe X,Y` with `--picture` lists the polygons over one point of the
picture, the nearest first, each with its model's address, which way
its normal faces and its seven words; `--shown FILE` with `--picture` lists the polygons that have points
in the finished picture, a line each (its points, which way its normal faces, which way round its corners go
on the screen, view, model, number, seven words). `--wait N` sets the time an access outside the RAM takes
("The time an access takes", below). `--until ADDR` stops the run when the program gets to an
address, so the report's registers and stack are that moment's (it runs one instruction at a time, so slower).
`--polygons FILE` lists every polygon the scene reaches, a line each (view, model, number, its seven
words, its corners), to count their bits by; `--sheets FILE.raw` writes the two sheets' points as they are. `--sheets-size N` draws (or writes) the sheets' size N instead of the full one: 1 the half size, and so on ("Pictures", below: where the model keeps a picture's smaller sizes). `--code` measures the program's code as it runs ("The
programs' code", below; it slows the run by half), and says where most of the instructions ran, counted from `--trace-from` if that is given. The output holds game code: keep it in `out/`,
never commit it.

`m3-test` is the unit tests of the core and the board model; with
`rom/model3/vf3a.zip` there, also `vf3a`'s boot into its frame loop (500
million instructions, about 7 s), and with `srally2.zip` the same of
`srally2` on the later board.

## The sets and their chips

In `rom/model3/`: `scud`, `scuda`, `scudj`, `scudplus`, `scudplusa`,
`srally2`, `srally2p`, `srally2pa`, `srally2x`, `vf3a`, `vf3c`, `vf3tb`.
There is no plain `vf3` zip. Since 2026-12-12 also `lostwsga`,
`lostwsgo`, `vs215`, `vs215o`, `vs2`, `vs298`, `vs29815`, `vs299`,
`vs299a`, `vs299b`, `vs29915`, `vs2v991`, `harley`, `harleya`,
`fvipers2`, `fvipers2o`, `daytona2` and `dayto2pe` ("The sets added
later", below). Since 2026-12-13 also `lemans24`, `dirtdvls`,
`dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj`, `eca`, `ecau`, `ecaj`, `ecap`,
`swtrilgy`, `swtrilgya`, `swtrilgyp`, `oceanhun`, `lamachin`, `vf3`,
`spikeout`, `spikeofe`, `von2`, `von2a`, `von2o`, `von254g`,
`magtruck`, `skichamp`, `bass`, `getbass` and `bassdx`.

A chip's file name ends in its board socket (`.17`, `.17a`, `.01`), and
the loader (`crates/model3/src/rom.rs`) goes by that. A set that lacks
chips takes them from the sets named after it (`vf3c` holds only the
four program chips and needs `vf3a`; `scudplus` needs `scud`).
`srally2p.zip` and `srally2pa.zip` hold `srally2`'s chips beside their
own, so two for each program socket: named with `srally2` after them,
the chips `srally2.zip` also has, by name and size, are taken as
`srally2`'s and the others as the set's.

**Each set's chips are listed and checked** (2026-12-14). For every set
of the launcher's table, `crates/romset/src/games/model3_files.rs` lists
the chips it is loaded from: the file's name, its size, the CRC-32 its
zip records, and the set whose zip it is in (its own, or one it borrows
from). Names, sizes and CRCs only, as Model 2's manifests have. `make
m3-manifest` makes the list from the zips in `rom/`: it opens each set
unchecked with the sets it borrows from, loads it as the board, sound
and music models load it, and lists every chip they read (so only what
is used: no drive, link or protection boards' chips). All 56 sets had
their zips when it was made, so every set has a list; the three sets
added from other dumps on 2026-12-29 (`vf3d`, `harleyb`,
`oceanhuna`, below) were listed from a scratch ROM folder holding
`rom/model3/`'s zips and theirs, with those dumps' `magtruck.zip` in
place of ours (`make m3-manifest ROM=DIR`). A list made again from
`rom/model3/` alone keeps those three sets' lists as they are (a set
with no zip keeps the list it has, since 2026-12-29) and `magtruck`'s
two program chips as they are (`OTHER_DUMPS`, below).

A set's archive is `SET.zip`, else `SET.7z`, in the ROM folder or its
`model3/` folder (`model3::rom::find`). It is found by the same function
as a Model 2 set's (`romset::archive::find`, its extensions
`romset::archive::EXTENSIONS`) and read through the same `Archive`, so
both boards take the same archive formats; the `model3/` folder is the
only difference (since 2026-12-20; before, Model 3 found zips only).
*Confirmed* (2026-12-20): `vf3a` repacked as a 7z boots to the same
state hash as its zip (`make m3-boot SET=vf3a M3_STEPS=4000003200
M3_ARGS=--ppc-jit`, 7a36515af7937385, before source `0x08` was raised;
165e5bac3b0744e4 since: "Interrupts", below). Below, "zip" means either.

`Set::open` (`m3-boot`, `m3-sound` and the Model 3 player) checks the
list before anything is read: each chip is looked for by its size and
CRC in the zip of the set it is listed from first, then in the set's
own and every other zip of the set (those named after it, and any its
list names, which are opened without being named), whatever it is
called there. That covers a split set (the clone's own chips in its zip,
the rest in its parent's), a merged one (a parent's zip holding its
clones' chips; the clone needs no zip of its own) and a non-merged one
(every chip in the clone's zip). The loader then sees only the listed
chips, so a merged zip's two chips for a socket are no longer a
question. What it says, as Model 2's check does (a chip of the right
size and another hash is a warning; another size and a missing chip
are errors):

| Case | Message |
|---|---|
| A parent's zip missing | `vf3c: 35 of its chips are vf3a's, and there is no vf3a.zip or vf3a.7z in rom or rom/model3: add vf3a.zip` |
| The set's own zip missing, its chips nowhere else | `vf3a: no vf3a.zip or vf3a.7z in rom or rom/model3 (N of its chips are in no other zip)` |
| A chip missing | `kid: 1 chip in none of kid.zip, dad.zip: p.18 (0x8 bytes, crc32 ...)` (the first four, then how many more) |
| A chip of another size | `kid: kid.zip's K.17 is 0x10 bytes, where chip k.17 is 0x8 (crc32 ...)` (an error) |
| A chip of the right size and another CRC | `warning: kid: kid.zip's k.17 has crc32 ..., not the listed ..., and no zip of the set has that; using it anyway` |

A list made from the zips on disk takes their chips as the good ones.
Where one is thought a bad dump it is named in `SUSPECT`
(`crates/romset/src/games/model3.rs`), marked in the list, and opening the
set warns of it: so far `vs298`'s `epr-20917.17`, whose byte at `0xABF07`
stops the game 1,567 frames in (docs/games/vs2.md; whether the chip
itself reads so is not known). A dump known to be another than the
listed one, by its CRC, is named in `OTHER_DUMPS` (same file) with the
listed dump's CRC: a zip with it opens with a warning that says why,
and `make m3-manifest` lists the listed dump for it. So far
`magtruck`'s two program chips in `rom/model3/` (a bad `.18`, and a
`.20` one bit from the listed one: "Other dumps of the sets",
below).

Several problems go on one line, joined by `;`, so the launcher, which
shows the Model 3 player's `error:` line, shows them all. A set with no
list would be loaded unchecked, by socket, as before.

| Sockets | `vf3a` | Role |
|---|---|---|
| 17-20 | 4 x 512 KB | The PowerPC program (**run**) |
| 1-4, 5-8, 9-12, 13-16 | 4 x 4 MB each | The data ROM, four groups of 16 MB (**run**: groups 1-4 and 13-16, and by the pictures in them 5-8 and 9-12) |
| 22, 24 | 2 x 4 MB | unconfirmed |
| 26-41 | 16 x 2 MB | The model ROM, read by the 3D hardware and not by the CPU (**run**: the scene's links land on models in it; see PCI device 13) |
| 21 | 512 KB | unconfirmed |

### Other dumps of the sets (2026-12-29)

Other dumps of 24 of the sets (`dayto2pe`, `daytona2`,
`dirtdvls`, `eca`, `fvipers2`, `harley`, `lamachin`, `lemans24`,
`lostwsga`, `magtruck`, `oceanhun`, `scudplus`, `scud`, `skichamp`,
`spikeofe`, `spikeout`, `srally2`, `swtrilgy`, `vf3tb`, `vf3`, `von2`,
`vs298`, `vs299a`, `vs2`) was compared with `rom/model3/` by the CRC-32s
its zips record (names, sizes and CRCs only):

- **Three program revisions not in `rom/model3/`**, now sets of their own
  (versions of their titles, their other chips their parents'):
  `vf3d` (`epr-19227d.17` to `epr-19230d.20`, in those dumps'
  `vf3.zip`), `harleyb` (`epr-20393b.17` to `epr-20396b.20`, its
  `harley.zip`) and `oceanhuna` (`epr-21114a.17` to `epr-21117a.20`, its
  `oceanhun.zip`). Each differs from the revision here in a third to
  three quarters of its bytes: new programs, not other dumps. What each
  shows: `docs/games/vf3a.md`, `harley.md` and `oceanhun.md`, "Revision
  ...".
- **`magtruck`'s `epr-21433.18` and `epr-21434.20`**: the same names and
  sizes, other CRCs, and only 58 and 1 bytes apart, each by one bit: not
  a revision, one of the two dumps is bad. In `.18` every difference is
  bit 0 of a byte at an offset ending in `0x8A` or `0x8C`, and two of them
  fall in code, where the other dump has the instruction that fits
  and `rom/model3/`'s does not (`docs/games/magtruck.md`, "The two dumps
  of its program"): the list now has those dumps, so a
  `magtruck.zip` with the older ones opens with a warning for each.
  Which of the two `.20` is right is *unconfirmed* (one bit, in data).
- **Its `scud.zip` is `scuda`'s chips** (`epr-19688.17` to
  `epr-19691.20`, not `scud`'s `epr-19731.17` to `epr-19734.20`); its
  `scudplus.zip` holds `scudplus`'s chips and its parents' (46 chips to
  our 11); its `eca.zip` lacks `ecau`'s first and last program chips and
  `epr-19338a.bin` (38 chips to our 42); its `lemans24.zip` lacks
  `epr-18261.ic9`. Some chips are named otherwise with the same CRC
  (`lemans24`'s program as `epr-19887b.17` to `epr-19890b.20`,
  `lostwsga`'s as `epr-19936a.20` to `epr-19939a.17`, `vs299a`'s
  `epr-21539a.21`, `vf3`'s and `vf3tb`'s `epr-19231.21`): the check goes
  by CRC, so a name is no matter.
- The other sets' program chips are the same as ours, `von2`, `vs2`,
  `vs298` and `vs299a` among them: no other program for the protection
  device's sets, and `vs298`'s doubtful `epr-20917.17` is the same dump
  (`SUSPECT`).
- **Three chips in no zip here**, all three Z80 programs by their code
  (each starts `DI`, `IM 1`, a jump to `0x0100`; `RETI` at `0x0038`'s
  routine, `RETN` at `0x0066`; read with Ghidra's Z80 language in a
  scratch project, deleted after; no listing kept) [code; nothing run]:
  - `epr-18022.ic2` (64 KB, CRC `0ca70f80`), in **every** one of those
    zips, fighters' too. 5.8 KB of code and no text. It tests its
    8 KB of RAM at `0xE000`, sums its ROM (the sum of its words must be
    0), and on a failure writes `0xC0` (RAM) or `0xF9` (ROM) and `0x86`
    to its output ports `0x22` to `0x25` and stops: read as active-low
    seven-segment patterns those are `0`, `1` and `E` (an error number on
    digits: *unconfirmed*). Its interrupt takes a command byte from port
    `0x21` when two reads agree and it differs from the last, as the
    drive boards' programs take theirs (`docs/force-feedback.md`, "Which
    side 5 and 6 push"), and steps seven channels of patterns from tables
    in its ROM into ports `0x22` to `0x25` and two bits of `0x26`; port
    `0x20`'s bits pick among its main loops (switches, *unconfirmed*). It never answers the command (no
    port written back as the drive boards' `0x29`). A board of lamps or
    lit displays that the main board sends commands to is the likeliest
    reading; which board, and which games have it, is *unconfirmed*. No
    game here was seen to need it (every set runs without it), and the
    board model does not run it.
  - `dvctbd.bin` and `epr-21119.ic8` (64 KB each, CRCs `f5208c59` and
    `65082b14`), in its `swtrilgy.zip` only. Both carry the text
    `STARWARS DX    SEGA V19980430 by HIDE.YAMADA` and use exactly the
    I/O ports of `scud`'s drive board program (`epr-19338a.bin`: the
    command read at `0x28`, the answer written at `0x29`, and `0x10`,
    `0x11`, `0x1C` to `0x23`, `0x2A`, `0x2C` to `0x2E`, `0xF0`, `0xF1`):
    **two versions of the drive (motion) board's program for the
    deluxe Star Wars cabinet**, on the same board as the racers'. They
    differ in 24,056 bytes (`epr-21119.ic8` the larger program, 25.7 KB
    to 23.5 KB); which is the later is *unconfirmed*. As with the
    racers' drive boards, the board model does not run the Z80: the
    player reads the game's side of the port (`docs/force-feedback.md`).
    *Read 2026-12-30* (docs/force-feedback.md, "The lever's board's
    program"): `epr-21119.ic8` is the program the game's bytes fit
    (`0xC8` turns its servo on); `dvctbd.bin`'s state table has no entry
    for `0xC8`, so it is an older one. Their commands drive the
    feedback lever's two axes; the game's hit is wired as a pad rumble.

**The audit of 2027-01-02.** Every file of the 24 zips in `rom/model3/`
was looked up by CRC in the sets' lists, and each set's sockets against
its zip's. The only files no set reads are 64 KB Z80 programs of boards
the model does not run: `epr-18022.ic2` and `swtrilgy`'s two (above), and
the drive boards' `epr-19338.bin`, `epr-19338a.bin`, `epr-20985.bin` and
`epr-20512.bin` (docs/force-feedback.md, "Which side 5 and 6 push"). No
set leaves out a program, data, model, texture, sound or music chip its zip
has, but for other revisions' programs. Not looked at: the sets with no zip
here (`bass`, `getbass`, `bassdx`, `swtrilgyp`).

None of the three is listed for any set (the lists hold what the board,
sound and music models read), and the loader passes over them. Running
them would take a Z80 board model of their own (the Z80 core is there,
`crates/z80`, for Model 2's sound board); nothing here needs it to run a
game.

The loader takes those dumps' zips as they are (2026-12-29): a
listed chip not in the set's zip or its parents' is looked for in the
zips of the other sets of its title (`model3::rom`, `family`), so
`vf3d` opens from a `vf3.zip` that holds its program, `harleyb` from a
`harley.zip`, `oceanhuna` from an `oceanhun.zip`, `scuda` from a
`scud.zip` with its chips, and a zip under its own name (`vf3d.zip` with
the four chips, as `vf3c.zip` has its four) works as before. A set whose
program is in none of its title's zips (`scud` with only those
dumps' `scud.zip`) still says which zip to add.

*Confirmed (by running them, 2026-12-29):* each of the 24 zips booted as
it is, under its own name, for 1,500,000,000 instructions with
`--ppc-jit` (`make m3-boot SET=... ROM=DIR M3_STEPS=1500000000
M3_ARGS=--ppc-jit`, DIR a folder whose `model3/` holds them): 19 end in
the same state hash as from `rom/model3/` (the hash goes by the chips
read, and those are the same); `harley`, `oceanhun`, `vf3` and `scud`
stop at the check, their program chips in none of their title's zips
there, and `harleyb`, `oceanhuna`, `vf3d` and `scuda` open from those
zips instead (`scuda` to the same hash as from `rom/model3/scuda.zip`,
the other three to the same hash as from a zip of their four program
chips beside `rom/model3/`'s); `magtruck` runs on the other dumps of its
two chips (another hash from the first frames). No warning but
`vs298`'s (`SUSPECT`).

## The ROMs (run)

**Four chips make a 64-bit word.** The chips are 16 bits wide and side by
side on the data bus: of a group, the highest socket holds the most
significant 16 bits of each 64-bit word and the lowest the least, and a
dump keeps a chip's 16-bit word low byte first.

For the program this was found by scoring all 72 ways of combining the
four chips (24 orders, as byte lanes of a 32-bit word or 16-bit lanes of
a 64-bit word in either byte order) by counting two words every PowerPC
program is full of, `blr` and `mflr r0`: this layout and the same with
each 64-bit word's halves exchanged lead with 1,599 and 971 (the next
has half as many), and only this one has code at the reset vector that
runs. The image's first words are pointers into itself at `0xFFE0_xxxx`.
For the data ROM it shows in what the boot code reads there (below):
sockets 4 and 1 of the first 64-bit words hold the two halves of a
table the code walks, and 3 and 2 the zeros between them.

**The program** ends at the top of the address space: 2 MB at
`0xFFE0_0000` for `vf3a` and `scud`, 8 MB at `0xFF80_0000` for `srally2`
(4 x 2 MB chips). The 603e's reset vector is `0xFFF0_0100`.

**The data ROM** is a space of four 16 MB groups, sockets 1-4 first. It
shows through two 8 MB windows:

| Window | Shows |
|---|---|
| `0xFF80_0000`-`0xFFFF_FFFF` | The data ROM's first 8 MB, with the program over the top of it |
| `0xFF00_0000`-`0xFF7F_FFFF` | One of its eight 8 MB banks, chosen by a byte written to `0xF010_0008` |

The evidence, from `vf3a`:

- Its boot code reads a table at `0xFF80_0000` (below) whose layout is
  exactly what the first words of sockets 1-4 hold, and the offsets in it
  lead to more tables that the game's miss handlers then use without a
  fault. So `0xFF80_0000` is the start of group 1-4.
- It has a routine that takes a number 0 to 7, keeps it in RAM, rotates
  its three bits left by one, inverts them and writes the byte to
  `0xF010_0008`. At start-up it writes `0xFF` (0). Before it reads a
  table of pointers at `0xFF30_0000` it gives 7 (`0xF8`) and afterwards
  0 again. The words of sockets 13-16 at offset `0xB0_0000` are pointers
  to `0xFF30_xxxx`, in rising order, and the first leads to data the
  game then reads through in order. So `0xF8` selects the second half of
  group 13-16: the last 8 MB of the space, the groups following one
  another in socket order.
- The bank is the register's low three bits, inverted, counting 8 MB
  banks through the sockets in order; the game's own numbers are those
  rotated right by one bit. The routine's rotation says so, and the
  data bears it out: `vf3a` has tables that give the number (5 or 6)
  and the place in the bank of each picture it loads, as records
  `0x2_0018` bytes apart, and the chips hold such records, each with a
  24-byte header and one of the words the game sends with the picture,
  in the fourth and sixth 8 MB (banks 3 and 5: its 5 and 6 rotated),
  58 and 26 of them, just as many as the tables call for. Read the other
  way round (its numbers as the banks) the game sends model data as
  pictures, and `scudj` faults.

Unconfirmed: the bank at reset, what the register's other bits do, and
whether the part of group 1-4 under the program can be reached.

## The memory map

What the model has (`crates/model3/src/bus.rs`):

| Address | What | How it is known |
|---|---|---|
| `0x0000_0000`, 8 MB | RAM | **run**; the size is unconfirmed: `vf3a` uses and maps 2 MB, `srally2` writes up to `0x0057_FFCC` |
| `0xF00C_0000`, 128 KB | Memory | **run**: `vf3a` writes `0x5555_0000` and `0xAAAA_0000` to each word and reads them back, so only the top 16 bits of each 32-bit word are tested. The model keeps all 32. Purpose unconfirmed |
| `0xF004_0000` | Control latch, a byte | **run**: the game sets and clears its bits one at a time, reading it back each time. Bits 5, 6 and 7 are the EEPROM's data in, chip select and clock (below). Bit 0 is set before the EEPROM is used and seems to choose what `0xF004_0004` shows; bit 4 is set at the start of each EEPROM command. Both unconfirmed |
| `0xF004_0004`-`0xF004_003C` | Switches, dials and lamps, a byte each | **run**, below ("Inputs") |
| `0xF008_0000`, `0xF008_0004` | The serial port the sound commands go out of | **run**, below |
| `0xF010_0008` | Data ROM bank | **run**, above. It reads back the byte written: `srally2` writes it and reads it until it does (its loop at `0x0007_4EF8`); the first board's games were not seen to read it |
| `0xF010_000C`, `0xF010_0010` | The chips' scan chain: its clock, mode and data-in lines, and its data out | **run**, below |
| `0xF010_0014`, `0xF010_0018` | Interrupt enable and status, a byte each | **run**, below |
| `0xF100_0000`-`0xF111_FFFF`, `0xF118_0000`-`0xF118_00FF` | The 2D device: its memory and its registers, little-endian words | **run**, below |
| `0xF118_0010` | Acknowledges the video device's interrupts | **run**, below |
| `0xF080_0CF8`, `0xF0C0_0CFC` | PCI configuration: address and data, little-endian | **run**, below |
| `0xC000_0000` (`vf3` sets), `0xF900_0000` (`scud` sets), 256 bytes | The SCSI chip's registers, where the game puts them | **run**, below |
| `0xFF00_0000`, 8 MB | Data ROM, banked | **run**, above |
| `0xFF80_0000`, 8 MB | Data ROM, then the program | **run**, above |
| `0xC000_0000`-`0xC003_FFFF` (`scud` sets and the later board; with the board on, a `vf3` set's SCSI chip keeps its 256 bytes at `0xC000_0000`) | The network board: its shared memory (64 KB), its registers at `0xC001_0000` (little-endian half-words) and its program's memory from `0xC002_0000`. **Modelled, off by default** (`m3-boot --net-board`): one node, answering as up; `crates/model3/src/netboard.rs`, docs/model3-link.md, section 5 | **run** |
| `0xC200_0000`, 32 bytes (`srally2`) | The later board's PCI device 13, which copies words to the 3D hardware | **run**, The later board, below |
| `0xFE14_0000`-`0xFE14_003C` (`srally2`) | The clock: sixteen 4-bit registers, a byte every four, and the battery's lines in the byte after | **run**, The later board, below |

Everything else reads zero, drops writes and is logged. The later
board's other registers are the ones above at `0xFE0x_xxxx` in place of
`0xF00x_xxxx` and `0xF01x_xxxx`.

### The game's own map (run)

`vf3a` runs with address translation on, and what it counts as there is
in its data ROM. At `0xFF80_0000` are sixteen pairs of words, one for
each 256 MB segment: flags for the segment register (its key and
no-execute bits) and the offset of a 4 KB table with one byte for each
64 KB of the segment. The boot code makes each segment register point at
its table, and the game's data TLB miss handlers (below) read the byte
for the faulting address: bit 2 says the page is there, bits 0-1 are the
page table entry's PP, bit 7 its C, bits 3-6 its W, I, M and G. Five
tables serve the sixteen segments. `pages::map` reads them back through
the segment registers, and `m3-boot` prints them:

| Range | Access in the table | Cache |
|---|---|---|
| `0x0000_0000`-`0x0009_FFFF` | read only | cached |
| `0x000A_0000`-`0x001F_FFFF` | read, write | cached |
| `0x8000_0000`-`0xBFFF_FFFF` | read only (but see below) | inhibited |
| `0xC000_0000`-`0xEFFF_FFFF` | read, write | inhibited |
| `0xF000_0000`, `0xF004_0000`, `0xF008_0000`, `0xF010_0000`, `0xF014_0000`, `0xF020_0000`, `0xF040_0000`, `0xF050_0000`, `0xF060_0000`, `0xF070_0000`: 64 KB each | read, write | inhibited |
| `0xF00C_0000`-`0xF00D_FFFF` | read, write | inhibited |
| `0xF080_0000`-`0xF1FF_FFFF` | read, write | inhibited |
| `0xF800_0000`-`0xFEFF_FFFF` | read, write | inhibited |
| `0xFF00_0000`-`0xFF7F_FFFF` | read only | inhibited |
| `0xFF80_0000`-`0xFFFF_FFFF` | read only | cached |

This is the programmer's list of where the board's devices are, each to
64 KB, and it is the best guide there is to what to look for next. The
first line is the program's copy in RAM, write-protected. For addresses
`0x8000_0000`-`0xBFFF_FFFF` both data handlers override the byte and
load a read and write entry, so that gigabyte is writable whatever the
table says. Whether other games keep this layout is unconfirmed (`vf3c`,
`vf3tb` and the three `scud` sets get as far and show a map; `srally2`
runs its frames with translation on, MSR `0xB032`, and no such tables:
its segment registers do not point at any. What it maps its memory with
instead was not looked at).

## What `vf3a`'s boot does (run)

1. Writes registers at `0xF8FF_F000` and up, byte-reversed (the device is
   little-endian), some from a table in the ROM of address and value
   pairs with markers for a pause and for the end.
2. Waits until bit `0x0100_0000` of the time base is set: 2^24 ticks. (If
   the time base ticks every four cycles of a 66 MHz bus, that is 1.02 s.
   The bus clock is an inference from this, unconfirmed. The model ticks
   once every 6 instructions, below.)
3. **Copies `0xA_0000` bytes from `0xFFF1_0000` to RAM at 0 and runs
   there.** The exception vectors and the program proper execute from RAM,
   not ROM. For the recompiler this is `srallyc`'s case
   (`docs/recompiler.md`): code has to be taken from the copy and checked
   against RAM, not found by walking the ROM from reset.
4. Sets the segment registers from the table at `0xFF80_0000`, SDR1 to
   `0xFF80_0000`, and the BATs, and turns translation on (MSR = `0x3032`):

   | BAT | Range | Access |
   |---|---|---|
   | IBAT0 | `0x0000_0000`, 512 KB | execute |
   | IBAT1 | `0xFF00_0000`, 16 MB | execute |
   | DBAT0 | `0x0000_0000`, 512 KB | read only |
   | DBAT1 | `0x0010_0000`, 1 MB | read and write |
   | DBAT2 | `0xFF80_0000`, 8 MB | read only |
   | DBAT3 | `0xF000_0000`, 32 MB | read and write, cache inhibited, guarded |

5. Data outside the BATs goes through the 603e's software TLB, **which
   the game loads with its own handlers** at `0x1100` (loads) and
   `0x1200` (stores). They do not search a hashed page table: they read
   the byte for the address from the segment's table and load an entry
   that maps the page to itself with that byte's protection and cache
   bits. So translation is on but flat, and the TLB carries protection
   only. A page whose byte is not valid goes to the game's fault routine
   in the ROM, which stops in a loop. The handlers also read the PVR: for
   version 6 with a revision below `0x0103` they add an attribute bit.
   The instruction miss handler at `0x1000` loads nothing and goes
   straight to the fault path: code runs only where the two IBATs allow.
6. Clears RAM from `0x000A_0000`, tests the memory at `0xF00C_0000`,
   selects data ROM bank 7 and unpacks data from it, writing 64 KB of it
   byte-reversed to `0xF100_0000`.
7. Reads all 64 words of the settings EEPROM (below), which is blank,
   then writes all 64.
8. Sets more registers, turns interrupts on (MSR = `0xB032`) and from
   then on does its work a frame at a time, waiting between frames for
   the frame interrupt's handler to count one (below).
9. Checks the board's chips over the scan chain (below) and loads
   values into one of them, among them a 256-entry table.
10. Sets up PCI device 13 through the configuration ports: command
    register `0x0042`, and base address `0x8000_0000`. Each frame after
    that it reads nine little-endian words at `0x8400_0000`-`0x8400_0020`.
11. About five seconds in (frame 180 to 300 of the model's), reads the
    chips' IDs once more, and halts if one is not what its code holds.
    The halt routine prints a message (the games' ROMs hold a table of
    them, one for each CPU exception and each kind of chip) and shows a
    code on the output byte at `0xF010_001C`: `0xFF` and the inverted
    code, alternating every 2^22 time-base ticks.
12. Copies to the device at `0x8000_0000` with the SCSI chip (below):
    12 bytes to `0x9C00_0000`, then 910,304 bytes to `0x8C10_0000`,
    29,752 to `0x8E00_0000` (twice) and 1,032 to `0x9400_0000`, each
    staged in RAM at `0x000A_0000`. It also writes `0xDEAD_DEAD` to `0x8800_0000`
    eight times.
13. Times PCI device 13 against the frame interrupt (below), and sets
    the decrementer's period from it.
14. Sends that device more: one word to `0x9000_0000`, a megabyte to
    `0x9800_0000`, and then, frame after frame, new contents for
    `0x8E00_0000` and the word `0xDEAD_DEAD` to `0x8800_0000`; when what
    it shows changes, pictures to `0x9400_0000` and more for
    `0x8C00_0000` and `0x9800_0000`. In 1,800 frames it makes 34,277
    copies of 88 MB in all and writes `0x8800_0000` 1,507 times. This is
    the game running: between frames it waits for the frame interrupt's
    count.

### Interrupts (run)

The external interrupt handler (the vector at `0x500` jumps to it) reads a
byte at `0xF010_0018`, masks it with the byte the game wrote to
`0xF010_0014` (`0x6E`), and calls a routine for each bit set:

| Bit | Its routine |
|---|---|
| `0x01`, `0x02`, `0x04`, `0x08` | Does its work, then writes the bit as a little-endian word to `0xF118_0010` and waits for the status bit to clear. `0x02` is the frame's: it reloads the decrementer, reads the inputs, calls a routine the game registers and counts in the byte the main loop waits on. `0x04` and `0x08` count in bytes of their own and note the time base: the 3D hardware's drawing and geometry done (below); `0x01` only acknowledges |
| `0x10`, `0x20`, `0x80` | Only waits for the status bit to clear |
| `0x40` | Calls a routine, then waits for the bit to clear |

So `0xF010_0018` is which sources want service and `0xF010_0014` which may
interrupt, and four of the sources belong to the device at `0xF118_0000`,
which clears them when told. Source `0x40`'s routine sends the next byte
of a buffer to `0xF008_0000`: the serial port's (below). Before any of this the
handler serves the SCSI chip (below), whatever the status byte says: the
chip's interrupt is not one of that byte's sources. The
decrementer has a handler too, which counts and notes the time base.

**Sources `0x04` and `0x08`: the 3D hardware's (code, 2026-12-21).**
Every set enables `0x08` (`0x6E`, `0x6F`, or `0x2E`/`0x2F` in
`lostwsga`, `srally2`, `srally2x` and `swtrilgy`: *run*, the enable byte
3,000 frames in, 30 sets). The games' code says what the two are, alike
in both of their libraries (`vf3a`, `scud`, `daytona2`, `spikeout`,
`harley`, `von2` read):

- Each routine notes the time base when its source fires, `0x08`'s in
  one word and `0x04`'s in another, counts in a byte or word of its
  own, and calls a routine the game may register (`vf3a`'s for `0x08`
  works its coin meters' pulses through `0xF004_0014`, a step each
  time).
- The decrementer's handler (it fires at the point of the frame where
  PCI device 13's status bit changes, below) works out the time since
  `0x08`'s note, and the frame interrupt's handler the time since
  `0x04`'s; each then clears the note.
- `vf3a`'s debug page prints those two times in microseconds (ticks ×
  4 / 66) beside `POWER` (the CPU's time to spare in the frame) and
  `FALSE` (the frames it missed), labelled **`GP`** and **`DP`**: so
  `0x08` is the 3D hardware's geometry processor done with a frame,
  and `0x04` its drawing (display) side done, each read as the time to
  spare before its deadline.
- `von2` writes the trigger (`0xDEAD_DEAD` to `0x8800_0000`, its
  routine `0x17EE40`), and then waits a frame at a time, at most two,
  for `0x08`'s count to move before it sends the next item of its 3D
  data (`0x181BFC`, `0x18430C`, `0x1840C4`; `docs/games/von2.md`).
  `spikeout`, in one state of its own (`0x13`, `0x19`), waits each
  frame for `0x08`'s note to be set before it waits for the frame
  (`0x3194C`).

So the model raises `0x08` a while after each trigger
(`bus::IRQ_GEOMETRY`, `GEOMETRY_TICKS`: an eighth of a frame of the time
base, on either board). A trigger while one is in hand is taken with it
(one interrupt). *Unconfirmed*: the time (on the board it would follow
the scene; the games show only that it ends before the status bit's
turn, and `von2`'s loader that it ends within the frame of a trigger
made early in it: with it, its `INITIALIZING` count reaches 100% as the
game counts it, not 200%), and whether a second trigger before the
first is done gets its own interrupt. `0x04` (drawing done) is not
raised: nothing found waits on it (`vf3a`'s wait for it, `0x1EB64`, and
`von2`'s reader of its count, `0x189270`, have no callers found).

Before (to 2026-12-21) the model never raised `0x08`: every set's count
of it stayed still, `von2`'s start-up took twice its length, and
`vf3a`'s coin meters never pulsed. With it, `vf3a`'s boot draws the
same pictures on the same frames (and the 3D hardware is triggered the
same number of times); its state hash at 2,400 frames
(`make m3-boot SET=vf3a M3_STEPS=4000003200 M3_ARGS=--ppc-jit`) is
**165e5bac3b0744e4** (it was 7a36515af7937385), the difference 145
bytes of the state: `0x08`'s count and its neighbours in RAM, the
stack the interrupts use and the processor's registers.

The other sets, each run 4,000 frames from reset with and without it
and their pictures compared (every 150th trigger, 2026-12-21, *run*):
`vf3tb`, `vs2`, `vs215`, `vs298`, `vs299`, `scud`, `srally2`,
`srally2x`, `lemans24`, `harley`, `spikeofe`, `eca` and `lamachin` draw
the same pictures on the same frames (their hashes change as
`vf3a`'s); `daytona2` makes no trigger that early and is unchanged.
`von2`, `dirtdvls` and `magtruck` (version C's library) start sooner,
the same pictures by some 2,500, 870 and 270 frames. `lostwsga`,
`spikeout`, `bass`, `getbass`, `fvipers2`, `swtrilgy` and `skichamp`
show the same attract a frame to a few earlier or later, and
`oceanhun` up to 14 frames later by frame 4,000; looked at side by
side, nothing is drawn worse. Which of those timings is the board's
is *unconfirmed*.

The model raises source `0x02` once every `FRAME_PERIOD` instructions,
`0x08` as above, and clears the four video sources on a write to
`0xF118_0010`. What the frame source is on the board (the start of
vertical blanking would fit), when `0x01` fires, and the rates are
unconfirmed. The model's rates
are nominal: a frame is 1,666,668 instructions and the time base ticks
every 6, which is 60 frames a second and a 16.7 MHz time base at 100
million instructions a second. That is the first board; the later
board's frame is 2,777,780 instructions, 10 to a tick ("The later
board", below).

### The chips' scan chain (run)

The games clock a serial chain by hand: they write a byte to
`0xF010_000C` with the clock low, read bit 5 of `0xF010_0010`, and write
the byte again with bit 6 set. Bit 2 and bit 5 of the byte are the two
inputs; bit 7 is always set (unconfirmed what it is). The sequences are
those of an IEEE 1149.1 test access port, "JTAG" (the standard is the
source for the state machine, the bypass register and the instruction
register's capture): six clocks with bit 2 high and one low to reset,
then scans of the instruction and data registers. So bit 6 is TCK, bit 2
TMS, bit 5 TDI, and bit 5 of `0xF010_0010` TDO.

What is on the chain, from what the games shift and what they expect
back (`crates/model3/src/scan.rs`):

- **The chips.** After a reset the games read 196 bits of data and look
  for a 32-bit ID at six places in them, skipping four single bits; if
  that fails they read 296 bits and look for nine. By the standard a
  chip with an ID register gives it after a reset and one without gives a
  single zero bit, so the chain is ten chips or seventeen. From the
  data-out end: three chips with no ID, two Mars, one with no ID, an
  Earth (those seven twice on the longer chain), then Venus, Mercury and
  Jupiter. The names are the games': each kind has an error message of
  its own ("... ASIC HAS A DIFFERENT ID CODE").
- **The IDs.** `0x?16C_3057` Mercury, `0x?16C_4057` Venus, `0x?16C_5057`
  Earth, `0x?16C_6057` Mars, `0x?16C_7057` Jupiter. The top four bits are
  the standard's version field, and the games differ in the versions they
  insist on: the `vf3` sets want Mercury 2, Venus 1, Earth 2, Mars 1,
  Jupiter 1; the `scud` sets want 3, 2, 3, 2, 3. When they probe for
  which chain the board has they ignore the version.
- **The instruction registers.** The games load 46 bits of instruction on
  the shorter chain and 77 on the longer. Their instruction for reading
  the IDs again is `00011` in every chip with an ID and ones in the
  others, which fits only if the chips with IDs have 5-bit instruction
  registers and the others 4-bit ones (46 = 4 x 4 + 6 x 5, 77 = 7 x 4 +
  9 x 5). All ones is the standard's bypass.
- **Jupiter's registers.** With every other chip in bypass the games load
  Jupiter with instruction 8 and 33 bits of data, 16 and 10 bits, and 15
  and 25 bits (the lengths are the bits shifted less one for each other
  chip). Under 15 they send 256 values in a row, `0x0002_0202` times 0
  to 255: three bytes that count together, above a zero bit. What the
  registers are is unconfirmed; three 8-bit ramps would be a table for
  each of red, green and blue.

The model has the chain as chips with those registers. It picks the
shorter chain (`--chain 9` the longer: the games accept either, and which
board each ran on is unconfirmed) and gives each kind of chip the version
the program compares with, found by looking in the program ROM for the
instruction pairs that load the IDs (`scan::versions_in`). Registers
other than the IDs read zero, and what is loaded into them is recorded
and does nothing. `srally2` shifts the same registers with other lengths
and reads one of them back; the later board's chain has them its way
(The later board, below).

### PCI configuration and the SCSI chip (run)

The games set devices up with pairs of accesses: a little-endian word to
`0xF080_0CF8`, then a read or write at `0xF0C0_0CFC`. Their helper
builds the word from a register, device, bus and function number in the
layout of the PC's `0xCF8` port, with bit 31 set. What they do with it:

| Device | Seen |
|---|---|
| 14 | Register 0 read and compared with `0x0001_1000`. If it matches: `0x14` set to `0xC000_0000` (`0xF900_0000` in the `scud` sets), `0x0C` to `0x0000_FF00`, `0x04` to 6 |
| 13 | `0x04` set to `0xFFFF_0042` and `0x10` to `0x8000_0000`, three times |
| 11 | `scud` sets only: `0x04` set to 3 and `0x50` to 1 |

Read as PCI's standard header, device 14 has vendor `0x1000` and device
ID 1, and is told to answer at `0xC000_0000` as a bus master. Vendor
`0x1000` is Symbios Logic (once NCR) and its device 1 the 53C810 SCSI
controller. **The games never use it for SCSI.** They use its script
processor to copy memory, and what they do matches that chip's registers
(named here as its data manual names them, from memory of the manual
and not checked against it; every bit below is also plain in the games'
own code):

- At set-up they write `0xC1` to `+0x38` (DMODE; bit 0 is manual start)
  and set bit 3 of `+0x39` (DIEN: interrupt when a single step ends).
- To copy, a routine writes five little-endian words to RAM: `0xC000_0000`
  plus a byte count, a source, a destination, `0x9808_0000` and 1. That
  is a memory move instruction and an interrupt instruction. It writes
  the script's address to `+0x2C` (DSP) and sets bits 2 and 4 of `+0x3B`
  (DCNTL: start, single step). Another routine starts a longer script
  the caller made.
- The interrupt handler reads `+0x14` (ISTAT) and, if bit 0 is set,
  `+0x0C` (DSTAT). If bit 3 there is set (a step ended) it reads the
  script pointer back, expects it 12 on from where it was, and looks at
  the instruction it points to: if that is `0x9808_0000` the copy is
  done and it sets the flag the main code waits on; if not it starts the
  next step. So the interrupt instruction is never run.

The model (`crates/model3/src/scsi.rs`, and `Bus::run_script`) has the
configuration registers the games use, the chip's registers at the
address the game gives it, and those two instructions; anything else in
a script stops it and is reported. The memory is moved at once, and the
chip says the step has ended 1,000 instructions and one for each byte
later (`SCRIPT_STEP`; nominal, unconfirmed).

**The chip's interrupt is not in the status byte.** The handler looks
at the chip first on every interrupt, whatever the byte at
`0xF010_0018` says, and its routine for source `0x20` (the one the
chip's was first taken to be) only waits for that bit to clear. Were
`0x20` the chip's line, a step that ended between the handler's read of
the chip's ISTAT and its read of the status byte would leave it in that
wait for ever, interrupts off and nothing to read the chip's DSTAT. The
model did exactly that once accesses took time: `vf3a` stopped on
"Round 2 Ready" and `scudj` with its race clock at 58, both in the loop
at `0x1C3C` (`0x1DD4` in `scudj`) with the status byte at `0x62`. With
about 1,100 copies a second and 60 frame interrupts, the board would do
the same every minute or so if it were wired that way. So the chip
interrupts the CPU without a bit in that byte, and a step that ends
inside the handler is served when the handler is entered again (`vf3a`,
`scud`, `srally2` and `vf3tb` then run 18,000 frames, five minutes,
without stopping). The
model has it so, gated by bit `0x20` of the enable byte, which the
games set (unconfirmed that it is that bit's; and what source `0x20`
of the status byte is, is unknown: nothing in the model raises it).
Devices 13 and 11 are not modelled: their registers are logged.

### PCI device 13 (run)

The games give this device `0x8000_0000` (configuration register `0x10`)
and use seven parts of the 512 MB above it. Its memories are written
only by the SCSI chip's copies, never by the CPU. It is the 3D hardware:
what the games send it is a scene (below). Words are little-endian, and
the games store them in RAM already swapped. (On the later board the 3D
hardware is at the same address behind another PCI device 13, which
makes the copies, and pictures and the model ROM are named a little
differently: The later board, below.)

| Address | What it is, from `vf3a` |
|---|---|
| `0x8400_0000`, nine words | Status, read by the frame interrupt's handler every frame. Five bits of the first (`0x0080_0000` to `0x0800_0000`) are kept in bytes of their own |
| `0x8800_0000` | `0xDEAD_DEAD` written once the frame's copies are made: "draw this", by the look of it. 1,507 times in 1,800 frames |
| `0x8C00_0000` | Scene memory, words 0 up. The game fills it from `0x8C10_0000` when what it shows changes (910,304 bytes at start-up) and patches records of it afterwards |
| `0x8E00_0000` | Scene memory, words `0x80_0000` up: the part rewritten as the game runs, a few records each frame |
| `0x9000_0000` | One word: the address of a picture in the model ROM, which the device takes from there (`0x00FE_AAF8`; pictures, below) |
| `0x9400_0000` | Where pictures are sent: every copy goes to this one address |
| `0x9800_0000` | Model memory: the game's own models, loaded when what it shows changes, some rewritten every frame |
| `0x9C00_0000` | Three words copied in once, first of all: `0x0000_7FFC`, 4, `0x0002_0000`. Unknown |

**The status bit.** Before its first frame the game waits for bit
`0x0200_0000` of the first status word to change, notes the time base,
waits for the next frame interrupt and notes it again. It sets the
decrementer's reload value to a frame's length less that interval (at
least 32 ticks), so that the decrementer, reloaded in each frame
interrupt, fires at the point of the frame where the bit changed. So the
bit changes at one fixed point of each frame. The model flips it once a
frame, half way between frame interrupts (`FLIP_AT`). Unconfirmed: where
in the frame that point is, whether the bit flips once or goes up and
down, and what it means (which of two buffers is showing would fit).

**The scene.** Read off what `vf3a` leaves in the memories
(`m3-boot --dump13`), by following links from the first record: every
link followed leads to a record of one of the shapes below, through
1,527 of them 1,800 frames in. The links are confirmed that far; most
other words are not understood.

- A link is a word address in the scene memory: `0x8C00_0000` is words
  0 to `0x7F_FFFF`, `0x8E00_0000` words `0x80_0000` up (the two are
  `0x80_0000` words apart on the bus too). The address is the low 24
  bits; the top byte says what the link leads to.
- **Views**: records of 48 words, the first at word `0x80_0000`. Word 1
  links to the next view (`0x0100_0000`: none), word 2 to the view's
  first node, word 22 to its table of matrices, word 23 to a table of
  floats (unknown). The game keeps a copy of this memory in RAM at
  `0x000E_0010` and sends the parts it changes.
- **The views' layers.** Bits 3 to 5 of a view's word 0 are a number, 0
  to 7 (word 27 has the same bits, over 3). What is in a view of a
  higher number is in front of what is in one of a lower, however far
  off it is: the model draws the layers from the lowest up and begins
  the depths again for each. By the pictures, with all in one depth as
  before: `vs2`'s `1P` and `COM` marks (layer 1, 8,175 away, over a
  match in layer 0) were cut off by the stand behind them and its radar
  was not there; `harley`'s map (layer 2) was an empty box over its
  ride (layer 1), with the speedometer in 3; `lostwsga`'s black bars
  top and bottom of a cut-scene (layer 3) were missing; and `vf3a`'s
  fighters (2) stood to the waist in the desert's sand (1). `srally2`
  uses all eight numbers and `scudj` only 0; neither's frames changed.
  Unconfirmed: what bits 8 up of the word are (in `srally2` they count
  up the views, `0x500` apart), and whether the board keeps one depth
  for all and does this some other way.
- **What a view sees** is read from the game's code that builds the
  record (`0x0001_F9B4`; its sums give the words of all 36 views in
  four dumps exactly). The eye is where the placings put the origin and
  looks along -z, y up. A placed point `p`, `d = -p.z` ahead, is at
  `w11 + w8 * p.x / d` of the way across the view's rectangle and
  `w10 - w9 * p.y / d` of the way down it. Words 8 and 9 are half the
  cotangent of half the angle seen across and down (`vf3a`: 45° across),
  words 10 and 11 one half. The rectangle is in word 20 (`width * 4 -
  1` in its low 12 bits, `height * 4` from bit 16: 496 by 384) and word
  26 (its corner, times 16, 14 bits each, y from bit 16). Words 12 to
  19 are the inward normals of its four edges, word 3 the focal length
  in points over the square root of two. There is no near or far
  distance in it. That x is to the right and not the left is borne out
  by `scudj`, whose cars' lettering reads the right way round.
- **A view's haze.** Word 34 is a colour in its low three bytes, red
  first. Word 35, a float, is how much more of it there is for each
  unit of depth. Word 37 has in its low half, a signed number of 255,
  how much there is at no depth, and in the byte above the most there
  can be, of 255. So a point `d` away is mixed with
  `word 37's low half / 255 + word 35 * d` of the colour, no less than
  nothing and no more than the most.
  *Confirmed (by the picture):* `daytona2` shows a car's place in the
  race on two drums of numbers, a view of their own with the colour
  `0x000096`, 25.714 in word 35 and `0x00CC_F6F0` in word 37: nothing
  nearer than 0.354 away, four fifths blue from 0.385. The drums' fronts
  are 0.349 away and their edges 0.38, so the number in front is clear
  and the drum goes blue as it turns away. (Read as a share of 240 in
  255 over the whole view, as the model had it, the drums were all
  blue.) `lostwsga` has `0x0080_8080` and 0 in play, and as it asks to
  CONTINUE `0x00FF_FFFF` and `0x80` with no depth: the scene behind
  CONTINUE's map is washed half white, the map and the score (other
  views) as they were. `daytona2`'s views of its course have
  `0xDCFFFF`, 0.0005 and `0x00FF_000A`; `harley` `0xFFFFDA`, `1.0e-5`
  and `0x00FF_0013`; `scudj`'s views of the course white, `3.46e-4` and
  `0x08`; `srally2`'s race white, 0.001 and 0.
  `srally2`'s other stages: the town at night `0x333333` and 0.00128,
  the mountain `0xCCCCE5` and 0.002, the snow `0xBCC4CC` and 0.0029 to
  0.0085, changing from frame to frame as the snow thickens. Its cars
  are 4.2 long in the models' units, so a unit is a metre, and the
  desert is a third white 356 m off and the snow all grey 120 to 340 m
  off: the view's unit of depth is the models'.
  That what there is at no depth is mixed in, over everything, with no
  depth part needed, *is confirmed by two fades*: `harley`'s attract
  mode goes white at frames 1,130 to 1,149 with `0xFFFFFF`, 0 in word 35
  and word 37's low half up from `0x0C` to `0x100`, and `srally2`'s goes
  black at 3,429 to 3,466. Three other readings were drawn
  (2026-12-13): a tint (the colour times what is there) and nothing at
  all where word 35 is 0 both lose `harley`'s fade, and leaving out
  the polygons the light does not count on leaves `srally2`'s dust
  bright in a black scene. While such a number is up, some views that
  have 0 in word 37 hold it in the low byte of word 32 (`harley`'s fade,
  `scudj`'s night): the view's backdrop, below.
- **A view's backdrop.** The low byte of word 32 is how much of the
  view's haze colour (word 34) is in its rectangle where none of its
  polygons is, of 255 (`scene::View::backdrop`, `draw::List::backdrops`):
  mixed by that share over the 2D layers that are behind the 3D picture
  (black where they have nothing); where two views have one, the higher
  layer's, then the later's, alone. A view with `0x100` in word 0 goes on
  with the picture of the view before it, and its byte does not count
  (`scene::VIEW_GOES_ON`; seen in `bass` only). *By the data and the
  pictures of three games:*
  `bass` under water (2027-01-02) has `0xFF` and the water's colour in
  the first view of its scene, whose word 0 is `0x008`, and a picture of
  the sky in 2D layer 2. Until then the backdrop went under the 2D
  layers, and the sky was a bright band across the water, between the
  surface and the sea bed, where the scene has no polygon; over them it
  is the water, as the polygons beside it are by their haze. Above the
  water the first view has `0x63` or less (`0x26` in play), a tint on the
  sky, and the later views of the scene, `0x108`, keep a byte of their
  own (`0x63` beside `0xFF` under water, and a second time by the lake):
  counted again, the sky was all but gone. While a lure is chosen it has
  `0x99` with black, a dimmed sky. `eca`'s logo fades in from white by
  it, `lostwsga`'s lightning lights its page and `oceanhun`'s SEGA logo
  fades. 19 games' attract modes, a picture a second: nothing else
  changed.
  `oceanhun` has `0xFF` there in every view of its dives, with a haze
  that is whole some 60 units off (word 37 `0x00FF_0019`, word 35
  0.0143) in a teal that changes with the depth of the dive
  (`0x00C890`, `0x00B986`, `0x009B72`, `0x008E6A`), and all four 2D
  layers clear: between the surface and the sea bed, where its scene
  has no polygon, the picture was black, and the surface (see-through
  polygons) a dark green over it; it is now the sea's teal, the
  surface paler over it, the sea bed going into it seamlessly. Over the
  sea (frame 1,300) it has `0xFF` with a blue haze that adds nothing to
  its polygons (`0x075BC3`, 0 in word 35 and in word 37's low half):
  the band between the sea's far edge and the sky was black and is
  that blue. And `harley`'s white fade (frames 1,130 to 1,149, above)
  is held in this byte in the views that have 0 in word 37: the scene
  went white and the places with no polygon stayed black, until the
  last frames were black shapes on white; now they go white with the
  rest. Of the other games looked at, `daytona2` (`0x05` to `0x4A`),
  `scudj` (`0x19`) and `dirtdvls` (`0x14`) have bytes there in views
  that their skies or 2D layers fill: ten frames each of the eight
  games that drew well are the same to the point, but for `harley`'s
  fade. `swtrilgy` has 0 in every view.
  *Unconfirmed:* that the board does it so (a rule that fits these
  scenes), whether it is the view's rectangle or the whole screen
  that takes it, and which view's wins where they overlap.
- **How much of that a polygon takes** is in bits 11 to 15 of its
  word 6, of 16: of what depth adds to the haze, that many sixteenths
  (`scene::Polygon::haze`, `Haze::taking`). What there is at no depth
  it takes whole.
  *By the data, and the pictures of one game:* in `srally2` (16 frames
  of a desert race, 34 of the attract mode's three stages, 8 each of
  the town at night and the snow) the number is 14 on every polygon
  of the courses and the cars from the ROM, lit or not; 16 on the
  models the game writes itself (its dust among them); 3 on the sky of the desert and of the
  town at night, and on the cars' headlamps and the round glow in
  front of each (models `0x61AFEB`, `0x61DF15`, `0x61DF61`); and 11 on
  the sky of the mountain and of the snow. The mountain's sky (model
  `0x61E05C`) has the far ranges painted on it, up to 4,100 away
  in a haze that is whole from 500: taking all of it, the ranges are
  never seen, a picture drawn for nothing. With eleven sixteenths
  they are pale behind the nearer rock, which is hazed less, and with
  none (the guess before this) they were brighter than the rock in
  front of them. In the snow the sky is eleven sixteenths grey over
  a fall of snow, where with none it was blue, and the headlamps'
  glow shows through a haze that has all but taken the car.
  Every polygon of `harley`, `daytona2` and `scudj` in the frames
  looked at has 16. `fvipers2` has 1 on a fifth of its polygons
  (`0x0481_0C00`), in views with no haze at all; `vs2` has 3 on one
  model and `lostwsga` 0 on one it writes itself (word 6
  `0x0034_0000`), and ten frames of each are as they were.
  *Unconfirmed:* how the number goes into the sum. The model takes
  the share of what is over the amount at no depth, so that a sky
  goes dark with the rest when the game fades a scene out (it does
  that with the haze: black, and the amount at no depth up from 0 to
  `0xFA` over thirty frames, with word 7 and the second byte of word 36
  down to nothing in step). As a share of the whole haze, or as the
  most a polygon can have, the skies' pictures are the same and a
  sky would stay light through a fade; as a slower growth with depth,
  the mountain's ranges would still be lost. No fade seen had a sky
  in it to say.
- **A polygon the light does not count on is hazed like any other.**
  The model had such polygons (bit 16 of word 6, or bit 5 of word 1)
  take no haze for being far off, a guess from two skies. It is not
  so: in `srally2`'s snow 29,662 of the 47,179 polygons with 14 in
  eight frames are such, the trees, the spectators and the banks,
  often in one model with polygons the light does count on (model
  `0x2A4517` has 76 and 70), and without the haze they stood dark and
  sharp on ground that was grey with it. `harley`'s sky is such a
  polygon with 16 and takes the haze: it is one shallow dome 600,000 across, some
  13,000 above the eye at its top, so the haze is whole on it near
  the skyline and a fifth of it overhead: the haze's yellow low down
  and blue above. *Unconfirmed (by the look only):* that
  the board shows it so; a sky that takes none, as before, was blue
  to the skyline. `harley`'s map is a view of flat polygons 10,017
  away with the ride's haze, and so a sixth yellow.
- **How much light** there is in a view: the second byte of word 36 is
  what there is all round, of 255, and word 7, a float, how much the
  light adds on what faces it. A polygon the light counts on shows
  `word 36's byte / 255 + word 7 * the cosine of its angle to the
  light` of its colour, and no more than the whole.
  *By the data:* the two go down to nothing in step as `srally2` fades
  a scene out; `srally2`'s byte is `0x7F` on a stage by day and `0x4C`
  in the town at night; its cars' views have `0xB2` with 0.6 to 0.9 in
  word 7 where the road's has `0x7F` with 1; `lostwsga` has `0x5A`
  under its trees, `vf3a` `0x8C` on a beach and `0xFF` behind it,
  `scudj` `0x99` on its courses, `harley` `0xB3`, `daytona2` `0x80` on
  its screen's views and `0xEC` on the course's, and `vs2` views with
  `0xFF` and 0. The model had a half of each, its own invention, in
  every view of every game.
  *Unconfirmed:* how the two are put together. A sum held to the whole
  is how Sega's board before this one does it, with what is all round
  in the same bits 8 to 15 of its lighting word
  (`docs/hw/geometrizer.md`). Not held, it burns `harley`'s pavement
  and `vf3a`'s sand white (drawn 2026-12-13); with the light adding
  only to what is left of the whole, nothing looks wrong either, but a
  view of `0xB2` and 0.6 could never be fully lit. Places where a
  polygon the light counts on meets one it does not, in one texture,
  would tell, but the frames looked at have next to none.
  The view of the town at night also has `0xFF` in the low byte of word
  36 and `0x3800` in word 32, where the others have nothing (unknown;
  headlamps, at a guess).
- Words 4 to 6 are the way to the light as (ahead, right, down), which
  the game works out from a light vector of its own and the camera;
  word 7, a float from the stage's light table, is above. In words 0 and 27, bits 3-4 are a mode the game changes
  views for (the stage and the fighters are in different ones) and bits
  8-9 are set only in a frame's first two views; what the device does
  with either is unknown. Matrix 0, the swap of axes, takes the eye's
  (x, y, z) to (ahead, right, down), the frame the light and the edges
  are in. It is not the same in every game: `vf3a`'s and `scudj`'s
  rows are (-z, x, -y) and `srally2`'s (z, x, -y), whose camera matrix
  puts what it looks at at +z (its car, 35 ahead, in a shot from
  behind it). The model takes the eye's axes from it (`scene::eye`);
  drawn the first games' way, `srally2`'s camera looked backwards.
- **Nodes**: records of 8 words on `vf3a`'s board. Word 5 links down,
  word 6 to the next node beside this one (`0x0100_0000`: none). The low
  bits of word 1 number a matrix (with `0x2000_0000` set when they do).
  Word 0 holds flags, two of them read:
  - **Bit 4: the node's offset counts.** In `vf3a`, `scud` and `scudj`
    every node without it has zeros in its three words of offset (336,
    99 and 159 nodes in a dump of each). `srally2` leaves an old offset
    in 148 such nodes, its cars' among them, which a matrix places:
    applied, it put the cars out of sight and left their shadows.
  - **A node with bit 4 is placed by its offset alone**, whatever
    matrix its word 1 numbers; one without it by its matrix (flags
    `0x06` in the first board's games, `0x02` in `srally2`). `vf3a`'s
    code that makes a node of flags `0x16` (`0x0002_0668`) writes the
    offset and, as the matrix's number, the count of matrices so far,
    and neither writes a matrix nor counts one: the number is the one
    the next node with a matrix will get, or nobody's. In its desert the
    28 nodes of the ground (a model 45,000 across, laid out 40,960
    apart) all number matrix 262, which the game does not write in any
    of the frames traced, and the slot holds whatever a longer scene
    left there: placed by it, the ground was 23,000 up for most of a
    round (no ground at all), on its side or over the fighters' heads
    at other times. By the offset alone it is under their feet, with
    their footprints (nodes of the same kind, each a few polygons at
    an offset) where they trod, and the sand a kick throws up is at
    the foot in the attract mode. `harley` has 75 such nodes with one
    number (`0x17B`): by the offset alone a row of arrows stands over
    its first junction and palms outside the showroom's window, which
    were nowhere before (that they are right is by the look).
    `srally2`'s such nodes hold a car's number (`0x3FF`), which
    applied put the starter and the cones somewhere else. What bit 2
    says (set in `0x06` and `0x16`, clear in `srally2`'s `0x02` and
    in `0x12`) is unknown: the model took it for "the matrix counts
    too" until the desert showed otherwise.
  - **Bit 3: the link down is to four links.** The link's address is
    of four words in the scene memory, each an address of what the
    link's top byte says: models (`srally2`'s ground, 1,081 nodes, each
    with one model four times; one node in `scudj`'s race with a model
    and then another three times) or nodes (one in `scud`'s attract
    mode, a node and then another three times). The last of the four
    has `0x0100_0000` set, and so has the first of some. Taken to be
    one thing at four levels of detail; the model draws the first.
    What picks a level is unknown (the node's radius against how far it
    is would fit). Before this was read, the model drew whatever model
    memory had at the table's own address, which was `srally2`'s blocks
    of colour.
- **A node's last word** (7, or 9 of `scudj`'s ten) is how far its
  models reach from its origin, twice over in its two halves: a number
  of 16 bits, six of signed exponent over ten of mantissa, `(1 +
  m/1024) * 2^e`. In `vf3a` 624 of the 985 nodes of a stage that link
  straight to a model have exactly 1.05 times the model's furthest
  corner, and nearly all the rest 1.0 to 1.8 times; in `scudj` 1,156
  have exactly 1.05 times. `0x7FFF`, the most there is, is on the top
  nodes. `vf3a`'s indoor stage has nine nodes with `0xA29D`, which is
  1e-7: each sits at the stage's origin (its offset undoes those above
  it) and links to a model another node shows properly, one of them a
  wall 8,192 high and another the whole floor, and drawn they put a
  black slab in the middle of the ring. The model does not go into a
  node that reaches less than 1e-4 (`scene::RADIUS_OF_NOTHING`), and
  the slabs are gone with nothing else changed. What the board does is
  a guess: a view's word 23 points at a table of pairs of floats
  (0.005, 0.0025, 0.0015 and 1e-6, each with 9,999.97 or 100,000),
  which would fit four levels of detail by how big a node looks and
  nothing below the last; whether it also drops nodes outside the
  view's edges is unknown.
- On `scudj`'s board a node has 10 words: the same, with two more
  after the first (the matrix in word 3, the offset in 4 to 6, the links
  in 7 and 8), and its views are 58 words apart, not 56. Read that way
  its scene, 3,600 frames in, is 8 views, 2,848 nodes and 1,845 models
  of 14,140 polygons, every model link landing on a polygon with a unit
  normal (1,833 of them in its own model ROM, which confirms the ROM's
  layout on a second set). Its corners count in finer units too: 19
  bits below the point, not 15 (its cars' parts are 2 to 7 across at
  `vf3a`'s unit and the offsets between them 0.02 to 0.18; at 19 bits
  they meet, and the picture is of a car on a track). The model takes
  both from a board's chips being newer than `vf3a`'s
  (`scene::Layout::of`); what on the board really decides either, a
  chip or a setting the game sends, is unconfirmed. The versions come
  from the IDs a program compares the chips with (`scan::versions_in`).
  `fvipers2` keeps that code packed, so none is found: a later board's
  program that names none is given `daytona2`'s versions, which are
  the ones `fvipers2`'s check wants once unpacked (`0x0003_4A40` in
  RAM: Mars 4, Venus 3, Earth 4 or 5, Mercury 3, Jupiter 4 or 5). With
  `vf3a`'s it sent a full scene that the model read as nothing.
- **A node's word 2 moves its textures** (the later layout's, ten
  words): with bit 15 set, every polygon under the node takes its
  texture that much further on the sheets: across by bits 7 to 12,
  down by bits 0 to 4, both in units of 32 points, and on the other
  sheet if bit 6 or bit 14 is set (`scene::texture_moved`, `Texture::moved`). The
  nearest such node above a model says; one without bit 15 moves
  nothing. *Confirmed (by the pictures of three games):*
  - `spikeout`'s and `spikeofe`'s fighters. Every fighter's models
    have their textures' places inside the first 512 by 256 points of
    the second sheet; the game sends each fighter's pictures to a block
    of that size of its own (Spike's in the corner, the others' 512
    across or 256 down from it). The node over a fighter's parts has
    `0x8000` for Spike and `0x8008`, `0x8808`, `0x9008` for three
    thugs in a frame of the first stage: 0 and 0, 0 and 256, 512 and
    256, 1,024 and 256. Before, every fighter but Spike wore pieces of
    Spike's pictures (a tattooed arm on a thug's legs, a face on a
    knee, and the right half of one picture that is noise, the
    "sequins"); moved, each wears his own clothes, face and hair (the
    attract mode's blond fighter in black and red, the stage's bald man
    in jeans, the long-haired one in orange, the one in a bandana in
    leather). The nodes above those have `0x0008`, `0x0808` and
    `0x1008`, without bit 15: added to the others' moves, they would
    put the fighters in the wrong blocks.
  - `vs2`'s flags in the crowd: models of the second sheet's Japanese
    flag, under nodes with `0x8820`; the second team's flag (Colombia's)
    is the block 512 across. Read with bit 5 as a move to the other
    sheet they were noise.
  - `srally2`'s strip across the top of a car's windscreen, seen from
    behind the car (one node, `0xAE78`, four polygons at the first
    sheet's corner): moved to 896 across and 768 down on the second
    sheet it is a yellow CIBIE banner, where it was a smear of the
    stage's first picture.
  - `daytona2`'s choice of car (2026-12-15): **bit 14 takes the
    textures to the other sheet**, as bit 6 does
    (`scene::NODE_OTHER_SHEET`). The cars to choose from (models
    `0x0186F9`, `0x012A50`, `0x01C9FD`, in the memory the game writes;
    a fourth in `dayto2pe`) have their textures on the second sheet at
    512 to 1,024 across and 256 to 512 down, the place the race's car
    has its colours; the nodes over them have `0xF800`, `0xF808` and
    `0xF810` (bits 11 to 14 and the car's 0, 256 or 512 down). The
    colours of the cars to choose from are on the first sheet at 0 to
    512 across, one car every 256 down (512 to 1,024 across has the
    same cars in other colours). Moved 1,536 across on the second
    sheet, round to 320 there, the middle car wore the stripes, the
    numbers and the noise of that place (the "odd texturing on the
    cars" seen in play) and the cars beside it dark pieces of the
    cars' insides; on the first sheet the middle car is the race's car
    (red, `SCORPIO`, 41, as in the race that follows) and those beside
    it whole cars in their own colours. `scudj`'s `SELECT A CAR!!` has
    the same: its turning 911 (`0xE800`: 512 across and bit 14) was
    white, blue and pink and is yellow and gold with a red stripe, as
    the race's 911 is yellow and red. A move that goes off a sheet's
    right edge comes round on the same sheet, not the other: the
    attract mode's traffic cones (`0xAD7F`: 832 across, 992 down and
    bit 6, from 1,280 across) are orange and white so, and were white
    and pink, nothing like a cone, when a move off the edge was taken
    to the other sheet as well (a first reading, given up).
    *Confirmed (by the pictures of two games).* No other game was seen
    with bit 14 (the play-throughs of `vf3a`, `srally2`, `lemans24`
    and `harley`, and 8,000 million instructions from a coin of `vs2`, `spikeout`,
    `fvipers2` and `lostwsga`). *Unconfirmed:* a word with both bits
    (none seen; the model has it stay on its sheet).

  The other games: `fvipers2`'s Charlie in its attract mode (`0x8008`,
  256 down) changes from orange and white to purple, green and yellow,
  his pictures' other block (a second costume, at a guess); `daytona2`
  has `0x8002` and `0x8202` on its flags (64 down; 128 across and 64
  down); `scudj` `0x8001`, `0x8002`, `0x8100` and `0x8101` on four nodes
  of its attract mode; `lostwsga`, `dirtdvls` and `swtrilgy` only
  `0x8000`, which moves nothing. *Unconfirmed:* bit 5 (set in `vs2`'s
  and `srally2`'s), bit 13 (set in `srally2`'s and in `daytona2`'s
  cones and cars), whether the
  board adds the moves of nodes inside each other, and word 1 (0 in
  every node looked at).
- **A node's word 0, bits 10 to 23 and 31**, in `spikeout`'s nodes (the
  other games' have none there) are a number that goes up by one from
  node to node in the order they lie in the scene memory (`0x8001_C412`
  at word `0x4_0460`, `0x8001_CC12` at `0x4_0474`, two nodes on), with
  bit 31 set. Not a place on the sheets, as was guessed before word 2
  was read; what the board does with it is unknown.
- A node's link down leads to another node; or, with `0x0400_0000` set,
  to a **list** of links to nodes, the last marked `0x0200_0000` (an
  entry with `0x0100_0000` set has no node: the game writes
  `0x0304_0000` to empty a list); or, with `0x0100_0000` set, to a
  **model**.
  A link of all ones (`0x0FFF_FFFF`) is taken as nothing (**run**,
  unconfirmed as the board's rule): `srally2` has some ninety under the
  nodes of a stage's first 14 s. Read as lists they are each a quarter
  of a million empty entries from the memory's last word round into
  its first, and the pictures are the same, point for point, without
  them.
- **Matrices**: 12 floats each, in a table: an offset of three, then
  the three rows of a rotation. Matrix 0 is a fixed swap of axes,
  rewritten every frame. A node with a matrix number other than 0
  places what is under it by that matrix, and words 2 to 4 of a node are
  an offset as floats (the stage's nodes use them), each applied inside
  the placings of the nodes above.
- **A check on all that**: `m3-boot --points FILE` places every
  model's corners by the nodes above it and draws them as dots, side on
  along each axis, a row to a view; `m3-boot --picture FILE` draws the
  scene as its views see it, each polygon in its colour and its
  texture, the nearest in front (`crates/model3/src/draw.rs`: a stand-in
  to check the reading by, with a light of its own making and none of
  the hardware's rules). `vf3a` 1,080 frames in shows two fighters
  facing each other in their patterned clothes with the sea behind
  them, and 1,200 frames in a face close up; `scudj` 3,600 frames in
  shows a car in its livery on a track inside an arena, under a sky. So
  the matrices' layout (which the game's code at `0x0002_087C` bears
  out), the order they combine in, the corners' unit, what a view sees
  and the textures' places are right as far as a picture can say.
  The pictures are of the scene as it was when the game last wrote its
  trigger (the model keeps a copy then): the game sends the trigger
  once it has sent a frame's data, and between triggers the scene can
  be half rewritten. That the board draws what is there at the trigger
  is the model's reading, not a finding. `--frames DIR` draws the
  screen at every trigger of a run of them (`--frames-from`,
  `--frames-every`, `--frames-most`): `vf3a`'s logo, its fighters'
  close-ups, the fight and a throw come out as one sequence.
  `--view N` draws one view alone, and `--screen FILE` adds the 2D
  device's layers behind and in front (below): `vf3a`'s sky, the
  credits, `scudj`'s lettering.
- `vf3a`'s fight does not start on its floor: from frame 1,032 to
  about 1,150 the game has the fighters at height 0, as if in a ring of
  their own, with its camera 2,048 up and 10,240 back, while the stage's
  ground (its nodes' offsets, which come from the ROM and do not
  change) is some 10,200 up, so the picture is of two fighters over
  nothing with the sea's underside above them. By frame 1,170 the
  fighters' and the camera's matrices have the ground's height in them
  and they stand on the sand. The game sends its trigger in every one
  of those frames, and none of it would be seen: all that while the 2D
  device has a white `SEGA Presents` picture on a layer in front of
  the 3D picture, on every line, and wipes it away from frame 1,180.
- **Models** have addresses of their own. Below `0x80_0000` they are
  words of the memory at `0x9800_0000`; from `0x80_0000` up, words of
  the **model ROM**, the 32 MB in sockets 26 to 41, which the CPU
  cannot read. Its chips go in pairs, the low 16 bits of a word in the
  even socket and the high in the odd, and the eight pairs take the
  words in turn: word `n` is word `n / 8` of pair `n % 8`
  (`rom::model_words`). Confirmed on `vf3a` 1,800 frames in: of the 646
  models its scene links to, 473 are in the ROM and 173 in the memory,
  and every one starts on a polygon with a unit normal, and ends (below)
  at or before the start of the next model linked to, most of them
  exactly at it.
- A model is a run of **polygons**: seven words, then four for each
  new corner. `vf3a`'s 646 models have 13,225 polygons between them;
  the counts below are of those.

  | Word | What is in it |
  |---|---|
  | 0 | Bit 6: four corners, else three. Bits 0-3: the corners of the polygon before it that it uses again, bit `k` that polygon's corner `k`. Bits 10-21: a number that goes up by one from polygon to polygon (use unknown). Bits 26-29: how much the polygon shines, out of 15, and bits 30-31 unknown (below, "A shine"); with them in `scudj`, on the same polygons and no others, go bit 7 here and bit 5 of word 6. Bit 4: unknown (below, "Bits looked for a meaning": on every polygon of `lostwsga`, on all but the ground in `lemans24`). Bits 8 and 9: the polygon is not drawn. Only the polygons of `srally2`'s dust that the game is not using have them, both together (214 in one frame; none in frames of `vf3a` and `scudj`): their corners are rubbish, their colour 0 and bits 18-23 of word 6 are 32, and drawn they black out the sky |
  | 1 | Top 24 bits: the normal's x. Bit 2: the model's last polygon. Bit 6: the corners' texture words count whole points of the texture (clear: eighths). Bit 3: the corners have normals of their own (below). Bit 5: the light does not count on the polygon (below; in `scudj` all 4,637 polygons with it have bit 16 of word 6 too, `srally2`'s dust has it without), none of them with corner normals. Bit 0 always set. Bit 1: word 4's top 24 bits are a colour. Clear only on `vf3a`'s Shun, 545 polygons of his head with `0x001001` there and 74 of his hair with `0x002001` (619 of 909 polygons in his frame of the choice of fighter; none in frames of a fight between two others, nor of `vs2`): read as a colour they are all but black. The model gives white, the texture as it is, and he has his face; what the number picks (a colour the game can change, at a guess: he reddens as he drinks) is unknown. Seen since on two more things: `daytona2`'s driver through the car's window (366 textured polygons, `0x033032`, `0x034033`, `0x035034`: as two numbers of 12 bits, one more and one less) and `fvipers2`'s shadows (in a fight 641 pieces under the two fighters, each fighter's in the fighter's own view, all `0x011010` with no texture and word 6 `0x0081_8000`; `docs/games/fvipers2.md`). With no texture white made the shadows white shapes; the model gives black there, a guess that fits that one game. Where the games keep the colours such a number picks is below ("A colour number's table": words the games write at the start of the model memory; not drawn yet). Bit 4: both sides of the polygon are drawn (below, "Which side is drawn"); bit 7 unknown, but only on polygons whose see-through bit counts (below, "Bits looked for a meaning") |
  | 2 | Top 24 bits: the normal's y. Bit 1: the texture's every other repeat across is turned round; bit 0: the same down it (the odd repeats, counting from 0). By pictures: `scudj`'s steering wheel has half a wheel for a texture and is one whole wheel only with bit 0 read so, and an arched pier's texture follows the hole in its mesh only with bit 1 so. Bit 4: unknown, on road surfaces; bits 3 and 5 on `daytona2`'s rock walls (below, "Bits looked for a meaning") |
  | 3 | Top 24 bits: the normal's z. Bits 3-5 and 0-2: the texture's width and height, `32 << n`. Bits 6-7: unknown. On nearly every textured polygon of most games, both together; in `srally2` only on the few whose texture repeats, bit 7 across and bit 6 down; they do not say whether a texture repeats (below, "Bits looked for a meaning") |
  | 4 | Top 24 bits: a colour, red first (probable: it gives the fighters skin-coloured legs). Low byte: part of the texture's place; bit 5 is set on every textured polygon and no other (below, "Bits looked for a meaning") |
  | 5 | Low byte: part of the texture's place; bits 5 and 6 are set on every textured polygon and no other. Top 24 bits: a length in the corners' units that goes with how big one point of the texture is on the polygon, about an eighth of it ("Which size is drawn", below: the board's measure for which size of the texture to use, at a guess; not read) |
  | 6 | `0x0480_8400` on textured polygons, `0x0080_8000` on plain coloured ones. Bits 26 and 10, both: it has a texture (below, "A texture takes both bits"). Bits 7-9: what the texture's points are (below). Bit 31: the see-through bit counts (all 100 such polygons are over pictures with the bit set in a pattern). Bits 18-23: how solid the polygon is, out of 32 (below). Bit 5: see word 0. Bit 16: the light does not count on the polygon (below). Bits 11-15: how much of what depth adds to its view's haze the polygon takes, of 16 ("How much of that a polygon takes", above; 16 on nearly all, hence the `0x8000`). Bits 0-2: with four bits of grey or four bits each, which of the point's four pictures is how solid it is (below). Bit 17: unknown, but for one guess (below, the same place). Bits 27-30, all four: the colour counts sixteenths (below, "A colour in sixteenths"). The rest unknown |

  A polygon's corners, in order round its outline, are the ones it
  shares in rising bit order and then its new ones as stored: of 7,392
  four-cornered polygons 7,372 make a convex outline in that order and
  in no other. A corner is three signed coordinates and a texture word
  (u in the top 16 bits, v in the low). A coordinate is the top 24 bits
  of its word; the low bytes of the three are a normal for the corner,
  signed and 127 long (of 61,718 corners of polygons with bit 3 of word
  1, all but two are 120 to 130 long, and nine in ten lie close to the
  polygon's own normal; without the bit the bytes are 63, 0, 0). The
  polygon's normal is a unit at
  `0x40_0000` in the model ROM and twice that in the models the game
  rewrites; it points out of the model, and which way round the corners
  go does not say which side is the front.
- **A colour in sixteenths.** With bits 27 to 30 of word 6 all set
  (`scene::COLOUR_SIXTEENTHS`) a polygon's colour (word 4) counts
  sixteenths: 16 is the whole of a part, and more is held to the whole.
  *By the data (and the pictures of one game):* in a frame of
  `dirtdvls`'s race 7,432 polygons have the four bits (word 6
  `0x7F80_8460` and `0xFF80_8460`, the course's textured ground,
  stands and banners, and its sky), and no part of any of their
  colours is over 16 (`0x101010` on 6,400 of them, `0x101000`,
  `0x100000`, `0x0E0F10`, `0x080808`), where the 4,706 polygons
  without them run to 255. `eca` (545 polygons, words 6 `0x79..` to
  `0x7F..`, `0xF9..` to `0xFE..`) and `harley` (2) are the same, no
  part over 21. Read as they were, the race was all but black under a
  black sky (`0x101010` is 16 of 255), where its attract mode, whose
  ground has `0x816016` and no such bits, was sunlit; read so, the
  race is a sunlit stadium of dirt, and the buggy in the attract mode
  has its yellow body and its spare wheel. Nine of `harley`'s polygons
  have 2 in the four bits and colours to 236: they are read as before.
  `eca` also has 113 polygons with bits 24 or 25 and none of 27 to 30
  whose colours are no more than 16 to 19: not read, not looked at.
  *Unconfirmed:* what the bits say one by one (a scale of the colour,
  at a guess), and whether more than 16 is held to the whole.
- **A colour number's table** (word 1's bit 1 clear: word 4 holds two
  numbers of 12 bits, the high one most often the low one plus one).
  *By the data and the games' code:* the games write colours, one to a
  word as `0x00RRGGBB` (red in bits 16-23, by `spikeout`'s ramps from
  white to red and its red, green, blue), into the first 2,048 words of
  the model memory (`0x9800_0000`), which no model uses: the games'
  own models start at word `0x800` (`spikeout`, `fvipers2`,
  `daytona2`). What is there:
  - `fvipers2` copies 32 words from RAM (`0x003C_2D04`) to
    `0x9800_1000`, word `0x400`, in a routine of its frame (the code at
    `0x0002_2570`): `0xFF99FF`, `0x66FFFF`, `0x7F00CC`, `0x00FF00`, then
    nothing to word `0x410`, which is `0x051A26` (a blue all but black),
    and nothing after. Its shadows' numbers are `0x011` and `0x010`:
    word `0x400` plus the low one is that dark blue, plus the high one
    black.
  - `vf3a`, in a fight 1,800 frames in, has words `0x401` and `0x402`
    and nothing else there: both `0xFFE8E8`, a pale skin. Shun's face
    has the numbers 1 and 1 and his hair 2 and 1: word `0x400` plus
    either is that skin (which would fit his reddening as he drinks, if
    the game changes it; not looked for).
  - `daytona2`, in a race 3,000 frames in: word `0x401` `0xFF081F`,
    words `0x432` to `0x43E` thirteen colours (`0x404040`, `0x009999`,
    `0x009999`, `0x4D801A`, `0xCCCC00`, `0x003333`, `0xFF8080`, ...),
    and `0x5F4` and `0x5FE`. Its driver's numbers run `0x032` to
    `0x035`: word `0x400` plus them is grey, teal, teal and green.
  - `spikeout` does not fit. At start-up it loads the whole model memory
    from its data ROM (`0xFFA1_0000` on, the code at `0x0005_0D50`),
    whose first 2,048 words are the filler `0xDEAD_DEAD`; fills words
    `0x200` to `0x2D1` with `0xFFFF_FFFF` (`0x0005_0E2C`); then copies
    blocks of ten colours from a list of pointers in RAM (`0x000A_E1B4`)
    to words `0x200` (23 blocks: ten whites, ten reds, ten greens, ten
    blues, then mostly white with a few colours), `0x100` (4: ramps
    white to red, green to yellow to red, dark reds), `0x180` (8:
    greens, greys, oranges) and `0x384` (5: a grey ramp and others;
    `0x0006_19E0`). One more routine (`0x0006_2D04`) writes words 0 and
    `0x400` alike, `0xFFFF_FFFF` or `0x00FF_FF00` (a flash, at a
    guess). Its models' numbers (a walk of the model ROM's polygons:
    low numbers 0 to `0x011` on textured ones, `0x028`, `0x040` and
    `0x06F` to `0x07F` on plain ones) all land on filler at word `0x400`
    plus the number, and all on written words at `0x200` plus it. The
    stage map (`0x06F`, `0x070`) is word `0x26F`, `0x003F2B`, a dark
    green, or `0x270`, white.
  - Others, 1,800 frames from start-up each (attract modes): `oceanhun`
    fills words `0x400` to `0x7FE` with white but for two blues
    (`0x28457B` at `0x40E` and `0x40F`), and its numbers (`0x086` to
    `0x08A`, `0x00F`, `0x562`, the two halves alike, all on textured
    polygons) are white there; `scudj` has words `0x401` to `0x409`
    (`0xB9B9B9`, `0xFF00FF`, ...) and 12 polygons numbered 1 and 1;
    `srally2`, `harley`, `lostwsga`, `vs2`, `dirtdvls` and `swtrilgy`
    write nothing there (and `srally2`'s 122 such polygons, numbered
    0, are its dust that the game is not using).
  - `spikeofe` has `spikeout`'s colours but not at its places: its code
    (`0x0006_77F8` on) copies 42 blocks of ten from word `0x1F4` (byte
    `0x7D0`) on, 4 from `0x100`, 2 from `0x140`, 9 from `0x172` and 5
    from `0x3B6`, after the same fill of `0x200` to `0x2D1` with ones.
    Its first 23 blocks from `0x1F4` are `spikeout`'s 23 from `0x200`,
    twelve words earlier. Its map (view 0, near the `S` and `G` marks,
    3,420 frames into a game from the same keys as `spikeout`'s) has
    the same numbers, `0x06F` to `0x072`. Word `0x1F4` plus `0x06F` is
    the same dark green `0x003F2B`, and plus `0x00A` the same red that
    `spikeout`'s word `0x200` plus them gives. Word `0x200` plus `0x06F`
    is white in `spikeofe`, and plus `0x00A` green.
  So a game puts its table at word `0x400` (five games), at `0x200`
  (`spikeout`) or at `0x1F4` (`spikeofe`), by where the numbers fit.
  The two SpikeOut sets would need two different starts, so a fixed
  second place (`0x200`) does not fit both, and nothing sent to the
  board says where either starts. *Looked at (2026-12-14), and none of
  them says it:*
  - The polygons: the map's and `fvipers2`'s shadows' word 6 are both
    `0x0081_8000`, words 5 both `0x0F00` or `0x0700`, their words 1
    differ only in the normal and bit 4, and the low bytes of words 2
    to 4 do not split the sets.
  - The nodes over the map: `spikeout`'s and `spikeofe`'s have the
    same words 0 to 2 (word 2 is 8 on the two top nodes and 0 on the
    one over the model). The numbers in bits 10 to 23 of word 0 are
    in `fvipers2`'s nodes too (`0x8000_9C12`).
  - The views' records: view 0 of both SpikeOut sets and `fvipers2`'s
    fighters' views have no word holding `0x200`, `0x1F4`, `0x400` or
    four times those. A search of both SpikeOut sets' scene memories
    for words holding `0x200` and `0x1F4` (or `0x800` and `0x7D0`, or
    a 12-bit field of those) at the same place found nothing.
  - The three words at `0x9C00_0000`: `0x7FFC`, 4, `0x18000` in both
    SpikeOut sets; `0x7FFC`, 4, `0x20000` in `fvipers2`, `vf3a`,
    `oceanhun` and `harley`; `0x5FFC`, 4, `0x18000` in `scud`, `vs2`
    and `lostwsga`; `0x9000`, 0, `0x20000` in `srally2` and
    `swtrilgy`; `0xBFFC`, 4, `0x30000` in `dirtdvls`.
  - The 3D hardware's configuration registers: the same two writes in
    each set. Copies to the 3D hardware outside its scene memories and
    pictures, 540 frames of each: only the trigger, the three words
    and the colours.
  - The scan chain (`--scans`): both SpikeOut sets load the same
    values. The later board's sets load Jupiter's 32-bit register with
    `0x10_0000` (the SpikeOut sets, `srally2`, `swtrilgy`, `dirtdvls`)
    or `0x100` (`fvipers2`, `daytona2`, `oceanhun`, `vs2`, `harley`),
    but only around the load of its 256-value table, after which it is
    `0x400_0008` in both kinds; and `vf3a` and `scud` load the first
    kind (one bit up, as their library does), yet keep their tables at
    `0x400`. Mercury's `0x80` is in `oceanhun` as well as the SpikeOut
    sets.
  *Looked at again (2026-12-14, a second pass), and none of it says it
  either:*
  - Everything the two SpikeOut sets send the 3D side, from start-up
    to their maps (3,100 and 3,420 frames, the same keys): the copy
    device's registers (`0xC200_0000` to `0xC200_0014`: its source,
    place, length and command words, `--trace`) carry the same
    commands in both, the copies' places and lengths aside, and the CPU
    reaches `0x8000_0000` to `0x9FFF_FFFF` only through that device.
    The colours are copied once, at start-up (`spikeout`'s frames 172
    to 174, `spikeofe`'s 158 to 160), after the data ROM's filler
    (`0x2000` words from word 0) and the fill of `0x200` to `0x2D1`
    with ones, and never again; neither writes anything from word
    `0x400` to `0x7FF`. Their addresses are numbers in the code (`li
    r29, 0x800` at `0x0006_19F0` in `spikeout`, `li r29, 0x7D0` at
    `0x0006_7808` in `spikeofe`), not worked out from anything.
  - The two layouts are not one table moved: `spikeofe`'s block from
    `0x200` is twelve words earlier, but its greens from `0x180` are at
    `0x172` (14 earlier), its grey ramp from `0x384` at `0x3B6` (50
    later), and it has more (two blocks from `0x140`, a ninth of greens,
    and 19 blocks after the 23 it shares, from `0x2DA`). Its polygons' numbers are `spikeout`'s all the
    same: the map's (`0x06F`, and in `spikeofe` also `0x070` and
    `0x071` on two more of its models, which are 20 of 32 solid where
    `spikeout`'s is solid), the arc at the top of the screen
    (`0x064`, `0x065`, textured: white at either set's place), and the
    four black domes by the lever in `BASIC OPERATION` (models
    `0x5FFD80`, `0x6000AD` and `0x60010E` to `0x60043B`, `0x029` and
    `0x02A`, no texture, in both sets):
    at each set's own place `0x029` is `0xAE0018`, a crimson, and the
    next word `0xA0ECFF`, a pale blue, in a run of colours in pairs
    (`0xAE0018`, `0xA0ECFF`, `0x79D4E9`, `0xE9D479`) that reads as the
    panel's buttons, lit and unlit.
  - `spikeout`'s code knows of a word `0x400`: the routine at
    `0x0006_2D04` writes one word at `0x9800_0000` and one at
    `0x9800_1000` (words 0 and `0x400`), both `0xFFFF_FFFF` or both
    `0x00FF_FF00` by a flag (not seen run in these frames).
  - `vf3a` writes its two words from the CPU (the first board's way),
    once, at `0x0005_5ADC`: the constant `0xE8E8_FF00` as the CPU has
    it (`0x00FF_E8E8` in the memory) to `0x9800_0000` plus the number
    `0x401` times four, then the same for `0x402`; two writes in 1,860
    frames. So `vf3a` names the place by the number plus `0x400`
    itself, and Shun's colour is a constant, not one that follows his
    drinking (this routine; a fight with Shun drinking was not run).
  So the two SpikeOut sets give the board the same numbers and
  commands and differ only in where their colours lie: with any one
  place the board reads from, one of the two shows its map, domes and
  textured fighters' parts in colours its own table does not put
  there. *Unconfirmed:* which, and whether the place is fixed.
  Which number is used: by the data, the low one. `fvipers2` writes
  its 32 words whole each frame, and word `0x400` plus the low number
  (`0x010`) is the one colour on its own there (`0x051A26`), where plus
  the high one is black among the empty words; `spikeout`'s low number
  `0x06F` is the one dark green in a block of whites, in both SpikeOut
  sets. Drawn by hand with the
  colours so read (an experiment, not kept): `spikeout`'s map is a dark
  green shape where it was black, and `fvipers2`'s shadows a blue so
  dark they look as they did. *Unconfirmed:* where the board takes the
  table from (a fixed `0x400` and something not yet seen that moves it
  for the SpikeOut sets, or the SpikeOut sets' maps not drawn in these
  colours at all: word `0x400` plus their numbers is the data ROM's
  filler, `0xDEAD_DEAD`, in both), that the low number is the one used
  and what the high one is for, and how a colour so picked goes with a
  texture (the model gives textured ones white, the texture as it is;
  `spikeout`'s 46 textured polygons numbered `0x00A` and `0x00B` in
  view 10 of frame 3,102, models `0x4B8C78` to `0x4B8FE2`, would be
  red). With no rule that fits both SpikeOut sets, the model still
  draws such polygons as before (`scene::Polygon::colour`).
  *A third pass (2026-12-29), and still not settled* (details in
  `docs/games/spikeout.md`, "What still looks wrong"):
  - No start fits both sets. Of every start from word 0 to `0x7FF`,
    the only ones where both sets have the same words, none of them
    filler, at every number either set's maps use are four where every
    word is white.
  - The 256-word table sent as a picture (bit 31, "Textures") is the
    same in both SpikeOut sets, in `fvipers2` and in `vf3a`.
  - The routine that writes words 0 and `0x400` belongs to a debug page
    of `spikeout`'s (a number from 0 to 100 raised and lowered by the
    switches, white or yellow by a switch). The play-through never
    reaches it.
  So if a board shows both sets' maps alike, it does not take their
  colours from where either set puts them. *Unconfirmed:* whether one
  set's map is wrong on a board, or the polygons take no colour from
  the game's table.
- **How solid** a polygon is: bits 18-23 of word 6, 32 for wholly,
  which nine in ten are. Less than 32 is on the flat black shapes under
  fighters and cars (16), `vf3a`'s sea (16, and 12 far out), cars'
  glass (13, 16, 23), a white box that is in every one of `scudj`'s
  views (0), and the copies of a leg that trail a kick in `vf3a`: four
  of them placed along the kick, alike but for this number, 16, 13, 10
  and 7. Drawn so, the pictures come out right (soft shadows, shallows
  showing through the sea, no white box). No code that changes the
  number was found (the trail's copies come whole from the data ROM),
  and how the board mixes such a polygon with what is behind it is
  unknown. One thing the scenes say of it: `vf3a`'s shadows are flat
  pieces lying over each other (at one point under two fighters, 1,400
  frames in, four of them from two models, two of those at the very
  same depth), all black and all 16. Each mixed over the last, the
  shadow is all but black where they meet and patchy elsewhere, which
  no shadow is drawn to be. So in the model a see-through polygon with
  no texture does not go over a point that another of its view, as
  see-through, has gone over last (`draw::Item::once`), and the shadow
  is one even grey. Unconfirmed: it is a rule that fits, not one read
  from the board; textured polygons (the sea, `srally2`'s dust) are
  mixed each over the last as before.
- **The order polygons that are not solid are mixed in** is the
  model's own: the solid ones of a layer first, then the rest, a model
  at a time as the scene gives them, each mixed over what is there and
  leaving no depth (but where its point is wholly solid). So a further
  one drawn after a nearer one goes over it. `fvipers2`'s falls (its
  attract mode, `MAHLER`) have the foam at their head in one view and
  the river under it in the next, both in layer 1 and both pictures of
  four bits each with how solid (word 6 `0x0481_8781`); the foam, 27.2
  away, is 0.8 nearer than the river. The river, drawn second, covered
  the foam wherever the foam's points were less than wholly solid, and
  the foam was a patch with square edges, the outline of its picture's
  points of 15. So the models whose polygons are not solid by their
  texture's points alone (their own level 32) change places among
  themselves, the one that reaches furthest off first
  (`draw::furthest_first`), and the foam has soft edges. Polygons not
  solid by their own level (shadows, glass) stay where the scene has
  them: put in order too, `srally2`'s car lost its shadow under its
  dust. Unconfirmed: a rule that fits that picture, not one read from
  the board; in what order the board mixes them, and whether it keeps
  a depth for them, is unknown. Frames of `srally2`, `harley` and
  `daytona2` 2,600 to 3,200 in are as they were, but for a glint on
  `srally2`'s windscreen in one and a strip of a few points in three
  of `harley`'s.
- **Of two polygons as far off as each other, the one drawn later
  shows.** *By the data of one game:* over `SHOOT` in a match `vs2`
  (and `vs215`) draws a gauge of how hard the kick will be, two models
  in one view of layer 1, each one square squarely before the eye and
  both 8,175.464 away: first the game's black square (model
  `0x892F80`, the one its replay's bar and its radar's dots are made
  of) placed 64 by 16 points at (342, 309), then a square of colour
  `0x00FFFF` (model `0x8C8927`) placed 36 by 12 at (344, 311), a bar
  two points in from the box's edges whose length is not always the
  same (36 points there, 27 and 18 in two of `vs215`'s kicks). Where
  the game wants one such thing over another and means the depth to
  say so it gives them depths apart (its radar's lines are 8,176.5
  away, its dots' black squares 8,176.3 and their colours 8,175.9);
  here it gives none, so the order must say it, and a bar hidden
  behind its own box is no gauge. The model kept what was drawn first
  where the depths were the same, and, mixing a depth from a
  triangle's three corners, got one a bit more or less from point to
  point: the gauge was a black box with a few specks of the bar. Now a
  triangle whose corners are all as far off is that far off at every
  point (`draw::level`), and a polygon as far off as what is there
  goes over it (the GPU's depth test is "not further", the same).
  *Unconfirmed:* that the board decides it by the order, and not by
  something else the two polygons differ in (the black one has bit 16
  of word 6 and bit 5 of word 1, the bar neither). Ten frames each of
  eight other runs differ in a few points to a few hundred, where
  what is drawn first and second lie in one plane (`srally2`'s tail
  lamp on its car's body is speckled another way) and at single
  points of pictures on polygons that face the eye squarely.
- **A shine**: bits 26-29 of word 0, as the model reads them. The six
  bits 26-31 are 0 on nine polygons in ten. In a frame of a `scudj`
  race only cars have them: `0x3F` on the player's car (1,378
  polygons), `0x33` on others (844) and `0x26` on a few (69). In a
  frame of `srally2` (25,787 polygons) the car's body has `0x11`
  (1,566), its wheels `0x19` (and `0x03` on 18 grey polygons of
  each), the bars in front of the bumper and the intake pipe `0x3F`,
  and every piece of the road `0x20` (2,699); the car's glass, which
  the game writes, has 0. A dirt road that shines more than a wheel
  is not what the number can mean whole, and drawn so the road is
  washed white wherever the light is overhead; with the low four bits
  alone the order is bars and pipe, wheels, a dusty body, and the
  road nothing. So the model takes bits
  26-29 as the shine and leaves 30 and 31 unread (a guess: something
  of the highlight's kind or size). Bit 7 of word 0 goes with the
  number in `scudj` but is on three in four of `srally2`'s polygons
  whose number is 0, and bit 5 of word 6, which goes with it in
  `scudj`, is on `srally2`'s dust and cut-outs: neither is read.
  What the board does with the number is unknown. The pictures add a
  white highlight of their own making (`draw::glint`,
  `draw::SHINE_POWER`): at each corner the cosine between the normal
  and the way half between the view's light and the eye, carried
  across the polygon, raised to the 16th power at each point and
  added to the colour as white, the number's share of it. Polygons
  the light does not count on get none. Unconfirmed, all of it but
  the counts.
- **Not lit**: bit 16 of word 6, and bit 5 of word 1. `srally2`'s sky
  is a ring of 64 flat panels far off, each with its own normal on all
  four corners, and has bit 16: lit, every panel is its own shade of
  blue, and at their colour as it is they make one sky. A quarter of a
  `vf3a` fight's polygons have the bit (2,945 of 12,689), a third of
  them in greys (`0x7F7F7F`, `0x4C4C4C`, `0xBFBFBF`, `0x262626`) where
  nine in ten of the rest are white, and a third of `scudj`'s race
  (4,660 of 14,204 in one frame, the course's own: tunnel, windows,
  sea), nearly nine in ten of them `0xAAAAAA` where the polygons
  without it are white: a brightness of their own in place of the
  light's. All but 23 of `scudj`'s have bit 5 of word 1 as well, and
  none of `vf3a`'s or `srally2`'s course has. `srally2`'s dust has bit
  5 alone, and every polygon of the dust has the same made-up normal
  (`0x3F8000`, 0, 0): drawn at its colour it is the colour of the road
  it rises from, not half as dark. What bit 5 says that bit 16 does
  not is unknown. Unconfirmed beyond those pictures.
- **Which side is drawn**: a polygon whose normal is away from the
  eye is not drawn, unless it has bit 4 of word 1, which is "both
  sides". That is why every polygon has a normal, the unlit ones too.
  The evidence is the games' models and pictures (`--shown`,
  `--polygons`), not the board:
  - `srally2`'s models double their one-sided polygons. In the scene
    of one attract frame 3,655 polygons without bit 4 have a twin in
    the same model on the same corners with the opposite normal; of the
    1,927 with bit 4, 8 have. The trees are such cards, a twin showing
    the left half of the tree's picture and the other the right: drawn
    from both sides every tree has two trunks, one over the other, and
    with the rule each is one tree.
  - `scudj`'s sea is two models of flat polygons with their normals
    straight up and no bit 4 (`0xA75609`, `0xA7664F`). Where the road
    runs down between walls after the bridge they are above the eye,
    and drawn from below they cover the sky, the towers and the palms
    (57,636 points of one frame). With the rule the picture is a
    harbour town under a blue sky.
  - What has to show from behind has the bit: `srally2`'s dust, whose
    normal is made up, and its turning sign. In a frame of a `vf3a`
    fight 88 of the 2,083 polygons that show face away, and 79 of them
    have it, where 127 of the 1,995 that face the eye have.
  - Little else changes: sixteen frames each of `vf3a`'s, `vf3tb`'s
    and `scudj`'s attract modes by 1,631 points at most (a frond or two
    of `vf3a`'s palms, the inside of a car through its glass).

  Which way round the corners go on the screen says nothing: of that
  fight's polygons that face the eye 1,482 go clockwise and 513 the
  other way, and no bit of the seven words goes with it more than three
  times in four. A normal that is side-on to the eye, or nothing, is
  drawn. Unconfirmed: that the board tests the normal against the line
  from the eye to the polygon's first corner as the model does, and how
  it lights a both-sided polygon from behind (the model turns its
  normal round).
- **A texture takes both bits**, 26 and 10 of word 6. They go
  together in `vf3a`, `scudj`, `fvipers2` and `lostwsga` (every polygon
  of a frame of each has both or neither). *Confirmed (by the data):*
  every polygon of `srally2` has bit 26, and those without bit 10 (769
  of 47,210 in a frame of its snow, 387 of 24,847 in one of a desert
  race) have no place on a sheet, no size (word 3's low byte is 0) and
  nothing in any corner's texture word, where all but a handful of the
  rest have: the black parts of the cars, their shadows, lamps and lamp
  glass. Taken as textured they were each the colour of one point, the
  first of the first sheet, which is whatever the stage's first picture
  has there: a grey (`0x4631` in the snow), so a Stratos's four white
  lamps (model `0x61AFEB`, colour `0xFFFFFF`, not lit) were grey discs.
  With bit 10 alone are 32 polygons of `harley` (word 6 `0x0080_8400`,
  a place, a size, corners in the texture, a colour all but black) and
  133 of `daytona2` (word 6 `0x8280_8500` and the like, with bit 25
  where the rest have 26): no texture is drawn on either, as before,
  and what they are is unknown.
- **What a texture's points are** is in bits 7-9 of word 6: 0 for a
  see-through bit and five bits each of red, green and blue, 7 for four
  bits each of red, green and blue and, if the polygon says so (below),
  how solid, and 1 to 4 for four bits
  of grey, of which a 16-bit point holds four pictures' worth: `scudj`
  has a carved relief, an arch, coursed stone and roof tiles in the
  four quarters of one picture's points. Code 3 is bits 8-11 (the
  polygons' outlines follow the arch); code 1 is probably bits 0-3
  (roofs); 2 and 4 are taken to be bits 4-7 and 12-15. Whether the grey
  is a brightness for the polygon's colour, as the model takes it, is
  unknown.
- **Bits 0 to 2 of word 6, with four bits of grey: which of the
  point's four pictures is how solid it is** (1 to 4, as the codes
  count them; 0 for none). *Confirmed (by the pictures of two games):*
  three things seen have a number there with codes 1 to 4, and each
  has a soft round blob, nothing at its edges, in the four bits the
  number names. `daytona2`'s smoke (word 6 `0x0481_8482`: code 1, the
  number 2) is a cloud in bits 0-3 and a blob in bits 4-7: read so it
  is a puff, where it was a grey square. The glow and the dark smoke
  of its burning car (`0x0481_8584`: code 3, the number 4) are clouds
  in bits 8-11 and blobs in bits 12-15: a ball of fire in a glow,
  where they were a white square and two black ones. `lostwsga`'s
  shadows (`0x0481_8663`: code 4, the number 3) are nothing in bits
  12-15, so black, and a blob of 0 to 12 in bits 8-11: soft round
  shadows, where they were black rectangles. So codes 2 and 4 are
  indeed bits 4-7 and 12-15. The same three bits are 1 on most
  polygons of code 7, whose points keep how solid they are in bits
  0-3, which is picture 1: it fits. Such a polygon is mixed over
  what is behind it as code 7's are.
  *Confirmed (by the data):* code 7 with 0 there has nothing that
  says how solid, and is wholly solid. `harley`'s brick walls are such
  polygons (word 6 `0x0480_8780`; 2,194 of them in one frame of its
  ride, 1,812 in another) over pictures of four bits each of red,
  green and blue whose low four bits are 0 at every point (three of
  the four pictures) or part of some other picture (the fourth). Read
  as how solid, the walls were not there: the buildings beside the
  road had no fronts, and what is inside and behind them showed. And
  `daytona2` uses one picture both ways: 237 polygons with 0 there
  lie only over parts of it whose low four bits are all 15, and 204
  with 1 over the parts with holes; `harley`'s badge is cut out by 1
  on a square (model `0x995D43`) and has 0 where polygons follow its
  outline (`0x86740B`). The model has such points as
  `scene::Points::Threes`. One thing is left as it was, by a guess:
  `srally2`'s car windows (models the game writes, word 6
  `0x045B_87C0` and `0x0483_87C0`) have 0 there and bit 17, and their
  picture, a reflection of trees and sky, has a made picture in its
  low four bits (faint over the trees, stronger along the sky, never
  wholly solid). With bit 17 the model takes the low four bits as how
  solid still (`scene::FOURS_SOLID`); drawn wholly solid the windows
  are a dark picture at 22 of 32 over the car's inside. *Unconfirmed:*
  that bit 17 says so. It is on every polygon of code 7 in `srally2`
  that is see-through (glass, dust, spray, the lamps' glow), on the
  smoke of `harley` and `daytona2` (black smoke too, so it is not for
  adding light), and also on plain solid polygons of the courses
  (4,527 in a frame of `scudj`, 491 in one of `daytona2`).
- A polygon's **texture** is a rectangle of the sheet pictures are sent
  to, placed in units of 32 points: x is `(word 4 & 0x1F) << 1 | word 5
  bit 7`, y is `word 5 & 0x1F`, and bit 6 of word 4 picks one of two
  sheets of 2,048 by 1,024. The same numbers are in the word sent with
  a picture (x in bits 0-5, y in bits 7-11, the sheet in bit 20). All
  11,411 textured polygons' rectangles lie inside pictures that had
  been sent to their sheet, and the 103 different rectangles do not
  overlap.
- The game moves its fighters' corners itself: each frame it rewrites
  their polygons in RAM (the code at `0x0003_7BF0` stores normals and
  corners byte-swapped) and copies them into the model memory in
  pieces, most of them 16 three-cornered polygons (1,216 bytes).
- **Pictures** go to `0x9400_0000` with two words in front. The first
  is the length: the count of 16-bit words in the whole copy less one,
  times four. The second says where and what:

  | Bits | What |
  |---|---|
  | 0-5 | Its place across the sheet, in units of 32 points |
  | 7-11 | Its place down the sheet, in the same units |
  | 14-16, 17-19 | Its width and height, `32 << n` |
  | 20 | Which of the two sheets (`vf3a`: 0 the stage's, 1 the fighters') |
  | 21-23 | 7 on every picture of 16-bit points; 1 on the one of 8-bit points found (in `srally2`'s model ROM, read but not run) |
  | 31 | Not a picture but a table of 256 words, the first copy of all and sent once: 0 to 63, times four, over and over; `fvipers2` and `daytona2` have the last two of the four runs backwards, 63 to 0, where `vf3a` and `scudj` have all four the same way. Shares to mix by, at a guess; what uses it is unknown |
  | 6, 12-13 | Always set. Unknown |

  The points follow, two to a 32-bit word, the first in the high half,
  and not a row at a time: a picture is cut into tiles of 8 by 8, sent
  a row of tiles at a time, and a tile into fours of 2 by 2, a row of
  fours at a time (the game's own tables for shrinking a picture, at
  `0x0007_ADC4`, say so, and lettering comes out legible). After the
  full size come the smaller ones, each half the one before, down to
  the one whose shorter side is 2: for 256 by 256 that is `0x2_AAB0`
  bytes with the two words. Every picture of 16-bit points `vf3a`,
  `scudj` and `srally2` send has them all (45, 57 and 236 pictures).
  The smaller sizes' points come in the same order, in tiles as wide
  and as tall as the picture where it is less than 8: read so, each
  size from 4 across up is its bigger one shrunk, four points to one
  (a quarter of a level of 31 apart on average over 24 pictures; any
  other order, 3 or more). The sizes of 2 are further off (3 to 4),
  why is unknown. Where the device keeps the smaller sizes is unknown;
  nothing sent says.
- **Which size is drawn, and what between a texture's points**, are
  unknown, and the model's own: a point of the picture is drawn with
  the size whose points are nearest it in size on the screen
  (`scene::Texture::level`), and with the four points of that size
  round its place mixed by how near each is (`draw::texel`), a
  see-through one giving no colour (and see below for where a smaller
  size is see-through). Unconfirmed, both. Without them a
  road far off is grain and a sky close up is squares.
- **A texture seen on the slant.** A point of the picture then covers
  a patch of the texture that is long one way and short the other, and
  which of the two says how big the texture's points are on the screen
  is a choice. *The model's choice (unconfirmed):* the patch's short
  way, or its long way over 4 if that is more, so no more than two
  sizes bigger than the long way gives (`draw::reach`, and the same in
  the GPU's `m3.wgsl`). It was the further of the two steps, across
  the screen and down it: a surface seen nearly edge-on was drawn with
  a size several smaller than its points across the short way ask
  for, and `srally2`'s banners and fences beside the road, the lane
  lines of `scudj` and `daytona2` and `dayto2pe`'s lettering on the
  wall were a smear. What was tried, on six frames one after another
  of `srally2` (3,600 and 4,200), `harley` (5,940, 6,270), `daytona2`
  (4,080, 5,978), `vf3a` (2,000) and `scudj` (4,800), with how much
  more a point changes from frame to frame than it did (the mean of
  how far each frame is from the mean of its neighbours, over the
  whole picture; `srally2` 4,200 creeps at 17 km/h, so there it is
  nearly all shimmer):

  | Rule | The lettering | `srally2` | `daytona2` | `scudj` |
  |---|---|---|---|---|
  | The long way (much as before) | A smear | 1.00 | 0.99 | 0.99 |
  | The short way alone | Sharp | 1.40 | 1.21 | 1.13 |
  | The square root of long times short | Half way | 1.17 | 1.10 | 1.07 |
  | The long way, no more than 2 times the short | Half way | 1.20 | 1.08 | 1.08 |
  | The long way, no more than 4 times the short | Nearly a smear | 1.05 | 1.02 | 1.03 |
  | The short way, no less than the long over 2 | Soft | 1.14 | 1.13 | 1.06 |
  | The short way, no less than the long over 4 (the model's) | Sharp | 1.25 | 1.17 | 1.11 |
  | The short way, no less than the long over 8 | Sharp | 1.36 | 1.20 | 1.12 |
  | Up to 4 places along the long way, mixed | Sharp | 1.14 | 1.13 | 1.07 |

  By the short way alone `daytona2`'s crowd in the grandstand and
  `srally2`'s gravel verge, seen at ten to one and more, are specks
  that change every frame; with the long way over 4 as a floor the
  lettering is as sharp and the far verge is quieter. Mixing four
  places along the long way looks best and is quietest for its
  sharpness, and takes the software picture 2.7 times as long (165 ms
  a frame of `srally2` for 61); the model's rule takes no longer than
  the old one. `vf3a`'s floor and fighters and `harley`'s road change
  little under any of them (1.07 and 1.05 by the model's rule).
- **What the games' data says of it.** *Confirmed (by the data):* the
  top 24 bits of a polygon's word 5 are a length in the corners' own
  units that goes with the size of one point of the texture on the
  polygon: on both boards, whatever the corners' unit, it is about an
  eighth of that size (in a frame of `srally2`, 22,613 textured
  polygons: 1,080 of one 64 by 64 picture and 2,160 of a 128 by 128 one
  all within a tenth of a size of 1/8; `vf3a` nearer 1/5.7; `scudj`,
  `daytona2` and `harley` 1/8 for most). Where a texture is stretched
  more one way than the other, which way the number goes with differs
  (the longer in `harley`, `daytona2` and `scudj`, the shorter more
  often in `srally2`): not worked out. It is not the size alone:
  `srally2`'s banners have twice the road's number for points of the
  same size (11,249 against 5,624, both 16,384 units a point one way
  and 36,600 to 36,900 the other), two pictures of `vf3a`'s stage, one
  of them with the see-through bit counting, have ten times what the
  rest have, and in `harley` polygons with one picture have from a
  quarter of the usual eighth (polygons that shine) to eight times
  it. Bits 8 to 11 change on their own in `srally2`, `vf3a` and `daytona2` and are 0
  in `scudj` and `harley`: what they are is unknown. *A guess that
  fits:* the board takes a texture's size from this number and how
  far off the point is, not from how the texture lies on the screen,
  so that a surface on the slant gets the size it would get flat on
  (the short way, when the texture is laid evenly), and a bigger
  number keeps the bigger sizes for longer (lettering, gratings). A
  trial that chose so, taking a texture's point as eight times the
  number, drew `srally2`, `daytona2`, `vf3a` and `scudj` well, lane
  lines and banners sharp into the distance, and `harley`'s road and
  half of a frame of `lostwsga` a size and a half smaller than their
  own slant asks. The eight is a guess (four draws everything a size smaller and
  looks no worse), and whether a node or a view scales the number is
  unknown, so the model does not read it: it goes by the short way,
  which is what such a rule comes to for a texture laid evenly whose
  number is its size.
- **The see-through bit in the smaller sizes** is not to be gone by:
  the games do not all keep it there. *Confirmed (by the data):*
  `lostwsga`'s spray, the ring a brachiosaur's foot throws up, is
  walls of polygons whose see-through bit counts (word 6
  `0x8481_8460`) with a picture of a few pale dots on see-through
  points of nearly the same colour (`0xCFDF`), 3,617 of its 4,096.
  In the smaller sizes the game sends, a point has the bit only where
  all four points it is made of have it (809 of 809, 151 of 151, 15
  of 15) and is otherwise a solid mix of the four colours, the
  see-through ones' too: 79 in 100 see-through one size down, 59 two
  down, 23 three down, none four down. The pictures of its fire, named
  in the model ROM, are shrunk another way (a point with two or three
  see-through points of four under it has the bit more often than
  not). Drawn by the smaller sizes' bits, the spray far off was solid
  ribbons of the see-through points' colour. So in the model, where
  the bit counts, a smaller size gives the colour and the full size
  says whether the point is there: it is where half or more of the
  full size's points under that one point of the smaller size are not
  see-through (`draw::there`, sixteen places looked at). `vf3a` and
  `scudj` come out much the same either way (a beard a little thinner,
  the edges of palm fronds: 1,100 points of a frame at most, and 14).
  *Unconfirmed:*
  that the board does anything of the kind. It may keep to the full
  size longer than the model does, or take the bit some other way; the
  data only says the smaller sizes' bits are not kept with care.
- **Bits looked for a meaning** (2026-12-15, from `lostwsga`'s bullet,
  `docs/games/lostwsga.md`): every polygon of a frame of each of twelve
  sets' play-throughs (`vf3a` 3,000 and 6,000, `scudj` 4,200, `srally2`
  4,000, `daytona2` 6,000 and 9,000, `lemans24` 6,000, `harley` 5,000
  and 7,000, `fvipers2`, `spikeout` and `oceanhun` 3,000, `lostwsga`
  3,543), each bit of its words that the model does not read counted,
  with the models and textures it is on, and the polygons with it drawn
  alone. None of what follows was found to change what is drawn, and
  the model reads none of it.
  - *Word 3, bits 6 and 7.* *Confirmed (by the data):* nearly always
    together, and on nearly every textured polygon of most games
    (`vf3a` all 12,465; `scudj` 21,113 of 22,515; `fvipers2` 13,869 of
    14,198; `harley` all but some 400 of 19,576; `lemans24` 7,148 of
    8,911; `oceanhun` 5,670 of 7,887; `daytona2` 8,029, and 604 with bit 6
    alone, of 14,152), on few of others' (`spikeout` 1,045 of 9,743;
    `lostwsga` 3,221 of 14,129: every polygon of its 73 models of
    beasts, the bullets left, the shot and the hit (among them), and
    none of its stage's 186, `0x9538CC` to `0x9CB025`; no model has some of
    each). In `srally2` (frame 4,000) they are on 103 of 21,687, apart,
    and there they say how the texture is laid: bit 7 alone on 75
    polygons (15 models of five strips each, `0x1C62FD` and its like)
    whose picture (256 by 128) is repeated 4 to 8 times across and once down, and is
    seamless across (a step of 5.8 between its last and first columns,
    6.2 between neighbours inside) but not down (13.0 against 4.7);
    bit 6 alone on 28 (`0x1E1104`, `0x20B877` and four more) whose
    pictures (32 by 32) are repeated 7 to 28 times down and once
    across, seamless down and not across. But in every game polygons
    without the bits repeat their textures too, over seamless pictures:
    `lostwsga`'s whole stage (up to five times each way), 1,065 of
    `spikeout`'s, 476 of `daytona2`'s; and most polygons with them
    cover one repeat or less.
    *Confirmed (by the pictures):* a bit that is clear does not hold a
    texture to one repeat. Drawn so (a trial: the place held to the
    texture across where bit 7 is clear, down where bit 6 is), the
    ground and the grass of `srally2` were streaks of one row and one
    column, the sky a flat colour, and `lostwsga`'s sheds and trees
    lost their pictures. So the model repeats every texture, as before.
    A second trial kept to it and only stopped the four points mixed
    round a place (`draw::texel`) going round a texture's edge where a
    bit is clear: 383 points of the `srally2` frame and 197 of
    `lostwsga`'s changed, by a level or two along a few edges, with
    nothing to see either way, and it was not taken. What the bits do
    is unknown.
  - *Word 1, bit 7.* *Confirmed (by the data):* only on polygons whose
    see-through bit counts (word 6 bit 31), but for 6 of `vf3a`'s
    (model `0x023AB7`): `daytona2`'s foliage and flower beds over its
    gorge (2,017 polygons of 608 models at frame 9,000; bushes on the
    hills at 6,000), `scudj`'s lamps along its bridge's cables (166
    models of one polygon, a lamp and its hanger on see-through points),
    190 and 402 of `harley`'s in its two frames. Most see-through
    polygons do not have it (`scudj` 422, `harley` 1,919). Drawn alone they look as the rest of
    the frame has them. What it changes is unknown.
  - *Word 2, bits 3 to 5.* Bit 4 is on road surfaces: `scudj`'s (371
    polygons) and `daytona2`'s (599 at frame 6,000; at 9,000, 982 with
    the rock walls of its gorge, which have bits 3 and 5 as well, 522).
    None in the other frames. The game's own (a kind of surface for its
    own use), at a guess.
  - *Word 0, bit 4.* On every polygon of `lostwsga`'s frame; on all of
    `lemans24`'s (7,563 of 11,161) but the ground (the road, the grass,
    the pit lane's floor, by the picture of them alone); on 4,939 of
    `harley`'s 21,010 and 1,802 of `oceanhun`'s 7,887; on 96 of
    `vf3a`'s (four models the game writes) and 30 of `srally2`'s (one);
    on none of `scudj`'s, `daytona2`'s, `fvipers2`'s or `spikeout`'s.
    Unknown.
  - *Word 4 bit 5, word 5 bits 5 and 6.* *Confirmed (by the data):* set
    on every textured polygon of every frame, and on no other: like
    bits 6, 12 and 13 of the word sent with a picture, which are always
    set. Unknown.
- Points are 16 bits in one of two forms, and the picture does not say
  which: the polygon does (word 6), and one picture can hold areas of
  both. Either a see-through bit (15) over five bits each of red, green
  and blue; or four bits each of red, green, blue and how solid (15:
  wholly). The see-through bit is set here and there in pictures whose
  polygons do not ask for it, and means nothing there.
- `vf3a` gets its pictures three ways. The fighters' are records of
  `0x2_0018` bytes in the data ROM (58 and 26 of them, as under the
  bank register above), which the game sends where its own tables say
  (`0x0007_ACA4`, `0x0007_ACD4`) after working out the smaller sizes;
  more are packed lists in the data ROM (a table at `0x0010_1800` of
  the data ROM, unpacked by the code at `0x0004_C748`: a 4,096-byte
  window, a flag byte for every eight items, a match as twelve bits of
  place and four of length less three); and the stage's can come
  straight from the model ROM, the game writing only an address to
  `0x9000_0000`: its list holds `0x00D8_0000 + k * 0xAAAC` for k up to
  58, and at each of those the model ROM has a whole copy as it would
  be sent, length word first.
- The game's library makes the device's addresses as `2 << 30 | region
  << 26 | word address << 2`: regions 1 status, 2 the trigger, 3 the
  scene, 4 a picture in the ROM, 5 pictures, 6 models, 7 the three
  words sent first of all (constants in its start-up; unknown).

The model (`crates/model3/src/pci13.rs`) has the device's configuration
registers, the first status word, the memories as stores of what was
last written (each as long as the furthest write into it; how big they
are on the board is unconfirmed), and two sheets of 2,048 by 1,024
points that it lays each picture's full size out on as it arrives or
is named in the model ROM (`m3-boot --sheets FILE` draws them), with
seven smaller sizes of the sheets, each half the one before, for the
pictures' smaller sizes, each at half its place (the model's own
layout). The other eight status words read zero and are
logged. `crates/model3/src/scene.rs` follows the links and counts what
they reach, down to the polygons, which `m3-boot` prints, and places
the models' corners; `draw.rs` makes `--picture`'s stand-in picture
from them and the sheets.


### The 2D device (run)

Four layers of tiles, some shown in front of the 3D picture and some
behind it, in one memory of little-endian words at `0xF100_0000` that
the games write byte-reversed. All of this is from the games' code that
fills it and from what they write; drawn so, the three sets' screens
are legible (`vf3a`'s logo, credits and sky, `scudj`'s lettering over
its car, `scud`'s `NETWORK BOARD NOT PRESENT`). The memory reads back:
`scud` and `scudj` read a word, change part and write it back.

| Address | What |
|---|---|
| `0xF100_0000`-`0xF10F_5FFF` | Tiles' patterns, 64 bytes to a tile number |
| `0xF10F_6000` + `0x400` a layer | A scroll across for each line (in `vf3a`'s code; `daytona2` uses it, below) |
| `0xF10F_7000`, a word a line | Which layers show (below) |
| `0xF10F_8000` + `0x2000` a layer | The layer's map: 64 by 64 entries of 16 bits |
| `0xF110_0000`-`0xF111_FFFF` | 32,768 colours, a word each |
| `0xF118_0000` | Registers |

- **A layer** is 64 by 64 tiles of 8 by 8 points, of which 62 by 48
  are on the screen (496 by 384). A map's entries are two to a word, the
  even one in the high half.
- **An entry** names a tile in its low 14 bits: the 64 bytes at that
  number times 64. On a layer of 8-bit points that is 8 rows of two
  words, the leftmost point in a row's first word's top byte, and a
  point's colour is number `(entry & 0x7F00) | point`. On a layer of
  4-bit points a tile is 8 rows of one word, the 64 bytes hold two (bit
  15 of the entry picks the second), and the colour is `(entry &
  0x7FF0) | point`. So the bits that pick a tile's colours are bits of
  its number too. No flips and nothing for a tile's own priority were
  seen.
- **A colour** has bit 15 for see-through, then five bits each of
  blue, green and red. Point 0 is nothing special: the games set bit 15
  in the colours they want clear.
- **A mesh for see-through.** A point of a layer is there or it is
  not, and `daytona2` gets a dark panel you can see through out of
  that by its own art: the tile of its `CONDITION` panel (layer 0,
  4-bit points, entry `0xA466`, a hundred of them, ten by ten) is a
  chequer of single points, colour 0 of its sixteen (`0x0000`, black)
  and colour 5 (`0xDDA2`, bit 15: clear) turn about, and the same
  chequer is (by the pictures) in the blue box behind its `ROLLING
  START!!`, inside the letters of `GENTLEMEN, START YOUR ENGINES` and
  in their shadows. So the dots the model draws there are the game's.
  *Unconfirmed:* that the board shows such a chequer point for point
  as the model does (nothing the game writes asks for anything else:
  the colours' high halves are all 0); on the cabinet's monitor it
  would presumably look like a dimmed panel.
- **Which layers show**: of layers 0 and 1 one shows at any point, and
  of 2 and 3 one. The word for a line has a bit for each column of 32
  points: bit `31 - column` set shows layer 0 (clear: 1), bit `15 -
  column` set shows layer 2 (clear: 3). `vf3a` wipes a picture on and
  off with it, a bit a frame from opposite sides on alternate lines.
  The low half's bit order is taken to be the high half's, and layers 0
  and 1 are taken to be over 2 and 3. The layer of a pair that is not
  chosen does not show through the other's clear points: drawn so,
  `vf3a`'s last full-screen still stays over every fight after it, and
  a page of `harley`'s staff credits, left on layer 1 with every line's
  word `0xFFFF_FFFF`, lies over its title.
- **A scroll for each line, and a window by the lines' words.**
  *Confirmed (by running it):* `daytona2`'s `ROLLING START!!` banner is
  on layer 1 with `0x8000_8000` in the layer's scroll register, and the
  layer's table has `0x8000` for every line but 224 to 279, the
  banner's, which all have one number that goes up 5 a frame
  (`0x807B`, `0x80F0`, `0x8159` in frames 3,524, 3,639 and 3,660): the
  low 9 bits are the scroll across, as the model had it from `vf3a`'s
  code, and bit 15 is set in every entry (unknown). The banner is 456
  points of a map 512 across, so its other end would show at the
  screen's far side, and the game keeps it off with the words that say
  which layers show: in those lines the word's high half is `0xF800`
  when the banner has come in as far as 162 across (layer 0, which is
  empty there, in the five columns left of 160 and layer 1 from there
  on), `0xFF00` with it at 277 and `0x000F` as it goes off to the left
  with its end at 332. That bears out the high half's bit order and
  that a set bit is layer 0. Each of the lines 224 to 279 has the same
  number, so which half of a table's word is the even line is still
  from the code alone.

| Register | What the games do with it |
|---|---|
| `+0x00` | Read once at start-up; `scud` tests bit 1 of it for a mode with rows of 128 entries. Reads 0 in the model |
| `+0x08` | `0xEF` once at start-up. Unknown |
| `+0x0C` | 3 once a frame. Unknown |
| `+0x10` | Acknowledges the device's interrupts (above) |
| `+0x20` | Bits 8-11: layer n is in front of the 3D picture (clear: behind). Bits 12-15: layer n has 4-bit points (clear: 8-bit). Bits 0-7: `0xEA` in `vf3a`, 0 in `scud`; unknown |
| `+0x40`, `+0x44` | Fades: three signed bytes each, for the red (the low byte), green and blue of layers 0 and 1 (`+0x40`) and of layers 2 and 3 (`+0x44`). Below |
| `+0x60`-`+0x6C` | Layer n's scroll: `0x8000_0000 | y << 16 | x`; the screen's point (x, y) is the map's (x + scroll x, y + scroll y). Bit 15: take x a line at a time from the table (`daytona2`'s banner, above) |

**The fades.** The games count the bytes of `+0x40` and `+0x44`, the
three alike, between `0x80` and 0 and between 0 and `0x7C`, a step or
a few a frame: `srally2` and `lostwsga` start at `0x80` and count up
to 0 as a screen comes on; `vs2` counts up to `0x7C` as the ball of
its attract mode grows to fill the screen, holds it there for the
eight frames in which it loads the title's tiles (a screen of scrambled
tiles, without the fade), and counts down from `0x74` with the title
on. So the bytes are signed, -128 is black whatever the colour and 124
white. `lostwsga` says which register is whose: its storm has
the sky on layers 2 and 3 and the credit text on 0 and 1, and writes
the two registers differently. With `+0x44` on layers 2 and 3 the sky
flashes white with each bolt and dies away to black while the text
stays as it is; the other way round the text flickers and the sky does
not.

**What a fade's byte does between black and white.** `lostwsga` is the
one game seen to write the three bytes apart, and to hold a fade part
of the way: behind its `T.REX Female` in the rain `+0x44` is
`0x00C8_C0C0` (-64, -64 and, in the top byte, -56) for as long as the
scene lasts. The sky on those layers is its picture of storm clouds
(grey and white over blue, on average 85, 118, 170 of 255). The model
used to take a byte off the colour as so many quarter levels of 32,
which at -64 is half the whole range: 85 points in 100 of the sky lost
all their red, 61 their green too and 11 were black, and what was left
was flat shapes of pure blue between the trees. The game does not mean
that, by its own numbers: it writes the same colour to the 3D view's
haze (word 34, `0x40_4048` there) and, less `0x80`, to the fade.
Three states say so: `0x80_8080` and a fade of 0 in play, `0x40_4048`
and `0xC8_C0C0` in the rain, `0xFF_FFFF` and `0x7F_7F7F` as it asks to
CONTINUE. So `0x80` is a colour as it is, and the game dims its sky to
the same grey blue it hazes its forest to. The model now takes a byte
below 0 as the share of the colour that is left, `128 + byte` parts in
128, and one above 0 as how far the colour goes to white, of 124
(`tiles::faded`): the clouds are there, half as bright, the blue a
little more. The ends are as before; a fade on its way between them
is a little paler or darker than it was.
That the byte that differs is the fade's top one and the haze's low
one fits both as the model reads them (the haze red first, the fade
red last, as the 2D device's colours are), a little more blue than
red and green for rain at night; the other way round both would be
red.
Unconfirmed: that the board scales a colour so and does not take
levels off it (a rule that fits this one sky, not one read from the
board); what it does above 0, which no game has held; whether the
pairs are layers 0 and 1 and layers 2 and 3
or those in front and those behind (the same in `lostwsga`); and
whether the 3D picture takes a fade too: in the model it does not, so
`vs2`'s ball stays as it is while the logos in front of it go white.

That a layer with its bit in `+0x20` is in front of the 3D picture is by
the games' use, not by anything seen on a board: in `vf3a` (`0x5EA`)
the credits and the full-screen stills have it and the sky, which is
solid everywhere and redrawn every frame, does not; `scud` pairs
`0x3F00` with a black colour 0 under its text and `0x3300` with a clear
one.

The model (`crates/model3/src/tiles.rs`) keeps the memory and the
registers and gives each layer's colour at a point of the screen;
`draw.rs` lays the layers behind the 3D picture and in front of it for
`m3-boot --screen FILE`, and `--layers FILE` draws the four alone.
Unknown: the registers above marked so, the order of layers within
"in front" and "behind", bit 15 of an entry on 8-bit layers, and the
128-entry mode (`scud`'s 3D picture is 638 by 480, which would go with
it).

### The picture on the GPU

`model3::draw::list` is what a picture draws: the scene's polygons
placed, lit, cut off in front of the eye and put in order (the solid
ones, then those mixed with what is behind them). The software picture
(`--picture`, `--screen`) fills that list, and so does
`gpu::m3::Renderer` (`crates/gpu/src/m3.rs`, `m3.wgsl`), by the same
rules: the same texture lookup in a fragment shader from the two
sheets as one texture (its smaller sizes the sheets' smaller sizes,
chosen by pixels, so a picture drawn bigger gets the bigger sizes), a
number a pixel for the see-through polygons that go over a point once
(a stencil beside the depths, where the device has
`DEPTH32FLOAT_STENCIL8`; without it they go over each time), the same highlight on what shines, the nearest in front by a depth buffer of one
over the distance (and of two as far off the later, as in the
software's), a view's rectangle as a scissor, the 2D layers
(`draw::layers`) behind and in front, and the views' backdrops under
the layers behind (`draw::List::under`, on the processor, into the
layer's texture). It is the same stand-in, not the
hardware's renderer, but it draws at any whole number of pixels a
point. `m3-boot --gpu FILE` (`--gpu-scale N`) writes its screen and
counts the points that differ from the software's:

| Frame | Polygons listed | Points over 1 level off | Over 16 |
|---|---|---|---|
| `vf3a`, its attract mode (frame 3,000) | 6,110 | 2,248 of 190,464 (1.18%) | 49 |
| `scudj`, its attract mode (frame 4,800) | 2,060 | 6,894 (3.62%) | 406 |
| `srally2`, its attract mode (frame 3,000) | 2,799 | 2,967 (1.56%) | 165 |

A polygon is cut off just in front of the eye and then to the view
and a margin of one view round it (`draw::in_sight`), before its
corners are put on the screen. Without the second cut a big polygon
that passes close by the eye has corners millions of points off the
screen, and neither the software's fill nor the GPU's has the figures
left to say which points are inside: `harley`'s sky (64,000 away and
wider) was dots with a wedge missing, `vs2`'s pitch line broke off
near the eye, and `vf3a`'s beach had a dotted patch at the bottom of
the picture. In a frame of `harley`'s ride (5,000) the GPU's points
over 16 levels from the software's went from 7,398 to 138 of 197,408.

The differences are the edges two triangles share (the software fills
those points twice, which shows on see-through polygons), and points
where the two round a texture's mix or choose its size differently:
those are a level or two apart, and most of what is over 1.

A polygon that is not solid is mixed with what is behind it by the
shader, in whole numbers with what is over a level dropped, as the
software picture mixes it, and not by the GPU's own mixing. That
rounds, and an NVIDIA card rounds the polygon's share to a level
before it adds what is behind (a test of every colour over every
colour had 27% of the mixes a level off, either way), so the levels
drifted apart where such polygons lie many deep: `srally2`'s spray in
the snow (attract frame 8,450) had 19,863 points over 1 level off
(10.4%), and has 172. A shader cannot read the picture it draws, so it
reads a copy, and the polygons that are not solid are drawn in turns,
a pass a turn with the copy brought up to date between: a polygon's
turn is the one after the last of any before it that it may lie over
(by squares of 16 points), so those of one turn lie clear of each
other. Most pictures take a few turns. That spray would take 317 and
`oceanhuna`'s dive some 600, whose passes alone were more than the GPU's
time for a picture (43 ms on an RTX 2080 Super, two pictures in three
lost), so the first 16 turns (`gpu::m3::TURNS`) are mixed exactly and
what lies over those is drawn in one more pass by the GPU's own mixing,
with half a level taken off for its rounding: 8 ms. *Checked* on two
pictures of that dive: 0.16 and 0.24% more of the points over 1 level
off the software picture's, none more over 16. And the share of its colour a polygon shows goes to the shader
as one number where it is the same at every corner (an unlit
polygon's 1): the GPU's own mixing of the corners came out a hair
under, and the colour a level under wherever it was a whole number. (With one
point of a texture to a point of the picture, before the mixing, the
same frames had 334, 1,840 and 295 points over 16.)

Making the list is a small part of a frame's 16.7 ms. The window keeps
the model ROM's models from one list to the next (`draw::Kept`; the
models a game writes are read again each time, 0.05 to 0.5 ms), a
polygon facing away is dropped before its corners are lit, and the
room an outline is cut in is kept from one polygon to the next.
`m3-boot --list-times N` lists the last frame's scene once with no
model kept and then N times with them, and prints the times and a
hash of the list (the same before and after those two changes, in all
seven frames):

| Frame | Polygons listed | No model kept | Kept, before | Kept, now |
|---|---|---|---|---|
| `srally2`, a DESERT race (frame 3,240) | 4,375 | 4.9 ms | 2.6 ms | 1.3 ms |
| `srally2`, its attract mode (1,728) | 2,761 | 4.4 ms | 1.6 ms | 1.1 ms |
| `vf3a`, its attract mode (3,000) | 6,110 | 3.9 ms | 3.3 ms | 2.1 ms |
| `harley`, its ride (5,000) | 7,132 | 6.0 ms | 3.4 ms | 2.3 ms |
| `vs2` (1,500) | 674 | 0.7 ms | 0.5 ms | 0.3 ms |
| `scudj` (2,628) | 1,572 | 2.2 ms | 1.2 ms | 0.8 ms |
| `lostwsga` (4,650) | 3,769 | 2.7 ms | 1.6 ms | 0.8 ms |

(One machine, the seven runs at once: the times are for comparing
with each other.)

### A window to play in

`make m3-play SET=vf3a` (`remodel-play-m3`, which runs `remodel-play
--model3`) runs a set in a window: the player (`crates/play/src/main.rs`)
with that set and no launcher behind it. The launcher lists the Model 3
sets and starts one in its own window in the same way (`docs/play.md`,
"Model 3 sets"), as it starts a Model 2 game, and `--game SET` does too:
one window, one GPU device, one process. (Since 2026-12-16; before, the
launcher started `remodel-play-m3` as a program of its own, with a second
window and GPU device, and hid until it ended.)

The set is an `m3::Session` (`crates/play/src/m3.rs`) the player owns
while it plays: made ready before it has a window (`m3::prepare`: the
chips read and checked, the machine powered on with what the cabinet
kept, the settings, the sound boards), then started on the player's
window, GPU device and queue (`m3::Host`; it adds its own renderer,
`gpu::m3`, the pass that shows the picture, and the egui instance its
menu is drawn with). The player gives it the window's events, its
surface at each redraw, the gamepads (the player's gilrs, and its model
of who plays, lent: the pads connected meanwhile are the player's model's
too) and its own `--nav`
events; the session's threads wake the player's event loop
(`m3::Waker`) and say when the board model has stopped
(`m3::Wake::Done`), and the player then closes it (`Session::close`: the
board model's thread joined, which keeps the resume state, the cabinet
and the EEPROM; the last picture kept as where it was left's thumbnail
and `--shot`; the lister's and the sound boards' threads joined; the audio
stream, the GPU resources and the machine dropped) and goes back to the
launcher, or quits when started with `--model3`. Four threads: the board model, a
frame (`Machine::run_frame`) a display refresh, or every sixtieth of a
second by the clock ("Pacing", below);
the lister, which makes `draw::list` of the newest scene the game asked
a picture of, and the 2D layers with it (and drops one it did not get
to); the window, which draws
the list on the GPU and takes the keys and the gamepad; and the sound
board (`sound::m3_board`), given each frame the bytes the game sent it
and run for a sixtieth of a second, its samples brought to the audio
device's rate by the Model 2 player's resampler, at the step its rate
control sets. `model3::controls` names each game's
controls, as its own INPUT TEST does, and `--keys` takes `m3-boot`'s
script. Every game has its keys (`remodel-play-m3` alone prints them):
the mouse is `lostwsga`'s gun, its right button the shot off the screen
that reloads; the driving games' lever stays where Q and W put it; every
gamepad plays player 1, as on a Model 2 game, until players are set on the
Players page (docs/play.md, "Players"). F5 and F9 quick save and load ("Save
states", below).

Esc (or the pad's Guide button, or Start and Select together on any
pad: each pad goes through its own `pad::Gate`, by the Model 2 player's
code, `crates/play/src/padhub.rs`, so Select with Y, RB, LB or B is F8,
F5, F9 or F6 there too) opens the Model 2 player's own
menu (`crates/play/src/menu.rs`) over the picture, and the game waits
while it is open. It offers what this player has (`menu::Offers`,
`m3/menu.rs`): Resume, Quick save, Quick load and Back to games (started
from the launcher, which passes `--from-launcher`), Quit reModel
(`--model3`), or both (`--game SET` before the launcher has been seen),
as a Model 2 game's menu does; Display (the aspect, fit the
window or the board's 4:3; the resolution, as many pixels as the window
has room for or the board's 496 by 384 one to four times; fullscreen,
also F11), Controls and Sound (the sound board's and the music board's
levels, or one level for a set with no music board, which plays its
sound board's output louder or quieter, 0 dB as the board makes it;
both on top of the set's own level, `oceanhun`'s and `skichamp`'s:
"Why `oceanhun` and `skichamp` are quiet").
The Controls page remaps the keys, the pad and the named devices as Model 2's does: each
game's controls are a manifest of the same kind, in romset with the
Model 2 games' (`romset::games::model3_controls`, since 2026-12-20; before,
`m3/binds.rs` made it from its own tables, and every set's defaults are
pinned as they were, `crates/play/golden/model3-default-controls.txt`); a
control whose keys are the second player's is its own row (`Start
(player 2)`), and the mouse's aim and buttons stay as they are (the rows
they also work say so). The changes are kept as the Model 2 player
keeps a game's, with its settings: in the player's data folder (`out/`
from the source tree) under `model3/SET/controls.txt` and
`model3/SET/settings.txt`, a clone reading its parent's (the first set
it borrows from) until it has its own. `--aspect`, `--scale`,
`--sound-db` and `--music-db` are for their run, over what is kept. The
Controls page's Steering and pedals page is the Model 2 player's tuning
(steering feel, dead zones, sensitivity, curves; F6 compares the feel with
Direct), applied by `m3/feel.rs` once a frame on the board model's
thread; since 2026-12-17 the Picture page (the Model 2 player's styles,
Compare and Screen rows, with the rows this renderer has: edge smoothing
by supersampling, glow, the CRT look and the Comic look,
`gpu::m3::Styles` and `m3/picture.rs`; docs/play.md, "Picture styles",
"On a Model 3 board"), where before the Display tab had the CRT look and
the Screen rows alone (docs/play.md, "The Model 3
player's menu", which has the table of what the Model 2 player's menu
has and this one has not); since 2026-12-16 it has the save slots page
too (`saves/` in the set's home, which the launcher's Saves list),
photo mode (F8: the Model 2 player's, over a history of the lister's
scenes, with the scene listed again from the photo's camera, and
since 2026-12-17 its motion blur, the pictures held before the one shown
averaged with it: docs/photo-mode.md, "Model 3"), Variable refresh, Exact arcade speed,
the controller check, Reset game (a power cycle keeping the `.kept`
file's EEPROM, backup memory and clock, `m3/switches.rs`) and Report a
problem (the same zip, with the set's chips, `.kept` file and run;
`m3/report.rs`); since 2026-12-17 the Players page too (since the 0.31.0
merge, 2026-12-31, for every set and over the Model 2 player's model of who
plays, `players::Players`, in place of its seats: `m3/seated.rs`;
docs/play.md, "Players"; since 2026-12-31 a lost controller pauses the set
under the Model 2 player's box, by the same code, `lost::Watch`, where it
paused under the menu before), and the operator menu
(the Model 2 player's operator mode, `m3/switches.rs`: a game's test menu
is drawn on the 2D layers with no 3D picture asked for, so after four
frames with none the window is sent the 2D layers alone, a frame each,
over the last picture, `m3::STILL`). Run-ahead
as on Model 2 (docs/play.md, "Run-ahead on Model 3": a second board
model, copied by the pages written each frame). Smooth motion as on
Model 2 (the same row and setting, `--smooth`; "Smooth motion" below).
Not offered: the picture styles that are the Model 2 renderer's alone
(temporal smoothing, the Lighting rows, the depth buffer, see-through
polygons, texture packs and their maps and filtering: the board lights
each corner itself and always draws with depths, and the lister does not
pair vertices between frames, only placings), cheats, and rumble for a
set whose drive board's bytes are not decoded (the racers' are, since
2026-12-19: docs/force-feedback.md, "Stage 2 on Model 3"; the board
itself is not modelled). `--nav` scripts the pad as
`remodel-play`'s does, and `--shot` with the menu open writes the window
as it shows (`PLAY=.../remodel-play-m3 tools/hidden-play 20 vf3a --nav
guide@12 --shot out/scratch/menu.png`).

The Model 2 player's performance overlay is here too (F7, `--overlay
off|compact|full`, Display > Performance overlay and Overlay corner,
the one player-wide setting both players keep; docs/play.md,
"Performance overlay", which says what differs): frame rate and speed
against the board's 60 Hz, the pacing (Smooth when the board model
follows the display, else Exact), the present mode, the frame-time
graph with the board model's time, the window's drawing and the GPU's
time a frame (timestamp queries, where the player's device has them: it
opened with the overlay on), the histogram, the lister's time a picture and the
sound's queue. `--shot` with `--overlay` given writes the window with
the overlay (`PLAY=.../remodel-play-m3 tools/hidden-play 15 vf3a
--overlay full --shot out/scratch/overlay.png`; a hidden window is drawn
about once a second, so its readings are no measure).

**Pacing** (2026-12-14). The board model used to run a frame every
sixtieth of a second by its own clock while the window presented on
the display's vsync. The display here runs at 59.95 Hz, so the two
clocks slip a whole refresh every 20 s. While they are within the
board model's frame-to-frame jitter of each other (Daytona 2's 2 to
5 ms), pictures come two in a refresh or none, so some are shown twice
and others dropped, for seconds at a time. A simulation of exactly
that (`pacing::tests`, 10 minutes, a 60 Hz game on a 59.95 Hz display)
gives 30 drops and no repeats with no jitter, and 704 repeats and 733
drops with 4 ms of jitter. The player now paces as the Model 2 one
does, with its code (`docs/play.md`, "The frame loop"). On a display
within 0.95 to 1.1 of 60 Hz (or twice that) the window redraws every
refresh, counts the refreshes that went by (`pacing::refreshes_gone`)
and gives the board model's thread a frame for each, so the game runs
at the display's rate: 0.08% slow at 59.95 Hz, with no beat. The
sound follows through the Model 2 player's queue and rate control
(`sound::Rate`: the game's speed times a correction that holds the
queue at its target, at most 1%, through `model2::audio::Resampler`),
not by straight lines at a fixed step as before. The board's clock
paces instead with variable refresh (`--vrr on`, or the Model 2
player's saved setting: each picture presented once, Fifo), with
exact speed, on a display at another rate, while the board model takes
longer than a refresh (`sync::Sync`'s margins and patience), and
whenever the window has counted no refresh for 0.1 s (a hitch, or a
window the desktop does not draw). `--stats` and the report at the
end count the presents repeated and dropped and the stalls, and which
frames the display or the clock paced. `--refresh HZ` gives the
display's rate where the window system does not.

*Measured, and what it does not show:* `tools/hidden-play 600
daytona2 --stats` with the play-through's keys, before and after (other
builds on the machine throughout). The compositor drew the hidden
window twice in each run and never again, so its presents are no
measure of pacing. Both runs listed 2 presents and counted every
other picture as dropped (34,762 before, 35,669 after). After the
change all 35,995 frames went by the clock (the window counted no
refreshes), at 1.00 of the board's speed, and the sound ran dry 4
times. Before, 35,086 frames ran at 0.97 of the board's speed, with
4,514 late and the sound dry 192 times, but under a heavier load, so
those two are not a comparison. There was no headless compositor to
run a drawn window in (`tools/headless-sway` needs `sway`, which is
not installed here). *Unconfirmed until played by hand:* that the
stutter is gone. In a visible window, `make m3-play SET=daytona2
M3_ARGS=--stats` should say `pacing        following the display: a
frame a refresh at 59.950 Hz`, and in a race the `--stats` lines
should show presents 59 or 60 a second, `repeated 0, dropped 0`, and
`paced by the display` 59 or 60 with `the clock 0`. The report at the
end gives repeats and drops a minute. A few repeats a second while the
game asks for fewer than 60 pictures (menus, the rolling start) are
the game's own.

*Played by hand, the same day:* a Daytona 2 run on the 59.95 Hz
display still repeated 1,200 pictures and dropped 945 in 228 s of
play. Its presents were 570 fewer than the refreshes that went by: the
window's redraws, held for the compositor's frame callback with
nothing queued ahead, missed a refresh a few times a second, and each
miss had the board model run two frames at once, the first picture
replaced unseen (the rest: a picture listed after the redraw it was
made for). That reading is from the counts, not measured directly.
The window now waits on the surface, as the Model 2
player's, and the pictures queue two deep (docs/play.md, "The frame
loop"). *Unconfirmed until played by hand again.*

Measured in a window nobody sees (`tools/hidden-play`, so the pictures
shown are not counted), 2026-12-11:

| Run | Frames in the time | Board model a frame |
|---|---|---|
| `vf3a`, 45 s, a coin and start by script, into a fight | 2,692 in 45.0 s | 11.0 ms |
| `scudj`, 40 s of its start and attract | 2,388 in 40.0 s | 8.7 ms |

Known of it: nobody has yet played it by hand or listened to it (it
was run unseen). The sound runs dry when frames of the main board's
model take longer than a frame's time, and only then: the sound board's
model takes 1.6 ms a frame (4 ms at most), and the window's report at
the end now says when the queue ran dry and how many frames were late.
On the interpreter alone 40 s of `vf3a` had 1,017 late frames and ran
dry 52 times. With the program translated (the default) it had one
late frame and never ran dry. (Until a block could go round on itself,
docs/jit.md, about a hundred frames of the start-up tests took 19 ms
each and it ran dry 5 to 7 times in the first 3.2 s: the table of the
sets in the window, below, is from then.) (Before the interpreter stopped asking for a block at every
instruction of a line still being translated, frames around 1,071,
1,204 and 1,839 took up to 47 ms and it ran dry there too.)
`--stats` prints a line a second (the board model's time, the
pictures the game asked for, how many were listed and drawn, and the
longest of each), and the report at the end has the pictures too. That
found `srally2`'s slow start of a stage (2026-12-11): the board model
kept its time, but each picture took 69 ms to list, so 14 or 15 a
second were shown for the stage's first 14 s. The links of all ones
above were the cause; a list also now reads the scene once instead of
twice, keeps the model ROM's models from one picture to the next
(`draw::Kept`), and leaves out a model whose box is wholly outside its
view. The same scene lists in 3 ms, and in 150 s of `srally2` every
picture the game asked for (8,816) was listed, 0.8 ms each.

The later games in the window (2026-12-13, unseen, with sound, from a
coin into play, by script):

| Run | Board model a frame | Late frames, and the sound |
|---|---|---|
| `fvipers2`, 70 s | 5.9 ms | 1; never dry |
| `harley`, 75 s | 5.3 ms | none; never dry |
| `daytona2` (set to SINGLE), 80 s | 8.0 ms | 109, the longest 47 ms; dry once |
| `vs2`, 70 s | 6.5 ms | 5; never dry |
| `lostwsga`, 60 s | 4.5 ms | none; never dry |

Played by hand for the first time the same day, `daytona2` ran at 0.84
of its speed with the sound dry 162 times, from 43 s in. Two things
were wrong, and neither was the board's own work:

- its race's code was translated again and again (docs/jit.md, "A block
  is kept while the TLB does not hold its page"), which kept eight more
  threads busy and heated the processor until it slowed;
- the "board model" in the table above was mostly not that. Of 8.9 ms a
  frame in the race 3.5 was the board; 3.5 was making the 2D layers of
  the picture and 1.5 copying the whole 3D device, its texture sheets
  with it, for each picture. The device now gives its scene up
  (`pci13::Device::take_triggered`), the sheets are copied only when
  they have changed, and the lister makes the layers, a tile at a time
  (`tiles::Device::layers`).

The race by the same script went from 10.4 ms a frame to 3.6, and by
hand from 0.84 of the speed to all of it, but with 1,717 frames of
12,628 late and the sound dry 13 times in 211 s. The script was the
trouble: with no steering its car stands against the first wall, and it
was run in a window that is not drawn. With the car steered, and every
picture drawn at three pixels a point (by a build that did so unseen):

| Race, board model a frame | Before | After |
|---|---|---|
| First course (the wheel to the left) | 8.4 to 10.1 ms | 5.3 to 6.3 ms |
| Last course (the wheel to the right), its start | 14.2 ms (19.4 at most) | 8.2 ms (9.6 at most) |
| The same, after its start | 7.4 to 8.1 ms | 5.1 to 7.7 ms |
| First page's course, on the processor's slow cores only | 12.7 to 13.8 ms | 8.6 to 8.7 ms |

What changed is how translated blocks follow one another (docs/jit.md,
"Code the page tables place goes from block to block too"), and that
the renderer compared all 11 MB of the texture sheets with the last
ones for every picture: they are now sent when they change
(`gpu::m3::Renderer::send_sheets`).

Drawing fell behind there too: at the last course's start 30 pictures a
second, by that build, which waits for the card before it goes on (a
window does not). More than half of the time was the turns that
see-through polygons take (`crates/gpu/src/m3.rs`): 524 in a picture of
that start, as two that only came near each other counted as one over
the other. The picture is now cut into squares of 2 points and not 16
to tell (281 turns), and each corner is sent once and not once a
triangle:

| Picture, at three pixels a point | Before | After |
|---|---|---|
| Last course's start (frame 3,360) | 19.1 ms | 13.1 ms |
| First course (frame 5,960) | 21.2 ms | 16.6 ms |

The pictures are the same to the byte, in those and in one each of
seven other games. The first course now keeps 60 a second all the way
(14 seconds of 57 did not); the last one's start is at 43 to 55 for six
seconds, waiting each time. Tried, and no faster: copying only what the
next turn reads (it is not the copying that takes the time), and
telling by the polygons' own outlines (fewer turns, but finding them
took what they saved). *Not yet checked:* any of this by hand.

A hidden window is hardly drawn, so the drawing was timed by itself
(`m3-boot --gpu FILE --gpu-scale 3 --list-times 300`, each picture
waited for, on a laptop's NVIDIA GPU): 6.6 ms for a frame of `srally2`'s
stage, 7.0 `fvipers2`, 8.3 `vs2`, 10.8 `harley` and `daytona2`, 16 at
the most; 2.5 to 6 of it is the processor's. How many turns the
see-through polygons take (34 to 151) is not what decides it in those
(it is with `daytona2`'s hundreds, above).

Not worked by hand yet: the mouse, the lever's keys and the gamepads
(the controls behind them were, by script). `vf3a`'s start-up tests leave
something in the scene's memory that lists as 322,446 polygons and
took 0.9 s to list, which is why the lister is a thread and why a list
stops at `draw::MOST_POLYGONS` (65,536, the model's bound, not the
board's).

#### How fast each set plays

Each set that runs, 70 s in a window nobody sees (`tools/hidden-play
70 SET --stats --keys SCRIPT --shot FILE`), with sound, at the default
aspect, from a coin into play by its doc's script (start and coin times
moved earlier where the doc's came after 70 s; `daytona2` and
`lemans24` from a kept file set to stand alone), 2026-12-14, on a
laptop. Other builds and tests shared the
machine: a run made while one held the build lock and the load was over
6 was run again when it was quieter, and that run is the one here
(`von2`'s, `lemans24`'s, `skichamp`'s and `bass`'s were made with some
load and not run again). A hidden window is hardly drawn, so pictures
listed is the lister's work, not what a seen window shows.

| Set | Share of the board's speed | Board model a frame | Frames over a frame's time, the longest | Pictures listed a second, ms each (the longest) | Sound board a frame (the longest), times dry | The last picture |
|---|---|---|---|---|---|---|
| `vf3a` | 1.00 | 2.7 ms | 11, 22 ms | 53, 4.3 (516) | 2.5 ms (19), 0 | A fight, stage 1: in play |
| `vf3` | 1.00 | 2.0 ms | 1, 19 ms | 54, 3.1 (597) | 1.8 ms (5), 0 | A fight, stage 1: in play |
| `scudj` | 1.00 | 1.4 ms | 0, 15 ms | 53, 2.6 (49) | 1.7 ms (4), 0 | The race, lap 1 of 4: in play |
| `srally2` | 1.00 | 1.6 ms | 0, 15 ms | 58, 2.1 (30) | 1.9 ms (11), 0 | The first stage at 41 km/h: in play |
| `daytona2` | 1.00 | 3.0 ms | 3, 72 ms | 57, 2.6 (354) | 1.1 ms (4), 1 | The race, lap 1 of 8, at 294 km/h: in play |
| `harley` | 1.00 | 3.0 ms | 14, 26 ms | 57, 4.9 (1,134) | 1.1 ms (24), 0 | Riding the 1st stage: in play |
| `lostwsga` | 1.00 | 2.3 ms | 0, 14 ms | 51, 2.5 (19) | 2.6 ms (22), 0 | CONTINUE and the map (the script fires no shot): out of play |
| `fvipers2` | 1.00 | 2.9 ms | 9, 22 ms | 56, 2.7 (23) | 2.3 ms (22), 0 | A fight, stage 1: in play |
| `vs2` | 1.00 | 3.7 ms | 4, 23 ms | 56, 3.6 (180) | 2.7 ms (10), 0 | A match, Japan against Nigeria: in play |
| `lemans24` | 1.00 | 1.3 ms | 3, 45 ms | 43, 2.0 (10) | 2.0 ms (12), 0 | SELECT TRANSMISSION: not yet in play |
| `dirtdvls` | 1.00 | 1.3 ms | 0, 13 ms | 44, 1.2 (3) | 1.0 ms (2), 0 | Rerun after the fixes below, no picture taken (to frame 4,200: its attract mode and a coin) |
| `ecap` | 1.00 | 2.3 ms | 3, 28 ms | 57, 3.1 (942) | 0.2 ms (2), 0 | Driving to the hospital, health 92: in play |
| `swtrilgy` | 1.00 | 3.5 ms | 48, 70 ms | 52, 5.7 (98) | 2.7 ms (20), 1 | Over the Star Destroyer, shooting: in play |
| `oceanhun` | stopped | | | | | None: killed by the 8G cap at frame 480, twice; fixed since (below) |
| `lamachin` | 1.00 | 1.5 ms | 0, 10 ms | 51, 1.7 (6) | 1.6 ms (5), 0 | Rerun after the fixes below, no picture taken |
| `spikeout` | 1.00 | 3.3 ms | 2, 23 ms | 57, 2.0 (6) | 1.9 ms (4), 0 | A fight, two enemies down: in play |
| `von2` | 0.99 | 1.7 ms | 15, 236 ms | 28, 1.9 (34) | 3.4 ms (67), 2 | Black, with its start-up's `157%`: not in play |
| `magtruck` | 1.00 | 1.8 ms | 4, 65 ms | 47, 1.9 (5) | 1.6 ms (3), 1 | Rerun after the fixes below, no picture taken |
| `skichamp` | 1.00 | 3.4 ms | 9, 29 ms | 44, 4.5 (4,343) | 2.5 ms (12), 0 | READY, area 1: a run's start |
| `bass` | 1.00 | 2.7 ms | 35, 34 ms | 54, 2.8 (97) | 2.3 ms (26), 0 | A cast at the lock: in play |
| `getbass` | 1.00 | 4.4 ms | 99, 59 ms | 54, 4.2 (75) | 5.3 ms (32), 3 | Choosing an area (LODGE, CAPE, INLET): not yet in play |

- *Rerun 2026-12-14, after two fixes:* `dirtdvls`, `magtruck` and
  `lamachin` (rows above, the same scripts, unseen, a load of 1 to 7)
  keep the board's speed. `dirtdvls`'s 23 ms frames were its program
  run by the interpreter: it keeps variables on three pages of its code,
  and the translator gave a page up after 16 writes; it now notes only
  writes over translated words and keeps the blocks whose words are
  unchanged (docs/jit.md, "Code in RAM"). Its long single frames, and
  `magtruck`'s 3.8 s and `lamachin`'s 450 ms, were the board model's
  search for the block device's answer (`unscramble::kept_answer`), a
  byte-by-byte look through the RAM and the program ROM, twice, on each
  call (`magtruck` makes 134 near frame 267: 8 s of `m3-boot`'s time,
  now 0.1 s, with memchr's finder; the same places found, the same
  hashes). The bullets below are of the first runs.
- *Confirmed (by these runs):* all but three keep the board's speed.
  `dirtdvls` loses it in the board model's own time: 2 to 3 ms a frame
  until frame 1,980, then 23 ms a frame, every frame, for some nine
  seconds (its white page and title), then single frames of 350 to
  840 ms now and again; the sound runs dry with them. (Under load it
  had 85 to 114 ms a frame there and reached frame 2,320 of 4,200.)
  What it does there is not known. `magtruck` loses 3.8 s in one
  frame near frame 300 of its start-up, in both runs, and keeps its
  speed after. `lamachin`'s are two frames of 450 ms in play.
- `oceanhun` was killed by the window's 8G memory cap 8 s in (frame
  480), with no picture listed from frame 180. *Found and fixed
  since:* some 30 frames before its warning its scene's memory is not
  a scene, and leads to 32,548 "models" of up to 72 million polygons,
  every one of which was read before any was found to be off the
  screen; `m3-boot`'s single pictures had missed those frames. A list
  now reads at most `draw::MOST_PARSED` polygons (2,097,152) out of
  models, and the model ROM's kept between lists start again past as
  many: those frames list in about a second under 1.5 GB, and the
  window ran 70 s at 0.98 of the board's speed (`--stats`, unseen,
  while a `make check` ran) into its first stage.
- A list of 0.5 to 4.3 s (`vf3a`, `vf3`, `harley`, `ecap`,
  `skichamp`) does not hold the game, which goes on while the lister
  works; that each is a start-up test's scene, as `vf3a`'s above, is
  *unconfirmed*.
- `getbass` took a coin and start to its area select (its doc has its
  attract mode only); and its sound board takes twice the
  others' time (5.3 ms a frame).
- Under load (the first runs) the board model's time went up to two
  and a half times as much, and `daytona2`, `spikeout` and `lamachin`
  then fell to 0.92 to 0.97 of the speed with the sound dry 22 to 49
  times.

#### Keys, mouse and gamepad

Every control `model3::controls` gives a game has a key (or the mouse)
and a gamepad's input (`bindings` in `remodel-play-m3.rs`, by family,
keeping those of the controls a game has; its tests fail while any
game's control has none, or while a key, a button or a way of a stick
works two of a game's controls). The keys are the first player's; every
gamepad is player 1's until players are set on the Players page (as on
Model 2, since 2026-12-20; before, the first gamepad was player 1's and any
other player 2's). *Not yet checked:*
nobody has played the bindings added on 2026-12-14 (`spikeout`'s,
`oceanhun`'s, `von2`'s, `skichamp`'s, `magtruck`'s, `bass`'s and
`swtrilgy`'s) by hand; the games came up unseen with them in, worked
by script. Which way the bass rod's, the yoke's and the
skis' dials turn for a key is a guess (left and up the lower value).

Every game, and the window's own:

| Key | Pad | Does |
|---|---|---|
| C, 5 | Select (both pads: one coin chute) | Coin |
| Enter, 1; 2 | Start (a pad set as player 2: player 2's) | Start, player 2's start |
| F1, F2 | (none) | Service, test |
| F5, F9, Esc | | Quick save, quick load, quit |

Each family's (the pad's buttons as on an Xbox pad: A South, B East, X
West, Y North; LB and RB the shoulders, LT and RT the triggers):

| Games | Keys and mouse | Gamepad |
|---|---|---|
| `vf3a`, `fvipers2` | Arrows; X punch, V kick, Z guard, A escape (`vf3`) | D-pad or left stick; A punch, B kick, X guard, Y escape |
| `vs2` | Arrows; Z short pass, X long pass, V shoot | D-pad or left stick; A short pass, B shoot, X long pass |
| `spikeout` | Arrows; X beat, V charge, Z jump, A shift | D-pad or left stick; A beat, B charge, X jump, Y shift |
| `scud`, `daytona2`, `srally2`, `harley`, `lemans24`, `dirtdvls`, `eca` | Left and right the wheel, up the accelerator, down the brake; A S D F views 1 to 4; Q and W the gear lever a place down and up (it starts in neutral), or shift down and up; Space the handbrake (`harley`: the rear brake); M `harley`'s music | Left stick the wheel, RT the accelerator, LT the brake; A B X Y views 1 to 4, B the handbrake or rear brake, X the music; LB and RB the gears or shifts |
| `lostwsga`, `lamachin` | The mouse aims, its left button the trigger, its right the shot off the screen (`lostwsga`'s reload) | Left stick aims; A trigger, B reload |
| `oceanhun`, `oceanhuna` | The mouse aims the mount (the sight follows the pointer: its dials' curve, `docs/games/oceanhun.md`, "Controls"), its left and right buttons (or Z and X) the left and right shots | Left stick aims; LT or X the left shot, RT or B the right; a second pad player 2's mount |
| `von2` | Left lever W A S D, Q its shot, E its turbo; right lever the arrows, `.` its shot, `/` its turbo (as Model 2's `von`) | Left lever the left stick or d-pad, LB or X its shot, LT or A its turbo; right lever the right stick, RB or B its shot, RT or Y its turbo |
| `skichamp` | Left and right lean the skis (the inclining and the swing together, as Model 2's `skisuprg`), Z and X the left and right pole, Q and W select 1 and 2 (start is select 3) | Left stick leans the skis; LT or LB the left pole, RT or RB the right; X and Y select 1 and 2 |
| `magtruck` | Up the lever (held is pushed: pump it by pressing again), Space the foot pedal | RT or the left stick up the lever, A the pedal; a pad set as player 2 the right player's |
| `bass`, `getbass`, `bassdx` | Arrows the rod (up raises it: raise it sharply as a bass bites to set the hook), W A S D the panel's stick, Space reels (held: a steady pace), X casts, Z selects | Left stick the rod (up raises it), right stick the panel's stick, RT reels (how far: how fast), A casts, B selects |
| `swtrilgy` | Arrows the yoke's lever, X or Space FIRE0, Z FIRE1, A and S EVENT0 and EVENT1 | Left stick the lever; A or RT FIRE0, B or LT FIRE1, X EVENT0, Y EVENT1 |

A wheel or a dial on a stick takes all of its way; a switch or a pedal
on one its half (the stick pushed past half way holds a switch). The
dial values a control's travel spans are the game's own: the ranges its
input test prints (`srally2`), or for `eca` its calibration's (wheel
`0x40` to `0xC0`, pedals `0x40` to `0xC0`: docs/games/eca.md,
"Controls"), so the whole travel is used.

A wheel, pedals, a shifter or any other named device plays as over a
Model 2 game, from the same set-up (docs/play.md, "Wheels, pedals and
other devices"): each title's kind of cabinet is its cabinet's
(`scud`, `daytona2`, `srally2`, `lemans24`, `dirtdvls` and `eca`
driving, `harley` a handlebar), and a wheel set up for that kind on
either board is under its bindings. A device's axis on the wheel or a
pedal is its position over the control's whole travel (above), past its
calibration and the wheel tuning; the racers' accelerator and brake are
analogs on the triggers as `daytona`'s gas and brake; `daytona2`,
`scud` and `srally2` take an H shifter's Gear 1 to 4 and Neutral, which
put the lever (its four switches) where they say. A device's buttons on
a pedal that is a button of the manifest (`harley`'s rear brake) are
held as keys are; an axis there is how far it is pressed. No real wheel
has been tried; a virtual one reaches `daytona2` (`make named-device-test`).

### Wider pictures

Not the board's: an enhancement. `m3-play` draws the picture as wide as
its window, from the board's 4:3 to 32:9 (`--aspect fit`, the default;
`--aspect 16:9` for that width whatever the window, `--aspect 4:3` for
the board's own), and `m3-boot --gpu FILE --gpu-wide N` draws one `N`
points wider on each side (83 for 16:9).

- **The 3D views.** A view as wide as the screen is made wider at the
  same scale (`scene::View::widened`): its rectangle goes to the new
  edges and its centre and angle across are worked out again for them,
  so the middle of the picture is drawn as before and more of the scene
  shows at the sides. Any other view keeps its size and its place
  beside the middle. The games send the board whole models with no
  regard to the screen's edges, as far as seven of them show
  (`daytona2`, `srally2`, `scudj`, `vf3a`, `harley`, `lostwsga`,
  `fvipers2`): the sides have their scenery, the cars and the
  people, and nothing comes into being at the old edge.
  `vs2` leaves out the parts of its stands that are beside the 4:3
  screen, so they came and went there; while the picture is wider, and
  no recording is made or played, two words of its program are changed
  so that it sends them (`romset::games::m3_wide`, `Machine::widen`;
  docs/games/vs2.md, "Wide views: the stands"). They are put back before
  a state is saved, and nothing is changed at 4:3.
- **Panels laid over the screen.** A polygon square to the eye that
  goes from one side of the screen to the other (`lostwsga`'s black
  bars, fades) is drawn out to the new edges (`draw::to_the_edges`).
- **The 2D layers** are the screen's, and the board has nothing past
  them, so the sides are made up a line at a time from the screen's
  edge (`tiles::Device::layers_widened`): in front, eight points of
  one colour there (a bar, a fade) go on as that colour; a layer behind the
  3D picture goes on as its map does, to the end of the picture in it
  and mirrored from there. A picture that ends at the screen's edge goes
  to black within 24 points of it, its lines of one colour too (unless
  both sides are such all the way down), since it may have writing of its own, which
  came round backwards at 21:9: the title and the roster of `vs2`,
  `lostwsga`'s title and rankings, `srally2`'s name entry. *Checked*
  (2027-01-02, the attract modes of 17 sets, a picture a second at 21:9
  before and after: only `lostwsga`'s pages and `vs2`'s changed). Until later that day
  each side went by itself, and `bass`'s area select was black on the left
  and yellow on the right. A page whose sides are all of one colour and
  which stands still goes on as that colour alone: `eca`'s logo, whose
  map joins up with itself, came round again beside it. What is in front of
  the 3D picture, writing and dials, is not carried on.
  A page drawn for the 4:3 screen (solid in front all the way down one
  side, not in plain colours alone: `tiles::page`) has black on both
  sides instead, over the 3D picture too: `vf3a`'s character select has
  its one wooden board in pieces on three layers, one behind the 3D
  picture, and its card for the next fight has the stage's 3D going on
  behind it. *Checked* (`vf3d`, `fvipers2` and `srally2` at 21:9, 2027-01-02:
  a picture every 50 to 70 frames from the start).
- **A sky that goes round** (`sky`). `vf3a` and its versions have
  paintings behind some stages wider than the map (most are 124 tiles
  of 8 points round, one 496, and 35 to 48 high), and write the part the camera looks at
  into layer 3's map each frame (`vf3d`'s code at `0x5D12C`), so that the
  map has next to nothing past the screen: mirrored, the sides of the sky
  ran against the middle as the camera turned. The whole painting is in the
  data ROM. The routine is found by its instructions, which name its
  tables; where in the painting the map is, by comparing the two; and the
  sides are the painting's. A stage with no painting, or a map that is no
  part of it, is as above. *Checked* (`vf3d` at 21:9, 2027-01-02): the
  attract mode, and the arcade mode's stages 1, 3, 5, 6 and 8 played with
  player 1's health held; `vf3tb`'s attract mode. *Not checked:* `vf3` and
  `vf3a` (no ROMs here), and a sky seen only in two-player games.
  *Stage 6 (Aoi's: snow, a green stream, a bamboo fence) has no painting*
  (`vf3d`, 2027-01-02, loaded by holding `0x10607C` at 6 over the choice of
  fighter): the painting's number is -1, layer 3 is filled with opaque black
  and no model is drawn there, so its night sky is black with snow falling.
  Not compared with a cabinet.
- **The HUD at the edges** (the player's HUD position, `--hud edges`,
  the Screen page's row; `m3-boot --gpu FILE --gpu-hud edges`): for the
  titles whose data names their HUD (`romset`'s `WIDE_HUDS`: the racers
  `daytona2`, `scud`, `srally2`, `lemans24`, the fighter `fvipers2`
  (all 2D, `NO_3D`), and their clones; the others stay in the middle,
  below), the HUD
  goes to the wide picture's edges as a Model 2 game's does, by the same
  code (the `hud` crate: elements, joining rules, thirds). The 2D HUD
  is what the 2D layers in front of the 3D picture hold
  (`tiles::Device::in_front`), found as Model 2's tile chip's
  high-priority cells are; each element goes to the edge of its third,
  point by point (`tiles::Device::widened_with`). The 3D parts of the
  HUD are views over the scene from the layer the data names: one
  narrower than the screen (a needle, a radar, `POSITION`'s digits) is a
  gauge, which goes whole with the element under it, and the 2D marks
  that lie in it go with it (`hud::with_gauges`: `scud`'s tacho has a
  `0` by the left third's edge); the models of a view as wide as the
  screen (`daytona2`'s map) each go with the element they lie on, else
  by their own third. Three rules are Model 3's own, each for something
  Model 2 has not got:
  - only over the race (`WideHud::race`, models drawn in the layers the
    race's views use): the racers' menus, title, course select, results
    and name entry (`fvipers2`'s round card, replays, select screen and
    continue) are pages for the 4:3 screen drawn over 3D, whose
    parts would part and move as they come and go; Model 2 moves its HUD
    whenever there is 3D;
  - what a layer slides across by line (`SCROLL_BY_LINE`, a line's scroll
    other than the layer's: `ROLLING START` in `daytona2` and `scud`)
    stays in the middle, so it does not jump from third to third as it
    goes, and fades out over the last 20 points inside the board's
    edges (`tiles::SLIDE_FADE`), not cut there and not carried on as a
    bar (`tiles::Device::sliding`). Model 2 needs no fade: its sliding
    pieces are read on past the screen's sides from its tile planes;
    the board's layer here would show its other end coming round;
  - the gauges, above.

  The other ready titles stay in the middle, each for a reason in its
  docs ("Wide views: the HUD", 2026-12-31, by running them): `harley`
  (a stage banner holds its counters in the middle, then they jump);
  `vf3a` (the match's opening portrait holds the time in the middle,
  then it jumps); `eca` (the red copy of the HUD when the patient is
  lost is one element, so the health and distance jump back); `bass`
  (the `HIT BONUS` banner, as `harley`'s); `lostwsga` (its sights and
  its 3D HUD are models of one view: moved, a sight leaves what it aims
  at; kept, the shells part from the score); `skichamp` (the course map
  and the skiers' place tags likewise, and the map comes and goes);
  `swtrilgy` (the shield joins a message box under it and jumps as
  messages come and go); `vs2` (a player tag at the picture's edge goes
  to the wide edge); `oceanhun` (its HUD is a line across the bottom,
  kept in the middle by the shared rules: nothing would move but a
  subtitle).

  *Checked* (each title's docs, "Wide views: the HUD"): every 30th
  picture of each play-through at 16:9, 21:9 and 32:9, and frame by
  frame at the race's start and end; `m3-play` with `--hud edges` and
  `--hud center` (`daytona2`'s race, a shot each). Linked (2026-12-31,
  *run*; docs/model3-link.md, "The clones"): two cabinets of `scud`,
  `scuda`, `scudplus`, `scudplusa` and `dayto2pe` racing each other
  (`m3-link-run --shots-wide 186 --gpu-hud edges`, each node's picture
  drawn as `--frames-wide` draws it), every 30th frame through the race
  at 21:9 and frame by frame at its start and end: the HUD goes to the
  edges on both nodes as on the single parent, the clones' (their
  title's `WIDE_HUDS` line, `title_of`) the same as the parents', and a
  mixed `scudplus` and `scudplusa` pair the same; the linked run's HUD is
  the single machine's code, nothing in it is the link's. *Not checked:*
  the later courses and stages, `m3-play`'s window on a linked session.

  *Decided (2026-12-31):*
  1. `harley`: its HUD stays in the middle. With it at the edges, each
     stage's start banner (`1st STAGE`) would pull the distance, time
     and points into the middle by the shared rule that keeps labels
     with a wide line, and they would jump to the edges in one frame
     when it goes. The data line is in a comment in `WIDE_HUDS`.
  2. Only over the race: the racers' menus, title, course select,
     results and name entry stay in the middle, where Model 2 moves its
     HUD whenever there is 3D. A stated difference between the boards
     (above).
  3. A line that slides across (`ROLLING START`) stays in the middle
     and fades out at the board's 4:3 edges (above), not cut there;
     carried on across the wide picture it would show the other end of
     the layer's map coming round. *Run* (2026-12-31, `daytona2` and
     `scud`, frame by frame at 16:9, 21:9 and 32:9, the HUD at the
     edges and in the middle).
  4. `srally2`'s first race frame (2,489): the race's 2D layers over the
     frame before's empty 3D (half black at 4:3 too), so for that frame
     the HUD is in the middle; from the next it is at the edges. The
     same in the `scud` sets' linked race (2026-12-31, *run*, the
     parent and the clones alike, so not the link's or a clone's): its
     first race frame (3,658 on the beginner's course) is the 2D HUD
     over a black 3D picture, in the middle; and as it ends (the time-up
     in `scud` and `scuda`, frames 8,014 and 8,015; the finish in
     `scudplus` and `scudplusa`, 9,899 and 9,900) the game takes the
     tacho, its needle and `POSITION`'s box (the layer 3 views) away two
     frames before the 2D HUD (as the board draws it at 4:3: the 2D HUD
     with no dial). `daytona2`'s does not: its HUD leaves from the edges.
     *Decided (2026-12-31): the race's end is held.* The race
     stays on after its scene goes while the 2D in front draws in no
     8-point cell it left bare in the race's last picture, and draws in
     one at least (`model3::hud_edges::Race`): the `scud` sets' last two
     frames keep their HUD at the edges, and `RESULT`, which draws in new
     cells, is in the middle from its first frame (*run*: `scud` linked,
     frames 8,013 to 8,017 at 21:9; a hold of a fixed three frames was
     tried first and spread `RESULT`'s first frame to the edges). The
     start's frame is left as it is: its HUD comes before its scene,
     which only the picture after could tell (a frame of lag).
  5. Each racer's HUD goes by its own layout: the tacho stays in the
     middle in `daytona2`, `srally2`'s dial goes to the bottom left,
     `lemans24`'s speedometer to the bottom right. Not made the same
     across the games.
  6. The titles left in the middle (above) stay there: `vf3a`, `eca`,
     `lostwsga`, `skichamp`, `vs2`, `bass`, `swtrilgy`, `oceanhun`. No
     per-game data to tell a sight or tag from the HUD, and no change
     to the shared rules.
  7. `fvipers2`'s HUD stays as one element at the top, as Model 2's
     `vf2`'s does, so only `STAGE 1` and the time move; a versus match
     was not played.
- *Checked:* the middle of a wider picture is the same as the board's
  picture (`m3-boot --gpu`, which compares the GPU's picture with the
  software's, compares that part), but for a sliding line's fade at its
  sides, and the window keeps the game's
  speed at 4:3, 16:9 and 21:9 (`daytona2`'s race, 70 s each, unseen).
- *Not checked:* every scene of every game. A game that leaves out what
  it judges off the screen would show gaps at the sides; none has yet.
  The gun reaches across the board's picture only: beside it, it
  points at the picture's edge.

### Smooth motion

Not the board's: an enhancement, the Model 2 player's (docs/play.md,
"Smooth motion"; `docs/hw/geometrizer.md`, "Smooth motion"). On a display
faster than the board, the refreshes between two pictures show the 3D
scene part way from the picture before to the newest, never past it.
Code: `model3::smooth`, the shared matching and blending in the `motion`
crate (`crates/motion`, also Model 2's), the player's side in
`crates/play/src/m3.rs`.

- **What is recorded.** The lister walks each scene as it lists it
  (`scene::each_reached`): every model placed, with the view and the
  node that led to it, its placing (the 3x3 part and the translation,
  composed with the view's eye matrix) and its parsed polygons, kept
  for the next picture (`draw::list_taken`, `Taken`). Nothing goes back
  into the board model: with it off, the lister lists as before, and
  the lists are the same either way (`m3-boot --list-each 0` on `vf3a`:
  hash `4caabde54bad5a79` before and after the change).
- **Matching** (`smooth::Recorder`). A placing is keyed by its view and
  model address. One reached from the same view, node and model as in
  the picture before (the k-th time, for a node that places one model
  more than once) is that picture's same object, and is offered to the
  matching first (`Plan::hinted`), taken if it moved by at most a fifth
  of its distance from the eye; the rest are matched by Model 2's rules
  (the same key, near in the list and in place, or another key nearby
  and turned the same way: a pose that is a model of its own). Matching
  by place alone, as Model 2 does, cost a median 7 ms a picture in
  `srally2` and `daytona2`, where hundreds of placings share a model
  (trees, crowds, track pieces); with the nodes first it is under 1 ms.
- **Blending.** As on Model 2: rotation by quaternion on the short arc,
  scale and translation in a straight line, a turn of over 2 radians or
  a mirror switching at the halfway point; anything unmatched (what
  appeared, what jumped) is drawn at the newest picture's place, and
  models are not blended (a part in a new pose shows the new pose
  throughout). A picture where half the matched placings turned or
  moved far is a camera cut, and nothing is blended. The texture moves
  and the 2D layers stay the newest picture's.
- **Time.** A picture's frame is due at the refresh that made it due,
  or at its place on the board's clock; an in-between at t = (now - due)
  / (the frames since the picture before x a board frame). A picture of
  the same frame as the one before (`daytona2` sends two now and then)
  counts as one frame. Over 4 frames between two pictures, a load, a
  reset or a run-ahead change (the player's `loads`) blends nothing.

*Measured* (`make m3-smooth`: `m3-boot --between 0.5 --list-each 2`
over each set's play-through script, every picture listed as the player
lists it and its in-between made and drawn at 2 points a pixel;
2026-12-18, one NVIDIA laptop GPU):

| | `vf3a` (7000 frames) | `srally2` (6000) | `daytona2` (6000) |
|---|---|---|---|
| Models placed a picture | ~730 | ~830 | ~1250 |
| Reached from the same node as the picture before | 98.4% | 96.9% | 95.1% |
| Matched | 98.1% | 99.8% | 99.2% |
| Camera cuts | 11 | 4 | 3 |
| Recording a picture, median / p99 | 0.38 / 1.77 ms | 0.40 / 0.58 ms | 0.87 / 7.37 ms |
| An in-between's list, median / p99 | 1.24 / 2.90 ms | 0.27 / 2.09 ms | 1.75 / 4.71 ms |
| Its draw on the GPU, the call / to the GPU's end (median) | 1.85 / 5.41 ms | 1.63 / 6.07 ms (4500 frames) | 3.58 / 9.23 ms |
| The picture's own list, median | 1.64 ms | 0.49 ms | 1.93 ms |
| Polygons that moved: apart from both ends / between them | 99.9% / 99.9% | 99.4% / 99.6% | 98.4% / 99.6% |

`make m3-smooth` itself (4500 frames each) passes with 99.9% / 99.9%,
99.3% / 99.6% and 98.9% / 99.6%; 96-98% of the models reached from the
same node as the picture before, 97-99.8% matched. `daytona2` sends
about a quarter of its pictures twice, the second the same as the
first: nothing to blend there.

The nodes hold: in all three, models are placed by the same nodes from
picture to picture but for the ones that come and go (a new camera, a
car out of view, a menu), so a node's address is a stable key on the
Model 3 board as the model address is on Model 2. The recording runs on
the lister's thread, the in-between's list and draw on the window's,
each refresh. `m3-boot --between-shots DIR` wrote in-betweens beside
their two ends: in `daytona2`'s race they differ from both ends (about
720,000 pixels from each, 730,000 between the ends: the car and the
track part way). *Not confirmed:* in the player on a display over 60 Hz
(this machine's is 60 Hz, where none are drawn, and a hidden window
draws nothing); a game whose nodes are made afresh each frame would
fall back to matching by place, at Model 2's cost.

### The sound board (run)

The chips in sockets 21, 22 and 24 are the sound board's. Socket 21
(512 KB; `scudj`'s is 256 KB) is a 68000's program, each word low byte
first in the file: its first words are a stack pointer of `0x2000` and a
start address of `0x0060_0120`, and its vectors point into
`0x0060_0000`, which is where Model 2's sound board has its program
(`docs/hw/sound.md`). So `vf3a`'s program was run on Model 2's sound
board model (a 68000 and an SCSP), and it went as far as a test of
memory at `0x20_0000` and of registers at `0x30_0400`, which that board
does not have. With a second SCSP there (its RAM at `0x20_0000`, its
registers at `0x30_0000`, as the first's are at 0 and `0x10_0000`) the
program runs without touching anything unknown: it loads both chips'
effect programs, sets both volumes to 15, writes the latch at
`0x40_0001` and reads the sample ROMs at `0x80_0000`.

`sound::m3_board` is that board, and `remodel m3-sound SET` runs a
set's program on it. `m3-boot --sent-log FILE` writes the bytes the
game sent to its serial port with the frames they were sent in, and
`m3-sound --sent-log FILE --wav FILE` replays them:

```
make m3-boot SET=vf3a M3_STEPS=4200000000 M3_ARGS="--sent-log out/scratch/vf3a.tx"
make m3-sound SET=vf3a M3_ARGS="--sent-log out/scratch/vf3a.tx --wav out/scratch/vf3a.wav"
```

For `vf3a`'s attract mode (2,500 frames, 58 commands) the program keys
on 355 voices of the first SCSP and 365 of the second, and the WAV has
sound in it from 19.4 seconds on, which is frame 1,165, where the
demonstration fight starts. Four of the first SCSP's voices loop
buffers of 8,192 samples at `0x6_8000` to `0x6_E000` while the 68000
reads the sample ROMs ten million times: music streamed from the ROM
into the SCSP's RAM. The sound has the smoothness of music and not of
noise (measured, not heard): **nobody has listened to it yet**.

Taken from Model 2's board or guessed, all unconfirmed: the 68000's
clock (11.2896 MHz), that the main board's bytes are MIDI at 31.25
kbaud into the first SCSP's MIDI input (the program does answer them
there), that the two chips' outputs are simply added, and the sample
ROMs' byte order (as the program's).

**The latch's bit 4 chooses a bank of samples** (run, and from the
programs and the chips). Thirteen sets have sample chips in sockets 23
and 25 as well as 22 and 24 (`harley`, `daytona2`, `dayto2pe`, `eca`,
`lamachin`, `magtruck`, `oceanhun`, `spikeout`, `spikeofe`, `von2`,
`von254g` all four; `dirtdvls` and `dirtdvlsa` 22, 23 and 24), all
4 MB, which the 68000's window at `0x80_0000` (8 MB, to the top of its
space) cannot all show at once. The programs' own code says how they
are reached. Every place that copies samples (`harley`'s `0x600ECA`,
`0x601D6C`, `0x601F1C`, `0x602212`, `0x6023C2`, `0x602946`; `vf3a`'s
program writes the latch only as it starts and from its timer) writes the latch at `0x40_0001` first, with:

- bits 0 to 3 a pattern that the timer's routine (`0x6006B0`) turns
  round once a tick (lights, at a guess: unconfirmed), kept at `0xEF9`;
- bits 5 to 7 a constant byte of the program, at `0x60_8068`: `0x20`
  in `vf3a`, `srally2`, `harley`, `daytona2`; `0xE0` in `scud`,
  `spikeout`, `dirtdvls`, `eca`, `lamachin`, `magtruck`, `oceanhun`,
  `von2`. What they do is not known (they do not follow the number of
  chips);
- bit 4 from the top byte of the 32-bit address of the samples being
  copied (whose low 24 bits are the address read), which is `0x10` or
  0. The timer's routine writes the latch again with the last full byte
  (kept at `0xC3B`) and its new low bits, so bit 4 stays as the copy
  left it.

With bit 4 clear the window is socket 22 (`0x80_0000`) then 24
(`0xC0_0000`), as before; with it set, 23 then 25. *Confirmed* by
where the samples' starts are. The chips put a run of zero bytes before
each sample, so a start address has zeros before it and data after it
in the right chip:

- In runs replayed with `m3-sound --banks` (`harley`, a coin and a ride,
  4,800 frames; `spikeout`, a coin and a stage, 3,490; `dirtdvls`, a
  coin and a race, 6,000), the streams that began with bit 4 set began
  in 23 or 25 after 26 to 32 zero bytes of the 32 before them for 9 of
  10, and after 0 to 11 in 22 or 24 for all 10 (the tenth, `harley`'s
  `0xA5_5494`, has a sample there in 23 that rises from zero:
  `00 00 00 00 00 00 01 01 ...`; in 22 the middle of a wave). The
  streams begun with bit 4 clear show the zeros in 22 or 24 (67 of 95).
  Reads with bit 4 set reached both halves (`harley` `0xA5`, `0xA6` and
  `0xEB`xxxx; `spikeout` `0x94` to `0xAC` and `0xED`; `dirtdvls`
  `0x8E`xxxx only, its 23 ending at `0x30_84A2` and having no 25).
- In the programs: of the longwords that read as an address in the
  window with a top byte of `0x10`, those with 16 zero bytes before
  them and data after them are 9 to 113 a set in 23 or 25 (`harley` 9
  of 81, `daytona2` 64 of 295, `spikeout` 72 of 403, `eca` 70 of 481,
  `magtruck` 113 of 432, `dirtdvls` 25 of 95, and so on for all twelve)
  and 0 to 2 in 22 or 24.
- The chips' fill: 22 and 23 have data to their ends, 24 and 25 end in
  `0xFF` (`harley`'s 25 at `0x3B_BE88`, below every read with bit 4
  set): two banks each of a first chip filled and a second one part.

`rom::sound` puts 23 and 25 at 8 MB on in the samples (`0xFF` between
chips, nothing after the last), and `m3_board` reads there with bit 4
set; a read past the samples is nothing, as before. Sets with only 22
and 24 never set the bit, and play as they did, to the byte (`vf3a`,
`scudj`, `srally2` replayed the same; `daytona2` too, which did not set
it in 12,000 frames, two races, though its program has such addresses).
The latch was in the sound board's saved state already, so a state
carries the bank (a unit test copies on in the second bank after a
load). Replayed over the same logs, the WAVs differ only where bit-4
streams play: `harley` 8.0 of its 83 s (6.2 to 10.9 s, and eight
stretches from 57.9 s on), `spikeout` 7.0 of 61 s (from 20.9 s),
`dirtdvls` 6.1 of 103 s (from 87.8 s). *Not yet checked:* any of it by
ear; what bits 0 to 3 and 5 to 7 do.

**Why `oceanhun` and `skichamp` are quiet: their own levels**
(2026-12-15, by running them and from their programs). `m3-sound
--slots S` prints, every S seconds, each chip's sounding slots with the
words that decide how loud they are: the total level (TL, 0.375 dB a
step down), the direct send (DISDL, 7 for all of it and 6 dB less a
step down), the effect input (ISEL/IMXL) and the effect output level
(EFSDL). Over the play-throughs' commands (`make m3-playthrough`, the
same as the triage's), the program sets, at a time with music and
effects playing:

| Set | Whole run, RMS of 32,767 (dBFS) | Total level of most slots | Direct send | Effects | Chips keyed |
|---|---|---|---|---|---|
| `vf3a` | 1,081 (-29.6) | `0x1A`-`0x26` | 4-6 | sent to, and out of, both chips' DSPs | both |
| `spikeout` | 2,091 (-23.9) | `0x01`-`0x08` | 3-4 | yes | both |
| `eca` | 955 (-30.7) | `0x09`-`0x20` | 3 | yes | the second only (3,424 key-ons) |
| `skichamp` | 196 (-44.4) | `0x35`-`0x48` | 3 | yes, a little | both |
| `oceanhun` | 106 (-49.8) | `0x21`-`0x5C`, most `0x44` | 2-3 | none: its effect program is never loaded (its table at `0x60_8000` is empty) and IMXL is 0 everywhere | the first only (3,314 key-ons) |

A sample at full scale through a slot of `oceanhun`'s comes out 55 dB
down (TL `0x44`, 25.5 dB, and DISDL 2, 30 dB); through one of
`vf3a`'s, some 22. The samples themselves are at full scale (the peak,
1,409, is what thirty such slots at once give), and `oceanhun` keys up
to thirty slots of its first chip at a time. The levels are the
program's own: its newer driver (the one `eca`, `spikeout`,
`oceanhun` and `skichamp` share: `0x60_8068` is `0xE0`) adds an offset
to every slot's DISDL (`0xC04`, kept over a reset; command `0x0D` on a
channel other than 0, `0x39` to `0x47` for -7 to +7) and scales every
part's volume by a master volume (command 1, `0x7F` for all of it);
`oceanhun` sends `A0 01 7F` (all of it) and no `0x0D`, `skichamp`
neither, and nothing else either sends changes a level. Which chip a
part plays on is the song's (bit 5 of a part's flags: the second); a
chip that plays nothing is a game whose songs name only the other, as
`eca`'s name only the second. So nothing missing in the board model
was found: the two are quiet by their data. The master volume
registers are 15 on both chips, as in every set; the effect DSP adds
little where it is used (without it `skichamp` is 161 RMS where it is
196, `eca` 892 where 955). *Unconfirmed:* that a real cabinet sounds
as quiet (its amplifier's gain is the operator's); nobody has listened.

*Looked at again (2026-12-29), the board model ruled out piece by piece*
(by running them and from their programs). The play-throughs were run
again (`make m3-playthrough`) and replayed through `m3-sound`, the
ready titles alongside, measured the same way (RMS of 32,767 over the
whole run and over 15 s stretches; `scud` and `daytona2` with their
music boards, the sound board alone in brackets):

| Set | Whole run (dBFS) | 15 s stretches | Peak |
|---|---|---|---|
| `daytona2` | -23.8 (sound board alone -33.1) | -28.5 to -22.1 | 19,994 |
| `scud` (`scudj`) | -25.6 (sound board alone -30.6) | -40.2 to -22.4 | 15,580 |
| `vf3a` | -29.9 | -32.5 to -26.3 | 12,314 |
| `skichamp` | -44.5 | -46.6 to -42.0 | 2,136 |
| `oceanhun` | -49.8 | -66.7 to -46.9 | 1,409 |

- **The driver is `eca`'s.** `oceanhun`'s sound program and `eca`'s
  are the same byte for byte in their first 32 KB, the driver (both
  `Ver3.6.3 98 6/23`); they differ from `0x60_8000` on, the data.
  `eca` plays at -30.7 dBFS on the same model. `skichamp`'s driver is
  `Ver3.5.9`, `vf3a`'s `Ver3.2.4`. So the 68000, the link and the
  SCSPs' model run the same code for `oceanhun` as for a set that is
  not quiet; what differs is what the data asks for.
- **Where a voice's levels come from** (`oceanhun`'s addresses; the
  slot writes logged by instruction over the replay). At a key-on the
  total level is written at `0x60_0CA6`: the product of a byte from a
  table in the data (the pointer at `0x60_8028`, indexed by the note's
  velocity) and the part's volume, shifted down 8, inverted and halved
  (`0xFF` by `0xFF` is TL 0). The direct send is written at
  `0x60_114C`: the top three bits of the voice's byte plus the offset
  at `0xC04`, held to 0-7. Over the replay `oceanhun`'s key-ons wrote
  TL `0x15` to `0x77` and DISDL 2 to 4 (most 2), `skichamp`'s DISDL 3
  to 4, `vf3a`'s TL from `0x08` and DISDL 4 to 6. The offset at `0xC04`
  stayed 0 in all three: only `An 0D` on a channel other than 0 sets
  it, and no game sent one (`A0 0D` sets the chips' master volume
  instead).
- **The part master is not the gap.** A table in the data (the pointer
  at `0x60_8014`, read at `0x60_2D38`) gives each scene a master for
  the parts (`0xEE9`, its byte doubled and one added) and the effect
  program for each chip. `oceanhun`'s four scenes have masters `0x5F`
  to `0x6E` and no effect program on either chip; `vf3a`'s 35 have
  `0x4F` to `0x6E` with effects; `eca`'s `0x6F` to `0x7D`. The master
  read `0xBF` all through `oceanhun`'s replay, `0xAB` to `0xDD` in
  `vf3a`'s.
- **Nothing is lost on the way.** Every byte sent reached the program
  (`oceanhun` 1,342, `skichamp` 4,639, none dropped from the FIFO);
  `oceanhun` sends `A0 00`, `01`, `03` (a fade), `10` to `13` only.
  `skichamp`'s program sends MIDI notes out (21,408 bytes, `99 nn vv`:
  note-ons on channel 10; `oceanhun`, `vf3a`, `scudj` and `daytona2`
  none), which its code plays on its own chips as well
  (`docs/games/skichamp.md`); nothing of a level is in them.
- **No setting, board or amplifier is missed.** Neither set has a
  music board's chips or a second sound program. Neither test menu has
  a sound level: `skichamp`'s `VOLUME SETTING` is the foot
  controller's potentiometers (`SWING` and `INCLINING`, max, min and
  neutral), and `oceanhun`'s has only `ADVERTISE SOUND`. Neither main
  program writes anything outside the model's map that the ready
  titles do not also write (`m3-boot`'s report).

So the two are quiet by their data, 15 to 20 dB under the ready titles:
`oceanhun` by its voices' total levels and direct sends and no effects,
`skichamp` by its total levels. The model plays what the programs ask
for.

*The level each set plays at (2026-12-29, decided):*
as Model 2's games have one (`Game::volume_db`, the cabinet's volume
knob stood in for), each Model 3 title has a level of its own in its
entry (`romset::catalogue::Entry::volume_db`, set in
`romset::games::model3`, a version taking its title's): `oceanhun`
+20 dB, `skichamp` +15, every other set 0. It is added in the boards'
own mix (`model3::audio::Sound`) to both the sound board's and the
music board's levels by the same step as Model 2's
(`sound::mix_gains`), so the player, the launcher's preview, link play
and `m3-sound` all have it, and the player's Volume (Sound page,
`--sound-db`) moves the result as before. Measured with `m3-sound`
over the bytes the sets sent (RMS of 32,767, the WAV `m3-sound`
writes):

| Set | Run | Before (dBFS) | After | Peak before | Peak after |
|---|---|---|---|---|---|
| `oceanhun` | play-through (12,000 frames) | -49.8 | -29.8 | 1,409 | 14,090 |
| `oceanhun` | attract, 60 s from power-on | -51.4 | -31.4 | 982 | 9,820 |
| `skichamp` | play-through (10,000 frames) | -44.4 | -29.4 | 2,136 | 12,012 |
| `skichamp` | attract, 60 s from power-on | -47.4 | -32.4 | 1,397 | 7,856 |
| `vf3a` | attract, 60 s (unchanged) | -27.8 | -27.8 | 11,888 | 11,888 |
| `scudj` | attract, 60 s, with its music board (unchanged) | -30.7 | -30.7 | 7,474 | 7,474 |

Nothing clips (no sample at full scale; the loudest, `oceanhun`'s
play-through, 7.3 dB under it). *Unconfirmed:* the figures are measured
levels, not listened to, and not against a cabinet.

### The music board (run)

`scud`'s family, `srally2`, `daytona2` and `dayto2pe` have a second
sound board: one that plays MPEG music from chips of its own. The sets
gave it away by five chips no other set has: a program of 128 KB in a
second socket 2 and four chips of 2 or 4 MB in 57 to 60, or (`daytona2`)
all five named by `ic` number (2, then 18, 20, 22 and 24). Their
programs say what they are, and they are the two boards Model 2 has:

| Sets | Its program's own words | Board |
|---|---|---|
| `scud`, `scuda`, `scudj` (and `scudplus`, `scudplusa` with `scud`'s) | `MPEG SOUND DRIVER Z80 VERSION 0.22 - 96/07/24` | the DSB1, `stcc`'s (docs/hw/dsb1.md) |
| `srally2`, `srally2x` | `DS2-BOARD SOUND PROGRAM FOR LOST WORLD VERSION 1.04` | the DSB2, `topskatr`'s (docs/hw/sound.md §3) |
| `daytona2`, `dayto2pe` | the same, 1.05 | the DSB2 |
| `spikeout`, `spikeofe` | (by their chips, `.ic2` and `.ic18` to `.ic24`, as `daytona2`'s) | the DSB2: both play their music in `m3-sound` (`docs/games/spikeout.md`) |

(`spikeout` and `spikeofe` have the DSB2's program and chips too: not
run yet.)

**`swtrilgy`'s MPEG chips share their sockets' numbers** with the main
board's chips: `mpr-21375.18` and `mpr-21376.20` with the program's
2 MB chips in 18 and 20, `mpr-21377.22` and `mpr-21378.24` with the
sound board's 4 MB samples in 22 and 24, beside a 128 KB program in
socket 2. They are told apart by what is in them (`rom::holds_mpeg`):
somewhere in a chip sixteen MPEG-1 Layer II frame headers follow each
other, each where the one before says its frame ends. Of the 1,108
different chips in the 56 zips in `rom/model3/` only the music
boards' do, all twenty of them (`scud`'s, `srally2`'s, `daytona2`'s,
`spikeout`'s, `spikeofe`'s and `swtrilgy`'s), and in `swtrilgy`'s 93
to 99.9% of each chip's bytes are in such chains. Where a
socket has two chips, the one of music is left to `rom::music`, which
takes 18, 20, 22, 24 in that order for a set with no chips in 57 to 60.
*Confirmed (by the data and a run):* the frames run on across each of
the three joins between the chips in that order (the frame that
starts last in one chip ends 238, 382 and 520 bytes into the next,
where a header is), and in a run with a coin and a stage (`m3-boot
swtrilgy --sent-log`, then `m3-sound`) the game sends `AE 10 02` at
38 s and the board plays track 2, `0x1D_742A` to `0x2A_8EEA`, looped:
1,491 frames from header to header, which ends exactly at the end
address. The program is the one `srally2` has (`LOST WORLD VERSION
1.04`). Its attract mode sends only `AE 10 00` and `AE 03 00`: silent
there. *Not yet checked:* any of it by ear.

`model3::audio::Sound` is a set's sound board and its music board
together. Both are given every byte the main board sends: the sound
commands go to the one and those that start `AF` (DSB1) or `AE` (DSB2)
to the other, and each program drops what is not its own. How the link
is wired to them is not known.

**The DSB2's decoder has two players and four outputs.** `topskatr` uses
one and two, and with a model of only those `daytona2` was silent. From
the later program alone (`daytona2`'s, its addresses):

- It keeps two records (`0xF0_1012` and 50 bytes on), whose second bytes
  are 4 and 5: the low bits of every start, end, loop, play and stop
  command. A track's entry in the list at `0x8008` starts with which
  player it is for. `srally2`'s tracks are all the first's; of
  `daytona2`'s the second has 17 and the first one (track 10, looped),
  which can so play under another.
- The table at `0xEC0` has the eight gain registers to clear for each
  player: `B0 A0 B4 A4 B1 A1 B5 A5` and `B2 A2 B6 A6 B3 A3 B7 A7`. The
  table at `0xEE0` has them as "this one at the volume, the next at
  nothing", in an order that makes sense as: bit 0 the channel of the
  music, bit 1 the player, bit 2 a pair of outputs, and `B` or `A` one
  side of the pair or the other. A track names the registers it uses:
  `B0 A1` (stereo, the first pair), `B0 A0 B4 A4` (the one channel on
  all four: two pieces of music share a stretch of ROM, one a channel),
  `B2 A3 B6 A7` (stereo on both pairs) or `B6 A7` (the second alone:
  the races).
- *Unconfirmed:* that `B` is the left (it carries the first channel in
  stereo), and where the two pairs of loudspeakers are. The model plays
  both pairs as one, each channel at the louder of its two gains.
- Five of `daytona2`'s looping tracks end 21 to 409 bytes into their
  last frame, with the next track a whole frame further on. So a frame
  that starts before the end address is played; left out, it was 36 ms
  lost each time round.

| Run, replayed (`m3-sound`) | Tracks played | Loops |
|---|---|---|
| `scudj`, a coin and into a race, 72 s | 1 | every 14.8 s, three times |
| `srally2`, a coin and a stage, 73 s | 3, the second faded out | none reached |
| `daytona2`, its attract mode and a race, 103 s | 3 plays of 2 | none reached |

In the window (unseen, 80 s each) `srally2` and `daytona2` keep their
speed, both boards' model takes 0.9 to 1.5 ms a frame (3.5 at the most)
and the sound never ran dry.

*A choice, not a finding:* how loud the two boards are beside each
other. They make the music 8 to 14 dB louder than the rest in a race;
the model turns the one up 5 dB and the other down 5
(`audio::DEFAULT_MIX`), which makes them about even, as was chosen by
ear for Model 2. `--sound-db N` and `--music-db N` change it, in
`m3-play` and `m3-sound`. *Not yet checked:* any of this by ear.

### The programs' code (run)

What a recompiler of these programs would start from, measured with
`m3-boot --code` (`crates/model3/src/code.rs`), which keeps every
address an instruction ran at and where each branch through a register
went, and then walks the code from its entry points as a recompiler
would, without running it.

- **The code is the ROM's.** The program ROM's first instructions copy
  it into RAM and go on there (50 to 58 instructions run in the ROM,
  entering the RAM's code at `0x100`). RAM address 0 is the ROM's
  `0xFFF1_0000` in `vf3a` and `scudj` and its `0xFF80_0000` in
  `srally2`, and every instruction that ran in RAM, in every run
  measured, is the word the ROM has that much further on. Nothing was
  unpacked and nothing ran that the program had changed.
- **It is small**, and few of its branches go through a register
  (returns that go back to their call aside):

| Run | Instructions that ran | Places that branch through a register | Where they went | A walk from those finds | Of what ran |
|---|---|---|---|---|---|
| `vf3a`, 1,500 frames of attract mode | 31,131 | 42 (24 calls, 8 returns that are jumps) | 227 addresses | 47,465 | 99.86% |
| `vf3a`, a credited fight, 4,200 frames | 46,292 | 52 (26 calls, 10 such returns) | 409 | 64,365 | 99.91% |
| `scudj`, a coin and a race, 5,400 frames | 38,389 | 30 (16 calls, 11 such returns) | 206 | 48,020 | 99.96% |
| `srally2`, a coin and a stage, 4,800 frames | 46,947 | 39 (27 calls, 1 such return) | 121 | 68,616 | 100% |

- **A walk needs those addresses.** From the exception vectors and the
  ROM's entry alone it finds 1% of what ran in the first board's games
  (the vectors lead to handlers that go on through a register) and 22%
  in `srally2`. With the addresses the register branches went to, it
  finds all but 0 to 45 instructions (those were not looked into), and
  half as many again that did not run in these runs.

So the method the Model 2 recompiler uses for the i960 (walk the code
from where a run's branches went, translate that, fall back to the
interpreter for the rest) fits these programs as they stand, on both
boards. Not measured: how much of the time the walk's code covers, and
what a longer or a different game adds to the addresses.

**Most of the instructions are a wait for the next frame.** `--code`
also counts how many times each instruction ran (from `--trace-from`
on, to leave a run's loading out), and in play each game spends most of
its instructions in loops of three that wait for something an
interrupt's routine or the passing of time changes:

| Run, counted over | In its wait loops | The loops |
|---|---|---|
| `vf3a`, a credited fight, frames 2,400 to 3,720 | 60.3% | `0x1E924` (31.5%) and `0x1E8A4` (28.8%): each reads a byte of RAM (at `r13 - 0x7FC9`, `r13 - 0x7FCC`) until it is no longer what it was |
| `vf3a`, attract mode, frames 1,020 to 1,500 | 52.3% | the same two |
| `scudj`, a race, frames 4,020 to 5,400 | 71.2% | `0x2C60C` (50.3%), the first board's library's same loop on the byte at `r13 - 0x7FC9`; `0x2C5EC` (20.9%), which reads the decrementer until it is not negative |
| `srally2`, a stage, frames 3,000 to 4,320 | 88.8% | `0x7888C`: reads the word 8 into a record in RAM until it is not above zero |

The rest is spread thin: 90% of the instructions are at 1,424
addresses in `vf3a`'s fight, 447 in `scudj`'s race and 11 in
`srally2`'s stage; 99% at 7,263, 6,615 and 690. So what Model 2's
idle-loop skip does (`docs/idle-skip.md`: fast-forward a loop that
writes nothing and reads only what cannot change before the next
event, to the bit) would take away most of the interpreter's work
here too, and it is built: the next part.

**The interpreter is slower than the board.** Alone on one core of the
machine this was written on, 20 seconds of `vf3a`'s or `srally2`'s
time take it 26 (0.78 of the board's speed at the nominal 100 million
instructions a second; 0.6 with four runs at once). 400 samples of
`srally2`'s run say where the time goes, and it is nowhere in
particular: reading the instruction and translating its address 30%,
decoding it 13%, the instructions themselves about 25%, the loop that
keeps the board's time 13%, and the CPU's own step round them the
rest. So a player would need the interpreter a third as fast again,
the wait loops above skipped (below: that is enough), or the
recompiler.

### The wait for the next frame is skipped (run)

The machine fast-forwards through the wait loops, to the bit
(`crates/model3/src/idle.rs`, `Machine::wait_loop`; Model 2's is
`docs/idle-skip.md`). There is no list of loops. When a branch goes
back less than 256 bytes to where the branch back before it went, the
next pass is run with the bus watching, and as many more passes as fit
are credited (time added, nothing run) if all of this holds:

1. **The pass wrote nothing and read only the RAM and the fixed ROM**
   (`Bus::wrote`, `Bus::outside`), which only the CPU's own writes and
   a SCSI script change. It took no time on the bus.
2. **The processor is back where it was**: at the loop's start, with
   every register, the TLBs, what is pending and the count of reads of
   the decrementer and the time base as at the pass's start
   (`ppc::Cpu::same_but_icount`). So a loop that reads the clock is not
   taken by this rule.
3. **Nothing happens meanwhile** (`Machine::quiet_until`): the passes
   credited end before the next frame interrupt, the next change of PCI
   device 13's status bit, the end of a running SCSI script, the serial
   port's becoming free, the decrementer's passing zero, and the end of
   the run asked for. A pass is not tried with less than 192
   instructions to the next of those.

Only whole passes are credited and the rest of the way is run, so an
interrupt lands in the pass where stepping puts it. After two passes in
a row that fail, none is tried for 4,096 instructions. A loop whose
pass tried wrote or reached more than memory is not tried at its next
16 chances, each of which counts as such a wait too (`IdleSkip::noisy`,
the 64 loops last refused so); meanwhile its translated code goes
round on its own, where a pass tried is run on the interpreter and
each pass of a loop that may be tried goes back to the dispatcher. None of it is
machine state. With `--code` or `--trace` every pass is run, since they
count passes.

**The decrementer's wait.** `scudj`'s library waits at `0x2C5EC` with
`mfspr r4, dec`, `cmpwi r4, 0`, `blt` back: until the decrementer is
not negative, which something reloading it sees to. Rule 2 refuses it.
A second rule takes exactly that shape (`idle::decrementer_wait`: the
decrementer into a register, that register compared with zero, a
branch back on a bit of that compare's field): if the pass changed
nothing but that register and that field, the passes that fit while
the decrementer keeps its sign (`Cpu::dec_sign_until`) are credited,
all but one, and that last one is run, inside the same quiet time, so
the register and the field hold what the last pass leaves in them
before anything can see them.

**The time base's wait.** `vs2`'s library has a delay at `0x280C`: it
reads the time base, adds to it, and goes round `0x2830` (`mftb r6`,
`cmplw cr1, r5, r6`, `bgt` on CR0, which the upper words' compare left
clear, `bgt cr1` back) until the lower word is past the sum: 21% of the
instructions of a run of 2,400 frames, all of them run before, since a
pass reads the clock (rule 2). A third rule takes that shape, with or
without the branch on another field between, and in three instructions
with the compare either way round (`idle::timebase_wait`: `mftb` of the
lower word, `cmplw` of that register with another, a branch back on a
bit of the compare's field, none of them counting or linking): if the
pass changed nothing but that register and that field and read the
clock once, the passes that fit while the lower word stays on the same
side of the other register (below it, equal or above:
`Cpu::tbl_side_until`, which takes an instruction to read the time base
of the count after its own, as the processor does, and keeps one count
to spare) are credited, all but one, and that last one is run, inside
the same quiet time, as the decrementer's rule does. A compare can only
go another way when the word crosses the other register (or wraps), so
every pass credited would have gone back. `vs2`'s skipped share went
from 60.6% to 84.5% (`m3-boot vs2 --steps 6666672000 --ppc-jit`, the
same state hash, `7ca8e8e435d542d4`), and its boot ROM's delay at
`0xFFF017E4` is taken too.

**Checked** by unit tests (`make m3-test`: a byte wait with frame and
decrementer interrupts, the decrementer's wait and the time base's,
run in 400 pieces of 1 to 1.7 million instructions beside a machine
that runs every pass, compared after each piece; loops that store, read a device or
compare the decrementer with something else, which must not be
skipped), and by whole runs: `m3-boot` prints a state hash (the
processor, the RAM, the backup memory, the 3D and 2D devices' memories
and the counts; `Machine::hash`), and with `--no-idle-skip` the hash,
the whole report and the `--screen` picture are the same for all of
these:

| Run | State hash (on = off) | Skipped | Host time off | on | Of the board's speed |
|---|---|---|---|---|---|
| `vf3a`, a credited fight, 3,720 frames | `117e48687c13b833` | 64.0% | 86.4 s | 33.0 s | 0.72 to 1.88 |
| `scudj`, a coin and a race, 5,400 frames | `6e5e2b1706dd280c` | 72.9% | 121.6 s | 36.8 s | 0.74 to 2.45 |
| `srally2`, a coin and a stage, 4,320 frames | `22d63203e4922265` | 89.6% | 94.6 s | 9.8 s | 0.76 to 7.3 |
| `vf3tb`, attract mode, 1,800 frames | `78a4fe4d0d2a4c37` | 63.6% | | | |
| `srally2x`, attract mode, 1,800 frames | `1672e9d2590c076a` | 84.4% | | | |
| `scudplus`, its network check, 1,800 frames | `1bfa546984044393` | 71.6% | | | |

(Times alone on one core, the scripts of the games' pages; the last
three were only run several at once.) So the interpreter, plain as it
is, runs each of the three games faster than the board with the waits
skipped.

The loops it found, all of three instructions:

| Set | Loop | Share of the run | What it waits on |
|---|---|---|---|
| `vf3a` | `0x1E924` | 28.4% | the byte at `r13 - 0x7FC9` to change |
| | `0x1E8A4`, `0x1E850` | 26.4%, 8.1% | the byte at `r13 - 0x7FCC` to change |
| | `0x61B40` | 1.0% | the byte at `r13 - 0x6C50` to be other than zero |
| `scudj` | `0x2C60C` | 42.9% | the byte at `r13 - 0x7FC9` to change (the same library as `vf3a`'s) |
| | `0x2C5EC` | 25.6% | the decrementer not to be negative |
| | `0x2C5A0` | 2.8% | the byte at `r13 - 0x7FCC` to change |
| | `0xBA80` | 1.6% | the byte at `r13 - 0x7A50` to be zero |
| `srally2` | `0x7888C`, `0x78928` | 88.7%, 0.9% | the word 8 into a record not to be above zero |
| | `0x78838` | under 0.1% | the word `0x1C` into a record to be zero |

Unconfirmed: what writes those bytes and words (an interrupt's
routine, by the skips' ending at the interrupts; not read), and why
there are 57 to 78 skips a frame (the quiet time ends that often: the
decrementer or the serial port, not looked into).

### The program translated (run)

`m3-boot --ppc-jit` and the window (`make m3-play`) run the program as
machine code made from it at run time (`jit::ppc`), with the
interpreter for what is not translated: the same state, instruction for
instruction, about 1.5 times as fast as the interpreter with the waits
skipped. docs/jit.md, "The PowerPC", has the design, the checks and the
measurements.

### Performance

What a frame costs, measured on a laptop (the
medians of three runs taken back to back under `tools/lock build`, so
nothing else heavy ran beside them). The board is `m3-boot --ppc-jit`
with `REMODEL_PPC_JIT_OPT=1` (the player's optimised translations), 900
frames from a state saved in play, with the 3D device's latch taken as
the player takes it, less the time spent translating. The sound is
`m3-sound` replaying 60 s of the commands one play-through sent, a
frame being 1/60 s. The lister is `m3-boot --list-times 200`: the
picture 30 frames after the same state listed again and again with the
models kept, as the player's lister thread does.

The board's second column is the first round of work below, its third
the second (measured against the first, side by side, in December
2026: the first round's figures measured again then are within 5% of
the second column, as runs on other days are).

| Set | Board ms/frame | Board, second round | Sound ms/frame | Lister ms/picture |
| --- | --- | --- | --- | --- |
| `vf3a` | 2.58 → 2.07 | 1.81 → 1.70 | 1.76 → 1.47 | 1.63 → 1.30 |
| `scud` | 2.01 → 1.68 | 1.57 → 1.47 | 1.81 → 1.54 | 2.68 → 2.69 |
| `srally2` | 1.72 → 1.52 | 1.43 → 1.32 | 1.94 → 1.54 | 1.57 → 1.58 |
| `daytona2` | 5.86 → 4.61 | 4.59 → 3.72 | 1.07 → 0.70 | 1.34 → 1.33 |
| `lemans24` | 1.02 → 0.89 | 0.89 → 0.80 | 1.62 → 1.29 | (no 3D at that state) |
| `harley` | 2.06 → 1.82 | 1.73 → 1.67 | 0.77 → 0.54 | 2.45 → 2.55 |
| `vs2` | 2.87 → 2.18 | 1.22 → 1.04 | 1.74 → 1.50 | 1.03 → 1.02 |

The second round left the sound and the lister alone (measured again,
within 4% of the first's figures).

The board, the sound and the lister each have a thread of their own in
the player, so on four cores the frame is the largest of the three, not
their sum, plus the GPU's own time. The first minutes of a game also
pay for translating: 5 s of `daytona2`'s first 2,000 frames from that
state went to Cranelift, on a background thread in the player. While
new code waits for its blocks the interpreter runs it, so the first
frames of a scene are slow: `swtrilgy`'s frame 641 (its attract mode's
first stretch of new code) took 27 to 29 ms of the board's time when
the workers translated with the optimiser only, and 15.5 to 20 ms with
the two tiers below (`REMODEL_PPC_JIT_BG=1 m3-boot swtrilgy --ppc-jit
--frame-times 15`).

**The scenes' first frames (December 2026).** From the second session
of a set on, the blocks a session translated are translated again
ahead of the game, from the PowerPC JIT's hot-block list (docs/jit.md,
"Hot-block list"; kept by the player as the Model 2 games' are). The
longest frames of each play-through script's first 3,400 frames,
`REMODEL_PPC_JIT_BG=1 m3-boot SET --ppc-jit --frame-times 7` (the
workers as the player has them, eight here), three runs each without
and with the list (`--jit-cache DIR`, made by a run before), a load of
2 to 5, the board model's ms; the state hashes the same with and
without (with the list queued at 450 blocks a frame; at the 110 kept,
below, one run at a load of 5.5 gave 13.2, 15.3 and 10.7 ms for each
set's first frame here, with the same hashes):

| Set | Frame | Without | With the list |
| --- | --- | --- | --- |
| `swtrilgy` | 641 (the attract mode's 3D) | 17.3 to 17.4 | 10.1 to 10.9 |
| `swtrilgy` | 3,217 to 3,219 (the stage) | 4.0 to 6.8, then 2 to 3 | 2.5 to 2.8, then 1 |
| `daytona2` | 1,039 | 21.5 to 22.2 | 12.9 to 15.7 |
| `daytona2` | 1,040, 1,041 | 9.1 to 9.9 | under 7 |
| `daytona2` | 3,395 | 10.8 to 11.4 | 8.4 to 9.8 |
| `vf3a` | 1,070, 1,071 | 10.5 to 11.3, 13.9 to 15.1 | 9.3 to 10.4, under 7 |

What is left of those frames is mostly the frame's own work: with every
block ready, `swtrilgy`'s frame 641 spends 2 ms putting 200 of them in
and runs 7.7 thousand instructions on the interpreter (13 thousand
without the list), and in one-thread `m3-boot`, where nothing waits,
its time less the translating is 8.8 to 9.4 ms. In the player (unseen,
`--stats`, sessions without and with a list in turn, a load of 2 to 4)
`swtrilgy`'s longest frame near 660 was 15 to 38 ms without one (six
sessions; 19 to 34 the middle four) and 10 to 26 with it (five; 10 to
16 the middle three); the player's per-second figures are noisier than
`m3-boot`'s (other builds shared the machine), and `daytona2`'s
and `vf3a`'s sessions showed nothing beyond that noise either way. A
cost: in `m3-boot`, which runs some 25 times faster than the board, the
workers translating the list (4,600 to 8,300 blocks queued, in the
game's first second) make its first hundred or so frames slower (7 ms
where they take 5). Held to the board's own pace (60 frames a second,
as the player has it; a measuring change not kept), frames 51 to 119
took the same with and without the list (5 ms), and at 450 listed
blocks queued a frame the boot's frames 3 and 4 took 3 to 6 ms more, so
110 a frame are queued.

**The scout's frames (2026-12-29).** In a first session, with no list,
the JIT's scout (docs/jit.md, "The scout": a copy of the machine run
ahead of the game on a thread of its own, the game taking what it
translates) has the scenes' first frames translated before the game
gets there. `make m3-hitch SET=...`: each play-through script's first
3,400 frames held to 60 a second (`m3-boot --pace`, as the player has
them, so the scout gets ahead as it does there), the workers as above,
three runs each way in turn, a load of 0.2 to 5, the longest frame of
each run in the board model's ms (in brackets, the frames over a
frame's time in the three runs together); the state hashes the same in
every run of a set:

| Set (its long frame) | First session | With the scout | Later session (the list) | Later, with the scout |
| --- | --- | --- | --- | --- |
| `swtrilgy` (641) | 15.3, 15.6, 18.6 (1) | 7.2, 7.5, 8.2 | 11.9, 12.2, 14.2 | 7.8, 9.9, 10.3 |
| `daytona2` (1,039) | 21.0, 21.2, 29.8 (3) | 8.3, 8.4, 8.6 | 12.8, 13.4, 15.0 | 8.1, 8.3, 9.9 |
| `vf3a` (1,070, 1,071) | 12.0, 12.3, 15.8 | 4.6, 4.7, 5.9 | 8.0, 9.3, 10.4 | 4.4, 4.8, 5.1 |
| `scud` (842) | 9.5, 9.7, 10.0 | 6.3, 6.4, 6.8 | 7.2, 7.4, 7.6 | 6.6, 6.6, 6.7 |

With the scout the longest frame is no longer a scene's start. What
those frames had been (`swtrilgy`'s frame 641 in a first session,
counted with the processor's time-stamp counter in `Machine::run`, a
measuring change not kept): 7.4 to 8.5 ms in blocks, 1.2 to 1.7 getting
to them and 5 to 7 ms interpreting 220,000 to 280,000 instructions (26
ns each) while their blocks were translated; with the scout, 6,200
interpreted. (*Unconfirmed* how the 13 thousand instructions
interpreted without the list said above were counted: by this count
the frame, which runs 1.5 million in all, interprets 220,000 to 280,000
of them in a first session.)

**Link play (2026-12-22).** A link session's machines now share the
set's list as single play's machine has it (docs/jit.md, "Hot-block
list"; before, only the window's own machine had it, and a Reset game's
new machine lost it). Two machines on one screen, unseen, the race keys
(`--frames 4600` for `scud`, the play-through's coin, start and
accelerator to 5,200 for `daytona2`), `--stats`, a load of 1.5 to 5
(another run beside); the frames over a frame's time of the
board's (the slower machine's), the longest, and the mean, in ms:

| Set | First session (no list) | Later sessions, both machines listed | Later sessions, the old player (the first machine listed) |
| --- | --- | --- | --- |
| `scud` | 65 (24.3), 3.3 | 2, 4, 0 (26.9, 22.8, 16.4), 3.3 to 4.2 | 1, 3 (17.6, 28.3), 3.0 and 4.3 |
| `daytona2` | 66, 66, 85 (40 to 63), 4.0 to 4.6 | 117 to 234 (35 to 67), 5.8 to 6.6 | 170, 134 (37.8, 78.6), 6.4 and 6.3 |

The state hashes were the same in every run (`scud` combined
`b55486378b6c34be`, `daytona2` `6490c59af9e59ab8`). `scud`'s later
sessions lose the scenes' long frames, as the old player's did already:
the second machine's list adds nothing measurable here. `daytona2`'s
later linked sessions looked slower with a list than without (half as
much board time again a frame, and twice the long frames, `f1440` among
them).

**Why (2026-12-25): not the list, the machine's load; and the second
machine's thread.** Measured again, the list costs a linked `daytona2`
nothing:

- `m3-link-run` as the player runs it (`REMODEL_PPC_JIT_BG`: the
  workers; `--jit-cache`: one list for both machines; the second
  machine on a thread of its own each frame and the frames held to 57.5
  a second, a measuring change not kept), the race keys to 5,200, at
  the same load: without a list 2.30 ms of board time a frame (the
  slower machine's), 4 frames over a frame's time, the machines' own
  CPU time 1.68 and 2.25 ms a frame; with the list 2.26 ms, 2 over,
  1.66 and 2.22. Each machine queued 5,860 to 6,000 listed blocks, none
  was dropped as its address had moved and 3 were stale (code written
  over before they were reached); the blocks promoted to the optimiser's
  tier were as many as without (5,335 to 5,348). Unthrottled, on one
  thread, the same: 1.47 ms a machine both ways. The same pair at a load
  of 8 to 12 took 3.2 ms and 68 over a frame: the load moves the figures
  more than anything the list does.
- In the player (unseen, the same keys, the list in a cache folder of
  the run's own) sessions with and without a list in turn, at a load of
  2 to 4: without 5.1 and 5.7 ms a frame (44, 65 over), with 3.6 and 5.0
  (17, 62); one session with a list, during another build (load
  14), 10.2 ms and 1,030 over. The race's board time alone (frames 3,420
  on) was 4 ms in the quietest session (load under 1) and 7 to 11 in the
  others, 20 during the build, with the same build and list. The table
  above's sessions were taken one after another under a load of 1.5 to
  5 from other runs, which is that spread.

What the measuring did find is the second machine's thread: the player
ran each frame of every machine but the first on a thread made for that
frame (`link::LinkSet::step`, both boards' link play), and the
development machine's CPU is a hybrid (6 performance cores, 8 efficiency
cores). In `m3-link-run` held to the board's pace with the second
machine on a thread made each frame, as the player had it, that thread
ended its frame on an efficiency core 1,241 times in 2,000 frames
(against 121 for the first machine's, which lives on; *unconfirmed*
why, likely as a new thread has no load the scheduler knows of). Over
the whole 5,200 frames the second machine's frames took a third longer:
CPU time 2.17 against 1.61 ms a frame, the race 4.07 against 2.99 ms
(it is the board's time: the frame waits for the slower; a load of 2
to 4). With a thread kept for each machine
(`link::Runner`, 2026-12-25) it ended on an efficiency core 91 times in
2,000, its frames as long as the first's (1.61 and 1.59 ms of CPU), and
the board took 1.68 ms a frame for 2.21 (1.45 for 1.95 in a second
pair), the race 3.16 ms for 4.10 (2.71 for 3.54), the longest frame
(`f1381`) 19.6 and 17.2 ms for 26.9 and 28.0; the state hashes are the
same (`m3-link-run`'s combined `f7c89653e3829e8d`, the player's
`6490c59af9e59ab8`); loads 2 to 0.2.

In the player (unseen, the list, three pairs of sessions in turn, the
old way and the kept threads, at a load of 3 to 5): the board's mean
3.9, 5.1 and 5.1 ms a frame the old way, 3.5, 4.4 and 4.4 kept; frames
over a frame's time 18, 66, 74 against 13, 46, 63; the longest 37.5,
53.2, 59.8 ms against 20.3, 33.0, 48.8; the machines' time in the race
(the slower's, `--stats`' new `link:` line) 7.4, 8.5, 8.4 against 7.0,
7.5, 7.5. In the player the machines take twice what they take in
`m3-link-run` (7 ms in the race against 3), the window's drawing, the
listers, both sound boards and the other work on the machine beside
them; that is the board's time that is left (*unconfirmed* how it
divides).

Where the board's time goes (a sampling profile of `daytona2`,
2,000 frames): a quarter in the translated code itself; 9% in
`PpcJit::enter`, the dispatcher between blocks (its block lookup and
the checks of the processor's state after each block); 5% in
translating; a few percent each in the data TLB lookups
(`Cpu::data_tlb`, `Tlb::find`, `Cpu::bat`) and the device reads and
writes the translated code calls out for; the rest spread thin. Before
the latch change below, 4 to 12% of the board's time was the C
library's `memcpy` and page faults of the latch's copies. In the sound,
the effect DSP is 60% of `vf3a`'s time and the 68000 and its bus most
of the rest.

What was done (each kept the state hashes, the pictures and the sound
byte for byte):

- **The latch reuses its copies.** At each trigger the 3D device kept
  a whole copy of its three drawn memories (`daytona2`: 5 MB, twice a
  frame) in fresh allocations. Now the device notes which 4 KB pages
  each write touches, and a trigger brings an old copy up to date,
  copying only the pages written since that copy was made
  (`pci13::Device::latch_now`); the player's lister hands its scene
  back for that (`give_back`), and the 2D device's copy is made into
  the old scene's. Board: 0.80 to 0.92 of the time before, `daytona2`
  0.83.
- **The time base's wait is skipped** (above, in "The wait for the
  next frame is skipped"): `vs2`'s board 0.81 of the time before, the
  others unchanged.
- **The sound DSP takes its steps apart once.** The 64-bit step words
  are decoded into their fields when the program is written, not at
  each of the 128 steps of each sample, a ring of a power of two words
  is wrapped with a mask, and a step whose sum no later step reads
  (neither the next step's B nor its shifter) does not make it; the
  68000's word reads of the sound RAM and ROM (and the DSB's) are read
  as words, not as two bytes. Sound: 0.65 to 0.87 of the time before.
  A unit test runs random programs through the new and the old
  `Dsp::run` side by side, and the sound of every set's play-through
  (and Model 2's `srallyc`) is the same to the byte.
- **The lister keeps the models in RAM** it has parsed, checking their
  words each list and parsing again only those that changed
  (`draw::Kept`): `vf3a`'s lists 0.80 of the time before; the other
  sets' lists took the same time (within 4%, the noise of these
  runs).
- **The GPU's texture sheets** are sent as the bytes they are in
  memory, not converted a word at a time (11 MB each time they change).

The second round (each kept the six reference hashes of `--ppc-jit`,
the pictures and the sound byte for byte, and `--ppc-jit-check`):

- **A TLB miss takes out of the translated code's page tables only the
  set it loaded.** The tables of data pages (`Fast`/`Map` in
  `jit/src/ppc.rs`) hold, per TLB set, the page of the entry last used;
  any write to a TLB or segment register threw all of them away. The
  processor now keeps a short log of what each such write touched
  (`Cpu::tlb_log`: one set for a `tlbld`/`tlbie`, every set for a
  segment register, none of the data tables' for a `tlbli`), and the
  tables drop only those sets. `daytona2`, whose software TLB misses
  load an entry about 5,000 times a frame, made 19.5 million calls out
  of its translated loads and stores in 900 frames, 12 million after:
  board 0.89 of the time before.
- **Two tiers of translation** on the player's workers (`docs/jit.md`,
  "Blocks"): first without the optimiser, again with it once a block
  has run 512 times. The first frames of new code are quicker (above);
  the board's speed afterwards is unchanged.
- **A loop that wrote or reached a device is left to run for a while
  before it is tried again** for a wait (above, in "The wait for the
  next frame is skipped"): its translated code goes round on its own
  instead of back to the dispatcher at each pass. 0.93 to 0.95 of the
  board's time before.
- **Moves to and from the EAR are translated.** `daytona2`'s TLB miss
  handlers keep a register in it, twice a miss; each such move was the
  interpreter's and went back to the machine. `daytona2`'s board 0.91
  of the time before.

The third round was the dispatcher's, for `daytona2` (docs/jit.md, "One
block to the next"; the six reference hashes, `--ppc-jit-check`, and
each set's pictures and sound commands over 600 frames of play the
same):

- **Fewer returns to the machine**: 143,000 in 300 frames of
  `daytona2`'s play where there were 915,000. An `mtmsr`, `isync`,
  `tlbli` or other instruction that changes only the translation or the
  MSR, and a loop that takes turns with another, no longer end a chain
  of blocks; and `mtxer` and `mfxer` are translated. The dispatcher's
  first table has 65,536 places, not 16,384, as a block put out of it by
  another ended a chain too: `daytona2` has the same library at two
  places 128 KB apart, and more places took `harley`'s returns from
  254,000 to 92,000 and `srally2`'s from 125,000 to 68,000.
- **The instruction TLB is searched once a page**, not at each step
  from one page of code to another (205,000 searches in those 300 frames
  where there were 8.6 million): the dispatcher keeps what the search
  found and does to the TLB's marks.

Board ms/frame before and after the third round, measured as above
but each pair at once on two of the processor's fast cores (swapped
each round, a pair kept only if both took the same time to translate,
within 5%), medians of five to seven pairs with other work on the
machine, so read the ratio: the absolute figures are slower than the
table's above.

| Set | Before | After | Ratio |
| --- | --- | --- | --- |
| `vf3a` | 2.17 | 2.16 | 0.99 |
| `scud` | 2.01 | 1.95 | 0.97 |
| `srally2` | 1.76 | 1.75 | 0.99 |
| `daytona2` | 4.82 | 4.54 | 0.94 |
| `lemans24` | 1.02 | 1.02 | 1.00 |
| `harley` | 2.56 | 2.41 | 0.94 |
| `vs2` | 1.36 | 1.32 | 0.96 |
| `swtrilgy` | 1.09 | 1.13 | 1.02 |
| `lostwsga` | 1.10 | 1.11 | 1.00 |

`swtrilgy`'s 1.02 may be the code's placement rather than the change:
moving the TLB search out of the dispatcher's loop, which only takes
work out of it, made it 1.02 of this build's time.


Tried in the third round and dropped, so that nobody need try again:

- **Links from block to block.** Each exit of a block kept the block it
  went to last (a return, the one its call was followed by), the checks
  made in the block itself or in the dispatcher. In the blocks they made
  the code 25 to 30% bigger and translating a quarter slower; in the
  dispatcher, `daytona2`'s board was 1.02 of the time before the round
  where the first change above alone had 0.96. (Probably as the lookup
  they save is a load or two, and each exit's link is more memory to
  read.)
- **Leaving loops that are no wait to run for 65,536 instructions**,
  by a mask of loops the translated code asks: `vf3a` 1.11 of the time
  before, and 1.03 with only this taken out of the same build. Nearly
  twice as many tries failed, and the blocks had to stop at each count
  at which one of 64 loops was to be tried again. It hid the other
  changes' gains for most of the round: found by building the parts one
  at a time.
- **A dispatcher table holding each block's fields** (32 bytes an
  entry), again: no gain.

Tried and not kept in the second round, as no gain showed above the
noise of these runs
(about 3% between builds of the same code): a dispatcher table holding
each block's fields beside its address; looking for a block after an
`isync` or `sync` as after other ends (`daytona2`'s interpreted steps
8.5 to 5.8 million in 900 frames, its time the same); leaving out of
the wait tries every loop refused for any reason, or loops that take
turns; translating `mtxer`/`mfxer` (alone: it is in the third round's).

Not done yet, with the gain expected, the largest first:

1. **The dispatcher** (`PpcJit::enter`): what is left is a lookup and
   the checks, a few ns a block of 10 instructions. Links did not beat
   it (above); longer blocks (on past a call or a branch always taken)
   would run it less often, and are not tried.
2. **The translated code's size**: some 150 bytes an instruction
   (`vf3a`: 17 MB for 113,000), so a game's working set of it is far
   larger than the processor's first caches. Not measured what a smaller
   form would give.
3. **Both ways of a TLB set in the data tables**, the translated code
   setting the set's least recently used bit itself: the calls out
   that remain for TLB order (about 7 million in `daytona2`'s 900
   frames, some 15 ns each) suggest 2% at most.
4. **The 2D device shared, not copied**: handing the lister the 2D
   device's memory (1.1 MB a picture, copied on the board's thread) as
   a copy-on-write page set. The sheets' half of this is done (below,
   "The picture side").
5. **Translation**: the first tier still takes a third of the
   optimiser's time on a worker, and the interpreter runs new code
   meanwhile. The hot-block list (above, "The scenes' first frames")
   takes that away from the second session on; the first session's
   scene starts are the workers' pace: a block takes a worker some
   0.6 ms (twice and more the 0.27 ms it takes the machine's own
   thread translating alone: the workers share the cores), so `swtrilgy`'s frame 641, which meets 250 new blocks,
   waits on eight of them for most of its 17 ms. Tried in December
   2026 for the first session, by `m3-boot`'s frame times as above, and
   not kept: queueing the blocks a new block branches to and falls into
   in its page (2,550 more queued, frame 641 17 to 24 ms where it was 16
   to 18); translating a start the first time it is reached instead of
   the third (6,155 blocks where 5,023 were, frame 641 26 ms); more
   workers (frame 641 with one worker 32 ms, two 32, four 23, eight 19,
   twelve 19; the CPU time translating 1.9 s with one, 2.9 s with
   eight). Not tried: a cache of the machine code on disk (the list
   gives the second session most of it with nothing to invalidate).
   *Done (2026-12-29):* the JIT's scout, a copy of the machine run
   ahead of the game on a thread of its own whose translations the game
   takes (docs/jit.md, "The scout"), translates a first session's scene
   starts before the game reaches them (below, "The scout's frames").
   Tried with it and not kept: moving a block the game keeps reaching
   to the front of the line, translating a start later, the full
   register allocator for the first tier, and translating ahead from
   the program's own branches (docs/jit.md, "The scout", for why).

**Device-polling loops are not worth a rule.** Of the passes tried for a
wait in 300 frames of play of nine sets, those of a loop that only read
a device were none in `scud`, `harley` and `vs2`, 1 in `swtrilgy`, 3 in
`daytona2`, 92 in `lemans24`, 113 in `vf3a`, 201 in `lostwsga` and 280 in
`srally2`, of 4,000 to 30,000 tries each. The refused rest are loops that
write, that change a register each pass (copies, sums, counts) or that
do not come back within 64 instructions.

#### The picture side (third round)

The lister thread (a scene to a list of polygons), the texture sheets'
sending and the window's drawing, measured in December 2026 on the same
laptop (its NVIDIA GPU), the player before and after run one
at a time with nothing else heavy beside them. `m3-boot SET --list-each
SCALES` lists every picture a run asks for as the player's lister does
(the models kept), times each and hashes the lists; with scales it also
draws each on the GPU and times the sheets' sending.

The lister, ms a picture. "Play-through" is `tools/m3-playthrough.sh SET
OUT --list-each 0` (`vs2`: 4,300 frames of its attract mode from reset),
one run each; "steady" is `--list-times 300` 30 frames after a state
saved in it (frame 3,000 of `vf3a`, 3,700 of `scud`, 3,000 of `srally2`,
6,300 of `daytona2`, 3,800 of `harley`, 2,100 of `vs2`), the mean of
three runs, before and after alternately:

| Set | Steady | Play-through median | p99 | Longest |
| --- | --- | --- | --- | --- |
| `vf3a` | 1.43 → 1.18 | 1.60 → 1.37 | 2.45 → 2.17 | 771 → 298 |
| `scud` | 2.77 → 2.41 | 1.74 → 1.53 | 3.72 → 3.48 | 66 → 29 |
| `srally2` | 1.56 → 1.41 | 0.50 → 0.47 | 2.01 → 1.89 | 29 → 27 |
| `daytona2` | 1.81 → 1.61 | 1.98 → 1.74 | 3.01 → 2.61 | 256 → 252 |
| `harley` | 2.52 → 2.29 | 2.36 → 2.14 | 4.83 → 4.16 | 241 → 242 |
| `vs2` | 0.87 → 0.79 | 1.01 → 0.85 | 1.99 → 1.73 | 194 → 45 |

The 2D layers are another 0.7 to 0.8 ms a picture on the same thread,
unchanged.

The draw, ms, medians over 120 frames from the same states (the mean of
two rounds): the draw call is the CPU's time, "the rest" what is left
until the GPU is done, which is near the GPU's own time and not a
timestamp. 3 and 4 pixels a point are what the window picks at 1080
lines and at 1440 and over (it goes no higher by itself, so 4K has 4):

| Set | x3 call | x3 the rest | x4 call | x4 the rest |
| --- | --- | --- | --- | --- |
| `vf3a` | 3.0 → 2.9 | 3.9 → 3.9 | 2.9 → 2.8 | 5.7 → 5.8 |
| `scud` | 5.2 → 4.4 | 4.9 → 5.0 | 4.7 → 4.2 | 7.1 → 7.1 |
| `srally2` | 3.7 → 3.4 | 3.9 → 3.7 | 3.6 → 3.3 | 5.7 → 5.5 |
| `daytona2` | 7.3 → 6.4 | 11.1 → 11.0 | 7.0 → 6.1 | 15.9 → 15.8 |
| `harley` | 6.4 → 5.5 | 8.2 → 8.0 | 6.2 → 5.3 | 12.2 → 12.0 |
| `vs2` | 5.4 → 5.0 | 9.5 → 9.6 | 5.2 → 4.8 | 13.1 → 13.1 |

Rounds of the same build differ by up to 15%, so the call's gain (3 to
15%) is small and not certain, and the GPU's time has not changed.

**The lister's long tail is the start-up tests.** Every play-through's
longest pictures are in its first 300 frames: what the power-on tests
leave in the scene's memory reads as tens of thousands of "models"
(29,771 in one of `vf3a`'s) and up to 110,960 polygons (`daytona2`'s
frame 215, whose 256 ms is the 253 ms longest a hand-played run showed).
Past them no picture of these runs took over 10 ms. `vf3a`'s, `scud`'s
and `vs2`'s went mostly to walking each "model" to its last polygon (up
to 2^20 words, most of them 0s beyond the memory written) and comparing
the written ones a word at a time; both are quicker now (below; a
picture of `vf3a`'s listed with no model kept 720 → 80 ms). `daytona2`'s
and `harley`'s have not got shorter. `harley`'s is the walking and
parsing of 139 "models" inside the written memory; where `daytona2`'s
first such picture spends its time is not measured (the ones after it,
of as many polygons, take about 85 ms). The board model does not wait
for the lister, so these cost a core for a moment and a late picture of
a test, not speed.

What was done (state hashes, list hashes and pictures the same, byte
for byte):

- **One buffer for a list's corners** (`List::spots`; an `Item`'s
  `spots` is its range), room made for as many items and corners as the
  last list had, and no sort of a list already in its layers' order:
  steady pictures 0.83 to 0.91 of the time before.
- **Start-up pictures**: the walk to a model's last polygon
  (`scene::Models::model`) reads the memory directly and stops where it
  could only go over 0s, and a written model is compared with what it
  was made from as bytes.
- **The sheets' changed parts**: the 3D device logs the rectangles
  pictures are placed on (`pci13::Device::take_sheet_parts`: all the
  sheets when that is not known or more than a quarter of them). The
  board's thread no longer copies the 11 MB of sheets for a picture
  whose sheets changed, and the window sends the GPU only those parts
  (`gpu::m3::Renderer::send_sheets_sent`): 2.2 to 8.4 ms a
  change (medians, to the GPU having them) down to 0.03 to 0.36. The sheets change
  in runs of frames, mostly while a game loads (`scud` at 134 pictures of
  its play-through, `harley` 152, `vf3a` 191, `daytona2` 368), and in
  `srally2` at 1,428 of 8,861.
- **The renderer keeps its buffers and bind groups** between pictures,
  written in place.
- **A picture is drawn once** at a scale: a redraw that shows it again
  (a display over 60 Hz, a refresh with no new picture, the menu open)
  puts the picture already drawn in the window. That saves the whole of
  the table above for such a redraw; it was not timed on a faster
  display.

Where the draw's time goes: polygons that are not solid are mixed in
turns (`gpu::m3`, `Waiting`), each a render pass with a copy of the
picture before it, as many as the deepest pile of them: 171 to 175
passes in two pictures of `daytona2`, 278 and 459 in two of `vs2`. In
one of `daytona2`'s at x4, making the corners took 0.6 ms, encoding 0.5
and wgpu's submission 1.9. The copies are about a fifth of the time to
the GPU's end (19.1 ms, and 15.5 with them left out). Tried and not
kept: copying each run's rectangle instead of one round them all (no
clear gain on this card, and more commands), and a depth buffer without
the stencil (no difference). Fewer turns need another way to mix: the
GPU's own blending rounds where the software picture drops. That is the
large step left for slower GPUs. Not measured: an integrated GPU, macOS
or Windows, and the CRT pass's, the menu's and the overlay's own cost.

### The time an access takes (run)

In the model an instruction takes one unit of time, and the frame
interrupt and the time base count those units. An access by the CPU
that its cache does not meet takes 16 more (`bus::BUS_WAIT`; `m3-boot
--wait N` runs with another figure): one to a device, the backup memory
or the data ROM's banked window, all of which the game's own page table
marks not to be cached ("The game's own map", above). The RAM and the
ROM from `0xFF80_0000` up are marked cached there and cost nothing. So `--steps N` is a length of time, 100
million to the second (166.7 million on the later board), and fewer
instructions than N run in it.

Why there has to be such a time, from `scudj`: its library queues each
block of colours for the 2D device in a ring of 128 (the count at
`0x0010_0070` goes up as `(count + 1) & 0x7F` at `0x3B90`; the queue is
at `0x0010_0A00`), and the frame interrupt's routine writes the queue
out once a frame (`0x3BF8`, `0x3C08`). The loader that fills it
(`0x39FC`) reads a picture's patterns from the data ROM and writes them
to the 2D device, block after block. With accesses that take no time it
loads a race's whole set of 2D pictures inside one frame, more than 128
blocks; the count wraps and the colours of the first 128 are never
written. That was the race's speed, position and map panels drawn as
grey boxes. Traced in the game's code; run with the figures below, the
panels are right from 14 up and grey at 12 and under.

| `--wait` | 0 | 8 | 10 | 12 | 14 | 16 |
|---|---|---|---|---|---|---|
| `scudj`'s race panels | grey | grey | grey | grey | right | right |

The bound is the same whether the fixed ROM window is charged or not
(both were run), so the time that matters is the banked window's and
the 2D device's. Unconfirmed, all of it but that bound: the figure
itself (16 is the bound with a little over; at the model's nominal rate
it is 160 ns), that it is one figure for the ROM and every device, that
cached accesses cost nothing (a miss fills a line from the same slow
memory), and the nominal rate. The bound is for that loader's mix of reads of the data
ROM's window and writes to the 2D device, with the frame every
1,666,668 units. The other sets run as before with it (`vf3a`'s fight,
`scud`'s test menu and the EEPROM it saves, `srally2`'s frames).

The counts under "The other sets" and "The later board" were taken
again with accesses taking time. The other counts this file gives for
a run of so many frames (copies, nodes, polygons, triggers) were taken
before: a run of the same length now stops at a slightly different
moment of the game, and they come out within a percent or two.

### The settings EEPROM (run)

The game's routines bit-bang a serial memory through the control latch:
they put a data bit on bit 5, raise and lower bit 7 as a clock with six
time-base ticks between edges, frame each command with bit 6, and read
replies from bit 5 of `0xF004_0004` while the clock is high. What they
send is a start bit, a two-bit opcode, six address bits and sixteen data
bits: `10` to read a word, `01` to write one (after which they raise the
select line again and wait for the reply bit to go high), and `00` with
address `11xxxx` and `00xxxx` before and after a run of writes. That is
the 93C46's command set in its 64-word, 16-bit organisation (write, read,
write enable, write disable), so the model fits the 93C46 that Model 2
already had (`crates/eeprom`, moved out of `crates/model2` to be shared).
The games read and write it without further changes.
`m3-boot --eeprom FILE` starts a run from a file's contents and writes
them back at the end.

What the games keep in it (read from `scud`'s code, and borne out by a
run: the image worked out from the code is, byte for byte, what the
game saved when its menu was worked) is a block of 0x80 bytes, word k
being bytes 2k and 2k+1, high first: `M3SEGA`, a CRC-16 (polynomial
`0x1021`, from 0) at +6, four bytes that name the game at +8, and two
copies of 0x3A bytes of settings at +0x0C and +0x46. A blank or
damaged EEPROM gets the program's defaults. The games keep a second
copy in the memory at `0xF00C_0000` (their backup memory, 16 bits to a
32-bit word; credits and bookkeeping are there too).

### What a cabinet keeps (run)

Three things outlast the power: the EEPROM, the backup memory at
`0xF00C_0000` (`0xFE0C_0000` on the later board) and the clock.
`m3-boot` and the window keep all three in one file with `--kept FILE`
(`model3::kept`), read at the start and written at the end; `make
m3-play` keeps one a set, `out/model3/SET/SET.kept` (`out/model3/SET.kept`
until 2026-12-20, moved there by the player the first time the set is
played), as do the launcher and `remodel-play --model3 SET` (in the data
folder's `model3/SET/`; the last only since 2026-12-26, with neither
`--kept` nor `--eeprom` given), and deleting it makes a new cabinet (the menu's Factory settings
does so for a running set: docs/play.md, "Factory settings"). The clock goes on from where it stood: it does not run
while nothing does.

The file (format 2, since 2026-12-14) starts with three lines,
`REMODEL-M3-KEPT-2`, `made-by VERSION` (the reModel that wrote it) and
`set NAME`. Then come sections, each a line `NAME SIZE` and that many
bytes (`eeprom` 128, `clock` 16, `backup` 131,072), and last a line
`end HASH`, an FNV-1a hash of everything before it. **The rule: a kept
file loads in every later reModel**, since losing a cabinet's settings
and rankings on an upgrade is not acceptable. A reader takes the sections
it knows and passes over the others. A section that is missing leaves
that part as a new cabinet has it. So a later reModel can add a section
without a new format; a section given another meaning needs a new
format, and the reModel that makes it reads the old one and converts it.
Format 1 (`reM3kpt1`: the EEPROM's size and bytes, the clock and the
backup memory, no set named) is still read. A real `daytona2` file of
format 1, and the format 2 file written from it, run the same 600 frames
to the same state hash. A newer format is refused with a message naming
the reModel that wrote it (the `made-by` line stays second in every
format). A file that is cut short, damaged (its hash), another set's or
of a newer format does not load, and nothing of it is put back. The window
then moves it aside to `SET.kept.unread` (`.unread2` and on), says so and
starts a new cabinet, so the file it writes at the end never replaces one
it could not read; `m3-boot` stops with the message. Both write to
`SET.kept.part` first and rename it over the old file, so a crash never
leaves half a file. `crates/model3/golden/kept-1.kept` and `kept-2.kept`
(a cabinet made up in the test, nothing of a game's in it) must still
load, and this build must still write the second byte for byte
(`kept::tests`).

*Confirmed (by running them):* `daytona2` and `dayto2pe` ask for the
date (`TIME ADJUST`) only when the backup memory is blank; with it kept
they go straight to their attract mode. Fourteen sets started twice from a
file of their own (`vf3a`, `vf3tb`, `lostwsga`, `vs215`, `vs2`, `srally2`, `harley`,
`fvipers2`, and the six below in the window) ran on as they do from
blank.

`scud`, `scuda`, `scudplus`, `scudplusa`, `daytona2` and `dayto2pe`
come set as one of a row of linked cabinets and start again for ever
without the network board. With no kept file the window first works
each one's own test menu, as an operator would, to `LINK ID SINGLE` on
a machine of its own (`kept::alone` has the switches), and keeps the
result; it says so, and does it once.

### Save states (run)

A save state is the whole machine at a moment between two of its
instructions, to go on from later exactly as it would have gone on
(`model3::save`): loaded into a machine built from the same set, the
run that follows is the one that would have followed, to the state
hash. In it: the processor (its registers, TLBs, time base and
decrementer), the RAM and the backup memory, the 3D hardware's
memories and the sheets of pictures the game has placed on them, the
2D device's memory and registers, the SCSI chip, the later board's copy
device, the serial port, the EEPROM, the clock, the scan chain, the
inputs, the frame interrupt's and the status bit's times, the
unscrambling device's block and answer, and what the wait-loop skipping
goes by. Not in it: the ROMs (the program, the data ROM, the model ROM,
the sound boards' programs, samples and MPEG data), the board and its
settings, the logs and counts kept for reports, the scene latched for a
picture (the next trigger latches one), and the translated code: on
load the JIT forgets every block it made from the RAM
(`PpcJit::forget_ram`, which, unlike a page written, does not count
towards giving a page up), and the blocks of the program ROM stay. The
sound boards' state goes beside it (`audio::Sound`: the sound board's
68000, two SCSPs, latch (with it the bank of samples) and link, the music board's own state; the
DSB2's is as Model 2's `topskatr` has it, the second player after it).

A state file (format 2, since 2026-12-14) is six lines, then the rest
zlib-compressed (a state saved with one of the player's cheats on is
format 3, since 2026-12-18: the same lines and a seventh, `cheats
NAME,NAME`, the set's poke table's names, which loading it turns back on;
one saved with none is format 2, byte for byte as before, so older builds
still load it, as Model 2's format 3 and 4; docs/play.md, "Cheats"; a
state of a machine with the network board, `m3-boot --net-board`, is
format 4, since 2026-12-20: a line `net-board on` after the cheats line,
which may be missing, and the board's state after the bus's. A state with
the board loads only into a machine with it, and one without only into a
machine without it, each refused with a message otherwise):

```
REMODEL-M3-STATE-2
made-by v0.20.0-rc2-218-gbd3710c
set vf3a
board first
program 0089d239865185d3
machine 2
```

Those lines say who wrote the file, which set it is of and the board the
build runs that set on. They also give a hash of the program ROM (another
dump of the program would go on otherwise) and `machine`, the layout of
the machine's and the sound boards' states inside (`save::MACHINE`). That
number goes up whenever a field they save is added, removed or reordered,
or comes to mean something else (2 since 2026-12-21: the bus's time the
3D hardware's geometry is done, `geometry_done_at`, interrupt source
`0x08`; states of machine format 1 are refused as older). **The rule, as Model 2's: a save state
loads only into a build of the same machine format; anything else is
refused with a message, never loaded wrongly.** An older state gets "this
save state is from an older reModel (reModel 0.20.0): its format 1 is not
loaded by this version, which loads format 2". A newer one asks for an
update and names the reModel that made it. A state of another set, board
or program is refused the same way. A file's own lines can change without
the machine format changing: format 1 files (a line `REMODEL-M3-STATE-1`
and the set's name) are of machine format 1, and loaded until machine
format 2. A file cut
short or damaged (zlib's checksum) is refused as damaged. A collection's
length in a state can be no more than the bytes left (`state::Reader`),
so a damaged length is an error, not a vast allocation. The tests cut a
file at every length, and each cut is refused without a panic
(`save::tests`).

The golden files hold the rule to account. `crates/model3/golden/state-1.save`
holds the machine of a small program, its devices poked and three frames
in, with sound boards on zeroed chips (DSB2); `dsb1-1.state` has the
DSB1's. Nothing of a game's is in them. The test loads them, checks the
values poked, and checks that a machine and boards made now save the same
bytes. A field added or removed fails the load. A field reordered, or a
change in what the small program does, fails the comparison. Either way
the change must be deliberate: bump `MACHINE`, make the new format's files
with `REMODEL_BLESS=1 make m3-test`, and keep the old ones, which the test
then checks are refused as older. If no field changed, make the files
again at the same format. One thing is not caught: two fields of the same
type swapped when both hold the same value in the small machine (most of
its devices are at rest). An old file's message comes from its lines
alone, so a reModel with a later machine format still says what an old
file is. A state is 21 to 26 MB before compression:
the RAM's 8 MB, PCI device 13's memories (as far as each was written)
and the sheets of pictures, 11.2 MB once a picture is placed, are most
of it. The files are 3 to 7 MB, measured 1,500 frames in (the machine
alone; the window's add the sound boards' 1.1 to 1.2 MB, 0.03 to 0.3
MB compressed):

| Set | File | Of it, the sheets |
|---|---|---|
| `vf3a` | 6.4 MB | 3.8 MB |
| `scudj` | 6.8 MB | 4.7 MB |
| `lostwsga` | 3.2 MB | 1.9 MB |
| `srally2` | 4.8 MB | 3.0 MB |
| `daytona2` | 6.6 MB | 3.9 MB |
| `harley` | 6.0 MB | 1.6 MB |

The sheets are in the state although what is on them came from the
ROMs: the first board's games send nearly all their pictures through
the SCSI chip to the device's picture memory, a piece at a time, and
not by naming them in the model ROM (in 2,400 frames `vf3a` placed 91
pictures so, of 3.9 million words, and one from the model ROM; `scudj`
and `lostwsga` none from it), and the later board's games do both
(`srally2` 466 named and 256 sent, `daytona2` 58 and 69, `harley` 73
and 1). Only the sheets have what was placed; a log of where each
picture came from, played again on load, could leave them out (not
done).

`m3-boot --save-state FILE` writes the machine's state at the end of
the run, or `--save-at N` after N instructions' time, the run going on;
`--load-state FILE` starts from one, after `--kept` and `--eeprom` (so
the state's EEPROM, backup memory and clock are the ones the run has).
The window (`remodel-play-m3`, "A window to play in") saves with F5 and
loads with F9, as Model 2's player does, in `saves/quick.save` in the set's
home (`--home`, by default `SET/` beside the `--kept` file:
`out/model3/SET/saves/quick.save` with `make m3-play`; before 2026-12-16 it
was `SET.save` beside the kept file, and such a file is moved there once).
Leaving the window keeps where the game was in `saves/resume.save` (not
for a `--keys` run, nor when the board model stopped), and `--load-state
FILE` starts the window from a state, after `--kept` and `--eeprom`: the
launcher's quick resume (docs/play.md, "Model 3 sets"). Both are done
between frames on the board model's thread; the sound boards' thread is
asked through the channel that brings it each frame's bytes, so it saves
or loads after the frames before and before those after, in step with
the machine. A file `m3-boot` wrote has no sound boards' state: loaded
in the window, the sound goes on as it was. The gamepad's shoulder
buttons are the gear lever's here, so the pad has no quick save.

*Confirmed (by running them, 2026-12-14):* a run of 2,400 frames that
saves after 1,500 (`m3-boot SET --steps N --save-at M --save-state
FILE`, with 1,666,668 instructions a frame on the first board and
2,777,780 on the later) and a new process that loads that state and
runs the last 900 end in the same state hash, the hash the run that
saves nothing ends in, on the interpreter and with `--ppc-jit`, for
`vf3a`, `scudj` (`scud` its parent), `lostwsga`, `srally2`, `daytona2`
(its cabinet's kept file) and `harley`. In the window, unseen
(`tools/hidden-play`, `--fast`), `--quick-save-at 1000` (1,200) and a
second run with `--quick-load-at 1` end with the same machine state
hash and the same sound boards' state for `srally2`, `scudj` and
`daytona2`, with their music and sound playing over those frames; so
does a load at frame 700 into a machine whose JIT has translated the
RAM's code of its own run. `make m3-test` has a round trip of a small
program on both (into a new machine and into one that ran on first),
every device, the file's checks, `vf3a`'s boot on the JIT, and the
sound boards of `scudj` (DSB1) and `srally2` (DSB2) going on to the
same samples (the last two with the ROMs there).

*Confirmed again with format 2 (2026-12-14):* with `--ppc-jit`,
`m3-boot` saving at frame 1,500 and a new process loading that state for
the last 900 frames end in the hashes of the unbroken runs: `vf3a`
7a36515af7937385, `scudj` (parent `scud`) 82dc64e0e541d24e and `srally2`
4ef78c54c6b7f4b8. In the window, unseen, a run with `--quick-save-at
1000` to frame 1,200 and a new process with `--quick-load-at 1` end with
the same machine and sound boards' hashes: `srally2` 24d376c1dd3f1f37 and
c7a27bc195a7b21c, `scudj` 094bbf75da2697f6 and 97cc5eb8cd0ffb62. A
`vf3a` state loaded into `scudj` and a file cut short are each refused
with their message. A kept file cut short was moved aside as `.unread`,
and the cabinet started new.

*Not checked:* F5 and F9 by hand in a window someone watches and
listens to (nobody has); what the audio device plays over a load (the
samples queued for it are dropped, so a short gap is expected).

### Inputs (run)

The byte ports after the control latch, from the routines that read
them and the games' own input tests, which name every switch. A switch
reads 0 while it is held (the games invert each byte), so a cabinet
with nothing held gives `0xFF`; until the model had these ports its
zeros read as sixteen switches held.

| Port | What |
|---|---|
| `0xF004_0004` | Eight switches, of two sets: the cabinet's with the control latch's bit 0 clear, the board's with it set. The routine reads both, one after the other, every time |
| `0xF004_0008`, `0xF004_000C` | Eight more each: the players' controls (per game: `docs/games/vf3a.md`, `docs/games/scud.md`). In the racers `+0x0C` is the drive board's answer, read every frame: the test menus show it as the answer to `0xD5`/`0xD6`, and `scud` treats `0xE1`-`0xE3` as the board's errors (*run* and from the code; the model's `0xFF` makes no error) |
| `0xF004_0010` | Written: a byte for another board. In the racers it is the drive board's command (`scud`, `daytona2`, `lemans24`: a class in the high nibble and a level in the low, `0x8x` the test menu's motor commands, `0xCx` the game's state, `0xDx` a query answered on `+0x0C`, sent on change; `srally2`'s and `eca`'s a byte every frame, a force as a sign in bit 6 and a level of six bits); `vf3a`'s and `vs2`'s go to an output board its OUTPUT TEST calls 1P and 2P SIDE CHECK, at most a byte a frame from a queue; `harley` never writes it (*run*, `docs/force-feedback.md`, section 7). Kept, nothing answers but the stand-ins below; the force feedback tap reads it (`Bus::ff_tap`, `m3-boot --ff-log`, docs/force-feedback.md, section 6 "Model 3"). `srally2`'s steering test wants each of `0xF0`-`0xFF` echoed on `+0x0C` and says `CONNECTION FAILED !!` without it. The racers' drive boards (`scud`, `daytona2`, `lemans24`) are Z80 boards whose program is in the set, unused by the model: it takes the byte at its own port `0x28` and writes the answer at `0x29`; `scud`'s and `daytona2`'s drive the motor for `0x5N` the way of the test's ROLL RIGHT and for `0x6N` the way of ROLL LEFT (*code*, docs/force-feedback.md, "Which side 5 and 6 push"). `swtrilgy` (its lever's board) and `magtruck` write it every frame too (docs/force-feedback.md, "`swtrilgy` and `magtruck` surveyed") |
| `0xF004_0014` | Written: bits 0 and 1 the two coin meters, bits 2 to 7 lamps (`scud`'s output test calls them that). The player's bezel lamps read the byte last written, as the signal tables' register `0x14` (`model3::signals`, docs/bezels-reference.md, "Signals by game") |
| `0xF004_0018` | The eight DIP switches on the board, 0 for on |
| `0xF004_003C` | The dials: a write starts from the first, and each read gives the next of eight |
| `0xF004_0020`, `0xF004_0038` | `0x4E` and 0 written once at start-up. Unknown |

| Set | Bit | Switch |
|---|---|---|
| The cabinet's | 0, 1 | Coin chutes 1 and 2 |
| | 2, 3 | Test, service |
| | 4, 5 | Start 1 and 2 |
| | 6, 7 | Unknown (`scud`'s generic test calls them SW #1 and #2) |
| The board's | 7, 6 | The board's own test and service buttons |
| | 5 | The settings EEPROM's data out |
| | 0-4 | Not used by the games run |

The library the games share keeps, of the 32 switches as one word (the
cabinet's in bits 0-7, then the two further ports, the board's in bits
24-31), what is held, newly pressed, released and changed, at
`0x0010_0080` (sampled by the main loop) and `0x0010_0090` (by the
frame's interrupt): there is no debounce, and a switch held for one
sampled frame is seen. Coins count when they are let go.

With these, `m3-boot --keys SCRIPT` works a set's switches
(`900:test*4` holds test for four frames from frame 900; names in the
usage text), `--dips` and `--dials` set the DIP switches and dials.
Seen so: `vf3a`'s and `scud`'s test menus, `vf3a` taking two coins
(`Credit 2/2`, `Press Start Button`) and start (its character select,
counting down). Unknown: the switches marked so, what `vf3a`'s bytes at `+0x10` are for
(the racers' are their drive boards'), and what the DIP switches do.

Two stand-ins for boards some games have beside the switches
(`inputs.rs`), both from the games' code and *unconfirmed* as what the
boards do:

- `skichamp`'s drive board: each frame it writes `0x5E` to `+0x20`,
  reads `+0x0C` and writes `0x4E` again, and sends its commands to
  `+0x10`. With `0x5E` written the model's `+0x0C` reads `0xCE` after a
  0 is sent and `0xFF` after anything else, the two answers its
  start-up check waits for (`docs/games/skichamp.md`).
- `getbass`'s and `bassdx`'s I/O board check: for the bytes it sends
  to `+0x10` (`0xF0` to `0xFF`, `0x0F` to `0xEF`) `+0x08` reads one bit
  lit as its table wants and the top four bits of `+0x04` the same as
  `+0x08`'s (`docs/games/bass.md`). Given in those two sets only
  (`rom::IO_LOOP_SETS`). After the check they send `0xC0` and wait
  (`MACHINE INITIALIZE`) for bit 4 of `+0x04` to read low, as a held
  switch: the model reads it so for as long as `0xC0` is the last byte
  sent (`inputs::MACHINE_INITIALIZE`, 2026-12-15); what the board does
  meanwhile is unknown.

The games' own tests are a check of the model. `vf3a`'s, by its test
menu (`900:test*4`, then `service` so many times from frame 1,200, 30
frames apart, and `test`):

| Test | On the model |
|---|---|
| CPU MEMORY TEST | Its CPU ROM TEST says `GOOD` for all twenty chips, with a sum for each (`IC. 1 a4a3` to `IC.20 043f`): the data ROM's banks and the program are read right |
| VIDEO MEMORY TEST | Its VIDEO BOARD ROM TEST says `BAD` and `0000` for all sixteen chips, `IC.26` to `IC.41`. It asks the chip the scan chain calls Venus (chip 7) for each sum: eight rounds of instructions `0x0C`, `0x0F` and `0x16`, which the model's chain does not have (it answers them as a bypass). Unconfirmed: what each instruction is, and how the chip sums a ROM |
| BOUNDARY SCAN TEST | Runs and counts 10,241 errors (every bit it expects back reads 0): the chain's model is enough for the boot's check of the chips' IDs and not for that |
| TIMER TEST | The time counts; BATTERY CHECK and RTC CHECK say `O.K.` ("The clock", below) |

The others (INPUT, OUTPUT, SOUND, C.R.T.) were not run to a result.

### The serial port (run)

At `0xF008_0000` (a data byte) and `0xF008_0004` (a control byte). The
start-up writes the control byte `0`, `0`, `0`, `0x40`, `0x4E`, `0x37`:
a reset, a mode and a command as an 8251's datasheet has them (going by
memory of it, not checked). The games send their sound commands through
it: a command is a word put in a queue of 32, the first one queued
writes `0x27` to the control byte, and interrupt source `0x40`'s
routine (`vf3a`: `0x2608`) writes the queue's next byte to the data
port, three bytes to a command (the word's top byte is skipped), and
`0x06` to the control byte when the queue is empty. So bit 0 of the
command is "send", and the source is up while the port may send and has
nothing on its way; the routine waits for it to drop after its write.
`srally2`'s routine (`0x0007_76B0`) also reads the control byte and
sends only when its bit 7 is set, so that bit says the port can take a
byte; the other bits read 0 in the model (an 8251 has that in bit 0, by
memory of its datasheet: unconfirmed which chip this is).

The model (`serial.rs`) does that, a byte taking 32,000 instructions
(unconfirmed: a MIDI byte's time at the model's nominal rate, and MIDI
is a guess from the look of the commands, `A0 13 0B`, `A0 12 1B`).
Without it `vf3a` stopped after some 2,000 frames with its queue full.
The first byte sent is a lone `0xFF`, when the source is first enabled
with nothing queued; whether a board sees that is unknown. The sound
board's model takes them from a file ("The sound board", below), not
as the game runs. `m3-boot --sent N` lists the last bytes
sent.

The port also reads. `magtruck` sends `A0 10 10` at start-up (`COUNTRY
CHECKING NOW`, its routine at `0x0014_B244`) and waits for three bytes
back at the data byte, each when bit 1 of the control byte is set. Its
own sound program, run on the sound board's model (`m3-sound`), answers
`B0 01 00`. The model gives that answer to that question, the first
byte a million instructions after the question and the others a byte's
time apart (`serial::ASKS`, `serial::ANSWERS`); without it `magtruck`
waited for ever. Only the answer to that one question is modelled: the
sound board's model does not run beside the game.

## Devices seen but not modelled (run)

What the games touched outside the map, with what it looks like. None of
the identifications is confirmed.

| Address | Seen | Looks like |
|---|---|---|
| `0xF8FF_F000`-`0xF8FF_F0FF` | `vf3a`, `scud`: 23 writes at reset, little-endian, to offsets `0x04`, `0x70`, `0x80`-`0x9F`, `0xA0`, `0xA8`, `0xAC`, `0xBA`, `0xBB`, `0xC0`, `0xC4`, `0xF0`-`0xFF` | The configuration registers of the board's PCI bridge and memory controller. The offsets are those of Motorola's MPC105 (command, power management, memory boundaries and enables, PICR1/2, error enables, MCCR1-4), going by memory of its manual, not checked against it. If so, the game enables one memory bank ending at `0x001F_FFFF`, which agrees with its page tables |
| `0x8400_0004`-`0x8400_0020`, `0x8800_0000`-`0x9C00_000B` | PCI device 13's other status words and its memories and trigger (above) | The 3D hardware, very likely |
| `0xF004_0020`, `0xF004_0038` | `0x4E` and `0` written at start-up | unknown |
| `0xF014_0000`-`0xF014_003C` | The clock chip and the battery's two lines: `vf3a`, `scud` and `scudj` read and write its registers four bytes at a time | **run**: "The clock", under The later board, below |
| `0xF010_0000`-`0xF010_003C` | Bytes written at start-up to `+0x00`, `+0x04`, `+0x1C`, `+0x3C`; the halt and fault routines write codes to `+0x1C` (and `+0x3C`) in step with the time base | A block of byte-wide control registers; the bank register, the scan chain's two bytes and the interrupt bytes are among them |
| `0xC000_0000`-`0xC003_FFFF` | `scud` sets: `0` written to `0xC001_0180`, `0x5555_5555` written to `0xC000_0000` and read back; nearly every later game the same or `0xDEB0_0BED` (`srally2`: `0xAAAA_0000` at `0xC002_0000`) | **The network board** (2026-12-20, *code* and *run*): its 64 KB shared memory, its registers (little-endian half-words, one per word, at `0xC001_0000`; `0x0180` holds its 68000 in reset) and its program memory, into which the game uploads the board's 68000 program from its own program ROM. Not modelled: docs/model3-link.md. The `vf3` sets have their SCSI chip at that address instead |

## The other sets (run)

| Sets | With the model as it is |
|---|---|
| `vf3a`, `vf3c` (+`vf3a`), `vf3tb` | As above: they run their frames for as long as they have been run (18,000 frames for `vf3a` and `vf3tb`). `vf3tb`'s `--frames` show its warning, its logo and its own attract fights and close-ups. Both others play from a coin with `vf3a`'s keys (`docs/games/vf3a.md`): `vf3c` shows `FIRST MATCH`, `VS JACKY`, `Round 1`, a fight and `K.O.`; `vf3tb` a fight of teams of three in a hall of its own, and `K.O.` |
| `scud`, `scuda` | The same boot, with their own chip versions and the SCSI chip at `0xF900_0000`. From a blank EEPROM they stop at a network check and start again, every 439 frames: their default settings say LINK ID MASTER, the check finds no network board (no memory at `0xC000_0000`), prints `NETWORK BOARD NOT PRESENT` and `CANCELLED`, and the code restarts the game. With LINK ID set to SINGLE in their test menu, as an operator would (`docs/games/scud.md`), they run their attract mode like `scudj`, whose default is SINGLE, and play a race from a coin with `scudj`'s keys |
| `scudj` | Runs its frames: 11,633 copies of 93 MB and 1,437 triggers in 1,800 frames, and a scene with cars in it (above) |
| `scudplus`, `scudplusa` (+`scud`) | Run as far as `scud` does, to the same network check and its message; with LINK ID set to SINGLE in its test menu, both run their attract mode, cars on a course laid out indoors, and play a race from a coin with `scudj`'s keys (`docs/games/scud.md`). They start only on a bridge that says it is vendor `0x1057`, device 1 (PCI device 0, configuration register 0, read two bytes at a time at `0xF0C0_0CFC` and `0xF0C0_0CFE`); anything else and the ROM sits in a one-instruction loop at `0xFFF0_015C`. `scudplusa` asks once at `0xFEC0_0CF8` too |
| `srally2` | 8 MB program and a 64 MB model ROM, for a later board (below). It runs its frames for as long as it has been run (1,800 frames): 214,964 copies of 13.4 million words through its PCI device 13, 1,672 triggers, 657 pictures on the sheets, and a scene of 32 views, 5,376 nodes and 1,112 models of 25,447 polygons. `--screen` shows the SEGA logo (frames 600 to 900), then banners and people under a sky with `INSERT COIN(S)`, `CREDIT 0` and `© SEGA 1998` on the 2D layers (frames 1,000 to 1,200), then the course with the cars driving it; from a coin it plays a stage (`docs/games/srally2.md`). It waits on nothing but its frames |
| `srally2x` (+`srally2`) | The same on its own program: 286,897 copies of 13.0 million words, 635 pictures, 32 views, 1,249 nodes and 1,120 models of 26,093 polygons in 1,800 frames. Its `--frames` show the same logo and attract mode as `srally2`'s, and it plays a stage from a coin with `srally2`'s keys (`docs/games/srally2.md`): `SELECT GAME`, `NAME ENTRY`, `DESERT START!!`, the count and the stage, driven, in another car |
| `srally2p`, `srally2pa` (+`srally2`) | Start on the later board and stop on a message of their own after 2 seconds: `MALLOC FAILED IN DupRamObjA2SDRAM();`. Their programs look for models in the data ROM where the set's data chips, which are `srally2`'s, hold other things (`docs/games/srally2.md`) |

All twelve sets end 1,800 frames from reset in the same state with the
program translated as on the interpreter (`m3-boot SET [PARENTS]
--steps 3000002400`, or `--steps 5000004000` for the later board's
four, with and without `--ppc-jit`: the same state hash each), in a half to three quarters of the time (`srally2p` in under a
third).

In the window (unseen, with sound, the program translated), 20 to 70 s
each:

| Sets | Board model a frame | Late frames, and the sound |
|---|---|---|
| `srally2`, `srally2x`, a coin and a stage driven by script, 60 s | 5.4 ms | 3 late frames; the sound never ran dry |
| `vf3a`, `vf3c`, `vf3tb`, a coin and into a fight, 50 s | 7.9 ms (`vf3tb` 6.4 ms) | about 100, all in the start-up tests; dry 5 times in the first 3 s |
| `scudj`, a coin and a race, 70 s | 6.6 ms | 104, in the start-up tests; dry 4 times in the first 2.7 s |
| `scud`, `scuda`, `scudplus`, `scudplusa`, a blank EEPROM, 30 s | 5.1 ms | 400: the start-up tests again at every restart after the network check (above); dry there each time |
| `srally2p`, `srally2pa`, 20 s | 4.8 ms, 10.2 ms | 2 or 3; never dry |

The pictures at the end of `srally2`'s, `scudj`'s and `vf3tb`'s runs are
a stage being driven, a race and the `FIRST MATCH` card.

### The sets added later (run)

Six of them were run, 3,000 to 6,000 frames each from a blank EEPROM
(`m3-boot SET --ppc-jit --frames DIR`); the rest only as far as the
table says. What each needed of the model is in the sections named.

| Set | Board | With the model as it is |
|---|---|---|
| `vs215` | first (2 MB program) | Ran as it was: its attract mode, the scoreboard and a match (`docs/games/vs2.md`) |
| `lostwsga` | first (2 MB) | Its warning, logo, title and attract mode, once the model had what is under "What `lostwsga` asks of the first board" below (`docs/games/lostwsga.md`) |
| `vs2`, `vs299b` | later (4 MB) | Their attract mode (`vs299b` as far as its ranking, 3,570 frames, where it calls the device below and stops): the scoreboard, a match, the ranking, how to play (`docs/games/vs2.md`). Needed all of "What the later board's other games ask", below |
| `harley` | later (8 MB) | Its stand-alone message, a bike turning in a showroom, its logo and title, and its attract mode's ride with the speed, the map and the score, 7,000 frames without a stop (`docs/games/harley.md`). Needed its 2 MB chips loaded, a list's entry read as one node, textures of eight bits and a picture's sizes sent apart (all below). Some of its title's letters come out stretched across the screen (not looked into) |
| `fvipers2`, `fvipers2o` | later (8 MB) | Their warning, logo and title, an attract mode in 3D (the fighters one by one over the credits) and a fight from a coin (`docs/games/fvipers2.md`). Needed the stand-in for the block device (below) and the later board's chip versions, which their programs keep packed. Their sample chips have no socket in their names and were not loaded until 2026-12-15 (`rom::PLACED`; `docs/games/fvipers2.md`, "Sound"): the sound was all but silent |
| `vs298`, `vs299`, `vs299a`, `vs299b`, `vs2v991` | later (4 MB) | Each calls the device at `0xFE18_0000` (102 words in) and, without its answer, went wrong later with its stack a word out. With the stand-in (below) `vs299a`, `vs299b` and `vs2v991` run their attract mode on and on and the first two play a match from a coin (`docs/games/vs2.md`); `vs298` stops 1,567 frames in for one byte of its program ROM file; `vs299` (programs only) with `vs2`'s other chips makes no call and shows nothing but black (6,000 frames), and with `vs2v991`'s (the '99 data, as `vs299a`'s and `vs299b`'s) plays a match from a coin as they do (2026-12-14) |
| `vs29815`, `vs29915`, `vs215o`, `lostwsgo`, `harleya` | as their parents | Run as their parents do, 10,000 million instructions each (3,460 to 5,505 triggers); their pictures were not looked at |
| `daytona2` | later (8 MB) | Its system program's checks, then (the clock set with the service and test buttons) its game: as `LINK ID MASTER`, which a blank EEPROM gives, `NETWORK BOARD NOT PRESENT` and a restart, over and over; as `SINGLE` its attract mode and a race from a coin (`docs/games/daytona2.md`). Needed the last four points of "What the later board's other games ask" and a stand-in for the routine its block device gives it |
| `dayto2pe` | later (8 MB) | As `daytona2`: the restart as `MASTER`, its attract mode and a race from a coin as `SINGLE` |
| `lemans24` | first (2 MB) | From blank its settings say `SLAVE` of a linked pair and it shows `CHECKING NETWORK` for good; set to `NO LINK` in its test menu (`kept::alone`), its attract mode and a race from a coin, 9,000 frames (`docs/games/lemans24.md`). Nothing changed in the model |
| `dirtdvls`, `dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj` | later (8 MB) | Their attract mode and a race from a coin, 8,000 frames (`docs/games/dirtdvls.md`). They unpack their 2D pictures through the block device (78 calls, number `0x4D33`, more words read than given), which the model does not have: those pictures are wrong. `dirtdvlsa`'s program chips have no socket in their names (`rom::PLACED`) |
| `eca`, `ecau`, `ecaj` | later (8 MB) | Need a drive board's answer to a check at start, which a loopback stands in for (`inputs::Inputs::loopback`); then their title and attract mode under a screen of random letters, the game's own sign that its check of the block device failed. `eca` stops in the boot ROM's fault loop 1,450 frames in, after a coin and start; `ecau` in its attract mode; `ecaj` jumps to 0 (`docs/games/eca.md`). `eca.zip` holds two programs (`rom::CHOSEN`). *Since 2026-12-15:* the stand-in finds the answer `eca` keeps (as it does `oceanhun`'s, which uses the same number), and all three play their first case from a coin to its end, with no letters and no stop ("The experimental titles: what stands in each's way") |
| `ecap` (+`eca`) | later (8 MB) | Makes no call to the block device: its attract mode and its first case from a coin, 9,000 frames. Its chips are named `qq.ic13` and on (`rom::PLACED`); its `qq.ic21` is no sound program, and it takes `eca`'s (2026-12-15; `docs/games/eca.md`, "Sound") |
| `swtrilgy`, `swtrilgya` | later (8 MB) | Its SEGA and LucasArts logos, an attract mode in 3D (the duel with Vader, the title, an X-wing over the Death Star), and from a coin the stage select and a stage flown and fought (`docs/games/swtrilgy.md`). Needed its music chips told from the program's (`The music board`), the lever's board's answers and the block device's stand-in to find a text kept with no lengths (both below) |
| `swtrilgyp` | later (8 MB) | Ran as it was (a prototype: no music board, no call to the block device): its attract mode, and a stage from a coin |
| `oceanhun` | later (8 MB) | Its warning, an attract mode in 3D (the sea, the ship, the monsters' bounties) and from two coins the first stage, with CONTINUE when the lives are gone (`docs/games/oceanhun.md`). Its data ROMs are 8 MB chips in sockets 5 to 16 and none in 1 to 4, which the model took as it was. Needed the block device to read back what is written to it and to find a text kept with no lengths (below) |
| `lamachin` | later (8 MB) | Its warning, its own start-up checks (`GB2 System Initializing`), an attract mode and from a coin a stage played (`docs/games/lamachin.md`). Ran as it was; it uses the block device for something the stand-in cannot give (below), and two of its screens are noise |
| `vf3` | first (2 MB) | Ran as it was: as `vf3a`, its attract mode and a fight from a coin (`docs/games/vf3a.md`) |
| `spikeout`, `spikeofe` | later (8 MB) | `spikeout`: its logo, attract fights, title and how to play, and from a coin the choice of fighter and the first stage; `spikeofe` its attract mode; both with their music (`docs/games/spikeout.md`). Needed the block device's kept answer taken without padding (below). Each fighter's textures come from its own block of the second sheet, chosen by the node's word 2 (since 2026-12-14; `docs/games/spikeout.md`); its black shapes are colour-number polygons whose table is not placed (`docs/games/spikeout.md`, "What still looks wrong") |
| `von2`, `von2a`, `von2o`, `von254g` | later (8 MB) | Ran as they were: a long start-up (some 5,200 frames), the warning, logo and an attract mode with the robots in 3D (`docs/games/von2.md`). Their 2D pictures are rubbish: they come from the block device (below), which is not stood in for; a coin and start changed nothing |
| `magtruck` | later (8 MB) | Its logo and attract mode, and from a coin the ride's start, `GO!` (`docs/games/magtruck.md`). Needed the serial port's answer to its country check ("The serial port"). Its 2D tiles are rubbish, as `von2`'s |
| `skichamp` | later (8 MB) | Its checks, attract mode and from a coin the choice of skier and a run down the first area (`docs/games/skichamp.md`). Needed its two middle program chips swapped (`rom::SWAPPED_SETS`) and a stand-in for its drive board ("Inputs") |
| `bass` | first (2 MB) | Ran as it was: its attract mode and from a coin a cast and a fish caught on the line (`docs/games/bass.md`) |
| `getbass`, `bassdx` | first (2 MB) | Stopped at `IO BOARD ERROR` until the model gave their I/O board check's pattern ("Inputs"); both then waited at `MACHINE INITIALIZE` until start was held, which the I/O board's stand-in now answers ("Inputs", 2026-12-15), and run their attract mode and a game from a coin (`docs/games/bass.md`) |

#### What `lostwsga` asks of the first board

- **The byte registers as words.** It reads and writes the control
  latch, the switches, the interrupt enable and the serial port's
  status with word instructions, some byte-reversed (`stwbrx`), where
  `vf3a` and `scud` use bytes: the register's byte is the word's top
  one (its code tests the latch's bit 0 as the word's bit 24). The
  model takes a word at any of those registers so (`bus::byte_register`).
- **The EEPROM is busy after a write.** Its write routine
  (`0x0011_A618`) raises chip select after a write, clocks, and waits
  for the data line to read low before it waits for it to read high.
  The part's manual has the line low while it writes. The model's part
  writes at once, so the bus shows the line low for the next four
  looks at it after a write (`EEPROM_BUSY`: a number that works, not a
  time). `srally2`, which writes its EEPROM too, ends 1,350 frames in
  with 15 bytes of RAM different for it (counters), and the same
  screen.
- **A script starts when its pointer is written.** It never writes the
  SCSI chip's mode register, so manual start (bit 0 of `+0x38`) is
  clear, and it starts a copy by writing the script's address to
  `+0x2C` alone, then waits for bit 0 of `+0x14`. That is the chip as
  its manual has it; the other games set manual start and start by
  `+0x3B`.
- **Device 13 says what it is, and is there unasked.** Its code at
  `0x0011_971C` reads configuration register 0 of PCI device 13 and
  goes on to use the 3D hardware only if it reads `0x16C3_11DB`
  (vendor `0x11DB`, Sega's; device `0x16C3`). It then writes the
  command and the address the other games write, but its first
  frames' data go out before that, so the device answers at
  `0x8000_0000` from reset in the model.
- **The serial port's status** is ready in bit 0 here (the routine at
  `0x0011_87E8` waits on it) where `srally2` tests bit 7. The model
  reads `0x85` when free: bits 0 and 2 as an 8251's manual has them
  (by memory), and `srally2`'s bit 7.
- **Pictures of 8-bit points.** The three bits that are all set in
  the word sent with a 16-bit picture are 1 or 2 for a picture of
  8-bit points, four to a word (a quarter the words for the size),
  first in the top byte. It sends both kinds to the same places: they
  are the two bytes of the sheet's points, which a polygon's codes 5
  and 6 pick ("Textures of eight bits", below). Kind 1 is the low
  byte: the other way round the shadows under its raptors are noise.
- **Pictures named in the model ROM in three words.** It writes three
  words at `0x9000_0000`, `+4` and `+8` (630 writes in 4,650 frames):
  where the points are in the model ROM, the word that says where
  they go, and the length, the three the later board's games send by
  their copy device. `vf3a` and `scud` write one, the address of the
  ROM's own two words in front of the points. All its scenery's
  pictures come this way, to the second sheet: without them its
  attract mode was black but for the sky and the creatures.
- One of its routines (`0x0011_74E0`, which copies the nine status
  words) doubles its destination pointer after each word (`add r4, r4,
  r4` where a step of four was meant), so eight of the nine go to
  addresses that are nothing in the model and are counted as unknown
  writes, 6,956 each in 3,000 frames. The game's own slip; what the
  board does with them is unknown.

#### What the later board's other games ask

- **Which board.** `vs2`, `harley`, `fvipers2` and `daytona2` hold the
  code for both boards, as `scudplusa` does: their reset code asks the
  bridge at the later board's ports first and the first board's
  second. The model cannot tell by the code alone, so a program of 4
  MB or more with both is taken for the later board's (the first
  board's seen are all 2 MB). A guess that fits the 18 sets here.
- **The bridge's device number.** That reset code (`0xFFF0_0118` in
  `vs2`) reads the bridge's vendor (`0x1057`) and then its device
  number, and goes on only with 2 at the later board's ports or 1 at
  the first's: the next bridge of the same maker. The model's later
  bridge says 2.
- **The copy device says when it is done, and interrupts.** `vs2`
  writes 1 to `+0x0E` at set-up where `srally2` writes `0x80`, and
  does not wait on bit 7 of `+0x0C`: it starts a copy and waits for a
  flag its interrupt handler clears. The handler (`0x3028`) reads
  `+0x0C`, and if bit 0 is set writes 1 to `+0x0D` until it reads
  clear, then starts the next piece of a list or clears the flag. So
  bit 0 of `+0x0C` is "a copy is done", `+0x0D` acknowledges, and bit
  0 of `+0x0E` asks for the interrupt. The model raises the CPU's
  line for it under the same enable bit as the SCSI chip's (`0x20`;
  which bit gates it is unconfirmed, the handler being called whatever
  the status byte says).
- **The copy device turns bytes round only when asked.** `vs2`'s
  tables in RAM are words low byte first, as the first board's games
  keep theirs for the SCSI chip to move, and `srally2`'s are words as
  its CPU has them. With every copy turned round, as `srally2` needs,
  `vs2`'s trigger arrives as `0xADDE_ADDE` and its scene is empty; with
  bit 7 of `+0x0E` (`srally2`'s `0x80`) taken as "turn each word
  round", both games' scenes are right. A reading by those two.
- `vs2` also finds the SCSI chip (it asks for device 14's numbers) and
  sets it up, and uses the copy device all the same.
- **The byte order is set copy by copy.** `daytona2`'s copy routine
  (`0x2690`) takes the top bit of the count it is given, puts it in
  bit 7 of `+0x0E` and writes the count without it: the same bit, so
  the reading above holds for a third game.
- **The backup memory is at `0xFE0C_0000`**, 128 KB, the first board's
  `0xF00C_0000`. `daytona2`'s system program tests all of it at start
  (`0xDAF0`: two patterns written and read back at each word) and
  halts with `BACKUP RAM : UNREADABLE.. HALTED.` if any fails. The
  model kept what was written there and read zeros back (its read
  path looked for memory before it moved the address): corrected, and
  `srally2` and `vs2` read it too (what they do with it was not looked
  at; `srally2`'s run differs in its state hash and not in its
  picture).
- **The chips' versions, checked apart.** `daytona2` compares each
  chip's ID with the version masked off and then the version on its
  own (`0x0001_2D74` and on; error `(19) JUPITER ASIC HAS A DIFFERENT
  ID CODE` and its fellows 15 to 18): Mercury 4, Venus 3, Earth 4 or
  5, Mars 3, Jupiter 4 or 5. The model's chain says 4, 3, 4, 3, 4 for
  a program that masks every ID it compares (`scan::VERSIONS_APART`);
  its screen then reads `ASIC REVISION : 2.0` and `VIDEO BOARD : ONE
  PROCESSOR`.
- **Bigger data ROMs, further apart.** `daytona2`'s chips in sockets 1
  to 8 are 8 MB each where every other set's are 4: its first two
  groups are 32 MB. Its bank routine (`0x3310`) holds a word
  (`0xFFCC_0040` at `0x0071_200C`) whose top 16 bits say which banks
  there are (four in each of the first two groups, two in each of the
  others: the chips it has) and whose bits 5-6 are a shift, 2 here.
  The register's value is the bank's low two bits shifted by that plus
  its high two, inverted, in four bits: with a shift of 1 that is the
  three-bit value the other games write, and with 2 each group is 32
  MB on. The model takes four bits and 32 MB groups for a set with any
  group of the bigger chips (`Roms::data_stride`); what a 16 MB group
  shows in its upper half is unknown (itself again, in the model).
  `dayto2pe` has 4 MB chips in all sixteen sockets and the same shift
  of 2 (it writes `0xFB` and `0xFA` for its second group's banks): the
  spacing is the board's, and a game has it from a table of its own
  (`0x000E_9D20` in `dayto2pe`, read at `0x3278`). The model cannot
  find that table in a program, so `dayto2pe` is named
  (`rom::WIDE_SETS`).
- **Smaller data ROMs.** `harley`'s chips in sockets 13 to 16 are 2
  MB each: a group of 8 MB. Its 2D pictures' table is there (at the
  window's `0x10`, with bank 7 chosen: the register written `0xF8`),
  and without the group a picture's size read as nothing sent a copy
  to the 2D hardware off the end of the RAM, 2,470 frames in. The
  model shows such a group twice in its 16 MB, so it is at bank 6 and
  bank 7; the game asks for 7 only, so that it is at 6 too is
  unconfirmed.
- **A list's entry is one node.** In `harley`'s ride some nodes a
  list names have a link on to an earlier entry of the same list (at
  `0x80_0C62`, on to `0x80_0C4E`, whose link down is the list
  itself): followed as nodes beside it, the walk goes round until it
  gives up, and the city was not drawn. In `vf3a`, `scudj`, `srally2`,
  `vs2` and `vs215` no node a list names has a link on (0 of 96 to
  1,240 entries in a frame of each). So the walk takes a list's entry
  as that node alone (`scene::Walk::nodes`); `harley`'s scene then
  has 4,039 models where it had 173. What the link is for there is
  unknown.
- **Textures of eight bits.** Codes 5 and 6 in bits 7 to 9 of a
  polygon's word 6 are eight bits of grey, the point's low byte and
  its high: a point holds two such pictures. `harley`'s sheets seen a
  byte at a time are pictures in each byte (faces, numbers, signs)
  where as 16-bit colours they are noise, and its walls, tyres and
  wheels are of these codes. Which code is which byte is by the
  picture: the other way round its wheel and its traffic light are
  noise. (The model had both as 16-bit colours; `vf3a`, `scudj`,
  `srally2`, `vs2` and `lostwsga` draw the same frame as before to
  the byte, so they use neither where looked.)
  A point of 255 is see-through on a polygon whose see-through bit
  (bit 31 of word 6) is set. By the pictures: in a frame of
  `lostwsga`'s first stage the five pictures of 8-bit points on
  polygons with the bit are a tree and a bush on a surround of 255
  (59% and 33% of their points) and three with no 255 at all, and the
  nine on polygons without it have none; its trees stood on squares of
  their polygon's green, and `harley`'s speedometer on a white square.
  Four bits of grey have such a value too, 15. *Confirmed (by the
  data):* `harley` is the one game seen with four bits of grey
  (codes 1 to 4, no number in bits 0 to 2) on polygons with the bit:
  649 polygons of 133 models in 27 frames of its ride and its attract
  mode. The 18 pictures they use are each a shape on a surround of
  15, 13 to 91 in 100 of their points: a post and a rail, a frame
  with crossed braces, shop signs (`ROME'S UPHOLSTERY`, `TACOS`,
  `POLICE`, `H&R BLOCK`), a road sign's place names, a gull, a
  pigeon. Drawn solid, the railing beside the start of the ride (three
  models, `0xCA8352` and two more, 950 long) was a dark wall a
  quarter of the screen wide; with 15 see-through it is a wire fence
  with the lawn behind it (`draw::seen`, and the GPU's `one`).
  `scudj` and `daytona2` have four bits of grey without the bit, and
  are as they were.
- **A picture's sizes sent apart.** Bits 24 and 25 of the word sent
  with a picture say which sizes follow: 0 all of them (a third more
  points than the full size has), 1 the full size alone, 2 the
  smaller sizes alone, from the half size down (a third as many).
  `harley` sends 55, 50 and 50 of the three in 5,000 frames, and
  `lostwsga` sends the last two too (208 of its sends were not taken
  for pictures before). Without the third kind a picture kept the
  smaller sizes of whatever was at its place before, and `harley`'s
  road was a rainbow from a little way off.
- **A device that turns one block of words into another: not
  modelled, stood in for** (`crates/model3/src/unscramble.rs`).
  Registers at `0xFE18_0000` and `0xFE1A_0000` (the first board's
  `0xF018_0000` and `0xF01A_0000`), all words low byte first. A game
  writes zero to `0xFE1A_0014`; a block of 16-bit words, one a word,
  from `0xFE18_0000` up; zero to `0xFE1A_0010`; a 16-bit number of its
  own to `0xFE1A_0018`; then reads `0xFE1A_001C` once and throws the
  word away, and for each 16-bit word of the answer waits for bit 0 of
  `0xFE1A_0000` to be clear (given up after some 266,000 looks) and
  reads `0xFE1A_001C`. The routine says whether it got them all.

  | Sets | Number | Words in | Words of answer | What the game does with the answer |
  |---|---|---|---|---|
  | `vs298` | `0x0726` | 102 | 100 | Compares it with a text it keeps |
  | `vs299a`, `vs299b`, `vs2v991` | `0x8012` | 102 | 100 | The same text, the same way |
  | `fvipers2`, `fvipers2o` | `0x0220` | 65 | 64 | Compares it with a text it keeps |
  | `daytona2`, `dayto2pe` | `0x6671` | 270 | 268 | Runs it |
  | `spikeout` (`spikeofe`: `0x9EF6`) | `0x8369` | 46 | 44 (87 bytes compared) | Compares it with its copyright text (routine at `0x0006_FA54`, called from `0x0001_2200`; `ILLEGAL ROM` when they differ); the two sets keep the same text under their two numbers |
  | `von2`, `magtruck` | `0x4D33` | 258 to 20,619 | more than went in | Unpacks its 2D pictures (and `magtruck` some textures) from it: not stood in for |

  - *Confirmed (from the games' code):* the Virtua Striker sets and
    Fighting Vipers 2 only check the device is there. Their routine
    (`vs299a`'s at `0x0001_5240`, called once from `0x0001_50F8`)
    copies the scrambled block to RAM, has the device turn it, and
    compares the answer byte for byte with a text in the program: 200
    bytes of the teams' names in the strikers, 128 of a copyright line
    in `fvipers2`. The text and the block lie together: a length, the
    text, (in `fvipers2` a word more,) a length, the block. When they
    differ `vs299a` writes `addi r1, r1, 4` over two instructions of
    its own (`0x000A_268C` and `0x0009_BE0C`), and goes wrong later
    with its stack out by a word; that is why these sets stopped.
  - The stand-in keeps the block and the number, and when the number
    is written looks in RAM and the program for the block with its
    length before it and a block of nearly the same length (up to
    eight bytes shorter) with its own length before that: found, that
    is the answer it gives. The kept text may be padded to a whole word
    or not: `spikeout`'s is 87 bytes, with its block straight after it,
    and it is compared as it is (by running it: without that
    `spikeout` stopped at `ILLEGAL ROM`). With it `vs299a`, `vs299b` and `vs2v991`
    run their attract mode on and on, and `fvipers2` and `fvipers2o`
    run theirs and a fight from a coin (`docs/games/fvipers2.md`).
    `m3-boot` says what each call was given and where its answer came
    from.
  - *Confirmed (from its code):* `daytona2` uses what it gets. A
    routine it unpacks to `0x0063_D000` (the bytes at `0x000D_C090`,
    each exclusive-or'd with `0x98`) gives the device 270 words and
    puts the 268 it reads at `0x0063_D800`, 536 bytes, and two places
    call them as a routine with no arguments once a frame
    (`0x0001_6434` and the main loop's `0x0009_F4E4`, each just before
    a call to `0x0004_C6FC`, the wait for the frame). `dayto2pe` does
    the same at `0x0055_D800`. Neither keeps what the routine is, and
    what it is can only come from the device.
  - *Confirmed (by running them):* a routine that only returns is
    enough for them to run. A game that keeps no answer by its block
    gets the instruction `blr` and zeros after it. With zeros alone
    `daytona2` fell back to its start and `dayto2pe` stopped on an
    illegal instruction; with `blr` both run their attract mode and a
    race from a coin, once their link setting is `SINGLE`
    (`docs/games/daytona2.md`: the restarts with `NETWORK BOARD NOT
    PRESENT` were the setting, not the routine). What the real
    routine does each frame, and so what is missing, is not known.
  - What the device does to the words is not in any game's code. In
    the three texts and their blocks (the strikers' one text under two
    numbers, 100 words; `fvipers2`'s 64) no word of a block follows
    from the same word of the text (the same word twice in a text is
    never the same word twice in its block), and the difference
    between text and block, as bits either way round, is not what a
    shift register of under 500 bits gives: it is a cipher, and three
    short texts do not give it away. The block is one word longer
    than the answer and the word thrown away in `fvipers2`, two in the
    others.
  - *Confirmed (by running them and from the words):* `von2` (12
    calls in its first 9,000 frames) and `magtruck` (134, from
    `0x0010_ED4C`) send blocks of hundreds to twenty thousand words
    under the number `0x4D33` and read back more words than they sent:
    the device unpacks as well as deciphers, and what comes back is
    their 2D pictures. The words sent look random and no game keeps
    what they unpack to, so the stand-in has nothing to give, and both
    games' 2D layers are rubbish (`docs/games/von2.md`,
    `docs/games/magtruck.md`). `m3-boot --blocks FILE` writes each
    call: its number, where it was called from, how many words it
    read, and the words.
  - `vs298` gets its answer and still stops 1,567 frames in, at
    `0x9270` with its low RAM written over: one byte of its program
    ROM as the model was given it (`docs/games/vs2.md`), nothing of
    the board's.
  - **What the device does: looked for and not found (2026-12-15).**
    A night's work on the words alone, clean-room: nothing from other
    emulators or write-ups, only the blocks the games give, the
    answers they keep and their own code. The algorithm is *not
    derived*, and the stand-in stays. What was established, so the
    next attempt need not repeat it:
    - *The pairs there are.* Eight texts with their blocks, under
      seven numbers: the strikers' team names under `0x0726` and
      `0x8012`, `fvipers2`'s line under `0x0220`, `spikeout`'s under
      `0x8369` and the same text in `spikeofe` under `0x9EF6`,
      `swtrilgy`'s under `0x3515`, and `oceanhun`'s and `eca`'s (two
      different texts) both under `0x4641`: some 480 words of known
      answer in all. The sets that give no block in their first 1,800
      frames: `ecap`, `swtrilgyp`, `vs2`, `vs215`, `vs215o`, `vs299`,
      `vs29915`, `vs29815`. The unpackers (`magtruck`, `lamachin`,
      `dirtdvls`, 188 different blocks, 180,000 words, all under
      `0x4D33`) keep no answer anywhere.
    - *Confirmed (from the words):* each word of a block is turned on
      its own, by its place in the block: nothing carries from one
      word to the next. Blocks under `0x4D33` that start alike, differ
      in a word, and are alike again in the next are common: 684 times
      a differing word is followed by an equal one at the same place
      in two blocks, where chance gives 79, and blocks run together
      again words after they parted (`magtruck`'s 256-word pictures
      share words at places 7, 9 and 10 after different ones before).
      A cipher that fed each word into the next would never do that.
    - *Confirmed (from the words):* the same word at two places is not
      the same word of the block, and the places do not repeat: over
      the 0x4D33 blocks, equal words within a block come at no
      favoured distance, and no two of the first 3,000 places share
      more of their words than chance gives. So every place has a
      turning of its own.
    - *Confirmed (from the words):* that turning is not a word
      exclusive-or'd in or added at each place (the two texts under
      `0x4641` give a different word at every place either way, with
      one or two words of header taken off, bytes either way round);
      not any one fixed linear change of the bits with a word of its
      own at each place (the same two texts: 34 of 34 dependences
      among the texts' differences fail in the blocks'); and at one
      place it is not linear in the bits or in the sum (the words that
      many `magtruck` blocks have at one place show no more
      exclusive-or or sum relations among themselves than random
      words, no shared bytes or nibbles, and differences that share
      nothing from place to place). Where the two `0x4641` texts differ
      in one bit (twice, the same bit) their blocks differ in half
      their bits, differently each time, and where they share a byte
      the blocks share none: nothing is done to bytes apart. No bit of an answer follows from
      four or fewer bits of the four block words round it. It behaves
      as a keyed cipher on 16 bits whose key is the number and the
      place (the game's own key, not the number: 2026-12-29 below): one that some hundreds of known words cannot give away,
      since each known word says what one place makes of one value
      under one number, and nothing of any other.
    - *The first two words* of a block are not picture data. Under
      `0x4D33` the first goes nearly with the length of the answer
      (one value for each length read but seven, three values shared
      by two lengths near each other), and the second is one of few
      values (`0x792D` in 78 of `magtruck`'s 132 different blocks). What they say
      is *unconfirmed* (sizes or settings of the unpacking). A text's
      block is two words longer than the text, `fvipers2`'s one word
      (130 bytes for 128; its lengths are in its program at
      `0x9EB0` and `0x9F38`).
    - *The packing* is by whole words, as far as can be seen: a
      three-word block of `magtruck`'s (`2872 792D 2906` as given)
      gives 16 words, one blank tile, so one word after the two can
      stand for sixteen; texts cost a word a word; and blocks keep
      in step with each other word for word. Its form is not known,
      and cannot be while the words under it are not.
    - *Confirmed (from `dirtdvls`'s code, `0x3600` to `0x3744`):*
      what comes back is the 2D device's tile patterns as they are.
      A picture's record has flags at `+2` (bit 0: tiles of 8 bits a
      point, 64 bytes each, else 4 bits, 32 bytes; bit 4: packed;
      bits 5 to 7: how many pieces), the count of tiles at `+4`, where
      its data is at `+0xC`, and from `+0x20` a pair of 16-bit byte
      counts for each piece, given and read back. A packed piece goes
      through the device (`0x4F18`) and the answer's words, two to a
      32-bit word, straight to the tile memory at `0xF100_0000` up; a
      picture that is not packed is copied there as it lies. The
      lengths read are whole tiles (multiples of 16 words).
    - What would be needed: the device itself, or its answers to
      chosen blocks (a few thousand words at one place under one
      number would show what kind of cipher it is), which only the
      hardware can give.
  - **Looked for again (2026-12-29): not found, but the ground is
    narrower.** A second session, clean-room as before: the four
    unpackers' blocks (`m3-boot --blocks`), their pictures' records
    in the data ROM, and their own code. The algorithm is still *not
    derived* and the stand-in stays; what was learnt corrects some of
    the list above:
    - *Confirmed (from the words): the key is the game's, not the
      number's.* All four games write the same `0x4D33` (it is a
      constant in each one's routine, `li r8, 0x4d33` in `dirtdvls` at
      `0x4F80`), yet in each game a block's first word is one value for
      one length and mode (`von2`: every stored 512-byte block starts
      with the same word, every packed one with another), and for the
      same length and mode the four games give four different words (16
      lengths seen in two or three games, none alike). Of the hundreds
      of first, second and third words the four games use, no value
      occurs in two games, though some recur dozens of times within
      one. So each game's device turns words its own way: a key in the
      chip (or set by something the games do not show). Two
      consequences: the 480 words of known text above (each from a
      different game) say nothing about these four, and the test that
      ruled out a word exclusive-or'd in at each place compared two
      games (`eca`, `oceanhun`). Redone within one game it still fails:
      across the stored blocks of `von2` (and of `magtruck`), a nibble
      of the exclusive-or of two blocks at one place is zero 6.26% of
      the time, chance's 6.25%, where pictures' points would give far
      more.
    - *Confirmed (from the words): a block is two header words, then
      the data from place 2.* The second word is not part of what
      follows: blocks whose second words differ have the same words
      from place 2 on where their pictures begin alike (`magtruck`: 5
      blocks with one second word and 3 with another share their next
      five words; `dirtdvls` two such pairs; two of `von2`'s long blocks
      share 598 words at the same places with different second words).
      What the second word says is *unconfirmed*: it is not the
      picture's width, depth or length; it takes a few values often
      (`0x792D` in 83 of `magtruck`'s 141 packed pieces). The first word
      goes with the length read and the mode, but not with the length
      alone: nine pairs of pieces whose lengths differ by 32 to 768
      bytes share one, and no rounding to a power of two or short
      floating form of the length fits them all.
    - *Confirmed (from the words and the records): there is a stored
      mode.* A piece given exactly four bytes more than it reads back
      (some 55 different pieces in `von2`, 7 in `magtruck`, none in
      `lamachin` or `dirtdvls`) is the two header words and then the
      answer word for word: two such `magtruck` pieces of 64 tiles of
      4 bits are equal in runs of whole 16-word tiles at the same places
      and differ in others, with the "every other word" pattern of rows
      that differ in one half. The check texts (a text's block two words
      longer than the text) are this mode. Packed pieces are anything
      from a quarter of what they read (`lamachin`, 384 bytes given for
      1,408) to one word more (`magtruck`, 258 for 256), so the packer
      falls back to storing when packing does not pay.
    - *Confirmed (from the words): the packed form is a stream of codes
      under the same per-place turning.* Pictures that begin alike have
      packed pieces that begin alike word for word (in `lamachin`
      pictures that start with at least 19 blank points mostly start
      with one word; pictures `0000 42 ..` and `0000 43 ..` share their
      first word and part at the second, as raw bits of a point carried
      over a word's edge would), and they fall into step again after a
      difference (above), so the code does not change from one piece to
      the next. It is not one prefix code over the tiles' bytes in
      order: the sizes do not follow the points' byte entropy (pieces
      both well under and well over it) nor counts of points equal to
      the one before or above, and two pictures that start with the same
      28 points (and different second words) start with different words. What kind of packing it is
      is *unconfirmed*.
    - *The picture records:* every one of the four games' records, packed
      or not, has `0x4D33` at `+0`, the colours (16 or 256) at `+6`,
      two 16-bit sizes at `+8` and `+0xA` (*unconfirmed*: they are not
      always width and height in tiles), where the palette is at
      `+0x10` (after the data; 0 for none) and where it ends at `+0x14`. `lamachin` keeps 30 packed pictures each with the same
      256-colour palette, size and count of tiles as one or two
      pictures kept as they lie, a full-screen one among them: likely the same
      pictures (*unconfirmed*: the packed form's beginnings do not fit
      them all under any simple code, above). *Corrected by the third
      pass below:* `+0x10` is a tile map, not a palette, the
      full-screen pictures' palettes all differ from their
      look-alikes', and of the look-alikes only nine are left, none
      shown to be the same picture. `magtruck` and `von2`
      have no such twin for any stored piece: the places where two
      stored pieces agree match no pair of pictures kept as they lie.
      So no game's 0x4D33 key has known words in stored form.
    - What would settle it, smallest first, on one real board of one
      of the four (the key being the game's, each needs its own):
      1. Stored mode, chosen words: a stored piece's two header words
         from the game (`von2`'s 512-byte ones, say) and 256 words all
         one value `v`, for `v` = `0x0000` to `0x00FF` and `0x0100`
         to `0xFF00` in steps of `0x0100`: 512 calls of 258 words.
         That gives, at each of 256 places, what the device makes of
         two 8-bit slices of its input: whether one half of the answer
         follows from one half of the word, and, from place to place, whether
         the place comes in on the word (added or exclusive-or'd
         before or after a fixed turning) or in each round's key.
      2. The same with the number changed and with each header word
         changed: whether the number is part of the key, which word
         says stored or packed, and what the first says of the length.
      3. Packed mode: `magtruck`'s three-word piece (`2872 792D` and
         one word) for all 65,536 third words: every 16-bit code at
         one place, which shows the code's shape.
      Without a way to run chosen blocks: the 2D tile memory read off
      a real `von2` after a stored picture is drawn would give its
      stored words' answers, the known words its key lacks.
  - **Third pass (2026-12-29): `lamachin`'s twins looked at, not
    confirmed.** The one lead the second pass left was `lamachin`'s
    packed pictures with a look-alike kept as it lies: if they were
    the same pictures, the look-alikes would be the answers to the
    packed blocks under its key. Clean-room as before: its data ROM,
    its code (Ghidra, from `0x9E44` up) and runs with
    `m3-boot --blocks` and a log of each picture the game registers.
    The twins are *not* confirmed, most are refuted, and the device
    stays unmodelled:
    - *Confirmed (from the game's code and records): the layout of a
      record.* `0x0000_A080` registers a picture and `0x0000_9E44`
      loads its tiles: flags at `+2` (bit 0 tiles of 8 bits, 64 bytes
      each, else 4 bits, 32 bytes; bit 3 handed first to `0x9C3C`, no
      record of `lamachin`'s has it; bit 4 packed; bits 5 to 7 the
      pieces), tiles at `+4`, width and height in tiles at `+8` and
      `+0xA`, the tiles at `+0xC` (`0x20`, or `0x24`/`0x28` with one or
      two pairs of byte counts from `+0x20`). A picture either has a
      tile map, `+0x10` to `+0x14`, one 16-bit tile number for each of
      width × height places (202 of 421 records, all of them that
      size), or no map and a 256-colour palette of 512 bytes from
      `+0x14` (209). `+0x18`, if not 0, is kept with the picture, and
      `+0x1C`, if not 0, is a further record whose tiles are loaded
      with it (the full-screen pictures, 62 × 48 tiles, come as such
      chains). Packed or not, it all goes through one routine: a packed
      piece's answer goes to the tile memory where the stored tiles
      would have.
    - *Confirmed (from the records): the 30 were not twins.* `lamachin`
      has 50 packed pieces in 48 pictures (none in stored mode). The
      full-screen ones (62 × 48; likely the title, whose screen is
      the noise) have palettes: of the 9 with an unpacked look-alike
      of the same tile count (31 pairs), none has its palette. The
      pictures with a map leave 9 packed ones whose size, tile count
      and whole tile map equal those of an unpacked one (11 pairs, two
      packed and two unpacked pictures sharing one layout); in 4 the
      map is only `0, 1, 2, ...`, which any banner of that size has.
    - *Confirmed (from its code and a run): the strongest pair is two
      different pictures.* The stage select (`0x0005_3EF8`) registers,
      for each of its four levels, a packed card and an unpacked one of
      15 × 37 tiles from a table (ROM `0x0018_2194`, in RAM at
      `0x0070_6EFC`), and draws one or the other by the level's state
      (`0x0005_445C`: the packed one when its fourth argument is set
      and its fifth is not). The unpacked four are whole cards (LA,
      ALCATRAZ and LAS VEGAS drawn from the ROM; LAS VEGAS seen right
      on the model's stage select); their packed partners have
      308, 307, 309 and 305 tiles against the unpacked 308, 310, 312
      and 306: three of four differ, so they are a second look of each
      card, not copies. The LA pair, with the same count and the same
      555-place map (the frame and title deduplicated alike), may
      differ only in the photograph's points, which the map does not
      see. The same screen keeps its LEVEL digits twice, unpacked,
      for the two states: those two are equal byte for byte, so the
      game does keep copies, but not packed against unpacked as far as
      can be shown.
    - *Confirmed (from the blocks): nothing ties the packed pieces to
      their look-alikes' points.* Between the look-alikes, answers
      that begin alike for 11 to 22 bytes (blank points) belong to
      packed pieces that differ from the first data word, where other
      packed pieces of the game (seven, from data ROM `0x16B_2C88` on, whose
      second header words differ) share their first one to four data
      words. Either the look-alikes are not the answers or a piece's
      code does not start with its first points. Twin pairs' packed
      sizes are 1.0 to 4.4 times what a general compressor makes of the
      look-alike, and two packed pieces of 1,408 bytes read back
      (`0x16C_469C`, 384 bytes given; `0x16C_69BC`, 770 bytes) share
      one look-alike while being different pictures.
    - *So it is not derived:* that needs either a key's known words
      (stored mode) or a known answer to a packed block; `lamachin`
      gives neither, and one picture of uncertain match is not enough. No
      prediction of a held-out word was possible. The way on is still
      the list above (chosen blocks on a real board, or a real
      board's tile memory after a picture is loaded); in `lamachin`,
      the 2D tile memory read off a real board at its stage select
      with a card lit would give one packed piece's answer.
- **The block device's text, kept without lengths.** `oceanhun` and
  `swtrilgy` check the device the strikers' way, against a text (58
  words given, 56 read back), but keep no lengths round it.
  *Confirmed (from their code):* `oceanhun` (`0x000C_4640`, number
  `0x4641`) keeps its text (`=== OCEAN HUNTER ===`, the copyright, the
  section and its manager) right before the block, after a zero byte;
  `swtrilgy` (`0x000A_3600`, number `0x3515`) right after the block,
  and the two lengths (`0x74`, `0x70`) after that. When the answer
  differs `oceanhun` fills its text layer with random letters and then
  writes random words over random places of its RAM a frame (`0x000C_4860`),
  which ended in a fault 340 frames in; `swtrilgy` fills the screen with
  letters and runs on under them. The stand-in now also takes a text of
  printable bytes up to eight shorter than the block, right before it
  after a zero byte or right after it (`unscramble::kept_text`), when
  no lengths are found.
- **The block device's memory reads back.** Before using it both
  write `0x1234_FFFF` to `0xFE18_0000`, read it back, and go on only if
  the top half is `0x1234` (`oceanhun` `0x000C_47C4`, `swtrilgy`
  `0x000A_3490`). The stand-in now gives back the 16 bits written to
  each word of the block (the top half; the rest reads 0). What the
  real memory gives in the bottom half is unknown.
- **The block device's other use: `lamachin`.** It gives the device
  blocks of 16 to 3,710 words with the number `0x4D33`
  (`0x0001_0474`) and reads back about twice as many (2,177 for
  1,293): it unpacks something with it. The stand-in has nothing to
  give, and two of its screens (between the logo and the attract mode)
  are blocks of noise. Its pictures and their look-alikes: "Third
  pass" above (2026-12-29); its 2D pictures stay noise.
- **The lever that pushes back.** `swtrilgy` and `swtrilgya` wait at
  start-up for the board of their feedback lever, through the ports at
  `+0x10` (written) and `+0x0C` (read, not inverted). *Confirmed (from
  the code,* `0x000D_0E20` *to* `0x000D_0F54` *in `swtrilgy`):* it sends
  nothing until the board answers; `0xCD` has it send `0xFF`, then
  `0x80`, and `0xCB` after that is done (it sends `0xC0`); `0xCE`
  starts it again. With no answer, `WAIT SETUP THIS FEEDBACK LEVER.`
  and after 2,700 frames of that `FAILED FEEDBACK LEVER INITIALIZE.
  POWER OFF AND RESTART THIS SYSTEM.` The model answers `0xCD` until it
  is sent `0xFF` and `0xCB` from then on (`inputs::Lever`, for the
  sets in `rom::LEVER_SETS`); what the board does with the pushes it is
  sent later is not modelled; its test menu's FEEDBACK LEVER REACTION
  TEST shows what the bytes it sends are (`0xC8` and `0xC0` each with a
  byte: `0x28`/`0x27` and `0x38`/`0x37` pushes on X and Y, `0x0N` and
  `0x1N` forces; `docs/games/swtrilgy.md`, 2026-12-15). `swtrilgyp` shows `WAIT SETUP THE
  FEEDBACK STICK.` and goes on without an answer.
- **The clock unset.** With its backup memory blank `daytona2` shows
  `TIME ADJUST`, a date and `SET`: the service button moves along the
  fields and the test button changes one, or goes on from `SET`
  (`--keys 400:service*5,...` six times, then `700:test*5`).

### The experimental titles: what stands in each's way (run)

A triage of the twelve titles the launcher lists as experimental, and of
the ready titles' broken versions, against the bar the ready titles
were held to ("Release status"): from a coin to the game's end
by script at the board's full speed, with sound, the pictures right
and the controls mapped. 2026-12-15, on the board model as it is at
the commit that adds this section. Each title was played by a blind
script from a coin until its game was over (`make m3-playthrough
SET=...`, `tools/m3-playthrough.sh`: a case for each, from the keys
its page gives), 9,000 to 12,000 frames with `--ppc-jit`, a picture
every 60 triggers, every picture looked at on contact sheets, and the
run's sound commands through `m3-sound` (dBFS a 15 s stretch, the
loudest point of 32,767). The speed is the table in "How fast each
set plays" (2026-12-14), run again here for the sets whose sound or
start-up changed. Every title's controls are mapped from its own input
test (`model3::controls`, "Keys, mouse and gamepad"); nobody has
played any of them by hand.

Ranked by how near each is to the bar, nearest first:

| # | Title (sets) | Today | What stands in the way | Effort | Next step |
|---|---|---|---|---|---|
| 1 | `lostwsga` (`lostwsgo`) | Coin, stage 1, `CONTINUE!`, `TOTAL SCORE`, `NAME ENTRY`, `BEST CREW`, `GAME OVER`, the attract mode (9,000 frames). Sound -33 to -43 dBFS, peak 5,731. 1.00 of the speed, 2.3 ms | Picture, small: the shot's blue bullet is drawn solid, and close to a hit its back fills the screen (a blue octagon, frame 3,543; `docs/games/lostwsga.md`, "Unconfirmed"). The gun board's port `0xF004_0034` reads 0: the status of a device the game would send a program to (`0x1400` bytes), which it skips when nothing answers; the aim is the dials', so nothing to model for play (2026-12-15). Looked at again after the texture changes, and for what the unknown bits of a polygon's words do ("Bits looked for a meaning"): the bullet unchanged, no cause found (`docs/games/lostwsga.md`). A fourth look (2026-12-29: the picture's own points, the polygons' other words, light and haze, the views, the nodes round it) found nothing that marks it see-through. The game marks its glows by points with a solid part and its burst as 22 of 32 solid, and the bullet by neither. At a hit its back covers its own burst for four frames, which is unconfirmed on a board. A fifth look (2026-12-30: its points read every other way, every bit of its words against the frame's 473 see-through and 14,231 solid polygons, the renderer's one mixing rule, the view's planes and the matrices) found nothing either: its picture is the hit's glow with a backdrop drawn in, laid on as seen from behind, a ball by design. Since 2026-12-30 also the bar's per-set features: cheats (lives and reloads, both players, both sets), the gun's keys and pad buttons a Model 2 gun game's (Space and R; RT or A, LT or B), and `lostwsgo` played through by its title's script (`docs/games/lostwsga.md`) | Small | Hand play with the mouse and two pads; a picture of a hit from a board |
| 2 | `bass` (`getbass`, `bassdx`) | Coin, area select, fishing against the clock to 0'00", `GAME OVER`, `BIG BASS RANKING`, the attract mode (12,000 frames). Sound -34 to -37 dBFS, peak 6,235. 1.00, 2.7 ms. `getbass` and `bassdx` no longer need start held at `MACHINE INITIALIZE` (fixed here). Since 2026-12-30 the script lands bass in all three: the controls rest where a new cabinet's calibration puts them (the reel had turned backwards), and `getbass`'s and `bassdx`'s CAST and SELECT read high when pressed (bits 4 and 5). Cabinet settings, a clock cheat, bezel signals (playing), rumble from the rod's bytes, start-up cover, run-ahead (0 differ) and the scout (no long frame) done (`docs/games/bass.md`) | Nothing found. The lakeside trees' lavender is the attract view's haze over olive textures, the colour and amounts the game's own constants (2026-12-31, `docs/games/bass.md`); the board's mixing of it unconfirmed | Small | Hand play: cast, reel, land a fish; the rod's rumble on a pad |
| 3 | `eca` (`ecau`, `ecaj`, `ecap`) | All four: coin, an ambulance chosen, the first case driven until the patient is lost, `1st CASE` and its total, `BEST OFFICERS`, the attract mode (12,000 frames). Sound -28 to -33 dBFS, peak 7,470; `ecap`'s fixed here (it was silent). Speed: 1.00 of the board's speed in the player, 150 s unseen (`eca` 2.1 ms of the board model a frame, 3 frames over a frame's time, the longest 24 ms; `ecap` 2.5 ms, 5, 24 ms, its sound board now 1.8 ms a frame where it was 0.2), the sound dry once, at 1.7 s | Nothing found. Until this run `eca`, `ecau` and `ecaj` stopped under a screen of letters; the stand-in for the block device now finds their answer (above). The drive board answers its start-up check only (`inputs::Inputs::loopback`); the steering's and brake's dials are unconfirmed *2026-12-30:* the stand-in holds over a whole play-through in each set (9 or 10 checks, every one passed; `ecap` makes none); the dials' ranges are the game's own calibration (`0x40` to `0xC0`), its input test shows them; cabinet settings (all four), signals (speed, revs, gear, health, a case gate), the hold-health cheat, the start-up cover and the play-throughs again to the attract mode; `make m3-eca-case` drives the first case to the hospital with the cheat held; its speed not measured again on a quiet machine (docs/games/eca.md) | Small | Hand play with a wheel and a pad; a case to the hospital without the cheat; speed on a quiet machine |
| 4 | `fvipers2` (`fvipers2o`) | Coin, `SELECT YOUR VIPER`, a round won, then lost: `YOU LOSE`, `CONTINUE ?`, the attract mode and its ranking (12,000 frames). Sound fixed here (its samples were not loaded): -33 to -39 dBFS, peak 4,077. Speed: 1.00 of the board's speed, 3.1 ms of the board model a frame, 2 frames over a frame's time (the longest 20 ms), the sound board 2.1 ms a frame with its samples, dry once, at 3.0 s. 2026-12-30, by `vf3a`'s features (`docs/games/fvipers2.md`): `fvipers2o` plays the same script to its end (`make m3-playthrough SET=fvipers2o`, the same sound), a second player joins mid-game for a versus match, cheats (`hold-clock`, `p1-health`), a bezel signal table as `vf3a`'s (gate, health, clock, rounds won, hits and round wins) and named values, both sets at the same addresses; its first picture for the start-up cover (frame 255); run-ahead 0 frames differ (both sets, and `fvipers2` with both cheats held); its picture right in the player's GPU window (`CONTINUE ?` at frame 8,837). Speed on a quiet machine: 0.99 of the board's speed, 2.0 ms a frame, none over a frame's time, the sound board 1.6 ms (`vf3a` alongside: 1.6 ms and 1.5 ms); `make m3-hitch`: with the JIT's scout no frame over a frame's time in a first session (three runs, the longest 11 to 13 ms; without it 0 to 3, the longest 15 to 25 ms at frame 1,381). No rumble (its bursts on the drive board's port are no force stream) and no link play, as `vf3a`; Cabinet settings since 2026-12-31 (its record in the backup memory, `docs/games/fvipers2.md`) | Picture, small: the fighters' shadows are black, by the colour-number table no one has found the start of ("Before it is released"), the same fault as `vf3a`'s Shun, which is ready | Small | Hand play, two pads; listen |
| 5 | `swtrilgy` (`swtrilgya`, `swtrilgyp`) | One coin, `SELECT STAGE`, Yavin flown and fought, `MISSION FAILED...` and the score, the attract mode (12,000 frames). Sound and music -26 to -38 dBFS, peak 14,137. 1.00 but 48 frames over a frame's time (the longest 70 ms), 3.5 ms | Its long frames are the program translated as new code first runs (frames 641 and 3,216 to 3,219: 48 to 71 ms translating 259 and 286 blocks), the JIT's warm-up and not the board model's (2026-12-15, `m3-boot --frame-times`); from a second session the hot-block list translates them ahead (2026-12-22), and from 2026-12-29 in a first session too the JIT's scout (frame 641 7 to 8 ms of the board's time where it was 15 to 19, none over a frame's time: "The scout's frames" above; *unconfirmed* by hand play); the lever's pushes are not modelled (it is set up and then ignored; the test menu's FEEDBACK LEVER REACTION TEST shows what they are: X and Y pushes and forces of 0 to 7, 2026-12-15, `docs/games/swtrilgy.md`, "Unconfirmed"); the stage's introduction is black below line 250, as sent (`docs/games/swtrilgy.md`). Since 2026-12-30: the lever's pushes read from its board's own program and the hit wired as a pad rumble (`FfProtocol::Lever`); Cabinet settings (all three sets), a shield cheat and bezel signals (shield, gate, hit) for all three; the yoke on the arrows, the d-pad and the left stick at once, its directions confirmed by the sight; `swtrilgya` and `swtrilgyp` played through by script (`docs/games/swtrilgy.md`) | Small | Hand play with a stick and a pad's rumble |
| 6 | `oceanhun` | Two coins, the dive, the reef, the `White Death`, `CONTINUE?`, `RANKING`, the attract mode (12,000 frames). Sound quiet: -47 to -53 dBFS, peak 1,409, the second sound chip silent. 0.98 (2026-12-14, under load); 0.99 in the player unseen, 1.4 ms, none over a frame's time (2026-12-30) | Sound quiet by its own levels: the program sets its slots 55 dB down and loads no effects, and its songs use one chip ("Why `oceanhun` and `skichamp` are quiet", 2026-12-15); a view's backdrop under water is a reading, unconfirmed. Since 2026-12-30: the mounts' sight mapped to the picture (its dials' curve on a new cabinet), life cheats for both players, the players' gates and life in its signal table, rumble from its CONTROLLER REACTION lamps, and `oceanhuna` given all of `oceanhun`'s tables (`docs/games/oceanhun.md`) | Small | Hand play: aim the mounts with the mouse and a pad, feel the reaction; listen (its level in the player, +20 dB since 2026-12-29, measured only) |
| 7 | `skichamp` | Coin, `SELECT PLAYER`, the foot controller's warning, `READY`, area 1 skied to the clock's 0, a pink wash and white, `GAME OVER`, the attract mode (11,000 frames since 2026-12-30). Sound quiet: -42 to -47 dBFS, peak 2,136. 1.00, 3.4 ms (one 4.3 s list at start-up); 0.99 in the player unseen, 2.2 ms, none over (2026-12-30) | Sound quiet by its own levels ("Why `oceanhun` and `skichamp` are quiet", 2026-12-15); the foot sensors unknown. Since 2026-12-30: the dials' reach from its VOLUME SETTING, the pink wash found the game's own (a fall's snow under a red sky; both renderers agree), the script runs on to the attract mode (11,000 frames), and the clock cheat skis into area 2; a signal table, cabinet settings, link play (two ski one run; `docs/games/skichamp.md`) | Small | Hand play: carve, pole, reach the next area; listen (its level in the player, +15 dB since 2026-12-29, measured only) |
| 8 | `spikeout` (`spikeofe`) | Coin, `SELECT A FIGHTER`, the first stage, `BREAK THE GATE!!` and `TIME OVER`, `CONTINUE?`, `GAME OVER`, the attract mode (12,000 frames). Sound and music -20 to -27 dBFS, peak 19,943. 1.00, 3.3 ms | Picture, medium: the stage map's shapes and `BASIC OPERATION`'s four domes are black, polygons coloured by a number in a table whose start differs between the two sets and is not found ("A colour number's table"; a third pass, 2026-12-29: no start fits both sets) | Medium | Evidence from a board: a picture of each set's map |
| 9 | `lamachin` | Coin, `ALERT`, `LAS VEGAS THE STRIP` shot through, `GAME OVER`, the attract mode (12,000 frames). Sound -30 to -35 dBFS, peak 8,155. 1.00, 1.5 ms | Protection device: its title picture (and one more screen) is noise, unpacked by the block device (`unscramble.rs`, not modelled) | Large (the device); else small | The device's unpacking |
| 10 | `dirtdvls` (`dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj`) | Coins, `SELECT COURSE`, a race with crashes, the time and bonus rankings, the attract mode (12,000 frames). Sound -29 to -42 dBFS, peak 6,561. 1.00, 1.3 ms | Protection device: its 2D pictures (the start-up screens, a mesh over the title, the rankings' names) are unpacked by the block device | Large | The device's unpacking |
| 11 | `magtruck` | Coin, the lever pumped: stage 1 ridden, `TRY THE NEXT STAGE!`, `SAFARI`, `YOUR ACHIEVEMENTS`, `GAME OVER`, `HOW TO PLAY` (10,000 frames). Sound -30 to -37 dBFS, peak 6,660. 1.00, 1.8 ms | Protection device: a field of dots over every screen and dotted textures, unpacked by the block device | Large | The device's unpacking |
| 12 | `von2` (`von2a`, `von2o`, `von254g`) | Its start-up (some 5,200 frames), the warning, the logo; a coin at 6,400 leaves it on a field of dots for good. Its sound board was sent 792 bytes. 0.99, 1.7 ms | Protection device: its 2D pictures; whether the stop after the coin is the missing data is not known | Large | The device's unpacking, then look again |

Not titles of their own, and not to be fixed in the board model:

| Sets | Today | What stands in the way | Effort |
|---|---|---|---|
| `srally2p`, `srally2pa` | Stop 2 s in on `MALLOC FAILED IN DupRamObjA2SDRAM();` | The ROM set: their programs were built for other data chips than the `srally2` chips their zips hold (`docs/games/srally2.md`, "The prototype sets") | Not ours: wants chips that fit, if they were ever dumped |
| `vs298` | Stops 1,567 frames in | The ROM set: one byte of `epr-20917.17` (`rom::SUSPECT`, `docs/games/vs2.md`) | Not ours: wants a good dump |

What this pass mended (each its own commit, with its page):

- **`fvipers2`'s samples** (`docs/games/fvipers2.md`, "Sound"): its four
  sample chips have no socket in their names and were never loaded; the
  sound board played its notes from nothing (peak 181). Placed at 22
  to 25 (`rom::PLACED`), and the chip lists made again (`make
  m3-manifest`, which also gave `vs299` the '99 data its catalogue
  entry already borrows).
- **`ecap`'s sound program** (`docs/games/eca.md`, "Sound"): its
  `qq.ic21` is no 68000 program; it now takes `eca`'s, and plays.
- **`getbass`'s and `bassdx`'s `MACHINE INITIALIZE`** ("Inputs";
  `docs/games/bass.md`): the I/O board's stand-in says the machine is
  ready while `0xC0` is the last byte sent, so they start without start
  held.
- Found working since the last look, nothing changed for it: `eca`,
  `ecau` and `ecaj` (above).

What most of the rest have in common: the protection device's
unpacking (`lamachin`, `dirtdvls`, `magtruck`, `von2`: their 2D
pictures; `docs/hw/model3.md`, "A device that turns one block of words
into another"), and the colour-number table (`spikeout`, `fvipers2`, as
`vf3a` and `daytona2`). Two are quiet (`oceanhun`, `skichamp`): by
their programs' own levels, nothing missing in the board model found
(2026-12-15, and again 2026-12-29: "Why `oceanhun` and `skichamp` are
quiet"); since 2026-12-29 each plays at a level of its own (+20 and
+15 dB) to sit with the others. None was marked ready by this triage;
seven were made ready on 2026-12-30 ("Release status").

### The later board (run)

`srally2` is for a board with the same devices in other places and one
new device between the CPU and the 3D hardware. Its code shows it a
piece at a time; the addresses below are of its program as it runs in
RAM, and "the game" is `srally2` unless it says otherwise.

- **The bridge's configuration ports** are at `0xFEC0_0000` (address)
  and `0xFEE0_0000` to `0xFEE0_0003` (data, a byte, two or four at a
  time), with no `0xCF8`. Its reset code writes some 30 of the bridge's
  registers there (`0x70` to `0xFC`), none of which the model keeps.
- **The registers** the first board has from `0xF000_0000` are at
  `0xFE00_0000`: the same routines write the control latch at
  `0xFE04_0000`, the bank at `0xFE10_0008`, the blink code at
  `0xFE10_001C`, the serial port's bytes at `0xFE08_0004`. With the
  model answering there the game takes its ROMs and RAM as the first
  board's games do. The 2D device stays at `0xF100_0000` (the game
  writes that address to PCI device 12's register `0x10`, and its
  layers come out right there).
- **The CPU** is not a 603e: the code at `0x0007_84BC` reads the PVR and
  halts with code `0x10` unless it is above `0x0007_0000`. The model
  says `0x0007_0100`, the least that is one of the family by the
  603e's manual (a 603ev); what the board's CPU says is unknown. The
  same code keeps a number for the board at `0x004A_9614`, 2 for such a
  CPU and 0 otherwise, and the game's library routines go by it
  (`0x0006_F568`, `0x0007_B8B4`, `0x0007_B910`, `0x0007_BBD4`): at 1 or
  less they set PCI device 13 up as the first board's games do (command
  `0xFFFF_0142`, at `0x8000_0000`), above 1 they use the device
  described next. So the library is one for both boards, and the first
  board's half of it is never run here.

- **The CPU is faster than the model's nominal first board's.** At 100
  million instructions a second `srally2` cannot keep up with its own
  attract mode: in the races it asks the 3D hardware for 30 to 45
  pictures a second where it asks for 60 elsewhere (counted over 110
  seconds from reset in `m3-play --stats`, the machine itself taking a
  quarter of a frame's time, so it is the game that is short of
  instructions and not the computer). With 116.7 million a second (7
  to a tick of the time base, which stays 16.7 MHz) or more it asks
  for 60 throughout. The model runs the later board at 166.7 million
  (`bus::Board::timebase_period`, 10 to a tick): an instruction a
  cycle of the 166 MHz the board's CPU is published as having. That
  figure is not from a run and the rate is unconfirmed; what the runs
  show is only that 100 million is too few. Of the first board's
  games counted the same way, `scudj` asks for 60 a second through its
  attract mode and a race but for a second or two where the scene
  changes; `vf3a` asks for 60 through a fight (two coins, a start
  and a fighter picked: every second of 56 but one at a round's
  change). Its attract mode, which shows one fighter after another,
  dips to 30 to 45 for a second or two every seven: between fighters
  it holds a still portrait and sends the next one's textures, each
  taking most of a frame's instructions, with single stretches of
  work three or four frames long and no picture asked for in them.
  The first board's rate stays the nominal one.

The model picks the board by the program (`bus::Board::of`): the later
one if the code loads `0xFEC0` into a register's upper half and never
`0xF080`. `m3-boot --pvr HEX` runs a set with another CPU version.

#### PCI device 13: the way to the 3D hardware

On this board PCI device 13 is not the 3D hardware. It must say it is
`0x1786_11DB` (the check at `0x0006_F568`; halt `0x13` otherwise). The
set-up at `0x0006_F55C` writes its configuration registers `0x0C` =
`0xFF00`, `0x04` = `0xFFFF_014E` and `0x10` = `0xC200_0000`, then the
bytes `0x80` to `0xC200_000E` and `0xFF` to `0xC200_000D`, and waits for
bit 7 of the byte at `0xC200_000C` to be clear. Its registers, all
little-endian (`crates/model3/src/dma.rs`):

| At | Size | What | By what |
|---|---|---|---|
| `+0x00` | word | Where to copy from | The routines at `0x0006_F50C` and `0x0006_F468` (destination, source, count in r3, r4, r5) write r4 here: addresses of tables in RAM, and of data in the ROM windows |
| `+0x04` | word | Where to copy to | They write r3 here: always an address of the 3D hardware's, `0x8800_0000` to `0x9C00_0000` |
| `+0x08` | word | How many 32-bit words; writing it starts the copy | They write r5 here last. The callers count in words: `0x30` for a view's record and `0x0A` for a node (`0x0006_B2DC`), 12 times the number of matrices (`0x0006_AE60`), and a destination made as `0x8C00_0000` plus four times a word number |
| `+0x0C` | byte | Bit 7: a copy is under way | `0x0006_F50C` waits for it to be clear before writing the three words, `0x0006_F468` also after, `0x0006_F4E0` does nothing else |
| `+0x0D`, `+0x0E` | bytes | Unknown | Written `0xFF` and `0x80` at set-up, and read back as written in the model |
| `+0x10` | word | Names a word of the 3D hardware's: `0x2000_0000` with a register number (bits 2-5) is one of its PCI configuration registers, `0x8000_0000` with four times n (bits 2-5) its status word n | `0x0006_F62C` (register, value) and `0x0006_F678` use the first form, `0x0006_F6C4` (n) the second |
| `+0x14` | word | The word named: read or written | `0x0006_F62C` writes it, having waited on `+0x0C`; `0x0006_F6C4` reads it. `0x0006_F678` reads a configuration register, and nothing was found to call it |

What the game does with them:

- **It sets the 3D hardware up through the pair**: configuration
  register `0x04` = `0xFFFF_0042` and `0x10` = `0x8000_0000` (at
  `0x0007_B8EC` and on; three times each in 1,800 frames). So the 3D
  hardware is a PCI device behind this one, at the address the first
  board has it, with the same memories at the same places.
- **It reads status word 0 through the pair** and tests bit
  `0x0200_0000` (`0x0006_AAE8`, `0x0006_AB4C`, `0x0006_ACB4`): the bit
  the first board's games time at `0x8400_0000`. 43,770 reads in 1,800
  frames. The other status words were not seen read.
- **It copies everything else**: 214,964 copies of 13,407,658 words in
  1,800 frames. The first is ten words to `0x8E01_4000`; then three
  words, `0x9000`, 0 and `0x0002_0000`, to `0x9C00_0000` (what they
  are is unknown); then the trigger. Each frame's tables follow, to
  the scene's two memories at `0x8C00_0000` and `0x8E00_0000` (the
  matrices to `0x8E00_4000`), models to `0x9800_0000` and pictures to
  `0x9400_0000`. Some come straight from the data ROM (`0xFFA0_AA44`
  to `0x9800_2400`, for one).
- **The trigger** is a copy of one word to `0x8800_0000`, and the word
  is 0, where the first board's games send `0xDEAD_DEAD`: 1,679 times
  in 1,800 frames.
- **The CPU never touches the 3D hardware itself**: a trace of
  `0x8000_0000`-`0x9FFF_FFFF` over the run has every write made by the
  device's copies. (The model still lets the CPU reach it.)

The words the game keeps for the 3D hardware are the CPU's own: its
code stores floats into those tables with plain stores and they are
copied as they are, where the first board's games keep every word
byte-reversed for the SCSI chip to move. The model reverses each word
of a copy that goes to the 3D hardware, so that its memories hold the
same bytes on both boards; a copy to anywhere else moves the words
unchanged. With that the scene walks and draws, which is the evidence
for it. The SCSI chip is on this board too (PCI device 14, which the
game puts at `0xC100_0000`) and makes no copy in 1,800 frames.

Unconfirmed: how long a copy takes (the model makes it at once and bit
7 is never seen set), whether the device raises an interrupt, the two
bytes at `+0x0D` and `+0x0E`, its configuration register `0x0C`, and
what the vendor and device numbers `0x11DB` and `0x1786` name.

#### Its pictures and its model ROM

Three things are not as the first board's games have them
(`pci13::Device::name_picture`, `dma::Device::picture_part`,
`scene::rom_from`):

- **A picture sent** is two copies to the one address `0x9400_0000`:
  two words (the length word and the word that says where it goes, as
  on the first board, `0x0000_AAAC` and `0x00F2_B040` for one), then
  its points. Sent from the data ROM the points are one word short of
  what the length word calls for (`0x1553` words for `0x1554`, and so
  for all four sizes seen); sent from RAM they are all there. The model
  puts the second copy after the first's two words and takes the
  missing word as zero. Whether the board ignores the last word or the
  game's tables are a word out is unknown.
- **A picture in the model ROM** is named with three words copied to
  `0x9000_0000`, where the first board's games write one: the ROM
  address of its points, the word that says where it goes, and its
  length word (`0x0072_0002`, `0x00E4_F058`, `0x0002_AAAC` for one).
  The ROM has the last two in the two words in front of the points as
  well (checked at four of them), so a picture is stored there as the
  first board's are, and named by the address of its third word. The
  game names 402 pictures this way in 1,800 frames; with those it sends,
  657 are placed on the sheets.
  **One copy can name several pictures, three words each.**
  *Confirmed (by the picture):* `fvipers2` copies twelve words there
  at its choice of fighter, a list in its RAM of four pictures of 256
  by 256 for 256, 0; 512, 0; 1,536, 0 and 1,792, 256 of sheet 0. Taken
  as one picture and nine words of nothing, the row of faces was
  pieces of a building; with all four named it is the eleven fighters'
  faces, and the count of seconds is there too. (`fvipers2`'s model
  ROM does not have the two words in front of a picture's points.)
- **The model ROM** is 64 MB: `0x100_0000` words, the whole 24 bits of
  a model's address. Addresses in it are plain word numbers from 0,
  where the first board's 32 MB ROMs start at `0x80_0000` (the top
  half of the same space). 21 of the 1,112 models in the scene are in
  the ROM, at `0x30_0000` and up, where polygons with unit normals are;
  the other 1,091 are below `0x10_0000`, in the memory at `0x9800_0000`,
  which the game writes no further than word `0x05_9D77`. **Where the
  board draws the line between the memory and the ROM is unknown**: the
  model takes addresses under `0x10_0000` (`scene::MODEL_MEMORY`) to be
  the memory's when the ROM is bigger than 32 MB, a guess between those
  two numbers.

The scene itself is the first board's with `scud`'s layout: a view's
record of 48 words, nodes of ten words (the program compares Venus's
version with 3, and `Layout::of` goes by that), and the game sends a
view's 48 words and ten more that follow them. Its corner unit is taken
to be `scud`'s, and its cars' parts meet with it. Three things had to
be read before its pictures came right, each above under "The scene":
nodes whose link is to four links (its ground), nodes whose offset does
not count (its cars), and matrix 0, which has its eye looking the other
way along z from the first board's games. With them `--frames` shows
the attract mode's course, the cars driving it and the shots from
behind and beside them. **The dust behind a car** is a model the game
writes (at word `0x21E0` of the model memory): ribbons of
three-cornered polygons, each sharing two corners with the one before,
that stand along the car's path. Their texture is 32 by 64 points of
four bits each (code 7): three of the four are a near-white grain, and
the low four, how solid, are 0 along the top and bottom rows and 15
from a fifth of the way in, so a ribbon is soft along its top edge.
Bits 18 to 23 of word 6 go from 31 at one end of a ribbon to 12 at the
other, two polygons at a time, and the polygons are not lit (bit 5 of
word 1, above). Drawn so, the dust is the road's colour, and still
close to solid where it is thick: eight ribbons lie over one point of
the picture, each most of the way solid. How the board mixes one
see-through polygon over another is unknown, so whether its dust is as
thick is too. The models next to it (`0x121E0` on, `0x480` words
apart) are single four-cornered polygons flat on the road with bits 18
to 23 between 0 and 17: the marks the wheels leave, at a guess, going
as they age. The dust's polygons that are not in use have bits 8 and 9
of word 0 (the table above) and are not drawn. And the SEGA RALLY sign that turns in a corner of
the attract mode (a view of its own, the third) reads backwards half
the time: it turns half a turn, rests some 90 frames, and turns the
next half, so it rests facing the screen, reading the right way, and
then with its back to it, reading backwards (frames 2,900 to 3,300
have a rest each way and the turns between). The course's banners and
the cars' lettering read the right way. The sign is one polygon for
both sides (bit 4 of word 1), so the board draws its back as well;
whether the board's picture has it backwards on those rests is not
known.

#### The chips' scan chain

The game resets the chain once, reads the IDs once (versions: Mars 1,
Earth 2, Venus 3, Mercury 2, Jupiter 1) and then uses registers the
first board's games do not read:

- Its routine at `0x0007_B260` takes a letter (`w`, `r` or `W`), a
  chip, a value and a mask. It loads instruction 8 into that chip alone
  (the others in bypass), shifts a data scan of 32 bits plus one for
  each other chip, in which the bits of the mask carry the value and
  the rest go back in as they came out, and for `w` waits two frames
  and reads the 32 bits back, again and again until the masked bits are
  the value. It does so with `0x0010_0000`, `0x0400_0000` and bit 0 in
  Jupiter and `0x0C` in Mercury. With a chain that gives back zeros it
  never leaves the first of these.
- It loads Jupiter's other two registers as 9 bits under instruction
  `0x10` (`0x100`) and 24 bits under `0x0F`: 256 values, `0x01_0101`
  times 0 to 255.

The first board's games shift the same three registers of Jupiter as
33, 10 and 25 bits, and their table of 256 is the same values one bit
higher (`0x0002_0202` times 0 to 255). So the two libraries disagree
by a bit about each register, and nothing here says whether the boards'
chips differ or one library shifts a bit it need not. The model has it
both ways: on the later board
every chip with an ID has 32 bits under instruction 8 that read back as
loaded, and Jupiter's others are 24 and 9 bits; the first board's chain
is as it was, and reads back nothing (`scan::Tap::later`). What the
registers do is unknown on both.

#### The clock

At `0xFE14_0000` are sixteen registers of four bits, a byte every four
addresses (`crates/model3/src/clock.rs`):

| Register | At | What |
|---|---|---|
| 0, 1 | `+0x00`, `+0x04` | Seconds: units, tens |
| 2, 3 | `+0x08`, `+0x0C` | Minutes |
| 4, 5 | `+0x10`, `+0x14` | Hours |
| 6, 7 | `+0x18`, `+0x1C` | Day of the month |
| 8, 9 | `+0x20`, `+0x24` | Month |
| 10, 11 | `+0x28`, `+0x2C` | Year, two digits |
| 12 | `+0x30` | Day of the week, 0 to 6 |
| 13 | `+0x34` | The game writes 1 before it reads the digits and 0 after |
| 15 | `+0x3C` | The game writes 4 at start-up (`0x0007_5410`), and 0 to register 13 |

The reading routine is at `0x0007_51CC`. The check at `0x0007_5320`
takes a year of `0x59` or less as 20xx and more as 19xx, and wants a
date from 1990 to 2089 and a day of the week of 6 or less; otherwise it
sets the clock (`0x0007_5040`) to 00:00:00 on the 29th of March 1990,
day 6. And the routine at `0x0006_5B6C` waits for the seconds to change
twice and notes the time base at each: it times the board by the clock,
and with nothing there it waited for good. It multiplies the ticks in
that second by 0.000004 (the single at `0x000F_78A8`) and keeps the
result at `0x004A_9610`, which is the bus clock in MHz if the time base
counts a quarter of it, as the 603e's manual has it; in the model it
comes to 66.67. Nothing else in the program was found to read the
number, and it says nothing of how many instructions the CPU runs to a
tick: the later board's 166.7 million a second (above) is still
unconfirmed.

The model keeps the digits, lets the game set them, and runs seconds,
minutes and hours on its own time, a second every 60 frames
(`Bus::second`); midnight
does not move the date on. Register 13's bit 0 holds the time still
while it is set. That reading of register 13, the 24-hour meaning of
register 15's 4, and the chip (a 4-bit clock chip of the kind with a
hold bit, going by memory of such chips' data sheets, checked against
nothing) are unconfirmed.

**The first board has the same clock** at `0xF014_0000`, which is where
the later board's addresses are placed. `vf3a` reads and writes a
register as a word, byte-swapped (`lwbrx`, `stwbrx`), so the digit is
the word's first byte, the one `srally2` reads. Its start-up
(`0x4C00C`) writes 4 to registers 15 and 13; its reading routine
(`0x4C070`) sets bit 0 of register 13, reads it back and goes on only
when bit 1 reads 0, trying again for a while (1,000 sixteenths of the
time base) and then printing `RTC IS BROKEN DOWN`: so bit 1 is the
chip's "busy". The model's never is. With the clock there, `vf3a`'s
TIMER TEST shows the time counting (`2000. 0/ 0 00:00:26`, thirteen
seconds on 800 frames later) and its RTC CHECK says `O.K.`; before, the
time stood at `00:00`.

**The battery's two lines are in the byte after a register's.** After
every word `vf3a` reads from the clock it tests bits 0 and 1 of the
second byte and prints `BATTERY VOLTAGE IS LESS THAN 2.65 V` when bit 0
is clear and `BATTERY VOLTAGE IS LESS THAN 2.37 V` when bit 1 is
(`0x4C020`, `0x4C660`, `0x4C6A8`). `srally2` reads the byte at
`0xFE14_0001` twice a frame (`0x0007_72D4`) and copies 64 words from
`0x004B_2180` to its backup memory at `0xFE0C_0000` only when both bits
are set. Two games on two boards agree, so the model has both set: a
good battery. `vf3a`'s BATTERY CHECK then says `O.K.` where it printed
both messages, and `srally2` saves. Unconfirmed: that the lines are in
that byte of every register's word and not only the three seen (0, 13
and 15), and the voltages, which are only the game's words.

#### The rest

- **The frame wait.** The routine at `0x0007_88F4` writes 7 to the 2D
  device's register at `0xF118_000C`, sets a counter at `0x004C_2188`
  to 1 and waits for the frame interrupt's routine (`0x0007_86F8`) to
  count it down: where the game is whenever it has nothing to do.
- **Interrupts.** The handler at `0x0007_89D8` runs with the enable
  byte at `0x6F`. Source `0x02` is the frame's; `0x01` calls
  `0x0007_7E58` and acknowledges; `0x40` is the serial port's; `0x08`
  and `0x04` note the time base; `0x20` waits. The model raises only
  the frame's.
- **PCI devices.** 11 is given `0xC000_0000` (register `0x14`), and one
  word, `0xAAAA_0000`, is written at `0xC002_0000` and read back: the
  network board's test, as in `scud`, which finds nothing in the model.
  12 is the 2D device (register `0x10` = `0xF100_0000`). 14 is the
  SCSI chip, at `0xC100_0000`.
- **Its switches, dials and serial port** are the first board's
  ("Inputs" and "The serial port", above) at `0xFE04_0004`-`0xFE04_003C`
  and `0xFE08_0000`, and the model has them there: in 1,800 frames the
  game sends 25 bytes of sound commands (`A0 00 01`, `AE 10 00`, ...)
  and writes the lamps' byte each frame. Coin 1, start 1 and dial 1 as
  the accelerator take it from a coin through its menus into a stage
  (`docs/games/srally2.md`).
- **Not modelled**, and logged: reads of the blink register
  `0xFE10_001C`, a byte written to `0xFE04_0020`, and the byte read at
  `0xFE14_0001`.

## Release status

Model 3 is in the launcher for everyone with fourteen ready titles:
`vf3a`, `scud`, `srally2`, `daytona2`, `lemans24`, `harley` and `vs2`
(ready since 2026-12-14), and `fvipers2`, `bass`, `lostwsga`,
`swtrilgy`, `eca`, `oceanhun` and `skichamp` (brought to the same bar
by script on 2026-12-30, each game's page), each with its versions but
those known not to run (`srally2p`, `srally2pa`, `vs298`). The rest are
behind System settings' "Show experimental games" and marked
Experimental when shown (`Entry::ready` in `games/model3.rs`; promoting
a title is a one-word change). What is in place:

- The launcher: one catalogue of both boards' titles. A Model 3 set
  plays in the launcher's own window, on its GPU device, in its process
  ("A window to play in"), as a Model 2 game does: Back to games goes
  back in the same window, and fullscreen, size, monitor, gamepads and
  the memory cap are the player's. A first pad's Start and Select
  together open its menu and Select with Y, RB, LB or B is a hotkey, as
  over a Model 2 game (`pad::Gate`). *Confirmed* unseen
  (`tools/hidden-play`, `--nav`, 2026-12-16): Continue into `vf3a`,
  Back to games, into `topskatr`, Back to games, into `vf3a` again, in
  one process; a set started and left 16 times in one process left
  273 to 412 MB resident between sessions and the GPU's memory 147 to
  211 MiB, about 8 MB a session still unaccounted for.
- The board as a filter (`library::Filter::System`), and a set's page
  with Saves, Game settings and Play together, from `library::offers`
  (what a set offers a front end, either board's).
- The Model 3 player has the Model 2 player's menu, settings and
  remapping; steering and pedals tuning; screen filters and the Screen
  rows; photo mode (docs/photo-mode.md, "Model 3"); Variable refresh,
  Exact arcade speed, the controller check, Reset game (a power cycle)
  and Report a problem; smooth motion ("Smooth motion", checked by
  `make m3-smooth`); rumble (docs/force-feedback.md, "Stage 2 on
  Model 3"); cheats; and the performance overlay (F7, `--overlay`).
  What it has not: docs/play.md, "The Model 3 player's menu".
- Each ready title played by script from a coin to its end screens and
  back to attract, its pictures compared along the way and its sound
  measured (`make m3-playthrough`, each game's page, "Play-through").
  No fault found in the board model: `harley`'s silent attract after a
  game is the game's own commands (*unconfirmed* on a board),
  `daytona2`'s blue and grey frames before its logo are *unconfirmed*.
  The scripts are blind: they do not drive a lap or a stage to its end.
- Each ready title has signals, a start-up cover, cheats and cabinet
  settings, and a poster (`assets/posters/`). Settled 2026-12-31:
  `fvipers2` is in Cabinet settings; `getbass` and `bassdx` keep the
  start-up cover until their first picture; `eca`'s four-speed gear
  lever is the H gate's Gear 1 to 4 and Neutral, unbound by default;
  `lostwsga`'s gun board is left unmodelled, with no trigger flash (its
  word chooses light guns over the dials, so holding it breaks the aim:
  docs/games/lostwsga.md, "What the gun board's word decides");
  `swtrilgyp`'s lost MIDI bytes are left (lost while the sound program
  restarts at the game's own `FF`, the parent the same, not heard:
  docs/games/swtrilgy.md, "The sound board's lost bytes"); `bass`'s
  lavender haze is the game's own; the wide HUD as in "Wider pictures".
- The ROMs: each set's files checked (names, sizes, checksums) as
  Model 2's are, with a message that says what is missing, for merged
  and split sets and a missing parent ("The sets and their chips").
- The save state and kept file formats are settled, so that a
  release's files still load in the next ("Save states", "What a
  cabinet keeps"; docs/play.md, "Files"). Save states are format 2:
  they name the reModel that wrote them, the set, the board, the
  program and the machine format, and load only at the same machine
  format, with a message otherwise. Kept files are format 2, made of
  sections, and load in every later reModel (format 1 is still read);
  one that does not read is moved aside, never written over. The
  settings and controls files load forward, as Model 2's do. There
  are golden files for each, made without anything of a game's.
- Previews and quick resume in the launcher: save slots (the launcher's
  Saves); a live attract preview by the Model 2 preview's rules
  (docs/play.md, "Model 3 sets" and "Live previews"), *confirmed*
  unseen 2026-12-29 for `vf3a`, `scud`, `daytona2` and `lemans24`
  (Play on one takes its chips from the preview); quick resume (the
  player keeps `resume.save` on leaving and starts from it with
  `--load-state`), *confirmed* unseen: a run to frame 1,000 resumed in
  a new process ends at frame 1,200 in the state hash and sound
  boards' hash of the unbroken run (7429cf8f52a00752,
  6ebf2216e533bcb9).

Known issues:

- Hand play: the ready titles are checked by script; the mix of
  `oceanhun` (+20 dB) and `skichamp` (+15 dB) is set by measurement
  only. Rumble (`bass`'s rod clutch, `swtrilgy`'s lever, `oceanhun`'s
  lamp pulse) is not yet tuned on a real pad or wheel; `skichamp` has
  none (no drive board output found).
- `eca`'s speed is not yet measured on a quiet machine (`make m3-hitch
  SET=eca`).
- Daytona 2's pacing: not reproduced by script (no frame of a race over
  its time; nothing grows). The player follows the display a frame a
  refresh, as the Model 2 one does and with its code; the surface
  paces the redraws and the pictures queue two deep, shown oldest
  first (docs/play.md, "The frame loop"). In a hand-played run on
  2026-12-14, before those changes, `--stats` counted 1,200 repeated
  and 945 dropped presents in 228 s. To retest: `make m3-play
  SET=daytona2 M3_ARGS=--stats`, a race, and `repeated 0, dropped 0`
  in its lines.
- Not yet tried on macOS or Windows, nor at the board's speed on a
  slower machine than the one it was made on.

Needed before the experimental titles are shown by default:

- The protection device's unpacking (`von2`, `magtruck`, `lamachin`,
  `dirtdvls`'s 2D pictures). Looked for on 2026-12-15 and not
  derivable from the games alone: "What the device does: looked for
  and not found" above. (`eca` only checks the device, and the stand-in
  answers it.) The experimental titles were triaged 2026-12-15: each
  played by script from a coin to its end and ranked by what stands in
  its way ("The experimental titles: what stands in each's way").
- What tells the board where the colour-number table starts
  (`spikeout`'s map and `BASIC OPERATION` domes, `fvipers2`'s
  shadows, `vf3a`'s Shun, `daytona2`'s driver). Two passes found
  nothing sent that says it: the two SpikeOut sets send the same
  numbers and commands and differ only in where their colours lie
  (2026-12-14, "A colour number's table"); a third pass (2026-12-29)
  found no start that fits both. Settling it wants a board, or a
  picture of each SpikeOut set's map from one.

## Unconfirmed, and what comes next

- PCI device 13: the scene can be drawn with its textures
  (`--picture`), by a stand-in. Still to find: what the unknown bits of
  a polygon (where they are and what they are on: "Bits looked for a
  meaning"), a node and a view do (which views go over which, the
  light's rules, which of a texture's sizes is used, where they are
  kept and what is drawn between a texture's points, how the board mixes a polygon that is not solid with what is
  behind it); and what decides a board's node layout and corner unit.
- The network board `scud`'s linked settings want: what the games ask of it is in docs/model3-link.md; modelling it is that page's plan.
- The device's other eight status words, and where in the frame its
  status bit changes.
- The SCSI chip: what gates its interrupt (it is not a source of the
  status byte) and what that byte's source `0x20` is, how long a copy
  takes, and the rest of the chip (only what the games use is
  modelled).
- The network board (PCI device 11, `0xC000_0000`) on `scud`'s board: its network chip (docs/model3-link.md, section 3).
- The scan chain: which chain each board has, what Jupiter's three
  registers are, bit 7 of the port, and what the chips are (the games
  only name them).
- When the interrupt sources other than the frame's fire, and the real
  rates of the frame, the time base and the CPU.
- The control latch's bit 4.
- The PCI bridge's configuration registers.
- The later board (`srally2`): how thick its dust is on the board (how
  see-through polygons mix one over another), and the corner
  sign that reads backwards; which of a node's four levels the
  board draws; where the model memory ends and the model ROM
  begins in a model's address; why pictures from its data ROM come a
  word short; how long its PCI device 13 takes over a copy and whether
  it interrupts; the three words sent to `0x9C00_0000`; which clock chip
  it is; its switches and dials past the
  coin, the start and the accelerator; when its other interrupt sources fire; and why its library shifts the chips'
  registers a bit shorter than the first board's games do.
- The 2D device's other registers and its wider mode.
- The sound board beyond what its program shows (above), and the
  sound itself, by ear.
- How much RAM each board has.
- The PVR each board's CPU reports.
- Which CPU `srally2`'s board has. Its ROM (and `scudplusa`'s) writes
  zero with `mtspr 268` at `0xFFF0_167C` and then waits for bit 13 of
  the time base: 268 is the number the time base's low word is read by,
  not written by (284), and the model ignores the write, so the wait is
  for wherever the time base is.
