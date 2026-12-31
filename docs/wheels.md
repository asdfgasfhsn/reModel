# Setting up a wheel

For wheels, pedals, shifters and handbrakes in the native player. How
devices are read and what the files hold is in
[play.md](play.md#wheels-pedals-and-other-devices); wheel force has
[its own page](wheel-force.md), and comes after this one: it needs the turning
range measured here.

One real wheel has been set up and driven with this so far, a G29 on Windows.
The rest is built from what makers, drivers and owners say of theirs, and
tested with made-up devices.
If something here is wrong for yours, [tell us](#send-us-its-details).

## Before you start

- Plug the wheel into the computer, not a hub without its own power, and
  switch it on. Many wheels turn by themselves for a few seconds: keep your
  hands off until it stops.
- On Windows, install the maker's software. Some wheels show up under a
  general name, or turn only part of the way, without it.
- Set how far the wheel turns there first, if you want to change it. The
  cabinets turned about 270 degrees, as far as we know (*unconfirmed* and
  second-hand: no manual or cabinet has told us). If you change it later, [measure it
  again](#turning-range).
- Clamp it. It is turned to both ends.
- Have a keyboard, a mouse or a gamepad at hand. A wheel's own buttons do not
  work the menus, nor press **Next**. (One that shows up as a gamepad does work the
  menus, until its set-up starts.)

## Step by step

1. Stay in the launcher, or pause a driving game, and open **Settings >
   Controls**. A wheel reModel knows is named there as soon as it is plugged
   in. It says so once, and **Settings** then opens on it.
   (If the page is about another kind of game, choose **Driving games** at
   **Controls for**.)
2. Choose **Set up** on its card. For a wheel it knows:
   - **Play now** asks for both ends of the wheel and one press of each
     pedal. That is all it takes to drive.
   - **Set up fully** also measures how far the wheel turns, and asks for the
     buttons and gears.

   For any other device it asks what it is.
3. **Straight.** Hold the wheel straight, take your feet off the pedals and
   choose **Next**.
4. **Both ends.** Turn it all the way left, then all the way right. Each is
   taken when you stop turning. Bring it back to the middle and choose
   **Next**.
5. **Range** (Set up fully). Turn the wheel a quarter turn to the left, so
   that what was at the top points left. Hold it there and choose **Next**.
   A wheel that turns much further than the cabinets' asks what to do about
   it. See [Turning range](#turning-range).
6. **Pedals.** Press the pedal it names all the way, let go and choose
   **Next**. Your foot must be off it then. One press is enough for most; some pedals send nothing true
   until they were pressed once, and are asked for again.
7. **Buttons** (Set up fully). Press the button or paddle for each thing it
   names. A gear lever is asked for gear by gear.
8. **Try it.** The left bars show what the wheel sends, the right ones what
   the game gets. Turn it both ways and press each pedal; what is still to
   try is written below. **Change something** leads to the rows, where each
   input can be set by itself.

**Back** goes to the step before. **Skip this** leaves a part as it was: if it
was not set, it stays "Not set" and does nothing in the game. Leaving in the
middle, or pulling the plug, keeps what was found by then.

The first set-up of a wheel is for every driving game, wherever you start it, and
the last page says so. A later one from a game's own **Game settings** is for that game
alone; the turning range is always the wheel's. Wheel force, where your wheel can
have it, is off until the turning range is known (not after **Play now**) and
[its own test](wheel-force.md#the-test) passes; if you later turn the
steering round or give it another axis, the test is asked for again, because
force the wrong way pulls the wheel out of your hands.

## Turning range

The quarter turn tells reModel how many degrees your wheel turns from end to
end. With it, **Full lock at** (in **Wheel tuning**) is in true degrees: at
270, turning 135 degrees either way is all the way in the car, whatever your
wheel can do beyond that.

If your wheel turns much further than 270 degrees, reModel says how far and
gives two choices. Either is fine:

- **Use the middle 270.** Full lock in the car is 135 degrees to each side.
  The wheel turns on past that, and nothing stops it there: only the car has
  no more to give. This also sets **Full lock at** to 270.
- **Set to 270, measure again.** Set the wheel to 270 degrees in its own
  software (on Linux, Oversteer), then make the quarter turn once more. The
  wheel then ends where the car does. reModel never changes the wheel's
  setting itself.

Between 243 and 297 degrees it does not ask, and uses the wheel as it is. (The
270 itself is unconfirmed.)

**Measure it again** if the steering feels wrong, or after you changed the
range in the maker's software or with buttons on the wheel. In a game: pause,
then **Settings > Controls > Wheel tuning > Feels wrong? Measure again**. It is
only the quarter turn; everything else stays. The last page of the set-up has
the same as a button.

**On Linux**, if the wheel's driver says how far it is set to turn (the
kernel's Logitech driver and some others do), reModel uses that and skips the
quarter turn. It looks when the wheel is plugged in, when a game starts and
when you measure. It only reads the setting. *(Unconfirmed on a real wheel.)*

**[Wheel force](wheel-force.md) needs it**: until the range is measured or
read, force stays off and its page says so. If your wheel had force before
reModel asked for this, that one step brings it back (with the steering
reversed in reModel, the test is asked for again too). A number typed in at
**Your wheel turns** steers, but is not enough for force.

- A few degrees off is fine. If the result is near the most your model turns,
  or near 270, that number is taken.
- Skipped, the whole turn of the wheel is the car's full lock. On a wheel that
  turns 900 degrees that is slow to steer.
- The most that can be kept is 2520 degrees.

## Pedals, shifters and handbrakes with their own plug

They are devices of their own. In the wheel's steps skip the parts it does not
have, then choose **Set up** on the other device's card and say what it is.
Pedals are not asked to steer, and a shifter only for its gears.

If the last page says that your two pedals arrive as one control, pressing
both cancels out. Look for "combined pedals" in the wheel's software and turn
it off, then set up again.

## When it is not recognised

**It is not named, but it is there.** Choose **Settings > Controls > Set up a
wheel or pedals**. It lists every device that is connected; choose yours and
say that it is a wheel. An unknown one works as well as a known one: only the
name and the offer are missing.

**It shows up as a gamepad.** Some wheels do, by a switch or on Windows. If
reModel knows the wheel, its card is there and it plays as a gamepad until you
set it up. If not, choose **This is a wheel** on the gamepad's tab. Windows
may pass on only a gamepad's buttons of such a wheel; if some are missing, look
for a PC mode.

**It is not there at all.**

- Press a button on it, and turn it.
- Look for it in the system's own list: "Set up USB game controllers" on
  Windows. If it is missing there too, it is the cable, the power, the driver
  or a switch on the wheel.
- A switch for PlayStation, Xbox or PC decides how the wheel shows up. Try its
  other positions, and unplug it in between. (The G29's is described under
  [Wheel force](wheel-force.md).)
- **Linux.** A device you may not read and write can't be used: look at `ls -l
  /dev/input`. Your distribution may have a package of rules for game devices;
  after installing it, plug the device in again. A handbrake, pedal or
  shifter with fewer than two axes, or with no button, takes a few seconds to
  show up, and the log says so if it can't be opened. *(New, and unconfirmed on a real device.)*

**It was named, but has no force.** Knowing a wheel's name does not mean force
is allowed for it: that list is short on purpose. See
[Wheel force](wheel-force.md).

**It is called "Logitech wheel" and its force page says that the model is not
known.** All Logitech wheels start with one general id (046d:c294), and the
driver then gives most their own. While yours has the general one, reModel
can't tell which wheel it is, or how strong, and gives it no force. Steering
and pedals work.

- A G25, G27, Driving Force GT or Driving Force Pro should have its own id. On
  Windows install Logitech's software (for these, Logitech Gaming Software),
  then plug the wheel in again. On Linux plug it in again, and look in the
  system's log (`dmesg`) for what the driver said.
- The first Driving Force and Formula wheels keep the general id. They get no
  force in reModel for now.

## Send us its details

This is how a wheel gets its name. Close the player and run, in a terminal,

```
remodel-play --joy-dump 60 > wheel.txt
```

(`make joy-dump JOY_SECS=60` in the source tree). For a minute, turn the wheel
to both ends, press each pedal all the way, then every button, paddle and gear.
Open an issue, attach `wheel.txt` and say:

- the maker and model, also of the rim and the pedals if they are separate;
- your system, and the maker's software and its version;
- the position of any PC or console switch;
- how many degrees it was set to turn, and whether the quarter turn gave that
  number.

The file has the names and numbers of the controllers connected and what they
sent, nothing else. On Linux the devices with fewer than two axes or no button
are not in it: add the parts for your device from `/proc/bus/input/devices`.

What reModel knows of each wheel, and where it is from, is in
[wheel-recognition.md](wheel-recognition.md).
