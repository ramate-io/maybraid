#!/usr/bin/env bash
# Run in the dev shell on a 1920x1080 primary display.
set -euo pipefail
out=${1:?usage: discovery.sh NEW_DIRECTORY}
mkdir "$out"
cargo build --config 'profile.perf.package.maybraid-world.codegen-units=16' --profile perf --locked -p maybraid-world-playground --example quarters
bin=${CARGO_TARGET_DIR:-target}/perf/examples/quarters
export MAYBRAID_FULLSCREEN=1 MAYBRAID_RESOLUTION=1920x1080 MAYBRAID_VISUAL_STYLE=native
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 MAYBRAID_VSYNC=off
unset MAYBRAID_QUARTER_ROUTE MAYBRAID_QUARTER_REFERENCE MAYBRAID_QUARTER_AUDIT
unset MAYBRAID_ROUTE_STILLS MAYBRAID_ROUTE_XZ MAYBRAID_QUARTER_ANNEX MAYBRAID_POSE_SECONDS
git rev-parse HEAD > "$out/revision"
for site in suns iron exchange palm; do
    case "$site" in
        suns) route=sun-cross ;;
        iron) route=iron-nave ;;
        exchange) route=lane ;;
        palm) route=palm-stop ;;
    esac
    export MAYBRAID_HCSG_QUARTER="$site"
    "$bin" "$out/$site-still" 73 --world-bench=90,180 2>&1 | tee "$out/$site-still.log"
    MAYBRAID_QUARTER_ROUTE="$route" "$bin" "$out/$site-walk" 73 "$route" 2>&1 | tee "$out/$site-walk.log"
    grep -q 'END reached=true' "$out/$site-walk.log"
    for run in still walk; do
        grep -q '^HCSG .* GPU=true' "$out/$site-$run.log"
        if grep -qE "ERROR|panicked" "$out/$site-$run.log"; then exit 1; fi
        grep -q '^WINDOW BorderlessFullscreen' "$out/$site-$run.log"
    done
done
python3 "$(dirname "$0")/discovery.py" "$out" | tee "$out/summary.csv"
python3 "$(dirname "$0")/discovery-residents.py" "$out" | tee "$out/residents.csv"
