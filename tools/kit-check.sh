#!/usr/bin/env bash
# The settings kit's guard (docs/ui-kit.md): a page module is made of the kit's
# parts and draws nothing of its own. Fails when a file among the page modules
# calls the painter, takes screen space, builds an egui frame or names a colour
# or a font size on more lines than tools/kit-baseline.txt allows. The baseline
# holds the pages that predate the kit; it only ever shrinks.
# Usage: tools/kit-check.sh [--update]   (--update rewrites the baseline: only to lower it)
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=tools/kit-baseline.txt
SRC=crates/play/src
# Painting, space, frames, colours, font sizes.
PAT='\.painter(_at)?\(|layer_painter|allocate_(exact_size|space|rect|painter|ui|response|at_least)|egui::Frame|Frame::(new|NONE|none)\b|Color32|FontId|FontFamily|RichText|theme::(BG|PANEL_FILL|PANEL_EDGE|RAISED|TEXT|TEXT_2|TEXT_DIM|CYAN|CYAN_LIGHT|BLUE|RED|YELLOW|GREEN|INK)\b|\.size\([0-9]'
pages() {
    git ls-files --cached --others --exclude-standard \
        "$SRC/menu.rs" "$SRC/menu/*.rs" "$SRC/pages.rs" "$SRC/pages/*.rs" "$SRC/launcher.rs" "$SRC/launcher/*.rs" \
        "$SRC/netpage.rs" "$SRC/photo.rs" "$SRC/photo/*.rs" |
        grep -v '/tests\.rs$' | LC_ALL=C sort -u
}
now=$(pages | while read -r f; do
    [ -f "$f" ] || continue
    n=$(grep -c -E "$PAT" "$f" || true)
    if [ "$n" -gt 0 ]; then echo "$n $f"; fi
done)
if [ "${1:-}" = --update ]; then
    printf '%s\n' "$now" | sed '/^$/d' > "$BASE"
    echo "kit-check: baseline rewritten ($(wc -l < "$BASE") files)"
    exit 0
fi
fail=0
while read -r n f; do
    [ -z "${f:-}" ] && continue
    allowed=$(awk -v f="$f" '$2==f {print $1}' "$BASE")
    if [ -z "$allowed" ]; then
        echo "kit-check: $f draws for itself ($n lines); a page is made of the kit's parts (docs/ui-kit.md)"
        grep -n -E "$PAT" "$f" | head -5 | sed 's/^/    /'
        fail=1
    elif [ "$n" -gt "$allowed" ]; then
        echo "kit-check: $f has $n lines drawing for itself, more than the $allowed it had (tools/kit-baseline.txt; docs/ui-kit.md)"
        fail=1
    elif [ "$n" -lt "$allowed" ]; then
        echo "kit-check: $f is down to $n from $allowed: lower tools/kit-baseline.txt (tools/kit-check.sh --update)"
    fi
done <<< "$now"
[ "$fail" = 0 ] && echo "kit-check: ok ($(printf '%s\n' "$now" | sed '/^$/d' | wc -l) files on the baseline still to move to the kit)"
exit "$fail"
