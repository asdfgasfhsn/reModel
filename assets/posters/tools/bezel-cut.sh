#!/bin/sh
# bezel-cut.sh ART.png FRAME.webp : cut the black screen opening out of a generated ink bezel (1672x941) and print the
# opening as the sidecar's `window = x,y,w,h`. The opening is found as the large pure-black area; the fill starts at its
# centre and stops at the art (4% fuzz), so black ink elsewhere stays. Check the printed rectangle: about 384,47,903,677.
set -e
[ $# -eq 2 ] || { echo "usage: bezel-cut.sh ART.png FRAME.webp" >&2; exit 2; }
box=$(magick "$1" -alpha off -colorspace gray -threshold 3% -negate -morphology Open Square:8 -format '%@' info:)
w=${box%%x*}; r=${box#*x}; h=${r%%+*}; r=${r#*+}; x=${r%%+*}; y=${r#*+}
magick "$1" -alpha set -fuzz 4% -fill none -draw "color $((x + w / 2)),$((y + h / 2)) floodfill" -quality 90 "$2"
echo "window = $x,$y,$w,$h"
