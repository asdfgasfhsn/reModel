# `lostwsga`

## What's known about `lostwsga`

The Lost World, on the first Model 3 board. It plays in the Model 3 player (a ready title: `docs/status.md`); `remodel
m3-boot` runs it on the board model (`docs/hw/model3.md`) from the
command line. Its gun plays
from Model 2's gun keys and pad buttons. Everything here is from the
game's code and from runs on the model.

- *Confirmed (by running it):* from a blank EEPROM it shows its
  warning, the copyright line, the logo, a dinosaur under a storm sky,
  the title on a rock face, the BEST CREW and BEST TEAM WORK tables,
  and an attract mode (a car on a road through a forest, its two
  riders, a compound of sheds with raptors in it), under `INSERT 1
  COIN` and `CREDITS 0`: 5,134 triggers in 6,000 frames.

```
make m3-boot SET=lostwsga M3_STEPS=10000000000 M3_ARGS="--frames out/scratch/lostwsga --frames-from 300 --frames-every 240 --frames-most 24"
```

- What it needed of the board model that `vf3a` and `scud` did not is
  in `docs/hw/model3.md`, "What `lostwsga` asks of the first board":
  byte registers read as words, the EEPROM busy after a write, a
  script started by its pointer, device 13's numbers and its place,
  the serial port's ready bit, pictures of 8-bit points, and pictures
  named in the model ROM in three words.

- *Confirmed (by running it):* it plays from a coin. With nine coins,
  a start, and blind fire (a shot every 5 frames round the middle, a
  reload every fifth, start again every 150 frames to continue) it goes
  through all of stage 1 (`THE LAW OF THE JUNGLE`: two chapters, their
  result screens and the `T.REX Female` with her life bar) and well
  into stage 2 (`THE KING OF THE LAKESIDE`) in 36,000 frames, with
  nothing stopped. With one coin and no shots the three lives are gone
  by frame 3,100: CONTINUE, TOTAL SCORE, GAME OVER, the attract mode.
  The least of it:

```
make m3-boot SET=lostwsga M3_STEPS=6666672000 M3_ARGS="--dials 76,6e,7b,6c --keys 1500:coin1*5,1560:start1*5 --frames out/scratch/lostwsga --frames-from 1600 --frames-every 150 --frames-most 16"
```

- `lostwsgo` (run as `m3-boot lostwsgo lostwsga`) reaches the same
  first chapter and CONTINUE in 6,000 frames. At its start it shows
  `SENSOR GUN !!` where `lostwsga` has its copyright line (what that
  says of the gun board is unknown) and goes on.

## Controls

Seen in the test menu's INPUT TEST and GUN SETTING screens (`test`
opens the menu and chooses, `service` moves down) and in play:

| Control | What it is | Seen |
|---|---|---|
| Coin 1, start 1, start 2 | The cabinet's switches | Coins 14 frames apart are not all counted; 40 apart are. Start 1 also continues |
| `c0`, `d0` | Player 1's and 2's trigger | `TRIGGER on` in INPUT TEST; shots and score in play |
| `c1` held with `c0` | Player 1's reload (the gun aimed off the screen) | Of 21 inputs tried only this one fills the five bullets again |
| Dials 0 and 1 | Player 1's aim, across and down | GUN MARK CHECK shows them as `sightXPos`, `sightYPos` and moves its blue mark |
| Dials 2 and 3 | Player 2's aim | The same screen's red mark |

In the player (`model3_controls.rs`, since 2026-12-30 a Model 2 gun
game's defaults, as `vcop`'s): the mouse aims player 1's gun, its left
button the trigger and its right the reload (a shot off the screen);
Space and R are the trigger and the reload on the keyboard; on a pad the
sticks move the gun of the pad's own player (the second pad player 2's) or
point it (Stick aim, since 2027-01-01),
RT or A the trigger, LT or B the reload. *Confirmed (by running it,
2026-12-30):* a two-player run by script (both starts, player 2's
trigger and reload, `d0` and `d0+d1`) plays both guns. *Not yet checked
by hand:* the mouse, the pads, player 2 on a second pad.

With the game's own settings the middle of the picture is dials
`76,6e` (player 2: `7b,6c`), and a point of the 496 by 384 picture is
dial 0 = 118 + (x - 248) / 2.455, dial 1 = 110 + (y - 192) / 1.795.

- *Confirmed (by the picture):* the raptors' shadows in the compound
  are soft round shadows. A shadow is one polygon (model `0x8675E8`,
  white, not lit) whose word 6 is `0x0481_8663`: texture code 4, and
  the number 3 in its low bits, which says the third of the point's
  four pictures is how solid each point is (`docs/hw/model3.md`, "Bits
  0 to 2 of word 6"): nothing in bits 12-15, so black, and a soft
  round blob of 0 to 12 in bits 8-11. Before the number was read they
  were black rectangles.

- A script that plays it, for `--keys` (with `--dials 76,6e,7b,6c`):
  nine coins 40 frames apart from frame 1500, `1900:start1*5`, then
  from frame 1960 a shot every 5 frames, `F:c0*2`, every fifth of
  them a reload, `F:c0+c1*2` (the aim stays in the middle: `c1` is
  what reloads, not where the gun points), and `start1*2` every 150
  frames to continue. The score goes up and RELOAD is not shown; it is
  through stage 1 by frame 23,650 and in stage 2's field of
  brachiosaurs by 24,500. A frame that `--frames` names N is the scene
  of a run of N frames' steps, or one either side.
  - The nine coins are spent by frame 27,760 (`CREDITS 0`) and one
    life is left at 29,000. A coin in play counts: with one
    more every 400 frames from frame 27,003 (`F:coin1*5`) the same
    script goes on through the rest of stage 2's first chapter
    (raptors on a hill of earth, wind turbines, a camp under a cliff;
    its result screen at frame 37,000) and on to the lake, where a
    `DEINOSUCHUS` with a life bar is by 38,600; it is still in play
    at 41,000, with `CREDITS 9`, the most it shows. Up to frame
    28,403 at least the frames are the same either way, but for the
    line of credits.

- *Confirmed (by the data):* the rings are two different things.
  - The orange one (frames 7,108 to 7,160 of that run) is a drum
    blowing up: a model a frame from the model ROM (`0x807248`,
    `0x811DB4`, `0x820244`, `0x82911E`, `0x831FF8`: 158 polygons each),
    rings and tongues of fire that grow and thin to streaks. Word 6 is
    `0x8465_8460` on all of them: not lit, the see-through bit counts,
    and 25 of 32 solid. The ring's picture (128 by 32 at 128, 224 of
    sheet 0) is a band of flame, red at its edges and orange in the
    middle, with ragged see-through edges, laid once across the ring's
    two rows of polygons. So a band of fire three quarters solid is
    what the words say, and what is drawn. No node word differs from
    its neighbours', and the level does not change from frame to
    frame. *Unconfirmed:* how the board mixes it (`docs/hw/model3.md`,
    "How solid").
  - The cyan one (frame 24,748) is the spray a brachiosaur's foot
    throws up: walls of polygons (`0xA00F97`, `0x9F2B1A` and three
    more; word 6 `0x8481_8460`, wholly solid, the see-through bit
    counting) with pictures of a few pale dots on see-through points
    (64 by 64 at 768, 768 and 768, 704 of sheet 1, 3,617 of 4,096
    see-through; 64 by 32 at 768, 640). The smaller sizes the game
    sends lose the see-through bit, and by them the walls were solid
    ribbons. The model now takes the bit from the full size
    (`docs/hw/model3.md`, "The see-through bit in the smaller sizes"):
    thin lines of spray, and a pale band where the third picture is
    mostly dots. That the board does so is unconfirmed.
  - The grass there (`0xA0B030`, 221 polygons) is half solid (word 6
    `0x0440_8460`, 16 of 32) over brown ground (`0xA1B87E` and its
    like), which is drawn: grass with the earth showing through.

- *Confirmed (by the data):* four things in stage 2 that looked wrong
  in single frames are what the game sends, and the model's rules
  stand (frames of the script above).
  - The bar of white and blue blocks across a cut-scene at frame
    27,873 is the word `FAILED` seen edge on. Model `0x8A852E` is six
    solid letters, 11.7 across, 2.5 high and 1 deep: 90 polygons of
    blue fronts (`0x1C1CFF`, not lit), 202 of orange edges round them
    (`0xFFA900`, not lit) and 98 of blue sides, lit, with the most
    shine (word 0 `0xFC..`, word 6 `0x0080_8040`). It is in view 0,
    the front layer, under a node of its own placed by one matrix (28
    ahead of the eye at that frame), and the matrix changes from
    frame to frame: the word tumbles in, filling the picture at frame
    27,838, upside down at 27,858, edge on at 27,873, and stands
    upright and still over the car from 27,898 to 28,000 (a
    brachiosaur has thrown the car over). The white blocks are the
    sides' highlight, which is the model's own (`docs/hw/model3.md`,
    "A shine"). The red cross in the middle of those frames is in the
    same view (`0x8A7B0C`, 17 polygons, 1 ahead): where the gun
    points while a cut-scene runs, at a guess.
  - The flat teal triangles where a shot hits (frames 24,960, 25,225,
    26,019, 28,403) are part of the hit itself. A hit is a model a
    frame from the model ROM (`0x865C4F`, `0x8663CB`, `0x866F05`
    among them, 50 polygons each): two polygons of a blue glow with a
    picture (word 6 `0x0481_87E1`) and 48 three-cornered splinters
    flying out from it, with no picture, colour `0x4DFFFF`, lit, both
    sides drawn, and less solid as the hit ages (word 6
    `0x0058_8040`, `0x0046_8040`, `0x003E_8040`: 22, 17 and 15 of
    32). So pale blue splinters two thirds to a half solid are what
    the words say, and teal is that over a dark hide or a dark sky.
    The one that fills the corner at 26,019 is a splinter 17 from the
    eye, of a hit whose glow is 5 away. *Unconfirmed:* how the board
    mixes them (`docs/hw/model3.md`, "How solid").
  - The small black squares in the air at frame 28,403 are earth
    thrown up. Model `0x8752F4` is rings of upright walls (46
    polygons, the see-through bit counting, word 6 `0x8480_8460` and
    `0x8458_8460`) with three pictures of specks of dark brown, each
    speck two points square, on see-through points: 128 by 32 at
    128, 192 of sheet 0 (3,670 of 4,096 see-through, the specks
    `0x311000` to `0x080000`: all but black) and at 256, 640, and 64
    by 32 at 960, 96 (specks over a heap of earth). At 63 away a
    speck is a square of two or three of the screen's points.
  - The dark green stripe on the grass at frame 26,814 (27,078 looks
    the same and was not gone into) is a brachiosaur's shadow, and
    the shadow is the brachiosaur. The models of its body
    (`0xA4CC66`, `0xA4D3E2`, `0xA4A8F1` and more) are in the scene
    twice, the second time by a matrix that leaves them a thousandth
    as thick, straight down (the first copy's matrix with its upright
    squashed: determinant 0.001), and puts them on the grass: every
    corner of the flat copies is within 0.05 of the grass's height,
    where the earth is 3 below it and the eye 5 above. With them, as
    flat, go two runs of models that taper and are seen no other way
    (its tail and its neck, by their shapes), and the stripe is one
    of those runs (six models of 18 polygons, `0xA4A783` to
    `0xA4A075`) from under the body towards the eye. Nothing else
    tells a flat copy from the other: the same models, the same
    pictures of hide, white, wholly solid (`0x0480_8460`), nodes
    with the same flags (`0x02`). They are dark in the model
    because a flat copy's normals lie along the ground and the light
    is overhead, which leaves the model's own share of colour for
    what the light misses (a half); and green because the grass, half
    solid, is over most of them, as it is over the brachiosaurs' feet
    and the earth. *Unconfirmed:* how dark the board makes them, and
    which of grass and shadow it puts over the other where they are
    at one height.

- *Confirmed (by the data):* the blue shapes behind the `T.REX
  Female` in the rain (frames 20,400 to 23,000 of that run) were the
  sky, not anything of the 3D scene. No polygon is at those points:
  they are the gaps between the far trunks and a gap in the leaves
  over the middle of the clearing, and what shows through is the 2D
  device's layers 2 and 3 behind the 3D picture, the same picture of
  storm clouds that is behind every scene of the stage. For this
  scene the game hazes its view to a dark grey blue (word 34
  `0x40_4048`, from 92 away and whole from 236 at frame 20,400) and
  writes the same colour less `0x80` to those layers' fade
  (`0xF118_0044`: `0x00C8_C0C0`, that is -64, -64, -56), where in play
  it has `0x80_8080` and 0 and at CONTINUE `0xFF_FFFF` and
  `0x7F_7F7F`. Taken off the clouds' colours as levels, as the model
  had it, -64 left no red in 85 points in 100 of the sky and no green
  in 61: flat blue shapes. The model now takes a fade below 0 as the
  share of the colour that is left (`docs/hw/model3.md`, "What a
  fade's byte does between black and white"), and the gaps show dim
  storm clouds, about as dark as the haze. That the board dims a
  colour so is unconfirmed.

## Play-through

`make m3-playthrough SET=lostwsga` (`tools/m3-playthrough.sh`),
2026-12-15: one coin and a start, the guns at the middle of the picture
(`--dials 76,6e,7b,6c`), a shot every 5 frames and every fifth a reload
from frame 1,700 to 5,000, then nothing; 9,000 frames with `--ppc-jit`,
a picture every 60 triggers. *Confirmed (by running it; every picture
looked at):*

| Frames | What is on the screen |
|---|---|
| 0-1,446 | Black, the warning, the copyright line, the logo, the attract mode's start |
| 1,744 | `STAGE1`, `THE LAW OF THE JUNGLE` |
| 2,043-4,743 | The car through the forest, the compound and its raptors, shot at: the score to 5,410, `HIT!`, a `SNIPE SHOT!`, the lives going |
| 5,043-5,943 | `CONTINUE!` counting down over the map |
| 6,243 | `TOTAL SCORE` |
| 6,542-7,442 | `NAME ENTRY` counting down |
| 7,742-8,041 | The logo, `BEST CREW` (`STAGE 1`) with the run's 5,410 in 6th place |
| 8,341-8,940 | `GAME OVER`, the SEGA logo, the attract mode again |

So a game runs from a coin to its end and back to the attract mode.

- Pictures: right but for the shot's bullet, which is drawn solid
  (below, "Unconfirmed"): where a shot hits close by, its back is a
  blue octagon over most of the picture (frame 3,543).
- Sound: the run's commands through `m3-sound`: 150 s, silent only in
  the start-up, then -33 to -43 dBFS a 15 s stretch, the loudest point
  5,731, nothing clipped, no jumps. *Not listened to.*
- Speed: 1.00 of the board's speed, 2.3 ms of the board model a frame,
  no frame over a frame's time (2026-12-14, `docs/hw/model3.md`, "How
  fast each set plays").
- So by script it is at the ready titles' bar but for the bullet.
- **`lostwsgo`**, *confirmed (by running it, 2026-12-30; every fourth
  picture looked at):* `make m3-playthrough SET=lostwsgo` (its title's
  script) goes from `SENSOR GUN !!` and the logo through stage 1's
  compound, shot at to 6,530, to `CONTINUE?`, `TOTAL SCORE`, `NAME
  ENTRY`, `BEST CREW` and `GAME OVER` in its 9,000 frames, the bullet's
  octagon at a hit as in `lostwsga`. Sound -34 to -44 dBFS a 15 s
  stretch, peak 4,493.

## Bezel signals

The table is `crates/romset/src/games/signals/model3/lostwsga.txt`, in the
format of the Model 2 games' signal tables (`docs/bezels-reference.md`),
read through the Model 3 board's signal port (`model3::signals`,
`games::m3_signals_text`). Its addresses are as the PowerPC sees them and
its words are **big-endian**; a lamp's `REG` is `0x14`, the lamps port.
Found 2026-12-28 with `make m3-ram-search`, `m3-ram-show` and pictures
(`--shots`), frames counted from power-on.
The runs: the play-through keys (one
coin and start, player 1 shooting with a reload every fifth shot) and a
two-player run (two coins, both starts, player 2 shooting the same way),
the guns at the picture's middle.

- *Confirmed (by running it):* each player's **gate** is their **lives**,
  `0x1a3720:l` and `0x1a377c:l` at 1 or more: 3 from the start, 0 once the
  last is lost, 0 at all 200 samples of a 20,000-frame no-input run. The
  lives match the medical kits at the bottom of the picture (player 1: 3
  to frame 3,800, 2 from 3,900, 1 from 4,600, 0 from 4,900 of the
  play-through; player 2 in the two-player run: three kits at 4,500, two at
  5,000, one at 5,500). The last life's loss shuts the gate in the same
  frame, so that one fires no event. 3 is the cabinet's setting as found
  (*unconfirmed*: another LIFE setting would start elsewhere).
- *Confirmed:* the **ammo** `0x1a3680:l` (player 1) and `0x1a3684:l`
  (player 2), 5 loaded, one less a shot, 5 again at a reload: against the
  bullets at the left, frame by frame over 2,996 to 3,029 (the HUD a frame
  behind). `event.shot` from them; it reads 5 in attract, which the gate
  hides.
- *Confirmed (OUTPUT TEST, eight services from EXIT, test; service moves
  between PLAYER 1, PLAYER 2, ROOM LIGHT and MARS LIGHT):* PLAYER 1
  `0x04` and PLAYER 2 `0x08` (blinked), the start lamps, lit in play
  while there is a credit to start with. ROOM LIGHT `0x10` and MARS LIGHT
  `0x20` have no name in the format and are left out: MARS LIGHT is lit
  through play, ROOM LIGHT after it. Bit 7 is lit in attract and not
  named by the test.
- *Not found:* no recoil or motor output on the lamps port.
- *Confirmed (2026-12-29, by running it):* **`lostwsgo`** has its own
  table, `signals/model3/lostwsgo.txt`: its words moved. With
  `PARENTS=lostwsga`, the same play keys and guns, its lives are
  `0x19e8e4:l` and `0x19e940:l` (player 2), its ammo `0x19e840:l` and
  `0x19e844:l` (0xA4 before the lives, not 0xA0). Player 1's lives match
  the kits (three at 3,000, two at 4,000, one at 5,000; 0 from 5,500, as
  this program plays longer), the ammo the bullets (five, four, three at
  2,997, 3,003, 3,021), player 2's in a two-player run (two coins, start 2
  pressed again at 2,000 to 2,400 for its PUSH 2P START): three kits on each
  side at 4,500, then 2, 1, 0 by 6,000. The gates are 0 at all 200 samples
  of a no-input run. Its OUTPUT TEST is `lostwsga`'s (PLAYER 1 `0x04`,
  PLAYER 2 `0x08` blinked, ROOM LIGHT `0x10`, MARS LIGHT `0x20`); bit 7 was
  not seen lit in its attract.

## Unconfirmed

- In play, from pictures:
  - A flat blue ball is at each shot, sometimes inside a soft blue glow
    that looks right. Looked into twice, not solved. What the data
    says: the ball is model `0x83CB37`, a bullet by its shape (a point
    2.05 ahead of its middle, a ring 0.43 out at 1 ahead, widening to
    0.61 out at 1 behind, and four polygons closing the back, 20 in
    all), not lit,
    with a 32 by 32 picture (1472, 320 of sheet 0) whose blue is 31
    everywhere, green rising from 0 at the edge and red in the middle:
    a blue glow on blue, not on black, with no see-through bit in any
    point. The picture's middle is on the bullet's point and its whole
    is on the back. The game puts it 10 ahead of the eye at half size
    in the frame of the shot, behind the soft glow (model `0x83CE96`,
    one polygon 1 ahead in the view in front); then it flies off 36 a
    frame at twice its size, point first, sometimes with the glow at
    its place in the world view; where the shot hits something near it
    stays four frames, twice its size (the big blue octagon is its
    back, 10 from the eye). Its sides face away from the eye, by their
    normals, and are not drawn; the back faces it. Nothing in its words (`0x0481_8460`
    in word 6, as 90 others in the frame), its node's (`0x02` flags,
    no offset, as its neighbours'), or its view's sets it apart from
    what is drawn solid, and it is not behind anything nor outside its
    view. So by the data it is a solid blue bullet seen from behind.
    How the board would make a glow of it (the blue taken as nothing,
    or added to what is behind) is unknown.
    *Looked at again, 2026-12-15* (after `model3-d2tex`'s texture
    changes, which leave frame 3,543 as it was): the picture is a blue
    glow 32 by 32 at (1472, 320) of sheet 0, with an orange one of the
    same shape under it at (1472, 352). The polygons' word 3 says 32 by
    32 and has bits 6 and 7 set (`0xC0`), as 3,221 of the frame's 14,723
    polygons do, meaning unknown; their corners' texture places (in
    eighths of a point) run down from 32 to 64 points, the picture's
    second height, which the model takes round to the top again, so the
    whole blue picture is on the back. Read without going round, the
    back is the orange glow instead (tried in `--screen`'s drawing: an
    orange octagon), no more see-through. So no reading of the place
    found makes it a glow, and none was settled: the bullet is left as
    it was.
    *Looked at a third time, 2026-12-15, for what the unknown bits of a
    polygon's words do* (`docs/hw/model3.md`, "Bits looked for a
    meaning"). *Confirmed (by the data):*
    - Word 3's bits 6 and 7 are on every polygon of the game's 73
      models of beasts, the bullets left, the shot and the hit (among
      them),
      and on none of its stage's 186: they mark which models a polygon
      is of, not the bullet.
    - The second 32 rows are the game's way: 8,095 of the frame's
      14,129 textured polygons have their texture places start one
      texture's height down (and 5,983 further), 51 at the top. Read without going
      round, every one of them would take the picture below its own
      on the sheet, so the bullet's run into the orange glow says
      nothing of it.
    - The bullet's picture is sent alone and whole (the word
      `0x01E0_356E`, its full size only), as its neighbours on the
      sheet are; nothing in that word differs from theirs.
    - Its node (`0x801A24` of view 2's list, `0x0001_AC02`, matrix
      `0x1F3`) is as the glow's beside it (`0x801A2E`, `0x0001_B002`).
      Every polygon drawn facing the eye in the frame (452), the
      bullet's back among them, is clockwise on the screen.
    - Frames 3,538 to 3,546 of the play-through: the shot goes into
      the raptor at 3,539 (a hit's glow is on it), the octagon is there from 3,540 to 3,543
      (at 3,540 behind one of the raptor's claws: it is at the beast,
      not at the eye), and from 3,544 the hit's soft white glow is in
      its place.
    So the board is not told anything about this polygon that it is not
    told about solid ones, and how it would come out as a glow is still
    unknown. *Unconfirmed:* that it is not a solid blue ball on the
    board too, as a flash of the shot's colour before the hit's glow.
    *Looked at a fourth time, 2026-12-29, from other sides* (the same
    play-through, frames 3,528 to 3,546, `m3-boot --polygons --dump13
    --sheets`). Nothing found that the model leaves out; no change made.
    *By the data:*
    - The picture's own points: 16-bit, no see-through bit in any of
      the 32 by 64 (blue glow over orange), and its edge `0x001F`, blue
      at full, not black: no colour that could be a key, and no glow to
      add to what is behind. Its polygons ask for points of five bits
      (code 0 in word 6), as the 10,005 solid textured polygons of the
      frame do. The soft glows that look right ask for something else:
      model `0x83CE96` and the first two polygons of the hit's burst
      (`0x864999`) have code 7 with 1 in bits 0 to 2 (four bits each
      and how solid, `048187e1`, `045887e1`), the burst's 48 others no
      texture and 22 of 32 solid (`00588040`). So the game marks what
      is to be seen through, two ways, and the bullet by neither.
    - Light and haze: it is unlit (word 1's bit 5 and word 6's bit 16),
      its colour `0xB2B2B2` (word 1's bit 1 set); 62 other polygons
      of the frame have its word 6, and the model draws them solid
      too; view 2's haze adds nothing (word 35 0).
    - The scene round it: at 3,543 its node (`0x801A24`, matrix
      `0x1F3`) and the burst's beside it (`0x801A2E`, matrix `0x1F4`)
      put both at 9.06 straight ahead, the bullet at twice its size
      pointing away and the burst at 1.5 times; the next node's
      `0x0001_B002` differs only in the count in bits 10 to 23. So at a
      hit the bullet's back (7.06 away) is nearer than the burst's
      middle and covers it, from 3,540 to 3,543. In flight (3,533,
      3,539) its matrices turn it along its way; at the shot (3,540) a
      copy at half size 10 ahead with the glow 1 ahead, in view 0.
    - View 2, which holds it, is the world's (layer 0, word 0 `0`);
      views 0 and 1 are layers 3 and 1. Nothing in its words differs
      from a frame with no shot.
    *Unconfirmed:* that the board shows the bullet over its own burst
    for those four frames. That would be a strange thing to design, so
    something the board is told may hide it or let the burst show, but
    none of these words differs from the solid polygons' words. The gun
    board's program upload (below) cannot reach the 3D board: the game
    would have to choose the bullet's words from what it reads back,
    and it reads nothing from it at all once the first wait runs out.
    Settling it wants a picture from a board.
    *Looked at a fifth time, 2026-12-30, from new sides* (frames 3,533,
    3,540 and 3,543, `m3-boot --polygons --dump13 --sheets --probe`).
    Nothing found; no change made. *By the data:*
    - Its points read as anything but five bits a colour are noise: as
      four bits each with how solid, nearly every point is wholly solid;
      with the how-solid nibble first, the whole disc is near see-through
      and would show next to nothing. Five bits a colour is the one
      reading that is a smooth picture (green up by one a ring, blue at
      31, red only in the middle). The hit's glow (896, 64 of sheet 0,
      code 7) is the same glow on see-through black: the bullet's
      picture is that glow with a backdrop drawn in, a picture of a ball.
      No other code-0 picture of the frame has a flat coloured edge round
      a glow.
    - Every bit of its seven words was compared against the frame's 473
      see-through polygons and 14,231 solid ones: what marks the
      see-through ones (word 6's bits 0, 7-9 and 22) the bullet lacks;
      what it lacks that most see-through ones have (word 1's bit 3, the
      corners' normals) 384 solid polygons lack too; its word 6
      (`0x0481_8460`) is the sheds' corrugated metal's too. No bit or
      mix of bits is the bullet's alone but its colour.
    - The renderer mixes a polygon by one rule (`draw.rs`, the lister's
      `mixed`), the GPU path the same flag: nothing in its words reaches
      another branch.
    - View 2 has no word that could be a near plane cutting the back at
      7.06 (word 33 0.125 in views 0 and 1, 0 in view 2); the matrices
      are plain scales (2 for the bullet, 1.5 for the burst), both 9.06
      ahead; the back's 1.22 at 7.06 is the 222 points across drawn. The
      texture is laid on as a projection from behind (the tip at the
      picture's middle, the front ring at half its radius, the back's at
      0.7): from behind the model is made to look like its picture, a
      blue ball with a white core.
    So by the data a solid blue ball is what is meant; what is still
    unconfirmed is only that the board shows it over its own burst for
    frames 3,540 to 3,543.
  - In stage 2 (frames 23,900 to 29,000 of that run), not looked
    into:
    - Frame 26,549: a net of pale green lines over the ground along
      the bottom of the picture (the spray's walls seen from close by,
      at a guess).
    - Frame 27,343: the shot's blue glow is a ball 80 points across
      with a disc of blue dots round it.
  - At a stage's start the 3D picture grows from the top left corner
    with the title's clouds round it. That is what the views say: their
    size goes from 72 by 54 to 496 by 384 over some 45 frames with the
    corner (word 26) 0 throughout, and the clouds are the 2D layer
    behind. Whether the board centres such a view is unknown.
  - The bullets left are hidden by the car's dashboard in the views
    from inside it.
  - CONTINUE whitened the sky alone, the raptor and the trees over it
    at full colour. The game asks for half a white haze over the view
    then (`docs/hw/model3.md`, "A view's haze"), and with it they fade
    as the sky does. That the board does just this is unconfirmed.
- The game reads a port outside the model's map, `0xF004_0034`, 120
  times at its start and on entering GUN SETTING, and gets 0: by its
  place the gun board. It plays all the same. *By its code (2026-12-15;
  the routines are copied to RAM, `0x0000_DDEC` and `0x0000_DE74`):* the
  port is the status of a device whose registers are at `0xF004_0020`
  on (`+0x04` a command, `+0x08` a byte to it, `+0x0C` and `+0x10` bytes
  from it, `+0x14` the status). The first routine waits for bits 2 and 3
  of the status, at most 120 reads, and says whether they came. The
  second sends commands (`0xFF` with command 1, `0x7D` with 8, then
  `0x81`, `0x83`, `0x82`, `0x88` and others), each after that wait, and
  then `0x1400` bytes from `0xFF40_0000` a byte at a time with command
  7, writing a count on the screen as it goes: a program sent to a
  processor of the gun board's own. With no answer the first wait runs
  out and nothing is sent. The aim does not come this way: GUN MARK
  CHECK moves its marks by the dials (`0xF004_003C`), as play does. So
  nothing here is needed to play, and what the board's processor does
  is unknown: not modelled.
- `d2` held in play changed the scene once; not followed.
- Its settings beyond the gun's two screens: nothing tried.
- With the 8-bit pictures put in the other byte from the one the model
  uses, the shed's inside is a grey picture of trees and the bank by
  the gate is black: the model's way round is taken to be right.
- `lostwsgo` (its own program chips, the rest from `lostwsga`): played
  through by script since 2026-12-30 (above).

## Cheats

The poke tables are `crates/romset/src/games/pokes/model3/lostwsga.txt`
and `lostwsgo.txt` (its words moved: the bezel signal tables' addresses
for each set); their labelled lines are the player's Cheats page's
(docs/play.md, "Cheats"; docs/cheats-model3.md).

- **Player 1 never loses a life** and **Player 2 never loses a life**
  (`p1-lives`, `p2-lives`): the lives' longs (`0x1A3720`, `0x1A377C`;
  `lostwsgo` `0x19E8E4`, `0x19E940`) held at 3, a new cabinet's LIFE.
- **Player 1 never reloads** and **Player 2 never reloads** (`p1-ammo`,
  `p2-ammo`): the guns' longs (`0x1A3680`, `0x1A3684`; `lostwsgo`
  `0x19E840`, `0x19E844`) held at 5.
- *Confirmed (by running it, 2026-12-30, `make m3-ram-show` with
  pictures):* held from frame 10 with the play-through's keys, player 1's
  kits stay three and the bullets five and the game plays on past frame
  8,000, where without them the last life goes by 5,500 (CONTINUE); in a
  two-player run (two coins, both starts, player 2 shooting) player 2's
  lives stay 3 where without the hold they are gone by 6,000; a no-input
  run's pictures (frames 1,500 to 5,500) are the same with all four held
  as without, picture for picture. The same in `lostwsgo` at its words.
  *Not seen:* whether a cabinet set to another LIFE starts elsewhere
  (the hold then gives 3).

## The trigger flash

Investigated 2026-12-29 for the player's Trigger flash setting
(`docs/play.md`), which Model 2's gun games have.

- *Confirmed (by running it):* on the board model the game shows **no**
  flash on a shot. Every frame of a coin-start run was drawn
  (`m3-ram show --shots`, frames 1,690 to 3,100, a shot every 5
  frames from the play-through's keys) and the picture's mean
  brightness compared frame to frame: the only jumps are the stage's
  wipes; a shot's own frame shows only its blue glow (a 3D model).
  `lostwsgo` (with `lostwsga`'s chips, the same keys) the same.
- *Confirmed (by its code, 2026-12-29):* the flash is gated on the gun
  board. At its start the game runs the routine that sends the gun
  board's processor its program (`0x0000_DE74`, above); when it fails
  (as it does on the model, whose status port reads 0) a word at
  `0x1A_3474` is set to 1, and 0 when it succeeds. The word is read in
  29 places, so the gun board's answer changes more than the flash:
  read 2026-12-31, below ("What the gun board's word decides").
  *Corrected 2026-12-31:* the routine at `0x0000_C050` called where a
  shot is taken is the reload (it fills the gun's bullets from
  `0x1A_36BC`, sets `0x1C_11F8` and plays the reload's sound), not the
  flash; the flash is shown elsewhere (below).
- *Confirmed (by running it with the word held at 0, `--poke
  0x1a3474:0:l@1200-`):* then each shot gives **one frame** of flash,
  every 5 frames with the play-through's keys (frames 2,611, 2,616,
  2,621, ...). The flash is the 2D device's layer 1, in front of the 3D
  picture: a mesh of every other point light blue (`#94D6F7`) and
  every other see-through, over the whole screen, so the scene shows
  through half the points. Layer 1 holds that mesh in every frame; in
  the flash's frame the 2D layers' maps and pictures, their fades
  (`0`, `0`), their settings (`0x3300`: layers 0 and 1 in front) and
  the 3D scene's polygons are as in the frames either side (`m3-boot
  --layers`, `--picture`, `--probe` from a state saved at frame 2,600),
  so what changes is which of layers 0 and 1 the lines' words show:
  layer 1 in every column, where layer 0 (the score, the bullets, the
  credits) shows in the frames around it. *Inferred, not read:* that
  the words change, from everything else being equal.
- So in reModel today the setting would have nothing to hide: the
  flash needs the gun board to answer, which the model does not do,
  and making it answer is a change to what the game runs, not to its
  picture. With it answering, leaving the flash out would be a
  picture-only change as on Model 2: draw the lines' words as layer 0
  for a frame the game's flash flag marks. *Unconfirmed:* the flash on
  a real board (its colour and mesh, and whether a real gun board's
  answer changes the aim, which on the model comes from the dials);
  `lostwsgo`'s code (its gate was not read); the flash's other uses of
  layer 1, if any.

### What the gun board's word decides

Read 2026-12-31 to decide whether to model the gun
board or hold the word at 0 behind the Trigger flash setting. *By its
code* (Ghidra over the program as the CPU reads it, which the game
runs from RAM at the same addresses; the project deleted after, no
listing kept), and *by running it* where marked.

The word is not a flash switch: it is the game's choice between two
kinds of gun. At 0 (the gun board answered) the guns are light guns
read through the gun board's processor; at 1 (no answer, the model's
case) the aim comes from the dials (`0xF004_003C`, the bytes at
`0x0E9C` on) and the trigger, reload and "off the screen" from the
cabinet's input bits (`0x0E74`, `0x0E78`). The flash is the light
gun's: a frame of light for the gun's sensor to see.

| Where (use) | Routine | With the board (0) | Without (1, the model) | Kind |
|---|---|---|---|---|
| `0x18F8`, `0x190C` | `0x18BC` | the upload's result written | | start-up |
| `0x1988` | `0x1934` (start) | the frame's routine `0x1578`, which also calls `0xE228`: reads both guns' X and Y (10 bits each, `0x1A_36A0` on, 10 bytes a gun) and the sensors' bits (`0x1A_36A4`, `0x1A_36AE`) from the board every frame | `0x171C`, the same without the read | I/O path |
| `0x2320` | `0x22CC` (each frame, each gun) | `0xC208`: a pull starts a count of 5 frames; at 4 the 2D layer 1 is shown for the frame (**the flash**, `0x0011_352C`), at 3 to 1 the sensor's "seen" bit is added up per gun (`0x1C_1208`) | `0xC780`: trigger and reload from the input bits; the reload button calls the reload (`0xC050`); "on the screen" from bit 1 of `0x0E74` | trigger, flash |
| `0x3E24` | `0x3DEC` | "off the screen" from the sensor's byte; a 1 passed to the shot's test (`0xBDF84`) | from the input bit; 0 passed | aim |
| `0x459C` | `0x4584` | a gun's place: the board's X and Y less the gun's centre kept at `0x1234` on (backup RAM), Y scaled | the dials, scaled by the dials' calibration at `0x123C` on | aim |
| `0xEB80` | `0xE4D4` (a shot) | a shot the sensor never saw (off the screen) reloads (`0xC050`) | no reload here (the button does it) | reload |
| `0xEC70` | `0xEC5C` | "gun off the screen?" from the sensor's byte | from bit 1 of `0x0E74` | aim |
| `0xFD0C` | `0xF2F8` (a shot) | the shot's place from the board (`0xD6BC`) | from the dials (`0xCBF0`) | aim |
| `0x4CA38` | `0x4C9F4` | the sight drawn at the board's place (`0x1A_36FC`) | at the dials' (`0x1A_3660`) | sight |
| `0x4D6B0` | `0x4D634` | nothing | a mark drawn at the dials' place | sight |
| `0x4D97C` | `0x4D96C` | 0 | the word at `0x1C_1FF8` | not followed |
| `0x4FE7C` | `0x4FE54` | a value 6 at `0x1A_83EC` made 4 | kept | not followed |
| `0x51930`, `0x51A9C`, `0x51B08` | `0x513D8` (a scene's state 6) | the sight at the board's place; four floats (`0x1A_37B8` on) set | the sight at the dials' | sight |
| `0x7FD30`, `0x804A8` | `0x7F8EC` (a timed scene) | the guns' places from the board | from the dials, and the sight drawn | aim, sight |
| `0xD4148` | `0xD2D5C` | nothing | sights drawn in its states 2 to 4 | sight |
| `0xD53E8`, `0xD5B00` | `0xD53B8` | nothing | the dials' places made screen places | aim, sight |
| `0x123CB4`, `0x12400C` | `0x123C6C` (test menu) | "on the screen" from the sensors | from the input bits | test menu |
| `0x124690`, `0x124B68` | `0x124594`, `0x124A6C` (GUN SETTING) | a pull keeps the board's X and Y as the gun's centre (`0x1234` on) | the dials' calibration | test menu |
| `0x125970`, `0x125B9C`, `0x125E58`, `0x126D5C` | `0x1258C8`, `0x125E3C` (GUN MARK CHECK) | the marks at the board's place | at the dials' | test menu |

What the board would have to answer (*by its code*): registers at
`0xF004_0020` on (`+0x04` a command, `+0x08` a byte to it, `+0x10` a
byte from it, `+0x14` the status). Every exchange waits (at most 120
reads) for bits 2 and 3 of the status. The upload (`0xDE74`) counts as
a success when the first wait does, and checks nothing after (no
answer to the program, no checksum); it reads `+0x10` twice to set and
clear its bit 0 around a pause (a reset line, by its look). Each frame
`0xE228` asks for bytes 0 to 7 (command 0 with the index, then command
`0x87`, then `+0x10`): each coordinate is a low byte and two high bits
(player 1 Y from 0 and 1, X from 2 and 3; player 2 Y from 4 and 5, X
from 6 and 7), then index 8 for the two sensors' bits (low when the
gun sees light, by the game's `^ 3`).

So a model would answer the status with both bits set, and then make
up the coordinates (from the dials, in units the game takes less a
centre it learns in GUN SETTING) and the sensors' bits (seen in the
frames after the flash when the aim is on the screen). *Unconfirmed,
and nothing here says:* the board's units and range, how many frames
after the flash its sensor reports, what a new cabinet keeps at
`0x1234`, and the gun board's own program's part in it.

*Confirmed (by running it, 2026-12-31):* the play-through's keys with
the word held at 0 from frame 1,200 (`m3-ram show --poke
0x1a3474:0:l@1200-`, the board's reads not installed, as it is chosen
at start-up): the score stays 0 and no shot hits (frame 3,000: score
0, one kit left, a raptor on the player; the plain run: 300, `HIT! 3`,
three kits); the lives are gone by 3,250 where the plain run's last
goes by 5,000; the gun's place reads 0 throughout. So holding the word
at 0 breaks the aim: the flash comes, the game is not playable.

**Recommendation (2026-12-31): leave it.** Holding the word is not
playable; a model of the board's answer is a made-up light gun (units,
timing and calibration all guessed) that changes how the game aims,
reloads and calibrates, only to bring back a flash that the Trigger
flash setting exists to hide. The setting has nothing to hide in this
game as it runs; it stays without effect here.

## Cabinet settings

*Confirmed (by running it, 2026-12-28):* `lemans24`'s kind of record
(docs/games/lemans24.md, "Cabinet settings"): id `19 A3 11 01`, the CRC
of its words `0x0C`-`0x43` from `0x5A81` at `0x06` (it fits all eleven
images the game wrote), no copy; `0x46`-`0x7F` is another block. GAME
DIFFICULTY `0x1E` (a bar of 16, the level in the high nibble), LIFE
`0x1D` (lives - 1, 1-9), BOSS ACTION `0x23` (NORMAL 1, MILD 0),
ADVERTISE SOUND `0x21`, COIN/CREDIT SETTING `0x16` (#n is n - 1, with
the MANUAL SETTING counts beside it; #27 FREE PLAY `0x1A`) and CREDIT TO
START and CONTINUE, `lemans24`'s bytes (2026-12-29, both sets
(docs/games/scud.md, "The coin pages of the Model 3 tables")). COUNTRY (JAPAN) never changes: no
row. The table is `crates/romset/src/games/opsettings.rs`.

*Confirmed (by running it, 2026-12-29):* **`lostwsgo`** has the same
record and check with its own id, `19 A3 16 01`, and its own page: GAME
DIFFICULTY `0x1E`, ADVERTISE SOUND `0x21` (a new cabinet's is OFF), LIFE
`0x1D`, COUNTRY `0x19` (JAPAN 0, USA 1, EXPORT 2, KOALA 3, as the menu
spells them; it changes here) and no BOSS ACTION; the coin page and its
FREE PLAY bytes are `lostwsga`'s. The game's CRC fits every image it
wrote. A record patched with LIFE 9, ADVERTISE SOUND ON and KOALA boots
with them in the menu and is kept; one with FREE PLAY shows it in the
attract mode. It has its own table. Its other defaults (`0x2E`-`0x39`)
are not written by GAME or COIN ASSIGNMENTS.

## Wide views: the HUD

*Left in the middle (2026-12-31):* the HUD's 3D parts (the shells
left in the gun, by the left edge; the `HIT!` count) and the guns' sights
are models in the same view, layer 3; the score, lives and `INSERT 1 COIN`
are 2D. Moved with the elements they lie on, or else by their own third,
a sight aimed at the left of the picture goes to the left edge, off what
it aims at (2,600, the first gun's dial at 30); kept in place, the sight
stays, but the shells stay too while the score and lives go to the edge,
and `HIT!` parts from its count (3,302). Nothing in the views tells a
sight from the HUD.

How it was checked (2026-12-31, by running it): the play-through (`tools/m3-playthrough.sh`) with `m3-boot --views` (the models drawn in each layer, a picture at a time) and wide pictures (`--frames-wide`, `--gpu-hud edges`) every 30th picture at 21:9, and every 6th picture from 2,600 to 3,400 with the first
gun aimed left.
