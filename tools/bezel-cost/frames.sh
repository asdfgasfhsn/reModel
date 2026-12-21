#!/bin/bash
# frames.sh OUTDIR: synthetic frames for the bezel cost runs (shape matters, not the art).
#   showcase/  a 1672x941 frame with a 905x679 window, the Top Skater showcase sidecar's layers, lamps and binds
#   images/    showcase plus 7 image layers (as the image-layer demo)
#   worst/     16 lamps, 16 images of 1024 px, 128 binds, wings and a marquee
set -euo pipefail
o=$1; mkdir -p "$o"/{showcase,images,worst}
art() { magick -size 1672x941 plasma:teal-orange -fill none -draw "rectangle 0,0 1671,940" \
  \( -size 1672x941 xc:white -fill black -draw "rectangle 384,47 1288,725" \) -alpha off -compose copy-opacity -composite "$1"; }
art "$o/showcase/topskatr.png"
cat > "$o/showcase/topskatr.txt" <<T
window = 384,47,905,679
lighting = cabinet
layer = spill rows
layer = streaks
keep = bottom 270-400, 540-1110, 1220-1500
lamp = fl1 63,45,48,104 #e4f7ff
lamp = fl2 116,45,48,104 #e4f7ff
lamp = fl3 170,47,48,104 #e4f7ff
lamp = fr1 1564,44,48,104 #e4f7ff
lamp = fr2 1510,45,48,104 #e4f7ff
lamp = fr3 1456,45,48,104 #e4f7ff
lamp = bl 122,13,22,26 #ff3a24
lamp = br 1529,13,22,26 #ff3a24
lamp = dl 302,808,68,68 #ffa028
lamp = dc 1251,808,68,68 #f4f6ff
lamp = dr 1403,808,68,68 #ffa028
bind = fl1,fl2,fl3,fr1,fr2,fr3 game.wipeout 0 1 0.42 0 attack 1800 release 60
bind = fl1,fr1 game.speed 0.0 0.35 0 0.58 smooth 250 add
bind = fl2,fr2 game.speed 0.1 0.5 0 0.58 smooth 250 add
bind = fl3,fr3 game.speed 0.2 0.65 0 0.58 smooth 250 add
bind = bl,br game.time_low 0 1 0 0.9 pulse 1.6 add
bind = dc game.playing 0 1 0.55 0.12 smooth 400
bind = streaks game.speed 0.04 0.7 0.05 1 smooth 200
bind = spill input.start 0 1 0.7 0.7
T
cp "$o/showcase/"* "$o/images/"
for i in 1 2 3 4 5 6 7; do magick -size 120x80 xc:"rgba(255,200,80,0.9)" "$o/images/img$i.png"; echo "image = img$i img$i.png $((200+i*150)),800,120,80" >> "$o/images/topskatr.txt"; echo "bind = img$i input.start 0 1 0.2 1 smooth 60" >> "$o/images/topskatr.txt"; done
art "$o/worst/worst.png"
{ echo "window = 384,47,905,679"; echo "lighting = showroom"; echo "layer = spill rows"; echo "layer = streaks"; echo "wide = wings";
  magick -size 941x941 plasma:navy-red "$o/worst/wing.png"; echo "wing = both wing.png"
  magick -size 1200x120 plasma:gold-black "$o/worst/marquee.png"; echo "marquee = marquee.png"
  for i in $(seq 1 16); do echo "lamp = l$i $((20+i*95)),10,60,60 #ffcc66"; done
  for i in $(seq 1 16); do magick -size 1024x1024 plasma: "$o/worst/i$i.png"; echo "image = i$i i$i.png $((i*90)),760,140,140"; done
  n=0; while [ $n -lt 128 ]; do for i in $(seq 1 16); do [ $n -lt 128 ] || break; t=l$i; [ $((n%2)) = 0 ] || t=i$i
    echo "bind = $t game.speed 0 1 0 1 smooth $((50+n)) add"; n=$((n+1)); done; done; } > "$o/worst/worst.txt"
echo "frames in $o"
