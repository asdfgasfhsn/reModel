#!/usr/bin/env bash
# The long frames of a Model 3 set's first and later sessions, without and
# with the JIT's scout (docs/jit.md, "The scout"): the play-through's
# script (tools/m3-playthrough.sh) for FRAMES frames, held to the board's
# 60 frames a second as the player has them (`m3-boot --pace`), the JIT
# translating on the workers as in the player (REMODEL_PPC_JIT_BG), RUNS
# times each way, in turn:
#
#   first        no hot-block list (a set's first session)
#   first+scout  the same with a scout running ahead
#   later        with the list a first session left (unpaced, made once)
#   later+scout  the same with a scout
#
#   tools/m3-hitch.sh SET OUT
#
# Prints, for each run, the frames over a frame's time (16.7 ms of the
# board model's time), the longest and the state hash (the same in
# every run: what is translated when never changes what the game does).
# A run is a minute of the host's time at the default 3,400 frames.
# REMODEL is the CLI (the Makefile's), run under tools/capped.
set -euo pipefail
set_=${1:?SET}
out=${2:?OUT}
frames=${FRAMES:-3400}
runs=${RUNS:-3}
export REMODEL REMODEL_PPC_JIT_BG=1
mkdir -p "$out"
# Each run from the same cabinet: a linked racer's, set to stand alone,
# made afresh each time (the run keeps what it ends with).
play() {
    rm -rf "$out/play"
    FRAMES=$frames PICTURES=0 tools/m3-playthrough.sh "$set_" "$out/play" "$@"
}
# The list a first session leaves, made once.
if [ ! -f "$out/list/hot.txt" ]; then
    rm -rf "$out/list"
    JIT_CACHE="$out/list" play >/dev/null
fi
printf '%-12s %3s %6s %18s  %s\n' way run "over" "longest (frame)" "state hash"
for run in $(seq "$runs"); do
    for way in first first+scout later later+scout; do
        rm -rf "$out/cache"
        mkdir -p "$out/cache"
        [ "${way%+scout}" = later ] && cp "$out/list/hot.txt" "$out/cache/"
        scout=()
        [ "${way#*+}" = scout ] && scout=(--scout)
        JIT_CACHE="$out/cache" play --frame-times 16.7 --pace "${scout[@]}" >"$out/$way.$run.txt"
        line=$(grep '^  frame times' "$out/$way.$run.txt")
        over=$(sed -E 's/^ *frame times +([0-9]+) frames.*/\1/' <<<"$line")
        longest=$(sed -E 's/.*the longest frame ([0-9]+), ([0-9.]+) ms/\2 ms (\1)/' <<<"$line")
        hash=$(sed -nE 's/^ *state hash +//p' "$out/$way.$run.txt")
        printf '%-12s %3s %6s %18s  %s\n' "$way" "$run" "$over" "$longest" "$hash"
    done
done
