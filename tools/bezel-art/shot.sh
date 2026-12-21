#!/bin/sh
# One still of a frame in the player, run under tools/headless-sway by sheet.py
# (its own data folder: XDG_DATA_HOME is set, and there is no out/ here).
#
#   shot.sh FRAMEDIR PLAY ROM GAME WxH OUT.png FRAMES [INPUT]
#
# Copies FRAMEDIR's files into the data folder's bezels/, runs the game for
# FRAMES frames (with INPUT, a script such as coin-start, if given) and shoots
# the last one at WxH with the frame and the edge glow on (the 4:3 picture, or SHOT_ASPECT's). Absolute paths.
set -eu
framedir=$1 play=$2 rom=$3 game=$4 size=$5 out=$6 frames=$7 input=${8:-}
mkdir -p "$XDG_DATA_HOME/remodel/bezels"
rm -f "$XDG_DATA_HOME/remodel/bezels/"*
cp "$framedir"/* "$XDG_DATA_HOME/remodel/bezels/"
unset DISPLAY HYPRLAND_INSTANCE_SIGNATURE
exec "$(dirname "$0")/../capped" "$play" --rom "$rom" --game "$game" --no-splash --no-sound \
    --fast --frames "$frames" ${input:+--input "$input"} --aspect "${SHOT_ASPECT:-4:3}" --edge-glow on \
    --shot "$out" --shot-size "$size"
