# Force feedback on a steering wheel

reModel can push the wheel of `indy500` the way its cabinet did. This page is for players:
what you should feel, how strong it is, how to stop it and what to do when something is
wrong. Setting the wheel up as a controller is in `docs/wheels.md`; how it all works inside
is in [force-feedback.md](force-feedback.md).

**It is experimental and off until you turn it on.** Nobody has yet driven with this version
on a real wheel: what it should feel like, below, comes from the commands the game sends, from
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
- **For the first try**: set Strength to 20 or 25%. Keep your hands clear of the spokes and one of
  them near the plug. Check the direction first, in the test. In the race let go of the wheel at the middle: it
  should stay there. Then, with your feet off the pedals, turn it a quarter and let go: it should come to rest, or the
  force fade out within some seconds ("Wheel force faded out", below). Do the same with a foot on the gas, a hand ready to
  catch it: **it may swing until you hold it**. If it does, lower Strength. Only when it comes to rest raise Strength.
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

**Keep a hand on the wheel while you drive.** A wheel let go with a foot on a pedal may swing from side to side
until you hold it: reModel does not cut the force for swinging while you press the gas or the brake, so that it does not cut it in the
middle of a corner. Holding the wheel or pressing F10 ends it. With both feet off, a wheel that keeps
swinging has its force faded out after some seconds; it can start again until all force ends, after a minute.

## How strong

**Strength** is the most the wheel is ever pushed with, as a part of what it can do. It
starts at 50% and goes to 60%. The wall and the road stay under it: at 50%, on a wheel held still, they are a
fifth to a quarter or so of what the wheel can do. Turning it quickly adds to that: a brake
against the movement, more the faster you turn.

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

It also fades out when the wheel keeps swinging with no pedal pressed, runs out to one side or is not moved at all (below). It
stops by itself when the game stands still, when the computer is too slow to watch the wheel, when the wheel can no longer be read,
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

**"Wheel force faded out: ..."** The message says why:

- *the wheel kept swinging*: it went from side to side for five seconds or more with no pedal pressed, by itself or in your
  hands. Press the gas or the brake and the force fades back in over a second; it also does once the wheel is calm. If your
  wheel swings when you let go, lower Strength and send us a report. In calculations it also happens once or twice an hour to a normal driver
  who coasts. **No pedals set up?** Then reModel takes them as not pressed: weaving can fade the
  force out at any time, and it fades out after a minute without a pedal or a button. A pedal that never comes back to its rest counts as
  pressed: then swinging is never stopped, nor does the force fade out after a minute. Set the pedal up again.
- *the wheel ran out to one side*: it went outwards faster and faster. Turn it back and the
  force returns. The second time it stops, see next.
- *the wheel did not move*: it lay at one spot for some seconds under force, at its end say, or its
  readings froze. Turn it a little.

**It stopped and asks for the test again.** The wheel ran out to one side twice, so left and right are
probably the wrong way round. This happens if the test's question was answered the wrong way; now and then hard
weaving looks the same. Do the test again. (After "reverse steering" was changed it is asked for at once.)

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
