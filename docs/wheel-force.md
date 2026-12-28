# Force feedback on a steering wheel

reModel can push the wheel of `indy500` the way its cabinet did. This page is for players:
what you should feel, how strong it is, how to stop it and what to do when something is
wrong. Setting the wheel up as a controller is in `docs/wheels.md`; how it all works inside
is in [force-feedback.md](force-feedback.md).

**It is experimental and off until you turn it on.** Nobody has yet driven with this version
on a real wheel. Earlier versions were driven with one G29 on Windows: the walls' kicks were felt and good at 60%
strength, and the pull to the middle was not felt at all. That pull is now sent the way the kicks are, and **whether
you feel it is what we most want to know**. What it should feel like, below, comes from the commands the game sends, from
a description of the cabinet's board that is second-hand and unconfirmed, and from calculations. Please tell us what you do feel.

## Before you start

- A powered wheel moves hard enough to hurt. Thumbs outside the spokes, children and pets
  away, and the power plug or switch within reach.
- **It works on** Linux (with the Steam Deck) and Windows, with Logitech's G29, G27, G25,
  DFGT, DFP and older wheels. The G920 and G923 get none yet, nor do direct drive wheels or
  any wheel reModel does not know. On a Mac everything works but the force.
- **A G29's switch**: PS3 on Linux and the Steam Deck, PS4 on Windows. Set it before you
  plug the wheel in.
- Two connected wheels of the same model get no force: unplug one.
- **For the first try**, in this order:
  1. On the Wheel force page (below) set **Strength** to 20 or 25%, before the test. The test keeps it.
  2. Turn **Wheel force** on and do the test. Its pushes start at 15% of what the wheel can do and go up to 35%
     if it does not move, **whatever Strength says**. Hands clear of the spokes, one of them near the plug.
  3. When it has passed, force is on: check that Strength still says what you set.
  4. In the race, turn the wheel a little, then let go of it at the middle: it should stay there.
  5. Weave a little and let go: it should come to rest, or stay where it is. **It may swing until you hold it.** If
     it does, lower Strength.
  6. Only then raise Strength, by 5 at a time, and try steps 4 and 5 again each time.

  At 20 to 25% you may feel little or nothing. That is all right: this step is a safety check, that nothing pulls the wrong
  way or swings. By calculation the pull becomes clearer from about 35 to 50%.
- Tell reModel how far your wheel turns (its setup asks): the force goes by it.

## Turning it on

Settings > Controls > **Wheel force**. The first time a short test runs: the wheel is
pushed once each way and you say which way it went; then you choose a key or button that
stops the force, and the strength. Hands on the wheel, loosely.

The test is there for your safety. If reModel had left and right the wrong way round, a pull
to the middle would become a push to the end. So no game plays any force until it is
passed. If the wheel ever pulls away from the middle in a race, do it again.

## What you should feel in Indy 500

| When | What |
|---|---|
| Menus, attract mode, choosing a car | nothing, the wheel is free |
| The race starts | nothing until you have turned the wheel a little; then the force fades in over a second |
| Standing, or rolling very slowly | a light pull to the middle |
| On the road | a clear pull to the middle. It grows over the first 20 degrees or so and then stays the same. It does not grow with speed or in corners: the game never asks for that |
| On grass | the pull is gone and the wheel shakes, about five times a second, and is pushed lightly away from the middle |
| Touching a wall | a push away from it for as long as you touch it, about as strong as the road's pull at its most |

**Keep a hand on the wheel while you drive. A wheel you let go may swing from side to side until you hold it**:
nothing in reModel stops that but some damping. Hold it, or press F10. If it swings, **turn Strength down**. With nobody
at the pedals or buttons all force ends after a minute.

## How strong

**Strength** is the most the wheel is ever pushed with, as a part of what it can do. It
starts at 50% and goes to 60%. The wall and the road stay under it: at 50%, on a wheel held still, they are a
fifth to a quarter or so of what the wheel can do. Turning it quickly adds to that: a brake
against the movement, more the faster you turn.

Gear driven wheels such as the G29 do not move at all below some 15% of their force. The
test notices, and small forces are then lifted over that point, so that a light pull is
light and not lost.

If all of it is too weak, raise Strength by 5 at a time. If the wheel shakes or feels rough
around the middle, or swings when you let go, lower it.

## Stopping it

| Press | What it does |
|---|---|
| F10, or your stop key or wheel button | stops the force at once, in the test and in a game, until you turn it on again |
| Pause, then **Wheel force** | turns a stopped force on again |
| Esc, the menu, photo mode, another window | stops it until you are back; it then fades in |

It also fades out when the wheel runs out to one side by itself or lies still at its end (below). It
stops by itself when the game stands still, when the computer is too slow to watch the wheel, when the wheel can no longer be read,
and when the race ends. If no pedal or button is used for a minute it fades out until one
is. (A pedal that never comes back to its rest counts as used: set it up again.) If reModel crashes the wheel should let go within about a third of a
second: every push is started for that long only and has to be renewed. (That is how the
systems describe it; it has not been tried on a wheel.)

## When something is wrong

**No force at all.** The Wheel force page and the pause menu say why. Usually: the race has
not started yet, the wheel has not been turned since it did, it was stopped with F10, or
the test has not been passed. On Linux, "not allowed" means you should log in at the
computer itself and plug the wheel in again.

**Walls are felt, but no pull to the middle.** It is weaker than your wheel's own friction. Tell us at which Strength.
Do the test again, answering **I felt nothing** if you did, and raise Strength.

**"Wheel force faded out: ..."** The message says why:

- *the wheel ran out to one side*: it went outwards faster and faster. Turn it back and the
  force returns. The second time it stops, see next.
- *the wheel did not move*: it lay still under force, further out than the game's own lock (about 145 degrees on
  a wheel that turns 900) for **1 second**, or near its own end for 6. Holding it still out there does that too: the
  game steers no further than its lock, so turn it back.

**It stopped after the wheel ran out to one side twice.** The force stays off until you turn it on again (pause, then
**Wheel force**) or start the next game. If the wheel pulls away from the middle, left and right are the wrong way
round: do the test again, on the Wheel force page. If it does not, turn the force on and drive on: now and then hard
weaving, or a quick turn far past the game's lock, looks the same. (After "reverse steering" was changed the test is asked for at once.)

**The wheel swings when you let go.** Hold it. Then lower Strength, and send us a report.

**"The computer is too slow to watch the wheel."** The wheel's commands take too long, over about 25 ms each. Send us a
report: `play.log` says how long they took.

**"Steering on another axis" (Windows).** reModel can watch only the wheel's first axis there, so a wheel that steers by
another gets no force.

**The wheel pulls to the middle in menus too.** That is the wheel's own centring. reModel
turns it off while it plays and back on afterwards. On Windows it can only ask: the maker's
software may keep it, or it may need its slider moved in G HUB or the wheel plugged in
again.

**On Windows, no force with G HUB closed (or open).** We do not know yet whether Logitech's
software has to run. Try the other way, and tell us.

**Send a report either way**: Settings > System > Report a problem. `play.log` has lines
starting `wheel force` with what your wheel offered, what the test sent and saw, and
whether the force had to be reduced.

## For the terminal

On Linux `remodel-play --wheel-force-test` (`make wheel-test`) runs the test,
`--wheel-force off|on` overrides the setting for one run, and `--ff-log FILE` writes what
the wheel was sent. Settings are kept for each wheel model in `devices.txt`: `wheel_force`,
`wheel_strength` (0 to 60), `wheel_min` (the smallest force, 0 to 15, found by the test) and
`wheel_stop`. `wheel_centring` of earlier versions is no longer used: the pull to the
middle is the board's own now, and Strength sets it with the rest.
