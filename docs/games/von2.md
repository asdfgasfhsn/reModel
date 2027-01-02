# `von2`

## What's known about `von2`

Cyber Troopers Virtual-On Oratorio Tangram, on the later Model 3
board: `von2`, and the clones `von2a`, `von2o` and `von254g` (each run
with `von2` named after it for the chips it lacks). Experimental: the launcher lists it only with System settings' "Show
experimental games" on. It runs on
the board model (`docs/hw/model3.md`). Everything here is from the
game's code and from runs on the model.

- *Confirmed (by running them):* all four boot as they are: a start-up
  that counts `INITIALIZING` up to 100%, then the warning (at frame
  about 2,780 since 2026-12-21, when the board model came to raise
  interrupt source `0x08`; before, the count ran to about 200% and the
  warning came at about 5,300; `von254g`, which calls itself `M.S.B.
  SYSTEM VER 5.4g`, about 5,800 then, not run since), the SEGA logo and
  an attract mode with the robots in 3D.

```
make m3-boot SET=von2 M3_STEPS=19444460000 M3_ARGS="--frames out/scratch/von2 --frames-from 5000 --frames-every 150 --frames-most 14"
make m3-boot SET=von254g PARENTS=von2 M3_STEPS=19444460000
```

- *Confirmed (by its INPUT TEST, service pressed twice):* the left
  lever is the first player's byte (`c`): SHOT TRIGGER (bit 0), TURBO
  (1), DOWN (4), UP (5), RIGHT (6), LEFT (7); bits 2 and 3 light
  nothing. The right lever is the second byte (`d`) the same way.
  These are its controls, the right lever's named `rshot`, `rturbo`,
  `rdown` and so on (`crates/model3/src/controls.rs`).
- In the window (`remodel-play-m3`; `docs/hw/model3.md`, "Keys, mouse
  and gamepad"): as Model 2's `von`, the left lever on W A S
  D with Q its shot and E its turbo, the right on the arrows with `.`
  its shot and `/` its turbo; on a pad the left stick (or the d-pad) and
  the right stick, LB or X and RB or B the shots, LT or A and RT or Y
  the turbos.
  *Not yet checked:* nobody has played them by hand.

- *From its code (2026-12-20; the menus not walked):* its link settings are COMMUNICATION MODE (MASTER, SLAVE, SATELLITE, NO LINK) and SEAT A to D (two GOOD, two EVIL): four linked seats. The `lemans24` library's board check (`0xDEB0_0BED`) runs at start (*run*). The network board is not modelled: docs/model3-link.md.
- *Confirmed (by running it, 2026-12-20):* GAME ASSIGNMENTS is eight services down from EXIT (open the menu after its `INITIALIZING` count); COMMUNICATION MODE cycles NO LINK (the default), MASTER, SLAVE, SATELLITE; SEAT LETTER & ATTRIB. SEAT A GOOD, B EVIL, C GOOD, D EVIL; BILLBOARD CONFIG NO CONNECTION. As MASTER with the network board modelled (`m3-boot --net-board`) and no other seat it counts `INITIALIZING` to 100% and goes on to its attract. It sends the `scud` library's commands, not the `lemans24` library's (`docs/model3-link.md`, section 5).
- *Run again, 2026-12-20 (step 3):* set to MASTER (or SLAVE, SEAT B) and kept, its `INITIALIZING` count runs past 100% and it never lets the network board run or sends it a command, alone or two machines joined by the link hub; the pass above was not reproduced, *unconfirmed* why. Its uploaded board program is version C by its handlers (`docs/model3-link.md`, "Step 3: results").
- *Found, 2026-12-21 (code, and run):* that wait is its start-up, not the link. The `INITIALIZING` count goes up once for each frame its 3D data loader waits (`0x19E8`, 100% at 2,446 frames); each item waits for a counter moved by the handler of interrupt source `0x08` (RAM `0x462E50`) for at most 2 frames, and the model never raises that source, so every item takes 2 frames and the count ends near 200%, as above with no board. Only then does it run its network check (`0x38B8`), which lets the board run: at frame 5,528 on two linked machines. Step 3's runs were shorter. What source `0x08` is, is *unconfirmed*.
- *Found, 2026-12-21 (code; and run):* source `0x08` is the 3D hardware's
  geometry done (`docs/hw/model3.md`, "Interrupts": `vf3a`'s debug page
  calls the time from it `GP`). The loader's item (`0x181BFC`) writes the
  trigger (`0x17EE40`) and then waits for it. The model now raises it an
  eighth of a frame after each trigger (the time *unconfirmed*): each
  item takes a frame, the count reaches 100% (not 200%) and the warning
  comes at frame about 2,780 instead of 5,300 (`m3-boot von2`, pictures
  every 20 triggers). The pictures of the start-up, the warning, the logo
  and the attract are as before, only sooner.
- *Confirmed (code, and run 2026-12-21):* it uses the `lemans24` library, not the `scud` library: the same start, check and send and receive as `lemans24` (`0x18D1F0`, `0x18CE30`, `0x18D1B8`, `0x18D178`), no command written; the earlier "scud library's commands" is corrected (`docs/model3-link.md`, section 5). Its board program is version C, building the status as `lemans24`'s does: two linked seats read `STATUS 100`, `THIS IS THE #1 SITE OF 2` and `101`, `#2 SITE OF 2`, with blocks of `0xCA0` (its PACKET SIZE) and its record's check word good on both (`docs/model3-link.md`, section 2.7 and "Step 7"). A match could not be tried: a coin leaves it on its logo screen, linked or alone (below). As MASTER alone it now waits at its check (a ring of one is status 0, *code*).
- The menu keys: MASTER is `2600: t s8 t s3 t s17 t s4 t`; SLAVE, SEAT B `2600: t s8 t s3 t2 s t s16 t s4 t` (step 3's `s18` for the master lands on BILLBOARD CONFIG, *run*).

## Bezel signals

- *Confirmed (by running the play-through, 2026-12-29):* the lamps port
  read 0 at every sample (every 50 frames to 12,000), attract included: no
  lamps to show. No signal table yet (no RAM words looked for).

## What still stops it

- Its 2D pictures are rubbish: the `FAVORITE VIRTUAROID` portraits
  are noise and the screens behind the logo a field of dots. The game
  unpacks them through the block device at `0xFE18_0000` (number
  `0x4D33`, 12 calls in the first 9,000 frames, blocks of 258 to 20,619
  words, reading more words back than it sends). What comes back is
  unpacked and deciphered data, and the stand-in (`docs/hw/model3.md`,
  "The block device") has nothing to give it: the words sent look
  random, so neither a copy nor a known answer will do. Looked into on 2026-12-15 and not
  worked out: what the device does cannot be had from the games alone
  (`docs/hw/model3.md`, "What the device does: looked for and not
  found"). Looked into again on 2026-12-29 (the same page, "Looked for
  again"): the device's key is the game's own, not the number's, so
  no other game's known words help; about 55 of `von2`'s pieces are
  stored (two header words, then the answer's words as they are), but
  none of them is kept unpacked anywhere to give its answer.
- *Confirmed (by running it):* a coin and start at frame 6,300 (after
  the long start-up) left it on the logo screen for 2,900 frames with
  nothing changing but its dots: whether that is the missing 2D data
  or something else is not known.
- *Run again, 2026-12-21, with source `0x08` raised:* a coin at frame
  3,500 and start at 3,600, 3,800 and 4,000 (the attract shown) leave it
  on the logo screen to frame 7,000 as before, the game running (it
  waits on its decrementer's count each frame, `0x1891C0`): so that
  stop is not source `0x08`. The missing 2D data stays the likeliest
  cause, *unconfirmed*.
- The robots are all orange and black: whether that is their colours
  is *unconfirmed*.
