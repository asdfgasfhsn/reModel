# Force feedback on a steering wheel

reModel can push the wheel of Indianapolis 500 the way its cabinet did, and has
[previews](#previews-of-other-games) of eleven other driving games. This page is for players:
what you should feel, how strong it is, how to stop it and what to do when something is
wrong. Setting the wheel up as a controller is in [wheels.md](wheels.md); how it all works
inside is in [force-feedback.md](force-feedback.md).

**It is experimental and off until you turn it on.** It has been driven on one real
wheel, a G29 on Windows, at up to 100% Strength: the pull to the middle, hits on cars and the grass were all felt, and the wheel did not
swing when let go (at 60%). At 100% it was called balanced and strong enough. Walls are felt least, the second and third hit hardly at all. **No
other wheel has been tried.** What it should feel like, below, comes from the commands the game sends, from
a description of the cabinet's board that is second-hand and unconfirmed, and from calculations. Please tell us what you do feel.

## Before you start

- A powered wheel moves hard enough to hurt. Thumbs outside the spokes, children and pets
  away, and the power plug or switch within reach.
- **It works on** Linux (with the Steam Deck) and Windows, with Logitech's G29, G27, G25,
  Driving Force GT and Driving Force Pro. The G920 and G923 get none yet (their commands
  queue, and it is not proven that rumble would stay out of the way), nor do direct drive
  wheels or any wheel reModel does not know. On a Mac everything works but the force.
- **Older Logitech wheels** that show themselves as 046d:c294 get none: every Logitech wheel
  starts with that id, so it does not say which one it is
  ([what to try](wheels.md#when-it-is-not-recognised)).
- **A G29's switch** (behind its lights): PS3 on Linux and the Steam Deck, PS4 on Windows.
  Set it before you plug the wheel in. (With the switch at PS4 one Windows PC shows the wheel
  as 046d:c24f, not c260: both are accepted there.)
- Two connected wheels of the same model get no force: unplug one.

## The first try, in order

1. **Set the wheel up**, its turning range too: [wheels.md](wheels.md), **Set up fully**. (**Play
   now** leaves the range out. **Settings > Controls > Wheel force > Measure the turning range**
   is that one step alone.) The pull to the middle is worked out from where the wheel is, so with
   a wrong range it is wrong too: there is no force and no test until reModel has measured the
   range, or read it from the wheel's driver (Linux). A number you type in is not enough. If your
   wheel had force in an earlier version, it is asked for this one step and keeps the test it
   passed, unless the steering was reversed in reModel: then the test is asked for too ([turning range](wheels.md#turning-range)).
2. Open **Settings > Controls > Wheel force** and set **Strength** to 20 or 25%, before the test.
   The test keeps it.
3. Turn **Wheel force** on and do the [test](#the-test). Its pushes start at 15% of what the wheel
   can do and go up to 35% if it does not move, **whatever Strength says**. Hands clear of the
   spokes, one of them near the plug.
4. When it has passed, force is on: check that Strength still says what you set.
5. In the race, turn the wheel a little, then let go of it at the middle: it should stay there.
6. Weave a little and let go: it should come to rest, or stay where it is. **It may swing until you
   hold it.** If it does, lower Strength.
7. Only then raise Strength, by 5 at a time, and try steps 5 and 6 again each time.

At 20 to 25% you may feel little or nothing. That is all right: this is a safety check, that
nothing pulls the wrong way or swings. By calculation the pull becomes clearer from about 35 to
50%.

## Previews of other games

Sega Touring Car Championship, Daytona USA, Sega Rally Championship, Super GT 24h and OverRev have
wheel force as previews. One player has tried all five on a real wheel and says they feel
much like Indianapolis 500. How strong each should be is still a guess.

Six Model 3 games have it too: Scud Race, Daytona USA 2, Le Mans 24, Sega Rally 2, Dirt Devils and Emergency Call
Ambulance. **No real wheel has played any of these.** Sega Rally 2 and Emergency Call Ambulance send their own force, road
shake and all. Scud Race, Daytona USA 2 and Dirt Devils should pull to the middle, harder with speed in the first two, and
push at walls and cars. Le Mans 24's should be faint. Link play has none.

Each is off until you turn it on: **Settings > Controls > Wheel force > Previews**, once Wheel force
itself is on. Strength and the stop key are the same for every game. For a game's first try:

1. Set **Strength** to 20 or 25%, whatever you use in Indianapolis 500. You may feel nothing there, as
   on that G29: it is where to start, not where to stay.
2. Keep both hands on the wheel, thumbs outside the spokes. These games are likelier to make a
   wheel swing when you let go of it.
3. Go up 5 at a time, and [tell us](https://github.com/asdfgasfhsn/reModel/issues/25) what you feel: which way it pulls
   in a corner, walls, other cars, grass.

## The test

It runs the first time you turn **Wheel force** on, and from **Test the direction** later. Hands on
the wheel, loosely, thumbs clear of the spokes. It is passed, and force is on, **as soon as the wheel's two directions are found**:
after that only **Turn it off** turns it off. Leaving before then leaves force off.

1. **Before you start**: what to check, then **Go on**.
2. **Direction**: the wheel pushes once each way, three seconds after a warning. Say which
   way it went: press the left or right arrow or use the buttons on screen, or (not on
   Windows) turn the wheel that way and hold it: a turn made after the question, from near
   the middle. A turn against what the wheel was seen to do pushes again.
   A push that hardly moved the wheel (under 5 degrees) is followed by a stronger one (15,
   25, then 35%), whether you press **Push again**, a button on the wheel or **I felt
   nothing**. A push that moved it is repeated at its own strength. A push that could not be
   sent is repeated, not asked about. If the wheel never moves, the test ends and says what
   to check.
3. **Stop key**: force is now on, and F10 stops it. The wheel pushes to the left at the
   strength that moved it, for ten seconds at most: press F10, or a key or wheel button you
   would rather use. **Next** keeps F10. If the game already uses what you press, you are
   asked first. Enter, Space, Tab, Esc, Page Up, Page Down and the arrows work the menus and
   are not taken.
4. **Strength**: **Try it** pushes each way at the strength chosen, but never over 35%, the
   test's strongest push. F10 ends a push here without turning force off. **Keep it on**
   closes the test.

On Linux the wheel alone can answer the test's questions, but it cannot open the page or
press the screens' own buttons: for those use a gamepad, the keyboard or the mouse.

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
starts at 50% and goes to 100%; one you set yourself, before the test too, is kept when you
test again. The wall and the road stay under it: at 50%, on a wheel held still, they are a
fifth to a quarter or so of what the wheel can do. Turning it quickly adds to that: a brake
against the movement, more the faster you turn.

Gear driven wheels such as the G29 do not move at all below some 15% of their force. The
test notices, and small forces are then lifted over that point, so that a light pull is
light and not lost.

If all of it is too weak, raise Strength by 5 at a time, and go gently above 60%, which one player has tried. If the wheel shakes or feels rough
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
the turning range has not been measured or the test not passed. On Linux, "not allowed" means you should log in at the
computer itself and plug the wheel in again.

**Walls are felt, but no pull to the middle.** It is weaker than your wheel's own friction. Tell us at which Strength.
Do the test again, answering **I felt nothing** if you did, and raise Strength.

**"Wheel force faded out: ..."** If the test saw your wheel move, this comes only when the wheel has run to
the very end of its turn, or has lain there for 6 seconds: turn it back and the force returns. If it pulls away
from the middle, do the test again. The rest of this section is for a wheel the test passed without seeing it
move. The message says why:

- *the wheel ran out to one side*: it went outwards faster and faster. Turn it back and the
  force returns. If it happens again within 20 seconds it stops, see next.
- *the wheel did not move*: it lay still under force, further out than the game's own lock (about 145 degrees on
  a wheel that turns 900) for **1 second**, or near its own end for 6. Holding it still out there does that too: the
  game steers no further than its lock, so turn it back.

**It stopped after the wheel ran out to one side twice**, within 20 seconds. The force stays off until you turn it on again (pause, then
**Wheel force**) or start the next game. If the wheel pulls away from the middle, left and right are the wrong way
round: do the test again, on the Wheel force page (stopping does not take back the test you passed). If it does not, turn
the force on and drive on: now and then hard weaving, or a quick turn far past the game's lock, looks the same. (Turn the
steering round in the settings, or give it another axis, and the test is asked for at once.)

**The wheel swings when you let go.** Hold it. Then lower Strength, and send us a report.

**"The computer is too slow to watch the wheel."** The wheel's commands take too long, over about 25 ms each. Send us a
report: `play.log` says how long they took.

**"Steering on another axis" (Windows).** reModel can watch only the wheel's first axis there, so a wheel that steers by
another gets no force.

**The wheel pulls to the middle in menus too.** That is the wheel's own centring. reModel
turns it off while it plays and back on afterwards. On Windows it can only ask: the maker's
software may keep it, or it may need its slider moved in G HUB or the wheel plugged in
again.

**Send a report either way**: Settings > System > Report a problem. `play.log` has lines
starting `wheel force` with the wheel's ids, what it offered, what the test sent and saw (even
with force left off), each error's code and why the force was cut, if it was. In a game,
`wheel force   game:` lines say whether force is on, what it waits for, and when the first
force was sent; each time force ends, a `pace` line says how long the wheel's commands took.

## On Windows

Hardly anyone has tried it. Keep a hand near the wheel's power plug or switch, try F10
first and then your stop button.

- The test pushes at 15 to 35% of the wheel's strength, whatever strength is set. A wheel
  may not move at 15%, and one G29 needed more than 20%. The test does not try the pull to
  the middle: hands on the wheel in your first race.
- reModel takes the wheel for itself (DirectInput, exclusive) once a force is to play and
  its window is in front, and gives it back when you pause, stop, leave or switch away.
- It asks the wheel's own centring off while it has it, and asks for it back when you leave
  the game or the test. That is only asking: it may pull before, during or after, the wheel
  may need plugging in again, or its centring slider moved in G HUB. If reModel is killed it
  may stay off until reModel next starts.
- If reModel crashes or is ended while the wheel is pushing, the push should end within about
  a third of a second: Microsoft documents that such a force stops when its time is up.
  **This has not been tried on a real wheel.**
- Force stops until reModel is restarted, and says why, if the steering stops arriving once
  the wheel is taken or if its position cannot be read.
- Logitech's own software (G HUB or Logitech Gaming Software) may be running. Logitech says a
  G29 on a PC is meant to be used at PS4 with it. We do not know whether force works without
  it, whether it holds the wheel so that reModel cannot take it, or whether its own settings
  (strength, centring spring) add to or override what reModel sends. If force does not work,
  try with it closed and then open, and tell us.
- There is no terminal test: use the page.

## For the terminal

On Linux `remodel-play --wheel-force-test` (`make wheel-test`) runs the test,
`--wheel-force off|on` overrides the wheel's setting for one run (it does not stand in for
the range or the test), and `--ff-log FILE` adds what the wheel was sent to each line: attach
it to a report. Settings are kept for each wheel model in `devices.txt`:

| Line | What |
|---|---|
| `wheel_force = on` | turned on |
| `wheel_strength = 0..100` | percent of the wheel's full force; beside it `wheel_strength_auto = yes` when reModel chose it, `no` when you did (neither: an earlier version wrote it) |
| `wheel_min = 0..15` | the smallest force, percent: the test sets it to where the wheel begins to move |
| `wheel_stop` | the stop key or button |
| `wheel_tested`, `wheel_tested_reversed`, `wheel_invert` | the test writes them: passed, with the steering reversed in reModel or not, and whether the wheel's forces go the other way |
| `rotation`, `rotation_measured` | the turning range ([play.md](play.md#wheels-pedals-and-other-devices)) |

`wheel_centring` of earlier versions is no longer used: the pull to the middle is the board's
own now, and Strength sets it with the rest.
