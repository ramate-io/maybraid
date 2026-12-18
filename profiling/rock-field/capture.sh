#!/usr/bin/env bash
# Run from the disposable worktree, after building durham-playground.
set -euo pipefail
scene=${1:?choose a scene from the review guide}
mode=${2:?choose off, on or debug}
out=${3:?pass a new capture directory}
[[ ! -e "$out" ]] || exit 2
unset MAYBRAID_ROCK_SHORE
size=(--width 960 --height 540)
case "$scene" in
    grove) set -- --seed 42 --cell-size 180 --camera 29552 -99 29077 --target 29532 -101 29049 ;;
    rough) set -- --seed 42 --cell-size 180 --camera 30040 205 29296 --target 29854 25 29417 ;;
    quiet) set -- --seed 71 --cell-size 185 --camera 44861 -262 64985 --target 45065 -387 65136 ;;
    inlet) set -- --seed 1 --cell-size 180 --camera 33923 295 4215 --target 34154 194 4373 ;;
    beach) set -- --seed 71 --cell-size 180 --camera 100247 -492 85837 --target 100108 -556 85628 ;;
    headland) set -- --seed 71 --cell-size 180 --camera 100287 -542 85710 --target 100261 -560 85742 ;;
    reef) set -- --seed 71 --cell-size 180 --camera 100305 -557 85776 --target 100287 -562 85766 ;;
    plan) set -- --seed 71 --cell-size 180 --camera 100278 -454 85759 --target 100264 -561 85745 ;;
    eye) set -- --seed 71 --cell-size 180 --camera 100305 -560.3 85776 --target 100277 -560 85755 ;;
    walk) set -- --seed 42 --cell-size 180 --camera 29552 -99 29077 --target 29532 -101 29049 --camera-end 29549 -99 29073 --frames 8 --fps 2 ;;
    trip) set -- --seed 42 --cell-size 180 --camera 29602 -79 29121 --target 29532 -102 29049 --camera-end 29543 -101 29064 --frames 24 --fps 8 ;;
    *) exit 2 ;;
esac
case "$scene" in
    headland|reef|plan|eye) export MAYBRAID_ROCK_SHORE=100252,85736,0.8,0.6 ;;
    walk|trip) size=(--width 640 --height 360) ;;
esac
export MAYBRAID_EXPERIMENT_TREE_FIELD=gpu MAYBRAID_ROCKS=$mode MAYBRAID_ROCK_STATS=1
"${CARGO_TARGET_DIR:-target}/debug/durham-playground" capture --output "$out" \
    --time 2 --radius 3 --warmup-seconds 3 "${size[@]}" "$@"
