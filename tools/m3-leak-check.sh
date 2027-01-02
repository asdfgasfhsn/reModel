#!/bin/bash
# What a Model 3 session leaves behind in the player: start GAME from the
# launcher, let it end, and start it again, CYCLES times in one process (in a
# hidden window, tools/hidden-play), then read the memory each session's
# "model 3 SET: ended" line gives and say how it grew.
#
#   tools/m3-leak-check.sh [GAME] [CYCLES]
#
# Each session is a scripted run (REMODEL_M3_ARGS: --frames FRAMES --fast,
# FRAMES default 300; M3_ARGS added, as --run-ahead 2) started by the
# launcher's accept, pressed every EVERY seconds (default 5; the set is
# selected when the launcher comes back). The first session is left out
# of the growth: what it makes once (the translation workers' arenas, the
# caches of a set) stays. glibc's per-thread arenas then keep more over
# about 30 sessions (their free tops, docs/play.md "The launcher"), so the
# last half's growth is said too.
#
# The window presents in mailbox mode (--present mailbox), which a hidden
# window can't stall: under vsync it would get about an image a second, and
# the launcher would configure its surface again every 15 s
# (draw::recover_surface), each time leaving the old swapchain's images in
# the process's shared memory on the NVIDIA driver, which grows with the
# time spent hidden, not with the sessions. "shared" says if that happens.
set -euo pipefail
cd "$(dirname "$0")/.."
game=${1:-vf3a}
cycles=${2:-16}
every=${EVERY:-5}
frames=${FRAMES:-300}
secs=$((15 + every * (cycles + cycles / 2 + 2)))
((secs <= 600)) || secs=600
nav=$(seq 0 $(((secs - 15) / every)) | awk -v e="$every" '{printf "%saccept@%d", (NR > 1 ? "," : ""), 10 + e * $1}')
mkdir -p out/scratch
log=$(mktemp "$PWD/out/scratch/m3-leak-XXXXXX.log")
HIDDEN_LOG=$log REMODEL_M3_ARGS="--frames $frames --fast${M3_ARGS:+ $M3_ARGS}" \
    tools/hidden-play "$secs" --game "$game" --no-splash --present mailbox --nav "$nav" > /dev/null || true
python3 - "$log" "$cycles" << 'EOF'
import re, sys
lines = open(sys.argv[1], errors="replace").read().splitlines()
want = int(sys.argv[2])
pat = re.compile(r"ended after .*\((\d+) MB resident: ([\d.]+) MB heap, (\d+) MB shared\)")
rows = [tuple(float(x) for x in m.groups()) for m in map(pat.search, lines) if m]
for l in lines:
    if "panic" in l or "stopped after" in l:
        print(l)
if not rows:
    print(f"m3-leak-check: no session ended (log: {sys.argv[1]})")
    sys.exit(1)
print(" session  resident    heap  shared  resident less shared")
for n, (r, h, s) in enumerate(rows, 1):
    print(f"{n:8} {r:9.0f} {h:7.1f} {s:7.0f} {r - s:21.0f}")
def slope(part, f):
    # A least-squares line through the sessions: one high or low end (a
    # session ended mid-allocation) does not make it.
    n = len(part)
    xs, ys = range(n), [f(r) for r in part]
    mx, my = (n - 1) / 2, sum(ys) / n
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum((x - mx) ** 2 for x in xs)
def say(label, part):
    print(f"{label}, a session: resident {slope(part, lambda r: r[0]):+.1f} MB, "
          f"heap {slope(part, lambda r: r[1]):+.2f} MB, shared {slope(part, lambda r: r[2]):+.1f} MB, "
          f"resident less shared {slope(part, lambda r: r[0] - r[2]):+.1f} MB")
if len(rows) >= 3:
    say(f"from session 2 to {len(rows)}", rows[1:])
if len(rows) >= 8:
    # glibc's arenas fill over the first sessions and then stay: the second
    # half's growth says whether it goes on.
    say(f"the last {len(rows) - len(rows) // 2} sessions", rows[len(rows) // 2:])
if len(rows) < want:
    print(f"(only {len(rows)} of {want} sessions ended in the time; EVERY= more seconds between starts)")
print(f"log: {sys.argv[1]}")
EOF
