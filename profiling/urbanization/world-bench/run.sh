#!/usr/bin/env bash
# Run from the workspace root. Keep separate output directories for different machines and revisions.
set -euo pipefail
out=${1:?usage: run.sh OUTPUT [SEED ...]}
shift
if (( $# == 0 )); then
    set -- 7 17 73
fi
mkdir -p "$out"
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_VSYNC=off
unset MAYBRAID_QUARTER_REFERENCE MAYBRAID_QUARTER_AUDIT
warmup=${WARMUP:-60}
samples=${SAMPLES:-240}
profile=${PROFILE:-perf}
{
    git rev-parse HEAD
    git status --short --untracked-files=no
    rustc --version
    uname -smr
    echo "profile=$profile warmup=$warmup samples=$samples seeds=$*"
} > "$out/run.txt"
for seed in "$@"; do
    cargo run --profile "$profile" --locked -p maybraid-world-playground --example quarters -- \
        "$out" "$seed" "--world-bench=$warmup,$samples" 2>&1 | tee "$out/run-$seed.log"
    python3 "$(dirname "$0")/report.py" --samples "$samples" "$out/quarters-$seed.csv" \
        | tee "$out/summary-$seed.txt"
done
