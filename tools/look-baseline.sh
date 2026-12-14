#!/bin/sh
# `make look-baseline` and `make look-diff`: did a change move any game's
# picture? (docs/usage.md, "Picture regression baseline")
#
#   look-baseline.sh baseline   render the fixed picture set of every game in
#                               ROM/ into LOOK_DIR (default out/look-baseline):
#                               its pictures and a manifest.tsv (game, picture,
#                               frame, input, settings, commit, sha256, file,
#                               stable); BASE=COMMIT renders another commit
#   look-baseline.sh diff       render the same set into LOOK_DIR/now, compare
#                               with the baseline (tools/look-diff.py), write
#                               contact sheets to LOOK_DIR/diff; exits 0 always
#
# The pictures are the CLI's `shot` (software renderer, the board's native
# 496x384, default picture settings, the game's own power-on state: no EEPROM
# is read or kept, so a shot does not depend on earlier runs), four per game:
#   attract   the manifest's attract frame, no input
#   credit    frame 1200 of the game's coin-start (coin in, start pressed)
#   play1, play2   frames 2000 and 3000 of the same script: what the game
#             shows by then (menus, a race, a fight; HUD, text, tiles)
# A picture is rendered twice and one that differs between the two runs is
# marked unstable (stable=0) and left out of the comparison: every picture of
# a baseline, and in a diff those whose hash differs from the baseline's.
#
# Environment (the Makefile sets these):
#   REMODEL   the remodel binary           ROM       the ROM folder
#   CAP       the memory cap wrapper       LOOK_DIR  where the baseline lives
#   JOBS      renders at once (default 8)  GAMES     only these games
#   BASE      a commit to render (baseline only)
#   VERIFY    0: render each picture once, none marked unstable
#   OLD       (diff) the baseline's manifest: only pictures differing from it are rendered twice
# Software renders use the CPU only, so no GPU lock is taken.
set -u
cd "$(dirname "$0")/.." || exit 1
root=$PWD
: "${REMODEL:?REMODEL is needed}"
: "${ROM:=rom}"
: "${CAP:=}"
: "${LOOK_DIR:=out/look-baseline}"
: "${JOBS:=8}"
: "${GAMES:=}"
: "${BASE:=}"
: "${VERIFY:=1}"
: "${OLD:=}"
case $LOOK_DIR in /*) ;; *) LOOK_DIR=$root/$LOOK_DIR ;; esac
SETTINGS="software 496x384 default-look jit"

# name frame input ("-": none; frame "default": the manifest's attract frame)
pictures() {
	cat <<-E
		attract default -
		credit 1200 coin-start
		play1 2000 coin-start
		play2 3000 coin-start
	E
}

# job DIR GAME NAME FRAME INPUT: one picture (and its check render) into DIR/GAME/NAME.png
if [ "${1:-}" = job ]; then
	dir=$2 game=$3 name=$4 frame=$5 input=$6
	mkdir -p "$dir/$game"
	[ "$frame" = default ] && frame=
	[ "$input" = - ] && input=
	shoot() {
		$CAP "$BIN" --game "$game" --rom "$ROM" --jit --no-diagnostics ${input:+--input "$input"} \
			shot "$1" $frame >"$dir/$game/$name.log" 2>&1
	}
	if ! shoot "$dir/$game/$name.png"; then
		echo "$game $name" >>"$dir/failures.txt"
		rm -f "$dir/$game/$name.png"
		exit 0
	fi
	stable=1
	check=$VERIFY
	if [ "$check" != 0 ] && [ -n "$OLD" ]; then
		# A diff: a picture the same as the baseline's needs no second render.
		sum=$(sha256sum "$dir/$game/$name.png" | cut -d' ' -f1)
		awk -F'\t' -v g="$game" -v n="$name" -v s="$sum" '$1 == g && $2 == n && $7 == s { f = 1 } END { exit !f }' "$OLD" && check=0
	fi
	if [ "$check" != 0 ]; then
		shoot "$dir/$game/$name.chk.png" && cmp -s "$dir/$game/$name.png" "$dir/$game/$name.chk.png" || stable=0
		rm -f "$dir/$game/$name.chk.png"
	fi
	echo "$stable" >"$dir/$game/$name.stable"
	rm -f "$dir/$game/$name.log"
	exit 0
fi

# The games with a manifest whose set is in ROM/ (a clone is not a game here).
games_present() {
	$CAP "$BIN" --rom "$ROM" games | awk '$NF == "-" { print $1 }' | sort >"$work/all"
	$CAP "$BIN" --rom "$ROM" scan | awk '$NF == "ok" { print $1 }' | sort >"$work/present"
	comm -12 "$work/all" "$work/present" >"$work/have"
	comm -23 "$work/all" "$work/present" | sed 's/^/look: no ROM set for /' >&2
	if [ -n "$GAMES" ]; then
		for g in $GAMES; do grep -qx "$g" "$work/have" || echo "look: $g: not a game with a ROM set" >&2; done
		for g in $GAMES; do echo "$g"; done | sort | comm -12 - "$work/have"
	else
		cat "$work/have"
	fi
}

# render DIR COMMIT: the picture set of every present game into DIR, and its manifest.
render() {
	dir=$1 commit=$2
	rm -rf "$dir"
	mkdir -p "$dir"
	games_present >"$work/games"
	[ -s "$work/games" ] || { echo "look: no games with ROMs in $ROM"; exit 1; }
	while read -r g; do
		pictures | while read -r n f i; do echo "$dir $g $n $f $i"; done
	done <"$work/games" >"$work/jobs"
	export BIN ROM CAP VERIFY OLD
	started=$(date +%s)
	xargs -P "$JOBS" -L1 sh "$root/tools/look-baseline.sh" job <"$work/jobs"
	printf 'game\tpicture\tframe\tinput\tsettings\tcommit\tsha256\tfile\tstable\n' >"$dir/manifest.tsv"
	while read -r g; do
		pictures | while read -r n f i; do
			p=$dir/$g/$n.png
			[ -f "$p" ] || continue
			sum=$(sha256sum "$p" | cut -d' ' -f1)
			printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$g" "$n" "$f" "$i" "$SETTINGS" "$commit" "$sum" "$g/$n.png" "$(cat "$dir/$g/$n.stable")"
			rm -f "$dir/$g/$n.stable"
		done
	done <"$work/games" >>"$dir/manifest.tsv"
	pics=$(($(wc -l <"$dir/manifest.tsv") - 1))
	unstable=$(awk -F'\t' 'NR > 1 && $9 != 1 { n++ } END { print n + 0 }' "$dir/manifest.tsv")
	echo "look: $pics pictures of $(wc -l <"$work/games" | tr -d ' ') games in $(($(date +%s) - started)) s -> $dir ($unstable unstable)"
	if [ -f "$dir/failures.txt" ]; then
		echo "look: failed to render: $(tr '\n' ',' <"$dir/failures.txt")"
	fi
	[ "$unstable" = 0 ] || awk -F'\t' 'NR > 1 && $9 != 1 { print "look: unstable (differs run to run): " $1 "/" $2 }' "$dir/manifest.tsv"
}

# The binary of another commit: built once in a worktree of its own under
# out/scratch/look-base/, kept as out/scratch/look-base/bin-COMMIT/remodel.
base_binary() {
	full=$(git rev-parse --verify --quiet "$BASE^{commit}") || { echo "look: BASE=$BASE is not a commit"; exit 1; }
	short=$(git rev-parse --short "$full")
	bin=$root/out/scratch/look-base/bin-$short/remodel
	if [ ! -x "$bin" ]; then
		wt=$root/out/scratch/look-base/tree-$short
		tgt=$root/out/scratch/look-base/target-$short
		mkdir -p "$root/out/scratch/look-base"
		git worktree add --detach "$wt" "$full" >/dev/null 2>&1 || { echo "look: could not check out $short"; exit 1; }
		# Seed the target folder with this tree's, so the dependencies are not rebuilt.
		if [ -n "${CARGO_TARGET_DIR:-}" ] && [ -d "$CARGO_TARGET_DIR/release" ]; then
			mkdir -p "$tgt"
			cp -a --reflink=auto "$CARGO_TARGET_DIR/release" "$tgt/" 2>/dev/null
		fi
		echo "look: building $short"
		(cd "$wt" && "$root/tools/lock" build --wait "${LOCK_WAIT:-1800}" -- env CARGO_TARGET_DIR="$tgt" cargo build --release -p remodel) >"$root/out/scratch/look-base/build-$short.log" 2>&1 \
			|| { tail -15 "$root/out/scratch/look-base/build-$short.log"; echo "look: build of $short failed"; exit 1; }
		mkdir -p "$(dirname "$bin")"
		cp "$tgt/release/remodel" "$bin"
		git worktree remove --force "$wt" >/dev/null 2>&1
		rm -rf "$tgt"
	fi
	echo "$bin"
	echo "$short"
}

commit_now() {
	c=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
	[ -z "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] || c="$c+dirty"
	echo "$c"
}

mkdir -p "$root/out/scratch"
work=$(mktemp -d "$root/out/scratch/look.XXXXXX")
trap 'rm -rf "$work"' EXIT
BIN=$REMODEL

case "${1:-}" in
baseline)
	commit=$(commit_now)
	if [ -n "$BASE" ]; then
		info=$(base_binary) || { echo "$info"; exit 1; }
		BIN=$(echo "$info" | tail -2 | head -1)
		commit=$(echo "$info" | tail -1)
		echo "look: baseline of commit $commit (BASE=$BASE)"
	fi
	render "$LOOK_DIR" "$commit"
	echo "look: baseline $commit ready; after a change run: make look-diff"
	;;
diff)
	[ -f "$LOOK_DIR/manifest.tsv" ] || { echo "look: no baseline in $LOOK_DIR; run make look-baseline first"; exit 0; }
	bc=$(sed -n 2p "$LOOK_DIR/manifest.tsv" | cut -f6)
	commit=$(commit_now)
	echo "look: comparing the tree at $commit with the baseline of $bc"
	# Only the baseline's games are rendered.
	GAMES=$(cut -f1 "$LOOK_DIR/manifest.tsv" | sed 1d | sort -u | tr '\n' ' ')
	OLD=$LOOK_DIR/manifest.tsv render "$LOOK_DIR/now" "$commit"
	python3 -I tools/look-diff.py "$LOOK_DIR" "$LOOK_DIR/now" "$LOOK_DIR/diff"
	;;
*)
	echo "usage: look-baseline.sh baseline|diff" >&2
	exit 2
	;;
esac
exit 0
