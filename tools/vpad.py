#!/usr/bin/env python3
"""A virtual gamepad or wheel on Linux's uinput, driven by a script, for
testing the player's input without a real one (`make pad-test`,
tools/pad-test.sh; `make named-device-test`, tools/named-device-test.sh).

    tools/vpad.py [--wheel] SCRIPT

As a pad it appears as a DualSense as the Linux driver lists it (vendor
054c, product 0ce6, the same buttons and axes: sticks and triggers 0 to
255, the d-pad as a hat), so the player reads it through the same mapping
as the real pad.

With --wheel it is a wheel with pedals, no gamepad: vendor 1209, product
0001 (pid.codes' id for tests, which no real product has), a steering axis
(x, 0 to 255, rest 128), two pedals (z the accelerator, rz the brake, 0 to
255, rest 0) and twelve buttons b1 to b12 with a joystick's codes (288 on).
It has no gamepad's south button nor two sticks, so the player takes it for
a named device (`joy::source::auto_class`), as it takes a real wheel.

SCRIPT has a line per step, `SECONDS ACTION ARGS`, the time from the
start:

    tap BUTTON          press and let go (0.15 s)
    key BUTTON 0|1      hold or let go
    abs AXIS VALUE      move an axis (x y rx ry: 0 to 255, rest 128;
                        z rz, the left and right triggers: 0 to 255)
    end                 remove the device and stop

Buttons: south east north west tl tr tl2 tr2 select start mode thumbl
thumbr; a wheel's b1 to b12. `#` starts a comment. Needs write access to
/dev/uinput.
"""
import fcntl
import os
import struct
import sys
import time

EV_SYN, EV_KEY, EV_ABS = 0, 1, 3


def iow(n, size):
    return (1 << 30) | (size << 16) | (ord('U') << 8) | n


UI_SET_EVBIT, UI_SET_KEYBIT, UI_SET_ABSBIT = iow(100, 4), iow(101, 4), iow(103, 4)
UI_DEV_SETUP, UI_ABS_SETUP = iow(3, 92), iow(4, 28)
UI_DEV_CREATE, UI_DEV_DESTROY = 0x5501, 0x5502
KEYS = dict(south=304, east=305, north=307, west=308, tl=310, tr=311, tl2=312, tr2=313,
            select=314, start=315, mode=316, thumbl=317, thumbr=318)
ABS = dict(x=0, y=1, z=2, rx=3, ry=4, rz=5, hat0x=16, hat0y=17)
# The wheel's: BTN_TRIGGER (288) on, and its three axes.
WHEEL_KEYS = {f'b{n}': 287 + n for n in range(1, 13)}
WHEEL_ABS = dict(x=0, z=2, rz=5)


def main():
    args = sys.argv[1:]
    wheel = args[:1] == ['--wheel']
    args = args[1:] if wheel else args
    if len(args) != 1:
        sys.exit(__doc__)
    keys, axes = (WHEEL_KEYS, WHEEL_ABS) if wheel else (KEYS, ABS)
    steps = []
    for n, line in enumerate(open(args[0]), 1):
        words = line.split('#')[0].split()
        if not words:
            continue
        if len(words) < 2 or words[1] not in ('tap', 'key', 'abs', 'end'):
            sys.exit(f"{args[0]}:{n}: not a step: {line.strip()}")
        if words[1] in ('tap', 'key') and words[2:3] and words[2] not in keys \
                or words[1] == 'abs' and words[2:3] and words[2] not in axes:
            sys.exit(f"{args[0]}:{n}: this device has no {words[2]}")
        steps.append((float(words[0]), words[1], words[2:]))
    try:
        fd = os.open('/dev/uinput', os.O_WRONLY | os.O_NONBLOCK)
    except OSError as e:
        sys.exit(f"vpad: can't open /dev/uinput ({e}): a virtual pad needs write access to it")
    for ev in (EV_KEY, EV_ABS):
        fcntl.ioctl(fd, UI_SET_EVBIT, ev)
    for k in keys.values():
        fcntl.ioctl(fd, UI_SET_KEYBIT, k)
    for name, a in axes.items():
        fcntl.ioctl(fd, UI_SET_ABSBIT, a)
        lo, hi, rest = (-1, 1, 0) if name.startswith('hat') else (0, 255, 0 if name in ('z', 'rz') else 128)
        fcntl.ioctl(fd, UI_ABS_SETUP, struct.pack('<Hxxiiiiii', a, rest, lo, hi, 0, 0, 0))
    # (Bus 3 is USB: the bus a real wheel is on.)
    who = (0x03, 0x1209, 0x0001, 0x0100, b'reModel virtual wheel') if wheel else \
        (0x05, 0x054c, 0x0ce6, 0x8100, b'DualSense Wireless Controller')
    fcntl.ioctl(fd, UI_DEV_SETUP, struct.pack('<HHHH80sI', *who, 0))
    fcntl.ioctl(fd, UI_DEV_CREATE)

    def emit(t, c, v):
        os.write(fd, struct.pack('<qqHHi', 0, 0, t, c, v))
        os.write(fd, struct.pack('<qqHHi', 0, 0, EV_SYN, 0, 0))

    start = time.time()
    try:
        for at, op, args in steps:
            wait = start + at - time.time()
            if wait > 0:
                time.sleep(wait)
            print(f"vpad {at:7.1f} s  {op} {' '.join(args)}", flush=True)
            if op == 'tap':
                emit(EV_KEY, keys[args[0]], 1)
                time.sleep(0.15)
                emit(EV_KEY, keys[args[0]], 0)
            elif op == 'key':
                emit(EV_KEY, keys[args[0]], int(args[1]))
            elif op == 'abs':
                emit(EV_ABS, axes[args[0]], int(args[1]))
            else:
                break
    finally:
        fcntl.ioctl(fd, UI_DEV_DESTROY)
        os.close(fd)


if __name__ == '__main__':
    main()
