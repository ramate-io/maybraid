# Benchmark Discovery across the biome survey

For the follow-up on forest floors, use the [ground-cover GPU handoff](ground-cover.md) and its separate camera list.

Measure the cost of the complete biome pass on a native GPU. Identify which regions miss a 60 Hz frame budget, which changed most against the old world, and whether the limiting work is GPU shading, CPU preparation, streaming or presentation. Preserve the visual changes during measurement. Return a ranked report before tuning.

Use the [view list](views.csv) and the [survey notes](../../maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes/README.md). Each nonempty `reference` is relative to the [archived gallery](https://github.com/ramate-io/maybraid/tree/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes). The PNGs document composition and camera placement. Use fresh captures from **both** builds to validate the workload.

## Coverage

| Group | Views | Assignment |
| --- | ---: | --- |
| Primary | 20 | Time these first. They cover all 12 regions with recorded cameras, including the second jungle, orchard and palm sites. |
| Probe | 11 | Validate one additional location for every remaining recipe in the original dry-land survey. Include each validated pose in the benchmark. |
| Extended | 30 | Complete every other unique recorded pose, including the formation close-ups. Keep a result or a specific blocker for each row. |

The 50 recorded poses come from the four survey camera tables. Identical positions **and** angles count once across revisions. Region names group nearby views. Open Tropics is the camera location for the distant Storybook views. The 11 proposed probes come from seed 42 regional terrain samples, with cameras 15 m above estimated ground. Verify the live biome, ground, water, view and vegetation before scoring. Damas Edge had only one dry sample. Record corrections in a frozen run copy of the CSV, regenerate the scripts, and apply the same pose to both builds.

| Regions and key views | What to inspect |
| --- | --- |
| Storybook and Open Tropics · `storybook`, `story-far`, `story-low` | Close canopy depth and the 1.44 km skyline. Check continuity of forked silhouettes and colour across the distant tree transition. |
| Kumulipo and West Maui · `pair`, `island-full`, `overhead`, `east-island`, `coral` | Palm frond coverage from below and above, alpha cutouts, shadow cost, tropical understory. |
| Lush Jungle and Temperate Holy · `undergrowth`, `jungle`, `jungle-valley` | Layered crowns, visibility, depth rejection and worst-case fragment work. |
| Riparian, Liam’s Summer, Steppe Down and Meadowland · `bay-slope-tall`, `strand-tall` | Reeds, elephant grass and short-grass control. Compare selected sites, cards, overflow and shaded pixels. |
| Mi Robles, Upper Park, Bush, Old Nevada and Old Steppe | Oak density, scrub, slope coverage and open-ground controls. |
| Seceda and Taiga · `alpine-ridge`, `treeline`, `taiga-slope` | Long sightlines, conifer coverage, shadow passes and rocky terrain. |
| Fruit Plains, Ag Town and Waiguo · `bloom`, `orchard-valley`, `vine-hill` | Orchard and vineyard rows, grove admission and settlement generation. |
| Owl’s Desert, Sun’s Barren and Damas Edge · `great-ridge`, `lee`, `crag-line`, `crescent` | Bare-ground shading, broad terrain dunes, detail ridges, rocks and their shadows. |

## Comparison protocol

1. **A** is the pre-survey revision `a209e20aba0bb68232526913f9da17a45378c99d`. **B** is the complete biome pass, including untracked source files such as `dune.rs` if still uncommitted. Build isolated release binaries using the same toolchain, dependencies, features and assets. Record source revisions, any working diff and new files, binary hashes, GPU, driver, OS, CPU, RAM and power mode. The two builds may share a Git HEAD. Verify binary provenance independently.
2. Use the normal game with standard streaming budgets, seed 42, fresh saves, paused noon, fullscreen 1920 × 1080 Sharp, Low shadows, proxy canopy shadows, retained GPU vegetation and VSync off. Verify actual render dimensions, present mode and camera FOV. Keep the game frontmost and the machine idle. Exclude software adapters. Record cold launch to first usable view separately from warm frame pacing.
3. Preflight one unscored run per pose and build. Confirm terrain, foliage, water and buildings have settled. Check camera readbacks within 0.1 m and 0.001 rad of the request. Log generation failures, especially in West Maui, Ag Town, Lush Jungle and Fruit Plains. If content is still arriving, extend warmup equally. If a camera clips terrain or buildings differ because generation failed, flag the pair and rerun or report it as incomparable. Intentional differences in vegetation and dunes belong in the comparison.
4. Run one adjacent A/B pair per view with Tracy, alternating which build goes first across views. Run separate native GPU pairs for every primary and probe view and any flagged extended view. Repeat in reverse order for the key palm, grass, skyline, jungle, mountain, vineyard and desert views and every suspected regression. If direction changes or repeats are noisy, add two more pairs. Label single pairs exploratory. Never pool distinct poses or compare all of A against a later block of B.
5. Each still script warms for at least 30 s, reads the camera, marks a 30 s stationary window and reads it again. Use the full marked Tracy interval. For Metal, verify attachment coverage and compare the same central 15 s of steady frames in each run, excluding attachment and shutdown. Record the actual sample duration and frame count. Reject missing labels, dropped trace data, camera drift, failed commands and focus or power-state changes. Keep screenshots and diagnostic readbacks outside timing.

## Running a still view

From the repository root inside the development shell, follow the [profiling setup](../README.md). Build each source separately with `cargo build -p maybraid --release --features bevy/trace_tracy`. Save immutable copies. Set `BASE` and `CANDIDATE` to their absolute paths. Use the same script for each pair. The leading `start` command overrides the flight wrappers’ origin spawn.

```bash
run=$(mktemp -d)
python3 profiling/discovery-biomes/make-flights.py "$run/scripts"
export MAYBRAID_AGENT_DIAGNOSTICS=1 MAYBRAID_AGENT_EXCLUSIVE=1
export MAYBRAID_FULLSCREEN=1 MAYBRAID_RESOLUTION=1920x1080 MAYBRAID_VISUAL_STYLE=sharp
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_VSYNC=off
unset MAYBRAID_GRASS_AUDIT MAYBRAID_TREE_DIAGNOSTICS MAYBRAID_ROCK_STATS
unset MAYBRAID_WORLD_RENDER MAYBRAID_EXPERIMENT_TREE_FIELD MAYBRAID_RENDER_SCALE
view="$run/scripts/primary/bay-slope-tall.jsonl"
MAYBRAID_SAVES=$(mktemp -d) MAYBRAID_BIN="$BASE" profiling/tracy-flight.sh "$view" base 1
MAYBRAID_SAVES=$(mktemp -d) MAYBRAID_BIN="$CANDIDATE" profiling/tracy-flight.sh "$view" candidate 1
```

On macOS repeat the pair with [metal-flight.sh](../metal-flight.sh) and `MAYBRAID_GPU_TRACE_LIMIT=35`. On other native hardware use the platform GPU profiler and name it in the report. Tracy CPU zones and geometry counts cannot establish GPU execution time. For longer settling, generate a new directory with `--warmup 60`. The [generator](make-flights.py) creates stationary scripts only. Keep raw logs and traces in the ignored `profiling/captures/` directory.

## Moving workloads

Record separate repeatable routes using the [agent commands](../../maybraid/agent/README.md) and [traversal example](../../maybraid/agent/scripts/biome-traverse.jsonl). For each route save the exact script and verify positions at both ends. Do a warm outbound and return pass in both capture orders. Separate first traversal from revisits. Keep the player and streaming focus together on ground routes. Reject stuck or divergent paths. Never time a teleport as travel.

- At Western Bay and Liam’s Summer, approach a marked tall bed from 220 m to 60 m and back at fixed yaw. Check the 200 m outer limit, 134 m ordinary cutoff and approximately 91 m ground wash transition. Repeat on short meadow grass.
- From `story-far`, move east from X 131360 to 132060 at Z −14400, Y 712 m. Keep the surveyed ridge centred. Measure the 1,060–900 m proxy transition relative to the Storybook survey point. Confirm nearby geometry streams in as the camera advances.
- In Kumulipo, jungle, Seceda, Ag Town and Owl’s Desert, preflight a traversable 200 m corridor per region. Cross a grove or terrain tile boundary, turn through 180° and return. Include a palm canopy, dense understory, treeline, vineyard edge and dune crest respectively. Track stalls, pop-in and retained memory after return.

## Report and decision

Return one row per view or route, build, profiler and repeat. Include the scenario, run order, valid frame count, median, p95, p99 and worst application frame gap in ms, percentage over 16.67 ms, counts over 33.33 and 50 ms per minute, and process footprint. Report GPU busy per frame as the union of active intervals, plus prepass, opaque, vegetation compute, terrain and shadow costs where labels allow. Report CPU main, extraction, preparation, queue, streaming and present waits separately. Mark unavailable metrics explicitly. Do not sum overlapping zones.

Use **16.67 ms** as a proposed 60 Hz target. Investigate a repeated p95 increase of at least **5% and 0.5 ms**, any new sustained budget miss, repeatable hitch above 50 ms or visible loss of coverage. Report paired B − A deltas in ms and percent with the spread across repeats. If the signal is smaller than repeat noise, call it inconclusive. Rank the worst views and the largest regressions separately so that a slow baseline is visible.

For flagged cases, repeat outside scoring with `MAYBRAID_GRASS_AUDIT=draw`, `MAYBRAID_TREE_DIAGNOSTICS=1` or `MAYBRAID_ROCK_STATS=1` as applicable. Check counts, overflow, placements and matched images. The earlier Western Bay triangle counts are a cross-check only. Attribute a cause only when supported by a trace or a controlled follow-up.

Deliver a coverage table for all 61 rows, route results, paired timing CSV, matched images for problem cases, trace locations and the three highest-value follow-ups. State which regions meet budget, which regress and which remain unmeasured.
