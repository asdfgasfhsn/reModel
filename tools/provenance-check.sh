#!/usr/bin/env bash
# Clean-room guard: fails if a tracked file cites another emulator's source code
# (C/C++ source file names, MAME's or Supermodel's source tree or repository)
# more often than tools/provenance-baseline.txt allows. The baseline holds the
# citations that predate this check, in docs being re-derived from the games
# and manuals; lower it as they go, never raise it.
# Usage: tools/provenance-check.sh [--update]   (--update rewrites the baseline: only to lower it)
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=tools/provenance-baseline.txt
PAT='\b[A-Za-z0-9_]+\.(cpp|cxx|ipp|hpp)\b|mame master|mamedev|src/mame/|src/devices/(cpu|sound|video|machine)/|supermodel/src|github\.com/trzy|mednafen'
SELF='^(tools/provenance-check\.sh|tools/provenance-baseline\.txt|Makefile|CLAUDE\.md)$'
now=$(git ls-files -z --cached --others --exclude-standard | grep -zvE "$SELF" | xargs -0 grep -I -c -i -E "$PAT" 2>/dev/null | grep -v ':0$' | awk -F: '{print $NF" "substr($0,1,length($0)-length($NF)-1)}' | sort -k2) || true
if [ "${1:-}" = --update ]; then
    printf '%s\n' "$now" | sed '/^$/d' > "$BASE"
    echo "provenance-check: baseline rewritten ($(wc -l < "$BASE") files)"
    exit 0
fi
fail=0
while read -r n f; do
    [ -z "${f:-}" ] && continue
    allowed=$(awk -v f="$f" '$2==f {print $1}' "$BASE")
    if [ -z "$allowed" ]; then
        echo "provenance-check: $f cites another emulator's source ($n lines); facts come from the games, the hardware and public manuals (CLAUDE.md, clean-room)"
        grep -n -I -i -E "$PAT" "$f" | head -5 | sed 's/^/    /'
        fail=1
    elif [ "$n" -gt "$allowed" ]; then
        echo "provenance-check: $f has $n lines citing another emulator's source, more than the $allowed it had (tools/provenance-baseline.txt)"
        fail=1
    elif [ "$n" -lt "$allowed" ]; then
        echo "provenance-check: $f is down to $n from $allowed: lower tools/provenance-baseline.txt (tools/provenance-check.sh --update)"
    fi
done <<< "$now"
[ "$fail" = 0 ] && echo "provenance-check: ok ($(printf '%s\n' "$now" | sed '/^$/d' | wc -l) files on the baseline still to clean)"
exit "$fail"
