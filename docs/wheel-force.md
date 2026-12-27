# Force feedback on a steering wheel

reModel can push the wheel of `indy500` the way its cabinet did. This page is for players:
what you should feel, how strong it is, how to stop it and what to do when something is
wrong. Setting the wheel up as a controller is in `docs/wheels.md`; how it all works inside
is in [force-feedback.md](force-feedback.md).

**It is experimental and off until you turn it on.** Nobody has yet driven with this version
on a real wheel: what it should feel like, below, comes from the cabinet board's commands and
from calculations. Please tell us what you do feel.

## Before you start

- A powered wheel moves hard enough to hurt. Thumbs outside the spokes, children and pets
  away, and the power plug or switch within reach.
- **It works on** Linux (with the Steam Deck) and Windows, with Logitech's G29, G27, G25,
  DFGT, DFP and older wheels. The G920 and G923 get none yet, nor do direct drive wheels or
  any wheel reModel does not know. On a Mac everything works but the force.
- **A G29's switch**: PS3 on Linux and the Steam Deck, PS4 on Windows. Set it before you
  plug the wheel in.
- Two connected wheels of the same model get no force: unplug one.
- Tell reModel how far your wheel turns (its setup asks): the force goes by it.

## Turning it on

Settings > Controls > **Wheel force**. The first time a short test runs: the wheel is
pushed once each way and you say which way it went; then you choose a key or button that
stops the force, and the strength. Hands on the wheel, loosely.

The test is there for your safety. If reModel had left and right the wrong way round, a pull
to the middle would become a push to the end. So no game plays any force until it is
passed, and it has to be done again if that ever seems to have happened.

## What you should feel in Indy 500

| When | What |
|---|---|
| Menus, attract mode, choosing a car | nothing, the wheel is free |
| The race starts | nothing until you have turned the wheel a little; then the force fades in over a second |
| Standing, or rolling very slowly | a light pull to the middle |
| On the road | a clear pull to the middle. It grows over the first 20 degrees or so and then stays the same. It does not grow with speed or in corners: the game never asks for that |
| On grass | the pull is gone and the wheel shakes, about five times a second, and is pushed lightly away from the middle |
| Touching a wall | a push away from it for as long as you touch it, about as strong as the road's pull at its most |

If you weave quickly from side to side, the wheel may feel heavier for up to half a second,
now and then. That is reModel finding out whether your hands or its own force are turning the
wheel ("It swings by itself", below). For the same reason the pull can turn round for a moment
when you hold the wheel against its own stop: reModel makes sure that it has not driven the wheel
there itself. If your hands ease off in that very moment the force may stay away until you turn the wheel
back a little, and then fades in again.

## How strong

**Strength** is the most the wheel is ever pushed with, as a part of what it can do. It
starts at 50% and goes to 60%. The wall and the road stay under it: at 50% they are a quarter or so of what
the wheel can do.

Gear driven wheels such as the G29 do not move at all below some 15% of their force. The
test notices, and small forces are then lifted over that point, so that a light pull is
light and not lost.

If all of it is too weak, raise Strength by 5 at a time. If the wheel shakes or feels rough
around the middle, lower it.

## Stopping it

| Press | What it does |
|---|---|
| F10, or your stop key or wheel button | stops the force at once, in the test and in a game, until you turn it on again |
| Pause, then **Wheel force** | turns a stopped force on again |
| Esc, the menu, photo mode, another window | stops it until you are back; it then fades in |

It also stops by itself when the game stands still, when the wheel can no longer be read,
and when the race ends. If no pedal or button is used for a minute it fades out until one
is. If reModel crashes the wheel should let go within about a third of a
second: every push is started for that long only and has to be renewed. (That is how the
systems describe it; it has not been tried on a wheel.)

## When something is wrong

**No force at all.** The Wheel force page and the pause menu say why. Usually: the race has
not started yet, the wheel has not been turned since it did, it was stopped with F10, or
the test has not been passed. On Linux, "not allowed" means you should log in at the
computer itself and plug the wheel in again.

**Walls are felt, but no pull to the middle.** It is weaker than your wheel's own friction.
Do the test again, answering **I felt nothing** if you did, and raise Strength.

**It stopped and asks for the test again.** The pull to the middle took the wheel to its end
instead, so left and right are the wrong way round. This happens after "reverse steering" was
changed, or if the test's question was answered the wrong way. Do the test again.

**It swings by itself.** Let go of a wheel with little friction and a pull to the middle can
make it swing. reModel damps that, looks for it, and if it does happen halves the force and
brakes the wheel for a moment. "Reduced: the wheel was swinging" on the page means it has just
done so. If your wheel keeps swinging, lower Strength and send us a report.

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
