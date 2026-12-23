#!/usr/bin/env bash
# tools/virustotal.sh TAG: upload each file of the GitHub release TAG to
# VirusTotal (API v3, the key in VT_API_KEY), wait for the scans, and put a
# "VirusTotal" section in the release's notes: each file, its detections
# (engines that flagged it / engines that answered) and a link to its report.
# Run by .github/workflows/virustotal.yml after a release, or by hand
# (`make virustotal TAG=vX.Y.Z`). The section replaces an earlier one, so a
# rerun is safe. Detections do not fail the run: they are for a person to
# read (unsigned builds draw the odd false positive). docs/usage.md,
# "Versions and releases".
#
# The free (public) API allows 4 requests a minute and 500 a day, and is for
# workflows that contribute new files, so every file is uploaded, never only
# looked up by hash; calls here are spaced 16 s apart. Uploads are shared
# with VirusTotal's community: only ever run this on public release files.
set -euo pipefail

tag=${1:?usage: tools/virustotal.sh TAG}
: "${VT_API_KEY:?VT_API_KEY is not set}"
api=https://www.virustotal.com/api/v3
gap=${VT_GAP:-16}       # seconds between API calls
max_wait=${VT_MAX_WAIT:-1800} # seconds to wait for the scans

mkdir -p out/scratch
work=$(mktemp -d out/scratch/virustotal.XXXXXX)
trap 'rm -rf "$work"' EXIT

# When the last call was, in a file: vt runs in $(...), a subshell, where a
# variable set is lost (the calls were not spaced until 0.23.0-rc2).
echo 0 >"$work/last"
vt() { # vt CURL-ARGS...: one paced API call, the response on stdout
    local now wait
    now=$(date +%s)
    wait=$(($(cat "$work/last") + gap - now))
    if ((wait > 0)); then sleep "$wait"; fi
    date +%s >"$work/last"
    # No retries by curl: it would wait as long as a 429's Retry-After says,
    # an hour or more.
    curl -sS --fail-with-body --max-time 300 -H "x-apikey: $VT_API_KEY" "$@"
}

gh release download "$tag" -D "$work/files"
rm -f "$work/files/SHA256SUMS.txt"
mapfile -t files < <(cd "$work/files" && ls)
((${#files[@]})) || { echo "virustotal: $tag has no files" >&2; exit 1; }

declare -A sha analysis stats
for f in "${files[@]}"; do
    path=$work/files/$f
    sha[$f]=$(sha256sum "$path" | cut -d' ' -f1)
    url=$api/files
    if (($(stat -c %s "$path") > 32 * 1024 * 1024)); then
        url=$(vt "$api/files/upload_url" | jq -er .data)
    fi
    analysis[$f]=$(vt -F "file=@$path" "$url" | jq -er .data.id)
    echo "virustotal: uploaded $f (${sha[$f]})"
done

deadline=$(($(date +%s) + max_wait))
pending=("${files[@]}")
while ((${#pending[@]})) && (($(date +%s) < deadline)); do
    still=()
    for f in "${pending[@]}"; do
        # A call that fails is asked again on the next round, until the
        # deadline; the file is then "not finished" in the notes.
        if ! r=$(vt "$api/analyses/${analysis[$f]}"); then
            echo "virustotal: no answer for $f yet: $(head -c 200 <<<"$r")" >&2
            still+=("$f")
            continue
        fi
        if [[ $(jq -r .data.attributes.status <<<"$r") == completed ]]; then
            stats[$f]=$(jq -r '.data.attributes.stats
                | "\((.malicious // 0) + (.suspicious // 0)) / \((.malicious // 0) + (.suspicious // 0) + (.undetected // 0) + (.harmless // 0))"' <<<"$r")
            echo "virustotal: $f ${stats[$f]}"
        else
            still+=("$f")
        fi
    done
    pending=("${still[@]}")
done

{
    echo "## VirusTotal"
    echo
    echo "Each file as scanned by [VirusTotal](https://www.virustotal.com) when it was released: engines that flagged it / engines that answered."
    echo
    echo "| File | Detections | Report |"
    echo "| --- | --- | --- |"
    for f in "${files[@]}"; do
        echo "| \`$f\` | ${stats[$f]:-not finished} | [report](https://www.virustotal.com/gui/file/${sha[$f]}) |"
    done
} >"$work/section.md"
cat "$work/section.md"

# The notes as they are, less an earlier VirusTotal section (always last).
gh release view "$tag" --json body -q .body | sed '/^## VirusTotal$/,$d' \
    | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' >"$work/notes.md"
printf '\n' >>"$work/notes.md"
cat "$work/section.md" >>"$work/notes.md"
gh release edit "$tag" --notes-file "$work/notes.md" >/dev/null
echo "virustotal: notes of $tag updated"
((${#pending[@]} == 0)) || { echo "virustotal: not finished in ${max_wait}s: ${pending[*]}" >&2; exit 1; }
