#!/bin/bash
# A wheel's steering, pedals and buttons reach the game, on both boards: a
# virtual wheel (tools/vpad.py --wheel: a named device, no gamepad) is set
# up once, in a fresh data folder's devices.txt and controls/kind-driving.txt
# as the Controls page's set-up writes them, and the same files drive a
# Model 2 and a Model 3 racer played unseen (tools/hidden-play): the wheel
# turned full left and right, each pedal pressed, a button held, and the
# player's --stick-log must show each reading in the game's named-device
# columns (steer_dev, gas_dev, brake_dev, buttons_dev). One set-up for
# every driving game on either board is what it checks.
#
#   tools/named-device-test.sh            # daytona (Model 2) and daytona2 (Model 3)
#   WHEEL_GAMES="srallyc m3:srally2 m3:scud" tools/named-device-test.sh
#
# Needs a Hyprland desktop (hidden-play) and write access to /dev/uinput.
# Output in out/scratch/named-device-test/ (deleted when every game passes).
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
games=${WHEEL_GAMES:-daytona m3:daytona2}
dir=$root/out/scratch/named-device-test
secs=40

if ! [[ -w /dev/uinput ]]; then
    echo "named-device-test: /dev/uinput is not writable: no virtual wheel can be made here" >&2
    exit 2
fi
rm -rf "$dir"
mkdir -p "$dir/data/remodel/controls"
# The wheel as its set-up leaves it (its numbers are what Linux gives the
# virtual wheel: 0 to 255 read -0.992 to 1; the pedals rest at 0), and its
# bindings for every driving game: the wheel, both pedals, and its second
# button on View 1.
cat > "$dir/data/remodel/devices.txt" << 'DEVICES'
os = linux

[1209:0001]
name = reModel virtual wheel
seen = yes
a0 = steer min=-0.992 max=1.000 centre=0.008 noise=0.0100
a2 = pedal rest=-0.992 full=1.000 noise=0.0100
a5 = pedal rest=-0.992 full=1.000 noise=0.0100
DEVICES
cat > "$dir/data/remodel/controls/kind-driving.txt" << 'KIND'
os = linux
steer.axis = joy:1209:0001/a0
gas.axis = joy:1209:0001/a2
brake.axis = joy:1209:0001/a5
view1 = joy:1209:0001/b289
KIND
# The wheel's steps, held 4 s each (a hidden window redraws about once a
# second, and the log has a line a frame played).
cat > "$dir/steps.txt" << 'STEPS'
14 abs x 0
18 abs x 255
22 abs x 128
23 abs z 255
27 abs z 0
28 abs rz 255
32 abs rz 0
33 key b2 1
36 key b2 0
37 end
STEPS

failed=0
for g in $games; do
    set=${g#m3:}
    if [[ $g == m3:* ]]; then how=(--model3 "$set"); else how=(--game "$set"); fi
    log=$dir/$set.csv
    python3 -I tools/vpad.py --wheel "$dir/steps.txt" > "$dir/$set-vpad.txt" 2>&1 &
    vpad=$!
    HIDDEN_DATA=$dir/data HIDDEN_LOG=$dir/$set-play.txt tools/hidden-play "$secs" "${how[@]}" --stick-log "$log" \
        || echo "named-device-test: $set: the player ended with an error (its log: $dir/$set-play.txt)"
    wait "$vpad" || echo "named-device-test: $set: the virtual wheel failed ($dir/$set-vpad.txt)"
    if python3 -I - "$log" "$set" << 'CHECK'
import csv, sys
path, name = sys.argv[1], sys.argv[2]
try:
    rows = list(csv.DictReader(open(path)))
except OSError:
    sys.exit(f"named-device-test: {name}: no stick log was written")
if not rows:
    sys.exit(f"named-device-test: {name}: the stick log has no frames")
col = lambda c: [float(r[c]) for r in rows if r.get(c)]
def ends(c):
    v = col(c)
    return (min(v), max(v)) if v else (0.0, 0.0)
want = [("steered full left", ends("steer_dev")[0] <= -0.9),
        ("steered full right", ends("steer_dev")[1] >= 0.9),
        ("accelerator pressed", ends("gas_dev")[1] >= 0.9),
        ("brake pressed", ends("brake_dev")[1] >= 0.9),
        ("a button held", ends("buttons_dev")[1] >= 1)]
missing = [w for w, ok in want if not ok]
print(f"named-device-test: {name}: {len(rows)} frames logged; " + ("all reached the game" if not missing else "never seen: " + ", ".join(missing)))
sys.exit(1 if missing else 0)
CHECK
    then :; else failed=1; fi
done
if (( failed )); then
    echo "named-device-test: FAILED (the logs are in $dir)"
    exit 1
fi
rm -rf "$dir"
echo "named-device-test: ok"
