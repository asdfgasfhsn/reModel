#!/bin/bash
# The boot matrix of network link play (`make link-boot-matrix`): real remodel-play players over
# loopback through each link game's boot, under conditions a real session meets.
#
#   usage: tools/link-boot-matrix.sh PLAY_BIN ROM_DIR OUT_DIR [GAME...]
#
# Environment: SCENARIOS (default "a b c d e es f3 f4"), AFTER (seconds to
# run past link ready, default 20; e runs at least E_AFTER, default 30, so that its sharp
# back-down (within 10 s of the calm) is judged; es at least ES_AFTER, default 80, for its 60 s), READY_WAIT (give up on link ready this many seconds after the
# last player started, default 90), JOIN_LATE (b: seconds the joiner starts after the host, 5).
#
# Scenarios (each game, each its own run of 2 to 4 players):
#   a   clean
#   b   the joiner starts JOIN_LATE seconds after the host
#   c   the joiner starts JOIN_LATE seconds before the host (it keeps asking for 30 s)
#   d   the joiner's redraws are 50 ms apart (REMODEL_TEST_REDRAW_MS=50)
#   d5, d8  the same, and each of the joiner's frames costs 5 or 8 ms more (REMODEL_TEST_EMU_MS)
#   db  the joiner's redraws hold its main thread 12 ms each (REMODEL_TEST_BLOCK_MS=12)
#       (d5, d8 and db are not in the default list)
#   e   latency, jitter, loss and stalls on every player's sends until 5 s after the clean
#       run's link ready (REMODEL_NET_FAULTS), then clean; the host's delay profile is sharp
#   es  the same with the host on the smooth profile (--net-delay smooth), run long enough
#       after the faults for its 30 s calm to lower D
#   f3  3 nodes, clean (games that allow 3)
#   f4  4 nodes, clean (games that allow 4)
# Each player runs on its own private headless sway (tools/headless-sway: its own XDG_DATA_HOME,
# never ~/.local/share/remodel), through tools/capped, with --perf-log and `--input coin-start`
# (the game's own coin and start presses); tools/capped's MEMCAP (default 8G) applies to each player
# separately, so up to 4 times that at once. At most 4 players at once (2 pairs). Logs, the
# per-case result.json and boot-matrix-report.md land in OUT_DIR; nothing outside it.
set -uo pipefail
bin=$1 roms=$2 out=$3
shift 3
root=$(cd "$(dirname "$0")/.." && pwd)
games=("$@")
[[ ${#games[@]} -gt 0 ]] || games=(srallyc daytona manxtt indy500 motoraid waverunr sgt24h overrev von stcc skisuprg)
scenarios=${SCENARIOS:-a b c d e es f3 f4}
after=${AFTER:-20}
e_after=${E_AFTER:-30}
es_after=${ES_AFTER:-80}
ready_wait=${READY_WAIT:-90}
join_late=${JOIN_LATE:-5}
mkdir -p "$out"

# The most machines of a game (crates/romset/src/games/link.rs).
max_nodes() {
    case $1 in
    von) echo 2 ;;
    stcc) echo 7 ;;
    daytona) echo 8 ;;
    *) echo 4 ;;
    esac
}

# The players of the run in progress: stopped when the script ends however it ends (an interrupt, an error).
pids=()
cleanup() {
    local p
    for p in "${pids[@]:-}"; do [[ -n $p ]] && stop_player "$p"; done
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# Every process below a pid, deepest first.
descendants() {
    local c
    for c in $(pgrep -P "$1" 2> /dev/null); do
        descendants "$c"
        echo "$c"
    done
}

stop_player() {
    local pid=$1 d
    for d in $(descendants "$pid") "$pid"; do kill -TERM "$d" 2> /dev/null || true; done
}

# run_case GAME SCEN NODES: one run; leaves $out/GAME/SCEN/{p0..pN.log,meta.txt,result.json}.
run_case() {
    local game=$1 scen=$2 nodes=$3
    local dir=$out/$game/$scen port=$((47100 + RANDOM % 800))
    rm -rf "$dir"
    mkdir -p "$dir"
    pids=()
    local starts=() i
    local run_after=$after
    [[ $scen == e ]] && ((run_after < e_after)) && run_after=$e_after
    [[ $scen == es ]] && ((run_after < es_after)) && run_after=$es_after
    local limit=$((ready_wait + run_after + 90))
    local faults= profile=sharp
    [[ $scen == es ]] && profile=smooth
    if [[ $scen == e || $scen == es ]]; then
        local rs=20
        [[ -s $out/$game/ready_s ]] && rs=$(cat "$out/$game/ready_s")
        # one seed, the rough handshake window rs+5 s, then clean
        faults="seed=7;$((rs + 5)):latency=15,jitter=30,loss=2,stall=120,stallevery=4;1:clean"
    fi
    {
        echo "game=$game"
        echo "scenario=$scen"
        echo "nodes=$nodes"
        echo "port=$port"
        echo "faults=$faults"
        echo "after=$run_after"
        echo "profile=$profile"
    } > "$dir/meta.txt"
    local t_start=$SECONDS
    local order=$(seq 0 $((nodes - 1)))
    [[ $scen == c ]] && order="1 0"
    for i in $order; do
        local role=(--host "$port" --net-players "$nodes" --net-delay "$profile")
        ((i > 0)) && role=(--join "127.0.0.1:$port")
        local redraw= f= emu= block=
        [[ $scen == d* && $scen != db && $i -eq 1 ]] && redraw=50
        [[ $scen == d5 && $i -eq 1 ]] && emu=5
        [[ $scen == d8 && $i -eq 1 ]] && emu=8
        [[ $scen == db && $i -eq 1 ]] && block=12
        [[ $scen == e || $scen == es ]] && f=$faults
        if [[ $scen == c ]]; then
            ((i == 0)) && sleep "$join_late" # the joiner has been asking for that long
        elif ((i > 0)); then
            [[ $scen == b ]] && ((i == 1)) && sleep "$join_late"
            ((i == 1)) && [[ $scen != b ]] && sleep 3 # the host's window and listener first
            ((i > 1)) && sleep 1
        fi
        # The log exists before the watch loop below reads it (the background job opens it later).
        : > "$dir/p$i.log"
        REMODEL_TEST_REDRAW_MS=$redraw REMODEL_TEST_EMU_MS=$emu REMODEL_TEST_BLOCK_MS=$block REMODEL_NET_FAULTS=$f \
            "$root/tools/headless-sway" -s -t "$limit" -- "$root/tools/capped" "$bin" \
            --game "$game" --rom "$roms" "${role[@]}" --perf-log --input coin-start \
            > "$dir/p$i.log" 2>&1 &
        pids[i]=$!
        starts[i]=$SECONDS
    done
    local last_start=$SECONDS verdict=
    while :; do
        local all_ready=1 all_done=1 alive=0
        for ((i = 0; i < nodes; i++)); do
            if kill -0 "${pids[$i]}" 2> /dev/null; then alive=1; else
                echo "early_exit_p$i=process ended on its own, see p$i.log" >> "$dir/meta.txt"
                verdict=exited
                break 2
            fi
            local rf lf
            rf=$(sed -n 's/^link  *frame \([0-9]*\): link ready.*/\1/p' "$dir/p$i.log" | head -1)
            if [[ -z $rf ]]; then
                all_ready=0
                all_done=0
                continue
            fi
            lf=$(grep -a "\] net  *frame " "$dir/p$i.log" | tail -1 | sed -n 's/.*net  *frame \([0-9]*\) D.*/\1/p')
            ((${lf:-0} >= rf + run_after * 5752 / 100)) || all_done=0
        done
        ((all_done)) && ((all_ready)) && { verdict=done; break; }
        if ((SECONDS - last_start > ready_wait + run_after + 30)) || { ((!all_ready)) && ((SECONDS - last_start > ready_wait)); }; then
            verdict=timeout
            break
        fi
        sleep 1
    done
    for ((i = 0; i < nodes; i++)); do stop_player "${pids[$i]}"; done
    for ((i = 0; i < nodes; i++)); do wait "${pids[$i]}" 2> /dev/null || true; done
    echo "ended=$verdict" >> "$dir/meta.txt"
    echo "wall_s=$((SECONDS - t_start))" >> "$dir/meta.txt"
    python3 -I "$root/tools/link-boot-matrix.py" case "$dir"
    # The clean run's link ready, as seconds from frame 0, sizes the fault window of scenario e.
    if [[ $scen == a && -s $dir/result.json ]]; then
        python3 -I -c 'import json,sys
r=json.load(open(sys.argv[1]));s=[p["ready_s"] for p in r["players"] if p["ready_s"]]
print(int(max(s))+1 if s else "")' "$dir/result.json" > "$out/$game/ready_s" 2> /dev/null || true
    fi
}

t0=$SECONDS
for game in "${games[@]}"; do
    mkdir -p "$out/$game"
    g0=$SECONDS
    mx=$(max_nodes "$game")
    for scen in $scenarios; do
        case $scen in
        f3) ((mx >= 3)) || { echo "$game $scen: the game takes at most $mx nodes, skipped"; continue; }; run_case "$game" "$scen" 3 ;;
        f4) ((mx >= 4)) || { echo "$game $scen: the game takes at most $mx nodes, skipped"; continue; }; run_case "$game" "$scen" 4 ;;
        *) run_case "$game" "$scen" 2 ;;
        esac
    done
    echo "$game: $((SECONDS - g0)) s"
done
# This run's games and scenarios only: an earlier run's other cases stay in $out.
python3 -I "$root/tools/link-boot-matrix.py" report "$out" --scenarios "$scenarios" "${games[@]}"
rc=$?
echo "link-boot-matrix: $((SECONDS - t0)) s in all"
exit $rc
