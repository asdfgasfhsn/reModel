#!/bin/sh
# bezel-feather.sh FRAME.webp [PIXELS] : for a frame on a flat ground. Blends the outer 134 px (8%) of each side into that side's own
# edge column (smoothed down its height), in place, and writes FRAME-wing.webp, a 512x941 panel of the same column, so that
# `wide = wings` with `wing = both FRAME-wing.webp seamless` continues the ground past 16:9 with no visible join.
set -e
f="$1"; b="${f%.webp}"; t="$(mktemp -d)"; m="${2:-134}"
w=$(magick identify -format %w "$f"); h=$(magick identify -format %h "$f")
magick "$f" -alpha off -crop 1x${h}+0+0 +repage -blur 0x40 -scale ${m}x${h}! "$t/l.png"
magick "$f" -alpha off -crop 1x${h}+$((w-1))+0 +repage -blur 0x40 -scale ${m}x${h}! "$t/r.png"
magick -size ${h}x${m} gradient:white-black -rotate 270 "$t/ml.png"      # white at the outer edge, black inside
magick "$t/ml.png" -flop "$t/mr.png"
magick "$t/l.png" "$t/ml.png" -alpha off -compose CopyOpacity -composite "$t/lo.png"
magick "$t/r.png" "$t/mr.png" -alpha off -compose CopyOpacity -composite "$t/ro.png"
magick "$f" "$t/lo.png" -gravity West -compose Over -composite "$t/ro.png" -gravity East -compose Over -composite -quality 90 "$t/out.webp"
mv "$t/out.webp" "$f"
magick "$t/l.png" -scale 512x${h}! -quality 90 "$b-wing.webp"
rm -rf "$t"
