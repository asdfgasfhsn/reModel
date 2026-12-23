#!/bin/sh
# Release helpers (`make bench-all`, `make release-tag`; docs/usage.md,
# "Releases").
#
#   tools/release.sh bench-all             bench every set in tools/expected-hashes.txt
#                                          that has ROMs, compare the state hashes
#   tools/release.sh bench-variants        the same for the variants in
#                                          tools/expected-variant-hashes.txt (kept
#                                          apart: not part of a release's gate)
#   tools/release.sh tag X.Y.Z             check everything, then tag vX.Y.Z (never pushes)
#
# A run that checks fewer sets than the list names fails, naming the ones
# never reached; so does a set with no ROMs unless ALLOW_MISSING_ROMS=1.
#
# Environment (the Makefile sets these): ROM (default rom), MAKE, REMODEL
# (the release binary), DRY_RUN (tag: do all the checks but create no tag),
# SKIP_BUILD (tag: skip `make check` and `make release`; for testing this
# script).
#
# tools/expected-hashes.txt: one `set hash` per line, the `state hash` of
# `make bench GAME=set` (the default fixed run). The hashes change when
# emulation changes on purpose: update the line in the same commit.
set -eu
cd "$(dirname "$0")/.."
: "${ROM:=rom}"
: "${MAKE:=make}"
: "${DRY_RUN:=}"
: "${SKIP_BUILD:=}"
expected=${EXPECTED_HASHES:-tools/expected-hashes.txt}
expected_variants=tools/expected-variant-hashes.txt

# Whether `remodel` can load set $1 from the ROMs that are there.
loads() {
    "${REMODEL:-target/release/remodel}" --game "$1" --rom "$ROM" verify >/dev/null 2>&1 </dev/null
}

# Sets in the list (default: the parents') whose ROMs are there. A clone's
# ROMs may be in its parent's folder, so `remodel rom-folder` says where to
# look. They may also be inside its parent's zip (`sfight`'s in `schamp`'s),
# as a variant's are, so with no file of its own (and for the `variants`,
# always) the answer is whether `remodel verify` loads it.
bench_all() {
    list=${1:-$expected} label=${2:-bench-all}
    bad=0 ran=0 skipped= seen=
    # The expected count comes from the file itself, up front, so a loop
    # that stops early (a child eating its stdin, a kill, an unreadable
    # tail of the list) is caught below instead of passing short.
    total=$(grep -cv '^[[:space:]]*\(#\|$\)' "$list") || total=0
    [ "$total" -gt 0 ] || { echo "$label: $list lists no sets" >&2; return 1; }
    # Say so, and fail, when stopped from outside (a timeout's TERM, a hangup).
    trap 'echo "$label: INTERRUPTED after $ran of $total sets: not a pass" >&2; exit 1' HUP INT TERM PIPE
    # The list is read on fd 3 and every child gets /dev/null as stdin, so
    # nothing a game's run does with stdin can eat the rest of the list.
    while read -r set want <&3; do
        case $set in '' | '#'*) continue ;; esac
        if [ "$label" = bench-variants ]; then
            loads "$set" || {
                skipped="$skipped $set"
                continue
            }
        else
            folder=$("${REMODEL:-target/release/remodel}" --game "$set" --rom "$ROM" rom-folder 2>/dev/null) || folder=$set
            if [ ! -e "$ROM/$folder" ] && [ ! -e "$ROM/$folder.zip" ] && [ ! -e "$ROM/$folder.7z" ] && ! loads "$set"; then
                skipped="$skipped $set"
                continue
            fi
        fi
        seen="$seen $set"
        got=$($MAKE --no-print-directory bench GAME="$set" ROM="$ROM" </dev/null | sed -n 's/^state hash *//p' | grep -o '^[0-9a-f]\{16\}' | head -n 1)
        ran=$((ran + 1))
        if [ "$got" = "$want" ]; then
            echo "$label: $set $got ok"
        else
            echo "$label: $set MISMATCH: got ${got:-nothing}, expected $want" >&2
            bad=$((bad + 1))
        fi
    done 3<"$list"
    trap - HUP INT TERM PIPE
    if [ -n "$skipped" ]; then
        if [ -n "${ALLOW_MISSING_ROMS:-}" ]; then
            echo "$label: no ROMs for:$skipped (not checked; ALLOW_MISSING_ROMS is set)"
            total=$((total - $(echo $skipped | wc -w)))
        else
            echo "$label: no ROMs for:$skipped (set ALLOW_MISSING_ROMS=1 to skip them)" >&2
            return 1
        fi
    fi
    if [ "$ran" -ne "$total" ]; then
        missing=
        for s in $(grep -v '^[[:space:]]*\(#\|$\)' "$list" | cut -d' ' -f1); do
            case " $seen $skipped " in *" $s "*) ;; *) missing="$missing $s" ;; esac
        done
        echo "$label: checked $ran of $total sets; never reached:$missing" >&2
        return 1
    fi
    if [ "$bad" -ne 0 ]; then
        echo "$label: $bad of $ran state hashes differ from $list" >&2
        return 1
    fi
    echo "$label: $ran state hashes match $list"
}

die() {
    echo "release-tag: $*" >&2
    exit 1
}

tag() {
    version=${1:-}
    # x.y.z, or a release candidate x.y.z-rcN (published as a pre-release).
    case $version in
        [0-9]*.[0-9]*.[0-9]*) ;;
        *) die "usage: make release-tag VERSION=x.y.z (or x.y.z-rcN)" ;;
    esac
    base=${version%-rc*}
    case $base in *[!0-9.]*) die "VERSION is x.y.z or x.y.z-rcN, digits only (no leading v)" ;; esac
    [ "$base" = "$version" ] || case ${version#"$base"-rc} in
        '' | *[!0-9]*) die "a release candidate is x.y.z-rcN (N a number)" ;;
    esac
    tag=v$version
    git rev-parse -q --verify "refs/tags/$tag" >/dev/null && die "tag $tag already exists"

    # Cheap checks first.
    [ -z "$(git status --porcelain --untracked-files=no)" ] || die "the working tree isn't clean (commit or stash first)"
    cargo_version=$(awk '/^\[workspace.package\]/ { w = 1; next } /^\[/ { w = 0 } w && $1 == "version" { gsub(/"/, "", $3); print $3 }' Cargo.toml)
    [ "$cargo_version" = "$version" ] || die "Cargo.toml's workspace version is ${cargo_version:-missing}, not $version"
    notes=$(awk -v v="$version" '
        /^## / { if (on) exit; split($2, a, " "); on = (a[1] == v); next }
        on { print }' CHANGELOG.md)
    [ -n "$(printf '%s' "$notes" | tr -d ' \n')" ] || die "CHANGELOG.md has no \`## $version\` section with text"

    if [ -z "$SKIP_BUILD" ]; then
        $MAKE check
        $MAKE release
    fi
    REMODEL=${REMODEL:-target/release/remodel}
    export REMODEL
    bench_all || die "state hashes changed: update $expected if that was intended, or fix the change"
    [ -z "$(git status --porcelain --untracked-files=no)" ] || die "the working tree changed during the checks"

    # Subject: the heading's title (`## 0.6.0 (date): title`), as earlier tags have it.
    title=$(sed -n "s/^## $version ([^)]*): *//p" CHANGELOG.md | head -n 1)
    message=$(printf 'reModel v%s%s\n\n%s\n' "$version" "${title:+: $title}" "$(printf '%s\n' "$notes" | sed -e '/./,$!d')")
    if [ -n "$DRY_RUN" ]; then
        echo "release-tag: dry run: would tag $tag at $(git rev-parse --short HEAD) with:"
        printf '%s\n' "$message" | sed 's/^/    /'
        return 0
    fi
    git tag -a "$tag" -m "$message"
    echo "release-tag: tagged $tag at $(git rev-parse --short HEAD). Nothing was pushed; to publish:"
    echo "    git push origin HEAD $tag"
}

case ${1:-} in
    bench-all) bench_all ;;
    bench-variants) bench_all "$expected_variants" bench-variants ;;
    tag) tag "${2:-}" ;;
    *) die "usage: tools/release.sh bench-all | bench-variants | tag X.Y.Z[-rcN]" ;;
esac
