#!/bin/sh
# `make sky-check`: whether each game's sky panorama (the ROM data wide views
# draw the sides from, model2::sky) loads from its ROM, is found in the tile
# map in play, and agrees with the columns the game streams (`remodel run
# --sky-log`). Needs the ROMs; a minute or two a Daytona course, several
# minutes a version of the other games. Exits 1 if a version loads no
# panorama, finds it in too few of its frames, or has a view column that
# differs from the ROM's more often than the game's own overlays explain.
#
# Daytona's versions are run on three courses (steering from frame 1450).
# The other games (vf2 and its versions, bel, desert, fvipers, doa) are run
# on their coin-start play: what they reach in that run is what is checked.
#
# Environment (the Makefile sets these):
#   CAP       the memory cap wrapper (tools/capped)
#   REMODEL   the remodel binary
#   ROM       the ROM folder
#   GAMES     versions to check (default: every Daytona set that plays; `all`
#             adds vf2 vf2o vf2a vf2b bel desert fvipers doa doaa)
#   FROM      first frame counted (default per game: 2600 for Daytona, where
#             the race has started on every course)
#   OUT       scratch folder
set -u
: "${REMODEL:?REMODEL is needed}"
: "${ROM:?ROM is needed}"
: "${CAP:=}"
: "${GAMES:=daytona daytonat daytonata daytonas daytonase dayton93}"
: "${OUT:=out/scratch/sky-check}"
[ "$GAMES" = all ] && GAMES="daytona daytonat daytonata daytonas daytonase dayton93 vf2 vf2o vf2a vf2b bel desert fvipers doa doaa"
mkdir -p "$OUT"
fail=0
printf '%-10s %-9s %9s %14s %12s\n' version course panoramas 'found/checked' 'columns ok'

# check GAME NAME INPUT STEPS FROM MINFOUND(%) MINCOLS(%)
check() {
  g=$1 name=$2 input=$3 steps=$4 from=$5 minfound=$6 mincols=$7
  log=$OUT/$g-$name.log
  $CAP "$REMODEL" --game "$g" --rom "$ROM" --jit --out "$OUT/$g" --fresh-eeprom \
    --input "$input" --sky-log "${FROM:-$from}" run "$steps" 0 >"$log" 2>&1
  pano=$(sed -n 's/^sky  *\([0-9]*\) panoramas.*/\1/p' "$log")
  line=$(grep '^sky .*panoramas' "$log")
  checked=$(echo "$line" | sed -n 's/.*: \([0-9]*\) checked, panorama found in \([0-9]*\),.*/\1/p')
  found=$(echo "$line" | sed -n 's/.*: \([0-9]*\) checked, panorama found in \([0-9]*\),.*/\2/p')
  cols=$(sed -n 's/^sky .*: \([0-9]*\) of \([0-9]*\) view columns.*/\1 \2/p' "$log")
  ok=${cols% *}
  all=${cols#* }
  printf '%-10s %-9s %9s %14s %12s\n' "$g" "$name" "${pano:-?}" "${found:-?}/${checked:-?}" "${ok:-?}/${all:-?}"
  if [ -z "$pano" ] || [ "$pano" = 0 ] || [ -z "$found" ] || [ "$checked" = 0 ] \
    || [ $((found * 100)) -lt $((checked * minfound)) ] || [ -z "$ok" ] || [ "${all:-0}" = 0 ] \
    || [ $((ok * 100)) -lt $((all * mincols)) ]; then
    fail=1
  fi
}

for g in $GAMES; do
  case $g in
    daytona*|dayton93)
      for c in "Beginner:" "Advanced:wheel=0xa4@1450-1520," "Expert:wheel=0xe8@1450-1520,"; do
        steer=${c#*:}
        check "$g" "${c%%:*}" "coin-start,${steer}gas=0xff@1500-9000,gear1@1500-9000,wheel=0x60@2600-2900" 600000000 2600 90 100
      done ;;
    # vf2: a bolt of lightning in the colosseum is drawn over the sky's map
    # (docs/games/vf2.md), so a few columns differ from the ROM's.
    vf2*) check "$g" play coin-start 1800000000 1500 85 99 ;;
    bel) check "$g" play coin-start 1200000000 1500 85 99 ;;
    desert) check "$g" play coin-start 1200000000 1500 85 99 ;;
    # fvipers: menus and the load before the fight hold other art in the map.
    fvipers) check "$g" play coin-start 1200000000 1500 85 99 ;;
    # doa: while the camera pans, the columns the game has not streamed yet
    # are not the ROM's; and a frame is found only once the blocks in view
    # have shown in the map (their tile base is learned from it), about 58%
    # of the frames checked.
    doa|doaa) check "$g" play coin-start 1200000000 1500 50 95 ;;
    *) echo "sky-check: no scenario for $g"; fail=1 ;;
  esac
done
[ $fail = 0 ] && echo "sky-check: ok" || echo "sky-check: FAILED (logs in $OUT)"
exit $fail
