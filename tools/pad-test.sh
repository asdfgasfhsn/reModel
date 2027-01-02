#!/bin/bash
# A pad's sticks and triggers reach the game, on both boards: a virtual pad
# (tools/vpad.py, a DualSense as Linux lists it) steers full left and right
# and presses each trigger in a Model 2 and a Model 3 racer played unseen
# (tools/hidden-play), and the player's --stick-log must show each reading.
# A pad's buttons reaching the game and its sticks not (the Model 3 player
# read gilrs's events but not its state, 2026-12-30) is what it catches.
#
#   tools/pad-test.sh            # daytona (Model 2) and daytona2 (Model 3)
#   PAD_GAMES="srallyc m3:srally2" tools/pad-test.sh
#
# Needs a Hyprland desktop (hidden-play) and write access to /dev/uinput.
# Output in out/scratch/pad-test/ (deleted when every game passes).
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
games=${PAD_GAMES:-daytona m3:daytona2}
dir=$root/out/scratch/pad-test
secs=40

if ! [[ -w /dev/uinput ]]; then
    echo "pad-test: /dev/uinput is not writable: no virtual pad can be made here" >&2
    exit 2
fi
mkdir -p "$dir"
# The pad's steps: a press to make it the pad in use, then full left, full
# right, each trigger; held 4 s each (a hidden window redraws about once a
# second, and the log has a line a frame played).
cat > "$dir/steps.txt" << 'STEPS'
14 tap south
16 abs x 0
20 abs x 255
24 abs x 128
25 abs rz 255
29 abs rz 0
30 abs z 255
34 abs z 0
35 end
STEPS

failed=0
for g in $games; do
    set=${g#m3:}
    if [[ $g == m3:* ]]; then how=(--model3 "$set"); else how=(--game "$set"); fi
    log=$dir/$set.csv
    data=$dir/$set-data
    rm -f "$log"
    python3 -I tools/vpad.py "$dir/steps.txt" > "$dir/$set-vpad.txt" 2>&1 &
    vpad=$!
    HIDDEN_DATA=$data HIDDEN_LOG=$dir/$set-play.txt tools/hidden-play "$secs" "${how[@]}" --stick-log "$log" \
        || echo "pad-test: $set: the player ended with an error (its log: $dir/$set-play.txt)"
    wait "$vpad" || echo "pad-test: $set: the virtual pad failed ($dir/$set-vpad.txt)"
    if python3 -I - "$log" "$set" << 'CHECK'
import csv, sys
path, name = sys.argv[1], sys.argv[2]
try:
    rows = list(csv.DictReader(open(path)))
except OSError:
    sys.exit(f"pad-test: {name}: no stick log was written")
if not rows:
    sys.exit(f"pad-test: {name}: the stick log has no frames (no pad was read)")
col = lambda c: [float(r[c]) for r in rows if r.get(c)]
want = [("steered full left", min(col("lx_raw")) <= -0.9),
        ("steered full right", max(col("lx_raw")) >= 0.9),
        ("right trigger pressed", max(col("rt_raw")) >= 0.9),
        ("left trigger pressed", max(col("lt_raw")) >= 0.9)]
missing = [w for w, ok in want if not ok]
print(f"pad-test: {name}: {len(rows)} frames logged; " + ("all reached the game" if not missing else "never seen: " + ", ".join(missing)))
sys.exit(1 if missing else 0)
CHECK
    then :; else failed=1; fi
done
if (( failed )); then
    echo "pad-test: FAILED (the logs are in $dir)"
    exit 1
fi
rm -rf "$dir"
echo "pad-test: ok"
