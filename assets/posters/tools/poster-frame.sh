#!/bin/sh
# poster-frame.sh GAME SECS [OUT.png] : one frame of a game after SECS seconds, taken unseen and unheard, to look at before
# writing its poster. Run from the repository root after `make release`. The frame is for your eyes only: it holds the game's
# own picture (PLAY=another build of remodel-play), so it stays in out/ and is never copied into a poster, a prompt or a commit.
# The player runs on a private headless sway (no window), memory-capped, with no sound and no gamepads. GAME is a Model 2 game
# or a Model 3 set, by the same `--game`: a Model 3 set (its zip in rom/model3/) is shot as its window's picture, the
# headless output's 960x720, since --shot-size is the Model 2 renderer's. ARGS adds player options, for a game whose attract mode
# never plays: a Model 3 set's coin and start by --keys (tools/m3-playthrough.sh has each set's), a Model 2 game's by --input.
set -e
[ $# -ge 2 ] || { echo "usage: assets/posters/tools/poster-frame.sh GAME SECS [OUT.png]" >&2; exit 2; }
g="$1"; s="$2"; out="${3:-out/posters/frames/$g-$s.png}"; mkdir -p "$(dirname "$out")"
out="$(cd "$(dirname "$out")" && pwd)/$(basename "$out")"
size="--shot-size 960x720"
[ -e "rom/model3/$g.zip" ] && [ ! -e "rom/$g.zip" ] && size=""
# shellcheck disable=SC2086 # $size and $ARGS are words or none
PIPEWIRE_REMOTE=none PULSE_SERVER=none REMODEL_NO_RUMBLE=1 tools/lock render -- tools/headless-sway -r 960x720@60Hz -t $((s + 60)) -- \
  "$PWD/tools/capped" "${PLAY:-$PWD/target/release/remodel-play}" --rom "$PWD/rom" --game "$g" --bezel off --no-splash --no-sound \
  $size $ARGS --shot "$out" --seconds "$s"
echo "$out"
