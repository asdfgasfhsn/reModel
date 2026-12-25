#!/bin/bash
# A network game whose redraws come 50 ms apart on one machine keeps the arcade's speed
# (`make link-slow-redraw-test`).
#
#   usage: tools/link-slow-redraw-test.sh PLAY_BIN ROM_DIR OUT_DIR [GAME]
#
# Two real players of GAME (default srallyc) over loopback, each on its own headless sway
# (tools/headless-sway), the joiner's redraws, then the host's, held at least 50 ms apart
# (REMODEL_TEST_REDRAW_MS=50: what a display or compositor that slows down on a still picture
# does). Before the fix (rc6) the late machine made 2 frames a redraw and dropped the rest of
# the lateness: ~68% speed on both. The speed of the late machine's `status` lines from 20 s on
# must average 90% or more. Everything is on 127.0.0.1; output stays under OUT_DIR.
set -euo pipefail
bin=$1 roms=$2 out=$3 game=${4:-srallyc}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
fail=0
for late in joiner host; do
    port=$((47900 + RANDOM % 500))
    h=; j=
    [[ $late == host ]] && h=50 || j=50
    log_h=$out/slow-redraw-$late-host.log log_j=$out/slow-redraw-$late-joiner.log
    REMODEL_TEST_REDRAW_MS=$h "$root/tools/headless-sway" -s -t 55 -- "$root/tools/capped" "$bin" \
        --game "$game" --rom "$roms" --host "$port" --net-players 2 > "$log_h" 2>&1 &
    pid_h=$!
    sleep 6
    REMODEL_TEST_REDRAW_MS=$j "$root/tools/headless-sway" -s -t 49 -- "$root/tools/capped" "$bin" \
        --game "$game" --rom "$roms" --join "127.0.0.1:$port" > "$log_j" 2>&1 &
    pid_j=$!
    wait "$pid_h" "$pid_j" || true
    log=$log_j
    [[ $late == host ]] && log=$log_h
    # Status lines look like "[   25.3s] status  exact speed · 68% speed · ...".
    speeds=$(sed -n 's/^\[ *\([0-9.]*\)s\] status .* \([0-9]*\)% speed .*/\1 \2/p' "$log" | awk '$1 >= 20 { print $2 }')
    n=$(echo "$speeds" | grep -c . || true)
    avg=$(echo "$speeds" | awk '{ s += $1; n++ } END { if (n) printf "%d", s / n; else print 0 }')
    if [[ $n -ge 3 && $avg -ge 90 ]]; then
        echo "link-slow-redraw-test $game ($late redraws 50 ms apart): ok, $avg% speed over $n status lines"
    else
        echo "link-slow-redraw-test $game ($late redraws 50 ms apart): FAILED, $avg% speed over $n status lines (see $log)"
        fail=1
    fi
done
exit $fail
