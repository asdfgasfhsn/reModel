#!/bin/bash
# Listening test for the network sound trim (docs/play.md, network audio).
#   tools/link-listen.sh PLAY_BINARY [TRIM]     TRIM = 0.03 (default) | 0.01 (the old trim)
# Two Daytona players on loopback under the `wifi-spiky` faults (short holds the game
# forgives); this machine's
# window plays with sound (its own data folder, never ~/.local/share/remodel); the
# other player runs on a private headless sway, without sound (one engine to judge). Both coin and start by themselves;
# listen to the engine's pitch across the holds (about every 8 s). The trim at its
# limit is 3%: the pitch may sag up to about 50 cents more while the queue refills.
# Close the window or wait 150 s to end. Compare 0.01 with 0.03.
# The host's delay is fixed (REMODEL_NET_DELAY=3), not the automatic one: the holds are
# those of the faults preset, not what a default session gets. Judges the trim only.
set -u
BIN=$(realpath "${1:?usage: tools/link-listen.sh PLAY_BINARY [TRIM]}")
TRIM=${2:-0.03}
R=$(cd "$(dirname "$0")/.." && pwd)
D=$R/out/scratch/link-listen/trim-$TRIM; rm -rf "$D"; mkdir -p "$D/h" "$D/j"
PORT=$((47200 + RANDOM % 500))
common=(--game daytona --rom "$R/rom" --no-splash --seconds 150 --perf-log --input coin-start)
export REMODEL_TEST_NET_TRIM=$TRIM REMODEL_NET_LOG=1
echo "trim $TRIM: starting (port $PORT)"
( cd "$D/h" && XDG_DATA_HOME="$D/h" REMODEL_NET_DELAY=3 REMODEL_NET_FAULTS="wifi-spiky,seed=21" \
    "$R/tools/capped" timeout 200 "$BIN" "${common[@]}" --host $PORT --net-players 2 --name H > "$D/host.log" 2>&1 ) &
hp=$!
sleep 3
"$R/tools/headless-sway" -t 200 -- env XDG_DATA_HOME="$D/j" REMODEL_NET_FAULTS="wifi-spiky,seed=22" \
    "$R/tools/capped" "$BIN" "${common[@]}" --join 127.0.0.1:$PORT --name J --no-sound > "$D/join.log" 2>&1 &
jp=$!
trap 'kill $jp 2>/dev/null' EXIT INT TERM
wait $hp; kill $jp 2>/dev/null; wait $jp 2>/dev/null
echo "trim $TRIM: done. Logs in $D"
grep -o "pitch [-+0-9]* to [-+0-9]* cents" "$D/host.log" | sort -t' ' -k2 -n | head -3
