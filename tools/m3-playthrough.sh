#!/usr/bin/env bash
# A scripted play-through of a Model 3 title (the first-release
# candidates, and the experimental titles' triage), from a coin to the
# end screens (docs/hw/model3.md, "Before it is released";
# each game's page, "Play-through"). The scripts are blind: they hold
# the accelerator and turn the wheel on a timetable, or work the
# buttons in turn, and do not see the screen.
#
#   tools/m3-playthrough.sh SET OUT [EXTRA m3-boot ARGS...]
#
# OUT gets OUT/frames/*.png (a picture every EVERY triggers), OUT/sent.bin
# (the sound commands, for `m3-sound --sent-log`), OUT/boot.txt (m3-boot's
# report) and, for a linked racer, OUT/SET.kept (set to stand alone first).
# REMODEL is the CLI (the Makefile's), run under tools/capped.
# PRINT_KEYS=1 prints the script's keys and does nothing else.
# PICTURES=0 runs the script with no pictures and no sound commands kept
# (for timing it: tools/m3-hitch.sh); JIT_CACHE=DIR gives that run the
# hot-block list in DIR (`remodel --jit-cache`).
set -euo pipefail
set_=${1:?SET}
out=${2:?OUT}
shift 2
extra=("$@")
remodel=${REMODEL:-target/release/remodel}
rom=${ROM:-rom}
every=${EVERY:-60}
mkdir -p "$out/frames"

# Steps a frame: the first board 1,666,668, the later 2,777,780.
first=1666668
later=2777780
parents=()
pre=""        # keys that set a linked cabinet to stand alone, run first
pre_until=0
dials=80,00,00  # the dials at reset: a wheel in the middle, pedals let go
# NAME FROM EVERY TIMES HELD: a switch pressed so many times.
presses() {
    local k sep=""
    for k in $(seq 0 $(($4 - 1))); do printf '%s%d:%s*%d' "$sep" $(($2 + k * $3)) "$1" "$5"; sep=,; done
}
case $set_ in
# A later revision of a title plays by its title's script (vf3d, harleyb,
# oceanhuna: docs/games/vf3a.md, harley.md, oceanhun.md).
vf3a | vf3d)
    per=$first frames=${FRAMES:-9000}
    keys="1300:coin1*4,1340:coin1*4,1400:start1*4,1560:c0*4"
    # Blind attacks: punch, kick, punch, punch with right, kick, punch,
    # every 23 frames, until the game is over; then attract.
    i=0
    for f in $(seq 1600 23 7000); do
        b=(c0 c1 c0 c0+c6 c1 c0)
        keys="$keys,$f:${b[i % 6]}*5"; i=$((i + 1))
    done
    ;;
vs2)
    per=$later frames=${FRAMES:-12000}
    # A coin, start, the first team (Japan); from the kick-off the stick
    # held right 50 frames in 90 and long pass, short pass and shoot in turn
    # every 30 frames, to TIME UP, CONTINUE? and the attract mode.
    keys="800:coin1*4,1000:start1*4,1200:c0*4"
    for f in $(seq 1900 90 11000); do keys="$keys,$f:c6*50"; done
    i=0
    for f in $(seq 1915 30 11000); do
        b=(c0 c2 c1)
        keys="$keys,$f:${b[i % 3]}*5"; i=$((i + 1))
    done
    ;;
scud)
    # scudj, its own program on scud's chips: stands alone from new.
    set_=scudj parents=(scud)
    per=$first frames=${FRAMES:-9000}
    # A coin; the wheel at 0x40 picks the beginner's course and the 911;
    # the accelerator confirms. Then held, the wheel a little left of the
    # middle so the car runs off the right-hand wall.
    keys="2450:coin1*4,2600:dial0=40"
    for f in 2650 2850 3050 3250 3450; do keys="$keys,$f:dial1=c0,$((f + 20)):dial1=30"; done
    keys="$keys,3600:dial1=ff,4000:dial0=60"
    ;;
srally2|srally2x)
    per=$later frames=${FRAMES:-9000}
    keys="1250:coin1*4,1400:start1*4"
    for f in $(seq 1500 150 2550); do keys="$keys,$f:dial1=ff,$((f + 20)):dial1=00"; done
    # The pedal held from the count, the wheel swung on a timetable.
    keys="$keys,2720:dial1=ff"
    i=0
    for f in $(seq 2900 90 7400); do
        w=(60 80 a0 80)
        keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1))
    done
    keys="$keys,7500:dial1=00,7500:dial0=80"
    ;;
daytona2)
    per=$later frames=${FRAMES:-14000}
    pre_until=3000
    pre="$(presses service 400 40 6 5),700:test*5,1400:test*5,$(presses service 1500 30 8 5)"
    pre="$pre,1800:test*5,1900:service*5,1990:test*5,2080:test*5,2170:test*5"
    pre="$pre,$(presses service 2260 30 8 5),2530:test*5,$(presses service 2620 30 5 5),2800:test*5"
    # From a blank cabinet it asks for the clock first (six services and a
    # test, in the keys above); with the clock kept it does not.
    keys="1500:coin1*4"
    for f in 1700 1900 2100 2300 2500 2700; do keys="$keys,$f:start1*4"; done
    keys="$keys,3000:dial1=ff"
    ;;
lemans24)
    per=$first frames=${FRAMES:-14000}
    pre_until=1600
    pre="300:test*4,$(presses service 500 30 7 4),740:test*4,$(presses service 800 30 2 4),900:test*4"
    pre="$pre,$(presses service 1000 30 7 4),1250:test*4,$(presses service 1350 30 4 4),1500:test*4"
    keys="2400:coin1*4,2500:coin1*4,2700:start1*4,2900:start1*4,4300:dial1=ff"
    ;;
harley | harleyb)
    per=$later frames=${FRAMES:-9500}
    keys="600:coin1*4,640:coin1*4,800:start1*4,3300:dial1=ff"
    i=0
    for f in $(seq 3590 120 8000); do
        w=(a0 80 60 80)
        keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1))
    done
    ;;
# The experimental titles (docs/hw/model3.md, "The experimental titles:
# what stands in each's way"): the same kind of blind script, from the
# keys their pages give, as far as each goes.
lostwsga | lostwsgo)
    per=$first frames=${FRAMES:-9000}
    dials=76,6e,7b,6c  # each gun at the picture's middle
    # One coin and a start; a shot every 5 frames, every fifth a reload,
    # until the lives are gone; no continue.
    keys="1500:coin1*5,1560:start1*5"
    i=0
    for f in $(seq 1700 5 5000); do
        if [ $((i % 5)) = 4 ]; then keys="$keys,$f:c0+c1*2"; else keys="$keys,$f:c0*2"; fi
        i=$((i + 1))
    done
    ;;
fvipers2 | fvipers2o)
    per=$later frames=${FRAMES:-12000}
    [ "$set_" = fvipers2 ] || parents=(fvipers2)
    keys="800:coin1*4,1000:start1*4,1300:start1*4"
    # As vf3a's: punch, kick, punch, punch with right, kick, punch; then
    # nothing from frame 4,000, so the computer wins and the game ends.
    i=0
    for f in $(seq 1600 23 4000); do
        b=(c0 c1 c0 c0+c6 c1 c0)
        keys="$keys,$f:${b[i % 6]}*5"; i=$((i + 1))
    done
    ;;
spikeout)
    per=$later frames=${FRAMES:-12000}
    keys="1300:coin1*4,1400:start1*4,1600:start1*4,1800:start1*4"
    # Beat, beat, charge, jump, beat with the stick right, every 20 frames.
    i=0
    for f in $(seq 2000 20 10000); do
        b=(c0 c0 c1 c3 c0+c6 c0+c5)
        keys="$keys,$f:${b[i % 6]}*5"; i=$((i + 1))
    done
    ;;
swtrilgy | swtrilgya | swtrilgyp)
    per=$later frames=${FRAMES:-12000}
    dials=80,80
    # One coin: one credit, so no continue.
    keys="1500:coin1*5,1700:start1*5,1760:start1*5,2000:start1*4,2300:start1*4"
    for f in $(seq 1800 8 11000); do keys="$keys,$f:c5*3"; done
    ;;
oceanhun | oceanhuna)
    per=$later frames=${FRAMES:-12000}
    dials=80,80,80,80
    # Two coins (one credit's worth) and a start; both shots held; no continue.
    keys="1500:coin1*5,1540:coin1*5,1700:start1*5,1760:start1*5,2000:start1*4"
    for f in $(seq 1800 8 11000); do keys="$keys,$f:c0+c1*3"; done
    ;;
lamachin)
    per=$later frames=${FRAMES:-12000}
    dials=80,80,80,80
    keys="1500:coin1*5,1540:coin1*5,1700:start1*5,1760:start1*5,2000:start1*4"
    for f in $(seq 1800 8 11000); do keys="$keys,$f:c0*3"; done
    ;;
dirtdvls)
    per=$later frames=${FRAMES:-12000}
    keys="4000:coin1*4,4100:coin1*4,4300:start1*4,4500:start1*4,4700:start1*4,5000:dial1=ff"
    i=0
    for f in $(seq 5200 90 11000); do
        w=(60 80 a0 80)
        keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1))
    done
    ;;
eca|ecap|ecau|ecaj)
    [ "$set_" = eca ] || parents=(eca)
    per=$later frames=${FRAMES:-12000}
    # ecap takes two coins a credit, the others one.
    keys="3000:coin1*4,3300:start1*4,3600:start1*4,3900:start1*4,4200:start1*4,4500:dial1=ff,4500:start1*4,4800:start1*4"
    [ "$set_" = ecap ] && keys="3000:coin1*4,3100:coin1*4,${keys#3000:coin1\*4,}"
    i=0
    for f in $(seq 5000 90 11000); do
        w=(60 80 a0 80)
        keys="$keys,$f:dial0=${w[i % 4]}"; i=$((i + 1))
    done
    ;;
von2)
    per=$later frames=${FRAMES:-12000}
    keys="6400:coin1*4,6500:start1*4,6700:start1*4,6900:start1*4"
    i=0
    for f in $(seq 7100 20 11500); do
        b=(c0 c0+c5 c1 c0+c6 c0+c7 c0+c4)
        keys="$keys,$f:${b[i % 6]}*5"; i=$((i + 1))
    done
    ;;
magtruck)
    per=$later frames=${FRAMES:-10000}
    keys="2200:coin1*4,2300:start1*4,2400:c0*20"
    # The lever pumped: up and down every 10 frames, the pedal now and then.
    for f in $(seq 2500 20 9500); do keys="$keys,$f:dial0=ff,$((f + 10)):dial0=00"; done
    for f in $(seq 2600 200 9500); do keys="$keys,$f:c0*20"; done
    ;;
skichamp)
    per=$later frames=${FRAMES:-11000}
    # Both dials at 0x80 (a new cabinet's rest is 0x88, its VOLUME
    # SETTING's NEUTRAL; the findings in docs/games/skichamp.md are by these).
    dials=80,80
    keys="1800:coin1*4,1840:coin1*4,1900:start1*4,2000:start1*4,2020:c0*4,2040:start2*4"
    # Inclined left and right on a timetable, the swing with it.
    i=0
    for f in $(seq 2300 60 9500); do
        w=(50 80 b0 80)
        keys="$keys,$f:dial0=${w[i % 4]},$f:dial1=${w[(i + 1) % 4]}"; i=$((i + 1))
    done
    ;;
bass | getbass | bassdx)
    # CAST and SELECT: bits 0 and 1 of the first player's byte in `bass`,
    # 4 and 5 in the other two (their own I/O board's). `bassdx` wants two
    # coins a credit as a new cabinet.
    # The reel's neutral: 0x75 in `bass`, 0x80 in the others (their code).
    c=c0 s=c1 coins="2000:coin1*4" rest=75 reel=a8
    if [ "$set_" != bass ]; then
        parents=(bass) c=c4 s=c5 rest=80 reel=b4
    fi
    [ "$set_" = bassdx ] && coins="$coins,2040:coin1*4"
    per=$first frames=${FRAMES:-12000}
    # The rod, the reel and the stick at rest where a new cabinet's
    # calibration puts them (crates/model3/src/controls.rs; below the
    # reel's neutral 0x75 it turns backwards).
    dials=b1,52,00,$rest,80,85
    keys="$coins,2100:start1*4,2200:$c*8,2230:$s*4,2260:$c*8,2290:$s*4"
    keys="$keys,3000:$c*8,3100:$c*8,3200:$c*8,3300:$c*8"
    # A cast every 500 frames, then the reel turned at a pace bass take
    # (31 or 32: 5/8 of the dial past its neutral) until the next: held in
    # `bass` and `getbass` (with pauses `bass`'s bass get away on the slack
    # line), for 40 frames in each 60 in `bassdx` (held, its line breaks).
    # A bass is hooked and landed in each (docs/games/bass.md,
    # "Play-through").
    for f in $(seq 3400 500 11000); do
        keys="$keys,$f:dial3=$rest,$f:$c*8,$((f + 30)):$c*8,$((f + 150)):dial3=$reel"
        if [ "$set_" = bassdx ]; then
            for g in $(seq $((f + 190)) 60 $((f + 499))); do
                keys="$keys,$g:dial3=$rest,$((g + 20)):dial3=$reel"
            done
        fi
    done
    ;;
*)
    echo "m3-playthrough: no script for $set_" >&2
    exit 2
    ;;
esac

if [ -n "${PRINT_KEYS:-}" ]; then
    # For the player's --keys (a run at the board's speed, with --stats).
    echo "$keys"
    exit 0
fi

run() { tools/capped "$remodel" --rom "$rom" m3-boot "$set_" "${parents[@]}" "$@"; }

kept=()
if [ -n "$pre" ]; then
    # The cabinet set to stand alone by its test menu, as m3-play does
    # (model3::kept::alone), and kept for the run that plays.
    if [ ! -f "$out/$set_.kept" ]; then
        run --ppc-jit --steps $((pre_until * per)) --kept "$out/$set_.kept" --keys "$pre" >"$out/alone.txt"
    fi
    kept=(--kept "$out/$set_.kept")
fi

if [ "${PICTURES:-1}" = 0 ]; then
    cache=()
    [ -n "${JIT_CACHE:-}" ] && cache=(--jit-cache "$JIT_CACHE")
    tools/capped "$remodel" --rom "$rom" "${cache[@]}" m3-boot "$set_" "${parents[@]}" --ppc-jit \
        --steps $((frames * per)) "${kept[@]}" --dials "$dials" --keys "$keys" "${extra[@]}" | tee "$out/boot.txt"
    exit 0
fi

run --ppc-jit --steps $((frames * per)) "${kept[@]}" --dials "$dials" --keys "$keys" \
    --frames "$out/frames" --frames-every "$every" --frames-most 100000 \
    --sent-log "$out/sent.bin" "${extra[@]}" | tee "$out/boot.txt"
