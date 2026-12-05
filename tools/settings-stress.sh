#!/bin/sh
# A hunt for lock-ups when settings change (`make settings-stress`;
# docs/play.md, "Settings stress"). For each game and seed it runs the
# player with --stress-settings, which changes picture settings, styles,
# the window's size, fullscreen and the menu every MS milliseconds as the
# menu would, while the game runs, and watches the log: a run whose changes
# stop (or that outlives its time) is a hang. Of a hang it keeps the log
# and every thread's stack (eu-stack or gdb), then stops it.
#
# Environment (the Makefile sets these):
#   CAP     the memory cap wrapper (tools/capped), run before the player
#   PLAY    absolute path of remodel-play
#   ROM     absolute ROM folder
#   OUT     absolute folder for the logs (default out/scratch/settings-stress)
#   GAMES   sets to run (default: srallyc daytona topskatr vf2 vcop2 lastbrnx;
#           `launcher`: the game list, moved along, with its previews)
#   SEEDS   seeds to run each with (default: 1 2 3)
#   SECS    each run's length in seconds (default 60)
#   MS      milliseconds between changes (default 250)
#   STALL   seconds without a new change before it is called a hang (default 20)
#   SOUND   1: with sound (default: --no-sound)
#   KEEP    1: keep the logs of runs that passed too
#   PLAY_ARGS  more player flags (e.g. --no-jit, --fullscreen)
# Exits 1 when a run hung, crashed or ended early; 0 otherwise.
set -u
: "${CAP:=}"
: "${PLAY:?PLAY (the remodel-play path) is needed}"
: "${ROM:?ROM is needed}"
: "${GAMES:=srallyc daytona topskatr vf2 vcop2 lastbrnx}"
: "${SEEDS:=1 2 3}"
: "${SECS:=60}"
: "${MS:=250}"
: "${STALL:=20}"
: "${SOUND:=}"
: "${PLAY_ARGS:=}"

root=$(cd "$(dirname "$0")/.." && pwd)
: "${OUT:=$root/out/scratch/settings-stress}"
[ -x "$PLAY" ] || { echo "settings-stress: no player at $PLAY"; exit 1; }
mkdir -p "$OUT"
work=$root/out/scratch/settings-stress-run.$$
trap 'rm -rf "$work"' EXIT INT TERM
# A clean profile for each run (the player reads out/ in its directory, else
# $XDG_DATA_HOME/remodel): the changes are saved there, not in yours.
SND=--no-sound
[ -n "$SOUND" ] && SND=

fail=0 runs=0 changes=0
for game in $GAMES; do
	for seed in $SEEDS; do
		runs=$((runs + 1))
		rm -rf "$work"
		mkdir -p "$work/cwd/out" "$work/data"
		log=$OUT/$game-$seed.log
		(
			cd "$work/cwd" || exit 1
			# `launcher` stands for no game: the carousel, moved along, with
			# its live previews (which draw with the settings changed).
			target="--game $game --input coin-start"
			if [ "$game" = launcher ]; then
				nav=$(awk 'BEGIN { for (i = 1; i < 200; i++) printf "%s%s@%.1f", (i > 1 ? "," : ""), (i % 7 == 0 ? "left" : "right"), 2 + i * 1.3 }')
				target="--nav $nav"
			fi
			# shellcheck disable=SC2086
			XDG_DATA_HOME=$work/data RECOMPLAUNCHER_DATA= exec $CAP "$PLAY" $target --rom "$ROM" $SND \
				--no-splash --seconds "$SECS" --stress-settings "$seed:$MS" --perf-log $PLAY_ARGS
		) >"$log" 2>&1 &
		pid=$!
		start=$(date +%s)
		last=$start lastn=0 verdict=
		while kill -0 "$pid" 2>/dev/null; do
			sleep 1
			now=$(date +%s)
			n=$(grep -c '^stress ' "$log" 2>/dev/null)
			if [ "$n" != "$lastn" ]; then
				last=$now lastn=$n
			fi
			if [ $((now - last)) -ge "$STALL" ] && [ $((now - start)) -ge 10 ]; then
				verdict="hung: no change for ${STALL} s after change $n"
			elif [ $((now - start)) -ge $((SECS + STALL + 20)) ]; then
				verdict="hung: still running ${SECS}+$((STALL + 20)) s after it started"
			fi
			if [ -n "$verdict" ]; then
				{
					echo "== $verdict"
					if command -v eu-stack >/dev/null 2>&1; then
						eu-stack -p "$pid" 2>&1
					elif command -v gdb >/dev/null 2>&1; then
						gdb -p "$pid" -batch -ex 'thread apply all bt' 2>&1
					fi
				} >"$OUT/$game-$seed.stacks" 2>&1
				kill "$pid" 2>/dev/null
				sleep 2
				kill -9 "$pid" 2>/dev/null
				break
			fi
		done
		wait "$pid" 2>/dev/null
		code=$?
		n=$(grep -c '^stress ' "$log" 2>/dev/null)
		changes=$((changes + n))
		if [ -n "$verdict" ]; then
			echo "settings-stress: $game seed $seed: $verdict (stacks in $OUT/$game-$seed.stacks, log $log)"
			fail=1
		elif [ "$code" != 0 ]; then
			echo "settings-stress: $game seed $seed: exit code $code after $n changes (log $log)"
			fail=1
		elif [ "$n" -lt 3 ]; then
			echo "settings-stress: $game seed $seed: only $n changes (the game did not start? log $log)"
			fail=1
		else
			echo "settings-stress: $game seed $seed: $n changes, ok"
			[ -n "${KEEP:-}" ] || rm -f "$log"
		fi
	done
done
echo "settings-stress: $runs runs, $changes changes, $([ $fail = 0 ] && echo ok || echo FAILED)"
exit $fail
