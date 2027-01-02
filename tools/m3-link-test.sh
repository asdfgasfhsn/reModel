#!/usr/bin/env bash
# Model 3 link play's checks on two `scud` machines (docs/model3-link.md,
# "Steps 4 and 5: results"), from the set's link play entry
# (crates/romset/src/games/model3_link.rs) through `remodel m3-link-run`:
#
#   1. the cabinets: node 1 kept as the master (a blank cabinet), node 2 set
#      to SLAVE, CAR NUMBER 2 in its test menu and kept;
#   2. a race of two to frame END, saved mid-race at SAVE (the hub and both
#      machines, network boards included), and the same race loaded from the
#      save: both end on the same pair of state hashes;
#   3. the same with the link delay D at 12: the race of two still happens
#      (each machine has the other's car in its slot, both moving), and its
#      save and load end on the same hashes;
#   4. node 2 leaves at SAVE (from the save): node 1 goes on with the link
#      up, its own car moving and the leaver's parked where it left;
#   5. four cabinets, node 1's kept file made node K of 4 by `--roles` (the
#      player's way): a race of four saved and loaded ends on the same four
#      hashes, each node's slots hold the others' cars by number going down
#      (the `scud` library's order), and with node 3 leaving the other three
#      race on;
#   6. version C with four cabinets: `lemans24` (node 1 MASTER, the others
#      SLAVE) and `dirtdvls` (node 1 MASTER, the others SLAVE with MACHINE ID
#      2 to 4), set in their test menus: each node reads a count of 4 and its
#      own number (lemans24 RAM 0x18D2AC, 0x17E538; dirtdvls 0x2257AC,
#      0x2257B0, and 0x2257C0 a good record came);
#   7. version C with 2, 3 and 4 cabinets made from the master's kept file by
#      `--roles`: the same, and each node's own cabinet number;
#   8. the clones whose HUD goes to the edges (`scuda`, `scudplus`,
#      `scudplusa`, `dayto2pe`; docs/model3-link.md, "The clones"): two
#      cabinets each, node 1 a blank cabinet (`dayto2pe`'s with its clock
#      set) and node 2 made from it by `--roles`, a race of two: at its last
#      frame each node is racing, and its slot holds the other's car where
#      that car's own machine has it, that frame (the two in step).
#
# Needs the `scud` ROMs. OUT is a scratch folder (removed at the end unless
# KEEP=1). REMODEL is the CLI (the Makefile's), run under tools/capped.
set -euo pipefail
remodel=${REMODEL:-target/release/remodel}
rom=${ROM:-rom}
out=${OUT:-out/scratch/m3-link-test}
save_at=${SAVE:-4500}
end=${END:-5000}
mkdir -p "$out"
# The Scud Race set of parts 1 to 5 (SCUD=scuda for a `scud.zip` that holds that
# version: the same program but for its own changes, the same RAM).
scud=${SCUD:-scud}
run() { tools/capped "$remodel" --rom "$rom" m3-link-run "$scud" "$@"; }
run_set() { local s=$1; shift; MEMCAP=${MEMCAP4:-12G} tools/capped "$remodel" --rom "$rom" m3-link-run "$s" "$@"; }
fail() { echo "m3-link-test: FAIL: $*"; exit 1; }

# Node 2 to SLAVE and CAR NUMBER 2: a test, 8 services, through LINK ID and
# CAR NUMBER, as docs/model3-link.md's table has them.
slave="300:test*4"
for f in $(seq 400 20 540); do slave="$slave,$f:service*3"; done
slave="$slave,560:test*3,620:service*3,640:test*3,680:service*3,705:test*3"
for f in $(seq 730 20 850); do slave="$slave,$f:service*3"; done
slave="$slave,880:test*3"
for f in 940 960 980 1000; do slave="$slave,$f:service*3"; done
slave="$slave,1030:test*3"
run --frames 1300 --keys1 "$slave" --save-kept "$out/kept" >/dev/null
kept=(--kept0 "$out/kept/node0.kept" --kept1 "$out/kept/node1.kept")

# A coin on each, the beginner's course and the 911, the accelerator held
# from the start, the wheel a little left of the middle (the play-through's).
keys="2450:coin1*4,2600:dial0=40"
for f in 2650 2850 3050 3250 3450; do keys="$keys,$f:dial1=c0,$((f + 20)):dial1=30"; done
keys="$keys,3600:dial1=ff,4000:dial0=60"
common=(--keys "$keys" --dials 80,00,00 "${kept[@]}")
# Each node's own car (position x, speed) and, in its first slot, the other's
# (its index, position x).
watch=c0000160,c0000178,c0000548:b,c0000560
hashes() { sed -n 's/^node \([0-7]\): .*state hash \([0-9a-f]*\)$/\1 \2/p' "$1" | tr '\n' ' '; }
value() { sed -n "s/^frame $2: node $3 .*$4=\([0-9a-f]*\).*/\1/p" "$1"; }

started=$(date +%s)
for d in 1 12; do
    run --frames "$end" --delay $d "${common[@]}" --save-at "$save_at" "$out/d$d.save" \
        --at "$end" --watch "$watch" >"$out/d$d.txt" &
done
wait
for d in 1 12; do
    run --frames "$end" --delay $d "${common[@]}" --load "$out/d$d.save" >"$out/d$d-loaded.txt"
    a=$(hashes "$out/d$d.txt") b=$(hashes "$out/d$d-loaded.txt")
    [ -n "$a" ] && [ "$a" = "$b" ] || fail "D=$d: saved at $save_at and loaded, the hashes are $b, not $a"
    echo "m3-link-test D=$d: saved at frame $save_at and loaded: the same hashes at $end ($a)"
    grep -q "link ready: IDs \[0, 1\], 2 nodes" "$out/d$d.txt" || fail "D=$d: the link never came up"
    for n in 0 1; do
        other=$(value "$out/d$d.txt" "$end" $n c0000548)
        [ "$other" = "0$((1 - n))" ] || fail "D=$d: node $n's slot holds car $other, not the other's"
        speed=$(value "$out/d$d.txt" "$end" $n c0000178)
        # A float above 0.1 (about 20 km/h): its bits above 0x3dcccccd.
        [ $((16#$speed)) -gt $((16#3dcccccd)) ] && [ $((16#$speed)) -lt $((16#7f800000)) ] ||
            fail "D=$d: node $n is not racing at frame $end (speed $speed)"
    done
    echo "m3-link-test D=$d: a race of two at frame $end, each machine with the other's car"
done

# Node 2 leaves at the save's frame: node 1 sees its car parked from then on.
run --frames "$end" "${common[@]}" --load "$out/d1.save" --leave 1:"$save_at" \
    --at "$((save_at + 100)),$end" --watch "$watch" >"$out/leave.txt"
grep -q "^node 0: status 0x2041" "$out/leave.txt" || fail "after the leave node 1's link is down"
a=$(value "$out/leave.txt" "$((save_at + 100))" 0 c0000560) b=$(value "$out/leave.txt" "$end" 0 c0000560)
[ -n "$a" ] && [ "$a" = "$b" ] || fail "the leaver's car moved after it left ($a, then $b)"
a=$(value "$out/leave.txt" "$((save_at + 100))" 0 c0000160) b=$(value "$out/leave.txt" "$end" 0 c0000160)
[ "$a" != "$b" ] || fail "node 1's own car stopped after the other left"
echo "m3-link-test leave: node 2 left at $save_at, node 1 races on with its car parked"

# Four cabinets from node 1's kept file, the roles set as the player sets them.
k4=(--nodes 4 --keys "$keys" --dials 80,00,00 --kept "$out/kept/node0.kept" --roles)
# Each node's own car's index and its three slots' (shared 0x548, 0x948, 0xD48).
watch4=c0000148:b,c0000548:b,c0000948:b,c0000d48:b,c0000160
run_set "$scud" "${k4[@]}" --frames "$end" --save-at "$save_at" "$out/n4.save" --at "$end" --watch "$watch4" >"$out/n4.txt" &
run_set "$scud" "${k4[@]}" --frames "$end" --leave 2:"$save_at" --at "$((save_at + 100)),$end" --watch "$watch4" \
    >"$out/n4-leave.txt" &
wait
run_set "$scud" "${k4[@]}" --frames "$end" --load "$out/n4.save" >"$out/n4-loaded.txt"
a=$(hashes "$out/n4.txt") b=$(hashes "$out/n4-loaded.txt")
[ -n "$a" ] && [ "$a" = "$b" ] || fail "four cabinets: saved at $save_at and loaded, the hashes are $b, not $a"
grep -q "link ready: IDs \[0, 1, 2, 3\], 4 nodes" "$out/n4.txt" || fail "four cabinets: the link never came up"
for n in 0 1 2 3; do
    want=""
    for k in 1 2 3; do want="$want$(printf %02x $(((n + 4 - k) % 4)))"; done
    got=$(value "$out/n4.txt" "$end" $n c0000548)$(value "$out/n4.txt" "$end" $n c0000948)$(value "$out/n4.txt" "$end" $n c0000d48)
    [ "$got" = "$want" ] || fail "four cabinets: node $n's slots hold cars $got, not $want"
done
echo "m3-link-test four: a race of four saved at $save_at and loaded: the same hashes ($a), each node's slots the others' cars"
for n in 0 1 3; do
    a=$(value "$out/n4-leave.txt" "$((save_at + 100))" $n c0000160) b=$(value "$out/n4-leave.txt" "$end" $n c0000160)
    [ -n "$a" ] && [ "$a" != "$b" ] || fail "four cabinets: node $((n + 1)) stopped after node 3 left"
done
grep -q "^node 0: status 0x2081" "$out/n4-leave.txt" || fail "four cabinets: after node 3 left the link is down"
echo "m3-link-test four leave: node 3 left at $save_at, the other three race on"

# The clones, two cabinets each, side by side: node 1 blank (dayto2pe's
# clock set, as tools/m3-link-net-test.sh's), node 2 made from it by --roles.
# Watched: its own car's position x and speed, its slot's position x (scud's
# block 0x400, its car 0x44 on: position 0x60, speed 0x78; daytona2's 0x350,
# position 0x6C, speed 0x7C; docs/model3-link.md, "Steps 4 and 5").
dkeys="1500:coin1*4"
for f in 1700 1900 2100 2300 2500 2700; do dkeys="$dkeys,$f:start1*4"; done
dkeys="$dkeys,3000:dial1=ff"
clone_race() {
    local s=$1 kf=$2 k0=$3 at=$4 keys=$5 w=$6
    run_set "$s" --frames "$kf" ${k0:+--keys0 "$k0"} --save-kept "$out/$s-menu" >"$out/$s-menu.txt" &&
        run_set "$s" --frames 300 --kept "$out/$s-menu/node0.kept" --roles --save-kept "$out/$s" >"$out/$s-kept.txt" &&
        run_set "$s" --frames "$at" --keys "$keys" --dials 80,00,00 --kept0 "$out/$s/node0.kept" \
            --kept1 "$out/$s/node1.kept" --at "$at" --watch "$w" >"$out/$s.txt"
}
# Started here, checked after version C's (which run one at a time beside them).
clones="scuda scudplus scudplusa dayto2pe" clone_pids=()
for s in scuda scudplus scudplusa; do
    clone_race $s 1300 "" "$end" "$keys" c0000160,c0000178,c0000560 &
    clone_pids+=($!)
done
clone_race dayto2pe 3000 "$(for f in 400 440 480 520 560 600; do printf "%s:service*5," $f; done)700:test*5" 4500 "$dkeys" \
    c000016c,c000017c,c00004bc &
clone_pids+=($!)

# Version C, four cabinets set in their test menus: `t` a test, 90 frames to the
# next, `sN` N services 30 apart (docs/model3-link.md, section 5's table).
menu() {
    local at=$1 step key gap n i keys=""
    shift
    for step in "$@"; do
        case $step in t*) key=test gap=90 ;; *) key=service gap=30 ;; esac
        n=${step:1}
        for ((i = 0; i < ${n:-1}; i++)); do keys="$keys${keys:+,}$at:$key*4"; at=$((at + gap)); done
    done
    echo "$keys"
}
version_c() {
    # The count as the game keeps it: lemans24 the board's (nodes less one), dirtdvls the nodes.
    local s=$1 kf=$2 at=$3 count=$4 want=$5 number=$6 good=$7 n v
    shift 7
    run_set "$s" --nodes 4 --frames "$kf" "$@" --save-kept "$out/$s" >"$out/$s-kept.txt" ||
        fail "$s: making the cabinets: $(tail -2 "$out/$s-kept.txt")"
    run_set "$s" --nodes 4 --frames "$at" --kept0 "$out/$s/node0.kept" --kept1 "$out/$s/node1.kept" \
        --kept2 "$out/$s/node2.kept" --kept3 "$out/$s/node3.kept" --at "$at" --watch "$count,$number${good:+,$good}" \
        >"$out/$s.txt" || fail "$s: $(tail -2 "$out/$s.txt")"
    grep -q "link ready: IDs \[0, 1, 2, 3\], 4 nodes" "$out/$s.txt" || fail "$s: the link never came up"
    grep -q "starts the board (as master)" "$out/$s.txt" || fail "$s: no master"
    for n in 0 1 2 3; do
        v=$(value "$out/$s.txt" "$at" $n "${count%:*}")
        [ -n "$v" ] && [ $((16#$v)) = "$want" ] || fail "$s: node $n's count is ${v:-none}, not $want"
        v=$(value "$out/$s.txt" "$at" $n "${number%:*}")
        [ -n "$v" ] && [ $((16#$v)) = $n ] || fail "$s: node $n's number is ${v:-none}"
        [ -z "$good" ] || [ $((16#$(value "$out/$s.txt" "$at" $n "$good"))) = 1 ] || fail "$s: node $n has no good record"
    done
    echo "m3-link-test $s four: link up, each node's count and number ($(hashes "$out/$s.txt"))"
}
# The same with 2, 3 and 4 cabinets made from the menu's master by `--roles` (the player's way:
# COMMUNICATION MODE and the cabinet's number in the record): each node's count and number, and
# its cabinet number as the game has it ($cab: lemans24's CABINET NUMBER, RAM 0x1241, which it
# sends and the others mark its car by; dirtdvls' MACHINE ID less one, RAM 0x123C).
by_roles() {
    local s=$1 at=$2 count=$3 less=$4 number=$5 good=$6 cab=$7 n k v line=""
    for k in 2 3 4; do
        run_set "$s" --nodes $k --frames "$at" --kept "$out/$s/node0.kept" --roles --at "$at" \
            --watch "$count,$number,$cab${good:+,$good}" >"$out/$s-roles$k.txt" || fail "$s roles $k: $(tail -2 "$out/$s-roles$k.txt")"
        grep -q "link ready: IDs \[0, 1.*\], $k nodes" "$out/$s-roles$k.txt" || fail "$s roles $k: the link never came up"
        for ((n = 0; n < k; n++)); do
            v=$(value "$out/$s-roles$k.txt" "$at" $n "${count%:*}")
            [ -n "$v" ] && [ $((16#$v)) = $((k - less)) ] || fail "$s roles $k: node $n's count is ${v:-none}"
            v=$(value "$out/$s-roles$k.txt" "$at" $n "${number%:*}")
            [ -n "$v" ] && [ $((16#$v)) = $n ] || fail "$s roles $k: node $n's number is ${v:-none}"
            v=$(value "$out/$s-roles$k.txt" "$at" $n "${cab%:*}")
            [ -n "$v" ] && [ $((16#$v)) = $n ] || fail "$s roles $k: node $n's cabinet number is ${v:-none}"
            [ -z "$good" ] || [ $((16#$(value "$out/$s-roles$k.txt" "$at" $n "$good"))) = 1 ] ||
                fail "$s roles $k: node $n has no good record"
        done
        line="$line $k: $(hashes "$out/$s-roles$k.txt")"
    done
    echo "m3-link-test $s by roles: each node's count, number and cabinet number ($line)"
}
# lemans24's test menu takes the first test at 300 and opens later: the services from 500.
version_c lemans24 1800 2500 0018d2ac:b 3 0017e538:b "" --keys0 "300:test*4,$(menu 500 s7 t s2 t2 s7 t s4 t)"
by_roles lemans24 2500 0018d2ac:b 1 0017e538:b "" 00001241:b
version_c dirtdvls 2400 3000 002257ac 4 002257b0 002257c0 --keys0 "$(menu 900 t s7 t s7 t3 s3 t s4 t)" \
    --keys1 "$(menu 900 t s7 t s8 t s2 t s4 t)" --keys2 "$(menu 900 t s7 t s8 t2 s2 t s4 t)" \
    --keys3 "$(menu 900 t s7 t s8 t3 s2 t s4 t)"
by_roles dirtdvls 3000 002257ac 0 002257b0 002257c0 0000123c:b
wait "${clone_pids[@]}" || true
for s in $clones; do
    [ -f "$out/$s.txt" ] && grep -q "link ready: IDs \[0, 1\], 2 nodes" "$out/$s.txt" || fail "$s: the link never came up"
    case $s in dayto2pe) at=4500 own=c000016c speed=c000017c slot=c00004bc ;; *) at=$end own=c0000160 speed=c0000178 slot=c0000560 ;; esac
    for n in 0 1; do
        v=$(value "$out/$s.txt" "$at" $n $speed)
        [ -n "$v" ] && [ $((16#$v)) -gt $((16#3dcccccd)) ] && [ $((16#$v)) -lt $((16#7f800000)) ] ||
            fail "$s: node $n is not racing at frame $at (speed ${v:-none})"
        a=$(value "$out/$s.txt" "$at" $n $slot) b=$(value "$out/$s.txt" "$at" $((1 - n)) $own)
        [ -n "$a" ] && [ "$a" = "$b" ] || fail "$s: node $n has the other's car at ${a:-none}, its machine at ${b:-none}"
    done
    echo "m3-link-test $s: a race of two at frame $at, each node with the other's car where it is ($(hashes "$out/$s.txt"))"
done

echo "m3-link-test: ok ($(($(date +%s) - started)) s for the races)"
[ "${KEEP:-0}" = 1 ] || rm -rf "$out"
