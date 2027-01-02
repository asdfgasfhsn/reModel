# Model 3 link play: research and build plan

Status: 2026-12-21. Steps 1 to 5 of the plan (section 5) are built and
run: the network board is modelled as the games see it, off unless
asked (`m3-boot --net-board`); every linkable set's menu was walked;
two machines in one process, joined by the same link hub as Model 2's
(`make m3-link-run`), race each other in `scud`, `daytona2`, `srally2`
and `harley` and fight side by side in `spikeout` ("Step 3: results");
those five sets have `romset::LinkPlay` entries, a player can leave
mid-race, and a linked run saves and loads to the same state
(`make m3-link-test`; "Steps 4 and 5: results").
Step 7's version C part is done: `lemans24` and `dirtdvls` race each
other through the same hub, and `von2`'s two seats link up ("Step 7:
version C, results").
Three to eight cabinets race in one process and over the network, and the
clones link (2026-12-29: "Three to eight cabinets", "The clones").
`lemans24` and the `dirtdvls` sets have their roles decoded and link play
entries: two to four cabinets in the player's one window and over the
network, as the other linked racers (2026-12-29: "Version C's roles").
Model 2's link board, its hub and its LAN play are in
`docs/hw/link-board.md`.

**Clean room.** Everything here comes from running the games on the
board model (`make m3-boot`, `--trace`) and from reading the games' own
code and the network board's program in their ROM sets with Ghidra
(headless, from the program as the CPU sees it, `crates/model3/src/rom.rs`).
No other emulator's code or notes, and no outside document on Sega's
network boards, were read. Each point is marked:

- *run*: seen in a run on the model;
- *code*: read in the code, not exercised;
- *unconfirmed*: inferred, or a guess at what a value means.

Addresses in the games' code are RAM addresses (the program's copy in RAM:
for `scud`, RAM `0x0`-`0x9FFFF` is the program ROM's bytes from
`0x11_0000`, *run*: equal word for word).

## 1. Which sets link, and how many cabinets

The board check runs at start in nearly every later game, because it is
in the games' shared library. Linking is a per-game choice, made in the
game's settings. "Nodes" is the most the board's status can report: its
node fields take 1 to 8 in the `scud` library (*code*). Every row's
settings were walked in the game's test menu (*run*, step 2, 2026-12-20:
section 5 has the keys); the per-game maximums are from those menus.
The last column is the check with no board; "Alone" is the same set,
its link setting as the master's, with the modelled board on and no
other node (step 1).

| Set(s) | Link setting, default first (*run*) | Cabinets | Check at start, no board (*run*, `--trace c0000000-c003ffff`) | Alone, as master, board on (*run*) |
|---|---|---|---|---|
| `scud`, `scuda`, `scudplus`, `scudplusa` | LINK ID MASTER (a blank EEPROM's), SLAVE, SINGLE; CABINET TYPE TWIN, DELUXE; CAR NUMBER `1`-`8` (it wraps after 8) | up to 8 (CAR NUMBER; 8 race, *run*: "Three to eight cabinets") | shared memory test, fails; restarts (`docs/games/scud.md`) | passes `NETWORK CHECKING` (`THIS IS MASTER CONTROLLER`); the attract says `Up to 1 Players may race at once.` |
| `scudj` | **none in its menus** (corrected 2026-12-29, *run*): GAME ASSIGNMENTS is COUNTRY, DIFFICULTY, ADVERTISE SOUND, GAME MODE, MOTOR POWER; with `scud`'s LINK ID byte set to MASTER or SLAVE it never starts the board and stays on a page of its settings | 1 | the same test, then goes on | stand alone, runs |
| `daytona2`, `dayto2pe` | LINK ID MASTER, SLAVE, LIVE, SINGLE; CAR NUMBER `1`-`16` (it wraps after 16); CABINET TYPE TWIN, DELUXE | up to 16 by CAR NUMBER; 8 race (*run*, the hub's and the status field's most), *unconfirmed* past 8; LIVE is a watching node (`THIS IS LIVE MACHINE`) | shared memory test, fails; `NETWORK BOARD NOT PRESENT` | passes (after TIME ADJUST, which a blank EEPROM asks for first); its first page shows `COMMUNICATION BOARD : DOWNLOADED.` |
| `srally2`, `srally2p`, `srally2pa` (`srally2x`: no LINK TYPE line, no race of two; docs/games/srally2.md, "Link play") | LINK TYPE STAND ALONE, MASTER (CAR 1), SLAVE (CAR 2), SLAVE (CAR 3), SLAVE (CAR 4), RELAY; CABINET TYPE DELUXE, TWIN (TWIN hides COCKPIT REACTION) | 4 cars (4 race, *run*), plus a relay node | the board's program memory (`0xC002_0000`) written `0xAAAA_0000` and read back, fails; it runs its frames as before | **does not pass**: `CHECKING NETWORK NOW` for ever (section 5, step 1) |
| `swtrilgy`, `swtrilgya` | **none in its menus**: CABINET TYPE DX, U/R; COUNTRY, ADVERTISE, DIFFICULTY, FEEDBACK LEVER. Its program has `srally2`'s LINK TYPE strings, unused | 1 | no access in 2.4 billion instructions | runs; it sends the board no command |
| `lemans24` | COMMUNICATION MODE SLAVE, NO LINK, MASTER (no SATELLITE in the menu, though the code has it); CABINET TYPE TWIN-LEMANS, TWIN-NORMAL; Cabinet Number `1`-`4`, SATELITE (a row of its menu's tables, *code*; no page walked showed it) | node count from the board (`COMM NODE`); a twin cabinet is two nodes; 4 link and race (*run*) | `0xDEB0_0BED` written to shared memory and read back; then `CHECKING NETWORK` for ever, polling the status | does not pass (since step 7): a ring of one reports a count of none, status `0`, which the game takes for still looking (section 2.7); in step 1 the model reported `0x7400` and it passed |
| `harley`, `harleya` | its own NETWORK ASSIGNMENTS page: COMMUNICATION STAND-ALONE, NETWORK; with NETWORK, PRIVILEGE MODE MASTER, SLAVE and CABINET ID NUMBER `1`-`4` (no LIVE MONITOR in the menu, though the code has it) | 4 (4 race, *run*) | shared memory test, fails | passes (`THIS MACHINE IS MASTER CONTROLLER. NETWORK ID# 1 CABINET ID# 1`), then its attract |
| `eca`, `ecau`, `ecaj`, `ecap` | **none in its menus** (GAME ASSIGNMENTS and the export page: difficulty, advertise, mile/meter, game over colour, line and sound, siren, steering, gear lever, tournament). Its program has NETWORK ID# and MASTER, SLAVE, LIVE strings | 1 | shared memory test, fails | runs stand alone |
| `spikeout`, `spikeofe` | COMM ID SINGLE, MASTER, SLAVE | 4 players (its debug pages name players 1-3 besides its own; 4 fight together, *run*) | shared memory test, fails | passes (`NETWORK CHECKING`, `THIS IS MASTER SITE`), then its attract |
| `dirtdvls` (all four) | COMMUNICATION MODE SLAVE, SATELLITE, NO LINK, MASTER; MACHINE ID `1`-`4` | 4, from MACHINE ID (4 race, each its own MACHINE ID, *run*) | `0xDEB0_0BED` test, fails | passes, as MASTER and as SLAVE (the default): its program reports a ring of one as `0x7400` |
| `lamachin` | **none in its menus**: CABINET TYPE STANDERD (sic), DELUXE (DELUXE adds BASE SHAKER) | 1 | `0xDEB0_0BED` test, fails | runs; its program never starts the board |
| `von2`, `von2a`, `von2o`, `von254g` | COMMUNICATION MODE NO LINK, MASTER, SLAVE, SATELLITE; SEAT LETTER & ATTRIB. SEAT A GOOD, B EVIL, C GOOD, D EVIL; BILLBOARD CONFIG NO CONNECTION | 4 seats (two against two) | `0xDEB0_0BED` test, fails | its start-up counts `INITIALIZING` to 100% (to frame about 2,780; about 200% and 5,500 frames until source `0x08` was raised, 2026-12-21), then waits at its check: a ring of one is status `0`, as `lemans24`'s (section 2.7). Step 1's pass is not reproduced (section 5) |
| `oceanhun` | **none in its menus**: CABINET TYPE DELUXE, STANDARD; COUNTRY, DIFFICULTY, ADVERTISE, CONTROLLER REACTION | 1 | shared memory test, fails | runs; it never starts the board |
| `magtruck`, `lostwsga`, `lostwsgo`, `bass`, `getbass`, `bassdx` | none found (*code*; menus not walked) | 1 (the check is the library's) | the library's test, fails | not run |
| `skichamp` | its own NETWORK ASSIGNMENTS page, `harley`'s (corrected 2026-12-30, *run*): COMMUNICATION STAND-ALONE, NETWORK; with NETWORK, PRIVILEGE MODE MASTER, SLAVE and CABINET ID NUMBER (kept record `0x24`, `0x27`, `0x26`) | 4 (CABINET ID NUMBER 1-4); 2 ski together (*run*, blocks `0x400`; docs/games/skichamp.md, "Link play") | shared memory test fails, but it then writes about 6,000 words to `0xC000_0000`-`0xC000_01A8` | not run |
| the `vf3`, `fvipers2` and `vs2` sets | none | 1 | none in `vf3a`, `fvipers2` and `vs2` (`vf3`'s `0xC000_0000` is its SCSI chip) | not run |

So `swtrilgy`, `eca`, `lamachin` and `oceanhun` do not link, whatever
strings their programs carry: the library's check runs, and nothing in
their menus turns linking on (*run*). The linkable sets are `scud`'s,
`daytona2`'s, `srally2`'s, `lemans24`, `harley`'s, `spikeout`'s,
`dirtdvls`', `von2`'s and `skichamp` (found 2026-12-30).

## 2. The board as the games use it

### 2.1 What it is (*code*)

The network board has its own **68000**. Its program is not on the board:
the game uploads it (section 3). Its vector table starts with stack
`0x0000_FF00` and reset `0x0000_0800`, and the code is 68000 code.
The board's address space, as its program uses it:

| Board address | What | Host address |
|---|---|---|
| `0x0_0000`-`0x0_FFFF` | Program and work RAM, 64 KB. The host writes it a 16-bit word per 32-bit word | `0xC002_0000`-`0xC003_FFFF` |
| `0x0_0400`, `0x0_0404` | Two words the host sets before starting the program. `0x400` is the node's role: 0 for the master, 1 for a slave (`scud` looks it up from LINK ID in a table at `0x89C90`) | `0xC002_0800`, `0xC002_0808` |
| `0x4_0000`-`0x4_00E0` | Control latches: `+0x40` and `+0xA0` acknowledge its two interrupts, `+0x80` takes a byte that turns each pass (`0xD5`, `0xEA`, `0xFE`: lights, *unconfirmed*) | not seen from the host; perhaps `0xC001_0000` + 2 × offset, as the registers below, *unconfirmed* |
| `0x8_0000`-`0x8_FFFF` | The shared memory, 64 KB, which both sides read and write | `0xC000_0000`-`0xC000_FFFF` |
| `0xC_0011`-`0xC_005F`, odd bytes | An 8-bit chip's registers: the network controller, *unconfirmed* which chip | not seen from the host |
| `0xC_0088`, `0xC_008A` | The command register and the status register (below) | `0xC001_0110`, `0xC001_0114` |

The host sees every board register as a **little-endian** 16-bit value in
its own 32-bit word: board `0xC_0000 + n` is host `0xC001_0000 + 2n` (*code*: `0xC_0088` and `0xC_008A` are the host's `0x0110` and `0x0114`). The games
read and write them with `lwbrx`/`stwbrx` or swap the bytes themselves.

### 2.2 Host registers (*code*; the reset write *run*)

| Host address | Direction | Meaning |
|---|---|---|
| `0xC001_0180` | write | The board's 68000 held in reset (`0`) or run (`0xFFFF_FFFF`, `scud` `0xB290` and `0xB298`). Every game writes `0` here at start (*run*) |
| `0xC001_0110` | write, then read | Command. Bit 15 is busy: the host writes a command with it set and reads until the board clears it. Bits 12-14 pick the command; the board's answer comes back in bits 0-14 |
| `0xC001_0114` | read | Status: bits 13-15 the link's state (0 still looking, 1 up, others failed), bit 11 no carrier (`NO CARRIER! CHECK NETWORK CABLE`), bits 5-9 the count of nodes and bits 0-4 the node's number, both from 1 (each must be 1 to 8). The order is settled from `scud`'s code: `0x4C2D0`-`0x4C2F4` keep bits 0-4 in `r13+0x7002` and bits 5-9 in `r13+0x7001`; the receive loop `0x4AFC8` and the settings sync `0x4C038` count nodes up to `0x7001`, and `0x4BFF0` compares `0x7002` with 1, the master's own number, to skip the master's record. One node alone is `0x2021` either way (*run*) |
| `0xC001_0000` | read, write | Bit 0 of its low byte: set by the board when a command's work is done; the host waits for it, then clears it (`0xB2F8`) |
| `0xC001_0080` | write | The host's interrupt from the board, acknowledged (`0xFFFF_FFFF`, in `scud`'s routine `0x1C8C` for status source `0x10`). Which board register this is, is *unconfirmed* |

`scud`'s library (call it the `scud` library; `daytona2`, `eca`, `harley`,
`spikeout`, `oceanhun`, `bass` and `skichamp` make its first test,
*run*, and the rest of it is *unconfirmed* for them) sends these
commands (`0xB044`):

| Command | Board routine | Does |
|---|---|---|
| `0x8000` | `0x882` | nothing; answers 0 |
| `0x9000` | `0x896` | tests the shared memory a byte, a half and a word at a time; answers 0 if good |
| `0xA000` | `0x942` | clears the shared memory |
| `0xB000`, `0xB001` | `0x982` | writes bit 0 to a latch (which side owns the shared memory, *unconfirmed*) |
| `0xF000` | `0x998` | starts the network: the master or a slave's protocol by `0x400` |

The `lemans24` library (`lemans24`, `dirtdvls`, `von2`, `lamachin`,
`magtruck`, `lostwsga`) has another board program (section 3) and reads
the status differently (section 2.7 has it whole, from step 7; what
follows is step 2's reading) (`lemans24` `0xF8BA0`, `0xF8C68`; `dirtdvls`
`0x53D00`, `0x53DF8`): `0xE000` while the board initialises
(`INITIALIZING BOARD`), `0xEEEE` for a fault (`BOARD ERROR DETECTED`),
`0xC000` no carrier (`NO CARRIER / CONNECTION TIMEOUT`). **The status is
a state code, not the ring** (corrected 2026-12-20, *run* and *code*):
`lemans24` takes anything else as up, but `dirtdvls` waits until the high
byte is `0x74`, and names the others: `0x8008` no carrier (`NO CARRIER!
CHECK NETWORK CABLE`), `0x8080` no master (`WARNING! MASTER SITE IS NO
EXIST`) and `0x8085` two masters (`... IS DUPLEX`), `0x4004` and `0x4040` the board starting and
synchronising (`COMMUNICATION BOARD INITIALIZING`, `SYNCHRONIZE
NETWORK`). Each game reads the status in that one check only (the only
reads of `0xC001_0114` in its code), and shows it on a debug line
(`COM.BOARD STATUS`). The rest of the status is the count of nodes and
the node's number (`COMM NODE`, `NODE ID` on `lemans24`'s debug page):
section 2.7. `0x0110`
then holds receive and send states (`RECV STAT`, `SEND STAT`). The game's
packet size (`COMM SIZE`) and mode (0 master, 1 slave, 2 satellite, 3 no
link) are its own settings.

### 2.3 Detection and what a game does without the board (*run*)

Every library checks the shared memory first. If it does not read back,
the game takes the board to be missing.

- **The `scud` library:** after the reset write, it writes `0x5555_5555` to
  `0xC000_0000` and reads it back (`scud` `0xAFCC`). If that fails it
  never uploads. The full test (`0xB314`) writes `0x5555_5555` and
  `0xAAAA_AAAA` to all 16,384 words.
- **The `lemans24` library:** it writes `0xDEB0_0BED` to `0xC000_0000` and reads
  it back (`lemans24` `0xF9028`). Only if that works does it copy the
  board program to `0xC002_0000`.
- **`srally2`:** writes `0xAAAA_0000` to `0xC002_0000` and reads it back.

What happens next depends on the game's setting. Set to stand alone, the
game goes on. Set as a linked node, `scud` and `daytona2` show `NETWORK BOARD NOT PRESENT` and restart for
ever (*run*). `lemans24` waits on its status for ever: with nothing
answering, the status reads 0, which means still looking (*run*). The
model's `kept::alone` works around both today by setting each such set
to stand alone once: the player does it for a new cabinet, one with no
kept file yet, from every entry point (the launcher, `--game`, `make
m3-play`, and `remodel-play --model3 SET`, which kept no file and so
skipped it until 2026-12-26: a fresh `scud` came up as a linked master
to `NETWORK BOARD NOT PRESENT`).

### 2.4 Interrupts (*code*)

- **Board's 68000:**
  - Level 2 (vector 26, `0x2000`): a host command. It reads `0xC_0088`, keeps bits 12-14 for the main loop, and acknowledges at `0x4_00A0`.
  - Level 5 (vector 29, `0x202C`): the network's tick. It counts, sets a flag the protocol waits on, and acknowledges at `0x4_0040`.
- **Host:** the board is status source `0x10` of `0xF010_0018` (`scud`'s dispatcher `0x1B70` calls `0x1C8C` for it). But `scud` only ever enables `0x6E` (`0x13A84`, its one write of the enable byte), so in `scud` that interrupt is never taken: **the host polls** the shared memory once a frame. *Unconfirmed* for the other games.

### 2.5 Start-up and sync between master and slaves (*code*, `scud`)

1. **Reset and checks.** Reset the board and test the shared memory (`0xAFCC`). Upload the program (`0xB1C8`, from `0xFFE0_0000`: a length, then the 68000's words). Then `0xB044`: reset, the board's own memory test (`0x9000`) twice, clear (`0xA000`), and the `0xB000`/`0xB001` latch.
2. **Start the network.** The network check `0x4C110` writes the role to `0xC002_0800` and `0x0004_0000` to `0xC002_0808`, sends `0xF000`, and then polls the status for up to 285 frames:
   - state 0 is still looking;
   - bit 11 shows `NO CARRIER! CHECK NETWORK CABLE`;
   - state 1 is up, and then the two node fields are kept (`r13+0x7001`, `r13+0x7002`).
   - Anything else, or a timeout, shows `CANCELLED`. The caller then restarts the game.
3. **Inside the board (the master).** It sends a frame around the ring and counts the nodes from the answers' byte `0x94`. Answers are marked `0x68`; their kind is in the next byte: `0x00`, `0x09` or `0xEC`. Once it has the count it reports state 1.
4. **Back in the game.**
   - `0x4C09C` compares each node's program version (byte `0x33` of its record) and stops for ever on `DIFFERENT VERSION PROGRAM`.
   - `0x4BF80` then waits until every node's record shows the master's two settings bytes (`+0x15`, `+0x1F`). Slaves take those bytes from the master's record.

### 2.6 What goes over the link each frame (*code*, `scud`)

**Each node's record is 64 bytes, once a frame**:

- **Send:** `0x4AE28` copies 15 words (60 bytes) of the node's own record (`r13+0x7A90`) to shared memory `0x0104`-`0x013F`, and then a word to `0x0140`. That last word is the sum of the 15 before it (corrected in step 3: not a counter; *run*, it moves with the record's words, and *code*, below).
- **Receive:** `0x4AF60` reads 16 words from each slot at shared memory `0x0504 + 0x400 * n`, for n from 0 to the count of nodes less one, into a table at `r13+0x7AD0` (64 bytes an entry). It reads the word at `0x0070` before and after each copy and copies again if it changed, so the board updates the slots while the game reads.
  - It keeps a record only if the sum of its 16 words is twice its last word (the checksum holds), and only if the frame stamp at its `+0x34` is not behind the one it kept; a stamp more than 2 behind is flagged as well (step 3, *code*).
  - It counts each node's misses, records whose checksum fails (`r13+0x7060`).
- **Which slot is which node** (step 3, *code*, and *run*: nothing else works): the library finds node k's entry (k from 1) with `0x4C4E8`, index = (count - 1 + own number - k) mod count. So the **node's own record is in the last slot** and the others come before it **by number going down**: for two nodes, node 1's slots are node 2's then its own, node 2's are node 1's then its own. Alone, the only slot is its own (step 1). The hub's layout 4 (`model2::link::source`) is this order.
- **In a race the whole block is used** (step 3, *code*): after the record, `0x4AEB0` copies 0x31 words of the player's car to `0x0144` on, `0x4AEC4` a pair of half-words per car to `0x0224` on, and `0x4B0BC` reads the other nodes' cars from the same places in their slots. So the hub carries the node's whole block (the board's word `0x404`, `0x400` in `scud`), not the 64-byte record alone.
- **Link lost:** `0x4BB20` reads the shared memory's first 8 words. If the half-word at `+4` (a beat the board keeps) has not changed in 3 frames, the game takes the link as lost.
- **Before sending:** `0x4AE28` waits on the time base for a moment in the frame before it writes (`0x294` ticks after a flag).

So the game **does not expect lockstep**. It sends its record every frame and uses the newest record it has from each node, dropping stale ones and counting misses. That is how a ring of real cabinets running on their own clocks fits together.

The shared memory's layout, as `scud` uses it (*code*):

| Offset | Use |
|---|---|
| `0x0000`-`0x001F` | The board's header; `+0x04` a beat |
| `0x0070` | A counter the board changes while it updates the slots |
| `0x00FC`-`0x04FB` | Cleared by the host every frame of the network check |
| `0x0104`-`0x0143` | The node's own record to send, its checksum last |
| `0x0144`-`0x04FF` | The rest of the node's block: its car in a race (step 3) |
| `0x0500 + 0x400 * n` | Slot n as received (the own block in the last), the whole 1 KB block |

**Data rate:** 64 bytes × up to 8 nodes, at the frame rate: about 30 KB/s
for eight nodes at 60 frames a second.

Found by running the games on the modelled board (step 1, *run*):

- **A node's own record comes back in its slot.** `scud` waits at
  `NETWORK CHECKING` for ever unless its own record appears in slot n for
  node n (from `0x0100`); the master is node 1, so its own slot is
  `0x0100 + size`.
- **The block size is the board's word `0x404`**, in bytes, which the
  host sets before `0xF000`: `scud` `0x400`, `harley` and `srally2`
  `0x800`, `spikeout` `0xC00`. The node's block is `0x0100` up to that
  size, and node n's slot is `0x0100 + size × n`. `harley` writes its
  block at `0x100`-`0x8FF` and reads its own slot at `0x900` (a trace
  while it waited, *run*); with only `scud`'s `0x400` it never passed.
- **The beat matters to both libraries.** `lemans24` starts again after
  its first attract pages unless the half-word at `+4` moves on; the
  `0x0070` counter alone does not keep it going (*run*).
- **`srally2` never writes the reset register `0x180`**: it writes `1`
  to `0xC001_0000`, uploads the program and sends `0x8000` straight away.
  So the board runs from power on; the others hold it in reset (`0`)
  first and release it later (*run*).

The `lemans24` library's shared memory: section 2.7.

### 2.7 Version C and the `lemans24` library (step 7: *code*, and *run* with two machines)

Read in `lemans24`, `dirtdvls` and `von2` (the library's functions, at
`lemans24` / `dirtdvls` / `von2` RAM: start `0xF9028` / `0x541E4` /
`0x18D1F0`, the check `0xF8C68` / `0x53DC8` / `0x18CE30`, send `0xF8FF0` /
`0x541AC` / `0x18D1B8`, receive `0xF8FB0` / `0x5416C` / `0x18D178`) and in
the board programs the three upload.

**Start.** The library holds the board in reset, writes `0xDEB0_0BED` to
`0xC000_0000` and reads it back, uploads the program to `0xC002_0000`,
and writes two words of the board's (each a half-word, little-endian, as
section 2.1's):

| Board word | Host | Holds |
|---|---|---|
| `0x200` | `0xC002_0400` | The role: 0 the master, 1 a slave, `0xFFFF` a satellite or no link (from the game's COMMUNICATION MODE, RAM `0x1227`: 0 master, 1 slave, 2 satellite, 3 no link) |
| `0x204` | `0xC002_0408` | The block size, the game's own (RAM `0x1228`): `lemans24` `0xCC0`, `dirtdvls` `0xE00`, `von2` `0xCA0` (*run*) |

The check releases the reset (0, then `0xFF`, to `0xC001_0180`) and
polls the status. It sends the board no command: it only reads the
command register for its debug line (`RECV STAT`, `SEND STAT`).

**Each frame** (*code*; *run* below):

- **Send:** the node's record is copied to `0x100` (`lemans24` `0xB20`
  bytes, `dirtdvls` `0xDA0`, `von2` `0xCA0`).
- **Receive:** slot k is at `0x100 + size × k`; the games read slots 1
  to count less one, and **slot k holds node (own + k) mod count's
  block** (`dirtdvls` `0x2F2D8` maps it so; `lemans24` `0x8D448` files
  slot k under node (own + k) mod count too). Slot 0 is the node's own
  (`lemans24` reads it back last). So the node's own block is first,
  the others after it by number going up: the hub's layout 0, `tx` =
  `rx` = `0x100`. A satellite (`von2` `0x3B44`) reads slots 0 to count
  less one, every node by number (*code*, not run).
- **Checks on the records:** `dirtdvls` keeps one only if a 16-bit sum at
  `+0xD9C` holds and a frame count at `+0x20` has moved; `von2` if the
  word at `+0xC8C` is the word at `+2` xor `0xAE5E`.
- **The beat:** `lemans24` `0xD4E3C` and `von2` `0x3B44` read the
  half-word at `0xC000_0004` each frame and start again after about 60
  frames without a change.

**The status** (`0xC001_0114`, the board's `0xC_008A`) comes in two forms,
by the program:

- **`lemans24`'s and `von2`'s program:** `0xE000` at start, then 0 (from
  `0x115A`, after its lights test) while it looks for the ring; once up,
  **the count of nodes less one in the high byte and the node's number
  from 0 in the low** (master 0; a satellite's number has bit 7 set,
  *code*). For two nodes the master reads `0x0100`, the slave `0x0101`
  (*run*: `von2` shows `STATUS 100`, `THIS IS THE #1 SITE OF 2`, and
  `101`, `#2 SITE OF 2`). `lemans24` takes anything but 0, `0xC000`
  and `0xEEEE` as up and keeps count = high byte (RAM `0x18D2AC`) and
  number = low byte (`0x17E538`); `von2` waits for anything but 0 and
  takes count = bits 8-11 + 1, number = the low byte. So a master alone
  (a ring of one: no slave counted) reads 0 and waits for ever, which
  the model now does too; set alone, these games are for NO LINK.
- **`dirtdvls`' program:** `0x4004` starting, `0x4040` synchronising,
  `0x8008` no carrier, `0x8085` a number below what its role allows (two
  masters, `... IS DUPLEX`), and once up **`0x7400 | (count - 1) << 4 |
  (number - 1)`** (its `0x11F2`: `or.w #$7400,d1`). The game (`0x2F548`)
  takes count = bits 4-7 + 1 and number = bits 0-3, and links only with
  2 to 4 nodes. Alone it reports `0x7400`. `0x8080` (`MASTER SITE IS NO
  EXIST`) and `0xC000` were not found in its program, *unconfirmed*
  where they come from.

The model tells the two forms apart by that `or.w #$7400,d1`
(`0x827C 0x7400`) in the uploaded program: it is in `dirtdvls`', not in
`lemans24`'s or `von2`'s.

**The ring, in the board's program** (*code*, not needed by the model and
not run): the master sends a token round the ring through the network
chip from shared memory `0xF000` (received at `0xF010`); each slave adds
one to its first byte and takes that as its number (a satellite keeps the
number and sets bit 7), so the master gets back the count of slaves.
Then it computes the size of the whole frame (`0x206` = block size ×
count) and gives the chip windows in 256-byte pages from `0x100`, the
blocks' area. How the chip moves the blocks round is not read; the
slots' order above is from the games. The board writes its beat at its
`0x8_0006`, which the host reads at `+4`: the two sides' byte order
within a word is *unconfirmed*.

**Version C's three programs** differ (section 3): `lemans24`'s and
`von2`'s build the status the first way (they differ elsewhere, 1,755
bytes, not read), `dirtdvls`' the second (2,754 bytes from
`lemans24`'s). `lamachin`'s, `magtruck`'s and `lostwsga`'s were not
compared.

## 3. The board's program (firmware)

The board has no ROM of its own in any set. **The game carries the 68000
program in its own program ROM** and uploads it. Three versions were
found:

| Version | Size | Found in (offset in the program ROM) |
|---|---|---|
| A | `0x22FC` bytes, reset `0x800` | `scud` and its sets, `spikeout` (`0x4`, the ROM's first bytes after a length word); `eca`, `harley`, `oceanhun` (`0x60_0004`, the same `0xFFE0_0000` in their larger ROM); `srally2` (`0xF_AB60`); `swtrilgy` (`0x1A_2D74`) |
| B | `0x2440` bytes | `daytona2`, `dayto2pe` (`0x7F_8004`, CPU `0xFFFF_8004`) |
| C | `0x2820` bytes, its handlers from `0x1800` | `lemans24`, `dirtdvls`, `lamachin`, `lostwsga`, `magtruck`, `von2`. Not one program: `dirtdvls`' differs from `lemans24`'s in 2,754 bytes and `von2`'s in 1,755, and the status has two forms (section 2.7) |

What version A does (*code*):

- **Main loop:** waits for a command from the level 2 interrupt and runs it from a table at `0x862` (the commands of section 2.2). It puts the answer in `0xC_0088` with bit 15 clear, and `0xE000` in the status at start.
- **`0xF000`:** runs the ring protocol. The master waits for the network's tick, sends, and counts the nodes. A slave waits up to `0x2A70` loops for the ring and takes its number from the master's frame. Either then sets the status: state 1, the node fields, and `0x0800` for no carrier.
- **Network chip:** reached through 8-bit registers at `0xC_0011`-`0xC_005F`. Which chip it is was not identified. Without a public manual for it, running this program (the model has a 68000 core, `crates/m68k`) would need that chip modelled from its program alone, so **running the firmware is not the way in**.

## 4. What reModel would need

### 4.1 A device model (`crates/model3`)

*Built (steps 1 and 2): `crates/model3/src/netboard.rs`; section 5 has
what it does and what it found.* The plan as written:

The board should be modelled as the games see it, not run (as Model 2's
is, `docs/hw/link-board.md` section 11). The 68000 program and its
network chip stay out. A `NetBoard` would hold:

- **Memory:** the 64 KB shared memory, the 128 KB program window (so the
  upload and `srally2`'s read-back work, and the role word can be read),
  and the registers at `0xC001_0000` (little-endian half-words, one per
  word).
- **Commands:** each answered at once: busy clear, `0x9000` answers 0,
  `0xA000` clears, `0xF000` starts. Then the status the library expects:
  - the `scud` library: `0x2000 | count << 5 | node`, or the other field
    order (section 2.2; step 1 settles which);
  - the `lemans24` library: count and node in the two bytes (right for
    `lemans24`'s and `von2`'s program; `dirtdvls`' codes them under
    `0x74`: section 2.7).
- **The beat:** it changes the header's `+4` half-word and the `0x0070`
  counter each frame.
- **Records:** at the frame boundary it takes the node's record from
  `0x0104`-`0x0143` and writes the others' into their slots
  `0x0500 + 0x400 * n`.

**Where it plugs in:**

- `Bus` (`crates/model3/src/bus.rs`): a `net: Option<NetBoard>`, decoded
  at `0xC000_0000`-`0xC003_FFFF`.
  - On the first board, `vf3`'s SCSI chip is at `0xC000_0000`, so the
    window is taken only by sets whose SCSI chip is at `0xF900_0000`
    (`scud`'s) and by every later-board set. `Board::place`, or the
    table it reads, would say so per set.
  - It must be in the save state (`crates/model3/src/save.rs`, a new
    section), and in `Machine::hash`.
- Absent (`None`), everything stays as today: reads 0, so every game
  sees no board.

### 4.2 The link play layer: what is board-neutral

From the code (as of `0.21.0-rc7` and the boot matrix work):

| Part | Board-neutral? |
|---|---|
| `crates/play/src/sync.rs`, `pacing.rs` | Yes (the frame rate is a parameter) |
| `crates/play/src/netpage.rs` | Yes: launcher UI over `linknet`, takes `romset::Game`/`LinkPlay` |
| `crates/play/src/netverdict.rs` | Yes, except `model2::pacing::FPS` (57.524) in its text and tests |
| `crates/linknet` | Mostly. Its records are `model2::link::NodeRec` (data only), and `driver.rs` holds a `LinkHub` and calls `NetLink::boundary(frame, &mut [&mut Model2Bus])` |
| `crates/play/src/netplay.rs` | `boundary(&mut model2::Machine)` and `model2::pacing::FPS`; the rest is neutral |
| `crates/play/src/link.rs` (same screen) | No: `LinkSet` holds `Vec<model2::Machine>`, i960 stops, Model 2 save states and sound, `SPLIT_GAMES` |
| `model2::link::LinkHub` | The hub's logic never looks at the i960. It reaches the board through `Model2Bus` (`put_local`, `apply`, `save`, `load`) |
| `crates/cli/src/link_run.rs`, `link_net.rs` | Model 2 only |
| The player's session (`crates/play/src/main.rs`) | Link play hangs off Model 2's `Session`; Model 3's `m3::Session` has no link or network code at all |

The hub's contract fits Model 3:

- Each node's record per frame, the others' records D frames late. The
  games tolerate late records (section 2.6), so a fixed D is safe.
- Ready, IDs and counts come from the hub. On Model 3 they become the
  status word.
- The two boards also agree on what a record is: Model 2's `tx` block
  and Model 3's 64-byte record are both "a block at an offset in the
  board's memory, copied to the other nodes' slots".

**A board-neutral interface** (one code path for both boards, as the user wants):

- **Move `NodeRec`, `LinkHub`, `Ghost` and `DelayChange` out of
  `crates/model2`** (into `linknet`, or a small `linkhub` crate).
- **A `LinkPort` trait the hub calls in place of `&mut Model2Bus`:**
  - `flags()`/`set_flags()` (started, master, start frame), for save
    states;
  - `own_block() -> Option<&[u8]>`;
  - `set_ready(ready, id, total)`;
  - `write_rx(slot, block, data)`.
  - `Model2Bus`'s link and Model 3's `NetBoard` each implement it.
- **A board trait for the player, `LinkSet`, `NetPlay` and the CLI:**
  - `run_frame`, `frames`;
  - `save_state`/`load_state`, `state_hash`;
  - `fps` (Model 2 57.524, Model 3 60 nominal);
  - the link port;
  - settings loading;
  - sound out;
  - the input script.

  Model 3's `Machine` already has all but the link port and settings:
  `run_frame` and `frames` (`crates/model3/src/lib.rs`), save states
  (`save.rs`), `hash`.
- **Per-game tables:** `romset::LinkPlay` entries for Model 3 sets. The
  offsets are the library's, not each game's (the `scud` library's
  `0x0104`/`0x0500`/`0x400`), and the role comes from the setting. The
  settings store for Model 3 is the kept file's EEPROM and backup memory
  (`model3::kept`), not `SettingsStore::IoBoard`. *Done in step 4*:
  `SettingsStore::Model3Kept`, the five `scud`-library sets' entries.
- **The player:** Model 3 runs in its own `m3::Session`. Link play needs
  either that session to take the same `LinkSet`/`NetPlay` (through the
  board trait), or one session type for both boards. Pads already share
  one hub (`crates/play/src/padhub.rs`), the model to follow.

## 5. Staged build plan

Each step is small and has a check. Steps 3 onwards wait for the Model 2
link play rework (section 6).

1. **The board answers "present", one node.** A `NetBoard` in
   `crates/model3` with the shared memory, the program window and the
   command register (busy cleared, 0 answers), and a status of "up, 1
   node, node 1".
   - *Check:* `scud` from a blank EEPROM (LINK ID MASTER, TWIN) passes
     `NETWORK CHECKING` and reaches its attract mode without `kept::alone`
     (`make m3-boot SET=scud M3_ARGS="--ppc-jit --screen ..."`).
   - Settle the status word's field order by which one `scud` accepts.
   - The same for `daytona2` and `lemans24`.
   - Unit tests on the register decoding (little-endian half-words).

   **Done, 2026-12-20.** What was built and found is under "Steps 1
   and 2: results" below.
2. **Every linkable set's menu walked.**
   - A `--keys` script per set to GAME ASSIGNMENTS, with `--screen`
     shots, to confirm section 1's lists and defaults.
   - With step 1 in, `kept::alone` is still the default for one cabinet.
     The board is not on unless a session asks for link play, so a single
     player's game and its benchmark hashes do not change.
   - *Check:* `make m3-test`. Every set's state hash is unchanged with the
     board off.

   **Done, 2026-12-20**: section 1's table is now from the menus.
3. **Two machines in one process, `m3-link-run`.** **Done, 2026-12-20**:
   "Step 3: results" below.
   - Two `model3::Machine`s, each with a `NetBoard`, joined by the hub (after
     it has moved to its neutral crate with the `LinkPort` trait): MASTER
     and SLAVE, the hub filling the slots at each frame boundary with D = 1.
   - *Check:* both pass the network check with count 2 and distinct
     numbers, pass `DIFFERENT VERSION PROGRAM` and the settings sync
     (`0x4BF80`), and the slave's settings bytes become the master's
     (`m3-ram-show`). A scripted race in which each machine sees the
     other's car (`--screen` of each).
4. **The record fields.** Find, by running two machines, what of the
   64 bytes is position, speed and car (`m3-ram-show` on the slots), for
   the ghost rules when a player leaves (`Ghost`). Do it per game, as
   `LinkPlay` does for Model 2.

   **Done, 2026-12-21**: "Steps 4 and 5: results" below.
5. **Save states and determinism.** The `NetBoard` in the save state. A
   two-machine run saved and loaded mid-race ends at the same pair of
   state hashes. D from 1 to 12 gives the same race (the games drop late
   records, so a larger D only adds delay).

   **Done, 2026-12-21**: the same section; `make m3-link-test` checks it.
6. **In the player.**
   - The Model 3 session runs a `LinkSet` (same screen) and `NetPlay` (LAN)
     through the board trait.
   - The launcher's link page lists Model 3 sets from their `LinkPlay`
     entries.
   - *Check:* `make hidden-play M3=1` with two machines, and the LAN boot
     matrix (`link-boot-matrix`) over loopback for one Model 3 set.
7. **The other libraries.**
   - The `lemans24` library's status (count and node bytes, `0xE000` start)
     and its shared memory layout, read from `lemans24`'s code, then
     `dirtdvls`, `lamachin`, `von2`. **Done for `lemans24`, `dirtdvls` and
     `von2`, 2026-12-21** ("Step 7: version C, results"); `lamachin`,
     `magtruck` and `lostwsga` have no link setting (section 1).
   - The `scud` library's other users: `daytona2` (its LIVE node),
     `srally2` (its relay), `harley`, `eca`, `spikeout`.
   - *Check:* each reaches a linked race or match between two machines.

### Steps 1 and 2: results (2026-12-20)

**The device** (`crates/model3/src/netboard.rs`, `NetBoard`), as the
games see it, one node on its own:

- **Memory:** the shared memory at `0xC000_0000` (64 KB), the program's
  memory at `0xC002_0000` (128 KB host, a board word in each host word's
  low half) and the registers at `0xC001_0000`: done `0x0000`, ack
  `0x0080`, command `0x0110`, status `0x0114`, reset `0x0180`, each a
  little-endian half-word in its host word. A `vf3` set's SCSI chip keeps
  `0xC000_0000`'s 256 bytes.
- **Commands** are answered at once with 0 (busy cleared, the done bit
  set): `0xA000` clears the shared memory, `0xB00x` sets the latch,
  `0xF000` starts the network. A command sent while the board is held in
  reset is answered when it is let go (`scud` does that).
- **Which program** the host uploaded is told from its bus error vector
  (section 3): version C's handlers start at `0x1800`. Version A and B
  report `0x2000 | count << 5 | node` once `0xF000` comes; version C starts
  by itself the frame after it runs and reports `0x7400` (section 2.2;
  since step 7, section 2.7's status by its program).
  `--net-ring COUNT,NODE` changes the `scud` library's count and number,
  for trying other rings by hand.
- **Each frame**, once started: the beat at `+4` moves on, and for
  versions A and B the counter at `0x0070` does and the node's block
  comes back in its slot (section 2.6).
- **Off unless asked:** `Bus::net` is `None` by default and only
  `Machine::set_net_board(true)` (`m3-boot --net-board`, `--net-ring`)
  makes one. With none, every path is as before: the bus decodes nothing
  new, `Machine::hash` and the save state add nothing (format 2 or 3, byte
  for byte as before) and `copy_from` (run-ahead) copies a `None`. With
  one, its memories and state go into the hash, the save state (format
  4, a line `net-board on`, refused by a machine without the board and
  the other way round) and `copy_from`. The count and number are
  settings, not saved. The checks below confirm the off case.

**Alone as the master** (section 1's last column), every set from a blank
EEPROM with its link setting set to MASTER where it is not already, the
board on, `--ppc-jit`:

- **Pass:** `scud`'s four sets, `daytona2`, `lemans24` (and as SLAVE, its
  default), `harley`, `spikeout`, `dirtdvls` (and as SLAVE, its default)
  and `von2`. Each goes on to its attract. (With the status then
  `0x7400` for every version C program; since step 7 a lone `lemans24` or
  `von2` master reads 0 and waits, as section 2.7 says the real program
  does.)
- **`srally2` does not:** as MASTER (CAR 1) it shows `CHECKING NETWORK
  NOW` for ever (15 commands answered, status `0x2021` accepted: its check
  at `0x7A140` wants bits 13-15 to be 1). Its wait at `0x7A160` compares a
  magic word `0x2236_0679` at the start of each node's slot (`0x900 +
  0x800 × k`) for k below a count at RAM `0x22_3190`; its sender
  (`0x7A3D8`) copies a double buffer at RAM `0x22_319C` to `0x100`. On the
  run that count, the buffer and the record it fills (RAM `0x4C_21D0`)
  were all still 0, so it waits somewhere before that loop, *unconfirmed*
  where. Not worked round: see "One node" below.
- **Stand alone, unchanged:** `scudj`, `srally2x` and `srally2` (STAND
  ALONE), `swtrilgy`, `eca`'s four sets, `lamachin`, `oceanhun`; `harley`
  as STAND-ALONE and `von2` as NO LINK. `srally2p` stops at `MALLOC
  FAILED` with the board on or off.
- **`von2` uses the `scud` library's commands** (17 answered, status
  `0x2021`), and its uploaded program's handlers are below `0x1800` (the
  model takes it for version A or B, *run*), though section 3 lists `von2`
  under version C from its code; *unconfirmed* which is right.
  **Corrected in step 7:** `von2` uses the `lemans24` library and
  uploads version C (*code*, and *run*: the same calls as `lemans24`'s,
  the program's handlers from `0x1800`, no command sent, its status read
  as section 2.7's). Nothing in `von2`'s code writes the command register
  (its other references to `0xC001_xxxx` are data, and `0x188DDC` the
  interrupt's acknowledge); the run above was not reproduced and what
  it ran is not known.

**"One node".** A master alone reports a ring of one, and shows it:
`scud`'s attract says `Up to 1 Players may race at once.`, `harley`'s
`NETWORK ID# 1 CABINET ID# 1`. That is the board telling the truth, and
for a single player the right setting is still stand alone, which
`kept::alone` keeps choosing; the board stays off unless link play asks
for it. So "one node" is not dressed up as anything else, and `srally2`'s
wait is left as it is: it needs either the other cars or what its loop
reads, which two machines (step 3) will show.

**The menus** (step 2). Each test menu opens with `test` and its cursor
starts on EXIT; `service` moves it down and `test` picks. In
`--keys FRAME:test*4,...` form, with tests 90 frames apart and services
30 (the first from the frame given; `t` a test, `sN` N services):

| Set | First key | To the master setting, saved |
|---|---|---|
| `scud` | none | a blank EEPROM is MASTER, TWIN |
| `daytona2` | 400 | a blank EEPROM asks for TIME ADJUST first: `s6 t` from frame 400 (40 frames apart) lets it go on as MASTER |
| `srally2` | 900 | `t s9 t s9 t s t s3 t`: GAME ASSIGNMENTS, LINK TYPE once to MASTER (CAR 1), EXIT, EXIT |
| `harley` | 900 | `t s9 t s t s3 t s5 t`: NETWORK ASSIGNMENTS (row 9; GAME ASSIGNMENTS is row 7), COMMUNICATION to NETWORK, which shows PRIVILEGE MODE MASTER |
| `lemans24` | 300 | `t s7 t s2 t2 s7 t s4 t`: COMMUNICATION MODE twice (SLAVE, NO LINK, MASTER) |
| `spikeout` | 1000 | `t s8 t s3 t s2 t s5 t`: COMM ID once (SINGLE to MASTER) |
| `dirtdvls` | 900 | `t s7 t s7 t3 s3 t s4 t`: COMMUNICATION MODE three times (SLAVE, SATELLITE, NO LINK, MASTER) |
| `von2` | 2600 | `t s8 t s3 t s17 t s4 t` (its test menu answers during the `INITIALIZING` count) |

GAME ASSIGNMENTS is that many services down from EXIT: `srally2` and
`swtrilgy` 9, `scud`, `spikeout` and `von2` 8, `harley`, `eca`,
`dirtdvls` and `oceanhun` 7, `lamachin` 6. The scripts were not kept:
these sequences are all they held.

### Step 3: results (2026-12-20)

**One hub for both boards.** Model 2's `LinkHub` (`crates/model2/src/link.rs`,
as of `0.21.0`) reaches a board through a trait,
`romset::link_port::LinkPort` (the board's flags for the hub's save, the
memory it reads the node's block from, ready with the node's number and
the count, a received block written at `rx + block × k`), in place of
`Model2Bus`. The hub's methods are generic over it in place, so every
Model 2 caller (`link-run`, `linknet`, the player) is unchanged and
`Model2Bus` implements it with what it had; `NetBoard` implements it for
Model 3. The trait is in `romset` because both boards' crates already use
it and neither uses the other's. The hub's own state, its records, delay
changes and leavers are the same code for both.

**The board joined** (`NetBoard::join`): the start (`0xF000`, or version
C by itself) reports "still looking" (state 0; version C `0xE000`) until
the hub has every node's start, then the hub's count and number (the
status `0x2041` for node 1 of 2, `0x2042` for node 2). The master is the
board whose role word `0x400` is 0; the others are numbered in the order
they started. The hub copies each node's block (`0x100`, the board's word
`0x404` in size) into the others' slots and its own, in layout 4; for
version C, whose shared memory is not known, it carries nothing.
(Version C since step 7: its role word `0x200`, its block size `0x204`,
its slots in layout 0, `NetBoard::hub_slots`; "Step 7: version C,
results".)

**`make m3-link-run`** runs NODES machines of a set, each with a joined
board, the hub at each frame boundary with D = 1 (`--delay`), each node
with its own keys and kept file. The same run gives the same state hashes
with and without the JIT (`scud`, 400 frames, *run*).

**Setting the cabinets up.** Each node's role is set in its test menu and
kept (`--save-kept DIR`, or `m3-boot --kept FILE`): changing a setting
while linked makes the two restart in turn, each 159 frames after the
other's network start, for ever (`scud`, *run*), so the roles go in kept
files first. The keys (`FROM: t s9 ...` is a `test` (`*4`), 90 frames to
the next, an `sN` N `service`s (`*4`) 30 frames apart, from frame FROM;
the other two as written):

| Set | Master | Slave |
|---|---|---|
| `scud` | blank | `300:test*4`, 8 services every 20 frames from 400 (`*3`), `560:test*3,620:service*3,640:test*3,680:service*3,705:test*3`, 7 services from 730, `880:test*3`, 4 services from 940, `1030:test*3` (LINK ID SLAVE, CAR NUMBER 2) |
| `daytona2` | 6 services every 40 frames from 400 (`*5`), `700:test*5` (the clock) | the clock, then `kept::alone`'s keys with LINK ID once and CAR NUMBER 2: ..., `1990:test*5,2080:service*5,2170:test*5`, 3 services from 2260, `2530:test*5`, 5 from 2620, `2800:test*5` |
| `harley` | `900: t s9 t s t s3 t s5 t` | `900: t s9 t s t s t s2 t s5 t` (NETWORK, PRIVILEGE MODE SLAVE) |
| `spikeout` | `1000: t s8 t s3 t s2 t s5 t` | `1000: t s8 t s3 t2 s2 t s5 t` |
| `srally2` | `900: t s9 t s9 t s t s3 t` | `900: t s9 t s9 t2 s t s3 t` (SLAVE (CAR 2)); with the board on |
| `lemans24` | `300: t s7 t s2 t2 s7 t s4 t` | blank (SLAVE) |
| `dirtdvls` | `900: t s7 t s7 t3 s3 t s4 t`, with the board on | blank (SLAVE) |
| `von2` | `2600: t s8 t s3 t s17 t s4 t` (step 3 had `s18`, which lands on BILLBOARD CONFIG and does not leave the page, *run*) | `2600: t s8 t s3 t2 s t s16 t s4 t` (SLAVE, SEAT B) |

**Per set, two machines** (all *run*, `--ppc-jit`'s JIT, D = 1):

- **`scud`** (MASTER car 1, SLAVE car 2): both pass `NETWORK CHECKING`
  at frame 218 with count 2 and numbers 1 and 2, then `DIFFERENT VERSION
  PROGRAM` and the settings sync. **The slave's settings bytes become the
  master's**: with the master on NORMAL and NORMAL (SPRINT) the record's
  `+0x15` and `+0x1F` (shared `0x119`, `0x123`) are `0x81`, `0x80` on both
  nodes; with the master on HARD and GRAND PRIX they are `0x82`, `0x81` on
  both, whatever the slave's own EEPROM holds. The attract says `Up to 2
  Players may race at once.` A coin on each: course select, `ABOVE CHOICE
  WAS SELECTED BY DRIVERS.`, car select, and a race of two: positions
  `01`/`02` and `02`/`02`, the cars of the other colour, each seeing the
  other ahead with its `1P` or `2P` marker when it is behind (the slave
  braking at frame 3400 to let the master by). With the received blocks
  by node number (the hub's layout 2) the game got as far as course
  select and then waited at `Waiting for the other Players` for ever,
  each node's group list holding only itself; with the own block first
  (layout 0) the slave never passed `NETWORK CHECKING`.
- **`daytona2`** (MASTER car 1, SLAVE car 2): passes (`THIS IS SLAVE
  MACHINE`), its attract, and a race of two, positions swapping, car `2`
  seen ahead from car `1`. Two cabinets with the same CAR NUMBER stop the
  check with `ERROR: Multiple car_number (1)`.
- **`harley`** (NETWORK, MASTER and SLAVE, both CABINET ID 1): `THIS
  MACHINE IS MASTER CONTROLLER. NETWORK ID# 1` and `THIS MACHINE IS
  SLAVE. NETWORK ID# 2`; its blocks are `0x800`. Two coins a credit; a
  race of two, `1st / 2` and `2nd / 2` changing hands, the other rider
  beside at the start.
- **`spikeout`** (COMM ID MASTER and SLAVE): `THIS IS MASTER SITE` and
  `SLAVE SITE`, blocks of `0xC00`; a coin and start on each: SPIKE and
  WHITE in the same stage together, each machine's HUD showing the other
  player's health.
- **`srally2`** (MASTER (CAR 1), SLAVE (CAR 2)): **two machines pass
  `CHECKING NETWORK`**, which a master alone never does (step 1): the
  board starts at frame 721 and the attract says `LINK GAME OK`. So its
  wait alone was for the other cars. A race of two, `1st/2` and `2nd/2`,
  the slave seeing the master's car. 13 commands, blocks of `0x800`.
- **`lemans24`** (MASTER, SLAVE) and **`dirtdvls`** (MASTER, SLAVE):
  version C; the link comes up (`0x7400` on both) and each runs its
  attract, but a coin and start on each gives two single games, screen
  for screen the same (`lemans24`'s course select says single play): the
  hub hands version C no block, its shared memory being unknown (step 7).
  Done in step 7: they race each other ("Step 7: version C, results").
- **`von2`**: does not start the board (explained in step 7: its start-up
  is long, see "Step 7: version C, results"). From a blank EEPROM (NO LINK) it
  sends no command, as expected; set to MASTER (with the board on, then
  kept) its `INITIALIZING` count runs past 100% (110%, 151%, 191% ...),
  it holds the board in reset and sends no command, alone or two
  machines, and with the build from before this step too. Step 1's pass
  (17 commands) was not reproduced; what it waits for is *unconfirmed*.
  Its uploaded program is version C by its handlers (`program Lemans`),
  agreeing with section 3.

**For step 4**, what `scud`'s record holds so far (the record from `0x104`,
offsets in it): `+0x08` a count down while a race is being set up (the
course select's), `+0x0B` how many nodes are in the node's group and
`+0x0C` on their numbers, `+0x15` and `+0x1F` the synced settings, `+0x18`
the number of the group's leader (the node a joining node follows,
`0x15DD0`), `+0x34` the frame stamp, `+0x3C` the checksum (*code*, the
numbers *run*). The car itself is past the record (above). Still to do:
the cars' fields per game for the hub's `Ghost`, `romset::LinkPlay`
entries for the Model 3 sets (`tx` `0x100`, `rx` `0x100` + the block,
layout 4, the role from the kept file); version C's layout is found
(step 7).

### Step 7: version C, results (2026-12-21)

**The board.** `NetBoard` takes version C's role from the board's word
`0x200` (0 the master), its block size from `0x204`, and gives the hub
its slots by `NetBoard::hub_slots`: `tx` = `rx` = `0x100`, layout 0 (the
own block first, node (own + k) mod count's in slot k: section 2.7).
That is a layout the hub already had (`model2::link::source`), so the
hub is unchanged and both boards and both libraries go through the
same code; `m3-link-run` takes the slots from the board. The status is
section 2.7's, by the program: while looking 0 (`dirtdvls`' `0x4040`),
then `0x0100`/`0x0101` (`dirtdvls` `0x7410`/`0x7411`) for two nodes.
`m3-link-run --dump DIR` writes each node's RAM, board program and
shared memory, which is how the programs were read.

**Two machines** (all *run*, `make m3-link-run`, the JIT, D = 1, kept files
set with section 5's keys):

- **`lemans24`** (MASTER, SLAVE): status `0x0100` and `0x0101`, blocks of
  `0xCC0`; `Initializing Lemans System now.` (the record sync, `0x8B230`),
  its attract; a coin and start on each (coins at 2400, starts every 200
  frames from 2700, the accelerator from 4300): the course select offers
  the 24-hour race as `通信プレイ` (link play), car select, and the race:
  each sees the other's car, the slave with a `1P` marker over the
  master's car ahead and the master with it behind.
- **`dirtdvls`** (MASTER, SLAVE): status `0x7410` and `0x7411`, blocks of
  `0xE00`; RAM `0x2257AC` (count) 2 on both, `0x2257B0` (number) 0 and 1,
  `0x2257C0` (a good record came) 1; each node's table holds the other's
  record of the frame before (its frame count one behind the sender's).
  In the race (coins at 4000, the master's accelerator from 5250, the
  slave's from 5600) the slave sees the master's buggy beside it with a
  `1P` arrow.
- **`von2`** (MASTER SEAT A, SLAVE SEAT B): status `0x0100` and `0x0101`,
  blocks of `0xCA0`, `THIS IS MASTER SITE` / `THIS IS SLAVE SITE`, `<THIS
  IS THE #1 SITE OF 2>` / `#2`; both attracts run (the robots in their
  seats' colours) and the records cross each frame, their check word
  good (RAM `0x38DBB8` per slot). **No match**: a coin leaves it on its
  logo screen, linked or not, as it does alone (`docs/games/von2.md`:
  its 2D data from the block device is missing), so a two-machine match
  could not be tried.

**`von2`'s start-up (item 2).** It is not stuck, and it is not the
board: `von2` loads its 3D data item by item at start (`0x684DC`, from
`0x1A9C`), and its `INITIALIZING` count goes up once for every frame it
waits (`0x19E8`; 100% is 2,446 frames). Each item waits for a counter
that the handler of interrupt source `0x08` moves (`0x189264`, RAM
`0x462E50`; `0x188924` from `0x188C9C`), for at most 2 frames
(`0x1840C4`, `0x18430C`). The model raises only source `0x02`
(the frame), so every item takes the 2 frames and the count runs to
about 200%, some 5,500 frames (`docs/games/von2.md` saw the same with no
board). Only after that does the game run its network check (`0x38B8`,
from `0x1CB4`), which releases the board's reset; the board starts at
frame 5,528 on both machines (*run*). Step 3's runs stopped before that.
Its kept file and settings play no part in that wait (*code*: the
loader waits on that counter alone).
What source `0x08` is was not looked into then: modelling it would change
every set that enables it, outside the link's work. *Since 2026-12-21* it
is: the 3D hardware's geometry done, raised an eighth of a frame after
each trigger (`docs/hw/model3.md`, "Interrupts"); `von2`'s count now
reaches 100% and its warning comes at frame about 2,780, so the network
check and the board's start come that much sooner (*unconfirmed*: the
two-machine run not repeated).

**Alone** (`m3-boot --net-board`, no hub): `lemans24` as MASTER waits at
`CHECKING NETWORK` (status 0, its debug page `COMM NODE 0001`, *run*);
`dirtdvls` passes (`0x7400`, *run*); `von2` waits as `lemans24` does
(*code*). `--net-ring COUNT,NODE` still fakes a ring for a lone board.

### Steps 4 and 5: results (2026-12-21)

**Each set's blocks** (all *run*, two machines, `m3-link-run --at F
--watch ADDR,..` on the block at shared `0x100` and the slots, races of
two at D = 1; offsets in the node's block, from the shared memory's
`0x100`). The block size is the board's word `0x404` as the host sets it,
the same on every run of a set; the library's own record (section 2.6) is
only `scud`'s: each game's block is its own.

| Set | Block | The node and its liveness | Its car (or player) | Checksum |
|---|---|---|---|---|
| `scud` | `0x400` | the record `0x04`-`0x43`: `0x0F` and `0x10` its group (count, numbers), `0x34` the car number less one (0, 1; *unconfirmed* which setting: read from the game's settings at `0x4B6C4`, *code*), the frame stamp at `0x38` (the same on both nodes) | the game's car object, `0x44`-`0x107` (copied whole, `0x4AEB0`; the reader `0x4B0BC` takes its fields into the other car, *code*): its index at `0x48`, **position** three floats at `0x60` (x, height, z), **speed** a float at `0x78` (units a frame: × 207 is the HUD's km/h at 164, 101 and 100 km/h and 0 at the time-up), a 3 × 3 rotation at `0x94`; then a pair of half-words per car from `0x124` (`0x4AEC4`) | `0x40`: the sum of the 15 words before it (32-bit, big-endian; *run* on every record read) |
| `daytona2` | `0x350` | a count of the node's frames at `0x08`, the shared frame stamp at `0x38`; `0x44`-`0x60` differ between master and slave (*unconfirmed* what) | from `0x64`: **position** two floats at `0x6C`, `0x70`, **speed** a float at `0x7C` (× 207 is km/h: 256 and 209 on the HUD), to `0xD3`; then an entry of `0x18` bytes per computer car from `0xD4` | `0x3C`: the sum of the record's other words `0x04`-`0x63` (32-bit, big-endian, *run*) |
| `srally2` | `0x800` (a race of two uses `0x1C0`) | the node's index at `0x00` and `0x04` (0, 1), a count of its frames at `0x14`; `0x2C`-`0x58` the master's own | from `0xC8`: **position** three floats at `0xC8`, its distance along the stage a float at `0x11C` (rising through the race), to `0x1BF` | none found |
| `harley` | `0x800` | the node's number at `0x04` (1, 2), the master's own fields at `0x10`-`0x1F` and `0x84`, the shared frame stamp at `0x24` | from about `0x180` to the end, much of it doubles (from `0x210`); position and speed not told apart | none found |
| `spikeout` | `0xC00` | four entries of `0x200` from `0x100`, a frame's each (its stamp at `+0xDC`), and the header's frame counters at `0x00` and `0x58` | nearly every word the same on both nodes; each node's own words at `+0x08`, `+0x0C` of each entry and at `0x900` (*unconfirmed*: the players' inputs, both machines working out the same fight) | none found |

**The entries** (`crates/romset/src/games/model3_link.rs`, reached from
`romset::games::link_play` as Model 2's are): `tx` `0x100`, `rx` `0x100` +
the block, the block above, the most nodes (`scud`'s and `daytona2`'s
8, the hub's limit; the others 4, from their menus), `pos_off` where the
position is three floats. The cabinet's role and car number stay the
game's own, set in its test menu and kept: a new `SettingsStore` variant,
`Model3Kept`, says so, with an empty record and nothing patched (Model 2's
stores load and dump nothing for it). The order of the received blocks is
the board's, `model3::netboard::LAYOUT` (4), not a field of the entry.
`m3-link-run` takes all of it from the entry (a board whose word `0x404`
says otherwise is followed, and the run says so); a set without an entry
(`lemans24`, `dirtdvls`) gets `scud`'s geometry and a frozen leaver.

**A player who leaves** (`m3-link-run --leave NODE:F`, the hub's
`Ghost`, the same code as Model 2's): the entries' rule is Model 2's
mirror, the leaver's block a copy of the lowest node still playing **but
for its car**, which stays where it was (`ghost_keep`: `scud` `0x44`-`0x107`,
`daytona2` `0x64`-`0xD3`, `srally2` its index and `0xC8`-`0x1BF`, `harley`
its number and `0x180` on, `spikeout` its own words). Every range kept is
outside the bytes a game checksums, so the copy carries the survivor's good
checksum and the hub needs no `ghost_sum` (its sum, Model 2's, is
little-endian over the block's first 16 words: neither Model 3 checksum is
that). Runs, two nodes, a node leaving at frame 4600 in the race, then on
(`scud` through the time-up, the attract, a coin on each, the course select
and a second race):

| | leaver | first race | next game |
|---|---|---|---|
| `scud`, frozen (`--ghost freeze`) | node 2 | node 1 races on; the parked car stays | stops at `SELECTION UNDERWAY. Please Wait!` for ever |
| `scud`, link down (`--ghost down`, as `drop_at`) | node 2 | status back to "looking" on both; they race on, the other's last block stays | not run |
| `scud`, a full copy (`--ghost-keep` none) | node 2 | the ghost car drives on the survivor's own, the two colliding | not run |
| `scud`, mirrored but for the car (the entry's) | node 2 | node 1 races on, the leaver's car parked; time-up at 8,000 | attract, course select (`ABOVE CHOICE WAS SELECTED BY DRIVERS.`), and a second race with the parked car in the field (`02/02`) |
| `scud`, the same | node 1 (the master) | node 2 races on (it runs into the parked car: `REVERSE!`) | course select and a second race: **the master's leaving does not stop `scud`**, unlike Model 2's `srallyc` |
| `daytona2`, the same | node 2 | node 1 races to the time-up and the attract | course select, car select and a second race of `1/8` laps |
| `daytona2`, the same | node 1 (the master) | **node 2's race never ends**: its lap count stays at `2/8` and its clock runs on (frame 16,500), as Model 2's `daytona` with its master gone | - |
| `srally2`, `harley`, `spikeout`, the same | node 2 | node 1 races (fights) on to the end of its game and its attract (to frame 9,000) | not run |

Keeping `scud`'s car number byte `0x34` as well (with the checksum
recomputed big-endian) gave the same pictures through the second race; it
is not kept, so the hub stays Model 2's. Three and four nodes: "Three to
eight cabinets" (the survivors race on). *Unconfirmed*: what the games do
with a node whose record keeps the survivor's group and numbers over a
whole session.

**Save states** (`m3-link-run --save-at F FILE`, `--load FILE`): the file
holds each machine's state (its `NetBoard` with it, section "Steps 1 and
2") and the hub's (`LinkHub::save`: the records, views, flags and leavers);
a load takes the run's own settings over it (the entry's geometry, the
layout, the ghost and leavers). **A `scud` race saved at frame 5000 and
loaded ends at frame 6500 on the same pair of state hashes as the unbroken
run** (`872b52042e637c13`, `469b151f0210f39e`, with the JIT), and so do
saves at 4500 with D = 1 and D = 12 (`make m3-link-test`).

**The delay** (`--delay D`): with `scud`'s race, D from 1 to 12 all give a
race of two with the same outcome: link ready at frame 217 + D, the same
order (node 2 first, node 1 second) through the race to the time-up at
frame 7,900, both cars stopped within 26 units of each other's D = 1
places; only the slave's own clock shows the delay (`01'00"05` at D = 1,
`01'00"25` at D = 12). The state hashes differ with D, as they should: the
records arrive later. `daytona2` at D = 12 races the same (positions
changing hands as at D = 1).

**`make m3-link-test`** (`tools/m3-link-test.sh`, about 40 s, two `scud`
machines, needs the ROMs): makes the two cabinets' kept files, then races
them to frame 5000, saved at 4500, at D = 1 and D = 12, each loaded from
its save to the same hashes, with each machine holding the other's car in
its slot and both moving; and node 2 leaving at 4500 from the save, node 1
racing on with the link up and the leaver's car parked. At 40 s it is too
long for `make check`; it belongs with the link tests run before a link
change is pushed.

**Network, headless (`m3-link-net`, 2026-12-21).** The network half of
step 6 without the player: `remodel m3-link-net SET --host PORT --nodes N
--delay D` (or `--join HOST:PORT`) runs one Model 3 machine with a joined
`NetBoard`, its blocks carried over UDP in lockstep by the session Model 2's
`link-net` uses: `linknet`'s setup, `Session` and `NetLink` holding the
`LinkHub`, unchanged, the board reached through its `LinkPort`. The machine
and the hub are `m3-link-run`'s (shared code in `crates/cli/src/m3_link_run.rs`:
the set's geometry, the slots following the board, the node's machine), so
the same keys, kept file and D give the same state hash. Model 3's frame
rate (60) is the session's; the settings the hosts agree on are the entry's
empty image (each cabinet's role is its own kept file); the ROM check is a
hash of the program, data and model ROMs; no mDNS. `make m3-link-net-test`
(`tools/m3-link-net-test.sh`, about a minute and a half) runs, side by side,
each of `scud`, `daytona2`, `srally2`, `harley` and `spikeout` (`SETS=` picks
some) as two processes over loopback at D = 3: the cabinets set up in their
test menus (the step 3 table's keys) and kept by `m3-link-run`, a coin and a
start on each and the accelerator (the fight's buttons in `spikeout`), each
process's hash equal to `m3-link-run`'s for its node; and for `scud` the same
under faults and with a player leaving (*run*, 2026-12-21; `scud`'s hashes
changed since the first runs of this test, `280fb28eccd239cd` and
`790fff9f6f2ec4c5` then, the script from before this change giving the new
ones too on this build):

| Set, case (to frame) | Node 0 (MASTER) | Node 1 (SLAVE) | `m3-link-run`'s |
|---|---|---|---|
| `scud` clean (5000) | `5bcdb55d3475bfbd` | `2e390e288cae708a` | the same |
| `scud`, 5% loss, 2% duplicates, 30 ms jitter, 5 ms latency (about 300 datagrams dropped a run) | `5bcdb55d3475bfbd` | `2e390e288cae708a` | the same |
| `scud`, node 1 leaves at 4500 (`--leave-at`): node 0 logs drop frame 4500 and runs on to 5000 | `752f5997204c6bde` | (left) | `--leave 1:4500`: the same |
| `daytona2` clean (4500) | `66249c53294e18eb` | `11037cf4d0e40954` | the same |
| `srally2` clean (4000) | `1513f5d06d26ed9f` | `378f6e6151c5fd96` | the same |
| `harley` clean (3800) | `eb4525d545e4925d` | `2781c7cdedf4f74c` | the same |
| `spikeout` clean (3000) | `0d00d09780292127` | `6f930c9e22b892e5` | the same |

`linknet`'s `MAX_BLOCK`, 4 KB since the board-neutral rework, fits every
set's block (`spikeout`'s `0xC00` the largest). The player's network game
(step 6, below) hashes the ROMs as `m3-link-net` does
(`linknet::parts_hash`).

### Step 6: the player, results (2026-12-21)

Model 3 link play is in the player, through the code Model 2's uses: a
`model3::Machine` is a `link::Board` (`crates/play/src/m3/linked.rs`: its
60 frames a second, its network board as the hub's `LinkPort`, its state,
hash and sound boards' state), so one screen runs a `LinkSet<Machine>` and a
network game a `NetPlay`, with `link::cells`' layout, `NetPacer`, the
launcher's Play together and its network page (`netpage::NetGame` stands for
a set of either board). `link::play_for`, `title_links`, `title_machines`
and the new `on_screen` answer for a Model 3 set through `m3::linked`.

- **One screen** (`--game SET --players N`, `--model3 SET --players N`, the
  launcher's Play together): the board thread runs the other machines in
  lockstep with the window's own (`LinkSet::step`, each on a thread kept
  for the session: docs/hw/model3.md, "Link play"), each with its own
  lister thread and renderer, drawn into its cell. Each seat plays its own
  cabinet's player 1 controls, numbered as player `s + 1`'s (the pads, the
  keyboard and the Players screen seat them as Model 2's link play does);
  `--keys` works every machine. Every machine's sound boards run, as Model
  2's link play runs them: the `LinkSet`'s `sounds`, one `sound::Sound`
  each (its own thread and audio stream), fed the machine's MIDI bytes by
  `Board::send_sound` and mixed by the same `link_audio` setting (the menu's
  Sound tab and `--link-audio`, default Player 1 loudest: the others at
  30%; Player 1 only leaves their boards off). A `--frames` run prints
  each machine's sound (`link sound`: seconds made, the time the boards
  took, the peak level and the boards' state hash). Each machine's boards
  take a thread of their own about 1.6 ms a frame (`daytona2`) to 4 ms
  (`scud`'s race) on a quiet 12th-gen i9, off the board thread's path; on a
  loaded machine the extra threads compete with the board model's for cores.
- **Network** (`--game SET --host [PORT]` / `--join HOST:PORT`, the
  launcher's Host and Join): the lobby is Model 2's; this window's cabinet
  runs through `NetPlay` and `NetPacer` on the board thread. The hosts
  agree on a hash of the program, data and model ROMs (`m3::linked::rom_hash`)
  and on the empty settings image (`linknet::settings_hash` gives a board
  without one, `SettingsStore::Model3Kept`, the empty image's hash).
  `--model3 SET` refuses `--host`/`--join` (the lobby needs `--game SET`).
- **Roles and car numbers** are set in each cabinet's settings EEPROM at the
  start (`m3::linked::set_role`), decoded from menu-made kept files and the
  games' settings code (*code*, and *run*: patched files boot with the
  role, `GAME ASSIGNMENTS` shows it, and two patched machines link):

| Set | Bytes (EEPROM, the file's order) | Values | Check |
|---|---|---|---|
| `scud` | LINK ID `0x1F`, CAR NUMBER - 1 `0x1E`; copy at `+0x3A` | 0 SINGLE, 1 MASTER, 2 SLAVE; car 0-7 | CRC-16/XMODEM of `0x0C`-`0x45`, byte pairs swapped, at `0x06` (low byte first); the image again in the backup memory at `0x1E020`, a word each 4 bytes |
| `daytona2` | the same | 0 SINGLE, 1 MASTER, 2 SLAVE, 3 LIVE; car 0-15 | the same |
| `harley` | COMMUNICATION `0x20` (1 NETWORK), PRIVILEGE `0x23` (0 MASTER, 1 SLAVE), CABINET ID - 1 `0x22` | | the same |
| `spikeout` | COMM ID `0x1F` | 0 SINGLE, 1 MASTER, 2 SLAVE | the same |
| `srally2` | LINK TYPE, bits 6-8 of the word at `0x18` | 0 STAND ALONE, 1 MASTER (CAR 1), 2-4 SLAVE (CAR 2-4) | CRC-16/GENIBUS of `0x10`-`0x7F`, pairs swapped, at `0x0A` |
| `lemans24` (2026-12-29) | COMMUNICATION MODE `0x18`, Cabinet Number - 1 `0x32` | 0 MASTER, 1 SLAVE, 2 SATELLITE, 3 NO LINK; cabinet 0-3, 4 SATELITE | CRC-16/XMODEM of `0x0C`-`0x43` from `0x5A81`, pairs swapped, at `0x06`; no copy, nothing in the backup memory |
| `dirtdvls` and its clones (2026-12-29) | COMMUNICATION MODE `0x18`, MACHINE ID - 1 `0x2F` | the same; machine 0-3 | the same |

  The game takes its EEPROM when the header, the game's ID and the first
  copy's CRC are good, else the backup's image if that passes, else its
  defaults (*code*, `scud` and `daytona2`); the patch writes both. A
  session's cabinets are kept in `SET/link/nodeN.kept` (made from the
  player's own cabinet the first time, so its settings and rankings come
  along), each re-patched every session; the player's own kept file is
  never written by a linked session. The clones (`scuda`, `scudplus`,
  `scudplusa`, `dayto2pe`, `harleya`, `spikeofe`) take their parents'
  bytes and link with them (*run*: "The clones"). `scudj` takes none: its
  menus have no link setting ("The clones"). `srally2x` takes none: it has no race of two, and
  `srally2`'s role bits leave one alone waiting on the network for ever
  (docs/games/srally2.md, "Link play"), so it is not offered. A set not decoded would fall back to the step 3 menu keys
  (`m3::linked::role`, two cabinets). `lemans24` and `dirtdvls`: "Version
  C's roles" below.
- **A master leaving**: `LinkPlay::master_leaves` says what a game's
  others do (`srallyc`: the next game waits; `daytona`, `daytona2`: the race
  never ends; `scud`: races on), and a network session tells the players
  when the master's host leaves, as a toast and a log line.

Runs (*run*, `make hidden-play`, the race keys of `m3-link-test`):

| Run | Result |
|---|---|
| `scud --players 2 --frames 4600` | `link ready: IDs [0, 1]` at frame 218; machine 1 2nd of `02` with the `2P` car ahead, machine 2 1st of `02`; combined state hash `d3263a2a016341e1` |
| `daytona2 --players 2 --frames 5200` (coin, start, accelerator) | link ready at 228; car `1` and car `2` racing, each 2nd/1st of `02` and the other's car in view; combined `ca99dec2d482e5f6` |
| `scud --host 47931 --net-players 2` and `--join 127.0.0.1:47931`, two hidden players over loopback | the lobby starts at 2 players, D = 2, link ready at 219 on both, the race of `02` on both screens, 2 and 4 of 4,600 boundaries held |
| `scud --players 2 --frames 4600`, the race keys, sound (2026-12-21) | both machines' sound boards run: 76.7 s made each, peak -7.3 dBFS (machine 1) and -19.0 dBFS (machine 2, Player 1 loudest's 30%), the boards' states `cde21ce08f14694a` and `d8f29a7dc75b41b3`; `--link-audio mix` -10.4 and -11.5 dBFS; `p1only` machine 2 off. Combined state hash `b55486378b6c34be` in all three: the sound never reaches the machines |
| `daytona2 --players 2 --frames 5200`, sound | 86.7 s made each, peak -6.9 and -17.3 dBFS (Player 1 loudest); `pan` -8.3 and -8.0 dBFS (one left, one right); combined `903599e304f09cb7` in both |

The other linked sets over the network the same way (2026-12-21, *run*):
two hidden players over loopback, `--game SET --host PORT --net-players 2`
and `--join 127.0.0.1:PORT`, each with `--keys` of the set's play-through
(`tools/m3-playthrough.sh`: a coin, a start, the accelerator and the wheel
on a timetable; the fight's buttons in `spikeout`) and `--shot` at the
last frame. Every cabinet was made by the player (`link/nodeN.kept` from a
new cabinet, `set_role` patching it): no set needed a fix. The end line
now says how many of the session's state checks (a hash every 60 frames)
passed; none failed in any run (a failed one ends the session `out of
sync`):

| Set (frames) | Link ready (D) | Race of two | Held, host / joiner | Checks |
|---|---|---|---|---|
| `daytona2` (3500) | 230 on both (2) | the rolling start, `2`/`02` and `1`/`02`; at 5200 (another run) `1`/`02` and `2`/`02`, the other's car ahead of the leader in view | 17 and 19 of 3,500 (0.5%); 464 and 388 of 5,200 (8.9%, 7.5%) in the run with the machine loaded (load 27 on 20 threads: the verdicts blamed each side's speed, the network's share 3%) | 58 |
| `srally2` (4500) | 722 on both (2) | `1st/2` with the other car in the mirror, `2nd/2` with the master's car beside | 34 and 28 of 4,500 (0.8%, 0.6%) | 74 |
| `harley` (3450) | 357 on both (3) | `2nd / 2` with the other rider (marker `2`) beside, `1st / 2` | 59 and 56 of 3,450 (1.7%, 1.6%); 18 and 15 of 4,500 in another run | 57 |
| `spikeout` (4000) | 275 on both (2) | SPIKE and WHITE fighting in the same street, each HUD with the other's health | 3 and 4 of 4,000 (0.1%) | 66 |

**The master leaving `daytona2`** (*run*): the host's player quits at
frame 4200, mid-race; the joiner's log says

    net link play: P1 left - racing on alone
    net link play: that was the master cabinet: the race can't finish without it (leave and host a new game)
    net link play: P1 dropped at frame 4200 (agreed by the players left)

(with the toasts) and its game runs on to frame 6500, `1`/`02`, lap `1/8`,
as step 5 found on one screen.

**Saves, Reset game and the rest, as Model 2's** (2026-12-22). What a
same-screen link session does is now Model 2's in every row, through the
same code:

| Feature | Model 2 link play | Model 3 link play now |
|---|---|---|
| Quick save, quick load, the slots | the whole set: the machines, their sound boards, the hub (`LinkSet::save`'s tail after machine 0's state), in the session's own folder `SET-linkN/saves/` | the same tail in the state file's sound part (`m3::live_part`), in `SET/link/saves-N/`; a load goes back to where it was if the save will not load |
| Resume (Continue), `--start-from` | kept on leaving, in the session's folder; `--start-from` with `--players` | the same (`m3::start_file` takes the player count); none for a `--keys` run, as a Model 2 `--input` run keeps none |
| Reset game | the session again from power-on: EEPROMs written, every machine and the hub new, the resume state left | the same on the board thread (`m3::switches::restart_link`): each `nodeN.kept` written, the cabinets made as a session's start makes them (`linked::cabinets`, `linked::machine`), a new hub, the sound boards reset |
| Factory settings | the set's files (its own and the `SET-linkN` copies) deleted, the session from power-on | the player's own kept file and resume state and the `link/` copies (`factory::model3_link_files`, also deleted by a single game's Factory settings now, as Model 2's), the session from new cabinets |
| Cheats, photo mode, operator menu, run-ahead, smooth motion | off: no Cheats or Photo mode row, F8 says "not in link play (it is one machine's picture)", the operator row greyed "Not in link play", the motion rows greyed | the same rows and words (`photo::refused`, `operator::allowed`) |
| Network game | saves, Reset game and Factory settings refused ("Save states are off in a network game", "A network game can't be reset from one machine", "Factory settings aren't available in a network game"), the menu says the game runs on, cheats greyed | the same words (`saves::NET_SAVES` and the rest, now shared), `running` in the menu |
| The menu's sound levels | every machine's sound boards (`LinkSet::set_mix`; before, machine 1's alone on both boards) | the same, the board thread applying them |
| Player 1 only mid-session | the others' boards stop and their streams close | the same: the window, which holds the streams, closes them when the board thread says (`Shared::streams_off`) |
| A mode that adds boards, then Reset game | the new session makes every board the mode wants | the same (2026-12-22): the window makes the missing boards and opens their streams before it asks for the reset (`Session::reopen_link_sounds`), the board thread puts them in with the new cabinets (`LinkSet::put_back`) |
| The JIT's hot-block list | every machine's JIT shares the session's list (2026-12-22; before, each linked machine read its own copy of the file and its additions were never kept) | the same: `linked::machine` gives each machine the session's list, which Reset game keeps (`power_cycle`, `restart_link`) |

A load also keeps the session's own hub set-up (`LinkHub::set_up_as`):
the saved hub state leaves out the game's link RAM geometry and the board's
slot order, so before this a load fell back to the defaults, which a Model 3
set (`netboard::LAYOUT`) and the Model 2 games with geometry of their own
(`sgt24h`, `overrev`, `von`, `stcc`, `skisuprg`) went on wrongly from.

Runs (*run*, `make hidden-play`, the race keys of `m3-link-test`,
`--fast`; `--quick-save-at`, `--quick-load-at` and `--reset-at` now work on
both boards):

| Run | Result |
|---|---|
| `scud --players 2 --frames 4800`, unbroken; and with `--quick-save-at 4300` | combined `bf5e08435bb4a05b` both (machine 1 `b9e103fce783730e`, machine 2 `cbf62b375f5bea3e`) |
| the same with `--quick-save-at 4300 --quick-load-at 4600` | combined `b8794c5549d030e8` at the save and after the load, and `bf5e08435bb4a05b` at 4800, both machines' hashes and both sound boards' states as the unbroken run's (before the hub fix: `09b251855e06b39f`) |
| `daytona --players 2 --frames 3400` (Model 2), save at 2800, load at 3100 | `d7558ed4eb6c9da6` at the save and the load, `7d6a1a0e73f7a58a` at 3400 as the unbroken run |
| `scud --players 2 --reset-at 1000 --frames 4800`, `--home` kept | the cabinets made again, link ready at 218 again, combined `5fc2835b4016c559`: the same as a new session (`--frames 4800`) started from the files a `--frames 1000` run left |
| `daytona --players 2 --reset-at 1000 --frames 3400` (Model 2) | `7d6a1a0e73f7a58a`, a new session's |
| `scud --players 2 --sound-db -20 --music-db -30`, then the menu's Effects +15 dB and Music +20 dB (`--nav`) | peaks -32.3 and -43.9 dBFS unchanged, -17.3 and -28.9 dBFS changed: both machines 15 dB up |
| the menu's Link play sound to Player 1 only (`--nav`) | `link sound machine 2: off, its audio stream closed` |

Left (three to eight cabinets and the clones are done: "Three to eight
cabinets" and "The clones" below): a real pad on the seats; the network
page's look (the user's designs); a link audio mode that adds a machine's
boards mid-session gets them at the next start or Reset game on both boards
(a Model 3 `--reset-at` reset, which the window does not see, leaves them
off); a parent and a clone whose games race together (`harley` and
`harleya`, `spikeout` and `spikeofe`, `scudplus` and `scudplusa`) cannot
join over the network, whose hosts must run the same chips; more than 8
`daytona2` cars. (`lemans24` and `dirtdvls` over the network, and why
`daytona2` and `dayto2pe` stall together: "Version C's roles" and "The
clones".)

### Three to eight cabinets (2026-12-29)

**How the cabinets are set.** `m3-link-run --roles` makes each node's kept
file node K of the run (0 the master, K car K + 1) with the player's own
code for a session's cabinets: `set_role`, moved from the player to
`romset::games::model3_link` so the player and the CLI share it. One
cabinet's kept file (`--kept`, a master's made in its test menu) gives
every node. The version C games' roles were not decoded then: their
cabinets were set in their test menus (`--keysN`); since "Version C's
roles" they are set as the others'.

**Nothing needed fixing**: the hub, the board model and the network
session took 3 to 8 nodes as they were (*run*, all at D = 1 in one
process, the race keys of `m3-link-net-test`, a picture at the end):

| Set | Nodes | What each machine shows |
|---|---|---|
| `scud` | 3, 4, 8 | status `0x2061`-`0x2063`, `0x2081`-`0x2084`, `0x2101`-`0x2108` (count and number); positions `04` to `01` of `04`, and `08` to `01` of `08` with eight cars of eight colours; each node's slots hold the others' cars by number going down (node 1's: 4, 3, 2; node 4's: 3, 2, 1) |
| `daytona2` | 4, 8 | positions of `/04` and of `/08`, the others' `2P`...`8P` markers ahead |
| `srally2` | 4 | `4th/4`, `2nd/4`, `3rd/4`, `1st/4`, the ranking of four |
| `harley` | 4 | `3rd / 4`, `2nd / 4`, `4th / 4`, `1st / 4`, the others' numbered markers |
| `spikeout` | 4 | SPIKE, WHITE, LINDA and TENSHIN in the same street (`BREAK THE GATE!!`), each HUD with the other three's health |
| `dirtdvls` | 3, 4 | status `0x7420`-`0x7422`, `0x7430`-`0x7433`; count (RAM `0x2257AC`) 3 or 4, numbers 0 to 3, a good record on each. With every slave on MACHINE ID 1 (a blank cabinet's) the progress bar marks two players `1P`; with MACHINE ID 2 to 4 (`t s7 t s8 tK s2 t s4 t` from 900, K = ID - 1) it marks `1P` to `4P` |
| `lemans24` | 3, 4 | status `0x0200`-`0x0202`, `0x0300`-`0x0303`; count (RAM `0x18D2AC`, nodes less one) 3, numbers 0 to 3; the race (each `Porsche No. 1`), node 4 with three `1P` markers on the others' cars: every node was cabinet 1, which is why (found and fixed: "Version C's roles") |

`scud` and `daytona2` stop at 8: the hub's most, and the status's node
fields' (1 to 8 in the `scud` library). `daytona2`'s CAR NUMBER goes to 16;
whether more than 8 race is *unconfirmed*.

**`lemans24`'s menu keys** (section 5's) no longer reach COMMUNICATION
MODE: its test menu opens later than the first services now (a test at 300,
the menu at about 480). `300:test*4`, then `s7 t s2 t2 s7 t s4 t` from 500,
makes it MASTER (*run*: `GAME ASSIGNMENTS` shows it, the board starts `as
master`).

**A player who leaves, three and four nodes** (`scud`, *run*, to frame
8,600): node 2 of 3, node 1 of 3 (the master) and node 3 of 4 leaving at
4500, mid-race. The survivors race on (positions still of `03` or `04`, the
leaver's car parked) to the time-up and the attract. The mirror copies the
lowest node still playing into the leaver's slot but for its car, so with
three or more a survivor holds a copy of its own record (or another
survivor's) where the leaver's was; no game minded it.

**Over the network** (`make m3-link-net-test`, NODES="3 4" by default): a
host and two or three joiners over loopback, each joiner its own process,
at D = 3, each with its own kept file (node 1's made node K by `--roles`),
each joiner started once the host's lobby has the one before it (a fixed
second between them let `N3` in before `N2` once with every set running
at once, 2026-12-29, and the nodes' kept files went to the wrong nodes).
Every process ends on `m3-link-run --nodes N`'s hash for its node
(*run*, 2026-12-29; the two-node cases' hashes as before):

| Set (to frame) | 3 nodes | 4 nodes |
|---|---|---|
| `scud` (5000) | `7b343b59e47d81e7` `ddc59af7eb5f0c9d` `c94f149b0d04aa7c` | `636110241bd97033` `13f8cbf077b084cc` `6b70afa9493d321a` `082a29255f625d97` |
| `daytona2` (4500) | `7fb947612473f2c7` `9fee57e6dc2990e3` `e5165811d7d34262` | `1913c0e2f3943f5d` `cca6a517c8ea8b24` `e1413fcddda22960` `a10b7805cc005af5` |
| `srally2` (4000) | `ccfada44c2a6fa77` `23a7f5ab54770884` `44caac5072e8e876` | `c804467d497b438f` `82085332e7ca3e67` `a728cbe184a47f3e` `d051e326f74cbf17` |
| `harley` (3800) | `713c015875b624e5` `df400737d7942738` `1438bf0366b6aebb` | `5b7435c9edd3b1a0` `dfa6543c81cf2577` `1fe074e14ddb81de` `de4a727de627fbc5` |
| `spikeout` (3000) | `5458bf9cedb72ac6` `15a83c3f1dfec57b` `9c936b225ce7ff7b` | `a555bcd6f8b7bae7` `47050e4791961850` `0f4ceade21af31e7` `529ace49f010002b` |

`lemans24` and `dirtdvls` had no link play entry then, so they did not go
over the network; since "Version C's roles" they do.

**`make m3-link-test`** has the one-process cases (*run*, 2026-12-29):

| Case | Hashes, node 1 to 4 |
|---|---|
| four `scud`s to 5000, saved at 4500 and loaded (the same both ways); each node's slots the others' cars; node 3 leaving at 4500, the other three racing on | `589fbf8f000b5c63` `9742e208e71afa89` `2e08d404702e8c55` `5fc7e6ae88851c1d` |
| four `lemans24`s to 2500 (node 1 MASTER, the others blank, SLAVE): count 3, numbers 0 to 3 | `96e03e9b9ae04a45` `678e40c0bd55c455` `8b44014b35f2b66d` `090dbd8b69a68c6c` |
| four `dirtdvls` to 3000 (MASTER, SLAVE with MACHINE ID 2 to 4): count 4, numbers 0 to 3, a good record | `85a00a9d5b6adb4b` `1060403c2001f83a` `2efe65b6a8952672` `04e4de7b73bbf932` |

### The clones (2026-12-29)

**With their own chips** (*run*): each clone's cabinets made from its own
kept file with its parent's role bytes (`--roles`: the bytes are where the
parent keeps them, and the game takes them), two machines in one process
and as two processes over loopback, the same hashes (`make
m3-link-net-test SETS="scuda scudplus scudplusa dayto2pe harleya
spikeofe"`, which runs four nodes too):

| Clone (to frame) | Two nodes, node 1 and 2 | Four over the network | Seen |
|---|---|---|---|
| `scuda` (5000) | `449fe52f2aeb879c` `9dfe1476529add77` | `282df821347544a7` `ba707da4e3a17bc2` `ee642061624959e8` `773c92ae9c9d59ae` | a race of two, `02`/`01` of `02` |
| `scudplus` (5000) | `714c3538e2ed9855` `8be2d2e2afe35ef7` | `a49a8e6122cf3354` `137c819c4cec594e` `0391ae93bfda2bac` `6c741f66210425df` | a race of two on its indoor course, `02`/`01` |
| `scudplusa` (5000) | `1baecf451a891e9f` `494559ab9da57469` | `c49d918ee056bd85` `31ccfe88b21cbc5d` `9f5cdfe1b18c9921` `a62b00e22e7cbd4e` | the same |
| `dayto2pe` (4500) | `1b50ead0fbb9c490` `688176037feb5dd5` | `25cffa647e929408` `ccbed4ea2dc4bbd8` `72126e7c9a923748` `3024353b872e4095` | `2`/`1` of `02` |
| `harleya` (3800) | `0973de88c07c9623` `fa1559c38e3f13ad` | `c4ddd15b5d083c2a` `58dec3e7e6dce9f1` `062a76047319e4f1` `b5e5db1611ec3ac0` | `1st / 2`, `2nd / 2` |
| `spikeofe` (3000) | `30c5aa61c26ceedf` `5e5808e2cd23c88f` | `a02b5d1de8eb511f` `7cfbae5d7fab1061` `b983d984abd79f52` `5a59107eedf326ac` | SPIKE and WHITE together (at 4,500) |

**Again, 2026-12-31** (*run*): `make m3-link-net-test SETS="scuda
scudplus scudplusa dayto2pe"` gives the same two- and four-node hashes
as the table (and for three nodes: `scuda` `b6c96030c5510447`
`c0a3f439c06a2595` `8fe96470d5fd1e71`, `scudplus` `d7e18ab4df29c699`
`aac0ed90189bf368` `569f3f95330175f1`, `scudplusa` `a368474ff603b712`
`2d82e4ab83d5cde5` `7c877ea40c159ec0`, `dayto2pe` `978062daf513a6a7`
`8d4f7fe700d84e62` `d4a3f1e64c462fd0`); `SETS="harleya spikeofe
dirtdvlsa dirtdvlsg dirtdvlsj" NODES=""` passes too, `harleya` and
`spikeofe` on the table's two-node hashes (the `dirtdvls` clones' pairs:
`a2dd788db6d599c6` `6976b9dd6e944ec3`, `b2019ba2ec77bc1b`
`2ecc6201704af194`, `6384ffd7a5846671` `beae31b96553d04c`, at 6000;
their HUD stays in the middle, as their parents'). In one process at D = 1, the
pairs of the four clones whose HUD goes to the edges race to the end:
the status `0x2041`/`0x2042` from the link's first frame to the last
and the same count of link frames on both, and at the frames watched
each node's slot holds the other's car where that car's own machine
has it, that frame (`scud`'s block: position x at `0x60` of its car,
speed `0x78`; `daytona2`'s: `0x6C`, `0x7C`), so the two are in step;
the `scud` sets to the time-up or the finish and `RESULT`, `dayto2pe`
to `RESULTS` (`2nd`, `1st`) and its podium. `make m3-link-test` now
races each of the four so (case 8; nodes 1 and 2 at frame 5000, 4500
for `dayto2pe`: `scuda` `94595b788048f987` `7937b7af553799a8`,
`scudplus` `f8703c2013cb4a1c` `349d3a72ee0ccf7a`, `scudplusa`
`68a938c734a38e64` `ac3797aa4c19f908`, `dayto2pe` `3431134cf1a750bb`
`cff243ca8006621f`; the same on two runs). A mixed `scudplus` and `scudplusa`
pair races as two `scudplusa`s do, to the same positions. With the HUD
at the edges at 21:9 (`m3-link-run --shots-wide 186 --gpu-hud edges`,
each node with its own set's `WIDE_HUDS` line): as on the single
parent (docs/hw/model3.md, "Wider pictures"; docs/games/scud.md and
docs/games/daytona2.md, "Wide views: the HUD").

The `dirtdvls` sets `dirtdvlsa`, `dirtdvlsg` and `dirtdvlsj` link two
machines set in the test menu as `dirtdvls`' (MASTER; SLAVE, MACHINE ID 2):
the race, each with the other's `1P` or `2P` marker (*run*, one process).

**Not linked:** `scudj` has no link setting (section 1, corrected), and is
taken out of the link play entries and roles; `srally2p` stops at `MALLOC
FAILED` and `srally2pa` shows nothing, linked or not (docs/games/srally2.md).

**With the parent** (`m3-link-run --setN SET`, a node of another set;
*run*, node 1 the first set's MASTER, node 2 the second's SLAVE): the link
comes up in every pair (the board's check is the same), and then the games
decide:

| Pair | Result |
|---|---|
| `harley` + `harleya` | a race of two, `1st / 2` and `2nd / 2` |
| `spikeout` + `spikeofe` | SPIKE and WHITE in the same street, each HUD with the other's health |
| `scudplus` + `scudplusa` | a race of two, `02`/`01` |
| `scud` + `scuda`, `scud` + `scudplus`, `scuda` + `scudplusa` | `DIFFERENT VERSION PROGRAM` (section 2.5's check), on one or both |
| `daytona2` + `dayto2pe` | both stay on their network page (`THIS IS MASTER CONTROLLER`, `THIS IS SLAVE MACHINE`) for ever: the games' own doing, not the link's (below) |

A network session takes only one set: its hosts agree on a hash of the
chips (`m3::linked::rom_hash`), so a parent and its clone cannot join each
other over the network, even the three pairs whose games race together.

**Why `daytona2` and `dayto2pe` stall** (2026-12-29, time-boxed; *run* and
*code*, `daytona2`'s program read in RAM as it runs). Not the link: in the
stalled pair (node 1 `daytona2` MASTER, node 2 `dayto2pe` SLAVE, `--set1
dayto2pe`) both boards report the ring (`0x2041`, `0x2042`), both programs
set blocks of `0x350` (the board's word `0x404`, the same in both), every
block reaches the other's slot whole and each block's checksum (`0x3C`, the
sum of the record's other words) holds. What the games do with them:

- Each node puts a word describing itself in its block at `0x4C`, built by
  `daytona2` `0x9A9D4`: the program's version in its top 4 bits (from
  `0x10_0188`), the country in the next 4, the role in its low 3, and
  setting bits between. `daytona2`'s is `0x3106_0001` (master) and
  `0x3106_0002` (slave, in a pair of two `daytona2`s); `dayto2pe`'s
  `0x4106_8802`: **version 4, `daytona2` version 3**.
- `daytona2`'s network page (`0x99E54`) first waits until it has every
  node's word in its table (RAM `0x73_4DC8` + `0x18` × node, a flag at
  `+0x16`), then compares each node's version with the master's and stops for
  ever (`Fatal: different version program`, a debug line, not on the screen)
  if any differ; then the country (`Fatal: different country machine`); then
  the car numbers (`Error: multiple car_number`, which the screen does show).
- In the stalled pair the master's table holds its own word and never the
  slave's (its flag stays 0), and the slave never takes the master's frame
  stamp (`0x38`: `0x08E0` and `0x08D7`, each its own count, where two
  `daytona2`s share one). So each refuses the other before the version
  check; *unconfirmed* where (the words go by a request queue,
  `0x9ACD8`, not read further). Even past that wait, the version check would
  stop the two. A pair of `dayto2pe`s races ("The clones"), so this is the
  two programs' own refusal, and the model is left as it is.

### Version C's roles (2026-12-29)

**Where the cabinets keep them** (*run*: the kept files the test menus
wrote, compared; *code*: `lemans24` read with Ghidra in RAM as it runs).
Both games keep the `lemans24` library's record in their EEPROM: "3MESAG",
the game's id at `0x08`, a CRC-16 of its words `0x0C`-`0x43` at `0x06`
from `0x5A81` (every image both games' menus wrote fits it, the four
`dirtdvls` cabinets' too; *unconfirmed* from the code, as for the cabinet
settings), no copy, nothing in the backup memory. The game reads the
record into RAM from `0x120E`, a byte at RAM `0x120E + k` being the kept
file's `k ^ 1` (its 16-bit words, low byte first):

| Setting | Kept file (EEPROM) | RAM | Values |
|---|---|---|---|
| COMMUNICATION MODE (both) | `0x18` | `0x1227` | 0 MASTER, 1 SLAVE, 2 SATELLITE, 3 NO LINK (the check `0xF8C68` reads it) |
| `lemans24`'s Cabinet Number | `0x32` | `0x1241` | 0-3 for `1`-`4`, 4 SATELITE (`0xC2AB8` takes 4 for a satellite) |
| `dirtdvls`' MACHINE ID | `0x2F` | `0x123C` | 0-3 for `1`-`4` |

The menus changed only those bytes and the CRC (`lemans24` also `0x0C`, 1
in a new cabinet's record and 2 once the test menu saved it, *unconfirmed*
what it is; it is left as it is).

**Why every other `lemans24` player was `1P`** (*code*, then *run*): the
game puts its Cabinet Number in its record every frame (`0x8D448`: RAM
`0x18_1B88`, the record's `0x860`), and draws the marker over each other
car (`0x10450`) from a table of models (`0x16_09F4`) indexed by that car's
record's `0x860`. A new cabinet is Cabinet Number `1`, and no menu page
walked showed the row (it is in the menu's tables after CABINET TYPE,
values `1`-`4` and SATELITE; *unconfirmed* what shows it), so every node
of the earlier runs sent 0 and every marker said `1P`. Ours, and fixed:
link play now sets each node's number (node K Cabinet Number K + 1), and
four nodes show `1P`, `2P`, `3P` (`4P` on the others' screens) over the
cars and `1`-`4` on the map. Nothing else in the race changed: the same
positions and clocks at frame 6000 as the menu-made run.

**`set_role`** (`romset::games::model3_link`, `Roles::Lemans`) writes
COMMUNICATION MODE (0 for node 0, else 1) and the number through the
cabinet settings' one writer (`opsettings::LEMANS_LIBRARY`, the record
without a game's id), as the `scud` library's and `srally2`'s are written.
Confirmed by runs: four `dirtdvls` cabinets made by `--roles` from the
menu's master have **EEPROMs byte for byte the four the menu made** (MASTER;
SLAVE with MACHINE ID 2 to 4), and three of the four state hashes at frame
3,000 are the menu runs' (`85a00a9d5b6adb4b`, `2efe65b6a8952672`,
`04e4de7b73bbf932`); the fourth differs by six bytes of the backup memory,
counters that the menu run wrote, not the settings. `lemans24` by roles
races as by the menu (above).

**The entries.** `lemans24` (blocks of `0xCC0`) and `dirtdvls`,
`dirtdvlsa`, `dirtdvlsg`, `dirtdvlsj` (`0xE00`): `tx` = `rx` = `0x100`,
4 nodes. Their order of the received blocks is version C's (layout 0),
told from the entry by `model3::netboard::layout_of` (the own block at
the first received one's place: version C's), which `NetBoard::hub_slots`,
`m3-link-run`'s hub and the player's (`m3::linked::fit_hub`) all use, so
the hub is right before the board has a program to say so. A leaver keeps
its whole last block (its car parked where it left: `ghost_keep` the
block; `dirtdvls` drops a record whose frame count at `0x20` has not
moved, *code*): two nodes, node 2 leaving at 5,600 mid-race, node 1 races
on to frame 8,000 with the other car parked (*run*, both games).

**In the player** (*run*, `make hidden-play`): `--game lemans24 --players
4 --frames 6000` with the race keys: the cabinets made from a new one
(`link play lemans24 cabinet 1 of 4: master`, 2-4 slaves), link ready at
frame 208, the race with the others' cars; `dirtdvls --host` and `--join`
over loopback, the race of two (`1P` over the master's buggy on the
joiner's screen), 99 state checks passed on both.

**Tests.** `make m3-link-test` makes 2, 3 and 4 cabinets of each from the
menu's master by `--roles` and checks each node's count, number and own
cabinet number (lemans24 RAM `0x1241`, dirtdvls `0x123C`); `make
m3-link-net-test` runs both (default sets now) as the others: two
processes, then 3 and 4, each on `m3-link-run`'s hash (*run*, 2026-12-29;
the other sets' hashes unchanged):

| Case | Hashes, node 1 to N |
|---|---|
| `m3-link-test`, `lemans24` by roles to 2500: 2, 3, 4 nodes | `410c0e7179560760` `e4325f65cfb5bec7`; `55bdcc167e7cfaf9` `4da66551b6d04050` `dc8825a7f10998cc`; `3cfa938b783f253f` `966e00559e9eedcc` `7b3d15a5c20e8c86` `b101a516a86868d3` |
| `m3-link-test`, `dirtdvls` by roles to 3000: 2, 3, 4 nodes | `3b4455b6eb5d78e0` `b041647376368e6f`; `9749a0d99c084202` `d60b2e597bef6d5e` `8ffa3b5fa438f20f`; `85a00a9d5b6adb4b` `0ce9b55ede58be2c` `2efe65b6a8952672` `04e4de7b73bbf932` |
| `m3-link-net-test lemans24` (6000): 2, 3, 4 | `c75b0b432cc92501` `6be1afe6a559f821`; `b38546dc118a4d93` `0a0e0a9e1e2b14e4` `190e09b6415af853`; `a385079cc2702253` `b05679b8590a8352` `c3f9d48bc2f1186f` `dff112c1c347ce3d` |
| `m3-link-net-test dirtdvls` (6000): 2, 3, 4 | `838453b2cf91c013` `a4eeaac6823e8602`; `0a6b07cb7c483bd4` `3570dc0598d3a534` `5c5436eb93dbf4c6`; `d74554114ef0b88d` `5835359cfb34c68d` `738d3ad917f94489` `408bd123c4f26f67` |
| `m3-link-net-test dirtdvlsa` (6000): 2, 4 | `a2dd788db6d599c6` `6976b9dd6e944ec3`; `7f00934dde9fafe2` `77f361aa1656bc98` `1e974075fb7edc24` `5a72d5b3b5c96d78` |
| `m3-link-net-test dirtdvlsg` (6000): 2, 4 | `b2019ba2ec77bc1b` `2ecc6201704af194`; `11f4182db6309fb2` `f79335677797cc3d` `45dd4383886caca1` `6341c929c3fe80ef` |
| `m3-link-net-test dirtdvlsj` (6000): 2, 4 | `6384ffd7a5846671` `beae31b96553d04c`; `6da5ec2bf346fe4f` `78853c1fd379672a` `6e5a9a7a0a84c1ff` `46c0fee17da27e72` |

`von2` keeps no entry: its match was never seen (`docs/games/von2.md`).

## 6. What depends on the Model 2 link play rework

The rework landed on main as `0.21.0` (network link play rebuilt)
and is merged into this branch. Step 3 cut the `LinkPort` trait on top of
it, as small a change to main's `link.rs` as could be (the hub generic in
place, its callers untouched), so later merges of main stay simple.

- **Steps 1 and 2** are Model 3 only and do not depend on it.
- **Step 3 and on** need the hub (`LinkHub`, `NodeRec`), the LAN driver
  (`linknet::NetLink::boundary`) and the player's `LinkSet`/`NetPlay`.
  Those are exactly what a rework is likely to move. The `LinkPort` and
  board traits should be cut **on top of the rework**, not before it,
  and ideally as part of it. Otherwise there are two versions to merge.
- **`romset::LinkPlay`** (the per-game table) gains Model 3 entries. If
  the rework changes its fields, the Model 3 entries follow.
- **The board-neutral rework on main** (2026-12-21): `link-board-neutral`
  landed on main as reviewed (network protocol 8, `0.21.x` peers
  refused). The review changed no shape this branch builds on: the
  `link::Board` and `LinkPort` traits, `LinkSet`, `NetPlay` and `NetPacer`
  are as this branch had them, and the fixes were `Net::recv` reading into
  a buffer it keeps (16 KB, no longer cleared each call) and docs. So
  `m3::linked`'s `impl Board for model3::Machine` needed no change. Step
  6's board-neutral additions are still this branch's only:
  `LinkPlay::master_leaves`, `linknet::parts_hash`, `netplay::config_for`,
  `netpage::NetGame`, and the `settings_hash` of a board without a
  settings image.

## 7. Not answered

- ~~Which of the status word's node fields is the count~~: bits 5-9 the
  count, bits 0-4 the node (section 2.2).
- ~~Whether a node's own record comes back in its slot~~: it does, and
  `scud` needs it (section 2.6).
- ~~The `lemans24` library's shared memory layout and record size per
  game, and what its status's low byte means~~: section 2.7.
- ~~Where `srally2` waits as a master alone~~: for the other cars; two
  machines pass (step 3).
- ~~Why `von2` as MASTER never starts the board now (step 3)~~: it does,
  after a start-up of some 5,500 frames (step 7).
- Version C's SATELLITE node (`dirtdvls`, `von2`), not run; and
  `lamachin`'s, `magtruck`'s and `lostwsga`'s programs, not compared.
- ~~What interrupt source `0x08` is (`von2` counts it while it loads; the
  model never raises it: step 7)~~: the 3D hardware's geometry done, now
  raised a while after each trigger (`docs/hw/model3.md`, "Interrupts";
  its time *unconfirmed*). `von2`'s start-up is its own length again. A
  coin still leaves `von2` on its logo screen: not this
  (`docs/games/von2.md`).
- The network chip at board `0xC_0011`-`0xC_005F`, and so the cable's
  timing. Not needed for the model above.
- `swtrilgy`'s check (no access seen) and `skichamp`'s writes past a
  failed check.
- Whether any game enables the board's host interrupt (source `0x10`).
- What a master leaving does to `daytona2`'s survivors beyond a stalled
  race (steps 4 and 5). ~~The ghost with three or more nodes~~: `scud`'s
  survivors race on and reach the attract ("Three to eight cabinets").
- ~~Why every other `lemans24` player is marked `1P`~~: every cabinet was
  Cabinet Number 1; the marker is the sender's cabinet number ("Version C's
  roles").
- Why `daytona2` and `dayto2pe` refuse each other's words before their
  version check ("The clones": the versions differ, 3 and 4, so they would
  stop there anyway).
- ~~Where each game keeps LINK ID and CAR NUMBER in its EEPROM, so a session
  could set the roles without the menu keys~~: step 6's table (the `scud`
  library's sets, `srally2`, `lemans24` and the `dirtdvls` sets).
- The LIVE, RELAY and SATELLITE nodes: they watch and do not race,
  *unconfirmed*.
