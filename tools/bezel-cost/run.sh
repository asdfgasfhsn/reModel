#!/bin/bash
# run.sh [SECS]: bezel surround cost on this machine's GPU. Run from the repo root after `make agent-setup`.
# Needs: the hook in crates/play/src/draw.rs (REMODEL_COST_DUMP), sway, ImageMagick, Top Skater's ROM in rom/.
set -euo pipefail
secs=${1:-45}; root=$(pwd); out=$root/out/scratch/bezel-cost; frames=$out/frames
. out/agent.env 2>/dev/null || true; export CARGO_TARGET_DIR
cargo build --release -p remodel-play
play=$(realpath -m "${CARGO_TARGET_DIR:-$root/target}/release/remodel-play")
bash tools/bezel-cost/frames.sh "$frames"
one() { # NAME FRAMEDIR|- WxH ARGS...
  local name=$1 fdir=$2 size=$3; shift 3
  [[ -z ${ONLY:-} || $name =~ $ONLY ]] || return 0; local d=$out/runs/$name-$size; rm -rf "$d"; mkdir -p "$d"
  cat > "$d/inner.sh" <<IN
#!/bin/bash
mkdir -p "\$XDG_DATA_HOME/remodel/bezels"
[[ $fdir == - ]] || cp $fdir/* "\$XDG_DATA_HOME/remodel/bezels/"
export REMODEL_COST_DUMP=$d/cost.txt
exec $root/tools/capped $play --rom $root/rom --game topskatr --no-splash --input coin-start --overlay compact --perf-log $d/perf.log --seconds $secs "\$@"
IN
  chmod +x "$d/inner.sh"
  tools/lock render --wait 600 -- tools/headless-sway -r ${size}@60Hz -t $((secs+90)) -- "$d/inner.sh" "$@" > "$d/stdout.log" 2>&1 || echo "exit $?" >> "$d/stdout.log"
}
for sz in ${SIZES:-1920x1080 2560x1080 3840x2160}; do
  one a-off - $sz --bezel off --edge-glow off
  one a2-off-4x3 - $sz --bezel off --edge-glow off --aspect 4:3
  one b-builtin-4x3 - $sz --bezel auto --aspect 4:3
  one c-showcase $frames/showcase $sz --bezel topskatr.png --lighting subtle --edge-glow auto
  one d-images $frames/images $sz --bezel topskatr.png --lighting subtle --edge-glow auto
  one f-lightoff $frames/showcase $sz --bezel topskatr.png --lighting off --edge-glow auto
  one g-glowoff-lightoff $frames/showcase $sz --bezel topskatr.png --lighting off --edge-glow off
done
[[ -z ${ONLY:-} || e-worst =~ $ONLY ]] && one e-worst $frames/worst 3840x2160 --bezel worst.png --bezel-fill wings --edge-glow auto
python3 tools/bezel-cost/analyse.py "$out" | tee "$out/table.txt"
