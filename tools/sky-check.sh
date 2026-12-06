#!/bin/sh
# `make sky-check`: whether each Daytona version's sky panorama (the ROM data
# wide views draw the sides from, model2::sky) loads from its ROM, is found in
# the tile map in race frames on each course, and agrees with the columns the
# game streams (`remodel run --sky-log`). Needs the ROMs; about a minute a
# version. Exits 1 if a version loads no panorama, finds it in under 90% of its
# race frames, or has a view column that differs from the ROM's.
#
# Environment (the Makefile sets these):
#   CAP       the memory cap wrapper (tools/capped)
#   REMODEL   the remodel binary
#   ROM       the ROM folder
#   GAMES     versions to check (default: every Daytona set that plays)
#   FROM      first frame counted (default 2600: the race has started on every course)
#   OUT       scratch folder
set -u
: "${REMODEL:?REMODEL is needed}"
: "${ROM:?ROM is needed}"
: "${CAP:=}"
: "${GAMES:=daytona daytonat daytonata daytonas daytonase dayton93}"
: "${FROM:=2600}"
: "${OUT:=out/scratch/sky-check}"
mkdir -p "$OUT"
fail=0
printf '%-10s %-9s %9s %14s %12s\n' version course panoramas 'found/checked' 'columns ok'
for g in $GAMES; do
  for c in "Beginner:" "Advanced:wheel=0xa4@1450-1520," "Expert:wheel=0xe8@1450-1520,"; do
    name=${c%%:*}
    steer=${c#*:}
    log=$OUT/$g-$name.log
    $CAP "$REMODEL" --game "$g" --rom "$ROM" --jit --out "$OUT/$g" --fresh-eeprom \
      --input "coin-start,${steer}gas=0xff@1500-9000,gear1@1500-9000,wheel=0x60@2600-2900" \
      --sky-log "$FROM" run 600000000 0 >"$log" 2>&1
    pano=$(sed -n 's/^sky  *\([0-9]*\) panoramas.*/\1/p' "$log")
    line=$(grep '^sky .*panoramas' "$log")
    checked=$(echo "$line" | sed -n 's/.*: \([0-9]*\) checked, panorama found in \([0-9]*\),.*/\1/p')
    found=$(echo "$line" | sed -n 's/.*: \([0-9]*\) checked, panorama found in \([0-9]*\),.*/\2/p')
    cols=$(sed -n 's/^sky .*: \([0-9]*\) of \([0-9]*\) view columns.*/\1 \2/p' "$log")
    ok=${cols% *}
    all=${cols#* }
    printf '%-10s %-9s %9s %14s %12s\n' "$g" "$name" "${pano:-?}" "${found:-?}/${checked:-?}" "${ok:-?}/${all:-?}"
    if [ -z "$pano" ] || [ "$pano" = 0 ] || [ -z "$found" ] || [ "$checked" = 0 ] \
      || [ $((found * 10)) -lt $((checked * 9)) ] || [ "$ok" != "$all" ] || [ "${all:-0}" = 0 ]; then
      fail=1
    fi
  done
done
[ $fail = 0 ] && echo "sky-check: ok" || echo "sky-check: FAILED (logs in $OUT)"
exit $fail
