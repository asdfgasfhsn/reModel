#!/usr/bin/env bash
# A new cabinet of each linked racer comes up standing alone from
# `remodel-play --model3 SET`, with no --kept (docs/model3-link.md, 2.3):
# the player, on a private headless sway (tools/headless-sway) with a data
# folder of its own, says it set the cabinet to stand alone, writes the
# kept file in the data folder's model3/SET/, and, for the `scud` and
# `daytona2` sets, that file's settings EEPROM has LINK ID neither MASTER
# nor SLAVE (the `scud` library's byte at 0x1F and its copy at 0x59,
# linked.rs `Roles::Scud`). Until 2026-12-26
# that run kept no file, and a new `scud` came up a linked master at
# `NETWORK BOARD NOT PRESENT`.
#
#   tools/m3-alone-check.sh PLAY ROM [SET...]   (default: scud daytona2)
#
# PLAY is remodel-play (an absolute path), run under tools/capped; the
# frames are few and unpaced (--fast), the stand-alone run itself is the
# player's own (before the window opens).
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
play=${1:?PLAY}
rom=${2:?ROM}
shift 2
sets=("$@")
(( ${#sets[@]} )) || sets=(scud daytona2)
fail=0
for set in "${sets[@]}"; do
    log=$(mktemp "$root/out/scratch/m3-alone-$set-XXXXXX.log")
    # The check runs inside the headless run, where its data folder is.
    if ! tools/headless-sway -t 300 -- bash -c '
        set -e
        "$1/tools/capped" "$2" --model3 "$3" --rom "$4" --no-sound --fast --frames 300
        kept=$XDG_DATA_HOME/remodel/model3/$3/$3.kept
        [[ -s $kept ]] || { echo "no kept file at $kept"; exit 1; }
        case $3 in scud*|dayto*) ;; *) exit 0 ;; esac
        python3 -I - "$kept" <<"PY"
import sys
data = open(sys.argv[1], "rb").read()
at = data.index(b"\neeprom 128\n") + len(b"\neeprom 128\n")
e = data[at:at + 128]
link = (e[0x1f], e[0x1f + 0x3a])
print("kept link id", link)
sys.exit(0 if e[:6] == b"3MESAG" and link[0] == link[1] and link[0] not in (1, 2) else 1)
PY
    ' _ "$root" "$play" "$set" "$rom" > "$log" 2>&1; then
        echo "m3-alone-check: $set FAILED (log $log)"; tail -5 "$log"; fail=1; continue
    fi
    if ! grep -q "new cabinet   setting $set to stand alone" "$log"; then
        echo "m3-alone-check: $set FAILED: not set to stand alone (log $log)"; fail=1; continue
    fi
    echo "m3-alone-check: $set ok ($(grep -o 'kept link id.*' "$log" || echo "kept"))"
    rm -f "$log"
done
exit $fail
