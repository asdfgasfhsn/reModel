#!/usr/bin/env bash
# The settings kit's guard (docs/ui-kit.md): a page module is made of the kit's
# parts and draws nothing of its own. Fails on a line among the page modules
# that calls the painter, takes screen space, builds an egui frame or shape,
# adds an egui widget or a menu row, or names a colour or a font size, unless
# tools/kit-baseline.txt lists that very line for that file. The baseline is
# what the pages that predate the kit draw; lines only ever leave it.
# Usage: tools/kit-check.sh [--update]   (--update rewrites the baseline: only to remove lines)
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
BASE=tools/kit-baseline.txt
SRC=crates/play/src
# Painting, space, frames, shapes, widgets, colours, font sizes.
PAT='\.painter(_at)?\(|layer_painter|allocate_(exact_size|space|rect|painter|ui|response|at_least)|egui::Frame|Frame::(new|NONE|none)\b|(^|[^"A-Za-z0-9_])(Stroke|Shape)\b|\bui\.(button|small_button|label|colored_label|heading|add|add_sized|add_enabled|checkbox|selectable_label|radio_value|separator)\(|theme::menu_row|Color32|FontId|FontFamily|RichText|theme::(BG|PANEL_FILL|PANEL_EDGE|RAISED|TEXT|TEXT_2|TEXT_DIM|CYAN|CYAN_LIGHT|BLUE|RED|YELLOW|GREEN|INK)\b|\.size\([0-9]'
pages() {
    git ls-files --cached --others --exclude-standard \
        "$SRC/menu.rs" "$SRC/menu/*.rs" "$SRC/pages.rs" "$SRC/pages/*.rs" "$SRC/launcher.rs" "$SRC/launcher/*.rs" \
        "$SRC/netpage.rs" "$SRC/photo.rs" "$SRC/photo/*.rs" "$SRC/figure.rs" |
        grep -v '/tests\.rs$' | sort -u
}
# Every drawing line as "file<TAB>line", sorted, repeats kept.
now() {
    pages | while read -r f; do
        [ -f "$f" ] || continue
        grep -E "$PAT" "$f" | sed -E 's/^[[:space:]]+//; s/[[:space:]]+$//' | sed "s|^|$f\t|" || true
    done | sort
}
# A test's folders stay in test code: a player that read one would find no
# devices and write its own to it.
strays=$(git ls-files --cached --others --exclude-standard "$SRC" | grep '\.rs$' | grep -v '[/_]tests\.rs$' |
    xargs awk 'FNR == 1 { t = 0; p = 0 }
        /^#\[cfg\(test\)\]$/ { p = 1; next }
        p && /^(pub(\([a-z]+\))? )?mod [a-z_]+ \{/ { t = 1 }
        { p = 0 }
        !t && /remodel-test|no-such-folder/ { print FILENAME ":" FNR ": " $0 }
        /^}/ { t = 0 }')
if [ -n "$strays" ]; then
    echo "kit-check: a test's folder is named outside test code:"
    printf '%s\n' "$strays" | sed 's/^/    /'
    exit 1
fi
# Shapes (docs/ui-kit.md): no corner of a box over 4, none written as a number
# over it anywhere the menus are drawn.
round=$(grep -nE '(fill|outline|focus|rect_filled|rect_stroke)\([A-Za-z_.() *0-9]+, ([5-9]|[1-9][0-9])\.[0-9]+( \* s)?,|RADIUS: f32 = ([5-9]|[1-9][0-9])\.|corner_radius\(([5-9]|[1-9][0-9])\.' \
    "$SRC"/kit/*.rs "$SRC"/theme.rs "$SRC"/menu.rs "$SRC"/menu/*.rs "$SRC"/pages/*.rs "$SRC"/launcher/*.rs "$SRC"/figure.rs || true)
if [ -n "$round" ]; then
    echo "kit-check: corners are 4 on boxes and 2 on small parts (docs/ui-kit.md, \"Shapes\"):"
    printf '%s\n' "$round" | sed 's/^/    /'
    exit 1
fi
found=$(now)
count() { sed '/^$/d' | wc -l; }
if [ "${1:-}" = --update ]; then
    printf '%s\n' "$found" | sed '/^$/d' > "$BASE"
    echo "kit-check: baseline rewritten ($(count < "$BASE") lines)"
    exit 0
fi
new=$(comm -23 <(printf '%s\n' "$found" | sed '/^$/d') <(sort "$BASE"))
gone=$(comm -13 <(printf '%s\n' "$found" | sed '/^$/d') <(sort "$BASE") | count)
if [ -n "$new" ]; then
    echo "kit-check: a page draws for itself; it is made of the kit's parts (docs/ui-kit.md):"
    printf '%s\n' "$new" | head -20 | sed 's/\t/: /; s/^/    /'
    exit 1
fi
if [ "$gone" -gt 0 ]; then
    echo "kit-check: $gone lines of tools/kit-baseline.txt are gone from the pages: remove them (tools/kit-check.sh --update)"
fi
echo "kit-check: ok ($(printf '%s\n' "$found" | count) lines on the baseline still to move to the kit)"
