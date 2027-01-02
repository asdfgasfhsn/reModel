#!/usr/bin/env bash
# Model 3 network link play over loopback, two processes per case
# (docs/model3-link.md, "Network, headless"), through `remodel m3-link-net`,
# which carries the network boards' blocks by the session Model 2's
# `link-net` uses. For each set of SETS (default: scud daytona2 srally2
# harley spikeout lemans24 dirtdvls; the clones scuda scudplus scudplusa
# dayto2pe harleya harleyb spikeofe dirtdvlsa dirtdvlsg dirtdvlsj too, from their
# parents' keys), the sets side by side:
#
#   kept     the cabinets, set up in their test menus through `m3-link-run`
#            (the keys of the player's `m3::linked::role`, docs/model3-link.md's
#            "Step 3" table): node 1 MASTER, node 2 SLAVE (car or cabinet 2);
#            a clone's, lemans24's and dirtdvls' node 2 is node 1's cabinet
#            made node 2 by `--roles`;
#   clean    a host and a joiner at delay D, a coin and a start on each and
#            the accelerator (the fight's buttons in `spikeout`) to the set's
#            last frame: each process's state hash equals `m3-link-run`'s for
#            its node with the same keys, kept files and D, and the link came up;
#
# and with more cabinets (NODES, default "3 4"):
#
#   nodesN   N cabinets, node 1's kept file made node K of N by `m3-link-run
#            --roles` (the player's way: the game's own role and car number
#            bytes), a host and N - 1 joiners at delay D, the same race: each
#            process's hash equals `m3-link-run --nodes N`'s for its node, and
#            the link came up with N nodes;
#
# and for every set:
#
#   free     in `m3-link-run`, the race with a start press for each coin, the
#            cabinets on free play (`--free-play`, as the player puts a linked
#            session's) and as they were: the hashes differ (with no coin in,
#            only free play starts a race);
#
# and for `scud` also:
#
#   faults   the same with 5% loss, 2% duplication, 30 ms jitter and 5 ms added
#            latency on both sides: the same hashes;
#   leave    the joiner says goodbye at frame LEAVE, mid-race: the host runs on
#            to END and ends on `m3-link-run --leave 1:F`'s hash for node 1, F
#            the drop frame it logged.
#
# Needs the ROMs. OUT is a scratch folder (removed at the end unless KEEP=1).
# REMODEL is the CLI (the Makefile's), run under tools/capped.
set -uo pipefail
remodel=${REMODEL:-target/release/remodel}
rom=${ROM:-rom}
out=${OUT:-out/scratch/m3-link-net-test}
sets=${SETS:-scud daytona2 srally2 harley spikeout lemans24 dirtdvls}
node_counts=${NODES-3 4}
leave=${LEAVE:-4500}
d=${D:-3}
mkdir -p "$out"
base=$((47100 + RANDOM % 1500))
link_run() { local s=$1; shift; tools/capped "$remodel" --rom "$rom" m3-link-run "$s" "$@"; }
net() { local s=$1; shift; tools/capped "$remodel" --rom "$rom" m3-link-net "$s" "$@"; }
hash_of() { sed -n "s/^node $2: .*state hash \([0-9a-f]*\)$/\1/p" "$1"; }

# $4 presses of $1 from frame $2, $3 frames apart, each held $5 frames.
presses() {
    local k out=""
    for ((k = 0; k < $4; k++)); do out="$out${out:+,}$(($2 + k * $3)):$1*$5"; done
    echo "$out"
}
# A test menu's keys as docs/model3-link.md writes them, from frame $1: `t` a
# test (held 4 frames) and 90 frames to the next, `sN` N services 30 apart.
menu() {
    local at=$1 step key gap n i out=""
    shift
    for step in "$@"; do
        case $step in t*) key=test gap=90 ;; *) key=service gap=30 ;; esac
        n=${step:1}
        for ((i = 0; i < ${n:-1}; i++)); do out="$out${out:+,}$at:$key*4"; at=$((at + gap)); done
    done
    echo "$out"
}

# Set $1's cabinets' keys (k0, k1) and the frame they are kept at (kf), its
# race's keys and last frame (end): the callers' variables. A clone (scuda,
# scudplus, scudplusa, dayto2pe, harleya, harleyb, spikeofe, the dirtdvls sets) has its
# parent's keys, but its node 2 is node 1's cabinet made SLAVE by `--roles`
# (clone=1): its menus may have other lines (scudplus' MULTI DISPLAY). So are
# lemans24's and dirtdvls' (their CABINET NUMBER and MACHINE ID set by
# `--roles` as the player sets them).
setup() {
    local i f w b
    clone=0
    case $1 in
    scuda | scudplus | scudplusa) setup scud && clone=1 ;;
    dayto2pe) setup daytona2 && clone=1 ;;
    harleya | harleyb) setup harley && clone=1 ;;
    spikeofe) setup spikeout && clone=1 ;;
    dirtdvlsa | dirtdvlsg | dirtdvlsj) setup dirtdvls ;;
    lemans24)
        # COMMUNICATION MODE twice (SLAVE, NO LINK, MASTER); the menu opens late, the services from 500.
        k0="300:test*4,$(menu 500 s7 t s2 t2 s7 t s4 t)" kf=1800 end=6000 clone=1
        keys="2400:coin1*4,2500:coin1*4,$(presses start1 2700 200 4 4),4300:dial1=ff"
        ;;
    dirtdvls)
        # COMMUNICATION MODE three times (SLAVE, SATELLITE, NO LINK, MASTER).
        k0=$(menu 900 t s7 t s7 t3 s3 t s4 t) kf=2400 end=6000 clone=1
        keys="4000:coin1*4,4100:coin1*4,$(presses start1 4300 200 3 4),5000:dial1=ff"
        ;;
    scud)
        k0="" kf=1300 end=${END:-5000}
        # LINK ID SLAVE, CAR NUMBER 2.
        k1="300:test*4,$(presses service 400 20 8 3),560:test*3,620:service*3,640:test*3,680:service*3,705:test*3"
        k1="$k1,$(presses service 730 20 7 3),880:test*3,$(presses service 940 20 4 3),1030:test*3"
        # A coin on each, the beginner's course and the 911, the accelerator held from the start,
        # the wheel a little left of the middle (tools/m3-link-test.sh's).
        keys="2450:coin1*4,2600:dial0=40"
        for f in 2650 2850 3050 3250 3450; do keys="$keys,$f:dial1=c0,$((f + 20)):dial1=30"; done
        keys="$keys,3600:dial1=ff,4000:dial0=60"
        ;;
    daytona2)
        # The clock a new cabinet asks for; then LINK ID once (SLAVE) and CAR NUMBER 2.
        k0="$(presses service 400 40 6 5),700:test*5" kf=3000 end=4500
        k1="$(presses service 400 40 6 5),700:test*5,1400:test*5,$(presses service 1500 30 8 5)"
        k1="$k1,1800:test*5,1900:service*5,1990:test*5,2080:service*5,2170:test*5"
        k1="$k1,$(presses service 2260 30 3 5),2530:test*5,$(presses service 2620 30 5 5),2800:test*5"
        keys="1500:coin1*4"
        for f in 1700 1900 2100 2300 2500 2700; do keys="$keys,$f:start1*4"; done
        keys="$keys,3000:dial1=ff"
        ;;
    srally2)
        # LINK TYPE MASTER (CAR 1), SLAVE (CAR 2).
        k0=$(menu 900 t s9 t s9 t s t s3 t) k1=$(menu 900 t s9 t s9 t2 s t s3 t) kf=2400 end=4000
        keys="1250:coin1*4,1400:start1*4"
        for f in $(seq 1500 150 2550); do keys="$keys,$f:dial1=ff,$((f + 20)):dial1=00"; done
        keys="$keys,2720:dial1=ff"
        w=(60 80 a0 80) i=0
        for f in $(seq 2900 90 4000); do keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1)); done
        ;;
    harley)
        # NETWORK, PRIVILEGE MODE MASTER, SLAVE.
        k0=$(menu 900 t s9 t s t s3 t s5 t) k1=$(menu 900 t s9 t s t s t s2 t s5 t) kf=2400 end=3800
        keys="600:coin1*4,640:coin1*4,800:start1*4,3300:dial1=ff"
        w=(a0 80 60 80) i=0
        for f in $(seq 3590 120 3800); do keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1)); done
        ;;
    spikeout)
        # COMM ID MASTER, SLAVE.
        k0=$(menu 1000 t s8 t s3 t s2 t s5 t) k1=$(menu 1000 t s8 t s3 t2 s2 t s5 t) kf=2400 end=3000
        keys="1300:coin1*4,1400:start1*4,1600:start1*4,1800:start1*4"
        # Beat, beat, charge, jump, beat with the stick right, every 20 frames.
        b=(c0 c0 c1 c3 c0+c6 c0+c5) i=0
        for f in $(seq 2000 20 3000); do keys="$keys,$f:${b[i % 6]}*5"; i=$((i + 1)); done
        ;;
    *) return 1 ;;
    esac
}

# A host (node 0) on port $1 and a joiner (node 1) of case $2; $3 both's extra
# options, $4 the joiner's (one_set's set, folder, keys and last frame).
pair() {
    local port=$1 tag=$2 both=$3 jx=${4:-}
    net "$s" --host $port --nodes 2 --delay $d --frames "$end" --keys "$keys" --dials 80,00,00 \
        --kept "$dir/kept/node0.kept" --name Ann $both >"$dir/$tag-h.log" 2>"$dir/$tag-h.err" &
    local h=$!
    sleep 1
    net "$s" --join 127.0.0.1:$port --frames "$end" --keys "$keys" --dials 80,00,00 \
        --kept "$dir/kept/node1.kept" --name Bob $both $jx >"$dir/$tag-j.log" 2>"$dir/$tag-j.err" &
    local j=$!
    wait $h; echo $? >"$dir/$tag-h.rc"
    wait $j; echo $? >"$dir/$tag-j.rc"
}

# N ($2) cabinets on port $1, case nodesN: a host (node 0) and N - 1 joiners, each
# with its own kept file from $dir/keptN (one_set's set, folder, keys and last frame).
group() {
    local port=$1 n=$2 tag=nodes$2 i pids=()
    net "$s" --host $port --nodes $n --delay $d --frames "$end" --keys "$keys" --dials 80,00,00 \
        --kept "$dir/kept$n/node0.kept" --name N0 >"$dir/$tag-0.log" 2>"$dir/$tag-0.err" &
    pids+=($!)
    # One at a time: the host numbers the joiners as they come, so each waits
    # until the host's lobby has the one before it (a fixed second was not
    # enough with every set running at once: N3 came before N2).
    local lobby="lobby: N0" t
    for ((i = 1; i < n; i++)); do
        sleep 1
        net "$s" --join 127.0.0.1:$port --frames "$end" --keys "$keys" --dials 80,00,00 \
            --kept "$dir/kept$n/node$i.kept" --name N$i >"$dir/$tag-$i.log" 2>"$dir/$tag-$i.err" &
        pids+=($!)
        lobby="$lobby, N$i"
        for ((t = 0; t < 600; t++)); do
            grep -q "$lobby\$" "$dir/$tag-0.log" 2>/dev/null && break
            sleep 0.1
        done
    done
    for ((i = 0; i < n; i++)); do
        wait ${pids[i]}
        echo $? >"$dir/$tag-$i.rc"
    done
}

# Set $1's N-cabinet cases (node_counts), in folder $2, from port $3: their kept
# files made from node 1's, the runs, a line each.
more_nodes() {
    local s=$1 dir=$2 port=$3 n i kepts ref got rc detail
    for n in $node_counts; do
        link_run "$s" --nodes $n --frames 300 --kept "$dir/kept/node0.kept" --roles --save-kept "$dir/kept$n" \
            >"$dir/kept$n.log" 2>&1 || { echo "m3-link-net-test $s nodes$n: FAIL making the kept files: $(tail -2 "$dir/kept$n.log")"; continue; }
        kepts=()
        for ((i = 0; i < n; i++)); do kepts+=(--kept$i "$dir/kept$n/node$i.kept"); done
        MEMCAP=$((2 * n + 4))G link_run "$s" --nodes $n --frames "$end" --delay $d --keys "$keys" --dials 80,00,00 "${kepts[@]}" \
            >"$dir/ref$n.log" 2>&1 &
        group $((port + n)) $n
        wait
    done
    for n in $node_counts; do
        [ -f "$dir/ref$n.log" ] || continue
        detail=""
        for ((i = 0; i < n; i++)); do
            ref=$(hash_of "$dir/ref$n.log" $i) got=$(hash_of "$dir/nodes$n-$i.log" $i) rc=$(cat "$dir/nodes$n-$i.rc")
            if [ "$rc" != 0 ] || [ -z "$got" ] || [ "$got" != "$ref" ]; then
                echo "m3-link-net-test $s nodes$n: FAIL node $i: exit $rc, hash ${got:-none}, m3-link-run's ${ref:-none} ($(head -2 "$dir/nodes$n-$i.err"))"
                continue 2
            fi
            detail="$detail $got"
        done
        grep -q "link ready: IDs \[0, 1, 2.*\], $n nodes" "$dir/nodes$n-0.log" ||
            { echo "m3-link-net-test $s nodes$n: FAIL the link never came up with $n nodes"; continue; }
        echo "m3-link-net-test $s nodes$n: ok ($n processes, D=$d, frame $end:$detail = m3-link-run --nodes $n's)"
    done
}

# Set $1's cases, in folder $2, from port $3: a line each, FAIL in a failing one's.
one_set() {
    local s=$1 dir=$2 port=$3 k0 k1 kf end keys clone cases=clean
    setup "$s" || { echo "m3-link-net-test $s: FAIL no keys for it"; return; }
    mkdir -p "$dir"
    if [ $clone = 1 ]; then
        link_run "$s" --frames "$kf" ${k0:+--keys0 "$k0"} --save-kept "$dir/kept-menu" >"$dir/kept-menu.log" 2>&1 &&
            link_run "$s" --frames 300 --kept "$dir/kept-menu/node0.kept" --roles --save-kept "$dir/kept" >"$dir/kept.log" 2>&1
    else
        link_run "$s" --frames "$kf" ${k0:+--keys0 "$k0"} --keys1 "$k1" --save-kept "$dir/kept" >"$dir/kept.log" 2>&1
    fi ||
        { echo "m3-link-net-test $s: FAIL making the kept files: $(tail -3 "$dir/kept.log")"; return; }
    link_run "$s" --frames "$end" --delay $d --keys "$keys" --dials 80,00,00 \
        --kept0 "$dir/kept/node0.kept" --kept1 "$dir/kept/node1.kept" >"$dir/ref.log" 2>&1 &
    pair $port clean "" &
    if [ "$s" = scud ]; then
        cases="clean faults"
        pair $((port + 1)) faults "--loss 5 --dup 2 --jitter 30 --latency 5 --seed 11" &
        pair $((port + 2)) leave "--hash-every 500" "--leave-at $leave" &
    fi
    wait

    local c side sx node ref got rc detail f
    for c in $cases; do
        detail=""
        for side in h:0 j:1; do
            sx=${side%:*} node=${side#*:}
            ref=$(hash_of "$dir/ref.log" $node) got=$(hash_of "$dir/$c-$sx.log" $node)
            rc=$(cat "$dir/$c-$sx.rc")
            if [ "$rc" != 0 ] || [ -z "$got" ] || [ "$got" != "$ref" ]; then
                echo "m3-link-net-test $s $c: FAIL node $node: exit $rc, hash ${got:-none}, m3-link-run's ${ref:-none} ($(head -2 "$dir/$c-$sx.err"))"
                continue 2
            fi
            detail="$detail node $node $got"
        done
        grep -q "link ready: IDs \[0, 1\], 2 nodes" "$dir/$c-h.log" ||
            { echo "m3-link-net-test $s $c: FAIL the link never came up"; continue; }
        echo "m3-link-net-test $s $c: ok (D=$d, frame $end:$detail = m3-link-run's; $(grep -h "^m3-link-net   sent" "$dir/$c-h.log" | sed 's/.*\(dropped by fault injection [0-9]*\).*\(state checks passed [0-9]*\).*/\1, \2/'))"
    done
    more_nodes "$s" "$dir" "$port"
    for c in free paid; do
        link_run "$s" --frames "$end" --delay $d --keys "${keys//coin1/start1}" --dials 80,00,00 $([ $c = free ] && echo --free-play) \
            --kept0 "$dir/kept/node0.kept" --kept1 "$dir/kept/node1.kept" >"$dir/$c.log" 2>&1 &
    done
    wait
    got=$(hash_of "$dir/free.log" 0) ref=$(hash_of "$dir/paid.log" 0)
    if [ -n "$got" ] && [ -n "$ref" ] && [ "$got" != "$ref" ]; then
        echo "m3-link-net-test $s free: ok (no coins: node 0 $got on free play, $ref without)"
    else
        echo "m3-link-net-test $s free: FAIL node 0 ${got:-none} on free play, ${ref:-none} without ($(tail -1 "$dir/free.log"))"
    fi
    [ "$s" = scud ] || return

    f=$(sed -n 's/^m3-link-net *drop frame of Bob: \([0-9]*\) .*/\1/p' "$dir/leave-h.log")
    rc=$(cat "$dir/leave-h.rc")
    if [ "$rc" != 0 ] || [ -z "$f" ]; then
        echo "m3-link-net-test $s leave: FAIL the host: exit $rc, drop frame '${f}' ($(head -2 "$dir/leave-h.err"))"
    elif ! grep -q "^frame $end: state hash" "$dir/leave-h.log"; then
        echo "m3-link-net-test $s leave: FAIL the host did not run to frame $end"
    else
        link_run "$s" --frames "$end" --delay $d --keys "$keys" --dials 80,00,00 \
            --kept0 "$dir/kept/node0.kept" --kept1 "$dir/kept/node1.kept" --leave 1:"$f" >"$dir/leave-ref.log" 2>&1
        ref=$(hash_of "$dir/leave-ref.log" 0) got=$(hash_of "$dir/leave-h.log" 0)
        if [ -n "$got" ] && [ "$got" = "$ref" ]; then
            echo "m3-link-net-test $s leave: ok (Bob left at $leave, drop frame $f; node 0 ran on to $end: $got = m3-link-run --leave 1:$f's)"
        else
            echo "m3-link-net-test $s leave: FAIL node 0's hash ${got:-none}, m3-link-run --leave 1:$f's $ref"
        fi
    fi
}

started=$(date +%s)
n=0
for s in $sets; do
    rm -rf "${out:?}/$s"
    one_set "$s" "$out/$s" $((base + 10 * n)) >"$out/$s.result" &
    n=$((n + 1))
done
wait
fail=0
for s in $sets; do
    cat "$out/$s.result"
    if grep -q FAIL "$out/$s.result" || ! grep -q ": ok (" "$out/$s.result"; then fail=1; fi
done

if [ $fail = 0 ]; then
    echo "m3-link-net-test: ok ($sets: $(($(date +%s) - started)) s)"
    [ "${KEEP:-0}" = 1 ] || rm -rf "$out"
else
    echo "m3-link-net-test: FAILED (logs in $out)"
fi
exit $fail
