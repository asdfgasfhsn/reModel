# How wheels are recognised

For players, see [wheels.md](wheels.md). Wheel force is in
[force-feedback.md](force-feedback.md); nothing on this page allows it.

## The table

`crates/play/src/joy/wheels.rs` lists wheels, pedal sets, shifters and
handbrakes by USB vendor and product id. A row gives:

| Column | Meaning |
|---|---|
| ids | vendor and product, unique in the table |
| kind | wheel, pedals, shifter or handbrake |
| name | what the player reads, 40 characters at most |
| source | where the id was found |
| `drive` | gear, belt, belt and gear, or direct, with its source; `Unknown` where none was found |
| `turns` | the most the wheel turns, in degrees, with its source |
| `start_up` | the id is one a wheel has only until its driver wakes it |
| `loose` | the id may belong to something else: a name, but no offer |

**An id is a name and no more.** Some bases can pose as weaker ones, several
models share an id, and one wheel can have several. So the table never
decides:

- **wheel force.** `wheel_force/device.rs` has its own short list and does not
  read this one. `the_table_allows_no_force` in `wheel_force/tests.rs` runs
  every row through it and pins the result;
- **the turning range in use.** That is measured or read from the driver
  ([below](#the-turning-range)).
  `turns` is the most a source states, to compare with;
- **which axis is which.** The player shows it, always. No layout has been
  recorded on a real wheel yet, so none is suggested.

## What it is used for

`joy/recognise.rs` is the only user:

- **The name** shown, instead of the system's. Keys in `devices.txt` and the
  bindings are the ids, as before.
- **The offer.** A listed device that nothing is bound to is spoken of once,
  as it is plugged in. Any other waits in the list on **Settings > Controls >
  Set up a wheel or pedals**: keyboards and mice show up as controllers too,
  and nothing tells them from an unknown wheel.
- **Patience.** With a start-up id the player says nothing for 5 seconds
  (`PATIENCE`): the driver usually wakes the wheel, which goes and comes back
  under its own id. If it still has the id then, it is offered. Unplugged by
  that in the middle of a set-up, nothing is kept.
- **Wheels that pose as gamepads.** They play as one until the player sets
  them up. That writes `class = device`; a set-up left with nothing found
  takes it back.

The steps of the set-up are `joy/wheel_steps.rs` (what is measured) and
`pages/controls/wheel_setup.rs` (what is said). Handlebars, sticks and levers
still use `joy/cal.rs`.

## The turning range

`joy/range.rs` says how far a wheel turns and how that is known, in this order:

1. **Driver.** On Linux, the `range` file beside the device in `/sys`, which
   the kernel's Logitech driver documents and drivers kept outside the kernel
   have too. It is found by the wheel's ids, and read when a device is plugged
   in, when a game starts and when the range is measured. Read only, never
   written, and not saved. Two wheels of one model that differ count as not
   known. Tested on a made-up `/sys`; *unconfirmed on a real wheel*.
2. **Measured** by the quarter turn: `rotation` with `rotation_measured = yes`
   in `devices.txt`.
3. **Typed**: `rotation` alone, from the slider, by hand, or from before the
   mark existed.

All three scale the steering to `steer_lock`, except that a wheel within a
tenth of 270 degrees is not scaled at a lock of 270. Only the first two allow
wheel force (`wheel_force/range_gate.rs`).

## Linux: devices gilrs leaves out

gilrs takes only udev's joysticks with at least one button and two axes, so a
handbrake or a single pedal is never told of. `joy/dropped.rs` finds those in
`/sys/class/input` every 2 seconds and reads them with `evdev`. It takes a
device that gilrs' rule leaves out and that udev calls a joystick or the table
lists. It leaves alone a node whose ids a device in gilrs has too: it would
look like a second one of the model, turn wheel force off (two alike are
refused) and could swap places in the bindings. So a part of a base that shows
up by itself with one axis and the base's own ids is still not read. The
finding is tested on a made-up `/sys`; the reader has only been compiled.
*Unconfirmed on a real device.* `--joy-dump` does not list these.

## Where the facts come from

| Mark | Source | Licence | Used for |
|---|---|---|---|
| `Sdl` | the wheel list in SDL's `SDL_joystick.c` (altered) | zlib; its notice is in `wheels.rs` | ids |
| `SdlDumps` | the dumps of real devices in SDL's `test/testevdev.c` | zlib-style | ids of pedals and a handbrake |
| `Kernel` | the Linux kernel's `drivers/hid` id table and drivers, and its Xbox pad driver | GPL-2.0 (most files or later) | ids, turning ranges |
| `NewLg4ff` | berarma/new-lg4ff | GPL-2.0-or-later | turning ranges |
| `Tmff2` | Kimplul/hid-tmff2 | GPL-3.0 | ids, turning ranges |
| `HidFanatec` | gotzl/hid-fanatecff | GPL-2.0 | ids, turning ranges |
| `SimagicFf` | JacKeTUs/simagic-ff | GPL-2.0 (the header the ids are in; only its `.c` file says "or later") | ids |
| `UsbIds` | linux-usb.org's `usb.ids` | GPL-2.0 or later, or 3-clause BSD, as its packagers (Debian, Gentoo) state | ids of older wheels |
| `Actools` | gro-ove/actools | MS-PL | one wheel's id |
| `WheelList` | JacKeTUs/linux-steering-wheels: what owners reported | **none stated** | one wheel's id |
| `KernelLog` | a log an owner posted (hid-tmff2 issue 181) | a public post, none stated | the T128X's id |
| `Maker` | the maker's page or manual | a web page; the fact only | drive type, turning range |
| `Shop` | shops, where the maker's page could not be read | a web page; the fact only | drive type, turning range |

The table has 125 rows: 116 ids of wheels, 8 of pedals, a handbrake and no shifter.

`Sdl` and the drivers are programs that work with a device by that id. **An id
whose only source is an owner's list, log or dump, or another program's
constant, is weaker**: it may rest on a single owner's report or be of another
mode or firmware. The older ids from `UsbIds` were sent in by users too. If a
report contradicts such a row, believe the report. **No row has been checked on
a real device by us.** The other sources were read for
ids and numbers only; none of their code or text is in reModel. Only SDL's wheel
list was taken over as a list, which its licence allows.

Looked for and left out, for want of a source or because sources disagree:
most pedals, shifters and handbrakes with their own plug, whatever the maker
(their ids are only in lists we do not take from); Thrustmaster's T128
(PlayStation), T598 and T818; Hori's Apex wheels; Simucube 3; PXN's VD4 and VD10. The TPR rudder pedals are for flying.
`16c0:05e1`, `cafe:a301` and `1234:bead` are ids anyone may use.

A device that is not in the table loses only its name and the offer: **Set up a
wheel or pedals** lists it, and it is set up like any other
(`pedals_a_shifter_and_a_handbrake_on_no_list_can_be_set_up`).

## Adding a wheel

1. Get its ids and its own name from `remodel-play --joy-dump` or the
   system. A player's report is in the form [wheels.md](wheels.md) asks for.
2. The report is a source: mark the row with one of its own. Another source
   needs somebody who does not write reModel's code to look the fact up and hand
   on that fact alone; never take over a list. Never guess an id from its
   neighbours.
3. Add a row under its maker. Give `drive` and `turns` only with a source,
   and `start_up` only if a driver or SDL calls the id a start-up one. Use
   `loose` if the vendor id is not the maker's and only a list has it.
4. `make test` checks that ids are unique and every fact has a source.
5. If a source is new, add it to the table above, with its licence if
   anything but facts comes from it.

A new row gets the wheel a name and an offer to set it up. Allowing it force
is a separate decision, made in `wheel_force/device.rs`.
