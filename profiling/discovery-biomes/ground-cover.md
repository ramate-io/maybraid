# Forest floor comparison on maybraid-gpu

Measure the extra cost of filling formerly empty tuft layers, starting with the riparian clearing at spawn. Compare **A** (the squash merge of [#1755](https://github.com/ramate-io/maybraid/pull/1755)) with **B** (the ground-cover PR). Use the same M4 Pro on power, display, macOS version and toolchain. Keep Maybraid frontmost and other profilers closed.

## Build and run

From the candidate checkout, enter `nix develop` and use Bash. Keep the source of B clean. The two revisions share the same assets. The commands below save separate binaries, then run the first matched pair. Check the recorded hashes with the results.

```bash
set -euo pipefail
A=ed843d8e7a8e13b6dead2b33d6cfaac5ebcd3b76
B=$(git rev-parse HEAD)
git cat-file -e "$A^{commit}" || git fetch origin main
run=$(mktemp -d)
git worktree add --detach "$run/source-a" "$A"
build() {
  CARGO_TARGET_DIR="$run/target-$1" cargo build --manifest-path "$2/Cargo.toml" \
    --locked --release -p maybraid --bin maybraid --features bevy/trace_tracy
}
build A "$run/source-a"
build B "$PWD"
printf '%s\n' "$A" "$B" > "$run/revisions"
shasum -a 256 "$run"/target-*/release/maybraid
python3 profiling/discovery-biomes/make-flights.py "$run/scripts" --floors
export MAYBRAID_AGENT_EXCLUSIVE=1 MAYBRAID_AGENT_DIAGNOSTICS=1
export MAYBRAID_FULLSCREEN=1 MAYBRAID_RESOLUTION=1920x1080 MAYBRAID_VISUAL_STYLE=sharp
export MAYBRAID_RENDER_SCALE=1.0 MAYBRAID_VSYNC=off MAYBRAID_SHADOWS=low
export MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_GPU_TRACE_LIMIT=35
unset MAYBRAID_WORLD_RENDER MAYBRAID_SKIP_CAMERA_DRAWS MAYBRAID_SKIP_SHADOW_DRAWS
unset MAYBRAID_GRASS_AUDIT MAYBRAID_TREE_DIAGNOSTICS MAYBRAID_TREE_AUDIT
unset MAYBRAID_FOLIAGE_PATH MAYBRAID_EXPERIMENT_TREE_FIELD
flight() {
  MAYBRAID_BIN="$run/target-$2/release/maybraid" MAYBRAID_SAVES=$(mktemp -d) \
    "profiling/$1-flight.sh" "$3" "floor-$2" "$4"
}
view="$run/scripts/spawn/spawn-slope.jsonl"
flight tracy A "$view" 1
flight tracy B "$view" 1
```

Run Tracy and Metal separately. Use `flight metal B "$view" 1` then `flight metal A "$view" 1` for the GPU pair. Run the reverse order for repeat 2. Each flight waits 30 seconds and scores 30 seconds at paused noon. Inspect the actual camera snapshot after warmup and the measured interval. Restart with longer warmup for both builds if streaming continues.

## Workload and acceptance

Use [all 27 cameras](floor-views.csv). Start with both spawn angles, then the changed jungle, farm, steppe, palm and mountain sites. Finish the other changed cells and the six controls. These are the `spawn`, `changed` and `control` directories under `$run/scripts`. Alternate A/B order across poses. Repeat the two spawn pairs and any regression in reverse order. Also replay `smoke-origin-walk` on each build as an unscored movement check.

- The two spawn poses come from in-world views. The 19 other changed positions are dry regional probes, 15 m above estimated ground. Preflight each for water, clipping, buildings, streaming and visible grass. Record any corrected pose, freeze it in both scripts, and verify positions within 0.1 m and angles within 0.001 rad. Mark invalid pairs explicitly.
- A control has the same forest-cell selection in both builds. Confirm the camera does not include a changing neighbor. Use separate unscored `MAYBRAID_GRASS_AUDIT=draw` runs to check active patches, blades, LOD changes and overflow. Check paths, cultivated rows, shorelines and slopes visually.
- Return paired CSV rows with revisions, view, order, repeat, frames, median/p95/p99 frame ms, frames over 16.67 and 33.33 ms, GPU busy, grass compute and draw time, CPU preparation and peak memory. Use Metal for GPU time. Record unavailable counters and keep traces, logs and matched screenshots outside Git.
- Flag a repeated p95 increase of at least 0.5 ms and 5%, any new sustained miss of 16.67 ms, any overflow or a visible placement regression. Report B minus A with the range across repeats. Rank slowest locations separately from largest regressions.

## Selection audit

With default forest noise (seed 1337), evaluate `ForestSelection::default().layers_for(ForestExtent::from_cell_index(x, z))` for both axes in `-128..128`. Compare each coordinate across revisions. All 24 recipes used to allow an empty tuft roll. Eighteen now always select a grass habitat. Ag Town, Bush and Damas Edge retain occasional openings. The three arid recipes are unchanged.

The 65,536-cell sample had 17,587 empty tuft selections in A and 8,646 in B. All 8,941 changes filled empty selections. Every existing tuft, understory and canopy selection matched. The origin changed from no tufts to CommonTufts under the same riparian canopy. Trap Thicket did not occur in this window and is covered by the recipe test. Three Damas Edge samples cannot establish a regional frequency.

These are selection counts before terrain, water, paths, local grass gaps and rendering distance affect visibility. Some understory recipes also generate grass.

| Forest | Cells | Empty tufts A | Empty tufts B |
| --- | ---: | ---: | ---: |
| AgTown | 601 | 251 | 36 |
| Bush | 4020 | 1361 | 311 |
| DamasEdge | 3 | 1 | 0 |
| FruitPlains | 51 | 6 | 0 |
| Kumulipo | 2203 | 379 | 0 |
| LiamsSummer | 809 | 98 | 0 |
| LushJungle | 5261 | 893 | 0 |
| Meadowland | 3725 | 114 | 0 |
| MiRobles | 5929 | 1170 | 0 |
| OldNevada | 721 | 634 | 634 |
| OldSteppe | 2885 | 678 | 0 |
| OpenTropics | 3130 | 409 | 0 |
| OwlsDesert | 3831 | 3491 | 3491 |
| Riparian | 6324 | 489 | 0 |
| Seceda | 3224 | 675 | 0 |
| SteppeDown | 7667 | 1523 | 0 |
| Storybook | 3320 | 189 | 0 |
| SunsBarren | 4182 | 4174 | 4174 |
| Taiga | 1542 | 355 | 0 |
| TemperateHoly | 545 | 76 | 0 |
| TrapThicket | 0 | — | — |
| UpperPark | 2642 | 239 | 0 |
| Waiguo | 736 | 110 | 0 |
| WestMaui | 2185 | 272 | 0 |
