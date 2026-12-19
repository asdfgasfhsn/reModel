#!/bin/bash
# Networked link play over loopback, two processes per case (`make link-net-test`).
#
#   usage: tools/link-net-test.sh REMODEL ROM_DIR OUT_DIR [GAME...]
#
# For each game (srallyc, daytona, manxtt, indy500, motoraid, waverunr, sgt24h, overrev, von, stcc, skisuprg by default), with the game's scripted race:
#   clean       a host and a joiner at delay D: each process's state hash must
#               equal `remodel link-run`'s for its node with the same D
#   faults      the same with 5% loss, 5% duplication, 50 ms jitter and 5 ms
#               added latency on both sides: the same hashes, no desync, only stalls
#   drop2-*     two hosts, mid-race: the joiner says goodbye (polite), the joiner is
#               killed (SIGKILL: the host notices after the 2 s timeout), the host
#               leaves (the joiner is the master's board no more): the one left keeps
#               running to the last frame ("racing on alone"), its state hash equal to
#               `link-run --leave NODE:F` for the drop frame F it logged
#   drop3-*     three hosts, one leaves (politely, or killed with its newest records held
#               back from one survivor so the other must relay them): both survivors run
#               to the end, agree F, and end on `link-run --nodes 3 --leave NODE:F`'s hashes
#   wifi-*      the same under Wi-Fi-like faults (burst loss, reordering, stalls: preset `wifi-busy` against `wifi-spiky`,
#               and a bad stretch every 6 s against `wifi-bad` with stalls): the same hashes
#   delay-*     the delay D changes mid-session (a scripted plan on the host, and the adaptive rule on a link
#               paced at the arcade rate on the player's pacer, `--realtime`): every host's state hash equals
#               `link-run --delay-at` with the schedule the hosts logged; on a clean link the adaptive D does not
#               move, busy machine or not (a host's own late frames cancel out of the lateness D follows); with
#               Wi-Fi-like faults it rises, and stays within the profile's ceiling (sharp, the default: 5;
#               smooth: 8, delay-adaptive-wifi-smooth)
#   dropN-change  a player leaves with a change in flight (and the announcer leaves right after announcing)
#   discover    a named host is found by `link-net --browse` over mDNS (the TXT record: name, game,
#               players, version, ROM hash, delay), then joined by a named player; the
#               names are in both logs (skipped with a message where multicast is unavailable)
#   settings    the joiner's settings differ by a byte: the host refuses to start
#   hostbase    every game with a settings store (daytona and its variants, von, stcc with its role byte's other bits, COUNTRY, and the EEPROM
#               games): the host reads a settings file (the default record with one byte
#               changed, written by `link-net --write-settings`) with --eeprom, and the joiner's state hash
#               equals link-run's from the same file and differs from the defaults'; a damaged copy is refused
#               (hostbase-refused) and with --fallback ends on the defaults' hashes with the log line
#               (hostbase-fallback); sgt24h also feeds a file its own test menu saved, whose byte sum is stale
#               (the game keeps such a record, so it is used: hostbase-menu)
#   desync      a record received for frame 1200 is damaged: both hosts report
#               the frame and the hashes
# ONLY="delay-adaptive-clean drop2-kill" (names as in the lines above and the output) runs just those cases.
# Everything is on 127.0.0.1; scratch output stays under OUT_DIR.
set -u
BIN=$1; ROM=$2; OUT=$3; shift 3
GAMES=${*:-srallyc daytona manxtt indy500 motoraid waverunr sgt24h overrev von stcc skisuprg}
mkdir -p "$OUT"
fail=0
base=$((47100 + RANDOM % 1500))
n=0

want() { [ -z "${ONLY:-}" ] && return 0; case " $ONLY " in *" ${1##*/} "*) return 0 ;; esac; return 1; }
hashes() { sed -n 's/^node \([0-9]*\) *state hash \([0-9a-f]*\) .*/\1 \2/p' "$1"; }
ok() { echo "link-net-test $1: ok${2:+ ($2)}"; }
bad() { echo "link-net-test $1: FAIL ${2:-}"; fail=1; }
sched_of() { sed -n 's/^link-net      delay schedule (for link-run --delay-at): //p' "$1"; }
stat() { grep -h "link-net      stalls\|link-net      sent" "$1" | sed 's/^link-net      //'; }

# Run host and joiner; $1 = case tag, $2 = common args, $3 = host extras, $4 = joiner extras
pair() {
	local tag=$1 common=$2 hx=$3 jx=$4
	n=$((n + 1)); port=$((base + n))
	"${BIN_RUN[@]}" --out "$OUT/$tag-h" $INPUT_ARGS link-net --host $port --nodes 2 --name Alex $common $hx >"$OUT/$tag-h.log" 2>"$OUT/$tag-h.err" &
	HPID=$!
	sleep 1.5
	[ -z "${MID:-}" ] || eval "$MID"
	"${BIN_RUN[@]}" --out "$OUT/$tag-j" $INPUT_ARGS link-net --join 127.0.0.1:$port --name Sam $common $jx >"$OUT/$tag-j.log" 2>"$OUT/$tag-j.err" &
	JPID=$!
}

# Players leaving mid-race. $1 case tag, $2 hosts, $3 the host that leaves (0 is the master's),
# $4 quit (says goodbye at frame LEAVE_AT) or kill (SIGKILL once its log shows frame LEAVE_AT).
# The survivors run to FRAMES_DROP and log the drop frame F they agreed; `link-run --leave NODE:F`
# with the same inputs must give each survivor's hash. A kill with 3 hosts also holds the
# leaver's records from LEAVE_AT - 3 back from host 1 (--starve), so host 1 can only go on with
# what host 0 relays.
drop_case() {
	want "$1" || return 0
	local tag=$1 nodes=$2 lv=$3 how=$4 dl=${5:-2}
	local names=(Ann Bob Cy) pids=() i port logs=() ex
	n=$((n + 1)); port=$((base + n))
	local common="--frames $FRAMES_DROP --delay $dl --timeout 2 --hash-every 100 --shot-at $SHOTS_DROP"
	local plan=${PLAN:-}
	for ((i = 0; i < nodes; i++)); do
		ex=""
		[ $i = $lv ] && [ $how = quit ] && ex="--leave-at $LEAVE_AT"
		[ $i = $lv ] && [ $how = kill ] && [ $nodes = 3 ] && ex="--starve 1:$((LEAVE_AT - 3))"
		if [ $i = 0 ]; then
			[ -z "$plan" ] || ex="$ex --delay-plan $plan"
			timeout 900 "${BIN_RUN[@]}" --out "$OUT/$tag-$i" $INPUT_ARGS link-net --host $port --nodes $nodes --name ${names[0]} $common $ex >"$OUT/$tag-$i.log" 2>"$OUT/$tag-$i.err" &
			sleep 1.5
		else
			timeout 900 "${BIN_RUN[@]}" --out "$OUT/$tag-$i" $INPUT_ARGS link-net --join 127.0.0.1:$port --name ${names[$i]} $common $ex >"$OUT/$tag-$i.log" 2>"$OUT/$tag-$i.err" &
			sleep 0.5
		fi
		pids[$i]=$!
	done
	if [ $how = kill ]; then
		local t=0
		while ! grep -q "^frame *$LEAVE_AT: state hash" "$OUT/$tag-$lv.log" 2>/dev/null; do
			sleep 0.2; t=$((t + 1)); [ $t -gt 1500 ] && break
		done
		# `timeout` and the capped wrapper sit above the remodel process: kill the whole chain, by PID.
		local kids; kids=$(pgrep -P ${pids[$lv]} 2>/dev/null)
		for k in $kids $(for x in $kids; do pgrep -P $x; done) ${pids[$lv]}; do kill -9 $k 2>/dev/null; done
	fi
	local rc=() surv=() ok=1 F="" fs=""
	for ((i = 0; i < nodes; i++)); do
		wait ${pids[$i]} 2>/dev/null; rc[$i]=$?
		if [ $i != $lv ]; then
			surv+=($i)
			[ ${rc[$i]} = 0 ] || ok=0
			f=$(sed -n "s/^link-net      drop frame of ${names[$lv]}: \([0-9]*\) .*/\1/p" "$OUT/$tag-$i.log")
			[ -n "$f" ] || ok=0
			fs="$fs $f"
			[ -z "$F" ] && F=$f
			[ "$f" = "$F" ] || ok=0
		fi
	done
	# Every survivor logged the same delay schedule; a case built to have a change in flight must have one.
	local sched="" lrx=""
	for i in "${surv[@]}"; do
		local si; si=$(sched_of "$OUT/$tag-$i.log")
		[ "$i" = "${surv[0]}" ] && sched=$si
		[ "$si" = "$sched" ] || ok=0
	done
	[ -n "$plan" ] && [ -z "$sched" ] && [ -n "${NEEDCHANGE:-}" ] && ok=0
	[ -z "$sched" ] || lrx="--delay-at $sched"
	if [ $ok = 0 ]; then bad "$tag" "survivors exit ${rc[*]}, drop frames:$fs: $(cat "$OUT/$tag-"*.err | head -3)"; return; fi
	"${BIN_RUN[@]}" --out "$OUT/$tag-lr" $INPUT_ARGS link-run --nodes $nodes --frames $FRAMES_DROP --delay $dl $lrx --leave $lv:$F >"$OUT/$tag-lr.log" 2>&1
	local good=1 detail=""
	for i in "${surv[@]}"; do
		ref=$(hashes "$OUT/$tag-lr.log" | sed -n "$((i + 1))p" | cut -d' ' -f2)
		got=$(hashes "$OUT/$tag-$i.log" | cut -d' ' -f2)
		[ -n "$ref" ] && [ "$ref" = "$got" ] || good=0
		detail="$detail node $i $got"
	done
	# The race goes on after the drop: the survivors' last hash lines are past LEAVE_AT, and no one ended early.
	for i in "${surv[@]}"; do
		grep -q "^frame *$FRAMES_DROP: state hash" "$OUT/$tag-$i.log" || good=0
		grep -q "link-net: " "$OUT/$tag-$i.err" && good=0
	done
	if [ $good = 1 ]; then
		ok "$tag" "${names[$lv]} ${how}s, drop frame $F${sched:+, delay schedule $sched}, survivors$detail = link-run --leave $lv:$F"
		for i in "${surv[@]}"; do grep -h "relayed\|drop frame\|left\|lost" "$OUT/$tag-$i.log" | sed "s/^link-net      /    node $i: /"; done
		mkdir -p "$OUT/captures"
		for i in "${surv[@]}"; do for f in "$OUT/$tag-$i/frames/"*.png; do [ -f "$f" ] && cp "$f" "$OUT/captures/$(echo $tag | tr / -)-n$i-$(basename "$f")"; done; done
	else
		bad "$tag" "drop frame $F, survivors$detail, link-run $(hashes "$OUT/$tag-lr.log" | tr '\n' ' ')"
	fi
}

for game in $GAMES; do
	MAXN=8; JITARG=""
	case $game in
	srallyc)
		INPUT="coin1@1500-1504,coin1@1560-1564,gas=0xff@3430-99999"; FRAMES=4400
		LEAVE_AT=4000; FRAMES_DROP=6000; SHOTS_DROP=4300,5000,6000 ;;
	daytona)
		INPUT="coin1@1100-1104,start@1300-1304,gas=0xff@1500-1510,gas=0xff@1700-1710,gas=0xff@2400-99999"; FRAMES=4600
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	manxtt)
		INPUT="coin1@1100-1104,start@1300-1304,throttle=0xe0@3500-99999"; FRAMES=4600
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	indy500)
		INPUT="coin1@1100-1104,coin1@1120-1124,start@1250-1254,gas=0xff@1400-1410,gas=0xff@1600-1610,gas=0xff@1800-1810,gas=0xff@2000-99999"; FRAMES=4500
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	von)
		# Two fighters in a match (the game takes two nodes and no more), each pressing its shots.
		# On the JIT (the same hashes as the interpreter's): von interpreted is little over real time, so the paced adaptive-delay cases would see holds.
		INPUT="coin1@1000-1004,start@1100-1104,lshot@2700-99999/6,rshot@2703-99999/9,lup@2700-3200"; FRAMES=4000; MAXN=2; JITARG=--jit
		# von has frames of 36 to 50 ms (the scene loads, five of them in the first 3,100 frames: `run`'s frame times); they hold the
		# other host, but the delay rule reads the records' lateness, in which a host's own late frame cancels out, so D stays.
		LEAVE_AT=3600; FRAMES_DROP=5000; SHOTS_DROP=3900,4500,5000 ;;
	stcc)
		# Coin, start and the select screens' start presses, qualifying alone, then round 1 with the others
		# (the rolling start is at frame 6500); 7 machines at most.
		INPUT="coin1@1100-1104,start@1250-1254,start@1700-1704,start@2100-2104,start@2500-2504,start@2900-2904,start@3300-3304,gas=0xff@4100-99999"; FRAMES=7200; MAXN=7; JITARG=--jit
		LEAVE_AT=7600; FRAMES_DROP=8600; SHOTS_DROP=7800,8200,8600 ;;
	skisuprg)
		# Coin, the selects' button presses, then the slope with the others (the race is on from about frame 2700); 4 machines at most.
		INPUT="coin1@1100-1104,coin1@1120-1124,blue@1250-1254,blue@1500-1504,blue@1800-1804,blue@2100-2104,blue@2400-2404,blue@2700-2704"; FRAMES=4000; MAXN=4; JITARG=--jit
		LEAVE_AT=4400; FRAMES_DROP=5600; SHOTS_DROP=4700,5200,5600 ;;
	daytonas|daytonase)
		INPUT="coin1@1100-1104,start@1300-1304,gas=0xff@1500-1510,gas=0xff@1700-1710,gas=0xff@2400-99999"; FRAMES=4600
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	indy500d)
		INPUT="coin1@1100-1104,coin1@1120-1124,coin1@1140-1144,start@1250-1254,start@1400-1404,start@1600-1604,start@1800-1804,gas=0xff@2000-99999"; FRAMES=4500
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	indy500to)
		INPUT="coin1@1100-1104,coin1@1120-1124,start@1900-1904,start@2100-2104,start@2300-2304,gas=0xff@2500-99999"; FRAMES=4500
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	motoraid)
		INPUT="coin1@1100-1104,coin1@1150-1154,start@1300-1304,throttle=0xe0@4700-99999"; FRAMES=5400
		LEAVE_AT=5600; FRAMES_DROP=7000; SHOTS_DROP=5800,6400,7000 ;;
	waverunr)
		INPUT="coin1@1100-1104,coin1@1120-1124,coin1@1140-1144,start@1250-1254,throttle=0x00@1300-1700,throttle=0x00@1900-99999"; FRAMES=4500
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	sgt24h)
		INPUT="coin1@1100-1104,start@1250-1254,gas=0x00@1500-1510,gas=0x00@1700-1710,gas=0x00@1900-1910,gas=0x00@2100-2110,gas=0x00@2300-2310,gas=0x00@2600-99999"; FRAMES=4600
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	overrev | overrevb)
		INPUT="coin1@1100-1104,start@1250-1254,gas=0x00@1400-1410,gas=0x00@1600-1610,gas=0x00@1800-1810,gas=0x00@2000-2010,gas=0x00@2200-2210,gas=0x00@2600-99999"; FRAMES=4500
		LEAVE_AT=5000; FRAMES_DROP=6600; SHOTS_DROP=5300,6000,6600 ;;
	*) echo "no scripted race for $game"; exit 2 ;;
	esac
	BIN_RUN=("$(dirname "$0")/capped" "$BIN" --game "$game" --rom "$ROM" $JITARG)
	INPUT_ARGS="--input $INPUT"
	mkdir -p "$OUT/$game"

	for D in 2 6; do
		want $([ $D = 2 ] && echo clean || echo faults) || continue
		# The reference: both nodes in one process.
		"${BIN_RUN[@]}" --out "$OUT/$game/lr$D" $INPUT_ARGS link-run --nodes 2 --frames $FRAMES --delay $D >"$OUT/$game/lr$D.log" 2>&1
		ref0=$(hashes "$OUT/$game/lr$D.log" | sed -n 1p | cut -d' ' -f2)
		ref1=$(hashes "$OUT/$game/lr$D.log" | sed -n 2p | cut -d' ' -f2)
		[ -n "$ref0" ] || { bad "$game link-run D=$D" "no reference"; continue; }

		if [ $D = 2 ]; then tag=clean; extra=""; else tag=faults; extra="--latency 5 --jitter 50 --loss 5 --dup 5"; fi
		pair "$game/$tag" "--frames $FRAMES --delay $D --seed $D" "$extra" "$extra --seed 9"
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		h0=$(hashes "$OUT/$game/$tag-h.log" | cut -d' ' -f2); h1=$(hashes "$OUT/$game/$tag-j.log" | cut -d' ' -f2)
		if [ $hrc = 0 ] && [ $jrc = 0 ] && [ "$h0" = "$ref0" ] && [ "$h1" = "$ref1" ]; then
			ok "$game $tag D=$D" "node 0 $h0, node 1 $h1 = link-run"
			stat "$OUT/$game/$tag-h.log" | sed "s/^/    host:   /"; stat "$OUT/$game/$tag-j.log" | sed "s/^/    joiner: /"
		else
			bad "$game $tag D=$D" "exit $hrc/$jrc, hashes host $h0 joiner $h1, link-run $ref0 $ref1"
		fi
	done

	# Wi-Fi-like faults (crates/linknet/src/faults.rs): presets with burst loss, reordering and stalls, and
	# conditions that change over the run. Lockstep must stay deterministic: the hashes equal link-run's at D = 6.
	wifi_case() {
		want "$1" || return 0
		local tag=$1 hx=$2 jx=$3
		"${BIN_RUN[@]}" --out "$OUT/$game/$tag-lr" $INPUT_ARGS link-run --nodes 2 --frames $FRAMES --delay 6 >"$OUT/$game/$tag-lr.log" 2>&1
		local r0 r1; r0=$(hashes "$OUT/$game/$tag-lr.log" | sed -n 1p | cut -d' ' -f2); r1=$(hashes "$OUT/$game/$tag-lr.log" | sed -n 2p | cut -d' ' -f2)
		[ -n "$r0" ] || { bad "$game $tag link-run" "no reference"; return 0; }
		pair "$game/$tag" "--frames $FRAMES --delay 6 --seed 3" "--faults $hx" "--faults $jx"
		wait $HPID; local hrc=$?; wait $JPID; local jrc=$?
		local g0 g1; g0=$(hashes "$OUT/$game/$tag-h.log" | cut -d' ' -f2); g1=$(hashes "$OUT/$game/$tag-j.log" | cut -d' ' -f2)
		# The faults must have fired on both sides (a run they missed proves nothing).
		local lh lj
		lh=$(sed -n 's/.*dropped by fault injection \([0-9]*\).*/\1/p' "$OUT/$game/$tag-h.log" | head -1)
		lj=$(sed -n 's/.*dropped by fault injection \([0-9]*\).*/\1/p' "$OUT/$game/$tag-j.log" | head -1)
		if [ "${lh:-0}" -gt 0 ] && [ "${lj:-0}" -gt 0 ] && [ $hrc = 0 ] && [ $jrc = 0 ] && [ "$g0" = "$r0" ] && [ "$g1" = "$r1" ]; then
			ok "$game $tag" "host $hx, joiner $jx: node 0 $g0, node 1 $g1 = link-run"
			stat "$OUT/$game/$tag-h.log" | sed "s/^/    host:   /"; stat "$OUT/$game/$tag-j.log" | sed "s/^/    joiner: /"
		else
			bad "$game $tag" "exit $hrc/$jrc, hashes host $g0 joiner $g1, link-run $r0 $r1, dropped by faults host '${lh:-none}' joiner '${lj:-none}' (both must be above 0)"
		fi
	}
	wifi_case wifi-presets "wifi-busy,seed=3" "wifi-spiky,seed=9"
	wifi_case wifi-phases "seed=5,cycle=1;3:clean;3:wifi-bad" "wifi-bad,stall=300,stallevery=6,seed=9"

	# The delay changes mid-session. A scripted plan crossing the race start, with loss and jitter on
	# both sides, then the adaptive rule paced at the arcade's 57.524 frames a second on the player's
	# pacer: on a clean link D must stay, on a Wi-Fi-like one (10 ms + up to 30 ms jitter, 3% loss) it
	# rises, to no more than the profile's ceiling. Each host's hash equals `link-run --delay-at` with
	# the logged schedule.
	delay_case() {
		want "$1" || return 0
		local tag=$1 d0=$2 common=$3 hx=$4 jx=$5 expect=$6 ceiling=${7:-60}
		pair "$game/$tag" "--frames $FRAMES --delay $d0 $common" "$hx" "$jx"
		wait $HPID; local hrc=$?; wait $JPID; local jrc=$?
		local sh sj; sh=$(sched_of "$OUT/$game/$tag-h.log"); sj=$(sched_of "$OUT/$game/$tag-j.log")
		local lrx=""; [ -z "$sh" ] || lrx="--delay-at $sh"
		"${BIN_RUN[@]}" --out "$OUT/$game/$tag-lr" $INPUT_ARGS link-run --nodes 2 --frames $FRAMES --delay $d0 $lrx >"$OUT/$game/$tag-lr.log" 2>&1
		local r0 r1 g0 g1
		r0=$(hashes "$OUT/$game/$tag-lr.log" | sed -n 1p | cut -d' ' -f2); r1=$(hashes "$OUT/$game/$tag-lr.log" | sed -n 2p | cut -d' ' -f2)
		g0=$(hashes "$OUT/$game/$tag-h.log" | cut -d' ' -f2); g1=$(hashes "$OUT/$game/$tag-j.log" | cut -d' ' -f2)
		# A clean link keeps its D however busy the machine: the delay rule reads the records' lateness
		# (arrival less publish), in which a host's own late frames (`link-net` logs each one) cancel out.
		local want=1 busy="" nl
		case $expect in some) [ -n "$sh" ] || want=0 ;; none) [ -z "$sh" ] || want=0 ;; esac
		# The most D the schedule reached: within the profile's ceiling.
		local dmax; dmax=$(echo "$sh" | tr ',' '\n' | cut -d: -f2 | sort -n | tail -1)
		[ "${dmax:-0}" -le "$ceiling" ] || want=0
		nl=$(cat "$OUT/$game/$tag-h.log" "$OUT/$game/$tag-j.log" | grep -c "^link-net      late at frame")
		[ "$nl" = 0 ] || busy=" ($nl late frames on the hosts)"
		# Paced (--realtime): at the arcade's 57.524 frames a second, not faster (holds and late
		# frames only make a run longer; at 60 a second it takes 96% of the time).
		local slow=""
		case " $common " in *" --realtime "*)
			local ht; ht=$(sed -n 's/^host time *\([0-9.]*\)s for .*/\1/p' "$OUT/$game/$tag-h.log")
			if [ -z "$ht" ] || ! awk -v t="$ht" -v f="$FRAMES" 'BEGIN { exit !(t >= 0.99 * f / 57.524) }'; then
				want=0; slow=", host time ${ht:-none} s for $FRAMES frames (want at least 99% of $(awk -v f="$FRAMES" 'BEGIN { printf "%.1f", f / 57.524 }') s)"
			fi ;;
		esac
		if [ $hrc = 0 ] && [ $jrc = 0 ] && [ -n "$r0" ] && [ "$g0" = "$r0" ] && [ "$g1" = "$r1" ] && [ "$sh" = "$sj" ] && [ $want = 1 ]; then
			ok "$game $tag" "D $d0, schedule ${sh:-none}, node 0 $g0, node 1 $g1 = link-run --delay-at$busy"
			stat "$OUT/$game/$tag-h.log" | sed "s/^/    host:   /"; stat "$OUT/$game/$tag-j.log" | sed "s/^/    joiner: /"
			grep -h "link-net      delay [0-9]* ->" "$OUT/$game/$tag-h.log" | sed 's/^link-net      /    host:   /'
			mkdir -p "$OUT/captures"
			for f in "$OUT/$game/$tag-h/frames/"*.png; do [ -f "$f" ] && cp "$f" "$OUT/captures/$game-$tag-$(basename "$f")"; done
		else
			bad "$game $tag" "exit $hrc/$jrc, schedule host '$sh' joiner '$sj' (wanted $expect, D at most $ceiling)$slow, hashes host $g0 joiner $g1, link-run $r0 $r1"
		fi
	}
	faultsx="--latency 5 --jitter 50 --loss 5 --dup 5"
	delay_case delay-plan 3 "--seed 11 --shot-at 2000,3000,3600,4300" "$faultsx --delay-plan 1800:6,2600:4,3300:5,3900:3" "$faultsx --seed 9" some
	delay_case delay-adaptive-clean 2 "--realtime --auto-delay --seed 12" "--auto-delay" "" none
	wifi="--latency 10 --jitter 30 --loss 3"
	delay_case delay-adaptive-wifi 2 "--realtime --seed 13 --shot-at 2000,3000,3600,4300" "--auto-delay $wifi" "$wifi --seed 9" some 5
	delay_case delay-adaptive-wifi-smooth 2 "--realtime --seed 13" "--auto-delay --net-delay smooth $wifi" "$wifi --seed 9" some 8

	# A host found over mDNS, then joined; names in the logs.
	if [ "$game" = "${GAMES%% *}" ] && want discover; then
		MID='"${BIN_RUN[@]}" link-net --browse 4 >"$OUT/$game/browse.log" 2>&1'
		pair "$game/discover" "--frames 600 --delay 2" "" ""
		MID=
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		if grep -q "mDNS unavailable" "$OUT/$game/browse.log"; then
			echo "link-net-test $game discover: skipped (multicast is not available here: $(grep 'mDNS unavailable' "$OUT/$game/browse.log" | head -1))"
		elif grep -q "host \"Alex\" game $game players 1/[0-9]* free [0-9]* addr [0-9.]*:$port version [0-9A-Za-z.+-]* rom [0-9a-f]\{16\} delay [0-9]* via mdns[a-z+]*: can join" "$OUT/$game/browse.log" \
			&& [ $hrc = 0 ] && [ $jrc = 0 ] \
			&& grep -q "lobby: Alex, Sam" "$OUT/$game/discover-h.log" && grep -q "you are Sam, player 2" "$OUT/$game/discover-j.log" \
			&& grep -q "you are Alex, player 1" "$OUT/$game/discover-h.log"; then
			ok "$game discover" "$(grep 'host "Alex"' "$OUT/$game/browse.log" | sed 's/^link-net *//' | cut -c1-150)"
		else
			bad "$game discover" "exit $hrc/$jrc: $(cat "$OUT/$game/browse.log") / $(grep -h 'lobby\|you are' "$OUT/$game/discover-h.log" "$OUT/$game/discover-j.log")"
		fi
	fi

	# Players leaving mid-race: the others carry on (see drop_case).
	drop_case "$game/drop2-polite" 2 1 quit
	drop_case "$game/drop2-kill" 2 1 kill
	drop_case "$game/drop2-host" 2 0 quit
	if [ "${MAXN:-8}" -ge 3 ]; then
	drop_case "$game/drop3-polite" 3 1 quit
	drop_case "$game/drop3-kill" 3 2 kill 6
	# With a delay change in flight: announced with the record 3 frames before the player leaves
	# (D 2: it takes effect at the leaving frame), and the announcer itself leaving right after.
	PLAN=$((LEAVE_AT - 3)):5 NEEDCHANGE=1 drop_case "$game/drop3-change" 3 2 quit
	PLAN=$((LEAVE_AT - 1)):4 NEEDCHANGE=1 drop_case "$game/drop3-announcer" 3 0 quit
	fi
	PLAN=$((LEAVE_AT - 400)):6,$((LEAVE_AT - 3)):3 NEEDCHANGE=1 drop_case "$game/drop2-change" 2 1 quit 4

	# The host's own settings file reaches the joiner, for the games that keep them off the EEPROM
	# (the I/O board's record, the backup SRAM). `link-net --write-settings` makes the game's file
	# in its store from the manifest's default with one setting byte changed (nothing ROM-derived is
	# kept here); the host reads it with --eeprom (the code the player's host runs: size, header and
	# checksum checked) and each host's hash must equal link-run's from the same file, and not the
	# defaults'. A damaged copy (one byte changed under its checksum) is refused (exit 1 with the
	# reason), and with --fallback logs that the defaults are used and ends on the defaults' hash.
	hb=""
	dmg=48
	case $game in
	daytona | daytonas | daytonase) hb=0x20:7 ;;
	von) hb=0x2b:5 ;;
	stcc) hb=0x10:7 ;;
	srallyc) hb=0x0e:2; dmg=30 ;;
	manxtt) hb=0x0e:2 ;;
	indy500 | motoraid | waverunr) hb=0x15:3 ;;
	skisuprg) hb=0x16:2 ;;
	sgt24h) hb=0x14:1; dmg=16 ;; # the game checks the marker word of the first copy, not the sum
	overrev) hb=0x14:3 ;;
	esac
	if [ -n "$hb" ] && want hostbase; then
		hf=1500; hd="$OUT/$game/hb"; mkdir -p "$hd"
		"${BIN_RUN[@]}" --out "$hd/w" link-net --write-settings "$hd/host.bin" --base-byte $hb >"$hd/write.log" 2>&1
		cp "$hd/host.bin" "$hd/bad.bin"; printf '\132' | dd of="$hd/bad.bin" bs=1 seek=$dmg conv=notrunc 2>/dev/null
		"${BIN_RUN[@]}" --out "$hd/lr" $INPUT_ARGS link-run --nodes 2 --frames $hf --delay 2 --eeprom "$hd/host.bin" >"$hd/lr.log" 2>&1
		"${BIN_RUN[@]}" --out "$hd/def" $INPUT_ARGS link-run --nodes 2 --frames $hf --delay 2 >"$hd/def.log" 2>&1
		pair "$game/hb/good" "--frames $hf --delay 2" "--eeprom $hd/host.bin" ""
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		r1=$(hashes "$hd/lr.log" | sed -n 2p | cut -d' ' -f2); r0=$(hashes "$hd/lr.log" | sed -n 1p | cut -d' ' -f2)
		d0=$(hashes "$hd/def.log" | sed -n 1p | cut -d' ' -f2); d1=$(hashes "$hd/def.log" | sed -n 2p | cut -d' ' -f2)
		g0=$(hashes "$hd/good-h.log" | cut -d' ' -f2); g1=$(hashes "$hd/good-j.log" | cut -d' ' -f2)
		if [ $hrc = 0 ] && [ $jrc = 0 ] && [ -n "$r0" ] && [ "$g0" = "$r0" ] && [ "$g1" = "$r1" ] && [ "$r1" != "$d1" ] && ! grep -q "settings file not used" "$hd/good-h.log"; then
			ok "$game hostbase" "the host's file with byte $hb: the joiner's node 1 $g1 = link-run's, not the defaults' $d1"
		else
			bad "$game hostbase" "exit $hrc/$jrc, hashes host $g0 joiner $g1, link-run $r0 $r1, defaults $d0 $d1"
		fi
		# The damaged file is refused (the EEPROM games' too: size, header and checksum are the game's).
		"${BIN_RUN[@]}" --out "$hd/refuse" link-net --host $((base + 900 + n)) --nodes 2 --frames 10 --eeprom "$hd/bad.bin" >"$hd/refuse.log" 2>"$hd/refuse.err"; rc=$?
		if [ $rc != 0 ] && grep -q "not this game's settings" "$hd/refuse.err"; then
			ok "$game hostbase-refused" "$(head -1 "$hd/refuse.err" | cut -c1-110)"
		else
			bad "$game hostbase-refused" "exit $rc: $(cat "$hd/refuse.err")"
		fi
		# With --fallback the session starts from the defaults and says so.
		pair "$game/hb/fb" "--frames $hf --delay 2" "--eeprom $hd/bad.bin --fallback" ""
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		g0=$(hashes "$hd/fb-h.log" | cut -d' ' -f2); g1=$(hashes "$hd/fb-j.log" | cut -d' ' -f2)
		if [ $hrc = 0 ] && [ $jrc = 0 ] && [ -n "$d0" ] && [ "$g0" = "$d0" ] && [ "$g1" = "$d1" ] && grep -q "settings file not used (" "$hd/fb-h.log"; then
			ok "$game hostbase-fallback" "$(grep 'settings file not used' "$hd/fb-h.log" | sed 's/^link-net *//' | cut -c1-100); the defaults' hashes"
		else
			bad "$game hostbase-fallback" "exit $hrc/$jrc, hashes host $g0 joiner $g1, defaults $d0 $d1"
		fi
		# `sgt24h`'s test menu saves a changed setting under the defaults' byte sum and the game keeps
		# the record (docs/hw/eeprom-records.md section 3): a host file the menu itself saved is used,
		# not refused for its sum. The file is made by the game: the menu opened, LINK TYPE and LINK MAX
		# changed (bytes 0x19-0x1C), the page and menu left, `run` saving the EEPROM.
		if [ "$game" = sgt24h ]; then
			md="$hd/menu"; rm -rf "$md"
			"${BIN_RUN[@]}" --out "$md" --input "test@1300-1330,service@1500-1640/20,test@1700-1702,service@1800-1802,test@1900-1902,service@1950-1952,test@2000-2002,service@2100-2260/20,test@2400-2402" run 400000000 >"$hd/menu.log" 2>&1
			"${BIN_RUN[@]}" link-settings "$md/eeprom.bin" >"$hd/menu-check.log" 2>&1
			"${BIN_RUN[@]}" --out "$hd/lrm" $INPUT_ARGS link-run --nodes 2 --frames $hf --delay 2 --eeprom "$md/eeprom.bin" >"$hd/lrm.log" 2>&1
			pair "$game/hb/menu" "--frames $hf --delay 2" "--eeprom $md/eeprom.bin" ""
			wait $HPID; hrc=$?; wait $JPID; jrc=$?
			m0=$(hashes "$hd/lrm.log" | sed -n 1p | cut -d' ' -f2); m1=$(hashes "$hd/lrm.log" | sed -n 2p | cut -d' ' -f2)
			g0=$(hashes "$hd/menu-h.log" | cut -d' ' -f2); g1=$(hashes "$hd/menu-j.log" | cut -d' ' -f2)
			if ! grep -q "checksum differs" "$hd/menu-check.log"; then
				bad "$game hostbase-menu" "the menu's save no longer has a stale sum: $(cat "$hd/menu-check.log")"
			elif [ $hrc = 0 ] && [ $jrc = 0 ] && [ -n "$m0" ] && [ "$g0" = "$m0" ] && [ "$g1" = "$m1" ] && ! grep -q "settings file not used" "$hd/menu-h.log"; then
				ok "$game hostbase-menu" "the file the test menu saved (stale sum) is used, hashes = link-run's"
			else
				bad "$game hostbase-menu" "exit $hrc/$jrc, hashes host $g0 joiner $g1, link-run $m0 $m1: $(grep 'settings file' "$hd/menu-h.log")"
			fi
		fi
	fi

	if want settings; then
		# A different settings byte on the joiner.
		pair "$game/settings" "--frames 600 --delay 2" "" "--tamper-byte 0x0c:5"
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		if [ $hrc != 0 ] && grep -q "settings differ" "$OUT/$game/settings-h.err" && [ $jrc != 0 ]; then ok "$game settings" "$(head -1 "$OUT/$game/settings-h.err" | cut -c1-110)"; else bad "$game settings" "exit $hrc/$jrc: $(cat "$OUT/$game/settings-h.err")"; fi
	fi

	if want desync; then
		# A damaged record.
		pair "$game/desync" "--frames 3000 --delay 2 --check-every 60" "" "--corrupt-rx-at 1200"
		wait $HPID; hrc=$?; wait $JPID; jrc=$?
		if [ $jrc = 2 ] && [ $hrc = 2 ] && grep -q "out of sync with [A-Za-z]* at frame 1200: our state hash [0-9a-f]*, theirs [0-9a-f]*" "$OUT/$game/desync-j.err" \
			&& grep -q "out of sync with [A-Za-z]* at frame 1200" "$OUT/$game/desync-h.err"; then
			ok "$game desync" "$(head -1 "$OUT/$game/desync-j.err")"
		else
			bad "$game desync" "exit $hrc/$jrc: $(cat "$OUT/$game/desync-j.err") / $(cat "$OUT/$game/desync-h.err")"
		fi
	fi
done
exit $fail
