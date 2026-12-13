#!/bin/sh
# Self-test of `tools/release.sh bench-all` with a fake remodel and a fake
# `make bench`: a full pass, a child that eats its stdin, a failing child, a
# wrong hash and a missing ROM must each give the right verdict.
set -u
cd "$(dirname "$0")/.."
here=$PWD
d=$here/out/scratch/release-test
rm -rf "$d"
mkdir -p "$d/rom/a" "$d/rom/b" "$d/rom/c" "$d/rom/d"
# Fake remodel: `rom-folder` answers the set's own name.
cat >"$d/remodel" <<'F'
#!/bin/sh
while [ $# -gt 0 ]; do [ "$1" = --game ] && g=$2; shift; done
echo "$g"
F
# Fake make: `bench GAME=x` prints a hash; MODE picks a misbehaviour.
cat >"$d/make" <<'F'
#!/bin/sh
for a in "$@"; do case $a in GAME=*) g=${a#GAME=} ;; esac; done
[ "${MODE:-}" = eat ] && [ "$g" = b ] && cat >/dev/null
[ "${MODE:-}" = kill ] && [ "$g" = c ] && exit 143
[ "${MODE:-}" = bad ] && [ "$g" = c ] && { echo "state hash 0000000000000000"; exit 0; }
echo "state hash 000000000000000$g"
F
chmod +x "$d/make" "$d/remodel"
printf 'a 000000000000000a\nb 000000000000000b\nc 000000000000000c\nd 000000000000000d\n' >"$d/hashes"
fail=0
run() { # name want-exit [VAR=value...]
    name=$1 want=$2
    shift 2
    out=$(env "$@" EXPECTED_HASHES="$d/hashes" ROM="$d/rom" MAKE="$d/make" REMODEL="$d/remodel" \
        sh tools/release.sh bench-all 2>&1 </dev/zero)
    got=$?
    if [ "$got" -eq "$want" ]; then
        echo "release-test: $name ok"
    else
        echo "release-test: $name FAILED: exit $got, wanted $want"
        echo "$out" | sed 's/^/    /'
        fail=1
    fi
}
run full 0 MODE=
run eats-stdin 0 MODE=eat
run wrong-hash 1 MODE=bad
run killed-child 1 MODE=kill
rmdir "$d/rom/d"
run missing-rom 1 MODE=
run missing-rom-allowed 0 MODE= ALLOW_MISSING_ROMS=1
rm -rf "$d"
[ "$fail" -eq 0 ] && echo "release-test: all ok"
exit "$fail"
