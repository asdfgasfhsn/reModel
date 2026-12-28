#!/bin/sh
# poster-webp.sh SRC.png DEST.webp : a generated poster (1024x1536) as the launcher's size, 600x900 WebP at quality 85.
set -e
[ $# -eq 2 ] || { echo "usage: poster-webp.sh SRC.png DEST.webp" >&2; exit 2; }
magick "$1" -resize 600x900^ -gravity center -extent 600x900 -quality 85 "$2"
