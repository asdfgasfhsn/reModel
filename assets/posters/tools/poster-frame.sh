#!/bin/sh
# poster-frame.sh GAME SECS [OUT.png] : one frame of a game after SECS seconds, taken unseen and unheard, to look at before
# writing its poster. Run from the repository root after `make release`. The frame is for your eyes only: it holds the game's
# own picture (PLAY=another build of remodel-play), so it stays in out/ and is never copied into a poster, a prompt or a commit.
# The player runs on a private headless sway (no window), memory-capped, with no sound and no gamepads.
set -e
[ $# -ge 2 ] || { echo "usage: assets/posters/tools/poster-frame.sh GAME SECS [OUT.png]" >&2; exit 2; }
g="$1"; s="$2"; out="${3:-out/posters/frames/$g-$s.png}"; mkdir -p "$(dirname "$out")"
out="$(cd "$(dirname "$out")" && pwd)/$(basename "$out")"
PIPEWIRE_REMOTE=none PULSE_SERVER=none REMODEL_NO_RUMBLE=1 tools/lock render -- tools/headless-sway -r 960x720 -t $((s + 60)) -- \
  "$PWD/tools/capped" "${PLAY:-$PWD/target/release/remodel-play}" --rom "$PWD/rom" --game "$g" --bezel off --no-splash --no-sound \
  --shot-size 960x720 --shot "$out" --seconds "$s"
echo "$out"
