#!/bin/sh
# make replay-check: replay every recording (out/GAME/recordings/*.rmrec and
# out/model3/SET/recordings/*.rmrec, or
# the files named as arguments) exactly and fail if any diverges. Recordings
# are a person's own play and never committed, so with none it skips with a
# note and succeeds. Needs REMODEL (the CLI), ROM and CAP (tools/capped) from
# the Makefile.
set -u
n=0
bad=0
if [ $# -eq 0 ]; then
	set -- out/*/recordings/*.rmrec out/model3/*/recordings/*.rmrec
fi
for f in "$@"; do
	[ -f "$f" ] || continue
	n=$((n + 1))
	echo "== $f"
	log=$(mktemp "${REMODEL_SCRATCH:-out/scratch}/replay-check.XXXXXX" 2>/dev/null || mktemp)
	if $CAP "$REMODEL" --rom "$ROM" --jit replay "$f" >"$log" 2>&1; then
		grep -E '^(frames|state hash|host time|hashes|result)' "$log"
	else
		cat "$log"
		bad=$((bad + 1))
	fi
	rm -f "$log"
done
if [ "$n" = 0 ]; then
	echo "replay-check: no recordings (out/GAME/recordings/*.rmrec): skipped"
elif [ "$bad" != 0 ]; then
	echo "replay-check: $bad of $n recordings diverged or failed"
	exit 1
else
	echo "replay-check: $n recordings replayed to their hashes"
fi
