# Bezels that move: plan

For the release after 0.30.0. **Nothing here is built**; the names and numbers
are proposals. What bezels do today is in
[bezels-reference.md](bezels-reference.md).

## What it is for

- **Wave Runner, a lagoon**: a boat-plank frame in the sea, a lifeguard tower
  and palms, a reef under the waterline. Dolphins leap beside the tower and
  swim past under the screen.
- **Sega Water Ski, a water park**: slides, a turning water wheel, floating
  rings, a whale that spouts, and a giant bucket that fills and tips.

The art and its prompts are in
[assets/bezels/drafts](../assets/bezels/drafts/README.md). An 8 second moving
mock-up of each was made by a throwaway script; its look is the target.

## What is missing today

A frame's `image` changes only its opacity. It is filtered once to its size in
the window and then stays where it is, always over the art and never over the
game's picture. Moving parts need:

1. **A part with a place that changes**: position, turn and scale, drawn from
   the atlas each frame as a quad and not baked to the window.
2. **Paths and loops**: move along points in a time (a leap, a swim past),
   turn steadily (the wheel), rock (rings, the whale).
3. **Poses**: several pictures for one part, changed by time or by the angle
   of its path (the dolphin's six).
4. **Something in front**: the dolphins go behind the frame's posts and the
   coral, and into the water. A mask picture for a part, or a front layer.
5. **Triggers**: start a movement on an event (`event.*`, `input.coin`,
   `input.start`), when a signal passes a level, or now and then at random.
   One movement ends before it starts again.
6. **Drops**: a small burst of spray where a dolphin breaks the water and
   where the bucket lands; a few parts with a throw, not a general system.

## Sketch of the text file

```
part   = dolphin waverunr-dolphin.webp 6x1 size 200,200 mask waverunr-front.webp
motion = leap dolphin path 60,700 170,465 275,700 over 1450 turn follow
motion = spin wheel turn 12 rpm
start  = leap game.speed above 0.9 every 12..30
start  = leap input.coin
```

## What sets things off

| Movement | Signal | State |
|---|---|---|
| Dolphins leap | `game.speed` near its top | Wave Runner has it |
| Dolphins swim past, a quiet surprise | now and then, at random | needs no signal |
| Chest or coin door glows | `input.coin` | there today |
| Bucket tips | `input.start`, and `game.time_left` reaching 0 | Water Ski has both |
| Bucket or whale on a jump or points | none yet | to be found by running the game |
| Wheel, rings | always, slowly | needs no signal |

The dolphins do both (decided 2026-12-29): a leap at speed, and a swim past now
and then.

## Rules it keeps

- Only drawn: no effect on the game, its timing, states or network play.
- The flash limits hold; a part crossing bright sky must not flicker.
- Never over the game's picture.
- **Movement is a choice**: a setting to keep bezels still, and a still frame
  that looks finished without it.
- Movement goes by time, so it is the same at 60 and 120 Hz, and it stops
  while the game is paused.
- 4:3, 16:9 and ultra-wide: a path is carried through the frame's pieces as a
  box is, and must not cross the picture when the frame widens.
- No measurable cost: measured against the figures under "Costs and limits".

## Order of work

1. Parts that move, turn and rock, with `remodel bezel check` and tests.
2. Triggers, poses and the front mask.
3. Water Ski (wheel, rings and whale need step 1 only; the bucket needs
   separate art for tipping, as the mock-up only pours over its rim).
4. Wave Runner: dolphins, spray, light masks and lenses.
5. Then, if they suit it, small movements for the older bezels.

## Open

- Where the bucket's tipping art comes from: poses, or a part that turns.
- Side pieces for ultra-wide screens for both frames.
