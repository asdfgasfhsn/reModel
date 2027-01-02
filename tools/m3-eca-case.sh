#!/bin/bash
# `eca`'s first case driven from a coin to the hospital by a fixed script
# (docs/games/eca.md, "Play-through"): the keys in tools/m3-eca-case.keys,
# with the hold-health cheat held from power-on so the script's crashes do
# not lose the patient. Prints the distance to the hospital (0 on arrival),
# the case's gate (6 while a case is driven) and the health word at frames,
# and writes pictures of the arrival and the score to OUT.
#
#   tools/m3-eca-case.sh OUT
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?OUT}
remodel=${REMODEL:-target/release/remodel}
rom=${ROM:-rom}
mkdir -p "$out"
keys=$(grep -v '^#' tools/m3-eca-case.keys | tr -d ' \n')
tools/capped "$remodel" --rom "$rom" m3-ram eca show --keys "$keys" --poke hold-health@0- \
    --at 4300,6000,7000,8000,9000,9400,9700 --shots 9400,9500,9900,10100 --shot-dir "$out" \
    0x3b44c8:l 0x2ac0c8:l 0x2ac120:l
