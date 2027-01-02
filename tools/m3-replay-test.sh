#!/usr/bin/env bash
# Record and replay of Model 3 sets (docs/replay.md, "Model 3 sets"): the
# player, hidden, records a scripted game, and the recording is replayed
# headless (`remodel replay`) and in the player, every state hash checked.
#
#   race   srally2 from power-on, a race driven by script
#   gun    oceanhuna (a gun game), with a quick save, a load of it and the game
#          started over in the middle: two states kept beside the recording
#   cheat  srally2 from a state saved with a cheat on: the recording holds it
#   wrong  the race's recording with one input byte changed: the replay must
#          say it diverged, and exit 1
#
# The sets side by side, at full speed (--fast). Needs the ROMs and a GPU.
# OUT is a scratch folder (removed at the end unless KEEP=1); the recordings
# are made and deleted there, never the player's own.
set -uo pipefail
remodel=$(realpath "${REMODEL:-target/release/remodel}")
play=$(realpath "${PLAY:-target/release/remodel-play}")
rom=$(realpath "${ROM:-rom}")
mkdir -p "${OUT:=out/scratch/m3-replay-test}"
out=$(realpath "$OUT")
capped=$(realpath tools/capped)
export REMODEL_NO_RUMBLE=1

player() { # DATA LOG ARGS...: the hidden player with a data folder of its own
    local data=$1 log=$2
    shift 2
    mkdir -p "$data"
    [ -f "$data/play-settings.txt" ] || echo "first_look = done" >"$data/play-settings.txt"
    tools/headless-sway -r 1280x720@60Hz -t 170 -- env RECOMPLAUNCHER_DATA="$data" "$capped" "$play" --rom "$rom" "$@" >"$log" 2>&1
}
keys_of() { PRINT_KEYS=1 bash tools/m3-playthrough.sh "$1" "$out/keys" | tail -1; }

one() { # CASE SET ARGS...: record, then replay both ways
    local c=$1 s=$2 d=$out/$1 file
    shift 2
    file=$d/$c.rmrec
    player "$d/data" "$d/record.log" --game "$s" --fast --record "$file" --hash-every 300 "$@" ||
        { echo "m3-replay-test $c: FAIL recording: $(tail -2 "$d/record.log")"; return; }
    [ -s "$file" ] || { echo "m3-replay-test $c: FAIL no recording"; return; }
    "$capped" "$remodel" --rom "$rom" --jit replay "$file" >"$d/headless.log" 2>&1 ||
        { echo "m3-replay-test $c: FAIL headless: $(tail -2 "$d/headless.log")"; return; }
    player "$d/data-live" "$d/live.log" --fast --replay "$file" ||
        { echo "m3-replay-test $c: FAIL in the player: $(grep replay "$d/live.log" | tail -2)"; return; }
    grep -q 'result ok' "$d/live.log" || { echo "m3-replay-test $c: FAIL the player said no result"; return; }
    echo "m3-replay-test $c: ok ($s: $(sed -n 's/^frames *//p' "$d/headless.log") frames, $(sed -n 's/^hashes *//p' "$d/headless.log"), $(grep -c '^l ' "$file") loads, $(grep -c '^e .*cheat' "$file") cheats; the same in the player)"
}

race() {
    one race srally2 --frames "${FRAMES:-4200}" --keys "$(keys_of srally2)"
    # One byte of a dial, from the race on.
    local d=$out/race line
    line=$(grep -n '^i 3[0-9][0-9][0-9] ' "$d/race.rmrec" | head -1 | cut -d: -f1)
    [ -n "$line" ] || { echo "m3-replay-test wrong: FAIL no input to change"; return; }
    awk -v n="$line" 'NR == n { $8 = ($8 == "20" ? "e0" : "20") } { print }' "$d/race.rmrec" >"$d/wrong.rmrec"
    if "$capped" "$remodel" --rom "$rom" --jit replay "$d/wrong.rmrec" >"$d/wrong.log" 2>&1; then
        echo "m3-replay-test wrong: FAIL a changed input was not seen"
    elif grep -q diverged "$d/wrong.log"; then
        echo "m3-replay-test wrong: ok ($(sed -n 's/^result *//p' "$d/wrong.log"))"
    else
        echo "m3-replay-test wrong: FAIL $(tail -1 "$d/wrong.log")"
    fi
}
gun() {
    # Whichever version the zip holds.
    local set_=${GUN:-oceanhuna}
    one gun "$set_" --frames 2600 --quick-save-at 1800 --quick-load-at 2200 --reset-at 2500 --keys "$(keys_of oceanhun)"
    grep -q '^l ' "$out/gun/gun.rmrec" || echo "m3-replay-test gun: FAIL no state loaded in it"
}
cheat() {
    local name=${CHEAT:-hold-clock} d=$out/cheat
    player "$d/data" "$d/first.log" --game srally2 --fast --frames 3100 --cheats "$name" --quick-save-at 3000 --keys "$(keys_of srally2)" ||
        { echo "m3-replay-test cheat: FAIL the first run: $(tail -2 "$d/first.log")"; return; }
    one cheat srally2 --frames 4200 --load-state "$d/data/model3/srally2/saves/quick.save" --keys "$(keys_of srally2)"
    grep -q "^e .*cheat $name=on" "$d/cheat.rmrec" || echo "m3-replay-test cheat: FAIL the recording does not hold $name"
}

started=$(date +%s)
cases=${CASES:-race gun cheat}
for c in $cases; do
    rm -rf "${out:?}/$c"
    mkdir -p "$out/$c"
    $c >"$out/$c.result" 2>&1 &
done
wait
fail=0
for c in $cases; do
    cat "$out/$c.result"
    if grep -q FAIL "$out/$c.result" || ! grep -q ": ok (" "$out/$c.result"; then fail=1; fi
done
if [ $fail = 0 ]; then
    echo "m3-replay-test: ok ($(($(date +%s) - started)) s)"
    [ "${KEEP:-0}" = 1 ] || rm -rf "${out:?}"
else
    echo "m3-replay-test: FAILED (logs in $out)"
fi
exit $fail
