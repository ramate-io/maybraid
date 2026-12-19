#!/usr/bin/env bash
# Keep the two source stacks independent. Only write inside a new worktree.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
dest=${1:?pass a new absolute worktree path}
[[ "$dest" = /* && ! -e "$dest" ]] || { echo "Expected a new absolute path" >&2; exit 2; }
terrain=a2b3415fa425a43d9c6b9fb3d20978a1907a9c97
git cat-file -e "$terrain^{commit}" 2>/dev/null || git fetch origin "$terrain"
patch=$PWD/profiling/rock-field/review.patch
git worktree add --detach "$dest" HEAD
cd "$dest"
t=maybraid/world/layers/terrain
git restore --source="$terrain" -- "$t"/{durham,durham-playground,watersheds,stamps} \
    "$t"/shaders/src/{refraction_water,water_disturbance}.{rs,wesl} \
    util/render-item/src/mesh{.rs,/handle.rs,/cache/mesh/disk.rs}
git restore --source=HEAD -- "$t"/durham/src/terrain/{coast,config}.rs
git apply --unidiff-zero "$patch"
echo "Combined review worktree is ready at $dest"
