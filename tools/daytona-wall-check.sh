#!/bin/sh
# Daytona's wall-hit regression (docs/games/daytona.md, "a car thrown off the
# course for good"): run the `wall-throw` tour from power-on and check that
# the player's car ends on the course. Needs the ROMs. Usage:
#   tools/daytona-wall-check.sh REMODEL ROMDIR OUTDIR
set -eu
REMODEL=$1; ROM=$2; OUT=$3
cd "$(dirname "$0")/.."
mkdir -p "$OUT"
input=$(awk -F'|' '$1=="wall-throw"{print $3}' crates/romset/src/games/tours/daytona.txt)
[ -n "$input" ] || { echo "no wall-throw tour"; exit 2; }
REMODEL_RAM_DUMP=0x500000:"$OUT/ram.bin" tools/capped timeout 600 "$REMODEL" --game daytona --rom "$ROM" \
  --jit --no-diagnostics --fresh-eeprom --input "$input" --out "$OUT" run 1000000000 >/dev/null
python3 -I - "$OUT/ram.bin" <<'PY'
import struct, sys
r = open(sys.argv[1], 'rb').read()
w = lambda o: struct.unpack_from('<I', r, 0x5180 + o)[0]
f = lambda o: struct.unpack_from('<f', r, 0x5180 + o)[0]
x, z, y = f(0x1c), f(0x24), f(0x20)
# The no-ground answer is a height of -0.1 (0xBDCCCCCD) and the car far
# outside the course (the Beginner course lies within about 330 of the origin).
if w(0x20) == 0xBDCCCCCD or abs(x) > 340 or abs(z) > 340:
    print(f"daytona-wall-check: FAIL the car is off the course at ({x:.1f}, {z:.1f}), height {y}")
    sys.exit(1)
print(f"daytona-wall-check: ok, the car is at ({x:.1f}, {z:.1f}) after the wall hit")
PY
