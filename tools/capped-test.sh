#!/bin/sh
# Tests of tools/capped (`make capped-test`): a command under the cap runs as
# it would alone, one over it is killed, and so is what it started.
set -u
here=$(cd "$(dirname "$0")" && pwd)
capped="$here/capped"
bad=0
check() { n=$1; shift; if "$@"; then echo "ok    $n"; else echo "FAIL  $n"; bad=1; fi; }
# Takes $1 MiB, touches it all, holds it for $2 s.
eat='import sys,time
b=bytearray(int(sys.argv[1])<<20)
b[::4096]=b"x"*len(b[::4096])
time.sleep(float(sys.argv[2]))'

MEMCAP=512M "$capped" sh -c 'exit 5'; rc=$?
check "the command's exit code passes through" test $rc = 5
got=$(echo in | MEMCAP=512M "$capped" sh -c 'cat; echo "$1"' - 'a  b')
check "its input, output and arguments too" test "$got" = "in
a  b"
MEMCAP=512M "$capped" python3 -I -c "$eat" 64 0.5; rc=$?
check "a command under the cap runs" test $rc = 0
MEMCAP= "$capped" python3 -I -c "$eat" 300 0.3; rc=$?
check "an empty MEMCAP is no cap" test $rc = 0

if [ "$(uname)" != Darwin ] && ! systemd-run --user --scope --quiet true >/dev/null 2>&1; then
    echo "skip  the cap itself: no systemd user session here, so there is none"
else
    MEMCAP=128M "$capped" python3 -I -c "$eat" 300 20 2>/dev/null; rc=$?
    check "one over the cap is killed (137)" test $rc = 137
    # What ends the shell above it differs: systemd stops the rest of the
    # scope (143), the macOS watcher kills it all (137).
    pid=$(mktemp)
    MEMCAP=128M "$capped" sh -c 'python3 -I -c "$1" 300 20 & echo $! > "$2"; wait $!; exit $?' - "$eat" "$pid" 2>/dev/null; rc=$?
    check "one over the cap ends the command that started it" test $rc = 137 -o $rc = 143
    n=0
    while kill -0 "$(cat "$pid")" 2>/dev/null && [ $n -lt 20 ]; do sleep 0.1; n=$((n + 1)); done
    check "...and is gone itself" sh -c "test -s '$pid' && ! kill -0 \$(cat '$pid') 2>/dev/null"
    rm -f "$pid"
fi
MEMCAP=512M "$capped" sleep 20 & h=$!
sleep 1; kill -TERM $h; wait $h 2>/dev/null; rc=$?
check "a stop signal reaches it (143)" test $rc = 143
if [ $bad = 0 ]; then echo "capped-test: all passed"; else echo "capped-test: FAILED"; fi
exit $bad
